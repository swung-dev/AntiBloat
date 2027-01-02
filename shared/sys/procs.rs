//! Process list from NtQuerySystemInformation: one call, about 2 ms, no elevation.
use std::sync::Mutex;
use windows::{
    Win32::{Foundation::*, Security::*, Storage::FileSystem::QueryDosDeviceW, System::{SystemInformation::*, Threading::*}},
    core::{HSTRING, PWSTR},
};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(what: i32, to: *mut core::ffi::c_void, size: u32, used: *mut u32) -> i32;
    fn NtQueryInformationProcess(p: HANDLE, what: i32, to: *mut core::ffi::c_void, size: u32, used: *mut u32) -> i32;
    fn NtSuspendProcess(p: HANDLE) -> i32;
    fn NtResumeProcess(p: HANDLE) -> i32;
}

/// SYSTEM_PROCESS_INFORMATION, followed by the threads
#[repr(C)]
struct Entry {
    next: u32, threads: u32, private: i64, faults: u32, high: u32, cycles: u64, born: i64, user: i64, kernel: i64, name: UNICODE_STRING, base: i32, id: usize, parent: usize, handles: u32, session: u32, key: usize,
    peak_space: usize, space: usize, page_faults: u32, peak_set: usize, set: usize, q: [usize; 4], pages: usize, peak_pages: usize, commit: usize, ops: [i64; 3], read: i64, written: i64, other: i64,
}
const _: () = assert!(size_of::<Entry>() == 256 && std::mem::offset_of!(Entry, id) == 80 && std::mem::offset_of!(Entry, read) == 232);

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Raw {
    pub id: u32, pub parent: u32, /** 100 ns since 1601. Id and start time identify a process. */ pub born: i64, pub name: String, /** CPU time in 100 ns */ pub ran: u64,
    /** Private working set */ pub memory: u64, pub commit: u64, pub read: u64, pub written: u64, pub threads: u32, pub handles: u32, pub session: u32, /** Suspended */ pub asleep: bool, pub base: i32,
}

#[derive(Default)]
pub struct Lister { room: Vec<u64>, /** Disk counters need admin rights */ closed: bool }
impl Lister {
    pub fn read(&mut self) -> Vec<Raw> {
        if self.room.is_empty() { self.room = vec![0; 96 << 10]; }
        for _ in 0..8 {
            let kind = if self.closed { 5 } else { 148 };
            let mut used = 0;
            let r = unsafe { NtQuerySystemInformation(kind, self.room.as_mut_ptr() as _, (self.room.len() * 8) as u32, &mut used) } as u32;
            match r {
                0 => return self.split(kind == 148, used as usize),
                0xC000_0004 => { let n = (used as usize / 8 + (8 << 10)).max(self.room.len() * 3 / 2); self.room = vec![0; n]; }
                _ if !self.closed => self.closed = true,
                _ => return vec![],
            }
        }
        vec![]
    }
    fn split(&self, full: bool, used: usize) -> Vec<Raw> {
        let start = self.room.as_ptr() as *const u8;
        let mut l = Vec::with_capacity(256);
        let mut at = 0;
        while at + size_of::<Entry>() <= used {
            unsafe {
                // The full form packs its entries, so nothing in them is aligned
                let e = &(start.add(at) as *const Entry).read_unaligned();
                // Thread entries: 80 bytes, 136 in the extended form. State 5: waiting, reason 5: suspended.
                let each = if full { 136 } else { 80 };
                let first = start.add(at + size_of::<Entry>());
                let asleep = e.threads > 0 && (0..e.threads as usize).all(|n| { let t = first.add(n * each); (t.add(68) as *const u32).read_unaligned() == 5 && (t.add(72) as *const u32).read_unaligned() == 5 });
                let disk = full.then(|| { let d = first.add(e.threads as usize * each) as *const [u64; 2]; let [r, w] = d.read_unaligned(); (r, w) });
                let name = if e.id == 0 { "System Idle Process".into() } else if e.name.Buffer.is_null() { String::new() } else { let n = String::from_utf16_lossy(std::slice::from_raw_parts(e.name.Buffer.0, e.name.Length as usize / 2)); /* The full form has the whole path */ n.rsplit('\\').next().unwrap_or(&n).to_string() };
                let (read, written) = disk.unwrap_or((e.read as u64, e.written as u64));
                l.push(Raw { id: e.id as u32, parent: e.parent as u32, born: e.born, name, ran: (e.user + e.kernel) as u64, memory: e.private as u64, commit: e.commit as u64, read, written, threads: e.threads, handles: e.handles, session: e.session, asleep, base: e.base });
                if e.next == 0 { break; }
                at += e.next as usize;
            }
        }
        l
    }
}

pub struct Open(pub HANDLE);
unsafe impl Send for Open {}
impl Drop for Open { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
pub fn open(id: u32, rights: PROCESS_ACCESS_RIGHTS) -> Option<Open> { if id == 0 { return None; } unsafe { OpenProcess(rights, false, id) }.ok().map(Open) }

impl Open {
    /// The folder it is in, out of its memory. Needs PROCESS_VM_READ, and only works for 64 bit.
    pub fn folder(&self) -> Option<String> {
        let read = |at: usize, to: &mut [u8]| unsafe { windows::Win32::System::Diagnostics::Debug::ReadProcessMemory(self.0, at as _, to.as_mut_ptr() as _, to.len(), None) }.is_ok();
        let number = |at: usize| { let mut b = [0; 8]; read(at, &mut b).then(|| usize::from_le_bytes(b)) };
        // What it was started with, and in there the length and the place of the folder
        let start = number(self.ask::<[usize; 6]>(0)?[1] + 0x20)?;
        let mut b = vec![0; number(start + 0x38)? & 0xFFFF];
        if b.is_empty() || !read(number(start + 0x40)?, &mut b) { return None; }
        let s = String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        Some(if s.len() > 3 { s.trim_end_matches('\\').into() } else { s })
    }
    fn ask<T: Default>(&self, what: i32) -> Option<T> { let mut v = T::default(); (unsafe { NtQueryInformationProcess(self.0, what, &mut v as *mut T as _, size_of::<T>() as u32, std::ptr::null_mut()) } == 0).then_some(v) }
    /// `None`: not supported by this Windows version
    pub fn net(&self) -> Option<(u64, u64)> { self.ask::<[u64; 2]>(114).map(|n| (n[0], n[1])) }
    pub fn command(&self) -> String {
        let mut b = vec![0u64; 9 << 10];
        unsafe {
            if NtQueryInformationProcess(self.0, 60, b.as_mut_ptr() as _, (b.len() * 8) as u32, std::ptr::null_mut()) != 0 { return String::new(); }
            let s = &*(b.as_ptr() as *const UNICODE_STRING);
            if s.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(s.Buffer.0, s.Length as usize / 2)).trim().to_string() }
        }
    }
    /// Efficiency mode (EcoQoS)
    pub fn eased(&self) -> bool {
        let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        unsafe { GetProcessInformation(self.0, ProcessPowerThrottling, &mut s as *mut _ as _, size_of_val(&s) as u32) }.is_ok() && s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
    }
    pub fn arch(&self) -> &'static str {
        let (mut p, mut pc) = (IMAGE_FILE_MACHINE(0), IMAGE_FILE_MACHINE(0));
        if unsafe { IsWow64Process2(self.0, &mut p, Some(&mut pc)) }.is_err() { return ""; }
        match if p.0 == 0 { pc } else { p } { IMAGE_FILE_MACHINE_AMD64 => "x64", IMAGE_FILE_MACHINE_ARM64 => "ARM64", IMAGE_FILE_MACHINE_I386 => "x86", _ => "" }
    }
    /// User name and elevation
    pub fn user(&self) -> (String, bool) {
        unsafe {
            let mut t = HANDLE::default();
            if OpenProcessToken(self.0, TOKEN_QUERY, &mut t).is_err() { return Default::default(); }
            let t = Open(t);
            let (mut b, mut n) = ([0u64; 32], 0);
            let user = if GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n).is_ok() { account((*(b.as_ptr() as *const TOKEN_USER)).User.Sid) } else { String::new() };
            let mut up = TOKEN_ELEVATION::default();
            let _ = GetTokenInformation(t.0, TokenElevation, Some(&mut up as *mut _ as _), 4, &mut n);
            (user, up.TokenIsElevated != 0)
        }
    }
    /// Ending it causes a bluescreen
    pub fn critical(&self) -> bool { let mut b = windows::core::BOOL(0); unsafe { IsProcessCritical(self.0, &mut b) }.is_ok() && b.as_bool() }
    pub fn rest(&self, on: bool) -> bool { let r = unsafe { if on { NtSuspendProcess(self.0) } else { NtResumeProcess(self.0) } }; r == 0 }
}
fn account(sid: PSID) -> String {
    // LookupAccountSid may ask a domain controller, so cache it
    static KNOWN: Mutex<Vec<(Vec<u8>, String)>> = Mutex::new(vec![]);
    unsafe {
        let key = std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec();
        if let Ok(k) = KNOWN.lock() && let Some(k) = k.iter().find(|k| k.0 == key) { return k.1.clone(); }
        let (mut name, mut domain, mut n, mut d, mut kind) = ([0u16; 256], [0u16; 256], 256, 256, SID_NAME_USE::default());
        let s = if LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut n, Some(PWSTR(domain.as_mut_ptr())), &mut d, &mut kind).is_ok() { String::from_utf16_lossy(&name[..n as usize]) } else { String::new() };
        if let Ok(mut k) = KNOWN.lock() { k.push((key, s.clone())); }
        s
    }
}

/// Also for protected processes
pub fn path_of(id: u32) -> String {
    #[repr(C)] struct Question { id: usize, name: UNICODE_STRING }
    let mut b = [0u16; 1024];
    let mut q = Question { id: id as usize, name: UNICODE_STRING { Length: 0, MaximumLength: 2046, Buffer: PWSTR(b.as_mut_ptr()) } };
    if unsafe { NtQuerySystemInformation(88, &mut q as *mut _ as _, size_of::<Question>() as u32, std::ptr::null_mut()) } != 0 { return String::new(); }
    letter(&String::from_utf16_lossy(&b[..q.name.Length as usize / 2]))
}
/// `\Device\HarddiskVolume3\Windows` -> `C:\Windows`
fn letter(p: &str) -> String {
    static DRIVES: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
    let Ok(mut l) = DRIVES.lock() else { return p.into() };
    if l.is_empty() {
        let all = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        for n in (0..26).filter(|n| all >> n & 1 == 1) {
            let d = format!("{}:", (b'A' + n as u8) as char);
            let mut b = [0u16; 512];
            if unsafe { QueryDosDeviceW(&HSTRING::from(&d), Some(&mut b)) } > 0 { l.push((format!("{}\\", String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap())), format!("{d}\\"))); }
        }
    }
    l.iter().find_map(|(from, to)| p.strip_prefix(from.as_str()).map(|r| format!("{to}{r}"))).unwrap_or_else(|| p.into())
}

/// Idle and total time per core, in 100 ns
pub fn cores() -> Vec<(u64, u64)> {
    let mut b = vec![[0u64; 6]; 256];
    let mut used = 0;
    // shortcut: first 64 cores only, query each processor group when somebody has more
    if unsafe { NtQuerySystemInformation(8, b.as_mut_ptr() as _, (b.len() * 48) as u32, &mut used) } != 0 { return vec![]; }
    b[..used as usize / 48].iter().map(|c| (c[0], c[1] + c[2])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_itself() {
        let l = Lister::default().read();
        let me = l.iter().find(|p| p.id == std::process::id()).expect("not in the list");
        assert!(me.memory > 1 << 20 && me.threads > 0 && me.born > 0 && !me.asleep, "{me:?}");
        let exe = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        // The test program may have any name
        let name = exe.rsplit('\\').next().unwrap();
        assert_eq!(me.name.to_lowercase(), name);
        assert_eq!(path_of(me.id).to_lowercase(), exe);
        let o = open(me.id, PROCESS_QUERY_LIMITED_INFORMATION).unwrap();
        assert!(o.command().to_lowercase().contains(name) && !o.user().0.is_empty() && !o.arch().is_empty() && !o.critical());
        let w = l.iter().find(|p| p.name == "services.exe").unwrap();
        assert!(path_of(w.id).to_lowercase().ends_with(r":\windows\system32\services.exe"), "{}", path_of(w.id));
        println!("{} processes, {} without a path, net {:?}", l.len(), l.iter().filter(|p| path_of(p.id).is_empty()).count(), o.net());
        assert!(cores().len() >= std::thread::available_parallelism().unwrap().get().min(64));
    }
    /// The list for administrators has whole paths as names, and its entries start at any even address
    #[test]
    fn reads_the_list_for_administrators() {
        let path: Vec<u16> = r"\Device\HarddiskVolume3\Windows\SystemApps\X\SearchHost.exe".encode_utf16().collect();
        let size = size_of::<Entry>() + 136 + 16;
        let mut l = Lister { room: vec![0; 256], closed: false };
        let start = l.room.as_mut_ptr() as *mut u8;
        for (at, id, next) in [(0, 7usize, size + 2), (size + 2, 8, 0)] {
            let mut e: Entry = unsafe { std::mem::zeroed() };
            (e.next, e.threads, e.id) = (next as u32, 1, id as _);
            e.name = UNICODE_STRING { Length: (path.len() * 2) as u16, MaximumLength: (path.len() * 2) as u16, Buffer: PWSTR(path.as_ptr() as _) };
            unsafe {
                std::ptr::write_unaligned(start.add(at) as *mut Entry, e);
                std::ptr::write_unaligned(start.add(at + size - 16) as *mut [u64; 2], [id as u64 * 100, 5]);
            }
        }
        let r = l.split(true, 2 * size + 2);
        assert_eq!(r.iter().map(|p| (p.id, p.name.as_str(), p.read, p.written)).collect::<Vec<_>>(), [(7, "SearchHost.exe", 700, 5), (8, "SearchHost.exe", 800, 5)]);
    }
}
