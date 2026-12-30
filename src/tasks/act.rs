//! Process actions. The start time is checked first, because PIDs are reused.
use crate::sys::procs::{Open, Raw};
use windows::{Win32::{Foundation::*, Storage::FileSystem::*, System::{Diagnostics::Debug::*, Threading::*}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_HIDE}}, core::{HSTRING, w}};

#[derive(PartialEq, Debug)]
pub enum No { Rights, Gone, Other(String) }
pub type Who = (u32, i64); // id and birth

fn no(e: windows::core::Error) -> No { if e.code() == E_ACCESSDENIED { No::Rights } else if e.code() == ERROR_INVALID_PARAMETER.to_hresult() { No::Gone } else { No::Other(e.message()) } }
fn the_one(who: Who, rights: PROCESS_ACCESS_RIGHTS) -> Result<Open, No> {
    let h = unsafe { OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, who.0) }.map(Open).map_err(no)?;
    let (mut born, mut a, mut b, mut c) = Default::default();
    unsafe { GetProcessTimes(h.0, &mut born, &mut a, &mut b, &mut c) }.map_err(no)?;
    // PIDs are reused
    if ((born.dwHighDateTime as i64) << 32 | born.dwLowDateTime as i64) != who.1 { return Err(No::Gone); }
    Ok(h)
}
/// Ends all of them and returns the first error
pub fn end(l: &[Who]) -> Result<(), No> { if crate::DRY { return Ok(()); } really_end(l) }
/// This process is the last one, or the others would stay
fn in_order(l: &[Who]) -> Vec<Who> { let mut l = l.to_vec(); l.sort_by_key(|w| w.0 == std::process::id()); l }
/// Ends AntiBloat the way "Quit" does, so the taskbar, the wallpaper and the colours of Windows come back. `l`: what has to be gone afterwards, without this process and the guard.
pub fn end_ours(l: &[Who]) -> Result<(), No> {
    // Notepad and Files keep their tabs
    if l.len() > 1 { crate::install::close_windows(); }
    crate::install::stop();
    std::thread::sleep(std::time::Duration::from_millis(600));
    // A shell that hangs. The guard sees that and puts the taskbar back.
    really_end(l)
}
fn really_end(l: &[Who]) -> Result<(), No> {
    let mut r = Ok(());
    for w in &in_order(l) {
        let one = the_one(*w, PROCESS_TERMINATE).and_then(|h| unsafe { TerminateProcess(h.0, 1) }.map_err(no));
        // May have ended together with its parent
        if r.is_ok() && one.as_ref().is_err_and(|e| *e != No::Gone) { r = one; }
    }
    r
}
/// Ending these causes a bluescreen
pub fn critical(l: &[Who]) -> bool { l.iter().any(|w| the_one(*w, PROCESS_QUERY_LIMITED_INFORMATION).is_ok_and(|h| h.critical())) }
/// Process tree
pub fn tree(id: u32, all: &[Raw]) -> Vec<Who> {
    let Some(top) = all.iter().find(|p| p.id == id) else { return vec![] };
    let mut l = vec![(top.id, top.born)];
    let mut n = 0;
    while n < l.len() {
        let (id, born) = l[n];
        // A parent older than its child, otherwise the parent PID was reused
        for p in all.iter().filter(|p| p.parent == id && p.born >= born && p.id != 0) { if l.iter().all(|x| x.0 != p.id) { l.push((p.id, p.born)); } }
        n += 1;
    }
    l
}
pub fn rest(w: Who, on: bool) -> Result<(), No> { if crate::DRY { return Ok(()); } let h = the_one(w, PROCESS_SUSPEND_RESUME)?; if h.rest(on) { Ok(()) } else { Err(No::Rights) } }
pub const LEVELS: [(&str, PROCESS_CREATION_FLAGS); 6] = [("Realtime", REALTIME_PRIORITY_CLASS), ("High", HIGH_PRIORITY_CLASS), ("Above normal", ABOVE_NORMAL_PRIORITY_CLASS), ("Normal", NORMAL_PRIORITY_CLASS), ("Below normal", BELOW_NORMAL_PRIORITY_CLASS), ("Low", IDLE_PRIORITY_CLASS)];
pub fn level(w: Who) -> Option<usize> { let h = the_one(w, PROCESS_QUERY_LIMITED_INFORMATION).ok()?; let c = unsafe { GetPriorityClass(h.0) }; LEVELS.iter().position(|l| l.1.0 == c) }
pub fn set_level(w: Who, n: usize) -> Result<(), No> { if crate::DRY { return Ok(()); } unsafe { SetPriorityClass(the_one(w, PROCESS_SET_INFORMATION)?.0, LEVELS[n].1) }.map_err(no) }
/// Efficiency mode: EcoQoS and idle priority
pub fn ease(w: Who, on: bool) -> Result<(), No> {
    if crate::DRY { return Ok(()); }
    let h = the_one(w, PROCESS_SET_INFORMATION)?;
    let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 }, StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 } };
    unsafe { SetProcessInformation(h.0, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32).map_err(no)?; SetPriorityClass(h.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).map_err(no) }
}
/// Affinity mask and system mask
pub fn cores(w: Who) -> Option<(usize, usize)> { let h = the_one(w, PROCESS_QUERY_LIMITED_INFORMATION).ok()?; let (mut a, mut b) = (0, 0); unsafe { GetProcessAffinityMask(h.0, &mut a, &mut b) }.ok().map(|_| (a, b)) }
pub fn set_cores(w: Who, mask: usize) -> Result<(), No> { if crate::DRY || mask == 0 { return Ok(()); } unsafe { SetProcessAffinityMask(the_one(w, PROCESS_SET_INFORMATION)?.0, mask) }.map_err(no) }
/// Full memory dump
pub fn dump(w: Who, name: &str) -> Result<std::path::PathBuf, No> {
    if crate::DRY { return Err(No::Gone); }
    let h = the_one(w, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_DUP_HANDLE)?;
    let to = std::env::temp_dir().join(format!("{}-{}.dmp", name.trim_end_matches(".exe"), crate::stamp().replace([' ', ':'], "-")));
    unsafe {
        let f = Open(CreateFileW(&HSTRING::from(to.as_path()), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, None).map_err(no)?);
        if let Err(e) = MiniDumpWriteDump(h.0, w.0, f.0, MiniDumpWithFullMemory | MiniDumpWithHandleData | MiniDumpWithUnloadedModules | MiniDumpWithFullMemoryInfo | MiniDumpWithThreadInfo, None, None, None) { drop(f); let _ = std::fs::remove_file(&to); return Err(no(e)); }
    }
    Ok(to)
}
/// Restarts elevated. `show`: with a visible window.
pub fn as_admin(what: &str, args: &str, show: bool) {
    if crate::DRY { return; }
    let what = if what == "cmd.exe" { format!("{}system32\\cmd.exe", super::data::windows_folder()) } else { what.into() };
    let args = args.to_string();
    std::thread::spawn(move || unsafe {
        let r = ShellExecuteW(None, w!("runas"), &HSTRING::from(&what), &HSTRING::from(&args), None, if show { windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL } else { SW_HIDE });
        if r.0 as isize <= 32 { crate::log(&format!("not started as administrator: {}", r.0 as isize)); }
    });
}
pub fn elevated() -> bool { Open(unsafe { GetCurrentProcess() }).user().1 }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::procs;
    /// Ends with the test, also when that fails while it is asleep
    struct Mine(std::process::Child);
    impl Drop for Mine { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    impl std::ops::Deref for Mine { type Target = std::process::Child; fn deref(&self) -> &Self::Target { &self.0 } }
    impl std::ops::DerefMut for Mine { fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 } }
    fn stand_in() -> Mine { use std::os::windows::process::CommandExt; std::process::Command::new(r"C:\Windows\System32\ping.exe").creation_flags(0x0800_0000).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().map(Mine).unwrap() }
    fn who(id: u32) -> Who { procs::Lister::default().read().iter().find(|p| p.id == id).map(|p| (p.id, p.born)).unwrap() }
    /// Uses only processes started by the test
    #[test]
    fn stops_wakes_and_ends_a_program() {
        let mut c = stand_in();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let w = who(c.id());
        let asleep = || procs::Lister::default().read().iter().find(|p| p.id == w.0).unwrap().asleep;
        let h = the_one(w, PROCESS_SUSPEND_RESUME).unwrap();
        // A suspended thread finishes its system call first, and has to get its turn for that. Other tests raise the priority of this process and keep every core busy.
        let soon = |want: bool| { let t = std::time::Instant::now(); while asleep() != want { assert!(t.elapsed().as_secs() < 15, "still not {}", if want { "asleep" } else { "awake" }); std::thread::sleep(std::time::Duration::from_millis(20)); } println!("{want} after {:?}", t.elapsed()); };
        soon(false);
        assert!(h.rest(true)); soon(true);
        assert!(h.rest(false)); soon(false);
        assert_eq!(level(w), Some(3));
        assert!(cores(w).is_some_and(|c| c.0 != 0 && c.0 & !c.1 == 0) && !critical(&[w]));
        assert_eq!(really_end(&[(w.0, w.1 + 1)]), Ok(()));
        assert!(c.try_wait().unwrap().is_none(), "the wrong one was ended");
        assert_eq!(really_end(&[w]), Ok(()));
        assert_eq!(c.wait().unwrap().code(), Some(1));
    }
    #[test]
    fn this_process_ends_last() { let me = std::process::id(); assert_eq!(in_order(&[(5, 1), (me, 2), (3, 3), (9, 4)]), [(5, 1), (3, 3), (9, 4), (me, 2)]); }
    /// Like "Quit": the shell is asked first, then the rest is ended, and this process goes on
    #[test]
    fn our_own_shell_quits_by_itself() {
        use crate::ui::win;
        struct Shell(std::sync::Arc<std::sync::atomic::AtomicU32>);
        impl win::View for Shell { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { if m == crate::shell::QUIT { self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst); unsafe { windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0); } } None } }
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (tell, ready) = std::sync::mpsc::channel();
        let n = asked.clone();
        let shell = std::thread::spawn(move || {
            crate::monkey::apart("ours");
            let (h, _v) = win::open(Shell(n), win::floating("AntiBloat.Hub")).unwrap();
            tell.send(()).unwrap();
            win::run(|_| false);
            win::close(h);
        });
        ready.recv().unwrap();
        crate::monkey::apart("ours");
        assert!(!win::hub().is_invalid());
        let mut c = stand_in();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(end_ours(&[who(c.id())]), Ok(()));
        assert_eq!((asked.load(std::sync::atomic::Ordering::SeqCst), c.wait().unwrap().code(), win::hub().is_invalid()), (1, Some(1), true));
        shell.join().unwrap();
    }
    #[test]
    fn a_tree_has_only_younger_ones() {
        let p = |id, parent, born| Raw { id, parent, born, ..Default::default() };
        let l = [p(4, 0, 1), p(10, 4, 5), p(11, 10, 6), p(12, 11, 7), p(13, 10, 2), p(14, 14, 9)];
        assert_eq!(tree(10, &l), [(10, 5), (11, 6), (12, 7)]);
        assert_eq!(tree(14, &l), [(14, 9)]);
        assert!(tree(99, &l).is_empty());
    }
}
