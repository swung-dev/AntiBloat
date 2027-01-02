//! One desktop. Windows can have several, and a window on another one is out of sight and out of reach. Nothing here shows or switches them: extra ones are closed, and Windows moves their windows over. There is no public API for that, only Windows' own shortcuts.
use crate::ui::win;
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
const LIMIT: usize = 904;

#[derive(Default)]
struct State { hub: isize, message: u32, key: Option<super::reg::Key>, event: HANDLE, waiting: HANDLE, count: usize, now: usize, /** The registry knows the current one */ sure: bool, closing: bool, steps: u32, /** Keys sent, and all looks */ looks: u32, sent: Option<Instant>, /** Something is in full screen, so no keys are sent */ rests: bool }
thread_local!(static S: RefCell<State> = RefCell::default());

/// `message`: something changed, see `heard`
pub fn begin(hub: HWND, message: u32) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        (s.hub, s.message, s.count) = (hub.0 as isize, message, 1);
        s.key = super::reg::open(super::reg::Root::User, KEY, KEY_READ | KEY_NOTIFY);
        s.event = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();
    });
    read();
}

// RegNotifyChangeKeyValue fires once per call
fn wait() {
    extern "system" fn rang(c: *mut core::ffi::c_void, _: u8) { let (h, m) = *unsafe { Box::from_raw(c as *mut (isize, u32)) }; win::post(HWND(h as _), m, 0, 0); }
    S.with(|s| {
        let mut s = s.borrow_mut();
        let old = std::mem::take(&mut s.waiting);
        let Some(k) = &s.key else { return };
        unsafe {
            if !old.is_invalid() { let _ = UnregisterWait(old); }
            if RegNotifyChangeKeyValue(k.0, false, REG_NOTIFY_CHANGE_LAST_SET, Some(s.event), true).is_err() { return; }
            let to = Box::into_raw(Box::new((s.hub, s.message)));
            let mut h = HANDLE::default();
            if RegisterWaitForSingleObject(&mut h, s.event, Some(rang), Some(to as _), INFINITE, WT_EXECUTEONLYONCE).is_err() { drop(Box::from_raw(to)); } else { s.waiting = h; }
        }
    });
}

/// How many there are, and the current one if the registry knows it. Right after closing one it still names that.
fn places(all: &[u8], one: Option<&[u8]>) -> (usize, Option<usize>) { ((all.len() / 16).max(1), one.and_then(|o| all.chunks_exact(16).position(|c| c == o))) }
fn read() {
    wait();
    use super::reg::{Root, read};
    // Windows 10 writes down the current one for each session
    let mut session = 0;
    unsafe { let _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(GetCurrentProcessId(), &mut session); }
    let old = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{session}\VirtualDesktops");
    let (all, one) = (read(Root::User, KEY, "VirtualDesktopIDs").map(|r| r.data).unwrap_or_default(), read(Root::User, KEY, "CurrentVirtualDesktop").or_else(|| read(Root::User, &old, "CurrentVirtualDesktop")).map(|r| r.data));
    let (count, at) = places(&all, one.as_deref());
    S.with(|s| { let mut s = s.borrow_mut(); (s.count, s.sure, s.now) = (count, at.is_some(), at.unwrap_or(s.now.min(count - 1))); });
}

/// Windows ignores keys that come while a program with administrator rights is in front
fn admin_in_front() -> bool {
    unsafe {
        let id = super::windows::process_of(GetForegroundWindow());
        if id == 0 { return false; }
        match OpenProcess(PROCESS_QUERY_INFORMATION, false, id) { Ok(p) => { let _ = CloseHandle(p); false } Err(_) => true }
    }
}

fn press(key: VIRTUAL_KEY, times: usize) {
    unsafe {
        // If the hotkey can be registered, Explorer isn't listening and the keys would reach the active program
        if RegisterHotKey(None, 1, MOD_WIN | MOD_CONTROL, key.0 as u32).is_ok() { let _ = UnregisterHotKey(None, 1); return; }
        // Somebody is typing a shortcut. It is tried again a moment later.
        if [VK_MENU, VK_SHIFT, VK_CONTROL, VK_LWIN, VK_RWIN].into_iter().any(win::down) { return; }
        if admin_in_front() {
            let _ = SetForegroundWindow(GetShellWindow());
            for _ in 0..60 { if !admin_in_front() { break; } std::thread::sleep(Duration::from_millis(5)); }
            if admin_in_front() { return; }
        }
    }
    let mut k = vec![(VK_LCONTROL, false), (VK_LWIN, false)];
    for _ in 0..times { k.extend([(key, false), (key, true)]); }
    k.extend([(VK_LWIN, true), (VK_LCONTROL, true)]);
    win::keys(&k);
}

/// Closes extra desktops from the end, so that nothing is left behind on them
pub fn keep() {
    // Windows may never say which one is current, and this must end some time: after 20 seconds
    let (many, last, closing, rests, sure, over, sent, hub) = S.with(|s| { let mut s = s.borrow_mut(); s.looks += 1; (s.count > 1, s.now + 1 == s.count, s.closing, s.rests, s.sure, s.steps > 70 || s.looks > 400, s.sent, HWND(s.hub as _)) });
    if crate::DRY || hub.is_invalid() || !many && !closing { return; }
    if !many || rests || over { win::stop(hub, LIMIT); return S.with(|s| { let mut s = s.borrow_mut(); (s.closing, s.steps, s.looks) = (false, 0, 0); }); }
    if !closing { S.with(|s| { let mut s = s.borrow_mut(); (s.closing, s.steps, s.looks) = (true, 0, 0); }); win::timer(hub, LIMIT, 50); }
    // Wait for the slide animation, keys sent before are queued
    let sliding = || unsafe { FindWindowW(windows::core::w!("VirtualDesktopHotkeySwitcher"), None) }.is_ok_and(win::visible);
    if !sure || sent.is_some_and(|t| t.elapsed().as_millis() < 250) || sliding() { return; }
    let away = S.with(|s| { let mut s = s.borrow_mut(); s.steps += 1; s.sent = Some(Instant::now()); s.count - 1 - s.now });
    if last { press(VK_F4, 1) } else { press(VK_RIGHT, away) }
}
/// `on`: something is in full screen. A game gets no keys from here, the desktops wait until it is over.
pub fn rest(on: bool) { if S.with(|s| std::mem::replace(&mut s.borrow_mut().rests, on)) != on || !on { keep(); } }
pub fn tick(id: usize) { if id == LIMIT { read(); keep(); } }
/// `true`: the windows in sight are others now
pub fn heard() -> bool {
    let at = || S.with(|s| { let s = s.borrow(); (s.count, s.now) });
    let was = at();
    read();
    keep();
    was != at()
}
pub fn end() { S.with(|s| s.borrow_mut().key = None); }

#[cfg(test)]
mod tests {
    use super::places;
    #[test]
    fn counts_and_finds() {
        let all: Vec<u8> = (0..48u8).collect();
        assert_eq!(places(&all, Some(&all[16..32])), (3, Some(1)));
        assert_eq!(places(&all, Some(&[9; 16])), (3, None), "just closed, and still named");
        assert_eq!((places(&[], None), places(&all[..16], Some(&all[..16]))), ((1, None), (1, Some(0))));
    }
}
