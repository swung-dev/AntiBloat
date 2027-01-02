//! Disk usage as a treemap.
use super::{paint::Kit, *};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize}};

#[derive(Default, Debug, Clone)]
pub(super) struct Node { pub name: String, pub size: u64, pub dir: bool, pub files: u32, pub kids: Vec<Node>, /** Access denied */ pub shut: bool }
pub(super) struct Space { pub at: PathBuf, pub root: Option<Node>, /** Path from the root to the shown folder */ pub way: Vec<usize>, pub seen: Arc<AtomicUsize>, stop: Arc<AtomicBool>, /** Rectangles with their path */ pub areas: Vec<(Rect, Vec<usize>)>, /** On its way into the bin */ asked: Vec<PathBuf> }
impl Drop for Space { fn drop(&mut self) { self.stop.store(true, SeqCst); } }
/// Children beyond this are summed up, too small to see
const MOST: usize = 70;
/// Folders in folders beyond this are only counted
const DEEP: usize = 64;
const REST: &str = "Many small ones";

struct Walk<'a> { stop: &'a AtomicBool, seen: &'a AtomicUsize }
impl Walk<'_> {
    /// One folder: its files as a total, and its subfolders
    fn one(&self, d: &Path) -> (Vec<Node>, Vec<PathBuf>, bool) {
        use std::os::windows::fs::MetadataExt;
        let Ok(l) = std::fs::read_dir(d) else { return (vec![], vec![], true) };
        let (mut files, mut dirs) = (vec![], vec![]);
        for e in l.flatten() {
            let Ok(m) = e.metadata() else { continue };
            // Links and cloud-only files take no space here
            if m.file_type().is_symlink() || list::cloud(m.file_attributes()) { continue; }
            if m.is_dir() { dirs.push(e.path()); } else { files.push(Node { name: e.file_name().to_string_lossy().to_string(), size: m.len(), files: 1, ..Default::default() }); }
        }
        self.seen.fetch_add(files.len(), SeqCst);
        (files, dirs, false)
    }
    fn all(&self, d: &Path, deep: usize) -> Node {
        if self.stop.load(SeqCst) { return Node::default(); }
        if deep > DEEP { return Node { name: named(d), size: list::weigh(d, &|| !self.stop.load(SeqCst)), dir: true, ..Default::default() }; }
        let (files, dirs, shut) = self.one(d);
        let kids = dirs.iter().map(|d| self.all(d, deep + 1)).chain(files).collect();
        closed(named(d), kids, shut)
    }
}
fn named(d: &Path) -> String { d.file_name().map_or_else(|| d.to_string_lossy().to_string(), |n| n.to_string_lossy().to_string()) }
/// Sums up a folder and keeps its largest children
fn closed(name: String, mut kids: Vec<Node>, shut: bool) -> Node {
    let (size, files) = (kids.iter().map(|k| k.size).sum(), kids.iter().map(|k| k.files).sum());
    kids.sort_by_key(|k| std::cmp::Reverse(k.size));
    kids.retain(|k| k.size > 0 || k.shut);
    if kids.len() > MOST { let rest = kids.split_off(MOST); let n = Node { name: REST.into(), size: rest.iter().map(|k| k.size).sum(), files: rest.iter().map(|k| k.files).sum(), ..Default::default() }; kids.push(n); }
    kids.shrink_to_fit();
    Node { name, size, dir: true, files, kids, shut }
}
/// The first two levels are spread over threads
pub(super) fn scan(at: &Path, stop: &AtomicBool, seen: &AtomicUsize) -> Node {
    let w = Walk { stop, seen };
    let (files, dirs, shut) = w.one(at);
    let firsts: Vec<(Vec<Node>, Vec<PathBuf>, bool)> = dirs.iter().map(|d| w.one(d)).collect();
    let todo: Vec<(usize, &PathBuf)> = firsts.iter().enumerate().flat_map(|(n, f)| f.1.iter().map(move |d| (n, d))).collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Vec<Node>>> = Mutex::new(dirs.iter().map(|_| vec![]).collect());
    let many = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    std::thread::scope(|s| for _ in 0..many { s.spawn(|| while let Some((n, d)) = todo.get(next.fetch_add(1, SeqCst)) { let r = w.all(d, 2); if let Ok(mut l) = done.lock() { l[*n].push(r); } }); });
    let done = done.into_inner().unwrap_or_default();
    let kids = dirs.iter().zip(firsts).zip(done).map(|((d, (files, _, shut)), more)| closed(named(d), files.into_iter().chain(more).collect(), shut)).chain(files).collect();
    closed(at.to_string_lossy().to_string(), kids, shut)
}
/// Squarified treemap. Sizes in descending order.
pub(super) fn cut(sizes: &[f64], r: Rect) -> Vec<Rect> {
    let sum: f64 = sizes.iter().sum();
    if sum <= 0.0 || r.w <= 0.0 || r.h <= 0.0 { return sizes.iter().map(|_| Rect { w: 0.0, h: 0.0, ..r }).collect(); }
    let k = r.w as f64 * r.h as f64 / sum;
    let (mut out, mut left, mut i) = (Vec::with_capacity(sizes.len()), r, 0);
    while i < sizes.len() {
        let side = left.w.min(left.h) as f64;
        if side < 0.5 { out.extend(sizes[i..].iter().map(|_| Rect { w: 0.0, h: 0.0, ..left })); break; }
        // Add to the row while the aspect ratio improves
        let worst = |a: f64, max: f64, min: f64| (side * side * max / (a * a)).max(a * a / (side * side * min.max(1e-9)));
        let (mut n, mut area) = (1, sizes[i] * k);
        while i + n < sizes.len() { let more = area + sizes[i + n] * k; if worst(more, sizes[i] * k, sizes[i + n] * k) > worst(area, sizes[i] * k, sizes[i + n - 1] * k) { break; } area = more; n += 1; }
        let deep = (area / side) as f32;
        let across = left.w < left.h;
        let mut at = if across { left.x } else { left.y };
        for s in &sizes[i..i + n] { let long = (s * k / area.max(1e-9) * side) as f32; out.push(if across { rect(at, left.y, long, deep) } else { rect(left.x, at, deep, long) }); at += long; }
        if across { left.y += deep; left.h -= deep; } else { left.x += deep; left.w -= deep; }
        i += n;
    }
    out
}
/// 0 pictures, 1 video, 2 audio, 3 programs, 4 archives, 5 documents, 6 other
fn kind(n: &str) -> usize {
    match n.rsplit_once('.').map(|e| e.1.to_lowercase()).as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" | "raw" | "dng" | "cr2" | "nef" | "arw" | "psd" | "svg" | "ico" | "avif") => 0,
        Some("mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "ts" | "flv") => 1,
        Some("mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma") => 2,
        Some("exe" | "dll" | "sys" | "msi" | "node" | "so" | "pyd" | "ocx" | "lib" | "pdb") => 3,
        Some("zip" | "7z" | "rar" | "gz" | "iso" | "cab" | "tar" | "xz" | "vhdx" | "vmdk" | "pak" | "wim" | "esd" | "bin" | "dat") => 4,
        Some("pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "html" | "json" | "csv" | "xml" | "log") => 5,
        _ => 6,
    }
}
const KINDS: [&str; 7] = ["Pictures", "Videos", "Sound", "Programs", "Archives and data", "Documents", "Other"];
fn ink(n: usize, dark: bool) -> Color { let l: [u32; 7] = if dark { [0x4F9D69, 0x4A7FC1, 0xB0588E, 0xC0703A, 0x8A6BC0, 0xB59A3C, 0x5A6270] } else { [0x7CC596, 0x7FAEE8, 0xDE93C0, 0xEBA577, 0xB79CE6, 0xE3CB74, 0xB4BAC4] }; Color(l[n], 1.0) }

impl Space {
    pub fn here(&self) -> Option<&Node> { let mut n = self.root.as_ref()?; for i in &self.way { n = n.kids.get(*i)?; } Some(n) }
    fn at_way(&self, way: &[usize]) -> Option<(&Node, PathBuf)> { let mut n = self.here()?; let mut p = self.path(); for i in way { n = n.kids.get(*i)?; p.push(&n.name); } Some((n, p)) }
    pub fn path(&self) -> PathBuf { let mut p = self.at.clone(); let Some(mut n) = self.root.as_ref() else { return p }; for i in &self.way { let Some(k) = n.kids.get(*i) else { break }; p.push(&k.name); n = k; } p }
}
/// Offset of the hit ids
const AREAS: usize = 1000;
impl Files {
    pub(super) fn space_begin(&mut self, at: PathBuf) {
        let (stop, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        self.over = Some(over::Over::Space(Box::new(Space { at: at.clone(), root: None, way: vec![], seen: seen.clone(), stop: stop.clone(), areas: vec![], asked: vec![] })));
        let me = self.me.0 as isize;
        // Used space that couldn't be read
        let used = self.drives.iter().find(|d| d.path == at).map(|d| d.all.saturating_sub(d.free));
        std::thread::spawn(move || {
            let mut n = scan(&at, &stop, &seen);
            if let Some(u) = used && u > n.size + (u / 50) { let k = Node { name: "Not to be seen without administrator rights".into(), size: u - n.size, shut: true, ..Default::default() }; n.size = u; n.kids.push(k); n.kids.sort_by_key(|k| std::cmp::Reverse(k.size)); }
            if !stop.load(SeqCst) { win::post(HWND(me as _), SPACE, Box::into_raw(Box::new(n)) as usize, 0); }
        });
        win::timer(self.me, SCANS, 200);
        self.paint();
    }
    pub(super) fn space_done(&mut self, n: Node) { win::stop(self.me, SCANS); if let Some(over::Over::Space(s)) = &mut self.over { s.root = Some(n); s.way.clear(); } self.space_lay(); self.paint(); }
    pub(super) fn space_lay(&mut self) {
        if self.over.is_none() { return; }
        let a = self.area();
        let Some(over::Over::Space(s)) = &mut self.over else { return };
        let mut l = vec![];
        fn lay(n: &Node, r: Rect, way: &[usize], deep: usize, l: &mut Vec<(Rect, Vec<usize>)>) {
            let rs = cut(&n.kids.iter().map(|k| k.size as f64).collect::<Vec<_>>(), r);
            for (i, (k, r)) in n.kids.iter().zip(rs).enumerate() {
                if r.w < 3.0 || r.h < 3.0 { continue; }
                let mut w = way.to_vec();
                w.push(i);
                l.push((r, w.clone()));
                if k.dir && deep < 3 && r.w > 46.0 && r.h > 44.0 { lay(k, rect(r.x + 3.0, r.y + 20.0, r.w - 6.0, r.h - 23.0), &w, deep + 1, l); }
            }
        }
        if let Some(n) = s.here() { lay(n, rect(a.x + 10.0, a.y + 46.0, a.w - 20.0, a.h - 46.0 - 34.0), &[], 0, &mut l); }
        s.areas = l;
    }
    pub(super) fn space_act(&mut self, n: usize) {
        let Some(over::Over::Space(s)) = &mut self.over else { return };
        match n {
            1 => { if s.way.pop().is_none() { return self.over_end(); } }
            2 => { let p = s.path(); self.over = None; return self.go(Place::Dir(p)); }
            n => if let Some((_, w)) = n.checked_sub(AREAS).and_then(|n| s.areas.get(n)).cloned() {
                let dir = s.at_way(&w).is_some_and(|x| x.0.dir && !x.0.kids.is_empty());
                let w = if dir { &w[..] } else { &w[..w.len() - 1] };
                s.way.extend_from_slice(w);
            }
        }
        self.space_lay();
        self.paint();
    }
    pub(super) fn space_menu(&mut self, n: usize) {
        let Some(over::Over::Space(s)) = &self.over else { return };
        let Some((k, p)) = n.checked_sub(AREAS).and_then(|n| s.areas.get(n)).and_then(|a| s.at_way(&a.1)) else { return };
        if k.shut || k.name == REST { return; }
        let (a, b) = (p.clone(), p.clone());
        let mut l = vec![self.entry(sign::FOLDER, "Show in the list", move |f| { f.over = None; let s = a.to_string_lossy().to_string(); let at = a.parent().map(Path::to_path_buf); if let Some(d) = at { f.go(Place::Dir(d)); f.tab_mut().then = Some((vec![PathBuf::from(s)], false)); } })];
        // Don't offer to delete system or program folders
        let own = over::theirs().iter().any(|d| b.starts_with(d) || d.starts_with(&b));
        if !own && b.parent().is_some() { l.push(line()); l.push(Entry { bad: true, ..self.entry(sign::BIN, "Delete", move |f| { f.job(Job::Delete(vec![b.clone()], false)); if let Some(over::Over::Space(s)) = &mut f.over { s.asked.push(b); } }) }); }
        menu::show(l, win::pointer(), false);
    }
    pub(super) fn space_gone(&mut self) { let l = if let Some(over::Over::Space(s)) = &mut self.over { std::mem::take(&mut s.asked) } else { vec![] }; for p in l { if std::fs::symlink_metadata(&p).is_err() { self.space_forget(&p); } } }
    fn space_forget(&mut self, p: &Path) {
        if let Some(over::Over::Space(s)) = &mut self.over && let Ok(rest) = p.strip_prefix(s.at.clone()) && let Some(root) = &mut s.root {
            fn out(n: &mut Node, way: &[String]) -> (u64, u32) { let Some(i) = n.kids.iter().position(|k| k.name == way[0]) else { return (0, 0) }; let g = if way.len() == 1 { let k = n.kids.remove(i); (k.size, k.files) } else { out(&mut n.kids[i], &way[1..]) }; n.size -= g.0; n.files -= g.1; g }
            let way: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
            if !way.is_empty() { out(root, &way); }
        }
        self.space_lay();
        self.paint();
    }
    pub(super) fn paint_space(&self, k: &Kit, s: &Space, a: Rect) {
        let (c, t) = (k.c, k.t);
        let Some(n) = s.here() else {
            k.head(a, "\u{E9F9}", "Disk usage", &named(&s.at));
            c.text(&format!("{} files counted", s.seen.load(SeqCst)), rect(a.x, a.y + a.h / 2.0 - 20.0, a.w, 30.0), medium(15.0), t.strong, Align::Center);
            return;
        };
        let p = s.path();
        k.head(a, "\u{E9F9}", &if s.way.is_empty() { named(&s.at) } else { n.name.clone() }, &format!("{} in {} files", list::size_text(n.size), n.files));
        let mut x = a.right() - 44.0;
        for (id, s2, w) in [(2, "Open", 56.0), (1, "Up", 44.0)] { if id == 1 && s.way.is_empty() { continue; } x -= w + 4.0; let r = rect(x, a.y + 7.0, w, 26.0); c.round(r, k.round(8.0), if k.over(&Hit::Over(id)) { t.raised } else { t.fold }); c.text(s2, r, medium(12.0), t.text, Align::Center); k.hot(r, Hit::Over(id)); }
        let hot = match k.hot_now() { Some(Hit::Over(n)) if *n >= AREAS => Some(n - AREAS), _ => None };
        for (i, (r, w)) in s.areas.iter().enumerate() {
            let Some((f, _)) = s.at_way(w) else { continue };
            let deep = w.len() as f32;
            let b = rect(r.x + 0.75, r.y + 0.75, r.w - 1.5, r.h - 1.5);
            let base = if f.shut { t.raised } else if f.dir { t.card.mix(t.strong, 0.05 * deep) } else { ink(if f.name == REST { 6 } else { kind(&f.name) }, t.dark) };
            c.round(b, k.round(if f.dir { 6.0 } else { 3.0 }).min(b.h / 2.0), if hot == Some(i) { base.mix(t.strong, 0.18) } else { base });
            if r.w > 40.0 && r.h > 17.0 {
                let on = if f.dir || f.shut { t.text } else { Color(if t.dark { 0xFFFFFF } else { 0x101010 }, 0.95) };
                let size = list::size_text(f.size);
                let sw = width(&size, text(11.0)) + 8.0;
                let wide = r.w > sw + 50.0;
                c.text(&f.name, rect(r.x + 6.0, r.y + 1.0, r.w - 10.0 - if wide { sw } else { 0.0 }, 18.0), medium(11.5), on, Align::Left);
                if wide { c.text(&size, rect(r.right() - sw - 3.0, r.y + 1.0, sw, 18.0), text(11.0), on.a(0.75), Align::Right); }
            }
            k.hot(*r, Hit::Over(AREAS + i));
        }
        let fy = a.bottom() - 30.0;
        match hot.and_then(|i| s.areas.get(i)).and_then(|x| s.at_way(&x.1)) {
            Some((f, q)) => { k.say(&if f.shut || f.name == REST { f.name.clone() } else { q.strip_prefix(&p).unwrap_or(&q).to_string_lossy().to_string() }, rect(a.x + 12.0, fy, a.w - 200.0, 26.0), medium(12.0), t.strong); c.text(&format!("{}{}", list::size_text(f.size), if f.files > 1 { format!(", {} files", f.files) } else { String::new() }), rect(a.x, fy, a.w - 12.0, 26.0), text(12.0), t.ash, Align::Right); }
            None => { let mut x = a.x + 12.0; for (n, s) in KINDS.iter().enumerate() { let w = width(s, text(11.5)); if x + w + 30.0 > a.right() { break; } c.round(rect(x, fy + 8.0, 10.0, 10.0), 3.0, ink(n, t.dark)); k.say(s, rect(x + 15.0, fy, w + 6.0, 26.0), text(11.5), t.ash); x += w + 32.0; } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn areas_are_as_large_as_their_sizes() {
        let r = rect(10.0, 20.0, 600.0, 400.0);
        let sizes = [900.0, 500.0, 300.0, 300.0, 120.0, 60.0, 20.0, 1.0, 0.0];
        let l = cut(&sizes, r);
        let k = 600.0 * 400.0 / sizes.iter().sum::<f64>();
        for (s, a) in sizes.iter().zip(&l) { assert!(((a.w * a.h) as f64 - s * k).abs() < 30.0, "{s} {a:?}"); assert!(a.x >= 9.9 && a.y >= 19.9 && a.right() <= 610.1 && a.bottom() <= 420.1); }
        for (i, a) in l.iter().enumerate() { for b in &l[i + 1..] { let (w, h) = (a.right().min(b.right()) - a.x.max(b.x), a.bottom().min(b.bottom()) - a.y.max(b.y)); assert!(w < 0.1 || h < 0.1, "{a:?} {b:?}"); } }
        assert!(l[..4].iter().all(|a| (a.w / a.h).max(a.h / a.w) < 2.6), "none of the large ones is a mere strip: {l:?}");
        assert!(cut(&[], r).is_empty() && cut(&[1.0], Rect { w: 0.0, ..r })[0].w == 0.0);
    }
    #[test]
    fn counts_everything_once() {
        let d = std::env::temp_dir().join(format!("hyper-space-{}", std::process::id()));
        for p in ["a/b/c", "a/d", "e"] { std::fs::create_dir_all(d.join(p)).unwrap(); }
        for (p, n) in [("top.bin", 100), ("a/one", 10), ("a/b/two", 20), ("a/b/c/three.jpg", 30), ("a/d/four", 40), ("empty", 0)] { std::fs::write(d.join(p), vec![1; n]).unwrap(); }
        for n in 0..90 { std::fs::write(d.join("e").join(format!("{n}")), [0; 2]).unwrap(); }
        let seen = AtomicUsize::new(0);
        let n = scan(&d, &AtomicBool::new(false), &seen);
        assert_eq!((n.size, n.files, seen.load(SeqCst)), (380, 96, 96));
        assert_eq!(n.kids.iter().map(|k| (k.name.as_str(), k.size)).collect::<Vec<_>>(), [("e", 180), ("a", 100), ("top.bin", 100)]);
        assert_eq!((n.kids[0].kids.len(), n.kids[0].kids[MOST].name.as_str(), n.kids[0].kids[MOST].size), (MOST + 1, REST, 40));
        let s = Space { at: d.clone(), root: Some(n), way: vec![1], seen: Default::default(), stop: Default::default(), areas: vec![], asked: vec![] };
        assert_eq!((s.path(), s.here().unwrap().kids[0].name.as_str()), (d.join("a"), "b"));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// 1200 folders in one another: a count that calls itself for each of them has no room left at some point
    #[test]
    fn a_very_deep_folder() {
        let d = std::env::temp_dir().join(format!("hyper-deep-{}", std::process::id()));
        let mut p = d.clone();
        for _ in 0..1200 { p.push("a"); }
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("end.bin"), [1; 500]).unwrap();
        let n = std::thread::scope(|s| std::thread::Builder::new().stack_size(256 << 10).spawn_scoped(s, || scan(&d, &AtomicBool::new(false), &AtomicUsize::new(0))).unwrap().join()).unwrap();
        assert_eq!(n.size, 500);
        std::fs::remove_dir_all(d).unwrap();
    }
}
