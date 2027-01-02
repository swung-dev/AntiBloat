//! Text document: selections, editing commands, undo. No window involved, so it can be tested alone.
use super::{code::LANGS, file::{Enc, Eol}, text::Text};
use std::{collections::VecDeque, ops::Range};

/// Caret and anchor. `goal`: wanted x for up and down.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sel { pub from: usize, pub at: usize, pub goal: Option<f32> }
impl Sel {
    pub fn new(from: usize, at: usize) -> Sel { Sel { from, at, goal: None } }
    pub fn a(&self) -> usize { self.from.min(self.at) }
    pub fn b(&self) -> usize { self.from.max(self.at) }
    pub fn r(&self) -> Range<usize> { self.a()..self.b() }
    pub fn any(&self) -> bool { self.from != self.at }
}
struct Edit { at: usize, gone: String, new: String }
struct Step { id: u64, edits: Vec<Edit>, before: Vec<Sel>, after: Vec<Sel>, doing: u8 }
impl Step { fn heavy(&self) -> usize { size_of::<Step>() + self.edits.iter().map(|e| size_of::<Edit>() + e.gone.len() + e.new.len()).sum::<usize>() + (self.before.len() + self.after.len()) * size_of::<Sel>() } }
/// Steps to take back need no more memory than this. The last one is always kept.
const MEMORY: usize = 48 << 20;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Indent { pub tabs: bool, pub size: usize }
/// Replacement text, and where caret and anchor end up in it
struct Put { r: Range<usize>, new: String, at: usize, from: usize }

/// Typing steps that merge into one undo step
const TYPING: u8 = 1;
const BACK: u8 = 2;
const AHEAD: u8 = 3;

pub struct Doc {
    pub text: Text, pub sels: Vec<Sel>, /** The one the view follows */ pub main: usize,
    past: VecDeque<Step>, future: Vec<Step>, /** Memory of both */ heavy: usize, /** Revision, returns to the old value on undo */ base: u64, saved: u64, count: u64, doing: u8,
    /** Increases with every change */ pub version: u64, /** First changed offset since the last query */ pub touched: Option<usize>,
    pub enc: Enc, pub eol: Eol, pub indent: Indent, pub lang: usize,
}
impl Default for Doc { fn default() -> Doc { Doc::new(Text::default(), 0) } }

fn close_of(c: char) -> Option<char> { Some(match c { '(' => ')', '[' => ']', '{' => '}', '"' => '"', '\'' => '\'', '`' => '`', _ => return None }) }
/// Maps a position through the edits. `right`: stick behind an insertion at the same place.
fn through(l: &[(Range<usize>, String)], p: usize, right: bool) -> usize {
    let mut shift = 0isize;
    for (r, new) in l {
        if p < r.start || p == r.start && !right { break; }
        if p < r.end { return (r.start as isize + shift) as usize + if right { new.len() } else { 0 }; }
        shift += new.len() as isize - r.len() as isize;
    }
    (p as isize + shift) as usize
}

impl Doc {
    pub fn new(text: Text, lang: usize) -> Doc {
        let mut d = Doc { text, sels: vec![Sel::default()], main: 0, past: VecDeque::new(), future: vec![], heavy: 0, base: 0, saved: 0, count: 0, doing: 0, version: 0, touched: None, enc: Enc::UTF8, eol: Eol::Crlf, indent: Indent { tabs: true, size: 4 }, lang };
        d.indent = d.guess();
        d
    }
    fn name(&self) -> u64 { self.past.back().map_or(self.base, |s| s.id) }
    pub fn dirty(&self) -> bool { self.name() != self.saved }
    /// Revision at the start of saving, for `is_saved`
    pub fn mark(&mut self) -> u64 { self.doing = 0; self.name() }
    pub fn is_saved(&mut self, mark: u64) { self.saved = mark; }
    /// Marks as modified
    pub fn soil(&mut self) { self.saved = u64::MAX; }
    pub fn can(&self, undo: bool) -> bool { if undo { !self.past.is_empty() } else { !self.future.is_empty() } }
    fn code(&self) -> bool { !LANGS[self.lang].prose() }

    /// Detects tabs or the number of spaces
    fn guess(&self) -> Indent {
        let (mut tabs, mut steps, mut last) = (0, [0usize; 9], 0);
        let mut at = 0;
        for _ in 0..2000 {
            if at >= self.text.len() { break; }
            let next = self.text.after_line(at);
            let head = self.text.slice(at..self.text.whole(next.min(at + 200)));
            at = next;
            if head.trim().is_empty() || head.trim_start().starts_with('*') { continue; }
            if head.starts_with('\t') { tabs += 1; last = 0; continue; }
            let n = head.len() - head.trim_start_matches(' ').len();
            if n > last && n - last <= 8 { steps[n - last] += 1; }
            last = n;
        }
        let best = (2..=8).max_by_key(|n| (steps[*n], std::cmp::Reverse(*n))).unwrap_or(4);
        if tabs > steps.iter().sum::<usize>() { Indent { tabs: true, size: 4 } } else if steps[best] > 0 { Indent { tabs: false, size: best } } else { Indent { tabs: !self.code() || matches!(LANGS[self.lang].name, "Go" | "Makefile"), size: 4 } }
    }

    fn change(&mut self, l: &[(Range<usize>, String)]) {
        if let Some(f) = l.first() { self.touched = Some(self.touched.map_or(f.0.start, |t| t.min(f.0.start))); }
        self.text.replace_many(l.iter().map(|x| (x.0.clone(), x.1.as_str())));
        self.version += 1;
    }
    /// Edits sorted by position, not overlapping
    fn edit(&mut self, l: Vec<(Range<usize>, String)>, after: Vec<Sel>, doing: u8) {
        if l.is_empty() { self.set(after); return; }
        let gone: Vec<String> = l.iter().map(|x| self.text.slice(x.0.clone())).collect();
        let before = self.sels.clone();
        self.change(&l);
        self.heavy -= self.future.drain(..).map(|s| s.heavy()).sum::<usize>();
        self.count += 1;
        self.set(after);
        if doing != 0 && doing == self.doing && self.grown(&l, &gone, doing) { return; }
        let edits = l.into_iter().zip(gone).map(|((r, new), gone)| Edit { at: r.start, gone, new }).collect();
        let s = Step { id: self.count, edits, before, after: self.sels.clone(), doing };
        self.heavy += s.heavy();
        self.past.push_back(s);
        while (self.past.len() > 5000 || self.heavy > MEMORY && self.past.len() > 1) && let Some(s) = self.past.pop_front() { self.heavy -= s.heavy(); self.base = s.id; }
        self.doing = doing;
    }
    /// Merge into the previous typing step
    fn grown(&mut self, l: &[(Range<usize>, String)], gone: &[String], doing: u8) -> bool {
        let Some(s) = self.past.back_mut().filter(|s| s.doing == doing && s.edits.len() == l.len()) else { return false };
        // Offsets of the previous step's edits
        let mut shift = 0isize;
        let starts: Vec<usize> = s.edits.iter().map(|e| { let p = (e.at as isize + shift) as usize; shift += e.new.len() as isize - e.gone.len() as isize; p }).collect();
        let fits = s.edits.iter().zip(&starts).zip(l).all(|((e, p), (r, new))| match doing { TYPING => r.is_empty() && r.start == p + e.new.len(), BACK => new.is_empty() && e.new.is_empty() && r.end == *p, _ => new.is_empty() && e.new.is_empty() && r.start == *p });
        if !fits { return false; }
        self.heavy -= s.heavy();
        for ((e, (_, new)), g) in s.edits.iter_mut().zip(l).zip(gone) { match doing { TYPING => e.new.push_str(new), BACK => { e.at -= g.len(); e.gone.insert_str(0, g); } _ => e.gone.push_str(g) } }
        s.after = self.sels.clone();
        s.id = self.count;
        self.heavy += s.heavy();
        true
    }
    pub fn back(&mut self, undo: bool) -> bool {
        self.doing = 0;
        let Some(s) = (if undo { self.past.pop_back() } else { self.future.pop() }) else { return false };
        let mut shift = 0isize;
        let l: Vec<(Range<usize>, String)> = s.edits.iter().map(|e| if undo { let p = (e.at as isize + shift) as usize; shift += e.new.len() as isize - e.gone.len() as isize; (p..p + e.new.len(), e.gone.clone()) } else { (e.at..e.at + e.gone.len(), e.new.clone()) }).collect();
        self.change(&l);
        self.set(if undo { s.before.clone() } else { s.after.clone() });
        if undo { self.future.push(s) } else { self.past.push_back(s) }
        true
    }
    pub fn pause(&mut self) { self.doing = 0; }

    /// Sorts and merges. The last selection is the one the view follows.
    pub fn set(&mut self, mut l: Vec<Sel>) {
        if l.is_empty() { l.push(Sel::default()); }
        let n = self.text.len();
        for s in &mut l { s.at = s.at.min(n); s.from = s.from.min(n); }
        let main = l[l.len() - 1];
        if l.len() > 1 {
            l.sort_by_key(|s| (s.a(), s.b()));
            let mut m: Vec<Sel> = Vec::with_capacity(l.len());
            for s in l {
                match m.last_mut() {
                    Some(p) if s.a() < p.b() || s.a() == p.b() && (!s.any() || !p.any()) => { let (a, b, back) = (p.a(), p.b().max(s.b()), s.any() && s.at < s.from || p.any() && p.at < p.from); *p = if back { Sel { from: b, at: a, goal: p.goal } } else { Sel { from: a, at: b, goal: p.goal } }; }
                    _ => m.push(s),
                }
            }
            l = m;
        }
        self.main = l.iter().position(|s| s.a() <= main.at && main.at <= s.b()).unwrap_or(0);
        self.sels = l;
    }
    pub fn sel(&self) -> Sel { self.sels[self.main.min(self.sels.len() - 1)] }
    pub fn one(&mut self, from: usize, at: usize) { self.set(vec![Sel::new(from, at)]); self.doing = 0; }
    /// `keep`: extend the selection
    pub fn go(&mut self, keep: bool, f: impl Fn(&Doc, &Sel) -> usize) {
        let mut l: Vec<Sel> = self.sels.iter().map(|s| { let at = f(self, s); Sel::new(if keep { s.from } else { at }, at) }).collect();
        let m = l.remove(self.main.min(l.len() - 1));
        l.push(m);
        self.set(l);
        self.doing = 0;
    }
    pub fn all(&mut self) { self.one(0, self.text.len()); }
    /// First non-blank character, then column 0
    pub fn home(&self, at: usize) -> usize {
        let r = self.text.line(self.text.line_of(at));
        let head = self.text.slice(r.start..self.text.whole(r.end.min(r.start + 4000)));
        let first = r.start + head.len() - head.trim_start().len();
        if at == first { r.start } else { first }
    }
    /// Selected line ranges, merged
    fn rows(&self) -> Vec<Range<usize>> {
        let mut l: Vec<Range<usize>> = vec![];
        for s in &self.sels {
            let (a, mut b) = (self.text.line_of(s.a()), self.text.line_of(s.b()));
            // A selection ending at column 0 doesn't include that line
            if s.any() && b > a && self.text.start(b) == s.b() { b -= 1; }
            match l.last_mut() { Some(p) if a <= p.end => p.end = p.end.max(b + 1), _ => l.push(a..b + 1) }
        }
        l
    }
    pub fn mark_lines(&mut self) { let l = self.rows().into_iter().map(|r| Sel::new(self.text.start(r.start), self.text.start(r.end))).collect(); self.set(l); self.doing = 0; }
    pub fn marked(&self) -> usize { self.sels.iter().map(|s| s.r().len()).sum() }
    /// Ctrl + D: select the word, then the next match
    pub fn next_same(&mut self) -> bool {
        let s = self.sel();
        if !s.any() { let w = self.text.word_at(s.at); if w.is_empty() { return false; } let mut l = self.sels.clone(); l.retain(|x| *x != s); l.push(Sel::new(w.start, w.end)); self.set(l); return true; }
        let what = self.text.slice(s.r());
        if what.contains('\n') { return false; }
        let last = self.sels.iter().map(|x| x.b()).max().unwrap_or(0);
        let Some(p) = self.find_same(&what, last).or_else(|| self.find_same(&what, 0)).filter(|p| self.sels.iter().all(|s| s.a() != *p)) else { return false };
        let mut l = self.sels.clone();
        l.push(Sel::new(p, p + what.len()));
        self.set(l);
        self.doing = 0;
        true
    }
    /// Whole lines from here on, about a megabyte
    fn part(&self, at: usize) -> usize { let mut end = at; for _ in 0..500 { end = self.text.after_line(end); if end >= self.text.len() || end - at > 1 << 20 { break; } } end }
    fn find_same(&self, what: &str, from: usize) -> Option<usize> {
        let mut at = from;
        while at < self.text.len() {
            let end = self.part(at);
            if let Some(n) = self.text.slice(at..end).find(what) { return Some(at + n); }
            at = end;
        }
        None
    }
    pub fn all_same(&mut self) {
        if !self.sel().any() && !self.next_same() { return; }
        let what = self.text.slice(self.sel().r());
        if what.is_empty() || what.contains('\n') { return; }
        let (mut l, mut at) = (vec![], 0);
        while at < self.text.len() && l.len() < 100_000 { let end = self.part(at); l.extend(self.text.slice(at..end).match_indices(&what).map(|m| Sel::new(at + m.0, at + m.0 + what.len()))); at = end; }
        l.truncate(100_000);
        self.set(l);
    }

    /// Converts line breaks to the document's
    fn fit(&self, s: &str) -> String { if s.contains(['\r', '\n']) { let s = s.replace("\r\n", "\n").replace('\r', "\n"); if self.eol == Eol::Crlf { s.replace('\n', "\r\n") } else { s } } else { s.into() } }
    fn put(&mut self, l: Vec<Put>, doing: u8) {
        let mut shift = 0isize;
        let mut after: Vec<Sel> = l.iter().map(|p| { let a = (p.r.start as isize + shift) as usize; shift += p.new.len() as isize - p.r.len() as isize; Sel::new(a + p.from, a + p.at) }).collect();
        let m = after.remove(self.main.min(after.len() - 1));
        after.push(m);
        self.edit(l.into_iter().filter(|p| !p.r.is_empty() || !p.new.is_empty()).map(|p| (p.r, p.new)).collect(), after, doing);
    }
    pub fn insert(&mut self, s: &str) {
        let s = self.fit(s);
        // One line per caret
        let lines: Vec<&str> = s.lines().collect();
        let each = self.sels.len() > 1 && lines.len() == self.sels.len();
        let l = self.sels.iter().enumerate().map(|(n, x)| { let new = if each { lines[n].to_string() } else { s.clone() }; Put { r: x.r(), at: new.len(), from: new.len(), new } }).collect();
        self.put(l, 0);
    }
    /// Typed character, with auto-closing brackets and quotes in code
    pub fn typed(&mut self, c: char) {
        if c.is_whitespace() { self.doing = 0; }
        let code = self.code();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let quote = matches!(c, '"' | '\'' | '`');
        let mut pairs = false;
        let l: Vec<Put> = self.sels.iter().map(|s| {
            let (next, before) = (self.text.char(s.b()), self.text.char_before(s.a()));
            let one = |r: Range<usize>, new: String, at: usize| Put { r, new, at, from: at };
            if code && !s.any() && next == Some(c) && matches!(c, ')' | ']' | '}' | '"' | '\'' | '`') { pairs = true; return one(s.b()..s.b() + 1, c.to_string(), 1); }
            if code && let Some(e) = close_of(c) {
                if s.any() { pairs = true; let t = self.text.slice(s.r()); let n = t.len(); let (from, at) = if s.at >= s.from { (1, n + 1) } else { (n + 1, 1) }; return Put { r: s.r(), new: format!("{c}{t}{e}"), at, from }; }
                let free = next.is_none_or(|n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ';' | ':' | '>'));
                // Not after a letter (don't) and not for Rust lifetimes
                if free && !(quote && (word(before) || before == Some(c))) && !(c == '\'' && LANGS[self.lang].name == "Rust") { pairs = true; return one(s.r(), format!("{c}{e}"), 1); }
            }
            one(s.r(), c.to_string(), c.len_utf8())
        }).collect();
        let marked = self.sels.iter().any(|s| s.any());
        self.put(l, if pairs || marked { 0 } else { TYPING });
        if marked && !pairs { self.doing = TYPING; if let Some(s) = self.past.back_mut() { s.doing = TYPING; } }
    }
    /// Enter with auto indent
    pub fn enter(&mut self) {
        self.doing = 0;
        let (eol, step, code) = (self.eol.text(), self.step(), self.code());
        let l = self.sels.iter().map(|s| {
            let start = self.text.start(self.text.line_of(s.a()));
            let head = self.text.slice(start..self.text.whole(s.a().min(start + 4000)));
            let lead: String = head.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
            let (last, next) = (head.trim_end().chars().next_back(), self.text.char(s.b()));
            let opens = code && (matches!(last, Some('{' | '(' | '[')) || last == Some(':') && LANGS[self.lang].colon());
            let shuts = opens && last.and_then(close_of) == next && next.is_some();
            let mut new = format!("{eol}{lead}{}", if opens { &step } else { "" });
            let at = new.len();
            if shuts { new.push_str(eol); new.push_str(&lead); }
            Put { r: s.r(), new, at, from: at }
        }).collect();
        self.put(l, 0);
        self.doing = 0;
    }
    pub fn erase(&mut self, back: bool, word: bool) {
        let marked = self.sels.iter().any(|s| s.any());
        let code = self.code();
        let l = self.sels.iter().map(|s| {
            let t = &self.text;
            let r = if marked { s.r() } else if !back { s.at..if word { t.word_after(s.at) } else { t.next(s.at) } } else if word { t.word_before(s.at)..s.at } else {
                let (a, b) = (t.char_before(s.at), t.char(s.at));
                if code && a.is_some_and(|a| close_of(a) == b) && b.is_some() { t.before(s.at)..t.next(s.at) } else if a == Some(' ') && !self.indent.tabs {
                    // Backspace in the indentation removes one level
                    let start = t.start(t.line_of(s.at));
                    let head = t.slice(start..s.at.min(start + 1000));
                    let n = if head.bytes().all(|c| c == b' ') && start + head.len() == s.at { (head.len() - 1) % self.indent.size + 1 } else { 1 };
                    s.at - n..s.at
                } else { t.before(s.at)..s.at }
            };
            Put { r, new: String::new(), at: 0, from: 0 }
        }).collect::<Vec<Put>>();
        // Two carets may touch the same character
        let mut end = 0;
        let l = l.into_iter().map(|mut p| { p.r.start = p.r.start.max(end); p.r.end = p.r.end.max(p.r.start); end = p.r.end; p }).collect();
        self.put(l, if marked || word { 0 } else if back { BACK } else { AHEAD });
    }
    fn step(&self) -> String { if self.indent.tabs { "\t".into() } else { " ".repeat(self.indent.size) } }
    /// Indent or outdent selected lines, otherwise insert a tab
    pub fn tab(&mut self, out: bool) {
        self.doing = 0;
        let many = self.sels.iter().any(|s| s.any() && self.text.line_of(s.a()) != self.text.line_of(s.b()));
        if !many && !out {
            let l = self.sels.iter().map(|s| {
                let start = self.text.start(self.text.line_of(s.a()));
                let new = if self.indent.tabs { "\t".into() } else { let col = self.text.slice(start..s.a()).chars().fold(0, |n, c| if c == '\t' { (n / self.indent.size + 1) * self.indent.size } else { n + 1 }); " ".repeat(self.indent.size - col % self.indent.size) };
                Put { r: s.r(), at: new.len(), from: new.len(), new }
            }).collect();
            return self.put(l, 0);
        }
        let step = self.step();
        self.each_line(|d, r| {
            let head = d.text.slice(r.start..d.text.whole(r.end.min(r.start + 64)));
            if out { let n = if head.starts_with('\t') { 1 } else { head.bytes().take(d.indent.size).take_while(|c| *c == b' ').count() }; (n > 0).then(|| (r.start..r.start + n, String::new())) } else { (!r.is_empty()).then(|| (r.start..r.start, step.clone())) }
        });
    }
    /// Applies the same edit to every selected line
    fn each_line(&mut self, f: impl Fn(&Doc, Range<usize>) -> Option<(Range<usize>, String)>) {
        let mut l = vec![];
        for r in self.rows() { let mut at = self.text.start(r.start); for _ in r { l.extend(f(self, self.text.body(at))); at = self.text.after_line(at); } }
        let mut sels: Vec<Sel> = self.sels.iter().map(|s| { let whole = s.any() && self.text.start(self.text.line_of(s.a())) == s.a(); let f = |p: usize| through(&l, p, !(whole && p == s.a())); Sel::new(f(s.from), f(s.at)) }).collect();
        let m = sels.remove(self.main.min(sels.len() - 1));
        sels.push(m);
        self.edit(l, sels, 0);
    }
    /// Toggles line comments
    pub fn comment(&mut self) {
        let Some((a, b)) = LANGS[self.lang].off() else { return };
        let lines: Vec<(usize, String)> = self.rows().into_iter().flatten().map(|n| { let r = self.text.line(n); (r.start, self.text.slice(r)) }).filter(|l| !l.1.trim().is_empty()).collect();
        if lines.is_empty() { return; }
        let all = lines.iter().all(|l| l.1.trim_start().starts_with(a) && l.1.trim_end().ends_with(b));
        // At the smallest indentation of the block
        let col = lines.iter().map(|l| l.1.len() - l.1.trim_start().len()).min().unwrap_or(0);
        let mut l = vec![];
        for (at, s) in lines {
            if all {
                let i = s.len() - s.trim_start().len();
                let n = a.len() + s[i + a.len()..].starts_with(' ') as usize;
                l.push((at + i..at + i + n, String::new()));
                if !b.is_empty() { let e = s.trim_end().len(); let k = e - b.len() - s[..e - b.len()].ends_with(' ') as usize; l.push((at + k.max(i + n)..at + e, String::new())); }
            } else {
                let col = if s.is_char_boundary(col) { col } else { 0 };
                l.push((at + col..at + col, format!("{a} ")));
                if !b.is_empty() { l.push((at + s.len()..at + s.len(), format!(" {b}"))); }
            }
        }
        let sels = self.sels.iter().map(|s| Sel::new(through(&l, s.from, true), through(&l, s.at, true))).collect();
        self.edit(l, sels, 0);
        self.doing = 0;
    }
    /// Moves the selected lines up or down
    pub fn shift(&mut self, down: bool) {
        let rows = self.rows();
        let last = self.text.lines() - 1;
        if rows.iter().any(|r| if down { r.end > last } else { r.start == 0 }) { return; }
        let (mut l, mut by): (Vec<(Range<usize>, String)>, Vec<(Range<usize>, isize)>) = (vec![], vec![]);
        for r in &rows {
            let (a, b) = (self.text.start(r.start), self.text.line(r.end - 1).end);
            let o = if down { self.text.line(r.end) } else { self.text.line(r.start - 1) };
            let (mine, other) = (self.text.slice(a..b), self.text.slice(o.clone()));
            let gap = if down { self.text.slice(b..o.start) } else { self.text.slice(o.end..a) };
            if down { l.push((a..o.end, format!("{other}{gap}{mine}"))); by.push((a..b, (other.len() + gap.len()) as isize)); } else { l.push((o.start..b, format!("{mine}{gap}{other}"))); by.push((a..b, -((other.len() + gap.len()) as isize))); }
        }
        // Blocks that would collide stay
        if l.windows(2).any(|w| w[1].0.start < w[0].0.end) { return; }
        let to = |p: usize| by.iter().find(|x| x.0.start <= p && p <= x.0.end).map_or(p, |x| (p as isize + x.1) as usize);
        let end = self.text.len();
        let sels = self.sels.iter().map(|s| Sel::new(to(s.from), to(s.at.min(end)))).collect();
        self.edit(l, sels, 0);
        self.doing = 0;
    }
    /// Duplicates the lines, or the selection
    pub fn double(&mut self) {
        let mut l: Vec<(Range<usize>, String)> = vec![];
        for s in &self.sels {
            if s.any() { l.push((s.b()..s.b(), self.text.slice(s.r()))); continue; }
            let r = self.text.line(self.text.line_of(s.at));
            if l.last().is_none_or(|p| p.0.start != r.start) { l.push((r.start..r.start, format!("{}{}", self.text.slice(r), self.eol.text()))); }
        }
        l.sort_by_key(|x| x.0.start);
        let sels = self.sels.iter().map(|s| if s.any() { let (a, n) = (through(&l, s.b(), false), s.r().len()); Sel::new(a, a + n) } else { let p = through(&l, s.at, true); Sel::new(p, p) }).collect();
        self.edit(l, sels, 0);
        self.doing = 0;
    }
    pub fn delete_lines(&mut self) {
        let l: Vec<(Range<usize>, String)> = self.rows().into_iter().map(|r| {
            let (mut a, b) = (self.text.start(r.start), self.text.start(r.end));
            // The last line has no break of its own
            if r.end >= self.text.lines() && r.start > 0 { a = self.text.line(r.start - 1).end; }
            (a..b, String::new())
        }).collect();
        let sels = l.iter().map(|x| { let p = through(&l, x.0.start, false); Sel::new(p, p) }).collect();
        self.edit(l, sels, 0);
        self.doing = 0;
    }
    pub fn join(&mut self) {
        let mut l = vec![];
        for r in self.rows() {
            for n in r.start..if r.len() > 1 { r.end - 1 } else { r.end } {
                if n + 1 >= self.text.lines() { break; }
                let (a, b) = (self.text.line(n), self.text.line(n + 1));
                let (x, y) = (self.text.slice(a.clone()), self.text.slice(b.clone()));
                let (from, to) = (a.start + x.trim_end().len(), b.start + y.len() - y.trim_start().len());
                l.push((from.max(l.last().map_or(0, |p: &(Range<usize>, String)| p.0.end))..to, if y.trim().is_empty() || x.trim().is_empty() { String::new() } else { " ".into() }));
            }
        }
        let sels = self.sels.iter().map(|s| Sel::new(through(&l, s.from, false), through(&l, s.at, false))).collect();
        self.edit(l, sels, 0);
    }
    pub fn recase(&mut self, big: bool) {
        let l = self.sels.iter().map(|s| { let r = if s.any() { s.r() } else { self.text.word_at(s.at) }; let t = self.text.slice(r.clone()); let new = if big { t.to_uppercase() } else { t.to_lowercase() }; Put { r, at: new.len(), from: 0, new } }).collect::<Vec<Put>>();
        if l.windows(2).all(|w| w[0].r.end <= w[1].r.start) { self.put(l, 0); }
    }
    /// Clipboard text with CRLF. Without a selection: the whole line.
    pub fn copied(&self) -> String {
        let s = if self.marked() > 0 { self.sels.iter().filter(|s| s.any()).map(|s| self.text.slice(s.r())).collect::<Vec<_>>().join("\r\n") } else { self.rows().into_iter().map(|r| { let s = self.text.slice(self.text.start(r.start)..self.text.start(r.end)); if s.ends_with('\n') { s } else { s + "\r\n" } }).collect() };
        if self.eol == Eol::Crlf { s } else { s.replace("\r\n", "\n").replace('\n', "\r\n") }
    }
    pub fn cut(&mut self) { if self.marked() > 0 { self.doing = 0; self.erase(true, false) } else { self.delete_lines() } }
    pub fn replace(&mut self, l: Vec<(Range<usize>, String)>) {
        let l: Vec<(Range<usize>, String)> = l.into_iter().map(|(r, s)| (r, self.fit(&s))).collect();
        let s = self.sel();
        let one = if let [x] = &l[..] { Sel::new(x.0.start + x.1.len(), x.0.start + x.1.len()) } else { let p = through(&l, s.at, true); Sel::new(p, p) };
        self.edit(l, vec![one], 0);
        self.doing = 0;
    }
    /// The file as somebody else has written it. Only what is different becomes a step, so a log that grows takes no memory for it.
    pub fn renew(&mut self, text: &Text) {
        let (a, z) = self.text.shared(text);
        let (r, new) = (a..self.text.len() - z, text.slice(a..text.len() - z));
        if !r.is_empty() || !new.is_empty() {
            let l = vec![(r, new)];
            let at = through(&l, self.sel().at, false);
            self.edit(l, vec![Sel::new(at, at)], 0);
        }
        self.doing = 0;
        self.saved = self.name();
    }
    pub fn turn(&mut self, eol: Eol) {
        if eol == self.eol { return; }
        let line = self.text.line_of(self.sel().at);
        self.text = super::file::turned(&self.text, eol);
        self.eol = eol;
        // Older undo steps contain the old line breaks
        self.past.clear(); self.future.clear(); self.heavy = 0;
        self.count += 1; self.base = self.count; self.version += 1; self.touched = Some(0);
        let at = self.text.start(line);
        self.one(at, at);
    }
}

#[cfg(test)]
mod tests {
    use super::{*, super::code};
    fn doc(lang: &str, s: &str) -> Doc { let mut d = Doc::new(Text::from(s), code::by_name(lang).unwrap()); d.eol = Eol::Lf; d }
    fn all(d: &Doc) -> String { d.text.slice(0..d.text.len()) }
    fn write(d: &mut Doc, s: &str) { for c in s.chars() { if c == '\n' { d.enter() } else { d.typed(c) } } }
    #[test]
    fn typing_and_the_way_back() {
        let mut d = doc("Plain text", "");
        write(&mut d, "one two");
        assert!(all(&d) == "one two" && d.dirty());
        d.back(true); assert_eq!(all(&d), "one");
        d.back(true); assert!(all(&d).is_empty() && !d.dirty() && !d.back(true));
        d.back(false); d.back(false); assert_eq!(all(&d), "one two");
        let m = d.mark(); d.is_saved(m); assert!(!d.dirty());
        write(&mut d, "x"); assert!(d.dirty());
        d.back(true); assert!(!d.dirty() && all(&d) == "one two");
        for _ in 0..3 { d.erase(true, false); }
        assert_eq!(all(&d), "one ");
        d.back(true); assert_eq!(all(&d), "one two");
        d.erase(true, true); assert_eq!(all(&d), "one ");
        d.one(0, 3); write(&mut d, "new"); assert_eq!(all(&d), "new ");
        d.back(true); assert_eq!((all(&d).as_str(), d.sel().r()), ("one ", 0..3));
    }
    #[test]
    fn many_carets() {
        let mut d = doc("Rust", "let a = 1;\nlet ab = a;\nlet c = a;\n");
        d.one(4, 4);
        assert!(d.next_same() && d.sel().r() == (4..5));
        d.all_same();
        assert_eq!(d.sels.len(), 4);
        d.one(0, 3);
        d.next_same(); d.next_same();
        assert!(!d.next_same() && d.sels.len() == 3);
        write(&mut d, "var");
        assert_eq!(all(&d), "var a = 1;\nvar ab = a;\nvar c = a;\n");
        d.erase(true, false);
        d.insert("1\n2\n3");
        assert_eq!(all(&d), "va1 a = 1;\nva2 ab = a;\nva3 c = a;\n");
        while d.back(true) {}
        assert!(all(&d).starts_with("let a") && !d.dirty());
        while d.back(false) {}
        assert!(all(&d).starts_with("va1 a"));
        d.set(vec![Sel::new(0, 3), Sel::new(2, 5), Sel::new(7, 7), Sel::new(7, 7)]);
        assert_eq!(d.sels.len(), 2);
    }
    #[test]
    fn brackets_and_new_lines() {
        let mut d = doc("Rust", "");
        write(&mut d, "fn a() {\nx(\"b");
        assert_eq!(all(&d), "fn a() {\n    x(\"b\")\n}");
        write(&mut d, "\");");
        assert_eq!(all(&d), "fn a() {\n    x(\"b\");\n}");
        d.one(0, 2); write(&mut d, "("); assert!(all(&d).starts_with("(fn) a") && d.sel().r() == (1..3));
        let mut d = doc("Python", ""); write(&mut d, "if x:\ny\nz"); assert_eq!(all(&d), "if x:\n    y\n    z");
        d.one(d.text.len() - 1, d.text.len() - 1); d.erase(true, false); assert_eq!(all(&d), "if x:\n    y\nz");
        let mut d = doc("Plain text", ""); write(&mut d, "(it's \"a\""); assert_eq!(all(&d), "(it's \"a\"");
        let mut d = doc("Rust", "()"); d.one(1, 1); d.erase(true, false); assert_eq!(all(&d), "");
    }
    #[test]
    fn whole_lines() {
        let mut d = doc("Rust", "a\n  b\n\nc");
        d.all(); d.tab(false); assert_eq!(all(&d), "  a\n    b\n\n  c");
        d.tab(true); assert_eq!(all(&d), "a\n  b\n\nc");
        d.comment(); assert_eq!(all(&d), "// a\n//   b\n\n// c");
        d.comment(); assert_eq!(all(&d), "a\n  b\n\nc");
        d.one(0, 0); d.shift(true); assert_eq!((all(&d).as_str(), d.sel().at), ("  b\na\n\nc", 4));
        d.shift(false); assert_eq!(all(&d), "a\n  b\n\nc");
        d.shift(false); assert_eq!(all(&d), "a\n  b\n\nc");
        d.one(1, 1); d.double(); assert_eq!((all(&d).as_str(), d.sel().at), ("a\na\n  b\n\nc", 3));
        d.delete_lines(); assert_eq!(all(&d), "a\n  b\n\nc");
        d.one(8, 8); d.delete_lines(); assert_eq!(all(&d), "a\n  b\n");
        d.one(0, 0); d.join(); assert_eq!(all(&d), "a b\n");
        d.one(0, 0); d.recase(true); assert_eq!(all(&d), "A b\n");
        assert_eq!(d.copied(), "A");
        d.one(0, 0); assert_eq!(d.copied(), "A b\r\n");
        let mut d = doc("HTML", "<p>\n"); d.comment(); assert_eq!(all(&d), "<!-- <p> -->\n"); d.comment(); assert_eq!(all(&d), "<p>\n");
    }
    #[test]
    fn keeps_line_ends() {
        let mut d = Doc::new(Text::from("a\r\nb"), 0);
        d.one(4, 4); d.insert("\nc\r\nd"); assert_eq!(all(&d), "a\r\nb\r\nc\r\nd");
        d.one(3, 3); d.erase(true, false); assert_eq!(all(&d), "ab\r\nc\r\nd");
        d.turn(Eol::Lf); assert!(all(&d) == "ab\nc\nd" && d.dirty());
    }
    #[test]
    fn the_way_back_has_a_limit() {
        let mut d = doc("Plain text", "");
        for n in 0..40 { d.insert(&format!("{n} {}", "x".repeat(4 << 20))); d.all(); }
        assert!(d.heavy <= MEMORY && d.past.len() > 3, "{} in {}", d.heavy, d.past.len());
        while d.back(true) {}
        assert!(d.dirty() && all(&d).len() > 4 << 20, "it does not claim to be the first text");
        while d.back(false) {}
        assert!(all(&d).starts_with("39 "));
        // One step alone may be larger
        d.all(); d.insert(&"y".repeat(60 << 20));
        assert!(d.back(true) && all(&d).starts_with("39 "));
        for _ in 0..3000 { d.typed('a'); d.erase(true, false); }
        while d.back(true) {}
        assert_eq!(d.heavy, d.past.iter().chain(&d.future).map(Step::heavy).sum::<usize>());
    }
    #[test]
    fn a_file_that_grows() {
        let mut d = doc("Plain text", &"a line of a log\n".repeat(100_000));
        d.one(20, 20);
        for n in 0..50 { let t = Text::from(format!("{}{n} more ü\n", all(&d)).as_str()); d.renew(&t); assert!(!d.dirty() && all(&d) == t.slice(0..t.len())); }
        assert!(d.heavy < 100_000 && d.sel().at == 20, "{}", d.heavy);
        d.renew(&Text::from("é")); d.one(2, 2); d.renew(&Text::from("è"));
        assert!(all(&d) == "è" && d.sel().at <= 2 && !d.dirty());
        d.renew(&Text::from("è")); assert!(!d.dirty());
        d.back(true); assert!(all(&d) == "é" && d.dirty());
        d.back(true); assert!(all(&d).ends_with("49 more ü\n"));
        // Every match in one very long line
        let mut d = doc("Plain text", &"ab,".repeat(1 << 20));
        let t = std::time::Instant::now();
        d.one(0, 2); d.all_same();
        assert!(d.sels.len() == 100_000 && t.elapsed().as_secs() < 5);
    }
    #[test]
    fn guesses_the_indent() {
        assert_eq!(doc("Rust", "a\n  b\n    c\n  d\n").indent, Indent { tabs: false, size: 2 });
        assert_eq!(doc("Rust", "a\n\tb\n\t\tc\n").indent, Indent { tabs: true, size: 4 });
        assert_eq!(doc("Rust", "a").indent, Indent { tabs: false, size: 4 });
        assert!(doc("Plain text", "a").indent.tabs);
    }
    /// Random keys; undo returns to the start, redo to the end
    #[test]
    fn there_and_back() {
        let mut r = crate::monkey::Dice(4711);
        for lang in ["Rust", "Plain text", "HTML", "Python"] {
            let first = "fn a() {\n    let x = \"ü👩‍💻\";\n}\n\n\tone two\nthree";
            let mut d = doc(lang, first);
            for _ in 0..1500 {
                let any = |r: &mut crate::monkey::Dice, d: &Doc| d.text.whole(r.roll(d.text.len() + 1));
                match r.roll(22) {
                    0 | 1 => { let (a, b) = (any(&mut r, &d), any(&mut r, &d)); d.set(if r.roll(3) == 0 { vec![Sel::new(a, b)] } else { vec![Sel::new(a, a), Sel::new(b, b)] }); }
                    2..=6 => { let c = r.one(&['a', '(', '"', '}', ' ', 'ü', '👍', '\'']); d.typed(c); }
                    7 => d.enter(), 8 | 9 => { let w = r.roll(2) == 0; d.erase(true, w) } 10 => { let w = r.roll(2) == 0; d.erase(false, w) } 11 => d.tab(r.roll(2) == 0), 12 => d.comment(), 13 => d.shift(r.roll(2) == 0), 14 => d.double(),
                    15 => d.delete_lines(), 16 => d.join(), 17 => { d.next_same(); } 18 => d.insert("x\ny"), 19 => { d.back(true); } 20 => { d.back(false); } _ => d.recase(r.roll(2) == 0),
                }
                if d.text.len() > 4000 { d.all(); d.erase(true, false); d.insert(first); }
                let s = all(&d);
                assert!(d.sels.iter().all(|x| s.is_char_boundary(x.at) && s.is_char_boundary(x.from)));
            }
            while d.back(false) {}
            let last = all(&d);
            while d.back(true) {}
            assert_eq!(all(&d), first);
            while d.back(false) {}
            assert_eq!(all(&d), last);
        }
    }
}
