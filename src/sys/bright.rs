//! Monitor brightness over DDC/CI. Slow or unsupported on some monitors, so always on a thread.
use windows::Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*};

/// Name and brightness, 0 to 1
#[derive(Clone, PartialEq, Debug)]
pub struct Light { pub at: (i32, i32), pub name: String, pub now: f32, least: u32, most: u32 }
fn each(mut f: impl FnMut(&PHYSICAL_MONITOR, (i32, i32))) {
    extern "system" fn one(m: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> windows::core::BOOL { unsafe { (*(l.0 as *mut Vec<(isize, (i32, i32))>)).push((m.0 as isize, ((*r).left, (*r).top))); } true.into() }
    let mut l: Vec<(isize, (i32, i32))> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut l as *mut _ as isize));
        for (m, at) in l {
            let mut n = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(HMONITOR(m as _), &mut n).is_err() || n == 0 { continue; }
            let mut p = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(HMONITOR(m as _), &mut p).is_err() { continue; }
            for x in &p { f(x, at); }
            let _ = DestroyPhysicalMonitors(&p);
        }
    }
}
/// Up to 100 ms per monitor
pub fn all() -> Vec<Light> {
    let mut l = vec![];
    each(|m, at| unsafe {
        let (mut a, mut b, mut c) = (0, 0, 0);
        if GetMonitorBrightness(m.hPhysicalMonitor, &mut a, &mut b, &mut c) == 0 || c <= a { return; }
        let d = m.szPhysicalMonitorDescription;
        let name = String::from_utf16_lossy(&d[..d.iter().position(|x| *x == 0).unwrap_or(d.len())]);
        l.push(Light { at, name: if name.is_empty() || name.starts_with("Generic") { "Monitor".into() } else { name }, now: (b - a) as f32 / (c - a) as f32, least: a, most: c });
    });
    l
}
/// On a thread. Skips intermediate values while a slider is dragged.
pub fn set(l: &Light, to: f32) {
    use std::sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
    static WISH: Mutex<Vec<((i32, i32), u32)>> = Mutex::new(vec![]);
    static RUNS: AtomicBool = AtomicBool::new(false);
    if crate::DRY { return; }
    let v = l.least + (to.clamp(0.0, 1.0) * (l.most - l.least) as f32).round() as u32;
    if let Ok(mut w) = WISH.lock() { w.retain(|x| x.0 != l.at); w.push((l.at, v)); }
    if RUNS.swap(true, SeqCst) { return; }
    std::thread::spawn(|| {
        while let Some((at, v)) = WISH.lock().ok().and_then(|mut w| w.pop()) { each(|m, a| if a == at { unsafe { SetMonitorBrightness(m.hPhysicalMonitor, v); } }); std::thread::sleep(std::time::Duration::from_millis(60)); }
        RUNS.store(false, SeqCst);
    });
}
#[cfg(test)]
mod tests { #[test] fn asks_only() { for l in super::all() { println!("{:.0} % of {}..{}", l.now * 100.0, l.least, l.most); assert!((0.0..=1.0).contains(&l.now)); } } }
