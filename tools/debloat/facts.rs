//! Hardware, edition and installed software, used to hide or lock entries.
use crate::sys::reg::{self, Root};
use crate::files::list::known;
use std::{collections::BTreeMap, path::Path};
use windows::Win32::{System::SystemInformation::*, UI::Shell::*};

/// Name and the reason shown for a locked entry
pub const KNOWN: &[(&str, &str)] = &[
    ("xbox", "Xbox or Game Pass games are installed here"),
    ("printer", "A printer is set up here"),
    ("onedrive", "OneDrive is signed in and syncs files here"),
    ("share", "A network drive, a shared folder or the network of a company is in use here"),
    ("dialup", "A VPN or an internet connection of Windows itself is set up here"),
    ("battery", "This is a laptop or tablet"),
    ("spotlight", "Your desktop background comes from Windows Spotlight"),
    ("onlyedge", "Edge is the only browser here"),
    ("tamper", "Turn off Tamper Protection in Windows Security first, Defender ignores this otherwise"),
    ("x3d", "This processor asks Game Bar which program is a game, to keep it on its faster half"),
    ("lowmem", "This PC has 8 GB of memory or less"),
    ("recall", "Recall has saved pictures here, and they would be gone for good"),
    ("bravewallet", "There is a wallet in Brave"),
    ("braverewards", "Rewards are in use in Brave"),
    ("pro", ""), ("ent", ""), ("dev", ""), ("nogamemode", ""), ("edge", ""), ("brave", ""), ("chrome", ""), ("firefox", ""), ("office", ""), ("nvidia", ""),
];
pub type Facts = BTreeMap<&'static str, bool>;

pub fn build() -> u32 { reg::string(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0) }
/// Including the UBR
pub fn exact_build() -> String { format!("{}.{}", build(), reg::dword(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "UBR").unwrap_or(0)) }

/// More than Home, and one of the large ones (Enterprise, Education), which follow policies that others ignore
pub fn edition() -> (bool, bool) { of(&reg::string(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "EditionID").unwrap_or_default()) }
fn of(id: &str) -> (bool, bool) { let id = id.to_lowercase(); (!id.is_empty() && !id.starts_with("core"), ["enterprise", "education", "iotenterprise", "professionaleducation"].iter().any(|e| id.starts_with(e))) }

/// How long an app counts as in use after it was opened
const LATELY: u64 = 180;
/// Apps from the Store that this account has ever opened, and whether that was lately, by the list that Windows keeps for "Most used"
fn opened() -> Vec<(String, bool)> {
    const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count";
    let now = unsafe { GetSystemTimeAsFileTime() };
    let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
    reg::values(Root::User, LIST).iter().filter_map(|n| app_in(n, &reg::read(Root::User, LIST, n)?.data, now)).collect()
}
/// Windows writes the names with each letter moved by 13 places: "Zvpebfbsg.Cubgbf_8jrxlo3q8oojr!Ncc"
fn app_in(name: &str, data: &[u8], now: u64) -> Option<(String, bool)> {
    let n: String = name.chars().map(|c| match c { 'a'..='m' | 'A'..='M' => (c as u8 + 13) as char, 'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char, c => c }).collect();
    let (package, _) = n.split_once('!')?;
    let at = u64::from_le_bytes(data.get(60..68)?.try_into().ok()?);
    Some((package.rsplit_once('_')?.0.to_string(), at > 0 && now.saturating_sub(at) < LATELY * 86_400 * 10_000_000))
}
/// Apps that have written something for this account. The list above ends when Windows no longer tracks what is opened, this one does not.
fn stored(packages: &Path) -> Vec<String> {
    fn any(d: &Path, deep: u8) -> bool { std::fs::read_dir(d).is_ok_and(|mut l| l.any(|e| e.is_ok_and(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_dir() && deep > 0 && any(&e.path(), deep - 1))))) }
    std::fs::read_dir(packages).into_iter().flatten().flatten().filter(|e| ["LocalState", "LocalCache", "RoamingState"].iter().any(|d| any(&e.path().join(d), 4)))
        .filter_map(|e| Some(e.file_name().to_str()?.rsplit_once('_')?.0.to_string())).collect()
}
/// Somebody else has an account here. What it keeps in an app cannot be seen from this one, and an app is removed for all of them.
fn others() -> bool {
    const LIST: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
    let own = super::engine::sid();
    reg::keys(Root::Machine, LIST).iter().any(|k| ["S-1-5-21-", "S-1-12-1-"].iter().any(|s| k.starts_with(s)) && *k != own && reg::string(Root::Machine, &format!(r"{LIST}\{k}"), "ProfileImagePath").is_some_and(|p| Path::new(&p).is_dir()))
}
/// Whether levels leave an app alone. What would be lost for good counts whenever it was opened, and also if only somebody else could have it.
fn in_use(e: &super::catalog::Entry, opened: &[(String, bool)], stored: &[String], others: bool) -> bool {
    e.steps.iter().any(|s| matches!(s, super::catalog::Step::App(p) if opened.iter().any(|a| (a.1 || e.precious()) && super::packages::fits(p, &a.0)) || e.precious() && stored.iter().any(|a| super::packages::fits(p, a))))
        || e.precious() && others
}

pub fn look() -> Facts {
    let program = |exe: &str| reg::exists(Root::Machine, &format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}")) || reg::exists(Root::User, &format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
    let store = reg::keys(Root::User, r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages");
    // Minecraft and its launcher sign in with Xbox as well
    let games = drives().iter().any(|d| std::fs::read_dir(d.join("XboxGames")).is_ok_and(|mut l| l.any(|e| e.is_ok_and(|e| e.path().is_dir() && e.file_name() != "GameSave")))) || store.iter().any(|p| ["Microsoft.Minecraft", "Microsoft.4297127D64EC6"].iter().any(|m| p.starts_with(m)));
    let printer = reg::keys(Root::Machine, r"SYSTEM\CurrentControlSet\Control\Print\Printers").iter().any(|p| !["Microsoft Print to PDF", "Microsoft XPS Document Writer", "Fax", "OneNote"].iter().any(|v| p.starts_with(v)));
    let onedrive = reg::keys(Root::User, r"Software\Microsoft\OneDrive\Accounts").iter().any(|a| reg::string(Root::User, &format!(r"Software\Microsoft\OneDrive\Accounts\{a}"), "UserFolder").is_some_and(|f| Path::new(&f).exists()));
    let other = [Root::Machine, Root::User].iter().any(|r| reg::keys(*r, r"Software\Clients\StartMenuInternet").iter().any(|k| !k.starts_with("Microsoft Edge") && !k.eq_ignore_ascii_case("IEXPLORE.EXE")));
    let share = !reg::keys(Root::User, "Network").is_empty() || !reg::values(Root::Machine, r"SYSTEM\CurrentControlSet\Services\LanmanServer\Shares").is_empty()
        || ["Domain", "NV Domain"].iter().any(|n| reg::string(Root::Machine, r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", n).is_some_and(|d| !d.is_empty()))
        || std::fs::read_dir(known(&FOLDERID_NetHood).unwrap_or_default()).is_ok_and(|mut l| l.any(|e| e.is_ok_and(|e| e.path().is_dir())));
    let dialup = [&FOLDERID_RoamingAppData, &FOLDERID_ProgramData].iter().any(|v| std::fs::metadata(known(v).unwrap_or_default().join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk")).is_ok_and(|m| m.len() > 0));
    let browser = |n: usize| super::browsers::ALL[n].path().is_some();
    let (wallet, rewards) = super::browsers::brave_in_use();
    let (pro, ent) = edition();
    let dev = ["dotnet", "PowerShell", "Microsoft Visual Studio"].iter().any(|d| known(&FOLDERID_ProgramFiles).is_some_and(|p| p.join(d).is_dir())) || program("devenv.exe");
    let mut f = BTreeMap::from([
        ("pro", pro), ("ent", ent), ("dev", dev), ("nogamemode", reg::user_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled") == Some(0)),
        ("bravewallet", wallet), ("braverewards", rewards), ("recall", recall(&known(&FOLDERID_LocalAppData).unwrap_or_default())),
        ("x3d", two_halves(&reg::string(Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default())), ("lowmem", memory() <= SMALL),
        ("dialup", dialup), ("share", share), ("xbox", games), ("printer", printer), ("onedrive", onedrive), ("battery", crate::sys::stats::battery().is_some()),
        ("spotlight", reg::user_dword(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers", "BackgroundType") == Some(3)),
        ("edge", browser(0)), ("chrome", browser(1)), ("brave", browser(2)), ("firefox", browser(3)), ("office", program("winword.exe") || program("excel.exe")),
        ("tamper", tamper()), ("onlyedge", !other), ("nvidia", reg::exists(Root::Machine, r"SOFTWARE\NVIDIA Corporation")),
    ]);
    // Tests are the same on every PC
    let (opened, stored, others) = if crate::DRY { Default::default() } else { (opened(), stored(&known(&FOLDERID_LocalAppData).unwrap_or_default().join("Packages")), others()) };
    for e in super::catalog::CATALOG.entries.iter().filter(|e| e.keep.contains(&e.id)) { f.insert(e.id.as_str(), in_use(e, &opened, &stored, others)); }
    f
}
/// Where Recall keeps its pictures and what it has read in them, once somebody has switched it on. Windows deletes all of it together with Recall.
fn recall(local: &Path) -> bool { std::fs::read_dir(local.join(r"CoreAIPlatform.00\UKP")).map_or_else(|e| e.kind() == std::io::ErrorKind::PermissionDenied, |mut l| l.next().is_some()) }
/// Fixed disks. Others can be slow or not there.
fn drives() -> Vec<std::path::PathBuf> { use windows::Win32::Storage::FileSystem::*; let l = unsafe { GetLogicalDrives() }; (0..26u8).filter(|n| l >> n & 1 == 1).map(|n| format!(r"{}:\", (b'A' + n) as char)).filter(|d| unsafe { GetDriveTypeW(&windows::core::HSTRING::from(d.as_str())) } == 3).map(Into::into).collect() }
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
pub fn reason(name: &str) -> &'static str {
    let other = || if super::catalog::CATALOG.get(name).is_some_and(|e| e.precious()) { "You or another account may have something saved only in there" } else { "You have opened this in the last half year" };
    KNOWN.iter().find(|k| k.0 == name).map_or_else(other, |k| k.1)
}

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
    fn small_and_large_editions() { assert_eq!(["Core", "CoreSingleLanguage", "Professional", "Enterprise", "EnterpriseS", "Education", "IoTEnterprise", ""].map(super::of), [(false, false), (false, false), (true, false), (true, true), (true, true), (true, true), (true, true), (false, false)]); }
    /// An app that somebody works with is left alone by every level
    #[test]
    fn knows_what_was_opened() {
        let day = 86_400 * 10_000_000u64;
        let now = 400_000 * day;
        let data = |at: u64| { let mut d = vec![0u8; 72]; d[60..68].copy_from_slice(&at.to_le_bytes()); d };
        let name = "Zvpebfbsg.Jvaqbjf.Cubgbf_8jrxlo3q8oojr!Ncc";
        assert_eq!(super::app_in(name, &data(now - 3 * day), now), Some(("Microsoft.Windows.Photos".into(), true)));
        assert!([now - 200 * day, 0].iter().all(|at| super::app_in(name, &data(*at), now).is_some_and(|a| !a.1)));
        assert!(super::app_in(name, &[1, 2], now).is_none() && super::app_in("P:\\ab.rkr", &data(now), now).is_none());
        assert!(super::super::catalog::CATALOG.get("apps.calculator").unwrap().keep == ["apps.calculator"] && super::reason("apps.calculator").starts_with("You have opened"));
    }
    /// A video from last spring that nobody has finished, a list of Windows that was switched off, a child with an account of its own
    #[test]
    fn work_that_is_nowhere_else_stays() {
        let of = |id: &str| super::super::catalog::CATALOG.get(id).unwrap();
        let (video, bing) = (of("apps.clipchamp"), of("apps.bing"));
        assert!(["apps.clipchamp", "apps.power", "apps.todo", "apps.recorder", "apps.whiteboard", "apps.old", "apps.outlook", "apps.notepad"].iter().all(|id| of(id).precious()) && !bing.precious() && super::reason("apps.clipchamp").contains("saved only"));
        assert!(!super::in_use(video, &[], &[], false) && super::in_use(video, &[("Clipchamp.Clipchamp".into(), false)], &[], false));
        assert!(super::in_use(video, &[], &["Clipchamp.Clipchamp".into()], false) && super::in_use(video, &[], &[], true));
        assert!(!super::in_use(bing, &[("Microsoft.BingWeather".into(), false)], &["Microsoft.BingWeather".into()], true) && super::in_use(bing, &[("Microsoft.BingWeather".into(), true)], &[], false));
        let d = std::env::temp_dir().join(format!("Hyper.Test.{}.packages", std::process::id()));
        std::fs::create_dir_all(d.join(r"Clipchamp.Clipchamp_yxz26nhyzhsrt\LocalState\one\two")).unwrap();
        assert!(super::stored(&d).is_empty(), "folders alone are there from the beginning");
        std::fs::write(d.join(r"Clipchamp.Clipchamp_yxz26nhyzhsrt\LocalState\one\two\film.db"), "x").unwrap();
        // Games and drawing apps that came with the PC, notes of a maker's app, settings that somebody has written by hand, and the pictures of Recall
        assert!(["apps.promo", "apps.photos", "apps.terminal", "maker.samsung", "ai.recall"].iter().all(|id| of(id).precious() && of(id).risk() >= super::super::catalog::Risk::Medium) && of("ai.recall").keep == ["recall"]);
        assert!(!super::recall(&d));
        std::fs::create_dir_all(d.join(r"CoreAIPlatform.00\UKP\{1}")).unwrap();
        assert!(super::recall(&d));
        assert_eq!(super::stored(&d), ["Clipchamp.Clipchamp"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn answers_for_every_name() {
        let f = super::look();
        for k in super::KNOWN { assert!(f.contains_key(k.0)); }
        println!("{f:?} build {}", super::exact_build());
        assert!(super::build() >= 19041);
        let (a, b) = (crate::started(), crate::stamp());
        assert!(a.len() == b.len() && a < b, "{a} {b}");
    }
}
