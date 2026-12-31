//! A small sign over the game that says what happened. It is in no clip, and takes nothing away from the game.
use crate::ui::{Glide, draw::*, theme, win::{self, DONE, Screen, View}};
use std::path::Path;
use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::w};

pub struct Notice { pub sign: &'static str, pub title: String, pub text: String, pub good: bool, /** What a press starts: options of Hyper */ pub open: Option<String> }
/// Shows a film
pub fn view(p: &Path) -> Option<String> { Some(format!("--view \"{}\"", p.display())) }
impl Notice { pub fn bad(title: &str, text: &str) -> Notice { Notice { sign: "\u{E7BA}", title: title.into(), text: text.into(), good: false, open: None } } }
const ROOM: f32 = 16.0;
struct Sign { me: HWND, n: Notice, scale: f32, x: i32, y: i32, surface: Surface, shown: Glide, goes: bool }

pub fn show(n: Notice, s: Screen) {
    if let Ok(h) = unsafe { FindWindowW(w!("Hyper.ClipSign"), None) } { win::close(h); }
    let long = if n.good { 2600 } else { 5200 }.max(n.text.len() as u32 * 90);
    let Ok((h, v)) = win::open(made(n, s), win::floating("Hyper.ClipSign")) else { return };
    { let mut v = v.borrow_mut(); v.me = h; v.shown.go(1.0, 180.0); v.paint(); }
    unsafe { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); let _ = ShowWindow(h, SW_SHOWNA); }
    win::animate(h);
    win::timer(h, 1, long);
}
fn made(n: Notice, s: Screen) -> Sign {
    let w = (width(&n.title, medium(13.5)).max(width(&n.text, text(12.0))) + 68.0).clamp(170.0, 380.0);
    let mut surface = Surface::default();
    surface.size(((w + 2.0 * ROOM) * s.scale) as i32, ((54.0 + 2.0 * ROOM) * s.scale) as i32);
    Sign { me: HWND::default(), n, scale: s.scale, x: (s.all.left + s.all.right - surface.w) / 2, y: s.all.top + (26.0 * s.scale) as i32, surface, shown: Glide::at(0.0), goes: false }
}
impl Sign {
    fn paint(&self) {
        let t = theme();
        self.surface.draw(self.scale, |c| {
            let r = rect(ROOM, ROOM, self.surface.w as f32 / self.scale - 2.0 * ROOM, 54.0);
            let round = t.corner.min(14.0);
            c.shadow(r, round, 12.0, t.shade(0.45));
            c.round(r, round, t.back.a(1.0 / t.back.1.max(0.01)));
            c.edge(r, round, t.line, 1.0);
            c.glyph(self.n.sign, rect(r.x + 10.0, r.y, 34.0, r.h), 16.0, if self.n.sign == "\u{E7C8}" { t.bad } else if self.n.good { t.good } else { t.warn });
            let (x, w) = (r.x + 50.0, r.w - 60.0);
            if self.n.text.is_empty() { c.text(&self.n.title, rect(x, r.y, w, r.h), medium(13.5), t.strong, Align::Left); } else {
                c.text(&self.n.title, rect(x, r.y + 8.0, w, 20.0), medium(13.5), t.strong, Align::Left);
                c.text(&self.n.text, rect(x, r.y + 28.0, w, 18.0), text(12.0), t.ash, Align::Left);
            }
        });
        self.put();
    }
    fn put(&self) { let v = self.shown.now(); self.surface.show(self.me, self.x, self.y - ((1.0 - v) * 14.0 * self.scale) as i32, v); }
    fn go(&mut self) { self.goes = true; self.shown.go(0.0, 160.0); win::animate(self.me); }
}
impl View for Sign {
    fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_TIMER => { win::stop(self.me, 1); self.go(); }
            WM_LBUTTONUP => { if let Some(a) = &self.n.open { crate::sys::ourselves(a); } self.go(); }
            WM_RBUTTONUP => self.go(),
            WM_CLOSE => win::close(self.me),
            _ => return None,
        }
        DONE
    }
    fn frame(&mut self) -> bool { self.put(); let more = self.shown.moving(); if !more && self.goes { win::post(self.me, WM_CLOSE, 0, 0); } more }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { win::hand(self.n.open.is_some()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_fits() {
        crate::monkey::apart("clipsign");
        for theme in ["dark", "light"] {
            crate::monkey::furnish(true, theme);
            for (n, (title, text)) in [("Clip saved", "VALORANT, 30 s"), ("Recording", "Alt + F9 stops it"), ("Not saved", crate::monkey::ODD[8]), ("Replay is off", "")].into_iter().enumerate() {
                let s = Screen { scale: 1.5, ..win::screen_at(POINT::default()) };
                let mut v = made(Notice { sign: if n == 1 { "\u{E7C8}" } else { "\u{E73E}" }, title: title.into(), text: text.into(), good: n < 2, open: None }, s);
                v.shown = Glide::at(1.0);
                let l = crate::monkey::smudges(|| v.paint());
                assert!(l.is_empty() && v.x >= s.all.left && v.x + v.surface.w <= s.all.right, "{l:?}");
                v.surface.save(&format!("clipsign-{n}-{theme}.bmp"));
            }
        }
    }
}
