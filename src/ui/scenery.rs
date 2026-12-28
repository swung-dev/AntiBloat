//! Wallpapers that belong to templates, one for each system in the manner of its time. Painted by us, nothing is copied.
use super::draw::*;
use crate::{config, sys::media::Pixels};

type Rgb = [f32; 3];
fn hex(c: u32) -> Rgb { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let t = t.clamp(0.0, 1.0); [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }
fn add(a: Rgb, b: Rgb, t: f32) -> Rgb { [0, 1, 2].map(|i| a[i] + b[i] * t) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn hash(x: i32, y: i32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77); h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D); h = (h ^ h >> 12).wrapping_mul(0x297A_2D39); (h ^ h >> 15) as f32 / u32::MAX as f32 }
fn noise(x: f32, y: f32) -> f32 { let (i, j) = (x.floor(), y.floor()); let (u, v) = (x - i, y - j); let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v)); let (i, j) = (i as i32, j as i32); let l = |a: f32, b: f32, t: f32| a + (b - a) * t; l(l(hash(i, j), hash(i + 1, j), u), l(hash(i, j + 1), hash(i + 1, j + 1), u), v) }
fn cloud(x: f32, y: f32, n: u32) -> f32 { let (mut s, mut a, mut k) = (0.0, 0.5, 1.0); for i in 0..n { s += a * noise(x * k + i as f32 * 17.3, y * k + i as f32 * 9.1); a *= 0.5; k *= 2.03; } s }
/// Bayer matrix, the shading of old screens
fn dither(x: u32, y: u32) -> f32 { const B: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5]; (B[(y % 4 * 4 + x % 4) as usize] as f32 + 0.5) / 16.0 }

/// `f`: x from 0 to the width over the height, y from 0 to 1
fn each(w: u32, h: u32, f: impl Fn(f32, f32) -> Rgb + Sync) -> Pixels {
    let mut data = vec![255u8; (w * h * 4) as usize];
    let lines = (h as usize).div_ceil(4).max(1);
    std::thread::scope(|s| for (n, part) in data.chunks_mut(lines * w as usize * 4).enumerate() {
        let f = &f;
        s.spawn(move || for (i, d) in part.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w as usize, n * lines + i / w as usize);
            let c = f((x as f32 + 0.5) / h as f32, (y as f32 + 0.5) / h as f32);
            // A little noise, or soft gradients would show steps
            let g = hash(x as i32, y as i32) - 0.5;
            for k in 0..3 { d[k] = (c[2 - k] + g).round().clamp(0.0, 255.0) as u8; }
        });
    });
    Pixels { w, h, data }
}
/// Large pixels. `f`: column, row, columns, rows
fn coarse(w: u32, h: u32, rows: u32, f: impl Fn(u32, u32, u32, u32) -> u32) -> Pixels {
    let k = (h as f32 / rows as f32).round().max(1.0) as u32;
    let (cw, ch) = (w.div_ceil(k), h.div_ceil(k));
    let small: Vec<u32> = (0..cw * ch).map(|i| f(i % cw, i / cw, cw, ch)).collect();
    let data = (0..w * h).flat_map(|i| { let c = small[((i / w / k) * cw + i % w / k) as usize]; [c as u8, (c >> 8) as u8, (c >> 16) as u8, 255] }).collect();
    Pixels { w, h, data }
}
fn flat(w: u32, h: u32, c: u32) -> Pixels { Pixels { w, h, data: [c as u8, (c >> 8) as u8, (c >> 16) as u8, 255].repeat((w * h) as usize) } }
/// Draws on it. `font` belongs to the picture, not to what is chosen in the settings
fn over(p: Pixels, font: &'static str, f: impl FnOnce(&Canvas, f32, f32) + Send) -> Pixels {
    std::thread::scope(|s| s.spawn(move || {
        config::wear({ let mut c = config::Config::default(); c.set("font", font); c });
        let mut o = Surface::default();
        o.size(p.w as i32, p.h as i32);
        let (w, h, k) = (p.w, p.h, (p.h as f32 / 1080.0).max(0.2));
        let i = Image::new(p.w, p.h, p.data);
        o.draw(k, |c| { c.image(&i, rect(0.0, 0.0, w as f32 / k, h as f32 / k), 0.0, 1.0); super::skin::plainly(|| f(c, w as f32 / k, h as f32 / k)); });
        let mut data = o.pixels();
        for d in data.chunks_exact_mut(4) { d[3] = 255; }
        Pixels { w, h, data }
    }).join().expect("a picture"))
}

pub fn paint(id: &str, w: u32, h: u32, dark: bool) -> Pixels {
    let (w, h) = (w.max(8), h.max(8));
    let wide = w as f32 / h as f32;
    match id {
        "temple" => coarse(w, h, 270, |x, y, cw, ch| {
            let (cx, by) = (cw as i32 / 2, ch as i32 - 34);
            let (dx, y0) = ((x as i32 - cx).abs(), y as i32);
            let blue = 0x0000AA;
            let edge = [x, y, cw - 1 - x, ch - 1 - y].into_iter().min().unwrap_or(0);
            if edge == 4 || edge == 7 { return blue; }
            if edge < 8 { return 0xFFFFFF; }
            // Steps
            for i in 0..4 { let (top, half) = (by + i * 5, 92 + i * 9); if y0 >= top && y0 < top + 5 && dx <= half { return if y0 == top || dx == half { blue } else if i % 2 == 0 { 0xFFFFFF } else { 0xAAAAAA }; } }
            // Columns
            let (roof, foot) = (by - 74, by);
            if y0 >= roof + 8 && y0 < foot && dx <= 86 { let c = (dx + 14) % 29; if (y0 < roof + 13 || y0 >= foot - 5) && c < 19 { return if c == 0 || c == 18 || y0 == roof + 12 || y0 == foot - 5 { blue } else { 0xFFFFFF }; } if (3..16).contains(&c) { return if c == 3 || c == 15 { blue } else if c > 10 { 0xAAAAAA } else if c % 3 == 0 { 0x55FFFF } else { 0xFFFFFF }; } if dx < 14 { return if y0 > roof + 26 { 0x5500AA } else { 0xFFFF55 }; } return if (x + y) % 2 == 0 { 0x0000AA } else { 0x5555FF }; }
            if y0 >= roof && y0 < roof + 8 && dx <= 94 { return if y0 == roof || y0 == roof + 7 || dx == 94 { blue } else { 0xFFFFFF }; }
            // Gable, and the cross on it
            let up = roof - y0;
            if (1..=34).contains(&up) && dx <= 94 - up * 94 / 35 { let rim = 94 - up * 94 / 35 - dx; return if rim < 3 { blue } else if dx * dx + (up - 13) * (up - 13) < 40 { 0xFF5555 } else if dx * dx + (up - 13) * (up - 13) < 64 { blue } else { 0xFFFFFF }; }
            if (35..=62).contains(&up) && dx <= 1 || (50..=53).contains(&up) && dx <= 8 { return 0xAA0000; }
            if y0 >= by + 20 { return if y0 < by + 22 { 0x00AA00 } else if dither(x, y) > 0.5 { 0x55FF55 } else { 0x00AA00 }; }
            // Rays of light behind it
            let (rx, ry) = ((x as i32 - cx) as f32, (by - 60 - y0) as f32);
            let (far, turn) = (rx.hypot(ry), ry.atan2(rx));
            let ray = ((turn * 11.0).sin() * 0.5 + 0.5) * (1.0 - far / 330.0).clamp(0.0, 1.0) * if ry > -30.0 { 1.0 } else { 0.0 };
            if ray > 0.35 && ray * 0.8 > dither(x, y) { 0xFFFF55 } else { 0xFFFFFF }
        }),
        // A quarter of the dots set, like the character for light shade
        "dos" => coarse(w, h, 540, |x, y, _, _| if y % 2 == 0 && (x + y / 2 % 2 * 2) % 4 == 0 { 0x0000AA } else { 0xAAAAAA }),
        "c64" => over(coarse(w, h, 200, |x, y, cw, ch| if x < cw / 12 || x >= cw - cw / 12 || y < ch / 9 || y >= ch - ch / 9 { 0x7869C4 } else { 0x40318D }), "AntiBloat Tall", |c, w, h| {
            let (x, y) = (w / 12.0 + 24.0, h / 9.0 + 34.0);
            for (n, s) in ["", "    **** ANTIBLOAT 64 BASIC V2 ****", "", " 64K RAM SYSTEM  38911 BASIC BYTES FREE", "", "READY."].iter().enumerate() { c.text(s, rect(x, y + n as f32 * 48.0, w, 48.0), text(48.0), Color(0x9C90E8, 1.0), Align::Left); }
            c.fill(rect(x, y + 6.0 * 48.0, 24.0, 48.0), Color(0x9C90E8, 1.0));
        }),
        // Four colours, as there were
        "amiga" => coarse(w, h, 216, |x, y, cw, ch| {
            let (cx, sea) = (cw as f32 * 0.5, ch as f32 * 0.66);
            let (dx, dy) = (x as f32 - cx, y as f32 - sea);
            let sun = dx.hypot(dy) < ch as f32 * 0.34;
            if dy < 0.0 {
                let gap = (-dy / (ch as f32 * 0.34)).clamp(0.0, 1.0);
                if sun { return if (-dy as u32 % 9) as f32 >= (1.0 - gap) * 5.0 { 0xFF8800 } else { 0x0055AA }; }
                let hill = ch as f32 * (0.05 + 0.10 * cloud(x as f32 / 46.0, 3.0, 4)) * (dx.abs() / cx).powf(0.6);
                if -dy < hill { return 0x000022; }
                return if y < ch * 2 / 5 && hash(x as i32, y as i32) > 0.9965 { 0xFFFFFF } else if dither(x, y) < (gap - 0.95).max(0.0) { 0x000022 } else { 0x0055AA };
            }
            let deep = dy / (ch as f32 - sea);
            let glint = dx.abs() < ch as f32 * (0.10 + 0.24 * deep) && hash(x as i32 / 6, y as i32) > 0.52 && y % 2 == 0;
            if glint { if hash(x as i32 / 6, y as i32 + 91) > 0.75 { 0xFFFFFF } else { 0xFF8800 } } else if dither(x, y) < 0.25 + deep * 0.9 { 0x000022 } else { 0x0055AA }
        }),
        "atari" => coarse(w, h, 540, |x, y, _, _| if (x + y) % 2 == 0 { 0x00BE00 } else { 0x2AD42A }),
        "macintosh" => coarse(w, h, 540, |x, y, _, _| if (x + y) % 2 == 0 { 0x000000 } else { 0xFFFFFF }),
        "tube" => over(each(w, h, |x, y| {
            let (u, v) = ((x / wide - 0.5) * 2.0, (y - 0.5) * 2.0);
            let far = (u * u * 0.8 + v * v).sqrt();
            let line = if (y * h as f32) as u32 % 4 < 2 { 1.0 } else { 0.62 };
            mix(hex(0x2C1A05), hex(0x080400), smooth(0.1, 1.35, far)).map(|c| c * line)
        }), "AntiBloat Pixel", |c, w, h| {
            let (x, y) = (w * 0.06, h * 0.10);
            for (n, s) in ["AntiBloat Unix  tty0", "", "login: guest", "Last login: Thu Jan  1 00:00:00", "", "$ uname", "UNIX", "$ who | wc -l", "       1", "$ "].iter().enumerate() { for (d, a) in [(2.0, 0.16), (-2.0, 0.16), (0.0, 0.92)] { c.text(s, rect(x + d, y + n as f32 * 34.0, w, 32.0), text(32.0), Color(0xFFB000, a), Align::Left); } }
            c.fill(rect(x + 32.0, y + 9.0 * 34.0, 16.0, 30.0), Color(0xFFB000, 0.92));
        }),
        "next" => flat(w, h, 0x54546E),
        "win95" => flat(w, h, 0x008080),
        "win2000" => flat(w, h, 0x3A6EA5),
        "beos" => flat(w, h, 0x336698),
        "plan9" => flat(w, h, 0x777777),
        "warp" => coarse(w, h, 540, |x, y, _, _| { let (a, b) = ((x + y) % 16, (x + 16 - y % 16) % 16); let c = [0x2E7C86, 0x347F8A, 0x2A737D][(a / 6) as usize]; if a == 0 { 0x3F8E98 } else if b == 0 { 0x256872 } else { c } }),
        "cde" => coarse(w, h, 540, |x, y, _, _| { let (a, b) = ((x % 24) as i32 - 12, (y % 24) as i32 - 12); let d = a.abs() + b.abs(); if d == 11 || d == 12 { 0x5F6F92 } else if d == 5 { 0x8796B6 } else if (x + y) % 2 == 0 { 0x72809F } else { 0x6B7999 } }),
        "irix" => each(w, h, |x, y| { let n = cloud(x * 3.0 + cloud(x * 2.0, y * 2.0, 3) * 2.2, y * 3.0, 5); mix(hex(0x33525E), hex(0x6E919B), smooth(0.2, 0.75, n)) }),
        "platinum" => coarse(w, h, 540, |x, y, _, _| { let (a, b) = (x % 32, y % 32); let ring = |cx: i32, cy: i32| { let d = ((a as i32 - cx).pow(2) + (b as i32 - cy).pow(2)) as f32; (d.sqrt() as i32) % 5 == 0 }; if ring(8, 8) { 0x8888C4 } else if ring(24, 24) { 0x7272B0 } else { 0x7C7CBA } }),
        // Two green hills under a summer sky
        "xp" => each(w, h, |x, y| {
            let u = x / wide;
            let hill = 0.60 + 0.10 * (u * 3.6 + 0.4).cos() - 0.05 * u;
            let back = 0.63 - 0.05 * (u * 5.0 - 1.2).sin();
            let sky = { let blue = mix(hex(0x2E6FD0), hex(0xBCDDF7), smooth(0.0, 0.62, y)); let c = cloud(x * 2.3 + 4.0, y * 5.2, 6); let far = cloud(x * 5.0 + 40.0, y * 14.0, 5); let puff = smooth(0.50, 0.74, c) * smooth(0.02, 0.16, y) * (1.0 - smooth(0.42, 0.60, y)); mix(mix(blue, hex(0xFFFFFF), puff * 0.95), hex(0xF2F8FF), smooth(0.55, 0.8, far) * smooth(0.36, 0.56, y) * 0.55) };
            let grass = |top: f32, lit: Rgb, deep: Rgb| { let d = (y - top) / (1.0 - top); let g = cloud(x * 34.0, y * 90.0, 3) - 0.45; let sun = smooth(0.0, 0.5, noise(x * 1.6 + 2.0, y * 1.8)) * 0.4; mix(add(lit, [60.0, 70.0, 20.0], sun * (1.0 - d)), deep, d * 0.9 + g * 0.30) };
            let soft = 1.5 / h as f32;
            let c = mix(sky, grass(back, hex(0x6DA83C), hex(0x3C7A1E)), smooth(back - soft, back + soft, y));
            mix(c, grass(hill, hex(0x82C341), hex(0x2F7414)), smooth(hill - soft, hill + soft, y))
        }),
        // Ribbons of light in blue
        "aqua" => each(w, h, |x, y| {
            let u = x / wide;
            let mut c = mix(hex(0x0F3E93), hex(0x6FB4F0), smooth(-0.1, 1.1, u * 0.55 + y * 0.55));
            for i in 0..7 { let f = i as f32; let line = 0.30 + 0.085 * f + (0.24 - 0.02 * f) * (u * (2.1 + 0.16 * f) + 0.5 * f).sin() - 0.22 * u; let d = y - line; let broad = 0.05 + 0.05 * (u * 2.0 + f).sin().abs(); c = add(c, hex(0xBFE2FF), if d > 0.0 { (-d / broad).exp() * 0.30 } else { (d / 0.004).exp() * 0.30 }); }
            c
        }),
        // Light through deep blue
        "win7" => each(w, h, |x, y| {
            let (dx, dy) = (x - wide * 0.5, y - 0.52);
            let (far, turn) = (dx.hypot(dy * 1.15), dy.atan2(dx));
            let base = mix(hex(0x5FC4EC), hex(0x0A3B78), smooth(0.0, 1.0, far));
            let rays = (noise(turn * 5.0 + 40.0, 1.0) * 0.6 + noise(turn * 13.0 + 80.0, 4.0) * 0.4).powf(2.2);
            let c = add(base, hex(0x7FD0F5), rays * smooth(0.10, 0.5, far) * (1.0 - smooth(0.4, 1.15, far)) * 0.42);
            add(c, hex(0xD8F4FF), (-far * far / 0.05).exp() * 0.34)
        }),
        "win8" => each(w, h, |x, y| {
            let u = x / wide;
            let mut c = hex(0x25105A);
            for i in 0..6 { let f = i as f32; let line = 0.18 + 0.15 * f + 0.16 * (u * (3.0 + 0.4 * f) + f * 1.7).sin(); c = mix(c, [0x2F1670, 0x3B1D86, 0x4A2699, 0x5B33AC, 0x6A3FB8, 0x7A4CC4].map(hex)[i], smooth(line - 0.0015, line + 0.0015, y) * 0.8); }
            c
        }),
        // Folded sheets around a point at the lower edge
        "win11" => each(w, h, |x, y| {
            let (ground, deep, lit) = if dark { (mix(hex(0x05070F), hex(0x0B1736), smooth(1.3, 0.2, y)), hex(0x0A2A8C), hex(0x4FA4FF)) } else { (mix(hex(0xDCE9F7), hex(0xB9D2EE), y), hex(0x1C5FD0), hex(0x9CD4FF)) };
            let (dx, dy) = (x - wide * 0.5, 0.80 - y);
            let (far, turn) = (dx.hypot(dy), dx.atan2(dy));
            let mut c = ground;
            for i in 0..9 {
                let f = i as f32 - 4.0;
                let mid = f * 0.30 + 0.10 * (far * 5.0 + f).sin();
                let half = 0.36 - 0.02 * f.abs();
                let reach = 0.62 - 0.045 * f.abs();
                let a = (turn - mid) / half;
                if a.abs() < 1.0 && dy > -0.3 { let rim = reach * (1.0 - a * a).sqrt(); let inside = smooth(rim + 0.004, rim - 0.004, far); let light = (a * 0.5 + 0.5).powf(1.6) * 0.9 + 0.25 * smooth(rim - 0.10, rim, far); c = mix(c, mix(deep, lit, light * smooth(-0.05, 0.45, far)), inside * 0.93); }
            }
            c
        }),
        "macos" => each(w, h, |x, y| {
            let u = x / wide;
            let l: [u32; 6] = if dark { [0x1B1446, 0x3A1D74, 0x6B2788, 0xB03A7A, 0xE0634F, 0xF29A4A] } else { [0x6FC3F2, 0x5B9CF0, 0x7C7BEA, 0xC078DE, 0xF58BA8, 0xFFC07A] };
            let mut c = mix(hex(l[0]), hex(l[1]), y * 1.6);
            for i in 1..6 { let f = i as f32; let line = 0.10 + 0.155 * f + 0.10 * (u * 3.4 + f * 1.1).sin() + 0.05 * (u * 7.0 - f * 2.0).sin(); let d = y - line; c = mix(c, [0.0; 3], (d / 0.05).exp().min(1.0) * if d < 0.0 { 0.20 } else { 0.0 }); c = mix(c, mix(hex(l[i]), hex(l[(i + 1).min(5)]), smooth(0.0, 0.5, d) * 0.6 + u * 0.25), smooth(-0.001, 0.001, d)); c = add(c, [255.0; 3], if d > 0.0 { (-d / 0.010).exp() * 0.16 } else { 0.0 }); }
            c
        }),
        // Cut paper
        "chromeos" => each(w, h, |x, y| {
            let u = x / wide;
            let l: [u32; 6] = if dark { [0x1A2233, 0x223A6B, 0x2F5FB3, 0x1F6E5A, 0xB9832A, 0xA23B34] } else { [0xE3ECFA, 0xAECBFA, 0x5E97F6, 0x81C995, 0xFDD663, 0xF28B82] };
            let mut c = hex(l[0]);
            for (i, (cx, cy, r)) in [(0.10, 0.95, 0.72), (0.95, 0.10, 0.55), (0.62, 1.12, 0.50), (0.90, 0.92, 0.27), (0.30, 1.02, 0.20)].into_iter().enumerate() { let d = (x - cx * wide).hypot(y - cy) - r; c = mix(c, [0.0; 3], (-(d.max(0.0)) / 0.035).exp() * 0.16); c = mix(c, hex(l[i + 1]), smooth(0.001, -0.001, d)); }
            mix(c, [255.0; 3], 0.05 * (1.0 - u))
        }),
        "gnome" => each(w, h, |x, y| {
            let (a, b) = (x * 0.80 + y, x * 0.80 - y);
            let mut c = if dark { mix(hex(0x101B3B), hex(0x1F4E9E), smooth(0.0, 2.2, a)) } else { mix(hex(0xCFE3FA), hex(0x7FB2EE), smooth(0.0, 2.2, a)) };
            let lit = if dark { hex(0x3584E4) } else { hex(0xFFFFFF) };
            for i in 0..5 { let at = 0.35 + 0.36 * i as f32; let d = if i % 2 == 0 { a - at } else { b + 0.5 - at }; c = mix(c, lit, (if d > 0.0 { (-d / 0.32).exp() } else { 0.0 }) * 0.26); c = mix(c, [0.0; 3], (if d < 0.0 { (d / 0.10).exp() } else { 0.0 }) * if dark { 0.22 } else { 0.05 }); }
            c
        }),
        "ubuntu" => each(w, h, |x, y| {
            let u = x / wide;
            let t = (u * 0.75 + (1.0 - y) * 0.45 + 0.10 * (y * 3.0 + u * 2.0).sin()).clamp(0.0, 1.2);
            let mut c = if t < 0.55 { mix(hex(0x2C001E), hex(0x77216F), t / 0.55) } else { mix(hex(0x77216F), hex(0xE95420), (t - 0.55) / 0.55) };
            for i in 0..6 { let f = i as f32; let turn = 0.5 + 0.42 * f; let d = (x - wide * 0.5) * turn.cos() + (y - 0.5) * turn.sin() - 0.5 + 0.18 * f; c = if d > 0.0 { mix(c, [255.0; 3], 0.030) } else { mix(c, [0.0; 3], 0.035) }; }
            c
        }),
        // Shards of glass
        "plasma" => each(w, h, |x, y| {
            let g = 5.0;
            let (px, py) = (x * g, y * g);
            let (mut one, mut two, mut id) = (9.0f32, 9.0f32, (0, 0));
            for j in -1..=1 { for i in -1..=1 { let (a, b) = (px.floor() as i32 + i, py.floor() as i32 + j); let (qx, qy) = (a as f32 + hash(a, b), b as f32 + hash(b + 71, a - 13)); let d = (px - qx).hypot(py - qy); if d < one { (two, one, id) = (one, d, (a, b)); } else if d < two { two = d; } } }
            let (cx, cy) = (id.0 as f32 / g / wide, id.1 as f32 / g);
            let t = (cx * 0.7 + cy * 0.5).clamp(0.0, 1.0);
            let c = if t < 0.5 { mix(hex(0x0E5A9E), hex(0x5B3FA8), t * 2.0) } else { mix(hex(0x5B3FA8), hex(0xE0607A), (t - 0.5) * 2.0) };
            let lit = hash(id.0 * 3 + 5, id.1 * 7 + 1) * 0.42 - 0.18 + (px - id.0 as f32) * 0.07;
            add(mix(c, if lit > 0.0 { [255.0; 3] } else { [0.0; 3] }, lit.abs() * if dark { 0.8 } else { 1.1 }), [255.0; 3], smooth(0.05, 0.0, two - one) * 0.10)
        }),
        "mint" => each(w, h, |x, y| {
            let mut c = if dark { mix(hex(0x0F2A1C), hex(0x2F6B3E), smooth(0.0, 1.6, x * 0.5 + y * 0.6)) } else { mix(hex(0xDDF2D8), hex(0x8FCF8A), smooth(0.0, 1.6, x * 0.5 + y * 0.6)) };
            for i in 0..5 { let f = i as f32; let (dx, dy) = (x - wide * (0.62 + 0.09 * f), y - (1.05 - 0.17 * f)); let turn = 0.7 + 0.16 * f; let (a, b) = (dx * turn.cos() + dy * turn.sin(), -dx * turn.sin() + dy * turn.cos()); let leaf = (b.abs() - 0.17 * (1.0 - (a / 0.46).powi(2)).max(0.0)) * 1.0; let inside = if a.abs() < 0.46 { smooth(0.002, -0.002, leaf) } else { 0.0 }; c = mix(c, if b > 0.0 { hex(0x9BE05A) } else { hex(0x6CBF3C) }, inside * if dark { 0.34 } else { 0.55 }); c = mix(c, [255.0; 3], inside * smooth(0.0035, 0.0, b.abs()) * 0.4); }
            c
        }),
        // Ridges in the morning mist
        "elementary" => each(w, h, |x, y| {
            let sky = if dark { mix(hex(0x1A2740), hex(0x7C6A86), smooth(0.0, 0.62, y)) } else { mix(hex(0x8DB6DE), hex(0xF7DCC4), smooth(0.0, 0.62, y)) };
            let sun = (-((x - wide * 0.68).powi(2) + (y - 0.40).powi(2)) / 0.05).exp();
            let mut c = add(sky, hex(0xFFD9A8), sun * if dark { 0.35 } else { 0.30 });
            let far = if dark { hex(0x6A6480) } else { hex(0xB9C6D8) };
            let near = if dark { hex(0x0C1220) } else { hex(0x2C4A60) };
            for i in 0..6 { let f = i as f32; let ridge = 0.42 + 0.085 * f - (0.20 - 0.015 * f) * (cloud(x * (1.5 + 0.35 * f) + f * 23.0, f * 7.0, 6) - 0.35); let d = y - ridge; let t = f / 5.0; let body = mix(mix(far, near, t), sky, smooth(0.0, 0.26, d) * (1.0 - t) * 0.75); c = mix(c, body, smooth(-0.0012, 0.0012, d)); }
            c
        }),
        // Soft lights with the lines of a map
        "hyprland" => each(w, h, |x, y| {
            let mut c = hex(0x11111B);
            for (cx, cy, r, k) in [(0.16, 0.20, 0.62, 0xCBA6F7), (0.88, 0.80, 0.66, 0x89B4FA), (0.70, 0.08, 0.42, 0xF5C2E7), (0.30, 1.02, 0.46, 0x94E2D5)] { let d = ((x - cx * wide).hypot(y - cy) / r).min(1.0); c = add(c, hex(k), (1.0 - d * d).powi(3) * 0.36); }
            let n = cloud(x * 1.5 + 3.0, y * 1.5, 3) * 15.0;
            let e = (cloud((x + 0.0015) * 1.5 + 3.0, y * 1.5, 3) * 15.0 - n).hypot(cloud(x * 1.5 + 3.0, (y + 0.0015) * 1.5, 3) * 15.0 - n).max(0.0004);
            let d = ((n.fract() - 0.5).abs() - 0.5).abs() / e;
            mix(c, hex(0xCDD6F4), smooth(1.1, 0.2, d) * 0.16)
        }),
        "i3" => each(w, h, |x, y| {
            let (dx, dy) = (x - wide * 0.5, y - 0.5);
            let far = dx.abs().max(dy.abs() * 1.0);
            let k = far * 22.0;
            let line = smooth(0.06, 0.02, (k.fract() - 0.5).abs());
            mix(hex(0x0A0B0D), hex(0x285577), line * smooth(0.95, 0.05, far) * 0.75)
        }),
        "kali" => each(w, h, |x, y| {
            let s = 0.040;
            // Nearest cell of a honeycomb
            let (q, r) = ((x * 0.57735 - y / 3.0) / s, y * 2.0 / 3.0 / s);
            let (mut a, b, mut g) = (q.round(), (-q - r).round(), r.round());
            let (da, db, dg) = ((a - q).abs(), (b + q + r).abs(), (g - r).abs());
            if da > db && da > dg { a = -b - g; } else if dg >= db { g = -a - b; }
            let (cx, cy) = (s * 1.73205 * (a + g / 2.0), s * 1.5 * g);
            let (ex, ey) = ((x - cx).abs(), (y - cy).abs());
            let rim = s * 0.866 - (ex).max(ex * 0.5 + ey * 0.866);
            let far = (x - wide * 0.5).hypot(y - 0.5);
            let glow = hash(a as i32, g as i32);
            let c = mix(hex(0x142244), hex(0x07090F), smooth(0.0, 1.0, far));
            let c = add(c, hex(0x367BF0), if glow > 0.86 { (glow - 0.86) * 2.6 * smooth(0.95, 0.1, far) } else { 0.0 });
            add(c, hex(0x5E9BFF), smooth(0.0016, 0.0, rim) * 0.20 * smooth(1.0, 0.15, far))
        }),
        _ => flat(w, h, if dark { 0x000000 } else { 0xFFFFFF }),
    }
}
/// Those with a picture
pub const ALL: [&str; 31] = ["temple", "dos", "c64", "amiga", "atari", "macintosh", "tube", "next", "win95", "warp", "cde", "irix", "beos", "platinum", "plan9", "win2000", "xp", "aqua", "win7", "win8", "win11", "macos", "chromeos", "gnome", "ubuntu", "plasma", "mint", "elementary", "hyprland", "i3", "kali"];

#[cfg(test)]
mod tests {
    use super::*;
    /// Any size, the same each time, and never empty
    #[test]
    fn each_has_its_picture() {
        for id in ALL { for (w, h) in [(320, 180), (180, 320), (9, 9)] {
            let (a, b) = (paint(id, w, h, true), paint(id, w, h, true));
            assert!(a.data.len() == (w * h * 4) as usize && a.data == b.data && a.data.chunks_exact(4).all(|d| d[3] == 255), "{id} {w}x{h}");
        } }
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn look() {
        let Some(d) = std::env::var_os("AB_PICTURES") else { return };
        crate::monkey::apart("scenes");
        for id in ALL { let t = std::time::Instant::now(); let p = paint(id, 1920, 1080, std::env::var("AB_THEME").as_deref() != Ok("light")); println!("{id}: {:?}", t.elapsed()); crate::viewer::picture::save((p.w, p.h, &p.data), &std::path::Path::new(&d).join(format!("scene-{id}.png"))).unwrap(); }
    }
}
