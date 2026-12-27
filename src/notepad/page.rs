//! Markdown as a page beside the text. Both scroll together.
use super::{paint::Kit, *};
use crate::ui::draw::{BOLD, CODE, ITALIC, LINK, STRIKE};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Block { Head(u8, String), Para(String), /** How deep, what stands before it, and whether it is done. */ Item(usize, String, Option<bool>, String), Quote(String), Code(String), Rule, Table(Vec<Vec<String>>), Image(String, String) }
/// The blocks of a text, each with the line it begins in.
pub fn blocks(t: &str) -> Vec<(usize, Block)> {
    let l: Vec<&str> = t.lines().collect();
    let (mut out, mut i): (Vec<(usize, Block)>, usize) = (vec![], 0);
    // A head with facts about the page is for programs
    if l.first() == Some(&"---") && let Some(e) = l.iter().skip(1).position(|x| *x == "---") { i = e + 2; }
    let item = |s: &str| -> Option<(usize, String, Option<bool>, String)> {
        let deep = s.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>() / 2;
        let r = s.trim_start();
        let (mark, rest) = if let Some(x) = r.strip_prefix("- ").or(r.strip_prefix("* ")).or(r.strip_prefix("+ ")) { ("\u{2022}".to_string(), x) } else { let n = r.bytes().take_while(u8::is_ascii_digit).count(); if n == 0 || n > 9 { return None; } let x = r[n..].strip_prefix(". ").or(r[n..].strip_prefix(") "))?; (format!("{}.", &r[..n]), x) };
        let (tick, rest) = match rest.get(..4).map(str::to_lowercase).as_deref() { Some("[ ] ") => (Some(false), &rest[4..]), Some("[x] ") => (Some(true), &rest[4..]), _ => (None, rest) };
        Some((deep, mark, tick, rest.trim().to_string()))
    };
    let rule = |s: &str| { let s: String = s.chars().filter(|c| !c.is_whitespace()).collect(); s.len() >= 3 && ["-", "*", "_"].iter().any(|c| s.chars().all(|x| c.starts_with(x))) };
    let cells = |s: &str| -> Vec<String> { s.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect() };
    let bar = |s: &str| s.contains('-') && s.contains('|') && s.chars().all(|c| matches!(c, '-' | '|' | ':' | ' '));
    while i < l.len() {
        let (s, from) = (l[i], i);
        let r = s.trim();
        i += 1;
        if r.is_empty() { continue; }
        if let Some(f) = ["```", "~~~"].into_iter().find(|f| r.starts_with(f)) { let mut b = vec![]; while i < l.len() && !l[i].trim_start().starts_with(f) { b.push(l[i]); i += 1; } i += 1; out.push((from, Block::Code(b.join("\n")))); continue; }
        let n = r.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&n) && r[n..].starts_with(' ') { out.push((from, Block::Head(n as u8, r[n..].trim().trim_end_matches('#').trim().into()))); continue; }
        if rule(r) { out.push((from, Block::Rule)); continue; }
        if let Some((d, m, t, mut x)) = item(s) { while i < l.len() && l[i].starts_with("  ") && !l[i].trim().is_empty() && item(l[i]).is_none() { x += " "; x += l[i].trim(); i += 1; } out.push((from, Block::Item(d, m, t, x))); continue; }
        if let Some(q) = r.strip_prefix('>') { let mut x = vec![q.trim()]; while i < l.len() && let Some(q) = l[i].trim().strip_prefix('>') { x.push(q.trim()); i += 1; } out.push((from, Block::Quote(x.join("\n")))); continue; }
        if i < l.len() && r.contains('|') && bar(l[i]) { let mut rows = vec![cells(r)]; i += 1; while i < l.len() && l[i].contains('|') { rows.push(cells(l[i])); i += 1; } out.push((from, Block::Table(rows))); continue; }
        if let Some(x) = r.strip_prefix("![").and_then(|x| x.strip_suffix(')')) && let Some((alt, src)) = x.split_once("](") { out.push((from, Block::Image(src.split(' ').next().unwrap_or("").into(), alt.into()))); continue; }
        // Lines that follow each other are one paragraph. Two spaces at the end begin a new line
        let mut x = r.to_string();
        let mut last = s;
        while i < l.len() && !l[i].trim().is_empty() && !l[i].trim_start().starts_with(['#', '>']) && !l[i].trim_start().starts_with("```") && item(l[i]).is_none() && !rule(l[i]) { x += if last.ends_with("  ") || last.ends_with('\\') { "\n" } else { " " }; last = l[i]; x += l[i].trim(); i += 1; }
        // Tags of HTML say nothing on a page like this one
        let plain = untagged(&x);
        if !plain.trim().is_empty() { out.push((from, Block::Para(plain.trim().into()))); }
    }
    out
}
fn untagged(s: &str) -> String { let (mut out, mut rest) = (String::new(), s); while let Some(a) = rest.find('<') { out.push_str(&rest[..a]); let next = rest[a + 1..].chars().next(); match rest[a..].find('>').filter(|_| next.is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!') && !rest[a + 1..].starts_with("http")) { Some(b) => rest = &rest[a + b + 1..], None => { out.push('<'); rest = &rest[a + 1..]; } } } out + rest }
/// Text without its signs, and which parts of it are bold and so on. Counted in halves of UTF-16.
pub fn spans(s: &str) -> (String, Vec<(u32, u32, u8)>) {
    fn put(x: &str, style: u8, o: &mut (String, u32, Vec<(u32, u32, u8)>)) { let n = view::units(x); if n > 0 { if style != 0 { o.2.push((o.1, n, style)); } o.0.push_str(x); o.1 += n; } }
    fn go(s: &str, style: u8, o: &mut (String, u32, Vec<(u32, u32, u8)>)) {
        let (mut plain, mut i) = (0, 0);
        while i < s.len() {
            let r = &s[i..];
            let c = r.chars().next().unwrap();
            let left = s[..i].chars().next_back();
            if c == '\\' && r.chars().nth(1).is_some_and(|c| c.is_ascii_punctuation()) { put(&s[plain..i], style, o); plain = i + 1; i += 2; continue; }
            let pair = |m: &str| -> Option<usize> { let x = r.strip_prefix(m)?; if x.starts_with(char::is_whitespace) { return None; } let e = x.char_indices().filter(|(e, _)| x[*e..].starts_with(m)).find(|(e, _)| *e > 0 && !x[..*e].ends_with(char::is_whitespace) && !(m == "**" && x[e + 2..].starts_with('*')) && (m != "_" || !x[e + 1..].starts_with(char::is_alphanumeric)))?.0; Some(e) };
            let hit = if c == '`' { let n = r.bytes().take_while(|b| *b == b'`').count(); r[n..].find(&r[..n]).map(|e| (n, e, CODE)) }
                else if let Some(e) = pair("**").or_else(|| pair("__")) { Some((2, e, BOLD)) }
                else if let Some(e) = pair("~~") { Some((2, e, STRIKE)) }
                else if c == '*' || c == '_' && !left.is_some_and(char::is_alphanumeric) { pair(&c.to_string()).map(|e| (1, e, ITALIC)) } else { None };
            if let Some((n, e, st)) = hit {
                put(&s[plain..i], style, o);
                let inner = &r[n..n + e];
                if st == CODE { put(inner, style | st, o); } else { go(inner, style | st, o); }
                i += 2 * n + e;
                plain = i;
                continue;
            }
            let img = r.starts_with("![");
            if (c == '[' || img) && let Some(e) = r.find("](") && !r[1..e].contains('\n') && let Some(z) = r[e..].find(')') {
                put(&s[plain..i], style, o);
                put(&r[1 + img as usize..e], style | LINK, o);
                i += e + z + 1;
                plain = i;
                continue;
            }
            i += c.len_utf8();
        }
        put(&s[plain..], style, o);
    }
    let mut o = (String::new(), 0, vec![]);
    go(s, 0, &mut o);
    (o.0, o.2)
}
enum Look { Text(Rc<Rich>, f32, Color), Mark(String, Option<bool>), Rule, Code(Rc<Rich>), Quote(Rc<Rich>), Table(Vec<f32>, Vec<(f32, Vec<Rc<Rich>>)>), Image(Rc<Image>, f32, f32) }
struct Laid { line: usize, y: f32, h: f32, x: f32, look: Vec<Look>, head: u8 }
pub struct Page { of: (u64, u64, u32, bool), list: Vec<Laid>, tall: f32, kept: HashMap<u64, Rc<Rich>>, pictures: HashMap<PathBuf, Option<Rc<Image>>> }

impl Notepad {
    pub(super) fn page_turn(&mut self) { if self.page.take().is_none() { if !self.marks() { return self.say("The page is for Markdown"); } self.page = Some(Page { of: (0, 0, 0, false), list: vec![], tall: 0.0, kept: HashMap::new(), pictures: HashMap::new() }); } self.see(false); }
    fn marks(&self) -> bool { code::LANGS[self.sheet().doc.lang].name == "Markdown" }
    /// How wide the page is. 0: there is none.
    pub(super) fn page_wide(&self) -> f32 { if self.page.is_some() && self.compare.is_none() && self.w > 520.0 && self.sheets.get(self.at).is_some_and(|_| self.marks()) { let left = if self.tree.is_some() { tree::WIDE } else { 0.0 }; ((self.w - left) / 2.0).floor() } else { 0.0 } }
    /// Sets the page again if the text, the width or the light is another one.
    pub(super) fn page_lay(&mut self) {
        let w = self.page_wide();
        if w <= 0.0 { return; }
        let t = theme();
        let s = self.sheet();
        let of = (s.id, s.doc.version, w.to_bits(), t.dark);
        if self.page.as_ref().is_none_or(|p| p.of == of) { return; }
        if s.text().len() > 2 << 20 { self.page = None; return self.say("This text is too long for a page"); }
        let dir = s.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
        let src = s.text().slice(0..s.text().len());
        let Some(p) = &mut self.page else { return };
        let old = std::mem::take(&mut p.kept);
        let mut kept: HashMap<u64, Rc<Rich>> = HashMap::new();
        let mut rich = |s: &str, f: Font, w: f32| -> Rc<Rich> {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            (s, f.1.to_bits(), f.2, w.to_bits(), t.dark, f.0 == Face::Mono).hash(&mut h);
            let k = h.finish();
            // Only what has changed is set anew
            let r = old.get(&k).cloned().unwrap_or_else(|| { let (x, l) = if f.0 == Face::Mono { (s.to_string(), vec![]) } else { spans(s) }; Rc::new(Rich::new(&x, f, w, &l, t.ring.seen(t.back, 4.5))) });
            kept.insert(k, r.clone());
            r
        };
        let room = w - 64.0;
        let (mut list, mut y) = (vec![], 14.0);
        for (line, b) in blocks(&src) {
            let (mut x, mut look, mut head, h);
            (x, head) = (0.0, 0);
            match b {
                Block::Head(n, s) => { let f = Font(Face::Text, [27.0, 21.5, 17.5, 15.5, 14.5, 14.0][n as usize - 1], 650); if y > 20.0 { y += [16.0, 14.0, 10.0, 6.0, 4.0, 4.0][n as usize - 1]; } let r = rich(&s, f, room); h = r.h + if n < 3 { 9.0 } else { 0.0 }; head = n; look = vec![Look::Text(r, 0.0, t.strong)]; }
                Block::Para(s) => { let r = rich(&s, text(14.5), room); h = r.h; look = vec![Look::Text(r, 0.0, t.text)]; }
                Block::Item(d, m, tick, s) => { x = 24.0 + d.min(6) as f32 * 22.0; let r = rich(&s, text(14.5), room - x); h = r.h - 5.0; look = vec![Look::Mark(m, tick), Look::Text(r, 0.0, if tick == Some(true) { t.ash } else { t.text })]; }
                Block::Quote(s) => { x = 18.0; let r = rich(&s, text(14.5), room - 24.0); h = r.h; look = vec![Look::Quote(r)]; }
                Block::Code(s) => { let r = rich(&s, Font(Face::Mono, 12.5, 400), 4000.0); h = r.h + 22.0; look = vec![Look::Code(r)]; }
                Block::Rule => { h = 14.0; look = vec![Look::Rule]; }
                Block::Table(rows) => {
                    let n = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                    // Each column as wide as it wants to be, and all smaller if that is too much
                    let mut ws: Vec<f32> = (0..n).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| width(&spans(s).0, medium(13.5))).fold(30.0, f32::max).min(420.0) + 20.0).collect();
                    let sum: f32 = ws.iter().sum();
                    if sum > room { for w in &mut ws { *w *= room / sum; } }
                    let mut at = 0.0;
                    let l = rows.iter().enumerate().map(|(i, r)| { let c: Vec<Rc<Rich>> = r.iter().take(n).enumerate().map(|(c, s)| rich(s, if i == 0 { medium(13.5) } else { text(13.5) }, ws[c] - 18.0)).collect(); let y = at; at += c.iter().map(|r| r.h).fold(18.0, f32::max) + 12.0; (y, c) }).collect();
                    h = at;
                    look = vec![Look::Table(ws, l)];
                }
                Block::Image(src, alt) => {
                    let i = dir.as_ref().filter(|_| !src.contains("://")).map(|d| d.join(src.replace("%20", " "))).and_then(|f| p.pictures.entry(f.clone()).or_insert_with(|| { let q = crate::viewer::picture::read(&f).ok()?.film.into_iter().next()?.0; let k = (1200.0 / q.w.max(q.h) as f32).min(1.0); let q = if k < 1.0 { crate::viewer::picture::smaller((q.w, q.h, &q.data), (q.w as f32 * k) as u32, (q.h as f32 * k) as u32)? } else { q }; Some(Rc::new(Image::new(q.w, q.h, q.data))) }).clone());
                    match i { Some(i) => { let k = (room / i.w as f32).min(1.0); let (iw, ih) = (i.w as f32 * k, i.h as f32 * k); h = ih; look = vec![Look::Image(i, iw, ih)]; } None => { let r = rich(&format!("*{}*", if alt.is_empty() { &src } else { &alt }), text(13.0), room); h = r.h; look = vec![Look::Text(r, 0.0, t.ash)]; } }
                }
            }
            look.shrink_to_fit();
            list.push(Laid { line, y, h, x, look, head });
            y += h + 12.0;
        }
        (p.of, p.list, p.tall, p.kept) = (of, list, y + 40.0, kept);
    }
    /// How far down the page is, for the line at the top of the text.
    fn page_off(&self, p: &Page, g: &Geo, room: f32) -> f32 {
        let s = self.sheet();
        let line = s.top as f32 + s.off / g.high.max(1.0);
        // At its end the page is at its end as well
        let (at, part) = s.part(g);
        if part >= 1.0 { return 0.0; }
        let n = p.list.partition_point(|l| l.line as f32 <= line);
        let y = if n == 0 { 0.0 } else { let a = &p.list[n - 1]; let (next, ny) = p.list.get(n).map_or((s.text().lines() as f32, p.tall), |b| (b.line as f32, b.y)); a.y + (ny - a.y) * ((line - a.line as f32) / (next - a.line as f32).max(1.0)).clamp(0.0, 1.0) };
        let most = (p.tall - room).max(0.0);
        let near = ((at as f32 - 0.85) / 0.15).clamp(0.0, 1.0);
        (y.min(most) * (1.0 - near) + most * near).clamp(0.0, most)
    }
    pub(super) fn page_press(&mut self, line: usize) { let t = self.sheet().text(); let at = t.start(line.min(t.lines() - 1)); self.sheet_mut().doc.one(at, at); self.see(true); }
    pub(super) fn paint_page(&self, k: &Kit, g: &Geo) {
        let (Some(p), w) = (&self.page, self.page_wide()) else { return };
        if w <= 0.0 { return; }
        let (c, t) = (k.c, k.t);
        let r = rect(self.w - w, paint::TOP, w, g.body.bottom() - paint::TOP);
        c.fill(rect(r.x, r.y + 6.0, 1.0, r.h - 12.0), t.line);
        k.hot(r, Hit::PaletteStay);
        let off = self.page_off(p, g, r.h);
        let x = r.x + 30.0;
        let room = w - 64.0;
        c.clipped(r, || for l in &p.list {
            let y = r.y + l.y - off;
            if y + l.h < r.y { continue; }
            if y > r.bottom() { break; }
            let lx = x + l.x;
            for a in &l.look { match a {
                Look::Text(r, dy, ink) => c.rich(r, lx, y + dy, *ink),
                Look::Mark(m, tick) => match tick { Some(on) => { let b = rect(lx - 21.0, y + 3.0, 14.0, 14.0); if *on { c.round(b, 4.0, t.accent); c.glyph(sign::CHECK, b, 9.0, t.on_accent); } else { c.edge(b, 4.0, t.ash, 1.2); } } None => c.text(m, rect(lx - 42.0, y - 0.5, 32.0, 21.0), text(14.0), t.ash, Align::Right) },
                Look::Rule => c.fill(rect(x, y + 6.0, room, 1.0), t.faint),
                Look::Quote(q) => { c.round(rect(x, y - 2.0, 3.0, l.h + 4.0), 1.5, t.faint); c.rich(q, lx, y, t.ash); }
                Look::Code(q) => { let b = rect(x, y, room, l.h); c.round(b, k.round(8.0), t.card); c.clipped(b.inset(4.0), || c.rich(q, x + 14.0, y + 11.0, t.text)); }
                Look::Table(ws, rows) => for (n, (ry, cells)) in rows.iter().enumerate() {
                    let mut cx = x;
                    if n > 0 { c.fill(rect(x, y + ry, ws.iter().sum(), 1.0), if n == 1 { t.ash } else { t.line }); }
                    for (r, w) in cells.iter().zip(ws) { c.rich(r, cx + 6.0, y + ry + 6.0, if n == 0 { t.strong } else { t.text }); cx += w; }
                },
                Look::Image(i, iw, ih) => c.image(i, rect(x, y, *iw, *ih), k.round(6.0), 1.0),
            } }
            if (1..3).contains(&l.head) { c.fill(rect(x, y + l.h - 2.0, room, 1.0), t.line); }
            k.hot(rect(r.x, y.max(r.y), w, (y + l.h).min(r.bottom()) - y.max(r.y)), Hit::PageLine(l.line));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_blocks() {
        let t = "---\ntitle: x\n---\n# Head #\nsome words\nmore of them  \nnew line\n\n- one\n  goes on\n  - [x] two\n1. three\n> said\n> twice\n\n```rust\nfn x() {}\n# no head\n```\n| a | b |\n|---|:-:|\n| 1 | 2 |\n\n***\n![alt](a%20b.png)\n<p align=\"center\">in tags</p>\n";
        assert_eq!(blocks(t), [
            (3, Block::Head(1, "Head".into())), (4, Block::Para("some words more of them\nnew line".into())), (8, Block::Item(0, "\u{2022}".into(), None, "one goes on".into())), (10, Block::Item(1, "\u{2022}".into(), Some(true), "two".into())), (11, Block::Item(0, "1.".into(), None, "three".into())),
            (12, Block::Quote("said\ntwice".into())), (15, Block::Code("fn x() {}\n# no head".into())), (19, Block::Table(vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]])), (23, Block::Rule), (24, Block::Image("a%20b.png".into(), "alt".into())), (25, Block::Para("in tags".into())),
        ]);
        for odd in ["", "\n\n", "```", "#", "- ", "|", "> ", "![](", "---\nx", "1.", "**", "<"] { blocks(odd); spans(odd); }
    }
    #[test]
    fn reads_what_is_in_a_line() {
        let s = |x: &str| spans(x);
        assert_eq!(s("a **b** *c* `d*e*` ~~f~~"), ("a b c d*e* f".into(), vec![(2, 1, BOLD), (4, 1, ITALIC), (6, 4, CODE), (11, 1, STRIKE)]));
        assert_eq!(s("**bold and *both***"), ("bold and both".into(), vec![(0, 9, BOLD), (9, 4, BOLD | ITALIC)]));
        assert_eq!(s("see [the page](https://x.y) \\*now\\*"), ("see the page *now*".into(), vec![(4, 8, LINK)]));
        assert_eq!(s("snake_case_name 2 * 3 * 4"), ("snake_case_name 2 * 3 * 4".into(), vec![]));
        assert_eq!(s("\u{1F600} **x**"), ("\u{1F600} x".into(), vec![(3, 1, BOLD)]), "counted as Windows does");
    }
}
