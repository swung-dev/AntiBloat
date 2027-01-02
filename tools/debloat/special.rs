//! Changes that need code. Each one reports its state, records the old one and restores it.
use super::{allow, browsers, keep, reach, steps::{Back, DAMAGED, FOREIGN, How, Was, Whom, text}};
use crate::sys::reg::{self, Raw, Root};
use std::path::{Path, PathBuf};

pub const NAMES: &[&str] = &["hibernate", "numlock.on", "numlock.off", "keys.sticky", "keys.help", "motion", "pins", "edge", "onedrive", "keep", "windowed", "dns.edge", "dns.chrome", "dns.firefox", "allowed"];
pub fn known(name: &str) -> bool { NAMES.contains(&name) || name.strip_prefix("feature:").or_else(|| name.strip_prefix("off:")).is_some_and(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) }
/// "pins.all" and "storesearch" are from earlier versions and can only be undone
pub fn words(name: &str) -> String {
    match name {
        "hibernate" => "Hibernation file: removed".into(), "numlock.on" => "Num Lock: on, here and on the sign-in screen".into(), "numlock.off" => "Num Lock: off, here and on the sign-in screen".into(),
        "keys.sticky" => "Sticky Keys: pressing Shift five times does nothing".into(), "keys.help" => "Filter Keys, Toggle Keys, Mouse Keys, High Contrast: their shortcuts do nothing".into(), "motion" => "Effects of Windows: menus, lists and windows without movement".into(),
        "pins" => "Pinned apps of the Windows Start menu: none".into(), "pins.all" => "Pinned apps of the Windows Start menu: none, for everybody and new accounts".into(),
        "storesearch" => "The file with the Store's suggestions: closed for everybody".into(), "edge" => "Edge: uninstalled".into(), "onedrive" => "OneDrive: uninstalled".into(), "keep" => "Task Hyper Keep: a check after signing in".into(), "windowed" => "Optimizations for windowed games: on, the other settings beside it stay".into(),
        "dns.edge" | "dns.chrome" | "dns.firefox" => "Policy for secure DNS: the mode and the server you have now".into(),
        "allowed" => "List of allowed programs of Windows Security: Hyper-Suite and hBrowser on it".into(),
        f => match f.strip_prefix("off:") { Some(f) => format!("Part of Windows {f}: off"), None => format!("Part of Windows {}: on", f.trim_start_matches("feature:")) },
    }
}
/// Takes effect after a restart, until then Windows reports the old state
pub fn waits(name: &str) -> bool { part(name).is_some() }
/// Optional feature and its target state
pub(super) fn part(name: &str) -> Option<(&str, bool)> { name.strip_prefix("feature:").map(|n| (n, true)).or_else(|| name.strip_prefix("off:").map(|n| (n, false))) }

/// Belongs to one account
pub fn personal(name: &str) -> bool { name.starts_with("numlock.") || !bits(name).is_empty() || ["pins", "storesearch", "onedrive", "windowed", "allowed"].contains(&name) }

/// Hidden, waits for the exit
pub(super) fn run(exe: &Path, args: &str) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let s = std::process::Command::new(exe).raw_arg(args).creation_flags(0x0800_0000).status().map_err(|e| e.to_string())?;
    Ok(s.code().unwrap_or(-1))
}
fn ended(what: &str, r: Result<i32, String>, good: &[i32]) -> Result<(), String> { match r { Ok(c) if good.contains(&c) => Ok(()), Ok(c) => Err(format!("{what} stopped with error {c}")), Err(e) => Err(e) } }

const POWER: &str = r"SYSTEM\CurrentControlSet\Control\Power";
fn hibernate(on: bool) -> Result<(), String> { ended("the tool of Windows for this (powercfg)", run(&crate::sys::system("powercfg.exe"), if on { "/hibernate on" } else { "/hibernate off" }), &[0]) }


const NUM: &str = "InitialKeyboardIndicators";
fn keyboards(whom: &Whom) -> [(Root, String); 2] { [whom.place(true, r"Control Panel\Keyboard"), (Root::Users, r".DEFAULT\Control Panel\Keyboard".into())] }
fn lamps(v: &Option<Raw>) -> Option<u32> { v.as_ref()?.as_text()?.trim().parse().ok() }
fn with_num(v: &Option<Raw>, on: bool) -> Raw { let n = lamps(v).unwrap_or(0); Raw::text(&(if on { n | 2 } else { n & !2 }).to_string()) }


/// A few bits of a value, whose others belong to other settings. `bytes`: binary, otherwise a number as text. `usual`: what Windows ships, for when the value is missing
struct Bits { path: &'static str, name: &'static str, bytes: bool, usual: &'static [u8], /** The ones that go */ off: &'static [u8] }
const fn key(path: &'static str, usual: &'static [u8]) -> Bits { Bits { path, name: "Flags", bytes: false, usual, off: &[4] } }
/// The shortcut is bit 4 in all of them (SKF_HOTKEYACTIVE and so on in winuser.h). Whether the help itself is on is bit 1, and that stays.
const STICKY: [Bits; 1] = [key(r"Control Panel\Accessibility\StickyKeys", &[254, 1])];
const HELP: [Bits; 4] = [key(r"Control Panel\Accessibility\Keyboard Response", &[126, 0]), key(r"Control Panel\Accessibility\ToggleKeys", &[62, 0]), key(r"Control Panel\Accessibility\MouseKeys", &[62, 0]), key(r"Control Panel\Accessibility\HighContrast", &[126, 0])];
/// Menus, boxes and lists that move, the selection that fades, notes that slide in, and movement inside of windows. Shadows and all others stay.
const MOTION: [Bits; 1] = [Bits { path: r"Control Panel\Desktop", name: "UserPreferencesMask", bytes: true, usual: &[0x9E, 0x1E, 0x07, 0x80, 0x12, 0, 0, 0], off: &[0x0E, 0x0C, 0, 0, 0x02] }];
fn bits(name: &str) -> &'static [Bits] { match name { "keys.sticky" => &STICKY, "keys.help" => &HELP, "motion" => &MOTION, _ => &[] } }
impl Bits {
    fn of(&self, v: &Option<Raw>) -> Vec<u8> { let l = match v { Some(v) if self.bytes => (v.kind == 3).then(|| v.data.clone()), v => lamps(v).map(|n| n.to_le_bytes().to_vec()) }; l.filter(|l| l.len() >= self.off.len()).unwrap_or(self.usual.to_vec()) }
    fn raw(&self, l: &[u8]) -> Raw { if self.bytes { Raw { kind: 3, data: l.to_vec() } } else { let mut n = [0; 4]; for (a, b) in n.iter_mut().zip(l) { *a = *b; } Raw::text(&u32::from_le_bytes(n).to_string()) } }
    /// `v` with our bits taken from `from`, or switched off
    fn with(&self, v: &Option<Raw>, from: Option<&Option<Raw>>) -> Raw { let (mut l, from) = (self.of(v), from.map(|f| self.of(f))); for (n, m) in self.off.iter().enumerate() { l[n] = l[n] & !m | from.as_ref().map_or(0, |f| f[n] & m); } self.raw(&l) }
    fn is_off(&self, v: &Option<Raw>) -> bool { v.is_some() && self.of(v).iter().zip(self.off).all(|(a, m)| a & m == 0) }
    fn now(&self, whom: &Whom) -> (Root, String, Option<Raw>) { let (r, p) = whom.place(true, self.path); let v = reg::read(r, &p, self.name); (r, p, v) }
}


/// Several settings of graphics in one text: "VRROptimizeEnable=1;SwapEffectUpgradeEnable=1;"
const GRAPHICS: (&str, &str) = (r"Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
const NEWER: &str = "SwapEffectUpgradeEnable";
fn part_of<'a>(all: &'a str, name: &str) -> Option<&'a str> { all.split(';').find_map(|p| p.trim().split_once('=').filter(|p| p.0.eq_ignore_ascii_case(name)).map(|p| p.1)) }
/// The same text with one of its settings changed. `None`: without it
fn with_part(all: &str, name: &str, to: Option<&str>) -> String {
    let mut l: Vec<String> = all.split(';').map(str::trim).filter(|p| !p.is_empty() && !p.split_once('=').is_some_and(|p| p.0.eq_ignore_ascii_case(name))).map(String::from).collect();
    if let Some(v) = to { l.push(format!("{name}={v}")); }
    l.iter().map(|p| format!("{p};")).collect()
}
fn graphics(whom: &Whom) -> (Root, String, Option<Raw>) { let (r, p) = whom.place(true, GRAPHICS.0); let v = reg::read(r, &p, GRAPHICS.1); (r, p, v) }
fn as_words(v: &Option<Raw>) -> String { v.as_ref().and_then(Raw::as_text).unwrap_or_default() }


const LIST: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const PINS: &str = r"AppData\Local\Packages\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\LocalState\start2.bin";
const STORE: &str = r"AppData\Local\Packages\Microsoft.WindowsStore_8wekyb3d8bbwe\LocalState\store.db";
/// Start menu layout without pins, from Win11Debloat (MIT)
const BLANK: &[u8] = include_bytes!("start2.bin");
fn expanded(p: String) -> PathBuf { let d = reach::drive().to_string_lossy().trim_end_matches('\\').to_string(); p.replace("%SystemDrive%", &d).replace("%systemdrive%", &d).into() }
/// From the list of Windows, which only an administrator can change
pub(super) fn home(whom: &Whom) -> Option<PathBuf> { reg::string(Root::Machine, &format!("{LIST}\\{}", whom.sid()), "ProfileImagePath").map(expanded) }
/// Default profile, readable for everyone
fn new_ones() -> Option<PathBuf> { reg::string(Root::Machine, LIST, "Default").map(expanded) }
fn homes() -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = reg::keys(Root::Machine, LIST).iter().filter(|k| k.starts_with("S-1-5-21-") || k.starts_with("S-1-12-1-")).filter_map(|k| reg::string(Root::Machine, &format!("{LIST}\\{k}"), "ProfileImagePath")).map(expanded).filter(|h| h.join(PINS).parent().is_some_and(Path::is_dir)).collect();
    l.extend(new_ones());
    l
}
fn to_hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn from_hex(s: &str) -> Option<Vec<u8>> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect() }
/// StartMenuExperienceHost rereads the file when it restarts
fn start_anew() { if !cfg!(test) { let _ = run(&crate::sys::system("taskkill.exe"), "/F /IM StartMenuExperienceHost.exe"); } }
/// More than any layout of the Start menu takes
const MOST: u64 = 4 << 20;
fn clear(homes: &[PathBuf]) -> Result<(), String> {
    for h in homes {
        // Only new accounts have no such folder yet, and that place belongs to the administrators
        if let Some(d) = h.join(PINS).parent().filter(|d| !d.is_dir()) { if !cfg!(test) && new_ones().as_ref() != Some(h) { return Err("the folder of the Start menu is missing".into()); } std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        reach::write(h, PINS, BLANK)?;
    }
    start_anew();
    Ok(())
}
/// Says whether somebody has pinned something new since. That stays as it is.
fn put_back(list: &[(String, Option<String>)]) -> Result<Back, String> {
    let mut all = Back::Done;
    for (home, was) in list {
        let h = Path::new(home);
        if reach::read(h, PINS, MOST)?.as_deref() != Some(BLANK) { all = Back::Changed; continue; }
        match was {
            Some(x) => reach::write(h, PINS, &from_hex(x).ok_or(DAMAGED)?)?,
            None => { reach::remove(h, PINS)?; /* and the folders created for it */ if let Some(r) = reach::real(h) { let f = r.join(PINS); let mut d = f.parent(); for _ in 0..3 { let Some(p) = d.filter(|p| reach::delete(p)) else { break }; d = p.parent(); } } }
        }
    }
    start_anew();
    Ok(all)
}


const NOBODY: &str = "(D;;FA;;;WD)";
#[cfg(test)]
fn close(home: &Path, rest: &str) -> Result<(), String> { reach::change_rights(home, rest, |now| { let at = now.find('(').unwrap_or(now.len()); format!("{}{NOBODY}{}", &now[..at], &now[at..]) }).map(|_| ()) }
fn open_again(home: &Path, rest: &str, was: &Option<String>) -> Result<(), String> {
    let Some(s) = was else { return reach::remove(home, rest) };
    // Closed by somebody else than its owner: it cannot be opened again, and the Store makes a new one when it is missing
    if reach::change_rights(home, rest, |_| s.clone()).is_err() { return reach::remove(home, rest); }
    if reach::rights(&home.join(rest)).as_ref() == Some(s) { Ok(()) } else { Err("Windows did not keep the old rights".into()) }
}


const EDGE: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge";
const EDGE_STORE: &str = "XPFFTQ037JWMHS";
fn edge_away() -> Result<(), String> {
    let line = reg::string(Root::Machine, EDGE, "UninstallString").ok_or("its uninstaller is missing")?;
    let (exe, args) = line.strip_prefix('"').and_then(|l| l.split_once('"')).ok_or("its uninstaller is missing")?;
    if !exe.to_lowercase().ends_with(r"\installer\setup.exe") { return Err("its uninstaller is another one than expected".into()); }
    // Edge's uninstaller only works if both exist, see Win11Debloat. They are removed afterwards.
    const DEV: &str = r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdateDev";
    let had = reg::read(Root::Machine, DEV, "AllowUninstall");
    let top = if had.is_none() { reg::write(Root::Machine, DEV, "AllowUninstall", &Raw::text("")).map_err(text)? } else { None };
    let stub = reach::windows().join(r"SystemApps\Microsoft.MicrosoftEdge_8wekyb3d8bbwe");
    let (folder, file) = (!stub.exists(), stub.join("MicrosoftEdge.exe"));
    let made = !file.exists() && std::fs::create_dir_all(&stub).and_then(|_| std::fs::File::create(&file)).is_ok();
    let r = ended("its own uninstaller", run(Path::new(exe), &format!("{} --force-uninstall", args.trim())), &[0, 19, 29]);
    if made { let _ = std::fs::remove_file(&file); if folder { let _ = std::fs::remove_dir(&stub); } }
    if had.is_none() { let _ = reg::remove(Root::Machine, DEV, "AllowUninstall"); if let Some(t) = top { reg::remove_empty(Root::Machine, DEV, &t); } }
    r?;
    if reg::exists(Root::Machine, EDGE) { Err("Windows kept it".into()) } else { Ok(()) }
}
const ONEDRIVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe";
/// Always the copy in System32. The per-user path could have been changed by anyone.
fn onedrive(args: &str) -> Result<i32, String> { let e = [crate::sys::system("OneDriveSetup.exe"), reach::windows().join(r"SysWOW64\OneDriveSetup.exe")].into_iter().find(|p| p.exists()).ok_or("OneDrive's setup is missing in Windows")?; run(&e, args) }

/// Windows keeps the state of a part in the registry once somebody has switched it. Parts that are on from the start are not there, so WMI is asked for those.
fn part_on(f: &str) -> Option<bool> { match reg::dword(Root::Machine, &format!("{PARTS}\\{f}"), "Selection") { Some(n) => Some(n != 0), None => all_parts(false)?.get(f).copied() } }
/// Takes about two seconds, so a window does not wait for it: the answer is there the next time it asks. `wait`: for the part with administrator rights
pub fn all_parts(wait: bool) -> Option<&'static std::collections::HashMap<String, bool>> {
    use std::sync::{Once, OnceLock};
    static KNOWN: OnceLock<std::collections::HashMap<String, bool>> = OnceLock::new();
    static ASKED: Once = Once::new();
    if crate::DRY { return None; }
    if wait { return Some(KNOWN.get_or_init(ask_parts)); }
    ASKED.call_once(|| { std::thread::spawn(|| { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } KNOWN.get_or_init(kept_parts); }); });
    KNOWN.get()
}
/// What Windows ships stays the same until an update, and what somebody switches is in the registry. So it is asked once for each version of Windows.
fn kept_parts() -> std::collections::HashMap<String, bool> {
    let (f, build) = (crate::config::home().join("parts.json"), super::facts::exact_build());
    if let Some((_, l)) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<(String, std::collections::HashMap<String, bool>)>(&t).ok()).filter(|k| k.0 == build) { return l; }
    let l = ask_parts();
    if !l.is_empty() { let _ = std::fs::create_dir_all(crate::config::home()); let _ = std::fs::write(f, serde_json::to_string(&(build, &l)).unwrap_or_default()); }
    l
}
/// Name and whether it is on. Parts that this Windows does not have are not in it. Needs COM.
fn ask_parts() -> std::collections::HashMap<String, bool> {
    use windows::{Win32::System::Variant::VariantToUInt32WithDefault, core::{BSTR, w}};
    let read = || -> windows::core::Result<_> { Ok(super::wmi::Place::open(r"ROOT\CIMV2")?.all("Win32_OptionalFeature")?.iter().filter_map(|o| { let on = unsafe { VariantToUInt32WithDefault(&super::wmi::get(o, w!("InstallState")).ok()?, 3) }; let name = String::from_utf16_lossy(&BSTR::try_from(&super::wmi::get(o, w!("Name")).ok()?).ok()?); (on < 3).then_some((name, on == 1)) }).collect()) };
    read().unwrap_or_else(|e| { crate::log(&format!("parts of Windows: {e}")); Default::default() })
}
const PARTS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\Notifications\OptionalFeatures";
fn feature(name: &str, on: bool) -> Result<(), String> { ended("the tool of Windows for this (DISM)", run(&crate::sys::system("dism.exe"), &if on { format!("/Online /Enable-Feature /FeatureName:{name} /All /NoRestart /Quiet") } else { format!("/Online /Disable-Feature /FeatureName:{name} /NoRestart /Quiet") }), &[0, 3010]) }

pub fn how(name: &str, whom: &Whom) -> How {
    let done = |b: bool| if b { How::Done } else { How::Open };
    let there = |b: bool| if b { How::Open } else { How::Missing };
    match name {
        "hibernate" => done(reg::dword(Root::Machine, POWER, "HibernateEnabled") == Some(0)),
        "numlock.on" | "numlock.off" => done(keyboards(whom).iter().all(|(r, p)| lamps(&reg::read(*r, p, NUM)).is_some_and(|n| (n & 2 != 0) == (name == "numlock.on")))),
        // The default profile stands for all users, other profiles can't be read
        "pins" | "pins.all" => match if name == "pins" { home(whom).filter(|h| h.join(PINS).parent().is_some_and(Path::is_dir)) } else { new_ones() } { None => How::Missing, Some(h) => done(std::fs::read(h.join(PINS)).is_ok_and(|b| b == BLANK)) },
        "storesearch" => match home(whom).map(|h| h.join(STORE)).filter(|f| f.parent().is_some_and(Path::is_dir)) { None => How::Missing, Some(f) => done(reach::rights(&f).is_some_and(|r| r.contains(NOBODY))) },
        "dns.edge" | "dns.chrome" | "dns.firefox" => browsers::dns_how(&name[4..], whom),
        "edge" => there(reg::exists(Root::Machine, EDGE)),
        "keep" => done(keep::there()),
        "allowed" => allow::how(whom),
        "windowed" => done(part_of(&as_words(&graphics(whom).2), NEWER) == Some("1")),
        "onedrive" => { let (r, p) = whom.place(true, ONEDRIVE); there(reg::exists(r, &p)) }
        n if !bits(n).is_empty() => done(bits(n).iter().all(|b| b.is_off(&b.now(whom).2))),
        f => match part(f).and_then(|(f, on)| Some((part_on(f)?, on))) { None => How::Missing, Some((n, on)) => done(n == on) },
    }
}
pub fn was(name: &str, whom: &Whom) -> Option<Was> {
    // `None`: it cannot be read, so it is not changed either
    let file = |h: PathBuf| Some((h.to_string_lossy().to_string(), reach::read(&h, PINS, MOST).ok()?.map(|b| to_hex(&b))));
    Some(match name {
        "hibernate" => Was::Special { on: how(name, whom) == How::Open },
        "keep" => Was::Special { on: keep::there() },
        "allowed" => allow::was(whom)?,
        "dns.edge" | "dns.chrome" | "dns.firefox" => browsers::dns_was(&name[4..])?,
        "windowed" => Was::Values { list: vec![graphics(whom).2] },
        "numlock.on" | "numlock.off" => Was::Values { list: keyboards(whom).iter().map(|(r, p)| reg::read(*r, p, NUM)).collect() },
        "pins" => Was::Files { list: vec![file(home(whom)?)?] },
        "pins.all" => Was::Files { list: homes().into_iter().filter_map(file).collect() },
        "storesearch" => { let f = home(whom)?.join(STORE); Was::Rights { sddl: if f.exists() { Some(reach::rights(&f)?) } else { None } } }
        n if !bits(n).is_empty() => Was::Values { list: bits(n).iter().map(|b| b.now(whom).2).collect() },
        // Features: whether it was on. Others: whether there was something to remove.
        _ => Was::Special { on: match part(name) { Some((_, on)) => (how(name, whom) == How::Done) == on, None => how(name, whom) == How::Open } },
    })
}
pub fn make(name: &str, whom: &Whom, was: &Was) -> Result<(), String> {
    match (name, was) {
        ("hibernate", _) => hibernate(false)?,
        ("keep", _) => keep::on(whom)?,
        ("allowed", _) => return allow::make(whom, was),
        ("dns.edge" | "dns.chrome" | "dns.firefox", _) => browsers::dns_make(&name[4..], whom)?,
        ("windowed", _) => { let (r, p, v) = graphics(whom); reg::write(r, &p, GRAPHICS.1, &Raw::text(&with_part(&as_words(&v), NEWER, Some("1")))).map_err(text)?; }
        ("numlock.on" | "numlock.off", Was::Values { list }) => for ((r, p), v) in keyboards(whom).iter().zip(list) { reg::write(*r, p, NUM, &with_num(v, name == "numlock.on")).map_err(text)?; },
        (n, Was::Values { .. }) if !bits(n).is_empty() => for b in bits(n) { let (r, p, v) = b.now(whom); reg::write(r, &p, b.name, &b.with(&v, None)).map_err(text)?; },
        ("pins", Was::Files { list }) => clear(&list.iter().map(|l| l.0.clone().into()).collect::<Vec<_>>())?,
        ("edge", _) => return edge_away(),
        ("onedrive", _) => {
            if whom.0.is_some() { return Err("only works for an account that is an administrator itself".into()); }
            ended("its own uninstaller", onedrive("/uninstall"), &[0])?;
            // The uninstaller keeps running in the background
            for _ in 0..60 { if how(name, whom) == How::Missing { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(500)); }
            return Err("OneDrive is still there".into());
        }
        (f, _) => match part(f) { Some((f, on)) => return feature(f, on), None => return Err(FOREIGN.into()) },
    }
    if how(name, whom) == How::Done { Ok(()) } else { Err("Windows did not keep the change".into()) }
}
pub fn undo(name: &str, whom: &Whom, was: &Was) -> Result<Back, String> {
    if ["edge", "onedrive"].contains(&name) {
        if how(name, whom) == How::Open { return Ok(Back::Changed); } // somebody has installed it again
        if name == "onedrive" && whom.0.is_none() && onedrive("/silent").is_ok_and(|c| c == 0) { return Ok(Back::Done); }
        return Ok(Back::Store(vec![if name == "edge" { EDGE_STORE } else { "Microsoft.OneDriveSync_8wekyb3d8bbwe" }.into()]));
    }
    // A part of it may still be there
    if name == "allowed" { return allow::undo(whom, was); }
    // With the Start menus each file is looked at by itself, see `put_back`
    if how(name, whom) == How::Open && !waits(name) && !name.starts_with("pins") { return Ok(Back::Changed); }
    restore(name, whom, was)
}
/// Something went wrong halfway: the parts that were changed already go back
pub(super) fn mend(name: &str, whom: &Whom, was: &Was) -> Result<(), String> { if personal(name) && !["onedrive", "allowed"].contains(&name) || name == "pins.all" || name == "keep" || name.starts_with("dns.") { restore(name, whom, was).map(|_| ()) } else { Ok(()) } }
fn restore(name: &str, whom: &Whom, was: &Was) -> Result<Back, String> {
    match (name, was) {
        ("hibernate", Was::Special { on }) => if *on { hibernate(true)? },
        ("keep", _) => keep::off()?,
        ("dns.edge" | "dns.chrome" | "dns.firefox", Was::Values { list }) => browsers::dns_undo(&name[4..], list)?,
        // Only this one setting. Others in the same text may have been changed since.
        ("windowed", Was::Values { list }) => {
            let (r, p, now) = graphics(whom);
            let old = as_words(&list.first().cloned().flatten());
            let back = with_part(&as_words(&now), NEWER, part_of(&old, NEWER));
            if back.is_empty() && list.first().is_none_or(Option::is_none) { reg::remove(r, &p, GRAPHICS.1).map_err(text)? } else { reg::write(r, &p, GRAPHICS.1, &Raw::text(&back)).map_err(text)?; }
        }
        ("numlock.on" | "numlock.off", Was::Values { list }) => for ((r, p), v) in keyboards(whom).iter().zip(list) { match v { Some(v) => { reg::write(*r, p, NUM, v).map_err(text)?; } None => reg::remove(*r, p, NUM).map_err(text)? } },
        // Only our bits. Others in the same value may have been changed since.
        (n, Was::Values { list }) if !bits(n).is_empty() => for (b, old) in bits(n).iter().zip(list) { let (r, p, v) = b.now(whom); let back = b.with(&v, Some(old)); if old.is_none() && back == b.raw(b.usual) { reg::remove(r, &p, b.name).map_err(text)? } else { reg::write(r, &p, b.name, &back).map_err(text)?; } },
        // Only homes that Windows knows, whatever the journal says
        ("pins" | "pins.all", Was::Files { list }) => { let l = if name == "pins" { home(whom).into_iter().collect() } else { homes() }; if list.iter().any(|(h, _)| !l.iter().any(|k| k.to_string_lossy().eq_ignore_ascii_case(h))) { return Err("the journal names a folder that is no home of an account here".into()); } return put_back(list); }
        ("storesearch", Was::Rights { sddl }) => open_again(&home(whom).ok_or("no folder")?, STORE, sddl)?,
        (f, Was::Special { on }) if waits(f) => if let Some((f, now)) = part(f) && now != *on { feature(f, *on)? },
        _ => return Err(FOREIGN.into()),
    }
    Ok(Back::Done)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-special-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn num_lock_is_one_bit() {
        let t = |s: &str| Some(Raw::text(s));
        for (v, on, want) in [(t("2147483648"), true, "2147483650"), (t("2147483650"), false, "2147483648"), (t("0"), true, "2"), (t("2"), true, "2"), (None, true, "2"), (t("odd"), false, "0")] { assert_eq!(with_num(&v, on).as_text().as_deref(), Some(want)); }
    }
    /// Whoever needs Sticky Keys has them on (bit 1). That stays, and so does every other bit.
    #[test]
    fn only_the_shortcut_goes() {
        let t = |s: &str| Some(Raw::text(s));
        let b = &STICKY[0];
        for (was, off) in [(t("510"), "506"), (t("511"), "507"), (None, "506"), (t("odd"), "506"), (t("506"), "506")] {
            let now = Some(b.with(&was, None));
            assert_eq!(now.as_ref().unwrap().as_text().as_deref(), Some(off), "{was:?}");
            assert!(b.is_off(&now) && b.is_off(&was) == (was == t("506")));
            // Somebody has switched the help itself on in the meantime
            let later = Some(Raw::text(&(off.parse::<u32>().unwrap() | 1).to_string()));
            assert_eq!(lamps(&Some(b.with(&later, Some(&was)))), Some(b.of(&was)[0] as u32 & 4 | (off.parse::<u32>().unwrap() | 1)));
        }
        let m = &MOTION[0];
        let h = |l: &[u8]| Some(Raw { kind: 3, data: l.to_vec() });
        // Without the shadow of windows, and with the pointer's: both stay as they are
        let was = h(&[0x9E, 0x3E, 0x03, 0x80, 0x12, 0, 0, 0]);
        let now = Some(m.with(&was, None));
        assert_eq!(now, h(&[0x90, 0x32, 0x03, 0x80, 0x10, 0, 0, 0]));
        assert!(m.is_off(&now) && !m.is_off(&was) && Some(m.with(&now, Some(&was))) == was);
        assert_eq!(m.with(&h(&[1, 2]), None), h(&[0x90, 0x12, 0x07, 0x80, 0x10, 0, 0, 0]).unwrap(), "a damaged value counts as missing");
    }
    #[test]
    fn one_setting_among_others() {
        for (all, on, off) in [("", "SwapEffectUpgradeEnable=1;", ""), ("VRROptimizeEnable=1;", "VRROptimizeEnable=1;SwapEffectUpgradeEnable=1;", "VRROptimizeEnable=1;"), ("SwapEffectUpgradeEnable=0;AutoHDREnable=1", "AutoHDREnable=1;SwapEffectUpgradeEnable=1;", "AutoHDREnable=1;")] {
            assert_eq!((with_part(all, NEWER, Some("1")).as_str(), with_part(all, NEWER, None).as_str()), (on, off));
            assert_eq!(part_of(on, "swapeffectupgradeenable"), Some("1"));
        }
        assert_eq!((part_of("SwapEffectUpgradeEnable=0;", NEWER), part_of("odd", NEWER)), (Some("0"), None));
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
        assert_eq!(put_back(&list), Ok(Back::Done));
        assert_eq!(put_back(&list), Ok(Back::Changed), "what is there by now is not ours to replace");
        assert_eq!(std::fs::read(&f).unwrap(), old);
        assert!(!b.join(r"AppData\Local\Packages").exists(), "nothing stays of what was made");
        let c = folder("c");
        std::fs::create_dir_all(c.join(r"AppData\Local")).unwrap();
        assert!(crate::monkey::hidden("cmd").args(["/d", "/c", "mklink", "/J"]).arg(c.join(r"AppData\Local\Packages")).arg(a.join(r"AppData\Local\Packages")).output().unwrap().status.success());
        assert!(!reach::straight(&c.join(PINS)) && clear(std::slice::from_ref(&c)).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), old);
        std::fs::remove_dir(c.join(r"AppData\Local\Packages")).unwrap();
        for d in [a, b, c] { std::fs::remove_dir_all(d).unwrap(); }
    }
    #[test]
    fn a_file_is_closed_and_opened_again() {
        let d = folder("rights");
        let f = d.join("store.db");
        std::fs::write(&f, "x").unwrap();
        let old = reach::rights(&f).unwrap();
        close(&d, "store.db").unwrap();
        assert!(std::fs::read(&f).is_err() && reach::rights(&f).unwrap().contains(NOBODY));
        open_again(&d, "store.db", &Some(old.clone())).unwrap();
        assert_eq!((std::fs::read(&f).unwrap(), reach::rights(&f).unwrap()), (b"x".to_vec(), old));
        let g = d.join("new.db");
        close(&d, "new.db").unwrap();
        assert!(std::fs::read(&g).is_err());
        open_again(&d, "new.db", &None).unwrap();
        assert!(!g.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Read only. Parts that are on from the start are not in the registry, and WMI knows them.
    #[test]
    #[ignore = "asks Windows for about two seconds"]
    fn windows_tells_its_parts() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let l = ask_parts();
        println!("{} parts, {} on, {:?}, player {:?}", l.len(), l.values().filter(|on| **on).count(), t.elapsed(), l.get("WindowsMediaPlayer"));
        assert!(l.len() > 40 && l.contains_key("SMB1Protocol") && l.values().any(|on| *on));
        assert_eq!(super::super::steps::how(&super::super::catalog::Step::Special("off:NoSuchPart".into()), &Whom(None), &[]), How::Missing);
    }
    #[test]
    fn only_known_names() { assert!(NAMES.iter().all(|n| known(n) && !words(n).starts_with("Part of")) && known("pins") && known("feature:Containers-DisposableClientVM") && known("off:SMB1Protocol") && part("off:X") == Some(("X", false)) && part("pins").is_none() && !known("feature:x /y") && !known("feature:") && !known("cmd")); }
}
