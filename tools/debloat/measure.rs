//! Before and after numbers.
use crate::sys::reg::{self, Root};
use serde::{Deserialize, Serialize};
use windows::{Win32::{Storage::FileSystem::GetDiskFreeSpaceExW, System::{ProcessStatus::*, Services::*}}, core::{HSTRING, PCWSTR}};

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Numbers { pub processes: u32, pub services: u32, pub memory: u64, pub startup: u32, pub free: u64 }

pub fn now() -> Numbers { quick(super::startup::list().iter().filter(|s| s.on).count() as u32) }
/// With a known number of startup programs, because reading those takes the longest
pub fn quick(startup: u32) -> Numbers {
    unsafe {
        let mut p = PERFORMANCE_INFORMATION::default();
        let _ = GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32);
        let mut free = 0;
        let _ = GetDiskFreeSpaceExW(&HSTRING::from(super::reach::drive().as_path()), None, None, Some(&mut free));
        Numbers { processes: p.ProcessCount, memory: (p.PhysicalTotal - p.PhysicalAvailable) as u64 * p.PageSize as u64, services: services(), startup, free }
    }
}
unsafe fn services() -> u32 {
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return 0 };
        let (mut need, mut count) = (0, 0);
        let _ = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, None, &mut need, &mut count, None, PCWSTR::null());
        let mut b = vec![0u8; need as usize + 4096];
        let _ = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(&mut b), &mut need, &mut count, None, PCWSTR::null());
        let _ = CloseServiceHandle(m);
        count
    }
}

pub fn first() -> Numbers {
    let p = crate::config::home().join("first.json");
    if let Some(n) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()) { return n; }
    let n = now();
    let _ = std::fs::create_dir_all(crate::config::home());
    let _ = std::fs::write(p, serde_json::to_string(&n).unwrap_or_default());
    n
}
/// In minutes. Right after boot the numbers mean little.
/// Constant in tests, for reproducible pictures
pub fn uptime() -> u64 { if crate::DRY { 372 } else { unsafe { windows::Win32::System::SystemInformation::GetTickCount64() / 60000 } } }
pub fn edition() -> String { reg::string(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "DisplayVersion").unwrap_or_default() }
