//! BloatBrowser. The pages come from the engine Windows has (WebView2), everything around them is drawn here. A tab without a page costs no engine at all.
mod api;
mod bring;
mod draw;
mod engine;
mod hands;
mod own;
mod shield;
mod store;
mod words;
#[cfg(test)]
mod tests;

use crate::{
    config::{self, Web as Choice, cfg}, files::ops,
    shell::{self, menu::{self, Item, item, line}, sh},
    sys,
    ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, kit::{self, Kit}, sign, theme, win::{self, DONE, View}},
};
use engine::{News, tell};
use own::Do;
use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet}, path::{Path, PathBuf}, rc::Rc, time::Instant};
use store::{Hint, Mark, Open, Past};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Com::*, DataExchange::COPYDATASTRUCT, Ole::OleInitialize, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR},
};

const CLASS: &str = "AntiBloat.Browser";
const PICKED: u32 = win::APP + 161; // w: line of the suggestions
const SHIELD: u32 = win::APP + 162; // w: Box<Result<usize, String>>, the lists are new
const CHOSE: u32 = win::APP + 163; // w: Box<(what, PathBuf)>
const BROUGHT: u32 = win::APP + 164; // w: Box<bring::Got>
/// An update is about to replace the program: the tabs come back
pub const RENEW: u32 = win::APP + 165;
const ARMED: u32 = win::APP + 166; // the engine has the rules, or does without
const OPEN: usize = 0x4257;
/// Is there after an update, when the tabs come back in any case
const AGAIN: &str = "again";
const SPIN: usize = 41;
const NOTE: usize = 42;
const REST: usize = 43;
const LATE: usize = 44;
const FLY: usize = 45;
const TABS: f32 = 36.0;
const TOOLS: f32 = 40.0;
const BAR: f32 = 30.0;
const ASK: f32 = 46.0;
const FIND: f32 = 42.0;

/// What a key does, whether the page or the window has it
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd { New, Private, Window, Close, Reopen, Next, Last, Go(usize), Address, Reload, Hard, Back, Forward, Find, FindNext, FindBack, In, Out, Real, Mark, Marks, Past, Loads, Tools, Full, Home, Bar, Clear }
pub fn shortcut(vk: u16) -> Option<Cmd> {
    let (ctrl, shift, alt) = (win::held(VK_CONTROL), win::held(VK_SHIFT), win::held(VK_MENU));
    keys(VIRTUAL_KEY(vk), ctrl, shift, alt)
}
fn keys(k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<Cmd> {
    // AltGr types letters
    if ctrl && alt { return None; }
    Some(match k {
        VK_T if ctrl && shift => Cmd::Reopen, VK_T if ctrl => Cmd::New, VK_N if ctrl && shift => Cmd::Private, VK_N if ctrl => Cmd::Window, VK_W | VK_F4 if ctrl => Cmd::Close,
        VK_TAB if ctrl => if shift { Cmd::Last } else { Cmd::Next }, VK_NEXT if ctrl => Cmd::Next, VK_PRIOR if ctrl => Cmd::Last, VK_9 if ctrl => Cmd::Go(usize::MAX), k if ctrl && !shift && (VK_1.0..VK_9.0).contains(&k.0) => Cmd::Go((k.0 - VK_1.0) as usize),
        VK_L if ctrl => Cmd::Address, VK_D if alt => Cmd::Address, VK_F6 => Cmd::Address, VK_R if ctrl && shift => Cmd::Hard, VK_R if ctrl => Cmd::Reload, VK_F5 if ctrl => Cmd::Hard, VK_F5 => Cmd::Reload,
        VK_LEFT if alt => Cmd::Back, VK_RIGHT if alt => Cmd::Forward, VK_HOME if alt => Cmd::Home, VK_BROWSER_BACK => Cmd::Back, VK_BROWSER_FORWARD => Cmd::Forward, VK_BROWSER_REFRESH => Cmd::Reload,
        VK_F if ctrl && !shift => Cmd::Find, VK_G if ctrl => if shift { Cmd::FindBack } else { Cmd::FindNext }, VK_F3 => if shift { Cmd::FindBack } else { Cmd::FindNext },
        VK_OEM_PLUS | VK_ADD if ctrl => Cmd::In, VK_OEM_MINUS | VK_SUBTRACT if ctrl => Cmd::Out, VK_0 | VK_NUMPAD0 if ctrl => Cmd::Real,
        VK_D if ctrl => Cmd::Mark, VK_O if ctrl && shift => Cmd::Marks, VK_B if ctrl && shift => Cmd::Bar, VK_H if ctrl => Cmd::Past, VK_J if ctrl => Cmd::Loads, VK_DELETE if ctrl && shift => Cmd::Clear,
        VK_I if ctrl && shift => Cmd::Tools, VK_F12 => Cmd::Tools, VK_F11 => Cmd::Full, _ => return None,
    })
}
/// Permissions nobody gets and nobody is asked about: the place of the PC, its sensors, its fonts, music devices, and where windows stand
pub fn never(kind: i32) -> bool { matches!(kind, 0 | 3 | 5 | 10 | 11 | 12) }
fn wants(kind: i32) -> &'static str { match kind { 1 => "use your microphone", 2 => "use your camera", 4 => "send you notifications", 6 => "read what you copied", 7 => "save several files", 8 => "change files on this PC", 14 => "look for devices in your network", 15 => "reach programs on this PC", _ => "do something unusual" } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Tab(usize), TabClose(usize), TabSound(usize), All, New, Back, Forward, Reload, Field, Lock, Shield, Star, Loads, Menu, Mark(usize), MarkMore, Yes, No, FindField, FindNext, FindBack, FindClose, /** A line of a page of our own: 0 the line itself, then its buttons */ Own(usize, usize), Seek, Site(usize) }
/// Pages that are drawn here
#[derive(Clone, PartialEq, Debug)]
enum Own { Home, Settings, Past, Marks, Loads, /** Number of the engine */ Error(i32), Crash, /** The engine does not start */ Missing(String) }
impl Own { fn title(&self) -> &'static str { match self { Own::Home => "New tab", Own::Settings => "Settings", Own::Past => "History", Own::Marks => "Bookmarks", Own::Loads => "Downloads", Own::Error(_) => "Not opened", Own::Crash => "Crashed", Own::Missing(_) => "No engine" } } }
enum What { Permission(api::Permission, api::Deferral, i32), Popup(String), External(String), /** Files are still being saved */ Leave }
struct Ask { text: String, yes: &'static str, no: &'static str, what: What }
struct Page { c: api::Controller, w: api::Web, /** Sleeps */ rests: bool, /** Has given back what it can do without */ low: bool }
struct Tab {
    id: u32, /** What is open, never only what a page wants to open */ url: String, /** Where it is going */ tries: String, /** Broken off by us, to be opened again */ lost: bool, /** Something was typed in it that would be gone */ typed: bool, /** How far down it was */ down: i32, /** Opened by a page */ popped: bool, title: String, icon: Option<Rc<Image>>, page: Option<Page>, /** The engine was asked for it */ comes: bool, /** To be opened as soon as it is there */ want: Option<String>, /** The same without encryption, when it does not work with it */ plain: Option<String>,
    own: Option<Own>, loads: bool, back: bool, fore: bool, sound: bool, muted: bool, zoom: f64, seen: Instant, asks: Vec<Ask>, popup: Option<(api::Popup, api::Deferral)>, status: String, /** Styles were put in for this address */ dressed: String, tall: f32, scroll: f32,
}
impl Tab {
    fn new(id: u32) -> Tab { Tab { id, url: String::new(), tries: String::new(), lost: false, typed: false, down: 0, popped: false, title: String::new(), icon: None, page: None, comes: false, want: None, plain: None, own: Some(Own::Home), loads: false, back: false, fore: false, sound: false, muted: false, zoom: 1.0, seen: Instant::now(), asks: vec![], popup: None, status: String::new(), dressed: String::new(), tall: 0.0, scroll: 0.0 } }
    fn name(&self) -> String { if let Some(o) = &self.own && !matches!(o, Own::Error(_) | Own::Crash) { o.title().into() } else if !self.title.is_empty() { self.title.clone() } else { let (a, b, c) = words::shown(&self.url); format!("{a}{b}{c}") } }
}
struct Search { field: Field, find: Option<api::Find>, at: i32, many: i32 }

/// A file that is or was being saved
struct Load { id: u32, op: Option<api::Download>, name: String, path: String, url: String, got: i64, total: i64, /** 0 comes, 1 broken off, 2 there */ state: i32, why: i32, rests: bool }
/// What all windows have in common
#[derive(Default)]
struct Shared { past: Past, marks: Vec<Mark>, zooms: HashMap<String, f64>, loads: Vec<Load>, hide: shield::Hide, names: Rc<HashSet<String>>, /** The lists are being loaded */ renews: bool, /** Rules in the lists that are used */ rules: usize, extensions: Vec<(api::Extension, String, bool)>, next: u32, windows: Vec<isize>, /** It is known whether the engine has the rules */ ready: bool, /** They are being given to it, which breaks off every page that is on its way */ arming: bool, armed: Option<Instant>, /** Pictures of sites, read when they are needed */ icons: HashMap<String, Option<Rc<Image>>> }
thread_local!(static SHARED: RefCell<Shared> = RefCell::default());
fn shared<T>(f: impl FnOnce(&mut Shared) -> T) -> T { SHARED.with(|s| f(&mut s.borrow_mut())) }
/// Only names of sites become names of files
fn icon_file(host: &str) -> Option<PathBuf> { (!host.is_empty() && host.len() < 100 && !host.contains("..") && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))).then(|| store::file("Icons").join(format!("{host}.png"))) }
fn icon_of(url: &str) -> Option<Rc<Image>> {
    let h = words::host(url).to_string();
    if let Some(i) = shared(|s| s.icons.get(&h).cloned()) { return i; }
    let i = icon_file(&h).and_then(|f| std::fs::read(f).ok()).and_then(|b| sys::media::picture(&b, 32).ok()).map(|p| Rc::new(Image::new(p.w, p.h, p.data)));
    shared(|s| s.icons.insert(h, i.clone()));
    i
}
fn fresh() -> u32 { shared(|s| { s.next += 1; s.next }) }
fn all(m: u32) { for h in shared(|s| s.windows.clone()) { win::post(HWND(h as _), m, 0, 0); } }

struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, full: Option<WINDOWPLACEMENT>, /** A film has the whole screen */ film: bool,
    private: bool, tabs: Vec<Tab>, at: usize, /** Address, title, and where they stood */ closed: Vec<(String, String, usize)>, address: Field, /** "address", "find" or "seek" */ typing: &'static str, /** What was really typed, without the end that was added */ typed: String, hints: Vec<Hint>, pick: Option<usize>, list: HWND,
    find: Option<Search>, seek: Field, note: Option<String>, press: Option<Hit>, pull: Option<(usize, f32, bool)>, spin: f32, menu: Option<(api::Menu, api::Deferral, Rc<Cell<i32>>)>, acts: Vec<Do>, dirty: bool, scroll: Glide, /** Closing was confirmed */ sure: bool, from: Vec<bring::From>, /** The switch for warnings was pressed once */ brings: bool, /** Everything since then is to be cleared as soon as the engine runs */ clears: Option<u64>,
}
fn keep(f: impl FnOnce(&mut Choice)) { config::change(|c| f(&mut c.web)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }
/// The one of Start, unless another one was chosen here
fn search() -> (&'static str, &'static str) { let c = cfg(); let id = if c.web.search.is_empty() { c.get("web_search") } else { &c.web.search }; SEARCH.iter().find(|s| s.0 == id).map_or((SEARCH[0].1, SEARCH[0].2), |s| (s.1, s.2)) }
const SEARCH: [(&str, &str, &str); 6] = [("ddg", "DuckDuckGo", "https://duckduckgo.com/?q="), ("google", "Google", "https://www.google.com/search?q="), ("brave", "Brave Search", "https://search.brave.com/search?q="), ("startpage", "Startpage", "https://www.startpage.com/sp/search?query="), ("bing", "Bing", "https://www.bing.com/search?q="), ("ecosia", "Ecosia", "https://www.ecosia.org/search?q=")];

/// `--web [--private] [address]`. Everything else that stands there is ignored, because other programs start this with addresses from strangers.
pub fn run(args: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    let private = args.first().is_some_and(|a| a == "--private");
    let url = args.get(private as usize).map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).unwrap_or_default();
    // One process for all windows, or two engines would fight for one folder
    if !crate::first("AntiBloat.Browser") && let Some(h) = win::other(CLASS) {
        let b: Vec<u16> = format!("{}\n{url}", private as u8).encode_utf16().collect();
        let c = COPYDATASTRUCT { dwData: OPEN, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ };
        unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None); if IsIconic(h).as_bool() && !private { let _ = ShowWindow(h, SW_RESTORE); } }
        if !private { win::focus(h); }
        return;
    }
    shared(|s| { s.past = Past::load(); s.marks = store::read("bookmarks.json"); s.zooms = store::read("zoom.json"); s.names = Rc::new(shield::names()); s.hide = shield::hide(); });
    let old: Open = store::read("tabs.json");
    let mut l: Vec<(String, String)> = if private { vec![] } else if std::fs::remove_file(store::file(AGAIN)).is_ok() || cfg().web.back { old.tabs } else { vec![] };
    let mut at = old.at;
    if !url.is_empty() { at = l.len(); l.push((words::address(&url, search().1).url, String::new())); }
    if let Err(e) = open(private, l, at) { return crate::log(&format!("browser: {e}")); }
    win::run(|_| false);
    shared(|s| s.past.save());
    engine::end();
    shell::forget_all();
    win::forget();
}
fn open(private: bool, l: Vec<(String, String)>, at: usize) -> windows::core::Result<HWND> {
    let h = made(private, 0.0)?;
    with(h, |v| {
        if !l.is_empty() { v.tabs.clear(); }
        for (url, title) in l { let id = fresh(); v.tabs.push(Tab { url: url.clone(), title, want: Some(url), own: None, ..Tab::new(id) }); }
        v.at = at.min(v.tabs.len() - 1);
        v.show(v.at);
        v.lists();
    });
    unsafe { let _ = ShowWindow(h, if cfg().web.window.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    Ok(h)
}
/// `scale`: only for tests, 0 uses the screen's
fn made(private: bool, scale: f32) -> windows::core::Result<HWND> {
    let c = cfg();
    let (s, place) = kit::place(c.web.window, (1200.0, 800.0), (560.0, 420.0), scale);
    // The next one a little further down, so that both can be seen
    let off = (shared(|s| s.windows.len()) as f32 * 28.0 * s.scale) as i32;
    let v = Window {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, full: None, film: false, private, tabs: vec![Tab::new(fresh())], at: 0, closed: vec![], address: Field::default(), typing: "", typed: String::new(), hints: vec![], pick: None, list: HWND::default(),
        find: None, seek: Field::default(), note: None, press: None, pull: None, spin: 0.0, menu: None, acts: vec![], dirty: false, scroll: Glide::at(0.0), sure: false, from: vec![], brings: false, clears: None,
    };
    let (h, v) = win::open(v, win::Style { class: CLASS, title: "BloatBrowser", style: WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, ex: WINDOW_EX_STYLE(0), rect: RECT { left: place.left + off, top: place.top + off, right: place.right + off, bottom: place.bottom + off }, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h);
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); DragAcceptFiles(h, true); }
    }
    win::bare(h);
    shared(|s| s.windows.push(h.0 as isize));
    win::timer(h, REST, 30_000);
    let mut v = v.borrow_mut();
    v.resize();
    v.paint();
    Ok(h)
}
fn free() -> u64 { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { let _ = GlobalMemoryStatusEx(&mut m); } m.ullAvailPhys }

impl Window {
    fn tab(&self) -> &Tab { &self.tabs[self.at] }
    fn tab_mut(&mut self) -> &mut Tab { &mut self.tabs[self.at] }
    fn by(&self, id: u32) -> Option<usize> { self.tabs.iter().position(|t| t.id == id) }
    fn web(&self) -> Option<&api::Web> { self.tab().page.as_ref().map(|p| &p.w) }
    fn bar(&self) -> f32 { if cfg().web.bar && !self.private && !self.film && shared(|s| !s.marks.is_empty()) { BAR } else { 0.0 } }
    /// Height of everything above the page
    fn top(&self) -> f32 { if self.film { return 0.0; } TABS + TOOLS + self.bar() + if self.tab().asks.is_empty() { 0.0 } else { ASK } + if self.find.is_some() { FIND } else { 0.0 } }
    fn area(&self) -> Rect { let y = self.top(); rect(0.0, y, self.w, (self.h - y).max(1.0)) }
    fn bounds(&self) -> RECT { let y = (self.top() * self.scale).round() as i32; RECT { left: 0, top: y, right: self.surface.w, bottom: self.surface.h.max(y + 1) } }
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
        self.place();
    }
    /// The page goes where there is room, and only the one that is looked at is seen
    fn place(&mut self) {
        let (b, at) = (self.bounds(), self.at);
        let away = unsafe { IsIconic(self.me) }.as_bool();
        for (n, t) in self.tabs.iter_mut().enumerate() { let Some(p) = &mut t.page else { continue }; let on = n == at && t.own.is_none() && !away; if on { let _ = p.c.set_bounds(b); if p.rests { let _ = p.w.resume(); p.rests = false; }
            if p.low { let _ = p.w.set_memory_usage_target_level(0); p.low = false; } } let _ = p.c.set_is_visible(on); }
    }
    fn say(&mut self, s: impl Into<String>) { self.note = Some(s.into()); win::timer(self.me, NOTE, 2600); self.paint(); }

    // Tabs
    fn show(&mut self, n: usize) {
        self.tab_mut().seen = Instant::now();
        self.at = n.min(self.tabs.len() - 1);
        self.tab_mut().seen = Instant::now();
        self.stop_find();
        self.scroll.jump(self.tab().scroll);
        self.wake(self.at);
        self.quiet();
        self.place();
        self.named();
        // In an empty tab one wants to type at once
        if self.tab().own == Some(Own::Home) { self.write(); } else { self.give(); }
        self.paint();
    }
    /// The engine for a tab, when it needs one
    fn wake(&mut self, n: usize) {
        let t = &mut self.tabs[n];
        if t.page.is_some() || t.comes || t.want.is_none() && t.popup.is_none() { return; }
        t.comes = true;
        if engine::env().is_none() { engine::wake(self.me); } else if let Err(e) = engine::page(self.me, t.id, self.private) { t.comes = false; t.own = Some(Own::Missing(e.message())); }
    }
    /// `after`: next to the one that is open, otherwise at the end
    fn add(&mut self, url: Option<String>, front: bool, after: bool) -> usize {
        let id = fresh();
        let t = match url { Some(u) => Tab { url: u.clone(), want: Some(u), own: None, loads: true, ..Tab::new(id) }, None => Tab::new(id) };
        // Behind those that were already opened from here
        let n = if after { self.at + 1 } else { self.tabs.len() };
        self.tabs.insert(n, t);
        self.dirty = true;
        if front { self.show(n); } else { self.wake(n); self.paint(); }
        n
    }
    fn close_tab(&mut self, n: usize) {
        if n >= self.tabs.len() { return; }
        let mut t = self.tabs.remove(n);
        if !self.private && t.url.starts_with("http") { self.closed.push((t.url.clone(), t.title.clone(), n)); let many = self.closed.len(); if many > 25 { self.closed.remove(0); } }
        for a in t.asks.drain(..) { refuse(a); }
        if let Some((_, d)) = t.popup.take() { let _ = d.complete(); }
        if let Some(p) = t.page.take() { let _ = p.c.close(); }
        self.dirty = true;
        if self.tabs.is_empty() { self.sure = true; self.tabs.push(Tab::new(fresh())); self.at = 0; return win::post(self.me, WM_CLOSE, 0, 0); }
        if n < self.at || self.at >= self.tabs.len() { self.at = self.at.saturating_sub(1); }
        self.show(self.at);
    }
    /// An address from the field, a bookmark or a line of our own pages
    fn go(&mut self, g: words::Go) {
        self.quiet();
        let t = self.tab_mut();
        (t.url, t.own, t.plain, t.loads, t.title, t.icon) = (g.url.clone(), None, g.plain, true, String::new(), None);
        if let Some(p) = &t.page { if p.w.navigate(&g.url).is_err() { t.own = Some(Own::Error(16)); t.loads = false; } } else { t.want = Some(g.url); }
        let n = self.at;
        self.wake(n);
        self.turn();
        self.place();
        self.give();
        self.paint();
    }
    fn open_url(&mut self, url: &str) { self.go(words::Go { url: url.into(), plain: None }); }
    /// A page of our own, in this tab when it is empty
    fn own(&mut self, o: Own) {
        if let Some(n) = self.tabs.iter().position(|t| t.own.as_ref() == Some(&o)) { return self.show(n); }
        if self.tab().own != Some(Own::Home) { self.add(None, true, false); }
        if o == Own::Settings { self.from = bring::find(); }
        self.tab_mut().own = Some(o);
        self.seek.clear();
        self.scroll.jump(0.0);
        self.quiet();
        self.named();
        self.place();
        self.paint();
    }
    fn named(&self) { let n = self.tab().name(); unsafe { let _ = SetWindowTextW(self.me, &HSTRING::from(if self.private { format!("{n} (private) - BloatBrowser") } else { format!("{n} - BloatBrowser") })); } }
    /// Turns the ring in the tabs, only while something loads
    fn turn(&mut self) { if self.tabs.iter().any(|t| t.loads) { win::timer(self.me, SPIN, 90); } }

    // Typing
    fn write(&mut self) {
        let t = self.tab();
        let s = if t.own.is_some() && !matches!(t.own, Some(Own::Error(_) | Own::Crash)) { String::new() } else { t.url.clone() };
        self.address.put(&s);
        self.address.all();
        (self.typing, self.typed, self.pick) = ("address", String::new(), None);
        self.hints.clear();
        Field::beat(self.me, true);
        unsafe { let _ = SetFocus(Some(self.me)); }
        self.paint();
    }
    /// Nothing is typed any more
    fn quiet(&mut self) { if self.typing == "address" { self.typing = ""; } self.hints.clear(); self.pick = None; self.drop_list(); if self.typing.is_empty() { Field::beat(self.me, false); } }
    /// The keys go to the page
    fn give(&self) { if self.typing.is_empty() && self.active && self.tab().own.is_none() && let Some(p) = &self.tab().page { let _ = p.c.move_focus(0); } }
    fn line(&mut self) -> Option<&mut Field> { match self.typing { "address" => Some(&mut self.address), "find" => self.find.as_mut().map(|f| &mut f.field), "seek" => Some(&mut self.seek), _ => None } }
    /// `more`: something was added, not taken away
    fn edited(&mut self, d: Did, more: bool) {
        if d != Did::Changed { return self.paint(); }
        match self.typing {
            "address" => {
                self.typed = self.address.to_string();
                self.pick = None;
                if more && self.address.at_end() && let Some(whole) = shared(|s| store::finish(&self.typed, &s.past.list)) { let n = self.typed.len(); let whole = format!("{}{}", self.typed, &whole[n..]); self.address.put(&whole); self.address.mark(n, whole.len()); }
                self.hints = shared(|s| store::hints(&self.typed, &s.past.list, &s.marks, search().1, 8));
                // Enter opens what stands in the field
                if self.address.len() > self.typed.len() && !self.hints.is_empty() { let u = words::address(&self.address, search().1).url; self.hints.retain(|h| h.url.trim_end_matches('/') != u); self.hints.insert(0, Hint { kind: store::Kind::Open, title: self.address.to_string(), url: u }); self.hints.truncate(8); }
                self.show_list();
            }
            "find" => self.search(),
            _ => self.scroll.jump(0.0),
        }
        self.paint();
    }
    fn entered(&mut self) {
        match self.typing {
            "address" => {
                let g = match self.pick.and_then(|n| self.hints.get(n)) { Some(h) => words::Go { url: h.url.clone(), plain: None }, None => { let t = self.address.trim().to_string(); if t.is_empty() { return; } words::address(&t, search().1) } };
                self.typing = "";
                if win::held(VK_MENU) { self.quiet(); self.add(Some(g.url), true, true); } else { self.go(g); }
            }
            "find" => self.find_on(win::held(VK_SHIFT)),
            _ => {}
        }
    }

    // Search in the page
    fn search(&mut self) {
        let Some(w) = self.web().cloned() else { return };
        let (me, id) = (self.me, self.tab().id);
        let Some(f) = &mut self.find else { return };
        if f.field.is_empty() { if let Some(x) = f.find.take() { let _ = x.stop(); } (f.at, f.many) = (0, 0); return; }
        let term = f.field.to_string();
        let go = || -> windows::core::Result<api::Find> {
            let o = engine::env().ok_or(E_FAIL)?.create_find_options()?;
            o.set_find_term(&term)?;
            o.set_should_highlight_all_matches(true)?;
            o.set_suppress_default_find_dialog(true)?;
            let x = w.find()?;
            x.on_match_count_changed(move |_, _| tell(me, id, News::Found))?;
            x.on_active_match_index_changed(move |_, _| tell(me, id, News::Found))?;
            x.start(&o, move |_, _| tell(me, id, News::Found))?;
            Ok(x)
        };
        f.find = go().ok();
    }
    fn find_on(&mut self, back: bool) { match self.find.as_ref().and_then(|f| f.find.as_ref()) { Some(x) => { let _ = if back { x.find_previous() } else { x.find_next() }; } None => self.do_cmd(Cmd::Find) } }
    fn stop_find(&mut self) { if let Some(f) = self.find.take() { if let Some(x) = f.find { let _ = x.stop(); }
        if self.typing == "find" { self.typing = ""; } self.place(); } }

    // Suggestions, in a window of their own because the page lies over ours
    fn show_list(&mut self) { if self.hints.len() < 2 { return self.drop_list(); } let r = self.hots.iter().find(|h| h.1 == Hit::Field).map_or(rect(120.0, TABS, 400.0, TOOLS), |h| h.0); let mut p = POINT { x: (r.x * self.scale) as i32, y: ((TABS + TOOLS - 2.0) * self.scale) as i32 }; unsafe { let _ = ClientToScreen(self.me, &mut p); } self.list = draw::list(self.list, self.me, p, r.w, self.scale, &self.hints, self.pick); }
    fn drop_list(&mut self) { if !self.list.is_invalid() { win::close(self.list); self.list = HWND::default(); } }

    // Orders
    fn do_cmd(&mut self, c: Cmd) {
        match c {
            Cmd::New => { self.add(None, true, false); }
            Cmd::Private | Cmd::Window => { let _ = open(c == Cmd::Private || self.private, vec![], 0).inspect_err(|e| crate::log(&format!("browser window: {e}"))); }
            Cmd::Close => self.close_tab(self.at),
            Cmd::Reopen => if let Some((u, title, n)) = self.closed.pop() { let n = n.min(self.tabs.len()); let id = fresh(); self.tabs.insert(n, Tab { url: u.clone(), title, want: Some(u), own: None, loads: true, ..Tab::new(id) }); if n <= self.at { self.at += 1; } self.dirty = true; self.show(n); },
            Cmd::Next => self.show((self.at + 1) % self.tabs.len()), Cmd::Last => self.show((self.at + self.tabs.len() - 1) % self.tabs.len()), Cmd::Go(n) => if n < self.tabs.len() { self.show(n) } else if n == usize::MAX { self.show(self.tabs.len() - 1) },
            Cmd::Address => self.write(),
            Cmd::Reload | Cmd::Hard => self.reload(c == Cmd::Hard),
            Cmd::Back => if let Some(w) = self.web() { let _ = w.go_back(); } , Cmd::Forward => if let Some(w) = self.web() { let _ = w.go_forward(); },
            Cmd::Home => { self.quiet(); let t = self.tab_mut(); if let Some(p) = &t.page { let _ = p.w.stop(); } (t.own, t.loads) = (Some(Own::Home), false); self.place(); self.write(); }
            Cmd::Find => { if self.tab().own.is_some() { if matches!(self.tab().own, Some(Own::Past | Own::Marks | Own::Loads)) { self.typing = "seek"; self.seek.all(); Field::beat(self.me, true); self.paint(); } return; }
                if self.find.is_none() { self.find = Some(Search { field: Field::default(), find: None, at: 0, many: 0 }); self.place(); }
                if let Some(f) = &mut self.find { f.field.all(); } self.typing = "find"; Field::beat(self.me, true); unsafe { let _ = SetFocus(Some(self.me)); } self.paint(); }
            Cmd::FindNext => self.find_on(false), Cmd::FindBack => self.find_on(true),
            Cmd::In | Cmd::Out | Cmd::Real => if let Some(p) = &self.tab().page { const STEPS: [f64; 16] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 5.0]; let z = self.tab().zoom; let to = match c { Cmd::In => STEPS.iter().find(|s| **s > z + 0.01), Cmd::Out => STEPS.iter().rev().find(|s| **s < z - 0.01), _ => Some(&1.0) }; if let Some(to) = to { let _ = p.c.set_zoom_factor(*to); } },
            Cmd::Mark => self.mark(), Cmd::Marks => self.own(Own::Marks), Cmd::Past => self.own(Own::Past), Cmd::Loads => self.own(Own::Loads), Cmd::Clear => self.own(Own::Settings),
            Cmd::Bar => { keep(|c| c.bar ^= true); self.place(); self.paint(); }
            Cmd::Tools => if let Some(w) = self.web() { let _ = w.open_dev_tools_window(); },
            Cmd::Full => { win::whole(self.me, &mut self.full); self.resize(); self.paint(); }
        }
    }
    fn reload(&mut self, hard: bool) {
        let t = self.tab_mut();
        if t.loads && !hard { if let Some(p) = &t.page { let _ = p.w.stop(); } t.loads = false; return self.paint(); }
        if matches!(t.own, Some(Own::Error(_) | Own::Crash | Own::Missing(_))) { let u = t.url.clone(); if matches!(t.own, Some(Own::Missing(_))) { t.comes = false; } return if u.is_empty() { self.show(self.at) } else { self.open_url(&u) }; }
        let Some(p) = &t.page else { return };
        // Without anything that was kept from the last time
        if hard { let _ = p.w.call_dev_tools_protocol_method("Page.reload", "{\"ignoreCache\":true}", |_, _| {}); } else { let _ = p.w.reload(); }
        t.loads = true;
        self.turn();
        self.paint();
    }
    fn marked(&self) -> bool { let u = &self.tab().url; !u.is_empty() && shared(|s| s.marks.iter().any(|m| m.url == *u)) }
    fn mark(&mut self) {
        let (u, t) = (self.tab().url.clone(), self.tab().name());
        if self.tab().own.is_some() || u.is_empty() { return; }
        let on = shared(|s| { let had = s.marks.len(); s.marks.retain(|m| m.url != u); let on = s.marks.len() == had; if on { s.marks.push(Mark { url: u, title: t, folder: String::new() }); } store::write("bookmarks.json", &s.marks); on });
        self.place();
        self.say(if on { "Bookmarked" } else { "Not a bookmark any more" });
    }
    /// Whether the shield works on this site
    fn guarded(&self) -> bool { cfg().web.shield && !cfg().web.open.iter().any(|h| h == words::site(words::host(&self.tab().url))) }

    // The lists against advertising
    fn lists(&mut self) {
        if !cfg().web.shield || !shield::old() || shared(|s| std::mem::replace(&mut s.renews, true)) || crate::DRY { return; }
        let (me, off) = (self.me.0 as isize, cfg().web.open.clone());
        std::thread::spawn(move || { let r = shield::renew(&off); win::post(HWND(me as _), SHIELD, Box::into_raw(Box::new(r)) as usize, 0); });
    }
    fn renewed(&mut self, r: Result<usize, String>) {
        match r { Ok(n) => { shared(|s| { s.renews = false; s.rules = n; s.names = Rc::new(shield::names()); s.hide = shield::hide(); }); self.arm(true); self.say("Ads and trackers are blocked now"); } Err(e) => { shared(|s| s.renews = false); crate::log(&format!("browser, lists: {e}")); } }
        self.paint();
    }
    /// Gives the rules to the engine. It keeps them, so only when they are new.
    fn arm(&self, new: bool) {
        if self.private { return; }
        let Some(p) = self.tabs.iter().find_map(|t| t.page.as_ref()).and_then(|p| p.w.profile().ok()) else { return };
        let (me, d) = (self.me, shield::folder());
        if new && d.join("lists.json").exists() { let _ = shield::write(None, &cfg().web.open); let p2 = p.clone(); shared(|s| s.arming = true); if p.add_browser_extension(&d.to_string_lossy(), move |a, _| { if let Err(e) = api::result(a) { crate::log(&format!("browser, shield: {}", e.message())); } armed(); ask_extensions(me, &p2); }).is_err() { armed(); } } else { ask_extensions(me, &p); }
    }

    /// Opens what waits, and once more what was broken off by the rules
    fn fly(&mut self) {
        win::stop(self.me, FLY);
        for t in &mut self.tabs {
            let Some(p) = &t.page else { continue };
            let Some(u) = t.want.take().or_else(|| std::mem::take(&mut t.lost).then(|| t.tries.clone())).filter(|u| !u.is_empty()) else { continue };
            if p.w.navigate(&u).is_err() { (t.own, t.loads) = (Some(Own::Error(16)), false); } else { t.loads = true; }
        }
        self.turn();
        self.paint();
    }
    fn message_of(&mut self, id: u32, n: News) {
        if let News::Engine(why) = n {
            for i in 0..self.tabs.len() { let t = &mut self.tabs[i]; if !t.comes || t.page.is_some() { continue; } match &why { None => if let Err(e) = engine::page(self.me, t.id, self.private) { t.comes = false; t.own = Some(Own::Missing(e.message())); }, Some(w) => { t.comes = false; t.loads = false; t.own = Some(Own::Missing(w.clone())); } } }
            return self.paint();
        }
        if let News::Step = n { return self.step(id); }
        if let News::Extensions(l) = n { let on = cfg().web.shield; shared(|s| s.extensions = l.into_iter().map(|x| { let (name, is) = (x.name().unwrap_or_default(), x.is_enabled().unwrap_or(false)); (x, name, is) }).collect()); let me = shared(|s| s.extensions.iter().find(|x| x.1 == "BloatBrowser shield").map(|x| (x.0.clone(), x.2))); match me { None => if on && !self.private && !shared(|s| std::mem::replace(&mut s.ready, true)) { self.arm(true); }, Some((x, is)) if is != on => { shared(|s| (s.ready, s.arming) = (true, true)); if x.enable(on, |_, _| armed()).is_err() { armed(); } } _ => shared(|s| s.ready = true) } if !shared(|s| s.arming) { all(ARMED); } return self.paint(); }
        let Some(i) = self.by(id) else { if let News::Ready(Ok(c)) = n { let _ = c.close(); } return };
        let front = i == self.at;
        match n {
            News::Ready(Ok(c)) => if let Err(e) = self.ready(i, c) { let t = &mut self.tabs[i]; (t.comes, t.loads, t.own) = (false, false, Some(Own::Missing(if e.code() == E_NOINTERFACE { "The engine of this PC is too old".into() } else { e.message() }))); },
            News::Ready(Err(e)) => { let t = &mut self.tabs[i]; (t.comes, t.loads, t.own) = (false, false, Some(Own::Missing(e))); }
            News::Begins(u) => { let t = &mut self.tabs[i]; (t.loads, t.status) = (true, String::new()); t.dressed.clear(); if matches!(t.own, Some(Own::Error(_) | Own::Crash)) { t.own = None; }
                let open = t.page.as_ref().and_then(|p| p.w.source().ok()).unwrap_or_default(); t.url = stands(&open, &t.url, &u, t.popped); t.tries = u; for a in t.asks.drain(..) { refuse(a); } self.turn(); if front { self.place(); } }
            News::Source => { let Some(p) = &self.tabs[i].page else { return }; let u = p.w.source().unwrap_or_default(); /* Sites count on white where they say nothing */ let _ = p.c.set_default_background_color(u32::MAX); if u != "about:blank" || self.tabs[i].url.is_empty() { let t = &mut self.tabs[i]; if words::host(&t.url) != words::host(&u) { t.icon = None; } t.url = u.clone(); self.zoomed(i); if !self.private { let t = self.tabs[i].title.clone(); shared(|s| s.past.visit(&u, &t)); } self.dirty = true; } }
            News::Title => { let t = &mut self.tabs[i]; if let Some(p) = &t.page { t.title = p.w.document_title().unwrap_or_default(); }
                if !self.private { let (u, n) = (self.tabs[i].url.clone(), self.tabs[i].title.clone()); shared(|s| s.past.title(&u, &n)); } self.dirty = true; if front { self.named(); } }
            News::Past => { let t = &mut self.tabs[i]; if let Some(p) = &t.page { (t.back, t.fore) = (p.w.can_go_back().unwrap_or(false), p.w.can_go_forward().unwrap_or(false)); } }
            News::Dom => self.dress(i, true),
            News::Done { ok, why } => {
                self.tabs[i].loads = false;
                // Stopped by somebody, or a file was saved instead
                if !ok && !matches!(why, 9 | 14) { if let Some(u) = self.tabs[i].plain.take() { let t = &mut self.tabs[i]; t.url = u.clone(); t.loads = true; if let Some(p) = &t.page { let _ = p.w.navigate(&u); } } else { let t = &mut self.tabs[i]; if !t.tries.is_empty() { t.url = t.tries.clone(); } t.own = Some(Own::Error(why)); if front { self.place(); } } } else if ok { let t = &mut self.tabs[i]; t.plain = None; if let Some(p) = &t.page && t.down > 0 { let _ = p.w.execute_script(&format!("scrollTo({{top:{},behavior:'instant'}})", std::mem::take(&mut t.down)), |_, _| {}); } win::timer(self.me, LATE, 1600); } else {
                    let t = &mut self.tabs[i];
                    let broke = shared(|s| s.arming || s.armed.is_some_and(|a| a.elapsed().as_millis() < 1500));
                    if broke && !t.tries.is_empty() { t.lost = true; if !shared(|s| s.arming) { return self.fly(); } }
                    // Still where it was, and that has to stand in the address again. Nothing there: better the start page than an empty one
                    if !t.lost && t.own.is_none() && t.page.as_ref().and_then(|p| p.w.source().ok()).is_none_or(|u| matches!(u.as_str(), "" | "about:blank")) && !t.popped { (t.own, t.url, t.title) = (Some(Own::Home), String::new(), String::new()); }
                    if let Some(p) = &t.page && let Ok(u) = p.w.source() && !matches!(u.as_str(), "" | "about:blank") { (t.url, t.title) = (u, p.w.document_title().unwrap_or_default()); }
                    if front { self.named(); self.place(); }
                }
            }
            News::Icon(b) => { if !self.private { let h = words::host(&self.tabs[i].url).to_string(); if let Some(f) = icon_file(&h) { let _ = std::fs::create_dir_all(f.parent().unwrap_or(&f)); let _ = std::fs::write(f, &b); shared(|s| s.icons.remove(&h)); } } let px = (16.0 * self.scale).round() as u32; self.tabs[i].icon = sys::media::picture(&b, px.max(16)).ok().map(|p| Rc::new(Image::new(p.w, p.h, p.data))); }
            News::Sound => { let t = &mut self.tabs[i]; if let Some(p) = &t.page { t.sound = p.w.is_document_playing_audio().unwrap_or(false); } }
            News::Zoom => { let t = &mut self.tabs[i]; if let Some(p) = &t.page { let z = p.c.zoom_factor().unwrap_or(1.0); if (z - t.zoom).abs() > 0.004 { t.zoom = z; let h = words::host(&t.url).to_string(); if !self.private && !h.is_empty() { shared(|s| { if (z - 1.0).abs() < 0.01 { s.zooms.remove(&h); } else { s.zooms.insert(h, z); } store::write("zoom.json", &s.zooms); }); }
                if front { self.say(format!("{:.0} %", z * 100.0)); } } } }
            News::Focus => if front && self.typing != "find" { self.quiet(); self.typing = ""; Field::beat(self.me, false); } else if front { self.typing = ""; Field::beat(self.me, false); },
            News::Key(c) => return self.do_cmd(c),
            News::Status(s) => { self.tabs[i].status = s; }
            News::Found => if let Some(f) = &mut self.find && let Some(x) = &f.find { (f.at, f.many) = (x.active_match_index().unwrap_or(0), x.match_count().unwrap_or(0)); },
            News::Full => { let on = self.web().and_then(|w| w.contains_full_screen_element().ok()).unwrap_or(false); if front && on != self.film { if on == self.full.is_none() { win::whole(self.me, &mut self.full); } self.film = on; self.resize(); } }
            News::Shut => return self.close_tab(i),
            News::Popup(p, d) => return self.popup(i, p, d),
            News::Permission(p, d) => { let k = p.permission_kind().unwrap_or(0); let quiet = k == 4 && !cfg().web.notify; if quiet || matches!(k, 9 | 13) { let _ = p.set_state(if quiet { 2 } else { 0 }); let _ = d.complete(); return; } let text = format!("{} wants to {}", words::bare(words::host(&p.uri().unwrap_or_default())), wants(k)); self.tabs[i].asks.push(Ask { text, yes: "Allow", no: "Never", what: What::Permission(p, d, k) }); if front { self.place(); } }
            News::External(x, d) => { let u = x.uri().unwrap_or_default(); let _ = d.complete(); let s = u.split(':').next().unwrap_or("").to_lowercase(); if harmless(&s) && u.len() < 2048 && takes_links(&s) && !self.tabs[i].asks.iter().any(|a| matches!(a.what, What::External(_))) { self.tabs[i].asks.push(Ask { text: format!("This site wants to open another program ({s})"), yes: "Open it", no: "No", what: What::External(u) }); if front { self.place(); } } }
            News::Fetch(f, d) => self.fetch(f, d),
            News::Menu(m, d) => return self.page_menu(m, d),
            News::Crash(k) => match k {
                // The engine itself: everything has to be started again, and every tab knows where it was
                0 => { for t in &mut self.tabs { if t.page.take().is_some() { t.want = Some(t.url.clone()); } (t.comes, t.loads) = (false, false); } engine::end(); self.show(self.at); }
                1 => { let t = &mut self.tabs[i]; (t.own, t.loads) = (Some(Own::Crash), false); if front { self.place(); } }
                2 => self.say("This page does not answer"),
                _ => {}
            },
            News::Answer(2, s) => { let t = &mut self.tabs[i]; (t.typed, t.down) = state_of(&s); if let Some(p) = &t.page && p.rests { let _ = p.w.try_suspend(|_, _| {}); } }
            News::Answer(1, there) => { let h = words::host(&self.tabs[i].url).to_string(); let css = shared(|s| s.hide.then(&h, &there)); if !css.is_empty() && let Some(p) = &self.tabs[i].page { let _ = p.w.execute_script(&shield::dress(&css), |_, _| {}); } return; }
            News::Answer(..) | News::Engine(_) | News::Step | News::Extensions(_) => {}
        }
        if front || !matches!(self.tabs.get(i).map(|t| t.loads), Some(true)) { self.paint(); }
    }
    fn ready(&mut self, i: usize, c: api::Controller) -> windows::core::Result<()> {
        let w = c.core()?;
        let id = self.tabs[i].id;
        engine::wire(self.me, id, &c, &w)?;
        let (t, cf) = (theme(), cfg());
        let b = t.whole().back.0;
        // Opacity, red, green, blue, in this order in the memory
        let _ = c.set_default_background_color(255 | (b >> 16 & 255) << 8 | (b >> 8 & 255) << 16 | (b & 255) << 24);
        let p = w.profile()?;
        let _ = p.set_preferred_color_scheme(if t.dark { 2 } else { 1 });
        let _ = p.set_preferred_tracking_prevention_level(if !cf.web.shield { 1 } else if self.private { 3 } else { 2 });
        let _ = p.set_is_password_autosave_enabled(cf.web.passwords && !self.private);
        let _ = p.set_is_general_autofill_enabled(!self.private);
        if let Ok(s) = w.settings() { let _ = s.set_is_reputation_checking_required(cf.web.smart); let _ = s.set_is_built_in_error_page_enabled(false); }
        if let Some(d) = &cf.web.folder { let _ = p.set_default_download_folder_path(d); }
        if cf.web.shield {
            let _ = w.add_script_to_execute_on_document_created(shield::PLAYER, |_, _| {});
            if self.private {
                let (names, web) = (shared(|s| s.names.clone()), w.clone());
                let _ = w.add_web_resource_requested_filter_with_request_source_kinds("*", 0, -1);
                let no = engine::env().and_then(|e| e.create_web_resource_response(None, 403, "Blocked", "").ok());
                let _ = w.on_web_resource_requested(move |_, b| if let (Ok(a), Some(no)) = (api::Ask::of(b), &no) && let Ok(u) = a.request().and_then(|r| r.uri()) && shield::blocked(&names, &u, &web.source().unwrap_or_default()) { let _ = a.set_response(no); });
            }
        }
        let t = &mut self.tabs[i];
        t.comes = false;
        t.page = Some(Page { c, w: w.clone(), rests: false, low: false });
        self.place();
        let t = &mut self.tabs[i];
        // A window a page has opened stays connected with it, which signing in somewhere needs
        if let Some((p, d)) = t.popup.take() { let _ = p.set_new_window(&w); let _ = d.complete(); } else if t.want.is_some() { t.loads = true; }
        self.turn();
        if i == self.at { self.give(); }
        // The rules first, but nobody waits for them for long
        if self.private || !cf.web.shield || shared(|s| s.ready && !s.arming) { self.fly(); } else { win::timer(self.me, FLY, 1500); }
        if !shared(|s| s.ready) { self.arm(false); }
        self.clear_engine(&w);
        Ok(())
    }
    fn zoomed(&mut self, i: usize) { let z = shared(|s| s.zooms.get(words::host(&self.tabs[i].url)).copied()).unwrap_or(1.0); let t = &mut self.tabs[i]; if let Some(p) = &t.page && (t.zoom - z).abs() > 0.004 { t.zoom = z; let _ = p.c.set_zoom_factor(z); } }
    /// Hides what is left where advertising was. `first`: the page has just been read, otherwise something came later.
    fn dress(&mut self, i: usize, first: bool) {
        let u = self.tabs[i].url.clone();
        if !cfg().web.shield || !u.starts_with("http") || cfg().web.open.iter().any(|h| h == words::site(words::host(&u))) { return; }
        let (me, id, h) = (self.me, self.tabs[i].id, words::host(&u).to_string());
        let Some(p) = &self.tabs[i].page else { return };
        if first { let css = shared(|s| s.hide.first(&h)); if !css.is_empty() { let _ = p.w.execute_script(&shield::dress(&css), |_, _| {}); } }
        let _ = p.w.execute_script(shield::LOOK, move |a, b| if api::result(a).is_ok() && b != 0 { let s = unsafe { PCWSTR(b as *const u16).to_string() }.unwrap_or_default(); if s.len() > 4 { tell(me, id, News::Answer(1, s)); } });
        self.tabs[i].dressed = u;
    }
    fn popup(&mut self, i: usize, p: api::Popup, d: api::Deferral) {
        let u = p.uri().unwrap_or_default();
        if words::foreign(&u) { let _ = d.complete(); return; }
        // Nobody has clicked: most of these are advertising
        if !p.is_user_initiated().unwrap_or(false) { let _ = d.complete(); self.tabs[i].asks.retain(|a| !matches!(a.what, What::Popup(_))); self.tabs[i].asks.push(Ask { text: format!("A window of {} was not opened", words::bare(words::host(&u))), yes: "Open it", no: "Good", what: What::Popup(u) }); if i == self.at { self.place(); } return self.paint(); }
        let behind = (win::down(VK_CONTROL) || win::down(VK_MBUTTON)) && !win::down(VK_SHIFT);
        let id = fresh();
        self.tabs.insert(i + 1, Tab { url: "about:blank".into(), title: words::host(&u).into(), popped: true, own: None, loads: true, popup: Some((p, d)), ..Tab::new(id) });
        if i < self.at { self.at += 1; }
        if behind { self.wake(i + 1); self.paint(); } else { self.show(i + 1); }
    }
    /// The menu of the page in our look, without what serves only Microsoft
    fn page_menu(&mut self, m: api::Menu, d: api::Deferral) {
        const NOT: [&str; 12] = ["share", "webSelect", "webCapture", "createQrCode", "sendTabToSelf", "readAloud", "print", "visualSearch", "imageEditor", "copilot", "collections", "openLinkInNewWindowAs"];
        let chosen = Rc::new(Cell::new(-1));
        let mut l: Vec<Item> = vec![];
        let Ok(items) = m.menu_items() else { let _ = d.complete(); return };
        for n in 0..items.count().unwrap_or(0) {
            let Ok(x) = items.get_value_at_index(n) else { continue };
            let (name, kind) = (x.name().unwrap_or_default(), x.kind().unwrap_or(0));
            if kind == 3 { if !l.is_empty() && l.last().is_some_and(|i| !i.text.is_empty()) { l.push(line()); } continue; }
            if kind == 4 || NOT.iter().any(|b| name.eq_ignore_ascii_case(b)) { continue; }
            let label = match name.as_str() { "openLinkInNewWindow" => "Open in a new tab".into(), _ => x.label().unwrap_or_default().replace('&', "") };
            if label.is_empty() { continue; }
            let (id, to) = (x.command_id().unwrap_or(-1), chosen.clone());
            let mut i = item(if kind != 0 && x.is_checked().unwrap_or(false) { sign::CHECK } else { "" }, label, move || to.set(id));
            if !x.is_enabled().unwrap_or(true) { i.act = None; }
            l.push(i);
        }
        while l.last().is_some_and(|i| i.text.is_empty()) { l.pop(); }
        if l.is_empty() { let _ = d.complete(); return; }
        let me = self.me.0 as isize;
        if let Some((_, old, _)) = self.menu.replace((m, d, chosen)) { let _ = old.complete(); }
        menu::show_until(l, win::pointer(), false, Some(Box::new(move || win::post(HWND(me as _), engine::NEWS, 1, 0))));
    }
    /// After the menu has closed, whatever was chosen
    fn menu_end(&mut self) { if let Some((m, d, c)) = self.menu.take() { if c.get() >= 0 { let _ = m.set_selected_command_id(c.get()); } let _ = d.complete(); self.give(); } }

    // Files
    fn fetch(&mut self, f: api::Fetch, d: api::Deferral) {
        let Ok(op) = f.download_operation() else { let _ = d.complete(); return };
        let path = f.result_file_path().unwrap_or_default();
        let id = fresh();
        let me = self.me;
        let _ = op.on_bytes_received_changed(move |_, _| tell(me, id, News::Step));
        let _ = op.on_state_changed(move |_, _| tell(me, id, News::Step));
        let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy().to_string();
        shared(|s| s.loads.insert(0, Load { id, name, path: path.clone(), url: op.uri().unwrap_or_default(), got: 0, total: op.total_bytes_to_receive().unwrap_or(-1), state: 0, why: 0, rests: false, op: Some(op) }));
        if cfg().web.ask { PENDING.with(|p| p.borrow_mut().insert(id, (f, d))); own::choose(self.me, id, Some(path)); } else { let _ = d.complete(); self.say("Saving"); }
    }
    fn step(&mut self, id: u32) {
        let done = shared(|s| { let l = s.loads.iter_mut().find(|l| l.id == id)?; let o = l.op.as_ref()?; (l.got, l.total, l.state, l.why) = (o.bytes_received().unwrap_or(l.got), o.total_bytes_to_receive().unwrap_or(l.total), o.state().unwrap_or(1), o.interrupt_reason().unwrap_or(0)); l.rests = l.why == 28; if let Ok(p) = o.result_file_path() && !p.is_empty() { l.name = Path::new(&p).file_name().unwrap_or_default().to_string_lossy().to_string(); l.path = p; }
            if l.state == 2 { l.op = None; } Some((l.state, l.name.clone(), l.why)) });
        match done { Some((2, n, _)) => self.say(format!("{n} is saved")), Some((1, _, 6 | 9)) => self.say("Not saved: this file is harmful"), Some((1, n, 1..=25)) => self.say(format!("{n} was not saved")), _ => {} }
        all(WM_NULL);
        self.paint();
    }

    // Answers to what a page asks
    fn answer(&mut self, yes: bool) {
        if self.tab().asks.is_empty() { return; }
        let a = self.tab_mut().asks.remove(0);
        match a.what {
            What::Permission(p, d, k) => { let _ = p.set_state(if yes { 1 } else { 2 }); let _ = p.set_saves_in_profile(!self.private && !(yes && matches!(k, 8 | 15))); let _ = d.complete(); }
            What::Popup(u) => if yes { self.add(Some(u), true, true); },
            What::External(u) => if yes { sys::start(&handed(&u), ""); },
            What::Leave => if yes { self.sure = true; win::post(self.me, WM_CLOSE, 0, 0); },
        }
        self.place();
        self.paint();
    }

    /// Tabs nobody looks at give their memory back: first they sleep, then they go and are loaded again when they are needed
    fn rest(&mut self) {
        let (at, away) = (self.at, unsafe { IsIconic(self.me) }.as_bool());
        let front = unsafe { GetForegroundWindow() };
        // A game: everything that makes no sound sleeps at once
        let game = !shared(|s| s.windows.contains(&(front.0 as isize))) && win::covered(&win::screen_of(self.me));
        let (tight, soon) = (free() < 1_300 << 20, cfg().web.sleep.max(1) as u64 * 60);
        let busy = shared(|s| s.loads.iter().any(|l| l.state == 0));
        for (n, t) in self.tabs.iter_mut().enumerate() {
            if t.sound || t.loads || !t.asks.is_empty() { continue; }
            let seen = n == at && t.own.is_none() && !away && !game;
            if seen { t.seen = Instant::now(); continue; }
            let long = t.seen.elapsed().as_secs();
            let Some(p) = &mut t.page else { continue };
            let http = t.url.starts_with("http");
            match stage(long, soon, cfg().web.gone as u64 * 60, Stands { tight, game, back: t.back, typed: t.typed, rests: p.rests }) {
                Stage::Goes if n != at && !busy && http => { let _ = p.c.close(); t.page = None; t.want = Some(t.url.clone()); }
                // First what would be lost with it, then it sleeps
                Stage::Sleeps if !p.rests => { p.rests = true; let _ = p.c.set_is_visible(false); let (me, id) = (self.me, t.id); let _ = p.w.execute_script(STATE, move |a, b| { let s = if api::result(a).is_ok() && b != 0 { unsafe { PCWSTR(b as *const u16).to_string() }.unwrap_or_default() } else { String::new() }; tell(me, id, News::Answer(2, s)); }); }
                Stage::Rests if !p.low => { p.low = true; let _ = p.w.set_memory_usage_target_level(1); }
                _ => {}
            }
        }
        shared(|s| s.past.save());
        if self.dirty { self.save(); }
    }
    fn save(&mut self) {
        self.dirty = false;
        if self.private || crate::DRY { return; }
        let l: Vec<(String, String)> = self.tabs.iter().filter(|t| t.url.starts_with("http") || t.url.starts_with("file")).map(|t| (t.url.clone(), t.title.clone())).collect();
        store::write("tabs.json", &Open { at: self.at.min(l.len().saturating_sub(1)), tabs: l });
    }
}
thread_local!(/** Files that wait for a place to be saved */ static PENDING: RefCell<HashMap<u32, (api::Fetch, api::Deferral)>> = RefCell::default());
/// The address to show while a page is on its way. A page can start to load the site of a bank and never finish, so only what the user typed is shown before it is there.
fn stands(open: &str, shown: &str, goes: &str, popped: bool) -> String {
    let same = |a: &str, b: &str| a.trim_end_matches('/') == b.trim_end_matches('/');
    if goes == "about:blank" || same(shown, goes) { shown.into() } else if !matches!(open, "" | "about:blank") { open.into() } else if popped { "about:blank".into() } else { goes.into() }
}
fn refuse(a: Ask) { if let What::Permission(p, d, _) = a.what { let _ = p.set_state(2); let _ = p.set_saves_in_profile(false); let _ = d.complete(); } }
/// Programs of Windows that were used for attacks are not started from a page, also not after a question
fn harmless(scheme: &str) -> bool { scheme.len() > 1 && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) && !["ms-", "search", "microsoft-"].iter().any(|b| scheme.starts_with(b)) && !["file", "shell", "javascript", "vbscript", "data", "http", "https", "ldap", "hcp", "its", "res", "mk", "jar", "ie.http", "cmd"].contains(&scheme) }
/// Only what a program registered for links, or "c:/x.exe" and names of files would be started as well
fn takes_links(scheme: &str) -> bool { [(sys::reg::Root::User, r"Software\Classes\"), (sys::reg::Root::Machine, r"Software\Classes\")].iter().any(|(r, k)| sys::reg::read(*r, &format!("{k}{scheme}"), "URL Protocol").is_some()) }
/// Quotes and spaces of a page must not become options of the program that is started
fn handed(url: &str) -> String { url.bytes().map(|b| if b.is_ascii_alphanumeric() || b"!#$%&'()*+,-./:;=?@[]_~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Whether something was typed that is not sent yet, and how far down the page is
const STATE: &str = "(()=>{const f=e=>e.tagName==='SELECT'?[...e.options].some(o=>o.selected!==o.defaultSelected):e.type==='checkbox'||e.type==='radio'?e.checked!==e.defaultChecked:e.type==='file'?e.files.length>0:e.value!==e.defaultValue;return ([...document.querySelectorAll('input:not([type=hidden]),textarea,select')].some(f)||[...document.querySelectorAll('[contenteditable=\"\"],[contenteditable=true]')].some(e=>e.innerText.trim())?1:0)+' '+Math.round(scrollY)})()";
/// Without an answer it counts as typed, so the tab stays
fn state_of(s: &str) -> (bool, i32) { match s.trim_matches('"').split_once(' ') { Some((t, y)) => (t != "0", y.parse().unwrap_or(0)), None => (true, 0) } }
#[derive(PartialEq, Debug)]
enum Stage { Stays, /** Gives back what it can do without */ Rests, Sleeps, /** Loaded again when somebody looks at it */ Goes }
struct Stands { /** Little memory is free */ tight: bool, game: bool, /** There is a way back, which would be lost */ back: bool, typed: bool, rests: bool }
/// What becomes of a tab nobody has looked at for `long` seconds
fn stage(long: u64, soon: u64, gone: u64, s: Stands) -> Stage {
    let gone = if s.tight { soon + 300 } else if s.back { gone.max(7200) } else { gone.max(soon) };
    if s.rests && !s.typed && long > gone { Stage::Goes } else if s.game || long > soon { Stage::Sleeps } else if long > 20 { Stage::Rests } else { Stage::Stays }
}
fn armed() { shared(|s| (s.arming, s.armed) = (false, Some(Instant::now()))); all(ARMED); }
fn ask_extensions(me: HWND, p: &api::Profile) { let _ = p.get_browser_extensions(move |a, b| if api::result(a).is_ok() && let Ok(l) = api::Extensions::of(b) { tell(me, 0, News::Extensions((0..l.count().unwrap_or(0)).filter_map(|n| l.get_value_at_index(n).ok()).collect())); }); }

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { self.hear(m, w, l) }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Field | Hit::FindField | Hit::Seek) => IDC_IBEAM, None => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}
