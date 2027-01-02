//! Item layout: rows, a grid with group titles, or columns that scroll sideways.
use super::*;

pub const TITLE: f32 = 29.0; // the title of a group
const AFTER: f32 = 5.0; // and the air below it
/// `spots` and `heads` are unscrolled. `long`: extent in the scroll direction.
#[derive(Default)]
pub struct Lay { pub spots: Vec<Rect>, pub heads: Vec<(String, usize, f32)>, pub long: f32, pub side: bool, /** Column of names in the details, as wide as they need */ pub name: f32 }
/// Everything the layout depends on. Same key: reuse it.
pub type Key = (usize, usize, [u32; 4], See, usize);

impl Files {
    fn least(&self) -> (f32, f32) { let z = self.view.icon(); match self.view { See::Details | See::List => (self.body.w, paint::row()), See::Small => (180.0, paint::row()), See::Tiles => (196.0, 44.0), _ => (z + 24.0, z + 40.0) } }
    /// Call before reading any position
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
            // Column width from the longest of the first names
            let ext = cfg().on("files_ext");
            let w = t.items.iter().take(300).map(|i| width(&i.label(ext), text(12.5))).fold(90.0, f32::max).min(300.0) + 38.0;
            let rows = ((b.h - 10.0) / h).floor().max(1.0) as usize;
            return Lay { spots: (0..n).map(|i| rect(b.x + (i / rows) as f32 * w, b.y + (i % rows) as f32 * h, w, h)).collect(), heads: vec![], long: n.div_ceil(rows) as f32 * w + 10.0, side: true, name: 0.0 };
        }
        let all = if self.grid() { b.w - 8.0 } else { b.w };
        let c = if self.grid() { (all / least).floor().max(1.0) as usize } else { 1 };
        let w = all / c as f32;
        let one = [(String::new(), n)];
        let (mut l, mut y) = (Lay { spots: Vec::with_capacity(n), ..Default::default() }, b.y);
        for (title, count) in if t.groups.is_empty() { &one[..] } else { &t.groups[..] } {
            if !title.is_empty() { l.heads.push((title.clone(), *count, y)); y += TITLE; }
            // Folded: its items have no height, and nothing can reach them
            if t.shut.contains(title) { l.spots.extend((0..*count).map(|_| rect(b.x, y, w, 0.0))); y += AFTER; continue; }
            l.spots.extend((0..*count).map(|i| rect(b.x + (i % c) as f32 * w, y + (i / c) as f32 * h, w, h)));
            y += count.div_ceil(c) as f32 * h + if title.is_empty() { 0.0 } else { AFTER };
        }
        if self.view == See::Details { let ext = cfg().on("files_ext"); l.name = t.items.iter().take(400).map(|i| width(&i.label(ext), text(12.5))).fold(0.0, f32::max).clamp(210.0, 470.0) + 50.0; }
        l.spots.truncate(n); // never a place without an item
        l.long = y - b.y + 52.0; // the pill stands in front of the end
        l
    }
    /// Columns of the details from the right (title, width, sort key), the width of the names, and the width of a row
    pub fn table(&self) -> (Vec<(&'static str, f32, Option<By>)>, f32, f32) {
        let (b, place, [size, kind, time]) = (self.body, &self.tab().place, self.columns());
        let (bin, found) = (*place == Place::Bin, matches!(place, Place::Find(..)));
        let mut cols = vec![("Size", size, Some(By::Size))];
        if (bin || found) && b.w > 480.0 { cols.push((if bin { "Was in" } else { "Folder" }, (b.w * 0.3).min(260.0), None)); } else if b.w > 540.0 { cols.push(("Type", kind, Some(By::Kind))); }
        if b.w > 380.0 { cols.push((if bin { "Deleted" } else { "Date modified" }, time, Some(By::Time))); }
        let ends: f32 = cols.iter().map(|c| c.1).sum();
        // The columns stand together at the left. The strip that stays free at the right is where a selection starts; one long name doesn't take it.
        let room = b.w - ends;
        let name = (room - (b.w * 0.18).min(180.0)).max((room - 12.0).min(200.0)).min(self.lay.name);
        (cols, name, name + ends)
    }
    /// On the icon or the name, which drag the file. The rest of a row or cell starts a selection, as in File Explorer.
    pub fn grips(&self, n: usize, at: (f32, f32)) -> bool {
        let Some(i) = self.tab().items.get(n) else { return false };
        let (r, (ox, oy), z) = (self.place(n), self.off(), self.view.icon());
        let (x, y) = (at.0 + ox - r.x, at.1 + oy - r.y);
        let long = width(&i.label(cfg().on("files_ext")), text(12.5));
        match self.view {
            See::Details => x < 33.0 + long.min(self.table().1 - 33.0),
            See::List | See::Small | See::Tiles => x < z + 17.0 + long,
            _ => { let x = (x - r.w / 2.0).abs() * 2.0; if y < z + 6.0 { x < z } else { x < long } }
        }
    }
    pub fn off(&self) -> (f32, f32) { let s = self.tab().scroll.now(); if self.lay.side { (s, 0.0) } else { (0.0, s) } }
    pub fn place(&self, n: usize) -> Rect { self.lay.spots.get(n).copied().unwrap_or_default() }
    pub fn seen(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let (b, (ox, oy), side) = (self.body, self.off(), self.lay.side);
        let from = self.lay.spots.partition_point(|r| if side { r.right() - ox <= b.x } else { r.bottom() - oy <= b.y });
        self.lay.spots.iter().enumerate().skip(from).map(move |(n, r)| (n, Rect { x: r.x - ox, y: r.y - oy, ..*r })).take_while(move |(_, r)| if side { r.x < b.right() } else { r.y < b.bottom() }).filter(|(_, r)| r.h > 0.0)
    }
    /// In a folded group
    pub fn away(&self, n: usize) -> bool { self.lay.spots.get(n).is_some_and(|r| r.h == 0.0) }
    /// Folds a group or opens it again. What is inside is no longer chosen.
    pub fn fold(&mut self, title: &str) {
        let t = self.tab_mut();
        if !t.shut.remove(title) { t.shut.insert(title.into()); }
        self.laid = None;
        self.fit();
        let gone: HashSet<PathBuf> = (0..self.tab().items.len()).filter(|n| self.away(*n)).map(|n| self.tab().items[n].path.clone()).collect();
        self.tab_mut().chosen.retain(|p| !gone.contains(p));
        self.weigh();
        self.pill();
        let s = self.tab().scroll.to;
        self.scroll_to(s, 0.0);
    }
    pub fn span(&self) -> (f32, f32) { (self.lay.long, if self.lay.side { self.body.w } else { self.body.h }) }
    pub fn scroll_to(&mut self, y: f32, ms: f32) { self.fit(); let (all, room) = self.span(); self.tab_mut().scroll.go(y.clamp(0.0, (all - room).max(0.0)), ms); win::animate(self.me); }
    pub fn see(&mut self) {
        self.fit();
        // Something new in a folded group
        if self.away(self.tab().at) { let at = self.tab().at; let mut n = 0; let title = self.tab().groups.iter().find(|g| { n += g.1; at < n }).map(|g| g.0.clone()); if let Some(t) = title { self.fold(&t); } }
        let (r, b, s) = (self.place(self.tab().at), self.body, self.tab().scroll.to);
        let (from, to, room, end) = if self.lay.side { (r.x - b.x, r.right() - b.x, b.w, 6.0) } else { (r.y - b.y, r.bottom() - b.y, b.h, 48.0) };
        if from < s { self.scroll_to(from - 6.0, 140.0) } else if to > s + room - end { self.scroll_to(to - room + end, 140.0) }
    }
    /// Arrow keys. Up and down stay in the column, also across a half-filled row.
    pub fn beside(&self, dx: isize, dy: isize) -> isize {
        let (n, at) = (self.tab().items.len() as isize, self.tab().at as isize);
        if n == 0 { return 0; }
        let rows = || { let x = self.place(0).x; self.lay.spots.iter().take_while(|r| r.x == x).count() as isize };
        if self.lay.side { return (at + dy + dx * rows()).clamp(0, n - 1); }
        if dy == 0 { if !self.grid() { return at; } let mut i = at + dx; while (0..n).contains(&i) && self.away(i as usize) { i += dx; } return if (0..n).contains(&i) { i } else { at }; }
        let me = self.place(at as usize);
        let mut i = at;
        while (0..n).contains(&i) && (self.place(i as usize).y == me.y || self.away(i as usize)) { i += dy; }
        if !(0..n).contains(&i) { return at; }
        let y = self.place(i as usize).y;
        let mut best = i;
        while (0..n).contains(&i) && self.place(i as usize).y == y && !self.away(i as usize) { if (self.place(i as usize).x - me.x).abs() < (self.place(best as usize).x - me.x).abs() { best = i; } i += dy; }
        best
    }
    pub fn page(&self) -> isize { (self.seen().count() as isize - if self.grid() { 2 } else { 3 }).max(1) }
}
