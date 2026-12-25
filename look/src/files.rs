//! The parts of File Explorer that Windows still draws the old way: background of the file list, window border, classic right click menus.
use crate::{LOOK, hot::{self, Hook}};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::SeqCst}};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::*, UI::{Controls::*, WindowsAndMessaging::*}},
    core::{BOOL, HRESULT, PCSTR, PCWSTR, s, w},
};

static HOOKS: Mutex<Vec<Hook>> = Mutex::new(vec![]);
static REAL: [AtomicUsize; 6] = [const { AtomicUsize::new(0) }; 6];
macro_rules! real { ($n:expr, $($t:tt)*) => { unsafe { std::mem::transmute::<usize, $($t)*>(REAL[$n].load(SeqCst)) } } }

/// Windows paints its backgrounds in neutral greys. Text and marks have colours outside of these ranges, and stay.
fn flat(c: u32, dark: bool, sheet: u32) -> u32 {
    let (r, g, b) = (c & 255, c >> 8 & 255, c >> 16 & 255);
    if c > 0xFF_FFFF || r != g || g != b { return c; }
    // 218 is the strip under the tabs. 217 next to it is the chosen row
    if if dark { (16..=70).contains(&r) } else { r == 218 || (243..255).contains(&r) } { sheet } else { c }
}
fn flatten(c: u32) -> u32 { match LOOK.read() { Ok(l) if l.on => flat(c, l.dark, l.gdi("back")), _ => c } }

type Theme = isize;
extern "system" fn theme_color(t: Theme, part: i32, state: i32, what: i32, out: *mut COLORREF) -> HRESULT {
    let r = real!(0, extern "system" fn(Theme, i32, i32, i32, *mut COLORREF) -> HRESULT)(t, part, state, what, out);
    if r.is_ok() && !out.is_null() && what != TMT_TEXTCOLOR.0 as i32 { unsafe { (*out).0 = flatten((*out).0); } }
    r
}
extern "system" fn solid_brush(c: u32) -> HBRUSH { real!(1, extern "system" fn(u32) -> HBRUSH)(flatten(c)) }
extern "system" fn back_color(dc: HDC, c: u32) -> u32 { real!(2, extern "system" fn(HDC, u32) -> u32)(dc, flatten(c)) }
extern "system" fn window_attribute(h: HWND, what: u32, value: *const core::ffi::c_void, size: u32) -> HRESULT {
    let f = real!(3, extern "system" fn(HWND, u32, *const core::ffi::c_void, u32) -> HRESULT);
    let r = f(h, what, value, size);
    // Explorer sets these on every new folder window. That is the moment for ours
    if [DWMWA_USE_IMMERSIVE_DARK_MODE.0, DWMWA_BORDER_COLOR.0, DWMWA_CAPTION_COLOR.0].contains(&(what as i32)) && folder(h) { frame(h, |w, v| { let _ = f(h, w, v as *const u32 as _, 4); }); }
    r
}
fn folder(h: HWND) -> bool { let mut b = [0u16; 32]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) == "CabinetWClass" }
fn frame(_: HWND, set: impl Fn(u32, &u32)) {
    let Ok(l) = LOOK.read() else { return };
    // 0xFFFFFFFF: whatever Windows takes
    let (edge, sheet) = if l.on { (l.gdi("frame"), l.gdi("back")) } else { (0xFFFF_FFFF, 0xFFFF_FFFF) };
    set(DWMWA_BORDER_COLOR.0 as u32, &edge);
    set(DWMWA_CAPTION_COLOR.0 as u32, &sheet);
}

/// Draws a part of a classic menu. `false`: Windows shall do it, as with ticks and arrows.
fn menu(dc: HDC, part: i32, state: i32, r: &RECT) -> bool {
    let (sheet, line, over) = match LOOK.read() { Ok(l) if l.on => (l.gdi("back"), l.gdi("line"), l.gdi("raised")), _ => return false };
    unsafe {
        let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
        let fill = |r: RECT, c: u32| { SetDCBrushColor(dc, COLORREF(c)); FillRect(dc, &r, brush); };
        match part {
            9 | 10 | 13 => fill(*r, sheet), // ground, border, the strip for the signs
            15 => { let m = (r.top + r.bottom) / 2; fill(*r, sheet); fill(RECT { left: r.left + 8, top: m, right: r.right - 8, bottom: m + 1 }, line); }
            // A row, also in the two forms that Windows 11 has for the keyboard
            14 | 26 | 27 => {
                fill(*r, sheet); // rows are painted over the last picture
                if part != 26 && state != MPI_HOT.0 && state != MPI_DISABLEDHOT.0 { return true; }
                let was = SaveDC(dc);
                SelectObject(dc, GetStockObject(DC_BRUSH));
                SelectObject(dc, GetStockObject(DC_PEN));
                SetDCBrushColor(dc, COLORREF(over));
                SetDCPenColor(dc, COLORREF(over));
                let _ = RoundRect(dc, r.left + 3, r.top, r.right - 3, r.bottom, 12, 12);
                let _ = RestoreDC(dc, was);
            }
            _ => return false,
        }
    }
    true
}
/// Entry 74 of uxtheme tells the class a theme was opened for. Without a name, but the same since Vista.
fn is_menu(t: Theme) -> bool {
    static CLASS: AtomicUsize = AtomicUsize::new(0);
    let mut f = CLASS.load(SeqCst);
    if f == 0 { f = entry(w!("uxtheme.dll"), PCSTR(74 as _)); CLASS.store(f, SeqCst); }
    if f == 0 || t == 0 { return false; }
    let f: extern "system" fn(Theme, *mut u16, i32) -> HRESULT = unsafe { std::mem::transmute(f) };
    let mut b = [0u16; 64];
    if f(t, b.as_mut_ptr(), 64).is_err() { return false; }
    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
    String::from_utf16_lossy(&b[..n]).rsplit(':').next().is_some_and(|c| c.eq_ignore_ascii_case("menu"))
}
extern "system" fn background(t: Theme, dc: HDC, part: i32, state: i32, r: *const RECT, clip: *const RECT) -> HRESULT {
    if !r.is_null() && [9, 10, 13, 14, 15, 26, 27].contains(&part) && is_menu(t) && menu(dc, part, state, unsafe { &*r }) { return HRESULT(0); }
    real!(4, extern "system" fn(Theme, HDC, i32, i32, *const RECT, *const RECT) -> HRESULT)(t, dc, part, state, r, clip)
}
extern "system" fn background_more(t: Theme, dc: HDC, part: i32, state: i32, r: *const RECT, o: *const core::ffi::c_void) -> HRESULT {
    if !r.is_null() && [9, 10, 13, 14, 15, 26, 27].contains(&part) && is_menu(t) && menu(dc, part, state, unsafe { &*r }) { return HRESULT(0); }
    real!(5, extern "system" fn(Theme, HDC, i32, i32, *const RECT, *const core::ffi::c_void) -> HRESULT)(t, dc, part, state, r, o)
}

fn entry(lib: PCWSTR, name: PCSTR) -> usize { unsafe { LoadLibraryW(lib).ok().and_then(|m| GetProcAddress(m, name)).map_or(0, |f| f as usize) } }

pub fn on() {
    let mut l = HOOKS.lock().unwrap_or_else(|e| e.into_inner());
    if l.is_empty() {
        let all: [(PCWSTR, PCSTR, usize); 6] = [
            (w!("uxtheme.dll"), s!("GetThemeColor"), theme_color as *const () as usize), (w!("gdi32.dll"), s!("CreateSolidBrush"), solid_brush as *const () as usize), (w!("gdi32.dll"), s!("SetBkColor"), back_color as *const () as usize),
            (w!("dwmapi.dll"), s!("DwmSetWindowAttribute"), window_attribute as *const () as usize), (w!("uxtheme.dll"), s!("DrawThemeBackground"), background as *const () as usize), (w!("uxtheme.dll"), s!("DrawThemeBackgroundEx"), background_more as *const () as usize),
        ];
        for (n, (lib, name, ours)) in all.into_iter().enumerate() {
            let at = entry(lib, name);
            match if at == 0 { None } else { unsafe { hot::put(at, ours, &REAL[n]) } } { Some(h) => l.push(h), None => crate::log(&format!("not patched: {n}")) }
        }
    } else { for h in l.iter() { h.on(); } }
    drop(l);
    repaint();
}
pub fn off() { for h in HOOKS.lock().unwrap_or_else(|e| e.into_inner()).iter() { h.off(); } repaint(); }

/// Folder trees that are open already keep the background they were made with. Theirs from before stands here.
static TREES: Mutex<Vec<(isize, isize)>> = Mutex::new(vec![]);
fn tree(h: HWND) {
    extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        let mut b = [0u16; 32];
        let n = unsafe { GetClassNameW(h, &mut b) };
        if String::from_utf16_lossy(&b[..n.max(0) as usize]) != "SysTreeView32" { return true.into(); }
        let ask = |m: u32, c: isize| { let mut r = 0; unsafe { SendMessageTimeoutW(h, m, WPARAM(0), LPARAM(c), SMTO_ABORTIFHUNG, 500, Some(&mut r)); } r as i32 as isize };
        let Ok(mut l) = TREES.lock() else { return true.into() };
        let known = l.iter().find(|t| t.0 == h.0 as isize).map(|t| t.1);
        if known.is_none() { l.push((h.0 as isize, ask(TVM_GETBKCOLOR, 0))); }
        let was = known.unwrap_or_else(|| l.last().map_or(-1, |t| t.1));
        drop(l);
        // -1: whatever Windows takes
        ask(TVM_SETBKCOLOR, if was < 0 { was } else { flatten(was as u32) as isize });
        true.into()
    }
    unsafe { let _ = EnumChildWindows(Some(h), Some(each), LPARAM(0)); }
}

/// Folder windows that are open already.
pub fn repaint() {
    extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        unsafe {
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == std::process::id() && folder(h) {
                frame(h, |w, v| { let _ = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(w as i32), v as *const u32 as _, 4); });
                // The file list keeps its colours until it is told that they have changed
                let _ = SendMessageTimeoutW(h, WM_THEMECHANGED, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
                tree(h);
                let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
            }
        }
        true.into()
    }
    unsafe { let _ = EnumWindows(Some(each), LPARAM(0)); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_neutral_backgrounds() {
        assert_eq!(super::flat(0x202020, true, 0), 0);
        assert_eq!(super::flat(0x191919, true, 7), 7);
        for c in [0x000000, 0xFFFFFF, 0x203020, 0x808080, 0xFFFF_FFFF] { assert_eq!(super::flat(c, true, 5), c); }
        assert_eq!(super::flat(0xF3F3F3, false, 0xFFFFFF), 0xFFFFFF);
        assert_eq!(super::flat(0xD9D9D9, false, 0xFFFFFF), 0xD9D9D9);
    }
}
