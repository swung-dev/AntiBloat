//! Task Manager, its own process. Does nothing while minimised.
pub mod act;
mod data;
pub mod history;
mod machine;
mod online;
mod paint;
pub mod services;
mod slow;
pub mod table;

use crate::{
    config::{self, cfg}, debloat::startup::{self, Program}, files::ops,
    shell::{self, menu::{self, item, line}, sh},
    sys::{self, apps, procs::{self, Raw}},
    ui::{Glide, ask, draw::*, field::{BLINK, Did, EDIT, Field}, kit::step, win::{self, DONE, View}},
};
use act::{No, Who};
use data::{Proc, Sampler, Snap};
use machine::Machine;
use services::{Do, Service};
use std::{cell::RefCell, collections::{HashMap, HashSet}, rc::Rc, time::Instant};
use table::{Column, Key, Line, Wish};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Ole::OleInitialize, RemoteDesktop::*}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};

const SNAP: u32 = win::APP + 130; // w: Box<(Option<Vec<Proc>>, Machine)>
const SERVED: u32 = win::APP + 131; // w: Box<Vec<Service>>
const SAID: u32 = win::APP + 132; // w: Box<Result<String, No>>, what became of something that took a while
const GOTO: u32 = win::APP + 133; // w: page
const DRIVES: u32 = win::APP + 134; // w: Box<Vec<Drive>>
const ASKING: u32 = win::APP + 135;
const TOAST: usize = 1;
const HIDDEN: usize = 3;
/// Samples per graph
const PAST: usize = 61;

pub const PAGES: [(&str, &str, &str); 9] = [("processes", "Processes", "\u{E71D}"), ("performance", "Performance", "\u{E9D9}"), ("history", "App history", "\u{E81C}"), ("startup", "Startup apps", "\u{E7B5}"), ("users", "Users", "\u{E716}"), ("details", "Details", "\u{E8FD}"), ("services", "Services", "\u{EA86}"), ("slow", "What's slow", "\u{E9D2}"), ("online", "Connections", "\u{E774}")];
const SPANS: [(&str, usize); 3] = [("Today", 1), ("7 days", 7), ("30 days", 30)];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Page(usize), Vital(usize), Find, FindClear, New, End, More, Row(usize), Fold(usize), Switch(usize), Sort(usize), Bar, Device(usize), Cores, Span(usize), Forget, Rest, Ease, Place, Menu, Serve(u8), Yes, No, /** Action of a sentence */ Then(usize), Admin, Core(usize), AllCores, Order, Fix, Sheet }
/// Waits until the window is not busy with a message any more
struct Question { title: String, text: String, yes: &'static str, what: Box<dyn FnOnce(&mut Tasks)> }
/// Lies over the page
enum Sheet { Run { admin: bool }, /** Affinity mask, system mask */ Cores { who: Who, name: String, mask: usize, all: usize } }

struct Tasks {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, sampler: Option<Sampler>,
    page: usize, /** A new page slides in, 1: from below */ come: Glide, side_of: f32, snap: Snap, lines: Vec<Line>, /** Column, descending, per page */ sort: [(usize, bool); 9], scroll: Glide, sel: Option<Key>, open: HashSet<String>, find: Field, order: Field, typing: bool, drag: Option<f32>,
    /** History by name */ past: HashMap<String, Vec<f32>>, /** History per process: CPU, memory */ each: HashMap<Who, Vec<(f32, f32)>>, ticks: usize,
    device: usize, span: usize, said: Vec<slow::Said>, links: Vec<online::Link>, drives: Vec<crate::files::list::Drive>, startup: Vec<Program>, services: Vec<Service>, serving: Option<Instant>, used: Vec<(String, history::Use)>, people: Vec<table::Person>, chip: Vec<(&'static str, String)>, modules: Vec<(&'static str, String)>, name: String,
    sheet: Option<Sheet>, question: Option<Question>, /** Where the keys are, after Tab */ focus: Option<Hit>, /** Priority before efficiency mode was switched on here */ before: HashMap<Who, usize>, toast: Option<(String, bool)>, admin: bool, /** Somebody has pressed or moved something in it */ used_at: Instant, /** Last movement of the pointer, and where it was */ moved: (Instant, LPARAM),
}

pub fn run(page: &str) {
    unsafe { let _ = OleInitialize(None); }
    let page = PAGES.iter().position(|p| p.0 == page);
    first_in_line();
    // The elevated instance replaces the normal one
    let admin = sys::rights().up;
    if (!crate::first(if admin { "Hyper.Tasks.Admin" } else { "Hyper.Tasks" }) || !admin && unsafe { FindWindowW(w!("Hyper.Tasks"), None) }.is_ok()) && let Some(h) = win::other("Hyper.Tasks") {
        unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } } if let Some(p) = page { win::post(h, GOTO, p, 0); } return win::call_over(h);
    }
    if admin && let Ok(h) = unsafe { FindWindowW(w!("Hyper.Tasks"), None) } { win::post(h, WM_CLOSE, 0, 0); }
    let Ok((h, v)) = window(0.0, page).inspect_err(|e| crate::log(&format!("tasks: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().tasks.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(|m| {
        if m.message != ASKING || m.hwnd != h { return false; }
        // Not inside of a message of the window: it goes on counting while the question is open
        let q = v.borrow_mut().question.take();
        if let Some(q) = q && ask::sure(h, &q.title, &q.text, q.yes) { let mut v = v.borrow_mut(); (q.what)(&mut v); v.paint(); }
        true
    });
    shell::forget_all();
    win::forget();
    // A service that was stopped for a restart has to be started again first
    for t in WORK.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default() { let _ = t.join(); }
}
/// What changes something and takes a while. The window can close before it is done, the process cannot.
static WORK: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(vec![]);
fn work(me: HWND, f: impl FnOnce() -> Result<String, No> + Send + 'static) {
    let me = me.0 as isize;
    let t = std::thread::spawn(move || win::post(HWND(me as _), SAID, Box::into_raw(Box::new(f())) as usize, 0));
    if let Ok(mut l) = WORK.lock() { l.retain(|t| !t.is_finished()); l.push(t); }
}
/// Like the one of Windows: it has to answer when everything else is busy
fn first_in_line() { use windows::Win32::System::Threading::*; unsafe { let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS); } }
/// `scale`: only for tests, 0 uses the screen's
fn window(scale: f32, page: Option<usize>) -> windows::core::Result<(HWND, Rc<RefCell<Tasks>>)> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    // Pausing isn't kept
    if cfg().tasks.pace == Some(0) { keep(|t| t.pace = None); }
    let c = cfg();
    let size = c.tasks.size.filter(|_| scale == 0.0).map_or((1040.0, 660.0), |w| ((w.0 as f32).max(560.0), (w.1 as f32).max(400.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let v = Tasks {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, sampler: None,
        page: page.unwrap_or(c.tasks.page.min(8)), come: Glide::at(1.0), side_of: 1.0, snap: Snap { procs: vec![], pc: Default::default() }, lines: vec![], sort: [(1, true), (0, false), (1, true), (0, false), (1, true), (4, true), (0, false), (0, false), (1, true)], scroll: Glide::at(0.0), sel: None, open: HashSet::new(), find: Field::default(), order: Field::default(), typing: false, drag: None,
        past: HashMap::new(), each: HashMap::new(), ticks: 0,
        device: 0, span: 0, said: vec![], links: vec![], drives: vec![], startup: vec![], services: vec![], serving: None, used: vec![], people: vec![], chip: machine::processor(), modules: machine::modules(), name: sys::hardware::processor(),
        sheet: None, question: None, focus: None, before: HashMap::new(), toast: None, admin: sys::rights().up, used_at: Instant::now(), moved: (Instant::now(), LPARAM(0)),
    };
    let style = win::Style { class: "Hyper.Tasks", title: "Task Manager", style: WS_OVERLAPPEDWINDOW, ex: if c.tasks.top { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) }, rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = win::open(v, style)?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h); // icons come to this window
        ops::menus_dark(crate::ui::theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    {
        let mut v = v.borrow_mut();
        v.resize();
        v.enter();
        v.sampler = Some(Sampler::new(h, SNAP, pace(), v.want() | data::PROCS));
    }
    Ok((h, v))
}
/// Other windows lie over all of it, or it is on a desktop that is not shown
fn hidden(me: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let cloaked = |h: HWND| { let mut n = 0u32; unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut n as *mut _ as _, 4) }.is_ok() && n != 0 };
    if cloaked(me) { return true; }
    let (r, mut at) = (win::rect_of(me), me);
    while let Ok(h) = unsafe { GetWindow(at, GW_HWNDPREV) } {
        let o = win::rect_of(h);
        if o.left <= r.left && o.top <= r.top && o.right >= r.right && o.bottom >= r.bottom && win::visible(h) && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 == 0 && !unsafe { IsIconic(h) }.as_bool() && !cloaked(h) { return true; }
        at = h;
    }
    false
}
/// Milliseconds between samples
fn pace() -> u32 { cfg().tasks.pace.unwrap_or(1000) }
fn keep(f: impl FnOnce(&mut config::Tasks)) { config::change(|c| f(&mut c.tasks)); }
/// Version info is slow to read, so cached
fn about(path: &str, what: &'static str) -> String {
    thread_local!(static KNOWN: RefCell<HashMap<(String, &'static str), String>> = RefCell::default());
    KNOWN.with_borrow_mut(|k| k.entry((path.to_lowercase(), what)).or_insert_with(|| if what == "name" { data::title(path) } else { apps::told(path, what).unwrap_or_default() }).clone())
}
fn people() -> Vec<table::Person> {
    let mut l = vec![];
    let (mut p, mut n) = (std::ptr::null_mut(), 0);
    unsafe {
        if WTSEnumerateSessionsW(None, 0, 1, &mut p, &mut n).is_err() { return l; }
        for s in std::slice::from_raw_parts(p, n as usize) {
            let (mut b, mut bytes) = (windows::core::PWSTR::null(), 0);
            if WTSQuerySessionInformationW(None, s.SessionId, WTSUserName, &mut b, &mut bytes).is_err() { continue; }
            let name = b.to_string().unwrap_or_default();
            WTSFreeMemory(b.0 as _);
            if !name.is_empty() { l.push((s.SessionId, name, s.State == WTSActive)); }
        }
        WTSFreeMemory(p as _);
    }
    l
}

impl Tasks {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn go(&mut self, page: usize) {
        if page == self.page && page != 2 { return; }
        if page != self.page && win::visible(self.me) { self.side_of = if page > self.page { 1.0 } else { -1.0 }; self.come.jump(0.0); self.come.slide(1.0, 480.0); win::animate(self.me); }
        self.page = page.min(8);
        if let Some(s) = &self.sampler { s.want(self.want()); }
        (self.sel, self.hover) = (None, None);
        self.lines.clear();
        self.scroll.jump(0.0);
        self.find.clear();
        self.type_in(false);
        self.enter();
        keep(|t| t.page = page);
        self.arrange();
        self.paint();
    }
    fn enter(&mut self) {
        match self.page {
            2 => {
                // Ask the shell to write the history now
                if !crate::DRY { unsafe { SendMessageTimeoutW(win::hub(), shell::USED, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 400, None); } }
                self.used = history::sum(&history::read(), SPANS[self.span].1);
            }
            3 => self.startup = startup::list(),
            4 => { self.people = people(); if self.open.is_empty() { for p in &self.people { self.open.insert(format!("session {}", p.0)); } } }
            6 => { self.serve(); }
            7 => { let me = self.me.0 as isize; std::thread::spawn(move || win::post(HWND(me as _), DRIVES, Box::into_raw(Box::new(crate::files::list::drives())) as usize, 0)); self.judge(); }
            8 => { self.links = online::links(); if self.open.is_empty() { self.sort[8] = (1, true); } }
            _ => {}
        }
    }
    fn judge(&mut self) {
        let m = |k: &str| slow::mean(self.past.get(k).map_or(&[], |l| &l[..]), 8);
        let each = |id: u32, born: i64| self.each.get(&(id, born)).map_or(0.0, |l| slow::mean(&l.iter().map(|x| x.0).collect::<Vec<_>>(), 8));
        let base = sys::reg::dword(sys::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0) as f32;
        let l = slow::look(&self.snap, &slow::Past { cpu: m("cpu"), disk: m("disk"), gpu: m("gpu"), each: &each }, &self.drives, base);
        self.said = l;
    }
    /// `true`: a new list comes in a moment
    fn serve(&mut self) -> bool {
        if self.serving.is_some_and(|t| t.elapsed().as_millis() < 1800) { return false; }
        self.serving = Some(Instant::now());
        let (me, last) = (self.me.0 as isize, self.services.clone());
        std::thread::spawn(move || win::post(HWND(me as _), SERVED, Box::into_raw(Box::new(services::all(&last))) as usize, 0));
        true
    }
    /// What the sampler has to ask for
    fn want(&self) -> u32 { match self.page { 0 | 4 | 5 => data::PROCS | data::LOADS, 1 => data::DEVICES, 7 => data::PROCS | data::LOADS | data::DEVICES, 8 => data::PROCS, _ => 0 } }
    fn columns(&self) -> &'static [Column] { match self.page { 0 | 4 => &table::LOAD, 2 => &table::USED, 3 => &table::START, 5 => &table::DETAILS, 6 => &table::SERVICES, 8 => &online::ONLINE, _ => &[] } }
    /// The order stands still while the pointer is on its way to a row, or a menu is open for one
    fn holds(&self) -> bool { matches!(self.hover, Some(Hit::Row(_) | Hit::Fold(_))) && (self.moved.0.elapsed().as_millis() < 1500 || menu::is_open()) && matches!(self.page, 0 | 4 | 5 | 8) }
    fn arrange(&mut self) {
        let hold = self.holds();
        let old = std::mem::take(&mut self.lines);
        let w = Wish { find: self.find.trim(), by: self.sort[self.page].0, down: self.sort[self.page].1, open: &self.open, hold: hold.then_some(&old[..]) };
        let (l, total) = (&self.snap.procs, self.snap.pc.memory.total);
        self.lines = match self.page {
            0 => table::processes(l, total, &w), 5 => table::details(l, total, &w), 4 => table::users(l, &self.people, total, &w), 6 => table::services(&self.services, &w),
            8 => online::lines(&self.links, l, &w),
            2 => table::used(&self.used, &|p| about(p, "name"), &w), 3 => table::startup(&self.startup, &|c| about(&expand(&crate::settings::split(c).0), "CompanyName"), &w),
            _ => vec![],
        };
        let most = self.most();
        if self.scroll.to > most { self.scroll.jump(most); }
    }
    fn heard(&mut self, procs: Option<Vec<Proc>>, pc: Machine) {
        let mut push = |k: String, v: f32| { let l = self.past.entry(k).or_default(); l.push(v); if l.len() > PAST { l.remove(0); } };
        push("cpu".into(), pc.cpu);
        push("memory".into(), pc.memory.used as f32 / pc.memory.total.max(1) as f32);
        push("disk".into(), pc.disks.iter().fold(0.0, |a, d| a.max(d.busy)));
        push("net".into(), pc.nets.iter().map(|n| n.down + n.up).sum::<f64>() as f32);
        push("gpu".into(), pc.cards.iter().fold(0.0, |a, c| a.max(c.load)));
        for (n, c) in pc.cores.iter().enumerate() { push(format!("core {n}"), *c); }
        for d in &pc.disks { push(format!("disk {}", d.id), d.busy); push(format!("disk {} read", d.id), d.read as f32); push(format!("disk {} write", d.id), d.written as f32); }
        for n in &pc.nets { push(format!("net {}", n.id), n.down as f32); push(format!("net {} up", n.id), n.up as f32); }
        for (n, c) in pc.cards.iter().enumerate() { push(format!("card {n}"), c.load); push(format!("card {n} memory"), c.used as f32 / c.total.max(1) as f32); for e in &c.engines { push(format!("card {n} {}", e.0), e.1); } }
        self.snap.pc = pc;
        if let Some(l) = procs {
            self.snap.procs = l;
            let mut old = std::mem::take(&mut self.each);
            for p in &self.snap.procs { let k = (p.raw.id, p.raw.born); let mut l = old.remove(&k).unwrap_or_default(); l.push((p.cpu, p.raw.memory as f32)); if l.len() > PAST { l.remove(0); } self.each.insert(k, l); }
        }
        if let Some(s) = &self.sampler { s.want(self.want()); }
        self.ticks += 1;
        if self.page == 4 { self.people = people(); }
        if self.page == 7 && self.ticks.is_multiple_of(2) { self.judge(); }
        if self.page == 8 { self.links = online::links(); }
        if matches!(self.page, 0 | 4 | 5 | 8) { self.arrange(); }
        // The services come in a moment and are drawn then
        if self.page != 6 || !self.serve() { self.paint(); }
        // What the start has needed goes back
        if self.ticks == 10 { crate::give_back(); }
        let gone = !self.active && !cfg().tasks.top && hidden(self.me);
        if gone { win::timer(self.me, HIDDEN, 1000); }
        if let Some(s) = &self.sampler && !unsafe { IsIconic(self.me) }.as_bool() { s.pace(if gone { 0 } else { self.every() }); }
    }
    /// Every two seconds are enough in the background, and while nobody touches it, unless somebody has chosen how often
    fn every(&self) -> u32 { match pace() { 0 => 0, p => if self.active && (cfg().tasks.pace.is_some() || self.used_at.elapsed().as_secs() < 30) { p } else { p.max(2000) } } }
    fn touch(&mut self) { let slow = self.used_at.elapsed().as_secs() >= 30; self.used_at = Instant::now(); if slow && let Some(s) = &self.sampler { s.pace(self.every()); } }
    fn say(&mut self, s: impl Into<String>, fix: bool) { self.toast = Some((s.into(), fix)); win::timer(self.me, TOAST, if fix { 7000 } else { 2600 }); self.paint(); }
    fn told(&mut self, r: Result<(), No>, good: &str) {
        match r { Ok(()) => if !good.is_empty() { self.say(good, false) }, Err(No::Rights) if !self.admin => self.say("This needs administrator rights", true), Err(No::Rights) => self.say("Windows protects this process", false), Err(No::Gone) => self.say("It has ended already", false), Err(No::Other(e)) => self.say(e, false) }
    }
    fn type_in(&mut self, on: bool) { self.typing = on; Field::beat(self.me, on); }
    fn line(&mut self) -> &mut Field { if matches!(self.sheet, Some(Sheet::Run { .. })) { &mut self.order } else { &mut self.find } }
    fn edited(&mut self, d: Did) {
        if d == Did::Changed && self.sheet.is_none() { self.scroll.jump(0.0); self.arrange(); }
        if d != Did::No { self.paint(); }
    }

    fn who(&self, k: &Key) -> Vec<&Proc> {
        match k {
            Key::Proc(id, born) => self.snap.procs.iter().filter(|p| p.raw.id == *id && p.raw.born == *born).collect(),
            Key::Group(g) => table::groups(&self.snap.procs).into_iter().find(|x| x.key == *g).map(|x| x.members.iter().map(|n| &self.snap.procs[*n]).collect()).unwrap_or_default(),
            _ => vec![],
        }
    }
    fn chosen(&self) -> Vec<&Proc> { self.sel.as_ref().map(|k| self.who(k)).unwrap_or_default() }
    fn explorer(l: &[&Proc]) -> bool { l.first().is_some_and(|p| p.facts.path.to_lowercase() == format!("{}explorer.exe", data::windows_folder())) }
    fn ids(l: &[&Proc]) -> Vec<Who> { l.iter().map(|p| (p.raw.id, p.raw.born)).collect() }
    fn end(&mut self, tree: bool) {
        let l = self.chosen();
        let Some(first) = l.first() else { return };
        let (name, system, ids) = (first.facts.title.clone(), l.iter().all(|p| p.facts.system), Self::ids(&l));
        if Self::explorer(&l) {
            return self.ask("Restart Windows Explorer?".into(), "The desktop and open folders disappear for a moment and come back.".into(), "Restart", |v| { v.say("Restarting Windows Explorer", false); let me = v.me.0 as isize; if !crate::DRY { std::thread::spawn(move || { let ok = sys::explorer::restart(); win::post(HWND(me as _), SAID, Box::into_raw(Box::new(if ok { Ok("Windows Explorer is back".to_string()) } else { Err(No::Other("Windows Explorer did not come back. Run explorer.exe".into())) })) as usize, 0); }); } });
        }
        let ids = if tree { let all: Vec<Raw> = self.snap.procs.iter().map(|p| p.raw.clone()).collect(); ids.iter().flat_map(|w| act::tree(w.0, &all)).collect() } else { ids };
        let shell = sys::windows::process_of(win::hub());
        if shell != 0 && ids.iter().any(|w| w.0 == shell) {
            let ids: Vec<Who> = ids.into_iter().filter(|w| w.0 != std::process::id() && !self.snap.procs.iter().any(|p| p.raw.id == w.0 && p.facts.command.contains(" --guard "))).collect();
            let me = self.me.0 as isize;
            let quit = move |v: &mut Tasks| { v.say("Ending Hyper-Suite", false); if !crate::DRY { std::thread::spawn(move || win::post(HWND(me as _), SAID, Box::into_raw(Box::new(act::end_ours(&ids).map(|_| "Hyper-Suite has ended. The taskbar of Windows is back".to_string()))) as usize, 0)); } };
            return if tree { self.ask("End Hyper-Suite?".into(), "Programs you have opened with it end as well. Work that is not saved in them is lost.".into(), "End", quit) } else { quit(self) };
        }
        let l: Vec<&Proc> = self.snap.procs.iter().filter(|p| ids.contains(&(p.raw.id, p.raw.born))).collect();
        if Self::vital(&l) { return self.say(act::STAYS, false); }
        if l.iter().any(|p| p.raw.name.eq_ignore_ascii_case("dwm.exe") && p.facts.system) { return self.ask("Restart the window manager of Windows?".into(), "It draws every window. The screen is black for a moment. Games and films may end, other programs stay open.".into(), "Restart", move |v| { let r = act::end(&ids); v.told(r, "Windows starts it again") }); }
        // What does not answer cannot save anything any more
        let open = l.iter().any(|p| !p.windows.is_empty()) && !l.iter().any(|p| p.hung);
        if system || tree && ids.len() > 1 { return self.ask(format!("End {name}?"), if tree { format!("{} processes end at once. Work that is not saved in them is lost.", ids.len()) } else { "This belongs to Windows. Something may stop working until the next start.".into() }, "End", move |v| { let r = act::end(&ids); v.told(r, "Ended") }); }
        if open { return self.ask(format!("End {name}?"), "It ends at once and cannot ask whether to save. Work that is not saved in it is lost.".into(), "End", move |v| { let r = act::end(&ids); v.told(r, &format!("{name} ended")) }); }
        let r = act::end(&ids);
        self.told(r, &format!("{name} ended"));
        if let Some(s) = &self.sampler { s.pace(self.every()); }
    }
    fn ask(&mut self, title: String, text: String, yes: &'static str, what: impl FnOnce(&mut Tasks) + 'static) {
        if crate::DRY { if ask::sure(self.me, &title, &text, yes) { what(self); } return; }
        self.question = Some(Question { title, text, yes, what: Box::new(what) });
        win::post(self.me, ASKING, 0, 0);
    }
    /// Nothing is done to these
    fn vital(l: &[&Proc]) -> bool { l.iter().any(|p| p.facts.vital) }
    /// The screen or the keyboard stands still when these do, and then nobody can let them go on
    fn freezes(l: &[&Proc]) -> bool { let shell = sys::windows::process_of(win::hub()); Self::vital(l) || l.iter().any(|p| p.raw.id == shell && shell != 0 || p.raw.id == std::process::id() || ["dwm.exe", "explorer.exe", "ctfmon.exe", "logonui.exe", "sihost.exe"].iter().any(|n| p.raw.name.eq_ignore_ascii_case(n))) }
    fn rest(&mut self) {
        let l = self.chosen();
        let on = !l.iter().all(|p| p.raw.asleep);
        if on && Self::freezes(&l) { return self.say("The PC would stand still without this, so it cannot be suspended", false); }
        let (ids, system) = (Self::ids(&l), l.iter().any(|p| p.facts.system));
        let go = move |v: &mut Tasks| { let r = first(ids.iter().map(|w| act::rest(*w, on))); v.told(r, if on { "Suspended" } else { "Running again" }); };
        if on && system { self.ask("Suspend a part of Windows?".into(), "Programs that need it stand still as well, until you let it go on.".into(), "Suspend", go) } else { go(self) }
    }
    fn ease(&mut self) {
        let l = self.chosen();
        if Self::vital(&l) { return self.say("Windows needs this at full speed", false); }
        let on = !l.iter().all(|p| p.eased);
        let ids = Self::ids(&l);
        let r = first(ids.into_iter().map(|w| { if on && let Some(n) = act::level(w) { self.before.entry(w).or_insert(n); } act::ease(w, on, if on { NORMAL } else { self.before.remove(&w).unwrap_or(NORMAL) }) }));
        self.told(r, if on { "Efficiency mode on" } else { "Efficiency mode off" });
    }
    fn set_level(&mut self, who: Who, n: usize) {
        let set = move |v: &mut Tasks| { let r = act::set_level(who, n); let less = act::level(who).is_some_and(|now| now > n); v.told(r, if less { "Windows gave it less. Realtime needs administrator rights" } else { "Priority changed until it ends" }); };
        if act::LEVELS[n].0 == "Realtime" { self.ask("Before everything else?".into(), "At Realtime it comes before the mouse, the keyboard and sound. If it is busy, the PC may not answer any more.".into(), "Set Realtime", set) } else { set(self) }
    }
    fn file(&self) -> Option<String> {
        match self.sel.as_ref()? {
            Key::Used(p) => Some(p.clone()), Key::Start(n) => self.startup.get(*n).map(|p| if p.command.ends_with(".lnk") { p.command.clone() } else { expand(&crate::settings::split(&p.command).0) }),
            k => self.who(k).first().map(|p| p.facts.path.clone()),
        }.filter(|p| p.contains(":\\"))
    }
    fn serve_do(&mut self, what: Do) {
        let Some(Key::Service(name)) = self.sel.clone() else { return };
        let Some(s) = self.services.iter().find(|s| s.name == name) else { return };
        let (title, needing) = (s.title.clone(), services::needing(&self.services, &s.name));
        let (names, titles): (Vec<String>, Vec<String>) = needing.iter().map(|s| (s.name.clone(), s.title.clone())).unzip();
        let go = move |v: &mut Tasks| {
            v.say(match what { Do::Start => "Starting", Do::Stop => "Stopping", Do::Restart => "Restarting" }, false);
            let admin = v.admin;
            work(v.me, move || match services::act(&name, what, &names) { Err(No::Rights) if !admin => services::ask(&name, what, &names), Err(No::Rights) => Err(No::Other("Windows protects this service".into())), r => r }.map(|_| format!("{title} {}", if what == Do::Stop { "has stopped" } else { "runs" })));
        };
        if what == Do::Start { return go(self); }
        let (ask, text) = (format!("{} {}?", if what == Do::Stop { "Stop" } else { "Restart" }, s.title), services::warning(s, &titles));
        if what == Do::Restart && titles.is_empty() && !crate::debloat::never::service(&s.name) { return go(self); }
        self.ask(ask, if what == Do::Restart { "Programs that use it lose it for a moment. Those that need it are started again as well.".into() } else { text }, if what == Do::Stop { "Stop" } else { "Restart" }, go);
    }
    /// Below the chosen row, for a menu that was opened with the keys
    fn below(&self) -> POINT {
        let r = self.room();
        let y = self.place_of().map_or(r.y, |n| (r.y + (n + 1) as f32 * paint::ROW - self.scroll.now()).clamp(r.y, r.bottom()));
        let mut p = POINT { x: ((r.x + 40.0) * self.scale) as i32, y: (y * self.scale) as i32 };
        unsafe { let _ = ClientToScreen(self.me, &mut p); }
        p
    }
    fn menu(&mut self, at: POINT) {
        let me = self.me.0 as isize;
        let act = move |s: &'static str, t: &str, f: fn(&mut Tasks)| item(s, t, move || with(HWND(me as _), f));
        let path = self.file();
        let mut l = vec![];
        match self.sel.clone() {
            Some(k @ (Key::Group(_) | Key::Proc(..))) => {
                let p = self.who(&k);
                let Some(one) = p.first() else { return };
                let (asleep, eased, single, host) = (p.iter().all(|p| p.raw.asleep), p.iter().all(|p| p.eased), p.len() == 1, one.facts.services.first().cloned());
                let who = (one.raw.id, one.raw.born);
                let vital = Self::vital(&p);
                if vital { l.push(item(crate::ui::sign::SHIELD, "Windows cannot run without this", || {})); } else {
                l.push(act("\u{E711}", if Self::explorer(&p) { "Restart" } else { "End task" }, |v| v.end(false)));
                l.push(act("\u{E8BB}", "End with everything it started", |v| v.end(true)));
                l.push(line());
                l.push(act(if asleep { "\u{E768}" } else { "\u{E769}" }, if asleep { "Resume" } else { "Suspend" }, |v| v.rest()));
                l.push(act("\u{EC0A}", if eased { "Leave efficiency mode" } else { "Efficiency mode" }, |v| v.ease()));
                if single {
                    if let Some(n) = act::level(who) { l.push(item("\u{E9E9}", format!("Priority: {}", act::LEVELS[n].0), move || levels(me, who, n))); }
                    if let Some((mask, all)) = act::cores(who) { let name = one.facts.title.clone(); l.push(item("\u{E950}", format!("Cores: {}", if mask == all { "all".into() } else { format!("{} of {}", mask.count_ones(), all.count_ones()) }), move || with(HWND(me as _), |v| { v.sheet = Some(Sheet::Cores { who, name, mask, all }); v.paint(); }))); }
                }
                }
                l.push(line());
                if self.page != 5 { let w = who; l.push(item("\u{E8FD}", "Go to details", move || with(HWND(me as _), |v| v.find_in(5, Key::Proc(w.0, w.1))))); }
                if let Some(s) = host { l.push(item("\u{EA86}", "Go to service", move || with(HWND(me as _), |v| v.find_in(6, Key::Service(s.0))))); }
            }
            Some(Key::Service(n)) => {
                let Some(s) = self.services.iter().find(|s| s.name == n) else { return };
                if s.runs { l.extend([act("\u{E71A}", "Stop", |v| v.serve_do(Do::Stop)), act("\u{E72C}", "Restart", |v| v.serve_do(Do::Restart))]); } else if s.start != "Disabled" { l.push(act("\u{E768}", "Start", |v| v.serve_do(Do::Start))); }
                if let Some(p) = procs::Lister::default().read().iter().find(|p| p.id == s.id && s.id > 0) { let w = (p.id, p.born); l.push(item("\u{E8FD}", "Go to details", move || with(HWND(me as _), |v| v.find_in(5, Key::Proc(w.0, w.1))))); }
                l.push(item("\u{E8A7}", "Open Windows' list of services", || sys::start(&sys::system("services.msc").to_string_lossy(), "")));
                let t = format!("{} ({})", s.title, s.name);
                l.push(item("\u{E721}", "Search the web", move || search(&t)));
            }
            Some(Key::Start(n)) => { if let Some(p) = self.startup.get(n) { l.push(act("\u{E7E8}", if p.on { "Do not start with Windows" } else { "Start with Windows" }, |v| if let Some(Key::Start(n)) = v.sel.clone() { v.switch(n) })); } }
            Some(Key::Person(id)) => {
                l.push(item("\u{E72E}", "Disconnect", move || with(HWND(me as _), |v| v.ask("Disconnect this user?".into(), "Their programs keep running. They sign in again to come back.".into(), "Disconnect", move |v| if !crate::DRY && unsafe { WTSDisconnectSession(None, id, false) }.is_err() { v.told(Err(No::Rights), "") }))));
                l.push(item("\u{F3B1}", "Sign out", move || with(HWND(me as _), |v| v.ask("Sign this user out?".into(), "Their programs end. Work that is not saved is lost.".into(), "Sign out", move |v| if !crate::DRY && unsafe { WTSLogoffSession(None, id, false) }.is_err() { v.told(Err(No::Rights), "") }))));
            }
            Some(Key::Used(_)) => {}
            _ => return self.more(at),
        }
        if let Some(p) = path {
            let (a, b, name) = (p.clone(), p.clone(), p.rsplit('\\').next().unwrap_or("").to_string());
            if !l.is_empty() { l.push(line()); }
            l.push(item("\u{E8B7}", "Open file location", move || sys::ourselves(&format!("--files \"{a}\""))));
            l.push(item("\u{E721}", "Search the web", move || search(&name)));
            l.push(item("\u{E8C8}", "Copy path", move || with(HWND(me as _), |v| { crate::ui::field::copy(v.me, &b); v.say("Path copied", false); })));
            l.push(item("\u{E946}", "Properties", move || ops::properties(HWND(me as _), &[p.into()])));
        }
        menu::show(l, at, false);
    }
    fn more(&mut self, at: POINT) {
        let me = self.me.0 as isize;
        let act = |s: &'static str, t: &str, f: fn(&mut Tasks)| item(s, t, move || with(HWND(me as _), f));
        let (now, t) = (pace(), cfg().tasks.clone());
        let mut l = vec![act("\u{E710}", "Run new task", |v| v.act(Hit::New))];
        if !self.admin { l.push(act("\u{EA18}", "Restart as administrator", |v| v.act(Hit::Fix))); }
        l.push(line());
        for (name, ms) in [("Update twice a second", 500u32), ("Update every second", 1000), ("Update every 4 seconds", 4000), ("Pause", 0)] { l.push(item(if now == ms { "\u{E73E}" } else { "" }, name, move || with(HWND(me as _), |v| { keep(|t| t.pace = Some(ms)); if let Some(s) = &v.sampler { s.pace(ms); } }))); }
        l.push(line());
        l.push(act(if t.top { "\u{E73E}" } else { "" }, "Always on top", |v| { keep(|t| t.top ^= true); win::place(v.me, RECT::default(), if cfg().tasks.top { HWND_TOPMOST } else { HWND_NOTOPMOST }, SWP_NOMOVE | SWP_NOSIZE); }));
        l.push(act(if t.pane { "" } else { "\u{E73E}" }, "Details beside the table", |v| { keep(|t| t.pane ^= true); v.paint(); }));
        l.push(line());
        // The desktop of Hyper draws it
        if !win::hub().is_invalid() { l.push(act(if cfg().on("meter") { "\u{E73E}" } else { "" }, "Small meter that stays on top", |_| { let to = if cfg().on("meter") { "off" } else { "on" }; config::change(|c| c.set("meter", to)); win::post(win::hub(), shell::RELOAD, 0, 0); })); }
        l.push(item("\u{E9D9}", "Windows' own Task Manager", || sys::start(&sys::system("taskmgr.exe").to_string_lossy(), "")));
        menu::show(l, at, false);
    }
    fn find_in(&mut self, page: usize, k: Key) { self.go(page); self.sel = Some(k); self.arrange(); self.show_chosen(); self.paint(); }
    fn switch(&mut self, n: usize) {
        let Some(p) = self.startup.get(n) else { return };
        let c = startup::Change { name: p.name.clone(), place: p.place, on: !p.on };
        if crate::DRY { self.startup[n].on ^= true; }
        // Machine-wide autostart is changed in the settings, which can elevate and undo
        else if p.place.machine() { sys::ourselves("--settings startup"); return self.say("This one starts for all users. The settings can change it", false); }
        else if let Err(e) = startup::set(&c, &crate::debloat::steps::Whom(None)) { return self.say(e, false); }
        else { self.startup = startup::list(); }
        self.arrange();
        self.paint();
    }

    fn most(&self) -> f32 { (self.lines.len() as f32 * paint::ROW + 6.0 - self.room().h).max(0.0) }
    fn scroll_to(&mut self, y: f32, ms: f32) { self.scroll.go(y.clamp(0.0, self.most()), ms); win::animate(self.me); }
    fn place_of(&self) -> Option<usize> { self.sel.as_ref().and_then(|k| self.lines.iter().position(|l| l.key == *k)) }
    fn show_chosen(&mut self) { if let Some(n) = self.place_of() { let (y, r) = (n as f32 * paint::ROW, self.room().h); if y < self.scroll.to { self.scroll_to(y, 120.0); } else if y + paint::ROW > self.scroll.to + r { self.scroll_to(y + paint::ROW - r, 120.0); } } }
    fn step(&mut self, by: isize) {
        let n = self.lines.len() as isize;
        if n == 0 { return; }
        let mut at = self.place_of().map_or(if by > 0 { -1 } else { n }, |a| a as isize) + by;
        at = at.clamp(0, n - 1);
        while matches!(self.lines[at as usize].key, Key::Head(_)) { at += by.signum(); if !(0..n).contains(&at) { return; } }
        self.sel = Some(self.lines[at as usize].key.clone());
        self.show_chosen();
        self.paint();
    }
    fn fold(&mut self, n: usize) {
        let Some(l) = self.lines.get(n) else { return };
        let k = match &l.key { Key::Group(g) => g.clone(), Key::Person(p) => format!("session {p}"), _ => return };
        if !self.open.remove(&k) { self.open.insert(k); }
        self.arrange();
        self.paint();
    }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Page(n) => return self.go(n),
            Hit::Vital(n) => { let l = paint::kinds(&self.snap.pc); self.device = l.iter().position(|k| *k == n).unwrap_or(0); self.go(1); }
            Hit::Find => self.type_in(true), Hit::FindClear => { self.find.clear(); self.arrange(); }
            Hit::New => { self.order.clear(); self.sheet = Some(Sheet::Run { admin: self.admin }); self.type_in(true); }
            Hit::End => self.end(false), Hit::More => return self.more(win::pointer()),
            Hit::Row(n) => if let Some(l) = self.lines.get(n) && !matches!(l.key, Key::Head(_)) { self.sel = Some(l.key.clone()); self.type_in(false); },
            Hit::Fold(n) => return self.fold(n), Hit::Switch(n) => { if let Some(Key::Start(i)) = self.lines.get(n).map(|l| l.key.clone()) { self.switch(i); } }
            Hit::Sort(n) => { let (by, down) = self.sort[self.page]; self.sort[self.page] = if by == n { (n, !down) } else { (n, n != 0 && self.columns()[n - 1].right) }; self.hover = None; self.scroll.jump(0.0); self.arrange(); }
            Hit::Device(n) => self.device = n, Hit::Cores => keep(|t| t.cores ^= true),
            Hit::Span(n) => { self.span = n; self.enter(); self.arrange(); }
            Hit::Forget => return self.ask("Delete the history?".into(), "The times of all apps start again at zero.".into(), "Delete", |v| { win::post(win::hub(), shell::USED, 1, 0); history::forget(); v.used.clear(); v.arrange(); }),
            Hit::Rest => self.rest(), Hit::Ease => self.ease(), Hit::Menu => return self.menu(win::pointer()),
            Hit::Place => if let Some(p) = self.file() { sys::ourselves(&format!("--files \"{p}\"")); },
            Hit::Serve(n) => self.serve_do([Do::Start, Do::Stop, Do::Restart][n as usize]),
            Hit::Admin => if let Some(Sheet::Run { admin }) = &mut self.sheet { *admin ^= true; },
            Hit::Core(n) => if let Some(Sheet::Cores { mask, .. }) = &mut self.sheet && *mask != 1 << n { *mask ^= 1 << n; },
            Hit::AllCores => if let Some(Sheet::Cores { mask, all, .. }) = &mut self.sheet { *mask = *all; },
            Hit::Then(n) => if let Some(s) = self.said.get(n) { match s.then.clone() { slow::Then::Show(g) => return self.find_in(0, Key::Group(g)), slow::Then::Clean => sys::ourselves("--settings clean"), slow::Then::Place(p) => sys::ourselves(&format!("--files \"space:{p}\"")), slow::Then::None => {} } },
            Hit::No => { self.sheet = None; self.type_in(false); }
            Hit::Yes => match self.sheet.take() {
                Some(Sheet::Cores { who, mask, .. }) => { let r = act::set_cores(who, mask); self.told(r, "Changed until it ends"); }
                Some(Sheet::Run { admin }) => { self.type_in(false); let (what, args) = crate::settings::split(&expand(self.order.trim())); if !what.is_empty() { sys::start_as(&what, &args, None, admin); } }
                None => {}
            },
            Hit::Fix => { self.toast = None; if let Ok(me) = std::env::current_exe() { sys::start_as(&me.to_string_lossy(), &format!("--tasks {}", PAGES[self.page].0), None, true); } }
            Hit::Bar | Hit::Order | Hit::Sheet => {}
        }
        self.paint();
    }
    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if k == VK_TAB && !ctrl {
            // Of what lies on top. Rows have the arrows.
            let l: Vec<(Rect, Hit)> = self.hots.iter().rev().take_while(|h| h.1 != Hit::Sheet || self.sheet.is_none()).filter(|h| !matches!(h.1, Hit::Row(_) | Hit::Fold(_) | Hit::Switch(_) | Hit::Bar | Hit::Sheet)).copied().collect::<Vec<_>>().into_iter().rev().collect();
            self.focus = step(&l, self.focus, shift);
            self.type_in(self.focus == Some(Hit::Order));
            self.paint();
            return true;
        }
        if matches!(k, VK_RETURN | VK_SPACE) && !self.typing && let Some(h) = self.focus.filter(|f| self.hots.iter().any(|h| h.1 == *f)) { self.act(h); return true; }
        if !matches!(k, VK_SHIFT | VK_CONTROL | VK_MENU) && self.focus.take().is_some() { self.paint(); }
        if self.sheet.is_some() {
            match k { VK_ESCAPE => self.act(Hit::No), VK_RETURN => { if ctrl && shift && let Some(Sheet::Run { admin }) = &mut self.sheet { *admin = true; } self.act(Hit::Yes) } _ if matches!(self.sheet, Some(Sheet::Run { .. })) => { let me = self.me; let d = self.order.key(k, me); self.edited(d); return d != Did::No; } _ => return false }
            return true;
        }
        match k {
            VK_TAB if ctrl => self.go((self.page + if shift { 8 } else { 1 }) % 9),
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 | VK_8 | VK_9 if ctrl => self.go((k.0 - VK_1.0) as usize),
            VK_F if ctrl => { self.type_in(true); self.find.all(); self.paint(); } VK_N if ctrl => self.act(Hit::New), VK_W if ctrl => self.act(Hit::Close),
            VK_DOWN => self.step(1), VK_UP => self.step(-1), VK_NEXT => self.step(12), VK_PRIOR => self.step(-12),
            VK_ESCAPE if self.typing || !self.find.is_empty() => { self.find.clear(); self.type_in(false); self.arrange(); self.paint(); }
            _ if self.typing && k != VK_RETURN => { let me = self.me; let d = self.find.key(k, me); self.edited(d); return d != Did::No; }
            VK_RETURN if self.typing => { self.type_in(false); if self.sel.is_none() { self.step(1); } self.paint(); }
            VK_HOME => { self.sel = None; self.step(1); } VK_END => { self.sel = None; self.step(-1); }
            VK_LEFT | VK_RIGHT => if let Some(n) = self.place_of() && self.lines[n].fold == Some(k == VK_LEFT) { self.fold(n); },
            VK_RETURN | VK_SPACE => match self.place_of() { Some(n) if self.lines[n].on.is_some() => self.act(Hit::Switch(n)), Some(n) => self.fold(n), None => {} },
            VK_DELETE => self.end(shift), VK_APPS => self.menu(self.below()), VK_F5 => if let Some(s) = &self.sampler { s.pace(1); s.pace(self.every()); },
            _ => return false,
        }
        true
    }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
}

/// Place of "Normal" in `act::LEVELS`
const NORMAL: usize = 3;
/// Runs all and returns the first error
fn first(l: impl Iterator<Item = Result<(), No>>) -> Result<(), No> { l.collect::<Vec<_>>().into_iter().collect() }
fn levels(me: isize, who: Who, now: usize) {
    let l = act::LEVELS.iter().enumerate().map(|(n, l)| item(if n == now { "\u{E73E}" } else { "" }, l.0, move || with(HWND(me as _), |v| v.set_level(who, n)))).collect();
    menu::show(l, win::pointer(), false);
}
fn search(what: &str) { let at = match cfg().get("web_search") { "ddg" => "https://duckduckgo.com/?q=", "bing" => "https://www.bing.com/search?q=", "brave" => "https://search.brave.com/search?q=", _ => "https://www.google.com/search?q=" }; let q: String = what.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); sys::start(&format!("{at}{q}"), ""); }
pub fn expand(s: &str) -> String { let mut b = [0u16; 2048]; let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) }; if n == 0 || n > 2048 { s.into() } else { String::from_utf16_lossy(&b[..n as usize - 1]) } }
fn with(h: HWND, f: impl FnOnce(&mut Tasks)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Tasks) }) } }

impl View for Tasks {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        if matches!(m, WM_KEYDOWN | WM_MOUSEWHEEL | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_ACTIVATE) || m == WM_MOUSEMOVE && l != self.moved.1 { self.touch(); }
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => unsafe {
                let r = DefWindowProcW(self.me, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                let _ = ScreenToClient(self.me, &mut p);
                let at = (p.x as f32 / self.scale, p.y as f32 / self.scale);
                if at.1 < 5.0 && !IsZoomed(self.me).as_bool() { return Some(LRESULT(HTTOP as isize)); }
                let h = self.hit(at);
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < paint::TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { let small = w.0 as u32 == SIZE_MINIMIZED; if let Some(s) = &self.sampler { s.pace(if small { 0 } else { self.every() }); }
                if small { crate::trim(); } else { self.resize(); self.arrange(); self.paint(); } }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (560.0 * self.scale) as i32, y: (400.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if !unsafe { IsIconic(self.me) }.as_bool() && let Some(s) = &self.sampler { s.pace(self.every()); } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(crate::ui::theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            SNAP => { let (l, pc) = *unsafe { Box::from_raw(w.0 as *mut (Option<Vec<Proc>>, Machine)) }; self.heard(l, pc); }
            DRIVES => { self.drives = *unsafe { Box::from_raw(w.0 as *mut Vec<crate::files::list::Drive>) }; if self.page == 7 { self.judge(); self.paint(); } }
            SERVED => { self.services = *unsafe { Box::from_raw(w.0 as *mut Vec<Service>) }; if self.page == 6 { self.arrange(); self.paint(); } }
            SAID => match *unsafe { Box::from_raw(w.0 as *mut Result<String, No>) } { Ok(s) => { self.serving = None; self.say(s, false) } Err(e) => self.told(Err(e), "") },
            m if m == GOTO => self.go(w.0.min(8)),
            WM_TIMER => match w.0 { HIDDEN => if self.active || !hidden(self.me) { win::stop(self.me, HIDDEN); if !unsafe { IsIconic(self.me) }.as_bool() && let Some(s) = &self.sampler { s.pace(self.every()); } }, BLINK => if self.typing { self.paint() } else { Field::beat(self.me, false) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } _ => return None },
            WM_MOUSEMOVE => {
                // Windows also sends this without a movement
                if l != self.moved.1 { self.moved = (Instant::now(), l); }
                if let Some(off) = self.drag { let r = self.room(); let all = self.lines.len() as f32 * paint::ROW + 6.0; self.scroll.jump(((at.1 - off - r.y) / r.h * all).clamp(0.0, self.most())); self.paint(); return DONE; }
                if self.typing && self.line().dragging() { self.line().drag(at.0); self.paint(); return DONE; }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.is_some() { self.hover = None; self.arrange(); self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let h = self.hit(at);
                self.focus = None;
                match h {
                    Some(Hit::Bar) => { let r = self.room(); let all = self.lines.len() as f32 * paint::ROW + 6.0; self.drag = Some(at.1 - r.y - self.scroll.now() / all * r.h); unsafe { SetCapture(self.me); } }
                    Some(Hit::Find | Hit::Order) => { self.type_in(true); self.line().down(at.0, m == WM_LBUTTONDBLCLK); unsafe { SetCapture(self.me); } }
                    Some(Hit::Row(n)) if m == WM_LBUTTONDBLCLK => { self.act(Hit::Row(n)); if self.lines.get(n).is_some_and(|l| l.fold.is_some()) { self.fold(n); } }
                    Some(h @ Hit::Row(_)) => self.act(h),
                    None if self.sheet.is_none() => { self.sel = None; self.type_in(false); }
                    _ => {}
                }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if self.drag.take().is_some() { return DONE; }
                if self.typing && self.line().dragging() { self.line().up(); self.paint(); return DONE; }
                if let Some(h) = self.hit(at).filter(|h| !matches!(h, Hit::Row(_) | Hit::Find | Hit::Order)) { self.act(h); }
            }
            WM_RBUTTONUP => {
                if self.sheet.is_some() { return DONE; }
                if let Some(h @ Hit::Row(_)) = self.hit(at) { self.act(h); self.menu(win::pointer()); } else { self.more(win::pointer()); } }
            WM_MOUSEWHEEL => if self.sheet.is_none() { let y = self.scroll.to - win::wheel(w) * paint::ROW * 3.0; self.scroll_to(y, 140.0); },
            WM_KEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            // Many keyboards have no key for the menu
            WM_SYSKEYDOWN if w.0 == VK_F10.0 as usize && win::held(VK_SHIFT) && self.sheet.is_none() => self.menu(self.below()),
            WM_SYSKEYUP if w.0 == VK_F10.0 as usize => {}
            WM_CHAR => { let c = w.0 as u32; if self.typing { let d = self.line().char(c); self.edited(d); } else if c > 32 && c != 127 && !win::held(VK_CONTROL) && self.sheet.is_none() && self.page != 1 { self.type_in(true); self.find.clear(); let d = self.find.char(c); self.edited(d); } }
            EDIT => { let me = self.me; let d = self.line().command(w.0, me); self.edited(d); }
            WM_IME_STARTCOMPOSITION => { let (me, k) = (self.me, self.scale); if self.typing { self.line().compose(me, k, 0.0); } return None; }
            WM_CLOSE => { if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|t| t.size = Some(s)); } self.sampler = None; return None; }
            WM_DESTROY => unsafe { PostQuitMessage(0); },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Find | Hit::Order) => IDC_IBEAM, Some(Hit::Row(_) | Hit::Bar | Hit::Sheet) | None => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() || self.come.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    /// Only as a child process of the next test: all cores busy for eight seconds
    #[test]
    #[ignore = "burns the processor"]
    fn burn() { if std::env::var_os("HYPER_BURN").is_none() { return; } let t = Instant::now(); std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(8, |n| n.get()) * 3 { s.spawn(|| { let mut n = 1u64; while t.elapsed().as_secs() < 8 { for _ in 0..100_000 { n = std::hint::black_box(n.wrapping_mul(31) + 7); } } }); }); }
    /// One sample may not wait for anything, however busy the PC is
    #[test]
    #[ignore = "burns the processor"]
    fn samples_come_under_load() {
        first_in_line();
        let mut c = data::Collector::default(); c.look(3);
        let mut b = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "tasks::tests::burn", "--ignored"]).env("HYPER_BURN", "1").stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        let l: Vec<f32> = (0..24).map(|_| { std::thread::sleep(std::time::Duration::from_millis(200)); let t = Instant::now(); c.look(3); t.elapsed().as_secs_f32() * 1000.0 }).collect();
        b.wait().unwrap();
        println!("{l:.0?}");
        assert!(l.iter().all(|t| *t < 400.0));
    }
    /// How late the window answers while other programs use every core
    #[test]
    #[ignore = "burns the processor"]
    fn stays_awake_under_load() {
        monkey::apart("tasksload");
        monkey::furnish(true, "dark");
        let mut late = vec![];
        for high in [false, true] {
            if high { first_in_line(); }
            let (h, v) = window(1.0, Some(0)).unwrap();
            ready(&v);
            let mut c = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "tasks::tests::burn", "--ignored"]).env("HYPER_BURN", "1").stdout(std::process::Stdio::null()).spawn().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(700));
            let (t, mut gaps, mut last, ticks) = (Instant::now(), vec![], Instant::now(), v.borrow().ticks);
            while t.elapsed().as_secs_f32() < 5.0 { monkey::pump(5); v.borrow_mut().paint(); gaps.push(last.elapsed().as_secs_f32() * 1000.0); last = Instant::now(); }
            gaps.sort_by(f32::total_cmp);
            println!("{}: {} pictures in 5 s, middle {:.0} ms, slowest {:.0} ms, {} samples", if high { "high priority" } else { "normal priority" }, gaps.len(), gaps[gaps.len() / 2], gaps[gaps.len() - 1], v.borrow().ticks - ticks);
            late.push(gaps[gaps.len() - 1]);
            c.wait().unwrap();
            win::close(h);
        }
        assert!(late[1] < 150.0, "{late:?}");
    }
    /// Times everything the window's thread does, with the real processes of this PC
    #[test]
    #[ignore = "measures"]
    fn what_blocks_the_window() {
        monkey::apart("tasksblock");
        monkey::furnish(true, "dark");
        let t = Instant::now();
        let (h, v) = window(1.0, Some(0)).unwrap();
        println!("{:7.1} ms  opening the window", t.elapsed().as_secs_f32() * 1000.0);
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 1920, 1040, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); let _ = ShowWindow(h, SW_SHOWNA); }
        let began = Instant::now();
        let mut worst: std::collections::BTreeMap<String, (f32, f32, u32)> = Default::default();
        let mut note = |what: String, t: Instant| { let ms = t.elapsed().as_secs_f32() * 1000.0; let w = worst.entry(what).or_default(); w.0 = w.0.max(ms); w.1 += ms; w.2 += 1; if ms > 60.0 { println!("{ms:7.1} ms  at {:.1} s", began.elapsed().as_secs_f32()); } };
        let run = |secs: f32, page: &str, note: &mut dyn FnMut(String, Instant)| {
            let t = Instant::now();
            while t.elapsed().as_secs_f32() < secs {
                let mut m = MSG::default();
                while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() { let t = Instant::now(); unsafe { DispatchMessageW(&m); } note(format!("{page}: message {}", match m.message { SNAP => "SNAP".into(), SERVED => "SERVED".into(), shell::ICON => "ICON".into(), WM_TIMER => "TIMER".into(), n => format!("{n:#x}") }), t); }
                if v.borrow().come.moving() || v.borrow().scroll.moving() { let t = Instant::now(); v.borrow_mut().frame(); note(format!("{page}: frame"), t); }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        let t = Instant::now();
        while v.borrow().ticks < 1 { run(0.01, "start", &mut note); }
        println!("{:7.1} ms  until the first numbers", t.elapsed().as_secs_f32() * 1000.0);
        run(3.0, "Processes", &mut note);
        for p in [1usize, 2, 3, 4, 5, 6, 7, 8, 0] {
            let name = PAGES[p].1;
            let t = Instant::now(); v.borrow_mut().go(p); note(format!("{name}: OPENING"), t);
            run(2.3, name, &mut note);
            let t = Instant::now(); v.borrow_mut().message(WM_MOUSEWHEEL, WPARAM((-120i32 as usize) << 16), LPARAM(0)); note(format!("{name}: wheel"), t);
            run(0.4, name, &mut note);
        }
        let mut l: Vec<_> = worst.into_iter().collect();
        l.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        for (n, w) in l.iter().take(34) { println!("{:7.1} ms worst, {:7.1} on average, {:4} times  {n}", w.0, w.1 / w.2 as f32, w.2); }
        let mut c = data::Collector::default();
        for n in 0..5 { let t = Instant::now(); let s = c.look(3); println!("{:7.1} ms  sample {n}, {} processes", t.elapsed().as_secs_f32() * 1000.0, s.0.map_or(0, |l| l.len())); std::thread::sleep(std::time::Duration::from_millis(300)); }
        win::close(h);
    }
    /// What one picture costs the window at its usual size, in between two samples
    #[test]
    #[ignore = "measures"]
    fn what_a_picture_costs() {
        monkey::apart("taskspicture");
        monkey::furnish(true, "dark");
        let (h, v) = window(1.0, Some(0)).unwrap();
        ready(&v);
        monkey::pump(2500);
        v.borrow_mut().sampler = None;
        for page in [0, 1, 5, 6, 8] {
            v.borrow_mut().go(page);
            monkey::pump(1500);
            let mut v = v.borrow_mut();
            let mut time = |what: &str, f: &mut dyn FnMut(&mut Tasks)| { let mut all = 0.0; for _ in 0..6 { std::thread::sleep(std::time::Duration::from_millis(300)); let t = Instant::now(); f(&mut v); all += t.elapsed().as_secs_f64(); } println!("{:8.3} ms  {}: {what}", all * 1000.0 / 6.0, PAGES[page].1); };
            time("arrange", &mut |v| v.arrange());
            time("the same picture", &mut |v| v.paint());
            let mut n = 0u64;
            time("other numbers in half of the rows", &mut |v| { n += 1; for (i, l) in v.lines.iter_mut().enumerate().filter(|l| l.0 % 2 == 0) { for (k, c) in l.cells.iter_mut().enumerate() { c.text = format!("{}.{} %", (i as u64 * 7 + n * 13) % 90, k); } } v.paint(); });
        }
        win::close(h);
    }
    fn ready(v: &Rc<RefCell<Tasks>>) { let t = Instant::now(); while v.borrow().ticks < 2 { assert!(t.elapsed().as_secs() < 10, "no numbers"); monkey::pump(20); } }
    #[test]
    fn every_page_works() {
        monkey::apart("tasks");
        monkey::furnish(true, "dark");
        let (h, v) = window(1.0, Some(0)).unwrap();
        ready(&v);
        let key = |k: VIRTUAL_KEY| unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); };
        let me = std::process::id();
        assert!(v.borrow().lines.len() > 10 && v.borrow().lines.iter().any(|l| l.key == Key::Head("Windows")));
        for c in me.to_string().chars() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
        let own = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        let found = v.borrow().lines.iter().filter(|l| matches!(l.key, Key::Group(_))).count();
        assert!((1..6).contains(&found) && v.borrow().lines.iter().any(|l| l.key == Key::Group(own.clone())), "{:?}", v.borrow().lines);
        key(VK_RETURN);
        v.borrow_mut().sel = Some(Key::Group(own));
        assert!(v.borrow().chosen().iter().any(|p| p.raw.id == me));
        assert!(v.borrow().hots.iter().any(|x| x.1 == Hit::End), "it can be ended");
        key(VK_DELETE);
        assert!(v.borrow().toast.is_some() || !ask::asked().is_empty());
        key(VK_ESCAPE);
        {
            let mut v = v.borrow_mut();
            (v.hover, v.moved.0) = (Some(Hit::Row(1)), Instant::now());
            assert!(v.holds(), "somebody aims at a row");
            v.moved.0 = Instant::now().checked_sub(std::time::Duration::from_secs(2)).unwrap();
            assert!(!v.holds(), "a pointer that only lies there doesn't freeze the list");
            v.hover = None;
        }
        for size in [(1500, 900), (560, 400), (1040, 660)] {
            unsafe { let _ = SetWindowPos(h, None, 0, 0, size.0, size.1, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            for p in 0..7 {
                v.borrow_mut().go(p);
                monkey::pump(40);
                if p == 6 { let t = Instant::now(); while v.borrow().services.is_empty() { assert!(t.elapsed().as_secs() < 8, "no services"); monkey::pump(20); } }
                let l = v.borrow();
                assert!(matches!(p, 1..=3) || !l.lines.is_empty(), "page {p} is empty");
                assert!(l.hots.iter().all(|x| x.0.x >= -0.1 && x.0.right() <= l.w + 0.1), "page {p} at {size:?}: {:?}", l.hots.iter().find(|x| x.0.x < -0.1 || x.0.right() > l.w + 0.1));
            }
        }
        let all = v.borrow().devices().len();
        for n in 0..all { v.borrow_mut().go(1); v.borrow_mut().act(Hit::Device(n)); assert!(v.borrow().hots.iter().any(|x| x.1 == Hit::Device(n))); }
        // Slower while nobody touches it, and at once as usual when somebody does. A chosen pace stays.
        { let mut v = v.borrow_mut(); v.active = true; v.used_at = Instant::now().checked_sub(std::time::Duration::from_secs(31)).unwrap(); assert_eq!(v.every(), 2000); v.touch(); assert_eq!(v.every(), 1000); v.used_at = Instant::now().checked_sub(std::time::Duration::from_secs(31)).unwrap(); keep(|t| t.pace = Some(500)); assert_eq!(v.every(), 500); v.active = false; assert_eq!(v.every(), 2000); keep(|t| t.pace = None); v.touch(); }
        unsafe { let _ = ShowWindow(h, SW_SHOWNA); let _ = ShowWindow(h, SW_SHOWMINNOACTIVE); }
        monkey::pump(1300);
        let n = v.borrow().ticks;
        monkey::pump(2300);
        assert_eq!(v.borrow().ticks, n, "it works while nobody looks");
        win::close(h);
    }
    #[test]
    fn what_is_slow_and_who_is_online() {
        use machine::*;
        monkey::apart("tasksaid");
        monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        let (h, v) = window(1.0, Some(7)).unwrap();
        v.borrow_mut().sampler = None;
        monkey::pump(600);
        let mut v = v.borrow_mut();
        (v.past, v.each) = Default::default();
        let gb = |n: f64| (n * 1073741824.0) as u64;
        let p = |id: u32, n: &str, title: &str, cpu: f32, memory: f64, hung: bool| Proc { raw: Raw { id, name: n.into(), memory: gb(memory), ..Default::default() }, facts: std::sync::Arc::new(data::Facts { title: title.into(), path: format!(r"C:\Apps\{n}"), ..Default::default() }), cpu, hung, windows: vec![(1, title.into())], ..Default::default() };
        for _ in 0..12 {
            let pc = Machine { cpu: 0.93, mhz: 4200.0, processes: 120, memory: Memory { total: gb(16.0), used: gb(15.0), ..Default::default() }, cards: vec![Card { heat: 60, ..Default::default() }], ..Default::default() };
            v.heard(Some(vec![p(5, "browser.exe", "Example Browser", 0.12, 4.1, false), p(6, "render.exe", "Example Renderer", 0.71, 6.2, false), p(7, "old.exe", "Old Editor", 0.0, 0.3, true)]), pc);
        }
        v.drives = vec![crate::files::list::Drive { path: "C:\\".into(), name: "Windows (C:)".into(), free: 1_500_000_000, all: 500_000_000_000, stick: false }];
        v.judge();
        v.hover = None;
        v.paint();
        v.surface.save("tasks-slow.bmp");
        assert_eq!(v.said.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Old Editor does not answer", "The processor is at its limit", "Windows (C:) is nearly full", "The memory is nearly full"]);
        v.act(Hit::Then(1));
        assert!(v.page == 0 && matches!(&v.sel, Some(Key::Group(g)) if g.contains("render")));
        v.go(8);
        let l = |id: u32, a: &str, port: u16| online::Link { id, to: Some((a.parse().unwrap(), port)), own: 50_000, state: 5 };
        v.links = vec![l(5, "203.0.113.7", 443), l(5, "203.0.113.7", 443), l(5, "198.51.100.20", 443), l(5, "192.168.0.2", 445), l(6, "203.0.113.99", 8883), online::Link { id: 7, to: None, own: 8080, state: 2 }];
        v.open.insert(r"c:\apps\browser.exe".into());
        v.arrange();
        assert_eq!(v.lines.len(), 6);
        v.paint();
        v.surface.save("tasks-online.bmp");
        drop(v);
        win::close(h);
    }
    /// Its windows share one group with this one, which must not end first
    #[test]
    fn ends_hyper_as_a_whole() {
        struct Shell;
        impl View for Shell { fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None } }
        monkey::apart("tasksours");
        monkey::furnish(true, "dark");
        let (hub, _shell) = win::open(Shell, win::floating("Hyper.Hub")).unwrap();
        let (h, v) = window(1.0, Some(0)).unwrap();
        let mut v = v.borrow_mut();
        v.sampler = None;
        let p = |id: u32, exe: &str| Proc { raw: Raw { id, name: exe.into(), ..Default::default() }, facts: std::sync::Arc::new(data::Facts { title: exe.into(), path: format!(r"C:\Apps\{exe}"), ..Default::default() }), ..Default::default() };
        // The process of the made-up shell is this one
        v.heard(Some(vec![p(std::process::id(), "HyperDesktop.exe"), p(4_000_001, "HyperDesktop.exe"), p(4_000_002, "Other.exe")]), Default::default());
        let said = |v: &Tasks| v.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
        v.sel = Some(Key::Group(r"c:\apps\other.exe".into()));
        v.end(false);
        assert_eq!(said(&v), "Other.exe ended");
        v.sel = Some(Key::Group(r"c:\apps\hyperdesktop.exe".into()));
        v.end(false);
        assert_eq!(said(&v), "Ending Hyper-Suite");
        v.end(true);
        assert_eq!(ask::asked(), ["End Hyper-Suite?"]);
        drop(v);
        win::close(h);
        win::close(hub);
    }
    #[test]
    fn keys_reach_everything() {
        monkey::apart("taskskeys");
        monkey::furnish(true, "dark");
        let (h, v) = window(1.0, Some(5)).unwrap();
        ready(&v);
        let key = |m: u32, k: VIRTUAL_KEY| unsafe { SendMessageW(h, m, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); };
        let mut met = vec![];
        for _ in 0..40 { key(WM_KEYDOWN, VK_TAB); met.push(v.borrow().focus.unwrap()); if met.len() > 1 && met.last() == met.first() { break; } }
        for x in (0..9).map(Hit::Page).chain([Hit::Find, Hit::More, Hit::Sort(1), Hit::Vital(0), Hit::Close]) { assert!(met.contains(&x), "{x:?}: {met:?}"); }
        while v.borrow().focus != Some(Hit::Page(3)) { key(WM_KEYDOWN, VK_TAB); }
        key(WM_KEYDOWN, VK_RETURN);
        assert_eq!(v.borrow().page, 3);
        // An arrow goes back to the rows
        v.borrow_mut().go(5);
        key(WM_KEYDOWN, VK_DOWN);
        assert!(v.borrow().focus.is_none() && v.borrow().sel.is_some());
        let mut held = [0u8; 256];
        held[VK_SHIFT.0 as usize] = 0x80;
        unsafe { let _ = SetKeyboardState(&held); }
        key(WM_SYSKEYDOWN, VK_F10);
        monkey::no_keys();
        assert!(menu::lines().contains(&"Copy path".to_string()) || menu::lines().contains(&"Go to details".to_string()) || menu::lines().len() > 1, "{:?}", menu::lines());
        win::close(unsafe { FindWindowW(w!("Hyper.Menu"), None) }.unwrap());
        // In a sheet it stays in the sheet
        v.borrow_mut().act(Hit::New);
        let mut met = vec![];
        for _ in 0..8 { key(WM_KEYDOWN, VK_TAB); met.push(v.borrow().focus.unwrap()); }
        assert!(met.iter().all(|h| matches!(h, Hit::Order | Hit::Admin | Hit::No | Hit::Yes)) && met.contains(&Hit::Admin) && met.contains(&Hit::No), "{met:?}");
        win::close(h);
    }
    /// What cannot be undone is asked first, and what stops the PC is not offered at all
    #[test]
    fn asks_before_it_harms() {
        monkey::apart("tasksharm");
        monkey::furnish(true, "dark");
        let (h, v) = window(1.0, Some(0)).unwrap();
        let mut v = v.borrow_mut();
        v.sampler = None;
        let p = |id: u32, exe: &str, open: bool, hung: bool, system: bool, vital: bool| Proc { raw: Raw { id, born: 1, name: exe.into(), ..Default::default() }, facts: std::sync::Arc::new(data::Facts { title: exe.into(), path: format!(r"C:\Apps\{exe}"), system, vital, ..Default::default() }), hung, windows: if open { vec![(1, exe.into())] } else { vec![] }, ..Default::default() };
        v.heard(Some(vec![p(11, "editor.exe", true, false, false, false), p(12, "stuck.exe", true, true, false, false), p(13, "quiet.exe", false, false, false, false), p(14, "csrss.exe", false, false, true, true), p(15, "dwm.exe", false, false, true, false), p(16, "host.exe", false, false, true, false)]), Default::default());
        let mut what = |name: &str, f: &dyn Fn(&mut Tasks)| { v.sel = Some(Key::Group(format!(r"c:\apps\{name}"))); v.toast = None; f(&mut v); match (ask::asked().pop(), &v.toast) { (Some(t), _) => format!("asks: {t}"), (_, Some(t)) => t.0.clone(), _ => String::new() } };
        let end = |v: &mut Tasks| v.end(false);
        assert_eq!([what("editor.exe", &end), what("stuck.exe", &end), what("quiet.exe", &end)], ["asks: End editor.exe?", "stuck.exe ended", "quiet.exe ended"]);
        assert_eq!([what("csrss.exe", &end), what("dwm.exe", &end), what("host.exe", &end)], [act::STAYS, "asks: Restart the window manager of Windows?", "asks: End host.exe?"]);
        assert_eq!([what("editor.exe", &Tasks::rest), what("host.exe", &Tasks::rest)], ["Suspended", "asks: Suspend a part of Windows?"]);
        for n in ["csrss.exe", "dwm.exe"] { assert!(what(n, &Tasks::rest).starts_with("The PC would stand still"), "{n}"); }
        assert_eq!((what("csrss.exe", &Tasks::ease), what("editor.exe", &Tasks::ease)), ("Windows needs this at full speed".into(), "Efficiency mode on".into()));
        assert_eq!(what("editor.exe", &|v| v.set_level((11, 1), 0)), "asks: Before everything else?");
        // The button is not there, and neither is anything in the menu
        for (n, there) in [("editor.exe", true), ("csrss.exe", false)] {
            v.sel = Some(Key::Group(format!(r"c:\apps\{n}")));
            v.toast = None;
            v.paint();
            assert_eq!(v.hots.iter().any(|x| matches!(x.1, Hit::End | Hit::Rest | Hit::Ease)), there, "{n}");
            v.menu(win::pointer());
            let l = menu::lines();
            assert_eq!((l.contains(&"End task".to_string()), l.contains(&"Suspend".to_string()), l.contains(&"Windows cannot run without this".to_string())), (there, there, !there), "{n}: {l:?}");
            win::close(unsafe { FindWindowW(w!("Hyper.Menu"), None) }.unwrap());
        }
        // A service says what it takes along, and how it comes back
        v.services = services::all(&[]);
        v.sel = Some(Key::Service(v.services.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).unwrap().name.clone()));
        v.serve_do(Do::Stop);
        assert_eq!(ask::asked().len(), 1);
        // Yes does it, and only then
        ask::answer(Some(0));
        v.serve_do(Do::Stop);
        assert_eq!(v.toast.as_ref().map(|t| t.0.as_str()), Some("Stopping"));
        drop(v);
        win::close(h);
    }
    #[test]
    fn nothing_overlaps() {
        monkey::apart("tasksfull");
        let mut wrong = vec![];
        for (linux, theme, w, h) in [(true, "dark", 560, 400), (false, "light", 760, 500), (true, "dark", 1880, 1000)] {
            monkey::furnish(linux, theme);
            for (page, name) in PAGES.iter().enumerate() {
                let (me, v) = window(1.0, Some(page)).unwrap();
                unsafe { let _ = SetWindowPos(me, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
                ready(&v);
                let mut v = v.borrow_mut();
                for c in monkey::smudges(|| v.paint()) { wrong.push(format!("{} {w}: {c}", name.0)); }
                for (r, x) in v.hots.iter().filter(|h| !matches!(h.1, Hit::Row(_) | Hit::Fold(_) | Hit::Switch(_) | Hit::Then(_))) { if r.x < -0.6 || r.right() > v.w + 0.6 || r.bottom() > v.h + 0.6 { wrong.push(format!("{} {w}: {x:?} is outside, {r:?}", name.0)); } }
                for c in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Row(_), Hit::Fold(_) | Hit::Switch(_) | Hit::Then(_)) | (Hit::Find, Hit::FindClear))) { wrong.push(format!("{} {w}: {c}", name.0)); }
                v.surface.save(&format!("tasksfull-{}-{w}.bmp", name.0));
                win::close(me);
            }
        }
        assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(50).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn tasks_hold() {
        monkey::apart("taskshold");
        for (seed, (linux, theme, w, h)) in [(true, "dark", 1040, 660), (false, "light", 560, 400), (true, "light", 1880, 1000), (false, "dark", 900, 500)].into_iter().enumerate() {
            monkey::furnish(linux, theme);
            for page in 0..7 {
                let (me, v) = window(1.0, Some(page)).unwrap();
                unsafe { let _ = SetWindowPos(me, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
                ready(&v);
                drop(v);
                monkey::play(me, (w, h), (seed * 7 + page) as u64 + 301, 160);
                win::close(me);
            }
        }
    }
    /// Readme picture with made-up hardware
    #[test]
    #[ignore = "only draws, for the readme"]
    fn for_the_readme() {
        use machine::*;
        monkey::apart("tasksreadme");
        monkey::furnish(true, "dark");
        let (h, v) = window(1.0, Some(1)).unwrap();
        v.borrow_mut().sampler = None;
        monkey::pump(800);
        let mut v = v.borrow_mut();
        (v.past, v.each) = Default::default();
        v.name = "Example CPU, 8 cores".into();
        v.chip = [("Base speed", "3.60 GHz"), ("Cores", "8"), ("Threads", "16"), ("L1 cache", "512 KB"), ("L2 cache", "8.0 MB"), ("L3 cache", "32.0 MB")].map(|(a, b)| (a, b.to_string())).to_vec();
        let gb = |n: f64| (n * 1073741824.0) as u64;
        for n in 0..PAST {
            let t = n as f32;
            let wave = |a: f32, b: f32, k: f32| ((t * 0.21 * k).sin() * 0.5 + (t * 0.57 * k + 1.0).sin() * 0.3 + (t * 1.31 * k).sin() * 0.2) * b + a;
            let disk = |id: u32, drives: &str, busy: f32| Disk { id, drives: drives.into(), model: "Example disk".into(), solid: true, size: 1_000_000_000_000, busy: busy.max(0.0), read: busy.max(0.0) as f64 * 9e7, written: busy.max(0.0) as f64 * 3e7, wait: 0.3 };
            let pc = Machine { cpu: wave(0.31, 0.24, 1.0).clamp(0.02, 1.0), cores: vec![0.3; 16], mhz: 4400.0 + wave(0.0, 250.0, 1.0), processes: 142, threads: 2310, handles: 61840,
                memory: Memory { total: gb(32.0), used: gb(13.4 + wave(0.0, 0.7, 0.4) as f64), cached: gb(9.1), commit: gb(17.2), limit: gb(36.0), paged: gb(0.6), fixed: gb(0.4) },
                disks: vec![disk(0, "C:", wave(0.08, 0.10, 1.7)), disk(1, "D:", wave(0.0, 0.03, 1.1))], nets: vec![Net { id: 1, name: "Ethernet".into(), model: "Example network".into(), radio: false, speed: 1_000_000_000, down: wave(2.0e6, 1.6e6, 0.8).max(0.0) as f64, up: 1.1e5, address: vec![] }],
                cards: vec![Card { name: "Example graphics".into(), load: wave(0.22, 0.14, 0.7).clamp(0.0, 1.0), used: gb(3.1), total: gb(12.0), ..Default::default() }] };
            v.heard(Some(vec![]), pc);
        }
        v.hover = None;
        v.paint();
        v.surface.save("readme-tasks.bmp");
        drop(v);
        win::close(h);
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn look() {
        monkey::apart("taskslook");
        monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        let (h, v) = window(1.0, Some(0)).unwrap();
        ready(&v);
        let save = |n: &str| { monkey::pump(120); let mut v = v.borrow_mut(); v.paint(); v.surface.save(&format!("tasks-{n}.bmp")); };
        monkey::pump(12000);
        { let mut v = v.borrow_mut(); let n = v.lines.iter().position(|l| l.fold == Some(false)).unwrap(); v.fold(n); v.sel = Some(v.lines[n].key.clone()); v.hover = Some(Hit::Row(n + 3)); }
        save("0-processes");
        for (p, page) in PAGES.iter().enumerate().skip(1) { v.borrow_mut().go(p); monkey::pump(1500); if p == 6 || p == 5 { v.borrow_mut().step(1); v.borrow_mut().step(1); } save(&format!("{p}-{}", page.0)); }
        v.borrow_mut().go(1);
        let l = v.borrow().devices().len();
        for n in 1..l { v.borrow_mut().device = n; save(&format!("device-{n}")); }
        v.borrow_mut().device = 0; keep(|t| t.cores = true); save("cores");
        v.borrow_mut().go(0); v.borrow_mut().act(Hit::New); save("run");
        v.borrow_mut().sheet = None;
        { let mut v = v.borrow_mut(); v.toast = Some(("This needs administrator rights".into(), true)); }
        save("ask");
        win::close(h);
    }
}
