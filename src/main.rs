#![windows_subsystem = "windows"]
mod alive;
mod hclip;
mod board;
mod capture;
mod config;
mod cord;
mod debloat;
mod files;
mod music;
mod film;
mod fox;
#[cfg(test)]
mod monkey;
mod install;
mod notepad;
mod settings;
mod shell;
mod sys;
mod tasks;
mod templates;
mod term;
mod ui;
mod viewer;
mod waiting;
mod was;
mod web;

pub fn log(line: &str) {
    use std::io::Write;
    // Tests must not write to the user's log
    if DRY { return println!("{line}"); }
    let p = config::home().join("log.txt");
    let _ = std::fs::create_dir_all(config::home());
    if p.metadata().is_ok_and(|m| m.len() > 256 << 10) { let _ = std::fs::rename(&p, p.with_extension("old.txt")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{} {line}", stamp()); }
}
pub fn stamp() -> String { written(unsafe { ::windows::Win32::System::SystemInformation::GetLocalTime() }) }
/// When Windows started, written like `stamp`
pub fn started() -> String {
    use ::windows::Win32::{Foundation::*, System::{SystemInformation::*, Time::*}};
    let (mut f, mut t) = (FILETIME::default(), SYSTEMTIME::default());
    unsafe {
        if SystemTimeToFileTime(&GetLocalTime(), &mut f).is_err() { return String::new(); }
        let at = ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64).saturating_sub(GetTickCount64() * 10_000);
        let _ = FileTimeToSystemTime(&FILETIME { dwLowDateTime: at as u32, dwHighDateTime: (at >> 32) as u32 }, &mut t);
    }
    written(t)
}
fn written(t: ::windows::Win32::Foundation::SYSTEMTIME) -> String {
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Gives memory that was freed back to Windows, instead of keeping it for later
pub fn give_back() {
    use ::windows::Win32::System::Memory::*;
    unsafe {
        // HEAP_OPTIMIZE_RESOURCES_INFORMATION: version 1, no flags
        let how = [1u32, 0];
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(how.as_ptr() as _), size_of_val(&how));
        if let Ok(h) = GetProcessHeap() { HeapCompact(h, HEAP_FLAGS(0)); }
    }
}
pub fn trim() { ui::draw::forget_texts(); give_back(); unsafe { use ::windows::Win32::System::Threading::*; let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); } }

/// Logs a crash with raw addresses; the build's map file turns them into names. The guard process handles the restart.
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

/// True in tests: nothing outside the process is touched (no apps, keys, settings or real clipboard).
pub const DRY: bool = cfg!(test);

/// Single instance check. The mutex is held until the process exits.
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
        "--follow" => for a in sys::follow::all().iter().filter(|a| a.name.eq_ignore_ascii_case(arg(1)) || arg(1) == "all" && !matches!(a.how, sys::follow::How::Discord(_))) { let r = if a.on == Some(true) { Ok(()) } else { sys::follow::set(a, true) }; log(&format!("follow {}: {}", a.name, r.err().unwrap_or("yes".into()))); },
        "--files" => files::run(arg(1)),
        "--pick" => files::pick::run(arg(1)),
        "--view" => viewer::run(arg(1), arg(2) == "edit"),
        "--board" => board::run(),
        "--web" => web::run(&args[1..]),
        "--cord" => cord::run(&args[1..]),
        "--music" => music::run(arg(1)),
        "--term" => term::run(&args[1..]),
        "--clip" => hclip::run(if args.len() > 1 { arg(1) } else { "open" }),
        "--tasks" => tasks::run(arg(1)),
        "--edit" => notepad::run(&args[1..]),
        "--consoles" => sys::consoles::run(arg(1), arg(2)),
        "--wallpaper" => alive::run(),
        "--capture" => capture::run(arg(1)),
        "--engine" => debloat::engine::run(arg(1)),
        "--keep" => debloat::keep::run(arg(1)),
        "--allow" => waiting::allow(),
        "--allowed" => waiting::allowed(),
        "--put" => { waiting::bring(); }
        "--restore" => { sys::explorer::ensure(); sys::taskbar::restore(); sys::look::restore(); if config::cfg().on("desk_icons") { sys::explorer::icons_now(true); } }
        "--report" => ui::win::post(ui::win::hub(), shell::REPORT, 0, 0),
        "--quit" => ui::win::post(ui::win::hub(), shell::QUIT, 0, 0),
        "" | "--again" => {
            // Not `ourselves`: this process would be gone before its thread has started anything
            if !first("Hyper.Shell") { if let Ok(me) = std::env::current_exe() { sys::start_now(&me.to_string_lossy(), "--settings", None, false); } return; }
            shell::run(arg(1).parse().unwrap_or(0));
            std::process::exit(0);
        }
        other => log(&format!("unknown: {other}")),
    }
}

#[cfg(test)]
mod tests {
    /// Windows takes some questions as questions about where the PC is, and shows a prompt: the location itself, and the Wi-Fi networks nearby.
    #[test]
    fn nothing_asks_where_the_pc_is() {
        let mut todo = vec![std::path::PathBuf::from("src")];
        let mut files = 0;
        while let Some(d) = todo.pop() { for f in std::fs::read_dir(d).unwrap().flatten() {
            let p = f.path();
            if p.is_dir() { todo.push(p); continue; }
            let Ok(t) = std::fs::read_to_string(&p) else { continue };
            files += 1;
            for bad in [concat!("Wlan", "Get"), concat!("Wlan", "Scan"), concat!("Wlan", "Open"), concat!("wlan ", "show"), concat!("Geo", "locator"), concat!("ILoc", "ation")] { assert!(!t.contains(bad), "{} has {bad}", p.display()); }
        } }
        let features = std::fs::read_to_string("Cargo.toml").unwrap();
        assert!(files > 80 && !features.contains(concat!("Management_", "WiFi")) && !features.contains(concat!("Devices_Geo", "location")));
    }
}
