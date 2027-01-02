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
pub enum Was { Reg { value: Option<Raw>, made: Option<String> }, Service { start: u32, delayed: bool, ran: bool }, Task { on: bool }, App { list: Vec<Found> }, Special { on: bool }, Values { list: Vec<Option<Raw>> }, /** User folder and file content */ Files { list: Vec<(String, Option<String>)> }, /** SDDL. `None`: not set. */ Rights { sddl: Option<String> }, Key { values: Vec<(String, Raw)> }, /** Paths of programs, see `allow` */ Allowed { added: Vec<String>, gone: Vec<String> } }

/// Target user. The engine may run under another account.
#[derive(Clone)]
pub struct Whom(pub Option<String>);
impl Whom {
    pub(super) fn place(&self, user: bool, path: &str) -> (Root, String) { match (user, &self.0) { (false, _) => (Root::Machine, path.into()), (true, None) => (Root::User, path.into()), (true, Some(sid)) => (Root::Users, format!("{sid}\\{path}")) } }
    pub(super) fn sid(&self) -> String { self.0.clone().unwrap_or_else(super::engine::sid) }
    /// Whether the settings of this account can be reached. Windows only loads them while it is signed in.
    pub(super) fn here(&self) -> bool { self.0.as_ref().is_none_or(|sid| reg::exists(Root::Users, sid)) }
}
impl Step {
    /// Changes something that belongs to one account, not to the whole PC. An app goes for everybody, but comes back only for the one who asks.
    pub fn personal(&self) -> bool { match self { Step::Reg { user, .. } => *user, Step::App(_) => true, Step::Special(n) => special::personal(n), _ => false } }
    /// The place in Windows that it changes, if other entries can change the same one: some go further than others, and those of an earlier version were cut in another way
    pub(super) fn place(&self) -> Option<String> { Some(match self { Step::Reg { user, path, name, .. } => format!("{user}|{path}|{name}"), Step::Service { name, .. } => format!("service|{name}"), Step::Task(p) => format!("task|{p}"), Step::Special(n) => format!("part|{}", special::part(n)?.0), _ => return None }.to_lowercase()) }
    /// `was` is what this step leaves behind, and nothing of somebody else
    pub(super) fn leaves(&self, was: &Was) -> bool { match (self, was) { (Step::Reg { to: Some(a), .. }, Was::Reg { value: Some(b), .. }) => b.same(a), (Step::Reg { to: None, .. }, Was::Reg { value: None, .. }) => true, (Step::Service { start: a, .. }, Was::Service { start: b, .. }) => a == b, (Step::Task(_), Was::Task { on }) => !on, (Step::Special(n), Was::Special { on }) => special::part(n).is_some_and(|p| p.1 == *on), _ => false } }
}

pub(super) fn text(e: windows::core::Error) -> String { let m = e.message(); if m.is_empty() { format!("Windows refused it ({:#x})", e.code().0) } else { format!("Windows refused it: {} ({:#x})", m.trim_end_matches(['.', '\r', '\n', ' ']), e.code().0) } }


/// For people who read it in the list of results
pub(super) const NEVER: &str = "Hyper-Suite never touches this part of Windows";
pub(super) const FOREIGN: &str = "the saved value does not belong to this entry";
pub(super) const DAMAGED: &str = "the saved record is damaged, so this one cannot be undone by itself. A restore point can";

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
        Step::App(p) => { let mut list: Vec<Found> = apps.iter().filter(|a| packages::fits(p, &a.name)).cloned().collect(); if !list.is_empty() { let new = packages::for_new_ones(); for f in &mut list { f.new = new.contains(&f.family); } } (!list.is_empty()).then_some(Was::App { list }) }
        // Only keys without subkeys can be restored
        Step::Gone(path) => reg::keys(Root::Machine, path).is_empty().then(|| Was::Key { values: reg::values(Root::Machine, path).into_iter().filter_map(|n| reg::read(Root::Machine, path, &n).map(|v| (n, v))).collect() }),
        Step::Special(n) => special::was(n, whom),
    }
}

/// Applies and verifies. Returns the topmost key it created. After an error nothing of it stays, as far as Windows lets us.
pub fn make(s: &Step, whom: &Whom, was: &Was) -> Result<Option<String>, String> {
    if forbidden(s) { return Err(NEVER.into()); }
    if s.personal() && !whom.here() { return Err("this account is not signed in".into()); }
    let r = apply(s, whom, was);
    if r.is_err() && !settled(s, whom, was) { let _ = match s { Step::App(_) => Ok(()), Step::Special(n) => special::mend(n, whom, was), _ => restore(s, whom, was).map(|_| ()) }; }
    r
}
/// What `never` protects, whatever the catalogue or the journal says
fn forbidden(s: &Step) -> bool { match s { Step::Reg { path, name, .. } => never::key(path, name), Step::Gone(path) => never::key(path, ""), Step::Service { name, .. } => never::service(name), Step::Task(p) => never::task(p), Step::App(_) | Step::Special(_) => false } }
/// It is again as it was noted
pub(super) fn settled(s: &Step, whom: &Whom, old: &Was) -> bool {
    let apps = if matches!(s, Step::App(_)) { packages::of(whom.0.as_deref().unwrap_or("")) } else { vec![] };
    match (was(s, whom, &apps), old) {
        (Some(Was::Reg { value: a, .. }), Was::Reg { value: b, .. }) => a == *b,
        (Some(Was::Service { start: a, delayed: d, .. }), Was::Service { start: b, delayed: e, .. }) => a == *b && (a != 2 || d == *e),
        (now, old) => now.as_ref() == Some(old),
    }
}
fn apply(s: &Step, whom: &Whom, was: &Was) -> Result<Option<String>, String> {
    let mut made = None;
    match (s, was) {
        (Step::Reg { user, path, name, to }, _) => {
            let (r, p) = whom.place(*user, path);
            match to { Some(v) => made = reg::write(r, &p, name, v).map_err(text)?, None => reg::remove(r, &p, name).map_err(text)? }
        }
        (Step::Service { name, start }, _) => { service_set(name, *start, false).map_err(text)?; quiet::service(name); }
        (Step::Task(p), _) => unsafe { task(p).and_then(|t| { t.SetEnabled(VARIANT_FALSE)?; let _ = t.Stop(0); Ok(()) }).map_err(text)? },
        (Step::App(_), Was::App { list }) => { for f in list { packages::remove_everywhere(f)?; quiet::package(&f.full); } return Ok(None); }
        (Step::Gone(path), Was::Key { values }) => {
            for (n, _) in values { reg::remove(Root::Machine, path, n).map_err(text)?; }
            reg::remove_empty(Root::Machine, path, path);
        }
        (Step::Special(n), _) => return special::make(n, whom, was).map(|_| None),
        _ => return Err(FOREIGN.into()),
    }
    if how(s, whom, &[]) == How::Done { Ok(made) } else { Err("Windows did not keep the change".into()) }
}

#[derive(PartialEq, Debug)]
pub enum Back { Done, /** Changed by someone else since, left alone */ Changed, /** Apps that Windows has no copy of any more, or that belong to the account that asked. The normal part of Hyper-Suite looks after them */ Store(Vec<String>) }

/// Takes a change back. What the journal says is checked like something from outside.
pub fn undo(s: &Step, whom: &Whom, was: &Was) -> Result<Back, String> {
    if forbidden(s) { return Err(NEVER.into()); }
    if s.personal() && !whom.here() { return Err("this belongs to an account that is not signed in".into()); }
    // It never happened, or somebody has put it back already
    if !matches!(s, Step::App(_)) && !matches!(s, Step::Special(n) if special::waits(n) || n == "keep") && settled(s, whom, was) { return Ok(Back::Done); }
    if let Step::Special(n) = s { return special::undo(n, whom, was); }
    match how(s, whom, &[]) {
        How::Open if !matches!(s, Step::App(_)) => return Ok(Back::Changed),
        // Somebody has gone further, from "only when needed" to "never"
        How::Done if matches!(s, Step::Service { name, start } if service_now(name).is_some_and(|n| n.0 != *start)) => return Ok(Back::Changed),
        // A large update has taken the service or the task out of Windows
        How::Missing if matches!(s, Step::Service { .. } | Step::Task(_)) => return Ok(Back::Changed),
        _ => {}
    }
    restore(s, whom, was)
}
fn restore(s: &Step, whom: &Whom, was: &Was) -> Result<Back, String> {
    match (s, was) {
        (Step::Reg { user, path, name, .. }, Was::Reg { value, made }) => {
            let (r, p) = whom.place(*user, path);
            match value { Some(v) => { reg::write(r, &p, name, v).map_err(text)?; } None => { reg::remove(r, &p, name).map_err(text)?; if let Some(top) = made { reg::remove_empty(r, &p, top); } } }
            if reg::read(r, &p, name) != *value { return Err("Windows did not keep the old value".into()); }
        }
        (Step::Service { name, .. }, Was::Service { start, delayed, ran }) => { service_set(name, *start, *delayed).map_err(text)?; if *ran { service_start(name); } }
        (Step::Task(p), Was::Task { on }) => if *on { unsafe { task(p).and_then(|t| t.SetEnabled(VARIANT_TRUE)).map_err(text)? } },
        // Another account has asked: its own part brings the app back there, see `engine::Running`
        (Step::App(_), Was::App { list }) => { let l: Vec<String> = list.iter().filter(|f| whom.0.is_some() || f.name == packages::STORE || packages::bring_back(&f.family).map(|()| if f.new { packages::give_new_ones(&f.family) }).is_err()).map(|f| f.family.clone()).collect(); if !l.is_empty() { return Ok(Back::Store(l)); } }
        (Step::Gone(path), Was::Key { values }) => for (n, v) in values { reg::write(Root::Machine, path, n, v).map_err(text)?; },
        _ => return Err(FOREIGN.into()),
    }
    Ok(Back::Done)
}
