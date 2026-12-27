//! Which windows stand where, and putting them back there. For each set of screens, so that a laptop finds its desk again.
use crate::{config::{self, cfg}, sys::windows::Window, ui::win};
use serde::{Deserialize, Serialize};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Spot { pub exe: String, pub title: String, pub at: [i32; 4], /** 0 as it is, 1 largest, 2 minimised. */ pub how: u8 }
/// The screens in one word.
pub fn screens(l: &[win::Screen]) -> String { l.iter().map(|s| format!("{}x{}+{}+{}@{}", s.all.right - s.all.left, s.all.bottom - s.all.top, s.all.left, s.all.top, (s.scale * 100.0) as i32)).collect::<Vec<_>>().join(" ") }
pub fn look(l: &[Window]) -> Vec<Spot> {
    l.iter().filter_map(|w| unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(HWND(w.h as _), &mut p).ok()?;
        let r = p.rcNormalPosition;
        let how = match SHOW_WINDOW_CMD(p.showCmd as i32) { SW_SHOWMAXIMIZED => 1, SW_SHOWMINIMIZED | SW_MINIMIZE | SW_SHOWMINNOACTIVE => 2, _ => 0 };
        Some(Spot { exe: w.exe.clone(), title: w.title.clone(), at: [r.left, r.top, r.right, r.bottom], how })
    }).collect()
}
/// Which window gets which place: the same program, and among several of it the one with the same title first. Each only once.
fn pairs(l: &[Window], spots: &[Spot]) -> Vec<(usize, usize)> {
    let (mut free, mut out): (Vec<usize>, Vec<(usize, usize)>) = ((0..l.len()).collect(), vec![]);
    let mut left: Vec<usize> = (0..spots.len()).collect();
    for same in [true, false] { left.retain(|s| { let Some(i) = free.iter().position(|w| l[*w].exe == spots[*s].exe && (!same || l[*w].title == spots[*s].title)) else { return true }; out.push((free.remove(i), *s)); false }); }
    out.sort();
    out
}
/// Puts all of them back. How many.
pub fn back(l: &[Window], spots: &[Spot]) -> usize {
    let p = pairs(l, spots);
    for (w, s) in &p {
        let (h, s) = (HWND(l[*w].h as _), &spots[*s]);
        if crate::DRY { continue; }
        let mut now = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe {
            if GetWindowPlacement(h, &mut now).is_err() { continue; }
            now.rcNormalPosition = RECT { left: s.at[0], top: s.at[1], right: s.at[2], bottom: s.at[3] };
            now.showCmd = match s.how { 1 => SW_SHOWMAXIMIZED, 2 => SW_SHOWMINNOACTIVE, _ => SW_SHOWNOACTIVATE }.0 as u32;
            now.flags = WPF_ASYNCWINDOWPLACEMENT;
            let _ = SetWindowPlacement(h, &now);
        }
    }
    p.len()
}
/// By hand, from Start: notes how everything stands now.
pub fn remember(l: &[Window], screens: &str) -> usize { let s = look(l); let n = s.len(); config::change(|c| { c.arranged.insert(screens.into(), s); while c.arranged.len() > 8 { c.arranged.pop_first(); } }); n }
pub fn noted(screens: &str) -> Vec<Spot> { cfg().arranged.get(screens).cloned().unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_window_finds_its_place() {
        let w = |h, exe: &str, title: &str| Window { h, title: title.into(), app: String::new(), exe: exe.into() };
        let s = |exe: &str, title: &str| Spot { exe: exe.into(), title: title.into(), ..Default::default() };
        let l = [w(1, "a.exe", "two"), w(2, "b.exe", "x"), w(3, "a.exe", "one"), w(4, "c.exe", "new")];
        assert_eq!(pairs(&l, &[s("a.exe", "one"), s("a.exe", "gone by now"), s("d.exe", "closed"), s("b.exe", "another title")]), [(0, 1), (1, 3), (2, 0)]);
        assert!(pairs(&l, &[]).is_empty() && pairs(&[], &[s("a.exe", "")]).is_empty());
        assert_eq!(back(&l, &[s("b.exe", "x")]), 1);
    }
}
