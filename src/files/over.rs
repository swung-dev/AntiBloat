//! What takes the place of the list for a while: new names for many files, what takes space, and files that are there twice.
use super::{many::Many, paint::Kit, space::Space, twice::Twice, *};

pub(super) enum Over { Many(Box<Many>), Space(Box<Space>), Twice(Box<Twice>) }
impl Kit<'_> {
    pub(super) fn head(&self, a: Rect, s: &str, title: &str, more: &str) {
        let t = self.t;
        self.c.fill(rect(a.x - 2.0, a.y - 1.0, a.w + 8.0, a.h + 4.0), t.back.a(1.0));
        self.c.glyph(s, rect(a.x + 8.0, a.y + 4.0, 30.0, 32.0), 14.0, t.strong);
        let w = width(title, bold(15.0));
        self.say(title, rect(a.x + 42.0, a.y + 4.0, w + 4.0, 32.0), bold(15.0), t.strong);
        self.say(more, rect(a.x + 54.0 + w, a.y + 5.0, a.w - w - 110.0, 32.0), text(12.0), t.ash);
        let r = rect(a.right() - 38.0, a.y + 6.0, 28.0, 28.0);
        if self.over(&Hit::Over(0)) { self.c.round(r, self.round(8.0), t.over()); }
        self.c.glyph(sign::CLOSE, r, 9.0, t.ash);
        self.hot(r, Hit::Over(0));
    }
    /// A small switch with its name on it. Gives back where it ends.
    pub(super) fn chip(&self, s: &str, x: f32, y: f32, on: bool, h: Hit) -> f32 {
        let r = rect(x, y, width(s, medium(12.0)) + 20.0, 25.0);
        self.c.round(r, self.round(8.0), if on { self.t.accent } else if self.over(&h) { self.t.raised } else { self.t.fold });
        self.c.text(s, r, medium(12.0), if on { self.t.on_accent } else { self.t.text }, Align::Center);
        self.hot(r, h);
        r.right()
    }
    /// The button that does it. Ends at `right`.
    pub(super) fn main(&self, s: &str, right: f32, y: f32, can: bool, h: Hit) {
        let w = width(s, medium(12.5)) + 30.0;
        let r = rect(right - w, y, w, 30.0);
        self.c.round(r, self.round(8.0), if can { self.t.accent } else { self.t.fold });
        self.c.text(s, r, medium(12.5), if can { self.t.on_accent } else { self.t.ash }, Align::Center);
        if can { self.hot(r, h); }
    }
}
impl Files {
    pub(super) fn area(&self) -> Rect { self.whole() }
    pub(super) fn paint_over(&self, k: &Kit) {
        let a = self.area();
        match &self.over { Some(Over::Many(m)) => self.paint_many(k, m, a), Some(Over::Space(s)) => self.paint_space(k, s, a), Some(Over::Twice(w)) => self.paint_twice(k, w, a), None => {} }
    }
    pub(super) fn over_end(&mut self) { if self.over.take().is_some() { self.write_in(""); self.reload(); self.paint(); } }
    pub(super) fn over_act(&mut self, n: usize) {
        if n == 0 { return self.over_end(); }
        match &self.over { Some(Over::Many(_)) => self.many_act(n), Some(Over::Space(_)) => self.space_act(n), Some(Over::Twice(_)) => self.twice_act(n), None => {} }
    }
    /// `true`: the key was for this.
    pub(super) fn over_key(&mut self, k: VIRTUAL_KEY) -> bool {
        match k {
            VK_ESCAPE => self.over_end(),
            VK_TAB if self.typing.starts_with("many") => { let n = many::FIELDS.iter().position(|f| *f == self.typing).unwrap_or(0); self.write_in(many::FIELDS[(n + if win::held(VK_SHIFT) { 2 } else { 1 }) % 3]); self.line().all(); self.paint(); }
            VK_RETURN if matches!(self.over, Some(Over::Many(_))) => self.over_act(2),
            VK_BACK if self.typing.is_empty() && matches!(self.over, Some(Over::Space(_))) => self.over_act(1),
            VK_DOWN | VK_NEXT | VK_UP | VK_PRIOR if self.typing.is_empty() => self.over_wheel(match k { VK_DOWN => -1.0, VK_UP => 1.0, VK_NEXT => -6.0, _ => 6.0 }),
            // Nothing of the list behind it may be deleted or opened by mistake
            _ => return self.typing.is_empty(),
        }
        true
    }
    pub(super) fn over_wheel(&mut self, by: f32) { match &self.over { Some(Over::Many(_)) => self.many_scroll(by), Some(Over::Twice(_)) => self.twice_scroll(by), _ => {} } }
}
