//! One open file and the place one is at in it: where its lines stand, what is under the pointer, how far it is scrolled.
//! With wrapped lines nobody knows how high a whole text is without setting all of it. So the place is a line and how far it is pushed out at the top, and only what is on the screen is ever measured.
use super::{code::{self, Ink, LANGS, State}, doc::Doc, file::Stamp, text::Text};
use crate::ui::draw::{self, Font, Rect, Row};
use std::{cell::RefCell, collections::HashMap, ops::Range, path::PathBuf, rc::Rc, sync::{Arc, atomic::AtomicBool}};

/// Sizes everything is measured with. `wrap`: how many characters fit in a row, if long lines go on below.
#[derive(Clone, Copy, PartialEq)]
pub struct Geo { pub font: Font, pub adv: f32, pub high: f32, pub tab: usize, pub wrap: Option<f32>, pub body: Rect }

/// Where the rows of a line begin. Without wrapping a very long line is in pieces beside each other, and `xs` says how far to the right.
pub struct Rows { pub starts: Vec<u32>, pub xs: Vec<f32> }
const LONG: usize = 2000; // from here on a line is set in pieces
const PIECE: usize = 1000;
pub const PALE: usize = 100_000; // longer lines get no colours
const STEP: usize = 256; // for one line in so many it is noted what is open there
const NEAR: usize = 1 << 20; // so much is read at once to know the colours. More is done on another thread

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum News { Changed, Gone }
pub struct Sheet {
    pub id: u64, pub doc: Doc, pub path: Option<PathBuf>, pub title: String, pub stamp: Stamp, pub locked: bool,
    pub top: usize, pub off: f32, pub left: f32, /** The widest row seen, for the bar at the bottom. */ pub wide: f32,
    /** How much is read, in percent. */ pub load: Option<u32>, pub error: Option<String>, pub news: Option<News>, pub saving: bool, /** To be closed once it is saved. */ pub closes: bool,
    /** Set when the tab is closed, for the threads that still read. */ pub gone: Arc<AtomicBool>,
    rows: RefCell<(Option<Geo>, HashMap<usize, Rc<Rows>>)>, marks: Vec<State>, inks: HashMap<usize, Rc<Vec<(u32, Ink)>>>, pair: ((u64, usize), Option<(usize, usize)>), /** Somebody is finding out the rest. */ pub asked: bool,
    /** Not read yet: a tab of last time that nobody has looked at. */ pub asleep: bool, /** Where to go once it is read: caret and first line. */ pub then: Option<(usize, usize)>,
}
impl Drop for Sheet { fn drop(&mut self) { self.gone.store(true, std::sync::atomic::Ordering::SeqCst); } }

/// How many cells of the fixed font a character takes, at the column `x`.
fn cells(c: char, x: f32, tab: usize) -> f32 {
    if c.is_ascii() { return if c == '\t' { (x / tab as f32 + 0.001).floor() * tab as f32 + tab as f32 - x } else { 1.0 }; }
    if crate::ui::field::joined(c) { return 0.0; }
    match c as u32 { 0x1F000..=0x1FAFF => 2.4, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD => 2.0, _ => 1.0 }
}
fn rows_of(s: &str, wrap: Option<f32>, tab: usize) -> Rows {
    let (mut starts, mut xs) = (vec![0u32], vec![0.0]);
    let (mut from, mut x, mut last) = (0, 0.0f32, ' ');
    match wrap {
        // Fits without counting: no character takes more cells than it has bytes, except for a tab
        Some(cols) => if s.len() as f32 > cols || s.contains('\t') {
            // Behind the last space, and how wide it was up to there
            let mut gap = (0, 0.0);
            let mut done = 0;
            // Rows of nothing but plain letters are cut without looking at each of them
            let whole = cols as usize;
            while let Some(b) = s.as_bytes().get(done..done + whole + 1).filter(|b| b.iter().all(|c| (32..127).contains(c))) {
                if b[whole] == b' ' && s.as_bytes()[done + whole..].iter().all(|c| *c == b' ') { break; }
                let k = if b[whole] == b' ' { let more = s.as_bytes()[done + whole..].iter().take_while(|c| **c == b' ').count(); whole + more } else { b[..whole].iter().rposition(|c| matches!(c, b' ' | b'-')).map_or(whole, |p| p + 1) };
                done += k;
                starts.push(done as u32);
            }
            (from, gap.0) = (done, done);
            for (i, c) in s[done..].char_indices().map(|(i, c)| (done + i, c)) {
                let w = cells(c, x, tab);
                if x + w > cols && i > from && !c.is_whitespace() && w > 0.0 && last != '\u{200D}' {
                    (from, x) = if gap.0 > from { (gap.0, x - gap.1) } else { (i, 0.0) };
                    starts.push(from as u32);
                }
                x += w;
                last = c;
                if c.is_whitespace() || c == '-' { gap = (i + c.len_utf8(), x); }
            }
        },
        None => if s.len() > LONG && s.bytes().all(|c| (32..127).contains(&c)) { for k in 1..s.len().div_ceil(PIECE) { starts.push((k * PIECE) as u32); xs.push((k * PIECE) as f32); } } else if s.len() > LONG { for (i, c) in s.char_indices() { let w = cells(c, x, tab); if i - from >= PIECE && w > 0.0 && last != '\u{200D}' { from = i; starts.push(i as u32); xs.push(x); } x += w; last = c; } },
    }
    Rows { starts, xs }
}
/// How many halves of UTF-16 a text has, and back to its bytes.
pub fn units(s: &str) -> u32 { if s.is_ascii() { s.len() as u32 } else { s.encode_utf16().count() as u32 } }
fn bytes(s: &str, n: u32) -> usize { if s.is_ascii() { return (n as usize).min(s.len()); } let mut k = 0; for (i, c) in s.char_indices() { if k >= n { return i; } k += c.len_utf16() as u32; } s.len() }
/// Characters that cannot be seen, or that begin a new line where there is none, get a sign. Each keeps its length in UTF-16.
pub fn shown(s: String) -> String {
    let odd = |c: char| matches!(c, '\0'..='\x08' | '\x0A'..='\x1F' | '\x7F'..='\u{9F}' | '\u{2028}' | '\u{2029}');
    if !s.contains(odd) { return s; }
    s.chars().map(|c| match c { '\t' => c, '\0'..='\x1F' => char::from_u32(0x2400 + c as u32).unwrap_or(c), c if odd(c) => '\u{FFFD}', c => c }).collect()
}

impl Sheet {
    pub fn new(id: u64, doc: Doc, path: Option<PathBuf>, title: String) -> Sheet {
        Sheet { id, doc, path, title, stamp: None, locked: false, top: 0, off: 0.0, left: 0.0, wide: 0.0, load: None, error: None, news: None, saving: false, closes: false, gone: Arc::default(), rows: RefCell::default(), marks: vec![State::default()], inks: HashMap::new(), pair: ((u64::MAX, 0), None), asked: false, asleep: false, then: None }
    }
    pub fn text(&self) -> &Text { &self.doc.text }
    /// Forgets what is not true any more after a change.
    pub fn fresh(&mut self, g: &Geo) {
        if let Some(at) = self.doc.touched.take() { let n = self.doc.text.line_of(at.min(self.doc.text.len())) / STEP + 1; self.marks.truncate(n); self.asked = false; self.inks.clear(); self.rows.borrow_mut().1.clear(); }
        let mut r = self.rows.borrow_mut();
        if r.0 != Some(*g) || r.1.len() > 5000 { *r = (Some(*g), HashMap::new()); }
        drop(r);
        self.top = self.top.min(self.text().lines() - 1);
    }
    /// Another language: all colours anew.
    pub fn recolor(&mut self) { self.marks = vec![State::default()]; self.inks.clear(); self.pair.0 = (u64::MAX, 0); self.asked = false; }

    // ---- lines and rows
    pub fn rows(&self, line: usize, g: &Geo) -> Rc<Rows> {
        if let Some(r) = self.rows.borrow().1.get(&line) { return r.clone(); }
        let b = self.text().line(line);
        let simple = b.len() <= g.wrap.map_or(LONG, |_| 0);
        let r = Rc::new(if simple { Rows { starts: vec![0], xs: vec![0.0] } } else { let mut r = rows_of(&self.text().slice(b), g.wrap, g.tab); for x in &mut r.xs { *x *= g.adv; } r });
        self.rows.borrow_mut().1.insert(line, r.clone());
        r
    }
    pub fn height(&self, line: usize, g: &Geo) -> f32 { if g.wrap.is_none() { g.high } else { self.rows(line, g).starts.len() as f32 * g.high } }
    /// The bytes of a row in the text.
    pub fn span(&self, line: &Range<usize>, r: &Rows, k: usize) -> Range<usize> { line.start + r.starts[k] as usize..r.starts.get(k + 1).map_or(line.end, |n| line.start + *n as usize) }
    fn set(&self, r: Range<usize>, g: &Geo) -> (String, Rc<Row>) { let s = self.text().slice(r); let row = draw::row(&shown(s.clone()), g.font, g.tab, &[]); (s, row) }
    /// Line, row in it, and how far to the right.
    pub fn place(&self, at: usize, g: &Geo) -> (usize, usize, f32) {
        let line = self.text().line_of(at);
        let (b, r) = (self.text().line(line), self.rows(line, g));
        let at = at.min(b.end);
        let k = r.starts.partition_point(|s| b.start + *s as usize <= at) - 1;
        let (s, row) = self.set(self.span(&b, &r, k), g);
        let from = b.start + r.starts[k] as usize;
        (line, k, r.xs.get(k).copied().unwrap_or(0.0) + row.x(units(&s[..at - from])))
    }
    /// The place in a row that is nearest to `x`.
    pub fn near_in(&self, line: usize, k: usize, x: f32, g: &Geo) -> usize {
        let (b, r) = (self.text().line(line), self.rows(line, g));
        let k = if g.wrap.is_some() { k.min(r.starts.len() - 1) } else { r.xs.partition_point(|s| *s <= x.max(0.0)) - 1 };
        let span = self.span(&b, &r, k);
        let (s, row) = self.set(span.clone(), g);
        let at = self.text().whole(span.start + bytes(&s, row.near(x - r.xs.get(k).copied().unwrap_or(0.0))));
        // The end of a wrapped row is the beginning of the next one. The caret belongs where the pointer is
        if g.wrap.is_some() && k + 1 < r.starts.len() && at >= span.end { self.text().before(span.end).max(span.start) } else { at }
    }
    /// What is at a point of the window.
    pub fn near(&self, (x, y): (f32, f32), g: &Geo) -> usize {
        let (line, k) = self.row_at(y, g);
        self.near_in(line, k, x - g.body.x + self.left, g)
    }
    pub fn row_at(&self, y: f32, g: &Geo) -> (usize, usize) {
        let mut y = (y - g.body.y).clamp(0.0, (g.body.h - 1.0).max(0.0)) + self.off;
        let (mut line, last) = (self.top, self.text().lines() - 1);
        loop { let h = self.height(line, g); if y < h || line == last { return (line, ((y / g.high) as usize).min((h / g.high) as usize - 1)); } y -= h; line += 1; }
    }
    /// A row up or down from a place, at the same distance from the left.
    pub fn beside(&self, at: usize, goal: Option<f32>, down: bool, many: usize, g: &Geo) -> (usize, f32) {
        let (mut line, mut k, x) = self.place(at, g);
        let x = goal.unwrap_or(x);
        let last = self.text().lines() - 1;
        let count = |line: usize| if g.wrap.is_some() { self.rows(line, g).starts.len() } else { 1 };
        if g.wrap.is_none() { k = 0; }
        for _ in 0..many {
            if down { if k + 1 < count(line) { k += 1; } else if line < last { line += 1; k = 0; } else { return (self.text().len(), x); } }
            else if k > 0 { k -= 1; } else if line > 0 { line -= 1; k = count(line) - 1; } else { return (0, x); }
        }
        (self.near_in(line, k, x, g), x)
    }

    // ---- scrolling
    /// The furthest place: the last line stands at the bottom.
    pub fn end(&self, g: &Geo) -> (usize, f32) {
        let (mut line, mut left) = (self.text().lines(), g.body.h);
        while line > 0 { line -= 1; let h = self.height(line, g); if h >= left { return (line, h - left); } left -= h; }
        (0, 0.0)
    }
    fn stay(&mut self, g: &Geo) { let e = self.end(g); if self.top > e.0 || self.top == e.0 && self.off > e.1 { (self.top, self.off) = e; } self.off = self.off.max(0.0); if g.wrap.is_some() { self.left = 0.0; } }
    pub fn scroll(&mut self, by: f32, g: &Geo) {
        self.off += by;
        while self.off < 0.0 && self.top > 0 { self.top -= 1; self.off += self.height(self.top, g); }
        let last = self.text().lines() - 1;
        loop { let h = self.height(self.top, g); if self.off < h || self.top >= last { break; } self.off -= h; self.top += 1; }
        self.stay(g);
    }
    /// How far down it is, 0 to 1, and how much of it can be seen.
    pub fn part(&self, g: &Geo) -> (f64, f64) {
        let at = |(l, o): (usize, f32)| l as f64 + (o / self.height(l, g)) as f64;
        let end = at(self.end(g));
        (if end > 0.0 { (at((self.top, self.off)) / end).min(1.0) } else { 0.0 }, (1.0 - end / self.text().lines() as f64).clamp(0.0, 1.0))
    }
    pub fn go_part(&mut self, p: f64, g: &Geo) {
        let e = self.end(g);
        let at = p.clamp(0.0, 1.0) * (e.0 as f64 + (e.1 / self.height(e.0, g)) as f64);
        self.top = at as usize;
        self.off = (at.fract() as f32 * self.height(self.top, g)).max(0.0);
        self.stay(g);
    }
    /// Brings the caret into view. `middle`: with some lines around it, for places further away.
    pub fn see(&mut self, g: &Geo, middle: bool) {
        self.fresh(g);
        self.stay(g);
        let (line, k, x) = self.place(self.doc.sel().at, g);
        let row = k as f32 * if g.wrap.is_some() { g.high } else { 0.0 };
        // From the top down to it, no further than to the end of the window
        let mut y = -self.off;
        let above = line < self.top || line == self.top && row < self.off;
        if !above { let mut l = self.top; while l < line && y < g.body.h { y += self.height(l, g); l += 1; } y += row; }
        if above || y + g.high > g.body.h {
            let far = if above { line + 3 < self.top } else { y > g.body.h + 3.0 * g.high };
            // How far below the top it is to stand
            let room = if middle || far { (g.body.h - g.high) / 2.0 } else if above { 0.0 } else { g.body.h - g.high };
            (self.top, self.off) = (line, row);
            let mut need = room.max(0.0);
            while self.off < need && self.top > 0 { need -= self.off; self.top -= 1; self.off = self.height(self.top, g); }
            self.off = (self.off - need).max(0.0);
            self.stay(g);
        }
        if g.wrap.is_none() { let w = g.body.w - 3.0 * g.adv; if x < self.left { self.left = (x - 4.0 * g.adv).max(0.0); } else if x > self.left + w { self.left = x - w + 6.0 * g.adv; } } else { self.left = 0.0; }
    }

    // ---- colours
    /// What is open at the beginning of a line, and whether that is certain. Far away it is a guess, until a thread has read all before it.
    pub fn state(&mut self, line: usize) -> (State, bool) {
        let k = (line / STEP).min(self.marks.len() - 1);
        let (mut at, mut n, mut st, mut sure) = (self.doc.text.start(k * STEP), k * STEP, self.marks[k], true);
        if self.doc.text.start(line) - at > NEAR { n = line.saturating_sub(100); (at, st, sure) = (self.doc.text.start(n), State::default(), false); }
        while n < line { let b = self.doc.text.body(at); if b.len() < PALE { code::line(self.doc.lang, &mut st, &self.doc.text.slice(b)); } n += 1; at = self.doc.text.after_line(at); if sure && n == self.marks.len() * STEP { self.marks.push(st); } }
        (st, sure)
    }
    /// The colours of a line. Its neighbours are done with it and kept.
    pub fn inks(&mut self, line: usize) -> Rc<Vec<(u32, Ink)>> {
        if let Some(l) = self.inks.get(&line) { return l.clone(); }
        if self.inks.len() > 20_000 { self.inks.clear(); }
        let k = line / STEP;
        let (mut st, sure) = self.state(k * STEP);
        let (first, lines) = (self.doc.text.start(k * STEP), self.doc.text.lines());
        let mut at = first;
        for n in k * STEP..((k + 1) * STEP).min(lines) {
            let b = self.doc.text.body(at);
            let l = if b.len() < PALE { code::line(self.doc.lang, &mut st, &self.doc.text.slice(b)) } else { vec![] };
            self.inks.insert(n, Rc::new(l));
            at = self.doc.text.after_line(at);
            if n >= line && at - first > NEAR { break; }
            if sure && n + 1 == self.marks.len() * STEP { self.marks.push(st); }
        }
        self.inks.get(&line).cloned().unwrap_or_default()
    }
    /// The bracket at the caret and its partner. Brackets in texts and comments do not count.
    pub fn partner(&mut self) -> Option<(usize, usize)> {
        let at = self.doc.sel().at;
        let key = (self.doc.version, at);
        if self.pair.0 != key { self.pair = (key, self.look_for_partner(at)); }
        self.pair.1
    }
    fn look_for_partner(&mut self, at: usize) -> Option<(usize, usize)> {
        let here = [at.checked_sub(1), Some(at)].into_iter().flatten().find(|p| self.text().byte(*p).is_some_and(|b| b"()[]{}".contains(&b)))?;
        let c = self.text().byte(here)?;
        let (open, o, s) = match c { b'(' => (true, c, b')'), b'[' => (true, c, b']'), b'{' => (true, c, b'}'), b')' => (false, b'(', c), b']' => (false, b'[', c), _ => (false, b'{', c) };
        let first = self.text().line_of(here);
        let mut deep = 0;
        for n in 0..800 {
            let line = if open { first + n } else { first.checked_sub(n)? };
            if line >= self.text().lines() { return None; }
            let r = self.text().line(line);
            if r.len() >= PALE { return None; }
            let (t, inks) = (self.text().slice(r.clone()), self.inks(line));
            let real = |i: usize| !matches!(inks.get(inks.partition_point(|x| x.0 as usize <= i)).map(|x| x.1), Some(Ink::Str | Ink::Comment));
            if n == 0 && !real(here - r.start) { return None; }
            let mut l: Vec<usize> = t.bytes().enumerate().filter(|(i, b)| (*b == o || *b == s) && (n > 0 || if open { r.start + i >= here } else { r.start + i <= here }) && real(*i)).map(|x| x.0).collect();
            if !open { l.reverse(); }
            for i in l { deep += if (t.as_bytes()[i] == o) == open { 1 } else { -1 }; if deep == 0 { return Some((here, r.start + i)); } }
        }
        None
    }
    /// For the thread: from which mark on, and what is open there.
    pub fn last_mark(&self) -> (usize, State) { (self.marks.len() - 1, self.marks[self.marks.len() - 1]) }
    pub fn marked(&mut self, from: usize, l: Vec<State>) { if self.marks.len() == from + 1 { self.marks.extend(l); self.inks.clear(); } }
    pub fn code(&self) -> bool { !LANGS[self.doc.lang].prose() }
}
/// What is open at every 256th line from the mark `from` on. `go`: whether anybody still wants to know.
pub fn marks(t: &Text, lang: usize, from: usize, mut st: State, go: impl Fn() -> bool) -> Vec<State> {
    let (mut l, mut n, lines) = (vec![], from * STEP, t.lines());
    let mut at = t.start(n);
    while n + 1 < lines {
        let b = t.body(at);
        if b.len() < PALE { code::line(lang, &mut st, &t.slice(b)); }
        n += 1;
        at = t.after_line(at);
        if n % STEP == 0 { l.push(st); if !go() { break; } }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::draw::{cell, rect};
    fn geo(wrap: Option<f32>) -> Geo { let font = Font(draw::Face::Mono, 14.0, 400); let (adv, high) = cell(font); Geo { font, adv, high, tab: 4, wrap, body: rect(50.0, 30.0, 400.0, 10.0 * high) } }
    fn sheet(s: &str) -> Sheet { Sheet::new(1, Doc::new(Text::from(s), 0), None, "a".into()) }
    #[test]
    fn wraps_between_words() {
        let cut = |s: &str, n: f32| { let r = rows_of(s, Some(n), 4); r.starts.iter().enumerate().map(|(i, a)| s[*a as usize..r.starts.get(i + 1).map_or(s.len(), |b| *b as usize)].to_string()).collect::<Vec<_>>() };
        assert_eq!(cut("one two three", 8.0), ["one two ", "three"]);
        assert_eq!(cut("abcdefghij", 4.0), ["abcd", "efgh", "ij"]);
        assert_eq!(cut("中文字体测", 4.0), ["中文", "字体", "测"]);
        assert_eq!(cut("a\tb c", 5.0), ["a\tb ", "c"]);
        assert_eq!(cut("ab 👩\u{200D}💻👩\u{200D}💻", 6.0).concat(), "ab 👩\u{200D}💻👩\u{200D}💻");
        assert_eq!(cut("", 4.0), [""]);
        // The quick way for plain letters cuts where the slow one does. A letter from elsewhere at the end makes no difference before it
        let mut d = crate::monkey::Dice(99);
        for _ in 0..400 {
            let s: String = (0..d.roll(90)).map(|_| d.one(&["a", "bc", " ", "-", "word", "  "])).collect();
            let n = 3.0 + d.roll(12) as f32;
            let slow: Vec<String> = cut(&format!("\u{301}{s}"), n);
            assert_eq!(cut(&s, n).concat(), s);
            assert_eq!(cut(&s, n), slow.iter().map(|x| x.trim_start_matches('\u{301}').to_string()).collect::<Vec<_>>(), "{s:?} {n}");
        }
    }
    /// Every place comes back from where it stands, in all kinds of writing, wrapped or not, also in a line of many pages.
    #[test]
    fn places_and_back() {
        crate::monkey::apart("notepadplaces");
        let long = "let x = \"ü\"; ".repeat(900);
        for wrap in [None, Some(40.0)] {
            let g = geo(wrap);
            for s in ["one two\n\tthree\u{0}four\n\nend", "中文 and 👩\u{200D}💻 e\u{301}x\nשלום עולם abc", long.as_str()] {
                let mut p = sheet(s);
                p.fresh(&g);
                let mut at = 0;
                while at < p.text().len() {
                    let (line, k, x) = p.place(at, &g);
                    let back = p.near_in(line, k, x + 0.01, &g);
                    // Where two directions meet, one point belongs to two places
                    if !s.contains('ש') { assert_eq!(back, at, "{:?} {k} {x}", p.text().char(at)); } else { assert!(back.abs_diff(at) < 24); }
                    at = p.text().next(at);
                }
            }
        }
    }
    #[test]
    fn scrolls_to_both_ends() {
        crate::monkey::apart("notepadscroll");
        for wrap in [None, Some(20.0)] {
            let g = geo(wrap);
            let mut p = sheet(&"some words that are longer than one row\n".repeat(500));
            p.fresh(&g);
            p.scroll(-50.0, &g);
            assert_eq!((p.top, p.off), (0, 0.0));
            p.scroll(3.5 * g.high, &g); p.scroll(-3.5 * g.high, &g);
            assert!(p.top == 0 && p.off.abs() < 0.01);
            p.scroll(1e6, &g);
            assert!((p.top, p.off) == p.end(&g) && p.part(&g).0 > 0.999);
            for part in [0.0, 0.3, 0.77, 1.0] { p.go_part(part, &g); assert!((p.part(&g).0 - part).abs() < 1e-3); }
            // The caret is always in the window, wherever it goes
            for at in [0, 9000, 9100, 100, p.text().len(), 41, 20_000 - 7] {
                p.doc.one(at, at);
                p.see(&g, false);
                let (line, k, _) = p.place(at, &g);
                let y: f32 = (p.top..line).map(|l| p.height(l, &g)).sum::<f32>() - p.off + if wrap.is_some() { k as f32 * g.high } else { 0.0 };
                assert!(line >= p.top && y > -0.5 && y + g.high < g.body.h + 0.5, "{at}: {y}");
            }
            let (a, x) = p.beside(0, None, true, 5, &g);
            assert_eq!((p.beside(a, Some(x), false, 5, &g).0, x), (0, 0.0));
        }
    }
    #[test]
    fn finds_the_partner() {
        let mut p = sheet("f(a, \")\", [\n1 /* ( */ ]) ()");
        p.doc.lang = code::by_name("Rust").unwrap();
        for (at, want) in [(1, Some((1, 23))), (24, Some((23, 1))), (6, None), (2, Some((1, 23)))] { p.doc.one(at, at); assert_eq!(p.partner(), want, "{at}"); }
    }
    #[test]
    fn colours_from_far_away() {
        let mut p = sheet(&format!("/*\n{}*/\nlet x = 1;", "text\n".repeat(400_000)));
        p.doc.lang = code::by_name("Rust").unwrap();
        let last = p.text().lines() - 1;
        assert!(!p.state(last).1);
        let (k, st) = p.last_mark();
        let l = marks(p.text(), p.doc.lang, k, st, || true);
        p.marked(k, l);
        assert_eq!(p.state(last), (State::default(), true));
        assert!(p.state(1000).0 != State::default(), "still in the comment");
    }
}
