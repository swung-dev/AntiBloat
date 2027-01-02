//! Ends what an entry leaves running: its services, its apps and their helpers. Nothing that Windows needs, and nothing with an open window.
use super::never;
use crate::sys::procs::{self, Raw};
use std::{collections::HashSet, time::{Duration, Instant}};
use windows::{Win32::System::{Services::*, Threading::*}, core::HSTRING};

/// Never ended, whatever the catalogue says
const KEEP: &[&str] = &[
    "system", "registry", "memory compression", "secure system", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe", "dwm.exe", "explorer.exe", "sihost.exe", "fontdrvhost.exe", "ctfmon.exe",
    "taskhostw.exe", "runtimebroker.exe", "audiodg.exe", "conhost.exe", "userinit.exe", "logonui.exe", "shellhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe", "textinputhost.exe", "applicationframehost.exe", "msmpeng.exe", "trustedinstaller.exe", "tiworker.exe", "wudfhost.exe", "hyperdesktop.exe",
];
pub fn may(exe: &str) -> bool { exe.to_lowercase().ends_with(".exe") && !KEEP.iter().any(|k| exe.eq_ignore_ascii_case(k)) }

pub fn count() -> usize { procs::Lister::default().read().len() }

/// Ends programs by file name, for example helpers of a part that is switched off
pub fn programs(names: &[String]) -> usize { if cfg!(test) || names.is_empty() { return 0; } end(|p, path| names.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) && at_home(path)) }
/// What is left of an app that was removed
pub fn package(full: &str) -> usize { if cfg!(test) || full.len() < 8 { return 0; } let part = format!(r"\{}\", full.to_lowercase()); end(|_, path| path.contains(&part)) }
/// Installed by Windows or for everybody, so not something of the user that only has the same name
fn at_home(path: &str) -> bool {
    use windows::Win32::UI::Shell::{FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86};
    // Asked from Windows, because a user can set the variables to something else
    let l = [Some(super::reach::windows()), crate::files::list::known(&FOLDERID_ProgramFiles), crate::files::list::known(&FOLDERID_ProgramFilesX86)];
    l.iter().flatten().any(|d| path.starts_with(&format!(r"{}\", d.to_string_lossy().trim_end_matches('\\').to_lowercase()))) || path.contains(r"\appdata\local\microsoft\")
}
/// Windows of somebody else who is signed in as well cannot be seen from here, so their programs are left alone
fn ours(id: u32) -> bool {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let of = |id: u32| { let mut n = 0; unsafe { ProcessIdToSessionId(id, &mut n) }.is_ok().then_some(n) };
    of(id).is_some_and(|n| n == 0 || Some(n) == of(std::process::id()))
}
fn end(which: impl Fn(&Raw, &str) -> bool) -> usize {
    let l = procs::Lister::default().read();
    let seen: HashSet<String> = crate::sys::windows::Watcher::default().list().into_iter().map(|w| w.exe.to_lowercase()).collect();
    let me = std::process::id();
    let mut n = 0;
    for p in l.iter().filter(|p| p.id > 4 && p.id != me && may(&p.name)) {
        let path = procs::path_of(p.id).to_lowercase();
        // Somebody works with it
        if path.is_empty() || !which(p, &path) || seen.contains(&path) || !ours(p.id) { continue; }
        let Some(h) = procs::open(p.id, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE) else { continue };
        if h.critical() { continue; }
        if unsafe { TerminateProcess(h.0, 1) }.is_ok() { unsafe { WaitForSingleObject(h.0, 1500); } n += 1; }
    }
    n
}

struct Handle(SC_HANDLE);
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }
#[derive(Clone, Debug)]
struct Running { name: String, id: u32 }
fn list(m: &Handle) -> Vec<Running> {
    unsafe {
        let (mut need, mut n) = (0, 0);
        let _ = EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, None, &mut need, &mut n, None, None);
        let mut b = vec![0u64; need as usize / 8 + 512];
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
        if EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(bytes), &mut need, &mut n, None, None).is_err() { return vec![]; }
        std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize).iter().map(|s| Running { name: s.lpServiceName.to_string().unwrap_or_default(), id: s.ServiceStatusProcess.dwProcessId }).collect()
    }
}
/// The service itself, and its copy for each signed-in user ("Name_1a2b3")
fn is(running: &str, name: &str) -> bool { running.eq_ignore_ascii_case(name) || running.len() > name.len() + 1 && running.is_char_boundary(name.len()) && running[..name.len()].eq_ignore_ascii_case(name) && running[name.len()..].strip_prefix('_').is_some_and(|r| r.bytes().all(|b| b.is_ascii_hexdigit())) }
/// Stops a service now, not only at the next start. Leaves it alone if something protected depends on it.
pub fn service(name: &str) -> bool {
    if cfg!(test) || never::service(name) { return false; }
    let Ok(m) = (unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) }).map(Handle) else { return false };
    let mut all = true;
    for s in list(&m).into_iter().filter(|s| is(&s.name, name)) { all &= stop(&m, &s, 0); }
    all
}
fn stop(m: &Handle, s: &Running, deep: u32) -> bool {
    unsafe {
        let Ok(h) = OpenServiceW(m.0, &HSTRING::from(&s.name), SERVICE_STOP | SERVICE_QUERY_STATUS | SERVICE_ENUMERATE_DEPENDENTS).map(Handle) else { return false };
        let (mut need, mut n) = (0, 0);
        let _ = EnumDependentServicesW(h.0, SERVICE_ACTIVE, None, 0, &mut need, &mut n);
        if need > 0 {
            let mut b = vec![0u64; need as usize / 8 + 64];
            if EnumDependentServicesW(h.0, SERVICE_ACTIVE, Some(b.as_mut_ptr() as _), (b.len() * 8) as u32, &mut need, &mut n).is_err() { return false; }
            let l: Vec<String> = std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUSW, n as usize).iter().map(|d| d.lpServiceName.to_string().unwrap_or_default()).collect();
            if deep > 3 || l.iter().any(|d| never::service(d)) { return false; }
            for d in l { if !stop(m, &Running { name: d, id: 0 }, deep + 1) { return false; } }
        }
        let mut st = SERVICE_STATUS::default();
        let _ = ControlService(h.0, SERVICE_CONTROL_STOP, &mut st);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(4) { if QueryServiceStatus(h.0, &mut st).is_ok() && st.dwCurrentState == SERVICE_STOPPED { return true; } std::thread::sleep(Duration::from_millis(80)); }
        // It doesn't listen. Its process can go if nothing else lives in there.
        let l = list(m);
        let Some(id) = l.iter().find(|x| x.name == s.name).map(|x| x.id).filter(|id| *id > 4) else { return true };
        if l.iter().filter(|x| x.id == id).count() != 1 { return false; }
        let Some(p) = procs::open(id, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION) else { return false };
        !p.critical() && TerminateProcess(p.0, 1).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    #[test]
    fn what_windows_needs_is_never_ended() {
        for k in ["csrss.exe", "LSASS.EXE", "svchost.exe", "explorer.exe", "dwm.exe", "System", "HyperDesktop.exe", "note.txt"] { assert!(!may(k), "{k}"); }
        assert!(may("CrossDeviceResume.exe"));
        for e in &crate::debloat::catalog::CATALOG.entries { for x in &e.ends { assert!(may(x), "{}: {x}", e.id); } }
        // Everything that would stop the PC is on the list or is refused as critical
        for p in procs::Lister::default().read().iter().filter(|p| p.id > 4) { if procs::open(p.id, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|h| h.critical()) { assert!(!may(&p.name), "{} is critical", p.name); } }
    }
    /// Read only. Counts the running processes that would end with a level: hosts with nothing but switched off services in them, and the helpers.
    #[test]
    #[ignore = "only counts, for a look"]
    fn what_the_levels_free_here() {
        use crate::debloat::{catalog::{CATALOG, Level, Step}, facts};
        let (procs, here) = (procs::Lister::default().read(), facts::look());
        let hosts = list(&Handle(unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) }.unwrap()));
        println!("{} processes, {} services running", procs.len(), hosts.len());
        for level in [Level::Max, Level::Minimal] {
            let l: Vec<_> = CATALOG.entries.iter().filter(|e| e.level <= level && !e.keep.iter().any(|k| here.get(k.as_str()) == Some(&true))).collect();
            let off = |s: &str| l.iter().flat_map(|e| &e.steps).any(|x| matches!(x, Step::Service { name, start: 4 } if is(s, name)));
            let gone: Vec<String> = procs.iter().filter_map(|p| {
                let s: Vec<&str> = hosts.iter().filter(|h| h.id == p.id).map(|h| h.name.as_str()).collect();
                if !s.is_empty() { return s.iter().all(|s| off(s)).then(|| format!("{} ({})", p.name, s.join(", "))); }
                l.iter().flat_map(|e| &e.ends).any(|x| x.eq_ignore_ascii_case(&p.name)).then(|| p.name.clone())
            }).collect();
            println!("{level:?}: {} would end: {}", gone.len(), gone.join("; "));
        }
    }
    #[test]
    fn a_service_and_its_copies() {
        assert!(is("PhoneSvc", "phonesvc") && is("webthreatdefusersvc_9453d", "webthreatdefusersvc") && !is("UserDataSvcX", "UserDataSvc") && !is("Phone", "PhoneSvc") && !is("PhoneSvc_", "PhoneSvc_x") && !is("BITS_backup", "BITS"));
        let m = Handle(unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) }.unwrap());
        let l = list(&m);
        assert!(l.len() > 20 && l.iter().any(|s| s.name.eq_ignore_ascii_case("RpcSs") && s.id > 4));
    }
    /// Only ends what was meant, and nothing with a window. Uses copies of ping, started by the test.
    #[test]
    fn ends_only_what_was_meant() {
        let d = std::env::temp_dir().join(format!("hyper-quiet-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let start = |n: &str| { let p = d.join(n); std::fs::copy(r"C:\Windows\System32\ping.exe", &p).unwrap(); std::process::Command::new(p).args(["-n", "60", "127.0.0.1"]).creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).spawn().unwrap() };
        let (mut a, mut b) = (start("ab-leftover.exe"), start("ab-other.exe"));
        std::thread::sleep(Duration::from_millis(300));
        let home = d.to_string_lossy().to_lowercase();
        assert_eq!(end(|p, path| p.name == "ab-leftover.exe" && path.starts_with(&home)), 1);
        assert_eq!(a.wait().unwrap().code(), Some(1));
        assert!(b.try_wait().unwrap().is_none(), "the other one goes on");
        assert!(!at_home(&format!(r"{home}\ab-other.exe")), "a program of the user with the same name is left alone");
        assert!(at_home(r"c:\windows\system32\compattelrunner.exe") && !at_home(r"c:\windows.old\x.exe") && ours(b.id()) && !ours(u32::MAX));
        b.kill().unwrap(); let _ = b.wait();
        std::thread::sleep(Duration::from_millis(200));
        std::fs::remove_dir_all(d).unwrap();
    }
}
