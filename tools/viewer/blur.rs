//! What is hidden in a clip, and how. The preview and the saved copy use the same code.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Blur, Pixels, Black }
pub const HOWS: [(How, &str); 3] = [(How::Blur, "Blur"), (How::Pixels, "Pixels"), (How::Black, "Black")];

/// Times are seconds. `to` is infinite for the end of the clip: the length in a file is often a little shorter than its last picture.
#[derive(Clone, PartialEq, Debug)]
pub struct Area {
    pub how: How, /** 0 to 1 */ pub strong: f32, pub round: bool, pub from: f64, pub to: f64,
    /** Remembers a place for each moment and glides between them */ pub follows: bool, /** Moment and place, in relative units */ pub keys: Vec<(f64, [f32; 4])>,
}
pub const ALL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
impl Area {
    pub fn new(at: [f32; 4]) -> Area { Area { how: How::Blur, strong: 0.5, round: false, from: 0.0, to: f64::INFINITY, follows: false, keys: vec![(0.0, at)] } }
    pub fn at(&self, t: f64) -> [f32; 4] {
        let n = self.keys.partition_point(|k| k.0 <= t);
        if n == 0 { return self.keys[0].1; }
        let (a, Some(b)) = (self.keys[n - 1], self.keys.get(n)) else { return self.keys[n - 1].1 };
        let p = ((t - a.0) / (b.0 - a.0)) as f32;
        std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * p)
    }
    /// Is there in the picture that is seen from `t` for `long`
    pub fn seen(&self, t: f64, long: f64) -> bool { t <= self.to && (t >= self.from || t + long > self.from) }
    /// `since`: when it was held already. What was remembered from then to `t` is replaced.
    pub fn place(&mut self, since: f64, t: f64, r: [f32; 4]) {
        if !self.follows { self.keys = vec![(t, r)]; return; }
        const NEAR: f64 = 0.002;
        let (since, held) = (since.min(t), self.at(since));
        self.keys.retain(|k| k.0 < since - NEAR || k.0 > t + NEAR);
        let n = self.keys.partition_point(|k| k.0 < t);
        self.keys.insert(n, (t, r));
        if t > since + NEAR { self.keys.insert(n, (since, held)); }
    }
    pub fn follow(&mut self, on: bool, t: f64) { self.keys = vec![(t, self.at(t))]; self.follows = on; }
    /// Side of a square that becomes one colour, in a picture whose shorter side is `least`. The weakest still takes letters away: 32 points in Full HD, a blur of 12 that is spread twice. Even, because a clip has one colour for two points.
    fn cell(&self, least: usize) -> usize { let part = 0.03 + 0.072 * self.strong; ((least as f32 * if self.how == How::Blur { part / 2.5 } else { part }) as usize).max(2) & !1 }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Plan { pub areas: Vec<Area>, pub from: f64, /** Infinite: the end */ pub to: f64, pub mute: bool }
impl Plan { pub fn new() -> Plan { Plan { areas: vec![], from: 0.0, to: f64::INFINITY, mute: false } } }

/// `data`: 4 bytes per point, without gaps. `t`: moment of the picture, which is seen for `long`.
pub fn hide(data: &mut [u8], (w, h): (usize, usize), l: &[Area], t: f64, long: f64) {
    for a in l.iter().filter(|a| a.seen(t, long)) { cover(data, w * 4, (w, h), a, a.at(t), a.cell(w.min(h)), [0, 0, 0, 255]); }
}
/// The same in NV12: a byte per point, then two for each square of four. `turned`: quarter turns to the right that a player gives the picture.
pub fn hide_nv12(data: &mut [u8], (w, h): (usize, usize), l: &[Area], t: f64, long: f64, turned: u32) {
    let (light, colour) = data.split_at_mut(w * h);
    for a in l.iter().filter(|a| a.seen(t, long)) {
        let r = a.at(t);
        let r = match turned % 4 { 1 => [r[1], 1.0 - r[2], r[3], 1.0 - r[0]], 2 => [1.0 - r[2], 1.0 - r[3], 1.0 - r[0], 1.0 - r[1]], 3 => [1.0 - r[3], r[0], 1.0 - r[1], r[2]], _ => r };
        let half = (a.cell(w.min(h)) / 2).max(1);
        cover(light, w, (w, h), a, r, half * 2, [16]);
        cover(colour, w, (w / 2, h / 2), a, r, half, [128, 128]);
    }
}

/// `line`: bytes from one line to the next. `N`: bytes of a point.
fn cover<const N: usize>(data: &mut [u8], line: usize, (w, h): (usize, usize), a: &Area, r: [f32; 4], cell: usize, black: [u8; N]) {
    // Outwards, so that nothing at an edge stays free
    let (x0, y0) = (((r[0] * w as f32).floor().max(0.0) as usize).min(w), ((r[1] * h as f32).floor().max(0.0) as usize).min(h));
    let (x1, y1) = (((r[2] * w as f32).ceil().max(0.0) as usize).min(w), ((r[3] * h as f32).ceil().max(0.0) as usize).min(h));
    if x0 >= x1 || y0 >= y1 { return; }
    let (mx, my, rx, ry) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0, (x1 - x0) as f32 / 2.0, (y1 - y0) as f32 / 2.0);
    let span = |y: usize| if a.round { let d = (1.0 - ((y as f32 + 0.5 - my) / ry).powi(2)).max(0.0).sqrt() * rx; (((mx - d).floor() as usize).max(x0), ((mx + d).ceil() as usize).min(x1)) } else { (x0, x1) };
    if a.how == How::Black { let row = black.repeat(x1 - x0); for y in y0..y1 { let (l, r) = span(y); data[y * line + l * N..y * line + r * N].copy_from_slice(&row[(l - x0) * N..(r - x0) * N]); } return; }
    // The average of each square. A blur also needs the squares around it.
    let more = if a.how == How::Blur { 4 } else { 0 };
    let (gx, gy) = ((x0 / cell).saturating_sub(more), (y0 / cell).saturating_sub(more));
    let (gw, gh) = ((x1.div_ceil(cell) + more).min(w.div_ceil(cell)) - gx, (y1.div_ceil(cell) + more).min(h.div_ceil(cell)) - gy);
    let mut grid = vec![0f32; gw * gh * N];
    let mut sums = vec![[0u32; N]; gw];
    for (n, out) in grid.chunks_exact_mut(gw * N).enumerate() {
        let (top, end) = ((gy + n) * cell, ((gy + n + 1) * cell).min(h));
        sums.fill([0; N]);
        for y in top..end {
            let row = &data[y * line + gx * cell * N..y * line + ((gx + gw) * cell).min(w) * N];
            for (s, square) in sums.iter_mut().zip(row.chunks(cell * N)) { for p in square.chunks_exact(N) { for i in 0..N { s[i] += p[i] as u32; } } }
        }
        for (x, s) in sums.iter().enumerate() { let many = ((end - top) * (((gx + x + 1) * cell).min(w) - (gx + x) * cell)) as f32; for i in 0..N { out[x * N + i] = s[i] as f32 / many; } }
    }
    if a.how == How::Pixels {
        let mut row = vec![0u8; (x1 - x0) * N];
        for y in y0..y1 {
            // The lines of a square are the same
            if y == y0 || y % cell == 0 { let from = &grid[(y / cell - gy) * gw * N..]; for (x, o) in (x0..x1).zip(row.chunks_exact_mut(N)) { let g = (x / cell - gx) * N; for i in 0..N { o[i] = (from[g + i] + 0.5) as u8; } } }
            let (l, r) = span(y);
            data[y * line + l * N..y * line + r * N].copy_from_slice(&row[(l - x0) * N..(r - x0) * N]);
        }
        return;
    }
    for _ in 0..2 { soften(&mut grid, gw, gh, N, N, gw * N); soften(&mut grid, gh, gw, N, gw * N, N); }
    // Back to full size, between the middles of the squares
    let between = |v: usize, from: usize, n: usize| { let p = ((v as f32 + 0.5) / cell as f32 - 0.5 - from as f32).clamp(0.0, (n - 1) as f32); let i = (p as usize).min(n.saturating_sub(2)); (i, p - i as f32) };
    let across: Vec<(usize, f32)> = (x0..x1).map(|x| { let (i, p) = between(x, gx, gw); (i * N, p) }).collect();
    let mut row = vec![0f32; (gw + 1) * N];
    for y in y0..y1 {
        let (n, p) = between(y, gy, gh);
        let (up, down) = (&grid[n * gw * N..][..gw * N], &grid[(n + 1).min(gh - 1) * gw * N..][..gw * N]);
        for ((o, a), b) in row.iter_mut().zip(up).zip(down) { *o = a + (b - a) * p + 0.5; }
        let (l, r) = span(y);
        for (o, &(g, p)) in data[y * line + l * N..y * line + r * N].chunks_exact_mut(N).zip(&across[l - x0..]) { let s = &row[g..g + 2 * N]; for i in 0..N { o[i] = (s[i] + (s[i + N] - s[i]) * p) as u8; } }
    }
}
/// Each value becomes the average of five. `n` values with `step` between them, in `lines` lines with `next` between them.
fn soften(g: &mut [f32], n: usize, lines: usize, many: usize, step: usize, next: usize) {
    let mut old = vec![0f32; n];
    for l in 0..lines { for k in 0..many {
        let at = l * next + k;
        for (i, o) in old.iter_mut().enumerate() { *o = g[at + i * step]; }
        let v = |i: isize| old[i.clamp(0, n as isize - 1) as usize];
        for i in 0..n { let m = i as isize; g[at + i * step] = (v(m - 2) + v(m - 1) + v(m) + v(m + 1) + v(m + 2)) / 5.0; }
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Black and white squares of 4 points
    fn board(w: usize, h: usize, n: usize) -> Vec<u8> { (0..w * h * n).map(|i| { let (x, y) = (i / n % w, i / n / w); if (x / 4 + y / 4) % 2 == 0 { 235 } else { 16 } }).collect() }
    fn range(d: &[u8], w: usize, n: usize, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> (u8, u8) { let l = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * n)).map(|i| d[i]); (l.clone().min().unwrap(), l.max().unwrap()) }
    #[test]
    fn hides_the_area_and_nothing_else() {
        let (w, h) = (320, 200);
        let was = board(w, h, 4);
        for how in [How::Blur, How::Pixels, How::Black] { for round in [false, true] {
            let mut d = was.clone();
            hide(&mut d, (w, h), &[Area { how, round, strong: 0.7, ..Area::new([0.25, 0.25, 0.75, 0.75]) }], 1.0, 0.03);
            let (lo, hi) = range(&d, w, 4, (130, 75, 190, 125));
            assert!(hi - lo < 40, "{how:?} {round}: {lo} to {hi}");
            let same = |x: usize, y: usize| d[(y * w + x) * 4..][..4] == was[(y * w + x) * 4..][..4];
            for y in 0..h { for x in 0..w { if !(80..240).contains(&x) || !(50..150).contains(&y) { assert!(same(x, y), "{how:?} {round}: {x}, {y}"); } } }
            assert_eq!((80..90).all(|x| same(x, 52)), round, "corners of a round one stay");
        } }
    }
    /// Letters as high as those of a chat, at the weakest: nothing of their shape is left
    #[test]
    fn the_weakest_still_hides_letters() {
        let (w, h) = (1920, 1080);
        let mut d: Vec<u8> = (0..w * h * 4).map(|i| { let (x, y) = (i / 4 % w, i / 4 / w); if (x / 3 + y / 5) % 2 == 0 && y % 32 < 24 { 235 } else { 16 } }).collect();
        for how in [How::Blur, How::Pixels] {
            let mut one = d.clone();
            hide(&mut one, (w, h), &[Area { how, strong: 0.0, ..Area::new([0.25, 0.25, 0.75, 0.75]) }], 0.0, 0.0);
            let row: Vec<u8> = (600..1300).map(|x| one[(540 * w + x) * 4]).collect();
            assert!(row.windows(2).all(|p| p[0].abs_diff(p[1]) < 12), "{how:?}");
        }
        hide(&mut d, (w, h), &[Area { how: How::Black, ..Area::new([0.25, 0.25, 0.75, 0.75]) }], 0.0, 0.0);
        assert_eq!(range(&d, w, 4, (480, 270, 1440, 810)), (0, 0));
    }
    #[test]
    fn edges_sizes_and_strengths() {
        for (w, h) in [(2, 2), (4, 2), (2, 90), (64, 36), (1920, 1080)] { for how in [How::Blur, How::Pixels, How::Black] { for strong in [0.0, 1.0] { for r in [ALL, [0.0, 0.0, 0.01, 0.01], [0.99, 0.99, 1.0, 1.0], [-0.5, -0.5, 1.5, 1.5], [0.5, 0.5, 0.5, 0.5]] {
            let a = [Area { how, strong, ..Area::new(r) }];
            hide(&mut vec![200; w * h * 4], (w, h), &a, 0.0, 0.0);
            for turned in 0..4 { let mut d = vec![90; w * h * 3 / 2]; hide_nv12(&mut d, (w, h), &a, 0.0, 0.04, turned); if how != How::Black { assert!(d.iter().all(|v| *v == 90), "an even picture stays even: {w} x {h} {how:?} {strong} {r:?}"); } }
        } } } }
    }
    #[test]
    fn preview_and_copy_agree() {
        let (w, h) = (640, 360);
        for how in [How::Blur, How::Pixels] {
            let a = [Area { how, ..Area::new([0.1, 0.2, 0.6, 0.9]) }];
            let ramp = |n: usize| -> Vec<u8> { (0..w * h * n).map(|i| ((i / n % w) * 255 / w) as u8 ^ if (i / n / w / 20).is_multiple_of(2) { 0 } else { 60 }).collect() };
            let (mut one, mut two) = (ramp(4), ramp(1));
            two.extend(vec![128; w * h / 2]);
            hide(&mut one, (w, h), &a, 0.0, 0.0);
            hide_nv12(&mut two, (w, h), &a, 0.0, 0.04, 0);
            assert!((0..w * h).all(|i| one[i * 4].abs_diff(two[i]) <= 3), "{how:?}");
        }
    }
    #[test]
    fn a_turned_picture_is_hidden_in_the_right_place() {
        let (w, h) = (160, 90);
        // Upper left quarter of what is seen, as it lies in the file
        for (turned, (x, y)) in [(0, (10, 10)), (1, (10, 80)), (2, (150, 80)), (3, (150, 10))] {
            let mut d = vec![200; w * h * 3 / 2];
            hide_nv12(&mut d, (w, h), &[Area { how: How::Black, ..Area::new([0.0, 0.0, 0.5, 0.5]) }], 0.0, 0.04, turned);
            assert_eq!(d[y * w + x], 16, "{turned}");
            assert_eq!(d[..w * h].iter().filter(|v| **v == 16).count(), w * h / 4);
        }
    }
    #[test]
    fn follows_and_keeps_its_time() {
        let (a, b) = ([0.0, 0.0, 0.2, 0.2], [0.8, 0.4, 1.0, 0.6]);
        let mut m = Area::new(a);
        m.place(3.0, 3.0, b);
        assert_eq!((m.at(0.0), m.at(9.0), m.keys.len()), (b, b, 1), "one place for the whole clip");
        m.place(3.0, 3.0, a); m.follow(true, 2.0); m.place(4.0, 4.0, b);
        assert_eq!((m.at(0.0), m.at(2.0), m.at(4.0), m.at(9.0)), (a, a, b, b));
        assert!((m.at(3.0)[0] - 0.4).abs() < 1e-5, "{:?}", m.at(3.0));
        m.place(3.0, 3.0, a); m.place(4.0, 4.0, a);
        assert_eq!(m.keys.iter().map(|k| k.0).collect::<Vec<_>>(), [2.0, 3.0, 4.0], "the same moment is replaced");
        for t in [2.5, 3.5, 4.5] { m.place(t - 1.0, t, b); }
        assert_eq!(m.keys, [(1.5, a), (2.5, b), (3.5, b), (4.5, b)], "drawn anew while it plays");
        m.follow(false, 0.0);
        assert!(!m.follows && m.keys.len() == 1);
        (m.from, m.to) = (1.0, 2.0);
        assert_eq!([0.9, 0.97, 1.5, 2.0, 2.1].map(|t| m.seen(t, 0.04)), [false, true, true, true, false], "a picture that lasts into it counts");
        assert!(Area::new(ALL).seen(1e9, 0.0) && Area::new(ALL).seen(0.0, 0.0), "some pictures have no length");
    }
    #[test]
    #[ignore = "measures"]
    fn how_long_it_takes() {
        for (w, h) in [(1280, 720), (1920, 1080), (3840, 2160)] { for how in [How::Blur, How::Pixels, How::Black] {
            let mut d = board(w, h * 3 / 2, 1);
            let t = std::time::Instant::now();
            for _ in 0..20 { hide_nv12(&mut d, (w, h), &[Area { how, ..Area::new(ALL) }], 0.0, 0.0, 0); }
            println!("{w} x {h} {how:?}: {:.1} ms", t.elapsed().as_secs_f64() * 50.0);
        } }
    }
}
