//! The services of Windows: what they are, and starting and stopping them.
use std::collections::HashMap;
use windows::{Win32::System::Services::*, core::{HSTRING, PCWSTR}};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Service { pub name: String, pub title: String, pub id: u32, pub runs: bool, /** On its way from one to the other. */ pub moving: bool, pub start: &'static str, pub group: String, pub about: String }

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
/// The running services by the process they are in.
pub fn hosted() -> HashMap<u32, Vec<(String, String)>> {
    let mut m: HashMap<u32, Vec<(String, String)>> = HashMap::new();
    for s in list(SERVICE_ACTIVE) { if s.id != 0 { m.entry(s.id).or_default().push((s.name, s.title)); } }
    m
}
/// All of them. How each one starts and what it is for does not change, so it is taken from the last list.
pub fn all(last: &[Service]) -> Vec<Service> {
    let Some(m) = manager() else { return vec![] };
    let mut l = list(SERVICE_STATE_ALL);
    let known: HashMap<&str, &Service> = last.iter().map(|s| (s.name.as_str(), s)).collect();
    for s in &mut l {
        if let Some(k) = known.get(s.name.as_str()) { (s.start, s.group, s.about) = (k.start, k.group.clone(), k.about.clone()); continue; }
        unsafe {
            let Ok(h) = OpenServiceW(m.0, &HSTRING::from(&s.name), SERVICE_QUERY_CONFIG).map(Handle) else { continue };
            let (mut b, mut n) = ([0u64; 1024], 0);
            if QueryServiceConfigW(h.0, Some(b.as_mut_ptr() as _), 8192, &mut n).is_ok() {
                let c = &*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW);
                s.start = match c.dwStartType { SERVICE_AUTO_START => "Automatic", SERVICE_DEMAND_START => "Manual", SERVICE_DISABLED => "Disabled", _ => "" };
                // "svchost.exe -k netsvcs -p" is one of the group netsvcs
                let path = c.lpBinaryPathName.to_string().unwrap_or_default();
                s.group = path.split_whitespace().skip_while(|w| *w != "-k").nth(1).unwrap_or("").into();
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
/// `Err(true)`: it needs administrator rights.
pub fn act(name: &str, what: Do) -> Result<(), bool> {
    if crate::DRY { return Ok(()); }
    let no = |e: windows::core::Error| e.code() == windows::Win32::Foundation::E_ACCESSDENIED;
    let m = manager().ok_or(false)?;
    unsafe {
        let h = Handle(OpenServiceW(m.0, &HSTRING::from(name), SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS).map_err(no)?);
        let mut s = SERVICE_STATUS::default();
        if what != Do::Start { ControlService(h.0, SERVICE_CONTROL_STOP, &mut s).map_err(no)?; }
        if what == Do::Restart { for _ in 0..100 { if QueryServiceStatus(h.0, &mut s).is_ok() && s.dwCurrentState == SERVICE_STOPPED { break; } std::thread::sleep(std::time::Duration::from_millis(100)); } }
        if what != Do::Stop { StartServiceW(h.0, None::<&[PCWSTR]>).map_err(no)?; }
    }
    Ok(())
}
/// The same through the tool of Windows, after its question for administrator rights.
pub fn ask(name: &str, what: Do) {
    let (net, stop, start) = ("%SystemRoot%\\System32\\net.exe", format!("stop \"{name}\" /y"), format!("start \"{name}\""));
    let all = match what { Do::Start => format!("{net} {start}"), Do::Stop => format!("{net} {stop}"), Do::Restart => format!("{net} {stop} & {net} {start}") };
    super::act::as_admin("cmd.exe", &format!("/d /c \"{all}\""), false);
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_services() {
        let l = super::all(&[]);
        let s = l.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).expect("RpcSs");
        assert!(s.runs && s.id > 0 && s.start == "Automatic" && !s.group.is_empty() && !s.about.is_empty() && !s.title.is_empty(), "{s:?}");
        assert!(l.len() > 80 && super::hosted().contains_key(&s.id));
        // The second time nothing is asked twice, and the answer is the same
        let again = super::all(&l);
        assert_eq!(again.iter().filter(|s| s.start.is_empty()).count(), l.iter().filter(|s| s.start.is_empty()).count());
    }
}
