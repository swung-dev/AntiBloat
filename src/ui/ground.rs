//! What bar, dock, panels and menus stand on: a colour, the wallpaper seen through frosted glass, or paper. The glass is one small picture for each screen, made when the wallpaper changes, so it costs nothing while it stands still. It shows the wallpaper and not the windows behind.
use super::{Theme, draw::{Canvas, Color, Image, Rect}};
use crate::{config::cfg, sys::media::Pixels};
use std::{cell::RefCell, rc::Rc};
use windows::Win32::Foundation::{POINT, RECT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Material { Solid, Frost, Clear, Paper }
pub fn material() -> Material { match cfg().get("material") { "frost" => Material::Frost, "clear" => Material::Clear, "paper" => Material::Paper, _ => Material::Solid } }

/// The wallpaper of one screen, small and blurred.
pub struct Pane { pub screen: RECT, pub image: Rc<Image> }
thread_local! {
    static PANES: RefCell<Vec<Pane>> = const { RefCell::new(vec![]) };
    static GRAIN: RefCell<Option<Rc<Image>>> = const { RefCell::new(None) };
}
/// New pictures for all screens. None: glass becomes a colour again.
pub fn take(l: Vec<(RECT, Pixels)>) { PANES.with(|p| *p.borrow_mut() = l.into_iter().map(|(screen, p)| Pane { screen, image: Rc::new(Image::new(p.w, p.h, p.data)) }).collect()); }
/// The glass at a point of the screen.
fn pane(at: POINT) -> Option<(RECT, Rc<Image>)> { PANES.with(|p| { let p = p.borrow(); p.iter().find(|p| at.x >= p.screen.left && at.x < p.screen.right && at.y >= p.screen.top && at.y < p.screen.bottom).or(p.first()).map(|p| (p.screen, p.image.clone())) }) }

/// How a shape is filled.
pub enum Ground { Flat(Color), /** The glass, where its picture lies in the units of the canvas, and the colour over it. */ Glass(Rc<Image>, Rect, Color), Nothing }
/// For a surface that stands at this place of the screen. `may`: whether it may be clear.
pub fn of(t: &Theme, c: &Canvas, back: Color, may: bool) -> Ground {
    match material() {
        Material::Clear if may => Ground::Nothing,
        Material::Frost | Material::Clear => {
            let Some((s, i)) = c.at().and_then(pane) else { return Ground::Flat(back) };
            let (at, k) = (c.at().unwrap_or_default(), c.scale());
            let r = super::draw::rect((s.left - at.x) as f32 / k, (s.top - at.y) as f32 / k, (s.right - s.left) as f32 / k, (s.bottom - s.top) as f32 / k);
            // Enough colour over it that everything stays readable on any picture
            let veil = 0.62 + (cfg().num("solid") - 60.0) / 40.0 * 0.22;
            Ground::Glass(i, r, Color(t.back.0, veil))
        }
        _ => Ground::Flat(back),
    }
}
/// Fibres of paper, 128 pixels wide, the same again and again.
fn grain() -> Rc<Image> {
    GRAIN.with(|g| g.borrow_mut().get_or_insert_with(|| {
        let mut d = crate::ui::wall::Dust::new(9);
        Rc::new(Image::new(128, 128, (0..128 * 128).flat_map(|_| { let v = d.next(); let a = (v.abs() * 13.0) as u8; let c = if v > 0.0 { a } else { 0 }; [c, c, c, a] }).collect()))
    }).clone())
}
pub fn fibres(c: &Canvas, r: Rect, radius: f32) { c.tiled(&grain(), r, radius); }
impl Theme {
    /// A box to stand on. With paper it gets its fibres.
    pub fn ground(&self, c: &Canvas, r: Rect, radius: f32) { self.stand(c, r, radius, self.back.a(1.0 / self.back.1.max(0.01)), false); }
    /// The same for what can be clear or let something through: `back` is the colour it would have.
    pub fn stand(&self, c: &Canvas, r: Rect, radius: f32, back: Color, may: bool) {
        c.fill_with(r, radius, &of(self, c, back, may));
        if material() == Material::Paper { fibres(c, r, radius); }
    }
}
/// How bright the wallpaper is below a piece of the screen, 0 to 1.
pub fn bright_at(r: RECT) -> Option<f32> {
    let (s, i) = pane(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 })?;
    let (kx, ky) = (i.w as f32 / (s.right - s.left).max(1) as f32, i.h as f32 / (s.bottom - s.top).max(1) as f32);
    let (x0, x1) = ((((r.left - s.left) as f32 * kx) as u32).min(i.w - 1), (((r.right - s.left) as f32 * kx) as u32).clamp(1, i.w));
    let (y0, y1) = ((((r.top - s.top) as f32 * ky) as u32).min(i.h - 1), (((r.bottom - s.top) as f32 * ky) as u32).clamp(1, i.h));
    let (mut sum, mut n) = (0.0, 0.0f32);
    for y in y0..y1.max(y0 + 1) { for x in (x0..x1.max(x0 + 1)).step_by(4) { let p = ((y * i.w + x) * 4) as usize; sum += Color((i.data[p + 2] as u32) << 16 | (i.data[p + 1] as u32) << 8 | i.data[p] as u32, 1.0).bright(); n += 1.0; } }
    Some(sum / n.max(1.0))
}

/// A picture blurred three times by its neighbours, which looks as soft as real glass. `reach` in dots.
pub fn blur(p: &mut Pixels, reach: usize) {
    let (w, h) = (p.w as usize, p.h as usize);
    let mut other = vec![0u8; p.data.len()];
    let run = |from: &[u8], to: &mut [u8], n: usize, lines: usize, step: usize, next: usize| {
        for l in 0..lines {
            for k in 0..3 {
                let at = |i: isize| from[l * next + i.clamp(0, n as isize - 1) as usize * step + k] as u32;
                let r = reach.min(n) as isize;
                let mut sum: u32 = (-r..=r).map(at).sum();
                for i in 0..n as isize { to[l * next + i as usize * step + k] = (sum / (2 * r as u32 + 1)) as u8; sum = sum + at(i + r + 1) - at(i - r); }
            }
        }
    };
    for _ in 0..3 { run(&p.data, &mut other, w, h, 4, w * 4); run(&other, &mut p.data, h, w, w * 4, 4); }
    for d in p.data.chunks_exact_mut(4) { d[3] = 255; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_is_soft_and_keeps_its_light() {
        let (w, h) = (64u32, 40u32);
        let mut p = Pixels { w, h, data: (0..w * h).flat_map(|i| if i % w < 32 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect() };
        blur(&mut p, 4);
        let at = |x: u32| p.data[((20 * w + x) * 4) as usize];
        assert!(at(2) > 250 && at(61) < 5 && (90..165).contains(&at(32)), "{} {} {}", at(2), at(32), at(61));
        assert!((0..w - 1).all(|x| at(x) >= at(x + 1)), "no ripples");
        take(vec![(RECT { left: 0, top: 0, right: 640, bottom: 400 }, p)]);
        assert!(bright_at(RECT { left: 0, top: 0, right: 100, bottom: 40 }).unwrap() > 0.9 && bright_at(RECT { left: 560, top: 0, right: 640, bottom: 40 }).unwrap() < 0.1);
        assert!(bright_at(RECT { left: 5000, top: 5000, right: 5001, bottom: 5001 }).is_some());
        take(vec![]);
        assert!(bright_at(RECT::default()).is_none());
        for (w, h) in [(1, 1), (2, 9), (9, 2)] { blur(&mut Pixels { w, h, data: vec![7; (w * h * 4) as usize] }, 12); }
    }
}
