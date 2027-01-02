//! File manager. Reading, copying and searching run on worker threads.
mod lay;
mod many;
mod over;
pub(crate) mod pack;
mod space;
pub mod tint;
mod twice;
pub mod list;
pub mod ops;
mod paint;
mod peek;
pub mod pick;

use crate::{
    config::{self, cfg},
    shell::{self, icon, menu::{self, Item as Entry, item, line}, search, sh},
    sys::{self, reg::{self, Root}},
    ui::{Glide, ask, draw::*, field::{BLINK, Did, EDIT, Field}, sign, theme, win::{self, DONE, View}},
    waiting,
};
use list::{By, Drive, Item, Place, See};
use ops::{Done, Job, Undo};
use std::{collections::HashSet, path::{Path, PathBuf}, rc::Rc, sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::FileSystem::*,
        System::{DataExchange::COPYDATASTRUCT, Ole::*, Threading::*},
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR},
};

const READ: u32 = win::APP + 100; // w: Box<Answer>, l 1: more follows
const CHANGED: u32 = win::APP + 101; // something in the folder, w: turn
const FINISHED: u32 = win::APP + 102; // w: Box<Done>
const SIDE: u32 = win::APP + 103; // w: Box<Vec<Drive>>
const WEIGHED: u32 = win::APP + 105; // w: Box<(PathBuf, u64)>
/// Handled outside of the view, because these calls block until the drag or menu ends
const DRAG: u32 = win::APP + 106;
const NATIVE: u32 = win::APP + 107;
const OPEN: usize = 0x4642; // WM_COPYDATA: a path from a second start
/// An update is about to replace the exe: save the tabs and close
pub const RENEW: u32 = win::APP + 108;
const PEEKED: u32 = win::APP + 109; // w: Box<peek::Arrived>
const TWICE: u32 = win::APP + 110; // w: Box<twice::News>
const SPACE: u32 = win::APP + 111; // w: Box<space::Node>
const DATES: u32 = win::APP + 114; // w: Box<many::Dates>

const TOAST: usize = 31;
const SCANS: usize = 32;

type Answer = (u64, Result<Vec<Item>, String>);
#[derive(Clone, PartialEq, Debug)]
enum Hit { /** The row for choosing a file: name, type, yes, no, Windows' own window */ Pick(usize), Tab(usize), TabClose(usize), NewTab, AllTabs, Min, Max, Close, Back, Forward, Again, Address, Crumb(PathBuf), Find, FindClear, Side(usize), Head(By), Item(usize), Bar, Card(PathBuf), Sort, View, /** View buttons in the corner */ See(See), Details, More, Act(Act), Name, Over(usize), Beside(Option<usize>), /** Column border */ Edge(usize), /** Title of a group */ Fold(usize), /** Hyper may write into protected folders */ Allow }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Open, Copy, Cut, Rename, Delete, Restore, Empty, Menu }

struct Tab { place: Place, all: Vec<Rc<Item>>, items: Vec<Rc<Item>>, chosen: HashSet<PathBuf>, at: usize, anchor: usize, scroll: Glide, /** Title and count */ groups: Vec<(String, usize)>, /** Folded ones */ shut: HashSet<String>, back: Vec<Place>, forward: Vec<Place>, /** Request id, older answers are dropped */ turn: u64, waits: Option<Instant>, /** How long the last reading took */ took: Duration, error: Option<String>, find: String, /** Select these after loading, and start renaming */ then: Option<(Vec<PathBuf>, bool)>, watch: Option<Watch> }
/// A thread that works for a tab, watching its folder or searching. It stops on drop.
struct Watch(Arc<Bell>);
impl Drop for Watch { fn drop(&mut self) { unsafe { let _ = SetEvent(self.0.handle()); } } }
/// Closed by the last one that has it, the thread or the tab
struct Bell(isize);
impl Bell {
    fn new() -> Option<Arc<Bell>> { Some(Arc::new(Bell(unsafe { CreateEventW(None, true, false, None) }.ok()?.0 as isize))) }
    fn handle(&self) -> HANDLE { HANDLE(self.0 as _) }
    fn rang(&self) -> bool { unsafe { WaitForSingleObject(self.handle(), 0) == WAIT_OBJECT_0 } }
}
impl Drop for Bell { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.handle()); } } }

struct Files {
    /** Another program opens or saves with it */ pick: Option<pick::Pick>,
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, tabs: Vec<Tab>, tab: usize, hots: Vec<(Rect, Hit)>, hover: Option<Hit>,
    /** Path, name, icon, group */ side: Vec<(PathBuf, String, &'static str, u8)>, drives: Vec<Drive>,
    view: See, by: By, down: bool, apart: bool, lay: lay::Lay, laid: Option<lay::Key>, /** Hidden extension while renaming */ tail: String, typing: &'static str, address: Field, find: Field, name: Field, naming: Option<PathBuf>,
    /** Position and item of the mouse down, and whether pulling from there selects */ press: Option<((f32, f32), Option<usize>, bool)>, /** Selection frame: its start in the list, and the mouse in the window */ frame: Option<((f32, f32), (f32, f32))>, /** Chosen before the frame */ before: HashSet<PathBuf>, /** Ctrl: the frame turns what it touches around */ flip: bool, bar: Option<f32>,
    drop: Option<PathBuf>, cut: Vec<PathBuf>, undo: Vec<Undo>, toast: Option<(String, Instant)>, /** The line says that Windows blocked something */ blocked: bool, quick: (String, Instant), pill: Glide, weight: Option<(PathBuf, u64)>, body: Rect, busy: usize, /** Where Tab has come to beside the list */ focus: Option<Hit>, /** Closed, but something is still being copied */ closing: bool, active: bool, /** Placement before full screen */ full: Option<WINDOWPLACEMENT>, over: Option<over::Over>, /** Second pane: tab index, on the left */ beside: Option<usize>, right: bool, /** Column being resized and its start */ edge: Option<(usize, f32, f32)>, peeks: Option<peek::Peek>, /** Entrance animation */ come: Glide,
}

static TURN: AtomicU64 = AtomicU64::new(0);

pub fn run(path: &str) {
    unsafe { let _ = OleInitialize(None); }
    let path = path.trim_matches('"');
    // Single window. A second start opens a tab in it.
    let (first, (here, any)) = (crate::first("Hyper.Files"), crate::sys::windows::own("Hyper.Files"));
    // On another virtual desktop a new window opens. `!first && !any`: the first instance is still starting, or hangs.
    let here = here.or_else(|| if !first && !any { win::other("Hyper.Files") } else { None });
    if let Some(h) = here {
        let b: Vec<u16> = path.encode_utf16().collect();
        let c = COPYDATASTRUCT { dwData: OPEN, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ };
        unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 1000, None); if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } }
        win::focus(h);
        return;
    }
    let Ok((h, _view)) = window(path, 0.0).inspect_err(|e| crate::log(&format!("files: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().window.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(after);
    unsafe { let _ = RevokeDragDrop(h); }
    shell::forget_all();
    win::forget();
}
/// What cannot be done inside of the view, because it blocks
fn after(m: &MSG) -> bool {
    match m.message {
        DRAG => {
            let l = with(m.hwnd, |f| f.chosen()).unwrap_or_default();
            if !l.is_empty() && let Some((to, moves)) = ops::pull(m.hwnd, &l) { with(m.hwnd, |f| f.job(if moves { Job::Move(l, to) } else { Job::Copy(l, to) })); }
            true
        }

        NATIVE => { if let Some((l, d)) = with(m.hwnd, |f| (f.chosen(), f.tab().place.dir().map(Path::to_path_buf))) { ops::windows_menu(m.hwnd, &l, d.as_deref(), win::pointer()); } true }
        _ => false,
    }
}
/// `scale`: only for tests, 0 uses the screen's
fn window(path: &str, scale: f32) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Files>>)> { window_as(path, scale, "Hyper.Files", "Files", None) }
fn window_as(path: &str, scale: f32, class: &'static str, title: &'static str, pick: Option<pick::Pick>) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Files>>)> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = cfg().window.filter(|_| scale == 0.0).map_or((900.0, 580.0), |w| ((w.0 as f32).max(600.0), (w.1 as f32).max(340.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    crate::ui::draw::windows_font();
    let mut v = Files::new();
    v.scale = s.scale;
    let picks = pick.is_some();
    v.pick = pick;
    let style = win::Style { class, title, style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = win::open(v, style)?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h); // icons come to this window
        v.colors();
        unsafe {
            // Custom title bar. One pixel of the frame stays for the shadow.
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() });
            let t: IDropTarget = ops::Land { me: h.0 as isize, over }.into();
            let _ = RegisterDragDrop(h, &t);
        }
        v.sidebar();
        let old = if picks { vec![] } else { cfg().tabs.clone() };
        if !old.is_empty() { config::change(|c| c.tabs.clear()); }
        for t in &old { v.visit(t); }
        if old.is_empty() || !path.is_empty() { v.visit(path); }
    }
    win::bare(h);
    { let mut v = v.borrow_mut(); v.resize(); v.paint(); }
    Ok((h, v))
}
/// `None` while the view is borrowed
fn with<T>(h: HWND, f: impl FnOnce(&mut Files) -> T) -> Option<T> { let v = win::find(h)?; let mut v = v.try_borrow_mut().ok()?; Some(f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Files) })) }
/// Drop target feedback
fn over(h: isize, at: Option<POINTL>) -> Option<PathBuf> {
    let h = HWND(h as _);
    with(h, |f| {
        let to = at.and_then(|p| { let mut p = POINT { x: p.x, y: p.y }; unsafe { let _ = ScreenToClient(h, &mut p); } f.fall((p.x as f32 / f.scale, p.y as f32 / f.scale)) });
        if to != f.drop { f.drop = to.clone(); f.paint(); }
        to
    })?
}

/// On a server, which may not answer for half a minute. The window does not wait for it longer than a moment.
fn far(p: &Path) -> bool { let s = p.as_os_str().to_string_lossy(); s.starts_with(r"\\") && !s.starts_with(r"\\?\") && !s.starts_with(r"\\.\") || s.as_bytes().get(1) == Some(&b':') && unsafe { GetDriveTypeW(&HSTRING::from(&s[..2])) == 4 } }
fn soon(p: &Path, ask: fn(&Path) -> bool, without: bool) -> bool {
    if !far(p) { return ask(p); }
    let ((to, from), p) = (std::sync::mpsc::channel(), p.to_path_buf());
    std::thread::spawn(move || to.send(ask(&p)));
    from.recv_timeout(Duration::from_millis(1500)).unwrap_or(without)
}
/// Without an answer it is taken for a folder, and the list says what becomes of it
fn is_dir(p: &Path) -> bool { soon(p, Path::is_dir, true) }
fn is_file(p: &Path) -> bool { soon(p, Path::is_file, false) }
/// Parses typed or passed paths: environment variables, files (opens their folder), relative to `at`
fn place_of(s: &str, at: &Path) -> Place {
    let s = s.trim().trim_matches('"');
    if s.is_empty() || s.eq_ignore_ascii_case("home") { return Place::Home; }
    if s.eq_ignore_ascii_case("recycle bin") || s.eq_ignore_ascii_case("shell:recyclebinfolder") { return Place::Bin; }
    let p = path_of(s, at);
    if is_file(&p) { p.parent().map_or(Place::Home, |d| Place::Dir(d.into())) } else { Place::Dir(p) }
}
fn path_of(s: &str, at: &Path) -> PathBuf {
    let mut t = s.trim().trim_matches('"').to_string();
    while let Some(a) = t.find('%') { let Some(b) = t[a + 1..].find('%').map(|b| a + 1 + b) else { break }; let v = std::env::var(&t[a + 1..b]).unwrap_or_default(); if v.is_empty() { break; } t.replace_range(a..=b, &v); }
    // Icons only resolve with backslashes
    let mut t = t.replace('/', "\\");
    if t.len() == 2 && t.ends_with(':') { t.push('\\'); }
    let p = at.join(t);
    std::path::absolute(&p).unwrap_or(p)
}
/// Splits `code .` into executable and arguments, searched in PATH and App Paths,
/// never in the current folder: a cmd.exe in Downloads must not run
fn program(s: &str) -> Option<(PathBuf, String)> {
    let (name, rest) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
    if name.is_empty() || name.contains(['\\', '/', ':', '"']) { return None; }
    let ends = [".com", ".exe", ".bat", ".cmd", ".msc"];
    let names: Vec<String> = if ends.iter().any(|e| name.to_lowercase().ends_with(e)) { vec![name.into()] } else { ends.iter().map(|e| format!("{name}{e}")).collect() };
    // App execution aliases (`wt`) are reparse points that only `symlink_metadata` can read
    let there = |p: &PathBuf| std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let listed = |n: &String| [Root::User, Root::Machine].into_iter().find_map(|r| reg::string(r, &format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{n}"), "")).map(|p| PathBuf::from(p.trim_matches('"')));
    let found = std::env::split_paths(&path).filter(|d| d.is_absolute()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(there).or_else(|| names.iter().filter_map(listed).find(there));
    found.map(|p| (p, rest.trim().to_string()))
}

impl Files {
    fn new() -> Files {
        let z = Glide::at(0.0);
        Files {
            me: HWND::default(), scale: 1.0, w: 0.0, h: 0.0, surface: Surface::default(), tabs: vec![], tab: 0, hots: vec![], hover: None, side: vec![], drives: vec![],
            pick: None, view: See::Details, by: By::Name, down: false, apart: false, lay: Default::default(), laid: None, tail: String::new(), typing: "", address: Field::default(), find: Field::default(), name: Field::only(|c| (!c.is_control() && !r#"\/:*?"<>|"#.contains(c)).then_some(c), 240), naming: None,
            press: None, frame: None, before: HashSet::new(), flip: false, bar: None, drop: None, cut: vec![], undo: vec![], toast: None, blocked: false, quick: (String::new(), Instant::now()), pill: z, weight: None, body: Rect::default(), busy: 0, focus: None, closing: false, active: true, full: None, over: None, beside: None, right: false, edge: None, peeks: None, come: Glide::at(1.0),
        }
    }
    fn tab(&self) -> &Tab { &self.tabs[self.tab] }
    fn tab_mut(&mut self) -> &mut Tab { &mut self.tabs[self.tab] }
    fn grid(&self) -> bool { !matches!(self.view, See::Details | See::List) && self.tab().place != Place::Home }
    fn chosen(&self) -> Vec<PathBuf> { let t = self.tab(); t.items.iter().filter(|i| t.chosen.contains(&i.path)).map(|i| i.path.clone()).collect() }
    fn chosen_items(&self) -> Vec<Rc<Item>> { let t = self.tab(); t.items.iter().filter(|i| t.chosen.contains(&i.path)).cloned().collect() }

    fn colors(&self) {
        let t = theme();
        ops::menus_dark(t.dark);
        let c = |c: Color| (c.0 & 255) << 16 | (c.0 & 0xFF00) | c.0 >> 16 & 255;
        for (a, v) in [(DWMWA_CAPTION_COLOR, c(t.back)), (DWMWA_BORDER_COLOR, c(t.line)), (DWMWA_USE_IMMERSIVE_DARK_MODE, t.dark as u32)] { unsafe { let _ = DwmSetWindowAttribute(self.me, a, &v as *const u32 as _, 4); } }
    }
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        let pane = |f: &Files| !f.tabs.is_empty() && f.pane() > 0.0;
        let had = pane(self);
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
        self.space_lay();
        if !had && pane(self) { self.weigh(); }
    }
    fn sidebar(&mut self) {
        self.side = vec![(PathBuf::from("home"), "Home".into(), sign::HOME, 0)];
        self.side.extend(list::usual().into_iter().map(|(p, s, g)| { let n = Place::Dir(p.clone()).title(); (p, n, s, g) }));
        self.side.extend(cfg().places.iter().map(|p| { let p = PathBuf::from(p); let n = Place::Dir(p.clone()).title(); (p, n, sign::PIN, 3) }));
        let me = self.me.0 as isize;
        std::thread::spawn(move || drives_to(me));
    }

    fn remember(&self) { if self.pick.is_some() { return; } let now = win::size_to_keep(self.me, &self.full, self.scale); if now.is_some() && cfg().window != now { config::change(|c| c.window = now); } }

    /// Opens a path in a new tab. For a file: its folder with the file selected.
    fn visit(&mut self, s: &str) {
        if let Some(p) = s.strip_prefix("twice:").map(PathBuf::from) && p.is_dir() { self.open_tab(Place::Dir(p.clone())); return self.twice_begin(p); }
        // "space:" opens the disk usage map
        if let Some(p) = s.strip_prefix("space:").map(PathBuf::from) && p.is_dir() { self.open_tab(Place::Dir(p.clone())); return self.space_begin(p); }
        self.open_tab(place_of(s, Path::new("")));
        let f = path_of(s, Path::new(""));
        if self.tab().place.dir() == f.parent() && is_file(&f) { self.tab_mut().then = Some((vec![f], false)); }
    }
    fn open_tab(&mut self, p: Place) {
        let t = Tab { place: p, all: vec![], items: vec![], chosen: HashSet::new(), at: 0, anchor: 0, scroll: Glide::at(0.0), groups: vec![], shut: HashSet::new(), back: vec![], forward: vec![], turn: 0, waits: None, took: Duration::ZERO, error: None, find: String::new(), then: None, watch: None };
        self.over = None;
        self.leave();
        let n = if self.tabs.is_empty() { 0 } else { self.tab + 1 };
        self.tabs.insert(n, t);
        if let Some(b) = &mut self.beside && *b >= n { *b += 1; }
        self.tab = n;
        self.arrive();
        self.load();
    }
    fn close_tab(&mut self, n: usize) {
        if self.tabs.len() == 1 { return win::post(self.me, WM_CLOSE, 0, 0); }
        self.leave();
        self.tabs.remove(n);
        self.beside = self.beside.filter(|b| *b != n).map(|b| if b > n { b - 1 } else { b });
        if self.tab > n || self.tab >= self.tabs.len() { self.tab -= 1; }
        if self.beside == Some(self.tab) { self.beside = None; }
        self.arrive();
        self.paint();
    }
    fn show_tab(&mut self, n: usize) { if n < self.tabs.len() && n != self.tab { self.over = None; self.leave(); if self.beside == Some(n) { self.beside = Some(self.tab); self.right ^= true; } self.tab = n; self.arrive(); self.reload(); self.paint(); } }
    fn usual(&self) -> list::Shown { list::usually(&self.tab().place, See::of(cfg().get("files_view")).unwrap_or(See::Details)) }
    fn show_as(&mut self, now: list::Shown) {
        let turned = now.0 != self.view;
        (self.view, self.by, self.down, self.apart) = now;
        if let Some(k) = known_as(&self.tab().place) {
            let usual = now == self.usual();
            // Limited, because the settings file is read often
            config::change(|c| { if usual { c.folders.remove(&k); } else { if c.folders.len() >= 500 { c.folders.pop_first(); } c.folders.insert(k, list::told(now)); } });
        }
        self.arrange();
        if turned { self.tab_mut().scroll.jump(0.0); self.paint(); self.see(); }
        self.paint();
    }
    fn zoom(&mut self, by: isize) {
        if self.tab().place == Place::Home { return; }
        let n = list::VIEWS.iter().position(|v| v.0 == self.view).unwrap_or(0) as isize;
        self.show_as((list::VIEWS[(n + by).clamp(0, list::VIEWS.len() as isize - 1) as usize].0, self.by, self.down, self.apart));
    }
    /// The search text belongs to the tab
    fn leave(&mut self) { self.stop_typing(); if let Some(t) = self.tabs.get_mut(self.tab) { t.find = self.find.to_string(); } }
    fn arrive(&mut self) {
        let p = &self.tab().place;
        (self.view, self.by, self.down, self.apart) = known_as(p).and_then(|k| cfg().folders.get(&k).and_then(|s| list::heard(s))).unwrap_or_else(|| self.usual());
        let f = self.tab().find.clone();
        self.find.put(&f);
        let t = self.tab().place.title();
        unsafe { let _ = SetWindowTextW(self.me, &HSTRING::from(format!("{t} - Files"))); }
    }
    fn go(&mut self, p: Place) {
        self.over = None;
        if p == self.tab().place { return self.reload(); }
        let t = self.tab_mut();
        let was = std::mem::replace(&mut t.place, p);
        t.back.push(was);
        t.forward.clear();
        self.fresh();
    }
    fn step(&mut self, back: bool) {
        if self.over.is_some() { return self.over_end(); }
        let t = self.tab_mut();
        let Some(p) = (if back { t.back.pop() } else { t.forward.pop() }) else { return };
        let was = std::mem::replace(&mut t.place, p);
        // Select the folder we came from
        if let Place::Dir(w) = &was { t.then = Some((vec![w.clone()], false)); }
        if back { t.forward.push(was) } else { t.back.push(was) }
        self.fresh();
    }
    fn up(&mut self) {
        let p = match &self.tab().place { Place::Dir(p) => p.parent().map_or(Place::Home, |u| Place::Dir(u.into())), Place::Find(p, _) => Place::Dir(p.clone()), _ => return };
        let was = self.tab().place.clone();
        self.go(p);
        if let Place::Dir(w) = was { self.tab_mut().then = Some((vec![w], false)); }
    }
    fn fresh(&mut self) {
        self.stop_typing();
        let t = self.tab_mut();
        (t.all, t.items, t.groups, t.at, t.anchor, t.scroll, t.error) = (vec![], vec![], vec![], 0, 0, Glide::at(0.0), None);
        t.chosen.clear();
        t.shut.clear();
        t.find.clear();
        self.weight = None;
        self.arrive();
        self.load();
        self.paint();
    }
    fn reload(&mut self) { self.load(); }
    fn load(&mut self) {
        let turn = TURN.fetch_add(1, SeqCst) + 1;
        let me = self.me.0 as isize;
        let bell = Bell::new();
        // A large folder on a slow disk is not read again and again while a download grows in it
        if let (Place::Dir(p), Some(b)) = (&self.tab().place, &bell) { watch(p.clone(), me, turn, b.clone(), (self.tab().took * 12).clamp(Duration::from_millis(220), Duration::from_secs(15))); }
        let t = self.tab_mut();
        (t.turn, t.waits, t.watch) = (turn, Some(Instant::now()), bell.clone().map(Watch));
        // What is seen already is not replaced by a part of it
        let (place, empty) = (t.place.clone(), t.all.is_empty());
        let (by, down) = (self.by, self.down);
        if let Place::Find(d, q) = &place {
            let text = format!("\"{}\" {q}", d.to_string_lossy().trim_end_matches('\\').to_string() + "\\");
            if search::ask(self.me, &text, HITS as u32) { return; }
        }
        std::thread::spawn(move || {
            unsafe { let _ = OleInitialize(None); }
            let post = |r: Result<Vec<Item>, String>, more: bool| win::post(HWND(me as _), READ, Box::into_raw(Box::new((turn, r) as Answer)) as usize, more as isize);
            let r = match &place {
                Place::Home => { drives_to(me); Ok(vec![]) }
                Place::Bin => Ok(list::bin()),
                Place::Dir(p) => list::read_on(p, &|l| if empty { post(Ok(l.to_vec()), true) }).map_err(|e| match e.kind() { std::io::ErrorKind::PermissionDenied => "Windows does not let you look into this folder.".into(), std::io::ErrorKind::NotFound => "This folder is not there any more.".into(), _ => plain(&e) }),
                Place::Find(d, q) => Ok(find(d, q, &|| bell.as_ref().is_some_and(|b| b.rang()), &|l| post(Ok(l.to_vec()), true))),
            };
            post(r.map(|mut l| { list::sort(&mut l, by, down); l }), false);
        });
    }
    /// Sorts and filters
    fn arrange(&mut self) {
        self.laid = None;
        // List view has no room for group titles
        let (hidden, by, down, apart) = (cfg().on("files_hidden"), self.by, self.down, self.apart && self.view != See::List);
        let q = self.find.trim().to_lowercase();
        let pick = self.pick.take();
        let fits = |i: &Item| pick.as_ref().is_none_or(|p| p.fits(i));
        let t = self.tab_mut();
        let at = t.items.get(t.at).map(|i| i.path.clone());
        let words: Vec<&str> = q.split(' ').filter(|w| !w.is_empty()).collect();
        let mut l: Vec<Rc<Item>> = t.all.iter().filter(|i| (hidden || !i.hidden) && fits(i) && { let n = i.name.to_lowercase(); words.iter().all(|w| n.contains(w)) }).cloned().collect();
        list::sort(&mut l, by, down);
        t.groups = if apart { list::group(&mut l, by, down) } else { vec![] };
        t.items = l;
        if !t.chosen.is_empty() { let there: HashSet<&Path> = t.items.iter().map(|i| i.path.as_path()).collect(); t.chosen.retain(|p| there.contains(p.as_path())); }
        if let Some(p) = at { t.at = t.items.iter().position(|i| i.path == p).unwrap_or(t.at); }
        t.at = t.at.min(t.items.len().saturating_sub(1));
        t.anchor = t.anchor.min(t.items.len().saturating_sub(1));
        self.pick = pick;
    }
    fn arrived(&mut self, (turn, r): Answer, more: bool) {
        let Some(n) = self.tabs.iter().position(|t| t.turn == turn) else { return };
        let t = &mut self.tabs[n];
        if !more { t.took = t.waits.take().map_or(Duration::ZERO, |w| w.elapsed()); }
        match r { Ok(l) => (t.all, t.error) = (l.into_iter().map(Rc::new).collect(), None), Err(e) => (t.all, t.error) = (vec![], Some(e)) }
        if n != self.tab {
            if self.beside == Some(n) { let hidden = cfg().on("files_hidden"); let t = &mut self.tabs[n]; t.items = t.all.iter().filter(|i| hidden || !i.hidden).cloned().collect(); list::sort(&mut t.items, By::Name, false); self.paint(); }
            return;
        }
        if self.tabs[n].items.is_empty() { self.come = Glide::at(0.0); self.come.slide(1.0, 400.0); win::animate(self.me); }
        self.arrange();
        // Select new files, and start renaming a new folder
        let t = self.tab_mut();
        if !more && let Some((l, name)) = t.then.take() {
            let l: HashSet<PathBuf> = l.into_iter().collect();
            if let Some(at) = t.items.iter().position(|i| l.contains(&i.path)) {
                (t.at, t.anchor) = (at, at);
                t.chosen = t.items.iter().filter(|i| l.contains(&i.path)).map(|i| i.path.clone()).collect();
                self.see();
                if name { self.rename(); }
            }
        }
        self.weigh();
        self.paint();
        self.pill();
    }

    fn choose(&mut self, n: usize, ctrl: bool, shift: bool) {
        let away: HashSet<usize> = (0..self.tab().items.len()).filter(|n| self.away(*n)).collect();
        let t = self.tab_mut();
        let Some(i) = t.items.get(n).map(|i| i.path.clone()) else { return };
        if shift {
            if !ctrl { t.chosen.clear(); }
            for k in (t.anchor.min(n)..=t.anchor.max(n)).filter(|k| !away.contains(k)) { t.chosen.insert(t.items[k].path.clone()); }
        } else if ctrl { if !t.chosen.remove(&i) { t.chosen.insert(i); } t.anchor = n; } else { t.chosen.clear(); t.chosen.insert(i); t.anchor = n; }
        t.at = n;
        self.weigh();
        self.pill();
    }
    fn none(&mut self) { self.tab_mut().chosen.clear(); self.weight = None; self.pill(); }
    fn all(&mut self) { let l = (0..self.tab().items.len()).filter(|n| !self.away(*n)).map(|n| self.tab().items[n].path.clone()).collect(); self.tab_mut().chosen = l; self.weigh(); self.pill(); self.paint(); }
    fn pill(&mut self) { let on = !self.tab().chosen.is_empty() && !matches!(self.tab().place, Place::Home); self.pill.go(on as i32 as f32, 170.0); win::animate(self.me); }
    fn weigh(&mut self) {
        self.name_it();
        let l = self.chosen_items();
        // Only for what the pane shows
        let i = if let [i] = &l[..] { Some(i).filter(|i| i.dir && self.pane() > 0.0) } else { None };
        if i.is_some_and(|i| self.weight.as_ref().is_some_and(|w| w.0 == i.path)) { return; }
        static NOW: AtomicU64 = AtomicU64::new(0);
        // Whatever was counted before stops here
        let n = NOW.fetch_add(1, SeqCst) + 1;
        self.weight = None;
        let Some((p, me)) = i.map(|i| (i.path.clone(), self.me.0 as isize)) else { return };
        // The arrow keys pass many folders on their way
        std::thread::spawn(move || { let on = || NOW.load(SeqCst) == n; std::thread::sleep(Duration::from_millis(300)); let w = list::weigh(&p, &on); if on() { win::post(HWND(me as _), WEIGHED, Box::into_raw(Box::new((p, w))) as usize, 0); } });
    }

    fn open(&mut self, p: &Path, new_tab: bool) {
        let to = if is_dir(p) { Some(p.to_path_buf()) } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { list::target(p).filter(|t| is_dir(t)) } else { None };
        match to { Some(d) if new_tab => self.open_tab(Place::Dir(d)), Some(d) => self.go(Place::Dir(d)), None if self.pick.is_some() => self.picked(), None => start(p) }
    }
    fn open_chosen(&mut self, new_tab: bool) {
        if self.tab().place == Place::Bin { return; }
        let l = self.chosen();
        if let [p] = &l[..] { let p = p.clone(); return self.open(&p, new_tab); }
        if self.pick.is_some() { return self.picked(); }
        // Refuse to open too many at once
        for p in l.iter().take(15) { if is_dir(p) { self.open_tab(Place::Dir(p.clone())) } else { start(p) } }
    }
    fn job(&mut self, j: Job) {
        let me = self.me.0 as isize;
        self.busy += 1;
        std::thread::spawn(move || {
            unsafe { let _ = OleInitialize(None); }
            // Asked here and not by the window, which goes on hearing from its threads
            let d = consent(&j, HWND(me as _)).map(|how| ops::run_as(&j, HWND(me as _), how)).unwrap_or_default();
            win::post(HWND(me as _), FINISHED, Box::into_raw(Box::new(d)) as usize, 0);
            leave();
            unsafe { OleUninitialize(); }
        });
        self.paint();
    }
    /// To compare a download with what its maker says
    fn checksum(&mut self, p: PathBuf) {
        let me = self.me.0 as isize;
        self.busy += 1;
        std::thread::spawn(move || {
            let s = twice::sum(&p, u64::MAX, &|| true).map(|s| s.iter().map(|b| format!("{b:02x}")).collect::<String>());
            let d = match s { Some(s) => { crate::ui::field::copy(HWND(me as _), &s); Done { say: Some(format!("Copied: {}\u{2026}{}", &s[..8], &s[56..])), ..Default::default() } } None => Done { error: Some("This file cannot be read".into()), ..Default::default() } };
            win::post(HWND(me as _), FINISHED, Box::into_raw(Box::new(d)) as usize, 0);
        });
        self.paint();
    }
    fn say(&mut self, s: impl Into<String>) { (self.toast, self.blocked) = (Some((s.into(), Instant::now())), false); win::timer(self.me, TOAST, 3600); self.paint(); }
    /// With a button. The copying itself cannot wait, so it is done once more after that.
    fn say_blocked(&mut self) { crate::debloat::allow::refused(); (self.toast, self.blocked) = (Some((waiting::BLOCKED.into(), Instant::now())), true); win::timer(self.me, TOAST, 15_000); self.paint(); }
    fn copy(&mut self, cut: bool) {
        let l = self.chosen();
        if l.is_empty() || self.tab().place == Place::Bin { return; }
        if ops::put(self.me, &l, cut) { self.cut = if cut { l.clone() } else { vec![] }; self.say(format!("{} {}", if cut { "Ready to move:" } else { "Copied:" }, many(l.len()))); }
    }
    fn paste(&mut self, into: Option<PathBuf>) {
        let Some(to) = into.or_else(|| if let Place::Dir(p) = &self.tab().place { Some(p.clone()) } else { None }) else { return };
        let Some((l, cut)) = ops::get(self.me) else { return };
        // Once it is moved it cannot be pasted again
        if cut { self.cut.clear(); ops::forget_cut(self.me); }
        self.job(if cut { Job::Move(l, to) } else { Job::Copy(l, to) });
    }
    fn delete(&mut self, forever: bool) { let l = self.chosen(); if !l.is_empty() { let j = Job::Delete(l, forever || self.tab().place == Place::Bin); self.job(j); } }
    fn make(&mut self, name: &str, folder: bool) {
        let Place::Dir(d) = &self.tab().place else { return };
        if crate::DRY && !(d.starts_with(std::env::temp_dir()) && d.to_string_lossy().contains("hyper-")) { return; }
        let p = ops::free(&d.join(name));
        let r = if folder { std::fs::create_dir(&p) } else { std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map(|_| ()) };
        match r { Ok(()) => { self.undo.push(Undo::Made(vec![p.clone()])); self.tab_mut().then = Some((vec![p], true)); self.reload(); } Err(_) if ops::blocked(d) => self.say_blocked(), Err(e) => self.say(plain(&e)) }
    }
    fn rename(&mut self) {
        if self.tab().place == Place::Bin { return; }
        let l = self.chosen_items();
        let [i] = &l[..] else { return };
        // The hidden shortcut extension stays
        let shown = i.shown(true).to_string();
        self.tail = i.name[shown.len()..].to_string();
        self.name.put(&shown);
        // Select the name without its extension
        self.name.mark(0, if i.dir || i.link() { shown.len() } else { shown.rfind('.').filter(|n| *n > 0).unwrap_or(shown.len()) });
        self.naming = Some(i.path.clone());
        self.write_in("name");
        self.paint();
    }
    fn renamed(&mut self) {
        let Some(p) = self.naming.take() else { return };
        let n = self.name.trim().trim_end_matches('.').to_string();
        let n = if n.is_empty() { n } else { n + &std::mem::take(&mut self.tail) };
        self.write_in("");
        if !n.is_empty() && p.file_name().is_some_and(|o| o.to_string_lossy() != n) { self.job(Job::Rename(p, n)); }
        self.paint();
    }
    fn write_in(&mut self, f: &'static str) { self.typing = f; Field::beat(self.me, !f.is_empty()); }
    fn stop_typing(&mut self) { self.naming = None; self.write_in(""); }
    fn line(&mut self) -> &mut Field { match self.typing { "pick" if self.pick.is_some() => self.pick.as_mut().map(|p| &mut p.name).unwrap_or(&mut self.find), "address" => &mut self.address, "name" => &mut self.name, t if t.starts_with("many") => match &mut self.over { Some(over::Over::Many(m)) => &mut m.fields[t.as_bytes()[4] as usize - 48], _ => &mut self.find }, _ => &mut self.find } }
    fn edited(&mut self, d: Did) { if d == Did::Changed && self.typing.starts_with("many") { self.many_typed(); }
        if d == Did::Changed && self.typing == "find" { self.tab_mut().scroll.jump(0.0); self.arrange(); self.pill(); }
        if d != Did::No { self.paint(); } }
    fn write_address(&mut self) {
        let s = match &self.tab().place { Place::Dir(p) | Place::Find(p, _) => p.to_string_lossy().to_string(), Place::Bin => "Recycle Bin".into(), Place::Home => String::new() };
        self.address.put(&s);
        self.address.all();
        self.write_in("address");
        self.paint();
    }
    /// Home and the bin aren't real folders, use the profile folder
    fn here(&self) -> PathBuf { match &self.tab().place { Place::Dir(p) | Place::Find(p, _) => p.clone(), _ => list::known(&windows::Win32::UI::Shell::FOLDERID_Profile).unwrap_or_default() } }
    fn entered(&mut self) {
        match self.typing {
            "address" => {
                let at = self.here();
                let p = place_of(&self.address, &at);
                if let Place::Dir(d) = &p && !is_dir(d) {
                    let Some((exe, args)) = program(&self.address) else { return self.say("There is no such folder or program") };
                    self.write_in("");
                    self.paint();
                    // Without a path it would start in its own default folder
                    return if args.is_empty() && exe.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("wt")) { terminal(&at) } else { sys::start_in(&exe.to_string_lossy(), &args, Some(&at)) };
                }
                let file = path_of(&self.address, &at);
                self.write_in("");
                self.go(p);
                if self.tab().place.dir() == file.parent() && is_file(&file) { self.tab_mut().then = Some((vec![file], false)); }
                self.paint();
            }
            "name" => self.renamed(),
            "pick" => self.picked(),
            "find" => {
                let q = self.find.trim().to_string();
                let d = self.here();
                if q.chars().count() > 1 { self.go(Place::Find(d, q)); }
            }
            _ => {}
        }
    }
    fn undo(&mut self) { match self.undo.pop() { Some(u) => self.job(Job::Undo(u)), None => self.say("Nothing to undo") } }
    fn set(&mut self, key: &'static str, v: &str) { config::change(|c| c.set(key, v)); self.arrange(); self.weigh(); self.paint(); }
    fn sort_by(&mut self, by: By) { let down = if self.by == by { !self.down } else { matches!(by, By::Time | By::Size) }; self.show_as((self.view, by, down, self.apart)); }

    fn whole_screen(&mut self) { win::whole(self.me, &mut self.full); }
    fn act(&mut self, h: Hit, new_tab: bool) {
        match h {
            Hit::Pick(n) => self.pick_act(n),
            Hit::Tab(n) => self.show_tab(n), Hit::TabClose(n) => self.close_tab(n), Hit::NewTab => { self.open_tab(Place::Home); self.paint(); }
Hit::AllTabs => menu::show(self.tabs.iter().enumerate().map(|(n, t)| self.entry(if n == self.tab { sign::CHECK } else { "" }, &t.place.title(), move |f| { f.show_tab(n); f.paint(); })).collect(), win::pointer(), false),
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max if self.full.is_some() => self.whole_screen(),
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Back => self.step(true), Hit::Forward => self.step(false), Hit::Again => { self.sidebar(); self.reload(); }
            Hit::Address => self.write_address(),
            Hit::Crumb(p) | Hit::Card(p) => if new_tab { self.open(&p, true); self.paint(); } else { self.open(&p, false) },
            Hit::FindClear => { self.find.clear(); self.write_in(""); if let Place::Find(p, _) = &self.tab().place { let p = p.clone(); self.go(Place::Dir(p)); } else { self.arrange(); } self.paint(); }
            Hit::Side(n) => { let Some(p) = self.side_place(n) else { return }; if new_tab { self.open_tab(p); self.paint(); } else { self.go(p) } }
            Hit::Head(b) => self.sort_by(b),
            Hit::Allow => { self.toast = None; self.paint(); waiting::ask(); }
            Hit::Fold(n) => if let Some(t) = self.lay.heads.get(n).map(|h| h.0.clone()) { self.fold(&t); },
            Hit::Sort => self.menu_sort(), Hit::More => self.menu_place(),
            Hit::View => self.menu_view(),
            Hit::See(v) => self.show_as((v, self.by, self.down, self.apart)),
            Hit::Details if cfg().on("files_details") && self.pane() == 0.0 => self.say("The window is too narrow for the details beside the list"),
            Hit::Details => { let v = if cfg().on("files_details") { "off" } else { "on" }; self.set("files_details", v); }
            Hit::Act(a) => match a {
                Act::Open => self.open_chosen(false), Act::Copy => self.copy(false), Act::Cut => self.copy(true), Act::Rename => self.rename(), Act::Delete => self.delete(false), Act::Menu => self.menu_items(),
                Act::Restore => { let l = self.chosen(); self.job(Job::Restore(l)); } Act::Empty => self.job(Job::Empty),
            },
            Hit::Over(n) => self.over_act(n),
            Hit::Beside(n) => if let Some(b) = self.beside { self.show_tab(b); if let Some(n) = n { self.choose(n, false, false); } self.paint(); },
            Hit::Item(_) | Hit::Bar | Hit::Find | Hit::Name | Hit::Edge(_) => {}
        }
    }
    fn side_place(&self, n: usize) -> Option<Place> {
        if n == 0 { return Some(Place::Home); }
        let k = self.side.len();
        if n < k { Some(Place::Dir(self.side[n].0.clone())) } else if n < k + self.drives.len() { Some(Place::Dir(self.drives[n - k].path.clone())) } else { Some(Place::Bin) }
    }

    /// Menu entry that runs on the view after the menu has closed
    fn entry(&self, s: &'static str, text: &str, f: impl FnOnce(&mut Files) + 'static) -> Entry { let h = self.me.0 as isize; item(s, text, move || { with(HWND(h as _), f); }) }
    /// New files get their extension while being named
    fn entries_new(&self) -> [Entry; 2] { [self.entry("\u{E8F4}", "New folder", |f| f.make("New folder", true)), self.entry("\u{E8A5}", "New file", |f| f.make("New file.txt", false))] }
    fn menu_view(&self) {
        let mut l: Vec<Entry> = list::VIEWS.iter().rev().map(|(v, _, n)| { let v = *v; self.entry(if self.view == v { sign::CHECK } else { "" }, n, move |f| f.show_as((v, f.by, f.down, f.apart))) }).collect();
        l.push(line());
        l.extend(self.switches());
        l.push(line());
        let v = self.view;
        l.push(self.entry("\u{E8B3}", "Use this view for all folders", move |f| { config::change(|c| { c.set("files_view", v.word()); c.folders.clear(); }); f.arrive(); f.arrange(); f.paint(); }));
        menu::show(l, win::pointer(), false);
    }
    fn switches(&self) -> Vec<Entry> { [("files_details", "Details pane"), ("files_ext", "File extensions"), ("files_hidden", "Hidden files")].into_iter().map(|(key, n)| { let on = cfg().on(key); self.entry(if on { sign::CHECK } else { "" }, n, move |f| f.set(key, if on { "off" } else { "on" })) }).collect() }
    fn menu_sort(&self) {
        let mut l: Vec<Entry> = [(By::Name, "Name"), (By::Time, "Date modified"), (By::Kind, "Type"), (By::Size, "Size")].into_iter().map(|(b, n)| self.entry(if self.by == b { sign::CHECK } else { "" }, n, move |f| { if f.by != b { f.sort_by(b); } })).collect();
        l.push(line());
        for (d, n) in [(false, "Ascending"), (true, "Descending")] { l.push(self.entry(if self.down == d { sign::CHECK } else { "" }, n, move |f| f.show_as((f.view, f.by, d, f.apart)))); }
        l.push(line());
        let on = self.apart;
        l.push(self.entry(if on { sign::CHECK } else { "" }, "Show in groups", move |f| f.show_as((f.view, f.by, f.down, !on))));
        menu::show(l, win::pointer(), false);
    }
    fn menu_place(&self) {
        let place = self.tab().place.clone();
        if place == Place::Bin { return menu::show(vec![self.entry(sign::BIN, "Empty the Recycle Bin", |f| f.job(Job::Empty))], win::pointer(), false); }
        let mut l = vec![];
        if let Place::Dir(d) = &place {
            l.extend(self.entries_new());
            if ops::has() { l.push(self.entry("\u{E77F}", "Paste", |f| f.paste(None))); }
            if !self.undo.is_empty() { l.push(self.entry("\u{E7A7}", "Undo", |f| f.undo())); }
            l.push(line());
            let p = d.clone();
            l.push(item("\u{E756}", "Terminal here", move || terminal(&p)));
            l.push(self.pin_entry(d));
            let p = d.clone();
            l.push(self.entry("\u{E9F9}", "Disk usage of this folder", move |f| f.space_begin(p)));
            let p = d.clone();
            l.push(self.entry("\u{E8C8}", "Find duplicates", move |f| f.twice_begin(p)));
            l.push(self.entry(if self.beside.is_some() { sign::CHECK } else { "\u{E89F}" }, "Two folders side by side", |f| f.side_by_side()));
            let p = d.clone();
            l.push(item(sign::OPEN, "Open in File Explorer", move || sys::start(&windows_own("explorer.exe"), &format!("\"{}\"", p.display()))));
            l.push(line());
        }
        l.extend(self.switches());
        if let Place::Dir(d) = &place { let p = d.clone(); l.extend([line(), self.entry("\u{E946}", "Properties", move |f| ops::properties(f.me, &[p])), self.entry("\u{E712}", "More options", |f| { f.none(); win::post(f.me, NATIVE, 0, 0); })]); }
        menu::show(l, win::pointer(), false);
    }
    fn pin_entry(&self, d: &Path) -> Entry {
        let (s, on) = (d.to_string_lossy().to_string(), cfg().places.iter().any(|p| Path::new(p) == d));
        self.entry(if on { sign::UNPIN } else { sign::PIN }, if on { "Unpin from sidebar" } else { "Pin to sidebar" }, move |f| { config::change(|c| { c.places.retain(|p| *p != s); if !on { c.places.push(s); } }); f.sidebar(); f.paint(); })
    }
    fn menu_items(&self) {
        let l = self.chosen_items();
        let Some(first) = l.first().cloned() else { return };
        if self.tab().place == Place::Bin { return menu::show(vec![self.entry("\u{E7A7}", "Restore", |f| f.act(Hit::Act(Act::Restore), false)), self.entry(sign::BIN, "Delete permanently", |f| f.delete(true))], win::pointer(), false); }
        let one = l.len() == 1;
        let mut m = vec![self.entry(sign::OPEN, "Open", |f| f.open_chosen(false))];
        if one && first.dir { m.push(self.entry(sign::APPS, "Open in a new tab", |f| { f.open_chosen(true); f.paint(); })); }
        if one && !first.dir { let (p, me) = (first.path.clone(), self.me.0 as isize); m.push(item("\u{E7AC}", "Open with", move || { std::thread::spawn(move || { unsafe { let _ = OleInitialize(None); } ops::open_with(HWND(me as _), &p); }); })); }
        if one && !first.dir && crate::notepad::known(&first.path) { let p = first.path.clone(); m.push(item("\u{E70F}", "Edit in Notepad", move || crate::notepad::start(&p))); }
        if matches!(self.tab().place, Place::Find(..)) || self.tab().place == Place::Home { let p = first.path.clone(); m.push(self.entry(sign::FOLDER, "Open file location", move |f| if let Some(d) = p.parent() { f.go(Place::Dir(d.into())); f.tab_mut().then = Some((vec![p], false)); })); }
        m.extend([line(), self.entry("\u{E8C6}", "Cut", |f| f.copy(true)), self.entry("\u{E8C8}", "Copy", |f| f.copy(false))]);
        if one && first.dir && ops::has() { let p = first.path.clone(); m.push(self.entry("\u{E77F}", "Paste into folder", move |f| f.paste(Some(p)))); }
        if one && !crate::alive::films(&first.path).is_empty() && !first.dir { let p = first.path.to_string_lossy().to_string(); if cfg().get("wall_film") == p { m.push(self.entry("\u{E714}", "Stop using it as wallpaper", |f| f.set("wall_film", ""))); } else if p.chars().count() <= 260 { m.push(self.entry("\u{E714}", "Use as animated wallpaper", move |f| { f.set("wall_film", &p); f.set("wall_live", "on"); })); } }
        if one && (first.dir || crate::viewer::kind(&first.path) == Some(crate::viewer::Kind::Picture)) { let p = first.path.to_string_lossy().to_string(); if cfg().get("w_photo") == p { m.push(self.entry("\u{E91B}", "Take it off the wallpaper", |f| f.set("w_photo", ""))); } else if p.chars().count() <= 260 { m.push(self.entry("\u{E91B}", if first.dir { "Show its photos on the wallpaper" } else { "Show it on the wallpaper" }, move |f| f.set("w_photo", &p))); } }
        if one && !first.dir { let p = first.path.clone(); m.push(self.entry("\u{E928}", "Copy checksum (SHA-256)", move |f| f.checksum(p))); }
        m.push(self.entry("\u{E71B}", "Copy path", |f| { let t = f.chosen().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join("\r\n"); crate::ui::field::copy(f.me, &t); f.say("Path copied"); }));
        m.push(line());
        if one { m.push(self.entry("\u{E8AC}", "Rename", |f| f.rename())); } else if matches!(self.tab().place, Place::Dir(_)) { m.push(self.entry("\u{E8AC}", "Rename all of them", |f| f.many_begin())); }
        if self.beside_dir().is_some() { m.push(self.entry("\u{E8C8}", "Copy to the other side", |f| f.across(false))); m.push(self.entry("\u{E8C6}", "Move to the other side", |f| f.across(true))); }
        m.push(self.entry(sign::BIN, "Delete", |f| f.delete(false)));
        m.push(line());
        // The menu also covers the case where a long list leaves no empty space
        if matches!(self.tab().place, Place::Dir(_)) { m.extend(self.entries_new()); m.push(line()); }
        if one && first.dir && cfg().on("dock") { let id = format!("dir:{}", first.path.display()); let on = cfg().pins.iter().flatten().any(|p| *p == id); m.push(self.entry("\u{E90E}", if on { "Take it out of the dock" } else { "Put it in the dock" }, move |_| { config::change(|c| { let p = c.pins.get_or_insert_default(); p.retain(|x| *x != id); if !on { p.push(id); } }); win::post(win::hub(), crate::shell::RELOAD, 0, 0); })); }
        if one && first.dir { let p = first.path.clone(); m.push(self.entry("\u{E9F9}", "Disk usage", move |f| f.space_begin(p))); if cfg().on("files_colors") { let p = first.path.clone(); m.push(self.entry("\u{E790}", "Colour", move |f| f.menu_colors(p))); } }
        if one && first.dir { m.push(self.pin_entry(&first.path)); let p = first.path.clone(); m.push(item("\u{E756}", "Terminal here", move || terminal(&p))); }
        if one && matches!(first.ext().as_str(), "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "cab" | "iso") { let p = first.path.clone(); m.push(self.entry("\u{F012}", "Extract", move |f| f.job(Job::Unzip(p)))); }
        let paths = self.chosen();
        let zip = first.path.parent().map(|d| ops::free(&d.join(format!("{}.zip", if one { first.path.file_stem() } else { d.file_name() }.map_or("Archive".into(), |n| n.to_string_lossy().to_string())))));
        if let Some(z) = zip { m.push(self.entry("\u{F012}", "Compress to ZIP", move |f| f.job(Job::Zip(paths, z)))); }
        let paths = self.chosen();
        m.push(self.entry("\u{E946}", "Properties", move |f| ops::properties(f.me, &paths)));
        m.push(self.entry("\u{E712}", "More options", |f| win::post(f.me, NATIVE, 0, 0)));
        menu::show(m, win::pointer(), false);
    }

    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1.clone()) }
    fn fall(&self, at: (f32, f32)) -> Option<PathBuf> {
        let here = if let Place::Dir(p) = &self.tab().place { Some(p.clone()) } else { None };
        if self.over.is_some() { return None; }
        match self.hit(at) {
            Some(Hit::Beside(n)) => n.and_then(|n| self.tabs[self.beside?].items.get(n).filter(|i| i.dir).map(|i| i.path.clone())).or_else(|| self.beside_dir()),
            Some(Hit::Item(n)) => self.tab().items.get(n).filter(|i| i.dir).map(|i| i.path.clone()).or(here),
            Some(Hit::Side(n)) => self.side_place(n).and_then(|p| if let Place::Dir(d) = p { Some(d) } else { None }),
            Some(Hit::Crumb(p) | Hit::Card(p)) => Some(p),
            Some(Hit::Tab(n)) => if let Place::Dir(p) = &self.tabs[n].place { Some(p.clone()) } else { None },
            _ => here.filter(|_| self.body.has(at)),
        }
    }
    /// `true`: the list has further to scroll. Asked for here and not from the time that is left, because one slow picture can take longer than a step.
    fn pull_frame(&mut self, at: (f32, f32)) -> bool {
        let Some((from, _)) = self.frame else { return false };
        self.fit();
        self.frame = Some((from, at));
        // Scrolls on past the edge, faster further away. `frame` calls this again while it moves, also when the mouse rests.
        let (p, low, end) = if self.lay.side { (at.0, self.body.x, self.body.right()) } else { (at.1, self.body.y, self.body.bottom()) };
        let past = (p - end).max(0.0) + (p - low).min(0.0);
        let (s, (all, room)) = (&self.tab().scroll, self.span());
        let to = (s.now() + past.signum() * 12.0 + past * 0.4).clamp(0.0, (all - room).max(0.0));
        let on = past != 0.0 && to != s.to;
        if on { self.scroll_to(to, 120.0); }
        let (ox, oy) = self.off();
        let r = between(from, (at.0 + ox, at.1 + oy));
        // Only what is drawn counts, not the strip beside the columns
        let wide = if self.view == See::Details { self.table().2 } else { f32::MAX };
        let mut c = self.before.clone();
        for (i, p) in self.tab().items.iter().zip(&self.lay.spots) {
            let p = if self.grid() { p.inset(8.0) } else { *p };
            if p.h <= 0.0 || p.x >= r.right() || p.x + p.w.min(wide) <= r.x || p.y >= r.bottom() || p.bottom() <= r.y { continue; }
            if !(self.flip && c.remove(&i.path)) { c.insert(i.path.clone()); }
        }
        self.tab_mut().chosen = c;
        self.paint();
        on
    }
    fn frame_end(&mut self) { self.frame = None; self.press = None; self.weigh(); self.pill(); self.paint(); }
    fn button_down(&mut self, at: (f32, f32), double: bool) {
        self.focus = None;
        let hit = self.hit(at);
        if let Some(Hit::Edge(n)) = hit { if double { config::change(|c| c.columns = None); return self.paint(); } self.edge = Some((n, at.0, self.columns()[n])); unsafe { SetCapture(self.me); } return; }
        let field = match &hit { Some(Hit::Over(n)) if matches!(self.over, Some(over::Over::Many(_))) && (20..23).contains(n) => many::FIELDS[*n - 20], Some(Hit::Pick(0)) => "pick", Some(Hit::Find) => "find", Some(Hit::Name) => "name", Some(Hit::Address) if self.typing == "address" => "address", _ => "" };
        if !field.is_empty() { if self.typing != field { if self.typing == "name" { self.renamed(); } self.write_in(field); } self.line().down(at.0, double); unsafe { SetCapture(self.me); } return self.paint(); }
        if self.typing == "name" { self.renamed(); } else if !self.typing.is_empty() && hit != Some(Hit::FindClear) { self.write_in(""); }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        (self.before, self.flip) = (if ctrl || shift { self.tab().chosen.clone() } else { HashSet::new() }, ctrl);
        match hit {
            Some(Hit::Item(n)) => {
                if double { return self.open_chosen(false); }
                let inside = self.tab().items.get(n).is_some_and(|i| self.tab().chosen.contains(&i.path));
                // Click on one of several selected: keep the selection until the button is released, it may be a drag
                if !inside || ctrl || shift { self.choose(n, ctrl, shift); }
                self.press = Some((at, Some(n), !inside && !self.grips(n, at)));
                unsafe { SetCapture(self.me); }
            }
            Some(Hit::Bar) => { self.bar = Some(if self.lay.side { at.0 } else { at.1 }); unsafe { SetCapture(self.me); } }
            None if self.body.has(at) && self.tab().place != Place::Home && self.over.is_none() => {
                if !ctrl && !shift { self.none(); }
                self.press = Some((at, None, true));
                unsafe { SetCapture(self.me); }
            }
            // A click folds the group, pulling selects
            Some(Hit::Fold(_)) => { self.press = Some((at, None, true)); unsafe { SetCapture(self.me); } }
            _ => self.press = Some((at, None, false)),
        }
    }
    fn moved(&mut self, at: (f32, f32)) {
        if self.line().dragging() { self.line().drag(at.0); return self.paint(); }
        if let Some((n, from, was)) = self.edge { let mut l = self.columns(); l[n] = (was + from - at.0).clamp(50.0, 320.0); config::wear({ let mut c = (*cfg()).clone(); c.columns = Some(l.map(|v| v as u32)); c }); return self.paint(); }
        if let Some(was) = self.bar { let (all, room) = self.span(); let p = if self.lay.side { at.0 } else { at.1 }; let s = (self.tab().scroll.to + (p - was) * all / room).clamp(0.0, (all - room).max(0.0)); self.bar = Some(p); self.tab_mut().scroll.jump(s); return self.paint(); }
        if let Some((from, what, selects)) = self.press && win::pressed() {
            let far = (at.0 - from.0).hypot(at.1 - from.1) > 5.0;
            if self.frame.is_some() { self.pull_frame(at); return; }
            if far && selects { let (ox, oy) = self.off(); self.frame = Some(((from.0 + ox, from.1 + oy), at)); self.pull_frame(at); return; }
            if far && what.is_some() && self.tab().place != Place::Bin { self.press = None; unsafe { let _ = ReleaseCapture(); } return win::post(self.me, DRAG, 0, 0); }
        }
        let h = self.hit(at);
        if h != self.hover { self.hover = h; self.paint(); }
        win::tell_when_left(self.me);
    }
    fn button_up(&mut self, at: (f32, f32)) {
        unsafe { let _ = ReleaseCapture(); }
        if self.line().dragging() { return self.line().up(); }
        if self.edge.take().is_some() { let l = cfg().columns; config::change(|c| c.columns = l); return self.paint(); }
        if self.bar.take().is_some() || self.frame.is_some() { return self.frame_end(); }
        let Some((from, what, _)) = self.press.take() else { return };
        let hit = self.hit(at);
        if hit != self.hit(from) { return; }
        match hit {
            Some(Hit::Item(n)) if what == Some(n) => { if !win::held(VK_CONTROL) && !win::held(VK_SHIFT) { self.choose(n, false, false); } self.paint(); }
            Some(h) => self.act(h, win::held(VK_CONTROL)),
            None => {}
        }
    }

    fn beside_dir(&self) -> Option<PathBuf> { match &self.tabs.get(self.beside?)?.place { Place::Dir(p) => Some(p.clone()), _ => None } }
    fn load_beside(&mut self) { if let Some(b) = self.beside { let was = std::mem::replace(&mut self.tab, b); self.load(); self.tab = was; } }
    fn side_by_side(&mut self) {
        if self.beside.take().is_none() {
            let n = if self.tabs.len() > 1 { if self.tab + 1 < self.tabs.len() { self.tab + 1 } else { self.tab - 1 } } else { let (p, was) = (self.tab().place.clone(), self.tab); self.open_tab(p); self.show_tab(was); was + 1 };
            (self.beside, self.right) = (Some(n), n < self.tab);
            self.load_beside();
        }
        self.arrange();
        self.paint();
    }
    fn across(&mut self, moves: bool) {
        let (l, Some(to)) = (self.chosen(), self.beside_dir()) else { return };
        if l.is_empty() || self.tab().place == Place::Bin { return self.say("Choose something first"); }
        if self.tab().place.dir() == Some(&to) { return self.say("Both sides show the same folder"); }
        self.job(if moves { Job::Move(l, to) } else { Job::Copy(l, to) });
    }
    fn beside_scroll(&mut self, by: f32) { let Some(r) = self.beside_room() else { return }; if let Some(t) = self.beside.and_then(|b| self.tabs.get_mut(b)) { let most = (t.items.len() as f32 * paint::row() - r.h + 40.0).max(0.0); let to = (t.scroll.to - by * 3.0 * paint::row()).clamp(0.0, most); t.scroll.jump(to); } self.paint(); }
    fn pointer(&self) -> (f32, f32) { let mut p = win::pointer(); unsafe { let _ = ScreenToClient(self.me, &mut p); } (p.x as f32 / self.scale, p.y as f32 / self.scale) }
    fn columns(&self) -> [f32; 3] { cfg().columns.map_or([80.0, 146.0, 132.0], |l| l.map(|v| v as f32)) }
    fn menu_colors(&mut self, p: PathBuf) {
        let now = tint::of(&p);
        let mut l: Vec<Entry> = tint::COLORS.iter().enumerate().map(|(n, c)| { let p = p.clone(); let px = (16.0 * self.scale).round() as u32; let i = tint::picture(n, px); Entry { image: Some(Rc::new(Image::new(i.w, i.h, i.data))), ..self.entry("", c.0, move |f| f.tint(&p, Some(n))) } }).collect();
        if now.is_some() { l.push(line()); l.push(self.entry("\u{E7A7}", "As usual", move |f| f.tint(&p, None))); }
        menu::show(l, win::pointer(), false);
    }
    fn tint(&mut self, p: &Path, n: Option<usize>) { match tint::set(p, n) { Ok(()) => self.reload(), Err(e) => self.say(e) } }

    /// Tab goes from the list through everything around it that can be pressed, and back to the list: tabs, tools, places, then what lies over or in the middle
    fn tab_on(&mut self, back: bool) {
        // Fields that were being typed in are left
        let from = match self.typing { "" => self.focus.take(), "find" => Some(Hit::Find), "address" => Some(Hit::Address), _ => None };
        self.stop_typing();
        let mut l: Vec<(Rect, Hit)> = self.hots.iter().filter(|h| !matches!(h.1, Hit::Item(_) | Hit::Beside(_) | Hit::Bar | Hit::Edge(_) | Hit::Name | Hit::Pick(0) | Hit::TabClose(_) | Hit::Min | Hit::Max | Hit::Close)).cloned().collect();
        let part = |r: &Rect| if r.y < paint::TOP { 0 } else if r.y < self.whole().y { 1 } else if r.x < self.whole().x { 2 } else { 3 };
        l.sort_by(|a, b| (part(&a.0), (a.0.y / 8.0) as i32).cmp(&(part(&b.0), (b.0.y / 8.0) as i32)).then(a.0.x.total_cmp(&b.0.x)));
        let n = match from.and_then(|f| l.iter().position(|h| h.1 == f)) { None => if back { l.len().checked_sub(1) } else { Some(0) }, Some(n) => if back { n.checked_sub(1) } else { Some(n + 1) } };
        self.focus = n.and_then(|n| l.get(n)).map(|h| h.1.clone());
        self.paint();
    }
    fn key(&mut self, k: VIRTUAL_KEY, alt: bool) -> bool {
        let (ctrl, shift) = (win::held(VK_CONTROL) && !alt, win::held(VK_SHIFT));
        if !alt && !ctrl && self.peeks.is_none() {
            let elsewhere = !self.typing.is_empty() && !matches!(self.typing, "find" | "address" | "pick");
            if k == VK_TAB && !elsewhere && self.beside.is_none() { self.tab_on(shift); return true; }
            if let Some(h) = self.focus.clone().filter(|_| self.typing.is_empty()) { match k {
                VK_RETURN | VK_SPACE => { match h { Hit::Find => { self.focus = None; self.write_in("find"); self.paint(); } h => { if matches!(h, Hit::Address) { self.focus = None; } self.act(h, false); self.paint(); } } return true; }
                VK_ESCAPE => { self.focus = None; self.paint(); return true; }
                VK_SHIFT => {}
                _ => self.focus = None,
            } }
        }
        if self.over.is_some() && !alt && !ctrl && self.over_key(k) { return true; }
        if !self.typing.is_empty() && !alt {
            match k {
                VK_ESCAPE if self.typing == "pick" => { self.answer(None); return true; }
                VK_ESCAPE => { if self.typing == "find" { self.find.clear(); self.arrange(); } self.stop_typing(); self.paint(); return true; }
                VK_RETURN => { self.entered(); return true; }
                VK_DOWN if self.typing == "find" => { self.write_in(""); if !self.tab().items.is_empty() { self.choose(0, false, false); } self.paint(); return true; }
                VK_T | VK_W | VK_L | VK_F if ctrl => {}
                _ => { let me = self.me; let d = self.line().key(k, me); self.edited(d); return d != Did::No; }
            }
        }
        if self.peeks.is_some() && !alt && !ctrl {
            match k {
                VK_ESCAPE | VK_SPACE => { self.peek(false); return true; }
                VK_RETURN => { self.peeks = None; self.open_chosen(false); self.paint(); return true; }
                VK_DOWN | VK_UP | VK_LEFT | VK_RIGHT => { let n = self.tab().items.len(); if n > 0 { let at = self.tab().at as isize + if matches!(k, VK_DOWN | VK_RIGHT) { 1 } else { -1 }; self.choose(at.clamp(0, n as isize - 1) as usize, false, false); self.see(); self.peek(true); } return true; }
                _ => {}
            }
        }
        if k == VK_SPACE && !ctrl && !alt && !self.tab().chosen.is_empty() && self.quick.1.elapsed().as_millis() > 900 && cfg().on("files_peek") { self.peek(true); return true; }
        self.fit();
        let n = self.tab().items.len();
        let page = self.page();
        let go = |s: &mut Files, by: isize| { if n == 0 { return; } let at = s.tab().at as isize; let to = if s.tab().chosen.is_empty() && by.abs() == 1 { at } else { at + by }.clamp(0, n as isize - 1) as usize; s.choose(to, false, shift); s.see(); s.paint(); };
        match k {
            VK_LEFT if alt => self.step(true), VK_RIGHT if alt => self.step(false), VK_UP if alt => self.up(), VK_D if alt => self.write_address(),
            VK_RETURN if alt => { let l = self.chosen(); if !l.is_empty() { ops::properties(self.me, &l); } }
            _ if alt => return false,
            VK_T if ctrl => { self.open_tab(Place::Home); self.paint(); }
            VK_W if ctrl => self.close_tab(self.tab),
            VK_TAB if ctrl => { let m = self.tabs.len(); self.show_tab((self.tab + if shift { m - 1 } else { 1 }) % m); }
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 if ctrl && shift && self.tab().place != Place::Home => { let v = [See::Huge, See::Large, See::Medium, See::Small, See::List, See::Details, See::Tiles][(k.0 - VK_1.0) as usize]; self.show_as((v, self.by, self.down, self.apart)); }
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 | VK_8 | VK_9 if ctrl => self.show_tab((k.0 - VK_1.0) as usize),
            VK_L if ctrl => self.write_address(), VK_F4 => self.write_address(),
            VK_F if ctrl => { self.write_in("find"); self.find.all(); self.paint(); } VK_F3 => { self.write_in("find"); self.paint(); }
            VK_N if ctrl && shift => self.make("New folder", true),
            VK_A if ctrl => self.all(), VK_C if ctrl => self.copy(false), VK_X if ctrl => self.copy(true), VK_V if ctrl => self.paste(None), VK_Z if ctrl => self.undo(),
            VK_H if ctrl => { let v = if cfg().on("files_hidden") { "off" } else { "on" }; self.set("files_hidden", v); }
            VK_R if ctrl => self.reload(), VK_F5 if self.beside_dir().is_some() => self.across(false), VK_F6 if self.beside_dir().is_some() => self.across(true), VK_F8 => self.side_by_side(),
            VK_TAB if !ctrl && self.beside.is_some() => if let Some(b) = self.beside { self.show_tab(b); },
            VK_F5 => { self.sidebar(); self.reload(); }
            VK_F11 => self.whole_screen(),
            VK_F2 if self.tab().chosen.len() > 1 && matches!(self.tab().place, Place::Dir(_)) => self.many_begin(),
            VK_F2 => self.rename(), VK_DELETE => self.delete(shift),
            VK_RETURN => self.open_chosen(ctrl), VK_BACK => self.step(true),
            VK_ESCAPE if self.full.is_some() && self.tab().chosen.is_empty() => self.whole_screen(),
            VK_ESCAPE if self.pick.is_some() => self.answer(None),
            VK_ESCAPE => { self.cut.clear(); self.none(); self.paint(); }
            VK_DOWN | VK_UP | VK_LEFT | VK_RIGHT => { let (x, y) = match k { VK_DOWN => (0, 1), VK_UP => (0, -1), VK_LEFT => (-1, 0), _ => (1, 0) }; let by = self.beside(x, y) - self.tab().at as isize; if by != 0 || self.tab().chosen.is_empty() { go(self, if by == 0 { 1 } else { by }) } }
            VK_HOME => go(self, -(n as isize) - 1), VK_END => go(self, n as isize + 1), VK_NEXT => go(self, page), VK_PRIOR => go(self, -page),
            VK_APPS => if self.tab().chosen.is_empty() { self.menu_place() } else { self.menu_items() },
            VK_F10 if shift => if self.tab().chosen.is_empty() { self.menu_place() } else { self.menu_items() },
            _ => return false,
        }
        true
    }
    /// Type to select
    fn jump(&mut self, c: char) {
        if self.quick.1.elapsed().as_millis() > 900 { self.quick.0.clear(); }
        self.quick.1 = Instant::now();
        self.quick.0.extend(c.to_lowercase());
        let q = self.quick.0.clone();
        let t = self.tab();
        // Same letter again: next match
        let again = q.chars().all(|x| q.starts_with(x));
        let from = if again { t.at + 1 } else { t.at };
        let q = if again { q.chars().take(1).collect() } else { q };
        let n = t.items.len();
        if let Some(k) = (0..n).map(|k| (from + k) % n).find(|k| t.items[*k].name.to_lowercase().starts_with(&q)) { self.choose(k, false, false); self.see(); self.paint(); }
    }
    fn copied(&mut self, l: LPARAM) -> Option<LRESULT> {
        let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
        if c.dwData == OPEN {
            if std::mem::take(&mut self.closing) { unsafe { let _ = ShowWindow(self.me, SW_SHOW); } }
            let s = if c.lpData.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) }) };
            if !s.is_empty() || self.tab().place != Place::Home { self.visit(&s); self.paint(); }
            return Some(LRESULT(1));
        }
        if c.dwData != search::ANSWER { return None; }
        // Everything's reply carries no query id, so match it to the current one. A folder never takes it for what is in it.
        let Place::Find(at, _) = &self.tab().place else { return Some(LRESULT(1)) };
        let (at, hits, turn, me) = (at.clone(), search::answer(c), self.tab().turn, self.me.0 as isize);
        std::thread::spawn(move || { let l: Vec<Item> = hits.iter().map(|h| Path::new(&h.1)).filter(|p| p.starts_with(&at)).filter_map(list::one).collect(); win::post(HWND(me as _), READ, Box::into_raw(Box::new((turn, Ok(l)) as Answer)) as usize, 0); });
        Some(LRESULT(1))
    }
}


/// Opens files with our viewer or Notepad, the rest with their default app
fn start(p: &Path) { if cfg().on("files_viewer") && crate::viewer::kind(p).is_some() { sys::ourselves(&format!("--view \"{}\"", p.display())) } else if cfg().on("notepad") && crate::notepad::mine(p) { crate::notepad::start(p) } else { sys::start(&p.to_string_lossy(), "") } }
/// What has to be known before something begins. `None`: better not.
fn consent(j: &Job, me: HWND) -> Option<ops::Clash> {
    use ops::Clash;
    let named = |p: &Path| { let n = p.file_name().unwrap_or_default().to_string_lossy().to_string(); if n.starts_with("$R") { "this item".into() } else { format!("\u{201C}{n}\u{201D}") } };
    match j {
        Job::Delete(l, true) => ask::sure(me, &format!("Delete {} permanently?", if let [p] = &l[..] { named(p) } else { many(l.len()) }), "This cannot be undone.", "Delete permanently").then_some(Clash::Ask),
        Job::Empty => ask::sure(me, "Empty the Recycle Bin?", "Everything in it is deleted for good, on all drives.", "Empty").then_some(Clash::Ask),
        Job::Copy(..) | Job::Move(..) => {
            let c = ops::clashes(j);
            let about = |p: &Path| list::one(p).map(|i| format!("{}, {}", list::time_text(i.time), list::size_text(i.size))).unwrap_or_default();
            let (title, text) = match &c[..] {
                [] => return Some(Clash::Ask),
                [(_, a, b)] => (format!("{} is there already", named(b)), format!("There now: {}\nThe other one: {}", about(b), about(a))),
                l => (format!("{} are there already", many(l.len())), l.iter().take(3).map(|c| named(&c.2)).collect::<Vec<_>>().join(", ") + if l.len() > 3 { " and more" } else { "" }),
            };
            let n = ask::choose(me, &title, &text, &[("Keep both", "The ones that come in get a number behind their name."), ("Replace", "The ones that are there now go to the Recycle Bin."), ("Skip", "They stay as they are. Everything else goes on.")])?;
            Some([Clash::Both, Clash::Replace, Clash::Skip][n.min(2)])
        }
        _ => Some(Clash::Ask),
    }
}
/// Files of a folder in the order it is displayed, for the viewer
pub fn in_order(d: &Path) -> Vec<PathBuf> {
    let p = Place::Dir(d.into());
    let (_, by, down, apart) = known_as(&p).and_then(|k| cfg().folders.get(&k).and_then(|s| list::heard(s))).unwrap_or_else(|| list::usually(&p, See::Details));
    let mut l: Vec<Rc<Item>> = list::read(d).unwrap_or_default().into_iter().filter(|i| !i.dir && (!i.hidden || cfg().on("files_hidden"))).map(Rc::new).collect();
    list::sort(&mut l, by, down);
    if apart { list::group(&mut l, by, down); }
    l.iter().map(|i| i.path.clone()).collect()
}
/// Key for per-folder view settings
fn known_as(p: &Place) -> Option<String> { match p { Place::Home => None, Place::Bin => Some("bin".into()), Place::Find(..) => Some("search".into()), Place::Dir(d) => Some(d.to_string_lossy().trim_end_matches('\\').to_lowercase()) } }
fn between(a: (f32, f32), b: (f32, f32)) -> Rect { rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
fn many(n: usize) -> String { if n == 1 { "1 item".into() } else { format!("{n} items") } }
/// hTerm, or Windows Terminal, or conhost if that is missing. They start in the folder and never get its name as text: Windows Terminal takes what follows a semicolon for a command, and cmd puts variables in.
fn terminal(d: &Path) {
    if cfg().on("term") { return crate::term::here(d); }
    let wt = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Microsoft\WindowsApps\wt.exe"));
    match wt.filter(|w| std::fs::symlink_metadata(w).is_ok()) { Some(w) => sys::start_in(&w.to_string_lossy(), "-d .", Some(d)), None => sys::start_in(&windows_own(r"System32\cmd.exe"), "", Some(d)) }
}
/// A program of Windows with its whole path. By its name alone one in the current folder could start.
fn windows_own(name: &str) -> String { let mut b = [0u16; 260]; let n = unsafe { windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(Some(&mut b)) } as usize; format!(r"{}\{name}", String::from_utf16_lossy(&b[..n.min(260)])) }
/// What went wrong, without the number Rust puts behind it
fn plain(e: &std::io::Error) -> String { if e.kind() == std::io::ErrorKind::PermissionDenied { return "Windows does not let you write into this folder".into(); } let s = e.to_string(); s.split(" (os error").next().unwrap_or(&s).trim_end_matches('.').to_string() }
/// Those of this PC first: a server that does not answer takes its time
fn drives_to(me: isize) { for far in [false, true] { let l = list::drives_with(far); let last = far || !l.1; win::post(HWND(me as _), SIDE, Box::into_raw(Box::new(l.0)) as usize, last as isize); if last { return; } } }
/// More than anybody looks through
const HITS: usize = 1000;
/// Fallback search when Everything isn't installed. `so_far` gets what there is now and then.
fn find(d: &Path, q: &str, stops: &dyn Fn() -> bool, so_far: &dyn Fn(&[Item])) -> Vec<Item> {
    let words: Vec<String> = q.to_lowercase().split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    let (mut l, mut todo) = (vec![], std::collections::VecDeque::from([d.to_path_buf()]));
    let (mut since, mut told, mut wait) = (Instant::now(), 0, 300);
    while let Some(d) = todo.pop_front() {
        if stops() || l.len() >= HITS { break; }
        if l.len() > told && since.elapsed().as_millis() > wait { so_far(&l); (since, told, wait) = (Instant::now(), l.len(), wait * 2); }
        for mut i in list::read(&d).unwrap_or_default() {
            let n = i.name.to_lowercase();
            if i.dir && !i.path.is_symlink() { todo.push_back(i.path.clone()); }
            if words.iter().all(|w| n.contains(w)) { i.from = d.to_string_lossy().to_string(); l.push(i); }
        }
    }
    l.truncate(HITS);
    l
}
/// Tells about changes in a folder, at most once in `pace`
fn watch(d: PathBuf, me: isize, turn: u64, end: Arc<Bell>, pace: Duration) {
    std::thread::spawn(move || {
        // A stick could not be taken out while somebody listens to it. It is read when the window comes to the front.
        if stick(&d) { return; }
        unsafe {
            if let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(d.as_path()), false, FILE_NOTIFY_CHANGE(FILE_NOTIFY_CHANGE_FILE_NAME.0 | FILE_NOTIFY_CHANGE_DIR_NAME.0 | FILE_NOTIFY_CHANGE_SIZE.0 | FILE_NOTIFY_CHANGE_LAST_WRITE.0 | FILE_NOTIFY_CHANGE_ATTRIBUTES.0)) {
                while WaitForMultipleObjects(&[end.handle(), h], false, INFINITE).0 == 1 {
                    if WaitForSingleObject(end.handle(), pace.as_millis() as u32) == WAIT_OBJECT_0 { break; }
                    win::post(HWND(me as _), CHANGED, turn as usize, 0);
                    if FindNextChangeNotification(h).is_err() { break; }
                }
                let _ = FindCloseChangeNotification(h);
            }
        }
    });
}
fn stick(d: &Path) -> bool { let root: PathBuf = d.components().take(2).collect(); unsafe { GetDriveTypeW(&HSTRING::from(root.as_path())) == 2 } }

impl View for Files {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) { return ops::menu_message(m, w, l); }
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => unsafe {
                let r = DefWindowProcW(self.me, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                let _ = ScreenToClient(self.me, &mut p);
                let at = (p.x as f32 / self.scale, p.y as f32 / self.scale);
                if self.full.is_some() { return Some(LRESULT(HTCLIENT as isize)); }
                if at.1 < 5.0 && !IsZoomed(self.me).as_bool() { return Some(LRESULT(HTTOP as isize)); }
                let h = self.hit(at);
                // HTMAXBUTTON makes Windows 11 show snap layouts
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < paint::TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max, false),
            WM_SIZE => { if w.0 as u32 != SIZE_MINIMIZED { self.resize(); self.paint(); let s = self.tab().scroll.to; self.scroll_to(s, 0.0); } else { shell::forget_all(); crate::trim(); } }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (600.0 * self.scale) as i32, y: (340.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if self.active { config::reload(); self.colors(); if self.naming.is_none() && self.tabs.get(self.tab).is_some_and(|t| t.waits.is_none() && matches!(&t.place, Place::Dir(p) if stick(p))) { self.reload(); } }
                if !self.tabs.is_empty() { self.paint(); } return None; }
            WM_SETTINGCHANGE => { config::reload(); self.colors(); self.paint(); return None; }
            shell::RELOAD => { config::reload(); list::forget(); self.colors(); self.arrange(); self.paint(); }
            // w 1: not while something is being copied
            RENEW if w.0 == 1 && self.busy > 0 => {}
            RENEW => {
                let l = self.tabs.iter().map(|t| match &t.place { Place::Dir(p) | Place::Find(p, _) => p.to_string_lossy().to_string(), Place::Bin => "recycle bin".into(), Place::Home => "home".into() }).collect();
                config::change(|c| c.tabs = l);
                win::post(self.me, WM_CLOSE, 0, 0);
            }
            WM_DEVICECHANGE => { self.sidebar(); return None; }
            pick::BACK => self.answered(w.0 == 2),
            pick::MANY => { if let Some(p) = &mut self.pick { p.many = true; } }
            WM_CLOSE if self.pick.as_ref().is_some_and(|p| !p.over && p.d.there()) => self.answer(None),
            // The end of this process would tear off what is just being written
            WM_CLOSE if self.busy > 0 => { self.closing = true; win::hide(self.me); }
            WM_QUERYENDSESSION if self.busy > 0 => { unsafe { let _ = windows::Win32::System::Shutdown::ShutdownBlockReasonCreate(self.me, windows::core::w!("Files are still being copied")); } return Some(LRESULT(0)); }
            WM_TIMER if w.0 == pick::LOOK => self.pick_look(),
            WM_TIMER => match w.0 { BLINK => if self.typing.is_empty() { Field::beat(self.me, false) } else { self.paint() }, SCANS => if matches!(&self.over, Some(over::Over::Space(s)) if s.root.is_none()) { self.paint() } else { win::stop(self.me, SCANS) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } _ => return None },
            READ => { let a = *unsafe { Box::from_raw(w.0 as *mut Answer) }; self.arrived(a, l.0 == 1); }
            CHANGED if self.beside.is_some_and(|b| self.tabs[b].turn == w.0 as u64) => self.load_beside(),
            CHANGED => if self.tab().turn == w.0 as u64 && self.naming.is_none() { self.reload(); },
            PEEKED => { let a = *unsafe { Box::from_raw(w.0 as *mut peek::Arrived) }; self.peeked(a); }
            SIDE => {
                let mut d = *unsafe { Box::from_raw(w.0 as *mut Vec<Drive>) };
                // l 0: some are still being asked. Until then they stay as they are.
                if l.0 == 0 { d.extend(self.drives.iter().filter(|o| d.iter().all(|n| n.path != o.path)).cloned().collect::<Vec<_>>()); d.sort_by(|a, b| a.path.cmp(&b.path)); }
                let gone = self.tab().place.dir().is_some_and(|p| self.drives.iter().any(|o| p.starts_with(&o.path) && d.iter().all(|n| n.path != o.path)));
                if d != self.drives { self.drives = d; self.paint(); }
                if gone { self.reload(); }
            }
            WEIGHED => { self.weight = Some(*unsafe { Box::from_raw(w.0 as *mut (PathBuf, u64)) }); self.paint(); }
            FINISHED => {
                let d = *unsafe { Box::from_raw(w.0 as *mut Done) };
                self.busy = self.busy.saturating_sub(1);
                if let Some(u) = d.undo { self.undo.push(u); }
                if self.closing { if self.busy == 0 { win::close(self.me); } return DONE; }
                if !d.new.is_empty() { self.tab_mut().then = Some((d.new, false)); }
                if let Some(e) = d.error { if self.tab().place.dir().is_some_and(ops::blocked) { self.say_blocked() } else { self.say(e) } } else if let Some(s) = d.say { self.say(s); }
                self.over_gone();
                self.reload();
                self.load_beside();
            }
            TWICE => { let n = *unsafe { Box::from_raw(w.0 as *mut twice::News) }; self.twice_news(n); }
            DATES => { let d = *unsafe { Box::from_raw(w.0 as *mut many::Dates) }; self.many_dates(d); }
            SPACE => { let n = *unsafe { Box::from_raw(w.0 as *mut space::Node) }; self.space_done(n); }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_COPYDATA => return self.copied(l),
            WM_MOUSEMOVE => self.moved(at),
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN | WM_RBUTTONUP | WM_LBUTTONDBLCLK if self.peeks.is_some() => self.peek(false),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.button_down(at, m == WM_LBUTTONDBLCLK),
            WM_LBUTTONUP => self.button_up(at),
            // Another window took the mouse
            WM_CAPTURECHANGED if self.frame.is_some() => self.frame_end(),
            WM_MBUTTONUP => match self.hit(at) { Some(Hit::Tab(n) | Hit::TabClose(n)) => self.close_tab(n), Some(Hit::Item(n)) => if let Some(i) = self.tab().items.get(n).cloned() && i.dir { self.open(&i.path, true); self.paint(); }, Some(h @ (Hit::Side(_) | Hit::Crumb(_) | Hit::Card(_))) => self.act(h, true), _ => {} },
            WM_RBUTTONUP if self.over.is_some() => if let Some(Hit::Over(n)) = self.hit(at) { self.space_menu(n); },
            WM_RBUTTONUP if matches!(self.hit(at), Some(Hit::Beside(_))) => if let Some(h) = self.hit(at) { self.act(h, false); if !self.tab().chosen.is_empty() { self.menu_items(); } },
            WM_RBUTTONUP => match self.hit(at) {
                Some(Hit::Item(n)) => { if self.tab().items.get(n).is_some_and(|i| !self.tab().chosen.contains(&i.path)) { self.choose(n, false, false); self.paint(); } self.menu_items(); }
                Some(Hit::Find | Hit::Name) => { let me = self.me; self.line().menu(me, win::pointer()); }
                Some(Hit::Address) if self.typing == "address" => self.address.menu(self.me, win::pointer()),
                Some(Hit::Side(n)) => self.menu_side(n),
                _ if self.body.has(at) => { self.none(); self.paint(); self.menu_place(); }
                _ => return None,
            },
            WM_MOUSEWHEEL if self.pointer().1 < paint::TOP => { let to = self.tab as isize - win::wheel(w).signum() as isize; if to >= 0 { self.show_tab(to as usize); self.paint(); } }
            WM_MOUSEWHEEL if self.over.is_some() => self.over_wheel(win::wheel(w)),
            WM_MOUSEWHEEL if self.beside_room().is_some_and(|r| r.has(self.pointer())) => self.beside_scroll(win::wheel(w)),
            // Back and forward buttons of the mouse
            WM_XBUTTONUP => { self.step((w.0 >> 16) as u16 == 1); return Some(LRESULT(1)); }
            WM_MOUSEWHEEL => {
                let by = win::wheel(w);
                if win::held(VK_CONTROL) { self.zoom(if by > 0.0 { 1 } else { -1 }); return DONE; }
                let s = self.tab().scroll.to - by * 3.0 * paint::row();
                self.scroll_to(s, 150.0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16), m == WM_SYSKEYDOWN) { return None; },
            WM_CHAR => { let c = w.0 as u32; if !self.typing.is_empty() { let d = self.line().char(c); self.edited(d); } else if c > 32 && c != 127 && !win::held(VK_CONTROL) && let Some(c) = char::from_u32(c) { self.jump(c); } }
            EDIT => { let me = self.me; let d = self.line().command(w.0, me); self.edited(d); }
            WM_IME_STARTCOMPOSITION => { let (me, k) = (self.me, self.scale); if !self.typing.is_empty() { self.line().compose(me, k, 0.0); } return None; }
            WM_DESTROY => { self.remember(); if self.pick.is_none() || !crate::DRY { unsafe { PostQuitMessage(0); } } }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Find | Hit::Name | Hit::Pick(0)) => IDC_IBEAM, Some(Hit::Address) => IDC_IBEAM, Some(Hit::Edge(_)) => IDC_SIZEWE, Some(Hit::Over(n)) if matches!(self.over, Some(over::Over::Many(_))) && (20..23).contains(&n) => IDC_IBEAM, None | Some(Hit::Item(_) | Hit::Bar | Hit::Tab(_) | Hit::Beside(_)) => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { let on = if let Some((_, at)) = self.frame { self.pull_frame(at) } else { self.paint(); false }; on || self.pill.moving() || self.come.moving() || self.tabs.get(self.tab).is_some_and(|t| t.scroll.moving()) }
}
impl Files {
    fn menu_side(&self, n: usize) {
        let Some(p) = self.side_place(n) else { return };
        let q = p.clone();
        let mut l = vec![self.entry(sign::APPS, "Open in a new tab", move |f| { f.open_tab(q); f.paint(); })];
        if p == Place::Bin { l.push(self.entry(sign::BIN, "Empty the Recycle Bin", |f| f.job(Job::Empty))); }
        if let Place::Dir(d) = &p { let q = d.clone(); l.push(self.entry("\u{E9F9}", "Disk usage", move |f| f.space_begin(q))); if cfg().places.iter().any(|x| Path::new(x) == d) { l.push(self.pin_entry(d)); } let d = d.clone(); l.push(self.entry("\u{E946}", "Properties", move |f| ops::properties(f.me, &[d]))); }
        menu::show(l, win::pointer(), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_places() {
        let place_of = |s: &str| place_of(s, Path::new(""));
        assert_eq!([place_of(""), place_of("recycle bin"), place_of("C:"), place_of("\"C:\\Windows\"")], [Place::Home, Place::Bin, Place::Dir(r"C:\".into()), Place::Dir(r"C:\Windows".into())]);
        assert_eq!(place_of("%SystemRoot%\\System32"), Place::Dir(PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32")));
        assert_eq!(place_of(r"C:\Windows\explorer.exe"), Place::Dir(r"C:\Windows".into()));
        assert_eq!(place_of("C:/Windows/System32"), Place::Dir(r"C:\Windows\System32".into()));
        assert!(matches!(place_of("C:/Windows"), Place::Dir(p) if !p.to_string_lossy().contains('/')));
        let at = Path::new(r"C:\Windows\System32");
        assert_eq!([super::place_of("drivers/etc", at), super::place_of("..", at), super::place_of(r"\", at), super::place_of("cmd.exe", at)], [r"C:\Windows\System32\drivers\etc", r"C:\Windows", r"C:\", r"C:\Windows\System32"].map(|p| Place::Dir(p.into())));
    }
    /// A server that does not answer keeps nobody waiting, and nothing is taken for something it is not
    #[test]
    fn a_silent_server() {
        assert!(far(Path::new(r"\\server\share")) && !far(Path::new(r"C:\Windows")) && !far(Path::new(r"\\?\C:\Windows")) && !far(Path::new("")) && !far(Path::new("\u{4E2D}:")));
        let t = Instant::now();
        assert!(soon(Path::new(r"\\server\share"), |_| { std::thread::sleep(Duration::from_secs(8)); false }, true));
        assert!(t.elapsed().as_secs() < 5 && !soon(Path::new(r"\\server\share"), |_| false, true) && soon(Path::new(r"C:\Windows"), Path::is_dir, false));
    }
    #[test]
    fn typed_programs() {
        let cmd = PathBuf::from(std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let same = |s: &str, args: &str| program(s).is_some_and(|(p, a)| p.to_string_lossy().eq_ignore_ascii_case(&cmd.to_string_lossy()) && a == args);
        assert!(same("cmd", "") && same(" CMD ", "") && same("cmd.exe", "") && same("cmd /k  dir \"a b\"", "/k  dir \"a b\""), "{:?}", program("cmd"));
        assert!(program("powershell").is_some() && program("notepad notes.txt").is_some_and(|p| p.1 == "notes.txt"));
        for s in ["", "no such program", r"C:\No such folder", "..\\cmd", "https://example.com"] { assert_eq!(program(s), None, "{s}"); }
    }
    #[test]
    fn address_with_a_program() {
        crate::monkey::apart("address");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-address-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Inner folder")).unwrap();
        std::fs::write(d.join("cmd.bat"), "").unwrap();
        let (h, v) = window("", 1.0).unwrap();
        v.borrow_mut().go(Place::Dir(d.clone()));
        let enter = |s: &str| { let mut f = v.borrow_mut(); f.toast = None; f.write_address(); f.address.put(s); f.entered(); (f.tab().place.clone(), f.typing, f.toast.is_some()) };
        let there = Place::Dir(d.clone());
        assert_eq!(enter("cmd"), (there.clone(), "", false));
        assert_eq!(enter("cmd /k dir"), (there.clone(), "", false));
        assert_eq!(enter("no such thing"), (there, "address", true));
        assert_eq!(enter("inner folder"), (Place::Dir(d.join("inner folder")), "", false));
        assert_eq!(enter(".."), (Place::Dir(d.clone()), "", false));
        win::close(h);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    #[ignore = "starts a program"]
    fn starts_in_the_folder() {
        let d = std::env::temp_dir().join(format!("hyper in {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("where.vbs"), "Set f = CreateObject(\"Scripting.FileSystemObject\")\nf.CreateTextFile(\"where.txt\").Write CreateObject(\"WScript.Shell\").CurrentDirectory").unwrap();
        let (exe, args) = program("wscript where.vbs").unwrap();
        sys::start_now(&exe.to_string_lossy(), &args, Some(&d), false);
        for _ in 0..100 { if std::fs::read(d.join("where.txt")).is_ok_and(|t| !t.is_empty()) { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        assert_eq!(PathBuf::from(std::fs::read_to_string(d.join("where.txt")).unwrap()), std::path::absolute(&d).unwrap());
        for _ in 0..100 { if std::fs::remove_dir_all(&d).is_ok() { return; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        panic!("{} is still there", d.display());
    }
    fn pump(ms: u64) { let t = Instant::now(); while t.elapsed().as_millis() < ms as u128 { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } std::thread::sleep(std::time::Duration::from_millis(5)); } }
    #[test]
    fn tools_at_work() {
        // A desktop of its own: on the real one Ctrl or Shift that somebody holds down reaches this window too, and Esc means something else
        crate::monkey::apart("tools");
        for (k, v) in [("design", "linux"), ("theme", std::env::var("AB_THEME").as_deref().unwrap_or("dark")), ("files_view", "list"), ("files_colors", "on")] { config::set_for_test(k, v); }
        let d = std::env::temp_dir().join(format!("hyper-tools-{}", std::process::id()));
        let (a, b) = (d.join("Photos"), d.join("Backup"));
        for p in [&a.join("Alps"), &b] { std::fs::create_dir_all(p).unwrap(); }
        for (n, s) in [("IMG_1.jpg", 900_000), ("IMG_2.jpg", 1_400_000), ("IMG_3.jpg", 700_000), ("notes.txt", 3_000), ("clip.mp4", 6_000_000), ("song.mp3", 2_500_000), ("Alps/IMG_9.jpg", 2_000_000), ("Alps/map.pdf", 800_000)] { std::fs::write(a.join(n), vec![s as u8; s]).unwrap(); }
        std::fs::copy(a.join("IMG_1.jpg"), b.join("IMG_1 copy.jpg")).unwrap();
        let style = win::Style { class: "Hyper.FilesTest", title: "", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 980, bottom: 620 }, owner: None };
        let (h, v) = win::open(Files::new(), style).unwrap();
        { let mut f = v.borrow_mut(); f.me = h; sh(|s| s.hub = h); f.resize(); f.scale = 1.0; f.sidebar(); f.open_tab(Place::Dir(a.clone())); }
        let until = |what: &str, ok: &dyn Fn(&Files) -> bool| { for _ in 0..200 { if ok(&v.borrow()) { return; } pump(25); } panic!("never: {what}") };
        let key = |k: VIRTUAL_KEY| { v.borrow_mut().message(WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)); };
        let shot = |n: &str| { let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("files-{n}.bmp")); };
        let names = |p: &Path| { let mut l: Vec<String> = std::fs::read_dir(p).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(); l.sort(); l };
        until("the folder", &|f| f.tab().items.len() == 7);
        { let mut f = v.borrow_mut(); let l: Vec<PathBuf> = ["IMG_1.jpg", "IMG_2.jpg", "IMG_3.jpg"].map(|n| a.join(n)).to_vec(); f.tab_mut().chosen = l.into_iter().collect(); }
        key(VK_F2);
        { let mut f = v.borrow_mut(); assert!(matches!(f.over, Some(over::Over::Many(_))) && f.typing == "many0"); f.line().put("Trip {nn}"); f.many_typed(); }
        shot("many");
        { let mut f = v.borrow_mut(); if let Some(over::Over::Many(m)) = &mut f.over { m.fields[0].put("{name}"); m.fields[1].put("IMG_(\\d)"); m.pattern = true; m.fields[2].put("Photo $1"); } f.many_typed(); }
        key(VK_RETURN);
        until("the new names", &|f| f.over.is_none() && f.busy == 0 && f.tab().items.iter().any(|i| i.name == "Photo 3.jpg"));
        assert!(names(&a).starts_with(&["Alps", "Photo 1.jpg", "Photo 2.jpg", "Photo 3.jpg"].map(String::from)));
        { let mut f = v.borrow_mut(); f.job(Job::Many(vec![(a.join("Photo 1.jpg"), "Photo 2.jpg".into()), (a.join("Photo 2.jpg"), "Photo 1.jpg".into())])); }
        until("the exchange", &|f| f.busy == 0);
        assert_eq!((std::fs::metadata(a.join("Photo 1.jpg")).unwrap().len(), std::fs::metadata(a.join("Photo 2.jpg")).unwrap().len()), (1_400_000, 900_000));
        { let mut f = v.borrow_mut(); f.undo(); }
        until("the way back", &|f| f.busy == 0);
        assert_eq!(std::fs::metadata(a.join("Photo 1.jpg")).unwrap().len(), 900_000, "one undo for both");
        { let mut f = v.borrow_mut(); f.open_tab(Place::Dir(b.clone())); f.show_tab(0); }
        key(VK_F8);
        until("both folders", &|f| f.beside == Some(1) && f.tabs[1].items.len() == 1 && f.tab().items.len() == 7);
        { let mut f = v.borrow_mut(); let n = f.tab().items.iter().position(|i| i.name == "notes.txt").unwrap(); f.choose(n, false, false); }
        shot("two");
        key(VK_F5);
        until("the copy", &|f| f.busy == 0 && f.tabs[1].items.len() == 2);
        assert_eq!(names(&b), ["IMG_1 copy.jpg", "notes.txt"]);
        key(VK_TAB);
        assert_eq!({ let f = v.borrow(); (f.tab, f.beside, f.right) }, (1, Some(0), true), "the pane stays where it is, only the hand goes over");
        key(VK_F8);
        { let mut f = v.borrow_mut(); f.twice_begin(d.clone()); }
        until("the doubles", &|f| matches!(&f.over, Some(over::Over::Twice(w)) if w.done));
        { let mut f = v.borrow_mut(); if let Some(over::Over::Twice(w)) = &f.over { assert_eq!(w.list.len(), 2, "the photo and the note"); } f.over_act(1); }
        shot("twice");
        key(VK_ESCAPE);
        { let mut f = v.borrow_mut(); assert!(f.over.is_none()); f.space_begin(d.clone()); }
        until("the map", &|f| matches!(&f.over, Some(over::Over::Space(s)) if s.root.is_some()));
        { let mut f = v.borrow_mut(); f.paint(); let (r, _) = f.hots.iter().filter(|h| matches!(h.1, Hit::Over(n) if n >= 1000)).min_by(|a, b| (a.0.w * a.0.h).total_cmp(&(b.0.w * b.0.h))).unwrap().clone(); let at = (r.x + r.w / 2.0, r.y + r.h / 2.0); f.hover = f.hit(at); }
        shot("space");
        { let mut f = v.borrow_mut(); f.over_act(1000); if let Some(over::Over::Space(s)) = &f.over { assert_eq!(s.path(), a, "into the largest one"); } }
        key(VK_BACK); key(VK_ESCAPE);
        assert!(v.borrow().over.is_none());
        { let mut f = v.borrow_mut(); f.go(Place::Dir(d.clone())); }
        until("both folders again", &|f| f.tab().items.len() == 2);
        { let mut f = v.borrow_mut(); f.tint(&a, Some(5)); }
        until("the colour", &|f| f.tab().items.iter().any(|i| i.tint == 6));
        { let mut f = v.borrow_mut(); f.edge = Some((0, 500.0, 70.0)); f.moved((450.0, 80.0)); assert_eq!(f.columns()[0], 120.0); f.edge = None; }
        shot("colour");
        win::close(h);
        let _ = tint::set(&a, None);
        let _ = crate::monkey::hidden("cmd").args(["/c", "rmdir", "/s", "/q"]).arg(&d).status();
        assert!(!d.exists());
    }
    /// Cut files are pasted once, an answer of Everything never lands in a folder, and closing the window doesn't tear off a copy
    #[test]
    fn nothing_is_torn_off() {
        crate::monkey::apart("torn");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-torn-{}", std::process::id()));
        std::fs::create_dir_all(d.join("to")).unwrap();
        std::fs::write(d.join("a.txt"), "a").unwrap();
        std::fs::write(d.join("large.bin"), vec![5; 90 << 20]).unwrap();
        let (h, v) = window(&d.to_string_lossy(), 1.0).unwrap();
        let until = |what: &str, ok: &dyn Fn(&Files) -> bool| { for _ in 0..1200 { if ok(&v.borrow()) { return; } pump(25); } panic!("never: {what}") };
        until("the folder", &|f| f.tab().items.len() == 3 && f.tab().waits.is_none());
        { let mut f = v.borrow_mut(); let n = f.tab().items.iter().position(|i| i.name == "a.txt").unwrap(); f.choose(n, false, false); f.copy(true); assert_eq!(f.cut.len(), 1); f.paste(Some(d.join("to"))); assert!(f.cut.is_empty() && f.busy == 1); }
        until("the move", &|f| f.busy == 0);
        assert!(d.join("to/a.txt").exists() && !d.join("a.txt").exists(), "{:?}", v.borrow().toast);
        { let mut f = v.borrow_mut(); f.paste(None); assert_eq!(f.busy, 0, "once is enough"); }
        until("the folder again", &|f| f.tab().waits.is_none() && f.tab().items.len() == 2);
        let c = COPYDATASTRUCT { dwData: search::ANSWER, ..Default::default() };
        assert_eq!(v.borrow_mut().message(WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize)), Some(LRESULT(1)));
        pump(300);
        assert_eq!(v.borrow().tab().items.len(), 2, "hits of a search are not in this folder");
        unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        v.borrow_mut().job(Job::Copy(vec![d.join("large.bin")], d.join("to")));
        unsafe { SendMessageW(h, WM_CLOSE, None, None); }
        assert!(unsafe { IsWindow(Some(h)) }.as_bool() && !win::visible(h) && v.borrow().closing, "it goes on without being seen");
        assert_eq!(unsafe { SendMessageW(h, WM_QUERYENDSESSION, None, None) }, LRESULT(0), "Windows asks before it signs out");
        for _ in 0..1200 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } pump(25); }
        assert!(!unsafe { IsWindow(Some(h)) }.as_bool() && std::fs::metadata(d.join("to/large.bin")).unwrap().len() == 90 << 20);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Everything around the list can be reached and pressed with the keys, and what is gone for good is asked before
    #[test]
    fn without_a_mouse() {
        crate::monkey::apart("keysonly");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-keys-{}", std::process::id()));
        std::fs::create_dir_all(d.join("inner")).unwrap();
        std::fs::write(d.join("a.txt"), "a").unwrap();
        let (h, v) = window(&d.to_string_lossy(), 1.0).unwrap();
        for _ in 0..400 { pump(20); let f = v.borrow(); if f.tab().items.len() == 2 && !f.drives.is_empty() { break; } }
        let key = |k: VIRTUAL_KEY| { v.borrow_mut().message(WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)); };
        let mut seen = vec![];
        loop { key(VK_TAB); let f = v.borrow(); let Some(h) = f.focus.clone() else { break }; assert!(!seen.contains(&h) && seen.len() < 60, "in a circle: {h:?}"); seen.push(h); }
        v.borrow_mut().focus = Some(Hit::Sort);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-ring.bmp"); f.focus = None; }
        for h in [Hit::NewTab, Hit::Again, Hit::Address, Hit::Find, Hit::Sort, Hit::View, Hit::Details, Hit::More, Hit::Side(0), Hit::Side(1), Hit::Head(By::Name)] { assert!(seen.contains(&h), "{h:?} is not in {seen:?}"); }
        let place = |h: &Hit| seen.iter().position(|x| x == h).unwrap();
        assert!(place(&Hit::NewTab) < place(&Hit::Find) && place(&Hit::Find) < place(&Hit::Side(0)) && place(&Hit::Side(0)) < place(&Hit::Side(1)) && place(&Hit::Side(1)) < place(&Hit::Head(By::Name)));
        for _ in 0..=place(&Hit::Find) { key(VK_TAB); }
        key(VK_RETURN);
        assert!(v.borrow().typing == "find" && v.borrow().focus.is_none());
        key(VK_TAB);
        assert_eq!((v.borrow().typing, v.borrow().focus.clone()), ("", seen.get(place(&Hit::Find) + 1).cloned()), "goes on behind the field");
        key(VK_ESCAPE);
        // Shift + Delete
        { let mut f = v.borrow_mut(); let n = f.tab().items.iter().position(|i| i.name == "a.txt").unwrap(); f.choose(n, false, false); }
        v.borrow_mut().delete(true);
        for _ in 0..400 { pump(10); if v.borrow().busy == 0 { break; } }
        assert!(v.borrow().busy == 0 && d.join("a.txt").exists(), "nobody has said yes");
        let (one, l) = (Job::Delete(vec![d.join("a.txt")], true), vec![d.join("a.txt"), d.join("inner")]);
        for (answer, want) in [(None, None), (Some(0), Some(ops::Clash::Ask))] { ask::answer(answer); assert_eq!(consent(&one, h), want); }
        std::fs::write(d.join("inner").join("a.txt"), "other").unwrap();
        for (answer, want) in [(None, None), (Some(0), Some(ops::Clash::Both)), (Some(1), Some(ops::Clash::Replace)), (Some(2), Some(ops::Clash::Skip))] { ask::answer(answer); assert_eq!(consent(&Job::Copy(l[..1].to_vec(), d.join("inner")), h), want); }
        assert_eq!(ask::asked(), ["Delete \u{201C}a.txt\u{201D} permanently?"; 2].into_iter().chain(["\u{201C}a.txt\u{201D} is there already"; 4]).collect::<Vec<_>>());
        for j in [Job::Delete(l.clone(), false), Job::Copy(vec![d.join("inner")], d.clone()), Job::Move(l, d.join("new"))] { assert_eq!(consent(&j, h), Some(ops::Clash::Ask)); }
        assert!(ask::asked().is_empty(), "nothing to ask");
        // Minimised it lets go of its pictures
        assert!(sh(|s| s.hub) == h);
        v.borrow_mut().message(WM_SIZE, WPARAM(SIZE_MINIMIZED as usize), LPARAM(0));
        win::close(h);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_walk() {
        crate::monkey::apart("walk");
        for (k, v) in [("design", "linux"), ("theme", std::env::var("AB_THEME").as_deref().unwrap_or("dark")), ("files_view", "list")] { config::set_for_test(k, v); }
        let d = std::env::temp_dir().join(format!("hyper-walk-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Holiday pictures")).unwrap();
        for (n, s) in [("notes.txt", 1200), ("budget 2026.xlsx", 48_000), ("song 10.mp3", 5_000_000), ("song 2.mp3", 4_100_000), (".hidden", 3), ("setup.exe", 90_000), ("a very long name of a document that does not fit.pdf", 700_000)] { std::fs::write(d.join(n), vec![b'x'; s]).unwrap(); }
        unsafe { SetFileAttributesW(&HSTRING::from(d.join(".hidden").as_path()), FILE_ATTRIBUTE_HIDDEN).unwrap(); }
        let style = win::Style { class: "Hyper.FilesTest", title: "", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 900, bottom: 580 }, owner: None };
        let (h, v) = win::open(Files::new(), style).unwrap();
        { let mut f = v.borrow_mut(); f.me = h; sh(|s| s.hub = h); f.resize(); f.scale = 1.0; f.sidebar(); f.open_tab(Place::Home); }
        pump(1500);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-home.bmp"); f.open_tab(Place::Dir(d.clone())); }
        for _ in 0..400 { pump(25); let f = v.borrow(); if matches!(&f.tab().place, Place::Dir(p) if *p == d) && f.tab().items.len() == 7 { break; } }
        let send = |m: u32, w: usize, l: (f32, f32)| { v.borrow_mut().message(m, WPARAM(w), LPARAM((l.0 as isize) | (l.1 as isize) << 16)); };
        let spot = |f: &Files, h: &Hit| { let r = f.hots.iter().rev().find(|x| x.1 == *h).unwrap().0; (r.x + 60.0, r.y + r.h / 2.0) };
        { let mut f = v.borrow_mut(); f.paint(); let l: Vec<&str> = f.tab().items.iter().map(|i| i.name.as_str()).collect(); assert_eq!(l, ["Holiday pictures", "a very long name of a document that does not fit.pdf", "budget 2026.xlsx", "notes.txt", "setup.exe", "song 2.mp3", "song 10.mp3"]); }
        let at = spot(&v.borrow(), &Hit::Item(3));
        send(WM_LBUTTONDOWN, 1, at); send(WM_LBUTTONUP, 0, at);
        assert_eq!(v.borrow().chosen(), [d.join("notes.txt")]);
        send(WM_KEYDOWN, VK_DOWN.0 as usize, (0.0, 0.0));
        assert_eq!(v.borrow().chosen(), [d.join("setup.exe")]);
        send(WM_CHAR, 's' as usize, (0.0, 0.0)); send(WM_CHAR, 'o' as usize, (0.0, 0.0));
        assert_eq!(v.borrow().chosen(), [d.join("song 2.mp3")]);
        { let mut f = v.borrow_mut(); f.all(); }
        assert_eq!(v.borrow().chosen().len(), 7);
        { let mut f = v.borrow_mut(); f.choose(2, false, false); f.choose(4, false, true); f.pill.jump(1.0); f.hover = Some(Hit::Item(0)); }
        pump(700);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-list.bmp"); }
        // Windows blocked something: the line has a button, also above the bar with the actions
        { let mut f = v.borrow_mut(); f.say_blocked(); let l = crate::monkey::smudges(|| f.paint()); assert!(l.is_empty() && f.hots.iter().filter(|h| h.1 == Hit::Allow).count() == 1, "{l:?}"); f.surface.save("files-blocked.bmp"); f.act(Hit::Allow, false); assert!(f.toast.is_none()); f.paint(); }
        { let mut f = v.borrow_mut(); f.write_in("find"); }
        for c in "song".chars() { send(WM_CHAR, c as usize, (0.0, 0.0)); }
        assert_eq!(v.borrow().tab().items.len(), 2);
        send(WM_KEYDOWN, VK_ESCAPE.0 as usize, (0.0, 0.0));
        { let mut f = v.borrow_mut(); assert_eq!(f.tab().items.len(), 7); f.make("New folder", true); }
        pump(900);
        assert_eq!(v.borrow().typing, "name");
        for c in "Work".chars() { send(WM_CHAR, c as usize, (0.0, 0.0)); }
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-name.bmp"); }
        send(WM_KEYDOWN, VK_RETURN.0 as usize, (0.0, 0.0));
        pump(1800);
        assert!(d.join("Work").is_dir() && v.borrow().chosen() == [d.join("Work")], "{:?}", v.borrow().chosen());
        { let mut f = v.borrow_mut(); f.undo(); }
        pump(1500);
        assert!(!d.join("Work").exists() && d.join("New folder").is_dir());
        { let mut f = v.borrow_mut(); let p = d.join("Holiday pictures"); f.open(&p, false); }
        pump(500);
        { let mut f = v.borrow_mut(); assert!(f.tab().items.is_empty() && f.tab().error.is_none()); f.step(true); }
        pump(500);
        assert_eq!(v.borrow().chosen(), [d.join("Holiday pictures")]);
        for view in list::VIEWS { { let mut f = v.borrow_mut(); f.show_as((view.0, By::Time, true, view.0 != See::Huge)); f.pill.jump(0.0); } pump(500); let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("view-{}.bmp", view.1)); let p = &f.lay.spots; assert!(p.len() == f.tab().items.len() && f.lay.heads.is_empty() == matches!(view.0, See::List | See::Huge), "{view:?}"); assert!((0..p.len()).all(|a| (0..a).all(|b| p[a].x >= p[b].right() - 0.1 || p[a].y >= p[b].bottom() - 0.1 || p[b].x >= p[a].right() - 0.1 || p[b].y >= p[a].bottom() - 0.1)), "one over the other: {view:?}"); }
        v.borrow_mut().go(Place::Dir(r"C:\Windows".into()));
        pump(400);
        assert!((v.borrow().view, v.borrow().by, v.borrow().down) == (See::Details, By::Name, false), "another folder is not touched");
        v.borrow_mut().go(Place::Dir(d.clone()));
        pump(400);
        assert!((v.borrow().view, v.borrow().by, v.borrow().down) == (See::Huge, By::Time, true), "this one remembers");
        for view in [See::Large, See::Details] {
            { let mut f = v.borrow_mut(); f.paint(); }
            let r = v.borrow().hots.iter().find(|x| x.1 == Hit::See(view)).unwrap().0;
            let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            send(WM_LBUTTONDOWN, 1, at); send(WM_LBUTTONUP, 0, at);
            assert!((v.borrow().view, v.borrow().by, v.borrow().down) == (view, By::Time, true), "the button changes the view and keeps the order");
        }
        { let mut f = v.borrow_mut(); f.show_as((See::Huge, By::Time, true, false)); f.zoom(-1); assert_eq!(f.view, See::Large); f.zoom(-9); assert_eq!(f.view, See::Details); }
        { let mut f = v.borrow_mut(); f.show_as((See::Large, By::Time, true, true)); f.paint(); assert!(!f.lay.heads.is_empty()); f.go(Place::Dir(r"C:\Windows".into())); assert!(f.lay.spots.len() == f.tab().items.len()); f.step(true); f.paint(); }
        pump(700);
        std::fs::write(d.join("Link.lnk"), "x").unwrap();
        v.borrow_mut().reload();
        pump(700);
        { let mut f = v.borrow_mut(); let n = f.tab().items.iter().position(|i| i.name == "Link.lnk").unwrap(); f.choose(n, false, false); f.rename(); assert_eq!(f.name.to_string(), "Link"); f.name.put("Other"); f.renamed(); }
        pump(1500);
        assert!(d.join("Other.lnk").is_file() && !d.join("Link.lnk").exists() && !d.join("Other").exists());
        { let mut f = v.borrow_mut(); config::set_for_test("files_view", "grid"); config::set_for_test("files_details", "on"); f.go(Place::Dir(r"C:\Windows\Web\Wallpaper\Windows".into())); }
        pump(1800);
        { let mut f = v.borrow_mut(); if !f.tab().items.is_empty() { f.choose(0, false, false); } f.pill.jump(1.0); f.paint(); }
        pump(1500);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-grid.bmp"); f.tabs.clear(); }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// 30 tabs, long names, small windows: no overlapping texts or click areas
    #[test]
    fn nothing_overlaps() {
        crate::monkey::apart("filesfull");
        let d = std::env::temp_dir().join(format!("hyper-full-{}", std::process::id()));
        let deep = d.join("A folder with a name that is much longer than a tab").join("Another one that is just as long as the first").join("And a third one");
        std::fs::create_dir_all(&deep).unwrap();
        for n in 0..70 { std::fs::write(deep.join(format!("{}{n}.{}", crate::monkey::ODD[n % 9].trim(), ["txt", "png", "zip"][n % 3])), vec![b'x'; n * 999]).unwrap(); }
        let mut wrong = vec![];
        for (linux, theme) in [(true, "dark"), (false, "light")] { for (w, h) in [(600, 340), (760, 480), (1180, 760), (1900, 1000)] { for scale in [1.0f32, 1.5] { for tabs in [1, 9, 30] {
            crate::monkey::furnish(linux, theme);
            let (w, h) = ((w as f32 * scale) as i32, (h as f32 * scale) as i32);
            let style = win::Style { class: "Hyper.FilesTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Files::new(), style).unwrap();
            { let mut f = v.borrow_mut(); f.me = me; sh(|s| s.hub = me); f.resize(); f.scale = scale; f.w = w as f32 / scale; f.h = h as f32 / scale; f.sidebar(); for _ in 0..tabs { f.open_tab(Place::Dir(deep.clone())); } }
            pump(90);
            // What counts is the picture at the end, also on a PC that is so busy that things still slide
            for _ in 0..400 { if !v.borrow_mut().frame() { break; } pump(5); }
            for (how, details) in [("details", "on"), ("list", "on"), ("grid", "off"), ("details", "off")] {
                config::set_for_test("files_details", details);
                let mut f = v.borrow_mut();
                f.show_as((match how { "details" => See::Details, "list" => See::List, _ => See::Medium }, By::Name, false, false));
                f.tab_mut().at = 3;
                for c in crate::monkey::smudges(|| f.paint()) { wrong.push(format!("{w}x{h}@{scale} {tabs} tabs {how} {details}: {c}")); }
                let (fw, fh) = (f.w, f.h);
                for (r, x) in f.hots.iter().filter(|h| !matches!(h.1, Hit::Item(_))) { if r.x < -0.6 || r.right() > fw + 0.6 || r.y < -0.6 || r.bottom() > fh + 0.6 { wrong.push(format!("{w}x{h}@{scale} {tabs} tabs {how}: {x:?} is outside, {r:?}")); } }
                let inside = |a: &Hit, b: &Hit| matches!((a, b), (Hit::Tab(_), Hit::TabClose(_)) | (Hit::Address, Hit::Crumb(_)) | (Hit::Find, Hit::FindClear) | (Hit::Head(_), Hit::Edge(_)) | (Hit::Item(_), Hit::Bar));
                for c in crate::monkey::collisions(&f.hots, inside) { wrong.push(format!("{w}x{h}@{scale} {tabs} tabs {how} {details}: {c}")); }
                if tabs == 30 && scale == 1.0 && linux { f.surface.save(&format!("filesfull-{w}-{how}-{details}.bmp")); }
            }
            win::close(me);
        } } } }
        std::fs::remove_dir_all(d).unwrap();
        assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(50).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn files_hold() {
        crate::monkey::apart("files");
        let d = std::env::temp_dir().join(format!("hyper-wild-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a").join("b")).unwrap();
        for n in 0..60 { std::fs::write(d.join(format!("{}{n}.{}", crate::monkey::ODD[n % 9].trim(), ["txt", "png", "zip", "exe", "lnk", ""][n % 6])), vec![b'x'; n * 100]).unwrap(); }
        for (seed, (linux, theme, view, w, h)) in [(true, "dark", "list", 1180, 760), (true, "light", "grid", 700, 460), (false, "dark", "grid", 1900, 1000), (false, "light", "list", 300, 200)].into_iter().enumerate() {
            crate::monkey::furnish(linux, theme);
            config::set_for_test("files_view", view);
            config::set_for_test("files_details", if seed % 2 == 0 { "on" } else { "off" });
            let style = win::Style { class: "Hyper.FilesTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Files::new(), style).unwrap();
            { let mut f = v.borrow_mut(); f.me = me; sh(|s| s.hub = me); f.resize(); f.scale = 1.0; f.sidebar(); f.open_tab(Place::Dir(d.clone())); }
            pump(400);
            for round in 0..6 {
                crate::monkey::play(me, (w, h), (seed * 10 + round + 1) as u64, 110);
                pump(60);
                let mut f = v.borrow_mut();
                assert!(!f.tabs.is_empty() && f.tab < f.tabs.len());
                let (n, at, anchor) = (f.tab().items.len(), f.tab().at, f.tab().anchor);
                assert!(at < n.max(1) && anchor < n.max(1), "{at} {anchor} of {n}");
                f.paint();
                f.go(Place::Dir(d.clone()));
            }
            { let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("wild-files-{seed}.bmp")); f.tabs.truncate(1); f.tab = 0; }
            win::close(me);
        }
        pump(300);
        let _ = std::fs::remove_dir_all(&d);
        for i in list::bin().iter().filter(|i| i.from.contains("hyper-wild-")) { let _ = if i.dir { std::fs::remove_dir_all(&i.path) } else { std::fs::remove_file(&i.path) }; let _ = std::fs::remove_file(i.path.with_file_name(i.path.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1))); }
    }
    #[test]
    fn largest_and_back() {
        crate::monkey::apart("largest");
        crate::monkey::furnish(true, "dark");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = ShowWindow(h, SW_SHOWNORMAL); }
        pump(300);
        let whole = |what: &str| {
            pump(120);
            let (mut c, mut p) = (RECT::default(), POINT::default());
            unsafe { let _ = GetClientRect(h, &mut c); let _ = ClientToScreen(h, &mut p); }
            let (r, f) = (win::rect_of(h), v.borrow());
            assert_eq!((f.surface.w, f.surface.h), (c.right, c.bottom), "{what}: the picture has another size than the window");
            let edge = if unsafe { IsZoomed(h) }.as_bool() { p.x - r.left } else { 0 };
            assert_eq!(p.y - r.top, edge, "{what}: the title of Windows is there");
            assert!((f.w * f.scale - c.right as f32).abs() < 1.0);
        };
        whole("at first");
        let button = || unsafe { SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTMAXBUTTON as usize)), Some(LPARAM(0))); SendMessageW(h, WM_NCLBUTTONUP, Some(WPARAM(HTMAXBUTTON as usize)), Some(LPARAM(0))); };
        for n in 0..3 {
            button();
            whole("largest");
            assert!(unsafe { IsZoomed(h) }.as_bool(), "{n}");
            v.borrow().surface.save("largest.bmp");
            button();
            whole("back");
            assert!(!unsafe { IsZoomed(h) }.as_bool());
        }
        button();
        pump(80);
        v.borrow_mut().act(Hit::Min, false);
        pump(80);
        assert!(unsafe { IsIconic(h) }.as_bool());
        unsafe { let _ = ShowWindow(h, SW_RESTORE); }
        whole("largest again");
        button();
        for _ in 0..2 {
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_F11.0 as usize)), Some(LPARAM(0))); }
            whole("whole screen");
            let (r, s) = (win::rect_of(h), win::screens()[0].all);
            assert_eq!((r.left, r.top, r.right, r.bottom), (s.left, s.top, s.right, s.bottom));
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0 as usize)), Some(LPARAM(0))); }
            whole("back from the whole screen");
            assert!(win::rect_of(h).right - win::rect_of(h).left < 1300);
        }
        let r = RECT { left: 40, top: 40, right: 1540, bottom: 940 };
        button();
        pump(80);
        unsafe { SendMessageW(h, WM_DPICHANGED, Some(WPARAM(144 | 144 << 16)), Some(LPARAM(&r as *const _ as isize))); }
        whole("other pixels");
        win::close(h);
    }
    #[test]
    fn places_in_groups() {
        crate::monkey::apart("places");
        crate::monkey::furnish(true, "dark");
        let (h, v) = window("", 1.0).unwrap();
        let t = Instant::now();
        while v.borrow().drives.is_empty() && t.elapsed().as_secs() < 10 { pump(15); }
        let mut f = v.borrow_mut();
        f.side = [("home", 0), ("a", 1), ("b", 1), ("c", 2), ("d", 2), ("e", 3)].map(|(n, g)| (PathBuf::from(n), n.to_string(), "", g)).to_vec();
        f.drives.truncate(1);
        let gaps = |f: &mut Files| { f.paint(); let l: Vec<Rect> = (0..8).map(|n| f.hots.iter().find(|h| h.1 == Hit::Side(n)).unwrap().0).collect(); (l.windows(2).map(|w| w[1].y - w[0].bottom() > 1.5).collect::<Vec<_>>(), l[7].bottom()) };
        assert_eq!(gaps(&mut f).0, [true, false, true, false, true, true, true]);
        (f.w, f.h) = (600.0, 340.0);
        assert!(gaps(&mut f).1 <= 340.0);
        drop(f);
        win::close(h);
    }
    /// A folded group: nothing in it can be reached, chosen or deleted by accident
    #[test]
    fn groups_fold() {
        crate::monkey::apart("folds");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-folds-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let now = std::time::SystemTime::now();
        for (n, days) in [("a.txt", 0), ("b.txt", 0), ("c.txt", 1), ("d.txt", 1), ("e.txt", 900)] { std::fs::File::create(d.join(n)).unwrap().set_modified(now - std::time::Duration::from_secs(days * 86400)).unwrap(); }
        let (h, v) = window(&d.to_string_lossy(), 1.0).unwrap();
        for view in [See::Details, See::Large, See::Tiles] {
            v.borrow_mut().show_as((view, By::Time, true, true));
            pump(500);
            let mut f = v.borrow_mut();
            f.paint();
            let names = |f: &Files| f.tab().items.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
            assert_eq!((f.lay.heads.len(), f.tab().items.len()), (3, 5), "{view:?} {}", names(&f));
            let (long, title) = (f.lay.long, f.lay.heads[1].0.clone());
            f.all();
            assert_eq!(f.tab().chosen.len(), 5);
            let at = f.hots.iter().find(|x| x.1 == Hit::Fold(1)).expect("a title to press").0;
            assert_eq!(f.hit((at.x + 20.0, at.y + at.h / 2.0)), Some(Hit::Fold(1)));
            f.act(Hit::Fold(1), false);
            f.paint();
            assert!(f.lay.long < long && f.tab().chosen.len() == 3 && f.hots.iter().filter(|x| matches!(x.1, Hit::Item(_))).count() == 3, "{view:?}");
            f.all();
            assert_eq!(f.tab().chosen.len(), 3, "all is what one sees");
            f.choose(0, false, false);
            f.choose(4, false, true);
            assert_eq!(f.tab().chosen.len(), 3, "a range jumps over it");
            // The arrows as well
            let mut seen = vec![0];
            f.tab_mut().at = 0;
            for _ in 0..8 { let n = f.beside(0, 1) as usize; if n == f.tab().at { let n = f.beside(1, 0) as usize; f.tab_mut().at = n; } else { f.tab_mut().at = n; } seen.push(f.tab().at); }
            assert!(seen.contains(&4) && !seen.contains(&2) && !seen.contains(&3), "{view:?} {seen:?}");
            // Something in it that has to be shown opens it
            f.tab_mut().at = 2;
            f.see();
            assert!(!f.tab().shut.contains(&title) && !f.away(2));
        }
        win::close(h);
        let _ = std::fs::remove_dir_all(&d);
    }
    /// Selecting with the mouse, as in File Explorer
    #[test]
    fn a_frame_selects() {
        crate::monkey::apart("frames");
        crate::monkey::furnish(true, "dark");
        config::set_for_test("files_details", "off");
        let d = std::env::temp_dir().join(format!("hyper-frames-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let now = std::time::SystemTime::now();
        for n in 0..60u64 { std::fs::File::create(d.join(if n == 7 { "07 an installer with a name that is far longer than all of the others in this folder_16.0.4.1016_native.exe".into() } else { format!("{n:02} picture.jpg") })).unwrap().set_modified(now - std::time::Duration::from_secs(if n < 6 { 0 } else { 400 * 86400 })).unwrap(); }
        let (h, v) = window(&d.to_string_lossy(), 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 930, 560, SWP_NOZORDER | SWP_NOACTIVATE); }
        pump(500);
        let keys = |l: &[VIRTUAL_KEY]| { let mut k = [0u8; 256]; for x in l { k[x.0 as usize] = 0x80; } unsafe { SetKeyboardState(&k).unwrap(); } };
        let send = |m: u32, l: (f32, f32)| { v.borrow_mut().message(m, WPARAM(0), LPARAM((l.0 as i16 as u16 as isize) | (l.1 as i16 as u16 as isize) << 16)); };
        let pull = |with: &[VIRTUAL_KEY], a: (f32, f32), b: (f32, f32)| { keys(&[with, &[VK_LBUTTON]].concat()); send(WM_LBUTTONDOWN, a); send(WM_MOUSEMOVE, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)); send(WM_MOUSEMOVE, b); let on = v.borrow().frame.is_some(); keys(with); send(WM_LBUTTONUP, b); keys(&[]); on };
        let chosen = || { let f = v.borrow(); (0..60).filter(|n| f.tab().chosen.contains(&f.tab().items[*n].path)).collect::<Vec<_>>() };
        let show = |view: See, by: By| { let mut f = v.borrow_mut(); f.show_as((view, by, by == By::Time, by == By::Time)); f.none(); f.scroll_to(0.0, 0.0); f.pill.jump(0.0); f.come.jump(1.0); f.paint(); };

        show(See::Details, By::Name);
        let (b, all) = { let f = v.borrow(); (f.body, f.table().2) };
        let line = |n: usize| { let f = v.borrow(); let r = f.place(n); r.y + r.h / 2.0 - f.off().1 };
        let (free, name, size) = (b.right() - 40.0, b.x + 60.0, b.x + all - 60.0);
        assert!(b.w - all > 110.0 && v.borrow().hit((free, line(3))).is_none(), "{} of {} is taken", all, b.w);
        assert!(pull(&[], (free, line(5)), (size, line(2))) && chosen() == [2, 3, 4, 5], "{:?}", chosen());
        assert!(pull(&[VK_SHIFT], (free, line(8)), (size, line(9))) && chosen() == [2, 3, 4, 5, 8, 9], "Shift adds {:?}", chosen());
        assert!(pull(&[VK_CONTROL], (free, line(4)), (size, line(6))) && chosen() == [2, 3, 6, 8, 9], "Ctrl turns around {:?}", chosen());
        assert!(pull(&[], (free, line(3)), (free + 9.0, line(9))) && chosen().is_empty(), "beside the columns is nothing");
        // From within a row
        assert!(pull(&[], (size, line(10)), (name, line(12))) && chosen() == [10, 11, 12], "{:?}", chosen());
        assert!(!pull(&[], (size, line(11)), (name, line(13))) && chosen() == [10, 11, 12], "what is chosen is dragged");
        assert!(!pull(&[], (name, line(3)), (name, line(6))) && chosen() == [3], "the name drags the file");
        assert!(!pull(&[], (size, line(4)), (size, line(4))) && chosen() == [4], "a click chooses the row");
        assert!(!pull(&[], (free, line(4)), (free, line(4))) && chosen().is_empty(), "a click beside it nothing");
        // Below the window with a mouse that rests: to the end, and then nothing is drawn any more
        keys(&[VK_LBUTTON]);
        send(WM_LBUTTONDOWN, (free, line(1)));
        send(WM_MOUSEMOVE, (size, b.bottom() + 60.0));
        v.borrow().surface.save("frame-details.bmp");
        let t = Instant::now();
        while v.borrow_mut().frame() { assert!(t.elapsed().as_secs() < 20, "never ends"); std::thread::sleep(std::time::Duration::from_millis(10)); }
        assert_eq!(chosen(), (1..60).collect::<Vec<_>>());
        { let f = v.borrow(); assert!(f.tab().scroll.now() >= f.span().0 - f.span().1 - 0.5); }
        // Another window takes the mouse
        send(WM_CAPTURECHANGED, (0.0, 0.0));
        assert!(v.borrow().frame.is_none() && v.borrow().press.is_none() && chosen().len() == 59);
        keys(&[]);

        // From the title of a group. A click still folds it.
        show(See::Details, By::Time);
        let title = { let f = v.borrow(); let r = f.hots.iter().find(|x| x.1 == Hit::Fold(1)).unwrap().0; (r.x + 300.0, r.y + r.h / 2.0) };
        assert!(pull(&[], title, (size, line(4))) && chosen() == [4, 5] && v.borrow().tab().shut.is_empty(), "{:?}", chosen());
        assert!(!pull(&[], title, title) && v.borrow().tab().shut.len() == 1);
        v.borrow_mut().act(Hit::Fold(1), false);

        for view in [See::List, See::Small, See::Tiles, See::Medium, See::Large, See::Huge] {
            show(view, By::Name);
            let r = v.borrow().place(0);
            let (edge, z) = ((r.right() - 4.0, r.bottom() - 4.0), view.icon());
            let icon = if matches!(view, See::List | See::Small | See::Tiles) { (r.x + 12.0, r.y + r.h / 2.0) } else { (r.x + r.w / 2.0, r.y + z / 2.0) };
            assert!(pull(&[], edge, icon) && chosen() == [0], "{view:?} {:?}", chosen());
            v.borrow_mut().none();
            assert!(!pull(&[], icon, edge) && chosen() == [0], "{view:?}: the icon drags the file");
        }
        win::close(h);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn on_a_large_screen() {
        crate::monkey::apart("large");
        crate::monkey::furnish(true, "dark");
        config::set_for_test("files_details", "on");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1936, 1060, SWP_NOZORDER | SWP_NOACTIVATE); }
        pump(900);
        { let mut f = v.borrow_mut(); f.scale = 1.5; (f.w, f.h) = (f.w / 1.5, f.h / 1.5); f.paint(); f.surface.save("large-150.bmp"); f.resize(); f.scale = 1.0; f.paint(); }
        v.borrow().surface.save("large-home.bmp");
        { let mut f = v.borrow_mut(); (f.w, f.h) = (600.0, 340.0); f.surface.size(600, 340); f.paint(); f.surface.save("small-home.bmp"); f.resize(); f.paint(); }
        for (name, view, place) in [("list", "list", r"C:\Windows"), ("grid", "grid", r"C:\Windows")] {
            config::set_for_test("files_view", view);
            v.borrow_mut().go(Place::Dir(place.into()));
            pump(500);
            { let mut f = v.borrow_mut(); f.choose(2, false, false); f.pill.jump(1.0); f.paint(); }
            pump(1200);
            { let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("large-{name}.bmp")); }
            v.borrow_mut().go(Place::Home);
        }
        win::close(h);
        assert_eq!(cfg().window, Some((1936, 1060, false)), "the next window is as large");
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn menus() {
        crate::monkey::apart("filemenus");
        let d = std::env::temp_dir().join(format!("hyper-menus-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Folder")).unwrap();
        for n in ["notes.txt", "pack.zip"] { std::fs::write(d.join(n), "x").unwrap(); }
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            crate::monkey::furnish(linux, theme);
            let (h, v) = window("", 1.0).unwrap();
            pump(600);
            v.borrow_mut().go(Place::Dir(d.clone()));
            pump(600);
            for n in 0..3 { let name = v.borrow().tab().items[n].name.clone(); v.borrow_mut().choose(n, false, false); v.borrow().menu_items(); crate::monkey::menu(&format!("files-{name}-{theme}")); }
            v.borrow().menu_place(); crate::monkey::menu(&format!("files-place-{theme}"));
            v.borrow_mut().menu_side(1); crate::monkey::menu(&format!("files-side-{theme}"));
            { let mut f = v.borrow_mut(); f.act(Hit::Sort, false); } crate::monkey::menu(&format!("files-sort-{theme}"));
            { let mut f = v.borrow_mut(); f.act(Hit::View, false); } crate::monkey::menu(&format!("files-view-{theme}"));
            win::close(h);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Readme picture with generated files and made-up drives
    #[test]
    #[ignore = "only draws, for the readme"]
    fn for_the_readme() {
        crate::monkey::apart("filesreadme");
        for theme in ["dark", "light"] {
            let d = crate::monkey::Album::new("Wallpapers");
            crate::monkey::furnish(true, theme);
            config::change(|c| { c.places = vec![]; c.folders.clear(); });
            config::set_for_test("files_details", "off");
            let (h, v) = window("", 1.0).unwrap();
            unsafe { let _ = SetWindowPos(h, None, 0, 0, 1000, 640, SWP_NOZORDER | SWP_NOACTIVATE); }
            pump(400);
            v.borrow_mut().go(Place::Dir(d.0.clone()));
            v.borrow_mut().show_as((See::Huge, By::Name, false, false));
            pump(4000);
            let mut f = v.borrow_mut();
            let drive = |letter: &str, name: &str, free: u64, all: u64| Drive { path: PathBuf::from(format!("{letter}:\\")), name: format!("{name} ({letter}:)"), free: free << 30, all: all << 30, stick: false };
            f.drives = vec![drive("C", "Windows", 312, 930), drive("D", "Games", 1240, 1863)];
            f.hover = None;
            f.paint();
            f.surface.save(&format!("readme-files-{theme}.bmp"));
            f.go(Place::Home);
            f.paint();
            f.surface.save(&format!("readme-home-{theme}.bmp"));
            let gb = |n: f64| (n * 1e9) as u64;
            let one = |n: &str, s: f64| space::Node { name: n.into(), size: gb(s), files: 1, ..Default::default() };
            let dir = |n: &str, k: Vec<space::Node>| { let mut k = k; k.sort_by_key(|x| std::cmp::Reverse(x.size)); space::Node { name: n.into(), size: k.iter().map(|x| x.size).sum(), files: k.iter().map(|x| x.files).sum::<u32>() * 37, kids: k, dir: true, shut: false } };
            let root = dir("D:\\", vec![
                dir("Games", vec![dir("Space Sample", vec![one("world.pak", 48.0), one("sounds.pak", 14.0), one("game.exe", 1.2)]), dir("Racing Example", vec![one("tracks.pak", 31.0), one("cars.pak", 22.0)]), dir("Small Puzzle", vec![one("data.pak", 4.0)])]),
                dir("Videos", vec![one("Holiday.mp4", 21.0), one("Birthday.mp4", 13.0), one("Screen recording.mp4", 6.0), one("Old camera.avi", 9.0)]),
                dir("Pictures", vec![dir("2026", vec![one("Mountains.dng", 5.0), one("Lake.dng", 4.2), one("Evening.jpg", 2.0), one("Morning.jpg", 1.7)]), dir("2025", vec![one("Trip.dng", 6.5), one("Garden.jpg", 2.4)])]),
                dir("Music", vec![one("Live set.flac", 5.5), one("Album.flac", 4.4), one("Mix.mp3", 2.6)]),
                dir("Backup", vec![one("Laptop.vhdx", 38.0), one("Phone.zip", 11.0)]), one("Handbook.pdf", 3.0),
            ]);
            f.go(Place::Dir("D:\\".into()));
            f.space_begin("D:\\".into());
            f.space_done(root);
            f.hover = None;
            f.paint();
            f.surface.save(&format!("readme-space-{theme}.bmp"));
            f.over = None;
            drop(f);
            win::close(h);
            pump(100);
        }
    }
    /// Renders the folder in AB_FOLDER in every view
    #[test]
    #[ignore = "only draws, for a look"]
    fn pictures() {
        let Some(d) = std::env::var_os("AB_FOLDER").map(PathBuf::from) else { return };
        crate::monkey::apart("pictures");
        crate::monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        config::set_for_test("files_details", "off");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1000, 640, SWP_NOZORDER | SWP_NOACTIVATE); }
        pump(300);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("shot-home.bmp"); }
        v.borrow_mut().go(place_of(&d.to_string_lossy(), Path::new("")));
        for (view, by, apart) in [(See::Details, By::Time, true), (See::List, By::Name, false), (See::Tiles, By::Kind, true), (See::Large, By::Time, true), (See::Huge, By::Name, false), (See::Medium, By::Name, true)] {
            v.borrow_mut().show_as((view, by, by == By::Time, apart));
            pump(1500);
            let mut f = v.borrow_mut();
            f.paint();
            f.surface.save(&format!("shot-{}.bmp", view.word()));
        }
        win::close(h);
    }
    /// Timings, only meaningful with `--release`
    #[test]
    #[ignore = "a measurement"]
    fn how_fast() {
        crate::monkey::apart("fast");
        crate::monkey::furnish(true, "dark");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1936, 1060, SWP_NOZORDER | SWP_NOACTIVATE); }
        let d = std::env::temp_dir().join(format!("hyper-fast-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut dice = crate::monkey::Dice(5);
        for n in 0..10_000 { std::fs::write(d.join(format!("{} {}.{}", ["IMG", "Invoice", "Screenshot 2026-12-31", "notes"][n % 4], dice.roll(9_000_000), ["jpg", "pdf", "png", "txt"][n % 4])), "x").unwrap(); }
        let own = d.to_string_lossy().to_string();
        for (view, place) in [("list", own.as_str()), ("grid", &own), ("list", r"C:\Windows\System32"), ("grid", r"C:\Windows\System32"), ("list", r"C:\Windows\WinSxS")] {
            config::set_for_test("files_view", view);
            let t = Instant::now();
            v.borrow_mut().go(Place::Dir(place.into()));
            while v.borrow().tab().items.is_empty() && t.elapsed().as_secs() < 20 { pump(1); }
            let ready = t.elapsed();
            pump(1500);
            let mut f = v.borrow_mut();
            let t = Instant::now();
            for n in 0..40 { f.tab_mut().scroll.jump(n as f32 * 17.0); f.paint(); }
            let one = t.elapsed().as_secs_f64() * 25.0;
            let part = |name: &str, g: &mut dyn FnMut()| { let t = Instant::now(); for _ in 0..30 { g(); } println!("    {name}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 30.0); };
            part("nothing but the ground", &mut || f.surface.draw(1.0, |c| c.clear(Color(0, 1.0))));
            part("to the window", &mut || unsafe { let dc = GetDC(Some(f.me)); f.surface.copy_to(dc); ReleaseDC(Some(f.me), dc); });
            part("thirty texts", &mut || f.surface.draw(1.0, |c| for n in 0..30 { c.text("A name of some length.txt", rect(300.0, n as f32 * 30.0, 400.0, 30.0), text(13.5), Color(0xFFFFFF, 1.0), Align::Left); }));
            part("thirty round boxes", &mut || f.surface.draw(1.0, |c| for n in 0..30 { c.round(rect(300.0, n as f32 * 30.0, 1400.0, 30.0), 8.0, Color(0x222222, 1.0)); }));
            let i = Image::new(64, 64, vec![200; 64 * 64 * 4]);
            part("thirty pictures", &mut || f.surface.draw(1.0, |c| for n in 0..30 { c.image(&i, rect(300.0, n as f32 * 30.0, 20.0, 20.0), 0.0, 1.0); }));
            let (b, end) = (f.body, f.span().0 - f.span().1);
            f.tab_mut().scroll.jump(end);
            part("the end of the list", &mut || f.paint());
            f.frame = Some(((b.right(), 0.0), (0.0, 0.0)));
            part("a frame over everything", &mut || { f.pull_frame((b.x, b.bottom() - 1.0)); });
            assert_eq!(f.tab().chosen.len(), f.tab().items.len());
            f.frame = None;
            f.none();
            let t = Instant::now();
            f.arrange();
            println!("{view} {place}: {} items, there after {ready:?}, a picture {one:.1} ms, sorting {:?}", f.tab().items.len(), t.elapsed());
            for by in [By::Time, By::Kind, By::Size, By::Name] { let t = Instant::now(); f.by = by; f.arrange(); print!("    by {by:?} {:.1} ms", t.elapsed().as_secs_f64() * 1000.0); }
            f.all();
            part("\n    a picture with everything chosen", &mut || f.paint());
            f.none();
        }
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
}
