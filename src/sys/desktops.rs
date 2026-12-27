//! The desktops of Windows. Which one is in use stands in the registry; changing goes through Windows' own keys, the only public way.
use crate::{config::cfg, ui::win};
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*, Threading::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{BSTR, Interface},
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

#[derive(Default)]
struct State { hub: isize, message: u32, key: Option<super::reg::Key>, event: HANDLE, waiting: HANDLE, count: usize, now: usize, claimed: bool, selecting: bool, held: u16, went: Option<Instant>, asked: Vec<u16>, label: isize, label_at: Option<Instant>, label_box: RECT, sure: bool, closing: bool, home: usize, steps: u32, sent: Option<Instant> }
thread_local!(static S: RefCell<State> = RefCell::default());

/// `message` comes to `hub` after each change, with 0 in it. Other numbers are answers for `heard`.
pub fn begin(hub: HWND, message: u32) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        (s.hub, s.message, s.count) = (hub.0 as isize, message, 1);
        s.key = super::reg::open(super::reg::Root::User, KEY, KEY_READ | KEY_NOTIFY);
        s.event = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();
    });
    read();
}

// Asks to be told about the next change, and only the next: the waiting costs nothing.
fn wait() {
    extern "system" fn rang(c: *mut core::ffi::c_void, _: u8) { let (h, m) = *unsafe { Box::from_raw(c as *mut (isize, u32)) }; win::post(HWND(h as _), m, 0, 0); }
    S.with(|s| {
        let mut s = s.borrow_mut();
        let old = std::mem::take(&mut s.waiting);
        let Some(k) = &s.key else { return };
        unsafe {
            // One that has rung still has to be given back
            if !old.is_invalid() { let _ = UnregisterWait(old); }
            if RegNotifyChangeKeyValue(k.0, false, REG_NOTIFY_CHANGE_LAST_SET, Some(s.event), true).is_err() { return; }
            let to = Box::into_raw(Box::new((s.hub, s.message)));
            let mut h = HANDLE::default();
            if RegisterWaitForSingleObject(&mut h, s.event, Some(rang), Some(to as _), INFINITE, WT_EXECUTEONLYONCE).is_err() { drop(Box::from_raw(to)); } else { s.waiting = h; }
        }
    });
}

fn read() {
    wait();
    use super::reg::{Root, read};
    let (all, one) = (read(Root::User, KEY, "VirtualDesktopIDs"), read(Root::User, KEY, "CurrentVirtualDesktop"));
    S.with(|s| {
        let mut s = s.borrow_mut();
        let all = all.map(|r| r.data).unwrap_or_default();
        s.count = (all.len() / 16).max(1);
        let at = one.and_then(|o| all.chunks_exact(16).position(|c| c == o.data));
        // For a moment after one has closed, the closed one is still named as the one in use
        s.sure = at.is_some();
        s.now = at.unwrap_or(s.now.min(s.count - 1));
    });
}
pub fn count() -> usize { S.with(|s| s.borrow().count) }
pub fn now() -> usize { S.with(|s| s.borrow().now) }

// ---- which desktop a window is on

fn manager() -> windows::core::Result<windows::Win32::UI::Shell::IVirtualDesktopManager> { unsafe { CoCreateInstance(&windows::Win32::UI::Shell::VirtualDesktopManager, None, CLSCTX_ALL) } }
/// On the desktop in use, or on none, which counts as here.
pub fn is_here(h: HWND) -> bool { if crate::DRY { return true; } manager().and_then(|m| unsafe { m.IsWindowOnCurrentVirtualDesktop(h) }).map_or(true, |b| b.as_bool()) }
/// It has a desktop, and that is another one. Apps that Windows keeps asleep are hidden in the same way, but have none.
pub fn is_away(h: HWND) -> bool { manager().is_ok_and(|m| unsafe { m.IsWindowOnCurrentVirtualDesktop(h).is_ok_and(|b| !b.as_bool()) && m.GetWindowDesktopId(h).is_ok_and(|g| g != windows::core::GUID::zeroed()) }) }
/// Brings a window of this process to the desktop in use. Windows does that for nobody else's.
pub fn come(h: HWND) {
    if crate::DRY || is_here(h) { return; }
    let Some(now) = super::reg::read(super::reg::Root::User, KEY, "CurrentVirtualDesktop").and_then(|r| <[u8; 16]>::try_from(r.data).ok()) else { return };
    // As the registry has it: the bytes of a GUID as they lie in memory
    let id: windows::core::GUID = unsafe { std::mem::transmute(now) };
    if let Err(e) = manager().and_then(|m| unsafe { m.MoveWindowToDesktop(h, &id) }) { crate::log(&format!("another desktop: {}", e.message())); }
}

/// Windows drops sent keys while a program with administrator rights is in front.
fn admin_in_front() -> bool {
    unsafe {
        let id = super::windows::process_of(GetForegroundWindow());
        if id == 0 { return false; }
        match OpenProcess(PROCESS_QUERY_INFORMATION, false, id) { Ok(p) => { let _ = CloseHandle(p); false } Err(_) => true }
    }
}

fn press(key: VIRTUAL_KEY, times: usize, control: bool) {
    unsafe {
        // Only while Windows listens for them. Otherwise, as when Explorer starts again, they would reach the program in front.
        let m = if control { MOD_WIN | MOD_CONTROL } else { MOD_WIN };
        if RegisterHotKey(None, 1, m, key.0 as u32).is_ok() { let _ = UnregisterHotKey(None, 1); return; }
        if win::down(VK_MENU) { return; }
        if admin_in_front() {
            let _ = SetForegroundWindow(GetShellWindow());
            for _ in 0..60 { if !admin_in_front() { break; } std::thread::sleep(Duration::from_millis(5)); }
            if admin_in_front() { return; }
        }
    }
    let shifts: Vec<_> = [VK_LSHIFT, VK_RSHIFT].into_iter().filter(|k| win::down(*k)).collect();
    let mut k: Vec<(VIRTUAL_KEY, bool)> = shifts.iter().map(|s| (*s, true)).collect();
    let held = win::down(key);
    if control { k.push((VK_LCONTROL, false)); }
    k.push((VK_LWIN, false));
    for _ in 0..times { k.extend([(key, false), (key, true)]); }
    k.push((VK_LWIN, true));
    if control { k.push((VK_LCONTROL, true)); }
    k.extend(shifts.iter().map(|s| (*s, false)));
    if held && !shifts.is_empty() { k.push((key, false)); }
    hide_label();
    win::keys(&k);
}

pub fn go(to: usize) {
    let (n, at) = (count(), now());
    if to >= n { press(VK_D, to - n + 1, true); } else if to != at { press(if to > at { VK_RIGHT } else { VK_LEFT }, to.abs_diff(at), true); }
}
pub fn close() { if count() > 1 { press(VK_F4, 1, true); } }
pub fn overview() { press(VK_TAB, 1, false); }

// ---- Shift and an arrow

const STEP: usize = 1;
const SELECT: usize = 2;
pub const HOTKEYS: [i32; 2] = [0x25, 0x27];
const LABEL: usize = 903;
const LIMIT: usize = 904;
const CLEAR: i32 = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as i32;

// ---- the name of the desktop, which Windows shows at the bottom for two seconds after a change

/// The same window of Windows shows the volume and flight mode. So it is made clear only for the name, and given back as soon as it closes or takes another size: then something else is in it.
fn label_clear(h: HWND, on: bool) {
    unsafe {
        let style = GetWindowLongW(h, GWL_EXSTYLE);
        if style == 0 || on == (style & WS_EX_LAYERED.0 as i32 != 0) { return; }
        SetWindowLongW(h, GWL_EXSTYLE, if on { style | CLEAR } else { style & !CLEAR });
        if on { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA); }
    }
}
/// Explorer makes it with the first change. The others of its class are Alt+Tab and the view of all desktops.
fn label_window() -> HWND {
    let mut at = None;
    while let Ok(h) = unsafe { FindWindowExW(None, at, windows::core::w!("XamlExplorerHostIslandWindow"), None) } {
        if unsafe { GetWindowTextLengthW(h) == 0 && GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_NOACTIVATE.0 as i32 != 0 } { return h; }
        at = Some(h);
    }
    HWND::default()
}
fn label_step() {
    let (mut h, at, old, hub) = S.with(|s| { let s = s.borrow(); (HWND(s.label as _), s.label_at, s.label_box, HWND(s.hub as _)) });
    let Some(at) = at else { return win::stop(hub, LABEL) };
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            h = label_window();
            if !h.is_invalid() { label_clear(h, true); }
            S.with(|s| s.borrow_mut().label = h.0 as isize);
        }
        let (since, now) = (at.elapsed().as_millis(), win::rect_of(h));
        if since < 150 { S.with(|s| s.borrow_mut().label_box = now); } // still finding its size
        else if since > 3000 || now != old || (since > 400 && !win::visible(h)) { label_back(); }
    }
}
fn label_back() { let (h, hub) = S.with(|s| { let mut s = s.borrow_mut(); s.label_at = None; (HWND(s.label as _), HWND(s.hub as _)) }); win::stop(hub, LABEL); if !h.is_invalid() { label_clear(h, false); } }
fn hide_label() {
    if cfg().on("desk_label") { return; }
    let (h, hub) = S.with(|s| { let mut s = s.borrow_mut(); s.label_at = Some(Instant::now()); (HWND(s.label as _), HWND(s.hub as _)) });
    if unsafe { IsWindow(Some(h)).as_bool() } { label_clear(h, true); }
    label_step();
    unsafe { SetTimer(Some(hub), LABEL, 30, None); }
}

// ---- not more desktops than wanted

pub fn limit() -> usize { cfg().get("desk_limit").parse().unwrap_or(64) }
/// Places on the bar: also those that are not a desktop yet, if the user wants a fixed number.
pub fn places() -> usize { let l = limit(); if l > 4 { count() } else { l.max(count()) } }

/// Closes from the last one on, so the first ones stay. Their windows move to the one before.
pub fn keep() {
    let (many, last) = (count() > limit(), now() + 1 == count());
    let (closing, sure, hub) = S.with(|s| { let s = s.borrow(); (s.closing, s.sure, HWND(s.hub as _)) });
    if !many && !closing { return; }
    if !closing { S.with(|s| { let mut s = s.borrow_mut(); (s.closing, s.steps, s.sent) = (true, 0, Some(Instant::now())); }); unsafe { SetTimer(Some(hub), LIMIT, 50, None); } }
    if !sure { return; }
    let (home, steps, sent) = S.with(|s| { let mut s = s.borrow_mut(); if !many { s.home = s.home.min(s.count - 1); } (s.home, s.steps, s.sent) });
    if (!many && now() == home) || steps > 70 { win::stop(hub, LIMIT); S.with(|s| s.borrow_mut().closing = false); return; }
    // One that was just opened goes at once. Anything else waits until Windows has finished its slide: keys sent before that wait in line, and come through when nobody expects them
    let sliding = || unsafe { FindWindowW(windows::core::w!("VirtualDesktopHotkeySwitcher"), None) }.is_ok_and(win::visible);
    if (steps > 0 || !many || !last) && (sent.is_some_and(|t| t.elapsed().as_millis() < 250) || sliding()) { return; }
    S.with(|s| { let mut s = s.borrow_mut(); s.steps += 1; s.sent = Some(Instant::now()); });
    if !many { go(home) } else if last { close() } else { go(count() - 1) }
}

const HELD: usize = 901;
const SHIFT: usize = 902;

/// Takes or gives back the two keys. Not while a game or video fills the screen.
pub fn claim(wanted: bool) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        let on = wanted && !s.selecting && cfg().on("key_desks");
        if on == s.claimed { return; }
        s.claimed = on;
        let h = HWND(s.hub as _);
        for k in HOTKEYS { unsafe { let _ = if on { RegisterHotKey(Some(h), k, MOD_SHIFT, k as u32) } else { UnregisterHotKey(Some(h), k) }; } }
    });
}

fn step(key: u16) {
    let hub = S.with(|s| { let mut s = s.borrow_mut(); s.held = key; s.went = Some(Instant::now()); HWND(s.hub as _) });
    win::timer(hub, HELD, 20);
    let (n, at) = (places(), now());
    if key == VK_RIGHT.0 && at + 1 < n { go(at + 1) } else if key == VK_LEFT.0 && at > 0 { go(at - 1) }
}

/// Timers of this module. `true`: it was one of them.
pub fn tick(id: usize) -> bool {
    let hub = S.with(|s| HWND(s.borrow().hub as _));
    match id {
        HELD => { let k = S.with(|s| s.borrow().held); if !win::down(VIRTUAL_KEY(k)) { S.with(|s| s.borrow_mut().held = 0); win::stop(hub, HELD); } }
        SHIFT => if !win::down(VK_SHIFT) { win::stop(hub, SHIFT); S.with(|s| s.borrow_mut().selecting = false); claim(true); },
        LABEL => label_step(),
        LIMIT => keep(),
        _ => return false,
    }
    true
}

// Hands the keys on to the program in front, and leaves the next ones to it until Shift is let go.
fn select(keys: Vec<u16>) {
    S.with(|s| s.borrow_mut().selecting = true);
    claim(false);
    let shift = win::down(VK_SHIFT);
    let mut k = vec![];
    if !shift { k.push((VK_LSHIFT, false)); }
    for a in keys { k.extend([(VIRTUAL_KEY(a), false), (VIRTUAL_KEY(a), true)]); }
    if !shift { k.push((VK_LSHIFT, true)); }
    win::keys(&k);
    win::timer(S.with(|s| HWND(s.borrow().hub as _)), SHIFT, 30);
}

pub fn hotkey(key: u16) {
    let (held, selecting, recent, waiting) = S.with(|s| { let s = s.borrow(); (s.held, s.selecting, s.went.is_some_and(|w| w.elapsed() < Duration::from_millis(1500)), !s.asked.is_empty()) });
    if key == held { return; }
    if selecting { return select(vec![key]); }
    let terminal = matches!(win::class_of(unsafe { GetForegroundWindow() }).as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS");
    if terminal || recent || admin_in_front() { return step(key); }
    S.with(|s| s.borrow_mut().asked.push(key));
    if waiting { return; }
    let (hub, m) = S.with(|s| { let s = s.borrow(); (s.hub, s.message) });
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        win::post(HWND(hub as _), m, if in_text().unwrap_or(false) { SELECT } else { STEP }, 0);
        CoUninitialize();
    });
}

/// Whether Shift and an arrow would select something: the keyboard is in a text field, and that is not empty.
fn in_text() -> windows::core::Result<bool> {
    unsafe {
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let _ = GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), None), &mut i);
        // Asked what is in a field, a browser describes its whole page from then on, which costs memory for good. Its text cursor is free to ask for.
        if win::class_of(i.hwndFocus).starts_with("Chrome_WidgetWin") {
            let mut c: Option<IAccessible> = None;
            AccessibleObjectFromWindow(i.hwndFocus, OBJID_CARET.0 as u32, &IAccessible::IID, &mut c as *mut _ as _)?;
            let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
            c.ok_or(E_FAIL)?.accLocation(&mut x, &mut y, &mut w, &mut h, &windows::Win32::System::Variant::VARIANT::from(0i32))?;
            return Ok(h > 0);
        }
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetConnectionTimeout(300)?;
        ui.SetTransactionTimeout(300)?;
        let at = ui.GetFocusedElement()?;
        let kind = at.CurrentControlType()?;
        if kind != UIA_EditControlTypeId && kind != UIA_DocumentControlTypeId && kind != UIA_ComboBoxControlTypeId { return Ok(false); }
        let value = at.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
        if kind == UIA_DocumentControlTypeId && value.as_ref().is_ok_and(|v| v.CurrentIsReadOnly().is_ok_and(|b| b.as_bool())) { return Ok(false); }
        let words = |b: BSTR| String::from_utf16_lossy(&b).chars().any(|c| c > ' ' && !matches!(c, '\u{A0}' | '\u{200B}' | '\u{FEFF}' | '\u{FFFC}'));
        if let Ok(t) = at.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|t| t.DocumentRange()?.GetText(64)) { return Ok(words(t)); }
        Ok(value.and_then(|v| v.CurrentValue()).is_ok_and(words))
    }
}

/// The message given to `begin`. `true`: the desktops have changed.
pub fn heard(what: usize) -> bool {
    if what == 0 {
        let was = (count(), now());
        read();
        let new = (count(), now());
        if was.1 != new.1 { hide_label(); }
        // One was added: afterwards back to where that was done
        let closing = S.with(|s| { let mut s = s.borrow_mut(); if !s.closing { s.home = if new.0 > was.0 { was.1 } else { new.1 }; } s.closing });
        keep();
        return was != new || closing;
    }
    let keys = S.with(|s| std::mem::take(&mut s.borrow_mut().asked));
    if let Some(k) = keys.first() { if what == SELECT { select(keys); } else { step(*k); } }
    false
}

pub fn end() { claim(false); label_back(); S.with(|s| s.borrow_mut().key = None); }
