//! Quick panel: shortcuts, volume, Mullvad, music, calls, load, calendar.
use super::{REDRAW, bar, media, menu, pages::{MIXED, live::{self, Mixer}}, sh};
use crate::{config::cfg, sys::{self, audio, discord, media::Do}, ui::{Glide, draw::*, sign, theme, win::{self, DONE, Screen, View}}};
use std::time::Instant;
use windows::{Win32::{Foundation::*, System::SystemInformation::GetLocalTime, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::w};

const W: f32 = 372.0;
const EDGE: f32 = 26.0;
const AGAIN: usize = 4; // the keyboard back from Discord
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Quick(usize), Mute, Volume, Back, Play, Next, Seek, Month(i32), Today, Load, /** Per-app volume */ Unfold, Level(usize), Hush(usize), /** Window handle of the call */ Mic(isize), Deaf(isize), Leave(isize), Person(isize, usize), /** Location list, and the switch */ Vpn, Connect }
const QUICK: [(&str, &str, &str); 6] = [(sign::WIFI, "Network", "ms-availablenetworks:"), (sign::BLUETOOTH, "Bluetooth", "ms-settings:bluetooth"), (sign::SCREEN, "Display", "ms-settings:display"), (sign::SNIP, "Screenshot", "ms-screenclip:"), (sign::GEAR, "Settings", ""), (sign::POWER, "Power", "")];

struct Panel { me: HWND, screen: Screen, blind: super::hang::Blind, surface: Surface, shown: Glide, open: bool, hover: Option<Hit>, drag: Option<Hit>, part: f32, hots: Vec<(Rect, Hit)>, month: i32, high: f32, closed: Option<Instant>, history: Vec<f32>, unfolded: bool, mixer: Option<Mixer>, /** Time of the last click on a Discord button */ pressed: Option<Instant> }

pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    if cfg().linux() { return super::pages::open(screen); }
    let mut style = win::floating("Hyper.Panel");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Quick panel";
    let (h, v) = win::open(fresh(screen), style)?;
    v.borrow_mut().me = h;
    Ok(h)
}
/// For previews, without a window
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut p = fresh(screen);
    p.shown = Glide::at(1.0);
    p.layout();
    p.paint();
    let at = p.stands();
    let left = at.x + (EDGE * screen.scale) as i32;
    super::hang::tell(HWND::default(), super::hang::edge(&screen).map(|_| (left, left + (W * screen.scale) as i32)));
    Some((p.surface, at))
}
fn fresh(screen: Screen) -> Panel {
    Panel { me: HWND::default(), screen, blind: Default::default(), surface: Surface::default(), shown: Glide::at(0.0), open: false, hover: None, drag: None, part: 0.0, hots: vec![], month: 0, high: 700.0, closed: None, history: vec![], unfolded: false, mixer: None, pressed: None }
}
pub fn toggle() { win::post(sh(|s| s.panel), super::PANEL, 0, 0); }

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// Weekday of the 1st (0 Sunday) and number of days
pub fn month(year: i32, m: i32) -> (i32, i32) {
    let y = if m < 3 { year - 1 } else { year };
    let first = (y + y / 4 - y / 100 + y / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1] + 1) % 7;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    (first, [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1])
}
fn vpn() -> Option<sys::mullvad::State> { sys::mullvad::now().filter(|_| cfg().on("mullvad")) }
fn clock(s: f64) -> String { format!("{}:{:02}", s as u32 / 60, s as u32 % 60) }

impl Panel {
    fn begin(&mut self) {
        self.open = true;
        // The numbers come every second now
        win::post(sh(|s| s.hub), WM_TIMER, super::TICK, 0);
        self.month = 0;
        self.hover = None;
        self.screen = win::screen_at(win::pointer());
        if self.unfolded { live::collect(self.me, MIXED); }
        super::calls(true, false);
        self.layout();
        self.shown.slide(1.0, super::hang::out(self.high));
        self.paint();
        unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); }
        win::place(self.me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE);
        win::focus(self.me);
        super::tell_all(super::REDRAW); // the bar comes along, also over a film
        win::animate(self.me);
    }
    fn layout(&mut self) {
        let song = !sh(|s| s.song.title.is_empty());
        self.high = 86.0 + 84.0 + 58.0 + self.apps() + if song { 118.0 } else { 0.0 } + if vpn().is_some() { 58.0 } else { 0.0 } + sh(|s| s.calls.calls.len().min(live::COLUMNS)) as f32 * 74.0 + 104.0 + 262.0;
        self.surface.size(((W + 2.0 * EDGE) * self.screen.scale) as i32, ((self.high + 2.0 * EDGE) * self.screen.scale) as i32);
    }
    fn apps(&self) -> f32 { self.rows() as f32 * 34.0 }
    /// At most eight, fewer on small screens
    fn rows(&self) -> usize {
        let s = &self.screen;
        let room = (s.all.bottom - s.all.top) as f32 / s.scale - if vpn().is_some() { 858.0 } else { 800.0 } - sh(|s| s.calls.calls.len().min(live::COLUMNS)) as f32 * 74.0;
        self.mixer.as_ref().filter(|_| self.unfolded).map_or(0, |m| m.list.len().min(8).min((room / 34.0).max(1.0) as usize))
    }
    fn end(&mut self) { if self.open { self.mixer = None; super::calls(false, false); self.open = false; self.closed = Some(Instant::now()); self.shown.slide(0.0, super::hang::back(self.high)); win::animate(self.me); } }
    fn paint(&mut self) {
        let (t, sc) = (theme(), self.screen.scale);
        let (song, cover, load, volume) = sh(|s| (s.song.clone(), s.cover.clone(), s.load, s.volume));
        let mut hots: Vec<(Rect, Hit)> = vec![];
        let hover = self.hover;
        let soft = t.corner.min(10.0);
        self.surface.at.set(Some(self.stands()));
        let (at, hangs) = (self.stands(), super::hang::edge(&self.screen).is_some());
        self.surface.draw(sc, |c| { if hangs { super::hang::body(c, &t, rect(EDGE, EDGE, W, self.high), t.corner, &self.screen, at.x); } c.moved(EDGE, EDGE, || {
            let all = rect(0.0, 0.0, W, self.high);
            if !hangs { c.shadow(all, t.corner, 22.0, t.shade(0.5)); t.stand(c, all, t.corner, t.back, false); c.edge(all, t.corner, t.line, 1.0); }
            let (x, w) = (16.0, W - 32.0);
            c.text(&bar::time_text(false), rect(x + 4.0, 10.0, w, 44.0), Font(Face::Text, 34.0, 600), t.strong, Align::Left);
            c.text(&bar::date_text(w!("dddd, d MMMM yyyy")), rect(x + 5.0, 52.0, w, 22.0), text(13.5), t.ash, Align::Left);
            let mut y = 86.0;
            let k = w / 6.0;
            // With a wide font the names would touch
            let small = text(11.0 * ((k - 3.0) / QUICK.iter().map(|q| width(q.1, text(11.0))).fold(1.0, f32::max)).min(1.0));
            for (n, q) in QUICK.iter().enumerate() {
                let r = rect(x + n as f32 * k + (k - 44.0) / 2.0, y, 44.0, 44.0);
                c.round(r, t.corner.min(14.0), if hover == Some(Hit::Quick(n)) { t.over() } else { t.card });
                c.glyph(if n == 0 { bar::net_sign(sh(|s| s.net)) } else { q.0 }, r, 16.0, t.strong);
                c.text(q.1, rect(x + n as f32 * k - 4.0, y + 47.0, k + 8.0, 18.0), small, t.ash, Align::Center);
                hots.push((r, Hit::Quick(n)));
            }
            y += 84.0;
            let r = rect(x, y, w, 46.0 + self.apps());
            c.round(r, soft, t.card);
            let (v, mute) = volume.unwrap_or((0.0, true));
            let v = if self.drag == Some(Hit::Volume) { self.part } else { v };
            let b = rect(x + 6.0, y + 6.0, 34.0, 34.0);
            if hover == Some(Hit::Mute) { c.round(b, soft - 2.0, t.over()); }
            c.glyph(bar::sound_sign(volume), b, 16.0, t.strong);
            hots.push((b, Hit::Mute));
            self.line(c, rect(x + 50.0, y + 23.0, w - 138.0, 0.0), v, Hit::Volume, if mute { t.ash } else { t.accent }, &mut hots);
            c.text(&bar::percent(v), rect(x + w - 82.0, y, 42.0, 46.0), medium(12.5), t.text, Align::Right);
            let b = rect(x + w - 36.0, y + 8.0, 30.0, 30.0);
            if hover == Some(Hit::Unfold) { c.round(b, soft - 2.0, t.over()); }
            c.glyph(if self.unfolded { sign::UP } else { sign::DOWN }, b, 9.0, t.ash);
            hots.push((b, Hit::Unfold));
            if let Some(m) = self.mixer.as_ref().filter(|_| self.unfolded) {
                for (i, p) in m.list.iter().take(self.rows()).enumerate() {
                    let (n, z) = (i + 2, y + 44.0 + i as f32 * 34.0);
                    let (v, mute) = m.level(n);
                    let v = if self.drag == Some(Hit::Level(n)) { self.part } else { v };
                    let a = rect(x + 14.0, z + 7.0, 20.0, 20.0);
                    match (!p.exe.is_empty()).then(|| super::icon(&p.exe, (20.0 * sc).round() as i32)).flatten() { Some(i) => c.image(&i, a, 0.0, 1.0), None => c.glyph("\u{E7F8}", a, 14.0, t.ash) }
                    c.text(&p.name, rect(x + 44.0, z, 104.0, 34.0), text(12.5), if mute { t.ash } else { t.text }, Align::Left);
                    self.line(c, rect(x + 156.0, z + 17.0, w - 210.0, 0.0), v, Hit::Level(n), if mute { t.ash } else { t.accent }, &mut hots);
                    let b = rect(x + w - 38.0, z + 2.0, 30.0, 30.0);
                    if hover == Some(Hit::Hush(n)) { c.round(b, soft - 2.0, t.over()); }
                    c.glyph(bar::sound_sign(Some((v, mute))), b, 13.0, t.text);
                    hots.push((b, Hit::Hush(n)));
                }
            }
            y += 58.0 + self.apps();
            if let Some(v) = vpn() {
                use sys::mullvad::Stand;
                let r = rect(x, y, w, 46.0);
                c.round(r, soft, if hover == Some(Hit::Vpn) { t.over() } else { t.card });
                hots.push((r, Hit::Vpn));
                let on = matches!(v.stand, Stand::On | Stand::Busy);
                c.glyph(super::vpn::lock(v.stand), rect(x + 6.0, y, 34.0, 46.0), 15.0, if v.stand == Stand::Blocked { t.warn } else { t.strong });
                c.text("Mullvad", rect(x + 50.0, y, 70.0, 46.0), medium(13.0), t.strong, Align::Left);
                c.text(&if v.stand == Stand::On { v.place() } else { v.says().into() }, rect(x + 116.0, y, w - 186.0, 46.0), text(12.5), t.ash, Align::Left);
                let b = rect(x + w - 54.0, y + 12.0, 40.0, 22.0);
                c.round(b, 11.0, if on { t.accent } else { t.raised });
                if hover == Some(Hit::Connect) { c.edge(b.inset(-2.5), 13.5, t.faint, 1.0); }
                c.round(rect(if on { b.right() - 19.0 } else { b.x + 3.0 }, b.y + 3.0, 16.0, 16.0), 8.0, if on { t.on_accent } else { t.ash });
                hots.push((b.inset(-6.0), Hit::Connect));
                y += 58.0;
            }
            if !song.title.is_empty() {
                c.round(rect(x, y, w, 106.0), soft, t.card);
                let a = rect(x + 12.0, y + 12.0, 60.0, 60.0);
                match &cover { Some(i) => { c.image(i, a, t.corner.min(8.0), 1.0); c.edge(a, t.corner.min(8.0), t.strong.a(0.1), 1.0); } None => { c.round(a, t.corner.min(8.0), t.fold); c.glyph(sign::NOTE, a, 22.0, t.ash); } }
                c.text(&song.title, rect(x + 84.0, y + 14.0, w - 200.0, 22.0), medium(14.0), t.strong, Align::Left);
                c.text(&song.artist, rect(x + 84.0, y + 36.0, w - 200.0, 20.0), text(12.5), t.ash, Align::Left);
                for (n, (s, h)) in [(sign::BACK, Hit::Back), (if song.playing { sign::PAUSE } else { sign::PLAY }, Hit::Play), (sign::NEXT, Hit::Next)].into_iter().enumerate() {
                    let b = rect(x + w - 112.0 + n as f32 * 34.0, y + 22.0, 34.0, 34.0);
                    if hover == Some(h) { c.round(b, soft - 2.0, t.over()); }
                    c.glyph(s, b, 14.0, t.strong);
                    hots.push((b, h));
                }
                if song.length > 1.0 {
                    let p = if self.drag == Some(Hit::Seek) { self.part } else { (song.position() / song.length) as f32 };
                    c.text(&clock(p as f64 * song.length), rect(x + 12.0, y + 80.0, 40.0, 16.0), text(11.0), t.ash, Align::Left);
                    c.text(&clock(song.length), rect(x + w - 52.0, y + 80.0, 40.0, 16.0), text(11.0), t.ash, Align::Right);
                    self.line(c, rect(x + 56.0, y + 88.0, w - 112.0, 0.0), p, Hit::Seek, t.accent, &mut hots);
                }
                y += 118.0;
            }
            let calls = sh(|s| s.calls.calls.clone());
            for call in calls.iter().take(live::COLUMNS) {
                let id = call.window;
                c.round(rect(x, y, w, 62.0), soft, t.card);
                c.glyph("\u{E717}", rect(x + 8.0, y, 38.0, 62.0), 17.0, t.good);
                c.text(&call.name, rect(x + 48.0, y + 11.0, 106.0, 20.0), medium(13.5), t.strong, Align::Left);
                c.text(if call.place.is_empty() || calls.len() > 1 { &call.client } else { &call.place }, rect(x + 48.0, y + 31.0, 106.0, 18.0), text(12.0), t.ash, Align::Left);
                for (i, p) in call.people.iter().take(4).enumerate().collect::<Vec<_>>().into_iter().rev() {
                    let a = rect(x + 160.0 + i as f32 * 18.0, y + 18.0, 26.0, 26.0);
                    c.round(a.inset(-2.0), 16.0, if hover == Some(Hit::Person(id, i)) { t.accent } else { t.card });
                    if call.fresh { hots.push((a, Hit::Person(id, i))); }
                    match sh(|s| s.faces.get(&p.name).cloned()) { Some(f) => c.image(&f, a, 13.0, 1.0), None => { c.round(a, 14.0, t.raised); c.text(&p.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect::<String>(), a, medium(12.0), t.strong, Align::Center); } }
                }
                for (n, (s, h, ink)) in [(if call.mute { "\u{F781}" } else { "\u{E720}" }, Hit::Mic(id), if call.mute { t.bad } else { t.strong }), (if call.deaf { "\u{E74F}" } else { "\u{E7F6}" }, Hit::Deaf(id), if call.deaf { t.bad } else { t.strong }), ("\u{E778}", Hit::Leave(id), t.bad)].into_iter().enumerate() {
                    let b = rect(x + w - 98.0 + n as f32 * 31.0, y + 15.0, 30.0, 32.0);
                    if hover == Some(h) { c.round(b, soft - 2.0, t.over()); }
                    c.glyph(s, b, 14.0, ink);
                    hots.push((b, h));
                }
                y += 74.0;
            }
            let r = rect(x, y, w, 92.0);
            c.round(r, soft, if hover == Some(Hit::Load) { t.over() } else { t.card });
            hots.push((r, Hit::Load));
            for (n, (name, v)) in [("CPU", Some(load.cpu)), ("GPU", load.gpu), ("Memory", Some(load.ram))].into_iter().enumerate() {
                let k = w / 3.0;
                let cx = x + k * n as f32 + 32.0;
                let v = v.unwrap_or(0.0);
                c.ring(cx, y + 38.0, 17.0, v, 4.5, t.faint, if v > 0.9 { t.warn } else { t.accent });
                c.text(&bar::percent(v), rect(cx + 25.0, y + 19.0, k - 50.0, 20.0), medium(14.0), t.strong, Align::Left);
                c.text(name, rect(cx + 25.0, y + 38.0, k - 50.0, 18.0), text(11.5), t.ash, Align::Left);
            }
            let p: Vec<(f32, f32)> = self.history.iter().enumerate().map(|(i, v)| (x + 14.0 + i as f32 * (w - 28.0) / 59.0, y + 84.0 - v * 14.0)).collect();
            c.path(&p, t.ash.a(0.7), 1.2);
            y += 104.0;
            let now = unsafe { GetLocalTime() };
            let n = now.wYear as i32 * 12 + now.wMonth as i32 - 1 + self.month;
            let (year, m) = (n.div_euclid(12), n.rem_euclid(12) + 1);
            let head = rect(x + 6.0, y, 200.0, 30.0);
            c.text(&format!("{} {year}", MONTHS[m as usize - 1]), head, medium(14.0), t.strong, Align::Left);
            hots.push((head, Hit::Today));
            for (i, (s, by)) in [(sign::LEFT, -1), (sign::RIGHT, 1)].into_iter().enumerate() { let b = rect(x + w - 68.0 + i as f32 * 34.0, y, 32.0, 30.0); if hover == Some(Hit::Month(by)) { c.round(b, soft - 2.0, t.over()); } c.glyph(s, b, 11.0, t.text); hots.push((b, Hit::Month(by))); }
            y += 34.0;
            let monday = first_day() as i32; // 0: weeks begin on Monday
            let k = w / 7.0;
            for i in 0..7 { let d = (i + monday + 1) % 7; c.text(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"][d as usize], rect(x + i as f32 * k, y, k, 22.0), text(11.5), t.ash, Align::Center); }
            y += 24.0;
            let (first, days) = month(year, m);
            let skip = (first - 1 - monday).rem_euclid(7);
            for d in 1..=days {
                let i = d - 1 + skip;
                let b = rect(x + (i % 7) as f32 * k + (k - 30.0) / 2.0, y + (i / 7) as f32 * 31.0, 30.0, 30.0);
                let today = self.month == 0 && d == now.wDay as i32;
                if today { c.round(b, t.corner.min(15.0), t.accent); }
                c.text(&d.to_string(), b, if today { bold(12.5) } else { text(12.5) }, if today { t.on_accent } else { t.text }, Align::Center);
            }
        }); });
        self.hots = hots;
        self.put();
    }
    fn line(&self, c: &Canvas, r: Rect, v: f32, id: Hit, color: Color, hots: &mut Vec<(Rect, Hit)>) {
        let t = theme();
        let on = self.hover == Some(id) || self.drag == Some(id);
        c.round(rect(r.x, r.y - 2.0, r.w, 4.0), 2.0, t.faint);
        c.round(rect(r.x, r.y - 2.0, r.w * v.clamp(0.0, 1.0), 4.0), 2.0, color);
        if on { c.round(rect(r.x + r.w * v - 6.0, r.y - 6.0, 12.0, 12.0), 6.0, t.strong); }
        hots.push((rect(r.x, r.y - 12.0, r.w, 24.0), id));
    }
    fn put(&mut self) {
        let (p, at) = (self.shown.now(), self.stands());
        if super::hang::edge(&self.screen).is_some() { return self.blind.show(&self.surface, self.me, at, p, rect(EDGE, EDGE, W, self.high), self.screen.scale); }
        self.surface.show(self.me, at.x, at.y - ((1.0 - p) * 18.0 * self.screen.scale) as i32, p);
    }
    fn stands(&self) -> POINT {
        let (s, sc) = (self.screen, self.screen.scale);
        let bar = if cfg().on("bar") { cfg().num("bar_height") } else { 0.0 };
        if cfg().on("bar") && cfg().get("bar_edge") == "bottom" { return POINT { x: s.all.right - self.surface.w + ((EDGE - 10.0) * sc) as i32, y: s.all.bottom - self.surface.h + ((EDGE - 8.0 - bar) * sc) as i32 }; }
        if let Some(b) = super::hang::edge(&s) { return POINT { x: s.all.right - self.surface.w + ((EDGE - super::hang::CURVE) * sc) as i32, y: b - (EDGE * sc) as i32 }; }
        let top = bar;
        POINT { x: s.all.right - self.surface.w + ((EDGE - 10.0) * sc) as i32, y: s.all.top + ((top + 8.0 - EDGE) * sc) as i32 }
    }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let (x, y) = win::spot(l, self.screen.scale); self.hots.iter().rev().find(|h| h.0.has((x - EDGE, y - EDGE))).map(|h| h.1) }
    fn pull(&mut self, l: LPARAM) {
        let x = win::spot(l, self.screen.scale).0 - EDGE;
        if let Some((r, _)) = self.hots.iter().find(|h| Some(h.1) == self.drag) { self.part = ((x - r.x) / r.w).clamp(0.0, 1.0); }
        if let (Some(Hit::Level(n)), Some(m)) = (self.drag, &self.mixer) { m.set(n, self.part); }
        if self.drag == Some(Hit::Volume) { audio::set(self.part); sh(|s| s.volume = Some((self.part, false))); }
        self.paint();
    }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Quick(4) => { self.end(); sys::ourselves("--settings"); }
            Hit::Quick(5) => super::launcher::power_menu(win::pointer(), false),
            Hit::Quick(n) => { self.end(); sys::start(QUICK[n].2, ""); }
            Hit::Mute => { let m = sh(|s| s.volume).is_some_and(|v| v.1); audio::mute(!m); sh(|s| s.volume = audio::level()); self.paint(); }
            Hit::Back => media(Do::Back), Hit::Next => media(Do::Next),
            Hit::Play => { sh(|s| { s.song.at = s.song.position(); s.song.seen = Some(Instant::now()); s.song.playing ^= true; }); media(Do::Toggle); self.paint(); }
            Hit::Month(by) => { self.month += by; self.paint(); }
            Hit::Today => { self.month = 0; self.paint(); }
            Hit::Load => { self.end(); sys::ourselves("--tasks"); }
            Hit::Unfold => { self.unfolded ^= true; if self.unfolded { live::collect(self.me, MIXED); } else { self.mixer = None; } self.layout(); self.paint(); }
            Hit::Hush(n) => { if let Some(m) = &self.mixer { m.hush(n, !m.level(n).1); } self.paint(); }
            Hit::Mic(w) | Hit::Deaf(w) | Hit::Leave(w) => {
                self.pressed = Some(Instant::now());
                super::press(w, match h { Hit::Mic(_) => discord::Do::Mute, Hit::Deaf(_) => discord::Do::Deaf, _ => discord::Do::Leave });
                self.layout();
                self.paint();
            }
            Hit::Person(w, n) => if let Some(who) = sh(|s| s.calls.calls.iter().find(|c| c.window == w).and_then(|c| Some(c.people.get(n)?.name.clone()))) { self.pressed = Some(Instant::now()); super::ask(w, &who); },
            Hit::Vpn => { let (at, k) = (self.stands(), self.screen.scale); self.end(); super::vpn::toggle(POINT { x: at.x + ((EDGE + W / 2.0) * k) as i32, y: if cfg().get("bar_edge") == "bottom" { win::pointer().y } else { at.y + ((EDGE - 8.0) * k) as i32 } }); }
            Hit::Connect => { super::vpn::switch(!vpn().is_some_and(|v| matches!(v.stand, sys::mullvad::Stand::On | sys::mullvad::Stand::Busy))); self.paint(); }
            Hit::Volume | Hit::Seek | Hit::Level(_) => {}
        }
    }
}

/// From the locale, 0 is Monday
pub fn first_day() -> u32 {
    use windows::Win32::Globalization::*;
    let mut b = [0u16; 4];
    unsafe { GetLocaleInfoEx(None, LOCALE_IFIRSTDAYOFWEEK, Some(&mut b)); }
    (b[0] as u32).wrapping_sub(48).min(6)
}

impl View for Panel {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            // Clicking the clock already closed the panel through the focus loss, so don't reopen it
            super::PANEL => if self.open { self.end() } else if self.closed.is_none_or(|t| t.elapsed().as_millis() > 200) { self.begin() },
            // Only when there are new numbers, or the line would run ahead with every window that opens
            super::LOAD => { self.history.push(sh(|s| s.load.cpu)); if self.history.len() > 60 { self.history.remove(0); } }
            REDRAW => {
                if self.open && self.drag.is_none() { let h = self.high; self.layout(); if h != self.high || !self.shown.moving() { self.paint(); } }
            }
            MIXED => if w.0 != 0 { let m = *unsafe { Box::from_raw(w.0 as *mut Mixer) }; if self.open && self.unfolded { self.mixer = Some(m); self.layout(); self.paint(); } },
            WM_SIZE if super::asked() && self.open => self.paint(),
            super::FRONT => { self.pressed = None; self.end(); }
            super::VPN | super::CALL => if self.open && self.drag.is_none() { self.layout(); self.paint(); },
            WM_MOUSEMOVE if w.0 & 1 == 0 && self.drag.is_some() => { self.drag = None; self.paint(); }
            WM_MOUSEMOVE => { if self.drag.is_some() { self.pull(l); return DONE; } let h = self.hit(l); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if let Some(h @ (Hit::Volume | Hit::Seek | Hit::Level(_))) = self.hit(l) && (h != Hit::Seek || sh(|s| s.song.can_seek)) { self.drag = Some(h); unsafe { SetCapture(self.me); } self.pull(l); },
            WM_LBUTTONUP => {
                if let Some(d) = self.drag.take() {
                    unsafe { let _ = ReleaseCapture(); }
                    if d == Hit::Seek { let to = self.part as f64 * sh(|s| s.song.length); sh(|s| (s.song.at, s.song.seen) = (to, Some(Instant::now()))); media(Do::Seek(to)); }
                    self.paint();
                } else if let Some(h) = self.hit(l) { self.act(h); }
            }
            WM_RBUTTONUP => if let Some(h @ Hit::Person(..)) = self.hit(l) { self.act(h); },
            WM_MOUSEWHEEL => { let v = audio::level().map_or(0.0, |v| v.0) + win::wheel(w) * 0.04; audio::set(v); sh(|s| s.volume = audio::level()); self.paint(); }
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => self.end(), VK_SPACE => self.act(Hit::Play), VK_LEFT => self.act(Hit::Month(-1)), VK_RIGHT => self.act(Hit::Month(1)), _ => return None },
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !menu::is_open() { if super::by_discord(self.pressed) { win::timer(self.me, AGAIN, 40); } else { self.end(); } } return None; }
            WM_TIMER if w.0 == AGAIN => { win::stop(self.me, AGAIN); if self.open && !super::take_back(self.me) { self.end(); } }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool {
        self.put();
        if !self.open && !self.shown.moving() { win::hide(self.me); super::hang::tell(self.me, None); self.surface.free(); crate::trim(); return false; }
        self.shown.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unfolds_the_mixer() {
        let (_one, _s) = sys::mullvad::tests::stand_in(true);
        sys::mullvad::set_for_test(None);
        crate::monkey::apart("panel");
        let s = crate::monkey::furnish(false, "dark");
        let h = open(s).unwrap();
        let v = win::find(h).unwrap();
        let with = |f: &mut dyn FnMut(&mut Panel)| f(unsafe { &mut *(&mut *v.borrow_mut() as *mut dyn View as *mut Panel) });
        let mut before = 0.0;
        with(&mut |p| { p.begin(); before = p.high; p.act(Hit::Unfold); });
        crate::monkey::pump(500);
        with(&mut |p| {
            let n = p.rows();
            assert_eq!(p.high, before + n as f32 * 34.0);
            assert!(p.hots.iter().filter(|x| matches!(x.1, Hit::Level(_))).count() == n && p.hots.iter().filter(|x| matches!(x.1, Hit::Leave(_))).count() == 2);
            assert!(p.hots.iter().all(|x| x.0.x >= 0.0 && x.0.right() <= W && x.0.bottom() <= p.high));
            p.shown.jump(1.0);
            let l = crate::monkey::smudges(|| p.paint());
            assert!(l.is_empty(), "{l:?}");
            let c = crate::monkey::collisions(&p.hots, |a, b| matches!((a, b), (Hit::Vpn, Hit::Connect) | (Hit::Person(..), Hit::Person(..))));
            assert!(c.is_empty(), "{c:?}");
            if std::env::var_os("AB_PICTURES").is_some() { p.surface.save("panel-clean.bmp"); }
        });
        win::close(h);
    }
    /// A window that opens is no new number
    #[test]
    fn the_line_only_grows_with_the_load() {
        crate::monkey::apart("panelline");
        let mut p = fresh(crate::monkey::furnish(false, "dark"));
        for _ in 0..5 { p.message(REDRAW, WPARAM(0), LPARAM(0)); }
        assert!(p.history.is_empty());
        for _ in 0..70 { p.message(super::super::LOAD, WPARAM(0), LPARAM(0)); }
        assert_eq!(p.history.len(), 60);
    }
    #[test]
    fn calendar_is_right() {
        assert_eq!(super::month(2026, 12), (2, 31)); // Tuesday
        assert_eq!(super::month(2028, 2), (2, 29));
        assert_eq!(super::month(2027, 1), (5, 31)); // Friday
    }
}
