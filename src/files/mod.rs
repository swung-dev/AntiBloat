//! Files: a file manager in the look of everything else. Reading folders, copying and searching happen on other threads, so the window never waits.
mod lay;
mod many;
mod over;
mod space;
pub mod tint;
mod twice;
pub mod list;
pub mod ops;
mod paint;
mod peek;

use crate::{
    config::{self, cfg},
    shell::{self, icon, menu::{self, Item as Entry, item, line}, search, sh},
    sys::{self, reg::{self, Root}},
    ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, sign, theme, win::{self, DONE, View}},
};
use list::{By, Drive, Item, Place, See};
use ops::{Done, Job, Undo};
use std::{collections::HashSet, path::{Path, PathBuf}, rc::Rc, sync::atomic::{AtomicU64, Ordering::SeqCst}, time::Instant};
use windows::{
    Win32::{
        Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::FileSystem::*,
        System::{DataExchange::COPYDATASTRUCT, Ole::*, Threading::*},
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR},
};

const READ: u32 = win::APP + 100; // w: Box<Answer>
const CHANGED: u32 = win::APP + 101; // something in the folder, w: turn
const FINISHED: u32 = win::APP + 102; // w: Box<Done>
const SIDE: u32 = win::APP + 103; // w: Box<Vec<Drive>>
const WEIGHED: u32 = win::APP + 105; // w: Box<(PathBuf, u64)>
/// These two stay in Windows until they are over, so they run without the view being held.
const DRAG: u32 = win::APP + 106;
const NATIVE: u32 = win::APP + 107;
const OPEN: usize = 0x4642; // WM_COPYDATA: a path from a second start
/// A new version is about to be put in place: note the tabs and go.
pub const RENEW: u32 = win::APP + 108;
const PEEKED: u32 = win::APP + 109; // w: Box<peek::Arrived>
const TWICE: u32 = win::APP + 110; // w: Box<twice::News>
const SPACE: u32 = win::APP + 111; // w: Box<space::Node>
const TOAST: usize = 31;
const SCANS: usize = 32;

type Answer = (u64, Result<Vec<Item>, String>);
#[derive(Clone, PartialEq, Debug)]
enum Hit { Tab(usize), TabClose(usize), NewTab, AllTabs, Min, Max, Close, Back, Forward, Again, Address, Crumb(PathBuf), Find, FindClear, Side(usize), Head(By), Item(usize), Bar, Card(PathBuf), Sort, View, Details, More, Act(Act), Name, /** Something in what stands in place of the list. */ Over(usize), /** The other folder, and one of its files. */ Beside(Option<usize>), /** Between two columns: the width of this one. */ Edge(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Open, Copy, Cut, Rename, Delete, Restore, Empty, Menu }

struct Tab { place: Place, all: Vec<Rc<Item>>, items: Vec<Rc<Item>>, chosen: HashSet<PathBuf>, at: usize, anchor: usize, scroll: Glide, /** Names of the groups, and how many are in each. */ groups: Vec<(String, usize)>, back: Vec<Place>, forward: Vec<Place>, /** The number of the last question. An older answer is thrown away. */ turn: u64, waits: Option<Instant>, error: Option<String>, find: String, /** What to choose, and whether to name it, once it is there. */ then: Option<(Vec<PathBuf>, bool)>, watch: Option<Watch> }
/// Tells about changes in a folder until it is dropped.
struct Watch(isize);
impl Drop for Watch { fn drop(&mut self) { unsafe { let _ = SetEvent(HANDLE(self.0 as _)); } } }

struct Files {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, tabs: Vec<Tab>, tab: usize, hots: Vec<(Rect, Hit)>, hover: Option<Hit>,
    /** Path, name, sign, and the group it stands in. */ side: Vec<(PathBuf, String, &'static str, u8)>, drives: Vec<Drive>,
    view: See, by: By, down: bool, /** In groups. */ apart: bool, lay: lay::Lay, laid: Option<lay::Key>, /** The ending of a name that is being changed, when it is not shown. */ tail: String, typing: &'static str, address: Field, find: Field, name: Field, naming: Option<PathBuf>,
    /** Where the left button went down, and on what. */ press: Option<((f32, f32), Option<usize>)>, /** The frame that chooses files, in the list. */ frame: Option<((f32, f32), (f32, f32))>, before: HashSet<PathBuf>, bar: Option<f32>,
    drop: Option<PathBuf>, /** Where something was dropped, and which of the names were there before. */ fell: Option<(PathBuf, Vec<bool>)>, cut: Vec<PathBuf>, undo: Vec<Undo>, toast: Option<(String, Instant)>, quick: (String, Instant), pill: Glide, weight: Option<(PathBuf, u64)>, body: Rect, busy: usize, active: bool, /** Its place from before it took the whole screen. */ full: Option<WINDOWPLACEMENT>, /** In place of the list. */ over: Option<over::Over>, /** A second folder beside this one: its tab, and whether it is the left one. */ beside: Option<usize>, right: bool, /** A column that is being made wider, and where that began. */ edge: Option<(usize, f32, f32)>, /** What Space shows. */ peeks: Option<peek::Peek>, /** The list comes in with a small step. */ come: Glide,
}

static TURN: AtomicU64 = AtomicU64::new(0);

pub fn run(path: &str) {
    unsafe { let _ = OleInitialize(None); }
    let path = path.trim_matches('"');
    // One window with tabs. A second start opens one more of them
    let (first, (here, any)) = (crate::first("AntiBloat.Files"), crate::sys::windows::own("AntiBloat.Files"));
    // On another desktop it gets a window of its own. The first one may also be on its way still
    if here.is_some() || !first && !any {
        if let Some(h) = here {
            let b: Vec<u16> = path.encode_utf16().collect();
            let c = COPYDATASTRUCT { dwData: OPEN, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ };
            unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 1000, None); if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } }
            win::focus(h);
        }
        return;
    }
    let Ok((h, _view)) = window(path, 0.0).inspect_err(|e| crate::log(&format!("files: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().window.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(|m| match m.message {
        DRAG => {
            let l = with(m.hwnd, |f| { f.fell = None; f.chosen() }).unwrap_or_default();
            if !l.is_empty() {
                ops::drag(m.hwnd, &l);
                // Dropped in our own window: that can be taken back like everything else. It is done a moment after the button was let go
                if let Some(Some((to, before))) = with(m.hwnd, |f| f.fell.take().inspect(|_| f.busy += 1)) { let h = m.hwnd.0 as isize; std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(700)); let undo = ops::dragged(&l, &to, &before); win::post(HWND(h as _), FINISHED, Box::into_raw(Box::new(Done { undo, ..Default::default() })) as usize, 0); }); }
            }
            true
        }
        NATIVE => { if let Some((l, d)) = with(m.hwnd, |f| (f.chosen(), f.tab().place.dir().map(Path::to_path_buf))) { ops::windows_menu(m.hwnd, &l, d.as_deref(), win::pointer()); } true }
        _ => false,
    });
    unsafe { let _ = RevokeDragDrop(h); }
    shell::forget_all();
    win::forget();
}
/// The window, not shown yet. `scale`: for tests, 0 takes that of the screen.
fn window(path: &str, scale: f32) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Files>>)> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = cfg().window.filter(|_| scale == 0.0).map_or((900.0, 580.0), |w| ((w.0 as f32).max(600.0), (w.1 as f32).max(340.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let mut v = Files::new();
    v.scale = s.scale;
    let style = win::Style { class: "AntiBloat.Files", title: "Files", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = win::open(v, style)?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h); // icons come to this window
        v.colors();
        unsafe {
            // Our own top row instead of the title of Windows. One line of the frame stays, and with it the shadow
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() });
            let t: IDropTarget = ops::Land { me: h.0 as isize, over }.into();
            let _ = RegisterDragDrop(h, &t);
        }
        v.sidebar();
        let old = cfg().tabs.clone();
        if !old.is_empty() { config::change(|c| c.tabs.clear()); }
        for t in &old { v.visit(t); }
        if old.is_empty() || !path.is_empty() { v.visit(path); }
    }
    win::bare(h);
    { let mut v = v.borrow_mut(); v.resize(); v.paint(); }
    Ok((h, v))
}
/// The view of a window, when nobody else holds it.
fn with<T>(h: HWND, f: impl FnOnce(&mut Files) -> T) -> Option<T> { let v = win::find(h)?; let mut v = v.try_borrow_mut().ok()?; Some(f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Files) })) }
/// Something is dragged over the window: the folder it would fall into.
fn over(h: isize, at: Option<POINTL>) -> Option<PathBuf> {
    let h = HWND(h as _);
    with(h, |f| {
        let to = at.and_then(|p| { let mut p = POINT { x: p.x, y: p.y }; unsafe { let _ = ScreenToClient(h, &mut p); } f.fall((p.x as f32 / f.scale, p.y as f32 / f.scale)) });
        // The last folder before the end is the one it fell into. Noted now: what was there already
        if at.is_none() && let Some(d) = f.drop.take() { let before = f.chosen().iter().map(|p| p.file_name().is_some_and(|n| d.join(n).exists())).collect(); f.fell = Some((d, before)); }
        if to != f.drop { f.drop = to.clone(); f.paint(); }
        to
    })?
}

/// What somebody has typed or passed on: a path with variables, a file (then its folder), or nothing. `at` is the folder one is in.
fn place_of(s: &str, at: &Path) -> Place {
    let s = s.trim().trim_matches('"');
    if s.is_empty() || s.eq_ignore_ascii_case("home") { return Place::Home; }
    if s.eq_ignore_ascii_case("recycle bin") || s.eq_ignore_ascii_case("shell:recyclebinfolder") { return Place::Bin; }
    let p = path_of(s, at);
    if p.is_file() { p.parent().map_or(Place::Home, |d| Place::Dir(d.into())) } else { Place::Dir(p) }
}
fn path_of(s: &str, at: &Path) -> PathBuf {
    let mut t = s.trim().trim_matches('"').to_string();
    while let Some(a) = t.find('%') { let Some(b) = t[a + 1..].find('%').map(|b| a + 1 + b) else { break }; let v = std::env::var(&t[a + 1..b]).unwrap_or_default(); if v.is_empty() { break; } t.replace_range(a..=b, &v); }
    // Windows finds a folder with either stroke, but its icons only with this one
    let mut t = t.replace('/', "\\");
    if t.len() == 2 && t.ends_with(':') { t.push('\\'); }
    let p = at.join(t);
    std::path::absolute(&p).unwrap_or(p)
}
/// A program as somebody types it, `cmd` or `code .`: its file, and what comes after the name. Looked for where Windows keeps programs and
/// never in the folder that is open: a cmd.exe among the downloads is not the one that is meant.
fn program(s: &str) -> Option<(PathBuf, String)> {
    let (name, rest) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
    if name.is_empty() || name.contains(['\\', '/', ':', '"']) { return None; }
    let ends = [".com", ".exe", ".bat", ".cmd", ".msc"];
    let names: Vec<String> = if ends.iter().any(|e| name.to_lowercase().ends_with(e)) { vec![name.into()] } else { ends.iter().map(|e| format!("{name}{e}")).collect() };
    // `wt` and others from the Store are links that only `symlink_metadata` can look at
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
            view: See::Details, by: By::Name, down: false, apart: false, lay: Default::default(), laid: None, tail: String::new(), typing: "", address: Field::default(), find: Field::default(), name: Field::only(|c| (!c.is_control() && !r#"\/:*?"<>|"#.contains(c)).then_some(c), 240), naming: None,
            press: None, frame: None, before: HashSet::new(), bar: None, drop: None, fell: None, cut: vec![], undo: vec![], toast: None, quick: (String::new(), Instant::now()), pill: z, weight: None, body: Rect::default(), busy: 0, active: true, full: None, over: None, beside: None, right: false, edge: None, peeks: None, come: Glide::at(1.0),
        }
    }
    fn tab(&self) -> &Tab { &self.tabs[self.tab] }
    fn tab_mut(&mut self) -> &mut Tab { &mut self.tabs[self.tab] }
    fn grid(&self) -> bool { !matches!(self.view, See::Details | See::List) && self.tab().place != Place::Home }
    /// What is chosen, in the order it stands there.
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
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
        self.space_lay();
    }
    /// The usual folders, what the user has pinned, and the drives, which can take a moment.
    fn sidebar(&mut self) {
        self.side = vec![(PathBuf::from("home"), "Home".into(), sign::HOME, 0)];
        self.side.extend(list::usual().into_iter().map(|(p, s, g)| { let n = Place::Dir(p.clone()).title(); (p, n, s, g) }));
        self.side.extend(cfg().places.iter().map(|p| { let p = PathBuf::from(p); let n = Place::Dir(p.clone()).title(); (p, n, sign::PIN, 3) }));
        let me = self.me.0 as isize;
        std::thread::spawn(move || win::post(HWND(me as _), SIDE, Box::into_raw(Box::new(list::drives())) as usize, 0));
    }

    /// The next window is as large as this one was.
    fn remember(&self) { let now = win::size_to_keep(self.me, &self.full, self.scale); if now.is_some() && cfg().window != now { config::change(|c| c.window = now); } }

    // ---- tabs and places
    /// A path in a new tab. If it is a file, that one is chosen in its folder.
    fn visit(&mut self, s: &str) {
        // From the settings: the map of a folder at once
        if let Some(p) = s.strip_prefix("space:").map(PathBuf::from) && p.is_dir() { self.open_tab(Place::Dir(p.clone())); return self.space_begin(p); }
        self.open_tab(place_of(s, Path::new("")));
        let f = path_of(s, Path::new(""));
        if f.is_file() { self.tab_mut().then = Some((vec![f], false)); }
    }
    fn open_tab(&mut self, p: Place) {
        let t = Tab { place: p, all: vec![], items: vec![], chosen: HashSet::new(), at: 0, anchor: 0, scroll: Glide::at(0.0), groups: vec![], back: vec![], forward: vec![], turn: 0, waits: None, error: None, find: String::new(), then: None, watch: None };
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
    /// Another view or order. The folder keeps it, as in File Explorer.
    fn show_as(&mut self, now: list::Shown) {
        let turned = now.0 != self.view;
        (self.view, self.by, self.down, self.apart) = now;
        if let Some(k) = known_as(&self.tab().place) {
            let usual = now == self.usual();
            // Nobody has that many of their own. The file is read often, so it stays small
            config::change(|c| { if usual { c.folders.remove(&k); } else { if c.folders.len() >= 500 { c.folders.pop_first(); } c.folders.insert(k, list::told(now)); } });
        }
        self.arrange();
        if turned { self.tab_mut().scroll.jump(0.0); self.paint(); self.see(); }
        self.paint();
    }
    /// One step larger or smaller, as the wheel does with Ctrl.
    fn zoom(&mut self, by: isize) {
        if self.tab().place == Place::Home { return; }
        let n = list::VIEWS.iter().position(|v| v.0 == self.view).unwrap_or(0) as isize;
        self.show_as((list::VIEWS[(n + by).clamp(0, list::VIEWS.len() as isize - 1) as usize].0, self.by, self.down, self.apart));
    }
    /// The search text belongs to the tab.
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
        // Coming back, the folder one was in is chosen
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
    /// Another place in this tab: nothing of the old one stays.
    fn fresh(&mut self) {
        self.stop_typing();
        let t = self.tab_mut();
        (t.all, t.items, t.groups, t.at, t.anchor, t.scroll, t.error) = (vec![], vec![], vec![], 0, 0, Glide::at(0.0), None);
        t.chosen.clear();
        t.find.clear();
        self.weight = None;
        self.arrive();
        self.load();
        self.paint();
    }
    fn reload(&mut self) { self.load(); }
    /// Reads the place of this tab, on another thread.
    fn load(&mut self) {
        let turn = TURN.fetch_add(1, SeqCst) + 1;
        let me = self.me.0 as isize;
        let watch = match &self.tab().place { Place::Dir(p) => watch(p.clone(), me, turn), _ => None };
        let t = self.tab_mut();
        (t.turn, t.waits, t.watch) = (turn, Some(Instant::now()), watch);
        let place = t.place.clone();
        let (by, down) = (self.by, self.down);
        if let Place::Find(d, q) = &place {
            // Everything knows all names already
            let text = format!("\"{}\" {q}", d.to_string_lossy().trim_end_matches('\\').to_string() + "\\");
            if search::ask(self.me, &text, 1000) { return; }
        }
        std::thread::spawn(move || {
            unsafe { let _ = OleInitialize(None); }
            let post = |m: u32, b: usize| win::post(HWND(me as _), m, b, 0);
            let r = match &place {
                Place::Home => { post(SIDE, Box::into_raw(Box::new(list::drives())) as usize); Ok(vec![]) }
                Place::Bin => Ok(list::bin()),
                Place::Dir(p) => list::read(p).map_err(|e| match e.kind() { std::io::ErrorKind::PermissionDenied => "Windows does not let you look into this folder.".into(), std::io::ErrorKind::NotFound => "This folder is not there any more.".into(), _ => e.to_string() }),
                Place::Find(d, q) => Ok(find(d, q, turn)),
            };
            let r: Result<Vec<Item>, String> = r;
            // In order already when it arrives: with thousands of files that takes a while
            let r = r.map(|mut l| { list::sort(&mut l, by, down); l });
            post(READ, Box::into_raw(Box::new((turn, r) as Answer)) as usize);
        });
    }
    /// Sorts and filters what was read.
    fn arrange(&mut self) {
        self.laid = None;
        // The list that runs sideways has no room for titles
        let (hidden, by, down, apart) = (cfg().on("files_hidden"), self.by, self.down, self.apart && self.view != See::List);
        let q = self.find.trim().to_lowercase();
        let t = self.tab_mut();
        let at = t.items.get(t.at).map(|i| i.path.clone());
        let words: Vec<&str> = q.split(' ').filter(|w| !w.is_empty()).collect();
        let mut l: Vec<Rc<Item>> = t.all.iter().filter(|i| (hidden || !i.hidden) && { let n = i.name.to_lowercase(); words.iter().all(|w| n.contains(w)) }).cloned().collect();
        list::sort(&mut l, by, down);
        t.groups = if apart { list::group(&mut l, by, down) } else { vec![] };
        t.items = l;
        if !t.chosen.is_empty() { let there: HashSet<&Path> = t.items.iter().map(|i| i.path.as_path()).collect(); t.chosen.retain(|p| there.contains(p.as_path())); }
        if let Some(p) = at { t.at = t.items.iter().position(|i| i.path == p).unwrap_or(t.at); }
        t.at = t.at.min(t.items.len().saturating_sub(1));
        t.anchor = t.anchor.min(t.items.len().saturating_sub(1));
    }
    fn arrived(&mut self, (turn, r): Answer) {
        let Some(n) = self.tabs.iter().position(|t| t.turn == turn) else { return };
        let t = &mut self.tabs[n];
        t.waits = None;
        match r { Ok(l) => (t.all, t.error) = (l.into_iter().map(Rc::new).collect(), None), Err(e) => (t.all, t.error) = (vec![], Some(e)) }
        if n != self.tab {
            // The folder beside this one: by name, as nobody has asked for anything else there
            if self.beside == Some(n) { let hidden = cfg().on("files_hidden"); let t = &mut self.tabs[n]; t.items = t.all.iter().filter(|i| hidden || !i.hidden).cloned().collect(); list::sort(&mut t.items, By::Name, false); self.paint(); }
            return;
        }
        if self.tabs[n].items.is_empty() { self.come = Glide::at(0.0); self.come.go(1.0, 190.0); win::animate(self.me); }
        self.arrange();
        // Files that were just made are chosen, and named at once if they are new
        if let Some((l, name)) = self.tab_mut().then.take() {
            let t = self.tab_mut();
            if let Some(at) = t.items.iter().position(|i| l.contains(&i.path)) {
                (t.at, t.anchor) = (at, at);
                t.chosen = l.into_iter().filter(|p| t.items.iter().any(|i| i.path == *p)).collect();
                self.see();
                if name { self.rename(); }
            }
        }
        self.weigh();
        self.paint();
        self.pill();
    }

    // ---- choosing
    fn choose(&mut self, n: usize, ctrl: bool, shift: bool) {
        let t = self.tab_mut();
        let Some(i) = t.items.get(n).map(|i| i.path.clone()) else { return };
        if shift {
            if !ctrl { t.chosen.clear(); }
            for k in t.anchor.min(n)..=t.anchor.max(n) { t.chosen.insert(t.items[k].path.clone()); }
        } else if ctrl { if !t.chosen.remove(&i) { t.chosen.insert(i); } t.anchor = n; } else { t.chosen.clear(); t.chosen.insert(i); t.anchor = n; }
        t.at = n;
        self.weigh();
        self.pill();
    }
    fn none(&mut self) { self.tab_mut().chosen.clear(); self.weight = None; self.pill(); }
    fn all(&mut self) { let t = self.tab_mut(); t.chosen = t.items.iter().map(|i| i.path.clone()).collect(); self.weigh(); self.pill(); self.paint(); }
    fn pill(&mut self) { let on = !self.tab().chosen.is_empty() && !matches!(self.tab().place, Place::Home); self.pill.go(on as i32 as f32, 170.0); win::animate(self.me); }
    /// The size of a folder, if one is chosen and somebody wants to see it.
    fn weigh(&mut self) {
        let l = self.chosen_items();
        let [i] = &l[..] else { return };
        if !i.dir || !cfg().on("files_details") || self.weight.as_ref().is_some_and(|w| w.0 == i.path) { return; }
        static NOW: AtomicU64 = AtomicU64::new(0);
        let (n, p, me) = (NOW.fetch_add(1, SeqCst) + 1, i.path.clone(), self.me.0 as isize);
        self.weight = None;
        std::thread::spawn(move || { let w = list::weigh(&p, &|| NOW.load(SeqCst) == n); if NOW.load(SeqCst) == n { win::post(HWND(me as _), WEIGHED, Box::into_raw(Box::new((p, w))) as usize, 0); } });
    }

    // ---- doing
    fn open(&mut self, p: &Path, new_tab: bool) {
        let to = if p.is_dir() { Some(p.to_path_buf()) } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { list::target(p).filter(|t| t.is_dir()) } else { None };
        match to { Some(d) if new_tab => self.open_tab(Place::Dir(d)), Some(d) => self.go(Place::Dir(d)), None => start(p) }
    }
    fn open_chosen(&mut self, new_tab: bool) {
        if self.tab().place == Place::Bin { return; }
        let l = self.chosen();
        if let [p] = &l[..] { let p = p.clone(); return self.open(&p, new_tab); }
        // Many at once are more likely a mistake than a wish
        for p in l.iter().take(15) { if p.is_dir() { self.open_tab(Place::Dir(p.clone())) } else { start(p) } }
    }
    fn job(&mut self, j: Job) {
        let me = self.me.0 as isize;
        self.busy += 1;
        std::thread::spawn(move || {
            unsafe { let _ = OleInitialize(None); }
            let d = ops::run(&j, HWND(me as _));
            win::post(HWND(me as _), FINISHED, Box::into_raw(Box::new(d)) as usize, 0);
            unsafe { OleUninitialize(); }
        });
        self.paint();
    }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now())); win::timer(self.me, TOAST, 3600); self.paint(); }
    fn copy(&mut self, cut: bool) {
        let l = self.chosen();
        if l.is_empty() || self.tab().place == Place::Bin { return; }
        if ops::put(self.me, &l, cut) { self.cut = if cut { l.clone() } else { vec![] }; self.say(format!("{} {}", if cut { "Ready to move:" } else { "Copied:" }, many(l.len()))); }
    }
    fn paste(&mut self, into: Option<PathBuf>) {
        let Some(to) = into.or_else(|| if let Place::Dir(p) = &self.tab().place { Some(p.clone()) } else { None }) else { return };
        let Some((l, cut)) = ops::get(self.me) else { return };
        if cut { self.cut.clear(); }
        self.job(if cut { Job::Move(l, to) } else { Job::Copy(l, to) });
    }
    fn delete(&mut self, forever: bool) { let l = self.chosen(); if !l.is_empty() { let bin = self.tab().place == Place::Bin; self.job(Job::Delete(l, forever || bin)); } }
    fn make(&mut self, name: &str, folder: bool) {
        let Place::Dir(d) = &self.tab().place else { return };
        if crate::DRY && !(d.starts_with(std::env::temp_dir()) && d.to_string_lossy().contains("antibloat-")) { return; }
        let p = ops::free(&d.join(name));
        let r = if folder { std::fs::create_dir(&p) } else { std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map(|_| ()) };
        match r { Ok(()) => { self.undo.push(Undo::Made(vec![p.clone()])); self.tab_mut().then = Some((vec![p], true)); self.reload(); } Err(e) => self.say(if e.kind() == std::io::ErrorKind::PermissionDenied { "Windows does not let you write into this folder".into() } else { e.to_string() }) }
    }
    /// The name in the list becomes a field.
    fn rename(&mut self) {
        if self.tab().place == Place::Bin { return; }
        let l = self.chosen_items();
        let [i] = &l[..] else { return };
        // The ending of a shortcut is not shown, and stays
        let shown = i.shown(true).to_string();
        self.tail = i.name[shown.len()..].to_string();
        self.name.put(&shown);
        // Marked without the ending, as that rarely changes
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
    fn line(&mut self) -> &mut Field { match self.typing { "address" => &mut self.address, "name" => &mut self.name, t if t.starts_with("many") => match &mut self.over { Some(over::Over::Many(m)) => &mut m.fields[t.as_bytes()[4] as usize - 48], _ => &mut self.find }, _ => &mut self.find } }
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
    /// The folder one is in. Home and the bin are none, there it is the one of the user.
    fn here(&self) -> PathBuf { match &self.tab().place { Place::Dir(p) | Place::Find(p, _) => p.clone(), _ => list::known(&windows::Win32::UI::Shell::FOLDERID_Profile).unwrap_or_default() } }
    /// Enter in a field.
    fn entered(&mut self) {
        match self.typing {
            "address" => {
                let at = self.here();
                let p = place_of(&self.address, &at);
                if let Place::Dir(d) = &p && !d.is_dir() {
                    let Some((exe, args)) = program(&self.address) else { return self.say("There is no such folder or program") };
                    self.write_in("");
                    self.paint();
                    // Alone it would begin in the folder of its own settings
                    return if args.is_empty() && exe.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("wt")) { terminal(&at) } else { sys::start_in(&exe.to_string_lossy(), &args, Some(&at)) };
                }
                let file = path_of(&self.address, &at);
                self.write_in("");
                self.go(p);
                if file.is_file() { self.tab_mut().then = Some((vec![file], false)); }
                self.paint();
            }
            "name" => self.renamed(),
            "find" => {
                let q = self.find.trim().to_string();
                let d = self.here();
                if q.chars().count() > 1 { self.go(Place::Find(d, q)); }
            }
            _ => {}
        }
    }
    fn undo(&mut self) { match self.undo.pop() { Some(u) => { self.job(Job::Undo(u)); self.say("Undone"); } None => self.say("Nothing to undo") } }
    fn set(&mut self, key: &'static str, v: &str) { config::change(|c| c.set(key, v)); self.arrange(); self.paint(); }
    fn sort_by(&mut self, by: By) { let down = if self.by == by { !self.down } else { matches!(by, By::Time | By::Size) }; self.show_as((self.view, by, down, self.apart)); }

    /// The whole screen, over everything, and back to where it was.
    fn whole_screen(&mut self) { win::whole(self.me, &mut self.full); }
    fn act(&mut self, h: Hit, new_tab: bool) {
        match h {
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
            Hit::Sort => self.menu_sort(), Hit::More => self.menu_place(),
            Hit::View => self.menu_view(),
            Hit::Details => { let v = if cfg().on("files_details") { "off" } else { "on" }; self.set("files_details", v); self.weigh(); }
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

    // ---- menus
    /// An entry that does something with the window. It is not held while the menu is open.
    fn entry(&self, s: &'static str, text: &str, f: impl FnOnce(&mut Files) + 'static) -> Entry { let h = self.me.0 as isize; item(s, text, move || { with(HWND(h as _), f); }) }
    /// A new file gets its ending with its name, so it can be of any kind.
    fn entries_new(&self) -> [Entry; 2] { [self.entry("\u{E8F4}", "New folder", |f| f.make("New folder", true)), self.entry("\u{E8A5}", "New file", |f| f.make("New file.txt", false))] }
    fn menu_view(&self) {
        // The largest on top, as in File Explorer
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
    /// On a free place of the folder.
    fn menu_place(&self) {
        let place = self.tab().place.clone();
        if place == Place::Bin { return menu::show(vec![self.entry(sign::BIN, "Empty the bin", |f| f.job(Job::Empty))], win::pointer(), false); }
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
            l.push(self.entry("\u{E9F9}", "What takes space here", move |f| f.space_begin(p)));
            let p = d.clone();
            l.push(self.entry("\u{E8C8}", "What is there twice", move |f| f.twice_begin(p)));
            l.push(self.entry(if self.beside.is_some() { sign::CHECK } else { "\u{E89F}" }, "Two folders side by side", |f| f.side_by_side()));
            let p = d.clone();
            l.push(item(sign::OPEN, "Open in File Explorer", move || sys::start("explorer.exe", &format!("\"{}\"", p.display()))));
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
    /// For what is chosen.
    fn menu_items(&self) {
        let l = self.chosen_items();
        let Some(first) = l.first().cloned() else { return };
        if self.tab().place == Place::Bin { return menu::show(vec![self.entry("\u{E7A7}", "Restore", |f| f.act(Hit::Act(Act::Restore), false)), self.entry(sign::BIN, "Delete permanently", |f| f.delete(true))], win::pointer(), false); }
        let one = l.len() == 1;
        let mut m = vec![self.entry(sign::OPEN, "Open", |f| f.open_chosen(false))];
        if one && first.dir { m.push(self.entry(sign::APPS, "Open in a new tab", |f| { f.open_chosen(true); f.paint(); })); }
        if one && !first.dir { let p = first.path.clone(); m.push(item("\u{E7AC}", "Open with", move || sys::start("rundll32.exe", &format!("shell32.dll,OpenAs_RunDLL {}", p.display())))); }
        if one && !first.dir && crate::notepad::known(&first.path) { let p = first.path.clone(); m.push(item("\u{E70F}", "Edit in Notepad", move || crate::notepad::start(&p))); }
        if matches!(self.tab().place, Place::Find(..)) || self.tab().place == Place::Home { let p = first.path.clone(); m.push(self.entry(sign::FOLDER, "Open file location", move |f| if let Some(d) = p.parent() { f.go(Place::Dir(d.into())); f.tab_mut().then = Some((vec![p], false)); })); }
        m.extend([line(), self.entry("\u{E8C6}", "Cut", |f| f.copy(true)), self.entry("\u{E8C8}", "Copy", |f| f.copy(false))]);
        if one && first.dir && ops::has() { let p = first.path.clone(); m.push(self.entry("\u{E77F}", "Paste into folder", move |f| f.paste(Some(p)))); }
        if one && (first.dir || crate::viewer::kind(&first.path) == Some(crate::viewer::Kind::Picture)) { let p = first.path.to_string_lossy().to_string(); if cfg().get("w_photo") == p { m.push(self.entry("\u{E91B}", "Take it off the wallpaper", |f| f.set("w_photo", ""))); } else if p.chars().count() <= 260 { m.push(self.entry("\u{E91B}", if first.dir { "Show its photos on the wallpaper" } else { "Show it on the wallpaper" }, move |f| f.set("w_photo", &p))); } }
        m.push(self.entry("\u{E71B}", "Copy path", |f| { let t = f.chosen().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join("\r\n"); crate::ui::field::copy(f.me, &t); f.say("Path copied"); }));
        m.push(line());
        if one { m.push(self.entry("\u{E8AC}", "Rename", |f| f.rename())); } else if matches!(self.tab().place, Place::Dir(_)) { m.push(self.entry("\u{E8AC}", "Rename all of them", |f| f.many_begin())); }
        if self.beside_dir().is_some() { m.push(self.entry("\u{E8C8}", "Copy to the other side", |f| f.across(false))); m.push(self.entry("\u{E8C6}", "Move to the other side", |f| f.across(true))); }
        m.push(self.entry(sign::BIN, "Delete", |f| f.delete(false)));
        m.push(line());
        // A long list leaves no free place to click on
        if matches!(self.tab().place, Place::Dir(_)) { m.extend(self.entries_new()); m.push(line()); }
        if one && first.dir && cfg().on("dock") { let id = format!("dir:{}", first.path.display()); let on = cfg().pins.iter().flatten().any(|p| *p == id); m.push(self.entry("\u{E90E}", if on { "Take it out of the dock" } else { "Put it in the dock" }, move |_| { config::change(|c| { let p = c.pins.get_or_insert_default(); p.retain(|x| *x != id); if !on { p.push(id); } }); win::post(win::hub(), crate::shell::RELOAD, 0, 0); })); }
        if one && first.dir { let p = first.path.clone(); m.push(self.entry("\u{E9F9}", "What takes space", move |f| f.space_begin(p))); if cfg().on("files_colors") { let p = first.path.clone(); m.push(self.entry("\u{E790}", "Colour", move |f| f.menu_colors(p))); } }
        if one && first.dir { m.push(self.pin_entry(&first.path)); let p = first.path.clone(); m.push(item("\u{E756}", "Terminal here", move || terminal(&p))); }
        if one && matches!(first.ext().as_str(), "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "iso") { let p = first.path.clone(); m.push(self.entry("\u{F012}", "Extract", move |f| f.job(Job::Unzip(p)))); }
        let paths = self.chosen();
        let zip = first.path.parent().map(|d| ops::free(&d.join(format!("{}.zip", if one { first.path.file_stem() } else { d.file_name() }.map_or("Archive".into(), |n| n.to_string_lossy().to_string())))));
        if let Some(z) = zip { m.push(self.entry("\u{F012}", "Compress to ZIP", move |f| f.job(Job::Zip(paths, z)))); }
        let paths = self.chosen();
        m.push(self.entry("\u{E946}", "Properties", move |f| ops::properties(f.me, &paths)));
        m.push(self.entry("\u{E712}", "More options", |f| win::post(f.me, NATIVE, 0, 0)));
        menu::show(m, win::pointer(), false);
    }

    // ---- mouse
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1.clone()) }
    /// The folder that something falls into here.
    fn fall(&self, at: (f32, f32)) -> Option<PathBuf> {
        let here = if let Place::Dir(p) = &self.tab().place { Some(p.clone()) } else { None };
        if self.over.is_some() { return None; }
        match self.hit(at) {
            Some(Hit::Beside(n)) => n.and_then(|n| self.tabs[self.beside?].items.get(n).filter(|i| i.dir).map(|i| i.path.clone())).or_else(|| self.beside_dir()),
            Some(Hit::Item(n)) => self.tab().items.get(n).filter(|i| i.dir).map(|i| i.path.clone()).or(here),
            Some(Hit::Side(n)) => self.side_place(n).and_then(|p| if let Place::Dir(d) = p { Some(d) } else { None }),
            Some(Hit::Crumb(p) | Hit::Card(p)) => Some(p).filter(|p| p.is_dir()),
            Some(Hit::Tab(n)) => if let Place::Dir(p) = &self.tabs[n].place { Some(p.clone()) } else { None },
            _ => here.filter(|_| self.body.has(at)),
        }
    }
    fn pull_frame(&mut self, at: (f32, f32)) {
        let Some((from, _)) = self.frame else { return };
        self.fit();
        let (ox, oy) = self.off();
        let to = (at.0 + ox, at.1 + oy);
        self.frame = Some((from, to));
        let r = rect(from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs(), (from.1 - to.1).abs());
        let l: Vec<PathBuf> = (0..self.tab().items.len()).filter(|n| { let p = self.place(*n); let p = if self.grid() { p.inset(8.0) } else { p }; p.x < r.right() && p.right() > r.x && p.y < r.bottom() && p.bottom() > r.y }).map(|n| self.tab().items[n].path.clone()).collect();
        let mut c = self.before.clone();
        c.extend(l);
        self.tab_mut().chosen = c;
        // Beyond the edge the list goes along
        let (p, from, end) = if self.lay.side { (at.0, self.body.x, self.body.right()) } else { (at.1, self.body.y, self.body.bottom()) };
        if p < from { self.scroll_to(self.tab().scroll.to - 40.0, 90.0) } else if p > end { self.scroll_to(self.tab().scroll.to + 40.0, 90.0) }
        self.pill();
        self.paint();
    }
    fn button_down(&mut self, at: (f32, f32), double: bool) {
        let hit = self.hit(at);
        if let Some(Hit::Edge(n)) = hit { if double { config::change(|c| c.columns = None); return self.paint(); } self.edge = Some((n, at.0, self.columns()[n])); unsafe { SetCapture(self.me); } return; }
        let field = match &hit { Some(Hit::Over(n)) if matches!(self.over, Some(over::Over::Many(_))) && (20..23).contains(n) => many::FIELDS[*n - 20], Some(Hit::Find) => "find", Some(Hit::Name) => "name", Some(Hit::Address) if self.typing == "address" => "address", _ => "" };
        if !field.is_empty() { if self.typing != field { if self.typing == "name" { self.renamed(); } self.write_in(field); } self.line().down(at.0, double); unsafe { SetCapture(self.me); } return self.paint(); }
        if self.typing == "name" { self.renamed(); } else if !self.typing.is_empty() && hit != Some(Hit::FindClear) { self.write_in(""); }
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        match hit {
            Some(Hit::Item(n)) => {
                if double { return self.open_chosen(false); }
                let inside = self.tab().items.get(n).is_some_and(|i| self.tab().chosen.contains(&i.path));
                // One of several that are chosen: they stay, maybe they are going to be dragged. The rest is let go with the button
                if !inside || ctrl || shift { self.choose(n, ctrl, shift); }
                self.press = Some((at, Some(n)));
                unsafe { SetCapture(self.me); }
            }
            Some(Hit::Bar) => { self.bar = Some(if self.lay.side { at.0 } else { at.1 }); unsafe { SetCapture(self.me); } }
            None if self.body.has(at) && self.tab().place != Place::Home => {
                self.before = if ctrl || shift { self.tab().chosen.clone() } else { HashSet::new() };
                if !ctrl && !shift { self.none(); }
                self.press = Some((at, None));
                unsafe { SetCapture(self.me); }
            }
            _ => self.press = Some((at, None)),
        }
    }
    fn moved(&mut self, at: (f32, f32)) {
        if self.line().dragging() { self.line().drag(at.0); return self.paint(); }
        if let Some((n, from, was)) = self.edge { let mut l = self.columns(); l[n] = (was + from - at.0).clamp(50.0, 320.0); config::wear({ let mut c = (*cfg()).clone(); c.columns = Some(l.map(|v| v as u32)); c }); return self.paint(); }
        if let Some(was) = self.bar { let (all, room) = self.span(); let p = if self.lay.side { at.0 } else { at.1 }; let s = (self.tab().scroll.to + (p - was) * all / room).clamp(0.0, (all - room).max(0.0)); self.bar = Some(p); self.tab_mut().scroll.jump(s); return self.paint(); }
        if let Some((from, what)) = self.press && win::pressed() {
            let far = (at.0 - from.0).hypot(at.1 - from.1) > 5.0;
            match what {
                Some(_) if far && self.tab().place != Place::Bin => { self.press = None; unsafe { let _ = ReleaseCapture(); } return win::post(self.me, DRAG, 0, 0); }
                None if self.frame.is_some() => return self.pull_frame(at),
                None if far && self.body.has(from) && self.hit(from).is_none() => { let (ox, oy) = self.off(); self.frame = Some(((from.0 + ox, from.1 + oy), (at.0 + ox, at.1 + oy))); return self.pull_frame(at); }
                _ => {}
            }
        }
        let h = self.hit(at);
        if h != self.hover { self.hover = h; self.paint(); }
        win::tell_when_left(self.me);
    }
    fn button_up(&mut self, at: (f32, f32)) {
        unsafe { let _ = ReleaseCapture(); }
        if self.line().dragging() { return self.line().up(); }
        if self.edge.take().is_some() { let l = cfg().columns; config::change(|c| c.columns = l); return self.paint(); }
        if self.bar.take().is_some() || self.frame.take().is_some() { self.press = None; self.weigh(); return self.paint(); }
        let Some((from, what)) = self.press.take() else { return };
        let hit = self.hit(at);
        if hit != self.hit(from) { return; }
        match hit {
            Some(Hit::Item(n)) if what == Some(n) => { if !win::held(VK_CONTROL) && !win::held(VK_SHIFT) { self.choose(n, false, false); } self.paint(); }
            Some(h) => self.act(h, win::held(VK_CONTROL)),
            None => {}
        }
    }

    // ---- two folders side by side
    /// The folder on the other side, if it is one.
    fn beside_dir(&self) -> Option<PathBuf> { match &self.tabs.get(self.beside?)?.place { Place::Dir(p) => Some(p.clone()), _ => None } }
    fn load_beside(&mut self) { if let Some(b) = self.beside { let was = std::mem::replace(&mut self.tab, b); self.load(); self.tab = was; } }
    fn side_by_side(&mut self) {
        if self.beside.take().is_none() {
            // The tab beside this one, or the same folder once more
            let n = if self.tabs.len() > 1 { if self.tab + 1 < self.tabs.len() { self.tab + 1 } else { self.tab - 1 } } else { let (p, was) = (self.tab().place.clone(), self.tab); self.open_tab(p); self.show_tab(was); was + 1 };
            (self.beside, self.right) = (Some(n), n < self.tab);
            self.load_beside();
        }
        self.arrange();
        self.paint();
    }
    /// What is chosen goes to the other side.
    fn across(&mut self, moves: bool) {
        let (l, Some(to)) = (self.chosen(), self.beside_dir()) else { return };
        if l.is_empty() || self.tab().place == Place::Bin { return self.say("Choose something first"); }
        if self.tab().place.dir() == Some(&to) { return self.say("Both sides show the same folder"); }
        self.job(if moves { Job::Move(l, to) } else { Job::Copy(l, to) });
    }
    fn beside_scroll(&mut self, by: f32) { let Some(r) = self.beside_room() else { return }; if let Some(t) = self.beside.and_then(|b| self.tabs.get_mut(b)) { let most = (t.items.len() as f32 * paint::row() - r.h + 40.0).max(0.0); let to = (t.scroll.to - by * 3.0 * paint::row()).clamp(0.0, most); t.scroll.jump(to); } self.paint(); }
    fn pointer(&self) -> (f32, f32) { let mut p = win::pointer(); unsafe { let _ = ScreenToClient(self.me, &mut p); } (p.x as f32 / self.scale, p.y as f32 / self.scale) }
    /// Widths of size, type and date.
    fn columns(&self) -> [f32; 3] { cfg().columns.map_or([70.0, 122.0, 124.0], |l| l.map(|v| v as f32)) }
    fn menu_colors(&mut self, p: PathBuf) {
        let now = tint::of(&p);
        let mut l: Vec<Entry> = tint::COLORS.iter().enumerate().map(|(n, c)| { let p = p.clone(); let px = (16.0 * self.scale).round() as u32; let i = tint::picture(n, px); Entry { image: Some(Rc::new(Image::new(i.w, i.h, i.data))), ..self.entry("", c.0, move |f| f.tint(&p, Some(n))) } }).collect();
        if now.is_some() { l.push(line()); l.push(self.entry("\u{E7A7}", "As usual", move |f| f.tint(&p, None))); }
        menu::show(l, win::pointer(), false);
    }
    fn tint(&mut self, p: &Path, n: Option<usize>) { match tint::set(p, n) { Ok(()) => self.reload(), Err(e) => self.say(e) } }

    // ---- keys
    fn key(&mut self, k: VIRTUAL_KEY, alt: bool) -> bool {
        let (ctrl, shift) = (win::held(VK_CONTROL) && !alt, win::held(VK_SHIFT));
        if self.over.is_some() && !alt && !ctrl && self.over_key(k) { return true; }
        if !self.typing.is_empty() && !alt {
            match k {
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
            // The keys File Explorer has for its views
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
            VK_ESCAPE => { self.cut.clear(); self.none(); self.paint(); }
            VK_DOWN | VK_UP | VK_LEFT | VK_RIGHT => { let (x, y) = match k { VK_DOWN => (0, 1), VK_UP => (0, -1), VK_LEFT => (-1, 0), _ => (1, 0) }; let by = self.beside(x, y) - self.tab().at as isize; if by != 0 || self.tab().chosen.is_empty() { go(self, if by == 0 { 1 } else { by }) } }
            VK_HOME => go(self, -(n as isize) - 1), VK_END => go(self, n as isize + 1), VK_NEXT => go(self, page), VK_PRIOR => go(self, -page),
            VK_APPS => if self.tab().chosen.is_empty() { self.menu_place() } else { self.menu_items() },
            VK_F10 if shift => if self.tab().chosen.is_empty() { self.menu_place() } else { self.menu_items() },
            _ => return false,
        }
        true
    }
    /// Typing a name goes to the file that begins like that.
    fn jump(&mut self, c: char) {
        if self.quick.1.elapsed().as_millis() > 900 { self.quick.0.clear(); }
        self.quick.1 = Instant::now();
        self.quick.0.extend(c.to_lowercase());
        let q = self.quick.0.clone();
        let t = self.tab();
        // The same letter again goes on to the next one
        let again = q.chars().all(|x| q.starts_with(x));
        let from = if again { t.at + 1 } else { t.at };
        let q = if again { q.chars().take(1).collect() } else { q };
        let n = t.items.len();
        if let Some(k) = (0..n).map(|k| (from + k) % n).find(|k| t.items[*k].name.to_lowercase().starts_with(&q)) { self.choose(k, false, false); self.see(); self.paint(); }
    }
    fn copied(&mut self, l: LPARAM) -> Option<LRESULT> {
        let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
        if c.dwData == OPEN {
            let s = if c.lpData.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) }) };
            if !s.is_empty() || self.tab().place != Place::Home { self.visit(&s); self.paint(); }
            return Some(LRESULT(1));
        }
        if c.dwData != search::ANSWER { return None; }
        // The answer of Everything has no number of its own, so it belongs to the question that is open
        let hits = search::answer(c);
        let (turn, me) = (self.tab().turn, self.me.0 as isize);
        std::thread::spawn(move || { let l: Vec<Item> = hits.iter().filter_map(|h| list::one(Path::new(&h.1))).collect(); win::post(HWND(me as _), READ, Box::into_raw(Box::new((turn, Ok(l)) as Answer)) as usize, 0); });
        Some(LRESULT(1))
    }
}


/// Pictures, videos and music open in our own viewer, text in our Notepad, everything else in the app Windows uses for it.
fn start(p: &Path) { if cfg().on("files_viewer") && crate::viewer::kind(p).is_some() { sys::ourselves(&format!("--view \"{}\"", p.display())) } else if cfg().on("notepad") && crate::notepad::mine(p) { crate::notepad::start(p) } else { sys::start(&p.to_string_lossy(), "") } }
/// The files of a folder, in the order in which it is shown here.
pub fn in_order(d: &Path) -> Vec<PathBuf> {
    let p = Place::Dir(d.into());
    let (_, by, down, apart) = known_as(&p).and_then(|k| cfg().folders.get(&k).and_then(|s| list::heard(s))).unwrap_or_else(|| list::usually(&p, See::Details));
    let mut l: Vec<Rc<Item>> = list::read(d).unwrap_or_default().into_iter().filter(|i| !i.dir && (!i.hidden || cfg().on("files_hidden"))).map(Rc::new).collect();
    list::sort(&mut l, by, down);
    if apart { list::group(&mut l, by, down); }
    l.iter().map(|i| i.path.clone()).collect()
}
/// Under which name the way a place is shown is kept. Home has only one.
fn known_as(p: &Place) -> Option<String> { match p { Place::Home => None, Place::Bin => Some("bin".into()), Place::Find(..) => Some("search".into()), Place::Dir(d) => Some(d.to_string_lossy().trim_end_matches('\\').to_lowercase()) } }
fn many(n: usize) -> String { if n == 1 { "1 item".into() } else { format!("{n} items") } }
/// The terminal of Windows 11, or the old window if it is not there.
fn terminal(d: &Path) {
    let wt = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Microsoft\WindowsApps\wt.exe"));
    // A path that ends with \ would swallow the mark after it
    let p = format!("\"{}\"", d.display().to_string().trim_end_matches('\\').to_string() + if d.parent().is_none() { "\\." } else { "" });
    match wt.filter(|w| std::fs::symlink_metadata(w).is_ok()) { Some(w) => sys::start(&w.to_string_lossy(), &format!("-d {p}")), None => sys::start("cmd.exe", &format!("/k cd /d {p}")) }
}
/// Everything below a folder whose name has all the words. For a PC without Everything.
fn find(d: &Path, q: &str, turn: u64) -> Vec<Item> {
    let words: Vec<String> = q.to_lowercase().split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    let (mut l, mut todo) = (vec![], std::collections::VecDeque::from([d.to_path_buf()]));
    let since = Instant::now();
    while let Some(d) = todo.pop_front() {
        if TURN.load(SeqCst) != turn || l.len() >= 1000 || since.elapsed().as_secs() > 20 { break; }
        for mut i in list::read(&d).unwrap_or_default() {
            let n = i.name.to_lowercase();
            if i.dir && !i.path.is_symlink() { todo.push_back(i.path.clone()); }
            if words.iter().all(|w| n.contains(w)) { i.from = d.to_string_lossy().to_string(); l.push(i); }
        }
    }
    l
}
/// Windows tells when something in the folder changes. Several changes in a row count as one.
fn watch(d: PathBuf, me: isize, turn: u64) -> Option<Watch> {
    unsafe {
        let end = CreateEventW(None, true, false, None).ok()?.0 as isize;
        std::thread::spawn(move || {
            if let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(d.as_path()), false, FILE_NOTIFY_CHANGE(FILE_NOTIFY_CHANGE_FILE_NAME.0 | FILE_NOTIFY_CHANGE_DIR_NAME.0 | FILE_NOTIFY_CHANGE_SIZE.0 | FILE_NOTIFY_CHANGE_LAST_WRITE.0 | FILE_NOTIFY_CHANGE_ATTRIBUTES.0)) {
                while WaitForMultipleObjects(&[HANDLE(end as _), h], false, INFINITE).0 == 1 {
                    if WaitForSingleObject(HANDLE(end as _), 220) == WAIT_OBJECT_0 { break; }
                    win::post(HWND(me as _), CHANGED, turn as usize, 0);
                    if FindNextChangeNotification(h).is_err() { break; }
                }
                let _ = FindCloseChangeNotification(h);
            }
            let _ = CloseHandle(HANDLE(end as _));
        });
        Some(Watch(end))
    }
}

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
                // Windows 11 shows its layouts over a button that says it is the one for the largest size
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < paint::TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max, false),
            WM_SIZE => { if w.0 as u32 != SIZE_MINIMIZED { self.resize(); self.paint(); let s = self.tab().scroll.to; self.scroll_to(s, 0.0); } }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (600.0 * self.scale) as i32, y: (340.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if self.active { config::reload(); self.colors(); }
                if !self.tabs.is_empty() { self.paint(); } return None; }
            WM_SETTINGCHANGE => { config::reload(); self.colors(); self.paint(); return None; }
            shell::RELOAD => { config::reload(); self.colors(); self.arrange(); self.paint(); }
            RENEW => {
                let l = self.tabs.iter().map(|t| match &t.place { Place::Dir(p) | Place::Find(p, _) => p.to_string_lossy().to_string(), Place::Bin => "recycle bin".into(), Place::Home => "home".into() }).collect();
                config::change(|c| c.tabs = l);
                win::post(self.me, WM_CLOSE, 0, 0);
            }
            WM_DEVICECHANGE => { self.sidebar(); return None; }
            WM_TIMER => match w.0 { BLINK => if self.typing.is_empty() { Field::beat(self.me, false) } else { self.paint() }, SCANS => if matches!(&self.over, Some(over::Over::Space(s)) if s.root.is_none()) { self.paint() } else { win::stop(self.me, SCANS) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } _ => return None },
            READ => { let a = *unsafe { Box::from_raw(w.0 as *mut Answer) }; self.arrived(a); }
            CHANGED if self.beside.is_some_and(|b| self.tabs[b].turn == w.0 as u64) => self.load_beside(),
            CHANGED => if self.tab().turn == w.0 as u64 && self.naming.is_none() { self.reload(); },
            PEEKED => { let a = *unsafe { Box::from_raw(w.0 as *mut peek::Arrived) }; self.peeked(a); }
            SIDE => { let d = *unsafe { Box::from_raw(w.0 as *mut Vec<Drive>) }; if d != self.drives { self.drives = d; self.paint(); } }
            WEIGHED => { self.weight = Some(*unsafe { Box::from_raw(w.0 as *mut (PathBuf, u64)) }); self.paint(); }
            FINISHED => {
                let d = *unsafe { Box::from_raw(w.0 as *mut Done) };
                self.busy = self.busy.saturating_sub(1);
                if let Some(u) = d.undo { self.undo.push(u); }
                if !d.new.is_empty() { self.tab_mut().then = Some((d.new, false)); }
                if let Some(e) = d.error { let here = self.tab().place.dir().is_some_and(ops::guarded); self.say(if here { "Windows Security blocked this. Allow AntiBloat under Ransomware protection.".to_string() } else { e }); }
                self.reload();
                self.load_beside();
            }
            TWICE => { let n = *unsafe { Box::from_raw(w.0 as *mut twice::News) }; self.twice_news(n); }
            SPACE => { let n = *unsafe { Box::from_raw(w.0 as *mut space::Node) }; self.space_done(n); }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_COPYDATA => return self.copied(l),
            WM_MOUSEMOVE => self.moved(at),
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN | WM_RBUTTONUP | WM_LBUTTONDBLCLK if self.peeks.is_some() => self.peek(false),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.button_down(at, m == WM_LBUTTONDBLCLK),
            WM_LBUTTONUP => self.button_up(at),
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
            // Over the tabs it goes from one to the next
            WM_MOUSEWHEEL if self.pointer().1 < paint::TOP => { let to = self.tab as isize - win::wheel(w).signum() as isize; if to >= 0 { self.show_tab(to as usize); self.paint(); } }
            WM_MOUSEWHEEL if self.over.is_some() => self.over_wheel(win::wheel(w)),
            WM_MOUSEWHEEL if self.beside_room().is_some_and(|r| r.has(self.pointer())) => self.beside_scroll(win::wheel(w)),
            // The two buttons at the thumb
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
            WM_DESTROY => { self.remember(); unsafe { PostQuitMessage(0); } }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Find | Hit::Name) => IDC_IBEAM, Some(Hit::Address) => IDC_IBEAM, Some(Hit::Edge(_)) => IDC_SIZEWE, Some(Hit::Over(n)) if matches!(self.over, Some(over::Over::Many(_))) && (20..23).contains(&n) => IDC_IBEAM, None | Some(Hit::Item(_) | Hit::Bar | Hit::Tab(_) | Hit::Beside(_)) => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.pill.moving() || self.come.moving() || self.tabs.get(self.tab).is_some_and(|t| t.scroll.moving()) }
}
impl Files {
    fn menu_side(&self, n: usize) {
        let Some(p) = self.side_place(n) else { return };
        let q = p.clone();
        let mut l = vec![self.entry(sign::APPS, "Open in a new tab", move |f| { f.open_tab(q); f.paint(); })];
        if p == Place::Bin { l.push(self.entry(sign::BIN, "Empty the bin", |f| f.job(Job::Empty))); }
        if let Place::Dir(d) = &p { let q = d.clone(); l.push(self.entry("\u{E9F9}", "What takes space", move |f| f.space_begin(q))); if cfg().places.iter().any(|x| Path::new(x) == d) { l.push(self.pin_entry(d)); } let d = d.clone(); l.push(self.entry("\u{E946}", "Properties", move |f| ops::properties(f.me, &[d]))); }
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
    #[test]
    fn typed_programs() {
        let cmd = PathBuf::from(std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let same = |s: &str, args: &str| program(s).is_some_and(|(p, a)| p.to_string_lossy().eq_ignore_ascii_case(&cmd.to_string_lossy()) && a == args);
        assert!(same("cmd", "") && same(" CMD ", "") && same("cmd.exe", "") && same("cmd /k  dir \"a b\"", "/k  dir \"a b\""), "{:?}", program("cmd"));
        assert!(program("powershell").is_some() && program("notepad notes.txt").is_some_and(|p| p.1 == "notes.txt"));
        for s in ["", "no such program", r"C:\No such folder", "..\\cmd", "https://example.com"] { assert_eq!(program(s), None, "{s}"); }
    }
    /// Typed into the window: a program starts and one stays where one is, a folder is gone into, and for the rest there is a word.
    #[test]
    fn address_with_a_program() {
        crate::monkey::apart("address");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("antibloat-address-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Inner folder")).unwrap();
        // Not the one that is meant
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
    /// What is started that way is in the folder. With a program that has no window.
    #[test]
    #[ignore = "starts a program"]
    fn starts_in_the_folder() {
        let d = std::env::temp_dir().join(format!("antibloat in {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("where.vbs"), "Set f = CreateObject(\"Scripting.FileSystemObject\")\nf.CreateTextFile(\"where.txt\").Write CreateObject(\"WScript.Shell\").CurrentDirectory").unwrap();
        let (exe, args) = program("wscript where.vbs").unwrap();
        sys::start_now(&exe.to_string_lossy(), &args, Some(&d), false);
        for _ in 0..100 { if std::fs::read(d.join("where.txt")).is_ok_and(|t| !t.is_empty()) { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        assert_eq!(PathBuf::from(std::fs::read_to_string(d.join("where.txt")).unwrap()), std::path::absolute(&d).unwrap());
        // It holds the folder until it is over
        for _ in 0..100 { if std::fs::remove_dir_all(&d).is_ok() { return; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        panic!("{} is still there", d.display());
    }
    /// Waits for the answers of the other threads.
    fn pump(ms: u64) { let t = Instant::now(); while t.elapsed().as_millis() < ms as u128 { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } std::thread::sleep(std::time::Duration::from_millis(5)); } }
    /// The tools of Files on files that were made for this: many names at once, two folders, doubles, the map, colours, columns.
    #[test]
    fn tools_at_work() {
        unsafe { let _ = OleInitialize(None); }
        for (k, v) in [("design", "linux"), ("theme", std::env::var("AB_THEME").as_deref().unwrap_or("dark")), ("files_view", "list"), ("files_colors", "on")] { config::set_for_test(k, v); }
        let d = std::env::temp_dir().join(format!("antibloat-tools-{}", std::process::id()));
        let (a, b) = (d.join("Photos"), d.join("Backup"));
        for p in [&a.join("Alps"), &b] { std::fs::create_dir_all(p).unwrap(); }
        for (n, s) in [("IMG_1.jpg", 900_000), ("IMG_2.jpg", 1_400_000), ("IMG_3.jpg", 700_000), ("notes.txt", 3_000), ("clip.mp4", 6_000_000), ("song.mp3", 2_500_000), ("Alps/IMG_9.jpg", 2_000_000), ("Alps/map.pdf", 800_000)] { std::fs::write(a.join(n), vec![s as u8; s]).unwrap(); }
        std::fs::copy(a.join("IMG_1.jpg"), b.join("IMG_1 copy.jpg")).unwrap();
        let style = win::Style { class: "AntiBloat.FilesTest", title: "", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 980, bottom: 620 }, owner: None };
        let (h, v) = win::open(Files::new(), style).unwrap();
        { let mut f = v.borrow_mut(); f.me = h; sh(|s| s.hub = h); f.resize(); f.scale = 1.0; f.sidebar(); f.open_tab(Place::Dir(a.clone())); }
        let until = |what: &str, ok: &dyn Fn(&Files) -> bool| { for _ in 0..200 { if ok(&v.borrow()) { return; } pump(25); } panic!("never: {what}") };
        let key = |k: VIRTUAL_KEY| { v.borrow_mut().message(WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)); };
        let shot = |n: &str| { let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("files-{n}.bmp")); };
        let names = |p: &Path| { let mut l: Vec<String> = std::fs::read_dir(p).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(); l.sort(); l };
        until("the folder", &|f| f.tab().items.len() == 7);
        // Many at once, also into each other's names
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
        // The other folder beside this one, and something goes across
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
        // What is there twice, and the bin takes only what was marked
        { let mut f = v.borrow_mut(); f.twice_begin(d.clone()); }
        until("the doubles", &|f| matches!(&f.over, Some(over::Over::Twice(w)) if w.done));
        { let mut f = v.borrow_mut(); if let Some(over::Over::Twice(w)) = &f.over { assert_eq!(w.list.len(), 2, "the photo and the note"); } f.over_act(1); }
        shot("twice");
        key(VK_ESCAPE);
        // The map
        { let mut f = v.borrow_mut(); assert!(f.over.is_none()); f.space_begin(d.clone()); }
        until("the map", &|f| matches!(&f.over, Some(over::Over::Space(s)) if s.root.is_some()));
        { let mut f = v.borrow_mut(); f.paint(); let (r, _) = f.hots.iter().filter(|h| matches!(h.1, Hit::Over(n) if n >= 1000)).min_by(|a, b| (a.0.w * a.0.h).total_cmp(&(b.0.w * b.0.h))).unwrap().clone(); let at = (r.x + r.w / 2.0, r.y + r.h / 2.0); f.hover = f.hit(at); }
        shot("space");
        { let mut f = v.borrow_mut(); f.over_act(1000); if let Some(over::Over::Space(s)) = &f.over { assert_eq!(s.path(), a, "into the largest one"); } }
        key(VK_BACK); key(VK_ESCAPE);
        assert!(v.borrow().over.is_none());
        // A colour for a folder shows at once
        { let mut f = v.borrow_mut(); f.go(Place::Dir(d.clone())); }
        until("both folders again", &|f| f.tab().items.len() == 2);
        { let mut f = v.borrow_mut(); f.tint(&a, Some(5)); }
        until("the colour", &|f| f.tab().items.iter().any(|i| i.tint == 6));
        { let mut f = v.borrow_mut(); f.edge = Some((0, 500.0, 70.0)); f.moved((450.0, 80.0)); assert_eq!(f.columns()[0], 120.0); f.edge = None; }
        shot("colour");
        win::close(h);
        let _ = tint::set(&a, None);
        let _ = std::process::Command::new("cmd").args(["/c", "rmdir", "/s", "/q"]).arg(&d).status();
        assert!(!d.exists());
    }
    /// Goes through a folder of its own as somebody would, with keys and mouse. The window is never shown.
    #[test]
    fn a_walk() {
        unsafe { let _ = OleInitialize(None); }
        for (k, v) in [("design", "linux"), ("theme", std::env::var("AB_THEME").as_deref().unwrap_or("dark")), ("files_view", "list")] { config::set_for_test(k, v); }
        let d = std::env::temp_dir().join(format!("antibloat-walk-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Holiday pictures")).unwrap();
        for (n, s) in [("notes.txt", 1200), ("budget 2026.xlsx", 48_000), ("song 10.mp3", 5_000_000), ("song 2.mp3", 4_100_000), (".hidden", 3), ("setup.exe", 90_000), ("a very long name of a document that does not fit.pdf", 700_000)] { std::fs::write(d.join(n), vec![b'x'; s]).unwrap(); }
        unsafe { SetFileAttributesW(&HSTRING::from(d.join(".hidden").as_path()), FILE_ATTRIBUTE_HIDDEN).unwrap(); }
        let style = win::Style { class: "AntiBloat.FilesTest", title: "", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 900, bottom: 580 }, owner: None };
        let (h, v) = win::open(Files::new(), style).unwrap();
        { let mut f = v.borrow_mut(); f.me = h; sh(|s| s.hub = h); f.resize(); f.scale = 1.0; f.sidebar(); f.open_tab(Place::Home); }
        pump(1500);
        { let mut f = v.borrow_mut(); f.paint(); f.surface.save("files-home.bmp"); f.open_tab(Place::Dir(d.clone())); }
        pump(1200);
        let send = |m: u32, w: usize, l: (f32, f32)| { v.borrow_mut().message(m, WPARAM(w), LPARAM((l.0 as isize) | (l.1 as isize) << 16)); };
        let spot = |f: &Files, h: &Hit| { let r = f.hots.iter().rev().find(|x| x.1 == *h).unwrap().0; (r.x + 60.0, r.y + r.h / 2.0) };
        { let mut f = v.borrow_mut(); f.paint(); let l: Vec<&str> = f.tab().items.iter().map(|i| i.name.as_str()).collect(); assert_eq!(l, ["Holiday pictures", "a very long name of a document that does not fit.pdf", "budget 2026.xlsx", "notes.txt", "setup.exe", "song 2.mp3", "song 10.mp3"]); }
        // A click chooses one, the button at the bottom comes up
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
        // Search, then a new folder that is named at once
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
        // In and back out: the folder one was in is chosen
        { let mut f = v.borrow_mut(); let p = d.join("Holiday pictures"); f.open(&p, false); }
        pump(500);
        { let mut f = v.borrow_mut(); assert!(f.tab().items.is_empty() && f.tab().error.is_none()); f.step(true); }
        pump(500);
        assert_eq!(v.borrow().chosen(), [d.join("Holiday pictures")]);
        // Every view of File Explorer. A folder keeps its own, and its order
        for view in list::VIEWS { { let mut f = v.borrow_mut(); f.show_as((view.0, By::Time, true, view.0 != See::Huge)); f.pill.jump(0.0); } pump(500); let mut f = v.borrow_mut(); f.paint(); f.surface.save(&format!("view-{}.bmp", view.1)); let p = &f.lay.spots; assert!(p.len() == f.tab().items.len() && f.lay.heads.is_empty() == matches!(view.0, See::List | See::Huge), "{view:?}"); assert!((0..p.len()).all(|a| (0..a).all(|b| p[a].x >= p[b].right() - 0.1 || p[a].y >= p[b].bottom() - 0.1 || p[b].x >= p[a].right() - 0.1 || p[b].y >= p[a].bottom() - 0.1)), "one over the other: {view:?}"); }
        v.borrow_mut().go(Place::Dir(r"C:\Windows".into()));
        pump(400);
        assert!((v.borrow().view, v.borrow().by, v.borrow().down) == (See::Details, By::Name, false), "another folder is not touched");
        v.borrow_mut().go(Place::Dir(d.clone()));
        pump(400);
        assert!((v.borrow().view, v.borrow().by, v.borrow().down) == (See::Huge, By::Time, true), "this one remembers");
        { let mut f = v.borrow_mut(); f.zoom(-1); assert_eq!(f.view, See::Large); f.zoom(-9); assert_eq!(f.view, See::Details); }
        // Out of a folder with groups: drawn at once, before the next one has been read
        { let mut f = v.borrow_mut(); f.show_as((See::Large, By::Time, true, true)); f.paint(); assert!(!f.lay.heads.is_empty()); f.go(Place::Dir(r"C:\Windows".into())); assert!(f.lay.spots.len() == f.tab().items.len()); f.step(true); f.paint(); }
        pump(700);
        // A shortcut is named without its ending, and keeps it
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
    /// Somebody who clicks and types whatever comes to mind, in a folder that was made for it.
    /// Thirty tabs with long names in a small window, two folders, the search, a menu of the list: nothing lies over anything else.
    #[test]
    fn nothing_overlaps() {
        crate::monkey::apart("filesfull");
        let d = std::env::temp_dir().join(format!("antibloat-full-{}", std::process::id()));
        let deep = d.join("A folder with a name that is much longer than a tab").join("Another one that is just as long as the first").join("And a third one");
        std::fs::create_dir_all(&deep).unwrap();
        for n in 0..70 { std::fs::write(deep.join(format!("{}{n}.{}", crate::monkey::ODD[n % 9].trim(), ["txt", "png", "zip"][n % 3])), vec![b'x'; n * 999]).unwrap(); }
        let mut wrong = vec![];
        for (linux, theme) in [(true, "dark"), (false, "light")] { for (w, h) in [(600, 340), (760, 480), (1180, 760), (1900, 1000)] { for scale in [1.0f32, 1.5] { for tabs in [1, 9, 30] {
            crate::monkey::furnish(linux, theme);
            let (w, h) = ((w as f32 * scale) as i32, (h as f32 * scale) as i32);
            let style = win::Style { class: "AntiBloat.FilesTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Files::new(), style).unwrap();
            { let mut f = v.borrow_mut(); f.me = me; sh(|s| s.hub = me); f.resize(); f.scale = scale; f.w = w as f32 / scale; f.h = h as f32 / scale; f.sidebar(); for _ in 0..tabs { f.open_tab(Place::Dir(deep.clone())); } }
            pump(90);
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
        let d = std::env::temp_dir().join(format!("antibloat-wild-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a").join("b")).unwrap();
        for n in 0..60 { std::fs::write(d.join(format!("{}{n}.{}", crate::monkey::ODD[n % 9].trim(), ["txt", "png", "zip", "exe", "lnk", ""][n % 6])), vec![b'x'; n * 100]).unwrap(); }
        for (seed, (linux, theme, view, w, h)) in [(true, "dark", "list", 1180, 760), (true, "light", "grid", 700, 460), (false, "dark", "grid", 1900, 1000), (false, "light", "list", 300, 200)].into_iter().enumerate() {
            crate::monkey::furnish(linux, theme);
            config::set_for_test("files_view", view);
            config::set_for_test("files_details", if seed % 2 == 0 { "on" } else { "off" });
            let style = win::Style { class: "AntiBloat.FilesTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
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
        for i in list::bin().iter().filter(|i| i.from.contains("antibloat-wild-")) { let _ = if i.dir { std::fs::remove_dir_all(&i.path) } else { std::fs::remove_file(&i.path) }; let _ = std::fs::remove_file(i.path.with_file_name(i.path.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1))); }
    }
    /// With the buttons of the window, as somebody clicks them: the frame of Windows stays away, and the picture always fills the window.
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
            // Only as far below the edge as Windows pushes a largest window over it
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
        // Minimised from the largest size, and back to it
        button();
        pump(80);
        v.borrow_mut().act(Hit::Min, false);
        pump(80);
        assert!(unsafe { IsIconic(h) }.as_bool());
        unsafe { let _ = ShowWindow(h, SW_RESTORE); }
        whole("largest again");
        button();
        // The whole screen, by key, and back from it
        for _ in 0..2 {
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_F11.0 as usize)), Some(LPARAM(0))); }
            whole("whole screen");
            let (r, s) = (win::rect_of(h), win::screens()[0].all);
            assert_eq!((r.left, r.top, r.right, r.bottom), (s.left, s.top, s.right, s.bottom));
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0 as usize)), Some(LPARAM(0))); }
            whole("back from the whole screen");
            assert!(win::rect_of(h).right - win::rect_of(h).left < 1300);
        }
        // Another screen with other pixels
        let r = RECT { left: 40, top: 40, right: 1540, bottom: 940 };
        button();
        pump(80);
        unsafe { SendMessageW(h, WM_DPICHANGED, Some(WPARAM(144 | 144 << 16)), Some(LPARAM(&r as *const _ as isize))); }
        whole("other pixels");
        win::close(h);
    }
    /// Home, the folders for work, those for media, the drives and the bin each stand by themselves. In the smallest window they move closer together.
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
    /// Every view on a large screen, for a look at it.
    #[test]
    fn on_a_large_screen() {
        crate::monkey::apart("large");
        crate::monkey::furnish(true, "dark");
        config::set_for_test("files_details", "on");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1936, 1060, SWP_NOZORDER | SWP_NOACTIVATE); }
        pump(900);
        // The same window with half as many pixels again
        { let mut f = v.borrow_mut(); f.scale = 1.5; (f.w, f.h) = (f.w / 1.5, f.h / 1.5); f.paint(); f.surface.save("large-150.bmp"); f.resize(); f.scale = 1.0; f.paint(); }
        v.borrow().surface.save("large-home.bmp");
        // The smallest it can be made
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
    /// Every menu of Files.
    #[test]
    #[ignore = "only draws, for a look"]
    fn menus() {
        crate::monkey::apart("filemenus");
        let d = std::env::temp_dir().join(format!("antibloat-menus-{}", std::process::id()));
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
    /// The picture for the readme: painted wallpapers, and drives this PC does not have.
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
            // The map of a drive that nobody has
            let gb = |n: f64| (n * 1e9) as u64;
            let one = |n: &str, s: f64| space::Node { name: n.into(), size: gb(s), files: 1, ..Default::default() };
            let dir = |n: &str, k: Vec<space::Node>| { let mut k = k; k.sort_by_key(|x| std::cmp::Reverse(x.size)); space::Node { name: n.into(), size: k.iter().map(|x| x.size).sum(), files: k.iter().map(|x| x.files).sum::<u32>() * 37, kids: k, dir: true, shut: false } };
            let root = dir("D:\\", vec![
                dir("Games", vec![dir("Space Sample", vec![one("world.pak", 48.0), one("sounds.pak", 14.0), one("game.exe", 1.2)]), dir("Racing Example", vec![one("tracks.pak", 31.0), one("cars.pak", 22.0)]), dir("Small Puzzle", vec![one("data.pak", 4.0)])]),
                dir("Videos", vec![one("Holiday.mp4", 21.0), one("Birthday.mp4", 13.0), one("Screen film.mp4", 6.0), one("Old camera.avi", 9.0)]),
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
    /// A folder that was prepared outside, in every view, for a look at it: AB_FOLDER.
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
    /// How long one picture takes, and a folder with very many files. Only looks. Worth something with `--release` only.
    #[test]
    #[ignore = "a measurement"]
    fn how_fast() {
        crate::monkey::apart("fast");
        crate::monkey::furnish(true, "dark");
        let (h, v) = window("", 1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1936, 1060, SWP_NOZORDER | SWP_NOACTIVATE); }
        for (view, place) in [("list", r"C:\Windows\System32"), ("grid", r"C:\Windows\System32"), ("list", r"C:\Windows\WinSxS")] {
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
            let t = Instant::now();
            f.arrange();
            println!("{view} {place}: {} items, there after {ready:?}, a picture {one:.1} ms, sorting {:?}", f.tab().items.len(), t.elapsed());
        }
        win::close(h);
    }
}
