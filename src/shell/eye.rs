//! A small live picture of a window that stays over everything: a video, a download, a build. Windows paints it, so it costs nearly nothing.
use super::menu::{self, item, line};
use crate::{sys::windows as open, ui::{draw::*, sign, theme, win::{self, DONE, View}}};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

struct Eye { me: HWND, of: isize, picture: isize, surface: Surface, scale: f32, r: RECT, /** Height for each dot of width. */ shape: f32, solid: u8, hover: bool, /** Where the pointer took hold of it, and whether it was moved. */ held: Option<(POINT, RECT, bool)> }
const LOOK: usize = 1;

/// Begins to watch a window. A second time on the same one does nothing.
pub fn begin(h: HWND) {
    let r = win::rect_of(h);
    let s = win::screen_at(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
    let mut size = SIZE::default();
    let mut style = win::floating("AntiBloat.Eye");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    let e = Eye { me: HWND::default(), of: h.0 as isize, picture: 0, surface: Surface::default(), scale: s.scale, r: RECT::default(), shape: 0.6, solid: 255, hover: false, held: None };
    let Ok((me, v)) = win::open(e, style) else { return };
    let mut e = v.borrow_mut();
    e.me = me;
    unsafe {
        e.picture = DwmRegisterThumbnail(me, h).unwrap_or(0);
        if e.picture == 0 && !crate::DRY { drop(e); return win::close(me); }
        if let Ok(q) = DwmQueryThumbnailSourceSize(e.picture) { size = q; }
    }
    if size.cx > 0 && size.cy > 0 { e.shape = (size.cy as f32 / size.cx as f32).clamp(0.2, 3.0); }
    let w = (340.0 * s.scale) as i32;
    let hh = (w as f32 * e.shape) as i32;
    let gap = (16.0 * s.scale) as i32;
    // The lower right corner, and the next one above it
    let n = others(me);
    e.r = RECT { left: s.work.right - w - gap, right: s.work.right - gap, top: s.work.bottom - (hh + gap) * (n + 1), bottom: s.work.bottom - gap - (hh + gap) * n };
    if e.r.top < s.work.top { let d = s.work.top + gap - e.r.top; e.r.top += d; e.r.bottom += d; }
    e.paint();
    unsafe { let _ = ShowWindow(me, SW_SHOWNA); }
    // Now and then whether the window is still there. Windows tells nobody
    win::timer(me, LOOK, 2000);
}
fn others(me: HWND) -> i32 {
    let (mut n, mut at) = (0, None);
    while let Ok(h) = unsafe { FindWindowExW(None, at, windows::core::w!("AntiBloat.Eye"), None) } { n += (h != me) as i32; at = Some(h); }
    n
}
impl Eye {
    fn paint(&mut self) {
        let (w, h) = (self.r.right - self.r.left, self.r.bottom - self.r.top);
        self.surface.size(w, h);
        let (t, k) = (theme(), self.scale);
        self.surface.draw(k, |c| {
            let all = rect(0.0, 0.0, w as f32 / k, h as f32 / k);
            c.round(all, t.corner.min(10.0), Color(t.back.0, self.solid as f32 / 255.0));
            if self.hover { c.edge(all, t.corner.min(10.0), t.accent, 2.0); } else { c.edge(all, t.corner.min(10.0), t.strong.a(0.22), 1.0); }
        });
        self.surface.show(self.me, self.r.left, self.r.top, 1.0);
        let e = (3.0 * k) as i32;
        let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY, rcDestination: RECT { left: e, top: e, right: w - e, bottom: h - e }, opacity: self.solid, fVisible: true.into(), fSourceClientAreaOnly: false.into(), ..Default::default() };
        if self.picture != 0 { unsafe { let _ = DwmUpdateThumbnailProperties(self.picture, &p); } }
    }
    /// Larger or smaller around its middle, and never out of sight.
    fn grow(&mut self, by: f32) {
        let s = win::screen_at(POINT { x: (self.r.left + self.r.right) / 2, y: (self.r.top + self.r.bottom) / 2 });
        let w = ((self.r.right - self.r.left) as f32 * by).clamp(140.0 * self.scale, (s.work.right - s.work.left) as f32 * 0.8) as i32;
        let h = (w as f32 * self.shape) as i32;
        let (x, y) = ((self.r.left + self.r.right - w) / 2, (self.r.top + self.r.bottom - h) / 2);
        self.put(x, y, w, h, &s);
    }
    fn put(&mut self, x: i32, y: i32, w: i32, h: i32, s: &win::Screen) {
        // A little of it always stays on the screen
        let (x, y) = (x.clamp(s.all.left - w * 2 / 3, s.all.right - w / 3), y.clamp(s.all.top, s.all.bottom - h / 3));
        self.r = RECT { left: x, top: y, right: x + w, bottom: y + h };
        self.paint();
    }
}
impl View for Eye {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { self.held = Some((win::pointer(), self.r, false)); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE => {
                if let Some((from, r, moved)) = &mut self.held {
                    let p = win::pointer();
                    let (dx, dy) = (p.x - from.x, p.y - from.y);
                    if *moved || dx.abs() + dy.abs() > 5 { *moved = true; let (r, s) = (*r, win::screen_at(p)); self.put(r.left + dx, r.top + dy, r.right - r.left, r.bottom - r.top, &s); }
                    return DONE;
                }
                if !self.hover { self.hover = true; self.paint(); }
                win::tell_when_left(self.me);
            }
            win::LEFT => { self.hover = false; self.paint(); }
            WM_LBUTTONUP => { unsafe { let _ = ReleaseCapture(); } if let Some((_, _, false)) = self.held.take() { open::bring(HWND(self.of as _)); win::post(self.me, WM_CLOSE, 0, 0); } }
            WM_MOUSEWHEEL => self.grow(1.0 + win::wheel(w).clamp(-2.0, 2.0) * 0.1),
            WM_MBUTTONUP => win::post(self.me, WM_CLOSE, 0, 0),
            WM_RBUTTONUP => {
                let (me, of) = (self.me.0 as isize, self.of);
                let mut m = vec![item(sign::OPEN, "Go to this window", move || { open::bring(HWND(of as _)); win::post(HWND(me as _), WM_CLOSE, 0, 0); }), line()];
                for (name, v) in [("Solid", 255u8), ("See-through", 170), ("Faint", 90)] { m.push(item(if self.solid == v { sign::CHECK } else { "" }, name, move || win::post(HWND(me as _), win::APP + 64, v as usize, 0))); }
                m.push(line());
                m.push(item(sign::CLOSE, "Stop watching", move || win::post(HWND(me as _), WM_CLOSE, 0, 0)));
                menu::show(m, win::pointer(), false);
            }
            x if x == win::APP + 64 => { self.solid = w.0 as u8; self.paint(); }
            WM_TIMER => {
                let h = HWND(self.of as _);
                if !crate::DRY && !unsafe { IsWindow(Some(h)) }.as_bool() { win::post(self.me, WM_CLOSE, 0, 0); return DONE; }
                // Another shape, as when a video goes from upright to wide
                if self.held.is_none() && let Ok(q) = unsafe { DwmQueryThumbnailSourceSize(self.picture) } && q.cx > 0 && q.cy > 0 { let s = (q.cy as f32 / q.cx as f32).clamp(0.2, 3.0); if (s - self.shape).abs() > 0.02 { self.shape = s; self.grow(1.0); } }
            }
            WM_DESTROY => { if self.picture != 0 { unsafe { let _ = DwmUnregisterThumbnail(self.picture); } } return None; }
            _ => { let _ = l; return None; }
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_HAND }
}
