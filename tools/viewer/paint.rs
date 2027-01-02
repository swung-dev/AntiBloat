//! Drawing of the viewer.
use super::*;
use crate::ui::{Theme, theme};
use std::cell::RefCell;

pub const TOP: f32 = 36.0; // name and window buttons
const BAR: f32 = 42.0;
const STRIP: f32 = 60.0;
pub const THUMB: f32 = 54.0; // one small picture in the strip
const SIDE: f32 = 44.0; // the arrows left and right
const INFO: f32 = 224.0;
pub(super) const B: f32 = 30.0; // a button
const EDGE: f32 = 18.0; // room for the shadow of the bar that floats

pub(super) struct Kit<'a> { pub(super) c: &'a Canvas<'a>, pub(super) t: Theme, hots: RefCell<Vec<(Rect, Hit)>>, hover: Option<Hit> }
impl Kit<'_> {
    pub(super) fn over(&self, h: Hit) -> bool { self.hover == Some(h) }
    pub(super) fn hot(&self, r: Rect, h: Hit) { self.hots.borrow_mut().push((r, h)); }
    /// Around the button that Tab has chosen
    fn ring(&self, focus: Option<Hit>) { if let Some(r) = focus.and_then(|f| self.hots.borrow().iter().find(|h| h.1 == f).map(|h| h.0)) { self.c.edge(r.inset(-1.0), self.t.corner.min(9.0), self.t.mark(), 2.0); } }
    pub(super) fn button(&self, s: &str, x: f32, y: f32, size: f32, lit: bool, h: Hit) {
        let (r, over) = (rect(x, y, B, B), self.hover == Some(h));
        if over { self.c.round(r, self.t.corner.min(8.0), self.t.over()); } else if lit { self.c.round(r, self.t.corner.min(8.0), self.t.fold); }
        self.c.glyph(s, r, size * self.t.give(over), if h == Hit::Bin && over { self.t.bad } else { self.t.strong });
        self.hot(r, h);
    }
    /// A word to press. Returns where the next one goes.
    pub(super) fn chip(&self, s: &str, x: f32, y: f32, on: bool, h: Hit) -> f32 {
        let r = rect(x, y, width(s, medium(12.0)) + 20.0, 28.0);
        self.c.round(r, self.t.corner.min(8.0), if on { self.t.accent } else if self.over(h) { self.t.over() } else { self.t.fold });
        self.c.text(s, r, medium(12.0), if on { self.t.on_accent } else { self.t.text }, Align::Center);
        self.hot(r, h);
        r.right() + 4.0
    }
    pub(super) fn slider(&self, r: Rect, part: f32, h: Hit) {
        let (over, y) = (self.hover == Some(h), r.y + r.h / 2.0);
        let thick = if over { 5.0 } else { 3.0 };
        self.c.round(rect(r.x, y - thick / 2.0, r.w, thick), thick / 2.0, self.t.faint);
        self.c.round(rect(r.x, y - thick / 2.0, (r.w * part).max(thick), thick), thick / 2.0, self.t.ring);
        if over { self.c.round(rect(r.x + r.w * part - 6.0, y - 6.0, 12.0, 12.0), 6.0, self.t.strong); }
        self.hot(r, h);
    }
}
/// 1:05 or 1:02:05
fn clock(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

impl Viewer {
    fn info(&self) -> f32 { if cfg().viewer.info && self.clip.is_none() && self.full.is_none() && self.w > 640.0 { INFO } else { 0.0 } }
    fn bar(&self) -> f32 { if self.clip.is_some() { clip::BARS } else { BAR } }
    pub fn stage_top(&self) -> f32 { if self.full.is_some() { 0.0 } else { TOP } }
    pub fn strip_at(&self) -> Option<Rect> { (cfg().viewer.strip && self.clip.is_none() && self.full.is_none() && self.list.len() > 1).then(|| rect(0.0, self.h - BAR - STRIP, self.w, STRIP)) }
    fn room(&self) -> Rect { if self.full.is_some() { return rect(0.0, 0.0, self.w, self.h); } rect(0.0, TOP, self.w - self.info(), (self.h - TOP - self.bar() - self.strip_at().map_or(0.0, |s| s.h)).max(1.0)) }
    pub fn inner(&self) -> Rect { let r = self.room(); if self.full.is_some() { return r; } rect(r.x + SIDE, r.y + 2.0, (r.w - 2.0 * SIDE).max(1.0), (r.h - 10.0).max(1.0)) }

    pub fn paint(&mut self) {
        // Nobody sees it
        if self.surface.w == 0 || unsafe { IsIconic(self.me) }.as_bool() { return; }
        let t = theme().whole();
        let full = self.full.is_some();
        let hots = RefCell::new(vec![]);
        self.surface.draw(self.scale, |c| {
            c.clear(if full { Color(0x000000, 1.0) } else { t.back.a(1.0) });
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover };
            c.clipped(self.room(), || self.paint_stage(&k));
            if !full {
                self.paint_sides(&k);
                self.paint_info(&k);
                self.paint_strip(&k);
                self.paint_bar(&k, rect(0.0, self.h - self.bar(), self.w, self.bar()));
                self.paint_top(&k);
            } else if let Some(s) = self.toast.as_ref().filter(|_| self.shape.is_none()) { let w = width(s, medium(13.0)) + 32.0; let r = rect((self.w - w) / 2.0, 28.0, w, 32.0); c.round(r, 10.0, t.back.a(0.85)); c.text(s, r, medium(13.0), t.strong, Align::Center); if self.blocked { k.chip(waiting::ALLOW, r.right() + 8.0, r.y + 2.0, true, Hit::Allow); } }
            if !full { k.ring(self.focus); }
            hots.replace(k.hots.into_inner());
        });
        self.hots = hots.into_inner();
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
        self.paint_lid();
    }
    fn paint_lid(&mut self) {
        if self.full.is_none() || !self.lit { self.lids.clear(); if win::visible(self.lid) { win::hide(self.lid); } return; }
        let (t, s) = (theme().whole(), self.scale);
        let w = (self.w - 40.0).min(720.0);
        self.float.size(((w + 2.0 * EDGE) * s) as i32, ((BAR + 2.0 * EDGE) * s) as i32);
        let hots = RefCell::new(vec![]);
        self.float.draw(s, |c| {
            let r = rect(EDGE, EDGE, w, BAR);
            c.clear(Color(0, 0.0));
            c.shadow(r, t.corner, 14.0, t.shade(0.5));
            c.round(r, t.corner, t.back.a(1.0));
            t.edge(c, r, t.corner);
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover };
            self.paint_bar(&k, r);
            k.ring(self.focus);
            hots.replace(k.hots.into_inner());
        });
        self.lids = hots.into_inner();
        let me = win::rect_of(self.me);
        self.float.show(self.lid, (me.left + me.right - self.float.w) / 2, me.bottom - self.float.h, 1.0);
        if !win::visible(self.lid) && !crate::DRY { unsafe { let _ = ShowWindow(self.lid, SW_SHOWNA); } }
    }

    fn paint_top(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        let big = unsafe { IsZoomed(self.me).as_bool() };
        for (n, (s, h)) in [("\u{E8BB}", Hit::Close), (if big { "\u{E923}" } else { "\u{E922}" }, Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = k.hover == Some(h);
            if over { c.fill(r, if h == Hit::Close { Color(0xC42B1C, 1.0) } else { t.over() }); }
            c.glyph(s, r, 9.5, if over && h == Hit::Close { Color(0xFFFFFF, 1.0) } else { ink });
            k.hot(r, h);
        }
        let name = self.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let after = self.toast.clone().unwrap_or_else(|| if self.list.len() > 1 { format!("{} of {}", self.at + 1, self.list.len()) } else { String::new() });
        let (f, room) = (medium(12.5), w - 42.0 * 3.0 - 40.0);
        let more = width(&after, text(12.0)) + if self.toast.is_some() && self.blocked { 100.0 } else { 0.0 };
        let n = width(&name, f).min((room - more - 14.0).max(40.0));
        c.text(&name, rect(14.0, 0.0, n + 2.0, TOP), f, ink, Align::Left);
        c.text(&after, rect(14.0 + n + 12.0, 0.0, more + 4.0, TOP), text(12.0), if self.toast.is_some() { t.strong } else { t.ash }, Align::Left);
        if self.toast.is_some() && self.blocked { k.chip(waiting::ALLOW, 14.0 + n + 12.0 + width(&after, text(12.0)) + 12.0, (TOP - 28.0) / 2.0, true, Hit::Allow); }
    }
    fn paint_sides(&self, k: &Kit) {
        if self.list.len() < 2 || self.trim.is_some() || self.clip.is_some() { return; }
        let r = self.room();
        for (s, x, h) in [(sign::LEFT, r.x, Hit::Left), (sign::RIGHT, r.right() - SIDE, Hit::Right)] {
            let over = k.hover == Some(h);
            if over { k.c.round(rect(x + 7.0, r.y + r.h / 2.0 - 26.0, SIDE - 14.0, 52.0), k.t.corner.min(10.0), k.t.over()); }
            k.c.glyph(s, rect(x, r.y + r.h / 2.0 - 26.0, SIDE, 52.0), 15.0, if over { k.t.strong } else { k.t.ash });
            k.hot(rect(x, r.y, SIDE, r.h), h);
        }
    }

    fn paint_stage(&self, k: &Kit) {
        let (c, t, r) = (k.c, if self.full.is_some() { Theme { strong: Color(0xFFFFFF, 1.0), ash: Color(0xFFFFFF, 0.6), ..k.t } } else { k.t }, self.inner());
        let (mid, y) = (r.x, r.y + r.h / 2.0);
        if let Some(e) = &self.wrong {
            c.glyph("\u{E7BA}", rect(mid, y - 74.0, r.w, 40.0), 28.0, t.ash);
            let (e, more) = e.split_once('\n').unwrap_or((e, ""));
            c.text(e, rect(mid, y - 26.0, r.w, 24.0), medium(13.5), t.strong, Align::Center);
            // Two rows of it in a narrow window
            let (long, f) = (width(more, text(12.5)), text(12.5));
            let cut = if long > r.w { more.match_indices(' ').map(|m| m.0).take_while(|n| width(&more[..*n], f) <= r.w).last().unwrap_or(more.len()) } else { more.len() };
            for (n, s) in [&more[..cut], more[cut..].trim_start()].into_iter().enumerate() { c.text(s, rect(mid, y - 2.0 + n as f32 * 18.0, r.w, 18.0), f, t.ash, Align::Center); }
            let (s, f) = ("Open in another app", medium(12.5));
            let w = width(s, f) + 28.0;
            let b = rect(mid + (r.w - w) / 2.0, y + if more.is_empty() { 10.0 } else { 42.0 }, w, 30.0);
            c.round(b, t.corner.min(9.0), if k.hover == Some(Hit::Other) { t.over() } else { t.fold });
            c.text(s, b, f, t.strong, Align::Center);
            return k.hot(b, Hit::Other);
        }
        if let Some(s) = &self.shot {
            let l = self.lies();
            if s.clear { c.checker(l, 9.0, if t.dark { [Color(0x1C1C1C, 1.0), Color(0x2A2A2A, 1.0)] } else { [Color(0xFFFFFF, 1.0), Color(0xE6E6E6, 1.0)] }); }
            let sharp = self.sharp.as_ref().filter(|i| self.wanted().is_some_and(|(w, h)| (w.abs_diff(i.w), h.abs_diff(i.h)) <= (1, 1)));
            c.image(sharp.or(self.frame.as_ref()).unwrap_or(&s.pic), l, 0.0, 1.0);
            self.paint_pair(k);
            return self.paint_trim(k);
        }
        if self.clip.is_some() { return self.paint_clip(k); }
        // Not at once, most are there before anybody could read it
        if self.kind == Kind::Picture && self.since.elapsed().as_millis() >= SLOW as u128 { return c.text("Opening", rect(mid, y - 12.0, r.w, 24.0), medium(13.0), t.ash, Align::Center); }
        if self.kind != Kind::Music { return; }
        let z = (r.h * 0.62).clamp(60.0, 300.0).min(r.w);
        let a = rect(mid + (r.w - z) / 2.0, y - z / 2.0 - 28.0, z, z);
        let (p, px) = (format!("view:0:{}", self.path().display()), (z * self.scale).round() as i32);
        match shell::icon(&p, px).filter(|i| i.w.min(i.h) as f32 > px as f32 * 0.4 && i.data[3] > 250) {
            Some(i) => { let s = (a.w / i.w as f32).min(a.h / i.h as f32); let (w, h) = (i.w as f32 * s, i.h as f32 * s); let q = rect(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h); c.image(&i, q, t.corner, 1.0); c.edge(q, t.corner, t.strong.a(0.1), 1.0); }
            None => { c.round(a, t.corner, t.card); t.edge(c, a, t.corner); c.glyph(sign::NOTE, a, z * 0.26, t.ash); }
        }
        let said = |n: &str| self.about.iter().find(|x| x.0 == n).map(|x| x.1.clone());
        let title = said("Title").unwrap_or_else(|| self.path().file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        c.text(&title, rect(mid, a.bottom() + 14.0, r.w, 24.0), bold(15.0), t.strong, Align::Center);
        let by = [said("Artist"), said("Album")].into_iter().flatten().collect::<Vec<_>>().join("  \u{2013}  ");
        c.text(&by, rect(mid, a.bottom() + 38.0, r.w, 20.0), text(12.5), t.ash, Align::Center);
    }

    fn paint_bar(&self, k: &Kit, r: Rect) {
        if self.trim.is_some() { return self.paint_trim_bar(k, r); }
        if self.clip.is_some() { return self.paint_clip_bar(k, r); }
        let (c, t) = (k.c, k.t);
        let y = r.y + (r.h - B) / 2.0;
        let (mut l, mut e) = (r.x + 8.0, r.right() - 8.0);
        let mut right = |s: &str, size: f32, lit: bool, h: Hit| { e -= B + 2.0; k.button(s, e, y, size, lit, h); };
        right("\u{E712}", 13.0, false, Hit::More);
        right(if self.full.is_some() { "\u{E73F}" } else { "\u{E740}" }, 12.5, false, Hit::Full);
        if self.full.is_none() {
            if self.w > 640.0 { right("\u{E946}", 13.0, cfg().viewer.info, Hit::Info); }
            if self.list.len() > 1 { right("\u{E8B9}", 13.0, cfg().viewer.strip, Hit::Strip); }
        }
        if let Some(p) = &self.play {
            let (at, long, wide) = (p.at(), p.long(), r.w > 600.0);
            if self.shape.is_some() && self.full.is_none() { right("\u{E70F}", 12.5, false, Hit::Edit); }
            right("\u{E8EE}", 12.5, self.again, Hit::Again);
            if wide { e -= 78.0; k.slider(rect(e, y + 5.0, 64.0, 20.0), if self.loud.1 { 0.0 } else { self.loud.0 }, Hit::Loud); e -= 6.0; }
            e -= B; k.button(crate::shell::sound_sign(Some(self.loud)), e, y, 13.5, false, Hit::Mute);
            if self.list.len() > 1 { k.button(sign::BACK, l, y, 12.0, false, Hit::Back); l += B + 2.0; }
            k.button(if p.plays() { sign::PAUSE } else { sign::PLAY }, l, y, 14.0, false, Hit::Play); l += B + 2.0;
            if self.list.len() > 1 { k.button(sign::NEXT, l, y, 12.0, false, Hit::Next); l += B + 2.0; }
            let (a, b, f) = (clock(at), clock(long), text(12.0));
            let w = width(&clock(long.max(at)).replace(|c: char| c.is_ascii_digit(), "0"), f) + 4.0;
            c.text(&a, rect(l + 6.0, r.y, w, r.h), f, t.text, Align::Right);
            c.text(&b, rect(e - w - 10.0, r.y, w, r.h), f, t.ash, Align::Left);
            let line = rect(l + w + 18.0, y + 5.0, (e - w - 22.0) - (l + w + 18.0), 20.0);
            if line.w > 20.0 { k.slider(line, if long > 0.0 { (at / long).clamp(0.0, 1.0) as f32 } else { 0.0 }, Hit::Seek); }
            return;
        }
        right(sign::BIN, 13.0, false, Hit::Bin);
        if self.list.len() > 1 { k.button(sign::LEFT, l, y, 12.0, false, Hit::Back); l += B + 2.0; k.button(sign::RIGHT, l, y, 12.0, false, Hit::Next); l += B + 2.0; }
        if self.shot.is_none() { return; }
        let one = (self.z() - 1.0).abs() < 0.01 && self.whole() < 0.99;
        let all = 5.0 * (B + 2.0) + 50.0;
        let mut x = (r.x + (r.w - all) / 2.0).max(l + 8.0);
        if x + all > e { return; }
        k.button("\u{E71F}", x, y, 13.0, false, Hit::Out); x += B + 2.0;
        c.text(&format!("{:.0}%", self.z() * 100.0), rect(x, r.y, 48.0, r.h), text(12.0), t.text, Align::Center); x += 50.0;
        for (s, size, h) in [("\u{E8A3}", 13.0, Hit::In), (if one { "\u{E9A6}" } else { "\u{E799}" }, 13.0, Hit::Fit), ("\u{E7AD}", 12.5, Hit::Turn), ("\u{E8AB}", 12.5, Hit::Flip)] { k.button(s, x, y, size, false, h); x += B + 2.0; }
    }

    fn paint_strip(&self, k: &Kit) {
        let Some(r) = self.strip_at() else { return };
        let (c, t, s) = (k.c, k.t, self.strip.now());
        let all = self.list.len() as f32 * THUMB;
        let x0 = if all < r.w - 20.0 { (r.w - all) / 2.0 } else { 10.0 - s };
        let from = ((-x0) / THUMB).floor().max(0.0) as usize;
        let px = (46.0 * self.scale).round() as i32;
        for (n, p) in self.list.iter().enumerate().skip(from) {
            let q = rect(x0 + n as f32 * THUMB + 3.0, r.y + 5.0, THUMB - 6.0, THUMB - 6.0);
            if q.x > r.w { break; }
            let (on, over) = (n == self.at, k.hover == Some(Hit::Thumb(n)));
            c.round(q, t.corner.min(8.0), if over { t.over() } else { t.card });
            let a = format!("view:0:{}", p.display());
            let i = shell::icon(&a, px).or_else(|| shell::bare(&a, px).then(|| shell::icon(kind(p)?.icon(), px)).flatten());
            if let Some(i) = i { let z = (q.w - 4.0) / i.w.max(i.h) as f32; let (w, h) = (i.w as f32 * z, i.h as f32 * z); c.image(&i, rect(q.x + (q.w - w) / 2.0, q.y + (q.h - h) / 2.0, w, h), 4.0, if on || over { 1.0 } else { 0.72 }); }
            if on { c.edge(q, t.corner.min(8.0), t.strong, 1.5); }
            k.hot(q, Hit::Thumb(n));
        }
    }
    fn paint_info(&self, k: &Kit) {
        let i = self.info();
        if i == 0.0 { return; }
        let (c, t, room) = (k.c, k.t, self.room());
        let r = rect(self.w - i, room.y + 2.0, i - 10.0, room.h - 8.0);
        c.round(r, t.corner.min(11.0), t.card);
        t.edge(c, r, t.corner.min(11.0));
        let (x, w, mut y) = (r.x + 14.0, r.w - 28.0, r.y + 14.0);
        let name = self.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        y += c.lines(&name, rect(x, y, w, 54.0), medium(13.0), t.strong) + 10.0;
        let real = self.shot.as_ref().map(|s| ("Pixels", format!("{} \u{00D7} {}", s.real.0, s.real.1))).or(self.shape.map(|s| ("Pixels", format!("{} \u{00D7} {}", s.0, s.1))));
        let time = files::list::one(self.path()).map(|f| ("Modified", files::list::time_text(f.time)));
        let rest = self.about.iter().filter(|a| !matches!(a.0, "Pixels" | "Width" | "Height" | "Size")).cloned();
        let size = files::list::one(self.path()).map(|f| ("Size", files::list::size_text(f.size)));
        for (a, b) in real.into_iter().chain(size).chain(rest).chain(time).chain(self.path().parent().map(|p| ("Folder", p.to_string_lossy().to_string()))) {
            if y > r.bottom() - 30.0 { break; }
            c.text(a, rect(x, y, 74.0, 18.0), text(11.5), t.ash, Align::Left);
            y += c.lines(&b, rect(x + 74.0, y + 1.0, w - 74.0, 50.0), text(12.0), t.text).max(17.0) + 4.0;
        }
    }
}

#[cfg(test)]
mod tests { #[test] fn times() { assert_eq!([0.0, 65.4, 600.0, 3725.0, -3.0].map(super::clock), ["0:00", "1:05", "10:00", "1:02:05", "0:00"]); } }
