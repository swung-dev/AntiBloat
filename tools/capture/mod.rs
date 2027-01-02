//! Snipping tool: the screen is frozen, a small bar at the top offers what to take. The picture is copied and saved at once, a card in the corner shows it, and a press on the card opens the editor. Runs as its own process.
mod card;
mod edit;
use crate::{
    files::ops,
    sys::{self, media::Pixels, windows as open},
    ui::{draw::*, sign, theme, win::{self, DONE, View}},
    waiting,
};
use std::path::PathBuf;
use windows::{Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Ole::OleInitialize, Threading::CreateMutexW}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::w};

/// Physical pixels, relative to the top left of the virtual screen
type At = (f32, f32);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Box, Window, Full, Free, Film, Words, Color, Ruler }
const KINDS: [(Kind, &str, &str); 8] = [(Kind::Box, "\u{F407}", "Rectangle"), (Kind::Window, "\u{F7ED}", "Window"), (Kind::Full, "\u{E9A6}", "Whole screen"), (Kind::Free, "\u{F408}", "Freehand"), (Kind::Film, "\u{E714}", "Record the screen"), (Kind::Words, "\u{E8C1}", "Copy text"), (Kind::Color, "\u{EF3C}", "Pick a colour"), (Kind::Ruler, "\u{ED5E}", "Measure")];
const WAITS: [u32; 3] = [3, 5, 10];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Kind(usize), Clock, Wait(u32), Close }
/// What is left to do once the window is gone
enum Then { Film(RECT, f32), Shot(card::Shot), Again(Kind, u32) }
thread_local!(static THEN: std::cell::RefCell<Option<Then>> = const { std::cell::RefCell::new(None) });

struct Capture {
    me: HWND, origin: POINT, scale: f32, kind: Kind, shot: Surface, /** Dimmed copy */ dim: Surface, out: Surface, /** Where the bar goes */ top: RECT,
    windows: Vec<RECT>, from: Option<At>, at: At, lasso: Vec<At>, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, held: Option<Hit>, /** The clock is unfolded */ clock: bool, busy: Option<&'static str>, /** Without the dimming, and where something was drawn */ drawn: Option<(bool, RECT)>,
}

/// Only one at a time chooses
fn alone() -> Option<HANDLE> { unsafe { let h = CreateMutexW(None, true, w!("Hyper.Capture")).ok()?; if GetLastError() == ERROR_ALREADY_EXISTS { let _ = CloseHandle(h); None } else { Some(h) } } }
/// Starts this as its own process
pub fn begin(what: &str) { sys::ourselves(&format!("--capture {what}")); }
pub fn run(what: &str) {
    unsafe { let _ = OleInitialize(None); }
    let mut kind = match what { "words" => Kind::Words, "color" => Kind::Color, "ruler" => Kind::Ruler, "film" => Kind::Film, _ => Kind::Box };
    let Some(alone) = alone() else { return };
    let then = loop {
        let Ok(h) = window(kind) else { return crate::log("no picture of the screen") };
        unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
        win::focus(h);
        win::run(|_| false);
        win::close(h);
        match THEN.take() { Some(Then::Again(k, s)) => { kind = k; if !card::count(s) { break None; } } t => break t }
    };
    // The next picture can be taken while this one is still shown
    unsafe { let _ = CloseHandle(alone); }
    match then { Some(Then::Film(r, k)) => if crate::first("Hyper.Film") { crate::film::run(r, k); }, Some(Then::Shot(s)) => card::show(s), _ => {} }
    win::forget();
}
fn all_screens() -> RECT { unsafe { let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)); RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) } } }
fn window(kind: Kind) -> windows::core::Result<HWND> {
    let r = all_screens();
    let mut shot = Surface::default();
    shot.size(r.right - r.left, r.bottom - r.top);
    shot.take_screen(r.left, r.top);
    let windows = open::Watcher::default().list().iter().map(|w| { let h = HWND(w.h as _); let mut e = RECT::default(); let ok = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut e as *mut _ as _, size_of::<RECT>() as u32) }.is_ok(); let e = if ok { e } else { win::rect_of(h) }; RECT { left: (e.left - r.left).max(0), top: (e.top - r.top).max(0), right: (e.right - r.left).min(shot.w), bottom: (e.bottom - r.top).min(shot.h) } }).filter(|r| r.right - r.left > 20 && r.bottom - r.top > 20).collect();
    let p = win::pointer();
    let s = win::screen_at(p);
    let top = RECT { left: s.work.left - r.left, top: s.work.top - r.top, right: s.work.right - r.left, bottom: s.work.bottom - r.top };
    let (h, v) = win::open(made(shot, windows, kind, s.scale, POINT { x: r.left, y: r.top }, top), win::Style { class: "Hyper.Capture", title: "Screenshot", style: WS_POPUP, ex: WS_EX_TOPMOST | WS_EX_TOOLWINDOW, rect: r, owner: None })?;
    let mut c = v.borrow_mut();
    (c.me, c.at) = (h, ((p.x - r.left) as f32, (p.y - r.top) as f32));
    c.paint();
    Ok(h)
}
fn made(shot: Surface, windows: Vec<RECT>, kind: Kind, scale: f32, origin: POINT, top: RECT) -> Capture {
    let (mut dim, mut out) = (Surface::default(), Surface::default());
    dim.size(shot.w, shot.h);
    out.size(shot.w, shot.h);
    dim.piece(&shot, POINT::default(), POINT::default(), shot.w, shot.h);
    let all = rect(0.0, 0.0, shot.w as f32, shot.h as f32);
    dim.touch(1.0, all, |c| c.fill(all, Color(0, 0.34)));
    Capture { me: HWND::default(), origin, scale, kind, shot, dim, out, top, windows, from: None, at: (0.0, 0.0), lasso: vec![], hots: vec![], hover: None, held: None, clock: false, busy: None, drawn: None }
}
fn between(a: At, b: At) -> RECT { RECT { left: a.0.min(b.0) as i32, top: a.1.min(b.1) as i32, right: a.0.max(b.0) as i32 + 1, bottom: a.1.max(b.1) as i32 + 1 } }
fn of(r: RECT) -> Rect { rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32) }
fn meet(a: RECT, b: RECT) -> Option<RECT> { let r = RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }; (r.right > r.left && r.bottom > r.top).then_some(r) }
fn both(a: RECT, b: RECT) -> RECT { RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) } }
fn far(a: At, b: At, least: f32) -> bool { (a.0 - b.0).abs() + (a.1 - b.1).abs() > least }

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
    fn color(&self, x: i32, y: i32) -> u32 { self.color_in(self.shot.raw(), x, y) }
    fn color_in(&self, d: &[u8], x: i32, y: i32) -> u32 { let (x, y) = (x.clamp(0, self.shot.w - 1), y.clamp(0, self.shot.h - 1)); let i = ((y * self.shot.w + x) * 4) as usize; (d[i + 2] as u32) << 16 | (d[i + 1] as u32) << 8 | d[i] as u32 }
    fn pointed(&self) -> RECT {
        let (x, y) = (self.at.0 as i32, self.at.1 as i32);
        self.windows.iter().find(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom).copied().unwrap_or_else(|| {
            if self.me.is_invalid() { return RECT { left: 0, top: 0, right: self.shot.w, bottom: self.shot.h }; }
            let s = win::screen_at(POINT { x: x + self.origin.x, y: y + self.origin.y }).all;
            RECT { left: s.left - self.origin.x, top: s.top - self.origin.y, right: s.right - self.origin.x, bottom: s.bottom - self.origin.y }
        })
    }
    /// Nothing is offered by itself, only a dragged area or, when windows are asked for, the one below the pointer
    fn wanted(&self) -> Option<RECT> {
        let r = match self.kind {
            Kind::Window => Some(self.pointed()),
            Kind::Free => self.lasso.iter().map(|p| between(*p, *p)).reduce(both),
            _ => self.from.filter(|f| far(*f, self.at, 4.0)).map(|f| between(f, self.at)),
        }?;
        let r = RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(self.shot.w), bottom: r.bottom.min(self.shot.h) };
        (r.right - r.left > 2 && r.bottom - r.top > 2).then_some(r)
    }
    /// Around everything that is drawn over the picture, with some air. `reads`: with the magnifier.
    fn marks(&self, r: Option<RECT>, reads: bool) -> RECT {
        let more = |r: RECT, x: f32, y: f32| { let (x, y) = ((x * self.scale) as i32, (y * self.scale) as i32); RECT { left: r.left - x, top: r.top - y, right: r.right + x, bottom: r.bottom + y } };
        let mut l: Vec<RECT> = r.map(|r| more(r, 170.0, 44.0)).into_iter().collect();
        l.extend(self.lasso.iter().map(|p| between(*p, *p)).reduce(both).map(|r| more(r, 8.0, 8.0)));
        if reads { l.push(more(between(self.at, self.at), 180.0, 240.0)); if self.kind == Kind::Ruler { l.push(more(self.measured(), 8.0, 8.0)); } }
        if self.from.is_none() { let mid = (self.top.left + self.top.right) / 2; l.push(more(RECT { left: mid, top: self.top.top, right: mid, bottom: self.top.top }, 480.0, 130.0)); }
        l.into_iter().reduce(both).unwrap_or_default()
    }
    /// Only what changes: the whole of a large screen takes too long for every step of the mouse
    fn paint(&mut self) {
        let k = self.scale;
        // Colours and lengths are read from the screen as it is
        let plain = matches!(self.kind, Kind::Color | Kind::Ruler);
        let r = self.wanted().filter(|_| !plain && self.kind != Kind::Free && (self.hover.is_none() || self.from.is_some()));
        let reads = plain && (self.hover.is_none() || self.from.is_some());
        let (all, now) = (RECT { left: 0, top: 0, right: self.out.w, bottom: self.out.h }, self.marks(r, reads));
        let q = match self.drawn { Some((p, old)) if p == plain => meet(both(old, now), all).unwrap_or_default(), _ => all };
        let piece = |from: &Surface, q: RECT| self.out.piece(from, POINT { x: q.left, y: q.top }, POINT { x: q.left, y: q.top }, q.right - q.left, q.bottom - q.top);
        piece(if plain { &self.shot } else { &self.dim }, q);
        if let Some(q) = r.and_then(|r| meet(r, q)) { piece(&self.shot, q); }
        let mut hots = vec![];
        self.out.touch(1.0, of(q), |c| {
            if let Some(r) = r { self.outline(c, r, k); }
            if self.kind == Kind::Free { c.path(&self.lasso, Color(0, 0.45), 4.0 * k); c.path(&self.lasso, Color(0xFFFFFF, 1.0), 1.8 * k); }
            if reads { if self.kind == Kind::Ruler { self.measure(c, k); } self.glass(c, k); }
            if self.from.is_none() { self.bar(c, k, &mut hots); }
        });
        (self.hots, self.drawn) = (hots, Some((plain, now)));
        if !self.me.is_invalid() { unsafe { let dc = GetDC(Some(self.me)); self.out.stamp_to(dc, &q); ReleaseDC(Some(self.me), dc); } }
    }
    fn outline(&self, c: &Canvas, r: RECT, k: f32) {
        let a = of(r);
        if self.kind == Kind::Window { return c.edge(a.inset(-k), 9.0 * k, Color(0xFFFFFF, 0.95), 2.0 * k); }
        c.edge(a.inset(-0.5 * k), 0.0, if self.kind == Kind::Film { Color(0xFF3B30, 1.0) } else { Color(0xFFFFFF, 0.95) }, k);
        let (s, f) = (format!("{} \u{D7} {}", r.right - r.left, r.bottom - r.top), medium(11.5 * k));
        let w = width(&s, f) + 14.0 * k;
        let b = rect((a.right() - w).max(4.0), if a.bottom() + 30.0 * k < self.out.h as f32 { a.bottom() + 7.0 * k } else { a.bottom() - 28.0 * k }, w, 21.0 * k);
        c.round(b, 6.0 * k, Color(0, 0.66));
        c.text(&s, b, f, Color(0xFFFFFF, 0.95), Align::Center);
    }
    /// What to take, at the top of the screen with the pointer. Out of the way while something is dragged.
    fn bar(&self, c: &Canvas, k: f32, hots: &mut Vec<(Rect, Hit)>) {
        let t = theme();
        let (one, gap, pad) = (40.0 * k, 12.0 * k, 5.0 * k);
        let mut l: Vec<(Hit, &str, f32, String)> = KINDS.iter().enumerate().map(|(n, (_, s, says))| (Hit::Kind(n), *s, if n == 4 { gap } else { 0.0 }, format!("{says}   {}", n + 1))).collect();
        l.push((Hit::Clock, "\u{E916}", gap, "Later, to open a menu first".into()));
        if self.clock { for s in WAITS { l.push((Hit::Wait(s), "", 0.0, format!("Start again in {s} seconds"))); } }
        l.push((Hit::Close, sign::CLOSE, 0.0, "Close   Esc".into()));
        let w = 2.0 * pad + l.iter().map(|b| one + b.2).sum::<f32>();
        let (left, right) = (self.top.left as f32, self.top.right as f32);
        let b = rect(((left + right - w) / 2.0).max(left), self.top.top as f32 + 12.0 * k, w, one + 2.0 * pad);
        c.shadow(b, 14.0 * k, 14.0 * k, 0.45);
        c.round(b, 14.0 * k, t.back.a(1.0 / t.back.1.max(0.01)));
        c.edge(b, 14.0 * k, t.line, 1.0);
        let mut x = b.x + pad;
        let mut says = self.busy.map(|s| (b.x + b.w / 2.0, s.to_string()));
        for (id, s, space, label) in l {
            x += space;
            let r = rect(x, b.y + pad, one, one);
            let on = matches!(id, Hit::Kind(n) if KINDS[n].0 == self.kind) || id == Hit::Clock && self.clock;
            let over = self.hover == Some(id);
            if on { c.round(r.inset(1.5 * k), 10.0 * k, t.accent); } else if over { c.round(r.inset(1.5 * k), 10.0 * k, t.over()); }
            let ink = if on { t.on_accent } else { t.strong };
            if let Hit::Wait(n) = id { c.text(&format!("{n} s"), r, medium(13.0 * k), ink, Align::Center); } else { c.glyph(s, r, if id == Hit::Close { 12.0 } else { 17.0 } * k * t.give(over), ink); }
            if over { says = Some((r.x + r.w / 2.0, label)); }
            hots.push((r, id));
            x += one;
        }
        if let Some((mid, s)) = says {
            let f = medium(12.0 * k);
            let w = width(&s, f) + 20.0 * k;
            let r = rect((mid - w / 2.0).clamp(left + 4.0, (right - w - 4.0).max(left + 4.0)), b.bottom() + 7.0 * k, w, 26.0 * k);
            c.round(r, 8.0 * k, t.back.a(1.0 / t.back.1.max(0.01)));
            c.edge(r, 8.0 * k, t.line, 1.0);
            c.text(&s, r, f, t.text, Align::Center);
        }
    }
    /// Distance from the pointer to the next edge in each direction, or the dragged box
    fn measured(&self) -> RECT {
        if let Some(f) = self.from.filter(|f| (f.0 - self.at.0).abs() + (f.1 - self.at.1).abs() > 4.0) { return between(f, self.at); }
        let (x, y) = (self.at.0 as i32, self.at.1 as i32);
        let dots = self.shot.raw();
        let base = self.color_in(dots, x, y);
        let far = |c: u32| (0..3).map(|i| ((c >> (8 * i) & 255) as i32 - (base >> (8 * i) & 255) as i32).abs()).max().unwrap_or(0) > 14;
        let go = |dx: i32, dy: i32| { let (mut a, mut b) = (x, y); loop { let (na, nb) = (a + dx, b + dy); if na < 0 || nb < 0 || na >= self.shot.w || nb >= self.shot.h || far(self.color_in(dots, na, nb)) { return (a, b); } (a, b) = (na, nb); } };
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
    fn glass(&self, c: &Canvas, k: f32) {
        const N: i32 = 15;
        let cell = (8.0 * k).round();
        let (w, h) = (N as f32 * cell, N as f32 * cell);
        let low = if self.kind == Kind::Color { 74.0 * k } else { 26.0 * k };
        let (mut x, mut y) = (self.at.0 + 22.0 * k, self.at.1 + 22.0 * k);
        if x + w > self.out.w as f32 - 8.0 { x = self.at.0 - w - 22.0 * k; }
        if y + h + low > self.out.h as f32 - 8.0 { y = self.at.1 - h - low - 22.0 * k; }
        let all = rect(x, y, w, h + low);
        c.shadow(all, 10.0 * k, 10.0 * k, 0.5);
        c.round(all, 10.0 * k, Color(0x101010, 1.0));
        let (px, py) = (self.at.0 as i32, self.at.1 as i32);
        let dots = self.shot.raw();
        c.clipped(rect(x + 1.0, y + 1.0, w - 2.0, h - 1.0), || for j in 0..N { for i in 0..N { c.fill(rect(x + i as f32 * cell, y + j as f32 * cell, cell, cell), Color(self.color_in(dots, px + i - N / 2, py + j - N / 2), 1.0)); } });
        let m = rect(x + (N / 2) as f32 * cell, y + (N / 2) as f32 * cell, cell, cell);
        c.edge(m.inset(-1.5), 1.0, Color(0, 0.8), 1.0); c.edge(m.inset(-0.5), 1.0, Color(0xFFFFFF, 1.0), 1.5);
        let n = named(self.color(px, py));
        if self.kind == Kind::Color {
            c.round(rect(x + 9.0 * k, y + h + 9.0 * k, 18.0 * k, 18.0 * k), 5.0 * k, Color(self.color(px, py), 1.0));
            for (i, s) in n.iter().enumerate() { let first = i == 0; c.text(s, rect(x + if first { 34.0 } else { 10.0 } * k, y + h + (8.0 + i as f32 * 21.0) * k, w, 20.0 * k), if first { bold(13.0 * k) } else { text(11.5 * k) }, Color(0xFFFFFF, if first { 1.0 } else { 0.72 }), Align::Left); }
        } else { c.text(&format!("{px}, {py}   {}", n[0]), rect(x, y + h, w, low), text(11.0 * k), Color(0xFFFFFF, 0.9), Align::Center); }
    }
    /// Part of the screen. `lasso`: transparent outside of it.
    fn cut(&self, r: RECT, lasso: &[At]) -> Pixels {
        let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
        let (dots, mut data) = (self.shot.raw(), Vec::with_capacity(w * h * 4));
        for y in r.top..r.bottom { let a = ((y * self.shot.w + r.left) * 4) as usize; data.extend_from_slice(&dots[a..a + w * 4]); }
        for d in data.chunks_exact_mut(4) { d[3] = 255; }
        if lasso.len() > 2 {
            for (y, row) in data.chunks_exact_mut(w * 4).enumerate() {
                // Where the middle of this line crosses the outline. Between the first and the second crossing is inside, and so on.
                let at = (y as i32 + r.top) as f32 + 0.5;
                let mut x: Vec<f32> = lasso.iter().zip(lasso.iter().cycle().skip(1)).filter(|(a, b)| (a.1 > at) != (b.1 > at)).map(|(a, b)| a.0 + (at - a.1) * (b.0 - a.0) / (b.1 - a.1) - r.left as f32).collect();
                x.sort_by(f32::total_cmp);
                for (n, d) in row.chunks_exact_mut(4).enumerate() { if x.iter().filter(|x| **x <= n as f32 + 0.5).count().is_multiple_of(2) { d.fill(0); } }
            }
        }
        Pixels { w: w as u32, h: h as u32, data }
    }
    fn leave(&self) { win::hide(self.me); if !crate::DRY { unsafe { PostQuitMessage(0) }; } }
    fn take(&mut self, r: RECT, lasso: &[At]) {
        let p = self.cut(r, lasso);
        win::hide(self.me);
        let s = win::screen_at(POINT { x: self.origin.x + (r.left + r.right) / 2, y: self.origin.y + (r.top + r.bottom) / 2 });
        THEN.set(Some(Then::Shot(card::keep(self.me, p, s))));
        self.leave();
    }
    fn choose(&mut self) {
        let r = self.wanted();
        let lasso = std::mem::take(&mut self.lasso);
        match self.kind {
            Kind::Ruler => { let r = self.measured(); crate::ui::field::copy(self.me, &format!("{} x {}", r.right - r.left, r.bottom - r.top)); return self.leave(); }
            Kind::Color => { crate::ui::field::copy(self.me, &named(self.color(self.at.0 as i32, self.at.1 as i32))[0]); return self.leave(); }
            _ => {}
        }
        self.from = None;
        match (r, self.kind) {
            (Some(r), Kind::Film) => { let o = self.origin; THEN.set(Some(Then::Film(RECT { left: r.left + o.x, top: r.top + o.y, right: r.right + o.x, bottom: r.bottom + o.y }, self.scale))); return self.leave(); }
            // Offline, with the text recognition of Windows
            (Some(r), Kind::Words) => match read(&self.cut(r, &[])) {
                Ok(t) if !t.trim().is_empty() => { crate::ui::field::copy(self.me, &t); return self.leave(); }
                Ok(_) => self.busy = Some("No text found there"),
                Err(e) => self.busy = Some(e),
            },
            (Some(r), _) => return self.take(r, &lasso),
            _ => {}
        }
        self.paint();
    }
    fn act(&mut self, h: Hit) {
        self.busy = None;
        match h {
            Hit::Kind(n) if KINDS[n].0 == Kind::Full => {
                let p = if self.me.is_invalid() { None } else { Some(win::screen_at(win::pointer()).all) };
                return self.take(p.map_or(RECT { left: 0, top: 0, right: self.shot.w, bottom: self.shot.h }, |s| RECT { left: s.left - self.origin.x, top: s.top - self.origin.y, right: s.right - self.origin.x, bottom: s.bottom - self.origin.y }), &[]);
            }
            Hit::Kind(n) => self.kind = KINDS[n].0,
            Hit::Clock => self.clock = !self.clock,
            Hit::Wait(s) => { THEN.set(Some(Then::Again(self.kind, s))); return self.leave(); }
            Hit::Close => return self.leave(),
        }
        self.paint();
    }
    fn hit(&self, at: At) -> Option<Hit> { self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) }
}
/// Where Windows keeps them as well, also when it was moved
fn folder() -> Option<PathBuf> {
    use crate::files::list::known;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, FOLDERID_Screenshots};
    if crate::DRY { return Some(std::env::temp_dir().join(format!("hyper-shots-{}-{:?}", std::process::id(), std::thread::current().id()))); }
    known(&FOLDERID_Screenshots).or_else(|| Some(known(&FOLDERID_Pictures)?.join("Screenshots")))
}
/// Saves to Pictures\Screenshots, or again to `over`. The error says if controlled folder access blocked it: then it waits, see `waiting`.
fn save(p: &Pixels, over: Option<PathBuf>) -> Result<PathBuf, bool> {
    let d = folder().ok_or(false)?;
    let to = over.unwrap_or_else(|| ops::free(&d.join(format!("Screenshot {}.png", crate::stamp().replace(':', "-")))));
    waiting::put(&to, |to| crate::viewer::picture::save((p.w, p.h, &p.data), to)).map_err(|_| false)?.ok_or(true)
}
/// For files and the clipboard: colours not multiplied with their opacity, and white where nothing is, because many programs ignore the opacity
fn straight(mut p: Pixels) -> Pixels {
    for d in p.data.chunks_exact_mut(4) { match d[3] { 255 => {} 0 => d[..3].fill(255), a => for v in &mut d[..3] { *v = (*v as u32 * 255 / a as u32).min(255) as u8; } } }
    p
}
fn read(p: &Pixels) -> Result<String, &'static str> {
    use windows::{Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap}, Media::Ocr::OcrEngine, Storage::Streams::DataWriter};
    let e = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| "Windows has no text recognition for your languages")?;
    let work = || -> windows::core::Result<String> {
        let most = OcrEngine::MaxImageDimension()?.min(8000);
        // OCR works better on enlarged small text, and not at all on less than 40 pixels
        let k = if p.w.max(p.h) < 1400 { 2.0 } else { 1.0f32 }.max(48.0 / p.w.min(p.h).max(1) as f32).min(most as f32 / p.w.max(p.h) as f32);
        let big = if k != 1.0 { crate::viewer::picture::smaller((p.w, p.h, &p.data), (p.w as f32 * k) as u32, (p.h as f32 * k) as u32) } else { None };
        let p = big.as_ref().unwrap_or(p);
        let w = DataWriter::new()?;
        w.WriteBytes(&p.data)?;
        let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
        let r = e.RecognizeAsync(&b)?.join()?;
        let l = r.Lines()?.into_iter().map(|l| Ok(l.Text()?.to_string_lossy())).collect::<windows::core::Result<Vec<_>>>()?;
        Ok(l.join("\r\n"))
    };
    work().map_err(|e| { crate::log(&format!("text of a picture: {e}")); "Windows could not read this" })
}

impl View for Capture {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = (l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32);
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.out.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => {
                self.at = at;
                let was = self.hover;
                self.hover = if self.from.is_some() { None } else { self.hit(at) };
                if self.from.is_some() && self.kind == Kind::Free && self.lasso.last().is_none_or(|p| far(*p, at, 2.0)) { self.lasso.push(at); }
                // Nothing else follows the pointer
                if self.from.is_some() || self.hover != was || matches!(self.kind, Kind::Window | Kind::Color | Kind::Ruler) { self.paint(); }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.at = at;
                self.held = self.hit(at);
                if self.held.is_some() { self.paint(); return DONE; }
                (self.busy, self.from, self.hover) = (None, Some(at), None);
                self.lasso = if self.kind == Kind::Free { vec![at] } else { vec![] };
                if !self.me.is_invalid() { unsafe { SetCapture(self.me); } }
                self.paint();
            }
            WM_LBUTTONUP => {
                self.at = at;
                if let Some(h) = self.held.take() { if self.hit(at) == Some(h) { self.act(h); } else { self.paint(); } return DONE; }
                if self.from.is_none() { return DONE; }
                if !self.me.is_invalid() { unsafe { let _ = ReleaseCapture(); } }
                self.choose();
            }
            // Lets go of what is being dragged first
            WM_RBUTTONUP => if self.from.take().is_some() { self.lasso.clear(); self.paint(); } else { self.leave() },
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => if self.from.take().is_some() { self.lasso.clear(); self.paint(); } else { self.leave() },
                VK_RETURN => if self.from.is_some() || self.kind != Kind::Box { self.choose() } else { self.act(Hit::Kind(2)) },
                k @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => { let mut p = win::pointer(); match k { VK_LEFT => p.x -= 1, VK_RIGHT => p.x += 1, VK_UP => p.y -= 1, _ => p.y += 1 } if !crate::DRY { unsafe { let _ = SetCursorPos(p.x, p.y); } } }
                k if self.from.is_none() && (VK_1.0..=VK_8.0).contains(&k.0) => self.act(Hit::Kind((k.0 - VK_1.0) as usize)),
                _ => return None,
            },
            // Alt + F4, or somebody else ends it: the next one could not start as long as this process is there
            WM_CLOSE => self.leave(),
            // A screen has come or gone, or has another size: this picture is of something else
            WM_DISPLAYCHANGE if !crate::DRY => self.leave(),
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !self.me.is_invalid() && win::visible(self.me) && !crate::DRY { self.leave(); } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { if self.from.is_none() && self.hit((l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32)).is_some() { IDC_HAND } else { IDC_CROSS } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::wall;
    pub fn scene(w: i32, h: i32) -> Surface {
        let mut s = Surface::default();
        s.size(w, h);
        let p = wall::paint("silk", w as u32, h as u32, 3, wall::BLACK);
        let i = Image::new(p.w, p.h, p.data);
        s.draw(1.0, |c| { c.image(&i, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0); c.round(rect(200.0, 150.0, 620.0, 380.0), 10.0, Color(0xFFFFFF, 1.0)); c.text("The quick brown fox jumps over the lazy dog", rect(230.0, 190.0, 560.0, 40.0), text(24.0), Color(0x202020, 1.0), Align::Left); c.text("Invoice 4711", rect(230.0, 250.0, 560.0, 40.0), bold(24.0), Color(0x202020, 1.0), Align::Left); });
        s
    }
    fn send(c: &mut Capture, m: u32, x: i32, y: i32) { c.message(m, WPARAM(0), LPARAM((x as u16 as isize) | (y as u16 as isize) << 16)); }
    fn key(c: &mut Capture, k: VIRTUAL_KEY) { c.message(WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)); }
    fn pull(c: &mut Capture, l: &[(i32, i32)]) { send(c, WM_LBUTTONDOWN, l[0].0, l[0].1); for p in l { send(c, WM_MOUSEMOVE, p.0, p.1); } let e = l[l.len() - 1]; send(c, WM_LBUTTONUP, e.0, e.1); }
    fn shot() -> Option<card::Shot> { match THEN.take() { Some(Then::Shot(s)) => Some(s), _ => None } }
    fn desk(kind: Kind, k: f32) -> Capture { made(scene(1280, 800), vec![RECT { left: 200, top: 150, right: 820, bottom: 530 }], kind, k, POINT::default(), RECT { left: 0, top: 36, right: 1280, bottom: 800 }) }
    fn clean() { let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("hyper-shots-{}-{:?}", std::process::id(), std::thread::current().id()))); }
    /// The picture is the screen, pixel for pixel, and nothing is chosen that nobody asked for
    #[test]
    fn takes_what_was_dragged() {
        crate::monkey::apart("capture");
        crate::monkey::furnish(true, "dark");
        let mut c = desk(Kind::Box, 1.0);
        let all = c.shot.pixels();
        send(&mut c, WM_MOUSEMOVE, 400, 300);
        c.paint();
        assert!(c.wanted().is_none(), "a window is offered");
        pull(&mut c, &[(400, 300)]);
        assert!(shot().is_none() && c.from.is_none(), "a click alone takes nothing");
        pull(&mut c, &[(700, 500), (400, 320), (300, 200)]);
        let s = shot().expect("no picture");
        assert_eq!((s.p.w, s.p.h, s.good, s.says), (401, 301, true, "Copied and saved"));
        for y in 0..301 { let a = ((y + 200) * 1280 + 300) * 4; assert!(s.p.data[y * 401 * 4..(y + 1) * 401 * 4] == all[a..a + 401 * 4], "line {y}"); }
        let f = s.kept.expect("not saved");
        let back = match crate::viewer::picture::read(&f) { Ok(r) => r, Err(e) => panic!("{e}") };
        assert_eq!(back.real, (401, 301));
        // Let go of with Esc
        send(&mut c, WM_LBUTTONDOWN, 100, 100); send(&mut c, WM_MOUSEMOVE, 300, 300);
        key(&mut c, VK_ESCAPE);
        send(&mut c, WM_LBUTTONUP, 300, 300);
        assert!(shot().is_none());
        // Alt + F4 ends the process as Esc does. The usual answer of Windows takes only the window away.
        assert!(c.message(WM_CLOSE, WPARAM(0), LPARAM(0)) == DONE && shot().is_none());
        // Only on request
        key(&mut c, VK_2);
        assert_eq!(c.kind, Kind::Window);
        pull(&mut c, &[(400, 300)]);
        assert_eq!(shot().map(|s| (s.p.w, s.p.h)), Some((620, 380)));
        key(&mut c, VK_3);
        assert_eq!(shot().map(|s| (s.p.w, s.p.h)), Some((1280, 800)));
        crate::config::set_for_test("shot_save", "off");
        key(&mut c, VK_1);
        pull(&mut c, &[(10, 10), (60, 60)]);
        assert!(shot().is_some_and(|s| s.kept.is_none() && s.says == "Copied"));
        clean();
    }
    /// Controlled folder access: the picture waits, and lies where it belongs as soon as Windows lets it
    #[test]
    fn a_blocked_picture_waits() {
        crate::monkey::apart("blockedshot");
        crate::monkey::furnish(true, "dark");
        clean();
        let d = std::env::temp_dir().join(format!("hyper-shots-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::write(&d, "").unwrap();
        crate::debloat::allow::tests::ON.set(true);
        ops::GUARDED.set(Some(d.clone()));
        let mut c = desk(Kind::Box, 1.0);
        pull(&mut c, &[(700, 500), (300, 200)]);
        let s = shot().expect("no picture");
        assert!(s.waits && s.kept.is_none() && !s.good && s.says == "Copied, not saved yet" && waiting::many() == 1);
        std::fs::remove_file(&d).unwrap();
        assert!(waiting::bring() == 1 && std::fs::read_dir(&d).unwrap().count() == 1);
        clean();
    }
    #[test]
    fn freehand_is_empty_outside() {
        crate::monkey::apart("freehand");
        crate::monkey::furnish(true, "dark");
        let mut c = desk(Kind::Free, 1.0);
        pull(&mut c, &[(300, 200), (500, 200), (500, 400)]);
        let p = shot().expect("no picture").p;
        let at = |x: usize, y: usize| p.data[(y * p.w as usize + x) * 4 + 3];
        assert_eq!((p.w, p.h, at(150, 20), at(20, 150), at(100, 90), at(90, 100)), (201, 201, 255, 0, 255, 0));
        let s = straight(p);
        assert_eq!(s.data[(150 * 201 + 20) * 4..][..4], [255, 255, 255, 0], "white for programs that ignore the opacity");
        clean();
    }
    /// Everything in the bar can be reached, on narrow screens as well, and goes away while something is dragged
    #[test]
    fn the_bar_fits_and_works() {
        crate::monkey::apart("snipbar");
        for (theme, k) in [("dark", 1.0), ("light", 1.5), ("dark", 1.75)] {
            crate::monkey::furnish(true, theme);
            let mut c = desk(Kind::Box, k);
            c.paint();
            assert_eq!(c.hots.len(), KINDS.len() + 2);
            let mid = |c: &Capture, h: Hit| { let r = c.hots.iter().find(|x| x.1 == h).expect("not there").0; ((r.x + r.w / 2.0) as i32, (r.y + r.h / 2.0) as i32) };
            let clock = mid(&c, Hit::Clock);
            pull(&mut c, &[clock]);
            assert!(c.clock && c.hots.len() == KINDS.len() + 5);
            for (n, (r, h)) in c.hots.iter().enumerate() { assert!(r.x >= 0.0 && r.right() <= 1280.0 && r.y >= 36.0 && r.w >= 40.0 && c.hots[..n].iter().all(|o| o.0.right() <= r.x + 0.1), "{h:?} {r:?}"); }
            c.out.save(&format!("snip-clock-{theme}-{k}.bmp"));
            let three = mid(&c, Hit::Wait(3));
            pull(&mut c, &[three]);
            assert!(matches!(THEN.take(), Some(Then::Again(Kind::Box, 3))));
            c.clock = false;
            c.paint();
            for (n, kind) in KINDS.iter().enumerate().filter(|k| k.1.0 != Kind::Full) { let p = mid(&c, Hit::Kind(n)); pull(&mut c, &[p]); assert_eq!(c.kind, kind.0); assert!(THEN.take().is_none()); }
            key(&mut c, VK_1);
            let p = mid(&c, Hit::Kind(3));
            send(&mut c, WM_MOUSEMOVE, p.0, p.1);
            c.out.save(&format!("snip-{theme}-{k}.bmp"));
            send(&mut c, WM_LBUTTONDOWN, 260, 210); send(&mut c, WM_MOUSEMOVE, 700, 480);
            assert!(c.hots.is_empty() && c.hover.is_none());
            c.out.save(&format!("snip-drag-{theme}-{k}.bmp"));
            key(&mut c, VK_ESCAPE);
            key(&mut c, VK_2); send(&mut c, WM_MOUSEMOVE, 400, 300);
            c.out.save(&format!("snip-window-{theme}-{k}.bmp"));
            key(&mut c, VK_5);
            pull(&mut c, &[(100, 200), (500, 500)]);
            assert!(matches!(THEN.take(), Some(Then::Film(r, _)) if (r.left, r.top, r.right, r.bottom) == (100, 200, 501, 501)));
        }
    }
    #[test]
    fn any_input_is_fine() {
        crate::monkey::apart("snipany");
        crate::monkey::furnish(true, "dark");
        crate::config::set_for_test("shot_save", "off");
        let mut c = desk(Kind::Box, 1.25);
        let mut seed = 7u32;
        let mut next = |n: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) % n };
        for n in 0..1500 {
            let (x, y) = (next(1400) as i32 - 60, next(900) as i32 - 50);
            match next(9) { 0..=3 => send(&mut c, WM_MOUSEMOVE, x, y), 4 => send(&mut c, WM_LBUTTONDOWN, x, y), 5 | 6 => send(&mut c, WM_LBUTTONUP, x, y), 7 => send(&mut c, WM_RBUTTONUP, x, y), _ => { let k = [VK_1, VK_2, VK_4, VK_5, VK_7, VK_8, VK_RETURN, VK_ESCAPE][next(8) as usize]; key(&mut c, k); } }
            if let Some(s) = shot() { assert!(s.p.w > 2 && s.p.h > 2 && s.p.data.len() == (s.p.w * s.p.h * 4) as usize); }
            // Painted piece by piece it looks as if everything had been painted
            if n % 15 != 0 { continue; }
            c.paint();
            let piece = c.out.pixels();
            c.drawn = None;
            c.paint();
            let bad = piece.chunks(4).zip(c.out.raw().chunks(4)).enumerate().filter(|(_, (a, b))| (0..3).any(|i| a[i].abs_diff(b[i]) > 6)).map(|(i, _)| (i % 1280, i / 1280)).collect::<Vec<_>>();
            assert!(bad.is_empty(), "step {n}, {:?} at {:?}: {} pixels are old, the first at {:?}", c.kind, c.at, bad.len(), bad[0]);
        }
    }
    /// Steps of the mouse on a large screen
    #[test]
    #[ignore = "a measurement"]
    fn how_fast() {
        crate::monkey::apart("snipfast");
        crate::monkey::furnish(true, "dark");
        for (w, h) in [(1920, 1080), (3840, 2160)] {
            let t = std::time::Instant::now();
            let mut c = made(scene(w, h), vec![RECT { left: 200, top: 150, right: 820, bottom: 530 }], Kind::Box, 1.0, POINT::default(), RECT { left: 0, top: 36, right: w, bottom: h });
            c.paint();
            println!("{w} x {h}: ready after {:?}", t.elapsed());
            for kind in [Kind::Box, Kind::Window, Kind::Color, Kind::Ruler] {
                c.kind = kind;
                c.paint();
                if kind == Kind::Box { send(&mut c, WM_LBUTTONDOWN, 500, 400); }
                for whole in [true, false] { let t = std::time::Instant::now(); for n in 0..40 { if whole { c.drawn = None; } send(&mut c, WM_MOUSEMOVE, 600 + n * 9, 500 + n * 5); } println!("  {kind:?}, {}: {:.2} ms a step", if whole { "everything" } else { "what changes" }, t.elapsed().as_secs_f64() * 25.0); }
                key(&mut c, VK_ESCAPE);
            }
            let r = RECT { left: 0, top: 0, right: w, bottom: h };
            let t = std::time::Instant::now();
            let p = c.cut(r, &[]);
            println!("  cut {:?}", t.elapsed());
            let t = std::time::Instant::now();
            save(&p, None).unwrap();
            println!("  saved as PNG {:?}", t.elapsed());
        }
        clean();
    }
    #[test]
    fn measures_between_edges() {
        let mut s = Surface::default();
        s.size(400, 300);
        s.draw(1.0, |c| { c.clear(Color(0x202020, 1.0)); c.fill(rect(100.0, 80.0, 120.0, 40.0), Color(0x3A6FE0, 1.0)); });
        let mut c = made(s, vec![], Kind::Ruler, 1.0, POINT::default(), RECT { left: 0, top: 0, right: 400, bottom: 300 });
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
        let mut c = made(scene(640, 480), vec![], Kind::Color, 1.0, POINT::default(), RECT { left: 0, top: 0, right: 640, bottom: 480 });
        for (x, y) in [(0, 0), (639, 479), (320, 200)] { send(&mut c, WM_MOUSEMOVE, x, y); }
        c.out.save("capture-color.bmp");
    }
    /// Needs an OCR language on this PC (English or German)
    #[test]
    fn reads_text() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let s = scene(1280, 800);
        match read(&Pixels { w: 1280, h: 800, data: s.pixels() }) { Ok(t) => { println!("{t:?}"); assert!(t.contains("quick brown fox") && t.contains("4711"), "{t}"); } Err(e) => return println!("none here: {e}") }
        // One line, cut closely: less than 40 pixels high
        let row = |top: usize, h: usize| (top..top + h).flat_map(|y| s.pixels()[(y * 1280 + 225) * 4..(y * 1280 + 800) * 4].to_vec()).collect::<Vec<u8>>();
        assert!(read(&Pixels { w: 575, h: 30, data: row(196, 30) }).unwrap().contains("brown fox"));
        assert_eq!(read(&Pixels { w: 3, h: 3, data: vec![255; 36] }), Ok(String::new()));
    }
}
