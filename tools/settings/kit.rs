//! Widgets of the settings window.
use super::{Act, Settings};
use crate::ui::{Theme, draw::*, field::Field, sign};
use std::cell::RefCell;

pub struct Kit<'a> { pub c: &'a Canvas<'a>, pub t: Theme, pub hots: RefCell<Vec<(Rect, Act)>>, pub s: &'a Settings, /** Clip area for clicks */ pub view: std::cell::Cell<Rect>, /** The mark of the keyboard is drawn once, some things can be pressed in two places */ pub ringed: std::cell::Cell<bool> }

impl Kit<'_> {
    pub fn hot(&self, r: Rect, a: Act) {
        let v = self.view.get();
        let (y, b) = (r.y.max(v.y), r.bottom().min(v.bottom()));
        if b - y < 4.0 { return; }
        if self.s.focus.as_ref().is_some_and(|f| f.0 == a && f.1 == (r.x >= self.s.body.x)) && !self.ringed.replace(true) { self.c.edge(r.inset(-3.0), self.t.corner.min(10.0), self.t.accent, 1.5); }
        self.hots.borrow_mut().push((rect(r.x, y, r.w, b - y), a));
    }
    pub fn over(&self, a: &Act) -> bool { self.s.hover.as_ref() == Some(a) }
    pub fn seen(&self, y: f32, h: f32) -> bool { let v = self.view.get(); y + h > v.y && y < v.bottom() }
    pub fn card(&self, r: Rect) { self.c.round(r, self.t.corner.min(12.0), self.t.card); }
    pub fn say(&self, s: &str, x: f32, y: f32, w: f32, f: Font, c: Color) { self.c.text(s, rect(x, y, w, f.1 * 1.5), f, c, Align::Left); }
    /// Right-aligned at `right`, returns its left edge
    pub fn button(&self, label: &str, right: f32, y: f32, main: bool, a: Act) -> f32 {
        let w = width(label, medium(13.0)) + 30.0;
        let r = rect(right - w, y, w, 32.0);
        let on = self.over(&a);
        let (back, front) = if main { (if on { self.t.accent.mix(self.t.back.a(1.0), 0.14) } else { self.t.accent }, self.t.on_accent) } else { (if on { self.t.over() } else if self.t.dark { self.t.fold } else { self.t.raised }, self.t.strong) };
        self.c.round(r, self.t.corner.min(9.0), back);
        // On a white card grey alone is no button
        if !main && !self.t.dark { self.c.edge(r, self.t.corner.min(9.0), self.t.faint, 1.0); }
        self.c.text(label, r, medium(13.0), front, Align::Center);
        self.hot(r, a);
        r.x
    }
    pub fn small(&self, s: &str, x: f32, y: f32, on: bool, a: Act) {
        let r = rect(x, y, 30.0, 30.0);
        if self.over(&a) { self.c.round(r, self.t.corner.min(8.0), self.t.over()); }
        self.c.glyph(s, r, 14.0 * self.t.give(self.over(&a)), if on { self.t.accent } else { self.t.ash });
        self.hot(r, a);
    }
    pub fn switch(&self, x: f32, y: f32, on: bool, able: bool, a: Act) {
        let r = rect(x, y, 40.0, 22.0);
        // What Narrator reads
        self.c.switch(r, on);
        let k = if able { 1.0 } else { 0.35 };
        self.c.round(r, self.t.corner.min(11.0), if on { self.t.accent } else { self.t.faint }.a(k));
        self.c.round(rect(if on { x + 21.0 } else { x + 3.0 }, y + 3.0, 16.0, 16.0), self.t.corner.min(8.0), if on { self.t.on_accent } else { self.t.strong }.a(k));
        if able { self.hot(rect(x - 6.0, y - 8.0, 52.0, 38.0), a); }
    }
    pub fn tick(&self, x: f32, y: f32, on: bool, a: Act) { self.tick_if(x, y, on, true, a) }
    pub fn tick_if(&self, x: f32, y: f32, on: bool, able: bool, a: Act) {
        let (r, v) = (rect(x, y, 20.0, 20.0), if able { 1.0 } else { 0.35 });
        self.c.switch(r, on);
        if on { self.c.round(r, self.t.corner.min(6.0), self.t.accent.a(v)); self.c.glyph(sign::CHECK, r, 12.0, self.t.on_accent); } else { self.c.edge(r, self.t.corner.min(6.0), if self.over(&a) { self.t.strong } else { self.t.ash }.a(v), 1.5); }
        if able { self.hot(rect(x - 8.0, y - 8.0, 36.0, 36.0), a); }
    }
    /// Segmented control, right-aligned at `right`. A name that begins with ! gets a red sign.
    pub fn picks_wide(l: &[(&str, bool, Act)]) -> f32 { l.iter().map(|p| Self::pick_wide(p.0)).sum::<f32>() + 6.0 }
    fn pick_wide(s: &str) -> f32 { s.strip_prefix('!').map_or_else(|| width(s, medium(12.5)), |s| width(s, medium(12.5)) + 17.0) + 24.0 }
    /// `most`: the room there is, the buttons move closer together for it
    pub fn picks(&self, right: f32, y: f32, most: f32, l: &[(&str, bool, Act)]) {
        let less = ((Self::picks_wide(l) - most) / l.len().max(1) as f32).clamp(0.0, 20.0);
        let w: Vec<f32> = l.iter().map(|p| Self::pick_wide(p.0) - less).collect();
        let all = w.iter().sum::<f32>() + 6.0;
        let mut x = right - all;
        self.c.round(rect(x, y, all, 32.0), self.t.corner.min(9.0), self.t.fold);
        x += 3.0;
        for (p, w) in l.iter().zip(w) {
            let r = rect(x, y + 3.0, w, 26.0);
            if p.1 { self.c.round(r, self.t.corner.min(7.0), self.t.accent); } else if self.over(&p.2) { self.c.round(r, self.t.corner.min(7.0), self.t.over()); }
            let (name, ink) = (p.0.trim_start_matches('!'), if p.1 { self.t.on_accent } else { self.t.text });
            if name.len() < p.0.len() { let all = width(name, medium(12.5)) + 17.0; self.c.glyph(sign::WARNING, rect(r.x + (w - all) / 2.0 - 1.0, r.y, 14.0, r.h), 11.0, if p.1 { ink } else { self.t.bad }); self.c.text(name, rect(r.x + (w - all) / 2.0 + 17.0, r.y, all - 15.0, r.h), medium(12.5), ink, Align::Left); } else { self.c.text(name, r, medium(12.5), ink, Align::Center); }
            self.hot(r, p.2.clone());
            x += w;
        }
    }
    pub fn field(&self, r: Rect, name: &'static str, value: &Field, empty: &str) {
        let on = self.s.typing == name;
        self.c.round(r, self.t.corner.min(9.0), self.t.card);
        self.c.edge(r, self.t.corner.min(9.0), if on { self.t.strong } else { self.t.faint.seen(self.t.card, 3.0) }, 1.0);
        let x = r.x + if matches!(name, "find" | "seek") { self.c.glyph(sign::SEARCH, rect(r.x + 4.0, r.y, 28.0, r.h), 12.5, self.t.ash); 34.0 } else { 10.0 };
        let clear = matches!(name, "find" | "seek") && !value.is_empty();
        value.draw(self.c, &self.t, rect(x, r.y, r.right() - x - if clear { 34.0 } else { 8.0 }, r.h), text(13.0), empty, on);
        self.hot(r, Act::Type(name));
        if clear { self.small(sign::CLOSE, r.right() - 31.0, r.y + (r.h - 30.0) / 2.0, false, Act::Clear); }
    }
}
