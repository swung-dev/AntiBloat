//! Pictures for the desktop that are worked out and not shipped: hills, waves and so on, in any size and in the colours of the theme. The same number gives the same picture.
use crate::sys::media::Pixels;

/// What a picture is painted with: the sky from top to horizon, the light in it, and what lies in front.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Inks { pub high: u32, pub low: u32, pub glow: u32, pub land: u32 }

pub const KINDS: &[(&str, &str)] = &[("hills", "Hills"), ("waves", "Waves"), ("aurora", "Aurora"), ("rings", "Rings"), ("dots", "Dots"), ("folds", "Folded paper"), ("mist", "Mist")];
/// The light of the day: name, and how far the colours go towards the dark and towards a warm light.
pub const LIGHTS: [(&str, f32, f32); 4] = [("morning", 0.10, 0.22), ("day", 0.0, 0.0), ("evening", 0.24, 0.34), ("night", 0.55, 0.0)];
/// Which of them belongs to an hour.
pub fn light_at(hour: u32) -> usize { match hour { 5..=9 => 0, 10..=16 => 1, 17..=20 => 2, _ => 3 } }

type Rgb = [f32; 3];
fn rgb(c: u32) -> Rgb { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let t = t.clamp(0.0, 1.0); [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn soft(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// 0 to 1, by chance but always the same.
fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
/// One number after another by chance, -1 to 1.
pub struct Dust { n: i32, seed: u32 }
impl Dust { pub fn new(seed: u32) -> Dust { Dust { n: 0, seed } } pub fn next(&mut self) -> f32 { self.n += 1; chance(self.n, 1, self.seed) * 2.0 - 1.0 } }
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v, i, j) = (soft(x - i), soft(y - j), i as i32, j as i32);
    let a = chance(i, j, seed) + (chance(i + 1, j, seed) - chance(i, j, seed)) * u;
    let b = chance(i, j + 1, seed) + (chance(i + 1, j + 1, seed) - chance(i, j + 1, seed)) * u;
    a + (b - a) * v
}
/// Three of them on top of each other, each finer: -1 to 1.
fn rough(x: f32, seed: u32) -> f32 { (noise(x, 0.5, seed) * 4.0 + noise(x * 2.1, 7.5, seed) * 2.0 + noise(x * 4.3, 3.5, seed)) / 3.5 - 1.0 }

impl Inks {
    /// The same colours in another light of the day.
    pub fn lit(self, light: usize) -> Inks {
        let (_, dark, warm) = LIGHTS[light.min(3)];
        let turn = |c: u32, warmth: f32| { let c = mix(mix(rgb(c), [255.0, 150.0, 80.0], warm * warmth), [6.0, 8.0, 20.0], dark); (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32 };
        Inks { high: turn(self.high, 0.25), low: turn(self.low, 1.0), glow: turn(self.glow, 0.7), land: turn(self.land, 0.2) }
    }
}

/// Everything about one picture that does not change from dot to dot.
struct Plan { kind: usize, w: f32, h: f32, seed: u32, high: Rgb, low: Rgb, glow: Rgb, land: Rgb, sun: (f32, f32) }
impl Plan {
    /// Columns go through all dots of one below the other, so what belongs to a column is worked out once.
    fn ridges(&self, x: f32) -> [f32; 6] {
        let u = x / self.h;
        let mut r = [0.0; 6];
        for (n, r) in r.iter_mut().enumerate() {
            let k = n as f32;
            *r = match self.kind {
                0 => 0.56 + k * 0.082 + rough(u * (1.1 + k * 0.42) + k * 17.3, self.seed + n as u32) * (0.085 - k * 0.004),
                _ => 0.20 + k * 0.155 + ((u * 1.7 + k * 0.9 + self.seed as f32 * 0.37).sin() * 0.075 + (u * 3.1 - k * 1.7 + self.seed as f32).sin() * 0.030) * (1.0 + k * 0.12) + u * 0.05,
            };
        }
        r
    }
    fn dot(&self, x: f32, y: f32, r: &[f32; 6]) -> Rgb {
        let (u, v, one) = (x / self.h, y / self.h, 1.0 / self.h);
        let sky = |v: f32| mix(self.high, self.low, soft(v / 0.72));
        let sun = |reach: f32| (-((u - self.sun.0).powi(2) + (v - self.sun.1).powi(2)) / (reach * reach)).exp();
        match self.kind {
            0 => {
                let mut c = mix(sky(v), self.glow, sun(0.34) * 0.75);
                for (n, top) in r.iter().enumerate() {
                    let near = (n as f32 + 1.0) / 6.0;
                    // Far hills are nearly as light as the air before them
                    let hill = mix(mix(self.low, self.glow, 0.25 * sun(0.6)), self.land, 0.22 + near * 0.76);
                    let foot = mix(hill, self.low, (1.0 - near) * 0.35 * soft((v - top) / 0.22));
                    c = mix(c, foot, (v - top) / one + 0.5);
                }
                c
            }
            1 => {
                let mut c = mix(self.high, self.low, soft(v * 0.9 + u * 0.12));
                for (n, top) in r.iter().enumerate() {
                    let near = (n as f32 + 1.0) / 6.0;
                    let d = v - top;
                    let body = mix(mix(self.low, self.glow, 0.55 - 0.45 * near), self.land, near * 0.8);
                    // Each sheet has light on its edge and throws a shadow on the one behind
                    c = mix(c, self.land, 0.30 * (1.0 - soft(-d / 0.05)) * (d < 0.0) as i32 as f32);
                    c = mix(c, mix(body, self.glow, 0.5 * (-d.max(0.0) / 0.055).exp()), d / one + 0.5);
                }
                c
            }
            2 => {
                let mut c = mix(self.land, self.high, soft(v) * 0.6);
                for n in 0..3 {
                    let k = n as f32;
                    let line = 0.42 + k * 0.10 + (noise(u * (1.3 + k * 0.5) + k * 9.0, 0.3, self.seed + n) - 0.5) * 0.34;
                    let d = line - v;
                    let veil = if d > 0.0 { (-d / (0.20 + 0.08 * k)).exp() } else { (d / 0.028).exp() };
                    let folds = 0.55 + 0.45 * noise(u * 26.0 + noise(u * 5.0, v * 1.5, self.seed + 40) * 5.0, k, self.seed + 9 + n);
                    c = mix(c, if n == 1 { self.low } else { self.glow }, veil * folds * (0.62 - 0.12 * k));
                }
                let star = chance(x as i32 / 2, y as i32 / 2, self.seed + 77);
                if star > 0.9993 { mix(c, [255.0; 3], (star - 0.9993) * 900.0 * (1.0 - v)) } else { c }
            }
            3 => {
                let d = ((u - self.sun.0).powi(2) + (v - self.sun.1 - 0.35).powi(2)).sqrt() / 0.115;
                let (n, part) = (d.floor(), d.fract());
                let body = |n: f32| mix(mix(self.glow, self.low, n / 5.0), mix(self.high, self.land, 0.5), soft((n - 1.0) / 9.0));
                let c = mix(body(n), self.land, if n > 0.0 { 0.32 * (1.0 - soft(part / 0.42)) } else { 0.0 });
                mix(c, body(n + 1.0), (part - 1.0) * 0.115 / one + 1.0)
            }
            4 => {
                let base = mix(mix(self.high, self.land, 0.35), self.low, soft(v) * 0.35 + 0.35 * sun(0.8));
                let step = 0.034;
                let (i, j) = ((u / step).floor(), (v / step).floor());
                let (cx, cy) = ((i + 0.5) * step, (j + 0.5) * step);
                let swell = noise(cx * 2.2, cy * 2.2, self.seed);
                let size = step * (0.06 + 0.30 * soft(swell * 1.5 - 0.3));
                let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                mix(base, mix(self.low, self.glow, swell), ((size - d) / one + 0.5).clamp(0.0, 1.0) * 0.8)
            }
            5 => {
                let s = 0.26;
                // Leaning triangles, each with a shade of its own
                let (p, q) = (u / s + v / s * 0.5, v / s * 0.9);
                let (i, j) = (p.floor(), q.floor());
                let up = (p - i) + (q - j) > 1.0;
                let shade = chance(i as i32 * 2 + up as i32, j as i32, self.seed);
                let ramp = soft((u * 0.55 + v) / 1.6);
                let edge = ((p - i) + (q - j) - 1.0).abs().min(p - i).min(q - j).min(1.0 - (p - i)).min(1.0 - (q - j));
                let c = mix(mix(self.high, self.low, ramp), self.land, shade * 0.34);
                mix(mix(c, self.glow, (1.0 - shade) * 0.20 * sun(0.9)), self.glow, 0.05 * (1.0 - soft(edge / 0.03)))
            }
            _ => {
                let mut c = mix(self.high, self.land, 0.25);
                for (n, ink) in [self.low, self.glow, self.high, self.low].into_iter().enumerate() {
                    let at = |k: i32| chance(n as i32, k, self.seed);
                    let (cx, cy, reach) = (at(1) * self.w / self.h, at(2), 0.34 + at(3) * 0.34);
                    c = mix(c, ink, 0.72 * (-((u - cx).powi(2) + (v - cy).powi(2)) / (reach * reach)).exp());
                }
                c
            }
        }
    }
}

/// `kind`: a word of `KINDS`. Takes all cores for a moment: 4K is there in well under a second.
pub fn paint(kind: &str, w: u32, h: u32, seed: u32, i: Inks) -> Pixels {
    let kind = KINDS.iter().position(|k| k.0 == kind).unwrap_or(0);
    let (w, h) = (w.max(1), h.max(1));
    let wide = w as f32 / h as f32;
    let p = Plan { kind, w: w as f32, h: h as f32, seed, high: rgb(i.high), low: rgb(i.low), glow: rgb(i.glow), land: rgb(i.land), sun: (wide * (0.22 + 0.56 * chance(1, 2, seed)), 0.50 + 0.10 * chance(3, 4, seed)) };
    let ridges: Vec<[f32; 6]> = if kind < 2 { (0..w).map(|x| p.ridges(x as f32)).collect() } else { vec![[0.0; 6]; w as usize] };
    let mut data = vec![0u8; w as usize * h as usize * 4];
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = (h as usize).div_ceil(cores);
    std::thread::scope(|s| {
        for (n, part) in data.chunks_mut(rows * w as usize * 4).enumerate() {
            let (p, ridges) = (&p, &ridges);
            s.spawn(move || for (row, line) in part.chunks_mut(w as usize * 4).enumerate() {
                let y = n * rows + row;
                for (x, d) in line.chunks_exact_mut(4).enumerate() {
                    let c = p.dot(x as f32 + 0.5, y as f32 + 0.5, &ridges[x]);
                    // Without a little noise a soft sky would show steps
                    let grain = chance(x as i32, y as i32, 5) - chance(y as i32, x as i32, 6);
                    for k in 0..3 { d[2 - k] = (c[k] + grain * 0.8 + 0.5).clamp(0.0, 255.0) as u8; }
                    d[3] = 255;
                }
            });
        }
    });
    Pixels { w, h, data }
}

/// Colours that go well with each other, for examples in tests.
#[cfg(test)]
pub const EXAMPLES: [Inks; 6] = [
    Inks { high: 0x1B2340, low: 0xD98A6A, glow: 0xFFC98A, land: 0x120E1C }, Inks { high: 0x7FB4D8, low: 0xF3D9C2, glow: 0xFFF1D6, land: 0x23425A }, Inks { high: 0x0E2A3A, low: 0x2FA39A, glow: 0x9BE8C8, land: 0x050D14 },
    Inks { high: 0x3A2358, low: 0xE07A9A, glow: 0xFFC2B0, land: 0x160C24 }, Inks { high: 0x20304A, low: 0x7B8FB8, glow: 0xDDE6F6, land: 0x0B1220 }, Inks { high: 0x4A2A1C, low: 0xE0893A, glow: 0xFFD79A, land: 0x1A0D08 },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_kind_is_its_own_and_always_the_same() {
        let all: Vec<Vec<u8>> = KINDS.iter().map(|k| paint(k.0, 160, 90, 3, EXAMPLES[0]).data).collect();
        for (n, a) in all.iter().enumerate() {
            assert!(a.chunks_exact(4).all(|p| p[3] == 255));
            assert!(all[..n].iter().all(|b| a != b), "{} looks like another one", KINDS[n].0);
            assert_eq!(*a, paint(KINDS[n].0, 160, 90, 3, EXAMPLES[0]).data);
            assert_ne!(*a, paint(KINDS[n].0, 160, 90, 4, EXAMPLES[0]).data, "{}: another number, another picture", KINDS[n].0);
        }
        for (w, h) in [(1, 1), (3, 900), (900, 3)] { for k in KINDS { assert_eq!(paint(k.0, w, h, 1, EXAMPLES[1]).data.len(), (w * h * 4) as usize); } }
        assert_eq!([4, 5, 12, 18, 23].map(light_at), [3, 0, 1, 2, 3]);
        let sum = |i: Inks| paint("hills", 64, 36, 1, i).data.iter().map(|v| *v as u64).sum::<u64>();
        assert!(sum(EXAMPLES[1].lit(3)) < sum(EXAMPLES[1].lit(1)), "the night is dark");
    }
    /// All of them for a look: AB_PICTURES. With `--release` also how long a large one takes.
    #[test]
    #[ignore = "only draws, for a look"]
    fn walls() {
        use crate::ui::draw::*;
        let mut s = Surface::default();
        s.size(480 * 4, 270 * KINDS.len() as i32);
        let l: Vec<Image> = KINDS.iter().enumerate().flat_map(|(n, k)| (0..4).map(move |i| { let p = paint(k.0, 480, 270, (n * 4 + i) as u32 + 1, EXAMPLES[(n + i) % 6].lit(if i == 3 { 3 } else { 1 })); Image::new(p.w, p.h, p.data) })).collect();
        s.draw(1.0, |c| for (n, i) in l.iter().enumerate() { c.image(i, rect((n % 4) as f32 * 480.0, (n / 4) as f32 * 270.0, 480.0, 270.0), 0.0, 1.0); });
        s.save("walls.bmp");
        if !cfg!(debug_assertions) { for k in KINDS { let t = std::time::Instant::now(); paint(k.0, 3840, 2160, 1, EXAMPLES[0]); println!("{}: {:?}", k.0, t.elapsed()); } }
    }
}
