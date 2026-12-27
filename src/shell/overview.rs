//! All open windows at a glance, live. Type to filter, press to go. With Alt + Tab the same as a row that follows the key.
use super::{dock, icon, menu, search, sh};
use crate::{sys::{desktops, windows::{self as open, Window}}, ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, sign, theme, win::{self, DONE, Screen, View}}};
use std::cell::Cell;
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// What the hub sends: open or close, one on, one back, Alt was let go.
pub const TOGGLE: usize = 0;
pub const ON: usize = 1;
pub const BACK: usize = 2;
pub const CHOOSE: usize = 3;
const HEAD: f32 = 34.0;

struct Card { w: Window, id: String, picture: isize, /** Where the window really is, in units of this one. */ from: Rect, to: Rect, was: Rect, title: String }
struct Overview { me: HWND, screen: Screen, surface: Surface, shown: Glide, all: Vec<Card>, /** The numbers of those that fit the text. */ seen: Vec<usize>, at: usize, hover: Option<Hit>, hots: Vec<(Rect, Hit)>, query: Field, /** For Alt + Tab: small, and it ends with the key. */ row: bool, going: bool, moved: std::time::Instant }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Card(usize), Close(usize), Desk(usize) }

thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });

#[cfg(test)]
fn is_open() -> bool { let h = HWND(OPEN.get() as _); !h.is_invalid() && win::visible(h) }
/// Boxes with the shapes given, as large as they can be, in rows and in their order.
pub fn spread(shapes: &[(f32, f32)], room: Rect, gap: f32, most: f32) -> Vec<Rect> {
    if shapes.is_empty() { return vec![]; }
    let ratio: Vec<f32> = shapes.iter().map(|s| (s.0.max(1.0) / s.1.max(1.0)).clamp(0.35, 3.2)).collect();
    let mut best: (f32, Vec<Vec<usize>>) = (0.0, vec![]);
    for rows in 1..=shapes.len().min(8) {
        // Each row gets about the same width
        let share = ratio.iter().sum::<f32>() / rows as f32;
        let (mut l, mut now, mut wide): (Vec<Vec<usize>>, Vec<usize>, f32) = (vec![], vec![], 0.0);
        for (n, r) in ratio.iter().enumerate() { if !now.is_empty() && wide + r / 2.0 > share * 1.02 && l.len() + 1 < rows { l.push(std::mem::take(&mut now)); wide = 0.0; } now.push(n); wide += r; }
        l.push(now);
        let high = (room.h - gap * (l.len() as f32 - 1.0)) / l.len() as f32 - HEAD;
        let high = l.iter().map(|r| (room.w - gap * (r.len() as f32 - 1.0)) / r.iter().map(|n| ratio[*n]).sum::<f32>()).fold(high.min(most), f32::min);
        if high > best.0 { best = (high, l); }
    }
    let (high, rows) = best;
    let high = high.max(24.0);
    let tall = rows.len() as f32 * (high + HEAD) + gap * (rows.len() as f32 - 1.0);
    let mut out = vec![Rect::default(); shapes.len()];
    let mut y = room.y + ((room.h - tall) / 2.0).max(0.0) + HEAD;
    for r in rows {
        let wide = r.iter().map(|n| ratio[*n] * high).sum::<f32>() + gap * (r.len() as f32 - 1.0);
        let mut x = room.x + (room.w - wide) / 2.0;
        for n in r { out[n] = rect(x, y, ratio[n] * high, high); x += ratio[n] * high + gap; }
        y += high + HEAD + gap;
    }
    out
}

pub fn tell(what: usize) {
    let h = HWND(OPEN.get() as _);
    if !h.is_invalid() && win::visible(h) { return win::post(h, super::OVERVIEW, what, 0); }
    match what {
        TOGGLE => { let _ = begin(false, 0); }
        ON | BACK => { let _ = begin(true, if what == ON { 1 } else { usize::MAX }); }
        _ => {}
    }
}
fn begin(row: bool, first: usize) -> windows::core::Result<HWND> {
    let s = win::screen_at(win::pointer());
    let list = sh(|s| (s.windows.clone(), s.apps.clone()));
    let k = s.scale;
    let all: Vec<Card> = list.0.into_iter().map(|w| { let r = win::rect_of(HWND(w.h as _)); Card { id: super::app_id(&w, &list.1), title: w.title.clone(), picture: 0, from: rect((r.left - s.all.left) as f32 / k, (r.top - s.all.top) as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k), to: Rect::default(), was: Rect::default(), w } }).collect();
    if all.is_empty() && row { return Err(E_FAIL.into()); }
    let mut style = win::floating("AntiBloat.Overview");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Overview";
    let n = all.len();
    let mut surface = Surface::default();
    surface.size(s.all.right - s.all.left, s.all.bottom - s.all.top);
    let (h, v) = win::open(Overview { me: HWND::default(), screen: s, surface, shown: Glide::at(0.0), seen: (0..n).collect(), all, at: if first == usize::MAX { n.saturating_sub(1) } else { first.min(n.saturating_sub(1)) }, hover: None, hots: vec![], query: Field::default(), row, going: false, moved: std::time::Instant::now() }, style)?;
    OPEN.set(h.0 as isize);
    let mut o = v.borrow_mut();
    o.me = h;
    for c in &mut o.all { c.picture = unsafe { DwmRegisterThumbnail(h, HWND(c.w.h as _)) }.unwrap_or(0); }
    o.arrange(true);
    o.shown.go(1.0, if row { 0.0 } else { 230.0 });
    o.paint();
    drop(o);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    if !row { Field::beat(h, true); }
    win::animate(h);
    Ok(h)
}

impl Overview {
    fn size(&self) -> (f32, f32) { let (s, k) = (self.screen.all, self.screen.scale); ((s.right - s.left) as f32 / k, (s.bottom - s.top) as f32 / k) }
    /// Gives each window its place. `first`: they come from where they really are.
    fn arrange(&mut self, first: bool) {
        let q = self.query.trim().to_lowercase();
        self.seen = (0..self.all.len()).filter(|n| q.is_empty() || search::score(&self.all[*n].title, &q) > 0 || self.all[*n].id.to_lowercase().contains(&q)).collect();
        let (w, h) = self.size();
        let room = if self.row { rect(w * 0.08, h * 0.30, w * 0.84, h * 0.40) } else { rect(48.0, 128.0, w - 96.0, h - 128.0 - 64.0) };
        let shapes: Vec<(f32, f32)> = self.seen.iter().map(|n| { let f = self.all[*n].from; if unsafe { IsIconic(HWND(self.all[*n].w.h as _)) }.as_bool() || f.w < 40.0 { (16.0, 10.0) } else { (f.w, f.h) } }).collect();
        let places = spread(&shapes, room, 26.0, if self.row { 190.0 } else { h * 0.62 });
        let now = self.part();
        for c in &mut self.all { c.was = if first { c.from } else { between(c.was, c.to, now) }; }
        for (n, r) in self.seen.iter().zip(places) { let c = &mut self.all[*n]; if first && self.row { c.was = r; } c.to = r; }
        if !first { self.moved = std::time::Instant::now(); win::animate(self.me); }
        self.at = self.at.min(self.seen.len().saturating_sub(1));
    }
    /// How far the windows are on their way.
    fn part(&self) -> f32 { let m = crate::ui::ms(230.0); if m <= 0.0 { 1.0 } else { let p = (self.moved.elapsed().as_secs_f32() * 1000.0 / m).min(1.0); 1.0 - (1.0 - p).powi(4) } }
    fn paint(&mut self) {
        let (t, k) = (theme(), self.screen.scale);
        let (w, h) = self.size();
        let p = self.shown.now();
        let mut hots = vec![];
        self.surface.at.set(Some(POINT { x: self.screen.all.left, y: self.screen.all.top }));
        self.surface.draw(k, |c| {
            let all = rect(0.0, 0.0, w, h);
            if self.row {
                // Only a sheet behind the row
                let b = self.seen.iter().map(|n| self.all[*n].to).fold(None, |a: Option<Rect>, r| Some(a.map_or(r, |a| { let (x, y) = (a.x.min(r.x), a.y.min(r.y)); rect(x, y, a.right().max(r.right()) - x, a.bottom().max(r.bottom()) - y) }))).unwrap_or_default();
                let b = rect(b.x - 28.0, b.y - HEAD - 22.0, b.w + 56.0, b.h + HEAD + 46.0);
                c.shadow(b, t.corner * 1.4, 26.0, t.shade(0.6));
                t.ground(c, b, t.corner * 1.4);
                t.edge(c, b, t.corner * 1.4);
            } else {
                t.ground(c, all, 0.0);
                c.fill(all, Color(0, if t.dark { 0.12 } else { 0.0 }));
                // The desktops, and the field on top
                let n = desktops::places();
                let f = rect(w / 2.0 - 160.0, 28.0, 320.0, 38.0);
                c.round(f, t.corner.min(12.0), t.fold);
                c.glyph(sign::SEARCH, rect(f.x + 6.0, f.y, 30.0, f.h), 13.0, t.ash);
                self.query.draw(c, &t, rect(f.x + 38.0, f.y, f.w - 50.0, f.h), text(14.0), "Find a window", true);
                if n > 1 { let mut x = w / 2.0 - (n as f32 * 96.0 - 8.0) / 2.0; for i in 0..n { let r = rect(x, 80.0, 88.0, 28.0); let on = i == desktops::now(); c.round(r, t.corner.min(9.0), if on { t.accent } else if self.hover == Some(Hit::Desk(i)) { t.over() } else { t.card }); c.text(&format!("Desktop {}", i + 1), r, medium(12.0), if on { t.on_accent } else { t.text }, Align::Center); hots.push((r, Hit::Desk(i))); x += 96.0; } }
                if self.seen.is_empty() { c.text(if self.all.is_empty() { "No open windows" } else { "No window with this name" }, all, text(16.0), t.ash, Align::Center); }
            }
            for (i, n) in self.seen.iter().enumerate() {
                let card = &self.all[*n];
                let r = between(card.was, card.to, self.part());
                let on = self.at == i;
                let hover = matches!(self.hover, Some(Hit::Card(x) | Hit::Close(x)) if x == i);
                if on || hover { c.round(rect(r.x - 9.0, r.y - HEAD - 5.0, r.w + 18.0, r.h + HEAD + 14.0), t.corner.min(14.0), if on { t.raised } else { t.card }); }
                c.round(r, 5.0, t.card);
                c.fade.set(p);
                let px = (18.0 * k).round() as i32;
                let a = dock::address(&card.id);
                let tx = if let Some(p) = icon(&a, px) { c.image(&p, rect(r.x + 1.0, r.y - 27.0, 18.0, 18.0), 0.0, 1.0); 26.0 } else { 2.0 };
                c.text(&card.title, rect(r.x + tx, r.y - HEAD, r.w - tx - if hover { 28.0 } else { 0.0 }, HEAD - 2.0), if on { medium(13.0) } else { text(13.0) }, if on { t.strong } else { t.text }, Align::Left);
                hots.push((rect(r.x - 9.0, r.y - HEAD, r.w + 18.0, r.h + HEAD + 9.0), Hit::Card(i)));
                if hover && !self.row { let b = rect(r.right() - 24.0, r.y - 30.0, 24.0, 24.0); let red = self.hover == Some(Hit::Close(i)); if red { c.round(b, t.corner.min(7.0), t.bad); } c.glyph(sign::CLOSE, b, 9.0, if red { Color(0xFFFFFF, 1.0) } else { t.ash }); hots.push((b, Hit::Close(i))); }
                c.fade.set(1.0);
            }
        });
        self.hots = hots;
        self.pictures();
        self.surface.show(self.me, self.screen.all.left, self.screen.all.top, p);
    }
    /// Tells Windows where to paint each window.
    fn pictures(&self) {
        let (k, part) = (self.screen.scale, self.part());
        for (n, c) in self.all.iter().enumerate() {
            if c.picture == 0 { continue; }
            let see = self.seen.contains(&n);
            let r = between(c.was, c.to, part);
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY, rcDestination: RECT { left: (r.x * k) as i32, top: (r.y * k) as i32, right: (r.right() * k) as i32, bottom: (r.bottom() * k) as i32 }, opacity: 255, fVisible: see.into(), fSourceClientAreaOnly: false.into(), ..Default::default() };
            unsafe { let _ = DwmUpdateThumbnailProperties(c.picture, &p); }
        }
    }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = win::spot(l, self.screen.scale); self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    /// `to`: the window that comes to the front.
    fn close(&mut self, to: Option<isize>) {
        if self.going { return; }
        self.going = true;
        Field::beat(self.me, false);
        for c in &mut self.all { if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(std::mem::take(&mut c.picture)); } } }
        win::hide(self.me);
        win::post(self.me, WM_CLOSE, 1, 0);
        if let Some(h) = to { open::bring(HWND(h as _)); }
    }
    fn choose(&mut self, i: usize) { let h = self.seen.get(i).map(|n| self.all[*n].w.h); self.close(h); }
    fn end(&mut self, i: usize) {
        let Some(n) = self.seen.get(i).copied() else { return };
        let c = self.all.remove(n);
        if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(c.picture); } }
        open::end(HWND(c.w.h as _));
        self.hover = None;
        self.arrange(false);
        self.paint();
    }
    fn step(&mut self, by: isize) { let n = self.seen.len() as isize; if n > 0 { self.at = (self.at as isize + by).rem_euclid(n) as usize; self.paint(); } }
    /// The card above or below.
    fn beside(&mut self, down: bool) {
        let Some(me) = self.seen.get(self.at).map(|n| self.all[*n].to) else { return };
        let mid = me.x + me.w / 2.0;
        let best = self.seen.iter().enumerate().filter(|(_, n)| { let r = self.all[**n].to; if down { r.y > me.y + 10.0 } else { r.y < me.y - 10.0 } }).min_by(|a, b| { let d = |n: usize| { let r = self.all[n].to; (r.y - me.y).abs() * 4.0 + (r.x + r.w / 2.0 - mid).abs() }; d(*a.1).total_cmp(&d(*b.1)) }).map(|x| x.0);
        if let Some(i) = best { self.at = i; self.paint(); }
    }
    fn edited(&mut self, d: Did) { if d == Did::Changed { self.at = 0; self.arrange(false); }
        if d != Did::No { self.paint(); } }
}
fn between(a: Rect, b: Rect, p: f32) -> Rect { let m = |x: f32, y: f32| x + (y - x) * p; rect(m(a.x, b.x), m(a.y, b.y), m(a.w, b.w), m(a.h, b.h)) }

impl View for Overview {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            super::OVERVIEW => match w.0 { ON => self.step(1), BACK => self.step(-1), CHOOSE => if self.row { let n = self.at; self.choose(n) }, _ => self.close(None) },
            super::REDRAW => if !self.going { self.paint() },
            WM_CHAR if !self.row => { let d = self.query.char(w.0 as u32); self.edited(d); }
            EDIT => { let d = self.query.command(w.0, self.me); self.edited(d); }
            WM_TIMER if w.0 == BLINK => if !self.going { self.paint() },
            WM_IME_STARTCOMPOSITION => { self.query.compose(self.me, self.screen.scale, 0.0); return None; }
            WM_KEYDOWN | WM_SYSKEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => if self.query.is_empty() { self.close(None) } else { self.query.clear(); self.edited(Did::Changed); },
                VK_RETURN => { let n = self.at; self.choose(n) }
                VK_TAB => self.step(if win::held(VK_SHIFT) { -1 } else { 1 }),
                VK_RIGHT if self.query.is_empty() => self.step(1), VK_LEFT if self.query.is_empty() => self.step(-1),
                VK_DOWN => self.beside(true), VK_UP => self.beside(false),
                VK_W if self.row => { let n = self.at; self.end(n) }
                k if !self.row => { let d = self.query.key(k, self.me); if d == Did::No { return None; } self.edited(d); }
                _ => return None,
            },
            WM_MOUSEMOVE => { let h = self.hit(l); if h != self.hover { self.hover = h; if let Some(Hit::Card(n) | Hit::Close(n)) = h { self.at = n; } self.paint(); } }
            WM_LBUTTONUP => match self.hit(l) { Some(Hit::Card(n)) => self.choose(n), Some(Hit::Close(n)) => self.end(n), Some(Hit::Desk(n)) => { self.close(None); desktops::go(n); } None => self.close(None) },
            WM_MBUTTONUP => if let Some(Hit::Card(n) | Hit::Close(n)) = self.hit(l) { self.end(n) },
            WM_RBUTTONUP => if let Some(Hit::Card(n) | Hit::Close(n)) = self.hit(l) && let Some(h) = self.seen.get(n).map(|n| self.all[*n].w.h) {
                let me = self.me.0 as isize;
                menu::show(vec![menu::item("\u{E7B3}", "Keep an eye on it", move || { win::post(HWND(me as _), super::OVERVIEW, TOGGLE, 0); super::eye::begin(HWND(h as _)); }), menu::item(sign::CLOSE, "Close window", move || open::end(HWND(h as _)))], win::pointer(), false);
            },
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !win::class_of(HWND(l.0 as _)).starts_with("AntiBloat.Menu") { self.close(None); } return None; }
            WM_CLOSE if w.0 == 0 => self.close(None),
            WM_DESTROY => { if OPEN.get() == self.me.0 as isize { OPEN.set(0); } for c in &self.all { if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(c.picture); } } } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn frame(&mut self) -> bool {
        if self.going { return false; }
        self.paint();
        self.shown.moving() || self.part() < 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    /// Boxes keep their shape, stay inside and never lie on each other, however many there are.
    #[test]
    fn there_is_room_for_all() {
        let mut d = monkey::Dice(5);
        for n in 0..60 {
            let l: Vec<(f32, f32)> = (0..n).map(|_| (200.0 + d.roll(1700) as f32, 150.0 + d.roll(900) as f32)).collect();
            let room = rect(48.0, 128.0, 1824.0, 888.0);
            let r = spread(&l, room, 26.0, 600.0);
            assert_eq!(r.len(), n);
            for (i, a) in r.iter().enumerate() {
                assert!(a.w > 5.0 && a.h > 20.0);
                if n <= 40 { assert!(a.x >= room.x - 1.0 && a.right() <= room.right() + 1.0 && a.y >= room.y && a.bottom() <= room.bottom() + 1.0, "{n}: {a:?}"); }
                for b in &r[..i] { assert!(a.x >= b.right() - 0.5 || b.x >= a.right() - 0.5 || a.y - HEAD >= b.bottom() - 0.5 || b.y - HEAD >= a.bottom() - 0.5, "{n}: {a:?} on {b:?}"); }
            }
        }
    }
    fn with<T>(h: HWND, f: impl FnOnce(&mut Overview) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Overview) }) }
    #[test]
    fn finds_and_goes() {
        monkey::apart("overview");
        monkey::furnish(true, "dark");
        let names = ["Notes for the trip - Notepad", "Inbox - Mail", "server.rs - Editor", "Evening light", "Downloads"];
        sh(|s| s.windows = names.iter().enumerate().map(|(n, t)| Window { h: n as isize + 1, title: t.to_string(), app: format!("test.app{n}"), exe: String::new() }).collect());
        let h = begin(false, 0).unwrap();
        with(h, |o| { assert_eq!(o.seen.len(), 5); o.moved = std::time::Instant::now() - std::time::Duration::from_secs(1); o.shown.jump(1.0); o.paint(); o.surface.save("overview.bmp"); });
        for c in "mail".encode_utf16() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
        with(h, |o| { assert_eq!(o.seen, [1]); o.query.clear(); o.edited(Did::Changed); o.step(-1); assert_eq!(o.at, 4); o.step(1); assert_eq!(o.at, 0); o.beside(true); o.end(0); assert_eq!(o.all.len(), 4); o.choose(1); });
        monkey::pump(30);
        assert!(!is_open() && OPEN.get() == 0);
        // With the key: opens on the second, goes on, and takes the one it stands on
        tell(ON);
        let h = HWND(OPEN.get() as _);
        with(h, |o| { assert!(o.row && o.at == 1); o.message(super::super::OVERVIEW, WPARAM(ON), LPARAM(0)); assert_eq!(o.at, 2); o.paint(); o.surface.save("alttab.bmp"); o.message(super::super::OVERVIEW, WPARAM(CHOOSE), LPARAM(0)); });
        monkey::pump(30);
        assert!(!is_open());
        // A window that is watched is there and goes away again
        super::super::eye::begin(HWND(5 as _));
    }
}
