//! Explorer as the desktop of Windows: taskbar, icons and wallpaper are its work. Whoever ends it has to see to it that it comes back.
use super::{taskbar, windows as open};
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Security::{TOKEN_DUPLICATE, TOKEN_QUERY}, System::{Com::*, Environment::*, Threading::*, Variant::VARIANT}, UI::{Shell::*, WindowsAndMessaging::*}}, core::{Interface, PCWSTR}};

/// Explorer by its full path, so that nothing else with this name is started or ended.
#[cfg(not(test))]
fn path() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("explorer.exe")) }
/// Tests never touch the real one. They have a stand-in, or nothing.
#[cfg(test)]
fn path() -> Option<PathBuf> { std::env::var_os(tests::EXE).map(Into::into) }

/// Explorer hands its folder and its variables on to everything that is started from it. So it gets those of the user, not those of whoever started us.
#[cfg(not(test))]
fn program(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    if let Some(d) = exe.parent() { c.current_dir(d); }
    let own = surroundings();
    if !own.is_empty() { c.env_clear().envs(own); }
    c
}
#[cfg(test)]
fn program(exe: &Path) -> Command { tests::stand_in_program(exe) }
/// The variables a program gets when the user has just signed in.
fn surroundings() -> Vec<(OsString, OsString)> {
    let mut l = vec![];
    unsafe {
        let (mut t, mut b) = (HANDLE::default(), std::ptr::null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut t).is_err() { return l; }
        let made = CreateEnvironmentBlock(&mut b, Some(t), false).is_ok();
        let _ = CloseHandle(t);
        if !made { return l; }
        let mut p = b as *const u16;
        while *p != 0 {
            let line = PCWSTR(p);
            let w = line.as_wide();
            if let Some(i) = w.iter().position(|c| *c == b'=' as u16).filter(|i| *i > 0) { l.push((OsString::from_wide(&w[..i]), OsString::from_wide(&w[i + 1..]))); }
            p = p.add(w.len() + 1);
        }
        let _ = DestroyEnvironmentBlock(b);
    }
    l
}

/// Whether a window is one of Explorer's. Our own window for app icons has the same class as the taskbar, so the class says nothing.
pub fn owns(h: HWND) -> bool { path().is_some_and(|p| open::path_of(open::process_of(h)) == p.to_string_lossy().to_lowercase()) }
fn desktop() -> HWND { unsafe { GetShellWindow() } }
/// Desktop and taskbar are there, and Explorer's.
pub fn there() -> bool { let h = desktop(); !h.is_invalid() && owns(h) && !taskbar::bars().is_empty() }

/// Waits for the desktop, and starts it if Windows does not. `false`: it did not come, in half a minute and several tries.
pub fn ensure() -> bool {
    let (since, mut tries, mut started) = (Instant::now(), 0, None::<std::process::Child>);
    while since.elapsed() < Duration::from_secs(30) {
        if there() { return true; }
        if taskbar::session_ends() { return false; }
        // Windows gets a moment to do it by itself, and one that is still starting is left alone: a second one would only open a folder
        let coming = started.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if desktop().is_invalid() && !coming && since.elapsed() > Duration::from_millis(1500 + tries * 5000) {
            tries += 1;
            crate::log("Explorer is not there, starting it");
            match path().map(|p| program(&p).spawn()) { Some(Ok(c)) => started = Some(c), Some(Err(e)) => crate::log(&format!("cannot start Explorer: {e}")), None => return false }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    crate::log("Explorer did not come back");
    false
}

/// Ends the Explorer that is the desktop, and brings it back.
pub fn restart() -> bool {
    let h = desktop();
    if !h.is_invalid() && owns(h) {
        // 1 is what Task Manager gives. With it Windows does not start a second one next to ours
        let ended = unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, open::process_of(h)).and_then(|p| { let r = TerminateProcess(p, 1); WaitForSingleObject(p, 5000); let _ = CloseHandle(p); r }) };
        if let Err(e) = ended { crate::log(&format!("cannot end Explorer: {e}")); return false; }
    }
    ensure()
}

/// The icons on the desktop, by the switch Explorer has for them. Waits for an Explorer that has only just begun.
pub fn icons(show: bool) { if !crate::DRY { std::thread::spawn(move || icons_now(show)); } }
pub fn icons_now(show: bool) {
    if crate::DRY { return; }
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    for n in 0..10 { match desk_view().and_then(|v| unsafe { v.SetCurrentFolderFlags(FWF_NOICONS.0 as u32, if show { 0 } else { FWF_NOICONS.0 as u32 }) }) { Ok(()) => return, Err(e) if n == 9 => crate::log(&format!("icons of the desktop: {e}")), Err(_) => std::thread::sleep(Duration::from_millis(700)) } }
}
fn desk_view() -> windows::core::Result<IFolderView2> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut h = 0;
        let d = all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let p: IServiceProvider = d.cast()?;
        let b: IShellBrowser = p.QueryService(&SID_STopLevelBrowser)?;
        b.QueryActiveShellView()?.cast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{Win32::System::StationsAndDesktops::*, core::{BOOL, HSTRING, w}};
    pub const EXE: &str = "ANTIBLOAT_STAND_IN";
    const DESK: &str = "ANTIBLOAT_DESK";
    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" { fn SetShellWindow(h: HWND) -> BOOL; }
    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
    fn window(class: windows::core::PCWSTR) -> HWND {
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, ..Default::default() });
            CreateWindowExW(WS_EX_TOOLWINDOW, class, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap()
        }
    }
    pub fn stand_in_program(exe: &Path) -> Command { let mut c = Command::new(exe); c.args(["--exact", "sys::explorer::tests::stand_in", "--ignored"]).stdout(std::process::Stdio::null()); c }

    /// Plays Explorer, on the desktop nobody sees. Never started by hand.
    #[test]
    #[ignore]
    fn stand_in() {
        let Ok(desk) = std::env::var(DESK) else { return };
        // The first one of the last part ends before it shows anything, as after a bad start
        let once = std::path::PathBuf::from(std::env::var_os(EXE).unwrap()).with_extension("fails");
        if std::fs::remove_file(once).is_ok() { std::process::exit(3); }
        unsafe {
            let d = OpenDesktopW(&HSTRING::from(&desk), DESKTOP_CONTROL_FLAGS(0), false, GENERIC_ALL.0).unwrap();
            SetThreadDesktop(d).unwrap();
            assert!(SetShellWindow(window(w!("Progman"))).as_bool());
            crate::monkey::pump(300);
            window(w!("Shell_TrayWnd"));
            crate::monkey::pump(40_000);
        }
    }
    #[test]
    #[ignore]
    fn ends_and_comes_back() {
        let Ok(desk) = std::env::var(DESK) else { return };
        unsafe {
            let d = CreateDesktopW(&HSTRING::from(&desk), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            SetThreadDesktop(d).unwrap();
            // Our own window for app icons, which the old check took for the taskbar. With it nobody started Explorer again
            let ours = window(w!("Shell_TrayWnd"));
            assert!(FindWindowW(w!("Shell_TrayWnd"), None).is_ok() && desktop().is_invalid() && !owns(ours) && taskbar::bars().is_empty() && !there());
        }
        let id = || open::process_of(desktop());
        assert!(ensure(), "nobody there: started");
        let a = id();
        assert!(ensure() && id() == a, "already there: left alone");
        assert!(restart(), "restarted");
        let b = id();
        assert!(b != a && open::path_of(a).is_empty(), "a new one, and the old one is gone");
        std::fs::write(std::path::PathBuf::from(std::env::var_os(EXE).unwrap()).with_extension("fails"), "").unwrap();
        assert!(restart() && id() != b, "the first start fails, the second does not");
        unsafe { let p = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, id()).unwrap(); TerminateProcess(p, 0).unwrap(); WaitForSingleObject(p, 3000); }
    }
    #[test]
    fn surroundings_are_those_of_the_user() {
        let l = surroundings();
        let has = |n: &str| l.iter().any(|(k, v)| k.eq_ignore_ascii_case(n) && !v.is_empty());
        assert!(["SystemRoot", "Path", "USERPROFILE", "APPDATA", "TEMP"].iter().all(|n| has(n)), "{:?}", l.iter().map(|x| &x.0).collect::<Vec<_>>());
        assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_none() || !has("CARGO_MANIFEST_DIR"), "nothing of whoever started us");
    }
    /// The whole way with a stand-in: end, wait, start, start again. In a process and on a desktop of its own.
    #[test]
    fn explorer_always_comes_back() {
        let dir = std::env::temp_dir().join(format!("antibloat-stand-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("stand-in.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let o = Command::new(std::env::current_exe().unwrap()).args(["--exact", "sys::explorer::tests::ends_and_comes_back", "--ignored"]).env(EXE, &exe).env(DESK, format!("AntiBloat test explorer {}", std::process::id())).output().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let t = String::from_utf8_lossy(&o.stdout).to_string();
        assert!(o.status.success() && t.contains("1 passed"), "{t}");
    }
}
