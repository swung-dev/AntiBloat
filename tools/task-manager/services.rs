//! Service list, start and stop.
use std::collections::HashMap;
use super::act::No;
use windows::{Win32::{Foundation::*, System::{Services::*, Threading::{INFINITE, WaitForSingleObject}}, UI::Shell::*}, core::{HSTRING, PCWSTR, w}};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Service { pub name: String, pub title: String, pub id: u32, pub runs: bool, /** Starting or stopping */ pub moving: bool, pub start: &'static str, pub group: String, /** Its command line */ pub path: String, pub about: String, /** Services that have to run for this one */ pub needs: Vec<String> }

struct Handle(SC_HANDLE);
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }
fn manager() -> Option<Handle> { unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) }.ok().map(Handle) }

fn list(state: ENUM_SERVICE_STATE) -> Vec<Service> {
    let Some(m) = manager() else { return vec![] };
    let mut b = vec![0u64; 32 << 10];
    let (mut l, mut next) = (vec![], 0u32);
    loop {
        let (mut need, mut n) = (0, 0);
        let bytes = unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8) };
        let r = unsafe { EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, state, Some(bytes), &mut need, &mut n, Some(&mut next), None) };
        let all = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) };
        for s in all {
            let p = &s.ServiceStatusProcess;
            l.push(Service { name: unsafe { s.lpServiceName.to_string() }.unwrap_or_default(), title: unsafe { s.lpDisplayName.to_string() }.unwrap_or_default(), id: p.dwProcessId, runs: p.dwCurrentState == SERVICE_RUNNING, moving: !matches!(p.dwCurrentState, SERVICE_RUNNING | SERVICE_STOPPED | SERVICE_PAUSED), ..Default::default() });
        }
        if r.is_ok() || n == 0 { return l; }
    }
}
/// PID to running services
pub fn hosted() -> HashMap<u32, Vec<(String, String)>> {
    let mut m: HashMap<u32, Vec<(String, String)>> = HashMap::new();
    for s in list(SERVICE_ACTIVE) { if s.id != 0 { m.entry(s.id).or_default().push((s.name, s.title)); } }
    m
}
/// Start type and description are reused from the previous list
pub fn all(last: &[Service]) -> Vec<Service> {
    let Some(m) = manager() else { return vec![] };
    let mut l = list(SERVICE_STATE_ALL);
    let known: HashMap<&str, &Service> = last.iter().map(|s| (s.name.as_str(), s)).collect();
    for s in &mut l {
        if let Some(k) = known.get(s.name.as_str()) { (s.start, s.group, s.path, s.about, s.needs) = (k.start, k.group.clone(), k.path.clone(), k.about.clone(), k.needs.clone()); continue; }
        unsafe {
            let Ok(h) = OpenServiceW(m.0, &HSTRING::from(&s.name), SERVICE_QUERY_CONFIG).map(Handle) else { continue };
            let (mut b, mut n) = ([0u64; 1024], 0);
            if QueryServiceConfigW(h.0, Some(b.as_mut_ptr() as _), 8192, &mut n).is_ok() {
                let c = &*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW);
                s.start = match c.dwStartType { SERVICE_AUTO_START => "Automatic", SERVICE_DEMAND_START => "Manual", SERVICE_DISABLED => "Disabled", _ => "" };
                // Service group from the svchost command line
                let path = c.lpBinaryPathName.to_string().unwrap_or_default();
                s.group = path.split_whitespace().skip_while(|w| *w != "-k").nth(1).unwrap_or("").into();
                s.path = path;
                // One name after the other. With a plus it is a group.
                let mut at = c.lpDependencies.0 as *const u16;
                while !at.is_null() && *at != 0 { let n = PCWSTR(at); s.needs.extend(n.to_string().ok().filter(|n| !n.starts_with('+'))); at = at.add(n.as_wide().len() + 1); }
            }
            let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, 8192);
            if QueryServiceConfig2W(h.0, SERVICE_CONFIG_DESCRIPTION, Some(bytes), &mut n).is_ok() { let d = (*(b.as_ptr() as *const SERVICE_DESCRIPTIONW)).lpDescription; if !d.is_null() { s.about = d.to_string().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "); } }
        }
    }
    l.sort_by_key(|s| s.title.to_lowercase());
    l
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Start, Stop, Restart }
fn no(e: windows::core::Error) -> No { if e.code() == E_ACCESSDENIED { No::Rights } else { No::Other(format!("Windows did not do it: {}", e.message().trim().trim_end_matches('.'))) } }
fn open(name: &str, rights: u32) -> Result<Handle, No> { let m = manager().ok_or(No::Rights)?; unsafe { OpenServiceW(m.0, &HSTRING::from(name), rights) }.map(Handle).map_err(no) }
fn state(h: &Handle) -> SERVICE_STATUS_CURRENT_STATE { let mut s = SERVICE_STATUS::default(); unsafe { let _ = QueryServiceStatus(h.0, &mut s); } s.dwCurrentState }
fn becomes(h: &Handle, want: SERVICE_STATUS_CURRENT_STATE) -> bool { (0..150).any(|_| { let there = state(h) == want; if !there { std::thread::sleep(std::time::Duration::from_millis(100)); } there }) }
/// The running services that need this one, in the order in which they have to stop. Out of what each of them says it needs, because Windows tells only administrators for some.
pub fn needing<'a>(all: &'a [Service], name: &str) -> Vec<&'a Service> {
    fn go<'a>(all: &'a [Service], name: &str, met: &mut Vec<&'a str>, l: &mut Vec<&'a Service>) {
        for s in all.iter().filter(|s| s.runs && s.needs.iter().any(|n| n.eq_ignore_ascii_case(name))) { if !met.contains(&s.name.as_str()) { met.push(&s.name); go(all, &s.name, met, l); l.push(s); } }
    }
    let mut l = vec![];
    go(all, name, &mut vec![], &mut l);
    l
}
/// Those that need it stop first, and a restart brings them back
pub fn act(name: &str, what: Do, needing: &[String]) -> Result<(), No> {
    if crate::DRY { return Ok(()); }
    // All of them are asked for before the first one stops
    let l = needing.iter().filter(|_| what != Do::Start).map(String::as_str).chain([name]).map(|n| open(n, SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS)).collect::<Result<Vec<_>, _>>()?;
    if what != Do::Start { for h in &l { let mut s = SERVICE_STATUS::default(); unsafe { ControlService(h.0, SERVICE_CONTROL_STOP, &mut s) }.or_else(|e| if e.code() == ERROR_SERVICE_NOT_ACTIVE.to_hresult() { Ok(()) } else { Err(e) }).map_err(no)?; if !becomes(h, SERVICE_STOPPED) { return Err(No::Other("The service does not stop".into())); } } }
    if what != Do::Stop { for h in l.iter().rev() { unsafe { StartServiceW(h.0, None::<&[PCWSTR]>) }.or_else(|e| if e.code() == ERROR_SERVICE_ALREADY_RUNNING.to_hresult() { Ok(()) } else { Err(e) }).map_err(no)?; } }
    Ok(())
}
/// The same as a command line for net.exe. `None`: a name that would mean something else in it.
fn line(name: &str, what: Do, needing: &[String]) -> Option<String> {
    let net = format!("\"{}\"", crate::sys::system("net.exe").display());
    if needing.iter().map(String::as_str).chain([name]).any(|n| n.is_empty() || n.contains(|c: char| c.is_control() || "\"%&|<>^!".contains(c))) { return None; }
    let start = |n: &str| format!("{net} start \"{n}\"");
    let stop = format!("{net} stop \"{name}\" /y");
    Some(match what { Do::Start => start(name), Do::Stop => stop, Do::Restart => [stop, start(name)].into_iter().chain(needing.iter().rev().map(|n| start(n))).collect::<Vec<_>>().join(" & ") })
}
/// With the question of Windows for the rights of an administrator, and says what became of it
pub fn ask(name: &str, what: Do, needing: &[String]) -> Result<(), No> {
    if crate::DRY { return Ok(()); }
    // /s: the first and the last quote belong to cmd, all others to the line
    let args = HSTRING::from(format!("/d /s /c \"{}\"", line(name, what, needing).ok_or(No::Rights)?));
    let cmd = HSTRING::from(crate::sys::system("cmd.exe").as_path());
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(cmd.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: 0, ..Default::default() };
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut i) { return Err(No::Other(if e.code() == ERROR_CANCELLED.to_hresult() { "Nothing was changed".into() } else { e.message() })); }
        WaitForSingleObject(i.hProcess, INFINITE);
        let _ = CloseHandle(i.hProcess);
    }
    if becomes(&open(name, SERVICE_QUERY_STATUS)?, if what == Do::Stop { SERVICE_STOPPED } else { SERVICE_RUNNING }) { Ok(()) } else { Err(No::Other("Windows did not do it. The service may not allow it".into())) }
}
/// What somebody should know before a service stops, and how it comes back
pub fn warning(s: &Service, needing: &[String]) -> String {
    let mut l = vec![];
    if crate::debloat::never::service(&s.name) { l.push("Windows needs this one for updates, signing in, security, sound or the network. Something will not work until it runs again.".to_string()); }
    if !needing.is_empty() { l.push(format!("{} with it: {}{}.", if needing.len() == 1 { "Another one stops" } else { "Others stop" }, needing.iter().take(6).cloned().collect::<Vec<_>>().join(", "), if needing.len() > 6 { format!(" and {} more", needing.len() - 6) } else { String::new() })); }
    l.push(if s.start == "Automatic" { "You can start it again here, and Windows starts it again by itself the next time the PC starts.".into() } else { "You can start it again here.".into() });
    l.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Nothing is started or stopped here
    #[test]
    fn stops_with_a_warning_and_brings_all_back() {
        let all = all(&[]);
        let l = needing(&all, "RpcSs");
        assert!(l.len() > 10 && needing(&all, "no such service").is_empty(), "{l:?}");
        // Nobody stops before those that need it
        for (n, s) in l.iter().enumerate() { assert!(l[n + 1..].iter().all(|x| !x.needs.iter().any(|d| d.eq_ignore_ascii_case(&s.name))), "{}", s.name); }
        assert!(crate::sys::system("net.exe").is_file() && crate::sys::system("cmd.exe").is_file());
        let net = format!("\"{}\"", crate::sys::system("net.exe").display());
        let two = ["Outer".to_string(), "Inner one".to_string()];
        assert_eq!(line("X", Do::Restart, &two).unwrap(), format!("{net} stop \"X\" /y & {net} start \"X\" & {net} start \"Inner one\" & {net} start \"Outer\""));
        assert_eq!((line("X", Do::Stop, &two).unwrap(), line("X", Do::Start, &[]).unwrap()), (format!("{net} stop \"X\" /y"), format!("{net} start \"X\"")));
        for bad in ["a\" & calc & \"", "%PATH%", ""] { assert!(line(bad, Do::Stop, &[]).is_none() && line("X", Do::Restart, &[bad.to_string()]).is_none(), "{bad}"); }
        let s = |name: &str, start| Service { name: name.into(), start, ..Default::default() };
        assert!(warning(&s("Audiosrv", "Automatic"), &[]).starts_with("Windows needs this one") && warning(&s("Audiosrv", "Automatic"), &[]).contains("next time the PC starts"));
        assert_eq!(warning(&s("Tool", "Manual"), &["Helper".into()]), "Another one stops with it: Helper. You can start it again here.");
    }
    #[test]
    fn knows_the_services() {
        let l = super::all(&[]);
        let s = l.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).expect("RpcSs");
        assert!(s.runs && s.id > 0 && s.start == "Automatic" && !s.group.is_empty() && !s.about.is_empty() && !s.title.is_empty(), "{s:?}");
        assert!(l.len() > 80 && super::hosted().contains_key(&s.id));
        let again = super::all(&l);
        assert_eq!(again.iter().filter(|s| s.start.is_empty()).count(), l.iter().filter(|s| s.start.is_empty()).count());
    }
}
