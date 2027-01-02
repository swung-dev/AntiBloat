//! "Keep it switched off": a task that runs once after signing in, switches off again what Windows has switched on, and ends. Nothing stays in the background.
use super::{catalog::{CATALOG, Entry, Step}, engine, journal::{self, Record}, steps::{self, How, Whom, text}};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW}, System::{Com::*, TaskScheduler::*, Variant::VARIANT}},
    core::{BSTR, HSTRING, PCWSTR},
};

/// As it was called when the list of changes began, see `journal::old`
fn name() -> BSTR { BSTR::from(if journal::old() { "AntiBloat Keep" } else { "Hyper Keep" }) }
/// Everybody may see the task, only administrators may change it
const RIGHTS: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;BU)";

/// The task has all rights, so its program lies where only administrators can write
fn program() -> PathBuf { journal::folder().join(if journal::old() { "AntiBloat.exe" } else { "HyperDesktop.exe" }) }

pub(crate) fn root() -> windows::core::Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let no = VARIANT::default();
        s.Connect(&no, &no, &no, &no)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
pub(crate) fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
/// `home`: the installed program. Once that is gone, the task takes itself away.
fn plan(sid: &str, program: &Path, home: &Path) -> String {
    let (program, home) = (safe(&program.to_string_lossy()), safe(&home.to_string_lossy()));
    format!(r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Hyper-Suite</Author><Description>Switches off again what Windows has switched on by itself. Runs for a few seconds after you sign in. Hyper-Suite takes it away when you undo "Keep it switched off".</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><Delay>PT1M</Delay></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT5M</ExecutionTimeLimit><Priority>7</Priority></Settings>
<Actions Context="Author"><Exec><Command>"{program}"</Command><Arguments>--keep "{home}"</Arguments></Exec></Actions>
</Task>"#)
}
pub(crate) fn register(name: &BSTR, xml: &str, how: TASK_CREATION) -> windows::core::Result<()> {
    let no = VARIANT::default();
    unsafe { root()?.RegisterTask(name, &BSTR::from(xml), how.0, &no, &no, TASK_LOGON_INTERACTIVE_TOKEN, &VARIANT::from(RIGHTS)) }.map(|_| ())
        // Windows says yes without a task when it only had to check
        .or_else(|e| if e.code().is_ok() { Ok(()) } else { Err(e) })
}

pub fn there() -> bool { program().exists() && unsafe { root().and_then(|r| r.GetTask(&name())).and_then(|t| t.Enabled()) }.is_ok_and(|e| e.as_bool()) }

/// Copies the running program to where the task finds it, also after an update of Hyper
fn copy() -> Result<PathBuf, String> { copy_to(&program()) }
/// Returns where the running program lies. `to`: in a folder that only administrators can write to
pub(crate) fn copy_to(to: &Path) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if me != to { std::fs::copy(&me, to).map_err(|e| e.to_string())?; }
    if !engine::trusted(to) { let _ = std::fs::remove_file(to); return Err("others could change the program of the task".into()); }
    Ok(me)
}
pub fn renew() {
    if !there() { return; }
    match copy() {
        // It was made while this was AntiBloat, and looks at a path where nothing is any more
        Ok(home) if journal::old() => match register(&name(), &plan(&engine::sid(), &program(), &home), TASK_CREATION(TASK_CREATE_OR_UPDATE.0 | TASK_DONT_ADD_PRINCIPAL_ACE.0)) { Ok(()) => crate::was::no_stand_in(), Err(e) => crate::log(&format!("keep: the task was not renewed, {e}")) },
        Ok(_) => {}
        Err(e) => crate::log(&format!("keep: not renewed, {e}")),
    }
}

pub fn on(whom: &Whom) -> Result<(), String> {
    if whom.0.is_some() { return Err("only works for an account that is an administrator itself".into()); }
    let home = copy()?;
    register(&name(), &plan(&engine::sid(), &program(), &home), TASK_CREATION(TASK_CREATE_OR_UPDATE.0 | TASK_DONT_ADD_PRINCIPAL_ACE.0)).map_err(text)
}
pub fn off() -> Result<(), String> {
    if let Ok(r) = root() && unsafe { r.GetTask(&name()) }.is_ok() { unsafe { r.DeleteTask(&name(), 0) }.map_err(text)?; }
    drop_file(&program());
    Ok(())
}
/// A task that takes itself away is still running from its file, so that one goes at the next start of Windows
pub(crate) fn drop_file(p: &Path) {
    if !p.exists() || std::fs::remove_file(p).is_ok() { return; }
    // Under its own name, that start would also delete a new one that has come in its place
    let old = p.with_extension(format!("{:x}.old", std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_nanos())));
    let _ = unsafe { MoveFileExW(&HSTRING::from(if p.is_file() && std::fs::rename(p, &old).is_ok() { old.as_os_str() } else { p.as_os_str() }), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
}

/// What the task may repeat. Only steps of the catalogue, whatever the journal says. The entry may have another name by now. Protection and the settings of the user stay as they are now.
fn mine(r: &Record) -> bool {
    matches!(r.step, Step::Service { .. } | Step::Task(_) | Step::Reg { user: false, .. }) && !r.entry.starts_with("security.") && CATALOG.entries.iter().any(|e| !e.guarded() && e.steps.contains(&r.step))
}
pub(super) fn mend(whom: &Whom) -> usize { journal::standing().iter().filter(|r| mine(r) && steps::how(&r.step, whom, &[]) == How::Open && steps::make(&r.step, whom, &r.was).is_ok()).count() }
/// Nobody has taken a part of the entry back since
fn whole(e: &Entry, whom: &Whom) -> bool { !e.guarded() && e.steps.iter().all(|s| steps::how(s, whom, &[]) != How::Open) }

pub fn run(home: &str) {
    if !engine::is_admin() { return crate::log("keep without rights"); }
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    if let Err(e) = engine::folder() { return crate::log(&format!("journal folder: {e}")); }
    if !Path::new(home).exists() { let _ = off(); return; }
    // Somebody is changing things right now, and that is the newer wish
    let Some(_alone) = journal::alone(std::time::Duration::from_secs(120)) else { return };
    let whom = Whom(None);
    let back = mend(&whom);
    // Not those that are "only when needed": a game that opened with Windows may be using one
    let ended = engine::sweep(&whom, 4, |e| whole(e, &whom));
    if back + ended > 0 { crate::log(&format!("keep: {back} switched off again, {ended} programs ended")); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::steps::Was, sys::reg::Raw};
    fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
    /// Windows reads the task and finds no mistake. Nothing is registered.
    #[test]
    fn windows_takes_the_plan() {
        com();
        let xml = plan(&engine::sid(), Path::new(r"C:\ProgramData\Hyper Desktop\HyperDesktop.exe"), Path::new(r"C:\Tom & <Jerry>\HyperDesktop.exe"));
        register(&name(), &xml, TASK_VALIDATE_ONLY).unwrap();
        assert!(register(&name(), &xml.replace("PT1M", "soon"), TASK_VALIDATE_ONLY).is_err(), "a mistake is found");
        assert!(xml.contains("Tom &amp; &lt;Jerry&gt;") && !xml.contains("<Hidden>"));
    }
    #[test]
    fn repeats_only_what_the_catalogue_knows() {
        let r = |entry: &str, step: Step| Record { n: 1, run: String::new(), entry: entry.into(), step, was: Was::Special { on: true } };
        let of = |id: &str, n: usize| r(id, CATALOG.get(id).unwrap().steps[n].clone());
        assert!(mine(&of("services.search", 0)) && mine(&of("services.split", 0)));
        let evil = Step::Reg { user: false, path: r"Software\Microsoft\Windows\CurrentVersion\Run".into(), name: "x".into(), to: Some(Raw::text("evil.exe")) };
        assert!(!mine(&r("services.search", evil.clone())) && !mine(&r("no.such", evil)), "a journal can't bring in anything new");
        for e in CATALOG.entries.iter().filter(|e| e.guarded()) { for n in 0..e.steps.len() { assert!(!mine(&of(&e.id, n)), "{} turns off protection", e.id); } }
        for e in &CATALOG.entries { for s in e.steps.iter().filter(|s| matches!(s, Step::Reg { user: true, .. } | Step::App(_) | Step::Special(_))) { assert!(!mine(&r(&e.id, s.clone())), "{}", e.id); } }
    }
}
