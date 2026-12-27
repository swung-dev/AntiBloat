//! Cutting a picture, and two of them compared. The file itself is never changed: what comes out is a copy beside it.
use super::{paint::Kit, *};

/// `area`: what stays, as parts of the picture. `ratio`: width to height, 0 is free. `size`: the longer side in the end, 0 as it is.
pub struct Trim { pub area: [f32; 4], pub ratio: usize, pub size: usize, /** What is held: which edges, or all of it, and where the pointer was. */ pub held: Option<([i8; 4], (f32, f32), [f32; 4])>, pub saves: bool }
pub const RATIOS: [(&str, f32); 6] = [("Free", 0.0), ("1:1", 1.0), ("4:3", 4.0 / 3.0), ("3:2", 1.5), ("16:9", 16.0 / 9.0), ("9:16", 9.0 / 16.0)];
pub const SIZES: [(&str, u32); 4] = [("Full size", 0), ("2560", 2560), ("1920", 1920), ("1080", 1080)];
/// The other picture. `line`: how far the first one reaches, in parts.
pub struct Pair { pub path: PathBuf, pub shot: Option<Rc<Shot>>, pub beside: bool, pub line: f32 }

/// Moves edges by a distance and keeps the shape. `how`: which of left, top, right and bottom go along. `wide`: width of the picture divided by its height.
fn pulled(was: [f32; 4], how: [i8; 4], (dx, dy): (f32, f32), ratio: f32, wide: f32) -> [f32; 4] {
    const LEAST: f32 = 0.02;
    let [mut l, mut t, mut r, mut b] = was;
    if how == [1; 4] { let (dx, dy) = (dx.clamp(-l, 1.0 - r), dy.clamp(-t, 1.0 - b)); return [l + dx, t + dy, r + dx, b + dy]; }
    if how[0] == 1 { l = (l + dx).clamp(0.0, r - LEAST); }
    if how[2] == 1 { r = (r + dx).clamp(l + LEAST, 1.0); }
    if how[1] == 1 { t = (t + dy).clamp(0.0, b - LEAST); }
    if how[3] == 1 { b = (b + dy).clamp(t + LEAST, 1.0); }
    if ratio > 0.0 {
        // Height that belongs to this width, in parts of the picture
        let k = wide / ratio;
        let (mut w, mut h) = (r - l, b - t);
        if how[0] + how[2] == 0 { w = h / k; } else { h = w * k; }
        // As large as there is room on the side that moves
        let (rw, rh) = (if how[0] == 1 { r } else { 1.0 - l }, if how[1] == 1 { b } else { 1.0 - t });
        let z = (rw / w).min(rh / h).min(1.0);
        (w, h) = (w * z, h * z);
        if how[0] == 1 { l = r - w; } else { r = l + w; }
        if how[1] == 1 { t = b - h; } else { b = t + h; }
    }
    [l, t, r, b]
}
/// The largest area of a shape in the middle of what was chosen.
fn shaped(a: [f32; 4], ratio: f32, wide: f32) -> [f32; 4] {
    if ratio <= 0.0 { return a; }
    let (w, h) = (a[2] - a[0], a[3] - a[1]);
    let k = wide / ratio;
    let (nw, nh) = if w * k <= h { (w, w * k) } else { (h / k, h) };
    let (x, y) = ((a[0] + a[2] - nw) / 2.0, (a[1] + a[3] - nh) / 2.0);
    [x, y, x + nw, y + nh]
}
fn cut(p: (u32, u32, &[u8]), a: [f32; 4], most: u32) -> Option<Pixels> {
    let (w, h, data) = p;
    let at = |v: f32, n: u32| ((v * n as f32).round() as u32).min(n);
    let (x, y) = (at(a[0], w).min(w - 1), at(a[1], h).min(h - 1));
    let (cw, ch) = ((at(a[2], w) - x.min(at(a[2], w))).max(1), (at(a[3], h) - y.min(at(a[3], h))).max(1));
    let out: Vec<u8> = (y..y + ch).flat_map(|r| { let i = ((r * w + x) * 4) as usize; data[i..i + cw as usize * 4].iter().copied() }).collect();
    let long = cw.max(ch);
    if most > 0 && long > most { let k = most as f32 / long as f32; return picture::smaller((cw, ch, &out), ((cw as f32 * k).round() as u32).max(1), ((ch as f32 * k).round() as u32).max(1)); }
    Some(Pixels { w: cw, h: ch, data: out })
}
impl Viewer {
    pub(super) fn trim_begin(&mut self) { if self.shot.as_ref().is_some_and(|s| s.film.len() == 1) && self.pair.is_none() { self.trim = Some(Trim { area: [0.0, 0.0, 1.0, 1.0], ratio: 0, size: 0, held: None, saves: false }); (self.zoom, self.slides) = (None, false); self.sharpen_soon(); self.paint(); } else { self.say("Only a single picture can be cut"); } }
    fn wide(&self) -> f32 { self.shot.as_ref().map_or(1.0, |s| s.real.0 as f32 / s.real.1.max(1) as f32) }
    fn trim_rect(&self, t: &Trim) -> Rect { let l = self.lies(); rect(l.x + l.w * t.area[0], l.y + l.h * t.area[1], l.w * (t.area[2] - t.area[0]), l.h * (t.area[3] - t.area[1])) }
    /// Which edges the pointer is on. All four: inside, so all of it moves.
    pub(super) fn trim_edges(&self, at: (f32, f32)) -> Option<[i8; 4]> {
        let r = self.trim_rect(self.trim.as_ref()?);
        let near = |a: f32, b: f32| (a - b).abs() < 11.0;
        if at.0 < r.x - 11.0 || at.0 > r.right() + 11.0 || at.1 < r.y - 11.0 || at.1 > r.bottom() + 11.0 { return None; }
        let (l, t) = (near(at.0, r.x), near(at.1, r.y));
        let e = [l, t, !l && near(at.0, r.right()), !t && near(at.1, r.bottom())].map(|b| b as i8);
        Some(if e == [0; 4] { [1; 4] } else { e })
    }
    /// `true`: the pointer belongs to the cutting.
    pub(super) fn trim_point(&mut self, m: u32, at: (f32, f32)) -> bool {
        let (edges, wide, l) = (self.trim_edges(at), self.wide(), self.lies());
        let Some(t) = &mut self.trim else { return false };
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let Some(e) = edges else { return false }; t.held = Some((e, at, t.area)); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE => { let Some((e, from, was)) = t.held else { return false }; t.area = pulled(was, e, ((at.0 - from.0) / l.w.max(1.0), (at.1 - from.1) / l.h.max(1.0)), RATIOS[t.ratio].1, wide); self.paint(); }
            WM_LBUTTONUP => { if t.held.take().is_none() { return false; }
                unsafe { let _ = ReleaseCapture(); } }
            _ => return false,
        }
        true
    }
    pub(super) fn trim_act(&mut self, h: Hit) {
        let wide = self.wide();
        let Some(t) = &mut self.trim else { return };
        match h {
            Hit::Ratio(n) => { t.ratio = n; t.area = shaped(t.area, RATIOS[n].1, wide); }
            Hit::Size(n) => t.size = n,
            Hit::Cancel => self.trim = None,
            Hit::Save if !t.saves => {
                t.saves = true;
                let Some(s) = self.shot.clone() else { return };
                let (a, most, p) = (t.area, SIZES[t.size].1, self.path().to_path_buf());
                let png = s.clear || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
                let to = ops::free(&p.with_file_name(format!("{} cut.{}", p.file_stem().unwrap_or_default().to_string_lossy(), if png { "png" } else { "jpg" })));
                let i = &s.film[0].0;
                let r = cut((i.w, i.h, &i.data), a, most).ok_or(()).and_then(|c| picture::save((c.w, c.h, &c.data), &to).map_err(|e| crate::log(&format!("cut: {}", e.message()))));
                self.trim = None;
                match r {
                    // It stands beside its picture in the strip and is shown at once
                    Ok(()) => { let n = self.at + 1; self.list.insert(n.min(self.list.len()), to); self.show(n); self.say("Saved as a copy, without place and camera"); }
                    Err(()) => self.say(if p.parent().is_some_and(ops::guarded) { "Windows Security blocked this. Allow AntiBloat under Ransomware protection." } else { "The copy could not be saved" }),
                }
            }
            _ => {}
        }
        self.sharpen_soon();
        self.paint();
    }
    pub(super) fn paint_trim(&self, k: &Kit) {
        let Some(tr) = &self.trim else { return };
        let (c, l, r) = (k.c, self.lies(), self.trim_rect(tr));
        let dark = Color(0x000000, 0.62);
        for b in [rect(l.x, l.y, l.w, r.y - l.y), rect(l.x, r.bottom(), l.w, l.bottom() - r.bottom()), rect(l.x, r.y, r.x - l.x, r.h), rect(r.right(), r.y, l.right() - r.right(), r.h)] { if b.w > 0.0 && b.h > 0.0 { c.fill(b, dark); } }
        let white = Color(0xFFFFFF, 1.0);
        for n in 1..3 { let (x, y) = (r.x + r.w * n as f32 / 3.0, r.y + r.h * n as f32 / 3.0); c.fill(rect(x, r.y, 0.8, r.h), white.a(0.35)); c.fill(rect(r.x, y, r.w, 0.8), white.a(0.35)); }
        c.edge(r, 0.0, white, 1.4);
        for (x, y, a, b) in [(r.x, r.y, 1.0, 1.0), (r.right(), r.y, -1.0, 1.0), (r.x, r.bottom(), 1.0, -1.0), (r.right(), r.bottom(), -1.0, -1.0)] { c.line((x, y), (x + a * 18.0, y), white, 3.4); c.line((x, y), (x, y + b * 18.0), white, 3.4); }
        if let Some(s) = &self.shot { let (w, h) = ((tr.area[2] - tr.area[0]) * s.real.0 as f32, (tr.area[3] - tr.area[1]) * s.real.1 as f32); let m = SIZES[tr.size].1 as f32; let z = if m > 0.0 { (m / w.max(h)).min(1.0) } else { 1.0 }; let t = format!("{:.0} \u{00D7} {:.0}", w * z, h * z); let tw = width(&t, medium(12.0)) + 16.0; let b = rect(r.x + (r.w - tw) / 2.0, (r.y + 10.0).min(r.bottom() - 26.0), tw, 22.0); c.round(b, 6.0, Color(0, 0.7)); c.text(&t, b, medium(12.0), white, Align::Center); }
    }
    /// Shapes, sizes and what to do with it, in place of the usual buttons.
    pub(super) fn paint_trim_bar(&self, k: &Kit, r: Rect) {
        let Some(tr) = &self.trim else { return };
        let (c, t) = (k.c, k.t);
        let y = r.y + (r.h - 28.0) / 2.0;
        let chip = |s: &str, x: f32, on: bool, h: Hit| -> f32 { let w = width(s, medium(12.0)) + 20.0; let b = rect(x, y, w, 28.0); c.round(b, t.corner.min(8.0), if on { t.accent } else if k.over(h) { t.over() } else { t.fold }); c.text(s, b, medium(12.0), if on { t.on_accent } else { t.text }, Align::Center); k.hot(b, h); x + w + 4.0 };
        let mut x = r.x + 10.0;
        let end = r.right() - 178.0;
        for (n, s) in RATIOS.iter().enumerate() { if x > end - 40.0 { break; } x = chip(s.0, x, tr.ratio == n, Hit::Ratio(n)); }
        x += 12.0;
        for (n, s) in SIZES.iter().enumerate() { if x + width(s.0, medium(12.0)) + 20.0 > end { break; } x = chip(s.0, x, tr.size == n, Hit::Size(n)); }
        chip("Cancel", r.right() - 172.0, false, Hit::Cancel);
        chip("Save a copy", r.right() - 106.0, true, Hit::Save);
    }

    // ---- two pictures
    /// With the next picture of the folder.
    pub(super) fn pair_begin(&mut self) {
        if self.pair.take().is_some() { return self.paint(); }
        let n = self.list.len();
        let next = (1..n).map(|d| self.list[(self.at + d) % n].clone()).find(|p| kind(p) == Some(Kind::Picture));
        let (Some(p), Some(_)) = (next, &self.shot) else { return self.say("There is no second picture here") };
        let shot = self.kept.iter().find(|k| k.0 == p).map(|k| k.1.clone());
        if shot.is_none() { let _ = self.to.send(Want::Ahead(p.clone(), self.space())); }
        self.pair = Some(Pair { path: p, shot, beside: false, line: 0.5 });
        self.say("Drag the line. B puts them side by side, Esc ends");
    }
    /// Another picture in place of the second one.
    pub(super) fn pair_go(&mut self, by: isize) {
        let n = self.list.len() as isize;
        let Some(p) = &self.pair else { return };
        let at = self.list.iter().position(|x| *x == p.path).unwrap_or(0) as isize;
        let Some(new) = (1..n).map(|d| self.list[(at + by * d).rem_euclid(n) as usize].clone()).find(|x| kind(x) == Some(Kind::Picture) && x != self.path()) else { return };
        let shot = self.kept.iter().find(|k| k.0 == new).map(|k| k.1.clone());
        if shot.is_none() { let _ = self.to.send(Want::Ahead(new.clone(), self.space())); }
        if let Some(p) = &mut self.pair { (p.path, p.shot) = (new, shot); }
        self.paint();
    }
    pub(super) fn pair_loaded(&mut self) { let l = self.kept.clone(); if let Some(p) = &mut self.pair && p.shot.is_none() && let Some(k) = l.iter().find(|k| k.0 == p.path) { p.shot = Some(k.1.clone()); self.paint(); } }
    pub(super) fn paint_pair(&self, k: &Kit) {
        let (Some(p), Some(a)) = (&self.pair, &self.shot) else { return };
        let (c, r, l) = (k.c, self.inner(), self.lies());
        let white = Color(0xFFFFFF, 1.0);
        let name = |f: &Path| f.file_name().unwrap_or_default().to_string_lossy().to_string();
        let tag = |s: String, x: f32, right: bool| { let w = (width(&s, medium(12.0)) + 18.0).min(r.w / 2.0 - 16.0); let b = rect(if right { x - w } else { x }, r.y + 8.0, w, 24.0); c.round(b, 7.0, Color(0, 0.66)); c.text(&s, rect(b.x + 9.0, b.y, w - 16.0, b.h), medium(12.0), white, Align::Left); };
        let img = |s: &Shot, r: Rect| c.image(&s.film[0].0, r, 0.0, 1.0);
        let bg = k.t.back.a(1.0);
        if p.beside {
            // Each in its half, both moved and enlarged alike
            c.fill(r, bg);
            let half = (r.w - 6.0) / 2.0;
            for (n, s) in [Some(a), p.shot.as_ref()].into_iter().enumerate() {
                let h = rect(r.x + n as f32 * (half + 6.0), r.y, half, r.h);
                let Some(s) = s else { c.text("Reading", h, text(13.0), k.t.ash, Align::Center); continue };
                let z = self.z() / self.whole().max(1e-6);
                let fit = (half / s.real.0 as f32).min(r.h / s.real.1 as f32) * z;
                let (w, hh) = (s.real.0 as f32 * fit, s.real.1 as f32 * fit);
                let (mx, my) = (self.mid.0 / a.real.0 as f32, self.mid.1 / a.real.1 as f32);
                let put = |from: f32, room: f32, long: f32, m: f32| if long <= room { from + (room - long) / 2.0 } else { (from + room / 2.0 - m * long).clamp(from + room - long, from) };
                c.clipped(h, || img(s, rect(put(h.x, half, w, mx), put(h.y, r.h, hh, my), w, hh)));
            }
            tag(name(self.path()), r.x + 8.0, false);
            tag(name(&p.path), r.x + half + 14.0, false);
            return;
        }
        // The second one lies over the first, in the same place, up to the line
        let x = r.x + r.w * p.line;
        if let Some(s) = &p.shot { c.clipped(rect(x, r.y, r.right() - x, r.h), || { c.fill(rect(x, r.y, r.right() - x, r.h), bg); let z = (l.w / s.real.0 as f32).min(l.h / s.real.1 as f32); let (w, h) = (s.real.0 as f32 * z, s.real.1 as f32 * z); img(s, rect(l.x + (l.w - w) / 2.0, l.y + (l.h - h) / 2.0, w, h)); }); }
        c.fill(rect(x - 1.0, r.y, 2.0, r.h), white);
        c.round(rect(x - 15.0, r.y + r.h / 2.0 - 15.0, 30.0, 30.0), 15.0, white);
        c.glyph("\u{E8AB}", rect(x - 15.0, r.y + r.h / 2.0 - 15.0, 30.0, 30.0), 13.0, Color(0x101010, 1.0));
        k.hot(rect(x - 14.0, r.y, 28.0, r.h), Hit::Line);
        tag(name(self.path()), r.x + 8.0, false);
        tag(name(&p.path), r.right() - 8.0, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: [f32; 4], b: [f32; 4]) -> bool { a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002) }
    #[test]
    fn edges_keep_the_shape() {
        let all = [0.0, 0.0, 1.0, 1.0];
        assert!(near(pulled(all, [1, 0, 0, 0], (0.25, 0.9), 0.0, 1.5), [0.25, 0.0, 1.0, 1.0]));
        assert!(near(pulled(all, [0, 0, 1, 1], (-2.0, -2.0), 0.0, 1.5), [0.0, 0.0, 0.02, 0.02]), "never nothing");
        assert!(near(pulled([0.2, 0.2, 0.6, 0.6], [1; 4], (0.9, -0.9), 0.0, 1.5), [0.6, 0.0, 1.0, 0.4]), "it stays inside");
        // Square on a picture of 3 to 2, whichever edge is pulled
        for (how, by) in [([0, 0, 1, 0], (-0.4, 0.0)), ([0, 0, 0, 1], (0.0, -0.3)), ([1, 1, 0, 0], (0.3, 0.1)), ([0, 1, 1, 0], (0.5, 0.0))] { let a = pulled(shaped(all, 1.0, 1.5), how, by, 1.0, 1.5); assert!((((a[2] - a[0]) * 1.5) / (a[3] - a[1]) - 1.0).abs() < 0.01, "{how:?} {a:?}"); assert!(a.iter().all(|v| (-0.001..=1.001).contains(v))); }
        assert!(near(shaped(all, 1.0, 2.0), [0.25, 0.0, 0.75, 1.0]) && near(shaped(all, 16.0 / 9.0, 16.0 / 9.0), all));
    }
    #[test]
    fn cuts_the_right_part() {
        let data: Vec<u8> = (0..8 * 4).flat_map(|n| [n as u8, 0, 0, 255]).collect();
        let c = cut((8, 4, &data), [0.25, 0.5, 0.75, 1.0], 0).unwrap();
        assert_eq!((c.w, c.h, c.data.chunks(4).map(|p| p[0]).collect::<Vec<_>>()), (4, 2, vec![18, 19, 20, 21, 26, 27, 28, 29]));
        assert_eq!(cut((8, 4, &data), [0.99, 0.99, 1.0, 1.0], 0).map(|c| (c.w, c.h)), Some((1, 1)));
    }
}
