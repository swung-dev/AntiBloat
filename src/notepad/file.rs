//! Reads and writes text files. What was not changed comes back byte for byte: encoding, mark at the beginning and line ends stay as they were.
use super::text::Text;
use serde::{Deserialize, Serialize};
use std::{fs::{self, File}, io::{BufWriter, Read, Write}, os::windows::fs::MetadataExt, path::{Path, PathBuf}, time::SystemTime};
use windows::{Win32::{Globalization::*, Storage::FileSystem::*}, core::{BOOL, HSTRING, PCSTR}};

/// `Ansi`: one of the old code pages of Windows, by its number.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind { Utf8, Wide, WideBig, Ansi(u32) }
/// With or without the mark (BOM) that some programs put at the beginning.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Enc { pub kind: Kind, pub mark: bool }
impl Enc {
    pub const UTF8: Enc = Enc { kind: Kind::Utf8, mark: false };
    pub fn name(self) -> String {
        match self.kind { Kind::Utf8 => if self.mark { "UTF-8 with BOM" } else { "UTF-8" }.into(), Kind::Wide => "UTF-16 LE".into(), Kind::WideBig => "UTF-16 BE".into(), Kind::Ansi(n) => format!("ANSI ({n})") }
    }
    /// All that can be chosen.
    pub fn all() -> [Enc; 5] { let e = |kind, mark| Enc { kind, mark }; [Enc::UTF8, e(Kind::Utf8, true), e(Kind::Wide, true), e(Kind::WideBig, true), e(Kind::Ansi(page()), false)] }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Eol { Crlf, Lf, Cr }
impl Eol {
    /// As it stands in our text. A file with the line ends of old Macs is turned round while it is open.
    pub fn text(self) -> &'static str { if self == Eol::Crlf { "\r\n" } else { "\n" } }
    pub fn name(self) -> &'static str { match self { Eol::Crlf => "Windows (CRLF)", Eol::Lf => "Unix (LF)", Eol::Cr => "Mac (CR)" } }
}
/// By which a file is known to be the same: when it was written, and how long it is.
pub type Stamp = Option<(SystemTime, u64)>;
pub fn stamp(p: &Path) -> Stamp { let m = fs::metadata(p).ok()?; Some((m.modified().ok()?, m.len())) }

pub struct Loaded { pub text: Text, pub enc: Enc, pub eol: Eol, pub stamp: Stamp, pub locked: bool }

/// The code page of this PC. If that is UTF-8, the western one, in which every byte has a character.
fn page() -> u32 { match unsafe { GetACP() } { 65001 => 1252, n => n } }
fn decode(page: u32, b: &[u8]) -> Option<String> {
    if b.is_empty() { return Some(String::new()); }
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        let mut w = vec![0u16; n as usize];
        (n > 0 && MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)) == n).then(|| String::from_utf16_lossy(&w))
    }
}
/// `None`: something in it does not exist in this code page.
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

/// What the beginning of a file says about its encoding.
fn guess(b: &[u8]) -> Enc {
    let e = |kind, mark| Enc { kind, mark };
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) { return e(Kind::Utf8, true); }
    if b.starts_with(&[0xFF, 0xFE]) { return e(Kind::Wide, true); }
    if b.starts_with(&[0xFE, 0xFF]) { return e(Kind::WideBig, true); }
    // Without a mark: every other byte of western text in UTF-16 is zero
    let zero = |odd: usize| b.iter().skip(odd).step_by(2).filter(|b| **b == 0).count() * 10 > b.len() * 3;
    if b.len() >= 4 && zero(1) && !zero(0) { return e(Kind::Wide, false); }
    if b.len() >= 4 && zero(0) && !zero(1) { return e(Kind::WideBig, false); }
    Enc::UTF8
}

/// `tell` hears how much is read, in percent, and says whether to go on.
pub fn read(p: &Path, want: Option<Enc>, tell: impl Fn(u32) -> bool) -> Result<Loaded, String> {
    let wrong = |e: std::io::Error| match e.kind() { std::io::ErrorKind::PermissionDenied => "Windows does not let you open this file.".to_string(), std::io::ErrorKind::NotFound => "This file is not there any more.".into(), _ => e.to_string() };
    let stamp = stamp(p);
    let all = stamp.map_or(0, |s| s.1);
    if room().is_some_and(|r| all > r) { return Err("This file is larger than the memory that is free.".into()); }
    let locked = fs::metadata(p).is_ok_and(|m| m.permissions().readonly());
    let mut f = File::open(p).map_err(wrong)?;
    let mut b = vec![0u8; 1 << 20];
    let (mut text, mut enc, mut done, mut rest) = (Text::default(), None, 0u64, Vec::<u8>::new());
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
                // A character that goes on in the next block
                Err(e) if e.error_len().is_none() && !end => { let k = e.valid_up_to(); text.push(std::str::from_utf8(&rest[..k]).unwrap()); rest.drain(..k); }
                // Not UTF-8, so it is from before that
                Err(_) => return read(p, Some(Enc { kind: Kind::Ansi(page()), mark: false }), tell),
            },
            k @ (Kind::Wide | Kind::WideBig) => {
                let mut w: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| if k == Kind::Wide { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) }).collect();
                // The first half of an emoji waits for the second one
                if !end && w.last().is_some_and(|c| (0xD800..0xDC00).contains(c)) { w.pop(); }
                text.push(&String::from_utf16_lossy(&w));
                rest.drain(..w.len() * 2);
            }
            // Some of these have characters of two bytes, so it is read as a whole
            Kind::Ansi(page) => if end { text.push(&decode(page, &rest).ok_or("This file has no text that Windows can read.")?); rest.clear(); },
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
    Ok(Loaded { text, enc: enc.unwrap(), eol, stamp, locked })
}
fn count_crlf(t: &Text) -> usize {
    let mut last = false;
    t.pieces().map(|p| { let n = p.matches("\r\n").count() + (last && p.starts_with('\n')) as usize; last = p.ends_with('\r'); n }).sum()
}
/// How much memory a file may take.
fn room() -> Option<u64> {
    use windows::Win32::System::SystemInformation::*;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m).ok()?; }
    Some(m.ullAvailPhys / 10 * 8)
}

/// Writes the new file beside the old one first and then puts it in its place, so a power cut leaves one of the two whole.
pub fn write(p: &Path, t: &Text, enc: Enc, eol: Eol) -> Result<Stamp, String> {
    // Through a link the file behind it is meant
    let to = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let put = |mut f: File| -> Result<(), String> { fill(&mut f, t, enc, eol)?; f.sync_all().map_err(|e| e.to_string()) };
    let old = fs::metadata(&to).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) { return Err("This file is read-only. Save it under another name.".into()); }
    let beside = to.with_file_name(format!("{}.{}.tmp", to.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    // A file with two names has to stay the same file
    let alone = old.is_none() || links(&to) < 2;
    if alone && let Ok(f) = File::options().write(true).create_new(true).open(&beside) {
        if let Err(e) = put(f) { let _ = fs::remove_file(&beside); return Err(e); }
        let done = if old.is_some() { unsafe { ReplaceFileW(&HSTRING::from(to.as_path()), &HSTRING::from(beside.as_path()), None, REPLACEFILE_IGNORE_MERGE_ERRORS, None, None) }.is_ok() } else { fs::rename(&beside, &to).is_ok() };
        if done { return Ok(stamp(&to)); }
        let _ = fs::remove_file(&beside);
    }
    // No new files in this folder, or something holds the old one: straight into it. First whether that is possible at all, as opening it empties it
    if let Some(e) = lost(t, enc) { return Err(e); }
    // Hidden files can be written to, but not made anew
    let f = File::options().write(true).create(old.is_none()).open(&to).map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { "Windows does not let you write here. Save it in another folder.".to_string() } else { e.to_string() })?;
    f.set_len(0).map_err(|e| e.to_string())?;
    put(f)?;
    Ok(stamp(&to))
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
    let mut put = |b: &[u8]| f.write_all(b).map_err(|e| e.to_string());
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
    f.flush().map_err(|e| e.to_string())
}
/// The whole text with other line ends.
pub fn turned(t: &Text, eol: Eol) -> Text {
    let mut new = Text::default();
    let mut full = String::new();
    for p in t.pieces() {
        full.push_str(p);
        // A line end can lie on both sides of the cut
        let wait = full.ends_with('\r').then(|| full.pop()).flatten();
        let s = full.replace("\r\n", "\n");
        new.push(&if eol == Eol::Crlf { s.replace('\n', "\r\n") } else { s });
        full.clear();
        full.extend(wait);
    }
    new.push(&full);
    new
}
/// A file that lies only in the cloud. Looking into it would fetch it.
pub fn away(p: &Path) -> bool { fs::metadata(p).is_ok_and(|m| m.file_attributes() & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0) }
/// A path as Windows writes it, whatever was typed.
pub fn full(p: &str) -> PathBuf { let p = PathBuf::from(p.trim().trim_matches('"').replace('/', "\\")); std::path::absolute(&p).unwrap_or(p) }

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("antibloat-{name}-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); d }
    /// Every file comes back as it was, whatever is in it.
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
        // Each byte there is, in the western code page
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
        // With a second name it stays one file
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
    #[test]
    fn other_line_ends() {
        let s = "one\r\ntwo\nthree\r\n".repeat(4000);
        let one = |e| turned(&Text::from(s.as_str()), e).pieces().collect::<String>();
        assert!(one(Eol::Lf) == s.replace("\r\n", "\n") && one(Eol::Crlf) == s.replace("\r\n", "\n").replace('\n', "\r\n"));
    }
}
