//! Cropping and comparing. Always writes a copy.
use super::{paint::Kit, *};

/// `area`: crop in relative units. `ratio`: 0 is free. `size`: longest side of the output, 0 keeps it.
pub struct Trim { pub area: [f32; 4], pub ratio: usize, pub size: usize, /** Edges being dragged, and the last position */ pub held: Option<([i8; 4], (f32, f32), [f32; 4])>, pub saves: bool }
pub const RATIOS: [(&str, f32); 6] = [("Free", 0.0), ("1:1", 1.0), ("4:3", 4.0 / 3.0), ("3:2", 1.5), ("16:9", 16.0 / 9.0), ("9:16", 9.0 / 16.0)];
pub const SIZES: [(&str, u32); 4] = [("Full size", 0), ("2560", 2560), ("1920", 1920), ("1080", 1080)];
/// `line`: position of the divider, 0 to 1
pub struct Pair { pub path: PathBuf, pub shot: Option<Rc<Shot>>, pub beside: bool, pub line: f32 }

/// Smallest side of an area
pub(super) const LEAST: f32 = 0.02;
/// Moves edges and keeps the aspect ratio. `how`: which edges move. `wide`: aspect ratio of the picture.
pub(super) fn pulled(was: [f32; 4], how: [i8; 4], (dx, dy): (f32, f32), ratio: f32, wide: f32) -> [f32; 4] {
    let [mut l, mut t, mut r, mut b] = was;
    if how == [1; 4] { let (dx, dy) = (dx.min(1.0 - r).max(-l), dy.min(1.0 - b).max(-t)); return [l + dx, t + dy, r + dx, b + dy]; }
    if how[0] == 1 { l = (l + dx).min(r - LEAST).max(0.0); }
    if how[2] == 1 { r = (r + dx).max(l + LEAST).min(1.0); }
    if how[1] == 1 { t = (t + dy).min(b - LEAST).max(0.0); }
    if how[3] == 1 { b = (b + dy).max(t + LEAST).min(1.0); }
    if ratio > 0.0 {
        let k = wide / ratio;
        let (mut w, mut h) = (r - l, b - t);
        if how[0] + how[2] == 0 { w = h / k; } else { h = w * k; }
        // Limited by the space on the moving side
        let (rw, rh) = (if how[0] == 1 { r } else { 1.0 - l }, if how[1] == 1 { b } else { 1.0 - t });
        let z = (rw / w).min(rh / h).min(1.0);
        (w, h) = (w * z, h * z);
        if how[0] == 1 { l = r - w; } else { r = l + w; }
        if how[1] == 1 { t = b - h; } else { b = t + h; }
    }
    [l, t, r, b]
}
/// Edges of `r` under the pointer. All four: move it.
pub(super) fn under(r: Rect, at: (f32, f32)) -> Option<[i8; 4]> {
    let near = |a: f32, b: f32| (a - b).abs() < 11.0;
    if at.0 < r.x - 11.0 || at.0 > r.right() + 11.0 || at.1 < r.y - 11.0 || at.1 > r.bottom() + 11.0 { return None; }
    let (l, t) = (near(at.0, r.x), near(at.1, r.y));
    let e = [l, t, !l && near(at.0, r.right()), !t && near(at.1, r.bottom())].map(|b| b as i8);
    Some(if e == [0; 4] { [1; 4] } else { e })
}
pub(super) fn arrows(e: [i8; 4]) -> PCWSTR { match e { [1, 1, 1, 1] => IDC_SIZEALL, [1, 1, 0, 0] | [0, 0, 1, 1] => IDC_SIZENWSE, [0, 1, 1, 0] | [1, 0, 0, 1] => IDC_SIZENESW, [_, 0, _, 0] => IDC_SIZEWE, _ => IDC_SIZENS } }
/// Largest centred area with this ratio
fn shaped(a: [f32; 4], ratio: f32, wide: f32) -> [f32; 4] {
    if ratio <= 0.0 { return a; }
    let (w, h) = (a[2] - a[0], a[3] - a[1]);
    let k = wide / ratio;
    let (nw, nh) = if w * k <= h { (w, w * k) } else { (h / k, h) };
    let (x, y) = ((a[0] + a[2] - nw) / 2.0, (a[1] + a[3] - nh) / 2.0);
    [x, y, x + nw, y + nh]
}
/// Copy, or why there is none. `None`: it waits, see `waiting`.
pub(super) type Cut = Result<Option<PathBuf>, String>;
impl Viewer {
    pub(super) fn trim_begin(&mut self) { if self.shot.as_ref().is_some_and(|s| !s.moves) && self.pair.is_none() { self.trim = Some(Trim { area: [0.0, 0.0, 1.0, 1.0], ratio: 0, size: 0, held: None, saves: false }); (self.zoom, self.slides) = (None, false); self.sharpen_soon(); self.paint(); } else { self.say("Only a single picture can be cut"); } }
    fn wide(&self) -> f32 { self.shot.as_ref().map_or(1.0, |s| s.real.0 as f32 / s.real.1.max(1) as f32) }
    fn trim_rect(&self, t: &Trim) -> Rect { let l = self.lies(); rect(l.x + l.w * t.area[0], l.y + l.h * t.area[1], l.w * (t.area[2] - t.area[0]), l.h * (t.area[3] - t.area[1])) }
    /// Edges under the pointer. All four: move the area.
    pub(super) fn trim_edges(&self, at: (f32, f32)) -> Option<[i8; 4]> {
        under(self.trim_rect(self.trim.as_ref()?), at)
    }
    /// `true`: handled
    pub(super) fn trim_point(&mut self, m: u32, at: (f32, f32)) -> bool {
        let (edges, wide, l) = (self.trim_edges(at), self.wide(), self.lies());
        let Some(t) = self.trim.as_mut().filter(|t| !t.saves) else { return false };
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let Some(e) = edges else { return false }; t.held = Some((e, at, t.area)); unsafe { SetCapture(self.me); } }
            WM_MOUSEMOVE => { let Some((e, from, was)) = t.held else { return false }; t.area = pulled(was, e, ((at.0 - from.0) / l.w.max(1.0), (at.1 - from.1) / l.h.max(1.0)), RATIOS[t.ratio].1, wide); self.paint(); }
            WM_LBUTTONUP => { if t.held.take().is_none() { return false; }
                unsafe { let _ = ReleaseCapture(); } }
            _ => return false,
        }
        true
    }
    /// Arrows move the area by a hundredth, with Shift its lower right corner
    pub(super) fn trim_key(&mut self, k: VIRTUAL_KEY, size: bool) {
        let wide = self.wide();
        let Some(t) = self.trim.as_mut().filter(|t| !t.saves) else { return };
        let by = match k { VK_LEFT => (-0.01, 0.0), VK_RIGHT => (0.01, 0.0), VK_UP => (0.0, -0.01), _ => (0.0, 0.01) };
        let how = if !size { [1; 4] } else if by.1 == 0.0 { [0, 0, 1, 0] } else { [0, 0, 0, 1] };
        t.area = pulled(t.area, how, by, RATIOS[t.ratio].1, wide);
        self.paint();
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
                let (me, turn, of) = (self.me.0 as isize, s.turn, self.turn);
                // From the file, with all of its pixels. What is here is as large as the screen needs it.
                std::thread::spawn(move || {
                    unsafe { let _ = OleInitialize(None); }
                    let c = picture::part(&p, turn, a, most);
                    let r: Cut = c.and_then(|c| waiting::put(&to, |to| picture::save((c.w, c.h, &c.data), to)).map_err(|e| e.message().trim().to_string()));
                    win::post(HWND(me as _), CUT, Box::into_raw(Box::new(r)) as usize, of as isize);
                });
            }
            _ => {}
        }
        self.sharpen_soon();
        self.paint();
    }
    /// `turn`: the picture it was made of
    pub(super) fn trim_done(&mut self, r: Cut, turn: usize) {
        let here = turn == self.turn;
        if here { self.trim = None; }
        match r {
            // Insert the copy next to the original and show it
            Ok(Some(to)) if here => { let n = self.at + 1; self.list.insert(n.min(self.list.len()), to); self.show(n); self.say("Saved as a copy, without date, place and camera"); }
            Ok(Some(_)) => self.say("The copy is saved"),
            Ok(None) => self.say_blocked(),
            Err(e) => { crate::log(&format!("cut: {e}")); self.say(&format!("The copy could not be saved: {e}")); }
        }
        self.sharpen_soon();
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
    pub(super) fn paint_trim_bar(&self, k: &Kit, r: Rect) {
        let Some(tr) = &self.trim else { return };
        let y = r.y + (r.h - 28.0) / 2.0;
        let chip = |s: &str, x: f32, on: bool, h: Hit| k.chip(s, x, y, on, h);
        let mut x = r.x + 10.0;
        let end = r.right() - 178.0;
        for (n, s) in RATIOS.iter().enumerate() { if x > end - 40.0 { break; } x = chip(s.0, x, tr.ratio == n, Hit::Ratio(n)); }
        x += 12.0;
        for (n, s) in SIZES.iter().enumerate() { if x + width(s.0, medium(12.0)) + 20.0 > end { break; } x = chip(s.0, x, tr.size == n, Hit::Size(n)); }
        chip("Cancel", r.right() - 172.0, false, Hit::Cancel);
        if tr.saves { k.c.text("Saving", rect(r.right() - 106.0, y, 96.0, 28.0), medium(12.0), k.t.ash, Align::Center); } else { chip("Save a copy", r.right() - 106.0, true, Hit::Save); }
    }

    pub(super) fn pair_begin(&mut self) {
        if self.pair.take().is_some() { return self.paint(); }
        let n = self.list.len();
        let next = (1..n).map(|d| self.list[(self.at + d) % n].clone()).find(|p| kind(p) == Some(Kind::Picture));
        let (Some(p), Some(_)) = (next, &self.shot) else { return self.say("There is no second picture here") };
        let shot = self.kept.iter().find(|k| k.0 == p).map(|k| k.1.clone());
        if shot.is_none() { let _ = self.to.send(Want::Ahead(p.clone(), self.turn, self.room_for())); }
        self.pair = Some(Pair { path: p, shot, beside: false, line: 0.5 });
        self.say("Drag the line. B puts them side by side, Esc ends");
    }
    pub(super) fn pair_go(&mut self, by: isize) {
        let n = self.list.len() as isize;
        let Some(p) = &self.pair else { return };
        let at = self.list.iter().position(|x| *x == p.path).unwrap_or(0) as isize;
        let Some(new) = (1..n).map(|d| self.list[(at + by * d).rem_euclid(n) as usize].clone()).find(|x| kind(x) == Some(Kind::Picture) && x != self.path()) else { return };
        let shot = self.kept.iter().find(|k| k.0 == new).map(|k| k.1.clone());
        if shot.is_none() { let _ = self.to.send(Want::Ahead(new.clone(), self.turn, self.room_for())); }
        if let Some(p) = &mut self.pair { (p.path, p.shot) = (new, shot); }
        self.sharpen_soon();
        self.paint();
    }
    pub(super) fn pair_loaded(&mut self) { let l = self.kept.clone(); if let Some(p) = &mut self.pair && let Some(k) = l.iter().find(|k| k.0 == p.path) { p.shot = Some(k.1.clone()); self.paint(); } }
    pub(super) fn paint_pair(&self, k: &Kit) {
        let (Some(p), Some(a)) = (&self.pair, &self.shot) else { return };
        let (c, r, l) = (k.c, self.inner(), self.lies());
        let white = Color(0xFFFFFF, 1.0);
        let name = |f: &Path| f.file_name().unwrap_or_default().to_string_lossy().to_string();
        let tag = |s: String, x: f32, right: bool| { let w = (width(&s, medium(12.0)) + 18.0).min(r.w / 2.0 - 16.0); let b = rect(if right { x - w } else { x }, r.y + 8.0, w, 24.0); c.round(b, 7.0, Color(0, 0.66)); c.text(&s, rect(b.x + 9.0, b.y, w - 16.0, b.h), medium(12.0), white, Align::Left); };
        let img = |s: &Shot, r: Rect| c.image(&s.pic, r, 0.0, 1.0);
        let bg = k.t.back.a(1.0);
        if p.beside {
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
        // The second picture is clipped at the divider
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
        for (how, by) in [([0, 0, 1, 0], (-0.4, 0.0)), ([0, 0, 0, 1], (0.0, -0.3)), ([1, 1, 0, 0], (0.3, 0.1)), ([0, 1, 1, 0], (0.5, 0.0))] { let a = pulled(shaped(all, 1.0, 1.5), how, by, 1.0, 1.5); assert!((((a[2] - a[0]) * 1.5) / (a[3] - a[1]) - 1.0).abs() < 0.01, "{how:?} {a:?}"); assert!(a.iter().all(|v| (-0.001..=1.001).contains(v))); }
        for a in [[0.99, 0.0, 1.0, 1.0], [0.0, 0.0, 0.001, 0.001], [0.98, 0.98, 1.0, 1.0]] { for how in [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1], [1; 4]] { for by in [-2.0, 0.0, 2.0] { let p = pulled(a, how, (by, by), 0.0, 1.5); assert!(p.iter().all(|v| (0.0..=1.0).contains(v)), "{a:?} {how:?} {by}: {p:?}"); } } }
        assert!(near(shaped(all, 1.0, 2.0), [0.25, 0.0, 0.75, 1.0]) && near(shaped(all, 16.0 / 9.0, 16.0 / 9.0), all));
    }
}
