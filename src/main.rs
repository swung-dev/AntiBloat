#![windows_subsystem = "windows"]
mod capture;
mod config;
mod debloat;
mod files;
mod film;
#[cfg(test)]
mod monkey;
mod install;
mod notepad;
mod settings;
mod shell;
mod sys;
mod tasks;
mod ui;
mod viewer;

/// One line in the log. The file starts anew when it gets long.
pub fn log(line: &str) {
    use std::io::Write;
    // Tests do not write into the log of the user
    if DRY { return println!("{line}"); }
    let p = config::home().join("log.txt");
    let _ = std::fs::create_dir_all(config::home());
    if p.metadata().is_ok_and(|m| m.len() > 256 << 10) { let _ = std::fs::rename(&p, p.with_extension("old.txt")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{} {line}", stamp()); }
}
/// Local time as 2026-12-24 09:30:00.
pub fn stamp() -> String {
    let t = unsafe { ::windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Gives memory back that was only needed for a moment.
pub fn trim() { ui::draw::forget_texts(); unsafe { use ::windows::Win32::System::Threading::*; let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); } }

/// Writes down where the program was when it crashed: places in the file, which the map of the build turns into names. The guard does the rest.
extern "system" fn crashed(p: *const ::windows::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use ::windows::Win32::System::{Diagnostics::Debug::RtlCaptureStackBackTrace, LibraryLoader::GetModuleHandleW};
    unsafe {
        let r = &*(*p).ExceptionRecord;
        let base = GetModuleHandleW(None).map_or(0, |m| m.0 as usize);
        let mut b = [std::ptr::null_mut(); 48];
        let n = RtlCaptureStackBackTrace(0, &mut b, None);
        let ours: Vec<String> = b[..n as usize].iter().map(|a| (*a as usize).wrapping_sub(base)).filter(|a| *a < 0x100_0000).map(|a| format!("{a:x}")).collect();
        log(&format!("crash {:#x}, at {}", r.ExceptionCode.0, ours.join(" ")));
    }
    0
}

/// In tests nothing outside of the program is touched: no app starts, no key is pressed, no setting is saved, and the clipboard is one of our own.
pub const DRY: bool = cfg!(test);

/// Whether this is the only one of its kind. The answer holds as long as the program runs.
fn first(name: &str) -> bool {
    use ::windows::Win32::{Foundation::*, System::Threading::CreateMutexW};
    unsafe { CreateMutexW(None, true, &::windows::core::HSTRING::from(name)).is_ok_and(|_| GetLastError() != ERROR_ALREADY_EXISTS) }
}

fn main() {
    use ::windows::Win32::UI::HiDpi::*;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |n: usize| args.get(n).map(String::as_str).unwrap_or("");
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    unsafe { ::windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(crashed)); }
    std::panic::set_hook(Box::new(|i| log(&format!("stopped: {i}"))));
    match arg(0) {
        "--guard" => sys::taskbar::guard(arg(1).parse().unwrap_or(0), arg(2).parse().unwrap_or(0)),
        "--install" => if let Err(e) = install::install() { log(&format!("install: {e}")) },
        "--uninstall" => install::uninstall(),
        "--settings" => settings::run(arg(1)),
        // For one app by its name, or for all that keep it in a file
        "--follow" => for a in sys::follow::all().iter().filter(|a| a.name.eq_ignore_ascii_case(arg(1)) || arg(1) == "all" && !matches!(a.how, sys::follow::How::Discord(_))) { let r = if a.on == Some(true) { Ok(()) } else { sys::follow::set(a, true) }; log(&format!("follow {}: {}", a.name, r.err().unwrap_or("yes".into()))); },
        "--files" => files::run(arg(1)),
        "--view" => viewer::run(arg(1)),
        "--tasks" => tasks::run(arg(1)),
        "--edit" => notepad::run(&args[1..]),
        "--capture" => capture::run(arg(1)),
        "--engine" => debloat::engine::run(arg(1)),
        "--restore" => { sys::explorer::ensure(); sys::taskbar::restore(); sys::look::restore(); if config::cfg().on("desk_icons") { sys::explorer::icons_now(true); } }
        "--report" => ui::win::post(ui::win::hub(), shell::REPORT, 0, 0),
        "--quit" => ui::win::post(ui::win::hub(), shell::QUIT, 0, 0),
        "" | "--again" => {
            if !first("AntiBloat.Shell") { return sys::ourselves("--settings"); }
            shell::run(arg(1).parse().unwrap_or(0));
            std::process::exit(0);
        }
        other => log(&format!("unknown: {other}")),
    }
}
