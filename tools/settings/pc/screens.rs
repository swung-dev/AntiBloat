//! Screens: size, refresh rate, scale, direction, HDR, which one is the main one.
use super::{Back, Done, End, Row, group, job};
use crate::sys::care;
use windows::{Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*}, core::{HSTRING, PCWSTR}};

#[derive(Clone)]
pub struct Screen { /** \\.\DISPLAY1 */ pub device: String, pub name: String, path: (LUID, u32, u32), pub mode: DEVMODEW, pub modes: Vec<(u32, u32, u32)>, /** Percent now, and those that are possible */ pub scale: Option<(u32, Vec<u32>)>, pub hdr: Option<bool>, pub main: bool }
const SCALES: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
#[repr(C)] struct ScaleGet { head: DISPLAYCONFIG_DEVICE_INFO_HEADER, least: i32, now: i32, most: i32 }
#[repr(C)] struct ScaleSet { head: DISPLAYCONFIG_DEVICE_INFO_HEADER, to: i32 }
fn head<T>(kind: i32, id: LUID, n: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER { DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: size_of::<T>() as u32, adapterId: id, id: n } }
fn wide(w: &[u16]) -> String { String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())]) }
fn empty() -> DEVMODEW { DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() } }

pub fn all() -> Vec<Screen> {
    unsafe {
        let (mut p, mut m) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m).is_err() { return vec![]; }
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); p as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None).is_err() { return vec![]; }
        let mut l: Vec<Screen> = paths[..p as usize].iter().filter_map(|x| {
            let (id, source, target) = (x.sourceInfo.adapterId, x.sourceInfo.id, x.targetInfo.id);
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header: head::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME.0, id, source), ..Default::default() };
            if DisplayConfigGetDeviceInfo(&mut s.header) != 0 { return None; }
            let device = wide(&s.viewGdiDeviceName);
            let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME { header: head::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME.0, x.targetInfo.adapterId, target), ..Default::default() };
            let name = if DisplayConfigGetDeviceInfo(&mut t.header) == 0 { wide(&t.monitorFriendlyDeviceName) } else { String::new() };
            let d = HSTRING::from(&device);
            let mut mode = empty();
            if !EnumDisplaySettingsExW(&d, ENUM_CURRENT_SETTINGS, &mut mode, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() { return None; }
            let mut modes = vec![];
            for n in 0.. { let mut m = empty(); if !EnumDisplaySettingsExW(&d, ENUM_DISPLAY_SETTINGS_MODE(n), &mut m, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() { break; }
                if m.dmBitsPerPel == 32 && m.dmPelsHeight >= 600 { modes.push((m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency)); } }
            modes.sort_by_key(|m| std::cmp::Reverse((m.0 * m.1, m.0, m.2)));
            modes.dedup();
            let mut g = ScaleGet { head: head::<ScaleGet>(-3, id, source), least: 0, now: 0, most: 0 };
            // Steps away from what Windows recommends for this screen
            let scale = (DisplayConfigGetDeviceInfo(&mut g.head) == 0).then(|| { let at = |n: i32| SCALES.get((n - g.least).max(0) as usize).copied().unwrap_or(100); (at(g.now), (g.least..=g.most).map(at).collect()) });
            let mut h = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: head::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO.0, x.targetInfo.adapterId, target), ..Default::default() };
            let hdr = (DisplayConfigGetDeviceInfo(&mut h.header) == 0 && h.Anonymous.value & 1 != 0).then_some(h.Anonymous.value & 2 != 0);
            let at = mode.Anonymous1.Anonymous2.dmPosition;
            Some(Screen { main: at.x == 0 && at.y == 0, name: if name.is_empty() { "Built-in screen".into() } else { name }, device, path: (id, source, target), mode, modes, scale, hdr })
        }).collect();
        l.sort_by_key(|s| s.mode.Anonymous1.Anonymous2.dmPosition.x);
        l
    }
}
fn said(r: DISP_CHANGE) -> Result<(), String> { match r { DISP_CHANGE_SUCCESSFUL => Ok(()), DISP_CHANGE_RESTART => Err("This needs a restart of the PC".into()), DISP_CHANGE_BADMODE => Err("This screen cannot do that".into()), _ => Err("The graphics driver refused it".into()) } }
/// `test`: only asks whether it would work
fn put(s: &Screen, m: &DEVMODEW, test: bool) -> Result<(), String> { unsafe { said(ChangeDisplaySettingsExW(&HSTRING::from(&s.device), Some(m), None, if test { CDS_TEST } else { CDS_UPDATEREGISTRY }, None)) } }
/// The change, and the way back in case nothing can be seen any more
fn change(s: &Screen, f: impl Fn(&mut DEVMODEW)) -> Done {
    let mut m = s.mode;
    f(&mut m);
    put(s, &m, true)?;
    put(s, &m, false)?;
    let old = s.clone();
    Ok(Some(Back(job(move || put(&old, &old.mode, false).map(|_| None)))))
}
fn sized(m: &mut DEVMODEW, (w, h, hz): (u32, u32, u32)) { (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency) = (w, h, hz); m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY; }
fn turned(m: &mut DEVMODEW, to: u32) { let was = unsafe { m.Anonymous1.Anonymous2.dmDisplayOrientation.0 }; if was % 2 != to % 2 { std::mem::swap(&mut m.dmPelsWidth, &mut m.dmPelsHeight); } m.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(to); m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYORIENTATION; }
fn scaled(s: &Screen, to: u32) -> Done {
    let set = |s: &Screen, to: u32| -> Result<(), String> { unsafe {
        let mut g = ScaleGet { head: head::<ScaleGet>(-3, s.path.0, s.path.1), least: 0, now: 0, most: 0 };
        if DisplayConfigGetDeviceInfo(&mut g.head) != 0 { return Err("Windows does not say how this screen is scaled".into()); }
        let n = SCALES.iter().position(|x| *x == to).unwrap_or(0) as i32 + g.least;
        let p = ScaleSet { head: head::<ScaleSet>(-4, s.path.0, s.path.1), to: n.clamp(g.least, g.most) };
        if DisplayConfigSetDeviceInfo(&p.head) == 0 { Ok(()) } else { Err("Windows did not take this scale".into()) }
    } };
    let was = s.scale.as_ref().map_or(100, |x| x.0);
    set(s, to)?;
    let s = s.clone();
    Ok(Some(Back(job(move || set(&s, was).map(|_| None)))))
}
fn hdr(s: &Screen, on: bool) -> Done { let mut p = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE { header: head::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>(DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE.0, s.path.0, s.path.2), ..Default::default() }; p.Anonymous.value = on as u32; if unsafe { DisplayConfigSetDeviceInfo(&p.header) } == 0 { Ok(None) } else { Err("The screen did not take it".into()) } }
/// The others keep their places around it
fn main_one(l: &[Screen], n: usize) -> Done {
    unsafe {
        let at = l[n].mode.Anonymous1.Anonymous2.dmPosition;
        for (i, s) in l.iter().enumerate() {
            let mut m = s.mode;
            m.dmFields = DM_POSITION;
            let p = m.Anonymous1.Anonymous2.dmPosition;
            m.Anonymous1.Anonymous2.dmPosition = POINTL { x: p.x - at.x, y: p.y - at.y };
            said(ChangeDisplaySettingsExW(&HSTRING::from(&s.device), Some(&m), None, CDS_UPDATEREGISTRY | CDS_NORESET | if i == n { CDS_SET_PRIMARY } else { CDS_TYPE(0) }, None))?;
        }
        said(ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None)).map(|_| None)
    }
}
fn project(how: SET_DISPLAY_CONFIG_FLAGS) -> Done { if unsafe { SetDisplayConfig(None, None, SDC_APPLY | how) } == 0 { Ok(Some(Back(job(|| { unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND); } Ok(None) })))) } else { Err("There is no second screen for that".into()) } }

/// The part of Windows that draws the screen, and what was done to keep it fast. `looked`: it is switched on, and when it last looked, 0 for never.
fn smooth(able: bool, looked: Option<u64>, r: &care::Record) -> Vec<Row> {
    const WHAT: &str = "Refreshes the part of Windows that draws the screen: as soon as it has become slow and nobody has used the PC for 5 minutes, or every hour in a quiet moment. The screen is black for a moment then. Never during a game, a video, a call or a film of hClip. Your windows stay open, but in rare cases Windows signs you out, and what is not saved is lost.";
    let title = "Keep the screen smooth by itself";
    if !able && looked.is_none() { return vec![Row::new("\u{E9D9}", title, "This only works for an account that is an administrator itself", End::None)]; }
    let on = looked.is_some();
    let now = if !on { care::When::Never } else if r.hourly { care::When::Hourly } else { care::When::Slow };
    let picks = [(care::When::Never, "Off"), (care::When::Slow, "When it is slow"), (care::When::Hourly, "Every hour")].map(|(w, name)| (name.to_string(), w == now, job(move || if care::when() == w { Ok(None) } else { care::switch(w).map(|()| None) }))).to_vec();
    let mut o = vec![Row::new("\u{E9D9}", title, &format!("{WHAT} Windows asks for your permission once."), End::Picks(picks))];
    let when = |t: u64| { let s = crate::files::list::time_text(t); match s.split_once(',') { Some((d @ ("Today" | "Yesterday"), rest)) => format!("{}{rest}", d.to_lowercase() + ","), _ => s } };
    let mut more = vec![];
    if let Some(t) = looked { more.push(if t > 0 { format!("It last looked {}.", when(t)) } else { "It has not looked yet.".into() }); }
    if let Some((_, ms)) = r.normal { more.push(format!("Freshly started, this PC needs {ms:.1} ms for a picture.")); }
    match r.done.last() {
        Some(d) if d.went => o.push(Row::new("\u{E72C}", &format!("Last refreshed {}: {}", when(d.at), match d.after { Some(a) => format!("{:.1} ms, then {a:.1} ms", d.before), None => format!("{:.1} ms before", d.before) }), &more.join(" "), End::None)),
        Some(d) => o.push(Row::new("\u{E72C}", &format!("Not refreshed {}", when(d.at)), &format!("Windows did not let it be started again. {}", more.join(" ")), End::None)),
        None if on => o.push(Row::new("\u{E72C}", "Nothing had to be refreshed yet", &more.join(" "), End::None)),
        None => {}
    }
    o
}

pub fn rows() -> Vec<Row> {
    let l = all();
    let mut o = smooth(care::able(), care::there(), &care::known());
    if l.is_empty() { o.push(Row::new("\u{E7F4}", "Windows names no screen", "This happens over a remote connection", End::None)); return o; }
    for (n, s) in l.iter().enumerate() {
        let (w, h, hz) = (s.mode.dmPelsWidth, s.mode.dmPelsHeight, s.mode.dmDisplayFrequency);
        o.push(group(&if l.len() > 1 { format!("{}, screen {}{}", s.name, n + 1, if s.main { ", the main one" } else { "" }) } else { s.name.clone() }));
        let to = |m: (u32, u32, u32)| { let s = s.clone(); job(move || change(&s, |d| sized(d, m))) };
        let mut sizes: Vec<(u32, u32)> = s.modes.iter().map(|m| (m.0, m.1)).collect();
        sizes.dedup();
        o.push(Row::new("\u{E799}", "Resolution", "", End::List(format!("{w} \u{D7} {h}"), sizes.iter().enumerate().map(|(i, z)| { let best = s.modes.iter().filter(|m| (m.0, m.1) == *z).map(|m| m.2).min_by_key(|x| x.abs_diff(hz)).unwrap_or(60); (format!("{} \u{D7} {}{}", z.0, z.1, if i == 0 { "  sharpest" } else { "" }), *z == (w, h), to((z.0, z.1, best))) }).collect())));
        let rates: Vec<u32> = s.modes.iter().filter(|m| (m.0, m.1) == (w, h)).map(|m| m.2).collect();
        let most = rates.iter().max().copied().unwrap_or(hz);
        o.push(Row::new("\u{E916}", "Refresh rate", &if hz + 1 < most { format!("This screen can show up to {most} pictures a second") } else { String::new() }, End::List(format!("{hz} Hz"), rates.iter().map(|r| (format!("{r} Hz"), *r == hz, to((w, h, *r)))).collect())));
        if let Some((now, can)) = &s.scale { o.push(Row::new("\u{E8E9}", "Size of text and windows", "", End::List(format!("{now} %"), can.iter().map(|p| { let (s, p) = (s.clone(), *p); (format!("{p} %"), p == *now, job(move || scaled(&s, p))) }).collect()))); }
        let way = unsafe { s.mode.Anonymous1.Anonymous2.dmDisplayOrientation.0 };
        o.push(Row::new("\u{E7AD}", "Direction", "", End::List(["Wide", "Upright", "Wide, upside down", "Upright, upside down"][way.min(3) as usize].into(), ["Wide", "Upright", "Wide, upside down", "Upright, upside down"].iter().enumerate().map(|(i, t)| { let s = s.clone(); (t.to_string(), i as u32 == way, job(move || change(&s, |d| turned(d, i as u32)))) }).collect())));
        if let Some(on) = s.hdr { let s = s.clone(); o.push(Row::new("\u{E706}", "HDR", "Brighter lights and more colours in games and videos made for it", End::Switch(on, job(move || hdr(&s, !on))))); }
        if l.len() > 1 && !s.main { let l = l.clone(); o.push(Row::new("\u{E734}", "Main screen", "Games and new windows open here", End::Buttons(vec![("Make it the main one".into(), false, job(move || main_one(&l, n)))]))); }
    }
    let lights = crate::sys::bright::all();
    if !lights.is_empty() { o.push(group("Brightness")); }
    for x in lights { let v = x.now; o.push(Row::new("\u{E706}", &x.name.clone(), "", End::Slide { now: v, unit: "%", most: 100.0, to: std::sync::Arc::new(move |v| crate::sys::bright::set(&x, v)), live: false })); }
    if l.len() > 1 { let p = |t: &str, f: SET_DISPLAY_CONFIG_FLAGS| (t.to_string(), false, job(move || project(f))); o.push(group("Several screens")); o.push(Row::new("\u{EBC6}", "Show the desktop", "", End::Buttons(vec![p("On all, larger", SDC_TOPOLOGY_EXTEND), p("The same on all", SDC_TOPOLOGY_CLONE), p("Only on the first", SDC_TOPOLOGY_INTERNAL), p("Only on the second", SDC_TOPOLOGY_EXTERNAL)]))); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_what_the_care_has_done() {
        let r = |done: Vec<care::Done>| { let mut r = care::Record::default(); (r.normal, r.done) = (Some((1, 0.52)), done); r };
        let d = |after: Option<f32>, went: bool| care::Done { at: 134_100_000_000_000_000, before: 9.81, after, went };
        let titles = |able: bool, looked: Option<u64>, r: &care::Record| smooth(able, looked, r).iter().map(|r| r.title.clone()).collect::<Vec<_>>();
        assert_eq!((titles(true, None, &r(vec![])).len(), titles(true, Some(0), &r(vec![]))[1].as_str()), (1, "Nothing had to be refreshed yet"));
        let t = &titles(true, Some(134_100_000_000_000_000), &r(vec![d(Some(0.6), true)]))[1];
        assert!(t.starts_with("Last refreshed ") && t.ends_with(": 9.8 ms, then 0.6 ms"), "{t}");
        assert!(titles(true, Some(0), &r(vec![d(None, true)]))[1].ends_with(": 9.8 ms before") && titles(true, Some(0), &r(vec![d(None, false)]))[1].starts_with("Not refreshed "));
        let l = smooth(false, None, &r(vec![]));
        assert!(l.len() == 1 && matches!(l[0].end, End::None) && l[0].about.contains("administrator"));
        let chosen = |looked: Option<u64>, hourly: bool| { let mut r = r(vec![]); r.hourly = hourly; match &smooth(true, looked, &r)[0].end { End::Picks(l) => l.iter().filter(|p| p.1).map(|p| p.0.clone()).collect::<Vec<_>>(), _ => vec![] } };
        assert_eq!([chosen(None, false), chosen(None, true), chosen(Some(0), false), chosen(Some(0), true)], [["Off"], ["Off"], ["When it is slow"], ["Every hour"]]);
    }
    /// Asks the real screens whether every mode would work. Changes nothing.
    #[test]
    fn modes_would_work() {
        let l = all();
        for s in &l {
            println!("{} {} {}x{} {} Hz, {} modes, scale {:?}, hdr {:?}, main {}", s.device, s.name, s.mode.dmPelsWidth, s.mode.dmPelsHeight, s.mode.dmDisplayFrequency, s.modes.len(), s.scale, s.hdr, s.main);
            assert!(s.modes.contains(&(s.mode.dmPelsWidth, s.mode.dmPelsHeight, s.mode.dmDisplayFrequency)) || s.modes.is_empty());
            if let Some((now, can)) = &s.scale { assert!(can.contains(now) && can[0] == 100, "{now} {can:?}"); }
            for m in s.modes.iter().take(3).chain(s.modes.last()) { let mut d = s.mode; sized(&mut d, *m); put(s, &d, true).unwrap(); }
            let mut d = s.mode;
            turned(&mut d, 1);
            assert_eq!((d.dmPelsWidth, d.dmPelsHeight), (s.mode.dmPelsHeight, s.mode.dmPelsWidth));
        }
        assert!(l.is_empty() || l.iter().filter(|s| s.main).count() == 1);
    }
}
