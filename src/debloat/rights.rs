//! Which app may use what: microphone, camera, location and so on. These are the switches of Windows itself, the same as in its settings.
use crate::sys::{apps, audio, reg::{self, Raw, Root}};

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Name in the registry, for people, and its sign.
pub const KINDS: [(&str, &str, &str); 14] = [
    ("microphone", "Microphone", "\u{E720}"), ("webcam", "Camera", "\u{E722}"), ("location", "Location", "\u{E707}"), ("contacts", "Contacts", "\u{E77B}"), ("appointments", "Calendar", "\u{E787}"), ("email", "Mail", "\u{E715}"), ("chat", "Messages", "\u{E8BD}"), ("phoneCallHistory", "Calls", "\u{E717}"),
    ("userAccountInformation", "Account name and picture", "\u{E779}"), ("userNotificationListener", "Your notifications", "\u{EA8F}"), ("documentsLibrary", "Documents", "\u{E8A5}"), ("picturesLibrary", "Pictures", "\u{EB9F}"), ("broadFileSystemAccess", "All files", "\u{E8B7}"), ("appDiagnostics", "What other apps do", "\u{E9D9}"),
];
#[derive(Clone, Debug, PartialEq)]
pub struct App { /** Its key. */ pub key: String, pub name: String, /** `None`: programs that are not from the Store share one switch. */ pub may: Option<bool>, /** 100 ns since 1601, 0 never. */ pub last: u64, pub now: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Right { pub kind: usize, pub on: bool, /** The common switch of programs that are not from the Store. */ pub programs: Option<bool>, pub apps: Vec<App> }

fn time(path: &str, name: &str) -> u64 { reg::read(Root::User, path, name).and_then(|r| r.data.get(..8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))).unwrap_or(0) }
fn allowed(path: &str) -> Option<bool> { reg::string(Root::User, path, "Value").map(|v| v.eq_ignore_ascii_case("allow")) }
/// The name of an app from the Store without its maker and its number.
fn named(key: &str) -> String { let n = key.split('_').next().unwrap_or(key); let n = audio::player_name(n); let last = n.rsplit('.').next().unwrap_or(&n).to_string(); if last.is_empty() { n } else { apps::spaced(&last) } }
pub fn list() -> Vec<Right> {
    KINDS.iter().enumerate().filter_map(|(kind, k)| {
        let root = format!("{STORE}\\{}", k.0);
        if !reg::exists(Root::User, &root) { return None; }
        let used = |p: &str| { let (a, b) = (time(p, "LastUsedTimeStart"), time(p, "LastUsedTimeStop")); (a.max(b), a > 0 && b == 0) };
        let mut l: Vec<App> = reg::keys(Root::User, &root).into_iter().filter(|x| x != "NonPackaged").map(|x| { let p = format!("{root}\\{x}"); let (last, now) = used(&p); App { name: named(&x), may: Some(allowed(&p).unwrap_or(false)), key: x, last, now } }).collect();
        let loose = format!("{root}\\NonPackaged");
        l.extend(reg::keys(Root::User, &loose).into_iter().map(|x| { let (last, now) = used(&format!("{loose}\\{x}")); App { name: apps::name_of(&x.replace('#', "\\")), key: x, may: None, last, now } }));
        l.sort_by_key(|a| (std::cmp::Reverse((a.now, a.last)), a.name.to_lowercase()));
        Some(Right { kind, on: allowed(&root).unwrap_or(true), programs: allowed(&loose), apps: l })
    }).collect()
}
/// `app`: `None` for all of them, "NonPackaged" for programs that are not from the Store.
pub fn set(kind: usize, app: Option<&str>, on: bool) -> Result<(), String> {
    let root = format!("{STORE}\\{}", KINDS[kind].0);
    let path = match app { Some(a) => format!("{root}\\{a}"), None => root };
    // Only a switch that Windows has made itself. Nothing is added
    if !reg::exists(Root::User, &path) { return Err("Windows has no such switch".into()); }
    if crate::DRY { return Err("not in a test".into()); }
    reg::write(Root::User, &path, "Value", &Raw::text(if on { "Allow" } else { "Deny" })).map(|_| ()).map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_windows_has() {
        let l = list();
        assert!(l.iter().any(|r| KINDS[r.kind].0 == "microphone"), "every Windows has this one");
        for r in &l { assert!(r.apps.iter().all(|a| !a.name.is_empty() && !a.name.contains(['\\', '#', '_'])), "{:?}", r.apps.iter().map(|a| &a.name).collect::<Vec<_>>()); }
        assert_eq!(named("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Windows Camera");
        assert_eq!(set(0, Some("no such app"), true).unwrap_err(), "Windows has no such switch");
        assert_eq!(set(0, None, true).unwrap_err(), "not in a test");
    }
}
