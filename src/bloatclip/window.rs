//! The window of BloatClip: what there is, and how it records.
use super::{NEWS, Now, RECORDS, SAVE, engine::Shape, key::Key, long, obs, sound, state};
use crate::{
    config::{self, Clip, cfg}, files::{list::{self, size_text}, ops},
    shell::{self, menu::{self, item}, sh},
    sys::{self, audio::{self, Device}},
    ui::{Glide, Theme, draw::*, sign, theme, win::{self, DONE, View}},
};
use std::{cell::{Cell, RefCell}, collections::HashMap, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::Com::*, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR},
};

const FOUND: u32 = win::APP + 143; // w: Box<Vec<Film>>
const LASTS: u32 = win::APP + 144; // w: Box<Vec<(PathBuf, u32)>>
const CHOSE: u32 = win::APP + 145; // w: Box<PathBuf>
const TOAST: usize = 2;
/// Levels and the length of a recording
const BEAT: usize = 3;
const TOP: f32 = 44.0;
const BAND: f32 = 66.0;
const PAD: f32 = 18.0;
const GAP: f32 = 14.0;
/// Below a picture
const FOOT: f32 = 46.0;
const HEAD: f32 = 34.0;

thread_local!(static WAITS: Cell<bool> = const { Cell::new(false) });
/// Somebody is choosing a key, so none of them may do anything
pub fn waits() -> bool { WAITS.get() }

#[derive(Clone, PartialEq, Debug)]
struct Film { path: PathBuf, name: String, size: u64, at: u64, day: String, time: String }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Page(bool), Replay, Save, Record, Tile(usize), Edit(usize), Copy(usize), Show(usize), Bin(usize), Bar, Always(bool), Long(u32), Quality(u32), Tall(u32), Fps(u32), Sound, Speaker, Mic(u32), MicId, Key(usize), Folder, Change, Obs, Other }
struct Window {
    me: HWND, hub: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, set: bool, scroll: Glide, tall: f32, drag: Option<f32>, toast: Option<String>,
    films: Vec<Film>, /** Seconds of each film */ lasts: HashMap<PathBuf, u32>, ready: bool, sel: Option<usize>, outs: Vec<Device>, ins: Vec<Device>, obs: Option<obs::Obs>, /** Which key is being chosen */ picks: Option<usize>, loud: [f32; 2], now: Now, screen: (u32, u32), card: bool,
}

fn keep(f: impl FnOnce(&mut Clip)) { config::change(|c| f(&mut c.clip)); }
pub fn open(hub: HWND, set: bool) {
    if let Ok(h) = unsafe { FindWindowW(windows::core::w!("AntiBloat.Clip"), None) } { unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } } if set { with(h, |v| v.act(Hit::Page(true))); } return win::call_over(h); }
    config::reload();
    let Ok(h) = made(hub, set, 0.0).inspect_err(|e| crate::log(&format!("clip: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().clip.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
}
/// `scale`: only for tests, 0 uses the screen's
fn made(hub: HWND, set: bool, scale: f32) -> windows::core::Result<HWND> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = cfg().clip.size.filter(|_| scale == 0.0).map_or((940.0, 640.0), |w| ((w.0 as f32).max(480.0), (w.1 as f32).max(360.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let m = unsafe { MonitorFromPoint(POINT { x: s.all.left, y: s.all.top }, MONITOR_DEFAULTTOPRIMARY) };
    let v = Window { me: HWND::default(), hub, scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, set, scroll: Glide::at(0.0), tall: 0.0, drag: None, toast: None, films: vec![], lasts: HashMap::new(), ready: false, sel: None, outs: vec![], ins: vec![], obs: None, picks: None, loud: [0.0; 2], now: state(), screen: ((s.all.right - s.all.left) as u32, (s.all.bottom - s.all.top) as u32), card: crate::DRY || super::has_card(m) };
    let (h, v) = win::open(v, win::Style { class: "AntiBloat.Clip", title: "BloatClip", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h); // the small pictures come to this window
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    let mut v = v.borrow_mut();
    v.resize();
    v.first();
    v.read();
    v.beat();
    Ok(h)
}
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }

/// Films in the folder, newest first
fn films(d: &std::path::Path) -> Vec<Film> {
    use std::os::windows::fs::MetadataExt;
    let mut l: Vec<Film> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
        let (path, m) = (e.path(), e.metadata().ok()?);
        if !m.is_file() || crate::viewer::kind(&path) != Some(crate::viewer::Kind::Video) { return None; }
        let at = m.last_write_time();
        let text = list::time_text(at);
        let (day, time) = text.split_once(", ").map_or((text.clone(), String::new()), |(a, b)| (a.into(), b.into()));
        Some(Film { name: path.file_stem()?.to_string_lossy().into(), path, size: m.len(), at, day, time })
    }).collect();
    l.sort_by(|a, b| b.at.cmp(&a.at).then(a.name.cmp(&b.name)));
    l
}
fn lasts(p: &std::path::Path) -> Option<u32> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_Media_Duration;
    unsafe { let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(p), None).ok()?; i.GetUInt64(&PKEY_Media_Duration).ok().map(|n| ((n + 5_000_000) / 10_000_000) as u32) }
}
fn clock(n: u32) -> String { if n >= 3600 { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } else { format!("{}:{:02}", n / 60, n % 60) } }

struct Kit<'a> { c: &'a Canvas<'a>, t: Theme, hots: RefCell<Vec<(Rect, Hit)>>, hover: Option<Hit>, view: Cell<Option<Rect>> }
impl Kit<'_> {
    fn round(&self, v: f32) -> f32 { v * self.t.corner / 14.0 }
    /// Only the part that can be seen
    fn hot(&self, r: Rect, h: Hit) { let r = match self.view.get() { Some(v) => { let (y, b) = (r.y.max(v.y), r.bottom().min(v.bottom())); if b - y < 4.0 { return; } rect(r.x, y, r.w, b - y) } None => r }; self.hots.borrow_mut().push((r, h)); }
    fn over(&self, h: Hit) -> bool { self.hover == Some(h) }
    fn say(&self, s: &str, r: Rect, f: Font, c: Color) { self.c.text(s, r, f, c, Align::Left) }
    fn switch(&self, x: f32, y: f32, on: bool, h: Hit) {
        let r = rect(x, y, 40.0, 22.0);
        self.c.round(r, self.t.corner.min(11.0), if on { self.t.accent } else { self.t.faint });
        self.c.round(rect(if on { x + 21.0 } else { x + 3.0 }, y + 3.0, 16.0, 16.0), self.t.corner.min(8.0), if on { self.t.on_accent } else { self.t.strong });
        self.hot(rect(x - 5.0, y - 7.0, 50.0, 36.0), h);
    }
    fn wide(s: &str, name: &str, chip: &str) -> f32 { width(name, medium(12.5)).ceil() + 24.0 + if s.is_empty() { 0.0 } else { 20.0 } + if chip.is_empty() { 0.0 } else { width(chip, text(11.0)).ceil() + 20.0 } }
    /// Returns its left edge. `chip`: the key that does the same.
    fn button(&self, s: &str, name: &str, chip: &str, right: f32, y: f32, main: bool, h: Hit) -> f32 {
        let w = Self::wide(s, name, chip);
        let (r, over, t) = (rect(right - w, y, w, 32.0), self.over(h), &self.t);
        let (back, ink) = if main { (if over { t.accent.mix(t.back.a(1.0), 0.14) } else { t.accent }, t.on_accent) } else { (if over { t.over() } else { t.fold }, t.strong) };
        self.c.round(r, self.round(9.0), back);
        let mut x = r.x + 12.0;
        if !s.is_empty() { self.c.glyph(s, rect(r.x + 8.0, r.y, 20.0, r.h), if s == DOT { 11.0 } else { 12.5 }, if s == DOT { t.bad } else { ink }); x += 20.0; }
        self.say(name, rect(x, r.y, w, r.h), medium(12.5), ink);
        if !chip.is_empty() { let cw = width(chip, text(11.0)).ceil() + 12.0; let k = rect(r.right() - cw - 7.0, r.y + 7.0, cw, 18.0); self.c.round(k, self.round(5.0), ink.a(0.13)); self.c.text(chip, k, text(11.0), ink, Align::Center); }
        self.hot(r, h);
        r.x
    }
    fn picks_wide(l: &[(String, bool, Hit)]) -> f32 { l.iter().map(|p| width(&p.0, medium(12.5)).ceil() + 24.0).sum::<f32>() + 6.0 }
    fn picks(&self, right: f32, y: f32, most: f32, l: &[(String, bool, Hit)]) -> f32 {
        let less = ((Self::picks_wide(l) - most) / l.len().max(1) as f32).clamp(0.0, 20.0);
        let w: Vec<f32> = l.iter().map(|p| width(&p.0, medium(12.5)).ceil() + 24.0 - less).collect();
        let all = w.iter().sum::<f32>() + 6.0;
        let mut x = right - all;
        self.c.round(rect(x, y, all, 32.0), self.round(9.0), self.t.fold);
        x += 3.0;
        for (p, w) in l.iter().zip(w) {
            let r = rect(x, y + 3.0, w, 26.0);
            if p.1 { self.c.round(r, self.round(7.0), self.t.accent); } else if self.over(p.2) { self.c.round(r, self.round(7.0), self.t.over()); }
            self.c.text(&p.0, r, medium(12.5), if p.1 { self.t.on_accent } else { self.t.text }, Align::Center);
            self.hot(r, p.2);
            x += w;
        }
        right - all
    }
}
const DOT: &str = "\u{EA3B}";
/// A line of the settings
struct Row { name: &'static str, about: String, warns: bool, with: With, /** Level of a sound track below it */ level: Option<usize> }
enum With { Picks(Vec<(String, bool, Hit)>), /** Buttons from the right, and one that is a choice */ Buttons(Vec<(String, bool, Hit)>) }
enum Part { Head(&'static str), Row(Row) }

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    /// The settings of OBS are taken over once, when somebody opens this for the first time
    fn first(&mut self) {
        if crate::DRY { return; }
        self.obs = obs::read(&obs::home());
        self.devices();
        if cfg().clip.asked { return; }
        if let Some(o) = self.obs.clone() { let (a, b) = (self.outs.clone(), self.ins.clone()); keep(|c| { obs::take(c, &o, &a, &b); c.asked = true; }); self.say(format!("Taken over from OBS: {}", obs::says(&o))); self.tell(); } else { keep(|c| c.asked = true); }
    }
    fn devices(&mut self) { if !crate::DRY { (self.outs, self.ins) = (audio::devices(false), audio::devices(true)); } }
    fn read(&mut self) {
        let (me, d, known) = (self.me.0 as isize, super::folder(&cfg().clip), self.lasts.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let l = films(&d);
            let new: Vec<PathBuf> = l.iter().take(600).map(|f| f.path.clone()).filter(|p| !known.contains_key(p)).collect();
            win::post(HWND(me as _), FOUND, Box::into_raw(Box::new(l)) as usize, 0);
            for some in new.chunks(16) {
                if !unsafe { IsWindow(Some(HWND(me as _))) }.as_bool() { break; }
                let l: Vec<(PathBuf, u32)> = some.iter().filter_map(|p| Some((p.clone(), lasts(p)?))).collect();
                win::post(HWND(me as _), LASTS, Box::into_raw(Box::new(l)) as usize, 0);
            }
            unsafe { CoUninitialize(); }
        });
    }
    /// The other parts read the settings again
    fn tell(&self) {
        win::post(self.hub, shell::RELOAD, 0, 0);
        if !crate::DRY { unsafe { win::post(win::hub(), RegisterWindowMessageW(&HSTRING::from("AntiBloat.Changed")), 0, 0); } }
    }
    fn set(&mut self, f: impl FnOnce(&mut Clip)) { keep(f); self.tell(); }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 4200); self.paint(); }
    /// Only while there is something to see
    fn beat(&self) { let shown = !unsafe { IsIconic(self.me) }.as_bool(); if shown && self.set && self.now.runs { win::timer(self.me, BEAT, 100); } else if shown && self.now.film.is_some() { win::timer(self.me, BEAT, 500); } else { win::stop(self.me, BEAT); } }
    fn page(&self) -> Rect { rect(0.0, TOP + BAND, self.w, (self.h - TOP - BAND).max(10.0)) }
    fn most(&self) -> f32 { (self.tall - self.page().h).max(0.0) }
    fn scroll_to(&mut self, y: f32, ms: f32) { self.scroll.go(y.clamp(0.0, self.most()), ms); win::animate(self.me); }
    /// Heads and pictures in their places, without the scrolling
    fn lay(&self) -> (Vec<(Rect, String)>, Vec<Rect>, f32) {
        let room = self.w - 2.0 * PAD;
        let n = (((room + GAP) / (214.0 + GAP)) as usize).max(1);
        let w = (room - (n - 1) as f32 * GAP) / n as f32;
        let h = (w * 9.0 / 16.0).round() + FOOT;
        let (mut heads, mut l, mut y, mut at) = (vec![], vec![], 0.0, 0);
        for (i, f) in self.films.iter().enumerate() {
            if i == 0 || self.films[i - 1].day != f.day { if at > 0 { y += h + 4.0; } heads.push((rect(PAD, y, room, HEAD), f.day.clone())); y += HEAD; at = 0; }
            if at == n { y += h + 4.0; at = 0; }
            l.push(rect(PAD + at as f32 * (w + GAP), y, w, h));
            at += 1;
        }
        (heads, l, if self.films.is_empty() { 0.0 } else { y + h + 12.0 })
    }

    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let (mut hots, mut tall) = (vec![], 0.0);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover, view: Cell::new(Some(self.page())) };
            c.clipped(self.page(), || tall = if self.set { self.paint_set(&k) } else { self.paint_films(&k) });
            k.view.set(None);
            self.paint_bar(&k, tall);
            self.paint_top(&k);
            self.paint_band(&k);
            self.paint_toast(&k);
            hots = k.hots.take();
        });
        (self.hots, self.tall) = (hots, tall);
        if self.scroll.to > self.most() { self.scroll.jump(self.most()); }
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_bar(&self, k: &Kit, tall: f32) {
        let r = self.page();
        if tall <= r.h { return; }
        let h = (r.h * r.h / tall).max(28.0);
        let y = r.y + (r.h - h) * (self.scroll.now() / (tall - r.h)).clamp(0.0, 1.0);
        let over = k.over(Hit::Bar) || self.drag.is_some();
        k.c.round(rect(self.w - if over { 9.0 } else { 7.0 }, y, if over { 6.0 } else { 3.0 }, h), 3.0, if over { k.t.ash } else { k.t.faint });
        k.hot(rect(self.w - 12.0, y, 12.0, h), Hit::Bar);
    }
    fn paint_top(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        if let Some(i) = shell::icon("own:clip", (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
        k.say("BloatClip", rect(42.0, 0.0, 80.0, TOP), medium(12.5), ink);
        let mut x = 124.0;
        for (name, set) in [("Clips", false), ("Settings", true)] {
            let r = rect(x, 8.0, width(name, medium(12.5)).ceil() + 24.0, 28.0);
            let h = Hit::Page(set);
            if self.set == set { c.round(r, k.round(8.0), t.raised); } else if k.over(h) { c.round(r, k.round(8.0), t.fold); }
            c.text(name, r, medium(12.5), if self.set == set { t.strong } else { t.ash }, Align::Center);
            k.hot(r, h);
            x = r.right() + 4.0;
        }
        let big = unsafe { IsZoomed(self.me).as_bool() };
        for (n, (s, h)) in [("\u{E8BB}", Hit::Close), (if big { "\u{E923}" } else { "\u{E922}" }, Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = k.over(h);
            if over { c.fill(r, if h == Hit::Close { Color(0xC42B1C, 1.0) } else { t.over() }); }
            c.glyph(s, r, 9.5, if over && h == Hit::Close { Color(0xFFFFFF, 1.0) } else { ink });
            k.hot(r, h);
        }
    }
    /// What it does right now, in words. `true`: something is wrong.
    fn doing(&self) -> (String, bool) {
        let (c, n) = (&cfg().clip, &self.now);
        let what = if n.game.is_empty() { "The screen" } else { &n.game };
        let kept = if n.kept >= c.seconds { format!("the last {} are kept", long(c.seconds)) } else { format!("{} so far", long(n.kept.max(1))) };
        if !n.wrong.is_empty() { (format!("It cannot record: {}", n.wrong), true) } else if n.film.is_some() && !c.replay { (format!("{what} is being recorded"), false) } else if !c.replay { ("Off. Turn it on, and the last seconds of a game are always there".into(), false) } else if !n.runs { ("Waits for a game".into(), false) } else if n.still { (format!("{what} is not in front, so the picture stands still"), false) } else { (format!("{what}, {kept}"), false) }
    }
    fn paint_band(&self, k: &Kit) {
        let (t, c, y) = (k.t, cfg(), TOP);
        let cl = &c.clip;
        let keys = self.w > 700.0;
        let chip = |s: &str| if keys { s.to_string() } else { String::new() };
        let film = self.now.film.map(|f| f.elapsed().as_secs() as u32);
        let mut x = k.button(if film.is_some() { "\u{E71A}" } else { DOT }, &film.map_or("Record".into(), |n| format!("Stop {}", clock(n))), &chip(&cl.key_film), self.w - PAD, y + 15.0, film.is_some(), Hit::Record);
        if cl.replay { x = k.button("\u{E74E}", &if self.w > 560.0 { format!("Save {}", long(cl.seconds)) } else { "Save".into() }, &chip(&cl.key_save), x - 8.0, y + 15.0, false, Hit::Save); }
        k.switch(PAD, y + 20.0, cl.replay, Hit::Replay);
        let room = x - 12.0 - PAD - 54.0;
        k.say("Replay", rect(PAD + 54.0, y + 11.0, room, 20.0), medium(13.5), t.strong);
        let (s, bad) = self.doing();
        k.say(&s, rect(PAD + 54.0, y + 32.0, room, 18.0), text(12.0), if bad { t.warn } else { t.ash });
    }
    fn paint_toast(&self, k: &Kit) {
        let Some(s) = &self.toast else { return };
        let w = (width(s, medium(12.5)) + 32.0).min(self.w - 40.0);
        let r = rect((self.w - w) / 2.0, self.h - 54.0, w, 38.0);
        k.c.shadow(r, k.round(11.0), 12.0, k.t.shade(0.5));
        k.c.round(r, k.round(11.0), k.t.raised);
        k.t.edge(k.c, r, k.round(11.0));
        k.say(s, rect(r.x + 15.0, r.y, r.w - 26.0, r.h), medium(12.5), k.t.strong);
        k.hot(r, Hit::Other);
    }
    fn paint_films(&self, k: &Kit) -> f32 {
        let (c, t, page) = (k.c, k.t, self.page());
        if self.films.is_empty() {
            if !self.ready { return 0.0; }
            let cl = &cfg().clip;
            let mid = page.y + page.h / 2.0 - 60.0;
            c.glyph("\u{E714}", rect(0.0, mid, self.w, 44.0), 34.0, t.faint);
            c.text("No clips yet", rect(PAD, mid + 52.0, self.w - 2.0 * PAD, 24.0), medium(15.0), t.strong, Align::Center);
            c.text(&format!("Press {} {}, and the last {} are here", cl.key_save, if cl.always { "at any time" } else { "in a game" }, long(cl.seconds)), rect(PAD, mid + 78.0, self.w - 2.0 * PAD, 20.0), text(12.5), t.ash, Align::Center);
            return 0.0;
        }
        let off = page.y - self.scroll.now();
        let (heads, l, tall) = self.lay();
        for (r, s) in &heads { let y = r.y + off; if y < page.bottom() && y + r.h > page.y { k.say(s, rect(r.x, y, r.w, r.h), medium(12.5), t.ash); } }
        for (n, r) in l.iter().enumerate() {
            let r = Rect { y: r.y + off, ..*r };
            if r.y > page.bottom() || r.bottom() < page.y { continue; }
            let f = &self.films[n];
            let pic = rect(r.x, r.y, r.w, r.h - FOOT);
            let over = matches!(self.hover, Some(Hit::Tile(i) | Hit::Edit(i) | Hit::Copy(i) | Hit::Show(i) | Hit::Bin(i)) if i == n);
            c.round(pic, k.round(9.0), t.card);
            let a = format!("view:{:x}:{}", f.at, f.path.display());
            // Windows makes them in this shape
            let px = (pic.w * self.scale).round() as i32;
            if let Some(i) = shell::icon(&a, px) {
                let z = (pic.w / i.w as f32).max(pic.h / i.h as f32);
                let (w, h) = (i.w as f32 * z, i.h as f32 * z);
                if (w - pic.w).abs() < 2.0 && (h - pic.h).abs() < 2.0 { c.image(&i, pic, k.round(9.0), 1.0); } else { c.clipped(pic, || c.image(&i, rect(pic.x + (pic.w - w) / 2.0, pic.y + (pic.h - h) / 2.0, w, h), 0.0, 1.0)); }
            } else if shell::bare(&a, px) { c.glyph("\u{E714}", pic, 24.0, t.faint); }
            if self.sel == Some(n) { c.edge(pic.inset(-2.0), k.round(10.0), t.accent, 2.0); }
            k.hot(r, Hit::Tile(n));
            if let Some(s) = self.lasts.get(&f.path).map(|n| clock(*n)) { let w = width(&s, medium(11.0)).ceil() + 12.0; let b = rect(pic.right() - w - 7.0, pic.bottom() - 25.0, w, 18.0); c.round(b, k.round(5.0), Color(0, 0.68)); c.text(&s, b, medium(11.0), Color(0xFFFFFF, 1.0), Align::Center); }
            if over {
                let mut x = pic.right() - 6.0;
                for (s, h) in [(sign::BIN, Hit::Bin(n)), (sign::FOLDER, Hit::Show(n)), ("\u{E8C8}", Hit::Copy(n)), ("\u{E70F}", Hit::Edit(n))] {
                    x -= 32.0;
                    let b = rect(x, pic.y + 6.0, 29.0, 29.0);
                    let on = k.over(h);
                    c.round(b, k.round(8.0), Color(0, if on { 0.88 } else { 0.62 }));
                    c.glyph(s, b, 13.0 * t.give(on), if on && matches!(h, Hit::Bin(_)) { Color(0xFF6B6E, 1.0) } else { Color(0xFFFFFF, 1.0) });
                    k.hot(b, h);
                }
            }
            k.say(&f.name, rect(r.x + 1.0, pic.bottom() + 5.0, r.w - 2.0, 18.0), medium(12.5), t.strong);
            let says = match self.hover { Some(Hit::Edit(i)) if i == n => "Edit: cut, blur, sound".into(), Some(Hit::Copy(i)) if i == n => "Copy, to paste it into a chat".into(), Some(Hit::Show(i)) if i == n => "Show in the folder".into(), Some(Hit::Bin(i)) if i == n => "Into the Recycle Bin".into(), _ => [f.time.clone(), size_text(f.size)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<String>>().join(", ") };
            k.say(&says, rect(r.x + 1.0, pic.bottom() + 23.0, r.w - 2.0, 16.0), text(11.5), t.ash);
        }
        tall
    }

    fn shape(&self) -> Shape { super::shape(&cfg().clip, self.screen, self.card) }
    fn rows(&self) -> Vec<Part> {
        let (c, s) = (cfg().clip.clone(), self.shape());
        let picks = |l: &[(&str, bool, Hit)]| With::Picks(l.iter().map(|p| (p.0.to_string(), p.1, p.2)).collect());
        let row = |name, about: String, with| Part::Row(Row { name, about, warns: false, with, level: None });
        let mb = |seconds: f64| (s.bits() as f64 / 8.0 + 24_000.0) * seconds / 1e6;
        let need = (mb(c.seconds as f64) + if c.mic > 0 { 0.384 } else { 0.192 } * c.seconds as f64).min(super::most() as f64 / 1e6);
        let device = |l: &[Device], id: &str| if id.is_empty() { "Default device".to_string() } else { l.iter().find(|d| d.id == id).map_or("Not there now".into(), |d| audio::short(&d.name).0) };
        let key = |n: usize, k: &str| (if self.picks == Some(n) { "Press a key".to_string() } else if k.is_empty() { "None".into() } else { k.to_string() }, self.picks == Some(n), Hit::Key(n));
        let taken = |n: usize, s: &str| if self.now.taken[n] { ("Another program has this key already".to_string(), true) } else { (s.to_string(), false) };
        let (a, b) = (taken(0, "Writes the last seconds to the disk. Works in every game"), taken(1, "Starts a recording, and ends it"));
        let folder = super::folder(&c).display().to_string();
        let mut l = vec![
            Part::Head("Replay"),
            row("Keep the last seconds", if c.always { "At any time, also of the desktop".into() } else { "Only while a game is open. Otherwise nothing runs and nothing is kept".into() }, picks(&[("In games", !c.always, Hit::Always(false)), ("Always", c.always, Hit::Always(true))])),
            row("How long", format!("About {need:.0} MB of memory while a game runs"), With::Picks([15, 30, 60, 120, 300].iter().map(|n| (long(*n), c.seconds == *n, Hit::Long(*n))).chain((![15, 30, 60, 120, 300].contains(&c.seconds)).then(|| (long(c.seconds), true, Hit::Long(c.seconds)))).collect())),
            Part::Head("Picture"),
            row("Quality", format!("{}. A minute of a game takes about {:.0} MB", ["Looks like the screen", "Good, and smaller", "Small files"][c.quality.min(2) as usize], mb(60.0)), picks(&[("Best", c.quality == 0, Hit::Quality(0)), ("Good", c.quality == 1, Hit::Quality(1)), ("Small", c.quality >= 2, Hit::Quality(2))])),
            row("Size", format!("{} \u{D7} {}{}", s.w, s.h, if self.card { "" } else { ". This graphics card cannot pack films, so the processor does it, and it stays small" }), picks(&[("As the screen", c.tall == 0, Hit::Tall(0)), ("1080p", c.tall == 1080, Hit::Tall(1080)), ("720p", c.tall == 720, Hit::Tall(720))])),
            row("Pictures a second", "60 is usual for games. 120 takes twice the space".into(), picks(&[("30", c.fps == 30, Hit::Fps(30)), ("60", c.fps == 60, Hit::Fps(60)), ("120", c.fps == 120, Hit::Fps(120))])),
            Part::Head("Sound"),
            Part::Row(Row { name: "What the PC plays", about: "The game, calls and music, as you hear them".into(), warns: false, with: With::Buttons(if c.sound { vec![("On".into(), true, Hit::Sound), (device(&self.outs, &c.speaker), false, Hit::Speaker)] } else { vec![("Off".into(), false, Hit::Sound)] }), level: c.sound.then_some(0) }),
            Part::Row(Row { name: "Microphone", about: ["Not in the clip", "In the same track as the game", "On a second track, so that it can be taken out later"][c.mic.min(2) as usize].into(), warns: false, with: picks(&[("Off", c.mic == 0, Hit::Mic(0)), ("Mixed in", c.mic == 1, Hit::Mic(1)), ("Own track", c.mic >= 2, Hit::Mic(2))]), level: (c.mic > 0).then_some(1) }),
        ];
        if c.mic > 0 { l.push(row("Which microphone", String::new(), With::Buttons(vec![(device(&self.ins, &c.mic_id), false, Hit::MicId)]))); }
        l.extend([
            Part::Head("Keys"),
            Part::Row(Row { name: "Save the last seconds", about: a.0, warns: a.1, with: With::Buttons(vec![key(0, &c.key_save)]), level: None }),
            Part::Row(Row { name: "Record", about: b.0, warns: b.1, with: With::Buttons(vec![key(1, &c.key_film)]), level: None }),
            Part::Head("Folder"),
            row("Clips are saved here", folder, With::Buttons(vec![("Change".into(), false, Hit::Change), ("Open".into(), false, Hit::Folder)])),
        ]);
        if let Some(o) = &self.obs { l.extend([Part::Head("OBS"), row("Use the settings of OBS", obs::says(o), With::Buttons(vec![("Take over".into(), false, Hit::Obs)]))]); }
        l
    }
    fn paint_set(&self, k: &Kit) -> f32 {
        let (c, t, page) = (k.c, k.t, self.page());
        let wide = (self.w - 2.0 * PAD).min(860.0);
        let left = (self.w - wide) / 2.0;
        let (from, mut y) = (page.y - self.scroll.now(), page.y - self.scroll.now());
        for p in self.rows() {
            let r = match p { Part::Head(s) => { k.say(s, rect(left, y + 6.0, wide, 26.0), medium(12.5), t.ash); y += 36.0; continue; } Part::Row(r) => r };
            let need = match &r.with { With::Picks(l) => Kit::picks_wide(l), With::Buttons(l) => l.iter().map(|b| Kit::wide("", &short(&b.0), "") + 8.0).sum::<f32>() - 8.0 };
            // On a narrow window the choice goes below the text
            let low = need > wide * 0.56;
            let h = if low { 98.0 } else { 58.0 };
            let card = rect(left, y, wide, h);
            if card.bottom() > page.y && card.y < page.bottom() {
                c.round(card, k.round(11.0), t.card);
                let (cy, right) = if low { (y + 54.0, left + wide - 14.0) } else { (y + (h - 32.0) / 2.0, left + wide - 14.0) };
                let room = if low { wide - 28.0 } else { wide - need - 42.0 };
                let ty = if r.about.is_empty() { y + 19.0 } else { y + 11.0 };
                k.say(r.name, rect(left + 14.0, ty, room, 19.0), medium(13.0), t.strong);
                k.say(&r.about, rect(left + 14.0, y + 30.0, room, 18.0), text(12.0), if r.warns { t.warn } else { t.ash });
                if let Some(n) = r.level && self.now.runs { let b = rect(left + 14.0, y + 50.0, room.min(150.0), 3.0); c.round(b, 1.5, t.raised); let v = self.loud[n]; if v > 0.01 { c.round(rect(b.x, b.y, (b.w * v).max(3.0), 3.0), 1.5, if v > 0.92 { t.bad } else { t.good }); } }
                match r.with {
                    With::Picks(l) => { k.picks(right, cy, if low { room } else { need }, &l); }
                    With::Buttons(l) => { let mut x = right; for (s, main, h) in l { x = k.button("", &short(&s), "", x, cy, main, h) - 8.0; } }
                }
            }
            y += h + 6.0;
        }
        y + 14.0 - from
    }

    fn path(&self, n: usize) -> Option<PathBuf> { self.films.get(n).map(|f| f.path.clone()) }
    fn act(&mut self, h: Hit) {
        if !matches!(h, Hit::Key(_)) { self.pick(None); }
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Page(p) => { (self.set, self.sel, self.hover) = (p, None, None); self.scroll.jump(0.0); if p { self.devices(); } self.beat(); }
            Hit::Replay => self.set(|c| c.replay ^= true),
            Hit::Save => win::post(self.hub, super::DO, SAVE, 0), Hit::Record => win::post(self.hub, super::DO, RECORDS, 0),
            Hit::Tile(n) => if let Some(p) = self.path(n) { self.sel = Some(n); sys::ourselves(&format!("--view \"{}\"", p.display())); },
            Hit::Edit(n) => if let Some(p) = self.path(n) { sys::ourselves(&format!("--view \"{}\" edit", p.display())); },
            Hit::Copy(n) => if let Some(p) = self.path(n) { let ok = ops::put(self.me, &[p], false); return self.say(if ok { "Copied. Paste it into a chat with Ctrl + V" } else { "Another program holds the clipboard" }); },
            Hit::Show(n) => if let Some(p) = self.path(n) && !crate::DRY { shell::show_in_folder(&p.display().to_string()); },
            Hit::Bin(n) => return self.bin(n),
            Hit::Always(v) => self.set(|c| c.always = v), Hit::Long(n) => self.set(|c| c.seconds = n), Hit::Quality(n) => self.set(|c| c.quality = n), Hit::Tall(n) => self.set(|c| c.tall = n), Hit::Fps(n) => self.set(|c| c.fps = n),
            Hit::Sound => self.set(|c| c.sound ^= true), Hit::Mic(n) => self.set(|c| c.mic = n),
            Hit::Speaker => return self.choose(false), Hit::MicId => return self.choose(true),
            Hit::Key(n) => { let on = self.picks != Some(n); self.pick(on.then_some(n)); }
            Hit::Folder => { let d = super::folder(&cfg().clip); let _ = std::fs::create_dir_all(&d); if !crate::DRY { sys::ourselves(&format!("--files \"{}\"", d.display())); } }
            Hit::Change => self.change(),
            Hit::Obs => if let Some(o) = self.obs.clone() { self.devices(); let (a, b) = (self.outs.clone(), self.ins.clone()); self.set(|c| obs::take(c, &o, &a, &b)); self.read(); return self.say("Taken over from OBS"); },
            Hit::Bar | Hit::Other => {}
        }
        self.paint();
    }
    fn bin(&mut self, n: usize) {
        let Some(p) = self.path(n) else { return };
        if let Some(e) = ops::run(&ops::Job::Delete(vec![p], false), self.me).error { return self.say(e); }
        self.films.remove(n);
        self.sel = self.sel.filter(|_| !self.films.is_empty()).map(|s| s.min(self.films.len() - 1));
        self.hover = None;
        self.say("It is in the Recycle Bin");
    }
    fn choose(&mut self, input: bool) {
        self.devices();
        let c = cfg();
        let (l, now) = if input { (&self.ins, c.clip.mic_id.clone()) } else { (&self.outs, c.clip.speaker.clone()) };
        let me = self.me.0 as isize;
        let one = |id: String, name: String| item(if id == now { sign::CHECK } else { "" }, name, move || with(HWND(me as _), |v| { v.set(|c| if input { c.mic_id = id } else { c.speaker = id }); v.paint(); }));
        let mut items = vec![one(String::new(), "Default device, also when it changes".into()), menu::line()];
        items.extend(l.iter().map(|d| one(d.id.clone(), d.name.clone())));
        menu::show(items, win::pointer(), false);
    }
    fn change(&self) {
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let pick = || -> windows::core::Result<PathBuf> {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
                d.Show(Some(HWND(me as _)))?;
                let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                Ok(s.into())
            };
            if let Ok(p) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new(p)) as usize, 0); }
            CoUninitialize();
        });
    }
    /// While a key is chosen, the ones that work everywhere are let go
    fn pick(&mut self, n: Option<usize>) { if n == self.picks { return; } self.picks = n; WAITS.set(n.is_some()); win::post(self.hub, shell::RELOAD, 0, 0); }
    fn chosen(&mut self, n: usize, vk: VIRTUAL_KEY) {
        match vk {
            VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN => return,
            VK_ESCAPE => { self.pick(None); return self.paint(); }
            VK_BACK => { self.pick(None); self.set(|c| if n == 0 { c.key_save.clear() } else { c.key_film.clear() }); return self.say("Without a key now"); }
            _ => {}
        }
        let k = Key::pressed(vk);
        let c = cfg();
        if k.text().is_empty() { return self.say("This key does not work here"); }
        if !k.may() { return self.say("You write with this key. Hold Ctrl or Alt as well"); }
        if Key::parse(if n == 0 { &c.clip.key_film } else { &c.clip.key_save }) == Some(k) { return self.say("The other one has this key already"); }
        self.pick(None);
        self.set(|c| if n == 0 { c.key_save = k.text() } else { c.key_film = k.text() });
        self.paint();
    }
    fn key(&mut self, vk: VIRTUAL_KEY) -> bool {
        if let Some(n) = self.picks { self.chosen(n, vk); return true; }
        let ctrl = win::held(VK_CONTROL);
        match vk {
            VK_TAB if ctrl => self.act(Hit::Page(!self.set)), VK_W if ctrl => self.act(Hit::Close), VK_F5 => self.read(),
            VK_ESCAPE if self.set => self.act(Hit::Page(false)),
            VK_NEXT => { let h = self.page().h; self.scroll_to(self.scroll.to + h, 160.0); } VK_PRIOR => { let h = self.page().h; self.scroll_to(self.scroll.to - h, 160.0); }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !self.set && !self.films.is_empty() => self.go(vk),
            VK_UP | VK_DOWN => self.scroll_to(self.scroll.to + if vk == VK_DOWN { 60.0 } else { -60.0 }, 120.0),
            VK_RETURN => if let Some(n) = self.sel { self.act(Hit::Tile(n)); }, VK_E if ctrl => if let Some(n) = self.sel { self.act(Hit::Edit(n)); },
            VK_C if ctrl => if let Some(n) = self.sel { self.act(Hit::Copy(n)); }, VK_DELETE => if let Some(n) = self.sel { self.act(Hit::Bin(n)); },
            _ => return false,
        }
        true
    }
    fn go(&mut self, vk: VIRTUAL_KEY) {
        let l = self.lay().1;
        let n = match self.sel {
            None => 0,
            Some(n) if vk == VK_LEFT => n.saturating_sub(1), Some(n) if vk == VK_RIGHT => (n + 1).min(l.len() - 1),
            // The nearest one in the next line
            Some(n) => { let r = l[n]; let down = vk == VK_DOWN; let y = l.iter().map(|o| o.y).filter(|y| if down { *y > r.y } else { *y < r.y }).fold(None, |a: Option<f32>, y| Some(a.map_or(y, |a| if down { a.min(y) } else { a.max(y) }))); y.and_then(|y| (0..l.len()).filter(|i| l[*i].y == y).min_by(|a, b| (l[*a].x - r.x).abs().total_cmp(&(l[*b].x - r.x).abs()))).unwrap_or(n) }
        };
        self.sel = Some(n);
        let (r, h) = (l[n], self.page().h);
        if r.y - HEAD < self.scroll.to { self.scroll_to(r.y - HEAD, 140.0); } else if r.bottom() > self.scroll.to + h { self.scroll_to(r.bottom() - h + 10.0, 140.0); }
        self.paint();
    }
    fn menu(&mut self, n: usize) {
        self.sel = Some(n);
        let me = self.me.0 as isize;
        let one = |s, name: &str, h: Hit| item(s, name, move || with(HWND(me as _), |v| v.act(h)));
        menu::show(vec![one(sign::PLAY, "Play", Hit::Tile(n)), one("\u{E70F}", "Edit", Hit::Edit(n)), one("\u{E8C8}", "Copy", Hit::Copy(n)), one(sign::FOLDER, "Show in the folder", Hit::Show(n)), menu::line(), menu::Item { bad: true, ..one(sign::BIN, "Delete", Hit::Bin(n)) }], win::pointer(), false);
        self.paint();
    }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
}
/// Names of devices and folders can be long
fn short(s: &str) -> String { if s.chars().count() > 30 { s.chars().take(28).collect::<String>().trim_end().to_string() + "\u{2026}" } else { s.into() } }

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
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
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => {
                let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max);
                if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { if w.0 as u32 == SIZE_MINIMIZED { shell::forget_all(); crate::trim(); } else { self.resize(); self.paint(); } self.beat(); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (480.0 * self.scale) as i32, y: (360.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if self.active { if self.ready { self.read(); } } else { self.pick(None); } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            FOUND => {
                let l = *unsafe { Box::from_raw(w.0 as *mut Vec<Film>) };
                let (same, was) = (self.ready && l == self.films, self.sel.and_then(|n| self.path(n)));
                (self.films, self.ready) = (l, true);
                self.sel = was.and_then(|p| self.films.iter().position(|f| f.path == p));
                if !same { self.paint(); }
            }
            LASTS => { let l = *unsafe { Box::from_raw(w.0 as *mut Vec<(PathBuf, u32)>) }; self.lasts.extend(l); self.paint(); }
            CHOSE => { let p = *unsafe { Box::from_raw(w.0 as *mut PathBuf) }; self.set(|c| c.folder = p.display().to_string()); self.read(); self.paint(); }
            NEWS => {
                let was = std::mem::replace(&mut self.now, state());
                if w.0 == 1 { self.read(); }
                if (was.runs, was.film) != (self.now.runs, self.now.film) { self.beat(); }
                self.paint();
            }
            WM_TIMER => match w.0 {
                TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); }
                BEAT => { for (n, l) in self.loud.iter_mut().enumerate() { *l = sound::loud(n).sqrt().max(*l * 0.82); } self.paint(); }
                _ => return None,
            },
            WM_MOUSEMOVE => {
                if let Some(off) = self.drag { let r = self.page(); let h = (r.h * r.h / self.tall).max(28.0); let y = ((at.1 - off - r.y) / (r.h - h).max(1.0) * self.most()).clamp(0.0, self.most()); self.scroll.jump(y); self.paint(); return DONE; }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if self.hit(at) == Some(Hit::Bar) { let r = self.page(); let h = (r.h * r.h / self.tall).max(28.0); self.drag = Some(at.1 - r.y - (r.h - h) * self.scroll.now() / self.most().max(1.0)); unsafe { SetCapture(self.me); } } else if self.hit(at).is_none() { self.sel = None; self.pick(None); }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if self.drag.take().is_some() { self.paint(); return DONE; }
                if let Some(h) = self.hit(at) { self.act(h); }
            }
            WM_RBUTTONUP => if let Some(Hit::Tile(n) | Hit::Edit(n) | Hit::Copy(n) | Hit::Show(n) | Hit::Bin(n)) = self.hit(at) { self.menu(n); },
            WM_MOUSEWHEEL => { let y = self.scroll.to - win::wheel(w) * 90.0; self.scroll_to(y, 140.0); }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            WM_CLOSE => { self.pick(None); if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|c| c.size = Some(s)); } return None; }
            // The process stays while something is kept or recorded
            WM_DESTROY => { shell::forget_all(); sh(|s| s.hub = HWND::default()); win::post(self.hub, WM_TIMER, super::LOOK, 0); self.surface.free(); crate::trim(); }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { win::hand(!matches!(self.hit(win::spot(l, self.scale)), None | Some(Hit::Bar | Hit::Other))) }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn clip(c: Clip) { let mut n = (*cfg()).clone(); n.clip = c; config::wear(n); }
    /// Names, sizes and lengths of all kinds, on three days
    fn some(v: &mut Window, pictures: bool) {
        let names = ["VALORANT 2026-12-30 02.28.42", "VALORANT recording 2026-12-30 01.46.43", "Rocket League 2026-12-30 00.12.09", "Screen 2026-12-29 23.01.55", monkey::ODD[8], monkey::ODD[3], monkey::ODD[4], "a", "Cyberpunk 2077 2026-12-28 20.10.00"];
        v.films = names.iter().enumerate().map(|(n, s)| Film { path: format!(r"C:\clips\{n}.mp4").into(), name: s.to_string(), size: [294_000_000, 5_600_000_000, 88_000_000][n % 3], at: 9 - n as u64, day: ["Today", "Today", "Today", "Yesterday", "Yesterday", "Yesterday", "Yesterday", "Yesterday", "28 Dec 2026"][n].into(), time: format!("{:02}:{:02}", 23 - n, n * 7 % 60) }).collect();
        v.lasts = v.films.iter().enumerate().map(|(n, f)| (f.path.clone(), [30, 4215, 61][n % 3])).collect();
        v.ready = true;
        if pictures { v.paint(); let l = v.lay().1; let px = (l[0].w * v.scale).round() as i32; for (n, f) in v.films.iter().enumerate() { let p = crate::ui::wall::paint(["planet", "peaks", "dunes", "smoke"][n % 4], px as u32, px as u32 * 9 / 16, n as u32 * 7 + 3, crate::ui::wall::Inks { light: [0xFFB27A, 0x9CC2FF, 0xFFC98A, 0xFFA9C4][n % 4], white: false }); shell::icon_given(&format!("view:{:x}:{}", f.at, f.path.display()), px, p); } }
    }
    fn states() -> Vec<(&'static str, Clip, Now)> {
        let c = Clip::default();
        let now = Now { runs: true, game: "VALORANT".into(), kept: 30, bytes: 170_000_000, ..Default::default() };
        vec![
            ("off", c.clone(), Now::default()),
            ("waits", Clip { replay: true, ..c.clone() }, Now::default()),
            ("runs", Clip { replay: true, mic: 1, key_film: "Ctrl + Alt + Shift + Page Down".into(), seconds: 75, folder: format!(r"D:\{}", "Videos\\".repeat(20)), ..c.clone() }, Now { film: std::time::Instant::now().checked_sub(std::time::Duration::from_secs(3725)), ..now.clone() }),
            ("wrong", Clip { replay: true, mic: 2, always: true, key_save: String::new(), ..c }, Now { wrong: monkey::ODD[9].into(), taken: [true; 2], ..now }),
        ]
    }
    #[test]
    fn nothing_overlaps() {
        monkey::apart("clipwindow");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for (name, c, now) in states() {
                clip(c);
                let h = made(HWND::default(), false, 1.0).unwrap();
                monkey::pump(30);
                for (w, hh) in [(480, 360), (700, 520), (940, 640), (1900, 1000)] {
                    unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
                    for set in [false, true] {
                        with(h, |v| {
                            (v.set, v.now, v.loud, v.obs) = (set, now.clone(), [0.7, 0.95], Some(obs::Obs { save: Key::parse("F8"), seconds: Some(60), quality: Some(0), fps: Some(60), mic: Some(String::new()), folder: Some(r"D:\Videos\Recordings".into()), ..Default::default() }));
                            if name != "off" { some(v, false); } else { (v.films, v.ready) = (vec![], true); }
                            for (at, hover) in [(0.0, None), (0.0, Some(Hit::Copy(1))), (1e6, None)] {
                                v.hover = hover;
                                v.paint();
                                v.scroll.jump(f32::min(at, v.most()));
                                let l = monkey::smudges(|| v.paint());
                                wrong.extend(l.into_iter().map(|s| format!("{name} {w} {set} {at}: {s}")));
                                wrong.extend(monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Tile(_), Hit::Edit(_) | Hit::Copy(_) | Hit::Show(_) | Hit::Bin(_)))).into_iter().map(|s| format!("{name} {w} {set}: {s}")));
                                for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 { wrong.push(format!("{name} {w} {set}: {x:?} is outside")); } }
                            }
                        });
                    }
                }
                win::close(h);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    fn keys_are_chosen() {
        monkey::apart("clipkeys");
        monkey::furnish(true, "dark");
        clip(Clip::default());
        let h = made(HWND::default(), true, 1.0).unwrap();
        with(h, |v| {
            v.act(Hit::Key(0));
            assert!(waits() && v.picks == Some(0));
            v.chosen(0, VK_SHIFT);
            v.chosen(0, VK_K);
            assert!(waits() && cfg().clip.key_save == "F8" && v.toast.as_ref().is_some_and(|t| t.contains("Ctrl")), "a letter alone");
            v.chosen(0, VK_F6);
            assert!(!waits() && cfg().clip.key_save == "F6");
            v.act(Hit::Key(1));
            v.chosen(1, VK_F6);
            assert!(waits() && cfg().clip.key_film == "Alt + F9", "taken by the other one");
            v.chosen(1, VK_ESCAPE);
            assert!(!waits() && cfg().clip.key_film == "Alt + F9");
            v.act(Hit::Key(1));
            v.chosen(1, VK_BACK);
            assert_eq!(cfg().clip.key_film, "");
            v.act(Hit::Key(1));
            v.act(Hit::Page(false));
            assert!(!waits(), "something else was pressed");
        });
        win::close(h);
    }
    #[test]
    fn finds_films_and_deletes_them() {
        monkey::apart("clipfilms");
        monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("antibloat-clipfilms-{}", std::process::id()));
        std::fs::create_dir_all(d.join("folder.mp4")).unwrap();
        for (n, f) in ["old.mp4", "new.MKV", "half.part", "no.txt"].into_iter().enumerate() { std::fs::write(d.join(f), vec![0; 100 * (n + 1)]).unwrap(); std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(500 - n as u64 * 100)).unwrap(); }
        assert_eq!(films(&d).iter().map(|f| (f.name.as_str(), f.size)).collect::<Vec<_>>(), [("new", 200), ("old", 100)]);
        assert!(films(&d.join("not there")).is_empty());
        clip(Clip { folder: d.display().to_string(), ..Clip::default() });
        let h = made(HWND::default(), false, 1.0).unwrap();
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < 5 { monkey::pump(20); let mut n = 0; with(h, |v| n = v.films.len()); if n == 2 { break; } }
        with(h, |v| {
            v.go(VK_DOWN); v.go(VK_RIGHT); v.go(VK_RIGHT);
            assert_eq!(v.sel, Some(1));
            v.go(VK_LEFT);
            v.act(Hit::Bin(0));
            assert!(v.films.len() == 1 && !d.join("new.MKV").exists() && d.join("old.mp4").exists() && v.sel == Some(0), "{:?}", v.toast);
            v.act(Hit::Bin(7));
        });
        assert_eq!((clock(9), clock(75), clock(4215)), ("0:09".into(), "1:15".into(), "1:10:15".into()));
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn window_holds() {
        monkey::apart("cliphold");
        for (seed, (theme, w, hh)) in [("dark", 940, 640), ("light", 480, 360), ("dark", 1900, 1000)].into_iter().enumerate() {
            monkey::furnish(true, theme);
            clip(states()[2].1.clone());
            let h = made(HWND::default(), seed == 1, 1.0).unwrap();
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            for round in 0..12 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } with(h, |v| { some(v, false); v.now = states()[2].2.clone(); }); monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 5, 60); }
            if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
            WAITS.set(false);
        }
    }
    /// Pictures for a look and for the readme
    #[test]
    #[ignore = "only draws"]
    fn look() {
        monkey::apart("cliplook");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            shell::icon_now("own:clip", 27);
            shell::icon_now("own:clip", 18);
            for (name, c, now) in states() {
                clip(if name == "runs" { Clip { key_film: "Alt + F9".into(), seconds: 30, folder: r"D:\Videos\Clips".into(), replay: true, mic: 1, ..Clip::default() } } else { c });
                let h = made(HWND::default(), false, 1.0).unwrap();
                monkey::pump(60);
                for set in [false, true] { with(h, |v| {
                    (v.set, v.now, v.loud, v.hover) = (set, now.clone(), [0.6, 0.3], (!set).then_some(Hit::Copy(1)));
                    if name != "off" { some(v, true); v.films.retain(|f| f.name.contains("202")); } else { (v.films, v.ready) = (vec![], true); }
                    v.paint();
                    v.surface.save(&format!("clip-{name}-{}-{theme}.bmp", if set { "set" } else { "films" }));
                }); }
                win::close(h);
            }
        }
        monkey::furnish(true, "dark");
        clip(Clip { replay: true, mic: 1, ..Clip::default() });
        let h = made(HWND::default(), false, 1.0).unwrap();
        monkey::pump(60);
        with(h, |v| {
            unsafe { let _ = SetWindowPos(v.me, None, 0, 0, 800, 560, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            v.resize();
            v.now = Now { runs: true, game: "Far Planet".into(), kept: 30, ..Default::default() };
            let l = [("Far Planet", "21.48.10", "planet", 0xFFB27A, 30, 171), ("Far Planet", "21.31.52", "saturn", 0xFFE2B8, 31, 182), ("Hill Climb", "19.02.33", "peaks", 0x9CC2FF, 30, 164), ("Dune Runner recording", "23.10.05", "dunes", 0xFFC98A, 1564, 7200), ("Dune Runner", "22.57.41", "hole", 0xFFFFFF, 30, 158), ("Night Shift", "20.15.27", "smoke", 0xFFA9C4, 32, 143)];
            v.films = l.iter().enumerate().map(|(n, x)| Film { path: format!(r"C:\clips\{n}.mp4").into(), name: format!("{} 2026-12-{} {}", x.0, if n < 3 { 28 } else { 27 }, x.1), size: x.5 << 20, at: 99 - n as u64, day: if n < 3 { "Today" } else { "Yesterday" }.into(), time: x.1[..5].replace('.', ":") }).collect();
            v.lasts = v.films.iter().zip(l).map(|(f, x)| (f.path.clone(), x.4)).collect();
            v.ready = true;
            shell::icon_now("own:clip", 18);
            let px = (v.lay().1[0].w * v.scale).round() as i32;
            for (n, f) in v.films.iter().enumerate() { let p = crate::ui::wall::paint(l[n].2, px as u32, px as u32 * 9 / 16, n as u32 * 7 + 3, crate::ui::wall::Inks { light: l[n].3, white: false }); shell::icon_given(&format!("view:{:x}:{}", f.at, f.path.display()), px, p); }
            v.hover = Some(Hit::Tile(1));
            v.paint();
            v.surface.save("readme-bloatclip.bmp");
        });
        win::close(h);
    }
}
