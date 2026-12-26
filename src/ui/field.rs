//! One line of text that is edited like everywhere in Windows: caret, marking with keys and mouse, clipboard, undo.
use super::{Theme, draw::*, win};
use std::{cell::Cell, ops::Deref, time::Instant};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetCaretBlinkTime}};

/// What a key has done. `No`: it is not for the field.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Did { No, Moved, Changed }

/// Commands of the menu, sent to the window in w.
pub const EDIT: u32 = win::APP + 90;
/// The timer of the caret.
pub const BLINK: usize = 973;

pub struct Field {
    text: String, /** The caret, and where the marking began. Both are places between characters, in bytes. */ at: usize, from: usize,
    past: Vec<(String, usize)>, future: Vec<(String, usize)>, /** What is being done, so that a whole word is taken back and not a letter. */ doing: u8,
    high: u16, /** Marked by a double click: dragging goes on by whole words from here. */ word: Option<(usize, usize)>, dragging: bool, twice: Option<Instant>, since: Instant,
    shift: Cell<f32>, place: Cell<Rect>, font: Cell<Font>,
    /// Which characters it takes, and as what.
    keep: fn(char) -> Option<char>, most: usize,
}
impl Default for Field {
    fn default() -> Field { Field { text: String::new(), at: 0, from: 0, past: vec![], future: vec![], doing: 0, high: 0, word: None, dragging: false, twice: None, since: Instant::now(), shift: Cell::new(0.0), place: Cell::default(), font: Cell::new(text(13.0)), keep: |c| (!c.is_control()).then_some(c), most: 400 } }
}
impl Field { pub fn only(keep: fn(char) -> Option<char>, most: usize) -> Field { Field { keep, most, ..Default::default() } } }
impl Deref for Field { type Target = str; fn deref(&self) -> &str { &self.text } }

fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
/// Belongs to the character before it: accents, vowel signs, skin colours, joined emoji.
pub fn joined(c: char) -> bool { matches!(c as u32, 0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x5BF..=0x5C7 | 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x93A..=0x93C | 0x93E..=0x94F | 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200D | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F) }
fn sort(c: char) -> u8 { if c.is_whitespace() { 0 } else if c.is_alphanumeric() || c == '_' { 1 } else { 2 } }

impl Field {
    pub fn clear(&mut self) { self.put(""); }
    /// Another text from outside. Nothing to take back in it.
    pub fn put(&mut self, s: &str) { self.text = s.into(); (self.at, self.from) = (s.len(), s.len()); self.past.clear(); self.future.clear(); self.doing = 0; self.shift.set(0.0); self.wake(); }
    /// Marks a part, as the name of a file without its ending.
    pub fn mark(&mut self, from: usize, to: usize) { (self.from, self.at) = (from.min(self.text.len()), to.min(self.text.len())); self.wake(); }
    pub fn all(&mut self) { (self.from, self.at) = (0, self.text.len()); self.doing = 0; self.wake(); }
    fn wake(&mut self) { self.since = Instant::now(); }
    fn marked(&self) -> (usize, usize) { (self.at.min(self.from), self.at.max(self.from)) }
    pub fn any(&self) -> bool { self.at != self.from }
    /// The caret stands behind the last character and nothing is marked.
    pub fn at_end(&self) -> bool { !self.any() && self.at == self.text.len() }
    pub fn dragging(&self) -> bool { self.dragging }

    fn next(&self, i: usize) -> usize {
        let mut c = self.text[i..].chars();
        let Some(first) = c.next() else { return i };
        let (mut n, mut last) = (i + first.len_utf8(), first);
        for x in c { if joined(x) || last == '\u{200D}' { n += x.len_utf8(); last = x; } else { break; } }
        n
    }
    fn before(&self, i: usize) -> usize { let (mut p, mut n) = (0, 0); while n < i { p = n; n = self.next(n); } p }
    /// Beginning of the word before the caret, as Ctrl and Left go.
    fn word_before(&self, i: usize) -> usize {
        let s = &self.text[..i];
        let t = s.trim_end();
        let Some(k) = t.chars().next_back().map(sort) else { return 0 };
        t.char_indices().rev().find(|c| sort(c.1) != k).map_or(0, |(n, c)| n + c.len_utf8())
    }
    /// Beginning of the next word.
    fn word_after(&self, i: usize) -> usize {
        let s = &self.text[i..];
        let Some(k) = s.chars().next().map(sort) else { return i };
        let end = s.char_indices().find(|c| sort(c.1) != k).map_or(s.len(), |c| c.0);
        i + end + (s[end..].len() - s[end..].trim_start().len())
    }
    /// The word around a place.
    fn word_at(&self, i: usize) -> (usize, usize) {
        let k = self.text[i..].chars().next().or(self.text[..i].chars().next_back()).map_or(0, sort);
        let a = self.text[..i].char_indices().rev().find(|c| sort(c.1) != k).map_or(0, |(n, c)| n + c.len_utf8());
        let b = self.text[i..].char_indices().find(|c| sort(c.1) != k).map_or(self.text.len(), |c| i + c.0);
        (a, b)
    }

    fn note(&mut self, doing: u8) {
        if doing != self.doing || doing == 0 { self.past.push((self.text.clone(), self.at)); if self.past.len() > 100 { self.past.remove(0); } }
        self.future.clear();
        self.doing = doing;
    }
    /// Puts text in the place of what is marked.
    fn insert(&mut self, s: &str, doing: u8) -> Did {
        let (a, b) = self.marked();
        let room = self.most.saturating_sub(self.text.chars().count() - self.text[a..b].chars().count());
        let s: String = s.chars().filter_map(self.keep).take(room).collect();
        if s.is_empty() && a == b { return Did::Moved; }
        self.note(doing);
        self.text.replace_range(a..b, &s);
        self.at = a + s.len();
        self.from = self.at;
        self.wake();
        Did::Changed
    }
    fn cut(&mut self, to: usize, doing: u8) -> Did {
        if !self.any() { self.from = to; }
        if self.any() { self.insert("", doing) } else { Did::Moved }
    }
    fn go(&mut self, to: usize) -> Did { self.at = to; if !held(VK_SHIFT) { self.from = to; } self.doing = 0; self.wake(); Did::Moved }
    fn back(&mut self, undo: bool) -> Did {
        let Some((t, at)) = (if undo { self.past.pop() } else { self.future.pop() }) else { return Did::Moved };
        let old = (std::mem::replace(&mut self.text, t), self.at);
        if undo { self.future.push(old) } else { self.past.push(old) }
        (self.at, self.from, self.doing) = (at, at, 0);
        self.wake();
        Did::Changed
    }

    /// WM_KEYDOWN.
    pub fn key(&mut self, k: VIRTUAL_KEY, me: HWND) -> Did {
        // AltGr counts as Ctrl and Alt, and writes characters
        let (ctrl, shift) = (held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT));
        let (a, b) = self.marked();
        match k {
            VK_LEFT if ctrl => self.go(self.word_before(self.at)),
            VK_RIGHT if ctrl => self.go(self.word_after(self.at)),
            VK_LEFT if a != b && !shift => self.go(a),
            VK_RIGHT if a != b && !shift => self.go(b),
            VK_LEFT => self.go(self.before(self.at)),
            VK_RIGHT => self.go(self.next(self.at)),
            VK_HOME => self.go(0),
            VK_END => self.go(self.text.len()),
            VK_BACK => { let to = if ctrl { self.word_before(self.at) } else { self.before(self.at) }; self.cut(to, 2) }
            VK_DELETE if shift && self.any() => self.command(1, me),
            VK_DELETE => { let to = if ctrl { self.word_after(self.at) } else { self.next(self.at) }; self.cut(to, 3) }
            VK_INSERT if shift => self.command(3, me),
            VK_INSERT if ctrl => self.command(2, me),
            VK_A if ctrl => self.command(4, me),
            VK_X if ctrl => self.command(1, me),
            VK_C if ctrl => self.command(2, me),
            VK_V if ctrl => self.command(3, me),
            VK_Z if ctrl => self.back(!shift),
            VK_Y if ctrl => self.back(false),
            _ => Did::No,
        }
    }
    /// WM_CHAR. Characters beyond the first 65536, such as emoji, come in two halves.
    pub fn char(&mut self, c: u32) -> Did {
        if c < 32 || c == 127 { return Did::No; }
        let c = match c {
            0xD800..=0xDBFF => { self.high = c as u16; return Did::Moved; }
            0xDC00..=0xDFFF => char::decode_utf16([std::mem::take(&mut self.high), c as u16]).next().and_then(Result::ok),
            _ => char::from_u32(c),
        };
        let Some(c) = c else { return Did::Moved };
        // Each word is a step of its own for undo
        if c == ' ' { self.doing = 0; }
        self.insert(c.encode_utf8(&mut [0; 4]), 1)
    }
    /// 1 cut, 2 copy, 3 paste, 4 mark all, 5 undo.
    pub fn command(&mut self, n: usize, me: HWND) -> Did {
        let (a, b) = self.marked();
        match n {
            1 => if a != b && copy(me, &self.text[a..b]) { self.insert("", 0) } else { Did::Moved },
            2 => { if a != b { copy(me, &self.text[a..b]); } Did::Moved }
            3 => match pasted(me) { Some(t) => self.insert(t.replace(['\r', '\n', '\t'], " ").trim_matches(' '), 0), None => Did::Moved },
            4 => { self.all(); Did::Moved }
            5 => self.back(true),
            _ => Did::No,
        }
    }
    /// The menu of the right button. The commands come back to `me` as EDIT.
    pub fn menu(&self, me: HWND, at: POINT) {
        use crate::shell::menu::{Item, item, show};
        let h = me.0 as isize;
        let one = |sign, text: &str, n: usize, on: bool| { let mut i = item(sign, text, move || win::post(HWND(h as _), EDIT, n, 0)); if !on { i.act = None; } i };
        let l: Vec<Item> = vec![one("\u{E7A7}", "Undo", 5, !self.past.is_empty()), one("\u{E8C6}", "Cut", 1, self.any()), one("\u{E8C8}", "Copy", 2, self.any()), one("\u{E77F}", "Paste", 3, true), one("\u{E8B3}", "Select all", 4, !self.text.is_empty())];
        show(l, at, false);
    }

    /// The place between characters that is nearest to `x`.
    fn near(&self, x: f32) -> usize {
        let (f, x) = (self.font.get(), x - self.place.get().x + self.shift.get());
        let mut places = vec![0];
        while *places.last().unwrap() < self.text.len() { places.push(self.next(*places.last().unwrap())); }
        let far = |n: usize| width(&self.text[..places[n]], f);
        let (mut a, mut b) = (0, places.len() - 1);
        while b - a > 1 { let m = (a + b) / 2; if far(m) <= x { a = m; } else { b = m; } }
        if (x - far(a)).abs() <= (far(b) - x).abs() { places[a] } else { places[b] }
    }
    /// The left button goes down, at `x` of the picture that was drawn last. Once: the caret. Twice: the word. Three times: everything.
    pub fn down(&mut self, x: f32, double: bool) {
        let p = self.near(x);
        self.dragging = true;
        if double { let w = self.word_at(p); self.word = Some(w); (self.from, self.at) = w; self.twice = Some(Instant::now()); self.wake(); return; }
        if self.twice.take().is_some_and(|t| t.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128) { self.all(); self.dragging = false; return; }
        self.word = None;
        self.go(p);
    }
    pub fn drag(&mut self, x: f32) {
        let p = self.near(x);
        match self.word {
            Some((a, b)) => if p < a { (self.from, self.at) = (b, self.word_at(p).0) } else { (self.from, self.at) = (a, if p > b { self.word_at(p).1 } else { b }) },
            None => self.at = p,
        }
        self.wake();
    }
    pub fn up(&mut self) { self.dragging = false; }

    /// `on`: it has the keyboard, so there is a caret.
    pub fn draw(&self, c: &Canvas, t: &Theme, r: Rect, f: Font, empty: &str, on: bool) {
        self.font.set(f);
        self.place.set(r);
        let (all, x) = (width(&self.text, f), width(&self.text[..self.at], f));
        // Long texts move along with the caret
        let mut s = self.shift.get().min((all - r.w + 3.0).max(0.0));
        if x - s > r.w - 3.0 { s = x - r.w + 3.0; }
        if x < s { s = x; }
        self.shift.set(s);
        c.clipped(rect(r.x - 1.0, r.y, r.w + 2.0, r.h), || {
            if self.text.is_empty() { c.text(empty, rect(r.x + 3.0, r.y, r.w, r.h), f, t.ash, Align::Left); }
            let high = (f.1 * 1.5).min(r.h);
            let top = r.y + (r.h - high) / 2.0;
            let (a, b) = self.marked();
            if on && a != b { let (xa, xb) = (width(&self.text[..a], f), width(&self.text[..b], f)); c.round(rect(r.x + xa - s, top, xb - xa, high), 3.0, t.accent.a(if t.dark { 0.32 } else { 0.22 })); }
            c.text(&self.text, rect(r.x - s, r.y, all + 8.0, r.h), f, t.strong, Align::Left);
            let beat = unsafe { GetCaretBlinkTime() } as u128;
            let lit = beat == 0 || beat > 60_000 || (self.since.elapsed().as_millis() / beat).is_multiple_of(2);
            if on && a == b && lit { c.fill(rect((r.x + x - s).floor(), top + 1.0, 1.0, high - 2.0), t.strong); }
        });
    }
    /// While it has the keyboard the window repaints with this timer. The time Windows is set to.
    pub fn beat(me: HWND, on: bool) { let ms = unsafe { GetCaretBlinkTime() }; if on && ms > 0 && ms < 60_000 { win::timer(me, BLINK, ms); } else { win::stop(me, BLINK); } }
    /// WM_IME_STARTCOMPOSITION: Chinese, Japanese and Korean are put together at the caret.
    pub fn compose(&self, me: HWND, scale: f32, off: f32) {
        use windows::Win32::UI::Input::Ime::*;
        let r = self.place.get();
        let x = r.x + width(&self.text[..self.at], self.font.get()) - self.shift.get();
        let at = POINT { x: ((x + off) * scale) as i32, y: ((r.y + r.h / 2.0 - self.font.get().1 * 0.75 + off) * scale) as i32 };
        unsafe { let c = ImmGetContext(me); if !c.is_invalid() { let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: at, rcArea: RECT::default() }); let _ = ImmReleaseContext(me, c); } }
    }
}

const TEXT: u32 = 13; // CF_UNICODETEXT
thread_local!(static OWN: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
/// What is on the clipboard, if it is text.
pub fn pasted(me: HWND) -> Option<String> {
    if crate::DRY { return Some(OWN.with_borrow(|o| o.clone())); }
    use windows::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        OpenClipboard(Some(me)).ok()?;
        let t = GetClipboardData(TEXT).ok().and_then(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None; } let n = (0..GlobalSize(g) / 2).take_while(|i| *p.add(*i) != 0).count(); let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); let _ = GlobalUnlock(g); Some(s) });
        let _ = CloseClipboard();
        t
    }
}
/// Text on the clipboard.
pub fn copy(me: HWND, s: &str) -> bool {
    if crate::DRY { OWN.set(s.into()); return true; }
    use windows::Win32::System::{DataExchange::*, Memory::*};
    let t: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(me)).is_err() { return false; }
        let done = EmptyClipboard().is_ok() && GlobalAlloc(GMEM_MOVEABLE, t.len() * 2).is_ok_and(|g| {
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() { return false; }
            std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
            let _ = GlobalUnlock(g);
            // Windows owns the memory from here on
            SetClipboardData(TEXT, Some(HANDLE(g.0))).is_ok()
        });
        let _ = CloseClipboard();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with(s: &str) -> Field { let mut f = Field::default(); f.put(s); f }
    #[test]
    fn words() {
        let f = with("one two-three  four");
        assert_eq!([f.word_before(19), f.word_before(15), f.word_before(7), f.word_before(3)], [15, 8, 4, 0]);
        assert_eq!([f.word_after(0), f.word_after(4), f.word_after(7), f.word_after(8), f.word_after(15)], [4, 7, 8, 15, 19]);
        assert_eq!([f.word_at(5), f.word_at(0), f.word_at(19)], [(4, 7), (0, 3), (15, 19)]);
        assert_eq!(with("").word_at(0), (0, 0));
    }
    #[test]
    fn a_character_is_never_cut_in_half() {
        let f = with("e\u{301}👍🏽x👩\u{200D}💻");
        let mut at = vec![0];
        while *at.last().unwrap() < f.len() { at.push(f.next(*at.last().unwrap())); }
        assert_eq!(at.len(), 5);
        for w in at.windows(2) { assert_eq!(f.before(w[1]), w[0]); }
    }
    #[test]
    fn typing_marking_and_undo() {
        let mut f = Field::default();
        for c in "one two".encode_utf16() { f.char(c as u32); }
        assert_eq!(&*f, "one two");
        f.all();
        assert!(f.any());
        f.char('x' as u32);
        assert_eq!(&*f, "x");
        f.back(true);
        assert_eq!(&*f, "one two");
        f.back(true);
        assert_eq!(&*f, "one");
        f.back(false);
        assert_eq!(&*f, "one two");
        for h in "👍".encode_utf16() { f.char(h as u32); }
        assert_eq!(&*f, "one two👍");
        f.cut(f.before(f.at), 2);
        assert_eq!(&*f, "one two");
    }
    #[test]
    fn only_what_it_takes() {
        let mut f = Field { keep: |c| c.is_ascii_hexdigit().then(|| c.to_ascii_uppercase()), most: 6, ..Default::default() };
        f.insert("#4c8dff!!77", 0);
        assert_eq!(&*f, "4C8DFF");
        f.all();
        f.insert("ab", 0);
        assert_eq!(&*f, "AB");
    }
}
