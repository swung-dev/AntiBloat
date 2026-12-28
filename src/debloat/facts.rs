//! Hardware, edition and installed software, used to hide or lock entries.
use crate::sys::reg::{self, Root};
use std::{collections::BTreeMap, path::Path};

/// Name and the reason shown for a locked entry
pub const KNOWN: &[(&str, &str)] = &[
    ("xbox", "Xbox or Game Pass games are installed here"),
    ("printer", "A printer is set up here"),
    ("onedrive", "OneDrive is signed in and syncs files here"),
    ("share", "A network drive, a shared folder or the network of a company is in use here"),
    ("dialup", "A VPN or an internet connection of Windows itself is set up here"),
    ("battery", "This is a laptop or tablet"),
    ("spotlight", "Your desktop background comes from Windows Spotlight"),
    ("insider", "This PC gets test versions of Windows"),
    ("onlyedge", "Edge is the only browser here"),
    ("tamper", "Turn off Tamper Protection in Windows Security first, Defender ignores this otherwise"),
    ("edge", ""), ("brave", ""), ("chrome", ""), ("firefox", ""), ("office", ""), ("nvidia", ""),
];
pub type Facts = BTreeMap<&'static str, bool>;

pub fn build() -> u32 { reg::string(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0) }
/// Including the UBR
pub fn exact_build() -> String { format!("{}.{}", build(), reg::dword(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "UBR").unwrap_or(0)) }

pub fn look() -> Facts {
    let program = |exe: &str| reg::exists(Root::Machine, &format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}")) || reg::exists(Root::User, &format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
    let games = ["C", "D", "E", "F", "G"].iter().any(|d| std::fs::read_dir(format!(r"{d}:\XboxGames")).is_ok_and(|mut l| l.any(|e| e.is_ok_and(|e| e.path().is_dir() && e.file_name() != "GameSave"))));
    let printer = reg::keys(Root::Machine, r"SYSTEM\CurrentControlSet\Control\Print\Printers").iter().any(|p| !["Microsoft Print to PDF", "Microsoft XPS Document Writer", "Fax", "OneNote"].iter().any(|v| p.starts_with(v)));
    let onedrive = reg::keys(Root::User, r"Software\Microsoft\OneDrive\Accounts").iter().any(|a| reg::string(Root::User, &format!(r"Software\Microsoft\OneDrive\Accounts\{a}"), "UserFolder").is_some_and(|f| Path::new(&f).exists()));
    let other = [Root::Machine, Root::User].iter().any(|r| reg::keys(*r, r"Software\Clients\StartMenuInternet").iter().any(|k| !k.starts_with("Microsoft Edge") && !k.eq_ignore_ascii_case("IEXPLORE.EXE")));
    let share = !reg::keys(Root::User, "Network").is_empty() || !reg::values(Root::Machine, r"SYSTEM\CurrentControlSet\Services\LanmanServer\Shares").is_empty()
        || ["Domain", "NV Domain"].iter().any(|n| reg::string(Root::Machine, r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", n).is_some_and(|d| !d.is_empty()))
        || std::fs::read_dir(Path::new(&std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Network Shortcuts")).is_ok_and(|mut l| l.any(|e| e.is_ok_and(|e| e.path().is_dir())));
    let dialup = ["APPDATA", "ProgramData"].iter().any(|v| std::fs::metadata(Path::new(&std::env::var_os(v).unwrap_or_default()).join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk")).is_ok_and(|m| m.len() > 0));
    BTreeMap::from([
        ("dialup", dialup), ("share", share), ("xbox", games), ("printer", printer), ("onedrive", onedrive), ("battery", crate::sys::stats::battery().is_some()),
        ("spotlight", reg::user_dword(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers", "BackgroundType") == Some(3)),
        ("edge", program("msedge.exe")), ("brave", program("brave.exe")), ("chrome", program("chrome.exe")), ("firefox", program("firefox.exe")), ("office", program("winword.exe") || program("excel.exe")),
        ("tamper", tamper()), ("onlyedge", !other), ("nvidia", reg::exists(Root::Machine, r"SOFTWARE\NVIDIA Corporation")), ("insider", reg::dword(Root::Machine, r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability", "EnablePreviewBuilds").is_some_and(|n| n != 0)),
    ])
}
/// Only the user can turn it off, in Windows Security. Odd values mean on.
pub fn tamper() -> bool { reg::dword(Root::Machine, r"SOFTWARE\Microsoft\Windows Defender\Features", "TamperProtection").is_none_or(|v| v & 1 == 1) }
pub fn reason(name: &str) -> &'static str { KNOWN.iter().find(|k| k.0 == name).map_or("", |k| k.1) }

#[cfg(test)]
mod tests {
    #[test]
    fn answers_for_every_name() {
        let f = super::look();
        for k in super::KNOWN { assert!(f.contains_key(k.0)); }
        println!("{f:?} build {}", super::exact_build());
        assert!(super::build() >= 22000);
        let (a, b) = (crate::started(), crate::stamp());
        assert!(a.len() == b.len() && a < b, "{a} {b}");
    }
}
