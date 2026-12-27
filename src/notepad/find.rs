//! Looks for words and patterns. Patterns are looked for line by line, or over several lines if \n is in them, with what most editors understand: classes, groups, choices, repeats, lazy repeats, ^ $ \b.
use super::text::Text;
use std::ops::Range;

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Query { pub what: String, pub case: bool, pub whole: bool, pub pattern: bool }

/// The place of a hit, and in a pattern those of its groups.
pub type Hit = (Range<usize>, Vec<Option<Range<usize>>>);
pub struct Finder { q: Query, needle: Vec<char>, code: Vec<Op>, groups: usize, slots: usize, /** The pattern has a line end in it, so it is tried on the whole text. */ pub lines: bool }

fn low(c: char) -> char { if c.is_ascii() { c.to_ascii_lowercase() } else { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(x), None) => x, _ => c } } }
fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
/// A word ends or begins at `i`.
fn edge(s: &str, i: usize) -> bool { s[..i].chars().next_back().is_some_and(word) != s[i..].chars().next().is_some_and(word) }

impl Finder {
    pub fn new(q: &Query) -> Result<Finder, String> {
        let mut f = Finder { needle: q.what.chars().map(|c| if q.case { c } else { low(c) }).collect(), q: q.clone(), code: vec![], groups: 0, slots: 0, lines: q.pattern && q.what.contains("\\n") };
        if q.pattern { let mut p = Parser { c: q.what.chars().collect(), i: 0, groups: 1, slots: 0, deep: 0 }; let n = p.either()?; if p.i < p.c.len() { return Err("There is a ) too many".into()); } (f.groups, f.slots) = (p.groups, p.groups * 2 + p.slots); f.code.push(Op::Save(0)); emit(&n, &mut f.code, p.groups * 2)?; f.code.extend([Op::Save(1), Op::Done]); }
        Ok(f)
    }
    /// The first hit in `s` from `from` on. For a pattern `s` is one line.
    pub fn first(&self, s: &str, from: usize) -> Option<Hit> {
        if self.q.what.is_empty() { return None; }
        if self.q.pattern {
            // shortcut: a pattern that tries millions of ways through one line is given up there, take an automaton if anybody ever needs more
            let mut left = 2_000_000u32;
            let mut at = from;
            loop {
                if let Some(h) = self.run(s, at, &mut left) && (!self.q.whole || edge(s, h.0.start) && edge(s, h.0.end)) { return Some(h); }
                at += s[at..].chars().next()?.len_utf8();
            }
        }
        let a = *self.needle.first()?;
        let plain = self.q.case || !a.is_alphabetic();
        let mut at = from;
        loop {
            // The letter can stand there small or large
            at += if plain { s[at..].find(a)? } else if a.is_ascii() { s.as_bytes()[at..].iter().position(|b| b.to_ascii_lowercase() == a as u8)? } else { s[at..].find(|c| low(c) == a)? };
            let mut c = s[at..].chars();
            let mut end = at;
            if self.needle.iter().all(|n| c.next().is_some_and(|x| { end += x.len_utf8(); *n == if self.q.case { x } else { low(x) } })) && (!self.q.whole || edge(s, at) && edge(s, end)) { return Some((at..end, vec![])); }
            at += s[at..].chars().next()?.len_utf8();
        }
    }
    /// All hits in a piece of text that ends with a line, none over another.
    pub fn each(&self, s: &str, mut hear: impl FnMut(Hit) -> bool) -> bool {
        let mut base = 0;
        let apart = self.q.pattern && !self.lines;
        for l in if apart { s.split_inclusive('\n').collect() } else { vec![s] } {
            let body = if apart { l.strip_suffix('\n').map_or(l, |x| x.strip_suffix('\r').unwrap_or(x)) } else { l };
            let mut at = 0;
            while let Some((r, g)) = self.first(body, at) {
                // A pattern can fit nothing at all. Then it goes on one character further
                at = if r.is_empty() { match body[r.end..].chars().next() { Some(c) => r.end + c.len_utf8(), None => body.len() + 1 } } else { r.end };
                let on = |r: Range<usize>| r.start + base..r.end + base;
                if !r.is_empty() && !hear((on(r), g.into_iter().map(|g| g.map(on)).collect())) { return false; }
                if at > body.len() { break; }
            }
            base += l.len();
        }
        true
    }
    /// All hits in a whole text. `hear` gets the text around as well, and says whether to go on.
    pub fn all(&self, t: &Text, mut hear: impl FnMut(&str, usize, Hit) -> bool) {
        // Over several lines nobody can say where to cut
        if self.lines { let b = t.slice(0..t.len()); self.each(&b, |(r, g)| hear(&b, 0, (r, g))); return; }
        let (mut b, mut base) = (String::new(), 0);
        let mut pieces = t.pieces().peekable();
        while let Some(p) = pieces.next() {
            b.push_str(p);
            // Whole lines only, so that nothing is cut in two
            let end = if pieces.peek().is_none() { b.len() } else if b.len() < 1 << 20 { continue } else { match b.rfind('\n') { Some(n) => n + 1, None => continue } };
            if !self.each(&b[..end], |(r, g)| hear(&b, base, (r, g))) { return; }
            base += end;
            b.drain(..end);
        }
    }
    /// What takes the place of a hit in `s`. In a pattern $1 is the first group, and \n a new line.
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

    /// Tries the pattern at one place. What can go two ways is noted, and tried again from there.
    fn run(&self, s: &str, from: usize, left: &mut u32) -> Option<Hit> {
        let mut caps = vec![usize::MAX; self.slots.max(2)];
        let mut todo: Vec<Try> = vec![Try::Go(0, from)];
        while let Some(t) = todo.pop() {
            let (mut pc, mut at) = match t { Try::Go(p, a) => (p, a), Try::Undo(n, v) => { caps[n] = v; continue; } };
            loop {
                *left = left.checked_sub(1)?;
                let next = || s[at..].chars().next();
                match &self.code[pc] {
                    Op::Char('\n') if self.lines => if s[at..].starts_with("\r\n") { at += 2; pc += 1; } else if s[at..].starts_with('\n') { at += 1; pc += 1; } else { break },
                    Op::Any if self.lines && matches!(next(), Some('\n' | '\r')) => break,
                    Op::Char(c) => match next() { Some(x) if *c == if self.q.case { x } else { low(x) } || !self.q.case && low(*c) == low(x) => { at += x.len_utf8(); pc += 1; } _ => break },
                    Op::Any => match next() { Some(x) => { at += x.len_utf8(); pc += 1; } None => break },
                    Op::Set(set, not) => match next() { Some(x) if (set.iter().any(|p| p.has(x)) || !self.q.case && set.iter().any(|p| p.has(low(x)) || x.to_uppercase().next().is_some_and(|u| p.has(u)))) != *not => { at += x.len_utf8(); pc += 1; } _ => break },
                    Op::Split(a, b) => { todo.push(Try::Go(*b, at)); pc = *a; }
                    Op::Jump(a) => pc = *a,
                    Op::Save(n) => { todo.push(Try::Undo(*n, caps[*n])); caps[*n] = at; pc += 1; }
                    // A round of a repeat that has taken nothing would go on for ever
                    Op::Moved(n) => if caps[*n] == at { break } else { pc += 1 },
                    Op::Begin => if at == 0 || self.lines && s.as_bytes()[at - 1] == b'\n' { pc += 1 } else { break },
                    Op::End => if at == s.len() || self.lines && matches!(next(), Some('\n' | '\r')) { pc += 1 } else { break },
                    Op::Edge(yes) => if edge(s, at) == *yes { pc += 1 } else { break },
                    Op::Done => { let g = |n: usize| (caps[2 * n] != usize::MAX && caps[2 * n + 1] != usize::MAX).then(|| caps[2 * n]..caps[2 * n + 1]); return Some((caps[0]..caps[1], (1..self.groups).map(g).collect())); }
                }
            }
        }
        None
    }
}
enum Try { Go(usize, usize), Undo(usize, usize) }
#[derive(Clone, Debug)]
enum Part { Range(char, char), Digit(bool), Word(bool), Space(bool) }
impl Part { fn has(&self, c: char) -> bool { match self { Part::Range(a, b) => (*a..=*b).contains(&c), Part::Digit(y) => c.is_ascii_digit() == *y, Part::Word(y) => word(c) == *y, Part::Space(y) => c.is_whitespace() == *y } } }
#[derive(Debug)]
enum Op { Char(char), Any, Set(Vec<Part>, bool), Split(usize, usize), Jump(usize), Save(usize), Moved(usize), Begin, End, Edge(bool), Done }
enum Node { Char(char), Any, Set(Vec<Part>, bool), Begin, End, Edge(bool), All(Vec<Node>), Either(Vec<Node>), Group(Box<Node>, usize), Many { of: Box<Node>, from: u32, to: Option<u32>, lazy: bool, slot: usize } }

fn emit(n: &Node, out: &mut Vec<Op>, slots: usize) -> Result<(), String> {
    if out.len() > 20_000 { return Err("This pattern is too large".into()); }
    match n {
        Node::Char(c) => out.push(Op::Char(*c)), Node::Any => out.push(Op::Any), Node::Set(p, not) => out.push(Op::Set(p.clone(), *not)),
        Node::Begin => out.push(Op::Begin), Node::End => out.push(Op::End), Node::Edge(y) => out.push(Op::Edge(*y)),
        Node::All(l) => for x in l { emit(x, out, slots)?; },
        Node::Group(x, k) => { out.push(Op::Save(2 * k)); emit(x, out, slots)?; out.push(Op::Save(2 * k + 1)); }
        Node::Either(l) => {
            let mut ends = vec![];
            for (i, x) in l.iter().enumerate() {
                if i + 1 == l.len() { emit(x, out, slots)?; break; }
                let split = out.len();
                out.push(Op::Done);
                emit(x, out, slots)?;
                ends.push(out.len());
                out.push(Op::Done);
                out[split] = Op::Split(split + 1, out.len());
            }
            for e in ends { out[e] = Op::Jump(out.len()); }
        }
        Node::Many { of, from, to, lazy, slot } => {
            let way = |a: usize, b: usize| if *lazy { Op::Split(b, a) } else { Op::Split(a, b) };
            for _ in 0..*from { emit(of, out, slots)?; }
            match to {
                None => {
                    let split = out.len();
                    out.extend([Op::Done, Op::Save(slots + slot)]);
                    emit(of, out, slots)?;
                    out.extend([Op::Moved(slots + slot), Op::Jump(split)]);
                    out[split] = way(split + 1, out.len());
                }
                Some(to) => {
                    let mut splits = vec![];
                    for _ in *from..*to { splits.push(out.len()); out.push(Op::Done); emit(of, out, slots)?; }
                    for s in splits { out[s] = way(s + 1, out.len()); }
                }
            }
        }
    }
    Ok(())
}
struct Parser { c: Vec<char>, i: usize, groups: usize, slots: usize, deep: u32 }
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
                // Without numbers it is only a bracket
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
        self.slots += 1;
        Ok(Node::Many { of: Box::new(n), from, to, lazy, slot: self.slots - 1 })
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
            // Right at the beginning it is a character like any other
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
    /// A pattern with a line end in it goes over several lines, whichever ends they have.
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
        // This one would take longer than the sun burns
        let t = std::time::Instant::now();
        assert!(pat("(a+)+b", &"a".repeat(40)).is_empty() && t.elapsed().as_secs() < 5);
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
