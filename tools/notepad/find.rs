//! Search and a small regex engine: classes, groups, alternation, greedy and lazy repeats, ^ $ \b. Line by line unless the pattern contains \n.
use super::text::Text;
use std::{cell::{Cell, RefCell}, ops::Range};

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Query { pub what: String, pub case: bool, pub whole: bool, pub pattern: bool }

/// Match with its groups
pub type Hit = (Range<usize>, Vec<Option<Range<usize>>>);
pub struct Finder { q: Query, needle: Vec<char>, code: Vec<Op>, groups: usize, /** Places in the pattern where it can go on in two ways */ forks: usize, /** The pattern contains \n */ pub lines: bool, /** `false`: nobody waits for the matches any more */ pub on: Box<dyn Fn() -> bool + Send>, /** A line was too much and was left out */ pub tired: Cell<bool>, work: RefCell<Work> }

fn low(c: char) -> char { if c.is_ascii() { c.to_ascii_lowercase() } else { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(x), None) => x, _ => c } } }
fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn edge(s: &str, i: usize) -> bool { s[..i].chars().next_back().is_some_and(word) != s[i..].chars().next().is_some_and(word) }

impl Finder {
    pub fn new(q: &Query) -> Result<Finder, String> {
        let mut f = Finder { needle: q.what.chars().map(|c| if q.case { c } else { low(c) }).collect(), q: q.clone(), code: vec![], groups: 0, forks: 0, lines: q.pattern && q.what.contains("\\n"), on: Box::new(|| true), tired: Cell::new(false), work: RefCell::default() };
        if q.pattern { let mut p = Parser { c: q.what.chars().collect(), i: 0, groups: 1, deep: 0 }; let n = p.either()?; if p.i < p.c.len() { return Err("There is a ) too many".into()); } f.groups = p.groups; f.code.push(Op::Save(0)); emit(&n, &mut f.code, &mut f.forks)?; f.code.extend([Op::Save(1), Op::Done]); }
        Ok(f)
    }
    /// First match in `s` from `from`. For a regex `s` is one line.
    pub fn first(&self, s: &str, from: usize) -> Option<Hit> {
        if self.q.what.is_empty() { return None; }
        if self.q.pattern {
            let mut w = self.work.borrow_mut();
            w.begin(self.forks, s.len());
            let mut at = from;
            loop {
                // Straight to the first letter, if it is always the same
                if let Some(Op::Char(c)) = self.code.get(1) && *c != '\n' { at += self.next(&s[at..], if self.q.case { *c } else { low(*c) })?; }
                if let Some(h) = self.run(s, at, &mut w) { if !self.q.whole || edge(s, h.0.start) && edge(s, h.0.end) { return Some(h); } w.clear(); }
                if w.over { return None; }
                at += s[at..].chars().next()?.len_utf8();
            }
        }
        let a = *self.needle.first()?;
        let mut at = from;
        loop {
            at += self.next(&s[at..], a)?;
            let mut c = s[at..].chars();
            let mut end = at;
            if self.needle.iter().all(|n| c.next().is_some_and(|x| { end += x.len_utf8(); *n == if self.q.case { x } else { low(x) } })) && (!self.q.whole || edge(s, at) && edge(s, end)) { return Some((at..end, vec![])); }
            at += s[at..].chars().next()?.len_utf8();
        }
    }
    /// Where this letter comes next. `c` is small when capitals are the same.
    fn next(&self, s: &str, c: char) -> Option<usize> { if self.q.case || !c.is_alphabetic() { s.find(c) } else if c.is_ascii() { s.as_bytes().iter().position(|b| b.to_ascii_lowercase() == c as u8) } else { s.find(|x| low(x) == c) } }
    pub fn each(&self, s: &str, mut hear: impl FnMut(Hit) -> bool) -> bool {
        let apart = self.q.pattern && !self.lines;
        let (mut base, mut n) = (0, 0);
        while base < s.len() {
            let l = if apart { s[base..].split_inclusive('\n').next().unwrap_or("") } else { s };
            n += 1;
            if n % 1024 == 0 && !(self.on)() { return false; }
            let body = if apart { l.strip_suffix('\n').map_or(l, |x| x.strip_suffix('\r').unwrap_or(x)) } else { l };
            let mut at = 0;
            while let Some((r, g)) = self.first(body, at) {
                // Step over an empty match
                at = if r.is_empty() { match body[r.end..].chars().next() { Some(c) => r.end + c.len_utf8(), None => body.len() + 1 } } else { r.end };
                let on = |r: Range<usize>| r.start + base..r.end + base;
                if !r.is_empty() && !hear((on(r), g.into_iter().map(|g| g.map(on)).collect())) { return false; }
                if at > body.len() { break; }
            }
            base += l.len();
        }
        true
    }
    /// `hear` also gets the surrounding text and can stop the search
    pub fn all(&self, t: &Text, mut hear: impl FnMut(&str, usize, Hit) -> bool) {
        // Multi-line patterns can't be chunked
        if self.lines { let b = t.slice(0..t.len()); self.each(&b, |(r, g)| hear(&b, 0, (r, g))); return; }
        // Chunks end at line breaks. `cut`: behind the last one
        let (mut b, mut base, mut cut) = (String::new(), 0, 0);
        let mut pieces = t.pieces().peekable();
        while let Some(p) = pieces.next() {
            if let Some(n) = p.rfind('\n') { cut = b.len() + n + 1; }
            b.push_str(p);
            let end = if pieces.peek().is_none() { b.len() } else if b.len() < 1 << 20 || cut == 0 { continue } else { cut };
            if !(self.on)() || !self.each(&b[..end], |(r, g)| hear(&b, base, (r, g))) { return; }
            base += end;
            b.drain(..end);
            cut = 0;
        }
    }
    /// Expands $1 and \n in the replacement
    pub fn fill(&self, s: &str, hit: &Hit, with: &str) -> String {
        if !self.q.pattern { return with.into(); }
        let mut out = String::new();
        let mut c = with.chars().peekable();
        while let Some(x) = c.next() {
            match (x, c.peek().copied()) {
                ('\\', Some(n)) if "nt\\$".contains(n) => { c.next(); out.push(match n { 'n' => '\n', 't' => '\t', n => n }); }
                ('$', Some('$')) => { c.next(); out.push('$'); }
                ('$', Some('&')) => { c.next(); out.push_str(&s[hit.0.clone()]); }
                ('$', Some(n)) if n.is_ascii_digit() => { c.next(); match n as usize - '0' as usize { 0 => out.push_str(&s[hit.0.clone()]), n => if let Some(Some(r)) = hit.1.get(n - 1) { out.push_str(&s[r.clone()]) } } }
                _ => out.push(x),
            }
        }
        out
    }

    fn is(&self, op: &Op, x: char) -> bool {
        match op {
            Op::Char(c) => *c == if self.q.case { x } else { low(x) } || !self.q.case && low(*c) == low(x),
            Op::Any => !(self.lines && matches!(x, '\n' | '\r')),
            Op::Set(set, not) => (set.iter().any(|p| p.has(x)) || !self.q.case && set.iter().any(|p| p.has(low(x)) || x.to_uppercase().next().is_some_and(|u| p.has(u)))) != *not,
            _ => false,
        }
    }
    /// Backtracking matcher that goes no way twice, see `Work`
    fn run(&self, s: &str, from: usize, w: &mut Work) -> Option<Hit> {
        w.caps.clear();
        w.caps.resize(self.groups.max(1) * 2, usize::MAX);
        w.todo.clear();
        w.todo.push(Try::Go(0, from));
        while let Some(t) = w.todo.pop() {
            let (mut pc, mut at) = match t {
                Try::Go(p, a) => (p as usize, a), Try::Undo(n, v) => { w.caps[n as usize] = v; continue; }
                Try::Less(p, from, to) => { let to = to - s[from..to].chars().next_back().map_or(0, char::len_utf8); if to > from { w.todo.push(Try::Less(p, from, to)); } (p as usize, to) }
            };
            loop {
                w.steps = w.steps.wrapping_add(1);
                if w.steps.is_multiple_of(65_536) && !(self.on)() || w.todo.len() > Work::MOST || w.loose && w.steps > 4_000_000 { w.over = true; self.tired.set(true); return None; }
                let next = || s[at..].chars().next();
                match &self.code[pc] {
                    Op::Char('\n') if self.lines => if s[at..].starts_with("\r\n") { at += 2; pc += 1; } else if s[at..].starts_with('\n') { at += 1; pc += 1; } else { break },
                    op @ (Op::Char(_) | Op::Any | Op::Set(..)) => match next() { Some(x) if self.is(op, x) => { at += x.len_utf8(); pc += 1; } _ => break },
                    // As many as there are, then one less each time. Where it was before, the rest has failed.
                    Op::Run(op, k) => {
                        if w.been(*k, at) { break; }
                        let (first, mut p) = (at, at);
                        while let Some(x) = s[p..].chars().next() && self.is(op, x) { p += x.len_utf8(); if w.been(*k, p) { break; } at = p; }
                        w.steps = w.steps.wrapping_add(((at - first) / 8) as u32);
                        pc += 1;
                        if at > first { w.todo.push(Try::Less(pc as u32, first, at)); }
                    }
                    Op::Split(a, b, k) => { if w.been(*k, at) { break; } w.todo.push(Try::Go(*b as u32, at)); pc = *a; }
                    Op::Jump(a) => pc = *a,
                    Op::Save(n) => { w.todo.push(Try::Undo(*n as u32, w.caps[*n])); w.caps[*n] = at; pc += 1; }
                    Op::Begin => if at == 0 || self.lines && s.as_bytes()[at - 1] == b'\n' { pc += 1 } else { break },
                    Op::End => if at == s.len() || self.lines && matches!(next(), Some('\n' | '\r')) { pc += 1 } else { break },
                    Op::Edge(yes) => if edge(s, at) == *yes { pc += 1 } else { break },
                    Op::Done => { let c = &w.caps; let g = |n: usize| (c[2 * n] != usize::MAX && c[2 * n + 1] != usize::MAX).then(|| c[2 * n]..c[2 * n + 1]); return Some((c[0]..c[1], (1..self.groups).map(g).collect())); }
                }
            }
        }
        None
    }
}
/// `Less`: a run from the first to the second place gives back a letter
enum Try { Go(u32, usize), Undo(u32, usize), Less(u32, usize, usize) }
/// Remembers for each fork of the pattern where in the text it was already, a bit for each place. Going there again would fail again, so no pattern takes longer than its length times that of the text.
#[derive(Default)]
struct Work { bits: Vec<u64>, /** Words for one fork */ wide: usize, /** First and last word in use */ used: Vec<(usize, usize)>, /** Too large for the bits: steps are counted instead */ loose: bool, steps: u32, over: bool, caps: Vec<usize>, todo: Vec<Try> }
impl Work {
    const MOST: usize = 4 << 20;
    fn begin(&mut self, forks: usize, long: usize) {
        self.clear();
        self.wide = long / 64 + 1;
        (self.loose, self.steps, self.over) = (forks * self.wide > Work::MOST, 0, false);
        self.used.resize(forks, (usize::MAX, 0));
        if !self.loose && self.bits.len() < forks * self.wide { self.bits.resize(forks * self.wide, 0); }
    }
    fn clear(&mut self) { for (k, u) in self.used.iter_mut().enumerate() { if u.0 <= u.1 { self.bits[k * self.wide + u.0..=k * self.wide + u.1].fill(0); } *u = (usize::MAX, 0); } }
    fn been(&mut self, k: usize, at: usize) -> bool {
        if self.loose { return false; }
        let (n, bit) = (at / 64, 1u64 << (at % 64));
        let u = &mut self.used[k];
        *u = (u.0.min(n), u.1.max(n));
        let x = &mut self.bits[k * self.wide + n];
        let was = *x & bit != 0;
        *x |= bit;
        was
    }
}
#[derive(Clone, Debug)]
enum Part { Range(char, char), Digit(bool), Word(bool), Space(bool) }
impl Part { fn has(&self, c: char) -> bool { match self { Part::Range(a, b) => (*a..=*b).contains(&c), Part::Digit(y) => c.is_ascii_digit() == *y, Part::Word(y) => word(c) == *y, Part::Space(y) => c.is_whitespace() == *y } } }
#[derive(Debug)]
enum Op { Char(char), Any, Set(Vec<Part>, bool), /** Any number of one letter, and its fork */ Run(Box<Op>, usize), /** First way, second way, fork */ Split(usize, usize, usize), Jump(usize), Save(usize), Begin, End, Edge(bool), Done }
enum Node { Char(char), Any, Set(Vec<Part>, bool), Begin, End, Edge(bool), All(Vec<Node>), Either(Vec<Node>), Group(Box<Node>, usize), Many { of: Box<Node>, from: u32, to: Option<u32>, lazy: bool } }

fn emit(n: &Node, out: &mut Vec<Op>, forks: &mut usize) -> Result<(), String> {
    let fork = |f: &mut usize| { *f += 1; *f - 1 };
    if out.len() > 20_000 { return Err("This pattern is too large".into()); }
    match n {
        Node::Char(c) => out.push(Op::Char(*c)), Node::Any => out.push(Op::Any), Node::Set(p, not) => out.push(Op::Set(p.clone(), *not)),
        Node::Begin => out.push(Op::Begin), Node::End => out.push(Op::End), Node::Edge(y) => out.push(Op::Edge(*y)),
        Node::All(l) => for x in l { emit(x, out, forks)?; },
        Node::Group(x, k) => { out.push(Op::Save(2 * k)); emit(x, out, forks)?; out.push(Op::Save(2 * k + 1)); }
        Node::Either(l) => {
            let mut ends = vec![];
            for (i, x) in l.iter().enumerate() {
                if i + 1 == l.len() { emit(x, out, forks)?; break; }
                let split = out.len();
                out.push(Op::Done);
                emit(x, out, forks)?;
                ends.push(out.len());
                out.push(Op::Done);
                out[split] = Op::Split(split + 1, out.len(), fork(forks));
            }
            for e in ends { out[e] = Op::Jump(out.len()); }
        }
        Node::Many { of, from, to, lazy } => {
            let way = |a: usize, b: usize, k: usize| if *lazy { Op::Split(b, a, k) } else { Op::Split(a, b, k) };
            for _ in 0..*from { emit(of, out, forks)?; }
            match to {
                None if !lazy && matches!(**of, Node::Char(c) if c != '\n') || !lazy && matches!(**of, Node::Any | Node::Set(..)) => { emit(of, out, forks)?; if let Some(op) = out.pop() { out.push(Op::Run(Box::new(op), fork(forks))); } }
                None => {
                    let split = out.len();
                    out.push(Op::Done);
                    emit(of, out, forks)?;
                    out.push(Op::Jump(split));
                    out[split] = way(split + 1, out.len(), fork(forks));
                }
                Some(to) => {
                    let mut splits = vec![];
                    for _ in *from..*to { splits.push(out.len()); out.push(Op::Done); emit(of, out, forks)?; }
                    for s in splits { out[s] = way(s + 1, out.len(), fork(forks)); }
                }
            }
        }
    }
    Ok(())
}
struct Parser { c: Vec<char>, i: usize, groups: usize, deep: u32 }
impl Parser {
    fn peek(&self) -> Option<char> { self.c.get(self.i).copied() }
    fn take(&mut self, c: char) -> bool { let y = self.peek() == Some(c); self.i += y as usize; y }
    fn either(&mut self) -> Result<Node, String> {
        self.deep += 1;
        if self.deep > 60 { return Err("This pattern is too deep".into()); }
        let mut l = vec![self.all()?];
        while self.take('|') { l.push(self.all()?); }
        self.deep -= 1;
        Ok(if l.len() == 1 { l.remove(0) } else { Node::Either(l) })
    }
    fn all(&mut self) -> Result<Node, String> {
        let mut l = vec![];
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' { break; }
            let n = self.one()?;
            l.push(self.many(n)?);
        }
        Ok(Node::All(l))
    }
    fn many(&mut self, n: Node) -> Result<Node, String> {
        let (from, to) = match self.peek() {
            Some('*') => (0, None), Some('+') => (1, None), Some('?') => (0, Some(1)),
            Some('{') => {
                let Some(e) = self.c[self.i..].iter().position(|c| *c == '}') else { return Ok(n) };
                let s: String = self.c[self.i + 1..self.i + e].iter().collect();
                let (a, b) = s.split_once(',').unwrap_or((&s, &s));
                let Ok(a) = a.parse::<u32>() else { return Ok(n) };
                let b = if b.is_empty() { None } else { let Ok(b) = b.parse::<u32>() else { return Ok(n) }; Some(b) };
                if a > 1000 || b.is_some_and(|b| b > 1000 || b < a) { return Err("These numbers in { } do not work".into()); }
                self.i += e;
                (a, b)
            }
            _ => return Ok(n),
        };
        self.i += 1;
        let lazy = self.take('?');
        if matches!(self.peek(), Some('*' | '+')) { return Err("There is nothing to repeat".into()); }
        Ok(Node::Many { of: Box::new(n), from, to, lazy })
    }
    fn one(&mut self) -> Result<Node, String> {
        let c = self.peek().ok_or("The pattern ends too early")?;
        self.i += 1;
        Ok(match c {
            '.' => Node::Any, '^' => Node::Begin, '$' => Node::End,
            '*' | '+' | '?' => return Err("There is nothing to repeat".into()),
            '(' => {
                let n = if self.take('?') { if !self.take(':') { return Err("(? is only understood as (?:".into()); } self.either()? } else { let k = self.groups; self.groups += 1; Node::Group(Box::new(self.either()?), k) };
                if !self.take(')') { return Err("A ) is missing".into()); }
                n
            }
            '[' => self.set()?,
            '\\' => { let c = self.peek().ok_or("Something is missing after \\")?; self.i += 1; match c { 'b' => Node::Edge(true), 'B' => Node::Edge(false), _ => match class(c) { Some(p) => Node::Set(vec![p], false), None => Node::Char(plain(c)?) } } }
            c => Node::Char(c),
        })
    }
    fn set(&mut self) -> Result<Node, String> {
        let not = self.take('^');
        let mut l = vec![];
        loop {
            let c = self.peek().ok_or("A ] is missing")?;
            self.i += 1;
            if c == ']' && !l.is_empty() { return Ok(Node::Set(l, not)); }
            let a = if c == '\\' { let c = self.peek().ok_or("Something is missing after \\")?; self.i += 1; if let Some(p) = class(c) { l.push(p); continue; } plain(c)? } else { c };
            if self.peek() == Some('-') && self.c.get(self.i + 1).is_some_and(|c| *c != ']') {
                self.i += 1;
                let mut b = self.c[self.i];
                self.i += 1;
                if b == '\\' { b = plain(self.peek().ok_or("A ] is missing")?)?; self.i += 1; }
                if b < a { return Err(format!("{a}-{b} goes backwards")); }
                l.push(Part::Range(a, b));
            } else { l.push(Part::Range(a, a)); }
        }
    }
}
fn class(c: char) -> Option<Part> { Some(match c { 'd' => Part::Digit(true), 'D' => Part::Digit(false), 'w' => Part::Word(true), 'W' => Part::Word(false), 's' => Part::Space(true), 'S' => Part::Space(false), _ => return None }) }
fn plain(c: char) -> Result<char, String> { match c { 't' => Ok('\t'), 'n' => Ok('\n'), c if c.is_ascii_alphanumeric() => Err(format!("\\{c} is not understood")), c => Ok(c) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn all(q: &Query, s: &str) -> Vec<String> { let mut l = vec![]; Finder::new(q).unwrap().each(s, |h| { l.push(s[h.0].to_string()); true }); l }
    fn pat(p: &str, s: &str) -> Vec<String> { all(&Query { what: p.into(), case: true, pattern: true, ..Default::default() }, s) }
    #[test]
    fn over_several_lines() {
        let all = |p: &str, s: &str| { let f = Finder::new(&Query { what: p.into(), pattern: true, ..Default::default() }).unwrap(); let mut l = vec![]; f.all(&Text::from(s), |s, b, h| { l.push(s[h.0.start - b..h.0.end - b].to_string()); true }); l };
        assert_eq!(all(r"^b\nA$", "c\r\nb\r\nA\r\n"), ["b\r\nA"]);
        assert_eq!(all(r"a.*\n+b", "a x\n\n\nb a\nb"), ["a x\n\n\nb", "a\nb"]);
        assert_eq!(all(r"^\w+$", "one\ntwo"), ["one", "two"], "without one it stays line by line");
        assert!(all(r"a.b\n", "a\nb\n").is_empty(), "a point is no line end");
    }
    #[test]
    fn words() {
        let q = |w: &str, case, whole| Query { what: w.into(), case, whole, pattern: false };
        assert_eq!(all(&q("ab", false, false), "ab AB cab aab"), ["ab", "AB", "ab", "ab"]);
        assert_eq!(all(&q("ab", true, true), "ab AB cab ab"), ["ab", "ab"]);
        assert_eq!(all(&q("ÜNÏ", false, false), "ünï Ünï uni"), ["ünï", "Ünï"]);
        assert_eq!(all(&q("exe", false, false), "İİ a.EXE İ.exe"), ["EXE", "exe"], "small letters can be longer than large ones");
        assert_eq!(all(&q("aa", true, false), "aaaaa"), ["aa", "aa"]);
        assert_eq!(all(&q("(.", true, false), "x(.y"), ["(."]);
        assert!(all(&q("", true, false), "x").is_empty());
    }
    #[test]
    fn patterns() {
        for (p, s, want) in [
            (r"\d+", "a1 b22", vec!["1", "22"]), ("a.c", "abc a\nc", vec!["abc"]), ("^x|y$", "x x\r\ny y", vec!["x", "y"]), (r"\bfoo\b", "foo food", vec!["foo"]), ("[^a-c]+", "abxyc", vec!["xy"]),
            ("a{2,3}", "a aa aaaa", vec!["aa", "aaa"]), ("<.+?>", "<a><b>", vec!["<a>", "<b>"]), ("(ab|a)(c|bcd)", "abcd", vec!["abc"]), ("(a*)*b", "aaab", vec!["aaab"]), ("(?:x|yy)+", "xyyx", vec!["xyyx"]), ("[]x]", "]x", vec!["]", "x"]), ("x*", "axxb", vec!["xx"]), ("a{,2}", "a{,2}", vec!["a{,2}"]), (r"[\d.]+", "v1.2", vec!["1.2"]), (r"\$\{", "${", vec!["${"]),
        ] { assert_eq!(pat(p, s), want, "{p}"); }
        for p in ["(", "a)", "[a", "*", "a**", "\\", "a{3,2}", "[z-a]", "(?=x)", "\\q"] { assert!(Finder::new(&Query { what: p.into(), pattern: true, ..Default::default() }).is_err(), "{p}"); }
        assert_eq!(all(&Query { what: "[a-c]X".into(), pattern: true, ..Default::default() }, "Bx"), ["Bx"]);
        assert_eq!((pat("(a|ab)*?c", "ababc x"), pat("(a?)*b|a+", "aaac"), pat("[^b]*b", "aabab"), pat("(?:a*b*)*c", "aabbabc")), (vec!["ababc".into()], vec!["aaa".into()], vec!["aab".into(), "ab".into()], vec!["aabbabc".into()]));
    }
    /// Backtracking alone would take longer than the universe is old
    #[test]
    fn patterns_that_explode() {
        let t = std::time::Instant::now();
        let long = "a".repeat(200_000);
        for p in ["(a+)+b", "(a|aa)+$b", "(a*)*b", "a*a*a*a*b", ".*.*.*x", "(.*)(.*)(.*)(.*)(.*)[^a]", "^(([a-z])+.)+[A-Z]([a-z])+$"] {
            let f = Finder::new(&Query { what: p.into(), case: true, pattern: true, ..Default::default() }).unwrap();
            assert!(f.first(&long, 0).is_none() && !f.tired.get(), "{p}");
        }
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
        // Many matches in one long line do not begin from the front each time
        assert_eq!(pat("a+?b?", &long).len(), 200_000);
        // Too large to remember: it stops and says so
        let f = Finder::new(&Query { what: "(a{0,400}){0,20}b".into(), pattern: true, ..Default::default() }).unwrap();
        assert!(f.first(&"a".repeat(2_000_000), 0).is_none() && f.tired.get());
        // Nobody waits any more
        let mut f = Finder::new(&Query { what: "(a|b)*c".into(), pattern: true, ..Default::default() }).unwrap();
        let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let m = n.clone();
        f.on = Box::new(move || m.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 3);
        f.all(&Text::from(format!("{}\n", "ab".repeat(50)).repeat(100_000).as_str()), |_, _, _| true);
        assert!(n.load(std::sync::atomic::Ordering::SeqCst) < 10);
    }
    #[test]
    fn puts_groups_in() {
        let f = Finder::new(&Query { what: r"(\w+)=(\w+)?".into(), pattern: true, case: true, whole: false }).unwrap();
        let s = "ab=cd";
        assert_eq!(f.fill(s, &f.first(s, 0).unwrap(), r"$2:$1\n$$$&\t$9"), "cd:ab\n$ab=cd\t");
        assert_eq!(f.fill("a=", &f.first("a=", 0).unwrap(), "[$2]"), "[]");
        let f = Finder::new(&Query { what: "a".into(), ..Default::default() }).unwrap();
        assert_eq!(f.fill("a", &f.first("a", 0).unwrap(), "$1"), "$1");
    }
    #[test]
    fn through_a_long_text() {
        let s = "some words and a needle here\r\n".repeat(120_000);
        let t = Text::from(s.as_str());
        for pattern in [false, true] {
            let f = Finder::new(&Query { what: if pattern { "need[l]e" } else { "NEEDLE" }.into(), pattern, ..Default::default() }).unwrap();
            let mut l = vec![];
            f.all(&t, |s, base, (r, _)| { assert_eq!(&s[r.clone()], "needle"); l.push(base + r.start); true });
            assert!(l.len() == 120_000 && l.iter().enumerate().all(|(n, at)| *at == n * 30 + 17));
        }
    }
}
