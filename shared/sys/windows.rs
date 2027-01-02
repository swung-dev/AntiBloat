//! Open windows, with the same rules as Alt + Tab.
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
pub struct Window { pub h: isize, pub title: String, /** AppUserModelID of the window */ pub app: String, /** Lower case path */ pub exe: String }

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

/// On the current virtual desktop
pub fn is_window(h: HWND) -> bool { would_be(h) && (attribute::<u32>(h, DWMWA_CLOAKED) == 0 || crate::DRY && ours(h)) }
/// On any virtual desktop
fn would_be(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if ex.contains(WS_EX_TOOLWINDOW) || (ex.contains(WS_EX_NOACTIVATE) && !ex.contains(WS_EX_APPWINDOW)) || (owned && !ex.contains(WS_EX_APPWINDOW)) || super::discord::from_tray(h) { return false; }
        !matches!(win::class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") && process_of(h) != std::process::id() || ours(h)
    }
}
fn ours(h: HWND) -> bool { matches!(win::class_of(h).as_str(), "Hyper.Settings" | "Hyper.Tasks") }

/// Caches app id and path, which are slow to query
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

/// Our window of this class that still answers, and whether one exists at all
pub fn own(class: &str) -> (Option<HWND>, bool) {
    let class = windows::core::HSTRING::from(class);
    let (mut at, mut any) = (None, false);
    while let Ok(h) = unsafe { FindWindowExW(None, at, &class, None) } { any = true; if !crate::ui::win::hangs(h) { return (Some(h), true); } at = Some(h); }
    (None, any)
}
/// Same relative position on another monitor
pub fn over_to(r: RECT, from: RECT, to: RECT) -> RECT {
    let (w, h) = ((r.right - r.left).min(to.right - to.left), (r.bottom - r.top).min(to.bottom - to.top));
    let part = |a: i32, long: i32, f0: i32, f1: i32, t0: i32, t1: i32| { let free = (f1 - f0 - long).max(1) as f32; t0 + ((a - f0) as f32 / free * (t1 - t0 - long) as f32).round().clamp(0.0, (t1 - t0 - long).max(0) as f32) as i32 };
    let (x, y) = (part(r.left, w, from.left, from.right, to.left, to.right), part(r.top, h, from.top, from.bottom, to.top, to.bottom));
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}
/// Moves a new window to the monitor it was started from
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

pub fn bring(h: HWND) {
    if crate::DRY { return; }
    unsafe { if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); } }
    win::focus(h);
}
pub fn toggle(h: HWND) {
    if crate::DRY { return; }
    unsafe {
        if GetForegroundWindow() == h && !IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_MINIMIZE); return; }
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
        win::focus(h);
    }
}
pub fn end(h: HWND) { if crate::DRY { return; } win::post(h, WM_SYSCOMMAND, SC_CLOSE as usize, 0); }

/// Offset and height so that the title bar is below our bar. `None`: fine as it is. `inside`: size without the frame. As large as the screen, it is a game on its way to full screen that has a frame for a moment. Made smaller then, it stayed at -8,36 with 1936 x 1051.
fn lowered(f: RECT, inside: (i32, i32), all: RECT, work: RECT) -> Option<(i32, i32)> {
    let whole = f.left <= all.left && f.top <= all.top && f.right >= all.right && f.bottom >= all.bottom // a game or a video
        || inside.0 >= all.right - all.left && inside.1 >= all.bottom - all.top;
    if whole || f.top >= work.top || f.bottom <= all.top || f.right <= all.left || f.left >= all.right { return None; }
    Some((work.top - f.top, (f.bottom - f.top - (work.bottom - work.top)).max(0)))
}
/// A window with its title bar under our bar: where it was seen, since when, and whether it was moved from there
struct Hung { f: RECT, since: u64, done: bool }
impl Hung {
    /// `Some(true)`: move it. `Some(false)`: look again. `None`: it went back to where it was moved from, and programs that restore their position are not fought.
    /// `large`: as large as the screen. That can be a game on its way to full screen, which changes its frame and its place several times within a second, so only what stays is moved. VALORANT with a frame at 0,0 for less than a tenth of a second was at 0,36 with 1920 x 1051 for the next nine seconds.
    fn next(&mut self, f: RECT, large: bool, now: u64) -> Option<bool> {
        if self.f != f { *self = Hung { f, since: now, done: false }; }
        if self.done { return None; }
        self.done = !large || now - self.since >= 1_000;
        Some(self.done)
    }
}
/// A title bar under our bar can't be grabbed. `true`: try again later, it is being dragged or was seen there only now.
pub fn uncover(h: HWND) -> bool {
    thread_local!(static WAS: std::cell::RefCell<HashMap<isize, Hung>> = std::cell::RefCell::default());
    if crate::DRY { return false; }
    unsafe {
        let s = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
        if IsIconic(h).as_bool() || IsZoomed(h).as_bool() || !s.contains(WS_CAPTION) && !s.contains(WS_THICKFRAME) { return false; }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return false; }
        // Without the invisible resize border
        let f: RECT = attribute(h, DWMWA_EXTENDED_FRAME_BOUNDS);
        let mut c = RECT::default();
        let _ = GetClientRect(h, &mut c);
        let Some((down, less)) = lowered(f, (c.right, c.bottom), m.rcMonitor, m.rcWork) else { return false };
        if win::down(VK_LBUTTON) { return true; }
        let (r, all, now) = (win::rect_of(h), m.rcMonitor, windows::Win32::System::SystemInformation::GetTickCount64());
        let large = r.right - r.left >= all.right - all.left && r.bottom - r.top >= all.bottom - all.top;
        match WAS.with_borrow_mut(|w| { w.retain(|h, _| IsWindow(Some(HWND(*h as _))).as_bool()); w.entry(h.0 as isize).or_insert(Hung { f, since: now, done: false }).next(f, large, now) }) { Some(true) => {} other => return other.is_some() }
        let less = if s.contains(WS_THICKFRAME) { less } else { 0 };
        let _ = SetWindowPos(h, None, r.left, r.top + down, r.right - r.left, r.bottom - r.top - less, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        false
    }
}

/// How often a game was asked to go up, and when the last time, in milliseconds. One that is loading answers late, and one that always goes back is not argued with for ever.
#[derive(Default)]
struct Asks { n: u32, last: u64 }
impl Asks {
    const MOST: u32 = 6;
    /// `Some(true)`: ask it. `Some(false)`: it was asked a moment ago, look again. `None`: leave it alone for a minute.
    fn next(&mut self, now: u64) -> Option<bool> {
        let quiet = now - self.last;
        if self.n >= Asks::MOST && quiet < 60_000 { return None; }
        if self.n > 0 && quiet < 500 { return Some(false); }
        *self = Asks { n: if quiet > 5_000 { 1 } else { self.n + 1 }, last: now };
        Some(true)
    }
    /// It went up and is still there
    fn done(&self, now: u64) -> bool { now - self.last > 2_000 }
}
/// Puts a game that hangs over the lower edge where the screen starts. The bar is hidden meanwhile. `true`: look again soon.
pub fn lift(h: HWND, s: &win::Screen) -> bool {
    thread_local!(static WAS: std::cell::RefCell<HashMap<isize, Asks>> = std::cell::RefCell::default());
    if crate::DRY && process_of(h) != std::process::id() { return false; }
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    let next = WAS.with_borrow_mut(|w| {
        w.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
        if win::sunk(h, s) { return w.entry(h.0 as isize).or_default().next(now); }
        if w.get(&(h.0 as isize)).is_some_and(|a| a.done(now)) { w.remove(&(h.0 as isize)); }
        None
    });
    if next == Some(true) { unsafe { let _ = SetWindowPos(h, None, s.all.left, s.all.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); } }
    next.is_some()
}

/// Dark borders, and dark title bars for consoles. Gone when the window closes.
pub fn tint(h: HWND, t: Option<&crate::ui::Theme>) {
    const NORMAL: u32 = 0xFFFF_FFFF;
    let bgr = |c: u32| (c & 255) << 16 | (c & 0xFF00) | c >> 16 & 255;
    let set = |a: DWMWINDOWATTRIBUTE, c: u32| unsafe { let _ = DwmSetWindowAttribute(h, a, &c as *const u32 as _, 4); };
    set(DWMWA_BORDER_COLOR, t.map_or(NORMAL, |t| if t.back.vivid() { bgr(t.line.0) } else { 0x0026_2626 }));
    if matches!(win::class_of(h).as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS") { set(DWMWA_CAPTION_COLOR, t.map_or(NORMAL, |t| bgr(t.back.0))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The way of VALORANT to full screen on 31 December, and a window that stays there
    #[test]
    fn only_what_stays_is_moved() {
        let at = |l, t, r, b| RECT { left: l, top: t, right: r, bottom: b };
        let (all, work) = (at(0, 0, 1920, 1080), at(0, 36, 1920, 1080));
        // 1920 x 1080 with the frame, of which 8 at the sides and 7 below cannot be seen
        let f = at(8, 0, 1912, 1073);
        assert_eq!(lowered(f, (1904, 1041), all, work), Some((36, 29)));
        let mut h = Hung { f, since: 1_000, done: false };
        assert!((1_000..1_400).step_by(40).all(|now| h.next(f, true, now) == Some(false)), "a moment on its way");
        let there = at(312, 10, 1608, 700);
        assert_eq!(h.next(there, true, 1_400), Some(false), "somewhere else: the time begins again");
        assert_eq!((h.next(there, true, 2_300), h.next(there, true, 2_400)), (Some(false), Some(true)));
        assert_eq!(h.next(there, true, 9_000), None, "it went back, so it is left there");
        assert_eq!(h.next(at(300, 10, 1000, 700), false, 9_100), Some(true), "a smaller one goes at once");
    }
    /// Looked at every 40 ms, as while a game starts
    #[test]
    fn a_game_is_asked_again_but_not_for_ever() {
        let from = 1_000_000;
        // It loads for ten seconds, goes up then, and goes down again with the next match
        let mut a = Asks::default();
        let asked = (0..250).filter(|n| a.next(from + n * 40) == Some(true)).count();
        assert_eq!(asked, Asks::MOST as usize);
        assert!(a.done(from + 10_000), "it is up and stays, so it counts anew");
        assert_eq!(Asks::default().next(from + 11_000), Some(true));
        // It always goes back at once: a few times, a minute of rest, a few times
        let mut a = Asks::default();
        let asked: Vec<u64> = (0..3000).map(|n| n * 40).filter(|t| a.next(from + t) == Some(true)).collect();
        assert_eq!(asked.len(), 2 * Asks::MOST as usize, "{asked:?}");
        assert!(asked[Asks::MOST as usize] - asked[Asks::MOST as usize - 1] >= 60_000);
        // Now and then in a long evening: always
        let mut a = Asks::default();
        assert!((0..50).all(|n| a.next(from + n * 300_000) == Some(true)));
    }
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
    /// Read only
    #[test]
    fn titles_stay_below_the_bar() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (all, work) = (r(0, 0, 1920, 1080), r(0, 36, 1920, 1080));
        // VALORANT on its way to full screen: the free corner less the frame. The numbers are those that were found on it.
        let game = r(-1, 5, 1921, 1117);
        assert_eq!(lowered(game, (1904, 1000), all, work), Some((31, 68)), "a window that is only large");
        assert_eq!(lowered(game, (1920, 1080), all, work), None, "a game keeps its size");
        let lowered = |f, all, work| lowered(f, (0, 0), all, work);
        assert_eq!(lowered(r(466, 9, 1792, 843), all, work), Some((27, 0)), "Discord, as it was reported");
        assert_eq!(lowered(r(0, 0, 1000, 1080), all, work), Some((36, 36)), "too high for what is left");
        assert_eq!(lowered(r(100, -20, 900, 500), all, work), Some((56, 0)));
        for fine in [r(0, 36, 960, 1080), r(10, 200, 500, 600), r(0, 0, 1920, 1080), r(-8, -8, 1928, 1088), r(-32000, -32000, -31840, -31972), r(100, -700, 900, 0)] { assert_eq!(lowered(fine, all, work), None, "{fine:?}"); }
        let (all, work) = (r(-1920, 0, 0, 1080), r(-1920, 0, 0, 1080));
        assert_eq!(lowered(r(-1800, 0, -900, 700), all, work), None);
    }
}
