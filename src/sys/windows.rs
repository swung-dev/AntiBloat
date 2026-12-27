//! The open windows, as Alt+Tab shows them.
use crate::ui::win;
use std::collections::HashMap;
use windows::{
    Win32::{
        Foundation::*, Graphics::{Dwm::*, Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow}}, Storage::EnhancedStorage::PKEY_AppUserModel_ID, Storage::Packaging::Appx::GetApplicationUserModelId, System::Threading::*,
        UI::{Input::KeyboardAndMouse::VK_LBUTTON, Shell::PropertiesSystem::*, WindowsAndMessaging::*},
    },
    core::PWSTR,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Window { pub h: isize, pub title: String, /** Id of the app if it has told Windows one. */ pub app: String, /** The program in small letters. */ pub exe: String }

pub fn process_of(h: HWND) -> u32 { let mut id = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut id)); } id }
pub fn path_of(id: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]).to_lowercase() } else { String::new() }
    }
}
fn app_of(h: HWND, process: u32) -> String {
    unsafe {
        let told = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&PKEY_AppUserModel_ID)).map(|v| v.to_string()).unwrap_or_default();
        if !told.is_empty() { return told; }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else { return String::new() };
        let (mut b, mut n) = ([0u16; 256], 256);
        let ok = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]) } else { String::new() }
    }
}

fn attribute<T: Default>(h: HWND, a: DWMWINDOWATTRIBUTE) -> T { let mut v = T::default(); unsafe { let _ = DwmGetWindowAttribute(h, a, &mut v as *mut T as _, size_of::<T>() as u32); } v }

/// Something the user would call a window, on the desktop in use.
pub fn is_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if ex.contains(WS_EX_TOOLWINDOW) || (ex.contains(WS_EX_NOACTIVATE) && !ex.contains(WS_EX_APPWINDOW)) || (owned && !ex.contains(WS_EX_APPWINDOW)) || super::discord::from_tray(h) { return false; }
        attribute::<u32>(h, DWMWA_CLOAKED) == 0 && !matches!(win::class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") && process_of(h) != std::process::id() || ours(h)
    }
}
fn ours(h: HWND) -> bool { matches!(win::class_of(h).as_str(), "AntiBloat.Settings" | "AntiBloat.Tasks") }

/// Remembers what belongs to a window, because asking for it is the slow part.
#[derive(Default)]
pub struct Watcher { known: HashMap<isize, (u32, String, String)> }
impl Watcher {
    pub fn list(&mut self) -> Vec<Window> {
        extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h); } true.into() }
        let mut all: Vec<HWND> = Vec::with_capacity(400);
        unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
        all.retain(|h| is_window(*h));
        self.known.retain(|h, _| all.iter().any(|a| a.0 as isize == *h));
        all.into_iter().map(|h| {
            let (k, id) = (h.0 as isize, process_of(h));
            if self.known.get(&k).is_none_or(|x| x.0 != id) { self.known.insert(k, (id, app_of(h, id), path_of(id))); }
            let (_, app, exe) = &self.known[&k];
            Window { h: k, title: win::title_of(h), app: app.clone(), exe: exe.clone() }
        }).collect()
    }
}

/// Brings it to the front, wherever it is.
pub fn bring(h: HWND) {
    if crate::DRY { return; }
    unsafe { if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); } }
    win::focus(h);
}
/// Brings it to the front, or away if it is there already.
pub fn toggle(h: HWND) {
    if crate::DRY { return; }
    unsafe {
        if GetForegroundWindow() == h && !IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_MINIMIZE); return; }
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
        win::focus(h);
    }
}
pub fn end(h: HWND) { if crate::DRY { return; } win::post(h, WM_SYSCOMMAND, SC_CLOSE as usize, 0); }

/// How far a window has to come down so that its title is below the bar, and how much shorter it has to be to fit there. `None`: it is fine where it is.
fn lowered(f: RECT, all: RECT, work: RECT) -> Option<(i32, i32)> {
    let whole = f.left <= all.left && f.top <= all.top && f.right >= all.right && f.bottom >= all.bottom; // a game or a video
    if whole || f.top >= work.top || f.bottom <= all.top || f.right <= all.left || f.left >= all.right { return None; }
    Some((work.top - f.top, (f.bottom - f.top - (work.bottom - work.top)).max(0)))
}
/// A window whose title lies under the bar cannot be moved any more: there is nothing left to take hold of. Says whether it has to be asked again, because somebody is moving it right now.
pub fn uncover(h: HWND) -> bool {
    // A program that goes back to the same place at once wants to be there
    thread_local!(static WAS: std::cell::RefCell<HashMap<isize, RECT>> = std::cell::RefCell::default());
    if crate::DRY { return false; }
    unsafe {
        let s = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
        if IsIconic(h).as_bool() || IsZoomed(h).as_bool() || !s.contains(WS_CAPTION) && !s.contains(WS_THICKFRAME) { return false; }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return false; }
        // What can be seen of it. The window itself is a little larger
        let f: RECT = attribute(h, DWMWA_EXTENDED_FRAME_BOUNDS);
        let Some((down, less)) = lowered(f, m.rcMonitor, m.rcWork) else { return false };
        if win::down(VK_LBUTTON) { return true; }
        if WAS.with_borrow_mut(|w| { w.retain(|h, _| IsWindow(Some(HWND(*h as _))).as_bool()); w.insert(h.0 as isize, f) }) == Some(f) { return false; }
        let r = win::rect_of(h);
        let less = if s.contains(WS_THICKFRAME) { less } else { 0 };
        let _ = SetWindowPos(h, None, r.left, r.top + down, r.right - r.left, r.bottom - r.top - less, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        false
    }
}

/// Black edges, and black title bars for consoles. Windows forgets them with the window, so nothing stays behind.
pub fn tint(h: HWND, on: bool) {
    const NORMAL: u32 = 0xFFFF_FFFF;
    let set = |a: DWMWINDOWATTRIBUTE, c: u32| unsafe { let _ = DwmSetWindowAttribute(h, a, &c as *const u32 as _, 4); };
    set(DWMWA_BORDER_COLOR, if on { 0x0026_2626 } else { NORMAL });
    if matches!(win::class_of(h).as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS") { set(DWMWA_CAPTION_COLOR, if on { 0 } else { NORMAL }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_stay_below_the_bar() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (all, work) = (r(0, 0, 1920, 1080), r(0, 36, 1920, 1080));
        assert_eq!(lowered(r(466, 9, 1792, 843), all, work), Some((27, 0)), "Discord, as it was reported");
        assert_eq!(lowered(r(0, 0, 1000, 1080), all, work), Some((36, 36)), "too high for what is left");
        assert_eq!(lowered(r(100, -20, 900, 500), all, work), Some((56, 0)));
        for fine in [r(0, 36, 960, 1080), r(10, 200, 500, 600), r(0, 0, 1920, 1080), r(-8, -8, 1928, 1088), r(-32000, -32000, -31840, -31972), r(100, -700, 900, 0)] { assert_eq!(lowered(fine, all, work), None, "{fine:?}"); }
        // A second screen to the left, without a bar
        let (all, work) = (r(-1920, 0, 0, 1080), r(-1920, 0, 0, 1080));
        assert_eq!(lowered(r(-1800, 0, -900, 700), all, work), None);
    }
}
