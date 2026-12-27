//! The sound of the music along the lower edge of the wallpaper, below all windows. Works only while the desktop can be seen and something plays.
use super::{sh, widgets};
use crate::{config::cfg, sys::hear::{Ear, Show}, ui::{draw::*, theme, win::{self, DONE, Screen, View}}};
use std::cell::Cell;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });
const HIGH: f32 = 84.0;
const STEP: usize = 1;
/// Milliseconds between two steps. Enough for something that nobody looks straight at.
const PACE: u32 = 40;
struct Hum { me: HWND, screen: Screen, surface: Surface, ear: Option<Ear>, show: Show, empty: bool }
/// How many bars, and how far apart.
fn bars(wide: f32) -> (usize, f32) { let n = (wide / 14.0).clamp(20.0, 220.0) as usize; (n, wide / n as f32) }
pub fn build(main: Screen) {
    let h = HWND(OPEN.get() as _);
    if cfg().get("wall_sound") == "off" { if !h.is_invalid() { OPEN.set(0); win::close(h); } return; }
    if !h.is_invalid() { return win::post(h, super::RELOAD, 0, 0); }
    let mut s = win::floating("AntiBloat.Hum");
    s.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
    let Ok((h, v)) = win::open(Hum { me: HWND::default(), screen: main, surface: Surface::default(), ear: None, show: Show::default(), empty: true }, s) else { return };
    OPEN.set(h.0 as isize);
    v.borrow_mut().me = h;
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    widgets::down(h, false);
    tell();
}
pub fn end() { let h = HWND(OPEN.replace(0) as _); if !h.is_invalid() { win::close(h); } }
/// The song, the window in front or the screen is another one.
pub fn tell() { let h = HWND(OPEN.get() as _); if !h.is_invalid() { win::post(h, super::REDRAW, 0, 0); } }
impl Hum {
    fn wanted(&self) -> bool { sh(|s| s.song.playing && !s.song.player.is_empty()) && !widgets::covered(&self.screen) }
    fn look(&mut self) {
        let on = self.wanted();
        let player = sh(|s| s.song.player.clone());
        if !on { self.ear = None; } else if self.ear.as_ref().is_none_or(|e| e.player != player) { self.ear = Some(Ear::new(&player)); }
        if on || !self.empty { win::timer(self.me, STEP, PACE); } else { win::stop(self.me, STEP); }
    }
    /// One step. The same picture is used again, and only the bars are written into it.
    fn step(&mut self) {
        let k = self.screen.scale;
        let a = self.screen.all;
        let wide = (a.right - a.left) as f32 / k;
        // The soft kind covers the whole width, so it is lower to cost no more
        let soft = cfg().get("wall_sound") == "soft";
        let high = if soft { HIGH * 0.62 } else { HIGH };
        let (n, gap) = bars(wide);
        let heard = self.ear.as_ref().map(|e| e.now());
        let moves = self.show.step(heard.as_deref(), n);
        self.surface.size(a.right - a.left, (high * k) as i32);
        self.surface.wipe();
        self.empty = !moves;
        if moves {
            let t = theme();
            let ink = sh(|s| s.song.color).map_or(t.ring, |c| Color(c, 1.0));
            self.surface.sticks(k, self.show.bars.iter().enumerate().map(|(i, v)| {
                let x = i as f32 * gap;
                if soft { let h = 6.0 + v * (high - 10.0); (rect(x, high - h, gap, h + gap), ink.a(0.10 + 0.22 * v)) } else { let w = (gap * 0.42).clamp(2.0, 7.0); let h = 3.0 + v * (high - 12.0); (rect(x + (gap - w) / 2.0, high - h - 4.0, w, h), ink.a(0.35 + 0.5 * v)) }
            }));
        } else { win::stop(self.me, STEP); }
        self.surface.show(self.me, a.left, a.bottom - self.surface.h, 1.0);
    }
}
impl View for Hum {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            super::REDRAW => self.look(),
            super::RELOAD => { self.screen = win::screens().first().copied().unwrap_or(self.screen); self.look(); }
            WM_TIMER if w.0 == STEP => { if self.ear.is_some() && !self.wanted() { self.ear = None; } self.step(); }
            WM_NCHITTEST => return Some(LRESULT(HTTRANSPARENT as isize)),
            _ => return None,
        }
        DONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bars_from_edge_to_edge() {
        for w in [300.0, 1280.0, 1920.0, 5120.0] { let (n, g) = bars(w); assert!((20..=220).contains(&n) && (n as f32 * g - w).abs() < 0.1); }
        crate::monkey::apart("hum");
        let s = crate::monkey::furnish(true, "dark");
        crate::config::set_for_test("wall_sound", "bars");
        let mut h = Hum { me: HWND::default(), screen: Screen { scale: 1.0, all: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, ..s }, surface: Surface::default(), ear: None, show: Show::default(), empty: false };
        h.show.bars = (0..137).map(|i| ((i as f32 * 0.3).sin() * 0.5 + 0.5) * 0.9).collect();
        h.step();
        h.surface.save("hum.bmp");
        assert!(!h.empty);
        let t = std::time::Instant::now();
        for _ in 0..60 { h.show.bars.fill(0.6); h.step(); }
        println!("one step: {:?}", t.elapsed() / 60);
        // Without anything to hear it sinks and stops
        for _ in 0..200 { h.step(); std::thread::sleep(std::time::Duration::from_millis(4)); if h.empty { break; } }
        assert!(h.empty);
    }
    /// What a second of it costs with a real window, in parts of one core: the bars as music moves them, not at their highest.
    #[test]
    #[ignore = "a measurement"]
    fn what_a_second_costs() {
        crate::monkey::apart("humcost");
        crate::monkey::furnish(true, "dark");
        let s = win::screens()[0];
        for kind in ["bars", "soft"] {
            crate::config::set_for_test("wall_sound", kind);
            build(s);
            let h = HWND(OPEN.get() as _);
            let v = win::find(h).unwrap();
            let used = || unsafe { use windows::Win32::System::Threading::*; let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u); let l = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (l(k) + l(u)) as f64 / 1e7 };
            let from = used();
            for n in 0..750u32 { let mut v = v.borrow_mut(); let x = unsafe { &mut *(&mut *v as *mut dyn View as *mut Hum) }; let many = x.show.bars.len(); for i in 0..many { x.show.bars[i] = (0.25 + 0.3 * ((i as f32 * 0.4 + n as f32 * 0.2).sin())).max(0.03); } x.step(); }
            println!("{kind}: {:.2} % of one core at {} steps a second", (used() - from) / 750.0 * (1000 / PACE) as f64 * 100.0, 1000 / PACE);
            crate::config::set_for_test("wall_sound", "off");
            build(s);
        }
    }
}
