//! Hardware, edition and installed software, used to hide or lock entries.
use crate::sys::reg::{self, Root};
use std::{collections::BTreeMap, path::Path};
use windows::Win32::System::SystemInformation::*;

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
    ("x3d", "This processor asks Game Bar which program is a game, to keep it on its faster half"),
    ("lowmem", "This PC has 8 GB of memory or less"),
    ("bravewallet", "There is a wallet in Brave"),
    ("braverewards", "Rewards are in use in Brave"),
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
    let browser = |n: usize| super::browsers::ALL[n].path().is_some();
    let (wallet, rewards) = super::browsers::brave_in_use();
    BTreeMap::from([
        ("bravewallet", wallet), ("braverewards", rewards),
        ("x3d", two_halves(&reg::string(Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default())), ("lowmem", memory() <= SMALL),
        ("dialup", dialup), ("share", share), ("xbox", games), ("printer", printer), ("onedrive", onedrive), ("battery", crate::sys::stats::battery().is_some()),
        ("spotlight", reg::user_dword(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers", "BackgroundType") == Some(3)),
        ("edge", browser(0)), ("chrome", browser(1)), ("brave", browser(2)), ("firefox", browser(3)), ("office", program("winword.exe") || program("excel.exe")),
        ("tamper", tamper()), ("onlyedge", !other), ("nvidia", reg::exists(Root::Machine, r"SOFTWARE\NVIDIA Corporation")), ("insider", reg::dword(Root::Machine, r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability", "EnablePreviewBuilds").is_some_and(|n| n != 0)),
    ])
}
/// Ryzen with two groups of cores, of which only one has the large cache
fn two_halves(processor: &str) -> bool { ["900X3D", "950X3D", "945HX3D", "955HX3D"].iter().any(|n| processor.contains(n)) }
/// 8 GB, of which the graphics unit may have taken some, or a little more is shown
const SMALL: u64 = 8_800 << 20;
pub fn memory() -> u64 { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { if GlobalMemoryStatusEx(&mut m).is_err() { return u64::MAX; } } m.ullTotalPhys }
/// Games that Windows has seen on this PC: whole paths, lower case
pub fn games() -> Vec<String> {
    const SEEN: &str = r"System\GameConfigStore\Children";
    reg::keys(Root::User, SEEN).iter().filter_map(|k| reg::string(Root::User, &format!(r"{SEEN}\{k}"), "MatchedExeFullPath")).map(|p| p.to_lowercase()).collect()
}
/// The goal that fits this PC, see `catalog::GOALS`
pub fn goal() -> &'static str { suits(memory(), std::thread::available_parallelism().map_or(4, |n| n.get()), games().len()) }
fn suits(memory: u64, threads: usize, games: usize) -> &'static str { if memory <= SMALL || threads <= 4 { "weak" } else if games > 0 { "games" } else { "daily" } }
/// Only the user can turn it off, in Windows Security. Odd values mean on.
pub fn tamper() -> bool { reg::dword(Root::Machine, r"SOFTWARE\Microsoft\Windows Defender\Features", "TamperProtection").is_none_or(|v| v & 1 == 1) }
pub fn reason(name: &str) -> &'static str { KNOWN.iter().find(|k| k.0 == name).map_or("", |k| k.1) }

#[cfg(test)]
mod tests {
    #[test]
    fn a_goal_for_each_pc() {
        let g = |gb: u64, threads, games| super::suits(gb << 30, threads, games);
        assert_eq!([g(4, 4, 0), g(8, 16, 3), g(16, 4, 3), g(16, 12, 3), g(32, 16, 0)], ["weak", "weak", "weak", "games", "daily"]);
        for (n, yes) in [("AMD Ryzen 9 7950X3D 16-Core Processor", true), ("AMD Ryzen 9 9955HX3D", true), ("AMD Ryzen 7 7800X3D 8-Core Processor", false), ("12th Gen Intel(R) Core(TM) i5-12400", false)] { assert_eq!(super::two_halves(n), yes, "{n}"); }
        println!("{} for this PC, {} games", super::goal(), super::games().len());
    }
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
