//! While a game is in front, the programs behind it step back, and Windows gives full power. As soon as something else is in front, all of it goes back.
//! Never touched: the game, what lies in its folder, what started it, the folder that lies in, and what the game starts, launchers, voice chat, programs that record or stream, services, Windows' own programs, whatever runs as administrator, and programs that are heard.
use crate::{config::{self, cfg}, debloat::{facts, quiet}, sys::{audio, kinds, procs::{self, Lister, Raw}, windows as open}, ui::win};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, sync::{Condvar, Mutex}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{Com::*, LibraryLoader::*, Power::*, Threading::*}, UI::Shell::*}, core::{GUID, PCSTR, s, w}};

/// How a program was before
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Stood { id: u32, born: i64, level: u32, /** Control and state of the power throttling */ eco: (u32, u32), memory: u32 }
/// Written before anything is changed, so that the next start can put it back after a crash
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Note { programs: Vec<Stood>, /** Power mode, see `MODES` */ power: Option<usize> }
/// For the settings: what the boost did the last time
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Last { pub game: String, pub minutes: u64, pub programs: usize, pub power: bool }

/// Beginnings of file names: input, sound, recording, overlays, streaming, VR, and what guards a game. They work for the game.
const BESIDE: &[&str] = &[
    "vgtray", "vgc", "easyanticheat", "beservice", "faceit", "gameoverlayui", "obs", "streamlabs", "xsplit", "medal", "bandicam", "nvidia", "nvcontainer", "nvsphelper", "amdrs", "radeon", "rtss", "msiafterburner", "capframex", "presentmon",
    "voicemeeter", "voicemod", "soundpad", "steelseries", "nahimic", "wavelink", "equalizer", "lghub", "logi", "razer", "rz", "icue", "corsair", "armoury", "ds4windows", "rewasd", "joytokey", "joyshock", "antimicro", "x360ce", "autohotkey", "inputmapper", "powertoys",
    "parsec", "sunshine", "moonlight", "steamvr", "vrserver", "vrcompositor", "vrmonitor", "ovr", "oculus", "virtualdesktop",
];
/// Voice chat, also while nobody speaks and with the sound off, more programs that record or stream, and launchers with their windows, which hold the overlay and the friends
const STAY: &[&str] = &[
    "discord", "hcord", "vesktop", "legcord", "teamspeak", "ts3client", "ts5client", "mumble", "ventrilo", "teams", "ms-teams", "zoom", "skype", "slack", "webex", "guilded", "element", "signal", "telegram", "whatsapp", "viber", "krisp",
    "twitchstudio", "prismlive", "prism live", "vmix", "action", "fraps", "dxtory", "overwolf", "outplayed", "sharex", "screenrec", "camtasia", "ffmpeg", "elgato", "streamdeck", "stream deck", "camerahub", "4kcapture", "droidcam", "ivcam", "iriun", "vtube", "vseeface", "warudo", "opentrack", "trackir", "gamebar", "xboxgamebar", "gamecapture",
    "steam", "epicgames", "epicwebhelper", "eadesktop", "eabackground", "ealauncher", "ealocal", "origin", "riotclient", "riot client", "battle.net", "blizzard", "ubisoft", "uplay", "upc.", "galaxyclient", "gog", "rockstar", "socialclub", "launcher", "xboxpcapp", "xboxapp", "gamingservices", "gamelaunch", "playnite", "itch", "minecraft", "roblox", "wargaming", "faceit", "bethesda", "amazon games",
];
pub fn beside(name: &str) -> bool { BESIDE.iter().any(|b| name.starts_with(b)) }
const BACK: PROCESS_CREATION_FLAGS = BELOW_NORMAL_PRIORITY_CLASS;
/// How often it looks for programs that came later or are heard by now
const EVERY: Duration = Duration::from_secs(20);

fn file() -> PathBuf { config::home().join("boost.json") }
fn last_file() -> PathBuf { config::home().join("boost-last.json") }
fn save(n: &Note) -> bool { std::fs::create_dir_all(config::home()).is_ok() && serde_json::to_vec(n).is_ok_and(|t| config::write_whole(&file(), &t).is_ok()) }
pub fn last() -> Option<Last> { std::fs::read_to_string(last_file()).ok().and_then(|t| serde_json::from_str(&t).ok()) }


/// `path` in lower case. `fills`: covers its screen. `alone`: Windows says that Direct3D has the screen for itself. `seen`: games that Windows knows. `own`: file names the user added.
pub fn is_game(path: &str, fills: bool, alone: bool, seen: &[String], own: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or("");
    if name.is_empty() { return false; }
    if own.split(',').map(|n| n.trim().to_lowercase()).any(|n| !n.is_empty() && (n == name || name.strip_suffix(".exe") == Some(&n))) { return true; }
    let kind = kinds::KINDS.get(kinds::guess("", name.trim_end_matches(".exe"), path)).map_or("", |k| k.0);
    if matches!(kind, "web" | "chat" | "media" | "windows") || path.contains(r"\hyper") { return false; }
    seen.iter().any(|s| s == path) || fills && (kind == "games" || alone)
}
/// The game in this window, as a path in lower case. `fills`: it covers its screen.
pub fn game(h: HWND, fills: bool) -> Option<String> {
    // Without opening the game, which its anti-cheat may refuse
    let path = procs::path_of(open::process_of(h)).to_lowercase();
    let alone = fills && unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN);
    (!path.is_empty() && is_game(&path, fills, alone, &facts::games(), cfg().get("boost_apps"))).then_some(path)
}
/// Called when another window is in front or it changes its size
pub fn look(h: HWND, fills: bool) {
    thread_local!(static SEEN: std::cell::Cell<(isize, bool, bool, bool)> = const { std::cell::Cell::new((0, false, false, false)) });
    let c = cfg();
    let now = (h.0 as isize, fills, c.on("boost"), c.clip.replay);
    if crate::DRY || SEEN.replace(now) == now { return; }
    let game = if now.2 || now.3 { game(h, fills) } else { None };
    if now.3 && game.is_some() { crate::hclip::wake(); }
    front(game.filter(|_| now.2));
}


struct Want { game: Option<String>, /** The thread is there */ runs: bool }
static WANT: Mutex<Want> = Mutex::new(Want { game: None, runs: false });
static TURN: Condvar = Condvar::new();
fn front(game: Option<String>) {
    let Ok(mut w) = WANT.lock() else { return };
    if w.game == game { return; }
    w.game = game;
    if w.game.is_some() && !w.runs { w.runs = true; std::thread::spawn(work); }
    TURN.notify_all();
}
/// `false`: something else is in front before the time is over
fn stays(game: &str, time: Duration) -> bool { WANT.lock().is_ok_and(|w| TURN.wait_timeout_while(w, time, |w| w.game.as_deref() == Some(game)).is_ok_and(|r| r.1.timed_out())) }
/// Only there while a game is in front
fn work() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    loop {
        let game = { let Ok(mut w) = WANT.lock() else { return }; let g = w.game.clone(); w.runs = g.is_some(); g };
        let Some(game) = game else { break };
        // A short look at it is not worth the change
        if !stays(&game, Duration::from_secs(4)) { continue; }
        let (began, mut note, mut most) = (Instant::now(), Note::default(), 0);
        note.power = full_power();
        crate::fox::rest(true);
        loop { step(&game, &mut note); most = most.max(note.programs.len()); if !stays(&game, EVERY) { break; } }
        let l = Last { game: crate::sys::apps::name_of(&game), minutes: began.elapsed().as_secs() / 60, programs: most, power: note.power.is_some() };
        back(&note);
        crate::fox::rest(false);
        if l.minutes > 0 { let _ = std::fs::write(last_file(), serde_json::to_string(&l).unwrap_or_default()); }
    }
    unsafe { CoUninitialize(); }
}
/// The shell closes: waits until everything is as it was
pub fn end() {
    front(None);
    let t = Instant::now();
    while WANT.lock().is_ok_and(|w| w.runs) && t.elapsed() < Duration::from_secs(3) { std::thread::sleep(Duration::from_millis(20)); }
}
/// After a crash
pub fn mend() {
    crate::fox::rest(false);
    let Some(n) = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str::<Note>(&t).ok()) else { return };
    back(&n);
    if !crate::DRY { crate::log(&format!("boost: {} programs put back from the last time", n.programs.len())); }
}


/// Whether a program steps back. `path` in lower case, `homes`: folders of the game and of what started it, `loud`: paths of the programs that play or record sound
fn may(p: &Raw, path: &str, homes: &[String], session: u32, windows: &str, loud: &HashSet<String>) -> bool {
    let name = p.name.to_lowercase();
    p.id > 4 && p.session == session && quiet::may(&name) && !path.is_empty() && !path.starts_with(windows) && !homes.iter().any(|h| path.starts_with(h.as_str())) && !loud.contains(path) && !beside(&name) && !STAY.iter().any(|b| name.starts_with(b) || *b == "launcher" && name.contains(b))
}
/// The folder of a program with a backslash at its end. `None`: one that many programs share, such as Program Files itself or a drive.
fn home(path: &str) -> Option<String> { let (d, _) = path.rsplit_once('\\')?; (d.matches('\\').count() > 0 && !matches!(d.rsplit('\\').next(), Some("program files" | "program files (x86)" | "desktop" | "downloads"))).then(|| format!(r"{d}\")) }
/// The game, what started it, and what it has started: a launcher or web pages in the game are often in other folders
fn family(all: &[Raw], game: impl Fn(&Raw) -> bool) -> HashSet<u32> {
    let mut down: Vec<&Raw> = all.iter().filter(|p| game(p)).collect();
    let mut l: HashSet<u32> = down.iter().map(|p| p.id).collect();
    for p in &down {
        let mut at = *p;
        // A number can belong to a later program by now
        while let Some(up) = all.iter().find(|o| o.id == at.parent && o.born <= at.born) { if !l.insert(up.id) { break; } at = up; }
    }
    while let Some(p) = down.pop() { down.extend(all.iter().filter(|c| c.parent == p.id && c.born >= p.born && l.insert(c.id))); }
    l
}
fn step(game: &str, note: &mut Note) {
    let all = Lister::default().read();
    let me = std::process::id();
    let Some(session) = all.iter().find(|p| p.id == me).map(|p| p.session) else { return };
    let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase() + r"\";
    let loud = audio::heard();
    let family = family(&all, |p| game.ends_with(&p.name.to_lowercase()) && procs::path_of(p.id).to_lowercase() == game);
    // A launcher has helpers beside it. Windows starts many games by itself, and its folder is left alone anyway.
    let mut homes: Vec<String> = family.iter().filter_map(|id| home(&procs::path_of(*id).to_lowercase())).filter(|h| !h.starts_with(&windows)).chain(home(game)).collect();
    homes.sort();
    homes.dedup();
    let was = note.clone();
    // Somebody called: that program is needed again
    let (stay, again): (Vec<Stood>, Vec<Stood>) = std::mem::take(&mut note.programs).into_iter().partition(|s| !loud.contains(&procs::path_of(s.id).to_lowercase()));
    note.programs = stay;
    let new: Vec<Stood> = all.iter().filter(|p| !crate::DRY || p.parent == me /* a test only touches what it has started */).filter(|p| note.programs.iter().all(|s| (s.id, s.born) != (p.id, p.born)) && !family.contains(&p.id) && may(p, &procs::path_of(p.id).to_lowercase(), &homes, session, &windows, &loud)).filter_map(|p| stands(p.id, p.born)).collect();
    note.programs.extend(new.iter().cloned());
    // Without the note there is no way back. The disk is left alone when nothing has changed.
    if *note != was && !save(note) { note.programs.retain(|s| !new.contains(s)); } else { for s in &new { lower(s); } }
    for s in &again { raise(s); }
}
fn back(n: &Note) {
    for s in &n.programs { raise(s); }
    strays(n);
    if let Some(m) = n.power { give_power(m); }
    let _ = std::fs::remove_file(file());
}

fn state<T: Default>(h: HANDLE, what: PROCESS_INFORMATION_CLASS, v: &mut T) -> bool { unsafe { GetProcessInformation(h, what, v as *mut T as _, size_of::<T>() as u32) }.is_ok() }
fn change<T>(h: HANDLE, what: PROCESS_INFORMATION_CLASS, v: &T) { unsafe { let _ = SetProcessInformation(h, what, v as *const T as _, size_of::<T>() as u32); } }
/// The same program, not another one that got its number
fn same(id: u32, born: i64) -> Option<procs::Open> {
    let h = procs::open(id, PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut at, mut a, mut b, mut c) = Default::default();
    unsafe { GetProcessTimes(h.0, &mut at, &mut a, &mut b, &mut c) }.ok()?;
    ((at.dwHighDateTime as i64) << 32 | at.dwLowDateTime as i64 == born).then_some(h)
}
/// `None`: not allowed, critical, or somebody has chosen a priority for it
fn stands(id: u32, born: i64) -> Option<Stood> {
    let h = same(id, born)?;
    if h.critical() || unsafe { GetPriorityClass(h.0) } != NORMAL_PRIORITY_CLASS.0 { return None; }
    Some(Stood { id, born, level: NORMAL_PRIORITY_CLASS.0, eco: throttling(h.0)?, memory: remembers(h.0)? })
}
fn set(h: HANDLE, level: PROCESS_CREATION_FLAGS, eco: (u32, u32), memory: MEMORY_PRIORITY) {
    unsafe { let _ = SetPriorityClass(h, level); }
    throttle(h, eco);
    change(h, ProcessMemoryPriority, &MEMORY_PRIORITY_INFORMATION { MemoryPriority: memory });
}
/// The game goes first at the processor, the program runs on the slower cores, and Windows takes its memory first when it gets short
fn lower(s: &Stood) { if let Some(h) = same(s.id, s.born) { set(h.0, BACK, slow(s.eco), MEMORY_PRIORITY_LOW); } }
/// Each of the three goes back on its own, and only if it is still as `lower` left it: browsers change the priority of their processes themselves
fn raise(s: &Stood) {
    let Some(h) = same(s.id, s.born) else { return };
    let (level, eco, memory) = (unsafe { GetPriorityClass(h.0) }, throttling(h.0), remembers(h.0));
    if level == BACK.0 { unsafe { let _ = SetPriorityClass(h.0, PROCESS_CREATION_FLAGS(s.level)); } }
    if eco == Some(slow(s.eco)) { throttle(h.0, s.eco); }
    if memory == Some(MEMORY_PRIORITY_LOW.0) { change(h.0, ProcessMemoryPriority, &MEMORY_PRIORITY_INFORMATION { MemoryPriority: MEMORY_PRIORITY(s.memory) }); }
}
fn slow(eco: (u32, u32)) -> (u32, u32) { (eco.0 | PROCESS_POWER_THROTTLING_EXECUTION_SPEED, eco.1 | PROCESS_POWER_THROTTLING_EXECUTION_SPEED) }
fn throttle(h: HANDLE, eco: (u32, u32)) { change(h, ProcessPowerThrottling, &PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: eco.0, StateMask: eco.1 }); }
fn throttling(h: HANDLE) -> Option<(u32, u32)> { let mut e = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() }; state(h, ProcessPowerThrottling, &mut e).then_some((e.ControlMask, e.StateMask)) }
fn remembers(h: HANDLE) -> Option<u32> { let mut m = MEMORY_PRIORITY_INFORMATION::default(); state(h, ProcessMemoryPriority, &mut m).then_some(m.MemoryPriority.0) }
/// Programs inherit a low priority from the one that starts them. These were born while theirs had stepped back.
fn strays(n: &Note) {
    if n.programs.is_empty() { return; }
    let all = Lister::default().read();
    let mut ours: Vec<(u32, i64)> = n.programs.iter().map(|s| (s.id, s.born)).collect();
    let mut at = 0;
    while at < ours.len() {
        let (id, born) = ours[at];
        for p in all.iter().filter(|p| p.parent == id && p.born >= born) {
            if ours.contains(&(p.id, p.born)) { continue; }
            ours.push((p.id, p.born));
            if let Some(h) = same(p.id, p.born) && unsafe { GetPriorityClass(h.0) } == BACK.0 { set(h.0, NORMAL_PRIORITY_CLASS, (0, 0), MEMORY_PRIORITY_NORMAL); }
        }
        at += 1;
    }
}


/// Efficiency, balanced, performance: the three power modes of the settings
const MODES: [GUID; 3] = [GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a), GUID::from_u128(0), GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)];
/// The only plan that has modes. Whoever chose another one keeps it.
const BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
type Ask = unsafe extern "system" fn(*mut GUID) -> u32;
/// Not in every Windows 11, so it is looked up and not linked
fn door(name: PCSTR) -> Option<Ask> { unsafe { let m = LoadLibraryW(w!("powrprof.dll")).ok()?; GetProcAddress(m, name).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Ask>(f)) } }
fn balanced() -> bool { unsafe { let mut p = std::ptr::null_mut(); if PowerGetActiveScheme(None, &mut p) != ERROR_SUCCESS || p.is_null() { return false; } let is = *p == BALANCED; LocalFree(Some(HLOCAL(p as _))); is } }
/// Mode while the PC is plugged in
fn power() -> Option<usize> {
    if !balanced() { return None; }
    let mut g = GUID::default();
    (unsafe { door(s!("PowerGetUserConfiguredACPowerMode"))?(&mut g) } == 0).then(|| MODES.iter().position(|m| *m == g))?
}
fn give_power(n: usize) -> bool { let Some(mut g) = MODES.get(n).copied() else { return false }; !crate::DRY && door(s!("PowerSetUserConfiguredACPowerMode")).is_some_and(|f| unsafe { f(&mut g) } == 0) }
/// The mode before, if it was another one. Nothing on battery.
fn full_power() -> Option<usize> {
    if crate::sys::stats::battery().is_some_and(|b| !b.1) { return None; }
    let was = power().filter(|n| *n != 2)?;
    (save(&Note { power: Some(was), ..Default::default() }) && give_power(2)).then_some(was)
}

/// Any screen
pub fn fills(h: HWND, screens: &[win::Screen]) -> bool { screens.iter().any(|s| win::fills(h, s)) }

#[cfg(test)]
mod tests {
    use super::*;
    fn stand_in(program: &str, args: &[&str]) -> std::process::Child { crate::monkey::hidden(program).args(args).stdout(std::process::Stdio::null()).spawn().unwrap() }
    fn all() -> Vec<Raw> { Lister::default().read() }
    fn born(id: u32) -> i64 { all().iter().find(|p| p.id == id).unwrap().born }
    fn is(id: u32) -> (u32, (u32, u32), u32) {
        let h = procs::open(id, PROCESS_QUERY_LIMITED_INFORMATION).unwrap();
        (unsafe { GetPriorityClass(h.0) }, throttling(h.0).unwrap(), remembers(h.0).unwrap())
    }
    /// Both use the same file
    static ALONE: Mutex<()> = Mutex::new(());
    const LOW: (u32, (u32, u32), u32) = (BACK.0, (1, 1), 2);
    #[test]
    fn knows_a_game() {
        let seen = [r"d:\old\tiny.exe".to_string(), r"c:\program files\google\chrome\application\chrome.exe".into()];
        let g = |p: &str, fills, alone| is_game(p, fills, alone, &seen, "My Game.exe, other");
        assert!(g(r"d:\old\tiny.exe", false, false), "Windows knows it, also in a window");
        assert!(g(r"c:\steam\steamapps\common\big\big.exe", true, false) && !g(r"c:\steam\steamapps\common\big\big.exe", false, false));
        assert!(g(r"e:\unknown\thing.exe", true, true) && !g(r"e:\unknown\thing.exe", true, false), "Direct3D has the screen");
        assert!(g(r"c:\x\my game.exe", false, false) && g(r"c:\x\other.exe", false, false) && !g(r"c:\x\another.exe", false, false));
        for p in [r"c:\program files\google\chrome\application\chrome.exe", r"c:\program files\videolan\vlc\vlc.exe", r"c:\windows\explorer.exe", r"c:\users\me\appdata\local\programs\hyper desktop\hyperdesktop.exe", ""] { assert!(!g(p, true, true), "{p}"); }
    }
    #[test]
    fn leaves_alone_what_the_game_needs() {
        let p = |name: &str| Raw { id: 100, session: 1, name: name.into(), ..Default::default() };
        let loud: HashSet<String> = [r"c:\apps\discord.exe".to_string()].into();
        let homes = [r"c:\games\big\big.exe", r"d:\shop\starter.exe"].map(|p| home(p).unwrap());
        let m = |r: &Raw, path: &str| may(r, path, &homes, 1, r"c:\windows\", &loud);
        assert!(m(&p("chrome.exe"), r"c:\apps\chrome.exe"));
        for (n, path) in [("big.exe", r"c:\games\big\big.exe"), ("helper.exe", r"c:\games\big\bin\helper.exe"), ("Discord.exe", r"c:\apps\discord.exe"), ("vgtray.exe", r"c:\riot vanguard\vgtray.exe"), ("obs64.exe", r"c:\obs\obs64.exe"), ("AutoHotkey64.exe", r"c:\ahk\autohotkey64.exe"), ("SearchHost.exe", r"c:\windows\systemapps\searchhost.exe"), ("explorer.exe", r"c:\x\explorer.exe"), ("HyperDesktop.exe", r"c:\x\hyperdesktop.exe"), ("locked.exe", ""),
            // In a call, but nobody speaks and the sound is off
            ("DiscordCanary.exe", r"c:\apps\discordcanary.exe"), ("ts3client_win64.exe", r"c:\ts\ts3client_win64.exe"), ("ms-teams.exe", r"c:\apps\ms-teams.exe"), ("streamlabs obs.exe", r"c:\apps\streamlabs obs.exe"), ("TwitchStudio.exe", r"c:\apps\twitchstudio.exe"),
            // The window of a launcher that did not start the game itself, and what stands beside the one that did
            ("steamwebhelper.exe", r"c:\steam\bin\cef\steamwebhelper.exe"), ("EpicGamesLauncher.exe", r"c:\epic\epicgameslauncher.exe"), ("HoYoLauncher.exe", r"c:\h\hoyolauncher.exe"), ("window.exe", r"d:\shop\ui\window.exe")] { assert!(!m(&p(n), path), "{n}"); }
        assert!(!m(&Raw { session: 0, ..p("service.exe") }, r"c:\apps\service.exe"), "a service");
        assert!([r"c:\program files\one.exe", r"c:\one.exe", r"c:\users\me\downloads\one.exe", "one.exe"].iter().all(|p| home(p).is_none()), "these belong to everybody");
    }
    /// As seen with VALORANT
    #[test]
    fn the_family_of_a_game() {
        let p = |id, parent, born, name: &str| Raw { id, parent, born, name: name.into(), ..Default::default() };
        let l = [p(1, 90, 1, "RiotClientServices.exe"), p(2, 1, 2, "Riot Client.exe"), p(3, 1, 3, "VALORANT.exe"), p(4, 3, 4, "VALORANT-Win64-Shipping.exe"), p(5, 4, 5, "EpicWebHelper.exe"), p(6, 5, 6, "EpicWebHelper.exe"),
            p(7, 4, 2, "older.exe"), p(8, 50, 1, "Telegram.exe"), p(90, 0, 9, "newer.exe")];
        let mut f: Vec<u32> = family(&l, |p| p.id == 4).into_iter().collect(); f.sort();
        assert_eq!(f, [1, 3, 4, 5, 6], "not the window of the launcher, and not programs that only got a number again");
        assert!(family(&l, |_| false).is_empty());
    }
    /// With programs that the test has started
    #[test]
    fn steps_back_and_returns() {
        let _one = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (mut a, mut b) = (stand_in(r"C:\Windows\System32\ping.exe", &["-n", "60", "127.0.0.1"]), stand_in(r"C:\Windows\System32\ping.exe", &["-n", "60", "127.0.0.1"]));
        // The second ping of this one is born after its parent has stepped back
        let mut c = stand_in(r"C:\Windows\System32\cmd.exe", &["/d", "/c", "ping -n 3 127.0.0.1 >nul & ping -n 60 127.0.0.1 >nul"]);
        std::thread::sleep(Duration::from_millis(300));
        let before = is(a.id());
        assert_eq!((before.0, before.2), (NORMAL_PRIORITY_CLASS.0, 5));
        let n = Note { programs: [a.id(), b.id(), c.id()].iter().map(|i| stands(*i, born(*i)).unwrap()).collect(), power: None };
        assert!(stands(a.id(), 1).is_none(), "another program with this number");
        assert!(save(&n));
        for s in &n.programs { lower(s); }
        assert_eq!((is(a.id()), is(c.id())), (LOW, LOW));
        assert!(stands(a.id(), born(a.id())).is_none(), "nobody is noted twice");
        // Somebody chooses a priority for the second one in the meantime
        unsafe { SetPriorityClass(procs::open(b.id(), PROCESS_SET_INFORMATION).unwrap().0, HIGH_PRIORITY_CLASS).unwrap(); }
        let first: Vec<u32> = all().iter().filter(|p| p.parent == c.id() && p.name.eq_ignore_ascii_case("ping.exe")).map(|p| p.id).collect();
        let t = Instant::now();
        let child = loop { if let Some(p) = all().iter().find(|p| p.parent == c.id() && p.name.eq_ignore_ascii_case("ping.exe") && !first.contains(&p.id)) { break p.id; } assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(100)); };
        assert_eq!(is(child).0, BACK.0, "it inherits the priority");
        mend();
        assert_eq!((is(a.id()), is(c.id())), (before, before));
        assert_eq!(is(b.id()), (HIGH_PRIORITY_CLASS.0, before.1, before.2), "the choice of the user stays, and nothing of ours");
        assert_eq!((is(child).0, is(child).1.1, is(child).2), (NORMAL_PRIORITY_CLASS.0, 0, 5));
        assert!(!file().exists());
        unsafe { let _ = TerminateProcess(procs::open(child, PROCESS_TERMINATE).unwrap().0, 1); }
        for p in [&mut a, &mut b, &mut c] { let _ = p.kill(); let _ = p.wait(); }
    }
    /// The whole way: a game comes to the front, a program starts later, the game is left, the shell closes
    #[test]
    fn from_the_first_game_to_the_last() {
        let _one = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let there = std::env::temp_dir().join(format!("hyper-boost-{}", std::process::id()));
        std::fs::create_dir_all(&there).unwrap();
        // Not in the folder of Windows, which is left alone
        let exe = there.join("ab-behind.exe");
        std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
        let start = || stand_in(&exe.to_string_lossy(), &["-n", "60", "127.0.0.1"]);
        let mut a = start();
        std::thread::sleep(Duration::from_millis(300));
        let before = is(a.id());
        let until = |what: &str, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { assert!(t.elapsed() < Duration::from_secs(9), "{what}"); std::thread::sleep(Duration::from_millis(50)); } };
        front(Some(r"c:\none\game.exe".into()));
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(is(a.id()), before, "a short look changes nothing");
        until("steps back", &|| is(a.id()) == LOW);
        assert!(file().exists());
        front(None);
        until("comes back", &|| is(a.id()) == before && !file().exists());
        let mut b = start();
        front(Some(r"c:\none\other.exe".into()));
        until("both", &|| is(a.id()) == LOW && is(b.id()) == LOW);
        end();
        assert_eq!((is(a.id()), is(b.id()), WANT.lock().unwrap().runs, file().exists()), (before, before, false, false), "closing puts everything back first");
        for p in [&mut a, &mut b] { let _ = p.kill(); let _ = p.wait(); }
        std::thread::sleep(Duration::from_millis(200));
        std::fs::remove_dir_all(there).unwrap();
    }
    /// Read only
    #[test]
    fn asks_for_the_power_mode() {
        println!("balanced plan: {}, mode {:?}, {} programs are heard", balanced(), power(), { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } audio::heard().len() });
        assert!(!give_power(1), "a test changes nothing");
    }
    /// Read only: who would step back on this PC, and what a look costs
    #[test]
    #[ignore = "a look at this PC"]
    fn who_would_step_back() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = Instant::now();
        let (l, loud) = (all(), audio::heard());
        let session = l.iter().find(|p| p.id == std::process::id()).unwrap().session;
        let yes: Vec<&Raw> = l.iter().filter(|p| may(p, &procs::path_of(p.id).to_lowercase(), &[], session, r"c:\windows\", &loud) && stands(p.id, p.born).is_some()).collect();
        println!("{} of {} in {:?}, {} are heard", yes.len(), l.len(), t.elapsed(), loud.len());
        let mut n: Vec<&str> = yes.iter().map(|p| p.name.as_str()).collect(); n.sort(); n.dedup(); println!("{n:?}");
        println!("heard: {:?}", loud.iter().map(|p| p.rsplit('\\').next().unwrap()).collect::<Vec<_>>());
    }
}
