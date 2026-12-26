//! The text of a file in pieces of some kilobytes. A change touches one piece, so a gigabyte is as quick to edit as a page.
//! A copy shares all pieces with the original: that is how the threads that save, search and colour get theirs.
use std::{ops::Range, sync::Arc};

const PIECE: usize = 16 << 10;

/// `sums`: bytes and line ends before each piece, and at the end those of all.
#[derive(Clone)]
pub struct Text { pieces: Vec<Arc<str>>, sums: Vec<(usize, usize)> }
impl Default for Text { fn default() -> Text { Text { pieces: vec![], sums: vec![(0, 0)] } } }
impl From<&str> for Text { fn from(s: &str) -> Text { let mut t = Text::default(); t.push(s); t } }

/// How many line ends there are, eight bytes at a time.
fn feeds(b: &[u8]) -> usize {
    const LOW: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    let mut c = b.chunks_exact(8);
    let n: u32 = c.by_ref().map(|c| { let x = u64::from_ne_bytes(c.try_into().unwrap()) ^ 0x0A0A_0A0A_0A0A_0A0A; (!(((x & LOW) + LOW) | x | LOW)).count_ones() }).sum();
    n as usize + c.remainder().iter().filter(|b| **b == b'\n').count()
}
/// Where to cut `s` so that at most `n` bytes come before and no character is in two halves.
fn cut(s: &str, n: usize) -> usize { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } n }
/// Whitespace, words, and everything else.
fn sort(c: char) -> u8 { if c.is_whitespace() { 0 } else if c.is_alphanumeric() || c == '_' { 1 } else { 2 } }

impl Text {
    pub fn len(&self) -> usize { self.sums[self.pieces.len()].0 }
    pub fn lines(&self) -> usize { self.sums[self.pieces.len()].1 + 1 }
    pub fn pieces(&self) -> impl Iterator<Item = &str> { self.pieces.iter().map(|p| &**p) }
    /// At the end, for reading a file.
    pub fn push(&mut self, mut s: &str) {
        while !s.is_empty() {
            let n = cut(s, PIECE);
            let (b, l) = self.sums[self.pieces.len()];
            self.pieces.push(s[..n].into());
            self.sums.push((b + n, l + feeds(&s.as_bytes()[..n])));
            s = &s[n..];
        }
    }
    /// The piece `at` lies in. Behind the last character it is the last one.
    fn piece(&self, at: usize) -> usize { (self.sums.partition_point(|s| s.0 <= at) - 1).min(self.pieces.len().saturating_sub(1)) }

    pub fn slice(&self, r: Range<usize>) -> String {
        let mut s = String::with_capacity(r.len());
        if r.is_empty() { return s; }
        for n in self.piece(r.start)..self.pieces.len() {
            let from = self.sums[n].0;
            if from >= r.end { break; }
            let p = &self.pieces[n];
            s.push_str(&p[r.start.saturating_sub(from)..(r.end - from).min(p.len())]);
        }
        s
    }
    pub fn replace(&mut self, r: Range<usize>, new: &str) {
        if self.pieces.is_empty() { return self.push(new); }
        let (mut a, mut b) = (self.piece(r.start), self.piece(r.end));
        let (head, tail) = (r.start - self.sums[a].0, r.end - self.sums[b].0);
        let mut s = String::with_capacity(head + new.len() + self.pieces[b].len() - tail);
        s.push_str(&self.pieces[a][..head]);
        s.push_str(new);
        s.push_str(&self.pieces[b][tail..]);
        // Many small ones in a row would make everything slow
        if s.len() < PIECE / 4 { if b + 1 < self.pieces.len() { b += 1; s.push_str(&self.pieces[b]); } else if a > 0 { a -= 1; s.insert_str(0, &self.pieces[a]); } }
        let mut made: Vec<Arc<str>> = vec![];
        let mut rest = s.as_str();
        // Half full, so that the next letters do not cut again
        while rest.len() > 2 * PIECE { let n = cut(rest, PIECE); made.push(rest[..n].into()); rest = &rest[n..]; }
        if !rest.is_empty() { made.push(rest.into()); }
        let gone = self.pieces.splice(a..=b, made.iter().cloned()).map(|p| (p.len(), feeds(p.as_bytes()))).fold((0, 0), |x, y| (x.0 + y.0, x.1 + y.1));
        let mut at = self.sums[a];
        let mut fresh = Vec::with_capacity(made.len());
        for p in &made { fresh.push(at); at = (at.0 + p.len(), at.1 + feeds(p.as_bytes())); }
        let was = (self.sums[a].0 + gone.0, self.sums[a].1 + gone.1);
        self.sums.splice(a..=b, fresh);
        for s in &mut self.sums[a + made.len()..] { *s = (s.0 - was.0 + at.0, s.1 - was.1 + at.1); }
    }
    /// Many changes at once, from the front to the back and none over another. Written anew in one go instead of one after the other.
    pub fn replace_many<'a>(&mut self, l: impl ExactSizeIterator<Item = (Range<usize>, &'a str)> + DoubleEndedIterator) {
        if l.len() < 50 { for (r, s) in l.rev() { self.replace(r, s); } return; }
        let (mut new, mut full, mut at) = (Text::default(), String::with_capacity(2 * PIECE), 0);
        let mut add = |s: &str, end: bool| { full.push_str(s); while full.len() >= PIECE || end && !full.is_empty() { let n = cut(&full, PIECE); new.push(&full[..n]); full.drain(..n); } };
        for (r, s) in l { add(&self.slice(at..r.start), false); add(s, false); at = r.end; }
        add(&self.slice(at..self.len()), true);
        *self = new;
    }

    // ---- lines
    pub fn line_of(&self, at: usize) -> usize { if self.pieces.is_empty() { return 0; } let n = self.piece(at); self.sums[n].1 + feeds(&self.pieces[n].as_bytes()[..at - self.sums[n].0]) }
    /// Where a line begins. Beyond the last one: the end.
    pub fn start(&self, line: usize) -> usize {
        if line == 0 { return 0; }
        if line >= self.lines() { return self.len(); }
        let n = self.sums.partition_point(|s| s.1 < line) - 1;
        let k = line - self.sums[n].1;
        self.sums[n].0 + self.pieces[n].bytes().enumerate().filter(|b| b.1 == b'\n').nth(k - 1).map_or(0, |b| b.0 + 1)
    }
    /// The place behind the next line end from `at` on, or the end.
    pub fn after_line(&self, at: usize) -> usize {
        if at >= self.len() { return self.len(); }
        let n = self.piece(at);
        let from = at - self.sums[n].0;
        if let Some(p) = self.pieces[n][from..].find('\n') { return at + p + 1; }
        // The next piece that has a line end at all: a line can go through thousands of them
        let k = self.sums.partition_point(|s| s.1 <= self.sums[n + 1].1) - 1;
        self.pieces.get(k).and_then(|p| p.find('\n')).map_or(self.len(), |p| self.sums[k].0 + p + 1)
    }
    /// What stands in a line that begins at `start`, without its end.
    pub fn body(&self, start: usize) -> Range<usize> {
        let mut e = self.after_line(start);
        if e > start && self.byte(e - 1) == Some(b'\n') { e -= 1; if e > start && self.byte(e - 1) == Some(b'\r') { e -= 1; } }
        start..e
    }
    pub fn line(&self, n: usize) -> Range<usize> { self.body(self.start(n)) }

    // ---- characters
    pub fn byte(&self, at: usize) -> Option<u8> { let n = self.piece(at); self.pieces.get(n)?.as_bytes().get(at - self.sums[n].0).copied() }
    pub fn char(&self, at: usize) -> Option<char> { let n = self.piece(at); self.pieces.get(n)?.get(at - self.sums[n].0..)?.chars().next() }
    pub fn char_before(&self, at: usize) -> Option<char> { if at == 0 { return None; } let n = self.piece(at - 1); self.pieces[n][..at - self.sums[n].0].chars().next_back() }
    /// The nearest place at or before `at` that is not inside of a character.
    pub fn whole(&self, at: usize) -> usize { let mut at = at.min(self.len()); while at > 0 && at < self.len() && self.byte(at).is_some_and(|b| b & 0xC0 == 0x80) { at -= 1; } at }
    /// Behind the character at `at`, with its accents, and with both parts of a line end.
    pub fn next(&self, at: usize) -> usize {
        let Some(c) = self.char(at) else { return self.len() };
        let mut n = at + c.len_utf8();
        if c == '\r' && self.byte(n) == Some(b'\n') { return n + 1; }
        // Most text is ASCII, and nothing joins a letter there
        if self.byte(n).is_none_or(|b| b < 128) { return n; }
        let (mut last, mut flag) = (c, is_flag(c));
        while let Some(x) = self.char(n) { if crate::ui::field::joined(x) || last == '\u{200D}' || flag && is_flag(x) { n += x.len_utf8(); flag = false; last = x; } else { break; } }
        n
    }
    pub fn before(&self, at: usize) -> usize {
        let Some(c) = self.char_before(at) else { return 0 };
        let p = at - c.len_utf8();
        if c == '\n' && p > 0 && self.byte(p - 1) == Some(b'\r') { return p - 1; }
        if c.is_ascii() { return p; }
        // From a place a little earlier on, one after the other
        let (mut p, mut n) = (0, self.whole(at.saturating_sub(80)));
        while n < at { p = n; n = self.next(n); }
        p
    }
    /// Beginning of the word before, as Ctrl and Left go. The beginning of a line is a place of its own.
    pub fn word_before(&self, at: usize) -> usize {
        if self.char_before(at) == Some('\n') { return self.before(at); }
        let mut at = at;
        while let Some(c) = self.char_before(at) && c.is_whitespace() && c != '\n' { at -= c.len_utf8(); }
        let Some(k) = self.char_before(at).filter(|c| *c != '\n').map(sort) else { return at };
        while let Some(c) = self.char_before(at) && sort(c) == k { at -= c.len_utf8(); }
        at
    }
    /// End of this word and the space behind it.
    pub fn word_after(&self, at: usize) -> usize {
        let Some(c) = self.char(at) else { return at };
        if matches!(c, '\r' | '\n') { return self.next(at); }
        let (mut at, k) = (at, sort(c));
        while let Some(c) = self.char(at) && sort(c) == k && !matches!(c, '\r' | '\n') { at += c.len_utf8(); }
        while let Some(c) = self.char(at) && c.is_whitespace() && !matches!(c, '\r' | '\n') { at += c.len_utf8(); }
        at
    }
    /// The word around a place.
    pub fn word_at(&self, at: usize) -> Range<usize> {
        let end = |c: &char| !matches!(c, '\r' | '\n');
        // Behind a word it is still that word
        let (n, p) = (self.char(at).filter(end).map(sort), self.char_before(at).filter(end).map(sort));
        let Some(k) = (if p == Some(1) && n != Some(1) { p } else { n.or(p) }) else { return at..at };
        let (mut a, mut b) = (at, at);
        while let Some(c) = self.char_before(a) && sort(c) == k && end(&c) { a -= c.len_utf8(); }
        while let Some(c) = self.char(b) && sort(c) == k && end(&c) { b += c.len_utf8(); }
        a..b
    }
}
/// Two of these are one flag.
fn is_flag(c: char) -> bool { matches!(c as u32, 0x1F1E6..=0x1F1FF) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey::Dice;
    /// Everything it answers, compared with a plain string.
    fn same(t: &Text, s: &str) {
        assert_eq!((t.len(), t.lines()), (s.len(), s.matches('\n').count() + 1));
        assert_eq!(t.sums.len(), t.pieces.len() + 1);
        assert!(t.pieces.iter().all(|p| !p.is_empty() && p.len() <= 2 * PIECE));
        assert!(t.pieces().collect::<String>() == s);
    }
    #[test]
    fn like_a_plain_string() {
        let mut d = Dice(0x1234_5678_9ABC);
        let words = ["a", "line\n", "Ünï", "👩‍💻", "\r\n", "\t", "中文", "", "\n\n\n", "fn main() {}\n"];
        let (mut s, mut t) = (String::new(), Text::default());
        for n in 0..3000 {
            let mut at = |s: &str| { let mut i = d.roll(s.len() + 1); while !s.is_char_boundary(i) { i -= 1; } i };
            let (a, b) = (at(&s), at(&s));
            let r = a.min(b)..if n % 5 == 0 { a.max(b) } else { a.min(b) };
            // Sometimes a lot at once, so that there are many pieces
            let new = if n % 97 == 0 { d.one(&words).repeat(9000) } else { d.one(&words).to_string() };
            if n % 5 == 0 && r.len() > 5000 { continue; }
            s.replace_range(r.clone(), &new);
            t.replace(r, &new);
            if n % 100 == 0 { same(&t, &s); }
        }
        same(&t, &s);
        assert!(t.pieces.len() > 20, "{}", t.pieces.len());
        let starts: Vec<usize> = std::iter::once(0).chain(s.match_indices('\n').map(|m| m.0 + 1)).collect();
        for _ in 0..2000 {
            let n = d.roll(starts.len());
            assert_eq!(t.start(n), starts[n]);
            let end = starts.get(n + 1).copied().unwrap_or(s.len());
            assert_eq!(t.slice(t.line(n)), s[starts[n]..end].strip_suffix('\n').map_or(&s[starts[n]..end], |l| l.strip_suffix('\r').unwrap_or(l)));
            let at = t.whole(d.roll(s.len() + 1));
            assert!(s.is_char_boundary(at));
            assert_eq!(t.line_of(at), starts.partition_point(|x| *x <= at) - 1);
            assert_eq!((t.char(at), t.char_before(at)), (s[at..].chars().next(), s[..at].chars().next_back()));
        }
    }
    #[test]
    fn many_at_once() {
        let s = "one two three\n".repeat(5000);
        let l: Vec<(Range<usize>, &str)> = s.match_indices("two").map(|m| (m.0..m.0 + 3, "zwei")).collect();
        let mut t = Text::from(s.as_str());
        t.replace_many(l.iter().cloned());
        same(&t, &s.replace("two", "zwei"));
    }
    #[test]
    fn steps_over_characters_and_words() {
        let t = Text::from("e\u{301}👍🏽x👩\u{200D}💻🇩🇪🇫🇷\r\nend");
        let mut at = vec![0];
        while *at.last().unwrap() < t.len() { at.push(t.next(*at.last().unwrap())); }
        assert_eq!(at.len() - 1, 10, "{at:?}");
        for w in at.windows(2) { assert_eq!(t.before(w[1]), w[0]); }
        let t = Text::from("one two_three  =four\r\n  x");
        assert_eq!([t.word_before(20), t.word_before(16), t.word_before(15), t.word_before(3), t.word_before(22)], [16, 15, 4, 0, 20]);
        assert_eq!([t.word_after(0), t.word_after(4), t.word_after(15), t.word_after(16), t.word_after(20)], [4, 15, 16, 20, 22]);
        assert_eq!([t.word_at(5), t.word_at(3), t.word_at(20), t.word_at(0)], [4..13, 0..3, 16..20, 0..3]);
        assert_eq!(Text::default().word_at(0), 0..0);
    }
}
