//! Programs that run without a window: what they cost, whether anybody needs them, and ending those that nobody does.
//! Never listed: Windows, services, what runs as administrator, guards of games, virus scanners, programs that are heard, and what runs scripts of the user, with everything these have started.
use super::{apps, audio, procs::{self, Lister, Raw}, windows as open};
use crate::{config::{self, cfg}, debloat::{facts, quiet}, shell::boost, tasks::act::{self, Who}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::{Mutex, atomic::{AtomicU32, Ordering::Relaxed}}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, System::{Com::*, Threading::*}, UI::WindowsAndMessaging::*};

/// File names, name, whether it is ended by itself, and why it is not needed or what is lost
const KNOWN: &[(&[&str], &str, bool, &str)] = &[
    (&["riotclientservices.exe", "riotclientux.exe", "riotclientuxrender.exe", "riot client.exe", "riotclientcrashhandler.exe"], "Riot Client", true, GAME),
    (&["epicgameslauncher.exe", "epicwebhelper.exe"], "Epic Games Launcher", true, GAME),
    (&["eadesktop.exe", "eacefsubprocess.exe", "ealocalhostsvc.exe", "ealauncher.exe"], "EA app", true, GAME),
    (&["upc.exe", "ubisoftconnect.exe", "uplaywebcore.exe"], "Ubisoft Connect", true, GAME),
    (&["galaxyclient.exe", "galaxyclient helper.exe"], "GOG Galaxy", true, GAME),
    (&["battle.net.exe", "battle.net helper.exe"], "Battle.net", true, GAME),
    (&["vctip.exe"], "Visual Studio, usage data", true, "Sends usage data of the compiler to Microsoft and stays for a while"),
    (&["ccxprocess.exe", "cclibrary.exe"], "Creative Cloud, start page", true, "Suggestions in programs of Adobe. The programs work without it"),
    (&["steam.exe", "steamwebhelper.exe"], "Steam", false, "Friends, downloads and updates only go on while it is there. A game opens it again"),
    (&["mullvad vpn.exe"], "Mullvad VPN, the window", false, "The connection is kept by a service and stays. You only lose the icon beside the clock"),
];
const GAME: &str = "Left open after a game. The game starts it again when it needs it";
const LEFT: &str = "Left over. The program it belongs to is gone";
const BESIDE: &str = "For input, sound or recording. A mouse, a headset or a microphone can lose its settings without it";
const YOURS: &str = "Brings you messages, keeps files in step or waits for a key. If you miss none of that, it can go";
/// They run something of the user, and nobody can tell from outside what that is
const RUNS: &[&str] = &["node.exe", "bun.exe", "deno.exe", "python.exe", "pythonw.exe", "py.exe", "ruby.exe", "java.exe", "javaw.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe", "openconsole.exe", "windowsterminal.exe", "wsl.exe", "wslhost.exe", "bash.exe", "git.exe", "ssh.exe", "autohotkey64.exe", "autohotkey32.exe", "autohotkey.exe"];
/// Beginnings of names: guards of games and virus scanners
const GUARDS: &[&str] = &["vgtray", "vgc", "easyanticheat", "beservice", "faceit", "mbam", "avast", "avg", "bdagent", "egui", "avp", "kav", "norton", "securityhealth"];
/// Folders in which the next one is only the name of a maker
const MAKERS: &[&str] = &["google", "microsoft", "nvidia corporation", "adobe", "common files", "bravesoftware", "windowsapps", "winget", "packages"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Need { Nobody, Yours }
#[derive(Clone, PartialEq, Debug)]
pub struct Behind { /** File name, how the settings remember it */ pub exe: String, pub title: String, pub why: &'static str, pub need: Need, pub memory: u64, /** Is to stay closed */ pub kept: bool, pub who: Vec<Who>, ran: u64, disk: u64 }
/// What was ended without being asked, for the settings
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Ended { pub title: String, pub memory: u64, pub at: String }

/// The folder of a program, not of one of its parts
fn home(path: &str) -> &str {
    let from = [r"\program files\", r"\program files (x86)\", r"\appdata\local\programs\", r"\appdata\local\microsoft\winget\packages\", r"\appdata\local\", r"\appdata\roaming\"].iter().find_map(|b| path.find(b).map(|n| n + b.len()));
    let file = path.rfind('\\').unwrap_or(0);
    let Some(from) = from.filter(|f| *f <= file) else { return &path[..file] };
    let cut = |at: usize| path[at..].find('\\').map_or(file, |n| at + n);
    let one = cut(from);
    if MAKERS.contains(&&path[from..one]) && one < file { &path[..cut(one + 1)] } else { &path[..one] }
}
/// `shown`: processes with a window that can be seen. `loud`: paths of programs that play or record. `kept`: file names that are to stay closed.
fn sort(all: &[Raw], me: u32, windows: &str, shown: &HashSet<u32>, loud: &HashSet<String>, kept: &[(String, String)], path: impl Fn(u32) -> String) -> Vec<Behind> {
    let by: HashMap<u32, &Raw> = all.iter().map(|p| (p.id, p)).collect();
    // A number can belong to a later program by now
    let up = |p: &Raw| by.get(&p.parent).copied().filter(|o| o.born <= p.born && o.id != p.id);
    let Some(session) = by.get(&me).map(|p| p.session) else { return vec![] };
    let is = |p: &Raw, l: &[&str]| l.iter().any(|n| p.name.eq_ignore_ascii_case(n));
    // The desktop starts everything, that says nothing
    let root = |p: &Raw| is(p, &["explorer.exe", "hyperdesktop.exe", "svchost.exe"]) || p.id <= 4;
    // What has a window, and what runs something of the user, with all that these have started
    let mut needed: HashSet<u32> = HashSet::new();
    for p in all { let mut at = Some(p); let mut steps = 0; while let Some(o) = at.filter(|o| !root(o) && steps < 64) { if shown.contains(&o.id) || is(o, RUNS) { needed.insert(p.id); break; } at = up(o); steps += 1; } }
    // And what has started a window: the launcher of a game that runs
    for p in all.iter().filter(|p| shown.contains(&p.id)) { let mut at = up(p); while let Some(o) = at.filter(|o| !root(o)) { if !needed.insert(o.id) { break; } at = up(o); } }
    let mut groups: BTreeMap<String, Vec<(&Raw, String)>> = BTreeMap::new();
    let mut off: HashSet<String> = HashSet::new();
    for p in all.iter().filter(|p| p.session == session && p.id > 4 && p.id != me && quiet::may(&p.name) && !is(p, &["hyperdesktop.exe"])) {
        let (name, path) = (p.name.to_lowercase(), path(p.id));
        if path.is_empty() || path.starts_with(windows) || GUARDS.iter().any(|g| name.starts_with(g)) || p.asleep && path.contains(r"\windowsapps\") || name == "msedgewebview2.exe" /* always a part of another program */ || crate::fox::ours(&path) { continue; }
        let key = KNOWN.iter().find(|k| k.0.contains(&name.as_str())).map_or_else(|| home(&path).to_string(), |k| k.1.to_string());
        if needed.contains(&p.id) || loud.contains(&path) { off.insert(key.clone()); }
        groups.entry(key).or_default().push((p, path));
    }
    let mut l: Vec<Behind> = groups.into_iter().filter(|g| !off.contains(&g.0)).map(|(key, l)| {
        let known = KNOWN.iter().find(|k| k.1 == key);
        let inside = |p: &Raw| up(p).is_some_and(|o| l.iter().any(|x| x.0.id == o.id));
        let first = l.iter().filter(|x| !inside(x.0)).min_by_key(|x| x.0.born).unwrap_or(&l[0]);
        // Watchers for crashes end with their program, unless something went wrong
        let left = l.iter().all(|x| x.0.name.to_lowercase().contains("crash") && up(x.0).is_none());
        let (need, why) = match known { Some(k) => (if k.2 { Need::Nobody } else { Need::Yours }, k.3), None if left => (Need::Nobody, LEFT), None => (Need::Yours, if l.iter().any(|x| boost::beside(&x.0.name.to_lowercase())) { BESIDE } else { YOURS }) };
        let sum = |f: fn(&Raw) -> u64| l.iter().map(|x| f(x.0)).sum::<u64>();
        Behind { title: known.map_or_else(|| title(&first.1), |k| k.1.to_string()), why, need, memory: sum(|p| p.memory), kept: l.iter().any(|x| kept.iter().any(|k| k.0.eq_ignore_ascii_case(&x.0.name))), who: l.iter().map(|x| (x.0.id, x.0.born)).collect(), ran: sum(|p| p.ran), disk: sum(|p| p.read + p.written), exe: first.0.name.to_lowercase() }
    }).collect();
    l.sort_by_key(|b| (b.need, std::cmp::Reverse(b.memory)));
    l
}
fn title(path: &str) -> String {
    static KNOWN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
    let Ok(mut k) = KNOWN.lock() else { return apps::name_of(path) };
    k.entry(path.to_string()).or_insert_with(|| apps::name_of(path)).clone()
}
/// Processes with something on a screen, on any desktop, also when it is minimised
fn shown() -> HashSet<u32> {
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        unsafe {
            let (mut r, mut cloaked) = (RECT::default(), 0u32);
            let _ = GetWindowRect(h, &mut r);
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4);
            // A layer above everything that lets the mouse through is no window to work with
            let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
            if IsWindowVisible(h).as_bool() && r.right - r.left > 8 && r.bottom - r.top > 8 && cloaked & DWM_CLOAKED_APP == 0 && !ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED) { (*(l.0 as *mut HashSet<u32>)).insert(open::process_of(h)); }
        }
        true.into()
    }
    let mut l = HashSet::new();
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); }
    l
}
/// COM has to be there, for the sound
pub fn now(kept: &[(String, String)]) -> Vec<Behind> {
    let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase() + r"\";
    let mut l = sort(&Lister::default().read(), std::process::id(), &windows, &shown(), &audio::heard(), kept, open::path_of);
    // Runs as administrator: not ours to end
    l.retain(|b| b.who.iter().all(|w| procs::open(w.0, PROCESS_TERMINATE).is_some_and(|h| !h.critical())));
    l
}
pub fn end(b: &Behind) -> Result<(), act::No> { act::end(&b.who) }

/// How long nobody has needed a program
struct Quiet { since: Instant, at: Instant, ran: u64, disk: u64, who: Vec<Who> }
const WAIT: Duration = Duration::from_secs(600);
/// Which of them have been quiet long enough. A download or an update is work, and starts the time again. `on`: also those that nobody needs, not only those that are to stay closed.
fn due(seen: &mut BTreeMap<String, Quiet>, l: &[Behind], now: Instant, on: bool) -> Vec<usize> {
    let mut out = vec![];
    seen.retain(|k, _| l.iter().any(|b| b.exe == *k));
    for (n, b) in l.iter().enumerate().filter(|(_, b)| b.kept || on && b.need == Need::Nobody) {
        let busy = |q: &Quiet| { let s = now.duration_since(q.at).as_secs_f64().max(1.0); q.who != b.who || b.ran.saturating_sub(q.ran) as f64 > s * 1e7 * 0.05 || b.disk.saturating_sub(q.disk) as f64 > s * 50e3 };
        let since = seen.get(&b.exe).filter(|q| !busy(q)).map_or(now, |q| q.since);
        if now.duration_since(since) >= WAIT { out.push(n); }
        seen.insert(b.exe.clone(), Quiet { since, at: now, ran: b.ran, disk: b.disk, who: b.who.clone() });
    }
    out
}
/// A game is open somewhere, not only in front
fn plays(own: &str) -> bool { let games = facts::games(); open::Watcher::default().list().iter().any(|w| !KNOWN.iter().any(|k| k.0.iter().any(|n| w.exe.ends_with(&format!(r"\{n}")))) && boost::is_game(&w.exe, true, false, &games, own)) }
/// Called by the shell every minute. Looks every third one, and does nothing at all when it is off.
pub fn minute() {
    static TURN: AtomicU32 = AtomicU32::new(0);
    static SEEN: Mutex<BTreeMap<String, Quiet>> = Mutex::new(BTreeMap::new());
    let c = cfg();
    let (on, kept, own) = (c.on("idle"), c.closed.clone(), c.get("boost_apps").to_string());
    if crate::DRY || !on && kept.is_empty() || !TURN.fetch_add(1, Relaxed).is_multiple_of(3) { return; }
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let l = if plays(&own) { vec![] } else { now(&kept) };
        let due = SEEN.lock().map(|mut s| due(&mut s, &l, Instant::now(), on)).unwrap_or_default();
        for b in due.into_iter().map(|n| &l[n]) { if end(b).is_ok() { crate::log(&format!("background: {} ended, {} MB", b.title, b.memory >> 20)); note(b); } }
        unsafe { CoUninitialize(); }
    });
}
fn file() -> std::path::PathBuf { config::home().join("idle.json") }
pub fn ended() -> Vec<Ended> { std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn note(b: &Behind) {
    let mut l = ended();
    l.insert(0, Ended { title: b.title.clone(), memory: b.memory, at: crate::stamp().chars().take(16).collect() });
    l.truncate(20);
    if let Ok(t) = serde_json::to_vec(&l) { let _ = std::fs::write(file(), t); }
}

#[cfg(test)]
pub fn stand_in() -> Vec<Behind> {
    let b = |exe: &str, title: &str, need, why, mb: u64, n: u32, kept| Behind { exe: exe.into(), title: title.into(), why, need, memory: mb << 20, kept, who: (0..n).map(|n| (n + 9000, 1)).collect(), ran: 0, disk: 0 };
    vec![b("riotclientservices.exe", "Riot Client", Need::Nobody, GAME, 264, 2, false), b("unitycrashhandler64.exe", "UnityCrashHandler64", Need::Nobody, LEFT, 3, 1, false), b("lghub_system_tray.exe", "LG HUB", Need::Yours, BESIDE, 427, 2, false), b("telegram.exe", "Telegram Desktop", Need::Yours, YOURS, 449, 1, false), b("mullvad vpn.exe", "Mullvad VPN, the window", Need::Yours, KNOWN[9].3, 285, 4, true)]
}
#[cfg(test)]
mod tests {
    use super::*;
    fn raw(id: u32, parent: u32, name: &str) -> Raw { Raw { id, parent, born: id as i64, name: name.into(), memory: 10 << 20, session: 1, ..Default::default() } }
    #[test]
    fn folders_of_programs() {
        for (path, is) in [(r"c:\program files\lghub\system_tray\lghub_system_tray.exe", r"c:\program files\lghub"), (r"c:\program files\google\chrome\application\chrome.exe", r"c:\program files\google\chrome"), (r"c:\users\a\appdata\local\programs\signal-desktop\signal.exe", r"c:\users\a\appdata\local\programs\signal-desktop"),
            (r"c:\users\a\appdata\roaming\telegram desktop\telegram.exe", r"c:\users\a\appdata\roaming\telegram desktop"), (r"d:\tools\x.exe", r"d:\tools"), (r"c:\program files\x.exe", r"c:\program files"), ("x.exe", "")] { assert_eq!(home(path), is, "{path}"); }
    }
    /// What is needed is left out with its whole family, whatever its name is
    #[test]
    fn sorts_out_what_is_needed() {
        let p = |id: u32| match id { 1..=9 => format!(r"c:\windows\{id}.exe"), 10 | 11 => format!(r"c:\riot games\riot client\{id}.exe"), 12 => r"c:\riot games\valorant\valorant.exe".into(), 20 | 21 => format!(r"c:\program files\lghub\{id}.exe"), 30 | 31 => format!(r"c:\program files\chat\{id}.exe"), 40..=42 => format!(r"c:\users\a\tools\{id}\x.exe"), 50 => r"c:\program files\old game\unitycrashhandler64.exe".into(), 60 => r"c:\program files\music\music.exe".into(), 70 => r"c:\program files\riot vanguard\vgtray.exe".into(), 80 => String::new(), _ => r"c:\x\me.exe".into() };
        let all = vec![raw(5, 0, "explorer.exe"), raw(100, 5, "me.exe"), raw(10, 5, "RiotClientServices.exe"), raw(11, 10, "RiotClientCrashHandler.exe"), raw(20, 5, "lghub_system_tray.exe"), raw(21, 20, "lghub_agent.exe"), raw(30, 5, "chat.exe"), raw(31, 30, "chat.exe"), raw(40, 5, "cmd.exe"), raw(41, 40, "claude.exe"), raw(42, 41, "helper.exe"), raw(50, 49, "UnityCrashHandler64.exe"), raw(60, 5, "music.exe"), raw(70, 5, "vgtray.exe"), raw(80, 5, "asadmin.exe")];
        let look = |all: &[Raw], shown: &[u32], kept: &[(String, String)]| sort(all, 100, r"c:\windows\", &shown.iter().copied().collect(), &[r"c:\program files\music\music.exe".to_string()].into(), kept, p);
        let names = |l: &[Behind]| l.iter().map(|b| (b.exe.clone(), b.need, b.who.len())).collect::<Vec<_>>();
        assert_eq!(names(&look(&all, &[31], &[])), [("riotclientservices.exe".into(), Need::Nobody, 2), ("unitycrashhandler64.exe".into(), Need::Nobody, 1), ("lghub_system_tray.exe".into(), Need::Yours, 2)]);
        assert!(look(&all, &[31], &[("LGHUB_agent.exe".into(), String::new())])[2].kept, "any of its files counts");
        // The game runs: its launcher is needed, although it has no window
        let mut game = all.clone();
        game.push(raw(12, 10, "VALORANT.exe"));
        assert!(!names(&look(&game, &[12], &[])).iter().any(|n| n.0.starts_with("riot")));
        // A watcher whose program is there is not left over
        let mut alive = all.clone();
        alive.push(raw(49, 5, "game.exe"));
        assert!(look(&alive, &[], &[]).iter().filter(|b| b.need == Need::Nobody).all(|b| b.exe != "unitycrashhandler64.exe"));
        assert!(sort(&[], 100, "", &Default::default(), &Default::default(), &[], p).is_empty());
    }
    #[test]
    fn waits_until_it_is_quiet() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let mut l = stand_in();
        let mut seen = BTreeMap::new();
        assert!(due(&mut seen, &l, at(0), true).is_empty() && due(&mut seen, &l, at(580), true).is_empty());
        assert_eq!(due(&mut seen, &l, at(600), true), [0, 1, 4], "what nobody needs, and what is to stay closed");
        assert_eq!(due(&mut seen, &l, at(600), false), [4]);
        // It loads something: from the beginning
        l[0].disk = 900 << 20;
        assert_eq!(due(&mut seen, &l, at(700), true), [1, 4]);
        assert_eq!(due(&mut seen, &l, at(1299), true), [1, 4]);
        assert_eq!(due(&mut seen, &l, at(1300), true), [0, 1, 4]);
        // Opened again, or it had a window in between
        l[4].who = vec![(1, 2)];
        assert_eq!(due(&mut seen, &l, at(1400), true), [0, 1]);
        due(&mut seen, &[], at(1500), true);
        assert!(due(&mut seen, &l, at(1501), true).is_empty());
    }
    /// Only reads
    #[test]
    #[ignore = "prints what runs on this PC"]
    fn here() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let _ = now(&[]);
        let t = Instant::now();
        let l = now(&[]);
        println!("{:?}, a game is open: {}", t.elapsed(), plays(""));
        for b in l { println!("{:?} {} ({}) {} MB, {} processes", b.need, b.title, b.exe, b.memory >> 20, b.who.len()); }
    }
}
