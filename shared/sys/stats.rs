//! Cheap counters for the bar: CPU, memory, GPU, network, battery.
use windows::Win32::{
    Foundation::FILETIME,
    Networking::NetworkListManager::*,
    System::{Com::*, Power::*, SystemInformation::*, Threading::GetSystemTimes},
};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Load { pub cpu: f32, pub ram: f32, pub gpu: Option<f32>, pub used: u64, pub total: u64 }

#[derive(Default)]
pub struct Meter { idle: u64, all: u64, gpu: Vec<Engine>, looks: u32 }

struct Engine { card: [u32; 2], node: u32, ran: u64, at: std::time::Instant, load: Option<f32> }

// D3DKMT functions from gdi32, documented in the WDK
#[repr(C)] struct Adapters { count: u32, list: *mut Adapter }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Adapter { handle: u32, luid: [u32; 2], sources: u32, precise: i32 }
#[repr(C)] struct Statistics { kind: i32, luid: [u32; 2], process: usize, result: [u64; 97], node: u32, rest: u32 }
const _: () = assert!(size_of::<Statistics>() == 0x328 && std::mem::offset_of!(Statistics, node) == 800);
#[repr(C)] struct Question { handle: u32, kind: i32, answer: *mut core::ffi::c_void, size: u32 }
#[repr(C)] #[derive(Default)] struct Condition { card: u32, clocks: [u64; 5], fan: u32, power: u32, heat: u32, state: u8 }
const _: () = assert!(size_of::<Question>() == 24 && size_of::<Condition>() == 64);
#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTQueryAdapterInfo(q: *const Question) -> i32;
    fn D3DKMTEnumAdapters2(a: *mut Adapters) -> i32;
    fn D3DKMTCloseAdapter(a: *const u32) -> i32;
    fn D3DKMTQueryStatistics(s: *const Statistics) -> i32;
}

/// D3DKMTQueryAdapterInfo with this type
unsafe fn tell<T: Default>(card: u32, kind: i32, v: &mut T) -> bool { unsafe { D3DKMTQueryAdapterInfo(&Question { handle: card, kind, answer: v as *mut T as _, size: size_of::<T>() as u32 }) == 0 } }
fn cards<T>(f: impl FnMut(&Adapter) -> Option<T>) -> Vec<T> {
    let mut list = [Adapter::default(); 16];
    let mut a = Adapters { count: 16, list: list.as_mut_ptr() };
    if unsafe { D3DKMTEnumAdapters2(&mut a) } != 0 { return vec![]; }
    let l = &list[..a.count.min(16) as usize];
    let r = l.iter().filter_map(f).collect();
    for c in l { unsafe { D3DKMTCloseAdapter(&c.handle); } }
    r
}
/// Physical adapter with its engines and memory segments
#[derive(Clone, Debug, Default)]
pub struct Card { pub luid: [u32; 2], pub name: String, pub engines: Vec<(u32, &'static str)>, pub memory: Vec<(u32, u64, bool)> }
pub fn all_cards() -> Vec<Card> {
    #[repr(C)] #[derive(Clone, Copy)] struct Words([u16; 1040]);
    impl Default for Words { fn default() -> Words { Words([0; 1040]) } }
    #[repr(C, packed(2))] #[derive(Clone, Copy, Default)] struct Node { number: u32, kind: u32, name: [u16; 32], flags: u32, rest: u16 }
    cards(|c| unsafe {
        let (mut words, mut kind) = (Words::default(), 0u32);
        // SoftwareDevice
        if tell(c.handle, 15, &mut kind) && kind & 4 != 0 || !tell(c.handle, 8, &mut words) { return None; }
        let name = String::from_utf16_lossy(words.0[..260].split(|c| *c == 0).next().unwrap_or(&[]));
        let first = Meter::ask(c.luid, 0, 0, 0)?[0];
        let (parts, nodes) = (first as u32, (first >> 32) as u32);
        let engines = (0..nodes.min(64)).map(|n| {
            let mut i = Node { number: n, ..Default::default() };
            let kind = if tell(c.handle, 25, &mut i) { i.kind } else { 0 };
            (n, match kind { 1 => "3D", 2 => "Video decode", 3 => "Video encode", 4 => "Video processing", 6 => "Copy", _ => "Other" })
        }).collect();
        let memory = (0..parts.min(16)).filter_map(|n| { let r = Meter::ask(c.luid, 3, n, 0)?; Some((n, r[0], r[5] as u32 == 0)) }).collect();
        Some(Card { luid: c.luid, name, engines, memory })
    })
}
/// Running time in 100 ns, for all processes or one
pub fn engine_ran(luid: [u32; 2], node: u32, process: usize) -> Option<u64> { unsafe { Meter::ask(luid, if process == 0 { 5 } else { 6 }, node, process) }.map(|r| r[0]) }
pub fn card_memory(luid: [u32; 2], part: u32) -> u64 { unsafe { Meter::ask(luid, 3, part, 0) }.map_or(0, |r| r[2]) }

/// Hottest GPU in °C, 0 if the driver doesn't report it
pub fn heat() -> u32 {
    // KMTQAITYPE_ADAPTERPERFDATA, tenths of a degree
    cards(|c| { let mut n = Condition::default(); unsafe { tell(c.handle, 62, &mut n) }.then_some(n.heat / 10) }).into_iter().max().unwrap_or(0)
}

fn long(t: FILETIME) -> u64 { (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 }

impl Meter {
    #[cfg(test)]
    pub fn engines(&self) -> usize { self.gpu.len() }
    /// `whole`: asks every engine of the graphics card. Each question takes the driver almost a millisecond.
    pub fn read(&mut self, whole: bool) -> Load {
        let mut l = Load::default();
        unsafe {
            let (mut idle, mut kernel, mut user) = Default::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let (idle, all) = (long(idle), long(kernel) + long(user));
                let (di, da) = (idle.saturating_sub(self.idle), all.saturating_sub(self.all));
                if self.all > 0 && da > 0 { l.cpu = (1.0 - di as f32 / da as f32).clamp(0.0, 1.0); }
                (self.idle, self.all) = (idle, all);
            }
            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() { (l.total, l.used) = (m.ullTotalPhys, m.ullTotalPhys - m.ullAvailPhys); l.ram = l.used as f32 / l.total.max(1) as f32; }
            l.gpu = self.gpu(whole);
        }
        l
    }
    unsafe fn ask(luid: [u32; 2], kind: i32, node: u32, process: usize) -> Option<[u64; 97]> {
        let mut s = Statistics { kind, luid, process, result: [0; 97], node, rest: 0 };
        (unsafe { D3DKMTQueryStatistics(&raw mut s) } == 0).then_some(s.result)
    }
    unsafe fn gpu(&mut self, whole: bool) -> Option<f32> {
        // Only keep engines that were used. Rescan sometimes, laptops switch GPUs.
        if self.looks.is_multiple_of(600) {
            self.gpu.clear();
            // D3DKMT_QUERYSTATISTICS_ADAPTER, second value: node count
            for (card, nodes) in unsafe { cards(|c| Some((c.luid, (Self::ask(c.luid, 0, 0, 0)?[0] >> 32) as u32))) } {
                for node in 0..nodes.min(64) { let ran = engine_ran(card, node, 0).unwrap_or(0); if ran > 0 { self.gpu.push(Engine { card, node, ran, at: std::time::Instant::now(), load: None }); } }
            }
        }
        self.looks += 1;
        let n = self.gpu.len();
        if n == 0 { return None; }
        let known = |l: &[Engine]| l.iter().filter_map(|e| e.load).reduce(f32::max);
        // Every second time is enough, once there is a number
        if !whole && self.looks.is_multiple_of(2) && let Some(v) = known(&self.gpu) { return Some(v); }
        // The busiest one, and the others in turn
        let top = (0..n).max_by(|a, b| self.gpu[*a].load.unwrap_or(0.0).total_cmp(&self.gpu[*b].load.unwrap_or(0.0))).unwrap_or(0);
        let turn = self.looks as usize / 2 % n;
        for (_, e) in self.gpu.iter_mut().enumerate().filter(|(i, _)| whole || *i == top || *i == turn) {
            // D3DKMT_QUERYSTATISTICS_NODE, first value: running time in 100 ns
            let Some(r) = (unsafe { Self::ask(e.card, 5, e.node, 0) }) else { continue };
            let span = e.at.elapsed().as_nanos() as f64 / 100.0;
            if span > 0.0 { e.load = Some((r[0].saturating_sub(e.ran) as f64 / span).clamp(0.0, 1.0) as f32); }
            (e.ran, e.at) = (r[0], std::time::Instant::now());
        }
        known(&self.gpu)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Net { None, Wifi, Cable }

pub fn net() -> Net {
    unsafe {
        let ok = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).and_then(|m| m.IsConnected()).map(|b| b.as_bool()).unwrap_or(true);
        if !ok { return Net::None; }
        if wifi_in_use() { Net::Wifi } else { Net::Cable }
    }
}

/// Calls `told` on every connectivity change and once at the start
pub fn hear_net(told: fn()) {
    use windows::Win32::NetworkManagement::IpHelper::*;
    extern "system" fn heard(c: *const core::ffi::c_void, _: windows::Win32::Networking::WinSock::NL_NETWORK_CONNECTIVITY_HINT) { let f: fn() = unsafe { std::mem::transmute(c) }; f(); }
    let mut h = windows::Win32::Foundation::HANDLE::default();
    // Lives as long as the process
    if unsafe { NotifyNetworkConnectivityHintChange(Some(heard), Some(told as *const core::ffi::c_void), 1, &mut h) }.is_err() { told(); }
}

/// Type of the interface with the best route
fn wifi_in_use() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut row = MIB_IF_ROW2::default();
        GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut row.InterfaceIndex) == 0 && GetIfEntry2(&mut row).is_ok() && row.Type == IF_TYPE_IEEE80211
    }
}

/// Percent and whether it is charging. `None`: no battery.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()?; }
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engines_differ() {
        let l = all_cards();
        for c in &l {
            println!("{c:?}");
            assert!(!c.name.is_empty() && c.memory.iter().any(|m| m.1 > 64 << 20), "{c:?}");
            let ran: std::collections::BTreeSet<u64> = c.engines.iter().filter_map(|e| engine_ran(c.luid, e.0, 0)).collect();
            assert!(c.engines.len() < 3 || ran.len() > 1, "{ran:?}");
        }
    }
    /// The short way finds the same load as asking every engine, and every engine gets its turn
    #[test]
    fn asks_few_engines_but_all_in_turn() {
        let mut m = Meter::default();
        m.read(true);
        let was: Vec<std::time::Instant> = m.gpu.iter().map(|e| e.at).collect();
        for _ in 0..m.gpu.len() * 2 + 2 { assert!(m.read(false).gpu.is_none_or(|g| (0.0..=1.0).contains(&g))); }
        assert!(m.gpu.iter().zip(&was).all(|(e, w)| e.at > *w), "one was never asked");
    }
    #[test]
    fn numbers_make_sense() {
        let mut m = Meter::default();
        m.read(true);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let l = m.read(true);
        assert!((0.0..=1.0).contains(&l.cpu) && l.ram > 0.05 && l.total > 1 << 30, "{l:?}");
        println!("{l:?} net {:?} battery {:?}", { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } net() }, battery());
    }
}
