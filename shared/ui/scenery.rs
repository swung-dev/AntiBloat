//! The wallpaper of the Windows 11 template: folded sheets around a point at the lower edge. Painted by us, nothing is copied.
use crate::sys::media::Pixels;

type Rgb = [f32; 3];
fn hex(c: u32) -> Rgb { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let t = t.clamp(0.0, 1.0); [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn hash(x: i32, y: i32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77); h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D); h = (h ^ h >> 12).wrapping_mul(0x297A_2D39); (h ^ h >> 15) as f32 / u32::MAX as f32 }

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
pub fn paint(w: u32, h: u32, dark: bool) -> Pixels {
    let (w, h) = (w.max(8), h.max(8));
    let wide = w as f32 / h as f32;
    each(w, h, |x, y| {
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
    })
}

#[cfg(test)]
mod tests {
    /// Any size, the same each time, and never empty
    #[test]
    fn has_a_picture() {
        for dark in [true, false] { for (w, h) in [(320, 180), (180, 320), (9, 9)] {
            let (a, b) = (super::paint(w, h, dark), super::paint(w, h, dark));
            assert!(a.data.len() == (w * h * 4) as usize && a.data == b.data && a.data.chunks_exact(4).all(|d| d[3] == 255), "{w}x{h}");
        } }
    }
}
