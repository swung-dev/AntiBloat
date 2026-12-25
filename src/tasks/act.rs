//! What can be done to a process. Before anything happens it is checked that the number still means the same process.
use crate::sys::procs::{Open, Raw};
use windows::{Win32::{Foundation::*, Storage::FileSystem::*, System::{Diagnostics::Debug::*, Threading::*}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_HIDE}}, core::{HSTRING, w}};

#[derive(PartialEq, Debug)]
pub enum No { /** Only with administrator rights. */ Rights, Gone, Other(String) }
pub type Who = (u32, i64); // id and birth

fn no(e: windows::core::Error) -> No { if e.code() == E_ACCESSDENIED { No::Rights } else if e.code() == ERROR_INVALID_PARAMETER.to_hresult() { No::Gone } else { No::Other(e.message()) } }
fn the_one(who: Who, rights: PROCESS_ACCESS_RIGHTS) -> Result<Open, No> {
    let h = unsafe { OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, who.0) }.map(Open).map_err(no)?;
    let (mut born, mut a, mut b, mut c) = Default::default();
    unsafe { GetProcessTimes(h.0, &mut born, &mut a, &mut b, &mut c) }.map_err(no)?;
    // Windows gives the numbers of ended processes to new ones
    if ((born.dwHighDateTime as i64) << 32 | born.dwLowDateTime as i64) != who.1 { return Err(No::Gone); }
    Ok(h)
}
/// Ends them without asking them. The first reason why one could not be ended, after all others were.
pub fn end(l: &[Who]) -> Result<(), No> { if crate::DRY { return Ok(()); } really_end(l) }
fn really_end(l: &[Who]) -> Result<(), No> {
    let mut r = Ok(());
    for w in l {
        let one = the_one(*w, PROCESS_TERMINATE).and_then(|h| unsafe { TerminateProcess(h.0, 1) }.map_err(no));
        // The others may have gone with the first one
        if r.is_ok() && one.as_ref().is_err_and(|e| *e != No::Gone) { r = one; }
    }
    r
}
/// Windows stops when one of these ends.
pub fn critical(l: &[Who]) -> bool { l.iter().any(|w| the_one(*w, PROCESS_QUERY_LIMITED_INFORMATION).is_ok_and(|h| h.critical())) }
/// A process and everything it has started, and what that has started.
pub fn tree(id: u32, all: &[Raw]) -> Vec<Who> {
    let Some(top) = all.iter().find(|p| p.id == id) else { return vec![] };
    let mut l = vec![(top.id, top.born)];
    let mut n = 0;
    while n < l.len() {
        let (id, born) = l[n];
        // A child is younger. An older one only has a parent whose number was given away again
        for p in all.iter().filter(|p| p.parent == id && p.born >= born && p.id != 0) { if l.iter().all(|x| x.0 != p.id) { l.push((p.id, p.born)); } }
        n += 1;
    }
    l
}
pub fn rest(w: Who, on: bool) -> Result<(), No> { if crate::DRY { return Ok(()); } let h = the_one(w, PROCESS_SUSPEND_RESUME)?; if h.rest(on) { Ok(()) } else { Err(No::Rights) } }
pub const LEVELS: [(&str, PROCESS_CREATION_FLAGS); 6] = [("Realtime", REALTIME_PRIORITY_CLASS), ("High", HIGH_PRIORITY_CLASS), ("Above normal", ABOVE_NORMAL_PRIORITY_CLASS), ("Normal", NORMAL_PRIORITY_CLASS), ("Below normal", BELOW_NORMAL_PRIORITY_CLASS), ("Low", IDLE_PRIORITY_CLASS)];
pub fn level(w: Who) -> Option<usize> { let h = the_one(w, PROCESS_QUERY_LIMITED_INFORMATION).ok()?; let c = unsafe { GetPriorityClass(h.0) }; LEVELS.iter().position(|l| l.1.0 == c) }
pub fn set_level(w: Who, n: usize) -> Result<(), No> { if crate::DRY { return Ok(()); } unsafe { SetPriorityClass(the_one(w, PROCESS_SET_INFORMATION)?.0, LEVELS[n].1) }.map_err(no) }
/// Slower and with less power, as Windows does it with its efficiency mode.
pub fn ease(w: Who, on: bool) -> Result<(), No> {
    if crate::DRY { return Ok(()); }
    let h = the_one(w, PROCESS_SET_INFORMATION)?;
    let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 }, StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 } };
    unsafe { SetProcessInformation(h.0, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32).map_err(no)?; SetPriorityClass(h.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).map_err(no) }
}
/// The cores it may use, and those there are.
pub fn cores(w: Who) -> Option<(usize, usize)> { let h = the_one(w, PROCESS_QUERY_LIMITED_INFORMATION).ok()?; let (mut a, mut b) = (0, 0); unsafe { GetProcessAffinityMask(h.0, &mut a, &mut b) }.ok().map(|_| (a, b)) }
pub fn set_cores(w: Who, mask: usize) -> Result<(), No> { if crate::DRY || mask == 0 { return Ok(()); } unsafe { SetProcessAffinityMask(the_one(w, PROCESS_SET_INFORMATION)?.0, mask) }.map_err(no) }
/// Writes down what is in its memory, for somebody who looks for a fault.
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
/// Starts something after Windows has asked for administrator rights. `show`: its window is to be seen.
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
    fn stand_in() -> std::process::Child { std::process::Command::new(r"C:\Windows\System32\ping.exe").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap() }
    fn who(id: u32) -> Who { procs::Lister::default().read().iter().find(|p| p.id == id).map(|p| (p.id, p.born)).unwrap() }
    /// Only with programs that this test has started itself.
    #[test]
    fn stops_wakes_and_ends_a_program() {
        let mut c = stand_in();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let w = who(c.id());
        let asleep = || procs::Lister::default().read().iter().find(|p| p.id == w.0).unwrap().asleep;
        let h = the_one(w, PROCESS_SUSPEND_RESUME).unwrap();
        // A thread that is inside of Windows stops a moment later
        let soon = |want: bool| (0..150).any(|_| asleep() == want || { std::thread::sleep(std::time::Duration::from_millis(20)); false });
        assert!(soon(false) && h.rest(true) && soon(true) && h.rest(false) && soon(false));
        assert_eq!(level(w), Some(3));
        assert!(cores(w).is_some_and(|c| c.0 != 0 && c.0 & !c.1 == 0) && !critical(&[w]));
        // The same number with another birth is another process
        assert_eq!(really_end(&[(w.0, w.1 + 1)]), Ok(()));
        assert!(c.try_wait().unwrap().is_none(), "the wrong one was ended");
        assert_eq!(really_end(&[w]), Ok(()));
        assert_eq!(c.wait().unwrap().code(), Some(1));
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
