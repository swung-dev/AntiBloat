//! Bookmarks and history of other browsers, when somebody asks for them. Passwords and sign-ins stay where they are: browsers lock them against other programs.
use super::store::{Mark, Visit};
use std::{ffi::{CString, c_char, c_int, c_void}, path::{Path, PathBuf}};
use windows::{Win32::System::LibraryLoader::*, core::{s, w}};

#[derive(Clone, Debug)]
pub struct From { pub name: String, folder: PathBuf, fox: bool }
#[derive(Default)]
pub struct Got { pub marks: Vec<Mark>, pub visits: Vec<Visit>, pub bad: Option<String> }

pub fn find() -> Vec<From> {
    if crate::DRY { return vec![]; }
    let at = |v: &str, p: &str| PathBuf::from(std::env::var_os(v).unwrap_or_default()).join(p);
    let mut l = vec![];
    for (name, d) in [("Brave", at("LOCALAPPDATA", r"BraveSoftware\Brave-Browser\User Data")), ("Chrome", at("LOCALAPPDATA", r"Google\Chrome\User Data")), ("Edge", at("LOCALAPPDATA", r"Microsoft\Edge\User Data")), ("Vivaldi", at("LOCALAPPDATA", r"Vivaldi\User Data")), ("Opera", at("APPDATA", r"Opera Software\Opera Stable")), ("Opera GX", at("APPDATA", r"Opera Software\Opera GX Stable"))] {
        let mut p: Vec<PathBuf> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("Bookmarks").is_file() || p.join("History").is_file()).collect();
        if d.join("Bookmarks").is_file() { p.insert(0, d.clone()); }
        p.sort();
        let many = p.len() > 1;
        for f in p { l.push(From { name: if many { format!("{name}, {}", f.file_name().unwrap_or_default().to_string_lossy()) } else { name.into() }, folder: f, fox: false }); }
    }
    for e in std::fs::read_dir(at("APPDATA", r"Mozilla\Firefox\Profiles")).into_iter().flatten().flatten() { if e.path().join("places.sqlite").is_file() { l.push(From { name: "Firefox".into(), folder: e.path(), fox: true }); } }
    l
}
pub fn bring(f: &From) -> Got {
    let mut g = Got::default();
    if f.fox {
        match rows(&f.folder.join("places.sqlite"), "SELECT url, title, visit_count, last_visit_date / 1000000 FROM moz_places WHERE visit_count > 0 AND hidden = 0 ORDER BY last_visit_date DESC LIMIT 6000") { Ok(l) => g.visits = visits(l), Err(e) => g.bad = Some(e) }
        if let Ok(l) = rows(&f.folder.join("places.sqlite"), "SELECT p.url, b.title, 0, 0 FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk WHERE b.type = 1") { g.marks = l.into_iter().filter(|r| r.0.starts_with("http")).map(|r| Mark { url: r.0, title: r.1, folder: "Firefox".into() }).collect(); }
        return g;
    }
    if let Some(v) = std::fs::read(f.folder.join("Bookmarks")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) { g.marks = chromium(&v); }
    // Counted from 1601, in millionths of a second
    let h = f.folder.join("History");
    if h.is_file() { match rows(&h, "SELECT url, title, visit_count, last_visit_time / 1000000 - 11644473600 FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT 6000") { Ok(l) => g.visits = visits(l), Err(e) => g.bad = Some(e) } }
    g
}
type Row = (String, String, i64, i64);
fn visits(l: Vec<Row>) -> Vec<Visit> { l.into_iter().rev().filter(|r| r.0.starts_with("http") && r.0.len() < 2000).map(|r| Visit { url: r.0, title: r.1, count: r.2.clamp(1, 1000) as u32, last: r.3.max(0) as u64 }).collect() }
/// The bar goes on the bar, everything else into folders
fn chromium(v: &serde_json::Value) -> Vec<Mark> {
    fn walk(v: &serde_json::Value, folder: &str, l: &mut Vec<Mark>, deep: usize) {
        for c in v["children"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            if c["type"] == "folder" { if deep < 12 { walk(c, &if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") }, l, deep + 1); } } else if let Some(u) = c["url"].as_str().filter(|u| u.starts_with("http")) { l.push(Mark { url: u.into(), title: name.into(), folder: folder.into() }); }
        }
    }
    let mut l = vec![];
    walk(&v["roots"]["bookmark_bar"], "", &mut l, 0);
    for (k, n) in [("other", "Others"), ("synced", "Phone")] { walk(&v["roots"][k], n, &mut l, 0); }
    l
}
/// Reads a copy, because an open browser holds its own file. The SQLite is the one of Windows.
fn rows(f: &Path, ask: &str) -> Result<Vec<Row>, String> {
    let copy = std::env::temp_dir().join(format!("antibloat-{}.db", std::process::id()));
    std::fs::copy(f, &copy).map_err(|_| "The other browser holds its files. Close it and try again".to_string())?;
    let wal = |p: &Path| PathBuf::from(format!("{}-wal", p.display()));
    // What was not written into the file yet
    let _ = std::fs::copy(wal(f), wal(&copy));
    let r = read(&copy, ask);
    for p in [copy.clone(), wal(&copy), PathBuf::from(format!("{}-shm", copy.display()))] { let _ = std::fs::remove_file(p); }
    r.ok_or_else(|| "The history of this browser could not be read".to_string())
}
fn read(f: &Path, ask: &str) -> Option<Vec<Row>> {
    type P = *mut c_void;
    unsafe {
        let lib = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! f { ($n:literal, $t:ty) => { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(GetProcAddress(lib, s!($n))?) }; }
        let open = f!("sqlite3_open", unsafe extern "system" fn(*const c_char, *mut P) -> c_int);
        let make = f!("sqlite3_prepare_v2", unsafe extern "system" fn(P, *const c_char, c_int, *mut P, *mut *const c_char) -> c_int);
        let step = f!("sqlite3_step", unsafe extern "system" fn(P) -> c_int);
        let text = f!("sqlite3_column_text", unsafe extern "system" fn(P, c_int) -> *const c_char);
        let number = f!("sqlite3_column_int64", unsafe extern "system" fn(P, c_int) -> i64);
        let done = f!("sqlite3_finalize", unsafe extern "system" fn(P) -> c_int);
        let close = f!("sqlite3_close", unsafe extern "system" fn(P) -> c_int);
        let (mut db, mut q) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (path, ask) = (CString::new(f.to_string_lossy().as_bytes()).ok()?, CString::new(ask).ok()?);
        let ok = open(path.as_ptr(), &mut db) == 0 && make(db, ask.as_ptr(), -1, &mut q, std::ptr::null_mut()) == 0;
        let mut l = vec![];
        let s = |n| { let p = text(q, n); if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p).to_string_lossy().to_string() } };
        // 100: there is another line
        while ok && step(q) == 100 { l.push((s(0), s(1), number(q, 2), number(q, 3))); }
        if !q.is_null() { done(q); }
        if !db.is_null() { close(db); }
        ok.then_some(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_stay_folders() {
        let v = serde_json::json!({ "roots": { "bookmark_bar": { "children": [ { "type": "url", "name": "A", "url": "https://a.example/" }, { "type": "folder", "name": "Work", "children": [ { "type": "url", "name": "B", "url": "https://b.example/" }, { "type": "folder", "name": "Old", "children": [ { "type": "url", "name": "C", "url": "https://c.example/" }, { "type": "url", "name": "no", "url": "chrome://settings" } ] } ] } ] }, "other": { "children": [ { "type": "url", "name": "D", "url": "http://d.example/" } ] } } });
        assert_eq!(chromium(&v).iter().map(|m| (m.title.as_str(), m.folder.as_str())).collect::<Vec<_>>(), [("A", ""), ("B", "Work"), ("C", "Work/Old"), ("D", "Others")]);
        assert!(chromium(&serde_json::json!({})).is_empty());
    }
    /// A database of our own, made with the SQLite of Windows
    #[test]
    fn reads_a_history() {
        let f = std::env::temp_dir().join(format!("antibloat-hist-{}", std::process::id()));
        let _ = std::fs::remove_file(&f);
        for q in ["CREATE TABLE urls(url TEXT, title TEXT, visit_count INT, last_visit_time INT, hidden INT)", "INSERT INTO urls VALUES('https://a.example/','\u{00dc}ber uns',3,13412345678000000,0),('chrome://x','x',1,1,0),('https://b.example/',NULL,1,13412345600000000,0)"] { assert!(read(&f, q).is_some()); }
        let l = visits(rows(&f, "SELECT url, title, visit_count, last_visit_time / 1000000 - 11644473600 FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT 6000").unwrap());
        assert_eq!(l.iter().map(|v| (v.url.as_str(), v.title.as_str(), v.count, v.last)).collect::<Vec<_>>(), [("https://b.example/", "", 1, 1_767_872_000), ("https://a.example/", "\u{00dc}ber uns", 3, 1_767_872_078)]);
        assert!(rows(Path::new(r"C:\no such file"), "SELECT 1").is_err());
        std::fs::remove_file(f).unwrap();
    }
}
