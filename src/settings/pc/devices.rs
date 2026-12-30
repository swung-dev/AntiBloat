//! Mouse and keyboard.
use super::{Done, End, Row, group, job};
use crate::sys::reg::{self, Raw, Root};
use windows::Win32::{UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

fn get(what: SYSTEM_PARAMETERS_INFO_ACTION) -> u32 { let mut v = 0u32; unsafe { let _ = SystemParametersInfoW(what, 0, Some(&mut v as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } v }
fn put(what: SYSTEM_PARAMETERS_INFO_ACTION, w: u32, p: usize) -> Done { unsafe { SystemParametersInfoW(what, w, (p != 0).then_some(p as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.map(|_| None).map_err(|e| e.message()) }
fn precise() -> [i32; 3] { let mut v = [0i32; 3]; unsafe { let _ = SystemParametersInfoW(SPI_GETMOUSE, 0, Some(v.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } v }
fn set_precise(on: bool) -> Done { let mut v = if on { [6i32, 10, 1] } else { [0; 3] }; put(SPI_SETMOUSE, 0, v.as_mut_ptr() as usize) }

pub fn rows() -> Vec<Row> {
    let mut o = vec![group("Mouse")];
    let speed = get(SPI_GETMOUSESPEED).clamp(1, 20);
    o.push(Row::new("\u{E962}", "Speed", "10 is the usual one", End::Slide { now: speed as f32 / 20.0, unit: "", most: 20.0, to: std::sync::Arc::new(|v| { let _ = put(SPI_SETMOUSESPEED, 0, (v * 20.0).round().max(1.0) as usize); }), live: false }));
    let on = precise()[2] != 0;
    o.push(Row::new("\u{E7C9}", "Acceleration", "Fast movements go further. Most players turn it off", End::Switch(on, job(move || set_precise(!on)))));
    let lines = get(SPI_GETWHEELSCROLLLINES);
    o.push(Row::new("\u{E8CB}", "One step of the wheel", "", End::List(if lines == u32::MAX { "One page".into() } else { format!("{lines} lines") }, [1, 2, 3, 5, 7, 10, u32::MAX].iter().map(|n| { let n = *n; (if n == u32::MAX { "One page".into() } else if n == 1 { "1 line".into() } else { format!("{n} lines") }, n == lines, job(move || put(SPI_SETWHEELSCROLLLINES, n, 0))) }).collect())));
    let left = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    o.push(Row::new("\u{E8AB}", "Buttons swapped", "For the left hand", End::Switch(left, job(move || put(SPI_SETMOUSEBUTTONSWAP, !left as u32, 0)))));
    let ms = unsafe { GetDoubleClickTime() };
    o.push(Row::new("\u{E8B0}", "Double click", "Time between the two clicks", End::List(format!("{ms} ms"), [200, 300, 400, 500, 700, 900].iter().map(|n| { let n = *n; (format!("{n} ms"), n == ms, job(move || put(SPI_SETDOUBLECLICKTIME, n, 0))) }).collect())));
    o.push(group("Keyboard"));
    let (wait, fast) = (get(SPI_GETKEYBOARDDELAY).min(3), get(SPI_GETKEYBOARDSPEED).min(31));
    o.push(Row::new("\u{E765}", "A held key repeats after", "", End::Picks([(0u32, "0.25 s"), (1, "0.5 s"), (2, "0.75 s"), (3, "1 s")].map(|(n, s)| (s.to_string(), n == wait, job(move || put(SPI_SETKEYBOARDDELAY, n, 0)))).to_vec())));
    o.push(Row::new("\u{E765}", "Speed of the repetition", "", End::Slide { now: fast as f32 / 31.0, unit: "", most: 31.0, to: std::sync::Arc::new(|v| { let _ = put(SPI_SETKEYBOARDSPEED, (v * 31.0).round() as u32, 0); }), live: false }));
    let mut k = STICKYKEYS { cbSize: size_of::<STICKYKEYS>() as u32, ..Default::default() };
    unsafe { let _ = SystemParametersInfoW(SPI_GETSTICKYKEYS, k.cbSize, Some(&mut k as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    let asks = k.dwFlags.contains(SKF_HOTKEYACTIVE);
    o.push(Row::new("\u{E765}", "Five times Shift asks about sticky keys", "It interrupts games", End::Switch(asks, job(move || { let mut k = k; if asks { k.dwFlags &= !(SKF_HOTKEYACTIVE | SKF_CONFIRMHOTKEY); } else { k.dwFlags |= SKF_HOTKEYACTIVE | SKF_CONFIRMHOTKEY; } put(SPI_SETSTICKYKEYS, k.cbSize, &mut k as *mut _ as usize) }))));
    o.push(group("Drives and sticks"));
    const PLAY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
    let off = reg::dword(Root::User, PLAY, "DisableAutoplay") == Some(1);
    o.push(Row::new("\u{E88E}", "Windows asks what to do with a new stick", "", End::Switch(!off, job(move || reg::write(Root::User, PLAY, "DisableAutoplay", &Raw::dword(!off as u32)).map(|_| None).map_err(|e| e.message())))));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sets everything to what it is already, so nothing changes
    #[test]
    fn takes_what_it_gives() {
        let (speed, lines, p, wait) = (get(SPI_GETMOUSESPEED), get(SPI_GETWHEELSCROLLLINES), precise(), get(SPI_GETKEYBOARDDELAY));
        println!("speed {speed}, {lines} lines, {p:?}, delay {wait}");
        assert!((1..=20).contains(&speed) && wait < 4 && lines > 0);
        put(SPI_SETMOUSESPEED, 0, speed as usize).unwrap();
        put(SPI_SETWHEELSCROLLLINES, lines, 0).unwrap();
        assert_eq!((get(SPI_GETMOUSESPEED), get(SPI_GETWHEELSCROLLLINES), precise(), get(SPI_GETKEYBOARDDELAY)), (speed, lines, p, wait));
    }
}
