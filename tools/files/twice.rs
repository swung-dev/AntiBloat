//! Duplicate finder: size, then the first bytes, then a full SHA-256. Nothing is preselected and one copy always stays.
use super::{paint::Kit, *};
use std::{collections::HashMap, io::Read, sync::{Arc, atomic::AtomicBool}};

pub(super) struct Same { pub size: u64, pub files: Vec<(PathBuf, u64, bool)> }
pub(super) struct Twice { pub at: PathBuf, pub done: bool, pub seen: usize, pub list: Vec<Same>, pub scroll: f32, stop: Arc<AtomicBool> }
impl Drop for Twice { fn drop(&mut self) { self.stop.store(true, SeqCst); } }
/// w: Box<News>
pub(super) enum News { Seen(usize), Found(Vec<Same>) }

pub(super) fn sum(p: &Path, most: u64, on: &dyn Fn() -> bool) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::*;
    struct H(BCRYPT_HASH_HANDLE);
    impl Drop for H { fn drop(&mut self) { unsafe { let _ = BCryptDestroyHash(self.0); } } }
    let mut f = std::fs::File::open(p).ok()?.take(most);
    let mut h = H(BCRYPT_HASH_HANDLE::default());
    unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h.0, None, None, 0).ok().ok()?; }
    let mut b = vec![0u8; 256 << 10];
    loop {
        if !on() { return None; }
        let n = f.read(&mut b).ok()?;
        if n == 0 { break; }
        unsafe { BCryptHashData(h.0, &b[..n], 0).ok().ok()?; }
    }
    let mut o = [0u8; 32];
    unsafe { BCryptFinishHash(h.0, &mut o, 0).ok().ok()?; }
    Some(o)
}
/// Hard links to the same file don't count
fn own_number(p: &Path) -> Option<(u32, u64)> {
    use std::os::windows::io::AsRawHandle;
    let f = std::fs::File::open(p).ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle() as _), &mut i).ok()?; }
    Some((i.dwVolumeSerialNumber, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64))
}
pub(super) fn look(at: &Path, on: &dyn Fn() -> bool, tell: &dyn Fn(usize)) -> Vec<Same> {
    use std::os::windows::fs::MetadataExt;
    let mut by: HashMap<u64, Vec<(PathBuf, u64)>> = HashMap::new();
    let (home, theirs) = (std::env::var_os("USERPROFILE").map(PathBuf::from), over::theirs());
    let (mut todo, mut seen) = (vec![at.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        if !on() { return vec![]; }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            // Skip links, and cloud-only files that would have to be downloaded
            if m.file_type().is_symlink() || list::cloud(m.file_attributes()) || m.file_attributes() & FILE_ATTRIBUTE_SYSTEM.0 != 0 { continue; }
            // In the profile only the folders of the user, not what programs keep there. A program needs its copy, so theirs are left out as well.
            if m.is_dir() && (home.as_deref() == e.path().parent() && (e.file_name() == "AppData" || e.file_name().to_string_lossy().starts_with('.')) || theirs.iter().any(|t| t.as_os_str().eq_ignore_ascii_case(e.path().as_os_str()))) { continue; }
            if m.is_dir() { todo.push(e.path()); } else if m.len() > 0 { by.entry(m.len()).or_default().push((e.path(), m.last_write_time())); seen += 1; if seen % 2000 == 0 { tell(seen); } }
        }
    }
    tell(seen);
    let mut out = vec![];
    let mut sizes: Vec<(u64, Vec<(PathBuf, u64)>)> = by.into_iter().filter(|x| x.1.len() > 1).collect();
    sizes.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (size, l) in sizes {
        let apart = |l: Vec<(PathBuf, u64)>, most: u64| -> Vec<Vec<(PathBuf, u64)>> { let mut m: HashMap<[u8; 32], Vec<(PathBuf, u64)>> = HashMap::new(); for f in l { if let Some(s) = sum(&f.0, most, on) { m.entry(s).or_default().push(f); } } m.into_values().filter(|v| v.len() > 1).collect() };
        for l in apart(l, 64 << 10) {
            for l in if size > 64 << 10 { apart(l, u64::MAX) } else { vec![l] } {
                let mut ids = HashSet::new();
                let mut files: Vec<(PathBuf, u64, bool)> = l.into_iter().filter(|f| own_number(&f.0).is_none_or(|n| ids.insert(n))).map(|(p, t)| (p, t, false)).collect();
                if files.len() < 2 { continue; }
                files.sort_by_key(|f| (std::cmp::Reverse(f.1), f.0.clone()));
                out.push(Same { size, files });
            }
        }
        if !on() { return vec![]; }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.size * (s.files.len() as u64 - 1)));
    out
}
const ROW: f32 = 25.0;
const HEAD: f32 = 32.0;
/// Offset of the hit ids
const FILES: usize = 1000;
impl Twice {
    fn rows(&self) -> impl Iterator<Item = (f32, usize, Option<usize>)> + '_ { let mut y = 0.0; self.list.iter().enumerate().flat_map(move |(g, s)| { let from = y; y += HEAD + s.files.len() as f32 * ROW + 8.0; std::iter::once((from, g, None)).chain((0..s.files.len()).map(move |n| (from + HEAD + n as f32 * ROW, g, Some(n)))) }) }
    fn tall(&self) -> f32 { self.list.iter().map(|s| HEAD + s.files.len() as f32 * ROW + 8.0).sum() }
    fn marked(&self) -> Vec<PathBuf> { self.list.iter().flat_map(|s| s.files.iter().filter(|f| f.2).map(|f| f.0.clone())).collect() }
    pub(super) fn gone(&mut self) { for s in &mut self.list { s.files.retain(|f| !f.2 || std::fs::symlink_metadata(&f.0).is_ok()); } self.list.retain(|s| s.files.len() > 1); }
    fn won(&self) -> u64 { self.list.iter().map(|s| s.size * s.files.iter().filter(|f| f.2).count() as u64).sum() }
    /// The last unmarked copy can't be marked
    fn mark(&mut self, g: usize, n: usize) { let f = &mut self.list[g].files; if f[n].2 || f.iter().filter(|x| !x.2).count() > 1 { f[n].2 ^= true; } }
}
impl Files {
    pub(super) fn twice_begin(&mut self, at: PathBuf) {
        let stop = Arc::new(AtomicBool::new(false));
        self.over = Some(over::Over::Twice(Box::new(Twice { at: at.clone(), done: false, seen: 0, list: vec![], scroll: 0.0, stop: stop.clone() })));
        let me = self.me.0 as isize;
        std::thread::spawn(move || {
            let post = |n: News| win::post(HWND(me as _), TWICE, Box::into_raw(Box::new(n)) as usize, 0);
            let l = look(&at, &|| !stop.load(SeqCst), &|n| post(News::Seen(n)));
            if !stop.load(SeqCst) { post(News::Found(l)); }
        });
        self.paint();
    }
    pub(super) fn twice_news(&mut self, n: News) { if let Some(over::Over::Twice(w)) = &mut self.over { match n { News::Seen(n) => w.seen = n, News::Found(l) => (w.list, w.done) = (l, true) } self.paint(); } }
    pub(super) fn twice_scroll(&mut self, by: f32) { let h = self.area().h - 100.0; if let Some(over::Over::Twice(w)) = &mut self.over { w.scroll = (w.scroll - by * 75.0).clamp(0.0, (w.tall() - h).max(0.0)); } self.paint(); }
    pub(super) fn twice_act(&mut self, n: usize) {
        let Some(over::Over::Twice(w)) = &mut self.over else { return };
        match n {
            1 => for s in &mut w.list { for (i, f) in s.files.iter_mut().enumerate() { f.2 = i > 0; } },
            2 => for s in &mut w.list { for f in &mut s.files { f.2 = false; } },
            // Not twice while it runs. They leave the list when they have left the disk.
            3 if self.busy == 0 => { let l = w.marked(); if !l.is_empty() { self.job(Job::Delete(l, false)); } }
            n if n >= FILES => { let mut i = n - FILES; for g in 0..w.list.len() { let m = w.list[g].files.len(); if i < m { w.mark(g, i); break; } i -= m; } }
            _ => {}
        }
        self.paint();
    }
    pub(super) fn paint_twice(&self, k: &Kit, w: &Twice, a: Rect) {
        let (c, t) = (k.c, k.t);
        let waste: u64 = w.list.iter().map(|s| s.size * (s.files.len() as u64 - 1)).sum();
        k.head(a, "\u{E8C8}", "Duplicates", &if w.done { if w.list.is_empty() { "No duplicates found".into() } else { format!("{} files more than once, {} could be free", w.list.len(), list::size_text(waste)) } } else { format!("Comparing {} files", w.seen) });
        let body = rect(a.x, a.y + 46.0, a.w, a.h - 46.0 - 48.0);
        c.clipped(body, || {
            let mut at = 0;
            for (y, g, n) in w.rows() {
                let y = body.y + y - w.scroll;
                let s = &w.list[g];
                let Some(n) = n else { if y + HEAD > body.y && y < body.bottom() { k.say(&format!("{}, {} times", list::size_text(s.size), s.files.len()), rect(a.x + 14.0, y + 6.0, a.w - 28.0, 24.0), medium(12.5), t.strong); } continue };
                let id = Hit::Over(FILES + at);
                at += 1;
                if y + ROW < body.y || y > body.bottom() { continue; }
                let (p, time, on) = &s.files[n];
                let r = rect(a.x + 8.0, y, a.w - 18.0, ROW - 1.0);
                if k.over(&id) { c.round(r, k.round(7.0), t.fold); }
                let b = rect(r.x + 6.0, r.y + 5.0, 14.0, 14.0);
                if *on { c.round(b, 4.0, t.bad); c.glyph(sign::BIN, b, 8.5, Color(0xFFFFFF, 1.0)); } else { c.edge(b, 4.0, t.faint, 1.2); }
                let from = p.strip_prefix(&w.at).unwrap_or(p).to_string_lossy();
                k.say(&from, rect(r.x + 30.0, r.y, r.w - 170.0, r.h), text(12.5), if *on { t.ash } else { t.text });
                c.text(&list::time_text(*time), rect(r.right() - 136.0, r.y, 130.0, r.h), text(11.5), t.ash, Align::Right);
                k.hot(r, id);
            }
        });
        let fy = a.bottom() - 48.0;
        c.fill(rect(a.x + 14.0, fy, a.w - 28.0, 1.0), t.line);
        if !w.list.is_empty() {
            let x = k.chip("Mark all but the newest", a.x + 14.0, fy + 11.0, false, Hit::Over(1));
            if !w.marked().is_empty() { k.chip("Mark none", x + 6.0, fy + 11.0, false, Hit::Over(2)); }
            let n = w.marked().len();
            k.main(&if n == 0 { "Nothing marked".to_string() } else { format!("Delete {n}, {}", list::size_text(w.won())) }, a.right() - 14.0, fy + 9.0, n > 0, Hit::Over(3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_what_is_the_same() {
        let d = std::env::temp_dir().join(format!("hyper-twice-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let long = vec![7u8; 200 << 10];
        let mut other = long.clone();
        *other.last_mut().unwrap() = 8; // the same size and beginning, and still another file
        for (n, b) in [("a.bin", &long), ("sub/b.bin", &long), ("c.bin", &other), ("small1", &vec![1, 2, 3]), ("small2", &vec![1, 2, 3]), ("sub/small3", &vec![1, 2, 3]), ("small4", &vec![3, 2, 1]), ("empty1", &vec![]), ("empty2", &vec![])] { std::fs::write(d.join(n), b).unwrap(); }
        std::fs::hard_link(d.join("c.bin"), d.join("c-again.bin")).unwrap();
        let l = look(&d, &|| true, &|_| {});
        assert_eq!(l.iter().map(|s| (s.size, s.files.len())).collect::<Vec<_>>(), [(200 << 10, 2), (3, 3)], "a second name for one file is no copy");
        assert!(l.iter().all(|s| s.files.iter().all(|f| !f.2)), "nothing is marked by itself");
        let mut w = Twice { at: d.clone(), done: true, seen: 0, list: l, scroll: 0.0, stop: Arc::new(AtomicBool::new(false)) };
        for n in 0..3 { w.mark(1, n); }
        assert_eq!((w.marked().len(), w.won()), (2, 6), "one of each stays");
        w.mark(1, 0); w.mark(1, 2);
        assert_eq!(w.marked().len(), 2);
        // Only one of them could be deleted
        let l = w.marked();
        std::fs::remove_file(&l[0]).unwrap();
        w.gone();
        assert_eq!((w.list.len(), w.marked()), (2, vec![l[1].clone()]), "what is still there stays in the list");
        std::fs::remove_file(&l[1]).unwrap();
        w.gone();
        assert_eq!(w.list.len(), 1, "one alone is no duplicate");
        assert!(look(&d, &|| false, &|_| {}).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}
