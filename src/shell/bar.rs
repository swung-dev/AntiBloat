//! The bar at the top of each screen. Painted only when something on it has changed.
use super::{PANEL, REDRAW, RELOAD, SOUND, media, menu, sh, tray};
use crate::{config::cfg, sys::{self, audio, desktops, media::Do, mullvad, stats::Net}, ui::{Glide, draw::*, ground, sign, theme, win::{self, DONE, Screen, View}}};
use std::{rc::Rc, time::Instant};
use windows::{
    Win32::{Foundation::*, Globalization::*, UI::{Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, Shell::*, WindowsAndMessaging::*}},
    core::w,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Desk(usize), Track, Seek, Back, Play, Next, Stats, Arrow, Tray(usize), Net, Sound, Battery, Clock, Shield, Vpn }
const DOCKED: u32 = win::APP + 50;

struct Bar { me: HWND, screen: Screen, /** Where it stands, below other bars. */ place: RECT, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, pressed: Option<Hit>, shown: String, dot: Glide, unfolded: bool, seek: Option<f32>, covered: bool, wheel_at: Option<Instant>, /** The bars that move with the sound. */ level: [f32; 6], top: f32, bars: Rect, /** The heights that are on the screen. */ steps: [i32; 6], /** Every height once, to copy from, and how they were drawn. */ strip: Surface, look: (i32, u32, u32, u32, u32) }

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
pub fn percent(v: f32) -> String { format!("{}%", (v * 100.0).round() as i32) }
pub fn sound_sign(v: Option<(f32, bool)>) -> &'static str { match v { None | Some((_, true)) => sign::MUTE, Some((l, _)) => sign::SOUND[if l < 0.01 { 0 } else if l < 0.34 { 1 } else if l < 0.67 { 2 } else { 3 }] } }
pub fn net_sign(n: Option<Net>) -> &'static str { match n { Some(Net::Wifi) => sign::WIFI, Some(Net::None) => sign::OFFLINE, _ => sign::CABLE } }

fn fresh(screen: Screen) -> Bar { Bar { me: HWND::default(), screen, place: RECT::default(), surface: Surface::default(), hots: vec![], hover: None, pressed: None, shown: String::new(), dot: Glide::at(desktops::now() as f32), unfolded: false, seek: None, covered: false, wheel_at: None, level: [0.0; 6], top: 0.02, bars: Rect::default(), steps: [-1; 6], strip: Surface::default(), look: Default::default() } }
pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    let b = fresh(screen);
    let (h, v) = win::open(b, win::floating("AntiBloat.Bar"))?;
    let mut b = v.borrow_mut();
    b.me = h;
    { let mut d = b.data(); d.uCallbackMessage = DOCKED; tray::ask(ABM_NEW, &mut d); }
    b.settle();
    b.paint();
    // A game that changes the size of the screen gets a new bar, and is still there
    b.covered = super::taken(&b.screen);
    if !b.covered { unsafe { let _ = ShowWindow(h, SW_SHOWNA); } }
    Ok(h)
}

/// For a picture, without a window.
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut b = fresh(screen);
    let h = (b.high() * screen.scale).round() as i32;
    b.place = RECT { bottom: screen.all.top + h, ..screen.all };
    b.surface.size(screen.all.right - screen.all.left, h);
    b.level = [0.5, 0.9, 0.7, 1.0, 0.6, 0.8];
    b.paint();
    Some((b.surface, POINT { x: screen.all.left, y: screen.all.top }))
}

impl Bar {
    fn data(&self) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.me, ..Default::default() } }
    fn high(&self) -> f32 { cfg().num("bar_height") }
    /// Reserves the space, so that maximised windows stop below.
    fn settle(&mut self) {
        let h = (self.high() * self.screen.scale).round() as i32;
        let mut d = self.data();
        d.uEdge = ABE_TOP;
        d.rc = RECT { bottom: self.screen.all.top + h, ..self.screen.all };
        tray::ask(ABM_QUERYPOS, &mut d);
        d.rc.bottom = d.rc.top + h;
        // Asking for the same place again would only wake up everybody else
        if d.rc == self.place && self.surface.h == h { return; }
        tray::ask(ABM_SETPOS, &mut d);
        self.place = d.rc;
        self.surface.size(d.rc.right - d.rc.left, h);
        win::place(self.me, d.rc, HWND_TOPMOST, SET_WINDOW_POS_FLAGS(0));
    }
    /// Out of sight while a game or a film has the screen to itself. The space stays reserved, so no other window moves.
    fn cover(&mut self, now: bool) {
        if now == self.covered { return; }
        (self.covered, self.hover) = (now, None);
        if now { win::hide(self.me); } else { self.shown.clear(); self.update(); unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); } }
    }
    /// Everything that is on the bar, as one text. Same text, same picture.
    fn state(&self) -> String {
        let c = cfg();
        let song = sh(|s| s.song.clone());
        let line = if song.length > 1.0 { (song.position() / song.length * 110.0 * self.screen.scale as f64) as i32 } else { -1 };
        let s = sh(|s| format!("{}{}{:?}{:?}{:?}{:?}{}{}", percent(s.load.cpu), percent(s.load.ram), s.load.gpu.map(percent), s.net, s.battery, s.volume.map(|v| ((v.0 * 100.0) as i32, v.1)), s.returned, s.cover.as_ref().map_or(0, |c| Rc::as_ptr(c) as usize)));
        let tray = if c.get("bar_tray") != "off" { let l = tray::list(); sh(|s| l.iter().map(|n| s.tray[*n].image.as_ref().map_or(0, |i| Rc::as_ptr(i) as usize).to_string()).collect::<String>()) } else { String::new() };
        let vpn = if c.on("mullvad") { mullvad::now().map(|v| format!("{:?}{}", v.stand, v.city)) } else { None };
        let title = if c.on("bar_title") { win::title_of(HWND(sh(|s| s.front) as _)) } else { String::new() };
        format!("{}{}|{}/{}|{}{}{}{line}|{s}|{tray}|{vpn:?}|{title}|{:?}{}", time_text(false), date_text(w!("ddd d MMM")), desktops::now(), desktops::places(), song.title, song.artist, song.playing, self.hover, self.unfolded)
    }
    fn paint(&mut self) {
        let (mut t, c, sc, h) = (theme(), cfg(), self.screen.scale, self.high());
        let clear = ground::material() == ground::Material::Clear;
        if clear && let Some(b) = ground::bright_at(self.place) { t = t.on_wall(b); }
        let wide = self.surface.w as f32 / sc;
        let mid = h / 2.0;
        let mut hots: Vec<(Rect, Hit)> = vec![];
        let hover = self.hover;
        let (dot, seek, unfolded, level) = (self.dot.now(), self.seek, self.unfolded, self.level);
        let mut bars = Rect::default();
        self.surface.at.set(Some(POINT { x: self.place.left, y: self.place.top }));
        self.surface.draw(sc, |g| {
            t.stand(g, rect(0.0, 0.0, wide, h), 0.0, t.back, true);
            // Lit from the left in the Linux template, like the edge of the island
            if clear { g.blend(rect(0.0, 0.0, wide, h), 0.0, (0.0, 0.0), (0.0, h), &[(0.0, Color(if t.dark { 0 } else { 0xFFFFFF }, 0.30)), (1.0, Color(if t.dark { 0 } else { 0xFFFFFF }, 0.0))]); } else if t.linux { let i = if t.dark { 0xFFFFFF } else { 0x000000 }; g.blend(rect(0.0, h - 1.0, wide, 1.0), 0.0, (0.0, 0.0), (wide, 0.0), &[(0.0, Color(i, 0.4)), (1.0, Color(i, 0.11))]); } else { g.fill(rect(0.0, h - 1.0, wide, 1.0), t.line); }
            let hot = |hots: &mut Vec<(Rect, Hit)>, x: f32, w: f32, id: Hit| { if hover == Some(id) { g.round(rect(x, 4.0, w, h - 9.0), t.corner.min(8.0), t.over()); } hots.push((rect(x, 0.0, w, h), id)); };
            let size = if t.linux { 13.5 } else { 13.0 };
            let (f, m, strong) = (text(size), medium(size), Font(Face::Text, size, if t.linux { 700 } else { 650 }));

            // Left: the desktops, and the window in front
            let mut x = if t.linux { 18.0 } else { 14.0 };
            let n = desktops::places();
            if c.on("bar_desks") && n > 1 {
                for i in 0..n {
                    let near = (1.0 - (i as f32 - dot).abs()).clamp(0.0, 1.0);
                    let w = 8.0 + 16.0 * near;
                    hots.push((rect(x - 4.0, 0.0, w + 8.0, h), Hit::Desk(i)));
                    let rest = if hover == Some(Hit::Desk(i)) { t.ash } else { t.faint };
                    g.round(rect(x, mid - 4.0, w, 8.0), 4.0, rest.mix(if t.linux { t.strong } else { t.accent }, near));
                    x += w + if t.linux { 9.0 } else { 8.0 };
                }
                x += 10.0;
            }
            if c.on("bar_title") { let s = win::title_of(HWND(sh(|s| s.front) as _)); g.text(&s, rect(x, 0.0, (wide / 2.0 - 330.0 - x).max(0.0), h - 1.0), f, t.ash, Align::Left); }

            // Right, from the edge inwards
            let mut x = wide - if t.linux { 19.0 } else { 16.0 };
            let time = time_text(false);
            let tw = width(&time, strong);
            let date = if c.on("clock_date") { date_text(w!("ddd d MMM")) } else { String::new() };
            let dw = if date.is_empty() { 0.0 } else { width(&date, f) + 10.0 };
            hot(&mut hots, x - tw - dw - 8.0, tw + dw + 16.0, Hit::Clock);
            g.text(&time, rect(x - tw, 0.0, tw + 2.0, h - 1.0), strong, t.strong, Align::Left);
            g.text(&date, rect(x - tw - dw, 0.0, dw, h - 1.0), f, t.ash, Align::Left);
            x -= tw + dw + 16.0;
            if c.on("bar_status") {
                let (net, battery, volume) = sh(|s| (s.net, s.battery, s.volume));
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
            if c.on("mullvad") && let Some(v) = mullvad::now() {
                let ink = match v.stand { mullvad::Stand::Blocked => t.warn, mullvad::Stand::Off => t.ash, mullvad::Stand::Busy => t.strong.a(0.55), _ => t.strong };
                let name = if v.stand == mullvad::Stand::On { v.city.as_str() } else { v.says() };
                let w = if c.on("mullvad_city") { width(name, f).min(120.0) + 6.0 } else { 0.0 };
                x -= w + 28.0;
                hot(&mut hots, x, w + 28.0, Hit::Vpn);
                g.glyph(super::vpn::lock(v.stand), rect(x, 0.0, 28.0, h - 1.0), 13.0 * t.give(hover == Some(Hit::Vpn)), ink);
                if w > 0.0 { g.text(name, rect(x + 26.0, 0.0, w - 5.0, h - 1.0), f, ink, Align::Left); }
                x -= 6.0;
            }
            if sh(|s| s.returned) > 0 { x -= 28.0; hot(&mut hots, x, 28.0, Hit::Shield); g.glyph(sign::SHIELD, rect(x, 0.0, 28.0, h - 1.0), 14.5, t.warn); x -= 6.0; }
            if c.on("bar_stats") {
                g.fill(rect(x, mid - 7.0, 1.0, 14.0), t.faint);
                let l = sh(|s| s.load);
                let end = x - 6.0;
                x -= 14.0;
                let num = width("00%", m);
                let parts: Vec<(&str, f32)> = [("RAM", Some(l.ram)), ("GPU", l.gpu), ("CPU", Some(l.cpu))].into_iter().filter_map(|(n, v)| Some((n, v?))).collect();
                let total: f32 = parts.iter().map(|p| num + width(p.0, f) + 42.0).sum::<f32>();
                hot(&mut hots, x - total + 8.0, end - x + total - 8.0, Hit::Stats);
                for (name, v) in parts {
                    let nw = width(name, f);
                    x -= num; g.text(&percent(v), rect(x - 6.0, 0.0, num + 6.0, h - 1.0), m, t.strong, Align::Right);
                    x -= 7.0 + nw; g.text(name, rect(x, 0.0, nw + 1.0, h - 1.0), f, t.ash, Align::Left);
                    x -= 14.0; g.ring(x, mid, 5.6, v, 2.2, t.faint, if t.linux { t.strong } else if v > 0.9 { t.warn } else { t.accent });
                    x -= 21.0;
                }
                x -= 2.0;
            }
            let trays = if c.get("bar_tray") == "off" { vec![] } else { tray::list() };
            if !trays.is_empty() {
                let show = c.get("bar_tray") == "show" || unfolded;
                if show { for n in trays.iter().rev() { x -= 26.0; hot(&mut hots, x, 26.0, Hit::Tray(*n)); if let Some(i) = sh(|s| s.tray.get(*n).and_then(|i| i.image.clone())) { g.image(&i, rect(x + 5.0, mid - 8.5, 16.0, 16.0), 0.0, 1.0); } } }
                if c.get("bar_tray") == "fold" { x -= 24.0; hot(&mut hots, x, 24.0, Hit::Arrow); g.glyph(if unfolded { sign::RIGHT } else { sign::LEFT }, rect(x, 0.0, 24.0, h - 1.0), 10.0, t.ash); }
            }

            // Middle: the song. Line and buttons keep their place, the title grows to the left
            bars = Rect::default();
            let song = sh(|s| s.song.clone());
            if c.on("bar_media") && !song.title.is_empty() && x > wide / 2.0 + 200.0 {
                let fixed = wide / 2.0;
                let (tw, aw) = (width(&song.title, m).min(230.0), width(&song.artist, f).min(150.0));
                let mut x = fixed - 14.0 - tw - if aw > 0.0 { aw + 10.0 } else { 0.0 } - 32.0;
                hots.push((rect(x - 6.0, 0.0, fixed - x, h), Hit::Track));
                if c.on("bar_moves") { let whole = |v: f32| (v * sc).round() / sc; bars = rect(whole(x - 33.0), whole(mid - 9.0), 23.0, 17.0); hots.push((rect(x - 39.0, 0.0, 33.0, h), Hit::Track)); sound(g, bars, &level, t.sound.a(if song.playing { 1.0 } else { 0.5 })); }
                let r = rect(x, mid - 11.5, 22.0, 22.0);
                match sh(|s| s.cover.clone()) { Some(i) => { g.image(&i, r, t.corner.min(5.0), 1.0); g.edge(r, t.corner.min(5.0), t.strong.a(0.1), 1.0); } None => { g.round(r, t.corner.min(5.0), t.fold); g.glyph(sign::NOTE, r, 11.0, t.ash); } }
                x += 32.0;
                g.text(&song.title, rect(x, 0.0, tw + 1.0, h - 1.0), m, t.strong, Align::Left);
                g.text(&song.artist, rect(x + tw + 10.0, 0.0, aw + 1.0, h - 1.0), f, t.ash, Align::Left);
                if song.length > 1.0 {
                    let part = seek.unwrap_or((song.position() / song.length) as f32);
                    let k = if hover == Some(Hit::Seek) || seek.is_some() { 2.5 } else { 1.5 };
                    g.round(rect(fixed, mid - k - 0.5, 110.0, 2.0 * k), k, t.faint);
                    if part > 0.005 { g.round(rect(fixed, mid - k - 0.5, 110.0 * part, 2.0 * k), k, t.accent); }
                    hots.push((rect(fixed, 0.0, 110.0, h), Hit::Seek));
                }
                let mut x = fixed + 119.0;
                for (s, id) in [(sign::BACK, Hit::Back), (if song.playing { sign::PAUSE } else { sign::PLAY }, Hit::Play), (sign::NEXT, Hit::Next)] { hot(&mut hots, x, 25.0, id); g.glyph(s, rect(x, 0.0, 25.0, h - 1.0), 11.5 * t.give(hover == Some(id)), t.strong); x += 25.0; }
            }
        });
        self.hots = hots;
        (self.bars, self.steps) = (bars, if ground::material() == ground::Material::Solid { [-1; 6] } else { self.steps });
        let r = self.place;
        self.surface.show(self.me, r.left, r.top, 1.0);
    }
    /// One step of the bars. Measured against the loudest moment of the last seconds, so quiet listening moves them as well.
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
        // Steps of half a pixel: less would not be seen
        let now = self.level.map(|l| (l.clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as i32);
        if self.bars.w == 0.0 || self.covered || now == self.steps { return; }
        let (r, k, t) = (self.bars, self.screen.scale, theme());
        let ink = t.sound.a(if playing { 1.0 } else { 0.5 });
        let (cell, high) = ((4.0 * k).round() as i32, (r.h * k).ceil() as i32);
        // Over glass each place has another ground, so there is nothing to copy
        if ground::material() != ground::Material::Solid { self.steps = now; return self.paint(); }
        // Every height is drawn once. From then on pieces are copied, fifteen times a second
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
    fn update(&mut self) { if self.covered { return; } let s = self.state(); if s != self.shown { self.shown = s; self.paint(); } }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = win::spot(l, self.screen.scale); self.hots.iter().rev().find(|(r, _)| r.has(p)).map(|h| h.1) }
    fn part_of(&self, l: LPARAM) -> f32 { let x = win::spot(l, self.screen.scale).0; self.hots.iter().find(|h| h.1 == Hit::Seek).map_or(0.0, |(r, _)| ((x - r.x) / r.w).clamp(0.0, 1.0)) }
    fn act(&mut self, h: Hit, button: u32) {
        let at = win::pointer();
        // Below the middle of the part that was pressed
        let under = || { let r = self.hots.iter().find(|x| x.1 == h).map_or(Rect::default(), |x| x.0); POINT { x: self.place.left + ((r.x + r.w / 2.0) * self.screen.scale) as i32, y: self.place.bottom } };
        if h == Hit::Vpn { return if button == WM_RBUTTONUP { super::vpn::options(under()) } else { super::vpn::toggle(under()) }; }
        if button == WM_RBUTTONUP && !matches!(h, Hit::Tray(_)) { return settings_menu(at, false); }
        match h {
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
            Hit::Seek | Hit::Vpn => {}
        }
    }
}

const STEPS: i32 = 24; // heights a bar can have
fn stick(g: &Canvas, x: f32, y: f32, level: f32, c: Color) { let h = 2.5 + level * 11.5; g.round(rect(x, y + 15.0 - h, 2.5, h), 1.2, c); }
fn sound(g: &Canvas, r: Rect, level: &[f32; 6], c: Color) { for (i, l) in level.iter().enumerate() { stick(g, r.x + i as f32 * 4.0, r.y, *l, c); } }

/// The menu on a free place of the bar and the dock.
pub fn settings_menu(at: POINT, up: bool) {
    use menu::{item, line};
    menu::show(vec![
        item(sign::GEAR, "AntiBloat settings", || sys::ourselves("--settings")),
        item(sign::SHIELD, "Remove bloat", || sys::ourselves("--settings debloat")),
        line(),
        item(sign::PULSE, "Task Manager", || sys::ourselves("--tasks")),
        item(sign::GEAR, "Windows settings", || sys::start("ms-settings:", "")),
        item(sign::SCREEN, "Show the desktop", || unsafe { use windows::Win32::System::Com::*; if !crate::DRY && let Ok(s) = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL) { let _ = s.ToggleDesktop(); } }),
        line(),
        item(sign::CLOSE, "Quit AntiBloat", || win::post(sh(|s| s.hub), super::QUIT, 0, 0)),
    ], at, up);
}

impl View for Bar {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            REDRAW => {
                self.cover(super::taken(&self.screen));
                if self.dot.to != desktops::now() as f32 { self.dot.go(desktops::now() as f32, 240.0); win::animate(self.me); }
                self.update();
            }
            SOUND => self.hum(),
            RELOAD => { if self.surface.h != (self.high() * self.screen.scale).round() as i32 { self.settle(); } self.shown.clear(); self.update(); }
            DOCKED => match w.0 as u32 {
                ABN_POSCHANGED => { let was = self.place; self.settle(); if was != self.place { self.paint(); } }
                // Explorer does not tell this each time, so it is only one more reason to look
                ABN_FULLSCREENAPP => win::post(sh(|s| s.hub), WM_TIMER, super::SCAN, 0),
                _ => {}
            },
            WM_WINDOWPOSCHANGED => { tray::ask(ABM_WINDOWPOSCHANGED, &mut self.data()); return None; }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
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
            WM_RBUTTONUP | WM_MBUTTONUP => match self.hit(l) { Some(h) => self.act(h, m), None if m == WM_RBUTTONUP => settings_menu(win::pointer(), false), _ => {} },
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
            WM_DESTROY => { tray::ask(ABM_REMOVE, &mut self.data()); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some_and(|h| h != Hit::Seek || sh(|s| s.song.can_seek))) }
    fn touched(&mut self) { if !self.covered { self.paint(); } }
    fn frame(&mut self) -> bool { self.paint(); self.dot.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What one second of standing still costs, part by part.
    /// The bars that move with the sound are copied, not drawn. They have to look the same.
    #[test]
    fn copied_bars_look_like_drawn_ones() {
        crate::monkey::apart("hum");
        let screen = crate::monkey::furnish(true, "dark");
        for (k, v) in [("bar_media", "on"), ("bar_moves", "on")] { crate::config::set_for_test(k, v); }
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
        let most = b.surface.pixels().iter().zip(&copied).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most.is_some_and(|m| m < 40), "{most:?}");
    }
    #[test]
    fn what_a_tick_costs() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let time = |name: &str, f: &mut dyn FnMut()| { f(); let t = Instant::now(); for _ in 0..50 { f(); } println!("{name:16} {:6.2} ms", t.elapsed().as_secs_f64() * 20.0); };
        let mut m = crate::sys::stats::Meter::default();
        let mut w = crate::sys::windows::Watcher::default();
        time("load", &mut || { m.read(); });
        time("volume", &mut || { audio::level(); });
        time("open windows", &mut || { w.list(); });
        time("network", &mut || { crate::sys::stats::net(); });
        let mut b = fresh(win::screens()[0]);
        b.surface.size(1920, 36);
        sh(|s| { s.song.title = "A song with a title".into(); s.song.artist = "Somebody".into(); s.song.length = 200.0; });
        time("text of the bar", &mut || { b.state(); });
        time("painting the bar", &mut || b.paint());
    }
    /// Moves the pointer over the buttons without a pointer: every one of them answers.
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
}
