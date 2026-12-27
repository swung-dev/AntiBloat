//! Mullvad VPN without its window. The service of Mullvad does the work, and its own tool `mullvad.exe` talks to it. Only the connection and the location are ever changed: no account, no lockdown mode, no DNS. Where somebody is connected is written down nowhere.
use super::reg::{self, Root};
use crate::ui::win;
use std::{io::{BufRead, BufReader}, path::PathBuf, process::{Child, Command, Stdio}, os::windows::process::CommandExt, sync::{Mutex, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::Win32::Foundation::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stand { #[default] Off, /** On the way there or back. */ Busy, On, /** Mullvad lets nothing through. */ Blocked }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct State { pub stand: Stand, pub country: String, pub city: String, pub host: String }
impl State {
    /// In a few words, for the bar and the panel.
    pub fn says(&self) -> &str { match self.stand { Stand::Off => "Off", Stand::Busy => "Connecting", Stand::On => "Connected", Stand::Blocked => "No internet" } }
    pub fn place(&self) -> String { match (self.city.as_str(), self.country.as_str()) { ("", c) => c.into(), (a, "") => a.into(), (a, b) => format!("{a}, {b}") } }
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct City { pub name: String, pub code: String, /** With whether the machine belongs to Mullvad. */ pub hosts: Vec<(String, bool)> }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Country { pub name: String, pub code: String, pub cities: Vec<City> }

/// One line of `status --json listen`. A state nobody knows here yet counts as being on the way.
fn state(line: &str) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let at = |n: &str| v["details"]["location"][n].as_str().unwrap_or_default().to_string();
    let stand = match v["state"].as_str()? { "connected" => Stand::On, "disconnected" if v["details"]["locked_down"] == true => Stand::Blocked, "disconnected" => Stand::Off, "error" => Stand::Blocked, _ => Stand::Busy };
    // Without the VPN this is where the user really is, which is nobody's business
    Some(if matches!(stand, Stand::On | Stand::Busy) { State { stand, country: at("country"), city: at("city"), host: at("hostname") } } else { State { stand, ..Default::default() } })
}
/// `relay list`: a country at the beginning of the line, a city after one tab, a server after two.
fn places(text: &str) -> Vec<Country> {
    let code = |s: &str| -> Option<(String, String)> { let (name, rest) = s.rsplit_once(" (")?; let code = rest.split(')').next()?; (!code.is_empty() && code.len() <= 4 && code.bytes().all(|b| b.is_ascii_lowercase())).then(|| (name.trim().to_string(), code.to_string())) };
    let mut l: Vec<Country> = vec![];
    for line in text.lines() {
        let deep = line.bytes().take_while(|b| *b == b'\t').count();
        let s = line.trim();
        if s.is_empty() { continue; }
        match deep {
            0 => if let Some((name, code)) = code(s) { l.push(Country { name, code, cities: vec![] }); },
            1 => if let (Some(c), Some((name, code))) = (l.last_mut(), code(s.split(" @ ").next().unwrap_or(s))) { c.cities.push(City { name, code, hosts: vec![] }); },
            _ => if let Some(c) = l.last_mut().and_then(|c| c.cities.last_mut()) { let h = s.split(' ').next().unwrap_or(""); if h.contains('-') && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') { c.hosts.push((h.into(), !s.contains("(rented)"))); } },
        }
    }
    l.retain(|c| { !c.cities.is_empty() });
    l
}

/// The tool, found by the service and only where programs are installed.
fn tool() -> Option<PathBuf> {
    let s = reg::string(Root::Machine, r"SYSTEM\CurrentControlSet\Services\MullvadVPN", "ImagePath")?;
    let exe = s.strip_prefix('"').and_then(|s| s.split('"').next()).map(String::from).unwrap_or_else(|| s.split(".exe").next().map(|p| format!("{p}.exe")).unwrap_or_default());
    let t = PathBuf::from(exe).parent()?.join("mullvad.exe");
    let home = std::env::var_os("ProgramW6432").or(std::env::var_os("ProgramFiles"))?;
    (t.starts_with(&home) && t.is_file()).then_some(t)
}
pub fn here() -> bool { if crate::DRY { return true; } tool().is_some() }
/// A program without a window that ends together with this one, however this one ends.
fn begin(exe: &std::path::Path, args: &[&str]) -> std::io::Result<Child> {
    use windows::Win32::System::JobObjects::*;
    static JOB: std::sync::LazyLock<isize> = std::sync::LazyLock::new(|| unsafe {
        let Ok(j) = CreateJobObjectW(None, None) else { return 0 };
        let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32);
        j.0 as isize
    });
    let c = Command::new(exe).args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    unsafe { use std::os::windows::io::AsRawHandle; if *JOB != 0 { let _ = AssignProcessToJobObject(HANDLE(*JOB as _), HANDLE(c.as_raw_handle() as _)); } }
    Ok(c)
}
/// What a program says, or why it did not work. It has a few seconds for that.
fn ask_program(exe: &std::path::Path, args: &[&str], wait: Duration) -> Result<String, String> {
    use std::io::Read;
    let mut c = begin(exe, args).map_err(|e| e.to_string())?;
    let (mut out, mut err) = (c.stdout.take().unwrap(), c.stderr.take().unwrap());
    // Read beside the waiting: a full pipe would stop the program for good
    let read = std::thread::spawn(move || { let mut b = vec![]; let _ = out.read_to_end(&mut b); String::from_utf8_lossy(&b).to_string() });
    let wrong = std::thread::spawn(move || { let mut b = vec![]; let _ = err.read_to_end(&mut b); String::from_utf8_lossy(&b).to_string() });
    let t = Instant::now();
    let ok = loop {
        match c.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) if t.elapsed() < wait => std::thread::sleep(Duration::from_millis(10)), _ => { let _ = c.kill(); let _ = c.wait(); return Err("Mullvad does not answer".into()); } }
    };
    let (out, wrong) = (read.join().unwrap_or_default(), wrong.join().unwrap_or_default());
    if ok { Ok(out) } else { Err(wrong.lines().chain(out.lines()).map(str::trim).find(|l| !l.is_empty()).unwrap_or("It did not work").trim_start_matches("Error: ").to_string()) }
}
#[cfg(test)]
type Fake = Box<dyn FnMut(&[&str]) -> Result<String, String> + Send>;
/// In tests somebody else answers: a change of the real one would cut every connection of the user.
#[cfg(test)]
pub static FAKE: Mutex<Option<Fake>> = Mutex::new(None);
fn ask(args: &[&str]) -> Result<String, String> {
    #[cfg(test)]
    { return FAKE.lock().unwrap().as_mut().map_or(Err("nobody".into()), |f| f(args)); }
    #[cfg(not(test))]
    ask_program(&tool().ok_or("Mullvad is not on this PC")?, args, Duration::from_secs(10))
}

static TURN: AtomicU64 = AtomicU64::new(0);
static LISTENS: Mutex<Option<Child>> = Mutex::new(None);
static NOW: Mutex<Option<State>> = Mutex::new(None);
/// How things stand. `None`: nobody knows, or Mullvad is not there.
pub fn now() -> Option<State> { NOW.lock().ok()?.clone() }
#[cfg(test)]
pub fn set_for_test(s: Option<State>) { *NOW.lock().unwrap() = s; }
/// Hears about every change from now on, or no longer. Nothing is asked over and over: Mullvad's tool waits and reports. `message` goes to `to`.
pub fn want(on: bool, to: HWND, message: u32) {
    static ON: AtomicBool = AtomicBool::new(false);
    if crate::DRY || ON.swap(on, SeqCst) == on { return; }
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    if let Ok(mut c) = LISTENS.lock() && let Some(mut c) = c.take() { let _ = c.kill(); let _ = c.wait(); }
    let to = to.0 as isize;
    let set = move |s: Option<State>| { if let Ok(mut n) = NOW.lock() && *n != s { *n = s; win::post(HWND(to as _), message, 0, 0); } };
    if !on { return set(None); }
    let _ = std::thread::Builder::new().name("mullvad".into()).stack_size(128 << 10).spawn(move || {
        for wait in [2u64, 10].into_iter().chain(std::iter::repeat(60)) {
            let Some(exe) = tool() else { return set(None) };
            let Ok(mut c) = begin(&exe, &["status", "--json", "listen"]) else { return set(None) };
            let (out, began) = (c.stdout.take(), Instant::now());
            if TURN.load(SeqCst) != turn { let _ = c.kill(); return; }
            if let Ok(mut l) = LISTENS.lock() { *l = Some(c); }
            for line in out.into_iter().flat_map(|o| BufReader::new(o).lines().map_while(Result::ok)) {
                if TURN.load(SeqCst) != turn { return; }
                if let Some(s) = state(&line) { set(Some(s)); }
            }
            if TURN.load(SeqCst) != turn { return; }
            if let Ok(mut l) = LISTENS.lock() && let Some(mut c) = l.take() { let _ = c.wait(); }
            set(None);
            // The service has ended or is being renewed
            std::thread::sleep(Duration::from_secs(if began.elapsed().as_secs() > 60 { 2 } else { wait }));
            if TURN.load(SeqCst) != turn { return; }
        }
    });
}
/// All places, asked for once a day at most. Can take a tenth of a second.
pub fn list() -> Vec<Country> {
    static KEPT: Mutex<Option<(Vec<Country>, Instant)>> = Mutex::new(None);
    if !crate::DRY && let Ok(k) = KEPT.lock() && let Some((l, t)) = &*k && t.elapsed().as_secs() < 86_400 { return l.clone(); }
    let l = ask(&["relay", "list"]).map(|t| places(&t)).unwrap_or_default();
    if !l.is_empty() && let Ok(mut k) = KEPT.lock() { *k = Some((l.clone(), Instant::now())); }
    l
}
/// The lists the user has made in Mullvad, by name.
pub fn own_lists() -> Vec<String> { ask(&["custom-list", "list"]).map(|t| t.lines().filter(|l| !l.starts_with(char::is_whitespace) && !l.trim().is_empty()).map(|l| l.trim().to_string()).collect()).unwrap_or_default() }
/// Mullvad blocks everything while it is not connected.
pub fn locked() -> bool { ask(&["lockdown-mode", "get"]).is_ok_and(|t| t.trim().to_lowercase().ends_with("on")) }
pub fn connect(on: bool) -> Result<(), String> { ask(&[if on { "connect" } else { "disconnect" }]).map(|_| ()) }
/// Another server in the same place.
pub fn other() -> Result<(), String> { ask(&["reconnect"]).map(|_| ()) }
/// Goes to a place: "se", "se mma", "se mma se-mma-wg-001", or "list NAME". Connects if there is no connection. Takes a moment, so not on the thread that draws.
pub fn go(code: &str) -> Result<(), String> {
    if let Some(name) = code.strip_prefix("list ") {
        if !own_lists().iter().any(|l| l == name) { return Err("This list is not there any more".into()); }
        ask(&["relay", "set", "custom-list", name])?;
        return ask(&["connect"]).map(|_| ());
    }
    // Only what Mullvad itself has named goes to its tool
    if name_of(&list(), code).is_none() { return Err("Mullvad does not know this place".into()); }
    let parts: Vec<&str> = code.split(' ').collect();
    ask(&[&["relay", "set", "location"], parts.as_slice()].concat())?;
    let is = || ask(&["status", "--json"]).ok().and_then(|t| state(t.trim())).unwrap_or_default();
    if is().stand == Stand::Off { return ask(&["connect"]).map(|_| ()); }
    // Connected already, it goes over by itself. If it has not done so after a moment, it is told to
    let there = |s: &State| s.stand == Stand::Busy || if parts.len() > 2 { s.host == parts[2] } else { s.host.starts_with(&format!("{}-", parts.join("-"))) };
    for _ in 0..5 { if there(&is()) { return Ok(()); } std::thread::sleep(Duration::from_millis(if crate::DRY { 1 } else { 300 })); }
    other()
}
/// "Malmö, Sweden" for "se mma". `None`: there is no such place.
pub fn name_of(l: &[Country], code: &str) -> Option<String> {
    let mut p = code.split(' ');
    let c = l.iter().find(|c| Some(c.code.as_str()) == code.split(' ').next())?;
    p.next();
    let Some(city) = p.next() else { return Some(c.name.clone()) };
    let city = c.cities.iter().find(|x| x.code == city)?;
    let Some(host) = p.next() else { return Some(format!("{}, {}", city.name, c.name)) };
    if p.next().is_some() { return None; }
    city.hosts.iter().any(|h| h.0 == host).then(|| host.to_string())
}

/// A small world for tests and for pictures.
#[cfg(test)]
pub const EXAMPLE: &str = "Austria (at)\n\tVienna (vie) @ 48.21°N, 16.37°W\n\t\tat-vie-wg-001 (192.0.2.1, 2001:db8::1) - hosted by Example (rented)\n\nGermany (de)\n\tBerlin (ber) @ 52.52°N, 13.40°W\n\t\tde-ber-wg-001 (192.0.2.2, 2001:db8::2) - hosted by Example (rented)\n\tFrankfurt (fra) @ 50.11°N, 8.68°W\n\t\tde-fra-wg-001 (192.0.2.3, 2001:db8::3) - hosted by Example (rented)\n\nJapan (jp)\n\tTokyo (tyo) @ 35.68°N, 139.69°W\n\t\tjp-tyo-wg-001 (192.0.2.4, 2001:db8::4) - hosted by Example (rented)\n\nSweden (se)\n\tGothenburg (got) @ 57.70°N, 11.96°W\n\t\tse-got-wg-001 (192.0.2.5, 2001:db8::5) - hosted by Example (Mullvad-owned)\n\tMalmö (mma) @ 55.60°N, 13.00°W\n\t\tse-mma-wg-001 (192.0.2.6, 2001:db8::6) - hosted by Example (Mullvad-owned)\n\t\tse-mma-wg-002 (192.0.2.7, 2001:db8::7) - hosted by Example (rented)\n\tStockholm (sto) @ 59.33°N, 18.06°W\n\t\tse-sto-wg-001 (192.0.2.8, 2001:db8::8) - hosted by Example (Mullvad-owned)\n\nUnited Kingdom (gb)\n\tLondon (lon) @ 51.51°N, 0.12°W\n\t\tgb-lon-wg-001 (192.0.2.9, 2001:db8::9) - hosted by Example (rented)\n\nUSA (us)\n\tNew York, NY (nyc) @ 40.71°N, 74.00°W\n\t\tus-nyc-wg-001 (192.0.2.10, 2001:db8::a) - hosted by Example (rented)\n";

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, MutexGuard};
    /// Somebody who answers like Mullvad's tool: connects, goes over by itself if `follows`, and notes what it was told.
    pub struct Stands { pub on: bool, pub host: String, pub said: Vec<String> }
    static ONE: Mutex<()> = Mutex::new(());
    pub fn stand_in(follows: bool) -> (MutexGuard<'static, ()>, Arc<Mutex<Stands>>) {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = Arc::new(Mutex::new(Stands { on: false, host: "de-ber-wg-001".into(), said: vec![] }));
        let (me, mut want) = (s.clone(), "de-ber-wg-001".to_string());
        *FAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(move |a: &[&str]| {
            let mut s = me.lock().unwrap();
            if !matches!(a, ["status", ..] | ["relay", "list"] | ["lockdown-mode", "get"] | ["custom-list", "list"]) { s.said.push(a.join(" ")); }
            match a {
                ["relay", "list"] => Ok(EXAMPLE.into()),
                ["custom-list", "list"] => Ok("Near\n\tGermany (de)\n".into()),
                ["lockdown-mode", "get"] => Ok("Block traffic when the VPN is disconnected: off\n".into()),
                ["relay", "set", "location", r @ ..] => { want = if r.len() > 2 { r[2].into() } else { format!("{}{}-wg-001", r.join("-"), if r.len() == 1 { "-xyz" } else { "" }) }; if s.on && follows { s.host = want.clone(); } Ok(String::new()) }
                ["relay", "set", "custom-list", _] => Ok(String::new()),
                ["connect"] => { s.on = true; s.host = want.clone(); Ok(String::new()) }
                ["reconnect"] => { s.host = want.clone(); Ok(String::new()) }
                ["disconnect"] => { s.on = false; Ok(String::new()) }
                ["status", ..] => Ok(format!("{{\"state\":\"{}\",\"details\":{{\"location\":{{\"country\":\"X\",\"city\":\"Y\",\"hostname\":\"{}\"}}}}}}\n", if s.on { "connected" } else { "disconnected" }, s.host)),
                _ => Err(format!("unknown: {a:?}")),
            }
        }));
        (one, s)
    }
    #[test]
    fn goes_where_it_is_told() {
        for follows in [true, false] {
            let (_one, s) = stand_in(follows);
            go("se mma").unwrap();
            assert_eq!(s.lock().unwrap().said, ["relay set location se mma", "connect"], "off, so it connects");
            s.lock().unwrap().said.clear();
            go("se mma se-mma-wg-002").unwrap();
            assert_eq!(s.lock().unwrap().host, "se-mma-wg-002");
            assert_eq!(s.lock().unwrap().said.len(), if follows { 1 } else { 2 }, "told again only if it stays where it was");
            go("jp").unwrap();
            assert!(s.lock().unwrap().host.starts_with("jp-"));
            // Nothing that Mullvad has not named itself
            s.lock().unwrap().said.clear();
            for bad in ["", "xx", "se xyz", "--help", "se mma se-mma-wg-999", "se mma se-mma-wg-001 more", "list Nobody", "se; calc"] { assert!(go(bad).is_err(), "{bad}"); }
            assert!(s.lock().unwrap().said.is_empty());
            go("list Near").unwrap();
            connect(false).unwrap();
            assert!(!s.lock().unwrap().on && !locked());
        }
    }
    #[test]
    fn reads_what_mullvad_says() {
        let l = places(EXAMPLE);
        assert_eq!((l.len(), l[3].cities.len(), l[3].cities[1].hosts.len()), (6, 3, 2));
        assert_eq!(l[3].cities[1].hosts, [("se-mma-wg-001".to_string(), true), ("se-mma-wg-002".into(), false)]);
        assert_eq!(name_of(&l, "se mma").as_deref(), Some("Malmö, Sweden"));
        assert_eq!(name_of(&l, "us nyc").as_deref(), Some("New York, NY, USA"));
        let s = |t: &str| state(t).map(|s| (s.stand, s.city));
        assert_eq!(s(r#"{"state":"connected","details":{"location":{"city":"Malmö","country":"Sweden","hostname":"se-mma-wg-001"}}}"#), Some((Stand::On, "Malmö".into())));
        assert_eq!(s(r#"{"state":"disconnected","details":{"location":{"city":"Home","country":"Here"}}}"#), Some((Stand::Off, String::new())), "where the user is stays out of it");
        assert_eq!(s(r#"{"state":"disconnected","details":{"locked_down":true}}"#).unwrap().0, Stand::Blocked);
        assert_eq!(s(r#"{"state":"something new"}"#).unwrap().0, Stand::Busy);
        assert_eq!(s(r#"{"state":"error","details":{"cause":{"reason":"x"}}}"#).unwrap().0, Stand::Blocked);
        for bad in ["", "Connected", "{", "[]", "{\"state\":5}"] { assert_eq!(s(bad), None, "{bad}"); }
        // Damaged lists: cut off anywhere, and lines that make no sense
        for n in 0..EXAMPLE.len() { if EXAMPLE.is_char_boundary(n) { places(&EXAMPLE[..n]); places(&EXAMPLE[n..]); } }
        assert!(places("\t\tse-x-1 (1)\n\tCity (abc)\nno code\nToo long (abcdefgh)\n\tA (bcd)\n").is_empty());
    }
    /// A tool that fails, and one that never ends.
    #[test]
    fn waits_only_so_long() {
        let sys = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        assert!(ask_program(&sys.join("where.exe"), &["cmd.exe"], Duration::from_secs(5)).unwrap().to_lowercase().contains("cmd.exe"));
        assert!(!ask_program(&sys.join("where.exe"), &["no-such-program-at-all.exe"], Duration::from_secs(5)).unwrap_err().is_empty());
        let t = Instant::now();
        assert!(ask_program(&sys.join("ping.exe"), &["-n", "20", "127.0.0.1"], Duration::from_millis(300)).is_err() && t.elapsed().as_secs() < 3);
        assert!(ask_program(&sys.join("nothing here.exe"), &[], Duration::from_secs(1)).is_err());
    }
    /// The real one, only read: how much there is, never where.
    #[test]
    #[ignore = "needs Mullvad"]
    fn on_this_pc() {
        let Some(t) = tool() else { return println!("no Mullvad") };
        let ask = |a: &[&str]| ask_program(&t, a, Duration::from_secs(10));
        let l = places(&ask(&["relay", "list"]).unwrap());
        println!("{} countries, {} cities, {} servers", l.len(), l.iter().map(|c| c.cities.len()).sum::<usize>(), l.iter().flat_map(|c| &c.cities).map(|c| c.hosts.len()).sum::<usize>());
        assert!(l.len() > 30 && l.iter().all(|c| c.cities.iter().all(|x| !x.hosts.is_empty())));
        println!("state {:?}", state(ask(&["status", "--json"]).unwrap().trim()).unwrap().stand);
    }
}
