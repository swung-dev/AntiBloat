//! The editor for a picture of the screen: draw on it, hide something, cut it, copy, save or pin it.
use super::{At, between, far, of, read, save, straight};
use crate::{
    shell::{self, postcard},
    sys::media::Pixels,
    ui::{draw::*, field::{BLINK, Did, Field}, sign, theme, wall, win::{self, DONE, View}},
    waiting,
};
use std::path::PathBuf;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool { Arrow, Box, Line, Pen, Marker, Text, Number, Hide, Crop }
const TOOLS: [(Tool, &str, &str); 9] = [(Tool::Arrow, "\u{E8AD}", "Arrow"), (Tool::Box, "\u{E739}", "Box"), (Tool::Line, "\u{E738}", "Line"), (Tool::Pen, "\u{ED63}", "Pen"), (Tool::Marker, "\u{E7E6}", "Marker"), (Tool::Text, "\u{E8D2}", "Text"), (Tool::Number, "\u{E8EF}", "Numbers"), (Tool::Hide, "\u{E72E}", "Hide"), (Tool::Crop, "\u{E7A8}", "Crop")];
const INKS: [u32; 6] = [0xFF3B30, 0xFF9F0A, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF];
/// Points are pixels of the picture. `k`: how large a line on the screen is in them.
#[derive(Clone, Debug)]
struct Mark { tool: Tool, ink: usize, k: f32, p: Vec<At>, text: String }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Tool(usize), Ink(usize), Undo, Words, Frame, Pin, Folder, Copy, Save, Allow, /** Answers to the question at the end */ Keep, Drop }
/// Height of the tools
const TOP: f32 = 60.0;

struct Editor {
    me: HWND, scale: f32, surface: Surface, own: Image, /** Not a rectangle */ holes: bool, marks: Vec<Mark>, /** Before each cut */ past: Vec<(Image, Vec<Mark>)>,
    tool: Tool, ink: usize, draws: bool, crop: Option<(At, At)>, text: Field, writing: Option<At>, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, held: Option<Hit>, busy: Option<&'static str>, /** The picture waits until Hyper is allowed */ waits: bool,
    kept: Option<PathBuf>, /** Something is not in the file yet */ fresh: bool, /** The file has marks */ wrote: bool, asks: bool, /** A pinned picture outlives the window */ stays: bool,
}
fn made(p: Pixels, kept: Option<PathBuf>, scale: f32) -> Editor {
    let holes = p.data.chunks_exact(4).any(|d| d[3] != 255);
    Editor { me: HWND::default(), scale, surface: Surface::default(), own: Image::new(p.w, p.h, p.data), holes, marks: vec![], past: vec![], tool: Tool::Pen, ink: 0, draws: false, crop: None, text: Field::default(), writing: None, hots: vec![], hover: None, held: None, busy: None, waits: false, kept, fresh: false, wrote: false, asks: false, stays: false }
}
/// Its own window, in the size of the picture if the screen has room for that
pub fn open(p: Pixels, kept: Option<PathBuf>, s: win::Screen) {
    let (k, most) = (s.scale, (s.work.right - s.work.left, s.work.bottom - s.work.top));
    let w = (p.w as i32 + (56.0 * k) as i32).clamp((880.0 * k) as i32, most.0 * 9 / 10);
    let h = (p.h as i32 + ((TOP + 88.0) * k) as i32).clamp((460.0 * k) as i32, most.1 * 9 / 10);
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let style = win::Style { class: "Hyper.Snip", title: "Screenshot", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = match win::open(made(p, kept, k), style) { Ok(x) => x, Err(e) => return crate::log(&format!("editor: {e}")) };
    { let mut v = v.borrow_mut(); v.me = h; crate::ui::caption(h); v.resize(); v.paint(); }
    unsafe { let _ = ShowWindow(h, SW_SHOWNORMAL); }
    win::focus(h);
}

fn draw(c: &Canvas, m: &Mark) {
    let (k, thick, ink) = (m.k, 3.4 * m.k, Color(INKS[m.ink], 1.0));
    let (a, b) = (m.p[0], m.p[m.p.len() - 1]);
    let r = of(between(a, b));
    match m.tool {
        Tool::Arrow => {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy);
            if long < 2.0 { return; }
            let (ux, uy) = (dx / long, dy / long);
            let head = (thick * 4.6).min(long * 0.6);
            for n in 0..14 { let (p, q) = (n as f32 / 14.0, (n + 1) as f32 / 14.0); let at = |p: f32| (a.0 + ux * (long - head * 0.75) * p, a.1 + uy * (long - head * 0.75) * p); c.line(at(p), at(q), ink, thick * (0.45 + 0.75 * q)); }
            c.triangle(b, (b.0 - ux * head - uy * head * 0.52, b.1 - uy * head + ux * head * 0.52), (b.0 - ux * head + uy * head * 0.52, b.1 - uy * head - ux * head * 0.52), ink);
        }
        Tool::Box => c.edge(r, 5.0 * k, ink, thick),
        Tool::Line => c.line(a, b, ink, thick),
        Tool::Pen => c.path(&m.p, ink, thick),
        Tool::Marker => c.round(r, 2.0 * k, ink.a(0.38)),
        // Solid, because a blur can be reversed
        Tool::Hide => c.round(r, 3.0 * k, Color(0x101010, 1.0)),
        Tool::Crop => {}
        Tool::Text => { let f = bold(thick * 6.4); let w = width(&m.text, f); c.round(rect(a.0 - 6.0 * k, a.1 - 2.0 * k, w + 12.0 * k, f.1 * 1.5 + 4.0 * k), 6.0 * k, Color(0, 0.80)); c.text(&m.text, rect(a.0, a.1, w + 4.0, f.1 * 1.5), f, ink, Align::Left); }
        Tool::Number => { let d = thick * 8.5; let b = rect(a.0 - d / 2.0, a.1 - d / 2.0, d, d); c.shadow(b, d / 2.0, 5.0 * k, 0.4); c.round(b, d / 2.0, ink); c.edge(b, d / 2.0, Color(0xFFFFFF, 0.9), 1.6 * k); c.text(&m.text, b, bold(d * 0.52), crate::ui::themes::ink_on(ink), Align::Center); }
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
impl Editor {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        if r.right > 0 && r.bottom > 0 { self.surface.size(r.right, r.bottom); }
    }
    /// Place of the picture in the window, and its size there. Never larger than it is.
    fn place(&self) -> (f32, f32, f32) {
        let (k, w, h) = (self.scale, self.own.w as f32, self.own.h as f32);
        let (room, tall) = (self.surface.w as f32 - 40.0 * k, self.surface.h as f32 - (TOP + 36.0) * k);
        let z = (room / w).min(tall / h).clamp(0.02, 1.0);
        (((self.surface.w as f32 - w * z) / 2.0).round(), (TOP * k + ((self.surface.h as f32 - (TOP + 16.0) * k - h * z) / 2.0).max(0.0)).round(), z)
    }
    fn inside(&self, at: At) -> At { let (x, y, z) = self.place(); ((at.0 - x) / z, (at.1 - y) / z) }
    /// Size of a line, in pixels of the picture
    fn line(&self) -> f32 { self.scale / self.place().2 }
    fn paint(&mut self) {
        let (t, k, (x, y, z)) = (theme().whole(), self.scale, self.place());
        let (w, h) = (self.surface.w as f32 / k, self.surface.h as f32 / k);
        let (pw, ph) = (self.own.w as f32, self.own.h as f32);
        let mut hots = vec![];
        let mut says = None;
        self.surface.draw(k, |c| {
            c.clear(t.back.a(1.0 / t.back.1.max(0.01)));
            says = self.tools(c, &t, w, &mut hots);
            c.edge(rect(x / k, y / k, pw * z / k, ph * z / k).inset(-1.0), 0.0, t.line, 1.0);
        });
        self.surface.touch(z, rect(x / z, y / z, pw, ph), |c| c.moved(x / z, y / z, || {
            let all = rect(0.0, 0.0, pw, ph);
            if self.holes { c.checker(all, 9.0 * k / z, if t.dark { [Color(0x1C1C1C, 1.0), Color(0x2A2A2A, 1.0)] } else { [Color(0xFFFFFF, 1.0), Color(0xE6E6E6, 1.0)] }); }
            c.image(&self.own, all, 0.0, 1.0);
            for m in &self.marks { draw(c, m); }
            let k = k / z;
            if let Some(at) = self.writing { let f = bold(3.4 * k * 6.4); let w = width(&self.text, f).max(20.0); c.round(rect(at.0 - 6.0 * k, at.1 - 2.0 * k, w + 18.0 * k, f.1 * 1.5 + 4.0 * k), 6.0 * k, Color(0, 0.6)); self.text.draw(c, &crate::ui::Theme { strong: Color(INKS[self.ink], 1.0), ..t }, rect(at.0, at.1, w + 8.0 * k, f.1 * 1.5), f, "", true); }
            if let Some((a, b)) = self.crop {
                let r = of(between(a, b));
                for q in [rect(0.0, 0.0, pw, r.y), rect(0.0, r.bottom(), pw, ph - r.bottom()), rect(0.0, r.y, r.x, r.h), rect(r.right(), r.y, pw - r.right(), r.h)] { if q.w > 0.0 && q.h > 0.0 { c.fill(q, Color(0, 0.5)); } }
                c.edge(r, 0.0, Color(0xFFFFFF, 1.0), 1.2 * k);
            }
        }));
        self.surface.touch(k, rect(0.0, 0.0, w, h), |c| {
            let pill = |s: &str, mid: f32, y: f32| { let f = medium(12.0); let wide = width(s, f) + 20.0; let r = rect((mid - wide / 2.0).clamp(6.0, (w - wide - 6.0).max(6.0)), y, wide, 26.0); c.round(r, 8.0, t.back.a(1.0 / t.back.1.max(0.01))); c.edge(r, 8.0, t.line, 1.0); c.text(s, r, f, t.text, Align::Center); };
            if let Some((mid, s)) = &says { pill(s, *mid, TOP - 8.0); } else if let Some(s) = self.busy { pill(s, w / 2.0, h - 40.0); }
            if self.waits && self.busy.is_some() && !self.asks {
                let b = rect(w / 2.0 - 52.0, h - 76.0, 104.0, 30.0);
                c.round(b, 9.0, t.accent.a(if self.hover == Some(Hit::Allow) { 0.88 } else { 1.0 }));
                c.text(waiting::ALLOW, b, medium(12.5), t.on_accent, Align::Center);
                hots.insert(0, (b, Hit::Allow));
            }
            if self.asks {
                let r = rect((w - 380.0) / 2.0, h - 66.0, 380.0, 50.0);
                c.shadow(r, 12.0, 12.0, t.shade(0.5));
                c.round(r, 12.0, t.card);
                c.edge(r, 12.0, t.line, 1.0);
                c.text("Save what you changed?", rect(r.x + 16.0, r.y, 180.0, r.h), medium(13.0), t.strong, Align::Left);
                for (id, s, x, main) in [(Hit::Keep, "Save", 92.0, true), (Hit::Drop, "Don't save", 192.0, false)] {
                    let b = rect(r.right() - x, r.y + 9.0, if main { 82.0 } else { 94.0 }, 32.0);
                    let over = self.hover == Some(id);
                    c.round(b, 9.0, if main { t.accent.a(if over { 0.88 } else { 1.0 }) } else if over { t.over() } else { t.fold });
                    c.text(s, b, medium(12.5), if main { t.on_accent } else { t.strong }, Align::Center);
                    hots.insert(0, (b, id));
                }
            }
        });
        self.hots = hots;
        if !self.me.is_invalid() { unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); } }
    }
    /// Returns the label below the pointer
    fn tools(&self, c: &Canvas, t: &crate::ui::Theme, w: f32, hots: &mut Vec<(Rect, Hit)>) -> Option<(f32, String)> {
        let mut says = None;
        let mut button = |r: Rect, id: Hit, s: &str, label: String, lit: bool, able: bool| {
            let over = able && self.hover == Some(id);
            if lit { c.round(r.inset(1.0), 9.0, t.accent); } else if over { c.round(r.inset(1.0), 9.0, t.over()); }
            let ink = if lit { t.on_accent } else if able { t.strong } else { t.faint };
            if id == Hit::Tool(6) { let b = rect(r.x + (r.w - 17.0) / 2.0, r.y + (r.h - 17.0) / 2.0, 17.0, 17.0); c.edge(b, 8.5, ink, 1.4); c.text("1", b, bold(10.5), ink, Align::Center); } else { c.glyph(s, r, 15.0 * t.give(over), ink); }
            if over { says = Some((r.x + r.w / 2.0, label)); }
            if able { hots.push((r, id)); }
        };
        let (mut x, y) = (12.0, 12.0);
        for (n, (tool, s, label)) in TOOLS.iter().enumerate() { button(rect(x, y, 36.0, 36.0), Hit::Tool(n), s, format!("{label}   {}", n + 1), self.tool == *tool, true); x += 36.0; }
        let from = x + 12.0;
        x = w - 12.0 - 80.0;
        let save = rect(x, y + 2.0, 80.0, 32.0);
        x -= 8.0;
        for (id, s, label, able) in [(Hit::Copy, "\u{E8C8}", "Copy   Ctrl + C", true), (Hit::Folder, sign::FOLDER, "Show the file", self.kept.is_some()), (Hit::Pin, sign::PIN, "Keep it on top of everything", true), (Hit::Frame, "\u{E91B}", "Copy with a frame", true), (Hit::Words, "\u{E8C1}", "Copy the text in it", true), (Hit::Undo, "\u{E7A7}", "Undo   Ctrl + Z", !self.marks.is_empty() || !self.past.is_empty())] { x -= 36.0; button(rect(x, y, 36.0, 36.0), id, s, label.into(), false, able); }
        let over = self.hover == Some(Hit::Save);
        c.round(save, 9.0, t.accent.a(if over { 0.88 } else { 1.0 }));
        c.text("Save", save, medium(13.0), t.on_accent, Align::Center);
        hots.push((save, Hit::Save));
        for (n, ink) in INKS.iter().enumerate() {
            let r = rect(from + n as f32 * 26.0, y, 26.0, 36.0);
            let m = if self.ink == n { 8.0 } else { 6.0 };
            let b = rect(r.x + 13.0 - m, r.y + 18.0 - m, 2.0 * m, 2.0 * m);
            c.round(b, m, Color(*ink, 1.0));
            // White on white needs an outline
            c.edge(b, m, t.faint, 1.0);
            if self.ink == n { c.edge(b.inset(-3.0), m + 3.0, t.strong, 1.4); }
            hots.push((r, Hit::Ink(n)));
        }
        says
    }
    fn picture(&self) -> Pixels {
        let mut s = Surface::default();
        s.size(self.own.w as i32, self.own.h as i32);
        s.put(&self.own.data);
        if !self.marks.is_empty() { s.touch(1.0, rect(0.0, 0.0, self.own.w as f32, self.own.h as f32), |c| for m in &self.marks { draw(c, m); }); }
        let mut data = s.pixels();
        // Text drawn with ClearType leaves holes in the opacity
        if !self.holes { for d in data.chunks_exact_mut(4) { d[3] = 255; } }
        Pixels { w: self.own.w, h: self.own.h, data }
    }
    fn cut(&mut self, r: RECT) {
        let p = self.picture();
        let (l, t, rr, b) = (r.left.max(0) as usize, r.top.max(0) as usize, (r.right.max(0) as usize).min(p.w as usize), (r.bottom.max(0) as usize).min(p.h as usize));
        if rr < l + 8 || b < t + 8 { return; }
        let data = (t..b).flat_map(|y| p.data[(y * p.w as usize + l) * 4..(y * p.w as usize + rr) * 4].iter().copied()).collect();
        let was = std::mem::replace(&mut self.own, Image::new((rr - l) as u32, (b - t) as u32, data));
        self.past.push((was, std::mem::take(&mut self.marks)));
        self.fresh = true;
    }
    fn store(&mut self) -> bool {
        match save(&straight(self.picture()), self.kept.clone()) {
            Ok(f) => { (self.kept, self.fresh, self.wrote, self.busy) = (Some(f), false, true, Some("Saved")); true }
            // It is not lost: nothing asks about it again
            Err(true) => { (self.fresh, self.wrote, self.waits, self.busy) = (false, true, true, Some(waiting::WAITS)); false }
            Err(false) => { self.busy = Some("It could not be saved"); false }
        }
    }
    fn close(&mut self) {
        self.done_writing();
        let changed = self.fresh && (self.wrote || !self.marks.is_empty() || !self.past.is_empty());
        if changed && !self.asks { self.asks = true; return self.paint(); }
        self.gone();
    }
    fn gone(&self) { win::post(self.me, WM_CLOSE, 1, 0); }
    fn act(&mut self, h: Hit) {
        self.done_writing();
        (self.busy, self.waits) = (None, false);
        match h {
            Hit::Allow => waiting::ask(),
            Hit::Tool(n) => self.tool = TOOLS[n].0,
            Hit::Ink(n) => self.ink = n,
            Hit::Undo => if self.marks.pop().is_some() { self.fresh = true; } else if let Some((p, m)) = self.past.pop() { (self.own, self.marks, self.fresh) = (p, m, true); },
            Hit::Copy => self.busy = Some(if postcard::to_clipboard(self.me, &straight(self.picture())) { "Copied" } else { "The clipboard is in use, try again" }),
            Hit::Frame => self.busy = Some(if postcard::to_clipboard(self.me, &framed(&self.picture(), self.scale)) { "Copied with a frame" } else { "The clipboard is in use, try again" }),
            Hit::Words => self.busy = Some(match read(&self.picture()) { Ok(t) if !t.trim().is_empty() => { crate::ui::field::copy(self.me, &t); "Text copied" } Ok(_) => "No text found there", Err(_) => "Windows has no text recognition for your languages" }),
            Hit::Folder => if let Some(f) = &self.kept { shell::show_in_folder(&f.display().to_string()); },
            Hit::Pin => { let r = win::rect_of(self.me); let (x, y, _) = self.place(); pin(self.picture(), POINT { x: r.left + x as i32, y: r.top + y as i32 }); self.stays = true; return self.gone(); }
            Hit::Save => { self.store(); }
            Hit::Keep => { self.asks = false; if self.store() { return self.gone(); } }
            Hit::Drop => return self.gone(),
        }
        self.paint();
    }
    fn done_writing(&mut self) {
        let Some(at) = self.writing.take() else { return };
        Field::beat(self.me, false);
        let text = self.text.trim().to_string();
        self.text.clear();
        if !text.is_empty() { self.add(Tool::Text, at, text); }
    }
    fn add(&mut self, tool: Tool, at: At, text: String) { self.marks.push(Mark { tool, ink: self.ink, k: self.line(), p: vec![at], text }); self.fresh = true; }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let at = win::spot(l, self.scale); self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) }
}
impl View for Editor {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = self.inside((l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32));
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_SIZE => { self.resize(); self.paint(); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (880.0 * self.scale) as i32, y: (360.0 * self.scale) as i32 }; },
            WM_SETTINGCHANGE | shell::RELOAD => { crate::config::reload(); crate::ui::caption(self.me); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            WM_MOUSEMOVE => {
                if self.draws && let Some(m) = self.marks.last_mut() { if m.tool == Tool::Pen { m.p.push(at); } else { m.p.truncate(1); m.p.push(at); } return { self.paint(); DONE }; }
                if let Some(c) = &mut self.crop { c.1 = (at.0.clamp(0.0, self.own.w as f32 - 1.0), at.1.clamp(0.0, self.own.h as f32 - 1.0)); self.paint(); return DONE; }
                let h = self.hit(l);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            win::LEFT => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.busy = None;
                self.held = self.hit(l);
                if self.held.is_some() { self.paint(); return DONE; }
                self.asks = false;
                self.done_writing();
                if at.0 < 0.0 || at.1 < 0.0 || at.0 >= self.own.w as f32 || at.1 >= self.own.h as f32 { self.paint(); return DONE; }
                match self.tool {
                    Tool::Text => { self.writing = Some(at); self.text.clear(); Field::beat(self.me, true); }
                    Tool::Number => { let n = self.marks.iter().filter(|m| m.tool == Tool::Number).count() + 1; self.add(Tool::Number, at, n.to_string()); }
                    Tool::Crop => { self.crop = Some((at, at)); unsafe { SetCapture(self.me); } }
                    tool => { self.add(tool, at, String::new()); self.draws = true; unsafe { SetCapture(self.me); } }
                }
                self.paint();
            }
            WM_LBUTTONUP => {
                if let Some(h) = self.held.take() { if self.hit(l) == Some(h) { self.act(h); } else { self.paint(); } return DONE; }
                if self.draws || self.crop.is_some() { unsafe { let _ = ReleaseCapture(); } }
                if std::mem::take(&mut self.draws) && self.marks.last().is_some_and(|m| m.p.len() < 2) { self.marks.pop(); }
                if let Some((a, b)) = self.crop.take() && far(a, b, 8.0) { self.cut(between(a, b)); }
                self.paint();
            }
            WM_CHAR if self.writing.is_some() => { if self.text.char(w.0 as u32) != Did::No { self.paint(); } }
            WM_TIMER if w.0 == BLINK => self.paint(),
            WM_KEYDOWN => {
                let ctrl = win::held(VK_CONTROL);
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => if self.writing.take().is_some() { self.text.clear(); Field::beat(self.me, false); self.paint(); } else if self.crop.take().is_some() || std::mem::take(&mut self.asks) { self.paint(); } else { self.close(); },
                    VK_RETURN if self.writing.is_some() => { self.done_writing(); self.paint(); }
                    VK_RETURN if self.asks => self.act(Hit::Keep),
                    k if self.writing.is_some() && !(ctrl && matches!(k, VK_S)) => { if self.text.key(k, self.me) == Did::No { return None; } self.paint(); }
                    VK_C if ctrl => self.act(Hit::Copy), VK_S if ctrl => self.act(Hit::Save), VK_Z if ctrl => self.act(Hit::Undo),
                    k if !ctrl && (VK_1.0..=VK_9.0).contains(&k.0) => self.act(Hit::Tool((k.0 - VK_1.0) as usize)),
                    _ => return None,
                }
            }
            // w 1: already asked
            WM_CLOSE => { if w.0 == 0 { self.close(); } else { return None; } }
            WM_DESTROY => { if !self.stays && !crate::DRY { unsafe { PostQuitMessage(0) }; } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR {
        if self.hit(l).is_some() { return IDC_HAND; }
        let at = self.inside((l.0 as u16 as i16 as f32, (l.0 >> 16) as u16 as i16 as f32));
        if at.0 < 0.0 || at.1 < 0.0 || at.0 >= self.own.w as f32 || at.1 >= self.own.h as f32 { IDC_ARROW } else if self.tool == Tool::Text { IDC_IBEAM } else { IDC_CROSS }
    }
}

/// Always-on-top picture. Wheel resizes, right click closes.
struct Pinned { me: HWND, own: Image, all: Pixels, surface: Surface, x: i32, y: i32, size: f32, solid: f32, held: Option<(POINT, POINT)> }
fn pin(p: Pixels, at: POINT) {
    let mut s = win::floating("Hyper.Pin");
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
            WM_LBUTTONDBLCLK | WM_MBUTTONUP | WM_RBUTTONUP => win::post(self.me, WM_CLOSE, 0, 0),
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE | VK_DELETE => win::post(self.me, WM_CLOSE, 0, 0), VK_C if win::held(VK_CONTROL) => { postcard::to_clipboard(self.me, &self.all); } _ => return None },
            WM_NCDESTROY | WM_DESTROY => { if !crate::DRY { unsafe { PostQuitMessage(0) }; } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_SIZEALL }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::tests::scene;
    fn at(e: &Editor, x: f32, y: f32) -> LPARAM { let (ox, oy, z) = e.place(); LPARAM(((ox + x * z).round() as i16 as u16 as isize) | ((oy + y * z).round() as i16 as u16 as isize) << 16) }
    fn pull(e: &mut Editor, l: &[(f32, f32)]) { let p: Vec<LPARAM> = l.iter().map(|q| at(e, q.0, q.1)).collect(); e.message(WM_LBUTTONDOWN, WPARAM(0), p[0]); for q in &p { e.message(WM_MOUSEMOVE, WPARAM(0), *q); } e.message(WM_LBUTTONUP, WPARAM(0), p[p.len() - 1]); }
    fn key(e: &mut Editor, k: VIRTUAL_KEY) { e.message(WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)); }
    fn editor(w: i32, h: i32, win: (i32, i32), k: f32) -> Editor { let s = scene(1280, 800); let mut p = Surface::default(); p.size(w, h); p.piece(&s, POINT { x: 180, y: 130 }, POINT::default(), w, h); let mut data = p.pixels(); for d in data.chunks_exact_mut(4) { d[3] = 255; } let mut e = made(Pixels { w: w as u32, h: h as u32, data }, None, k); e.surface.size(win.0, win.1); e.paint(); e }
    #[test]
    fn draws_cuts_and_takes_back() {
        crate::monkey::apart("snipedit");
        for (theme, k) in [("dark", 1.0), ("light", 1.25)] {
            crate::monkey::furnish(true, theme);
            // Smaller than the picture, so everything has to be converted
            let mut e = editor(1000, 640, ((900.0 * k) as i32, (560.0 * k) as i32), k);
            assert!(e.place().2 < 0.95);
            let first = e.picture().data;
            assert!(first == e.own.data, "not the picture that was taken");
            for (n, (tool, ..)) in TOOLS.iter().enumerate().filter(|t| !matches!(t.1.0, Tool::Text | Tool::Crop)) {
                key(&mut e, VIRTUAL_KEY(VK_1.0 + n as u16));
                assert_eq!(e.tool, *tool);
                pull(&mut e, &[(200.0, 200.0), (300.0, 260.0), (330.0, 210.0)]);
                assert!(e.marks.len() == 1 && e.picture().data != first, "{tool:?}");
                e.act(Hit::Undo);
                assert!(e.picture().data == first, "{tool:?}");
            }
            key(&mut e, VK_6);
            pull(&mut e, &[(300.0, 330.0)]);
            for x in "Look".encode_utf16() { e.message(WM_CHAR, WPARAM(x as usize), LPARAM(0)); }
            key(&mut e, VK_RETURN);
            assert_eq!(e.marks[0].text, "Look");
            for (tool, a, b) in [(0, (640.0, 420.0), (430.0, 170.0)), (1, (40.0, 110.0), (260.0, 170.0)), (7, (450.0, 60.0), (620.0, 100.0)), (6, (600.0, 330.0), (600.0, 330.0))] { e.act(Hit::Tool(tool)); pull(&mut e, &[a, b]); }
            e.hover = Some(Hit::Tool(4));
            e.paint();
            e.surface.save(&format!("edit-{theme}.bmp"));
            for (n, (r, h)) in e.hots.iter().enumerate() { assert!(r.x >= 0.0 && r.right() <= 900.0 && e.hots[..n].iter().all(|o| o.0.right() <= r.x || o.0.x >= r.right()), "{h:?} {r:?}"); }
            // Cut, with everything that was drawn, and back again
            let before = e.picture().data;
            e.act(Hit::Tool(8));
            pull(&mut e, &[(100.0, 50.0), (700.0, 450.0)]);
            assert!(e.marks.is_empty() && e.own.w.abs_diff(601) < 4 && e.own.h.abs_diff(401) < 4, "{} x {}", e.own.w, e.own.h);
            e.act(Hit::Undo);
            assert!(e.marks.len() == 5 && e.picture().data == before);
        }
    }
    /// As a real window: opens in the size of the picture, can be made small, and is gone after closing
    #[test]
    fn opens_and_closes() {
        crate::monkey::apart("snipwindow");
        crate::monkey::furnish(true, "dark");
        for (w, h) in [(5, 4), (700, 500), (6000, 300)] {
            let p = wall::paint("silk", w, h, 3, wall::BLACK);
            open(Pixels { w, h, data: p.data }, None, win::screen_at(POINT::default()));
            crate::monkey::pump(30);
            let find = || unsafe { FindWindowW(windows::core::w!("Hyper.Snip"), None) }.unwrap_or_default();
            let me = find();
            assert!(!me.is_invalid() && win::visible(me));
            win::place(me, RECT { left: 0, top: 0, right: 200, bottom: 100 }, HWND_TOP, SWP_NOZORDER);
            crate::monkey::pump(30);
            unsafe { SendMessageW(me, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0 as usize)), Some(LPARAM(0))); }
            crate::monkey::pump(60);
            assert!(find().is_invalid(), "{w} x {h} stays open");
        }
    }
    #[test]
    fn asks_before_a_drawing_is_lost() {
        crate::monkey::apart("snipasks");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-shots-{}-{:?}", std::process::id(), std::thread::current().id()));
        let files = || std::fs::read_dir(&d).map_or(0, |l| l.count());
        let mut e = editor(600, 400, (900, 560), 1.0);
        e.close();
        assert!(!e.asks, "nothing was drawn");
        pull(&mut e, &[(50.0, 50.0), (200.0, 120.0)]);
        e.close();
        assert!(e.asks);
        e.surface.save("edit-asks.bmp");
        key(&mut e, VK_ESCAPE);
        assert!(!e.asks && e.marks.len() == 1, "back to drawing");
        e.act(Hit::Save);
        let f = e.kept.clone().expect("not saved");
        let first = std::fs::read(&f).unwrap();
        e.close();
        assert!(!e.asks && files() == 1);
        pull(&mut e, &[(50.0, 150.0), (200.0, 220.0)]);
        e.close();
        key(&mut e, VK_RETURN);
        assert!(!e.asks && files() == 1 && std::fs::read(&f).unwrap() != first, "goes into the same file");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
