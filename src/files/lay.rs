//! Where each item of a folder stands: in rows, in groups with a title, or in columns that run sideways.
use super::*;

pub const TITLE: f32 = 24.0; // the title of a group
const AFTER: f32 = 5.0; // and the air below it
/// `spots` and `heads` as if nothing was scrolled. `long`: how far it goes in the direction it scrolls.
#[derive(Default)]
pub struct Lay { pub spots: Vec<Rect>, pub heads: Vec<(String, usize, f32)>, pub long: f32, pub side: bool }
/// What the places depend on. While it is the same, they are.
pub type Key = (usize, usize, [u32; 4], See, usize);

impl Files {
    /// The least room an item takes, and its height.
    fn least(&self) -> (f32, f32) { let z = self.view.icon(); match self.view { See::Details | See::List => (self.body.w, paint::row()), See::Small => (180.0, paint::row()), See::Tiles => (196.0, 44.0), _ => (z + 24.0, z + 40.0) } }
    /// Has to run before anything asks for places.
    pub fn fit(&mut self) {
        self.body = self.room();
        let (t, b) = (self.tab(), self.body);
        let key: Key = (self.tab, t.items.len(), [b.x, b.y, b.w, b.h].map(f32::to_bits), self.view, t.groups.len());
        if self.laid == Some(key) { return; }
        self.lay = self.place_all();
        self.laid = Some(key);
    }
    fn place_all(&self) -> Lay {
        let (t, b, n) = (self.tab(), self.body, self.tab().items.len());
        let (least, h) = self.least();
        if self.view == See::List {
            // As wide as the names need. The first ones speak for the rest
            let ext = cfg().on("files_ext");
            let w = t.items.iter().take(300).map(|i| width(i.shown(ext), text(12.5))).fold(90.0, f32::max).min(300.0) + 38.0;
            let rows = ((b.h - 10.0) / h).floor().max(1.0) as usize;
            return Lay { spots: (0..n).map(|i| rect(b.x + (i / rows) as f32 * w, b.y + (i % rows) as f32 * h, w, h)).collect(), heads: vec![], long: n.div_ceil(rows) as f32 * w + 10.0, side: true };
        }
        let all = if self.grid() { b.w - 8.0 } else { b.w };
        let c = if self.grid() { (all / least).floor().max(1.0) as usize } else { 1 };
        let w = all / c as f32;
        let one = [(String::new(), n)];
        let (mut l, mut y) = (Lay { spots: Vec::with_capacity(n), ..Default::default() }, b.y);
        for (title, count) in if t.groups.is_empty() { &one[..] } else { &t.groups[..] } {
            if !title.is_empty() { l.heads.push((title.clone(), *count, y)); y += TITLE; }
            l.spots.extend((0..*count).map(|i| rect(b.x + (i % c) as f32 * w, y + (i / c) as f32 * h, w, h)));
            y += count.div_ceil(c) as f32 * h + if title.is_empty() { 0.0 } else { AFTER };
        }
        l.spots.truncate(n); // never a place without an item
        l.long = y - b.y + 52.0; // the pill stands in front of the end
        l
    }
    /// How far the picture is moved.
    pub fn off(&self) -> (f32, f32) { let s = self.tab().scroll.now(); if self.lay.side { (s, 0.0) } else { (0.0, s) } }
    pub fn place(&self, n: usize) -> Rect { self.lay.spots.get(n).copied().unwrap_or_default() }
    /// The items on the screen, and where.
    pub fn seen(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let (b, (ox, oy), side) = (self.body, self.off(), self.lay.side);
        let from = self.lay.spots.partition_point(|r| if side { r.right() - ox <= b.x } else { r.bottom() - oy <= b.y });
        self.lay.spots.iter().enumerate().skip(from).map(move |(n, r)| (n, Rect { x: r.x - ox, y: r.y - oy, ..*r })).take_while(move |(_, r)| if side { r.x < b.right() } else { r.y < b.bottom() })
    }
    /// All of it, and what of it fits on the screen.
    pub fn span(&self) -> (f32, f32) { (self.lay.long, if self.lay.side { self.body.w } else { self.body.h }) }
    pub fn scroll_to(&mut self, y: f32, ms: f32) { self.fit(); let (all, room) = self.span(); self.tab_mut().scroll.go(y.clamp(0.0, (all - room).max(0.0)), ms); win::animate(self.me); }
    /// Brings the item with the focus into view.
    pub fn see(&mut self) {
        self.fit();
        let (r, b, s) = (self.place(self.tab().at), self.body, self.tab().scroll.to);
        let (from, to, room, end) = if self.lay.side { (r.x - b.x, r.right() - b.x, b.w, 6.0) } else { (r.y - b.y, r.bottom() - b.y, b.h, 48.0) };
        if from < s { self.scroll_to(from - 6.0, 140.0) } else if to > s + room - end { self.scroll_to(to - room + end, 140.0) }
    }
    /// Where an arrow key leads: up and down keep to the column, also across groups with half a row at the end.
    pub fn beside(&self, dx: isize, dy: isize) -> isize {
        let (n, at) = (self.tab().items.len() as isize, self.tab().at as isize);
        if n == 0 { return 0; }
        let rows = || { let x = self.place(0).x; self.lay.spots.iter().take_while(|r| r.x == x).count() as isize };
        if self.lay.side { return (at + dy + dx * rows()).clamp(0, n - 1); }
        if dy == 0 { return if self.grid() { (at + dx).clamp(0, n - 1) } else { at }; }
        let me = self.place(at as usize);
        let mut i = at;
        while (0..n).contains(&i) && self.place(i as usize).y == me.y { i += dy; }
        if !(0..n).contains(&i) { return at; }
        let y = self.place(i as usize).y;
        let mut best = i;
        while (0..n).contains(&i) && self.place(i as usize).y == y { if (self.place(i as usize).x - me.x).abs() < (self.place(best as usize).x - me.x).abs() { best = i; } i += dy; }
        best
    }
    /// About as many items as the screen shows.
    pub fn page(&self) -> isize { (self.seen().count() as isize - if self.grid() { 2 } else { 3 }).max(1) }
}
