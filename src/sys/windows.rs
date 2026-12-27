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
pub fn is_window(h: HWND) -> bool { would_be(h) && (attribute::<u32>(h, DWMWA_CLOAKED) == 0 || crate::DRY && ours(h)) }
/// The same on any desktop.
fn would_be(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if ex.contains(WS_EX_TOOLWINDOW) || (ex.contains(WS_EX_NOACTIVATE) && !ex.contains(WS_EX_APPWINDOW)) || (owned && !ex.contains(WS_EX_APPWINDOW)) || super::discord::from_tray(h) { return false; }
        !matches!(win::class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") && process_of(h) != std::process::id() || ours(h)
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

/// What the user would call a window, but on another desktop. The one used last comes first.
pub fn away() -> Vec<Window> {
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h); } true.into() }
    let mut all: Vec<HWND> = Vec::with_capacity(400);
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
    all.into_iter().filter(|h| attribute::<u32>(*h, DWMWA_CLOAKED) != 0 && would_be(*h) && super::desktops::is_away(*h)).map(|h| { let id = process_of(h); Window { h: h.0 as isize, title: win::title_of(h), app: app_of(h, id), exe: path_of(id) } }).collect()
}
/// How a program that runs already is asked for one more window. Without an entry it may have only one, or nobody knows.
pub fn one_more(exe: &str) -> Option<&'static str> {
    const NEW: &[(&str, &str)] = &[
        ("chrome", "--new-window"), ("brave", "--new-window"), ("msedge", "--new-window"), ("vivaldi", "--new-window"), ("chromium", "--new-window"), ("opera", "--new-window"), ("thorium", "--new-window"), ("helium", "--new-window"),
        ("firefox", ""), ("zen", ""), ("librewolf", ""), ("waterfox", ""), ("floorp", ""), ("mullvadbrowser", ""),
        ("code", "--new-window"), ("code - insiders", "--new-window"), ("cursor", "--new-window"), ("vscodium", "--new-window"), ("windsurf", "--new-window"), ("zed", "--new"), ("sublime_text", "--launch-or-new-window"), ("notepad++", "-multiInst"),
        ("windowsterminal", "-w new"), ("wezterm-gui", ""), ("alacritty", ""), ("cmd", ""), ("powershell", ""), ("pwsh", ""), ("explorer", ""),
        ("winword", "/w"), ("excel", "/x"), ("powerpnt", ""),
    ];
    let name = exe.rsplit('\\').next()?.strip_suffix(".exe")?;
    NEW.iter().find(|n| n.0 == name).map(|n| n.1)
}
/// Gets a window of another program over from its desktop. Hidden and shown again, it belongs to the one in use.
pub fn fetch(h: isize) {
    if crate::DRY { return; }
    std::thread::spawn(move || unsafe {
        let h = HWND(h as _);
        let small = IsIconic(h).as_bool();
        let _ = ShowWindowAsync(h, SW_HIDE);
        for _ in 0..20 { if !IsWindowVisible(h).as_bool() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
        let _ = ShowWindowAsync(h, if small { SW_RESTORE } else { SW_SHOWNA });
        for _ in 0..40 { std::thread::sleep(std::time::Duration::from_millis(15)); if IsWindowVisible(h).as_bool() && attribute::<u32>(h, DWMWA_CLOAKED) == 0 { break; } }
        // If it did not come, Windows goes to where it is
        win::focus(h);
    });
}
/// A window of ours: the one of this kind on the desktop in use, and whether there is one at all.
pub fn own(class: &str) -> (Option<HWND>, bool) {
    let class = windows::core::HSTRING::from(class);
    let (mut at, mut any) = (None, false);
    while let Ok(h) = unsafe { FindWindowExW(None, at, &class, None) } { any = true; if super::desktops::is_here(h) { return (Some(h), true); } at = Some(h); }
    (None, any)
}
/// The same place on another screen, no larger than that.
pub fn over_to(r: RECT, from: RECT, to: RECT) -> RECT {
    let (w, h) = ((r.right - r.left).min(to.right - to.left), (r.bottom - r.top).min(to.bottom - to.top));
    let part = |a: i32, long: i32, f0: i32, f1: i32, t0: i32, t1: i32| { let free = (f1 - f0 - long).max(1) as f32; t0 + ((a - f0) as f32 / free * (t1 - t0 - long) as f32).round().clamp(0.0, (t1 - t0 - long).max(0) as f32) as i32 };
    let (x, y) = (part(r.left, w, from.left, from.right, to.left, to.right), part(r.top, h, from.top, from.bottom, to.top, to.bottom));
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}
/// Puts a window that has opened on another screen to this one.
pub fn carry(h: isize, to: &win::Screen) {
    let h = HWND(h as _);
    let from = win::screen_of(h);
    if crate::DRY || from.all == to.all { return; }
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        if GetWindowPlacement(h, &mut p).is_err() { return; }
        p.rcNormalPosition = over_to(p.rcNormalPosition, from.work, to.work);
        let large = p.showCmd == SW_SHOWMAXIMIZED.0 as u32;
        p.flags = WPF_ASYNCWINDOWPLACEMENT;
        if large { p.showCmd = SW_SHOWNOACTIVATE.0 as u32; let _ = SetWindowPlacement(h, &p); p.showCmd = SW_SHOWMAXIMIZED.0 as u32; }
        let _ = SetWindowPlacement(h, &p);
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
    fn keeps_its_place_on_another_screen() {
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        let (one, two) = (r(0, 0, 1920, 1040), r(1920, 0, 3200, 984));
        assert_eq!(over_to(r(0, 0, 800, 600), one, two), r(1920, 0, 2720, 600));
        assert_eq!(over_to(r(1120, 440, 1920, 1040), one, two), r(2400, 384, 3200, 984));
        assert_eq!(over_to(r(-8, -8, 1928, 1048), one, two), r(1920, 0, 3200, 984), "no larger than the screen");
        let m = over_to(r(560, 220, 1360, 820), one, two);
        assert_eq!((m.left - 1920 + m.right - 3200, m.top + m.bottom - 984), (0, 0), "the middle stays the middle");
    }
    #[test]
    fn knows_who_opens_more_windows() {
        assert_eq!(one_more(r"c:\program files\bravesoftware\brave-browser\application\brave.exe"), Some("--new-window"));
        assert_eq!((one_more(r"c:\x\firefox.exe"), one_more(r"c:\x\discord.exe"), one_more("")), (Some(""), None, None));
    }
    /// Only reads: how many windows of this PC are on other desktops.
    #[test]
    #[ignore = "looks at this PC"]
    fn who_is_away() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } let t = std::time::Instant::now(); let l = away(); println!("{} away in {:?}: {:?}", l.len(), t.elapsed(), l.iter().map(|w| w.exe.rsplit('\\').next().unwrap_or("").to_string()).collect::<Vec<_>>()); }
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
