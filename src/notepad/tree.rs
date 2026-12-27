//! A folder at the side. Folders open below themselves, files open as a tab.
use super::{paint::Kit, *};

pub const WIDE: f32 = 210.0;
const HIGH: f32 = 23.0;
pub struct Node { pub path: PathBuf, pub name: String, pub dir: bool, pub open: bool, pub deep: usize }
pub struct Tree { pub root: PathBuf, pub list: Vec<Node>, pub scroll: f32 }
fn read(d: &Path, deep: usize) -> Vec<Node> {
    let mut l: Vec<Node> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().to_string_lossy().to_string(); if n == ".git" || n == "desktop.ini" { return None; } Some(Node { dir: e.path().is_dir(), path: e.path(), name: n, open: false, deep }) }).take(5000).collect();
    l.sort_by_key(|n| (!n.dir, n.name.to_lowercase()));
    l
}
impl Tree {
    pub fn new(root: PathBuf) -> Tree { let list = read(&root, 0); Tree { root, list, scroll: 0.0 } }
    /// Opens or closes a folder.
    pub fn turn(&mut self, n: usize) {
        let Some(x) = self.list.get_mut(n).filter(|x| x.dir) else { return };
        x.open ^= true;
        let (on, deep, p) = (x.open, x.deep, x.path.clone());
        if on { let l = read(&p, deep + 1); self.list.splice(n + 1..n + 1, l); } else { let end = self.list[n + 1..].iter().position(|x| x.deep <= deep).map_or(self.list.len(), |i| n + 1 + i); self.list.drain(n + 1..end); }
    }
    /// Reads all of it again. What was open stays open.
    pub fn again(&mut self) {
        let open: Vec<PathBuf> = self.list.iter().filter(|n| n.open).map(|n| n.path.clone()).collect();
        self.list = read(&self.root, 0);
        for p in open { if let Some(n) = self.list.iter().position(|n| n.path == p) { self.turn(n); } }
    }
}
impl Notepad {
    /// The folder that searches and the side go by: the one that was chosen, or else that of the file.
    pub(super) fn folder(&self) -> Option<PathBuf> { self.tree.as_ref().map(|t| t.root.clone()).or_else(|| cfg().notepad.folder.as_ref().map(PathBuf::from).filter(|p| p.is_dir())).or_else(|| self.sheet().path.as_ref()?.parent().map(Path::to_path_buf)) }
    pub(super) fn tree_turn(&mut self) {
        if self.tree.take().is_none() {
            let Some(d) = self.folder() else { return win::post(self.me, DIALOG, FOLDER, 0) };
            self.tree = Some(Tree::new(d));
        }
        let on = self.tree.is_some();
        self.keep(|c| c.side = on);
        self.see(false);
    }
    pub(super) fn tree_at(&mut self, d: &Path) { let s = d.to_string_lossy().to_string(); self.keep(|c| { c.folder = Some(s); c.side = true; }); self.tree = Some(Tree::new(d.into())); self.see(false); }
    pub(super) fn tree_press(&mut self, n: usize) {
        let Some(t) = &mut self.tree else { return };
        let Some((dir, p)) = t.list.get(n).map(|x| (x.dir, x.path.clone())) else { return };
        if dir { t.turn(n); } else { self.open(&p); }
        self.paint();
    }
    pub(super) fn tree_wheel(&mut self, by: f32) { let room = self.h - paint::TOP - 60.0; if let Some(t) = &mut self.tree { t.scroll = (t.scroll - by * 3.0 * HIGH).clamp(0.0, (t.list.len() as f32 * HIGH - room).max(0.0)); } self.paint(); }
    pub(super) fn paint_tree(&self, k: &Kit) {
        let Some(tr) = &self.tree else { return };
        let (c, t) = (k.c, k.t);
        let r = rect(0.0, paint::TOP, WIDE, self.h - paint::TOP - 22.0);
        k.hot(r, Hit::Tree);
        c.fill(rect(WIDE - 1.0, r.y + 4.0, 1.0, r.h - 8.0), t.line);
        c.text(&title(&tr.root), rect(14.0, r.y + 2.0, WIDE - 76.0, 26.0), medium(12.0), t.strong, Align::Left);
        k.button("\u{E72C}", rect(WIDE - 60.0, r.y + 3.0, 25.0, 24.0), Font(Face::Icon, 11.0, 400), false, Hit::TreeAgain);
        k.button("\u{E838}", rect(WIDE - 34.0, r.y + 3.0, 25.0, 24.0), Font(Face::Icon, 12.0, 400), false, Hit::TreeOther);
        let here = self.sheet().path.clone();
        let body = rect(0.0, r.y + 30.0, WIDE - 2.0, r.h - 32.0);
        c.clipped(body, || for (n, x) in tr.list.iter().enumerate() {
            let y = body.y + n as f32 * HIGH - tr.scroll;
            if y + HIGH < body.y { continue; }
            if y > body.bottom() { break; }
            let b = rect(6.0, y, WIDE - 14.0, HIGH);
            let on = here.as_ref() == Some(&x.path);
            if on { c.round(b, k.round(7.0), t.raised); } else if k.over(Hit::Node(n)) { c.round(b, k.round(7.0), t.fold); }
            let left = b.x + 4.0 + x.deep as f32 * 12.0;
            if x.dir { c.glyph(if x.open { sign::DOWN } else { sign::RIGHT }, rect(left, y, 14.0, HIGH), 7.0, t.ash); }
            c.text(&x.name, rect(left + 17.0, y, b.right() - left - 20.0, HIGH), if x.dir { medium(12.5) } else { text(12.5) }, if on { t.strong } else if x.dir { t.text } else { t.text.a(0.85) }, Align::Left);
            k.hot(Rect { h: (b.bottom().min(body.bottom()) - y).max(0.0), ..b }, Hit::Node(n));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_and_closes() {
        let d = std::env::temp_dir().join(format!("antibloat-tree-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src/deep")).unwrap();
        for p in ["b.txt", "A.txt", "src/main.rs", "src/deep/x"] { std::fs::write(d.join(p), "").unwrap(); }
        let mut t = Tree::new(d.clone());
        let names = |t: &Tree| t.list.iter().map(|n| format!("{}{}", " ".repeat(n.deep), n.name)).collect::<Vec<_>>();
        assert_eq!(names(&t), ["src", "A.txt", "b.txt"]);
        t.turn(0); t.turn(1);
        assert_eq!(names(&t), ["src", " deep", "  x", " main.rs", "A.txt", "b.txt"]);
        std::fs::write(d.join("src/deep/y"), "").unwrap();
        t.again();
        assert_eq!(names(&t), ["src", " deep", "  x", "  y", " main.rs", "A.txt", "b.txt"]);
        t.turn(0);
        assert_eq!(names(&t), ["src", "A.txt", "b.txt"]);
        t.turn(1); t.turn(99);
        assert_eq!(t.list.len(), 3);
        std::fs::remove_dir_all(d).unwrap();
    }
}
