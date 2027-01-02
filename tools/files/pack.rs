//! Archives: writes ZIP, and reads what Windows can read. Through the library behind Windows' own tar.exe, because that program breaks off at names in other alphabets, forgets that something was downloaded, and cannot be stopped.
use std::{ffi::{CStr, c_char, c_int, c_long, c_void}, fs::File, io::{Read, Write}, path::{Path, PathBuf}, sync::LazyLock, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows::{Win32::{Globalization::*, Storage::FileSystem::GetDiskFreeSpaceExW, System::LibraryLoader::*}, core::{HSTRING, PCSTR, PCWSTR, w}};

type P = *mut c_void;
macro_rules! library { ($($name:ident($($t:ty),*) -> $r:ty;)*) => {
    struct Library { $($name: unsafe extern "C" fn($($t),*) -> $r),* }
    fn library() -> Option<Library> { unsafe {
        let m = LoadLibraryExW(w!("archiveint.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        Some(Library { $($name: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn($($t),*) -> $r>(GetProcAddress(m, PCSTR(concat!(stringify!($name), "\0").as_ptr()))?)),* })
    } }
} }
library! {
    archive_read_new() -> P; archive_read_free(P) -> c_int; archive_read_support_format_all(P) -> c_int; archive_read_support_format_raw(P) -> c_int; archive_read_support_filter_all(P) -> c_int;
    archive_read_set_options(P, *const c_char) -> c_int; archive_read_open_filename_w(P, *const u16, usize) -> c_int; archive_read_next_header(P, *mut P) -> c_int; archive_read_data(P, *mut u8, usize) -> isize;
    archive_write_new() -> P; archive_write_free(P) -> c_int; archive_write_set_format_zip(P) -> c_int; archive_write_set_options(P, *const c_char) -> c_int; archive_write_open_filename_w(P, *const u16) -> c_int; archive_write_zip_set_compression_store(P) -> c_int; archive_write_zip_set_compression_deflate(P) -> c_int;
    archive_write_header(P, P) -> c_int; archive_write_data(P, *const u8, usize) -> isize; archive_write_finish_entry(P) -> c_int; archive_write_close(P) -> c_int;
    archive_entry_new() -> P; archive_entry_free(P) -> (); archive_entry_pathname_w(P) -> *const u16; archive_entry_hardlink_w(P) -> *const u16; archive_entry_filetype(P) -> u32; archive_entry_mtime(P) -> i64;
    archive_entry_copy_pathname_w(P, *const u16) -> (); archive_entry_set_size(P, i64) -> (); archive_entry_set_filetype(P, u32) -> (); archive_entry_set_perm(P, u32) -> (); archive_entry_set_mtime(P, i64, c_long) -> ();
    archive_error_string(P) -> *const c_char; archive_errno(P) -> c_int; archive_filter_bytes(P, c_int) -> i64;
}
static LIBRARY: LazyLock<Option<Library>> = LazyLock::new(library);
/// What the calls give back: the end, and an archive that cannot be read any further. Between them one file is meant.
const END: c_int = 1;
const FATAL: c_int = -30;
const WARN: c_int = -20;
const FILE: u32 = 0x8000;
const FOLDER: u32 = 0x4000;
const NONE: &str = "This Windows has nothing that reads archives";
pub const FULL: &str = "The disk is full";
/// A small archive can hold more than any disk
pub const TIGHT: &str = "Stopped, because less than 1 GB would stay free on the disk";
pub const SPARE: u64 = 1 << 30;
fn room(d: &Path) -> u64 { let mut n = u64::MAX; let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(d), Some(&mut n), None, None) }; n }

/// Told how far it is, `false`: stop
pub type Go<'a> = &'a mut dyn FnMut(u64, u64) -> bool;
/// An archive that is open, for reading or for writing
struct Open(&'static Library, P, bool);
impl Drop for Open { fn drop(&mut self) { unsafe { if self.2 { (self.0.archive_write_free)(self.1); } else { (self.0.archive_read_free)(self.1); } } } }
impl Open {
    fn why(&self) -> String {
        let s = unsafe { let p = (self.0.archive_error_string)(self.1); if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().to_string() } };
        if unsafe { (self.0.archive_errno)(self.1) } == 28 { FULL } else if s.contains("assphrase") || s.contains("ncrypt") { "It is locked with a password, which Files cannot open" } else if self.2 { "The archive could not be written" } else if s.contains("nrecognized") { "This is not an archive, or it is damaged" } else { "The archive is damaged" }.into()
    }
}
struct Entry(&'static Library, P);
impl Drop for Entry { fn drop(&mut self) { unsafe { (self.0.archive_entry_free)(self.1); } } }

fn text(p: *const u16) -> Option<String> { if p.is_null() { None } else { unsafe { PCWSTR(p).to_string() }.ok() } }
/// The letters of old programs, before all of them wrote Unicode
fn old_letters() -> u32 { let mut b = [0u16; 8]; let n = unsafe { GetLocaleInfoEx(None, LOCALE_IDEFAULTCODEPAGE, Some(&mut b)) }; String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]).parse().ok().filter(|n| *n > 1).unwrap_or(437) }
/// Many programs write UTF-8 and do not say so. Then the name was read as the old letters, and its bytes tell.
fn read_right(s: String, letters: u32) -> String {
    if s.is_ascii() { return s; }
    let (u, mut b, mut lost) = (s.encode_utf16().collect::<Vec<_>>(), vec![0u8; s.len() * 2 + 4], windows::core::BOOL(0));
    let n = unsafe { WideCharToMultiByte(letters, WC_NO_BEST_FIT_CHARS, &u, Some(&mut b), None, Some(&mut lost)) };
    if n <= 0 || lost.as_bool() { return s; }
    b.truncate(n as usize);
    String::from_utf8(b).unwrap_or(s)
}
/// Where a name in an archive belongs, with everything changed that Windows does not take. `None`: outside of the folder, or nowhere.
fn place(name: &str) -> Option<PathBuf> {
    let mut to = PathBuf::new();
    for (n, part) in name.split(['/', '\\']).enumerate() {
        if part.is_empty() || part == "." || n == 0 && part.len() == 2 && part.ends_with(':') { continue; }
        if part == ".." { return None; }
        let mut s: String = part.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        if s.ends_with(['.', ' ']) { s.pop(); s.push('_'); }
        if super::many::reserved(&s) { s.insert(0, '_'); }
        to.push(s);
    }
    (!to.as_os_str().is_empty()).then_some(to)
}
/// The mark Windows puts on downloads. Without it a program out of an archive would start without a question.
fn mark(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(":Zone.Identifier"); s.into() }

/// Unpacks into a new, empty folder. Gives back how many files were left out: links, and names that lead out of the folder. An empty error: it was stopped. `spare`: bytes that stay free.
pub fn unpack(from: &Path, to: &Path, spare: u64, go: Go) -> Result<usize, String> {
    let l = LIBRARY.as_ref().ok_or(NONE)?;
    let (all, letters) = (std::fs::metadata(from).map_or(0, |m| m.len()), old_letters());
    let a = Open(l, unsafe { (l.archive_read_new)() }, false);
    // One file that is packed without an archive around it
    let bare = from.extension().is_some_and(|e| ["gz", "xz", "bz2", "zst"].iter().any(|b| e.eq_ignore_ascii_case(b)));
    unsafe {
        (l.archive_read_support_format_all)(a.1);
        (l.archive_read_support_filter_all)(a.1);
        if bare { (l.archive_read_support_format_raw)(a.1); }
        (l.archive_read_set_options)(a.1, format!("hdrcharset=CP{letters}\0").as_ptr() as _);
        if (l.archive_read_open_filename_w)(a.1, HSTRING::from(from).as_ptr(), 1 << 18) < WARN { return Err(a.why()); }
    }
    let mark_of = std::fs::read(mark(from)).ok().filter(|m| m.len() < 1 << 16);
    let (mut left, mut bad, mut first, mut b) = (0, 0, String::new(), vec![0u8; 1 << 18]);
    // How much may be written until the disk is asked again
    let mut may = 0;
    loop {
        let mut e: P = std::ptr::null_mut();
        let r = unsafe { (l.archive_read_next_header)(a.1, &mut e) };
        if r == END { break; }
        if r < WARN { if first.is_empty() { first = a.why(); } bad += 1; break; }
        let (name, link, kind) = unsafe { (text((l.archive_entry_pathname_w)(e)), text((l.archive_entry_hardlink_w)(e)), (l.archive_entry_filetype)(e)) };
        let name = if bare && name.as_deref() == Some("data") { from.file_stem().map(|n| n.to_string_lossy().to_string()) } else { name.map(|n| read_right(n, letters)) };
        let Some(at) = name.as_deref().and_then(place).map(|p| to.join(p)) else { left += 1; continue };
        if kind == FOLDER { if std::fs::create_dir_all(&at).is_err() { left += 1; } continue; }
        if at.parent().is_none_or(|d| std::fs::create_dir_all(d).is_err()) { left += 1; continue; }
        // Two names that are one for Windows
        let at = super::ops::free(&at);
        // The same file once more, under another name
        if let Some(o) = link { if place(&read_right(o, letters)).is_none_or(|o| std::fs::copy(to.join(o), &at).is_err()) { left += 1; } continue; }
        // A link could lead anywhere, and what comes after it would land there
        if kind != FILE { left += 1; continue; }
        let mut f = match File::options().write(true).create_new(true).open(&at) { Ok(f) => f, Err(_) => { left += 1; continue } };
        let broken = loop {
            let n = unsafe { (l.archive_read_data)(a.1, b.as_mut_ptr(), b.len()) };
            if n == 0 { break None; }
            if n < 0 { break Some((n as c_int, a.why())); }
            if may < n as u64 { let r = room(to); if r < spare.saturating_add(n as u64) { return Err(TIGHT.into()); } may = ((r - spare) / 2).clamp(n as u64, 64 << 20); }
            may -= n as u64;
            if let Err(e) = f.write_all(&b[..n as usize]) { break Some((FATAL, if e.kind() == std::io::ErrorKind::StorageFull { FULL.into() } else { e.to_string() })); }
            if !go(unsafe { (l.archive_filter_bytes)(a.1, -1) }.max(0) as u64, all) { return Err(String::new()); }
        };
        let when = unsafe { (l.archive_entry_mtime)(e) };
        if when > 0 { let _ = f.set_modified(UNIX_EPOCH + Duration::from_secs(when as u64)); }
        drop(f);
        // Half a file must not look like a whole one
        if let Some((how, why)) = broken {
            let _ = std::fs::remove_file(&at);
            if why == FULL { return Err(why); }
            bad += 1;
            if first.is_empty() { first = why; }
            if how <= FATAL { break; }
            continue;
        }
        if let Some(m) = &mark_of { let _ = std::fs::write(mark(&at), m); }
    }
    if first.is_empty() { Ok(left) } else { Err(if bad > 1 { format!("{first}. {bad} files could not be read") } else { first }) }
}

/// Packing them again only takes time
const PACKED: [&str; 31] = ["jpg", "jpeg", "png", "gif", "webp", "heic", "avif", "mp4", "mkv", "mov", "webm", "m4v", "avi", "wmv", "mp3", "m4a", "aac", "ogg", "opus", "flac", "zip", "7z", "rar", "gz", "xz", "zst", "cab", "docx", "xlsx", "pptx", "epub"];
/// Writes files and folders into a new ZIP. Gives back how many links were left out. An empty error: it was stopped.
pub fn pack(l: &[PathBuf], to: &Path, go: Go) -> Result<usize, String> {
    let a = { let l = LIBRARY.as_ref().ok_or(NONE)?; Open(l, unsafe { (l.archive_write_new)() }, true) };
    let said = |p: &Path, e: std::io::Error| { let n = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().to_string(); if e.raw_os_error() == Some(32) { format!("\u{201C}{n}\u{201D} is in use by another program") } else { format!("\u{201C}{n}\u{201D} cannot be read") } };
    // Everything first, so that there is an end to count to. What has the same name comes from different folders.
    let (mut todo, mut names, mut all, mut sum, mut left) = (vec![], std::collections::HashSet::new(), vec![], 0u64, 0);
    for p in l { let n = p.file_name().unwrap_or_default().to_string_lossy().to_string(); let n = (1..).map(|k| if k == 1 { n.clone() } else { let e = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default(); format!("{} ({k}){e}", n.strip_suffix(&e).unwrap_or(&n)) }).find(|n| !names.contains(&n.to_lowercase())).unwrap_or_default(); names.insert(n.to_lowercase()); todo.push((p.clone(), n)); }
    todo.reverse();
    while let Some((p, name)) = todo.pop() {
        let m = std::fs::symlink_metadata(&p).map_err(|e| said(&p, e))?;
        // Behind a link may lie anything, also this folder
        if m.file_type().is_symlink() { left += 1; continue; }
        if m.is_dir() { for e in std::fs::read_dir(&p).map_err(|e| said(&p, e))? { let e = e.map_err(|e| said(&p, e))?; todo.push((e.path(), format!("{name}/{}", e.file_name().to_string_lossy()))); } } else { sum += m.len(); }
        if !go(0, sum.max(1)) { return Err(String::new()); }
        all.push((p, name, m.is_dir(), m.len(), m.modified().ok()));
    }
    let l = a.0;
    unsafe {
        (l.archive_write_set_format_zip)(a.1);
        (l.archive_write_set_options)(a.1, c"hdrcharset=UTF-8".as_ptr());
        if (l.archive_write_open_filename_w)(a.1, HSTRING::from(to).as_ptr()) != 0 { return Err(a.why()); }
    }
    let (mut b, mut done) = (vec![0u8; 1 << 18], 0u64);
    for (p, name, dir, long, when) in all {
        // Opened first: a file that cannot be read must not be in it as an empty one
        let mut f = if dir { None } else { Some(File::open(&p).map_err(|e| said(&p, e))?) };
        let e = Entry(l, unsafe { (l.archive_entry_new)() });
        let when = when.and_then(|t: SystemTime| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let still = p.extension().is_some_and(|e| PACKED.iter().any(|x| e.eq_ignore_ascii_case(x)));
        unsafe {
            if still { (l.archive_write_zip_set_compression_store)(a.1); } else { (l.archive_write_zip_set_compression_deflate)(a.1); }
            (l.archive_entry_copy_pathname_w)(e.1, HSTRING::from(if dir { name + "/" } else { name }).as_ptr());
            (l.archive_entry_set_size)(e.1, if dir { 0 } else { long as i64 });
            (l.archive_entry_set_filetype)(e.1, if dir { FOLDER } else { FILE });
            (l.archive_entry_set_perm)(e.1, if dir { 0o755 } else { 0o644 });
            (l.archive_entry_set_mtime)(e.1, when as i64, 0);
            if (l.archive_write_header)(a.1, e.1) < WARN { return Err(a.why()); }
        }
        let mut rest = long;
        while let Some(f) = f.as_mut().filter(|_| rest > 0) {
            let n = f.read(&mut b[..rest.min(1 << 18) as usize]).map_err(|e| said(&p, e))?;
            if n == 0 { return Err(format!("\u{201C}{}\u{201D} was changed in the meantime", p.file_name().unwrap_or_default().to_string_lossy())); }
            if unsafe { (l.archive_write_data)(a.1, b.as_ptr(), n) } < 0 { return Err(a.why()); }
            rest -= n as u64;
            done += n as u64;
            if !go(done, sum) { return Err(String::new()); }
        }
        if unsafe { (l.archive_write_finish_entry)(a.1) } < WARN { return Err(a.why()); }
    }
    // The list of what is in it comes last
    if unsafe { (l.archive_write_close)(a.1) } != 0 { return Err(a.why()); }
    Ok(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-pack-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    /// Every file below a folder with what is in it
    fn all(d: &Path) -> Vec<(String, Vec<u8>)> {
        let (mut l, mut todo) = (vec![], vec![d.to_path_buf()]);
        while let Some(x) = todo.pop() { for e in std::fs::read_dir(x).unwrap().flatten() { let p = e.path(); let n = p.strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"); if p.is_dir() { l.push((n + "/", vec![])); todo.push(p); } else { l.push((n, std::fs::read(&p).unwrap())); } } }
        l.sort();
        l
    }
    const NAMES: [&str; 10] = ["plain.txt", "Grün Straße — ™.txt", "中文 я ł.txt", "emoji 👩‍💻.txt", "@list.txt", "-x.txt", "photo.JPG", "sub/deep/שלום.txt", "sub/empty.txt", "a b  c.txt"];
    /// Windows' tar.exe breaks off at the third of these names, and turns the dash in the second into another one
    #[test]
    fn names_in_any_language() {
        let d = folder("names");
        std::fs::create_dir_all(d.join("in/sub/deep")).unwrap();
        std::fs::create_dir_all(d.join("in/nothing in it")).unwrap();
        for (n, name) in NAMES.iter().enumerate() { std::fs::write(d.join("in").join(name), name.repeat(n * 9000)).unwrap(); }
        let old = UNIX_EPOCH + Duration::from_secs(1_500_000_000);
        File::options().write(true).open(d.join("in/plain.txt")).unwrap().set_modified(old).unwrap();
        let l: Vec<PathBuf> = std::fs::read_dir(d.join("in")).unwrap().flatten().map(|e| e.path()).collect();
        let (z, mut last) = (d.join("中.zip"), (0, 0));
        assert_eq!(pack(&l, &z, &mut |a, b| { last = (a, b); true }), Ok(0));
        assert!(last.0 == last.1 && last.0 > 100_000, "{last:?}");
        assert!(std::fs::metadata(&z).unwrap().len() < last.0 / 2, "packed");
        std::fs::create_dir(d.join("out")).unwrap();
        assert_eq!(unpack(&z, &d.join("out"), 0, &mut |_, _| true), Ok(0));
        assert!(all(&d.join("in")) == all(&d.join("out")) && all(&d.join("out")).len() == NAMES.len() + 3, "{:?}", all(&d.join("out")).iter().map(|f| (&f.0, f.1.len())).collect::<Vec<_>>());
        assert_eq!(std::fs::metadata(d.join("out/plain.txt")).unwrap().modified().unwrap(), old);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_link_is_left_out() {
        let d = folder("links");
        for p in ["in", "else"] { std::fs::create_dir(d.join(p)).unwrap(); }
        std::fs::write(d.join("else/secret.txt"), "x").unwrap();
        std::fs::write(d.join("in/own.txt"), "y").unwrap();
        assert!(crate::monkey::hidden("cmd").args(["/c", "mklink", "/J"]).arg(d.join("in").join("way")).arg(d.join("else")).status().unwrap().success());
        assert_eq!(pack(&[d.join("in")], &d.join("a.zip"), &mut |_, _| true), Ok(1));
        std::fs::create_dir(d.join("out")).unwrap();
        assert_eq!(unpack(&d.join("a.zip"), &d.join("out"), 0, &mut |_, _| true), Ok(0));
        assert_eq!(all(&d.join("out")).into_iter().map(|f| f.0).collect::<Vec<_>>(), ["in/", "in/own.txt"]);
        // A virus scanner may still look at the new files
        assert!(crate::was::until(5, || std::fs::remove_dir_all(&d).is_ok()));
    }
    #[test]
    fn stops_and_says_why() {
        let d = folder("stops");
        std::fs::write(d.join("big.bin"), vec![7; 3 << 20]).unwrap();
        std::fs::create_dir(d.join("other")).unwrap();
        std::fs::write(d.join("other/big.bin"), "small").unwrap();
        let l = [d.join("big.bin"), d.join("other/big.bin")];
        assert_eq!(pack(&l, &d.join("a.zip"), &mut |a, _| a < 1 << 20), Err(String::new()));
        pack(&l, &d.join("a.zip"), &mut |_, _| true).unwrap();
        for n in ["o1", "o2", "o3", "o4"] { std::fs::create_dir(d.join(n)).unwrap(); }
        assert_eq!(unpack(&d.join("a.zip"), &d.join("o1"), 0, &mut |_, _| false), Err(String::new()));
        unpack(&d.join("a.zip"), &d.join("o2"), 0, &mut |_, _| true).unwrap();
        assert_eq!(std::fs::read(d.join("o2/big (2).bin")).unwrap(), b"small", "both files with that name are in it");
        // Half of the first file is gone, and no broken one lies there instead
        let mut b = std::fs::read(d.join("a.zip")).unwrap();
        b.truncate(b.len() / 3);
        std::fs::write(d.join("half.zip"), b).unwrap();
        assert!(unpack(&d.join("half.zip"), &d.join("o3"), 0, &mut |_, _| true).is_err() && all(&d.join("o3")).is_empty());
        std::fs::write(d.join("no.zip"), "just a text").unwrap();
        assert_eq!(unpack(&d.join("no.zip"), &d.join("o4"), 0, &mut |_, _| true), Err("This is not an archive, or it is damaged".into()));
        let f = { use std::os::windows::fs::OpenOptionsExt; File::options().read(true).share_mode(0).open(d.join("big.bin")).unwrap() };
        assert_eq!(pack(&l, &d.join("b.zip"), &mut |_, _| true), Err("\u{201C}big.bin\u{201D} is in use by another program".into()));
        drop(f);
        // 3 MB come out of a few KB: no more than the disk has to spare
        assert!(std::fs::metadata(d.join("a.zip")).unwrap().len() < 20_000);
        assert_eq!(unpack(&d.join("a.zip"), &d.join("o4"), u64::MAX, &mut |_, _| true), Err(TIGHT.into()));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A ZIP as other programs write it, without packing. `flag` 0x800: the names are UTF-8
    fn zip(l: &[(&[u8], &[u8], u16)]) -> Vec<u8> {
        let sum = |b: &[u8]| !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        let (mut b, mut list) = (vec![], vec![]);
        for (name, data, flag) in l {
            let at = b.len() as u32;
            let mut both = vec![20, 0];
            both.extend(flag.to_le_bytes()); both.extend([0; 6]); both.extend(sum(data).to_le_bytes());
            for n in [data.len() as u32, data.len() as u32] { both.extend(n.to_le_bytes()); }
            both.extend((name.len() as u16).to_le_bytes()); both.extend([0; 2]);
            b.extend(b"PK\x03\x04"); b.extend(&both); b.extend(*name); b.extend(*data);
            list.extend(b"PK\x01\x02\x14\x00"); list.extend(&both); list.extend([0; 10]); list.extend(at.to_le_bytes()); list.extend(*name);
        }
        let (at, n) = (b.len() as u32, (l.len() as u16).to_le_bytes());
        b.extend(&list); b.extend(b"PK\x05\x06\0\0\0\0"); b.extend(n); b.extend(n); b.extend((list.len() as u32).to_le_bytes()); b.extend(at.to_le_bytes()); b.extend([0; 2]);
        b
    }
    /// Nothing gets out of the folder, and the mark of a download stays on what comes out
    #[test]
    fn foreign_archives() {
        let d = folder("foreign");
        std::fs::create_dir(d.join("out")).unwrap();
        let l: [(&[u8], &[u8], u16); 9] = [(b"../evil.txt", b"1", 0), (b"a/../../up.txt", b"2", 0), (b"C:/drive.txt", b"3", 0), (b"/root.txt", b"4", 0), (b"x:stream.txt", b"5", 0), (b"nul", b"6", 0), ("Größe 中.txt".as_bytes(), b"7", 0), ("Grün.txt".as_bytes(), b"8", 0x800), (b"ROOT.txt", b"9", 0)];
        std::fs::write(d.join("a.zip"), zip(&l)).unwrap();
        std::fs::write(mark(&d.join("a.zip")), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        assert_eq!(unpack(&d.join("a.zip"), &d.join("out"), 0, &mut |_, _| true), Ok(2));
        assert_eq!(all(&d.join("out")).into_iter().map(|f| (f.0, f.1[0])).collect::<Vec<_>>(), [("Größe 中.txt", b'7'), ("Grün.txt", b'8'), ("ROOT (2).txt", b'9'), ("_nul", b'6'), ("drive.txt", b'3'), ("root.txt", b'4'), ("x_stream.txt", b'5')].map(|f| (f.0.to_string(), f.1)));
        assert!(!d.join("evil.txt").exists() && !d.join("up.txt").exists());
        assert_eq!(std::fs::read_to_string(mark(&d.join("out/drive.txt"))).unwrap(), "[ZoneTransfer]\r\nZoneId=3\r\n");
        std::fs::remove_dir_all(d).unwrap();
        assert_eq!(read_right("Gr├╝n".into(), 437), "Grün");
        assert_eq!([read_right("Grün".into(), 437), read_right("中".into(), 437), place("..").map_or("none".into(), |p| p.display().to_string()), place("a/./b. /c").unwrap().display().to_string()], ["Grün", "中", "none", r"a\b._\c"]);
    }
}
