//! Clean-up of temporary files and caches. Doesn't follow links, and skips files in use and programs that are open.
//! Files of the user are never part of it: `review` only lists them, and what is ticked there goes to the Recycle Bin.
use super::{reach, special};
use crate::sys::reg::{self, Root as Hive};
use std::{collections::BTreeSet, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant, SystemTime}};
use windows::Win32::UI::Shell::*;

pub struct Place { pub id: &'static str, pub title: &'static str, pub about: &'static str, pub group: usize, pub admin: bool, /** Ticked by itself */ pub pick: bool }
pub const GROUPS: [&str; 4] = ["Windows", "Browsers and programs", "Games and graphics", "For programmers"];
const fn p(id: &'static str, group: usize, admin: bool, pick: bool, title: &'static str, about: &'static str) -> Place { Place { id, title, about, group, admin, pick } }
pub const PLACES: &[Place] = &[
    p("temp", 0, false, true, "Temporary files", "Left behind by programs. Only files older than a day"),
    p("wintemp", 0, true, true, "Windows temporary files", "Only files older than a day"),
    p("update", 0, true, true, "Downloaded updates", "Already installed. Windows downloads again what it needs"),
    p("delivery", 0, true, true, "Updates for other PCs", "Kept so that other PCs can get them from yours"),
    p("dumps", 0, true, true, "Crash reports of Windows", "Memory dumps and error reports"),
    p("winlogs", 0, true, true, "Logs of Windows", "Setup, updates and repairs. Windows never deletes them, and they can grow to many GB"),
    p("thumbs", 0, false, true, "Thumbnails and icons", "File Explorer creates them again"),
    p("winapps", 0, false, true, "Caches of Windows apps", "Temporary files and web caches of apps from the Store"),
    p("bin", 0, false, false, "Recycle Bin", "Everything in it is gone for good"),
    p("store", 0, true, false, "Replaced parts of updates", "Windows' own clean-up. Takes 5 to 20 minutes, older updates can't be removed afterwards"),
    p("old", 0, true, false, "Previous version of Windows", "You can't go back to it afterwards"),
    p("browsers", 1, false, true, "Caches of browsers", "Passwords, cookies, history, open tabs and extensions stay"),
    p("programs", 1, false, true, "Caches of programs", "Discord, Spotify, Visual Studio Code and all others that are built on a browser"),
    p("logs", 1, false, true, "Old logs of programs", "Only log files older than a week. Chat histories stay"),
    p("versions", 1, false, true, "Old versions of programs", "Some updaters leave the version before on the disk"),
    p("chats", 1, false, false, "Pictures and videos from Telegram and AyuGram", "They load again when you open the chat"),
    p("launchers", 2, false, true, "Caches of game launchers", "Steam, Epic, EA, Ubisoft, Battle.net, Riot, Roblox. Games and saves stay"),
    p("installers", 2, true, true, "Unpacked driver installers", "Left by NVIDIA, AMD, Intel and Logitech after the installation"),
    p("shader", 2, false, false, "Graphics cache", "Games rebuild it and may stutter for the first minutes"),
    p("packages", 3, false, false, "Downloads of npm, pip, cargo and others", "They load again when a project needs them. Without internet, builds fail until then"),
];

#[derive(Clone, Copy)]
enum Only { All, Starts(&'static str), Logs }
impl Only {
    fn fits(self, name: &str) -> bool {
        let n = name.to_lowercase();
        match self { Only::All => true, Only::Starts(s) => n.starts_with(s), Only::Logs => [".dmp", ".mdmp", ".etl", ".log"].iter().any(|e| n.ends_with(e)) || n.contains(".log.") || n.ends_with(".old") && n.contains("log") }
    }
}
/// A folder whose content can go, or a single file
struct Spot { path: PathBuf, /** Minimum age */ hours: u64, only: Only }
#[derive(Default)]
struct Found { spots: Vec<Spot>, /** Programs that are open and were left out */ busy: BTreeSet<String> }
impl Found {
    fn add(&mut self, path: Option<PathBuf>, hours: u64, only: Only) { if let Some(path) = path.filter(|p| fit(p)) { self.spots.push(Spot { path, hours, only }); } }
    fn all(&mut self, l: &[&str]) { for x in l { self.add(real(x), 0, Only::All); } }
}
/// `%VARIABLE%\rest`. `None` if the variable is missing or strange.
fn real(p: &str) -> Option<PathBuf> {
    let (var, rest) = p.strip_prefix('%')?.split_once('%')?;
    let known = |id| crate::files::list::known(id);
    // Asked from Windows: a user can set these variables for the part with administrator rights as well
    let base = match var { "SystemRoot" => reach::windows(), "SystemDrive" => reach::drive(), "ProgramData" => known(&FOLDERID_ProgramData)?, "LOCALAPPDATA" => known(&FOLDERID_LocalAppData)?, "APPDATA" => known(&FOLDERID_RoamingAppData)?, "USERPROFILE" => known(&FOLDERID_Profile)?, _ => return None };
    // Guard against empty environment variables
    (base.is_absolute() && base.components().count() >= 2).then(|| base.join(rest.trim_start_matches('\\')))
}
/// Never a drive, a profile or one of its main folders
fn fit(p: &Path) -> bool {
    let n = p.components().count();
    let home = crate::files::list::known(&FOLDERID_Profile).unwrap_or_default();
    p.is_absolute() && n >= 3 && !home.starts_with(p) && (!p.starts_with(&home) || n >= home.components().count() + 2)
}

/// Caches that Chromium and everything built on it creates again
const CACHES: [&str; 12] = ["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "GraphiteDawnCache", "GrShaderCache", "ShaderCache", "Media Cache", "component_crx_cache", "CachedData"];
const FIREFOX: [&str; 3] = ["cache2", "startupCache", "shader-cache"];
/// Money and passwords: not even their caches
const HANDS_OFF: [&str; 14] = ["exodus", "ledger", "trezor", "electrum", "atomic", "metamask", "phantom", "wasabi", "coinomi", "1password", "bitwarden", "keepass", "proton", "dashlane"];
/// Their "logs" are what people wrote
const HISTORIES: [&str; 14] = [".purple", "pidgin", "hexchat", "mirc", "miranda", "trillian", "irssi", "weechat", "quassel", "adiirc", "kvirc", "gajim", "psi", "swift"];

struct App { dir: PathBuf, name: String, browser: bool, firefox: bool }
#[derive(Default)]
struct Survey { apps: Vec<App>, logs: Vec<PathBuf>, chats: Vec<PathBuf> }
/// Looks through AppData once and keeps the result for a moment, several places need it
fn survey<T>(f: impl FnOnce(&Survey) -> T) -> T {
    static KEPT: Mutex<Option<(Instant, Survey)>> = Mutex::new(None);
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if k.as_ref().is_none_or(|k| k.0.elapsed().as_secs() > 40) {
        let mut s = Survey::default();
        for (id, deep) in [(&FOLDERID_LocalAppData, 5), (&FOLDERID_RoamingAppData, 4)] { if let Some(d) = crate::files::list::known(id) { look(&d, &d, deep, &mut s); } }
        *k = Some((Instant::now(), s));
    }
    f(&k.as_ref().unwrap().1)
}
fn folders(d: &Path) -> Vec<(PathBuf, String)> {
    std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().symlink_metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)).map(|e| (e.path(), e.file_name().to_string_lossy().to_string())).collect()
}
fn look(base: &Path, d: &Path, deep: u32, s: &mut Survey) {
    let l = folders(d);
    let has = |n: &str| l.iter().any(|x| x.1.eq_ignore_ascii_case(n));
    let rest = d.strip_prefix(base).map(|r| r.to_string_lossy().to_lowercase()).unwrap_or_default();
    if HANDS_OFF.iter().any(|x| rest.contains(x)) { return; }
    let name = || d.strip_prefix(base).ok().map(|r| { let l: Vec<String> = r.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect(); let at = l.iter().position(|x| x.eq_ignore_ascii_case("User Data") || x.eq_ignore_ascii_case("Profiles")).filter(|n| *n > 0).map_or(0, |n| n - 1); if at == 0 && l.len() > 1 && l[0] == "Packages" { if l[1].starts_with("MicrosoftWindows") { return "Windows".into(); } return l[1].split('_').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_string(); }
        l.get(at).cloned().unwrap_or_default() }).unwrap_or_default();
    if !rest.is_empty() {
        let web = rest.contains("user data") && !rest.contains("ebwebview");
        if has("Code Cache") || has("GPUCache") || has("GrShaderCache") || has("ShaderCache") && rest.ends_with("user data") { s.apps.push(App { dir: d.into(), name: name(), browser: web, firefox: false }); }
        if has("cache2") { s.apps.push(App { dir: d.into(), name: name(), browser: true, firefox: true }); }
        if has("tdata") { s.chats.push(d.join("tdata")); }
    }
    for (p, n) in l {
        let low = n.to_lowercase();
        if matches!(low.as_str(), "logs" | "log" | "crashdumps" | "crash reports" | "crashes" | "dumps" | "minidumps") || low == "reports" && rest.ends_with("crashpad") { if !HISTORIES.iter().any(|h| rest.split('\\').any(|c| c == *h)) { s.logs.push(p); } continue; }
        // Nothing to find in these, and they are large
        if deep == 0 || matches!(low.as_str(), "temp" | "tdata" | "node_modules" | "indexeddb" | "extensions" | "local storage" | "service worker" | "file system" | "blob_storage" | "storage" | "cache2" | "winsxs" | "installer" | "npm-cache" | "pip" | "uv" | "go-build" | "ms-playwright") || CACHES.iter().any(|c| c.eq_ignore_ascii_case(&n)) { continue; }
        look(base, &p, deep - 1, s);
    }
}
/// Another program has the file open. Asked twice, because a virus scanner also opens it for a moment.
fn held(p: &Path) -> bool {
    let taken = || std::fs::OpenOptions::new().read(true).share_mode(0).open(p).is_err_and(|e| matches!(e.raw_os_error(), Some(32 | 33)));
    taken() && { std::thread::sleep(Duration::from_millis(40)); taken() }
}
/// The program that is built on a browser and has its files here is open
fn in_use(d: &Path) -> bool { ["lockfile", r"..\lockfile", r"..\..\lockfile", r"Cache\Cache_Data\index", r"Cache\Cache_Data\data_0", r"Cache\index", r"Cache\data_0", r"GPUCache\index", r"GPUCache\data_0", r"GrShaderCache\data_0", r"GrShaderCache\index", r"ShaderCache\data_0", r"ShaderCache\index"].iter().any(|f| held(&d.join(f))) }
impl App {
    fn open(&self) -> bool {
        if self.firefox {
            // The lock is in the other half of the profile
            let l = PathBuf::from(self.dir.to_string_lossy().replace(r"\AppData\Local\", r"\AppData\Roaming\")).join("parent.lock");
            return held(&l) || held(&self.dir.join("parent.lock"));
        }
        in_use(&self.dir)
    }
}
fn caches(browser: bool, f: &mut Found) {
    survey(|s| {
        // One open profile means that the whole program is open
        let busy: BTreeSet<&str> = s.apps.iter().filter(|a| a.browser == browser && a.open()).map(|a| a.name.as_str()).collect();
        for a in s.apps.iter().filter(|a| a.browser == browser) {
            if busy.contains(a.name.as_str()) { f.busy.insert(a.name.clone()); continue; }
            for c in if a.firefox { &FIREFOX[..] } else { &CACHES[..] } { let d = a.dir.join(c); if d.is_dir() { f.add(Some(d), 0, Only::All); } }
        }
    });
}
/// `app-1.2.3` folders beside an Update.exe, except the newest
fn versions(f: &mut Found) {
    let Some(d) = real(r"%LOCALAPPDATA%\") else { return };
    for (p, name) in folders(&d) {
        if !p.join("Update.exe").is_file() || HANDS_OFF.iter().any(|h| name.to_lowercase().contains(h)) { continue; }
        let mut l: Vec<(Vec<u64>, PathBuf)> = folders(&p).into_iter().filter_map(|(q, n)| Some((n.strip_prefix("app-")?.split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect(), q))).collect();
        l.sort();
        l.pop();
        // An exe that runs can't be opened for writing
        for (_, q) in l { if std::fs::read_dir(&q).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x == "exe") && std::fs::OpenOptions::new().write(true).open(e.path()).is_err()) { f.busy.insert(name.clone()); } else { f.add(Some(q), 0, Only::All); } }
    }
}
fn steam() -> (Option<PathBuf>, Vec<PathBuf>) {
    let Some(s) = reg::string(Hive::User, r"Software\Valve\Steam", "SteamPath").map(|s| PathBuf::from(s.replace('/', "\\"))) else { return (None, vec![]) };
    let l = std::fs::read_to_string(s.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default().lines().filter_map(|l| l.trim().strip_prefix("\"path\"").map(|l| PathBuf::from(l.trim().trim_matches('"').replace(r"\\", r"\")))).collect();
    (Some(s), l)
}

fn found(id: &str) -> Found {
    let mut f = Found::default();
    match id {
        "temp" => f.add(real(r"%LOCALAPPDATA%\Temp"), 24, Only::All),
        "wintemp" => f.add(real(r"%SystemRoot%\Temp"), 24, Only::All),
        "update" => f.add(real(r"%SystemRoot%\SoftwareDistribution\Download"), 240, Only::All),
        "delivery" => f.all(&[r"%SystemRoot%\ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache", r"%SystemRoot%\SoftwareDistribution\DeliveryOptimization"]),
        "dumps" => { for d in [r"%ProgramData%\Microsoft\Windows\WER\ReportArchive", r"%ProgramData%\Microsoft\Windows\WER\ReportQueue", r"%SystemRoot%\LiveKernelReports", r"%SystemRoot%\Minidump", r"%SystemRoot%\MEMORY.DMP"] { f.add(real(d), 24, Only::All); } }
        // Panther also has what is needed to go back after an upgrade
        "winlogs" => { for (d, only) in [(r"%SystemRoot%\Logs", Only::All), (r"%SystemRoot%\Panther", Only::Logs), (r"%ProgramData%\USOShared\Logs", Only::All)] { f.add(real(d), 168, only); } }
        "thumbs" => { for s in ["thumbcache_", "iconcache_"] { f.add(real(r"%LOCALAPPDATA%\Microsoft\Windows\Explorer"), 0, Only::Starts(s)); } }
        // Not TempState: Snipping Tool keeps recordings there that were never saved
        "winapps" => {
            f.all(&[r"%LOCALAPPDATA%\Microsoft\Windows\INetCache", r"%LOCALAPPDATA%\Microsoft\Terminal Server Client\Cache"]);
            for (p, n) in real(r"%LOCALAPPDATA%\Packages").map(|d| folders(&d)).unwrap_or_default() { if HANDS_OFF.iter().any(|h| n.to_lowercase().contains(h)) { continue; } for x in [r"AC\Temp", r"AC\INetCache"] { let d = p.join(x); if d.is_dir() { f.add(Some(d), 24, Only::All); } } }
        }
        "browsers" => caches(true, &mut f),
        "programs" => caches(false, &mut f),
        "logs" => survey(|s| for d in &s.logs { f.add(Some(d.clone()), 168, Only::Logs); }),
        "versions" => versions(&mut f),
        "chats" => {
            let packages = real(r"%LOCALAPPDATA%\Microsoft\WinGet\Packages").map(|d| folders(&d)).unwrap_or_default();
            let l: BTreeSet<PathBuf> = survey(|s| s.chats.clone()).into_iter().chain(packages.into_iter().map(|p| p.0.join("tdata"))).filter(|d| d.is_dir()).collect();
            for d in l { for (u, _) in folders(&d).into_iter().filter(|u| u.1.starts_with("user_data")) { for c in ["cache", "media_cache"] { let c = u.join(c); if held(&c.join("binlog")) { f.busy.insert(d.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().split('.').next_back().unwrap_or("Telegram").split('_').next().unwrap_or("Telegram").to_string()).unwrap_or_default()); } else { f.add(Some(c), 0, Only::All); } } } }
        }
        "launchers" => {
            if let (Some(s), _) = steam() { for x in [r"appcache\httpcache", "depotcache"] { f.add(Some(s.join(x)), 0, Only::All); } for x in ["logs", "dumps"] { f.add(Some(s.join(x)), 168, Only::All); } }
            let mut web: Vec<(&str, PathBuf)> = [("Steam", r"Steam\htmlcache"), ("Steam", r"Steam\htmlcache\Default"), ("Epic Games", r"EpicGamesLauncher\Saved\webcache"), ("EA", r"Electronic Arts\EA Desktop\cache"), ("Battle.net", r"Battle.net\Cache"), ("Battle.net", r"Battle.net\BrowserCaches"), ("Ubisoft", r"Ubisoft Game Launcher\cache"), ("GOG Galaxy", r"GOG.com\Galaxy\webcache")].into_iter().filter_map(|(n, p)| Some((n, real(&format!(r"%LOCALAPPDATA%\{p}"))?))).collect();
            for (p, n) in real(r"%LOCALAPPDATA%\EpicGamesLauncher\Saved").map(|d| folders(&d)).unwrap_or_default() { if n.starts_with("webcache_") { web.push(("Epic Games", p)); } }
            let open: BTreeSet<&str> = web.iter().filter(|(_, d)| in_use(d)).map(|w| w.0).collect();
            for (n, d) in web { if open.contains(n) { f.busy.insert(n.into()); } else if n == "Steam" { for c in CACHES { f.add(Some(d.join(c)), 0, Only::All); } } else { f.add(Some(d), 0, Only::All); } }
            for d in [r"%LOCALAPPDATA%\EpicGamesLauncher\Saved\Logs", r"%LOCALAPPDATA%\Riot Games\Riot Client\Logs", r"%LOCALAPPDATA%\VALORANT\Saved\Logs", r"%LOCALAPPDATA%\Roblox\logs", r"%APPDATA%\.minecraft\logs", r"%APPDATA%\.minecraft\crash-reports"] { f.add(real(d), 168, Only::All); }
        }
        "installers" => f.all(&[r"%SystemDrive%\NVIDIA\DisplayDriver", r"%SystemDrive%\AMD", r"%SystemDrive%\Intel\GFX", r"%ProgramData%\NVIDIA Corporation\Downloader", r"%ProgramData%\LGHUB\cache"]),
        "shader" => {
            f.all(&[r"%LOCALAPPDATA%\D3DSCache", r"%LOCALAPPDATA%\NVIDIA\DXCache", r"%LOCALAPPDATA%\NVIDIA\GLCache", r"%LOCALAPPDATA%\AMD\DxCache", r"%LOCALAPPDATA%\AMD\DxcCache", r"%LOCALAPPDATA%\AMD\VkCache", r"%LOCALAPPDATA%\Intel\ShaderCache"]);
            for l in steam().1 { f.add(Some(l.join(r"steamapps\shadercache")), 0, Only::All); }
        }
        "packages" => f.all(&[r"%LOCALAPPDATA%\npm-cache\_cacache", r"%LOCALAPPDATA%\pip\cache", r"%LOCALAPPDATA%\uv\cache", r"%LOCALAPPDATA%\Yarn\Cache", r"%LOCALAPPDATA%\pnpm-cache", r"%LOCALAPPDATA%\deno\gen", r"%LOCALAPPDATA%\go-build", r"%LOCALAPPDATA%\NuGet\v3-cache", r"%LOCALAPPDATA%\node-gyp\Cache", r"%LOCALAPPDATA%\electron\Cache", r"%USERPROFILE%\.bun\install\cache", r"%USERPROFILE%\.cargo\registry\cache", r"%USERPROFILE%\.cargo\registry\src", r"%USERPROFILE%\.gradle\caches", r"%USERPROFILE%\.nuget\packages"]),
        _ => {}
    }
    // These are cleaned with administrator rights. Anybody could put a link in the way.
    if needs_admin(id) { f.spots.retain(|s| reach::straight(&s.path)); }
    f
}
/// Only these are cleaned with administrator rights
pub fn needs_admin(id: &str) -> bool { PLACES.iter().any(|p| p.id == id && p.admin) }

fn walk(p: &Path, old: Option<SystemTime>, only: Only, act: &mut impl FnMut(&Path, u64)) {
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
        let Ok(m) = e.path().symlink_metadata() else { continue };
        if m.file_attributes() & 0x400 != 0 { continue; } // a link to somewhere else
        if m.is_dir() { walk(&e.path(), old, only, act); act(&e.path(), 0); }
        else if only.fits(&e.file_name().to_string_lossy()) && old.is_none_or(|o| m.modified().is_ok_and(|t| t < o)) { act(&e.path(), m.len()); }
    }
}
fn each(s: &Spot, mut act: impl FnMut(&Path, u64)) {
    let old = (s.hours > 0).then(|| SystemTime::now() - Duration::from_secs(s.hours * 3600));
    let Ok(m) = s.path.symlink_metadata() else { return };
    if m.file_attributes() & 0x400 != 0 { return; }
    if m.is_file() { if old.is_none_or(|o| m.modified().is_ok_and(|t| t < o)) { act(&s.path, m.len()); } } else { walk(&s.path, old, s.only, &mut act); }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Sum { /** `None`: only known afterwards */ pub bytes: Option<u64>, pub busy: Vec<String> }
fn windows_old() -> Vec<PathBuf> { ["Windows.old", "$Windows.~BT", "$Windows.~WS"].iter().filter_map(|n| real(&format!("%SystemDrive%\\{n}"))).filter(|d| d.is_dir()).collect() }
pub fn size(id: &str) -> Sum {
    let mut n = 0;
    match id {
        "bin" => { let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; let _ = unsafe { SHQueryRecycleBinW(None, &mut i) }; return Sum { bytes: Some(i.i64Size.max(0) as u64), busy: vec![] }; }
        "store" => return Sum::default(),
        "old" => { for d in windows_old() { walk(&d, None, Only::All, &mut |_, s| n += s); } return Sum { bytes: Some(n), busy: vec![] }; }
        _ => {}
    }
    let f = found(id);
    for s in &f.spots { each(s, |_, size| n += size); }
    Sum { bytes: Some(n), busy: f.busy.into_iter().collect() }
}
fn free() -> u64 { let mut n = 0; let d = real("%SystemDrive%").unwrap_or_default(); let _ = unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(d.as_os_str()), None, None, Some(&mut n)) }; n }
/// Bytes freed
pub fn clean(id: &str) -> u64 {
    let mut n = 0;
    match id {
        "bin" => { let had = size(id).bytes.unwrap_or(0); if cfg!(test) { return 0; } return if unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }.is_ok() { had } else { 0 }; }
        // Windows' own tools, they know what may go
        "store" | "old" => {
            if cfg!(test) || id == "old" && windows_old().is_empty() { return 0; }
            let had = free();
            let r = if id == "store" { special::run(&crate::sys::system("dism.exe"), "/Online /Cleanup-Image /StartComponentCleanup /NoRestart /Quiet") } else { special::run(&crate::sys::system("cleanmgr.exe"), "/autoclean") };
            if let Err(e) = r { crate::log(&format!("clean up {id}: {e}")); }
            return free().saturating_sub(had);
        }
        _ => {}
    }
    let f = found(id);
    n += wipe(&f);
    if id == "versions" { for p in f.spots.iter().filter_map(|s| reach::real(&s.path)) { reach::delete(&p); } }
    n
}
fn wipe(f: &Found) -> u64 {
    let mut n = 0;
    for s in &f.spots {
        // Real path of the place, known before anything in it is looked at. What does not lie below it by the time it is deleted stays.
        let Some(home) = reach::real(&s.path) else { continue };
        each(s, |p, size| if let Ok(r) = p.strip_prefix(&s.path) && reach::delete(&if r.as_os_str().is_empty() { home.clone() } else { home.join(r) }) { n += size; });
    }
    n
}

/// A file of the user, for looking through
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub path: PathBuf, pub size: u64, /** Days since the last change */ pub days: u64 }
/// Old installers and archives in Downloads
pub fn downloads(d: &Path) -> Vec<Item> {
    const KINDS: [&str; 14] = ["exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "iso", "img", "zip", "7z", "rar", "cab", "tar", "gz"];
    let mut l = vec![];
    gather(d, 1, &|p, size, days| size > 0 && days >= 14 && p.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k))), &mut l);
    l.sort_by_key(|i| std::cmp::Reverse(i.size));
    l
}
/// Large files anywhere in the user's folders, without AppData and what programs keep in dot folders
pub fn large(home: &Path) -> Vec<Item> {
    let mut l = vec![];
    for (d, n) in folders(home) { if n != "AppData" && !n.starts_with('.') { gather(&d, 12, &|_, size, _| size >= 200 << 20, &mut l); } }
    l.sort_by_key(|i| std::cmp::Reverse(i.size));
    l.truncate(200);
    l
}
fn gather(d: &Path, deep: u32, want: &dyn Fn(&Path, u64, u64) -> bool, out: &mut Vec<Item>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let Ok(m) = e.path().symlink_metadata() else { continue };
        // Links, system files, and files that are only in the cloud
        if m.file_attributes() & (0x400 | 0x4 | 0x1000 | 0x40_0000) != 0 { continue; }
        if m.is_dir() { if deep > 0 { gather(&e.path(), deep - 1, want, out); } continue; }
        let days = m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs() / 86_400);
        if want(&e.path(), m.len(), days) { out.push(Item { path: e.path(), size: m.len(), days }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-clean-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn put(p: PathBuf) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "x").unwrap(); }
    #[test]
    fn never_a_folder_of_the_user() {
        assert!(real("%NOT_THERE_AT_ALL%\\x").is_none() && real("C:\\Windows").is_none());
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        for p in ["", "Documents", "AppData", "Downloads"] { assert!(!fit(&home.join(p)), "{p}"); }
        assert!(!fit(Path::new(r"C:\")) && !fit(Path::new(r"C:\Users")) && fit(&home.join(r"AppData\Local\Temp")) && fit(Path::new(r"C:\NVIDIA\DisplayDriver")));
        let personal = ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music", "OneDrive"].map(|d| home.join(d));
        for p in PLACES { for s in found(p.id).spots { assert!(fit(&s.path) && personal.iter().all(|d| !s.path.starts_with(d)), "{}: {}", p.id, s.path.display()); let low = s.path.to_string_lossy().to_lowercase(); assert!(HANDS_OFF.iter().all(|h| !low.contains(h)), "{low}"); } }
    }
    #[test]
    fn links_are_not_followed_and_new_files_stay() {
        let d = made("links");
        put(d.join("outside/keep.txt")); put(d.join("a/new.txt"));
        let ok = crate::monkey::hidden("cmd").args(["/c", "mklink", "/J"]).arg(d.join("a").join("link")).arg(d.join("outside")).output().unwrap().status.success();
        let r = reach::real(&d).unwrap();
        assert!(reach::straight(&r.join(r"outside\keep.txt")) && !reach::straight(&r.join(r"a\link\keep.txt")));
        let mut seen = vec![];
        walk(&d.join("a"), None, Only::All, &mut |p, _| seen.push(p.to_path_buf()));
        assert!(ok && seen.len() == 1 && seen[0].ends_with("new.txt"), "{seen:?}");
        let mut old = 0;
        walk(&d.join("a"), Some(SystemTime::now() - Duration::from_secs(3600)), Only::All, &mut |_, _| old += 1);
        assert_eq!(old, 0);
        std::fs::remove_dir(d.join("a").join("link")).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Finds browsers and programs by what is in their folders, and leaves out wallets, chat histories and what is open
    #[test]
    fn knows_programs_by_their_folders() {
        let d = made("apps");
        for f in [r"Maker\Browser\User Data\Default\Code Cache\js\a", r"Maker\Browser\User Data\Default\Login Data", r"Fox\Profiles\abc.default\cache2\a", r"discord\GPUCache\a", r"discord\Cache\b", r"discord\Local Storage\c", r"discord\logs\a.log", r"Exodus\GPUCache\a", r"HexChat\logs\friend.log", r".purple\logs\friend.log", r"Tele\tdata\user_data\cache\binlog"] { put(d.join(f)); }
        let mut s = Survey::default();
        look(&d, &d, 5, &mut s);
        let mut l: Vec<(&str, bool, bool)> = s.apps.iter().map(|a| (a.name.as_str(), a.browser, a.firefox)).collect();
        l.sort();
        assert_eq!(l, [("Browser", true, false), ("Fox", true, true), ("discord", false, false)]);
        assert_eq!((s.logs.len(), s.chats.len()), (1, 1), "{:?}", s.logs);
        let a = s.apps.iter().find(|a| a.name == "discord").unwrap();
        assert!(!a.open());
        let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(a.dir.join("lockfile")).unwrap();
        assert!(a.open(), "a program that is open is left alone");
        drop(lock);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Deletes what is meant and nothing beside it, and a file in use stays
    #[test]
    fn deletes_only_what_was_found() {
        let d = made("wipe");
        for f in [r"Cache\a", r"Cache\deep\b", r"Cache\used", r"Cookies", r"logs\old.log", r"logs\friend.txt", r"logs\new.log", "one.dmp"] { put(d.join(f)); }
        for f in [r"logs\old.log", r"logs\friend.txt"] { std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(SystemTime::now() - Duration::from_secs(9 * 86_400)).unwrap(); }
        let used = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.join(r"Cache\used")).unwrap();
        let mut f = Found::default();
        f.add(Some(d.join("Cache")), 0, Only::All); f.add(Some(d.join("logs")), 168, Only::Logs); f.add(Some(d.join("one.dmp")), 0, Only::All); f.add(Some(d.join("missing")), 0, Only::All);
        assert_eq!(wipe(&f), 4, "a, b, old.log and one.dmp, one byte each");
        drop(used);
        let mut left = vec![];
        walk(&d, None, Only::All, &mut |p, s| if s > 0 { left.push(p.strip_prefix(&d).unwrap().to_string_lossy().to_string()) });
        left.sort();
        assert_eq!(left, [r"Cache\used", "Cookies", r"logs\friend.txt", r"logs\new.log"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// While the cleaner is at work, a folder becomes a link to somewhere else
    #[test]
    fn a_link_that_appears_meanwhile_costs_nothing() {
        let d = made("swap");
        for f in [r"Cache\one\a", r"theirs\a"] { put(d.join(f)); }
        let f = Found { spots: vec![Spot { path: d.join("Cache"), hours: 0, only: Only::All }], ..Default::default() };
        let home = reach::real(&f.spots[0].path).unwrap();
        std::fs::remove_file(d.join(r"Cache\one\a")).unwrap(); std::fs::remove_dir(d.join(r"Cache\one")).unwrap();
        assert!(crate::monkey::hidden("cmd").args(["/c", "mklink", "/J"]).arg(d.join(r"Cache\one")).arg(d.join("theirs")).output().unwrap().status.success());
        // What the walk had found before
        assert!(d.join(r"Cache\one\a").is_file() && !reach::delete(&home.join(r"one\a")));
        assert_eq!(wipe(&f), 0);
        assert!(d.join(r"theirs\a").is_file());
        std::fs::remove_dir(d.join(r"Cache\one")).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn only_logs_are_logs() { for (n, w) in [("a.log", true), ("a.log.1", true), ("main.LOG", true), ("crash.dmp", true), ("log.old", true), ("friend.txt", false), ("catalog.db", false), ("notes.old", false)] { assert_eq!(Only::Logs.fits(n), w, "{n}"); } }
    #[test]
    fn lists_what_could_go_and_touches_nothing() {
        let d = made("review");
        for f in ["setup.exe", "photo.jpg", "book.pdf", r"in\old.zip", r"in\deep\er\far.zip"] { put(d.join(f)); }
        let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
        for f in ["setup.exe", "photo.jpg", "book.pdf", r"in\old.zip"] { std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(old).unwrap(); }
        put(d.join("new.exe"));
        let l = downloads(&d);
        assert_eq!(l.iter().map(|i| i.path.file_name().unwrap().to_string_lossy().to_string()).collect::<BTreeSet<_>>(), ["setup.exe", "old.zip"].map(String::from).into(), "photos and documents are never listed");
        assert!(l.iter().all(|i| i.days >= 39) && d.join("setup.exe").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Read only: what this PC could free
    #[test]
    #[ignore = "looks through this PC"]
    fn on_this_pc() {
let all = Instant::now(); for p in PLACES { let t = Instant::now(); let s = size(p.id); println!("{:>9} {:12} {:5.1} s  open: {:?}", s.bytes.map_or("?".into(), |b| format!("{} MB", b >> 20)), p.id, t.elapsed().as_secs_f32(), s.busy); } println!("{:.0} s", all.elapsed().as_secs_f32()); }
}
