//! Small always-on-top overlay: CPU, GPU, memory, temperature.
use super::{bar::percent, menu::{self, item, line}, sh, widgets::Spot};
use crate::{config::{self, cfg}, ui::{draw::*, sign, theme, win::{self, DONE, View}}};
use std::cell::Cell;
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });
struct Meter { me: HWND, scale: f32, surface: Surface, at: POINT, held: Option<(POINT, POINT)>, shown: String, heat: u32, looks: u32 }
pub fn build(main: win::Screen) {
    let h = HWND(OPEN.get() as _);
    if !cfg().on("meter") { if !h.is_invalid() { OPEN.set(0); win::close(h); } return; }
    if !h.is_invalid() { return win::post(h, super::RELOAD, 0, 0); }
    let mut s = win::floating("Hyper.Meter");
    s.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    let Ok((h, v)) = win::open(Meter { me: HWND::default(), scale: main.scale, surface: Surface::default(), at: POINT::default(), held: None, shown: String::new(), heat: 0, looks: 0 }, s) else { return };
    OPEN.set(h.0 as isize);
    let mut v = v.borrow_mut();
    v.me = h;
    v.paint();
    let p = cfg().spots.get("meter").copied().unwrap_or(Spot(0.985, 0.08));
    let a = main.all;
    v.at = POINT { x: (a.left + ((a.right - a.left) as f32 * p.0) as i32 - v.surface.w / 2).min(a.right - v.surface.w - 8), y: a.top + ((a.bottom - a.top) as f32 * p.1) as i32 };
    v.paint();
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
}
pub fn end() { let h = HWND(OPEN.replace(0) as _); if !h.is_invalid() { win::close(h); } }
pub fn tell() { let h = HWND(OPEN.get() as _); if !h.is_invalid() { win::post(h, super::REDRAW, 0, 0); } }
impl Meter {
    fn parts(&self) -> Vec<(&'static str, String, f32)> {
        let l = sh(|s| s.load);
        let mut p = vec![("CPU", percent(l.cpu), l.cpu)];
        if let Some(g) = l.gpu { p.push(("GPU", percent(g), g)); }
        p.push(("RAM", percent(l.ram), l.ram));
        if self.heat > 0 { p.push(("Heat", format!("{}\u{B0}", self.heat), (self.heat as f32 - 30.0) / 65.0)); }
        p
    }
    fn paint(&mut self) {
        let p = self.parts();
        let t = theme();
        let (w, h) = (p.len() as f32 * 62.0 + 10.0, 42.0);
        self.surface.size((w * self.scale) as i32, (h * self.scale) as i32);
        // Keep it on the screen when it gets wider
        if self.held.is_none() { let a = win::screen_at(POINT { x: self.at.x + 4, y: self.at.y + 4 }).all; self.at = POINT { x: self.at.x.min(a.right - self.surface.w - 4).max(a.left), y: self.at.y.min(a.bottom - self.surface.h - 4).max(a.top) }; }
        self.surface.draw(self.scale, |c| {
            let r = rect(0.5, 0.5, w - 1.0, h - 1.0);
            c.round(r, t.corner.min(11.0), t.back.a(0.86));
            c.edge(r, t.corner.min(11.0), t.strong.a(0.12), 1.0);
            for (n, (name, v, part)) in p.iter().enumerate() {
                let x = 10.0 + n as f32 * 62.0;
                c.text(name, rect(x, 5.0, 30.0, 14.0), text(10.0), t.ash, Align::Left);
                c.text(v, rect(x + 14.0, 3.0, 38.0, 18.0), medium(12.5), t.strong, Align::Right);
                c.round(rect(x, 27.0, 52.0, 3.0), 1.5, t.strong.a(0.16));
                c.round(rect(x, 27.0, (52.0 * part.clamp(0.0, 1.0)).max(3.0), 3.0), 1.5, if *part > 0.92 { t.bad } else { t.ring });
            }
        });
        self.surface.show(self.me, self.at.x, self.at.y, 1.0);
    }
}
impl View for Meter {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            super::RELOAD => { self.shown.clear(); self.paint(); }
            super::REDRAW => {
                // The temperature is expensive to read and changes slowly
                if self.looks.is_multiple_of(3) && !crate::DRY { self.heat = crate::sys::stats::heat(); }
                self.looks = self.looks.wrapping_add(1);
                let s = format!("{:?}", self.parts().iter().map(|p| &p.1).collect::<Vec<_>>());
                if s != self.shown { self.shown = s; self.paint(); }
            }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_LBUTTONDOWN => { self.held = Some((win::pointer(), self.at)); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE if w.0 & 1 == 0 => self.held = None,
            WM_MOUSEMOVE => if let Some((from, was)) = self.held { let p = win::pointer(); self.at = POINT { x: was.x + p.x - from.x, y: was.y + p.y - from.y }; self.surface.show(self.me, self.at.x, self.at.y, 1.0); },
            WM_LBUTTONUP => if let Some((_, was)) = self.held.take() {
                unsafe { let _ = ReleaseCapture(); }
                let r = RECT { left: self.at.x, top: self.at.y, right: self.at.x + self.surface.w, bottom: self.at.y + self.surface.h };
                if super::occupied(r, sh(|s| s.bars.clone())) { self.at = was; self.surface.show(self.me, was.x, was.y, 1.0); return DONE; }
                let a = win::screen_at(self.at).all;
                let s = Spot((self.at.x + self.surface.w / 2 - a.left) as f32 / (a.right - a.left) as f32, (self.at.y - a.top) as f32 / (a.bottom - a.top) as f32);
                config::change(|c| { c.spots.insert("meter".into(), s); });
            },
            WM_RBUTTONUP => menu::show(vec![item("\u{E9D9}", "Task Manager", || crate::sys::ourselves("--tasks")), line(), item(sign::CLOSE, "Close the meter", || { config::change(|c| c.set("meter", "off")); win::post(sh(|s| s.hub), super::RELOAD, 0, 0); })], win::pointer(), false),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_SIZEALL }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_and_goes() {
        crate::monkey::apart("meter");
        let s = crate::monkey::furnish(true, "dark");
        sh(|s| s.load = crate::sys::stats::Load { cpu: 0.42, ram: 0.6, gpu: Some(0.97), used: 1, total: 2 });
        build(s);
        assert_eq!(OPEN.get(), 0);
        config::set_for_test("meter", "on");
        build(s);
        let h = HWND(OPEN.get() as _);
        assert!(!h.is_invalid());
        let s = win::screens()[0];
        { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); let m = unsafe { &mut *(&mut *v as *mut dyn View as *mut Meter) }; m.heat = 71; m.paint(); m.surface.save("meter.bmp"); assert!(m.at.x + m.surface.w <= s.all.right && m.parts().len() == 4); }
        config::set_for_test("meter", "off");
        build(s);
        assert_eq!(OPEN.get(), 0);
    }
}
