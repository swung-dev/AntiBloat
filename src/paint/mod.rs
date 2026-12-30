//! BloatPaint: pictures with layers. Each window is its own process with one picture.
mod art;
mod effects;
mod files;
mod page;
mod tools;
mod work;
#[cfg(test)]
mod tests;

use crate::{
    config::{self, Painter, cfg}, files::ops,
    shell::{self, menu::{self, Item, item, line}, sh},
    ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, kit::{self, Kit}, sign, theme, win::{self, DONE, View}},
};
use art::{Area, Art, MODES, Mode};
use effects::{EFFECTS, GROUPS, Pic, from_hsv, to_hsv};
use std::{path::{Path, PathBuf}, sync::Arc};
use tools::{Float, Stroke};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Com::*, Ole::OleInitialize}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};

const COOKED: u32 = win::APP + 170; // w: Box<(turn, pixels)>
const CHOSE: u32 = win::APP + 171; // w: Box<(PathBuf, saves)>
const TOAST: usize = 2;
const TOP: f32 = 40.0;
/// Settings of the tool
const BAR: f32 = 42.0;
const LOW: f32 = 26.0;
const SIDE: f32 = 236.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Move, Hand, Zoom, Box, Oval, Lasso, Wand, Crop, Brush, Pencil, Eraser, Fill, Gradient, Picker, Clone, Blur, Lighten, Darken, Shape, Line, Text }
/// Name and key
pub const TOOLS: [(Tool, &str, char); 21] = [
    (Tool::Move, "Move", 'M'), (Tool::Hand, "Look around", 'H'), (Tool::Box, "Select a rectangle", 'S'), (Tool::Oval, "Select an ellipse", 'D'), (Tool::Lasso, "Select by hand", 'L'), (Tool::Wand, "Select what is alike", 'W'), (Tool::Crop, "Crop", 'R'), (Tool::Picker, "Take a colour", 'K'),
    (Tool::Brush, "Brush", 'B'), (Tool::Pencil, "Pencil", 'P'), (Tool::Eraser, "Eraser", 'E'), (Tool::Fill, "Fill", 'F'), (Tool::Gradient, "Gradient", 'G'), (Tool::Clone, "Copy from another place", 'C'), (Tool::Blur, "Blur", 'U'), (Tool::Lighten, "Lighten", 'J'), (Tool::Darken, "Darken", 'N'),
    (Tool::Shape, "Shape", 'O'), (Tool::Line, "Line and arrow", 'I'), (Tool::Text, "Text", 'T'), (Tool::Zoom, "Zoom", 'Z'),
];
const SHAPES: [&str; 8] = ["Rectangle", "Ellipse", "Triangle", "Diamond", "Star", "Hexagon", "Heart", "Speech"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Min, Max, Close, Menu(usize), Tool(usize), View, Back, Again, /** A slider: 0 size, 1 hardness, 2 opacity, 3 tolerance, 4 corners, 5 letters, 6 opacity of the layer, 7 hue, 8 field, 9 opacity of the colour, from 20 on those of an effect */ Slide(usize),
    /** A choice of the tool, and which */ Pick(usize, u32), Tick(usize), Font, /** First or second colour */ Colour(usize), Swap, Swatch(usize), Hex, Layer(usize), Eye(usize), New, Twin, Down, Bin, Mode, Zoom, Fit, Yes, No, Skip, Line(usize), Lock, Anchor(usize), Other,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip { Inside, /** Corners and sides, -1 to 1 */ Side(f32, f32), Turn }
enum Drag {
    Pan((f32, f32), (f32, f32)), Stroke(Stroke, u32), /** Start. Boxes, ovals, crops, gradients, shapes and lines */ From((f32, f32), bool), Lasso(Vec<(f32, f32)>), Float(Grip, (f32, f32), Float), Slide(usize), Layer(usize, f32, bool), Words((f32, f32), (f32, f32)), Pick,
}
/// Text that is being written
struct Words { s: String, /** In UTF-16 */ at: usize, place: (f32, f32), last: Area }
struct Cook { n: usize, knobs: Vec<f32>, turn: u32, busy: bool, stale: bool }
enum What { New, Size, Canvas, Name(usize), /** Changes would be lost: 0 close, 1 open another, 2 a new one */ Lose(u32), Hex }
struct Sheet { what: What, f: [Field; 2], at: usize, lock: bool, /** Smooth, or white instead of transparent */ tick: bool, anchor: usize }

struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, over: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, toast: Option<String>, pointer: (f32, f32),
    art: Art, path: Option<PathBuf>, tool: Tool, /** Tool before the space bar or the wheel */ was: Option<Tool>, colours: [u32; 2], chosen: usize, hsv: [f32; 3], zoom: f32, mid: (f32, f32), fits: bool, o: Painter,
    drag: Option<Drag>, float: Option<Float>, words: Option<Words>, cook: Option<Cook>, sheet: Option<Sheet>, /** Part of the crop that waits for Enter */ crop: Option<Area>, /** Where the clone takes from, and how far away that is */ from: Option<((f32, f32), Option<(f32, f32)>)>, blurred: Option<Arc<Vec<u32>>>, prev: Area, scroll: Glide, then: Option<PathBuf>, turns: u32, high: u16, /** The file that is chosen becomes a layer */ brings: bool, /** Last effect and its numbers */ latest: Option<(usize, Vec<f32>)>,
}

fn keep(f: impl FnOnce(&mut Painter)) { config::change(|c| f(&mut c.paint)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }
/// For printing: all layers together, nothing shines through
pub fn flat(p: &Path) -> Result<(usize, usize, Vec<u32>), String> { files::open(p).map(|a| (a.w, a.h, a.all)) }
pub use tools::loosen;
pub fn over_white(v: u32) -> u32 { art::over(0xFFFF_FFFF, v, 256, Mode::Normal) }
/// Kinds that nothing else here opens
pub fn ours(p: &Path) -> bool { p.extension().is_some_and(|e| ["ora", "psd", "psb"].iter().any(|x| e.eq_ignore_ascii_case(x))) }
pub fn edits(p: &Path) -> bool { ours(p) || crate::viewer::kind(p) == Some(crate::viewer::Kind::Picture) }

pub fn run(path: &str) {
    unsafe { let _ = OleInitialize(None); }
    let p = PathBuf::from(path.trim_matches('"'));
    let (art, path, says) = if path.is_empty() { (blank(1280, 720, true), None, None) } else { match files::open(&p) { Ok(a) => (a, Some(p), None), Err(e) => (blank(1280, 720, true), None, Some(e)) } };
    let Ok(h) = made(art, path, 0.0).inspect_err(|e| crate::log(&format!("paint: {e}"))) else { return };
    unsafe { DragAcceptFiles(h, true); let _ = ShowWindow(h, if cfg().paint.window.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    if let Some(s) = says { with(h, |v| v.say(s)); }
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
fn blank(w: usize, h: usize, white: bool) -> Art { Art::new(w, h, vec![if white { 0xFFFFFFFF } else { 0 }; w * h]) }
/// `scale`: only for tests, 0 uses the screen's
fn made(art: Art, path: Option<PathBuf>, scale: f32) -> windows::core::Result<HWND> {
    let c = cfg();
    let (s, place) = kit::place(c.paint.window, (1180.0, 760.0), (720.0, 480.0), scale);
    let v = Window {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), over: Surface::default(), hots: vec![], hover: None, active: true, toast: None, pointer: (0.0, 0.0),
        art, path, tool: Tool::Brush, was: None, colours: [0xFF000000, 0xFFFFFFFF], chosen: 0, hsv: [0.0; 3], zoom: 1.0, mid: (0.0, 0.0), fits: true, o: c.paint.clone(),
        drag: None, float: None, words: None, cook: None, sheet: None, crop: None, from: None, blurred: None, prev: Area::default(), scroll: Glide::at(0.0), then: None, turns: 0, high: 0, brings: false, latest: None,
    };
    let (h, v) = win::open(v, win::Style { class: "AntiBloat.Paint", title: "BloatPaint", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h);
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    let mut v = v.borrow_mut();
    v.resize();
    v.name();
    v.paint();
    Ok(h)
}

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
        if self.fits { self.fit(); }
    }
    /// Two columns of tools when the window is low
    fn rail(&self) -> f32 { if self.h - TOP - BAR - LOW < TOOLS.len() as f32 * 30.0 + 12.0 { 74.0 } else { 44.0 } }
    fn view(&self) -> Rect { let x = self.rail(); rect(x, TOP + BAR, (self.w - x - SIDE).max(40.0), (self.h - TOP - BAR - LOW).max(40.0)) }
    /// The same in pixels of the window
    fn room(&self) -> Area { let (r, k) = (self.view(), self.scale); let (x, y) = ((r.x * k).round() as i32, (r.y * k).round() as i32); Area::new(x, y, (r.right() * k).round() as i32 - x, (r.bottom() * k).round() as i32 - y).and(Area::new(0, 0, (self.w * k).round() as i32, (self.h * k).round() as i32)) }
    fn fit(&mut self) { let r = self.room(); self.zoom = ((r.w as f32 - 40.0) / self.art.w as f32).min((r.h as f32 - 40.0) / self.art.h as f32).clamp(0.01, 1.0); self.mid = (self.art.w as f32 / 2.0, self.art.h as f32 / 2.0); self.fits = true; }
    /// From a point of the window to one of the picture
    fn on(&self, at: (f32, f32)) -> (f32, f32) { let r = self.room(); (self.mid.0 + (at.0 * self.scale - r.x as f32 - r.w as f32 / 2.0) / self.zoom, self.mid.1 + (at.1 * self.scale - r.y as f32 - r.h as f32 / 2.0) / self.zoom) }
    fn off(&self, p: (f32, f32)) -> (f32, f32) { let r = self.room(); ((((p.0 - self.mid.0) * self.zoom + r.x as f32 + r.w as f32 / 2.0) / self.scale), (((p.1 - self.mid.1) * self.zoom + r.y as f32 + r.h as f32 / 2.0) / self.scale)) }
    /// `at`: the point of the window that stays where it is
    fn zoom_to(&mut self, z: f32, at: (f32, f32)) {
        let p = self.on(at);
        self.zoom = z.clamp(0.02, 64.0);
        let q = self.on(at);
        self.mid = (self.mid.0 + p.0 - q.0, self.mid.1 + p.1 - q.1);
        self.fits = false;
        self.hold();
        self.paint();
    }
    /// Some of the picture can always be seen
    fn hold(&mut self) { let (w, h) = (self.art.w as f32, self.art.h as f32); self.mid = (self.mid.0.clamp(0.0, w), self.mid.1.clamp(0.0, h)); }
    fn name(&self) { let n = self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string()); unsafe { let _ = SetWindowTextW(self.me, &HSTRING::from(format!("{n} - BloatPaint"))); } }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 3600); self.paint(); }
    fn colour(&self) -> u32 { self.colours[self.chosen] }
    fn set_colour(&mut self, c: u32) { self.colours[self.chosen] = c; let h = to_hsv(c); self.hsv = [if h[1] > 0.0 { h[0] } else { self.hsv[0] }, h[1], h[2]]; if self.words.is_some() { self.write(); } }

    /// Whatever is still open is done: a piece, a text, an effect, a crop
    fn finish(&mut self) {
        if self.float.take().is_some() { self.art.settle(); }
        if self.words.take().is_some() { self.art.done("Text"); Field::beat(self.me, false); }
        if self.cook.take().is_some() { self.art.done("Effect"); }
        self.crop = None;
        self.prev = Area::default();
    }
    /// The same, but undone
    fn leave(&mut self) -> bool {
        if self.float.take().is_some() { self.art.settle(); self.art.back(); return true; }
        if self.words.take().is_some() { self.art.cancel(); Field::beat(self.me, false); return true; }
        if self.cook.take().is_some() { self.art.cancel(); return true; }
        self.crop.take().is_some()
    }

    // Files
    /// `true`: it can go on. Otherwise somebody has to say what becomes of the changes.
    fn safe(&mut self, then: u32) -> bool { self.finish(); if !self.art.changed() { return true; } self.sheet = Some(Sheet::new(What::Lose(then), "", "")); self.paint(); false }
    fn take(&mut self, p: PathBuf) {
        match files::open(&p) { Ok(a) => { (self.art, self.path) = (a, Some(p)); (self.from, self.blurred) = (None, None); self.fit(); self.name(); self.paint(); } Err(e) => self.say(e) }
    }
    fn fresh(&mut self, w: usize, h: usize, white: bool) { (self.art, self.path, self.from) = (blank(w, h, white), None, None); self.fit(); self.name(); self.paint(); }
    fn save(&mut self, other: bool) {
        self.finish();
        // Layers would be lost in a file that has none
        let to = self.path.clone().filter(|p| !other && (files::layered(p) || self.art.layers.len() == 1) && !["psd", "psb", "gif", "webp", "ico", "heic", "avif"].iter().any(|e| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e))));
        match to { Some(p) => self.write_to(p), None => choose(self.me, true, self.path.clone(), self.art.layers.len() > 1) }
    }
    fn print(&mut self) { self.finish(); let name = self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string()); match crate::viewer::picture::packed((self.art.w, self.art.h, &self.art.all), "png", 1.0) { Ok(b) => crate::print::give(&name, 4, b, true), Err(e) => self.say(e.message()) } }
    fn write_to(&mut self, p: PathBuf) {
        match files::save(&self.art, &p, self.o.quality.clamp(10, 100) as f32 / 100.0) {
            Ok(()) => {
                let lost = self.art.layers.len() > 1 && !files::layered(&p);
                self.art.saved = self.art.turn;
                self.path = Some(p);
                self.name();
                if let Some(Sheet { what: What::Lose(n), .. }) = self.sheet.take() { return self.go_on(n); }
                self.say(if lost { "Saved in one layer. OpenRaster (.ora) keeps them all" } else { "Saved" });
            }
            Err(e) => self.say(format!("Not saved: {e}")),
        }
    }
    fn go_on(&mut self, n: u32) { self.art.saved = self.art.turn; match n { 0 => win::post(self.me, WM_CLOSE, 0, 0), 1 => match self.then.take() { Some(p) => self.take(p), None => choose(self.me, false, None, false) }, _ => { self.sheet = Some(Sheet::sized(What::New, self.art.w, self.art.h)); self.paint(); } } }

    // Clipboard
    /// What is selected, on this layer or on all
    fn piece(&self, all: bool) -> (Vec<u32>, Area) {
        let r = self.art.selected();
        let px = if all { &self.art.all } else { &*self.art.layer().px };
        let mask = self.art.mask.as_ref();
        ((r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| y as usize * self.art.w + x as usize)).map(|i| mask.map_or(px[i], |m| tools::part(px[i], m[i] as u32))).collect(), r)
    }
    fn copy(&mut self, cut: bool, all: bool) {
        if let Some(f) = &self.float { let (px, w, h) = (f.px.clone(), f.w, f.h); give(self.me, &px, w, h); return self.say("Copied"); }
        let (px, r) = self.piece(all);
        if !give(self.me, &px, r.w as usize, r.h as usize) { return self.say("Another program holds the clipboard"); }
        if cut { self.wipe("Cut"); }
        self.say(if cut { "Cut out" } else { "Copied" });
    }
    fn wipe(&mut self, name: &'static str) { self.art.begin(); self.art.change(self.art.selected(), |_, _, _| 0); self.art.done(name); }
    fn paste(&mut self) {
        let Some((w, h, px)) = taken(self.me) else { return self.say("There is no picture in the clipboard") };
        self.finish();
        // Into an empty new one it fits exactly
        if self.path.is_none() && !self.art.changed() && self.art.layers.len() == 1 && self.art.steps().0.is_none() { self.art = blank(w, h, false); self.fit(); }
        let mid = (self.mid.0 - w as f32 / 2.0, self.mid.1 - h as f32 / 2.0);
        let place = |v: f32, n: usize, all: usize| if n >= all { 0.0 } else { v.clamp(0.0, (all - n) as f32).round() };
        self.drop_in(px, w, h, (place(mid.0, w, self.art.w), place(mid.1, h, self.art.h)));
    }
    /// As a new layer that can still be moved
    fn drop_in(&mut self, px: Vec<u32>, w: usize, h: usize, at: (f32, f32)) {
        self.finish();
        self.art.add("Pasted".into(), vec![0; self.art.w * self.art.h]);
        self.art.mask = None;
        self.art.begin();
        self.float = Some(Float::new(px, w, h, at.0, at.1));
        self.tool = Tool::Move;
        self.lay();
        self.paint();
    }
    /// Takes the selection out of the layer, so that it can be moved
    fn lift(&mut self) {
        // A layer without a selection: only what there is of it
        let there: Option<Vec<u8>> = self.art.mask.is_none().then(|| self.art.layer().px.iter().map(|p| if p >> 24 > 0 { 255 } else { 0 }).collect());
        if there.as_ref().is_some_and(|m| m.iter().all(|v| *v == 0)) { return self.say("This layer is empty"); }
        self.art.keep("Move");
        if let Some(m) = there { self.art.mask = Some(Arc::new(m)); }
        let (px, hole) = self.piece(false);
        let r = hole;
        self.art.change(hole, |_, _, _| 0);
        self.art.mask = None;
        self.art.begin();
        self.float = Some(Float::new(px, r.w as usize, r.h as usize, r.x as f32, r.y as f32));
        self.lay();
    }
    /// Puts the piece where it is now
    fn lay(&mut self) {
        let Some(f) = &self.float else { return };
        let r = f.area();
        let ready = f.ready();
        self.art.change(self.prev.or(r), |p, x, y| ready.on(p, x, y));
        self.prev = r;
    }

    // Text
    fn written(&self) -> Option<Written> { let w = self.words.as_ref()?; Written::new(&w.s, if self.o.font.is_empty() { "Segoe UI" } else { &self.o.font }, self.o.letters.max(4) as f32, self.o.bold, self.o.italic, self.o.under) }
    fn write(&mut self) {
        let (Some(t), Some(place)) = (self.written(), self.words.as_ref().map(|w| w.place)) else { return };
        let (w, h) = t.size();
        // Some letters reach over their room
        let air = self.o.letters as i32 / 2 + 4;
        let r = Area::between(place, (place.0 + w, place.1 + h)).grow(air).and(self.art.whole());
        let last = self.words.as_mut().map_or(r, |w| std::mem::replace(&mut w.last, r));
        let c = self.colour();
        if !r.empty() {
            let px = tools::drawn(&mut self.over, r, |d| d.written(&t, place, Color(c & 0xFF_FFFF, (c >> 24) as f32 / 255.0)));
            self.art.change(last.or(r), |p, x, y| { let (x, y) = (x as i32 - r.x, y as i32 - r.y); if x < 0 || y < 0 || x >= r.w || y >= r.h { p } else { art::over(p, px[(y * r.w + x) as usize], 256, Mode::Normal) } });
        } else { self.art.change(last, |p, _, _| p); }
        self.paint();
    }

    // Effects
    fn cook(&mut self, n: usize) {
        self.finish();
        self.art.begin();
        self.cook = Some(Cook { n, knobs: EFFECTS[n].knobs.iter().map(|k| k.3).collect(), turn: 0, busy: false, stale: false });
        self.heat();
        self.paint();
    }
    /// In the background, always only one at a time. The newest numbers win.
    fn heat(&mut self) {
        let (Some(base), (w, h), c, me) = (self.art.base(), (self.art.w, self.art.h), self.colours, self.me.0 as isize) else { return };
        let Some(k) = &mut self.cook else { return };
        if k.busy { k.stale = true; return; }
        self.turns += 1;
        (k.busy, k.stale, k.turn) = (true, false, self.turns);
        let (n, knobs, turn) = (k.n, k.knobs.clone(), k.turn);
        let job = move || (turn, (EFFECTS[n].run)(&Pic { w, h, px: &base }, &knobs, c));
        if crate::DRY { let (_, px) = job(); if let Some(k) = &mut self.cook { k.busy = false; } self.art.put(&px); return; }
        std::thread::spawn(move || { let r = job(); win::post(HWND(me as _), COOKED, Box::into_raw(Box::new(r)) as usize, 0); });
    }
    fn cooked(&mut self, turn: u32, px: Vec<u32>) {
        let Some(k) = &mut self.cook else { return };
        if k.turn != turn || px.len() != self.art.w * self.art.h { return; }
        k.busy = false;
        let stale = k.stale;
        self.art.put(&px);
        if stale { self.heat(); }
        self.paint();
    }
}
impl Sheet {
    fn new(what: What, a: &str, b: &str) -> Sheet { let digits = !matches!(what, What::Name(_) | What::Hex); let f = |s: &str| { let mut f = if digits { Field::only(|c| c.is_ascii_digit().then_some(c), 5) } else { Field::default() }; f.put(s); f.all(); f }; Sheet { what, f: [f(a), f(b)], at: 0, lock: true, tick: true, anchor: 4 } }
    fn sized(what: What, w: usize, h: usize) -> Sheet { Sheet::new(what, &w.to_string(), &h.to_string()) }
    fn numbers(&self) -> Option<(usize, usize)> { let n = |f: &Field| f.trim().parse::<usize>().ok().filter(|n| (1..=30_000).contains(n)); let (w, h) = (n(&self.f[0])?, n(&self.f[1])?); (w * h <= 100_000_000).then_some((w, h)) }
}

/// Into the clipboard, as PNG for those who know what shines through, and as a plain picture for all others
fn give(me: HWND, px: &[u32], w: usize, h: usize) -> bool {
    if crate::DRY { KEPT.set(Some((w, h, px.to_vec()))); return true; }
    use windows::Win32::System::{DataExchange::*, Memory::*};
    let Ok(png) = crate::viewer::picture::packed((w, h, px), "png", 1.0) else { return false };
    let flat = crate::sys::media::Pixels { w: w as u32, h: h as u32, data: px.iter().flat_map(|p| art::over(0xFFFFFFFF, *p, 256, Mode::Normal).to_le_bytes()).collect() };
    if !shell::postcard::to_clipboard(me, &flat) { return false; }
    unsafe {
        if OpenClipboard(Some(me)).is_err() { return true; }
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, png.len()) { let to = GlobalLock(g) as *mut u8; if !to.is_null() { std::ptr::copy_nonoverlapping(png.as_ptr(), to, png.len()); let _ = GlobalUnlock(g); let _ = SetClipboardData(RegisterClipboardFormatW(w!("PNG")), Some(HANDLE(g.0))); } }
        let _ = CloseClipboard();
    }
    true
}
thread_local!(static KEPT: std::cell::RefCell<Option<(usize, usize, Vec<u32>)>> = const { std::cell::RefCell::new(None) });
fn taken(me: HWND) -> Option<(usize, usize, Vec<u32>)> {
    if crate::DRY { return KEPT.with_borrow(|k| k.clone()); }
    use windows::Win32::System::{DataExchange::*, Memory::*};
    let data = |f: u32| unsafe { let h = GetClipboardData(f).ok()?; let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u8; if p.is_null() { return None; } let b = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec(); let _ = GlobalUnlock(g); Some(b) };
    let (png, dib) = unsafe { if OpenClipboard(Some(me)).is_err() { return None; } let r = (data(RegisterClipboardFormatW(w!("PNG"))), data(8)); let _ = CloseClipboard(); r };
    if let Some(r) = png.and_then(|b| crate::viewer::picture::exact(Err(&b)).ok()) { return Some(r); }
    if let Some(b) = dib.filter(|b| b.len() > 40) {
        // A BMP is the same with 14 bytes in front
        let n = |at: usize, k: usize| b[at..at + k].iter().rev().fold(0u32, |a, v| a << 8 | *v as u32);
        let (head, bits, how, used) = (n(0, 4), n(14, 2), n(16, 4), n(32, 4));
        let from = 14 + head + if how == 3 && head == 40 { 12 } else { 0 } + if bits <= 8 { (if used == 0 { 1 << bits } else { used }) * 4 } else { 0 };
        let mut f = b"BM".to_vec();
        f.extend((b.len() as u32 + 14).to_le_bytes()); f.extend([0; 4]); f.extend(from.to_le_bytes()); f.extend(&b);
        if let Ok(r) = crate::viewer::picture::exact(Err(&f)) { return Some(r); }
    }
    let p = ops::get(me)?.0.into_iter().find(|p| edits(p))?;
    crate::viewer::picture::exact(Ok(&p)).ok()
}
fn choose(me: HWND, saves: bool, now: Option<PathBuf>, layers: bool) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    std::thread::spawn(move || {
        use Common::COMDLG_FILTERSPEC;
        let pick = || -> windows::core::Result<PathBuf> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileDialog = if saves { CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.into() } else { CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.into() };
            let kind = |n: PCWSTR, s: PCWSTR| COMDLG_FILTERSPEC { pszName: n, pszSpec: s };
            if saves {
                d.SetFileTypes(&[kind(w!("PNG"), w!("*.png")), kind(w!("JPEG"), w!("*.jpg")), kind(w!("OpenRaster, with layers"), w!("*.ora")), kind(w!("BMP"), w!("*.bmp")), kind(w!("TIFF"), w!("*.tif"))])?;
                let e = now.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                d.SetFileTypeIndex(if layers { 3 } else if e.starts_with("jp") { 2 } else { 1 })?;
                d.SetDefaultExtension(w!("png"))?;
                d.SetFileName(&HSTRING::from(now.as_ref().and_then(|p| p.file_stem()).map_or("Untitled".into(), |s| s.to_string_lossy().to_string())))?;
                if let Some(p) = now.as_ref().and_then(|p| p.parent()) && let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p), None) { let _ = d.SetFolder(&i); }
            } else { d.SetFileTypes(&[kind(w!("Pictures"), w!("*.png;*.jpg;*.jpeg;*.jpe;*.bmp;*.gif;*.webp;*.tif;*.tiff;*.ico;*.heic;*.avif;*.jxl;*.dds;*.ora;*.psd;*.psb")), kind(w!("All files"), w!("*.*"))])?; }
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s.into())
        } };
        if let Ok(p) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new((p, saves))) as usize, 0); }
    });
}

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { self.hear(m, w, l) }
    fn cursor(&self, l: LPARAM) -> PCWSTR {
        match self.hit(win::spot(l, self.scale)) {
            Some(Hit::View) if self.sheet.is_none() => match (self.tool, &self.drag) { (_, Some(Drag::Pan(..))) | (Tool::Hand, _) => IDC_SIZEALL, (Tool::Move, _) => match self.grip(win::spot(l, self.scale)) { Some(Grip::Side(0.0, _)) => IDC_SIZENS, Some(Grip::Side(_, 0.0)) => IDC_SIZEWE, Some(Grip::Side(a, b)) => if a * b > 0.0 { IDC_SIZENWSE } else { IDC_SIZENESW }, Some(Grip::Turn) => IDC_HAND, _ => IDC_SIZEALL }, (Tool::Text, _) => IDC_IBEAM, _ => IDC_CROSS },
            Some(Hit::View | Hit::Other) | None => IDC_ARROW, Some(Hit::Hex | Hit::Line(_)) => IDC_IBEAM, _ => IDC_HAND,
        }
    }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}
