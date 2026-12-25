//! Takes the look into File Explorer, right click menus, quick settings and notifications. Off unless the user wants it: for this a small library (folder `look`) has to run inside of these programs.
//! Everything here happens on one thread of its own, because it has to wait for other programs.
use super::reg::{self, Root};
use crate::ui::{Theme, win};
use std::{path::{Path, PathBuf}, sync::{Mutex, OnceLock, atomic::{AtomicU32, Ordering::SeqCst}, mpsc::{Receiver, Sender, channel}}, time::Instant};
use windows::{
    Win32::{
        Foundation::*, Security::{Authorization::*, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES}, Storage::FileSystem::CreateDirectoryW,
        System::{Diagnostics::ToolHelp::*, LibraryLoader::*, RemoteDesktop::ProcessIdToSessionId, SystemInformation::IMAGE_FILE_MACHINE, Threading::*}, UI::WindowsAndMessaging::*,
    },
    core::{BOOL, GUID, HRESULT, HSTRING, PCSTR, s, w},
};

static LIBRARY: &[u8] = include_bytes!(env!("AB_LOOK"));
const CLASS: GUID = GUID::from_u128(0x3c1ce5a5_6f0b_4d55_9a0f_a17b10a7d00c);

enum Job { /** What stands in look.txt. Empty: off. */ Look(String), Meet }
struct Guest { id: u32, process: isize, news: isize }
impl Drop for Guest { fn drop(&mut self) { unsafe { let _ = CloseHandle(HANDLE(self.process as _)); let _ = CloseHandle(HANDLE(self.news as _)); } } }

fn worker() -> &'static Sender<Job> {
    static TO: OnceLock<Sender<Job>> = OnceLock::new();
    TO.get_or_init(|| { let (a, b) = channel(); std::thread::spawn(move || run(b)); a })
}
/// The theme or the switch has changed.
pub fn show(on: bool, t: &Theme) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let text = if on && able() { words(t) } else { String::new() };
    if let Ok(mut l) = LAST.lock() { if *l == text { return; } l.clone_from(&text); }
    let _ = worker().send(Job::Look(text));
}
/// A window has come: maybe one of a program that was not there before.
pub fn meet() { static LAST: Mutex<Option<Instant>> = Mutex::new(None); if let Ok(mut l) = LAST.lock() && l.is_none_or(|t| t.elapsed().as_millis() > 400) { *l = Some(Instant::now()); let _ = worker().send(Job::Meet); } }

/// Only on processors of the same kind: the library runs inside of Windows' own programs.
pub fn able() -> bool {
    let (mut a, mut b) = (IMAGE_FILE_MACHINE(0), IMAGE_FILE_MACHINE(0));
    unsafe { IsWow64Process2(GetCurrentProcess(), &mut a, Some(&mut b)).is_ok() && b.0 == 0x8664 }
}
/// Protection of a game that looks for foreign code. It has to be named before the user switches this on.
pub fn watchdog() -> Option<&'static str> {
    [("vgk", "Riot Vanguard"), ("FACEIT", "FACEIT Anti-Cheat"), ("EasyAntiCheat", "Easy Anti-Cheat"), ("EasyAntiCheat_EOS", "Easy Anti-Cheat"), ("BEService", "BattlEye")].iter()
        .find(|s| reg::exists(Root::Machine, &format!(r"SYSTEM\CurrentControlSet\Services\{}", s.0))).map(|s| s.1)
}

fn words(t: &Theme) -> String {
    let mut s = format!("on=1\ndark={}\ncorner={}\nframe={}\n", t.dark as u8, t.corner, if t.dark { format!("{:06X}", t.back.0) } else { "CCCCCC".into() });
    if std::env::var_os("AB_LOOK_LOG").is_some() { s.push_str("log=1\n"); }
    for (n, c) in [("back", t.back), ("card", t.card), ("fold", t.fold), ("raised", t.raised), ("line", t.line), ("strong", t.strong), ("ash", t.ash), ("accent", t.accent)] { s.push_str(&format!("{n}={:06X}\n", c.0)); }
    for (n, (_, c)) in t.light().iter().enumerate() { s.push_str(&if t.linux { format!("edge{}={:02X}{:06X}\n", n + 1, (c.1 * 255.0) as u8, c.0) } else { format!("edge{}=FF{:06X}\n", n + 1, t.line.0) }); }
    s
}

pub fn home() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AntiBloat").join("look") }
/// The library in a folder of its version. Explorer may still hold the last one.
fn unpack() -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    LIBRARY.hash(&mut h);
    let dir = home().join(format!("{:016x}", h.finish()));
    for old in std::fs::read_dir(home()).into_iter().flatten().flatten() { if old.path() != dir { let _ = std::fs::remove_dir_all(old.path()); } }
    let _ = std::fs::create_dir_all(home());
    // The panels of Windows run in a closed box. They may read this folder, and nobody but the user may write to it
    unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"), 1, &mut d, None).ok()?;
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
        let _ = CreateDirectoryW(&HSTRING::from(dir.as_os_str()), Some(&a));
        LocalFree(Some(HLOCAL(d.0)));
    }
    let dll = dir.join("antibloat-look.dll");
    // Always compared: what is loaded into Explorer must be what was built
    if std::fs::read(&dll).ok().as_deref() != Some(LIBRARY) && let Err(e) = std::fs::write(&dll, LIBRARY) { crate::log(&format!("look: {e}")); return None; }
    Some(dll)
}

fn run(jobs: Receiver<Job>) {
    let (mut guests, mut dll): (Vec<Guest>, Option<PathBuf>) = (vec![], None);
    while let Ok(j) = jobs.recv() {
        if let Job::Look(text) = j {
            if text.is_empty() {
                if let Some(d) = dll.take() { let _ = std::fs::write(d.with_file_name("look.txt"), "on=0\n"); }
                for g in guests.drain(..) { unsafe { let _ = SetEvent(HANDLE(g.news as _)); } }
                continue;
            }
            if dll.is_none() { dll = unpack(); }
            let Some(d) = &dll else { continue };
            // Another name first, so that nobody reads half of it
            let (to, part) = (d.with_file_name("look.txt"), d.with_file_name("look.new"));
            if let Err(e) = std::fs::write(&part, text).and_then(|_| std::fs::rename(&part, &to)) { crate::log(&format!("look: {e}")); }
            for g in &guests { unsafe { let _ = SetEvent(HANDLE(g.news as _)); } }
        }
        let Some(d) = &dll else { continue };
        guests.retain(|g| unsafe { WaitForSingleObject(HANDLE(g.process as _), 0) == WAIT_TIMEOUT });
        for (id, name) in hosts() {
            if guests.iter().any(|g| g.id == id) { continue; }
            if let Some(g) = enter(id, &name, d) { guests.push(g); }
        }
    }
}

/// Explorer and the panels, of this user only.
fn hosts() -> Vec<(u32, String)> {
    let mut l = vec![];
    unsafe {
        let mut mine = 0;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut mine);
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return l };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let name = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase();
            let mut session = 0;
            if ["explorer.exe", "shellhost.exe", "shellexperiencehost.exe"].contains(&name.as_str()) && ProcessIdToSessionId(e.th32ProcessID, &mut session).is_ok() && session == mine && super::windows::path_of(e.th32ProcessID).contains("\\windows\\") { l.push((e.th32ProcessID, name)); }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    l
}

/// When Explorer was entered last, in seconds since AntiBloat began.
static ENTERED: AtomicU32 = AtomicU32::new(0);
fn clock() -> u32 { static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_secs() as u32 + 1 }
/// Explorer has begun anew. If that happens twice shortly after we came in, it is our fault: `true`, and the switch goes off.
pub fn explorer_began() -> bool {
    static TIMES: AtomicU32 = AtomicU32::new(0);
    let e = ENTERED.swap(0, SeqCst);
    if e > 0 && clock() - e < 60 { TIMES.fetch_add(1, SeqCst) + 1 >= 2 } else { TIMES.store(0, SeqCst); false }
}

fn enter(id: u32, name: &str, dll: &Path) -> Option<Guest> {
    unsafe {
        let p = OpenProcess(PROCESS_DUP_HANDLE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let news = CreateEventW(None, false, false, None).unwrap_or_default();
        let g = Guest { id, process: p.0 as isize, news: news.0 as isize };
        // The guest gets handles of its own: to notice our end, and to hear about news
        let give = |h: HANDLE, rights: u32| { let mut o = HANDLE::default(); DuplicateHandle(GetCurrentProcess(), h, p, &mut o, rights, false, DUPLICATE_HANDLE_OPTIONS(0)).is_ok().then_some(o.0 as isize) };
        let owner = give(GetCurrentProcess(), PROCESS_SYNCHRONIZE.0)?;
        let ear = give(news, SYNCHRONIZATION_SYNCHRONIZE.0)?;
        let ok = if name == "explorer.exe" { through_window(id, dll, owner, ear) } else { through_xaml(id, dll, owner, ear) };
        if !ok { return None; }
        if name == "explorer.exe" { ENTERED.store(clock(), SeqCst); }
        Some(g)
    }
}
const SYNCHRONIZATION_SYNCHRONIZE: PROCESS_ACCESS_RIGHTS = PROCESS_SYNCHRONIZE; // the same bit for every object

/// Explorer: Windows loads a library into the thread whose messages it wants to see.
unsafe fn through_window(id: u32, dll: &Path, owner: isize, news: isize) -> bool {
    unsafe {
        let Some((h, thread)) = window_of(id) else { return false };
        let Ok(lib) = LoadLibraryW(&HSTRING::from(dll.as_os_str())) else { crate::log("look: library does not load"); return false };
        let door = GetProcAddress(lib, s!("door")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>(f));
        let hook = SetWindowsHookExW(WH_CALLWNDPROC, door, Some(lib.into()), thread);
        let mut ok = false;
        if let Ok(hook) = hook {
            ok = SendMessageTimeoutW(h, RegisterWindowMessageW(w!("AntiBloat.Look")), WPARAM(owner as usize), LPARAM(news), SMTO_ABORTIFHUNG, 3000, None).0 != 0;
            let _ = UnhookWindowsHookEx(hook);
        }
        let _ = FreeLibrary(lib);
        if !ok { crate::log("look: Explorer did not answer"); }
        ok
    }
}
fn window_of(id: u32) -> Option<(HWND, u32)> {
    struct Look { id: u32, found: Option<(HWND, u32)> }
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let l = unsafe { &mut *(l.0 as *mut Look) };
        let mut p = 0;
        let t = unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        if p == l.id && ["Progman", "Shell_TrayWnd", "CabinetWClass"].contains(&win::class_of(h).as_str()) { l.found = Some((h, t)); return false.into(); }
        true.into()
    }
    let mut l = Look { id, found: None };
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut Look as isize)); }
    l.found
}

/// The panels: the interface that Windows has for tools looking at XAML brings the library in by itself.
unsafe fn through_xaml(id: u32, dll: &Path, owner: isize, news: isize) -> bool {
    unsafe {
        let Ok(xaml) = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        let Some(f) = GetProcAddress(xaml, PCSTR(c"InitializeXamlDiagnosticsEx".as_ptr() as _)) else { return false };
        let f: extern "system" fn(*const u16, u32, *const u16, *const u16, GUID, *const u16) -> HRESULT = std::mem::transmute(f);
        let (dll, told) = (HSTRING::from(dll.as_os_str()), HSTRING::from(format!("{owner};{news}")));
        let mut r = HRESULT(0);
        for n in 1..200 {
            r = f(HSTRING::from(format!("VisualDiagConnection{n}")).as_ptr(), id, w!("").as_ptr(), dll.as_ptr(), CLASS, told.as_ptr());
            if r != ERROR_NOT_FOUND.to_hresult() { break; }
        }
        if r.is_err() { crate::log(&format!("look: panels: {r:?}")); }
        r.is_ok()
    }
}

#[cfg(test)]
mod tests {
    /// Enters the one program with the number AB_PID for AB_SECONDS, and goes out again. For trying things without the real Explorer.
    #[test]
    #[ignore]
    fn enter_one() {
        let id: u32 = std::env::var("AB_PID").unwrap().parse().unwrap();
        crate::config::set_for_test("design", "linux");
        crate::config::set_for_test("theme", &std::env::var("AB_THEME").unwrap_or("dark".into()));
        let dll = super::unpack().unwrap();
        std::fs::write(dll.with_file_name("look.txt"), super::words(&crate::ui::theme())).unwrap();
        let name = super::hosts().into_iter().find(|h| h.0 == id).expect("not a program of Windows").1;
        let g = super::enter(id, &name, &dll).expect("did not get in");
        println!("inside");
        std::thread::sleep(std::time::Duration::from_secs(std::env::var("AB_SECONDS").unwrap().parse().unwrap()));
        std::fs::write(dll.with_file_name("look.txt"), "on=0\n").unwrap();
        unsafe { let _ = super::SetEvent(super::HANDLE(g.news as _)); }
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
    #[test]
    fn library_is_inside() { assert!(super::LIBRARY.starts_with(b"MZ") && super::LIBRARY.len() < 600_000); }
}
