//! Two texts beside each other, line by line. What is different can be taken over with a press.
use super::{paint::Kit, view::shown, *};

/// Lines of the left text that stand for lines of the right one. Equal ones are not in here.
#[derive(Clone, PartialEq, Debug)]
pub struct Hunk { pub a: Range<usize>, pub b: Range<usize> }
pub struct Compare { /** Which tab is on the left, and in which state it was looked at. */ pub of: (u64, u64), pub name: String, pub other: Text, pub hunks: Vec<Hunk>, pub scroll: f32, /** Each row: line at the left, line at the right, and the hunk it belongs to. */ pub rows: Vec<(Option<usize>, Option<usize>, Option<usize>)> }

/// The shortest way from one list to the other (Myers). After too many differences the rest counts as another text: nobody reads that line by line.
pub fn hunks(a: &[u64], b: &[u64]) -> Vec<Hunk> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    if x.is_empty() && y.is_empty() { return vec![]; }
    let whole = || vec![Hunk { a: head..a.len() - tail, b: head..b.len() - tail }];
    if x.is_empty() || y.is_empty() { return whole(); }
    const MOST: usize = 3000;
    let (n, m) = (x.len() as isize, y.len() as isize);
    let most = ((n + m) as usize).min(MOST);
    let off = most as isize + 1;
    let mut v = vec![0isize; 2 * most + 3];
    let mut past: Vec<Vec<isize>> = vec![];
    let mut found = None;
    'all: for d in 0..=most as isize {
        past.push(v[(off - d - 1).max(0) as usize..=((off + d + 1) as usize).min(v.len() - 1)].to_vec());
        let mut k = -d;
        while k <= d {
            let i = (off + k) as usize;
            let mut px = if k == -d || k != d && v[i - 1] < v[i + 1] { v[i + 1] } else { v[i - 1] + 1 };
            let mut py = px - k;
            while px < n && py < m && x[px as usize] == y[py as usize] { px += 1; py += 1; }
            v[i] = px;
            if px >= n && py >= m { found = Some(d); break 'all; }
            k += 2;
        }
    }
    let Some(d) = found else { return whole() };
    // The way back, and with it which lines are equal
    let mut same: Vec<(usize, usize)> = vec![];
    let (mut px, mut py) = (n, m);
    for d in (0..=d).rev() {
        let old = &past[d as usize];
        let base = off - d - 1;
        let at = |k: isize| old[(off + k - base) as usize];
        let k = px - py;
        let before = if k == -d || k != d && at(k - 1) < at(k + 1) { k + 1 } else { k - 1 };
        let (bx, by) = if d == 0 { (0, 0) } else { let x = at(before); (x, x - before) };
        while px > bx.max(0) && py > by.max(0) && (d == 0 || px > bx && py > by) { if x[px as usize - 1] != y[py as usize - 1] { break; } px -= 1; py -= 1; same.push((px as usize, py as usize)); }
        if d > 0 { (px, py) = (bx, by); }
    }
    same.reverse();
    let (mut out, mut i, mut j) = (vec![], 0, 0);
    for (p, q) in same.into_iter().chain([(x.len(), y.len())]) { if p > i || q > j { out.push(Hunk { a: head + i..head + p, b: head + j..head + q }); } (i, j) = (p + 1, q + 1); }
    out
}
fn sums(t: &Text) -> Vec<u64> { use std::hash::{DefaultHasher, Hash, Hasher}; let mut at = 0; (0..t.lines()).map(|_| { let b = t.body(at); at = t.after_line(at); let mut h = DefaultHasher::new(); t.slice(b).hash(&mut h); h.finish() }).collect() }
fn rows(h: &[Hunk], a: usize) -> Vec<(Option<usize>, Option<usize>, Option<usize>)> {
    let (mut out, mut i, mut j) = (vec![], 0, 0);
    for (n, h) in h.iter().enumerate() {
        while i < h.a.start { out.push((Some(i), Some(j), None)); i += 1; j += 1; }
        for k in 0..h.a.len().max(h.b.len()) { out.push(((k < h.a.len()).then_some(h.a.start + k), (k < h.b.len()).then_some(h.b.start + k), Some(n))); }
        (i, j) = (h.a.end, h.b.end);
    }
    while i < a { out.push((Some(i), Some(j), None)); i += 1; j += 1; }
    out
}
impl Notepad {
    pub(super) fn compare_saved(&mut self) {
        if self.compare.take().is_some() { return self.see(false); }
        let Some(p) = self.sheet().path.clone() else { return self.say("This text was never saved, so there is nothing to compare it with") };
        let enc = self.sheet().doc.enc;
        match file::read(&p, Some(enc), |_| true) { Ok(l) => self.compare_with("Saved file".into(), l.text), Err(e) => self.say(e) }
    }
    pub(super) fn compare_with(&mut self, name: String, other: Text) {
        let s = self.sheet();
        if s.text().lines().max(other.lines()) > 400_000 { return self.say("These texts are too long to compare"); }
        let h = hunks(&sums(s.text()), &sums(&other));
        if h.is_empty() { self.compare = None; self.see(false); return self.say("Both are the same"); }
        let of = (s.id, s.doc.version);
        let r = rows(&h, s.text().lines());
        // At the first difference, with a few lines above it
        let first = r.iter().position(|x| x.2.is_some()).unwrap_or(0).saturating_sub(4) as f32;
        let scroll = self.compare.as_ref().map(|c| c.scroll);
        let high = self.geo().high;
        self.compare = Some(Compare { of, name, other, hunks: h, scroll: scroll.unwrap_or(first * high), rows: r });
        self.typing = None;
        self.paint();
    }
    /// The other tabs, to choose one from.
    pub(super) fn menu_compare(&mut self) {
        let me = self.sheet().id;
        let l: Vec<Item> = self.sheets.iter().filter(|s| s.id != me && !s.asleep && s.error.is_none()).map(|s| { let id = s.id; self.entry("\u{E8A5}", s.title.clone(), "", move |n| if let Some(x) = n.find_id(id) { let (t, s) = (n.sheets[x].title.clone(), n.sheets[x].text().clone()); n.compare_with(t, s); }) }).collect();
        if l.is_empty() { return self.say("Open the other text in a tab first"); }
        menu::show(l, self.below(Hit::View, false), false);
    }
    /// The lines of the other side take the place of ours.
    pub(super) fn compare_take(&mut self, n: usize) {
        let Some(c) = &self.compare else { return };
        let Some(h) = c.hunks.get(n).cloned() else { return };
        let (other, name) = (c.other.clone(), c.name.clone());
        let t = self.sheet().text();
        let end = |t: &Text, r: &Range<usize>| if r.end >= t.lines() { t.len() } else { t.start(r.end) };
        let from = if h.a.start >= t.lines() { t.len() } else { t.start(h.a.start) };
        let r = from..end(t, &h.a);
        let mut new = if h.b.is_empty() { String::new() } else { other.slice(other.start(h.b.start)..end(&other, &h.b)) };
        // The last line of a text has no end of its own
        let eol = if t.slice(0..t.len().min(t.start(1.min(t.lines() - 1)))).ends_with("\r\n") { "\r\n" } else { "\n" };
        if r.end < t.len() && !new.is_empty() && !new.ends_with('\n') { new += eol; }
        if r.start == t.len() && r.start > 0 && t.byte(t.len() - 1) != Some(b'\n') && !new.is_empty() { new.insert_str(0, eol); }
        self.write(|d| d.replace(vec![(r, new)]));
        self.compare_with(name, other);
    }
    pub(super) fn compare_wheel(&mut self, by: f32) { let g = self.geo(); let room = self.h - 100.0; if let Some(c) = &mut self.compare { c.scroll = (c.scroll - by * 3.0 * g.high).clamp(0.0, (c.rows.len() as f32 * g.high - room).max(0.0)); } self.paint(); }
    pub(super) fn paint_compare(&self, k: &Kit, g: &Geo) {
        let Some(x) = &self.compare else { return };
        let (c, t) = (k.c, k.t);
        let left = if self.tree.is_some() { tree::WIDE } else { 0.0 };
        let all = rect(left, paint::TOP, self.w - left, self.h - paint::TOP - 22.0);
        c.fill(all, t.back.a(1.0));
        k.hot(all, Hit::PaletteStay);
        let half = ((all.w - 34.0) / 2.0).floor();
        let (l, r) = (all.x, all.x + half + 34.0);
        c.text(&self.sheet().title, rect(l + 16.0, all.y, half - 20.0, 30.0), medium(12.5), t.strong, Align::Left);
        c.text(&format!("{}, {} different", x.name, if x.hunks.len() == 1 { "1 place".into() } else { format!("{} places", x.hunks.len()) }), rect(r + 12.0, all.y, half - 60.0, 30.0), medium(12.5), t.strong, Align::Left);
        k.button(sign::CLOSE, rect(self.w - 34.0, all.y + 3.0, 26.0, 24.0), Font(Face::Icon, 9.0, 400), false, Hit::CompareShut);
        let body = rect(all.x, all.y + 32.0, all.w, all.h - 34.0);
        let (gone, new) = (t.bad.a(if t.dark { 0.20 } else { 0.14 }), t.good.a(if t.dark { 0.20 } else { 0.16 }));
        let num = Font(Face::Mono, (g.font.1 * 0.82).round(), 400);
        let digits = x.rows.len().to_string().len().max(3) as f32 * g.adv * 0.86 + 14.0;
        let a = self.sheet().text();
        c.clipped(body, || {
            let from = (x.scroll / g.high) as usize;
            let mut said = usize::MAX;
            for (n, (i, j, h)) in x.rows.iter().enumerate().skip(from) {
                let y = body.y + n as f32 * g.high - x.scroll;
                if y > body.bottom() { break; }
                for (side, line, text, ink) in [(l, i, a, new), (r, j, &x.other, gone)] {
                    let b = rect(side, y, half, g.high);
                    if h.is_some() { c.fill(b, if line.is_some() { ink } else { t.strong.a(0.03) }); }
                    let Some(line) = line else { continue };
                    c.text(&(line + 1).to_string(), rect(side, y, digits - 8.0, g.high), num, t.ash.a(0.7), Align::Right);
                    let s: String = text.slice(text.line(*line)).chars().take(400).collect();
                    c.clipped(rect(side + digits, y, half - digits, g.high), || c.row(&row(&shown(s), g.font, g.tab, &[]), side + digits, (y * self.scale).round() / self.scale, t.text));
                }
                if let Some(h) = h && *h != said { said = *h; let b = rect(l + half + 5.0, y.max(body.y), 24.0, g.high.max(18.0)); k.button("\u{E72B}", b, Font(Face::Icon, 10.0, 400), true, Hit::Take(*h)); }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn way(a: &str, b: &str) -> Vec<(Range<usize>, Range<usize>)> { let f = |s: &str| s.chars().map(|c| c as u64).collect::<Vec<_>>(); hunks(&f(a), &f(b)).into_iter().map(|h| (h.a, h.b)).collect() }
    #[test]
    fn finds_what_is_different() {
        assert!(way("abc", "abc").is_empty() && way("", "").is_empty());
        assert_eq!(way("abcd", "abxd"), [(2..3, 2..3)]);
        assert_eq!(way("abcd", "abd"), [(2..3, 2..2)]);
        assert_eq!(way("abd", "abcd"), [(2..2, 2..3)]);
        assert_eq!(way("", "ab"), [(0..0, 0..2)]);
        assert_eq!(way("ab", ""), [(0..2, 0..0)]);
        assert_eq!(way("a1b2c", "aXbYYc"), [(1..2, 1..2), (3..4, 3..5)]);
        // Whatever comes: with the differences put in, the left text is the right one
        let mut d = crate::monkey::Dice(7);
        for _ in 0..400 {
            let mut some = |n: usize| -> Vec<u64> { (0..d.roll(n)).map(|_| d.roll(5) as u64).collect() };
            let (a, b) = (some(30), some(30));
            let (mut out, mut at): (Vec<u64>, usize) = (vec![], 0);
            for h in hunks(&a, &b) { out.extend(&a[at..h.a.start]); out.extend(&b[h.b.clone()]); at = h.a.end; assert!(!h.a.is_empty() || !h.b.is_empty()); }
            out.extend(&a[at..]);
            assert_eq!(out, b, "{a:?} {b:?}");
        }
        let r = rows(&[Hunk { a: 1..2, b: 1..3 }], 3);
        assert_eq!(r, [(Some(0), Some(0), None), (Some(1), Some(1), Some(0)), (None, Some(2), Some(0)), (Some(2), Some(3), None)]);
    }
}
