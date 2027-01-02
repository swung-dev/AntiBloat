//! A small picture of Spotify in a look, drawn by us, so that a look is seen before anything is changed.
use super::{dress::{self, Palette, light}, look::Look};
use crate::{sys::{apps, media}, ui::{draw::*, sign, win}};
use std::{cell::RefCell, collections::{BTreeMap, HashMap, HashSet}, path::PathBuf, rc::Rc};
use windows::Win32::{Foundation::HWND, System::Com::*};

/// Width all sizes here are meant for, height for its width, and the width of the real window
const WIDE: f32 = 316.0;
pub const SHAPE: f32 = 0.66;
const REAL: f32 = 1360.0;
const SONGS: [&str; 5] = ["Orange skies", "Slow morning", "Paper boats", "Long way home", "Northern lights"];
const HUES: [(u32, u32); 5] = [(0xFF7A1A, 0x7B2FF7), (0x2BC0E4, 0xEAECC6), (0xF9D976, 0xF39F86), (0x134E5E, 0x71B280), (0x5B247A, 0x1BCEDF)];
type Px = Vec<u32>;
/// A picture that was read beside the window
pub struct Read { name: String, p: Option<media::Pixels> }
pub struct Preview { covers: Vec<Rc<Image>>, art: Px, known: HashMap<String, Option<(usize, usize, Px)>>, asked: HashSet<String>, made: RefCell<BTreeMap<String, Rc<Image>>>, /** Asked for and not painted yet */ open: RefCell<Vec<(String, Look, f32, f32)>> }

fn mix(a: u32, b: u32, t: f32) -> u32 { Color(a, 1.0).mix(Color(b, 1.0), t).0 }
fn image(w: usize, h: usize, px: &[u32]) -> Rc<Image> { Rc::new(Image::new(w as u32, h as u32, px.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect())) }
const SIDE: usize = 96;
/// A cover for a song that does not exist: two colours and a sun
fn cover((a, b): (u32, u32)) -> Px {
    (0..SIDE * SIDE).map(|i| {
        let (x, y) = ((i % SIDE) as f32 / SIDE as f32, (i / SIDE) as f32 / SIDE as f32);
        let far = ((x - 0.62).powi(2) + (y - 0.4).powi(2)).sqrt();
        mix(mix(a, b, (x * 0.4 + y * 0.6).clamp(0.0, 1.0)), 0xFFFFFF, ((0.24 - far) * SIDE as f32 + 0.5).clamp(0.0, 1.0) * 0.55)
    }).collect()
}
/// As in style sheets: up is 0, and it turns to the right
fn gradient((w, h): (usize, usize), [a, b]: [u32; 2], turn: f32) -> Px {
    let (dx, dy) = (turn.to_radians().sin(), -turn.to_radians().cos());
    let long = (w as f32 * dx).abs() + (h as f32 * dy).abs();
    (0..w * h).map(|i| mix(a, b, (((i % w) as f32 - w as f32 / 2.0) * dx + ((i / w) as f32 - h as f32 / 2.0) * dy).mul_add(1.0 / long.max(1.0), 0.5).clamp(0.0, 1.0))).collect()
}
fn fitted((pw, ph, px): (usize, usize, &[u32]), (w, h): (usize, usize), fit: &str, ground: u32) -> Px {
    let (wide, high) = (pw as f32, ph as f32);
    let (ax, ay) = (w as f32 / wide, h as f32 / high);
    // Tiles are as large as in the real window
    let (sx, sy) = match fit { "stretch" => (ax, ay), "whole" => (ax.min(ay), ax.min(ay)), "tile" => (0.25, 0.25), _ => (ax.max(ay), ax.max(ay)) };
    (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let (x, y) = if fit == "tile" { ((x / sx) % wide, (y / sy) % high) } else { ((x - w as f32 / 2.0) / sx + wide / 2.0, (y - h as f32 / 2.0) / sy + high / 2.0) };
        if x < 0.0 || y < 0.0 || x >= wide || y >= high { ground } else { px[y as usize * pw + x as usize] }
    }).collect()
}
/// Three soft passes in both directions look like a real blur
fn soft(px: &[u32], w: usize, blur: f32) -> Px {
    let reach = (blur * 0.9).round() as usize;
    if reach == 0 || w == 0 { return px.to_vec(); }
    let h = px.len() / w;
    let mut o = px.to_vec();
    for _ in 0..3 { o = pass(&o, h, w, w, 1, reach); o = pass(&o, w, h, 1, w, reach); }
    o
}
/// One pass along lines: `next` leads from line to line, `step` along one of them
fn pass(px: &[u32], lines: usize, long: usize, next: usize, step: usize, reach: usize) -> Px {
    let mut o = vec![0; px.len()];
    let count = reach as u32 * 2 + 1;
    for line in 0..lines {
        let at = |i: isize| { let p = px[line * next + i.clamp(0, long as isize - 1) as usize * step]; [p >> 16 & 255, p >> 8 & 255, p & 255] };
        let mut sum = [0u32; 3];
        for i in -(reach as isize)..=reach as isize { for (s, p) in sum.iter_mut().zip(at(i)) { *s += p; } }
        for i in 0..long {
            o[line * next + i * step] = sum.iter().fold(0, |a, s| (a << 8) | ((s + count / 2) / count));
            let (old, new) = (at(i as isize - reach as isize), at(i as isize + reach as isize + 1));
            for n in 0..3 { sum[n] = sum[n] + new[n] - old[n]; }
        }
    }
    o
}

impl Preview {
    pub fn new() -> Preview { let l = HUES.map(cover); Preview { covers: l.iter().map(|p| image(SIDE, SIDE, p)).collect(), art: l[0].clone(), known: HashMap::new(), asked: HashSet::new(), made: RefCell::default(), open: RefCell::default() } }
    /// Reads the picture of a look, if it has one that is not known yet. `message` tells the window: w is a `Read`.
    pub fn ask(&mut self, k: &Look, me: HWND, message: u32) {
        let name = k.get("picture").to_string();
        if k.get("behind") != "my own" || name.is_empty() || !self.asked.insert(name.clone()) { return; }
        let (k, me) = (k.clone(), me.0 as isize);
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            // Windows makes a picture of films as well
            let p = dress::pictures(&k).first().and_then(|f| apps::picture_of(&format!("view:music:{}", f.display()), 480));
            win::post(HWND(me as _), message, Box::into_raw(Box::new(Read { name, p })) as usize, 0);
            unsafe { CoUninitialize(); }
        });
    }
    pub fn arrived(&mut self, r: Read) {
        let p = r.p.filter(|p| p.w > 0 && p.h > 0).map(|p| (p.w as usize, p.h as usize, p.data.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 0])).collect()));
        self.known.insert(r.name, p);
        self.made.borrow_mut().clear();
    }
    /// Another file may be there under the same name by now
    pub fn forget(&mut self, name: &str) { self.known.remove(name); self.asked.remove(name); self.made.borrow_mut().clear(); }
    /// The theme or the font of Hyper has changed
    pub fn fresh(&self) { self.made.borrow_mut().clear(); }

    fn behind(&self, k: &Look, p: &Palette, size: (usize, usize)) -> Option<Px> {
        let mut o = match k.get("behind") {
            "two colours" => gradient(size, dress::two(k), k.number("direction")),
            "the cover" => fitted((SIDE, SIDE, &self.art), size, "fill", p.page),
            "my own" => { let (w, h, px) = self.known.get(k.get("picture"))?.as_ref()?; fitted((*w, *h, px), size, k.get("fit"), p.page) }
            _ => return None,
        };
        if k.get("behind") != "two colours" { o = soft(&o, size.0, k.number("blur") * size.0 as f32 / REAL); }
        let (bright, full) = (k.number("brightness") / 100.0, k.number("colourfulness") / 100.0);
        for p in &mut o {
            let c = [16, 8, 0].map(|s| (*p >> s & 255) as f32);
            let grey = c[0] * 0.213 + c[1] * 0.715 + c[2] * 0.072;
            *p = c.iter().fold(0, |a, c| a << 8 | ((grey + (c - grey) * full) * bright).clamp(0.0, 255.0) as u32);
        }
        Some(o)
    }
    /// The picture for a width. Kept, because the window is drawn again with every move of the pointer. `None`: `next` makes it, so that a slow PC shows the window first.
    /// `now`: at once, unless it is the first one of all.
    pub fn picture(&self, k: &Look, w: f32, scale: f32, now: bool) -> Option<Rc<Image>> {
        let key = format!("{w} {scale} {}", k.text());
        if let Some(i) = self.made.borrow().get(&key) { return Some(i.clone()); }
        if now && !self.made.borrow().is_empty() { return Some(self.make(key, k, w, scale)); }
        let mut open = self.open.borrow_mut();
        if !open.iter().any(|o| o.0 == key) { open.push((key, k.clone(), w, scale)); }
        None
    }
    pub fn waits(&self) -> bool { !self.open.borrow().is_empty() }
    /// Makes one of those that are missing. `false`: there was none
    pub fn next(&self) -> bool {
        let mut open = self.open.borrow_mut();
        if open.is_empty() { return false; }
        let (key, k, w, scale) = open.remove(0);
        // What is still wanted by then is asked for again
        if open.len() > 30 { open.clear(); }
        drop(open);
        self.make(key, &k, w, scale);
        true
    }
    fn make(&self, key: String, k: &Look, w: f32, scale: f32) -> Rc<Image> {
        let (pw, ph) = ((w * scale).round() as i32, (w * SHAPE * scale).round() as i32);
        let mut s = Surface::default();
        s.size(pw, ph);
        // The one font that can be any font
        code_font(k.get("font"), true);
        s.draw(scale, |c| { c.clear(Color(0, 1.0)); self.draw(c, rect(0.0, 0.0, w, w * SHAPE), k, scale); });
        code_font("", true);
        let mut data = s.pixels();
        data.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let i = Rc::new(Image::new(pw as u32, ph as u32, data));
        s.free();
        let mut made = self.made.borrow_mut();
        if made.len() > 40 { made.clear(); }
        made.insert(key, i.clone());
        i
    }
    fn draw(&self, c: &Canvas, a: Rect, k: &Look, scale: f32) {
        let u = a.w / WIDE;
        let mut p = dress::palette(k);
        if k.is("accent from the cover") && !k.original() { p.accent = 0xE0559A; }
        let ink = |v: u32| Color(v, 1.0);
        let (round, gap) = (k.number("rounding") * 0.36 * u, (1.0 + k.number("gap") * 0.34) * u);
        let size = ((a.w * scale).round().max(1.0) as usize, (a.h * scale).round().max(1.0) as usize);
        let layers = self.behind(k, &p, size).map(|px| { let f = soft(&px, size.0, k.number("frosted") * size.0 as f32 / REAL); (image(size.0, size.1, &px), image(size.0, size.1, &f)) });
        let solid = if layers.is_some() { k.number("solid") / 100.0 } else { 1.0 };
        c.fill(a, ink(p.page));
        if let Some((sharp, _)) = &layers { c.image(sharp, a, 0.0, 1.0); }
        let edge = match k.get("edges") { "none" => None, "strong" => Some((1.5, 0.26)), "dashed" => Some((1.0, 0.36)), _ => Some((1.0, 0.09)) };
        let panel = |r: Rect, round: f32| {
            if let Some((_, frosted)) = layers.as_ref().filter(|_| solid < 1.0) { c.clipped(r.inset(round * 0.3), || c.image(frosted, a, 0.0, 1.0)); }
            c.round(r, round, ink(p.card).a(solid));
            if let Some((w, s)) = edge { c.edge(r, round, ink(p.ink).a(s), w); }
        };
        let around = |x: f32, y: f32, w: f32, h: f32| rect(x - w / 2.0, y - h / 2.0, w, h);
        let pill = |x: f32, y: f32, w: f32, h: f32, i: u32, s: f32| c.round(rect(x, y - h / 2.0, w, h), h / 2.0, ink(i).a(s));
        let corner = |side: f32| match k.get("covers") { "square" => 0.0, "round" => side / 2.0, _ => round.min(4.0 * u) };
        let art = |n: usize, r: Rect, round: f32| c.image(&self.covers[n % SONGS.len()], r, round, 1.0);

        let top = a.y + 15.0 * u;
        c.round(around(a.x + a.w * 0.5 - 52.0 * u, top, 15.0 * u, 15.0 * u), 7.5 * u, ink(p.card));
        c.round(around(a.x + a.w * 0.5 + 6.0 * u, top, 92.0 * u, 15.0 * u), 7.5 * u, ink(p.card));
        pill(a.x + a.w * 0.5 - 30.0 * u, top, 38.0 * u, 2.6 * u, p.quiet, 0.6);
        c.round(around(a.right() - 16.0 * u, top, 13.0 * u, 13.0 * u), 6.5 * u, ink(p.accent));

        let floats = k.get("player") == "floating";
        let player = 31.0 * u;
        let bottom = a.bottom() - player - if floats { 8.0 * u } else { 0.0 };
        let left = rect(a.x + gap, a.y + 29.0 * u, 74.0 * u, bottom - a.y - 29.0 * u);
        let main = rect(left.right() + gap, left.y, a.right() - left.right() - gap * 2.0, left.h);
        panel(left, round);
        panel(main, round);
        let step = 20.0 * u;
        for i in 0..((left.h - 6.0 * u) / step) as usize {
            let (y, side) = (left.y + 13.0 * u + i as f32 * step, 13.0 * u);
            art(i + 1, around(left.x + 12.0 * u, y, side, side), corner(side));
            pill(left.x + 23.0 * u, y - 3.0 * u, [36.0, 28.0, 40.0, 24.0, 32.0][i % 5] * u, 3.0 * u, p.ink, 0.85);
            pill(left.x + 23.0 * u, y + 3.0 * u, [20.0, 26.0, 18.0, 22.0, 16.0][i % 5] * u, 2.4 * u, p.quiet, 0.8);
        }
        let side = 46.0 * u;
        let big = rect(main.x + 10.0 * u, main.y + 10.0 * u, side, side);
        art(0, big, corner(side));
        let grown = k.number("size") / 100.0 * u;
        let style = |size: f32, weight: i32| Font(if k.get("font").is_empty() { Face::Text } else { Face::Mono }, size * grown, if k.is("thick") { 700 } else { weight });
        c.clipped(main, || {
            let x = big.right() + 9.0 * u;
            let w = main.right() - x - 4.0 * u;
            c.text("Late drive", rect(x, big.y, w, 30.0 * u), style(18.0, 700), ink(p.ink), Align::Left);
            c.text("Your playlist, 12 songs", rect(x, big.y + 26.0 * u, w - 26.0 * u, 14.0 * u), style(7.5, 400), ink(p.quiet), Align::Left);
            let play = around(main.right() - 18.0 * u, big.bottom() - 8.0 * u, 20.0 * u, 20.0 * u);
            c.round(play, 10.0 * u, ink(p.accent));
            c.glyph(sign::PLAY, play, 8.0 * u, ink(if light(p.accent) > 0.72 { 0 } else { 0xFFFFFF }));
            for (i, song) in SONGS.iter().enumerate() {
                let y = big.bottom() + 16.0 * u + i as f32 * 17.0 * u;
                if y + 8.0 * u > main.bottom() { break; }
                art(i, around(main.x + 16.0 * u, y, 12.0 * u, 12.0 * u), corner(12.0 * u));
                c.text(song, rect(main.x + 27.0 * u, y - 8.0 * u, main.w * 0.55 - 30.0 * u, 16.0 * u), style(8.0, 500), ink(if i == 0 { p.accent } else { p.ink }), Align::Left);
                pill(main.x + main.w * 0.57, y, [40.0, 30.0, 46.0, 34.0, 38.0][i] * u, 2.6 * u, p.quiet, 0.7);
                pill(main.right() - 24.0 * u, y, 12.0 * u, 2.6 * u, p.quiet, 0.7);
            }
        });
        let bar = if floats { rect(a.x + 12.0 * u, bottom + 3.0 * u, a.w - 24.0 * u, player - u) } else { rect(a.x, bottom, a.w, player) };
        if floats { panel(bar, (round * 1.3).min(bar.h / 2.0)); }
        let (y, side) = (bar.y + bar.h / 2.0, 19.0 * u);
        art(0, around(bar.x + 17.0 * u, y, side, side), if k.is("turning cover") { side / 2.0 } else { corner(side) });
        pill(bar.x + 32.0 * u, y - 3.0 * u, 34.0 * u, 3.0 * u, p.ink, 0.85);
        pill(bar.x + 32.0 * u, y + 3.5 * u, 22.0 * u, 2.4 * u, p.quiet, 0.8);
        let middle = bar.x + bar.w / 2.0;
        c.round(around(middle, y - 4.0 * u, 11.0 * u, 11.0 * u), 5.5 * u, ink(p.ink));
        pill(middle - 46.0 * u, y + 7.5 * u, 92.0 * u, 2.4 * u, p.quiet, 0.4);
        pill(middle - 46.0 * u, y + 7.5 * u, 38.0 * u, 2.4 * u, p.accent, 1.0);
        pill(bar.right() - 44.0 * u, y, 32.0 * u, 2.4 * u, p.quiet, 0.6);
    }
}
/// Paths that were dropped or chosen, one of them at a time
pub fn file_name(p: &str) -> String { PathBuf::from(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_blurs_and_runs_over() {
        let px: Px = vec![1, 2, 3, 4];
        let p = (2, 2, &px[..]);
        assert_eq!(fitted(p, (4, 2), "stretch", 9), [1, 1, 2, 2, 3, 3, 4, 4]);
        assert_eq!(fitted(p, (4, 2), "whole", 9), [9, 1, 2, 9, 9, 3, 4, 9]);
        assert!(!fitted(p, (4, 2), "fill", 9).contains(&9) && fitted(p, (3, 3), "tile", 9).iter().all(|p| *p != 9));
        assert_eq!(gradient((3, 1), [0, 0xFFFFFF], 90.0).iter().map(|p| p & 255).collect::<Vec<_>>().windows(2).filter(|w| w[0] < w[1]).count(), 2);
        let mut l = vec![0; 81];
        l[40] = 0xFFFFFF;
        let s = soft(&l, 9, 1.2);
        assert!(s.len() == 81 && s[40] & 255 < 255 && s[40] > s[41] && s[41] > 0 && soft(&l, 9, 0.0) == l && soft(&[7; 81], 9, 5.0) == [7; 81]);
    }
}
