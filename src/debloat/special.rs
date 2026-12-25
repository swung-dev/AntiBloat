//! Changes that are more than a value in the registry. Each one says how it stands, notes what was there, and puts exactly that back.
use super::steps::{Back, How, Was, Whom, text};
use crate::sys::reg::{self, Raw, Root};
use std::path::{Path, PathBuf};
use windows::{Win32::{Foundation::*, Security::{Authorization::*, *}}, core::{HSTRING, PWSTR}};

pub const NAMES: &[&str] = &["hibernate", "numlock.on", "numlock.off", "pins", "pins.all", "storesearch", "edge", "onedrive"];
pub fn known(name: &str) -> bool { NAMES.contains(&name) || name.strip_prefix("feature:").or_else(|| name.strip_prefix("off:")).is_some_and(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) }
pub fn words(name: &str) -> String {
    match name {
        "hibernate" => "Hibernation file: removed".into(), "numlock.on" => "Num Lock: on, here and on the sign-in screen".into(), "numlock.off" => "Num Lock: off, here and on the sign-in screen".into(),
        "pins" => "Pinned apps of the Windows Start menu: none".into(), "pins.all" => "Pinned apps of the Windows Start menu: none, for everybody and new accounts".into(),
        "storesearch" => "The file with the Store's suggestions: closed for everybody".into(), "edge" => "Edge: uninstalled".into(), "onedrive" => "OneDrive: uninstalled".into(),
        f => match f.strip_prefix("off:") { Some(f) => format!("Part of Windows {f}: off"), None => format!("Part of Windows {}: on", f.trim_start_matches("feature:")) },
    }
}
/// It only counts after a restart, so Windows still says the old thing until then.
pub fn waits(name: &str) -> bool { part(name).is_some() }
/// An optional part of Windows, and whether it is to be on.
fn part(name: &str) -> Option<(&str, bool)> { name.strip_prefix("feature:").map(|n| (n, true)).or_else(|| name.strip_prefix("off:").map(|n| (n, false))) }

fn system(exe: &str) -> PathBuf { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(exe) }
/// Runs a program without a window and waits for it.
fn run(exe: &Path, args: &str) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let s = std::process::Command::new(exe).raw_arg(args).creation_flags(0x0800_0000).status().map_err(|e| e.to_string())?;
    Ok(s.code().unwrap_or(-1))
}
fn ended(what: &str, r: Result<i32, String>, good: &[i32]) -> Result<(), String> { match r { Ok(c) if good.contains(&c) => Ok(()), Ok(c) => Err(format!("{what} ended with {c}")), Err(e) => Err(e) } }

const POWER: &str = r"SYSTEM\CurrentControlSet\Control\Power";
fn hibernate(on: bool) -> Result<(), String> { ended("powercfg", run(&system("powercfg.exe"), if on { "/hibernate on" } else { "/hibernate off" }), &[0]) }

// ---- Num Lock: one bit of a number that has others

const NUM: &str = "InitialKeyboardIndicators";
fn keyboards(whom: &Whom) -> [(Root, String); 2] { [whom.place(true, r"Control Panel\Keyboard"), (Root::Users, r".DEFAULT\Control Panel\Keyboard".into())] }
fn lamps(v: &Option<Raw>) -> Option<u32> { v.as_ref()?.as_text()?.trim().parse().ok() }
fn with_num(v: &Option<Raw>, on: bool) -> Raw { let n = lamps(v).unwrap_or(0); Raw::text(&(if on { n | 2 } else { n & !2 }).to_string()) }

// ---- files of people

const LIST: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const PINS: &str = r"AppData\Local\Packages\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\LocalState\start2.bin";
const STORE: &str = r"AppData\Local\Packages\Microsoft.WindowsStore_8wekyb3d8bbwe\LocalState\store.db";
/// A Start menu without pinned apps, from Win11Debloat (MIT). Windows does not tell how such a file is made.
const BLANK: &[u8] = include_bytes!("../../catalog/start2.bin");
fn expanded(p: String) -> PathBuf { let d = std::env::var("SystemDrive").unwrap_or("C:".into()); p.replace("%SystemDrive%", &d).replace("%systemdrive%", &d).into() }
fn home(whom: &Whom) -> Option<PathBuf> { match &whom.0 { None => std::env::var_os("USERPROFILE").map(Into::into), Some(sid) => reg::string(Root::Machine, &format!("{LIST}\\{sid}"), "ProfileImagePath").map(expanded) } }
/// What new accounts begin with. Everybody may read there.
fn new_ones() -> Option<PathBuf> { reg::string(Root::Machine, LIST, "Default").map(expanded) }
fn homes() -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = reg::keys(Root::Machine, LIST).iter().filter(|k| k.starts_with("S-1-5-21-") || k.starts_with("S-1-12-1-")).filter_map(|k| reg::string(Root::Machine, &format!("{LIST}\\{k}"), "ProfileImagePath")).map(expanded).filter(|h| h.join(PINS).parent().is_some_and(Path::is_dir)).collect();
    l.extend(new_ones());
    l
}
/// Nobody has led a folder on the way to somewhere else. The engine may write where the owner of the folder may not.
fn straight(home: &Path, file: &str) -> bool { use std::os::windows::fs::MetadataExt; let mut p = home.to_path_buf(); Path::new(file).components().all(|c| { p.push(c); std::fs::symlink_metadata(&p).map_or(true, |m| m.file_attributes() & 0x400 == 0) }) }
fn to_hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn from_hex(s: &str) -> Option<Vec<u8>> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect() }
/// The start menu reads the file when it starts, and Windows starts it again by itself.
fn start_anew() { if !cfg!(test) { let _ = run(&system("taskkill.exe"), "/F /IM StartMenuExperienceHost.exe"); } }
fn clear(homes: &[PathBuf]) -> Result<(), String> {
    for h in homes {
        if !straight(h, PINS) { return Err("a folder of the Start menu leads somewhere else".into()); }
        let f = h.join(PINS);
        if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        std::fs::write(&f, BLANK).map_err(|e| e.to_string())?;
    }
    start_anew();
    Ok(())
}
fn put_back(list: &[(String, Option<String>)]) -> Result<(), String> {
    for (home, was) in list {
        let h = Path::new(home);
        if !straight(h, PINS) { return Err("a folder of the Start menu leads somewhere else".into()); }
        let f = h.join(PINS);
        match was {
            Some(x) => std::fs::write(&f, from_hex(x).ok_or("the journal is damaged")?).map_err(|e| e.to_string())?,
            None => { let _ = std::fs::remove_file(&f); /* and the folders that were made for it */ let mut d = f.parent(); for _ in 0..3 { let Some(p) = d else { break }; if std::fs::remove_dir(p).is_err() { break; } d = p.parent(); } }
        }
    }
    start_anew();
    Ok(())
}

// ---- who may open a file

/// Nobody may do anything with it.
const NOBODY: &str = "(D;;FA;;;WD)";
fn rights(p: &Path) -> Option<String> {
    unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        GetNamedSecurityInfoW(&HSTRING::from(p.as_os_str()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, None, None, &mut d).ok().ok()?;
        let mut s = PWSTR::null();
        let ok = ConvertSecurityDescriptorToStringSecurityDescriptorW(d, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &mut s, None);
        LocalFree(Some(HLOCAL(d.0)));
        ok.ok()?;
        let r = s.to_string().ok();
        LocalFree(Some(HLOCAL(s.0 as _)));
        r
    }
}
fn set_rights(p: &Path, sddl: &str) -> Result<(), String> {
    unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut d, None).map_err(text)?;
        // Otherwise Windows forgets that the rest came from the folder
        if sddl.contains("AI(") { let _ = SetSecurityDescriptorControl(d, SE_DACL_AUTO_INHERIT_REQ, SE_DACL_AUTO_INHERIT_REQ); }
        let r = SetFileSecurityW(&HSTRING::from(p.as_os_str()), DACL_SECURITY_INFORMATION, d).ok().map_err(text);
        LocalFree(Some(HLOCAL(d.0)));
        r
    }
}
fn close(f: &Path) -> Result<(), String> {
    if !f.exists() { std::fs::File::create(f).map_err(|e| e.to_string())?; }
    let now = rights(f).ok_or("Windows does not tell who may open the file")?;
    let at = now.find('(').unwrap_or(now.len());
    set_rights(f, &format!("{}{NOBODY}{}", &now[..at], &now[at..]))
}
fn open_again(f: &Path, was: &Option<String>) -> Result<(), String> {
    match was { Some(s) => { set_rights(f, s)?; if rights(f).as_ref() == Some(s) { Ok(()) } else { Err("Windows did not keep the old rights".into()) } }
        None => { set_rights(f, "D:(A;;FA;;;WD)")?; std::fs::remove_file(f).map_err(|e| e.to_string()) } }
}

// ---- Edge and OneDrive, with their own uninstallers

const EDGE: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge";
const EDGE_STORE: &str = "XPFFTQ037JWMHS";
fn edge_away() -> Result<(), String> {
    let line = reg::string(Root::Machine, EDGE, "UninstallString").ok_or("its uninstaller is missing")?;
    let (exe, args) = line.strip_prefix('"').and_then(|l| l.split_once('"')).ok_or("its uninstaller is missing")?;
    if !exe.to_lowercase().ends_with(r"\installer\setup.exe") { return Err("its uninstaller is another one than expected".into()); }
    // It only goes where both of these are there, as in Win11Debloat. They are taken away again
    const DEV: &str = r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev";
    let had = reg::read(Root::Machine, DEV, "AllowUninstall");
    let top = if had.is_none() { reg::write(Root::Machine, DEV, "AllowUninstall", &Raw::text("")).map_err(text)? } else { None };
    let stub = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join(r"SystemApps\Microsoft.MicrosoftEdge_8wekyb3d8bbwe");
    let (folder, file) = (!stub.exists(), stub.join("MicrosoftEdge.exe"));
    let made = !file.exists() && std::fs::create_dir_all(&stub).and_then(|_| std::fs::File::create(&file)).is_ok();
    let r = ended("the uninstaller", run(Path::new(exe), &format!("{} --force-uninstall", args.trim())), &[0, 19, 29]);
    if made { let _ = std::fs::remove_file(&file); if folder { let _ = std::fs::remove_dir(&stub); } }
    if had.is_none() { let _ = reg::remove(Root::Machine, DEV, "AllowUninstall"); if let Some(t) = top { reg::remove_empty(Root::Machine, DEV, &t); } }
    r?;
    if reg::exists(Root::Machine, EDGE) { Err("Windows kept it".into()) } else { Ok(()) }
}
const ONEDRIVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe";
/// Always the copy in the folder of Windows. The one that is noted for the user could have been put there by anybody.
fn onedrive(args: &str) -> Result<i32, String> { let e = [system("OneDriveSetup.exe"), system(r"..\SysWOW64\OneDriveSetup.exe")].into_iter().find(|p| p.exists()).ok_or("OneDrive's setup is missing in Windows")?; run(&e, args) }

const PARTS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\Notifications\OptionalFeatures";
fn feature(name: &str, on: bool) -> Result<(), String> { ended("dism", run(&system("dism.exe"), &if on { format!("/Online /Enable-Feature /FeatureName:{name} /All /NoRestart /Quiet") } else { format!("/Online /Disable-Feature /FeatureName:{name} /NoRestart /Quiet") }), &[0, 3010]) }

pub fn how(name: &str, whom: &Whom) -> How {
    let done = |b: bool| if b { How::Done } else { How::Open };
    let there = |b: bool| if b { How::Open } else { How::Missing };
    match name {
        "hibernate" => done(reg::dword(Root::Machine, POWER, "HibernateEnabled") == Some(0)),
        "numlock.on" | "numlock.off" => done(keyboards(whom).iter().all(|(r, p)| lamps(&reg::read(*r, p, NUM)).is_some_and(|n| (n & 2 != 0) == (name == "numlock.on")))),
        // New accounts stand for everybody: what others have cannot be seen without rights
        "pins" | "pins.all" => match if name == "pins" { home(whom).filter(|h| h.join(PINS).parent().is_some_and(Path::is_dir)) } else { new_ones() } { None => How::Missing, Some(h) => done(std::fs::read(h.join(PINS)).is_ok_and(|b| b == BLANK)) },
        "storesearch" => match home(whom).map(|h| h.join(STORE)).filter(|f| f.parent().is_some_and(Path::is_dir)) { None => How::Missing, Some(f) => done(rights(&f).is_some_and(|r| r.contains(NOBODY))) },
        "edge" => there(reg::exists(Root::Machine, EDGE)),
        "onedrive" => { let (r, p) = whom.place(true, ONEDRIVE); there(reg::exists(r, &p)) }
        f => match part(f).and_then(|(f, on)| Some((reg::dword(Root::Machine, &format!("{PARTS}\\{f}"), "Selection")?, on))) { None => How::Missing, Some((n, on)) => done((n != 0) == on) },
    }
}
pub fn was(name: &str, whom: &Whom) -> Option<Was> {
    let file = |h: PathBuf| { let b = std::fs::read(h.join(PINS)); (h.to_string_lossy().to_string(), b.ok().map(|b| to_hex(&b))) };
    Some(match name {
        "hibernate" => Was::Special { on: how(name, whom) == How::Open },
        "numlock.on" | "numlock.off" => Was::Values { list: keyboards(whom).iter().map(|(r, p)| reg::read(*r, p, NUM)).collect() },
        "pins" => { let h = home(whom)?; if !straight(&h, PINS) { return None; } Was::Files { list: vec![file(h)] } }
        "pins.all" => Was::Files { list: homes().into_iter().filter(|h| straight(h, PINS)).map(file).collect() },
        "storesearch" => { let f = home(whom)?.join(STORE); Was::Rights { sddl: if f.exists() { Some(rights(&f)?) } else { None } } }
        // For a part of Windows whether it was on, for the others whether there was something to take away
        _ => Was::Special { on: match part(name) { Some((_, on)) => (how(name, whom) == How::Done) == on, None => how(name, whom) == How::Open } },
    })
}
pub fn make(name: &str, whom: &Whom, was: &Was) -> Result<(), String> {
    match (name, was) {
        ("hibernate", _) => hibernate(false)?,
        ("numlock.on" | "numlock.off", Was::Values { list }) => for ((r, p), v) in keyboards(whom).iter().zip(list) { reg::write(*r, p, NUM, &with_num(v, name == "numlock.on")).map_err(text)?; },
        ("pins" | "pins.all", Was::Files { list }) => clear(&list.iter().map(|l| l.0.clone().into()).collect::<Vec<_>>())?,
        ("storesearch", _) => { let h = home(whom).ok_or("no folder")?; if !straight(&h, STORE) { return Err("a folder of the Store leads somewhere else".into()); } close(&h.join(STORE))? }
        ("edge", _) => return edge_away(),
        ("onedrive", _) => {
            if whom.0.is_some() { return Err("only works for an account that is an administrator itself".into()); }
            ended("the uninstaller", onedrive("/uninstall"), &[0])?;
            // It goes on after it has ended
            for _ in 0..60 { if how(name, whom) == How::Missing { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(500)); }
            return Err("OneDrive is still there".into());
        }
        (f, _) => match part(f) { Some((f, on)) => return feature(f, on), None => return Err("does not fit".into()) },
    }
    if how(name, whom) == How::Done { Ok(()) } else { Err("Windows did not keep the change".into()) }
}
pub fn undo(name: &str, whom: &Whom, was: &Was) -> Result<Back, String> {
    if ["edge", "onedrive"].contains(&name) {
        if how(name, whom) == How::Open { return Ok(Back::Changed); } // somebody has installed it again
        if name == "onedrive" && whom.0.is_none() && onedrive("/silent").is_ok_and(|c| c == 0) { return Ok(Back::Done); }
        return Ok(Back::Store(if name == "edge" { EDGE_STORE } else { "Microsoft.OneDriveSync_8wekyb3d8bbwe" }.into()));
    }
    if how(name, whom) == How::Open && !waits(name) { return Ok(Back::Changed); }
    match (name, was) {
        ("hibernate", Was::Special { on }) => if *on { hibernate(true)? },
        ("numlock.on" | "numlock.off", Was::Values { list }) => for ((r, p), v) in keyboards(whom).iter().zip(list) { match v { Some(v) => { reg::write(*r, p, NUM, v).map_err(text)?; } None => reg::remove(*r, p, NUM).map_err(text)? } },
        ("pins" | "pins.all", Was::Files { list }) => put_back(list)?,
        ("storesearch", Was::Rights { sddl }) => { let h = home(whom).ok_or("no folder")?; if !straight(&h, STORE) { return Err("a folder of the Store leads somewhere else".into()); } open_again(&h.join(STORE), sddl)? }
        (f, Was::Special { on }) if waits(f) => if let Some((f, now)) = part(f) && now != *on { feature(f, *on)? },
        _ => return Err("does not fit".into()),
    }
    Ok(Back::Done)
}
/// The Store cannot be opened to fetch the Store. Windows has a way of its own for that.
pub fn store_back() -> bool { run(&system("wsreset.exe"), "-i").is_ok() }

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("antibloat-special-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn num_lock_is_one_bit() {
        let t = |s: &str| Some(Raw::text(s));
        for (v, on, want) in [(t("2147483648"), true, "2147483650"), (t("2147483650"), false, "2147483648"), (t("0"), true, "2"), (t("2"), true, "2"), (None, true, "2"), (t("odd"), false, "0")] { assert_eq!(with_num(&v, on).as_text().as_deref(), Some(want)); }
    }
    #[test]
    fn pins_go_and_come_back() {
        let (a, b) = (folder("a"), folder("b"));
        let f = a.join(PINS);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let old: Vec<u8> = (0..30_000u32).map(|i| (i * 7) as u8).collect();
        std::fs::write(&f, &old).unwrap();
        let list: Vec<_> = [&a, &b].map(|h| (h.to_string_lossy().to_string(), std::fs::read(h.join(PINS)).ok().map(|b| to_hex(&b)))).to_vec();
        clear(&[a.clone(), b.clone()]).unwrap();
        assert!([&a, &b].iter().all(|h| std::fs::read(h.join(PINS)).unwrap() == BLANK));
        put_back(&list).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), old);
        assert!(!b.join(r"AppData\Local\Packages").exists(), "nothing stays of what was made");
        // Somebody leads the folder to another place: nothing is written there
        let c = folder("c");
        std::fs::create_dir_all(c.join(r"AppData\Local")).unwrap();
        assert!(std::process::Command::new("cmd").args(["/d", "/c", "mklink", "/J"]).arg(c.join(r"AppData\Local\Packages")).arg(a.join(r"AppData\Local\Packages")).output().unwrap().status.success());
        assert!(!straight(&c, PINS) && clear(std::slice::from_ref(&c)).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), old);
        std::fs::remove_dir(c.join(r"AppData\Local\Packages")).unwrap();
        for d in [a, b, c] { std::fs::remove_dir_all(d).unwrap(); }
    }
    #[test]
    fn a_file_is_closed_and_opened_again() {
        let d = folder("rights");
        let f = d.join("store.db");
        std::fs::write(&f, "x").unwrap();
        let old = rights(&f).unwrap();
        close(&f).unwrap();
        assert!(std::fs::read(&f).is_err() && rights(&f).unwrap().contains(NOBODY));
        open_again(&f, &Some(old.clone())).unwrap();
        assert_eq!((std::fs::read(&f).unwrap(), rights(&f).unwrap()), (b"x".to_vec(), old));
        // One that was not there goes again
        let g = d.join("new.db");
        close(&g).unwrap();
        assert!(std::fs::read(&g).is_err());
        open_again(&g, &None).unwrap();
        assert!(!g.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn only_known_names() { assert!(known("pins") && known("feature:Containers-DisposableClientVM") && known("off:SMB1Protocol") && part("off:X") == Some(("X", false)) && part("pins").is_none() && !known("feature:x /y") && !known("feature:") && !known("cmd")); }
}
