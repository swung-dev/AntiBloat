//! A picture near the clock, for what goes on without a window. Nobody is recorded without a sign of it, and there is always a way to end it. Also for hBoard.
use crate::{shell::menu, sys::apps, ui::win};
use windows::Win32::{Foundation::*, UI::{Shell::*, WindowsAndMessaging::*}};

/// l: what the mouse did
pub const PRESSED: u32 = win::APP + 146;

/// The picture of the app. `red`: with a dot in it, for recording.
fn picture(app: &str, red: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    let mut p = apps::picture_of(app, size)?;
    if red { dot(&mut p.data, p.w as usize, p.h as usize); }
    // One bit for each point, in lines of whole words. Windows takes what is clear from the colours.
    let mask = vec![0u8; (p.w as usize).div_ceil(16) * 2 * p.h as usize];
    unsafe { CreateIcon(None, p.w as i32, p.h as i32, 1, 32, mask.as_ptr(), p.data.as_ptr()) }.ok()
}
/// A red dot with a dark edge at the lower right, half as wide as the picture
fn dot(data: &mut [u8], w: usize, h: usize) {
    let r = w.min(h) as f32 * 0.27;
    let (cx, cy) = (w as f32 - r - 0.5, h as f32 - r - 0.5);
    for (n, d) in data.chunks_exact_mut(4).enumerate() {
        let far = ((n % w) as f32 + 0.5 - cx).hypot((n / w) as f32 + 0.5 - cy);
        for (to, bgr) in [(r + 0.8, [0x18u8, 0x18, 0x18]), (r - 0.4, [0x3A, 0x3C, 0xF2])] {
            let k = (to - far + 0.5).clamp(0.0, 1.0);
            for (d, v) in d.iter_mut().zip([bgr[0], bgr[1], bgr[2], 255]) { *d = (*d as f32 + (v as f32 - *d as f32) * k).round() as u8; }
        }
    }
}
fn data(h: HWND) -> NOTIFYICONDATAW { NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uCallbackMessage: PRESSED, ..Default::default() } }
/// Shows it, or changes what it says
pub fn show(h: HWND, app: &str, red: bool, words: &str) {
    if crate::DRY { return; }
    let mut d = data(h);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    let t: Vec<u16> = words.encode_utf16().take(d.szTip.len() - 1).collect();
    d.szTip[..t.len()].copy_from_slice(&t);
    let i = picture(app, red);
    d.hIcon = i.unwrap_or_default();
    unsafe {
        if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
        // Windows has made its own copy
        if let Some(i) = i { let _ = DestroyIcon(i); }
    }
}
pub fn gone(h: HWND) { if !crate::DRY { unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &data(h)); } } }
/// The bar of Windows came again and has forgotten the picture
pub fn again() -> u32 { unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) } }
/// Its menu: words, and the message that `h` gets for each. No words: a line.
pub fn menu(h: HWND, l: Vec<(String, u32, usize)>) {
    let me = h.0 as isize;
    menu::show(l.into_iter().map(|(s, m, w)| if s.is_empty() { menu::line() } else { menu::item("", s, move || win::post(HWND(me as _), m, w, 0)) }).collect(), win::pointer(), true);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_dot_is_red_and_stays_in_its_corner() {
        for w in [16usize, 24, 32] {
            let mut d = vec![200u8; w * w * 4];
            dot(&mut d, w, w);
            let at = |x: usize, y: usize| <[u8; 4]>::try_from(&d[(y * w + x) * 4..][..4]).unwrap();
            let mid = w - (w as f32 * 0.27 + 0.5) as usize - 1;
            assert_eq!((at(mid, mid), at(0, 0), at(w / 4, w / 4)), ([0x3A, 0x3C, 0xF2, 255], [200; 4], [200; 4]), "{w}");
        }
        for app in ["own:clip", "own:board"] { let i = picture(app, true).unwrap(); unsafe { DestroyIcon(i).unwrap(); } }
    }
}
