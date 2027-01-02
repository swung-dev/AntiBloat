//! What comes after a picture was taken: a card in the corner, and the seconds before one is taken later.
use super::{edit, save, straight};
use crate::{config::cfg, files::ops, shell::{self, postcard}, sys::media::Pixels, ui::{Glide, draw::*, sign, theme, win::{self, DONE, View}}, waiting};
use std::path::PathBuf;
use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::w};

/// A picture of the screen, and what became of it
pub struct Shot { pub p: Pixels, pub kept: Option<PathBuf>, pub says: &'static str, pub good: bool, /** Windows blocked the folder. It is kept until Hyper is allowed */ pub waits: bool, pub screen: win::Screen }
/// Another program may have the clipboard open just now, one that keeps a history of it for example
pub fn copy(me: HWND, p: &Pixels) -> bool { (0..8).any(|n| { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(40)); } postcard::to_clipboard(me, p) }) }
/// Copies and saves
pub fn keep(me: HWND, p: Pixels, screen: win::Screen) -> Shot {
    let out = straight(Pixels { w: p.w, h: p.h, data: p.data.clone() });
    let copied = copy(me, &out);
    let saved = cfg().on("shot_save").then(|| save(&out, None));
    let (says, good) = match (&saved, copied) {
        (Some(Ok(_)), true) => ("Copied and saved", true),
        (Some(Ok(_)), false) => ("Saved, not copied", true),
        (None, true) => ("Copied", true),
        (Some(Err(true)), true) => ("Copied, not saved yet", false),
        (Some(Err(true)), false) => ("Not saved yet", false),
        (Some(Err(false)), true) => ("Copied, not saved", false),
        _ => ("Neither copied nor saved", false),
    };
    Shot { p, waits: saved == Some(Err(true)), kept: saved.and_then(|s| s.ok()), says, good, screen }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Edit, Folder, Bin, Close, Allow }
/// For the shadow, the card, and its line with text and buttons
const ROOM: f32 = 18.0;
const WIDE: f32 = 300.0;
const FOOT: f32 = 46.0;
struct Card { me: HWND, shot: Shot, /** Its pixels */ own: Image, surface: Surface, tall: f32, x: i32, y: i32, shown: Glide, hover: Option<Hit>, over: bool, goes: bool, hots: Vec<(Rect, Hit)>, /** Where the button went down on the picture */ press: Option<(f32, f32)> }
const CLASS: &str = "Hyper.Shot";
/// The picture is pulled out of the card, into another program. Outside of the view, because it blocks.
const DRAG: u32 = win::APP + 120;

fn made(mut shot: Shot) -> Card {
    let (s, k) = (shot.screen, shot.screen.scale);
    let tall = ((WIDE - 24.0) * shot.p.h as f32 / shot.p.w as f32).clamp(64.0, 172.0);
    let mut surface = Surface::default();
    surface.size(((WIDE + 2.0 * ROOM) * k) as i32, ((12.0 + tall + FOOT + 2.0 * ROOM) * k) as i32);
    // Above the corner of the dock with network and sound
    let c = cfg();
    let low = if c.on("dock") && c.linux() && c.on("dock_corner") { 56.0 } else { 0.0 };
    let (x, y) = (s.work.right - surface.w, s.work.bottom - surface.h - (low * k) as i32);
    Card { me: HWND::default(), own: Image::new(shot.p.w, shot.p.h, std::mem::take(&mut shot.p.data)), shot, surface, tall, x, y, shown: Glide::at(0.0), hover: None, over: false, goes: false, hots: vec![], press: None }
}
/// Blocks until the card and the editor are closed
pub fn show(shot: Shot) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // One card at a time
    if let Ok(h) = unsafe { FindWindowW(w!("Hyper.Shot"), None) } { win::post(h, WM_CLOSE, 0, 0); }
    let long = if shot.good { 6000 } else { 12_000 };
    let Ok((h, v)) = win::open(made(shot), win::floating(CLASS)) else { return };
    {
        let mut v = v.borrow_mut();
        v.me = h;
        v.shown.go(1.0, 260.0);
        v.paint();
    }
    // The next picture is without the card
    unsafe { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); let _ = ShowWindow(h, SW_SHOWNA); }
    win::animate(h);
    win::timer(h, 1, long);
    let card = std::rc::Rc::downgrade(&v);
    drop(v);
    win::run(|m| {
        if m.message != DRAG { return false; }
        let Some(c) = card.upgrade() else { return true };
        // It stays until the picture has arrived
        let f = { let mut c = c.borrow_mut(); c.over = true; win::stop(m.hwnd, 1); c.shot.kept.clone() };
        if let Some(f) = f.filter(|f| f.exists()) { ops::drag(m.hwnd, &[f]); }
        c.borrow_mut().over = false;
        win::timer(m.hwnd, 1, 2500);
        true
    });
}
impl Card {
    fn paint(&mut self) {
        let t = theme();
        let mut hots = vec![];
        self.surface.draw(self.shot.screen.scale, |c| {
            let all = rect(ROOM, ROOM, WIDE, 12.0 + self.tall + FOOT);
            let round = t.corner.min(14.0);
            c.shadow(all, round, 14.0, t.shade(0.5));
            c.round(all, round, t.back.a(1.0 / t.back.1.max(0.01)));
            c.edge(all, round, t.line, 1.0);
            let place = rect(all.x + 12.0, all.y + 12.0, WIDE - 24.0, self.tall);
            let k = (place.w / self.own.w as f32).min(place.h / self.own.h as f32);
            let (w, h) = (self.own.w as f32 * k, self.own.h as f32 * k);
            c.round(place, round.min(8.0), t.card);
            c.image(&self.own, rect(place.x + (place.w - w) / 2.0, place.y + (place.h - h) / 2.0, w, h), 6.0, 1.0);
            hots.push((place, Hit::Edit));
            let y = place.bottom() + 5.0;
            let ink = if self.shot.good { t.strong } else { t.warn };
            if self.shot.waits {
                c.text(self.shot.says, rect(all.x + 14.0, y, WIDE - 156.0, 19.0), medium(12.5), ink, Align::Left);
                c.text("Windows blocks the folder", rect(all.x + 14.0, y + 18.0, WIDE - 156.0, 17.0), text(11.5), t.ash, Align::Left);
                let r = rect(all.right() - 140.0, y + 3.0, 96.0, 30.0);
                c.round(r, t.corner.min(9.0), t.accent.a(if self.hover == Some(Hit::Allow) { 0.88 } else { 1.0 }));
                c.text(waiting::ALLOW, r, medium(12.5), t.on_accent, Align::Center);
                hots.push((r, Hit::Allow));
            } else { c.text(self.shot.says, rect(all.x + 14.0, y, WIDE - 130.0, 36.0), medium(12.5), ink, Align::Left); }
            let mut x = all.right() - 8.0;
            for (id, s) in [(Hit::Bin, sign::BIN), (Hit::Folder, sign::FOLDER), (Hit::Edit, "\u{E70F}")] {
                if id != Hit::Edit && self.shot.kept.is_none() { continue; }
                x -= 34.0;
                let r = rect(x, y + 1.0, 34.0, 34.0);
                let over = self.hover == Some(id);
                if over { c.round(r.inset(1.0), 8.0, t.over()); }
                c.glyph(s, r, 14.0 * t.give(over), if over && id == Hit::Bin { t.bad } else { t.strong });
                hots.push((r, id));
            }
            if self.over {
                let r = rect(place.right() - 30.0, place.y + 6.0, 24.0, 24.0);
                c.round(r, 12.0, Color(0, if self.hover == Some(Hit::Close) { 0.85 } else { 0.6 }));
                c.glyph(sign::CLOSE, r, 9.0, Color(0xFFFFFF, 1.0));
                hots.insert(0, (r, Hit::Close));
            }
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) { let v = self.shown.now(); self.surface.show(self.me, self.x + ((1.0 - v) * 26.0 * self.shot.screen.scale) as i32, self.y, v); }
    fn go(&mut self) { self.goes = true; self.shown.go(0.0, 150.0); win::animate(self.me); }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Edit => { let s = &self.shot; edit::open(Pixels { w: s.p.w, h: s.p.h, data: self.own.data.clone() }, s.kept.clone(), s.screen); return win::post(self.me, WM_CLOSE, 1, 0); }
            Hit::Folder => if let Some(f) = &self.shot.kept { shell::show_in_folder(&f.display().to_string()); },
            Hit::Bin => if let Some(f) = self.shot.kept.take() && (ops::run(&ops::Job::Delete(vec![f.clone()], false), self.me).error.is_some() || f.exists()) { (self.shot.kept, self.shot.says, self.shot.good) = (Some(f), "Not deleted", false); return self.paint(); },
            Hit::Allow => waiting::ask(),
            Hit::Close => {}
        }
        self.go();
    }
}
impl View for Card {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let hit = |v: &Card| { let at = win::spot(l, v.shot.screen.scale); v.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) };
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_LBUTTONDOWN => self.press = (hit(self) == Some(Hit::Edit) && self.shot.kept.is_some()).then(|| win::spot(l, self.shot.screen.scale)),
            WM_MOUSEMOVE if win::pressed() && self.press.is_some_and(|p| { let q = win::spot(l, self.shot.screen.scale); (p.0 - q.0).hypot(p.1 - q.1) > 5.0 }) => { self.press = None; win::post(self.me, DRAG, 0, 0); }
            WM_MOUSEMOVE => { let h = hit(self); if h != self.hover || !self.over { (self.hover, self.over) = (h, true); self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { (self.hover, self.over) = (None, false); self.paint(); win::timer(self.me, 1, 2500); }
            WM_LBUTTONUP => if let Some(h) = hit(self).filter(|_| !self.goes) { self.act(h); },
            WM_RBUTTONUP => self.go(),
            // Stays while somebody looks at it
            WM_TIMER => { win::stop(self.me, 1); if !self.over && !self.goes { self.go(); } }
            // w 1: the editor lives on in this process
            WM_CLOSE => { if w.0 == 0 && !crate::DRY { unsafe { PostQuitMessage(0) }; } win::close(self.me); }
            _ => return None,
        }
        DONE
    }
    fn frame(&mut self) -> bool { self.put(); let more = self.shown.moving(); if !more && self.goes { win::post(self.me, WM_CLOSE, 0, 0); } more }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { let at = win::spot(l, self.shot.screen.scale); win::hand(self.hots.iter().any(|h| h.0.has(at))) }
}

/// Counts down, so a menu can be opened before the picture is taken. `false`: stopped with a click.
pub fn count(seconds: u32) -> bool {
    let s = win::screen_at(win::pointer());
    let mut surface = Surface::default();
    surface.size((168.0 * s.scale) as i32, (60.0 * s.scale) as i32);
    let Ok((h, v)) = win::open(Count { me: HWND::default(), left: seconds, stopped: false, surface, s }, win::floating("Hyper.Count")) else { return true };
    { let mut v = v.borrow_mut(); v.me = h; v.paint(); }
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); SetTimer(Some(h), 1, 1000, None); }
    win::run(|_| false);
    win::close(h);
    !v.borrow().stopped
}
struct Count { me: HWND, left: u32, stopped: bool, surface: Surface, s: win::Screen }
impl Count {
    fn paint(&self) {
        let t = theme();
        self.surface.draw(self.s.scale, |c| {
            let r = rect(12.0, 10.0, 144.0, 40.0);
            c.shadow(r, 12.0, 10.0, t.shade(0.45));
            c.round(r, 12.0, t.back.a(1.0 / t.back.1.max(0.01)));
            c.edge(r, 12.0, t.line, 1.0);
            c.text(&self.left.to_string(), rect(r.x + 14.0, r.y, 26.0, r.h), bold(18.0), t.strong, Align::Center);
            c.text("Click to stop", rect(r.x + 48.0, r.y, 90.0, r.h), text(12.5), t.ash, Align::Left);
        });
        self.surface.show(self.me, (self.s.work.left + self.s.work.right - self.surface.w) / 2, self.s.work.top + (4.0 * self.s.scale) as i32, 1.0);
    }
}
impl View for Count {
    fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_TIMER => { self.left -= 1; if self.left == 0 { win::hide(self.me); win::stop(self.me, 1); unsafe { PostQuitMessage(0) }; } else { self.paint(); } }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_CLOSE => { self.stopped = true; unsafe { PostQuitMessage(0) }; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_HAND }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The file can be pulled out of the card, a click still opens the editor
    #[test]
    fn the_picture_can_be_dragged() {
        crate::monkey::apart("shotdrag");
        crate::monkey::furnish(true, "dark");
        let screen = win::Screen { scale: 1.0, ..win::screen_at(POINT::default()) };
        for kept in [true, false] {
            let s = Shot { p: crate::ui::wall::paint("silk", 400, 300, 3, crate::ui::wall::BLACK), kept: kept.then(|| PathBuf::from("x.png")), says: "Copied", good: true, waits: false, screen };
            let (h, v) = win::open(made(s), win::floating(CLASS)).unwrap();
            let mut c = v.borrow_mut();
            (c.me, c.shown) = (h, Glide::at(1.0));
            c.paint();
            let r = c.hots.iter().find(|h| h.1 == Hit::Edit).unwrap().0;
            let at = |d: f32| LPARAM((r.x + 20.0 + d) as isize | ((r.y + 20.0) as isize) << 16);
            let asked = || unsafe { PeekMessageW(&mut MSG::default(), Some(h), DRAG, DRAG, PM_REMOVE).as_bool() };
            let down = |on: bool| { let mut k = [0u8; 256]; k[1] = if on { 0x80 } else { 0 }; unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetKeyboardState(&k).unwrap(); } };
            down(true);
            c.message(WM_LBUTTONDOWN, WPARAM(0), at(0.0));
            c.message(WM_MOUSEMOVE, WPARAM(0), at(3.0));
            assert!(!asked(), "a hand is never quite still");
            c.message(WM_MOUSEMOVE, WPARAM(0), at(30.0));
            assert!(asked() == kept && c.press.is_none());
            down(false);
            drop(c);
            win::close(h);
        }
    }
    #[test]
    fn shows_every_shape() {
        crate::monkey::apart("shotcard");
        for theme in ["dark", "light"] {
            crate::monkey::furnish(true, theme);
            for (name, w, h) in [("wide", 1600, 240), ("tall", 200, 1400), ("tiny", 6, 5), ("normal", 960, 600)] {
                let screen = win::Screen { scale: 1.5, ..win::screen_at(POINT::default()) };
                let s = Shot { p: crate::ui::wall::paint("silk", w, h, 3, crate::ui::wall::BLACK), kept: Some(PathBuf::from("x.png")), says: "Copied and saved", good: true, waits: false, screen };
                let mut c = made(s);
                (c.shown, c.over) = (Glide::at(1.0), true);
                c.paint();
                assert!(c.hots.iter().all(|h| h.1 != Hit::Allow) && c.hots.len() == 5 && c.x + c.surface.w <= screen.work.right && c.y + c.surface.h <= screen.work.bottom, "{name}");
                for (r, _) in &c.hots { assert!(r.x >= ROOM && r.right() <= ROOM + WIDE && r.bottom() <= 12.0 + c.tall + FOOT + ROOM, "{name} {r:?}"); }
                let l = crate::monkey::smudges(|| c.paint());
                assert!(l.iter().all(|s| !s.contains("Copied")), "{l:?}");
                c.surface.save(&format!("card-{name}-{theme}.bmp"));
                // Windows did not let it be saved: a button, and nothing of the others over it
                (c.shot.waits, c.shot.kept, c.shot.says, c.shot.good) = (true, None, "Copied, not saved yet", false);
                let l = crate::monkey::smudges(|| c.paint());
                assert!(l.is_empty() && c.hots.iter().filter(|h| h.1 == Hit::Allow).count() == 1, "{l:?}");
                c.surface.save(&format!("card-{name}-{theme}-waits.bmp"));
            }
        }
    }
}
