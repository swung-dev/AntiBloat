//! Direct2D software rendering into a DIB. No GPU memory, no driver in the process.
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Gdi::*},
        UI::WindowsAndMessaging::{ULW_ALPHA, UPDATELAYEREDWINDOWINFO, UpdateLayeredWindow, UpdateLayeredWindowIndirect},
    },
    core::{HSTRING, Interface, w},
};
use windows_numerics::{Matrix3x2, Vector2};
use super::ground::Ground;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn has(&self, (x, y): (f32, f32)) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.bottom() }
    pub fn inset(&self, d: f32) -> Rect { rect(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    fn d2d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() } }
}

/// 0xRRGGBB and opacity
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub u32, pub f32);
/// Cannot be seen, but Windows gives the clicks to us and not to the window behind
pub const TOUCH: Color = Color(0, 1.4 / 255.0);
impl Color {
    pub fn a(self, part: f32) -> Color { Color(self.0, self.1 * part) }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let c = |s: u32| { let (a, b) = ((self.0 >> s & 255) as f32, (o.0 >> s & 255) as f32); ((a + (b - a) * t) as u32) << s };
        Color(c(16) | c(8) | c(0), self.1 + (o.1 - self.1) * t)
    }
    /// Perceived brightness, 0 to 1
    pub fn light(self) -> f32 { ((self.0 >> 16 & 255) as f32 * 0.299 + (self.0 >> 8 & 255) as f32 * 0.587 + (self.0 & 255) as f32 * 0.114) / 255.0 }
    /// Relative luminance (WCAG)
    pub fn bright(self) -> f32 { let l = |s: u32| { let v = (self.0 >> s & 255) as f32 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * l(16) + 0.7152 * l(8) + 0.0722 * l(0) }
    /// Contrast ratio (WCAG), 1 to 21
    pub fn against(self, o: Color) -> f32 { let (a, b) = (self.bright(), o.bright()); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
    /// Has a hue, so it isn't black, white or grey
    pub fn vivid(self) -> bool { let l = [16, 8, 0].map(|s| self.0 >> s & 255); l.iter().max().unwrap() - l.iter().min().unwrap() > 8 }
    /// Lightened or darkened until it has `least` contrast on `ground`
    pub fn seen(self, ground: Color, least: f32) -> Color { let to = Color(if ground.bright() < 0.18 { 0xFFFFFF } else { 0 }, self.1); (0..=20).map(|n| self.mix(to, n as f32 / 20.0)).find(|c| c.against(ground) >= least).unwrap_or(to) }
    fn d2d(self) -> D2D1_COLOR_F { D2D1_COLOR_F { r: (self.0 >> 16 & 255) as f32 / 255.0, g: (self.0 >> 8 & 255) as f32 / 255.0, b: (self.0 & 255) as f32 / 255.0, a: self.1 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face { Text, Icon, Mono }
#[derive(Clone, Copy, PartialEq)]
pub struct Font(pub Face, pub f32, pub i32);
pub const fn text(size: f32) -> Font { Font(Face::Text, size, 400) }
pub const fn medium(size: f32) -> Font { Font(Face::Text, size, 500) }
pub const fn bold(size: f32) -> Font { Font(Face::Text, size, 650) }
pub const fn icon(size: f32) -> Font { Font(Face::Icon, size, 400) }

/// Premultiplied BGRA
pub struct Image { pub w: u32, pub h: u32, pub data: Vec<u8>, made: RefCell<Option<ID2D1Bitmap>> }
impl Image { pub fn new(w: u32, h: u32, data: Vec<u8>) -> Image { assert_eq!(data.len(), (w * h * 4) as usize); Image { w, h, data, made: RefCell::new(None) } } }

struct Tools { d2d: ID2D1Factory, write: IDWriteFactory, dc: ID2D1DCRenderTarget, round: ID2D1StrokeStyle, fonts: RefCell<HashMap<(Face, u32, i32), IDWriteTextFormat>>, /** Text layouts, reused between frames */ texts: RefCell<HashMap<u64, IDWriteTextLayout>>, widths: RefCell<HashMap<u64, f32>>, /** Fonts for signs, see `signs` */ others: RefCell<HashMap<(Face, char), Option<windows::core::PCWSTR>>>, /** Editor rows and brushes */ rows: RefCell<HashMap<u64, Rc<Row>>>, brushes: RefCell<HashMap<u32, ID2D1SolidColorBrush>>, /** Bound DC, rebinding is expensive */ bound: Cell<(isize, i32, i32)> }
thread_local! {
    // Leaked on purpose: Direct2D may already be unloaded when the thread ends
    static TOOLS: RefCell<Option<Rc<std::mem::ManuallyDrop<Tools>>>> = const { RefCell::new(None) };
    static PAINTING: Cell<bool> = const { Cell::new(false) };
}

fn tools<R>(f: impl FnOnce(&Tools) -> R) -> R { let t = TOOLS.with_borrow_mut(|t| t.get_or_insert_with(|| Rc::new(std::mem::ManuallyDrop::new(Tools::new().expect("Direct2D")))).clone()); f(&t) }
/// The last line of a thread that has drawn something and ends. Without it all it needed for that stays, some megabytes each time.
pub fn leave() { if let Some(t) = TOOLS.take().and_then(|t| Rc::try_unwrap(t).ok()) { drop(std::mem::ManuallyDrop::into_inner(t)); } }

fn props() -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() }
}

impl Tools {
    fn new() -> windows::core::Result<Tools> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let round = d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None)?;
            let dc = d2d.CreateDCRenderTarget(&props())?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Tools { write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, dc, d2d, round, fonts: RefCell::default(), texts: RefCell::default(), widths: RefCell::default(), others: RefCell::default(), rows: RefCell::default(), brushes: RefCell::default(), bound: Cell::default() })
        }
    }
    fn bind(&self, dc: HDC, w: i32, h: i32) -> bool {
        let key = (dc.0 as isize, w, h);
        if self.bound.get() == key { return true; }
        let ok = unsafe { self.dc.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h }) }.is_ok();
        self.bound.set(if ok { key } else { (0, 0, 0) });
        ok
    }
    fn has(&self, family: windows::core::PCWSTR) -> bool {
        #[cfg(test)]
        if AS_WINDOWS_10.get() && ["Segoe Fluent Icons", "Segoe UI Variable Text"].contains(&unsafe { family.to_string() }.unwrap_or_default().as_str()) { return false; }
        unsafe { let (mut l, mut n, mut there) = (None, 0, windows::core::BOOL(0)); self.write.GetSystemFontCollection(&mut l, false).is_ok() && l.is_some_and(|l| l.FindFamilyName(family, &mut n, &mut there).is_ok()) && there.as_bool() }
    }
    /// The font changed, drop all cached layouts
    fn fresh(&self) {
        thread_local!(static NOW: RefCell<String> = const { RefCell::new(String::new()) });
        let want = letters();
        if NOW.with_borrow(|n| *n == want) { return; }
        NOW.set(want);
        self.fonts.borrow_mut().clear(); self.others.borrow_mut().clear(); self.texts.borrow_mut().clear(); self.widths.borrow_mut().clear(); self.rows.borrow_mut().clear();
    }
    fn format(&self, f: Font) -> IDWriteTextFormat {
        self.fresh();
        let key = (f.0, (f.1 * 4.0) as u32, f.2);
        if let Some(t) = self.fonts.borrow().get(&key) { return t.clone(); }
        let chosen = letters();
        let own = HSTRING::from(chosen.as_str());
        let own = windows::core::PCWSTR(own.as_ptr());
        let code = HSTRING::from(CODE_FONT.with_borrow(|c| c.0.clone()));
        let code = windows::core::PCWSTR(code.as_ptr());
        let family = match f.0 { Face::Mono if CODE_FONT.with_borrow(|c| !c.0.is_empty()) && self.has(code) => code, Face::Text if !chosen.is_empty() && self.has(own) => own, /* The first of each came with Windows 11, the second is what Windows 10 has */ Face::Text if self.has(w!("Segoe UI Variable Text")) => w!("Segoe UI Variable Text"), Face::Text => w!("Segoe UI"), Face::Icon if self.has(w!("Segoe Fluent Icons")) => w!("Segoe Fluent Icons"), Face::Icon => w!("Segoe MDL2 Assets"), Face::Mono if self.has(w!("Cascadia Mono")) => w!("Cascadia Mono"), Face::Mono => w!("Consolas") };
        unsafe {
            let t = self.write.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT(f.2), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.1.max(1.0), w!("")).expect("font");
            let _ = t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(dots) = self.write.CreateEllipsisTrimmingSign(&t) { let _ = t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &dots); }
            self.fonts.borrow_mut().insert(key, t.clone());
            t
        }
    }
    /// Brush for a part of a text. The colours can come from songs and wallpapers, so there is no end to them.
    fn ink(&self, c: Color) -> Option<ID2D1SolidColorBrush> {
        let mut l = self.brushes.borrow_mut();
        if let Some(b) = l.get(&c.0) { return Some(b.clone()); }
        if l.len() > 200 { l.clear(); }
        let b = unsafe { self.dc.CreateSolidColorBrush(&Color(c.0, 1.0).d2d(), None) }.ok()?;
        l.insert(c.0, b.clone());
        Some(b)
    }
    /// Font for a sign that the font of the text does not have. Windows would take its emoji.
    fn other(&self, f: Font, c: char) -> Option<windows::core::PCWSTR> {
        if let Some(o) = self.others.borrow().get(&(f.0, c)) { return *o; }
        let knows = |family: windows::core::PCWSTR| unsafe {
            let (mut l, mut n, mut there) = (None, 0, windows::core::BOOL(0));
            let _ = self.write.GetSystemFontCollection(&mut l, false);
            l.filter(|l| l.FindFamilyName(family, &mut n, &mut there).is_ok() && there.as_bool()).and_then(|l| l.GetFontFamily(n).ok()?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()?.HasCharacter(c as u32).ok()).is_some_and(|b| b.as_bool())
        };
        let t = self.format(f);
        let mut own = vec![0u16; unsafe { t.GetFontFamilyNameLength() } as usize + 1];
        unsafe { let _ = t.GetFontFamilyName(&mut own); }
        let code = f.0 == Face::Mono;
        let o = if knows(windows::core::PCWSTR(own.as_ptr())) || !code && !knows(w!("Segoe UI Emoji")) { None } else { [w!("Cascadia Mono"), w!("Segoe UI Symbol")].into_iter().skip(!code as usize).find(|n| knows(*n)) };
        self.others.borrow_mut().insert((f.0, c), o);
        o
    }
    /// Signs that are letters take the ink of the text and not a picture. `true`: there are pictures in it.
    fn signs(&self, l: &IDWriteTextLayout, s: &str, f: Font) -> bool {
        if f.0 == Face::Icon || s.is_ascii() { return false; }
        let (mut at, mut before, mut any) = (0, ' ', false);
        let mut left = s.chars().peekable();
        while let Some(c) = left.next() {
            let (n, after) = (c.len_utf16() as u32, left.peek().copied().unwrap_or(' '));
            // Outside of code the small pictures from U+1F000 on stay in colour without U+FE0F, too: the list in Start has them that way
            let sign = match c as u32 { 0x20E3 => false, 0x203C..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 => true, 0x1F000..=0x1FAFF => f.0 == Face::Mono || after == '\u{FE0E}', _ => false };
            // A digit in a box, and signs the font of the text has as letters. A picture made of several is left whole.
            let next = left.clone().nth(1).unwrap_or(' ');
            let own = if after == '\u{20E3}' && c != '\u{FE0F}' { Some((w!("Segoe UI Symbol"), 1)) } else if after == '\u{FE0F}' && before != '\u{200D}' && next != '\u{200D}' { Some((w!("Segoe UI Emoji"), 1 + (next == '\u{20E3}') as u32)) } else { None };
            if let Some((name, more)) = own {
                let _ = unsafe { l.SetFontFamilyName(name, DWRITE_TEXT_RANGE { startPosition: at, length: n + more }) };
                any |= after == '\u{FE0F}';
            } else if sign && !painted(before, c, after) {
                if let Some(name) = self.other(f, c) { let _ = unsafe { l.SetFontFamilyName(name, DWRITE_TEXT_RANGE { startPosition: at, length: n + (after == '\u{FE0E}') as u32 }) }; }
            } else { any |= matches!(c as u32, 0x231A..=0x2B55 | 0xFE0F | 0x1F000..=0x1FAFF); }
            (at, before) = (at + n, c);
        }
        any
    }
    fn layout(&self, s: &str, f: Font, w: f32, h: f32, wraps: bool) -> IDWriteTextLayout {
        // The only sign of ours that the font of Windows 10 does not know: a bar of memory
        let s = if f.0 == Face::Icon && s == "\u{EEA0}" && !self.has(w!("Segoe Fluent Icons")) { "\u{E964}" } else { s };
        let key = same(s, f, (w.to_bits(), h.to_bits(), wraps));
        if let Some(l) = self.texts.borrow().get(&key) { return l.clone(); }
        let u: Vec<u16> = s.encode_utf16().collect();
        let l = unsafe { self.write.CreateTextLayout(&u, &self.format(f), w.max(0.0), h.max(0.0)).expect("text") };
        self.signs(&l, s, f);
        let mut t = self.texts.borrow_mut();
        // Enough for two full windows, then the cache is cleared
        if t.len() > 700 { t.clear(); }
        t.insert(key, l.clone());
        l
    }
}

/// Whether a sign is a picture in colour: by itself, or because of its neighbours. The others are letters.
fn painted(before: char, c: char, after: char) -> bool {
    match after as u32 { 0xFE0E => return false, 0xFE0F | 0x200D | 0x20E3 | 0x1F3FB..=0x1F3FF => return true, _ => {} }
    before == '\u{200D}' || crate::term::wide(c) == 2 || matches!(c as u32, 0x1F1E6..=0x1F1FF)
}
fn same(s: &str, f: Font, more: impl std::hash::Hash) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); (s, f.0 as u8, f.1.to_bits(), f.2).hash(&mut h); more.hash(&mut h); h.finish() }
/// Called when a window closes
pub fn forget_texts() { TOOLS.with_borrow(|t| if let Some(t) = t { t.texts.borrow_mut().clear(); t.texts.borrow_mut().shrink_to_fit(); t.widths.borrow_mut().clear(); t.rows.borrow_mut().clear(); }); }

/// Dominant saturated colour. `None`: the image is grey.
pub fn tint(i: &Image) -> Option<Color> {
    let (mut s, mut all) = ([0f32; 3], 0f32);
    for p in i.data.chunks_exact(4).step_by(3) {
        if p[3] < 128 { continue; }
        let (hi, lo) = (p[0].max(p[1]).max(p[2]) as f32, p[0].min(p[1]).min(p[2]) as f32);
        let w = (hi - lo) / 255.0 * (hi / 255.0);
        if w < 0.12 { continue; }
        for k in 0..3 { s[k] += p[k] as f32 * w; }
        all += w;
    }
    // Ignore small spots
    if all < (i.w * i.h) as f32 / 3.0 * 0.03 { return None; }
    let v = s.map(|v| v / all);
    let k = (215.0 / v[0].max(v[1]).max(v[2]).max(1.0)).max(1.0);
    let b = |x: f32| (x * k).min(255.0) as u32;
    Some(Color(b(v[2]) << 16 | b(v[1]) << 8 | b(v[0]), 1.0))
}

/// Names of all fonts, as Windows writes them in English or in its own language
pub fn families() -> Vec<String> {
    tools(|t| unsafe {
        let mut l = None;
        if t.write.GetSystemFontCollection(&mut l, false).is_err() { return vec![]; }
        let Some(l) = l else { return vec![] };
        let mut o: Vec<String> = (0..l.GetFontFamilyCount()).filter_map(|n| {
            let names = l.GetFontFamily(n).ok()?.GetFamilyNames().ok()?;
            let (mut at, mut there) = (0, windows::core::BOOL(0));
            let _ = names.FindLocaleName(windows::core::w!("en-us"), &mut at, &mut there);
            let at = if there.as_bool() { at } else { 0 };
            let mut b = vec![0u16; names.GetStringLength(at).ok()? as usize + 1];
            names.GetString(at, &mut b).ok()?;
            Some(String::from_utf16_lossy(&b[..b.len() - 1]))
        }).filter(|s| !s.starts_with('@')).collect();
        o.sort_by_key(|s| s.to_lowercase());
        o.dedup();
        o
    })
}
pub fn has_font(name: &str) -> bool { name.is_empty() || tools(|t| { let h = HSTRING::from(name); t.has(windows::core::PCWSTR(h.as_ptr())) }) }
pub fn width(s: &str, f: Font) -> f32 {
    tools(|t| {
        t.fresh();
        let key = same(s, f, 0u8);
        if let Some(w) = t.widths.borrow().get(&key) { return *w; }
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { if let Ok(l) = t.write.CreateTextLayout(&u, &t.format(f), 9999.0, 99.0) { t.signs(&l, s, f); let _ = l.GetMetrics(&mut m); } }
        let mut l = t.widths.borrow_mut();
        if l.len() > 4000 { l.clear(); }
        l.insert(key, m.widthIncludingTrailingWhitespace);
        m.widthIncludingTrailingWhitespace
    })
}
pub fn height(s: &str, f: Font, w: f32) -> f32 {
    tools(|t| unsafe { let l = t.layout(s, f, w, 9999.0, true); let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP); let mut m = DWRITE_TEXT_METRICS::default(); let _ = l.GetMetrics(&mut m); m.height })
}

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const CODE: u8 = 4;
pub const STRIKE: u8 = 8;
pub const LINK: u8 = 16;
/// Wrapped text with styled spans
pub struct Rich { l: IDWriteTextLayout, pub h: f32 }
impl Rich {
    /// `spans`: start, length, style, in UTF-16 units
    pub fn new(s: &str, f: Font, w: f32, spans: &[(u32, u32, u8)], link: Color) -> Rich {
        tools(|t| unsafe {
            let u: Vec<u16> = s.encode_utf16().collect();
            let l = t.write.CreateTextLayout(&u, &t.format(f), w.max(1.0), 1e6).expect("text");
            let _ = l.SetWordWrapping(if f.0 == Face::Mono { DWRITE_WORD_WRAPPING_NO_WRAP } else { DWRITE_WORD_WRAPPING_WRAP });
            let _ = l.SetTrimming(&DWRITE_TRIMMING::default(), None);
            let high = (f.1 * if f.1 > 18.0 { 1.3 } else { 1.52 }).round();
            let _ = l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, high, (high / 2.0 + f.1 * 0.36).round());
            for (from, n, st) in spans {
                let r = DWRITE_TEXT_RANGE { startPosition: *from, length: *n };
                if st & BOLD != 0 { let _ = l.SetFontWeight(DWRITE_FONT_WEIGHT(f.2.max(400) + 280), r); }
                if st & ITALIC != 0 { let _ = l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r); }
                if st & CODE != 0 { let _ = l.SetFontFamilyName(if t.has(w!("Cascadia Mono")) { w!("Cascadia Mono") } else { w!("Consolas") }, r); let _ = l.SetFontSize(f.1 * 0.9, r); }
                if st & STRIKE != 0 { let _ = l.SetStrikethrough(true, r); }
                if st & LINK != 0 && let Some(b) = t.ink(link) { let _ = l.SetDrawingEffect(&b, r); }
            }
            t.signs(&l, s, f);
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            Rich { l, h: m.height }
        })
    }
}
thread_local!(static WINDOWS_FONT: Cell<bool> = const { Cell::new(false) });
/// The windows of this thread keep the font of Windows
pub fn windows_font() { WINDOWS_FONT.set(true); }
/// The chosen font, empty for that of Windows
fn letters() -> String { if WINDOWS_FONT.get() { String::new() } else { crate::config::cfg().get("font").into() } }
/// Editor font and ligatures for this thread's windows
pub fn code_font(name: &str, plain: bool) {
    let new = (name.to_string(), plain);
    if CODE_FONT.with_borrow(|c| *c == new) { return; }
    CODE_FONT.set(new);
    tools(|t| { t.fonts.borrow_mut().clear(); t.others.borrow_mut().clear(); t.texts.borrow_mut().clear(); t.widths.borrow_mut().clear(); t.rows.borrow_mut().clear(); });
}
thread_local!(static CODE_FONT: RefCell<(String, bool)> = const { RefCell::new((String::new(), false)) });

/// One laid-out editor row, positions in UTF-16 units
pub struct Row { l: IDWriteTextLayout, n: u32, pub wide: f32, /** Fixed pitch: width of a character */ even: Option<f32>, /** Left and right end of what can be seen */ ink: Cell<Option<(f32, f32)>>, /** Cached picture of rows with emoji, which are slow to draw */ keeps: Option<f32>, pic: RefCell<Option<(f32, Color, ID2D1Bitmap)>> }
/// Character width and row height of the editor font
pub fn cell(f: Font) -> (f32, f32) { (width("0000000000", f) / 10.0, (f.1 * 1.42).round()) }
/// `inks`: end of each colour. `tab`: tab width in characters.
pub fn row(s: &str, f: Font, tab: usize, inks: &[(u32, Color)]) -> Rc<Row> { spaced(s, f, tab, inks, 0.0, false) }
/// `more`: room after each letter. `slant`: italic.
pub fn spaced(s: &str, f: Font, tab: usize, inks: &[(u32, Color)], more: f32, slant: bool) -> Rc<Row> {
    let (w, high) = cell(f);
    tools(|t| {
        let key = { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); for (n, c) in inks { (n, c.0).hash(&mut h); } same(s, f, (tab, more.to_bits(), slant, h.finish())) };
        if let Some(r) = t.rows.borrow().get(&key) { return r.clone(); }
        let u: Vec<u16> = s.encode_utf16().collect();
        let r = unsafe {
            let l = t.write.CreateTextLayout(&u, &t.format(f), 1e7, high).expect("text");
            // Fallback fonts must not shift the baseline
            let _ = l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, high, high / 2.0 + f.1 * 0.35);
            let _ = l.SetIncrementalTabStop(w * tab.max(1) as f32);
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 };
            if slant { let _ = l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, all); }
            if more != 0.0 && let Ok(l) = l.cast::<IDWriteTextLayout1>() { let _ = l.SetCharacterSpacing(0.0, more, 0.0, all); }
            let painted = t.signs(&l, s, f);
            if CODE_FONT.with_borrow(|c| c.1) && let Ok(y) = t.write.CreateTypography() {
                for tag in [DWRITE_FONT_FEATURE_TAG_STANDARD_LIGATURES, DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_LIGATURES, DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_ALTERNATES] { let _ = y.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: tag, parameter: 0 }); }
                let _ = l.SetTypography(&y, all);
            }
            let mut at = 0;
            for (to, c) in inks {
                if let Some(b) = t.ink(*c) { let _ = l.SetDrawingEffect(&b, DWRITE_TEXT_RANGE { startPosition: at, length: to.saturating_sub(at) }); }
                at = *to;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            let even = s.bytes().all(|b| (32..127).contains(&b)).then_some(w + more);
            let keeps = (m.width < 4000.0 && painted).then_some(high);
            Rc::new(Row { l, keeps, ink: Cell::new(None), pic: RefCell::new(None), n: u.len() as u32, wide: even.map_or(m.widthIncludingTrailingWhitespace, |w| w * u.len() as f32), even })
        };
        let mut l = t.rows.borrow_mut();
        // Those with emoji are pictures and take more
        if l.len() > if r.keeps.is_some() { 150 } else { 600 } { l.clear(); }
        l.insert(key, r.clone());
        r
    })
}
impl Row {
    /// Only for a few letters: left and right end of what can be seen of them
    pub fn ink(&self) -> (f32, f32) {
        if let Some(i) = self.ink.get() { return i; }
        const ROOM: f32 = 1024.0;
        let i = unsafe { let _ = self.l.SetMaxWidth(ROOM); self.l.GetOverhangMetrics().map_or((0.0, self.wide), |o| (-o.left, ROOM + o.right)) };
        self.ink.set(Some(i));
        i
    }
    pub fn x(&self, n: u32) -> f32 {
        if let Some(w) = self.even { return n as f32 * w; }
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = self.l.HitTestTextPosition(n, false, &mut x, &mut y, &mut m); }
        x
    }
    pub fn near(&self, x: f32) -> u32 {
        if let Some(w) = self.even { return ((x / w).round().max(0.0) as u32).min(self.n); }
        let (mut after, mut inside, mut m) = (windows::core::BOOL(0), windows::core::BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = self.l.HitTestPoint(x, 2.0, &mut after, &mut inside, &mut m); }
        (m.textPosition + if after.as_bool() { m.length } else { 0 }).min(self.n)
    }
    /// Selection boxes. More than one with bidirectional text.
    pub fn boxes(&self, a: u32, b: u32) -> Vec<(f32, f32)> {
        if a >= b { return vec![]; }
        if self.even.is_some() { return vec![(self.x(a), self.x(b) - self.x(a))]; }
        let mut n = 0;
        unsafe {
            let _ = self.l.HitTestTextRange(a, b - a, 0.0, 0.0, None, &mut n);
            let mut l = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
            if self.l.HitTestTextRange(a, b - a, 0.0, 0.0, Some(&mut l), &mut n).is_err() { return vec![]; }
            l.iter().map(|m| (m.left, m.width)).collect()
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Center, Right }

pub struct Canvas<'a> { t: &'a Tools, on: ID2D1RenderTarget, brush: ID2D1SolidColorBrush, pub fade: Cell<f32>, /** Surface position and scale */ at: Option<POINT>, scale: f32 }

impl Canvas<'_> {
    fn paint(&self, c: Color) -> &ID2D1SolidColorBrush { unsafe { self.brush.SetColor(&c.a(self.fade.get()).d2d()); } &self.brush }
    pub fn at(&self) -> Option<POINT> {
        self.at.map(|p| { let mut m = Matrix3x2::default(); unsafe { self.on.GetTransform(&mut m); } POINT { x: p.x + m.m31.round() as i32, y: p.y + m.m32.round() as i32 } })
    }
    pub fn scale(&self) -> f32 { self.scale }
    fn brushes(&self, g: &Ground) -> Vec<ID2D1Brush> {
        match g {
            Ground::Nothing => self.paint(TOUCH).cast().into_iter().collect(),
            Ground::Flat(c) => self.paint(*c).cast().into_iter().collect(),
            Ground::Glass(i, r, veil) => {
                self.made(i);
                let fit = Matrix3x2 { m11: r.w / i.w as f32, m12: 0.0, m21: 0.0, m22: r.h / i.h as f32, m31: r.x, m32: r.y };
                let glass = i.made.borrow().as_ref().and_then(|b| unsafe { self.on.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), Some(&D2D1_BRUSH_PROPERTIES { opacity: self.fade.get(), transform: fit })) }.ok()).and_then(|b| b.cast().ok());
                glass.into_iter().chain(self.paint(*veil).cast()).collect()
            }
        }
    }
    pub fn fill_with(&self, r: Rect, radius: f32, g: &Ground) {
        let k = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        for b in self.brushes(g) { unsafe { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: k, radiusY: k }, &b); } }
    }
    pub fn tiled(&self, i: &Image, r: Rect, radius: f32) {
        self.made(i);
        let made = i.made.borrow();
        let Some(b) = made.as_ref() else { return };
        let k = 1.0 / self.scale;
        unsafe {
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            if let Ok(b) = self.on.CreateBitmapBrush(b, Some(&how), Some(&D2D1_BRUSH_PROPERTIES { opacity: self.fade.get(), transform: Matrix3x2 { m11: k, m12: 0.0, m21: 0.0, m22: k, m31: r.x, m32: r.y } })) { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b); }
        }
    }
    fn made(&self, i: &Image) {
        if i.made.borrow().is_none() {
            let p = D2D1_BITMAP_PROPERTIES { pixelFormat: props().pixelFormat, dpiX: 96.0, dpiY: 96.0 };
            *i.made.borrow_mut() = unsafe { self.on.CreateBitmap(D2D_SIZE_U { width: i.w, height: i.h }, Some(i.data.as_ptr() as _), i.w * 4, &p) }.ok();
        }
    }
    pub fn clear(&self, c: Color) { unsafe { self.on.Clear(Some(&c.d2d())); } }
    pub fn fill(&self, r: Rect, c: Color) { unsafe { self.on.FillRectangle(&r.d2d(), self.paint(c)); } }
    pub fn round(&self, r: Rect, radius: f32, c: Color) {
        let k = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        unsafe { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: k, radiusY: k }, self.paint(c)); }
    }
    pub fn edge(&self, r: Rect, radius: f32, c: Color, thick: f32) {
        let r = r.inset(thick / 2.0);
        unsafe { self.on.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, self.paint(c), thick, None); }
    }
    /// Stacked translucent boxes, cheaper than a blur
    pub fn shadow(&self, r: Rect, radius: f32, reach: f32, dark: f32) {
        let n = 10;
        for i in 0..n { let d = reach * (1.0 - i as f32 / n as f32); self.round(Rect { x: r.x - d, y: r.y - d + reach * 0.25, w: r.w + 2.0 * d, h: r.h + 2.0 * d }, radius + d, Color(0, dark / n as f32)); }
    }
    pub fn glow(&self, r: Rect, radius: f32, reach: f32, c: Color) { let n = 8; for i in 0..n { let d = reach * (1.0 - i as f32 / n as f32); self.round(r.inset(-d), radius + d, c.a(1.0 / n as f32)); } }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), c: Color, thick: f32) { unsafe { self.on.DrawLine(Vector2 { x: a.0, y: a.1 }, Vector2 { x: b.0, y: b.1 }, self.paint(c), thick, &self.t.round); } }
    pub fn triangle(&self, a: (f32, f32), b: (f32, f32), d: (f32, f32), c: Color) {
        let v = |p: (f32, f32)| Vector2 { x: p.0, y: p.1 };
        let shape = || -> windows::core::Result<ID2D1PathGeometry> { unsafe { let g = self.t.d2d.CreatePathGeometry()?; let s = g.Open()?; s.BeginFigure(v(a), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(v(b)); s.AddLine(v(d)); s.EndFigure(D2D1_FIGURE_END_CLOSED); s.Close()?; Ok(g) } };
        if let Ok(g) = shape() { unsafe { self.on.FillGeometry(&g, self.paint(c), None); } }
    }
    /// Filled, or a line of this thickness
    pub fn oval(&self, r: Rect, c: Color, thick: Option<f32>) { let e = D2D1_ELLIPSE { point: Vector2 { x: r.x + r.w / 2.0, y: r.y + r.h / 2.0 }, radiusX: r.w / 2.0, radiusY: r.h / 2.0 }; unsafe { match thick { Some(t) => self.on.DrawEllipse(&e, self.paint(c), t, None), None => self.on.FillEllipse(&e, self.paint(c)) } } }
    /// Straight from point to point. A line of a thickness, or filled.
    pub fn poly(&self, p: &[(f32, f32)], closed: bool, c: Color, thick: Option<f32>) {
        let v = |p: &(f32, f32)| Vector2 { x: p.0, y: p.1 };
        let Some(first) = p.first() else { return };
        let shape = || -> windows::core::Result<ID2D1PathGeometry> { unsafe { let g = self.t.d2d.CreatePathGeometry()?; let s = g.Open()?; s.BeginFigure(v(first), D2D1_FIGURE_BEGIN_FILLED); for q in &p[1..] { s.AddLine(v(q)); } s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }); s.Close()?; Ok(g) } };
        if let Ok(g) = shape() { unsafe { match thick { Some(t) => self.on.DrawGeometry(&g, self.paint(c), t, &self.t.round), None => self.on.FillGeometry(&g, self.paint(c), None) } } }
    }
    pub fn path(&self, p: &[(f32, f32)], c: Color, thick: f32) { for q in p.windows(2) { self.line(q[0], q[1], c, thick); } }
    /// From `a` around the corner `at` to `b`, with ends that are cut off straight
    pub fn bend(&self, a: (f32, f32), at: (f32, f32), b: (f32, f32), c: Color, thick: f32) {
        let v = |p: (f32, f32)| Vector2 { x: p.0, y: p.1 };
        let (da, db) = ((a.0 - at.0, a.1 - at.1), (b.0 - at.0, b.1 - at.1));
        let k = da.0.hypot(da.1).min(db.0.hypot(db.1));
        // The same way from the corner towards an end
        let from = |d: (f32, f32)| (at.0 + d.0.signum() * k * (d.0 != 0.0) as u8 as f32, at.1 + d.1.signum() * k * (d.1 != 0.0) as u8 as f32);
        let turn = if da.0 * db.1 - da.1 * db.0 < 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE };
        let shape = || -> windows::core::Result<ID2D1PathGeometry> { unsafe { let g = self.t.d2d.CreatePathGeometry()?; let s = g.Open()?; s.BeginFigure(v(a), D2D1_FIGURE_BEGIN_HOLLOW); s.AddLine(v(from(da))); s.AddArc(&D2D1_ARC_SEGMENT { point: v(from(db)), size: D2D_SIZE_F { width: k, height: k }, rotationAngle: 0.0, sweepDirection: turn, arcSize: D2D1_ARC_SIZE_SMALL }); s.AddLine(v(b)); s.EndFigure(D2D1_FIGURE_END_OPEN); s.Close()?; Ok(g) } };
        if let Ok(g) = shape() { unsafe { self.on.DrawGeometry(&g, self.paint(c), thick, None); } }
    }
    pub fn ring(&self, x: f32, y: f32, radius: f32, part: f32, thick: f32, rest: Color, c: Color) {
        unsafe {
            if rest.1 > 0.0 { self.on.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius }, self.paint(rest), thick, None); }
            let part = part.clamp(0.0, 0.9995);
            if part < 0.004 { return; }
            let end = part * std::f32::consts::TAU;
            let draw = || -> windows::core::Result<()> {
                let g = self.t.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                s.BeginFigure(Vector2 { x, y: y - radius }, D2D1_FIGURE_BEGIN_HOLLOW);
                s.AddArc(&D2D1_ARC_SEGMENT { point: Vector2 { x: x + radius * end.sin(), y: y - radius * end.cos() }, size: D2D_SIZE_F { width: radius, height: radius }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: if part > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
                s.EndFigure(D2D1_FIGURE_END_OPEN);
                s.Close()?;
                self.on.DrawGeometry(&g, self.paint(c), thick, &self.t.round);
                Ok(())
            };
            let _ = draw();
        }
    }
    fn gradient(&self, a: (f32, f32), b: (f32, f32), stops: &[(f32, Color)]) -> Option<ID2D1LinearGradientBrush> {
        let s: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.a(self.fade.get()).d2d() }).collect();
        unsafe {
            let all = self.on.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.on.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: a.0, y: a.1 }, endPoint: Vector2 { x: b.0, y: b.1 } }, None, &all).ok()
        }
    }
    /// Square of size `k` minus a quarter circle. `right`, `low`: which corner is kept.
    pub fn wedge(&self, k: f32, right: bool, low: bool, c: Color) {
        let v = |x: f32, y: f32| Vector2 { x: if right { k - x } else { x }, y: if low { k - y } else { y } };
        let shape = || -> windows::core::Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.t.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                s.BeginFigure(v(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
                s.AddLine(v(k, 0.0));
                s.AddArc(&D2D1_ARC_SEGMENT { point: v(0.0, k), size: D2D_SIZE_F { width: k, height: k }, rotationAngle: 0.0, sweepDirection: if right == low { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_CLOCKWISE }, arcSize: D2D1_ARC_SIZE_SMALL });
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                s.Close()?;
                Ok(g)
            }
        };
        if let Ok(g) = shape() { unsafe { self.on.FillGeometry(&g, self.paint(c), None); } }
    }
    /// Border with a diagonal gradient
    pub fn lit(&self, r: Rect, radius: f32, stops: &[(f32, Color)]) {
        let i = r.inset(0.5);
        if let Some(b) = self.gradient((r.x, r.y), (r.right(), r.bottom()), stops) { unsafe { self.on.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: i.d2d(), radiusX: radius, radiusY: radius }, &b, 1.0, None); } }
    }
    pub fn blend(&self, r: Rect, radius: f32, a: (f32, f32), b: (f32, f32), stops: &[(f32, Color)]) {
        if let Some(b) = self.gradient(a, b, stops) { unsafe { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b); } }
    }
    /// Shape that grows out of the bottom edge, with concave corners of size `f`. `corner`: it also touches the right edge.
    fn tab(&self, r: Rect, k: f32, f: f32, corner: bool, full: bool) -> windows::core::Result<ID2D1PathGeometry> {
        let v = |x: f32, y: f32| Vector2 { x, y };
        unsafe {
            let g = self.t.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            let arc = |x: f32, y: f32, size: f32, with: bool| if size < 0.5 { s.AddLine(v(x, y)) } else { s.AddArc(&D2D1_ARC_SEGMENT { point: v(x, y), size: D2D_SIZE_F { width: size, height: size }, rotationAngle: 0.0, sweepDirection: if with { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: D2D1_ARC_SIZE_SMALL }) };
            s.BeginFigure(v(r.x - f, r.bottom()), if full { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            arc(r.x, r.bottom() - f, f, false);
            s.AddLine(v(r.x, r.y + k));
            arc(r.x + k, r.y, k, true);
            if corner {
                s.AddLine(v(r.right() - f, r.y));
                arc(r.right(), r.y - f, f, false);
                if full { s.AddLine(v(r.right(), r.bottom())); }
            } else {
                s.AddLine(v(r.right() - k, r.y));
                arc(r.right(), r.y + k, k, true);
                s.AddLine(v(r.right(), r.bottom() - f));
                arc(r.right() + f, r.bottom(), f, false);
            }
            s.EndFigure(if full { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            s.Close()?;
            Ok(g)
        }
    }
    /// Shape that hangs from the top edge, with concave corners of size `f`
    fn curtain(&self, r: Rect, k: f32, f: f32, full: bool) -> windows::core::Result<ID2D1PathGeometry> {
        let v = |x: f32, y: f32| Vector2 { x, y };
        let (k, f) = (k.min(r.h / 2.0).min(r.w / 2.0), f.min(r.h / 2.0));
        unsafe {
            let g = self.t.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            let arc = |x: f32, y: f32, size: f32, with: bool| if size < 0.5 { s.AddLine(v(x, y)) } else { s.AddArc(&D2D1_ARC_SEGMENT { point: v(x, y), size: D2D_SIZE_F { width: size, height: size }, rotationAngle: 0.0, sweepDirection: if with { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: D2D1_ARC_SIZE_SMALL }) };
            s.BeginFigure(v(r.x - f, r.y), if full { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            arc(r.x, r.y + f, f, true);
            s.AddLine(v(r.x, r.bottom() - k));
            arc(r.x + k, r.bottom(), k, false);
            s.AddLine(v(r.right() - k, r.bottom()));
            arc(r.right(), r.bottom() - k, k, false);
            s.AddLine(v(r.right(), r.y + f));
            arc(r.right() + f, r.y, f, true);
            s.EndFigure(if full { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            s.Close()?;
            Ok(g)
        }
    }
    /// Fills `curtain` and draws its outline. `across`: left and right end of the gradient.
    #[allow(clippy::too_many_arguments)]
    pub fn hung(&self, r: Rect, k: f32, f: f32, back: &Ground, dark: f32, across: (f32, f32), line: &[(f32, Color)]) {
        // The shadow continues behind the edge
        let deep = Rect { y: r.y - 40.0, h: r.h + 40.0, ..r };
        if dark > 0.0 { self.clipped(Rect { x: r.x - 60.0, y: r.y + 0.5, w: r.w + 120.0, h: r.h + 60.0 }, || self.shadow(deep, k, 14.0, dark)); }
        let inner = Rect { x: r.x + 0.5, w: r.w - 1.0, h: r.h - 0.5, ..r };
        self.clipped(Rect { x: r.x - f - 1.0, y: r.y + 0.5, w: r.w + 2.0 * f + 2.0, h: r.h + 1.0 }, || unsafe {
            if let Ok(g) = self.curtain(r, k, f, true) { for b in self.brushes(back) { self.on.FillGeometry(&g, &b, None); } }
            if let (Ok(g), Some(b)) = (self.curtain(inner, k, f, false), self.gradient((across.0, 0.0), (across.1, 0.0), line)) { self.on.DrawGeometry(&g, &b, 1.0, None); }
        });
    }
    /// The bar's line at height `y`, curving down at both sides of each gap
    pub fn rail(&self, y: f32, across: (f32, f32), gaps: &[(f32, f32)], f: f32, line: &[(f32, Color)]) {
        let v = |x: f32, y: f32| Vector2 { x, y };
        let shape = || -> windows::core::Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.t.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                let arc = |x: f32, y: f32| s.AddArc(&D2D1_ARC_SEGMENT { point: v(x, y), size: D2D_SIZE_F { width: f, height: f }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL });
                s.BeginFigure(v(across.0, y), D2D1_FIGURE_BEGIN_HOLLOW);
                for (a, b) in gaps {
                    s.AddLine(v(a + 0.5 - f, y));
                    arc(a + 0.5, y + f);
                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                    s.BeginFigure(v(b - 0.5, y + f), D2D1_FIGURE_BEGIN_HOLLOW);
                    arc(b - 0.5 + f, y);
                }
                s.AddLine(v(across.1, y));
                s.EndFigure(D2D1_FIGURE_END_OPEN);
                s.Close()?;
                Ok(g)
            }
        };
        if let (Ok(g), Some(b)) = (shape(), self.gradient((across.0, 0.0), (across.1, 0.0), line)) { unsafe { self.on.DrawGeometry(&g, &b, 1.0, None); } }
    }
    /// Fills `tab` with shadow, sheen and outline
    #[allow(clippy::too_many_arguments)]
    pub fn grown(&self, r: Rect, k: f32, f: f32, corner: bool, back: &Ground, dark: f32, wash: &[(f32, Color)], line: &[(f32, Color)]) {
        // The shadow continues behind the edge
        let deep = Rect { w: r.w + if corner { 40.0 } else { 0.0 }, h: r.h + 40.0, ..r };
        self.clipped(Rect { x: r.x - 60.0, y: r.y - 60.0, w: r.w + if corner { 60.0 } else { 120.0 }, h: r.h + 60.0 }, || self.shadow(deep, k, 14.0, dark));
        unsafe {
            if let Ok(g) = self.tab(r, k, f, corner, true) {
                for b in self.brushes(back) { self.on.FillGeometry(&g, &b, None); }
                if let Some(b) = self.gradient((0.0, r.y), (0.0, r.bottom()), wash) { self.on.FillGeometry(&g, &b, None); }
            }
            let inner = Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h };
            if let (Ok(g), Some(b)) = (self.tab(inner, k, f, corner, false), self.gradient((r.x, r.y), (r.right(), r.bottom()), line)) { self.on.DrawGeometry(&g, &b, 1.0, None); }
        }
    }
    /// Smooth graph with a fill that fades out
    pub fn graph(&self, p: &[(f32, f32)], bottom: f32, c: Color) {
        if p.len() < 2 { return; }
        let v = |q: (f32, f32)| Vector2 { x: q.0, y: q.1 };
        let shape = |full: bool| -> windows::core::Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.t.d2d.CreatePathGeometry()?;
                let s = g.Open()?;
                s.BeginFigure(v(if full { (p[0].0, bottom) } else { p[0] }), if full { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                if full { s.AddLine(v(p[0])); }
                for q in p.windows(2) { let m = (q[0].0 + q[1].0) / 2.0; s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v((m, q[0].1)), point2: v((m, q[1].1)), point3: v(q[1]) }); }
                if full { s.AddLine(v((p[p.len() - 1].0, bottom))); }
                s.EndFigure(if full { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                s.Close()?;
                Ok(g)
            }
        };
        let top = p.iter().fold(bottom, |a, q| a.min(q.1));
        if let (Ok(g), Some(b)) = (shape(true), self.gradient((0.0, top), (0.0, bottom), &[(0.0, c.a(0.34)), (1.0, c.a(0.0))])) { unsafe { self.on.FillGeometry(&g, &b, None); } }
        if let Ok(g) = shape(false) { unsafe { self.on.DrawGeometry(&g, self.paint(c), 2.0, None); } }
    }
    /// One line, vertically centred, with an ellipsis if it is too long
    pub fn text(&self, s: &str, r: Rect, f: Font, c: Color, a: Align) {
        if s.is_empty() || r.w <= 0.0 { return; }
        let l = self.t.layout(s, f, r.w, r.h, false);
        unsafe {
            let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = l.SetTextAlignment(match a { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING });
            if noting() { let mut m = DWRITE_TEXT_METRICS::default(); let _ = l.GetMetrics(&mut m); self.note(s, rect(r.x + m.left, r.y + r.h / 2.0 - f.1 * 0.36, m.width, f.1 * 0.72), f, c); }
            self.on.DrawTextLayout(Vector2 { x: r.x, y: r.y }, &l, self.paint(c), if f.0 == Face::Icon { D2D1_DRAW_TEXT_OPTIONS_NONE } else { D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT });
        }
    }
    /// Wrapped text. Returns the height.
    pub fn lines(&self, s: &str, r: Rect, f: Font, c: Color) -> f32 {
        let l = self.t.layout(s, f, r.w, r.h.max(1.0), true);
        unsafe {
            let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            if noting() { self.note(s, rect(r.x, r.y + f.1 * 0.3, m.width, (m.height.min(r.h) - f.1 * 0.6).max(1.0)), f, c); }
            self.on.DrawTextLayout(Vector2 { x: r.x, y: r.y }, &l, self.paint(c), D2D1_DRAW_TEXT_OPTIONS_CLIP);
            m.height.min(r.h)
        }
    }
    pub fn rich(&self, r: &Rich, x: f32, y: f32, c: Color) { unsafe { self.on.DrawTextLayout(Vector2 { x, y }, &r.l, self.paint(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT); } }
    pub fn row(&self, r: &Row, x: f32, y: f32, c: Color) {
        const EDGE: f32 = 4.0; // signs reach a little over their row
        unsafe {
            if let Some(high) = r.keeps {
                let mut to = Matrix3x2::default();
                self.on.GetTransform(&mut to);
                let k = to.m11;
                let px = |v: f32| ((v + 2.0 * EDGE) * k).ceil();
                let (w, h) = (px(r.wide), px(high));
                let make = || -> windows::core::Result<ID2D1Bitmap> {
                    let t = self.on.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: w / k, height: h / k }), Some(&D2D_SIZE_U { width: w as u32, height: h as u32 }), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
                    t.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    t.BeginDraw();
                    t.Clear(None);
                    t.DrawTextLayout(Vector2 { x: EDGE, y: EDGE }, &r.l, self.paint(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                    t.EndDraw(None, None)?;
                    t.GetBitmap()
                };
                let mut pic = r.pic.borrow_mut();
                if pic.as_ref().is_none_or(|p| (p.0, p.1) != (k, c)) { *pic = make().ok().map(|b| (k, c, b)); }
                if let Some(p) = &*pic { return self.on.DrawBitmap(&p.2, Some(&rect(x - EDGE, y - EDGE, w / k, h / k).d2d()), self.fade.get(), D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None); }
            }
            self.on.DrawTextLayout(Vector2 { x, y }, &r.l, self.paint(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    pub fn glyph(&self, s: &str, r: Rect, size: f32, c: Color) { self.text(s, r, icon(size), c, Align::Center); }
    pub fn image(&self, i: &Image, r: Rect, radius: f32, solid: f32) {
        unsafe {
            self.made(i);
            let made = i.made.borrow();
            let Some(b) = made.as_ref() else { return };
            let solid = solid * self.fade.get();
            if radius <= 0.0 { self.on.DrawBitmap(b, Some(&r.d2d()), solid, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); return; }
            let fit = Matrix3x2 { m11: r.w / i.w as f32, m12: 0.0, m21: 0.0, m22: r.h / i.h as f32, m31: r.x, m32: r.y };
            if let Ok(brush) = self.on.CreateBitmapBrush(b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: solid, transform: fit })) { self.on.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &brush); }
        }
    }
    /// Checkerboard behind transparent pictures
    pub fn checker(&self, r: Rect, size: f32, colors: [Color; 2]) {
        let one = |c: Color| [c.0 as u8, (c.0 >> 8) as u8, (c.0 >> 16) as u8, 255];
        let data: Vec<u8> = [0, 1, 1, 0].iter().flat_map(|n| one(colors[*n])).collect();
        unsafe {
            let p = D2D1_BITMAP_PROPERTIES { pixelFormat: props().pixelFormat, dpiX: 96.0, dpiY: 96.0 };
            let Ok(b) = self.on.CreateBitmap(D2D_SIZE_U { width: 2, height: 2 }, Some(data.as_ptr() as _), 8, &p) else { return };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            if let Ok(b) = self.on.CreateBitmapBrush(&b, Some(&how), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2 { m11: size, m12: 0.0, m21: 0.0, m22: size, m31: r.x, m32: r.y } })) { self.on.FillRectangle(&r.d2d(), &b); }
        }
    }
    pub fn clipped(&self, r: Rect, f: impl FnOnce()) {
        let noted = noting();
        if noted { CLIPS.with_borrow_mut(|l| l.push(self.absolute(r))); }
        unsafe { self.on.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED); f(); self.on.PopAxisAlignedClip(); }
        if noted { CLIPS.with_borrow_mut(|l| l.pop()); }
    }
    /// Position on the surface, including `moved`
    fn absolute(&self, r: Rect) -> Rect { let mut m = Matrix3x2::default(); unsafe { self.on.GetTransform(&mut m); } rect(r.x + m.m31 / m.m11, r.y + m.m32 / m.m22, r.w, r.h) }
    /// The part of it that can be seen
    fn seen(&self, r: Rect) -> Option<Rect> {
        let mut r = self.absolute(r);
        CLIPS.with_borrow(|l| for k in l { let (x, y) = (r.x.max(k.x), r.y.max(k.y)); r = rect(x, y, r.right().min(k.right()) - x, r.bottom().min(k.bottom()) - y); });
        (r.w > 0.5 && r.h > 0.5).then_some(r)
    }
    /// Says that there is a switch, which has no text of its own
    pub fn switch(&self, r: Rect, on: bool) { if noting() && let Some(r) = self.seen(r) { SWITCHES.with_borrow_mut(|l| l.push((r, on))); } }
    fn note(&self, s: &str, r: Rect, f: Font, c: Color) {
        if c.1 * self.fade.get() < 0.06 || s.trim().is_empty() { return; }
        if let Some(r) = self.seen(r) { TEXTS.with_borrow_mut(|t| if let Some(t) = t { t.push((r, f.0 == Face::Icon, s.to_string())); }); }
    }
    pub fn here(&self) -> Matrix3x2 { let mut m = Matrix3x2::default(); unsafe { self.on.GetTransform(&mut m); } m }
    /// Everything drawn from now on is shifted, counted from `from`
    pub fn drift(&self, from: &Matrix3x2, x: f32, y: f32) { unsafe { self.on.SetTransform(&Matrix3x2 { m31: from.m31 + x * from.m11, m32: from.m32 + y * from.m11, ..*from }); } }
    /// The same, and larger or smaller: `size` 2 is twice as large
    pub fn placed(&self, x: f32, y: f32, size: f32, f: impl FnOnce()) {
        let was = self.here();
        let k = was.m11;
        unsafe { self.on.SetTransform(&Matrix3x2 { m11: k * size, m22: was.m22 * size, m31: was.m31 + x * k, m32: was.m32 + y * k, ..was }); }
        f();
        unsafe { self.on.SetTransform(&was); }
    }
    pub fn moved(&self, x: f32, y: f32, f: impl FnOnce()) {
        unsafe {
            let mut was = Matrix3x2::default();
            self.on.GetTransform(&mut was);
            let k = was.m11;
            self.on.SetTransform(&Matrix3x2 { m31: was.m31 + x * k, m32: was.m32 + y * k, ..was });
            f();
            self.on.SetTransform(&was);
        }
    }
}

// Every drawn text (true: icon) and switch with its place, while somebody wants to know. See `access` and `monkey::texts`
thread_local!(static CLIPS: RefCell<Vec<Rect>> = const { RefCell::new(vec![]) }; static SWITCHES: RefCell<Vec<(Rect, bool)>> = const { RefCell::new(vec![]) }; pub static TEXTS: RefCell<Option<Vec<(Rect, bool, String)>>> = const { RefCell::new(None) });
fn noting() -> bool { TEXTS.with_borrow(Option::is_some) }
type Texts = Vec<(Rect, bool, String)>;
/// Notes what is drawn meanwhile
pub fn heard(paint: impl FnOnce()) -> (Texts, Vec<(Rect, bool)>) {
    TEXTS.set(Some(vec![]));
    SWITCHES.take();
    paint();
    (TEXTS.take().unwrap_or_default(), SWITCHES.take())
}
// Test hook: last frame of each layered window
#[cfg(test)]
thread_local!(/** Behaves as if the fonts that came with Windows 11 were not there */ static AS_WINDOWS_10: Cell<bool> = const { Cell::new(false) });
#[cfg(test)]
thread_local!(pub static SHOWN: RefCell<Option<std::collections::HashMap<isize, (i32, i32, Vec<u8>)>>> = const { RefCell::new(None) });
#[derive(Default)]
pub struct Surface { dc: HDC, bitmap: HBITMAP, bits: Cell<usize>, pub w: i32, pub h: i32, /** Screen position, for the frosted background */ pub at: Cell<Option<POINT>> }
impl Surface {
    pub fn size(&mut self, w: i32, h: i32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) { return; }
        self.free();
        unsafe {
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            self.dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            if let Ok(b) = CreateDIBSection(Some(self.dc), &i, DIB_RGB_COLORS, &mut bits, None, 0) { SelectObject(self.dc, b.into()); (self.bitmap, self.w, self.h) = (b, w, h); self.bits.set(bits as usize); }
        }
    }
    pub fn free(&mut self) { let _ = TOOLS.try_with(|t| if let Some(t) = &*t.borrow() && t.bound.get().0 == self.dc.0 as isize { t.bound.set((0, 0, 0)); }); unsafe { if !self.dc.is_invalid() { let _ = DeleteDC(self.dc); let _ = DeleteObject(self.bitmap.into()); } } self.dc = HDC::default(); self.bitmap = HBITMAP::default(); (self.w, self.h) = (0, 0); self.bits.set(0); }
    pub fn draw(&self, scale: f32, f: impl FnOnce(&Canvas)) { self.onto(scale, None, f); }
    fn onto(&self, scale: f32, only: Option<Rect>, f: impl FnOnce(&Canvas)) {
        if self.w == 0 || PAINTING.replace(true) { return; }
        tools(|t| unsafe {
            t.fresh();
            if !t.bind(self.dc, self.w, self.h) { PAINTING.set(false); return; }
            t.dc.BeginDraw();
            t.dc.SetTransform(&Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: 0.0, m32: 0.0 });
            if let Some(r) = only { t.dc.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED); } else { t.dc.Clear(Some(&D2D1_COLOR_F::default())); }
            if let (Ok(on), Ok(brush)) = (t.dc.cast(), t.dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)) { f(&Canvas { t, on, brush, fade: Cell::new(1.0), at: self.at.get(), scale }); }
            if only.is_some() { t.dc.PopAxisAlignedClip(); }
            if let Err(e) = t.dc.EndDraw(None, None) { t.bound.set((0, 0, 0)); crate::log(&format!("drawing: {e}")); }
        });
        PAINTING.set(false);
    }
    pub fn wipe(&self) { if self.bits.get() != 0 { unsafe { let _ = GdiFlush(); std::ptr::write_bytes(self.bits.get() as *mut u8, 0, (self.w * self.h * 4) as usize); } } }
    /// BGRA, top row first
    pub fn raw(&self) -> &[u8] {
        if self.bits.get() == 0 { return &[]; }
        unsafe { let _ = GdiFlush(); std::slice::from_raw_parts(self.bits.get() as *const u8, (self.w * self.h * 4) as usize) }
    }
    /// Exactly these pixels. Drawing an image changes some of them a little.
    pub fn put(&self, data: &[u8]) { if self.bits.get() != 0 && data.len() == (self.w * self.h * 4) as usize { unsafe { let _ = GdiFlush(); std::ptr::copy_nonoverlapping(data.as_ptr(), self.bits.get() as *mut u8, data.len()); } } }
    /// The pixels themselves, 0xAARRGGBB
    pub fn dots(&mut self) -> &mut [u32] { match self.bits.get() { 0 => &mut [], p => unsafe { let _ = GdiFlush(); std::slice::from_raw_parts_mut(p as *mut u32, (self.w * self.h) as usize) } } }
    /// Draws the mouse pointer, which screen captures don't contain
    pub fn take_pointer(&self, x: i32, y: i32) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
            if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING { return; }
            let mut i = ICONINFO::default();
            if GetIconInfo(c.hCursor.into(), &mut i).is_err() { return; }
            let _ = DrawIconEx(self.dc, c.ptScreenPos.x - i.xHotspot as i32 - x, c.ptScreenPos.y - i.yHotspot as i32 - y, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
            for b in [i.hbmColor, i.hbmMask] { if !b.is_invalid() { let _ = DeleteObject(b.into()); } }
        }
    }
    pub fn take_screen(&self, x: i32, y: i32) {
        unsafe {
            let dc = GetDC(None);
            let _ = BitBlt(self.dc, 0, 0, self.w, self.h, Some(dc), x, y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(None, dc);
            let _ = GdiFlush();
            // The screen has no alpha channel
            if self.bits.get() != 0 { for d in std::slice::from_raw_parts_mut(self.bits.get() as *mut u8, (self.w * self.h * 4) as usize).chunks_exact_mut(4) { d[3] = 255; } }
        }
    }
    /// Many thin rounded bars, written straight into the bitmap. Direct2D would wake its thread pool 60 times a second.
    pub fn sticks(&self, scale: f32, l: impl Iterator<Item = (Rect, Color)>) {
        if self.bits.get() == 0 { return; }
        unsafe { let _ = GdiFlush(); }
        let all = unsafe { std::slice::from_raw_parts_mut(self.bits.get() as *mut u8, (self.w * self.h * 4) as usize) };
        for (r, c) in l {
            let (x0, y0, x1, y1) = (r.x * scale, r.y * scale, r.right() * scale, r.bottom() * scale);
            let k = ((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
            let (mx, ink) = ((x0 + x1) / 2.0, [(c.0 & 255) as f32, (c.0 >> 8 & 255) as f32, (c.0 >> 16 & 255) as f32]);
            for y in (y0.floor().max(0.0) as i32)..(y1.ceil() as i32).min(self.h) {
                let cy = y as f32 + 0.5;
                // Distance into the rounded end
                let dy = (y0 + k - cy).max(cy - (y1 - k)).max(0.0);
                for x in (x0.floor().max(0.0) as i32)..(x1.ceil() as i32).min(self.w) {
                    let dx = x as f32 + 0.5 - mx;
                    let far = if dy > 0.0 { dx.hypot(dy) } else { dx.abs() };
                    let a = (k - far + 0.5).clamp(0.0, 1.0) * c.1;
                    if a <= 0.0 { continue; }
                    let i = ((y * self.w + x) * 4) as usize;
                    for n in 0..3 { let d = &mut all[i + n]; *d = (*d as f32 + (ink[n] - *d as f32) * a + 0.5) as u8; }
                    let d = &mut all[i + 3];
                    *d = (*d as f32 + (255.0 - *d as f32) * a + 0.5) as u8;
                }
            }
        }
    }
    /// Copies part of another surface, much cheaper than drawing
    pub fn stamp(&self, from: &Surface, x: i32, to: POINT, w: i32, h: i32) { unsafe { let _ = BitBlt(self.dc, to.x, to.y, w, h, Some(from.dc), x, 0, SRCCOPY); } }
    pub fn piece(&self, from: &Surface, at: POINT, to: POINT, w: i32, h: i32) { unsafe { let _ = BitBlt(self.dc, to.x, to.y, w, h, Some(from.dc), at.x, at.y, SRCCOPY); } }
    pub fn touch(&self, scale: f32, r: Rect, f: impl FnOnce(&Canvas)) { self.onto(scale, Some(r), f); }
    /// Updates only `r` of the layered window
    pub fn present(&self, h: HWND, r: RECT) {
        let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (size, from) = (SIZE { cx: self.w, cy: self.h }, POINT::default());
        let i = UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, psize: &size, hdcSrc: self.dc, pptSrc: &from, pblend: &b, dwFlags: ULW_ALPHA, prcDirty: &r, ..Default::default() };
        unsafe { let _ = UpdateLayeredWindowIndirect(h, &i); }
    }
    /// Updates the whole layered window and moves it
    pub fn show(&self, h: HWND, x: i32, y: i32, solid: f32) {
        #[cfg(test)]
        if std::env::var_os("AB_SHOW").is_some() { self.save(&format!("{}{}.bmp", std::env::var("AB_SHOW").unwrap_or_default(), super::win::class_of(h))); }
        #[cfg(test)]
        SHOWN.with_borrow_mut(|s| if let Some(s) = s { s.insert(h.0 as isize, (self.w, self.h, self.pixels())); });
        let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (solid.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        unsafe { let _ = UpdateLayeredWindow(h, None, Some(&POINT { x, y }), Some(&SIZE { cx: self.w, cy: self.h }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&b), ULW_ALPHA); }
    }
    pub fn dc(&self) -> HDC { self.dc }
    /// Pixels in `r` that let clicks through to the window behind
    #[cfg(test)]
    pub fn holes(&self, scale: f32, r: Rect) -> usize {
        let p = self.pixels();
        let at = |v: f32, most: i32| ((v * scale).round() as i32).clamp(0, most) as usize;
        (at(r.y, self.h)..at(r.bottom(), self.h)).flat_map(|y| (at(r.x, self.w)..at(r.right(), self.w)).map(move |x| (x, y))).filter(|(x, y)| p[(y * self.w as usize + x) * 4 + 3] == 0).count()
    }
    pub fn pixels(&self) -> Vec<u8> {
        let mut b = vec![0u8; (self.w * self.h * 4) as usize];
        let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: self.w, biHeight: -self.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        unsafe { GetDIBits(self.dc, self.bitmap, 0, self.h as u32, Some(b.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS); }
        b
    }
    /// Tests: saves a BMP to AB_PICTURES
    #[cfg(test)]
    pub fn save(&self, name: &str) {
        let Some(dir) = std::env::var_os("AB_PICTURES") else { return };
        let b = self.pixels();
        let mut f = b"BM".to_vec();
        // BITMAPV4HEADER, needed for the alpha channel
        f.extend((122 + b.len() as u32).to_le_bytes()); f.extend([0; 4]); f.extend(122u32.to_le_bytes());
        f.extend(108u32.to_le_bytes()); f.extend(self.w.to_le_bytes()); f.extend((-self.h).to_le_bytes()); f.extend(1u16.to_le_bytes()); f.extend(32u16.to_le_bytes()); f.extend(3u32.to_le_bytes()); f.extend([0; 20]);
        for mask in [0xFF0000u32, 0xFF00, 0xFF, 0xFF00_0000] { f.extend(mask.to_le_bytes()); }
        f.extend([0; 52]);
        f.extend(b);
        let _ = std::fs::write(std::path::Path::new(&dir).join(name), f);
    }
    pub fn stamp_to(&self, to: HDC, r: &RECT) { unsafe { let _ = BitBlt(to, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.dc), r.left, r.top, SRCCOPY); } }
    pub fn copy_to(&self, to: HDC) { unsafe { let _ = BitBlt(to, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY); } }
}
impl Drop for Surface { fn drop(&mut self) { self.free(); } }

pub fn hs(s: &str) -> HSTRING { HSTRING::from(s) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Every sign that stands in the source, as a picture in the font of Windows 10
    #[test]
    fn windows_10_has_every_sign() {
        AS_WINDOWS_10.set(true);
        let (mut todo, mut signs) = (vec![std::path::PathBuf::from("shared"), "tools".into(), "src".into()], std::collections::BTreeSet::new());
        while let Some(d) = todo.pop() { for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()) {
            if f.is_dir() { todo.push(f); continue; }
            if f.extension().is_none_or(|e| e != "rs") || f.file_name().is_some_and(|n| n == "tests.rs") { continue; }
            // "\u{E8BB}" and nothing else between the quotes
            for p in std::fs::read_to_string(f).unwrap().split("\"\\u{").skip(1) { if let Some(c) = p.get(..4).filter(|_| p[4..].starts_with("}\"")).and_then(|h| u32::from_str_radix(h, 16).ok()).filter(|c| (0xE000..0xF900).contains(c)) { signs.insert(c); } }
        } }
        use super::super::sign::{BATTERY, CHARGING};
        signs.extend((0..=10).flat_map(|n| [BATTERY + n, CHARGING + n]));
        assert!(signs.len() > 150, "{}", signs.len());
        tools(|t| unsafe {
            let name = |f: Font| { let (t, mut b) = (t.format(f), [0u16; 64]); t.GetFontFamilyName(&mut b).unwrap(); String::from_utf16_lossy(&b[..t.GetFontFamilyNameLength() as usize]) };
            assert_eq!((name(icon(12.0)), name(text(12.0))), ("Segoe MDL2 Assets".to_string(), "Segoe UI".to_string()));
            let (mut l, mut n, mut there) = (None, 0, windows::core::BOOL(0));
            t.write.GetSystemFontCollection(&mut l, false).unwrap();
            l.as_ref().unwrap().FindFamilyName(w!("Segoe MDL2 Assets"), &mut n, &mut there).unwrap();
            let font = l.unwrap().GetFontFamily(n).unwrap().GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).unwrap();
            let missing: Vec<String> = signs.iter().filter(|c| !font.HasCharacter(**c).unwrap().as_bool()).map(|c| format!("{c:04X}")).collect();
            assert_eq!(missing, ["EEA0"], "`layout` has another one for this");
        });
        let draw = |s: &str| { let mut o = Surface::default(); o.size(40, 40); o.draw(1.0, |c| c.glyph(s, rect(0.0, 0.0, 40.0, 40.0), 24.0, Color(0xFFFFFF, 1.0))); o.pixels() };
        assert!(draw("\u{EEA0}") == draw("\u{E964}") && draw("\u{EEA0}") != draw("\u{E950}"));
    }
}
