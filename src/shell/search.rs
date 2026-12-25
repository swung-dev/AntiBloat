//! What the launcher finds: apps, pages of the Windows settings, files.
use super::FOUND;
use crate::ui::win;
use std::{collections::VecDeque, path::PathBuf, sync::atomic::{AtomicU64, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, System::{Com::CoTaskMemFree, DataExchange::COPYDATASTRUCT}, UI::{Shell::*, WindowsAndMessaging::*}},
    core::w,
};

pub struct Found { pub query: String, pub files: Vec<(String, String, bool)> } // name, whole path, folder

/// How well `q` (small letters) fits `name`. Higher is better, 0 is not at all.
pub fn score(name: &str, q: &str) -> u32 {
    let n = name.to_lowercase();
    if q.is_empty() { return 0; }
    if n == q { return 1000; }
    if n.starts_with(q) { return 900 - n.len().min(200) as u32; }
    let words = || n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    if words().any(|w| w.starts_with(q)) { return 650 - n.len().min(200) as u32; }
    if q.chars().count() > 1 && words().filter_map(|w| w.chars().next()).collect::<String>().starts_with(q) { return 430; } // vsc: Visual Studio Code
    if n.contains(q) { return 400 - n.len().min(200) as u32; }
    if q.contains(' ') && q.split(' ').all(|p| n.contains(p)) { return 180; }
    // The letters in this order, with little between them: spotfy
    let mut left = q.chars().peekable();
    let (mut gaps, mut begun) = (0, false);
    for c in n.chars() { if left.peek() == Some(&c) { left.next(); begun = true; } else if begun && left.peek().is_some() { gaps += 1; } }
    if left.peek().is_none() && q.chars().count() > 2 && gaps <= 3 { 90 - gaps * 10 } else { 0 }
}

/// Short names people type for an app, and what to look for instead.
const SHORT: &[(&str, &str)] = &[
    ("ps", "powershell"), ("pwsh", "powershell"), ("wt", "terminal"), ("tm", "task manager"), ("cp", "control panel"), ("reg", "registry editor"), ("fe", "file explorer"), ("calc", "calculator"), ("np", "notepad"),
    ("ss", "snipping tool"), ("screenshot", "snipping tool"), ("msstore", "microsoft store"), ("npp", "notepad++"), ("n++", "notepad++"), ("vs", "visual studio"), ("vsc", "visual studio code"), ("vscode", "visual studio code"),
    ("gc", "google chrome"), ("ff", "firefox"), ("dc", "discord"), ("wa", "whatsapp"), ("wsp", "whatsapp"), ("tg", "telegram"), ("ts", "teamspeak"), ("ts3", "teamspeak 3"), ("yt", "youtube"),
    ("ps", "photoshop"), ("ai", "illustrator"), ("ae", "after effects"), ("pr", "premiere"), ("lr", "lightroom"), ("xl", "excel"), ("xls", "excel"), ("ppt", "powerpoint"), ("doc", "word"), ("ol", "outlook"),
    ("lol", "league of legends"), ("cs", "counter-strike"), ("cs2", "counter-strike"), ("csgo", "counter-strike"), ("mc", "minecraft"), ("gta", "grand theft auto"), ("rdr", "red dead"), ("rdr2", "red dead"), ("rl", "rocket league"),
    ("fn", "fortnite"), ("r6", "rainbow six"), ("cod", "call of duty"), ("wow", "world of warcraft"), ("ow", "overwatch"), ("rbx", "roblox"), ("bs", "bluestacks"),
];
/// The file name of a program without its ending, in small letters. Empty for an app that has no file.
pub fn stem(path: &str) -> String { path.rsplit_once('\\').and_then(|p| p.1.rsplit_once('.')).map(|f| f.0.to_lowercase()).unwrap_or_default() }
fn by_file(stem: &str, q: &str) -> u32 { let q = q.strip_suffix(".exe").unwrap_or(q); if stem.is_empty() || q.is_empty() { 0 } else if stem == q { 950 } else if q.len() > 1 && stem.starts_with(q) { 660 } else { 0 } }
/// How well `q` fits an app: by its name, by a short name, or by the file of its program. That one is the same in every language: cmd.
/// `target`: where its shortcut leads. Weaker, as many shortcuts lead to the same program.
pub fn app(name: &str, id: &str, target: &str, q: &str) -> u32 {
    let short = SHORT.iter().filter(|s| s.0 == q).map(|s| score(name, s.1)).filter(|s| *s > 400).max().map_or(0, |s| 900 + s / 25);
    score(name, q).max(short).max(by_file(&stem(id), q)).max(by_file(&stem(target), q) * 2 / 3)
}

/// Tools of Windows that are not in the list of apps: name, file, and words that mean them.
const TOOLS: &[(&str, &str, &str)] = &[
    ("Device Manager", "devmgmt.msc", "drivers hardware"), ("Disk Management", "diskmgmt.msc", "partition format"), ("Programs and Features", "appwiz.cpl", "uninstall add remove"), ("Network Connections", "ncpa.cpl", "adapter ethernet"),
    ("System Properties", "sysdm.cpl", "computer name domain"), ("Advanced System Settings", "SystemPropertiesAdvanced.exe", "environment variables path"), ("System Restore", "rstrui.exe", "restore point"), ("Windows Features", "optionalfeatures.exe", "hyper-v sandbox"),
    ("DirectX Diagnostic Tool", "dxdiag.exe", "graphics"), ("About Windows", "winver.exe", "version build"), ("Group Policy Editor", "gpedit.msc", "policies"), ("Power Options", "powercfg.cpl", "plan"), ("Sound Devices", "mmsys.cpl", "recording playback audio"),
    ("Mouse Properties", "main.cpl", "pointer cursor"), ("Internet Options", "inetcpl.cpl", "proxy"), ("Game Controllers", "joy.cpl", "gamepad joystick"), ("Certificates", "certmgr.msc", ""), ("Remote Desktop Connection", "mstsc.exe", "rdp"),
];
/// Those this edition of Windows has and `q` fits: how well, name, whole path.
pub fn tools(q: &str) -> Vec<(u32, &'static str, String)> {
    static HERE: std::sync::LazyLock<Vec<(&str, String, &str)>> = std::sync::LazyLock::new(|| {
        let dir = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32");
        TOOLS.iter().map(|t| (t.0, dir.join(t.1), t.2)).filter(|t| t.1.exists()).map(|t| (t.0, t.1.to_string_lossy().to_string(), t.2)).collect()
    });
    HERE.iter().map(|(name, path, words)| {
        let whole = path.to_lowercase().ends_with(&format!("\\{q}"));
        let word = q.len() > 2 && words.split(' ').any(|w| w.starts_with(q));
        (score(name, q).saturating_sub(30).max(by_file(&stem(path), q)).max(if whole { 950 } else { 0 }).max(if word { 290 } else { 0 }), *name, path.clone())
    }).filter(|t| t.0 > 0).collect()
}

pub const SETTINGS: &[(&str, &str, &str)] = &[
    ("Display", "display", "resolution scale monitor brightness"), ("Night light", "nightlight", "blue"), ("Sound", "sound", "audio speaker microphone volume"), ("Volume mixer", "apps-volume", "audio"),
    ("Notifications", "notifications", "toast"), ("Focus", "quiethours", "do not disturb"), ("Power and battery", "powersleep", "sleep energy"), ("Storage", "storagesense", "disk space"),
    ("Multitasking", "multitasking", "snap desktops"), ("Projecting", "project", "screen"), ("Remote desktop", "remotedesktop", ""), ("Clipboard", "clipboard", "history"), ("About this PC", "about", "name version specs"),
    ("Bluetooth and devices", "bluetooth", "headphones"), ("Printers and scanners", "printers", ""), ("Mouse", "mousetouchpad", "pointer"), ("Touchpad", "devices-touchpad", ""), ("Typing", "typing", "keyboard"), ("USB", "usb", ""), ("AutoPlay", "autoplay", ""),
    ("Network and internet", "network", "status"), ("Wi-Fi", "network-wifi", "wlan"), ("Ethernet", "network-ethernet", "lan"), ("VPN", "network-vpn", ""), ("Proxy", "network-proxy", ""), ("Mobile hotspot", "network-mobilehotspot", ""), ("Aeroplane mode", "network-airplanemode", "flight airplane"),
    ("Background", "personalization-background", "wallpaper"), ("Colours", "colors", "dark accent colors"), ("Themes", "themes", ""), ("Lock screen", "lockscreen", ""), ("Fonts", "fonts", ""),
    ("Installed apps", "appsfeatures", "uninstall programs"), ("Default apps", "defaultapps", "browser"), ("Startup apps", "startupapps", "autostart"), ("Optional features", "optionalfeatures", ""),
    ("Your account", "yourinfo", ""), ("Sign-in options", "signinoptions", "password pin hello"), ("Date and time", "dateandtime", "clock zone"), ("Language and region", "regionlanguage", ""),
    ("Game Mode", "gaming-gamemode", ""), ("Captures", "gaming-gamedvr", "record"), ("Accessibility", "easeofaccess", "magnifier narrator contrast"), ("Privacy", "privacy", "permissions"), ("Camera access", "privacy-webcam", "webcam"), ("Microphone access", "privacy-microphone", ""), ("Location", "privacy-location", ""),
    ("Windows Update", "windowsupdate", ""), ("Update history", "windowsupdate-history", ""), ("Windows Security", "windowsdefender", "antivirus defender firewall"), ("Recovery", "recovery", "reset"), ("Troubleshoot", "troubleshoot", ""), ("For developers", "developers", ""),
];

static TURN: AtomicU64 = AtomicU64::new(0);
/// Ends a search that still runs.
pub fn cancel() { TURN.fetch_add(1, Relaxed); }

pub fn everything() -> Option<HWND> { unsafe { FindWindowW(w!("EVERYTHING_TASKBAR_NOTIFICATION"), None).ok() } }
pub const ANSWER: usize = 0x4142;

/// Asks Everything, whose answer comes to `h` as `WM_COPYDATA`. `false`: it is not there.
pub fn ask(h: HWND, text: &str, most: u32) -> bool {
    let Some(e) = everything() else { return false };
    // reply window, reply sign, flags, offset, most, text
    let mut b: Vec<u8> = [h.0 as usize as u32, ANSWER as u32, 0, 0, most].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    b.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    let c = COPYDATASTRUCT { dwData: 2, cbData: b.len() as u32, lpData: b.as_ptr() as _ };
    let mut r = 0;
    unsafe { SendMessageTimeoutW(e, WM_COPYDATA, WPARAM(h.0 as usize), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 300, Some(&mut r)); }
    r != 0
}

/// Asks Everything if it is there, otherwise looks through the user's own folders. The answer comes to `h`: `WM_COPYDATA` or `FOUND`.
pub fn files(h: HWND, query: &str) {
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    if query.chars().count() < 2 { return; }
    if ask(h, &format!("{query} !node_modules !\\.git\\ !\\AppData\\ !\\Windows\\WinSxS\\ !$Recycle.Bin"), 40) { return; }
    let (h, query) = (h.0 as isize, query.to_string());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120)); // still typing
        let old = || TURN.load(Relaxed) != turn;
        let words: Vec<String> = query.to_lowercase().split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
        let mut todo: VecDeque<PathBuf> = folders().into();
        let (mut hits, since) = (vec![], Instant::now());
        while let Some(d) = todo.pop_front() {
            if old() { return; }
            if hits.len() >= 60 || since.elapsed() > Duration::from_secs(4) { break; }
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let (name, Ok(kind)) = (e.file_name().to_string_lossy().to_string(), e.file_type()) else { continue };
                let low = name.to_lowercase();
                if words.iter().all(|w| low.contains(w)) { hits.push((score(&name, &words.join(" ")), name, e.path().to_string_lossy().to_string(), kind.is_dir())); }
                if kind.is_dir() && !kind.is_symlink() && !low.starts_with('.') && !matches!(low.as_str(), "node_modules" | "target" | "appdata" | "$recycle.bin") { todo.push_back(e.path()); }
            }
        }
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        let files = hits.into_iter().take(40).map(|(_, n, p, d)| (n, p, d)).collect();
        if !old() { win::post(HWND(h as _), FOUND, Box::into_raw(Box::new(Found { query, files })) as usize, 0); }
    });
}

fn folders() -> Vec<PathBuf> {
    [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(|id| unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }).collect()
}

/// How many files Everything has found in all.
pub fn total(c: &COPYDATASTRUCT) -> usize {
    if c.dwData != ANSWER || c.cbData < 12 || c.lpData.is_null() { return 0; }
    unsafe { std::ptr::read_unaligned((c.lpData as *const u32).add(2)) as usize }
}

/// Reads the answer of Everything. The numbers in it come from another program, so none is trusted.
pub fn answer(c: &COPYDATASTRUCT) -> Vec<(String, String, bool)> {
    if c.dwData != ANSWER || c.lpData.is_null() { return vec![]; }
    let b = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
    let n = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
    let s = |at: usize| -> Option<String> { let u: Vec<u16> = b.get(at..)?.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).take_while(|c| *c != 0).collect(); Some(String::from_utf16_lossy(&u)) };
    (0..n(20).unwrap_or(0).min(2000)).filter_map(|i| {
        let at = 28 + i * 12;
        let (name, path) = (s(n(at + 4)?)?, s(n(at + 8)?)?);
        Some((name.clone(), format!("{path}\\{name}"), n(at)? & 1 != 0))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn better_matches_come_first() {
        let best = |q: &str, l: &[&str]| l.iter().max_by_key(|n| score(n, q)).unwrap().to_string();
        assert_eq!(best("vis", &["Television", "Visual Studio Code", "Notes"]), "Visual Studio Code");
        assert_eq!(best("code", &["Visual Studio Code", "Barcode Reader"]), "Visual Studio Code");
        assert_eq!(best("vsc", &["Visual Studio Code", "Discord"]), "Visual Studio Code");
        assert!(score("Spotify", "spotfy") > 0);
        assert_eq!(score("Notepad", "xyz"), 0);
    }
    #[test]
    fn short_names() {
        // As Windows gives them: name, id, target
        let l = [("Command Prompt", r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", ""), ("Eingabeaufforderung", r"{1AC14E77}\cmd.exe", ""), ("Git CMD", "Microsoft.AutoGenerated.{1}", r"c:\program files\git\git-cmd.exe"), ("Task Manager", "Microsoft.AutoGenerated.{2}", r"c:\windows\system32\taskmgr.exe"),
            ("Registry Editor", r"{F38BF404}\regedit.exe", ""), ("Windows PowerShell", r"{1AC14E77}\WindowsPowerShell\v1.0\powershell.exe", ""), ("PSFTP", r"{6D809377}\PuTTY\psftp.exe", ""), ("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", ""),
            ("Visual Studio Code", "Microsoft.VisualStudioCode", ""), ("Visual Studio Installer", "Microsoft.VisualStudio.Installer", ""), ("Discord", "com.squirrel.Discord.Discord", ""), ("Control Panel", "Microsoft.Windows.ControlPanel", ""), ("Snipping Tool", "Microsoft.ScreenSketch!App", "")];
        let best = |q: &str| l.iter().rev().max_by_key(|a| app(a.0, a.1, a.2, q)).unwrap().0;
        for (q, want) in [("cmd", "Command Prompt"), ("cmd.exe", "Command Prompt"), ("cm", "Command Prompt"), ("taskmgr", "Task Manager"), ("tm", "Task Manager"), ("regedit", "Registry Editor"), ("regedi", "Registry Editor"), ("ps", "Windows PowerShell"), ("psftp", "PSFTP"), ("wt", "Terminal"), ("vscode", "Visual Studio Code"), ("dc", "Discord"), ("cp", "Control Panel"), ("screenshot", "Snipping Tool"), ("git cmd", "Git CMD")] { assert_eq!(best(q), want, "{q}"); }
        assert_eq!(app("Eingabeaufforderung", r"{1AC14E77}\cmd.exe", "", "cmd"), 950, "in every language");
        assert_eq!(app("Notepad", "", "", "cmd"), 0);
        for (q, want) in [("devmgmt", "Device Manager"), ("ncpa.cpl", "Network Connections"), ("winver", "About Windows"), ("environment", "Advanced System Settings")] { assert_eq!(tools(q).into_iter().max_by_key(|t| t.0).map(|t| t.1), Some(want), "{q}"); }
        assert!(tools("").is_empty() && tools("\\").is_empty());
    }
    /// What short names find on this PC.
    #[test]
    #[ignore = "only looks"]
    fn on_this_pc() {
        unsafe { let _ = windows::Win32::System::Ole::OleInitialize(None); }
        let l = crate::sys::apps::all();
        for q in ["cmd", "ps", "wt", "tm", "taskmgr", "regedit", "cp", "vscode", "vs", "dc", "ts", "tg", "wa", "obs", "rbx", "calc", "np", "msconfig", "eventvwr", "mstsc", "devmgmt", "dxdiag", "services", "fe", "ss", "c", "cm"] { println!("{q:10} {}", crate::shell::launcher::best_names(&l, q).join(", ")); }
    }
    #[test]
    fn a_broken_answer_does_no_harm() {
        let mut b = [0u8; 40];
        b[20..24].copy_from_slice(&9999u32.to_le_bytes());
        b[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        let c = COPYDATASTRUCT { dwData: ANSWER, cbData: 40, lpData: b.as_ptr() as _ };
        assert!(answer(&c).len() <= 1);
    }
}
