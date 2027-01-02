//! What a program has written: the screen as cells, the lines that scrolled out of it, and the marks that change both (VT sequences, as xterm and Windows know them).
use std::{borrow::Cow, collections::{HashMap, VecDeque}, rc::Rc};

/// Colour in 32 bits: the terminal's own, one of 256, or red, green and blue
pub const OWN: u32 = 0;
pub const fn nth(n: u8) -> u32 { 1 << 24 | n as u32 }
pub const fn rgb(c: u32) -> u32 { 2 << 24 | c & 0xFFFFFF }
pub const BOLD: u16 = 1; pub const DIM: u16 = 2; pub const ITALIC: u16 = 4; pub const UNDER: u16 = 8; pub const TURNED: u16 = 16; pub const HIDDEN: u16 = 32; pub const STRIKE: u16 = 64;
/// To be drawn two cells wide, and a cell that belongs to the letter before it
pub const WIDE: u16 = 128; pub const REST: u16 = 256;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Pen { pub ink: u32, pub back: u32, pub marks: u16, /** Number in `links`, 0: none */ pub link: u16 }
/// `c`: a letter, or from `MANY` on the number of a letter with signs on it. A sign also stays in the cell it takes (`REST`), because each of them can be written over alone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell { c: u32, pub pen: Pen }
const MANY: u32 = 0x110000;
const JOINER: char = '\u{200D}';
const EMPTY: Cell = Cell { c: ' ' as u32, pen: Pen { ink: OWN, back: OWN, marks: 0, link: 0 } };
impl Cell { fn blank(pen: Pen) -> Cell { Cell { c: ' ' as u32, pen: Pen { back: pen.back, ..EMPTY.pen } } } pub fn empty(&self) -> bool { self.c == ' ' as u32 || self.pen.marks & REST != 0 } }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line { pub cells: Vec<Cell>, /** Goes on in the next one, because the window was too narrow */ pub wraps: bool }

/// A line that has left the screen, in about an eighth of the room. Thousands of them are kept, and hardly one is looked at again.
struct Old { letters: Letters, pens: Box<[(u16, Pen)]>, wraps: bool }
enum Letters { /** Below 256, as most of them */ Small(Box<[u8]>), All(Box<[u32]>) }
impl Old {
    fn new(l: &Line) -> Old {
        let cells = &l.cells[..l.cells.iter().rposition(|c| *c != EMPTY).map_or(0, |n| n + 1)];
        let letters = if cells.iter().all(|c| c.c < 256) { Letters::Small(cells.iter().map(|c| c.c as u8).collect()) } else { Letters::All(cells.iter().map(|c| c.c).collect()) };
        Old { letters, pens: cells.chunk_by(|a, b| a.pen == b.pen).map(|l| (l.len() as u16, l[0].pen)).collect(), wraps: l.wraps }
    }
    fn line(&self) -> Line {
        let mut pens = self.pens.iter().flat_map(|(n, p)| std::iter::repeat_n(*p, *n as usize));
        let mut cell = |c: u32| Cell { c, pen: pens.next().unwrap_or_default() };
        Line { cells: match &self.letters { Letters::Small(l) => l.iter().map(|c| cell(*c as u32)).collect(), Letters::All(l) => l.iter().map(|c| cell(*c)).collect() }, wraps: self.wraps }
    }
}

/// Line and cell of the first letter, and of the first one that is not in it any more
pub type Span = ((usize, usize), (usize, usize));

/// Texts that cells name by a number, each of them once
#[derive(Default)]
struct Names { l: Vec<Rc<str>>, at: HashMap<Rc<str>, usize>, bytes: usize, /** Came since somebody looked which ones are still in use */ new: usize }
impl Names {
    fn get(&self, n: usize) -> Option<&str> { self.l.get(n).map(|s| &**s) }
    /// `None`: there are too many
    fn put(&mut self, s: &str) -> Option<usize> {
        if let Some(n) = self.at.get(s) { return Some(*n); }
        self.new += 1;
        if self.l.len() >= 60_000 || self.bytes > 8 << 20 { return None; }
        let (s, n) = (Rc::<str>::from(s), self.l.len());
        self.bytes += s.len();
        self.l.push(s.clone());
        self.at.insert(s, n);
        Some(n)
    }
    fn due(&self) -> bool { self.new > 4096.max(self.l.len() / 2) }
    /// Only these stay. Gives the new number of each one.
    fn keep(&mut self, used: &[bool]) -> Vec<usize> {
        let old = std::mem::take(self);
        let l = old.l.iter().zip(used).map(|(s, on)| if *on { self.put(s).unwrap_or(0) } else { 0 }).collect();
        self.new = 0;
        l
    }
}

#[derive(Clone, Copy, Default)]
struct Spot { x: usize, y: usize, pen: Pen, lines: [bool; 2], shift: usize, late: bool }
/// What the mouse tells the program
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mouse { #[default] Off, Clicks, Drags, All }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape { Block, Bar, Line }
#[derive(Default)]
enum State { #[default] Ground, Escape, /** Which letters */ Letters(u8), Csi, Osc(bool), /** Read over until its end */ Skip(bool) }

pub struct Term {
    pub w: usize, pub h: usize, rows: Vec<Line>, past: VecDeque<Old>, /** Lines that were ever dropped at the top, so that a place stays the same place */ gone: usize, most: usize,
    /** The usual screen, while a program has one of its own */ other: Option<(Vec<Line>, Spot)>,
    at: Spot, saved: Spot, top: usize, low: usize, tabs: Vec<bool>, last: Option<char>,
    state: State, params: Vec<(u32, bool)>, some: bool, private: u8, between: u8, text: Vec<u8>, bytes: Vec<u8>,
    pub shown: bool, pub shape: Option<(Shape, bool)>, pub arrows: bool, pub keypad: bool, wraps: bool, origin: bool, insert: bool, pub pastes: bool, pub focus: bool, pub mouse: Mouse, pub sgr: bool, /** The program paints: show it when it is done */ pub holds: bool,
    pub title: String, titles: Vec<String>, pub folder: Option<String>, links: Names, many: Names, pub colours: Vec<Option<u32>>, /** Ink, ground and cursor that a program wants */ pub own: [Option<u32>; 3],
    /** To be sent back */ pub answer: Vec<u8>, pub rings: bool, pub copied: Option<String>, /** Part of the work that is done, 0 to 100. 200: unknown, 300: failed */ pub progress: Option<u32>, /** What the colours are now, for programs that ask */ pub real: [u32; 2],
    /** Windows takes each key with all that belongs to it (win32-input-mode) */ pub exact: bool, /** Flags of the keyboard protocol of kitty, for the usual screen and the other one. The last ones count. */ kitty: [Vec<u32>; 2], /** Wants to know when the colours change */ pub looks: bool, /** Pixels of a cell */ pub px: (u32, u32),
}

/// The letters with two cells, from and to: as conhost 10.0.26100 counts them, measured one by one (see the test `as_conhost_counts`)
const TWO: [(u32, u32); 121] = [
    (0x1100, 0x115F), (0x231A, 0x231B), (0x2329, 0x232A), (0x23E9, 0x23EC), (0x23F0, 0x23F0), (0x23F3, 0x23F3), (0x25FD, 0x25FE), (0x2614, 0x2615), (0x2648, 0x2653), (0x267F, 0x267F), (0x2693, 0x2693), (0x26A1, 0x26A1), (0x26AA, 0x26AB), (0x26BD, 0x26BE), (0x26C4, 0x26C5), (0x26CE, 0x26CE), (0x26D4, 0x26D4), (0x26EA, 0x26EA), (0x26F2, 0x26F3), (0x26F5, 0x26F5), (0x26FA, 0x26FA), (0x26FD, 0x26FD), (0x2705, 0x2705), (0x270A, 0x270B), (0x2728, 0x2728), (0x274C, 0x274C), (0x274E, 0x274E), (0x2753, 0x2755), (0x2757, 0x2757), (0x2795, 0x2797), (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55),
    (0x2E80, 0x2E99), (0x2E9B, 0x2EF3), (0x2F00, 0x2FD5), (0x2FF0, 0x2FFB), (0x3000, 0x303E), (0x3041, 0x3096), (0x3099, 0x30FF), (0x3105, 0x312F), (0x3131, 0x318E), (0x3190, 0x31E3), (0x31F0, 0x321E), (0x3220, 0x3247), (0x3250, 0x4DBF), (0x4E00, 0xA48C), (0xA490, 0xA4C6), (0xA960, 0xA97C), (0xAC00, 0xD7A3), (0xF900, 0xFAFF), (0xFE10, 0xFE19), (0xFE30, 0xFE52), (0xFE54, 0xFE66), (0xFE68, 0xFE6B), (0xFF01, 0xFF60), (0xFFE0, 0xFFE6), (0x16FE0, 0x16FE4), (0x16FF0, 0x16FF1), (0x17000, 0x187F7), (0x18800, 0x18CD5), (0x18D00, 0x18D08), (0x1AFF0, 0x1AFF3), (0x1AFF5, 0x1AFFB), (0x1AFFD, 0x1AFFE), (0x1B000, 0x1B122), (0x1B132, 0x1B132), (0x1B150, 0x1B152), (0x1B155, 0x1B155), (0x1B164, 0x1B167), (0x1B170, 0x1B2FB),
    (0x1F004, 0x1F004), (0x1F0CF, 0x1F0CF), (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A), (0x1F1E6, 0x1F202), (0x1F210, 0x1F23B), (0x1F240, 0x1F248), (0x1F250, 0x1F251), (0x1F260, 0x1F265), (0x1F300, 0x1F320), (0x1F32D, 0x1F335), (0x1F337, 0x1F37C), (0x1F37E, 0x1F393), (0x1F3A0, 0x1F3CA), (0x1F3CF, 0x1F3D3), (0x1F3E0, 0x1F3F0), (0x1F3F4, 0x1F3F4), (0x1F3F8, 0x1F43E), (0x1F440, 0x1F440), (0x1F442, 0x1F4FC), (0x1F4FF, 0x1F53D), (0x1F54B, 0x1F54E), (0x1F550, 0x1F567), (0x1F57A, 0x1F57A), (0x1F595, 0x1F596), (0x1F5A4, 0x1F5A4), (0x1F5FB, 0x1F64F), (0x1F680, 0x1F6C5), (0x1F6CC, 0x1F6CC), (0x1F6D0, 0x1F6D2), (0x1F6D5, 0x1F6D7), (0x1F6DC, 0x1F6DF), (0x1F6EB, 0x1F6EC), (0x1F6F4, 0x1F6FC), (0x1F7E0, 0x1F7EB), (0x1F7F0, 0x1F7F0), (0x1F90C, 0x1F93A), (0x1F93C, 0x1F945), (0x1F947, 0x1F9FF), (0x1FA70, 0x1FA7C), (0x1FA80, 0x1FA88), (0x1FA90, 0x1FABD), (0x1FABF, 0x1FAC5), (0x1FACE, 0x1FADB), (0x1FAE0, 0x1FAE8), (0x1FAF0, 0x1FAF8), (0x20000, 0x2FFFD), (0x30000, 0x3FFFD),
];
/// Cells a letter takes. conhost writes the screen of a program anew for us and counts every letter by itself, so signs that sit on another one take a cell as well: ⚠ with U+FE0F are two, a family of three is eight.
pub fn wide(c: char) -> usize { let n = c as u32; if n >= TWO[0].0 && TWO.get(TWO.partition_point(|r| r.1 < n)).is_some_and(|r| r.0 <= n) { 2 } else { 1 } }
/// Signs that change the letter before them
fn sits(c: char) -> bool { let n = c as u32; n == 0xAD || n >= 0x300 && (crate::ui::field::joined(c) || matches!(n, 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0xE0100..=0xE01EF | 0x1160..=0x11FF)) }
/// The line letters of old terminals
fn drawn(c: char) -> char { match c { '`' => '◆', 'a' => '▒', 'f' => '°', 'g' => '±', 'j' => '┘', 'k' => '┐', 'l' => '┌', 'm' => '└', 'n' => '┼', 'o' => '⎺', 'p' => '⎻', 'q' => '─', 'r' => '⎼', 's' => '⎽', 't' => '├', 'u' => '┤', 'v' => '┴', 'w' => '┬', 'x' => '│', 'y' => '≤', 'z' => '≥', '{' => 'π', '|' => '≠', '}' => '£', '~' => '·', c => c } }

impl Term {
    pub fn new(w: usize, h: usize, most: usize) -> Term {
        let (w, h) = (w.max(2), h.max(1));
        Term {
            w, h, rows: vec![Line::default(); h], past: VecDeque::new(), gone: 0, most, other: None, at: Spot::default(), saved: Spot::default(), top: 0, low: h - 1, tabs: vec![], last: None,
            state: State::Ground, params: vec![], some: false, private: 0, between: 0, text: vec![], bytes: vec![],
            shown: true, shape: None, arrows: false, keypad: false, wraps: true, origin: false, insert: false, pastes: false, focus: false, mouse: Mouse::Off, sgr: false, holds: false,
            title: String::new(), titles: vec![], folder: None, links: Names::default(), many: Names::default(), colours: vec![None; 256], own: [None; 3], answer: vec![], rings: false, copied: None, progress: None, real: [0xFFFFFF, 0], exact: false, kitty: Default::default(), looks: false, px: (0, 0),
        }
    }
    /// Cursor on the screen
    pub fn cursor(&self) -> (usize, usize) { (self.at.x.min(self.w - 1), self.at.y) }
    /// Lines that are there, the old ones first
    pub fn long(&self) -> usize { self.past.len() + self.h }
    /// Number of the first line that is still there. Lines keep their number while others go.
    pub fn first(&self) -> usize { self.gone }
    /// Number of the upper line of the screen
    pub fn screen(&self) -> usize { self.gone + self.past.len() }
    pub fn line(&self, n: usize) -> Option<Cow<'_, Line>> { let n = n.checked_sub(self.gone)?; if n < self.past.len() { self.past.get(n).map(|l| Cow::Owned(l.line())) } else { self.rows.get(n - self.past.len()).map(Cow::Borrowed) } }
    pub fn full(&self) -> bool { self.other.is_some() }
    pub fn link(&self, n: u16) -> Option<&str> { self.links.get((n as usize).checked_sub(1)?) }
    pub fn letter(&self, c: &Cell, out: &mut String) { if c.c >= MANY { out.push_str(self.many.get((c.c - MANY) as usize).unwrap_or("?")); } else { out.push(char::from_u32(c.c).unwrap_or('?')); } }

    fn row(&mut self) -> &mut Line { let y = self.at.y; &mut self.rows[y] }
    /// At least `n` cells
    fn reach(l: &mut Line, n: usize) { if l.cells.len() < n { l.cells.resize(n, EMPTY); } }
    /// Half of a wide letter is nothing: it goes as a whole. Signs are no half, `knit` looks after them.
    fn tear(l: &mut Line, x: usize) { if l.cells.get(x).is_some_and(|c| c.pen.marks & REST != 0 && c.c == ' ' as u32) { let b = Cell::blank(l.cells[x].pen); if x > 0 { l.cells[x - 1] = b; } l.cells[x] = b; } }

    pub fn feed(&mut self, data: &[u8]) {
        let mut l = data;
        // Letters that were cut in the middle
        if !self.bytes.is_empty() {
            while let [b, rest @ ..] = l { if *b & 0xC0 != 0x80 || self.bytes.len() >= 4 { break; } self.bytes.push(*b); l = rest; }
            let b = std::mem::take(&mut self.bytes);
            match std::str::from_utf8(&b) { Ok(s) => { for c in s.chars() { self.take(c); } } Err(e) if e.error_len().is_none() && l.is_empty() => { self.bytes = b; return; } Err(_) => self.take('\u{FFFD}') }
        }
        while !l.is_empty() {
            match std::str::from_utf8(l) {
                Ok(s) => { self.words(s); return; }
                Err(e) => {
                    let (good, bad) = l.split_at(e.valid_up_to());
                    self.words(std::str::from_utf8(good).unwrap_or(""));
                    match e.error_len() { Some(n) => { self.take('\u{FFFD}'); l = &bad[n..]; } None => { self.bytes = bad.to_vec(); return; } }
                }
            }
        }
    }
    fn words(&mut self, s: &str) { for c in s.chars() { self.take(c); } }
    fn take(&mut self, c: char) {
        match &mut self.state {
            State::Ground => match c { '\0'..='\u{1F}' | '\u{7F}' => self.control(c), c => self.put(c) },
            State::Osc(ends) | State::Skip(ends) => {
                let ended = std::mem::take(ends);
                let skips = matches!(self.state, State::Skip(_));
                if matches!(c, '\u{18}' | '\u{1A}') { self.state = State::Ground; return; }
                if ended && c == '\\' || c == '\u{7}' && !skips || c == '\u{9C}' { self.state = State::Ground; if !skips { self.osc(); } return; }
                // Something else begins
                if ended { self.state = State::Escape; return self.take(c); }
                if c == '\u{1B}' { match &mut self.state { State::Osc(e) | State::Skip(e) => *e = true, _ => {} } return; }
                if !skips && self.text.len() < 1 << 20 { let mut b = [0; 4]; self.text.extend(c.encode_utf8(&mut b).bytes()); }
            }
            _ if c == '\u{1B}' => self.state = State::Escape,
            _ if c == '\u{18}' || c == '\u{1A}' => self.state = State::Ground,
            _ if c < ' ' => self.control(c),
            State::Escape => self.escape(c),
            State::Letters(n) => { let n = *n; self.state = State::Ground; if n < 2 { self.at.lines[n as usize] = c == '0'; } else if n == 9 && c == '8' { for l in &mut self.rows { l.cells = vec![Cell { c: 'E' as u32, ..EMPTY }; self.w]; } } }
            State::Csi => match c {
                '0'..='9' => { self.some = true; let v = c as u32 - 48; if let Some(p) = self.params.last_mut() { p.0 = p.0.saturating_mul(10).saturating_add(v).min(0xFFFFFF); } }
                ';' | ':' => { self.some = true; if self.params.len() < 40 { self.params.push((0, c == ':')); } }
                '<'..='?' => self.private = c as u8,
                ' '..='/' => self.between = c as u8,
                '@'..='~' => { self.state = State::Ground; self.csi(c); }
                _ => self.state = State::Ground,
            },
        }
    }
    fn control(&mut self, c: char) {
        match c {
            '\u{7}' => self.rings = true,
            '\u{8}' => { self.at.x = self.at.x.min(self.w - 1).saturating_sub(1); self.at.late = false; }
            '\t' => { self.at.x = self.tab(1); self.at.late = false; }
            '\n' | '\u{B}' | '\u{C}' => self.down(),
            '\r' => (self.at.x, self.at.late) = (0, false),
            '\u{E}' => self.at.shift = 1, '\u{F}' => self.at.shift = 0,
            '\u{1B}' => self.state = State::Escape,
            _ => {}
        }
    }
    fn tab(&self, n: usize) -> usize { let mut x = self.at.x; for _ in 0..n.min(self.w) { x += 1; while x < self.w - 1 && !self.tabs.get(x).copied().unwrap_or(x.is_multiple_of(8)) { x += 1; } } x.min(self.w - 1) }
    /// To the next line. At the lower end of the region everything goes up.
    fn down(&mut self) { self.at.late = false; if self.at.y == self.low { self.up(1); } else if self.at.y + 1 < self.h { self.at.y += 1; } }
    fn up(&mut self, n: usize) {
        let n = n.min(self.low + 1 - self.top);
        self.rows[self.top..=self.low].rotate_left(n);
        for y in self.low + 1 - n..=self.low {
            if self.top == 0 && self.other.is_none() { self.keep(y); }
            let l = &mut self.rows[y];
            l.cells.clear();
            l.wraps = false;
            if self.at.pen.back != OWN { l.cells.resize(self.w, Cell::blank(self.at.pen)); }
        }
    }
    /// It goes to the lines above
    fn keep(&mut self, y: usize) { self.past.push_back(Old::new(&self.rows[y])); if self.past.len() > self.most { self.past.pop_front(); self.gone += 1; } }
    fn back(&mut self, n: usize) { self.push_down(self.top, n); }
    /// Empty lines from `y` on, and what was there goes down
    fn push_down(&mut self, y: usize, n: usize) { let n = n.min(self.low + 1 - y); self.rows[y..=self.low].rotate_right(n); self.rows[y..y + n].fill(Line::default()); }

    fn put(&mut self, c: char) {
        let c = if self.at.lines[self.at.shift] { drawn(c) } else { c };
        let n = wide(c);
        if self.at.late && self.wraps { self.row().wraps = true; self.at.x = 0; self.down(); }
        if self.at.x + n > self.w { if !self.wraps { self.at.x = self.w - n; } else { self.wipe(self.at.y, self.at.x, self.w); self.row().wraps = true; self.at.x = 0; self.down(); } }
        self.last = Some(c);
        let (x, w, insert, mut pen) = (self.at.x, self.w, self.insert, self.at.pen);
        let l = self.row();
        Term::reach(l, x + n);
        // Few letters have signs, and only they need a look at the cells around
        let rest = |x: usize| l.cells.get(x).is_some_and(|c| c.pen.marks & REST != 0);
        let near = insert || sits(c) || rest(x) || rest(x + n) || x > 0 && l.cells[x - 1].c == JOINER as u32;
        if insert { Term::tear(l, x); for _ in 0..n { l.cells.insert(x, EMPTY); } Term::tear(l, w); l.cells.truncate(w); }
        Term::tear(l, x);
        Term::tear(l, x + n);
        if n == 2 { pen.marks |= WIDE; }
        l.cells[x] = Cell { c: c as u32, pen };
        if n == 2 { l.cells[x + 1] = Cell { c: ' ' as u32, pen: Pen { marks: pen.marks & !WIDE | REST, ..pen } }; }
        l.wraps = false;
        self.at.late = x + n >= w;
        self.at.x = (x + n).min(w - 1);
        if near { self.knit(self.at.y, x, if insert { w } else { x + n }); }
    }
    /// The letter that a cell takes by itself
    fn own(&self, c: &Cell) -> char { if c.c >= MANY { self.many.get((c.c - MANY) as usize).and_then(|s| s.chars().next()).unwrap_or('?') } else { char::from_u32(c.c).unwrap_or('?') } }
    /// Puts letters and their signs together again, around cells that were changed: the first cell gets the whole of it, the others only keep their places
    fn knit(&mut self, y: usize, from: usize, to: usize) {
        // Between the letter and `from` there may be the two cells of one that was torn
        let mut at = from.saturating_sub(2);
        while at > 0 && self.rows[y].cells.get(at).is_some_and(|c| c.pen.marks & REST != 0) { at -= 1; }
        let (mut s, mut x) = (String::new(), at);
        loop {
            let cell = self.rows[y].cells.get(x).copied();
            let (c, rest) = cell.map_or((' ', false), |c| (self.own(&c), c.pen.marks & REST != 0));
            let half = rest && c == ' ';
            // Pictures with a joiner between them are one
            let on = half || sits(c) || c >= '\u{2190}' && s.ends_with(JOINER) && s.starts_with(|c| c >= '\u{2190}');
            if !on {
                self.name(y, at, &s);
                if cell.is_none() || x > to && !rest { return; }
                s.clear();
                at = x;
            }
            if !on || !half && !s.is_empty() && s.chars().count() <= 12 { s.push(c); }
            let cell = &mut self.rows[y].cells[x];
            cell.c = c as u32;
            cell.pen.marks = cell.pen.marks & !(WIDE | REST) | if on { REST } else if wide(c) == 2 { WIDE } else { 0 };
            x += 1;
        }
    }
    /// Gives a cell a letter with all its signs
    fn name(&mut self, y: usize, x: usize, s: &str) {
        let Some(c) = s.chars().next() else { return };
        let mut n = c as u32;
        if s.len() > c.len_utf8() {
            // When there are too many, the signs are left out
            if self.many.due() { self.tidy(); }
            if let Some(k) = self.many.put(s) { n = MANY + k as u32; }
        }
        let cell = &mut self.rows[y].cells[x];
        cell.c = n;
        // Signs that make a picture of it, which needs the room
        if c != ' ' && s.contains(['\u{FE0F}', '\u{20E3}']) { cell.pen.marks |= WIDE; }
    }

    /// Everything that names a letter or a link
    fn each(&mut self, mut f: impl FnMut(&mut u32, &mut u16)) {
        let mut none = 0;
        if let Some((rows, at)) = &mut self.other { for c in rows.iter_mut().flat_map(|l| &mut l.cells) { f(&mut c.c, &mut c.pen.link); } f(&mut none, &mut at.pen.link); }
        for c in self.rows.iter_mut().flat_map(|l| &mut l.cells) { f(&mut c.c, &mut c.pen.link); }
        for l in &mut self.past { for (_, p) in &mut l.pens { f(&mut none, &mut p.link); } if let Letters::All(l) = &mut l.letters { for c in l { f(c, &mut 0); } } }
        for at in [&mut self.at, &mut self.saved] { f(&mut none, &mut at.pen.link); }
    }
    /// Forgets the links and letters that nobody names any more
    fn tidy(&mut self) {
        let (mut links, mut many) = (vec![false; self.links.l.len() + 1], vec![false; self.many.l.len()]);
        self.each(|c, link| { links[*link as usize] = true; if *c >= MANY { many[(*c - MANY) as usize] = true; } });
        let (links, many) = (self.links.keep(&links[1..]), self.many.keep(&many));
        self.each(|c, link| {
            if *link > 0 { *link = links[*link as usize - 1] as u16 + 1; }
            if *c >= MANY { *c = MANY + many[(*c - MANY) as usize] as u32; }
        });
    }

    fn escape(&mut self, c: char) {
        self.state = State::Ground;
        match c {
            '[' => { self.params = vec![(0, false)]; (self.some, self.private, self.between, self.state) = (false, 0, 0, State::Csi); }
            ']' => { self.text.clear(); self.state = State::Osc(false); }
            'P' | 'X' | '^' | '_' => self.state = State::Skip(false),
            '(' => self.state = State::Letters(0), ')' => self.state = State::Letters(1), '*' | '+' | '-' | '.' | '/' | '%' | ' ' => self.state = State::Letters(5), '#' => self.state = State::Letters(9),
            '7' => self.saved = self.at, '8' => self.at = self.saved,
            'D' => self.down(), 'E' => { self.at.x = 0; self.down(); }
            'M' => { self.at.late = false; if self.at.y == self.top { self.back(1); } else { self.at.y = self.at.y.saturating_sub(1); } }
            'H' => { let (x, w) = (self.at.x, self.w); self.set_tabs(w); self.tabs[x] = true; }
            // Exact keys and focus are between Windows and us, the program did not ask for them
            'c' => { let (w, h, most, real, px, exact, focus) = (self.w, self.h, self.most, self.real, self.px, self.exact, self.focus); let (past, gone, many, links) = (std::mem::take(&mut self.past), self.gone, /* the lines above still name them */ std::mem::take(&mut self.many), std::mem::take(&mut self.links)); *self = Term { past, gone, real, px, exact, focus, many, links, ..Term::new(w, h, most) }; }
            '=' => self.keypad = true, '>' => self.keypad = false,
            _ => {}
        }
    }
    fn set_tabs(&mut self, w: usize) { for x in self.tabs.len()..w { self.tabs.push(x.is_multiple_of(8)); } }
    /// The nth number, or what it means when it is not there
    fn num(&self, n: usize, usual: usize) -> usize { self.params.get(n).map_or(usual, |p| if p.0 == 0 { usual } else { p.0 as usize }) }
    fn say(&mut self, s: &str) { if self.answer.len() < 4096 { self.answer.extend(s.bytes()); } }

    /// The program can tell keys apart that are the same byte otherwise, such as Tab and Ctrl + I
    pub fn kitty(&self) -> bool { self.kitty[self.other.is_some() as usize].last().is_some_and(|f| f & 1 != 0) }
    /// Dark or light, as a program is told of it
    pub fn look(&self) -> &'static str { if crate::ui::draw::Color(self.real[1], 1.0).light() < 0.5 { "\x1b[?997;1n" } else { "\x1b[?997;2n" } }
    fn csi(&mut self, c: char) {
        let n = self.num(0, 1);
        let (w, h) = (self.w, self.h);
        if !matches!(c, 'm' | 'h' | 'l' | 'n' | 'c' | 'q' | 'p' | 't' | 'b' | 'u') { self.at.late = false; }
        let blank = Cell::blank(self.at.pen);
        match (self.private, self.between, c) {
            (0, 0, 'A') => { let top = if self.at.y >= self.top { self.top } else { 0 }; self.at.y = self.at.y.saturating_sub(n).max(top); }
            (0, 0, 'B' | 'e') => { let low = if self.at.y <= self.low { self.low } else { h - 1 }; self.at.y = (self.at.y + n).min(low); }
            (0, 0, 'C' | 'a') => self.at.x = (self.at.x + n).min(w - 1), (0, 0, 'D') => self.at.x = self.at.x.saturating_sub(n),
            (0, 0, 'E') => { self.at.x = 0; self.at.y = (self.at.y + n).min(self.low.max(self.at.y)); } (0, 0, 'F') => { self.at.x = 0; self.at.y = self.at.y.saturating_sub(n); }
            (0, 0, 'G' | '`') => self.at.x = (n - 1).min(w - 1), (0, 0, 'd') => self.go(self.at.x, n - 1),
            (0, 0, 'H' | 'f') => self.go(self.num(1, 1) - 1, n - 1),
            (0, 0, 'I') => self.at.x = self.tab(n), (0, 0, 'Z') => for _ in 0..n.min(w) { self.at.x = (0..self.at.x).rev().find(|x| self.tabs.get(*x).copied().unwrap_or(x.is_multiple_of(8))).unwrap_or(0); },
            (0 | b'?', 0, 'J') => match self.params[0].0 {
                0 => { self.wipe(self.at.y, self.at.x, w); for y in self.at.y + 1..h { self.wipe(y, 0, w); } }
                1 => { for y in 0..self.at.y { self.wipe(y, 0, w); } self.wipe(self.at.y, 0, self.at.x + 1); }
                2 => {
                    // What was on the screen can still be read above
                    if self.other.is_none() && self.rows.iter().any(|l| l.cells.iter().any(|c| *c != EMPTY)) { let used = self.rows.iter().rposition(|l| l.cells.iter().any(|c| *c != EMPTY)).map_or(0, |n| n + 1); let (top, low) = (self.top, self.low); (self.top, self.low) = (0, h - 1); self.up(used); (self.top, self.low) = (top, low); }
                    for y in 0..h { self.wipe(y, 0, w); }
                }
                3 => { self.gone += self.past.len(); self.past.clear(); }
                _ => {}
            },
            (0 | b'?', 0, 'K') => match self.params[0].0 { 0 => self.wipe(self.at.y, self.at.x, w), 1 => self.wipe(self.at.y, 0, self.at.x + 1), 2 => self.wipe(self.at.y, 0, w), _ => {} },
            (0, 0, 'X') => self.wipe(self.at.y, self.at.x, self.at.x + n),
            (0, 0, '@') => { let x = self.at.x; let l = self.row(); if l.cells.len() > x { Term::tear(l, x); for _ in 0..n.min(w - x) { l.cells.insert(x, blank); } Term::tear(l, w); l.cells.truncate(w); self.knit(self.at.y, x, w); } }
            (0, 0, 'P') => { let x = self.at.x; let l = self.row(); if l.cells.len() > x { Term::tear(l, x); let to = (x + n).min(l.cells.len()); Term::tear(l, to); l.cells.drain(x..to); }
                if blank != EMPTY { Term::reach(l, w - n.min(w - x)); l.cells.resize(w, blank); }
                self.knit(self.at.y, x, x); }
            (0, 0, 'L' | 'M') if (self.top..=self.low).contains(&self.at.y) => { let y = self.at.y; self.at.x = 0; if c == 'L' { self.push_down(y, n); } else { let n = n.min(self.low + 1 - y); self.rows[y..=self.low].rotate_left(n); self.rows[self.low + 1 - n..=self.low].fill(Line::default()); } }
            (0, 0, 'S') => self.up(n), (0, 0, 'T') => self.back(n),
            (0, 0, 'b') => if let Some(c) = self.last { for _ in 0..n.min(w) { self.put(c); } },
            (0, 0, 'g') => { self.set_tabs(w); if self.params[0].0 == 3 { self.tabs.fill(false); } else { let x = self.at.x; self.tabs[x] = false; } }
            (0, 0, 'r') => { let (a, b) = (n - 1, self.num(1, h).min(h) - 1); if a < b { (self.top, self.low) = (a, b); self.go(0, 0); } }
            (0, 0, 's') => self.saved = self.at, (0, 0, 'u') => self.at = self.saved,
            (0, 0, 'm') => self.pen(),
            (0, 0, 'n') => match self.params[0].0 { 5 => self.say("\x1b[0n"), 6 => { let s = format!("\x1b[{};{}R", self.at.y + 1 - if self.origin { self.top } else { 0 }, self.at.x + 1); self.say(&s); } _ => {} },
            (0, 0, 'c') => self.say("\x1b[?62;22;52c"), (b'>', 0, 'c') => self.say("\x1b[>41;340;0c"), (b'>', 0, 'q') => self.say(concat!("\x1bP>|hTerm ", env!("CARGO_PKG_VERSION"), "\x1b\\")),
            (b'?', 0, 'n') => if self.params[0].0 == 996 { let s = self.look(); self.say(s); },
            (b'?' | b'>' | b'<' | b'=', 0, 'u') => {
                let (f, how, l) = (self.params[0].0 & 1, self.num(1, 1), &mut self.kitty[self.other.is_some() as usize]);
                match self.private {
                    // Only the first flag is there. A program sees that in the answer.
                    b'?' => { let s = format!("\x1b[?{}u", l.last().unwrap_or(&0)); self.say(&s); }
                    b'>' => { if l.len() > 15 { l.remove(0); } l.push(f); }
                    b'<' => l.truncate(l.len().saturating_sub(n)),
                    _ => { let was = l.pop().unwrap_or(0); l.push(match how { 2 => was | f, 3 => was & !f, _ => f }); }
                }
            }
            (0, 0, 't') => match self.params[0].0 { k @ (14 | 16) if self.px.0 > 0 => { let (x, y) = if k == 14 { (w as u32, h as u32) } else { (1, 1) }; let s = format!("\x1b[{};{};{}t", k - 10, y * self.px.1, x * self.px.0); self.say(&s); } 18 => { let s = format!("\x1b[8;{h};{w}t"); self.say(&s); } 22 => if self.titles.len() < 20 { self.titles.push(self.title.clone()); }, 23 => if let Some(t) = self.titles.pop() { self.title = t; }, _ => {} },
            (0, b' ', 'q') => self.shape = match self.params[0].0 { 0 => None, 1 | 2 => Some((Shape::Block, self.params[0].0 == 1)), 3 | 4 => Some((Shape::Line, self.params[0].0 == 3)), 5 | 6 => Some((Shape::Bar, self.params[0].0 == 5)), _ => self.shape },
            (0, b'!', 'p') => { (self.shown, self.arrows, self.origin, self.insert, self.wraps, self.keypad) = (true, false, false, false, true, false); (self.top, self.low, self.at.pen, self.saved) = (0, h - 1, Pen::default(), Spot::default()); self.kitty = Default::default(); }
            (b'?', b'$', 'p') => { let m = self.params[0].0; let on = match m { 1 => self.arrows, 6 => self.origin, 7 => self.wraps, 25 => self.shown, 1000 => self.mouse != Mouse::Off, 1002 => self.mouse == Mouse::Drags, 1003 => self.mouse == Mouse::All, 1004 => self.focus, 1006 => self.sgr, 1049 | 47 | 1047 => self.other.is_some(), 2004 => self.pastes, 2026 => self.holds, 2031 => self.looks, 9001 => self.exact, _ => { let s = format!("\x1b[?{m};0$y"); return self.say(&s); } }; let s = format!("\x1b[?{m};{}$y", if on { 1 } else { 2 }); self.say(&s); }
            (0, 0, 'h' | 'l') => for p in self.params.clone() { if p.0 == 4 { self.insert = c == 'h'; } },
            (b'?', 0, 'h' | 'l') => for p in self.params.clone() { self.mode(p.0, c == 'h'); },
            _ => {}
        }
    }
    fn go(&mut self, x: usize, y: usize) { let (top, low) = if self.origin { (self.top, self.low) } else { (0, self.h - 1) }; (self.at.x, self.at.y, self.at.late) = (x.min(self.w - 1), (top + y).min(low), false); }
    fn wipe(&mut self, y: usize, from: usize, to: usize) {
        let (b, w) = (Cell::blank(self.at.pen), self.w);
        let l = &mut self.rows[y];
        if to >= w { l.wraps = false; }
        Term::tear(l, from);
        Term::tear(l, to);
        if b == EMPTY && to >= l.cells.len() { l.cells.truncate(from); return self.knit(y, from, from); }
        let to = to.min(w);
        Term::reach(l, to);
        if from < to { l.cells[from..to].fill(b); }
        self.knit(y, from, to);
    }
    fn mode(&mut self, n: u32, on: bool) {
        match n {
            1 => self.arrows = on, 6 => { self.origin = on; self.go(0, 0); } 7 => self.wraps = on, 25 => self.shown = on,
            1000 => self.mouse = if on { Mouse::Clicks } else { Mouse::Off }, 1002 => self.mouse = if on { Mouse::Drags } else { Mouse::Off }, 1003 => self.mouse = if on { Mouse::All } else { Mouse::Off },
            1004 => self.focus = on, 1006 => self.sgr = on, 2004 => self.pastes = on, 2026 => self.holds = on, 2031 => self.looks = on, 9001 => self.exact = on,
            1048 => if on { self.saved = self.at; } else { self.at = self.saved; },
            47 | 1047 | 1049 if on != self.other.is_some() => {
                if on { let empty = vec![Line::default(); self.h]; self.other = Some((std::mem::replace(&mut self.rows, empty), self.at)); if n == 1049 { (self.at.x, self.at.y) = (0, 0); } } else if let Some((rows, at)) = self.other.take() { self.rows = rows; self.rows.resize(self.h, Line::default()); if n == 1049 { self.at = at; self.at.y = at.y.min(self.h - 1); self.at.x = at.x.min(self.w - 1); } }
                (self.top, self.low) = (0, self.h - 1);
            }
            _ => {}
        }
    }
    /// Colours and kinds of letters
    fn pen(&mut self) {
        let l = std::mem::take(&mut self.params);
        let mut i = 0;
        while i < l.len() {
            // What hangs on with a colon belongs to the number before
            let sub = l[i + 1..].iter().take_while(|p| p.1).count();
            let pen = &mut self.at.pen;
            let mut set = |m: u16, on: bool| if on { pen.marks |= m } else { pen.marks &= !m };
            match l[i].0 {
                0 => *pen = Pen { link: pen.link, ..Pen::default() },
                1 => set(BOLD, true), 2 => set(DIM, true), 3 => set(ITALIC, true), 4 => set(UNDER, sub == 0 || l[i + 1].0 != 0), 7 => set(TURNED, true), 8 => set(HIDDEN, true), 9 => set(STRIKE, true), 21 => set(UNDER, true),
                22 => set(BOLD | DIM, false), 23 => set(ITALIC, false), 24 => set(UNDER, false), 27 => set(TURNED, false), 28 => set(HIDDEN, false), 29 => set(STRIKE, false),
                n @ 30..=37 => pen.ink = nth(n as u8 - 30), 39 => pen.ink = OWN, n @ 40..=47 => pen.back = nth(n as u8 - 40), 49 => pen.back = OWN, n @ 90..=97 => pen.ink = nth(n as u8 - 82), n @ 100..=107 => pen.back = nth(n as u8 - 92),
                n @ (38 | 48 | 58) => {
                    // With colons there may be a colour space before the three
                    let v: Vec<u32> = if sub > 0 { l[i + 1..i + 1 + sub].iter().map(|p| p.0).collect() } else { l[i + 1..].iter().take(4).map(|p| p.0).collect() };
                    let (c, used) = match v[..] { [5, n, ..] => (Some(nth(n.min(255) as u8)), 2), [2, _, r, g, b, ..] if sub >= 5 => (Some((r, g, b)), 0).map_rgb(), [2, r, g, b, ..] => (Some((r, g, b)), 4).map_rgb(), _ => (None, 0) };
                    if let Some(c) = c { if n == 38 { pen.ink = c; } else if n == 48 { pen.back = c; } }
                    if sub == 0 { i += used; }
                }
                _ => {}
            }
            i += 1 + sub;
        }
    }
    fn osc(&mut self) {
        let t = String::from_utf8_lossy(&std::mem::take(&mut self.text)).into_owned();
        let (n, rest) = t.split_once(';').unwrap_or((&t, ""));
        match n {
            // Also without signs that turn the direction, or a title could read as another one
            "0" | "2" => self.title = rest.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).take(300).collect(),
            "7" => self.folder = rest.strip_prefix("file://").and_then(|p| p.split_once('/')).and_then(|p| place(p.1)).filter(|p| near(p)).or(self.folder.take()),
            "9" => match rest.split(';').collect::<Vec<_>>()[..] {
                // Only a shell says that, with its prompt. What a program has left behind when it was stopped ends here.
                ["9", p] => { let p = p.trim_matches('"'); self.folder = near(p).then(|| p.into()); (self.mouse, self.holds, self.kitty, self.pastes, self.shown) = (Mouse::Off, false, Default::default(), false, true); }
                ["4", state, ref more @ ..] => { let part = more.first().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0).min(100); self.progress = match state { "1" | "4" => Some(part), "2" => Some(300), "3" => Some(200), _ => None }; }
                // With a number in front it is a command, otherwise something to tell the user
                [first, ..] if !rest.is_empty() && first.parse::<u32>().is_err() => self.rings = true,
                _ => {}
            },
            "777" => if rest.starts_with("notify;") { self.rings = true; },
            // Of kitty: "a=b:c=d;text". A question and one that is taken back do not ring.
            "99" => { let (how, said) = rest.split_once(';').unwrap_or((rest, "")); if !said.is_empty() && !how.split(':').any(|h| matches!(h, "p=?" | "p=close" | "p=alive" | "d=0")) { self.rings = true; } }
            // "id=..;address", an empty address ends it
            "8" => { let to = rest.split_once(';').map_or("", |p| p.1); if self.links.due() { self.tidy(); } self.at.pen.link = Some(to).filter(|t| (1..=2000).contains(&t.len())).and_then(|t| self.links.put(t)).map_or(0, |n| n as u16 + 1); }
            "52" => if let Some((_, d)) = rest.split_once(';') && d != "?" { self.copied = crate::sys::web::from_base64(d.trim_end_matches('=')).and_then(|b| String::from_utf8(b).ok()); },
            "4" => for p in rest.split(';').collect::<Vec<_>>().chunks(2) { if let [n, c] = p && let Ok(n) = n.parse::<u8>() && let Some(c) = colour(c) { self.colours[n as usize] = Some(c); } },
            "104" => if rest.is_empty() { self.colours.fill(None); } else { for n in rest.split(';').filter_map(|n| n.parse::<u8>().ok()) { self.colours[n as usize] = None; } },
            "10" | "11" | "12" => { let k = n.as_bytes()[1] as usize - 48; if rest == "?" { let c = self.own[k].unwrap_or(self.real[k.min(1)]); let s = format!("\x1b]{n};rgb:{0:02x}{0:02x}/{1:02x}{1:02x}/{2:02x}{2:02x}\x1b\\", c >> 16 & 255, c >> 8 & 255, c & 255); self.say(&s); } else { self.own[k] = colour(rest); } }
            "110" | "111" | "112" => self.own[n.as_bytes()[2] as usize - 48] = None,
            _ => {}
        }
    }

    /// Another size. Windows writes the screen again after it, so lines are neither broken nor joined here.
    pub fn resize(&mut self, w: usize, h: usize) {
        let (w, h) = (w.max(2), h.max(1));
        if (w, h) == (self.w, self.h) { return; }
        if h < self.h {
            // Empty lines below go first, then the upper ones
            let mut over = self.h - h;
            while over > 0 && self.at.y + 1 < self.rows.len() && self.rows.last().is_some_and(|l| l.cells.is_empty()) { self.rows.pop(); over -= 1; }
            (self.top, self.low) = (0, self.rows.len() - 1);
            for _ in 0..over { if self.other.is_none() { self.keep(0); } self.rows.remove(0); self.at.y = self.at.y.saturating_sub(1); }
        }
        self.rows.resize(h, Line::default());
        (self.w, self.h, self.top, self.low) = (w, h, 0, h - 1);
        for y in 0..h { let l = &mut self.rows[y]; Term::tear(l, w); l.cells.truncate(w); self.knit(y, w, w); }
        self.at.x = self.at.x.min(w - 1);
        self.at.y = self.at.y.min(h - 1);
        self.at.late = false;
        self.saved.x = self.saved.x.min(w - 1);
        self.saved.y = self.saved.y.min(h - 1);
    }
    pub fn forget(&mut self) { self.gone += self.past.len(); self.past.clear(); }

    /// Text between two places (line, cell), the second one is not in it. `block`: the same cells of each line.
    pub fn text(&self, a: (usize, usize), b: (usize, usize), block: bool) -> String {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let mut s = String::new();
        for n in a.0.max(self.gone)..=b.0 {
            let Some(l) = self.line(n) else { break };
            let (from, to) = if block { (a.1.min(b.1), a.1.max(b.1)) } else { (if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { usize::MAX }) };
            let mut part = String::new();
            for c in l.cells.iter().take(to).skip(from) { if c.pen.marks & REST == 0 { self.letter(c, &mut part); } }
            let on = l.wraps && !block && n < b.0;
            s.push_str(if on { &part } else { part.trim_end() });
            if n < b.0 && !on { s.push_str("\r\n"); }
        }
        s
    }
    /// A line as text, and the cell of each letter in it
    pub fn plain(&self, n: usize) -> (String, Vec<usize>) { let (mut s, mut at) = (String::new(), vec![]); if let Some(l) = self.line(n) { for (x, c) in l.cells.iter().enumerate() { if c.pen.marks & REST == 0 { let from = s.len(); self.letter(c, &mut s); at.resize(at.len() + s.len() - from, x); } } } (s, at) }
    /// The line that a row is a part of, as it was written before the window broke it: its text, line and cell of each byte, and the first row after it. At most 200 rows, because a line may have no end. `small`: without capitals.
    fn whole(&self, n: usize, small: bool) -> (String, Vec<(usize, usize)>, usize) {
        let (mut s, mut at, mut n) = (String::new(), vec![], n);
        for _ in 0..200 {
            let (part, cells) = self.plain(n);
            for (i, c) in part.char_indices() { let from = s.len(); if small { s.extend(c.to_lowercase()); } else { s.push(c); } at.resize(at.len() + s.len() - from, (n, cells[i])); }
            n += 1;
            if !self.line(n - 1).is_some_and(|l| l.wraps) { break; }
        }
        (s, at, n)
    }
    /// The cells of some bytes of it
    fn span(&self, at: &[(usize, usize)], from: usize, to: usize) -> Span { let (n, mut x) = at[to - 1]; x += 1; if let Some(l) = self.line(n) { while l.cells.get(x).is_some_and(|c| c.pen.marks & REST != 0) { x += 1; } } (at[from], (n, x)) }
    /// Every place of a text. Capitals do not matter.
    pub fn find(&self, what: &str) -> Vec<Span> {
        let want = what.to_lowercase();
        let (mut l, mut n) = (vec![], self.gone);
        if want.is_empty() { return l; }
        while n < self.gone + self.long() {
            let (s, at, next) = self.whole(n, true);
            for (k, _) in s.match_indices(&want) { l.push(self.span(&at, k, k + want.len())); if l.len() > 5000 { return l; } }
            n = next;
        }
        l
    }
    /// The word around a place, for a double click: cells from and to
    pub fn word(&self, n: usize, x: usize) -> (usize, usize) {
        let Some(l) = self.line(n) else { return (x, x) };
        let kind = |i: usize| l.cells.get(i).map_or(0, |c| { let mut s = String::new(); self.letter(c, &mut s); match s.chars().next().unwrap_or(' ') { _ if c.pen.marks & REST != 0 => 2, c if c.is_whitespace() => 0, c if c.is_alphanumeric() || "_-./\\~:@%+#?&=$".contains(c) => 2, _ => 1 } });
        let k = kind(x);
        let (mut a, mut b) = (x, x + 1);
        while a > 0 && kind(a - 1) == k { a -= 1; }
        while b < l.cells.len() && kind(b) == k { b += 1; }
        (a, b)
    }
    /// An address at a place, with its cells: one that the program has marked, or one that can be read there
    pub fn address(&self, n: usize, x: usize) -> Option<(String, Span)> {
        let l = self.line(n)?;
        let link = l.cells.get(x)?.pen.link;
        if let Some(s) = self.link(link) { let same = |i: &usize| l.cells.get(*i).is_some_and(|c| c.pen.link == link); let a = (0..=x).rev().take_while(same).last().unwrap_or(x); let b = (x..l.cells.len()).take_while(same).last().unwrap_or(x) + 1; return web(s).then(|| (s.to_string(), ((n, a), (n, b)))); }
        let first = (self.gone.max(n.saturating_sub(100))..n).rev().take_while(|k| self.line(*k).is_some_and(|l| l.wraps)).last().unwrap_or(n);
        let (s, at, _) = self.whole(first, false);
        for start in ["https://", "http://"].iter().flat_map(|p| s.match_indices(p).map(|m| m.0)) {
            // A frame around it is not a part of it
            let mut e = s[start..].find(|c: char| c.is_whitespace() || c.is_control() || "\"'<>`|{}".contains(c) || ('\u{2500}'..='\u{259F}').contains(&c)).map_or(s.len(), |k| start + k);
            while s[start..e].ends_with(['.', ',', ';', ':', '!', '?']) || [('(', ')'), ('[', ']')].iter().any(|(a, b)| s[start..e].ends_with(*b) && s[start..e].matches(*b).count() > s[start..e].matches(*a).count()) { e -= 1; }
            let span = self.span(&at, start, e);
            if e > start + 8 && span.0 <= (n, x) && (n, x) < span.1 { return Some((s[start..e].to_string(), span)); }
        }
        None
    }
}
/// Only pages. Anything else that a program calls a link could start something.
fn web(s: &str) -> bool { (s.starts_with("https://") || s.starts_with("http://")) && !s.contains(|c: char| c.is_control() || c.is_whitespace() || c == '"') }
/// A folder that output may name: on a drive of this PC, because looking at one on a server signs the user in there, and without signs that mean something in a command line
fn near(p: &str) -> bool { p.len() < 1000 && matches!(p.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic()) && !p.contains(|c: char| c.is_control() || "\"<>|?*".contains(c)) }
/// A folder in the way of an address: "C:/a%20b", or "/c/a b" in Git Bash. `None`: it is not one of this PC, as in WSL.
fn place(s: &str) -> Option<String> {
    let mut b = vec![];
    for (n, p) in s.split('%').enumerate() { match p.get(..2).filter(|_| n > 0).and_then(|h| u8::from_str_radix(h, 16).ok()) { Some(c) => { b.push(c); b.extend(p[2..].bytes()); } None => { if n > 0 { b.push(b'%'); } b.extend(p.bytes()); } } }
    let s = String::from_utf8(b).ok()?.replace('/', "\\");
    match s.as_bytes() { [d, b':', ..] if d.is_ascii_alphabetic() => Some(s), [d, b'\\', ..] if d.is_ascii_alphabetic() => Some(format!("{}:{}", *d as char, &s[1..])), _ => None }
}
/// "#rrggbb" or "rgb:rr/gg/bb", also with four digits each
fn colour(s: &str) -> Option<u32> {
    if let Some(h) = s.strip_prefix('#').filter(|h| h.len() == 6) { return u32::from_str_radix(h, 16).ok(); }
    let l: Vec<u32> = s.strip_prefix("rgb:")?.split('/').map(|p| u32::from_str_radix(p.get(..2).unwrap_or(p), 16).ok()).collect::<Option<_>>()?;
    match l[..] { [r, g, b] => Some(r << 16 | g << 8 | b), _ => None }
}
trait MapRgb { fn map_rgb(self) -> (Option<u32>, usize); }
impl MapRgb for (Option<(u32, u32, u32)>, usize) { fn map_rgb(self) -> (Option<u32>, usize) { (self.0.map(|(r, g, b)| rgb((r & 255) << 16 | (g & 255) << 8 | b & 255)), self.1) } }
