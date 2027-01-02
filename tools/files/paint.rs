//! Drawing of the file manager.
use super::*;
use crate::ui::Theme;
use std::cell::RefCell;

pub const TOP: f32 = 31.0; // the tabs
const TOOLS: f32 = 32.0;
const WIDE: f32 = 144.0; // the sidebar
const FOOT: f32 = 20.0;
const PANE: f32 = 212.0; // the details
const HEAD: f32 = 26.0; // names of the columns
pub fn row() -> f32 { 23.0 + crate::ui::air() } // one file in a list
fn side() -> f32 { 24.0 + crate::ui::air() * 0.6 } // one place in the sidebar
const B: f32 = 26.0; // a button

pub(super) struct Kit<'a> { pub(super) c: &'a Canvas<'a>, pub(super) t: Theme, hots: RefCell<Vec<(Rect, Hit)>>, hover: Option<Hit> }
impl Kit<'_> {
    pub(super) fn round(&self, v: f32) -> f32 { v * self.t.corner / 14.0 }
    pub(super) fn hot_now(&self) -> &Option<Hit> { &self.hover }
    pub(super) fn hot(&self, r: Rect, h: Hit) { self.hots.borrow_mut().push((r, h)); }
    pub(super) fn over(&self, h: &Hit) -> bool { self.hover.as_ref() == Some(h) }
    pub(super) fn say(&self, s: &str, r: Rect, f: Font, c: Color) { self.c.text(s, r, f, c, Align::Left) }
    /// `on`: enabled
    fn button(&self, s: &str, r: Rect, size: f32, on: bool, lit: bool, h: Hit) {
        let over = on && self.over(&h);
        if over { self.c.round(r, self.round(9.0), self.t.over()); } else if lit { self.c.round(r, self.round(9.0), self.t.fold); }
        self.c.glyph(s, r, size * self.t.give(over), if on { self.t.strong } else { self.t.faint });
        if on { self.hot(r, h); }
    }
}

/// The usual folder of Windows, taken from one that has no icon of its own
fn folder() -> String { std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()) }

impl Files {
    pub(super) fn pane(&self) -> f32 { if cfg().on("files_details") && self.over.is_none() && self.w - WIDE - PANE > 620.0 && self.tab().place != Place::Home { PANE } else { 0.0 } }
    /// Everything right of the sidebar
    pub(super) fn whole(&self) -> Rect { rect(WIDE + 2.0, TOP + TOOLS, self.w - WIDE - 5.0 - self.pane(), self.h - TOP - TOOLS - FOOT - self.low()) }
    /// `other`: the pane with the second folder
    fn half(&self, other: bool) -> Rect { let a = self.whole(); let w = (a.w - 9.0) / 2.0; Rect { x: if self.right != other { a.x + w + 9.0 } else { a.x }, w, ..a } }
    pub(super) fn beside_room(&self) -> Option<Rect> { self.beside.filter(|_| self.over.is_none()).map(|_| self.half(true)) }
    pub(super) fn room(&self) -> Rect {
        let head = if self.view == See::Details && self.tab().place != Place::Home { HEAD } else { 0.0 };
        let a = if self.beside.is_some() { self.half(false) } else { self.whole() };
        rect(a.x, a.y + head, a.w, a.h - head)
    }
    /// The inactive pane, read only
    fn paint_beside(&self, k: &Kit) {
        let (Some(b), Some(tab)) = (self.beside_room(), self.beside.and_then(|b| self.tabs.get(b))) else { return };
        let (c, t) = (k.c, k.t);
        let x = if self.right { b.right() + 4.0 } else { b.x - 5.0 };
        c.fill(rect(x, b.y + 4.0, 1.0, b.h - 8.0), t.line);
        k.hot(b, Hit::Beside(None));
        let falls = self.drop.is_some() && self.drop.as_deref() == tab.place.dir();
        if falls { c.edge(b.inset(1.0), k.round(9.0), t.accent, 1.5); }
        c.glyph(if tab.place == Place::Home { sign::HOME } else { sign::FOLDER }, rect(b.x + 4.0, b.y, 22.0, HEAD), 11.0, t.ash);
        k.say(&tab.place.title(), rect(b.x + 28.0, b.y, b.w - 60.0, HEAD - 2.0), medium(12.0), t.ash);
        let ext = cfg().on("files_ext");
        let body = rect(b.x, b.y + HEAD, b.w, b.h - HEAD);
        if tab.items.is_empty() { let s = tab.error.as_deref().unwrap_or(if tab.waits.is_some() { "" } else { "Nothing in here" }); c.text(s, body, text(12.5), t.ash, Align::Center); }
        c.clipped(body, || for (n, i) in tab.items.iter().enumerate() {
            let y = body.y + n as f32 * row() - tab.scroll.now();
            if y + row() < body.y { continue; }
            if y > body.bottom() { break; }
            let r = rect(b.x, y, b.w - 6.0, row());
            let id = Hit::Beside(Some(n));
            if k.over(&id) || self.drop.as_ref() == Some(&i.path) { c.round(r, k.round(6.0), t.fold); }
            self.draw_icon(k, i, rect(r.x + 7.0, r.y + (r.h - 16.0) / 2.0, 16.0, 16.0), true);
            k.say(&i.label(ext), rect(r.x + 29.0, r.y, r.w - 110.0, r.h), text(12.5), if i.hidden { t.ash } else { t.text });
            if !i.dir { c.text(&list::size_text(i.size), rect(r.right() - 80.0, r.y, 74.0, r.h), text(12.0), t.ash, Align::Right); }
            k.hot(r, id);
        });
    }
    pub(super) fn paint(&mut self) {
        if self.surface.w == 0 || self.tabs.is_empty() { return; }
        self.fit();
        let (t, w, h, pane) = (theme().whole(), self.w, self.h, self.pane());
        let hots = RefCell::new(vec![]);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit { c, t, hots: RefCell::new(vec![]), hover: self.hover.clone() };
            self.paint_side(&k);
            let come = self.come.now();
            c.fade.set(0.35 + 0.65 * come);
            c.moved(0.0, (come - 1.0) * 22.0, || match self.tab().place { Place::Home => self.paint_home(&k), _ if matches!(self.view, See::Small | See::Tiles | See::List) => self.paint_tiles(&k), _ if self.grid() => self.paint_grid(&k), _ => self.paint_list(&k) });
            c.fade.set(1.0);
            self.paint_empty(&k);
            self.paint_beside(&k);
            if pane > 0.0 { self.paint_pane(&k, rect(w - pane + 2.0, TOP + TOOLS, pane - 8.0, h - TOP - TOOLS - FOOT - self.low())); }
            self.paint_foot(&k, w - pane);
            self.paint_pick(&k);
            if self.over.is_none() { if self.pick.is_none() { self.paint_pill(&k); } } else { k.hots.borrow_mut().retain(|h| matches!(h.1, Hit::Side(_))); self.paint_over(&k); }
            self.paint_tools(&k);
            self.paint_tabs(&k);
            if let Some(f) = &self.focus && let Some((r, _)) = k.hots.borrow().iter().find(|h| h.1 == *f) { c.edge(r.inset(1.0), k.round(8.0), t.mark(), 2.0); }
            self.paint_peek(&k);
            hots.replace(k.hots.into_inner());
        });
        self.hots = hots.into_inner();
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }

    fn paint_tabs(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        let big = self.full.is_some() || unsafe { IsZoomed(self.me).as_bool() };
        for (n, (s, h)) in [("\u{E8BB}", Hit::Close), (if big { "\u{E923}" } else { "\u{E922}" }, Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - 42.0 * (n as f32 + 1.0), 0.0, 42.0, 30.0);
            let over = k.over(&h);
            if over { c.fill(r, if h == Hit::Close { Color(0xC42B1C, 1.0) } else { t.over() }); }
            c.glyph(s, r, 9.5, if over && h == Hit::Close { Color(0xFFFFFF, 1.0) } else { ink });
            k.hot(r, h);
        }
        let (first, many, wide) = crate::ui::strip(self.tabs.len(), self.tab, w - 6.0 - 42.0 * 3.0 - 70.0, 74.0, 160.0);
        let mut x = 5.0;
        for (n, tab) in self.tabs.iter().enumerate().skip(first).take(many) {
            let r = rect(x, 4.0, wide - 2.0, 25.0);
            let (on, over) = (n == self.tab, k.over(&Hit::Tab(n)) || k.over(&Hit::TabClose(n)));
            if on { c.round(r, k.round(8.0), t.raised); } else if over { c.round(r, k.round(8.0), t.fold); }
            if self.drop.is_some() && self.drop.as_deref() == tab.place.dir() && k.over(&Hit::Tab(n)) { c.edge(r, k.round(8.0), t.accent, 1.5); }
            let s = match &tab.place { Place::Home => sign::HOME, Place::Bin => sign::BIN, Place::Find(..) => sign::SEARCH, Place::Dir(p) => self.side.iter().find(|s| s.0 == *p).map_or(sign::FOLDER, |s| s.2) };
            c.glyph(s, rect(r.x + 3.0, r.y, 22.0, r.h), 11.5, if on { t.strong } else { t.ash });
            k.hot(r, Hit::Tab(n));
            let close = over || on && wide > 80.0;
            k.say(&tab.place.title(), rect(r.x + 25.0, r.y, r.w - if close { 46.0 } else { 30.0 }, r.h), medium(12.0), if on { ink } else { t.ash });
            if close { let x = rect(r.right() - 21.0, r.y + 3.5, 18.0, 18.0); if k.over(&Hit::TabClose(n)) { c.round(x, k.round(6.0), t.faint); } c.glyph(sign::CLOSE, x, 7.5, t.text); k.hot(x, Hit::TabClose(n)); }
            x += wide;
        }
        k.button("\u{E710}", rect(x, 4.0, 25.0, 25.0), 10.0, true, false, Hit::NewTab);
        if many < self.tabs.len() { k.button(sign::DOWN, rect(x + 25.0, 4.0, 25.0, 25.0), 9.0, true, false, Hit::AllTabs); }
    }

    fn paint_tools(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let tab = self.tab();
        let y = TOP + 2.0;
        let mut x = 5.0;
        for (s, on, h) in [("\u{E72B}", !tab.back.is_empty(), Hit::Back), ("\u{E72A}", !tab.forward.is_empty(), Hit::Forward), ("\u{E72C}", true, Hit::Again)] { k.button(s, rect(x, y, B, B), 11.0, on, false, h); x += B; }
        let mut r = w - 5.0;
        for (s, lit, h) in [("\u{E712}", false, Hit::More), ("\u{E946}", cfg().on("files_details") && tab.place != Place::Home, Hit::Details), (if self.grid() { "\u{F0E2}" } else { "\u{E8FD}" }, false, Hit::View), ("\u{E8CB}", false, Hit::Sort)] { r -= B; k.button(s, rect(r, y, B, B), 12.0, tab.place != Place::Home || h == Hit::More, lit, h); }
        let fw = (w * 0.2).clamp(130.0, 220.0);
        r -= fw + 4.0;
        let f = rect(r, y, fw, B);
        let typing = self.typing == "find";
        c.round(f, k.round(8.0), t.fold);
        if typing { c.edge(f, k.round(8.0), t.faint.seen(t.card, 3.0), 1.0); }
        c.glyph(sign::SEARCH, rect(f.x + 2.0, f.y, 24.0, f.h), 11.0, t.ash);
        k.hot(f, Hit::Find);
        let full = !self.find.is_empty() || matches!(tab.place, Place::Find(..));
        self.find.draw(c, &t, rect(f.x + 26.0, f.y, f.w - if full { 50.0 } else { 32.0 }, f.h), text(12.0), &format!("Search {}", match &tab.place { Place::Find(p, _) => Place::Dir(p.clone()).title(), p => p.title() }), typing);
        if full { let x = rect(f.right() - 23.0, f.y + 3.0, 20.0, 20.0); if k.over(&Hit::FindClear) { c.round(x, k.round(6.0), t.over()); } c.glyph(sign::CLOSE, x, 7.5, t.ash); k.hot(x, Hit::FindClear); }
        // Breadcrumbs, become a text field on click
        let a = rect(x + 2.0, y, f.x - x - 6.0, B);
        if self.typing == "address" || k.over(&Hit::Address) { c.round(a, k.round(8.0), t.fold); }
        k.hot(a, Hit::Address);
        if self.typing == "address" { c.edge(a, k.round(8.0), t.faint.seen(t.card, 3.0), 1.0); return self.address.draw(c, &t, rect(a.x + 8.0, a.y, a.w - 14.0, a.h), text(12.0), "Path of a folder", true); }
        let mut parts: Vec<(String, Option<PathBuf>)> = match &tab.place {
            Place::Home => vec![("Home".into(), None)], Place::Bin => vec![("Recycle Bin".into(), None)],
            // The drive is already visible in the sidebar and the tab
            Place::Dir(p) | Place::Find(p, _) => p.ancestors().filter(|a| a.parent().is_some()).map(|a| (Place::Dir(a.into()).title(), Some(a.to_path_buf()))).collect::<Vec<_>>().into_iter().rev().collect(),
        };
        if let Place::Find(_, q) = &tab.place { parts.push((format!("\u{201C}{q}\u{201D}"), None)); }
        let f = medium(12.0);
        let ws: Vec<f32> = parts.iter().map(|p| (width(&p.0, f) + 10.0).min(200.0)).collect();
        let (mut from, mut all) = (0, ws.iter().sum::<f32>() + 11.0 * parts.len() as f32);
        while all > a.w - 24.0 && from + 1 < parts.len() { all -= ws[from] + 11.0; from += 1; }
        c.clipped(a, || {
            let mut x = a.x + 2.0;
            if from > 0 { c.glyph("\u{E712}", rect(x, a.y, 22.0, a.h), 11.0, t.ash); x += 22.0; }
            for (n, (s, p)) in parts.iter().enumerate().skip(from) {
                let r = rect(x, a.y + 2.0, ws[n], a.h - 4.0);
                let last = n + 1 == parts.len();
                if let Some(p) = p { let h = Hit::Crumb(p.clone()); if k.over(&h) || self.drop.as_ref() == Some(p) && !last { c.round(r, k.round(6.0), t.over()); } k.hot(r, h); }
                c.text(s, r, f, if last { t.strong } else { t.ash }, Align::Center);
                x += ws[n];
                if !last { c.glyph("\u{E76C}", rect(x, a.y, 11.0, a.h), 6.5, t.faint); x += 11.0; }
            }
        });
    }

    fn paint_side(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let place = &self.tab().place;
        let mut y = TOP + TOOLS + 1.0;
        let row = |n: usize, y: f32, s: &str, name: &str, on: bool, h: f32| {
            let r = rect(5.0, y, WIDE - 8.0, h);
            let id = Hit::Side(n);
            let falls = self.drop.is_some() && self.side_place(n).as_ref().and_then(|p| p.dir().map(Path::to_path_buf)) == self.drop;
            if on { c.round(r, k.round(8.0), t.raised); } else if k.over(&id) || falls { c.round(r, k.round(8.0), t.fold); }
            if falls { c.edge(r, k.round(8.0), t.accent, 1.5); }
            c.glyph(s, rect(r.x + 2.0, r.y, 24.0, side()), 12.0, if on { t.strong } else { t.ash });
            k.say(name, rect(r.x + 28.0, r.y, r.w - 32.0, side()), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text });
            k.hot(r, id);
        };
        let parts = self.side.windows(2).filter(|w| w[0].3 != w[1].3).count() + 2;
        let rows = (self.side.len() + 1) as f32 * side() + self.drives.len() as f32 * 31.0;
        let air = ((self.h - FOOT - self.low() - y - rows) / parts as f32).clamp(1.0, 10.0).floor();
        for (n, (p, name, s, part)) in self.side.iter().enumerate() {
            if n > 0 && self.side[n - 1].3 != *part { y += air; }
            row(n, y, s, name, if n == 0 { *place == Place::Home } else { *place == Place::Dir(p.clone()) }, side());
            y += side();
        }
        y += air;
        for (n, d) in self.drives.iter().enumerate() {
            if y > self.h - 72.0 - self.low() { break; }
            row(self.side.len() + n, y, if d.stick { "\u{E88E}" } else { "\u{EDA2}" }, &d.name, *place == Place::Dir(d.path.clone()), 30.0);
            let bar = rect(33.0, y + 23.0, WIDE - 46.0, 2.0);
            let part = 1.0 - d.free as f32 / d.all.max(1) as f32;
            c.round(bar, 1.0, t.raised);
            c.round(rect(bar.x, bar.y, (bar.w * part).max(2.0), 2.0), 1.0, if part > 0.92 { t.bad } else { t.ring });
            y += 31.0;
        }
        y += air;
        row(self.side.len() + self.drives.len(), y, sign::BIN, "Recycle Bin", *place == Place::Bin, side());
    }

    /// Thumbnail if there is room for one, otherwise the icon of its type
    fn icon_of(&self, i: &Item, size: f32, view: bool) -> Option<Rc<Image>> {
        let px = (size * self.scale).round() as i32;
        let e = i.ext();
        let p = i.path.to_string_lossy();
        let inside = view && matches!(e.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "heif" | "avif" | "jfif" | "jpe" | "jxl" | "svg" | "ico" | "psd" | "tga" | "dds" | "dng" | "cr2" | "cr3" | "nef" | "arw" | "raf" | "orf" | "rw2" | "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "3gp" | "flv" | "ts" | "m2ts" | "pdf" | "epub" | "ttf" | "otf" | "mp3" | "flac" | "m4a" | "wma" | "pptx" | "docx" | "xlsx");
        // The timestamp invalidates the cache after an edit
        if inside { let a = format!("view:{:x}:{p}", i.time); if !crate::shell::bare(&a, px) { return icon(&a, px); } }
        if i.dir { return if i.tint > 0 { icon(&format!("own:folder-{}", i.tint - 1), px) } else { icon(&folder(), px) }; }
        if let Some(k) = list::viewed(&e) { return icon(k.icon(), px); }
        // Programs and shortcuts have their own icon, everything else one per extension
        if e.is_empty() || matches!(e.as_str(), "exe" | "lnk" | "ico" | "url" | "msi" | "scr" | "cur" | "appref-ms") { return icon(&p, px); }
        thread_local!(static ONE: RefCell<std::collections::HashMap<String, String>> = RefCell::default());
        let a = ONE.with_borrow_mut(|o| o.entry(e).or_insert_with(|| p.to_string()).clone());
        icon(&a, px)
    }
    fn draw_icon(&self, k: &Kit, i: &Item, r: Rect, view: bool) {
        let dim = if i.hidden || self.cut.contains(&i.path) { 0.45 } else { 1.0 };
        match self.icon_of(i, r.w, view) {
            Some(p) => {
                // Don't upscale small pictures
                let s = (r.w / p.w as f32).min(r.h / p.h as f32).min(if i.dir { f32::MAX } else { 1.0 / self.scale });
                let (w, h) = (p.w as f32 * s, p.h as f32 * s);
                k.c.image(&p, rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h), if view && p.w as f32 > 40.0 && !i.dir { k.round(4.0) } else { 0.0 }, dim);
            }
            None => k.c.glyph(if i.dir { sign::FOLDER } else { "\u{E8A5}" }, r, r.w * 0.7, k.t.faint),
        }
        if i.link() {
            // Shortcut arrow
            let z = (r.w * 0.36).clamp(8.0, 22.0);
            let b = rect(r.x, r.bottom() - z, z, z);
            k.c.round(b, z * 0.24, Color(0xFFFFFF, dim));
            let (x, y, d, ink, thick) = (b.x + z * 0.27, b.bottom() - z * 0.27, z * 0.44, Color(0x1A5FB4, dim), (z * 0.12).max(1.1));
            k.c.line((x, y), (x + d, y - d), ink, thick);
            k.c.line((x + d * 0.25, y - d), (x + d, y - d), ink, thick);
            k.c.line((x + d, y - d), (x + d, y - d * 0.25), ink, thick);
        }
    }

    fn paint_list(&self, k: &Kit) {
        let (c, t, b, tab) = (k.c, k.t, self.body, self.tab());
        let y = b.y - HEAD;
        let (cols, name, all) = self.table();
        let head = |x: f32, w: f32, s: &str, by: Option<By>, right: bool| {
            let h = by.map(Hit::Head);
            if h.as_ref().is_some_and(|h| k.over(h)) { c.fill(rect(x + 1.0, y, w - 1.0, 22.0), t.fold); }
            c.text(s, rect(x + 7.0, y + 1.0, w - 14.0, 21.0), text(12.0), t.text, if right { Align::Right } else { Align::Left });
            // The order is shown above the name, the line between two columns can be pulled
            if by == Some(self.by) { c.glyph(if self.down { sign::DOWN } else { sign::UP }, rect(x + w / 2.0 - 7.0, y - 1.0, 14.0, 7.0), 6.0, t.ash); }
            c.fill(rect(x + w, y, 1.0, 22.0), t.line);
            if let Some(h) = h { k.hot(rect(x, y, w, 22.0), h); }
        };
        head(b.x, name, "Name", Some(By::Name), false);
        let mut x = b.x + all;
        for (s, w, by) in &cols { x -= w; head(x, *w, s, *by, *s == "Size"); if let Some(n) = match by { Some(By::Size) => Some(0), Some(By::Kind) => Some(1), Some(By::Time) => Some(2), _ => None } { let e = Hit::Edge(n); if k.over(&e) { c.fill(rect(x, y, 1.0, 22.0), t.ash); } k.hot(rect(x - 3.0, y, 7.0, 22.0), e); } }
        let (ext, quiet) = (cfg().on("files_ext"), t.ash.mix(t.text, 0.45));
        c.clipped(b, || {
            self.paint_heads(k);
            for (n, p) in self.seen() {
                let i = &tab.items[n];
                let r = rect(p.x, p.y, all.min(b.w - 8.0), row());
                self.ground(k, n, i, r.x, r.y, r.w, r.h, 4.0);
                self.draw_icon(k, i, rect(r.x + 7.0, r.y + 3.5, 16.0, 16.0), false);
                let nr = rect(r.x + 29.0, r.y, name - 33.0, r.h);
                if self.naming.as_ref() == Some(&i.path) { self.draw_name(k, rect(nr.x - 6.0, r.y + 1.0, nr.w.min(380.0), row() - 2.0)); } else { k.say(&i.label(ext), nr, text(12.5), if i.hidden { t.ash } else { t.strong }); }
                let mut x = b.x + all;
                for (s, w, _) in &cols {
                    x -= w;
                    let cell = rect(x + 7.0, r.y, w - 14.0, r.h);
                    match *s { "Size" => if !i.dir { c.text(&list::size_text(i.size), cell, text(12.0), quiet, Align::Right) }, "Type" => k.say(&list::kind_text(i), cell, text(12.0), quiet), "Date modified" | "Deleted" => k.say(&list::time_text(i.time), cell, text(12.0), quiet), _ => k.say(&i.from, cell, text(12.0), quiet) }
                }
                self.hot_item(k, n, r);
            }
            self.paint_frame(k);
        });
        self.paint_bar(k);
    }
    fn paint_grid(&self, k: &Kit) {
        let (c, t, b, tab) = (k.c, k.t, self.body, self.tab());
        let (ext, z) = (cfg().on("files_ext"), self.view.icon());
        c.clipped(b, || {
            self.paint_heads(k);
            for (n, p) in self.seen() {
                let i = &tab.items[n];
                let r = rect(p.x + 1.0, p.y + 1.0, p.w - 2.0, p.h - 2.0);
                self.ground(k, n, i, r.x, r.y, r.w, r.h, 8.0);
                self.draw_icon(k, i, rect(r.x + (r.w - z) / 2.0, r.y + 4.0, z, z), true);
                let nr = rect(r.x + 3.0, r.y + z + 6.0, r.w - 6.0, 30.0);
                if self.naming.as_ref() == Some(&i.path) { self.draw_name(k, rect(r.x + 2.0, nr.y, r.w - 4.0, 22.0)); } else { two_lines(c, &i.label(ext), nr, if i.hidden { t.ash } else { t.strong }); }
                self.hot_item(k, n, r);
            }
            self.paint_frame(k);
        });
        self.paint_bar(k);
    }
    fn paint_tiles(&self, k: &Kit) {
        let (t, b, tab) = (k.t, self.body, self.tab());
        let (ext, z, tiles) = (cfg().on("files_ext"), self.view.icon(), self.view == See::Tiles);
        k.c.clipped(b, || {
            self.paint_heads(k);
            for (n, p) in self.seen() {
                let i = &tab.items[n];
                let g = 1.0;
                let r = rect(p.x + g, p.y + g / 2.0, p.w - 2.0 * g, p.h - g);
                self.ground(k, n, i, r.x, r.y, r.w, r.h, if tiles { 8.0 } else { 6.0 });
                self.draw_icon(k, i, rect(r.x + if tiles { 5.0 } else { 6.0 }, r.y + (r.h - z) / 2.0, z, z), tiles);
                let x = r.x + z + 12.0;
                let (w, ink) = (r.right() - x - 6.0, if i.hidden { t.ash } else { t.strong });
                let top = if tiles { rect(x, r.y + 5.0, w, 16.0) } else { rect(x, r.y, w, r.h) };
                if self.naming.as_ref() == Some(&i.path) { self.draw_name(k, rect(x - 6.0, top.y + (top.h - 22.0) / 2.0, w + 6.0, 22.0)); } else { k.say(&i.label(ext), top, text(12.5), ink); }
                if tiles { k.say(&if i.dir { list::kind_text(i).to_string() } else { format!("{}, {}", list::size_text(i.size), list::kind_text(i)) }, rect(x, r.y + 21.0, w, 15.0), text(11.5), t.ash); }
                self.hot_item(k, n, r);
            }
            self.paint_frame(k);
        });
        self.paint_bar(k);
    }
    fn ground(&self, k: &Kit, n: usize, i: &Item, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        let (r, t, radius) = (rect(x, y, w, h), k.t, k.round(radius));
        let on = self.tab().chosen.contains(&i.path);
        if on { k.c.round(r, radius, t.raised); if self.tab().at == n { k.c.edge(r, radius, t.faint, 1.0); } } else if k.over(&Hit::Item(n)) { k.c.round(r, radius, t.fold); }
        if i.dir && self.drop.as_ref() == Some(&i.path) { k.c.edge(r, radius, t.accent, 1.5); }
    }
    fn hot_item(&self, k: &Kit, n: usize, r: Rect) { let b = self.body; let (y, e) = (r.y.max(b.y), r.bottom().min(b.bottom())); if e > y { let naming = self.naming.is_some() && self.naming.as_ref() == self.tab().items.get(n).map(|i| &i.path); let h = (rect(r.x, y, r.w, e - y), Hit::Item(n)); if naming { let last = k.hots.borrow_mut().pop(); k.hots.borrow_mut().push(h); k.hots.borrow_mut().extend(last); } else { k.hots.borrow_mut().push(h); } } }
    fn draw_name(&self, k: &Kit, r: Rect) { k.c.round(r, k.round(6.0), k.t.back.a(1.0)); k.c.edge(r, k.round(6.0), k.t.accent, 1.5); self.name.draw(k.c, &k.t, rect(r.x + 6.0, r.y, r.w - 12.0, r.h), text(12.5), "", true); k.hot(r, Hit::Name); }
    fn paint_frame(&self, k: &Kit) { if let Some((a, b)) = self.frame { let (ox, oy) = self.off(); let r = between((a.0 - ox, a.1 - oy), b); k.c.round(r, 3.0, k.t.accent.a(0.12)); k.c.edge(r, 3.0, k.t.accent.a(0.6), 1.0); } }
    fn paint_heads(&self, k: &Kit) {
        let (b, t, (_, oy)) = (self.body, k.t, self.off());
        for (n, (name, count, y)) in self.lay.heads.iter().enumerate() {
            let r = rect(b.x, y - oy, b.w - 8.0, lay::TITLE - 2.0);
            if r.bottom() < b.y || r.y > b.bottom() { continue; }
            let (f, shut) = (text(14.5), self.tab().shut.contains(name));
            if k.over(&Hit::Fold(n)) { k.c.round(r, k.round(4.0), t.fold); }
            k.c.glyph(if shut { sign::RIGHT } else { sign::DOWN }, rect(r.x + 5.0, r.y, 18.0, r.h), 8.0, t.text);
            let w = width(name, f);
            k.say(name, rect(r.x + 29.0, r.y, w + 4.0, r.h), f, t.strong);
            if shut { k.say(&count.to_string(), rect(r.x + w + 39.0, r.y, 60.0, r.h), text(12.0), t.ash); }
            let (top, low) = (r.y.max(b.y), r.bottom().min(b.bottom()));
            if low > top { k.hot(rect(r.x, top, r.w, low - top), Hit::Fold(n)); }
        }
    }
    fn paint_bar(&self, k: &Kit) {
        let (b, side, (all, room), scroll) = (self.body, self.lay.side, self.span(), self.tab().scroll.now());
        if all <= room { return; }
        let on = k.over(&Hit::Bar) || self.bar.is_some();
        let long = (room * room / all).max(34.0);
        let at = scroll / (all - room) * (room - long);
        let thick = if on { 5.0 } else { 3.0 };
        let r = if side { rect(b.x + at, b.bottom() - 2.0 - thick, long, thick) } else { rect(b.right() - thick, b.y + at, thick, long) };
        k.c.round(r, 3.0, if on { k.t.ash } else { k.t.faint });
        k.hot(if side { rect(r.x, b.bottom() - 12.0, r.w, 14.0) } else { rect(b.right() - 9.0, r.y, 12.0, r.h) }, Hit::Bar);
    }

    fn paint_home(&self, k: &Kit) {
        let (c, t, b) = (k.c, k.t, self.body);
        let card = |r: Rect, p: &Path| { let h = Hit::Card(p.to_path_buf()); let over = k.over(&h) || self.drop.as_deref() == Some(p); c.round(r, k.round(9.0), if over { t.raised } else { t.card }); k.hot(r, h); };
        let w = (b.w - 8.0).min(1100.0);
        let x = b.x + 5.0;
        let mut y = b.y + 1.0;
        k.say("Folders", rect(x + 2.0, y, 300.0, 20.0), medium(12.0), t.ash);
        y += 22.0;
        let all = &self.side[1.min(self.side.len())..];
        let mut n = ((w + 4.0) / 112.0).floor().clamp(2.0, 6.0);
        while n > 3.0 && all.len() as f32 % n != 0.0 && all.len() as f32 > n { n -= 1.0; }
        let cw = (w + 4.0) / n - 4.0;
        for (i, (p, name, s, _)) in all.iter().enumerate() {
            let r = rect(x + (i as f32 % n) * (cw + 4.0), y + (i as f32 / n).floor() * 38.0, cw, 34.0);
            card(r, p);
            c.glyph(s, rect(r.x + 5.0, r.y, 24.0, r.h), 14.0, t.strong);
            k.say(name, rect(r.x + 32.0, r.y, r.w - 35.0, r.h), medium(12.5), t.strong);
        }
        y += (all.len() as f32 / n).ceil() * 38.0 + 7.0;
        k.say("Drives", rect(x + 2.0, y, 300.0, 20.0), medium(12.0), t.ash);
        y += 22.0;
        let n = ((w + 4.0) / 200.0).floor().max(1.0);
        let cw = (w + 4.0) / n - 4.0;
        for (i, d) in self.drives.iter().enumerate() {
            let r = rect(x + (i as f32 % n) * (cw + 4.0), y + (i as f32 / n).floor() * 52.0, cw, 48.0);
            card(r, &d.path);
            c.glyph(if d.stick { "\u{E88E}" } else { "\u{EDA2}" }, rect(r.x + 5.0, r.y + 4.0, 24.0, 20.0), 14.0, t.strong);
            let free = format!("{} free", list::size_text(d.free));
            let fw = width(&free, text(11.5)) + 2.0;
            k.say(&d.name, rect(r.x + 32.0, r.y + 4.0, r.w - fw - 46.0, 20.0), medium(12.5), t.strong);
            c.text(&free, rect(r.right() - fw - 9.0, r.y + 4.0, fw, 20.0), text(11.5), t.ash, Align::Right);
            let part = 1.0 - d.free as f32 / d.all.max(1) as f32;
            c.round(rect(r.x + 10.0, r.y + 32.0, r.w - 20.0, 4.0), 2.0, if t.dark { t.raised } else { t.line });
            c.round(rect(r.x + 10.0, r.y + 32.0, ((r.w - 20.0) * part).max(4.0), 4.0), 2.0, if part > 0.92 { t.bad } else { t.ring });
        }
    }

    fn paint_empty(&self, k: &Kit) {
        let tab = self.tab();
        if tab.place == Place::Home || !tab.items.is_empty() { return; }
        let slow = tab.waits.is_some_and(|w| w.elapsed().as_millis() > 180);
        let (s, a, b): (&str, String, &str) = if let Some(e) = &tab.error { ("\u{E72E}", e.clone(), "Right-click to open it in File Explorer, which can ask for administrator rights.") }
            else if tab.waits.is_some() { if !slow { return; } ("\u{E823}", if matches!(tab.place, Place::Find(..)) { "Searching" } else { "Reading" }.into(), "") }
            else if !self.find.is_empty() && !matches!(tab.place, Place::Find(..)) { (sign::SEARCH, "Nothing here has that name".into(), "Press Enter to search the folders below too.") }
            else if matches!(tab.place, Place::Find(..)) { (sign::SEARCH, "Nothing found".into(), "Try fewer or other words.") }
            else if tab.place == Place::Bin { (sign::BIN, "The Recycle Bin is empty".into(), "") }
            else { (sign::FOLDER, "This folder is empty".into(), "Drop files here, or create something with New.") };
        let m = self.body;
        let y = m.y + m.h * 0.36;
        k.c.glyph(s, rect(m.x, y - 46.0, m.w, 36.0), 27.0, k.t.faint);
        k.c.text(&a, rect(m.x + 20.0, y, m.w - 40.0, 22.0), medium(13.5), k.t.strong, Align::Center);
        k.c.text(b, rect(m.x + 20.0, y + 23.0, m.w - 40.0, 20.0), text(12.0), k.t.ash, Align::Center);
    }

    fn paint_foot(&self, k: &Kit, right: f32) {
        let (tab, t) = (self.tab(), k.t);
        let y = self.h - FOOT - self.low();
        if tab.place == Place::Home { return; }
        let mut s = many(tab.items.len());
        if let Some(q) = Some(self.find.trim()).filter(|q| !q.is_empty() && !matches!(tab.place, Place::Find(..))) { s = format!("{s} with \u{201C}{q}\u{201D}"); }
        let hidden = tab.all.iter().filter(|i| i.hidden).count();
        if hidden > 0 && !cfg().on("files_hidden") { s = format!("{s}, {hidden} hidden"); }
        if matches!(tab.place, Place::Find(..)) { if tab.waits.is_some() { s = format!("{s}, still searching"); } else if tab.all.len() >= HITS { s = format!("The first {s}. More words find fewer"); } }
        if self.busy > 0 { s = "Working".into(); }
        // The two views File Explorer has in this corner
        let mut x = self.w - 5.0;
        for v in [See::Large, See::Details] {
            x -= 23.0;
            let (r, h, lit) = (rect(x, y, 23.0, FOOT - 1.0), Hit::See(v), self.view == v);
            if k.over(&h) { k.c.round(r, k.round(6.0), t.over()); } else if lit { k.c.round(r, k.round(6.0), t.fold); }
            let (i, ink) = (rect(x + 5.0, y + 3.0, 13.0, 13.0), if lit || k.over(&h) { t.strong } else { t.ash });
            k.c.edge(i, 1.5, ink, 1.0);
            if v == See::Details { for n in 1..4 { k.c.fill(rect(i.x + 3.0, i.y + n as f32 * 3.0, 7.0, 1.0), ink); } } else { k.c.fill(rect(i.x + 1.0, i.y + 9.0, 11.0, 3.0), ink); }
            k.hot(r, h);
        }
        let right = right.min(x) - 10.0;
        let d = tab.place.dir().and_then(|p| self.drives.iter().filter(|d| p.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()));
        let free = d.map_or(String::new(), |d| format!("{} free", list::size_text(d.free)));
        let fw = width(&free, text(11.0)) + 2.0;
        k.c.text(&free, rect(right - fw, y, fw, FOOT - 2.0), text(11.0), t.ash, Align::Right);
        k.say(&s, rect(WIDE + 9.0, y, right - fw - WIDE - 21.0, FOOT - 2.0), text(11.0), t.ash);
    }

    /// Action bar for the selected files
    fn paint_pill(&self, k: &Kit) {
        let (c, t, b) = (k.c, k.t, self.body);
        let up = self.pill.now();
        let l = self.chosen_items();
        let bin = self.tab().place == Place::Bin;
        if let Some((s, since)) = &self.toast { let p = (since.elapsed().as_millis() as f32 / 160.0).min(1.0); let more = if self.blocked { width(waiting::ALLOW, medium(12.0)) + 30.0 } else { 0.0 }; let w = (width(s, medium(12.0)) + more).min(b.w - 60.0) + 36.0; let r = rect(b.x + (b.w - w) / 2.0, b.bottom() - 40.0 - if up > 0.5 { 42.0 } else { 0.0 } + (1.0 - p) * 8.0, w, 30.0); c.shadow(r, k.round(12.0), 14.0, t.shade(0.4)); c.round(r, k.round(12.0), t.back.a(1.0)); t.edge(c, r, k.round(12.0)); c.text(s, Rect { w: w - more, ..r }, medium(12.0), t.strong, Align::Center); if self.blocked { let a = rect(r.right() - more - 4.0, r.y + 4.0, more, 22.0); c.round(a, k.round(8.0), t.accent.a(if k.over(&Hit::Allow) { 0.88 } else { 1.0 })); c.text(waiting::ALLOW, a, medium(12.0), t.on_accent, Align::Center); k.hot(a, Hit::Allow); } }
        if bin && l.is_empty() && !self.tab().items.is_empty() { let s = "Empty the Recycle Bin"; let w = width(s, medium(12.0)) + 32.0; let r = rect(b.right() - w - 16.0, b.bottom() - 40.0, w, 30.0); let h = Hit::Act(Act::Empty); c.round(r, k.round(11.0), if k.over(&h) { t.over() } else { t.raised }); c.text(s, r, medium(12.0), t.strong, Align::Center); k.hot(r, h); }
        if up < 0.02 || l.is_empty() || self.frame.is_some() { return; }
        let size: u64 = l.iter().filter(|i| !i.dir).map(|i| i.size).sum();
        let say = if size > 0 { format!("{}, {}", many(l.len()), list::size_text(size)) } else { many(l.len()) };
        let acts: Vec<(&str, &str, Act)> = if bin { vec![("\u{E7A7}", "Restore", Act::Restore), (sign::BIN, "Delete permanently", Act::Delete)] } else { let mut v = vec![(sign::OPEN, "Open", Act::Open), ("\u{E8C8}", "Copy", Act::Copy), ("\u{E8C6}", "Cut", Act::Cut)]; if l.len() == 1 { v.push(("\u{E8AC}", "Rename", Act::Rename)); } v.push((sign::BIN, "Delete", Act::Delete)); v.push(("\u{E712}", "", Act::Menu)); v };
        let words = b.w > 520.0;
        let wide = |s: &str| if words && !s.is_empty() { width(s, medium(12.0)) + 34.0 } else { 32.0 };
        let sw = width(&say, medium(12.0)) + 24.0;
        let w = sw + acts.iter().map(|a| wide(a.1)).sum::<f32>() + 11.0;
        let r = rect((b.x + (b.w - w) / 2.0).max(b.x), b.bottom() - 43.0 + (1.0 - up) * 12.0, w, 36.0);
        c.fade.set(up);
        c.shadow(r, k.round(12.0), 16.0, t.shade(0.45));
        c.round(r, k.round(12.0), t.back.a(1.0));
        t.edge(c, r, k.round(12.0));
        k.say(&say, rect(r.x + 13.0, r.y, sw, r.h), medium(12.0), t.ash);
        let mut x = r.x + sw + 5.0;
        c.fill(rect(x - 4.0, r.y + 11.0, 1.0, 14.0), t.line);
        for (s, name, a) in acts {
            let q = rect(x, r.y + 4.0, wide(name), 28.0);
            let h = Hit::Act(a);
            let over = k.over(&h);
            if over { c.round(q, k.round(8.0), t.over()); }
            let ink = if a == Act::Delete && over { t.bad } else { t.strong };
            c.glyph(s, rect(q.x + if words && !name.is_empty() { 4.0 } else { 0.0 }, q.y, if words && !name.is_empty() { 22.0 } else { q.w }, q.h), 12.0 * t.give(over), ink);
            if words { k.say(name, rect(q.x + 28.0, q.y, q.w - 28.0, q.h), medium(12.0), ink); }
            k.hot(q, h);
            x += q.w;
        }
        c.fade.set(1.0);
    }

    fn paint_pane(&self, k: &Kit, r: Rect) {
        let (c, t) = (k.c, k.t);
        c.round(r, k.round(9.0), t.card);
        let l = self.chosen_items();
        let mut y = r.y + 10.0;
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        let [i] = &l[..] else {
            let s = if l.is_empty() { self.tab().place.title() } else { many(l.len()) };
            c.glyph(if l.is_empty() { sign::FOLDER } else { "\u{E8B3}" }, rect(x, y + 20.0, w, 50.0), 32.0, t.faint);
            c.text(&s, rect(x, y + 78.0, w, 22.0), medium(13.0), t.strong, Align::Center);
            let size: u64 = if l.is_empty() { self.tab().items.iter() } else { l.iter() }.map(|i| i.size).sum();
            c.text(&if l.is_empty() { format!("{}, {}", many(self.tab().items.len()), list::size_text(size)) } else { list::size_text(size) }, rect(x, y + 99.0, w, 18.0), text(12.0), t.ash, Align::Center);
            return;
        };
        self.draw_icon(k, i, rect(x + (w - 160.0) / 2.0, y, 160.0, 130.0), true);
        y += 137.0;
        y += c.lines(&i.label(cfg().on("files_ext")), rect(x, y, w, 54.0), medium(13.0), t.strong) + 5.0;
        let weight = if i.dir { self.weight.as_ref().filter(|x| x.0 == i.path).map_or("Counting".into(), |x| list::size_text(x.1)) } else { list::size_text(i.size) };
        for (a, b) in [("Type", list::kind_text(i).to_string()), ("Size", weight), ("Modified", list::time_text(i.time)), ("Folder", i.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default())] {
            if y > r.bottom() - 32.0 { break; }
            k.say(a, rect(x, y, 58.0, 18.0), text(11.5), t.ash);
            y += c.lines(&b, rect(x + 58.0, y + 1.0, w - 58.0, 50.0), text(12.0), t.text).max(17.0) + 1.0;
        }
    }
}

/// Up to two lines under a thumbnail
fn two_lines(c: &Canvas, s: &str, r: Rect, color: Color) {
    let f = text(12.0);
    let one = Rect { h: 16.0, ..r };
    if width(s, f) <= r.w { return c.text(s, one, f, color, Align::Center); }
    let ends: Vec<usize> = s.char_indices().map(|x| x.0).skip(1).chain([s.len()]).collect();
    let fit = ends.partition_point(|e| width(&s[..*e], f) <= r.w).max(1);
    let cut = ends[fit - 1];
    // Prefer to break after a space, dash or dot
    let cut = s[..cut].rfind([' ', '-', '_', '.']).map(|n| n + 1).filter(|n| *n * 3 > cut).unwrap_or(cut);
    c.text(s[..cut].trim_end(), one, f, color, Align::Center);
    c.text(s[cut..].trim_start(), Rect { y: r.y + 15.0, h: 16.0, ..r }, f, color, Align::Center);
}
