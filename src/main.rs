#![windows_subsystem = "windows"]
#[path = "../tools/wallpaper/mod.rs"]
mod alive;
#[path = "../tools/clip/mod.rs"]
mod hclip;
#[path = "../tools/soundboard/mod.rs"]
mod board;
#[path = "../tools/capture/mod.rs"]
mod capture;
#[path = "../shared/config.rs"]
mod config;
#[path = "../tools/discord/mod.rs"]
mod cord;
#[path = "../tools/debloat/mod.rs"]
mod debloat;
#[path = "../tools/files/mod.rs"]
mod files;
#[path = "../tools/music/mod.rs"]
mod music;
#[path = "../tools/capture/film.rs"]
mod film;
#[path = "../tools/browser/mod.rs"]
mod fox;
#[cfg(test)]
#[path = "../shared/monkey.rs"]
mod monkey;
#[path = "../shared/install.rs"]
mod install;
#[path = "../tools/notepad/mod.rs"]
mod notepad;
#[path = "../tools/settings/mod.rs"]
mod settings;
#[path = "../tools/desktop/mod.rs"]
mod shell;
#[path = "../shared/sys/mod.rs"]
mod sys;
#[path = "../tools/task-manager/mod.rs"]
mod tasks;
#[path = "../shared/templates.rs"]
mod templates;
#[path = "../tools/terminal/mod.rs"]
mod term;
#[path = "../shared/ui/mod.rs"]
mod ui;
#[path = "../tools/viewer/mod.rs"]
mod viewer;
#[path = "../shared/waiting.rs"]
mod waiting;
#[path = "../shared/was.rs"]
mod was;
#[path = "../tools/browser/web.rs"]
mod web;

pub fn log(line: &str) {
    use std::io::Write;
    // Tests must not write to the user's log
    if DRY { return println!("{line}"); }
    // With more rights than the user nothing is written where the user could have put a link to somewhere else
    let (dir, above) = if sys::rights().above { (debloat::journal::folder(), true) } else { (config::home(), false) };
    if above && !sys::of_admins(&dir) { return; }
    let p = dir.join("log.txt");
    if !above { let _ = std::fs::create_dir_all(&dir); }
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

/// There is one desktop at a time. Whoever switches it off and on again has the next one waiting here until the last one has put everything back, up to `ms`. The guard waits in the same line.
pub fn turn(name: &str, ms: u32) -> Option<Turn> {
    use ::windows::Win32::{Foundation::*, System::Threading::*};
    unsafe {
        let m = CreateMutexW(None, false, &::windows::core::HSTRING::from(name)).ok()?;
        if matches!(WaitForSingleObject(m, ms), WAIT_OBJECT_0 | WAIT_ABANDONED) { Some(Turn(m)) } else { let _ = CloseHandle(m); None }
    }
}
pub struct Turn(::windows::Win32::Foundation::HANDLE);
impl Drop for Turn { fn drop(&mut self) { unsafe { let _ = ::windows::Win32::System::Threading::ReleaseMutex(self.0); let _ = ::windows::Win32::Foundation::CloseHandle(self.0); } } }
/// Name of the turn of the desktop
pub const SHELL: &str = "Hyper.Shell";

fn main() {
    use ::windows::Win32::UI::HiDpi::*;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |n: usize| args.get(n).map(String::as_str).unwrap_or("");
    // Before anything else: with more rights than the user, libraries only come from Windows' own folder. Not for the usual windows, because extensions of other programs in the menus of Files look in their own folders.
    if sys::rights().above || matches!(arg(0), "--engine" | "--keep" | sys::composer::WORD) || sys::care::WORDS.contains(&arg(0)) || sys::driver::WORDS.contains(&arg(0)) { unsafe { use ::windows::Win32::System::LibraryLoader::*; if SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32).is_err() { std::process::exit(1); } } }
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    unsafe { ::windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(crashed)); }
    // Where, and only the words that are written in the program: others can hold a text or a name of the user
    std::panic::set_hook(Box::new(|i| log(&format!("stopped at {}: {}", i.location().map_or(String::new(), |l| format!("{}:{}", l.file(), l.line())), i.payload().downcast_ref::<&str>().unwrap_or(&"")))));
    match arg(0) {
        "--guard" => sys::taskbar::guard(arg(1).parse().unwrap_or(0), arg(2).parse().unwrap_or(0)),
        "--install" => install::run(),
        // The installed one takes over, when the window that has installed it is gone
        // A new version can draw the pointers in another way
        "--installed" => { install::settled(); if sys::pointers::worn() { sys::look::pointers(); } open(""); }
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
        "--engine" => { let _me = sys::care::hold(); debloat::engine::run(arg(1)); sys::care::renew(); }
        "--keep" => debloat::keep::run(arg(1)),
        "--allow" => waiting::allow(),
        "--allowed" => waiting::allowed(),
        "--put" => { waiting::bring(); }
        sys::composer::WORD => std::process::exit(sys::composer::end()),
        sys::care::LOOK => sys::care::run(arg(1)),
        w if sys::care::WORDS.contains(&w) => std::process::exit(sys::care::set(w)),
        w if sys::driver::WORDS.contains(&w) => std::process::exit(sys::driver::elevated(w, arg(1))),
        "--restore" => { sys::explorer::ensure(); sys::taskbar::restore(); sys::look::restore(); if config::cfg().on("desk_icons") { sys::explorer::icons_now(true); } }
        "--report" => ui::win::post(ui::win::hub(), shell::REPORT, 0, 0),
        "--quit" => ui::win::post(ui::win::hub(), shell::QUIT, 0, 0),
        "" | "--desktop" | "--again" => open(&args.join(" ")),
        other => log(&format!("unknown: {other}")),
    }
    sys::begun();
}

/// Without a word: the desktop if it is switched on, otherwise the first page of the settings. `--desktop` is what starts with Windows, and `--again n` the way back after a crash: both do nothing if it is switched off.
fn open(how: &str) {
    install::tidy();
    if !config::cfg().on("desktop") { if how.is_empty() { settings::run(""); } return; }
    // It runs already, so somebody is looking for the settings. They get a process of their own: this one would hold on to the name of the desktop.
    let Some(_mine) = turn(SHELL, if how.is_empty() { 0 } else { 20_000 }) else { if how.is_empty() && let Ok(me) = std::env::current_exe() { sys::start_now(&me.to_string_lossy(), "--settings", None, false); } return; };
    shell::run(how.strip_prefix("--again ").and_then(|n| n.parse().ok()).unwrap_or(0));
    sys::begun();
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    /// Off and on again in one go: the second one waits for the end of the first, also when that one just breaks
    #[test]
    fn one_desktop_after_the_other() {
        use std::{sync::mpsc::channel, thread, time::{Duration, Instant}};
        let name = format!("Hyper.Test.Turn.{}", std::process::id());
        for breaks in [false, true] {
            let ((told, there), own) = (channel(), name.clone());
            let first = thread::spawn(move || { let t = super::turn(&own, 0).unwrap(); told.send(()).unwrap(); thread::sleep(Duration::from_millis(300)); if breaks { std::mem::forget(t); } });
            there.recv().unwrap();
            assert!(super::turn(&name, 0).is_none(), "the desktop is there");
            let since = Instant::now();
            assert!(super::turn(&name, 5000).is_some() && since.elapsed().as_millis() >= 200);
            first.join().unwrap();
        }
    }
    /// Every library the program names has to come from Windows' own folder, see build.rs
    #[test]
    fn libraries_come_from_windows() {
        use ::windows::Win32::System::{LibraryLoader::GetModuleHandleW, SystemServices::IMAGE_DOS_HEADER, Diagnostics::Debug::*};
        unsafe {
            let base = GetModuleHandleW(None).unwrap().0 as *const u8;
            let nt = &*(base.add((*(base as *const IMAGE_DOS_HEADER)).e_lfanew as usize) as *const IMAGE_NT_HEADERS64);
            let at = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG.0 as usize].VirtualAddress as usize;
            assert!(at > 0);
            assert_eq!((*(base.add(at) as *const IMAGE_LOAD_CONFIG_DIRECTORY64)).DependentLoadFlags, 0x800);
        }
    }
    /// Windows takes some questions as questions about where the PC is, and shows a prompt: the location itself, and the Wi-Fi networks nearby.
    #[test]
    fn nothing_asks_where_the_pc_is() {
        let mut todo: Vec<std::path::PathBuf> = ["src", "shared", "tools"].iter().map(Into::into).collect();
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
