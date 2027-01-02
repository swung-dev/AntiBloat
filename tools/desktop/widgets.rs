//! Widgets on the wallpaper: clocks, song, month, load, photo, countdown, note. Click-through, except in move mode.
use super::{bar, sh, sums};
use crate::{config::{self, cfg}, sys::{media::Pixels, weather, windows as open}, ui::{Theme, draw::*, ground, theme, win::{self, DONE, Screen, View}}};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::BTreeMap};
use windows::{Win32::{Foundation::*, System::SystemInformation::GetLocalTime, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::w};

/// Centre, relative to the screen
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Spot(pub f32, pub f32);
/// Option and default position
const ALL: [(&str, Spot); 9] = [("w_words", Spot(0.5, 0.80)), ("w_weather", Spot(0.86, 0.24)), ("w_note", Spot(0.14, 0.24)), ("w_photo", Spot(0.17, 0.50)), ("w_count", Spot(0.86, 0.46)), ("w_clock", Spot(0.5, 0.30)), ("w_song", Spot(0.5, 0.62)), ("w_month", Spot(0.86, 0.72)), ("w_load", Spot(0.14, 0.80))];
struct Thing { me: HWND, key: usize, screen: Screen, surface: Surface, shown: String, held: Option<(POINT, POINT)>, at: POINT }
thread_local! { static PHOTO: std::cell::RefCell<Option<(String, Image)>> = const { std::cell::RefCell::new(None) }; static ASKED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; static MOVES: Cell<bool> = const { Cell::new(false) }; static LIST: std::cell::RefCell<Vec<(usize, HWND)>> = const { std::cell::RefCell::new(vec![]) }; static ABOVE: Cell<bool> = const { Cell::new(false) }; }

fn on(key: &str) -> bool { !matches!(cfg().get(key), "off" | "") }
pub fn wanted() -> bool { ALL.iter().any(|a| on(a.0)) }
pub fn build(main: Screen) {
    fetch(sh(|s| s.hub), false);
    LIST.with_borrow_mut(|l| {
        l.retain(|(k, h)| { let on = on(ALL[*k].0); if !on { win::close(*h); } on });
        for (k, a) in ALL.iter().enumerate() {
            if !on(a.0) || l.iter().any(|x| x.0 == k) { continue; }
            let mut s = win::floating("Hyper.Thing");
            s.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let Ok((h, v)) = win::open(Thing { me: HWND::default(), key: k, screen: main, surface: Surface::default(), shown: String::new(), held: None, at: POINT::default() }, s) else { continue };
            v.borrow_mut().me = h;
            l.push((k, h));
            v.borrow_mut().update(true);
            unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
            down(h, ABOVE.get());
        }
        for (_, h) in l.iter() { if let Some(v) = win::find(*h) && let Ok(mut v) = v.try_borrow_mut() { v.message(super::RELOAD, WPARAM(0), LPARAM(0)); } }
    });
}
pub fn end() { LIST.with_borrow_mut(|l| for (_, h) in l.drain(..) { win::close(h); }); }
pub fn tell() { LIST.with_borrow(|l| for (_, h) in l { win::post(*h, super::REDRAW, 0, 0); }); }
pub fn down(h: HWND, above: bool) { win::place(h, RECT::default(), if above { HWND_TOPMOST } else { HWND_BOTTOM }, SWP_NOMOVE | SWP_NOSIZE); if !above { unsafe { let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// "Show desktop" raises the desktop above our widgets, so raise them too
pub fn front(h: HWND) {
    let desk = matches!(win::class_of(h).as_str(), "WorkerW" | "Progman");
    if ABOVE.replace(desk) != desk { LIST.with_borrow(|l| for (_, h) in l { down(*h, desk); }); }
}
pub fn moving(on: bool) { MOVES.set(on); LIST.with_borrow(|l| for (_, h) in l { win::post(*h, super::RELOAD, 0, 0); if on { down(*h, true); } else { down(*h, ABOVE.get()); } }); }
pub fn is_moving() -> bool { MOVES.get() }

pub fn words(h: u32, m: u32) -> String {
    const N: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    let five = (m + 2) / 5;
    let h = N[((h + (five > 6) as u32) % 12) as usize];
    match five { 0 | 12 => format!("{} o'clock", if five == 12 { N[N.iter().position(|n| *n == h).unwrap_or(0)] } else { h }), 1 => format!("five past {h}"), 2 => format!("ten past {h}"), 3 => format!("quarter past {h}"), 4 => format!("twenty past {h}"), 5 => format!("twenty-five past {h}"), 6 => format!("half past {h}"), 7 => format!("twenty-five to {h}"), 8 => format!("twenty to {h}"), 9 => format!("quarter to {h}"), 10 => format!("ten to {h}"), _ => format!("five to {h}") }
}
fn light(s: f32) -> Font { Font(Face::Text, s, 250) }

impl Thing {
    fn k(&self) -> f32 { self.screen.scale * cfg().num("w_size") / 100.0 }
    fn size(&self) -> (f32, f32) { match ALL[self.key].0 { "w_clock" => match cfg().get("w_clock") { "stack" => (320.0, 330.0), "words" => (560.0, 150.0), "line" => (520.0, 60.0), "hands" => (260.0, 260.0), _ => (620.0, 230.0) }, "w_song" => (420.0, 110.0), "w_words" => (900.0, 130.0), "w_weather" => (290.0, 176.0), "w_note" => (300.0, 200.0), "w_photo" => (360.0, 270.0), "w_count" => (300.0, 150.0), "w_month" => (262.0, 262.0), _ => (250.0, 120.0) } }
    fn state(&self) -> String {
        match ALL[self.key].0 {
            "w_clock" => bar::time_text(false) + &bar::date_text(w!("dddd, d MMMM")),
            "w_song" => sh(|s| format!("{}{}{}{}", s.song.title, s.song.artist, s.song.playing, s.cover.as_ref().map_or(0, |c| std::rc::Rc::as_ptr(c) as usize))),
            "w_month" => bar::date_text(w!("d MMMM yyyy")),
            "w_words" => format!("{:?}", super::words_now()),
            "w_weather" => format!("{:?}", super::weather_now()),
            "w_note" => super::jot::newest(),
            "w_photo" => PHOTO.with_borrow(|p| p.as_ref().map(|p| p.0.clone()).unwrap_or_default()),
            "w_count" => format!("{:?}", days()),
            _ => sh(|s| format!("{:.0}{:.0}{:?}", s.load.cpu * 50.0, s.load.ram * 100.0, s.load.gpu.map(|g| (g * 50.0) as i32))),
        }
    }
    fn update(&mut self, anew: bool) {
        if !anew && !MOVES.get() && covered(&self.screen) { return; }
        let s = self.state();
        if anew || s != self.shown { self.shown = s; self.paint(); }
    }
    fn stand(&self) -> POINT {
        let c = cfg();
        let p = c.spots.get(ALL[self.key].0).copied().unwrap_or(ALL[self.key].1);
        let a = self.screen.all;
        POINT { x: a.left + ((a.right - a.left) as f32 * p.0) as i32 - self.surface.w / 2, y: a.top + ((a.bottom - a.top) as f32 * p.1) as i32 - self.surface.h / 2 }
    }
    fn paint(&mut self) {
        let (k, (w, h)) = (self.k(), self.size());
        self.surface.size((w * k) as i32, (h * k) as i32);
        if self.held.is_none() { self.at = self.stand(); }
        let r = RECT { left: self.at.x, top: self.at.y, right: self.at.x + self.surface.w, bottom: self.at.y + self.surface.h };
        let base = theme();
        let t = base.on_wall(ground::bright_at(r).unwrap_or(if base.dark { 0.1 } else { 0.8 }));
        self.surface.draw(k, |c| {
            if MOVES.get() { c.round(rect(0.0, 0.0, w, h), 14.0, t.strong.a(0.10)); c.edge(rect(0.0, 0.0, w, h), 14.0, t.strong.a(0.6), 1.5); }
            match ALL[self.key].0 { "w_clock" => clock(c, &t, &base, w, h), "w_song" => song(c, &t, w, h), "w_month" => month(c, &t, &base, w), "w_words" => sung(c, &t, w), "w_weather" => sky(c, &t, w), "w_note" => note(c, &t, w), "w_photo" => picture_of(c, w, h, k), "w_count" => count(c, &t, w), _ => load(c, &t, &base, w) }
        });
        self.surface.show(self.me, self.at.x, self.at.y, 1.0);
    }
}
/// By a maximised or full screen window
pub fn covered(s: &Screen) -> bool { let h = unsafe { GetForegroundWindow() }; open::is_window(h) && (unsafe { IsZoomed(h) }.as_bool() || win::fills(h, s)) && { let r = win::rect_of(h); (r.left + r.right) / 2 >= s.all.left && (r.left + r.right) / 2 < s.all.right } }
fn write(c: &Canvas, t: &Theme, s: &str, r: Rect, f: Font, ink: Color, a: Align) { let dark = Color(if t.dark { 0 } else { 0xFFFFFF }, 0.10); for (x, y) in [(0.0, 1.5), (1.2, 0.0), (-1.2, 0.0), (0.0, -1.0)] { c.text(s, Rect { x: r.x + x, y: r.y + y, ..r }, f, dark, a); } c.text(s, r, f, ink, a); }
fn clock(c: &Canvas, t: &Theme, base: &Theme, w: f32, h: f32) {
    let time = bar::time_text(false);
    let now = unsafe { GetLocalTime() };
    let date = bar::date_text(w!("dddd, d MMMM"));
    match cfg().get("w_clock") {
        "stack" => { let (a, b) = time.split_once(':').unwrap_or((&time, "")); let b = b.split(' ').next().unwrap_or(b); let f = Font(Face::Text, 158.0, 800); write(c, t, &format!("{a:0>2}"), rect(0.0, 0.0, w, 158.0), f, t.strong, Align::Center); write(c, t, b, rect(0.0, 134.0, w, 158.0), f, base.accent.seen(Color(if t.dark { 0x202020 } else { 0xE8E8E8 }, 1.0), 2.4), Align::Center); write(c, t, &date, rect(0.0, 292.0, w, 28.0), medium(17.0), t.strong, Align::Center); }
        "words" => { write(c, t, &words(now.wHour as u32, now.wMinute as u32), rect(0.0, 10.0, w, 80.0), light(56.0), t.strong, Align::Center); write(c, t, &date, rect(0.0, 96.0, w, 28.0), medium(17.0), t.text, Align::Center); }
        "line" => write(c, t, &format!("{time}   {date}"), rect(0.0, 0.0, w, h), medium(26.0), t.strong, Align::Center),
        "hands" => {
            let (x, y, r) = (w / 2.0, h / 2.0, 118.0);
            for n in 0..60 { let (s, k) = (n as f32 / 60.0 * std::f32::consts::TAU).sin_cos(); let big = n % 5 == 0; let a = if big { r - 15.0 } else { r - 6.0 }; c.line((x + s * a, y - k * a), (x + s * r, y - k * r), t.strong.a(if big { 0.95 } else { 0.4 }), if big { 3.0 } else { 1.4 }); }
            let hand = |part: f32, long: f32, thick: f32, ink: Color| { let (s, k) = (part * std::f32::consts::TAU).sin_cos(); c.line((x - s * 14.0, y + k * 14.0), (x + s * long, y - k * long), ink, thick); };
            hand((now.wHour as f32 % 12.0 + now.wMinute as f32 / 60.0) / 12.0, 62.0, 6.5, t.strong);
            hand(now.wMinute as f32 / 60.0, 94.0, 4.5, t.strong);
            c.round(rect(x - 6.0, y - 6.0, 12.0, 12.0), 6.0, base.ring);
        }
        _ => { let (a, half) = time.split_once(' ').unwrap_or((&time, "")); write(c, t, a, rect(0.0, 0.0, w, 176.0), Font(Face::Text, 172.0, 200), t.strong, Align::Center); write(c, t, &if half.is_empty() { date } else { format!("{half}  \u{B7}  {date}") }, rect(0.0, 180.0, w, 32.0), medium(20.0), t.strong, Align::Center); }
    }
}
fn song(c: &Canvas, t: &Theme, w: f32, h: f32) {
    let (s, cover) = sh(|s| (s.song.clone(), s.cover.clone()));
    if s.title.is_empty() { return; }
    let r = rect(5.0, (h - 88.0) / 2.0, 88.0, 88.0);
    c.shadow(r, 12.0, 5.0, 0.35);
    match cover { Some(i) => c.image(&i, r, 12.0, if s.playing { 1.0 } else { 0.7 }), None => { c.round(r, 12.0, t.strong.a(0.2)); c.glyph(crate::ui::sign::NOTE, r, 28.0, t.strong); } }
    write(c, t, &s.title, rect(110.0, 24.0, w - 116.0, 34.0), Font(Face::Text, 23.0, 650), t.strong, Align::Left);
    write(c, t, &s.artist, rect(110.0, 57.0, w - 116.0, 26.0), medium(16.0), t.text, Align::Left);
}
fn month(c: &Canvas, t: &Theme, base: &Theme, w: f32) {
    let now = unsafe { GetLocalTime() };
    let (first, days) = super::panel::month(now.wYear as i32, now.wMonth as i32);
    write(c, t, super::panel::MONTHS[now.wMonth as usize - 1], rect(8.0, 2.0, w, 32.0), bold(19.0), t.strong, Align::Left);
    let start = super::panel::first_day() as i32;
    let cell = (w - 10.0) / 7.0;
    for i in 0..7 { write(c, t, ["M", "T", "W", "T", "F", "S", "S"][((start + i) % 7) as usize], rect(5.0 + i as f32 * cell, 38.0, cell, 22.0), text(12.0), t.ash, Align::Center); }
    let skip = (first + 6 - start).rem_euclid(7);
    for d in 1..=days {
        let i = skip + d - 1;
        let r = rect(5.0 + (i % 7) as f32 * cell, 62.0 + (i / 7) as f32 * 32.0, cell, 32.0);
        let on = d == now.wDay as i32;
        if on { c.round(rect(r.x + cell / 2.0 - 14.0, r.y + 2.0, 28.0, 28.0), 14.0, base.ring); }
        write(c, t, &d.to_string(), r, if on { bold(13.5) } else { text(13.5) }, if on { crate::ui::themes::ink_on(base.ring) } else { t.strong }, Align::Center);
    }
}
fn days() -> Option<(String, i64)> { if super::postcard::drawing() { return Some(("Summer".into(), 176)); } sums::until(cfg().get("w_count"), super::answers::today()) }
fn sung(c: &Canvas, t: &Theme, w: f32) {
    let Some((now, next)) = super::words_now() else { return };
    let size = (40.0 * (w - 20.0) / width(&now, bold(40.0)).max(1.0)).clamp(20.0, 40.0);
    write(c, t, &now, rect(0.0, 6.0, w, 64.0), bold(size), t.strong, Align::Center);
    write(c, t, &next, rect(0.0, 78.0, w, 34.0), medium(20.0), t.ash, Align::Center);
}
fn sky(c: &Canvas, t: &Theme, w: f32) {
    let Some(x) = super::weather_now() else { return };
    let f = cfg().get("weather_unit") == "f";
    bar::sky(c, rect(4.0, 14.0, 66.0, 60.0), x.sky, x.night, 44.0, t.strong);
    write(c, t, &weather::degrees(x.now, f), rect(78.0, 2.0, w - 80.0, 62.0), Font(Face::Text, 54.0, 250), t.strong, Align::Left);
    write(c, t, &format!("{}, {}", x.place, x.sky.says().to_lowercase()), rect(80.0, 62.0, w - 80.0, 22.0), medium(13.5), t.text, Align::Left);
    let cell = (w - 8.0) / 4.0;
    for (n, d) in x.days.iter().take(4).enumerate() {
        let r = rect(4.0 + n as f32 * cell, 98.0, cell, 76.0);
        write(c, t, if n == 0 { "Today" } else { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.week.min(6)] }, Rect { h: 18.0, ..r }, text(12.0), t.ash, Align::Center);
        bar::sky(c, rect(r.x, r.y + 19.0, r.w, 30.0), d.sky, false, 19.0, t.strong);
        write(c, t, &format!("{} {}", weather::degrees(d.high, f), weather::degrees(d.low, f)), rect(r.x, r.y + 52.0, r.w, 20.0), medium(12.5), t.strong, Align::Center);
    }
}
fn note(c: &Canvas, t: &Theme, w: f32) {
    let s = super::jot::newest();
    if s.is_empty() { return; }
    for (x, y) in [(0.0, 1.4), (1.0, 0.0)] { c.lines(&s, rect(8.0 + x, 6.0 + y, w - 16.0, 190.0), medium(17.0), Color(if t.dark { 0 } else { 0xFFFFFF }, 0.12)); }
    c.lines(&s, rect(8.0, 6.0, w - 16.0, 190.0), medium(17.0), t.strong);
}
fn count(c: &Canvas, t: &Theme, w: f32) {
    let Some((name, n)) = days() else { return write(c, t, "Write it like: Holiday, 21 jun", rect(0.0, 50.0, w, 30.0), medium(15.0), t.strong, Align::Center) };
    let day = if n.abs() == 1 { "day" } else { "days" };
    write(c, t, &if n == 0 { "Today".to_string() } else { n.abs().to_string() }, rect(0.0, 0.0, w, 100.0), Font(Face::Text, 88.0, 250), t.strong, Align::Center);
    write(c, t, &if n == 0 { name } else if n > 0 { format!("{day} until {name}") } else { format!("{day} since {name}") }, rect(0.0, 104.0, w, 28.0), medium(17.0), t.strong, Align::Center);
}
fn picture_of(c: &Canvas, w: f32, h: f32, k: f32) {
    PHOTO.with_borrow(|p| if let Some((_, i)) = p {
        let s = ((w - 24.0) / (i.w as f32 / k)).min((h - 24.0) / (i.h as f32 / k));
        let (iw, ih) = (i.w as f32 / k * s, i.h as f32 / k * s);
        let r = rect((w - iw) / 2.0, (h - ih) / 2.0, iw, ih);
        c.shadow(r, 14.0, 8.0, 0.4);
        c.image(i, r, 14.0, 1.0);
    });
}
/// Loads the photo on a thread. `now`: synchronously, for previews.
fn fetch(hub: HWND, now: bool) {
    let p = std::path::PathBuf::from(cfg().get("w_photo"));
    if p.as_os_str().is_empty() { return PHOTO.set(None); }
    if super::postcard::drawing() { return photo("example".into(), crate::ui::wall::paint("silk", 640, 440, 4, crate::ui::wall::inks(true))); }
    let turn = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 600);
    let key = format!("{}{}", p.display(), if p.is_dir() { turn } else { 0 });
    if ASKED.with_borrow(|a| *a == key) { return; }
    ASKED.set(key.clone());
    let most = (720.0 * cfg().num("w_size") / 100.0) as u32;
    let read = move || -> Option<(String, Pixels)> {
        use crate::viewer::{self, Kind, picture};
        let one = if p.is_dir() { let mut l: Vec<_> = std::fs::read_dir(&p).ok()?.flatten().map(|e| e.path()).filter(|p| viewer::kind(p) == Some(Kind::Picture)).collect(); l.sort(); if l.is_empty() { return None; } l.swap_remove((turn.wrapping_mul(2_654_435_761) >> 7) as usize % l.len()) } else { p };
        let f = picture::read(&one).ok()?.film.into_iter().next()?.0;
        let s = (most as f32 / f.w.max(f.h) as f32).min(1.0);
        Some((key, if s >= 1.0 { f } else { picture::smaller((f.w, f.h, &f.data), (f.w as f32 * s) as u32, (f.h as f32 * s) as u32)? }))
    };
    if now { if let Some((k, p)) = read() { photo(k, p); } return; }
    let h = hub.0 as isize;
    std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } if let Some(x) = read() { win::post(HWND(h as _), super::PHOTO, Box::into_raw(Box::new(x)) as usize, 0); } });
}
pub fn forget() { PHOTO.set(None); ASKED.take(); }
pub fn photo(key: String, p: Pixels) { PHOTO.set(Some((key, Image::new(p.w, p.h, p.data)))); tell(); }
pub fn minute(hub: HWND) { if on("w_photo") { fetch(hub, false); }
    if on("w_count") || on("w_note") { tell(); } }
fn load(c: &Canvas, t: &Theme, base: &Theme, w: f32) {
    let l = sh(|s| s.load);
    for (n, (name, v)) in [("Processor", Some(l.cpu)), ("Memory", Some(l.ram)), ("Graphics", l.gpu)].into_iter().filter_map(|(n, v)| Some((n, v?))).enumerate() {
        let y = 6.0 + n as f32 * 37.0;
        write(c, t, name, rect(6.0, y, 140.0, 20.0), medium(13.0), t.strong, Align::Left);
        write(c, t, &bar::percent(v), rect(w - 76.0, y, 70.0, 20.0), medium(13.0), t.strong, Align::Right);
        let b = rect(6.0, y + 23.0, w - 12.0, 4.0);
        c.round(b, 2.0, t.strong.a(0.25));
        c.round(Rect { w: (b.w * v.clamp(0.0, 1.0)).max(4.0), ..b }, 2.0, base.ring);
    }
}
impl View for Thing {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            super::REDRAW => self.update(false),
            super::RELOAD => self.update(true),
            // Everything else is click-through
            WM_NCHITTEST if !MOVES.get() => return Some(LRESULT(HTTRANSPARENT as isize)),
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_LBUTTONDOWN => { self.held = Some((win::pointer(), self.at)); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE if w.0 & 1 == 0 => self.held = None,
            WM_MOUSEMOVE => if let Some((from, was)) = self.held {
                let p = win::pointer();
                let snap = |v: i32| (v as f32 / (12.0 * self.screen.scale)).round() as i32 * (12.0 * self.screen.scale) as i32;
                self.at = POINT { x: snap(was.x + p.x - from.x), y: snap(was.y + p.y - from.y) };
                self.surface.show(self.me, self.at.x, self.at.y, 1.0);
            },
            WM_LBUTTONUP => if let Some((_, was)) = self.held.take() {
                unsafe { let _ = ReleaseCapture(); }
                let r = RECT { left: self.at.x, top: self.at.y, right: self.at.x + self.surface.w, bottom: self.at.y + self.surface.h };
                let others = LIST.with_borrow(|l| l.iter().map(|x| x.1).filter(|h| *h != self.me).collect::<Vec<_>>());
                if super::occupied(r, others.into_iter().chain(sh(|s| s.bars.clone()))) { self.at = was; self.surface.show(self.me, was.x, was.y, 1.0); return DONE; }
                let a = self.screen.all;
                let s = Spot((((self.at.x + self.surface.w / 2 - a.left) as f32) / (a.right - a.left) as f32).clamp(0.02, 0.98), (((self.at.y + self.surface.h / 2 - a.top) as f32) / (a.bottom - a.top) as f32).clamp(0.02, 0.98));
                config::change(|c| { c.spots.insert(ALL[self.key].0.into(), s); });
                self.paint();
            },
            WM_RBUTTONUP => moving(false),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_SIZEALL }
}
/// For previews, without windows
pub fn picture(screen: Screen) -> Vec<(Surface, POINT)> {
    fetch(HWND::default(), true);
    ALL.iter().enumerate().filter(|(_, a)| on(a.0)).map(|(k, _)| { let mut t = Thing { me: HWND::default(), key: k, screen, surface: Surface::default(), shown: String::new(), held: None, at: POINT::default() }; t.paint(); let at = t.stand(); (t.surface, at) }).collect()
}
pub type Spots = BTreeMap<String, Spot>;

#[cfg(test)]
mod tests {
    use super::*;
    /// Dropped on another one it goes back, next to it it stays
    #[test]
    fn nothing_lands_on_another() {
        crate::monkey::apart("thingsdrop");
        let s = crate::monkey::furnish(true, "dark");
        for (k, v) in [("w_clock", "large"), ("w_month", "on"), ("bar", "off")] { crate::config::set_for_test(k, v); }
        for a in ALL.iter().filter(|a| !matches!(a.0, "w_clock" | "w_month")) { crate::config::set_for_test(a.0, "off"); }
        build(s);
        MOVES.set(true);
        let l = LIST.with_borrow(|l| l.clone());
        assert_eq!(l.len(), 2);
        let (one, other) = (l[0].1, win::rect_of(l[1].1));
        let drop_at = |x: i32, y: i32| { let v = win::find(one).unwrap(); let mut v = v.borrow_mut(); let t = unsafe { &mut *(&mut *v as *mut dyn View as *mut Thing) }; let was = t.at; t.held = Some((POINT::default(), was)); t.at = POINT { x, y }; t.message(WM_LBUTTONUP, WPARAM(0), LPARAM(0)); (was, t.at) };
        let (was, now) = drop_at(other.left + 20, other.top + 20);
        assert!(was == now && !cfg().spots.contains_key(ALL[l[0].0].0), "it went back");
        let r = win::rect_of(one);
        // Somewhere else on this screen
        let free = [(s.all.left + 40, s.all.top + 40), (s.all.left + 40, s.all.bottom - (r.bottom - r.top) - 40), (s.all.right - (r.right - r.left) - 40, s.all.bottom - (r.bottom - r.top) - 40)].into_iter().find(|(x, y)| *x + r.right - r.left < other.left || *x > other.right || *y + r.bottom - r.top < other.top || *y > other.bottom).unwrap();
        drop_at(free.0, free.1);
        assert!(cfg().spots.contains_key(ALL[l[0].0].0), "it stays there");
        MOVES.set(false);
        end();
    }
    #[test]
    fn time_in_words() {
        for (h, m, s) in [(9, 0, "nine o'clock"), (9, 10, "ten past nine"), (9, 15, "quarter past nine"), (9, 30, "half past nine"), (9, 45, "quarter to ten"), (9, 58, "ten o'clock"), (12, 35, "twenty-five to one"), (23, 59, "twelve o'clock"), (0, 5, "five past twelve"), (13, 21, "twenty past one")] { assert_eq!(words(h, m), s, "{h}:{m}"); }
    }
}
