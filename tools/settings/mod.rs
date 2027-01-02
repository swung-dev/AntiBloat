//! Settings window, its own process.
mod kit;
mod browsers;
mod care;
mod cursor;
mod desk;
mod gallery;
mod hello;
mod idle;
mod looks;
mod more;
mod optimize;
mod pages;
pub mod pc;
mod read;
mod review;
mod templates;

use crate::{
    config::{self, OPTIONS, cfg},
    debloat::{allow, catalog::{CATALOG, Entry, GOALS, Level, Restart, Step, Way}, cleanup, engine::{Job, News, Running}, facts::{self, Facts}, journal::Record, measure::{self, Numbers}, packages, startup, steps::{How, Whom}},
    sys::{self, reg::{self, Root}},
    ui::{Glide, ask, draw::*, win::{self, DONE, View}},
};
use crate::ui::field::{BLINK, Did, EDIT, Field};
use std::collections::{BTreeMap, BTreeSet};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};

const SIZES: u32 = win::APP + 70; // w: place, l: bytes
const LISTED: u32 = win::APP + 71; // w: Box<Vec<Installed>>
const BACK: u32 = win::APP + 75; // Explorer was restarted, w: it is there again
const FOLLOWED: u32 = win::APP + 74; // w: Box<(String, Result<(), String>)>
const ASKING: u32 = win::APP + 77; // w: Box<Act>
const TOLD: u32 = win::APP + 76; // w: Box<read::Told>
const CLEANED: u32 = win::APP + 73; // w: bytes
const GOT: u32 = win::APP + 80; // w: Box<Result<(), String>>, a program has been fetched
const ASKED: u32 = win::APP + 81; // w: Box<Result<Option<News>, String>>
const HAVE: u32 = win::APP + 82; // w: Box<[BTreeSet<&str>; 2]>, programs that are here, and those of which a part is here
/// The shell changed something that is displayed here
pub const RENEW: u32 = win::APP + 83;
const CARE: u32 = win::APP + 84; // w: Box<care::News>
const LOOKED: u32 = win::APP + 86; // w: Box<Vec<cleanup::Item>>
const BINNED: u32 = win::APP + 87; // l: 1 if something stayed
const DRAWN: u32 = win::APP + 85; // a preview is ready
const PAINTED: u32 = win::APP + 79; // w: Box<String>, what became of the picture
const WORK: usize = 1;
const SOON: usize = 2;
const SEARCH: usize = 3;
const SHOWN: u32 = win::APP + 88; // w: Box<gallery::News>
/// Width of the page list, and of its icons alone in a narrow window
const NAV: f32 = 214.0;
const RAIL: f32 = 58.0;
const NARROW: f32 = 800.0;
/// As small as it gets. A small screen at 200 % has no more than that.
const LEAST: (f32, f32) = (640.0, 360.0);

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /** A row of the pages about this PC, and which of its buttons */ Row(usize, usize), /** The screen stays like this (false) or goes back */ PcBack(bool), /** Windows' own page */ PcMore(&'static str),
    Page(&'static str), /** Shows what a level does */ Show(Level), /** All harmless places of a group */ CleanAll(usize), /** To the entries of the debloater with what is typed in the search */ ToDebloat, /** The list of what a level changes, with nothing done yet */ Plan(Level), /** Asks first, see `question`, and does it after a yes */ Ask(Box<Act>), /** Mullvad */ Connect, OtherServer, Place(usize), Fold(usize), Level(Level), /** A goal of the page Optimize */ Aim(&'static str), /** The option of Hyper that goes with it */ Extra, /** How far the browsers are cleaned */ Browse(Level), BrowseOne(&'static str), /** Gives browsers their secure DNS back */ Mend, Pick(String), Lock(String), Unfold(String), Review, Cancel, Apply, /** The same job once more */ Retry, /** Windows' own page for restore points */ Points, Sure, /** Protection may be turned off */ Unsafe, /** Opens Windows Security */ Tamper, Point, UndoEntry(String), /** Everything that is left of one run, by its time */ UndoRun(String), UndoAll, Again,
    Start(usize), /** hCord uses Discord's native program */ Native(bool), /** A program in the background: ends it, empty for all that nobody needs */ End(String), /** It stays closed, or no longer */ Keep(String), /** A file of the user becomes the mouse pointer */ OwnPointer, /** A service or task of another program: its tick, and all that are ticked */ Helper(String), Helpers, Clean(usize), CleanGo, /** Look through files: 0 installers, 1 large ones, 2 duplicates */ See(usize), SeeTick(usize), SeeGo, SeeBack, /** Shows it in its folder */ SeeOpen(usize), Uninstall(usize), Opt(&'static str, String), /** What a picture costs Windows, see `sys::composer` */ Drawing, /** A new drawing process of Windows */ Renew, /** What was remembered about the use of programs */ Forget, Slide(&'static str), Reset(&'static str), Shell(bool), Type(&'static str), Clear, Explorer, Pc, Store(String), Close, Install, /** Repository */ Source, /** Puts our programs on the list of Windows Security */ Allow, /** The files that could not be saved until then */ Waiting, /** Windows' page for default apps */ Defaults, /** Opens one of our apps */ Own(&'static str), Follow(usize), /** What was put into Spotify goes out of it */ Unspice, SaveLook, WearOwn(usize), KeepOwn(usize), DropOwn(usize), CopyOwn(usize), Undrop, LookBefore, NextWall, /** Chosen wallpaper: block, open its page, save a copy */ NeverWall, WallPage, KeepWall, /** Page of the wallpaper */ WallTab(usize), Shelf(&'static str), /** Makes one of the gallery the wallpaper */ Hang(usize), Like(usize), LikeThis, MoreWalls, /** Back to the picture of the user */ Mine, Workshop, CopyLook, PasteLook, TakeLook, LeaveLook, BackLook, Postcard, Wish(usize), /** Ready-made set of programs */ Set(usize), GetGo, Upgrade, Folder(u8), /** Shows the text of a report, sends it on its way, or does not */ Report, SendReport, NoReport, /** The browser clears what it keeps */ ClearWeb, Fresh, /** The page of the newest version */ Release, CopyPick, PastePick, Proof, /** Part of the bar, for dragging */ Part(usize), /** First run */ Step(usize), Space, Leave(usize), /** Permission and app */ May(usize, usize), /** Setup file */ Along(usize), /** First run finished. 1: also quit. */ Done(u8), Scene(usize, usize), DropRule(usize), Nothing,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Open, Part, Ours, /** Set before Hyper */ Already, NotHere }
pub struct Installed { title: String, maker: String, how: Remove }
enum Remove { Package(String), Command(String) }

#[derive(Default)]
struct Work { running: Option<Running>, /** Windows asks for permission right now */ asks: bool, /** When it began, as in the journal */ since: String, /** To try once more what never began */ again: Option<Job>, total: usize, done: usize, now: String, said: Vec<(bool, String)>, freed: u64, /** Processes before and after */ count: Option<(usize, usize)>, end: Option<News>, stores: Vec<String> }
impl Work {
    fn on(now: &str) -> Work { Work { total: 1, now: now.into(), ..Work::default() } }
    /// It never began, and this is why
    fn not(why: String) -> Work { Work { said: vec![(false, why)], end: Some(News::End { made: 0, undone: 0, failed: 0, store: 0, explorer: false, pc: false }), ..Work::on("") } }
}

pub struct Settings {
    pc: pc::Pc, /** Controlled folder access, how many files wait for it, and whether this copy is installed */ guard: (allow::Stand, usize, bool),
    /** Apps with their own theme, and the last result */ follow: Vec<sys::follow::App>, told: Option<(String, Result<(), String>)>, asking: bool,
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, page: &'static str, scroll: Glide, /** A new page slides in, 1: from below */ come: Glide, side_of: f32, gallery: gallery::Gallery, tall: f32, hots: Vec<(Rect, Act)>, /** The part that scrolls */ body: Rect, hover: Option<Act>, /** Reached with Tab, and whether that is in the page: some things can be pressed there and in the list beside it */ focus: Option<(Act, bool)>, pressed: Option<Act>, slide: Option<(&'static str, f32)>,
    /** This PC was read once, and is being read now */ /** The first questions about the desktop were opened from here, so they end here */ inside: bool, /** What would be reported, until somebody has seen it */ report: Option<String>, ready: bool, reading: bool, /** Questions without an answer yet */ waits: u32, /** How often it is still looked for the desktop that is starting or ending */ shell_due: u8, /** The choice begins anew with what is read next */ anew: bool, /** What each step of an entry is right now */ how: BTreeMap<&'static str, Vec<How>>, /** Windows makes restore points here. `None`: it does not say */ points: Option<bool>, /** Entries of the review, also those that were taken out again */ list: Vec<&'static str>, /** What each step of the review finds now */ old: Vec<(&'static Step, String)>, drawing: read::Drawing,
    facts: Facts, states: BTreeMap<&'static str, State>, pick: BTreeSet<&'static str>, open: BTreeSet<String>, review: bool, /** Danger confirmed */ sure: bool, unsafe_ok: bool, point: bool, /** When Windows started, see `crate::started` */ started: String, records: Vec<Record>, /** Number of entries that came back */ returned: usize, work: Option<Work>,
    now: Numbers, first: Numbers, startup: Vec<startup::Program>, sizes: Vec<Option<cleanup::Sum>>, /** Places that need administrator rights, cleaned after the others */ then: Vec<String>, look: Option<care::Look>, clean: BTreeSet<usize>, installed: Option<Vec<Installed>>, typing: &'static str, find: Field, /** Looks through all settings */ seek: Field, /** Shown on the first page */ level: Option<Level>, hex: Field, leaving: Option<care::Leaving>, setup: Option<care::Setup>, rights: Vec<crate::debloat::rights::Right>, step: usize, /** Open text option */ words: Field, /** Dragged part and the new order */ part: Option<(usize, Vec<String>)>, tiny: bool,
    /** Chosen goal, and the one that fits this PC */ goal: &'static str, suits: &'static str, extra: bool, depth: Level, /** Processes and memory of each browser */ running: Vec<(usize, u64)>, /** Services and tasks of other programs, those that are ticked, and whether the list of changes has them too */ helpers: Vec<crate::debloat::helpers::Helper>, helping: BTreeSet<String>, helped: bool, /** Programs without a window */ behind: Vec<sys::idle::Behind>, gone_by_itself: Vec<sys::idle::Ended>, boosted: Option<crate::shell::boost::Last>,
    offered: Option<looks::Offered>, mine: Option<looks::Offered>, note: Option<String>,
    wish: BTreeSet<usize>, have: BTreeSet<&'static str>, /** Only a part of it is here */ half: BTreeSet<&'static str>, getting: Option<more::Getting>, fresh: Option<Result<Option<sys::fresh::News>, String>>, /** Deleted template, to bring it back */ gone: templates::Gone, /** Option that was refused, and why */ clash: Option<(&'static str, &'static str)>,
    places: crate::shell::vpn::Places, /** Scroll position and range of the page list */ side: Glide, side_most: std::cell::Cell<f32>, /** Area under the pointer while only its icon is shown, and how low it is */ tip: std::cell::Cell<Option<(&'static str, f32)>>, /** Wallpaper preview */ shown: Option<(String, std::rc::Rc<Image>)>,
}

/// Id, name, icon
pub const PAGES: &[(&str, &str, &str)] = {
    use crate::ui::sign::*;
    &[("home", "Home", HOME), ("new", "What's new", "\u{E789}"), ("debloat", "Debloat", SHIELD), ("browsers", "Browsers", "\u{E774}"), ("optimize", "Optimise", "\u{EC4A}"), ("idle", "Background", "\u{E823}"), ("apps", "Apps", APPS), ("startup", "Startup", START), ("get", "Get apps", "\u{E896}"), ("clean", "Clean up", BROOM), ("rights", "App permissions", "\u{E8D7}"), ("history", "History and undo", HISTORY),
      ("", "Tools", ""), ("tools", "Tools", TOOLS), ("desktop", "Desktop", SCREEN), ("templates", "Templates", "\u{F246}"), ("look", "Look", PAINT), ("cursor", "Cursor", "\u{E8B0}"), ("wall", "Wallpaper", "\u{E91B}"), ("desk", "On the wallpaper", "\u{E121}"), ("bar", "Bar", ""), ("dock", "Dock", ""), ("launcher", "Start", SEARCH), ("windows", "Windows", "\u{E737}"), ("scenes", "Scenes", "\u{E81E}"), ("files", "Files", FOLDER), ("keys", "Keys", KEYS), ("link", "Spotify", "\u{E8D6}"), ("vpn", "Mullvad VPN", LOCK), ("system", "Settings", GEAR), ("trust", "Privacy", "\u{E946}"),
      ("", "This PC", ""), ("screens", "Screens", "\u{E7F4}"), ("graphics", "Graphics", "\u{E950}"), ("drivers", "Drivers", "\u{E90F}"), ("sound", "Sound", "\u{E767}"), ("network", "Network", "\u{E774}"), ("bluetooth", "Bluetooth", "\u{E702}"), ("power", "Power", "\u{E945}"), ("devices", "Mouse and keyboard", "\u{E962}")]
};
const TOOLS: &str = "\u{EC7A}";
/// What the sidebar shows: name, icon, and the pages in it as tabs. Areas without a page that is `there` are left out.
pub const AREAS: &[(&str, &str, &[&str])] = {
    use crate::ui::sign::*;
    &[("Home", HOME, &["home"]), ("Debloat", SHIELD, &["debloat", "browsers", "rights"]), ("Optimise", "\u{EC4A}", &["optimize", "idle"]), ("Apps", APPS, &["apps", "startup", "get"]), ("Clean up", BROOM, &["clean"]), ("History and undo", HISTORY, &["history"]), ("This PC", "\u{E977}", &["screens", "graphics", "drivers", "sound", "network", "bluetooth", "power", "devices"]),
      ("Tools", TOOLS, &["tools", "files"]), ("Desktop", "", &["desktop"]), ("Look", PAINT, &["look", "cursor", "templates", "wall", "desk"]), ("Bar and Start", "\u{E90E}", &["bar", "dock", "launcher"]), ("Windows and keys", KEYS, &["windows", "scenes", "keys"]), ("Music and VPN", NOTE, &["link", "vpn"]), ("Hyper-Suite", GEAR, &["system", "trust", "new"])]
};
/// The areas with something in them, and the page each one opens with
fn areas() -> impl Iterator<Item = (&'static str, &'static str, &'static [&'static str], &'static str)> { AREAS.iter().filter_map(|a| Some((a.0, a.1, a.2, *a.2.iter().find(|p| there(p))?))) }
/// The options most people look for. The others of the page are behind one line.
fn first(page: &str) -> Option<&'static [&'static str]> {
    Some(match page {
        "look" => &["theme", "light_from", "light_to", "accent", "color_all", "corners", "material", "font", "icon_style"],
        "bar" => &["bar", "bar_edge", "bar_shape", "bar_windows", "bar_height", "bar_media", "bar_stats", "bar_tray", "weather", "weather_place"],
        "dock" => &["dock", "dock_edge", "dock_hide", "dock_size", "dock_start", "dock_zoom", "dock_bin"],
        "launcher" => &["win_key", "launcher_place", "find_files", "find_web", "web_search", "start_sort"],
        "files" => &["files_dock", "files_viewer", "notepad", "files_view", "files_ext", "files_hidden", "files_details"],
        "keys" => &["key_panel", "key_find", "key_files", "key_run", "key_tasks", "key_snip"],
        "windows" => &["key_overview", "alt_tab", "zones", "arrange_auto"],
        _ => return None,
    })
}
#[cfg(test)]
thread_local!(static DESK: std::cell::Cell<bool> = const { std::cell::Cell::new(true) });
/// Whether our own bar, dock and Start are in use. Many options are only about them.
pub fn desktop() -> bool { #[cfg(test)] { DESK.get() } #[cfg(not(test))] { !win::hub().is_invalid() || cfg().on("desktop") } }
/// Hides pages that would do nothing right now
pub fn there(page: &str) -> bool {
    static VPN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(sys::mullvad::here);
    match page { "vpn" => desktop() && *VPN, "templates" | "wall" | "desk" | "bar" | "dock" | "launcher" | "windows" | "scenes" | "keys" | "link" => desktop(), _ => true }
}
/// Options that only the desktop carries out
const OF_THE_DESKTOP: [&str; 22] = ["autostart", "colors_from", "look_apps", "look_consoles", "look_wallpaper", "icon_style", "screen_corners", "trail", "trail_strong", "material", "solid", "borders", "style", "files_dock", "files_pick", "boost", "boost_apps", "idle", "lean", "history", "watch_start", "meter"];
fn works(key: &str) -> bool { desktop() || !OF_THE_DESKTOP.contains(&key) && key != "watch" }

pub fn run(page: &str) {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    // "keep": last step of the first run, for people who are only trying it
    let hello = match page { "hello" => Some(0), "keep" => Some(hello::STEPS - 1), _ => None };
    let page = if hello.is_some() { Some("hello") } else { PAGES.iter().map(|p| p.0).find(|p| !p.is_empty() && *p == page) };
    // Single window. A second start switches the page and brings it to the front.
    if !crate::first("Hyper.Settings") && let Some(h) = win::other("Hyper.Settings") {
        let n = match hello { Some(step) => PAGES.len() + 1 + step, None => page.and_then(|p| PAGES.iter().position(|x| x.0 == p)).map_or(0, |n| n + 1) }; win::post(h, win::APP + 72, n, 0); return win::call_over(h);
    }
    let s = win::screen_at(win::pointer());
    let (w, h) = ((1080.0 * s.scale) as i32, (740.0 * s.scale) as i32);
    let (w, h) = (w.min(s.work.right - s.work.left), h.min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let v = Settings { step: hello.unwrap_or(0), ..Settings::new(page.unwrap_or("home"), s.scale) };
    let style = win::Style { class: "Hyper.Settings", title: "Hyper-Suite", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = match win::open(v, style) { Ok(x) => x, Err(e) => return crate::log(&format!("settings: {e}")) };
    {
        let mut v = v.borrow_mut();
        v.me = h;
        v.listen();
        v.read();
        v.opened();
        v.ask_for_news();
        v.frame_colors();
        v.resize();
        v.paint();
    }
    unsafe { let _ = ShowWindow(h, SW_SHOWNORMAL); }
    win::focus(h);
    win::run(|m| {
        if m.message != ASKING || m.hwnd != h { return false; }
        // Not inside a message of the window: it draws and hears its threads while the question is open
        let a = *unsafe { Box::from_raw(m.wParam.0 as *mut Act) };
        let ((title, text, verb), t) = (v.borrow().question(&a), std::time::Instant::now());
        // Nobody reads and answers that fast: it was the second half of a double click
        if ask::sure(h, &title, &text, verb) && t.elapsed().as_millis() > 400 { v.borrow_mut().act(a); }
        true
    });
    win::forget();
}

impl Settings {
    fn new(page: &'static str, scale: f32) -> Settings {
        let mut v = Settings {
            pc: Default::default(), guard: (allow::Stand::Off, 0, false),
            inside: false, report: None, ready: false, reading: false, waits: 0, shell_due: 0, anew: false, how: BTreeMap::new(), points: None, list: vec![], old: vec![], drawing: Default::default(), body: Rect::default(), goal: GOALS[0].0, suits: "", extra: true, depth: Level::Recommended, running: vec![], helpers: vec![], helping: BTreeSet::new(), helped: false, behind: vec![], gone_by_itself: vec![], boosted: None, places: crate::shell::vpn::Places::new(1e6), shown: None, come: Glide::at(1.0), side_of: 1.0, gallery: Default::default(), side: Glide::at(0.0), side_most: Default::default(), tip: Default::default(), follow: vec![], told: None, asking: false,
            me: HWND::default(), scale, w: 0.0, h: 0.0, surface: Surface::default(), page, scroll: Glide::at(0.0), tall: 0.0, hots: vec![], hover: None, focus: None, pressed: None, slide: None,
            facts: Facts::new(), states: BTreeMap::new(), pick: BTreeSet::new(), open: BTreeSet::new(), review: false, sure: false, unsafe_ok: false, point: true, records: vec![], started: if crate::DRY { String::new() } else { crate::started() }, returned: 0, work: None,
            now: Numbers::default(), first: Numbers::default(), startup: vec![], sizes: vec![None; cleanup::PLACES.len()], then: vec![], look: None, clean: BTreeSet::new(), installed: None, level: None, seek: Field::default(), typing: "", find: Field::default(), leaving: None, setup: None, rights: vec![], step: 0, words: Field::default(), part: None, hex: Field::only(|c| c.is_ascii_hexdigit().then(|| c.to_ascii_uppercase()), 6), tiny: false, offered: None, mine: None, note: None, wish: BTreeSet::new(), have: BTreeSet::new(), half: BTreeSet::new(), getting: None, fresh: None, clash: None, gone: None,
        };
        // The window is there first, and hears later what this PC is like. Tests wait for it.
        if crate::DRY { v.read(); if matches!(page, "system" | "idle" | "look") { v.opened(); } }
        v
    }
    fn frame_colors(&self) { crate::ui::caption(self.me); }
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.side_to();
        self.surface.size(r.right, r.bottom);
    }
    fn state(&self, id: &str) -> State { self.states.get(id).copied().unwrap_or(State::NotHere) }
    /// Reason why an entry is locked on this PC
    fn kept(&self, e: &Entry) -> Option<&'static str> { e.keep.iter().find(|k| self.facts.get(k.as_str()) == Some(&true)).map(|k| facts::reason(k)) }
    fn locked(&self, e: &Entry) -> bool { cfg().locked.contains(&e.id) }
    /// Windows would ignore the change
    fn blocked(&self, e: &Entry) -> bool { e.keep.iter().any(|k| k == "tamper") && self.facts.get("tamper") == Some(&true) && self.state(&e.id) != State::Ours }
    fn may(&self, e: &Entry) -> bool { !self.locked(e) && !self.blocked(e) && !matches!(self.state(&e.id), State::NotHere | State::Already) }

    /// Preselects a level. Leaves "by hand" entries and things in use alone, and never chooses what turns off protection or updates.
    fn choose(&mut self, l: Level) {
        for e in &CATALOG.entries {
            if !self.may(e) || e.level == Level::Hand && !e.guarded() { continue; }
            if e.level <= l && !e.guarded() && self.kept(e).is_none() && !self.taken(e) { self.pick.insert(&e.id); } else if self.state(&e.id) == State::Open { self.pick.remove(e.id.as_str()); }
        }
        self.bring_along();
    }
    /// Click again to deselect
    fn toggle(&mut self, id: &str) {
        let Some(e) = CATALOG.get(id).filter(|e| !self.locked(e)) else { return };
        if self.pick.remove(e.id.as_str()) { return; }
        for o in CATALOG.entries.iter().filter(|o| o.against(e)) { self.pick.remove(o.id.as_str()); }
        if self.may(e) { self.pick.insert(&e.id); }
    }
    fn to_make(&self) -> Vec<&'static Entry> { CATALOG.entries.iter().filter(|e| self.pick.contains(e.id.as_str()) && matches!(self.state(&e.id), State::Open | State::Part) && self.may(e) && self.aimed(e)).collect() }
    fn to_undo(&self) -> Vec<&'static Entry> { CATALOG.entries.iter().filter(|e| !self.pick.contains(e.id.as_str()) && matches!(self.state(&e.id), State::Ours | State::Part) && self.aimed(e)).collect() }
    /// Entries that were changed after Windows started and need a restart
    fn waiting(&self, started: &str) -> Vec<&'static Entry> { CATALOG.entries.iter().filter(|e| e.restart == Restart::Pc && self.records.iter().any(|r| r.entry == e.id && r.run.as_str() > started)).collect() }
    /// Defender stays on although other protection was turned off by hand
    fn still_on(&self) -> bool { CATALOG.get("security.defender").is_some_and(|e| self.blocked(e)) && CATALOG.entries.iter().any(|e| e.guarded() && matches!(self.state(&e.id), State::Ours | State::Part)) }
    fn taken(&self, e: &Entry) -> bool { CATALOG.entries.iter().any(|o| o.against(e) && self.pick.contains(o.id.as_str())) }
    /// What a level would still change here
    fn rest(&self, l: Level) -> Vec<&'static Entry> { CATALOG.entries.iter().filter(|e| e.level <= l && !e.guarded() && matches!(self.state(&e.id), State::Open | State::Part) && self.may(e) && self.kept(e).is_none() && !self.taken(e)).collect() }
    fn left(&self, l: Level) -> usize { self.rest(l).len() }
    /// Services and tasks of other programs that are ticked. In the list of changes only those that are shown there.
    fn help(&self) -> Vec<String> { self.helpers.iter().filter(|h| self.helping.contains(&h.id) && (!self.review || h.need == crate::debloat::helpers::Need::Nobody)).map(|h| h.id.clone()).collect() }
    /// Those that a level takes along: nobody on this PC needs them
    fn idle_helpers(&self, l: Level) -> usize { if l < Level::Recommended { 0 } else { self.helpers.iter().filter(|h| h.need == crate::debloat::helpers::Need::Nobody).count() } }

    /// Windows asks for permission, on a thread: until somebody has answered, this window goes on drawing
    fn begin(&mut self, job: Job) {
        self.work = Some(Work { asks: true, since: crate::stamp(), again: Some(job.clone()), ..Work::on("Windows asks for your permission") });
        self.scroll.jump(0.0);
        if crate::DRY { return; }
        self.ask_as(COINIT_APARTMENTTHREADED, move || read::Told::Began(Running::start(job)));
    }
    fn hear(&mut self) {
        let Some(w) = &mut self.work else { return win::stop(self.me, WORK) };
        let Some(r) = &mut w.running else { return win::stop(self.me, WORK) };
        let (news, over) = r.news();
        for n in news {
            match n {
                News::Begin { steps, .. } => w.total = steps.max(1),
                News::Entry { id } => w.now = CATALOG.title(&id).into(),
                News::Step => w.done += 1,
                News::Said { good, text } => w.said.push((good, text)),
                News::Store { family } => w.stores.push(family),
                News::Freed { bytes } => w.freed += bytes,
                News::Count { before, after } => w.count = Some((before, after)),
                // `Running` has kept it already
                News::Allowed { .. } => {}
                News::End { .. } => w.end = Some(n),
            }
        }
        if over && w.end.is_none() { w.said.push((false, "The part with administrator rights ended too early. What it has changed until then stands under History and can be undone there.".into())); w.end = Some(News::End { made: 0, undone: 0, failed: 1, store: 0, explorer: false, pc: false }); }
        if w.end.is_some() {
            w.running = None;
            win::stop(self.me, WORK);
            self.review = false;
            self.anew = true;
            self.read();
            self.sizes = vec![None; cleanup::PLACES.len()];
            self.clean.clear();
            if self.page == "clean" { self.measure_places(); }
            if self.page == "system" { self.look_at_guard(); }
        }
        self.paint();
    }
    fn measure_places(&self) {
        let me = self.me.0 as isize;
        if crate::DRY { return; }
        // A few at a time, some of them have to look through a lot
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        NEXT.store(0, std::sync::atomic::Ordering::SeqCst);
        // Behind everything else, and never on more than half of the cores
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        for _ in 0..threads { std::thread::spawn(move || { unsafe { use windows::Win32::System::Threading::*; let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST); } while let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst) && let Some(p) = cleanup::PLACES.get(n) { win::post(HWND(me as _), SIZES, n, Box::into_raw(Box::new(cleanup::size(p.id))) as isize); } }); }
    }
    fn look_for_apps(&self) {
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let l: Vec<String> = installed().into_iter().map(|i| i.title.to_lowercase()).collect();
            let have = more::here(&l);
            win::post(HWND(me as _), HAVE, Box::into_raw(Box::new(have)) as usize, 0);
        });
    }
    fn list_apps(&self) {
        let me = self.me.0 as isize;
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } win::post(HWND(me as _), LISTED, Box::into_raw(Box::new(installed())) as usize, 0); });
    }
    /// Row height, tighter in low windows
    fn side_step(&self) -> f32 { ((self.h - 104.0 - 42.0) / areas().count() as f32).clamp(26.0, 39.0) }
    fn narrow(&self) -> bool { self.w < NARROW }
    fn nav_wide(&self) -> f32 { if self.narrow() { RAIL } else { NAV } }
    /// Scrolls the current page into view
    fn side_to(&mut self) {
        let Some(n) = areas().position(|a| a.2.contains(&self.page)) else { return };
        let (step, room) = (self.side_step(), self.h - 144.0);
        let y = 4.0 + n as f32 * step;
        self.side.jump(self.side.now().clamp((y + step - room).clamp(0.0, y), y));
    }
    /// The listener only runs while the page is open
    fn listen(&mut self) { let on = self.page == "vpn"; sys::mullvad::want(on, self.me, crate::shell::VPN); if on { self.places = crate::shell::vpn::Places::new(1e6); self.places.begin(self.me); } }
    /// The new page slides in, from below if it is further down in the list
    fn turn(&mut self, side: f32) { if win::visible(self.me) { self.side_of = side; self.come.jump(0.0); self.come.slide(1.0, 480.0); win::animate(self.me); } }
    fn go(&mut self, page: &'static str) {
        let at = |p: &str| PAGES.iter().position(|x| x.0 == p);
        crate::ui::wall::rest();
        if page != self.page { self.turn(if at(page) > at(self.page) { 1.0 } else { -1.0 }); }
        let from = std::mem::replace(&mut self.page, page);
        self.listen();
        self.side_to();
        self.review = false;
        self.look = None;
        if page != "wall" { self.gallery = Default::default(); }
        if page != "templates" { templates::rest(); }
        self.find.clear();
        self.seek.clear();
        self.write_in("");
        self.scroll.jump(0.0);
        (self.note, self.report, self.focus) = (None, None, None);
        if self.work.as_ref().is_some_and(|w| w.end.is_some()) { self.work = None; }
        if page == "new" { config::change(|c| c.seen_news = env!("CARGO_PKG_VERSION").into()); }
        // What was chosen by hand on the debloater is still chosen when somebody comes back to it
        match page { "history" | "home" => self.settle(), "debloat" if matches!(from, "optimize" | "browsers") => self.settle(), "optimize" => self.aim(self.goal), "browsers" => self.browse_to(self.depth), _ => {} }
        if matches!(page, "home" | "debloat" | "history" | "optimize" | "browsers" | "startup") { self.read(); }
        self.opened();
    }
    /// What a page wants to know when it is opened, beside `read`
    fn opened(&mut self) {
        self.pc_open();
        match self.page { "system" => self.look_at_guard(), "wall" => { sys::walls::again(); self.look_at_wall(); self.open_gallery(); } "look" => self.ask(|| read::Told::Follow(sys::follow::all())), "link" => self.soon(), "clean" => self.measure_places(), "get" => self.look_for_apps(), "rights" => self.ask(|| read::Told::Rights(crate::debloat::rights::list(), None)), "apps" => self.list_apps(), "idle" => self.look_behind(), "browsers" => self.count_browsers(), _ => {} }
    }
    fn set(&mut self, key: &'static str, v: &str) {
        if key == "autostart" { crate::install::autostart(v == "on"); }
        config::change(|c| c.pick(key, v));
        Self::point(key);
        self.announce();
        self.frame_colors();
    }
    /// Tells the shell to reload its settings
    fn announce(&self) {
        if crate::DRY { return; }
        unsafe { win::post(win::hub(), RegisterWindowMessageW(&HSTRING::from("Hyper.Changed")), 0, 0); }
        // Without the desktop nobody else hands the colours on to the browser
        if win::hub().is_invalid() { std::thread::spawn(crate::fox::look); }
    }

    /// What is asked before something that is lost or cannot be stopped: the question, what it means, and the verb on the button
    fn question(&self, a: &Act) -> (String, String, &'static str) {
        let apps = |ids: &BTreeSet<&str>| if ids.iter().filter_map(|i| CATALOG.get(i)).any(|e| e.way() != Way::Exact) { " Removed apps may have to come from the Microsoft Store." } else { "" };
        let undo = |ids: BTreeSet<&str>| (if ids.len() == 1 { "Undo this change?".into() } else { format!("Undo these {} changes?", ids.len()) }, format!("Windows is as it was before them. Windows asks for your permission next.{}", apps(&ids)), "Undo");
        match a {
            Act::UndoAll => { let (title, text, verb) = undo(self.records.iter().map(|r| r.entry.as_str()).collect()); (title, text + " The switches on the page Startup stay as they are.", verb) }
            Act::UndoRun(run) => undo(self.records.iter().filter(|r| r.run == *run).map(|r| r.entry.as_str()).collect()),
            Act::Apply => { let l = self.for_good(); (if l.len() == 1 { format!("Remove {} for good?", l[0]) } else { "Remove these for good?".into() }, format!("This is about: {}. They may hold something that is saved nowhere else, and that is gone then. Apps are removed for every account of this PC.", l.join(", ")), "Remove") }
            Act::Helpers => { let l: Vec<&str> = self.helpers.iter().filter(|h| self.helping.contains(&h.id)).map(|h| h.title.as_str()).collect(); (if l.len() == 1 { format!("Switch {} off?", l[0]) } else { format!("Switch {} off?", l.len()) }, format!("{}. The programs stay, and one that needs its service can still start it. History can undo this. Windows asks for your permission next.", l.join(", ")), "Switch off") }
            Act::Pc => ("Restart the PC now?".into(), "Save your work first. What is not saved in open programs is lost.".into(), "Restart"),
            Act::Uninstall(n) => (format!("Remove {}?", self.installed.as_ref().and_then(|l| l.get(*n)).map_or("this app", |i| &i.title)), "What is saved only inside the app is gone. The app itself can be installed again from the Microsoft Store.".into(), "Remove"),
            Act::CleanGo => ("Clean up for good?".into(), format!("This cannot be undone. Ticked as well: {}.", self.clean.iter().map(|n| &cleanup::PLACES[*n]).filter(|p| !p.pick).map(|p| p.title).collect::<Vec<_>>().join(", ")), "Clean up"),
            Act::Renew => ("Refresh the screen now?".into(), "The screen is black for a moment and your programs stay open. Save your work first: in rare cases Windows signs you out.".into(), "Refresh"),
            Act::Forget => ("Delete what was noted about your use?".into(), "The log, how long apps were used, what you opened last, and where windows and folders were. Your settings and texts stay.".into(), "Delete"),
            Act::Reset(p) => (format!("Reset \u{22}{}\u{22}?", PAGES.iter().find(|x| x.0 == *p).map_or("", |x| x.1)), "All settings of this page go back to how they were at the start.".into(), "Reset"),
            Act::Scene(9, n) => (format!("Delete the scene {}?", cfg().scenes.get(*n).map_or("", |s| &s.name)), "Your windows and settings stay as they are now.".into(), "Delete"),
            _ => ("Go on?".into(), String::new(), "Go on"),
        }
    }

    fn act(&mut self, a: Act) {
        if crate::DRY && matches!(a, Act::Apply | Act::Retry | Act::Points | Act::Renew | Act::Forget | Act::SendReport | Act::ClearWeb | Act::Mend | Act::UndoEntry(_) | Act::UndoRun(_) | Act::UndoAll | Act::Again | Act::Start(_) | Act::CleanGo | Act::SeeGo | Act::SeeOpen(_) | Act::Uninstall(_) | Act::Shell(_) | Act::Unspice | Act::Explorer | Act::Pc | Act::Store(_) | Act::Install | Act::Source | Act::Defaults | Act::Allow) { return; }
        self.clash = None;
        match a {
            Act::Page(p) => self.go(p),
            // The question is asked where this window is free to go on, see `run`
            Act::Ask(a) => if crate::DRY { let (title, text, verb) = self.question(&a); if ask::sure(self.me, &title, &text, verb) { self.act(*a); } } else { win::post(self.me, ASKING, Box::into_raw(a) as usize, 0); },
            Act::Plan(l) => { self.settle(); self.choose(l); self.act(Act::Review); self.helped = l >= Level::Recommended; }
            Act::OwnPointer => self.own_pointer(),
            Act::Helper(id) => if !self.helping.remove(&id) { self.helping.insert(id); },
            Act::Helpers => { let helpers = self.help(); self.begin(Job { helpers, ..Default::default() }); }
            Act::Retry => if let Some(j) = self.work.as_ref().and_then(|w| w.again.clone()) { self.begin(j); },
            Act::Points => sys::start(&sys::system("SystemPropertiesProtection.exe").to_string_lossy(), ""),
            Act::Drawing => self.measure_drawing(), Act::Renew => self.renew_drawing(),
            Act::Forget => self.forget(),
            Act::Row(row, n) => self.pc_act(row, n), Act::PcBack(undo) => self.pc_back(undo), Act::PcMore(p) => sys::start(p, ""),
            Act::Connect => self.places.turn(), Act::OtherServer => self.places.other(), Act::Place(n) => self.places.choose(n), Act::Fold(n) => self.places.fold(n, None),
            Act::Level(l) => { (self.page, self.focus, self.level) = ("debloat", None, Some(l)); if l == Level::Minimal { self.open.insert("group:security".into()); } self.scroll.jump(0.0); self.choose(l); }
            Act::Aim(g) => self.aim(g),
            Act::Extra => self.extra ^= true,
            Act::Browse(l) => self.browse_to(l), Act::BrowseOne(b) => self.browse_one(b),
            Act::Mend => { let make = self.broken().iter().map(|e| e.id.clone()).collect(); self.begin(Job { make, ..Default::default() }); }
            Act::Pick(id) => { self.toggle(&id); self.bring_along(); }
            Act::Lock(id) => { if let Some(e) = CATALOG.get(&id) { if self.state(&id) == State::Open { self.pick.remove(e.id.as_str()); } config::change(|c| if let Some(n) = c.locked.iter().position(|x| *x == id) { c.locked.remove(n); } else { c.locked.push(id) }); } }
            Act::Unfold(id) => if !self.open.remove(&id) { self.open.insert(id); },
            Act::Sure => self.sure ^= true,
            Act::Unsafe => self.unsafe_ok ^= true,
            Act::Allow => self.begin(Job { make: vec![allow::ID.into()], ..Default::default() }),
            Act::Waiting => sys::ourselves(&format!("--files \"{}\"", crate::waiting::folder().display())),
            Act::Tamper => sys::start("windowsdefender://threatsettings", ""),
            Act::Review => { self.turn(1.0); (self.review, self.helped) = (true, false); self.list = self.to_make().into_iter().chain(self.to_undo()).map(|e| e.id.as_str()).collect(); self.old.clear(); self.look_at_old(); self.focus = None; (self.sure, self.unsafe_ok) = (false, false); self.scroll.jump(0.0); }
            Act::Cancel => { self.turn(-1.0); self.review = false; self.focus = None; self.scroll.jump(0.0); }
            Act::Point => self.point ^= true,
            Act::Apply => { if let Some((key, _)) = self.bonus().filter(|_| self.extra) { self.set(key, "on"); } let j = Job { make: self.to_make().iter().map(|e| e.id.clone()).collect(), undo: self.to_undo().iter().map(|e| e.id.clone()).collect(), restore_point: self.point, unprotect: self.unsafe_ok, helpers: if self.helped { self.help() } else { vec![] }, ..Default::default() }; self.begin(j); }
            Act::UndoEntry(id) => self.begin(Job { undo: vec![id], ..Default::default() }),
            Act::UndoRun(run) => { let l: BTreeSet<String> = self.records.iter().filter(|r| r.run == run).map(|r| r.entry.clone()).collect(); self.begin(Job { undo: l.into_iter().collect(), ..Default::default() }); }
            Act::UndoAll => { let l: BTreeSet<String> = self.records.iter().map(|r| r.entry.clone()).collect(); self.begin(Job { undo: l.into_iter().collect(), ..Default::default() }); }
            Act::Again => { let l = CATALOG.entries.iter().filter(|e| self.state(&e.id) == State::Part && !e.guarded()).map(|e| e.id.clone()).collect(); self.begin(Job { make: l, ..Default::default() }); }
            Act::Start(n) => if let Some(p) = self.startup.get_mut(n) {
                let c = startup::Change { name: p.name.clone(), place: p.place, on: !p.on };
                self.note = None;
                if p.place.machine() { self.begin(Job { startup: vec![c], ..Default::default() }); } else { p.on = c.on; self.ask(move || { let e = startup::set(&c, &Whom(None)).err(); read::Told::Startup(startup::list(), e.map(|e| format!("{} could not be switched: {e}", c.name))) }); }
            },
            Act::End(exe) => self.end_behind(&exe), Act::Keep(exe) => self.keep_closed(&exe),
            Act::Clean(n) => if !self.clean.remove(&n) { self.clean.insert(n); },
            Act::CleanAll(g) => { let l: Vec<usize> = (0..cleanup::PLACES.len()).filter(|n| cleanup::PLACES[*n].group == g).collect(); if l.iter().any(|n| self.clean.contains(n)) { self.clean.retain(|n| !l.contains(n)); } else { self.clean.extend(l.into_iter().filter(|n| cleanup::PLACES[*n].pick)); } }
            Act::Show(l) => self.level = Some(l),
            Act::ToDebloat => { let q = self.seek.to_string(); self.go("debloat"); self.find.put(&q); }
            Act::CleanGo => {
                let (high, own): (Vec<&cleanup::Place>, Vec<&cleanup::Place>) = self.clean.iter().map(|n| &cleanup::PLACES[*n]).partition(|p| p.admin);
                self.then = high.iter().map(|p| p.id.to_string()).collect();
                // No elevation for files of this user. It could also be another account that is asked for.
                let (ids, me): (Vec<&'static str>, _) = (own.iter().map(|p| p.id).collect(), self.me.0 as isize);
                self.work = Some(Work::on("Cleaning up"));
                std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let n: u64 = ids.iter().map(|i| cleanup::clean(i)).sum(); win::post(HWND(me as _), CLEANED, n as usize, 0); });
            }
            a @ (Act::See(_) | Act::SeeTick(_) | Act::SeeGo | Act::SeeBack | Act::SeeOpen(_)) => self.act_look_through(a),
            Act::Uninstall(n) => if let Some(i) = self.installed.as_ref().and_then(|l| l.get(n)) {
                match &i.how {
                    Remove::Command(c) => { let (exe, args) = split(c); self.leaving = crate::debloat::gone::all().into_iter().find(|k| k.title == i.title).map(|who| care::Leaving { who, left: None, said: None, looks: false }); self.scroll.jump(0.0); sys::start(&exe, &args); }
                    Remove::Package(f) => { let (f, title) = (f.clone(), i.title.clone()); (self.installed, self.note) = (None, None); self.ask(move || { let r = packages::remove_mine(&f); read::Told::Removed(title, r, installed()) }); }
                }
            },
            // More than an option: it starts and ends
            Act::Opt("desktop", v) => self.act(Act::Shell(v == "on")),
            // A painted one ends the choosing
            Act::Opt("wall", v) => { config::change(|c| c.set("wall_auto", "off")); self.set("wall", &v); self.shown = None; }
            Act::Opt(k, v) => match cfg().clash(k, &v) { Some(why) => self.clash = Some((k, why)), None => self.set(k, &v) },
            Act::Reset(p) => { config::change(|c| c.reset(p)); self.set("theme", cfg().get("theme")); }
            Act::Native(on) => if let Err(e) = crate::cord::use_it(on) { crate::log(&format!("cord: {e}")); },
            Act::Shell(on) => {
                // The first time it asks how it should look, in this window
                let new = on && !cfg().chosen("design");
                config::change(|c| { c.pick("desktop", if on { "on" } else { "off" }); if new { c.set("design", "linux"); } });
                // Without the desktop there is nothing to start with Windows
                if !on && cfg().on("autostart") { self.set("autostart", "off"); }
                if on { sys::ourselves("--desktop"); } else { win::post(win::hub(), crate::shell::QUIT, 0, 0); }
                self.shell_due = 12;
                win::timer(self.me, SOON, 700);
                if new { self.go("hello"); (self.step, self.inside) = (0, true); }
            }
            Act::Type(f) => { self.write_in(f); if self.focus.is_some() { self.line().all(); } }
            Act::Clear if !self.seek.is_empty() => { self.seek.clear(); self.write_in(""); self.scroll.jump(0.0); }
            Act::Clear => { self.find.clear(); if self.page == "wall" { self.shelve(true); } }
            Act::Explorer => {
                self.work = Some(Work::on("Restarting Explorer"));
                let me = self.me.0 as isize;
                std::thread::spawn(move || { let ok = sys::explorer::restart(); win::post(HWND(me as _), BACK, ok as usize, 0); });
            }
            Act::Pc => crate::shell::power("restart"),
            Act::Defaults => sys::start(crate::install::DEFAULTS, ""),
            Act::Own(a) => sys::ourselves(&format!("--{a}")),
            Act::Source => sys::start(env!("CARGO_PKG_REPOSITORY"), ""),
            Act::Store(f) => sys::start(&format!("ms-windows-store://pdp/?{}={f}", if f.contains('_') { "PFN" } else { "ProductId" }), ""),
            Act::Close => self.work = None,
            // The installed copy opens a new window when this one is gone
            Act::Install => { self.work = Some(Work::on("Installing")); self.scroll.jump(0.0); self.ask_as(COINIT_APARTMENTTHREADED, || read::Told::Installed(crate::install::install())); }
            Act::Follow(n) => if let Some(a) = self.follow.get(n).cloned() && !self.asking {
                (self.asking, self.told) = (true, None);
                let me = self.me.0 as isize;
                std::thread::spawn(move || { let r = sys::follow::set(&a, a.on != Some(true)); win::post(HWND(me as _), FOLLOWED, Box::into_raw(Box::new((a.name, r))) as usize, 0); });
            },
            Act::Unspice => { win::post(win::hub(), crate::shell::SPICE, 0, 0); win::timer(self.me, SOON, 400); }
            a @ (Act::Wish(_) | Act::Set(_) | Act::GetGo | Act::Upgrade | Act::Folder(_) | Act::Report | Act::SendReport | Act::NoReport | Act::ClearWeb | Act::Fresh | Act::Release | Act::CopyPick | Act::PastePick | Act::Proof) => self.act_more(a),
            a @ (Act::NextWall | Act::NeverWall | Act::WallPage | Act::KeepWall | Act::WallTab(_) | Act::Shelf(_) | Act::Hang(_) | Act::Like(_) | Act::LikeThis | Act::MoreWalls | Act::Mine | Act::Workshop) => self.act_gallery(a),
            a @ (Act::SaveLook | Act::WearOwn(_) | Act::KeepOwn(_) | Act::DropOwn(_) | Act::CopyOwn(_) | Act::Undrop | Act::LookBefore) => self.act_template(a),
            a @ (Act::CopyLook | Act::PasteLook | Act::TakeLook | Act::LeaveLook | Act::BackLook | Act::Postcard) => self.act_look(a),
            Act::Leave(n) => self.act_leaving(n), Act::May(i, n) => self.act_may(i, n), Act::Along(n) => self.act_along(n),
            Act::Space => sys::ourselves(&format!("--files \"space:{}\\\"", std::env::var("SystemDrive").unwrap_or("C:".into()))),
            Act::Step(n) => { self.step = n; self.scroll.jump(0.0); }
            Act::Done(how) => {
                if self.inside { self.go("desktop"); }
                if how == 1 { self.act(Act::Shell(false)); }
                if !std::mem::take(&mut self.inside) && !crate::DRY { win::post(self.me, WM_CLOSE, 0, 0); }
            }
            Act::Scene(a, n) => { self.act_scene(a, n); self.announce(); }
            Act::DropRule(n) => { config::change(|c| if n < c.rules.len() { c.rules.remove(n); }); self.announce(); }
            // Keyboard: moves the part one step left, from the end back to the start
            Act::Part(n) => { let mut l: Vec<String> = cfg().bar_order().iter().map(|s| s.to_string()).collect(); let x = l.remove(n); l.insert(if n == l.len() { 0 } else { n + 1 }, x); config::change(|c| c.bar_order = l); self.announce(); }
            Act::Slide(_) | Act::Nothing => {}
        }
        self.paint();
    }
    fn hit(&self, l: LPARAM) -> Option<usize> { let p = win::spot(l, self.scale); self.hots.iter().rposition(|h| h.0.has(p)) }
    fn slide_to(&mut self, l: LPARAM) {
        let Some((key, _)) = self.slide else { return };
        let Some((r, _)) = self.hots.iter().find(|h| h.1 == Act::Slide(key)) else { return };
        let part = ((win::spot(l, self.scale).0 - r.x - 8.0) / (r.w - 16.0)).clamp(0.0, 1.0);
        if let Some(config::Kind::Range(a, b, step, _)) = config::option(key).map(|o| match o.kind { config::Kind::Range(a, b, s, u) => config::Kind::Range(a, b, s, u), _ => config::Kind::Toggle }) {
            let v = a + ((part * (b - a) as f32 / step as f32).round() as i32) * step;
            self.slide = Some((key, v.clamp(a, b) as f32));
        }
        self.paint();
    }
    /// "" takes the focus away
    fn write_in(&mut self, f: &'static str) {
        if f == self.typing { return; }
        // Commit on blur, not per key, because it can be a command line
        let was = std::mem::take(&mut self.typing);
        if config::option(was).is_some_and(|o| matches!(o.kind, config::Kind::Words(..))) { let s = self.words.trim().to_string(); if s != cfg().get(was) { self.set(was, &s); } }
        if matches!(f, "scene" | "template") && was != f { self.words = Field::only(|c| (!c.is_control()).then_some(c), 30); }
        if let Some(o) = config::option(f) && let config::Kind::Words(_, most) = o.kind { self.words = Field::only(|c| (!c.is_control()).then_some(c), most); self.words.put(cfg().get(f)); }
        if f == "hex" { self.hex.put(cfg().get("accent")); self.hex.all(); }
        self.typing = f;
        Field::beat(self.me, !f.is_empty());
    }
    fn line(&mut self) -> &mut Field { match self.typing { "place" => &mut self.places.query, "hex" => &mut self.hex, "find" => &mut self.find, "seek" => &mut self.seek, _ => &mut self.words } }
    fn edited(&mut self, d: Did) {
        if d == Did::Changed {
            if self.typing == "hex" { if self.hex.len() == 6 { let h = self.hex.to_string(); self.set("accent", &h); } } else if self.typing == "find" { if self.page == "wall" { win::timer(self.me, SEARCH, 600); } else { self.scroll.jump(0.0); } } else if self.typing == "seek" { self.scroll.jump(0.0); } else if self.typing == "place" { self.places.edited(d); }
        }
        if d != Did::No { self.paint(); }
    }
    fn scroll_by(&mut self, d: f32) { let most = (self.tall - self.h).max(0.0); let to = (self.scroll.to + d).clamp(0.0, most); if to != self.scroll.to { self.scroll.go(to, 170.0); win::animate(self.me); } }
    /// Tab: the next thing that can be pressed, and the page moves along with it. Begins in the page and not in the list beside it.
    fn step_on(&mut self, back: bool) {
        for _ in 0..99 {
            let mut stops: Vec<(Rect, Act)> = vec![];
            let page = |r: &Rect| r.x >= self.body.x;
            for h in self.hots.iter().filter(|h| h.1 != Act::Nothing) { if !stops.iter().any(|o| o.1 == h.1 && page(&o.0) == page(&h.0)) { stops.push(h.clone()); } }
            if stops.is_empty() { return; }
            let (body, n) = (self.body, stops.len());
            let inside = |r: &Rect| r.x >= body.x && r.y >= body.y && r.bottom() <= body.bottom() + 0.5;
            let at = self.focus.as_ref().and_then(|f| stops.iter().position(|s| s.1 == f.0 && page(&s.0) == f.1));
            let most = (self.tall - self.h).max(0.0);
            // What had the keyboard can have left the window while the page moved. The next one is the nearest that can be seen now.
            let to = match at { Some(i) if back => Some((i + n - 1) % n), Some(i) => Some((i + 1) % n), None if back && self.focus.is_some() => stops.iter().rposition(|s| inside(&s.0)), None => stops.iter().position(|s| inside(&s.0)) };
            let on = if back { self.scroll.to > 0.5 } else { self.scroll.to < most - 0.5 };
            let Some(to) = to.or((!on || self.focus.is_none()).then_some(0)) else {
                self.scroll.jump((self.scroll.to + if back { -120.0 } else { 120.0 }).clamp(0.0, most));
                self.paint();
                continue;
            };
            // The page may go on where it cannot be seen
            if at.is_some_and(|i| inside(&stops[i].0) && (!inside(&stops[to].0) || (to < i) != back)) && on {
                self.scroll.jump((self.scroll.to + if back { -120.0 } else { 120.0 }).clamp(0.0, most));
                self.paint();
                continue;
            }
            // From the list into the page: at its beginning, or backwards at its end
            if at.is_some_and(|i| !inside(&stops[i].0) && if back { i == 0 } else { inside(&stops[to].0) }) {
                let edge = if back { most } else { 0.0 };
                if (self.scroll.to - edge).abs() > 0.5 { self.scroll.jump(edge); self.paint(); continue; }
            }
            // The same for the list, which is longer than a low window
            if !page(&stops[to].0) && stops[to].1 != Act::Type("seek") && at.is_none_or(|i| page(&stops[i].0) || stops[i].1 == Act::Type("seek")) {
                let edge = if back { self.side_most.get() } else { 0.0 };
                if (self.side.to - edge).abs() > 0.5 { self.side.jump(edge); self.paint(); continue; }
            }
            let (r, a) = stops.swap_remove(to);
            self.focus = Some((a, page(&r)));
            if inside(&r) {
                let by = if r.bottom() > body.bottom() - 70.0 { r.bottom() - body.bottom() + 130.0 } else if r.y < body.y + 50.0 { r.y - body.y - 90.0 } else { 0.0 };
                self.scroll.jump((self.scroll.to + by).clamp(0.0, most));
            } else if r.x < body.x && self.side_most.get() > 0.0 {
                let by = if r.bottom() > self.h - 80.0 { 60.0 } else if r.y < 140.0 { -60.0 } else { 0.0 };
                self.side.jump((self.side.to + by).clamp(0.0, self.side_most.get()));
            }
            return;
        }
    }
    /// A slider that is moved with the arrow keys
    fn nudge(&mut self, key: &'static str, by: i32) { if let Some(config::Kind::Range(a, b, step, _)) = config::option(key).map(|o| &o.kind) { let v = (cfg().num(key) as i32 + by * step).clamp(*a, *b); self.set(key, &v.to_string()); self.paint(); } }
    fn show(&self) { unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); } }
}

impl View for Settings {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            crate::shell::VPN | crate::shell::vpn::LISTED | crate::shell::vpn::SAID => { let k = self.scale; if self.places.hear(m, w, l, (0.0, 0.0), k).is_some() && self.page == "vpn" { self.paint(); } }
            WM_RBUTTONUP if matches!(self.hit(l).map(|n| &self.hots[n].1), Some(Act::Place(_) | Act::Fold(_))) => if let Some(Act::Place(n) | Act::Fold(n)) = self.hit(l).map(|n| self.hots[n].1.clone()) { self.places.pin(n); },
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            // The shell may have changed the file
            WM_ACTIVATE if w.0 & 0xFFFF != 0 => { if !crate::DRY { self.facts.insert("tamper", facts::tamper()); } config::reload(); match self.page { "system" => self.look_at_guard(), "idle" => self.look_behind(), "browsers" if self.work.is_none() && !self.review => self.count_browsers(), "home" if self.ready && self.work.is_none() => self.now = measure::quick(self.now.startup), _ => {} } self.pc_look_again(); self.frame_colors(); self.paint(); return None; }
            WM_SIZE => { self.tiny = w.0 as u32 == SIZE_MINIMIZED; if !self.tiny { self.resize(); let most = (self.tall - self.h).max(0.0); if self.scroll.to > most { self.scroll.jump(most); } self.paint(); } }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { let (s, k) = (win::screen_of(self.me).work, win::scale(self.me)); (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((LEAST.0 * k) as i32).min(s.right - s.left), y: ((LEAST.1 * k) as i32).min(s.bottom - s.top) }; },
            WM_RBUTTONUP => if let Some(Act::Type(f)) = self.hit(l).map(|n| self.hots[n].1.clone()) { if self.typing != f { self.write_in(f); self.paint(); } let me = self.me; self.line().menu(me, win::pointer()); },
            EDIT => { let (n, me) = (w.0, self.me); let d = self.line().command(n, me); self.edited(d); }
            WM_IME_STARTCOMPOSITION => { let (me, k) = (self.me, self.scale); if !self.typing.is_empty() { self.line().compose(me, k, 0.0); } return None; }
            WM_TIMER if w.0 == pc::TICK => self.pc_tick(),
            WM_TIMER => match w.0 { WORK => self.hear(), SEARCH => { win::stop(self.me, SEARCH); if self.page == "wall" { self.shelve(true); self.paint(); } } BLINK => if self.typing.is_empty() { Field::beat(self.me, false) } else { self.paint() }, _ => self.soon() },
            SIZES => { let s = *unsafe { Box::from_raw(l.0 as *mut cleanup::Sum) }; if let Some(p) = self.sizes.get_mut(w.0) { if s.bytes.is_some_and(|b| b > 0) && cleanup::PLACES[w.0].pick { self.clean.insert(w.0); } *p = Some(s); } self.paint(); }
            CLEANED => {
                let freed = w.0 as u64;
                let l = std::mem::take(&mut self.then);
                if !l.is_empty() { self.begin(Job { clean: l, ..Default::default() }); if let Some(j) = &mut self.work { j.freed += freed; } self.clean.clear(); self.paint(); return DONE; }
                if let Some(j) = &mut self.work { j.freed = freed; j.end = Some(News::End { made: 0, undone: 0, failed: 0, store: 0, explorer: false, pc: false }); }
                self.clean.clear(); self.sizes = vec![None; cleanup::PLACES.len()]; self.measure_places(); self.paint();
            }
            SHOWN => { let n = *unsafe { Box::from_raw(w.0 as *mut gallery::News) }; self.hear_gallery(n); }
            LOOKED => { let list = *unsafe { Box::from_raw(w.0 as *mut Vec<cleanup::Item>) }; if let Some(s) = self.look.as_mut().filter(|s| s.kind == l.0 as usize) { (s.list, s.ticked) = (Some(list), BTreeSet::new()); } self.paint(); }
            BINNED => { self.note = Some(if l.0 > 0 { "Some files are in use and stay".into() } else { "They are in the Recycle Bin now".to_string() }); if let Some(k) = self.look.as_ref().map(|s| s.kind) { self.look_through(k); } self.paint(); }
            BACK => {
                // Success is announced by the shell
                if w.0 == 1 { self.work = None; } else if let Some(j) = &mut self.work { j.done = 1; j.said.push((false, "Explorer did not come back. Press Ctrl + Shift + Esc, choose Run new task and type explorer.exe".into())); j.end = Some(News::End { made: 0, undone: 0, failed: 1, store: 0, explorer: true, pc: false }); }
                self.paint();
            }
            FOLLOWED => { self.told = Some(*unsafe { Box::from_raw(w.0 as *mut (String, Result<(), String>)) }); (self.asking, self.follow) = (false, sys::follow::all()); self.paint(); }
            GOT => { let r = *unsafe { Box::from_raw(w.0 as *mut Result<(), String>) }; if let Some(g) = &mut self.getting { g.done.push(r); let left: Vec<String> = g.list[g.done.len().min(g.list.len())..].iter().map(|n| more::apps()[*n].id.to_string()).collect(); config::change(|c| c.fetch_left = left); } self.look_for_apps(); self.paint(); }
            ASKED => { self.fresh = Some(*unsafe { Box::from_raw(w.0 as *mut Result<Option<sys::fresh::News>, String>) }); self.paint(); }
            HAVE if self.getting.is_none() && self.wish.is_empty() && !cfg().fetch_left.is_empty() => { [self.have, self.half] = *unsafe { Box::from_raw(w.0 as *mut [BTreeSet<&'static str>; 2]) }; let c = cfg(); self.wish = more::apps().iter().enumerate().filter(|(_, a)| c.fetch_left.iter().any(|l| a.is(l)) && !self.have.contains(a.id)).map(|x| x.0).collect(); self.note = (!self.wish.is_empty()).then(|| "Some programs were still to come the last time. They are ticked again".into()); self.paint(); }
            DRAWN => self.paint(),
            HAVE => { [self.have, self.half] = *unsafe { Box::from_raw(w.0 as *mut [BTreeSet<&'static str>; 2]) }; self.paint(); }
            RENEW => { config::reload(); if self.page == "wall" { sys::walls::again(); self.note = None; self.look_at_wall(); } self.frame_colors(); self.paint(); }
            CARE => { let n = *unsafe { Box::from_raw(w.0 as *mut care::News) }; self.care_news(n); }
            PAINTED => { self.note = Some(*unsafe { Box::from_raw(w.0 as *mut String) }); self.paint(); }
            TOLD => { let t = *unsafe { Box::from_raw(w.0 as *mut read::Told) }; self.hear_told(t); }
            LISTED => { self.installed = Some(*unsafe { Box::from_raw(w.0 as *mut Vec<Installed>) }); self.paint(); }
            pc::READ => { let (p, l) = *unsafe { Box::from_raw(w.0 as *mut (&'static str, Vec<pc::Row>)) }; self.pc_heard(p, l); }
            pc::DID => { let r = *unsafe { Box::from_raw(w.0 as *mut pc::Done) }; self.pc_did(r); }
            x if x == win::APP + 72 => if let Some(n) = w.0.checked_sub(1) { match PAGES.get(n) { Some(p) => self.go(p.0), None => { self.go("hello"); (self.step, self.inside) = ((n - PAGES.len()).min(hello::STEPS - 1), true); } } self.paint(); },
            WM_MOUSEMOVE => {
                if let Some((n, _)) = &self.part && w.0 & 1 != 0 {
                    let n = *n;
                    if let Some(Act::Part(to)) = self.hit(l).map(|n| self.hots[n].1.clone()) && to != n && let Some((from, l)) = &mut self.part { let x = l.remove(*from); l.insert(to, x); *from = to; self.paint(); }
                    return DONE;
                }
                if self.slide.is_some() { self.slide_to(l); return DONE; }
                if let Some(n) = self.pc_pulls() { let x = win::spot(l, self.scale).0; self.pc_pull(n, x, false); return DONE; }
                if self.line().dragging() { let x = win::spot(l, self.scale).0; self.line().drag(x); self.paint(); return DONE; }
                let h = self.hit(l).map(|n| self.hots[n].1.clone());
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.focus = None;
                self.pressed = self.hit(l).map(|n| self.hots[n].1.clone());
                match self.pressed {
                    Some(Act::Type(f)) => { let new = self.typing != f; self.write_in(f); if f != "hex" || !new { let x = win::spot(l, self.scale).0; self.line().down(x, m == WM_LBUTTONDBLCLK); unsafe { SetCapture(self.me); } } self.paint(); }
                    Some(Act::Clear) => {}
                    _ => self.write_in(""),
                }
                if let Some(Act::Part(n)) = self.pressed { self.part = Some((n, cfg().bar_order().iter().map(|s| s.to_string()).collect())); unsafe { SetCapture(self.me); } self.paint(); }
                if let Some(Act::Row(n, _)) = self.pressed && self.pc_slides(n) { unsafe { SetCapture(self.me); } let x = win::spot(l, self.scale).0; self.pc_pull(n, x, false); }
                if let Some(Act::Slide(k)) = self.pressed { self.slide = Some((k, 0.0)); unsafe { SetCapture(self.me); } self.slide_to(l); }
            }
            WM_LBUTTONUP if self.line().dragging() => { self.line().up(); unsafe { let _ = ReleaseCapture(); } self.pressed = None; }
            WM_LBUTTONUP if self.part.is_some() => { unsafe { let _ = ReleaseCapture(); } if let Some((_, l)) = self.part.take() { config::change(|c| c.bar_order = l); self.announce(); } self.pressed = None; self.paint(); }
            WM_LBUTTONUP if self.pc_pulls().is_some() => { unsafe { let _ = ReleaseCapture(); } if let Some(n) = self.pc_pulls() { let x = win::spot(l, self.scale).0; self.pc_pull(n, x, true); } self.pressed = None; }
            WM_LBUTTONUP => {
                if let Some((k, v)) = self.slide.take() { unsafe { let _ = ReleaseCapture(); } self.set(k, &(v as i32).to_string()); self.paint(); }
                else { let a = self.hit(l).map(|n| self.hots[n].1.clone()); match a { Some(a) if self.pressed.as_ref() == Some(&a) => self.act(a), _ => self.paint() } }
                self.pressed = None;
            }
            WM_MOUSEWHEEL if self.side_most.get() > 0.0 && { let (p, r) = (win::pointer(), win::rect_of(self.me)); ((p.x - r.left) as f32) < self.nav_wide() * self.scale } => { let to = (self.side.to - win::wheel(w) * 90.0).clamp(0.0, self.side_most.get()); self.side.go(to, 150.0); win::animate(self.me); }
            WM_MOUSEWHEEL => self.scroll_by(-win::wheel(w) * 110.0),
            WM_CHAR => { let c = w.0 as u32; if self.typing.is_empty() && c > 32 && c != 127 && (matches!(self.page, "debloat" | "apps" | "get") || self.page == "wall" && self.gallery.tab == 1) && !self.review && self.work.is_none() && self.seek.is_empty() { self.write_in("find"); }
                // Anywhere else it looks through all settings
                if self.typing.is_empty() && c > 32 && c != 127 && self.page != "hello" && !self.review && self.work.is_none() { self.write_in("seek"); }
                if !self.typing.is_empty() { let d = self.line().char(c); self.edited(d); }
            }
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_TAB => { self.write_in(""); self.step_on(win::held(VK_SHIFT)); self.paint(); }
                VK_ESCAPE if !self.typing.is_empty() => { if self.typing == "find" { self.find.clear(); self.scroll.jump(0.0); } else if self.typing == "seek" { self.seek.clear(); self.scroll.jump(0.0); } else if self.typing == "place" { self.places.query.clear(); self.places.edited(Did::Changed); } else { let was = self.typing; if config::option(was).is_some() { self.words.put(cfg().get(was)); } } self.write_in(""); self.paint(); }
                VK_RETURN if self.typing == "template" => { self.act(Act::SaveLook); self.paint(); }
                VK_RETURN if !self.typing.is_empty() => { self.write_in(""); self.paint(); }
                k if !self.typing.is_empty() && { let me = self.me; let d = self.line().key(k, me); self.edited(d); d != Did::No } => {}
                VK_RETURN | VK_SPACE if self.typing.is_empty() => if let Some((a, _)) = self.focus.clone().filter(|f| self.hots.iter().any(|h| h.1 == f.0)) { self.act(a); },
                k @ (VK_LEFT | VK_RIGHT) if self.typing.is_empty() => { let by = if k == VK_LEFT { -1 } else { 1 }; match self.focus { Some((Act::Slide(key), _)) => self.nudge(key, by), Some((Act::Row(n, 0), _)) if self.pc_slides(n) => self.pc_nudge(n, by as f32 * 0.05), _ => return None } }
                VK_NEXT => self.scroll_by(self.h * 0.8), VK_PRIOR => self.scroll_by(-self.h * 0.8), VK_DOWN => self.scroll_by(60.0), VK_UP => self.scroll_by(-60.0), VK_END => self.scroll_by(1e6), VK_HOME => self.scroll_by(-1e6),
                VK_ESCAPE if self.typing.is_empty() && self.review => self.act(Act::Cancel),
                VK_F if win::held(VK_CONTROL) && (matches!(self.page, "debloat" | "apps" | "get") || self.page == "wall" && self.gallery.tab == 1) => { self.write_in("find"); self.find.all(); self.paint(); }
                VK_F if win::held(VK_CONTROL) && self.page != "hello" && !self.review && self.work.is_none() => { self.write_in("seek"); self.seek.all(); self.paint(); }
                _ => return None,
            },
            WM_SETTINGCHANGE => { self.pc_look_again(); self.frame_colors(); self.paint(); return None; }
            WM_DISPLAYCHANGE | WM_DEVICECHANGE | WM_POWERBROADCAST => { self.pc_look_again(); return None; }
            // The engine finishes on its own. A change of the screen that nobody has kept goes back.
            WM_DESTROY => { self.pc_end(); unsafe { PostQuitMessage(0); } }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { match self.hit(l).map(|n| &self.hots[n].1) { Some(Act::Type(_)) => IDC_IBEAM, a => win::hand(a.is_some_and(|a| *a != Act::Nothing)) } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() || self.side.moving() || self.come.moving() }
}

/// Uninstall entries and Store packages
fn installed() -> Vec<Installed> {
    let mut l: Vec<Installed> = packages::shown().into_iter().map(|s| Installed { title: s.title, maker: s.maker, how: Remove::Package(s.found.full) }).collect();
    for (root, base) in [(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (Root::Machine, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (Root::Machine, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall")] {
        for k in reg::keys(root, base) {
            let p = format!(r"{base}\{k}");
            let s = |n: &str| reg::string(root, &p, n).unwrap_or_default();
            let (title, how) = (s("DisplayName"), s("UninstallString"));
            if title.is_empty() || how.is_empty() || reg::dword(root, &p, "SystemComponent") == Some(1) || !s("ParentKeyName").is_empty() { continue; }
            l.push(Installed { title, maker: s("Publisher"), how: Remove::Command(how) });
        }
    }
    l.sort_by_key(|i| i.title.to_lowercase());
    l.dedup_by(|a, b| a.title == b.title);
    l
}
/// Splits a command line, also unquoted paths with spaces
pub fn split(c: &str) -> (String, String) {
    let c = c.trim();
    if let Some(r) = c.strip_prefix('"') && let Some((a, b)) = r.split_once('"') { return (a.into(), b.trim().into()); }
    // Never by the text in lower case: some letters are longer there, and the place would be a wrong one
    if let Some(n) = c.as_bytes().windows(4).position(|w| w.eq_ignore_ascii_case(b".exe")) { return (c[..n + 4].into(), c[n + 4..].trim().into()); }
    c.split_once(' ').map_or((c.into(), String::new()), |(a, b)| (a.into(), b.into()))
}
pub fn options(page: &str) -> impl Iterator<Item = &'static config::Opt> { OPTIONS.iter().filter(move |o| o.page == page) }

#[cfg(test)]
impl Settings { fn sized_for_test(page: &'static str, w: f32, h: f32) -> Settings { let mut s = Settings::new(page, 1.0); (s.w, s.h) = (w, h); s.surface.size(w as i32, h as i32); s } }
#[cfg(test)]
mod tests {
    #[test]
    fn command_lines() {
        assert_eq!(super::split(r#""C:\A b\un.exe" /S"#), (r"C:\A b\un.exe".into(), "/S".into()));
        assert_eq!(super::split(r"C:\Program Files\X\unins000.exe /x"), (r"C:\Program Files\X\unins000.exe".into(), "/x".into()));
        assert_eq!(super::split("MsiExec.exe /X{12}"), ("MsiExec.exe".into(), "/X{12}".into()));
        assert_eq!(super::split(r"C:\Users\İbrahim\Tools\Tool.exe -a"), (r"C:\Users\İbrahim\Tools\Tool.exe".into(), "-a".into()));
        assert_eq!(super::split(r"C:\İİİİ.EXE"), (r"C:\İİİİ.EXE".into(), String::new()));
    }
    /// Opening a page asks nobody outside: whatever goes online or starts a program is behind a press or a switch that is off
    #[test]
    fn no_page_goes_online_by_itself() {
        use super::*;
        crate::monkey::apart("nobodyasked");
        config::wear(config::Config::load());
        for p in PAGES.iter().map(|p| p.0).filter(|p| !p.is_empty()) {
            let mut v = Settings::new(p, 1.0);
            v.opened();
            v.go(p);
            assert!(v.fresh.is_none() && v.getting.is_none() && v.work.is_none() && !v.gallery.busy, "{p} asks somebody");
        }
        // And no other place in the code than those that were looked at. A new one belongs behind a press, and on the page Privacy.
        let (mut todo, mut all) = (vec![std::path::PathBuf::from("tools/settings")], String::new());
        while let Some(d) = todo.pop() { for f in std::fs::read_dir(d).unwrap().flatten() { let p = f.path(); if p.is_dir() { todo.push(p); } else if p.extension().is_some_and(|e| e == "rs") { all += std::fs::read_to_string(&p).unwrap().split("#[cfg(test)]\nmod").next().unwrap().split("#[cfg(test)]\r\nmod").next().unwrap(); } } }
        for (word, times) in [("Command::new(", 2), ("winget()", 2), ("fresh::look(", 1), ("walls::browse(", 1), ("net::get(", 0), ("net::fetch(", 0), ("fetch(", 2)] { assert_eq!(all.matches(word).count(), times, "{word}"); }
    }
    #[test]
    fn every_page_of_options_exists() { for o in super::OPTIONS { assert!(super::PAGES.iter().any(|p| p.0 == o.page), "{}", o.page); } }
}

#[cfg(test)]
mod monkey {
    use super::*;
    use crate::debloat::{journal, steps};
    /// Renders every page at odd window sizes
    #[test]
    fn pages_fit_any_size() {
        crate::monkey::apart("settings");
        for (n, (linux, theme, w, h)) in [(true, "dark", 1080, 740), (false, "light", 1080, 740), (true, "light", 300, 160), (false, "dark", 2600, 1500), (true, "dark", 1, 1)].into_iter().enumerate() {
            crate::monkey::furnish(linux, theme);
            for p in PAGES.iter().filter(|p| !p.0.is_empty()) {
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
                let (me, v) = win::open(Settings::new(p.0, 1.0), style).unwrap();
                { let mut v = v.borrow_mut(); v.me = me; v.resize(); v.paint(); v.surface.save(&format!("set-{n}-{}.bmp", p.0)); v.scroll_by(1e9); let to = v.scroll.to; v.scroll.jump(to); v.paint(); v.scroll_by(-1e9); }
                win::close(me);
            }
        }
    }
    /// Everything that can be pressed is reached with Tab in both directions, also what lies below the window, and what is reached can be seen
    #[test]
    fn keyboard_alone() {
        crate::monkey::apart("keyboard");
        for (page, w, h) in [("home", 1080, 740), ("home", 640, 360), ("debloat", 860, 520), ("debloat", 640, 360), ("bar", 640, 360), ("desktop", 1080, 740), ("trust", 640, 360)] {
            crate::monkey::furnish(true, "dark");
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Settings::new(page, 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            v.paint();
            // All there is, in a window as high as the page
            let tall = v.tall.max(900.0);
            (v.h, v.scroll) = (tall, Glide::at(0.0));
            v.surface.size(w, tall as i32);
            v.paint();
            let all: Vec<Act> = v.hots.iter().map(|h| h.1.clone()).filter(|a| *a != Act::Nothing).collect();
            v.resize();
            v.paint();
            for back in [false, true] {
                v.focus = None;
                let mut seen: Vec<Act> = vec![];
                for _ in 0..all.len() + 20 {
                    v.step_on(back);
                    v.paint();
                    let (f, _) = v.focus.clone().unwrap();
                    assert!(v.hots.iter().any(|h| h.1 == f), "{page} {w}: {f:?} has the keyboard and cannot be seen");
                    seen.push(f);
                }
                let lost: Vec<&Act> = all.iter().filter(|a| !seen.contains(a)).collect();
                assert!(lost.is_empty(), "{page} {w} back {back}: {lost:?} is never reached, the way was {seen:?}");
            }
            if page == "home" { v.surface.save(&format!("keyboard-{w}.bmp")); }
            drop(v);
            win::close(me);
        }
        let mut v = Settings::new("bar", 1.0);
        let was = cfg().num("bar_height");
        v.focus = Some((Act::Slide("bar_height"), true));
        v.message(WM_KEYDOWN, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
        assert_eq!(cfg().num("bar_height"), was + 2.0);
        for _ in 0..40 { v.message(WM_KEYDOWN, WPARAM(VK_LEFT.0 as usize), LPARAM(0)); }
        assert_eq!(cfg().num("bar_height"), 28.0, "it ends where the slider ends");
    }
    /// What is lost is asked for first, a no changes nothing, and nothing of it hangs on a button directly
    #[test]
    fn asks_before_something_is_lost() {
        crate::monkey::apart("questions");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("bar", 1.0);
        v.act(Act::Opt("bar_height", "44".into()));
        config::change(|c| c.scenes = vec![crate::shell::scenes::Scene { name: "Work".into(), ..Default::default() }]);
        v.records = vec![Record { n: 1, run: "2026-12-27 15:23:13".into(), entry: "ads.start".into(), step: CATALOG.get("ads.start").unwrap().steps[0].clone(), was: steps::Was::Reg { value: None, made: None } }];
        v.clean = cleanup::PLACES.iter().position(|p| p.id == "bin").into_iter().collect();
        let _ = ask::asked();
        for a in [Act::UndoAll, Act::UndoRun("2026-12-27 15:23:13".into()), Act::Pc, Act::Uninstall(0), Act::CleanGo, Act::Renew, Act::Forget, Act::Reset("bar"), Act::Scene(9, 0)] {
            let (title, text, verb) = v.question(&a);
            assert!(title.ends_with('?') && text.ends_with('.') && !verb.is_empty() && title != "Go on?", "{a:?}: {title} {text}");
            v.act(Act::Ask(Box::new(a)));
            assert_eq!(ask::asked(), [title]);
        }
        assert!(cfg().get("bar_height") == "44" && cfg().scenes.len() == 1, "nobody has said yes");
        ask::answer(Some(0));
        v.act(Act::Ask(Box::new(Act::Reset("bar"))));
        ask::answer(Some(0));
        v.act(Act::Ask(Box::new(Act::Scene(9, 0))));
        assert!(cfg().get("bar_height") != "44" && cfg().scenes.is_empty());
        // Nowhere in the pages a button does one of these at once
        let l: String = ["pages", "review", "more", "hello", "desk", "optimize", "pc/mod"].iter().map(|f| std::fs::read_to_string(format!("tools/settings/{f}.rs")).unwrap().split("mod tests").next().unwrap().to_string()).collect();
        for a in ["UndoAll", "UndoRun(", "Pc)", "Renew", "Forget", "Reset(", "Scene(9"] { for (n, _) in l.match_indices(&format!("Act::{a}")) { assert!(l[..n].ends_with("Box::new("), "Act::{a} without a question: {}", &l[n.saturating_sub(60)..n + 30]); } }
    }
    /// Everything that can be opened
    fn all_open(v: &mut Settings) {
        for g in &CATALOG.groups { v.open.extend([format!("group:{}", g.id), format!("done:{}", g.id)]); }
        for g in 0..cleanup::GROUPS.len() { v.open.insert(format!("clean:{g}")); }
        for a in more::apps() { v.open.insert(format!("get:{}", a.group)); }
        for p in PAGES { v.open.insert(format!("more:{}", p.0)); }
        for b in &crate::debloat::browsers::ALL { v.open.insert(format!("browser:{}", b.id)); }
        for e in CATALOG.entries.iter().filter(|e| !e.one.is_empty()) { v.open.insert(format!("one:{}", e.one)); }
        v.open.extend(["more:colors", "more:news"].map(String::from));
    }
    /// The page is short, but each page, option, entry, place and program is still there, and nothing lies on anything else
    #[test]
    fn nothing_got_lost() {
        crate::monkey::apart("settingsall");
        for p in PAGES.iter().filter(|p| !p.0.is_empty()) { assert_eq!(AREAS.iter().flat_map(|a| a.2).filter(|x| **x == p.0).count(), 1, "{} is in one area", p.0); }
        assert!(AREAS.iter().flat_map(|a| a.2).all(|x| PAGES.iter().any(|p| p.0 == *x)));
        for (page, keys) in PAGES.iter().filter_map(|p| Some((p.0, first(p.0)?))) { for k in keys { assert!(config::option(k).is_some_and(|o| o.page == page), "{page} {k}"); } }
        for (w, font) in [(1080, ""), (860, "Cascadia Code"), (640, "")] {
            crate::monkey::furnish(true, "dark");
            config::set_for_test("font", font);
            for (k, v) in [("weather", "on"), ("own_text", "x"), ("dock_screens", "all"), ("theme", "time"), ("mullvad", "on"), ("mullvad_bar", "on"), ("bar_windows", "icons"), ("wall_auto", "on")] { config::set_for_test(k, v); }
            for p in PAGES.iter().map(|p| p.0).filter(|p| !p.is_empty() && *p != "wall") {
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 700 }, owner: None };
                let (me, v) = win::open(Settings::new(p, 1.0), style).unwrap();
                {
                    let mut v = v.borrow_mut();
                    v.me = me;
                    v.resize();
                    let e: Vec<&str> = CATALOG.entries.iter().map(|e| e.id.as_str()).collect();
                    for (n, id) in e.into_iter().enumerate() { v.states.insert(id, if n % 5 == 0 { State::Already } else { State::Open }); }
                    // Closed first: calm, and at most a few screens long
                    v.paint();
                    assert!(v.tall < if w < 1000 { 2600.0 } else { 2000.0 } || p == "startup", "{p} is {} long", v.tall);
                    all_open(&mut v);
                    v.paint();
                    let tall = v.tall.max(700.0) + 40.0;
                    v.h = tall;
                    v.surface.size(w, tall as i32);
                    let l = crate::monkey::smudges(|| v.paint());
                    assert!(l.is_empty(), "{p} {w}: {l:?}");
                    let has = |f: &dyn Fn(&Act) -> bool| v.hots.iter().any(|h| f(&h.1));
                    for o in options(p).filter(|o| v.shown_here(o) && !desk::ELSEWHERE.contains(&o.key)) { assert!(has(&|a| matches!(a, Act::Opt(k, _) | Act::Slide(k) | Act::Type(k) if *k == o.key) || o.key == "accent" && *a == Act::Type("hex")), "{p}: {} is gone", o.key); }
                    if p == "debloat" { for e in CATALOG.entries.iter().filter(|e| !CATALOG.goes_along(&e.id)) { assert!(has(&|a| *a == Act::Pick(e.id.clone()) || *a == Act::Unfold(e.id.clone())), "{} is gone", e.id); } }
                    if p == "clean" { for (n, c) in cleanup::PLACES.iter().enumerate() { assert!(has(&|a| *a == Act::Clean(n)) || c.id == "old", "{} is gone", c.id); } }
                    if p == "get" { for (n, a) in more::apps().iter().enumerate() { assert!(has(&|x| *x == Act::Wish(n)) || v.have.contains(a.id), "{} is gone", a.name); } }
                    if p == "look" { for l in crate::ui::themes::LOOKS { assert!(has(&|a| *a == Act::Opt("colors", l.id.into())), "{} is gone", l.id); } }
                }
                win::close(me);
            }
        }
    }
    /// The search at the upper left: every option by its own title, and typing anywhere starts it
    #[test]
    fn finds_every_setting() {
        crate::monkey::apart("settingsseek");
        crate::monkey::furnish(true, "dark");
        config::set_for_test("font", "Cascadia Code");
        let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 860, bottom: 640 }, owner: None };
        let (me, v) = win::open(Settings::new("home", 1.0), style).unwrap();
        let mut v = v.borrow_mut();
        v.me = me;
        v.resize();
        (v.h, v.w) = (3000.0, 860.0);
        v.surface.size(860, 3000);
        for o in config::OPTIONS.iter().filter(|o| o.page != "wall") {
            v.seek.put(o.title);
            if !v.shown_here(o) { continue; }
            let l = crate::monkey::smudges(|| v.paint());
            assert!(l.is_empty(), "{}: {l:?}", o.title);
            let page = PAGES.iter().any(|p| p.0 == o.page && p.1.to_lowercase().contains(&o.title.to_lowercase()));
            assert!(v.hots.iter().any(|h| matches!(&h.1, Act::Opt(k, _) | Act::Slide(k) | Act::Type(k) if *k == o.key) || page && h.1 == Act::Page(o.page) || o.key == "accent" && h.1 == Act::Type("hex")), "{} is not found", o.title);
        }
        v.seek.put("zzzz"); v.paint();
        v.act(Act::Clear);
        assert!(v.seek.is_empty() && v.page == "home");
        v.typing = "";
        for c in "dock".encode_utf16() { v.message(WM_CHAR, WPARAM(c as usize), LPARAM(0)); }
        assert!(v.typing == "seek" && &*v.seek == "dock" && v.hots.iter().any(|h| h.1 == Act::Page("dock")));
        v.act(Act::Page("dock"));
        assert!(v.seek.is_empty() && v.page == "dock");
        // Into the debloater with the same word
        v.seek.put("telemetry");
        v.act(Act::ToDebloat);
        assert!(v.page == "debloat" && &*v.find == "telemetry" && v.seek.is_empty());
        // One press for a group of the clean-up takes only what is harmless
        v.go("clean");
        v.clean.clear();
        v.act(Act::CleanAll(0));
        assert!(!v.clean.is_empty() && v.clean.iter().all(|n| cleanup::PLACES[*n].pick && cleanup::PLACES[*n].group == 0));
        v.act(Act::CleanAll(0));
        assert!(v.clean.is_empty());
        drop(v);
        win::close(me);
    }
    /// One choice per group, deselect on second click, levels don't override it
    #[test]
    fn only_one_choice() {
        crate::monkey::apart("choices");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("debloat", 1.0);
        for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); }
        (v.pick, v.records) = (BTreeSet::new(), vec![]);
        let picked = |v: &Settings| v.pick.iter().filter(|i| i.starts_with("start.search.")).copied().collect::<Vec<_>>();
        for (id, want) in [("icon", vec!["start.search.icon"]), ("box", vec!["start.search.box"]), ("box", vec![]), ("label", vec!["start.search.label"])] { v.act(Act::Pick(format!("start.search.{id}"))); assert_eq!(picked(&v), want); }
        v.choose(Level::Strong);
        assert_eq!((picked(&v), v.left(Level::Strong) > 0), (vec!["start.search.label"], true));
        v.states.insert("start.search.hide", State::Already);
        v.act(Act::Pick("start.search.hide".into()));
        assert!(picked(&v).is_empty());
        v.choose(Level::Recommended);
        assert!(v.to_make().iter().all(|e| !e.id.starts_with("start.search.")));
    }
    /// The clean-up with everything it can show, crowded and in small windows, and what is ticked goes nowhere without a press
    #[test]
    fn cleans_up_in_groups() {
        crate::monkey::apart("cleanpage");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 1080, 740), ("dark", 760, 520)] {
            crate::monkey::furnish(true, theme);
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Settings::new("clean", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            for (n, p) in cleanup::PLACES.iter().enumerate() { let s = cleanup::Sum { bytes: (p.id != "store").then_some([5 << 30, 700 << 20, 0, 12 << 20][n % 4]), busy: if p.id == "browsers" { vec!["Browser".into(), "Another one".into()] } else { vec![] } }; v.message(SIZES, WPARAM(n), LPARAM(Box::into_raw(Box::new(s)) as isize)); }
            assert!(v.clean.iter().all(|n| cleanup::PLACES[*n].pick) && v.clean.len() > 6, "only what is harmless is ticked by itself");
            for scroll in [0.0, 400.0, 1e6] { v.scroll.jump(scroll); let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty(), "{l:?}"); if scroll == 0.0 { v.surface.save(&format!("clean-{theme}-{w}.bmp")); } let most = (v.tall - v.h).max(0.0); if v.scroll.now() > most { v.scroll.jump(most); v.paint(); } }
            v.surface.save(&format!("clean-end-{theme}-{w}.bmp"));
            v.act(Act::See(0));
            let l: Vec<cleanup::Item> = (0..30).map(|n| cleanup::Item { path: format!(r"C:\Users\Public\Downloads\folder {n}\A program with a rather long name, version {n}.exe").into(), size: (30 - n) << 26, days: n * 40 }).collect();
            v.message(LOOKED, WPARAM(Box::into_raw(Box::new(l)) as usize), LPARAM(0));
            assert!(v.look.as_ref().unwrap().ticked.is_empty());
            v.act(Act::SeeTick(1)); v.act(Act::SeeTick(3)); v.act(Act::SeeTick(3));
            let l = crate::monkey::smudges(|| v.paint());
            assert!(l.is_empty() && v.look.as_ref().unwrap().ticked.len() == 1 && v.hots.iter().any(|h| h.1 == Act::SeeGo), "{l:?}");
            v.surface.save(&format!("clean-look-{theme}-{w}.bmp"));
            v.act(Act::SeeBack);
            assert!(v.look.is_none());
            v.go("get");
            v.half = [more::apps().iter().find(|a| a.name == "Claude").unwrap().id].into();
            v.act(Act::Set(2));
            assert!(v.wish.len() > 5);
            assert_eq!(v.hots.iter().filter(|h| matches!(h.1, Act::Set(n) if n < 99)).count(), more::sets().len(), "every set is there in a narrow window too");
            let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty(), "{l:?}");
            v.surface.save(&format!("get-{theme}-{w}.bmp"));
            v.find.put("claude"); v.paint();
            v.surface.save(&format!("get-found-{theme}-{w}.bmp"));
            assert!(v.hots.iter().filter(|h| matches!(h.1, Act::Wish(_))).count() < 4);
            v.act(Act::Set(2)); assert!(v.wish.is_empty(), "pressing a set again takes it back");
            drop(v);
            win::close(me);
        }
    }
    /// What opening each page takes on the window's own thread, with the real data of this PC
    #[test]
    #[ignore = "measures"]
    fn what_pages_take() {
        crate::monkey::apart("settingstime");
        crate::monkey::furnish(true, "dark");
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.0;
        let t = std::time::Instant::now();
        let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 740 }, owner: None };
        let s = Settings::new("bar", 1.0);
        println!("{:7.1} ms reading everything", ms(t));
        for (n, f) in [("facts", (|| { facts::look(); }) as fn()), ("packages", || { packages::of(""); }), ("numbers", || { measure::now(); }), ("startup", || { startup::list(); }), ("journal", || { journal::standing(); }), ("steps", || { for e in &CATALOG.entries { for s in &e.steps { std::hint::black_box(steps::how(s, &Whom(None), &[])); } } })] { let t = std::time::Instant::now(); f(); println!("{:7.1} ms of it: {n}", ms(t)); }
        let (me, v) = win::open(s, style).unwrap();
        { let mut v = v.borrow_mut(); v.me = me; v.resize(); v.paint(); }
        for p in PAGES.iter().map(|p| p.0).filter(|p| !p.is_empty()) {
            let t = std::time::Instant::now(); v.borrow_mut().go(p); let a = ms(t);
            let t = std::time::Instant::now(); v.borrow_mut().paint(); let b = ms(t);
            let t = std::time::Instant::now(); v.borrow_mut().paint();
            println!("{a:7.1} ms opening, {b:6.1} ms first picture, {:6.1} ms second  {p}", ms(t));
        }
        win::close(me);
    }
    /// Protection is only turned off after two confirmations, and never by a setup or a copied choice
    #[test]
    fn protection_needs_two_yeses() {
        crate::monkey::apart("guarded");
        for theme in ["dark", "light"] {
            crate::monkey::furnish(theme == "dark", theme);
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 740 }, owner: None };
            let (me, v) = win::open(Settings::new("debloat", 1.0), style).unwrap();
            {
                let mut v = v.borrow_mut();
                (v.me, v.records, v.pick) = (me, vec![], BTreeSet::new());
                for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); }
                v.facts.insert("tamper", true); v.facts.insert("onlyedge", false);
                v.resize();
                let guarded = |v: &Settings| v.to_make().iter().filter(|e| e.guarded()).count();
                v.choose(Level::Max);
                assert_eq!(guarded(&v), 0);
                v.choose(Level::Minimal);
                assert!(guarded(&v) == 0 && v.left(Level::Minimal) > v.left(Level::Max) && ["apps.edge", "services.search", "apps.photos"].iter().all(|i| v.pick.contains(i)) && !v.pick.contains("apps.store"));
                v.paint();
                v.surface.save(&format!("minimal-{theme}.bmp"));
                v.act(Act::Pick("security.uac".into()));
                v.choose(Level::Minimal);
                assert_eq!(guarded(&v), 0, "no level chooses protection, and a press on a level takes it out again");
                v.pick.clear();
                for id in ["defender", "smartscreen", "uac", "updates"] { v.act(Act::Pick(format!("security.{id}"))); }
                assert_eq!(guarded(&v), 3, "Defender is locked while Tamper Protection is on");
                v.find.put("Recommended: keep");
                v.paint();
                assert!(v.hots.iter().any(|h| h.1 == Act::Tamper) && !v.hots.iter().any(|h| h.1 == Act::Pick("security.defender".into())));
                v.surface.save(&format!("security-{theme}-locked.bmp"));
                // Says so above the entries, but only to somebody who turned other protection off
                assert!(!v.still_on() && v.waiting("").is_empty());
                v.states.insert("security.uac", State::Ours);
                let e = CATALOG.get("services.split").unwrap();
                v.records = vec![Record { n: 1, run: "2026-12-27 15:23:13".into(), entry: e.id.clone(), step: e.steps[0].clone(), was: steps::Was::Reg { value: None, made: None } }];
                (v.started, v.find) = ("2026-12-22 06:33:28".into(), Field::default());
                v.paint();
                assert!(v.still_on() && [Act::Ask(Box::new(Act::Pc)), Act::Tamper].iter().all(|a| v.hots.iter().any(|h| h.1 == *a)));
                v.surface.save(&format!("notices-{theme}.bmp"));
                v.started = "2026-12-27 18:00:00".into();
                assert!(v.waiting(&v.started).is_empty(), "restarted since");
                v.records.clear();
                v.states.insert("security.uac", State::Open);
                v.find.put("Recommended: keep");
                v.facts.insert("tamper", false);
                v.act(Act::Pick("security.defender".into()));
                assert_eq!(guarded(&v), 4);
                v.paint();
                v.surface.save(&format!("security-{theme}.bmp"));
                v.act(Act::Review);
                let may = |v: &mut Settings| { v.paint(); v.hots.iter().any(|h| h.1 == Act::Apply) };
                assert!(!may(&mut v));
                v.act(Act::Sure);
                assert!(!may(&mut v), "one yes isn't enough");
                v.act(Act::Unsafe);
                assert!(may(&mut v));
                v.surface.save(&format!("security-{theme}-review.bmp"));
                v.act(Act::Sure);
                assert!(!may(&mut v));
                v.act(Act::Cancel);
                v.act(Act::Review);
                assert!(!v.unsafe_ok && !may(&mut v), "both start again");
            }
            win::close(me);
        }
        let ids: Vec<String> = CATALOG.entries.iter().filter(|e| e.guarded()).map(|e| e.id.clone()).collect();
        assert!(care::Setup::read(&format!(r#"{{"hyper":1,"debloat":{ids:?}}}"#)).is_err() && more::unpack(&more::pack(&ids.iter().map(String::as_str).collect::<Vec<_>>())).unwrap().is_empty());
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn debloat_look() {
        crate::monkey::apart("settingslook");
        crate::monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 7600 }, owner: None };
        let (me, v) = win::open(Settings::new("debloat", 1.0), style).unwrap();
        { let mut v = v.borrow_mut(); v.me = me; v.resize(); for a in ["snap.tabs.3", "start.pins.mine", "explorer.open.home", "services.search", "games.memory", "system.care", "system.menus"] { v.act(Act::Pick(a.into())); } v.act(Act::Unfold("one:letters".into())); v.paint(); v.surface.save("debloat.bmp"); v.act(Act::Review); v.paint(); v.surface.save("review.bmp"); }
        // What only the last level has, open and chosen
        { let mut v = v.borrow_mut(); let kept = v.states.clone(); v.review = false; v.open = ["group:services", "group:system"].map(String::from).into(); for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); } v.choose(Level::Minimal); v.paint(); v.surface.save("minimal-entries.bmp"); (v.page, v.level, v.states, v.open) = ("debloat", None, kept, BTreeSet::new()); }
        // Readme picture of an untouched PC
        { let mut v = v.borrow_mut(); (v.review, v.pick, v.records, v.scale) = (false, BTreeSet::new(), vec![], 1.0); for e in &CATALOG.entries { let now = if e.one.is_empty() && v.state(&e.id) == State::NotHere { State::NotHere } else { State::Open }; v.states.insert(&e.id, now); } v.choose(Level::Recommended); (v.w, v.h) = (1080.0, 740.0); v.surface.size(1080, 740); v.paint(); v.surface.save("readme-debloat.bmp"); v.go("home"); v.paint(); v.surface.save("home.bmp"); v.page = "debloat"; for a in ["games.memory", "services.search", "system.restore"] { v.act(Act::Pick(a.into())); } v.act(Act::Review); v.paint(); v.surface.save("readme-red.bmp"); v.act(Act::Sure); v.paint(); v.surface.save("sure.bmp"); }
        win::close(me);
    }
    /// Renders the pages in AB_PAGES with the themes in AB_COLORS
    #[test]
    #[ignore = "only draws, for a look"]
    fn options_look() {
        crate::monkey::apart("optionslook");
        crate::monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        for colors in std::env::var("AB_COLORS").unwrap_or("plain".into()).split(',') {
            config::set_for_test("colors", colors);
            for page in std::env::var("AB_PAGES").unwrap_or("look,bar,dock,launcher,files,keys,link,system".into()).split(',') {
                let page = PAGES.iter().map(|p| p.0).find(|p| *p == page).expect("no such page");
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 700 }, owner: None };
                let (me, v) = win::open(Settings::new(page, 1.0), style).unwrap();
                { let mut v = v.borrow_mut(); v.me = me; v.resize(); if let Ok(q) = std::env::var("AB_SEEK") { v.seek.put(&q); }
                    if let Ok(l) = std::env::var("AB_OPEN") { v.open.extend(l.split(',').map(String::from)); } v.paint(); let tall = v.tall.max(700.0); v.h = tall; v.surface.size(1080, tall as i32); v.paint(); v.surface.save(&format!("options-{colors}-{page}.bmp")); }
                win::close(me);
            }
        }
    }
    #[test]
    fn no_text_over_another() {
        crate::monkey::apart("settingstexts");
        let mut wrong = vec![];
        // Cascadia is the widest of the fonts to choose from
        for (theme, colors, w, h, font) in [("dark", "plain", 640, 360, ""), ("dark", "plain", 860, 520, ""), ("dark", "plain", 860, 520, "Cascadia Code"), ("light", "nord", 1080, 740, ""), ("dark", "plain", 1900, 1000, "")] {
            config::set_for_test("font", font);
            crate::monkey::furnish(true, theme);
            config::set_for_test("colors", colors);
            for (k, v) in [("weather", "on"), ("own_text", "x"), ("dock_screens", "all"), ("theme", if theme == "dark" { "dark" } else { "light" }), ("mullvad_bar", "on")] { config::set_for_test(k, v); }
            for p in PAGES.iter().filter(|p| !p.0.is_empty()).map(|p| p.0).chain(["hello"]) { for auto in ["off", "on"] {
                if auto == "on" && p != "wall" { continue; }
                config::set_for_test("wall_auto", auto);
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
                let (me, v) = win::open(Settings::new(p, 1.0), style).unwrap();
                let mut v = v.borrow_mut();
                v.me = me;
                v.resize();
                v.paint();
                let tall = v.tall.max(h as f32);
                v.h = tall;
                v.surface.size(w, tall as i32);
                for c in crate::monkey::smudges(|| v.paint()) { wrong.push(format!("{p} {w}: {c}")); }
                drop(v);
                win::close(me);
            } }
        }
        assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
    }
    /// Save, change, wear, delete and bring back, and look around without losing what was there
    #[test]
    fn templates_of_your_own() {
        crate::monkey::apart("settingstemplates");
        for (w, font) in [(860, "Cascadia Code"), (1080, "")] {
            crate::monkey::furnish(true, "dark");
            config::change(|c| { c.own.clear(); (c.look_before, c.look_tried) = (None, None); });
            config::set_for_test("font", font);
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 740 }, owner: None };
            let (me, v) = win::open(Settings::new("templates", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            let look = |v: &mut Settings, name: &str| {
                v.h = 740.0; v.paint();
                let tall = v.tall.max(740.0); v.h = tall; v.surface.size(w, tall as i32);
                let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty(), "{w} {name}: {l:?}");
                assert!(v.hots.iter().all(|h| h.0.x < NAV || h.0.right() <= v.w + 0.5), "{w} {name}: something sticks out");
                v.surface.save(&format!("templates-{name}-{w}.bmp"));
            };
            look(&mut v, "all");
            v.act(Act::SaveLook);
            assert!(v.typing == "template" && cfg().own.is_empty(), "a name first");
            v.words.put("Work");
            v.act(Act::SaveLook);
            v.write_in("template"); v.words.put("A name as long as it may be here"); v.act(Act::SaveLook);
            assert_eq!(cfg().own.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Work", "A name as long as it may be he"]);
            v.act(Act::WearOwn(0));
            v.act(Act::Opt("dock_size", "60".into()));
            assert!(v.hots.iter().any(|h| h.1 == Act::KeepOwn(0)) || { v.paint(); v.hots.iter().any(|h| h.1 == Act::KeepOwn(0)) }, "a change can be kept");
            look(&mut v, "own");
            v.act(Act::KeepOwn(0));
            assert!(cfg().own[0].options["dock_size"] == "60" && cfg().own_worn() == Some((0, false)));
            v.act(Act::DropOwn(0));
            assert_eq!(cfg().own.len(), 1);
            look(&mut v, "deleted");
            v.act(Act::Undrop);
            assert_eq!(cfg().own[0].name, "Work");
            for id in ["linux", "win11"] { v.act(Act::Opt("design", id.into())); }
            assert!(cfg().get("dock") == "off" && v.hots.iter().any(|h| h.1 == Act::LookBefore) || { v.paint(); v.hots.iter().any(|h| h.1 == Act::LookBefore) });
            v.act(Act::LookBefore);
            assert!(cfg().get("dock_size") == "60" && cfg().linux());
            v.act(Act::CopyOwn(0));
            look(&mut v, "end");
            drop(v);
            win::close(me);
        }
    }
    /// A place that is taken stays taken, and the row says by what
    #[test]
    fn says_what_is_there_already() {
        crate::monkey::apart("settingsclash");
        for (w, font) in [(860, "Cascadia Code"), (1080, "")] {
            crate::monkey::furnish(true, "dark");
            for (k, v) in [("font", font), ("dock_edge", "bottom"), ("bar_edge", "top")] { config::set_for_test(k, v); }
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 740 }, owner: None };
            let (me, v) = win::open(Settings::new("bar", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            v.paint();
            let tall = v.tall;
            let told = |v: &mut Settings| { let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty(), "{l:?}"); v.clash.map(|c| c.0) };
            v.act(Act::Opt("bar_edge", "bottom".into()));
            assert_eq!((cfg().get("bar_edge"), told(&mut v)), ("top", Some("bar_edge")));
            assert!(v.tall > tall, "there is a line for it");
            v.surface.save(&format!("clash-{w}.bmp"));
            // Does what it says, and the way is free
            v.act(Act::Opt("dock_edge", "left".into()));
            v.act(Act::Opt("bar_edge", "bottom".into()));
            assert_eq!((cfg().get("bar_edge"), told(&mut v)), ("bottom", None));
            v.act(Act::Page("dock"));
            v.act(Act::Opt("dock_edge", "bottom".into()));
            assert_eq!((cfg().get("dock_edge"), told(&mut v)), ("left", Some("dock_edge")));
            v.act(Act::Opt("dock", "off".into()));
            assert_eq!((cfg().get("dock"), told(&mut v)), ("on", Some("dock")));
            drop(v);
            win::close(me);
        }
    }
    #[test]
    fn chooses_the_wallpaper() {
        use sys::walls;
        let _alone = walls::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::monkey::apart("settingswall");
        for theme in ["dark", "light"] {
            crate::monkey::furnish(true, theme);
            for auto in ["on", "off"] {
                for (k, v) in [("wall_auto", auto), ("wall_web", "on")] { config::set_for_test(k, v); }
                let p = crate::ui::wall::paint(if theme == "dark" { "moon" } else { "silk" }, 960, 540, 5, crate::ui::wall::inks(theme == "dark"));
                walls::put_for_test(&p, theme == "dark", "wall_k_space", "https://wallhaven.cc/w/abc123");
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 740 }, owner: None };
                let (me, v) = win::open(Settings::new("wall", 1.0), style).unwrap();
                let mut v = v.borrow_mut();
                v.me = me;
                v.look_at_wall();
                v.resize();
                v.paint();
                v.surface.save(&format!("settings-wall-{theme}-{auto}.bmp"));
                let has = |v: &Settings, a: Act| v.hots.iter().any(|h| h.1 == a);
                assert_eq!([Act::NeverWall, Act::Opt("wall_k_cars", "on".into())].map(|a| has(&v, a)), [auto == "on"; 2]);
                assert_eq!([Act::WallPage, Act::KeepWall, Act::LikeThis, Act::Mine].map(|a| has(&v, a)), [auto == "on"; 4]);
                assert!(has(&v, Act::Opt("wall_auto", if auto == "on" { "off" } else { "on" }.into())));
                if auto == "on" {
                    v.act(Act::NextWall);
                    assert_eq!(v.note.as_deref(), Some("Looking for another one"));
                    v.act(Act::Opt("wall_k_cars", "on".into()));
                    assert!(cfg().on("wall_k_cars"));
                    config::set_for_test("wall_k_cars", "off");
                    v.act(Act::LikeThis);
                    v.paint();
                    assert!(walls::liked("test"));
                    v.act(Act::LikeThis);
                    assert!(!walls::liked("test"));
                }
                drop(v);
                win::close(me);
            }
        }
        walls::again();
    }
    /// Every part of the wallpaper page, full of long names, in every width
    #[test]
    fn a_gallery_of_wallpapers() {
        use sys::walls::{self, Card, Pick};
        let _alone = walls::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::monkey::apart("gallery");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 1080, 740), ("dark", 700, 520)] {
            crate::monkey::furnish(true, theme);
            for (k, v) in [("wall_auto", "off"), ("wall_web", "on"), ("wall", "own"), ("wall_live", "on"), ("wall_film", "")] { config::set_for_test(k, v); }
            let p = crate::ui::wall::paint(if theme == "dark" { "moon" } else { "silk" }, 960, 540, 5, crate::ui::wall::inks(theme == "dark"));
            walls::put_for_test(&p, theme == "dark", "wall_k_space", "https://wallhaven.cc/w/abc123");
            let now = walls::state().of(theme == "dark")[0].clone();
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Settings::new("wall", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.look_at_wall();
            v.resize();
            v.act(Act::WallTab(1));
            assert!(v.gallery.busy, "the first category is asked for as soon as somebody looks");
            let l: Vec<Card> = (0..40).map(|n| Card::Kept(Pick { id: format!("g{n}"), title: format!("A picture with a rather long name, number {n}"), film: if n % 4 == 0 { "x.mp4".into() } else { String::new() }, ..now.clone() })).collect();
            let old = v.gallery.turn;
            v.act(Act::Shelf("wall_k_sea"));
            v.hear_gallery(gallery::News::Cards(old, Ok((l.clone(), true))));
            assert!(v.gallery.cards.is_empty(), "an answer to an older question is dropped");
            let turn = v.gallery.turn;
            v.hear_gallery(gallery::News::Cards(turn, Ok(([&l[..], &l[..3]].concat(), true))));
            assert!(v.gallery.cards.len() == 40 && v.gallery.more, "each one once");
            for n in 0..40 { if n != 5 { let k = crate::ui::wall::KINDS[n % 11].id; v.hear_gallery(gallery::News::Small(format!("g{n}"), Some(crate::ui::wall::paint(k, 240, 135, n as u32 + 1, crate::ui::wall::inks(theme == "dark"))))); } }
            v.hover = Some(Act::Hang(1));
            for tab in [1, 0, 2, 3] {
                v.act(Act::WallTab(tab));
                if tab == 0 { config::set_for_test("wall_auto", "on"); config::set_for_test("wall_k_cars", "off"); v.look_at_wall(); }
                for scroll in [0.0, 1e6] {
                    v.scroll.jump(scroll);
                    let l = crate::monkey::smudges(|| v.paint());
                    assert!(l.is_empty(), "{theme} {w} {tab}: {l:?}");
                    let most = (v.tall - v.h).max(0.0);
                    if v.scroll.now() > most { v.scroll.jump(most); v.paint(); }
                    v.surface.save(&format!("wall-{theme}-{w}-{tab}{}.bmp", if scroll > 0.0 { "-end" } else { "" }));
                    assert!(v.hots.iter().all(|h| h.0.x < NAV || h.0.right() <= v.w + 0.5), "nothing sticks out");
                }
                config::set_for_test("wall_auto", "off");
            }
            v.act(Act::WallTab(1));
            v.act(Act::Hang(2));
            v.paint();
            v.hear_gallery(gallery::News::Hung(Err("That one is gone".into())));
            assert!(v.note.as_deref() == Some("That one is gone") && cfg().get("wall") == "own", "nothing changes when it fails");
            v.act(Act::Hang(2));
            config::set_for_test("wall_live", "off");
            v.hear_gallery(gallery::News::Hung(Ok(now.clone())));
            assert!(cfg().get("wall") == "picked" && !cfg().on("wall_live") && walls::on() && !walls::due(theme == "dark", 1), "it stays until somebody chooses another one");
            v.hear_gallery(gallery::News::Hung(Ok(Pick { film: "x.mp4".into(), ..now })));
            assert!(cfg().on("wall_live"), "a video needs it");
            v.act(Act::Mine);
            assert!(cfg().get("wall") == "own" && !walls::on());
            config::set_for_test("wall_web", "off");
            for a in [Act::Shelf("wall_k_sea"), Act::MoreWalls] { v.act(a); assert!(!v.gallery.busy, "switched off: nothing is asked"); }
            v.act(Act::Shelf(walls::LIKED));
            assert!(v.gallery.busy, "what is on this PC can still be seen");
            config::set_for_test("wall_web", "on");
            let turn = v.gallery.turn;
            v.hear_gallery(gallery::News::Cards(turn, Err("api answered 429".into())));
            v.paint();
            drop(v);
            win::close(me);
        }
        walls::again();
    }
    #[test]
    fn places_of_mullvad() {
        use sys::mullvad::{self, Stand, State};
        let (_one, _s) = mullvad::tests::stand_in(true);
        crate::monkey::apart("settingsvpn");
        crate::monkey::furnish(true, "dark");
        mullvad::set_for_test(Some(State { stand: Stand::On, country: "Sweden".into(), city: "Malmö".into(), host: "se-mma-wg-001".into() }));
        let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 740 }, owner: None };
        let (me, v) = win::open(Settings::new("vpn", 1.0), style).unwrap();
        let mut v = v.borrow_mut();
        v.me = me;
        v.places.fill_for_test();
        v.resize();
        let n = v.places.lines.iter().position(|l| matches!(l, crate::shell::vpn::Line::Place { name, .. } if name == "Sweden")).unwrap();
        v.act(Act::Fold(n));
        v.surface.save("settings-vpn.bmp");
        assert!(v.hots.iter().any(|h| h.1 == Act::Connect) && v.hots.iter().any(|h| h.1 == Act::Place(n + 1)), "the cities are there");
        v.act(Act::Type("place"));
        for c in "berl".encode_utf16() { v.message(WM_CHAR, WPARAM(c as usize), LPARAM(0)); }
        assert_eq!(v.places.lines.len(), 1);
        v.act(Act::Place(0));
        assert_eq!(cfg().vpn_last[0], "de ber");
        drop(v);
        win::close(me);
        mullvad::set_for_test(None);
    }
    #[test]
    fn the_first_minute() {
        crate::monkey::apart("hello");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 860, 520)] {
            crate::monkey::furnish(false, theme);
            for step in 0..hello::STEPS {
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
                let (me, v) = win::open(Settings { step, ..Settings::new("hello", 1.0) }, style).unwrap();
                let mut v = v.borrow_mut();
                v.me = me;
                v.resize();
                v.paint();
                v.surface.save(&format!("hello-{theme}-{step}.bmp"));
                let has = |v: &Settings, a: &Act| v.hots.iter().any(|h| h.1 == *a);
                assert!(has(&v, &Act::Done(0)), "there is always a way out");
                assert_eq!((has(&v, &Act::Step(step + 1)), has(&v, &Act::Install), has(&v, &Act::Done(1))), (step < 2, step == 2, step == 2));
                if step < 2 { v.act(Act::Step(step + 1)); assert_eq!(v.step, step + 1); }
                drop(v);
                win::close(me);
            }
        }
    }
    /// Read only: what the levels would still change here, and what stays because it is in use
    #[test]
    #[ignore = "a look at this PC"]
    fn what_is_open_here() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let v = Settings::new("debloat", 1.0);
        for e in CATALOG.entries.iter().filter(|e| e.level != Level::Hand && matches!(v.state(&e.id), State::Open | State::Part)) {
            println!("{:?} | {:?} | {} | {} | restart {:?} | {} | {}", e.level, v.state(&e.id), e.id, e.title, e.restart, v.kept(e).map_or(if v.may(e) { "free".into() } else { "locked".to_string() }, |k| format!("stays: {k}")), if e.danger.is_empty() { String::new() } else { format!("RED {}", e.danger) });
        }
    }
    /// Read only: entries whose steps don't apply to this Windows version
    #[test]
    #[ignore = "a look at this PC"]
    fn what_is_not_here() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let v = Settings::new("debloat", 1.0);
        let apps = packages::of("");
        println!("build {}, {} entries", facts::exact_build(), CATALOG.entries.len());
        for e in &CATALOG.entries {
            let h: Vec<How> = e.steps.iter().map(|s| steps::how(s, &Whom(None), &apps)).collect();
            let gone: Vec<String> = e.steps.iter().zip(&h).filter(|x| *x.1 == How::Missing).map(|x| match x.0 { Step::Service { name, .. } => format!("service {name}"), Step::Task(t) => format!("task {t}"), Step::App(a) => format!("app {a}"), Step::Special(s) => format!("special {s}"), Step::Reg { path, name, .. } => format!("reg {path} {name}"), Step::Gone(p) => format!("key {p}") }).collect();
            if !gone.is_empty() { println!("{:?} | {} | {} of {} | {}", v.state(&e.id), e.id, gone.len(), e.steps.len(), gone.join("; ")); }
        }
    }
    /// The card about controlled folder access: every state, and a button only where it helps
    #[test]
    fn says_whether_windows_lets_it_save() {
        use allow::Stand::*;
        crate::monkey::apart("guard");
        const AT: u64 = 134_116_000_000_000_000;
        for theme in ["dark", "light"] {
            crate::monkey::furnish(theme == "dark", theme);
            for (w, k) in [(1080, 1.0), (860, 1.0), (1620, 1.5)] {
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 1500 }, owner: None };
                let (me, v) = win::open(Settings::new("system", 1.0), style).unwrap();
                {
                    let mut v = v.borrow_mut();
                    v.me = me;
                    v.resize();
                    (v.scale, v.w, v.h) = (k, w as f32 / k, 1500.0 / k);
                    for (n, (guard, asks)) in [((Off, 0, true), false), ((Yes(AT, None), 0, true), false), ((Yes(AT, Some(("hBrowser", AT + 9))), 0, true), true), ((No(None), 0, true), true), ((No(Some(("Hyper", AT))), 3, true), true), ((No(None), 1, false), false)].into_iter().enumerate() {
                        v.guard = guard;
                        v.paint();
                        let most = (v.tall - v.h).max(0.0);
                        v.scroll.jump(most);
                        let l = crate::monkey::smudges(|| v.paint());
                        assert!(l.is_empty(), "{guard:?} {w}: {l:?}");
                        let has = |a: Act| v.hots.iter().any(|h| h.1 == a);
                        assert_eq!((has(Act::Allow), has(Act::Waiting)), (asks, guard.1 > 0), "{guard:?}");
                        for (r, _) in &v.hots { assert!(r.right() <= v.w + 0.1, "{r:?}"); }
                        v.surface.save(&format!("guard-{n}-{w}-{theme}.bmp"));
                    }
                }
                win::close(me);
            }
        }
    }
    #[test]
    fn care_pages() {
        use crate::debloat::{gone::{Known, Left, What}, rights::{App, Right}};
        crate::monkey::apart("care");
        crate::monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        config::change(|c| c.updates_seen = vec![config::Update { build: "26300.1500".into(), before: 26200, at: "2026-12-12".into(), returned: CATALOG.entries.iter().take(3).map(|e| e.id.clone()).collect() }]);
        let shot = |page: &'static str, f: &dyn Fn(&mut Settings)| {
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 1080, bottom: 620 }, owner: None };
            let (me, v) = win::open(Settings::new(page, 1.0), style).unwrap();
            { let mut v = v.borrow_mut(); v.me = me; f(&mut v); v.resize(); v.paint(); v.surface.save(&format!("care-{page}.bmp")); }
            win::close(me);
        };
        shot("apps", &|v| {
            v.installed = Some(vec![Installed { title: "Another App".into(), maker: "Somebody".into(), how: Remove::Command(String::new()) }]);
            v.leaving = Some(care::Leaving { who: Known { title: "Example App 2.1".into(), ..Default::default() }, left: None, said: None, looks: true });
            v.care_news(care::News::Left(vec![Left { what: What::Folder(r"C:\Program Files\Example App".into()), why: "Its own folder".into(), sure: true, size: 210_000_000 }, Left { what: What::Folder(r"C:\Users\me\AppData\Roaming\Example App".into()), why: "Settings and data under its name".into(), sure: false, size: 3_000_000 }, Left { what: What::Service("ExampleSvc".into()), why: "A service of it".into(), sure: false, size: 0 }]));
            assert_eq!(v.leaving.as_ref().unwrap().left.as_ref().unwrap().iter().map(|x| x.1).collect::<Vec<_>>(), [true, false, false], "only what is sure");
            v.act(Act::Leave(12));
            assert!(!v.leaving.as_ref().unwrap().left.as_ref().unwrap()[2].1, "a service is only mentioned");
        });
        shot("rights", &|v| { let a = |n: &str, may, last| App { key: n.into(), name: n.into(), may, last, now: last == 1 }; v.rights = vec![Right { kind: 0, on: true, programs: Some(true), apps: vec![a("Example Chat", None, 1), a("Camera", Some(true), 0), a("Maps", Some(false), 0)] }, Right { kind: 2, on: false, programs: None, apps: vec![] }]; v.open.insert("right:Microphone".into()); });
        shot("get", &|v| { v.have = ["Git.Git"].into(); v.setup = Some(care::Setup { entries: CATALOG.entries.iter().take(12).map(|e| e.id.clone()).collect(), apps: vec!["Git.Git".into(), "Mozilla.Firefox".into()], look: Some(cfg().look_code()) }); });
        shot("history", &|_| {});
        let mut v = Settings::new("get", 1.0);
        for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); }
        (v.pick, v.records) = (BTreeSet::new(), vec![]);
        v.setup = Some(care::Setup { entries: CATALOG.entries.iter().take(12).map(|e| e.id.clone()).collect(), apps: vec!["Mozilla.Firefox".into()], look: None });
        v.act(Act::Along(2));
        assert!(v.setup.is_none() && v.review && v.page == "debloat" && !v.pick.is_empty() && v.work.is_none());
    }
    #[test]
    fn scenes_by_hand() {
        crate::monkey::apart("scenepage");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("scenes", 1.0);
        for (name, many) in [("Work", 1), ("work", 1), ("  ", 1), ("Evening", 2)] { v.write_in("scene"); v.words.put(name); v.act(Act::Scene(11, 0)); assert_eq!(cfg().scenes.len(), many, "{name}"); }
        v.act(Act::Scene(8, 0));
        assert_eq!(cfg().scenes[0].at, Some(18 * 60));
        for _ in 0..13 { v.act(Act::Scene(8, 0)); }
        assert_eq!(cfg().scenes[0].at, Some(30), "past midnight");
        v.act(Act::Scene(10, 0));
        v.act(Act::Scene(9, 1));
        assert_eq!((cfg().scenes.len(), cfg().scenes[0].at), (1, None));
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn settings_hold() {
        crate::monkey::apart("settings");
        for (seed, (linux, theme, w, h)) in [(true, "dark", 1080, 740), (false, "light", 860, 520), (true, "light", 500, 300), (false, "dark", 1900, 1000)].into_iter().enumerate() {
            crate::monkey::furnish(linux, theme);
            for (n, p) in PAGES.iter().filter(|p| !p.0.is_empty()).enumerate() {
                let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
                let (me, v) = win::open(Settings::new(p.0, 1.0), style).unwrap();
                { let mut v = v.borrow_mut(); v.me = me; v.resize(); v.paint(); v.surface.save(&format!("set-{seed}-{}.bmp", p.0)); }
                drop(v);
                crate::monkey::play(me, (w, h), (seed * 100 + n + 1) as u64, 60);
                win::close(me);
            }
        }
    }
}
