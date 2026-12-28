//! Checks after a Windows update whether removed things came back.
use super::{facts, journal, keep, packages, steps::{self, How, Whom}};
use crate::{config::cfg, shell::RETURNED, ui::win};
use windows::Win32::{Foundation::HWND, System::Com::*};

pub fn returned() -> Vec<String> {
    let apps = packages::of("");
    let mut l: Vec<String> = journal::standing().into_iter().filter(|r| steps::how(&r.step, &Whom(None), &apps) == How::Open).map(|r| r.entry).collect();
    l.sort();
    l.dedup();
    l
}

/// Only if the build number changed
pub fn after_update(hub: HWND) {
    if !cfg().on("watch") || cfg().seen_build == facts::exact_build() { return; }
    let hub = hub.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // Signing in is busy enough. What the task puts right a minute later is no news.
        std::thread::sleep(std::time::Duration::from_secs(if keep::there() { 150 } else { 25 }));
        let l = returned();
        let before = cfg().seen_build.split('.').next().and_then(|b| b.parse().ok()).unwrap_or(0);
        if before > 0 { let u = crate::config::Update { build: facts::exact_build(), before, at: crate::stamp().chars().take(10).collect(), returned: l.clone() }; crate::config::change(|c| { c.updates_seen.push(u); while c.updates_seen.len() > 12 { c.updates_seen.remove(0); } }); }
        win::post(HWND(hub as _), RETURNED, l.len(), 0);
    });
}
