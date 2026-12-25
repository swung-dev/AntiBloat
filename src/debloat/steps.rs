//! One change at a time: how it stands, making it, taking it back.
use super::{catalog::Step, never, packages::{self, Found}, special};
use crate::sys::reg::{self, Raw, Root};
use serde::{Deserialize, Serialize};
use windows::{
    Win32::{Foundation::*, System::{Com::*, Services::*, TaskScheduler::*, Variant::VARIANT}},
    core::{BSTR, HSTRING},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How { Done, Open, /** Not on this PC. */ Missing }

/// How something was before. Enough to put it back exactly.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Was { Reg { value: Option<Raw>, made: Option<String> }, Service { start: u32, delayed: bool, ran: bool }, Task { on: bool }, App { list: Vec<Found> }, Special { on: bool }, /** Several values that belong together. */ Values { list: Vec<Option<Raw>> }, /** Folder of a user, and the file there as text. */ Files { list: Vec<(String, Option<String>)> }, /** Who may open a file. `None`: there was none. */ Rights { sddl: Option<String> }, /** All that was in a key. */ Key { values: Vec<(String, Raw)> } }

/// Whose settings are meant. The engine may run under another account than the user it works for.
#[derive(Clone)]
pub struct Whom(pub Option<String>);
impl Whom {
    pub(super) fn place(&self, user: bool, path: &str) -> (Root, String) { match (user, &self.0) { (false, _) => (Root::Machine, path.into()), (true, None) => (Root::User, path.into()), (true, Some(sid)) => (Root::Users, format!("{sid}\\{path}")) } }
}

pub(super) fn text(e: windows::core::Error) -> String { let m = e.message(); if m.is_empty() { format!("error {:#x}", e.code().0) } else { m.trim_end_matches(['.', '\r', '\n']).to_string() } }

// ---- services

struct Service(SC_HANDLE);
impl Drop for Service { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }
fn service(name: &str, rights: u32) -> windows::core::Result<Service> {
    unsafe { let m = Service(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?); Ok(Service(OpenServiceW(m.0, &HSTRING::from(name), rights)?)) }
}
fn service_now(name: &str) -> Option<(u32, bool, bool)> {
    let s = service(name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS).ok()?;
    unsafe {
        let mut size = 0;
        let _ = QueryServiceConfigW(s.0, None, 0, &mut size);
        let mut b = vec![0u64; size as usize / 8 + 1];
        QueryServiceConfigW(s.0, Some(b.as_mut_ptr() as _), size, &mut size).ok()?;
        let start = (*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW)).dwStartType.0;
        let mut st = SERVICE_STATUS::default();
        let _ = QueryServiceStatus(s.0, &mut st);
        let delayed = reg::dword(Root::Machine, &format!(r"SYSTEM\CurrentControlSet\Services\{name}"), "DelayedAutostart") == Some(1);
        Some((start, delayed, st.dwCurrentState == SERVICE_RUNNING))
    }
}
fn service_set(name: &str, start: u32, delayed: bool) -> windows::core::Result<()> {
    let s = service(name, SERVICE_CHANGE_CONFIG)?;
    unsafe {
        ChangeServiceConfigW(s.0, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), SERVICE_START_TYPE(start), SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None)?;
        if start == 2 { let mut d = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed.into() }; let _ = ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut d as *mut _ as _)); }
    }
    Ok(())
}
fn service_run(name: &str, run: bool) {
    unsafe {
        let mut st = SERVICE_STATUS::default();
        if run { if let Ok(s) = service(name, SERVICE_START) { let _ = StartServiceW(s.0, None); } } else if let Ok(s) = service(name, SERVICE_STOP) { let _ = ControlService(s.0, SERVICE_CONTROL_STOP, &mut st); }
    }
}

// ---- tasks

fn task(path: &str) -> windows::core::Result<IRegisteredTask> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let no = VARIANT::default();
        s.Connect(&no, &no, &no, &no)?;
        s.GetFolder(&BSTR::from("\\"))?.GetTask(&BSTR::from(path))
    }
}

/// `apps`: what `packages::mine` gave, so that it is asked only once for all entries.
pub fn how(s: &Step, whom: &Whom, apps: &[Found]) -> How {
    let done = |b: bool| if b { How::Done } else { How::Open };
    match s {
        Step::Reg { user, path, name, to } => { let (r, p) = whom.place(*user, path); done(match (reg::read(r, &p, name), to) { (None, None) => true, (Some(a), Some(b)) => a.same(b), _ => false }) }
        // "Manual" is reached by a service that is disabled, too. AntiBloat never starts more than before
        Step::Service { name, start } => service_now(name).map_or(How::Missing, |n| done(n.0 >= *start)),
        Step::Task(p) => match task(p) { Ok(t) => done(unsafe { t.Enabled() }.is_ok_and(|e| e != VARIANT_TRUE)), Err(_) => How::Missing },
        Step::App(p) => if apps.iter().any(|a| packages::fits(p, &a.name)) { How::Open } else { How::Missing },
        Step::Gone(path) => done(!reg::exists(Root::Machine, path)),
        Step::Special(n) => special::how(n, whom),
    }
}

/// How it is now, for the journal. `None`: there is nothing to change.
pub fn was(s: &Step, whom: &Whom, apps: &[Found]) -> Option<Was> {
    match s {
        Step::Reg { user, path, name, .. } => { let (r, p) = whom.place(*user, path); Some(Was::Reg { value: reg::read(r, &p, name), made: None }) }
        Step::Service { name, .. } => service_now(name).map(|(start, delayed, ran)| Was::Service { start, delayed, ran }),
        Step::Task(p) => task(p).ok().map(|t| Was::Task { on: unsafe { t.Enabled() }.is_ok_and(|e| e == VARIANT_TRUE) }),
        Step::App(p) => { let list: Vec<Found> = apps.iter().filter(|a| packages::fits(p, &a.name)).cloned().collect(); (!list.is_empty()).then_some(Was::App { list }) }
        // Only a key without others in it can be put back exactly
        Step::Gone(path) => reg::keys(Root::Machine, path).is_empty().then(|| Was::Key { values: reg::values(Root::Machine, path).into_iter().filter_map(|n| reg::read(Root::Machine, path, &n).map(|v| (n, v))).collect() }),
        Step::Special(n) => special::was(n, whom),
    }
}

/// Makes the change and looks whether it is really there. Gives back the topmost registry key it had to make.
pub fn make(s: &Step, whom: &Whom, was: &Was) -> Result<Option<String>, String> {
    let mut made = None;
    match (s, was) {
        (Step::Reg { user, path, name, to }, _) => {
            if never::key(path, name) { return Err("protected".into()); }
            let (r, p) = whom.place(*user, path);
            match to { Some(v) => made = reg::write(r, &p, name, v).map_err(text)?, None => reg::remove(r, &p, name).map_err(text)? }
        }
        (Step::Service { name, start }, _) => { if never::service(name) { return Err("protected".into()); } service_set(name, *start, false).map_err(text)?; if *start == 4 { service_run(name, false); } }
        (Step::Task(p), _) => unsafe { task(p).and_then(|t| t.SetEnabled(VARIANT_FALSE)).map_err(text)? },
        (Step::App(_), Was::App { list }) => { for f in list { packages::remove_everywhere(f)?; } return Ok(None); }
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
pub enum Back { Done, /** Somebody has changed it since, so it stays as it is. */ Changed, /** Only the Store can bring this app back. */ Store(String) }

pub fn undo(s: &Step, whom: &Whom, was: &Was) -> Result<Back, String> {
    if let Step::Special(n) = s { return special::undo(n, whom, was); }
    if !matches!(s, Step::App(_)) && how(s, whom, &[]) == How::Open { return Ok(Back::Changed); }
    match (s, was) {
        (Step::Reg { user, path, name, .. }, Was::Reg { value, made }) => {
            let (r, p) = whom.place(*user, path);
            match value { Some(v) => { reg::write(r, &p, name, v).map_err(text)?; } None => { reg::remove(r, &p, name).map_err(text)?; if let Some(top) = made { reg::remove_empty(r, &p, top); } } }
            if reg::read(r, &p, name) != *value { return Err("Windows did not keep the old value".into()); }
        }
        (Step::Service { name, .. }, Was::Service { start, delayed, ran }) => { service_set(name, *start, *delayed).map_err(text)?; if *ran { service_run(name, true); } }
        (Step::Task(p), Was::Task { on }) => if *on { unsafe { task(p).and_then(|t| t.SetEnabled(VARIANT_TRUE)).map_err(text)? } },
        (Step::App(_), Was::App { list }) => { let left = list.iter().find(|f| packages::bring_back(&f.family).is_err() && !(f.name == "Microsoft.WindowsStore" && special::store_back())); if let Some(f) = left { return Ok(Back::Store(f.family.clone())); } }
        (Step::Gone(path), Was::Key { values }) => for (n, v) in values { reg::write(Root::Machine, path, n, v).map_err(text)?; },
        _ => return Err("does not fit".into()),
    }
    Ok(Back::Done)
}
