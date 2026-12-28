//! Start arranged like in other systems: a narrow list, two columns with folders, tiles, or large icons.
use super::*;
use crate::ui::{Theme, skin::Frame};
use windows::Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Form { Usual, Menu, Columns, Tiles, Full }
use Form::*;
pub(super) fn form() -> Form { match cfg().get("start_look") { "menu" => Menu, "columns" => Columns, "tiles" => Tiles, "full" => Full, _ => Usual } }
/// The page of the Linux look, which has its own code
pub(super) fn paged() -> bool { cfg().linux() && form() == Usual }

/// Where everything is. `head`, `foot`: bands a system may colour
#[derive(Clone, Copy)]
pub(super) struct Plan { pub w: f32, pub h: f32, pub body: Rect, pub find: Rect, pub icon: f32, pub head: f32, pub foot: f32 }
const SIDE: f32 = 262.0; // list beside the folders
/// Right column. Nothing: a gap
const LINKS: [(&str, &str); 9] = [("\u{E8A5}", "Documents"), ("\u{E896}", "Downloads"), ("\u{E8B9}", "Pictures"), ("\u{E8D6}", "Music"), ("", ""), ("\u{E8B7}", "Files"), ("\u{E9D9}", "Task Manager"), ("\u{E713}", "Windows settings"), ("\u{E8F1}", "AntiBloat")];

impl Launcher {
    pub(super) fn plan(&self) -> Plan {
        let (s, k, c) = (&self.screen, self.screen.scale, cfg());
        let more = room();
        // Between bar and dock, also on a small screen
        let taken = if c.on("bar") { c.num("bar_height") } else { 0.0 } + if c.on("dock") && c.get("dock_edge") == "bottom" && c.get("launcher_place") == "dock" { dock::high() + c.num("dock_float") } else { 0.0 };
        let (wide, high) = ((s.all.right - s.all.left) as f32 / k - more.0 - 28.0, (s.all.bottom - s.all.top) as f32 / k - taken - more.1 - 28.0);
        let head = if theme().frame == Frame::Luna { 58.0 } else { 8.0 };
        match self.form {
            Menu => { let (w, h) = (288.0, high.min(600.0)); Plan { w, h, body: rect(4.0, 6.0, w - 8.0, h - 100.0), find: rect(10.0, h - 86.0, w - 20.0, 32.0), icon: 22.0, head: 0.0, foot: 46.0 } }
            Columns => { let (w, h) = (wide.min(468.0), high.min(568.0)); Plan { w, h, body: rect(8.0, head, SIDE - 8.0, h - head - 52.0), find: rect(8.0, h - 41.0, SIDE - 8.0, 32.0), icon: 26.0, head, foot: 48.0 } }
            Tiles => { let (w, h) = (wide.min(908.0), high.min(600.0)); Plan { w, h, body: rect(18.0, 74.0, w - 26.0, h - 84.0), find: rect(w - 132.0 - (w * 0.24).min(210.0), 21.0, (w * 0.24).min(210.0), 34.0), icon: 42.0, head: 0.0, foot: 0.0 } }
            _ => { let (w, h) = (wide.min(908.0), high.min(620.0)); let f = (w - 300.0).min(280.0); Plan { w, h, body: rect(12.0, 70.0, w - 20.0, h - 80.0), find: rect((w - f) / 2.0, 20.0, f, 34.0), icon: 52.0, head: 0.0, foot: 0.0 } }
        }
    }
    /// Without a query. `groups`: with their titles, the pinned ones first
    pub(super) fn arrange(&mut self, groups: Vec<(String, Vec<Row>)>) {
        let (p, air) = (self.plan(), crate::ui::air() * 0.5);
        (self.heads, self.cells, self.rows) = (vec![], vec![], vec![]);
        let mut y = 4.0;
        if self.form == Full {
            // Everything in one field, each app once
            let n = ((p.body.w / 122.0) as usize).max(3);
            let w = p.body.w / n as f32;
            for r in groups.into_iter().flat_map(|g| g.1) { if self.rows.iter().all(|o| o.what != r.what) { self.rows.push(r); } }
            self.cells = (0..self.rows.len()).map(|i| rect((i % n) as f32 * w, y + (i / n) as f32 * 112.0, w, 108.0)).collect();
            return;
        }
        for (g, (name, rows)) in groups.into_iter().enumerate() {
            if rows.is_empty() { continue; }
            if g > 0 || self.form == Tiles { self.heads.push((name, y)); y += if self.form == Tiles { 34.0 } else { 27.0 }; }
            if self.form == Tiles {
                let (one, gap) = (112.0, 8.0);
                let mut x = 0.0;
                for i in 0..rows.len() {
                    // The first two pinned ones are wide
                    let w = if g == 0 && i < 2 { one * 2.0 + gap } else { one };
                    if x > 0.0 && x + w > p.body.w - 10.0 { x = 0.0; y += one + gap; }
                    self.cells.push(rect(x, y, w, one));
                    x += w + gap;
                }
                y += one + 18.0;
            } else {
                let h = if g == 0 && self.form == Columns { 40.0 } else { 30.0 } + air;
                for i in 0..rows.len() { self.cells.push(rect(2.0, y + i as f32 * h, p.body.w - 12.0, h)); }
                y += rows.len() as f32 * h + 6.0;
            }
            self.rows.extend(rows);
        }
    }
    /// A folder or tool of the right column
    pub(super) fn follow(&mut self, n: usize) {
        let folder = |id| crate::files::list::known(id).map(|p| What::File(p.to_string_lossy().into()));
        let what = match LINKS[n].1 {
            "Documents" => folder(&FOLDERID_Documents), "Downloads" => folder(&FOLDERID_Downloads), "Pictures" => folder(&FOLDERID_Pictures), "Music" => folder(&FOLDERID_Music),
            "Windows settings" => Some(What::Setting("ms-settings:".into())),
            s => { self.end(); return sys::ourselves(match s { "Files" => "--files", "Task Manager" => "--tasks", _ => "--settings" }); }
        };
        if let Some(what) = what { self.start(Row { what, name: String::new(), more: String::new() }, false); }
    }
    pub(super) fn paint_form(&mut self) {
        let (t, sc, p, more) = (theme(), self.screen.scale, self.plan(), room());
        let (hover, grid, b) = (self.hover, self.grid(), p.body);
        self.tall = self.rows.len().checked_sub(1).map_or(0.0, |n| self.place(n).bottom() + 10.0);
        let scroll = self.scroll.now();
        let framed = t.frame != Frame::Flat;
        let mut hots = vec![];
        self.surface.at.set(Some(self.stands()));
        self.surface.draw(sc, |c| c.moved(EDGE + more.0, EDGE + more.1, || {
            let all = rect(-more.0, -more.1, p.w + more.0, p.h + more.1);
            c.shadow(all, t.corner, 22.0, t.shade(0.5));
            t.stand(c, all, t.corner, t.back, false);
            c.edge(all, t.corner, t.line, 1.0);
            skin::trim(c, &t, all, title(), if p.head > 20.0 { p.head } else { 0.0 }, p.foot);
            let foot = skin::foot_ink(&t, t.strong);
            if self.form == Columns { self.beside_list(c, &t, &p, &mut hots); }
            // Search
            let f = p.find;
            c.round(f, if self.form == Full { t.corner.min(17.0) } else { t.corner.min(8.0) }, if framed { t.card } else { t.fold });
            c.glyph(sign::SEARCH, rect(f.x + 6.0, f.y, 24.0, f.h), 12.5, t.ash);
            self.query.draw(c, &t, rect(f.x + 32.0, f.y, f.w - 60.0, f.h), text(13.0), if self.files_only { "Find files" } else { "Search" }, self.open);
            hots.push((f, Hit::Field));
            if !self.query.is_empty() { let r = rect(f.right() - 27.0, f.y + 4.0, f.h - 8.0, f.h - 8.0); if hover == Some(Hit::Clear) { c.round(r, t.corner.min(7.0), t.over()); } c.glyph(sign::CLOSE, r, 9.0, t.ash); hots.push((r, Hit::Clear)); }
            // Title of the tiles, name of the user, and the three buttons
            let (x, y, ink) = match self.form { Menu => (p.w - 10.0, p.h - 42.0, foot), Columns => (p.w - 10.0, p.h - 43.0, foot), _ => (p.w - 14.0, 20.0, t.strong) };
            for (n, (s, h)) in [(sign::POWER, Hit::Power), (sign::LOCK, Hit::Lock), (sign::GEAR, Hit::Gear)].into_iter().enumerate() {
                let r = rect(x - 36.0 * (n as f32 + 1.0), y, 34.0, 34.0);
                let over = hover == Some(h);
                if over { c.round(r, t.corner.min(9.0), t.fold); }
                c.glyph(s, r, 14.0, if over { t.text } else { ink });
                hots.push((r, h));
            }
            match self.form {
                Menu => c.text(&self.user, rect(14.0, y, p.w - 140.0, 34.0), medium(13.0), ink, Align::Left),
                Tiles => c.text("Start", rect(18.0, 8.0, 240.0, 56.0), Font(Face::Text, 34.0, 300), t.strong, Align::Left),
                Full => c.text(&self.user, rect(24.0, 20.0, (f.x - 40.0).max(0.0), 34.0), medium(13.0), t.ash, Align::Left),
                _ => {}
            }
            c.clipped(b, || {
                if self.rows.is_empty() { c.text(if self.query.trim().chars().count() < 2 { "Type at least two letters" } else { "Nothing found" }, rect(b.x, b.y, b.w, 90.0), text(13.0), t.ash, Align::Center); }
                if grid { for (l, y) in &self.heads {
                    let yy = b.y + y - scroll;
                    if yy + 34.0 < b.y || yy > b.bottom() { continue; }
                    if self.form == Tiles { c.text(l, rect(b.x, yy, 300.0, 28.0), medium(14.0), t.strong, Align::Left); } else { c.text(l, rect(b.x + 12.0, yy, b.w - 24.0, 26.0), medium(11.5), t.ash, Align::Left); let x = b.x + 20.0 + width(l, medium(11.5)); c.fill(rect(x, yy + 13.0, (b.right() - 16.0 - x).max(0.0), 1.0), t.line); }
                } }
                for (n, row) in self.rows.iter().enumerate() {
                    let q = self.place(n);
                    let r = Rect { x: q.x + b.x, y: q.y + b.y - scroll, ..q };
                    if r.bottom() < b.y { continue; }
                    if r.y > b.bottom() { break; }
                    let on = hover == Some(Hit::Item(n)) || hover.is_none() && n == self.at && (!grid || self.at > 0);
                    if grid && self.form == Tiles { self.tile_of(c, &t, r, row, on); } else if grid && self.form == Full {
                        if on { c.round(r.inset(3.0), t.corner.min(12.0), t.fold); }
                        self.sign_of(c, &t, row, rect(r.x + (r.w - p.icon) / 2.0, r.y + 12.0, p.icon, p.icon));
                        names(c, &row.name, rect(r.x + 6.0, r.y + 71.0, r.w - 12.0, 34.0), t.text);
                    } else {
                        // Old systems turn the whole line around
                        let ink = if on && framed { t.on_accent } else { t.text };
                        if on { if framed { skin::plainly(|| c.round(r, if t.frame.hard() { 0.0 } else { t.corner.min(3.0) }, t.accent)); } else { c.round(r, t.corner.min(8.0), t.fold); } }
                        let z = p.icon.min(r.h - 6.0);
                        self.sign_of(c, &t, row, rect(r.x + 8.0, r.y + (r.h - z) / 2.0, z, z));
                        let x = r.x + 18.0 + p.icon;
                        let w = r.right() - x - 6.0;
                        if grid || row.more.is_empty() { c.text(&row.name, rect(x, r.y, w, r.h - 1.0), if grid && n < self.heads.first().map_or(usize::MAX, |h| self.cells.iter().filter(|c| c.y < h.1).count()) { medium(13.0) } else { text(13.0) }, ink, Align::Left); } else {
                            c.text(&row.name, rect(x, r.y + 3.0, w, 20.0), medium(13.0), ink, Align::Left);
                            c.text(&row.more, rect(x, r.y + 22.0, w, 17.0), text(11.5), if on && framed { t.on_accent } else { t.ash }, Align::Left);
                        }
                    }
                    let top = r.y.max(b.y);
                    hots.push((rect(r.x, top, r.w, r.bottom().min(b.bottom()) - top), Hit::Item(n)));
                }
            });
            if self.tall > b.h { let h = (b.h * b.h / self.tall).max(30.0); c.round(rect(b.right() - 5.0, b.y + scroll / (self.tall - b.h) * (b.h - h), 3.0, h), 1.5, t.faint); }
        }));
        self.hots = hots;
        self.dirty = false;
        self.put();
    }
    /// The sheet under the list, the user, and the folders on the right
    fn beside_list(&self, c: &Canvas, t: &Theme, p: &Plan, hots: &mut Vec<(Rect, Hit)>) {
        let sheet = rect(4.0, p.body.y - 3.0, SIDE, p.h - p.body.y - 48.0);
        if t.frame == Frame::Flat { c.round(sheet, t.corner.min(10.0), t.card); } else { skin::sheet(c, t, sheet); }
        let (x, mut y) = (SIDE + 14.0, p.body.y + 4.0);
        let w = p.w - x - 8.0;
        if p.head > 20.0 {
            // On a blue band with a picture, as in XP
            let r = rect(12.0, 9.0, 40.0, 40.0);
            skin::plainly(|| { c.round(r, 4.0, Color(0xD8E8FF, 1.0)); c.edge(r, 4.0, Color(0xFFFFFF, 0.9), 2.0); });
            c.glyph("\u{E77B}", r, 22.0, Color(0x245EDC, 1.0));
            skin::raised_text(c, &self.user, rect(64.0, 0.0, p.w - 80.0, 56.0), Font(Face::Text, 17.0, 650));
        } else { c.text(&self.user, rect(x + 6.0, y, w - 6.0, 30.0), Font(Face::Text, 14.0, 650), t.strong, Align::Left); y += 36.0; }
        for (n, (s, name)) in LINKS.iter().enumerate() {
            if y + 32.0 > p.h - 50.0 { break; }
            if name.is_empty() { c.fill(rect(x, y + 5.0, w, 1.0), t.line); y += 11.0; continue; }
            let r = rect(x, y, w, 31.0);
            let over = self.hover == Some(Hit::Link(n));
            let ink = if over && t.frame != Frame::Flat { skin::plainly(|| c.round(r, if t.frame.hard() { 0.0 } else { 3.0 }, t.accent)); t.on_accent } else { if over { c.round(r, t.corner.min(8.0), t.fold); } t.strong };
            c.glyph(s, rect(r.x + 4.0, r.y, 24.0, r.h), 13.5, ink);
            c.text(name, rect(r.x + 34.0, r.y, r.w - 38.0, r.h - 1.0), medium(12.5), ink, Align::Left);
            hots.push((r, Hit::Link(n)));
            y += 32.0;
        }
    }
    fn sign_of(&self, c: &Canvas, t: &Theme, row: &Row, i: Rect) {
        let address = match &row.what { What::App(id) => super::super::dressed(super::super::picture(id)), What::File(p) => p.clone(), What::Setting(_) => return c.glyph(sign::GEAR, i, i.h * 0.6, t.text), What::Do(s, _) => return c.glyph(s, i, i.h * 0.6, t.text) };
        if let Some(p) = icon(&address, self.pixels()) { c.image(&p, i, 0.0, 1.0); } else if super::super::bare(&address, self.pixels()) { super::super::tile(c, i, &row.name); }
    }
    /// A plain area in the colour of its icon
    fn tile_of(&self, c: &Canvas, t: &Theme, r: Rect, row: &Row, on: bool) {
        let own = if let What::App(id) = &row.what { icon(&super::super::dressed(super::super::picture(id)), self.pixels()).and_then(|p| dock::color_of(id, &p)) } else { None };
        // Dark enough for white letters
        let white = Color(0xFFFFFF, 1.0);
        let mut back = own.unwrap_or(t.accent).mix(Color(0x000000, 1.0), 0.18);
        while white.against(back) < 4.5 { back = back.mix(Color(0x000000, 1.0), 0.08); }
        let k = t.corner.min(10.0);
        c.round(r, k, back);
        if on { c.edge(r.inset(-2.0), k, t.strong, 2.0); }
        let z = self.plan().icon;
        self.sign_of(c, t, row, rect(r.x + (r.w - z) / 2.0, r.y + (r.h - 22.0 - z) / 2.0 + 2.0, z, z));
        c.text(&row.name, rect(r.x + 9.0, r.bottom() - 26.0, r.w - 14.0, 20.0), text(12.0), white, Align::Left);
    }
}
