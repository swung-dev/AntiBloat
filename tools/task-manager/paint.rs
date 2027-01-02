//! Drawing of Task Manager.
use super::*;
use super::machine::Machine;
use crate::ui::{Theme, sign, theme};
use table::{Column, megabytes, percent, speed};

pub const TOP: f32 = 44.0; // name of the page, search and buttons
pub const ROW: f32 = 27.0;
const TILE: f32 = 60.0; // columns with a graph
const HEAD: f32 = 28.0; // plain names of columns
const PANE: f32 = 232.0;
const B: f32 = 28.0; // a button

struct Kit<'a> { c: &'a Canvas<'a>, t: Theme, hots: RefCell<Vec<(Rect, Hit)>>, hover: Option<Hit> }
impl Kit<'_> {
    fn round(&self, v: f32) -> f32 { v * self.t.corner / 14.0 }
    fn hot(&self, r: Rect, h: Hit) { self.hots.borrow_mut().push((r, h)); }
    fn over(&self, h: Hit) -> bool { self.hover == Some(h) }
    fn say(&self, s: &str, r: Rect, f: Font, c: Color) { self.c.text(s, r, f, c, Align::Left) }
    fn sign(&self, s: &str, r: Rect, size: f32, lit: bool, h: Hit) {
        let over = self.over(h);
        if over { self.c.round(r, self.round(9.0), self.t.over()); } else if lit { self.c.round(r, self.round(9.0), self.t.fold); }
        self.c.glyph(s, r, size * self.t.give(over), self.t.strong);
        self.hot(r, h);
    }
    fn button(&self, s: &str, name: &str, right: f32, y: f32, main: bool, on: bool, h: Hit) -> f32 {
        let f = medium(12.0);
        let w = width(name, f).ceil() + if s.is_empty() { 22.0 } else { 38.0 };
        let r = rect(right - w, y, w, B);
        let over = on && self.over(h);
        let bad = matches!(h, Hit::End);
        let (back, ink) = if !on { (self.t.fold, self.t.faint) } else if main { (if over { self.t.accent.mix(self.t.back.a(1.0), 0.16) } else { self.t.accent }, self.t.on_accent) } else if bad && over { (self.t.bad, Color(0xFFFFFF, 1.0)) } else { (if over { self.t.over() } else { self.t.fold }, self.t.strong) };
        self.c.round(r, self.round(8.0), back);
        let mut x = r.x + 11.0;
        if !s.is_empty() { self.c.glyph(s, rect(r.x + 8.0, r.y, 18.0, B), 11.0, ink); x += 17.0; }
        self.say(name, rect(x, r.y, w, B), f, ink);
        if on { self.hot(r, h); }
        r.x
    }
    fn card(&self, r: Rect) { self.c.round(r, self.round(11.0), self.t.card); self.t.edge(self.c, r, self.round(11.0)); }
    fn graph(&self, r: Rect, l: &[f32], top: f32, c: Color) {
        let step = r.w / (PAST - 1) as f32;
        let p: Vec<(f32, f32)> = l.iter().enumerate().map(|(n, v)| (r.right() - (l.len() - 1 - n) as f32 * step, r.bottom() - 1.0 - (v / top.max(0.0001)).clamp(0.0, 1.0) * (r.h - 3.0))).collect();
        self.c.clipped(r, || self.c.graph(&p, r.bottom(), c));
    }
}

/// 0 CPU, 1 memory, 2 disk, 3 GPU, 4 network. Second value: index of the device.
pub fn kinds(m: &Machine) -> Vec<usize> { [0, 1].into_iter().chain(m.disks.iter().map(|_| 2)).chain(m.cards.iter().map(|_| 3)).chain(m.nets.iter().map(|_| 4)).collect() }
/// Why the history of the apps does not go on
fn uncounted() -> Option<&'static str> { if !cfg().on("history") { Some("Nothing is counted. \"Count how long apps are used\" in the settings turns it on") } else if win::hub().is_invalid() && !crate::DRY { Some("Counted only while the desktop of Hyper-Suite is on") } else { None } }
/// Rounded up scale
fn high(l: &[f32], least: f32) -> f32 { l.iter().fold(least, |a, v| a.max(v * 1.15)) }
fn date(born: i64) -> String { crate::files::list::time_text((born.max(0)) as u64) }

pub(super) struct Device { sign: &'static str, name: String, sub: String, value: String, past: String, top: f32 }

impl Tasks {
    fn rail(&self) -> f32 { if self.w < 820.0 { 46.0 } else { 156.0 } }
    fn pane(&self) -> f32 { if !cfg().tasks.pane && self.w > 860.0 && matches!(self.sel, Some(Key::Group(_) | Key::Proc(..) | Key::Service(_) | Key::Start(_))) { PANE } else { 0.0 } }
    fn head(&self) -> f32 { match self.page { 1 | 7 => 0.0, 0 | 4 => TILE + 6.0, 2 => HEAD + 36.0, _ => HEAD + 4.0 } }
    pub fn room(&self) -> Rect { let (x, y) = (self.rail(), TOP + self.head()); rect(x, y, (self.w - x - self.pane()).max(10.0), (self.h - y).max(10.0)) }
    fn past(&self, k: &str) -> &[f32] { self.past.get(k).map_or(&[], |l| l) }

    pub fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let hots = RefCell::new(vec![]);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover };
            let come = self.come.now();
            c.fade.set(come);
            c.moved(0.0, self.side_of * 40.0 * (1.0 - come), || if self.page == 1 { self.paint_devices(&k); } else if self.page == 7 { self.paint_said(&k); } else {
                self.paint_lines(&k);
                self.paint_head(&k);
                if self.pane() > 0.0 { self.paint_pane(&k); }
            });
            c.fade.set(1.0);
            self.paint_rail(&k);
            self.paint_top(&k);
            self.paint_toast(&k);
            if let Some(s) = &self.sheet { self.paint_sheet(&k, s); }
            // Where the keys are, on top of all
            if let Some(r) = self.focus.and_then(|f| k.hots.borrow().iter().rev().find(|h| h.1 == f).map(|h| h.0)) { c.edge(r.inset(-2.0), k.round(9.0), t.mark(), 2.0); }
            hots.replace(k.hots.into_inner());
        });
        self.hots = hots.into_inner();
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }

    fn paint_rail(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.rail());
        let wide = w > 100.0;
        c.fill(rect(0.0, 0.0, w, self.h), t.back.a(1.0));
        let ink = if self.active { t.strong } else { t.ash };
        if let Some(i) = shell::icon("own:tasks", (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
        if wide { k.say("Task Manager", rect(42.0, 0.0, w - 46.0, TOP), medium(12.5), ink); }
        let mut y = TOP + 4.0;
        for (n, p) in PAGES.iter().enumerate() {
            let r = rect(8.0, y, w - 14.0, 29.0);
            let (on, h) = (n == self.page, Hit::Page(n));
            if on { c.round(r, k.round(8.0), t.raised); } else if k.over(h) { c.round(r, k.round(8.0), t.fold); }
            c.glyph(p.2, rect(r.x + 1.0, r.y, 30.0, r.h), 13.0, if on { t.strong } else { t.ash });
            if wide { k.say(p.1, rect(r.x + 34.0, r.y, r.w - 38.0, r.h), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text }); }
            k.hot(r, h);
            y += 31.0;
        }
        let pc = &self.snap.pc;
        let l = [("CPU", pc.cpu), ("Memory", pc.memory.used as f32 / pc.memory.total.max(1) as f32), ("Disk", pc.disks.iter().fold(0.0, |a, d| a.max(d.busy))), ("GPU", pc.cards.iter().fold(0.0, |a, c| a.max(c.load)))];
        let step = if wide { 27.0 } else { 13.0 };
        let mut v = self.h - 12.0 - step * 4.0;
        if v > y + 6.0 {
            for (n, (name, part)) in l.into_iter().enumerate() {
                let r = rect(8.0, v, w - 14.0, step);
                if k.over(Hit::Vital(n)) { c.round(r, k.round(7.0), t.fold); }
                if wide { k.say(name, rect(r.x + 9.0, v + 1.0, 80.0, 17.0), text(11.5), t.ash); c.text(&percent(part), rect(r.x + 60.0, v + 1.0, r.w - 69.0, 17.0), medium(11.5), t.text, Align::Right); }
                let bar = rect(r.x + 9.0, v + if wide { 19.0 } else { 5.0 }, r.w - 18.0, 3.0);
                c.round(bar, 1.5, t.raised);
                c.round(rect(bar.x, bar.y, (bar.w * part.clamp(0.0, 1.0)).max(3.0), 3.0), 1.5, if part > 0.92 { t.bad } else { t.ring });
                k.hot(r, Hit::Vital(n));
                v += step;
            }
        }
        c.fill(rect(w, 0.0, 1.0, self.h), t.line);
    }

    fn paint_top(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        let big = unsafe { IsZoomed(self.me).as_bool() };
        for (n, (s, h)) in [("\u{E8BB}", Hit::Close), (if big { "\u{E923}" } else { "\u{E922}" }, Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = k.over(h);
            if over { c.fill(r, if h == Hit::Close { Color(0xC42B1C, 1.0) } else { t.over() }); }
            c.glyph(s, r, 9.5, if over && h == Hit::Close { Color(0xFFFFFF, 1.0) } else { ink });
            k.hot(r, h);
        }
        let x = self.rail() + 16.0;
        let y = 8.0;
        let mut r = w - 126.0 - 8.0;
        r -= B;
        k.sign("\u{E712}", rect(r, y, B, B), 12.5, false, Hit::More);
        r -= 6.0;
        let small = w < 760.0;
        if matches!(self.page, 0 | 4 | 5) {
            let l = self.chosen();
            r = k.button("\u{E711}", if small { "End" } else if Self::explorer(&l) { "Restart" } else { "End task" }, r, y, false, !l.is_empty() && !Self::vital(&l), Hit::End) - 6.0;
        }
        let title = PAGES[self.page].1;
        let tw = width(title, Font(Face::Text, 15.0, 600)).ceil();
        k.say(title, rect(x, y, tw + 4.0, B), Font(Face::Text, 15.0, 600), ink);
        let mut left = x + tw + 12.0;
        let n = match self.page { 0 | 5 => self.snap.pc.processes as usize, 1 | 7 | 8 => 0, _ => self.lines.len() };
        if n > 0 { let s = n.to_string(); k.say(&s, rect(left - 3.0, y, 40.0, B), text(12.0), t.ash); left += width(&s, text(12.0)) + 10.0; }
        if self.admin { c.glyph(sign::SHIELD, rect(left, y, 18.0, B), 12.0, t.ash); left += 24.0; }
        if matches!(self.page, 1 | 7) { return; }
        let fw = (r - left).min(230.0);
        if fw < 90.0 { return; }
        let f = rect(r - fw, y, fw, B);
        c.round(f, k.round(8.0), t.fold);
        let typing = self.typing && self.sheet.is_none();
        c.edge(f, k.round(8.0), if typing { t.mark() } else { t.faint.seen(t.back, 3.0) }, 1.0);
        c.glyph(sign::SEARCH, rect(f.x + 4.0, f.y, 24.0, f.h), 11.5, t.ash);
        k.hot(f, Hit::Find);
        let full = !self.find.is_empty();
        self.find.draw(c, &t, rect(f.x + 29.0, f.y, f.w - if full { 56.0 } else { 37.0 }, f.h), text(12.0), if self.page == 0 || self.page == 5 { "Name, window or PID" } else { "Search" }, typing);
        if full { let x = rect(f.right() - 25.0, f.y + 4.0, 20.0, 20.0); if k.over(Hit::FindClear) { c.round(x, k.round(6.0), t.over()); } c.glyph(sign::CLOSE, x, 7.5, t.ash); k.hot(x, Hit::FindClear); }
    }

    /// Columns that fit, with their positions
    fn fit(&self) -> Vec<(usize, &'static Column, Rect)> {
        let r = self.room();
        let l = self.columns();
        let mut n = l.len();
        while n > 0 && r.w - l[..n].iter().map(|c| c.wide).sum::<f32>() < 176.0 { n -= 1; }
        // Distribute the remaining width
        let used: f32 = l[..n].iter().map(|c| c.wide).sum();
        let more = 1.0 + ((r.w - used - 320.0) / used.max(1.0)).clamp(0.0, 0.35);
        let mut x = r.right() - 12.0 - used * more;
        l[..n].iter().enumerate().map(|(i, c)| { let q = rect(x, 0.0, c.wide * more, ROW); x += c.wide * more; (i, c, q) }).collect()
    }
    fn paint_head(&self, k: &Kit) {
        let (c, t, r) = (k.c, k.t, self.room());
        let y = r.y - if matches!(self.page, 0 | 4) { TILE + 6.0 } else { HEAD + 4.0 };
        c.fill(rect(r.x + 1.0, TOP, r.w - 1.0, r.y - TOP), t.back.a(1.0));
        if self.page == 2 {
            let mut x = r.x + 14.0;
            for (n, s) in SPANS.iter().enumerate() {
                let w = width(s.0, medium(12.0)).ceil() + 22.0;
                let b = rect(x, TOP + 3.0, w, 26.0);
                c.round(b, k.round(8.0), if n == self.span { t.accent } else if k.over(Hit::Span(n)) { t.over() } else { t.fold });
                c.text(s.0, b, medium(12.0), if n == self.span { t.on_accent } else { t.text }, Align::Center);
                k.hot(b, Hit::Span(n));
                x += w + 4.0;
            }
            let end = k.button(sign::BIN, "Delete history", r.right() - 12.0, TOP + 2.0, false, !self.used.is_empty(), Hit::Forget);
            if let Some(s) = uncounted().filter(|_| !self.lines.is_empty()) { k.say(s, rect(x + 8.0, TOP + 3.0, end - x - 20.0, 26.0), text(12.0), t.ash); }
        }
        let (by, down) = self.sort[self.page];
        let arrow = |x: f32, y: f32, on: bool| if on { c.glyph(if down { "\u{E70D}" } else { "\u{E70E}" }, rect(x, y, 10.0, 16.0), 6.5, t.strong); };
        let tiles = matches!(self.page, 0 | 4);
        let cols = self.fit();
        let end = cols.first().map_or(r.right(), |c| c.2.x);
        let name = rect(r.x + 10.0, if tiles { y + TILE - 22.0 } else { y }, end - r.x - 14.0, if tiles { 20.0 } else { HEAD });
        if k.over(Hit::Sort(0)) { c.round(rect(name.x, name.y, name.w, name.h), k.round(7.0), t.fold); }
        k.say("Name", rect(name.x + 8.0, name.y, 60.0, name.h), text(11.5), if by == 0 { t.strong } else { t.ash });
        arrow(name.x + 46.0, name.y + (name.h - 16.0) / 2.0, by == 0);
        k.hot(name, Hit::Sort(0));
        let pc = &self.snap.pc;
        for (n, col, q) in &cols {
            let (h, on) = (Hit::Sort(n + 1), by == n + 1);
            if tiles {
                let b = rect(q.x + 2.0, y, q.w - 4.0, TILE);
                c.round(b, k.round(9.0), if k.over(h) { t.fold } else { t.card });
                let (key, value) = [("cpu", percent(pc.cpu)), ("memory", percent(pc.memory.used as f32 / pc.memory.total.max(1) as f32)), ("disk", percent(pc.disks.iter().fold(0.0, |a, d| a.max(d.busy)))), ("net", speed(pc.nets.iter().map(|n| n.down + n.up).sum())), ("gpu", percent(pc.cards.iter().fold(0.0, |a, c| a.max(c.load))))][*n].clone();
                let l = self.past(key);
                let (dim, graph) = (if on { 1.0 } else { 0.6 }, rect(b.x + 1.0, b.y + 40.0, b.w - 2.0, b.h - 41.0));
                k.graph(graph, l, if *n == 3 { high(l, 100_000.0) } else { 1.0 }, t.ring.a(dim));
                if on { c.edge(b, k.round(9.0), t.strong.a(0.16), 1.0); }
                c.text(&value, rect(b.x + 6.0, b.y + 19.0, b.w - 14.0, 20.0), Font(Face::Text, 14.0, 600), t.strong, Align::Right);
                c.text(col.name, rect(b.x + 6.0, b.y + 4.0, b.w - 14.0, 16.0), text(11.0), if on { t.strong } else { t.ash }, Align::Right);
                arrow(b.x + 7.0, b.y + 4.0, on);
                k.hot(b, h);
                continue;
            }
            let b = rect(q.x + 2.0, y, q.w - 4.0, HEAD);
            if k.over(h) { c.round(b, k.round(7.0), t.fold); }
            let w = width(col.name, text(11.5));
            c.text(col.name, rect(b.x + 8.0, b.y, b.w - 16.0, b.h), text(11.5), if on { t.strong } else { t.ash }, if col.right { Align::Right } else { Align::Left });
            arrow(if col.right { b.right() - w - 21.0 } else { b.x + w + 11.0 }, b.y + 6.0, on);
            k.hot(b, h);
        }
        if !tiles { c.fill(rect(r.x + 14.0, r.y - 3.0, r.w - 28.0, 1.0), t.line); }
    }
    fn paint_said(&self, k: &Kit) {
        let (c, t, r) = (k.c, k.t, self.room());
        let w = (r.w - 28.0).min(820.0);
        let mut y = r.y + 6.0;
        if self.ticks < 3 && !crate::DRY { return c.text("Looking for a few seconds", rect(r.x, r.y + 60.0, r.w, 24.0), text(13.0), t.ash, Align::Center); }
        for (n, s) in self.said.iter().enumerate() {
            let b = rect(r.x + 14.0, y, w, 74.0);
            if b.bottom() > self.h { break; }
            k.card(b);
            let ink = match s.how { slow::How::Bad => t.bad, slow::How::Warn => t.warn, slow::How::Fine => t.good };
            c.glyph(s.sign, rect(b.x + 10.0, b.y, 40.0, b.h), 18.0, ink);
            let (name, ways) = match &s.then { slow::Then::Show(_) => ("Show it", 84.0), slow::Then::Clean => ("Clean up", 92.0), slow::Then::Place(_) => ("Disk usage", 142.0), slow::Then::None => ("", 0.0) };
            k.say(&s.title, rect(b.x + 60.0, b.y + 11.0, w - 80.0 - ways, 22.0), medium(14.0), t.strong);
            c.lines(&s.text, rect(b.x + 60.0, b.y + 34.0, w - 80.0 - ways, 36.0), text(12.0), t.ash);
            if ways > 0.0 { let q = rect(b.right() - ways - 6.0, b.y + 22.0, ways - 6.0, 30.0); c.round(q, k.round(8.0), if k.over(Hit::Then(n)) { t.over() } else { t.fold }); c.text(name, q, medium(12.5), t.strong, Align::Center); k.hot(q, Hit::Then(n)); }
            y += 82.0;
        }
    }
    fn paint_lines(&self, k: &Kit) {
        let (c, t, r) = (k.c, k.t, self.room());
        if self.lines.is_empty() {
            let s = if !self.find.is_empty() { "Nothing found" } else { match self.page { 2 => uncounted().unwrap_or("Nothing yet. It is counted from now on, on this PC only"), 3 => "Nothing starts with Windows", _ => "" } };
            return c.text(s, rect(r.x, r.y + 60.0, r.w, 24.0), text(13.0), t.ash, Align::Center);
        }
        let (cols, off, px) = (self.fit(), self.scroll.now(), (16.0 * self.scale).round() as i32);
        let end = cols.first().map_or(r.right(), |c| c.2.x);
        c.clipped(r, || for (n, l) in self.lines.iter().enumerate().skip((off / ROW) as usize) {
            let y = r.y + n as f32 * ROW - off;
            if y > r.bottom() { break; }
            let seen = |q: Rect| { let top = q.y.max(r.y); rect(q.x, top, q.w, (q.bottom() - top).max(0.0)) };
            if let Key::Head(_) = l.key {
                k.say(&l.name, rect(r.x + 18.0, y + 3.0, 200.0, ROW), medium(12.0), t.ash);
                k.say(&l.note, rect(r.x + 26.0 + width(&l.name, medium(12.0)), y + 3.0, 60.0, ROW), text(12.0), t.ash);
                continue;
            }
            let row = rect(r.x + 10.0, y, r.w - 20.0, ROW - 1.0);
            let (on, over) = (self.sel.as_ref() == Some(&l.key), matches!(k.hover, Some(Hit::Row(x) | Hit::Fold(x) | Hit::Switch(x)) if x == n));
            if on { c.round(row, k.round(7.0), t.raised); } else if over { c.round(row, k.round(7.0), t.fold); }
            k.hot(seen(row), Hit::Row(n));
            let mut x = row.x + 6.0 + l.depth as f32 * 20.0;
            if let Some(open) = l.fold { let b = rect(x - 4.0, y, 20.0, ROW - 1.0); c.glyph(if open { "\u{E70D}" } else { "\u{E76C}" }, b, 8.0, if k.over(Hit::Fold(n)) { t.strong } else { t.ash }); k.hot(seen(b), Hit::Fold(n)); }
            if matches!(self.page, 0 | 4) { x += 17.0; }
            let i = rect(x, y + 5.0, 16.0, 16.0);
            let quiet = if l.asleep { 0.5 } else { 1.0 };
            match (&l.key, l.icon.as_str()) {
                (Key::Service(_), _) => c.round(rect(x + 5.0, y + 10.0, 6.0, 6.0), 3.0, if l.asleep { t.faint } else { t.good }),
                (Key::Person(_), _) => c.glyph("\u{E77B}", i, 13.0, t.strong),
                (Key::Link(..), _) => c.glyph(if l.note.is_empty() && l.name.starts_with("Connections from") { "\u{E717}" } else { "\u{E774}" }, i, 11.0, t.ash),
                (_, "") => c.glyph("\u{E713}", i, 12.0, t.ash),
                (_, a) => match shell::icon(a, px) { Some(p) => c.image(&p, i, 0.0, quiet), None if shell::bare(a, px) => c.glyph("\u{E7AC}", i, 12.0, t.ash), None => {} },
            }
            x += 24.0;
            let marks: Vec<(&str, Color)> = [(l.eased, "\u{EC0A}", t.good), (l.asleep && !matches!(l.key, Key::Service(_)), "\u{E769}", t.warn)].into_iter().filter(|m| m.0).map(|m| (m.1, m.2)).collect();
            let f = if l.depth == 0 && self.page == 0 { medium(12.5) } else { text(12.5) };
            let hung = if l.hung { "Not responding" } else { "" };
            let nw = if l.note.is_empty() { 0.0 } else { width(&l.note, text(11.5)) + 8.0 };
            let extra = nw + marks.len() as f32 * 18.0 + if l.hung { width(hung, text(11.5)) + 10.0 } else { 0.0 };
            let w = width(&l.name, f).min((end - x - extra - 8.0).max(30.0));
            k.say(&l.name, rect(x, y, w + 2.0, ROW - 1.0), f, if l.asleep { t.ash } else { t.strong });
            x += w + 8.0;
            k.say(&l.note, rect(x, y, nw + 2.0, ROW - 1.0), text(11.5), t.ash);
            x += nw;
            for (s, ink) in marks { c.glyph(s, rect(x, y, 16.0, ROW - 1.0), 11.0, ink); x += 18.0; }
            if l.hung { k.say(hung, rect(x, y, end - x, ROW - 1.0), text(11.5), t.bad); }
            for (n2, col, q) in &cols {
                let Some(cell) = l.cells.get(*n2) else { continue };
                let b = rect(q.x + 2.0, y + 1.0, q.w - 4.0, ROW - 3.0);
                if cell.heat > 0.03 { c.round(b, k.round(6.0), t.ring.a(cell.heat.min(1.0) * if t.dark { 0.46 } else { 0.34 })); }
                let none = cell.heat <= 0.0 && matches!(self.page, 0 | 4) || cell.text == "\u{2013}";
                c.text(&cell.text, rect(b.x + 8.0, y, b.w - 16.0, ROW - 1.0), text(12.0), if none { t.faint.mix(t.ash, 0.5) } else { t.text }, if col.right { Align::Right } else { Align::Left });
                if let (Some(on), true) = (l.on, *n2 == 2) {
                    let s = rect(b.right() - 40.0, y + 4.5, 32.0, 17.0);
                    c.round(s, k.round(9.0), if on { t.accent } else { t.faint });
                    c.round(rect(if on { s.right() - 14.5 } else { s.x + 2.5 }, s.y + 2.5, 12.0, 12.0), k.round(6.0), if on { t.on_accent } else { t.strong });
                    c.switch(s, on);
                    k.hot(seen(rect(s.x - 6.0, y, 44.0, ROW - 1.0)), Hit::Switch(n));
                }
            }
        });
        let all = self.lines.len() as f32 * ROW + 6.0;
        if all > r.h {
            let long = (r.h / all * r.h).max(28.0);
            let at = off / (all - r.h).max(1.0) * (r.h - long);
            let b = rect(r.right() - 9.0, r.y + at, 9.0, long);
            let over = k.over(Hit::Bar) || self.drag.is_some();
            c.round(rect(r.right() - if over { 7.0 } else { 5.0 }, b.y + 2.0, if over { 5.0 } else { 3.0 }, long - 4.0), 2.5, if over { t.ash } else { t.faint });
            k.hot(b, Hit::Bar);
        }
    }

    fn paint_pane(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let r = rect(self.w - PANE, TOP, PANE - 10.0, self.h - TOP - 10.0);
        k.card(r);
        let (x, w) = (r.x + 14.0, r.w - 28.0);
        let mut y = r.y + 14.0;
        let fact = |y: &mut f32, a: &str, b: &str, end: f32| if !b.is_empty() && *y < end - 16.0 { k.say(a, rect(x, *y, 70.0, 17.0), text(11.5), t.ash); *y += c.lines(b, rect(x + 70.0, *y + 0.5, w - 70.0, (end - *y).clamp(17.0, 64.0)), text(11.5), t.text).max(17.0) + 2.0; };
        if let Some(Key::Service(n)) = &self.sel {
            let Some(s) = self.services.iter().find(|s| s.name == *n) else { return };
            y += c.lines(&s.title, rect(x, y, w, 58.0), Font(Face::Text, 14.0, 600), t.strong) + 2.0;
            k.say(&s.name, rect(x, y, w, 18.0), text(11.5), t.ash);
            y += 28.0;
            let end = r.bottom() - 52.0;
            y += c.lines(&s.about, rect(x, y, w, (end - y - 80.0).max(20.0)), text(12.0), t.text) + 14.0;
            for (a, b) in [("Status", if s.runs { "Running" } else { "Stopped" }.to_string()), ("Starts", s.start.into()), ("PID", if s.id > 0 { s.id.to_string() } else { String::new() })] { fact(&mut y, a, &b, end); }
            let b = r.bottom() - 40.0;
            if s.runs { let l = k.button("", "Restart", r.right() - 12.0, b, false, true, Hit::Serve(2)); k.button("", "Stop", l - 6.0, b, false, true, Hit::Serve(1)); } else { k.button("", "Start", r.right() - 12.0, b, true, s.start != "Disabled", Hit::Serve(0)); }
            return;
        }
        if let Some(Key::Start(n)) = &self.sel {
            let Some(p) = self.startup.get(*n) else { return };
            y += c.lines(&p.title, rect(x, y, w, 58.0), Font(Face::Text, 14.0, 600), t.strong) + 10.0;
            let end = r.bottom() - 52.0;
            y += c.lines(if p.on { "Starts every time somebody signs in to Windows. Switched off it stays installed, and you can open it yourself at any time." } else { "Does not start by itself. Here you can switch it on again as it was." }, rect(x, y, w, 90.0), text(12.0), t.text) + 12.0;
            for (a, b) in [("For", if p.place.machine() { "All users of this PC" } else { "You" }), ("Entry", &p.name), ("Runs", &p.command)] { fact(&mut y, a, b, end); }
            if let Some(i) = self.place_of() { k.button("", if p.on { "Switch off" } else { "Switch on" }, r.right() - 12.0, r.bottom() - 40.0, !p.on, true, Hit::Switch(i)); }
            return;
        }
        let l = self.chosen();
        let Some(p) = l.first() else { return };
        let vital = Self::vital(&l);
        let px = (34.0 * self.scale).round() as i32;
        match (!p.facts.path.is_empty()).then(|| shell::icon(&p.facts.path, px)).flatten() { Some(i) => c.image(&i, rect(x, y, 34.0, 34.0), 0.0, 1.0), None => c.glyph("\u{E7AC}", rect(x, y, 34.0, 34.0), 24.0, t.ash) }
        let title = if matches!(self.sel, Some(Key::Proc(..))) && self.page != 5 { table::role(&p.facts.command).map_or(p.facts.title.clone(), |r| format!("{}: {r}", p.facts.title)) } else { p.facts.title.clone() };
        let high_title = c.lines(&title, rect(x + 44.0, y, w - 44.0, 38.0), Font(Face::Text, 13.5, 600), t.strong);
        k.say(&p.facts.maker, rect(x + 44.0, y + high_title + 1.0, w - 44.0, 17.0), text(11.5), t.ash);
        y += high_title.max(20.0) + 28.0;
        let sum = table::Sum::of(l.iter().copied());
        let n = l.iter().filter_map(|p| self.each.get(&(p.raw.id, p.raw.born))).map(|e| e.len()).max().unwrap_or(0);
        let past = |f: fn(&(f32, f32)) -> f32| -> Vec<f32> { (0..n).map(|i| l.iter().filter_map(|p| self.each.get(&(p.raw.id, p.raw.born))).filter_map(|e| (i + e.len()).checked_sub(n).and_then(|j| e.get(j))).map(f).sum()).collect() };
        for (name, value, l, least) in [("CPU", percent(sum.cpu), past(|e| e.0), 0.05), ("Memory", megabytes(sum.memory), past(|e| e.1), 1048576.0 * 8.0)] {
            let b = rect(x - 4.0, y, w + 8.0, 50.0);
            c.round(b, k.round(8.0), t.fold);
            k.graph(rect(b.x + 1.0, b.y + 16.0, b.w - 2.0, b.h - 17.0), &l, high(&l, least), t.ring);
            k.say(name, rect(b.x + 9.0, b.y + 3.0, 80.0, 17.0), text(11.0), t.ash);
            c.text(&value, rect(b.x + 60.0, b.y + 3.0, b.w - 69.0, 17.0), medium(12.0), t.strong, Align::Right);
            y += 56.0;
        }
        y += 4.0;
        let end = r.bottom() - 46.0;
        let one = l.len() == 1;
        let add = |f: fn(&Proc) -> u32| l.iter().map(|p| f(p)).sum::<u32>().to_string();
        for (a, b) in [
            ("What it is", if p.facts.path.is_empty() || [r"\windows\", "defender", "gamingservices", "gameinput", "xboxservice"].iter().any(|d| p.facts.path.to_lowercase().contains(d)) { super::slow::purpose(&p.raw.name).unwrap_or_default().to_string() } else { String::new() }),
            ("Disk", if sum.disk >= 1024.0 { speed(sum.disk) } else { String::new() }), ("Network", if sum.net >= 1024.0 { speed(sum.net) } else { String::new() }), ("GPU", if sum.gpu > 0.0005 { percent(sum.gpu) } else { String::new() }),
            (if one { "PID" } else { "Processes" }, if one { p.raw.id.to_string() } else { l.len().to_string() }), ("Threads", add(|p| p.raw.threads)), ("Handles", add(|p| p.raw.handles)),
            ("User", format!("{}{}", p.facts.user, if p.facts.raised { ", administrator" } else { "" })), ("Started", date(l.iter().map(|p| p.raw.born).filter(|b| *b > 0).min().unwrap_or(0))), ("Type", p.facts.arch.into()),
            ("Services", p.facts.services.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join(", ")), ("File", p.facts.path.clone()), ("Command", if one { p.facts.command.clone() } else { String::new() }),
        ] { fact(&mut y, a, &b, end); }
        let b = r.bottom() - 38.0;
        let mut bx = x - 4.0;
        let (asleep, eased) = (l.iter().all(|p| p.raw.asleep), l.iter().all(|p| p.eased));
        for (s, lit, h) in [(if asleep { "\u{E768}" } else { "\u{E769}" }, asleep, Hit::Rest), ("\u{EC0A}", eased, Hit::Ease), ("\u{E8B7}", false, Hit::Place), ("\u{E712}", false, Hit::Menu)].into_iter().skip(if vital { 2 } else { 0 }) { k.sign(s, rect(bx, b, B, B), 12.5, lit, h); bx += B + 2.0; }
        k.button("", if Self::explorer(&l) { "Restart" } else { "End task" }, r.right() - 10.0, b, false, !vital, Hit::End);
    }

    pub(super) fn devices(&self) -> Vec<Device> {
        let pc = &self.snap.pc;
        let gb = |b: u64| b as f64 / 1073741824.0;
        let mut l = vec![
            Device { sign: "\u{E950}", name: "CPU".into(), sub: self.name.clone(), value: percent(pc.cpu), past: "cpu".into(), top: 1.0 },
            Device { sign: "\u{EEA0}", name: "Memory".into(), sub: format!("{:.1} of {:.1} GB", gb(pc.memory.used), gb(pc.memory.total)), value: percent(pc.memory.used as f32 / pc.memory.total.max(1) as f32), past: "memory".into(), top: 1.0 },
        ];
        for d in &pc.disks { l.push(Device { sign: "\u{EDA2}", name: if d.drives.is_empty() { format!("Disk {}", d.id) } else { format!("Disk {}", d.drives) }, sub: if d.solid { "SSD".into() } else { "Hard disk".into() }, value: percent(d.busy), past: format!("disk {}", d.id), top: 1.0 }); }
        for (n, c) in pc.cards.iter().enumerate() { l.push(Device { sign: "\u{E7F4}", name: if pc.cards.len() > 1 { format!("GPU {}", n + 1) } else { "GPU".into() }, sub: c.name.clone(), value: percent(c.load), past: format!("card {n}"), top: 1.0 }); }
        for n in &pc.nets { let k = format!("net {}", n.id); let top = high(self.past(&k), 100_000.0); l.push(Device { sign: if n.radio { sign::WIFI } else { sign::CABLE }, name: n.name.clone(), sub: String::new(), value: speed(n.down + n.up), past: k, top }); }
        l
    }
    fn paint_devices(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let l = self.devices();
        let at = self.device.min(l.len() - 1);
        let (x, wide) = (self.rail() + 10.0, if self.w < 820.0 { 150.0 } else { 194.0 });
        let mut y = TOP + 4.0;
        for (n, d) in l.iter().enumerate() {
            if y > self.h - 40.0 { break; }
            let r = rect(x, y, wide, 52.0);
            if n == at { c.round(r, k.round(9.0), t.raised); } else if k.over(Hit::Device(n)) { c.round(r, k.round(9.0), t.fold); }
            let g = rect(r.x + 8.0, r.y + 8.0, 50.0, 36.0);
            c.round(g, k.round(6.0), t.card);
            k.graph(g, self.past(&d.past), d.top, t.ring);
            k.say(&d.name, rect(r.x + 67.0, r.y + 7.0, r.w - 74.0, 19.0), medium(12.5), t.strong);
            k.say(&d.value, rect(r.x + 67.0, r.y + 25.0, r.w - 74.0, 18.0), text(12.0), t.ash);
            k.hot(r, Hit::Device(n));
            y += 55.0;
        }
        let r = rect(x + wide + 12.0, TOP + 4.0, self.w - x - wide - 24.0, self.h - TOP - 14.0);
        let d = &l[at];
        c.glyph(d.sign, rect(r.x, r.y, 24.0, 28.0), 17.0, t.strong);
        k.say(&d.name, rect(r.x + 32.0, r.y, r.w * 0.5, 28.0), Font(Face::Text, 17.0, 600), t.strong);
        let pc = &self.snap.pc;
        let kinds = kinds(pc);
        let nth = kinds[..at].iter().filter(|x| **x == kinds[at]).count();
        let model = match kinds[at] { 2 => pc.disks[nth].model.clone(), 4 => pc.nets[nth].model.clone(), _ => d.sub.clone() };
        let end = if kinds[at] == 0 { k.button("", if cfg().tasks.cores { "All cores in one" } else { "Each core" }, r.right(), r.y, false, true, Hit::Cores) - 12.0 } else { r.right() };
        c.text(&model, rect(r.x + 130.0, r.y, end - r.x - 130.0, 28.0), text(12.0), t.ash, Align::Right);
        let low = 126.0; // numbers below the graph
        let g = rect(r.x, r.y + 36.0, r.w, (r.h - 36.0 - low).max(60.0));
        let gb = |b: u64| format!("{:.1} GB", b as f64 / 1073741824.0);
        let mut big: Vec<(&str, String)> = vec![];
        let mut facts: Vec<(&str, String)> = vec![];
        match kinds[at] {
            0 => {
                if cfg().tasks.cores { self.paint_cores(k, g); } else { self.chart(k, g, &[(&d.past, t.ring)], 1.0, "100 %"); }
                let m = crate::debloat::measure::uptime();
                big = vec![("Load", percent(pc.cpu)), ("Speed", format!("{:.2} GHz", pc.mhz / 1000.0)), ("Running for", if m >= 1440 { format!("{} d {} h", m / 1440, m / 60 % 24) } else { format!("{} h {} min", m / 60, m % 60) }), ("Processes", pc.processes.to_string()), ("Threads", pc.threads.to_string()), ("Handles", pc.handles.to_string())];
                facts = self.chip.clone();
            }
            1 => {
                let m = &pc.memory;
                self.chart(k, rect(g.x, g.y, g.w, g.h - 44.0), &[(&d.past, t.ring)], 1.0, &gb(m.total));
                let b = rect(g.x, g.bottom() - 34.0, g.w, 14.0);
                c.round(b, 4.0, t.raised);
                let part = |v: u64| b.w * v as f32 / m.total.max(1) as f32;
                c.round(rect(b.x, b.y, part(m.used + m.cached), b.h), 4.0, t.ring.a(0.35));
                c.round(rect(b.x, b.y, part(m.used), b.h), 4.0, t.ring);
                let mut lx = b.x;
                for (n, v, ink) in [("In use", m.used, t.ring), ("Cached, free when needed", m.cached, t.ring.a(0.35)), ("Free", m.total.saturating_sub(m.used + m.cached), t.raised)] { let s = format!("{n} {}", gb(v)); c.round(rect(lx, b.bottom() + 8.0, 8.0, 8.0), 2.0, ink); k.say(&s, rect(lx + 13.0, b.bottom() + 3.0, 240.0, 18.0), text(11.5), t.ash); lx += width(&s, text(11.5)) + 30.0; }
                big = vec![("In use", gb(m.used)), ("Available", gb(m.total - m.used)), ("Committed", format!("{:.1} of {:.1} GB", m.commit as f64 / 1073741824.0, m.limit as f64 / 1073741824.0)), ("Cached", gb(m.cached)), ("Paged pool", megabytes(m.paged)), ("Non-paged pool", megabytes(m.fixed))];
                facts = self.modules.clone();
            }
            2 => {
                let d = &pc.disks[nth];
                let (a, b) = (format!("disk {} read", d.id), format!("disk {} write", d.id));
                let half = (g.h - 10.0) / 2.0;
                self.chart(k, rect(g.x, g.y, g.w, half), &[(&format!("disk {}", d.id), t.ring)], 1.0, "Active time, 100 %");
                let top = high(self.past(&a), high(self.past(&b), 500_000.0));
                self.chart(k, rect(g.x, g.y + half + 10.0, g.w, half), &[(&a, t.ring), (&b, t.ash)], top, &format!("Transfer, {}", speed(top as f64)));
                big = vec![("Active", percent(d.busy)), ("Read", speed(d.read)), ("Written", speed(d.written)), ("Response", format!("{:.1} ms", d.wait))];
                facts = vec![("Size", format!("{:.0} GB", d.size as f64 / 1e9)), ("Kind", if d.solid { "SSD".into() } else { "Hard disk".into() }), ("Drives", d.drives.clone())];
            }
            3 => {
                let x = &pc.cards[nth];
                let l: Vec<(&str, f32)> = { let mut l = x.engines.clone(); l.sort_by(|a, b| b.1.total_cmp(&a.1)); let mut main: Vec<_> = x.engines.iter().filter(|e| matches!(e.0, "3D" | "Copy" | "Video decode" | "Video encode")).copied().collect(); if main.is_empty() { main = l; } main.truncate(4); main };
                let (w, h) = ((g.w - 8.0) / 2.0, (g.h - 16.0) / if l.len() > 2 { 3.0 } else { 2.0 });
                for (n, e) in l.iter().enumerate() { self.chart(k, rect(g.x + (n % 2) as f32 * (w + 8.0), g.y + (n / 2) as f32 * (h + 8.0), w, h), &[(&format!("card {nth} {}", e.0), t.ring)], 1.0, &format!("{}, {}", e.0, percent(e.1))); }
                self.chart(k, rect(g.x, g.bottom() - h, g.w, h), &[(&format!("card {nth} memory"), t.ring)], 1.0, &format!("Its memory, {}", gb(x.total)));
                big = vec![("Load", percent(x.load)), ("Memory", format!("{:.1} of {:.1} GB", x.used as f64 / 1073741824.0, x.total as f64 / 1073741824.0)), ("Shared", megabytes(x.shared))];
                if x.heat > 0 { big.push(("Temperature", format!("{} °C", x.heat))); }
            }
            _ => {
                let n = &pc.nets[nth];
                let (a, b) = (format!("net {}", n.id), format!("net {} up", n.id));
                let top = high(self.past(&a), high(self.past(&b), 100_000.0));
                self.chart(k, g, &[(&a, t.ring), (&b, t.ash)], top, &speed(top as f64));
                big = vec![("Received", speed(n.down)), ("Sent", speed(n.up))];
                facts = vec![("Link", if n.speed >= 1_000_000_000 { format!("{:.1} Gbit/s", n.speed as f64 / 1e9) } else { format!("{} Mbit/s", n.speed / 1_000_000) }), ("Kind", if n.radio { "Wi-Fi".into() } else { "Ethernet".into() })];
                for (i, a) in n.address.iter().take(2).enumerate() { facts.push((if a.contains(':') { "IPv6" } else { "IPv4" }, a.clone())); if i > 1 { break; } }
            }
        }
        let y = g.bottom() + 14.0;
        // No room for the details
        if r.w < 440.0 { facts.clear(); }
        let fw = if facts.is_empty() { 0.0 } else { (r.w * 0.36).clamp(150.0, 260.0) };
        let across = if !facts.is_empty() || r.w < 440.0 { 3 } else { 4 };
        let step = (r.w - fw - 12.0) / across as f32;
        for (n, (a, b)) in big.iter().enumerate() {
            let q = rect(r.x + (n % across) as f32 * step, y + (n / across) as f32 * 54.0, step - 6.0, 50.0);
            k.say(a, rect(q.x, q.y, q.w, 17.0), text(11.5), t.ash);
            let f = if width(b, Font(Face::Text, 19.0, 600)) > q.w { Font(Face::Text, 14.5, 600) } else { Font(Face::Text, 19.0, 600) };
            k.say(b, rect(q.x, q.y + 17.0, q.w, 28.0), f, t.strong);
        }
        for (n, (a, b)) in facts.iter().take(6).enumerate() {
            let y = y + n as f32 * 18.0;
            k.say(a, rect(r.right() - fw, y, 100.0, 17.0), text(11.5), t.ash);
            c.text(b, rect(r.right() - fw + 70.0, y, fw - 70.0, 17.0), text(11.5), t.text, Align::Right);
        }
    }
    fn chart(&self, k: &Kit, r: Rect, l: &[(&str, Color)], top: f32, says: &str) {
        let (c, t) = (k.c, k.t);
        k.card(r);
        let q = r.inset(1.0);
        c.clipped(q, || {
            for n in 1..4 { c.fill(rect(q.x, q.y + q.h * n as f32 / 4.0, q.w, 1.0), t.line.a(0.6)); }
            let step = q.w / 6.0;
            let off = (self.ticks % 10) as f32 / 10.0 * step;
            for n in 0..7 { c.fill(rect(q.x + n as f32 * step + step - off, q.y, 1.0, q.h), t.line.a(0.6)); }
        });
        for (key, ink) in l { k.graph(q, self.past(key), top, *ink); }
        k.say(says, rect(r.x + 11.0, r.y + 6.0, r.w - 22.0, 17.0), text(11.0), t.ash);
    }
    /// Heat map of the cores
    fn paint_cores(&self, k: &Kit, r: Rect) {
        let (c, t) = (k.c, k.t);
        let l = &self.snap.pc.cores;
        if l.is_empty() { return; }
        // Cells about twice as wide as high
        let across = (1..=l.len()).min_by_key(|n| { let rows = l.len().div_ceil(*n); let k = (r.w / *n as f32) / (r.h / rows as f32); ((k / 1.9).ln().abs() * 1000.0) as i32 + (n * rows - l.len()) as i32 * 300 }).unwrap_or(4);
        let rows = l.len().div_ceil(across);
        let (w, h) = ((r.w + 6.0) / across as f32 - 6.0, (r.h + 6.0) / rows as f32 - 6.0);
        for (n, v) in l.iter().enumerate() {
            let q = rect(r.x + (n % across) as f32 * (w + 6.0), r.y + (n / across) as f32 * (h + 6.0), w, h);
            k.card(q);
            c.round(q, k.round(11.0), t.ring.a(v * 0.22));
            // The curve stays below the words
            let low = if h > 44.0 { 22.0 } else { 0.0 };
            k.graph(rect(q.x + 1.0, q.y + 1.0 + low, q.w - 2.0, q.h - 2.0 - low), self.past(&format!("core {n}")), 1.0, t.ring);
            if h > 26.0 { k.say(&n.to_string(), rect(q.x + 9.0, q.y + 4.0, 30.0, 17.0), text(11.0), t.ash); c.text(&percent(*v), rect(q.x + 30.0, q.y + 4.0, w - 39.0, 17.0), medium(11.5), t.strong, Align::Right); }
        }
    }

    fn paint_toast(&self, k: &Kit) {
        let Some((s, fix)) = &self.toast else { return };
        let (c, t) = (k.c, k.t);
        let f = medium(12.5);
        let more = if *fix { width("Restart as administrator", medium(12.0)) + 34.0 } else { 0.0 };
        let w = (width(s, f) + 30.0 + more).min(self.w - 40.0);
        let r = rect((self.w + self.rail() - w) / 2.0, self.h - 54.0, w, 38.0);
        c.shadow(r, k.round(11.0), 12.0, t.shade(0.5));
        c.round(r, k.round(11.0), t.raised);
        t.edge(c, r, k.round(11.0));
        k.say(s, rect(r.x + 15.0, r.y, r.w - 24.0 - more, r.h), f, t.strong);
        k.hot(r, Hit::Sheet);
        if *fix { k.button("", "Restart as administrator", r.right() - 5.0, r.y + 5.0, true, true, Hit::Fix); }
    }
    fn paint_sheet(&self, k: &Kit, s: &Sheet) {
        let (c, t) = (k.c, k.t);
        k.hot(rect(0.0, 0.0, self.w, self.h), Hit::Sheet);
        c.fill(rect(0.0, 0.0, self.w, self.h), Color(0, if t.dark { 0.6 } else { 0.3 }));
        let wide: f32 = 400.0;
        let field = |high: f32| { let r = rect((self.w - wide) / 2.0, ((self.h - high) / 2.0).max(8.0), wide, high); c.shadow(r, k.round(14.0), 18.0, t.shade(0.6)); c.round(r, k.round(14.0), if t.dark { t.fold.mix(t.back.a(1.0), 0.35) } else { t.back.a(1.0) }); t.edge(c, r, k.round(14.0)); r };
        let head = |r: Rect, s: &str| k.say(s, rect(r.x + 20.0, r.y + 14.0, r.w - 40.0, 26.0), Font(Face::Text, 15.0, 600), t.strong);
        match s {
            Sheet::Run { admin } => {
                let r = field(172.0);
                head(r, "Run new task");
                let f = rect(r.x + 20.0, r.y + 50.0, r.w - 40.0, 34.0);
                c.round(f, k.round(9.0), t.card);
                c.edge(f, k.round(9.0), t.faint.seen(t.card, 3.0), 1.0);
                self.order.draw(c, &t, rect(f.x + 11.0, f.y, f.w - 22.0, f.h), text(13.0), "Program, folder, document or address", self.typing);
                k.hot(f, Hit::Order);
                let b = rect(r.x + 20.0, r.y + 96.0, 18.0, 18.0);
                if *admin { c.round(b, k.round(6.0), t.accent); c.glyph(sign::CHECK, b, 11.0, t.on_accent); } else { c.edge(b, k.round(6.0), if k.over(Hit::Admin) { t.ash } else { t.faint.seen(t.card, 3.0) }, 1.5); }
                c.switch(b, *admin);
                k.say("With administrator rights", rect(b.right() + 9.0, b.y - 2.0, 240.0, 22.0), text(12.5), t.text);
                k.hot(rect(b.x - 4.0, b.y - 5.0, 230.0, 28.0), Hit::Admin);
                let b = k.button("", "Run", r.right() - 16.0, r.bottom() - 42.0, true, !self.order.trim().is_empty(), Hit::Yes);
                k.button("", "Cancel", b - 8.0, r.bottom() - 42.0, false, true, Hit::No);
            }
            Sheet::Cores { name, mask, all, .. } => {
                let l: Vec<usize> = (0..64).filter(|n| all >> n & 1 == 1).collect();
                let r = field(50.0 + l.len().div_ceil(8) as f32 * 40.0 + 58.0);
                head(r, &format!("Cores for {name}"));
                for (i, n) in l.iter().enumerate() {
                    let q = rect(r.x + 20.0 + (i % 8) as f32 * 45.5, r.y + 50.0 + (i / 8) as f32 * 40.0, 41.0, 34.0);
                    let on = mask >> n & 1 == 1;
                    c.round(q, k.round(8.0), if on { t.accent } else if k.over(Hit::Core(*n)) { t.over() } else { t.card });
                    c.text(&n.to_string(), q, medium(12.5), if on { t.on_accent } else { t.ash }, Align::Center);
                    k.hot(q, Hit::Core(*n));
                }
                let b = k.button("", "Apply", r.right() - 16.0, r.bottom() - 42.0, true, true, Hit::Yes);
                k.button("", "Cancel", b - 8.0, r.bottom() - 42.0, false, true, Hit::No);
                let w = width("All cores", medium(12.0)) + 22.0;
                k.button("", "All cores", r.x + 20.0 + w, r.bottom() - 42.0, false, mask != all, Hit::AllCores);
            }
        }
    }
}
