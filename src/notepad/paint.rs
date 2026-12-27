//! How Notepad looks.
use super::{*, code::{Ink, LANGS}, view::{PALE, Rows, shown, units}};
use crate::ui::Theme;
use std::cell::RefCell;

pub const TOP: f32 = 31.0; // words and tabs
const FOOT: f32 = 22.0;
const BAR: f32 = 34.0; // searching, one row of it
const NEWS: f32 = 30.0;
const SCROLL: f32 = 12.0;
const TAB: f32 = 56.0; // no tab is narrower
const MAP: f32 = 92.0;
const STEP: f32 = 2.5; // one line on the map

pub(super) struct Kit<'a> { pub(super) c: &'a Canvas<'a>, pub(super) t: Theme, hots: RefCell<Vec<(Rect, Hit)>>, hover: Option<Hit> }
impl Kit<'_> {
    pub(super) fn round(&self, v: f32) -> f32 { v * self.t.corner / 14.0 }
    pub(super) fn hot(&self, r: Rect, h: Hit) { self.hots.borrow_mut().push((r, h)); }
    pub(super) fn over(&self, h: Hit) -> bool { self.hover == Some(h) }
    fn say(&self, s: &str, r: Rect, f: Font, c: Color) { self.c.text(s, r, f, c, Align::Left) }
    pub(super) fn button(&self, s: &str, r: Rect, f: Font, lit: bool, h: Hit) {
        if self.over(h) { self.c.round(r, self.round(7.0), self.t.over()); } else if lit { self.c.round(r, self.round(7.0), self.t.raised); }
        self.c.text(s, r, f, if lit || self.over(h) { self.t.strong } else { self.t.ash }, Align::Center);
        self.hot(r, h);
    }
    /// Words that can be pressed, as wide as they are.
    fn word(&self, s: &str, x: f32, y: f32, h: f32, f: Font, hit: Hit) -> f32 { let w = width(s, f) + 16.0; self.button(s, rect(x, y, w, h), f, false, hit); w }
}

/// Colours of code, bright on black and dark on white. A test sees to it that all of them can be read.
pub fn ink(t: &Theme, i: Ink) -> Color {
    if let Some([word, kind, call, string, number, tag]) = crate::ui::themes::code(t) {
        return match i {
            Ink::Plain => t.text, Ink::Comment => t.ash, Ink::Sign => t.ash.mix(t.text, 0.5), Ink::Word => word, Ink::Type | Ink::Prop | Ink::Attr => kind, Ink::Call | Ink::Link => call, Ink::Str => string, Ink::Escape | Ink::Number | Ink::Const => number, Ink::Tag => tag, Ink::Head => t.accent, Ink::Added => t.good, Ink::Removed => t.bad,
        };
    }
    let k = |dark: u32, light: u32| Color(if t.dark { dark } else { light }, 1.0);
    match i {
        Ink::Plain => t.text, Ink::Comment => k(0x7F8790, 0x646C75), Ink::Str => k(0x9CCB86, 0x22703A), Ink::Escape => k(0x56C8D8, 0x0B6A7D), Ink::Number | Ink::Const => k(0xF2A272, 0xA8420B),
        Ink::Word => k(0xC49BFF, 0x7A3EB8), Ink::Type => k(0x6CC7F5, 0x0B649E), Ink::Call | Ink::Link => k(0x7AB0FF, 0x2456C4), Ink::Sign => k(0x9DA5B0, 0x545C66), Ink::Attr => k(0xE3C065, 0x7D5700),
        Ink::Tag | Ink::Removed => k(0xF07E86, 0xB02C38), Ink::Prop => k(0x8FD3E8, 0x0F6070), Ink::Head => k(0xFF8A4A, 0xB0430A), Ink::Added => k(0x7FCF8F, 0x1C7237),
    }
}

/// A line that can be seen.
struct Seen { n: usize, b: Range<usize>, rows: Rc<Rows>, y: f32, inks: Rc<Vec<(u32, Ink)>> }

impl Notepad {
    fn below_tabs(&self) -> f32 { TOP + if self.sheet().news.is_some() { NEWS } else { 0.0 } }
    fn strip_high(&self) -> f32 { match self.strip { None => 0.0, Some(Strip::Replace) => 2.0 * BAR - 4.0, _ => BAR } }
    fn map_wide(&self) -> f32 { if cfg().notepad.map && self.w > 480.0 { MAP } else { 0.0 } }
    /// Where the part with the text ends: at the map, at the page, or at the window.
    pub fn text_end(&self) -> f32 { self.w - self.page_wide() - self.map_wide() }
    /// The first line on the map, how many there are, and the place of the map.
    fn map_from(&self, g: &Geo) -> (usize, usize, Rect) {
        let r = rect(self.text_end(), g.body.y, MAP, g.body.h);
        let (all, fit) = (self.sheet().text().lines(), (r.h / STEP) as usize);
        let (at, part) = self.sheet().part(g);
        (if all > fit && part < 1.0 { ((all - fit) as f64 * at) as usize } else { 0 }, fit.min(all), r)
    }
    /// A press on the map: which part of the text comes to the middle.
    pub fn map_part(&self, y: f32) -> f64 { let g = self.geo(); let (from, _, r) = self.map_from(&g); let all = self.sheet().text().lines() as f64; let rows = (g.body.h / g.high) as f64; ((from as f64 + ((y - r.y) / STEP) as f64 - rows / 2.0) / (all - rows).max(1.0)).clamp(0.0, 1.0) }
    /// Where the text stands, and how large.
    pub fn geo(&self) -> Geo {
        let font = Font(Face::Mono, self.letters() as f32, 400);
        let (adv, high) = cell(font);
        let Some(s) = self.sheets.get(self.at) else { return Geo { font, adv, high, tab: 4, wrap: None, body: rect(0.0, 0.0, 1.0, 1.0) } };
        let gutter = if self.numbers() { (s.text().lines().to_string().len().max(2)) as f32 * adv * 0.86 + 26.0 } else { 12.0 };
        let y = self.below_tabs() + 4.0;
        let gutter = gutter + if self.tree.is_some() { super::tree::WIDE } else { 0.0 };
        let body = rect(gutter, y, (self.text_end() - gutter - SCROLL - 4.0).max(40.0), (self.h - y - FOOT - self.strip_high()).max(high));
        Geo { font, adv, high, tab: s.doc.indent.size, wrap: self.wraps().then(|| (body.w / adv).floor().max(4.0)), body }
    }
    fn seen(&mut self, g: &Geo) -> Vec<Seen> {
        let s = self.sheet_mut();
        s.fresh(g);
        let mut l = vec![];
        let (mut y, mut n) = (g.body.y - s.off, s.top);
        let mut at = s.text().start(n);
        while y < g.body.bottom() && n < s.text().lines() {
            let (b, rows) = (s.text().body(at), s.rows(n, g));
            let high = if g.wrap.is_some() { rows.starts.len() as f32 * g.high } else { g.high };
            l.push(Seen { n, b, rows, y, inks: s.inks(n) });
            at = s.text().after_line(at);
            y += high; n += 1;
        }
        // Further down than anybody has read
        if s.last_mark().0 + 1 < s.top / 256 { self.ink_rest(); }
        l
    }

    pub fn paint(&mut self) {
        if self.surface.w == 0 || self.sheets.is_empty() { return; }
        // The text became another one while it was compared
        if self.compare.as_ref().is_some_and(|c| c.of != (self.sheet().id, self.sheet().doc.version)) && let Some(c) = self.compare.take() { return self.compare_with(c.name, c.other); }
        let (t, g) = (theme(), self.geo());
        let ready = self.can_write();
        let seen = if ready { self.seen(&g) } else { vec![] };
        // The lines of the map with their colours. Of a line only the beginning is on it
        let map: Vec<Vec<(f32, f32, Ink)>> = if ready && self.map_wide() > 0.0 {
            let (from, many, _) = self.map_from(&g);
            let tab = g.tab.max(1) as f32;
            (from..from + many).map(|n| {
                let s = self.sheet_mut();
                let b = s.text().line(n);
                if b.len() > PALE { return vec![]; }
                let head = s.text().slice(b.start..s.text().whole((b.start + 160).min(b.end)));
                let inks = s.inks(n);
                let (mut out, mut x, mut i): (Vec<(f32, f32, Ink)>, f32, usize) = (vec![], 0.0, 0);
                for (at, ch) in head.char_indices() {
                    while i < inks.len() && inks[i].0 as usize <= at { i += 1; }
                    let w = if ch == '\t' { tab } else { 1.0 };
                    if !ch.is_whitespace() { let ink = inks.get(i).map_or(Ink::Plain, |x| x.1); match out.last_mut() { Some(l) if l.2 == ink && (l.0 + l.1 - x).abs() < 0.1 => l.1 += w, _ => out.push((x, w, ink)) } }
                    x += w;
                    if x > 100.0 { break; }
                }
                out
            }).collect()
        } else { vec![] };
        self.page_lay();
        let pair = if ready && self.sheet().code() && !self.sheet().doc.sel().any() { self.sheet_mut().partner() } else { None };
        let (hots, carets, wide) = (RefCell::new(vec![]), RefCell::new(vec![]), std::cell::Cell::new(0.0f32));
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            c.fill(rect(0.0, 0.0, self.w, self.h), t.back.a(1.0 / t.back.1.max(0.01)));
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover };
            if ready { self.paint_text(&k, &g, &seen, pair, &carets, &wide); self.paint_bars(&k, &g); if !map.is_empty() { self.paint_map(&k, &g, &map); } self.paint_page(&k, &g); } else { self.paint_empty(&k, &g); }
            self.paint_tree(&k);
            if ready { self.paint_compare(&k, &g); }
            self.paint_news(&k);
            self.paint_strip(&k);
            self.paint_foot(&k);
            self.paint_top(&k);
            if self.palette.is_some() || self.compare.is_some() { carets.borrow_mut().clear(); }
            self.paint_palette(&k);
            if self.ask.is_some() { k.hots.borrow_mut().clear(); carets.borrow_mut().clear(); self.paint_ask(&k); }
            hots.replace(k.hots.into_inner());
        });
        self.hots = hots.into_inner();
        self.carets = carets.into_inner();
        let s = self.sheet_mut();
        // Grows with what comes into view, and begins again at the top of another place
        s.wide = if s.left > 0.0 { s.wide.max(wide.get()) } else { wide.get() };
        if self.typing.is_some() { self.carets.clear(); }
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); self.show_carets(dc); ReleaseDC(Some(self.me), dc); }
    }
    /// The carets are no part of the picture, so that blinking draws nothing but them.
    pub fn show_carets(&self, dc: HDC) {
        if self.carets.is_empty() { return; }
        let on = self.lit && self.active && self.ask.is_none();
        let c = theme().strong;
        unsafe {
            let b = CreateSolidBrush(COLORREF((c.0 & 255) << 16 | (c.0 & 0xFF00) | c.0 >> 16 & 255));
            for r in &self.carets { if on { FillRect(dc, r, b); } else { self.surface.stamp_to(dc, r); } }
            let _ = DeleteObject(b.into());
        }
    }

    fn paint_text(&self, k: &Kit, g: &Geo, seen: &[Seen], pair: Option<(usize, usize)>, carets: &RefCell<Vec<RECT>>, wide: &std::cell::Cell<f32>) {
        let (c, t, s) = (k.c, k.t, self.sheet());
        let d = &s.doc;
        let finder = if self.searches() && self.wrong.is_none() { Finder::new(&self.query()).ok() } else {
            // The same word elsewhere shows as well
            let m = d.sel();
            (d.sels.len() == 1 && m.any() && m.r().len() < 100 && d.text.word_at(m.a()) == m.r()).then(|| Finder::new(&Query { what: d.text.slice(m.r()), case: true, whole: true, pattern: false }).ok()).flatten().filter(|_| d.text.char(m.a()).is_some_and(|c| c.is_alphanumeric()))
        };
        let (mark, hit) = (t.accent.mix(if t.dark { Color(0x4A90FF, 1.0) } else { Color(0x2F6FE0, 1.0) }, 0.75).a(if t.dark { 0.36 } else { 0.24 }), t.ring.a(if t.dark { 0.3 } else { 0.26 }));
        let main = d.text.line_of(d.sel().at);
        let one = d.sels.len() == 1 && !d.sel().any();
        let low = g.body.bottom();
        // Numbers
        if self.numbers() {
            let f = Font(Face::Mono, (g.font.1 * 0.86 * 4.0).round() / 4.0, 400);
            let side = if self.tree.is_some() { super::tree::WIDE } else { 0.0 };
            c.clipped(rect(side, g.body.y, g.body.x - side - 6.0, g.body.h), || for l in seen { c.text(&(l.n + 1).to_string(), rect(side, l.y, g.body.x - side - 16.0, g.high), f, if l.n == main { t.strong } else { t.ash.a(0.75) }, Align::Right); });
        }
        c.clipped(rect(g.body.x - 4.0, g.body.y, self.text_end() - g.body.x, g.body.h), || for l in seen {
            if one && s.code() && l.n == main { c.fill(rect(g.body.x - 4.0, l.y, self.w, s.height(l.n, g)), t.strong.a(0.045)); }
            let hits: Vec<Range<usize>> = match &finder { Some(f) if f.lines => { let a = self.hits.partition_point(|h| h.end <= l.b.start); self.hits[a..].iter().take_while(|h| h.start < l.b.end).cloned().collect() } Some(f) if l.b.len() < PALE => { let mut h = vec![]; f.each(&d.text.slice(l.b.clone()), |x| { h.push(x.0.start + l.b.start..x.0.end + l.b.start); h.len() < 2000 }); h } _ => vec![] };
            for (n, from) in l.rows.starts.iter().enumerate() {
                let (x, y) = if g.wrap.is_some() { (g.body.x, l.y + n as f32 * g.high) } else { (g.body.x - s.left + l.rows.xs[n], l.y) };
                // Only what can be seen is set
                if y >= low { break; }
                if y + g.high <= g.body.y { continue; }
                if x > self.text_end() { break; }
                if g.wrap.is_none() && l.rows.xs.get(n + 1).is_some_and(|e| g.body.x - s.left + e < 0.0) { continue; }
                let span = s.span(&l.b, &l.rows, n);
                let last = n + 1 == l.rows.starts.len();
                let text = d.text.slice(span.clone());
                let mut inks = vec![];
                let mut p = *from as usize;
                let mut at = 0;
                for (e, i) in &l.inks[l.inks.partition_point(|x| x.0 as usize <= p)..] { let e = (*e as usize).min(*from as usize + text.len()); if e <= p { break; } at += units(&text[p - *from as usize..e - *from as usize]); inks.push((at, ink(&t, *i))); p = e; }
                let row = row(&shown(text.clone()), g.font, g.tab, &inks);
                wide.set(wide.get().max(l.rows.xs.get(n).copied().unwrap_or(0.0) + row.wide));
                let unit = |b: usize| units(&text[..b.clamp(span.start, span.end) - span.start]);
                let boxes = |r: &Range<usize>, color: Color, round: bool| if r.start < span.end && r.end > span.start { for (a, w) in row.boxes(unit(r.start), unit(r.end)) { let b = rect(x + a, y, w, g.high); if round { c.round(b, k.round(4.0), color); } else { c.fill(b, color); } } };
                for h in &hits { boxes(h, hit, true); }
                for m in &d.sels[d.sels.partition_point(|m| m.b() < span.start)..] {
                    if m.a() > span.end { break; }
                    boxes(&m.r(), mark, false);
                    // The line end is marked too
                    if last && m.a() <= span.end && m.b() > span.end { c.fill(rect(x + row.wide, y, g.adv * 0.6, g.high), mark); }
                    if m.at >= span.start && (m.at < span.end || last && m.at == span.end) {
                        let (cx, k) = (x + row.x(unit(m.at)), self.scale);
                        if cx >= g.body.x - 2.0 { let left = (cx * k).round() as i32; carets.borrow_mut().push(RECT { left, top: ((y * k).round() as i32).max((g.body.y * k) as i32), right: left + (1.6 * k).round().max(1.0) as i32, bottom: (((y + g.high) * k).round() as i32).min((low * k) as i32) }); }
                    }
                }
                for p in pair.iter().flat_map(|p| [p.0, p.1]).filter(|p| span.contains(p)) { for (a, w) in row.boxes(unit(p), unit(p + 1)) { c.round(rect(x + a, y + 1.0, w, g.high - 2.0), k.round(4.0), t.strong.a(0.2)); } }
                // On whole pixels the letters are sharp
                c.row(&row, (x * self.scale).round() / self.scale, (y * self.scale).round() / self.scale, t.text);
            }
        });
    }

    fn paint_map(&self, k: &Kit, g: &Geo, map: &[Vec<(f32, f32, Ink)>]) {
        let (from, _, r) = self.map_from(g);
        let (c, t) = (k.c, k.t);
        // The part that the window shows
        let s = self.sheet();
        let y = r.y + (s.top as f32 - from as f32) * STEP;
        let rows = (g.body.h / g.high).min(s.text().lines() as f32);
        c.clipped(r, || {
            c.fill(rect(r.x, y, r.w, rows * STEP), t.strong.a(if k.over(Hit::Map) { 0.12 } else { 0.07 }));
            for (n, l) in map.iter().enumerate() { let ry = r.y + n as f32 * STEP; for (x, w, i) in l { c.fill(rect(r.x + 7.0 + x * 0.8, ry, w * 0.8, STEP - 1.0), ink(&t, *i).a(0.72)); } }
        });
        k.hot(r, Hit::Map);
    }
    // ---- bars
    fn rail(&self, g: &Geo) -> Rect { rect(self.text_end() - SCROLL, g.body.y - 2.0, SCROLL, g.body.h + 2.0) }
    /// The thumb: where it begins and how long it is.
    fn thumb(&self, g: &Geo) -> Option<(f32, f32)> { let (at, part) = self.sheet().part(g); if part >= 1.0 { return None; } let r = self.rail(g); let long = (r.h * part as f32).max(28.0).min(r.h); Some((r.y + (r.h - long) * at as f32, long)) }
    /// Where in the thumb it was taken. Beside it: in its middle, so that it jumps there.
    pub fn bar_grab(&self, at: (f32, f32)) -> f32 { self.thumb(&self.geo()).map_or(0.0, |(y, long)| if at.1 >= y && at.1 < y + long { at.1 - y } else { long / 2.0 }) }
    pub fn bar_part(&self, at: (f32, f32), grab: f32) -> f64 { let g = self.geo(); let r = self.rail(&g); self.thumb(&g).map_or(0.0, |(_, long)| ((at.1 - grab - r.y) / (r.h - long).max(1.0)) as f64) }
    /// How far the text goes for one step of the bar at the bottom.
    pub fn flat_scale(&self) -> f32 { let g = self.geo(); (self.sheet().wide + 3.0 * g.adv) / g.body.w }
    fn paint_bars(&self, k: &Kit, g: &Geo) {
        let (c, t) = (k.c, k.t);
        let held = |u: fn(&Unit) -> bool| self.grip.as_ref().is_some_and(|x| u(&x.unit));
        if let Some((y, long)) = self.thumb(g) {
            let r = self.rail(g);
            // Where the hits are in the whole text
            if self.searches() && !self.hits.is_empty() { let all = self.sheet().text().len().max(1) as f32; let mut last = -9.0; for h in self.hits.iter().step_by((self.hits.len() / 2000).max(1)) { let y = r.y + (h.start as f32 / all * r.h).floor(); if y > last + 1.5 { c.fill(rect(r.right() - 11.0, y, 3.0, 2.0), t.ring); last = y; } } }
            let on = k.over(Hit::Bar) || held(|u| matches!(u, Unit::Bar(_)));
            let w = if on { 7.0 } else { 4.0 };
            c.round(rect(r.right() - 2.0 - w, y + 1.0, w, long - 2.0), w / 2.0, if on { t.ash } else { t.faint });
            k.hot(r, Hit::Bar);
        }
        let s = self.sheet();
        let all = s.wide.max(s.left + g.body.w) + 3.0 * g.adv;
        if g.wrap.is_none() && (s.wide > g.body.w || s.left > 0.0) {
            let on = k.over(Hit::Flat) || held(|u| matches!(u, Unit::Flat(_)));
            let (h, y) = (if on { 6.0 } else { 3.0 }, g.body.bottom());
            c.round(rect(g.body.x + s.left / all * g.body.w, y - 1.0 - h, (g.body.w * g.body.w / all).max(28.0), h), h / 2.0, if on { t.ash } else { t.faint });
            k.hot(rect(g.body.x, y - 8.0, g.body.w, 8.0), Hit::Flat);
        }
    }
    fn paint_empty(&self, k: &Kit, g: &Geo) {
        let s = self.sheet();
        let r = rect(0.0, g.body.y + g.body.h / 2.0 - 40.0, self.w, 24.0);
        if let Some(e) = &s.error { k.c.glyph(sign::WARNING, Rect { y: r.y - 34.0, h: 30.0, ..r }, 24.0, k.t.ash); return k.c.text(e, r, medium(13.0), k.t.strong, Align::Center); }
        // A short file is there before anybody could read this
        if let Some(n) = s.load.filter(|n| *n > 0) { k.c.text(&format!("Opening, {n} %"), r, medium(13.0), k.t.ash, Align::Center); let w = 180.0; let b = rect((self.w - w) / 2.0, r.bottom() + 8.0, w, 3.0); k.c.round(b, 1.5, k.t.faint); k.c.round(Rect { w: w * n as f32 / 100.0, ..b }, 1.5, k.t.ring); }
    }
    fn paint_news(&self, k: &Kit) {
        let Some(n) = self.sheet().news else { return };
        let r = rect(6.0, TOP, self.w - 12.0, NEWS - 2.0);
        k.c.round(r, k.round(8.0), k.t.fold);
        k.c.glyph(sign::WARNING, rect(r.x + 4.0, r.y, 26.0, r.h), 12.0, k.t.warn);
        k.say(match n { News::Changed => "Another program has changed this file.", News::Gone => "This file is not there any more. Saving writes it again." }, rect(r.x + 32.0, r.y, r.w - 220.0, r.h), text(12.5), k.t.strong);
        let f = medium(12.0);
        let mut x = r.right() - 4.0;
        for (s, h) in if n == News::Changed { vec![("Keep mine", Hit::Mine), ("Load it", Hit::Reload)] } else { vec![] } { let w = width(s, f) + 16.0; x -= w; k.button(s, rect(x, r.y + 3.0, w, r.h - 6.0), f, true, h); x -= 5.0; }
    }

    fn paint_top(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        let big = self.full.is_some() || unsafe { IsZoomed(self.me).as_bool() };
        for (n, (s, h)) in [("\u{E8BB}", Hit::Close), (if big { "\u{E923}" } else { "\u{E922}" }, Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = k.over(h);
            if over { c.fill(r, if h == Hit::Close { Color(0xC42B1C, 1.0) } else { t.over() }); }
            c.glyph(s, r, 9.5, if over && h == Hit::Close { Color(0xFFFFFF, 1.0) } else { ink });
            k.hot(r, h);
        }
        let mut x = 5.0;
        for (s, h) in [("File", Hit::File), ("Edit", Hit::Edit), ("View", Hit::View)] { x += k.word(s, x, 4.0, 25.0, medium(12.0), h); }
        x += 5.0;
        let room = w - x - 42.0 * 3.0 - 44.0;
        // More than there is room for: those around the one in front
        let n = self.sheets.len();
        let most = ((room / TAB) as usize).max(1);
        let first = if n > most { self.at.saturating_sub(most / 2).min(n - most) } else { 0 };
        let wide = (room / n.min(most) as f32).min(170.0);
        for (n, s) in self.sheets.iter().enumerate().skip(first).take(most) {
            let r = rect(x, 4.0, wide - 2.0, 25.0);
            let (on, over) = (n == self.at, k.over(Hit::Tab(n)) || k.over(Hit::TabClose(n)));
            if on { c.round(r, k.round(8.0), t.raised); } else if over { c.round(r, k.round(8.0), t.fold); }
            k.hot(r, Hit::Tab(n));
            let dirty = s.doc.dirty() && !(s.path.is_none() && s.text().len() == 0);
            let close = over || on && !dirty && wide > 80.0;
            k.say(&s.title, rect(r.x + 9.0, r.y, r.w - if close || dirty { 31.0 } else { 14.0 }, r.h), medium(12.0), if on { ink } else { t.ash });
            let b = rect(r.right() - 21.0, r.y + 3.5, 18.0, 18.0);
            if close { if k.over(Hit::TabClose(n)) { c.round(b, k.round(6.0), t.faint); } c.glyph(sign::CLOSE, b, 7.5, t.text); k.hot(b, Hit::TabClose(n)); }
            // Not saved yet
            else if dirty { c.round(b.inset(5.5), 4.0, if s.saving { t.faint } else { t.ring }); }
            x += wide;
        }
        k.button("\u{E710}", rect(x, 4.0, 25.0, 25.0), icon(10.0), false, Hit::NewTab);
    }
    fn paint_strip(&self, k: &Kit) {
        let Some(s) = self.strip else { return };
        let (c, t, cf) = (k.c, k.t, cfg());
        let y = self.h - FOOT - self.strip_high() + 3.0;
        let field = |f: &Field, r: Rect, empty: &str, h: Hit| { c.round(r, k.round(7.0), t.fold); if self.wrong.is_some() && h == Hit::What { c.edge(r, k.round(7.0), t.bad, 1.2); } f.draw(c, &t, rect(r.x + 9.0, r.y, r.w - 18.0, r.h), Font(Face::Text, 12.5, 400), empty, self.typing == Some(h) && self.active); k.hot(r, h); };
        let mut x = 6.0;
        if s == Strip::Go {
            k.say("Go to line", rect(x + 6.0, y, 70.0, 26.0), medium(12.0), t.ash);
            field(&self.line, rect(x + 78.0, y, 120.0, 26.0), "", Hit::Line);
            k.say(&format!("of {}", self.sheet().text().lines()), rect(x + 206.0, y, 120.0, 26.0), text(12.0), t.ash);
            return k.button(sign::CLOSE, rect(self.w - 32.0, y, 26.0, 26.0), icon(9.0), false, Hit::Shut);
        }
        for (s, on, h) in [("Aa", cf.notepad.case, Hit::Case), ("|ab|", cf.notepad.whole, Hit::Whole), (".*", cf.notepad.pattern, Hit::Pattern)] { k.button(s, rect(x, y, 28.0, 26.0), medium(12.0), on, h); x += 29.0; }
        x += 3.0;
        let right = self.w - 6.0 - 26.0 * 3.0 - 130.0;
        field(&self.what, rect(x, y, (right - x).max(60.0), 26.0), if cf.notepad.pattern { "Find a pattern" } else { "Find" }, Hit::What);
        let said = if let Some(e) = &self.wrong { e.clone() } else if self.what.is_empty() { String::new() } else if self.waits && self.hits.is_empty() { "Searching".into() } else if self.hits.is_empty() { "Nothing found".into() } else { let all = if self.hits.len() >= MOST { format!("over {MOST}") } else { self.hits.len().to_string() }; match self.which() { Some(n) => format!("{n} of {all}"), None => all } };
        c.text(&said, rect(right + 8.0, y, 118.0, 26.0), text(12.0), if self.wrong.is_some() { t.bad } else { t.ash }, Align::Left);
        let mut r = self.w - 6.0;
        for (s, z, h) in [(sign::CLOSE, 9.0, Hit::Shut), (sign::DOWN, 11.0, Hit::Next), (sign::UP, 11.0, Hit::Before)] { r -= 26.0; k.button(s, rect(r, y, 26.0, 26.0), icon(z), false, h); }
        if s == Strip::Replace {
            let y = y + BAR - 4.0;
            field(&self.with, rect(x, y, (right - x).max(60.0), 26.0), "Replace with", Hit::With);
            let mut b = right + 4.0;
            for (s, h) in [("Replace", Hit::One), ("All", Hit::All)] { b += k.word(s, b, y, 26.0, medium(12.0), h) + 2.0; }
        }
    }
    fn paint_foot(&self, k: &Kit) {
        let (t, y, f) = (k.t, self.h - FOOT, text(11.5));
        let s = self.sheet();
        let d = &s.doc;
        let mut x = self.w - 6.0;
        if self.can_write() {
            let indent = if d.indent.tabs { format!("Tab {}", d.indent.size) } else { format!("{} spaces", d.indent.size) };
            let (enc, zoom) = (d.enc.name(), format!("{} %", (self.letters() * 100 + 7) / 14));
            let mut l = vec![(LANGS[d.lang].name, Hit::Lang), (&enc, Hit::Enc), (match d.eol { Eol::Crlf => "CRLF", Eol::Lf => "LF", Eol::Cr => "CR" }, Hit::Eol), (&indent, Hit::Indent)];
            if self.letters() != 14 { l.push((&zoom, Hit::Zoom)); }
            for (s, h) in l { let w = width(s, f) + 16.0; x -= w; k.button(s, rect(x, y, w, FOOT - 2.0), f, false, h); }
        }
        let room = x - 14.0;
        if let Some(m) = &self.toast { return k.say(m, rect(10.0, y, room, FOOT - 2.0), f, t.strong); }
        if !self.can_write() { return; }
        let at = d.sel().at;
        let line = d.text.line_of(at);
        let start = d.text.start(line);
        // Counting the characters of a line of many megabytes is not worth it
        let col = if at - start < 200_000 { d.text.slice(start..at).chars().count() } else { at - start };
        let mut m = format!("Ln {}, Col {}", line + 1, col + 1);
        if d.sels.len() > 1 { m += &format!("   {} carets", d.sels.len()); }
        let n = d.marked();
        if n > 0 { m += &if n < 1 << 20 { format!("   {} selected", d.sels.iter().map(|s| d.text.slice(s.r()).chars().filter(|c| *c != '\r').count()).sum::<usize>()) } else { format!("   {} MB selected", n >> 20) }; }
        if s.locked { m += "   Read-only"; }
        if s.saving { m += "   Saving"; }
        let w = (width(&m, f) + 16.0).min(room);
        k.button(&m, rect(2.0, y, w, FOOT - 2.0), f, false, Hit::Spot);
    }
    fn paint_ask(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        c.fill(rect(0.0, 0.0, self.w, self.h), t.back.a(0.6));
        let r = rect(((self.w - 380.0) / 2.0).max(8.0).round(), ((self.h - 128.0) / 2.0).round(), 380.0f32.min(self.w - 16.0), 128.0);
        c.shadow(r, t.corner, 18.0, t.shade(0.6));
        c.round(r, t.corner, t.card);
        t.edge(c, r, t.corner);
        k.say(&format!("Save changes to {}?", self.sheet().title), rect(r.x + 20.0, r.y + 14.0, r.w - 40.0, 26.0), bold(14.5), t.strong);
        k.say("Without saving, they are lost.", rect(r.x + 20.0, r.y + 40.0, r.w - 40.0, 22.0), text(12.5), t.ash);
        let f = medium(12.5);
        let mut x = r.right() - 16.0;
        for (s, h) in [("Cancel", Hit::Stay), ("Don't save", Hit::Drop), ("Save", Hit::Save)] {
            let w = width(s, f) + 28.0;
            x -= w;
            let b = rect(x, r.bottom() - 44.0, w, 30.0);
            let (back, ink) = if h == Hit::Save { (if k.over(h) { t.accent.mix(t.back, 0.15) } else { t.accent }, t.on_accent) } else { (if k.over(h) { t.over() } else { t.fold }, t.strong) };
            c.round(b, k.round(9.0), back);
            c.text(s, b, f, ink, Align::Center);
            k.hot(b, h);
            x -= 8.0;
        }
    }
}
