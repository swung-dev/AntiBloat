//! Heat of the graphics card and speed of the network. A thread that lives only while somebody looks.
use super::stats::{self, Meter};
use crate::ui::win;
use std::{sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::Win32::{Foundation::HWND, NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}};

#[derive(Clone, Copy, Default, Debug)]
pub struct Hardware { pub gpu: Option<f32>, /** Degrees, 0 when nobody knows. */ pub heat: u32, pub down: f64, pub up: f64 }

/// Tells `h` once a second, with a Box<Hardware> in w, until the answer is set to false.
pub fn watch(h: HWND, message: u32) -> Arc<AtomicBool> {
    let on = Arc::new(AtomicBool::new(true));
    let (mine, h) = (on.clone(), h.0 as isize);
    std::thread::spawn(move || {
        let mut meter = Meter::default();
        let mut last: Option<(u64, u64, Instant)> = None;
        while mine.load(SeqCst) {
            let mut n = Hardware { gpu: meter.read().gpu, heat: stats::heat(), ..Default::default() };
            let (i, o, t) = (traffic(), Instant::now(), last.is_none());
            if let Some((li, lo, at)) = last { let s = at.elapsed().as_secs_f64().max(0.001); (n.down, n.up) = (i.0.saturating_sub(li) as f64 / s, i.1.saturating_sub(lo) as f64 / s); }
            last = Some((i.0, i.1, o));
            win::post(HWND(h as _), message, Box::into_raw(Box::new(n)) as usize, 0);
            for _ in 0..if t { 4 } else { 10 } { if !mine.load(SeqCst) { break; } std::thread::sleep(Duration::from_millis(100)); }
        }
    });
    on
}

fn traffic() -> (u64, u64) {
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() { return (0, 0); }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // Bit 0: a real card, not one that a program made up
        let s = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp).fold((0, 0), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets));
        FreeMibTable(t as _);
        s
    }
}

/// "12th Gen Intel(R) Core(TM) i5-12400" is "Core i5-12400".
pub fn processor() -> String {
    let n = super::reg::string(super::reg::Root::Machine, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    short(&n)
}
fn short(n: &str) -> String {
    let n = n.split('@').next().unwrap_or("").replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let w: Vec<&str> = n.split_whitespace().filter(|w| !matches!(*w, "Intel" | "AMD" | "CPU" | "Processor" | "Gen") && !w.ends_with("-Core") && !(w.ends_with("th") && w.len() < 5)).collect();
    let mut s = w.join(" ");
    if let Some(i) = s.find(" with ") { s.truncate(i); }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_names() {
        assert_eq!(super::short("12th Gen Intel(R) Core(TM) i5-12400"), "Core i5-12400");
        assert_eq!(super::short("AMD Ryzen 5 5600X 6-Core Processor"), "Ryzen 5 5600X");
        assert_eq!(super::short("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"), "Core i7-9700K");
        assert_eq!(super::short("AMD Ryzen 7 7840U w/ Radeon 780M Graphics"), "Ryzen 7 7840U w/ Radeon 780M Graphics");
    }
    #[test]
    fn answers() { println!("{} degrees, {:?}, {}", super::stats::heat(), super::traffic(), super::processor()); }
}
