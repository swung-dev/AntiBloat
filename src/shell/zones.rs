//! Places for windows. While a window is dragged with Shift held, soft areas show where it can go. Let go over one, and it fills it.
use crate::{config::cfg, ui::{draw::*, theme, win::{self, Screen, View}}};
use std::cell::RefCell;
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::VK_SHIFT, WindowsAndMessaging::*}};

/// Left, top, width and height as parts of the free screen.
type Part = (f32, f32, f32, f32);
const THIRD: f32 = 1.0 / 3.0;
pub fn set(name: &str) -> Vec<Part> {
    match name {
        "three" => vec![(0.0, 0.0, THIRD, 1.0), (THIRD, 0.0, THIRD, 1.0), (2.0 * THIRD, 0.0, THIRD, 1.0)],
        "four" => vec![(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 0.5, 0.5), (0.0, 0.5, 0.5, 0.5), (0.5, 0.5, 0.5, 0.5)],
        "wide" => vec![(0.0, 0.0, 0.25, 1.0), (0.25, 0.0, 0.5, 1.0), (0.75, 0.0, 0.25, 1.0)],
        "main" => vec![(0.0, 0.0, 0.62, 1.0), (0.62, 0.0, 0.38, 0.5), (0.62, 0.5, 0.38, 0.5)],
        _ => vec![(0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 0.5, 1.0)],
    }
}
/// The areas of a screen in real dots, with a gap between them.
pub fn areas(work: RECT, set: &[Part], gap: i32) -> Vec<RECT> {
    let (w, h) = ((work.right - work.left - gap) as f32, (work.bottom - work.top - gap) as f32);
    let at = |p: f32, all: f32, from: i32| from + (p * all).round() as i32;
    set.iter().map(|p| RECT { left: at(p.0, w, work.left) + gap, top: at(p.1, h, work.top) + gap, right: at(p.0 + p.2, w, work.left), bottom: at(p.1 + p.3, h, work.top) }).collect()
}
fn under(l: &[RECT], p: POINT) -> Option<usize> { l.iter().position(|r| p.x >= r.left - 8 && p.x < r.right + 8 && p.y >= r.top - 8 && p.y < r.bottom + 8) }

struct Sheet;
impl View for Sheet { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { (m == WM_NCHITTEST).then_some(LRESULT(HTTRANSPARENT as isize)) } }
struct Drag { of: isize, sheet: HWND, surface: Surface, screen: Screen, areas: Vec<RECT>, at: Option<usize> }
thread_local!(static NOW: RefCell<Option<Drag>> = const { RefCell::new(None) });

/// A window begins to be moved. `true`: a look at the pointer is wanted sixty times a second until it is let go.
pub fn begin(h: HWND) -> bool {
    if cfg().get("zones") == "off" { return false; }
    let s = win::screen_at(win::pointer());
    NOW.set(Some(Drag { of: h.0 as isize, sheet: HWND::default(), surface: Surface::default(), screen: s, areas: vec![], at: None }));
    true
}
/// Where the pointer is now, with or without Shift.
pub fn look() {
    NOW.with_borrow_mut(|n| {
        let Some(d) = n else { return };
        if !win::down(VK_SHIFT) { if !d.sheet.is_invalid() { win::close(std::mem::take(&mut d.sheet)); d.at = None; } return; }
        let p = win::pointer();
        let s = win::screen_at(p);
        let new = d.sheet.is_invalid() || s.all != d.screen.all;
        if new {
            if !d.sheet.is_invalid() { win::close(std::mem::take(&mut d.sheet)); }
            d.screen = s;
            d.areas = areas(s.work, &set(cfg().get("zones")), (8.0 * s.scale) as i32);
            let mut style = win::floating("AntiBloat.Zones");
            style.ex |= WS_EX_TRANSPARENT;
            let Ok((h, _)) = win::open(Sheet, style) else { return };
            d.sheet = h;
            d.surface.size(s.work.right - s.work.left, s.work.bottom - s.work.top);
        }
        let at = under(&d.areas, p);
        if !new && at == d.at { return; }
        d.at = at;
        paint(d);
        if new { unsafe { let _ = ShowWindow(d.sheet, SW_SHOWNA); } }
    });
}
fn paint(d: &Drag) {
    let (t, k, w) = (theme(), d.screen.scale, d.screen.work);
    let ink = if t.accent.0 == 0xFFFFFF || t.accent.0 == 0x111111 { t.ring } else { t.accent };
    d.surface.draw(k, |c| for (n, r) in d.areas.iter().enumerate() {
        let r = rect((r.left - w.left) as f32 / k, (r.top - w.top) as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k);
        let on = d.at == Some(n);
        c.round(r, t.corner.max(6.0), if on { ink.a(0.42) } else { t.back.a(0.38) });
        c.edge(r, t.corner.max(6.0), if on { ink } else { t.strong.a(0.35) }, if on { 2.5 } else { 1.2 });
    });
    d.surface.show(d.sheet, w.left, w.top, 1.0);
}
/// It was let go.
pub fn end() {
    let Some(d) = NOW.take() else { return };
    if d.sheet.is_invalid() { return; }
    win::close(d.sheet);
    if let Some(n) = d.at { fill(HWND(d.of as _), d.areas[n]); }
}
/// Gives a window exactly this place. Its frame is wider than what can be seen, so that is added.
pub fn fill(h: HWND, to: RECT) {
    if crate::DRY { return; }
    unsafe {
        if IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let (r, mut seen) = (win::rect_of(h), RECT::default());
        let e = if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>() as u32).is_ok() { seen } else { r };
        let p = RECT { left: to.left - (e.left - r.left), top: to.top - (e.top - r.top), right: to.right + (r.right - e.right), bottom: to.bottom + (r.bottom - e.bottom) };
        let _ = SetWindowPos(h, None, p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn areas_fill_the_screen() {
        for work in [RECT { left: 0, top: 36, right: 1920, bottom: 1080 }, RECT { left: -1440, top: -200, right: 0, bottom: 2360 }] {
            for name in ["two", "three", "four", "wide", "main"] {
                let l = areas(work, &set(name), 8);
                for (i, a) in l.iter().enumerate() {
                    assert!(a.left >= work.left + 8 && a.right <= work.right - 8 && a.top >= work.top + 8 && a.bottom <= work.bottom - 8 && a.right > a.left, "{name}: {a:?}");
                    for b in &l[..i] { assert!(a.left >= b.right + 7 || b.left >= a.right + 7 || a.top >= b.bottom + 7 || b.top >= a.bottom + 7, "{name}: {a:?} {b:?}"); }
                    assert_eq!(under(&l, POINT { x: (a.left + a.right) / 2, y: (a.top + a.bottom) / 2 }), Some(i));
                }
                assert!(l.iter().any(|a| a.left == work.left + 8) && l.iter().any(|a| a.right == work.right - 8));
            }
        }
    }
}
