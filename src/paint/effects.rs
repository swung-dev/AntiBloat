//! Everything that changes a picture as a whole: colours, blurs, bends, patterns. Each is one function from pixels and a few numbers to new pixels.
use super::art::{join, light, lines, over, sample, split, Mode};
use std::f32::consts::{PI, TAU};

pub struct Pic<'a> { pub w: usize, pub h: usize, pub px: &'a [u32] }
/// Name, from, to, start
pub struct Knob(pub &'static str, pub f32, pub f32, pub f32);
type Run = fn(&Pic, &[f32], [u32; 2]) -> Vec<u32>;
pub struct Effect { pub group: &'static str, pub name: &'static str, pub knobs: &'static [Knob], pub run: Run }
const fn e(group: &'static str, name: &'static str, knobs: &'static [Knob], run: Run) -> Effect { Effect { group, name, knobs, run } }
use Knob as K;
pub const GROUPS: [&str; 8] = ["Colours", "Blur", "Sharpen and noise", "Bend", "Artistic", "Light", "Layer", "Fill"];

pub const EFFECTS: &[Effect] = &[
    e("Colours", "Brightness and contrast", &[K("Brightness", -100.0, 100.0, 0.0), K("Contrast", -100.0, 100.0, 0.0)], |p, k, _| { let (b, c) = (k[0] / 200.0, if k[1] < 0.0 { 1.0 + k[1] / 100.0 } else { 1.0 + k[1] / 33.0 }); each(p, |v| v.map(|v| (v + b - 0.5) * c + 0.5)) }),
    e("Colours", "Hue and saturation", &[K("Hue", -180.0, 180.0, 0.0), K("Saturation", -100.0, 100.0, 0.0), K("Lightness", -100.0, 100.0, 0.0)], |p, k, _| each(p, |v| { let [h, s, l] = to_hsl(v); let l = l + k[2] / 100.0 * if k[2] > 0.0 { 1.0 - l } else { l }; from_hsl([(h + k[0] / 360.0).rem_euclid(1.0), (s * if k[1] < 0.0 { 1.0 + k[1] / 100.0 } else { 1.0 + k[1] / 50.0 }).min(1.0), l]) })),
    e("Colours", "Levels", &[K("Black", 0.0, 250.0, 0.0), K("Middle", 0.2, 4.0, 1.0), K("White", 5.0, 255.0, 255.0)], |p, k, _| { let (a, b) = (k[0] / 255.0, (k[2] / 255.0).max(k[0] / 255.0 + 0.01)); each(p, |v| v.map(|v| ((v - a) / (b - a)).clamp(0.0, 1.0).powf(1.0 / k[1]))) }),
    e("Colours", "Curve", &[K("Shadows", -100.0, 100.0, 0.0), K("Middle", -100.0, 100.0, 0.0), K("Lights", -100.0, 100.0, 0.0)], |p, k, _| { let bump = |v: f32, at: f32| (1.0 - ((v - at) / 0.35).powi(2)).max(0.0).powi(2); each(p, |v| v.map(|v| v + (k[0] * bump(v, 0.2) + k[1] * bump(v, 0.5) + k[2] * bump(v, 0.8)) / 400.0)) }),
    e("Colours", "Levels by itself", &[K("Left out at both ends", 0.0, 5.0, 0.5)], |p, k, _| {
        let mut n = [[0usize; 256]; 3];
        for v in p.px.iter().filter(|v| **v >> 24 > 0) { for (i, s) in [16, 8, 0].into_iter().enumerate() { n[i][(v >> s & 255) as usize] += 1; } }
        let ends = n.map(|n| { let all: usize = n.iter().sum(); let cut = (all as f32 * k[0] / 100.0) as usize; let (mut a, mut b, mut s) = (0, 255, 0); while a < 254 && s + n[a] <= cut { s += n[a]; a += 1; } s = 0; while b > a + 1 && s + n[b] <= cut { s += n[b]; b -= 1; } (a as f32 / 255.0, b as f32 / 255.0) });
        each(p, |v| [0, 1, 2].map(|i| (v[i] - ends[i].0) / (ends[i].1 - ends[i].0).max(0.004)))
    }),
    e("Colours", "Exposure", &[K("Steps of a camera", -4.0, 4.0, 0.0), K("Gamma", 0.2, 3.0, 1.0)], |p, k, _| each(p, |v| v.map(|v| (v.powf(2.2) * 2f32.powf(k[0])).min(1.0).powf(1.0 / 2.2 / k[1])))),
    e("Colours", "Warmth", &[K("Warmth", -100.0, 100.0, 0.0), K("Green or pink", -100.0, 100.0, 0.0)], |p, k, _| each(p, |v| [v[0] * (1.0 + k[0] / 400.0 + k[1] / 800.0), v[1] * (1.0 - k[1] / 400.0), v[2] * (1.0 - k[0] / 400.0 + k[1] / 800.0)])),
    e("Colours", "Vibrance", &[K("Strength", -100.0, 100.0, 40.0)], |p, k, _| each(p, |v| { let l = light(v); let s = v[0].max(v[1]).max(v[2]) - v[0].min(v[1]).min(v[2]); let f = 1.0 + k[0] / 100.0 * (1.0 - s); v.map(|v| l + (v - l) * f) })),
    e("Colours", "Colour balance", &[K("Red", -100.0, 100.0, 0.0), K("Green", -100.0, 100.0, 0.0), K("Blue", -100.0, 100.0, 0.0)], |p, k, _| each(p, |v| [0, 1, 2].map(|i| v[i] + k[i] / 200.0 * (1.0 - (2.0 * v[i] - 1.0).powi(2) * 0.6)))),
    e("Colours", "Black and white", &[K("Red", 0.0, 100.0, 30.0), K("Green", 0.0, 100.0, 59.0), K("Blue", 0.0, 100.0, 11.0)], |p, k, _| { let all = (k[0] + k[1] + k[2]).max(1.0); each(p, |v| [(v[0] * k[0] + v[1] * k[1] + v[2] * k[2]) / all; 3]) }),
    e("Colours", "Old photo", &[K("Strength", 0.0, 100.0, 80.0)], |p, k, _| each(p, |v| { let l = light(v); let s = [l * 1.07 + 0.05, l * 0.89 + 0.02, l * 0.65]; [0, 1, 2].map(|i| v[i] + (s[i] - v[i]) * k[0] / 100.0) })),
    e("Colours", "Two colours", &[K("Strength", 0.0, 100.0, 100.0)], |p, k, c| { let (a, b) = (split(c[0]), split(c[1])); each(p, |v| { let l = light(v); [0, 1, 2].map(|i| v[i] + (a[i] + (b[i] - a[i]) * l - v[i]) * k[0] / 100.0) }) }),
    e("Colours", "Invert", &[], |p, _, _| each(p, |v| v.map(|v| 1.0 - v))),
    e("Colours", "Posterize", &[K("Steps", 2.0, 16.0, 4.0)], |p, k, _| { let n = k[0].round() - 1.0; each(p, |v| v.map(|v| (v * n).round() / n)) }),
    e("Colours", "Threshold", &[K("Brightness", 0.0, 100.0, 50.0), K("Softness", 0.0, 50.0, 1.0)], |p, k, _| each(p, |v| [((light(v) - k[0] / 100.0) / (k[1] / 100.0).max(0.002) + 0.5).clamp(0.0, 1.0); 3])),
    e("Colours", "Solarize", &[K("From", 0.0, 100.0, 50.0)], |p, k, _| each(p, |v| v.map(|v| if v > k[0] / 100.0 { 1.0 - v } else { v }))),
    e("Colours", "Colour to transparent", &[K("Tolerance", 0.0, 100.0, 12.0), K("Soft edges", 0.0, 100.0, 20.0)], |p, k, c| { let c = split(c[0]); all(p, |v, _, _| { let q = split(v); let d = (0..3).map(|i| (q[i] - c[i]).abs()).fold(0.0, f32::max); let a = ((d - k[0] / 100.0) / (k[1] / 100.0).max(0.004)).clamp(0.0, 1.0); if a <= 0.0 { 0 } else { join([0, 1, 2].map(|i| c[i] + (q[i] - c[i]) / a.max(0.05)).map(|v| v.clamp(0.0, 1.0)).into_iter().chain([q[3] * a]).collect::<Vec<_>>().try_into().unwrap()) } }) }),

    e("Blur", "Gaussian blur", &[K("Radius", 0.0, 200.0, 6.0)], |p, k, _| soft(p, k[0])),
    e("Blur", "Motion blur", &[K("Length", 1.0, 200.0, 24.0), K("Direction", 0.0, 180.0, 0.0)], |p, k, _| { let (s, c) = (-k[1].to_radians()).sin_cos(); along(p, k[0] as usize, |x, y, t| (x + c * t * k[0], y + s * t * k[0])) }),
    e("Blur", "Turning blur", &[K("Angle", 0.0, 90.0, 8.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let (cx, cy) = at(p, k[1], k[2]); let a = k[0].to_radians(); along(p, 40, |x, y, t| { let (s, c) = (a * t).sin_cos(); let (dx, dy) = (x - cx, y - cy); (cx + dx * c - dy * s, cy + dx * s + dy * c) }) }),
    e("Blur", "Zoom blur", &[K("Strength", 0.0, 100.0, 20.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let (cx, cy) = at(p, k[1], k[2]); along(p, 40, |x, y, t| { let z = 1.0 + (t - 0.5) * k[0] / 100.0; (cx + (x - cx) * z, cy + (y - cy) * z) }) }),
    e("Blur", "Lens blur", &[K("Radius", 1.0, 24.0, 6.0), K("Bright spots", 0.0, 100.0, 40.0)], |p, k, _| {
        let r = k[0] as i32;
        let spots: Vec<(i32, i32)> = (-r..=r).flat_map(|y| (-r..=r).map(move |x| (x, y))).filter(|(x, y)| x * x + y * y <= r * r + r / 2).collect();
        let boost = 1.0 + k[1] / 10.0;
        all(p, |_, x, y| { let (mut c, mut n, mut a) = ([0.0f32; 3], 0.0, 0.0); for (dx, dy) in &spots { let q = split(near(p, x as i32 + dx, y as i32 + dy)); let l = light([q[0], q[1], q[2]]); let f = q[3] * (1.0 + (boost - 1.0) * l.powi(6)); for i in 0..3 { c[i] += q[i] * f; } n += f; a += q[3]; } if n <= 0.0 { 0 } else { join([c[0] / n, c[1] / n, c[2] / n, a / spots.len() as f32]) } })
    }),
    e("Blur", "Surface blur", &[K("Radius", 1.0, 16.0, 5.0), K("Edges stay from", 2.0, 100.0, 20.0)], |p, k, _| { let (r, t) = (k[0] as i32, k[1] / 100.0); all(p, |v, x, y| { let m = split(v); let (mut c, mut n) = ([0.0f32; 3], 0.0); for dy in -r..=r { for dx in -r..=r { let q = split(near(p, x as i32 + dx, y as i32 + dy)); let d = (0..3).map(|i| (q[i] - m[i]).abs()).fold(0.0, f32::max); let f = (1.0 - d / t).max(0.0) * q[3]; for i in 0..3 { c[i] += q[i] * f; } n += f; } } if n <= 0.0 { v } else { join([c[0] / n, c[1] / n, c[2] / n, m[3]]) } }) }),
    e("Blur", "Tilt shift", &[K("Radius", 1.0, 60.0, 14.0), K("Sharp at", 0.0, 100.0, 55.0), K("Width", 2.0, 80.0, 20.0)], |p, k, _| { let b = soft(p, k[0]); let (m, w) = (p.h as f32 * k[1] / 100.0, p.h as f32 * k[2] / 200.0); all(p, |v, x, y| mix(v, b[y * p.w + x], (((y as f32 - m).abs() - w) / (p.h as f32 * 0.18)).clamp(0.0, 1.0))) }),
    e("Blur", "Median", &[K("Radius", 1.0, 8.0, 2.0)], |p, k, _| median(p, k[0] as i32)),
    e("Blur", "Fragment", &[K("Copies", 2.0, 12.0, 4.0), K("Distance", 1.0, 80.0, 10.0), K("Turn", 0.0, 180.0, 0.0)], |p, k, _| { let n = k[0].round(); all(p, |_, x, y| mean((0..n as i32).map(|i| { let (s, c) = (k[2].to_radians() + TAU * i as f32 / n).sin_cos(); near(p, x as i32 + (c * k[1]) as i32, y as i32 + (s * k[1]) as i32) }))) }),

    e("Sharpen and noise", "Sharpen", &[K("Strength", 0.0, 300.0, 80.0), K("Radius", 0.5, 12.0, 1.5)], |p, k, _| unsharp(p, k[0] / 100.0, k[1])),
    e("Sharpen and noise", "Clarity", &[K("Strength", -100.0, 100.0, 40.0)], |p, k, _| unsharp(p, k[0] / 100.0, (p.w.max(p.h) as f32 / 40.0).max(4.0))),
    e("Sharpen and noise", "Reduce noise", &[K("Strength", 0.0, 100.0, 50.0)], |p, k, _| { let m = median(p, 1); let s = median(&Pic { px: &m, ..*p }, 1); all(p, |v, x, y| mix(v, s[y * p.w + x], k[0] / 100.0)) }),
    e("Sharpen and noise", "Add noise", &[K("Strength", 0.0, 100.0, 20.0), K("Colour", 0.0, 100.0, 0.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, _| all(p, |v, x, y| { let q = split(v); let n = |i: u32| hash(x as i32, y as i32, k[2] as u32 * 8 + i) - 0.5; let g = n(0); let c = [0, 1, 2].map(|i| q[i] + (g + (n(i as u32 + 1) - g) * k[1] / 100.0) * k[0] / 100.0); join([c[0], c[1], c[2], q[3]]) })),
    e("Sharpen and noise", "Film grain", &[K("Strength", 0.0, 100.0, 30.0), K("Size", 1.0, 6.0, 1.6)], |p, k, _| all(p, |v, x, y| { let q = split(v); let l = light([q[0], q[1], q[2]]); let g = (fbm(x as f32 / k[1], y as f32 / k[1], 3, 2) - 0.5) * k[0] / 60.0 * (1.0 - (2.0 * l - 1.0).powi(2)); join([q[0] + g, q[1] + g, q[2] + g, q[3]]) })),

    e("Bend", "Pixelate", &[K("Size", 2.0, 120.0, 10.0)], |p, k, _| { let n = k[0] as usize; let (cw, ch) = (p.w.div_ceil(n), p.h.div_ceil(n)); let cells: Vec<u32> = (0..cw * ch).map(|i| { let (x, y) = (i % cw * n, i / cw * n); mean((y..(y + n).min(p.h)).flat_map(|y| p.px[y * p.w + x..y * p.w + (x + n).min(p.w)].iter().copied())) }).collect(); all(p, |_, x, y| cells[y / n * cw + x / n]) }),
    e("Bend", "Crystals", &[K("Size", 4.0, 120.0, 22.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, _| { let s = k[0]; all(p, |_, x, y| { let (gx, gy) = ((x as f32 / s).floor() as i32, (y as f32 / s).floor() as i32); let mut best = (f32::MAX, 0.0, 0.0); for j in -1..=1 { for i in -1..=1 { let (a, b) = (gx + i, gy + j); let (cx, cy) = ((a as f32 + hash(a, b, k[1] as u32)) * s, (b as f32 + hash(b, a, k[1] as u32 + 77)) * s); let d = (cx - x as f32).powi(2) + (cy - y as f32).powi(2); if d < best.0 { best = (d, cx, cy); } } } near(p, best.1 as i32, best.2 as i32) }) }),
    e("Bend", "Frosted glass", &[K("Distance", 1.0, 60.0, 8.0)], |p, k, _| all(p, |_, x, y| { let (a, d) = (hash(x as i32, y as i32, 5) * TAU, hash(y as i32, x as i32, 9).sqrt() * k[0]); near(p, x as i32 + (a.cos() * d) as i32, y as i32 + (a.sin() * d) as i32) })),
    e("Bend", "Bulge", &[K("Strength", -100.0, 100.0, 50.0), K("Size", 10.0, 200.0, 100.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let r = half(p) * k[1] / 100.0; around(p, k[2], k[3], move |d, a| if d >= r { (d, a) } else { let t = d / r; (d * if k[0] > 0.0 { (1.0 - k[0] / 100.0) + k[0] / 100.0 * t * t } else { 1.0 - k[0] / 100.0 * (1.0 - t).powi(2) }, a) }) }),
    e("Bend", "Twist", &[K("Turn", -360.0, 360.0, 90.0), K("Size", 10.0, 200.0, 100.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let r = half(p) * k[1] / 100.0; around(p, k[2], k[3], move |d, a| (d, a - k[0].to_radians() * (1.0 - d / r).max(0.0).powi(2))) }),
    e("Bend", "Water drop", &[K("Height", 0.0, 60.0, 10.0), K("Length", 4.0, 120.0, 30.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let r = half(p); around(p, k[2], k[3], move |d, a| (d + (d / k[1] * TAU).sin() * k[0] * (1.0 - d / r / 1.4).max(0.0), a)) }),
    e("Bend", "Waves", &[K("Height", 0.0, 100.0, 12.0), K("Length", 4.0, 400.0, 90.0), K("Both ways", 0.0, 1.0, 1.0)], |p, k, _| bend(p, |x, y| (x + (y / k[1] * TAU).sin() * k[0], y + (x / k[1] * TAU).sin() * k[0] * k[2]))),
    e("Bend", "Dents", &[K("Strength", 0.0, 200.0, 30.0), K("Size", 5.0, 300.0, 70.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, _| bend(p, |x, y| { let n = |s: u32| (fbm(x / k[1], y / k[1], k[2] as u32 * 4 + s, 4) - 0.5) * k[0] * 2.0; (x + n(0), y + n(1)) })),
    e("Bend", "Into a circle", &[K("Turn", 0.0, 360.0, 0.0)], |p, k, _| { let (cx, cy, r) = (p.w as f32 / 2.0, p.h as f32 / 2.0, half(p)); bend(p, |x, y| { let (dx, dy) = (x - cx, y - cy); ((dx.atan2(-dy) / TAU + k[0] / 360.0).rem_euclid(1.0) * p.w as f32, dx.hypot(dy) / r * p.h as f32) }) }),
    e("Bend", "Tiles", &[K("Size", 10.0, 300.0, 60.0), K("Bend", -100.0, 100.0, 40.0), K("Turn", 0.0, 90.0, 30.0)], |p, k, _| { let (s, c) = k[2].to_radians().sin_cos(); bend(p, |x, y| { let (u, v) = (x * c + y * s, y * c - x * s); let f = |u: f32| u + (u / k[0] * PI).tan().clamp(-4.0, 4.0) * k[1] / 6.0; let (u, v) = (f(u), f(v)); (u * c - v * s, u * s + v * c) }) }),
    e("Bend", "Kaleidoscope", &[K("Parts", 2.0, 16.0, 6.0), K("Turn", 0.0, 360.0, 0.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 50.0)], |p, k, _| { let part = TAU / k[0].round(); around(p, k[2], k[3], move |d, a| { let a = (a + k[1].to_radians()).rem_euclid(part); (d, if a > part / 2.0 { part - a } else { a }) }) }),
    e("Bend", "Mirror", &[K("Place", 0.0, 100.0, 50.0), K("Up and down", 0.0, 1.0, 0.0)], |p, k, _| { let flat = k[1] >= 0.5; let m = if flat { p.h } else { p.w } as f32 * k[0] / 100.0; all(p, |_, x, y| { let v = if flat { y } else { x } as f32 + 0.5; let q = if v > m { 2.0 * m - v } else { v }; if flat { near(p, x as i32, q as i32) } else { near(p, q as i32, y as i32) } }) }),
    e("Bend", "Turn and zoom", &[K("Turn", -180.0, 180.0, 0.0), K("Size", 10.0, 400.0, 100.0), K("Again and again", 0.0, 1.0, 0.0)], |p, k, _| { let ((s, c), z, cx, cy) = ((-k[0]).to_radians().sin_cos(), 100.0 / k[1], p.w as f32 / 2.0, p.h as f32 / 2.0); all(p, |_, x, y| { let (dx, dy) = ((x as f32 + 0.5 - cx) * z, (y as f32 + 0.5 - cy) * z); let (u, v) = (cx + dx * c - dy * s, cy + dx * s + dy * c); if k[2] >= 0.5 { sample(p.px, p.w, p.h, u.rem_euclid(p.w as f32), v.rem_euclid(p.h as f32)) } else { sample(p.px, p.w, p.h, u, v) } }) }),

    e("Artistic", "Edges", &[K("Strength", 10.0, 400.0, 150.0)], |p, k, _| all(p, |v, x, y| { let g = sobel(p, x, y); join([g[0] * k[0] / 100.0, g[1] * k[0] / 100.0, g[2] * k[0] / 100.0, split(v)[3]]) })),
    e("Artistic", "Emboss", &[K("Depth", 0.0, 400.0, 120.0), K("Light from", 0.0, 360.0, 135.0), K("In colour", 0.0, 100.0, 0.0)], |p, k, _| { let (s, c) = (-k[1].to_radians()).sin_cos(); all(p, |v, x, y| { let l = |d: f32| grey(near(p, x as i32 + (c * d).round() as i32, y as i32 + (s * d).round() as i32)); let g = 0.5 + (l(-1.0) - l(1.0)) * k[0] / 100.0; let q = split(v); let f = k[2] / 100.0; join([g + (q[0] + g - 0.5 - g) * f, g + (q[1] + g - 0.5 - g) * f, g + (q[2] + g - 0.5 - g) * f, q[3]]) }) }),
    e("Artistic", "Pencil sketch", &[K("Thickness", 1.0, 30.0, 5.0), K("Darkness", 0.0, 100.0, 50.0), K("Colour", 0.0, 100.0, 0.0)], |p, k, _| { let g = each(p, |v| [1.0 - light(v); 3]); let b = soft(&Pic { px: &g, ..*p }, k[0]); all(p, |v, x, y| { let (l, s) = (grey(v), grey(b[y * p.w + x])); let d = if s >= 1.0 { 1.0 } else { (l / (1.0 - s).max(0.004)).min(1.0) }.powf(1.0 + k[1] / 25.0); let q = split(v); let f = k[2] / 100.0; join([d * (1.0 - f + q[0] * f), d * (1.0 - f + q[1] * f), d * (1.0 - f + q[2] * f), q[3]]) }) }),
    e("Artistic", "Ink", &[K("Lines", 0.0, 100.0, 50.0), K("Colours", 2.0, 12.0, 5.0)], |p, k, _| { let m = median(p, 2); let q = Pic { px: &m, ..*p }; let n = k[1].round(); all(&q, |v, x, y| { let g = sobel(&q, x, y); let e = g[0].max(g[1]).max(g[2]); let c = split(v); let l = 1.0 - ((e - (1.0 - k[0] / 100.0) * 0.6) * 5.0).clamp(0.0, 1.0); join([0, 1, 2].map(|i| ((c[i] * n).round() / n) * l).into_iter().chain([c[3]]).collect::<Vec<_>>().try_into().unwrap()) }) }),
    e("Artistic", "Oil painting", &[K("Brush", 1.0, 8.0, 3.0), K("Roughness", 4.0, 60.0, 24.0)], |p, k, _| { let (r, n) = (k[0] as i32, k[1]); all(p, |v, x, y| { let (mut many, mut c) = ([0u32; 64], [[0u32; 3]; 64]); for dy in -r..=r { for dx in -r..=r { let q = near(p, x as i32 + dx, y as i32 + dy); let b = (grey(q) * n) as usize & 63; many[b] += 1; for (i, s) in [16, 8, 0].into_iter().enumerate() { c[b][i] += q >> s & 255; } } } let b = (0..64).max_by_key(|b| many[*b]).unwrap_or(0); let m = many[b].max(1); v & 0xFF00_0000 | (c[b][0] / m) << 16 | (c[b][1] / m) << 8 | (c[b][2] / m) }) }),
    e("Artistic", "Neon", &[K("Strength", 50.0, 500.0, 220.0), K("Glow", 0.0, 40.0, 8.0)], |p, k, _| { let g = all(p, |v, x, y| { let g = sobel(p, x, y); let q = split(v); let l = q[0].max(q[1]).max(q[2]).max(0.1); let s = g[0].max(g[1]).max(g[2]) * k[0] / 100.0; join([q[0] / l * s, q[1] / l * s, q[2] / l * s, q[3]]) }); let b = soft(&Pic { px: &g, ..*p }, k[1]); all(p, |_, x, y| { let i = y * p.w + x; over(g[i], b[i], 256, Mode::Add) }) }),
    e("Artistic", "Halftone", &[K("Size", 3.0, 40.0, 8.0), K("Turn", 0.0, 90.0, 45.0), K("In colour", 0.0, 1.0, 0.0)], |p, k, _| { let dot = |x: f32, y: f32, l: f32, turn: f32| { let (s, c) = turn.to_radians().sin_cos(); let (u, v) = ((x * c + y * s) / k[0], (y * c - x * s) / k[0]); let d = ((u - u.floor() - 0.5).powi(2) + (v - v.floor() - 0.5).powi(2)).sqrt(); ((d - (1.0 - l).sqrt() * 0.72) * k[0] * 0.8 + 0.5).clamp(0.0, 1.0) }; all(p, |v, x, y| { let q = split(v); let (x, y) = (x as f32, y as f32); if k[2] >= 0.5 { join([dot(x, y, q[0], k[1] - 30.0), dot(x, y, q[1], k[1] + 30.0), dot(x, y, q[2], k[1]), q[3]]) } else { let d = dot(x, y, light([q[0], q[1], q[2]]), k[1]); join([d, d, d, q[3]]) } }) }),
    e("Artistic", "Dither", &[K("Steps", 2.0, 8.0, 2.0), K("In colour", 0.0, 1.0, 1.0)], |p, k, _| { const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0]; let n = k[0].round() - 1.0; all(p, |v, x, y| { let q = split(v); let t = (B[y % 4 * 4 + x % 4] + 0.5) / 16.0 - 0.5; let f = |v: f32| ((v * n + t).round() / n).clamp(0.0, 1.0); if k[1] >= 0.5 { join([f(q[0]), f(q[1]), f(q[2]), q[3]]) } else { let g = f(light([q[0], q[1], q[2]])); join([g, g, g, q[3]]) } }) }),
    e("Artistic", "Glitch", &[K("Shift", 0.0, 200.0, 30.0), K("Height", 2.0, 100.0, 18.0), K("Colours apart", 0.0, 40.0, 6.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, _| all(p, |v, x, y| { let b = (y as f32 / k[1]) as i32; let s = if hash(b, 3, k[3] as u32) > 0.55 { ((hash(b, 7, k[3] as u32) - 0.5) * 2.0 * k[0]) as i32 } else { 0 }; let (x, y, d) = (x as i32 + s, y as i32, k[2] as i32); v & 0xFF00_0000 | near(p, x - d, y) & 0xFF0000 | near(p, x, y) & 0xFF00 | near(p, x + d, y) & 0xFF })),
    e("Artistic", "Scan lines", &[K("Distance", 2.0, 20.0, 3.0), K("Darkness", 0.0, 100.0, 45.0)], |p, k, _| { let n = k[0] as usize; all(p, |v, _, y| if y % n < n.div_ceil(2) { v } else { let q = split(v); let f = 1.0 - k[1] / 100.0; join([q[0] * f, q[1] * f, q[2] * f, q[3]]) }) }),

    e("Light", "Glow", &[K("Radius", 1.0, 100.0, 14.0), K("Strength", 0.0, 100.0, 45.0)], |p, k, _| { let b = soft(p, k[0]); all(p, |v, x, y| over(v, b[y * p.w + x], (k[1] * 2.56) as u32, Mode::Screen)) }),
    e("Light", "Vignette", &[K("Strength", -100.0, 100.0, 50.0), K("Size", 10.0, 150.0, 80.0), K("Softness", 1.0, 100.0, 60.0)], |p, k, _| { let (cx, cy) = (p.w as f32 / 2.0, p.h as f32 / 2.0); all(p, |v, x, y| { let d = ((x as f32 - cx) / cx).hypot((y as f32 - cy) / cy) / 1.414; let t = ((d - k[1] / 100.0 * (1.0 - k[2] / 100.0)) / (k[1] / 100.0 * k[2] / 100.0).max(0.01)).clamp(0.0, 1.0); let q = split(v); let f = t * t * (3.0 - 2.0 * t) * k[0].abs() / 100.0; let to = if k[0] > 0.0 { 0.0 } else { 1.0 }; join([q[0] + (to - q[0]) * f, q[1] + (to - q[1]) * f, q[2] + (to - q[2]) * f, q[3]]) }) }),
    e("Light", "Sun rays", &[K("Strength", 0.0, 200.0, 80.0), K("From brightness", 0.0, 100.0, 70.0), K("Across", 0.0, 100.0, 50.0), K("Down", 0.0, 100.0, 20.0)], |p, k, _| { let b = all(p, |v, _, _| { let q = split(v); let l = light([q[0], q[1], q[2]]); if l * 100.0 >= k[1] { v } else { 0xFF00_0000 } }); let (cx, cy) = at(p, k[2], k[3]); let r = along(&Pic { px: &b, ..*p }, 60, |x, y, t| (x + (cx - x) * t * 0.6, y + (cy - y) * t * 0.6)); all(p, |v, x, y| over(v, r[y * p.w + x], (k[0] * 1.28) as u32, Mode::Add)) }),
    e("Light", "Colour fringes", &[K("Strength", 0.0, 40.0, 6.0)], |p, k, _| { let (cx, cy, r) = (p.w as f32 / 2.0, p.h as f32 / 2.0, half(p)); all(p, |v, x, y| { let (dx, dy) = ((x as f32 - cx) / r * k[0], (y as f32 - cy) / r * k[0]); let (x, y) = (x as f32 + 0.5, y as f32 + 0.5); v & 0xFF00_0000 | soft_near(p, x + dx, y + dy) & 0xFF0000 | v & 0xFF00 | soft_near(p, x - dx, y - dy) & 0xFF }) }),

    e("Layer", "Drop shadow", &[K("Distance", 0.0, 100.0, 8.0), K("Direction", 0.0, 360.0, 315.0), K("Softness", 0.0, 100.0, 10.0), K("Strength", 0.0, 100.0, 70.0)], |p, k, c| { let (s, co) = (-k[1].to_radians()).sin_cos(); let (dx, dy) = ((co * k[0]).round() as i32, (s * k[0]).round() as i32); let sh = all(p, |_, x, y| { let (x, y) = (x as i32 - dx, y as i32 - dy); if x < 0 || y < 0 || x >= p.w as i32 || y >= p.h as i32 { 0 } else { p.px[y as usize * p.w + x as usize] & 0xFF00_0000 | c[0] & 0xFF_FFFF } }); let b = soft(&Pic { px: &sh, ..*p }, k[2]); all(p, |v, x, y| over(over(0, b[y * p.w + x] & 0xFF00_0000 | c[0] & 0xFF_FFFF, (k[3] * 2.56) as u32, Mode::Normal), v, 256, Mode::Normal)) }),
    e("Layer", "Outline", &[K("Width", 1.0, 60.0, 4.0), K("Softness", 0.0, 100.0, 10.0)], |p, k, c| { let d = far(p); all(p, |v, x, y| { let q = d[y * p.w + x]; let s = (k[1] / 100.0 * k[0]).max(1.0); let a = ((k[0] - q) / s + 0.5).clamp(0.0, 1.0); over(((a * 255.0) as u32) << 24 | c[0] & 0xFF_FFFF, v, 256, Mode::Normal) }) }),
    e("Layer", "Soft edges", &[K("Radius", 1.0, 100.0, 8.0)], |p, k, _| { let a = all(p, |v, _, _| v & 0xFF00_0000); let b = soft(&Pic { px: &a, ..*p }, k[0]); all(p, |v, x, y| { let m = b[y * p.w + x] >> 24; let m = (m.max(128) - 128) * 2; v & 0xFF_FFFF | ((v >> 24) * m / 255).min(v >> 24) << 24 }) }),
    e("Layer", "Transparency", &[K("Strength", 0.0, 100.0, 50.0)], |p, k, _| all(p, |v, _, _| v & 0xFF_FFFF | (((v >> 24) as f32 * (1.0 - k[0] / 100.0)) as u32) << 24)),

    e("Fill", "Clouds", &[K("Size", 10.0, 600.0, 200.0), K("Detail", 1.0, 8.0, 6.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, c| all(p, |_, x, y| mix(c[0], c[1], ((fbm(x as f32 / k[0], y as f32 / k[0], k[2] as u32, k[1] as u32) - 0.5) * 1.6 + 0.5).clamp(0.0, 1.0)))),
    e("Fill", "Marble", &[K("Size", 10.0, 400.0, 120.0), K("Unrest", 0.0, 10.0, 4.0), K("Arrangement", 1.0, 50.0, 1.0)], |p, k, c| all(p, |_, x, y| { let (x, y) = (x as f32 / k[0], y as f32 / k[0]); mix(c[0], c[1], ((x + y * 0.4 + fbm(x, y, k[2] as u32, 5) * k[1]) * PI).sin().abs()) })),
    e("Fill", "Checkerboard", &[K("Size", 1.0, 200.0, 24.0)], |p, k, c| { let n = k[0] as usize; all(p, |_, x, y| c[(x / n + y / n) % 2]) }),
    e("Fill", "Stripes", &[K("Width", 1.0, 200.0, 20.0), K("Turn", 0.0, 180.0, 45.0)], |p, k, c| { let (s, co) = k[1].to_radians().sin_cos(); all(p, |_, x, y| { let u = (x as f32 * co + y as f32 * s) / k[0]; let f = u.rem_euclid(2.0); mix(c[0], c[1], ((1.0 - (f - 1.5).abs() - 0.5) * k[0] + 0.5).clamp(0.0, 1.0)) }) }),
    e("Fill", "Grid", &[K("Distance", 4.0, 200.0, 32.0), K("Thickness", 1.0, 20.0, 1.0)], |p, k, c| { let (n, t) = (k[0] as usize, k[1] as usize); all(p, |v, x, y| if x % n < t || y % n < t { over(v, c[0], 256, Mode::Normal) } else { v }) }),
    e("Fill", "Rainbow", &[K("Turn", 0.0, 360.0, 0.0), K("Times", 0.2, 6.0, 1.0)], |p, k, _| { let (s, c) = k[0].to_radians().sin_cos(); let n = p.w as f32 * c.abs() + p.h as f32 * s.abs(); all(p, |_, x, y| { let c = from_hsl([((x as f32 * c + y as f32 * s) / n * k[1]).rem_euclid(1.0), 0.85, 0.58]); join([c[0], c[1], c[2], 1.0]) }) }),
    e("Fill", "Mandelbrot", &[K("Zoom", 0.0, 14.0, 0.0), K("Across", -200.0, 100.0, -70.0), K("Down", -120.0, 120.0, 0.0)], |p, k, _| fractal(p, k[0], (k[1] / 100.0, k[2] / 100.0), None)),
    e("Fill", "Julia", &[K("Zoom", 0.0, 10.0, 0.0), K("Real", -100.0, 100.0, -70.0), K("Imaginary", -100.0, 100.0, 27.0)], |p, k, _| fractal(p, k[0], (0.0, 0.0), Some((k[1] / 100.0, k[2] / 100.0)))),
];

/// Every pixel by itself, with its place
fn all(p: &Pic, f: impl Fn(u32, usize, usize) -> u32 + Sync) -> Vec<u32> { let mut o = vec![0; p.px.len()]; lines(&mut o, p.w, |y, l| for (x, o) in l.iter_mut().enumerate() { *o = f(p.px[y * p.w + x], x, y); }); o }
/// Only the colour
fn each(p: &Pic, f: impl Fn([f32; 3]) -> [f32; 3] + Sync) -> Vec<u32> { all(p, |v, _, _| { if v >> 24 == 0 { return v; } let q = split(v); let c = f([q[0], q[1], q[2]]); join([c[0], c[1], c[2], 1.0]) & 0xFF_FFFF | v & 0xFF00_0000 }) }
fn near(p: &Pic, x: i32, y: i32) -> u32 { p.px[y.clamp(0, p.h as i32 - 1) as usize * p.w + x.clamp(0, p.w as i32 - 1) as usize] }
fn soft_near(p: &Pic, x: f32, y: f32) -> u32 { sample(p.px, p.w, p.h, x.clamp(0.5, p.w as f32 - 0.5), y.clamp(0.5, p.h as f32 - 0.5)) }
fn grey(v: u32) -> f32 { let q = split(v); light([q[0], q[1], q[2]]) }
fn mix(a: u32, b: u32, k: f32) -> u32 { super::art::between(a, b, (k.clamp(0.0, 1.0) * 255.0 + 0.5) as u32) }
fn at(p: &Pic, x: f32, y: f32) -> (f32, f32) { (p.w as f32 * x / 100.0, p.h as f32 * y / 100.0) }
fn half(p: &Pic) -> f32 { p.w.min(p.h) as f32 / 2.0 }
fn mean(l: impl Iterator<Item = u32>) -> u32 { let (mut c, mut a, mut n) = ([0u64; 3], 0u64, 0u64); for v in l { let k = (v >> 24) as u64; for (i, s) in [16, 8, 0].into_iter().enumerate() { c[i] += (v >> s & 255) as u64 * k; } a += k; n += 1; } if a == 0 { 0 } else { ((a / n) as u32) << 24 | ((c[0] / a) as u32) << 16 | ((c[1] / a) as u32) << 8 | (c[2] / a) as u32 } }
/// Takes each pixel from another place
fn bend(p: &Pic, f: impl Fn(f32, f32) -> (f32, f32) + Sync) -> Vec<u32> { all(p, |_, x, y| { let (u, v) = f(x as f32 + 0.5, y as f32 + 0.5); soft_near(p, u, v) }) }
/// The same with distance and angle around a point
fn around(p: &Pic, x: f32, y: f32, f: impl Fn(f32, f32) -> (f32, f32) + Sync) -> Vec<u32> { let (cx, cy) = at(p, x, y); bend(p, |x, y| { let (dx, dy) = (x - cx, y - cy); let (d, a) = f(dx.hypot(dy), dy.atan2(dx)); (cx + a.cos() * d, cy + a.sin() * d) }) }
/// The mean along a way, `t` from 0 to 1
fn along(p: &Pic, n: usize, f: impl Fn(f32, f32, f32) -> (f32, f32) + Sync) -> Vec<u32> { let n = n.clamp(2, 64); all(p, |_, x, y| mean((0..n).map(|i| { let (u, v) = f(x as f32 + 0.5, y as f32 + 0.5, i as f32 / (n - 1) as f32); soft_near(p, u, v) }))) }
fn hash(x: i32, y: i32, s: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; h as f32 / u32::MAX as f32 }
fn fbm(x: f32, y: f32, s: u32, n: u32) -> f32 {
    let one = |x: f32, y: f32, s: u32| { let (ix, iy) = (x.floor(), y.floor()); let f = |t: f32| t * t * (3.0 - 2.0 * t); let (fx, fy) = (f(x - ix), f(y - iy)); let h = |dx, dy| hash(ix as i32 + dx, iy as i32 + dy, s); let (a, b) = (h(0, 0) + (h(1, 0) - h(0, 0)) * fx, h(0, 1) + (h(1, 1) - h(0, 1)) * fx); a + (b - a) * fy };
    let (mut v, mut k, mut all, mut z) = (0.0, 1.0, 0.0, 1.0);
    for i in 0..n.max(1) { v += one(x * z, y * z, s * 31 + i) * k; all += k; k *= 0.5; z *= 2.0; }
    v / all
}
fn sobel(p: &Pic, x: usize, y: usize) -> [f32; 3] { let q = |dx, dy| split(near(p, x as i32 + dx, y as i32 + dy)); let n = [q(-1, -1), q(0, -1), q(1, -1), q(-1, 0), q(1, 0), q(-1, 1), q(0, 1), q(1, 1)]; [0, 1, 2].map(|i| { let gx = n[2][i] + 2.0 * n[4][i] + n[7][i] - n[0][i] - 2.0 * n[3][i] - n[5][i]; let gy = n[5][i] + 2.0 * n[6][i] + n[7][i] - n[0][i] - 2.0 * n[1][i] - n[2][i]; gx.hypot(gy) / 4.0 }) }
fn median(p: &Pic, r: i32) -> Vec<u32> {
    all(p, |v, x, y| {
        let mut n = [[0u16; 256]; 3];
        for dy in -r..=r { for dx in -r..=r { let q = near(p, x as i32 + dx, y as i32 + dy); for (i, s) in [16, 8, 0].into_iter().enumerate() { n[i][(q >> s & 255) as usize] += 1; } } }
        let mid = ((2 * r + 1) * (2 * r + 1) / 2) as u16;
        let m = n.map(|n| { let mut s = 0; n.iter().position(|v| { s += v; s > mid }).unwrap_or(0) as u32 });
        v & 0xFF00_0000 | m[0] << 16 | m[1] << 8 | m[2]
    })
}
/// Three times the mean of a row and a column is almost a bell curve, and costs the same for every radius
pub fn soft(p: &Pic, radius: f32) -> Vec<u32> {
    if radius < 0.3 { return p.px.to_vec(); }
    let mut a: Vec<[f32; 4]> = vec![[0.0; 4]; p.px.len()];
    lines(&mut a, p.w, |y, l| for (x, o) in l.iter_mut().enumerate() { let v = p.px[y * p.w + x]; let k = (v >> 24) as f32; *o = [(v >> 16 & 255) as f32 * k, (v >> 8 & 255) as f32 * k, (v & 255) as f32 * k, k]; });
    let (mut w, mut h) = (p.w, p.h);
    // Radius of the box: a whole part, and how much of the next pixel
    let box_ = (radius * 0.58).max(0.35);
    let (r, rest) = (box_ as usize, box_.fract());
    for _ in 0..2 {
        for _ in 0..3 {
            let from = a.clone();
            lines(&mut a, w, |y, l| {
                let s = &from[y * w..(y + 1) * w];
                let q = |i: isize| &s[i.clamp(0, w as isize - 1) as usize];
                let mut sum = [0.0f32; 4];
                for i in -(r as isize)..=r as isize { for (s, v) in sum.iter_mut().zip(q(i)) { *s += v; } }
                let n = 2.0 * (r as f32 + rest) + 1.0;
                for (x, o) in l.iter_mut().enumerate() {
                    let x = x as isize;
                    let (e, f) = (q(x - r as isize - 1), q(x + r as isize + 1));
                    for i in 0..4 { o[i] = (sum[i] + (e[i] + f[i]) * rest) / n; }
                    let out = q(x - r as isize);
                    for i in 0..4 { sum[i] += f[i] - out[i]; }
                }
            });
        }
        // Columns become rows
        let from = std::mem::take(&mut a);
        a = vec![[0.0; 4]; from.len()];
        lines(&mut a, h, |x, l| for (y, o) in l.iter_mut().enumerate() { *o = from[y * w + x]; });
        std::mem::swap(&mut w, &mut h);
    }
    let mut o = vec![0; p.px.len()];
    lines(&mut o, p.w, |y, l| for (x, o) in l.iter_mut().enumerate() { let v = a[y * p.w + x]; *o = if v[3] < 0.5 { 0 } else { let c = |i: usize| (v[i] / v[3] + 0.5).clamp(0.0, 255.0) as u32; ((v[3] + 0.5).min(255.0) as u32) << 24 | c(0) << 16 | c(1) << 8 | c(2) }; });
    o
}
fn unsharp(p: &Pic, k: f32, r: f32) -> Vec<u32> { let b = soft(p, r); all(p, |v, x, y| { let (q, s) = (split(v), split(b[y * p.w + x])); join([q[0] + (q[0] - s[0]) * k, q[1] + (q[1] - s[1]) * k, q[2] + (q[2] - s[2]) * k, q[3]]) }) }
/// How far each pixel is from what can be seen, in two passes
fn far(p: &Pic) -> Vec<f32> {
    let (w, h) = (p.w, p.h);
    let mut d: Vec<f32> = p.px.iter().map(|v| if v >> 24 > 127 { 0.0 } else { 1e6 }).collect();
    let go = |d: &mut Vec<f32>, x: usize, y: usize, l: [(i32, i32, f32); 4]| { let mut m = d[y * w + x]; for (dx, dy, k) in l { let (a, b) = (x as i32 + dx, y as i32 + dy); if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 { m = m.min(d[b as usize * w + a as usize] + k); } } d[y * w + x] = m; };
    for y in 0..h { for x in 0..w { go(&mut d, x, y, [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)]); } }
    for y in (0..h).rev() { for x in (0..w).rev() { go(&mut d, x, y, [(1, 0, 1.0), (0, 1, 1.0), (1, 1, 1.414), (-1, 1, 1.414)]); } }
    d
}
fn fractal(p: &Pic, zoom: f32, mid: (f32, f32), julia: Option<(f32, f32)>) -> Vec<u32> {
    let z = 3.0 / 2f64.powf(zoom as f64) / p.w.min(p.h) as f64;
    all(p, |_, x, y| {
        let (a, b) = (mid.0 as f64 + (x as f64 - p.w as f64 / 2.0) * z, mid.1 as f64 + (y as f64 - p.h as f64 / 2.0) * z);
        let ((mut u, mut v), (c, d)) = match julia { Some(j) => ((a, b), (j.0 as f64, j.1 as f64)), None => ((0.0, 0.0), (a, b)) };
        let mut n = 0;
        while n < 220 && u * u + v * v < 64.0 { (u, v) = (u * u - v * v + c, 2.0 * u * v + d); n += 1; }
        if n == 220 { return 0xFF00_0000; }
        let t = n as f64 + 1.0 - (u * u + v * v).ln().log2();
        let c = from_hsl([((t * 0.022 + 0.6) as f32).rem_euclid(1.0), 0.75, 0.5 + 0.28 * ((t * 0.21) as f32).sin()]);
        join([c[0], c[1], c[2], 1.0])
    })
}
pub fn to_hsl(c: [f32; 3]) -> [f32; 3] { let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); let (l, d) = ((hi + lo) / 2.0, hi - lo); if d <= 0.0 { return [0.0, 0.0, l]; } let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6); let h = if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 }; [h / 6.0, s, l] }
pub fn from_hsl([h, s, l]: [f32; 3]) -> [f32; 3] { let a = s * l.min(1.0 - l); [0.0, 8.0, 4.0].map(|n| { let k = (n + h * 12.0).rem_euclid(12.0); l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) }) }
/// Hue, saturation and brightness as in a colour field
pub fn to_hsv(c: u32) -> [f32; 3] { let q = split(c); let (hi, lo) = (q[0].max(q[1]).max(q[2]), q[0].min(q[1]).min(q[2])); [to_hsl([q[0], q[1], q[2]])[0], if hi <= 0.0 { 0.0 } else { (hi - lo) / hi }, hi] }
pub fn from_hsv([h, s, v]: [f32; 3]) -> u32 { let f = |n: f32| { let k = (n + h * 6.0).rem_euclid(6.0); v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; join([f(5.0), f(3.0), f(1.0), 1.0]) }

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(w: usize, h: usize) -> Vec<u32> { (0..w * h).map(|n| { let (x, y) = (n % w, n / w); let a = if x < w / 8 { 0 } else if y < h / 8 { 128 } else { 255u32 }; a << 24 | ((x * 255 / w) as u32) << 16 | ((y * 255 / h) as u32) << 8 | ((x / 7 + y / 5) % 2 * 200) as u32 }).collect() }
    /// Each with its lowest, usual and highest numbers, on pictures of odd sizes
    #[test]
    fn all_of_them_run() {
        assert!(EFFECTS.len() >= 60 && EFFECTS.iter().all(|e| GROUPS.contains(&e.group)), "{}", EFFECTS.len());
        for (w, h) in [(1, 1), (37, 23), (3, 64)] {
            let px = picture(w, h);
            let p = Pic { w, h, px: &px };
            for e in EFFECTS { for how in 0..3 { let k: Vec<f32> = e.knobs.iter().map(|k| [k.1, k.3, k.2][how]).collect(); assert_eq!((e.run)(&p, &k, [0xFF102030, 0xFFF0E0D0]).len(), w * h, "{}", e.name); } assert!(e.knobs.iter().all(|k| k.1 < k.2 && (k.1..=k.2).contains(&k.3)), "{}", e.name); }
        }
    }
    #[test]
    fn some_do_what_they_say() {
        let px = picture(64, 48);
        let p = Pic { w: 64, h: 48, px: &px };
        let run = |n: &str, k: &[f32]| (EFFECTS.iter().find(|e| e.name == n).unwrap().run)(&p, k, [0xFFFF0000, 0xFFFFFFFF]);
        // Those that begin with nothing to do leave everything as it is
        for n in ["Brightness and contrast", "Hue and saturation", "Levels", "Curve", "Warmth", "Colour balance"] { let e = EFFECTS.iter().find(|e| e.name == n).unwrap(); let k: Vec<f32> = e.knobs.iter().map(|k| k.3).collect(); for (a, b) in run(n, &k).iter().zip(&px) { assert!((0..4).all(|i| (a >> (8 * i) & 255).abs_diff(b >> (8 * i) & 255) <= 1), "{n} {a:08x} {b:08x}"); } }
        let twice = (EFFECTS.iter().find(|e| e.name == "Invert").unwrap().run)(&Pic { px: &run("Invert", &[]), ..p }, &[], [0; 2]);
        assert_eq!(twice, px);
        let g = run("Black and white", &[30.0, 59.0, 11.0]);
        assert!(g.iter().all(|v| v >> 24 == 0 || (v >> 16 & 255) == (v & 255)));
        // A blur keeps the brightness and makes everything even
        let grey = vec![0xFF808080; 64 * 48];
        assert!(soft(&Pic { px: &grey, ..p }, 9.0).iter().all(|v| *v == 0xFF808080));
        let mut dot = vec![0xFF000000; 64 * 48];
        dot[24 * 64 + 32] = 0xFFFFFFFF;
        let b = soft(&Pic { px: &dot, ..p }, 3.0);
        let sum: u32 = b.iter().map(|v| v & 255).sum();
        assert!((200..310).contains(&sum) && b[24 * 64 + 32] & 255 < 40 && b[24 * 64 + 29] == b[24 * 64 + 35] && b[21 * 64 + 32] == b[27 * 64 + 32], "{sum}");
        for c in [0xFF123456, 0xFFFF0000, 0xFF00FF80, 0xFF000000, 0xFFFFFFFF, 0xFF808080] { let q = split(c); let r = from_hsl(to_hsl([q[0], q[1], q[2]])); let r = join([r[0], r[1], r[2], 1.0]); let s = from_hsv(to_hsv(c)); for x in [r, s] { assert!((0..3).all(|i| (x >> (8 * i) & 255).abs_diff(c >> (8 * i) & 255) <= 1), "{c:08x} {x:08x}"); } }
        let t = run("Colour to transparent", &[5.0, 1.0]);
        assert_eq!(t.len(), px.len());
    }
    #[test]
    #[ignore = "measures"]
    fn how_fast() {
        let px = picture(1920, 1080);
        let p = Pic { w: 1920, h: 1080, px: &px };
        for e in EFFECTS { let k: Vec<f32> = e.knobs.iter().map(|k| k.3).collect(); let t = std::time::Instant::now(); let _ = (e.run)(&p, &k, [0xFF000000, 0xFFFFFFFF]); println!("{:5.0} ms {}", t.elapsed().as_secs_f64() * 1000.0, e.name); }
    }
}
