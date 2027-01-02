//! Journal of changes and previous values. Every line is on the disk before the change is made.
use super::{catalog::Step, engine, steps::Was};
use serde::{Deserialize, Serialize};
use std::{fs::{File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, os::windows::fs::OpenOptionsExt, path::PathBuf, time::{Duration, Instant}};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Record { pub n: u32, pub run: String, pub entry: String, pub step: Step, pub was: Was }
#[derive(Serialize, Deserialize)]
struct Noted { #[serde(flatten)] record: Record, /** Whose settings these are. Empty: from a version that only thought of one account */ #[serde(default)] sid: String }
#[derive(Serialize, Deserialize)]
enum Line { Made(Noted), /** Topmost registry key that was created */ Key { n: u32, top: String }, /** An earlier change of ours to the same place is over, so this is what was there before */ First { n: u32, was: Was }, Failed { n: u32 }, Undone { n: u32, /** The account it was undone for */ #[serde(default)] by: String }, /** Undone, but an app of it has to come from the Store first */ Wanted { n: u32 } }

/// The list began while this was AntiBloat. It stays where it is then: only an administrator can move it, and it is what puts Windows back.
/// Anybody can make an empty folder with the new name, so that one only counts if it belongs to an administrator.
pub fn old() -> bool { static OLD: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| !cfg!(test) && crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_ProgramData).is_some_and(|d| d.join("AntiBloat").join("journal.jsonl").exists() && !engine::trusted(&d.join("Hyper Desktop")))); *OLD }
pub fn folder() -> PathBuf {
    if cfg!(test) { return std::env::temp_dir().join(format!("Hyper.Test.{}.{:?}", std::process::id(), std::thread::current().id()).replace('(', "").replace(')', "")); }
    // Asked from Windows: a user can set the variable to a folder of their own, and the engine trusts what is in here
    crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_ProgramData).unwrap_or("C:\\ProgramData".into()).join(if old() { "AntiBloat" } else { "Hyper Desktop" })
}
fn file() -> PathBuf { folder().join("journal.jsonl") }
/// One damaged byte must not hide all the other lines
fn lines() -> std::io::Result<Vec<Line>> {
    let b = match std::fs::read(file()) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![], r => r? };
    Ok(String::from_utf8_lossy(&b).lines().filter_map(|x| serde_json::from_str(x.trim_matches('\0')).ok()).collect())
}

/// Changes that are still in effect for the whole PC and for this account, oldest first. Leaves out lines that a power cut has damaged.
pub fn of(sid: &str) -> Vec<Record> {
    let (mut l, mut wanted): (Vec<Noted>, Vec<u32>) = (vec![], vec![]);
    for x in lines().unwrap_or_default() {
        match x {
            Line::Made(r) => l.push(r),
            Line::Key { n, top } => if let Some(Record { was: Was::Reg { made, .. }, .. }) = l.iter_mut().map(|r| &mut r.record).find(|r| r.n == n) { *made = Some(top); },
            Line::First { n, was } => if let Some(r) = l.iter_mut().map(|r| &mut r.record).find(|r| r.n == n) { r.was = was; },
            Line::Failed { n } => l.retain(|r| r.record.n != n),
            // One without an account can be the setting of anybody here, so it stands for the others until they have undone it as well
            Line::Undone { n, by } => l.retain(|r| r.record.n != n || r.sid.is_empty() && r.record.step.personal() && !by.is_empty() && by != sid),
            Line::Wanted { n } => wanted.push(n),
        }
    }
    // It stands until the app is here again. Then it is over, whoever has installed it.
    if l.iter().any(|r| wanted.contains(&r.record.n)) { l.retain(|r| !wanted.contains(&r.record.n) || !here_again(&r.record)); }
    l.into_iter().filter(|r| r.sid.is_empty() || r.sid == sid || !r.record.step.personal()).map(|r| r.record).collect()
}
fn here_again(r: &Record) -> bool { match (&r.step, &r.was) { (Step::App(_), Was::App { list }) => { let all = super::packages::of(""); list.iter().all(|f| all.iter().any(|a| a.family == f.family)) } (Step::Special(n), _) => super::special::how(n, &super::steps::Whom(None)) == super::steps::How::Open, _ => true } }
/// The same for the account that this program runs under
pub fn standing() -> Vec<Record> { of(&engine::sid()) }

fn append(l: &Line) -> std::io::Result<()> {
    let mut f = OpenOptions::new().create(true).read(true).append(true).open(file())?;
    // A line that was cut off by a power failure would swallow this one
    let mut last = *b"\n";
    if f.metadata()?.len() > 0 { f.seek(SeekFrom::End(-1))?; f.read_exact(&mut last)?; }
    f.write_all((if last == *b"\n" { "" } else { "\n" }.to_string() + &serde_json::to_string(l)? + "\n").as_bytes())?;
    f.sync_data()
}
/// Never one that was there before, also if its own line is lost
fn next() -> std::io::Result<u32> { Ok(lines()?.iter().map(|x| match x { Line::Made(r) => r.record.n, Line::Key { n, .. } | Line::First { n, .. } | Line::Failed { n } | Line::Undone { n, .. } | Line::Wanted { n } => *n }).max().unwrap_or(0) + 1) }

/// `sid`: whose settings are changed
pub fn note(run: &str, entry: &str, step: &Step, was: &Was, sid: &str) -> std::io::Result<u32> { let n = next()?; append(&Line::Made(Noted { record: Record { n, run: run.into(), entry: entry.into(), step: step.clone(), was: was.clone() }, sid: sid.into() }))?; Ok(n) }
pub fn key(n: u32, top: String) { let _ = append(&Line::Key { n, top }); }
pub fn failed(n: u32) { let _ = append(&Line::Failed { n }); }
pub fn first(n: u32, was: &Was) -> std::io::Result<()> { append(&Line::First { n, was: was.clone() }) }
/// `by`: for which account
pub fn undone(n: u32, by: &str) { let _ = append(&Line::Undone { n, by: by.into() }); }
pub fn wanted(n: u32) { let _ = append(&Line::Wanted { n }); }

/// Two runs at once would read the same state and write over each other. Whoever holds this is alone, also after a crash of the other one.
pub fn alone(wait: Duration) -> Option<File> {
    let t = Instant::now();
    loop {
        match OpenOptions::new().create(true).write(true).truncate(false).share_mode(0).open(folder().join("lock")) {
            Ok(f) => return Some(f),
            Err(_) if t.elapsed() < wait => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::reg::Raw;
    fn reg(user: bool, name: &str) -> Step { Step::Reg { user, path: r"Software\Hyper Desktop.Test\journal".into(), name: name.into(), to: Some(Raw::dword(1)) } }
    fn begin() { let _ = std::fs::remove_dir_all(folder()); std::fs::create_dir_all(folder()).unwrap(); }
    fn end() { std::fs::remove_dir_all(folder()).unwrap(); }
    fn names(sid: &str) -> Vec<String> { of(sid).into_iter().map(|r| r.entry).collect() }
    const WAS: Was = Was::Reg { value: None, made: None };
    /// The power goes while a line is written: that line is lost, and nothing else
    #[test]
    fn a_line_that_was_cut_off_costs_only_itself() {
        begin();
        note("r", "one", &reg(false, "a"), &WAS, "").unwrap();
        for rest in [&b"{\"Made\":{\"n\":9,"[..], b"\0\0\0\0", b"{\"Undone\":{\"n\"\xFF\xFE"] {
            OpenOptions::new().append(true).open(file()).unwrap().write_all(rest).unwrap();
            let before = standing().len();
            let n = note("r", "more", &reg(false, "b"), &WAS, "").unwrap();
            assert_eq!(standing().len(), before + 1, "{rest:?}");
            assert_eq!(standing().last().unwrap().n, n);
        }
        assert_eq!(standing()[0].entry, "one");
        // A number is never given twice, also when the line it belongs to is lost
        append(&Line::Undone { n: 50, by: String::new() }).unwrap();
        assert_eq!(note("r", "last", &reg(false, "c"), &WAS, "").unwrap(), 51);
        // Not readable is not the same as empty
        let held = OpenOptions::new().read(true).share_mode(0).open(file()).unwrap();
        assert!(note("r", "lost", &reg(false, "d"), &WAS, "").is_err());
        drop(held);
        end();
    }
    /// What one account has changed for itself does not concern another one. What is for the whole PC does.
    #[test]
    fn every_account_has_its_own() {
        begin();
        note("r", "a.own", &reg(true, "x"), &WAS, "S-1-5-21-1").unwrap();
        note("r", "a.pc", &reg(false, "x"), &WAS, "S-1-5-21-1").unwrap();
        note("r", "b.own", &reg(true, "x"), &WAS, "S-1-5-21-2").unwrap();
        // As older versions wrote it
        OpenOptions::new().append(true).open(file()).unwrap().write_all(b"{\"Made\":{\"n\":7,\"run\":\"r\",\"entry\":\"old\",\"step\":{\"Task\":\"\\\\x\"},\"was\":{\"Task\":{\"on\":true}}}}\n").unwrap();
        assert_eq!((names("S-1-5-21-1"), names("S-1-5-21-2")), (vec!["a.own".to_string(), "a.pc".into(), "old".into()], vec!["a.pc".to_string(), "b.own".into(), "old".into()]));
        // The older version did not say whose setting this is. When one account takes it back, the other one still can.
        OpenOptions::new().append(true).open(file()).unwrap().write_all(b"{\"Made\":{\"n\":8,\"run\":\"r\",\"entry\":\"whose\",\"step\":{\"Reg\":{\"user\":true,\"path\":\"x\",\"name\":\"x\",\"to\":null}},\"was\":{\"Reg\":{\"value\":null,\"made\":null}}}}\n").unwrap();
        for n in [7, 8] { undone(n, "S-1-5-21-2"); }
        assert_eq!((names("S-1-5-21-1"), names("S-1-5-21-2")), (vec!["a.own".to_string(), "a.pc".into(), "whose".into()], vec!["a.pc".to_string(), "b.own".into()]));
        undone(8, "S-1-5-21-1");
        assert_eq!(names("S-1-5-21-1"), ["a.own", "a.pc"]);
        end();
    }
    /// An app that only the Store can bring back stays in the list until it is here
    #[test]
    fn an_app_is_wanted_until_it_is_here() {
        begin();
        let f = |family: &str| Was::App { list: vec![crate::debloat::packages::Found { full: "x".into(), family: family.into(), name: "x".into(), new: false }] };
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let here = crate::debloat::packages::of("").first().map(|p| p.family.clone()).unwrap();
        for family in ["No.Such_app", &here] { let n = note("r", family, &Step::App("x".into()), &f(family), "").unwrap(); wanted(n); }
        assert_eq!(names(""), ["No.Such_app"]);
        end();
    }
    #[test]
    fn only_one_at_a_time() {
        begin();
        let a = alone(Duration::ZERO).unwrap();
        assert!(alone(Duration::from_millis(250)).is_none());
        drop(a);
        assert!(alone(Duration::ZERO).is_some());
        end();
    }
}
