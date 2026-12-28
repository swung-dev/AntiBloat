//! Top bar. Only repainted when its state changes.
use super::{PANEL, REDRAW, RELOAD, SOUND, live, media, menu, sh, tray};
use crate::{config::cfg, sys::{self, audio, desktops, media::Do, mullvad, stats::Net, weather::{self, Sky}}, ui::{Glide, draw::*, ground, sign, skin, theme, win::{self, DONE, Screen, View}}};
use std::{rc::Rc, time::Instant};
use windows::{
    Win32::{Foundation::*, Globalization::*, UI::{Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, Shell::*, WindowsAndMessaging::*}},
    core::w,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Start, /** Of the menu */ Word(usize), Desk(usize), Track, Seek, Back, Play, Next, Stats, Arrow, Tray(usize), Net, Sound, Battery, Clock, Shield, Vpn, Live, Uses, Awake, Shelf, Weather, Own, /** App and window index */ App(usize, usize), /** Overflow menu */ More }
/// Menu in the bar, as at the top of a Mac
const WORDS: [&str; 4] = ["Files", "Search", "Windows", "Settings"];
const DOCKED: u32 = win::APP + 50;
const HIDE: usize = 1;

/// A bar item on its way to its place
struct Ride { x: Glide, fall: Glide, seen: bool }
#[derive(Default)]
struct Rides { list: std::collections::HashMap<String, Ride>, /** Nothing was drawn yet */ first: bool }
impl Rides {
    fn begin(&mut self) { self.first = self.list.is_empty(); for r in self.list.values_mut() { r.seen = false; } }
    /// Offset and opacity. New items drop in from above, others slide to their new place.
    fn at(&mut self, key: String, x: f32) -> (f32, f32) {
        let first = self.first;
        let r = self.list.entry(key).or_insert_with(|| { let mut fall = Glide::at(if first { 1.0 } else { 0.0 }); fall.slide(1.0, 460.0); Ride { x: Glide::at(x), fall, seen: true } });
        r.seen = true;
        // Numbers of different width shouldn't make the bar tremble
        if (r.x.to - x).abs() < 3.0 { if !r.x.moving() { r.x.jump(x); } } else { r.x.slide(x, 420.0); }
        (r.x.now() - r.x.to, r.fall.now())
    }
    fn end(&mut self) { self.list.retain(|_, r| r.seen); }
    fn moving(&self) -> bool { self.list.values().any(|r| r.x.moving() || r.fall.moving()) }
}

struct Bar { rides: Rides, me: HWND, screen: Screen, /** May be below other app bars */ place: RECT, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, pressed: Option<Hit>, shown: String, dot: Glide, unfolded: bool, seek: Option<f32>, covered: bool, wheel_at: Option<Instant>, level: [f32; 6], top: f32, bars: Rect, /** Heights currently on the screen */ steps: [i32; 6], /** Background below the bars, if it isn't a solid colour */ under: Surface, /** Pre-rendered bars and their colours */ strip: Surface, look: (i32, u32, u32, u32, u32), /** Registered as an app bar */ kept: bool, /** Trigger window for auto-hide */ edge: HWND, /** Revealed by the pointer */ near: bool, slide: Glide, /** Apps in the bar */ apps: Option<Box<super::dock::Dock>> }

pub fn time_text(seconds: bool) -> String {
    let c = cfg();
    let f = match c.get("clock24") { "24" => Some(if seconds { w!("HH:mm:ss") } else { w!("HH:mm") }), "12" => Some(if seconds { w!("h:mm:ss tt") } else { w!("h:mm tt") }), _ => None };
    let mut b = [0u16; 40];
    let n = unsafe { match f { Some(f) => GetTimeFormatEx(None, TIME_FORMAT_FLAGS(0), None, f, Some(&mut b)), None => GetTimeFormatEx(None, if seconds { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS }, None, None, Some(&mut b)) } };
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}
pub fn date_text(form: windows::core::PCWSTR) -> String {
    let mut b = [0u16; 80];
    let n = unsafe { GetDateFormatEx(None, ENUM_DATE_FORMATS_FLAGS(0), None, form, Some(&mut b), None) };
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}
/// Current lyric line
fn sung() -> Option<String> { if !cfg().on("bar_lyrics") { return None; } super::words_now().map(|w| w.0) }
/// Weather icon. The font has no rain or snow, so they are drawn below the cloud.
pub fn sky(c: &Canvas, r: Rect, s: Sky, night: bool, size: f32, ink: Color) {
    let (x, y, k) = (r.x + r.w / 2.0, r.y + r.h / 2.0, size / 14.0);
    match s {
        Sky::Clear => c.glyph(if night { sign::MOON } else { "\u{E706}" }, r, size, ink),
        Sky::Cloud => c.glyph("\u{E753}", r, size, ink),
        Sky::Some => { let up = Rect { x: r.x + 4.0 * k, y: r.y - 3.5 * k, ..r }; c.glyph(if night { sign::MOON } else { "\u{E706}" }, up, size * 0.72, ink.a(0.75 * ink.1)); c.glyph("\u{E753}", Rect { x: r.x - 2.0 * k, y: r.y + 2.0 * k, ..r }, size * 0.92, ink); }
        Sky::Fog => for n in 0..3 { let w = [9.0, 13.0, 9.0][n] * k; c.round(rect(x - w / 2.0, y + (n as f32 * 4.0 - 4.6) * k, w, 1.3 * k), 0.6 * k, ink); },
        Sky::Storm => { c.glyph("\u{E753}", Rect { y: r.y - 2.5 * k, ..r }, size * 0.95, ink); c.line((x + 1.2 * k, y + 1.6 * k), (x - 1.2 * k, y + 4.8 * k), ink, 1.3 * k); c.line((x - 1.2 * k, y + 4.8 * k), (x + 1.4 * k, y + 4.8 * k), ink, 1.2 * k); c.line((x + 1.4 * k, y + 4.8 * k), (x - 0.8 * k, y + 8.0 * k), ink, 1.3 * k); }
        Sky::Rain | Sky::Snow => {
            c.glyph("\u{E753}", Rect { y: r.y - 2.5 * k, ..r }, size * 0.95, ink);
            for n in 0..3 { let a = x + (n as f32 * 3.6 - 3.4) * k; if s == Sky::Rain { c.line((a, y + 4.4 * k), (a - 1.2 * k, y + 7.4 * k), ink, 1.2 * k); } else { c.round(rect(a - 0.9 * k, y + (5.0 + (n % 2) as f32 * 1.6) * k, 1.9 * k, 1.9 * k), k, ink); } }
        }
    }
}
fn weather_menu(at: POINT, up: bool) {
    let Some(w) = super::weather_now() else { return };
    let f = cfg().get("weather_unit") == "f";
    let say = |s: String| menu::Item { text: s, ..Default::default() };
    let mut l = vec![say(format!("{}, {}, feels like {}", w.place, w.sky.says().to_lowercase(), weather::degrees(w.feels, f))), menu::line()];
    for (n, d) in w.days.iter().enumerate() { let name = match n { 0 => "Today", 1 => "Tomorrow", _ => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][d.week.min(6)] }; l.push(say(format!("{name}: {} to {}, {}", weather::degrees(d.low, f), weather::degrees(d.high, f), d.sky.says().to_lowercase()))); }
    l.extend([menu::line(), menu::item("\u{E72C}", "Ask again", || weather::ask(cfg().get("weather_place"), sh(|s| s.hub), super::WEATHER)), menu::item("\u{E774}", "Data by Open-Meteo.com", || sys::start("https://open-meteo.com", "")), menu::item(sign::GEAR, "Another place", || sys::ourselves("--settings bar"))]);
    menu::show(l, at, up);
}
pub fn percent(v: f32) -> String { format!("{}%", (v * 100.0).round() as i32) }
pub fn sound_sign(v: Option<(f32, bool)>) -> &'static str { match v { None | Some((_, true)) => sign::MUTE, Some((l, _)) => sign::SOUND[if l < 0.01 { 0 } else if l < 0.34 { 1 } else if l < 0.67 { 2 } else { 3 }] } }
pub fn net_sign(n: Option<Net>) -> &'static str { match n { Some(Net::Wifi) => sign::WIFI, Some(Net::None) => sign::OFFLINE, _ => sign::CABLE } }

/// Previews have made-up windows
fn title(h: isize) -> String { if super::postcard::drawing() { sh(|s| s.windows.iter().find(|w| w.h == h).map(|w| w.title.clone())).unwrap_or_default() } else { win::title_of(HWND(h as _)) } }
fn fresh(screen: Screen) -> Bar { Bar { rides: Rides::default(), me: HWND::default(), screen, place: RECT::default(), surface: Surface::default(), hots: vec![], hover: None, pressed: None, shown: String::new(), dot: Glide::at(desktops::now() as f32), unfolded: false, seek: None, covered: false, wheel_at: None, level: [0.0; 6], top: 0.02, bars: Rect::default(), steps: [-1; 6], under: Surface::default(), strip: Surface::default(), look: Default::default(), kept: false, edge: HWND::default(), near: false, slide: Glide::at(1.0), apps: None } }
#[cfg(test)]
pub fn open(screen: Screen) -> windows::core::Result<HWND> { begin(screen, false) }
/// Slides in
pub fn come(screen: Screen) -> windows::core::Result<HWND> { begin(screen, true) }
fn begin(screen: Screen, slides: bool) -> windows::core::Result<HWND> {
    let b = fresh(screen);
    let (h, v) = win::open(b, win::floating("AntiBloat.Bar"))?;
    let mut b = v.borrow_mut();
    b.me = h;
    b.settle();
    b.covered = b.away();
    if slides && !b.covered { b.slide.jump(0.0); b.slide.slide(1.0, 700.0); win::animate(h); }
    b.paint();
    if !b.covered { unsafe { let _ = ShowWindow(h, SW_SHOWNA); } }
    Ok(h)
}

/// For previews, without a window
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut b = fresh(screen);
    let h = (b.high() * screen.scale).round() as i32;
    b.place = if b.low() { RECT { top: screen.all.bottom - h, ..screen.all } } else { RECT { bottom: screen.all.top + h, ..screen.all } };
    b.surface.size(screen.all.right - screen.all.left, h);
    b.level = [0.5, 0.9, 0.7, 1.0, 0.6, 0.8];
    b.seat();
    if let Some(d) = &b.apps { super::postcard::icons_now(&d.list.iter().map(|e| super::dock::address(&e.id)).collect::<Vec<_>>(), ((b.high() * 0.52).clamp(16.0, 24.0).round() * screen.scale).round() as i32); }
    b.paint();
    let at = POINT { x: b.place.left, y: b.place.top };
    Some((b.surface, at))
}

impl Bar {
    fn data(&self) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.me, ..Default::default() } }
    fn high(&self) -> f32 { cfg().num("bar_height") }
    fn low(&self) -> bool { cfg().get("bar_edge") == "bottom" }
    /// Hidden by a full screen app or by auto-hide
    fn away(&self) -> bool { super::taken(&self.screen) || cfg().get("bar_hide") == "auto" && !self.near }
    /// Pointer over it, or a popup is open
    fn busy(&self) -> bool {
        let (p, r) = (win::pointer(), self.place);
        let on = p.x >= r.left && p.x < r.right && if self.low() { p.y >= r.top - 6 } else { p.y <= r.bottom + 6 } && p.y >= self.screen.all.top && p.y < self.screen.all.bottom;
        on || menu::is_open() || win::visible(sh(|s| s.panel)) || super::vpn::is_open() || self.seek.is_some() || !super::hang::gaps(&self.screen).is_empty()
    }
    /// Registers as an app bar, so maximised windows leave room
    fn settle(&mut self) {
        let h = (self.high() * self.screen.scale).round() as i32;
        let low = self.low();
        let at = |a: RECT| if low { RECT { top: a.bottom - h, ..a } } else { RECT { bottom: a.top + h, ..a } };
        let hides = cfg().get("bar_hide") == "auto";
        if self.kept == hides {
            let mut d = self.data();
            if hides { tray::ask(ABM_REMOVE, &mut d); } else { d.uCallbackMessage = DOCKED; tray::ask(ABM_NEW, &mut d); }
            self.kept = !hides;
        }
        win::close(std::mem::take(&mut self.edge));
        if hides { self.edge = super::dock::strip(&self.screen, !low, Some(self.me)).unwrap_or_default(); }
        let rc = if hides { at(self.screen.all) } else {
            let mut d = self.data();
            d.uEdge = if low { ABE_BOTTOM } else { ABE_TOP };
            d.rc = at(self.screen.all);
            tray::ask(ABM_QUERYPOS, &mut d);
            d.rc = at(d.rc);
            // Setting the same position again would relayout all windows
            if d.rc == self.place && self.surface.h == h { return; }
            tray::ask(ABM_SETPOS, &mut d);
            d.rc
        };
        self.place = rc;
        self.surface.size(rc.right - rc.left, h);
        win::place(self.me, rc, HWND_TOPMOST, SET_WINDOW_POS_FLAGS(0));
    }
    /// Hides during full screen. The reserved space stays, so no window moves.
    fn cover(&mut self, now: bool) {
        if now == self.covered { return; }
        (self.covered, self.hover) = (now, None);
        // It always slides in, but full screen hides it at once
        let glides = !now || !super::taken(&self.screen);
        if now { if glides { self.slide.slide(0.0, 320.0); win::animate(self.me); } else { win::hide(self.me); } return; }
        if !win::visible(self.me) { self.slide.jump(0.0); }
        self.slide.slide(1.0, 460.0);
        self.shown.clear();
        self.update();
        unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); }
        win::place(self.me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE);
        win::animate(self.me);
    }
    fn put(&self) {
        let off = ((1.0 - self.slide.now()) * (self.surface.h + 1) as f32) as i32;
        self.surface.show(self.me, self.place.left, self.place.top + if self.low() { off } else { -off }, 1.0);
    }
    /// Everything visible as one string, repaint only if it differs
    fn state(&self) -> String {
        let c = cfg();
        let song = sh(|s| s.song.clone());
        let line = if song.length > 1.0 { (song.position() / song.length * 110.0 * self.screen.scale as f64) as i32 } else { -1 };
        let s = sh(|s| format!("{}{}{:?}{:?}{:?}{:?}{}{}", percent(s.load.cpu), percent(s.load.ram), s.load.gpu.map(percent), s.net, s.battery, s.volume.map(|v| ((v.0 * 100.0) as i32, v.1)), s.returned, s.cover.as_ref().map_or(0, |c| Rc::as_ptr(c) as usize)));
        let tray = if c.get("bar_tray") != "off" { let l = tray::list(); sh(|s| l.iter().map(|n| s.tray[*n].image.as_ref().map_or(0, |i| Rc::as_ptr(i) as usize).to_string()).collect::<String>()) } else { String::new() };
        let apps = self.apps.as_ref().map(|d| { let front = sh(|s| s.front); d.list.iter().map(|e| format!("{}{:?}{}", e.id, e.windows.iter().map(|w| (*w == front, win::title_of(HWND(*w as _)))).collect::<Vec<_>>(), super::icon(&super::dock::address(&e.id), ((self.high() * 0.52).clamp(16.0, 24.0).round() * self.screen.scale).round() as i32).is_some())).collect::<String>() });
        let spot = if c.on("live") { live::now().map(|n| format!("{}{}{:?}", n.sign, n.text, n.part.map(|p| (p * 62.0 * self.screen.scale) as i32))) } else { None };
        let uses = sh(|s| s.uses.iter().map(|u| u.kind).collect::<Vec<_>>());
        let vpn = if c.on("mullvad") && c.on("mullvad_bar") { mullvad::now().map(|v| format!("{:?}{}", v.stand, v.city)) } else { None };
        let more = format!("{:?}{:?}{}", sung(), if c.on("weather") { super::weather_now().map(|w| (w.now as i32, w.sky, w.night)) } else { None }, super::own_now());
        let title = if c.on("bar_title") { win::title_of(HWND(sh(|s| s.front) as _)) } else { String::new() };
        format!("{}{}|{}/{}|{}{}{}{line}|{s}|{tray}|{vpn:?}|{apps:?}|{spot:?}{uses:?}{}|{title}|{more}|{:?}{}", time_text(false), date_text(w!("ddd d MMM")), desktops::now(), desktops::places(), song.title, song.artist, song.playing, super::timers::is_awake() as usize * 1000 + super::shelf::count(), self.hover, self.unfolded) + &format!("{:?}", super::hang::gaps(&self.screen))
    }
    fn paint(&mut self) {
        let (mut t, c, sc, h) = (theme().for_bar(), cfg(), self.screen.scale, self.high());
        let low = self.low();
        let clear = ground::material() == ground::Material::Clear;
        if clear && let Some(b) = ground::bright_at(self.place) { t = t.on_wall(b); }
        let wide = self.surface.w as f32 / sc;
        let mid = h / 2.0;
        let mut hots: Vec<(Rect, Hit)> = vec![];
        let hover = self.hover;
        let (dot, seek, unfolded, level) = (self.dot.now(), self.seek, self.unfolded, self.level);
        let mut bars = Rect::default();
        self.surface.at.set(Some(POINT { x: self.place.left, y: self.place.top }));
        let flat = ground::material() == ground::Material::Solid;
        let (pieces, floats) = (c.get("bar_shape") == "pieces", c.get("bar_shape") == "float");
        // Drawn like the toolkit of another system
        let framed = t.frame != skin::Frame::Flat;
        let boxed = framed && skin::has_well() && !pieces && !floats;
        // A floating bar has round ends
        let inset = if floats { 8.0 } else { 0.0 };
        let gaps: Vec<(f32, f32)> = if low { vec![] } else { super::hang::gaps(&self.screen).into_iter().map(|(a, b)| ((a - self.place.left) as f32 / sc, (b - self.place.left) as f32 / sc)).collect() };
        let spot = if c.on("live") { live::now() } else { None };
        let mut found: Vec<Rect> = vec![];
        let mut seats: Vec<POINT> = vec![];
        let mut rides = std::mem::take(&mut self.rides);
        rides.begin();
        let rides = std::cell::RefCell::new(rides);
        // Pieces, and the box around the clock: the first pass measures, the second draws
        for _ in 0..1 + (pieces || boxed) as usize {
        hots.clear();
        seats.clear();
        #[cfg(test)]
        TEXTS.with_borrow_mut(|t| if let Some(t) = t { t.clear(); }); // only what stays counts
        let known = std::mem::take(&mut found);
        self.surface.draw(sc, |g| {
            let plate = |r: Rect| { if ground::material() != ground::Material::Solid { t.stand(g, r, t.corner.min(7.0), t.back, true); } skin::button(g, r, t.back.a(1.0), skin::Press::Up); };
            if framed && pieces { for r in &known { plate(*r); } } else if framed && floats { plate(rect(6.0, 3.0, wide - 12.0, h - 6.0)); } else if framed { if ground::material() != ground::Material::Solid { t.stand(g, rect(0.0, 0.0, wide, h), 0.0, t.back, true); } skin::bar(g, rect(0.0, 0.0, wide, h), t.back, low); if let Some(r) = known.first().filter(|_| boxed) { skin::well(g, rect(r.x, 3.0, wide - r.x - 3.0, h - 6.0), wide, t.back.a(1.0)); } } else if pieces { for r in &known { let k = t.corner.min(r.h / 2.0); t.stand(g, *r, k, t.back, true); if !clear { t.edge(g, *r, k); } } } else if floats { let r = rect(6.0, 3.0, wide - 12.0, h - 6.0); let k = t.corner.min(r.h / 2.0); t.stand(g, r, k, t.back, true); if !clear { t.edge(g, r, k); } } else { t.stand(g, rect(0.0, 0.0, wide, h), 0.0, t.back, true); }
            let piece = |a: f32, b: f32| rect(a, 3.0, b - a, h - 6.0);
            if clear && !pieces { let i = if t.dark { 0 } else { 0xFFFFFF }; g.blend(rect(0.0, 0.0, wide, h), 0.0, (0.0, 0.0), (0.0, h), &[(0.0, Color(i, 0.30)), (1.0, Color(i, 0.0))]); }
            if !clear && !pieces && !floats && !framed { g.rail(if low { 0.5 } else { h - 0.5 }, (0.0, wide), &gaps, super::hang::CURVE, &t.rail()); }
            // Each item begins with this, so what follows is shifted along with it
            let home = g.here();
            let ride = |key: String, x: f32| { let (dx, p) = rides.borrow_mut().at(key, x); g.drift(&home, dx, (1.0 - p) * if low { h } else { -h }); g.fade.set(p); };
            let rest = || { g.drift(&home, 0.0, 0.0); g.fade.set(1.0); };
            let hot = |hots: &mut Vec<(Rect, Hit)>, x: f32, w: f32, id: Hit| { ride(format!("{id:?}"), x + w); if hover == Some(id) { let r = rect(x, 4.0, w, h - 8.0); if framed { skin::button(g, r, t.fold, skin::Press::Over); } else { g.round(r, t.corner.min(8.0), t.over()); } } hots.push((rect(x, 0.0, w, h), id)); };
            let size = if t.linux { 13.5 } else { 13.0 };
            let (f, m, strong) = (text(size), medium(size), Font(Face::Text, size, if t.linux { 700 } else { 650 }));

            let names = c.get("bar_windows") == "names";
            let cells: Vec<(usize, usize, Option<isize>)> = self.apps.as_ref().map_or(vec![], |d| d.list.iter().enumerate().flat_map(|(n, e)| if names && !e.windows.is_empty() { e.windows.iter().enumerate().map(|(i, w)| (n, i, Some(*w))).collect::<Vec<_>>() } else { vec![(n, 0, e.windows.first().copied())] }).collect());
            let starts = c.on("bar_start");
            let cells: Vec<_> = cells.into_iter().filter(|x| !starts || self.apps.as_ref().is_none_or(|d| d.list[x.0].id != "start")).collect();
            let word = c.get("start_word").to_string();
            let orb = t.frame == skin::Frame::Gloss;
            let start_wide = if orb { h + 8.0 } else if word.is_empty() { 34.0 } else { width(&word, strong) + if t.frame == skin::Frame::Luna { 58.0 } else { 44.0 } };
            let n = desktops::places();
            let numbers = c.get("bar_desks_look") == "numbers";
            let dots = if c.on("bar_desks") && n > 1 { n as f32 * if numbers { 24.0 } else { 17.0 } + 36.0 } else { 14.0 };
            let time = time_text(false);
            let date = if c.on("clock_date") { date_text(w!("ddd d MMM")) } else { String::new() };
            let (tw, dw) = (width(&time, strong), if date.is_empty() { 0.0 } else { width(&date, f) + 10.0 });
            // Apps in the middle leave it no place there
            let centred = self.apps.is_some() && c.get("bar_apps_at") == "middle";
            let clock = (c.get("bar_clock") == "middle" && !centred).then_some(tw + dw + 16.0);
            let words = if c.on("bar_words") && wide > 900.0 { WORDS.map(|s| width(s, f) + 22.0).to_vec() } else { vec![] };
            let floor = inset + dots + words.iter().sum::<f32>() + if starts { start_wide } else { 0.0 } + clock.map_or(0.0, |w| w + 24.0) + if cells.is_empty() { 0.0 } else { cells.len().min(8) as f32 * TIGHT + 44.0 };

            let mut x = wide - inset - if t.linux { 19.0 } else { 16.0 };
            for part in c.bar_order() { match part {
                "clock" if clock.is_some() => {}
                "clock" => {
                    let (date, dw) = if x - tw - dw - 16.0 < floor { ("", 0.0) } else { (date.as_str(), dw) };
                    hot(&mut hots, x - tw - dw - 8.0, tw + dw + 16.0, Hit::Clock);
                    g.text(&time, rect(x - tw, 0.0, tw + 2.0, h - 1.0), strong, t.strong, Align::Left);
                    g.text(date, rect(x - tw - dw, 0.0, dw, h - 1.0), f, t.ash, Align::Left);
                    x -= tw + dw + 16.0;
                }
                "awake" => {
                    if super::timers::is_awake() && x - 28.0 >= floor { x -= 28.0; hot(&mut hots, x, 28.0, Hit::Awake); g.glyph("\u{E706}", rect(x, 0.0, 28.0, h - 1.0), 14.0, t.warn); }
                }
                "shelf" => {
                    let n = super::shelf::count();
                    if n > 0 { let s = n.to_string(); let w = 30.0 + width(&s, m); if x - w < floor { continue; } x -= w; hot(&mut hots, x, w, Hit::Shelf); g.glyph("\u{E8F1}", rect(x + 2.0, 0.0, 24.0, h - 1.0), 13.5, t.strong); g.text(&s, rect(x + 25.0, 0.0, w - 24.0, h - 1.0), m, t.strong, Align::Left); x -= 4.0; }
                }
                "uses" => {
                    let uses = sh(|s| s.uses.clone());
                    if c.on("live_privacy") && !uses.is_empty() {
                        let both: Vec<usize> = (0..2).filter(|k| uses.iter().any(|u| u.kind == *k)).collect();
                        let w = 14.0 + 11.0 * both.len() as f32;
                        if x - w < floor { continue; }
                        x -= w;
                        hot(&mut hots, x, w, Hit::Uses);
                        for (n, k) in both.iter().enumerate() { g.round(rect(x + 9.0 + n as f32 * 11.0, mid - 4.5, 7.0, 7.0), 3.5, if *k == 0 { Color(0xFF9F2E, 1.0) } else { Color(0x34C759, 1.0) }); }
                        x -= 4.0;
                    }
                }
                "status" => {
                    if c.on("bar_status") {
                        let (net, battery, volume) = sh(|s| (s.net, s.battery, s.volume));
                        if x - 62.0 - if battery.is_some() { 28.0 } else { 0.0 } < floor { continue; }
                        if let Some((p, plugged)) = battery {
                            x -= 28.0;
                            hot(&mut hots, x, 28.0, Hit::Battery);
                            let sign = char::from_u32((if plugged { sign::CHARGING } else { sign::BATTERY }) + p as u32 / 10).unwrap_or(' ').to_string();
                            g.glyph(&sign, rect(x, 0.0, 28.0, h - 1.0), 16.0, if p <= 15 && !plugged { t.bad } else { t.strong });
                        }
                        x -= 28.0; hot(&mut hots, x, 28.0, Hit::Sound); g.glyph(sound_sign(volume), rect(x, 0.0, 28.0, h - 1.0), 14.5 * t.give(hover == Some(Hit::Sound)), t.strong);
                        x -= 28.0; hot(&mut hots, x, 28.0, Hit::Net); g.glyph(net_sign(net), rect(x, 0.0, 28.0, h - 1.0), 14.0 * t.give(hover == Some(Hit::Net)), t.strong);
                        x -= 6.0;
                    }
                }
                "vpn" => {
                    if c.on("mullvad") && c.on("mullvad_bar") && let Some(v) = mullvad::now() {
                        let ink = match v.stand { mullvad::Stand::Blocked => t.warn, mullvad::Stand::Off => t.ash, mullvad::Stand::Busy => t.strong.a(0.55), _ => t.strong };
                        let name = if v.stand == mullvad::Stand::On { v.city.as_str() } else { v.says() };
                        let w = if c.on("mullvad_city") { width(name, f).min(120.0) + 6.0 } else { 0.0 };
                        let w = if x - w - 34.0 < floor { 0.0 } else { w };
                        if x - 34.0 < floor { continue; }
                        x -= w + 28.0;
                        hot(&mut hots, x, w + 28.0, Hit::Vpn);
                        g.glyph(super::vpn::lock(v.stand), rect(x, 0.0, 28.0, h - 1.0), 13.0 * t.give(hover == Some(Hit::Vpn)), ink);
                        if w > 0.0 { g.text(name, rect(x + 26.0, 0.0, w - 5.0, h - 1.0), f, ink, Align::Left); }
                        x -= 6.0;
                    }
                }
                "weather" => {
                    if c.on("weather") && let Some(w) = super::weather_now() {
                        let s = weather::degrees(w.now, c.get("weather_unit") == "f");
                        let sw = width(&s, m);
                        if x - sw - 40.0 < floor { continue; }
                        x -= sw + 34.0;
                        hot(&mut hots, x, sw + 34.0, Hit::Weather);
                        sky(g, rect(x + 3.0, 0.0, 26.0, h - 1.0), w.sky, w.night, 14.5, t.strong);
                        g.text(&s, rect(x + 30.0, 0.0, sw + 2.0, h - 1.0), m, t.strong, Align::Left);
                        x -= 6.0;
                    }
                }
                "own" => {
                    let s = super::own_now();
                    let w = width(&s, f).min(260.0).min(x - floor - 20.0);
                    if !s.is_empty() && w > 40.0 { x -= w + 16.0; hot(&mut hots, x, w + 16.0, Hit::Own); g.text(&s, rect(x + 8.0, 0.0, w + 1.0, h - 1.0), f, t.text, Align::Left); x -= 4.0; }
                }
                "shield" => {
                    if sh(|s| s.returned) > 0 && x - 34.0 >= floor { x -= 28.0; hot(&mut hots, x, 28.0, Hit::Shield); g.glyph(sign::SHIELD, rect(x, 0.0, 28.0, h - 1.0), 14.5, t.warn); x -= 6.0; }
                }
                "stats" => {
                    if c.on("bar_stats") {
                        let l = sh(|s| s.load);
                        let num = width(if [l.cpu, l.ram, l.gpu.unwrap_or(0.0)].iter().any(|v| *v > 0.994) { "100%" } else { "00%" }, m);
                        let mut parts: Vec<(&str, f32)> = [("RAM", Some(l.ram)), ("GPU", l.gpu), ("CPU", Some(l.cpu))].into_iter().filter_map(|(n, v)| Some((n, v?))).collect();
                        let long = |l: &[(&str, f32)]| l.iter().map(|p| num + width(p.0, f) + 42.0).sum::<f32>();
                        while !parts.is_empty() && x - 16.0 - long(&parts) < floor { parts.remove(0); }
                        if parts.is_empty() { continue; }
                        let (line, end) = (x, x - 6.0);
                        x -= 14.0;
                        let total: f32 = parts.iter().map(|p| num + width(p.0, f) + 42.0).sum::<f32>();
                        hot(&mut hots, x - total + 8.0, end - x + total - 8.0, Hit::Stats);
                        g.fill(rect(line, mid - 7.0, 1.0, 14.0), t.faint);
                        for (name, v) in parts {
                            let nw = width(name, f);
                            x -= num; g.text(&percent(v), rect(x - 6.0, 0.0, num + 6.0, h - 1.0), m, t.strong, Align::Right);
                            x -= 7.0 + nw; g.text(name, rect(x, 0.0, nw + 1.0, h - 1.0), f, t.ash, Align::Left);
                            x -= 14.0; g.ring(x, mid, 5.6, v, 2.2, t.faint, if t.linux { t.mark() } else if v > 0.9 { t.warn } else { t.accent });
                            x -= 21.0;
                        }
                        x -= 2.0;
                    }
                }
                "tray" => {
                    let trays = if c.get("bar_tray") == "off" { vec![] } else { tray::list() };
                    if !trays.is_empty() {
                        let show = c.get("bar_tray") == "show" || unfolded;
                        if show { for n in trays.iter().rev() { if x - 52.0 < floor { break; } x -= 26.0; hot(&mut hots, x, 26.0, Hit::Tray(*n)); if let Some(i) = sh(|s| s.tray.get(*n).and_then(|i| i.image.clone())) { g.image(&i, rect(x + 5.0, mid - 8.5, 16.0, 16.0), 0.0, 1.0); } } }
                        if c.get("bar_tray") == "fold" && x - 32.0 >= floor { x -= 32.0; hot(&mut hots, x, 32.0, Hit::Arrow); g.glyph(if unfolded { sign::RIGHT } else { sign::LEFT }, rect(x, 0.0, 32.0, h - 1.0), 11.5, t.ash); }
                    }
                }
                _ => {}
            } }

            rest();
            if x < wide - 20.0 { found.push(piece(x - 8.0, wide - 8.0)); }
            let edge = x - 14.0;

            let begin = inset + if t.linux { 18.0 } else { 14.0 };
            let mut x = begin;
            if starts {
                x = self.start_button(g, &t, x, start_wide, &word, strong, hover == Some(Hit::Start), &mut hots);
            }
            if c.on("bar_desks") && n > 1 && numbers {
                let (ink, k) = (if t.linux { t.mark() } else { t.accent }, t.corner.min(6.0));
                if framed { for i in 0..n { let r = rect(x + i as f32 * 24.0, mid - 10.0, 22.0, 20.0); let here = (i as f32 - dot).abs() < 0.5; if t.frame == skin::Frame::Text { if here { g.fill(r, ink); } } else { skin::button(g, r, if here { t.fold } else { t.back.a(1.0) }, if here { skin::Press::Down } else if hover == Some(Hit::Desk(i)) { skin::Press::Over } else { skin::Press::Up }); } hots.push((rect(r.x - 1.0, 0.0, 24.0, h), Hit::Desk(i))); g.text(&(i + 1).to_string(), rect(r.x, r.y, r.w, r.h - 1.0), m, if here && t.frame == skin::Frame::Text { crate::ui::themes::ink_on(ink) } else { t.strong }, Align::Center); } } else {
                for i in 0..n {
                    let r = rect(x + i as f32 * 24.0, mid - 10.5, 21.0, 20.0);
                    if hover == Some(Hit::Desk(i)) { g.round(r, k, t.over()); }
                    hots.push((rect(r.x - 1.5, 0.0, 24.0, h), Hit::Desk(i)));
                }
                g.round(rect(x + dot * 24.0, mid - 10.5, 21.0, 20.0), k, ink);
                for i in 0..n { let near = (1.0 - (i as f32 - dot).abs()).clamp(0.0, 1.0); g.text(&(i + 1).to_string(), rect(x + i as f32 * 24.0, mid - 10.5, 21.0, 19.0), m, t.ash.mix(crate::ui::themes::ink_on(ink), near), Align::Center); }
                }
                x += n as f32 * 24.0 + 10.0;
            } else if c.on("bar_desks") && n > 1 {
                for i in 0..n {
                    let near = (1.0 - (i as f32 - dot).abs()).clamp(0.0, 1.0);
                    let w = 8.0 + 16.0 * near;
                    hots.push((rect(x - 4.0, 0.0, w + 8.0, h), Hit::Desk(i)));
                    let rest = if hover == Some(Hit::Desk(i)) { t.ash } else { t.faint };
                    g.round(rect(x, mid - 4.0, w, 8.0), 4.0, rest.mix(if t.linux { t.mark() } else { t.accent }, near));
                    x += w + if t.linux { 9.0 } else { 8.0 };
                }
                x += 10.0;
            }
            for (n, w) in words.iter().enumerate() { hot(&mut hots, x - 6.0, *w, Hit::Word(n)); g.text(WORDS[n], rect(x - 6.0, 0.0, *w, h - 1.0), f, t.strong, Align::Center); x += w; }
            if !words.is_empty() { rest(); x += 6.0; }
            let mut left_piece = 8.0;
            if let Some(d) = &self.apps {
                if x > begin { x += 2.0; } else if !starts { x = 6.0 + inset; }
                let edge = clock.map_or(edge, |w| (edge - w - 24.0).min((wide - w) / 2.0 - 12.0).max(x + 60.0));
                let open = cells.iter().filter(|c| names && c.2.is_some()).count();
                let most = edge - x;
                // Shrink the names first, then the icons, then move the rest into a menu
                let one = ((most - open as f32 * 60.0) / (cells.len() - open).max(1) as f32).clamp(TIGHT, (h - 4.0).clamp(TIGHT, 44.0));
                let song = if names && c.on("bar_media") { 430.0 } else { 0.0 };
                let long = ((most - song - (cells.len() - open) as f32 * one).max(0.0) / open.max(1) as f32).clamp(TIGHT, 184.0);
                let wide_of = |w: &Option<isize>| if names && w.is_some() { long } else { one };
                let all: f32 = cells.iter().map(|c| wide_of(&c.2)).sum::<f32>() + 6.0;
                let mut left = if all > most { most - 26.0 } else { most };
                if centred {
                    if x > begin { found.push(piece(8.0, x + 2.0)); }
                    x = ((wide - all) / 2.0).min(edge - all).max(x);
                    left_piece = x - 6.0;
                }
                seats = vec![POINT::default(); d.list.len()];
                let front = sh(|s| s.front);
                let icon = (h * 0.52).clamp(16.0, 24.0).min(one - 4.0).round();
                let mut last = false;
                for (n, i, w) in cells.iter().copied() {
                    let e = &d.list[n];
                    let gap = if last && !e.pinned { 6.0 } else { 0.0 };
                    if left < wide_of(&w) + gap { hot(&mut hots, x, 24.0, Hit::More); g.glyph(sign::RIGHT, rect(x, 0.0, 24.0, h - 1.0), 10.0, t.ash); x += 24.0; break; }
                    left -= wide_of(&w) + gap;
                    x += gap;
                    last = e.pinned;
                    let wd = wide_of(&w);
                    let id = Hit::App(n, i);
                    let r = rect(x, 3.0, wd - 2.0, h - 6.0);
                    let lit = w.is_some() && if names { w == Some(front) } else { e.windows.contains(&front) };
                    let k = t.corner.min(9.0);
                    ride(format!("{}|{}", e.id, if names { w.unwrap_or(0) } else { 0 }), x);
                    if framed { let how = if lit { skin::Press::Down } else if hover == Some(id) { skin::Press::Over } else { skin::Press::Up }; if w.is_some() || how != skin::Press::Up { skin::button(g, Rect { w: r.w - 1.0, ..r }, if matches!(t.frame, skin::Frame::Luna | skin::Frame::Text) { t.fold } else { t.back.a(1.0) }, how); } } else if hover == Some(id) { g.round(r, k, t.over()); } else if lit { g.round(r, k, t.fold); }
                    hots.push((rect(x, 0.0, wd, h), id));
                    if i == 0 { seats[n] = POINT { x: self.place.left + ((x + wd / 2.0) * sc) as i32, y: if low { self.place.top - (4.0 * sc) as i32 } else { self.place.bottom + (4.0 * sc) as i32 } }; }
                    let ix = if wd > one { x + 9.0 } else { x + (wd - 2.0 - icon) / 2.0 };
                    let z = rect(ix, (h - icon) / 2.0, icon, icon);
                    let a = super::dock::address(&e.id);
                    let px = (icon * sc).round() as i32;
                    if e.id == "start" { super::start_mark(g, z.inset(-2.0), t.strong, t.ring); } else if let Some(p) = super::icon(&a, px) { g.image(&p, z, 0.0, 1.0); } else if super::bare(&a, px) { super::tile(g, z, &e.name); }
                    if wd > one { g.text(&title(w.unwrap_or(0)), rect(ix + icon + 8.0, 0.0, wd - icon - 25.0, h - 1.0), f, if lit { t.strong } else { t.text }, Align::Left); }
                    if w.is_some() && (!framed || matches!(t.frame, skin::Frame::Text | skin::Frame::Ink)) { let m = if lit { 14.0 } else { 5.0 }; g.round(rect(x + (wd - 2.0 - m) / 2.0, if low { h - 4.5 } else { 2.0 }, m, 2.5), 1.2, if lit { t.accent } else { t.ash }); }
                    x += wd;
                }
                rest();
                x += 10.0;
            }
            if x > begin { found.push(piece(left_piece, (x + 4.0).min(edge - 4.0))); }
            let end = if x > begin { x + 10.0 } else { 8.0 + inset };
            // What stands in the middle begins at `from`
            let (mut middle, mut from) = (edge, end);
            // The song stands before a clock in the middle, there is the most room
            let mut song_to = edge;
            if let Some(w) = clock {
                let l = ((wide - w) / 2.0).min(edge - w).max(end);
                hot(&mut hots, l, w, Hit::Clock);
                g.text(&date, rect(l + 8.0, 0.0, dw, h - 1.0), f, t.ash, Align::Left);
                g.text(&time, rect(l + 8.0 + dw, 0.0, tw + 2.0, h - 1.0), strong, t.strong, Align::Left);
                rest();
                found.push(piece(l - 4.0, l + w + 4.0));
                (middle, from, song_to) = (l, l + w + 14.0, l - 8.0);
            }

            // Middle: the song. Controls stay fixed, the title grows to the left.
            bars = Rect::default();
            let song = sh(|s| s.song.clone());
            if let Some(n) = &spot {
                // A live activity replaces the song
                let line = if n.part.is_some() && edge - from > 200.0 { 74.0 } else { 0.0 };
                let tw = width(&n.text, m).min(320.0).min(edge - from - line - 50.0).max(0.0);
                let w = 34.0 + tw + line + 16.0;
                // Centred on the screen if there is room
                let r = rect(if clock.is_some() { from } else { ((wide - w) / 2.0).min(edge - w).max(from) }, 4.0, w, h - 9.0);
                middle = middle.min(r.x);
                let ink = match n.ink { live::Ink::Plain => t.strong, live::Ink::Good => t.good, live::Ink::Warn => t.warn, live::Ink::Bad => t.bad };
                ride("live".into(), 0.0);
                if framed { skin::button(g, r, t.back.a(1.0), if hover == Some(Hit::Live) { skin::Press::Over } else { skin::Press::Down }); } else if !pieces { g.round(r, t.corner.min(r.h / 2.0), if hover == Some(Hit::Live) { t.over() } else { t.fold }); }
                found.push(piece(r.x - 4.0, r.right() + 4.0));
                hots.push((rect(r.x, 0.0, r.w, h), Hit::Live));
                g.glyph(n.sign, rect(r.x + 6.0, 0.0, 26.0, h - 1.0), 13.0, ink);
                g.text(&n.text, rect(r.x + 34.0, 0.0, tw + 2.0, h - 1.0), m, t.strong, Align::Left);
                if let Some(p) = n.part.filter(|_| line > 0.0) { let l = rect(r.x + 34.0 + tw + 12.0, mid - 2.0, 62.0, 3.0); g.round(l, 1.5, t.faint); if p > 0.01 { g.round(Rect { w: l.w * p.clamp(0.0, 1.0), ..l }, 1.5, if t.linux { t.strong } else { t.accent }); } }
            } else if c.on("bar_media") && self.apps.is_none() && !song.title.is_empty() && let fixed = if clock.is_some() { song_to - 204.0 } else { (wide / 2.0).min(edge - 204.0) } && fixed - end > 130.0 {
                let sticks = if c.on("bar_moves") { 40.0 } else { 0.0 };
                // Without a length there is no line, and the title stands next to the buttons
                let to = if song.length > 1.0 { fixed } else { fixed + 119.0 };
                let room = to - end - 58.0 - sticks;
                let words = sung();
                let (tw, aw) = match &words { Some(l) => (width(l, m).min(390.0).min(room), 0.0), None => { let tw = width(&song.title, m).min(230.0).min(room); let (aw, most) = (width(&song.artist, f), (room - tw - 10.0).min(150.0)); (tw, if aw <= most { aw } else if most > 60.0 { most } else { 0.0 }) } };
                let mut x = to - 14.0 - tw - if aw > 0.0 { aw + 10.0 } else { 0.0 } - 32.0;
                middle = middle.min(x - 6.0 - sticks);
                found.push(piece(x - if c.on("bar_moves") { 46.0 } else { 14.0 }, fixed + 119.0 + 75.0 + 10.0));
                hots.push((rect(x - 6.0, 0.0, to - x, h), Hit::Track));
                ride("song".into(), 0.0);
                if c.on("bar_moves") { let whole = |v: f32| (v * sc).round() / sc; bars = rect(whole(x - 33.0), whole(mid - 9.0), 23.0, 17.0); hots.push((rect(x - 39.0, 0.0, 33.0, h), Hit::Track)); if flat { sound(g, bars, &level, t.sound.a(if song.playing { 1.0 } else { 0.5 })); } }
                let r = rect(x, mid - 11.5, 22.0, 22.0);
                match sh(|s| s.cover.clone()) { Some(i) => { g.image(&i, r, t.corner.min(5.0), 1.0); g.edge(r, t.corner.min(5.0), t.strong.a(0.1), 1.0); } None => { g.round(r, t.corner.min(5.0), t.fold); g.glyph(sign::NOTE, r, 11.0, t.ash); } }
                x += 32.0;
                g.text(words.as_ref().unwrap_or(&song.title), rect(x, 0.0, tw + 1.0, h - 1.0), m, t.strong, Align::Left);
                if aw > 0.0 { g.text(&song.artist, rect(x + tw + 10.0, 0.0, aw + 1.0, h - 1.0), f, t.ash, Align::Left); }
                if song.length > 1.0 {
                    let part = seek.unwrap_or((song.position() / song.length) as f32);
                    let k = if hover == Some(Hit::Seek) && song.can_seek || seek.is_some() { 2.5 } else { 1.5 };
                    g.round(rect(fixed, mid - k - 0.5, 110.0, 2.0 * k), k, t.faint);
                    if part > 0.005 { g.round(rect(fixed, mid - k - 0.5, 110.0 * part, 2.0 * k), k, t.accent); }
                    hots.push((rect(fixed, 0.0, 110.0, h), Hit::Seek));
                }
                let mut x = fixed + 119.0;
                for (s, id) in [(sign::BACK, Hit::Back), (if song.playing { sign::PAUSE } else { sign::PLAY }, Hit::Play), (sign::NEXT, Hit::Next)] { hot(&mut hots, x, 25.0, id); g.glyph(s, rect(x, 0.0, 25.0, h - 1.0), 11.5 * t.give(hover == Some(id)), t.strong); x += 25.0; }
            }
            rest();
            if c.on("bar_title") && middle - end > 60.0 { let s = win::title_of(HWND(sh(|s| s.front) as _)); g.text(&s, rect(end, 0.0, (middle - end - 16.0).min(420.0), h - 1.0), f, t.ash, Align::Left); }
        });
        }
        if let Some(d) = &mut self.apps { d.seats = Some((seats, low)); }
        self.hots = hots;
        self.rides = rides.into_inner();
        self.rides.end();
        // While something moves every picture is a new one, so nothing is kept for the sound bars. They fall in with the song.
        if self.rides.moving() {
            if !flat && bars.w > 0.0 && self.rides.list.get("song").is_some_and(|r| !r.fall.moving()) { self.draw_sticks(bars); }
            bars = Rect::default();
            if !self.me.is_invalid() { win::animate(self.me); }
        }
        (self.bars, self.steps) = (bars, [-1; 6]);
        if !flat && bars.w > 0.0 {
            let p = self.around(bars);
            self.under.size(p.right - p.left, p.bottom - p.top);
            self.under.piece(&self.surface, POINT { x: p.left, y: p.top }, POINT::default(), p.right - p.left, p.bottom - p.top);
            self.sticks();
        }
        self.put();
    }
    fn around(&self, r: Rect) -> RECT { let k = self.screen.scale; RECT { left: (r.x * k) as i32, top: (r.y * k) as i32, right: (r.right() * k).ceil() as i32, bottom: (r.bottom() * k).ceil() as i32 } }
    /// Redraws the bars over the saved background. Returns the changed area.
    fn sticks(&self) -> RECT {
        let p = self.around(self.bars);
        self.surface.piece(&self.under, POINT::default(), POINT { x: p.left, y: p.top }, p.right - p.left, p.bottom - p.top);
        self.draw_sticks(self.bars);
        p
    }
    /// Each system has a Start button of its own. Returns where the next thing begins.
    #[allow(clippy::too_many_arguments)]
    fn start_button(&self, g: &Canvas, t: &crate::ui::Theme, x: f32, wide: f32, word: &str, f: Font, over: bool, hots: &mut Vec<(Rect, Hit)>) -> f32 {
        use skin::{Frame, Press};
        let h = self.high();
        let mid = h / 2.0;
        let down = win::visible(sh(|s| s.launcher));
        let how = if down { Press::Down } else if over { Press::Over } else { Press::Up };
        let mark = |r: Rect, c: Color| if t.linux { super::dock::dots(g, r, c) } else { super::start_mark(g, r, c, if t.frame == Frame::Flat { t.ring } else { c }) };
        // Out to the corner, so nobody has to aim
        hots.push((rect(0.0, 0.0, x + wide - 6.0, h), Hit::Start));
        match t.frame {
            Frame::Luna => {
                let r = rect(-12.0, 0.0, x + wide + 2.0, h);
                let green = Color(if down { 0x2F7A2B } else if over { 0x4BB145 } else { 0x3C9A37 }, 1.0);
                skin::plainly(|| { g.blend(r, 12.0, (0.0, 0.0), (0.0, h), &[(0.0, green.mix(Color(0xFFFFFF, 1.0), 0.25)), (0.08, green.mix(Color(0xFFFFFF, 1.0), 0.55)), (0.18, green.mix(Color(0xFFFFFF, 1.0), 0.12)), (0.8, green), (1.0, green.mix(Color(0, 1.0), 0.38))]); g.edge(r, 12.0, Color(0x1D5C1A, 0.85), 1.0); });
                let z = 20.0;
                for (n, c) in [0xF0643C, 0x8CC63F, 0x4AA3F0, 0xFFC82E].into_iter().enumerate() { let (a, b) = ((n % 2) as f32, (n / 2) as f32); g.fill(rect(x - 2.0 + a * (z / 2.0 + 0.5), mid - z / 2.0 + b * (z / 2.0 + 0.5) - a * 1.5, z / 2.0 - 0.5, z / 2.0 - 0.5), Color(c, 1.0)); }
                skin::raised_text(g, word, rect(x + 25.0, 0.0, wide, h - 1.0), f);
                return r.right() + 8.0;
            }
            Frame::Gloss => {
                let z = h - 4.0;
                let r = rect(x - 6.0, 2.0, z, z);
                skin::plainly(|| {
                    if over || down { g.glow(r, z / 2.0, 6.0, Color(0x7FD6FF, 0.8)); }
                    g.blend(r, z / 2.0, (0.0, r.y), (0.0, r.bottom()), &[(0.0, Color(0x9FC7E8, 1.0)), (0.48, Color(0x2D6DA8, 1.0)), (0.52, Color(0x0F3F73, 1.0)), (1.0, Color(0x3FC0F0, 1.0))]);
                    g.edge(r, z / 2.0, Color(0x07182B, 0.8), 1.0);
                    g.blend(rect(r.x + z * 0.14, r.y + 1.5, z * 0.72, z * 0.42), z * 0.2, (0.0, r.y), (0.0, r.y + z * 0.44), &[(0.0, Color(0xFFFFFF, 0.75)), (1.0, Color(0xFFFFFF, 0.08))]);
                });
                super::start_mark(g, r.inset(z * 0.20), Color(0xFFFFFF, 1.0), Color(0xFFFFFF, 1.0));
            }
            frame => {
                let r = rect(x - 8.0, 3.0, wide - 6.0, h - 6.0);
                if frame == Frame::Flat { if over { g.round(rect(r.x, 4.0, r.w, h - 9.0), t.corner.min(8.0), t.over()); } } else if frame == Frame::Text { if how != Press::Up { g.fill(rect(r.x, 0.0, r.w, h), t.accent); } } else if !(frame == Frame::Ink || frame == Frame::Gel) || how != Press::Up { skin::button(g, r, t.back.a(1.0), how); }
                let ink = if frame == Frame::Text && how != Press::Up { crate::ui::themes::ink_on(t.accent) } else { t.strong };
                let push = if frame.hard() && down { 1.0 } else { 0.0 };
                let s = rect(x + push, mid - 9.0 + push, 18.0, 18.0);
                if frame == Frame::Text { g.text("\u{2550}", s, f, ink, Align::Center); } else { mark(s, if t.linux && frame == Frame::Flat { t.mark() } else { ink }); }
                g.text(word, rect(x + 23.0 + push, push, wide, h - 1.0), f, ink, Align::Left);
            }
        }
        x + wide
    }
    /// Straight into the bitmap: Direct2D would wake its helper threads each time
    fn draw_sticks(&self, r: Rect) {
        let ink = theme().sound.a(if sh(|s| s.song.playing) { 1.0 } else { 0.5 });
        self.surface.sticks(self.screen.scale, self.level.iter().enumerate().map(|(i, l)| (post(r.x + i as f32 * 4.0, r.y, *l), ink)));
    }
    /// One animation step, normalised to the loudest moment of the last seconds
    fn hum(&mut self) {
        let playing = sh(|s| s.song.playing);
        let peak = if playing { audio::loudness() } else { 0.0 };
        self.top = peak.max(self.top * 0.993).max(0.002);
        let loud = if peak > 0.0002 { (peak / self.top).powf(0.8) } else { 0.0 };
        let t = (unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } % 1_000_000) as f32 / 1000.0;
        for i in 0..6 {
            let to = loud * [0.62, 0.95, 0.75, 1.0, 0.6, 0.82][i] * (0.35 + 0.65 * (t * [5.1, 7.3, 6.1, 8.2, 5.7, 6.8][i] + i as f32 * 1.7).sin().abs());
            let l = &mut self.level[i];
            *l += (to - *l) * if to > *l { 0.72 } else { 0.46 };
        }
        // Half pixel steps
        let now = self.level.map(|l| (l.clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as i32);
        if self.bars.w == 0.0 || self.covered || now == self.steps { return; }
        let (r, k, t) = (self.bars, self.screen.scale, theme());
        let ink = t.sound.a(if playing { 1.0 } else { 0.5 });
        let (cell, high) = ((4.0 * k).round() as i32, (r.h * k).ceil() as i32);
        // On glass the background differs per position, so draw over the saved copy
        if ground::material() != ground::Material::Solid { self.steps = now; let p = self.sticks(); return self.surface.present(self.me, p); }
        let look = (cell, ink.0, ink.1.to_bits(), t.back.0, t.back.1.to_bits());
        if look != self.look {
            self.strip.size(cell * STEPS, high);
            self.strip.draw(k, |g| { g.clear(Color(0, 0.0)); for n in 0..STEPS { let x = (n * cell) as f32 / k; g.fill(rect(x, 0.0, cell as f32 / k, r.h + 1.0), t.back); g.clipped(rect(x, 0.0, cell as f32 / k, r.h + 1.0), || stick(g, x, 0.0, n as f32 / (STEPS - 1) as f32, ink)); } });
            (self.look, self.steps) = (look, [-1; 6]);
        }
        let (x, y) = ((r.x * k).round() as i32, (r.y * k).round() as i32);
        for (n, step) in now.into_iter().enumerate() { if step != self.steps[n] { self.surface.stamp(&self.strip, step * cell, POINT { x: x + n as i32 * cell, y }, cell, high); } }
        self.steps = now;
        self.surface.present(self.me, RECT { left: x, top: y, right: x + 6 * cell, bottom: y + high });
    }
    fn seat(&mut self) {
        if cfg().get("bar_windows") == "off" { self.apps = None; return; }
        let d = self.apps.get_or_insert_with(|| Box::new(super::dock::fresh(self.screen)));
        d.refresh();
    }
    fn update(&mut self) { if self.covered { return; } self.seat(); let s = self.state(); if s != self.shown { self.shown = s; self.paint(); } }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = win::spot(l, self.screen.scale); self.hots.iter().rev().find(|(r, _)| r.has(p)).map(|h| h.1) }
    fn part_of(&self, l: LPARAM) -> f32 { let x = win::spot(l, self.screen.scale).0; self.hots.iter().find(|h| h.1 == Hit::Seek).map_or(0.0, |(r, _)| ((x - r.x) / r.w).clamp(0.0, 1.0)) }
    fn act(&mut self, h: Hit, button: u32) {
        let at = win::pointer();
        if let Hit::App(n, i) = h {
            let Some(d) = &mut self.apps else { return };
            let w = d.list.get(n).and_then(|e| e.windows.get(i)).copied();
            return match button { WM_RBUTTONUP => d.options(n), WM_MBUTTONUP => d.click(n, true), _ if cfg().get("bar_windows") == "names" && let Some(w) = w => sys::windows::toggle(HWND(w as _)), _ => d.click(n, false) };
        }
        let under = || { let r = self.hots.iter().find(|x| x.1 == h).map_or(Rect::default(), |x| x.0); POINT { x: self.place.left + ((r.x + r.w / 2.0) * self.screen.scale) as i32, y: if self.low() { self.place.top } else { self.place.bottom } } };
        let at_under = under();
        if h == Hit::More {
            let Some(d) = &self.apps else { return };
            let seen = |n: usize, i: usize| self.hots.iter().any(|x| x.1 == Hit::App(n, i));
            let names = cfg().get("bar_windows") == "names";
            let mut l: Vec<menu::Item> = vec![];
            for (n, e) in d.list.iter().enumerate().filter(|(_, e)| !e.id.starts_with("gap:")) {
                let image = super::icon(&super::dock::address(&e.id), (16.0 * self.screen.scale).round() as i32);
                if e.windows.is_empty() { if !seen(n, 0) { let id = e.id.clone(); l.push(menu::Item { image, ..menu::item("", e.name.clone(), move || super::launch(&id)) }); } continue; }
                for (i, w) in e.windows.iter().enumerate().filter(|(i, _)| !seen(n, if names { *i } else { 0 })) { let (w, _) = (*w, i); l.push(menu::Item { image: image.clone(), ..menu::item(sign::SCREEN, win::title_of(HWND(w as _)), move || sys::windows::toggle(HWND(w as _))) }); }
            }
            return menu::show(l, at_under, self.low());
        }
        if h == Hit::Vpn { return if button == WM_RBUTTONUP { super::vpn::options(under(), self.low()) } else { super::vpn::toggle(under()) }; }
        if button == WM_RBUTTONUP && !matches!(h, Hit::Tray(_)) { return settings_menu(at, self.low()); }
        match h {
            Hit::Start => win::post(sh(|s| s.hub), super::LAUNCHER, 0, 0),
            Hit::Word(0) => sys::ourselves("--files"),
            Hit::Word(1) => super::launcher::toggle(true),
            Hit::Word(2) => win::post(sh(|s| s.hub), super::OVERVIEW, super::overview::TOGGLE, 0),
            Hit::Word(_) => sys::ourselves("--settings"),
            Hit::Desk(n) if button == WM_MBUTTONUP => { if n == desktops::now() { desktops::close(); } }
            Hit::Desk(n) => if n == desktops::now() { desktops::overview() } else { desktops::go(n) },
            Hit::Back => media(Do::Back), Hit::Next => media(Do::Next),
            Hit::Play => { sh(|s| { s.song.at = s.song.position(); s.song.seen = Some(Instant::now()); s.song.playing ^= true; }); media(Do::Toggle); self.update(); }
            Hit::Arrow => { self.unfolded ^= true; self.update(); }
            Hit::Tray(n) if button == WM_RBUTTONUP && win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT) => tray::arrange(n, at),
            Hit::Tray(n) => tray::click(n, button, at),
            Hit::Net => sys::start("ms-availablenetworks:", ""),
            Hit::Battery => sys::start("ms-settings:batterysaver", ""),
            Hit::Shield => sys::ourselves("--settings history"),
            Hit::Track | Hit::Stats | Hit::Clock | Hit::Sound => win::post(sh(|s| s.hub), PANEL, 0, 0),
            Hit::Live => if let Some(n) = live::now() {
                // Timers open a menu first
                if n.rank == 4 { menu::show(vec![menu::item(sign::CLOSE, "Stop the timer", super::timers::end), menu::item("\u{E710}", "One minute more", || super::timers::more(60)), menu::item("\u{E710}", "Five minutes more", || super::timers::more(300))], at, self.low()); } else if let Some(a) = n.act { a(); } else { live::dismiss(n.sign); }
            },
            Hit::Uses => {
                let mut l: Vec<menu::Item> = vec![];
                for (k, name, page) in [(0, "Microphone", "ms-settings:privacy-microphone"), (1, "Camera", "ms-settings:privacy-webcam")] {
                    let mut u: Vec<sys::watch::Use> = sys::watch::uses().into_iter().filter(|u| u.kind == k).collect();
                    if u.is_empty() { continue; }
                    u.truncate(5);
                    if !l.is_empty() { l.push(menu::line()); }
                    l.push(menu::Item { text: name.into(), ..Default::default() });
                    for x in u { l.push(menu::Item { sign: if x.now { "\u{E915}" } else { "" }, text: if x.now { format!("{}, now", x.name) } else { x.name }, ..Default::default() }); }
                    l.push(menu::item(sign::GEAR, "Who may use it", move || sys::start(page, "")));
                }
                menu::show(l, at, self.low());
            }
            Hit::Awake => super::timers::awake(Some(None)),
            Hit::Shelf => super::shelf::open(at_under, true),
            Hit::Weather => weather_menu(at_under, self.low()),
            Hit::Own => sys::ourselves("--settings bar"),
            Hit::Seek | Hit::Vpn | Hit::More | Hit::App(..) => {}
        }
    }
}

/// Minimum width of an app
const TIGHT: f32 = 26.0;
const STEPS: i32 = 24; // heights a bar can have
fn post(x: f32, y: f32, level: f32) -> Rect { let h = 2.5 + level * 11.5; rect(x, y + 15.0 - h, 2.5, h) }
fn stick(g: &Canvas, x: f32, y: f32, level: f32, c: Color) { g.round(post(x, y, level), 1.2, c); }
fn sound(g: &Canvas, r: Rect, level: &[f32; 6], c: Color) { for (i, l) in level.iter().enumerate() { stick(g, r.x + i as f32 * 4.0, r.y, *l, c); } }

/// Context menu of the bar and the dock
pub fn settings_menu(at: POINT, up: bool) {
    use menu::{item, line};
    menu::show(vec![
        item(sign::GEAR, "AntiBloat settings", || sys::ourselves("--settings")),
        item(sign::SHIELD, "Remove bloat", || sys::ourselves("--settings debloat")),
        line(),
        item(sign::PULSE, "Task Manager", || sys::ourselves("--tasks")),
        item(sign::GEAR, "Windows settings", || sys::start("ms-settings:", "")),
        item(sign::SCREEN, "Show the desktop", super::answers::show_desktop),
        if super::widgets::wanted() { let on = super::widgets::is_moving(); item(if on { sign::CHECK } else { "\u{E7C2}" }, if on { "Done moving" } else { "Move things on the wallpaper" }, move || super::widgets::moving(!on)) } else { item("\u{E121}", "Put a clock on the wallpaper", || sys::ourselves("--settings desk")) },
        line(),
        item(sign::CLOSE, "Quit AntiBloat", || win::post(sh(|s| s.hub), super::QUIT, 0, 0)),
    ], at, up);
}

impl View for Bar {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            REDRAW => {
                self.cover(self.away());
                if self.dot.to != desktops::now() as f32 { self.dot.slide(desktops::now() as f32, 440.0); win::animate(self.me); }
                self.update();
            }
            SOUND => self.hum(),
            RELOAD => {
                if self.surface.h != (self.high() * self.screen.scale).round() as i32 || self.kept != (cfg().get("bar_hide") != "auto") || self.low() != (self.place.top > self.screen.all.top + self.surface.h) { self.settle(); }
                self.shown.clear();
                self.cover(self.away());
                self.update();
            }
            super::SHOW => { self.near = true; self.cover(self.away()); win::timer(self.me, HIDE, 300); }
            WM_TIMER if w.0 == HIDE => if !self.busy() { self.near = false; win::stop(self.me, HIDE); self.cover(self.away()); },
            DOCKED => match w.0 as u32 {
                ABN_POSCHANGED => { let was = self.place; self.settle(); if was != self.place { self.paint(); } }
                ABN_FULLSCREENAPP => win::post(sh(|s| s.hub), WM_TIMER, super::SCAN, 0),
                _ => {}
            },
            WM_WINDOWPOSCHANGED => { tray::ask(ABM_WINDOWPOSCHANGED, &mut self.data()); return None; }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                // Another window can take the pointer away in the middle of a drag
                if self.seek.is_some() && w.0 & 1 == 0 { self.seek = None; self.pressed = None; self.paint(); }
                if self.seek.is_some() { self.seek = Some(self.part_of(l)); self.paint(); return DONE; }
                let h = self.hit(l);
                if h != self.hover { self.hover = h; self.update(); }
                win::tell_when_left(self.me);
            }
            win::LEFT => { self.hover = None; self.update(); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.pressed = self.hit(l);
                if let (WM_LBUTTONDBLCLK, Some(Hit::Tray(n))) = (m, self.pressed) { tray::click(n, m, win::pointer()); self.pressed = None; }
                if self.pressed == Some(Hit::Seek) && sh(|s| s.song.can_seek) { self.seek = Some(self.part_of(l)); unsafe { SetCapture(self.me); } self.paint(); }
            }
            WM_LBUTTONUP => {
                if self.seek.is_some() {
                    let to = self.part_of(l) as f64 * sh(|s| s.song.length);
                    self.seek = None;
                    unsafe { let _ = ReleaseCapture(); }
                    sh(|s| (s.song.at, s.song.seen) = (to, Some(Instant::now())));
                    media(Do::Seek(to));
                    self.paint();
                } else if let Some(h) = self.hit(l).filter(|h| self.pressed == Some(*h)) { self.act(h, m); }
                self.pressed = None;
            }
            WM_RBUTTONUP | WM_MBUTTONUP => match self.hit(l) { Some(h) => self.act(h, m), None if m == WM_RBUTTONUP => settings_menu(win::pointer(), self.low()), _ => {} },
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                p.x -= self.place.left; p.y -= self.place.top;
                let by = win::wheel(w);
                match self.hit(LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16)) {
                    Some(Hit::Sound) if cfg().on("wheel_volume") => { let v = audio::level().map_or(0.0, |v| v.0) + by * 0.04; audio::set(v); sh(|s| s.volume = audio::level()); self.update(); }
                    Some(Hit::Desk(_)) if self.wheel_at.is_none_or(|t| t.elapsed().as_millis() > 250) => {
                        self.wheel_at = Some(Instant::now());
                        let to = desktops::now() as isize - by.signum() as isize;
                        if to >= 0 && (to as usize) < desktops::places() { desktops::go(to as usize); }
                    }
                    _ => {}
                }
            }
            WM_DESTROY => { if self.kept { tray::ask(ABM_REMOVE, &mut self.data()); } win::post(self.edge, WM_CLOSE, 0, 0); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some_and(|h| h != Hit::Seek || sh(|s| s.song.can_seek))) }
    fn touched(&mut self) { if !self.covered { self.paint(); } }
    fn frame(&mut self) -> bool {
        let rides = self.rides.moving();
        if rides || self.dot.moving() { self.paint(); if rides && !self.rides.moving() { self.paint(); } } else { self.put(); }
        if self.covered && !self.slide.moving() { win::hide(self.me); return false; }
        self.dot.moving() || self.slide.moving() || self.rides.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// New items drop in, the others slide aside, and everything ends where it belongs
    #[test]
    fn items_ride_to_their_place() {
        let mut r = Rides::default();
        r.begin();
        assert_eq!(r.at("a".into(), 100.0), (0.0, 1.0), "nothing moves in the first picture");
        r.end();
        r.begin();
        let (new, old) = (r.at("b".into(), 100.0), r.at("a".into(), 60.0));
        r.end();
        // Where they start, not how far they are: a busy PC may pause here
        let from = (r.list["b"].fall.from, r.list["a"].x.from);
        assert!(new.0 == 0.0 && from == (0.0, 100.0) && old.0 <= 40.0 && old.1 == 1.0 && r.moving(), "{new:?} {old:?} {from:?}");
        std::thread::sleep(std::time::Duration::from_millis(480));
        r.begin();
        assert_eq!((r.at("b".into(), 100.0), r.at("a".into(), 61.0)), ((0.0, 1.0), (0.0, 1.0)), "one pixel is no reason to move");
        r.begin();
        r.at("a".into(), 61.0);
        r.end();
        assert!(!r.moving() && r.list.len() == 1);
    }
    #[test]
    fn takes_clicks_in_every_material() {
        crate::monkey::apart("barclicks");
        let screen = crate::monkey::furnish(true, "dark");
        for (k, v) in [("bar_media", "on"), ("bar_status", "on"), ("bar_tray", "fold")] { crate::config::set_for_test(k, v); }
        sh(|s| { s.song.title = "A".into(); s.song.playing = true; s.tray = tray::some(); });
        for material in ["solid", "frost", "clear", "paper"] { for shape in ["whole", "float", "pieces"] {
            for (k, v) in [("material", material), ("bar_shape", shape)] { crate::config::set_for_test(k, v); }
            let (h, v) = win::open(fresh(screen), win::floating("AntiBloat.Test")).unwrap();
            let mut b = v.borrow_mut();
            (b.me, b.unfolded) = (h, true);
            b.settle();
            b.paint();
            assert!(b.hots.iter().any(|h| h.1 == Hit::Arrow) && b.hots.iter().any(|h| matches!(h.1, Hit::Tray(_))));
            // The rects are as high as the window, pieces are a little lower
            for (r, h) in &b.hots { assert_eq!(b.surface.holes(screen.scale, r.inset(8.0)), 0, "{material}, {shape}: {h:?}"); }
        } }
    }
    /// The copied bars must match the drawn ones
    #[test]
    fn copied_bars_look_like_drawn_ones() {
        crate::monkey::apart("hum");
        let screen = crate::monkey::furnish(true, "dark");
        for (k, v) in [("bar_media", "on"), ("bar_moves", "on")] { crate::config::set_for_test(k, v); }
        for material in ["solid", "paper"] {
        crate::config::set_for_test("material", material);
        sh(|s| { s.song.title = "A".into(); s.song.playing = true; });
        let (h, v) = win::open(fresh(screen), win::floating("AntiBloat.Test")).unwrap();
        let mut b = v.borrow_mut();
        b.me = h;
        b.settle();
        b.paint();
        assert!(b.bars.w > 0.0 && b.steps == [-1; 6]);
        b.level = [0.9, 0.2, 0.7, 1.0, 0.0, 0.5];
        b.hum();
        let steps = b.steps;
        assert!(steps.iter().all(|s| (0..STEPS).contains(s)) && steps.iter().any(|s| *s > 0), "{steps:?}");
        b.surface.save("hum-copied.bmp");
        let copied = b.surface.pixels();
        b.level = steps.map(|s| s as f32 / (STEPS - 1) as f32);
        b.paint();
        b.surface.save("hum-drawn.bmp");
        // Only the bars: the clock or another part may have changed in between
        let (p, wide) = (b.around(b.bars), b.surface.w as usize * 4);
        let now = b.surface.pixels();
        let most = (p.top as usize..p.bottom as usize).flat_map(|y| y * wide + p.left as usize * 4..y * wide + p.right as usize * 4).map(|i| now[i].abs_diff(copied[i])).max();
        assert!(most.is_some_and(|m| m < 60), "{material}: {most:?}");
        }
    }
    /// Start, numbered desktops and a clock in the middle: there, pressed, and the song next to them on common screens
    #[test]
    fn new_parts_are_where_they_belong() {
        crate::monkey::apart("barparts");
        let first = crate::monkey::furnish(true, "dark");
        for font in ["", "Cascadia Code"] { for (wide, scale) in [(1920, 1.0f32), (1920, 1.25), (2560, 1.0)] { for (shape, edge) in [("whole", "top"), ("float", "top"), ("pieces", "top"), ("float", "bottom")] {
            for (k, v) in [("font", font), ("bar_shape", shape), ("bar_edge", edge), ("bar_clock", "middle"), ("bar_desks_look", "numbers"), ("bar_start", "on"), ("desk_limit", "4"), ("live", "off"), ("bar_status", "on"), ("bar_moves", "on")] { crate::config::set_for_test(k, v); }
            sh(|s| { (s.song.title, s.song.artist, s.song.length) = ("Evening light".into(), "The Examples".into(), 200.0); });
            let screen = Screen { all: RECT { left: 0, top: 0, right: wide, bottom: 1080 }, scale, ..first };
            let mut b = fresh(screen);
            b.place = RECT { bottom: (b.high() * scale) as i32, ..screen.all };
            b.surface.size(wide, b.place.bottom);
            b.paint();
            let of = |h: Hit| b.hots.iter().find(|x| x.1 == h).unwrap_or_else(|| panic!("{shape} {edge} {wide}@{scale}: no {h:?}")).0;
            let (w, clock, song) = (wide as f32 / scale, of(Hit::Clock), of(Hit::Track));
            assert!((clock.x + clock.w / 2.0 - w / 2.0).abs() < 1.0, "the clock is in the middle");
            assert!(of(Hit::Start).right() <= of(Hit::Desk(0)).x + 1.0 && of(Hit::Desk(3)).right() < song.x && of(Hit::Next).right() <= clock.x && clock.right() < of(Hit::Stats).x, "{shape} {wide}@{scale}: in this order");
            for n in 0..3 { assert!((of(Hit::Desk(n + 1)).x - of(Hit::Desk(n)).x - 24.0).abs() < 0.1); }
            b.surface.save(&format!("barparts-{shape}-{edge}-{wide}-{scale}.bmp"));
        } } }
    }
    /// Names of every length, with and without a progress line: nothing lies on the line, and what fits is not cut
    #[test]
    fn the_song_stays_off_its_line() {
        use crate::monkey;
        monkey::apart("barsong");
        let first = monkey::furnish(true, "dark");
        for (k, v) in [("bar_media", "on"), ("bar_moves", "on"), ("live", "off"), ("bar_windows", "off")] { crate::config::set_for_test(k, v); }
        let mut wrong = vec![];
        for font in ["", "Cascadia Code"] { crate::config::set_for_test("font", font); for wide in [1280, 1920] { for scale in [1.0f32, 1.5] { for title in ["A", "Relentless", "A title that is much longer than the place there is for it in the bar"] { for artist in ["", "U2", "PRXSXNT", "Somebody Else", "An artist with friends, and all of them have to be named"] { for length in [0.0, 200.0] {
            sh(|s| { (s.song.title, s.song.artist, s.song.length, s.song.at, s.song.playing) = (title.into(), artist.into(), length, 140.0, false); });
            let screen = Screen { all: RECT { left: 0, top: 0, right: wide, bottom: wide * 9 / 16 }, scale, ..first };
            let mut b = fresh(screen);
            b.place = RECT { bottom: (b.high() * scale) as i32, ..screen.all };
            b.surface.size(wide, b.place.bottom);
            let l = monkey::texts(|| b.paint());
            let what = format!("\"{font}\" {wide}@{scale} {title:.12} / {artist:.12} / {length}");
            let of = |h: Hit| b.hots.iter().find(|x| x.1 == h).map(|x| x.0);
            // A narrow bar has no song
            let (Some(back), Some(track)) = (of(Hit::Back), of(Hit::Track)) else { assert!(wide as f32 / scale < 1000.0, "{what}: no song"); continue };
            let end = of(Hit::Seek).map_or(back.x, |r| r.x);
            assert_eq!(of(Hit::Seek).is_some(), length > 1.0);
            let names: Vec<_> = l.iter().filter(|t| !t.1 && (t.2 == title || t.2 == artist)).collect();
            for t in &names { if t.0.right() > end - 4.0 { wrong.push(format!("{what}: \"{:.12}\" ends at {:.0}, the line begins at {end:.0}", t.2, t.0.right())); } }
            let last = names.iter().map(|t| t.0.right()).fold(0.0, f32::max);
            if end - last > 40.0 { wrong.push(format!("{what}: a hole of {:.0}", end - last)); }
            if track.right() > end + 0.5 { wrong.push(format!("{what}: the title takes clicks of the line")); }
            if wide == 1920 && title.len() < 20 && artist.len() < 20 { for (s, f) in [(title, medium(13.5)), (artist, text(13.5))] { if !s.is_empty() && names.iter().find(|t| t.2 == s).is_none_or(|t| t.0.w < width(s, f) - 1.0) { wrong.push(format!("{what}: \"{s}\" is cut")); } } }
            if wide == 1920 && scale == 1.0 && title == "Relentless" { b.surface.save(&format!("barsong-{}-{}-{length}.bmp", if font.is_empty() { "windows" } else { "cascadia" }, artist.len())); }
        } } } } } }
        assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
    }
    /// The sound bars stay while something else in the bar moves, and the background that is kept for them has none in it
    #[test]
    fn sound_bars_stay_while_the_bar_moves() {
        crate::monkey::apart("barride");
        let screen = crate::monkey::furnish(true, "dark");
        for (k, v) in [("bar_media", "on"), ("bar_moves", "on"), ("live", "off"), ("bar_windows", "off")] { crate::config::set_for_test(k, v); }
        for material in ["solid", "clear", "paper"] {
            crate::config::set_for_test("material", material);
            sh(|s| { s.song.title = "A".into(); s.song.playing = true; });
            let (h, v) = win::open(fresh(screen), win::floating("AntiBloat.Test")).unwrap();
            let mut b = v.borrow_mut();
            b.me = h;
            b.settle();
            let look = |b: &Bar, p: RECT| { let (all, wide) = (b.surface.pixels(), b.surface.w as usize * 4); (p.top as usize..p.bottom as usize).flat_map(|y| all[y * wide + p.left as usize * 4..y * wide + p.right as usize * 4].to_vec()).collect::<Vec<u8>>() };
            let far = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 40).count();
            b.level = [0.0; 6];
            b.paint();
            let place = b.around(b.bars);
            let low = look(&b, place);
            b.level = [1.0; 6];
            b.paint();
            let high = look(&b, place);
            assert!(b.bars.w > 0.0 && far(&low, &high) > 100, "{material}: they can be seen");
            let key = b.rides.list.keys().find(|k| *k != "song").unwrap().clone();
            b.rides.list.get_mut(&key).unwrap().x = Glide::at(0.0); // it has a long way back
            b.paint();
            assert!(b.rides.moving(), "{material}");
            assert!(far(&look(&b, place), &high) < 40, "{material}: gone while something moves");
            for r in b.rides.list.values_mut() { let to = r.x.to; r.x.jump(to); r.fall.jump(1.0); }
            b.level = [0.0; 6];
            b.paint();
            assert!(!b.rides.moving() && far(&look(&b, place), &low) < 40, "{material}: an old picture of them is left");
        }
    }
    #[test]
    fn what_a_tick_costs() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let time = |name: &str, f: &mut dyn FnMut()| { f(); let t = Instant::now(); for _ in 0..50 { f(); } println!("{name:16} {:6.2} ms", t.elapsed().as_secs_f64() * 20.0); };
        let mut m = crate::sys::stats::Meter::default();
        let mut w = crate::sys::windows::Watcher::default();
        time("load", &mut || { m.read(false); });
        time("load, all of it", &mut || { m.read(true); });
        time("volume", &mut || { audio::level(); });
        time("open windows", &mut || { w.list(); });
        time("network", &mut || { crate::sys::stats::net(); });
        let mut b = fresh(win::screens()[0]);
        b.surface.size(1920, 36);
        sh(|s| { s.song.title = "A song with a title".into(); s.song.artist = "Somebody".into(); s.song.length = 200.0; });
        
        println!("engines read each time: {}", m.engines());
        let f = unsafe { GetForegroundWindow() };
        time("uncover", &mut || { if crate::sys::windows::is_window(f) { crate::sys::windows::uncover(f); } });
        time("covered", &mut || { win::covered(&win::screens()[0]); });
        let l: Vec<Vec<u8>> = (0..4000).map(|n| vec![1u8; n % 9000 + 100]).collect();
        drop(l);
        let t = Instant::now();
        crate::give_back();
        println!("giving memory back  {:.2} ms", t.elapsed().as_secs_f32() * 1000.0);
        time("text of the bar", &mut || { b.state(); });
        for m in ["solid", "frost", "clear"] { crate::config::set_for_test("material", m); time(&format!("painting, {m}"), &mut || b.paint()); }
        time("painting the bar", &mut || b.paint());
        for (m, moves) in [("paper", true), ("solid", true)] {
            for (k, v) in [("material", m), ("bar_moves", if moves { "on" } else { "off" })] { crate::config::set_for_test(k, v); }
            sh(|s| s.song.playing = true);
            b.paint();
            let mut n = 0.0;
            time(&format!("sound, {m}"), &mut || { n += 0.13; b.level = [n % 1.0; 6]; b.steps = [-1; 6]; b.hum(); });
        }
    }
    #[test]
    fn buttons_answer() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        crate::config::set_for_test("design", "linux");
        let (h, v) = win::open(fresh(win::screens()[0]), win::floating("AntiBloat.Test")).unwrap();
        let mut b = v.borrow_mut();
        b.me = h;
        b.surface.size(1920, 36);
        sh(|s| { s.song.title = "A song".into(); s.song.artist = "Somebody".into(); s.song.length = 200.0; s.song.can_seek = true; });
        b.paint();
        let hots = b.hots.clone();
        assert!(hots.iter().any(|h| h.1 == Hit::Next) && hots.iter().any(|h| h.1 == Hit::Clock));
        for (r, id) in hots {
            let at = LPARAM(((r.x + r.w / 2.0) as isize) | 15 << 16);
            if b.hit(at) != Some(id) { continue; }
            b.message(WM_MOUSEMOVE, WPARAM(0), at);
            assert_eq!(b.hover, Some(id));
            assert!(b.cursor(at) == IDC_HAND, "{id:?}");
            if id == Hit::Next { b.surface.save("bar.bmp"); }
        }
    }
    /// Everything enabled, all templates, narrow to wide: no overlaps
    #[test]
    fn a_full_bar_has_room_for_everything() {
        use crate::{config, monkey, templates::TEMPLATES};
        monkey::apart("fullbar");
        let (_one, _s) = mullvad::tests::stand_in(true);
        mullvad::set_for_test(Some(mullvad::State { stand: mullvad::Stand::On, country: "United Kingdom".into(), city: "A town with a very long name".into(), host: "gb-lon-wg-001".into() }));
        super::super::postcard::pretend(true);
        let mut wrong = vec![];
        for t in TEMPLATES { for busy in [false, true] {
            let design = t.id;
            let first = monkey::furnish(t.linux, "dark");
            config::set_for_test("design", design);
            let l: &[(&str, &str)] = if busy { &[("bar", "on"), ("bar_title", "on"), ("bar_moves", "on"), ("weather", "on"), ("own_text", "x"), ("bar_tray", "show"), ("bar_status", "on"), ("mullvad", "on"), ("mullvad_bar", "on"), ("shelf", "on"), ("live_privacy", "on"), ("bar_stats", "on")] } else { &[("bar", "on"), ("bar_media", "on"), ("bar_stats", "on")] };
            for (k, v) in l { config::set_for_test(k, v); }
            for apps in ["off", "icons", "names"] {
                config::set_for_test("bar_windows", apps);
                sh(|s| {
                    s.tray = if busy { [tray::some(), tray::some(), tray::some()].into_iter().flatten().collect() } else { vec![] };
                    s.windows = (0..if busy { 30 } else { 3 }).map(|n| crate::sys::windows::Window { h: n + 1, title: format!("Window {n} with a long title"), app: format!("test.app{}", n * 3), exe: String::new() }).collect();
                    (s.load.cpu, s.load.ram, s.load.gpu) = (1.0, 1.0, Some(1.0));
                    s.uses = if busy { (0..2).map(|k| crate::sys::watch::Use { kind: k, name: "A program".into(), now: true, last: 0 }).collect() } else { vec![] };
                });
                for wide in [1024, 1280, 1366, 1600, 1920, 2560, 3840] { for scale in [1.0f32, 1.5] {
                    let screen = Screen { all: RECT { left: 0, top: 0, right: wide, bottom: wide * 9 / 16 }, scale, ..first };
                    let mut b = fresh(screen);
                    b.place = RECT { bottom: (b.high() * scale) as i32, ..screen.all };
                    b.surface.size(wide, b.place.bottom);
                    b.seat();
                    let s = monkey::smudges(|| b.paint());
                    let w = wide as f32 / scale;
                    for c in s { wrong.push(format!("{design} {apps} busy {busy} {w}: {c}")); }
                    for (r, h) in &b.hots { if r.x < -0.5 || r.right() > w + 0.5 { wrong.push(format!("{design} {apps} busy {busy} {w}: {h:?} leaves the bar at {:.0}", r.x)); } }
                    for c in monkey::collisions(&b.hots, |a, b| matches!((a, b), (Hit::Track, Hit::Track))) { wrong.push(format!("{design} {apps} busy {busy} {w}: {c}")); }
                    if scale == 1.0 && matches!(wide, 1366 | 1920) { b.surface.save(&format!("fullbar-{design}-{apps}-{busy}-{wide}.bmp")); }
                } }
            }
        } }
        super::super::postcard::pretend(false);
        mullvad::set_for_test(None);
        assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
    }
}
