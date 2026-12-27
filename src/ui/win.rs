//! Windows and the message loop. A program with nothing to do sits in `WaitMessage` and costs nothing.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::WM_MOUSELEAVE, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};

pub trait View {
    /// The window exists now.
    fn attach(&mut self, _me: HWND) {}
    /// `None`: Windows does the usual thing.
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
    /// The pointer over this place: a hand on everything that can be clicked, a bar on text.
    fn cursor(&self, _l: LPARAM) -> PCWSTR { IDC_ARROW }
    /// The left button went down or up. For views whose buttons show that.
    fn touched(&mut self) {}
    /// One step of movement, in time with the screen. `true` while there is more to come.
    fn frame(&mut self) -> bool { false }
}
pub type Shared = Rc<RefCell<dyn View>>;

thread_local! {
    static VIEWS: RefCell<HashMap<isize, Shared>> = RefCell::default();
    static MOVING: RefCell<Vec<isize>> = RefCell::default();
    /// Windows that draw their own top row instead of the title of Windows.
    static BARE: RefCell<Vec<isize>> = RefCell::default();
    /// Windows that got a new size, or were asked for a picture, while they were in the middle of something else.
    static MISSED: RefCell<Vec<isize>> = RefCell::default();
}

pub const DONE: Option<LRESULT> = Some(LRESULT(0));
/// What one part of the shell tells another.
pub const APP: u32 = WM_APP + 100;
/// To a window of ours: come to the desktop in use. Only its own process may move it.
pub const HERE: u32 = APP + 190;

pub fn find(h: HWND) -> Option<Shared> { VIEWS.try_with(|v| v.borrow().get(&(h.0 as isize)).cloned()).ok().flatten() }

extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let view = find(h);
    // Asked at any time, also while the view is busy, and the answer needs nothing of it
    if m == WM_NCCALCSIZE && w.0 == 1 && BARE.with(|b| b.borrow().contains(&(h.0 as isize))) { return frame_of(h, w, l); }
    if m == HERE { crate::sys::desktops::come(h); return LRESULT(0); }
    if m == WM_NCDESTROY { VIEWS.with(|v| v.borrow_mut().remove(&(h.0 as isize))); }
    // A message that Windows sends while the view is in the middle of another one gets the usual treatment.
    if let Some(answer) = view.as_ref().and_then(|v| v.try_borrow_mut().ok().and_then(|mut v| v.message(m, w, l))) {
        if matches!(m, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP) && let Some(v) = &view && visible(h) && let Ok(mut v) = v.try_borrow_mut() { v.touched(); }
        caught_up(h, view);
        return answer;
    }
    if matches!(m, WM_SIZE | WM_PAINT) && view.as_ref().is_some_and(|v| v.try_borrow_mut().is_err()) { MISSED.with(|l| { let mut l = l.borrow_mut(); if !l.contains(&(h.0 as isize)) { l.push(h.0 as isize); } }); }
    if m == WM_SETCURSOR && l.0 as u16 as u32 == HTCLIENT && let Some(v) = &view && let Ok(v) = v.try_borrow() {
        let mut p = pointer();
        unsafe {
            let _ = ScreenToClient(h, &mut p);
            SetCursor(LoadCursorW(None, v.cursor(LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16))).ok());
        }
        return LRESULT(1);
    }
    let r = unsafe { DefWindowProcW(h, m, w, l) };
    caught_up(h, view);
    r
}
/// A view that changes its own window, by a button for the largest size for instance, is busy when Windows tells it about the new size. It hears about it here, as soon as it is free.
fn caught_up(h: HWND, view: Option<Shared>) {
    let Some(v) = view else { return };
    if v.try_borrow_mut().is_err() || !MISSED.with(|l| { let mut l = l.borrow_mut(); let n = l.len(); l.retain(|x| *x != h.0 as isize); l.len() < n }) { return; }
    unsafe {
        if !IsWindow(Some(h)).as_bool() { return; }
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let how = if IsIconic(h).as_bool() { SIZE_MINIMIZED } else if IsZoomed(h).as_bool() { SIZE_MAXIMIZED } else { SIZE_RESTORED };
        SendMessageW(h, WM_SIZE, Some(WPARAM(how as usize)), Some(LPARAM((r.right as u16 as isize) | (r.bottom as u16 as isize) << 16)));
        let _ = InvalidateRect(Some(h), None, false);
    }
}
/// The title goes, the edges for changing the size stay. Pushed over the edge of the screen in its largest size, the window keeps that much free above.
fn frame_of(h: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
    unsafe {
        let p = l.0 as *mut NCCALCSIZE_PARAMS;
        let all = (*p).rgrc[0];
        // Without edges it fills the whole screen
        if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 { return LRESULT(0); }
        let r = DefWindowProcW(h, WM_NCCALCSIZE, w, l);
        let d = GetDpiForWindow(h);
        (*p).rgrc[0].top = all.top + if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) } else { 0 };
        r
    }
}
/// From now on the window draws its own top row.
pub fn bare(h: HWND) {
    BARE.with(|b| b.borrow_mut().push(h.0 as isize));
    unsafe { let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// The whole screen, over everything, and back to where it was. `was`: the place to go back to, while it fills the screen.
pub fn whole(h: HWND, was: &mut Option<WINDOWPLACEMENT>) {
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        match was.take() {
            Some(p) => {
                SetWindowLongPtrW(h, GWL_STYLE, style | WS_OVERLAPPEDWINDOW.0 as isize);
                let _ = SetWindowPlacement(h, &p);
                let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
            }
            None => {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                if GetWindowPlacement(h, &mut p).is_err() { return; }
                *was = Some(p);
                let r = rect_of(h);
                let s = screen_at(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }).all;
                SetWindowLongPtrW(h, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as isize));
                let _ = SetWindowPos(h, Some(HWND_TOP), s.left, s.top, s.right - s.left, s.bottom - s.top, SWP_FRAMECHANGED);
            }
        }
    }
}
/// Width and height at 100 percent and whether it is maximised, so that the next window can be like this one. `full`: the place it goes back to from full screen.
pub fn size_to_keep(h: HWND, full: &Option<WINDOWPLACEMENT>, scale: f32) -> Option<(i32, i32, bool)> {
    let mut p = full.unwrap_or(WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
    if full.is_none() { unsafe { GetWindowPlacement(h, &mut p) }.ok()?; }
    let (r, k) = (p.rcNormalPosition, |n: i32| (n as f32 / scale).round() as i32);
    Some((k(r.right - r.left), k(r.bottom - r.top), p.showCmd == SW_SHOWMAXIMIZED.0 as u32))
}

pub struct Style { pub class: &'static str, pub title: &'static str, pub style: WINDOW_STYLE, pub ex: WINDOW_EX_STYLE, pub rect: RECT, pub owner: Option<HWND> }

/// A window without frame whose every pixel can be more or less clear. It never takes the keyboard unless asked to.
pub fn floating(class: &'static str) -> Style {
    Style { class, title: "", style: WS_POPUP, ex: WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, rect: RECT::default(), owner: None }
}

pub fn open<V: View + 'static>(view: V, s: Style) -> windows::core::Result<(HWND, Rc<RefCell<V>>)> {
    let class = HSTRING::from(s.class);
    unsafe {
        let me = GetModuleHandleW(None)?;
        let c = WNDCLASSW {
            style: CS_DBLCLKS, lpfnWndProc: Some(procedure), hInstance: me.into(), hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(me.into()), PCWSTR(if s.class.starts_with("AntiBloat.Files") { 2 } else if s.class == "AntiBloat.View" { 3 } else if s.class == "AntiBloat.Tasks" { 4 } else if s.class == "AntiBloat.Notepad" { 5 } else { 1 } as _)).unwrap_or_default(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default()
        };
        RegisterClassW(&c); // fails when it exists already, which is fine
        let r = s.rect;
        let h = CreateWindowExW(s.ex, &class, &HSTRING::from(s.title), s.style, r.left, r.top, r.right - r.left, r.bottom - r.top, s.owner, None, Some(me.into()), None)?;
        let view = Rc::new(RefCell::new(view));
        view.borrow_mut().attach(h);
        VIEWS.with(|v| v.borrow_mut().insert(h.0 as isize, view.clone()));
        Ok((h, view))
    }
}

/// Lets go of all views, at the end of the program.
pub fn forget() { drop(VIEWS.with(|v| std::mem::take(&mut *v.borrow_mut()))); }

/// Calls `frame` of this window with every picture of the screen, until it says that it stands still.
pub fn animate(h: HWND) {
    MOVING.with(|m| { let mut m = m.borrow_mut(); if !m.contains(&(h.0 as isize)) { m.push(h.0 as isize); } });
}

/// `before`: sees each message first. `true`: it has dealt with it.
pub fn run(mut before: impl FnMut(&MSG) -> bool) {
    let mut m = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT { return; }
                if before(&m) { continue; }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let moving = MOVING.with(|m| std::mem::take(&mut *m.borrow_mut()));
            if moving.is_empty() { let _ = WaitMessage(); continue; }
            if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(8)); } // no screen to wait for, as in a remote session
            for h in moving {
                let h = HWND(h as _);
                let more = find(h).is_some_and(|v| v.try_borrow_mut().map(|mut v| v.frame()).unwrap_or(true));
                if more { animate(h); }
            }
        }
    }
}

pub fn post(h: HWND, m: u32, w: usize, l: isize) { if !h.is_invalid() { unsafe { let _ = PostMessageW(Some(h), m, WPARAM(w), LPARAM(l)); } } }
pub fn timer(h: HWND, id: usize, ms: u32) { unsafe { SetCoalescableTimer(Some(h), id, ms, None, (ms / 8).min(500)); } }
pub fn stop(h: HWND, id: usize) { unsafe { let _ = KillTimer(Some(h), id); } }
pub fn scale(h: HWND) -> f32 { unsafe { GetDpiForWindow(h).max(48) as f32 / 96.0 } }
pub fn place(h: HWND, r: RECT, after: HWND, flags: SET_WINDOW_POS_FLAGS) { unsafe { let _ = SetWindowPos(h, Some(after), r.left, r.top, r.right - r.left, r.bottom - r.top, flags | SWP_NOACTIVATE); } }
pub fn hide(h: HWND) { unsafe { let _ = ShowWindow(h, SW_HIDE); } }
pub fn close(h: HWND) { unsafe { let _ = DestroyWindow(h); } }
pub fn visible(h: HWND) -> bool { unsafe { IsWindowVisible(h).as_bool() } }
pub fn class_of(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn title_of(h: HWND) -> String { let mut b = [0u16; 256]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn rect_of(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } r }
pub fn pointer() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }

/// Where a mouse message happened, in units of 96 dpi like everything drawn.
pub fn spot(l: LPARAM, scale: f32) -> (f32, f32) { ((l.0 as u16 as i16) as f32 / scale, ((l.0 >> 16) as u16 as i16) as f32 / scale) }
pub fn wheel(w: WPARAM) -> f32 { ((w.0 >> 16) as u16 as i16) as f32 / 120.0 }
pub fn tell_when_left(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe { let _ = TrackMouseEvent(&mut t); }
}
pub const LEFT: u32 = WM_MOUSELEAVE;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen { pub all: RECT, pub work: RECT, pub scale: f32, pub main: bool }

pub fn screens() -> Vec<Screen> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        unsafe { (*(l.0 as *mut Vec<Screen>)).extend(screen(m)); }
        true.into()
    }
    let mut list = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut Vec<Screen> as isize)); }
    list.sort_by_key(|s: &Screen| !s.main);
    list
}
fn screen(m: HMONITOR) -> Option<Screen> {
    use windows::Win32::UI::HiDpi::*;
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut x, mut y) = (96, 96);
    unsafe {
        if !GetMonitorInfoW(m, &mut i).as_bool() { return None; }
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    Some(Screen { all: i.rcMonitor, work: i.rcWork, scale: x as f32 / 96.0, main: i.dwFlags & 1 != 0 })
}
/// Where a window is, or was before it was minimised.
pub fn screen_of(h: HWND) -> Screen { unsafe { screen(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY)) }.unwrap_or_else(|| screen_at(POINT::default())) }
pub fn screen_at(p: POINT) -> Screen { unsafe { screen(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY)) }.unwrap_or(Screen { all: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, work: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, scale: 1.0, main: true }) }

/// A game or video that covers its whole screen, on the screen given.
pub fn covered(s: &Screen) -> bool { fills(unsafe { GetForegroundWindow() }, s) }
pub fn fills(h: HWND, s: &Screen) -> bool {
    unsafe {
        if h.is_invalid() || h == GetShellWindow() || h == GetDesktopWindow() { return false; }
        let r = rect_of(h);
        r.left <= s.all.left && r.top <= s.all.top && r.right >= s.all.right && r.bottom >= s.all.bottom
            && !matches!(class_of(h).as_str(), "WorkerW" | "Progman" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow") && visible(h)
    }
}

/// Brings a window of another process of ours to the user, also from another desktop.
pub fn call_over(h: HWND) { unsafe { SendMessageTimeoutW(h, HERE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 800, None); } focus(h); }
/// Makes `h` the window with the keyboard. Windows allows that only to the program that had the last input, so an unused key is pressed first.
pub fn focus(h: HWND) {
    unsafe {
        if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h { keys(&[(VK_NONAME, false), (VK_NONAME, true)]); let _ = SetForegroundWindow(h); }
        let _ = SetFocus(Some(h));
    }
}
pub fn keys(list: &[(VIRTUAL_KEY, bool)]) {
    if crate::DRY { return; }
    let all: Vec<INPUT> = list.iter().map(|&(k, up)| {
        let far = matches!(k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_LWIN | VK_RWIN | VK_RSHIFT);
        let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) } | if far { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
    }).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32); }
}
/// Marks keys that this program pressed itself.
pub const OURS: usize = 0x4142_4C54;
/// The left button is down right now, for the picture of a pressed button.
pub fn pressed() -> bool { unsafe { GetKeyState(VK_LBUTTON.0 as i32) < 0 } }
pub fn hand(on: bool) -> PCWSTR { if on { IDC_HAND } else { IDC_ARROW } }
/// Down at the moment the message that is being dealt with was made. For everything a window does.
pub fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
/// Down right now, whoever has the keyboard.
pub fn down(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }
pub fn hub() -> HWND { unsafe { FindWindowW(w!("AntiBloat.Hub"), None).unwrap_or_default() } }
