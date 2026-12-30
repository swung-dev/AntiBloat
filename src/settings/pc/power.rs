//! Power plan, and when screen and PC go to sleep.
use super::{Done, End, Row, group, job};
use windows::{Win32::{Foundation::*, System::{Power::*, SystemServices::*}}, core::GUID};

fn active() -> Option<GUID> { unsafe { let mut p = std::ptr::null_mut(); if PowerGetActiveScheme(None, &mut p).is_err() || p.is_null() { return None; } let g = *p; LocalFree(Some(HLOCAL(p as _))); Some(g) } }
fn name(g: &GUID) -> String { unsafe { let (mut b, mut n) = (vec![0u8; 1024], 1024); if PowerReadFriendlyName(None, Some(g), None, None, Some(b.as_mut_ptr()), &mut n).is_err() { return "A plan without a name".into(); } String::from_utf16_lossy(&b[..n as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()) } }
fn plans() -> Vec<GUID> { unsafe { (0..).map_while(|i| { let (mut g, mut n) = (GUID::zeroed(), size_of::<GUID>() as u32); PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as _), &mut n).is_ok().then_some(g) }).take(40).collect() } }
/// `cable`: plugged in, otherwise on battery
fn read(plan: &GUID, sub: &GUID, what: &GUID, cable: bool) -> Option<u32> { unsafe { let mut v = 0; if cable { PowerReadACValueIndex(None, Some(plan), Some(sub), Some(what), &mut v).is_ok() } else { PowerReadDCValueIndex(None, Some(plan), Some(sub), Some(what), &mut v) == 0 }.then_some(v) } }
fn write(plan: &GUID, sub: &GUID, what: &GUID, cable: bool, v: u32) -> Result<(), String> { unsafe { if cable { PowerWriteACValueIndex(None, plan, Some(sub), Some(what), v).is_ok() } else { PowerWriteDCValueIndex(None, plan, Some(sub), Some(what), v) == 0 }.then_some(()).ok_or("Windows did not take it".to_string()) } }
fn set(sub: GUID, what: GUID, cable: bool, v: u32) -> Done { let p = active().ok_or("There is no active plan")?; write(&p, &sub, &what, cable, v)?; if unsafe { PowerSetActiveScheme(None, Some(&p)) }.is_ok() { Ok(None) } else { Err("The plan could not be renewed".into()) } }
fn time(s: u32) -> String { match s { 0 => "Never".into(), s if s < 60 => format!("{s} s"), 60 => "1 minute".into(), s if s < 3600 => format!("{} minutes", s / 60), 3600 => "1 hour".into(), s => format!("{} hours", s / 3600) } }

pub fn rows() -> Vec<Row> {
    let mut o = vec![];
    let Some(now) = active() else { return vec![Row::new("\u{E945}", "Windows names no power plan", "", End::None)] };
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { let _ = GetSystemPowerStatus(&mut s); }
    let battery = s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255;
    if battery { let left = if s.BatteryLifeTime == u32::MAX { String::new() } else { format!(", about {} h {:02} min left", s.BatteryLifeTime / 3600, s.BatteryLifeTime / 60 % 60) }; o.push(Row::new(if s.ACLineStatus == 1 { "\u{E83E}" } else { "\u{E83F}" }, &format!("Battery {} %", s.BatteryLifePercent.min(100)), &if s.ACLineStatus == 1 { "Plugged in".to_string() } else { format!("On battery{left}") }, End::None)); }
    let l = plans();
    if l.len() > 1 { o.push(Row::new("\u{E945}", "Power plan", "While a game runs, AntiBloat can choose the fastest one by itself, see Optimize", End::List(name(&now), l.iter().map(|g| { let g2 = *g; (name(g), *g == now, job(move || if unsafe { PowerSetActiveScheme(None, Some(&g2)) }.is_ok() { Ok(None) } else { Err("Windows did not take this plan".into()) })) }).collect()))); }
    const TIMES: [u32; 12] = [60, 120, 180, 300, 600, 900, 1200, 1800, 3600, 7200, 18000, 0];
    for cable in [true, false] {
        if !cable && !battery { continue; }
        if battery { o.push(group(if cable { "Plugged in" } else { "On battery" })); }
        for (sign, title, sub, what) in [("\u{E7F4}", "Screen off after", GUID_VIDEO_SUBGROUP, GUID_VIDEO_POWERDOWN_TIMEOUT), ("\u{E708}", "Sleep after", GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT), ("\u{EDA2}", "Hard disks rest after", GUID_DISK_SUBGROUP, GUID_DISK_POWERDOWN_TIMEOUT)] {
            let Some(v) = read(&now, &sub, &what, cable) else { continue };
            o.push(Row::new(sign, title, "", End::List(time(v), TIMES.iter().map(|t| { let t = *t; (time(t), t == v, job(move || set(sub, what, cable, t))) }).collect())));
        }
        for (sign, title, what) in [("\u{E7E8}", "Power button", GUID_POWERBUTTON_ACTION), ("\u{E7F8}", "Closing the lid", GUID_LIDCLOSE_ACTION)] {
            let Some(v) = read(&now, &GUID_SYSTEM_BUTTON_SUBGROUP, &what, cable).filter(|_| battery || what == GUID_POWERBUTTON_ACTION) else { continue };
            let names = ["Nothing", "Sleep", "Hibernate", "Shut down", "Screen off"];
            o.push(Row::new(sign, title, "", End::List(names.get(v as usize).copied().unwrap_or("Something else").into(), names.iter().enumerate().map(|(i, n)| (n.to_string(), i as u32 == v, job(move || set(GUID_SYSTEM_BUTTON_SUBGROUP, what, cable, i as u32)))).collect())));
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Writes into a copy of the plan, which is deleted afterwards. The active one stays as it is.
    #[test]
    fn writes_into_a_copy() {
        let now = active().unwrap();
        let before = read(&now, &GUID_VIDEO_SUBGROUP, &GUID_VIDEO_POWERDOWN_TIMEOUT, true).unwrap();
        println!("{} plans, now {}, screen off after {}", plans().len(), name(&now), time(before));
        unsafe {
            let mut p = std::ptr::null_mut();
            if PowerDuplicateScheme(None, &now, &mut p).is_err() { return println!("no copy without more rights"); }
            let copy = *p;
            LocalFree(Some(HLOCAL(p as _)));
            let r = write(&copy, &GUID_VIDEO_SUBGROUP, &GUID_VIDEO_POWERDOWN_TIMEOUT, true, 420);
            let v = read(&copy, &GUID_VIDEO_SUBGROUP, &GUID_VIDEO_POWERDOWN_TIMEOUT, true);
            let gone = PowerDeleteScheme(None, &copy).is_ok();
            assert!(r.is_ok() && v == Some(420) && gone, "{r:?} {v:?} {gone}");
        }
        assert_eq!((active(), read(&now, &GUID_VIDEO_SUBGROUP, &GUID_VIDEO_POWERDOWN_TIMEOUT, true)), (Some(now), Some(before)));
        assert_eq!([0, 30, 60, 300, 3600, 18000].map(time), ["Never", "30 s", "1 minute", "5 minutes", "1 hour", "5 hours"]);
    }
}
