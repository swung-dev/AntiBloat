pub mod apps;
pub mod audio;
pub mod bridge;
pub mod bright;
pub mod consoles;
pub mod desktops;
pub mod discord;
pub mod engine;
pub mod explorer;
pub mod follow;
pub mod fresh;
pub mod guest;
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

use ::windows::{Win32::{System::Com::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}, core::{HSTRING, PCWSTR, w}};
use std::path::Path;

/// With the user's rights
pub fn start(what: &str, args: &str) { start_in(what, args, None); }
pub fn start_in(what: &str, args: &str, at: Option<&Path>) { start_as(what, args, at, false); }
/// `admin`: elevated
pub fn start_as(what: &str, args: &str, at: Option<&Path>, admin: bool) {
    if crate::DRY { return; }
    let (what, args, at) = (what.to_string(), args.to_string(), at.map(Path::to_path_buf));
    // ShellExecute can block for seconds
    std::thread::spawn(move || start_now(&what, &args, at.as_deref(), admin));
}
pub fn start_now(what: &str, args: &str, at: Option<&Path>, admin: bool) {
    let at = at.map(HSTRING::from);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = ShellExecuteW(None, if admin { w!("runas") } else { PCWSTR::null() }, &HSTRING::from(what), &HSTRING::from(args), at.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr())), SW_SHOWNORMAL);
        if r.0 as isize <= 32 { crate::log(&format!("cannot open {what}: {}", r.0 as isize)); }
        CoUninitialize();
    }
}
pub fn ourselves(args: &str) { if let Ok(me) = std::env::current_exe() { start(&me.to_string_lossy(), args); } }
