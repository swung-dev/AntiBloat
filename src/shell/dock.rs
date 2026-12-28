//! Dock with pinned and running apps.
use super::{LAUNCHER, REDRAW, RELOAD, SHOW, app_id, icon, island, menu, preview, sh, tray};
use crate::{config::{self, cfg}, sys::{self, apps, kinds, windows as open}, ui::{Glide, draw::*, sign, skin, theme, win::{self, DONE, Screen, View}}};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

pub(super) struct Entry { pub id: String, pub name: String, pub windows: Vec<isize>, pub pinned: bool, /** Category */ kind: usize, lift: Glide, mark: Glide, /** Launch animation */ hop: Option<std::time::Instant> }
pub(super) struct Dock { /** Set when embedded in the bar: item positions, menus open upwards */ pub seats: Option<(Vec<POINT>, bool)>, /** Pointer position, `x` follows it smoothly */ aim: f32, x: f32, near: Glide, me: HWND, edge: HWND, screen: Screen, surface: Surface, pub list: Vec<Entry>, /** Manual order of unpinned apps */ order: Vec<String>, hover: Option<usize>, pressed: Option<(usize, f32)>, drag: Option<f32>, /** The dragged app wasn't pinned */ guest: bool, shown: Glide, wide: Glide, out: bool, last: String, stay_until: Option<std::time::Instant>, /** Reserved size in pixels */ /** Limit so that all icons fit */ fit: f32, fixed: i32 }

const SIDE: f32 = 24.0; // room at the sides for the shadow
const GROW: f32 = 0.34; // how much larger the icon under the pointer gets, in a dock that floats
const REACH: f32 = 2.4; // and how many icons to each side go along
const HOPS: f32 = 1.9; // seconds an icon jumps while its app starts
const HIDE: usize = 1;
const PEEK: usize = 2;


/// One pixel wide window at the screen edge that reveals the dock
pub(super) struct Edge { /** `None`: the dock */ pub to: Option<HWND> }
impl View for Edge {
    fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m { WM_MOUSEMOVE => { win::post(self.to.unwrap_or_else(|| sh(|s| s.dock)), SHOW, 0, 0); DONE } WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)), _ => None }
    }
}

pub(super) fn fresh(screen: Screen) -> Dock { Dock { seats: None, aim: 0.0, x: 0.0, near: Glide::at(0.0), me: HWND::default(), edge: HWND::default(), screen, surface: Surface::default(), list: vec![], order: vec![], hover: None, pressed: None, drag: None, guest: false, shown: Glide::at(0.0), wide: Glide::at(0.0), out: false, last: String::new(), stay_until: None, fixed: 0, fit: f32::MAX } }
pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    let d = fresh(screen);
    let (h, v) = win::open(d, win::floating("AntiBloat.Dock"))?;
    let edge = brings(&screen, h)?;
    let mut d = v.borrow_mut();
    (d.me, d.edge) = (h, edge);
    d.refresh();
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    d.reserve();
    d.follow();
    super::land::accept(h, edge);
    Ok(h)
}

fn brings(screen: &Screen, dock: HWND) -> windows::core::Result<HWND> { let s = screen.all; line_at(match cfg().get("dock_edge") { "left" => RECT { right: s.left + 1, ..s }, "right" => RECT { left: s.right - 1, ..s }, _ => RECT { top: s.bottom - 1, ..s } }, Some(dock)) }
pub(super) fn strip(screen: &Screen, top: bool, to: Option<HWND>) -> windows::core::Result<HWND> { let s = screen.all; line_at(if top { RECT { bottom: s.top + 1, ..s } } else { RECT { top: s.bottom - 1, ..s } }, to) }
fn line_at(r: RECT, to: Option<HWND>) -> windows::core::Result<HWND> {
    let mut style = win::floating("AntiBloat.Edge");
    style.rect = r;
    let (edge, _) = win::open(Edge { to }, style)?;
    let mut line = Surface::default();
    line.size(r.right - r.left, r.bottom - r.top);
    line.draw(1.0, |c| c.clear(Color(0, 1.0)));
    line.show(edge, r.left, r.top, 0.005); // one part in 255: not to be seen, but there for the pointer
    unsafe { let _ = ShowWindow(edge, SW_SHOWNA); }
    Ok(edge)
}
/// For previews, without a window
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut d = fresh(screen);
    d.shown = Glide::at(1.0);
    d.refresh();
    for e in &mut d.list { e.mark.jump(e.mark.to); }
    super::postcard::icons_now(&d.list.iter().map(|e| address(&e.id)).collect::<Vec<_>>(), d.pixels());
    d.paint();
    let at = d.stands();
    Some((d.surface, at))
}
pub fn high() -> f32 { if names_on() { NAMED } else { plain() } }
/// Without names
pub fn plain() -> f32 { cfg().num("dock_size") + TOP + MARKS }
pub fn names_on() -> bool { let c = cfg(); c.on("dock_names") && c.get("dock_edge") != "bottom" }
const NAMED: f32 = 178.0; // icons with their names
const TOP: f32 = 4.0; // above the icons
const GAP: f32 = 9.0; // between what is pinned and what is only running
const MARKS: f32 = 8.0; // below the icons, for the marks of open apps

impl Dock {
    fn data(&self) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.me, uCallbackMessage: win::APP + 51, ..Default::default() } }
    fn size(&self) -> f32 { cfg().num("dock_size").min(self.fit) }
    /// Largest icon size at which everything fits, including the island in the corner
    fn fits(&self) -> f32 {
        let s = &self.screen;
        // At the side it ends where the bar begins
        let bar = if cfg().on("bar") { cfg().num("bar_height") } else { 0.0 } * if cfg().get("dock_align") == "start" { 1.0 } else { 2.0 };
        let long = if self.side() == 0 { (s.all.right - s.all.left) as f32 / s.scale } else { (s.all.bottom - s.all.top) as f32 / s.scale - bar };
        let island = sh(|s| s.island);
        let beside = if self.side() != 1 && s.main && win::visible(island) { win::rect_of(island) } else { RECT::default() };
        let beside = if self.side() == 0 { beside.right - beside.left } else { beside.bottom - beside.top } as f32 / s.scale;
        // A centred dock loses the space on both sides
        let room = long - 32.0 - if cfg().get("dock_align") == "start" { beside } else { 2.0 * beside };
        let n: f32 = self.list.iter().map(|e| if e.id.starts_with("gap:") { 0.4 } else { 1.0 }).sum();
        ((room - 2.0 * self.pad() - GAP) / n.max(1.0) - 10.0).floor().max(14.0)
    }
    fn cell(&self) -> f32 { self.size() + 10.0 }
    fn pad(&self) -> f32 { 3.0 }
    fn named(&self) -> bool { self.seats.is_none() && names_on() }
    fn high(&self) -> f32 { if self.seats.is_some() { plain() } else { high() } }
    /// 0 bottom, 1 left, 2 right. Layout works in "along" and "across" coordinates.
    fn side(&self) -> u8 { if self.seats.is_some() { return 0; } match cfg().get("dock_edge") { "left" => 1, "right" => 2, _ => 0 } }
    /// Space for labels and magnified icons
    fn label(&self) -> f32 { if self.side() == 0 { (34.0 + self.size() * 0.3).ceil() } else { 236.0 } }
    /// Gap to the edge, including the shadow
    fn below(&self) -> f32 { if self.float() > 0.0 { self.float().max(SIDE) } else { 0.0 } }
    fn deep(&self) -> f32 { self.label() + self.high() + self.below() }
    fn long(&self) -> f32 { (if self.side() == 0 { self.surface.w } else { self.surface.h }) as f32 / self.screen.scale }
    fn turned(&self, l: LPARAM) -> (f32, f32) { let (x, y) = win::spot(l, self.screen.scale); match self.side() { 0 => (x, y), 1 => (y, self.deep() - x), _ => (y, x) } }
    /// From corner to corner
    fn full(&self) -> bool { self.seats.is_none() && cfg().on("dock_long") && self.float() == 0.0 }
    /// Where the icons begin
    fn left(&self) -> f32 { if self.full() && cfg().get("dock_align") == "start" { 6.0 + self.more() * 0.5 } else { (self.long() - self.wide.now()) / 2.0 } }
    /// Dock rectangle on the screen, without labels and shadow
    fn body(&self) -> RECT {
        let (at, k) = (self.stands(), self.screen.scale);
        let (from, wide) = if self.full() { (0.0, self.long()) } else { (self.left(), self.wide.now()) };
        let (a, b) = ((from * k) as i32, ((from + wide) * k) as i32);
        let (near, high) = ((self.label() * k) as i32, ((self.high() + self.float()) * k) as i32);
        match self.side() { 0 => RECT { left: at.x + a, right: at.x + b, top: at.y + near, bottom: at.y + near + high }, 1 => RECT { left: self.screen.all.left, right: self.screen.all.left + high, top: at.y + a, bottom: at.y + b }, _ => RECT { left: at.x + near, right: self.screen.all.right, top: at.y + a, bottom: at.y + b } }
    }
    /// Popups open above, or beside a vertical dock
    fn aside(&self) { menu::beside([0, 1, -1][self.side() as usize]); }
    fn menu(&self, l: Vec<menu::Item>, n: usize) { self.aside(); menu::show(l, self.above(n), self.up()); }
    fn grow(&self) -> f32 { if self.float() > 0.0 { GROW } else { (TOP - 1.0) / self.size() } }
    /// Extra space on both sides for magnification
    fn more(&self) -> f32 { if cfg().on("dock_zoom") { (self.cell() * self.grow() * REACH).ceil() } else { 0.0 } }
    /// Magnified positions. The point under the pointer stays fixed.
    fn spread(&self) -> Vec<(f32, f32, f32)> {
        let (cell, z) = (self.cell(), if cfg().on("dock_zoom") && self.drag.is_none() && !self.named() { self.grow() * self.near.now() } else { 0.0 });
        let at: Vec<(f32, f32)> = (0..self.list.len()).map(|n| (self.x_of(n), self.wide_of(n))).collect();
        let grown: Vec<f32> = at.iter().map(|(x, w)| { let d = (self.x - x - w / 2.0).abs() / cell / REACH; if d < 1.0 && *w >= cell { z * ((d * std::f32::consts::PI).cos() + 1.0) / 2.0 } else { 0.0 } }).collect();
        let before: f32 = grown.iter().zip(&at).map(|(g, (x, w))| g * w * ((self.x - x) / w).clamp(0.0, 1.0)).sum();
        let mut x = -before;
        grown.iter().zip(&at).map(|(g, (a, w))| { let r = (a + x, w * (1.0 + g), 1.0 + g); x += w * g; r }).collect()
    }
    fn float(&self) -> f32 { cfg().num("dock_float") }
    fn reserve(&mut self) {
        let h = if cfg().get("dock_hide") == "never" { ((self.high() + 2.0 * self.float()) * self.screen.scale) as i32 } else { 0 };
        if h == self.fixed { return; }
        let was = std::mem::replace(&mut self.fixed, h);
        let mut d = self.data();
        if h == 0 { tray::ask(ABM_REMOVE, &mut d); return; }
        if was == 0 { tray::ask(ABM_NEW, &mut d); }
        let s = self.screen.all;
        let side = self.side();
        (d.uEdge, d.rc) = match side { 0 => (ABE_BOTTOM, RECT { top: s.bottom - h, ..s }), 1 => (ABE_LEFT, RECT { right: s.left + h, ..s }), _ => (ABE_RIGHT, RECT { left: s.right - h, ..s }) };
        tray::ask(ABM_QUERYPOS, &mut d);
        match side { 0 => d.rc.top = d.rc.bottom - h, 1 => d.rc.right = d.rc.left + h, _ => d.rc.left = d.rc.right - h }
        tray::ask(ABM_SETPOS, &mut d);
    }
    /// Merges pins and open windows
    pub fn refresh(&mut self) {
        let c = cfg();
        let (list, mut wins, front) = sh(|s| (s.apps.clone(), s.windows.clone(), s.front));
        // One dock per screen: only its own windows
        if c.on("dock_own") && c.get("dock_screens") == "all" && self.seats.is_none() && !crate::DRY { let me = self.screen.all; wins.retain(|w| { let s = win::screen_of(HWND(w.h as _)).all; (s.left, s.top) == (me.left, me.top) }); }
        let mut old = std::mem::take(&mut self.list);
        let mut entry = |id: &str, pinned: bool| {
            // Look up names every time, the app list is empty right after the start
            let name = match id { "own:view" => "Viewer", "own:tasks" => "Task Manager", "own:notepad" => "Notepad", "own:bin" => "Recycle Bin", "own:clock" => "Clock", _ => id.strip_prefix("dir:").map_or("", |d| d.trim_end_matches('\\').rsplit('\\').next().unwrap_or(d)) }.to_string();
            let name = if !name.is_empty() { name } else { list.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_else(|| old.iter().find(|e| e.id == id && !e.name.is_empty()).map(|e| e.name.clone()).unwrap_or_else(|| if id.contains('\\') { apps::name_of(id) } else { String::new() })) };
            let kind = list.iter().find(|a| a.id == id).map_or_else(|| kinds::guess(id, &name, id), kinds::of);
            if let Some(n) = old.iter().position(|e| e.id == id) { let e = old.remove(n); return Entry { name, windows: vec![], pinned, kind, ..e }; }
            Entry { id: id.into(), name, windows: vec![], pinned, kind, lift: Glide::at(0.0), mark: Glide::at(0.0), hop: None }
        };
        let mut new: Vec<Entry> = vec![];
        if c.on("dock_start") { new.push(entry("start", true)); }
        if c.on("dock_clock") && self.seats.is_none() { new.push(entry("own:clock", true)); }
        for p in c.pins.iter().flatten() { new.push(entry(p, true)); }
        // By handle, because EnumWindows returns z-order
        let mut sorted: Vec<_> = wins.iter().collect();
        sorted.sort_by_key(|w| w.h);
        for w in sorted {
            let id = app_id(w, &list);
            match new.iter_mut().find(|e| e.id == id) { Some(e) => e.windows.push(w.h), None if c.on("dock_running") => { let mut e = entry(&id, false); e.windows.push(w.h); new.push(e); } None => {} }
        }
        if c.on("dock_sort") { new.sort_by_key(|e| if e.pinned { 0 } else { e.kind + 1 }); }
        if !self.order.is_empty() {
            // Manual order. New apps go behind the last one of their kind.
            let from = new.iter().filter(|e| e.pinned).count();
            let loose = new.split_off(from);
            let (mut known, rest): (Vec<Entry>, Vec<Entry>) = loose.into_iter().partition(|e| self.order.contains(&e.id));
            known.sort_by_key(|e| self.order.iter().position(|o| *o == e.id));
            for e in rest { let at = known.iter().rposition(|k| c.on("dock_sort") && k.kind == e.kind).map_or(known.len(), |n| n + 1); if !self.order.contains(&e.id) { self.order.insert(known.get(at).and_then(|k| self.order.iter().position(|o| *o == k.id)).unwrap_or(self.order.len()), e.id.clone()); } known.insert(at, e); }
            new.extend(known);
        }
        if c.on("dock_bin") { let e = entry("own:bin", false); new.push(e); super::look_at_bin(); }
        for e in &mut new { e.mark.go(if e.windows.contains(&front) { 1.0 } else if e.windows.is_empty() { 0.0 } else { 0.35 }, 200.0); }
        self.list = new;
        self.fit = self.fits();
        let w = self.width();
        if self.wide.to == 0.0 { self.wide.jump(w) } else { self.wide.go(w, 220.0) }
    }
    /// Spacers are narrower
    fn wide_of(&self, n: usize) -> f32 { if self.list.get(n).is_some_and(|e| e.id.starts_with("gap:")) { (self.cell() * 0.4).round() } else { self.cell() } }
    fn split(&self) -> Option<usize> { let n = self.list.iter().filter(|e| e.pinned).count(); (n > 0 && n < self.list.len()).then_some(n) }
    fn width(&self) -> f32 { (0..self.list.len()).map(|n| self.wide_of(n)).sum::<f32>() + 2.0 * self.pad() + if self.split().is_some() { GAP } else { 0.0 } }
    fn x_of(&self, n: usize) -> f32 { self.pad() + (0..n).map(|n| self.wide_of(n)).sum::<f32>() + if self.split().is_some_and(|s| n >= s) { GAP } else { 0.0 } }
    fn state(&self) -> String { format!("{}{:?}{:?}{:?}{}", if self.list.iter().any(|e| e.id == "own:clock") { super::bar::time_text(false) } else { String::new() }, self.list.iter().map(|e| (&e.id, e.windows.len(), count(e), super::bin_full() && e.id == "own:bin", e.mark.to.to_bits(), { let a = address(&e.id); (icon(&a, self.pixels()).is_some(), super::bare(&a, self.pixels())) })).collect::<Vec<_>>(), self.hover, self.drag.map(f32::to_bits), self.screen.scale) }
    fn pixels(&self) -> i32 { (self.size() * self.screen.scale).round() as i32 }

    fn paint(&mut self) {
        let (t, sc) = (theme().for_bar(), self.screen.scale);
        let (framed, tiles) = (t.frame != skin::Frame::Flat, cfg().on("dock_tiles"));
        let label = self.label();
        let (side, deep, full) = (self.side(), self.deep(), self.full());
        // At the side the bar takes a part of the height
        let most = if full { let a = self.screen.all; if side == 0 { (a.right - a.left) as f32 / sc } else { (a.bottom - a.top) as f32 / sc - if cfg().on("bar") { cfg().num("bar_height") } else { 0.0 } } } else { (self.width().max(self.wide.now()) + 2.0 * (SIDE + self.more())).ceil() };
        let (w, h) = ((most * sc) as i32, (deep * sc) as i32);
        if side == 0 { self.surface.size(w, h); } else { self.surface.size(h, w); }
        let m = |a: f32, b: f32, long: f32, thick: f32| match side { 0 => rect(a, b, long, thick), 1 => rect(deep - b - thick, a, thick, long), _ => rect(b, a, thick, long) };
        let named = self.named();
        let labels = !named && cfg().on("dock_labels") && self.drag.is_none() && !preview::is_open();
        let places = self.spread();
        let (size, own) = (self.size(), cfg().on("dock_color"));
        let large = (size * (1.0 + self.grow()) * sc).round() as i32;
        self.surface.at.set(Some(self.stands()));
        self.surface.draw(sc, |c| {
            let wide = self.wide.now();
            let left = self.left();
            let (a, b) = places.first().zip(places.last()).map_or((0.0, 0.0), |(f, l)| (f.0 - self.pad(), l.0 + l.1 + self.pad() - self.width()));
            let all = m(left + a, label, wide - a + b, self.high());
            let r = t.corner * 1.36;
            // On the NeXT the tiles are the dock
            if tiles && t.frame == skin::Frame::Carved {} else if framed && !full { t.base(c, all, self.float(), false); } else
            // Vertical docks extend past the edge to hide the corners, and long ones past both ends
            if full { let p = m(-2.0 * r, label, most + 4.0 * r, self.high()); t.base(c, match side { 0 => Rect { h: p.h + 2.0 * r, ..p }, 1 => Rect { x: p.x - 2.0 * r, w: p.w + 2.0 * r, ..p }, _ => Rect { w: p.w + 2.0 * r, ..p } }, 1.0, false); } else
            if side == 0 || self.float() > 0.0 { t.base(c, all, self.float(), false); } else { t.base(c, Rect { x: if side == 1 { all.x - r * 2.0 } else { all.x }, w: all.w + r * 2.0, ..all }, 1.0, false); }
            c.clipped(if side == 0 { rect(all.x, 0.0, all.w, all.bottom()) } else { rect(0.0, 0.0, deep, most) }, || {
                if let Some(s) = self.split() { let x = left + places[s].0 - GAP / 2.0; if side != 0 { c.blend(rect(all.x + 8.0, x, all.w - 16.0, 1.0), 0.0, (all.x + 8.0, 0.0), (all.right() - 8.0, 0.0), &[(0.0, t.strong.a(0.0)), (0.5, t.strong.a(0.22)), (1.0, t.strong.a(0.0))]); } else { c.blend(rect(x, all.y + 8.0, 1.0, all.h - 16.0), 0.0, (0.0, all.y + 8.0), (0.0, all.bottom() - 8.0), &[(0.0, t.strong.a(0.0)), (0.5, t.strong.a(0.22)), (1.0, t.strong.a(0.0))]); } }
                for (n, e) in self.list.iter().enumerate() {
                    let (px, pw, grown) = places[n];
                    let mut x = left + px;
                    if let (Some(d), Some((p, _))) = (self.drag, self.pressed) && p == n { x += d; }
                    if e.id.starts_with("gap:") { continue; }
                    let up = e.lift.now();
                    let held = self.pressed.is_some_and(|p| p.0 == n) && self.drag.is_none();
                    let address = address(&e.id);
                    let picture = if matches!(e.id.as_str(), "start" | "own:bin" | "own:clock") || e.id.starts_with("gap:") { None } else { (if grown > 1.02 { icon(&address, large) } else { None }).or_else(|| icon(&address, self.pixels())) };
                    let color = if own { picture.as_ref().and_then(|p| color_of(&e.id, p)) } else { None };
                    if tiles { let r = m(x + 0.5, label + 1.0, pw - 1.0, self.high() - 2.0); if framed { skin::button(c, r, t.back.a(1.0), if held { skin::Press::Down } else if up > 0.3 { skin::Press::Over } else { skin::Press::Up }); } else { c.round(r, t.corner.min(10.0), t.fold); } }
                    let plate = m(x + 1.0, label + 2.0, pw - 2.0, if named { self.high() - 4.0 } else { TOP + size }); // ends above the marks
                    if up > 0.01 && !(tiles && framed) { c.round(plate, r * 0.66, if held { t.raised.mix(t.strong, 0.14) } else { t.raised.mix(color.unwrap_or(t.strong), 0.1) }.a(up)); c.edge(plate, r * 0.66, t.strong.a(0.08 * up), 1.0); }
                    let zoom = if cfg().on("dock_zoom") { grown } else { 1.0 + self.grow().min(0.12) * up } * if held { 0.9 } else { 1.0 };
                    let k = size * zoom;
                    // Bounce while the app starts
                    let hop = e.hop.map_or(0.0, |s| { let p = s.elapsed().as_secs_f32() / HOPS; if p < 1.0 { (p * std::f32::consts::PI * 3.0).sin().abs() * (1.0 - p * 0.55) * size * 0.42 } else { 0.0 } });
                    let foot = label + TOP + size - if held { size * 0.05 } else { 0.0 };
                    let i = if named { rect(all.x + 8.0 + hop, x + (pw - k) / 2.0, k, k) } else { m(x + (pw - k) / 2.0, foot - k - hop, k, k) };
                    if named && e.id != "own:clock" { let x = i.right() + 9.0; c.text(if e.id == "start" { "Start" } else { &e.name }, rect(x, i.y, all.right() - x - 10.0, k), if mark_of(e) { medium(12.5) } else { text(12.5) }, t.strong, Align::Left); }
                    let mark = e.mark.now();
                    let on = ((mark - 0.35) / 0.65).clamp(0.0, 1.0);
                    if on > 0.02 && let Some(g) = color { c.glow(rect(i.x + k * 0.28, i.y + k * 0.42, k * 0.44, k * 0.4), k * 0.2, k * 0.42, g.a(0.3 * on)); }
                    if e.id == "start" { if t.linux { dots(c, i, t.mark()) } else { start_mark(c, i, t.strong, t.ring) } }
                    else if e.id == "own:clock" { clock(c, if named { rect(all.x + 8.0, i.y, all.w - 16.0, k) } else { i }, &t, named); }
                    else if e.id == "own:bin" { bin(c, i, &t, super::bin_full()); }
                    else if let Some(p) = picture { c.image(&p, i, 0.0, 1.0); }
                    else if super::bare(&address, self.pixels()) { super::tile(c, i, &e.name); }
                    if let Some(n) = count(e) {
                        let s = if n > 99 { "99+".to_string() } else { n.to_string() };
                        let f = bold((k * 0.27).clamp(9.0, 13.0));
                        let bh = (k * 0.40).clamp(13.0, 20.0);
                        let bw = (width(&s, f) + bh * 0.55).max(bh);
                        let b = rect(if side == 0 { (i.right() - bw * 0.72).min(x + pw - bw) } else { i.right() - bw * 0.72 }, i.y - bh * 0.18, bw, bh);
                        c.round(b.inset(-1.5), bh / 2.0 + 1.5, t.back.a(0.9));
                        c.round(b, bh / 2.0, Color(0xE5484D, 1.0));
                        c.text(&s, b, f, Color(0xFFFFFF, 1.0), Align::Center);
                    }
                    if mark > 0.02 {
                        let several = e.windows.len() > 1;
                        let w = if several { 9.0 + 9.0 * on } else { 3.0 + 11.0 * on };
                        let line = m(x + (pw - w) / 2.0, label + self.high() - 5.0, w, 3.0);
                        let ink = color.unwrap_or(t.accent);
                        if on > 0.02 && color.is_some() { c.glow(line, 1.5, 5.0, ink.a(0.5 * on)); }
                        c.round(line, 1.5, t.ash.mix(ink, on).a((mark / 0.35).min(1.0)));
                    }
                }
            });
            if let Some((n, e)) = self.hover.filter(|n| labels && self.list.get(*n).is_some_and(|e| !e.id.starts_with("gap:"))).and_then(|n| self.list.get(n).map(|e| (n, e))) {
                let name = if e.id == "start" { "Start" } else { &e.name };
                let (mid, up) = (left + places[n].0 + places[n].1 / 2.0, e.lift.now());
                let air = if self.float() > 0.0 { size * self.grow() } else { 0.0 } + 6.0;
                if side == 0 { chip(c, name, mid, label - air, most, up); } else { let w = (width(name, medium(12.0)) + 20.0).min(220.0); chip(c, name, if side == 1 { deep - label + air + w / 2.0 } else { label - air - w / 2.0 }, mid + 12.5, deep, up); }
            }
        });
        self.put();
    }
    fn put(&self) {
        let p = self.shown.now();
        let below = ((self.high() + self.float() + 6.0) * self.screen.scale * (1.0 - p)) as i32;
        let at = self.stands();
        let (x, y) = match self.side() { 0 => (0, below), 1 => (-below, 0), _ => (below, 0) };
        self.surface.show(self.me, at.x + x, at.y + y, (p * 1.6).min(1.0));
    }
    fn stands(&self) -> POINT {
        let (s, k) = (self.screen.all, self.screen.scale);
        let along = |from: i32, to: i32, long: i32, bar: f32| if self.full() { from + (bar * k) as i32 } else if cfg().get("dock_align") == "start" { from + ((8.0 + bar - (long as f32 / k - self.wide.now()) / 2.0) * k) as i32 } else { (from + to - long) / 2 };
        let across = ((self.label() + self.high() + self.float()) * k) as i32;
        let c = cfg();
        let bar = if c.on("bar") && c.get("bar_edge") == "top" { c.num("bar_height") } else { 0.0 };
        match self.side() { 0 => POINT { x: along(s.left, s.right, self.surface.w, 0.0), y: s.bottom - across }, 1 => POINT { x: s.left - ((self.below() - self.float()) * k) as i32, y: along(s.top, s.bottom, self.surface.h, bar) }, _ => POINT { x: s.right - across, y: along(s.top, s.bottom, self.surface.h, bar) } }
    }
    /// A window overlaps the dock's area
    fn in_the_way(&self) -> bool {
        let mine = self.body();
        sh(|x| x.windows.iter().map(|w| w.h).collect::<Vec<_>>()).into_iter().any(|h| {
            let h = HWND(h as _);
            if unsafe { IsIconic(h).as_bool() } { return false; }
            let r = win::rect_of(h);
            r.left < mine.right && r.right > mine.left && r.bottom > mine.top && r.top < mine.bottom
        })
    }
    fn wanted(&self) -> bool {
        if win::covered(&self.screen) { return false; }
        let p = win::pointer();
        let (r, near) = (win::rect_of(self.me), (6.0 * self.screen.scale) as i32);
        let b = self.body();
        let on_it = self.out && match self.side() { 0 => p.x >= r.left && p.x < r.right && p.y >= b.top - near && p.y <= self.screen.all.bottom, 1 => p.y >= r.top && p.y < r.bottom && p.x < b.right + near && p.x >= self.screen.all.left, _ => p.y >= r.top && p.y < r.bottom && p.x >= b.left - near && p.x <= self.screen.all.right };
        if on_it || self.drag.is_some() || menu::is_open() || preview::busy() || island::busy(sh(|s| s.island)) || self.stay_until.is_some_and(|t| t > std::time::Instant::now()) { return true; }
        match cfg().get("dock_hide") { "never" => true, "cover" => !self.in_the_way(), _ => win::visible(sh(|s| s.launcher)) && cfg().get("launcher_place") == "dock" }
    }
    fn follow(&mut self) {
        let want = self.wanted();
        if want != self.out { if want { self.refresh(); } self.out = want; self.shown.slide(want as i32 as f32, if want { 460.0 } else { 340.0 }); win::post(sh(|s| s.island), SHOW, want as usize, 0); if !want { preview::close(); }
            if want { win::place(self.me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE); } else { self.point(None); } win::animate(self.me); }
        let game = win::covered(&self.screen);
        if win::visible(self.edge) == game { unsafe { let _ = ShowWindow(self.edge, if game { SW_HIDE } else { SW_SHOWNA }); } }
    }
    fn point(&mut self, n: Option<usize>) {
        if n == self.hover { return; }
        self.hover = n;
        for (i, e) in self.list.iter_mut().enumerate() { e.lift.go((Some(i) == n) as i32 as f32, 140.0); }
        win::animate(self.me);
        // Delay before the first preview only
        if n.is_some() { win::timer(self.me, PEEK, if preview::is_open() { 60 } else { 380 }); } else { win::stop(self.me, PEEK); }
    }
    fn peek(&mut self) {
        win::stop(self.me, PEEK);
        let Some(e) = self.hover.and_then(|n| self.list.get(n)) else { return };
        if !cfg().on("dock_preview") || e.windows.is_empty() || self.drag.is_some() || menu::is_open() { return preview::close(); }
        if preview::shows(&e.id) { return; }
        let (n, id, name, w) = (self.hover.unwrap_or(0), e.id.clone(), e.name.clone(), e.windows.clone());
        let mut at = self.above(n);
        if self.side() == 0 { at.y -= (2.0 * self.screen.scale) as i32; }
        self.aside();
        preview::show(&id, &name, &w, icon(&address(&id), self.pixels()), at);
        self.paint();
    }
    fn at(&self, l: LPARAM) -> Option<usize> {
        let (x, y) = self.turned(l);
        if y < self.label() - self.size() * self.grow() { return None; }
        let x = x - self.left();
        self.spread().iter().position(|p| x >= p.0 && x < p.0 + p.1)
    }
    fn aim(&mut self, l: LPARAM) {
        self.aim = self.turned(l).0 - self.left();
        if self.near.to < 1.0 { if self.near.now() < 0.05 { self.x = self.aim; } self.near.go(1.0, 170.0); }
        win::animate(self.me);
    }
    fn above(&self, n: usize) -> POINT { if let Some((s, _)) = &self.seats { return s.get(n).copied().unwrap_or_else(win::pointer); } let r = win::rect_of(self.me); let k = self.screen.scale; let along = ((self.left() + self.spread().get(n).map_or(0.0, |p| p.0 + p.1 / 2.0)) * k) as i32; match self.side() { 1 => return POINT { x: self.body().right + (6.0 * k) as i32, y: r.top + along }, 2 => return POINT { x: self.body().left - (6.0 * k) as i32, y: r.top + along }, _ => {} } let left = (self.surface.w as f32 / self.screen.scale - self.wide.now()) / 2.0; POINT { x: r.left + ((left + self.spread().get(n).map_or(0.0, |p| p.0 + p.1 / 2.0)) * self.screen.scale) as i32, y: r.top + ((self.label() - if cfg().on("dock_zoom") { self.size() * GROW - 6.0 } else { 4.0 }) * self.screen.scale) as i32 } }

    /// Moves app `n` while dragging. Returns the new index and the remaining offset.
    /// Dropping a running app between the pins pins it
    fn moved(&mut self, n: usize, by: f32) -> (usize, f32) {
        let was = self.x_of(n);
        let first = self.list.iter().take(2).filter(|e| fixed(&e.id)).count();
        let pins = self.list.iter().enumerate().filter(|(i, e)| *i != n && e.pinned).count(); // without this one
        let bin = self.list.last().is_some_and(|e| e.id == "own:bin") as usize;
        let last = if self.guest { (self.list.len() - 1).saturating_sub(bin) } else { pins };
        let near = |k: &usize| (self.x_of(*k) - was - by).abs();
        let to = (0..self.list.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(n).clamp(first.min(last), last);
        if to == n { return (n, 0.0); }
        let mut e = self.list.remove(n);
        if self.guest { e.pinned = to < pins; }
        self.list.insert(to, e);
        (to, self.x_of(to) - was)
    }
    pub fn click(&mut self, n: usize, new: bool) {
        win::stop(self.me, PEEK);
        preview::close();
        let e = &self.list[n];
        if e.id == "start" { return win::post(sh(|s| s.hub), LAUNCHER, 0, 0); }
        if e.id == "own:clock" { return win::post(sh(|s| s.hub), super::PANEL, 0, 0); }
        if e.id.starts_with("gap:") { return; }
        if e.id == "own:bin" { return sys::ourselves("--files shell:recyclebinfolder"); }
        if let Some(d) = e.id.strip_prefix("dir:") { if new { return sys::ourselves(&format!("--files \"{d}\"")); } self.aside(); return super::shelf::folder(d.into(), self.above(n), self.up()); }
        if e.id == "Microsoft.Windows.Explorer" && (new || e.windows.is_empty()) && cfg().on("files_dock") { return sys::ourselves("--files"); }
        if (new || e.windows.is_empty()) && crate::ui::ms(1.0) > 0.0 { self.list[n].hop = Some(std::time::Instant::now()); win::animate(self.me); }
        let e = &self.list[n];
        match e.windows.as_slice() {
            [] => super::launch(&e.id),
            _ if new => super::begin_app(&e.id),
            [one] => open::toggle(HWND(*one as _)),
            many => { let l = many.iter().map(|h| { let h = *h; menu::item(sign::SCREEN, win::title_of(HWND(h as _)), move || open::toggle(HWND(h as _))) }).collect(); self.menu(l, n); }
        }
    }
    pub fn options(&self, n: usize) {
        win::stop(self.me, PEEK);
        preview::close();
        use menu::{item, line};
        let e = &self.list[n];
        if e.id == "start" { self.aside(); return super::bar::settings_menu(self.above(n), self.up()); }
        let (id, wins, pinned) = (e.id.clone(), e.windows.clone(), e.pinned);
        if id == "own:clock" { return self.menu(vec![item(sign::CLOSE, "Take it out of the dock", || { config::change(|c| c.set("dock_clock", "off")); win::post(sh(|s| s.hub), RELOAD, 0, 0); })], n); }
        if id.starts_with("gap:") { return self.menu(vec![item(sign::CLOSE, "Remove spacer", move || pin(&id, false))], n); }
        if id == "own:bin" { let me = self.me.0 as isize; return self.menu(vec![item(sign::OPEN, "Open", || sys::ourselves("--files shell:recyclebinfolder")), item(sign::BIN, "Empty the Recycle Bin", move || super::answers::empty_bin(HWND(me as _))), line(), item(sign::CLOSE, "Take it out of the dock", || { config::change(|c| c.set("dock_bin", "off")); win::post(sh(|s| s.hub), RELOAD, 0, 0); })], n); }
        if let Some(d) = id.strip_prefix("dir:") { let d = d.to_string(); return self.menu(vec![item(sign::FOLDER, "Open in Files", move || sys::ourselves(&format!("--files \"{d}\""))), item("\u{E784}", "Add spacer after it", { let id = id.clone(); move || gap(&id) }), line(), item(sign::UNPIN, "Take it out of the dock", move || pin(&id, false))], n); }
        let mut l: Vec<menu::Item> = wins.iter().take(8).map(|h| { let h = *h; item(sign::SCREEN, win::title_of(HWND(h as _)), move || open::toggle(HWND(h as _))) }).collect();
        if !l.is_empty() { l.push(line()); }
        let own = super::offers(&id, &wins, self.screen.scale, || {});
        // Browsers have their own entry for this. Our windows don't need one.
        let twice = !wins.is_empty() && (id.starts_with("own:") || own.iter().any(|i| i.text.to_lowercase().contains("new window")));
        if !own.is_empty() { l.extend(own); l.push(line()); }
        if !twice { l.push(item(sign::OPEN, if wins.is_empty() { "Open" } else { "New window" }, { let (id, new) = (id.clone(), !wins.is_empty()); move || if new { super::begin_app(&id) } else { super::launch(&id) } })); }
        if id == "own:view" {} else if pinned { l.push(item(sign::UNPIN, "Unpin from dock", { let id = id.clone(); move || pin(&id, false) })); } else { l.push(item(sign::PIN, "Pin to dock", { let id = id.clone(); move || pin(&id, true) })); }
        if pinned && id != "own:view" { l.push(item("\u{E784}", "Add spacer after it", { let id = id.clone(); move || gap(&id) })); }
        if !wins.is_empty() {
            if wins.len() == 1 { let h = wins[0]; l.push(item("\u{E7B3}", "Live thumbnail on top", move || super::eye::begin(HWND(h as _)))); if let Some(w) = sh(|s| s.windows.iter().find(|w| w.h == h).cloned()) { l.extend(super::scenes::lines(&w)); } }
            l.push(line());
            l.push(item(sign::CLOSE, if wins.len() > 1 { "Close all windows" } else { "Close window" }, { let w = wins.clone(); move || for h in w { open::end(HWND(h as _)); } }));
            l.push(item(sign::POWER, "End task", move || { for h in wins.into_iter().filter(|_| !crate::DRY) { let id = open::process_of(HWND(h as _)); unsafe { use windows::Win32::System::Threading::*; if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, id) { let _ = TerminateProcess(p, 1); let _ = CloseHandle(p); } } } }));
        }
        self.menu(l, n);
    }
    fn up(&self) -> bool { self.seats.as_ref().is_none_or(|s| s.1) }
}

pub fn pin(id: &str, on: bool) {
    config::change(|c| { let p = c.pins.get_or_insert_default(); p.retain(|x| x != id); if on { p.push(id.into()); } });
    win::post(sh(|s| s.dock), REDRAW, 1, 0);
}
fn gap(after: &str) {
    config::change(|c| { let p = c.pins.get_or_insert_default(); let n = (1..).find(|n| !p.contains(&format!("gap:{n}"))).unwrap_or(0); let at = p.iter().position(|x| x == after).map_or(p.len(), |i| i + 1); p.insert(at, format!("gap:{n}")); });
    win::post(sh(|s| s.dock), REDRAW, 1, 0);
}
/// Unread count at the start of a title: "(3) Chat"
fn waiting(title: &str) -> Option<u32> { let (n, rest) = title.trim_start().strip_prefix('(')?.split_once(')')?; let n = n.trim_end_matches('+'); (!rest.is_empty() && (1..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.parse().ok()).flatten().filter(|n| *n > 0) }
fn count(e: &Entry) -> Option<u32> { if !cfg().on("dock_count") { return None; } e.windows.iter().filter_map(|h| waiting(&win::title_of(HWND(*h as _)))).max() }
fn bin(c: &Canvas, r: Rect, t: &crate::ui::Theme, full: bool) {
    let k = r.w;
    c.round(r.inset(k * 0.04), k * 0.24, t.raised);
    c.edge(r.inset(k * 0.04), k * 0.24, t.strong.a(0.08), 1.0);
    if full { c.round(rect(r.x + k * 0.36, r.y + k * 0.42, k * 0.28, k * 0.30), k * 0.05, t.ring.a(0.75)); }
    c.glyph(sign::BIN, r, k * 0.5, t.strong);
}
pub fn pinned(id: &str) -> bool { cfg().pins.iter().flatten().any(|p| p == id) }

/// Dominant colour of the icon, cached
/// Label. `low`: bottom edge.
pub fn chip(c: &Canvas, name: &str, mid: f32, low: f32, most: f32, up: f32) {
    let t = theme();
    let w = (width(name, medium(12.0)) + 20.0).min(280.0);
    let r = rect((mid - w / 2.0).clamp(2.0, (most - w - 2.0).max(2.0)), low - 25.0 + 4.0 * (1.0 - up), w, 25.0);
    c.fade.set(up);
    t.ground(c, r, t.corner.min(8.0));
    t.edge(c, r, t.corner.min(8.0));
    c.text(name, Rect { x: r.x + 10.0, w: w - 20.0, h: 24.0, ..r }, medium(12.0), t.strong, Align::Center);
    c.fade.set(1.0);
}
/// Files uses its own icon
pub(super) fn address(id: &str) -> String { if let Some(d) = id.strip_prefix("dir:") { d.to_string() } else if id == "Microsoft.Windows.Explorer" && (cfg().linux() || cfg().on("files_dock")) { super::dressed("own:files".into()) } else { super::dressed(super::picture(id)) } }
/// Start and the clock stay where they are, and are not among the pins
fn fixed(id: &str) -> bool { matches!(id, "start" | "own:clock") }
fn mark_of(e: &Entry) -> bool { !e.windows.is_empty() }
/// Time, and the day below it
fn clock(c: &Canvas, r: Rect, t: &crate::ui::Theme, wide: bool) {
    let (time, day) = (super::bar::time_text(false), super::bar::date_text(windows::core::w!("d MMM")));
    if wide { c.text(&time, r, bold(14.0), t.strong, Align::Left); return c.text(&day, r, text(12.0), t.ash, Align::Right); }
    // As large as the tile allows
    let big = (1..=20).rev().map(|n| bold(n as f32)).find(|f| width(&time, *f) <= r.w - 1.0).unwrap_or(bold(8.0));
    let two = r.h >= 30.0;
    c.text(&time, if two { rect(r.x - 3.0, r.y + r.h * 0.08, r.w + 6.0, r.h * 0.5) } else { rect(r.x - 3.0, r.y, r.w + 6.0, r.h) }, big, t.strong, Align::Center);
    if two { c.text(&day, rect(r.x - 3.0, r.y + r.h * 0.54, r.w + 6.0, r.h * 0.38), text((big.1 * 0.8).clamp(8.0, 12.0)), t.ash, Align::Center); }
}
pub(super) fn color_of(id: &str, p: &Image) -> Option<Color> {
    thread_local!(static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Option<Color>>> = std::cell::RefCell::default());
    KNOWN.with_borrow_mut(|k| match k.get(id) { Some(c) => *c, None => { let c = tint(p); k.insert(id.into(), c); c } })
}

pub(super) fn dots(c: &Canvas, r: Rect, color: Color) {
    let k = r.w / 24.0;
    for i in 0..9 { let (x, y) = (r.x + r.w / 2.0 + ((i % 3) as f32 - 1.0) * 6.5 * k, r.y + r.h / 2.0 + 1.0 + ((i / 3) as f32 - 1.0) * 6.5 * k); c.round(rect(x - 1.7 * k, y - 1.7 * k, 3.4 * k, 3.4 * k), 1.7 * k, color); }
}

pub fn start_mark(c: &Canvas, r: Rect, color: Color, last: Color) {
    let k = r.w * 0.27;
    let g = r.w * 0.07;
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    for (a, b, s) in [(-1.0, -1.0, 1.0), (1.0, -1.0, 1.0), (-1.0, 1.0, 1.0), (1.0, 1.0, 0.42f32)] {
        let (cx, cy) = (x + a * (g / 2.0 + k / 2.0), y + b * (g / 2.0 + k / 2.0));
        c.round(rect(cx - k * s / 2.0, cy - k * s / 2.0, k * s, k * s), k * s * 0.28, if s < 1.0 { last } else { color });
    }
}

pub fn app_at(h: HWND, p: POINT) -> Option<String> {
    let v = win::find(h)?;
    let mut v = v.try_borrow_mut().ok()?;
    let d = unsafe { &mut *(&mut *v as *mut dyn View as *mut Dock) };
    let r = win::rect_of(h);
    let n = d.at(LPARAM(((p.x - r.left) as u16 as isize) | ((p.y - r.top) as u16 as isize) << 16));
    d.point(n);
    n.and_then(|n| d.list.get(n)).map(|e| e.id.clone())
}
impl View for Dock {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            // Don't refresh while the user is dragging
            REDRAW if self.drag.is_some() => {}
            REDRAW => {
                if self.out || self.shown.moving() || self.list.is_empty() { self.refresh(); }
                self.follow();
                let s = self.state();
                if s != self.last { self.last = s; if self.out || self.shown.moving() { win::animate(self.me); } }
            }
            RELOAD => {
                let (r, side) = (win::rect_of(self.edge), self.side());
                if self.seats.is_none() && !self.edge.is_invalid() && ((r.bottom - r.top == 1) != (side == 0) || side == 1 && r.left != self.screen.all.left || side == 2 && r.right != self.screen.all.right) {
                    // Edge changed: recreate the trigger window and the reserved space
                    if let Ok(new) = brings(&self.screen, self.me) { win::post(std::mem::replace(&mut self.edge, new), WM_CLOSE, 0, 0); }
                    if self.fixed != 0 { tray::ask(ABM_REMOVE, &mut self.data()); self.fixed = 0; }
                }
                super::land::accept(self.me, self.edge); self.reserve(); self.last.clear(); self.refresh(); self.follow(); win::animate(self.me); }
            SHOW => { self.stay_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(500)); self.follow(); win::timer(self.me, HIDE, 600); }
            WM_TIMER if w.0 == PEEK => self.peek(),
            WM_TIMER => { if preview::is_open() && self.hover.is_none() && !preview::busy() { preview::close(); } self.follow(); if !self.out || cfg().get("dock_hide") == "never" { win::stop(self.me, HIDE); } else { win::timer(self.me, HIDE, 250); } }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                if let Some((n, from)) = self.pressed && w.0 & 1 != 0 {
                    let x = self.turned(l).0;
                    if !fixed(&self.list[n].id) && ((x - from).abs() > 6.0 || self.drag.is_some()) {
                        if self.drag.is_none() { self.guest = !self.list[n].pinned; preview::close(); self.point(None); }
                        self.drag = Some(x - from);
                        let (to, shift) = self.moved(n, x - from);
                        (self.pressed, self.drag) = (Some((to, from + shift)), Some(x - from - shift));
                        self.paint();
                        return DONE;
                    }
                }
                self.aim(l);
                let at = self.at(l);
                self.point(at);
                win::tell_when_left(self.me);
                win::timer(self.me, HIDE, 250);
            }
            win::LEFT => { self.near.go(0.0, 220.0); self.point(None); win::timer(self.me, HIDE, 350); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { self.pressed = self.at(l).map(|n| (n, self.turned(l).0)); unsafe { SetCapture(self.me); } self.paint(); }
            WM_LBUTTONUP => {
                let p = self.pressed.take();
                unsafe { let _ = ReleaseCapture(); }
                self.paint();
                if self.drag.take().is_some() {
                    let ids = |pinned: bool| -> Vec<String> { self.list.iter().filter(|e| e.pinned == pinned && !fixed(&e.id)).map(|e| e.id.clone()).collect() };
                    let (pins, loose) = (ids(true), ids(false));
                    if self.guest { self.order = loose; }
                    config::change(|c| c.pins = Some(pins));
                    self.refresh();
                    self.paint();
                }
                else if let Some((n, _)) = p && self.at(l) == Some(n) { self.click(n, win::held(VK_SHIFT)); }
            }
            WM_MBUTTONUP => if let Some(n) = self.at(l) { self.click(n, true); },
            WM_MOUSEWHEEL if cfg().on("dock_wheel") => if let Some(e) = self.hover.and_then(|n| self.list.get(n)) {
                let exe = sh(|s| s.windows.iter().find(|x| e.windows.contains(&x.h)).map(|x| x.exe.clone())).unwrap_or_default();
                let v = if exe.is_empty() { vec![] } else { sys::audio::voices(&sys::audio::player_name(exe.rsplit('\\').next().unwrap_or(""))) };
                if !v.is_empty() && let Some((now, _)) = sys::audio::player_level(&v) {
                    let to = (now + win::wheel(w) * 0.04).clamp(0.0, 1.0);
                    sys::audio::player_set(&v, to);
                    super::live::say(super::live::News { rank: 2, sign: sign::SOUND[3], text: format!("{}  {}", e.name, super::bar::percent(to)), ms: 1200, part: Some(to), ink: super::live::Ink::Plain, act: None });
                }
            },
            WM_RBUTTONUP => match self.at(l) { Some(n) => self.options(n), None => super::bar::settings_menu(win::pointer(), true) },
            WM_DESTROY => { if self.fixed != 0 { tray::ask(ABM_REMOVE, &mut self.data()); } win::post(self.edge, WM_CLOSE, 0, 0); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.at(l).is_some()) }
    fn frame(&mut self) -> bool {
        let far = self.aim - self.x;
        if far.abs() > 0.3 { self.x += far * 0.38; } else { self.x = self.aim; }
        for e in &mut self.list { if e.hop.is_some_and(|h| h.elapsed().as_secs_f32() > HOPS || !e.windows.is_empty() && h.elapsed().as_secs_f32() > HOPS / 3.0) { e.hop = None; } }
        let inner = self.wide.moving() || self.near.moving() || far.abs() > 0.3 && self.near.now() > 0.0 || self.list.iter().any(|e| e.lift.moving() || e.mark.moving() || e.hop.is_some());
        if self.last.is_empty() || inner || !self.shown.moving() || self.surface.w == 0 { self.paint(); } else { self.put(); }
        self.shown.moving() || inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_clicks_in_every_material() {
        crate::monkey::apart("dockclicks");
        let screen = crate::monkey::furnish(true, "dark");
        for material in ["solid", "frost", "clear", "paper"] { for float in ["0", "8"] {
            for (k, v) in [("material", material), ("dock_float", float)] { config::set_for_test(k, v); }
            let (_, v) = win::open(Dock { shown: Glide::at(1.0), ..fresh(screen) }, win::floating("AntiBloat.Test")).unwrap();
            let mut d = v.borrow_mut();
            d.list = ["start", "a", "b", "c"].map(|id| Entry { id: id.into(), name: id.into(), windows: vec![], pinned: false, kind: 0, lift: Glide::at(0.0), mark: Glide::at(0.0), hop: None }).into();
            let w = d.width();
            d.wide.jump(w);
            d.paint();
            let (b, at, k) = (d.body(), d.stands(), screen.scale);
            let r = rect((b.left - at.x) as f32 / k, (b.top - at.y) as f32 / k, (b.right - b.left) as f32 / k, d.high());
            assert_eq!(d.surface.holes(k, Rect { x: r.x + 14.0, y: r.y + 8.0, w: r.w - 28.0, h: r.h - 16.0 }), 0, "{material}, {float}");
        } }
    }
    #[test]
    fn icons_have_room() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        config::set_for_test("design", "linux");
        config::set_for_test("dock_preview", "off");
        let (_, v) = win::open(Dock { shown: Glide::at(1.0), ..fresh(Screen { scale: 1.0, ..win::screens()[0] }) }, win::floating("AntiBloat.Test")).unwrap();
        let mut d = v.borrow_mut();
        let all = apps::all();
        let entry = |id: &str, name: &str, n: usize| Entry { id: id.into(), name: name.into(), windows: vec![0; n], pinned: false, kind: 0, lift: Glide::at(0.0), mark: Glide::at(match n { 0 => 0.0, 1 => 0.35, _ => 1.0 }), hop: None };
        d.list = vec![entry("start", "Start", 0)];
        for (i, n) in ["File Explorer", "Discord", "Discord Canary", "Brave", "Spotify", "Voicemeeter Banana", "Notepad", "Command Prompt"].iter().enumerate() { if let Some(a) = all.iter().find(|a| a.name == *n) { super::super::icon_now(&address(&a.id), d.pixels()); d.list.push(entry(&a.id, n, [1, 1, 2, 1, 0, 1, 3, 1][i])); } }
        if d.list.len() < 5 { return; }
        d.hover = Some(3);
        d.list[3].lift = Glide::at(1.0);
        let w = d.width();
        d.wide.jump(w);
        d.near = Glide::at(1.0);
        d.x = d.x_of(3) + d.cell() * 0.6;
        d.aim = d.x;
        for e in &d.list { if e.id != "start" { super::super::icon_now(&address(&e.id), (d.size() * (1.0 + d.grow())).round() as i32); } }
        d.paint();
        d.surface.save("dock.bmp");
        for (name, n) in [("first", 0), ("last", d.list.len() - 1)] {
            for e in &mut d.list { e.lift = Glide::at(0.0); }
            (d.hover, d.x) = (Some(n), d.x_of(n) + d.cell() * 0.5);
            d.list[n].lift = Glide::at(1.0);
            d.paint();
            d.surface.save(&format!("dock-{name}.bmp"));
        }
        for x in 0..60 { d.x = x as f32 * w / 59.0; let p = d.spread(); assert!(p.windows(2).all(|p| p[1].0 >= p[0].0 + p[0].1 - 0.1), "{p:?}"); }
        assert!(d.size() * (1.0 + d.grow()) < d.cell() && d.size() * d.grow() < TOP, "it would stick out at the top");
    }
    /// From corner to corner, and every icon still under its own point
    #[test]
    fn a_dock_along_the_whole_edge() {
        crate::monkey::apart("longdock");
        for scale in [1.0f32, 1.25] {
            let screen = Screen { all: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, scale, ..crate::monkey::furnish(true, "dark") };
            for (edge, align, bar) in [("left", "start", "top"), ("right", "middle", "top"), ("left", "start", "bottom"), ("bottom", "middle", "top"), ("bottom", "start", "top")] {
                for (k, v) in [("dock_long", "on"), ("dock_edge", edge), ("dock_align", align), ("bar_edge", bar), ("dock_zoom", "off"), ("dock_bin", "on")] { config::set_for_test(k, v); }
                let (h, v) = win::open(Dock { shown: Glide::at(1.0), out: true, ..fresh(screen) }, win::floating("AntiBloat.Test")).unwrap();
                let mut d = v.borrow_mut();
                d.me = h;
                d.refresh();
                let w = d.width();
                d.wide.jump(w);
                d.paint();
                d.surface.save(&format!("longdock-{edge}-{align}-{bar}.bmp"));
                let (b, high) = (d.body(), (config::cfg().num("bar_height") * scale) as i32);
                let near = |a: i32, b: i32| (a - b).abs() <= 2;
                assert!(if edge == "bottom" { near(b.left, 0) && near(b.right, 1920) && near(b.bottom, 1080) } else { near(b.top, if bar == "top" { high } else { 0 }) && near(b.bottom, if bar == "top" { 1080 } else { 1080 - high }) }, "{edge} {align} {bar} {scale}: {b:?}");
                for n in 0..d.list.len() {
                    let (a, cross) = (d.left() + d.x_of(n) + d.wide_of(n) / 2.0, d.label() + TOP + d.size() / 2.0);
                    let (x, y) = match edge { "bottom" => (a, cross), "left" => (d.deep() - cross, a), _ => (cross, a) };
                    assert_eq!(d.at(LPARAM((x * scale) as isize | ((y * scale) as isize) << 16)), Some(n), "{edge} {align} {n}");
                }
                drop(d);
                win::close(h);
            }
        }
    }
    /// However many apps: at the side the dock ends where the bar begins
    #[test]
    fn a_long_dock_leaves_the_bar_alone() {
        crate::monkey::apart("longside");
        let screen = Screen { all: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, scale: 1.0, ..crate::monkey::furnish(true, "dark") };
        config::change(|c| c.pins = Some((0..34).map(|n| format!("test.app{n}")).collect()));
        for bar in ["top", "bottom"] { for align in ["start", "middle"] { for edge in ["left", "right"] {
            for (k, v) in [("dock_edge", edge), ("bar_edge", bar), ("dock_align", align), ("dock_size", "64"), ("bar_height", "48")] { config::set_for_test(k, v); }
            let (h, v) = win::open(Dock { shown: Glide::at(1.0), out: true, ..fresh(screen) }, win::floating("AntiBloat.Test")).unwrap();
            let mut d = v.borrow_mut();
            d.me = h;
            d.refresh();
            let w = d.width();
            d.wide.jump(w);
            d.paint();
            let b = d.body();
            assert!(d.list.len() > 20 && if bar == "top" { b.top >= 48 } else { b.bottom <= 1080 - 48 }, "{bar} {align} {edge}: {b:?}");
            drop(d);
            win::close(h);
        } } }
    }
    #[test]
    fn at_the_sides() {
        crate::monkey::apart("sides");
        let screen = Screen { all: RECT { left: 100, top: 0, right: 1700, bottom: 1000 }, scale: 1.25, ..crate::monkey::furnish(true, "dark") };
        config::set_for_test("dock_count", "on");
        for (edge, float, align) in [("left", "0", "middle"), ("right", "0", "start"), ("left", "10", "start"), ("right", "10", "middle"), ("bottom", "10", "start")] {
            for (k, v) in [("dock_edge", edge), ("dock_float", float), ("dock_align", align), ("dock_bin", "on")] { config::set_for_test(k, v); }
            let (h, v) = win::open(Dock { shown: Glide::at(1.0), out: true, ..fresh(screen) }, win::floating("AntiBloat.Test")).unwrap();
            let mut d = v.borrow_mut();
            d.me = h;
            d.refresh();
            let w = d.width();
            d.wide.jump(w);
            (d.hover, d.near, d.x) = (Some(2), Glide::at(1.0), d.x_of(2) + d.cell() / 2.0);
            d.list[2].lift = Glide::at(1.0);
            d.paint();
            d.surface.save(&format!("dock-{edge}-{float}.bmp"));
            let (b, k) = (d.body(), 1.25);
            match edge { "left" => assert_eq!(b.left, 100), "right" => assert_eq!(b.right, 1700), _ => assert_eq!(b.bottom, 1000) }
            assert!(if edge == "bottom" { b.right - b.left } else { b.bottom - b.top } > 300 && b.top >= 0 && b.bottom <= 1000, "{edge} {b:?}");
            d.near.jump(0.0);
            let (left, cross) = ((d.long() - d.wide.now()) / 2.0, d.label() + TOP + d.size() / 2.0);
            for n in 0..d.list.len() {
                let a = left + d.x_of(n) + d.wide_of(n) / 2.0;
                let (x, y) = match edge { "bottom" => (a, cross), "left" => (d.deep() - cross, a), _ => (cross, a) };
                assert_eq!(d.at(LPARAM((x * k) as isize | ((y * k) as isize) << 16)), Some(n), "{edge} {n}");
                let p = d.above(n);
                assert!(match edge { "bottom" => p.y < b.top, "left" => p.x > b.right && (p.y - d.stands().y - (a * k) as i32).abs() < 3, _ => p.x < b.left }, "{edge} {n}: {p:?} {b:?}");
            }
            drop(d);
            win::close(h);
        }
    }
    #[test]
    fn many_apps_fit() {
        crate::monkey::apart("manyapps");
        for (edge, w, h, scale) in [("bottom", 1366, 768, 1.0f32), ("bottom", 1920, 1080, 1.5), ("left", 1920, 1080, 1.0), ("bottom", 3840, 2160, 1.0)] {
            let screen = Screen { all: RECT { left: 0, top: 0, right: w, bottom: h }, scale, ..crate::monkey::furnish(true, "dark") };
            for (k, v) in [("dock_edge", edge), ("dock_size", "64")] { config::set_for_test(k, v); }
            sh(|s| s.windows = (0..60).map(|n| open::Window { h: n + 1, title: format!("Window {n}"), app: format!("test.app{n}"), exe: String::new() }).collect());
            let mut d = fresh(screen);
            d.refresh();
            let long = if edge == "bottom" { w } else { h } as f32 / scale;
            assert!(d.list.len() >= 60 && (d.width() <= long || d.size() == 14.0), "{edge} {w}: {} of {long}", d.width());
            assert!(d.size() <= 64.0 && if w == 3840 { d.size() > 40.0 } else { d.size() < 30.0 }, "{}", d.size());
            sh(|s| s.windows.clear());
            d.refresh();
            assert!(d.size() >= 48.0, "large again with few of them: {}", d.size());
        }
    }
    #[test]
    fn numbers_from_titles() {
        for (t, n) in [("(3) Chat", Some(3)), ("(99+) Mail - Brave", Some(99)), ("(0) Chat", None), ("Report (3)", None), ("(draft) x", None), ("(12)", None), ("(12345) x", None), (" (7) x", Some(7)), ("", None)] { assert_eq!(waiting(t), n, "{t}"); }
    }
    #[test]
    fn gaps_and_the_bin() {
        crate::monkey::apart("gaps");
        let screen = crate::monkey::furnish(true, "dark");
        config::set_for_test("dock_bin", "on");
        config::change(|c| c.pins = Some(["test.app1", "gap:1", "test.app2", r"dir:C:\Users\Public"].map(String::from).to_vec()));
        sh(|s| s.windows = vec![open::Window { h: 1, title: "x".into(), app: "test.app5".into(), exe: String::new() }]);
        let mut d = fresh(screen);
        d.refresh();
        assert_eq!(d.list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["start", "test.app1", "gap:1", "test.app2", r"dir:C:\Users\Public", "test.app5", "own:bin"]);
        assert_eq!((d.list[4].name.as_str(), d.list[6].name.as_str()), ("Public", "Recycle Bin"));
        assert!(d.wide_of(2) < d.cell() / 2.0 && (d.width() - d.x_of(6) - d.cell() - d.pad()).abs() < 0.1);
        for x in 0..80 { d.x = x as f32 * d.width() / 79.0; d.near = Glide::at(1.0); let p = d.spread(); assert!(p.windows(2).all(|p| p[1].0 >= p[0].0 + p[0].1 - 0.1), "{p:?}"); }
        (d.shown, d.guest) = (Glide::at(1.0), true);
        assert_eq!(d.moved(5, 900.0).0, 5, "nothing goes behind the bin");
        let w = d.width();
        (d.hover, d.near) = (None, Glide::at(0.0));
        d.wide.jump(w);
        d.paint();
        d.surface.save("dock-more.bmp");
    }
    /// The clock and the names: no text over another, nothing off the screen, and neither the clock nor Start gets among the pins
    #[test]
    fn clock_and_names() {
        crate::monkey::apart("dockclock");
        let first = crate::monkey::furnish(true, "dark");
        for font in ["", "Cascadia Code", "AntiBloat Pixel"] { for (edge, size, names) in [("right", "24", "on"), ("left", "36", "on"), ("right", "48", "off"), ("bottom", "48", "on"), ("bottom", "20", "off")] { for k in [1.0f32, 1.5] {
            for (key, v) in [("font", font), ("dock_edge", edge), ("dock_size", size), ("dock_names", names), ("dock_clock", "on"), ("dock_bin", "on"), ("dock_hide", "never")] { config::set_for_test(key, v); }
            config::change(|c| c.pins = Some((0..5).map(|n| format!("test.app{n}")).collect()));
            sh(|s| s.windows = vec![open::Window { h: 1, title: "x".into(), app: "test.app8".into(), exe: String::new() }]);
            let mut d = fresh(Screen { scale: k, ..first });
            d.refresh();
            assert_eq!(d.list.iter().take(2).map(|e| e.id.as_str()).collect::<Vec<_>>(), ["start", "own:clock"]);
            let w = d.width();
            d.wide.jump(w);
            d.shown = Glide::at(1.0);
            let l = crate::monkey::smudges(|| d.paint());
            assert!(l.is_empty(), "{font} {edge} {size} {names} {k}: {l:?}");
            let (b, a) = (d.body(), d.screen.all);
            assert!(b.left >= a.left && b.right <= a.right && b.bottom <= a.bottom, "{edge}: {b:?}");
            assert_eq!(((if edge == "bottom" { b.bottom - b.top } else { b.right - b.left }) as f32 / k - high()).abs() < 1.5, true, "{edge} {names}");
            // An app dragged to the very front stays behind the two
            assert_eq!(d.moved(4, -5000.0).0, 2);
            d.surface.save(&format!("dockclock-{edge}-{size}-{names}.bmp"));
        } } }
    }
    #[test]
    fn apps_can_be_moved() {
        crate::monkey::apart("move");
        let screen = crate::monkey::furnish(true, "dark");
        config::set_for_test("dock_hide", "never"); // while it is away it is not brought up to date
        let app = |n: &str| apps::App { id: format!("test.{n}"), name: n.into(), target: String::new(), kind: 0 };
        sh(|s| { s.apps = std::rc::Rc::new(["A", "B", "c", "d", "e"].map(app).to_vec()); s.windows = ["c", "d", "e"].iter().enumerate().map(|(i, n)| open::Window { h: i as isize + 1, title: n.to_string(), app: format!("test.{n}"), exe: String::new() }).collect(); s.front = 0; });
        config::change(|c| c.pins = Some(vec!["test.A".into(), "test.B".into()]));
        let (h, v) = win::open(Dock { shown: Glide::at(1.0), out: true, ..fresh(screen) }, win::floating("AntiBloat.Test")).unwrap();
        { let mut d = v.borrow_mut(); d.me = h; d.message(REDRAW, WPARAM(0), LPARAM(0)); }
        let send = |m: u32, w: usize, x: f32| { v.borrow_mut().message(m, WPARAM(w), LPARAM((x * screen.scale) as isize | ((60.0 * screen.scale) as isize) << 16)); };
        let names = || v.borrow().list.iter().map(|e| if e.id == "start" { "|".to_string() } else { format!("{}{}", e.name, if e.pinned { "*" } else { "" }) }).collect::<Vec<_>>().join(" ");
        let spot = |n: usize| { let mut d = v.borrow_mut(); let w = d.width(); d.wide.jump(w); d.near.jump(0.0); d.paint(); (d.surface.w as f32 / d.screen.scale - d.wide.now()) / 2.0 + d.x_of(n) + d.cell() / 2.0 };
        let drag = |a: usize, b: usize| { let (x, y) = (spot(a), spot(b)); send(WM_LBUTTONDOWN, 1, x); for i in 1..=12 { send(WM_MOUSEMOVE, 1, x + (y - x) * i as f32 / 12.0); } send(REDRAW, 0, 0.0); send(WM_LBUTTONUP, 0, y); };
        assert_eq!(names(), "| A* B* c d e");
        drag(5, 3);
        assert_eq!(names(), "| A* B* e c d", "a running app to the front of the others");
        drag(3, 4);
        assert_eq!(names(), "| A* B* c e d");
        drag(1, 2);
        assert_eq!(names(), "| B* A* c e d", "pinned ones among themselves");
        assert_eq!(cfg().pins.as_deref(), Some(&["test.B".to_string(), "test.A".into()][..]));
        drag(1, 5);
        assert_eq!(names(), "| A* B* c e d", "a pinned one stays with the pinned");
        drag(4, 1);
        assert_eq!(names(), "| e* A* B* c d", "between the pinned ones it is pinned");
        drag(1, 0);
        assert_eq!(names(), "| e* A* B* c d", "Start keeps its place");
        let all = sh(|s| s.windows.clone());
        sh(|s| s.windows.retain(|w| w.app != "test.c")); send(REDRAW, 0, 0.0);
        assert_eq!(names(), "| e* A* B* d");
        sh(|s| s.windows = all); send(REDRAW, 0, 0.0);
        assert_eq!(names(), "| e* A* B* c d");
        win::close(h);
    }
}
