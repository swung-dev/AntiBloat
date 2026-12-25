//! Load of processor, memory and graphics card, network and battery. Each question takes microseconds.
use windows::Win32::{
    Foundation::FILETIME,
    Networking::NetworkListManager::*,
    System::{Com::*, Power::*, SystemInformation::*, Threading::GetSystemTimes},
};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Load { pub cpu: f32, pub ram: f32, pub gpu: Option<f32>, pub used: u64, pub total: u64 }

#[derive(Default)]
pub struct Meter { idle: u64, all: u64, gpu: Vec<Engine>, looks: u32, at: Option<std::time::Instant> }

struct Engine { card: [u32; 2], node: u32, ran: u64 }

// Windows counts how long every engine of a card has worked. These functions of gdi32 are documented in the driver kit.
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

/// What a card says about itself in its own words. The number is the kind of the question.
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
/// A real graphics card, not one that Windows computes: its engines by number and what they are for, and the pieces of its memory with their size and whether they are its own.
#[derive(Clone, Debug, Default)]
pub struct Card { pub luid: [u32; 2], pub name: String, pub engines: Vec<(u32, &'static str)>, pub memory: Vec<(u32, u64, bool)> }
pub fn all_cards() -> Vec<Card> {
    #[repr(C)] #[derive(Clone, Copy)] struct Words([u16; 1040]);
    impl Default for Words { fn default() -> Words { Words([0; 1040]) } }
    #[repr(C, packed(2))] #[derive(Clone, Copy, Default)] struct Node { number: u32, kind: u32, name: [u16; 32], flags: u32, rest: u16 }
    cards(|c| unsafe {
        let (mut words, mut kind) = (Words::default(), 0u32);
        // Bit 2: computed by the processor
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
/// How long an engine has run so far, for everybody or for one process, in tenths of a microsecond.
pub fn engine_ran(luid: [u32; 2], node: u32, process: usize) -> Option<u64> { unsafe { Meter::ask(luid, if process == 0 { 5 } else { 6 }, node, process) }.map(|r| r[0]) }
/// Bytes in use in one piece of its memory.
pub fn card_memory(luid: [u32; 2], part: u32) -> u64 { unsafe { Meter::ask(luid, 3, part, 0) }.map_or(0, |r| r[2]) }

/// Heat of the warmest graphics card in degrees, as Task Manager shows it. 0 when the driver does not tell.
pub fn heat() -> u32 {
    // kind 62: how the card is doing. The heat comes in tenths of a degree
    cards(|c| { let mut n = Condition::default(); unsafe { tell(c.handle, 62, &mut n) }.then_some(n.heat / 10) }).into_iter().max().unwrap_or(0)
}

fn long(t: FILETIME) -> u64 { (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 }

impl Meter {
    pub fn read(&mut self) -> Load {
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
            l.gpu = self.gpu();
        }
        l
    }
    unsafe fn ask(luid: [u32; 2], kind: i32, node: u32, process: usize) -> Option<[u64; 97]> {
        let mut s = Statistics { kind, luid, process, result: [0; 97], node, rest: 0 };
        (unsafe { D3DKMTQueryStatistics(&raw mut s) } == 0).then_some(s.result)
    }
    unsafe fn gpu(&mut self) -> Option<f32> {
        unsafe {
            // Only engines that have ever worked are kept. Now and then all are looked at again: a laptop may have changed to its other card
            if self.looks.is_multiple_of(120) {
                self.gpu.clear();
                self.at = None;
                // kind 0: the card. Second number of the answer: how many engines it has.
                for (card, nodes) in cards(|c| Some((c.luid, (Self::ask(c.luid, 0, 0, 0)?[0] >> 32) as u32))) {
                    for node in 0..nodes.min(64) { let ran = engine_ran(card, node, 0).unwrap_or(0); if ran > 0 { self.gpu.push(Engine { card, node, ran }); } }
                }
            }
            self.looks += 1;
            let now = std::time::Instant::now();
            let span = self.at.replace(now).map(|t| now.duration_since(t).as_nanos() as f64 / 100.0);
            let mut most: Option<f64> = None;
            for e in &mut self.gpu {
                // kind 5: one engine. First number: its running time so far, in tenths of a microsecond.
                let Some(r) = Self::ask(e.card, 5, e.node, 0) else { continue };
                if let Some(span) = span.filter(|s| *s > 0.0) && e.ran > 0 { most = Some(most.unwrap_or(0.0).max(r[0].saturating_sub(e.ran) as f64 / span)); }
                e.ran = r[0];
            }
            most.map(|m| m.clamp(0.0, 1.0) as f32)
        }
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

/// Calls `told` whenever the way to the internet changes, and once right away. Windows reports it, so nobody has to keep asking.
pub fn hear_net(told: fn()) {
    use windows::Win32::NetworkManagement::IpHelper::*;
    extern "system" fn heard(c: *const core::ffi::c_void, _: windows::Win32::Networking::WinSock::NL_NETWORK_CONNECTIVITY_HINT) { let f: fn() = unsafe { std::mem::transmute(c) }; f(); }
    let mut h = windows::Win32::Foundation::HANDLE::default();
    // For as long as the program runs
    if unsafe { NotifyNetworkConnectivityHintChange(Some(heard), Some(told as *const core::ffi::c_void), 1, &mut h) }.is_err() { told(); }
}

/// Whether the internet is reached by radio: asks for the network card Windows would use.
fn wifi_in_use() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut row = MIB_IF_ROW2::default();
        GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut row.InterfaceIndex) == 0 && GetIfEntry2(&mut row).is_ok() && row.Type == IF_TYPE_IEEE80211
    }
}

/// Charge from 0 to 100 and whether it is plugged in. `None`: a PC without battery.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()?; }
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every engine has a number of its own. Asked at the wrong place, Windows answers with the first one each time.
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
    #[test]
    fn numbers_make_sense() {
        let mut m = Meter::default();
        m.read();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let l = m.read();
        assert!((0.0..=1.0).contains(&l.cpu) && l.ram > 0.05 && l.total > 1 << 30, "{l:?}");
        println!("{l:?} net {:?} battery {:?}", { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } net() }, battery());
    }
}
