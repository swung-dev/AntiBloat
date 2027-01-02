//! The name of a sign, below it, once the pointer has rested on it for half a second. It works in every window with a frame and by itself: the names are those that `access` tells Narrator.
use super::{access, draw::*, theme, win::{self, View}};
use std::cell::Cell;
use windows::Win32::{Foundation::*, Graphics::Gdi::ClientToScreen, UI::{Controls::WM_MOUSELEAVE, WindowsAndMessaging::*}};

const ID: usize = 977;
const ROOM: f32 = 8.0;
thread_local!(/** The name that is shown */ static SHOWN: Cell<isize> = const { Cell::new(0) }; /** Where the pointer was. Windows also tells of moves that are none. */ static AT: Cell<(isize, isize)> = const { Cell::new((0, 0)) });
struct Tip { surface: Surface }
impl View for Tip { fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None } }

fn hide() { let h = SHOWN.take(); if h != 0 { win::close(HWND(h as _)); } }
/// Every message of our windows goes by here first. `true`: it was only for this.
pub fn see(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> bool {
    match m {
        WM_MOUSEMOVE => if AT.replace((h.0 as isize, l.0)) != (h.0 as isize, l.0) { hide(); if unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0 { win::timer(h, ID, 500); } },
        WM_TIMER if w.0 == ID => { win::stop(h, ID); let (on, at) = AT.get(); if on == h.0 as isize && let Some((name, r)) = access::sign_at(h, LPARAM(at)) { show(h, &name, r); } return true; }
        WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_KEYDOWN | WM_SYSKEYDOWN | WM_MOUSEWHEEL | WM_ACTIVATE | WM_CLOSE | WM_DESTROY if SHOWN.get() != 0 || AT.get().0 == h.0 as isize => { hide(); AT.set((0, 0)); win::stop(h, ID); }
        _ => {}
    }
    false
}
fn show(on: HWND, name: &str, r: Rect) {
    hide();
    let (k, s, t) = (win::scale(on), win::screen_of(on).work, theme());
    let wide = width(name, text(12.0)).ceil() + 18.0;
    let mut surface = Surface::default();
    surface.size(((wide + 2.0 * ROOM) * k) as i32, ((26.0 + 2.0 * ROOM) * k) as i32);
    let mut at = POINT { x: ((r.x + r.w / 2.0) * k) as i32 - surface.w / 2, y: ((r.bottom() + 6.0 - ROOM) * k) as i32 };
    unsafe { let _ = ClientToScreen(on, &mut at); }
    at.x = at.x.clamp(s.left, (s.right - surface.w).max(s.left));
    // No room below: above it
    if at.y + surface.h > s.bottom { at.y -= surface.h + ((r.h + 12.0 - 2.0 * ROOM) * k) as i32; }
    let mut style = win::floating("Hyper.Tip");
    (style.ex, style.owner) = (style.ex | WS_EX_TRANSPARENT, Some(on));
    let Ok((h, v)) = win::open(Tip { surface }, style) else { return };
    let v = v.borrow();
    v.surface.draw(k, |c| {
        let r = rect(ROOM, ROOM, wide, 26.0);
        c.shadow(r, 7.0, 6.0, t.shade(0.4));
        c.round(r, t.corner.min(7.0), t.raised);
        c.edge(r, t.corner.min(7.0), t.line, 1.0);
        c.text(name, r, text(12.0), t.strong, Align::Center);
    });
    v.surface.show(h, at.x, at.y, 1.0);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    SHOWN.set(h.0 as isize);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, ui::kit::Kit};
    struct Page { me: HWND, s: Surface, hots: Vec<(Rect, u8)> }
    impl View for Page {
        fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
            if m != WM_SIZE { return None; }
            self.s.size(300, 200);
            let mut hots = vec![];
            self.s.draw(1.0, |c| { let k = Kit::new(c, theme(), None); k.sign("\u{E8CB}", rect(20.0, 20.0, 30.0, 26.0), 12.0, false, 1); k.button("\u{E74D}", "Remove", "", 200.0, 90.0, true, 2); hots = k.hots.take(); });
            self.hots = hots;
            win::DONE
        }
        fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { let at = win::spot(l, 1.0); win::hand(self.hots.iter().any(|h| h.0.has(at))) }
    }
    #[test]
    fn a_sign_tells_its_name() {
        monkey::apart("tip");
        monkey::furnish(true, "dark");
        let style = win::Style { class: "Hyper.TipTest", title: "", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 400, bottom: 300 }, owner: None };
        let (h, v) = win::open(Page { me: HWND::default(), s: Surface::default(), hots: vec![] }, style).unwrap();
        v.borrow_mut().me = h;
        let send = |m: u32, w: usize, x: isize, y: isize| unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(x | y << 16))); };
        send(WM_SIZE, 0, 300, 200);
        // On the sign, on a button that has a word already, and beside both
        for (x, y, some) in [(35, 33, true), (170, 106, false), (120, 160, false)] {
            send(WM_MOUSEMOVE, 0, x, y);
            assert_eq!(SHOWN.get(), 0, "not at once");
            send(WM_TIMER, ID, 0, 0);
            assert_eq!(SHOWN.get() != 0, some, "{x} {y}");
        }
        send(WM_MOUSEMOVE, 0, 35, 33);
        send(WM_TIMER, ID, 0, 0);
        // The same place again is no move, a press is an answer
        send(WM_MOUSEMOVE, 0, 35, 33);
        assert!(SHOWN.get() != 0);
        send(WM_LBUTTONDOWN, 1, 35, 33);
        assert_eq!(SHOWN.get(), 0);
        win::close(h);
    }
}
