//! The numbers. A thread of its own collects them, and stands still while nobody looks.
use super::machine::{Machine, Watch};
use crate::{sys::{apps, procs::{self, Lister, Open, Raw}, stats, windows as open}, ui::win};
use std::{collections::HashMap, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}}, thread::Thread, time::{Duration, Instant}};
use windows::Win32::{Foundation::HWND, System::{Com::*, Threading::*}, UI::WindowsAndMessaging::IsHungAppWindow};

/// What stays the same for as long as a process lives.
#[derive(Default, Debug)]
pub struct Facts { pub title: String, pub path: String, pub maker: String, pub command: String, pub user: String, pub arch: &'static str, pub raised: bool, /** It belongs to Windows. */ pub system: bool, /** What it does for Windows, if it is a host of services: their names, and as people read them. */ pub services: Vec<(String, String)> }

#[derive(Clone, Default, Debug)]
pub struct Proc { pub raw: Raw, pub facts: Arc<Facts>, /** Part of the whole PC, 0 to 1. */ pub cpu: f32, pub disk: f64, pub net: f64, pub gpu: f32, pub eased: bool, pub hung: bool, /** Its windows, by title. */ pub windows: Vec<(isize, String)> }

pub struct Snap { pub procs: Vec<Proc>, pub pc: Machine }

struct Known { born: i64, open: Option<Open>, /** May be asked about the graphics card. */ deep: bool, facts: Arc<Facts>, ran: u64, disk: u64, net: Option<u64>, engines: Vec<(usize, u64)>, seen: u32 }

/// The other end of the thread.
pub struct Sampler { /** Milliseconds between two looks, 0: none. */ pace: Arc<AtomicU32>, on: Arc<AtomicBool>, who: Thread }
impl Sampler {
    /// `message` comes with a Box<Snap> in w.
    pub fn new(to: HWND, message: u32, pace: u32) -> Sampler {
        let (p, on, to) = (Arc::new(AtomicU32::new(pace)), Arc::new(AtomicBool::new(true)), to.0 as isize);
        let (mine, runs) = (p.clone(), on.clone());
        let t = std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let mut c = Collector::default();
            while runs.load(SeqCst) {
                let began = Instant::now();
                let first = c.last.is_none();
                win::post(HWND(to as _), message, Box::into_raw(Box::new(c.look())) as usize, 0);
                // The first look has nothing to compare with, so the second follows at once
                let pause = match mine.load(SeqCst) { 0 => { std::thread::park(); c.last = None; continue } _ if first => 250, n => n };
                std::thread::park_timeout(Duration::from_millis(pause as u64).saturating_sub(began.elapsed()));
            }
            unsafe { CoUninitialize(); }
        });
        Sampler { pace: p, on, who: t.thread().clone() }
    }
    pub fn pace(&self, ms: u32) { if self.pace.swap(ms, SeqCst) != ms { self.who.unpark(); } }
}
impl Drop for Sampler { fn drop(&mut self) { self.on.store(false, SeqCst); self.who.unpark(); } }

#[derive(Default)]
pub struct Collector { lister: Lister, known: HashMap<u32, Known>, last: Option<Instant>, watcher: open::Watcher, machine: Watch, titles: HashMap<String, (String, String)>, looks: u32 }
impl Collector {
    pub fn look(&mut self) -> Snap {
        let now = Instant::now();
        let span = self.last.replace(now).map(|t| now.duration_since(t).as_secs_f64().max(0.001));
        self.looks += 1;
        let list = self.lister.read();
        let pc = self.machine.look(span);
        let mut windows: HashMap<u32, Vec<(isize, String)>> = HashMap::new();
        for w in self.watcher.list() { windows.entry(open::process_of(HWND(w.h as _))).or_default().push((w.h, w.title)); }
        let cores = pc.cores.len().max(1) as f64;
        // The services are only asked for when a host of them is new
        let mut services: Option<HashMap<u32, Vec<(String, String)>>> = None;
        let mut procs = Vec::with_capacity(list.len());
        for raw in list {
            let new = self.known.get(&raw.id).is_none_or(|k| k.born != raw.born);
            if new {
                let deep = procs::open(raw.id, PROCESS_QUERY_INFORMATION);
                let k = Known { born: raw.born, deep: deep.is_some(), open: deep.or_else(|| procs::open(raw.id, PROCESS_QUERY_LIMITED_INFORMATION)), facts: Arc::default(), ran: raw.ran, disk: raw.read + raw.written, net: None, engines: vec![], seen: 0 };
                let facts = self.facts(&raw, &k, &mut services);
                self.known.insert(raw.id, Known { facts: Arc::new(facts), ..k });
            }
            let k = self.known.get_mut(&raw.id).unwrap();
            let fresh = std::mem::replace(&mut k.seen, self.looks) + 1 != self.looks || new;
            let disk = raw.read + raw.written;
            let net = k.open.as_ref().and_then(|o| o.net()).map(|n| n.0 + n.1);
            let mut p = Proc { facts: k.facts.clone(), eased: k.open.as_ref().is_some_and(|o| o.eased()), windows: windows.remove(&raw.id).unwrap_or_default(), ..Default::default() };
            p.hung = p.windows.iter().any(|w| unsafe { IsHungAppWindow(HWND(w.0 as _)) }.as_bool());
            if let Some(s) = span.filter(|_| !fresh) {
                p.cpu = (raw.ran.saturating_sub(k.ran) as f64 / 1e7 / s / cores).clamp(0.0, 1.0) as f32;
                p.disk = disk.saturating_sub(k.disk) as f64 / s;
                if let (Some(a), Some(b)) = (k.net, net) { p.net = b.saturating_sub(a) as f64 / s; }
            }
            // Hardly any process uses the graphics card. The others are looked at now and then, a few with each round
            if k.deep && let Some(o) = &k.open && (!k.engines.is_empty() || new || (raw.id / 4 + self.looks).is_multiple_of(8)) {
                let mut had = std::mem::take(&mut k.engines);
                for (n, e) in self.machine.engines.iter().enumerate() {
                    let Some(ran) = stats::engine_ran(e.0, e.1, o.0.0 as usize).filter(|r| *r > 0) else { continue };
                    if let (Some(s), Some(h)) = (span, had.iter().find(|h| h.0 == n)) { p.gpu = p.gpu.max((ran.saturating_sub(h.1) as f64 / 1e7 / s).clamp(0.0, 1.0) as f32); }
                    k.engines.push((n, ran));
                }
                had.clear();
            }
            (k.ran, k.disk, k.net) = (raw.ran, disk, net);
            p.raw = raw;
            procs.push(p);
        }
        let looks = self.looks;
        self.known.retain(|_, k| k.seen == looks);
        Snap { procs, pc }
    }
    fn facts(&mut self, raw: &Raw, k: &Known, services: &mut Option<HashMap<u32, Vec<(String, String)>>>) -> Facts {
        let path = procs::path_of(raw.id);
        let mut f = Facts { command: k.open.as_ref().map(|o| o.command()).unwrap_or_default(), arch: k.open.as_ref().map_or("", |o| o.arch()), ..Default::default() };
        (f.user, f.raised) = k.open.as_ref().map(|o| o.user()).unwrap_or_default();
        // Nobody may ask those that belong to Windows, and they all run in the first session
        if f.user.is_empty() && raw.session == 0 { f.user = "SYSTEM".into(); }
        if path.is_empty() || !path.contains(":\\") { (f.title, f.system) = (match raw.name.as_str() { "" => "System".into(), n => apps::spaced(n.trim_end_matches(".exe")) }, true); return f; }
        let (title, maker) = self.titles.entry(path.to_lowercase()).or_insert_with(|| (title(&path), apps::told(&path, "CompanyName").unwrap_or_default())).clone();
        let low = path.to_lowercase();
        f.system = low.starts_with(&windows_folder()) && !low.contains(r"\systemapps\") || f.maker.starts_with("Microsoft") && raw.session == 0;
        if low.ends_with(r"\svchost.exe") { f.services = services.get_or_insert_with(super::services::hosted).get(&raw.id).cloned().unwrap_or_default(); }
        f.title = match f.services.as_slice() { [] => title, [one] => format!("Service Host: {}", one.1), l => format!("Service Host: {} services", l.len()) };
        (f.maker, f.path) = (maker, path);
        f
    }
}
/// What a program calls itself. Those of Windows with names nobody knows get one that says what they are.
pub fn title(path: &str) -> String {
    const KNOWN: [(&str, &str); 6] = [("antibloat.exe", "AntiBloat"), ("msmpeng.exe", "Microsoft Defender"), ("mpdefendercoreservice.exe", "Microsoft Defender core"), ("nissrv.exe", "Microsoft Defender network"), ("tabtip.exe", "Touch keyboard"), ("taskhostw.exe", "Host for Windows tasks")];
    let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    if let Some(k) = KNOWN.iter().find(|k| k.0 == exe) { return k.1.into(); }
    // Longer names than in the dock have room here
    apps::told(path, "FileDescription").map(|d| d.replace(['®', '™'], "").trim().to_string()).filter(|d| (2..=48).contains(&d.chars().count()) && !d.to_lowercase().ends_with(".exe")).unwrap_or_else(|| apps::name_of(path))
}
pub fn windows_folder() -> String { format!("{}\\", std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_of_all_processes() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut c = Collector::default();
        c.look();
        // Something to measure: one core at work
        let t = Instant::now();
        let mut n = 0u64;
        while t.elapsed().as_millis() < 500 { n = std::hint::black_box(n.wrapping_mul(31) + 7); }
        let began = Instant::now();
        let s = c.look();
        println!("second look took {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
        let me = s.procs.iter().find(|p| p.raw.id == std::process::id()).unwrap();
        let one = 1.0 / s.pc.cores.len() as f32;
        assert!(me.cpu > one * 0.6, "{} of {one}", me.cpu);
        let all: f32 = s.procs.iter().filter(|p| p.raw.id != 0).map(|p| p.cpu).sum();
        assert!(all <= 1.05, "{all}");
        assert!(s.procs.iter().all(|p| !p.facts.title.is_empty() || p.raw.id == 0), "{:?}", s.procs.iter().find(|p| p.facts.title.is_empty()));
        assert!(s.procs.iter().any(|p| !p.facts.services.is_empty()), "no host of services");
        let mut top: Vec<&Proc> = s.procs.iter().filter(|p| p.raw.id != 0).collect();
        top.sort_by(|a, b| b.gpu.total_cmp(&a.gpu));
        for p in top.iter().take(3) { println!("{} gpu {:.1} % cpu {:.1} % net {:.0} disk {:.0}", p.facts.title, p.gpu * 100.0, p.cpu * 100.0, p.net, p.disk); }
        println!("{:#?}", s.pc);
    }
}
