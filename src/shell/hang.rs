//! Dropdowns that are attached to the bar. The bar's bottom line continues as their outline.
use super::{REDRAW, sh};
use crate::{config::cfg, ui::{Theme, draw::*, ground, win::{self, Screen}}};
use std::cell::RefCell;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::HWND_TOPMOST};

/// Radius of the concave corners
pub const CURVE: f32 = 13.0;
/// Popups within this distance attach
const NEAR: f32 = 12.0;
/// Time for sliding out and back, longer for tall ones
pub fn out(high: f32) -> f32 { (360.0 + high * 0.4).min(620.0) }
pub fn back(high: f32) -> f32 { out(high) * 0.62 }
thread_local!(/** Window, left, right */ static ALL: RefCell<Vec<(isize, i32, i32)>> = const { RefCell::new(vec![]) });

/// Bottom edge of the bar. `None`: bar at the bottom, in pieces, transparent, or off.
pub fn edge(s: &Screen) -> Option<i32> {
    let c = cfg();
    if !c.on("bar") || c.get("bar_edge") != "top" || c.get("bar_shape") != "whole" || ground::material() == ground::Material::Clear || c.get("frame") != "flat" { return None; }
    let usual = s.all.top + (c.num("bar_height") * s.scale).round() as i32;
    if super::postcard::drawing() { return Some(usual); }
    let bar = sh(|x| x.bars.iter().map(|b| win::rect_of(*b)).find(|r| r.left >= s.all.left && r.left < s.all.right && r.bottom > s.all.top - 400 && r.top < s.all.bottom))?;
    // It may be sliding in
    Some(if c.get("bar_hide") == "auto" { usual } else { bar.bottom.max(usual) })
}
pub fn from(s: &Screen, at: POINT) -> Option<i32> { edge(s).filter(|b| at.y <= b + (NEAR * s.scale) as i32) }

/// Tells the bar where to interrupt its line. `None`: closed.
pub fn tell(h: HWND, part: Option<(i32, i32)>) {
    let new = ALL.with_borrow_mut(|l| {
        let was = l.iter().find(|x| x.0 == h.0 as isize).map(|x| (x.1, x.2));
        if was == part { return false; }
        l.retain(|x| x.0 != h.0 as isize);
        if let Some((a, b)) = part { l.push((h.0 as isize, a, b)); }
        true
    });
    if new { for b in sh(|s| s.bars.clone()) { win::post(b, REDRAW, 0, 0); } }
}
/// Merged and sorted
pub fn gaps(s: &Screen) -> Vec<(i32, i32)> {
    let mut l: Vec<(i32, i32)> = ALL.with_borrow(|l| l.iter().filter(|x| x.1 >= s.all.left && x.2 <= s.all.right).map(|x| (x.1, x.2)).collect());
    l.sort();
    let mut out: Vec<(i32, i32)> = vec![];
    for g in l { match out.last_mut() { Some(o) if g.0 <= o.1 + 2 => o.1 = o.1.max(g.1), _ => out.push(g) } }
    out
}

/// `r` starts at the bar's edge, `x`: left edge of the window on the screen
pub fn body(c: &Canvas, t: &Theme, r: Rect, k: f32, s: &Screen, x: i32) {
    let across = ((s.all.left - x) as f32 / s.scale, (s.all.right - x) as f32 / s.scale);
    t.hang(c, Rect { y: r.y - 0.5, h: r.h + 0.5, ..r }, k, CURVE, across);
}

/// Roll-out animation
#[derive(Default)]
pub struct Blind { out: Surface }
impl Blind {
    /// `r`: the body inside the surface. `part`: 0 to 1.
    pub fn show(&mut self, from: &Surface, h: HWND, at: POINT, part: f32, r: Rect, k: f32) {
        let left = at.x + (r.x * k).round() as i32;
        tell(h, (part > 0.0).then_some((left, left + (r.w * k).round() as i32)));
        if part >= 1.0 { self.out.free(); return from.show(h, at.x, at.y, 1.0); }
        let px = |v: f32| (v * k).round() as i32;
        let (top, all, f) = (px(r.y), px(r.h), px(CURVE));
        let n = (all as f32 * part.max(0.0)) as i32;
        self.out.size(from.w, from.h);
        self.out.wipe();
        self.out.piece(from, POINT { x: 0, y: top + all - n }, POINT { x: 0, y: top }, from.w, from.h - top - all + n);
        if n > f { for x in [px(r.x) - f, px(r.right()) - px(1.5)] { self.out.piece(from, POINT { x, y: top }, POINT { x, y: top }, f + px(1.5), f); } }
        self.out.show(h, at.x, at.y, 1.0);
    }
}
pub fn below_bar(h: HWND) {
    let bar = sh(|s| s.bars.first().copied()).unwrap_or(HWND_TOPMOST);
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOSIZE};
    win::place(h, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE);
    win::place(h, RECT::default(), bar, SWP_NOMOVE | SWP_NOSIZE);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Frames of the panel sliding out and changing its page, side by side
    #[test]
    #[ignore = "only draws, for a look"]
    fn motion_look() {
        use crate::{monkey, shell::{bar, pages}};
        monkey::apart("motion");
        let s = monkey::furnish(true, "dark");
        let b = bar::open(s).unwrap();
        sh(|x| x.bars = vec![b]);
        let p = pages::open(s).unwrap();
        sh(|x| x.panel = p);
        let run = |ms: u128| { let t = std::time::Instant::now(); while t.elapsed().as_millis() < ms { monkey::pump(4); for x in [p, b] { if let Some(v) = win::find(x) { v.borrow_mut().frame(); } } } };
        let mut strip = Surface::default();
        let (w, h) = (800, 450);
        strip.size(w * 4, h * 5);
        let left = (s.all.right - s.all.left - w) / 2;
        let mut n = 0;
        let mut shot = |strip: &Surface| {
            let at = ((n % 4 * w) as f32, (n / 4 * h) as f32);
            strip.touch(1.0, rect(at.0, at.1, w as f32 - 4.0, h as f32 - 4.0), |c| {
                c.fill(rect(at.0, at.1, w as f32, h as f32), Color(0x35506A, 1.0));
                for x in [p, b] { if win::visible(x) { let (i, r) = (monkey::seen(x), win::rect_of(x)); c.image(&i, rect(at.0 + (r.left - s.all.left - left) as f32, at.1 + (r.top - s.all.top) as f32, i.w as f32, i.h as f32), 0.0, 1.0); } }
            });
            n += 1;
        };
        win::post(p, crate::shell::PANEL, 0, 0);
        for _ in 0..8 { run(45); shot(&strip); }
        run(1300);
        win::post(p, windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN, 0x27, 0);
        for _ in 0..8 { run(45); shot(&strip); }
        run(1300);
        win::post(p, windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN, 0x1B, 0);
        for _ in 0..4 { run(35); shot(&strip); }
        strip.save("motion.bmp");
        win::close(p); win::close(b);
    }
    #[test]
    fn one_line_with_the_bar() {
        use crate::{config, monkey, shell::{bar, menu, panel}};
        monkey::apart("hang");
        for (design, theme) in [("linux", "dark"), ("linux", "light"), ("clean", "dark")] {
            let s = monkey::furnish(design == "linux", theme);
            for (k, v) in [("design", design), ("material", "solid")] { config::set_for_test(k, v); }
            let b = bar::open(s).unwrap();
            sh(|x| x.bars = vec![b]);
            let p = panel::open(s).unwrap();
            sh(|x| x.panel = p);
            let foot = win::rect_of(b).bottom;
            assert_eq!(edge(&s), Some(foot));
            win::post(p, crate::shell::PANEL, 0, 0);
            let settle = |h: HWND| for _ in 0..200 { monkey::pump(10); let Some(v) = win::find(h) else { return }; let more = v.borrow_mut().frame(); if !more { return; } };
            monkey::pump(60);
            settle(p);
            menu::show((0..6).map(|n| menu::item(crate::ui::sign::GEAR, format!("Line {n}"), || {})).collect(), POINT { x: s.all.right - 60, y: foot }, false);
            settle(menu::window());
            let g = gaps(&s);
            assert!(!g.is_empty() && g.iter().all(|g| g.0 >= s.all.left && g.1 <= s.all.right), "{g:?}");
            let mut all = Surface::default();
            all.size(s.all.right - s.all.left, 620);
            all.draw(1.0, |c| c.clear(Color(if theme == "dark" { 0x35506A } else { 0xBFD0DC }, 1.0)));
            for h in [p, b, menu::window()] { let (v, r) = (win::find(h).unwrap(), win::rect_of(h)); v.borrow_mut().touched(); v.borrow_mut().message(REDRAW, WPARAM(0), LPARAM(0)); let i = monkey::seen(h); all.touch(1.0, rect(0.0, 0.0, 5000.0, 620.0), |c| c.image(&i, rect((r.left - s.all.left) as f32, (r.top - s.all.top) as f32, i.w as f32, i.h as f32), 0.0, 1.0)); }
            all.save(&format!("hang-{design}-{theme}.bmp"));
            win::close(menu::window());
            win::post(p, crate::shell::FRONT, 0, 0);
            monkey::pump(60);
            settle(p);
            assert!(gaps(&s).is_empty(), "the line is whole again");
            win::close(p); win::close(b);
            sh(|x| x.bars.clear());
        }
    }
    #[test]
    fn gaps_do_not_overlap() {
        let s = Screen { all: RECT { left: 0, top: 0, right: 1000, bottom: 800 }, scale: 1.0, ..win::screens()[0] };
        ALL.with_borrow_mut(|l| *l = vec![(1, 600, 700), (2, 100, 300), (3, 250, 320), (4, 1100, 1200)]);
        assert_eq!(gaps(&s), [(100, 320), (600, 700)]);
        ALL.with_borrow_mut(|l| l.clear());
    }
}
