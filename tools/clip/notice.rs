//! A small sign over the game that says what happened, and one that stays as long as something is recorded. They are in no clip and never take the focus.
use crate::ui::{Glide, draw::*, kit::DOT, theme, win::{self, DONE, Screen, View}};
use std::{path::Path, time::Instant};
use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::w};

pub struct Notice { pub sign: &'static str, pub title: String, pub text: String, pub good: bool, /** What a press starts: options of Hyper */ pub open: Option<String> }
/// Shows a film
pub fn view(p: &Path) -> Option<String> { Some(format!("--view \"{}\"", p.display())) }
impl Notice { pub fn bad(title: &str, text: &str) -> Notice { Notice { sign: "\u{E7BA}", title: title.into(), text: text.into(), good: false, open: None } } }
const ROOM: f32 = 16.0;
/// `since`: it stays and counts from there. A press gives `word` to `to`.
struct Clock { since: Instant, to: HWND, word: (u32, usize), over: bool }
struct Sign { me: HWND, n: Notice, scale: f32, x: i32, y: i32, tall: f32, surface: Surface, shown: Glide, goes: bool, clock: Option<Clock> }

pub fn show(n: Notice, s: Screen) {
    if let Ok(h) = unsafe { FindWindowW(w!("Hyper.ClipSign"), None) } { win::close(h); }
    let long = if n.good { 2600 } else { 5200 }.max(n.text.len() as u32 * 90);
    if let Some(h) = begin(made(n, s), "Hyper.ClipSign") { win::timer(h, 1, long); }
}
/// Nobody is recorded without seeing it: a red dot and the time at the upper right of the screen, until the window is closed. The hand over it turns it into the way to stop.
pub fn clock(s: Screen, since: Instant, to: HWND, word: (u32, usize)) -> Option<HWND> {
    let h = begin(counting(s, since, to, word), "Hyper.ClipClock")?;
    win::timer(h, 1, 1000);
    Some(h)
}
fn begin(v: Sign, class: &'static str) -> Option<HWND> {
    let (h, v) = win::open(v, win::floating(class)).ok()?;
    // Before it can be seen, or it would be in the first picture
    unsafe { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); }
    { let mut v = v.borrow_mut(); v.me = h; v.shown.go(1.0, 180.0); v.paint(); }
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::animate(h);
    Some(h)
}
fn counting(s: Screen, since: Instant, to: HWND, word: (u32, usize)) -> Sign {
    let n = Notice { sign: DOT, title: String::new(), text: String::new(), good: true, open: None };
    let mut surface = Surface::default();
    surface.size(((96.0 + 2.0 * ROOM) * s.scale) as i32, ((30.0 + 2.0 * ROOM) * s.scale) as i32);
    Sign { me: HWND::default(), n, scale: s.scale, x: s.all.right - surface.w, y: s.all.top, tall: 30.0, surface, shown: Glide::at(0.0), goes: false, clock: Some(Clock { since, to, word, over: false }) }
}
fn made(n: Notice, s: Screen) -> Sign {
    let w = (width(&n.title, medium(13.5)).max(width(&n.text, text(12.0))) + 68.0).clamp(170.0, 460.0);
    let mut surface = Surface::default();
    surface.size(((w + 2.0 * ROOM) * s.scale) as i32, ((54.0 + 2.0 * ROOM) * s.scale) as i32);
    Sign { me: HWND::default(), n, scale: s.scale, x: (s.all.left + s.all.right - surface.w) / 2, y: s.all.top + (26.0 * s.scale) as i32, tall: 54.0, surface, shown: Glide::at(0.0), goes: false, clock: None }
}
impl Sign {
    fn paint(&self) {
        let t = theme();
        let title = match &self.clock { None => self.n.title.clone(), Some(c) if c.over => "Stop".into(), Some(c) => { let n = c.since.elapsed().as_secs(); if n < 3600 { format!("{}:{:02}", n / 60, n % 60) } else { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } } };
        self.surface.draw(self.scale, |c| {
            let r = rect(ROOM, ROOM, self.surface.w as f32 / self.scale - 2.0 * ROOM, self.tall);
            if self.clock.is_some() {
                c.round(r, 15.0, t.back.a(0.9));
                c.edge(r, 15.0, t.line, 1.0);
                c.glyph(self.n.sign, rect(r.x + 8.0, r.y, 20.0, r.h), 10.0, t.bad);
                return c.text(&title, rect(r.x + 31.0, r.y, r.w - 37.0, r.h), medium(12.5), t.strong, Align::Left);
            }
            let round = t.corner.min(14.0);
            c.shadow(r, round, 12.0, t.shade(0.45));
            c.round(r, round, t.back.a(1.0 / t.back.1.max(0.01)));
            c.edge(r, round, t.line, 1.0);
            c.glyph(self.n.sign, rect(r.x + 10.0, r.y, 34.0, r.h), 16.0, if matches!(self.n.sign, "\u{E7C8}" | DOT) { t.bad } else if self.n.good { t.good } else { t.warn });
            let (x, w) = (r.x + 50.0, r.w - 60.0);
            if self.n.text.is_empty() { c.text(&title, rect(x, r.y, w, r.h), medium(13.5), t.strong, Align::Left); } else {
                c.text(&title, rect(x, r.y + 8.0, w, 20.0), medium(13.5), t.strong, Align::Left);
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
        if let Some(c) = &mut self.clock { match m {
            WM_TIMER => { self.paint(); return DONE; }
            WM_MOUSEMOVE | win::LEFT => { let over = m == WM_MOUSEMOVE; if c.over != over { c.over = over; self.paint(); }
                if over { win::tell_when_left(self.me); }
                return DONE; }
            WM_LBUTTONUP => { win::post(c.to, c.word.0, c.word.1, 0); return DONE; }
            WM_RBUTTONUP => return DONE,
            _ => {}
        } }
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
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { win::hand(self.n.open.is_some() || self.clock.is_some()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Stays, counts, is in no film, takes no focus, and a press on it ends the recording
    #[test]
    fn the_clock_stays_and_stops() {
        crate::monkey::apart("clipclock");
        struct Hub(usize);
        impl View for Hub { fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> { if m == win::APP { self.0 += w.0; return DONE; } None } }
        for theme in ["dark", "light"] {
            crate::monkey::furnish(true, theme);
            let (to, hub) = win::open(Hub(0), win::Style { class: "Hyper.TestClock", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT::default(), owner: None }).unwrap();
            let front = unsafe { GetForegroundWindow() };
            let s = win::screen_at(POINT::default());
            for (n, long) in [5u64, 754, 40_000].into_iter().enumerate() {
                let Some(since) = Instant::now().checked_sub(std::time::Duration::from_secs(long)) else { continue };
                let h = clock(s, since, to, (win::APP, 7)).unwrap();
                crate::monkey::pump(30);
                let mut how = 0;
                unsafe { GetWindowDisplayAffinity(h, &mut how).unwrap(); }
                assert_eq!((how, unsafe { GetForegroundWindow() }), (WDA_EXCLUDEFROMCAPTURE.0, front));
                let send = |m: u32| unsafe { SendMessageW(h, m, Some(WPARAM(1)), Some(LPARAM(0x0014_0028))); };
                send(WM_TIMER);
                send(WM_TIMER);
                assert!(win::visible(h), "it does not go by itself");
                let v = win::find(h).unwrap();
                let l = crate::monkey::smudges(|| { v.borrow_mut().message(WM_TIMER, WPARAM(1), LPARAM(0)); });
                assert!(l.is_empty(), "{l:?}");
                send(WM_MOUSEMOVE);
                hub.borrow_mut().0 = 0;
                send(WM_LBUTTONUP);
                crate::monkey::pump(20);
                assert_eq!(hub.borrow().0, 7, "{n}");
                win::close(h);
            }
            win::close(to);
            let mut v = counting(Screen { scale: 1.5, ..s }, Instant::now(), HWND::default(), (0, 0));
            v.shown = Glide::at(1.0);
            v.paint();
            v.surface.save(&format!("clipclock-{theme}.bmp"));
        }
    }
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
