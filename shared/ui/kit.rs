//! What the windows of our own apps have in common: buttons, switches, choices, and a title bar that is part of the page.
use super::{Theme, draw::*, win};
use std::cell::{Cell, RefCell};
use windows::Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, UI::WindowsAndMessaging::*};

/// A red dot, for recording
pub const DOT: &str = "\u{EA3B}";
/// `H`: what can be pressed
pub struct Kit<'a, H: Copy + PartialEq> { pub c: &'a Canvas<'a>, pub t: Theme, pub hots: RefCell<Vec<(Rect, H)>>, pub hover: Option<H>, /** The part that scrolls, while it is drawn */ pub view: Cell<Option<Rect>> }
impl<'a, H: Copy + PartialEq> Kit<'a, H> {
    pub fn new(c: &'a Canvas<'a>, t: Theme, hover: Option<H>) -> Kit<'a, H> { Kit { c, t, hots: RefCell::new(vec![]), hover, view: Cell::new(None) } }
    pub fn round(&self, v: f32) -> f32 { v * self.t.corner / 14.0 }
    /// Only the part that can be seen
    pub fn hot(&self, r: Rect, h: H) { let r = match self.view.get() { Some(v) => { let (y, b) = (r.y.max(v.y), r.bottom().min(v.bottom())); if b - y < 4.0 { return; } rect(r.x, y, r.w, b - y) } None => r }; self.hots.borrow_mut().push((r, h)); }
    pub fn over(&self, h: H) -> bool { self.hover == Some(h) }
    pub fn say(&self, s: &str, r: Rect, f: Font, c: Color) { self.c.text(s, r, f, c, Align::Left) }
    pub fn sign(&self, s: &str, r: Rect, size: f32, lit: bool, h: H) {
        let over = self.over(h);
        if over { self.c.round(r, self.round(8.0), self.t.over()); } else if lit { self.c.round(r, self.round(8.0), self.t.raised); }
        self.c.glyph(s, r, size * self.t.give(over), if lit || over { self.t.strong } else { self.t.text });
        self.hot(r, h);
    }
    pub fn switch(&self, x: f32, y: f32, on: bool, h: H) {
        let r = rect(x, y, 40.0, 22.0);
        self.c.round(r, self.t.corner.min(11.0), if on { self.t.accent } else { self.t.faint });
        self.c.round(rect(if on { x + 21.0 } else { x + 3.0 }, y + 3.0, 16.0, 16.0), self.t.corner.min(8.0), if on { self.t.on_accent } else { self.t.strong });
        self.c.switch(r, on);
        self.hot(rect(x - 5.0, y - 7.0, 50.0, 36.0), h);
    }
    pub fn wide(s: &str, name: &str, chip: &str) -> f32 { width(name, medium(12.5)).ceil() + 24.0 + if s.is_empty() { 0.0 } else { 20.0 } + if chip.is_empty() { 0.0 } else { width(chip, text(11.0)).ceil() + 20.0 } }
    /// Returns its left edge. `chip`: the key that does the same.
    pub fn button(&self, s: &str, name: &str, chip: &str, right: f32, y: f32, main: bool, h: H) -> f32 {
        let w = Self::wide(s, name, chip);
        let (r, over, t) = (rect(right - w, y, w, 32.0), self.over(h), &self.t);
        let (back, ink) = if main { (if over { t.accent.mix(t.back.a(1.0), 0.14) } else { t.accent }, t.on_accent) } else { (if over { t.over() } else if t.dark { t.fold } else { t.raised }, t.strong) };
        self.c.round(r, self.round(9.0), back);
        // On a white card grey alone is no button
        if !main && !t.dark { self.c.edge(r, self.round(9.0), t.faint, 1.0); }
        let mut x = r.x + 12.0;
        if !s.is_empty() { self.c.glyph(s, rect(r.x + 8.0, r.y, 20.0, r.h), if s == DOT { 11.0 } else { 12.5 }, if s == DOT { t.bad } else { ink }); x += 20.0; }
        self.say(name, rect(x, r.y, w, r.h), medium(12.5), ink);
        if !chip.is_empty() { let cw = width(chip, text(11.0)).ceil() + 12.0; let k = rect(r.right() - cw - 7.0, r.y + 7.0, cw, 18.0); self.c.round(k, self.round(5.0), ink.a(0.13)); self.c.text(chip, k, text(11.0), ink, Align::Center); }
        self.hot(r, h);
        r.x
    }
    /// A button that takes something away for good. Returns its left edge.
    pub fn danger(&self, name: &str, right: f32, y: f32, h: H) -> f32 {
        let (w, t) = (Self::wide("", name, ""), &self.t);
        let r = rect(right - w, y, w, 32.0);
        self.c.round(r, self.round(9.0), if self.over(h) { t.bad.mix(t.back.a(1.0), 0.16) } else { t.bad });
        self.say(name, rect(r.x + 12.0, r.y, w, r.h), medium(12.5), super::themes::ink_on(t.bad));
        self.hot(r, h);
        r.x
    }
    /// Shows where the keys are. Called last, so that it lies on top.
    pub fn ring(&self, focus: H) { if let Some(r) = self.hots.borrow().iter().find(|x| x.1 == focus) { self.c.edge(r.0.inset(-3.0), self.round(11.0), self.t.mark(), 2.0); } }
    pub fn picks_wide(l: &[(String, bool, H)]) -> f32 { l.iter().map(|p| width(&p.0, medium(12.5)).ceil() + 24.0).sum::<f32>() + 6.0 }
    pub fn picks(&self, right: f32, y: f32, most: f32, l: &[(String, bool, H)]) -> f32 {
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
    /// A slider, `v` from 0 to 1
    pub fn slide(&self, r: Rect, v: f32, h: H) {
        let (mid, v) = (r.y + r.h / 2.0, v.clamp(0.0, 1.0));
        self.c.round(rect(r.x, mid - 2.0, r.w, 4.0), 2.0, self.t.raised);
        self.c.round(rect(r.x, mid - 2.0, (r.w * v).max(4.0), 4.0), 2.0, self.t.accent);
        let k = if self.over(h) { 8.0 } else { 7.0 };
        self.c.round(rect(r.x + r.w * v - k, mid - k, 2.0 * k, 2.0 * k), k, self.t.accent);
        self.hot(rect(r.x - 8.0, r.y, r.w + 16.0, r.h), h);
    }
    /// Minimise, maximise, close at the upper right
    pub fn frame(&self, me: HWND, w: f32, active: bool, [min, max, close]: [H; 3]) {
        let ink = if active { self.t.strong } else { self.t.ash };
        let big = unsafe { IsZoomed(me).as_bool() };
        for (n, (s, h, red)) in [("\u{E8BB}", close, true), (if big { "\u{E923}" } else { "\u{E922}" }, max, false), ("\u{E921}", min, false)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = self.over(h);
            if over { self.c.fill(r, if red { Color(0xC42B1C, 1.0) } else { self.t.over() }); }
            self.c.glyph(s, r, 9.5, if over && red { Color(0xFFFFFF, 1.0) } else { ink });
            self.hot(r, h);
        }
    }
    /// A line of text near the lower edge that goes by itself
    pub fn toast(&self, s: &str, w: f32, h: f32, over: H) {
        let wide = (width(s, medium(12.5)) + 32.0).min(w - 40.0);
        let r = rect((w - wide) / 2.0, h - 54.0, wide, 38.0);
        self.c.shadow(r, self.round(11.0), 12.0, self.t.shade(0.5));
        self.c.round(r, self.round(11.0), self.t.raised);
        self.t.edge(self.c, r, self.round(11.0));
        self.say(s, rect(r.x + 15.0, r.y, r.w - 26.0, r.h), medium(12.5), self.t.strong);
        self.hot(r, over);
    }
}
/// The way with Tab, and back with Shift + Tab: from one thing that can be pressed to the next, in the order in which they were drawn. `None`: there is nothing.
pub fn step<H: Copy + PartialEq>(hots: &[(Rect, H)], now: Option<H>, back: bool) -> Option<H> {
    let last = hots.len().checked_sub(1)?;
    let at = now.and_then(|h| hots.iter().position(|x| x.1 == h));
    Some(hots[match (at, back) { (Some(0) | None, true) => last, (Some(n), true) => n - 1, (Some(n), false) if n < last => n + 1, _ => 0 }].1)
}
/// WM_NCHITTEST for a window that draws its own title bar of the height `top`. `hit`: something can be pressed there, and whether that is the button to maximise.
pub fn edge(me: HWND, w: WPARAM, l: LPARAM, scale: f32, top: f32, hit: impl Fn((f32, f32)) -> Option<bool>) -> LRESULT {
    unsafe {
        let r = DefWindowProcW(me, WM_NCHITTEST, w, l);
        if r.0 != HTCLIENT as isize { return r; }
        let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
        let _ = ScreenToClient(me, &mut p);
        let at = (p.x as f32 / scale, p.y as f32 / scale);
        if at.1 < 5.0 && !IsZoomed(me).as_bool() { return LRESULT(HTTOP as isize); }
        LRESULT(match hit(at) { Some(true) => HTMAXBUTTON, None if at.1 < top => HTCAPTION, _ => HTCLIENT } as isize)
    }
}
/// The pointer moves over the button to maximise, which belongs to Windows because of its menu for places
pub fn wait_outside(me: HWND) { use windows::Win32::UI::Input::KeyboardAndMouse::*; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: me, dwHoverTime: 0 }; unsafe { let _ = TrackMouseEvent(&mut t); } }
/// The size a window had the last time, in the middle of the screen with the pointer. `scale`: only for tests, 0 uses the screen's.
pub fn place(size: Option<(i32, i32, bool)>, usual: (f32, f32), least: (f32, f32), scale: f32) -> (win::Screen, RECT) {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = size.filter(|_| scale == 0.0).map_or(usual, |w| ((w.0 as f32).max(least.0), (w.1 as f32).max(least.1)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    (s, RECT { left: x, top: y, right: x + w, bottom: y + h })
}
