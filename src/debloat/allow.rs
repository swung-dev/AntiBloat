//! Controlled folder access of Windows Security (page Ransomware protection): programs that Windows does not know may not change Documents, Pictures, Videos, Music and Favorites. This puts Hyper's own programs on its list of allowed ones, and nothing else.
//! How Windows does it: a program is allowed by its path, a `*` may stand for a folder in it, and it counts for programs that are started afterwards. Only an administrator can read or change the list, through WMI, the same way as Add-MpPreference in PowerShell.
use super::{engine, special, steps::{Back, How, Was, Whom, text}};
use crate::{config::{self, cfg}, files::list};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{Foundation::FILETIME, System::{Com::*, EventLog::*, Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE}, SystemInformation::GetSystemTimeAsFileTime, Threading::*, Variant::*, Wmi::*}, UI::Shell::FOLDERID_LocalAppData},
    core::{BSTR, HSTRING, PCWSTR, PWSTR, w},
};

/// Its entry in the catalogue
pub const ID: &str = "system.allowed";
/// Below the folder for local data of the user, exactly where Hyper installs them
const PROGRAM: &str = r"Programs\Hyper Desktop\HyperDesktop.exe";
/// The engine of hBrowser and hCord lies in a folder with its version, which is another one after every update. `firefox.exe` is started if ours could not be made.
const ENGINES: &str = r"Hyper Desktop\Browser\engine\";
const ENGINE: [&str; 2] = ["hBrowser.exe", "firefox.exe"];
/// Somebody may have allowed this before the new name. No program lies there any more, so nothing should be allowed there.
const OLD: &str = r"Programs\AntiBloat\AntiBloat.exe";

/// When all of them were seen on the list, and which these were. 100 ns since 1601
#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen { pub at: u64, pub paths: Vec<String> }

fn base(whom: &Whom) -> Option<PathBuf> { match &whom.0 { None => list::known(&FOLDERID_LocalAppData), Some(_) => special::home(whom).map(|h| h.join(r"AppData\Local")) } }
fn ours(base: &Path) -> Vec<String> { std::iter::once(base.join(PROGRAM)).chain(ENGINE.iter().map(|e| base.join(format!(r"{ENGINES}*\{e}")))).map(|p| p.to_string_lossy().to_string()).collect() }
fn has(l: &[String], p: &str) -> bool { l.iter().any(|x| x.to_lowercase() == p.to_lowercase()) }
fn missing(l: &[String], base: &Path) -> Vec<String> { ours(base).into_iter().filter(|p| !has(l, p)).collect() }
fn old(l: &[String], base: &Path) -> Vec<String> { let o = [base.join(OLD).to_string_lossy().to_string()]; l.iter().filter(|p| has(&o, p)).cloned().collect() }

/// The protection is on. What a company has set goes first. The other values only write down, or guard only the start of the disk.
pub fn on() -> bool {
    #[cfg(test)]
    return tests::ON.get();
    #[cfg(not(test))]
    { use crate::sys::reg::{self, Root}; [r"SOFTWARE\Policies", "SOFTWARE"].iter().find_map(|p| reg::dword(Root::Machine, &format!(r"{p}\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access"), "EnableControlledFolderAccess")) == Some(1) }
}
/// Everything that is allowed. `None`: no rights to see it, or Defender does not answer.
fn all() -> Option<Vec<String>> {
    #[cfg(test)]
    return tests::LIST.with_borrow(|l| l.clone());
    #[cfg(not(test))]
    { if engine::is_admin() { defender::allowed().map_err(|e| crate::log(&format!("allowed programs: {e}"))).ok() } else { None } }
}
fn change(add: bool, l: &[String]) -> Result<(), String> {
    if l.is_empty() { return Ok(()); }
    #[cfg(test)]
    return tests::change(add, l);
    #[cfg(not(test))]
    defender::change(add, l).map_err(|e| format!("Windows Security said no: {e}"))
}

/// Without rights only what is remembered can be told
pub fn how(whom: &Whom) -> How {
    let Some(b) = base(whom) else { return How::Missing };
    if all().map_or_else(|| seen().is_some(), |l| missing(&l, &b).is_empty() && old(&l, &b).is_empty()) { How::Done } else if on() { How::Open } else { How::Missing }
}
pub fn was(whom: &Whom) -> Option<Was> { let (b, l) = (base(whom)?, all()?); Some(Was::Allowed { added: missing(&l, &b), gone: old(&l, &b) }) }
pub fn make(whom: &Whom, was: &Was) -> Result<(), String> {
    let (Was::Allowed { added, gone }, Some(b)) = (was, base(whom)) else { return Err("does not fit".into()) };
    if !crate::DRY && !b.join(PROGRAM).is_file() { return Err("Hyper is not installed, and only the installed one can be allowed".into()); }
    let r = change(true, added).and_then(|()| change(false, gone)).and_then(|()| if how(whom) == How::Done { Ok(()) } else { Err("Windows Security did not take it. Tamper Protection or a rule of a company can be the reason, and Hyper does not go around them".into()) });
    // It will not stand in the journal then, so nothing of it may stay
    if r.is_err() { let _ = change(false, added); let _ = change(true, gone); }
    r
}
/// Only what this has added goes. What was allowed by hand before stays.
pub fn undo(was: &Was) -> Result<Back, String> {
    let Was::Allowed { added, gone } = was else { return Err("does not fit".into()) };
    let l = all().ok_or("Windows Security does not say which programs are allowed")?;
    let here: Vec<String> = added.iter().filter(|p| has(&l, p)).cloned().collect();
    change(false, &here)?;
    change(true, gone)?;
    Ok(if here.len() == added.len() { Back::Done } else { Back::Changed })
}
/// Whether all of them are on the list. `None`: it cannot be read.
pub fn listed(whom: &Whom) -> Option<bool> { Some(missing(&all()?, &base(whom)?).is_empty()) }

fn time(f: FILETIME) -> u64 { (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 }
/// The user cannot read the list, so what an elevated run has seen there is kept
pub fn remember(yes: bool) {
    let at = time(unsafe { GetSystemTimeAsFileTime() });
    let seen = base(&Whom(None)).filter(|_| yes).map(|b| Seen { at, paths: ours(&b) });
    config::change(|c| c.allowed = seen);
}
pub fn seen() -> Option<Seen> { let b = base(&Whom(None))?; cfg().allowed.clone().filter(|s| missing(&s.paths, &b).is_empty()) }
/// When this program was started
fn began() -> u64 { let (mut a, mut b, mut c, mut d) = Default::default(); unsafe { let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut c, &mut d); } time(a) }
/// It is allowed, but this program was started before that
pub fn too_old() -> bool { config::reload(); seen().is_some_and(|s| began() < s.at) }
/// Windows blocked this program although it should be allowed, so somebody has taken it from the list
pub fn refused() { if !too_old() && cfg().allowed.is_some() { config::change(|c| c.allowed = None); } }

/// The name of one of our programs. `path` as Windows writes it into its log
fn named(path: &str, base: &Path) -> Option<&'static str> {
    let (p, at) = (path.to_lowercase(), |s: &str| base.join(s).to_string_lossy().to_lowercase());
    if p == at(PROGRAM) { return Some("Hyper"); }
    let (version, exe) = p.strip_prefix(&at(ENGINES))?.split_once('\\')?;
    (!version.is_empty() && ENGINE.iter().any(|e| e.to_lowercase() == exe)).then_some("hBrowser")
}
/// The last time that one of our programs was blocked, from the log of Defender, which everybody can read
fn blocked() -> Option<(&'static str, u64)> {
    #[cfg(test)]
    return tests::BLOCKED.get();
    #[cfg(not(test))]
    { let b = base(&Whom(None))?; blocks(64).into_iter().find_map(|(p, at)| Some((named(&p, &b)?, at))) }
}
/// Programs that were blocked and when, the last one first
fn blocks(most: usize) -> Vec<(String, u64)> {
    let mut l = vec![];
    unsafe {
        let Ok(q) = EvtQuery(None, w!("Microsoft-Windows-Windows Defender/Operational"), w!("*[System[EventID=1123]]"), EvtQueryChannelPath.0 | EvtQueryReverseDirection.0) else { return l };
        if let Ok(c) = EvtCreateRenderContext(Some(&[w!("Event/System/TimeCreated/@SystemTime"), w!("Event/EventData/Data[@Name='Process Name']")]), EvtRenderContextValues.0) {
            let (mut e, mut n) = (vec![0isize; most], 0);
            let _ = EvtNext(q, &mut e, 1000, 0, &mut n);
            for e in &e[..n as usize] {
                let (mut b, mut used, mut many) = ([0u64; 512], 0, 0);
                if EvtRender(Some(c), EVT_HANDLE(*e), EvtRenderEventValues.0, size_of_val(&b) as u32, Some(b.as_mut_ptr() as _), &mut used, &mut many).is_ok() && many == 2 {
                    let v = &*(b.as_ptr() as *const [EVT_VARIANT; 2]);
                    if v[0].Type == EvtVarTypeFileTime.0 as u32 && v[1].Type == EvtVarTypeString.0 as u32 { l.push((v[1].Anonymous.StringVal.to_string().unwrap_or_default(), v[0].Anonymous.FileTimeVal)); }
                }
                let _ = EvtClose(EVT_HANDLE(*e));
            }
            let _ = EvtClose(c);
        }
        let _ = EvtClose(q);
    }
    l
}

/// How things stand, for the settings
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stand { Off, /** Seen on the list, and whether one was blocked after that */ Yes(u64, Option<(&'static str, u64)>), No(Option<(&'static str, u64)>) }
pub fn stand() -> Stand {
    if !on() { return Stand::Off; }
    match seen() { Some(s) => Stand::Yes(s.at, blocked().filter(|b| b.1 > s.at)), None => Stand::No(blocked()) }
}
impl Stand {
    /// In a word, and what it means
    pub fn says(&self) -> (&'static str, String) {
        let when = |b: &(&str, u64)| format!("{} was blocked: {}.", b.0, list::time_text(b.1));
        match self {
            Stand::Off => ("Off", "Windows does not guard your folders, so nothing has to be allowed.".into()),
            Stand::Yes(at, None) => ("Allowed", format!("Hyper and hBrowser are on the list of Windows. Seen there: {}.", list::time_text(*at))),
            Stand::Yes(_, Some(b)) => ("Allowed", format!("{} If it was open before it was allowed, close it and open it again. Otherwise allow it once more.", when(b))),
            Stand::No(b) => (if b.is_some() { "Blocked" } else { "Not known" }, format!("{}Windows Security keeps programs it does not know from changing Documents, Pictures, Videos and Music. Hyper is one of them, until it is allowed.", b.as_ref().map_or(String::new(), |b| when(b) + " "))),
        }
    }
}

/// The settings of Defender: class MSFT_MpPreference, whose methods belong to the class and need no object
mod defender {
    use super::*;
    const CLASS: &str = "MSFT_MpPreference";
    const LIST: PCWSTR = w!("ControlledFolderAccessAllowedApplications");
    type Got<T> = windows::core::Result<T>;
    /// Needs COM
    fn open() -> Got<IWbemServices> {
        unsafe {
            let (l, no): (IWbemLocator, _) = (CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?, BSTR::new());
            let s = l.ConnectServer(&BSTR::from(r"ROOT\Microsoft\Windows\Defender"), &no, &no, &no, 0, &no, None)?;
            CoSetProxyBlanket(&s, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            Ok(s)
        }
    }
    pub fn allowed() -> Result<Vec<String>, String> {
        let read = || -> Got<Vec<String>> { unsafe {
            let e = open()?.CreateInstanceEnum(&BSTR::from(CLASS), WBEM_GENERIC_FLAG_TYPE(WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0), None)?;
            let (mut o, mut n) = ([None], 0);
            e.Next(10_000, &mut o, &mut n).ok()?;
            let Some(o) = &o[0] else { return Err(windows::Win32::Foundation::E_FAIL.into()) };
            let mut v = VARIANT::default();
            o.Get(LIST, 0, &mut v, None, None)?;
            let (mut p, mut n) = (std::ptr::null_mut::<PWSTR>(), 0);
            // Nothing is on the list
            if v.vt() == VT_NULL || v.vt() == VT_EMPTY { return Ok(vec![]); }
            VariantToStringArrayAlloc(&v, &mut p, &mut n)?;
            let l = std::slice::from_raw_parts(p, n as usize).iter().map(|s| { let t = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as _)); t }).collect();
            CoTaskMemFree(Some(p as _));
            Ok(l)
        } };
        match read() {
            // Then it holds one line that says so
            Ok(l) if l.first().is_some_and(|p| p.starts_with("N/A")) => Err("only an administrator can read them".into()),
            r => r.map_err(text),
        }
    }
    /// The call with its list, before it is sent
    pub fn call(s: &IWbemServices, add: bool, l: &[String]) -> Got<IWbemClassObject> {
        unsafe {
            let (mut class, mut form) = (None, None);
            s.GetObject(&BSTR::from(CLASS), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None)?;
            class.ok_or(windows::Win32::Foundation::E_FAIL)?.GetMethod(&HSTRING::from(word(add)), 0, &mut form, std::ptr::null_mut())?;
            let c = form.ok_or(windows::Win32::Foundation::E_FAIL)?.SpawnInstance(0)?;
            let l: Vec<HSTRING> = l.iter().map(HSTRING::from).collect();
            let l: Vec<PCWSTR> = l.iter().map(|p| PCWSTR(p.as_ptr())).collect();
            c.Put(LIST, 0, &InitVariantFromStringArray(&l)?, 0)?;
            Ok(c)
        }
    }
    fn word(add: bool) -> &'static str { if add { "Add" } else { "Remove" } }
    pub fn change(add: bool, l: &[String]) -> Result<(), String> {
        let send = || -> Got<u32> { unsafe {
            let (s, mut out) = (open()?, None);
            s.ExecMethod(&BSTR::from(CLASS), &BSTR::from(word(add)), WBEM_GENERIC_FLAG_TYPE(0), None, &call(&s, add, l)?, Some(&mut out), None)?;
            let mut v = VARIANT::default();
            if let Some(o) = out { let _ = o.Get(w!("ReturnValue"), 0, &mut v, None, None); }
            Ok(VariantToUInt32WithDefault(&v, 0))
        } };
        match send() { Ok(0) => Ok(()), Ok(n) => Err(text(windows::core::HRESULT(n as i32).into())), Err(e) => Err(text(e)) }
    }
    #[cfg(test)]
    pub fn form(add: bool, l: &[String]) -> Got<String> { unsafe { call(&open()?, add, l)?.GetObjectText(0) }.map(|t| String::from_utf16_lossy(&t)) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::debloat::{catalog::{CATALOG, Level, Step}, engine::{Job, News, work}, journal};
    use std::cell::{Cell, RefCell};
    thread_local! {
        /** Stands in for Windows: the protection, its list, and its log. Nothing here asks the real ones. */ pub static ON: Cell<bool> = const { Cell::new(false) };
        pub static LIST: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
        pub static BLOCKED: Cell<Option<(&'static str, u64)>> = const { Cell::new(None) };
        /** Says yes and does nothing, as Tamper Protection does */ static DEAF: Cell<bool> = const { Cell::new(false) };
    }
    pub(super) fn change(add: bool, l: &[String]) -> Result<(), String> {
        if !DEAF.get() { LIST.with_borrow_mut(|all| { let all = all.as_mut().unwrap(); all.retain(|p| !has(l, p)); if add { all.extend(l.iter().cloned()); } }); }
        Ok(())
    }
    fn list() -> Vec<String> { let mut l = LIST.with_borrow(|l| l.clone().unwrap()); l.sort(); l }
    fn begin(l: &[&str]) -> (PathBuf, Vec<String>) {
        let _ = std::fs::remove_dir_all(journal::folder());
        std::fs::create_dir_all(journal::folder()).unwrap();
        ON.set(true);
        LIST.set(Some(l.iter().map(|s| s.to_string()).collect()));
        let b = base(&Whom(None)).unwrap();
        let mut o = ours(&b);
        o.sort();
        (b, o)
    }
    fn job(make: &[&str], undo: &[&str]) -> Vec<News> {
        let l = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        let _ = std::fs::remove_file(journal::folder().join("progress.jsonl"));
        work(&Job { sign: "a".into(), sid: engine::sid(), make: l(make), undo: l(undo), ..Default::default() });
        std::fs::read_to_string(journal::folder().join("progress.jsonl")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
    fn ended(l: &[News]) -> (usize, usize, usize) { l.iter().find_map(|n| if let News::End { made, undone, failed, .. } = n { Some((*made, *undone, *failed)) } else { None }).unwrap() }
    fn end() { let _ = std::fs::remove_dir_all(journal::folder()); }
    #[test]
    fn only_our_own_programs() {
        let l = ours(Path::new(r"C:\Users\a\AppData\Local"));
        assert_eq!(l, [r"C:\Users\a\AppData\Local\Programs\Hyper Desktop\HyperDesktop.exe", r"C:\Users\a\AppData\Local\Hyper Desktop\Browser\engine\*\hBrowser.exe", r"C:\Users\a\AppData\Local\Hyper Desktop\Browser\engine\*\firefox.exe"]);
        let n = |p: &str| named(p, Path::new(r"C:\Users\a\AppData\Local"));
        assert_eq!([n(&l[0].to_uppercase()), n(r"c:\users\A\appdata\local\hyper desktop\browser\engine\153.9.0esr\hbrowser.exe"), n(&l[2].replace('*', "160.1.0esr"))], [Some("Hyper"), Some("hBrowser"), Some("hBrowser")]);
        for p in [r"C:\Program Files\Mozilla Firefox\firefox.exe", r"C:\Users\b\AppData\Local\Programs\Hyper Desktop\HyperDesktop.exe", r"C:\Users\a\AppData\Local\Hyper Desktop\Browser\engine\x\y\firefox.exe", r"C:\Users\a\AppData\Local\Hyper Desktop\Browser\engine\firefox.exe", r"C:\Users\a\AppData\Local\Hyper Desktop\Browser\engine\x\evil.exe", ""] { assert_eq!(n(p), None, "{p}"); }
    }
    /// Through the engine: the list of somebody else stays as it was, twice changes nothing more, and undo leaves nothing
    #[test]
    fn there_and_back() {
        let (b, ours) = begin(&[r"C:\Games\other.exe"]);
        let gone = b.join(OLD).to_string_lossy().to_uppercase();
        LIST.with_borrow_mut(|l| l.as_mut().unwrap().push(gone.clone()));
        let before = list();
        let n = job(&[ID], &[]);
        assert!(ended(&n) == (1, 0, 0) && n.contains(&News::Allowed { yes: true }), "{n:?}");
        let mut want = ours.clone();
        want.push(r"C:\Games\other.exe".into());
        want.sort();
        assert_eq!(list(), want);
        let r = journal::standing();
        let Was::Allowed { added, gone: g } = &r[0].was else { panic!("{r:?}") };
        assert!(r.len() == 1 && r[0].entry == ID && r[0].step == Step::Special("allowed".into()) && added.len() == 3 && *g == [gone]);
        assert_eq!((ended(&job(&[ID], &[])), journal::standing().len()), ((0, 0, 0), 1), "a second time");
        let n = job(&[], &[ID]);
        assert!(ended(&n) == (0, 1, 0) && n.contains(&News::Allowed { yes: false }) && journal::standing().is_empty(), "{n:?}");
        assert_eq!(list(), before);
        end();
    }
    /// What was allowed by hand is not ours to take away
    #[test]
    fn what_was_there_stays() {
        let (b, ours) = begin(&[]);
        LIST.set(Some(ours.clone()));
        let n = job(&[ID], &[]);
        assert!(ended(&n) == (0, 0, 0) && n.contains(&News::Allowed { yes: true }) && journal::standing().is_empty());
        LIST.with_borrow_mut(|l| l.as_mut().unwrap()[0] = b.join(OLD).to_string_lossy().to_string());
        let before = list();
        assert_eq!(ended(&job(&[ID], &[])), (1, 0, 0));
        assert_eq!(list(), ours);
        assert_eq!(ended(&job(&[], &[ID])), (0, 1, 0));
        assert_eq!(list(), before);
        // Somebody else has taken one of them away in the meantime
        job(&[ID], &[]);
        LIST.with_borrow_mut(|l| { l.as_mut().unwrap().retain(|p| !p.ends_with("firefox.exe")); });
        let n = job(&[], &[ID]);
        assert!(ended(&n) == (0, 1, 0) && n.iter().any(|n| matches!(n, News::Said { good: true, text } if text.contains("changed since"))), "{n:?}");
        assert_eq!(list(), before);
        end();
    }
    /// Tamper Protection or a company: it is said, and nothing stands in the journal
    #[test]
    fn a_no_is_told() {
        let (_, _) = begin(&[]);
        DEAF.set(true);
        let n = job(&[ID], &[]);
        assert!(ended(&n) == (0, 0, 1) && n.contains(&News::Allowed { yes: false }) && journal::standing().is_empty());
        assert!(n.iter().any(|n| matches!(n, News::Said { good: false, text } if text.contains("Tamper Protection"))), "{n:?}");
        DEAF.set(false);
        LIST.set(None);
        let n = job(&[ID], &[]);
        assert!(!n.iter().any(|n| matches!(n, News::Allowed { .. })) && journal::standing().is_empty(), "nobody knows then");
        end();
    }
    #[test]
    fn remembers_what_it_saw() {
        let me = Whom(None);
        LIST.set(None);
        assert_eq!((stand(), how(&me)), (Stand::Off, How::Missing));
        ON.set(true);
        assert_eq!((stand(), how(&me)), (Stand::No(None), How::Open));
        BLOCKED.set(Some(("hBrowser", 7)));
        assert!(stand() == Stand::No(BLOCKED.get()) && stand().says().1.starts_with("hBrowser was blocked"));
        remember(true);
        assert!(matches!(stand(), Stand::Yes(at, None) if at > 7) && how(&me) == How::Done);
        // Blocked after that. This program began before, so it is no proof yet.
        BLOCKED.set(Some(("Hyper", u64::MAX)));
        assert!(matches!(stand(), Stand::Yes(_, Some(("Hyper", _)))) && too_old());
        refused();
        assert!(seen().is_some());
        config::change(|c| c.allowed.as_mut().unwrap().at = 1);
        assert!(!too_old());
        refused();
        assert!(seen().is_none() && how(&me) == How::Open);
        // Another place of the program is another program for Windows
        remember(true);
        config::change(|c| c.allowed.as_mut().unwrap().paths[0] = r"C:\elsewhere\HyperDesktop.exe".into());
        assert!(seen().is_none());
        remember(false);
        assert!(crate::config::cfg().allowed.is_none());
    }
    /// It changes nothing about the protection, so it is not among the entries that turn some of it off
    #[test]
    fn its_entry_is_harmless() { let e = CATALOG.get(ID).unwrap(); assert!(!e.guarded() && e.danger.is_empty() && e.level == Level::Hand && e.steps == [Step::Special("allowed".into())]); }
    fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
    /// Read only: Windows knows the two calls and their list, and the log can be read. Nothing is sent.
    #[test]
    #[ignore = "asks the Defender of this PC"]
    fn windows_has_these_calls() {
        com();
        let l = [r"C:\x\a.exe".to_string(), r"C:\x\*\b.exe".into()];
        for add in [true, false] { let t = defender::form(add, &l).unwrap(); println!("{t}"); assert!(t.contains(r#"ControlledFolderAccessAllowedApplications = {"C:\\x\\a.exe", "C:\\x\\*\\b.exe"}"#), "{t}"); }
        if !engine::is_admin() { println!("{:?}", defender::allowed()); assert!(defender::allowed().is_err()); }
        let b = base(&Whom(None)).unwrap();
        for (p, at) in blocks(64) { println!("{} {:?} {p}", list::stamp_text(at), named(&p, &b)); }
    }
    /// Changes the real list and puts it back. Only by name, as administrator, with HYPER_REAL=1: `<this program> --ignored --exact debloat::allow::tests::the_real_list --nocapture`
    #[test]
    #[ignore = "changes the list of Windows Security for a moment, needs an administrator"]
    fn the_real_list() {
        if std::env::var_os("HYPER_REAL").is_none() { return; }
        com();
        let sorted = || { let mut l = defender::allowed().unwrap(); l.sort(); l };
        let before = sorted();
        println!("now: {before:#?}");
        let new = [r"C:\Hyper Desktop.Test\one.exe".to_string(), r"C:\Hyper Desktop.Test\*\two.exe".into()];
        assert!(!before.iter().any(|p| has(&new, p)));
        for _ in 0..2 { defender::change(true, &new).unwrap(); }
        let with = sorted();
        defender::change(false, &new).unwrap();
        assert!(with.len() == before.len() + 2 && new.iter().all(|p| has(&with, p)), "{with:#?}");
        assert_eq!(sorted(), before);
    }
}
