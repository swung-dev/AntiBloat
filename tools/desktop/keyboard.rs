//! Low level keyboard hook on its own thread, so typing never waits for the UI. Only there while a key is ours.
use super::{LAUNCHER, PANEL};
use crate::ui::win::{self, OURS};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::{Foundation::*, System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static HUB: AtomicIsize = AtomicIsize::new(0);
static ALONE: AtomicBool = AtomicBool::new(false); // the Windows key is down and nothing else was pressed since
static DOWN: AtomicBool = AtomicBool::new(false);
static START: AtomicBool = AtomicBool::new(false);
static WIN_A: AtomicBool = AtomicBool::new(false);
static TASKS: AtomicBool = AtomicBool::new(false);
static WIN_V: AtomicBool = AtomicBool::new(false);
static WIN_TAB: AtomicBool = AtomicBool::new(false);
static WIN_N: AtomicBool = AtomicBool::new(false);
static WIN_R: AtomicBool = AtomicBool::new(false);
static ALT_TAB: AtomicBool = AtomicBool::new(false);
static PRINT: AtomicBool = AtomicBool::new(false);
static SNIP: AtomicBool = AtomicBool::new(false);
static TABS: AtomicBool = AtomicBool::new(false); // Alt is held and Tab was pressed
static VOLUME: AtomicBool = AtomicBool::new(false);
static RESTS: AtomicBool = AtomicBool::new(false); // a game or a film has the screen
static HELD: AtomicBool = AtomicBool::new(false); // Esc
/// The thread with the hook, 0: there is none
static RUNS: AtomicU32 = AtomicU32::new(0);

pub fn begin(hub: HWND) { HUB.store(hub.0 as isize, Relaxed); }
pub fn windows(win_tab: bool, alt_tab: bool, print: bool, win_n: bool, win_r: bool) { WIN_R.store(win_r, Relaxed); WIN_TAB.store(win_tab, Relaxed); ALT_TAB.store(alt_tab, Relaxed); PRINT.store(print, Relaxed); WIN_N.store(win_n, Relaxed); hook(); }
/// Win + Shift + S
pub fn snip(on: bool) { SNIP.store(on, Relaxed); hook(); }
pub fn rest(on: bool) { RESTS.store(on, Relaxed); }
pub fn want(start: bool, win_a: bool, tasks: bool, win_v: bool, volume: bool) {
    WIN_V.store(win_v, Relaxed);
    VOLUME.store(volume, Relaxed);
    TASKS.store(tasks, Relaxed);
    START.store(start, Relaxed);
    WIN_A.store(win_a, Relaxed);
    hook();
}
static ALL: [&AtomicBool; 11] = [&START, &WIN_A, &TASKS, &WIN_V, &VOLUME, &WIN_TAB, &ALT_TAB, &PRINT, &WIN_N, &WIN_R, &SNIP];
fn wanted() -> bool { ALL.iter().any(|k| k.load(Relaxed)) }
/// Begins or ends it, as the keys above say
fn hook() {
    if crate::DRY { return; }
    if !wanted() { return quit(); }
    // 1: the thread is on its way
    if RUNS.compare_exchange(0, 1, Relaxed, Relaxed).is_err() { return; }
    let r = std::thread::Builder::new().stack_size(128 << 10).spawn(|| unsafe {
        let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), None, 0) else { RUNS.store(0, Relaxed); return crate::log("no keyboard hook") };
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // makes the queue for `quit`
        RUNS.store(GetCurrentThreadId(), Relaxed);
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        let _ = UnhookWindowsHookEx(h);
        RUNS.store(0, Relaxed);
        if wanted() { hook(); }
    });
    if r.is_err() { RUNS.store(0, Relaxed); }
}
fn quit() { let t = RUNS.load(Relaxed); if t > 1 { unsafe { let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)); } } }
/// Gives the keys back
pub fn end() { for k in ALL { k.store(false, Relaxed); } quit(); }
/// Windows takes a hook away without a word when the PC was too busy to answer in time, as it often is when it wakes up. So there is a new one then.
pub fn again() { if RUNS.load(Relaxed) > 1 { quit(); } else { hook(); } }
/// The Windows key is held. After Win + L nobody hears that it was let go, so Windows is asked as well, or the next letters would be taken for shortcuts.
fn held() -> bool { DOWN.load(Relaxed) && { let is = win::down(VK_LWIN) || win::down(VK_RWIN); if !is { DOWN.store(false, Relaxed); ALONE.store(false, Relaxed); } is } }

extern "system" fn key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && wanted() {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            let (vk, up) = (VIRTUAL_KEY(k.vkCode as u16), matches!(w.0 as u32, WM_KEYUP | WM_SYSKEYUP));
            if k.dwExtraInfo != OURS {
                // Started here, so it works even if the shell hangs
                if vk == VK_ESCAPE {
                    // Ignore auto-repeat
                    let first = !up && !HELD.load(Relaxed);
                    HELD.store(!up, Relaxed);
                    if !up && TASKS.load(Relaxed) && win::down(VK_CONTROL) && win::down(VK_SHIFT) && !win::down(VK_MENU) { if first { crate::sys::ourselves("--tasks"); } return LRESULT(1); }
                }
                if vk == VK_SNAPSHOT && PRINT.load(Relaxed) && !win::down(VK_MENU) && !held() { if !up { win::post(HWND(HUB.load(Relaxed) as _), super::CAPTURE, 0, 1); } return LRESULT(1); }
                if vk == VK_TAB && ALT_TAB.load(Relaxed) && k.flags.contains(LLKHF_ALTDOWN) && !RESTS.load(Relaxed) && !win::down(VK_CONTROL) {
                    // Send an unused key, otherwise the active window opens its menu on Alt
                    if !up { if !TABS.swap(true, Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); } win::post(HWND(HUB.load(Relaxed) as _), super::OVERVIEW, if win::down(VK_SHIFT) { super::overview::BACK } else { super::overview::ON }, 0); }
                    return LRESULT(1);
                }
                if up && matches!(vk, VK_MENU | VK_LMENU | VK_RMENU) && TABS.swap(false, Relaxed) { win::post(HWND(HUB.load(Relaxed) as _), super::OVERVIEW, super::overview::CHOOSE, 0); }
                // Swallowed, so Windows doesn't show its volume overlay
                if matches!(vk, VK_VOLUME_MUTE | VK_VOLUME_DOWN | VK_VOLUME_UP) && VOLUME.load(Relaxed) && !RESTS.load(Relaxed) {
                    if !up { win::post(HWND(HUB.load(Relaxed) as _), super::KEYVOL, match vk { VK_VOLUME_MUTE => 0, VK_VOLUME_DOWN => 1, _ => 2 }, 0); }
                    return LRESULT(1);
                }
                if vk == VK_LWIN || vk == VK_RWIN {
                    if !up { if !DOWN.swap(true, Relaxed) { ALONE.store(!win::down(VK_CONTROL) && !win::down(VK_MENU) && !win::down(VK_SHIFT), Relaxed); } }
                    else {
                        DOWN.store(false, Relaxed);
                        // Send another key, so Windows' Start doesn't open
                        if ALONE.swap(false, Relaxed) && START.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true), (vk, true)]); win::post(HWND(HUB.load(Relaxed) as _), LAUNCHER, 0, 0); return LRESULT(1); }
                    }
                } else if !up {
                    ALONE.store(false, Relaxed);
                    let win = held();
                    // There is one desktop, so nothing makes a second one or switches
                    if win && matches!(vk, VK_D | VK_LEFT | VK_RIGHT | VK_F4) && win::down(VK_CONTROL) && !win::down(VK_SHIFT) && !win::down(VK_MENU) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); return LRESULT(1); }
                    if win && vk == VK_A && WIN_A.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), PANEL, 0, 0); return LRESULT(1); }
                    if win && vk == VK_TAB && WIN_TAB.load(Relaxed) && !win::down(VK_CONTROL) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::OVERVIEW, super::overview::TOGGLE, 0); return LRESULT(1); }
                    if win && vk == VK_S && SNIP.load(Relaxed) && win::down(VK_SHIFT) && !win::down(VK_CONTROL) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::CAPTURE, 0, 1); return LRESULT(1); }
                    if win && vk == VK_N && WIN_N.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::NOTE, 0, 0); return LRESULT(1); }
                    if win && vk == VK_R && WIN_R.load(Relaxed) && !win::down(VK_CONTROL) && !win::down(VK_SHIFT) && !win::down(VK_MENU) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::RUN, 0, 0); return LRESULT(1); }
                    if win && vk == VK_V && WIN_V.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), LAUNCHER, 2, 0); return LRESULT(1); }
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn press(vk: VIRTUAL_KEY, up: bool) -> isize { let k = KBDLLHOOKSTRUCT { vkCode: vk.0 as u32, ..Default::default() }; key(HC_ACTION as i32, WPARAM(if up { WM_KEYUP } else { WM_KEYDOWN } as usize), LPARAM(&k as *const _ as isize)).0 }
    /// Win + L locks the PC, and the Windows key is let go where nobody hears it. The first letters after that are letters.
    #[test]
    fn letters_after_the_lock_are_letters() {
        for k in [&START, &WIN_A, &WIN_V, &WIN_N, &WIN_R] { k.store(true, Relaxed); }
        press(VK_LWIN, false);
        assert!(DOWN.load(Relaxed));
        // Nobody holds the key now, as after the lock
        for k in [VK_A, VK_V, VK_N, VK_R] { assert_eq!(press(k, false), 0, "{k:?} was taken away"); }
        assert!(!DOWN.load(Relaxed) && !ALONE.load(Relaxed));
        for k in [&START, &WIN_A, &WIN_V, &WIN_N, &WIN_R] { k.store(false, Relaxed); }
        assert!(!wanted());
    }
}
