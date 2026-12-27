//! Round corners for the whole screen: four small black pieces that let every click through.
use crate::ui::{draw::*, win::{self, Screen, View}};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

struct Corner;
impl View for Corner { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { (m == WM_NCHITTEST).then_some(LRESULT(HTTRANSPARENT as isize)) } }

/// The windows for one screen. `size`: the radius in units of 96 dpi.
pub fn open(s: &Screen, size: f32) -> Vec<HWND> {
    let n = (size * s.scale).round() as i32;
    [(false, false), (true, false), (false, true), (true, true)].into_iter().filter_map(|(right, low)| {
        let mut style = win::floating("AntiBloat.Corner");
        style.ex |= WS_EX_TRANSPARENT;
        let (h, _) = win::open(Corner, style).ok()?;
        let mut p = Surface::default();
        p.size(n, n);
        let k = n as f32;
        // What is left of a square when a quarter of a circle is taken out
        p.draw(1.0, |c| c.wedge(k, right, low, Color(0, 1.0)));
        p.show(h, if right { s.all.right - n } else { s.all.left }, if low { s.all.bottom - n } else { s.all.top }, 1.0);
        unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
        Some(h)
    }).collect()
}
