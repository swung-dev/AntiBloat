//! Windows and the message loop. Idle means blocked in `WaitMessage`.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo}, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::WM_MOUSELEAVE, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};

pub trait View {
    fn attach(&mut self, _me: HWND) {}
    /// `None`: DefWindowProc
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT>;
    fn cursor(&self, _l: LPARAM) -> PCWSTR { IDC_ARROW }
    /// Mouse button went down or up, for pressed states
    fn touched(&mut self) {}
    /// One animation frame. `true` while there is more to come.
    fn frame(&mut self) -> bool { false }
}
pub type Shared = Rc<RefCell<dyn View>>;

thread_local! {
    static VIEWS: RefCell<HashMap<isize, Shared>> = RefCell::default();
    static MOVING: RefCell<Vec<isize>> = RefCell::default();
    /// Windows with a custom title bar
    static BARE: RefCell<Vec<isize>> = RefCell::default();
    /// Windows that missed WM_SIZE, WM_PAINT or a picture of their animation while their view was borrowed
    static MISSED: RefCell<Vec<isize>> = RefCell::default();
    /// What came for a window in the middle of a message, such as while it asks something: often the result of a thread, which comes only once
    static LATER: RefCell<Vec<(isize, u32, usize, isize)>> = RefCell::default();
}

pub const DONE: Option<LRESULT> = Some(LRESULT(0));
/// Private messages
pub const APP: u32 = WM_APP + 100;

pub fn find(h: HWND) -> Option<Shared> { VIEWS.try_with(|v| v.borrow().get(&(h.0 as isize)).cloned()).ok().flatten() }

extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let view = find(h);
    // Can arrive while the view is borrowed
    if m == WM_NCCALCSIZE && w.0 == 1 && BARE.with(|b| b.borrow().contains(&(h.0 as isize))) { return frame_of(h, w, l); }
    let busy = |m: u32| view.as_ref().is_some_and(|v| v.try_borrow_mut().is_err()) && { LATER.with(|x| { let (mut x, new) = (x.borrow_mut(), (h.0 as isize, m, w.0, l.0)); if m != WM_CLOSE || !x.contains(&new) { x.push(new); } }); true };
    if m == END { if !busy(m) { close(h); } return LRESULT(0); }
    // Windows would destroy it at once, together with the question it is asking and all that is not saved
    if m == WM_CLOSE && busy(m) { return LRESULT(0); }
    if view.is_some() && super::tip::see(h, m, w, l) { return LRESULT(0); }
    if m == WM_GETOBJECT && view.is_some() && let Some(r) = super::access::answer(h, w, l) { return r; }
    if m == WM_NCDESTROY { super::access::gone(h); for l in [&BARE, &MISSED] { l.with(|l| l.borrow_mut().retain(|x| *x != h.0 as isize)); } LATER.with(|x| x.borrow_mut().retain(|x| x.0 != h.0 as isize)); VIEWS.with(|v| v.borrow_mut().remove(&(h.0 as isize))); }
    // Reentrant message, leave it to Windows
    if let Some(answer) = view.as_ref().and_then(|v| v.try_borrow_mut().ok().and_then(|mut v| v.message(m, w, l))) {
        if matches!(m, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP) && let Some(v) = &view && visible(h) && let Ok(mut v) = v.try_borrow_mut() { v.touched(); }
        caught_up(h, view);
        return answer;
    }
    if (APP..0xC000).contains(&m) && busy(m) { return LRESULT(0); }
    if matches!(m, WM_SIZE | WM_PAINT) && view.as_ref().is_some_and(|v| v.try_borrow_mut().is_err()) { missed(h); }
    if m == WM_SETCURSOR && l.0 as u16 as u32 == HTCLIENT && let Some(v) = &view && let Ok(v) = v.try_borrow() {
        let mut p = pointer();
        unsafe {
            let _ = ScreenToClient(h, &mut p);
            SetCursor(LoadCursorW(None, v.cursor(LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16))).ok());
        }
        return LRESULT(1);
    }
    // Windows has other colours, such as those of a contrast theme
    if m == WM_SYSCOLORCHANGE && view.is_some() && visible(h) { crate::ui::caption(h); again(h); }
    let r = unsafe { DefWindowProcW(h, m, w, l) };
    caught_up(h, view);
    r
}
fn missed(h: HWND) { MISSED.with(|l| { let mut l = l.borrow_mut(); if !l.contains(&(h.0 as isize)) { l.push(h.0 as isize); } }); }
/// Delivers what arrived while the view was borrowed (e.g. WM_SIZE from its own maximise button)
fn caught_up(h: HWND, view: Option<Shared>) {
    let Some(v) = view else { return };
    if v.try_borrow_mut().is_err() { return; }
    for (_, m, w, l) in LATER.with(|x| { let mut x = x.borrow_mut(); if x.is_empty() { vec![] } else { x.extract_if(.., |x| x.0 == h.0 as isize).collect() } }) { post(h, m, w, l); }
    if !MISSED.with(|l| { let mut l = l.borrow_mut(); let n = l.len(); l.retain(|x| *x != h.0 as isize); l.len() < n }) { return; }
    again(h);
    animate(h);
}
/// Draws all of it once more
fn again(h: HWND) {
    unsafe {
        if !IsWindow(Some(h)).as_bool() { return; }
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let how = if IsIconic(h).as_bool() { SIZE_MINIMIZED } else if IsZoomed(h).as_bool() { SIZE_MAXIMIZED } else { SIZE_RESTORED };
        SendMessageW(h, WM_SIZE, Some(WPARAM(how as usize)), Some(LPARAM((r.right as u16 as isize) | (r.bottom as u16 as isize) << 16)));
        let _ = InvalidateRect(Some(h), None, false);
    }
}
/// Removes the title bar but keeps the resize borders. Maximised windows overlap the screen edge, so add the inset at the top.
fn frame_of(h: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
    unsafe {
        let p = l.0 as *mut NCCALCSIZE_PARAMS;
        let all = (*p).rgrc[0];
        if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 { return LRESULT(0); }
        let r = DefWindowProcW(h, WM_NCCALCSIZE, w, l);
        let d = GetDpiForWindow(h);
        (*p).rgrc[0].top = all.top + if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) } else { 0 };
        r
    }
}
pub fn bare(h: HWND) {
    BARE.with(|b| b.borrow_mut().push(h.0 as isize));
    unsafe { let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// Toggles full screen. `was`: the placement to restore.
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
/// Size at 100 % and maximised state for the next start. `full`: placement before full screen.
pub fn size_to_keep(h: HWND, full: &Option<WINDOWPLACEMENT>, scale: f32) -> Option<(i32, i32, bool)> {
    let mut p = full.unwrap_or(WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
    if full.is_none() { unsafe { GetWindowPlacement(h, &mut p) }.ok()?; }
    let (r, k) = (p.rcNormalPosition, |n: i32| (n as f32 / scale).round() as i32);
    Some((k(r.right - r.left), k(r.bottom - r.top), p.showCmd == SW_SHOWMAXIMIZED.0 as u32))
}

pub struct Style { pub class: &'static str, pub title: &'static str, pub style: WINDOW_STYLE, pub ex: WINDOW_EX_STYLE, pub rect: RECT, pub owner: Option<HWND> }

/// Layered popup that doesn't take focus by default
pub fn floating(class: &'static str) -> Style {
    Style { class, title: "", style: WS_POPUP, ex: WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, rect: RECT::default(), owner: None }
}

pub fn open<V: View + 'static>(view: V, s: Style) -> windows::core::Result<(HWND, Rc<RefCell<V>>)> {
    let class = HSTRING::from(s.class);
    unsafe {
        let me = GetModuleHandleW(None)?;
        let c = WNDCLASSW {
            style: CS_DBLCLKS, lpfnWndProc: Some(procedure), hInstance: me.into(), hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(me.into()), PCWSTR(if s.class.starts_with("Hyper.Files") { 2 } else if s.class == "Hyper.View" { 3 } else if s.class == "Hyper.Tasks" { 4 } else if s.class == "Hyper.Notepad" { 5 } else if s.class == "Hyper.Clip" { 6 } else if s.class == "Hyper.Term" { 7 } else if s.class == "Hyper.Board" { 8 } else if s.class == "Hyper.Browser" { 9 } else if s.class == "Hyper.Music" { 10 } else if s.class == "Hyper.Cord" { 11 } else { 1 } as _)).unwrap_or_default(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default()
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

/// Drops all views at exit
pub fn forget() { drop(VIEWS.with(|v| std::mem::take(&mut *v.borrow_mut()))); }

/// How often the screen shows a new picture, asked from what puts the windows together
fn refresh() -> f32 {
    let mut t = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    match unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut t) } { Ok(()) if t.rateRefresh.uiDenominator > 0 => t.rateRefresh.uiNumerator as f32 / t.rateRefresh.uiDenominator as f32, _ => 60.0 }
}
/// Shortest time between two pictures of an animation: every refresh up to 170 Hz, on faster screens every second or third. A little less than that time, because a refresh is never quite on time.
fn step(hz: f32) -> std::time::Duration { let hz = if hz.is_finite() { hz.clamp(24.0, 1000.0) } else { 60.0 }; std::time::Duration::from_secs_f32(((hz / 170.0).ceil() - 0.4) / hz) }
/// Calls `frame` on every vsync until it returns false
pub fn animate(h: HWND) {
    MOVING.with(|m| { let mut m = m.borrow_mut(); if !m.contains(&(h.0 as isize)) { m.push(h.0 as isize); } });
}

/// How long to wait after the start of a picture that took `cost`. A slow processor draws fewer of them and has a fifth of its time left for messages and other programs.
fn pause(cost: std::time::Duration, step: std::time::Duration) -> std::time::Duration { step.max(cost + cost / 4) }

/// `before`: sees every message first, `true` if it handled it
pub fn run(mut before: impl FnMut(&MSG) -> bool) {
    let mut m = MSG::default();
    let (mut last, mut wait) = (std::time::Instant::now(), std::time::Duration::ZERO);
    // Windows that get one more picture, see below
    let mut ending: Vec<isize> = vec![];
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
            loop {
                if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(8)); } // no screen to wait for, as in a remote session
                if last.elapsed() >= wait { break; }
            }
            last = std::time::Instant::now();
            for h in moving {
                let (h, t) = (HWND(h as _), std::time::Instant::now());
                // One that is asking something goes on moving after the answer
                let more = find(h).is_some_and(|v| v.try_borrow_mut().map(|mut v| v.frame()).unwrap_or_else(|_| { missed(h); false }));
                // An animation can end while its last picture is being drawn. That one shows it almost at the end, so it is drawn once more.
                let again = !more && t.elapsed().as_millis() > 3 && !ending.contains(&(h.0 as isize));
                ending.retain(|e| *e != h.0 as isize);
                if again { ending.push(h.0 as isize); }
                if more || again { animate(h); }
            }
            wait = pause(last.elapsed(), step(refresh()));
        }
    }
}

pub fn post(h: HWND, m: u32, w: usize, l: isize) { if !h.is_invalid() { unsafe { let _ = PostMessageW(Some(h), m, WPARAM(w), LPARAM(l)); } } }
pub fn timer(h: HWND, id: usize, ms: u32) { unsafe { SetCoalescableTimer(Some(h), id, ms, None, (ms / 8).min(500)); } }
pub fn stop(h: HWND, id: usize) { unsafe { let _ = KillTimer(Some(h), id); } }
pub fn scale(h: HWND) -> f32 { dots(h) * letters() }
/// Of the screen alone, for windows of other programs
pub fn dots(h: HWND) -> f32 { unsafe { GetDpiForWindow(h).max(48) as f32 / 96.0 } }
/// Text size under Accessibility in Windows. Everything grows with it, so that all of it still fits together. Not beyond one and a half: then the windows would be larger than small screens.
fn letters() -> f32 { static K: std::sync::LazyLock<f32> = std::sync::LazyLock::new(|| if crate::DRY { 1.0 } else { crate::sys::reg::user_dword(r"Software\Microsoft\Accessibility", "TextScaleFactor").map_or(1.0, |n| n.clamp(100, 150) as f32 / 100.0) }); *K }
pub fn place(h: HWND, r: RECT, after: HWND, flags: SET_WINDOW_POS_FLAGS) { unsafe { let _ = SetWindowPos(h, Some(after), r.left, r.top, r.right - r.left, r.bottom - r.top, flags | SWP_NOACTIVATE); } }
pub fn hide(h: HWND) { unsafe { let _ = ShowWindow(h, SW_HIDE); } }
/// A window that closes itself in the middle of a message would never hear of its own end, and its process would stay without a window. So then it closes right after that message.
pub fn close(h: HWND) { if find(h).is_some_and(|v| v.try_borrow_mut().is_err()) { post(h, END, 0, 0) } else { unsafe { let _ = DestroyWindow(h); } } }
const END: u32 = APP + 191;
/// Window of another process of ours that is there only once. One that is just starting gets a moment. `None`: it hangs or has no window, so there has to be a new one.
pub fn other(class: &str) -> Option<HWND> {
    let class = HSTRING::from(class);
    for _ in 0..25 { if let Ok(h) = unsafe { FindWindowW(&class, None) } && !hangs(h) { return Some(h); } std::thread::sleep(std::time::Duration::from_millis(100)); }
    None
}
pub fn hangs(h: HWND) -> bool { unsafe { IsHungAppWindow(h) }.as_bool() }
pub fn visible(h: HWND) -> bool { unsafe { IsWindowVisible(h).as_bool() } }
pub fn class_of(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn title_of(h: HWND) -> String { let mut b = [0u16; 256]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn rect_of(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } r }
pub fn pointer() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }

/// Mouse position in 96 dpi units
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
    Some(Screen { all: i.rcMonitor, work: i.rcWork, scale: x as f32 / 96.0 * letters(), main: i.dwFlags & 1 != 0 })
}
pub fn screen_of(h: HWND) -> Screen { unsafe { screen(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY)) }.unwrap_or_else(|| screen_at(POINT::default())) }
pub fn screen_of_monitor(m: HMONITOR) -> Screen { screen(m).unwrap_or_else(|| screen_at(POINT::default())) }
pub fn screen_at(p: POINT) -> Screen { unsafe { screen(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY)) }.unwrap_or(Screen { all: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, work: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, scale: 1.0, main: true }) }

pub fn covered(s: &Screen) -> bool { fills(unsafe { GetForegroundWindow() }, s) }
pub fn fills(h: HWND, s: &Screen) -> bool {
    unsafe {
        if h.is_invalid() || h == GetShellWindow() || h == GetDesktopWindow() { return false; }
        let r = rect_of(h);
        (r.left <= s.all.left && r.top <= s.all.top && r.right >= s.all.right && r.bottom >= s.all.bottom || (r.left, r.top) == (s.all.left, s.all.top) && spans(h, s) || sunk(h, s))
            && !matches!(class_of(h).as_str(), "WorkerW" | "Progman" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow") && visible(h)
    }
}

/// Some games in windowed full screen start where the free area starts: as large as the screen, but below the bar, with their lower edge outside. Sometimes they also take off the frame that a window would have, so VALORANT was at -8,5 with a bar of 36: everything between the two corners counts.
pub fn sunk(h: HWND, s: &Screen) -> bool {
    let (r, a, w) = (rect_of(h), s.all, s.work);
    if (r.left, r.top) == (a.left, a.top) || !spans(h, s) { return false; }
    let mut f = RECT::default();
    unsafe { let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut f, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), (96.0 * s.scale) as u32); }
    (a.left + f.left..=w.left).contains(&r.left) && (a.top + f.top..=w.top).contains(&r.top)
}
/// Without a frame and as large as the screen. Unreal takes one line off its window while another one is in front.
fn spans(h: HWND, s: &Screen) -> bool {
    let (r, a) = (rect_of(h), s.all);
    let plain = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & (WS_CAPTION | WS_THICKFRAME).0 == 0;
    plain && r.right - r.left >= a.right - a.left && r.bottom - r.top + 1 >= a.bottom - a.top
}

/// Brings a window of another of our processes here, also from another virtual desktop
pub fn call_over(h: HWND) { focus(h); }
/// SetForegroundWindow only works for the process with the last input, so press an unused key first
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
/// dwExtraInfo of our own key presses
pub const OURS: usize = 0x4142_4C54;
pub fn pressed() -> bool { unsafe { GetKeyState(VK_LBUTTON.0 as i32) < 0 } }
pub fn hand(on: bool) -> PCWSTR { if on { IDC_HAND } else { IDC_ARROW } }
/// State at the time of the current message
pub fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
pub fn down(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }
pub fn hub() -> HWND { unsafe { FindWindowW(w!("Hyper.Hub"), None).unwrap_or_default() } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    /// Full speed as long as the pictures are cheap, and never the whole processor for them
    #[test]
    fn a_slow_pc_draws_fewer_pictures() {
        let ms = |n: f32| std::time::Duration::from_secs_f32(n / 1000.0);
        // Every refresh up to 165 Hz, every second one on faster screens
        for (hz, every) in [(59.94, 1.0), (60.0, 1.0), (120.0, 1.0), (144.0, 1.0), (165.0, 1.0), (240.0, 2.0), (360.0, 3.0), (f32::NAN, 1.0)] {
            let (one, s) = (1.0 / if hz.is_nan() { 60.0 } else { hz }, step(hz).as_secs_f32());
            assert!(s > one * (every - 1.0) && s < one * every - 0.0009, "{hz}");
        }
        assert_eq!((pause(ms(0.0), step(144.0)), pause(ms(3.0), step(144.0))), (step(144.0), step(144.0)));
        for n in [6.0, 10.0, 20.0, 80.0] { assert!(ms(n).as_secs_f32() / pause(ms(n), step(144.0)).as_secs_f32() <= 0.801, "{n}"); }
        assert!((23.0..1001.0).contains(&refresh()));
    }
    /// Draws slowly and ends by the clock, like all our animations
    struct Slow { glide: crate::ui::Glide, drawn: Rc<RefCell<Vec<f32>>> }
    impl View for Slow {
        fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None }
        fn frame(&mut self) -> bool { self.drawn.borrow_mut().push(self.glide.now()); std::thread::sleep(std::time::Duration::from_millis(70)); self.glide.moving() }
    }
    #[test]
    fn a_window_hears_of_its_own_end() {
        struct Brief { me: HWND, heard: Rc<RefCell<u32>> }
        impl View for Brief { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { match m { WM_NULL => { close(self.me); assert!(unsafe { IsWindow(Some(self.me)) }.as_bool(), "not in the middle of a message"); } WM_DESTROY => *self.heard.borrow_mut() += 1, _ => return None } DONE } }
        crate::monkey::apart("end");
        let heard = Rc::new(RefCell::new(0));
        let (h, v) = open(Brief { me: HWND::default(), heard: heard.clone() }, floating("Hyper.Brief")).unwrap();
        v.borrow_mut().me = h;
        unsafe { SendMessageW(h, WM_NULL, None, None); }
        crate::monkey::pump(40);
        assert_eq!((*heard.borrow(), unsafe { IsWindow(Some(h)) }.as_bool()), (1, false));
    }
    /// A thread is ready while its window asks something. The result comes afterwards, in order, and a close that came meanwhile does not run in circles.
    #[test]
    fn nothing_is_lost_while_a_window_asks() {
        struct Asks { me: HWND, heard: Rc<RefCell<Vec<String>>> }
        impl View for Asks { fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> { match m {
            WM_NULL => {
                let h = self.me.0 as isize;
                std::thread::spawn(move || { for s in ["one", "two"] { post(HWND(h as _), APP + 1, Box::into_raw(Box::new(s.to_string())) as usize, 0); } }).join().unwrap();
                close(self.me);
                let ends = Rc::new(Cell::new(0));
                timer(self.me, 7, 60);
                let n = ends.clone();
                run(move |m| { n.set(n.get() + (m.message == END) as u32); if m.message == WM_TIMER { unsafe { PostQuitMessage(0); } } false });
                assert!(ends.get() == 1 && self.heard.borrow().is_empty(), "{} times", ends.get());
            }
            m if m == APP + 1 => self.heard.borrow_mut().push(*unsafe { Box::from_raw(w.0 as *mut String) }),
            _ => return None,
        } DONE } }
        crate::monkey::apart("asks");
        let heard = Rc::new(RefCell::new(vec![]));
        let (h, v) = open(Asks { me: HWND::default(), heard: heard.clone() }, floating("Hyper.Asks")).unwrap();
        v.borrow_mut().me = h;
        unsafe { SendMessageW(h, WM_NULL, None, None); }
        crate::monkey::pump(40);
        assert_eq!((heard.borrow().clone(), unsafe { IsWindow(Some(h)) }.as_bool()), (vec!["one".to_string(), "two".into()], false));
    }
    /// The taskbar, Task Manager or the dock close a window that is just asking something: it stays, with what is not saved in it, and hears of it afterwards, once
    #[test]
    fn a_close_waits_for_the_answer() {
        struct Asks { me: HWND, heard: Rc<RefCell<Vec<u32>>>, there: Rc<Cell<bool>> }
        impl View for Asks { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { match m {
            WM_NULL => {
                for _ in 0..2 { post(self.me, WM_CLOSE, 0, 0); }
                timer(self.me, 7, 60);
                run(|m| { if m.message == WM_TIMER { unsafe { PostQuitMessage(0); } } false });
                stop(self.me, 7);
                self.there.set(unsafe { IsWindow(Some(self.me)) }.as_bool());
            }
            WM_CLOSE | WM_DESTROY => { self.heard.borrow_mut().push(m); return None; }
            _ => return None,
        } DONE } }
        crate::monkey::apart("askclose");
        let (heard, there) = (Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(false)));
        let (h, v) = open(Asks { me: HWND::default(), heard: heard.clone(), there: there.clone() }, floating("Hyper.AskClose")).unwrap();
        v.borrow_mut().me = h;
        unsafe { SendMessageW(h, WM_NULL, None, None); }
        assert!(there.get(), "gone in the middle of its question");
        crate::monkey::pump(40);
        assert_eq!((heard.borrow().clone(), unsafe { IsWindow(Some(h)) }.as_bool()), (vec![WM_CLOSE, WM_DESTROY], false));
    }
    /// Another program has sent the message in which the window asks: what its own threads post meanwhile still counts
    #[test]
    fn nothing_is_lost_while_another_program_waits() {
        struct Asks { me: HWND, heard: Rc<RefCell<Vec<usize>>>, frames: Rc<Cell<u32>> }
        impl View for Asks { fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> { match m {
            WM_NULL => {
                animate(self.me);
                for n in 1..4 { post(self.me, APP + 1, n, 0); }
                timer(self.me, 7, 300);
                let n = self.frames.clone();
                run(move |m| { n.set(n.get() + 1); if m.message == WM_TIMER { unsafe { PostQuitMessage(0); } } false });
                stop(self.me, 7);
            }
            m if m == APP + 1 => self.heard.borrow_mut().push(w.0),
            _ => return None,
        } DONE } fn frame(&mut self) -> bool { false } }
        crate::monkey::apart("askother");
        let (heard, frames) = (Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(0)));
        let (h, v) = open(Asks { me: HWND::default(), heard: heard.clone(), frames }, floating("Hyper.AskOther")).unwrap();
        v.borrow_mut().me = h;
        let key = h.0 as isize;
        let other = std::thread::spawn(move || unsafe { SendMessageW(HWND(key as _), WM_NULL, None, None); });
        while !other.is_finished() { crate::monkey::pump(5); }
        crate::monkey::pump(40);
        assert_eq!(*heard.borrow(), [1, 2, 3]);
        close(h);
    }
    #[test]
    fn the_last_picture_is_the_end() {
        crate::monkey::apart("lastpicture");
        let drawn = Rc::new(RefCell::new(vec![]));
        let mut glide = crate::ui::Glide::at(0.0);
        glide.go(1.0, 150.0);
        let style = Style { class: "Hyper.SlowTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: 50, bottom: 50 }, owner: None };
        let (h, _v) = open(Slow { glide, drawn: drawn.clone() }, style).unwrap();
        animate(h);
        timer(h, 1, 800);
        run(|m| { if m.message == WM_TIMER { unsafe { PostQuitMessage(0); } } false });
        let l = drawn.borrow().clone();
        println!("{l:?}");
        assert!(*l.last().unwrap() == 1.0 && l.len() <= 5, "the end is drawn, and nothing after it: {l:?}");
        close(h);
    }
}
