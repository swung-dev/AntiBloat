//! The taskbar of Windows: out of sight while AntiBloat runs, and back afterwards.
use crate::ui::win;
use std::path::PathBuf;
use windows::{
    Win32::{Foundation::*, System::Threading::*, UI::{Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, w},
};

/// Holds the setting "hide by itself" as it was. While the file is there, the taskbar is ours to give back.
fn note() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AntiBloat").join("taskbar") }

/// All taskbars that belong to Explorer, the main one first. The window this program makes for app icons has the same class.
pub fn bars() -> Vec<HWND> {
    let mut list = vec![];
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let (class, mut at) = (HSTRING::from(class), None);
        while let Ok(h) = unsafe { FindWindowExW(None, at, &class, None) } {
            if super::explorer::owns(h) { list.push(h); }
            at = Some(h);
        }
    }
    list
}

fn state(set: Option<isize>) -> usize {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bars().first().copied().unwrap_or_default(), ..Default::default() };
    if let Some(s) = set { d.lParam = LPARAM(s); }
    unsafe { SHAppBarMessage(if set.is_some() { ABM_SETSTATE } else { ABM_GETSTATE }, &mut d) }
}

pub fn hide() {
    if bars().is_empty() { return; }
    if !note().exists() {
        let _ = std::fs::create_dir_all(note().parent().unwrap());
        if std::fs::write(note(), state(None).to_string()).is_err() { crate::log("no note of the taskbar, so it stays"); return; }
    }
    // Only a taskbar that hides by itself gives its space on the screen back
    if state(None) & ABS_AUTOHIDE as usize == 0 { state(Some(ABS_AUTOHIDE as isize)); }
    hide_again();
}
pub fn hide_again() { for h in bars() { if win::visible(h) { win::hide(h); } } }

/// Does nothing when the taskbar was never hidden.
pub fn restore() {
    let Ok(was) = std::fs::read_to_string(note()) else { return };
    for h in bars() { unsafe { let _ = ShowWindow(h, SW_SHOWNA); } }
    let was: usize = was.trim().parse().unwrap_or(0);
    if state(None) != was { state(Some(was as isize)); }
    if !bars().is_empty() { let _ = std::fs::remove_file(note()); }
}

/// The life of `--guard`: sleeps until the shell is gone. After a crash the shell gets three more tries, otherwise Windows gets its taskbar back.
pub fn guard(id: u32, tries: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return restore() };
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); // gives back what starting took
        let since = std::time::Instant::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        // 1 is what Task Manager's "End task" gives: the user wants it gone
        let crashed = code != 0 && code != 1;
        restore();
        if crate::config::cfg().on("desk_icons") { super::explorer::icons_now(true); }
        // A Discord that was hidden for a moment is there again
        super::discord::mend();
        // Whatever has happened: nobody is left without a desktop
        if !session_ends() && !super::explorer::there() { super::explorer::ensure(); restore(); }
        let tries = if since.elapsed().as_secs() > 600 { 0 } else { tries };
        let again = crashed && tries < 3 && !session_ends();
        if !again && !session_ends() { super::look::restore(); }
        if crashed && tries < 3 && !session_ends() { crate::log(&format!("shell ended with {code:#x}, starting it again")); super::ourselves(&format!("--again {}", tries + 1)); std::thread::sleep(std::time::Duration::from_secs(2)); }
    }
}
pub fn session_ends() -> bool { unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 } }

static TOLD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn clock() -> u64 { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } }
/// Tells all programs to show their icons again, as Explorer does when it starts.
pub fn announce() {
    TOLD.store(clock(), std::sync::atomic::Ordering::SeqCst);
    unsafe { let m = RegisterWindowMessageW(w!("TaskbarCreated")); let _ = SendNotifyMessageW(HWND_BROADCAST, m, WPARAM(0), LPARAM(0)); }
}
/// Whether the word of a new taskbar, heard just now, came from here and not from a new Explorer.
pub fn was_us() -> bool { clock().saturating_sub(TOLD.load(std::sync::atomic::Ordering::SeqCst)) < 4000 }
