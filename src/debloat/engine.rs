//! Applies changes with administrator rights. It only accepts ids from the catalogue, never commands.
use super::{allow, browsers, catalog::{self, CATALOG, Entry, Restart}, cleanup, facts, journal, keep, packages, quiet, startup, steps::{self, Back, How, Whom}};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Security::{Authorization::*, *}, System::{Com::*, Restore::*, Threading::*}, UI::Shell::*},
    core::{HSTRING, PWSTR, w},
};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Job { pub sign: String, pub sid: String, pub make: Vec<String>, pub undo: Vec<String>, pub restore_point: bool, /** The user confirmed that protection may be turned off */ pub unprotect: bool, pub clean: Vec<String>, pub startup: Vec<startup::Change> }
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum News { Begin { sign: String, steps: usize }, Entry { id: String }, Said { good: bool, text: String }, Step, Store { family: String }, Freed { bytes: u64 }, /** Running processes before and after */ Count { before: usize, after: usize }, /** Whether Windows Security has our programs on its list. Only an elevated run can see that */ Allowed { yes: bool }, End { made: usize, undone: usize, failed: usize, explorer: bool, pc: bool } }

fn progress() -> PathBuf { journal::folder().join("progress.jsonl") }


/// SID of the current user
pub fn sid() -> String {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return String::new(); }
        let mut b = [0u64; 32];
        let mut n = 0;
        let ok = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n).is_ok();
        let _ = CloseHandle(t);
        let mut s = PWSTR::null();
        if !ok || ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).is_err() { return String::new(); }
        let r = s.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(s.0 as _)));
        r
    }
}

pub struct Running { process: HANDLE, sign: String, job: PathBuf, read: usize, /** It asks for our programs to be allowed */ allows: bool }
impl Running {
    /// Elevates. `Err`: declined, or failed.
    pub fn start(mut job: Job) -> Result<Running, String> {
        job.sid = sid();
        job.sign = format!("{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let path = std::env::temp_dir().join(format!("hyper-{}.json", job.sign));
        std::fs::write(&path, serde_json::to_string(&job).unwrap_or_default()).map_err(|e| e.to_string())?;
        let me = HSTRING::from(std::env::current_exe().map_err(|e| e.to_string())?.as_os_str());
        let args = HSTRING::from(format!("--engine \"{}\"", path.display()));
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: windows::core::PCWSTR(me.as_ptr()), lpParameters: windows::core::PCWSTR(args.as_ptr()), ..Default::default() };
        if let Err(e) = unsafe { ShellExecuteExW(&mut i) } { let _ = std::fs::remove_file(&path); return Err(if e.code() == ERROR_CANCELLED.to_hresult() { "Permission was declined in the Windows prompt. Nothing was changed.".into() } else { e.message() }); }
        Ok(Running { process: i.hProcess, allows: job.make.iter().any(|e| e == allow::ID), sign: job.sign, job: path, read: 0 })
    }
    /// New progress lines. `true`: finished.
    pub fn news(&mut self) -> (Vec<News>, bool) {
        let over = unsafe { WaitForSingleObject(self.process, 0) } == WAIT_OBJECT_0;
        let t = std::fs::read_to_string(progress()).unwrap_or_default();
        let l: Vec<News> = t.split_inclusive('\n').filter(|x| x.ends_with('\n')).filter_map(|x| serde_json::from_str(x).ok()).collect();
        // The file still belongs to the previous run
        if !matches!(l.first(), Some(News::Begin { sign, .. }) if *sign == self.sign) { return (vec![], over); }
        let new = l[self.read.min(l.len())..].to_vec();
        self.read = l.len();
        for n in &new { if let News::Allowed { yes } = n {
            allow::remember(*yes);
            // Windows lets only programs write that were started after this
            if *yes && self.allows && let Ok(me) = std::env::current_exe() { crate::sys::start_now(&me.to_string_lossy(), "--allowed", None, false); }
        } }
        (new, over)
    }
}
impl Drop for Running { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.process); } let _ = std::fs::remove_file(&self.job); } }


fn say(n: News) { if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(progress()) { let _ = f.write_all((serde_json::to_string(&n).unwrap_or_default() + "\n").as_bytes()); } }
fn told(good: bool, text: impl Into<String>) { say(News::Said { good, text: text.into() }); }

pub fn is_admin() -> bool { unsafe { IsUserAnAdmin().as_bool() } }

/// Belongs to the administrators or to Windows, so nobody else can change its rights
pub(super) fn trusted(path: &std::path::Path) -> windows::core::Result<bool> {
    unsafe {
        let (mut owner, mut d) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        GetNamedSecurityInfoW(&HSTRING::from(path.as_os_str()), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, &mut d).ok()?;
        let good = IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool() || IsWellKnownSid(owner, WinLocalSystemSid).as_bool();
        LocalFree(Some(HLOCAL(d.0)));
        Ok(good)
    }
}

/// Journal folder, writable by administrators only. A folder planted by someone else is moved away.
pub(super) fn folder() -> windows::core::Result<()> {
    let dir = journal::folder();
    let name = HSTRING::from(dir.as_os_str());
    unsafe {
        if dir.exists() {
            if trusted(&dir)? { return Ok(()); }
            std::fs::rename(&dir, dir.with_extension(format!("moved-{}", std::process::id())))?;
        }
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"), SDDL_REVISION_1, &mut d, None)?;
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
        let r = windows::Win32::Storage::FileSystem::CreateDirectoryW(&name, Some(&a));
        LocalFree(Some(HLOCAL(d.0)));
        r
    }
}

fn restore_point() -> Result<(), String> {
    let mut p = RESTOREPOINTINFOW { dwEventType: BEGIN_SYSTEM_CHANGE, dwRestorePtType: MODIFY_SETTINGS, ..Default::default() };
    let t: Vec<u16> = "Hyper".encode_utf16().collect();
    let mut d = [0u16; 256];
    d[..t.len()].copy_from_slice(&t);
    p.szDescription = d;
    let mut s = STATEMGRSTATUS::default();
    if unsafe { SRSetRestorePointW(&p, &mut s) }.as_bool() { Ok(()) } else { let e = s.nStatus; Err(if e == ERROR_SERVICE_DISABLED { "System Protection is off".into() } else { e.to_hresult().message() }) }
}

pub fn run(path: &str) {
    if !is_admin() { return crate::log("engine without rights"); }
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let Some(job) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Job>(&t).ok()) else { return crate::log("engine without job") };
    if let Err(e) = folder() { return crate::log(&format!("journal folder: {e}")); }
    let _ = std::fs::remove_file(progress());
    work(&job);
    keep::renew();
}

pub fn work(job: &Job) {
    let sid_ok = job.sid.starts_with("S-1-") && job.sid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let whom = Whom((sid_ok && job.sid != sid()).then(|| job.sid.clone()));
    let standing: Vec<String> = journal::standing().into_iter().map(|r| r.entry).collect();
    let (more, less) = catalog::along(&job.make, &job.undo, &standing);
    let entries: Vec<_> = job.make.iter().chain(&more).filter_map(|id| CATALOG.get(id)).filter(|e| job.unprotect || !e.guarded()).collect();
    let back: Vec<_> = journal::standing().into_iter().filter(|r| job.undo.contains(&r.entry) || less.contains(&r.entry)).rev().collect();
    let count = entries.iter().map(|e| e.steps.len()).sum::<usize>() + back.len() + job.clean.len() + job.startup.len();
    say(News::Begin { sign: job.sign.clone(), steps: count });
    if job.restore_point && !entries.is_empty() { match restore_point() { Ok(()) => told(true, "Restore point made"), Err(e) => told(false, format!("No restore point: {e}. The journal can undo everything by itself")) } }
    let run = crate::stamp();
    let before = quiet::count();
    let (mut made, mut undone, mut failed, mut restart) = (0, 0, 0, Restart::No);
    // Undo first, so a new choice starts from the original state
    let mut last = String::new();
    for r in back {
        let title = CATALOG.get(&r.entry).map_or(r.entry.as_str(), |e| &e.title);
        if last != r.entry { say(News::Entry { id: r.entry.clone() }); last = r.entry.clone(); told(true, format!("{title}: as before")); restart = restart.max(CATALOG.get(&r.entry).map_or(Restart::No, |e| e.restart)); }
        match steps::undo(&r.step, &whom, &r.was) {
            Ok(Back::Done) => { undone += 1; journal::undone(r.n); }
            Ok(Back::Changed) => { undone += 1; journal::undone(r.n); told(true, format!("{title}: one setting has been changed since by something else, and stays that way")); }
            Ok(Back::Store(family)) => { undone += 1; journal::undone(r.n); say(News::Store { family }); }
            Err(x) => { failed += 1; told(false, format!("{title}: {x}")); }
        }
        say(News::Step);
    }
    let apps = if entries.is_empty() { vec![] } else { packages::of(whom.0.as_deref().unwrap_or("")) };
    let mut news = std::collections::BTreeSet::new();
    for e in entries {
        say(News::Entry { id: e.id.clone() });
        if e.build > facts::build() { continue; }
        let mut changed = false;
        for s in &e.steps {
            if steps::how(s, &whom, &apps) == How::Open && let Some(was) = steps::was(s, &whom, &apps) {
                match journal::note(&run, &e.id, s, &was) {
                    // No journal entry, no change
                    Err(x) => { failed += 1; told(false, format!("{}: the journal cannot be written ({x})", e.title)); }
                    Ok(n) => match steps::make(s, &whom, &was) {
                        Ok(top) => { made += 1; changed = true; if let Some(t) = top { journal::key(n, t); } }
                        Err(x) => { failed += 1; if !matches!(s, super::catalog::Step::App(_)) { journal::failed(n); } told(false, format!("{}: {x}", e.title)); }
                    },
                }
            }
            say(News::Step);
        }
        if changed { if let Some(b) = browsers::of(&e.id) { news.insert(b.id); } restart = restart.max(e.restart); told(true, e.title.clone()); }
    }
    // A browser reads its policies when it starts
    let all = crate::sys::procs::Lister::default().read();
    for b in browsers::ALL.iter().filter(|b| news.contains(b.id) && b.runs(&all).0 > 0) { told(true, format!("Close {0} and open it again, then it takes effect there", b.name)); }
    // Whatever belongs to entries that are switched off, also from earlier runs, ends now and not only after a restart
    if made + undone > 0 { sweep(&whom, 3, |_| true); }
    for c in &job.clean { let b = cleanup::clean(c); say(News::Freed { bytes: b }); say(News::Step); }
    for c in &job.startup { match startup::set(c, &whom) { Ok(()) => made += 1, Err(x) => { failed += 1; told(false, format!("{}: {x}", c.name)); } } say(News::Step); }
    say(News::Count { before, after: quiet::count() });
    if let Some(yes) = allow::listed(&whom) { say(News::Allowed { yes }); }
    say(News::End { made, undone, failed, explorer: restart == Restart::Explorer, pc: restart == Restart::Pc });
}

/// Ends the services and helpers of the entries that are switched off. `least`: start type, 3 includes services that may run when something needs them. Returns how many programs that were.
pub(super) fn sweep(whom: &Whom, least: u32, of: impl Fn(&Entry) -> bool) -> usize {
    let mut ids: Vec<String> = journal::standing().into_iter().map(|r| r.entry).collect();
    ids.sort(); ids.dedup();
    ids.iter().filter_map(|i| CATALOG.get(i)).filter(|e| of(e)).map(|e| {
        for s in &e.steps { if let super::catalog::Step::Service { name, start } = s && *start >= least && steps::how(s, whom, &[]) == How::Done { quiet::service(name); } }
        quiet::programs(&e.ends)
    }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::{catalog::Step, steps::{Was, how, make, undo, was}}, sys::reg::{self, Raw, Root}};
    const P: &str = r"Software\Hyper Desktop.Test\engine";
    fn step(name: &str, to: Option<Raw>) -> Step { Step::Reg { user: true, path: P.into(), name: name.into(), to } }
    /// Apply, journal, undo: the registry must be byte-identical afterwards
    #[test]
    fn undo_puts_back_exactly_what_was_there() {
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        let me = Whom(None);
        let odd = Raw { kind: 7, data: vec![1, 0, 0, 0, 0, 0] }; // a kind the catalogue does not even know
        reg::write(Root::User, P, "kept", &odd).unwrap();
        reg::write(Root::User, P, "gone", &Raw::text("old")).unwrap();
        let deep = Step::Reg { user: true, path: format!(r"{P}\new\deeper"), name: "x".into(), to: Some(Raw::dword(1)) };
        let all = [step("kept", Some(Raw::dword(0))), step("gone", None), step("fresh", Some(Raw::text("new"))), deep];
        for s in &all {
            assert_eq!(how(s, &me, &[]), How::Open);
            let w = was(s, &me, &[]).unwrap();
            let n = journal::note("test", "test.entry", s, &w).unwrap();
            if let Some(t) = make(s, &me, &w).unwrap() { journal::key(n, t); }
            assert_eq!(how(s, &me, &[]), How::Done);
        }
        assert_eq!(journal::standing().len(), 4);
        reg::write(Root::User, P, "fresh", &Raw::text("somebody else")).unwrap();
        for r in journal::standing().into_iter().rev() {
            let b = undo(&r.step, &me, &r.was).unwrap();
            assert_eq!(b, if matches!(&r.step, Step::Reg { name, .. } if name == "fresh") { Back::Changed } else { Back::Done });
            journal::undone(r.n);
        }
        assert_eq!(reg::read(Root::User, P, "kept"), Some(odd));
        assert_eq!(reg::string(Root::User, P, "gone").as_deref(), Some("old"));
        assert_eq!(reg::string(Root::User, P, "fresh").as_deref(), Some("somebody else"));
        assert!(!reg::exists(Root::User, &format!(r"{P}\new")), "keys made for it are gone");
        assert!(journal::standing().is_empty());
        use std::io::Write;
        std::fs::OpenOptions::new().append(true).open(journal::folder().join("journal.jsonl")).unwrap().write_all(b"{\"Made\":{\"n\":9,").unwrap();
        assert!(journal::standing().is_empty());
        for n in ["kept", "gone", "fresh"] { reg::remove(Root::User, P, n).unwrap(); }
        reg::remove_empty(Root::User, P, r"Software\Hyper Desktop.Test\engine");
        let _ = std::fs::remove_dir_all(journal::folder());
    }
    #[test]
    fn protected_things_are_refused_at_work_too() {
        let me = Whom(None);
        let s = Step::Reg { user: false, path: r"SOFTWARE\Policies\Microsoft\Windows Defender".into(), name: "DisableAntiSpyware".into(), to: Some(Raw::dword(1)) };
        assert_eq!(make(&s, &me, &Was::Special { on: true }), Err("protected".into()));
        assert_eq!(make(&Step::Service { name: "wuauserv".into(), start: 4 }, &me, &Was::Special { on: true }), Err("protected".into()));
    }
    #[test]
    fn a_job_with_rubbish_does_nothing() {
        let j: Job = serde_json::from_str(r#"{"make":["../../evil","rm -rf"],"undo":["x"],"extra":1}"#).unwrap();
        assert!(j.make.iter().all(|i| CATALOG.get(i).is_none()));
    }
    fn all_of(root: Root, path: &str, out: &mut Vec<String>) {
        for n in reg::values(root, path) { out.push(format!("{path} | {n} = {:?}", reg::read(root, path, &n))); }
        for k in reg::keys(root, path) { let p = if path.is_empty() { k } else { format!("{path}\\{k}") }; out.push(p.clone()); all_of(root, &p, out); }
    }
    /// Every registry change of the catalogue, applied and undone on an empty hive and on one with odd values
    #[test]
    #[ignore]
    fn whole_catalogue() {
        use windows::Win32::System::Registry::*;
        if std::env::var_os("HYPER_PLAY").is_none() { return; }
        const PLAY: &str = r"Software\Hyper Desktop.Test\play";
        unsafe {
            let (mut u, mut m) = (HKEY::default(), HKEY::default());
            for (n, k) in [("user", &mut u), ("machine", &mut m)] { RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{PLAY}\{n}")), None, None, REG_OPTION_NON_VOLATILE, KEY_ALL_ACCESS, None, k, None).ok().unwrap(); }
            RegOverridePredefKey(HKEY_LOCAL_MACHINE, Some(m)).ok().unwrap();
            RegOverridePredefKey(HKEY_CURRENT_USER, Some(u)).ok().unwrap();
        }
        for (root, n) in [(Root::User, "user"), (Root::Machine, "machine")] {
            reg::write(root, "check", "x", &Raw::text(n)).unwrap();
            assert_eq!(reg::string(Root::Users, &format!(r"{}\{PLAY}\{n}\check", sid()), "x").as_deref(), Some(n));
        }
        reg::write(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber", &Raw::text("99999")).unwrap();
        std::fs::create_dir_all(journal::folder()).unwrap();
        let me = Whom(None);
        let now = || { let mut l = vec![]; all_of(Root::User, "", &mut l); all_of(Root::Machine, "", &mut l); /* the order of these doesn't matter */ l.sort(); l };
        let turn = |e: &crate::debloat::catalog::Entry| { let l: Vec<&str> = CATALOG.entries.iter().filter(|o| o.one == e.one).map(|o| o.id.as_str()).collect(); (l.iter().position(|i| *i == e.id).unwrap(), l.len()) };
        for (odd, round) in [false, true].into_iter().flat_map(|o| (0..4).map(move |r| (o, r))) {
            let here: Vec<_> = CATALOG.entries.iter().filter(|e| if e.one.is_empty() { round == 0 } else { let (at, of) = turn(e); at == round % of }).collect();
            let reg = |s: &Step| matches!(s, Step::Reg { .. } | Step::Gone(_));
            let steps: Vec<(&str, &Step)> = here.iter().flat_map(|e| e.steps.iter().filter(|s| reg(s)).map(|s| (e.id.as_str(), s))).collect();
            let pure: Vec<String> = here.iter().filter(|e| e.steps.iter().all(reg)).map(|e| e.id.clone()).collect();
            if odd { for (i, (_, s)) in steps.iter().enumerate() { if let Step::Reg { user, path, name, .. } = s { reg::write(if *user { Root::User } else { Root::Machine }, path, name, &[Raw::text("old"), Raw { kind: 3, data: vec![1, 2, 3] }, Raw::dword(77), Raw::text("")][i % 4]).unwrap(); } else if let Step::Gone(p) = s { reg::write(Root::Machine, p, "", &Raw::text("Removable Drives")).unwrap(); } } }
            let before = now();
            work(&Job { sign: "a".into(), sid: sid(), make: pure.clone(), unprotect: true, ..Default::default() });
            let mixed: Vec<_> = steps.iter().filter(|(id, _)| !pure.iter().any(|p| p == id)).collect();
            for (id, s) in &mixed { let w = was(s, &me, &[]).unwrap(); let n = journal::note("a", id, s, &w).unwrap(); match make(s, &me, &w) { Ok(t) => if let Some(t) = t { journal::key(n, t); }, Err(e) => panic!("{id}: {e} {s:?}") } }
            for (id, s) in &steps { assert_eq!(how(s, &me, &[]), How::Done, "{id} {s:?}"); }
            for r in journal::standing().into_iter().rev().filter(|r| !pure.contains(&r.entry)) { assert_eq!(undo(&r.step, &me, &r.was), Ok(Back::Done), "{} {:?}", r.entry, r.step); journal::undone(r.n); }
            work(&Job { sign: "b".into(), sid: sid(), undo: pure.clone(), ..Default::default() });
            assert!(journal::standing().is_empty());
            let after = now();
            for x in before.iter().filter(|x| !after.contains(x)).chain(after.iter().filter(|x| !before.contains(x))) { println!("differs: {x}"); }
            assert_eq!(before, after, "odd values: {odd}");
            println!("{} changes there and back, odd values: {odd}", steps.len());
        }
        // One setting in a text with others, which may change in the meantime
        let place = (r"Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
        let now = || reg::string(Root::User, place.0, place.1);
        let one = |make: bool| { let l = vec!["games.windowed".to_string()]; work(&if make { Job { sign: "w".into(), sid: sid(), make: l, ..Default::default() } } else { Job { sign: "w".into(), sid: sid(), undo: l, ..Default::default() } }); now() };
        reg::remove(Root::User, place.0, place.1).unwrap();
        assert_eq!((one(true).as_deref(), one(false)), (Some("SwapEffectUpgradeEnable=1;"), None));
        reg::write(Root::User, place.0, place.1, &Raw::text("SwapEffectUpgradeEnable=0;VRROptimizeEnable=0;")).unwrap();
        assert_eq!(one(true).as_deref(), Some("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;"));
        reg::write(Root::User, place.0, place.1, &Raw::text("SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;")).unwrap();
        assert_eq!(one(false).as_deref(), Some("VRROptimizeEnable=1;SwapEffectUpgradeEnable=0;"));
        assert!(journal::standing().is_empty());
        let l = ["services.split", "privacy.devices", "security.updates"].map(String::from).to_vec();
        work(&Job { sign: "k".into(), sid: sid(), make: l.clone(), unprotect: true, ..Default::default() });
        let steps = || l.iter().flat_map(|i| &CATALOG.get(i).unwrap().steps);
        for s in steps() { if let Step::Reg { user, path, name, .. } = s { reg::write(if *user { Root::User } else { Root::Machine }, path, name, &Raw::dword(5)).unwrap(); } }
        let ours = steps().take_while(|s| !matches!(s, Step::Reg { name, .. } if name == "FlightSettingsMaxPauseDays")).filter(|s| matches!(s, Step::Reg { user: false, .. })).count();
        assert!(ours >= 3 && keep::mend(&me) == ours && keep::mend(&me) == 0);
        for s in steps() { if let Step::Reg { user, path, .. } = s { assert_eq!(how(s, &me, &[]) == How::Done, !user && !path.contains("WindowsUpdate"), "{s:?}"); } }
        work(&Job { sign: "l".into(), sid: sid(), undo: l.clone(), ..Default::default() });
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        let s = |i: &str| CATALOG.get(i).unwrap().steps[0].clone();
        let Step::Reg { path, name, .. } = s("start.combine.full") else { unreachable!() };
        let now = || reg::dword(Root::User, &path, &name);
        reg::write(Root::User, &path, &name, &Raw::dword(7)).unwrap();
        let job = |make: &str, undo: &str| { work(&Job { sign: "c".into(), sid: sid(), make: vec![make.into()], undo: vec![undo.into()], ..Default::default() }); (now(), journal::standing().len()) };
        assert_eq!([job("start.combine.full", ""), job("start.combine.never", "start.combine.full"), job("", "start.combine.never")], [(Some(1), 1), (Some(2), 1), (Some(7), 0)]);
        // Without the second confirmation, protection stays on
        for e in CATALOG.entries.iter().filter(|e| e.guarded()) { assert_eq!(job(&e.id, ""), (Some(7), 0), "{}", e.id); }
        let _ = std::fs::remove_dir_all(journal::folder());
    }
    #[test]
    fn whole_catalogue_there_and_back() {
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "debloat::engine::tests::whole_catalogue", "--ignored", "--nocapture"]).env("HYPER_PLAY", "1").output().unwrap();
        unsafe { let _ = windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!(r"Software\Hyper Desktop.Test\play")); }
        let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && t.contains("1 passed"), "{t}");
        println!("{t}");
    }
    /// Runs real entries of this account. Only by name: `cargo test real_run -- --ignored`.
    #[test]
    #[ignore]
    fn real_run_there_and_back() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        let l: Vec<String> = CATALOG.entries.iter().filter(|e| e.steps.iter().all(|s| matches!(s, Step::Reg { user: true, .. })) && e.steps.iter().any(|s| how(s, &Whom(None), &[]) == How::Open)).map(|e| e.id.clone()).collect();
        let all = || -> Vec<_> { l.iter().flat_map(|i| &CATALOG.get(i).unwrap().steps).map(|s| was(s, &Whom(None), &[])).collect() };
        let before = all();
        work(&Job { sign: "x".into(), sid: sid(), make: l.clone(), ..Default::default() });
        let half: Vec<_> = l.iter().flat_map(|i| &CATALOG.get(i).unwrap().steps).map(|s| how(s, &Whom(None), &[])).collect();
        let stood = journal::standing().len();
        work(&Job { sign: "y".into(), sid: sid(), undo: l.clone(), ..Default::default() });
        assert!(!l.is_empty() && half.iter().all(|h| *h == How::Done), "{l:?} {half:?}");
        assert_eq!(all(), before);
        println!("{l:?}: {stood} changes made and taken back");
        assert!(stood > 0 && journal::standing().is_empty());
        let _ = std::fs::remove_dir_all(journal::folder());
    }
    /// Read only: state of every entry on this PC
    #[test]
    fn state_of_this_pc() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let apps = packages::of("");
        for e in &CATALOG.entries {
            let h: Vec<_> = e.steps.iter().map(|s| steps::how(s, &Whom(None), &apps)).collect();
            let c = |x: How| h.iter().filter(|y| **y == x).count();
            println!("{:22} done {:2} open {:2} missing {:2}", e.id, c(How::Done), c(How::Open), c(How::Missing));
        }
        println!("{} packages, {:?}", apps.len(), t.elapsed());
    }
}
