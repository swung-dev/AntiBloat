//! Puts the work on pages. The preview goes the same way as the printer, so what is seen is what comes out.
use crate::notepad::text::Text;
use std::sync::Arc;
use windows::Win32::{Foundation::*, Graphics::Gdi::*};

pub struct Shot { pub name: String, pub w: usize, pub h: usize, /** Nothing shines through */ pub px: Arc<Vec<u32>> }
#[derive(Clone)]
pub enum Work { Text { text: Text, title: String, tab: usize }, Pictures(Arc<Vec<Shot>>) }
impl Work { pub fn title(&self) -> String { match self { Work::Text { title, .. } => title.clone(), Work::Pictures(l) => match l.len() { 1 => l[0].name.clone(), n => format!("{n} pictures") } } } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Set { /** Millimetres */ pub margin: f32, /** Pictures: 0 whole, 1 the page is full, 2 real size */ pub fit: u32, /** Pictures on one page */ pub many: u32, /** Letters in points */ pub letters: f32, pub numbers: bool, /** Title and page */ pub head: bool, pub grey: bool }
/// Millimetres, already turned
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet { pub w: f32, pub h: f32 }
/// Where on a device the paper begins, and its pixels for a millimetre
#[derive(Clone, Copy)]
pub struct On { pub x: f32, pub y: f32, pub k: (f32, f32) }

type Rows = Vec<(Option<usize>, String)>;
/// How the work is divided. Does not depend on the device.
pub struct Pages { rows: Rows, pub per: usize, pub many: usize }
const HEAD: f32 = 10.0;
/// Width of a letter of Consolas in parts of its size
const WIDE: f32 = 0.5498;
fn mm(points: f32) -> f32 { points * 25.4 / 72.0 }

/// Wrapped rows with line numbers
fn rows(t: &Text, wide: usize, tab: usize) -> Rows {
    let mut out = vec![];
    let mut at = 0;
    for n in 0..t.lines() {
        let b = t.body(at);
        at = t.after_line(at);
        let mut s = String::new();
        let mut col = 0;
        let mut first = true;
        for c in t.slice(b).chars() {
            let many = if c == '\t' { tab - col % tab } else { 1 };
            if col + many > wide { out.push((first.then_some(n + 1), std::mem::take(&mut s))); (first, col) = (false, 0); }
            if c == '\t' { s.extend(std::iter::repeat_n(' ', many)); } else if !c.is_control() { s.push(c); } else { continue; }
            col += many;
        }
        out.push((first.then_some(n + 1), s));
    }
    out
}
impl Pages {
    pub fn new(w: &Work, s: &Set, p: &Sheet) -> Pages {
        match w {
            Work::Text { text, tab, .. } => {
                let one = mm(s.letters);
                let wide = (((p.w - 2.0 * s.margin) / (one * WIDE)) as usize).saturating_sub(if s.numbers { 6 } else { 0 }).max(8);
                let per = (((p.h - 2.0 * s.margin - if s.head { HEAD } else { 0.0 }) / (one * 1.32)) as usize).max(1);
                let rows = rows(text, wide, (*tab).max(1));
                Pages { many: rows.len().div_ceil(per).max(1), rows, per }
            }
            Work::Pictures(l) => Pages { rows: vec![], per: s.many.max(1) as usize, many: l.len().div_ceil(s.many.max(1) as usize).max(1) },
        }
    }
}
/// Columns and rows for so many pictures
fn grid(many: u32, p: &Sheet) -> (usize, usize) { let (a, b) = match many { 0 | 1 => (1, 1), 2 => (1, 2), 3 | 4 => (2, 2), 5 | 6 => (2, 3), _ => (3, 3) }; if p.w > p.h { (b, a) } else { (a, b) } }
pub fn grey(v: u32) -> u32 { let l = ((v >> 16 & 255) * 77 + (v >> 8 & 255) * 151 + (v & 255) * 28) >> 8; v & 0xFF00_0000 | (l * 0x010101) }

/// A piece of text: millimetres from the upper left corner of the paper, size in points, 0 black to 255 white
pub struct Line { pub x: f32, pub y: f32, /** `x` is where it ends */ pub right: bool, pub points: f32, pub ink: u8, pub s: String }
pub fn lines(s: &Set, p: &Sheet, g: &Pages, title: &str, page: usize) -> Vec<Line> {
    let one = mm(s.letters) * WIDE;
    let mut l = vec![];
    if s.head {
        let most = ((p.w - 2.0 * s.margin) / (mm(9.0) * WIDE)) as usize;
        l.push(Line { x: s.margin, y: s.margin, right: false, points: 9.0, ink: 0x60, s: title.chars().take(most.saturating_sub(6)).collect() });
        l.push(Line { x: p.w - s.margin, y: s.margin, right: true, points: 9.0, ink: 0x60, s: (page + 1).to_string() });
    }
    let (top, left) = (s.margin + if s.head { HEAD } else { 0.0 }, s.margin + if s.numbers { 6.0 * one } else { 0.0 });
    for (n, (number, line)) in g.rows.iter().skip(page * g.per).take(g.per).enumerate() {
        let y = top + n as f32 * mm(s.letters) * 1.32;
        if s.numbers && let Some(n) = number { l.push(Line { x: s.margin + 5.0 * one, y, right: true, points: s.letters, ink: 0x90, s: n.to_string() }); }
        if !line.is_empty() { l.push(Line { x: left, y, right: false, points: s.letters, ink: 0, s: line.clone() }); }
    }
    l
}
/// Where a picture lies, in millimetres: x, y, width, height
pub struct Cell { /** Which picture */ pub n: usize, /** Nothing goes over this */ pub cell: (f32, f32, f32, f32), pub at: (f32, f32, f32, f32) }
pub fn cells(s: &Set, p: &Sheet, l: &[Shot], from: usize) -> Vec<Cell> {
    let (cols, lines) = grid(s.many, p);
    let gap = if cols * lines > 1 { 5.0 } else { 0.0 };
    let (cw, ch) = ((p.w - 2.0 * s.margin - gap * (cols - 1) as f32) / cols as f32, (p.h - 2.0 * s.margin - gap * (lines - 1) as f32) / lines as f32);
    l.iter().enumerate().skip(from).take(s.many.max(1) as usize).enumerate().map(|(i, (n, shot))| {
        let (cx, cy) = (s.margin + (i % cols) as f32 * (cw + gap), s.margin + (i / cols) as f32 * (ch + gap));
        let k = match s.fit { 1 => (cw / shot.w as f32).max(ch / shot.h as f32), 2 => 25.4 / 96.0, _ => (cw / shot.w as f32).min(ch / shot.h as f32) };
        let (w, h) = (shot.w as f32 * k, shot.h as f32 * k);
        Cell { n, cell: (cx, cy, cw, ch), at: (cx + (cw - w) / 2.0, cy + (ch - h) / 2.0, w, h) }
    }).collect()
}

pub fn draw(dc: HDC, on: &On, w: &Work, s: &Set, p: &Sheet, g: &Pages, page: usize) {
    let (x, y) = (|v: f32| (on.x + v * on.k.0).round() as i32, |v: f32| (on.y + v * on.k.1).round() as i32);
    match w {
        Work::Text { title, .. } => unsafe {
            SetBkMode(dc, TRANSPARENT);
            let mut font = (0.0, HFONT::default());
            let first = GetCurrentObject(dc, OBJ_FONT);
            for l in lines(s, p, g, title, page) {
                if l.points != font.0 { let new = CreateFontW(-(mm(l.points) * on.k.1).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, windows::core::w!("Consolas")); SelectObject(dc, new.into()); if !font.1.is_invalid() { let _ = DeleteObject(font.1.into()); } font = (l.points, new); }
                SetTextColor(dc, COLORREF(l.ink as u32 * 0x010101));
                let u: Vec<u16> = l.s.encode_utf16().collect();
                let one = mm(l.points) * WIDE;
                let from = if l.right { l.x - u.len() as f32 * one } else { l.x };
                // Every letter in its own column, so that no device rounds a line longer than the paper. Letters that are wider keep their width.
                let gaps: Vec<i32> = (0..u.len()).map(|n| x(from + (n + 1) as f32 * one) - x(from + n as f32 * one)).collect();
                let _ = ExtTextOutW(dc, x(from), y(l.y), ETO_OPTIONS(0), None, windows::core::PCWSTR(u.as_ptr()), u.len() as u32, l.s.chars().all(|c| (c as u32) < 0x1100).then_some(gaps.as_ptr()));
            }
            SelectObject(dc, first);
            if !font.1.is_invalid() { let _ = DeleteObject(font.1.into()); }
        },
        Work::Pictures(l) => for c in cells(s, p, l, page * g.per) {
            let (shot, own): (_, Vec<u32>) = (&l[c.n], if s.grey { l[c.n].px.iter().map(|v| grey(*v)).collect() } else { vec![] });
            let data = if s.grey { &own } else { &*shot.px };
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: shot.w as i32, biHeight: -(shot.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            unsafe {
                let was = SaveDC(dc);
                IntersectClipRect(dc, x(c.cell.0), y(c.cell.1), x(c.cell.0 + c.cell.2), y(c.cell.1 + c.cell.3));
                SetStretchBltMode(dc, HALFTONE);
                let _ = SetBrushOrgEx(dc, 0, 0, None);
                let (l, t) = (x(c.at.0), y(c.at.1));
                StretchDIBits(dc, l, t, x(c.at.0 + c.at.2) - l, y(c.at.1 + c.at.3) - t, 0, 0, shot.w as i32, shot.h as i32, Some(data.as_ptr() as _), &i, DIB_RGB_COLORS, SRCCOPY);
                let _ = RestoreDC(dc, was);
            }
        },
    }
}
/// A page as a picture, `k` pixels for a millimetre
pub fn seen(w: &Work, s: &Set, p: &Sheet, g: &Pages, page: usize, k: f32) -> (usize, usize, Vec<u32>) {
    let (pw, ph) = (((p.w * k).round() as i32).max(1), ((p.h * k).round() as i32).max(1));
    unsafe {
        let dc = CreateCompatibleDC(None);
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: pw, biHeight: -ph, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(b) = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return (1, 1, vec![0xFFFFFFFF]) };
        let old = SelectObject(dc, b.into());
        let _ = PatBlt(dc, 0, 0, pw, ph, WHITENESS);
        draw(dc, &On { x: 0.0, y: 0.0, k: (k, k) }, w, s, p, g, page);
        let _ = GdiFlush();
        let v = std::slice::from_raw_parts(bits as *const u32, (pw * ph) as usize).iter().map(|v| v | 0xFF00_0000).map(|v| if s.grey { grey(v) } else { v }).collect();
        SelectObject(dc, old);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        (pw as usize, ph as usize, v)
    }
}
/// "1-3, 5" as pages from 0 on, each one only once. `None`: that is not a list of pages.
pub fn some(s: &str, many: usize) -> Option<Vec<usize>> {
    let mut l = vec![];
    for part in s.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once(['-', '\u{2013}']).unwrap_or((part, part));
        let n = |t: &str, usual: usize| if t.trim().is_empty() { Some(usual) } else { t.trim().parse::<usize>().ok() };
        let (a, b) = (n(a, 1)?, n(b, many)?);
        if a == 0 || a > b { return None; }
        l.extend((a..=b.min(many)).map(|n| n - 1));
    }
    let mut had = std::collections::HashSet::new();
    l.retain(|n| had.insert(*n));
    (!l.is_empty()).then_some(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub const A4: Sheet = Sheet { w: 210.0, h: 297.0 };
    pub const SET: Set = Set { margin: 18.0, fit: 0, many: 1, letters: 9.5, numbers: true, head: true, grey: false };
    #[test]
    fn breaks_long_lines() {
        let l = rows(&Text::from("one\n\tab\n12345678901\n"), 10, 4);
        assert_eq!(l, [(Some(1), "one".into()), (Some(2), "    ab".into()), (Some(3), "1234567890".into()), (None, "1".into()), (Some(4), "".into())]);
    }
    #[test]
    fn fills_pages() {
        let text: String = (0..200).map(|n| format!("line {n} {}\n", "with many words ".repeat(12))).collect();
        let w = Work::Text { text: Text::from(text.as_str()), title: "A title".into(), tab: 4 };
        for set in [SET, Set { numbers: false, head: false, margin: 5.0, letters: 7.0, ..SET }, Set { letters: 20.0, ..SET }] {
            let g = Pages::new(&w, &set, &A4);
            assert!((4..60).contains(&g.many), "{}", g.many);
            for n in [0, g.many / 2] {
                let (pw, ph, v) = seen(&w, &set, &A4, &g, n, 6.0);
                assert_eq!((pw, ph), (1260, 1782));
                let edge = (set.margin * 6.0) as usize - 6;
                // Nothing in the margins, and something on the page
                assert!(v.iter().enumerate().all(|(i, p)| *p == 0xFFFFFFFF || (edge..pw - edge).contains(&(i % pw)) && (edge..ph - edge + 6).contains(&(i / pw))), "{set:?} {n}");
                assert!(v.iter().filter(|p| **p & 255 < 90).count() > 2000);
            }
        }
    }
    #[test]
    fn pictures_keep_their_shape() {
        let shot = |c: u32| Shot { name: "a".into(), w: 200, h: 100, px: Arc::new(vec![c; 20_000]) };
        let w = Work::Pictures(Arc::new(vec![shot(0xFFFF0000), shot(0xFF00FF00), shot(0xFF0000FF)]));
        let red = |v: &[u32]| v.iter().filter(|p| **p == 0xFFFF0000).count() as f32;
        let one = |set: Set| { let g = Pages::new(&w, &set, &A4); let (_, _, v) = seen(&w, &set, &A4, &g, 0, 2.0); (g.many, red(&v) / 4.0) };
        let near = |a: f32, b: f32| (a - b).abs() / b < 0.02;
        let (n, area) = one(SET); assert!(n == 3 && near(area, 174.0 * 87.0), "{n} {area}");
        let (_, area) = one(Set { fit: 1, ..SET }); assert!(near(area, 174.0 * 261.0), "{area}");
        let (_, area) = one(Set { fit: 2, ..SET }); assert!(near(area, 52.9 * 26.46), "{area}");
        let (n, _) = one(Set { many: 2, ..SET }); assert_eq!(n, 2);
        let set = Set { grey: true, ..SET };
        assert!(seen(&w, &set, &A4, &Pages::new(&w, &set, &A4), 0, 1.0).2.iter().all(|p| p & 255 == p >> 8 & 255));
    }
    #[test]
    fn reads_pages() {
        assert_eq!((some("1-3, 5", 9), some("2-", 4), some("-2,2", 4), some("7", 4), some("3-1", 4), some("x", 4), some("0", 4)), (Some(vec![0, 1, 2, 4]), Some(vec![1, 2, 3]), Some(vec![0, 1]), None, None, None, None));
    }
}
