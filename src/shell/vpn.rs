//! Mullvad: the state, one switch and all places. The dropdown and the settings show them, and the bar if somebody wants that. Mullvad's own window never opens.
use super::{menu::{self, item, line}, search};
use crate::{config::{self, cfg}, sys::{self, mullvad::{self, Country, Stand}}, ui::{Glide, Theme, draw::*, field::{BLINK, Did, EDIT, Field}, sign, theme, win::{self, DONE, Screen, View}}};
use std::{cell::Cell, collections::HashSet, time::Instant};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const W: f32 = 304.0;
const EDGE: f32 = 26.0;
const HEAD: f32 = 62.0;
const FIND: f32 = 34.0;
const ROW: f32 = 30.0;
/// The list shows this much at once.
const LIST: f32 = 330.0;
pub const LISTED: u32 = win::APP + 97; // w: Box<Known>
pub const SAID: u32 = win::APP + 98; // w: Box<String>, what did not work
/// How many places are remembered as used last.
const LAST: usize = 5;

/// Open or closed lock. Told apart without colour as well.
pub fn lock(s: Stand) -> &'static str { if s == Stand::On { sign::LOCK } else { sign::UNLOCK } }

type Known = (Vec<Country>, Vec<String>, bool);
#[derive(Clone, PartialEq, Debug)]
pub enum Line { Title(&'static str), /** `open`: whether what is in it is shown, `None` if nothing is. */ Place { code: String, name: String, about: String, deep: u8, open: Option<bool> } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Switch, Field, Row(usize), Fold(usize) }
/// The places and how it stands. The bar, the panel and the settings each show them in their own way.
pub struct Places { me: HWND, /** The list shows this much at once. */ high: f32, pub query: Field, known: Option<Known>, open: HashSet<String>, pub lines: Vec<Line>, at: Option<usize>, scroll: Glide, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, /** Where it is on its way to, and since when. */ to: Option<(String, Instant)>, wrong: Option<String> }
struct Vpn { me: HWND, screen: Screen, x: i32, y: i32, /** It hangs from the bar. */ hangs: bool, blind: super::hang::Blind, surface: Surface, shown: Glide, p: Places, going: bool }
impl std::ops::Deref for Vpn { type Target = Places; fn deref(&self) -> &Places { &self.p } }
impl std::ops::DerefMut for Vpn { fn deref_mut(&mut self) -> &mut Places { &mut self.p } }

thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });
pub fn is_open() -> bool { OPEN.get() != 0 }
/// Something has changed at Mullvad.
pub fn heard() { for h in [OPEN.get(), super::sh(|s| s.panel).0 as isize] { win::post(HWND(h as _), super::VPN, 0, 0); } }

/// Out of the bar, below the point given, or away again.
pub fn toggle(under: POINT) {
    let h = HWND(OPEN.get() as _);
    if !h.is_invalid() && win::visible(h) { return win::post(h, WM_CLOSE, 0, 0); }
    let _ = open(under);
}
fn open(under: POINT) -> windows::core::Result<HWND> {
    let s = win::screen_at(under);
    let (w, h) = (((W + 2.0 * EDGE) * s.scale) as i32, ((HEAD + FIND + LIST + 12.0 + 2.0 * EDGE) * s.scale) as i32);
    let edge = (EDGE * s.scale) as i32;
    let bar = super::hang::from(&s, under);
    let air = if bar.is_some() { (super::hang::CURVE * s.scale) as i32 } else { 8 };
    let x = (under.x - w / 2).clamp(s.all.left - edge + air, (s.all.right - w + edge - air).max(s.all.left));
    let y = if let Some(b) = bar { b - edge } else if under.y > (s.all.top + s.all.bottom) / 2 { under.y - h + edge - (6.0 * s.scale) as i32 } else { under.y - edge + (6.0 * s.scale) as i32 };
    let mut style = win::floating("AntiBloat.Vpn");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Mullvad";
    let mut surface = Surface::default();
    surface.size(w, h);
    let v = Vpn { me: HWND::default(), screen: s, x, y, hangs: bar.is_some(), blind: Default::default(), surface, shown: Glide::at(0.0), p: Places::new(LIST), going: false };
    let (h, v) = win::open(v, style)?;
    OPEN.set(h.0 as isize);
    let mut v = v.borrow_mut();
    v.me = h;
    v.shown.go(1.0, 200.0);
    v.p.begin(h);
    v.paint();
    drop(v);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    Field::beat(h, true);
    win::animate(h);
    Ok(h)
}
/// Goes there on a thread of its own, and notes the place among those used last.
fn go(code: String, tell: isize) {
    config::change(|c| { c.vpn_last.retain(|x| *x != code); c.vpn_last.insert(0, code.clone()); c.vpn_last.truncate(LAST); });
    act(move || mullvad::go(&code), tell);
}
fn act(what: impl FnOnce() -> Result<(), String> + Send + 'static, tell: isize) {
    if crate::DRY { return; }
    std::thread::spawn(move || if let Err(e) = what() { crate::log("Mullvad refused"); win::post(HWND(tell as _), SAID, Box::into_raw(Box::new(e)) as usize, 0); });
}
/// Places that fit a text typed into Start, the best first: how Mullvad calls them, and how people do.
pub fn fitting(q: &str, most: usize) -> Vec<(String, String)> { lines_for(&mullvad::list(), &[], q).into_iter().filter_map(|l| match l { Line::Place { code, name, about, .. } => Some((code, if about.is_empty() { name } else { format!("{name}, {about}") })), _ => None }).take(most).collect() }
pub fn travel(code: &str) { go(code.into(), 0); }
pub fn switch(on: bool) { act(move || mullvad::connect(on), 0); }

/// The menu of the sign in the bar.
pub fn options(at: POINT, up: bool) {
    let now = mullvad::now().unwrap_or_default();
    let mut m = vec![];
    if now.stand == Stand::Off || now.stand == Stand::Blocked { m.push(item(sign::LOCK, "Connect", || switch(true))); } else {
        m.push(item(sign::UNLOCK, "Disconnect", || switch(false)));
        m.push(item(sign::RESTART, "Another server here", || act(mullvad::other, 0)));
    }
    let (last, l) = (cfg().vpn_last.clone(), if crate::DRY { vec![] } else { mullvad::list() });
    let last: Vec<(String, String)> = last.into_iter().filter_map(|c| Some((called(&l, &c)?, c))).collect();
    if !last.is_empty() { m.push(line()); }
    for (name, code) in last { m.push(item(sign::PLACE, name, move || go(code, 0))); }
    m.push(line());
    m.push(item(sign::OPEN, "Open Mullvad", || if let Some(p) = std::env::var_os("ProgramW6432").or(std::env::var_os("ProgramFiles")) { sys::start(&std::path::Path::new(&p).join(r"Mullvad VPN\Mullvad VPN.exe").to_string_lossy(), ""); }));
    menu::show(m, at, up);
}
fn called(l: &[Country], code: &str) -> Option<String> { code.strip_prefix("list ").map(String::from).or_else(|| mullvad::name_of(l, code)) }
/// Letters without their marks, so that "malmo" finds Malmö.
fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'à'..='å' | 'ā' | 'ą' => 'a', 'ç' | 'ć' | 'č' => 'c', 'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e', 'ì'..='ï' | 'ī' => 'i', 'ñ' | 'ń' => 'n', 'ò'..='ö' | 'ø' | 'ō' => 'o', 'ś' | 'š' => 's', 'ù'..='ü' | 'ū' | 'ů' => 'u', 'ý' | 'ÿ' => 'y', 'ź'..='ž' => 'z', c => c }).collect()
}
/// What fits a text, the best first.
fn lines_for(l: &[Country], own: &[String], q: &str) -> Vec<Line> {
    let q = plain(q.trim());
    let place = |code: String, name: &str, about: &str| Line::Place { code, name: name.into(), about: about.into(), deep: 0, open: None };
    let mut found: Vec<(u32, Line)> = own.iter().map(|n| (search::score(&plain(n), &q), place(format!("list {n}"), n, "Your list"))).collect();
    for c in l {
        found.push((search::score(&plain(&c.name), &q).max(if c.code == q { 960 } else { 0 }) + 20, place(c.code.clone(), &c.name, "")));
        for t in &c.cities {
            let code = format!("{} {}", c.code, t.code);
            found.push((search::score(&plain(&t.name), &q).max(if t.code == q { 940 } else { 0 }), place(code.clone(), &t.name, &c.name)));
            // Servers only for somebody who writes like one
            if q.contains('-') { for h in &t.hosts { if h.0.starts_with(&q) { found.push((500, place(format!("{code} {}", h.0), &h.0, &t.name))); } } }
        }
    }
    found.retain(|f| f.0 > 20);
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().take(60).map(|f| f.1).collect()
}

impl Places {
    pub fn new(high: f32) -> Places { Places { me: HWND::default(), high, query: Field::default(), known: None, open: HashSet::new(), lines: vec![], at: None, scroll: Glide::at(0.0), hots: vec![], hover: None, to: None, wrong: None } }
    /// Asks Mullvad for its places. The answer comes to this window.
    pub fn begin(&mut self, me: HWND) {
        self.me = me;
        self.arrange();
        let me = me.0 as isize;
        if !crate::DRY { std::thread::spawn(move || { let k: Known = (mullvad::list(), mullvad::own_lists(), mullvad::locked()); win::post(HWND(me as _), LISTED, Box::into_raw(Box::new(k)) as usize, 0); }); }
    }
    /// The places a test knows.
    #[cfg(test)]
    pub fn fill_for_test(&mut self) { self.known = Some((mullvad::list(), mullvad::own_lists(), true)); self.arrange(); }
    pub fn arrange(&mut self) {
        let (l, own, _) = self.known.clone().unwrap_or_default();
        let q = self.query.trim().to_string();
        self.lines = if !q.is_empty() { lines_for(&l, &own, &q) } else {
            let mut v = vec![];
            let c = cfg();
            let named = |codes: &[String]| -> Vec<Line> { codes.iter().filter_map(|code| Some(Line::Place { name: called(&l, code)?, code: code.clone(), about: String::new(), deep: 0, open: None })).collect() };
            let pins = [named(&c.vpn_pins), own.iter().map(|n| Line::Place { code: format!("list {n}"), name: n.clone(), about: "Your list".into(), deep: 0, open: None }).collect()].concat();
            let last = named(&c.vpn_last.iter().filter(|x| !c.vpn_pins.contains(x) && !x.starts_with("list ")).cloned().collect::<Vec<_>>());
            for (title, l) in [("Pinned", pins), ("Last used", last)] { if !l.is_empty() { v.push(Line::Title(title)); v.extend(l); } }
            if !v.is_empty() && !l.is_empty() { v.push(Line::Title("All countries")); }
            for c in &l {
                let on = self.open.contains(&c.code);
                v.push(Line::Place { code: c.code.clone(), name: c.name.clone(), about: String::new(), deep: 0, open: Some(on) });
                if !on { continue; }
                for t in &c.cities {
                    let code = format!("{} {}", c.code, t.code);
                    let on = self.open.contains(&code);
                    v.push(Line::Place { code: code.clone(), name: t.name.clone(), about: String::new(), deep: 1, open: (t.hosts.len() > 1).then_some(on) });
                    if on { v.extend(t.hosts.iter().map(|h| Line::Place { code: format!("{code} {}", h.0), name: h.0.clone(), about: if h.1 { "Owned by Mullvad".into() } else { String::new() }, deep: 2, open: None })); }
                }
            }
            v
        };
        self.at = if q.is_empty() { None } else { self.lines.iter().position(|l| matches!(l, Line::Place { .. })) };
        self.scroll.to = self.scroll.to.clamp(0.0, self.most());
    }
    pub fn tall(l: &Line) -> f32 { if matches!(l, Line::Title(_)) { 26.0 } else { ROW } }
    fn most(&self) -> f32 { (self.lines.iter().map(Places::tall).sum::<f32>() - self.high).max(0.0) }
    /// This is where it is connected now.
    pub fn here(code: &str) -> bool { let Some(s) = mullvad::now().filter(|s| s.stand == Stand::On) else { return false }; let p: Vec<&str> = code.split(' ').collect(); match p.len() { 1 | 2 => s.host.starts_with(&format!("{}-", p.join("-"))), _ => s.host == p[2] } }

    /// What stands beside the lock: a title, a line below it, and whether that is a warning.
    pub fn words(&self) -> (String, String, bool) {
        let now = mullvad::now();
        let s = now.clone().unwrap_or_default();
        let on = matches!(s.stand, Stand::On | Stand::Busy);
        let going = self.to.as_ref().filter(|x| s.stand != Stand::On || x.1.elapsed().as_millis() < 600);
        let title = if now.is_none() { "Mullvad does not answer".to_string() } else if let Some((name, _)) = going { format!("Connecting to {name}") } else { s.says().into() };
        let about = if let Some(w) = &self.wrong { w.clone() } else if self.hover == Some(Hit::Switch) && on && self.locked() { "Turning it off blocks your internet".into() } else if s.stand == Stand::Blocked { "Connect to get back online".into() } else if s.stand == Stand::Off { "Websites see your own address".into() } else if going.is_some() { s.host.clone() } else { s.place() };
        (title, about, self.wrong.is_some() || s.stand == Stand::Blocked)
    }
    /// Lockdown mode of Mullvad: without it nothing gets out.
    pub fn locked(&self) -> bool { self.known.as_ref().is_some_and(|k| k.2) }
    /// How it stands, and one switch.
    pub fn draw_state(&self, c: &Canvas, t: &Theme, r: Rect, hots: &mut Vec<(Rect, Hit)>) {
        let s = mullvad::now().unwrap_or_default();
        let on = matches!(s.stand, Stand::On | Stand::Busy);
        c.glyph(lock(s.stand), rect(r.x + 14.0, r.y, 26.0, r.h), 17.0, match s.stand { Stand::Blocked => t.warn, Stand::Off => t.ash, _ => t.strong });
        let (title, about, bad) = self.words();
        let y = r.y + (r.h - 38.0) / 2.0;
        c.text(&title, rect(r.x + 46.0, y, r.w - 112.0, 21.0), Font(Face::Text, 14.0, 600), t.strong, Align::Left);
        c.text(&about, rect(r.x + 46.0, y + 20.0, r.w - 112.0, 18.0), text(12.0), if bad { t.warn } else { t.ash }, Align::Left);
        let b = rect(r.right() - 56.0, r.y + r.h / 2.0 - 11.0, 40.0, 22.0);
        c.round(b, 11.0, if on { t.accent } else { t.raised });
        if self.hover == Some(Hit::Switch) { c.edge(b.inset(-2.5), 13.5, t.faint, 1.0); }
        c.round(rect(if on { b.right() - 19.0 } else { b.x + 3.0 }, b.y + 3.0, 16.0, 16.0), 8.0, if on { t.on_accent } else { t.ash });
        hots.push((b.inset(-6.0), Hit::Switch));
    }
    /// The search and the places below it.
    pub fn draw_list(&self, c: &Canvas, t: &Theme, f: Rect, body: Rect, hots: &mut Vec<(Rect, Hit)>) {
        c.round(f, t.corner.min(9.0), t.fold);
        c.glyph(sign::SEARCH, rect(f.x + 3.0, f.y, 26.0, f.h), 12.0, t.ash);
        self.query.draw(c, t, rect(f.x + 31.0, f.y, f.w - 40.0, f.h), text(13.0), "Country or city", true);
        hots.push((f, Hit::Field));
        if self.lines.is_empty() { c.text(if self.known.is_none() { "Asking Mullvad" } else if self.query.is_empty() { "Mullvad named no places" } else { "No place with this name" }, rect(body.x, body.y, body.w, 80.0), text(13.0), t.ash, Align::Center); }
        c.clipped(body, || {
            let mut y = body.y - self.scroll.now();
            for (n, l) in self.lines.iter().enumerate() {
                let h = Places::tall(l);
                let r = rect(body.x + 8.0, y, body.w - 16.0, h);
                y += h;
                if r.bottom() < body.y || r.y > body.bottom() { continue; }
                match l {
                    Line::Title(s) => c.text(s, rect(r.x + 8.0, r.y + 3.0, r.w, r.h - 3.0), medium(11.5), t.ash, Align::Left),
                    Line::Place { code, name, about, deep, open } => {
                        let lit = self.at == Some(n);
                        if lit { c.round(r, t.corner.min(8.0), t.fold); }
                        let here = Places::here(code);
                        let x = r.x + 10.0 + *deep as f32 * 16.0;
                        if here { c.round(rect(x, r.y + h / 2.0 - 3.0, 6.0, 6.0), 3.0, t.accent.seen(t.back, 3.0)); }
                        let x = if here { x + 13.0 } else { x };
                        let f = if *deep == 2 { text(12.0) } else { text(13.5) };
                        c.text(name, rect(x, r.y, r.right() - x - 34.0, h), f, if here || lit { t.strong } else if *deep == 2 { t.ash } else { t.text }, Align::Left);
                        if !about.is_empty() { let nw = width(name, f) + 9.0; c.text(about, rect(x + nw, r.y + 0.5, (r.right() - x - nw - 12.0).max(0.0), h), text(11.5), t.ash, Align::Left); }
                        let (top, end) = (r.y.max(body.y), r.bottom().min(body.bottom()));
                        hots.push((rect(r.x, top, r.w, end - top), Hit::Row(n)));
                        if let Some(o) = open {
                            let b = rect(r.right() - 30.0, r.y, 30.0, h);
                            if self.hover == Some(Hit::Fold(n)) { c.round(b.inset(3.0), t.corner.min(6.0), t.over()); }
                            c.glyph(if *o { sign::UP } else { sign::DOWN }, b, 9.0, t.ash);
                            hots.push((rect(b.x, top, b.w, end - top), Hit::Fold(n)));
                        }
                    }
                }
            }
        });
        let most = self.most();
        if most > 0.0 { let long = body.h * body.h / (body.h + most); c.round(rect(body.right() - 5.0, body.y + (body.h - long) * self.scroll.now() / most, 3.0, long), 1.5, t.faint); }
    }
    pub fn edited(&mut self, d: Did) { if d == Did::Changed { self.wrong = None; self.scroll.jump(0.0); self.arrange(); } }
    pub fn other(&mut self) { self.wrong = None; act(mullvad::other, self.me.0 as isize); }
    pub fn choose(&mut self, n: usize) {
        let Some(Line::Place { code, name, .. }) = self.lines.get(n).cloned() else { return };
        self.wrong = None;
        self.to = Some((name, Instant::now()));
        go(code, self.me.0 as isize);
        self.arrange();
        self.at = None;
    }
    pub fn fold(&mut self, n: usize, to: Option<bool>) {
        let Some(Line::Place { code, open: Some(o), .. }) = self.lines.get(n).cloned() else { return };
        if to == Some(o) { return; }
        if o { self.open.remove(&code); } else { self.open.insert(code.clone()); }
        self.arrange();
        self.at = self.lines.iter().rposition(|l| matches!(l, Line::Place { code: c, .. } if *c == code));
    }
    fn step(&mut self, by: isize) {
        let n = self.lines.len() as isize;
        let mut at = self.at.map_or(if by > 0 { -1 } else { n }, |a| a as isize) + by;
        while at >= 0 && at < n && matches!(self.lines[at as usize], Line::Title(_)) { at += by; }
        if at < 0 || at >= n { return; }
        self.at = Some(at as usize);
        let y: f32 = self.lines[..at as usize].iter().map(Places::tall).sum();
        let to = self.scroll.to.clamp((y + ROW - self.high).max(0.0), y.max(0.0));
        if to != self.scroll.to { self.scroll.go(to, 120.0); win::animate(self.me); }
    }
    pub fn turn(&mut self) {
        let on = mullvad::now().is_some_and(|s| matches!(s.stand, Stand::On | Stand::Busy));
        (self.wrong, self.to) = (None, None);
        act(move || mullvad::connect(!on), self.me.0 as isize);
    }
    pub fn pin(&self, n: usize) {
        let Some(Line::Place { code, .. }) = self.lines.get(n).cloned() else { return };
        if code.starts_with("list ") { return; }
        let (on, me) = (cfg().vpn_pins.contains(&code), self.me.0 as isize);
        menu::show(vec![item(if on { sign::UNPIN } else { sign::PIN }, if on { "Unpin" } else { "Pin" }, move || { config::change(|c| if on { c.vpn_pins.retain(|x| *x != code) } else { c.vpn_pins.push(code) }); win::post(HWND(me as _), super::VPN, 1, 0); })], win::pointer(), false);
    }
    pub fn hit(&self, p: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    /// Everything that belongs to the list. `at`: where the pointer is in it. `None`: it was not for the list.
    pub fn hear(&mut self, m: u32, w: WPARAM, l: LPARAM, at: (f32, f32), scale: f32) -> Option<()> {
        match m {
            super::VPN => { if mullvad::now().is_some_and(|s| s.stand == Stand::On) && self.to.as_ref().is_some_and(|t| t.1.elapsed().as_millis() > 600) { self.to = None; } if w.0 == 1 { self.arrange(); } }
            LISTED => { self.known = Some(*unsafe { Box::from_raw(w.0 as *mut Known) }); self.arrange(); }
            SAID => (self.wrong, self.to) = (Some(*unsafe { Box::from_raw(w.0 as *mut String) }), None),
            WM_CHAR => { let d = self.query.char(w.0 as u32); self.edited(d); }
            EDIT => { let d = self.query.command(w.0, self.me); self.edited(d); }
            WM_TIMER if w.0 == BLINK => {}
            WM_IME_STARTCOMPOSITION => { self.query.compose(self.me, scale, 0.0); return None; }
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE if !self.query.is_empty() => { self.query.clear(); self.edited(Did::Changed); }
                VK_DOWN => self.step(1), VK_UP => self.step(-1),
                VK_RIGHT if self.query.is_empty() => { let n = self.at?; self.fold(n, Some(true)); }
                VK_LEFT if self.query.is_empty() => { let n = self.at?; self.fold(n, Some(false)); }
                VK_RETURN => { let n = self.at?; self.choose(n); }
                k => { let d = self.query.key(k, self.me); if d == Did::No { return None; } self.edited(d); }
            },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.hit(at) == Some(Hit::Field) => { self.query.down(at.0, m == WM_LBUTTONDBLCLK); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE if self.query.dragging() => self.query.drag(at.0),
            WM_LBUTTONUP if self.query.dragging() => { self.query.up(); unsafe { let _ = ReleaseCapture(); } }
            WM_MOUSEMOVE => { let h = self.hit(at); if h == self.hover { return None; } self.hover = h; if let Some(Hit::Row(n) | Hit::Fold(n)) = h { self.at = Some(n); } }
            win::LEFT => self.hover = None,
            WM_MOUSEWHEEL => { let to = (self.scroll.to - win::wheel(w) * 3.0 * ROW).clamp(0.0, self.most()); self.scroll.go(to, 140.0); win::animate(self.me); }
            WM_LBUTTONUP => match self.hit(at)? { Hit::Switch => self.turn(), Hit::Row(n) => self.choose(n), Hit::Fold(n) => self.fold(n, None), Hit::Field => {} },
            WM_RBUTTONUP => match self.hit(at)? { Hit::Row(n) | Hit::Fold(n) => self.pin(n), Hit::Field => self.query.menu(self.me, win::pointer()), Hit::Switch => {} },
            _ => return None,
        }
        let _ = l;
        Some(())
    }
    pub fn moving(&self) -> bool { self.scroll.moving() }
    pub fn take_hots(&mut self, l: Vec<(Rect, Hit)>) { self.hots = l; }
}

impl Vpn {
    fn paint(&mut self) {
        let (t, sc) = (theme(), self.screen.scale);
        let mut hots = vec![];
        self.surface.at.set(Some(POINT { x: self.x, y: self.y }));
        self.surface.draw(sc, |c| {
            let all = rect(EDGE, EDGE, W, HEAD + FIND + LIST + 12.0);
            let k = t.corner * 1.2;
            if self.hangs { super::hang::body(c, &t, all, k, &self.screen, self.x); } else { c.shadow(all, k, 18.0, t.shade(0.5)); t.ground(c, all, k); t.edge(c, all, k); }
            self.draw_state(c, &t, rect(all.x, all.y, W, HEAD), &mut hots);
            self.draw_list(c, &t, rect(all.x + 10.0, all.y + HEAD - 4.0, W - 20.0, FIND - 4.0), rect(all.x, all.y + HEAD + FIND, W, LIST), &mut hots);
        });
        self.hots = hots;
        self.put();
    }
    fn put(&mut self) {
        let p = self.shown.now();
        if self.hangs { return self.blind.show(&self.surface, self.me, POINT { x: self.x, y: self.y }, p, rect(EDGE, EDGE, W, HEAD + FIND + LIST + 12.0), self.screen.scale); }
        self.surface.show(self.me, self.x, self.y - ((1.0 - p) * 14.0 * self.screen.scale) as i32, p);
    }
    fn close(&mut self) { if !self.going { self.going = true; Field::beat(self.me, false); self.shown.go(0.0, 130.0); win::animate(self.me); } }
}

impl View for Vpn {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 && self.query.is_empty() => { self.close(); return DONE; }
            WM_KEYDOWN if w.0 as u16 == VK_TAB.0 => { self.p.step(if win::held(VK_SHIFT) { -1 } else { 1 }); self.paint(); return DONE; }
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !win::class_of(HWND(l.0 as _)).starts_with("AntiBloat.Menu") { self.close(); } return None; }
            // With 1 it has faded away, and Windows takes the window down
            WM_CLOSE if w.0 == 0 => { self.close(); return DONE; }
            WM_DESTROY => { super::hang::tell(self.me, None); if OPEN.get() == self.me.0 as isize { OPEN.set(0); } return None; }
            _ => {}
        }
        if m == WM_MOUSEMOVE { win::tell_when_left(self.me); }
        let (at, k) = (win::spot(l, self.screen.scale), self.screen.scale);
        if self.p.hear(m, w, l, at, k).is_some() { self.paint(); return DONE; }
        if matches!(m, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP) { DONE } else { None }
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { match self.p.hit(win::spot(l, self.screen.scale)) { Some(Hit::Field) => IDC_IBEAM, h => win::hand(h.is_some()) } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool {
        if self.p.moving() { self.paint(); } else { self.put(); }
        if self.going && !self.shown.moving() { win::hide(self.me); win::post(self.me, WM_CLOSE, 1, 0); return false; }
        self.shown.moving() || self.p.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, sys::mullvad::{State, tests::stand_in}};
    fn with<T>(h: HWND, f: impl FnOnce(&mut Vpn) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Vpn) }) }
    fn names(v: &Vpn) -> Vec<String> { v.lines.iter().map(|l| match l { Line::Title(t) => format!("[{t}]"), Line::Place { name, .. } => name.clone() }).collect() }
    #[test]
    fn finds_places_and_shows_them() {
        let (_one, _s) = stand_in(true);
        monkey::apart("vpn");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            config::change(|c| { c.vpn_pins = vec!["jp tyo".into(), "xx gone".into()]; c.vpn_last = vec!["se mma".into(), "jp tyo".into(), "de".into()]; });
            mullvad::set_for_test(Some(State { stand: Stand::On, country: "Sweden".into(), city: "Malmö".into(), host: "se-mma-wg-001".into() }));
            let h = open(POINT { x: 900, y: 36 }).unwrap();
            let k: Known = (mullvad::list(), mullvad::own_lists(), true);
            win::post(h, LISTED, Box::into_raw(Box::new(k)) as usize, 0);
            monkey::pump(260);
            let shot = |n: &str| with(h, |v| { v.shown.jump(1.0); let to = v.scroll.to; v.scroll.jump(to); v.paint(); v.surface.save(&format!("vpn-{theme}-{n}.bmp")); });
            with(h, |v| assert_eq!(names(v)[..8], ["[Pinned]", "Tokyo, Japan", "Near", "[Last used]", "Malmö, Sweden", "Germany", "[All countries]", "Austria"]));
            shot("open");
            // A country opens to its cities, a city to its servers
            with(h, |v| { let n = names(v).iter().rposition(|n| n == "Sweden").unwrap(); v.fold(n, None); let n = names(v).iter().rposition(|n| n == "Malmö").unwrap(); assert!(Places::here("se mma") && Places::here("se") && !Places::here("se got")); v.fold(n, None); assert!(names(v).contains(&"se-mma-wg-002".to_string())); let to = v.most(); v.scroll.jump(to); v.hover = Some(Hit::Switch); });
            shot("unfolded");
            // Typed without the marks above the letters, and the first is chosen already
            for (q, first) in [("mal", "Malmö"), ("malmo", "Malmö"), ("sweden", "Sweden"), ("se", "Sweden"), ("new", "New York, NY"), ("jap", "Japan"), ("near", "Near"), ("se-mma", "se-mma-wg-001")] {
                with(h, |v| { v.query.put(q); v.edited(Did::Changed); assert_eq!(names(v).first().map(String::as_str), Some(first), "{q}: {:?}", names(v)); assert_eq!(v.at, Some(0)); });
            }
            with(h, |v| { v.query.put("mal"); v.edited(Did::Changed); }); shot("found");
            with(h, |v| { v.query.put("zzzz"); v.edited(Did::Changed); assert!(v.lines.is_empty()); });
            with(h, |v| { v.query.put("berl"); v.edited(Did::Changed); v.message(WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0)); assert_eq!(cfg().vpn_last[..2], ["de ber", "se mma"]); }); shot("going");
            mullvad::set_for_test(Some(State { stand: Stand::Blocked, ..Default::default() })); with(h, |v| { v.to = None; v.query.clear(); v.edited(Did::Changed); }); shot("blocked");
            mullvad::set_for_test(Some(State::default())); shot("off");
            win::post(h, SAID, Box::into_raw(Box::new("Your account has no time left".to_string())) as usize, 0); monkey::pump(30); shot("wrong");
            options(POINT { x: 800, y: 40 }, false);
            assert_eq!(menu::lines()[0], "Connect");
            assert!(menu::lines().contains(&"Open Mullvad".to_string()));
            monkey::menu(&format!("vpn-{theme}"));
            win::post(h, WM_CLOSE, 0, 0);
            for _ in 0..60 { monkey::pump(6); if let Some(v) = win::find(h) { v.borrow_mut().frame(); } }
            assert!(!unsafe { IsWindow(Some(h)) }.as_bool() && OPEN.get() == 0, "gone");
        }
        mullvad::set_for_test(None);
        assert_eq!(fitting("malmö", 1), [("se mma".to_string(), "Malmö, Sweden".to_string())]);
        assert!(fitting("nowhere at all", 5).is_empty());
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn vpn_holds() {
        let (_one, _s) = stand_in(true);
        monkey::apart("vpnhold");
        monkey::furnish(true, "dark");
        mullvad::set_for_test(Some(State::default()));
        for seed in 0..6 {
            let h = open(POINT { x: 900, y: 36 }).unwrap();
            win::post(h, LISTED, Box::into_raw(Box::new((mullvad::list(), mullvad::own_lists(), seed % 2 == 0) as Known)) as usize, 0);
            monkey::pump(30);
            monkey::play(h, (360, 500), seed + 900, 200);
            win::close(h);
        }
        mullvad::set_for_test(None);
    }
}
