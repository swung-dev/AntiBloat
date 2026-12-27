//! Live pictures of the windows of one app, above its icon. Windows itself paints them, so they cost this program nothing.
use super::sh;
use crate::{sys::windows as open, ui::{Glide, draw::*, sign, theme, win::{self, DONE, View}}};
use std::rc::Rc;
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

struct Card { h: isize, title: String, /** Its own name, if it is the only window. Of several, only the titles tell them apart. */ app: String, picture: isize, at: Rect, inside: Rect }
struct Preview { me: HWND, cards: Vec<Card>, icon: Option<Rc<Image>>, surface: Surface, scale: f32, shown: Glide, open: bool, x: i32, y: i32, w: f32, h: f32, hover: Option<(usize, bool)> }
const ROOM: f32 = 18.0;
const WIDE: f32 = 212.0;
const HEAD: f32 = 30.0;

thread_local! {
    static NOW: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static WHOSE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
fn now() -> HWND { HWND(NOW.get() as _) }
/// Something is shown and the pointer is on it.
pub fn busy() -> bool { let h = now(); !h.is_invalid() && win::visible(h) && unsafe { WindowFromPoint(win::pointer()) } == h }
pub fn is_open() -> bool { let h = now(); !h.is_invalid() && win::visible(h) }
pub fn close() { win::post(now(), WM_CLOSE, 0, 0); }

/// `at`: the middle of the lower edge, in real pixels.
pub fn show(id: &str, name: &str, windows: &[isize], icon: Option<Rc<Image>>, at: POINT) {
    let s = win::screen_at(at);
    // As many as fit next to each other
    let most = (((s.all.right - s.all.left) as f32 / s.scale - 60.0) / (WIDE + 8.0)) as usize;
    let mut cards = vec![];
    let mut tall = 0.0f32;
    for (i, h) in windows.iter().take(most.max(1)).enumerate() {
        let r = win::rect_of(HWND(*h as _));
        let (w, hh) = ((r.right - r.left).max(1) as f32, (r.bottom - r.top).max(1) as f32);
        // A minimised window says nothing about its shape
        let ratio = if unsafe { IsIconic(HWND(*h as _)).as_bool() } { 0.6 } else { (hh / w).clamp(0.3, 0.75) };
        let x = ROOM + 8.0 + i as f32 * (WIDE + 8.0);
        let ph = (WIDE - 16.0) * ratio;
        tall = tall.max(ph);
        cards.push(Card { h: *h, title: win::title_of(HWND(*h as _)), app: if windows.len() == 1 { name.to_string() } else { String::new() }, picture: 0, at: rect(x, ROOM + 8.0, WIDE, 0.0), inside: rect(x + 8.0, ROOM + 8.0 + HEAD, WIDE - 16.0, ph) });
    }
    for c in &mut cards { c.at.h = HEAD + tall + 8.0; c.inside.y += (tall - c.inside.h) / 2.0; }
    let (w, h) = (cards.len() as f32 * (WIDE + 8.0) + 8.0 + 2.0 * ROOM, HEAD + tall + 24.0 + 2.0 * ROOM);
    let old = now();
    if !old.is_invalid() && win::visible(old) { win::close(old); }
    let mut surface = Surface::default();
    surface.size((w * s.scale) as i32, (h * s.scale) as i32);
    let edge = (ROOM * s.scale) as i32;
    let x = (at.x - surface.w / 2).clamp(s.all.left - edge + 8, (s.all.right - surface.w + edge - 8).max(s.all.left - edge + 8));
    let y = at.y - surface.h + edge;
    let b = super::menu::take_beside();
    let (x, y) = if b == 0 { (x, y) } else { (if b > 0 { at.x - edge } else { at.x - surface.w + edge }, (at.y - surface.h / 2).clamp(s.all.top - edge + 8, (s.all.bottom - surface.h + edge - 8).max(s.all.top))) };
    let instant = !old.is_invalid();
    let Ok((me, v)) = win::open(Preview { me: HWND::default(), cards, icon, surface, scale: s.scale, shown: Glide::at(if instant { 1.0 } else { 0.0 }), open: true, x, y, w, h, hover: None }, win::floating("AntiBloat.Preview")) else { return };
    let mut p = v.borrow_mut();
    p.me = me;
    NOW.set(me.0 as isize);
    WHOSE.with(|w| *w.borrow_mut() = id.into());
    p.shown.go(1.0, 160.0);
    p.paint();
    unsafe { let _ = ShowWindow(me, SW_SHOWNA); }
    p.pictures();
    win::animate(me);
}
/// What a title says besides the name of the program: "Friends - Discord" of Discord Canary is "Friends".
fn other<'a>(title: &'a str, app: &str) -> &'a str {
    if title == app { return ""; }
    match title.rsplit_once(" - ") { Some((rest, last)) if !last.is_empty() && (app.starts_with(last) || last.starts_with(app)) => rest, _ => title }
}
pub fn shows(id: &str) -> bool { is_open() && WHOSE.with(|w| *w.borrow() == id) }

impl Preview {
    fn paint(&self) {
        let t = theme();
        self.surface.at.set(Some(POINT { x: self.x, y: self.y }));
        self.surface.draw(self.scale, |c| {
            let all = rect(ROOM, ROOM, self.w - 2.0 * ROOM, self.h - 2.0 * ROOM);
            c.shadow(all, t.corner, 12.0, t.shade(0.35));
            t.ground(c, all, t.corner);
            t.edge(c, all, t.corner);
            for (n, k) in self.cards.iter().enumerate() {
                let on = self.hover.is_some_and(|h| h.0 == n);
                if on { c.round(k.at, t.corner.min(10.0), t.fold); }
                if let Some(i) = &self.icon { c.image(i, rect(k.at.x + 9.0, k.at.y + 8.0, 15.0, 15.0), 0.0, 1.0); }
                let r = rect(k.at.x + 31.0, k.at.y, k.at.w - if on { 62.0 } else { 40.0 }, HEAD);
                let more = other(&k.title, &k.app);
                if k.app.is_empty() { c.text(&k.title, r, text(12.0), t.text, Align::Left); } else { c.text(&k.app, r, medium(12.0), t.strong, Align::Left); }
                let w = width(&k.app, medium(12.0)) + 8.0;
                if !k.app.is_empty() && !more.is_empty() && r.w > w + 24.0 { c.text(more, rect(r.x + w, r.y, r.w - w, r.h), text(12.0), t.ash, Align::Left); }
                if on { let b = rect(k.at.right() - 28.0, k.at.y + 3.0, 24.0, 24.0); if self.hover == Some((n, true)) { c.round(b, t.corner.min(7.0), t.bad); } c.glyph(sign::CLOSE, b, 9.0, if self.hover == Some((n, true)) { Color(0xFFFFFF, 1.0) } else { t.ash }); }
                c.round(k.inside, 4.0, t.card);
            }
        });
        self.put();
    }
    fn put(&self) { let p = self.shown.now(); self.surface.show(self.me, self.x, self.y + ((1.0 - p) * 10.0 * self.scale) as i32, p); }
    /// Asks Windows to paint the windows into the boxes.
    fn pictures(&mut self) {
        let k = self.scale;
        for c in &mut self.cards {
            let Ok(id) = (unsafe { DwmRegisterThumbnail(self.me, HWND(c.h as _)) }) else { continue };
            c.picture = id;
            let r = RECT { left: (c.inside.x * k) as i32, top: (c.inside.y * k) as i32, right: (c.inside.right() * k) as i32, bottom: (c.inside.bottom() * k) as i32 };
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY, rcDestination: r, opacity: 255, fVisible: true.into(), fSourceClientAreaOnly: false.into(), ..Default::default() };
            unsafe { let _ = DwmUpdateThumbnailProperties(id, &p); }
        }
    }
    fn at(&self, l: LPARAM) -> Option<(usize, bool)> { let p = win::spot(l, self.scale); self.cards.iter().position(|c| c.at.has(p)).map(|n| (n, rect(self.cards[n].at.right() - 28.0, self.cards[n].at.y + 3.0, 24.0, 24.0).has(p))) }
}
impl View for Preview {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => { let h = self.at(l); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); win::post(sh(|s| s.dock), super::SHOW, 0, 0); }
            WM_LBUTTONUP | WM_MBUTTONUP => if let Some((n, x)) = self.at(l) {
                let h = HWND(self.cards[n].h as _);
                if x || m == WM_MBUTTONUP {
                    open::end(h);
                    let c = self.cards.remove(n);
                    if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(c.picture); } }
                    win::post(self.me, WM_CLOSE, 0, 0);
                } else { win::post(self.me, WM_CLOSE, 0, 0); if unsafe { IsIconic(h).as_bool() } { unsafe { let _ = ShowWindowAsync(h, SW_RESTORE); } } win::focus(h); }
            },
            // Fades out first. The pictures go at once: Windows does not fade them with the rest
            WM_CLOSE if self.open => { self.open = false; for c in &mut self.cards { if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(std::mem::take(&mut c.picture)); } } } self.shown.go(0.0, 110.0); win::animate(self.me); }
            WM_DESTROY => { if NOW.get() == self.me.0 as isize { NOW.set(0); } for c in &self.cards { if c.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(c.picture); } } } return None; }
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => win::post(self.me, WM_CLOSE, 0, 0),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.at(l).is_some()) }
    fn frame(&mut self) -> bool {
        self.put();
        if !self.open && !self.shown.moving() { win::hide(self.me); win::post(self.me, WM_CLOSE, 0, 0); return false; }
        self.shown.moving()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles_without_the_program() {
        assert_eq!(super::other("Friends - Discord", "Discord Canary"), "Friends");
        assert_eq!(super::other("New tab - Brave", "Brave"), "New tab");
        assert_eq!(super::other("NF - Lie", "Spotify"), "NF - Lie");
        assert_eq!(super::other("Settings", "Settings"), "");
    }
}
