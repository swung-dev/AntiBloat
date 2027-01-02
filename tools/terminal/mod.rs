//! hTerm: tabs and splits with shells in them. Each window is its own process.
mod draw;
mod keys;
mod pty;
mod shells;
mod vt;
mod work;
#[cfg(test)]
mod tests;

use crate::{
    config::{self, Terminal, cfg}, files::ops,
    shell::{self, menu::{self, Item, item, line}, sh},
    sys,
    ui::{ask, draw::*, field::{BLINK, Did, EDIT, Field, copy, pasted}, kit::{self, Kit}, sign, strip, theme, win::{self, DONE, View}},
};
use draw::{Colours, Marked, Show};
use keys::{Does, Press, With};
use pty::Pty;
use shells::Shell;
use std::{path::Path, rc::Rc, time::Instant};
pub use vt::wide;
use vt::{Shape, Term};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Ole::OleInitialize, Threading::{PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ}}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::PCWSTR,
};

const SAID: u32 = win::APP + 150; // l: pane
const ENDS: u32 = win::APP + 151; // w: exit code, l: pane
const PICTURE: u32 = win::APP + 152;
const ASKING: u32 = win::APP + 153;
const TOAST: usize = 2;
const PAINT: usize = 3;
const FIT: usize = 4;
const HEAR: usize = 5;
const TOP: f32 = 34.0;
/// Room around the letters
const PAD: f32 = 14.0;
/// Another program has the clipboard open
const TAKEN: &str = "Another program holds the clipboard, try again";
/// Between two splits
const GAP: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Tab(usize), Shut(usize), New, More, Gear, Body(isize), Bar(isize), Edge(usize), Find, Back, Next, Done, Other }
struct Pane { id: isize, shell: Shell, command: Option<String>, /** Folder it began in */ began: Option<String>, term: Term, pty: Option<Pty>, /** Lines above the end */ up: usize, marked: Option<Marked>, ended: Option<u32>, /** Exit code, while there is still something to be shown */ ends: Option<u32>, /** Written and not yet shown, and how much of it is */ left: (Vec<u8>, usize), /** Somebody looks at it, as the program was told */ seen: bool }
/// How a tab is divided. `beside`: next to each other, otherwise below. `part`: of the first.
enum Tree { One(isize), Two { beside: bool, part: f32, a: Box<Tree>, b: Box<Tree> } }
struct Tab { tree: Tree, at: isize, rings: bool }
enum Ask { /** Close these */ Panes(Vec<isize>), All, Paste(isize, String) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag { /** Marking letters. The word or line it began with. */ Mark(isize, u8, (usize, usize), (usize, usize)), Program(isize, Press), Bar(isize, f32), Edge(usize), Tab(f32) }
struct Finds { what: Field, l: Vec<vt::Span>, at: usize, /** Something was written since */ old: bool }
struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, full: Option<WINDOWPLACEMENT>, toast: Option<String>, admin: bool,
    tabs: Vec<Tab>, now: usize, panes: Vec<Pane>, next: isize, shells: Vec<Shell>, letters: f32, cell: (f32, f32), colours: Colours, picture: Option<Rc<Image>>,
    finds: Option<Finds>, /** With title and text, until the window is not busy with a message any more */ question: Option<(Ask, String, String)>, drag: Option<Drag>, /** With the address it leads to */ link: Option<(isize, vt::Span, String)>, /** The cursor can be seen */ lit: bool, typed: Instant, painted: Instant, /** Milliseconds that the last picture took */ cost: f32, waits: bool, /** The letter of this key was dealt with */ eaten: bool, high: u16, /** Of the wheel, in lines, too little for one step */ rolled: f32, last: ((f32, f32), Instant, u8), pointer: (f32, f32),
}

/// Cells are whole dots of the screen. So a letter looks the same in every column, and lines meet.
fn grid(letters: f32, scale: f32) -> (f32, f32) { let (w, h) = cell(Font(Face::Mono, letters, 400)); let s = |v: f32| (v * scale).round().max(1.0) / scale; (s(w), s(h)) }
fn keep(f: impl FnOnce(&mut Terminal)) { config::change(|c| f(&mut c.term)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }

/// What the command line asks for: `[folder] [-d folder] [-p shell] [-e command ...]`
#[derive(Default, PartialEq, Debug)]
struct Wish { folder: Option<String>, shell: Option<String>, command: Option<String> }
fn wish(l: &[String]) -> Wish {
    let (mut w, mut l) = (Wish::default(), l.iter());
    // A quote is left over where somebody wrote "C:\"
    let folder = |s: &String| { let s = s.trim_end_matches('"'); std::path::absolute(s).map_or(s.into(), |p| p.display().to_string()) };
    while let Some(s) = l.next() {
        match s.as_str() {
            "-d" => w.folder = l.next().map(folder), "-p" => w.shell = l.next().cloned(),
            // One alone may be a whole command line already
            "-e" => { let l: Vec<&String> = l.by_ref().collect(); w.command = Some(l.iter().map(|s| if l.len() == 1 && !Path::new(s).is_file() { s.to_string() } else { quoted(s) }).collect::<Vec<_>>().join(" ")).filter(|c| !c.is_empty()); }
            _ => w.folder = Some(folder(s)),
        }
    }
    w
}
/// So that the program gets it as one again, by the rules of Windows
fn quoted(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '\t', '"']) { return s.into(); }
    let mut o = String::from('"');
    // Backslashes count twice before a quote
    for (n, p) in s.split('"').enumerate() { if n > 0 { o.push_str("\\\""); } o.push_str(p); o.push_str(&"\\".repeat(p.len() - p.trim_end_matches('\\').len())); }
    o + "\""
}
/// Opens one here, from another of our programs
pub fn here(d: &Path) { sys::ourselves(&again(None, Some(&d.display().to_string()))); }
/// Our command line for a new window
fn again(shell: Option<&str>, folder: Option<&str>) -> String { let mut s = String::from("--term"); for (k, v) in [("-p", shell), ("-d", folder)] { if let Some(v) = v { s += &format!(" {k} {}", quoted(v)); } } s }

pub fn run(args: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    let w = wish(args);
    // Who comes from Windows Terminal keeps the letters and the shell
    if !cfg().term.asked { let old = shells::from_windows_terminal(); keep(|t| { t.asked = true; if let Some(o) = old { (t.shell, t.shells, t.letters) = (o.shell, o.own, o.letters.unwrap_or(t.letters)); if has_font(&o.font) { t.font = o.font; } } }); }
    let Ok(h) = made(0.0).inspect_err(|e| crate::log(&format!("term: {e}"))) else { return };
    // First, because a large window gets its size here, and the program should begin with that one
    unsafe { DragAcceptFiles(h, true); let _ = ShowWindow(h, if cfg().term.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    with(h, |v| { let s = v.shell(w.shell.as_deref()); match w.command.as_deref().and_then(shells::assistant) { Some(c) => v.assist(&c, s, w.folder.as_deref(), false), None => v.open(s, w.folder.as_deref(), w.command) } });
    win::focus(h);
    win::run(|m| {
        if m.message != ASKING || m.hwnd != h { return false; }
        // Not inside of a message of the window: the shells go on while the question is open
        let mut q = None;
        with(h, |v| q = v.question.take());
        if let Some((what, title, text)) = q && yes(h, &what, &title, &text) { with(h, |v| v.shut_now(what)); }
        true
    });
    shell::forget_all();
    win::forget();
}
fn yes(me: HWND, what: &Ask, title: &str, text: &str) -> bool { if let Ask::Paste(..) = what { ask::choose(me, title, text, &[("Paste", "")]).is_some() } else { ask::sure(me, title, text, "Close") } }
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32) -> windows::core::Result<HWND> {
    let c = cfg();
    let (s, place) = kit::place(c.term.size, (980.0, 600.0), (420.0, 240.0), scale);
    code_font(&c.term.font, true);
    let letters = c.term.letters.clamp(6, 40) as f32;
    let v = Window {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, full: None, toast: None, admin: sys::rights().up,
        tabs: vec![], now: 0, panes: vec![], next: 1, shells: shells::all(&c.term.shells), letters, cell: grid(letters, s.scale), colours: draw::colours(&c.term.colours, &theme()), picture: picture(&c.term.picture),
        finds: None, question: None, drag: None, link: None, lit: true, typed: Instant::now(), painted: Instant::now(), cost: 0.0, waits: false, eaten: false, high: 0, rolled: 0.0, last: ((0.0, 0.0), Instant::now(), 0), pointer: (0.0, 0.0),
    };
    let (h, v) = win::open(v, win::Style { class: "Hyper.Term", title: "hTerm", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h);
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    v.borrow_mut().resize();
    Ok(h)
}
fn picture(p: &str) -> Option<Rc<Image>> {
    if p.is_empty() { return None; }
    let p = crate::viewer::picture::read_for(Path::new(p), Some((1920, 1920)), &|| true).ok()?.film.into_iter().next()?.0;
    let k = (1920.0 / p.w.max(p.h) as f32).min(1.0);
    let p = if k < 1.0 { crate::viewer::picture::smaller((p.w, p.h, &p.data), (p.w as f32 * k) as u32, (p.h as f32 * k) as u32)? } else { p };
    Some(Rc::new(Image::new(p.w, p.h, p.data)))
}

/// Another size. At a smaller width Windows breaks the lines again, forgets those that no longer fit at the top and writes the others. So the first ones go to the lines above before.
fn resize(t: &mut Term, w: usize, h: usize) {
    let n = if w < t.w && !t.full() { over(t, w, h) } else { 0 };
    if n > 0 { let y = t.cursor().1.saturating_sub(n) + 1; t.feed(format!("\x1b[r\x1b[{n}S\x1b[{y}H").as_bytes()); }
    t.resize(w, h);
}
/// Rows at the top for which there is no room when the lines are broken at `w`
fn over(t: &Term, w: usize, h: usize) -> usize {
    let line = |y: usize| t.line(t.screen() + y);
    let long = |y: usize| line(y).and_then(|l| l.cells.iter().rposition(|c| !c.empty() || c.pen.marks & vt::REST != 0)).map_or(0, |n| n + 1);
    let (mut y, mut room) = ((0..t.h).rev().find(|y| long(*y) > 0 || *y == t.cursor().1).map_or(0, |n| n + 1), h);
    while y > 0 {
        let mut from = y - 1;
        while from > 0 && line(from - 1).is_some_and(|l| l.wraps) { from -= 1; }
        let rows = (from..y).map(long).sum::<usize>().div_ceil(w).max(1);
        if rows > room { return y; }
        (room, y) = (room - rows, from);
    }
    0
}
/// Programs below a shell. Git Bash has itself as a child, and once more for each program.
fn below<'a>(all: &'a [sys::procs::Raw], id: u32, own: &str, deep: u32) -> Vec<&'a str> { all.iter().filter(|p| p.parent == id && deep < 9).flat_map(|p| if p.name.eq_ignore_ascii_case(own) { below(all, p.id, own, deep + 1) } else { vec![p.name.trim_end_matches(".exe")] }).collect() }

impl Tree {
    fn all(&self, l: &mut Vec<isize>) { match self { Tree::One(n) => l.push(*n), Tree::Two { a, b, .. } => { a.all(l); b.all(l); } } }
    /// Where each one is, and the edges between them
    fn lay(&self, r: Rect, panes: &mut Vec<(isize, Rect)>, edges: &mut Vec<(Rect, bool)>) {
        match self {
            Tree::One(n) => panes.push((*n, r)),
            Tree::Two { beside, part, a, b } => {
                let (x, y) = if *beside { (((r.w - GAP) * part).round(), r.h) } else { (r.w, ((r.h - GAP) * part).round()) };
                edges.push((if *beside { rect(r.x + x, r.y, GAP, r.h) } else { rect(r.x, r.y + y, r.w, GAP) }, *beside));
                a.lay(rect(r.x, r.y, x, y), panes, edges);
                b.lay(if *beside { rect(r.x + x + GAP, r.y, r.w - x - GAP, r.h) } else { rect(r.x, r.y + y + GAP, r.w, r.h - y - GAP) }, panes, edges);
            }
        }
    }
    fn find(&mut self, n: isize) -> Option<&mut Tree> { match self { Tree::One(m) => if *m == n { Some(self) } else { None }, Tree::Two { a, b, .. } => match a.find(n) { Some(t) => Some(t), None => b.find(n) } } }
    /// The nth edge in the order of `lay`
    fn part(&mut self, n: &mut usize) -> Option<(&mut f32, bool)> { match self { Tree::One(_) => None, Tree::Two { part, beside, a, b } => { if *n == 0 { return Some((part, *beside)); } *n -= 1; match a.part(n) { Some(p) => Some(p), None => b.part(n) } } } }
    /// Without this one. `None`: nothing is left.
    fn without(self, n: isize) -> Option<Tree> { match self { Tree::One(m) => (m != n).then_some(Tree::One(m)), Tree::Two { beside, part, a, b } => match (a.without(n), b.without(n)) { (Some(a), Some(b)) => Some(Tree::Two { beside, part, a: Box::new(a), b: Box::new(b) }), (a, b) => a.or(b) } } }
}
impl Pane {
    /// Number of the upper line that can be seen
    fn first(&self) -> usize { self.term.screen() - self.up.min(self.term.screen() - self.term.first()) }
    fn title(&self) -> String { let t = self.term.title.trim(); if t.is_empty() || t.to_lowercase().ends_with(".exe") { self.name() } else { t.into() } }
    fn name(&self) -> String { self.command.as_deref().and_then(|c| Path::new(pty::parts(c).0).file_stem()).map_or_else(|| self.shell.name.clone(), |n| n.to_string_lossy().into_owned()) }
}

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.cell = grid(self.letters, self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn top(&self) -> f32 { if self.full.is_some() { 0.0 } else { TOP } }
    fn body(&self) -> Rect { let y = self.top(); rect(0.0, y, self.w, (self.h - y).max(10.0)) }
    fn lay(&self) -> (Vec<(isize, Rect)>, Vec<(Rect, bool)>) { let (mut p, mut e) = (vec![], vec![]); if let Some(t) = self.tabs.get(self.now) { t.tree.lay(self.body(), &mut p, &mut e); } (p, e) }
    /// The part of a pane with letters
    fn inner(&self, r: Rect) -> Rect { rect(r.x + PAD, r.y + 10.0, r.w - 2.0 * PAD, r.h - 16.0) }
    fn area(&self, id: isize) -> Option<Rect> { self.lay().0.iter().find(|p| p.0 == id).map(|p| self.inner(p.1)) }
    fn cells(&self, r: Rect) -> (usize, usize) { let r = self.inner(r); (((r.w / self.cell.0) as usize).clamp(2, 1000), ((r.h / self.cell.1) as usize).clamp(1, 500)) }
    fn at(&self) -> isize { self.tabs.get(self.now).map_or(0, |t| t.at) }
    fn pane(&mut self, id: isize) -> Option<&mut Pane> { self.panes.iter_mut().find(|p| p.id == id) }
    fn seen(&self, id: isize) -> Option<&Pane> { self.panes.iter().find(|p| p.id == id) }
    fn tab_of(&self, id: isize) -> Option<usize> { self.tabs.iter().position(|t| { let mut l = vec![]; t.tree.all(&mut l); l.contains(&id) }) }
    fn shell(&self, name: Option<&str>) -> Shell { let c = cfg(); let n = name.unwrap_or(&c.term.shell); self.shells.iter().find(|s| s.name.eq_ignore_ascii_case(n)).or(self.shells.first()).cloned().unwrap_or_else(|| Shell::plain("cmd.exe")) }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 3200); self.paint(); }

    /// As many cells as there is room for
    fn fit(&mut self) {
        let px = self.px();
        for p in &mut self.panes { p.term.px = px; }
        let l: Vec<(isize, (usize, usize))> = self.lay().0.iter().map(|(n, r)| (*n, self.cells(*r))).collect();
        for (n, (w, h)) in l { if let Some(p) = self.pane(n) && (p.term.w, p.term.h) != (w, h) { resize(&mut p.term, w, h); p.marked = None; if let Some(t) = &p.pty { t.resize(w, h); } } }
    }
    fn px(&self) -> (u32, u32) { ((self.cell.0 * self.scale).round() as u32, (self.cell.1 * self.scale).round() as u32) }
    fn begin(&mut self, shell: Shell, folder: Option<&str>, command: Option<String>, size: (usize, usize)) -> isize {
        let id = self.next;
        self.next += 1;
        let mut p = Pane { id, shell, command, began: folder.map(String::from), term: Term::new(size.0, size.1, cfg().term.lines.clamp(100, 100_000) as usize), pty: None, up: 0, marked: None, ended: None, ends: None, left: Default::default(), seen: true };
        (p.term.real, p.term.px) = ([self.colours.ink, self.colours.back], self.px());
        self.start(&mut p, folder);
        self.panes.push(p);
        id
    }
    fn start(&self, p: &mut Pane, folder: Option<&str>) {
        let (usual, at, mut more) = p.shell.begins(folder);
        // For programs that choose light or dark by themselves. Windows keeps their question for the colour (OSC 11) and does not answer.
        more.push(("COLORFGBG", if Color(self.colours.back, 1.0).light() < 0.5 { "15;0" } else { "0;15" }));
        (p.ended, p.ends) = (None, None);
        let r = match pty::whole(p.command.as_ref().unwrap_or(&usual), &at) { Some(c) => Pty::new(&c, &at, &more, (p.term.w, p.term.h), self.me, SAID, ENDS, p.id).map_err(|e| format!("{} cannot be started: {}", p.name(), e.message().trim())), None => Err(format!("{} was not found, neither in the folders of PATH nor in {at}", p.name())) };
        match r { Ok(t) => p.pty = Some(t), Err(e) => { p.term.feed(format!("{e}\r\n\x1b[2m[Enter tries it again, Esc closes it]\x1b[0m\r\n").as_bytes()); p.ended = Some(1); } }
    }
    /// An assistant is typed into a shell, so that the shell is still there when it ends
    fn assist(&mut self, what: &str, shell: Shell, folder: Option<&str>, beside: bool) {
        let shell = if shell.local() { shell } else { self.shells.iter().find(|s| s.local()).cloned().unwrap_or(shell) };
        let next = self.next;
        if beside { self.split(None, Some(shell)); } else { self.open(shell, folder, None); }
        // There may have been no room for it
        if let Some(t) = self.seen(next).and_then(|p| p.pty.as_ref()) { t.send(format!("{what}\r")); }
    }
    fn open(&mut self, shell: Shell, folder: Option<&str>, command: Option<String>) {
        let size = self.cells(self.body());
        let id = self.begin(shell, folder, command, size);
        let n = (self.now + 1).min(self.tabs.len());
        self.tabs.insert(n, Tab { tree: Tree::One(id), at: id, rings: false });
        self.show(n);
    }
    /// The folder of a new one is that of the one in front
    fn folder(&self) -> Option<String> { let p = self.seen(self.at())?; p.term.folder.clone().or_else(|| p.pty.as_ref().and_then(|t| sys::procs::open(t.id, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ)?.folder())) }
    fn split(&mut self, beside: Option<bool>, shell: Option<Shell>) {
        let id = self.at();
        let Some((_, r)) = self.lay().0.into_iter().find(|p| p.0 == id) else { return };
        let beside = beside.unwrap_or(r.w > r.h * 1.6);
        if (if beside { r.w } else { r.h * 1.8 }) < 260.0 { return self.say("There is no room for another one"); }
        let shell = shell.or_else(|| self.seen(id).map(|p| p.shell.clone())).unwrap_or_else(|| self.shell(None));
        let folder = self.folder();
        // The same as `lay` will find
        let size = self.cells(if beside { rect(0.0, 0.0, r.w - ((r.w - GAP) / 2.0).round() - GAP, r.h) } else { rect(0.0, 0.0, r.w, r.h - ((r.h - GAP) / 2.0).round() - GAP) });
        let new = self.begin(shell, folder.as_deref(), None, size);
        let t = &mut self.tabs[self.now];
        if let Some(n) = t.tree.find(id) { *n = Tree::Two { beside, part: 0.5, a: Box::new(Tree::One(id)), b: Box::new(Tree::One(new)) }; }
        t.at = new;
        self.fit();
        self.name();
        self.paint();
    }
    fn show(&mut self, n: usize) {
        self.now = n.min(self.tabs.len().saturating_sub(1));
        if let Some(t) = self.tabs.get_mut(self.now) { t.rings = false; }
        (self.finds, self.link, self.hover) = (None, None, None);
        Field::beat(self.me, false);
        self.fit();
        self.name();
        self.wake();
        self.paint();
    }
    /// Programs that notify only when nobody looks have to know it, also when another tab is in front
    fn look_at(&mut self) {
        let front = if self.active { self.at() } else { 0 };
        for p in &mut self.panes { let on = p.id == front; if p.seen != on { p.seen = on; if p.term.focus && let Some(t) = &p.pty { t.send(if on { "\x1b[I" } else { "\x1b[O" }); } } }
    }
    fn name(&mut self) {
        self.look_at();
        let s = self.seen(self.at()).map_or("hTerm".into(), Pane::title);
        unsafe { let _ = SetWindowTextW(self.me, &windows::core::HSTRING::from(if self.admin { format!("Administrator: {s}") } else { s })); }
    }
    fn drop_pane(&mut self, id: isize) {
        let Some(n) = self.tab_of(id) else { return };
        self.panes.retain(|p| p.id != id);
        self.link = None;
        let mut t = self.tabs.remove(n);
        match t.tree.without(id) {
            Some(tree) => { let mut l = vec![]; tree.all(&mut l); t.tree = tree; if t.at == id { t.at = l[0]; } self.tabs.insert(n, t); }
            None if self.tabs.is_empty() => return win::post(self.me, WM_CLOSE, 1, 0),
            None => if self.now > n || self.now >= self.tabs.len() { self.now -= 1; },
        }
        self.show(self.now);
    }
    /// Programs that run in a shell, for the question before it is closed
    fn busy(&self, ids: &[isize]) -> Vec<String> { if crate::DRY { vec![] } else { self.runs(ids) } }
    fn runs(&self, ids: &[isize]) -> Vec<String> {
        let all = sys::procs::Lister::default().read();
        let mut l: Vec<String> = self.panes.iter().filter(|p| ids.contains(&p.id)).filter_map(|p| p.pty.as_ref().map(|t| t.id)).flat_map(|id| below(&all, id, all.iter().find(|p| p.id == id).map_or("", |p| &p.name), 0)).map(String::from)
            // One that was started without a shell
            .chain(self.panes.iter().filter(|p| ids.contains(&p.id) && p.pty.is_some() && p.command.is_some()).map(Pane::name)).filter(|n| !["conhost", "OpenConsole", "wslhost"].iter().any(|x| n.eq_ignore_ascii_case(x))).collect();
        l.sort();
        l.dedup();
        l
    }
    fn ask(&mut self, what: Ask, title: &str, text: String) {
        if crate::DRY { if yes(self.me, &what, title, &text) { self.shut_now(what); } return; }
        self.question = Some((what, title.into(), text));
        win::post(self.me, ASKING, 0, 0);
    }
    /// By their numbers, because another tab can end while somebody is asked
    fn of(&self, tab: usize) -> Ask { let mut l = vec![]; if let Some(t) = self.tabs.get(tab) { t.tree.all(&mut l); } Ask::Panes(l) }
    fn shut(&mut self, what: Ask) {
        let l: Vec<isize> = if let Ask::Panes(l) = &what { l.clone() } else { self.panes.iter().map(|p| p.id).collect() };
        let busy = self.busy(&l);
        if busy.is_empty() { return self.shut_now(what); }
        let title = match what { Ask::Panes(_) if l.len() == 1 => "Close this terminal?", Ask::Panes(_) => "Close this tab?", _ => "Close hTerm?" };
        self.ask(what, title, format!("{} still {} there and {} at once. What is not saved in it is lost.", busy.join(", "), if busy.len() == 1 { "runs" } else { "run" }, if busy.len() == 1 { "ends" } else { "end" }));
    }
    fn shut_now(&mut self, what: Ask) {
        match what {
            Ask::Panes(l) => for p in l { self.drop_pane(p); },
            Ask::All => win::post(self.me, WM_CLOSE, 1, 0),
            Ask::Paste(n, s) => if let Some(p) = self.pane(n) && let Some(t) = &p.pty { t.send(keys::paste(&s, &p.term)); },
        }
    }

    // What the shells say
    /// What is posted comes before keys, the mouse and timers. So these get their turn first, or nobody could stop a program that writes without an end.
    fn heard(&mut self, id: isize) { if unsafe { GetQueueStatus(QS_INPUT | QS_TIMER | QS_PAINT) } >> 16 != 0 { win::timer(self.me, HEAR, 10) } else { self.take_in(id) } }
    /// Some milliseconds of it at a time
    fn take_in(&mut self, id: isize) {
        let (me, active, now, began) = (self.me, self.active, self.tab_of(id) == Some(self.now), Instant::now());
        let Some(p) = self.pane(id) else { return };
        let (was, title) = (p.term.screen(), p.term.title.clone());
        let more = loop {
            if p.left.1 >= p.left.0.len() { p.left = (p.pty.as_ref().map(|t| t.inbox.take()).unwrap_or_default(), 0); if p.left.0.is_empty() { break false; } }
            let to = (p.left.1 + 8192).min(p.left.0.len());
            p.term.feed(&p.left.0[p.left.1..to]);
            p.left.1 = to;
            if began.elapsed().as_millis() >= 8 { break true; }
        };
        let answer = std::mem::take(&mut p.term.answer);
        if let Some(t) = &p.pty && !answer.is_empty() { t.send(answer); }
        // What somebody reads further up stays where it is
        if p.up > 0 { p.up = (p.up + p.term.screen() - was).min(p.term.screen() - p.term.first()); }
        let (rings, copied, holds, new, ends) = (std::mem::take(&mut p.term.rings), p.term.copied.take(), p.term.holds, p.term.title != title, p.ends.filter(|_| !more));
        if let Some(s) = copied && active && now { self.say(if copy(me, &s) { format!("A program has copied: {}", s.trim().chars().take(40).map(|c| if c.is_control() { ' ' } else { c }).collect::<String>()) } else { TAKEN.into() }); }
        if rings && !(now && active) && let Some(n) = self.tab_of(id) {
            self.tabs[n].rings = true;
            if !active && !crate::DRY { unsafe { let _ = FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: me, dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 3, dwTimeout: 0 }); } }
        }
        if new && now { self.name(); }
        if now && let Some(f) = &mut self.finds { f.old = true; }
        if more { win::post(me, SAID, 0, id); }
        if let Some(code) = ends { return self.over(id, code); }
        // While more comes, a picture now and then is enough
        if now || new || rings { self.soon(if holds { 120 } else if more { 40 } else { 0 }); }
    }
    /// Shortest time between two pictures: 60 a second for somebody who types. What only runs by gets a seventh of a core, so a slow PC draws fewer.
    fn gap(&self) -> u32 { if self.typed.elapsed().as_millis() < 1000 { 15 } else { (self.cost * 6.0).clamp(15.0, 100.0) as u32 } }
    /// `ms`: later, because something better may come
    fn soon(&mut self, ms: u32) {
        // A picture that is complete does not wait for the time of one that was not
        if unsafe { IsIconic(self.me) }.as_bool() || self.waits && ms > 0 { return; }
        let (since, gap) = (self.painted.elapsed().as_millis() as u32, self.gap());
        if ms == 0 && since >= gap { win::stop(self.me, PAINT); return self.paint(); }
        self.waits = true;
        win::timer(self.me, PAINT, ms.max(gap.saturating_sub(since)).max(10));
    }
    fn gone(&mut self, id: isize, code: u32) { if let Some(p) = self.pane(id) { p.ends = Some(code); } self.take_in(id); }
    fn over(&mut self, id: isize, code: u32) {
        let Some(p) = self.pane(id) else { return };
        // Ctrl + C at an empty prompt or a plain exit
        if code == 0 || code == 0xC000013A { return self.drop_pane(id); }
        (p.pty, p.ended, p.ends) = (None, Some(code), None);
        // What it has switched on is of no use for the next one
        p.term.feed(b"\x1b[?1049l\x1b[!p\x1b[?9001;1004;1000;1006;2004;2026;2031l");
        // Crashes are known by their number in hex
        let code = if code > 0xFFFF { format!("{code:#X}") } else { code.to_string() };
        p.term.feed(format!("\r\n\x1b[0m\x1b[2m[{} has ended with {code}. Enter starts it again, Esc closes it]\x1b[0m\r\n", p.name()).as_bytes());
        self.paint();
    }
    /// The cursor blinks only while somebody is there
    fn wake(&mut self) { (self.typed, self.lit) = (Instant::now(), true); let ms = unsafe { GetCaretBlinkTime() }; if self.active && self.finds.is_none() && !cfg().term.still && ms > 0 && ms < 60_000 { win::timer(self.me, BLINK, ms); } }
    fn send(&mut self, d: Vec<u8>) {
        let id = self.at();
        self.wake();
        let Some(p) = self.pane(id) else { return };
        (p.up, p.marked) = (0, None);
        match (&p.pty, p.ended) {
            (Some(t), _) => t.send(d),
            (None, Some(_)) => match d.first() { Some(b'\r') => { let n = self.panes.iter().position(|p| p.id == id).unwrap_or(0); let mut p = self.panes.remove(n); let folder = p.term.folder.clone().or(p.began.clone()); self.start(&mut p, folder.as_deref()); self.panes.insert(n, p); } Some(0x1B) => return self.drop_pane(id), _ => {} },
            _ => {}
        }
        self.soon(0);
    }
    fn paste(&mut self, s: String) {
        let id = self.at();
        let Some(p) = self.seen(id) else { return };
        let lines = keys::lines(&s);
        // Without the marks for a paste, each line would run at once
        if lines > 1 && !p.term.pastes {
            let first = s.lines().take(4).map(|l| l.chars().take(70).collect::<String>()).collect::<Vec<_>>().join("\n");
            return self.ask(Ask::Paste(id, s), &format!("Paste {lines} lines?"), format!("This program runs each of them at once.\n\n{first}{}", if lines > 4 { "\n..." } else { "" }));
        }
        let d = keys::paste(&s, &p.term);
        self.send(d);
    }
    /// `false`: nothing is marked
    fn take_copy(&mut self) -> bool {
        let (id, me) = (self.at(), self.me);
        let Some(p) = self.pane(id) else { return false };
        let Some(m) = p.marked else { return false };
        let s = p.term.text(m.a, m.b, m.block);
        if !s.is_empty() && !copy(me, &s) { self.say(TAKEN); return true; }
        p.marked = None;
        self.paint();
        !s.is_empty()
    }
    fn scroll(&mut self, id: isize, by: isize) { if let Some(p) = self.pane(id) { let most = p.term.screen() - p.term.first(); let up = (p.up as isize + by).clamp(0, most as isize) as usize; if up != p.up { p.up = up; self.paint(); } } }

    fn look(&mut self, jump: bool) {
        let id = self.at();
        let Some(mut f) = self.finds.take() else { return };
        if let Some(p) = self.pane(id) {
            f.l = p.term.find(f.what.trim());
            if jump { let (first, h) = (p.first(), p.term.h); f.at = f.l.iter().rposition(|x| x.0.0 < first + h).unwrap_or(0); }
            f.at = f.at.min(f.l.len().saturating_sub(1));
            f.old = false;
        }
        self.finds = Some(f);
        if jump { self.show_find(); }
    }
    fn step(&mut self, by: isize) { if let Some(f) = &mut self.finds && !f.l.is_empty() { f.at = (f.at as isize + by).rem_euclid(f.l.len() as isize) as usize; } self.show_find(); self.paint(); }
    fn show_find(&mut self) {
        let id = self.at();
        let Some(n) = self.finds.as_ref().and_then(|f| f.l.get(f.at)).map(|f| f.0.0) else { return };
        if let Some(p) = self.pane(id) { let (first, h) = (p.first(), p.term.h); if n < first || n >= first + h { p.up = p.term.screen().saturating_sub(n.saturating_sub(h / 2)).min(p.term.screen() - p.term.first()); } }
    }
    fn zoom(&mut self, to: f32) {
        let to = to.clamp(6.0, 40.0);
        if to == self.letters { return; }
        (self.letters, self.cell) = (to, grid(to, self.scale));
        keep(|t| t.letters = to as u32);
        self.fit();
        self.paint();
    }
    /// The settings have changed, here or in another window
    fn fresh(&mut self) {
        config::reload();
        let c = cfg();
        code_font(&c.term.font, true);
        self.letters = c.term.letters.clamp(6, 40) as f32;
        self.cell = grid(self.letters, self.scale);
        self.colours = draw::colours(&c.term.colours, &theme());
        self.shells = shells::all(&c.term.shells);
        let real = [self.colours.ink, self.colours.back];
        for p in &mut self.panes { if p.term.real != real { p.term.real = real; if p.term.looks && let Some(t) = &p.pty { t.send(p.term.look()); } } }
        ops::menus_dark(theme().dark);
        self.fit();
        self.paint();
    }
    fn entry(&self, s: &'static str, name: impl Into<String>, keys: &'static str, f: impl FnOnce(&mut Window) + 'static) -> Item { let me = self.me.0 as isize; Item { keys, ..item(s, name, move || with(HWND(me as _), f)) } }
    fn choose(&self, name: String, on: bool, f: impl FnOnce(&mut Terminal) + 'static) -> Item { self.entry(if on { sign::CHECK } else { "" }, name, "", move |v| { keep(f); v.fresh(); }) }
    fn below(&self, h: Hit) -> POINT { let r = self.hots.iter().find(|x| x.1 == h).map_or(rect(0.0, 0.0, 0.0, TOP), |x| x.0); let mut p = POINT { x: ((r.x + r.w / 2.0) * self.scale) as i32, y: (r.bottom() * self.scale) as i32 }; unsafe { let _ = ClientToScreen(self.me, &mut p); } p }
}

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { self.hear(m, w, l) }
    fn cursor(&self, l: LPARAM) -> PCWSTR {
        let at = win::spot(l, self.scale);
        match self.hit(at) { Some(Hit::Body(n)) => if self.link.as_ref().is_some_and(|k| k.0 == n) && win::held(VK_CONTROL) { IDC_HAND } else if self.seen(n).is_some_and(|p| p.term.mouse != vt::Mouse::Off) { IDC_ARROW } else { IDC_IBEAM }, Some(Hit::Find) => IDC_IBEAM, Some(Hit::Edge(n)) => if self.lay().1.get(n).is_some_and(|e| e.1) { IDC_SIZEWE } else { IDC_SIZENS }, Some(Hit::Bar(_) | Hit::Other) | None => IDC_ARROW, _ => IDC_HAND }
    }
    fn touched(&mut self) { self.paint(); }
}
