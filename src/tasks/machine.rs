//! The PC itself: processor, memory, disks, network and graphics card.
use crate::sys::{procs, stats};
use std::collections::HashMap;
use windows::{
    Win32::{Foundation::*, NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}, Networking::WinSock::*, Storage::FileSystem::*, System::{IO::DeviceIoControl, Performance::*, ProcessStatus::*, SystemInformation::*, Threading::*}},
    core::{HSTRING, w},
};

#[derive(Clone, Default, Debug)]
pub struct Memory { pub total: u64, pub used: u64, /** Can be given to programs at any time. */ pub cached: u64, pub commit: u64, pub limit: u64, pub paged: u64, pub fixed: u64 }
#[derive(Clone, Default, Debug)]
pub struct Disk { pub id: u32, /** Letters of its drives. */ pub drives: String, pub model: String, pub solid: bool, pub size: u64, pub busy: f32, pub read: f64, pub written: f64, /** Milliseconds for one request. */ pub wait: f32 }
#[derive(Clone, Default, Debug)]
pub struct Net { pub id: u64, pub name: String, pub model: String, pub radio: bool, pub speed: u64, pub down: f64, pub up: f64, pub address: Vec<String> }
#[derive(Clone, Default, Debug)]
pub struct Card { pub name: String, pub load: f32, pub engines: Vec<(&'static str, f32)>, pub used: u64, pub total: u64, pub shared: u64, pub heat: u32 }
#[derive(Clone, Default, Debug)]
pub struct Machine { pub cpu: f32, pub cores: Vec<f32>, pub mhz: f32, pub processes: u32, pub threads: u32, pub handles: u32, pub memory: Memory, pub disks: Vec<Disk>, pub nets: Vec<Net>, pub cards: Vec<Card> }

/// As Windows counts for each disk.
#[repr(C)] #[derive(Clone, Copy, Default)]
struct Work { read: i64, written: i64, read_time: i64, write_time: i64, idle: i64, reads: u32, writes: u32, queue: u32, split: u32, at: i64, number: u32, name: [u16; 8] }
struct Drive { disk: Disk, open: procs::Open, was: Option<Work> }

#[derive(Default)]
pub struct Watch { looks: u32, cores: Vec<(u64, u64)>, drives: Vec<Drive>, traffic: HashMap<u64, (u64, u64)>, address: HashMap<u64, Vec<String>>, cards: Vec<stats::Card>, /** Card and engine. */ pub engines: Vec<([u32; 2], u32)>, ran: Vec<u64>, clock: Option<Clock> }

/// How fast the processor really runs. Only the performance counters of Windows know.
struct Clock { query: PDH_HQUERY, counter: PDH_HCOUNTER, base: f32 }
impl Clock {
    fn new() -> Option<Clock> {
        let (mut query, mut counter) = Default::default();
        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) != 0 { return None; }
            if PdhAddEnglishCounterW(query, w!("\\Processor Information(_Total)\\% Processor Performance"), 0, &mut counter) != 0 { let _ = PdhCloseQuery(query); return None; }
            PdhCollectQueryData(query);
        }
        let base = crate::sys::reg::dword(crate::sys::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0) as f32;
        Some(Clock { query, counter, base })
    }
    fn read(&self) -> f32 {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        // 0x8000: may be more than 100, as it is with turbo
        unsafe { if PdhCollectQueryData(self.query) != 0 || PdhGetFormattedCounterValue(self.counter, PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000), None, &mut v) != 0 { return self.base; } self.base * v.Anonymous.doubleValue as f32 / 100.0 }
    }
}
impl Drop for Clock { fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } } }

fn ask<T: Default>(h: &procs::Open, code: u32, question: &[u32]) -> Option<T> {
    let (mut v, mut n) = (T::default(), 0);
    unsafe { DeviceIoControl(h.0, code, (!question.is_empty()).then_some(question.as_ptr() as _), size_of_val(question) as u32, Some(&mut v as *mut T as _), size_of::<T>() as u32, Some(&mut n), None) }.ok().map(|_| v)
}
/// Without any rights: enough to ask, not to read what is on it.
fn device(path: &str) -> Option<procs::Open> { unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(procs::Open) }
fn drives() -> Vec<Drive> {
    let mut letters: HashMap<u32, Vec<String>> = HashMap::new();
    let all = unsafe { GetLogicalDrives() };
    for n in (0..26u8).filter(|n| all >> n & 1 == 1) {
        let c = (b'A' + n) as char;
        // The number of the disk a drive is on. Kind 7 is a disk
        if let Some(d) = device(&format!(r"\\.\{c}:")).and_then(|h| ask::<[u32; 3]>(&h, 0x2D1080, &[])) && d[0] == 7 { letters.entry(d[1]).or_default().push(format!("{c}:")); }
    }
    (0..32).filter_map(|id| {
        let open = device(&format!(r"\\.\PhysicalDrive{id}"))?;
        #[derive(Clone, Copy)] struct Words([u32; 256]);
        impl Default for Words { fn default() -> Words { Words([0; 256]) } }
        // Its shape, with the size in bytes behind it
        let size = ask::<Words>(&open, 0x700A0, &[]).map_or(0, |w| w.0[6] as u64 | (w.0[7] as u64) << 32);
        if size == 0 { return None; }
        let model = ask::<Words>(&open, 0x2D1400, &[0, 0, 0]).map(|w| {
            let b: Vec<u8> = w.0.iter().flat_map(|v| v.to_le_bytes()).collect();
            let text = |at: u32| b.get(at as usize..).filter(|_| at > 0).map(|s| String::from_utf8_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string()).unwrap_or_default();
            format!("{} {}", text(w.0[3]), text(w.0[4])).trim().to_string()
        }).unwrap_or_default();
        // A disk without a moving arm
        let solid = ask::<[u32; 3]>(&open, 0x2D1400, &[7, 0, 0]).is_some_and(|w| w[2] as u8 == 0);
        Some(Drive { disk: Disk { id, drives: letters.get(&id).map(|l| l.join(" ")).unwrap_or_default(), model, solid, size, ..Default::default() }, open, was: None })
    }).collect()
}
fn text(s: &[u16]) -> String { String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])) }
fn addresses() -> HashMap<u64, Vec<String>> {
    let mut l: HashMap<u64, Vec<String>> = HashMap::new();
    let mut b = vec![0u64; 4 << 10];
    let mut n = (b.len() * 8) as u32;
    unsafe {
        let ask = |b: &mut Vec<u64>, n: &mut u32| GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, None, Some(b.as_mut_ptr() as _), n);
        if ask(&mut b, &mut n) == ERROR_BUFFER_OVERFLOW.0 { b = vec![0; n as usize / 8 + 512]; n = (b.len() * 8) as u32; if ask(&mut b, &mut n) != 0 { return l; } }
        let mut a = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !a.is_null() {
            let mut u = (*a).FirstUnicastAddress;
            while !u.is_null() {
                let s = (*u).Address.lpSockaddr;
                let s = match (*s).sa_family { AF_INET => std::net::Ipv4Addr::from((*(s as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes()).to_string(), AF_INET6 => std::net::Ipv6Addr::from((*(s as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string(), _ => String::new() };
                if !s.is_empty() { l.entry((*a).Luid.Value).or_default().push(s); }
                u = (*u).Next;
            }
            a = (*a).Next;
        }
    }
    for v in l.values_mut() { v.sort_by_key(|s| s.contains(':')); }
    l
}

impl Watch {
    /// `span`: seconds since the last look.
    pub fn look(&mut self, span: Option<f64>) -> Machine {
        let mut m = Machine::default();
        let s = span.unwrap_or(1.0);
        // What is plugged in changes rarely
        if self.looks.is_multiple_of(10) {
            let mut new = drives();
            for d in &mut new { d.was = self.drives.iter().find(|o| o.disk.id == d.disk.id).and_then(|o| o.was); }
            self.drives = new;
            self.address = addresses();
            if self.looks.is_multiple_of(60) {
                self.cards = stats::all_cards();
                self.engines = self.cards.iter().flat_map(|c| c.engines.iter().map(|e| (c.luid, e.0))).collect();
                self.ran.clear();
            }
        }
        self.looks += 1;
        // Processor
        let now = procs::cores();
        m.cores = now.iter().enumerate().map(|(n, c)| self.cores.get(n).map_or(0.0, |o| { let all = c.1.saturating_sub(o.1); if all == 0 { 0.0 } else { (1.0 - c.0.saturating_sub(o.0) as f32 / all as f32).clamp(0.0, 1.0) } })).collect();
        self.cores = now;
        m.cpu = m.cores.iter().sum::<f32>() / m.cores.len().max(1) as f32;
        if self.clock.is_none() && self.looks == 1 { self.clock = Clock::new(); }
        m.mhz = self.clock.as_ref().map_or(0.0, |c| c.read());
        // Memory
        unsafe {
            let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
            if GetPerformanceInfo(&mut p, p.cb).is_ok() {
                let k = p.PageSize as u64;
                let b = |v: usize| v as u64 * k;
                (m.processes, m.threads, m.handles) = (p.ProcessCount, p.ThreadCount, p.HandleCount);
                m.memory = Memory { total: b(p.PhysicalTotal), used: b(p.PhysicalTotal - p.PhysicalAvailable), cached: b(p.SystemCache).min(b(p.PhysicalAvailable)), commit: b(p.CommitTotal), limit: b(p.CommitLimit), paged: b(p.KernelPaged), fixed: b(p.KernelNonpaged) };
            }
        }
        // Disks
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
        // Network
        unsafe {
            let mut t = std::ptr::null_mut();
            if GetIfTable2(&mut t).is_ok() {
                for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                    // Bit 0: a real card, not one that a program made up
                    if r.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || r.OperStatus != IfOperStatusUp { continue; }
                    let id = r.InterfaceLuid.Value;
                    let was = self.traffic.insert(id, (r.InOctets, r.OutOctets)).filter(|_| span.is_some());
                    let each = |now: u64, was: Option<u64>| was.map_or(0.0, |w| now.saturating_sub(w) as f64 / s);
                    m.nets.push(Net { id, name: text(&r.Alias), model: text(&r.Description), radio: r.Type == IF_TYPE_IEEE80211, speed: r.ReceiveLinkSpeed.max(r.TransmitLinkSpeed), down: each(r.InOctets, was.map(|w| w.0)), up: each(r.OutOctets, was.map(|w| w.1)), address: self.address.get(&id).cloned().unwrap_or_default() });
                }
                FreeMibTable(t as _);
            }
        }
        // Graphics cards: the busiest engine says how busy the card is
        let ran: Vec<u64> = self.engines.iter().map(|e| stats::engine_ran(e.0, e.1, 0).unwrap_or(0)).collect();
        for c in &self.cards {
            let mut x = Card { name: c.name.clone(), heat: stats::heat(), ..Default::default() };
            for (kind, load) in self.engines.iter().enumerate().filter(|e| e.1.0 == c.luid).map(|(n, e)| (c.engines.iter().find(|x| x.0 == e.1).map_or("", |x| x.1), self.ran.get(n).filter(|w| **w > 0 && span.is_some()).map_or(0.0, |w| (ran[n].saturating_sub(*w) as f64 / 1e7 / s).clamp(0.0, 1.0) as f32))) {
                match x.engines.iter_mut().find(|e| e.0 == kind) { Some(e) => e.1 = e.1.max(load), None => x.engines.push((kind, load)) }
            }
            x.load = x.engines.iter().fold(0.0, |a, e| a.max(e.1));
            for (n, limit, own) in &c.memory {
                // The part for the picture that is shown just now is a few megabytes and only confuses
                if *own { x.used += stats::card_memory(c.luid, *n); if *limit < 1 << 40 { x.total += limit; } } else if x.shared == 0 { x.shared = stats::card_memory(c.luid, *n); }
            }
            m.cards.push(x);
        }
        self.ran = ran;
        m
    }
}

/// What does not change while the PC runs, for the page about it: names with values.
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
        l.push(("Virtualization", if IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED).as_bool() || guest() { "On" } else { "Off" }.into()));
    }
    let base = crate::sys::reg::dword(crate::sys::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0);
    if base > 0 { l.insert(0, ("Base speed", format!("{:.2} GHz", base as f32 / 1000.0))); }
    l
}
/// Windows itself runs on top of its virtualization, and then no longer sees the switch in the firmware.
fn guest() -> bool { #[cfg(target_arch = "x86_64")] { core::arch::x86_64::__cpuid(1).ecx >> 31 & 1 == 1 } #[cfg(not(target_arch = "x86_64"))] { false } }
/// The modules in the board, from what its firmware tells.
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
        // Behind it stand its texts, and two zeros end them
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
    fn reads_the_modules() {
        // Two slots, one with 8 GB DDR4 at 3200, the way a firmware writes it
        let slot = |size: u16| { let mut s = vec![0u8; 0x28]; (s[0], s[1], s[0x0E], s[0x12]) = (17, 0x28, 9, 0x1A); s[0x0C..0x0E].copy_from_slice(&size.to_le_bytes()); s[0x20..0x22].copy_from_slice(&3200u16.to_le_bytes()); s.extend(b"Slot\0Maker\0\0"); s };
        let mut b = vec![1, 4, 0, 0, 0, 0];
        b.extend(slot(8192)); b.extend(slot(0)); b.extend([127, 4, 0, 0, 0, 0]);
        assert_eq!(tell_modules(&b), [("Speed", "3200 MT/s".into()), ("Slots used", "1 of 2".into()), ("Type", "DDR4 DIMM".into())]);
        // Nonsense ends it without harm
        for cut in 0..b.len() { tell_modules(&b[..cut]); }
        println!("{:?} {:?}", processor(), modules());
        assert!(!processor().is_empty());
    }
}
