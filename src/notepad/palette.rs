//! One field for everything: commands by their name, files of the folder by a few letters, and words in all of its files.
use super::{paint::Kit, *};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Commands, Files, Inside }
#[derive(Clone, PartialEq, Debug)]
pub enum Go { Run(usize), File(PathBuf), /** Line and column, counted from 0. */ Spot(PathBuf, usize, usize) }
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub name: String, pub more: String, pub go: Go }
pub struct Palette { pub kind: Kind, pub field: Field, pub rows: Vec<Row>, pub at: usize, pub top: usize, /** All files of the folder. */ pub files: Arc<Vec<PathBuf>>, pub waits: bool, pub turn: u64 }
/// w: Box<Heard>
pub enum Heard { Files(PathBuf, Vec<PathBuf>), Found(u64, Vec<Row>) }

pub type Command = (&'static str, &'static str, fn(&mut Notepad));
pub const COMMANDS: &[Command] = &[
    ("New tab", "Ctrl+N", |n| { n.blank(); n.paint(); }), ("Open a file", "Ctrl+O", |n| win::post(n.me, DIALOG, 0, 0)), ("Save", "Ctrl+S", |n| n.save(n.at)), ("Save as", "Ctrl+Shift+S", |n| win::post(n.me, DIALOG, n.sheet().id as usize, 0)), ("Save all", "", |n| n.save_all()), ("Close tab", "Ctrl+W", |n| n.close_tab(n.at)), ("Open the closed tab again", "Ctrl+Shift+T", |n| if let Some(p) = n.shut.pop() { n.open(&p); n.paint(); }),
    ("Open in a second window", "", |n| n.apart()), ("Print", "", |n| win::post(n.me, PRINT, 0, 0)),
    ("Folder at the side", "Ctrl+B", |n| n.tree_turn()), ("Choose the folder", "", |n| win::post(n.me, DIALOG, FOLDER, 0)), ("Open a file of the folder", "Ctrl+P", |n| n.ask_for(Kind::Files)), ("Search in all files", "Ctrl+Shift+F", |n| n.ask_for(Kind::Inside)),
    ("Find", "Ctrl+F", |n| n.strip_open(Strip::Find)), ("Replace", "Ctrl+H", |n| n.strip_open(Strip::Replace)), ("Go to line", "Ctrl+G", |n| n.strip_open(Strip::Go)),
    ("Undo", "Ctrl+Z", |n| n.back(true)), ("Redo", "Ctrl+Y", |n| n.back(false)), ("Select next match", "Ctrl+D", |n| n.same(false)), ("Select all matches", "Alt+F3", |n| n.same(true)), ("Select the line", "Ctrl+L", |n| { n.sheet_mut().doc.mark_lines(); n.see(false); }),
    ("Move line up", "Alt+Up", |n| n.write(|d| d.shift(false))), ("Move line down", "Alt+Down", |n| n.write(|d| d.shift(true))), ("Duplicate line", "Ctrl+Shift+D", |n| n.write(|d| d.double())), ("Delete line", "Ctrl+Shift+K", |n| n.write(|d| d.delete_lines())), ("Join lines", "Ctrl+J", |n| n.write(|d| d.join())), ("Comment", "Ctrl+/", |n| n.write(|d| d.comment())),
    ("Small letters", "Ctrl+U", |n| n.write(|d| d.recase(false))), ("Capital letters", "Ctrl+Shift+U", |n| n.write(|d| d.recase(true))), ("Sort lines", "", |n| n.lines(|l| l.sort_by_key(|s| s.to_lowercase()))), ("Take out lines that are there twice", "", |n| n.lines(|l| { let mut seen = std::collections::HashSet::new(); l.retain(|s| seen.insert(s.clone())); })), ("Turn lines round", "", |n| n.lines(|l| l.reverse())), ("Take away spaces at the ends of lines", "", |n| n.lines(|l| for s in l { s.truncate(s.trim_end().len()); })), ("Insert date and time", "F5", |n| n.date()),
    ("Word wrap", "Alt+Z", |n| n.turn_wrap()), ("Line numbers", "", |n| { let on = n.numbers(); n.keep(|c| c.numbers = Some(!on)); n.see(false); }), ("Map of the text", "Ctrl+M", |n| { n.keep(|c| c.map ^= true); n.see(false); }), ("Page beside the text (Markdown)", "F9", |n| n.page_turn()),
    ("Compare with the saved file", "F8", |n| n.compare_saved()), ("Compare with another tab", "", |n| n.menu_compare()), ("Font", "", |n| n.menu_font()), ("Ligatures", "", |n| { n.keep(|c| c.plain ^= true); n.letters_new(); }),
    ("Zoom in", "Ctrl++", |n| n.zoom(1)), ("Zoom out", "Ctrl+-", |n| n.zoom(-1)), ("Usual size", "Ctrl+0", |n| n.zoom(0)), ("Full screen", "F11", |n| n.whole_screen()), ("Settings", "", |_| sys::ourselves("--settings files")),
];
/// How well some letters fit a name: all of them have to be in it, in this order. Beginnings of words and letters that follow each other count more.
pub fn fits(name: &str, q: &str) -> Option<i32> {
    let n: Vec<char> = name.chars().collect();
    let low: Vec<char> = n.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let (mut at, mut points, mut last) = (0, 0, usize::MAX);
    for c in q.chars().filter(|c| !c.is_whitespace()) {
        let c = c.to_lowercase().next().unwrap_or(c);
        let begins = |i: usize| i == 0 || !n[i - 1].is_alphanumeric() || n[i].is_uppercase() && n[i - 1].is_lowercase();
        // The beginning of a word is taken even if the letter comes earlier somewhere, but not across half of the name
        let first = (at..n.len()).find(|i| low[*i] == c)?;
        let i = if last != usize::MAX && low.get(last + 1) == Some(&c) { last + 1 } else { (first..n.len()).find(|i| low[*i] == c && begins(*i)).unwrap_or(first) };
        points += if last != usize::MAX && i == last + 1 { 12 } else if begins(i) { 10 } else { 1 };
        points -= ((i - at) as i32).min(8);
        (last, at) = (i, i + 1);
    }
    Some(points - n.len() as i32 / 8)
}
/// Folders that hold what programs have made, and nobody looks for by hand.
const NOT: [&str; 9] = [".git", "node_modules", "target", ".venv", "__pycache__", ".next", "dist", "bin", "obj"];
/// All files below a folder, the nearest first.
pub fn walk(at: &Path, most: usize) -> Vec<PathBuf> {
    let (mut out, mut todo) = (vec![], std::collections::VecDeque::from([at.to_path_buf()]));
    while let Some(d) = todo.pop_front() {
        let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        l.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for e in l {
            let Ok(t) = e.file_type() else { continue };
            let n = e.file_name().to_string_lossy().to_string();
            if t.is_dir() { if !NOT.contains(&n.as_str()) { todo.push_back(e.path()); } } else if t.is_file() { out.push(e.path()); if out.len() >= most { return out; } }
        }
    }
    out
}
/// Words in all files. Those that are no text and those that are very long are left out.
fn inside(files: &[PathBuf], at: &Path, q: &str, on: &dyn Fn() -> bool) -> Vec<Row> {
    let Ok(f) = Finder::new(&Query { what: q.into(), ..Default::default() }) else { return vec![] };
    let mut out = vec![];
    for p in files {
        if !on() { return vec![]; }
        if std::fs::metadata(p).is_ok_and(|m| m.len() > 4 << 20) { continue; }
        let Ok(b) = std::fs::read(p) else { continue };
        if b.iter().take(2048).any(|b| *b == 0) { continue; }
        let t = String::from_utf8_lossy(&b);
        for (n, l) in t.lines().enumerate() { if let Some(h) = f.first(l, 0) { let col = l[..h.0.start].chars().count(); out.push(Row { name: l.trim().chars().take(200).collect(), more: format!("{}:{}", p.strip_prefix(at).unwrap_or(p).display(), n + 1), go: Go::Spot(p.clone(), n, col) }); if out.len() >= 500 { return out; } } }
    }
    out
}
const HIGH: f32 = 30.0;
const SHOWN: usize = 11;
impl Notepad {
    pub(super) fn ask_for(&mut self, kind: Kind) {
        if kind != Kind::Commands && self.folder().is_none() { return self.say("Save this text first, or choose a folder: Ctrl + Shift + P, folder"); }
        let mut field = Field::only(|c| (!c.is_control()).then_some(c), 200);
        // What is marked is most likely what somebody wants to find everywhere
        if kind == Kind::Inside { let d = &self.sheet().doc; let s = d.sel(); if s.any() && s.r().len() < 100 { let m = d.text.slice(s.r()); if !m.contains('\n') { field.put(&m); field.all(); } } }
        self.palette = Some(Palette { kind, field, rows: vec![], at: 0, top: 0, files: Arc::default(), waits: kind != Kind::Commands, turn: 0 });
        self.typing = Some(Hit::Palette);
        if kind != Kind::Commands && let Some(d) = self.folder() { let me = self.me.0 as isize; std::thread::spawn(move || { let l = walk(&d, 50_000); win::post(HWND(me as _), HEARD, Box::into_raw(Box::new(Heard::Files(d, l))) as usize, 0); }); }
        self.palette_look();
        self.paint();
    }
    pub(super) fn palette_shut(&mut self) { self.palette = None; self.typing = None; self.paint(); }
    /// The rows for what stands in the field.
    pub(super) fn palette_look(&mut self) {
        let at = self.folder().unwrap_or_default();
        let me = self.me.0 as isize;
        let Some(p) = &mut self.palette else { return };
        let q = p.field.trim().to_string();
        (p.at, p.top) = (0, 0);
        match p.kind {
            Kind::Commands => { let mut l: Vec<(i32, usize)> = COMMANDS.iter().enumerate().filter_map(|(n, c)| Some((fits(c.0, &q)?, n))).collect(); if !q.is_empty() { l.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1)); } p.rows = l.into_iter().map(|(_, n)| Row { name: COMMANDS[n].0.into(), more: COMMANDS[n].1.into(), go: Go::Run(n) }).collect(); }
            Kind::Files => {
                let mut l: Vec<(i32, &PathBuf)> = p.files.iter().filter_map(|f| { let n = f.file_name()?.to_string_lossy().to_string(); if q.is_empty() { return Some((0, f)); } fits(&n, &q).map(|x| x + 20).or_else(|| fits(&f.strip_prefix(&at).unwrap_or(f).to_string_lossy(), &q)).map(|x| (x, f)) }).collect();
                l.sort_by_key(|x| std::cmp::Reverse(x.0));
                p.rows = l.into_iter().take(200).map(|(_, f)| Row { name: title(f), more: f.strip_prefix(&at).ok().and_then(Path::parent).map(|d| d.to_string_lossy().to_string()).unwrap_or_default(), go: Go::File(f.clone()) }).collect();
            }
            Kind::Inside => {
                let turn = TURN.fetch_add(1, SeqCst);
                p.turn = turn;
                NOW.store(turn, SeqCst);
                if q.chars().count() < 2 { p.rows.clear(); return; }
                if p.files.is_empty() { return; }
                p.waits = true;
                let files = p.files.clone();
                std::thread::spawn(move || {
                    // Whoever types on does not start a search with each letter
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    let on = || NOW.load(SeqCst) == turn;
                    let l = inside(&files, &at, &q, &on);
                    if on() { win::post(HWND(me as _), HEARD, Box::into_raw(Box::new(Heard::Found(turn, l))) as usize, 0); }
                });
            }
        }
    }
    pub(super) fn palette_heard(&mut self, h: Heard) {
        let here = self.folder();
        let Some(p) = &mut self.palette else { return };
        match h { Heard::Files(d, l) => if here.as_ref() == Some(&d) { p.files = Arc::new(l); p.waits = false; self.palette_look(); }, Heard::Found(t, l) => if p.turn == t { p.rows = l; p.waits = false; } }
        self.paint();
    }
    pub(super) fn palette_go(&mut self, n: usize) {
        let Some(go) = self.palette.as_ref().and_then(|p| p.rows.get(n)).map(|r| r.go.clone()) else { return };
        self.palette_shut();
        match go { Go::Run(n) => COMMANDS[n].2(self), Go::File(p) => { self.open(&p); self.paint(); } Go::Spot(p, line, col) => { self.open(&p); self.go_when_there(line, col); self.paint(); } }
    }
    /// `true`: the key was for the list.
    pub(super) fn palette_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some(p) = &mut self.palette else { return false };
        let n = p.rows.len();
        match k {
            VK_ESCAPE => { self.palette_shut(); return true; }
            VK_RETURN => { let at = p.at; self.palette_go(at); return true; }
            VK_DOWN if n > 0 => p.at = (p.at + 1) % n, VK_UP if n > 0 => p.at = (p.at + n - 1) % n,
            VK_NEXT => p.at = (p.at + SHOWN - 1).min(n.saturating_sub(1)), VK_PRIOR => p.at = p.at.saturating_sub(SHOWN - 1),
            _ => { let me = self.me; let d = p.field.key(k, me); if d == Did::Changed { self.palette_look(); }
                if d != Did::No { self.paint(); }
                return d != Did::No; }
        }
        p.top = p.top.clamp((p.at + 1).saturating_sub(SHOWN), p.at);
        self.paint();
        true
    }
    pub(super) fn palette_wheel(&mut self, by: f32) { if let Some(p) = &mut self.palette { p.top = (p.top as f32 - by * 3.0).clamp(0.0, p.rows.len().saturating_sub(SHOWN) as f32) as usize; } self.paint(); }
    pub(super) fn paint_palette(&self, k: &Kit) {
        let Some(p) = &self.palette else { return };
        let (c, t) = (k.c, k.t);
        let w = (self.w - 60.0).min(620.0);
        let rows = p.rows.len().min(SHOWN);
        let h = 52.0 + if rows == 0 { 34.0 } else { rows as f32 * HIGH + 8.0 };
        let r = rect(((self.w - w) / 2.0).round(), paint::TOP + 6.0, w, h);
        // Everything beside it closes it
        k.hot(rect(0.0, 0.0, self.w, self.h), Hit::PaletteShut);
        c.shadow(r, k.round(12.0), 18.0, t.shade(0.5));
        c.round(r, k.round(12.0), t.card.a(1.0));
        c.edge(r, k.round(12.0), t.line, 1.0);
        k.hot(r, Hit::PaletteStay);
        let f = rect(r.x + 8.0, r.y + 8.0, w - 16.0, 36.0);
        c.round(f, k.round(8.0), t.fold);
        c.glyph(match p.kind { Kind::Commands => "\u{E756}", Kind::Files => "\u{E8A5}", Kind::Inside => sign::SEARCH }, rect(f.x + 4.0, f.y, 30.0, f.h), 13.0, t.ash);
        p.field.draw(c, &t, rect(f.x + 38.0, f.y, f.w - 46.0, f.h), text(14.0), match p.kind { Kind::Commands => "What do you want to do?", Kind::Files => "A few letters of a file", Kind::Inside => "Search in all files" }, true);
        k.hot(f, Hit::Palette);
        if rows == 0 { let s = if p.waits { "Looking" } else if p.kind == Kind::Inside && p.field.trim().chars().count() < 2 { "Two letters at least" } else { "Nothing fits" }; c.text(s, rect(r.x + 20.0, r.y + 48.0, w - 40.0, 30.0), text(12.5), t.ash, Align::Left); }
        for (i, row) in p.rows.iter().enumerate().skip(p.top).take(SHOWN) {
            let b = rect(r.x + 8.0, r.y + 50.0 + (i - p.top) as f32 * HIGH, w - 16.0, HIGH);
            if i == p.at { c.round(b, k.round(7.0), t.raised); } else if k.over(Hit::Pick(i)) { c.round(b, k.round(7.0), t.fold); }
            let mw = if row.more.is_empty() { 0.0 } else { width(&row.more, text(12.0)).min(w * 0.45) + 14.0 };
            c.text(&row.name, rect(b.x + 12.0, b.y, b.w - 20.0 - mw, b.h), if p.kind == Kind::Inside { Font(Face::Mono, 12.0, 400) } else { text(13.5) }, if i == p.at { t.strong } else { t.text }, Align::Left);
            c.text(&row.more, rect(b.right() - mw - 2.0, b.y, mw - 6.0, b.h), text(12.0), t.ash, Align::Right);
            k.hot(b, Hit::Pick(i));
        }
    }
    /// Turns the marked lines, or all of them, into others.
    pub(super) fn lines(&mut self, f: impl FnOnce(&mut Vec<String>)) {
        if !self.can_write() { return; }
        let d = &self.sheet().doc;
        let (t, s) = (&d.text, d.sel());
        let (a, mut b) = if s.any() { (t.line_of(s.a()), t.line_of(s.b())) } else { (0, t.lines() - 1) };
        // A marking that ends at the beginning of a line does not mean that line
        if s.any() && b > a && t.start(b) == s.b() { b -= 1; }
        if !s.any() && b > 0 && t.line(b).is_empty() { b -= 1; }
        let r = t.start(a)..t.line(b).end;
        let old = t.slice(r.clone());
        let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
        let mut l: Vec<String> = old.split('\n').map(|s| s.strip_suffix('\r').unwrap_or(s).to_string()).collect();
        f(&mut l);
        let new = l.join(end);
        if new != old { self.write(|d| d.replace(vec![(r, new)])); }
    }
}
/// The search in all files that still counts.
static NOW: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_few_letters() {
        let best = |q: &str, l: &[&'static str]| { let mut l: Vec<(i32, &str)> = l.iter().filter_map(|n| Some((fits(n, q)?, *n))).collect(); l.sort_by_key(|x| std::cmp::Reverse(x.0)); l.first().map(|x| x.1) };
        let l = ["main.rs", "domain.txt", "MyAppInfo.cs", "readme.md", "src_map.rs"];
        assert_eq!([best("main", &l), best("mai", &l), best("sm", &l), best("rdm", &l), best("mapi", &l), best("zzz", &l)], [Some("main.rs"), Some("main.rs"), Some("src_map.rs"), Some("readme.md"), Some("MyAppInfo.cs"), None]);
        assert_eq!(best("wrap", &COMMANDS.iter().map(|c| c.0).collect::<Vec<_>>()), Some("Word wrap"));
        assert_eq!(best("sll", &COMMANDS.iter().map(|c| c.0).collect::<Vec<_>>()).map(|s| s.len() > 3), Some(true));
        assert!(fits("ÄÖ", "äö").is_some() && fits("", "a").is_none() && fits("a", "").is_some());
    }
    #[test]
    fn looks_into_files() {
        let d = std::env::temp_dir().join(format!("antibloat-inside-{}", std::process::id()));
        for p in ["a/b", "node_modules", ".git"] { std::fs::create_dir_all(d.join(p)).unwrap(); }
        for (p, t) in [("one.rs", "fn main() {\n    let Needle = 1;\n}\n"), ("a/two.txt", "nothing\n"), ("a/b/three.md", "# needle\nneedle again\n"), ("node_modules/x.js", "needle"), (".git/y", "needle"), ("bin.dat", "needle\0")] { std::fs::write(d.join(p), t).unwrap(); }
        let l = walk(&d, 100);
        assert_eq!(l.iter().map(|p| p.strip_prefix(&d).unwrap().to_string_lossy().to_string()).collect::<Vec<_>>(), ["bin.dat", "one.rs", r"a\two.txt", r"a\b\three.md"]);
        let r = inside(&l, &d, "needle", &|| true);
        assert_eq!(r.iter().map(|r| (r.name.as_str(), r.more.as_str())).collect::<Vec<_>>(), [("let Needle = 1;", "one.rs:2"), ("# needle", r"a\b\three.md:1"), ("needle again", r"a\b\three.md:2")]);
        assert!(matches!(&r[0].go, Go::Spot(p, 1, 8) if p.ends_with("one.rs")));
        assert!(inside(&l, &d, "needle", &|| false).is_empty() && walk(&d, 2).len() == 2);
        std::fs::remove_dir_all(d).unwrap();
    }
}
