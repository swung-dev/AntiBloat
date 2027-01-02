//! Text file IO. Unmodified files are written back byte for byte: encoding, BOM and line breaks.
use super::text::Text;
use serde::{Deserialize, Serialize};
use std::{fs::{self, File}, io::{self, BufWriter, Read, Seek, Write}, os::windows::fs::MetadataExt, path::{Path, PathBuf}, time::SystemTime};
use windows::{Win32::{Foundation::*, Globalization::*, Storage::FileSystem::*}, core::{BOOL, HSTRING, PCSTR}};

/// `Ansi`: Windows code page
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind { Utf8, Wide, WideBig, Ansi(u32) }
/// With or without BOM
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Enc { pub kind: Kind, pub mark: bool }
impl Enc {
    pub const UTF8: Enc = Enc { kind: Kind::Utf8, mark: false };
    pub fn name(self) -> String {
        match self.kind { Kind::Utf8 => if self.mark { "UTF-8 with BOM" } else { "UTF-8" }.into(), Kind::Wide => "UTF-16 LE".into(), Kind::WideBig => "UTF-16 BE".into(), Kind::Ansi(n) => format!("ANSI ({n})") }
    }
    pub fn all() -> [Enc; 5] { let e = |kind, mark| Enc { kind, mark }; [Enc::UTF8, e(Kind::Utf8, true), e(Kind::Wide, true), e(Kind::WideBig, true), e(Kind::Ansi(page()), false)] }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Eol { Crlf, Lf, Cr }
impl Eol {
    /// Old Mac line breaks (CR) are converted while the file is open
    pub fn text(self) -> &'static str { if self == Eol::Crlf { "\r\n" } else { "\n" } }
    pub fn name(self) -> &'static str { match self { Eol::Crlf => "Windows (CRLF)", Eol::Lf => "Unix (LF)", Eol::Cr => "Mac (CR)" } }
}
/// Modified time and size, to notice outside changes
pub type Stamp = Option<(SystemTime, u64)>;
pub fn stamp(p: &Path) -> Stamp { let m = fs::metadata(p).ok()?; Some((m.modified().ok()?, m.len())) }

pub struct Loaded { pub text: Text, pub enc: Enc, pub eol: Eol, pub stamp: Stamp, pub locked: bool, /** Some bytes are no text in this encoding, so saving would change them */ pub broken: bool }

/// What went wrong, in words. Windows' own text for the rest.
fn said(e: io::Error) -> String {
    match e.raw_os_error().map(|n| WIN32_ERROR(n as u32)) {
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => "Another program holds this file. Close it there and try again.".into(),
        Some(ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL) => "There is no room left on this drive.".into(),
        Some(ERROR_PATH_NOT_FOUND | ERROR_BAD_NETPATH | ERROR_NOT_READY) => "This folder is not there any more. Save under another name.".into(),
        _ => e.to_string(),
    }
}

/// System code page. 1252 if that is UTF-8.
fn page() -> u32 { match unsafe { GetACP() } { 65001 => 1252, n => n } }
/// Every byte is a letter of its own, so a file can be read in blocks
fn single(page: u32) -> bool { let mut i = CPINFO::default(); unsafe { GetCPInfo(page, &mut i) }.is_ok() && i.MaxCharSize == 1 }
fn decode(page: u32, b: &[u8]) -> Option<String> {
    if b.is_empty() { return Some(String::new()); }
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        let mut w = vec![0u16; n as usize];
        (n > 0 && MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)) == n).then(|| String::from_utf16_lossy(&w))
    }
}
/// `None`: not representable in this code page
fn encode(page: u32, s: &str) -> Option<Vec<u8>> {
    if s.is_empty() { return Some(vec![]); }
    let w: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let mut lost = BOOL(0);
        let n = WideCharToMultiByte(page, WC_NO_BEST_FIT_CHARS, &w, None, PCSTR::null(), None);
        let mut b = vec![0u8; n as usize];
        (n > 0 && WideCharToMultiByte(page, WC_NO_BEST_FIT_CHARS, &w, Some(&mut b), PCSTR::null(), Some(&mut lost)) == n && !lost.as_bool()).then_some(b)
    }
}

fn guess(b: &[u8]) -> Enc {
    let e = |kind, mark| Enc { kind, mark };
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) { return e(Kind::Utf8, true); }
    if b.starts_with(&[0xFF, 0xFE]) { return e(Kind::Wide, true); }
    if b.starts_with(&[0xFE, 0xFF]) { return e(Kind::WideBig, true); }
    // UTF-16 without BOM: every second byte is zero
    let zero = |odd: usize| b.iter().skip(odd).step_by(2).filter(|b| **b == 0).count() * 10 > b.len() * 3;
    if b.len() >= 4 && zero(1) && !zero(0) { return e(Kind::Wide, false); }
    if b.len() >= 4 && zero(0) && !zero(1) { return e(Kind::WideBig, false); }
    Enc::UTF8
}

/// `tell`: progress in percent, returns false to cancel
pub fn read(p: &Path, want: Option<Enc>, tell: impl Fn(u32) -> bool) -> Result<Loaded, String> {
    let wrong = |e: std::io::Error| match e.kind() { std::io::ErrorKind::PermissionDenied => "Windows does not let you open this file.".to_string(), std::io::ErrorKind::NotFound => "This file is not there any more.".into(), _ => said(e) };
    let stamp = stamp(p);
    let all = stamp.map_or(0, |s| s.1);
    if room().is_some_and(|r| all > r) { return Err("This file is larger than the memory that is free.".into()); }
    let locked = fs::metadata(p).is_ok_and(|m| m.permissions().readonly());
    let mut f = File::open(p).map_err(wrong)?;
    let mut b = vec![0u8; 1 << 20];
    let (mut text, mut enc, mut done, mut rest, mut broken) = (Text::default(), None, 0u64, Vec::<u8>::new(), false);
    loop {
        let n = f.read(&mut b).map_err(wrong)?;
        done += n as u64;
        rest.extend_from_slice(&b[..n]);
        if enc.is_none() {
            let e = want.unwrap_or_else(|| guess(&rest[..rest.len().min(4096)]));
            if e.mark { rest.drain(..(if e.kind == Kind::Utf8 { 3 } else { 2 }).min(rest.len())); }
            enc = Some(e);
        }
        let end = n == 0;
        match enc.unwrap().kind {
            Kind::Utf8 => match std::str::from_utf8(&rest) {
                Ok(s) => { text.push(s); rest.clear(); }
                // Sequence split between two blocks
                Err(e) if e.error_len().is_none() && !end => { let k = e.valid_up_to(); text.push(std::str::from_utf8(&rest[..k]).unwrap()); rest.drain(..k); }
                // Not UTF-8, assume the ANSI code page
                Err(_) => return read(p, Some(Enc { kind: Kind::Ansi(page()), mark: false }), tell),
            },
            k @ (Kind::Wide | Kind::WideBig) => {
                let mut w: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| if k == Kind::Wide { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) }).collect();
                // Surrogate pair split between two blocks
                if !end && w.last().is_some_and(|c| (0xD800..0xDC00).contains(c)) { w.pop(); }
                text.push(&String::from_utf16(&w).unwrap_or_else(|_| { broken = true; String::from_utf16_lossy(&w) }));
                rest.drain(..w.len() * 2);
                broken |= end && !rest.is_empty();
            }
            // Multi-byte code pages are decoded in one go
            Kind::Ansi(page) => if end || single(page) { let t = decode(page, &rest).ok_or("This file has no text that Windows can read.")?; broken |= encode(page, &t).as_ref() != Some(&rest); text.push(&t); rest.clear(); },
        }
        if end { break; }
        if !tell((done * 100 / all.max(1)).min(100) as u32) { return Err(String::new()); }
    }
    let (feeds, crlf) = (text.lines() - 1, count_crlf(&text));
    let mut eol = if feeds == 0 || crlf * 2 > feeds { Eol::Crlf } else { Eol::Lf };
    if feeds == 0 && text.pieces().any(|p| p.contains('\r')) {
        eol = Eol::Cr;
        let mut t = Text::default();
        for p in text.pieces() { t.push(&p.replace('\r', "\n")); }
        text = t;
    }
    Ok(Loaded { text, enc: enc.unwrap(), eol, stamp, locked, broken })
}
fn count_crlf(t: &Text) -> usize {
    let mut last = false;
    t.pieces().map(|p| { let n = p.matches("\r\n").count() + (last && p.starts_with('\n')) as usize; last = p.ends_with('\r'); n }).sum()
}
/// Size limit from the free memory
fn room() -> Option<u64> {
    use windows::Win32::System::SystemInformation::*;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m).ok()?; }
    Some(m.ullAvailPhys / 10 * 8)
}

/// Writes the whole text beside the file first, then swaps it in. So the old text or the new one is there at every moment, also when the power goes.
pub fn write(p: &Path, t: &Text, enc: Enc, eol: Eol) -> Result<Stamp, String> {
    // Follow symlinks
    let to = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let put = |mut f: File| -> Result<(), String> { fill(&mut f, t, enc, eol)?; f.sync_all().map_err(said) };
    let old = fs::metadata(&to).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) { return Err("This file is read-only. Save it under another name.".into()); }
    if let Some(e) = lost(t, enc) { return Err(e); }
    let name = to.file_name().unwrap_or_default().to_string_lossy().to_string();
    let beside = (0..100).map(|n| to.with_file_name(format!("{name}.{}-{n}.tmp", std::process::id()))).map(|b| File::options().write(true).create_new(true).open(&b).map(|f| (f, b))).find(|r| !matches!(r, Err(e) if e.kind() == io::ErrorKind::AlreadyExists)).and_then(Result::ok);
    let mut spare = None;
    if let Some((f, b)) = beside {
        if let Err(e) = put(f) { let _ = fs::remove_file(&b); return Err(e); }
        // Hard links must keep pointing to the same file. Without permission to copy the rights of the old file nothing is swapped either.
        let done = if old.is_none() { fs::rename(&b, &to).is_ok() } else { links(&to) < 2 && unsafe { ReplaceFileW(&HSTRING::from(to.as_path()), &HSTRING::from(b.as_path()), None, REPLACE_FILE_FLAGS(0), None, None) }.is_ok() };
        // It can take the old file away and then fail to bring the new one
        if done || !to.exists() && fs::rename(&b, &to).is_ok() { return Ok(stamp(&to)); }
        spare = Some(b);
    }
    // Can't create files here or the file is locked: write in place. Meanwhile the text also lies in the file beside it.
    // CREATE_ALWAYS fails on hidden files
    let mut begun = false;
    let r = File::options().write(true).create(old.is_none()).truncate(false).open(&to).map_err(|e| if e.kind() == io::ErrorKind::PermissionDenied { "Windows does not let you write here. Save it in another folder.".to_string() } else { said(e) }).and_then(|f| { begun = true; put(f) });
    match (r, spare) {
        (Err(e), Some(b)) if begun => Err(format!("{e} The whole text is in {}", b.file_name().unwrap_or_default().to_string_lossy())),
        (r, b) => { if let Some(b) = b { let _ = fs::remove_file(b); } r.map(|()| stamp(&to)) }
    }
}
fn links(p: &Path) -> u32 {
    use std::os::windows::io::AsRawHandle;
    let Ok(f) = File::open(p) else { return 1 };
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { let _ = GetFileInformationByHandle(windows::Win32::Foundation::HANDLE(f.as_raw_handle()), &mut i); }
    i.nNumberOfLinks
}
const LOST: &str = "Some characters do not exist in this encoding. Choose UTF-8 below and save again.";
fn lost(t: &Text, enc: Enc) -> Option<String> { let Kind::Ansi(n) = enc.kind else { return None }; t.pieces().any(|p| encode(n, p).is_none()).then(|| LOST.into()) }
fn fill(f: &mut File, t: &Text, enc: Enc, eol: Eol) -> Result<(), String> {
    let mut f = BufWriter::with_capacity(1 << 20, f);
    let mut put = |b: &[u8]| f.write_all(b).map_err(said);
    if enc.mark { put(match enc.kind { Kind::Utf8 => &[0xEF, 0xBB, 0xBF], Kind::Wide => &[0xFF, 0xFE], Kind::WideBig => &[0xFE, 0xFF], Kind::Ansi(_) => &[] })?; }
    for p in t.pieces() {
        let turned;
        let p = if eol == Eol::Cr { turned = p.replace('\n', "\r"); &turned } else { p };
        match enc.kind {
            Kind::Utf8 => put(p.as_bytes())?,
            Kind::Wide => put(&p.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>())?,
            Kind::WideBig => put(&p.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>())?,
            Kind::Ansi(n) => put(&encode(n, p).ok_or(LOST)?)?,
        }
    }
    // The file may have been longer before
    let long = f.stream_position().map_err(said)?;
    f.into_inner().map_err(|e| said(e.into_error()))?.set_len(long).map_err(said)
}
pub fn turned(t: &Text, eol: Eol) -> Text {
    let mut new = Text::default();
    let mut full = String::new();
    for p in t.pieces() {
        full.push_str(p);
        // CRLF split between two chunks
        let wait = full.ends_with('\r').then(|| full.pop()).flatten();
        let s = full.replace("\r\n", "\n");
        new.push(&if eol == Eol::Crlf { s.replace('\n', "\r\n") } else { s });
        full.clear();
        full.extend(wait);
    }
    new.push(&full);
    new
}
/// Cloud-only placeholder, reading it would download it
pub fn away(p: &Path) -> bool { fs::metadata(p).is_ok_and(|m| m.file_attributes() & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0) }
pub fn full(p: &str) -> PathBuf { let p = PathBuf::from(p.trim().trim_matches('"').replace('/', "\\")); std::path::absolute(&p).unwrap_or(p) }

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-{name}-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn byte_for_byte() {
        let d = folder("bytes");
        let p = d.join("a.txt");
        let wide = |s: &str, big: bool| -> Vec<u8> { s.encode_utf16().flat_map(|c| if big { c.to_be_bytes() } else { c.to_le_bytes() }).collect() };
        let long = "Zeile mit Ünï 👩‍💻 中文\r\n".repeat(70_000);
        let e = |kind, mark| Enc { kind, mark };
        let every: Vec<u8> = (0..=255u8).collect();
        let list: Vec<(Vec<u8>, Enc, Eol)> = vec![
            (vec![], Enc::UTF8, Eol::Crlf), (b"one".to_vec(), Enc::UTF8, Eol::Crlf), (b"one\ntwo\n".to_vec(), Enc::UTF8, Eol::Lf), (b"one\r\ntwo\nthree\r\nfour".to_vec(), Enc::UTF8, Eol::Crlf), (b"a\rb\r".to_vec(), Enc::UTF8, Eol::Cr),
            (long.as_bytes().to_vec(), Enc::UTF8, Eol::Crlf), ([&[0xEF, 0xBB, 0xBF][..], "ü\n".as_bytes()].concat(), e(Kind::Utf8, true), Eol::Lf),
            ([&[0xFF, 0xFE][..], &wide(&long, false)].concat(), e(Kind::Wide, true), Eol::Crlf), ([&[0xFE, 0xFF][..], &wide("ä\n", true)].concat(), e(Kind::WideBig, true), Eol::Lf),
            (wide("plain words\n", false), e(Kind::Wide, false), Eol::Lf), (wide("plain words\n", true), e(Kind::WideBig, false), Eol::Lf),
            (b"caf\xE9\r\n".to_vec(), e(Kind::Ansi(page()), false), Eol::Crlf),
        ];
        for (n, (b, enc, eol)) in list.iter().enumerate() {
            fs::write(&p, b).unwrap();
            let l = read(&p, None, |_| true).unwrap();
            assert_eq!((l.enc, l.eol), (*enc, *eol), "{n}");
            assert_eq!(write(&p, &l.text, l.enc, l.eol).unwrap(), stamp(&p));
            assert!(fs::read(&p).unwrap() == *b, "{n}");
        }
        assert_eq!(encode(1252, &decode(1252, &every).unwrap()).unwrap(), every);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "nothing is left beside it");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_cannot_be_written_leaves_the_old_file() {
        let d = folder("kept");
        let p = d.join("old.txt");
        fs::write(&p, "old").unwrap();
        let western = Enc { kind: Kind::Ansi(1252), mark: false };
        assert_eq!(write(&p, &Text::from("中文"), western, Eol::Lf), Err(LOST.into()));
        assert_eq!(fs::read(&p).unwrap(), b"old");
        fs::hard_link(&p, d.join("second.txt")).unwrap();
        assert_eq!(write(&p, &Text::from("中文"), western, Eol::Lf), Err(LOST.into()));
        write(&p, &Text::from("new"), Enc::UTF8, Eol::Lf).unwrap();
        assert_eq!(fs::read(d.join("second.txt")).unwrap(), b"new");
        let mut r = fs::metadata(&p).unwrap().permissions();
        r.set_readonly(true); fs::set_permissions(&p, r.clone()).unwrap();
        assert!(write(&p, &Text::from("x"), Enc::UTF8, Eol::Lf).is_err() && fs::read(&p).unwrap() == b"new");
        #[allow(clippy::permissions_set_readonly_false)]
        r.set_readonly(false);
        fs::set_permissions(&p, r).unwrap();
        fs::remove_dir_all(d).unwrap();
    }
    /// What is not text in its encoding is noticed, whichever block it lies in
    #[test]
    fn bytes_that_are_no_text() {
        let d = folder("broken");
        let p = d.join("a.txt");
        let wide = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        let long = wide(&"some words\n".repeat(120_000));
        let dbcs = Enc { kind: Kind::Ansi(932), mark: false };
        for (b, want, broken) in [
            ([&[0xFF, 0xFE][..], &long, &[0x41]].concat(), None, true), ([&[0xFF, 0xFE][..], &long, &[0x3D, 0xD8], &long].concat(), None, true), ([&[0xFF, 0xFE][..], &long].concat(), None, false),
            (b"\x82\xA0 and \x82".to_vec(), Some(dbcs), true), (b"\x82\xA0\r\n".to_vec(), Some(dbcs), false), ([&b"caf\xE9 \x81\n".repeat(300_000)[..], b"\xFF"].concat(), Some(Enc { kind: Kind::Ansi(1252), mark: false }), false),
        ] {
            fs::write(&p, &b).unwrap();
            let l = read(&p, want, |_| true).unwrap();
            assert_eq!(l.broken, broken, "{:?}", l.enc);
            write(&p, &l.text, l.enc, l.eol).unwrap();
            assert_eq!(fs::read(&p).unwrap() == b, !broken, "{:?}", l.enc);
        }
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_belongs_to_a_file_stays_with_it() {
        let d = folder("whole");
        let p = d.join("a.txt");
        let hide = |p: &Path, on: bool| unsafe { SetFileAttributesW(&HSTRING::from(p), if on { FILE_ATTRIBUTE_HIDDEN } else { FILE_ATTRIBUTE_NORMAL }) }.unwrap();
        fs::write(&p, "old and longer").unwrap();
        fs::write(d.join("a.txt:note"), "beside it").unwrap();
        // One that a crash has left
        fs::write(d.join(format!("a.txt.{}-0.tmp", std::process::id())), "x").unwrap();
        hide(&p, true);
        let born = fs::metadata(&p).unwrap().created().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(write(&p, &Text::from("new"), Enc::UTF8, Eol::Lf).unwrap(), stamp(&p));
        let m = fs::metadata(&p).unwrap();
        assert!(fs::read(&p).unwrap() == b"new" && fs::read(d.join("a.txt:note")).unwrap() == b"beside it" && m.created().unwrap() == born && m.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0);
        // Somebody reads it and does not let it be replaced: it is written in place, and nothing stays beside it
        use std::os::windows::fs::OpenOptionsExt;
        let held = File::options().read(true).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0).open(&p).unwrap();
        write(&p, &Text::from("n"), Enc::UTF8, Eol::Lf).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"n");
        drop(held);
        // Nobody else may touch it: told, and untouched
        let held = File::options().read(true).share_mode(0).open(&p).unwrap();
        assert!(write(&p, &Text::from("lost"), Enc::UTF8, Eol::Lf).unwrap_err().contains("Another program"));
        drop(held);
        assert_eq!((fs::read(&p).unwrap().as_slice(), fs::read_dir(&d).unwrap().count()), (&b"n"[..], 2));
        hide(&p, false);
        assert!(write(&d.join("gone").join("a.txt"), &Text::from("x"), Enc::UTF8, Eol::Lf).unwrap_err().contains("not there"));
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn other_line_ends() {
        let s = "one\r\ntwo\nthree\r\n".repeat(4000);
        let one = |e| turned(&Text::from(s.as_str()), e).pieces().collect::<String>();
        assert!(one(Eol::Lf) == s.replace("\r\n", "\n") && one(Eol::Crlf) == s.replace("\r\n", "\n").replace('\n', "\r\n"));
    }
}
