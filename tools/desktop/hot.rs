//! Hot corners.
use super::{sh, taken};
use crate::{config::cfg, ui::{draw::*, win::{self, DONE, Screen, View}}};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub const KEYS: [&str; 4] = ["corner_tl", "corner_tr", "corner_bl", "corner_br"];
const REST: usize = 1;
const LEAVE: usize = 2;
/// `key`: index of the option. `done`: triggered, waits until the pointer leaves.
struct Hot { me: HWND, key: usize, screen: Screen, at: RECT, done: bool }
pub fn open(s: &Screen) -> Vec<HWND> {
    let n = (3.0 * s.scale).ceil() as i32;
    KEYS.iter().enumerate().filter(|k| cfg().get(k.1) != "off").filter_map(|(k, _)| {
        let (x, y) = (if k % 2 == 1 { s.all.right - n } else { s.all.left }, if k > 1 { s.all.bottom - n } else { s.all.top });
        let (h, v) = win::open(Hot { me: HWND::default(), key: k, screen: *s, at: RECT { left: x, top: y, right: x + n, bottom: y + n }, done: false }, win::floating("Hyper.Hot")).ok()?;
        v.borrow_mut().me = h;
        let mut p = Surface::default();
        p.size(n, n);
        p.draw(1.0, |c| c.clear(Color(0, 1.0)));
        p.show(h, x, y, 0.005);
        unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
        Some(h)
    }).collect()
}
impl Hot { fn there(&self) -> bool { let p = win::pointer(); p.x >= self.at.left && p.x < self.at.right && p.y >= self.at.top && p.y < self.at.bottom } }
impl View for Hot {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => { if !self.done { win::timer(self.me, REST, 200); self.done = true; } win::tell_when_left(self.me); }
            // What has opened lies over the corner now: it is not left before the pointer is somewhere else
            win::LEFT => if self.there() { win::timer(self.me, LEAVE, 400); } else { self.done = false; },
            WM_TIMER if w.0 == REST => {
                win::stop(self.me, REST);
                // Not while dragging or in full screen
                if self.there() && !win::down(VK_LBUTTON) && !win::down(VK_RBUTTON) && !taken(&self.screen) { act(cfg().get(KEYS[self.key])); }
            }
            WM_TIMER => if !self.there() { self.done = false; win::stop(self.me, LEAVE); },
            _ => return None,
        }
        DONE
    }
}
pub fn act(what: &str) {
    let hub = sh(|s| s.hub);
    match what { "overview" => win::post(hub, super::OVERVIEW, super::overview::TOGGLE, 0), "desktop" => super::answers::show_desktop(), "start" => win::post(hub, super::LAUNCHER, 0, 0), "panel" => win::post(hub, super::PANEL, 0, 0), "lock" => super::power("lock"), _ => {} }
}
