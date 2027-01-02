//! Clipboard history: text, files, images. In memory only, except pinned texts if wanted. Entries marked as confidential by password managers are ignored.
use super::search::score;
use crate::{config::{self, cfg}, ui::sign};
use std::{cell::{Cell, RefCell}, rc::Rc};
use windows::{Win32::{Foundation::*, System::{DataExchange::*, Memory::*}, UI::Shell::{DragQueryFileW, HDROP}}, core::w};

#[derive(Clone, PartialEq)]
enum What { Text(String), Files(Vec<String>), /** CF_DIB */ Picture(Vec<u8>, i32, i32) }
#[derive(Clone)]
pub struct Clip { pub id: u64, /** Can be megabytes, and lists of these are made for every letter that is typed */ what: Rc<What>, pinned: bool }
const MOST: usize = 200;
const BYTES: usize = 20 << 20;
const DIB: u32 = 8;
const TEXT: u32 = 13;
const FILES: u32 = 15;

thread_local! {
    static LIST: RefCell<Vec<Clip>> = const { RefCell::new(vec![]) }; // the newest first
    static NEXT: Cell<u64> = const { Cell::new(1) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static KEEPS: Cell<bool> = const { Cell::new(false) };
}
impl Clip {
    fn size(&self) -> usize { match &*self.what { What::Text(s) => s.len(), What::Files(l) => l.iter().map(|f| f.len()).sum(), What::Picture(d, ..) => d.len() } }
    pub fn title(&self) -> String {
        let s = match &*self.what { What::Text(s) => s.split_whitespace().take(24).collect::<Vec<_>>().join(" "), What::Files(l) => l.iter().map(|f| f.rsplit('\\').next().unwrap_or(f)).take(4).collect::<Vec<_>>().join(", "), What::Picture(..) => "Picture".into() };
        if s.chars().count() > 90 { s.chars().take(90).collect() } else { s }
    }
    pub fn about(&self) -> String {
        let s = match &*self.what {
            What::Text(s) => { let (n, l) = (s.chars().count(), s.lines().count()); if l > 1 { format!("{l} lines") } else if n == 1 { "1 character".into() } else { format!("{n} characters") } }
            What::Files(l) => if l.len() == 1 { "File".into() } else { format!("{} files", l.len()) },
            What::Picture(_, w, h) => format!("{w} \u{D7} {h}"),
        };
        if self.pinned { format!("{s}, pinned") } else { s }
    }
    pub fn sign(&self) -> &'static str { match &*self.what { _ if self.pinned => sign::PIN, What::Text(s) if s.starts_with("http") => "\u{E71B}", What::Text(_) => "\u{E8D2}", What::Files(_) => sign::FOLDER, What::Picture(..) => "\u{E91B}" } }
    fn words(&self) -> String { match &*self.what { What::Text(s) => s.chars().take(4000).collect::<String>().to_lowercase(), What::Files(l) => l.join(" ").to_lowercase(), What::Picture(..) => "picture image".into() } }
}
/// As the two switches say
pub fn want(on: bool, hub: HWND) {
    let keeps = on && cfg().on("clips_keep");
    // Nothing stays on the disk that they do not allow
    if !keeps { let _ = std::fs::remove_file(file()); }
    let before = KEEPS.replace(keeps);
    if ON.replace(on) == on { if keeps && !before { keep(); } return; }
    if !on { return end(hub); }
    load();
    if !crate::DRY { let _ = unsafe { AddClipboardFormatListener(hub) }; heard(hub); }
}
/// The desktop closes, or this is switched off. The file of what is pinned stays for the next start.
pub fn end(hub: HWND) { ON.set(false); if !crate::DRY { let _ = unsafe { RemoveClipboardFormatListener(hub) }; } LIST.with_borrow_mut(|l| l.clear()); }
pub fn heard(hub: HWND) {
    if crate::DRY || !ON.get() { return; }
    unsafe {
        // Another program may still hold the clipboard
        if (0..5).all(|n| { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(8)); } OpenClipboard(Some(hub)).is_err() }) { return; }
        let what = read();
        let _ = CloseClipboard();
        if let Some(w) = what { add(w); }
    }
}
unsafe fn bytes(f: u32) -> Option<Vec<u8>> {
    unsafe {
        let g = HGLOBAL(GetClipboardData(f).ok()?.0);
        let n = GlobalSize(g);
        if n == 0 || n > BYTES / 2 { return None; }
        let p = GlobalLock(g) as *const u8;
        if p.is_null() { return None; }
        let v = std::slice::from_raw_parts(p, n).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}
/// With the clipboard open, so that nothing else can come in between the question and the answer
unsafe fn read() -> Option<What> {
    unsafe {
        // Password managers mark what is confidential. Its content is not read.
        for f in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] { if IsClipboardFormatAvailable(RegisterClipboardFormatW(f)).is_ok() { return None; } }
        let may = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(may).is_ok() && bytes(may).is_some_and(|b| b.first() == Some(&0)) { return None; }
        if IsClipboardFormatAvailable(FILES).is_ok() && let Ok(h) = GetClipboardData(FILES) {
            let d = HDROP(h.0);
            let l: Vec<String> = (0..DragQueryFileW(d, u32::MAX, None).min(500)).map(|i| { let mut b = vec![0u16; DragQueryFileW(d, i, None) as usize + 1]; let n = DragQueryFileW(d, i, Some(&mut b)) as usize; String::from_utf16_lossy(&b[..n]) }).collect();
            return (!l.is_empty()).then_some(What::Files(l));
        }
        if IsClipboardFormatAvailable(TEXT).is_ok() {
            let b = bytes(TEXT)?;
            let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            let s = String::from_utf16_lossy(&u);
            return (!s.trim().is_empty()).then_some(What::Text(s));
        }
        if IsClipboardFormatAvailable(DIB).is_ok() {
            let b = bytes(DIB)?;
            let n = |at: usize| i32::from_le_bytes(b.get(at..at + 4).and_then(|x| x.try_into().ok()).unwrap_or_default());
            return (b.len() > 40).then(|| What::Picture(b.clone(), n(4), n(8).saturating_abs()));
        }
        None
    }
}
fn add(what: What) {
    LIST.with_borrow_mut(|l| {
        let old = l.iter().position(|c| *c.what == what).map(|n| l.remove(n));
        let c = old.unwrap_or_else(|| Clip { id: NEXT.replace(NEXT.get() + 1), what: Rc::new(what), pinned: false });
        l.insert(0, c);
        while l.len() > MOST || l.iter().map(Clip::size).sum::<usize>() > BYTES { let Some(n) = l.iter().rposition(|c| !c.pinned) else { break }; if n == 0 { break; } l.remove(n); }
    });
}
pub fn found(q: &str) -> Vec<Clip> {
    LIST.with_borrow(|l| { let mut v: Vec<Clip> = l.iter().filter(|c| q.is_empty() || { let w = c.words(); w.contains(q) || score(&w.chars().take(80).collect::<String>(), q) > 100 }).cloned().collect(); v.sort_by_key(|c| !c.pinned); v })
}
/// Plain text, without formatting
pub fn back(id: u64, me: HWND) -> bool {
    let Some(c) = LIST.with_borrow(|l| l.iter().find(|c| c.id == id).cloned()) else { return false };
    if crate::DRY { return true; }
    let (f, data): (u32, Vec<u8>) = match &*c.what {
        What::Text(s) => return crate::ui::field::copy(me, s),
        What::Files(l) => {
            // DROPFILES header, then the paths, double null terminated
            let mut d: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
            for f in l { d.extend(f.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)); }
            d.extend([0, 0]);
            (FILES, d)
        }
        What::Picture(d, ..) => (DIB, d.clone()),
    };
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() { return false; }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(g);
        if OpenClipboard(Some(me)).is_err() { let _ = GlobalFree(Some(g)); return false; }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(f, Some(HANDLE(g.0))).is_ok();
        if !ok { let _ = GlobalFree(Some(g)); }
        let _ = CloseClipboard();
        ok
    }
}
pub fn pinned(id: u64) -> bool { LIST.with_borrow(|l| l.iter().any(|c| c.id == id && c.pinned)) }
pub fn pin(id: u64, on: bool) { LIST.with_borrow_mut(|l| if let Some(c) = l.iter_mut().find(|c| c.id == id) { c.pinned = on; }); keep(); }
pub fn forget(id: Option<u64>) { LIST.with_borrow_mut(|l| match id { Some(id) => l.retain(|c| c.id != id), None => l.retain(|c| c.pinned) }); keep(); }

fn file() -> std::path::PathBuf {
    // Tests run beside each other
    #[cfg(test)]
    { config::home().join(format!("clips {:?}", std::thread::current().id())) }
    #[cfg(not(test))]
    { config::home().join("clips") }
}
/// DPAPI. `true`: decrypt.
fn locked(b: &[u8], open: bool) -> Option<Vec<u8>> {
    use windows::Win32::Security::Cryptography::*;
    let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if open { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?; } else { CryptProtectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?; }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(o.pbData as _)));
        Some(v)
    }
}
fn keep() {
    let l: Vec<String> = if cfg().on("clips_keep") { LIST.with_borrow(|l| l.iter().filter(|c| c.pinned).filter_map(|c| if let What::Text(s) = &*c.what { Some(s.clone()) } else { None }).collect()) } else { vec![] };
    if l.is_empty() { let _ = std::fs::remove_file(file()); return; }
    if let Some(b) = serde_json::to_vec(&l).ok().and_then(|b| locked(&b, false)) && std::fs::create_dir_all(config::home()).is_ok() { let _ = config::write_whole(&file(), &b); }
}
fn load() {
    if !cfg().on("clips_keep") { return; }
    let l: Vec<String> = std::fs::read(file()).ok().and_then(|b| locked(&b, true)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for s in l.into_iter().rev() { add(What::Text(s)); LIST.with_borrow_mut(|l| l[0].pinned = true); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_order_and_limits() {
        LIST.with_borrow_mut(|l| l.clear());
        for n in 0..300 { add(What::Text(format!("text number {n}"))); }
        assert_eq!((found("").len(), found("")[0].title()), (MOST, "text number 299".into()));
        let id = found("number 150")[0].id;
        pin(id, true);
        add(What::Text("text number 200".into()));
        assert_eq!(found("").iter().filter(|c| c.title() == "text number 200").count(), 1, "copied again is no second one");
        assert_eq!((found("")[0].id, found("")[1].title()), (id, "text number 200".into()));
        for n in 0..12 { add(What::Picture(vec![n; 3 << 20], 1024, 768)); }
        assert!(LIST.with_borrow(|l| l.iter().map(Clip::size).sum::<usize>()) <= BYTES && pinned(id), "the pinned one stays");
        add(What::Files(vec![r"C:\a\one.txt".into(), r"C:\a\two.txt".into()]));
        let f = &found("two.txt")[0];
        assert_eq!((f.title(), f.about()), ("one.txt, two.txt".into(), "2 files".into()));
        assert!(back(id, HWND::default()) && !back(999_999, HWND::default()));
        forget(None);
        assert_eq!(found("").len(), 1);
        forget(Some(id));
        assert!(found("").is_empty());
        for s in crate::monkey::ODD { add(What::Text(s.into())); }
        for c in found("") { let _ = (c.title(), c.about(), c.sign()); }
    }
    /// Quitting threw them away, and switching it off left them on the disk
    #[test]
    fn pinned_texts_outlive_the_desktop() {
        let (none, there) = (HWND::default(), || std::fs::read(file()).ok());
        for k in ["clips", "clips_keep"] { config::set_for_test(k, "on"); }
        want(true, none);
        add(What::Text("not pinned".into()));
        add(What::Text("my street 5".into()));
        pin(found("street")[0].id, true);
        end(none);
        assert!(found("").is_empty() && there().is_some_and(|b| !b.windows(6).any(|w| w == b"street")), "locked in its file");
        want(true, none);
        assert_eq!(found("").iter().map(Clip::title).collect::<Vec<_>>(), ["my street 5"]);
        config::set_for_test("clips_keep", "off");
        want(true, none);
        assert!(there().is_none() && found("").len() == 1, "gone from the disk at once, and still here");
        config::set_for_test("clips_keep", "on");
        want(true, none);
        assert!(there().is_some());
        want(false, none);
        assert!(there().is_none() && found("").is_empty());
    }
    #[test]
    fn only_this_user_can_open_it() {
        let b = locked(b"a text", false).unwrap();
        assert!(!b.windows(6).any(|w| w == b"a text") && locked(&b, true).unwrap() == b"a text");
        assert!(locked(b"nonsense", true).is_none());
    }
}
