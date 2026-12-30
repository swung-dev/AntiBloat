//! Single steps: state, apply, revert.
use super::{catalog::Step, never, packages::{self, Found}, quiet, special};
use crate::sys::reg::{self, Raw, Root};
use serde::{Deserialize, Serialize};
use windows::{
    Win32::{Foundation::*, System::{Com::*, Services::*, TaskScheduler::*, Variant::VARIANT}},
    core::{BSTR, HSTRING},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How { Done, Open, Missing }

/// Previous state, enough to restore it
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Was { Reg { value: Option<Raw>, made: Option<String> }, Service { start: u32, delayed: bool, ran: bool }, Task { on: bool }, App { list: Vec<Found> }, Special { on: bool }, Values { list: Vec<Option<Raw>> }, /** User folder and file content */ Files { list: Vec<(String, Option<String>)> }, /** SDDL. `None`: not set. */ Rights { sddl: Option<String> }, Key { values: Vec<(String, Raw)> } }

/// Target user. The engine may run under another account.
#[derive(Clone)]
pub struct Whom(pub Option<String>);
impl Whom {
    pub(super) fn place(&self, user: bool, path: &str) -> (Root, String) { match (user, &self.0) { (false, _) => (Root::Machine, path.into()), (true, None) => (Root::User, path.into()), (true, Some(sid)) => (Root::Users, format!("{sid}\\{path}")) } }
}

pub(super) fn text(e: windows::core::Error) -> String { let m = e.message(); if m.is_empty() { format!("error {:#x}", e.code().0) } else { m.trim_end_matches(['.', '\r', '\n']).to_string() } }


struct Service(SC_HANDLE);
impl Drop for Service { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }
fn service(name: &str, rights: u32) -> windows::core::Result<Service> {
    // One connection for all the questions of a thread
    thread_local!(static MANAGER: Option<Service> = unsafe { OpenSCManagerW(None, None, SC_MANAGER_CONNECT) }.ok().map(Service));
    MANAGER.with(|m| Ok(Service(unsafe { OpenServiceW(m.as_ref().ok_or(E_FAIL)?.0, &HSTRING::from(name), rights)? })))
}
const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
/// Windows makes a copy of these for each user who signs in
fn template(kind: u32) -> bool { kind & 0x40 != 0 && kind & 0x80 == 0 }
fn service_now(name: &str) -> Option<(u32, bool, bool)> {
    let s = service(name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS).ok()?;
    unsafe {
        let mut size = 0;
        let _ = QueryServiceConfigW(s.0, None, 0, &mut size);
        let mut b = vec![0u64; size as usize / 8 + 1];
        QueryServiceConfigW(s.0, Some(b.as_mut_ptr() as _), size, &mut size).ok()?;
        let c = &*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW);
        let start = if template(c.dwServiceType.0) { reg::dword(Root::Machine, &format!(r"{SERVICES}\{name}"), "Start").unwrap_or(c.dwStartType.0) } else { c.dwStartType.0 };
        let mut st = SERVICE_STATUS::default();
        let _ = QueryServiceStatus(s.0, &mut st);
        let delayed = reg::dword(Root::Machine, &format!(r"{SERVICES}\{name}"), "DelayedAutostart") == Some(1);
        Some((start, delayed, st.dwCurrentState == SERVICE_RUNNING))
    }
}
fn service_set(name: &str, start: u32, delayed: bool) -> windows::core::Result<()> {
    // The service manager doesn't change templates, only the registry does
    let key = format!(r"{SERVICES}\{name}");
    if template(reg::dword(Root::Machine, &key, "Type").unwrap_or(0)) { return reg::write(Root::Machine, &key, "Start", &Raw::dword(start)).map(|_| ()); }
    let s = service(name, SERVICE_CHANGE_CONFIG)?;
    unsafe {
        ChangeServiceConfigW(s.0, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), SERVICE_START_TYPE(start), SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None)?;
        if start == 2 { let mut d = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed.into() }; let _ = ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut d as *mut _ as _)); }
    }
    Ok(())
}
/// Starts a service, also one that was switched off
pub fn wake(name: &str) -> windows::core::Result<()> { unsafe { let s = service(name, SERVICE_START | SERVICE_CHANGE_CONFIG)?; let _ = ChangeServiceConfigW(s.0, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), SERVICE_DEMAND_START, SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None); StartServiceW(s.0, None) } }
fn service_start(name: &str) { unsafe { if let Ok(s) = service(name, SERVICE_START) { let _ = StartServiceW(s.0, None); } } }


fn task(path: &str) -> windows::core::Result<IRegisteredTask> {
    // Connecting takes longer than the question. Leaked on purpose: COM may already be gone when the thread ends
    thread_local!(static ROOT: std::cell::RefCell<std::mem::ManuallyDrop<Option<ITaskFolder>>> = const { std::cell::RefCell::new(std::mem::ManuallyDrop::new(None)) });
    let ask = |r: &ITaskFolder| unsafe { r.GetTask(&BSTR::from(path)) };
    ROOT.with_borrow_mut(|r| {
        if r.is_none() {
            let new = unsafe {
                let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                let no = VARIANT::default();
                s.Connect(&no, &no, &no, &no)?;
                s.GetFolder(&BSTR::from("\\"))?
            };
            **r = Some(new);
        }
        let a = ask(r.as_ref().ok_or(E_FAIL)?);
        // The service of Windows was restarted: connect again the next time
        if a.as_ref().is_err_and(|e| e.code().0 as u32 >> 16 == 0x8007 && !matches!(e.code().0 as u32 & 0xFFFF, 2 | 3 | 5)) { **r = None; }
        a
    })
}

/// `apps`: result of `packages::mine`, passed in so it's queried only once
pub fn how(s: &Step, whom: &Whom, apps: &[Found]) -> How {
    let done = |b: bool| if b { How::Done } else { How::Open };
    match s {
        Step::Reg { user, path, name, to } => { let (r, p) = whom.place(*user, path); done(match (reg::read(r, &p, name), to) { (None, None) => true, (Some(a), Some(b)) => a.same(b), _ => false }) }
        // "Manual" also counts as done for a disabled service
        Step::Service { name, start } => service_now(name).map_or(How::Missing, |n| done(n.0 >= *start)),
        Step::Task(p) => match task(p) { Ok(t) => done(unsafe { t.Enabled() }.is_ok_and(|e| e != VARIANT_TRUE)), Err(_) => How::Missing },
        Step::App(p) => if apps.iter().any(|a| packages::fits(p, &a.name)) { How::Open } else { How::Missing },
        Step::Gone(path) => done(!reg::exists(Root::Machine, path)),
        Step::Special(n) => special::how(n, whom),
    }
}

/// Current state for the journal. `None`: nothing to do.
pub fn was(s: &Step, whom: &Whom, apps: &[Found]) -> Option<Was> {
    match s {
        Step::Reg { user, path, name, .. } => { let (r, p) = whom.place(*user, path); Some(Was::Reg { value: reg::read(r, &p, name), made: None }) }
        Step::Service { name, .. } => service_now(name).map(|(start, delayed, ran)| Was::Service { start, delayed, ran }),
        Step::Task(p) => task(p).ok().map(|t| Was::Task { on: unsafe { t.Enabled() }.is_ok_and(|e| e == VARIANT_TRUE) }),
        Step::App(p) => { let list: Vec<Found> = apps.iter().filter(|a| packages::fits(p, &a.name)).cloned().collect(); (!list.is_empty()).then_some(Was::App { list }) }
        // Only keys without subkeys can be restored
        Step::Gone(path) => reg::keys(Root::Machine, path).is_empty().then(|| Was::Key { values: reg::values(Root::Machine, path).into_iter().filter_map(|n| reg::read(Root::Machine, path, &n).map(|v| (n, v))).collect() }),
        Step::Special(n) => special::was(n, whom),
    }
}

/// Applies and verifies. Returns the topmost key it created.
pub fn make(s: &Step, whom: &Whom, was: &Was) -> Result<Option<String>, String> {
    let mut made = None;
    match (s, was) {
        (Step::Reg { user, path, name, to }, _) => {
            if never::key(path, name) { return Err("protected".into()); }
            let (r, p) = whom.place(*user, path);
            match to { Some(v) => made = reg::write(r, &p, name, v).map_err(text)?, None => reg::remove(r, &p, name).map_err(text)? }
        }
        (Step::Service { name, start }, _) => { if never::service(name) { return Err("protected".into()); } service_set(name, *start, false).map_err(text)?; quiet::service(name); }
        (Step::Task(p), _) => unsafe { task(p).and_then(|t| { t.SetEnabled(VARIANT_FALSE)?; let _ = t.Stop(0); Ok(()) }).map_err(text)? },
        (Step::App(_), Was::App { list }) => { for f in list { packages::remove_everywhere(f)?; quiet::package(&f.full); } return Ok(None); }
        (Step::Gone(path), Was::Key { values }) => {
            if never::key(path, "") { return Err("protected".into()); }
            for (n, _) in values { reg::remove(Root::Machine, path, n).map_err(text)?; }
            reg::remove_empty(Root::Machine, path, path);
        }
        (Step::Special(n), _) => return special::make(n, whom, was).map(|_| None),
        _ => return Err("does not fit".into()),
    }
    if how(s, whom, &[]) == How::Done { Ok(made) } else { Err("Windows did not keep the change".into()) }
}

#[derive(PartialEq, Debug)]
pub enum Back { Done, /** Changed by someone else since, left alone */ Changed, /** Has to be reinstalled from the Store */ Store(String) }

pub fn undo(s: &Step, whom: &Whom, was: &Was) -> Result<Back, String> {
    if let Step::Special(n) = s { return special::undo(n, whom, was); }
    if !matches!(s, Step::App(_)) && how(s, whom, &[]) == How::Open { return Ok(Back::Changed); }
    match (s, was) {
        (Step::Reg { user, path, name, .. }, Was::Reg { value, made }) => {
            let (r, p) = whom.place(*user, path);
            match value { Some(v) => { reg::write(r, &p, name, v).map_err(text)?; } None => { reg::remove(r, &p, name).map_err(text)?; if let Some(top) = made { reg::remove_empty(r, &p, top); } } }
            if reg::read(r, &p, name) != *value { return Err("Windows did not keep the old value".into()); }
        }
        (Step::Service { name, .. }, Was::Service { start, delayed, ran }) => { service_set(name, *start, *delayed).map_err(text)?; if *ran { service_start(name); } }
        (Step::Task(p), Was::Task { on }) => if *on { unsafe { task(p).and_then(|t| t.SetEnabled(VARIANT_TRUE)).map_err(text)? } },
        (Step::App(_), Was::App { list }) => { let left = list.iter().find(|f| packages::bring_back(&f.family).is_err() && !(f.name == "Microsoft.WindowsStore" && special::store_back())); if let Some(f) = left { return Ok(Back::Store(f.family.clone())); } }
        (Step::Gone(path), Was::Key { values }) => for (n, v) in values { reg::write(Root::Machine, path, n, v).map_err(text)?; },
        _ => return Err("does not fit".into()),
    }
    Ok(Back::Done)
}
