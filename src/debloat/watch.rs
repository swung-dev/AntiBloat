//! After a Windows update: has it brought something back?
use super::{facts, journal, packages, steps::{self, How, Whom}};
use crate::{config::cfg, shell::RETURNED, ui::win};
use windows::Win32::{Foundation::HWND, System::Com::*};

/// Entries that were taken out and are there again.
pub fn returned() -> Vec<String> {
    let apps = packages::of("");
    let mut l: Vec<String> = journal::standing().into_iter().filter(|r| steps::how(&r.step, &Whom(None), &apps) == How::Open).map(|r| r.entry).collect();
    l.sort();
    l.dedup();
    l
}

/// Looks once, and only when Windows has another build number than the last time.
pub fn after_update(hub: HWND) {
    if !cfg().on("watch") || cfg().seen_build == facts::exact_build() { return; }
    let hub = hub.0 as isize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(25)); // signing in is busy enough
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        win::post(HWND(hub as _), RETURNED, returned().len(), 0);
    });
}
