pub mod apps;
pub mod audio;
pub mod bridge;
pub mod bright;
pub mod care;
pub mod composer;
pub mod consoles;
pub mod desktops;
pub mod discord;
pub mod driver;
pub mod engine;
pub mod explorer;
pub mod follow;
pub mod fresh;
pub mod hardware;
pub mod hear;
pub mod idle;
pub mod jump;
pub mod kinds;
pub mod look;
pub mod media;
pub mod mullvad;
pub mod walls;
pub mod net;
pub mod nets;
pub mod own;
pub mod parts;
pub mod pointers;
pub mod procs;
pub mod reg;
pub mod spicetify;
pub mod stats;
pub mod taskbar;
pub mod watch;
pub mod weather;
pub mod web;
pub mod windows;

use ::windows::{Win32::{Foundation::*, Security::{Authorization::*, *}, System::{Com::*, Threading::*}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::*}}, core::{HSTRING, PCWSTR, w}};
use std::{path::Path, sync::{LazyLock, atomic::{AtomicUsize, Ordering::SeqCst}}};

/// How this process stands to the desktop. `up`: it has administrator rights. `above`: and the user has fewer, so Windows has asked for them.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rights { pub up: bool, pub above: bool }
pub fn rights() -> Rights {
    static ARE: LazyLock<Rights> = LazyLock::new(|| unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return Rights::default(); }
        let (t, mut n, mut up, mut kind) = (procs::Open(t), 0, TOKEN_ELEVATION::default(), TOKEN_ELEVATION_TYPE::default());
        let _ = GetTokenInformation(t.0, TokenElevation, Some(&mut up as *mut _ as _), 4, &mut n);
        let _ = GetTokenInformation(t.0, TokenElevationType, Some(&mut kind as *mut _ as _), 4, &mut n);
        Rights { up: up.TokenIsElevated != 0, above: kind == TokenElevationTypeFull }
    });
    *ARE
}
/// Belongs to the administrators or to Windows, so nobody else has made it and nobody else can change its rights
pub fn of_admins(path: &Path) -> bool {
    unsafe {
        let (mut owner, mut d) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        if GetNamedSecurityInfoW(&HSTRING::from(path.as_os_str()), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, &mut d).is_err() { return false; }
        let good = IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool() || IsWellKnownSid(owner, WinLocalSystemSid).as_bool();
        LocalFree(Some(HLOCAL(d.0)));
        good
    }
}

/// A program of Windows with its whole path. By its name alone Windows would look beside our program and in the current folder first, and that can be Downloads. No variable is asked, because everybody can set those.
pub fn system(name: &str) -> std::path::PathBuf {
    use ::windows::Win32::System::SystemInformation::*;
    let of = |ask: unsafe fn(Option<&mut [u16]>) -> u32, or: &str| { let mut b = [0u16; 260]; let n = unsafe { ask(Some(&mut b)) } as usize; std::path::PathBuf::from(b.get(..n).filter(|b| !b.is_empty()).map_or(or.into(), String::from_utf16_lossy)) };
    let own = matches!(name.to_ascii_lowercase().as_str(), "explorer.exe" | "regedit.exe" | "notepad.exe");
    let folder = if own { of(GetSystemWindowsDirectoryW, r"C:\Windows") } else { of(GetSystemDirectoryW, r"C:\Windows\System32") };
    folder.join(if name.eq_ignore_ascii_case("powershell.exe") { r"WindowsPowerShell\v1.0\powershell.exe" } else { name })
}
/// A name without a folder: the program of Windows if there is one. All others are looked up from System32 and not from the current folder.
fn whole(what: &str, at: Option<&Path>) -> (String, Option<std::path::PathBuf>) {
    let at = at.map(Path::to_path_buf);
    if what.contains(['\\', '/', ':']) { return (what.into(), at); }
    let ours = if what.contains('.') { system(what) } else { system(&format!("{what}.exe")) };
    if ours.is_file() { (ours.to_string_lossy().into(), at) } else { (what.into(), at.or_else(|| Some(system("")))) }
}
/// With the rights of the user, also from a window that has more
pub fn start(what: &str, args: &str) { start_in(what, args, None); }
pub fn start_in(what: &str, args: &str, at: Option<&Path>) { start_as(what, args, at, false); }
/// `admin`: elevated
pub fn start_as(what: &str, args: &str, at: Option<&Path>, admin: bool) {
    if crate::DRY { return; }
    let (what, args, at) = (what.to_string(), args.to_string(), at.map(Path::to_path_buf));
    // ShellExecute can block for seconds
    aside(move || start_now(&what, &args, at.as_deref(), admin));
}
static GOING: AtomicUsize = AtomicUsize::new(0);
fn aside(start: impl FnOnce() + Send + 'static) {
    GOING.fetch_add(1, SeqCst);
    std::thread::spawn(move || { start(); GOING.fetch_sub(1, SeqCst); });
}
/// The end of the program takes its threads with it, and what they were about to start would never come. So it waits for them, ten seconds at most.
pub fn begun() { for _ in 0..500 { if GOING.load(SeqCst) == 0 { break; } std::thread::sleep(std::time::Duration::from_millis(20)); } }
pub fn start_now(what: &str, args: &str, at: Option<&Path>, admin: bool) {
    if crate::DRY { return; }
    let (what, at) = whole(what, at);
    let (what, at) = (what.as_str(), at.as_deref());
    // The log is no list of what somebody opens
    let kind = || match Path::new(what).extension().and_then(|e| e.to_str()) { _ if what.contains("://") => "an address".to_string(), Some(e) if e.len() < 6 && e.bytes().all(|b| b.is_ascii_alphanumeric()) => format!(".{e}"), _ => "something".into() };
    if rights().up && !admin {
        match explorer::start(what, args, at) {
            Ok(()) => return,
            Err(e) if rights().above => { crate::log(&format!("not opened through Explorer: {e}")); crate::ui::ask::tell(HWND::default(), "This cannot be opened from here", "The window runs as administrator, and only Windows' Explorer can open something with normal rights from it. Explorer is not running."); return; }
            // There are only administrators here
            Err(_) => {}
        }
    }
    let at = at.map(HSTRING::from);
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = ShellExecuteW(None, if admin { w!("runas") } else { PCWSTR::null() }, &HSTRING::from(what), &HSTRING::from(args), at.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr())), SW_SHOWNORMAL);
        if r.0 as isize <= 32 { crate::log(&format!("cannot open {}: {}", kind(), r.0 as isize)); }
        if com { CoUninitialize(); }
    }
}
pub fn ourselves(args: &str) { if let Ok(me) = std::env::current_exe() { start(&me.to_string_lossy(), args); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_end_waits_for_what_is_started() {
        static CAME: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..3 { aside(|| { std::thread::sleep(std::time::Duration::from_millis(200)); CAME.fetch_add(1, SeqCst); }); }
        begun();
        assert_eq!(CAME.load(SeqCst), 3);
    }
    #[test]
    fn knows_its_rights_and_who_owns_a_file() {
        assert_eq!(rights().up, procs::open(std::process::id(), PROCESS_QUERY_LIMITED_INFORMATION).unwrap().user().1);
        assert!(!rights().above || rights().up);
        let d = std::env::temp_dir().join(format!("hyper-mine-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // With the rights of an administrator new files belong to all of them
        assert!(rights().up || !of_admins(&d));
        for n in ["cmd.exe", "rundll32.exe", "explorer.exe", "Regedit.exe", "powershell.exe", "taskkill.exe", "reg.exe"] { assert!(system(n).is_absolute() && system(n).is_file(), "{n}"); }
        let p = |s: &str| whole(s, None);
        assert_eq!((p("explorer.exe").0, p("cmd").0), (system("explorer.exe").to_string_lossy().to_string(), system("cmd.exe").to_string_lossy().to_string()));
        assert_eq!((p("shell:AppsFolder\\x!y"), p("https://a.example"), p(r"C:\a b\c.exe").1), (("shell:AppsFolder\\x!y".into(), None), ("https://a.example".into(), None), None));
        assert_eq!(p("nobody-has-this"), ("nobody-has-this".into(), Some(system(""))));
        assert_eq!(whole("nobody-has-this", Some(Path::new(r"D:\x"))).1, Some(r"D:\x".into()));
        assert!(of_admins(Path::new(r"C:\ProgramData")) && !of_admins(&d.join("none")));
        std::fs::remove_dir(d).unwrap();
    }
}
