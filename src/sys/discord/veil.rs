//! What Discord has to do in its window for us, nobody has to watch. A window that is small or in the tray comes out as clear as glass. Over one that can be seen lies its own picture, until everything is as before.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use windows::{Win32::Graphics::Dwm::*, Win32::System::LibraryLoader::GetModuleHandleW, core::{PCWSTR, w}};

/// Hangs on a window made of glass, so that one that was forgotten can be found: the style it had, and 1 above it.
const MARK: PCWSTR = w!("AntiBloat.Glass");
const CLASS: PCWSTR = w!("AntiBloat.Veil");
static HANGING: AtomicUsize = AtomicUsize::new(0);

enum Way { Glass(WINDOWPLACEMENT, bool), Picture { over: HWND, place: RECT }, /** It cannot be seen anyway. */ Nothing }
pub(super) struct Veil { h: HWND, way: Way, /** Since when the window is in front. A press can bring it there for a moment by itself. */ front: std::cell::Cell<Option<Instant>> }

pub(super) fn small(h: HWND) -> bool { unsafe { IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() } }
pub(super) fn frame(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, 16).is_err() { r = win::rect_of(h); } } r }
fn glass(h: HWND, on: bool, style: i32, tray: bool) {
    unsafe {
        let still: i32 = on as i32;
        if on {
            let _ = SetPropW(h, MARK, Some(HANDLE((style as u32 as u64 | 1 << 32 | (tray as u64) << 33) as _)));
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &still as *const i32 as _, 4);
            SetWindowLongW(h, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        } else {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongW(h, GWL_EXSTYLE, style);
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &still as *const i32 as _, 4);
            let _ = RemovePropW(h, MARK);
        }
    }
}
fn marked(h: HWND) -> Option<i32> { let p = unsafe { GetPropW(h, MARK) }.0 as u64; (p != 0).then_some(p as u32 as i32) }
/// Whether it is only out of the tray for us, and nobody can see it.
pub fn from_tray(h: HWND) -> bool { unsafe { GetPropW(h, MARK) }.0 as u64 >> 33 & 1 == 1 }
/// After a crash a window could still be made of glass.
pub fn mend() { for (h, _) in windows() { let h = HWND(h as _); if let Some(s) = marked(h) { glass(h, false, s, false); } } }
/// Waits until every window is as it was. For the end of the program.
pub fn rest() { let t = Instant::now(); while HANGING.load(SeqCst) > 0 && t.elapsed().as_millis() < 2500 { std::thread::sleep(Duration::from_millis(15)); } }

#[derive(PartialEq)]
pub(super) enum Now { Fits, /** Somebody has minimised the window meanwhile. */ Small, Moved, /** Somebody pressed on its picture, or it has come to the front. */ Wanted }
impl Veil {
    pub fn hang(h: isize) -> Veil {
        let h = HWND(h as _);
        let mut cloaked = 0u32;
        unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4); }
        let way = if small(h) { Veil::out(h) } else if cloaked != 0 { Way::Nothing } else { Veil::cover(h).unwrap_or(Way::Nothing) };
        HANGING.fetch_add(1, SeqCst);
        Veil { h, way, front: Default::default() }
    }
    fn out(h: HWND) -> Way {
        unsafe {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(h, &mut p);
            let tray = !IsWindowVisible(h).as_bool();
            glass(h, true, GetWindowLongW(h, GWL_EXSTYLE), tray);
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            let t = Instant::now();
            while small(h) && t.elapsed().as_millis() < 800 { std::thread::sleep(Duration::from_millis(10)); }
            // It has to draw itself once at this size
            std::thread::sleep(Duration::from_millis(120));
            Way::Glass(p, tray)
        }
    }
    fn cover(h: HWND) -> Option<Way> {
        let (all, r) = (win::rect_of(h), frame(h));
        let (w, ht) = (all.right - all.left, all.bottom - all.top);
        let data = picture(h, w, ht)?;
        let (fw, fh) = (r.right - r.left, r.bottom - r.top);
        if fw < 1 || fh < 1 || r.left < all.left || r.top < all.top || r.right > all.right || r.bottom > all.bottom { return None; }
        unsafe {
            static ONE: std::sync::Once = std::sync::Once::new();
            ONE.call_once(|| { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(own), hInstance: GetModuleHandleW(None).unwrap_or_default().into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() }); });
            let over = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, None, WS_POPUP, r.left, r.top, fw, fh, None, None, None, None).ok()?;
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: fw, biHeight: -fh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let made = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0);
            let mut ok = false;
            if let Ok(b) = made {
                let to = std::slice::from_raw_parts_mut(bits as *mut u8, (fw * fh * 4) as usize);
                let corner = if IsZoomed(h).as_bool() { 0.0 } else { 8.0 * win::scale(h) };
                for y in 0..fh { for x in 0..fw {
                    let (f, t) = ((((y + r.top - all.top) * w + x + r.left - all.left) * 4) as usize, ((y * fw + x) * 4) as usize);
                    // Windows rounds the corners of the window, so the picture has to have them too
                    let (dx, dy) = (corner - (x.min(fw - 1 - x) as f32 + 0.5), corner - (y.min(fh - 1 - y) as f32 + 0.5));
                    let a = if dx > 0.0 && dy > 0.0 { (corner - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                    for c in 0..3 { to[t + c] = (data[f + c] as f32 * a) as u8; }
                    to[t + 3] = (a * 255.0) as u8;
                } }
                let old = SelectObject(dc, b.into());
                let (size, zero) = (SIZE { cx: fw, cy: fh }, POINT::default());
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                ok = UpdateLayeredWindow(over, Some(screen), None, Some(&size), Some(dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
                SelectObject(dc, old);
                let _ = DeleteObject(b.into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            if !ok { let _ = DestroyWindow(over); return None; }
            place_over(over, h);
            let _ = DwmFlush();
            Some(Way::Picture { over, place: win::rect_of(h) })
        }
    }
    /// For a window that is only covered, not one that is out as glass.
    pub fn is_picture(&self) -> bool { matches!(self.way, Way::Picture { .. }) }
    /// Whether it still fits.
    pub fn state(&self) -> Now {
        self.front.set(if unsafe { GetForegroundWindow() } == self.h { self.front.get().or_else(|| Some(Instant::now())) } else { None });
        if self.front.get().is_some_and(|t| t.elapsed().as_millis() > 300) { return Now::Wanted; }
        let Way::Picture { over, place } = &self.way else { return Now::Fits };
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, Some(*over), 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            if !GetPropW(*over, MARK).is_invalid() { Now::Wanted } else if small(self.h) { Now::Small } else if win::rect_of(self.h) != *place { Now::Moved } else { Now::Fits }
        }
    }
    /// Shows the window as it is now. One that was small stays out.
    pub fn lift(mut self) { if let Way::Glass(..) = self.way { if let Some(s) = marked(self.h) { glass(self.h, false, s, false); } self.way = Way::Nothing; } }
}
impl Drop for Veil {
    fn drop(&mut self) {
        match &self.way {
            Way::Glass(p, tray) => unsafe {
                // Whoever has brought it to the front meanwhile wants to see it
                if GetForegroundWindow() != self.h {
                    if *tray { let _ = ShowWindowAsync(self.h, SW_HIDE); } else { let _ = SetWindowPlacement(self.h, &WINDOWPLACEMENT { showCmd: SW_SHOWMINNOACTIVE.0 as u32, flags: p.flags | WPF_ASYNCWINDOWPLACEMENT, ..*p }); }
                    let t = Instant::now();
                    while !small(self.h) && t.elapsed().as_millis() < 800 { std::thread::sleep(Duration::from_millis(10)); }
                    if *tray { let _ = SetWindowPlacement(self.h, &WINDOWPLACEMENT { showCmd: SW_HIDE.0 as u32, ..*p }); }
                }
                if let Some(s) = marked(self.h) { glass(self.h, false, s, false); }
            },
            Way::Picture { over, .. } => unsafe {
                // Discord has to have drawn itself as it was
                std::thread::sleep(Duration::from_millis(90));
                let _ = DwmFlush();
                let _ = DestroyWindow(*over);
            },
            Way::Nothing => {}
        }
        HANGING.fetch_sub(1, SeqCst);
    }
}
/// Right above it, and below everything that lies over it.
fn place_over(over: HWND, h: HWND) {
    unsafe {
        let above = GetWindow(h, GW_HWNDPREV).ok().filter(|p| !p.is_invalid() && GetWindowLongW(*p, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0).unwrap_or(HWND_TOP);
        let _ = SetWindowPos(over, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}
/// A press on the picture is not handed on: what lies below is not what can be seen.
extern "system" fn own(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL => { let _ = SetPropW(h, MARK, Some(HANDLE(1 as _))); LRESULT(0) }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
