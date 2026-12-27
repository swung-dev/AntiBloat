//! Screenshots: the screen is frozen, an area or window is picked, annotated, and copied, saved or pinned. Runs as its own process.
use crate::{
    files::ops, shell::postcard,
    sys::{self, media::Pixels, windows as open},
    ui::{draw::*, field::{BLINK, Did, Field}, sign, theme, wall, win::{self, DONE, View}},
};
use std::path::PathBuf;
use windows::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::Ole::OleInitialize, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// Physical pixels, relative to the top left of the virtual screen
type At = (f32, f32);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool { Arrow, Box, Line, Pen, Marker, Text, Number, Hide }
const TOOLS: [(Tool, &str, &str); 8] = [(Tool::Arrow, "\u{E8AD}", "Arrow"), (Tool::Box, "\u{E739}", "Box"), (Tool::Line, "\u{E738}", "Line"), (Tool::Pen, "\u{ED63}", "Pen"), (Tool::Marker, "\u{E7E6}", "Marker"), (Tool::Text, "\u{E8D2}", "Text"), (Tool::Number, "\u{E8EF}", "Numbers"), (Tool::Hide, "\u{E72E}", "Hide")];
const INKS: [u32; 6] = [0xFF3B30, 0xFF9F0A, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF];
#[derive(Clone, Debug)]
struct Mark { tool: Tool, ink: Color, thick: f32, p: Vec<At>, text: String }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Tool(usize), Ink(usize), Undo, Copy, Save, Pin, Words, Frame, Close }
#[derive(Clone, Copy, PartialEq, Debug)]
enum For { Area, Words, Color, Ruler, Film }

thread_local!(/** Area and scale for the recorder, started after this window closed */ static FILM: std::cell::Cell<Option<(RECT, f32)>> = const { std::cell::Cell::new(None) });
struct Capture {
    me: HWND, origin: POINT, scale: f32, what: For, shot: Surface, /** Dimmed copy */ dim: Surface, out: Surface, dots: Vec<u8>,
    windows: Vec<RECT>, area: Option<RECT>, from: Option<At>, at: At, edit: bool,
    tool: Option<Tool>, ink: usize, marks: Vec<Mark>, draws: bool, text: Field, writing: Option<At>, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, busy: Option<&'static str>,
    /** Closes as soon as an area is chosen, like the Snipping Tool */ quick: bool, /** Where this picture was saved, so changes go into the same file */ kept: Option<PathBuf>,
}

pub fn run(what: &str) {
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("AntiBloat.Capture") { return; }
    let quick = what == "snip";
    let what = match what { "words" => For::Words, "color" => For::Color, "ruler" => For::Ruler, "film" => For::Film, _ => For::Area };
    let Ok(h) = window(what, quick) else { return crate::log("no picture of the screen") };
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    win::run(|_| false);
    if let Some((r, k)) = FILM.take() { win::hide(h); crate::film::run(r, k); }
    win::forget();
}
fn all_screens() -> RECT { unsafe { let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)); RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) } } }
fn window(what: For, quick: bool) -> windows::core::Result<HWND> {
    let r = all_screens();
    let mut shot = Surface::default();
    shot.size(r.right - r.left, r.bottom - r.top);
    shot.take_screen(r.left, r.top);
    let windows = open::Watcher::default().list().iter().map(|w| { let h = HWND(w.h as _); let mut e = RECT::default(); let ok = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut e as *mut _ as _, size_of::<RECT>() as u32) }.is_ok(); let e = if ok { e } else { win::rect_of(h) }; RECT { left: (e.left - r.left).max(0), top: (e.top - r.top).max(0), right: (e.right - r.left).min(shot.w), bottom: (e.bottom - r.top).min(shot.h) } }).filter(|r| r.right - r.left > 20 && r.bottom - r.top > 20).collect();
    let (h, v) = win::open(made(shot, windows, what, win::screen_at(win::pointer()).scale, POINT { x: r.left, y: r.top }), win::Style { class: "AntiBloat.Capture", title: "Picture of the screen", style: WS_POPUP, ex: WS_EX_TOPMOST | WS_EX_TOOLWINDOW, rect: r, owner: None })?;
    let mut c = v.borrow_mut();
    (c.me, c.quick) = (h, quick);
    let p = win::pointer();
    c.at = ((p.x - r.left) as f32, (p.y - r.top) as f32);
    c.paint();
    Ok(h)
}
fn made(shot: Surface, windows: Vec<RECT>, what: For, scale: f32, origin: POINT) -> Capture {
    let (mut dim, mut out) = (Surface::default(), Surface::default());
    dim.size(shot.w, shot.h);
    out.size(shot.w, shot.h);
    let all = |s: &Surface| (POINT::default(), POINT::default(), s.w, s.h);
    let (a, b, w, h) = all(&shot);
    dim.piece(&shot, a, b, w, h);
    if !matches!(what, For::Color | For::Ruler) { dim.touch(1.0, rect(0.0, 0.0, w as f32, h as f32), |c| c.fill(rect(0.0, 0.0, w as f32, h as f32), Color(0, 0.46))); }
    let dots = shot.pixels();
    Capture { me: HWND::default(), origin, scale, what, shot, dim, out, dots, windows, area: None, from: None, at: (0.0, 0.0), edit: false, tool: None, ink: 0, marks: vec![], draws: false, text: Field::default(), writing: None, hots: vec![], hover: None, busy: None, quick: false, kept: None }
}
fn between(a: At, b: At) -> RECT { RECT { left: a.0.min(b.0) as i32, top: a.1.min(b.1) as i32, right: a.0.max(b.0) as i32 + 1, bottom: a.1.max(b.1) as i32 + 1 } }
fn of(r: RECT) -> Rect { rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32) }

fn draw(c: &Canvas, m: &Mark, k: f32) {
    let (a, b) = (m.p[0], m.p[m.p.len() - 1]);
    let r = of(between(a, b));
    match m.tool {
        Tool::Arrow => {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy);
            if long < 2.0 { return; }
            let (ux, uy) = (dx / long, dy / long);
            let head = (m.thick * 4.6).min(long * 0.6);
            for n in 0..14 { let (p, q) = (n as f32 / 14.0, (n + 1) as f32 / 14.0); let at = |p: f32| (a.0 + ux * (long - head * 0.75) * p, a.1 + uy * (long - head * 0.75) * p); c.line(at(p), at(q), m.ink, m.thick * (0.45 + 0.75 * q)); }
            c.triangle(b, (b.0 - ux * head - uy * head * 0.52, b.1 - uy * head + ux * head * 0.52), (b.0 - ux * head + uy * head * 0.52, b.1 - uy * head - ux * head * 0.52), m.ink);
        }
        Tool::Box => c.edge(r, 5.0 * k, m.ink, m.thick),
        Tool::Line => c.line(a, b, m.ink, m.thick),
        Tool::Pen => c.path(&m.p, m.ink, m.thick),
        Tool::Marker => c.round(r, 2.0 * k, m.ink.a(0.38)),
        // Solid, because a blur can be reversed
        Tool::Hide => c.round(r, 3.0 * k, Color(0x101010, 1.0)),
        Tool::Text => { let f = bold(m.thick * 6.4); let w = width(&m.text, f); c.round(rect(a.0 - 6.0 * k, a.1 - 2.0 * k, w + 12.0 * k, f.1 * 1.5 + 4.0 * k), 6.0 * k, Color(0, 0.80)); c.text(&m.text, rect(a.0, a.1, w + 4.0, f.1 * 1.5), f, m.ink, Align::Left); }
        Tool::Number => { let d = m.thick * 8.5; let b = rect(a.0 - d / 2.0, a.1 - d / 2.0, d, d); c.shadow(b, d / 2.0, 5.0 * k, 0.4); c.round(b, d / 2.0, m.ink); c.edge(b, d / 2.0, Color(0xFFFFFF, 0.9), 1.6 * k); c.text(&m.text, b, bold(d * 0.52), crate::ui::themes::ink_on(m.ink), Align::Center); }
    }
}
/// A colour as HEX, RGB and HSL
fn named(c: u32) -> [String; 3] {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if d == 0.0 { 0.0 } else if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
    [format!("#{c:06X}"), format!("rgb({}, {}, {})", c >> 16 & 255, c >> 8 & 255, c & 255), format!("hsl({h:.0}, {:.0}%, {:.0}%)", s * 100.0, l * 100.0)]
}

impl Capture {
    fn color(&self, x: i32, y: i32) -> u32 { let (x, y) = (x.clamp(0, self.shot.w - 1), y.clamp(0, self.shot.h - 1)); let i = ((y * self.shot.w + x) * 4) as usize; (self.dots[i + 2] as u32) << 16 | (self.dots[i + 1] as u32) << 8 | self.dots[i] as u32 }
    fn pointed(&self) -> RECT {
        let (x, y) = (self.at.0 as i32, self.at.1 as i32);
        self.windows.iter().find(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom).copied().unwrap_or_else(|| {
            if self.me.is_invalid() { return RECT { left: 0, top: 0, right: self.shot.w, bottom: self.shot.h }; }
            let s = win::screen_at(POINT { x: x + self.origin.x, y: y + self.origin.y }).all;
            RECT { left: s.left - self.origin.x, top: s.top - self.origin.y, right: s.right - self.origin.x, bottom: s.bottom - self.origin.y }
        })
    }
    fn wanted(&self) -> RECT { self.area.unwrap_or_else(|| match self.from { Some(f) if (f.0 - self.at.0).abs() + (f.1 - self.at.1).abs() > 6.0 => between(f, self.at), _ => self.pointed() }) }
    fn paint(&mut self) {
        let (t, k) = (theme(), self.scale);
        let r = self.wanted();
        self.out.piece(&self.dim, POINT::default(), POINT::default(), self.out.w, self.out.h);
        let mut hots = vec![];
        let whole = rect(0.0, 0.0, self.out.w as f32, self.out.h as f32);
        let free = matches!(self.what, For::Color | For::Ruler);
        if !free { self.out.piece(&self.shot, POINT { x: r.left, y: r.top }, POINT { x: r.left, y: r.top }, r.right - r.left, r.bottom - r.top); }
        self.out.touch(1.0, whole, |c| {
            let a = of(r);
            if !free {
                c.clipped(a, || for m in &self.marks { draw(c, m, k); });
                if let Some(at) = self.writing { let f = bold(self.thick() * 6.4); let w = width(&self.text, f).max(20.0); c.round(rect(at.0 - 6.0 * k, at.1 - 2.0 * k, w + 18.0 * k, f.1 * 1.5 + 4.0 * k), 6.0 * k, Color(0, 0.6)); self.text.draw(c, &crate::ui::Theme { strong: self.ink(), ..t }, rect(at.0, at.1, w + 8.0 * k, f.1 * 1.5), f, "", true); }
                c.edge(a.inset(-1.5 * k), 0.0, Color(0xFFFFFF, 0.95), 1.5 * k);
                let s = format!("{} \u{D7} {}", r.right - r.left, r.bottom - r.top);
                let f = medium(12.5 * k);
                let w = width(&s, f) + 16.0 * k;
                let y = if a.y > 32.0 * k { a.y - 30.0 * k } else { a.y + 8.0 * k };
                let b = rect(a.x.max(4.0), y, w, 23.0 * k);
                c.round(b, 6.0 * k, Color(0, 0.72));
                c.text(&s, b, f, Color(0xFFFFFF, 1.0), Align::Center);
            }
            if self.edit { self.tools(c, a, k, &mut hots); } else { if self.what == For::Ruler { self.measure(c, k); } self.glass(c, k); }
        });
        self.hots = hots;
        if !self.me.is_invalid() { unsafe { let dc = GetDC(Some(self.me)); self.out.copy_to(dc); ReleaseDC(Some(self.me), dc); } }
    }
    /// Distance from the pointer to the next edge in each direction, or the dragged box
    fn measured(&self) -> RECT {
        if let Some(f) = self.from.filter(|f| (f.0 - self.at.0).abs() + (f.1 - self.at.1).abs() > 4.0) { return between(f, self.at); }
        let (x, y) = (self.at.0 as i32, self.at.1 as i32);
        let base = self.color(x, y);
        let far = |c: u32| (0..3).map(|i| ((c >> (8 * i) & 255) as i32 - (base >> (8 * i) & 255) as i32).abs()).max().unwrap_or(0) > 14;
        let go = |dx: i32, dy: i32| { let (mut a, mut b) = (x, y); loop { let (na, nb) = (a + dx, b + dy); if na < 0 || nb < 0 || na >= self.shot.w || nb >= self.shot.h || far(self.color(na, nb)) { return (a, b); } (a, b) = (na, nb); } };
        RECT { left: go(-1, 0).0, right: go(1, 0).0 + 1, top: go(0, -1).1, bottom: go(0, 1).1 + 1 }
    }
    fn measure(&self, c: &Canvas, k: f32) {
        let r = self.measured();
        let (ink, pulled) = (Color(0xFF3B30, 1.0), self.from.is_some_and(|f| (f.0 - self.at.0).abs() + (f.1 - self.at.1).abs() > 4.0));
        let (l, t, rr, b) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
        if pulled { c.fill(of(r), ink.a(0.12)); c.edge(of(r), 0.0, ink, 1.2 * k); } else {
            let (x, y) = (self.at.0.floor() + 0.5, self.at.1.floor() + 0.5);
            c.fill(rect(l, y - 0.5, rr - l, 1.0), ink);
            c.fill(rect(x - 0.5, t, 1.0, b - t), ink);
            for (a, d) in [((l, y - 5.0 * k), (1.0, 10.0 * k)), ((rr - 1.0, y - 5.0 * k), (1.0, 10.0 * k)), ((x - 5.0 * k, t), (10.0 * k, 1.0)), ((x - 5.0 * k, b - 1.0), (10.0 * k, 1.0))] { c.fill(rect(a.0, a.1, d.0, d.1), ink); }
        }
        let s = format!("{} \u{D7} {}", r.right - r.left, r.bottom - r.top);
        let f = bold(13.0 * k);
        let w = width(&s, f) + 18.0 * k;
        let q = rect((self.at.0 - w - 14.0 * k).max(6.0), (self.at.1 - 38.0 * k).max(6.0), w, 25.0 * k);
        c.round(q, 7.0 * k, ink);
        c.text(&s, q, f, Color(0xFFFFFF, 1.0), Align::Center);
    }
    fn thick(&self) -> f32 { 3.4 * self.scale }
    fn ink(&self) -> Color { Color(INKS[self.ink], 1.0) }
    fn glass(&self, c: &Canvas, k: f32) {
        const N: i32 = 15;
        let cell = (8.0 * k).round();
        let (w, h) = (N as f32 * cell, N as f32 * cell);
        let low = if self.what == For::Color { 74.0 * k } else { 26.0 * k };
        let (mut x, mut y) = (self.at.0 + 22.0 * k, self.at.1 + 22.0 * k);
        if x + w > self.out.w as f32 - 8.0 { x = self.at.0 - w - 22.0 * k; }
        if y + h + low > self.out.h as f32 - 8.0 { y = self.at.1 - h - low - 22.0 * k; }
        let all = rect(x, y, w, h + low);
        c.shadow(all, 10.0 * k, 10.0 * k, 0.5);
        c.round(all, 10.0 * k, Color(0x101010, 1.0));
        let (px, py) = (self.at.0 as i32, self.at.1 as i32);
        c.clipped(rect(x + 1.0, y + 1.0, w - 2.0, h - 1.0), || for j in 0..N { for i in 0..N { c.fill(rect(x + i as f32 * cell, y + j as f32 * cell, cell, cell), Color(self.color(px + i - N / 2, py + j - N / 2), 1.0)); } });
        let m = rect(x + (N / 2) as f32 * cell, y + (N / 2) as f32 * cell, cell, cell);
        c.edge(m.inset(-1.5), 1.0, Color(0, 0.8), 1.0); c.edge(m.inset(-0.5), 1.0, Color(0xFFFFFF, 1.0), 1.5);
        let n = named(self.color(px, py));
        if self.what == For::Color {
            c.round(rect(x + 9.0 * k, y + h + 9.0 * k, 18.0 * k, 18.0 * k), 5.0 * k, Color(self.color(px, py), 1.0));
            for (i, s) in n.iter().enumerate() { let first = i == 0; c.text(s, rect(x + if first { 34.0 } else { 10.0 } * k, y + h + (8.0 + i as f32 * 21.0) * k, w, 20.0 * k), if first { bold(13.0 * k) } else { text(11.5 * k) }, Color(0xFFFFFF, if first { 1.0 } else { 0.72 }), Align::Left); }
        } else { c.text(&format!("{px}, {py}   {}", n[0]), rect(x, y + h, w, low), text(11.0 * k), Color(0xFFFFFF, 0.9), Align::Center); }
    }
    fn tools(&self, c: &Canvas, a: Rect, k: f32, hots: &mut Vec<(Rect, Hit)>) {
        let t = theme();
        let one = 34.0 * k;
        let rest = [(Hit::Undo, "\u{E7A7}"), (Hit::Frame, "\u{E91B}"), (Hit::Words, "\u{E8C1}"), (Hit::Pin, sign::PIN), (Hit::Save, "\u{E74E}"), (Hit::Copy, "\u{E8C8}"), (Hit::Close, sign::CLOSE)];
        let w = (TOOLS.len() + rest.len()) as f32 * one + INKS.len() as f32 * 22.0 * k + 44.0 * k;
        let h = 44.0 * k;
        let y = if a.bottom() + h + 14.0 * k < self.out.h as f32 { a.bottom() + 10.0 * k } else if a.y > h + 48.0 * k { a.y - h - 38.0 * k } else { a.bottom() - h - 12.0 * k };
        let x = (a.x + a.w / 2.0 - w / 2.0).clamp(8.0, (self.out.w as f32 - w - 8.0).max(8.0));
        let b = rect(x, y, w, h);
        c.shadow(b, 12.0 * k, 12.0 * k, 0.5);
        c.round(b, 12.0 * k, t.back.a(1.0));
        c.edge(b, 12.0 * k, t.line, 1.0);
        let mut x = b.x + 6.0 * k;
        let y = b.y + 5.0 * k;
        let button = |r: Rect, s: &str, id: Hit, lit: bool, hots: &mut Vec<(Rect, Hit)>| {
            if lit { c.round(r.inset(1.0), 8.0 * k, t.accent); } else if self.hover == Some(id) { c.round(r.inset(1.0), 8.0 * k, t.raised); }
            let ink = if lit { t.on_accent } else { t.strong };
            if id == Hit::Tool(6) { let d = 17.0 * k; let b = rect(r.x + (r.w - d) / 2.0, r.y + (r.h - d) / 2.0, d, d); c.edge(b, d / 2.0, ink, 1.4 * k); c.text("1", b, bold(10.5 * k), ink, Align::Center); } else { c.glyph(s, r, 14.5 * k, ink); }
            hots.push((r, id));
        };
        for (n, (tool, s, _)) in TOOLS.iter().enumerate() { button(rect(x, y, one, one), s, Hit::Tool(n), self.tool == Some(*tool), hots); x += one; }
        x += 10.0 * k;
        for (n, ink) in INKS.iter().enumerate() { let r = rect(x, y, 22.0 * k, one); let m = if self.ink == n { 8.0 } else { 5.5 } * k; c.round(rect(r.x + r.w / 2.0 - m, r.y + r.h / 2.0 - m, 2.0 * m, 2.0 * m), m, Color(*ink, 1.0)); if self.ink == n { c.edge(rect(r.x + r.w / 2.0 - m, r.y + r.h / 2.0 - m, 2.0 * m, 2.0 * m).inset(-2.5 * k), m + 2.5 * k, t.strong, 1.3 * k); } hots.push((r, Hit::Ink(n))); x += 22.0 * k; }
        x += 14.0 * k;
        for (id, s) in rest { button(rect(x, y, one, one), s, id, false, hots); x += one; }
        let says = self.busy.or(match self.hover { Some(Hit::Tool(n)) => Some(TOOLS[n].2), Some(Hit::Undo) => Some("Undo, Ctrl + Z"), Some(Hit::Frame) => Some("Copy with a nice frame"), Some(Hit::Words) => Some("Copy the text in it"), Some(Hit::Pin) => Some("Keep it on top of everything"), Some(Hit::Save) => Some("Save, Ctrl + S"), Some(Hit::Copy) => Some("Copy, Enter"), Some(Hit::Close) => Some("Leave, Esc"), _ => None });
        if let Some(s) = says { let f = medium(12.0 * k); let w = width(s, f) + 18.0 * k; let r = rect((b.x + b.w / 2.0 - w / 2.0).max(4.0), if y > a.y + a.h { b.bottom() + 6.0 * k } else { b.y - 32.0 * k }, w, 25.0 * k); c.round(r, 7.0 * k, Color(0, 0.8)); c.text(s, r, f, Color(0xFFFFFF, 1.0), Align::Center); }
    }

    fn picture(&self) -> Pixels {
        let r = self.wanted();
        let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let mut s = Surface::default();
        s.size(w, h);
        s.piece(&self.shot, POINT { x: r.left, y: r.top }, POINT::default(), w, h);
        s.touch(1.0, rect(0.0, 0.0, w as f32, h as f32), |c| c.moved(-r.left as f32, -r.top as f32, || for m in &self.marks { draw(c, m, self.scale); }));
        let mut data = s.pixels();
        for d in data.chunks_exact_mut(4) { d[3] = 255; }
        Pixels { w: w as u32, h: h as u32, data }
    }
    fn leave(&self) { win::hide(self.me); unsafe { PostQuitMessage(0) }; }
    fn act(&mut self, h: Hit) {
        self.done_writing();
        match h {
            Hit::Tool(n) => self.tool = if self.tool == Some(TOOLS[n].0) { None } else { Some(TOOLS[n].0) },
            Hit::Ink(n) => self.ink = n,
            Hit::Undo => { self.marks.pop(); }
            Hit::Copy => { let p = self.picture(); if self.kept.is_some() && !self.marks.is_empty() && !self.store(&p) { return self.paint(); }
                if postcard::to_clipboard(self.me, &p) { return self.leave(); }
                self.busy = Some("The clipboard is in use, try again"); }
            Hit::Frame => { let p = framed(&self.picture(), self.scale); if postcard::to_clipboard(self.me, &p) { return self.leave(); } }
            Hit::Save => {
                let p = self.picture();
                if self.store(&p) { return self.leave(); }
            }
            Hit::Pin => { let r = self.wanted(); pin(self.picture(), POINT { x: r.left + self.origin.x, y: r.top + self.origin.y }); win::hide(self.me); win::close(self.me); return; }
            Hit::Words => return self.words(),
            Hit::Close => return self.leave(),
        }
        self.paint();
    }
    /// `false`: not saved. It is in the clipboard then, and `busy` says why.
    fn store(&mut self, p: &Pixels) -> bool {
        match save(p, self.kept.clone()) {
            Ok(f) => { self.kept = Some(f); true }
            Err(guarded) => { postcard::to_clipboard(self.me, p); self.busy = Some(if guarded { "Windows guards the folder Pictures. Allow AntiBloat under Ransomware protection. It is in the clipboard" } else { "Not saved, but it is in the clipboard" }); false }
        }
    }
    /// Copies and saves without being asked. `true`: nothing left to do.
    fn keep(&mut self) -> bool {
        let saves = crate::config::cfg().on("shot_save");
        if !saves && !self.quick { return false; }
        let p = self.picture();
        if self.quick { win::hide(self.me); }
        let copied = postcard::to_clipboard(self.me, &p);
        if saves && !self.store(&p) || !copied && !saves { if self.quick { unsafe { let _ = ShowWindow(self.me, SW_SHOW); } } return false; }
        if self.quick { if let Some(f) = &self.kept { crate::shell::saved(Some(f.clone())); } return true; }
        self.busy = Some(if copied { "Copied and saved. Draw on it, or leave with Esc" } else { "Saved. Draw on it, or leave with Esc" });
        false
    }
    /// OCR with Windows.Media.Ocr, offline
    fn words(&mut self) {
        let p = self.picture();
        match read(&p) {
            Ok(t) if !t.trim().is_empty() => { crate::ui::field::copy(self.me, &t); self.leave(); }
            Ok(_) => { self.busy = Some("No text found there"); if self.what == For::Words { (self.area, self.edit) = (None, false); } self.paint(); }
            Err(_) => { self.busy = Some("Windows has no text recognition for your languages"); self.paint(); }
        }
    }
    fn done_writing(&mut self) {
        let Some(at) = self.writing.take() else { return };
        Field::beat(self.me, false);
        let text = self.text.trim().to_string();
        self.text.clear();
        if !text.is_empty() { self.marks.push(Mark { tool: Tool::Text, ink: self.ink(), thick: self.thick(), p: vec![at], text }); }
    }
    fn choose(&mut self) {
        let r = self.wanted();
        self.from = None;
        if r.right - r.left < 4 || r.bottom - r.top < 4 { return self.paint(); }
        self.area = Some(r);
        if self.what == For::Words { return self.words(); }
        if self.what == For::Film { let o = self.origin; FILM.set(Some((RECT { left: r.left + o.x, top: r.top + o.y, right: r.right + o.x, bottom: r.bottom + o.y }, self.scale))); return self.leave(); }
        self.edit = true;
        if self.keep() { return self.leave(); }
        self.paint();
    }
}
/// Puts the picture on a gradient with round corners and a shadow
fn framed(p: &Pixels, k: f32) -> Pixels {
    let m = ((p.w.min(p.h) as f32 * 0.11).clamp(28.0, 120.0) * k.min(1.5)) as u32;
    let (w, h) = (p.w + 2 * m, p.h + 2 * m);
    let t = theme();
    let back = wall::paint("smoke", w, h, 4, crate::ui::wall::inks(t.dark));
    let (back, own) = (Image::new(w, h, back.data), Image::new(p.w, p.h, p.data.clone()));
    let mut s = Surface::default();
    s.size(w as i32, h as i32);
    s.draw(1.0, |c| {
        c.image(&back, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0);
        let r = rect(m as f32, m as f32, p.w as f32, p.h as f32);
        c.shadow(r, 12.0 * k, m as f32 * 0.5, 0.55);
        c.image(&own, r, 12.0 * k, 1.0);
    });
    Pixels { w, h, data: s.pixels() }
}
/// Saves to Pictures\Screenshots, or again to `over`. The error says if controlled folder access blocked it.
fn save(p: &Pixels, over: Option<PathBuf>) -> Result<PathBuf, bool> {
    let d = if crate::DRY { std::env::temp_dir().join(format!("antibloat-shots-{}-{:?}", std::process::id(), std::thread::current().id())) } else { crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_Pictures).ok_or(false)?.join("Screenshots") };
    let to = over.unwrap_or_else(|| ops::free(&d.join(format!("Screenshot {}.png", crate::stamp().replace(':', "-")))));
    let done = std::fs::create_dir_all(&d).is_ok() && crate::viewer::picture::save((p.w, p.h, &p.data), &to).is_ok();
    if done { Ok(to) } else { Err(ops::guarded(&d)) }
}
fn read(p: &Pixels) -> windows::core::Result<String> {
    use windows::{Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap}, Media::Ocr::OcrEngine, Storage::Streams::DataWriter};
    let e = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let most = OcrEngine::MaxImageDimension()?.min(8000);
    // OCR works better on enlarged small text
    let k = if p.w.max(p.h) < 1400 { 2.0 } else { 1.0f32 }.min(most as f32 / p.w.max(p.h) as f32);
    let big = if k != 1.0 { crate::viewer::picture::smaller((p.w, p.h, &p.data), (p.w as f32 * k) as u32, (p.h as f32 * k) as u32) } else { None };
    let p = big.as_ref().unwrap_or(p);
    let w = DataWriter::new()?;
    w.WriteBytes(&p.data)?;
    let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let r = e.RecognizeAsync(&b)?.join()?;
    let mut out = String::new();
    for l in r.Lines()? { out.push_str(&l.Text()?.to_string_lossy()); out.push('\n'); }
    Ok(out)
}

impl View for Capture {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = (l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32);
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.out.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => {
                self.at = at;
                if self.draws && let Some(m) = self.marks.last_mut() { if matches!(m.tool, Tool::Pen) { m.p.push(at); } else { m.p.truncate(1); m.p.push(at); } }
                if self.edit { self.hover = self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1); }
                self.paint();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.at = at;
                self.busy = None;
                if !self.edit { self.from = Some(at); return DONE; }
                if self.hots.iter().any(|h| h.0.has(at)) { return DONE; }
                self.done_writing();
                match self.tool {
                    Some(Tool::Text) => { self.writing = Some(at); self.text.clear(); Field::beat(self.me, true); }
                    Some(Tool::Number) => { let n = self.marks.iter().filter(|m| m.tool == Tool::Number).count() + 1; self.marks.push(Mark { tool: Tool::Number, ink: self.ink(), thick: self.thick(), p: vec![at], text: n.to_string() }); }
                    Some(tool) => { self.marks.push(Mark { tool, ink: self.ink(), thick: self.thick(), p: vec![at], text: String::new() }); self.draws = true; unsafe { SetCapture(self.me); } }
                    None => if self.marks.is_empty() { (self.area, self.edit, self.from) = (None, false, Some(at)); },
                }
                self.paint();
            }
            WM_LBUTTONUP => {
                self.at = at;
                if self.draws { self.draws = false; unsafe { let _ = ReleaseCapture(); } if self.marks.last().is_some_and(|m| m.p.len() < 2) { self.marks.pop(); } self.paint(); return DONE; }
                if self.what == For::Ruler { let r = self.measured(); crate::ui::field::copy(self.me, &format!("{} x {}", r.right - r.left, r.bottom - r.top)); self.leave(); return DONE; }
                if self.what == For::Color { crate::ui::field::copy(self.me, &named(self.color(at.0 as i32, at.1 as i32))[0]); self.leave(); return DONE; }
                if !self.edit { if self.from.is_some() { self.choose(); } return DONE; }
                if let Some(h) = self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) { self.act(h); }
            }
            WM_RBUTTONUP => if self.edit { (self.area, self.edit) = (None, false); self.marks.clear(); self.paint(); } else { self.leave() },
            WM_CHAR if self.writing.is_some() => { if self.text.char(w.0 as u32) != Did::No { self.paint(); } }
            WM_TIMER if w.0 == BLINK => self.paint(),
            WM_KEYDOWN => {
                let ctrl = win::held(VK_CONTROL);
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => if self.writing.is_some() { self.writing = None; self.text.clear(); self.paint(); } else { self.leave() },
                    VK_RETURN if self.writing.is_some() => { self.done_writing(); self.paint(); }
                    k if self.writing.is_some() && !ctrl => { if self.text.key(k, self.me) == Did::No { return None; } self.paint(); }
                    VK_RETURN if self.edit => self.act(Hit::Copy),
                    VK_RETURN => self.choose(),
                    VK_C if ctrl && self.edit => self.act(Hit::Copy), VK_S if ctrl && self.edit => self.act(Hit::Save), VK_Z if ctrl => self.act(Hit::Undo),
                    k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => { let mut p = win::pointer(); match k { VK_LEFT => p.x -= 1, VK_RIGHT => p.x += 1, VK_UP => p.y -= 1, _ => p.y += 1 } if !crate::DRY { unsafe { let _ = SetCursorPos(p.x, p.y); } } }
                    k if self.edit && (VK_1.0..=VK_8.0).contains(&k.0) => self.act(Hit::Tool((k.0 - VK_1.0) as usize)),
                    _ => return None,
                }
            }
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !self.me.is_invalid() && win::visible(self.me) && !crate::DRY { self.leave(); } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { let at = (l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32); if self.edit && self.hots.iter().any(|h| h.0.has(at)) { IDC_HAND } else { IDC_CROSS } }
}

/// Always-on-top picture. Wheel resizes, right click closes.
struct Pinned { me: HWND, own: Image, all: Pixels, surface: Surface, x: i32, y: i32, size: f32, solid: f32, held: Option<(POINT, POINT)> }
fn pin(p: Pixels, at: POINT) {
    let mut s = win::floating("AntiBloat.Pin");
    s.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    let Ok((h, v)) = win::open(Pinned { me: HWND::default(), own: Image::new(p.w, p.h, p.data.clone()), all: p, surface: Surface::default(), x: at.x, y: at.y, size: 1.0, solid: 1.0, held: None }, s) else { return };
    let mut p = v.borrow_mut();
    p.me = h;
    p.paint();
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
}
const PAD: i32 = 10;
impl Pinned {
    fn paint(&mut self) {
        let (w, h) = (((self.all.w as f32 * self.size) as i32).max(24), ((self.all.h as f32 * self.size) as i32).max(24));
        self.surface.size(w + 2 * PAD, h + 2 * PAD);
        self.surface.draw(1.0, |c| { let r = rect(PAD as f32, PAD as f32, w as f32, h as f32); c.shadow(r, 4.0, PAD as f32 - 1.0, 0.5); c.image(&self.own, r, 0.0, 1.0); c.edge(r.inset(-1.0), 2.0, Color(0xFFFFFF, 0.35), 1.0); });
        self.surface.show(self.me, self.x - PAD, self.y - PAD, self.solid);
    }
}
impl View for Pinned {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            WM_LBUTTONDOWN => { self.held = Some((win::pointer(), POINT { x: self.x, y: self.y })); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE => if let Some((from, was)) = self.held { let p = win::pointer(); (self.x, self.y) = (was.x + p.x - from.x, was.y + p.y - from.y); self.surface.show(self.me, self.x - PAD, self.y - PAD, self.solid); },
            WM_LBUTTONUP => { self.held = None; unsafe { let _ = ReleaseCapture(); } }
            WM_MOUSEWHEEL => { if win::held(VK_CONTROL) { self.solid = (self.solid + win::wheel(w) * 0.1).clamp(0.2, 1.0); } else { self.size = (self.size * (1.0 + win::wheel(w) * 0.1)).clamp(0.1, 4.0); } self.paint(); }
            WM_LBUTTONDBLCLK | WM_MBUTTONUP | WM_RBUTTONUP => win::close(self.me),
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE | VK_DELETE => win::close(self.me), VK_C if win::held(VK_CONTROL) => { postcard::to_clipboard(self.me, &self.all); } _ => return None },
            WM_NCDESTROY | WM_DESTROY => { if !crate::DRY { unsafe { PostQuitMessage(0) }; } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_SIZEALL }
}
/// Starts this as its own process
pub fn begin(what: &str) { sys::ourselves(&format!("--capture {what}")); }

#[cfg(test)]
mod tests {
    use super::*;
    fn scene(w: i32, h: i32) -> Surface {
        let mut s = Surface::default();
        s.size(w, h);
        let p = wall::paint("silk", w as u32, h as u32, 3, wall::BLACK);
        let i = Image::new(p.w, p.h, p.data);
        s.draw(1.0, |c| { c.image(&i, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); c.round(rect(200.0, 150.0, 620.0, 380.0), 10.0, Color(0xFFFFFF, 1.0)); c.text("The quick brown fox jumps over the lazy dog", rect(230.0, 190.0, 560.0, 40.0), text(24.0), Color(0x202020, 1.0), Align::Left); c.text("Invoice 4711", rect(230.0, 250.0, 560.0, 40.0), bold(24.0), Color(0x202020, 1.0), Align::Left); });
        s
    }
    fn send(c: &mut Capture, m: u32, x: i32, y: i32) { c.message(m, WPARAM(0), LPARAM((x as u16 as isize) | (y as u16 as isize) << 16)); }
    /// The result matches the screen pixel for pixel, annotations stay inside
    #[test]
    fn every_dot_as_it_was() {
        crate::monkey::apart("capture");
        crate::monkey::furnish(true, "dark");
        crate::config::set_for_test("shot_save", "off");
        for k in [1.0, 1.5, 1.75] {
            let s = scene(1280, 800);
            let all = s.pixels();
            let mut c = made(s, vec![RECT { left: 200, top: 150, right: 820, bottom: 530 }], For::Area, k, POINT::default());
            send(&mut c, WM_MOUSEMOVE, 400, 300);
            assert_eq!(c.wanted(), RECT { left: 200, top: 150, right: 820, bottom: 530 });
            c.out.save(&format!("capture-pick-{k}.bmp"));
            send(&mut c, WM_LBUTTONDOWN, 400, 300); send(&mut c, WM_LBUTTONUP, 400, 300);
            assert!(c.edit);
            let p = c.picture();
            assert_eq!((p.w, p.h), (620, 380));
            for y in 0..380 { let a = ((y + 150) * 1280 + 200) * 4; assert!(p.data[y * 620 * 4..(y + 1) * 620 * 4] == all[a..a + 620 * 4], "line {y}"); }
            for (n, _) in TOOLS.iter().enumerate().filter(|t| t.1.0 != Tool::Text) {
                c.tool = None;
                c.act(Hit::Tool(n));
                send(&mut c, WM_LBUTTONDOWN, 300, 300); send(&mut c, WM_MOUSEMOVE, 420, 380); send(&mut c, WM_MOUSEMOVE, 460, 340); send(&mut c, WM_LBUTTONUP, 460, 340);
                assert_eq!(c.marks.len(), 1, "{:?}", TOOLS[n]);
                assert!(c.picture().data != p.data, "{:?}", TOOLS[n]);
                c.act(Hit::Undo);
                assert!(c.picture().data == p.data);
            }
            c.tool = Some(Tool::Text);
            send(&mut c, WM_LBUTTONDOWN, 300, 300);
            for x in "Look".encode_utf16() { c.message(WM_CHAR, WPARAM(x as usize), LPARAM(0)); }
            c.message(WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
            assert_eq!(c.marks[0].text, "Look");
            for (tool, a, b) in [(Tool::Arrow, (560, 470), (430, 290)), (Tool::Box, (225, 245), (400, 290)), (Tool::Hide, (600, 190), (760, 230))] { c.tool = Some(tool); send(&mut c, WM_LBUTTONDOWN, a.0, a.1); send(&mut c, WM_MOUSEMOVE, b.0, b.1); send(&mut c, WM_LBUTTONUP, b.0, b.1); }
            c.tool = Some(Tool::Number); send(&mut c, WM_LBUTTONDOWN, 700, 430); send(&mut c, WM_LBUTTONDOWN, 750, 430);
            c.out.save(&format!("capture-edit-{k}.bmp"));
            assert_eq!(c.hots.len(), TOOLS.len() + INKS.len() + 7);
            for (r, h) in &c.hots { assert!(r.x >= 0.0 && r.right() <= 1280.0 && r.y >= 0.0 && r.bottom() <= 800.0, "{h:?} {r:?}"); }
            let f = framed(&c.picture(), k);
            assert!(f.w > 620 && f.h > 380);
            if let Some(d) = std::env::var_os("AB_PICTURES") { crate::viewer::picture::save((f.w, f.h, &f.data), &PathBuf::from(d).join(format!("capture-framed-{k}.png"))).unwrap(); }
        }
    }
    #[test]
    fn measures_between_edges() {
        let mut s = Surface::default();
        s.size(400, 300);
        s.draw(1.0, |c| { c.clear(Color(0x202020, 1.0)); c.fill(rect(100.0, 80.0, 120.0, 40.0), Color(0x3A6FE0, 1.0)); });
        let mut c = made(s, vec![], For::Ruler, 1.0, POINT::default());
        for at in [(150.0, 100.0), (101.0, 81.0), (219.0, 119.0)] { c.at = at; let r = c.measured(); assert_eq!((r.left, r.top, r.right, r.bottom), (100, 80, 220, 120), "{at:?}"); }
        c.at = (10.0, 100.0);
        assert_eq!(c.measured().right, 100);
        c.paint();
        (c.from, c.at) = (Some((30.0, 40.0)), (79.0, 69.0));
        let r = c.measured();
        assert_eq!((r.right - r.left, r.bottom - r.top), (50, 30));
        c.from = None;
        c.at = (160.0, 100.0);
        c.paint();
        c.out.save("ruler.bmp");
    }
    #[test]
    fn colours_by_name() {
        assert_eq!(named(0xFF8000), ["#FF8000", "rgb(255, 128, 0)", "hsl(30, 100%, 50%)"]);
        assert_eq!(named(0x000000)[2], "hsl(0, 0%, 0%)");
        assert_eq!(named(0x3366CC)[2], "hsl(220, 60%, 50%)");
        let mut c = made(scene(640, 480), vec![], For::Color, 1.0, POINT::default());
        for (x, y) in [(0, 0), (639, 479), (320, 200)] { send(&mut c, WM_MOUSEMOVE, x, y); }
        c.out.save("capture-color.bmp");
    }
    /// Chosen is saved. What is drawn afterwards goes into the same file.
    #[test]
    fn every_picture_is_kept() {
        crate::monkey::apart("kept");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("antibloat-shots-{}-{:?}", std::process::id(), std::thread::current().id()));
        let files = || std::fs::read_dir(&d).map_or(0, |l| l.count());
        let area = |quick: bool| { let mut c = made(scene(1280, 800), vec![], For::Area, 1.0, POINT::default()); c.quick = quick; send(&mut c, WM_LBUTTONDOWN, 100, 100); send(&mut c, WM_MOUSEMOVE, 500, 400); send(&mut c, WM_LBUTTONUP, 500, 400); c };
        let mut c = area(false);
        let f = c.kept.clone().expect("not saved");
        let first = std::fs::read(&f).unwrap();
        c.out.save("capture-kept.bmp");
        assert!(c.edit && files() == 1 && first.starts_with(b"\x89PNG"));
        c.act(Hit::Copy);
        assert!(files() == 1 && std::fs::read(&f).unwrap() == first);
        c.tool = Some(Tool::Box);
        send(&mut c, WM_LBUTTONDOWN, 200, 200); send(&mut c, WM_MOUSEMOVE, 300, 300); send(&mut c, WM_LBUTTONUP, 300, 300);
        c.act(Hit::Copy);
        assert!(files() == 1 && std::fs::read(&f).unwrap() != first, "the drawing is missing in the file");
        assert!(area(true).kept.is_some() && files() == 2, "Win + Shift + S");
        crate::config::set_for_test("shot_save", "off");
        let mut c = area(false);
        assert!(c.kept.is_none() && area(true).kept.is_none() && files() == 2);
        c.act(Hit::Save);
        assert_eq!(files(), 3);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Needs an OCR language on this PC (English or German)
    #[test]
    fn reads_text() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let s = scene(1280, 800);
        match read(&Pixels { w: 1280, h: 800, data: s.pixels() }) { Ok(t) => { println!("{t:?}"); assert!(t.contains("quick brown fox") && t.contains("4711"), "{t}"); } Err(e) => println!("none here: {e}") }
    }
}
