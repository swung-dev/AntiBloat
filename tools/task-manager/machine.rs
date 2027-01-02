//! CPU, memory, disk, network and GPU counters.
use crate::sys::{nets, procs, stats};
use std::collections::HashMap;
use windows::{
    Win32::{NetworkManagement::IpHelper::IF_TYPE_IEEE80211, Storage::FileSystem::*, System::{IO::DeviceIoControl, Performance::*, ProcessStatus::*, SystemInformation::*, Threading::*}},
    core::{HSTRING, w},
};

#[derive(Clone, Default, Debug)]
pub struct Memory { pub total: u64, pub used: u64, /** Standby memory */ pub cached: u64, pub commit: u64, pub limit: u64, pub paged: u64, pub fixed: u64 }
#[derive(Clone, Default, Debug)]
pub struct Disk { pub id: u32, /** Drive letters */ pub drives: String, pub model: String, pub solid: bool, pub size: u64, pub busy: f32, pub read: f64, pub written: f64, /** Response time in ms */ pub wait: f32 }
#[derive(Clone, Default, Debug)]
pub struct Net { pub id: u64, pub name: String, pub model: String, pub radio: bool, pub speed: u64, pub down: f64, pub up: f64, pub address: Vec<String> }
#[derive(Clone, Default, Debug)]
pub struct Card { pub name: String, pub load: f32, pub engines: Vec<(&'static str, f32)>, pub used: u64, pub total: u64, pub shared: u64, pub heat: u32 }
#[derive(Clone, Default, Debug)]
pub struct Machine { pub cpu: f32, pub cores: Vec<f32>, pub mhz: f32, pub processes: u32, pub threads: u32, pub handles: u32, pub memory: Memory, pub disks: Vec<Disk>, pub nets: Vec<Net>, pub cards: Vec<Card> }

#[repr(C)] #[derive(Clone, Copy, Default)]
struct Work { read: i64, written: i64, read_time: i64, write_time: i64, idle: i64, reads: u32, writes: u32, queue: u32, split: u32, at: i64, number: u32, name: [u16; 8] }
struct Drive { disk: Disk, open: procs::Open, was: Option<Work> }

/// An engine of a graphics card when it was asked last
#[derive(Clone, Default)]
struct Ran { was: Option<(u64, std::time::Instant)>, load: f32 }
#[derive(Default)]
pub struct Watch { looks: u32, cores: Vec<(u64, u64)>, drives: Vec<Drive>, traffic: HashMap<u64, (u64, u64)>, address: HashMap<u64, Vec<String>>, cards: Vec<stats::Card>, pub engines: Vec<([u32; 2], u32)>, ran: Vec<Ran>, heat: u32, /** Looks at the page about the devices */ whole: u32, clock: Option<Clock> }

/// Actual clock speed and the memory that is only kept for later, from the performance counters
struct Clock { query: PDH_HQUERY, counter: PDH_HCOUNTER, kept: Vec<PDH_HCOUNTER>, base: f32 }
impl Clock {
    fn new() -> Option<Clock> {
        let (mut query, mut counter) = Default::default();
        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) != 0 { return None; }
            if PdhAddEnglishCounterW(query, w!("\\Processor Information(_Total)\\% Processor Performance"), 0, &mut counter) != 0 { let _ = PdhCloseQuery(query); return None; }
        }
        let kept = [w!("\\Memory\\Standby Cache Normal Priority Bytes"), w!("\\Memory\\Standby Cache Reserve Bytes"), w!("\\Memory\\Standby Cache Core Bytes")].into_iter().filter_map(|n| { let mut c = PDH_HCOUNTER::default(); (unsafe { PdhAddEnglishCounterW(query, n, 0, &mut c) } == 0).then_some(c) }).collect();
        unsafe { PdhCollectQueryData(query); }
        let base = crate::sys::reg::dword(crate::sys::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0) as f32;
        Some(Clock { query, counter, kept, base })
    }
    /// Megahertz, and bytes that are free when somebody needs them. `None`: Windows does not say.
    fn read(&self) -> (f32, Option<u64>) {
        // PDH_FMT_NOCAP100, turbo goes above 100 %
        let of = |c: PDH_HCOUNTER| { let mut v = PDH_FMT_COUNTERVALUE::default(); unsafe { (PdhGetFormattedCounterValue(c, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), None, &mut v) == 0).then_some(v.Anonymous.doubleValue) } };
        if unsafe { PdhCollectQueryData(self.query) } != 0 { return (self.base, None); }
        (of(self.counter).map_or(self.base, |v| self.base * v as f32 / 100.0), if self.kept.len() == 3 { self.kept.iter().map(|c| of(*c).map(|v| v as u64)).sum() } else { None })
    }
}
impl Drop for Clock { fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } } }

fn ask<T: Default>(h: &procs::Open, code: u32, question: &[u32]) -> Option<T> {
    let (mut v, mut n) = (T::default(), 0);
    unsafe { DeviceIoControl(h.0, code, (!question.is_empty()).then_some(question.as_ptr() as _), size_of_val(question) as u32, Some(&mut v as *mut T as _), size_of::<T>() as u32, Some(&mut n), None) }.ok().map(|_| v)
}
/// No access rights, enough for IOCTL queries
fn device(path: &str) -> Option<procs::Open> { unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(procs::Open) }
fn drives() -> Vec<Drive> {
    let mut letters: HashMap<u32, Vec<String>> = HashMap::new();
    let all = unsafe { GetLogicalDrives() };
    for n in (0..26u8).filter(|n| all >> n & 1 == 1) {
        let c = (b'A' + n) as char;
        // Drive letter to disk number. 7: FILE_DEVICE_DISK.
        if let Some(d) = device(&format!(r"\\.\{c}:")).and_then(|h| ask::<[u32; 3]>(&h, 0x2D1080, &[])) && d[0] == 7 { letters.entry(d[1]).or_default().push(format!("{c}:")); }
    }
    (0..32).filter_map(|id| {
        let open = device(&format!(r"\\.\PhysicalDrive{id}"))?;
        #[derive(Clone, Copy)] struct Words([u32; 256]);
        impl Default for Words { fn default() -> Words { Words([0; 256]) } }
        // Geometry, followed by the size
        let size = ask::<Words>(&open, 0x700A0, &[]).map_or(0, |w| w.0[6] as u64 | (w.0[7] as u64) << 32);
        if size == 0 { return None; }
        let model = ask::<Words>(&open, 0x2D1400, &[0, 0, 0]).map(|w| {
            let b: Vec<u8> = w.0.iter().flat_map(|v| v.to_le_bytes()).collect();
            let text = |at: u32| b.get(at as usize..).filter(|_| at > 0).map(|s| String::from_utf8_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string()).unwrap_or_default();
            format!("{} {}", text(w.0[3]), text(w.0[4])).trim().to_string()
        }).unwrap_or_default();
        // No seek penalty: SSD
        let solid = ask::<[u32; 3]>(&open, 0x2D1400, &[7, 0, 0]).is_some_and(|w| w[2] as u8 == 0);
        Some(Drive { disk: Disk { id, drives: letters.get(&id).map(|l| l.join(" ")).unwrap_or_default(), model, solid, size, ..Default::default() }, open, was: None })
    }).collect()
}
fn text(s: &[u16]) -> String { String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])) }

impl Watch {
    /// `span`: seconds since the last sample. `whole`: with what only the page about the devices shows.
    pub fn look(&mut self, span: Option<f64>, whole: bool) -> Machine {
        let mut m = Machine::default();
        let s = span.unwrap_or(1.0);
        if self.looks.is_multiple_of(10) {
            let mut new = drives();
            for d in &mut new { d.was = self.drives.iter().find(|o| o.disk.id == d.disk.id).and_then(|o| o.was); }
            self.drives = new;
            self.address = nets::adapters();
            if self.looks.is_multiple_of(60) {
                self.cards = stats::all_cards();
                self.engines = self.cards.iter().flat_map(|c| c.engines.iter().map(|e| (c.luid, e.0))).collect();
                self.ran.clear();
            }
        }
        self.looks += 1;
        let now = procs::cores();
        m.cores = now.iter().enumerate().map(|(n, c)| self.cores.get(n).map_or(0.0, |o| { let all = c.1.saturating_sub(o.1); if all == 0 { 0.0 } else { (1.0 - c.0.saturating_sub(o.0) as f32 / all as f32).clamp(0.0, 1.0) } })).collect();
        self.cores = now;
        m.cpu = m.cores.iter().sum::<f32>() / m.cores.len().max(1) as f32;
        if !whole { self.clock = None; } else if self.clock.is_none() { self.clock = Clock::new(); }
        let (mhz, kept) = self.clock.as_ref().map_or((0.0, None), |c| c.read());
        m.mhz = mhz;
        unsafe {
            let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
            if GetPerformanceInfo(&mut p, p.cb).is_ok() {
                let k = p.PageSize as u64;
                let b = |v: usize| v as u64 * k;
                (m.processes, m.threads, m.handles) = (p.ProcessCount, p.ThreadCount, p.HandleCount);
                m.memory = Memory { total: b(p.PhysicalTotal), used: b(p.PhysicalTotal - p.PhysicalAvailable), cached: kept.unwrap_or(b(p.SystemCache)).min(b(p.PhysicalAvailable)), commit: b(p.CommitTotal), limit: b(p.CommitLimit), paged: b(p.KernelPaged), fixed: b(p.KernelNonpaged) };
            }
        }
        for d in &mut self.drives {
            let mut x = d.disk.clone();
            let now = ask::<Work>(&d.open, 0x70020, &[]);
            if let (Some(n), Some(o)) = (now, d.was) && span.is_some() {
                let time = (n.at - o.at).max(1) as f32;
                x.busy = (1.0 - (n.idle - o.idle) as f32 / time).clamp(0.0, 1.0);
                (x.read, x.written) = ((n.read - o.read).max(0) as f64 / s, (n.written - o.written).max(0) as f64 / s);
                let done = n.reads.wrapping_sub(o.reads) + n.writes.wrapping_sub(o.writes);
                if done > 0 { x.wait = ((n.read_time - o.read_time) + (n.write_time - o.write_time)).max(0) as f32 / 1e4 / done as f32; }
            }
            d.was = now;
            m.disks.push(x);
        }
        for r in nets::rows(self.address.keys().copied()) {
            let id = unsafe { r.InterfaceLuid.Value };
            let was = self.traffic.insert(id, (r.InOctets, r.OutOctets)).filter(|_| span.is_some());
            let each = |now: u64, was: Option<u64>| was.map_or(0.0, |w| now.saturating_sub(w) as f64 / s);
            m.nets.push(Net { id, name: text(&r.Alias), model: text(&r.Description), radio: r.Type == IF_TYPE_IEEE80211, speed: r.ReceiveLinkSpeed.max(r.TransmitLinkSpeed), down: each(r.InOctets, was.map(|w| w.0)), up: each(r.OutOctets, was.map(|w| w.1)), address: self.address.get(&id).cloned().unwrap_or_default() });
        }
        m.nets.sort_by_key(|n| n.id);
        // Every question takes the driver almost a millisecond, so idle engines take turns
        self.ran.resize(self.engines.len(), Ran::default());
        let first = self.ran.iter().any(|r| r.was.is_none()) || self.looks < 4;
        for (n, (e, r)) in self.engines.iter().zip(&mut self.ran).enumerate() {
            if !first && r.load < 0.01 && !(n as u32 + self.looks).is_multiple_of(if whole { 5 } else { 10 }) { continue; }
            let (now, at) = (stats::engine_ran(e.0, e.1, 0).unwrap_or(0), std::time::Instant::now());
            r.load = r.was.map_or(0.0, |w| (now.saturating_sub(w.0) as f64 / 1e7 / at.duration_since(w.1).as_secs_f64().max(0.001)).clamp(0.0, 1.0) as f32);
            r.was = Some((now, at));
        }
        if !whole { self.whole = 0; } else { if self.whole.is_multiple_of(5) { self.heat = stats::heat(); } self.whole += 1; }
        // The busiest engine is the load of the GPU, as in Task Manager
        for c in &self.cards {
            let mut x = Card { name: c.name.clone(), heat: self.heat, ..Default::default() };
            for (kind, load) in self.engines.iter().zip(&self.ran).filter(|e| e.0.0 == c.luid).map(|(e, r)| (c.engines.iter().find(|x| x.0 == e.1).map_or("", |x| x.1), r.load)) {
                match x.engines.iter_mut().find(|e| e.0 == kind) { Some(e) => e.1 = e.1.max(load), None => x.engines.push((kind, load)) }
            }
            x.load = x.engines.iter().fold(0.0, |a, e| a.max(e.1));
            for (n, limit, own) in c.memory.iter().filter(|_| whole) {
                // Ignore the few MB of the display engine
                if *own { x.used += stats::card_memory(c.luid, *n); if *limit < 1 << 40 { x.total += limit; } } else if x.shared == 0 { x.shared = stats::card_memory(c.luid, *n); }
            }
            m.cards.push(x);
        }
        m
    }
}

/// Static CPU details
pub fn processor() -> Vec<(&'static str, String)> {
    let mut l = vec![];
    let mut n = 0;
    unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut n);
        let mut b = vec![0u64; n as usize / 8 + 8];
        if GetLogicalProcessorInformationEx(RelationAll, Some(b.as_mut_ptr() as _), &mut n).is_err() { return l; }
        let (mut cores, mut sockets, mut cache, mut at) = (0, 0, [0u64; 4], 0usize);
        while at < n as usize {
            let i = (b.as_ptr() as *const u8).add(at) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX;
            let kind = (*i).Relationship;
            if kind == RelationProcessorCore { cores += 1; } else if kind == RelationProcessorPackage { sockets += 1; } else if kind == RelationCache { let c = (*i).Anonymous.Cache; cache[(c.Level as usize).min(3)] += c.CacheSize as u64; }
            at += (*i).Size.max(8) as usize;
        }
        l.push(("Cores", cores.to_string()));
        l.push(("Threads", std::thread::available_parallelism().map_or(0, |n| n.get()).to_string()));
        if sockets > 1 { l.push(("Sockets", sockets.to_string())); }
        for (n, c) in cache.iter().enumerate().skip(1).filter(|c| *c.1 > 0) { l.push((["", "L1 cache", "L2 cache", "L3 cache"][n], if *c >= 1 << 20 { format!("{:.1} MB", *c as f64 / 1048576.0) } else { format!("{} KB", c >> 10) })); }
        l.push(("Virtualisation", if IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED).as_bool() || guest() { "On" } else { "Off" }.into()));
    }
    let base = crate::sys::reg::dword(crate::sys::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0);
    if base > 0 { l.insert(0, ("Base speed", format!("{:.2} GHz", base as f32 / 1000.0))); }
    l
}
/// Under Hyper-V the firmware flag isn't visible any more
fn guest() -> bool { #[cfg(target_arch = "x86_64")] { core::arch::x86_64::__cpuid(1).ecx >> 31 & 1 == 1 } #[cfg(not(target_arch = "x86_64"))] { false } }
/// Memory modules from SMBIOS
pub fn modules() -> Vec<(&'static str, String)> {
    let mut b = vec![0u8; unsafe { GetSystemFirmwareTable(RSMB, 0, None) } as usize];
    let n = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut b)) } as usize;
    b.truncate(n);
    tell_modules(b.get(8..).unwrap_or(&[]))
}
fn tell_modules(mut b: &[u8]) -> Vec<(&'static str, String)> {
    let (mut slots, mut used, mut speed, mut kind, mut form) = (0, 0, 0, "", "");
    while b.len() > 4 && b[1] >= 4 && b.len() >= b[1] as usize {
        let (s, long) = (&b[..b[1] as usize], b[1] as usize);
        let word = |at: usize| s.get(at..at + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]));
        if s[0] == 17 {
            slots += 1;
            if word(0x0C) != 0 {
                used += 1;
                speed = speed.max(match word(0x20) { 0 => word(0x15), v => v });
                kind = match s.get(0x12) { Some(0x18) => "DDR3", Some(0x1A) => "DDR4", Some(0x1E) => "LPDDR4", Some(0x22) => "DDR5", Some(0x23) => "LPDDR5", _ => kind };
                form = match s.get(0x0E) { Some(9) => "DIMM", Some(0x0D) => "SODIMM", Some(0x0B) => "Soldered", _ => form };
            }
        }
        // Strings follow the structure, terminated by two zeros
        let Some(end) = b[long..].windows(2).position(|w| w == [0, 0]) else { break };
        b = &b[long + end + 2..];
    }
    let mut l = vec![];
    if speed > 0 { l.push(("Speed", format!("{speed} MT/s"))); }
    if slots > 0 { l.push(("Slots used", format!("{used} of {slots}"))); }
    if !kind.is_empty() { l.push(("Type", format!("{kind} {form}").trim().to_string())); }
    l
}
const RSMB: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(0x5253_4D42);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "measures"]
    fn what_the_devices_cost() {
        let mut w = Watch::default();
        w.look(None, true);
        let mut time = |what: &str, f: &mut dyn FnMut(&mut Watch)| { let t = std::time::Instant::now(); for _ in 0..10 { f(&mut w); } println!("{:8.3} ms  {what}", t.elapsed().as_secs_f64() * 100.0); };
        time("a look", &mut |w| { w.look(Some(1.0), true); });
        time("clock", &mut |w| { w.clock.as_ref().map(|c| c.read()); });
        time("drives", &mut |_| { drives(); });
        time("disks", &mut |w| for d in &w.drives { ask::<Work>(&d.open, 0x70020, &[]); });
        time("memory of the cards", &mut |w| for c in &w.cards { for m in &c.memory { stats::card_memory(c.luid, m.0); } });
        time("cards", &mut |_| { stats::all_cards(); });
    }
    /// Ten seconds in the counters of Windows and in ours, side by side, while one core and the disk have work
    #[test]
    #[ignore = "measures, and writes to the disk"]
    fn as_windows_counts() {
        const ASKED: [&str; 17] = [r"\Processor Information(_Total)\% Processor Time", r"\Processor Information(_Total)\% Processor Utility", r"\Memory\Available Bytes", r"\Memory\Committed Bytes", r"\Memory\Standby Cache Normal Priority Bytes", r"\Memory\Standby Cache Reserve Bytes", r"\Memory\Standby Cache Core Bytes", r"\Memory\Modified Page List Bytes",
            r"\System\Processes", r"\System\Threads", r"\PhysicalDisk(_Total)\Disk Read Bytes/sec", r"\PhysicalDisk(_Total)\Disk Write Bytes/sec", r"\PhysicalDisk(*)\% Idle Time", r"\Network Interface(*)\Bytes Received/sec", r"\Network Interface(*)\Bytes Sent/sec", r"\GPU Engine(*)\Utilization Percentage", r"\GPU Adapter Memory(*)\Dedicated Usage"];
        let to = std::env::temp_dir().join(format!("hyper-counts-{}", std::process::id()));
        let on = std::sync::atomic::AtomicBool::new(true);
        std::thread::scope(|s| {
            use std::{io::Write, os::windows::fs::OpenOptionsExt, sync::atomic::Ordering::SeqCst};
            s.spawn(|| { let mut n = 1u64; while on.load(SeqCst) { for _ in 0..100_000 { n = std::hint::black_box(n.wrapping_mul(31) + 7); } } });
            s.spawn(|| { while on.load(SeqCst) { let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(true).custom_flags(FILE_FLAG_WRITE_THROUGH.0).open(&to).unwrap(); for _ in 0..24 { f.write_all(&vec![7u8; 1 << 20]).unwrap(); std::thread::sleep(std::time::Duration::from_millis(30)); } } });
            let mut q = PDH_HQUERY::default();
            let c: Vec<PDH_HCOUNTER> = unsafe { assert_eq!(PdhOpenQueryW(None, 0, &mut q), 0); ASKED.iter().map(|n| { let mut c = PDH_HCOUNTER::default(); let r = PdhAddEnglishCounterW(q, &HSTRING::from(*n), 0, &mut c); if r != 0 { println!("no counter {n}: {r:#x}"); } c }).collect() };
            let read = |c: PDH_HCOUNTER| -> Vec<(String, f64)> { unsafe {
                let (mut bytes, mut n) = (0, 0);
                PdhGetFormattedCounterArrayW(c, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), &mut bytes, &mut n, None);
                let mut b = vec![0u64; bytes as usize / 8 + 8];
                let p = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                if PdhGetFormattedCounterArrayW(c, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), &mut bytes, &mut n, Some(p)) != 0 { return vec![]; }
                std::slice::from_raw_parts(p, n as usize).iter().map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
            } };
            let (mut w, mut theirs, mut ours) = (Watch::default(), [0f64; 13], [0f64; 13]);
            unsafe { PdhCollectQueryData(q); }
            w.look(None, true);
            let mut last = std::time::Instant::now();
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let m = w.look(Some(last.elapsed().as_secs_f64()), true);
                last = std::time::Instant::now();
                unsafe { PdhCollectQueryData(q); }
                let v: Vec<Vec<(String, f64)>> = c.iter().map(|c| read(*c)).collect();
                let sum = |n: usize| v[n].iter().map(|x| x.1).sum::<f64>();
                // Each engine for all programs, then the busiest one
                let mut engines: HashMap<String, f64> = HashMap::new();
                for (n, x) in &v[15] { *engines.entry(n.split_once("_luid").map_or(String::new(), |n| n.1.to_string())).or_default() += x; }
                let net = |f: fn(&Net) -> f64| m.nets.iter().map(f).sum::<f64>() / 1e3;
                for (n, (a, b)) in [(sum(0), m.cpu as f64 * 100.0), (sum(1), m.cpu as f64 * 100.0), (sum(2) / 1e6, (m.memory.total - m.memory.used) as f64 / 1e6), (sum(3) / 1e6, m.memory.commit as f64 / 1e6), ((sum(4) + sum(5) + sum(6)) / 1e6, m.memory.cached as f64 / 1e6), (sum(8), m.processes as f64), (sum(9), m.threads as f64),
                    (sum(10) / 1e6, m.disks.iter().map(|d| d.read).sum::<f64>() / 1e6), (sum(11) / 1e6, m.disks.iter().map(|d| d.written).sum::<f64>() / 1e6), (v[12].iter().filter(|x| x.0 != "_Total").map(|x| 100.0 - x.1.min(100.0)).fold(0.0, f64::max), m.disks.iter().map(|d| d.busy as f64 * 100.0).fold(0.0, f64::max)), ((sum(13) + sum(14)) / 1e3, net(|n| n.down + n.up)),
                    (engines.values().copied().fold(0.0, f64::max), m.cards.iter().map(|c| c.load as f64 * 100.0).fold(0.0, f64::max)), (sum(16) / 1e6, m.cards.iter().map(|c| c.used as f64).sum::<f64>() / 1e6)].into_iter().enumerate() { theirs[n] += a / 10.0; ours[n] += b / 10.0; }
            }
            on.store(false, SeqCst);
            unsafe { PdhCloseQuery(q); }
            let mut wrong = vec![];
            for (n, (name, part, least)) in [("processor time, %", 0.1, 2.0), ("processor utility, %", 9.0, 999.0), ("memory available, MB", 0.03, 50.0), ("committed, MB", 0.03, 50.0), ("cached, MB", 0.05, 100.0), ("processes", 0.03, 4.0), ("threads", 0.03, 60.0), ("read, MB/s", 0.2, 2.0), ("written, MB/s", 0.2, 2.0), ("busiest disk, %", 0.2, 5.0), ("network, KB/s", 0.2, 20.0), ("busiest engine, %", 0.3, 5.0), ("memory of the cards, MB", 0.05, 60.0)].into_iter().enumerate() {
                println!("{name:26} Windows {:10.1}  here {:10.1}", theirs[n], ours[n]);
                if (theirs[n] - ours[n]).abs() > (theirs[n] * part).max(least) { wrong.push(name); }
            }
            assert!(wrong.is_empty(), "{wrong:?}");
        });
        let _ = std::fs::remove_file(&to);
    }
    #[test]
    fn no_engine_is_forgotten() {
        let mut w = Watch::default();
        for _ in 0..5 { w.look(Some(1.0), false); }
        let was: Vec<_> = w.ran.iter().map(|r| r.was.map(|w| w.1)).collect();
        let t = std::time::Instant::now();
        for _ in 0..10 { let m = w.look(Some(1.0), false); assert!(m.cards.iter().all(|c| (0.0..=1.0).contains(&c.load))); }
        println!("{} engines, {:?} each look", w.engines.len(), t.elapsed() / 10);
        assert!(w.ran.len() == w.engines.len() && w.ran.iter().zip(&was).all(|(r, w)| r.was.map(|x| x.1) > *w));
    }
    #[test]
    fn reads_the_modules() {
        let slot = |size: u16| { let mut s = vec![0u8; 0x28]; (s[0], s[1], s[0x0E], s[0x12]) = (17, 0x28, 9, 0x1A); s[0x0C..0x0E].copy_from_slice(&size.to_le_bytes()); s[0x20..0x22].copy_from_slice(&3200u16.to_le_bytes()); s.extend(b"Slot\0Maker\0\0"); s };
        let mut b = vec![1, 4, 0, 0, 0, 0];
        b.extend(slot(8192)); b.extend(slot(0)); b.extend([127, 4, 0, 0, 0, 0]);
        assert_eq!(tell_modules(&b), [("Speed", "3200 MT/s".into()), ("Slots used", "1 of 2".into()), ("Type", "DDR4 DIMM".into())]);
        for cut in 0..b.len() { tell_modules(&b[..cut]); }
        println!("{:?} {:?}", processor(), modules());
        assert!(!processor().is_empty());
    }
}
