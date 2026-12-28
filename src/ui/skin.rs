//! How other systems draw their windows, buttons and bars. `Canvas::round`, `edge`, `lit` and `shadow` ask here first, so everything AntiBloat draws follows.
use super::{Theme, draw::*};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Frame {
    #[default] Flat,
    /** Windows 95: two lines of light and shadow */ Raised,
    /** Motif, IRIX, OS/2: broad slopes */ Thick,
    /** NeXT: white above, black below */ Carved,
    /** Mac OS 8, BeOS: a thin outline with a soft slope */ Soft,
    /** The first Macintosh, Atari: black lines on white */ Ink,
    /** Boxes of text characters */ Text,
    /** Mac OS X: drops of gel on stripes */ Gel,
    /** Windows XP */ Luna,
    /** Windows 7: glass with a shine */ Gloss,
}
use Frame::*;
/// Id, name
pub const FRAMES: [(&str, &str); 10] = [("flat", "Flat"), ("raised", "Raised"), ("thick", "Thick"), ("carved", "Carved"), ("soft", "Soft"), ("ink", "Ink"), ("text", "Characters"), ("gel", "Gel"), ("luna", "Blue"), ("gloss", "Glass")];
pub fn frame_of(id: &str) -> Frame { [Flat, Raised, Thick, Carved, Soft, Ink, Text, Gel, Luna, Gloss][FRAMES.iter().position(|f| f.0 == id).unwrap_or(0)] }
impl Frame {
    /// Hard pixels, as on the screens of then
    pub fn hard(self) -> bool { matches!(self, Raised | Thick | Carved | Ink | Text) }
}

/// What the current colours mean, set by `theme()`. `round` only gets a colour.
#[derive(Clone, Copy, Default)]
struct Now { frame: Frame, card: u32, accent: u32, ink: u32, back: u32 }
thread_local!(static NOW: Cell<Now> = const { Cell::new(Now { frame: Flat, card: 0, accent: 0, ink: 0, back: 0 }) }; static PLAIN: Cell<bool> = const { Cell::new(false) });
pub fn wear(t: &Theme) { NOW.set(Now { frame: t.frame, card: t.card.0, accent: t.accent.0, ink: t.strong.0, back: t.back.0 }); }
pub fn frame() -> Frame { if PLAIN.get() { Flat } else { NOW.get().frame } }
/// No smoothing of lines and letters
pub fn hard() -> bool { frame().hard() || PIXEL.iter().any(|p| p.0 == crate::config::cfg().get("font")) }
/// For small pictures of a desktop and for charts: what is drawn in `f` stays as it is asked for
pub fn plainly(f: impl FnOnce()) { let was = PLAIN.replace(true); f(); PLAIN.set(was); }

const WHITE: Color = Color(0xFFFFFF, 1.0);
const BLACK: Color = Color(0x000000, 1.0);
fn up(c: Color, v: f32) -> Color { c.mix(Color(0xFFFFFF, c.1), v) }
fn down(c: Color, v: f32) -> Color { c.mix(Color(0x000000, c.1), v) }

/// One line in whole pixels of the screen
fn px(c: &Canvas) -> f32 { let k = c.here().m11.max(0.1); k.round().max(1.0) / k }
/// On whole pixels, or thin lines would blur
fn snap(c: &Canvas, r: Rect) -> Rect {
    let m = c.here();
    let (k, f) = (m.m11.max(0.1), |v: f32, o: f32| ((v * m.m11 + o).round() - o) / m.m11.max(0.1));
    let _ = k;
    let (x, y) = (f(r.x, m.m31), f(r.y, m.m32));
    rect(x, y, f(r.right(), m.m31) - x, f(r.bottom(), m.m32) - y)
}
/// Lines at the upper left and the lower right, `p` thick, inside of `r`
fn slope(c: &Canvas, r: Rect, p: f32, light: Color, dark: Color) {
    c.fill(rect(r.x, r.y, r.w - p, p), light);
    c.fill(rect(r.x, r.y + p, p, r.h - 2.0 * p), light);
    c.fill(rect(r.x, r.bottom() - p, r.w, p), dark);
    c.fill(rect(r.right() - p, r.y, p, r.h - p), dark);
}
fn frame_line(c: &Canvas, r: Rect, p: f32, ink: Color) { c.fill(rect(r.x, r.y, r.w, p), ink); c.fill(rect(r.x, r.bottom() - p, r.w, p), ink); c.fill(rect(r.x, r.y + p, p, r.h - 2.0 * p), ink); c.fill(rect(r.right() - p, r.y + p, p, r.h - 2.0 * p), ink); }
fn shade(c: &Canvas, r: Rect, k: f32, stops: &[(f32, Color)]) { c.blend(r, k, (0.0, r.y), (0.0, r.bottom()), stops); }

#[derive(Clone, Copy, PartialEq)]
pub enum Press { Up, Over, Down }
/// A button of the bar or a tile of the dock
pub fn button(c: &Canvas, r: Rect, face: Color, how: Press) {
    let r = snap(c, r);
    let p = px(c);
    let sunk = how == Press::Down;
    let over = if how == Press::Over { up(face, 0.12) } else { face };
    match NOW.get().frame {
        Flat => {}
        Raised => { c.fill(r, if sunk { up(face, 0.35) } else { face }); if sunk { slope(c, r, p, down(face, 0.92), WHITE); slope(c, r.inset(p), p, down(face, 0.38), up(face, 0.45)); } else { slope(c, r, p, WHITE, down(face, 0.92)); slope(c, r.inset(p), p, up(face, 0.45), down(face, 0.38)); } }
        Thick => { c.fill(r, if sunk { down(face, 0.14) } else { over }); let (l, d) = (up(face, 0.52), down(face, 0.5)); for i in 0..2 { slope(c, r.inset(i as f32 * p), p, if sunk { d } else { l }, if sunk { l } else { d }); } }
        Carved => { c.fill(r, if sunk { WHITE } else { over }); if sunk { slope(c, r, p, down(face, 0.65), WHITE); } else { slope(c, r, p, WHITE, BLACK); c.fill(rect(r.x + p, r.bottom() - 2.0 * p, r.w - 2.0 * p, p), down(face, 0.5)); c.fill(rect(r.right() - 2.0 * p, r.y + p, p, r.h - 2.0 * p), down(face, 0.5)); } }
        Soft => { c.fill(r, if sunk { down(face, 0.32) } else { over }); let i = r.inset(p); slope(c, i, p, if sunk { down(face, 0.48) } else { up(face, 0.9) }, if sunk { up(face, 0.1) } else { down(face, 0.24) }); frame_line(c, r, p, down(face, 0.72)); }
        Ink => { c.fill(r, if sunk { Color(NOW.get().ink, 0.16) } else { face }); frame_line(c, r, p, Color(NOW.get().ink, 1.0)); }
        Text => { if how != Press::Up { c.fill(r, over); } }
        Gel => gel(c, r, if sunk { Color(0x9CC4F2, 1.0) } else { face }, (r.h / 2.0).min(9.0)),
        Luna => { let k = 3.0; shade(c, r, k, &if sunk { [(0.0, down(face, 0.42)), (0.12, down(face, 0.30)), (1.0, down(face, 0.24))] } else { [(0.0, up(face, 0.42)), (0.12, up(face, 0.16)), (1.0, if how == Press::Over { up(face, 0.2) } else { face })] }); }
        Gloss => { let v = match how { Press::Up => 0.10, Press::Over => 0.22, Press::Down => 0.32 }; shade(c, r, 3.0, &[(0.0, WHITE.a(v * 1.5)), (0.48, WHITE.a(v * 0.8)), (0.5, WHITE.a(v * 0.25)), (1.0, WHITE.a(v * 0.9))]); line(c, r, 3.0, BLACK.a(0.45), p); line(c, r.inset(p), 2.0, WHITE.a(0.28 + v * 0.5), p); }
    }
}
fn line(c: &Canvas, r: Rect, k: f32, ink: Color, p: f32) { plainly(|| c.edge(r, k, ink, p)); }
fn gel(c: &Canvas, r: Rect, face: Color, k: f32) {
    let vivid = face.vivid();
    shade(c, r, k, &if vivid { [(0.0, up(face, 0.30)), (0.5, face), (1.0, up(face, 0.42))] } else { [(0.0, WHITE), (0.5, down(up(face, 0.5), 0.05)), (1.0, WHITE)] });
    let top = rect(r.x + k * 0.35, r.y + 1.0, r.w - k * 0.7, r.h * 0.44);
    shade(c, top, (k * 0.8).min(top.h / 2.0), &[(0.0, WHITE.a(0.85)), (1.0, WHITE.a(if vivid { 0.18 } else { 0.35 }))]);
    line(c, r, k, if vivid { down(face, 0.42) } else { Color(0x9A9A9A, 1.0) }, px(c));
}

/// Called by `Canvas::round`. `true`: drawn here.
pub(super) fn round(c: &Canvas, r: Rect, radius: f32, face: Color) -> bool {
    let n = NOW.get();
    if n.frame == Flat || PLAIN.get() || r.w < 14.0 || r.h < 14.0 || face.1 < 0.6 { return false; }
    let (r, p) = (snap(c, r), px(c));
    let (well, main) = (face.0 == n.card, face.0 == n.accent);
    let small = r.h <= 64.0 && r.w <= 420.0;
    match n.frame {
        // Boxes with something in them are sunk, everything one can press is raised
        Raised if well => { c.fill(r, face); slope(c, r, p, down(face, 0.42), WHITE); slope(c, r.inset(p), p, down(face, 0.85), up(face, 0.35)); }
        Thick if well => { c.fill(r, face); slope(c, r, p, down(face, 0.42), up(face, 0.55)); slope(c, r.inset(p), p, down(face, 0.42), up(face, 0.55)); }
        Carved if well => { c.fill(r, face); slope(c, r, p, down(face, 0.55), WHITE); }
        Soft if well => { c.fill(r, face); frame_line(c, r, p, down(face, 0.5)); }
        Raised | Thick | Carved | Soft => button(c, r, face, Press::Up),
        Ink => { let k = if well { 0.0 } else { radius.min(5.0) }; shape(c, r, k, face); line(c, r, k, Color(n.ink, 1.0), p); }
        Text => { c.fill(r, face); if well && r.h > 40.0 { frame_line(c, r.inset(3.0), 2.0 * p, Color(n.ink, 0.85)); } }
        Gel if well => { shape(c, r, radius.min(6.0), face); line(c, r, radius.min(6.0), Color(0xB4B4B4, 1.0), p); }
        Gel if small => gel(c, r, face, (r.h / 2.0).min(if main { 14.0 } else { 9.0 })),
        Luna if well => { c.fill(r, face); frame_line(c, r, p, Color(0x7F9DB9, 1.0)); }
        Luna if small => { shade(c, r, 3.0, &if main { [(0.0, up(face, 0.35)), (0.5, face), (1.0, down(face, 0.18))] } else { [(0.0, WHITE), (0.7, up(face, 0.4)), (1.0, down(face, 0.10))] }); line(c, r, 3.0, if main { down(face, 0.4) } else { Color(0x003C74, 1.0) }, p); }
        Gloss if well => { shape(c, r, 3.0, face); line(c, r, 3.0, down(face, 0.22), p); }
        Gloss if small => { shade(c, r, 3.0, &if main { [(0.0, up(face, 0.45)), (0.49, up(face, 0.18)), (0.5, face), (1.0, up(face, 0.22))] } else { [(0.0, up(face, 0.75)), (0.49, up(face, 0.4)), (0.5, face), (1.0, up(face, 0.3))] }); line(c, r, 3.0, down(face, if main { 0.45 } else { 0.42 }), p); line(c, r.inset(p), 2.0, WHITE.a(0.7), p); }
        _ => return false,
    }
    true
}
fn shape(c: &Canvas, r: Rect, k: f32, face: Color) { plainly(|| c.round(r, k, face)); }
/// Called by `Canvas::edge` and `lit`. Panels get the border of a window. Small things have theirs already.
pub(super) fn edge(c: &Canvas, r: Rect, ink: Option<Color>, thick: f32) -> bool {
    let n = NOW.get();
    if n.frame == Flat || PLAIN.get() || r.w < 14.0 || r.h < 14.0 { return false; }
    // What marks a choice has to be seen
    if ink.is_some_and(|i| i.0 == n.accent) || thick > 1.01 { if let Some(i) = ink { let r = snap(c, r); if n.frame.hard() || n.frame == Soft { frame_line(c, r, px(c) * thick.max(1.0).round(), i); } else { return false; } } return true; }
    if r.w >= 120.0 && r.h >= 100.0 { window(c, r); }
    true
}
/// Border of a window around `r`
pub fn window(c: &Canvas, r: Rect) {
    let n = NOW.get();
    let (r, p, face, ink) = (snap(c, r), px(c), Color(n.back, 1.0), Color(n.ink, 1.0));
    match n.frame {
        Flat => {}
        Raised => { slope(c, r, p, up(face, 0.35), down(face, 0.95)); slope(c, r.inset(p), p, WHITE, down(face, 0.4)); }
        Thick => for i in 0..3 { slope(c, r.inset(i as f32 * p), p, up(face, 0.5), down(face, 0.52)); },
        Carved => { frame_line(c, r, p, BLACK); slope(c, r.inset(p), p, up(face, 0.8), down(face, 0.45)); }
        Soft => { frame_line(c, r, p, down(face, 0.78)); slope(c, r.inset(p), p, up(face, 0.9), down(face, 0.3)); }
        Ink => { frame_line(c, r, p, ink); frame_line(c, r.inset(3.0 * p), 2.0 * p, ink); }
        Text => { frame_line(c, r.inset(2.0), 2.0 * p, ink); frame_line(c, r.inset(2.0 + 4.0 * p), 2.0 * p, ink); }
        Gel => line(c, r, 8.0, BLACK.a(0.38), p),
        Luna => { let b = Color(0x0855DD, 1.0); line(c, r, 6.0, b, 3.0); line(c, r, 6.0, down(b, 0.4), p); line(c, r.inset(p), 5.0, up(b, 0.35), p); }
        Gloss => { line(c, r, 7.0, BLACK.a(0.62), p); line(c, r.inset(p), 6.0, WHITE.a(0.75), p); }
    }
}
/// Called by `Canvas::shadow`
pub(super) fn shadow(c: &Canvas, r: Rect) -> bool {
    match frame() {
        Flat | Gel | Luna | Gloss => false,
        Ink => { let p = px(c); let r = snap(c, r); c.fill(rect(r.x + 2.0 * p, r.y + 2.0 * p, r.w, r.h), Color(NOW.get().ink, 1.0)); true }
        Text => { c.fill(rect(r.x + 8.0, r.y + 8.0, r.w, r.h), BLACK.a(0.5)); true }
        _ => true,
    }
}
/// Ground of a panel. The border comes with `edge`.
pub(super) fn panel(c: &Canvas, r: Rect, radius: f32, back: Color) {
    match frame() {
        Gel => { shape(c, r, radius.min(8.0), back); stripes(c, r); }
        Luna => shape(c, r, 6.0, back),
        Gloss => shape(c, r, 7.0, back),
        _ => c.fill(r, back.a(1.0 / back.1.max(0.01))),
    }
}
fn stripes(c: &Canvas, r: Rect) { let mut y = r.y + 2.0; while y < r.bottom() - 1.0 { c.fill(rect(r.x + 1.0, y, r.w - 2.0, 1.0), BLACK.a(0.035)); y += 4.0; } }

/// Ground of the whole bar, `low`: at the lower edge
pub fn bar(c: &Canvas, r: Rect, face: Color, low: bool) {
    let (p, solid) = (px(c), face.a(1.0 / face.1.max(0.01)));
    let inner = |h: f32| if low { rect(r.x, r.y, r.w, h) } else { rect(r.x, r.bottom() - h, r.w, h) };
    match frame() {
        Flat => {}
        Raised => { c.fill(r, solid); if low { c.fill(rect(r.x, r.y, r.w, p), up(solid, 0.35)); c.fill(rect(r.x, r.y + p, r.w, p), WHITE); } else { c.fill(rect(r.x, r.y, r.w, p), WHITE); c.fill(rect(r.x, r.bottom() - 2.0 * p, r.w, p), down(solid, 0.38)); c.fill(rect(r.x, r.bottom() - p, r.w, p), down(solid, 0.9)); } }
        Thick => { c.fill(r, solid); for i in 0..2 { slope(c, r.inset(i as f32 * p), p, up(solid, 0.5), down(solid, 0.5)); } }
        Carved => { c.fill(r, solid); slope(c, r, p, up(solid, 0.8), BLACK); }
        Soft => { c.fill(r, solid); c.fill(rect(r.x, r.y + if low { p } else { 0.0 }, r.w, p), up(solid, 0.85)); if !low { c.fill(rect(r.x, r.bottom() - 2.0 * p, r.w, p), down(solid, 0.22)); } c.fill(inner(p), down(solid, 0.75)); }
        Ink => { c.fill(r, solid); c.fill(inner(p), Color(NOW.get().ink, 1.0)); }
        Text => c.fill(r, solid),
        Gel => { shade(c, r, 0.0, &[(0.0, WHITE), (1.0, down(solid, 0.10))]); stripes(c, r); c.fill(inner(p), BLACK.a(0.45)); }
        Luna => shade(c, r, 0.0, &[(0.0, up(solid, 0.10)), (0.05, up(solid, 0.52)), (0.11, up(solid, 0.18)), (0.2, solid), (0.86, solid), (0.94, up(solid, 0.06)), (1.0, down(solid, 0.42))]),
        Gloss => { shade(c, r, 0.0, &[(0.0, WHITE.a(0.30)), (0.46, WHITE.a(0.10)), (0.5, BLACK.a(0.10)), (1.0, BLACK.a(0.02))]); if low { c.fill(rect(r.x, r.y, r.w, p), BLACK.a(0.7)); c.fill(rect(r.x, r.y + p, r.w, p), WHITE.a(0.45)); } else { c.fill(rect(r.x, r.bottom() - p, r.w, p), BLACK.a(0.7)); c.fill(rect(r.x, r.bottom() - 2.0 * p, r.w, p), WHITE.a(0.25)); } }
    }
}
/// The box around the clock and its neighbours. `false`: this system has none.
pub fn has_well() -> bool { matches!(frame(), Raised | Thick | Luna) }
pub fn well(c: &Canvas, r: Rect, wide: f32, face: Color) {
    let (p, i) = (px(c), snap(c, rect(r.x, r.y + 1.0, r.w, r.h - 2.0)));
    match frame() {
        Raised => slope(c, i, p, down(face, 0.4), WHITE),
        Thick => slope(c, i, p, down(face, 0.45), up(face, 0.5)),
        Luna => { let r = rect(r.x, 0.0, wide - r.x, r.y * 2.0 + r.h); let b = Color(0x1290E8, 1.0); shade(c, r, 0.0, &[(0.0, up(b, 0.05)), (0.05, up(b, 0.55)), (0.12, up(b, 0.15)), (0.85, b), (1.0, down(b, 0.4))]); c.fill(rect(r.x, 0.0, p, r.h), down(b, 0.55)); c.fill(rect(r.x + p, 0.0, p, r.h), up(b, 0.5)); }
        _ => {}
    }
}

/// What Start and the panel have around them: room at the left for a banner, and above for a title
pub fn room() -> (f32, f32) {
    match super::theme().frame { Raised => (30.0, 0.0), Thick | Carved | Soft | Ink | Text => (0.0, 27.0), Gel => (0.0, 25.0), _ => (0.0, 0.0) }
}
/// Draws into that room. `r`: everything, with its border. `head`, `foot`: height of what is at the top and at the bottom
pub fn trim(c: &Canvas, t: &Theme, r: Rect, name: &str, head: f32, foot: f32) {
    let p = px(c);
    let look = super::themes::find(crate::config::cfg().get("colors"));
    let [back, ink, _] = look.win.unwrap_or([t.accent.0, t.on_accent.0, t.line.0]).map(|v| Color(v, 1.0));
    let (left, top) = room();
    if top > 0.0 && name.is_empty() { return; }
    let f = bold(13.0);
    let i = r.inset(if t.frame == Thick { 3.0 } else { 2.0 });
    let strip = rect(i.x, i.y, i.w, top - 2.0);
    let wide = width(name, f);
    let cross = |r: Rect, ink: Color| { let r = snap(c, r); c.glyph(super::sign::CLOSE, r, r.h * 0.52, ink); };
    match t.frame {
        Raised => {
            let b = rect(r.x + 3.0, r.y + 3.0, left - 5.0, r.h - 6.0);
            shade(c, b, 0.0, &[(0.0, up(back, 0.34)), (1.0, down(back, 0.35))]);
            c.upwards(b.x, b.bottom() - 10.0, || c.text("AntiBloat", rect(0.0, 0.0, 240.0, b.w), bold(17.0), ink, Align::Left));
        }
        // A menu at the left, two buttons at the right, the name in between
        Thick => {
            let z = strip.h;
            button(c, strip, back, Press::Up);
            for x in [strip.x, strip.right() - z, strip.right() - 2.0 * z] { button(c, rect(x, strip.y, z, z), back, Press::Up); }
            button(c, rect(strip.x + z * 0.24, strip.y + z * 0.41, z * 0.52, z * 0.2), back, Press::Up);
            button(c, rect(strip.right() - 1.62 * z, strip.y + z * 0.38, z * 0.24, z * 0.24), back, Press::Up);
            button(c, rect(strip.right() - 0.76 * z, strip.y + z * 0.24, z * 0.52, z * 0.52), back, Press::Up);
            c.text(name, strip, f, ink, Align::Center);
        }
        Carved => {
            c.fill(strip, back);
            slope(c, strip, p, Color(0x666666, 1.0), Color(0x222222, 1.0));
            c.text(name, strip, f, ink, Align::Center);
            let b = rect(strip.right() - 20.0, strip.y + 5.0, 15.0, 15.0);
            button(c, b, t.back.a(1.0), Press::Up);
            cross(b, t.strong);
        }
        // A yellow tab on BeOS, fine lines on the Mac
        Soft if back.vivid() => {
            c.fill(strip, t.back.a(1.0));
            let b = rect(r.x, r.y, wide + 58.0, top);
            c.fill(b, back);
            slope(c, b.inset(p), p, up(back, 0.7), down(back, 0.25));
            frame_line(c, b, p, down(back, 0.55));
            let z = snap(c, rect(b.x + 8.0, b.y + 7.0, 13.0, 13.0));
            shade(c, z, 0.0, &[(0.0, up(back, 0.8)), (1.0, down(back, 0.08))]);
            frame_line(c, z, p, down(back, 0.45));
            c.text(name, rect(b.x + 30.0, b.y, wide + 8.0, b.h), f, ink, Align::Left);
            c.fill(rect(b.right(), r.y + top - p, r.right() - b.right(), p), down(t.back.a(1.0), 0.3));
        }
        Soft | Ink => {
            c.fill(strip, back);
            let dark = if t.frame == Ink { ink } else { down(back, 0.42) };
            let mut y = strip.y + 5.0;
            while y < strip.bottom() - 4.0 { c.fill(snap(c, rect(strip.x + 5.0, y, strip.w - 10.0, 1.0)), dark); if t.frame == Soft { c.fill(snap(c, rect(strip.x + 5.0, y + 1.0, strip.w - 10.0, 1.0)), WHITE); } y += 3.0; }
            let b = snap(c, rect(strip.x + 11.0, strip.y + 6.0, 13.0, 13.0));
            c.fill(rect(b.x - 2.0, strip.y + 2.0, b.w + 4.0, strip.h - 4.0), back);
            c.fill(b, if t.frame == Soft { up(back, 0.2) } else { back });
            frame_line(c, b, p, if t.frame == Soft { down(back, 0.7) } else { ink });
            c.fill(rect(strip.x + (strip.w - wide) / 2.0 - 9.0, strip.y, wide + 18.0, strip.h), back);
            c.text(name, strip, f, ink, Align::Center);
            c.fill(rect(r.x + 2.0, strip.bottom(), r.w - 4.0, p.max(1.0)), dark);
        }
        // The name stands in the frame
        Text => {
            let solid = t.back.a(1.0);
            c.fill(rect(r.x + (r.w - wide) / 2.0 - 8.0, r.y, wide + 16.0, top - 1.0), solid);
            c.text(name, rect(r.x, r.y - 1.0, r.w, top), f, t.accent, Align::Center);
            c.fill(rect(r.right() - 50.0, r.y, 30.0, top - 1.0), solid);
            c.text("[X]", rect(r.right() - 50.0, r.y - 1.0, 30.0, top), f, t.accent, Align::Center);
        }
        Gel => {
            c.text(name, strip, medium(12.5), ink, Align::Center);
            for (n, v) in [0xF25E57, 0xF6BE3B, 0x5BC64A].into_iter().enumerate() {
                let b = rect(r.x + 9.0 + n as f32 * 20.0, r.y + 6.5, 13.0, 13.0);
                let v = Color(v, 1.0);
                shade(c, b, 6.5, &[(0.0, down(v, 0.18)), (0.55, v), (1.0, up(v, 0.55))]);
                line(c, b, 6.5, down(v, 0.45), p);
                shade(c, rect(b.x + 3.0, b.y + 1.0, 7.0, 4.5), 2.2, &[(0.0, WHITE.a(0.9)), (1.0, WHITE.a(0.15))]);
            }
            c.fill(rect(r.x + 1.0, r.y + top - 1.0, r.w - 2.0, 1.0), BLACK.a(0.20));
        }
        // Blue above and below
        Luna => {
            let blue = Color(0x245EDC, 1.0);
            let a = rect(r.x + 3.0, r.y + 3.0, r.w - 6.0, head - 3.0);
            if head > 0.0 { shade(c, a, 3.0, &[(0.0, up(blue, 0.45)), (0.1, up(blue, 0.12)), (0.9, blue), (1.0, down(blue, 0.2))]); c.fill(rect(a.x, a.bottom() - 2.0, a.w, 2.0), Color(0xF28C28, 1.0)); }
            if foot > 0.0 { let b = rect(a.x, r.bottom() - foot, a.w, foot - 3.0); shade(c, b, 3.0, &[(0.0, down(blue, 0.12)), (0.06, up(blue, 0.38)), (0.16, blue), (1.0, down(blue, 0.1))]); }
        }
        _ => {}
    }
}
/// White letters with a shadow, on the blue of XP
pub fn raised_text(c: &Canvas, s: &str, r: Rect, f: Font) {
    c.text(s, rect(r.x + 1.0, r.y + 1.0, r.w, r.h), f, BLACK.a(0.42), Align::Left);
    #[cfg(test)]
    TEXTS.with_borrow_mut(|t| if let Some(t) = t { t.pop(); }); // the shadow is no text of its own
    c.text(s, r, f, WHITE, Align::Left);
}
/// Ink on the part at the bottom that `trim` has painted
pub fn foot_ink(t: &Theme, usual: Color) -> Color { if t.frame == Luna { WHITE } else { usual } }

/// Paints the title row of one of our windows as the system did, and returns the colours for what lies on it
pub fn title(c: &Canvas, t: &Theme, r: Rect, active: bool) -> Theme {
    let [mut back, mut ink, line] = t.win();
    if (back, ink) == (t.back, t.strong) || !crate::config::cfg().on("titles") { return *t; }
    let grey = Color(if back.bright() < 0.35 { 0x8A8A8A } else { 0xE4E4E4 }, 1.0);
    if !active { back = back.mix(grey, 0.6); ink = ink.mix(back, 0.12).seen(back, 4.5); }
    let p = px(c);
    c.fill(r, back);
    match t.frame {
        // From dark to light, as Windows did from 98 on
        Raised if back.vivid() && back.bright() > 0.02 => c.blend(r, 0.0, (r.x, 0.0), (r.right(), 0.0), &[(0.0, back), (1.0, up(back, 0.34))]),
        Thick => slope(c, r, p, up(back, 0.5), down(back, 0.5)),
        Carved => slope(c, r, p, Color(0x666666, 1.0), Color(0x222222, 1.0)),
        Soft => slope(c, r, p, up(back, 0.8), down(back, 0.3)),
        Gel => { shade(c, r, 0.0, &[(0.0, up(back, 0.7)), (1.0, down(back, 0.08))]); stripes(c, r); }
        Luna => shade(c, r, 0.0, &[(0.0, up(back, 0.35)), (0.12, up(back, 0.12)), (0.5, back), (0.92, up(back, 0.08)), (1.0, down(back, 0.3))]),
        Gloss => shade(c, r, 0.0, &[(0.0, up(back, 0.6)), (0.5, up(back, 0.25)), (0.52, back), (1.0, up(back, 0.3))]),
        _ => {}
    }
    c.fill(rect(r.x, r.bottom(), r.w, 1.0), line);
    let mut t = *t;
    (t.back, t.strong, t.text) = (back, ink, ink);
    t.ash = ink.mix(back, 0.22).seen(back, 4.5);
    t.dark = back.bright() < 0.35;
    // A tab stands out by being lighter
    let more = if t.dark { ink } else { WHITE };
    (t.fold, t.raised, t.faint, t.line) = (back.mix(more, if t.dark { 0.12 } else { 0.3 }), back.mix(more, if t.dark { 0.20 } else { 0.55 }), back.mix(ink, 0.34), back.mix(ink, 0.28));
    t
}
/// The page of a window: white and sunken, where a system had it so
pub fn sheet(c: &Canvas, t: &Theme, r: Rect) { if t.frame != Flat { c.round(r, t.corner.min(6.0), t.card); } }
/// One line of a list. `on`: chosen, otherwise the pointer is over it
pub fn row(c: &Canvas, t: &Theme, r: Rect, radius: f32, on: bool) {
    if t.frame == Flat { return c.round(r, radius, if on { t.raised } else { t.fold }); }
    plainly(|| c.round(r, if t.frame.hard() { 0.0 } else { radius.min(4.0) }, t.card.mix(t.accent, if on { 0.26 } else { 0.10 })));
    if on { let r = snap(c, r); if t.frame.hard() || t.frame == Soft { frame_line(c, r, px(c), t.accent); } else { line(c, r, radius.min(4.0), t.accent.a(0.7), px(c)); } }
}

/// Close, maximise and minimise, and the room they take at the left and at the right
pub struct Buttons { pub at: [Rect; 3], pub left: f32, pub right: f32 }
/// Draws the buttons of one of our windows where the system had them. `t`: colours of the title, `w`: right end, `from`: left end.
pub fn buttons(c: &Canvas, t: &Theme, w: f32, from: f32, big: bool, active: bool, over: impl Fn(usize) -> bool) -> Buttons {
    let c0 = crate::config::cfg();
    let place = c0.get("win_buttons");
    let body = super::theme().whole();
    let signs = ["\u{E8BB}", if big { "\u{E923}" } else { "\u{E922}" }, "\u{E921}"];
    let (white, red) = (WHITE, Color(0xC42B1C, 1.0));
    let ink = if active { t.strong } else { t.ash };
    // Lights in a row at the left
    if place == "left" && matches!(t.frame, Flat | Gel) {
        let any = (0..3).any(&over);
        let at = [0usize, 2, 1].map(|n| rect(from + 7.0 + n as f32 * 21.0, 0.0, 21.0, 30.0));
        for (n, v) in [0xF25E57, 0x5BC64A, 0xF6BE3B].into_iter().enumerate() {
            let b = rect(at[n].x + 4.0, 9.0, 13.0, 13.0);
            let v = if active || any { Color(v, 1.0) } else { t.back.mix(t.strong, 0.22) };
            if t.frame == Gel { plainly(|| { shade(c, b, 6.5, &[(0.0, down(v, 0.18)), (0.55, v), (1.0, up(v, 0.55))]); c.edge(b, 6.5, down(v, 0.45), px(c)); }); shade(c, rect(b.x + 3.0, b.y + 1.0, 7.0, 4.5), 2.2, &[(0.0, white.a(0.9)), (1.0, white.a(0.15))]); } else { plainly(|| c.round(b, 6.5, v)); }
            if any { c.glyph(signs[n], b, 6.5, Color(0x3A1A10, 0.85)); }
        }
        return Buttons { at, left: 70.0, right: 6.0 };
    }
    // How large one is, and which ones stand at the left
    let (bw, bh, gap, y) = match t.frame { Flat => (42.0, 30.0, 0.0, 0.0), Raised => (21.0, 19.0, 0.0, 6.0), Thick => (23.0, 23.0, 0.0, 3.5), Carved => (19.0, 19.0, 4.0, 5.5), Soft | Ink => (17.0, 17.0, 6.0, 6.5), Text => (27.0, 30.0, 0.0, 0.0), Gel => (24.0, 22.0, 3.0, 4.0), Luna => (22.0, 22.0, 2.0, 4.0), Gloss => (30.0, 20.0, 0.0, 0.0) };
    let far = |n: usize| match (place, t.frame) { ("right", _) => false, (_, Carved) => n == 2, _ => n == 0 };
    let edge = if t.frame == Flat { 0.0 } else { 6.0 };
    let (mut l, mut r) = (from + edge, w - edge);
    let at = [0, 1, 2].map(|n| if far(n) { let q = rect(l, y, bw, bh); l += bw + gap; q } else { let wide = if n == 0 && t.frame == Gloss { 44.0 } else { bw }; r -= wide; let q = rect(r, y, wide, bh); r -= gap + if n == 0 && t.frame == Raised { 2.0 } else { 0.0 }; q });
    for (n, b) in at.into_iter().enumerate() {
        let on = over(n);
        let how = if on && super::win::pressed() { Press::Down } else if on { Press::Over } else { Press::Up };
        let sign = |ink: Color, z: f32| c.glyph(signs[n], b, z, ink);
        match t.frame {
            Flat => { if on { c.fill(b, if n == 0 { red } else { t.over() }); } sign(if on && n == 0 { white } else { ink }, 9.5); }
            Raised | Carved => { button(c, b, body.back, how); sign(body.strong, 8.5); }
            Thick => { button(c, b, t.back, how); if far(n) { button(c, rect(b.x + b.w * 0.24, b.y + b.h * 0.41, b.w * 0.52, b.h * 0.2), t.back, Press::Up); } else { let z = if n == 1 { 0.5 } else if n == 2 { 0.22 } else { 0.0 }; if z > 0.0 { button(c, rect(b.x + b.w * (1.0 - z) / 2.0, b.y + b.h * (1.0 - z) / 2.0, b.w * z, b.h * z), t.back, Press::Up); } else { sign(ink, 8.5); } } }
            Soft | Ink => {
                let q = snap(c, b.inset(2.0));
                if t.frame == Soft { shade(c, q, 0.0, &[(0.0, up(t.back, 0.75)), (1.0, down(t.back, 0.1))]); } else { c.fill(q, t.back); }
                frame_line(c, q, px(c), if t.frame == Soft { down(t.back, 0.55) } else { ink });
                if on { sign(t.strong, 7.0); } else if n == 1 { let s = snap(c, rect(q.x, q.y, q.w * 0.6, q.h * 0.6)); frame_line(c, s, px(c), if t.frame == Soft { down(t.back, 0.55) } else { ink }); } else if n == 2 { c.fill(snap(c, rect(q.x, q.y + q.h * 0.45, q.w, 1.0)), if t.frame == Soft { down(t.back, 0.55) } else { ink }); }
            }
            Text => { if on { c.fill(b, t.accent); } c.text(["[X]", "[+]", "[-]"][n], rect(b.x - 4.0, b.y, b.w + 8.0, b.h), bold(13.0), if on { super::themes::ink_on(t.accent) } else { ink }, Align::Center); }
            Gel => { gel(c, b, if on { body.accent } else { body.back }, 7.0); sign(if on { body.on_accent } else { body.strong }, 8.0); }
            Luna => {
                let v = Color(if n == 0 { 0xE0482A } else { 0x3C78E8 }, 1.0);
                let v = if on { up(v, 0.2) } else if active { v } else { v.mix(t.back, 0.5) };
                shade(c, b, 3.5, &[(0.0, up(v, 0.5)), (0.3, v), (1.0, down(v, 0.18))]);
                line(c, b, 3.5, white.a(0.9), px(c));
                sign(white, 9.0);
            }
            Gloss => {
                let v = if n == 0 { Color(0xC8503C, 1.0) } else { up(t.back, 0.2) };
                shade(c, b, 0.0, &[(0.0, up(v, if on { 0.65 } else { 0.45 })), (0.5, up(v, if on { 0.35 } else { 0.12 })), (0.52, if on { up(v, 0.1) } else { down(v, 0.12) }), (1.0, up(v, 0.25))]);
                line(c, b, 2.0, BLACK.a(0.4), px(c));
                sign(if n == 0 { white } else { Color(0x1A1A1A, 1.0) }, 8.5);
            }
        }
    }
    Buttons { at, left: if l > from + edge { l - from + 4.0 } else { 0.0 }, right: w - r + 2.0 }
}
