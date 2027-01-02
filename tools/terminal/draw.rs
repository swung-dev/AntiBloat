//! Colours of the letters, and how a screen is drawn: letters as text, lines and blocks by hand, because fonts leave gaps between them.
use super::vt::{BOLD, Cell, DIM, HIDDEN, ITALIC, OWN, Pen, REST, STRIKE, Shape, Span, TURNED, Term, UNDER, WIDE};
use crate::ui::{Theme, draw::{Canvas, Color, Face, Font, Rect, cell, rect, spaced}, themes::ink_on};

pub struct Look { pub id: &'static str, pub name: &'static str, pub ink: u32, pub back: u32, pub cursor: u32, pub sixteen: [u32; 16] }
pub const LOOKS: [Look; 11] = [
    Look { id: "campbell", name: "Campbell", ink: 0xCCCCCC, back: 0x0C0C0C, cursor: 0xFFFFFF, sixteen: [0x0C0C0C, 0xC50F1F, 0x13A10E, 0xC19C00, 0x0037DA, 0x881798, 0x3A96DD, 0xCCCCCC, 0x767676, 0xE74856, 0x16C60C, 0xF9F1A5, 0x3B78FF, 0xB4009E, 0x61D6D6, 0xF2F2F2] },
    Look { id: "one", name: "One Half", ink: 0xDCDFE4, back: 0x282C34, cursor: 0xFFFFFF, sixteen: [0x282C34, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0xDCDFE4, 0x5A6374, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0xDCDFE4] },
    Look { id: "one_light", name: "One Half Light", ink: 0x383A42, back: 0xFAFAFA, cursor: 0x4F525D, sixteen: [0x383A42, 0xE45649, 0x50A14F, 0xC18301, 0x0184BC, 0xA626A4, 0x0997B3, 0xFAFAFA, 0x4F525D, 0xDF6C75, 0x98C379, 0xE4C07A, 0x61AFEF, 0xC577DD, 0x56B5C1, 0xFFFFFF] },
    Look { id: "dracula", name: "Dracula", ink: 0xF8F8F2, back: 0x282A36, cursor: 0xF8F8F2, sixteen: [0x21222C, 0xFF5555, 0x50FA7B, 0xF1FA8C, 0xBD93F9, 0xFF79C6, 0x8BE9FD, 0xF8F8F2, 0x6272A4, 0xFF6E6E, 0x69FF94, 0xFFFFA5, 0xD6ACFF, 0xFF92DF, 0xA4FFFF, 0xFFFFFF] },
    Look { id: "nord", name: "Nord", ink: 0xD8DEE9, back: 0x2E3440, cursor: 0xD8DEE9, sixteen: [0x3B4252, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x88C0D0, 0xE5E9F0, 0x4C566A, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x8FBCBB, 0xECEFF4] },
    Look { id: "gruvbox", name: "Gruvbox", ink: 0xEBDBB2, back: 0x282828, cursor: 0xEBDBB2, sixteen: [0x282828, 0xCC241D, 0x98971A, 0xD79921, 0x458588, 0xB16286, 0x689D6A, 0xA89984, 0x928374, 0xFB4934, 0xB8BB26, 0xFABD2F, 0x83A598, 0xD3869B, 0x8EC07C, 0xEBDBB2] },
    Look { id: "tokyo", name: "Tokyo Night", ink: 0xC0CAF5, back: 0x1A1B26, cursor: 0xC0CAF5, sixteen: [0x15161E, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xA9B1D6, 0x414868, 0xF7768E, 0x9ECE6A, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xC0CAF5] },
    Look { id: "mocha", name: "Catppuccin", ink: 0xCDD6F4, back: 0x1E1E2E, cursor: 0xF5E0DC, sixteen: [0x45475A, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xBAC2DE, 0x585B70, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xA6ADC8] },
    Look { id: "solarized", name: "Solarized", ink: 0x839496, back: 0x002B36, cursor: 0x839496, sixteen: [0x073642, 0xDC322F, 0x859900, 0xB58900, 0x268BD2, 0xD33682, 0x2AA198, 0xEEE8D5, 0x586E75, 0xCB4B16, 0x859900, 0xB58900, 0x268BD2, 0x6C71C4, 0x2AA198, 0xFDF6E3] },
    Look { id: "solarized_light", name: "Solarized Light", ink: 0x657B83, back: 0xFDF6E3, cursor: 0x657B83, sixteen: [0x073642, 0xDC322F, 0x859900, 0xB58900, 0x268BD2, 0xD33682, 0x2AA198, 0x93A1A1, 0x586E75, 0xCB4B16, 0x859900, 0xB58900, 0x268BD2, 0x6C71C4, 0x2AA198, 0x93A1A1] },
    Look { id: "green", name: "Old screen", ink: 0x4AF626, back: 0x050A05, cursor: 0x4AF626, sixteen: [0x0A140A, 0x2FA81A, 0x3BD41F, 0x6BFF4A, 0x1F7A12, 0x2FA81A, 0x55E03A, 0x9CFF85, 0x2C5A24, 0x4AF626, 0x5CFF3B, 0x9CFF85, 0x3BD41F, 0x55E03A, 0x7DFF60, 0xD6FFCC] },
];
/// The colours in use, all 256 of them
#[derive(Clone, PartialEq)]
pub struct Colours { pub ink: u32, pub back: u32, pub cursor: u32, pub all: Vec<u32> }
/// `id` empty or unknown: as the rest of Hyper
pub fn colours(id: &str, t: &Theme) -> Colours {
    let own = Look { id: "", name: "", ink: t.text.0, back: t.back.0, cursor: t.strong.0, sixteen: if t.dark { [0x2A2A2A, 0xE87074, 0x68BF90, 0xD9AE62, 0x75A3EE, 0xB795EA, 0x66BCCB, 0xCFCFCF, 0x868686, 0xF39598, 0x8FD8B0, 0xEDCB8A, 0x9FC2F8, 0xD0B7F6, 0x93D7E2, 0xF4F4F4] } else { [0x242424, 0xBC343A, 0x1D7349, 0x855800, 0x2A60BE, 0x7D49BA, 0x146C7E, 0x5C5C5C, 0x6C6C6C, 0xCB3238, 0x1A7D4D, 0x935F00, 0x2F6BD2, 0x8D4FCF, 0x0D7689, 0x0A0A0A] } };
    let l = LOOKS.iter().find(|l| l.id == id).unwrap_or(&own);
    let step = |n: u32| if n == 0 { 0 } else { 55 + n * 40 };
    let all = l.sixteen.iter().copied().chain((0..216).map(|n| step(n / 36) << 16 | step(n / 6 % 6) << 8 | step(n % 6))).chain((0..24).map(|n| (8 + n * 10) * 0x010101)).collect();
    Colours { ink: l.ink, back: l.back, cursor: l.cursor, all }
}
/// Weaker, but not so weak that nobody can read it
fn dimmed(a: u32, back: u32) -> u32 {
    thread_local!(static LAST: std::cell::Cell<(u32, u32, u32)> = const { std::cell::Cell::new((0, 0, 0)) });
    let last = LAST.get();
    if (last.0, last.1) == (a, back) { return last.2; }
    let (ink, ground) = (Color(a, 1.0), Color(back, 1.0));
    let least = ink.against(ground).min(4.2);
    let c = (0..10).rev().map(|n| ink.mix(ground, n as f32 * 0.05)).find(|c| c.against(ground) >= least).unwrap_or(ink).0;
    LAST.set((a, back, c));
    c
}
impl Colours {
    fn of(&self, t: &Term, c: u32, usual: u32) -> u32 { match c >> 24 { 1 => t.colours[(c & 255) as usize].unwrap_or(self.all[(c & 255) as usize]), 2 => c & 0xFFFFFF, _ => usual } }
    /// Letters and what is behind them. `None`: the ground shows.
    fn pen(&self, t: &Term, p: &Pen) -> (u32, Option<u32>) {
        let (ink, back) = (t.own[0].unwrap_or(self.ink), t.own[1].unwrap_or(self.back));
        // Bold letters in the first eight colours are the bright ones, as everywhere
        let i = if p.marks & BOLD != 0 && p.ink >> 24 == 1 && p.ink & 255 < 8 { p.ink + 8 } else { p.ink };
        let (mut a, mut b) = (self.of(t, i, ink), (p.back != OWN).then(|| self.of(t, p.back, back)));
        if p.marks & TURNED != 0 { let old = b; b = Some(a); a = old.unwrap_or(back); }
        if p.marks & DIM != 0 { a = dimmed(a, b.unwrap_or(back)); }
        if p.marks & HIDDEN != 0 { a = b.unwrap_or(back); }
        (a, b)
    }
}

/// Lines from U+2500 to U+257F: how thick they are to the left, up, right and down. 1 thin, 2 thick, 3 double. Those with 9 are drawn another way.
const ARMS: &str = "1010 2020 0101 0202 1010 2020 0101 0202 1010 2020 0101 0202 0011 0021 0012 0022 1001 2001 1002 2002 0110 0120 0210 0220 1100 2100 1200 2200 0111 0121 0211 0112 0212 0221 0122 0222 1101 2101 1201 1102 1202 2201 2102 2202 1011 2011 1021 2021 1012 2012 1022 2022 1110 2110 1120 2120 1210 2210 1220 2220 1111 2111 1121 2121 1211 1112 1212 2211 1221 2112 1122 2221 2122 2212 1222 2222 1010 2020 0101 0202 3030 0303 0031 0013 0033 3001 1003 3003 0130 0310 0330 3100 1300 3300 0131 0313 0333 3101 1303 3303 3031 1013 3033 3130 1310 3330 3131 1313 3333 9000 9000 9000 9000 9000 9000 9000 1000 0100 0010 0001 2000 0200 0020 0002 1020 0102 2010 0201";
fn arms(n: u32) -> [u8; 4] { let b = &ARMS.as_bytes()[(n as usize - 0x2500) * 5..][..4]; [b[0] - 48, b[1] - 48, b[2] - 48, b[3] - 48] }
/// Whether `shape` draws it
fn by_hand(n: u32) -> bool { matches!(n, 0x2500..=0x259F | 0x2800..=0x28FF | 0xE0B0 | 0xE0B2) }
/// Signs that look the same in one piece, however many stand in a row
fn joins(n: u32) -> bool { matches!(n, 0x2500 | 0x2501 | 0x2550 | 0x2580..=0x2588 | 0x2591..=0x2594) }
/// `w`: of one cell, `r` can be more of them
fn shape(c: &Canvas, n: u32, r: Rect, w: f32, ink: Color, px: f32) {
    let part = |x: f32, y: f32, w: f32, h: f32| { let s = |v: f32| (v / px).round() * px; let (a, b) = (s(r.x + r.w * x), s(r.y + r.h * y)); c.fill(rect(a, b, s(r.x + r.w * (x + w)) - a, s(r.y + r.h * (y + h)) - b), ink); };
    match n {
        0x2580 => part(0.0, 0.0, 1.0, 0.5), 0x2581..=0x2588 => { let k = (n - 0x2580) as f32 / 8.0; part(0.0, 1.0 - k, 1.0, k); }
        0x2589..=0x258F => part(0.0, 0.0, (0x2590 - n) as f32 / 8.0, 1.0), 0x2590 => part(0.5, 0.0, 0.5, 1.0),
        0x2591..=0x2593 => c.fill(r, ink.a((n - 0x2590) as f32 * 0.25)), 0x2594 => part(0.0, 0.0, 1.0, 0.125), 0x2595 => part(0.875, 0.0, 0.125, 1.0),
        0x2596..=0x259F => { let q = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(n - 0x2596) as usize]; for (b, x, y) in [(1, 0.0, 0.0), (2, 0.5, 0.0), (4, 0.0, 0.5), (8, 0.5, 0.5)] { if q & b != 0 { part(x, y, 0.5, 0.5); } } }
        0x2800..=0x28FF => { let d = (w * 0.16).max(px); for (b, x, y) in [(1, 0, 0), (2, 0, 1), (4, 0, 2), (8, 1, 0), (16, 1, 1), (32, 1, 2), (64, 0, 3), (128, 1, 3)] { if n & b != 0 { c.round(rect(r.x + r.w * (0.27 + 0.46 * x as f32) - d, r.y + r.h * (0.125 + 0.25 * y as f32) - d, 2.0 * d, 2.0 * d), d, ink); } } }
        0xE0B0 => c.triangle((r.x, r.y), (r.right(), r.y + r.h / 2.0), (r.x, r.bottom()), ink), 0xE0B2 => c.triangle((r.right(), r.y), (r.x, r.y + r.h / 2.0), (r.right(), r.bottom()), ink),
        0x2571..=0x2573 => {
            if n != 0x2572 { c.line((r.x, r.bottom()), (r.right(), r.y), ink, 1.2); }
            if n != 0x2571 { c.line((r.x, r.y), (r.right(), r.bottom()), ink, 1.2); } }
        _ => {
            let thin = (w * 0.11 / px).round().max(1.0) * px;
            let snap = |v: f32| (v / px).round() * px;
            let (mx, my) = (snap(r.x + r.w / 2.0 - thin / 2.0), snap(r.y + r.h / 2.0 - thin / 2.0));
            // Round corners
            if (0x256D..=0x2570).contains(&n) {
                let (right, low) = (matches!(n, 0x256D | 0x2570), matches!(n, 0x256D | 0x256E));
                let (cx, cy) = (mx + thin / 2.0, my + thin / 2.0);
                return c.bend((if right { r.right() } else { r.x }, cy), (cx, cy), (cx, if low { r.bottom() } else { r.y }), ink, thin);
            }
            let [l, u, rr, d] = arms(n);
            // Dashes
            let gaps = match n { 0x2504..=0x2507 => 3, 0x2508..=0x250B => 4, 0x254C..=0x254F => 2, _ => 0 };
            if gaps > 0 { let t = if l.max(u) == 2 { thin * 2.0 } else { thin }; for i in 0..gaps { let (a, b) = (i as f32 / gaps as f32, (i as f32 + 0.6) / gaps as f32); if l > 0 { let x = snap(r.x + r.w * a); c.fill(rect(x, my, (snap(r.x + r.w * b) - x).max(px), t), ink); } else { let y = snap(r.y + r.h * a); c.fill(rect(mx, y, t, (snap(r.y + r.h * b) - y).max(px)), ink); } } return; }
            let gap = thin.max(px);
            let across = l == 3 || rr == 3; let upright = u == 3 || d == 3;
            let bar = |kind: u8, flat: bool, from: f32, to: f32| match kind {
                0 => {}
                3 => for off in [-gap, gap] { c.fill(if flat { rect(from, my + off, to - from, thin) } else { rect(mx + off, from, thin, to - from) }, ink); },
                k => { let t = if k == 2 { thin * 2.0 } else { thin }; let o = if k == 2 { thin / 2.0 } else { 0.0 }; c.fill(if flat { rect(from, snap(my - o), to - from, t) } else { rect(snap(mx - o), from, t, to - from) }, ink); }
            };
            // How far each arm reaches over the middle, so that corners close and double ones stay open
            let (ox, oy) = (if upright { gap + thin } else if u == 2 || d == 2 { thin * 1.5 } else { thin }, if across { gap + thin } else if l == 2 || rr == 2 { thin * 1.5 } else { thin });
            bar(l, true, r.x, mx + ox); bar(rr, true, mx - if upright { gap } else { 0.0 }, r.right());
            bar(u, false, r.y, my + oy); bar(d, false, my - if across { gap } else { 0.0 }, r.bottom());
        }
    }
}

/// A part of the text that is marked: lines and cells, the last cell is not in it
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Marked { pub a: (usize, usize), pub b: (usize, usize), pub block: bool }
impl Marked {
    /// Cells of a line in it
    pub fn on(&self, n: usize) -> Option<(usize, usize)> {
        let (a, b) = if self.a <= self.b { (self.a, self.b) } else { (self.b, self.a) };
        if self.block && (a.0..=b.0).contains(&n) { Some((a.1.min(b.1), a.1.max(b.1))).filter(|(x, y)| x < y) } else { on((a, b), n) }
    }
}
fn on((a, b): Span, n: usize) -> Option<(usize, usize)> { (a.0..=b.0).contains(&n).then_some((if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { usize::MAX })).filter(|(x, y)| x < y) }
pub struct Show<'a> { pub font: f32, /** Width and height of a cell */ pub cell: (f32, f32), pub px: f32, pub colours: &'a Colours, pub marked: Option<Marked>, pub found: &'a [Span], /** The one of them that is chosen */ pub at: Option<usize>, pub link: Option<Span>, /** Shape of the cursor, and whether it is filled */ pub cursor: Option<(Shape, bool)>, pub accent: Color }
/// `first`: number of the upper line that can be seen
pub fn draw(c: &Canvas, t: &Term, r: Rect, first: usize, s: &Show) {
    let (w, h) = s.cell;
    let snap = |v: f32| (v / s.px).round() * s.px;
    // Otherwise it can begin between two dots of the screen, and then some cells are a dot wider than others
    let r = Rect { x: snap(r.x), y: snap(r.y), ..r };
    let place = |x: usize, y: f32, n: usize| { let a = snap(r.x + x as f32 * w); rect(a, y, snap(r.x + (x + n) as f32 * w) - a, h) };
    let more = w - cell(Font(Face::Mono, s.font, 400)).0;
    let thin = |k: f32| (s.font * k / s.px).round().max(1.0) * s.px;
    let veil = s.accent.a(if s.accent.vivid() { 0.38 } else if s.accent.light() > 0.5 { 0.2 } else { 0.13 });
    let hit = s.at.and_then(|i| s.found.get(i)).copied();
    // Most cells have the pen of the one before
    let last = std::cell::Cell::new((Pen { marks: u16::MAX, ..Pen::default() }, Color(0, 1.0)));
    let ink = |n: usize, x: usize, p: &Pen| {
        if hit.and_then(|f| on(f, n)).is_some_and(|f| x >= f.0 && x < f.1) { return ink_on(s.accent); }
        if last.get().0 != *p { last.set((*p, Color(s.colours.pen(t, p).0, 1.0))); }
        last.get().1
    };
    // A letter by itself in the middle of its cells `at`. `room`: how wide it may be, larger ones get smaller.
    let single = |l: &str, marks: u16, at: Rect, room: f32, ink: Color| {
        let n = l.chars().next().unwrap_or(' ') as u32;
        if by_hand(n) { return shape(c, n, at, w, ink, s.px); }
        let (heavy, slant) = (if marks & BOLD != 0 { 700 } else { 400 }, marks & ITALIC != 0);
        let mut g = spaced(l, Font(Face::Mono, s.font, heavy), 8, &[], 0.0, slant);
        let (mut x, mut y, (mut a, mut b)) = ((at.w - g.wide) / 2.0, 0.0, g.ink());
        if g.wide > at.w + s.px * 0.6 || b - a > room {
            if b - a > room {
                let less = Font(Face::Mono, ((s.font * room / (b - a) * 4.0).floor() / 4.0).max(1.0), heavy);
                g = spaced(l, less, 8, &[], 0.0, slant);
                (a, b) = g.ink();
                y = (h - cell(less).1) / 2.0;
            }
            x = (at.w - a - b) / 2.0;
        }
        c.row(&g, snap(at.x + x), snap(at.y + y), ink);
    };
    let mut run = String::new();
    let mut inks: Vec<(u32, Color)> = vec![];
    for k in 0..(r.h / h).ceil() as usize + 1 {
        let (n, y) = (first + k, snap(r.y + k as f32 * h));
        if y >= r.bottom() { break; }
        let Some(l) = t.line(n) else { break };
        // What is behind the letters first, in pieces of one colour
        let mut x = 0;
        while x < l.cells.len().min(t.w) { let b = s.colours.pen(t, &l.cells[x].pen).1; let mut e = x + 1; while e < l.cells.len() && (l.cells[e].pen == l.cells[e - 1].pen || s.colours.pen(t, &l.cells[e].pen).1 == b) { e += 1; } if let Some(b) = b { c.fill(place(x, y, e - x), Color(b, 1.0)); } x = e; }
        for (i, f) in s.found.iter().enumerate().skip(s.found.partition_point(|f| f.1.0 < n)).take_while(|f| f.1.0.0 <= n) { if let Some((a, b)) = on(*f, n).map(|(a, b)| (a, b.min(l.cells.len()))).filter(|(a, b)| a < b) { c.fill(place(a, y, b - a), if s.at == Some(i) { s.accent } else { veil }); } }
        if let Some((a, b)) = s.marked.and_then(|m| m.on(n)) { let b = b.min(l.cells.len().max(a + 1)); if a < b { c.fill(place(a, y, b - a), veil); } }
        // Letters of one weight in one go, everything unusual by itself in its own cell
        let mut x = 0;
        while x < l.cells.len().min(t.w) {
            let kind = l.cells[x].pen.marks & (BOLD | ITALIC);
            let font = Font(Face::Mono, s.font, if kind & BOLD != 0 { 700 } else { 400 });
            let from = x;
            run.clear();
            inks.clear();
            while let Some(cell) = l.cells.get(x).filter(|c| x < t.w && c.pen.marks & (BOLD | ITALIC) == kind) {
                let before = run.len();
                t.letter(cell, &mut run);
                let one = run[before..].chars().next().unwrap_or(' ');
                let usual = run.len() - before == one.len_utf8() && (one as u32) < 0x530 && cell.pen.marks & (WIDE | REST) == 0;
                if !usual { run.truncate(before); break; }
                let ink = ink(n, x, &cell.pen);
                let end = inks.last().map_or(0, |i| i.0) + one.len_utf16() as u32;
                match inks.last_mut() { Some(i) if i.1 == ink || one == ' ' => i.0 = end, _ => inks.push((end, ink)) }
                x += 1;
            }
            if !run.trim_end().is_empty() { c.row(&spaced(&run, font, 8, &inks, more, kind & ITALIC != 0), snap(r.x + from as f32 * w), y, inks[0].1); }
            if x > from { continue; }
            let cell = l.cells[x];
            if cell.pen.marks & REST != 0 { x += 1; continue; }
            let ink = ink(n, x, &cell.pen);
            t.letter(&cell, &mut run);
            let mut e = x + if cell.pen.marks & WIDE != 0 { 2 } else { 1 };
            if joins(run.chars().next().unwrap_or(' ') as u32) && hit.and_then(|f| on(f, n)).is_none() { while e < t.w && l.cells.get(e) == Some(&cell) { e += 1; } }
            // Between two spaces a sign may be a little wider than its cell
            let blank = |c: &Cell, own: bool| if c.pen.marks & REST != 0 { own } else { c.empty() };
            let free = cell.pen.marks & WIDE == 0 && l.cells.get(e).is_none_or(|c| blank(c, true)) && (x == 0 || blank(&l.cells[x - 1], false));
            let at = place(x, y, e - x);
            single(&run, cell.pen.marks, at, at.w + if free { w * 0.35 } else { -s.px }, ink);
            x = e;
        }
        // Lines below and through letters
        for (m, at) in [(UNDER, 0.48), (STRIKE, 0.05)] { let mut x = 0; while x < l.cells.len().min(t.w) { if l.cells[x].pen.marks & m == 0 { x += 1; continue; } let p = l.cells[x].pen; let mut e = x; while l.cells.get(e).is_some_and(|c| c.pen.marks & m != 0 && c.pen.ink == p.ink) { e += 1; } let q = place(x, y, e - x); c.fill(rect(q.x, snap(y + h / 2.0 + s.font * at), q.w, thin(0.07)), ink(n, x, &p)); x = e; } }
        if let Some((a, b)) = s.link.and_then(|f| on(f, n)).map(|(a, b)| (a, b.min(l.cells.len()))).filter(|(a, b)| a < b) { let q = place(a, y, b - a); c.fill(rect(q.x, snap(y + h / 2.0 + s.font * 0.48), q.w, thin(0.07)), s.accent); }
    }
    let Some((shape, full)) = s.cursor else { return };
    let (x, y) = t.cursor();
    let n = t.screen() + y;
    if n < first { return; }
    let y = snap(r.y + (n - first) as f32 * h);
    if y + h > r.bottom() + 1.0 { return; }
    let cell = t.line(n).and_then(|l| l.cells.get(x).copied());
    let at = place(x, y, if cell.is_some_and(|c| c.pen.marks & WIDE != 0) { 2 } else { 1 });
    // In a window behind others it is only weaker
    let ink = Color(t.own[2].unwrap_or(s.colours.cursor), if full { 1.0 } else { 0.45 });
    match shape {
        Shape::Bar => c.fill(rect(at.x, y, thin(0.13), h), ink), Shape::Line => c.fill(rect(at.x, y + h - thin(0.13), at.w, thin(0.13)), ink),
        Shape::Block if !full => c.edge(at, 0.0, ink, thin(0.07)),
        Shape::Block => { c.fill(at, ink); if let Some(cell) = cell.filter(|c| !c.empty() && c.pen.marks & REST == 0) { run.clear(); t.letter(&cell, &mut run); single(&run, cell.pen.marks, at, at.w - s.px, ink_on(ink)); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_line_has_its_arms() {
        assert_eq!(ARMS.split(' ').count(), 128);
        for (c, want) in [('─', [1, 0, 1, 0]), ('│', [0, 1, 0, 1]), ('┌', [0, 0, 1, 1]), ('┘', [1, 1, 0, 0]), ('┼', [1, 1, 1, 1]), ('╬', [3, 3, 3, 3]), ('╔', [0, 0, 3, 3]), ('╝', [3, 3, 0, 0]), ('┳', [2, 0, 2, 2]), ('┠', [0, 2, 1, 2]), ('╪', [3, 1, 3, 1]), ('╴', [1, 0, 0, 0]), ('╿', [0, 2, 0, 1]), ('╒', [0, 0, 3, 1]), ('╙', [0, 3, 1, 0])] { assert_eq!(arms(c as u32), want, "{c}"); }
        let c = colours("", &crate::ui::theme());
        assert_eq!((c.all.len(), c.all[16], c.all[231], c.all[232], c.all[255]), (256, 0, 0xFFFFFF, 0x080808, 0xEEEEEE));
        let m = Marked { a: (5, 3), b: (3, 7), block: false };
        assert_eq!((m.on(3), m.on(4), m.on(5), m.on(6)), (Some((7, usize::MAX)), Some((0, usize::MAX)), Some((0, 3)), None));
        assert_eq!(Marked { block: true, ..m }.on(4), Some((3, 7)));
    }
    /// What is drawn of a text in white on black: its dots, how many are in a row, and the cell in dots
    fn dots(s: &str, letters: f32, scale: f32, left: f32) -> (Vec<u32>, usize, usize, usize) {
        let mut t = Term::new(12, 6, 10);
        t.feed(s.as_bytes());
        let cell = super::super::grid(letters, scale);
        let (w, h) = ((cell.0 * scale).round() as usize, (cell.1 * scale).round() as usize);
        let mut f = crate::ui::draw::Surface::default();
        f.size((w * 12) as i32, (h * 6) as i32);
        let colours = Colours { ink: 0xFFFFFF, back: 0, cursor: 0xFFFFFF, all: vec![0xFFFFFF; 256] };
        f.draw(scale, |c| draw(c, &t, rect(left, 0.0, 9999.0, 9999.0), 0, &Show { font: letters, cell, px: 1.0 / scale, colours: &colours, marked: None, found: &[], at: None, link: None, cursor: None, accent: Color(0xFFFFFF, 1.0) }));
        (f.dots().iter().map(|d| d & 0xFFFFFF).collect(), w * 12, w, h)
    }
    /// Frames are closed at every size of letters and of the screen, and round corners go on in the lines next to them
    #[test]
    fn lines_meet() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] { for letters in 8..=26 { for kind in ["╭─┬╮│├┼┤╰┴╯", "┌─┬┐│├┼┤└┴┘", "┏━┳┓┃┣╋┫┗┻┛", "╔═╦╗║╠╬╣╚╩╝"] {
            let k: Vec<String> = kind.chars().map(String::from).collect();
            let line = |a: usize, b: usize, d: usize| format!("{}{}{}{}{}\r\n", k[a], k[1].repeat(3), k[b], k[1].repeat(3), k[d]);
            let empty = format!("{0}   {0}   {0}\r\n", k[4]);
            let (d, wide, w, h) = dots(&[line(0, 2, 3), empty.clone(), line(5, 6, 7), empty, line(8, 9, 10)].concat(), letters as f32, scale, 0.0);
            let name = format!("{kind} {letters} {scale}");
            // Water from outside does not get in
            let mut wet = vec![false; d.len()];
            let mut go = vec![d.len() - 1];
            while let Some(i) = go.pop() {
                if wet[i] || d[i] & 255 > 70 { continue; }
                wet[i] = true;
                go.extend([(i % wide > 0, i.wrapping_sub(1)), (i % wide + 1 < wide, i + 1), (i >= wide, i.wrapping_sub(wide)), (i + wide < d.len(), i + wide)].iter().filter(|g| g.0).map(|g| g.1));
            }
            for (x, y) in [(2, 1), (6, 1), (2, 3), (6, 3)] { assert!(!wet[(y * h + h / 2) * wide + x * w + w / 2], "{name}: a gap"); }
            // The last dots of a corner and the first of its neighbour
            let far = |a: usize, b: usize| (d[a] & 255).abs_diff(d[b] & 255);
            for x in 0..w { assert!(far((h - 1) * wide + x, h * wide + x) < 12, "{name}: a step below the corner"); }
            for y in 0..h { assert!(far(y * wide + w - 1, y * wide + w) < 90, "{name}: a step beside the corner"); }
        } } }
        // All cells are the same, also where the first begins between two dots
        for scale in [1.0, 1.25, 1.5, 1.75] { for letters in 8..=26 {
            let (d, wide, w, _) = dots("█ █ █ █ █ █", letters as f32, scale, 14.0);
            let l: Vec<usize> = d[..wide].chunk_by(|a, b| a == b).map(<[u32]>::len).collect();
            assert!(l[1..l.len() - 1].iter().all(|n| *n == w), "{letters} {scale}: {l:?} instead of {w}");
        } }
    }
    /// Signs are letters in the ink of the text unless they are pictures, and none runs into its neighbours
    #[test]
    fn signs_and_pictures() {
        let grey = |d: u32| (d >> 16 & 255).abs_diff(d & 255) < 3 && (d >> 8 & 255).abs_diff(d & 255) < 3;
        for (letters, scale) in [(12.0, 1.0), (13.0, 1.25), (20.0, 1.5)] {
            for s in ["✳", "✻", "✔", "✓", "●", "◆", "◇", "⏺", "⏵", "☐", "☑", "⚙", "⚠", "→", "★", "☀", "♥", "ℹ", "⏸", "▶", "🔥\u{FE0E}", "⚡\u{FE0E}", "⚠\u{FE0E}", "1\u{20E3}"] {
                let (d, ..) = dots(s, letters, scale, 0.0);
                assert!(d.iter().all(|d| grey(*d)) && d.iter().any(|d| d & 255 > 90), "{s} {letters}");
            }
            for s in ["🔥", "⚠\u{FE0F}", "❤\u{FE0F}", "♥\u{FE0F}", "✅", "👍🏽", "1\u{FE0F}\u{20E3}", "👩\u{200D}🚀", "🏃\u{200D}♀\u{FE0F}"] { assert!(dots(s, letters, scale, 0.0).0.iter().any(|d| !grey(*d)), "{s} {letters}"); }
            for s in ["✳", "⚠", "⚙", "☀", "⏺", "漢", "🔥", "✅", "W", "ﷺ", "⚠\u{FE0F}", "⚠\u{FE0E}", "1\u{FE0F}\u{20E3}", "👍🏽", "e\u{301}"] {
                let mut t = Term::new(12, 1, 1);
                t.feed(s.as_bytes());
                let wide = t.cursor().0;
                let ((a, row, w, _), (b, ..)) = (dots(&format!("x{s}x"), letters, scale, 0.0), dots(&format!("x{}x", " ".repeat(wide)), letters, scale, 0.0));
                assert!((0..a.len()).filter(|i| { let x = i % row; x + 1 < w || x > w * (1 + wide) }).all(|i| (a[i] & 255).abs_diff(b[i] & 255) < 40), "{s} {letters}: over its edge");
            }
        }
        // The same in titles
        let mut f = crate::ui::draw::Surface::default();
        f.size(200, 30);
        for (s, plain) in [("✳ Orbit", true), ("⚠ Orbit", true), ("🔥\u{FE0E} Orbit", true), ("🔥 Orbit", false), ("🖥 Orbit", false)] {
            f.draw(1.0, |c| c.text(s, rect(0.0, 0.0, 200.0, 30.0), crate::ui::draw::medium(12.0), Color(0xFFFFFF, 1.0), crate::ui::draw::Align::Left));
            assert_eq!(f.dots().iter().all(|d| grey(*d)), plain, "{s}");
        }
    }
    /// Frames, signs and cursors at many sizes, for a look
    #[test]
    #[ignore = "only draws"]
    fn sizes() {
        let mut t = Term::new(27, 5, 10);
        t.feed("╭───────────────┬─────────╮\r\n│ ⚙ Mass ✔ 漢字 │ \x1b[1mWgx\x1b[0m \x1b[3mWgx\x1b[0m │\r\n├───────────────┼─────────┤\r\n│ \x1b[4mMoon\x1b[0m ✳ 🔥 ▌█  │ ⣿⣶⣤ ░▒▓ │\r\n╰───────────────┴─────────╯\x1b[2;5H".as_bytes());
        for (theme, look) in [("dark", ""), ("light", "")] { for scale in [1.0, 1.25, 1.5] {
            crate::config::set_for_test("theme", theme);
            let colours = colours(look, &crate::ui::theme());
            let mut f = crate::ui::draw::Surface::default();
            f.size((1050.0 * scale) as i32, (560.0 * scale) as i32);
            f.draw(scale, |c| {
                c.clear(Color(colours.back, 1.0));
                let (mut x, mut y) = (16.0f32, 16.0f32);
                for (n, letters) in [9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 16.0, 18.0, 21.0, 24.0].into_iter().enumerate() {
                    let cell = super::super::grid(letters, scale);
                    let (w, h) = (cell.0 * 27.0, cell.1 * 5.0);
                    if x + w > 1040.0 { (x, y) = (16.0, y + h + 6.0); }
                    draw(c, &t, rect(x, y, w, h), 0, &Show { font: letters, cell, px: 1.0 / scale, colours: &colours, marked: (n % 4 == 1).then_some(Marked { a: (3, 2), b: (3, 9), block: false }), found: &[((1, 4), (1, 8)), ((3, 2), (3, 6))], at: (n % 4 == 2).then_some(0), link: None, cursor: Some(([Shape::Bar, Shape::Block, Shape::Line][n % 3], n % 2 == 0)), accent: Color(colours.ink, 1.0) });
                    x += w + 16.0;
                }
            });
            f.save(&format!("term-sizes-{theme}-{}.bmp", scale * 100.0));
        } }
    }
    #[test]
    fn the_usual_colours_can_be_read() {
        for theme in ["dark", "light"] { for design in ["linux", "clean"] {
            crate::config::set_for_test("theme", theme); crate::config::set_for_test("design", design); crate::config::set_for_test("colors", "plain");
            let c = colours("", &crate::ui::theme());
            let back = Color(c.back, 1.0);
            for (n, x) in c.all.iter().enumerate().take(15).skip(1) { let r = Color(*x, 1.0).against(back); assert!(r >= 4.5, "{theme} {design} {n}: {r:.2}"); }
            for a in [c.ink, c.all[1], c.all[4], c.all[8], 0x999999] { let r = Color(dimmed(a, c.back), 1.0).against(back); assert!(r >= 4.0 || dimmed(a, c.back) == a, "{theme} {a:06X}: {r:.2}"); }
        } }
    }
}
