//! What the tools do with pixels: strokes, filling, colours that run into each other, shapes, and a piece that is moved.
use super::art::{Area, Mode, lines, over, sample};
use crate::ui::draw::*;

/// A line drawn by hand: how much each pixel got of it, 0 to 255
pub struct Stroke { w: usize, h: usize, pub cover: Vec<u8>, size: f32, hard: f32, /** Whole pixels without soft edges */ plain: bool, last: Option<(f32, f32)>, left: f32 }
impl Stroke {
    pub fn new(w: usize, h: usize, size: f32, hard: f32, plain: bool) -> Stroke { Stroke { w, h, cover: vec![0; w * h], size: size.max(1.0), hard, plain, last: None, left: 0.0 } }
    fn dab(&mut self, x: f32, y: f32) {
        if self.plain {
            let n = self.size.round().max(1.0) as i32;
            let (x0, y0) = ((x - (n - 1) as f32 / 2.0).round() as i32, (y - (n - 1) as f32 / 2.0).round() as i32);
            for py in y0.max(0)..(y0 + n).min(self.h as i32) { for px in x0.max(0)..(x0 + n).min(self.w as i32) { self.cover[py as usize * self.w + px as usize] = 255; } }
            return;
        }
        let r = self.size / 2.0;
        // From full to nothing between these two
        let (inner, outer) = ((r * self.hard).min(r - 0.5).max(0.0), r + 0.5);
        for py in ((y - outer).floor() as i32).max(0)..((y + outer).ceil() as i32).min(self.h as i32) {
            for px in ((x - outer).floor() as i32).max(0)..((x + outer).ceil() as i32).min(self.w as i32) {
                let d = (px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y);
                if d >= outer { continue; }
                let t = ((outer - d) / (outer - inner)).clamp(0.0, 1.0);
                let v = ((if self.hard > 0.95 { t } else { t * t * (3.0 - 2.0 * t) }) * 255.0) as u8;
                let c = &mut self.cover[py as usize * self.w + px as usize];
                *c = (*c).max(v);
            }
        }
    }
    /// On to a point of the picture. Gives the part that has changed.
    pub fn to(&mut self, p: (f32, f32)) -> Area {
        let from = self.last.unwrap_or(p);
        if self.last.is_none() { self.dab(if self.plain { p.0.floor() } else { p.0 }, if self.plain { p.1.floor() } else { p.1 }); }
        let (dx, dy) = (p.0 - from.0, p.1 - from.1);
        let long = dx.hypot(dy);
        // Dabs so close that one sees a line
        let step = if self.plain { 0.5 } else { (self.size * 0.12 * (0.4 + 0.6 * self.hard)).max(0.6) };
        let mut at = step - self.left;
        while at <= long { let (x, y) = (from.0 + dx * at / long, from.1 + dy * at / long); if self.plain { self.dab(x.floor(), y.floor()); } else { self.dab(x, y); } at += step; }
        self.left = long - (at - step);
        self.last = Some(p);
        Area::between(from, p).grow(self.size as i32 / 2 + 3)
    }
}
/// The colour with a part of its opacity
pub fn part(c: u32, k: u32) -> u32 { c & 0xFF_FFFF | ((c >> 24) * k / 255) << 24 }
pub fn erase(p: u32, k: u32) -> u32 { p & 0xFF_FFFF | ((p >> 24) * (255 - k) / 255) << 24 }

/// Largest difference of two pixels in one channel
fn apart(a: u32, b: u32) -> u32 { if a >> 24 == 0 && b >> 24 == 0 { return 0; } [24, 16, 8, 0].iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).max().unwrap_or(0) }
/// All pixels like the one at `x`, `y`. `joined`: only those that hang together with it.
pub fn alike(px: &[u32], w: usize, h: usize, (x, y): (usize, usize), tolerance: u32, joined: bool) -> Vec<u8> {
    let want = px[y * w + x];
    let fits = |v: u32| apart(v, want) <= tolerance;
    let mut m = vec![0u8; w * h];
    if !joined { lines(&mut m, w, |y, l| for (x, o) in l.iter_mut().enumerate() { if fits(px[y * w + x]) { *o = 255; } }); return m; }
    let mut todo = vec![(x, y)];
    while let Some((x, y)) = todo.pop() {
        let row = y * w;
        if m[row + x] != 0 || !fits(px[row + x]) { continue; }
        let (mut a, mut b) = (x, x);
        while a > 0 && m[row + a - 1] == 0 && fits(px[row + a - 1]) { a -= 1; }
        while b + 1 < w && m[row + b + 1] == 0 && fits(px[row + b + 1]) { b += 1; }
        m[row + a..=row + b].fill(255);
        for ny in [y.wrapping_sub(1), y + 1] { if ny >= h { continue; } let mut inside = false; for i in a..=b { let ok = m[ny * w + i] == 0 && fits(px[ny * w + i]); if ok && !inside { todo.push((i, ny)); } inside = ok; } }
    }
    m
}
/// 0 straight, 1 both ways, 2 round, 3 square, 4 around
pub fn run(kind: u32, a: (f32, f32), b: (f32, f32), x: usize, y: usize) -> f32 {
    let (x, y, dx, dy) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1, b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).max(0.01);
    let (along, beside) = ((x * dx + y * dy) / l, (y * dx - x * dy) / l);
    match kind { 0 => along, 1 => along.abs(), 2 => ((x * x + y * y) / l).sqrt(), 3 => along.abs().max(beside.abs()), _ => (beside.atan2(along) / std::f32::consts::TAU).rem_euclid(1.0) }.clamp(0.0, 1.0)
}

/// Draws with Direct2D into a part of a picture. Colours come out as they are in `art`.
pub fn drawn(s: &mut Surface, r: Area, f: impl FnOnce(&Canvas)) -> Vec<u32> {
    s.size(r.w, r.h);
    s.draw(1.0, |c| c.moved(-r.x as f32, -r.y as f32, || f(c)));
    s.dots().iter().map(|v| loosen(*v)).collect()
}
/// Colours multiplied with their opacity, back to those without
pub fn loosen(v: u32) -> u32 { match v >> 24 { 0 => 0, 255 => v, a => { let c = |s: u32| ((v >> s & 255) * 255 + a / 2) / a; a << 24 | c(16).min(255) << 16 | c(8).min(255) << 8 | c(0).min(255) } } }
pub fn bound(v: u32) -> u32 { match v >> 24 { 0 => 0, 255 => v, a => { let c = |s: u32| ((v >> s & 255) * a + 127) / 255; a << 24 | c(16) << 16 | c(8) << 8 | c(0) } } }

/// A piece that was taken out or pasted, and where it is
#[derive(Clone)]
pub struct Float { pub px: Vec<u32>, pub w: usize, pub h: usize, /** Middle */ pub at: (f32, f32), /** Size in the picture, negative when it is turned over */ pub size: (f32, f32), /** Radians */ pub turn: f32 }
impl Float {
    pub fn new(px: Vec<u32>, w: usize, h: usize, x: f32, y: f32) -> Float { Float { px, w, h, at: (x + w as f32 / 2.0, y + h as f32 / 2.0), size: (w as f32, h as f32), turn: 0.0 } }
    /// From the piece (-1 to 1 in both directions) to the picture
    pub fn out(&self, (u, v): (f32, f32)) -> (f32, f32) { let (s, c) = self.turn.sin_cos(); let (x, y) = (u * self.size.0 / 2.0, v * self.size.1 / 2.0); (self.at.0 + x * c - y * s, self.at.1 + x * s + y * c) }
    pub fn inside(&self, (x, y): (f32, f32)) -> (f32, f32) { let (s, c) = self.turn.sin_cos(); let (dx, dy) = (x - self.at.0, y - self.at.1); let near = |v: f32| if v.abs() < 0.5 { 0.5f32.copysign(v) } else { v }; ((dx * c + dy * s) / near(self.size.0) * 2.0, (dy * c - dx * s) / near(self.size.1) * 2.0) }
    pub fn area(&self) -> Area { let l = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|p| self.out(p)); let f = |g: fn(f32, f32) -> f32, k: usize| l.iter().map(|p| if k == 0 { p.0 } else { p.1 }).reduce(g).unwrap_or(0.0); Area::between((f(f32::min, 0), f(f32::min, 1)), (f(f32::max, 0), f(f32::max, 1))).grow(1) }
    /// Where it was put without a change of size, pixels stay exactly as they are
    fn still(&self) -> Option<(i32, i32)> { (self.turn == 0.0 && self.size == (self.w as f32, self.h as f32)).then(|| ((self.at.0 - self.size.0 / 2.0).round() as i32, (self.at.1 - self.size.1 / 2.0).round() as i32)) }
    /// Ready to be asked for its pixels. Much smaller ones are made smaller first, or they would flicker.
    pub fn ready(&self) -> Ready<'_> {
        let (kx, ky) = (self.w as f32 / self.size.0.abs().max(1.0), self.h as f32 / self.size.1.abs().max(1.0));
        let less = (kx > 1.5 || ky > 1.5).then(|| { let (w, h) = (((self.w as f32 / kx.max(1.0)) as usize).max(1), ((self.h as f32 / ky.max(1.0)) as usize).max(1)); (super::art::scaled(&self.px, self.w, self.h, w, h, true), w, h) });
        Ready { f: self, less, still: self.still() }
    }
}
pub struct Ready<'a> { f: &'a Float, less: Option<(Vec<u32>, usize, usize)>, still: Option<(i32, i32)> }
impl Ready<'_> {
    pub fn on(&self, below: u32, x: usize, y: usize) -> u32 { over(below, self.pixel(x, y), 256, Mode::Normal) }
    pub fn pixel(&self, x: usize, y: usize) -> u32 {
        let f = self.f;
        if let Some((l, t)) = self.still { let (x, y) = (x as i32 - l, y as i32 - t); return if x < 0 || y < 0 || x >= f.w as i32 || y >= f.h as i32 { 0 } else { f.px[y as usize * f.w + x as usize] }; }
        let (u, v) = f.inside((x as f32 + 0.5, y as f32 + 0.5));
        if u.abs() > 1.1 || v.abs() > 1.1 { return 0; }
        let (px, w, h) = self.less.as_ref().map_or((&f.px, f.w, f.h), |l| (&l.0, l.1, l.2));
        sample(px, w, h, (u + 1.0) / 2.0 * w as f32, (v + 1.0) / 2.0 * h as f32)
    }
}

/// The picture on the screen: `r` in pixels of the window, `mid` what lies in its middle, `z` pixels of the window for one of the picture
pub fn show(out: &mut [u32], wide: usize, r: Area, art: &super::art::Art, mid: (f32, f32), z: f32, dark: bool, ground: u32) {
    let (w, h, px) = (art.w, art.h, &art.all);
    let (left, top) = (mid.0 - r.w as f32 / 2.0 / z, mid.1 - r.h as f32 / 2.0 / z);
    let squares = if dark { [0xFF2A2A2A, 0xFF383838] } else { [0xFFFFFFFF, 0xFFE4E4E4] };
    // How many pixels fall on one, in each direction
    let n = ((1.0 / z).ceil() as usize).clamp(1, 4);
    let mask = art.mask.as_deref();
    let y0 = r.y.max(0) as usize;
    let y1 = ((r.y + r.h).max(0) as usize).min(out.len() / wide.max(1));
    if y0 >= y1 || r.w <= 0 { return; }
    lines(&mut out[y0 * wide..y1 * wide], wide, |k, l| {
        let sy = (y0 + k) as i32 - r.y;
        let fy = top + (sy as f32 + 0.5) / z;
        let l = &mut l[r.x as usize..(r.x + r.w) as usize];
        if fy < 0.0 || fy >= h as f32 { return l.fill(ground); }
        for (sx, o) in l.iter_mut().enumerate() {
            let fx = left + (sx as f32 + 0.5) / z;
            if fx < 0.0 || fx >= w as f32 { *o = ground; continue; }
            let v = if n == 1 { px[fy as usize * w + fx as usize] } else {
                let (mut c, mut a) = ([0u32; 3], 0);
                for j in 0..n { let y = ((fy + ((j as f32 + 0.5) / n as f32 - 0.5) / z).max(0.0) as usize).min(h - 1); for i in 0..n { let x = ((fx + ((i as f32 + 0.5) / n as f32 - 0.5) / z).max(0.0) as usize).min(w - 1); let v = px[y * w + x]; let k = v >> 24; for (q, s) in [16, 8, 0].into_iter().enumerate() { c[q] += (v >> s & 255) * k; } a += k; } }
                if a == 0 { 0 } else { (a / (n * n) as u32) << 24 | (c[0] / a) << 16 | (c[1] / a) << 8 | (c[2] / a) }
            };
            *o = if v >> 24 == 255 { v } else { over(squares[(sx / 8 + sy as usize / 8) % 2], v, 256, Mode::Normal) };
            // Edge of what is selected, without a movement that would cost all the time
            if let Some(m) = mask {
                let on = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32 && m[y as usize * w + x as usize] > 127;
                let here = on(fx, fy);
                if here != on(fx + 1.0 / z, fy) || here != on(fx, fy + 1.0 / z) || here && (fx < 1.0 / z || fy < 1.0 / z) { *o = if ((sx + sy as usize) / 4).is_multiple_of(2) { 0xFFFFFFFF } else { 0xFF000000 }; }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strokes_are_even() {
        let mut s = Stroke::new(100, 40, 10.0, 1.0, false);
        let mut r = s.to((10.0, 20.0));
        for x in [23.0, 24.0, 61.0, 90.0] { r = r.or(s.to((x, 20.0))); }
        assert!(r.x <= 5 && r.x + r.w >= 95);
        assert!((12..88).all(|x| s.cover[20 * 100 + x] == 255 && s.cover[17 * 100 + x] == 255 && s.cover[13 * 100 + x] == 0), "no gaps and no bumps");
        let mut p = Stroke::new(9, 9, 1.0, 1.0, true);
        p.to((1.5, 1.5));
        p.to((6.5, 6.5));
        assert!((1..7).all(|n| p.cover[n * 9 + n] == 255) && p.cover[1] == 0);
        // Out of the picture nothing happens
        s.to((-500.0, 900.0));
        assert_eq!((part(0xFF102030, 128), erase(0xFF102030, 255), erase(0x80102030, 0)), (0x80102030, 0x00102030, 0x80102030));
    }
    #[test]
    fn fills_what_hangs_together() {
        // A wall in the middle, open at the lower end
        let (w, h) = (9, 6);
        let px: Vec<u32> = (0..w * h).map(|n| if n % w == 4 && n / w < 5 { 0xFF000000 } else { 0xFFFFFFF0 }).collect();
        assert_eq!(alike(&px, w, h, (0, 0), 0, true).iter().filter(|v| **v > 0).count(), w * h - 5);
        let mut px2 = px.clone();
        px2[5 * w + 4] = 0xFF000000;
        assert_eq!((alike(&px2, w, h, (0, 0), 0, true).iter().filter(|v| **v > 0).count(), alike(&px2, w, h, (0, 0), 0, false).iter().filter(|v| **v > 0).count(), alike(&px2, w, h, (0, 0), 255, true).iter().filter(|v| **v > 0).count()), (24, 48, 54));
        assert_eq!((run(0, (0.0, 0.0), (10.0, 0.0), 4, 7), run(2, (0.5, 0.5), (10.5, 0.5), 0, 5), run(0, (3.0, 3.0), (3.0, 3.0), 3, 3).is_finite()), (0.45, 0.5, true));
    }
    #[test]
    fn a_piece_moves_and_turns() {
        let f = Float::new(vec![0xFFFF0000; 12], 4, 3, 10.0, 5.0);
        assert_eq!((f.area(), f.out((-1.0, -1.0)), f.inside((14.0, 8.0))), (Area::new(9, 4, 6, 5), (10.0, 5.0), (1.0, 1.0)));
        assert_eq!((f.ready().pixel(10, 5), f.ready().pixel(9, 5), f.ready().pixel(13, 7)), (0xFFFF0000, 0, 0xFFFF0000));
        let g = Float { size: (40.0, 30.0), turn: std::f32::consts::FRAC_PI_2, ..f.clone() };
        let r = g.ready();
        let many = (0..40).flat_map(|y| (0..60).map(move |x| (x, y))).filter(|(x, y)| r.pixel(*x, *y) >> 24 > 127).count();
        assert!((g.at, many > 650) == ((12.0, 6.5), true), "{many}");
        for v in [0u32, 0xFF123456, 0x80402010, 0x01FFFFFF] { let w = loosen(bound(v)); assert!(v >> 24 == w >> 24 && (v >> 24 < 100 || (0..3).all(|i| (v >> (8 * i) & 255).abs_diff(w >> (8 * i) & 255) <= 1))); }
        let mut out = vec![7; 20 * 10];
        show(&mut out, 20, Area::new(5, 0, 10, 10), &super::super::art::Art::new(2, 2, vec![0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0]), (1.0, 1.0), 3.0, true, 1);
        assert_eq!((out[4], out[5], out[3 * 20 + 8], out[3 * 20 + 11], out[6 * 20 + 8]), (7, 1, 0xFFFF0000, 0xFF00FF00, 0xFF0000FF));
    }
}
