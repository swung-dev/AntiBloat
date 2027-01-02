//! Applies changes with administrator rights. It only accepts ids from the catalogue, never commands.
use super::{allow, browsers, catalog::{self, CATALOG, Entry, Restart, Step}, cleanup, helpers, journal, keep, packages, quiet, reach, special, startup, steps::{self, Back, How, Whom}, wmi};
use crate::sys::reg::{self, Root};
use serde::{Deserialize, Serialize};
use std::{fs::{File, OpenOptions}, io::{Read, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::{Path, PathBuf}, thread::JoinHandle, time::Duration};
use windows::{
    Win32::{Foundation::*, Security::{Authorization::*, *}, System::{Com::*, Registry::RegFlushKey, Threading::*}, UI::Shell::*},
    core::{HSTRING, PWSTR, w},
};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Job { pub sign: String, pub make: Vec<String>, pub undo: Vec<String>, pub restore_point: bool, /** The user confirmed that protection may be turned off */ pub unprotect: bool, pub clean: Vec<String>, pub startup: Vec<startup::Change>, /** Services and tasks of other programs, see `helpers` */ pub helpers: Vec<String> }
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum News { Begin { sign: String, steps: usize }, Entry { id: String }, Said { good: bool, text: String }, Step, Store { family: String }, Freed { bytes: u64 }, /** Running processes before and after */ Count { before: usize, after: usize }, /** Whether Windows Security has our programs on its list. Only an elevated run can see that */ Allowed { yes: bool }, End { made: usize, undone: usize, failed: usize, /** Apps that have to come from the Store. The rest of their entries is undone */ store: usize, explorer: bool, pc: bool } }

fn progress() -> PathBuf { journal::folder().join("progress.jsonl") }
fn as_text(sid: PSID) -> Option<String> { unsafe { let mut s = PWSTR::null(); ConvertSidToStringSidW(sid, &mut s).ok()?; let r = s.to_string().ok(); LocalFree(Some(HLOCAL(s.0 as _))); r } }

/// SID of the current user
pub fn sid() -> String {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return String::new(); }
        let mut b = [0u64; 32];
        let mut n = 0;
        let ok = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n).is_ok();
        let _ = CloseHandle(t);
        if ok { as_text((*(b.as_ptr() as *const TOKEN_USER)).User.Sid).unwrap_or_default() } else { String::new() }
    }
}

/// Why the part with administrator rights ended without having done anything
const REASONS: [(u32, &str); 4] = [(11, "Windows gave no administrator rights."), (12, "The list of what to do could not be read, or somebody else has written it."), (13, "The folder for the journal in ProgramData could not be made safe. Without a journal nothing is changed."), (14, "Another run of Hyper-Suite is still at work.")];
/// Nobody can change, rename or replace a file while this is open
pub(crate) fn hold(p: &Path) -> std::io::Result<File> { OpenOptions::new().read(true).share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0).open(p) }

pub struct Running { process: HANDLE, sign: String, job: PathBuf, /** The job and this program stay as they are until it has ended */ held: Option<[File; 2]>, read: usize, /** It asks for our programs to be allowed */ allows: bool, /** Apps that come back for this account */ fetching: Vec<JoinHandle<News>>, /** And how many did */ back: usize, last: Option<News> }
impl Running {
    /// Elevates. `Err`: declined, or failed.
    pub fn start(mut job: Job) -> Result<Running, String> {
        job.sign = format!("{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let me = hold(&exe).map_err(|e| e.to_string())?;
        let path = std::env::temp_dir().join(format!("hyper-{}.json", job.sign));
        let mut f = OpenOptions::new().write(true).create_new(true).share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0).open(&path).map_err(|e| e.to_string())?;
        f.write_all(serde_json::to_string(&job).unwrap_or_default().as_bytes()).map_err(|e| e.to_string())?;
        let me_too = HSTRING::from(exe.as_os_str());
        let args = HSTRING::from(format!("--engine \"{}\"", path.display()));
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: windows::core::PCWSTR(me_too.as_ptr()), lpParameters: windows::core::PCWSTR(args.as_ptr()), ..Default::default() };
        if let Err(e) = unsafe { ShellExecuteExW(&mut i) } { drop(f); let _ = std::fs::remove_file(&path); return Err(if e.code() == ERROR_CANCELLED.to_hresult() { "Permission was declined in the Windows prompt. Nothing was changed.".into() } else { e.message() }); }
        Ok(Running { process: i.hProcess, allows: job.make.iter().any(|e| e == allow::ID), sign: job.sign, job: path, held: Some([f, me]), read: 0, fetching: vec![], back: 0, last: None })
    }
    /// New progress lines. `true`: finished.
    pub fn news(&mut self) -> (Vec<News>, bool) {
        let over = unsafe { WaitForSingleObject(self.process, 0) } == WAIT_OBJECT_0;
        let l = heard(&self.sign);
        if l.is_empty() {
            let mut code = 0;
            if over { let _ = unsafe { GetExitCodeProcess(self.process, &mut code) }; }
            let why = REASONS.iter().find(|r| r.0 == code).map(|r| vec![News::Said { good: false, text: r.1.into() }, News::End { made: 0, undone: 0, failed: 1, store: 0, explorer: false, pc: false }]);
            return (why.unwrap_or_default(), over);
        }
        let mut new = vec![];
        for n in l[self.read.min(l.len())..].iter().cloned() { match n {
            // Without administrator rights, and for this account. The other part may have run under another one.
            News::Store { family } if !crate::DRY => self.fetching.push(std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } match packages::fetch(&family) { Ok(text) => News::Said { good: true, text }, Err(_) => News::Store { family } } })),
            // Said when the apps are back
            News::End { .. } => self.last = Some(n),
            News::Allowed { yes } => {
                allow::remember(yes);
                // Windows lets only programs write that were started after this
                if yes && self.allows && let Ok(me) = std::env::current_exe() { crate::sys::start_now(&me.to_string_lossy(), "--allowed", None, false); }
                new.push(n);
            }
            n => new.push(n),
        } }
        self.read = l.len();
        while let Some(n) = self.fetching.iter().position(JoinHandle::is_finished) { if let Ok(n) = self.fetching.remove(n).join() { self.back += matches!(n, News::Said { .. }) as usize; new.push(n); } }
        if self.fetching.is_empty() && let Some(mut n) = self.last.take() { if let News::End { undone, store, .. } = &mut n { (*undone, *store) = (*undone + self.back, store.saturating_sub(self.back)); } new.push(n); }
        (new, over && self.fetching.is_empty())
    }
}
impl Drop for Running { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.process); } self.held = None; let _ = std::fs::remove_file(&self.job); } }
/// What a run has said so far. Nothing if the file still belongs to the one before.
fn heard(sign: &str) -> Vec<News> {
    let l: Vec<News> = std::fs::read_to_string(progress()).unwrap_or_default().split_inclusive('\n').filter(|x| x.ends_with('\n')).filter_map(|x| serde_json::from_str(x).ok()).collect();
    if matches!(l.first(), Some(News::Begin { sign: s, .. }) if s == sign) { l } else { vec![] }
}


fn say(n: News) { if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(progress()) { let _ = f.write_all((serde_json::to_string(&n).unwrap_or_default() + "\n").as_bytes()); } }
fn told(good: bool, text: impl Into<String>) { say(News::Said { good, text: text.into() }); }

pub fn is_admin() -> bool { unsafe { IsUserAnAdmin().as_bool() } }

/// Who owns a file or folder, or the link itself if it is one
fn owner(f: &File) -> Option<String> {
    unsafe {
        let (mut who, mut d) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        GetSecurityInfo(HANDLE(f.as_raw_handle()), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut who), None, None, None, Some(&mut d)).ok().ok()?;
        let r = as_text(who);
        LocalFree(Some(HLOCAL(d.0)));
        r
    }
}
const ADMINS: &str = "S-1-5-32-544";
/// Belongs to the administrators or to Windows, so nobody else can change its rights. A link never does.
pub(crate) fn trusted(path: &Path) -> bool { reach::itself(path).is_some_and(|f| owner(&f).is_some_and(|o| [ADMINS, "S-1-5-18"].contains(&o.as_str()))) }

/// Administrators may do everything in it, everybody else may read
const SAFE: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
/// Journal folder, writable by administrators only
pub(crate) fn folder() -> Result<(), String> { made_safe(&journal::folder(), SAFE, &trusted) }
/// Whatever somebody else has planted, a folder, a link or a file in it, is moved away and never read
fn made_safe(dir: &Path, rights: &str, ours: &dyn Fn(&Path) -> bool) -> Result<(), String> {
    let aside = |p: &Path, n: usize| std::fs::rename(p, dir.with_extension(format!("moved-{:x}-{n}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()))).map_err(|e| e.to_string());
    let list = |s: &str| s.find('(').map(|n| s[n..].to_string());
    if dir.symlink_metadata().is_ok() {
        if !ours(dir) { aside(dir, 0)?; }
        else if reach::rights(dir).and_then(|r| list(&r)) == list(rights) { return Ok(()); }
        else {
            // It belongs to an administrator but was open to others, so they may have put something in
            with_rights(rights, |d| unsafe {
                let (mut there, mut usual, mut l) = (false.into(), false.into(), std::ptr::null_mut());
                GetSecurityDescriptorDacl(d, &mut there, &mut l, &mut usual)?;
                SetNamedSecurityInfoW(&HSTRING::from(dir.as_os_str()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, None, None, Some(l), None).ok()
            })?;
            for (n, e) in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().enumerate() { if !ours(&e.path()) { aside(&e.path(), n + 1)?; } }
            return Ok(());
        }
    }
    with_rights(rights, |d| {
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
        unsafe { windows::Win32::Storage::FileSystem::CreateDirectoryW(&HSTRING::from(dir.as_os_str()), Some(&a)) }
    })
}
fn with_rights(rights: &str, act: impl FnOnce(PSECURITY_DESCRIPTOR) -> windows::core::Result<()>) -> Result<(), String> {
    let mut d = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(rights), SDDL_REVISION_1, &mut d, None).map_err(steps::text)?;
        let r = act(d).map_err(steps::text);
        LocalFree(Some(HLOCAL(d.0)));
        r
    }
}

const RESTORE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
/// Windows skips a new restore point while there is one of the last 24 hours, and says yes anyway. So it is told not to, for this one, and asked afterwards whether there is a new one.
pub(crate) fn restore_point() -> Result<(), String> {
    use windows::Win32::System::Variant::VariantToUInt32WithDefault;
    let p = wmi::Place::open(r"ROOT\default").map_err(steps::text)?;
    let last = || p.all("SystemRestore").unwrap_or_default().iter().map(|o| unsafe { VariantToUInt32WithDefault(&wmi::get(o, w!("SequenceNumber")).unwrap_or_default(), 0) }).max().unwrap_or(0);
    const OFTEN: &str = "SystemRestorePointCreationFrequency";
    let (before, often) = (last(), reg::read(Root::Machine, RESTORE, OFTEN));
    let _ = reg::write(Root::Machine, RESTORE, OFTEN, &reg::Raw::dword(0));
    // MODIFY_SETTINGS, BEGIN_SYSTEM_CHANGE
    let r = p.call("SystemRestore", "CreateRestorePoint", &[(w!("Description"), "Hyper-Suite".into()), (w!("RestorePointType"), 12i32.into()), (w!("EventType"), 100i32.into())]);
    let _ = match often { Some(v) => reg::write(Root::Machine, RESTORE, OFTEN, &v).map(|_| ()), None => reg::remove(Root::Machine, RESTORE, OFTEN) };
    match r { Ok(0) if last() > before => Ok(()), Ok(0) => Err("Windows said yes, but there is no new one".into()), Ok(1058) => Err("System Protection is off".into()), Ok(n) => Err(steps::text(WIN32_ERROR(n).into())), Err(e) if e.code() == ERROR_SERVICE_DISABLED.to_hresult() => Err("a service of Windows that makes them is switched off".into()), Err(e) => Err(steps::text(e)) }
}

/// More than all entries together take
const LONGEST: u64 = 256 << 10;
/// Reads the job. Whoever has written it is the one whose settings are changed, whatever it says.
fn asked(path: &Path, me: &str) -> Option<(Job, Whom)> {
    let f = reach::itself(path)?;
    let mut b = vec![];
    (&f).take(LONGEST + 1).read_to_end(&mut b).ok()?;
    if b.len() as u64 > LONGEST { return None; }
    Some((serde_json::from_slice(&b).ok()?, account(&owner(&f)?, me)?))
}
/// `None`: nobody who could have asked. Files of a program that runs with administrator rights belong to all administrators.
fn account(owner: &str, me: &str) -> Option<Whom> { if owner == me || owner == ADMINS { Some(Whom(None)) } else if owner.starts_with("S-1-5-21-") || owner.starts_with("S-1-12-1-") { Some(Whom(Some(owner.into()))) } else { None } }

pub fn run(path: &str) {
    // The window reads the reason from the exit code, see `REASONS`
    let stop = |code: i32| -> ! { crate::log(&format!("engine: {}", REASONS.iter().find(|r| r.0 == code as u32).map_or("", |r| r.1))); std::process::exit(code) };
    if !is_admin() { stop(11); }
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    // What the task gets later is this very file, so it stays as it is while this runs
    let _me = std::env::current_exe().and_then(|p| hold(&p));
    let Some((job, whom)) = asked(Path::new(path), &sid()) else { stop(12) };
    if let Err(e) = folder() { crate::log(&format!("journal folder: {e}")); stop(13); }
    let Some(_alone) = journal::alone(Duration::from_secs(600)) else { stop(14) };
    let _ = std::fs::remove_file(progress());
    work(&job, &whom);
    // These tasks belong to the account of the administrator, and so do the programs they start
    if whom.0.is_none() { keep::renew(); crate::sys::care::renew(); }
}

/// Brings the registry to the disk, so that a power cut leaves nothing in effect that the journal calls undone
fn settle(whom: &Whom) { for (r, p) in [(Root::Machine, "SOFTWARE".to_string()), (Root::Machine, "SYSTEM".into()), whom.place(true, "Software")] { if let Some(k) = reg::open(r, &p, windows::Win32::System::Registry::KEY_READ) { let _ = unsafe { RegFlushKey(k.0) }; } } }

pub fn work(job: &Job, whom: &Whom) {
    let sid = whom.sid();
    let standing = journal::of(&sid);
    let names: Vec<String> = standing.iter().map(|r| r.entry.clone()).collect();
    let (more, less) = catalog::along(&job.make, &job.undo, &names);
    let entries: Vec<_> = job.make.iter().chain(&more).filter_map(|id| CATALOG.get(id)).filter(|e| job.unprotect || !e.guarded()).collect();
    let (back, mut stay): (Vec<_>, Vec<_>) = standing.into_iter().partition(|r| job.undo.contains(&r.entry) || less.contains(&r.entry));
    // Nothing else needs administrator rights
    let clean: Vec<_> = job.clean.iter().filter(|c| cleanup::needs_admin(c)).collect();
    let starts: Vec<_> = job.startup.iter().filter(|c| c.place.machine()).collect();
    let count = entries.iter().map(|e| e.steps.len()).sum::<usize>() + back.len() + clean.len() + starts.len() + job.helpers.len();
    say(News::Begin { sign: job.sign.clone(), steps: count });
    if job.restore_point && !entries.is_empty() { match restore_point() { Ok(()) => told(true, "Restore point made"), Err(e) => told(false, format!("No restore point: {e}. The journal can undo everything by itself")) } }
    if entries.iter().flat_map(|e| &e.steps).chain(back.iter().map(|r| &r.step)).any(|s| matches!(s, Step::Special(n) if special::waits(n))) { special::all_parts(true); }
    let run = crate::stamp();
    let before = quiet::count();
    let (mut made, mut undone, mut failed, mut store, mut restart) = (0, 0, 0, 0, Restart::No);
    // Undo first, so a new choice starts from the original state
    let (mut last, mut over) = (String::new(), vec![]);
    // For each entry the steps that are still to come, whether all so far are as before, and its apps that are missing
    let mut still = std::collections::BTreeMap::<String, (usize, bool, usize)>::new();
    for r in &back { still.entry(r.entry.clone()).or_insert((0, true, 0)).0 += 1; }
    for r in back.into_iter().rev() {
        let title = CATALOG.title(&r.entry);
        let (more, same, missing) = still.entry(r.entry.clone()).or_default();
        if last != r.entry { say(News::Entry { id: r.entry.clone() }); last = r.entry.clone(); }
        // A later change of ours to the same place stays. Then Windows stays as it is, and what was there before both of them is what the later one restores.
        let above = r.step.place().and_then(|p| stay.iter_mut().find(|o| o.n > r.n && o.step.place().as_ref() == Some(&p)));
        let did = match above {
            Some(o) if r.step.leaves(&o.was) => journal::first(o.n, &r.was).map(|()| { o.was = r.was.clone(); *same = false; told(true, format!("{title}: \"{}\" goes further and is still in effect. Undo that as well, and it is as it was before", CATALOG.title(&o.entry))); Back::Done }).map_err(|x| format!("the journal cannot be written ({x})")),
            Some(_) => Ok(Back::Changed),
            None => steps::undo(&r.step, whom, &r.was),
        };
        match did {
            Ok(b) => {
                restart = restart.max(CATALOG.get(&r.entry).map_or(Restart::No, |e| e.restart));
                if matches!(&r.step, Step::Special(n) if special::waits(n)) { restart = Restart::Pc; }
                *same &= b == Back::Done;
                // An app that is still missing stays in the list, so that nobody forgets it
                if let Back::Store(_) = b { journal::wanted(r.n); } else { over.push(r.n); }
                // Another change of ours is still in the key that was made for this one
                if let (Step::Reg { user, path, .. }, steps::Was::Reg { made: Some(top), .. }) = (&r.step, &r.was) { let (root, p) = whom.place(*user, path); if reg::exists(root, &p) { let below = |x: &Step| matches!(x, Step::Reg { user: u, path: q, .. } if u == user && whom.place(*u, q).1.starts_with(top.as_str())); if let Some(o) = journal::of(&sid).iter().find(|o| o.n != r.n && !over.contains(&o.n) && below(&o.step)) { journal::key(o.n, top.clone()); } } }
                match b {
                    Back::Done => undone += 1,
                    Back::Changed => { undone += 1; told(true, format!("{title}: one setting has been changed since by something else, and stays that way")); }
                    // For another account, and for the Store itself, the window tries it next and says what came of it
                    Back::Store(l) => { store += l.len(); if whom.0.is_none() { *missing += l.iter().filter(|f| !f.starts_with(packages::STORE)).count(); } for family in l { say(News::Store { family }); } }
                }
            }
            Err(x) => { failed += 1; *same = false; told(false, format!("{title}: {x}")); }
        }
        *more -= 1;
        if *more == 0 { match *missing { 0 => if *same { told(true, format!("{title}: as before")); }, 1 => told(false, format!("{title}: the app has to come from the Store again")), n => told(false, format!("{title}: {n} apps have to come from the Store again")) } }
        say(News::Step);
    }
    if !over.is_empty() { settle(whom); }
    for n in over { journal::undone(n, &sid); }
    let standing = journal::of(&sid);
    let apps = if entries.is_empty() { vec![] } else { packages::of(whom.0.as_deref().unwrap_or("")) };
    let mut news = std::collections::BTreeSet::new();
    for e in entries {
        say(News::Entry { id: e.id.clone() });
        let (mut changed, bad) = (false, failed);
        for s in &e.steps {
            if steps::how(s, whom, &apps) == How::Open && let Some(was) = steps::was(s, whom, &apps) {
                // Windows has brought it back after an earlier run. What was there before that run is what undo has to restore. An app is another version by now.
                let earlier = (!matches!(s, Step::App(_))).then(|| standing.iter().find(|r| r.entry == e.id && r.step == *s)).flatten().map(|r| (r.n, r.was.clone()));
                let (noted, was) = match earlier { Some((n, was)) => (Ok(n), was), None => (journal::note(&run, &e.id, s, &was, &sid), was) };
                match noted {
                    // No journal entry, no change
                    Err(x) => { failed += 1; told(false, format!("{}: the journal cannot be written ({x})", e.title)); }
                    Ok(n) => match steps::make(s, whom, &was) {
                        Ok(top) => { made += 1; changed = true; if let Some(t) = top { journal::key(n, t); } }
                        Err(x) => {
                            failed += 1;
                            // Only what is as it was before is forgotten. The rest can still be undone.
                            let clean = steps::settled(s, whom, &was);
                            if clean { journal::failed(n); }
                            told(false, format!("{}: {x}{}", e.title, if clean { "" } else { ". A part of it was changed, History can undo that" }));
                        }
                    },
                }
            }
            say(News::Step);
        }
        if changed { if let Some(b) = browsers::of(&e.id) { news.insert(b.id); } restart = restart.max(e.restart); if failed == bad { told(true, e.title.clone()); } }
    }
    // Judged once more with these rights: whoever has written the job cannot name anything else
    let offered = if job.helpers.is_empty() { vec![] } else { helpers::list() };
    for id in &job.helpers {
        let Some((title, s)) = helpers::step(id, &offered) else { failed += 1; told(false, format!("{}: is not offered here any more", CATALOG.title(id))); say(News::Step); continue };
        if steps::how(&s, whom, &[]) == How::Open && let Some(was) = steps::was(&s, whom, &[]) {
            match journal::note(&run, id, &s, &was, &sid) {
                Err(x) => { failed += 1; told(false, format!("{title}: the journal cannot be written ({x})")); }
                Ok(n) => match steps::make(&s, whom, &was) { Ok(_) => { made += 1; told(true, format!("{title}: switched off")); } Err(x) => { failed += 1; if steps::settled(&s, whom, &was) { journal::failed(n); } told(false, format!("{title}: {x}")); } },
            }
        }
        say(News::Step);
    }
    // A browser reads its policies when it starts
    let all = crate::sys::procs::Lister::default().read();
    for b in browsers::ALL.iter().filter(|b| news.contains(b.id) && b.runs(&all).0 > 0) { told(true, format!("Close {0} and open it again, then it takes effect there", b.name)); }
    // Whatever belongs to entries that are switched off, also from earlier runs, ends now and not only after a restart
    if made + undone > 0 { sweep(whom, 3, |_| true); }
    for c in clean { let b = cleanup::clean(c); say(News::Freed { bytes: b }); say(News::Step); }
    for c in starts { match startup::set(c, whom) { Ok(()) => made += 1, Err(x) => { failed += 1; told(false, format!("{}: {x}", c.name)); } } say(News::Step); }
    say(News::Count { before, after: quiet::count() });
    if let Some(yes) = allow::listed(whom) { say(News::Allowed { yes }); }
    say(News::End { made, undone, failed, store, explorer: restart == Restart::Explorer, pc: restart == Restart::Pc });
}

/// Ends the services and helpers of the entries that are switched off. `least`: start type, 3 includes services that may run when something needs them. Returns how many programs that were.
pub(super) fn sweep(whom: &Whom, least: u32, of: impl Fn(&Entry) -> bool) -> usize {
    let mut ids: Vec<String> = journal::of(&whom.sid()).into_iter().map(|r| r.entry).collect();
    ids.sort(); ids.dedup();
    ids.iter().filter_map(|i| CATALOG.get(i)).filter(|e| of(e)).map(|e| {
        for s in &e.steps { if let Step::Service { name, start } = s && *start >= least && steps::how(s, whom, &[]) == How::Done { quiet::service(name); } }
        quiet::programs(&e.ends)
    }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::steps::{Was, how, make, undo, was}, sys::reg::Raw};
    const P: &str = r"Software\Hyper Desktop.Test\engine";
    fn step(name: &str, to: Option<Raw>) -> Step { Step::Reg { user: true, path: P.into(), name: name.into(), to } }
    /// Apply, journal, undo: the registry must be byte-identical afterwards
    #[test]
    fn undo_puts_back_exactly_what_was_there() {
        let _ = reg::remove_tree(Root::User, P); // left behind by a run that was cut off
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
            let n = journal::note("test", "test.entry", s, &w, "").unwrap();
            if let Some(t) = make(s, &me, &w).unwrap() { journal::key(n, t); }
            assert_eq!(how(s, &me, &[]), How::Done);
        }
        assert_eq!(journal::standing().len(), 4);
        reg::write(Root::User, P, "fresh", &Raw::text("somebody else")).unwrap();
        for r in journal::standing().into_iter().rev() {
            let b = undo(&r.step, &me, &r.was).unwrap();
            assert_eq!(b, if matches!(&r.step, Step::Reg { name, .. } if name == "fresh") { Back::Changed } else { Back::Done });
            journal::undone(r.n, "");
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
        assert_eq!(make(&s, &me, &Was::Special { on: true }), Err(steps::NEVER.into()));
        assert_eq!(make(&Step::Service { name: "wuauserv".into(), start: 4 }, &me, &Was::Special { on: true }), Err(steps::NEVER.into()));
    }
    /// The page only sends names. What is not offered on this PC is refused, whoever has written the job.
    #[test]
    fn helpers_only_from_the_own_list() {
        begin();
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        work(&Job { helpers: ["service:WinDefend", "service:mpssvc", r"task:\Microsoft\Windows\WindowsUpdate\Scheduled Start", "service:no such", "WinDefend"].map(String::from).to_vec(), ..Default::default() }, &Whom(None));
        let l = heard("");
        assert!(ended(&l) == (0, 0, 5) && journal::standing().is_empty() && l.iter().any(|n| matches!(n, News::Said { good: false, text } if text == "WinDefend: is not offered here any more")), "{l:?}");
        end();
    }
    #[test]
    fn a_job_with_rubbish_does_nothing() {
        begin();
        let j: Job = serde_json::from_str(r#"{"make":["../../evil","rm -rf"],"undo":["x"],"clean":["browsers","C:\\\\"],"startup":[{"name":"x","place":"UserRun","on":true}],"extra":1}"#).unwrap();
        work(&j, &Whom(None));
        let l = heard("");
        assert!(matches!(l.first(), Some(News::Begin { steps: 0, .. })) && l.contains(&News::End { made: 0, undone: 0, failed: 0, store: 0, explorer: false, pc: false }), "{l:?}");
        assert!(!l.iter().any(|n| matches!(n, News::Freed { .. } | News::Said { .. })), "places of the user are not cleaned with these rights");
        end();
    }
    fn begin() { let _ = std::fs::remove_dir_all(journal::folder()); std::fs::create_dir_all(journal::folder()).unwrap(); }
    fn end() { let _ = std::fs::remove_dir_all(journal::folder()); }
    fn ended(l: &[News]) -> (usize, usize, usize) { l.iter().find_map(|n| if let News::End { made, undone, failed, .. } = n { Some((*made, *undone, *failed)) } else { None }).unwrap() }
    /// The power goes after the note and before the change, and then everything is done once more
    #[test]
    fn a_run_that_was_cut_off_can_be_undone() {
        begin();
        const C: &str = r"Software\Hyper Desktop.Test\cut";
        let _ = reg::remove_tree(Root::User, C);
        let (me, s) = (Whom(None), Step::Reg { user: true, path: C.into(), name: "x".into(), to: Some(Raw::dword(1)) });
        reg::write(Root::User, C, "x", &Raw::text("mine")).unwrap();
        let old = was(&s, &me, &[]).unwrap();
        journal::note("one", "cut", &s, &old, &sid()).unwrap();
        let undo_all = || journal::standing().into_iter().rev().map(|r| { let b = undo(&r.step, &me, &r.was).unwrap(); journal::undone(r.n, ""); b }).collect::<Vec<_>>();
        assert_eq!(undo_all(), [Back::Done], "nothing had happened, and nobody else is blamed");
        for run in ["two", "three"] { journal::note(run, "cut", &s, &old, &sid()).unwrap(); }
        make(&s, &me, &old).unwrap();
        assert_eq!(undo_all(), [Back::Done, Back::Done]);
        assert_eq!(reg::string(Root::User, C, "x").as_deref(), Some("mine"));
        reg::remove(Root::User, C, "x").unwrap();
        reg::remove_empty(Root::User, C, C);
        end();
    }
    /// "As before" is only said when it is, after the last step. An app that Windows has no copy of is named and counted for itself.
    #[test]
    fn says_what_undo_has_done() {
        const K: &str = r"Software\Hyper Desktop.Test\says";
        let _ = reg::remove_tree(Root::User, K);
        begin();
        let me = Whom(None);
        let reg = |name: &str| Step::Reg { user: true, path: K.into(), name: name.into(), to: Some(Raw::dword(1)) };
        let none = Was::Reg { value: None, made: None };
        for n in ["a", "b", "c", "d", "e"] { reg::write(Root::User, K, n, &Raw::dword(1)).unwrap(); }
        // Somebody else has changed this one
        reg::write(Root::User, K, "f", &Raw::dword(7)).unwrap();
        let app = |name: &str| (Step::App(name.into()), Was::App { list: vec![packages::Found { full: format!("{name}_1_x64__x"), family: format!("{name}_x"), name: name.into(), new: false }] });
        let refused = (Step::Service { name: "WinDefend".into(), start: 4 }, none.clone());
        let l = [("whole", (reg("a"), none.clone())), ("apps", app("No.Such")), ("refused", refused), ("changed", (reg("f"), none.clone())), ("whole", (reg("b"), none.clone())), ("apps", app("No.Other")), ("refused", (reg("c"), none.clone())), ("changed", (reg("d"), none.clone())), ("one", app("No.Third")), ("one", (reg("e"), none.clone())), ("Store", app(packages::STORE))];
        for (id, (s, w)) in &l { journal::note("r", id, s, w, &sid()).unwrap(); }
        let _ = std::fs::remove_file(progress());
        work(&Job { undo: l.iter().map(|x| x.0.to_string()).collect(), ..Default::default() }, &me);
        let news = heard("");
        let said: Vec<(bool, &str)> = news.iter().filter_map(|n| if let News::Said { good, text } = n { Some((*good, text.as_str())) } else { None }).collect();
        assert_eq!(said, [(false, "one: the app has to come from the Store again"), (true, "changed: one setting has been changed since by something else, and stays that way"), (false, &*format!("refused: {}", steps::NEVER)), (false, "apps: 2 apps have to come from the Store again"), (true, "whole: as before")]);
        assert!(news.contains(&News::End { made: 0, undone: 6, failed: 1, store: 4, explorer: false, pc: false }), "{news:?}");
        assert_eq!(news.iter().filter(|n| matches!(n, News::Store { .. })).count(), 4);
        // The window has got one of them back for this account
        let mut c = crate::monkey::hidden("cmd").args(["/d", "/c", "exit 0"]).spawn().unwrap();
        c.wait().unwrap();
        let mut r = Running { process: HANDLE(std::os::windows::io::IntoRawHandle::into_raw_handle(c)), sign: String::new(), job: journal::folder().join("job"), held: None, read: 0, allows: false, fetching: vec![], back: 1, last: None };
        assert!(r.news().0.contains(&News::End { made: 0, undone: 7, failed: 1, store: 3, explorer: false, pc: false }));
        drop(r);
        reg::remove_tree(Root::User, K).unwrap();
        end();
    }
    /// Two entries change the same value, one after the other, and are undone in any order: what was there first comes back, and nothing of ours in between
    #[test]
    fn what_was_there_first_comes_back() {
        const K: &str = r"Software\Hyper Desktop.Test\above";
        let _ = reg::remove_tree(Root::User, K);
        let me = Whom(None);
        let step = |to: u32| Step::Reg { user: true, path: K.into(), name: "x".into(), to: Some(Raw::dword(to)) };
        let make = |id: &str, to: u32| { let s = step(to); let w = was(&s, &me, &[]).unwrap(); let n = journal::note("r", id, &s, &w, &sid()).unwrap(); if let Some(t) = make(&s, &me, &w).unwrap() { journal::key(n, t); } };
        let undo = |l: &[&str]| { let _ = std::fs::remove_file(progress()); work(&Job { undo: l.iter().map(|s| s.to_string()).collect(), ..Default::default() }, &me); ended(&heard("")) };
        let now = || reg::read(Root::User, K, "x").and_then(|v| v.as_text().or(v.as_dword().map(|n| n.to_string())));
        for (first, order) in [(Some("mine"), vec![&["one"][..], &["two"], &["three"]]), (None, vec![&["two"], &["one"], &["three"]]), (Some("mine"), vec![&["one", "two"], &["three"]]), (None, vec![&["three"], &["one"], &["two"]]), (Some("mine"), vec![&["two", "one", "three"]])] {
            begin();
            let _ = reg::remove_tree(Root::User, K);
            if let Some(t) = first { reg::write(Root::User, K, "x", &Raw::text(t)).unwrap(); }
            for (n, id) in ["one", "two", "three"].iter().enumerate() { make(id, n as u32 + 1); }
            for l in &order { assert_eq!(undo(l), (0, l.len(), 0), "{order:?}"); }
            assert_eq!((now().as_deref(), journal::standing().len()), (first, 0), "{order:?}");
            assert!(first.is_some() || !reg::exists(Root::User, K), "the key that was made for it is gone");
        }
        // While the later one stands its value stays, and it is not said to be as before
        let said = || heard("").into_iter().filter_map(|n| if let News::Said { text, .. } = n { Some(text) } else { None }).collect::<Vec<_>>();
        begin();
        let _ = reg::remove_tree(Root::User, K);
        make("one", 1);
        make("two", 2);
        assert_eq!((undo(&["one"]), now().as_deref()), ((0, 1, 0), Some("2")));
        assert!(said().len() == 1 && said()[0].starts_with("one: \"two\" goes further"), "{:?}", said());
        // What somebody else has set between the two is not lost for ours
        begin();
        reg::remove(Root::User, K, "x").unwrap();
        make("one", 1);
        reg::write(Root::User, K, "x", &Raw::text("somebody else")).unwrap();
        make("two", 2);
        assert_eq!((undo(&["one"]), now().as_deref()), ((0, 1, 0), Some("2")));
        assert!(said().len() == 1 && said()[0].contains("changed since by something else"), "{:?}", said());
        assert_eq!((undo(&["two"]), now().as_deref()), ((0, 1, 0), Some("somebody else")));
        reg::remove(Root::User, K, "x").unwrap();
        reg::remove_empty(Root::User, K, K);
        end();
    }
    /// Two people use the PC. Each gets back what was theirs, and neither touches the other one's.
    #[test]
    fn two_accounts_keep_apart() {
        begin();
        const T: &str = r"Software\Hyper Desktop.Test\two";
        let _ = reg::remove_tree(Root::User, T);
        // A place below our own account stands in for the settings of another one
        let (a, b) = (Whom(None), Whom(Some(format!(r"{}\{T}\other", sid()))));
        let at = |w: &Whom| { let (r, p) = w.place(true, r"Software\Hyper Desktop.Test\two\key"); (r, p) };
        let s = Step::Reg { user: true, path: r"Software\Hyper Desktop.Test\two\key".into(), name: "x".into(), to: Some(Raw::dword(1)) };
        for (w, old) in [(&a, "of a"), (&b, "of b")] {
            let (r, p) = at(w);
            reg::write(r, &p, "x", &Raw::text(old)).unwrap();
            let was = was(&s, w, &[]).unwrap();
            journal::note("r", "two", &s, &was, &w.sid()).unwrap();
            make(&s, w, &was).unwrap();
        }
        let now = |w: &Whom| { let (r, p) = at(w); reg::read(r, &p, "x").and_then(|v| v.as_text()) };
        let undo_as = |w: &Whom| { let _ = std::fs::remove_file(progress()); work(&Job { undo: vec!["two".into()], ..Default::default() }, w); ended(&heard("")) };
        assert_eq!((undo_as(&b), now(&b).as_deref(), now(&a)), ((0, 1, 0), Some("of b"), None));
        assert_eq!((journal::of(&a.sid()).len(), journal::of(&b.sid()).len()), (1, 0));
        assert_eq!((undo_as(&a), now(&a).as_deref()), ((0, 1, 0), Some("of a")));
        // Windows only has the settings of accounts that are signed in
        let away = Whom(Some("S-1-5-21-1-2-3-1001".into()));
        assert!(undo(&s, &away, &Was::Reg { value: None, made: None }).is_err() && make(&s, &away, &Was::Reg { value: None, made: None }).is_err());
        for (r, p) in [at(&a), at(&b)] { reg::remove(r, &p, "x").unwrap(); }
        reg::remove_tree(Root::User, T).unwrap();
        end();
    }
    /// A journal that somebody else has written cannot make the undo touch what is protected
    #[test]
    fn undo_checks_the_journal() {
        begin();
        let r = |path: &str, name: &str| Step::Reg { user: false, path: path.into(), name: name.into(), to: None };
        for s in [r(r"SYSTEM\CurrentControlSet\Control\Lsa", "x"), r(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", "Shell"), Step::Service { name: "WinDefend".into(), start: 4 }, Step::Gone(r"SYSTEM\CurrentControlSet\Services\x".into()), Step::Task(r"\Microsoft\Windows\WindowsUpdate\Scheduled Start".into())] {
            journal::note("r", "evil", &s, &Was::Reg { value: Some(Raw::text("evil.exe")), made: None }, "").unwrap();
        }
        journal::note("r", "evil", &Step::Special("pins.all".into()), &Was::Files { list: vec![(r"C:\Windows".into(), Some("00".into()))] }, "").unwrap();
        work(&Job { undo: vec!["evil".into()], ..Default::default() }, &Whom(None));
        assert_eq!((ended(&heard("")), journal::standing().len()), ((0, 0, 6), 6));
        end();
    }
    #[test]
    fn the_one_who_asks_is_the_owner_of_the_file() {
        let (me, other) = ("S-1-5-21-1-1-1-1001", "S-1-5-21-1-1-1-1002");
        let a = |o: &str| account(o, me).map(|w| w.0);
        assert_eq!([a(me), a(ADMINS), a(other), a("S-1-12-1-5-6"), a("S-1-5-18"), a("S-1-1-0"), a("")], [Some(None), Some(None), Some(Some(other.into())), Some(Some("S-1-12-1-5-6".into())), None, None, None]);
        let d = std::env::temp_dir().join(format!("hyper-job-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("job.json");
        std::fs::write(&f, r#"{"sign":"s","sid":"S-1-5-21-9-9-9-500","make":["ads.start"],"unprotect":true}"#).unwrap();
        let (j, w) = asked(&f, &sid()).unwrap();
        assert!(j.sign == "s" && j.make == ["ads.start"] && w.0.is_none(), "whatever the text says about the account");
        std::fs::write(&f, format!("{}{}", r#"{"sign":"s"}"#, " ".repeat(LONGEST as usize))).unwrap();
        assert!(asked(&f, &sid()).is_none(), "too long");
        assert!(asked(&d.join("none.json"), &sid()).is_none() && asked(&d, &sid()).is_none());
        // While the window holds it, nobody can change, replace or delete it
        std::fs::write(&f, "{}").unwrap();
        let held = OpenOptions::new().write(true).share_mode(1).open(&f).unwrap();
        assert!(std::fs::write(&f, "x").is_err() && std::fs::remove_file(&f).is_err() && std::fs::rename(&f, d.join("b")).is_err() && asked(&f, &sid()).is_some());
        drop(held);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Everybody can make folders in ProgramData, so the one for the journal may be waiting there already
    #[test]
    fn the_folder_is_made_safe() {
        let d = std::env::temp_dir().join(format!("hyper-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("theirs")).unwrap();
        let (dir, rights) = (d.join("Journal"), format!("D:P(A;OICI;FA;;;{})", sid()));
        let yes = |p: &Path| reach::itself(p).is_some();
        let list = || { let mut l: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(); l.sort(); l };
        // A link to somewhere else
        assert!(crate::monkey::hidden("cmd").args(["/d", "/c", "mklink", "/J"]).arg(&dir).arg(d.join("theirs")).output().unwrap().status.success());
        std::fs::write(dir.join("journal.jsonl"), "planted").unwrap();
        made_safe(&dir, &rights, &yes).unwrap();
        assert!(yes(&dir) && !dir.join("journal.jsonl").exists() && d.join(r"theirs\journal.jsonl").exists());
        assert!(reach::rights(&dir).unwrap().ends_with(&rights[3..]) && list().len() == 3, "{:?}", list());
        // The second time there is nothing to do, and what is in it stays
        std::fs::write(dir.join("journal.jsonl"), "ours").unwrap();
        made_safe(&dir, &rights, &|p| p == dir).unwrap();
        assert!(dir.join("journal.jsonl").exists());
        // Ours, but open to everybody for a while, and somebody has used that
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::create_dir(&dir).unwrap();
        for f in ["journal.jsonl", "HyperDesktop.exe"] { std::fs::write(dir.join(f), f).unwrap(); }
        made_safe(&dir, &rights, &|p| !p.ends_with("HyperDesktop.exe")).unwrap();
        assert!(dir.join("journal.jsonl").exists() && !dir.join("HyperDesktop.exe").exists() && reach::rights(&dir).unwrap().ends_with(&rights[3..]));
        // A folder of somebody else
        made_safe(&dir, &rights, &|_| false).unwrap();
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The window hears why nothing has happened
    #[test]
    fn a_reason_is_told() {
        use std::os::windows::io::IntoRawHandle;
        begin();
        for (code, want) in [(13, Some("ProgramData")), (0, None)] {
            let mut c = crate::monkey::hidden("cmd").args(["/d", "/c", &format!("exit {code}")]).spawn().unwrap();
            c.wait().unwrap();
            let mut r = Running { process: HANDLE(c.into_raw_handle()), sign: "none".into(), job: journal::folder().join("job"), held: None, read: 0, allows: false, fetching: vec![], back: 0, last: None };
            let (l, over) = r.news();
            assert!(over && match want { Some(w) => l.len() == 2 && matches!(&l[0], News::Said { good: false, text } if text.contains(w)) && ended(&l).2 == 1, None => l.is_empty() }, "{l:?}");
        }
        end();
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
            work(&Job { sign: "a".into(), make: pure.clone(), unprotect: true, ..Default::default() }, &me);
            let mixed: Vec<_> = steps.iter().filter(|(id, _)| !pure.iter().any(|p| p == id)).collect();
            for (id, s) in &mixed { let w = was(s, &me, &[]).unwrap(); let n = journal::note("a", id, s, &w, "").unwrap(); match make(s, &me, &w) { Ok(t) => if let Some(t) = t { journal::key(n, t); }, Err(e) => panic!("{id}: {e} {s:?}") } }
            for (id, s) in &steps { assert_eq!(how(s, &me, &[]), How::Done, "{id} {s:?}"); }
            for r in journal::standing().into_iter().rev().filter(|r| !pure.contains(&r.entry)) { assert_eq!(undo(&r.step, &me, &r.was), Ok(Back::Done), "{} {:?}", r.entry, r.step); journal::undone(r.n, ""); }
            work(&Job { sign: "b".into(), undo: pure.clone(), ..Default::default() }, &me);
            assert!(journal::standing().is_empty());
            let after = now();
            for x in before.iter().filter(|x| !after.contains(x)).chain(after.iter().filter(|x| !before.contains(x))) { println!("differs: {x}"); }
            assert_eq!(before, after, "odd values: {odd}");
            println!("{} changes there and back, odd values: {odd}", steps.len());
        }
        // One setting in a text with others, which may change in the meantime
        let place = (r"Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
        let now = || reg::string(Root::User, place.0, place.1);
        let one = |make: bool| { let l = vec!["games.windowed".to_string()]; work(&if make { Job { sign: "w".into(), make: l, ..Default::default() } } else { Job { sign: "w".into(), undo: l, ..Default::default() } }, &me); now() };
        // Only Windows 11 has it
        if !CATALOG.get("games.windowed").unwrap().steps.is_empty() {
        reg::remove(Root::User, place.0, place.1).unwrap();
        assert_eq!((one(true).as_deref(), one(false)), (Some("SwapEffectUpgradeEnable=1;"), None));
        reg::write(Root::User, place.0, place.1, &Raw::text("SwapEffectUpgradeEnable=0;VRROptimizeEnable=0;")).unwrap();
        assert_eq!(one(true).as_deref(), Some("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;"));
        reg::write(Root::User, place.0, place.1, &Raw::text("SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;")).unwrap();
        assert_eq!(one(false).as_deref(), Some("VRROptimizeEnable=1;SwapEffectUpgradeEnable=0;"));
        }
        assert!(journal::standing().is_empty());
        let l = ["services.split", "privacy.devices", "security.updates"].map(String::from).to_vec();
        work(&Job { sign: "k".into(), make: l.clone(), unprotect: true, ..Default::default() }, &me);
        let steps = || l.iter().flat_map(|i| &CATALOG.get(i).unwrap().steps);
        for s in steps() { if let Step::Reg { user, path, name, .. } = s { reg::write(if *user { Root::User } else { Root::Machine }, path, name, &Raw::dword(5)).unwrap(); } }
        let ours = steps().take_while(|s| !matches!(s, Step::Reg { name, .. } if name == "FlightSettingsMaxPauseDays")).filter(|s| matches!(s, Step::Reg { user: false, .. })).count();
        assert!(ours >= 3 && keep::mend(&me) == ours && keep::mend(&me) == 0);
        for s in steps() { if let Step::Reg { user, path, .. } = s { assert_eq!(how(s, &me, &[]) == How::Done, !user && !path.contains("WindowsUpdate"), "{s:?}"); } }
        work(&Job { sign: "l".into(), undo: l.clone(), ..Default::default() }, &me);
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        let s = |i: &str| CATALOG.get(i).unwrap().steps[0].clone();
        let Step::Reg { path, name, .. } = s("start.combine.full") else { unreachable!() };
        let now = || reg::dword(Root::User, &path, &name);
        reg::write(Root::User, &path, &name, &Raw::dword(7)).unwrap();
        let job = |make: &str, undo: &str| { work(&Job { sign: "c".into(), make: vec![make.into()], undo: vec![undo.into()], ..Default::default() }, &me); (now(), journal::standing().len()) };
        assert_eq!([job("start.combine.full", ""), job("start.combine.never", "start.combine.full"), job("", "start.combine.never")], [(Some(1), 1), (Some(2), 1), (Some(7), 0)]);
        // Without the second confirmation, protection stays on
        for e in CATALOG.entries.iter().filter(|e| e.guarded()) { assert_eq!(job(&e.id, ""), (Some(7), 0), "{}", e.id); }
        // An update of Windows switches it on again, and it is switched off a second time. Undo knows what was there at first.
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        let Step::Reg { path, name, .. } = s("start.seconds") else { unreachable!() };
        reg::write(Root::User, &path, &name, &Raw::text("mine")).unwrap();
        let seconds = |make: bool| { let l = vec!["start.seconds".to_string()]; work(&if make { Job { make: l, ..Default::default() } } else { Job { undo: l, ..Default::default() } }, &me); (reg::dword(Root::User, &path, &name), journal::standing().len()) };
        assert_eq!(seconds(true), (Some(1), 1));
        reg::write(Root::User, &path, &name, &Raw::dword(0)).unwrap();
        assert_eq!((seconds(true), seconds(false)), ((Some(1), 1), (None, 0)));
        assert_eq!(reg::string(Root::User, &path, &name).as_deref(), Some("mine"));
        // Four places belong together, and the last one refuses: the other three go back
        let of = |n: &str| (format!(r"Control Panel\\Accessibility\\{n}"), "Flags");
        let all = ["Keyboard Response", "ToggleKeys", "MouseKeys", "HighContrast"];
        for (n, k) in all.iter().enumerate() { let (p, v) = of(k); reg::write(Root::User, &p, v, &Raw::text(&(126 + n).to_string())).unwrap(); }
        let k = reg::open(Root::User, &of("HighContrast").0, KEY_ALL_ACCESS).unwrap();
        with_rights("D:P(D;;0x2;;;WD)(A;;KA;;;WD)", |d| unsafe { RegSetKeySecurity(k.0, DACL_SECURITY_INFORMATION, d).ok() }).unwrap();
        let _ = std::fs::remove_file(progress());
        work(&Job { make: vec!["system.helpkeys".into()], ..Default::default() }, &me);
        assert_eq!((ended(&heard("")), journal::standing().len()), ((0, 0, 1), 0));
        for (n, k) in all.iter().enumerate() { let (p, v) = of(k); assert_eq!(reg::string(Root::User, &p, v), Some((126 + n).to_string()), "{k}"); }
        with_rights("D:P(A;;KA;;;WD)", |d| unsafe { RegSetKeySecurity(k.0, DACL_SECURITY_INFORMATION, d).ok() }).unwrap();
        // One step of an entry is made and one is refused: it is not said to be done
        let Step::Reg { path, .. } = s("privacy.adid") else { unreachable!() };
        reg::write(Root::User, &path, "other", &Raw::dword(1)).unwrap();
        let k = reg::open(Root::User, &path, KEY_ALL_ACCESS).unwrap();
        with_rights("D:P(D;;0x2;;;WD)(A;;KA;;;WD)", |d| unsafe { RegSetKeySecurity(k.0, DACL_SECURITY_INFORMATION, d).ok() }).unwrap();
        let _ = std::fs::remove_file(progress());
        work(&Job { make: vec!["privacy.adid".into(), "privacy.language".into()], ..Default::default() }, &me);
        let said: Vec<bool> = heard("").into_iter().filter_map(|n| if let News::Said { good, text } = n { println!("{text}"); Some(good) } else { None }).collect();
        assert_eq!((ended(&heard("")), said), ((2, 0, 1), vec![false, true]));
        with_rights("D:P(A;;KA;;;WD)", |d| unsafe { RegSetKeySecurity(k.0, DACL_SECURITY_INFORMATION, d).ok() }).unwrap();
        work(&Job { undo: vec!["privacy.adid".into(), "privacy.language".into()], ..Default::default() }, &me);
        work(&Job { make: vec!["system.helpkeys".into(), "system.sticky".into(), "system.animations".into()], ..Default::default() }, &me);
        assert_eq!(reg::string(Root::User, &of("MouseKeys").0, "Flags").as_deref(), Some("128"), "a value without our bit stays");
        assert_eq!(reg::string(Root::User, &of("HighContrast").0, "Flags").as_deref(), Some("129"));
        work(&Job { undo: vec!["system.helpkeys".into(), "system.sticky".into(), "system.animations".into()], ..Default::default() }, &me);
        assert!(journal::standing().is_empty() && reg::read(Root::User, &of("StickyKeys").0, "Flags").is_none() && reg::string(Root::User, &of("ToggleKeys").0, "Flags").as_deref() == Some("127"));
        let _ = std::fs::remove_dir_all(journal::folder());
    }
    #[test]
    fn whole_catalogue_there_and_back() {
        // Windows 10, and Windows 11 with the most entries
        let clear = || unsafe { let _ = windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!(r"Software\Hyper Desktop.Test\play")); };
        clear();
        for build in ["19045", "26200"] {
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "debloat::engine::tests::whole_catalogue", "--ignored", "--nocapture"]).env("HYPER_PLAY", "1").env("HYPER_BUILD", build).output().unwrap();
        clear();
        let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && t.contains("1 passed"), "{build}: {t}");
        println!("{t}");
        }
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
        work(&Job { sign: "x".into(), make: l.clone(), ..Default::default() }, &Whom(None));
        let half: Vec<_> = l.iter().flat_map(|i| &CATALOG.get(i).unwrap().steps).map(|s| how(s, &Whom(None), &[])).collect();
        let stood = journal::standing().len();
        work(&Job { sign: "y".into(), undo: l.clone(), ..Default::default() }, &Whom(None));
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
