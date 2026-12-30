//! A picture made of layers: how they lie on each other, what is selected, and every step back. Pixels are 0xAARRGGBB, colours not multiplied with their opacity.
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Area { Area { x, y, w, h } }
    pub fn between(a: (f32, f32), b: (f32, f32)) -> Area { let (x, y) = (a.0.min(b.0).floor() as i32, a.1.min(b.1).floor() as i32); Area { x, y, w: a.0.max(b.0).ceil() as i32 - x, h: a.1.max(b.1).ceil() as i32 - y } }
    pub fn empty(&self) -> bool { self.w <= 0 || self.h <= 0 }
    pub fn and(&self, o: Area) -> Area { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); Area { x, y, w: (self.x + self.w).min(o.x + o.w) - x, h: (self.y + self.h).min(o.y + o.h) - y } }
    pub fn or(&self, o: Area) -> Area {
        if self.empty() { return o; }
        if o.empty() { return *self; }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y)); Area { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y } }
    pub fn grow(&self, n: i32) -> Area { Area { x: self.x - n, y: self.y - n, w: self.w + 2 * n, h: self.h + 2 * n } }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode { #[default] Normal, Multiply, Screen, Overlay, Darken, Lighten, Dodge, Burn, Hard, Soft, Difference, Exclusion, Add, Subtract, Hue, Saturation, Colour, Light }
/// Name for the user, and the one in OpenRaster and in PSD
pub const MODES: [(Mode, &str, &str, &[u8; 4]); 18] = [
    (Mode::Normal, "Normal", "svg:src-over", b"norm"), (Mode::Multiply, "Multiply", "svg:multiply", b"mul "), (Mode::Screen, "Screen", "svg:screen", b"scrn"), (Mode::Overlay, "Overlay", "svg:overlay", b"over"), (Mode::Darken, "Darken", "svg:darken", b"dark"), (Mode::Lighten, "Lighten", "svg:lighten", b"lite"),
    (Mode::Dodge, "Colour dodge", "svg:color-dodge", b"div "), (Mode::Burn, "Colour burn", "svg:color-burn", b"idiv"), (Mode::Hard, "Hard light", "svg:hard-light", b"hLit"), (Mode::Soft, "Soft light", "svg:soft-light", b"sLit"), (Mode::Difference, "Difference", "svg:difference", b"diff"), (Mode::Exclusion, "Exclusion", "svg:exclusion", b"smud"),
    (Mode::Add, "Add", "svg:plus", b"lddg"), (Mode::Subtract, "Subtract", "krita:subtract", b"fsub"), (Mode::Hue, "Hue", "svg:hue", b"hue "), (Mode::Saturation, "Saturation", "svg:saturation", b"sat "), (Mode::Colour, "Colour", "svg:color", b"colr"), (Mode::Light, "Brightness", "svg:luminosity", b"lum "),
];
pub fn split(p: u32) -> [f32; 4] { [(p >> 16 & 255) as f32 / 255.0, (p >> 8 & 255) as f32 / 255.0, (p & 255) as f32 / 255.0, (p >> 24) as f32 / 255.0] }
pub fn join(c: [f32; 4]) -> u32 { let k = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; k(c[3]) << 24 | k(c[0]) << 16 | k(c[1]) << 8 | k(c[2]) }
pub fn light(c: [f32; 3]) -> f32 { 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] }
fn with_light(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - light(c);
    let c = c.map(|v| v + d);
    let (l, lo, hi) = (light(c), c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    c.map(|v| if lo < 0.0 { l + (v - l) * l / (l - lo).max(1e-6) } else { v }).map(|v| if hi > 1.0 { l + (v - l) * (1.0 - l) / (hi - l).max(1e-6) } else { v })
}
fn sat(c: [f32; 3]) -> f32 { c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) }
fn with_sat(c: [f32; 3], s: f32) -> [f32; 3] { let (lo, d) = (c[0].min(c[1]).min(c[2]), sat(c)); if d <= 0.0 { [0.0; 3] } else { c.map(|v| (v - lo) * s / d) } }
/// Colour of `s` on `b`, both opaque
fn mixed(m: Mode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let each = |f: fn(f32, f32) -> f32| [f(b[0], s[0]), f(b[1], s[1]), f(b[2], s[2])];
    let hard = |b: f32, s: f32| if s <= 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) };
    match m {
        Mode::Normal => s, Mode::Multiply => each(|b, s| b * s), Mode::Screen => each(|b, s| b + s - b * s), Mode::Overlay => [hard(s[0], b[0]), hard(s[1], b[1]), hard(s[2], b[2])], Mode::Hard => [hard(b[0], s[0]), hard(b[1], s[1]), hard(b[2], s[2])],
        Mode::Darken => each(f32::min), Mode::Lighten => each(f32::max), Mode::Dodge => each(|b, s| if b <= 0.0 { 0.0 } else if s >= 1.0 { 1.0 } else { (b / (1.0 - s)).min(1.0) }), Mode::Burn => each(|b, s| if b >= 1.0 { 1.0 } else if s <= 0.0 { 0.0 } else { 1.0 - ((1.0 - b) / s).min(1.0) }),
        Mode::Soft => each(|b, s| if s <= 0.5 { b - (1.0 - 2.0 * s) * b * (1.0 - b) } else { let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() }; b + (2.0 * s - 1.0) * (d - b) }),
        Mode::Difference => each(|b, s| (b - s).abs()), Mode::Exclusion => each(|b, s| b + s - 2.0 * b * s), Mode::Add => each(|b, s| (b + s).min(1.0)), Mode::Subtract => each(|b, s| (b - s).max(0.0)),
        Mode::Hue => with_light(with_sat(s, sat(b)), light(b)), Mode::Saturation => with_light(with_sat(b, sat(s)), light(b)), Mode::Colour => with_light(s, light(b)), Mode::Light => with_light(b, light(s)),
    }
}
/// `s` on `b`. `k`: opacity of the layer, 0 to 256.
pub fn over(b: u32, s: u32, k: u32, m: Mode) -> u32 {
    let sa = ((s >> 24) * k) >> 8;
    if sa == 0 { return b; }
    let ba = b >> 24;
    if m == Mode::Normal {
        if sa >= 255 { return s | 0xFF00_0000; }
        if ba == 0 { return s & 0xFF_FFFF | sa << 24; }
        let a = sa * 255 + ba * (255 - sa);
        let c = |n: u32| { let (x, y) = (s >> n & 255, b >> n & 255); (x * sa * 255 + y * ba * (255 - sa) + a / 2) / a };
        return ((a + 127) / 255) << 24 | c(16) << 16 | c(8) << 8 | c(0);
    }
    let (b, s, sa, ba) = (split(b), split(s), sa as f32 / 255.0, ba as f32 / 255.0);
    let x = mixed(m, [b[0], b[1], b[2]], [s[0], s[1], s[2]]);
    let a = sa + ba * (1.0 - sa);
    let c = |n: usize| (sa * (1.0 - ba) * s[n] + sa * ba * x[n] + (1.0 - sa) * ba * b[n]) / a;
    join([c(0), c(1), c(2), a])
}
/// Between two pixels, `k` from 0 to 255. What cannot be seen gives no colour.
pub fn between(a: u32, b: u32, k: u32) -> u32 {
    match k { 0 => return a, 255 => return b, _ => {} }
    let (wa, wb) = ((a >> 24) * (255 - k), (b >> 24) * k);
    let all = wa + wb;
    if all == 0 { return b & 0xFF_FFFF; }
    let c = |n: u32| ((a >> n & 255) * wa + (b >> n & 255) * wb + all / 2) / all;
    ((all + 127) / 255) << 24 | c(16) << 16 | c(8) << 8 | c(0)
}
/// Goes through lines on all cores, when it is worth it. `f` gets the number of the first line and its pixels.
pub fn lines<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if w == 0 || data.is_empty() { return; }
    let (h, n) = (data.len() / w, std::thread::available_parallelism().map_or(4, |n| n.get()).min(12));
    if data.len() < 90_000 || n < 2 { for (y, l) in data.chunks_mut(w).enumerate() { f(y, l); } return; }
    let part = h.div_ceil(n * 2).max(1);
    let next = std::sync::Mutex::new(data.chunks_mut(w * part).enumerate());
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| while let Some((k, c)) = { let mut g = next.lock().unwrap(); g.next() } { for (y, l) in c.chunks_mut(w).enumerate() { f(k * part + y, l); } }); });
}

#[derive(Clone)]
pub struct Layer { pub name: String, pub px: Arc<Vec<u32>>, pub seen: bool, /** 0 to 256 */ pub solid: u32, pub mode: Mode }
pub type Mask = Arc<Vec<u8>>;
#[derive(Clone)]
enum Step { /** Pixels of a layer as they were */ Px(usize, Area, Vec<u32>), All { w: usize, h: usize, layers: Vec<Layer>, at: usize, mask: Option<Mask> }, Mask(Option<Mask>) }
impl Step { fn size(&self) -> usize { match self { Step::Px(_, _, l) => l.len() * 4, Step::All { layers, .. } => layers.iter().map(|l| l.px.len() * 4 / Arc::strong_count(&l.px).max(1)).sum::<usize>() + 200, Step::Mask(m) => m.as_ref().map_or(0, |m| m.len()) } } }
/// More steps than this are forgotten
const STEPS: usize = 200;

pub struct Art {
    pub w: usize, pub h: usize, pub layers: Vec<Layer>, pub at: usize, pub mask: Option<Mask>,
    past: Vec<(&'static str, Step)>, future: Vec<(&'static str, Step)>, /** Bytes for steps back */ room: usize, /** The layer as it was before something that is still going on */ base: Option<Arc<Vec<u32>>>,
    /** All layers together */ pub all: Vec<u32>, /** Counts every change of what is seen */ pub turn: u32, /** `turn` when it was saved */ pub saved: u32,
}
impl Art {
    pub fn new(w: usize, h: usize, px: Vec<u32>) -> Art {
        assert_eq!(px.len(), w * h);
        let mut a = Art { w, h, layers: vec![Layer { name: "Background".into(), px: Arc::new(px), seen: true, solid: 256, mode: Mode::Normal }], at: 0, mask: None, past: vec![], future: vec![], room: (crate::debloat::facts::memory() / 16).clamp(128 << 20, 1 << 30) as usize, base: None, all: vec![], turn: 0, saved: 0 };
        a.compose(a.whole());
        (a.turn, a.saved) = (1, 1);
        a
    }
    pub fn of(w: usize, h: usize, layers: Vec<Layer>) -> Art { let mut a = Art::new(w, h, vec![0; w * h]); a.at = layers.len() - 1; a.layers = layers; a.compose(a.whole()); a.saved = a.turn; a }
    pub fn whole(&self) -> Area { Area::new(0, 0, self.w as i32, self.h as i32) }
    pub fn changed(&self) -> bool { self.turn != self.saved }
    pub fn layer(&self) -> &Layer { &self.layers[self.at] }

    /// Puts the layers together again in a part
    pub fn compose(&mut self, r: Area) {
        self.turn = self.turn.wrapping_add(1);
        self.all.resize(self.w * self.h, 0);
        let r = r.and(self.whole());
        if r.empty() { return; }
        let l: Vec<(&[u32], u32, Mode)> = self.layers.iter().filter(|l| l.seen && l.solid > 0).map(|l| (l.px.as_slice(), l.solid, l.mode)).collect();
        let (x, y, n, w) = (r.x as usize, r.y as usize, r.w as usize, self.w);
        lines(&mut self.all[y * w..(y + r.h as usize) * w], w, |k, out| {
            let out = &mut out[x..x + n];
            let from = (y + k) * w + x;
            match l.first() { Some((p, 256, Mode::Normal)) => out.copy_from_slice(&p[from..from + n]), Some((p, k, m)) => for (o, s) in out.iter_mut().zip(&p[from..]) { *o = over(0, *s, *k, *m); }, None => out.fill(0) }
            for (p, k, m) in l.iter().skip(1) { for (o, s) in out.iter_mut().zip(&p[from..from + n]) { if s >> 24 != 0 { *o = over(*o, *s, *k, *m); } } }
        });
    }

    // Steps back
    fn note(&mut self, name: &'static str, s: Step) {
        self.future.clear();
        self.past.push((name, s));
        let mut all: usize = self.past.iter().map(|p| p.1.size()).sum();
        while self.past.len() > 1 && (all > self.room || self.past.len() > STEPS) { all -= self.past.remove(0).1.size(); }
    }
    /// Before something that changes layers, size or order
    pub fn keep(&mut self, name: &'static str) { let s = self.state(); self.note(name, s); }
    fn state(&self) -> Step { Step::All { w: self.w, h: self.h, layers: self.layers.clone(), at: self.at, mask: self.mask.clone() } }
    /// Name of the last step and of the next one
    pub fn steps(&self) -> (Option<&'static str>, Option<&'static str>) { (self.past.last().map(|p| p.0), self.future.last().map(|p| p.0)) }
    pub fn back(&mut self) -> bool { self.cancel(); let Some((n, s)) = self.past.pop() else { return false }; let r = self.swap(s); self.future.push((n, r)); true }
    pub fn again(&mut self) -> bool { let Some((n, s)) = self.future.pop() else { return false }; let r = self.swap(s); self.past.push((n, r)); true }
    fn swap(&mut self, s: Step) -> Step {
        match s {
            Step::Px(n, r, l) => { let old = self.copy(n, r); let w = self.w; let px = Arc::make_mut(&mut self.layers[n].px); for y in 0..r.h as usize { let a = (r.y as usize + y) * w + r.x as usize; px[a..a + r.w as usize].copy_from_slice(&l[y * r.w as usize..][..r.w as usize]); } self.at = n; self.compose(r); Step::Px(n, r, old) }
            Step::Mask(m) => { self.turn += 1; Step::Mask(std::mem::replace(&mut self.mask, m)) }
            Step::All { w, h, layers, at, mask } => { let old = self.state(); (self.w, self.h, self.layers, self.at, self.mask) = (w, h, layers, at, mask); self.all = vec![0; w * h]; self.compose(self.whole()); old }
        }
    }
    pub fn copy(&self, n: usize, r: Area) -> Vec<u32> { let mut l = Vec::with_capacity((r.w * r.h) as usize); for y in r.y..r.y + r.h { let a = y as usize * self.w + r.x as usize; l.extend_from_slice(&self.layers[n].px[a..a + r.w as usize]); } l }

    // Something that takes a while, such as a stroke
    pub fn begin(&mut self) { if self.base.is_none() { self.base = Some(self.layers[self.at].px.clone()); } }
    pub fn base(&self) -> Option<Arc<Vec<u32>>> { self.base.clone() }
    /// Changes the chosen layer in a part. `f`: old pixel and its place. The selection is kept to.
    pub fn change(&mut self, r: Area, f: impl Fn(u32, usize, usize) -> u32 + Sync) {
        let r = r.and(self.whole());
        if r.empty() { return; }
        let base = self.base.clone().unwrap_or_else(|| self.layers[self.at].px.clone());
        let (w, mask, x, y) = (self.w, self.mask.clone(), r.x as usize, r.y as usize);
        let px = Arc::make_mut(&mut self.layers[self.at].px);
        lines(&mut px[y * w..(y + r.h as usize) * w], w, |k, out| for (i, o) in out[x..x + r.w as usize].iter_mut().enumerate() {
            let at = (y + k) * w + x + i;
            let m = mask.as_ref().map_or(255, |m| m[at]) as u32;
            let old = base[at];
            *o = if m == 0 { old } else { between(old, f(old, x + i, y + k), m) };
        });
        self.compose(r);
    }
    /// Puts a whole new layer in its place, within the selection
    pub fn put(&mut self, new: &[u32]) { let w = self.w; self.change(self.whole(), |_, x, y| new[y * w + x]); }
    /// `false`: nothing has changed
    pub fn done(&mut self, name: &'static str) -> bool {
        let Some(base) = self.base.take() else { return false };
        let new = &self.layers[self.at].px;
        if Arc::ptr_eq(&base, new) { return false; }
        // Only the part that is another one
        let w = self.w;
        let mut r = Area::default();
        for (y, (a, b)) in base.chunks_exact(w).zip(new.chunks_exact(w)).enumerate() { if a == b { continue; } let x0 = a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(0); let x1 = a.iter().zip(b).rposition(|(a, b)| a != b).unwrap_or(0); r = r.or(Area::new(x0 as i32, y as i32, (x1 - x0 + 1) as i32, 1)); }
        if r.empty() { return false; }
        let old: Vec<u32> = (r.y..r.y + r.h).flat_map(|y| base[y as usize * w + r.x as usize..][..r.w as usize].iter().copied()).collect();
        let n = self.at;
        self.note(name, Step::Px(n, r, old));
        true
    }
    /// What was changed since stays, and the step for it was noted before
    pub fn settle(&mut self) { self.base = None; }
    pub fn cancel(&mut self) { if let Some(b) = self.base.take() { let n = self.at; self.layers[n].px = b; self.compose(self.whole()); } }

    // Selection
    pub fn select(&mut self, m: Option<Vec<u8>>) { let m = m.filter(|m| m.iter().any(|v| *v > 0)); let old = std::mem::replace(&mut self.mask, m.map(Arc::new)); self.note("Selection", Step::Mask(old)); self.turn += 1; }
    /// What is selected, as small as it can be
    pub fn selected(&self) -> Area {
        let Some(m) = &self.mask else { return self.whole() };
        let mut r = Area::default();
        for (y, l) in m.chunks_exact(self.w).enumerate() { if let Some(a) = l.iter().position(|v| *v > 0) { let b = l.iter().rposition(|v| *v > 0).unwrap_or(a); r = r.or(Area::new(a as i32, y as i32, (b - a + 1) as i32, 1)); } }
        r
    }
    /// 0 new, 1 more, 2 less, 3 only both
    pub fn join(&self, new: Vec<u8>, how: u32) -> Vec<u8> { match (&self.mask, how) { (Some(m), 1) => m.iter().zip(&new).map(|(a, b)| *a.max(b)).collect(), (Some(m), 2) => m.iter().zip(&new).map(|(a, b)| (*a as u32 * (255 - *b as u32) / 255) as u8).collect(), (Some(m), 3) => m.iter().zip(&new).map(|(a, b)| *a.min(b)).collect(), (None, 2) => new.iter().map(|v| 255 - v).collect(), _ => new } }

    // Layers
    pub fn add(&mut self, name: String, px: Vec<u32>) { self.keep("New layer"); self.layers.insert(self.at + 1, Layer { name, px: Arc::new(px), seen: true, solid: 256, mode: Mode::Normal }); self.at += 1; self.compose(self.whole()); }
    pub fn twin(&mut self) { self.keep("Copy of a layer"); let mut l = self.layer().clone(); l.name = format!("{} copy", l.name); self.at += 1; self.layers.insert(self.at, l); self.compose(self.whole()); }
    pub fn remove(&mut self) -> bool { if self.layers.len() < 2 { return false; } self.keep("Layer deleted"); self.layers.remove(self.at); self.at = self.at.saturating_sub(1); self.compose(self.whole()); true }
    pub fn shift(&mut self, from: usize, to: usize) { if from == to || to >= self.layers.len() { return; } self.keep("Order of layers"); let l = self.layers.remove(from); self.layers.insert(to, l); self.at = to; self.compose(self.whole()); }
    /// Onto the one below
    pub fn merge(&mut self) -> bool {
        if self.at == 0 { return false; }
        self.keep("Layers merged");
        let up = self.layers.remove(self.at);
        self.at -= 1;
        let low = &mut self.layers[self.at];
        let k = low.solid;
        low.solid = 256;
        let w = self.w;
        lines(Arc::make_mut(&mut low.px).as_mut_slice(), w, |y, l| for (o, s) in l.iter_mut().zip(&up.px[y * w..]) { let b = if k < 256 { over(0, *o, k, Mode::Normal) } else { *o }; *o = if up.seen { over(b, *s, up.solid, up.mode) } else { b }; });
        self.compose(self.whole());
        true
    }
    pub fn flat(&mut self) { if self.layers.len() < 2 { return; } self.keep("All layers merged"); let mut l = self.layers[0].clone(); (l.px, l.seen, l.solid, l.mode) = (Arc::new(self.all.clone()), true, 256, Mode::Normal); (self.layers, self.at) = (vec![l], 0); self.compose(self.whole()); }

    // The whole picture
    /// Another size with what every pixel becomes: `f` gets a layer and gives its new pixels
    fn remade(&mut self, name: &'static str, w: usize, h: usize, f: impl Fn(&[u32]) -> Vec<u32>) {
        self.cancel();
        self.keep(name);
        for l in &mut self.layers { l.px = Arc::new(f(&l.px)); }
        if let Some(m) = &self.mask { let p: Vec<u32> = m.iter().map(|v| (*v as u32) << 24).collect(); let p = f(&p); self.mask = Some(Arc::new(p.iter().map(|v| (v >> 24) as u8).collect())); }
        (self.w, self.h) = (w, h);
        self.all = vec![0; w * h];
        self.compose(self.whole());
    }
    pub fn crop(&mut self, r: Area) { let r = r.and(self.whole()); if r.empty() || r == self.whole() { return; } let w = self.w; self.remade("Crop", r.w as usize, r.h as usize, |p| (r.y..r.y + r.h).flat_map(|y| p[y as usize * w + r.x as usize..][..r.w as usize].iter().copied()).collect()); self.mask = None; }
    /// `at`: where the old picture lies in the new one, 0 to 1 in both directions
    pub fn canvas(&mut self, w: usize, h: usize, at: (f32, f32)) {
        let (ow, oh) = (self.w as i32, self.h as i32);
        let (dx, dy) = (((w as i32 - ow) as f32 * at.0).round() as i32, ((h as i32 - oh) as f32 * at.1).round() as i32);
        self.remade("Size of the canvas", w, h, |p| (0..h as i32).flat_map(|y| (0..w as i32).map(move |x| (x - dx, y - dy))).map(|(x, y)| if x >= 0 && y >= 0 && x < ow && y < oh { p[(y * ow + x) as usize] } else { 0 }).collect());
    }
    pub fn resize(&mut self, w: usize, h: usize, smooth: bool) { let (ow, oh) = (self.w, self.h); self.remade("Another size", w, h, |p| scaled(p, ow, oh, w, h, smooth)); }
    /// 0 a quarter to the right, 1 to the left, 2 half, 3 left and right swapped, 4 up and down swapped
    pub fn turn(&mut self, how: u32) {
        let (w, h) = (self.w, self.h);
        let (nw, nh) = if how < 2 { (h, w) } else { (w, h) };
        self.remade(["Turned right", "Turned left", "Turned", "Flipped", "Flipped"][how.min(4) as usize], nw, nh, |p| (0..nh).flat_map(|y| (0..nw).map(move |x| (x, y))).map(|(x, y)| p[match how { 0 => (h - 1 - x) * w + y, 1 => x * w + w - 1 - y, 2 => (h - 1 - y) * w + w - 1 - x, 3 => y * w + w - 1 - x, _ => (h - 1 - y) * w + x }]).collect());
    }
}
/// Another size. Smaller ones take the mean of what falls on a pixel, larger ones go over softly.
pub fn scaled(p: &[u32], w: usize, h: usize, nw: usize, nh: usize, smooth: bool) -> Vec<u32> {
    let mut out = vec![0; nw * nh];
    let (kx, ky) = (w as f32 / nw as f32, h as f32 / nh as f32);
    lines(&mut out, nw, |y, l| for (x, o) in l.iter_mut().enumerate() {
        if !smooth { *o = p[((y as f32 + 0.5) * ky) as usize * w + ((x as f32 + 0.5) * kx) as usize]; continue; }
        let span = |n: usize, k: f32, most: usize| if k >= 1.0 { (n as f32 * k, (n + 1) as f32 * k) } else { let c = (n as f32 + 0.5) * k; ((c - 0.5).max(0.0), (c + 0.5).min(most as f32)) };
        let ((x0, x1), (y0, y1)) = (span(x, kx, w), span(y, ky, h));
        let (mut c, mut all) = ([0.0f32; 4], 0.0);
        for sy in y0 as usize..(y1.ceil() as usize).min(h) {
            let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
            for sx in x0 as usize..(x1.ceil() as usize).min(w) {
                let k = wy * (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                let q = p[sy * w + sx];
                let a = (q >> 24) as f32 * k;
                for (i, n) in [16, 8, 0].into_iter().enumerate() { c[i] += (q >> n & 255) as f32 * a; }
                (c[3], all) = (c[3] + a, all + k);
            }
        }
        *o = if c[3] <= 0.0 { 0 } else { ((c[3] / all + 0.5) as u32) << 24 | ((c[0] / c[3] + 0.5) as u32) << 16 | ((c[1] / c[3] + 0.5) as u32) << 8 | (c[2] / c[3] + 0.5) as u32 };
    });
    out
}
/// Colour between four pixels. Outside there is nothing.
pub fn sample(p: &[u32], w: usize, h: usize, x: f32, y: f32) -> u32 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (mut c, mut a) = ([0.0f32; 3], 0.0);
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (sx, sy) = (ix as i64 + dx, iy as i64 + dy);
        if k <= 0.0 || sx < 0 || sy < 0 || sx >= w as i64 || sy >= h as i64 { continue; }
        let q = p[sy as usize * w + sx as usize];
        let qa = (q >> 24) as f32 * k;
        for (i, n) in [16, 8, 0].into_iter().enumerate() { c[i] += (q >> n & 255) as f32 * qa; }
        a += qa;
    }
    if a < 0.5 { 0 } else { ((a + 0.5) as u32) << 24 | ((c[0] / a + 0.5) as u32) << 16 | ((c[1] / a + 0.5) as u32) << 8 | (c[2] / a + 0.5) as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: u32 = 0xFFFF0000;
    const BLUE: u32 = 0xFF0000FF;
    fn art(w: usize, h: usize) -> Art { Art::new(w, h, (0..w * h).map(|n| 0xFF000000 | n as u32).collect()) }
    #[test]
    fn layers_lie_on_each_other() {
        assert_eq!((over(BLUE, RED, 256, Mode::Normal), over(BLUE, RED, 0, Mode::Normal), over(0, 0x80FF0000, 256, Mode::Normal), over(BLUE, 0x80FF0000, 256, Mode::Normal)), (RED, BLUE, 0x80FF0000, 0xFF80007F));
        assert_eq!((over(0xFF808080, 0xFF808080, 256, Mode::Multiply), over(0xFF808080, 0xFF404040, 256, Mode::Add), over(0xFF102030, 0xFF302010, 256, Mode::Difference), over(0xFF808080, 0xFFFFFFFF, 256, Mode::Screen)), (0xFF404040, 0xFFC0C0C0, 0xFF200020, 0xFFFFFFFF));
        // Grey takes on a colour but keeps its brightness
        let c = split(over(0xFF808080, RED, 256, Mode::Colour));
        assert!((light([c[0], c[1], c[2]]) - 0.5).abs() < 0.02 && c[0] > c[1]);
        for (m, ..) in MODES { for s in [0u32, RED, 0x40123456, 0xFFFFFFFF, 0xFF000000] { let _ = over(0x80654321, s, 200, m); assert_eq!(over(RED, s & 0xFFFFFF, 256, m), RED, "{m:?}"); } }
        assert_eq!((between(RED, BLUE, 0), between(RED, BLUE, 255), between(RED, 0x000000FF, 128)), (RED, BLUE, 0x7FFF0000));
        let mut a = art(2, 1);
        a.add("x".into(), vec![RED, 0]);
        assert_eq!(a.all, [RED, 0xFF000001]);
        a.layers[1].solid = 128;
        a.compose(a.whole());
        assert_eq!(a.all[0], 0xFF7F0000);
        assert!(a.merge() && a.layers.len() == 1 && a.all[0] == 0xFF7F0000 && !a.merge() && !a.remove());
        assert!(a.back() && a.layers.len() == 2 && a.layers[1].solid == 128);
    }
    #[test]
    fn every_step_goes_back_and_forth() {
        let mut a = art(8, 6);
        let first = a.all.clone();
        a.begin();
        a.change(Area::new(2, 2, 3, 2), |_, _, _| RED);
        a.change(Area::new(6, 5, 20, 20), |_, _, _| BLUE);
        assert!(a.base().is_some() && a.done("Stroke") && !a.base().is_some() && a.changed());
        let second = a.all.clone();
        assert_eq!((a.all[2 * 8 + 2], a.all[5 * 8 + 7], a.all[0], a.steps()), (RED, BLUE, first[0], (Some("Stroke"), None)));
        a.select(Some((0..48).map(|n| if n % 8 < 4 { 255 } else { 0 }).collect()));
        assert_eq!(a.selected(), Area::new(0, 0, 4, 6));
        a.begin();
        a.change(a.whole(), |_, _, _| 0);
        a.done("Delete");
        assert_eq!((a.all[0], a.all[4]), (0, first[4]), "only what is selected");
        a.crop(Area::new(4, 0, 4, 6));
        assert_eq!((a.w, a.h, a.all.len()), (4, 6, 24));
        a.turn(0);
        a.resize(3, 3, true);
        a.canvas(5, 9, (0.5, 0.5));
        for _ in 0..6 { assert!(a.back()); }
        assert_eq!((a.w, a.all == second, a.mask.is_none()), (8, true, true));
        assert!(a.back() && a.all == first && !a.back() && a.again() && a.all == second);
        for _ in 0..6 { assert!(a.again()); }
        assert!((a.w, a.h) == (5, 9) && !a.again());
        // Something new ends the way forth
        a.back();
        a.begin();
        a.change(Area::new(0, 0, 1, 1), |_, _, _| RED);
        a.done("x");
        assert!(!a.again());
        a.begin();
        a.change(Area::new(0, 0, 3, 3), |_, _, _| BLUE);
        a.cancel();
        assert!(a.all[0] == RED && a.all[1] != BLUE);
        a.begin();
        assert!(!a.done("nothing"));
    }
    #[test]
    fn turns_and_sizes() {
        let p = |a: &Art| a.all.iter().map(|v| v & 255).collect::<Vec<_>>();
        for (how, want) in [(0, [3, 0, 4, 1, 5, 2]), (1, [2, 5, 1, 4, 0, 3]), (2, [5, 4, 3, 2, 1, 0]), (3, [2, 1, 0, 5, 4, 3]), (4, [3, 4, 5, 0, 1, 2])] { let mut a = art(3, 2); a.turn(how); assert_eq!(p(&a), want, "{how}"); }
        assert_eq!(scaled(&[0xFF000000, 0xFF640064, 0xFF640064, 0xFF0000C8], 2, 2, 1, 1, true), [0xFF320064]);
        // What cannot be seen gives no colour
        assert_eq!(scaled(&[RED, 0x0000FF00], 2, 1, 1, 1, true), [0x80FF0000]);
        assert!(scaled(&[RED; 6], 3, 2, 7, 5, true).iter().chain(&scaled(&[RED; 6], 3, 2, 2, 9, false)).all(|p| *p == RED));
        assert_eq!((sample(&[RED, BLUE], 2, 1, 0.5, 0.5), sample(&[RED, BLUE], 2, 1, 1.0, 0.5), sample(&[RED], 1, 1, -4.0, 0.0)), (RED, 0xFF800080, 0));
        let mut a = art(300, 400);
        a.begin();
        a.put(&vec![RED; 120_000]);
        a.done("all");
        assert!(a.all.iter().all(|p| *p == RED), "on all cores");
        a.select(Some(vec![0; 120_000]));
        assert!(a.mask.is_none());
        assert_eq!(a.join(vec![255; 2], 2), [0, 0]);
    }
}
