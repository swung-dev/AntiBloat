//! Sampling thread. Stops while the window is minimised.
use super::machine::{Machine, Watch};
use crate::{sys::{apps, procs::{self, Lister, Open, Raw}, stats, windows as open}, ui::win};
use std::{collections::HashMap, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}}, thread::Thread, time::{Duration, Instant}};
use windows::Win32::{Foundation::HWND, System::{Com::*, Threading::*}, UI::WindowsAndMessaging::IsHungAppWindow};

/// Per-process data that never changes
#[derive(Default, Debug)]
pub struct Facts { pub title: String, pub path: String, pub maker: String, pub command: String, pub user: String, pub arch: &'static str, pub raised: bool, pub system: bool, /** The PC stops without it */ pub vital: bool, /** Hosted services: names and display names */ pub services: Vec<(String, String)> }

#[derive(Clone, Default, Debug)]
pub struct Proc { pub raw: Raw, pub facts: Arc<Facts>, /** Share of the whole PC */ pub cpu: f32, pub disk: f64, pub net: f64, pub gpu: f32, pub eased: bool, pub hung: bool, /** Window titles */ pub windows: Vec<(isize, String)> }

pub struct Snap { pub procs: Vec<Proc>, pub pc: Machine }
/// What the page in front shows. Nothing else is asked for: the processes, what each of them loads, and all about the devices.
pub const PROCS: u32 = 1; pub const LOADS: u32 = 2; pub const DEVICES: u32 = 4;

struct Known { born: i64, open: Option<Open>, /** GPU can be queried */ deep: bool, facts: Arc<Facts>, ran: u64, disk: u64, /** Bytes, and when it was asked */ net: Option<(u64, Instant)>, /** How long each part of the graphics card has worked for it, and when that was asked: not at every look */ engines: Vec<(usize, u64)>, asked: Option<Instant>, eased: bool, seen: u32 }

pub struct Sampler { /** 0: paused */ pace: Arc<AtomicU32>, want: Arc<AtomicU32>, on: Arc<AtomicBool>, who: Thread }
impl Sampler {
    /// `message` carries what `look` says in a Box in w
    pub fn new(to: HWND, message: u32, pace: u32, want: u32) -> Sampler {
        let (pace, want, on, to) = (Arc::new(AtomicU32::new(pace)), Arc::new(AtomicU32::new(want)), Arc::new(AtomicBool::new(true)), to.0 as isize);
        let (p, w, runs) = (pace.clone(), want.clone(), on.clone());
        let t = std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut c, mut had) = (Collector::default(), 0);
            while runs.load(SeqCst) {
                let (began, now) = (Instant::now(), w.load(SeqCst));
                win::post(HWND(to as _), message, Box::into_raw(Box::new(c.look(now))) as usize, 0);
                // Two samples are needed for a rate, so the second one comes right after
                let first = now & !std::mem::replace(&mut had, now) != 0;
                // On a slow PC less often, so that it takes no more than one part in fifty of a core
                let pause = match p.load(SeqCst) { 0 => { std::thread::park(); (c.last, had) = (None, 0); continue } _ if first => 250, n => n.max((began.elapsed().as_millis() as u32 * 50).min(2000)) };
                std::thread::park_timeout(Duration::from_millis(pause as u64).saturating_sub(began.elapsed()));
            }
            unsafe { CoUninitialize(); }
        });
        Sampler { pace, want, on, who: t.thread().clone() }
    }
    pub fn pace(&self, ms: u32) { if self.pace.swap(ms, SeqCst) != ms { self.who.unpark(); } }
    pub fn want(&self, what: u32) { if what & !self.want.swap(what, SeqCst) != 0 && self.pace.load(SeqCst) > 0 { self.who.unpark(); } }
}
impl Drop for Sampler { fn drop(&mut self) { self.on.store(false, SeqCst); self.who.unpark(); } }

#[derive(Default)]
pub struct Collector { lister: Lister, known: HashMap<u32, Known>, last: Option<Instant>, watcher: open::Watcher, machine: Watch, titles: HashMap<String, (String, String)>, looks: u32 }
impl Collector {
    /// Without the processes if nobody looks at them
    pub fn look(&mut self, want: u32) -> (Option<Vec<Proc>>, Machine) {
        let now = Instant::now();
        let span = self.last.replace(now).map(|t| now.duration_since(t).as_secs_f64().max(0.001));
        self.looks += 1;
        let pc = self.machine.look(span, want & DEVICES != 0);
        if want & PROCS == 0 { return (None, pc); }
        let (list, loads) = (self.lister.read(), want & LOADS != 0);
        let mut windows: HashMap<u32, Vec<(isize, String)>> = HashMap::new();
        for w in self.watcher.list() { windows.entry(open::process_of(HWND(w.h as _))).or_default().push((w.h, w.title)); }
        let cores = pc.cores.len().max(1) as f64;
        // Only when a new svchost shows up
        let mut services: Option<HashMap<u32, Vec<(String, String)>>> = None;
        let mut procs = Vec::with_capacity(list.len());
        for raw in list {
            let new = self.known.get(&raw.id).is_none_or(|k| k.born != raw.born);
            if new {
                let deep = procs::open(raw.id, PROCESS_QUERY_INFORMATION);
                let k = Known { born: raw.born, deep: deep.is_some(), open: deep.or_else(|| procs::open(raw.id, PROCESS_QUERY_LIMITED_INFORMATION)), facts: Arc::default(), ran: raw.ran, disk: raw.read + raw.written, net: None, engines: vec![], asked: None, eased: false, seen: 0 };
                let facts = self.facts(&raw, &k, &mut services);
                self.known.insert(raw.id, Known { facts: Arc::new(facts), ..k });
            }
            let k = self.known.get_mut(&raw.id).unwrap();
            let fresh = std::mem::replace(&mut k.seen, self.looks) + 1 != self.looks || new;
            let disk = raw.read + raw.written;
            // Idle processes take turns with what each of them has to be asked for
            let turn = loads && (new || (raw.id / 4 + self.looks).is_multiple_of(8));
            if turn { k.eased = k.open.as_ref().is_some_and(|o| o.eased()); }
            let net = k.open.as_ref().filter(|_| turn || loads && raw.ran != k.ran).and_then(|o| o.net()).map(|n| (n.0 + n.1, now));
            let mut p = Proc { facts: k.facts.clone(), eased: k.eased, windows: windows.remove(&raw.id).unwrap_or_default(), ..Default::default() };
            p.hung = p.windows.iter().any(|w| unsafe { IsHungAppWindow(HWND(w.0 as _)) }.as_bool());
            if let Some(s) = span.filter(|_| !fresh) {
                p.cpu = (raw.ran.saturating_sub(k.ran) as f64 / 1e7 / s / cores).clamp(0.0, 1.0) as f32;
                p.disk = disk.saturating_sub(k.disk) as f64 / s;
                if let (Some(a), Some(b)) = (k.net, net) { p.net = b.0.saturating_sub(a.0) as f64 / now.duration_since(a.1).as_secs_f64().max(0.001); }
            }
            // GPU counters are expensive: rotate through idle processes
            if k.deep && let Some(o) = &k.open && loads && (!k.engines.is_empty() || turn) {
                let had = std::mem::take(&mut k.engines);
                let span = k.asked.replace(now).map(|a| now.duration_since(a).as_secs_f64().max(0.001));
                for (n, e) in self.machine.engines.iter().enumerate() {
                    let Some(ran) = stats::engine_ran(e.0, e.1, o.0.0 as usize).filter(|r| *r > 0) else { continue };
                    if let (Some(s), Some(h)) = (span, had.iter().find(|h| h.0 == n)) { p.gpu = p.gpu.max(busy(ran.saturating_sub(h.1), s)); }
                    k.engines.push((n, ran));
                }
            }
            (k.ran, k.disk, k.net) = (raw.ran, disk, net.or(k.net));
            p.raw = raw;
            procs.push(p);
        }
        let looks = self.looks;
        self.known.retain(|_, k| k.seen == looks);
        (Some(procs), pc)
    }
    fn facts(&mut self, raw: &Raw, k: &Known, services: &mut Option<HashMap<u32, Vec<(String, String)>>>) -> Facts {
        let path = procs::path_of(raw.id);
        let mut f = Facts { command: k.open.as_ref().map(|o| o.command()).unwrap_or_default(), arch: k.open.as_ref().map_or("", |o| o.arch()), ..Default::default() };
        (f.user, f.raised) = k.open.as_ref().map(|o| o.user()).unwrap_or_default();
        f.vital = vital(&raw.name, &path, k.open.as_ref().is_some_and(|o| o.critical()));
        // Session 0 processes can't be opened
        if f.user.is_empty() && raw.session == 0 { f.user = "SYSTEM".into(); }
        if path.is_empty() || !path.contains(":\\") { (f.title, f.system) = (match raw.name.as_str() { "" => "System".into(), n => apps::spaced(n.trim_end_matches(".exe")) }, true); return f; }
        let (title, maker) = self.titles.entry(path.to_lowercase()).or_insert_with(|| (title(&path), apps::told(&path, "CompanyName").unwrap_or_default())).clone();
        let low = path.to_lowercase();
        f.system = low.starts_with(windows_folder()) && !low.contains(r"\systemapps\") || f.maker.starts_with("Microsoft") && raw.session == 0;
        if low.ends_with(r"\svchost.exe") { f.services = services.get_or_insert_with(super::services::hosted).get(&raw.id).cloned().unwrap_or_default(); }
        // Windows restarts the PC when one of these ends. Only an administrator may ask it which ones they are.
        f.vital |= f.services.iter().any(|s| ["RpcSs", "DcomLaunch", "LSM"].iter().any(|n| s.0.eq_ignore_ascii_case(n)));
        f.title = match f.services.as_slice() { [] => title, [one] => format!("Service Host: {}", one.1), l => format!("Service Host: {} services", l.len()) };
        (f.maker, f.path) = (maker, path);
        f
    }
}
/// Share of `s` seconds that a part of the graphics card has worked. `worked`: in 100 ns
fn busy(worked: u64, s: f64) -> f32 { (worked as f64 / 1e7 / s).clamp(0.0, 1.0) as f32 }
/// Windows stops without these. A name counts only in its folder, because everybody can use it. No path at all: a part of the kernel.
fn vital(name: &str, path: &str, critical: bool) -> bool {
    const THEY: [&str; 7] = ["smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe"];
    let name = name.to_lowercase();
    critical || path.is_empty() || THEY.contains(&name.as_str()) && path.to_lowercase() == format!("{}system32\\{name}", windows_folder())
}
/// Display name, with descriptions for cryptic system processes
pub fn title(path: &str) -> String {
    const KNOWN: [(&str, &str); 6] = [("hyperdesktop.exe", "Hyper-Suite"), ("msmpeng.exe", "Microsoft Defender"), ("mpdefendercoreservice.exe", "Microsoft Defender core"), ("nissrv.exe", "Microsoft Defender network"), ("tabtip.exe", "Touch keyboard"), ("taskhostw.exe", "Host for Windows tasks")];
    let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    if let Some(k) = KNOWN.iter().find(|k| k.0 == exe) { return k.1.into(); }
    apps::told(path, "FileDescription").map(|d| d.replace(['®', '™'], "").trim().to_string()).filter(|d| (2..=48).contains(&d.chars().count()) && !d.to_lowercase().ends_with(".exe")).unwrap_or_else(|| apps::name_of(path))
}
/// In small letters and with a backslash behind it
pub fn windows_folder() -> &'static str {
    static AT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| crate::sys::system("explorer.exe").to_string_lossy().to_lowercase().trim_end_matches("explorer.exe").into());
    &AT
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: u32 = PROCS | LOADS | DEVICES;
    /// Somebody looks at another page for ten seconds, and half a second of work was done meanwhile
    #[test]
    fn a_pause_is_no_load() {
        assert!((super::busy(5_000_000, 10.0) - 0.05).abs() < 1e-6 && super::busy(5_000_000, 0.25) == 1.0);
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut c = Collector::default();
        for _ in 0..2 { c.look(ALL); }
        let at = c.known.values().filter_map(|k| k.asked).max().unwrap();
        c.look(PROCS);
        assert_eq!(c.known.values().filter_map(|k| k.asked).max(), Some(at), "not asked, so the time goes on from there");
    }
    /// Only what is wanted is asked for, and a name is not enough to be protected
    #[test]
    fn asks_and_protects_what_it_should() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut c = Collector::default();
        assert!(c.look(0).0.is_none() && c.look(DEVICES).0.is_none() && c.known.is_empty());
        let l = c.look(PROCS).0.unwrap();
        assert!(l.iter().all(|p| p.gpu == 0.0 && p.net == 0.0) && c.known.values().all(|k| k.engines.is_empty() && k.net.is_none()));
        let is = |n: &str| l.iter().filter(|p| p.raw.name.eq_ignore_ascii_case(n)).collect::<Vec<_>>();
        for n in ["System", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "smss.exe", "winlogon.exe"] { assert!(!is(n).is_empty() && is(n).iter().all(|p| p.facts.vital), "{n}"); }
        assert!(l.iter().any(|p| p.facts.vital && p.facts.services.iter().any(|s| s.0 == "RpcSs")), "Windows itself says so of this one");
        assert!(is("explorer.exe").iter().chain(&is("dwm.exe")).all(|p| !p.facts.vital) && l.iter().find(|p| p.raw.id == std::process::id()).is_some_and(|p| !p.facts.vital));
        assert!(!vital("csrss.exe", r"C:\Users\me\csrss.exe", false) && vital("CSRSS.EXE", &format!("{}System32\\csrss.exe", windows_folder()), false));
    }
    /// Where the time of a look goes
    #[test]
    #[ignore = "measures"]
    fn what_a_look_costs() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut c = Collector::default();
        for _ in 0..3 { c.look(ALL); }
        let l = c.lister.read();
        let time = |what: &str, n: u32, f: &mut dyn FnMut()| { let mut all = 0.0; for _ in 0..n { /* as in the program, where everything has cooled down in between */ std::thread::sleep(Duration::from_millis(400)); let t = Instant::now(); f(); all += t.elapsed().as_secs_f64(); } println!("{:8.3} ms  {what}", all * 1000.0 / n as f64); };
        for (what, want) in [("all of it", ALL), ("Processes", PROCS | LOADS), ("Connections", PROCS), ("Performance", DEVICES), ("Services", 0)] { c.look(want); time(what, 6, &mut || { c.look(want); }); }
        time("machine", 6, &mut || { c.machine.look(Some(1.0), false); });
        time("list of processes", 6, &mut || { c.lister.read(); });
        time("windows", 6, &mut || { c.watcher.list(); });
        time("network of each", 6, &mut || for p in &l { if let Some(o) = c.known.get(&p.id).and_then(|k| k.open.as_ref()) { std::hint::black_box(o.net()); } });
        time("efficiency mode of each", 6, &mut || for p in &l { if let Some(o) = c.known.get(&p.id).and_then(|k| k.open.as_ref()) { std::hint::black_box(o.eased()); } });
        let e = c.machine.engines.clone();
        time(&format!("{} engines", e.len()), 6, &mut || for e in &e { stats::engine_ran(e.0, e.1, 0); });
        time("heat", 6, &mut || { stats::heat(); });
        time("cores", 6, &mut || { procs::cores(); });
        time("adapters", 4, &mut || { crate::sys::nets::adapters(); });
        let a = crate::sys::nets::adapters();
        time("counters of the adapters", 6, &mut || { crate::sys::nets::rows(a.keys().copied()); });
        println!("{} processes, {} open, {} of them deep", l.len(), c.known.values().filter(|k| k.open.is_some()).count(), c.known.values().filter(|k| k.deep).count());
    }
    #[test]
    fn numbers_of_all_processes() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut c = Collector::default();
        // What Windows says that this process has worked, however busy the PC is
        let worked = || { let (mut a, mut b, mut k, mut u) = Default::default(); unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u) }.unwrap(); [k, u].iter().map(|t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).sum::<u64>() as f64 / 1e7 };
        // Other tests work in this process as well, and may begin or end between the two looks. One undisturbed pair is enough, a wrong sum would never fit.
        let (procs, pc) = (1..).find_map(|round| {
            c.look(ALL);
            let (t, before) = (Instant::now(), worked());
            let mut n = 0u64;
            while t.elapsed().as_millis() < 500 { n = std::hint::black_box(n.wrapping_mul(31) + 7); }
            let began = Instant::now();
            let (procs, pc) = c.look(ALL);
            let (procs, want) = (procs.unwrap(), ((worked() - before) / t.elapsed().as_secs_f64()) as f32 / pc.cores.len() as f32);
            println!("second look took {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
            let me = procs.iter().find(|p| p.raw.id == std::process::id()).unwrap();
            let fits = me.cpu > 0.0 && (me.cpu / want - 1.0).abs() < 0.35;
            assert!(fits || round < 6, "{} instead of {want}", me.cpu);
            fits.then_some((procs, pc))
        }).unwrap();
        let all: f32 = procs.iter().filter(|p| p.raw.id != 0).map(|p| p.cpu).sum();
        assert!(all <= 1.05, "{all}");
        assert!(procs.iter().all(|p| !p.facts.title.is_empty() || p.raw.id == 0), "{:?}", procs.iter().find(|p| p.facts.title.is_empty()));
        assert!(procs.iter().any(|p| !p.facts.services.is_empty()), "no host of services");
        let mut top: Vec<&Proc> = procs.iter().filter(|p| p.raw.id != 0).collect();
        top.sort_by(|a, b| b.gpu.total_cmp(&a.gpu));
        for p in top.iter().take(3) { println!("{} gpu {:.1} % cpu {:.1} % net {:.0} disk {:.0}", p.facts.title, p.gpu * 100.0, p.cpu * 100.0, p.net, p.disk); }
        println!("{pc:#?}");
    }
}
