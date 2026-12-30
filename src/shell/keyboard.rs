//! Low level keyboard hook on its own thread, so typing never waits for the UI.
use super::{LAUNCHER, PANEL};
use crate::ui::win::{self, OURS};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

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
static RUNS: AtomicBool = AtomicBool::new(false);

pub fn begin(hub: HWND) { HUB.store(hub.0 as isize, Relaxed); }
pub fn windows(win_tab: bool, alt_tab: bool, print: bool, win_n: bool, win_r: bool) { WIN_R.store(win_r, Relaxed); WIN_TAB.store(win_tab, Relaxed); ALT_TAB.store(alt_tab, Relaxed); PRINT.store(print, Relaxed); WIN_N.store(win_n, Relaxed); if win_tab || alt_tab || print || win_n || win_r { hook(); } }
/// Win + Shift + S
pub fn snip(on: bool) { SNIP.store(on, Relaxed); if on { hook(); } }
pub fn rest(on: bool) { RESTS.store(on, Relaxed); }
pub fn want(start: bool, win_a: bool, tasks: bool, win_v: bool, volume: bool) {
    WIN_V.store(win_v, Relaxed);
    VOLUME.store(volume, Relaxed);
    TASKS.store(tasks, Relaxed);
    START.store(start, Relaxed);
    WIN_A.store(win_a, Relaxed);
    if start || win_a || tasks || win_v || volume { hook(); }
}
fn hook() {
    if !RUNS.swap(true, Relaxed) {
        let _ = std::thread::Builder::new().stack_size(128 << 10).spawn(|| unsafe {
            let Ok(_h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), None, 0) else { RUNS.store(false, Relaxed); return crate::log("no keyboard hook") };
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        });
    }
}

extern "system" fn key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (START.load(Relaxed) || WIN_A.load(Relaxed) || TASKS.load(Relaxed) || WIN_V.load(Relaxed) || VOLUME.load(Relaxed) || WIN_TAB.load(Relaxed) || ALT_TAB.load(Relaxed) || PRINT.load(Relaxed) || WIN_N.load(Relaxed) || WIN_R.load(Relaxed) || SNIP.load(Relaxed)) {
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
                if vk == VK_SNAPSHOT && PRINT.load(Relaxed) && !win::down(VK_MENU) && !DOWN.load(Relaxed) { if !up { win::post(HWND(HUB.load(Relaxed) as _), super::CAPTURE, 0, 1); } return LRESULT(1); }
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
                    // There is one desktop, so nothing makes a second one or switches
                    if DOWN.load(Relaxed) && matches!(vk, VK_D | VK_LEFT | VK_RIGHT | VK_F4) && win::down(VK_CONTROL) && !win::down(VK_SHIFT) && !win::down(VK_MENU) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_A && WIN_A.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), PANEL, 0, 0); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_TAB && WIN_TAB.load(Relaxed) && !win::down(VK_CONTROL) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::OVERVIEW, super::overview::TOGGLE, 0); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_S && SNIP.load(Relaxed) && win::down(VK_SHIFT) && !win::down(VK_CONTROL) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::CAPTURE, 0, 1); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_N && WIN_N.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::NOTE, 0, 0); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_R && WIN_R.load(Relaxed) && !win::down(VK_CONTROL) && !win::down(VK_SHIFT) && !win::down(VK_MENU) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), super::RUN, 0, 0); return LRESULT(1); }
                    if DOWN.load(Relaxed) && vk == VK_V && WIN_V.load(Relaxed) { win::keys(&[(VK_NONAME, false), (VK_NONAME, true)]); win::post(HWND(HUB.load(Relaxed) as _), LAUNCHER, 2, 0); return LRESULT(1); }
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
