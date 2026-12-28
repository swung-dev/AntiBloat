//! Start menu: pinned apps, all apps, search.
use super::{FOUND, REDRAW, answers, bar, dock, forget_icons, icon, menu, search, sh};
use crate::{config::cfg, sys::{self, apps, kinds}, ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, sign, skin, theme, win::{self, DONE, Screen, View}}};
use windows::Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, WindowsProgramming::GetUserNameW}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const W: f32 = 700.0;
const H: f32 = 580.0;
const EDGE: f32 = 26.0;
const HEAD: f32 = 60.0;
const FOOT: f32 = 52.0;
const COLS: usize = 6;
const ICON: f32 = 34.0;

#[derive(Clone, PartialEq)]
pub(super) enum What { App(String), Setting(String), File(String), Do(&'static str, answers::Deed) }
#[derive(Clone)]
pub(super) struct Row { pub what: What, pub name: String, pub more: String }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Item(usize), Field, Gear, Lock, Power, Clear, /** Folder or tool beside the list */ Link(usize) }

mod forms;
use forms::Form;
struct Launcher { form: Form, me: HWND, screen: Screen, surface: Surface, shown: Glide, open: bool, query: Field, files_only: bool, rows: Vec<Row>, at: usize, hover: Option<Hit>, hots: Vec<(Rect, Hit)>, scroll: Glide, tall: f32, files: Vec<Row>, /** Linux template: apps and files side by side */ linux: bool, find: bool, /** Category titles */ heads: Vec<(String, f32)>, cells: Vec<Rect>, /** Number of rows in the left column */ split: usize, side: Glide, /** Total number of matches */ found: usize, /** Replacement for the files column */ aside: Option<&'static str>, clips: bool, /** Destructive command was confirmed once */ sure: bool, dirty: bool, opened: Option<std::time::Instant>, user: String }

pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    let mut style = win::floating("AntiBloat.Launcher");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Start";
    let mut b = [0u16; 257];
    let mut n = 257;
    let user = unsafe { GetUserNameW(Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n) }.map(|_| String::from_utf16_lossy(&b[..n as usize - 1])).unwrap_or_default();
    let user = if crate::DRY { "Robin".into() } else { user };
    let l = fresh(screen, user);
    let (h, v) = win::open(l, style)?;
    v.borrow_mut().me = h;
    Ok(h)
}
/// Opened, with the pinned apps
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut l = fresh(screen, "Robin".into());
    (l.open, l.shown) = (true, Glide::at(1.0));
    let (w, h) = l.measure();
    let more = room();
    l.surface.size(((w + more.0 + 2.0 * EDGE) * screen.scale) as i32, ((h + more.1 + 2.0 * EDGE) * screen.scale) as i32);
    l.look();
    let ids: Vec<String> = l.rows.iter().filter_map(|r| if let What::App(id) = &r.what { Some(super::dressed(super::picture(id))) } else { None }).collect();
    super::postcard::icons_now(&ids, l.pixels());
    l.paint();
    let at = l.stands();
    Some((l.surface, at))
}
fn fresh(screen: Screen, user: String) -> Launcher {
    Launcher { form: forms::form(), me: HWND::default(), screen, surface: Surface::default(), shown: Glide::at(0.0), open: false, query: Field::default(), files_only: false, rows: vec![], at: 0, hover: None, hots: vec![], scroll: Glide::at(0.0), tall: 0.0, files: vec![], linux: forms::paged(), find: false, heads: vec![], cells: vec![], split: 0, side: Glide::at(0.0), found: 0, aside: None, clips: false, sure: false, dirty: true, opened: None, user }
}
/// Around it, see `skin::room`. A menu that hangs from the bar has no title
fn room() -> (f32, f32) { let r = skin::room(); (r.0, if title().is_empty() { 0.0 } else { r.1 }) }
/// In the title, where a system has one
fn title() -> &'static str { match cfg().get("colors") { "next" => "Workspace", "irix" => "Toolchest", "macintosh" | "platinum" | "atari" | "amiga" | "plan9" | "beos" => "", "cde" | "aqua" => "Applications", "warp" => "Launch Pad", "temple" | "dos" | "tube" => " Menu ", "c64" => " Programs ", _ => "Start" } }
/// `files`: file search only
pub fn toggle(files: bool) { win::post(sh(|s| s.launcher), super::LAUNCHER, files as usize, 0); }

impl Launcher {
    fn begin(&mut self, how: usize) {
        let files = how == 1;
        (self.open, self.clips, self.aside, self.sure) = (true, how == 2, None, false);
        (self.linux, self.form) = (forms::paged(), forms::form());
        let front = unsafe { GetForegroundWindow() };
        if front != self.me { sh(|s| s.before = front.0 as isize); }
        self.opened = Some(std::time::Instant::now());
        self.files_only = files && !self.linux;
        self.find = files && self.linux;
        self.side.jump(0.0);
        self.query.clear();
        self.files.clear();
        self.scroll.jump(0.0);
        self.hover = None;
        self.screen = win::screen_at(win::pointer());
        let (w, h) = self.measure();
        let more = room();
        self.surface.size(((w + more.0 + 2.0 * EDGE) * self.screen.scale) as i32, ((h + more.1 + 2.0 * EDGE) * self.screen.scale) as i32);
        self.look();
        self.shown.slide(1.0, 420.0);
        self.paint();
        unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); }
        win::place(self.me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE);
        win::focus(self.me);
        super::tell_all(super::REDRAW); // the bar comes along, also over a film
        win::animate(self.me);
        Field::beat(self.me, true);
        super::read_apps(sh(|s| s.hub.0 as isize)); // something may have been installed
    }
    fn end(&mut self) {
        if !self.open { return; }
        self.open = false;
        self.query.up();
        Field::beat(self.me, false);
        search::cancel();
        self.shown.slide(0.0, 240.0);
        win::animate(self.me);
        win::post(sh(|s| s.dock), REDRAW, 0, 0);
    }
    fn measure(&self) -> (f32, f32) { if self.form != Form::Usual { let p = self.plan(); (p.w, p.h) } else if self.linux { (646.0, 478.0) } else { (W, H) } }
    /// Ranked apps, mixed with pages of Windows' settings
    fn hits(&self, q: &str) -> Vec<Row> {
        let list = sh(|s| s.apps.clone());
        let mut hits = found(&list, q);
        if cfg().on("find_settings") {
            hits.extend(search::SETTINGS.iter().map(|(n, u, more)| {
                let s = search::score(n, q).max(if more.split(' ').any(|w| q.len() > 2 && w.starts_with(q)) { 300 } else { 0 });
                (s.saturating_sub(40), Row { what: What::Setting(format!("ms-settings:{u}")), name: n.to_string(), more: "Windows settings".into() })
            }));
            hits.extend(search::tools(q).into_iter().map(|(s, name, path)| (s, Row { what: What::File(path), name: name.into(), more: "Windows tool".into() })));
        }
        hits.extend(answers::lines(&self.query, q));
        // Learned choice for this query
        if cfg().on("find_learn") && let Some(k) = cfg().picks.get(q) && let Some(h) = hits.iter_mut().find(|h| key(&h.1.what).as_deref() == Some(k)) { h.0 += 2000; }
        hits.retain(|h| h.0 > 0);
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        hits.truncate(if self.linux { 30 } else { 12 });
        hits.into_iter().map(|h| h.1).collect()
    }
    /// Recently started, then pins, then open windows
    fn suggested(&self) -> Vec<Row> {
        let (list, open) = sh(|s| (s.apps.clone(), s.windows.clone()));
        let c = cfg();
        let mut ids: Vec<String> = c.recent.clone();
        ids.extend(c.pins.iter().flatten().cloned());
        ids.extend(open.iter().map(|w| super::app_id(w, &list)));
        let mut l: Vec<Row> = vec![];
        for i in ids { if let Some(a) = list.iter().find(|a| a.id == i) && !l.iter().any(|r| r.what == What::App(i.clone())) { l.push(app(a)); } }
        l.truncate(9);
        l
    }
    fn look_linux(&mut self) {
        let q = self.query.trim().to_lowercase();
        self.heads.clear();
        self.cells.clear();
        if self.find || self.clips || !q.is_empty() {
            self.rows = if q.is_empty() || self.clips { self.suggested() } else { self.hits(&q) };
            self.split = self.rows.len();
            match self.other() { Some(l) => self.rows.extend(l), None => self.rows.extend(self.files.iter().cloned()) }
            let at = |i: usize, x: f32, w: f32| rect(x, 4.0 + i as f32 * 48.0, w, 46.0);
            self.cells = (0..self.rows.len()).map(|n| if n < self.split { at(n, 18.0, 236.0) } else { at(n - self.split, 271.0, 358.0) }).collect();
        } else {
            let c = cfg();
            self.shelves(c.start.as_ref().or(c.pins.as_ref()));
        }
        self.at = self.at.min(self.rows.len().saturating_sub(1));
        self.dirty = true;
    }
    /// Without a query: pins, then all apps by category
    fn shelves(&mut self, top: Option<&Vec<String>>) {
        let (list, c) = (sh(|s| s.apps.clone()), cfg());
        let pins: Vec<Row> = top.into_iter().flatten().filter_map(|p| list.iter().find(|a| a.id == *p)).map(app).collect();
        let all = c.on("start_all");
        let shown = list.iter().filter_map(|a| { let k = kinds::of(a); (all || k != kinds::HIDDEN).then_some((k.min(kinds::OTHER), a)) });
        let mut groups: Vec<(usize, String, Vec<Row>)> = vec![];
        for (k, a) in shown {
            let (at, name) = if c.get("start_sort") == "kind" { (k, kinds::KINDS[k].1.to_string()) } else { let l = a.name.chars().next().filter(|c| c.is_alphabetic()).map_or("#".to_string(), |c| c.to_uppercase().collect()); (l.chars().next().map_or(0, |c| c as usize), l) };
            match groups.iter_mut().find(|g| g.1 == name) { Some(g) => g.2.push(app(a)), None => groups.push((at, name, vec![app(a)])) }
        }
        groups.sort_by_key(|g| g.0);
        if self.form != Form::Usual { return self.arrange(std::iter::once(("Pinned".to_string(), pins)).chain(groups.into_iter().map(|g| (g.1, g.2))).collect()); }
        let (x, w, h, head, gap) = if self.linux { (32.0, 96.0, 88.0, 49.0, 0.0) } else { (18.0, (W - 36.0) / COLS as f32, 92.0, 34.0, 8.0) };
        let mut y = if self.linux { 34.0 } else { 0.0 };
        self.heads.clear();
        self.cells.clear();
        self.rows.clear();
        let first = (if self.linux { String::new() } else { "Pinned".into() }, pins);
        for (n, (name, rows)) in std::iter::once(first).chain(groups.into_iter().map(|g| (g.1, g.2))).enumerate() {
            if rows.is_empty() { continue; }
            if !name.is_empty() { self.heads.push((name, y)); y += head; }
            for i in 0..rows.len() { self.cells.push(rect(x + (i % COLS) as f32 * w, y + (i / COLS) as f32 * h, w, h - gap / 4.0)); }
            y += rows.len().div_ceil(COLS) as f32 * h + if self.linux && n == 0 { 9.0 } else { gap };
            self.rows.extend(rows);
        }
    }
    /// Arrow up and down across groups with partial rows
    fn beside(&self, down: bool) -> isize {
        if !self.grid() { return self.at as isize + if down { 1 } else { -1 }; }
        let Some(me) = self.cells.get(self.at) else { return 0 };
        let next = self.cells.iter().filter(|c| if down { c.y > me.y + 1.0 } else { c.y < me.y - 1.0 }).map(|c| c.y).fold(None, |a: Option<f32>, y| Some(a.map_or(y, |a| if down { a.min(y) } else { a.max(y) })));
        let Some(y) = next else { return self.at as isize };
        self.cells.iter().enumerate().filter(|c| c.1.y == y).min_by(|a, b| (a.1.x - me.x).abs().total_cmp(&(b.1.x - me.x).abs())).map_or(0, |c| c.0 as isize)
    }
    fn body(&self, n: usize) -> Rect {
        if self.form != Form::Usual { return self.plan().body; }
        if !self.linux { return rect(0.0, HEAD, W, H - HEAD - FOOT); }
        if self.grid() { rect(1.0, 62.0, 644.0, 415.0) } else if n < self.split { rect(16.0, 108.0, 240.0, 330.0) } else { rect(268.0, 108.0, 364.0, 330.0) }
    }
    fn roll(&self, n: usize) -> Glide { if self.linux && !self.grid() && n >= self.split { self.side } else { self.scroll } }
    fn long(&self, n: usize) -> f32 {
        if !self.linux { return self.tall; }
        let last = if self.grid() { self.cells.len() } else if n < self.split { self.split } else { self.cells.len() };
        let first = if self.grid() || n < self.split { 0 } else { self.split };
        if last > first { self.cells[last - 1].bottom() + if self.grid() { 16.0 } else { 6.0 } } else { 0.0 }
    }

    fn look(&mut self) {
        if self.linux { return self.look_linux(); }
        let q = self.query.trim().to_lowercase();
        if q.is_empty() && !self.files_only && !self.clips { self.shelves(cfg().pins.as_ref()); } else {
            let other = self.other();
            let hits = if self.files_only || other.is_some() { vec![] } else { self.hits(&q) };
            self.rows = hits.into_iter().chain(match other { Some(l) => l, None => self.files.clone() }).collect();
        }
        self.at = self.at.min(self.rows.len().saturating_sub(1));
        self.dirty = true;
    }
    fn other(&mut self) -> Option<Vec<Row>> { let a = answers::aside(&self.query, self.clips); self.aside = a.as_ref().map(|a| a.0); a.map(|a| a.1) }
    fn typed(&mut self) {
        self.sure = false;
        self.at = 0;
        self.scroll.jump(0.0);
        self.side.jump(0.0);
        self.files.clear();
        self.found = 0;
        if self.files_only || self.find || cfg().on("find_files") { search::files(self.me, self.query.trim()); }
        self.look();
        if self.linux && self.aside.is_some() && self.split < self.rows.len() { self.at = self.split; }
        self.paint();
    }
    fn edited(&mut self, d: Did) { match d { Did::Changed => self.typed(), Did::Moved => self.paint(), Did::No => {} } }
    fn grid(&self) -> bool { self.query.trim().is_empty() && !self.files_only && !self.find && !self.clips }
    fn place(&self, n: usize) -> Rect {
        if self.linux || self.grid() { return self.cells.get(n).copied().unwrap_or_default(); }
        if self.form != Form::Usual { return rect(2.0, 4.0 + n as f32 * 45.0, self.plan().body.w - 12.0, 44.0); }
        rect(12.0, 6.0 + n as f32 * 50.0, W - 24.0, 48.0)
    }
    fn pixels(&self) -> i32 { (if self.form != Form::Usual { self.plan().icon } else if self.linux { 32.0 } else { ICON } * self.screen.scale).round() as i32 }

    fn paint_linux(&mut self) {
        let (t, sc) = (theme(), self.screen.scale);
        let (w, h) = self.measure();
        let hover = self.hover;
        let mut hots = vec![];
        let grid = self.grid();
        let k = |v: f32| v * t.corner / 14.0;
        self.surface.at.set(Some(self.stands()));
        let more = room();
        self.surface.draw(sc, |c| c.moved(EDGE + more.0, EDGE + more.1, || {
            let all = rect(-more.0, -more.1, w + more.0, h + more.1);
            c.shadow(all, k(22.0), 18.0, t.shade(0.35));
            t.ground(c, all, k(22.0));
            c.lit(all, k(22.0), &t.light());
            skin::trim(c, &t, all, title(), 0.0, 0.0);
            let f = Font(Face::Mono, 14.0, 400);
            let r = rect(15.0, 15.0, w - 31.0, 40.0);
            c.round(r, k(12.0), t.fold);
            self.query.draw(c, &t, rect(33.0, 15.0, w - 100.0, 40.0), f, "Search", self.open);
            hots.push((rect(15.0, 15.0, w - 68.0, 40.0), Hit::Field));
            let b = rect(w - 52.0, 19.0, 32.0, 32.0);
            let id = if self.query.is_empty() { Hit::Power } else { Hit::Clear };
            if hover == Some(id) { c.round(b, k(9.0), t.over()); }
            c.glyph(if id == Hit::Power { sign::POWER } else { sign::CLOSE }, b, if id == Hit::Power { 16.0 } else { 9.0 } * t.give(hover == Some(id)), t.text);
            hots.push((b, id));
            let picture = |row: &Row, i: Rect| {
                let address = match &row.what { What::App(id) => Some(super::dressed(super::picture(id))), What::File(p) => Some(p.clone()), What::Setting(_) | What::Do(..) => None };
                if let What::Do(s, _) = &row.what { return c.glyph(s, i, 16.0, t.text); }
                match address.as_ref().and_then(|a| icon(a, self.pixels())) { Some(p) => c.image(&p, i, 0.0, 1.0), None if matches!(row.what, What::Setting(_)) => c.glyph(sign::GEAR, i, 17.0, t.text), None if address.is_some_and(|a| super::bare(&a, self.pixels())) => super::tile(c, i, &row.name), None => {} }
            };
            let bar = |b: Rect, long: f32, at: f32| if long > b.h { let hh = (b.h * b.h / long).max(28.0); c.round(rect(b.right() - 4.0, b.y + at / (long - b.h) * (b.h - hh), 2.5, hh), 1.2, t.faint); };
            if grid {
                let b = self.body(0);
                let scroll = self.scroll.now();
                c.clipped(b, || {
                    for (l, y) in &self.heads { let yy = b.y + y - scroll; if yy + 49.0 > b.y && yy < b.bottom() { c.text(l, rect(64.0, yy, 200.0, 49.0), text(14.0), t.text, Align::Left); } }
                    for (n, row) in self.rows.iter().enumerate() {
                        let p = self.place(n);
                        let r = Rect { y: p.y + b.y - scroll, ..p };
                        if r.bottom() < b.y || r.y > b.bottom() { continue; }
                        if hover == Some(Hit::Item(n)) || (self.at == n && n > 0 && hover.is_none()) { c.round(rect(r.x + 2.0, r.y, r.w - 4.0, r.h - 2.0), k(10.0), t.fold); }
                        picture(row, rect(r.x + 32.0, r.y + 12.0, 32.0, 32.0));
                        names(c, &row.name, rect(r.x + 4.0, r.y + 48.0, r.w - 8.0, 34.0), t.text);
                        let top = r.y.max(b.y);
                        hots.push((rect(r.x, top, r.w, r.bottom().min(b.bottom()) - top), Hit::Item(n)));
                    }
                });
                bar(Rect { h: b.h - 20.0, ..b }, self.long(0), scroll);
                return;
            }
            let (left, right) = (self.split, self.rows.len() - self.split);
            let typed = !self.query.trim().is_empty();
            c.fill(rect(263.0, 76.0, 1.0, 355.0), t.fold);
            let head = |s: &str, name: &str, count: String, x: f32, end: f32| {
                c.glyph(s, rect(x - 9.0, 78.0, 18.0, 20.0), 12.0, t.text);
                c.text(name, rect(x + 11.0, 78.0, 150.0, 20.0), medium(12.0), t.text, Align::Left);
                let cw = width(&count, medium(10.5)) + 16.0;
                c.round(rect(end - cw, 79.0, cw, 17.0), k(8.5), t.fold);
                c.text(&count, rect(end - cw, 79.0, cw, 17.0), medium(10.5), t.text, Align::Center);
            };
            head("\u{E71D}", if typed { "Apps" } else { "Suggested apps" }, left.to_string(), 41.0, 239.0);
            match self.aside { Some(n) => head(if n == "Clipboard" { "\u{E8C8}" } else if n == "Snippets" { "\u{E8A5}" } else { "\u{E76E}" }, n, right.to_string(), 295.0, 614.0), None => head("\u{E8B7}", "Files", format!("{right} / {}", self.found), 295.0, 614.0) }
            let empty = |r: Rect, s: &str, a: &str, b: &str| { c.round(r, k(8.0), t.card); c.edge(r, k(8.0), t.fold, 1.0); c.glyph(s, rect(r.x, r.y + 22.0, r.w, 26.0), 22.0, t.text); c.text(a, rect(r.x, r.y + 52.0, r.w, 20.0), medium(12.0), t.text, Align::Center); c.text(b, rect(r.x, r.y + 69.0, r.w, 18.0), text(11.0), t.text, Align::Center); };
            if left == 0 { empty(rect(21.0, 121.0, 229.0, 108.0), "\u{E71D}", "No matching applications", "Check files or refine your query"); }
            if right == 0 && self.aside.is_some() { empty(rect(276.0, 121.0, 350.0, 108.0), "\u{E76E}", "Nothing here", if self.aside == Some("Clipboard") { "What you copy from now on shows up here" } else { "Try another word" }); } else if right == 0 { let few = self.query.trim().chars().count() < 2; empty(rect(276.0, 121.0, 350.0, 108.0), "\u{E8B7}", if few { "Type to search files" } else { "No matching files" }, if few { "Files and folders will appear here" } else { "Try fewer or other words" }); }
            for (from, to) in [(0, left), (left, left + right)] {
                if to == from { continue; }
                let (b, scroll) = (self.body(from), self.roll(from).now());
                c.clipped(b, || for n in from..to {
                    let p = self.place(n);
                    let r = Rect { y: p.y + b.y - scroll, ..p };
                    if r.bottom() < b.y || r.y > b.bottom() { continue; }
                    if self.at == n { c.round(r, k(6.0), t.raised); c.edge(r, k(6.0), t.faint, 1.0); } else if hover == Some(Hit::Item(n)) { c.round(r, k(6.0), t.fold); }
                    let row = &self.rows[n];
                    picture(row, rect(r.x + 10.0, r.y + 10.0, 26.0, 26.0));
                    let more = if row.more.is_empty() { "App" } else { &row.more };
                    c.text(&row.name, rect(r.x + 45.0, r.y + 7.0, r.w - 56.0, 20.0), text(13.5), t.text, Align::Left);
                    c.text(more, rect(r.x + 45.0, r.y + 24.0, r.w - 56.0, 17.0), text(11.0), t.text.a(0.9), Align::Left);
                    let top = r.y.max(b.y);
                    hots.push((rect(r.x, top, r.w, r.bottom().min(b.bottom()) - top), Hit::Item(n)));
                });
                bar(b, self.long(from), scroll);
            }
            c.fill(rect(15.0, 442.0, w - 31.0, 1.0), t.fold);
            c.glyph("\u{E946}", rect(21.0, 446.0, 18.0, 20.0), 11.5, t.text);
            let who = if search::everything().is_some() { "Everything" } else { "Your folders" };
            c.text(&if typed { format!("{who} • Matches: {} (Apps: {left}, Files: {})", left + self.found, self.found) } else { "Suggested apps".into() }, rect(42.0, 446.0, 500.0, 20.0), text(11.0), t.text, Align::Left);
        }));
        self.hots = hots;
        self.dirty = false;
        self.put();
    }

    fn paint(&mut self) {
        if self.form != Form::Usual { return self.paint_form(); }
        if self.linux { return self.paint_linux(); }
        let (t, sc) = (theme(), self.screen.scale);
        let body = rect(0.0, HEAD, W, H - HEAD - FOOT);
        self.tall = self.rows.len().checked_sub(1).map_or(0.0, |n| self.place(n).bottom() + 10.0);
        let scroll = self.scroll.now();
        let mut hots = vec![];
        let hover = self.hover;
        self.surface.at.set(Some(self.stands()));
        let more = room();
        self.surface.draw(sc, |c| c.moved(EDGE + more.0, EDGE + more.1, || {
            let all = rect(-more.0, -more.1, W + more.0, H + more.1);
            c.shadow(all, t.corner, 22.0, t.shade(0.5));
            t.stand(c, all, t.corner, t.back, false);
            c.edge(all, t.corner, t.line, 1.0);
            skin::trim(c, &t, all, title(), HEAD, FOOT);
            // A field to type in, where a system had such boxes
            if t.frame != crate::ui::skin::Frame::Flat { c.round(rect(12.0, 10.0, W - 24.0, HEAD - 20.0), t.corner.min(8.0), t.card); }
            c.glyph(sign::SEARCH, rect(20.0, 0.0, 26.0, HEAD), 16.0, t.ash);
            let f = text(17.0);
            let x = 58.0;
            self.query.draw(c, &t, rect(x, 0.0, W - 120.0, HEAD), f, if self.files_only { "Find files" } else { "Search apps, settings and files" }, self.open);
            hots.push((rect(0.0, 0.0, W - 60.0, HEAD), Hit::Field));
            if !self.query.is_empty() { let r = rect(W - 48.0, HEAD / 2.0 - 15.0, 30.0, 30.0); if hover == Some(Hit::Clear) { c.round(r, 8.0, t.fold); } c.glyph(sign::CLOSE, r, 10.0, t.ash); hots.push((r, Hit::Clear)); }
            c.fill(rect(1.0, HEAD - 1.0, W - 2.0, 1.0), t.line);
            c.clipped(body, || {
                if self.rows.is_empty() { c.text(if self.query.trim().chars().count() < 2 { "Type at least two letters" } else { "Nothing found" }, rect(0.0, body.y, W, 120.0), text(14.0), t.ash, Align::Center); }
                if self.grid() {
                    for (l, y) in &self.heads { let yy = body.y + y - scroll; if yy + 34.0 > body.y && yy < body.bottom() { c.text(l, rect(30.0, yy + 10.0, 300.0, 22.0), medium(12.5), t.ash, Align::Left); } }
                }
                for (n, row) in self.rows.iter().enumerate() {
                    let p = self.place(n);
                    let r = Rect { y: p.y + body.y - scroll, ..p };
                    if r.bottom() < body.y { continue; }
                    if r.y > body.bottom() { break; }
                    let on = n == self.at && (!self.grid() || self.hover == Some(Hit::Item(n)) || self.at > 0);
                    if on || hover == Some(Hit::Item(n)) { c.round(r.inset(2.0), t.corner.min(10.0), t.fold); }
                    let i = if self.grid() { rect(r.x + (r.w - ICON) / 2.0, r.y + 14.0, ICON, ICON) } else { rect(r.x + 12.0, r.y + 9.0, 30.0, 30.0) };
                    let address = match &row.what { What::App(id) => Some(super::dressed(super::picture(id))), What::File(p) => Some(p.clone()), What::Setting(_) | What::Do(..) => None };
                if let What::Do(s, _) = &row.what { return c.glyph(s, i, 16.0, t.text); }
                    match address.as_ref().and_then(|a| icon(a, self.pixels())) { Some(p) => c.image(&p, i, 0.0, 1.0), None if matches!(row.what, What::Setting(_)) => c.glyph(sign::GEAR, i, 19.0, t.text), None if address.is_some_and(|a| super::bare(&a, self.pixels())) => super::tile(c, i, &row.name), None => {} }
                    if self.grid() { names(c, &row.name, rect(r.x + 4.0, r.y + 56.0, r.w - 8.0, 34.0), t.text); }
                    else {
                        c.text(&row.name, rect(r.x + 56.0, r.y + 6.0, r.w - 70.0, 20.0), medium(14.0), t.strong, Align::Left);
                        c.text(&row.more, rect(r.x + 56.0, r.y + 25.0, r.w - 70.0, 17.0), text(12.0), t.ash, Align::Left);
                    }
                    let top = r.y.max(body.y);
                    hots.push((rect(r.x, top, r.w, r.bottom().min(body.bottom()) - top), Hit::Item(n)));
                }
                if self.tall > body.h { let k = body.h / self.tall; let h = (body.h * k).max(30.0); let y = scroll / (self.tall - body.h) * (body.h - h - 8.0); c.round(rect(W - 7.0, body.y + 4.0 + y, 3.0, h), 1.5, t.faint); }
            });
            c.fill(rect(1.0, H - FOOT, W - 2.0, 1.0), t.line);
            let foot = skin::foot_ink(&t, t.text);
            c.text(&self.user, rect(26.0, H - FOOT, 300.0, FOOT), medium(13.0), foot, Align::Left);
            for (n, (s, h)) in [(sign::POWER, Hit::Power), (sign::LOCK, Hit::Lock), (sign::GEAR, Hit::Gear)].into_iter().enumerate() {
                let r = rect(W - 54.0 - n as f32 * 42.0, H - FOOT + 8.0, 36.0, 36.0);
                if hover == Some(h) { c.round(r, t.corner.min(10.0), t.fold); }
                c.glyph(s, r, 15.0, if hover == Some(h) { t.text } else { foot });
                hots.push((r, h));
            }
        }));
        self.hots = hots;
        self.dirty = false;
        self.put();
    }
    fn put(&self) {
        let (p, at) = (self.shown.now(), self.stands());
        self.surface.show(self.me, at.x, at.y + ((1.0 - p) * 30.0 * self.screen.scale) as i32, p);
    }
    fn stands(&self) -> POINT {
        let (s, sc) = (self.screen, self.screen.scale);
        if cfg().get("launcher_place") == "corner" {
            // Beside a dock that stays, above or below the bar
            let c = cfg();
            let (low, bar) = (c.get("bar_edge") == "bottom", if c.on("bar") { c.num("bar_height") } else { 0.0 });
            let dock = |edge: &str| if c.on("dock") && c.get("dock_edge") == edge && c.get("dock_hide") != "auto" { dock::high() + c.num("dock_float") } else { 0.0 };
            let y = if low { s.all.bottom - self.surface.h - ((bar - EDGE + 10.0) * sc) as i32 } else { s.all.top + ((bar - EDGE + 10.0) * sc) as i32 };
            return POINT { x: s.all.left + ((dock("left") - EDGE + 10.0) * sc) as i32, y };
        }
        let x = (s.all.left + s.all.right - self.surface.w) / 2;
        let y = if self.linux && cfg().get("launcher_place") != "dock" { (s.work.top + s.work.bottom - self.surface.h) / 2 } else if cfg().get("launcher_place") == "dock" { s.all.bottom - self.surface.h - (((if cfg().on("dock") { dock::high() + cfg().num("dock_float") } else { 0.0 }) + (if cfg().on("bar") && cfg().get("bar_edge") == "bottom" { cfg().num("bar_height") } else { 0.0 }) - EDGE + 12.0) * sc) as i32 } else { (s.all.top + s.all.bottom - self.surface.h) / 2 };
        POINT { x, y }
    }
    /// Pointer, from the upper left of the content
    fn spot(&self, l: LPARAM) -> (f32, f32) { let ((x, y), more) = (win::spot(l, self.screen.scale), room()); (x - EDGE - more.0, y - EDGE - more.1) }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = self.spot(l); self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    fn move_to(&mut self, n: isize) {
        if self.rows.is_empty() { return; }
        self.at = n.clamp(0, self.rows.len() as isize - 1) as usize;
        self.hover = None;
        let (r, h, s) = (self.place(self.at), self.body(self.at).h, self.roll(self.at).to);
        let above = if self.grid() { 49.0 } else { 6.0 };
        if r.y - above < s { self.scroll_to(self.at, r.y - above) } else if r.bottom() + 8.0 > s + h { self.scroll_to(self.at, r.bottom() + 8.0 - h) }
        self.paint();
    }
    fn scroll_to(&mut self, n: usize, y: f32) {
        let to = y.clamp(0.0, (self.long(n) - self.body(n).h).max(0.0));
        if self.linux && !self.grid() && n >= self.split { self.side.go(to, 180.0) } else { self.scroll.go(to, 180.0) }
        self.dirty = true;
        win::animate(self.me);
    }
    fn run(&mut self, n: usize, admin: bool) { if let Some(r) = self.rows.get(n).cloned() { self.start(r, admin); } }
    fn start(&mut self, r: Row, admin: bool) {
        let q = self.query.trim().to_lowercase();
        if let What::Do(_, d) = &r.what {
            // Needs a second Enter
            if answers::grave(d) && !std::mem::replace(&mut self.sure, true) { if let Some(x) = self.rows.get_mut(self.at) { x.more = "Press Enter again to do it".into(); } return self.paint(); }
            self.sure = false;
            let d = d.clone();
            if matches!(d, answers::Deed::Set(..)) { answers::run(d, self.me); self.look(); return self.paint(); }
            self.end();
            answers::run(d, self.me);
            return;
        }
        if cfg().on("find_learn") && !q.is_empty() && q.chars().count() <= 24 && let Some(k) = key(&r.what) { crate::config::change(|c| { if c.picks.len() > 400 { c.picks.pop_first(); } c.picks.insert(q, k); }); }
        self.end();
        if let What::App(id) = &r.what { let id = id.clone(); crate::config::change(|c| { c.recent.retain(|x| *x != id); c.recent.insert(0, id); c.recent.truncate(9); }); }
        match r.what {
            What::App(id) if admin && !id.starts_with("own:") => sys::start_as(&apps::address(&id), "", None, true),
            What::App(id) => super::launch(&id),
            What::Setting(u) | What::File(u) => sys::start(&u, ""),
            What::Do(..) => {}
        }
    }
    fn options(&mut self, n: usize) {
        use menu::item;
        let Some(r) = self.rows.get(n).cloned() else { return };
        let me = self.me.0 as isize;
        let gone = move || win::post(HWND(me as _), super::CLOSE, 0, 0);
        let mut l = vec![item(sign::OPEN, "Open", { let r = r.clone(); move || with(HWND(me as _), |l| l.start(r, false)) })];
        match &r.what {
            What::App(id) => {
                let own = super::offers(id, &[], self.screen.scale, gone);
                if !own.is_empty() { l.push(menu::line()); l.extend(own); l.push(menu::line()); }
                let on = dock::pinned(id);
                l.push(item(if on { sign::UNPIN } else { sign::PIN }, if on { "Unpin from dock" } else { "Pin to dock" }, { let id = id.clone(); move || dock::pin(&id, !on) }));
                if self.linux {
                    let on = cfg().start.iter().flatten().any(|p| p == id);
                    let (id, me) = (id.clone(), self.me.0 as isize);
                    l.push(item(if on { sign::UNPIN } else { sign::PIN }, if on { "Unpin from top" } else { "Pin to top" }, move || { crate::config::change(|c| { let p = c.start.get_or_insert_default(); p.retain(|x| *x != id); if !on { p.push(id); } }); win::post(HWND(me as _), REDRAW, 0, 0); }));
                }
                let (id2, me) = (id.clone(), self.me.0 as isize);
                l.push(item("\u{E8DE}", "Move to another group", move || move_menu(id2, HWND(me as _))));
                l.push(item(sign::SHIELD, "Run as administrator", { let r = r.clone(); move || with(HWND(me as _), |l| l.start(r, true)) }));
                l.push(item(sign::BIN, "Uninstall", move || { gone(); sys::ourselves("--settings apps"); }));
            }
            What::File(p) => l.push(item(sign::FOLDER, "Show in folder", { let p = p.clone(); move || { gone(); show_in_folder(&p); } })),
            What::Setting(_) => {}
            What::Do(_, d) => { l[0].text = "Do it".into(); l.extend(answers::options(d)); }
        }
        menu::show(l, win::pointer(), false);
    }
}

/// Two centred lines with an ellipsis
fn names(c: &Canvas, s: &str, r: Rect, color: Color) {
    let f = text(12.0);
    if width(s, f) <= r.w { return c.text(s, Rect { h: 16.0, ..r }, f, color, Align::Center); }
    let words: Vec<&str> = s.split(' ').collect();
    let n = (1..words.len()).rev().find(|n| width(&words[..*n].join(" "), f) <= r.w);
    match n { Some(n) => { c.text(&words[..n].join(" "), Rect { h: 16.0, ..r }, f, color, Align::Center); c.text(&words[n..].join(" "), rect(r.x, r.y + 16.0, r.w, 16.0), f, color, Align::Center); } None => c.text(s, Rect { h: 16.0, ..r }, f, color, Align::Center) }
}

/// Key for learned choices
fn key(w: &What) -> Option<String> { match w { What::App(s) | What::Setting(s) | What::File(s) => Some(s.clone()), What::Do(..) => None } }
fn app(a: &apps::App) -> Row { Row { what: What::App(a.id.clone()), name: a.name.clone(), more: "App".into() } }

fn with(h: HWND, f: impl FnOnce(&mut Launcher)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Launcher) }); } }
pub fn show_in_folder(p: &str) { if cfg().on("files_dock") { sys::ourselves(&format!("--files \"{p}\"")); } else { sys::start("explorer.exe", &format!("/select,\"{p}\"")); } }

fn move_menu(id: String, me: HWND) {
    let me = me.0 as isize;
    let put = move |id: String, k: Option<&'static str>| move || { crate::config::change(|c| match k { Some(k) => { c.kinds.insert(id, k.into()); } None => { c.kinds.remove(&id); } }); win::post(HWND(me as _), REDRAW, 0, 0); };
    let app = sh(|s| s.apps.iter().find(|a| a.id == id).cloned());
    let now = app.as_ref().map_or(kinds::OTHER, kinds::of);
    let mut l: Vec<menu::Item> = kinds::KINDS.iter().enumerate().map(|(n, k)| menu::item(if n == now { sign::CHECK } else { "" }, k.1, put(id.clone(), Some(k.0)))).collect();
    l.push(menu::line());
    l.push(menu::item(if now == kinds::HIDDEN { sign::CHECK } else { "" }, "Hide from Start", put(id.clone(), Some("hidden"))));
    if cfg().kinds.contains_key(&id) { l.push(menu::item(sign::RESTART, "Where AntiBloat puts it", put(id, None))); }
    menu::show(l, win::pointer(), false);
}

pub fn power_menu(at: POINT, up: bool) {
    use menu::item;
    if cfg().on("power_page") { return super::goodbye::open(); }
    menu::show(vec![
        item(sign::LOCK, "Lock", || super::power("lock")), item(sign::MOON, "Sleep", || super::power("sleep")), item(sign::LEAVE, "Sign out", || super::power("leave")),
        item(sign::RESTART, "Restart", || super::power("restart")), item(sign::POWER, "Shut down", || super::power("off")),
    ], at, up);
}

impl View for Launcher {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            super::LAUNCHER => if self.open { self.end() } else { self.begin(w.0) },
            super::CLOSE => self.end(),
            REDRAW if self.open => { self.look(); win::animate(self.me); }
            FOUND => { let f = *unsafe { Box::from_raw(w.0 as *mut search::Found) }; if f.query == self.query.trim() { self.found = f.files.len(); self.files = f.files.into_iter().map(file).collect(); self.look(); self.paint(); } }
            WM_COPYDATA => {
                let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
                if c.dwData != search::ANSWER { return None; }
                (self.files, self.found) = (search::answer(c).into_iter().map(file).collect(), search::total(c));
                self.look();
                win::animate(self.me);
                return Some(LRESULT(1));
            }
            WM_CHAR => { let d = self.query.char(w.0 as u32); self.edited(d); }
            EDIT => { let d = self.query.command(w.0, self.me); self.edited(d); }
            WM_TIMER if w.0 == BLINK => if self.open { self.paint(); },
            WM_IME_STARTCOMPOSITION => { let more = room(); self.query.compose(self.me, self.screen.scale, EDGE + more.0.max(more.1)); return None; }
            WM_KEYDOWN => {
                let (at, cols) = (self.at as isize, if self.grid() { COLS as isize } else { 1 });
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => if self.query.is_empty() || self.clips { self.end() } else { self.query.clear(); self.typed(); },
                    VK_DOWN => self.move_to(self.beside(true)), VK_UP => self.move_to(self.beside(false)), VK_TAB => self.move_to(at + if win::held(VK_SHIFT) { -1 } else { 1 }),
                    VK_RIGHT if self.grid() => self.move_to(at + 1), VK_LEFT if self.grid() => self.move_to(at - 1),
                    VK_RIGHT if self.linux && !self.grid() && self.query.at_end() && !win::held(VK_SHIFT) && self.at < self.split && self.rows.len() > self.split => self.move_to(self.split as isize), VK_LEFT if self.linux && !self.grid() && !win::held(VK_SHIFT) && self.at >= self.split && self.split > 0 => self.move_to(0),
                    // Without text the arrow keys move the selection
                    k if !(self.query.is_empty() && matches!(k, VK_LEFT | VK_RIGHT | VK_HOME | VK_END)) && { let d = self.query.key(k, self.me); self.edited(d); d != Did::No } => {}
                    VK_HOME => self.move_to(0), VK_END => self.move_to(isize::MAX / 2),
                    VK_NEXT => self.move_to(at + 4 * cols), VK_PRIOR => self.move_to(at - 4 * cols),
                    VK_RETURN => self.run(self.at, win::held(VK_CONTROL) && win::held(VK_SHIFT)),
                    _ => return None,
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if self.hit(l) == Some(Hit::Field) { self.query.down(self.spot(l).0, m == WM_LBUTTONDBLCLK); unsafe { SetCapture(self.me); } },
            WM_MOUSEMOVE if self.query.dragging() => { self.query.drag(self.spot(l).0); self.paint(); }
            WM_LBUTTONUP if self.query.dragging() => { self.query.up(); unsafe { let _ = ReleaseCapture(); } }
            WM_MOUSEMOVE => { let h = self.hit(l); if h != self.hover { self.hover = h; if let Some(Hit::Item(n)) = h { self.at = n; } self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_MOUSEWHEEL => { let x = (win::pointer().x - win::rect_of(self.me).left) as f32 / self.screen.scale - EDGE - room().0; let n = if self.linux && !self.grid() && x > 263.0 { self.split } else { 0 }; let to = self.roll(n).to - win::wheel(w) * 110.0; self.scroll_to(n, to); }
            WM_LBUTTONUP => match self.hit(l) {
                Some(Hit::Item(n)) => self.run(n, false),
                Some(Hit::Gear) => { self.end(); sys::ourselves("--settings"); }
                Some(Hit::Lock) => { self.end(); super::power("lock"); }
                Some(Hit::Power) => power_menu(win::pointer(), true),
                Some(Hit::Clear) => { self.query.clear(); self.typed(); }
                Some(Hit::Link(n)) => self.follow(n),
                Some(Hit::Field) | None => {}
            },
            WM_RBUTTONUP => match self.hit(l) { Some(Hit::Item(n)) => self.options(n), Some(Hit::Field) => self.query.menu(self.me, win::pointer()), None => bar::settings_menu(win::pointer(), false), _ => {} },
            // Closes on focus loss, except to its own menus
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !win::class_of(HWND(l.0 as _)).starts_with("AntiBloat.Menu") { self.end(); } return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { match self.hit(l) { Some(Hit::Field) => IDC_IBEAM, h => win::hand(h.is_some()) } }
    fn touched(&mut self) { if self.open { self.paint(); } }
    fn frame(&mut self) -> bool {
        if self.dirty || self.scroll.moving() || self.side.moving() { self.paint(); } else { self.put(); }
        if !self.open && !self.shown.moving() { win::hide(self.me); self.rows = vec![]; self.files = vec![]; self.surface.free(); forget_icons(self.pixels()); crate::trim(); return false; }
        self.shown.moving() || self.scroll.moving() || self.side.moving()
    }
}
/// Scores all apps. The target path only counts if no app matches by name.
fn found(list: &[apps::App], q: &str) -> Vec<(u32, Row)> {
    let itself = list.iter().any(|a| search::stem(&a.id) == q);
    list.iter().map(|a| (search::app(&a.name, &a.id, if itself { "" } else { &a.target }, q), app(a))).collect()
}
#[cfg(test)]
pub fn best_names(list: &[apps::App], q: &str) -> Vec<String> { let mut l = found(list, q); l.extend(search::tools(q).into_iter().map(|t| (t.0, Row { what: What::File(t.2), name: t.1.into(), more: String::new() }))); l.retain(|h| h.0 > 0); l.sort_by_key(|h| std::cmp::Reverse(h.0)); l.into_iter().take(4).map(|h| format!("{} {}", h.1.name, h.0)).collect() }
fn file((name, path, _): (String, String, bool)) -> Row { let more = std::path::Path::new(&path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(); Row { name, more, what: What::File(path) } }

/// For tests
#[cfg(test)]
pub fn first_item(h: HWND, open: impl FnOnce()) -> LPARAM_ { open(); let mut at = 0; with(h, |l| { l.paint(); let r = l.hots.iter().find(|x| matches!(x.1, Hit::Item(0))).expect("nothing there").0; at = ((r.x + r.w / 2.0 + EDGE) as isize) | ((r.y + r.h / 2.0 + EDGE) as isize) << 16; }); at }
#[cfg(test)]
type LPARAM_ = isize;

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: f32, y: f32) -> LPARAM { LPARAM(((x + EDGE) as isize) | ((y + EDGE) as isize) << 16) }
    #[test]
    fn no_text_over_another() {
        crate::monkey::apart("launchertexts");
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            let s = crate::monkey::furnish(linux, theme);
            let h = open(s).unwrap();
            win::post(h, super::super::LAUNCHER, 0, 0);
            crate::monkey::pump(400);
            let v = win::find(h).unwrap();
            for q in ["", "a", "very", "12 * 3", "set"] {
                let mut v = v.borrow_mut();
                let l = unsafe { &mut *(&mut *v as *mut dyn View as *mut Launcher) };
                l.query.put(q);
                l.look();
                l.shown.jump(1.0);
                let w = crate::monkey::smudges(|| l.paint());
                assert!(w.is_empty(), "{linux} \"{q}\": {w:?}");
                let c = crate::monkey::collisions(&l.hots, |a, b| matches!((a, b), (Hit::Field, Hit::Clear)));
                assert!(c.is_empty(), "{linux} \"{q}\": {c:?}");
            }
            win::close(h);
        }
    }
    /// Every arrangement on every size of screen: nothing over anything else, all of it on the screen, and the keyboard gets everywhere
    #[test]
    fn arrangements_fit() {
        crate::monkey::apart("startforms");
        for (look, frame, font) in [("menu", "raised", "Microsoft Sans Serif"), ("menu", "flat", "Cascadia Code"), ("columns", "luna", "Tahoma"), ("columns", "text", "AntiBloat Pixel"), ("columns", "flat", "Verdana"), ("tiles", "flat", ""), ("tiles", "ink", "AntiBloat Tall"), ("full", "gel", "Verdana"), ("full", "flat", "Cascadia Code")] {
            let first = crate::monkey::furnish(true, "dark");
            for (k, v) in [("start_look", look), ("frame", frame), ("font", font), ("launcher_place", "corner")] { crate::config::set_for_test(k, v); }
            for (w, h, k) in [(1024, 600, 1.0f32), (1280, 720, 1.25), (1366, 768, 1.5), (1920, 1080, 1.0), (3840, 2160, 2.0)] {
                let all = RECT { left: 0, top: 0, right: w, bottom: h };
                let mut l = fresh(Screen { all, work: all, scale: k, ..first }, "A user with a very long name".into());
                (l.open, l.shown) = (true, Glide::at(1.0));
                let (more, (pw, ph)) = (room(), l.measure());
                l.surface.size(((pw + more.0 + 2.0 * EDGE) * k) as i32, ((ph + more.1 + 2.0 * EDGE) * k) as i32);
                let at = l.stands();
                let name = format!("{look} {frame} {w}x{h}@{k}");
                assert!(at.x as f32 / k + EDGE >= 0.0 && at.y as f32 / k + EDGE >= 0.0 && (at.x + l.surface.w) as f32 / k - EDGE <= w as f32 / k + 0.5 && (at.y + l.surface.h) as f32 / k - EDGE <= h as f32 / k + 0.5, "{name} leaves the screen");
                for q in ["", "very", "a", "12 * 3", "zzzzzz"] {
                    l.query.put(q);
                    (l.at, l.hover) = (0, None);
                    l.look();
                    let t = crate::monkey::smudges(|| l.paint());
                    assert!(t.is_empty(), "{name} \"{q}\": {t:?}");
                    let c = crate::monkey::collisions(&l.hots, |a, b| matches!((a, b), (Hit::Field, Hit::Clear)));
                    assert!(c.is_empty(), "{name} \"{q}\": {c:?}");
                    assert!(l.hots.iter().all(|x| x.0.x >= 0.0 && x.0.right() <= pw + 0.5 && x.0.y >= -0.5 && x.0.bottom() <= ph + 0.5), "{name} \"{q}\"");
                    assert!([Hit::Power, Hit::Lock, Hit::Gear, Hit::Field].iter().all(|h| l.hots.iter().any(|x| x.1 == *h)), "{name}: a button is missing");
                }
                l.query.put("");
                l.look();
                // Down to the end, and what is chosen is in sight
                let (last, mut steps) = (l.rows.len() - 1, 0);
                while l.at < last && steps < 400 { let by = l.beside(true); l.move_to(if by == l.at as isize { by + 1 } else { by }); steps += 1; }
                assert!(l.at == last, "{name}: stuck at {} of {last}", l.at);
                l.scroll.jump(l.scroll.to);
                l.paint();
                assert!(l.hots.iter().any(|x| x.1 == Hit::Item(last) && x.0.h > 20.0), "{name}: the last one is not in sight");
                if look == "columns" { assert!(l.hots.iter().filter(|x| matches!(x.1, Hit::Link(_))).count() >= 4, "{name}"); }
            }
        }
    }
    #[test]
    fn marking_with_the_mouse() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        crate::config::set_for_test("design", "linux");
        let h = open(Screen { scale: 1.0, ..win::screens()[0] }).unwrap();
        let v = win::find(h).unwrap();
        let mut v = v.borrow_mut();
        let l = unsafe { &mut *(&mut *v as *mut dyn View as *mut Launcher) };
        l.screen.scale = 1.0;
        l.open = true;
        l.find = true;
        l.surface.size((646.0 + 2.0 * EDGE) as i32, (478.0 + 2.0 * EDGE) as i32);
        l.look();
        for c in "hello big world".encode_utf16() { l.message(WM_CHAR, WPARAM(c as usize), LPARAM(0)); }
        l.shown.jump(1.0);
        l.paint();
        let f = Font(Face::Mono, 14.0, 400);
        let x = |n: usize| 33.0 + width(&"hello big world"[..n], f);
        l.message(WM_LBUTTONDOWN, WPARAM(0), at(x(9), 35.0));
        l.message(WM_MOUSEMOVE, WPARAM(0), at(x(6), 35.0));
        l.message(WM_LBUTTONUP, WPARAM(0), at(x(6), 35.0));
        l.paint();
        l.surface.save("field.bmp");
        l.message(WM_CHAR, WPARAM('X' as usize), LPARAM(0));
        assert_eq!(&*l.query, "hello X world");
        l.message(WM_LBUTTONDOWN, WPARAM(0), at(x(1), 35.0));
        l.message(WM_LBUTTONDBLCLK, WPARAM(0), at(x(1), 35.0));
        l.message(WM_LBUTTONUP, WPARAM(0), at(x(1), 35.0));
        l.message(WM_CHAR, WPARAM('Y' as usize), LPARAM(0));
        assert_eq!(&*l.query, "Y X world");
        assert!(l.cursor(at(100.0, 35.0)) == IDC_IBEAM && l.cursor(at(2.0, 300.0)) == IDC_ARROW);
    }
}

#[cfg(test)]
mod answers_tests {
    use super::*;
    use crate::{config, monkey};
    fn open_with(s: Screen, how: usize, q: &str) -> HWND {
        let h = open(s).unwrap();
        unsafe { SendMessageW(h, super::super::LAUNCHER, Some(WPARAM(how)), Some(LPARAM(0))); for c in q.encode_utf16() { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
        h
    }
    fn view<T>(h: HWND, f: impl FnOnce(&mut Launcher) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Launcher) }) }
    /// In every template Start is on the screen, clear of the bar and of a dock that stays
    #[test]
    fn has_a_place_in_every_template() {
        monkey::apart("startplace");
        // One of each kind is enough, the place follows from the settings
        for linux in [true, false] { for scale in [1.0f32, 1.25] {
            let s = monkey::furnish(linux, "dark");
            let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
            let h = open(Screen { all, work: all, scale, ..s }).unwrap();
            view(h, |l| {
                l.begin(0);
                l.look();
                l.paint();
                for t in crate::templates::TEMPLATES.iter().filter(|t| t.linux == linux) {
                    config::set_for_test("design", t.id);
                    let (c, k) = (config::cfg(), |v: f32| (v * scale) as i32);
                    let (bar, low) = (k(c.num("bar_height")), c.get("bar_edge") == "bottom");
                    let work = if low { RECT { bottom: all.bottom - bar, ..all } } else { RECT { top: bar, ..all } };
                    l.screen.work = work;
                    let (at, e) = (l.stands(), k(EDGE));
                    let r = RECT { left: at.x + e, top: at.y + e, right: at.x + l.surface.w - e, bottom: at.y + l.surface.h - e };
                    assert!(r.left >= 0 && r.right <= all.right && r.top >= work.top && r.bottom <= work.bottom, "{} at {scale}: {r:?} in {work:?}", t.id);
                    if c.on("dock") && c.get("dock_edge") == "left" && c.get("dock_hide") != "auto" { assert!(r.left >= k(dock::high()), "{}: {r:?}", t.id); }
                    if c.get("launcher_place") == "corner" { assert!(r.left < k(60.0) && if low { work.bottom - r.bottom < k(24.0) } else { r.top - work.top < k(24.0) }, "{}: {r:?}", t.id); }
                }
            });
            win::close(h);
        } }
    }
    #[test]
    fn answers_are_there() {
        monkey::apart("answers");
        for linux in [true, false] {
            let s = monkey::furnish(linux, "dark");
            sh(|x| x.apps = std::rc::Rc::new(["Notes", "Notebook", "Paint"].iter().map(|n| apps::App { id: format!("test.{n}"), name: n.to_string(), target: String::new(), kind: 0 }).collect()));
            config::change(|c| { c.picks.clear(); c.wall_seed = 0; });
            let h = open_with(s, 0, "12*12");
            view(h, |l| assert_eq!((l.rows[0].name.as_str(), l.at), ("144", 0)));
            view(h, |l| l.run(0, false));
            assert_eq!(crate::ui::field::pasted(HWND::default()).as_deref(), Some("144"));
            win::close(h);
            let h = open_with(s, 0, "desktop dots");
            view(h, |l| { assert!(l.rows[0].name.ends_with(": on"), "{}", l.rows[0].name); l.run(0, false); assert!(l.open && l.rows[0].name.ends_with(": off")); l.run(0, false); assert!(cfg().on("bar_desks")); });
            win::close(h);
            let h = open_with(s, 0, "shut down");
            view(h, |l| { l.run(0, false); assert!(l.open && l.rows[0].more.contains("again")); l.run(0, false); assert!(!l.open); });
            win::close(h);
            let h = open_with(s, 0, "note");
            let first = view(h, |l| l.rows[0].name.clone());
            let n = view(h, |l| l.rows.iter().position(|r| matches!(&r.what, What::App(_)) && r.name != first).unwrap());
            let other = view(h, |l| { let o = l.rows[n].name.clone(); l.run(n, false); o });
            win::close(h);
            let h = open_with(s, 0, "note");
            view(h, |l| assert_eq!(l.rows[0].name, other));
            win::close(h);
            let h = open_with(s, 0, ":rocket");
            view(h, |l| { assert_eq!(l.aside, Some("Emoji and signs")); let r = &l.rows[l.at]; assert!(r.name.starts_with('\u{1F680}'), "{}", r.name); });
            win::close(h);
            let h = open_with(s, 2, "");
            view(h, |l| { assert!(l.rows.last().unwrap().name.contains("Remember")); });
            win::close(h);
            config::set_for_test("clips", "on");
            let h = open_with(s, 2, "");
            view(h, |l| assert_eq!(l.aside, Some("Clipboard")));
            win::close(h);
            config::set_for_test("clips", "off");
        }
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn answers_look() {
        monkey::apart("answerslook");
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            let s = monkey::furnish(linux, theme);
            let known = ["Discord", "Spotify", "Brave", "Notepad", "Paint", "Calculator", "Steam", "Terminal"];
            sh(|x| { x.apps = std::rc::Rc::new(apps::all().into_iter().filter(|a| known.contains(&a.name.as_str())).collect()); x.windows = vec![crate::sys::windows::Window { h: 5, title: "Notes for the trip - Notepad".into(), app: String::new(), exe: String::new() }]; });
            config::set_for_test("colors", if linux { "catppuccin" } else { "plain" });
            for (n, q) in [("sum", "15% of 80"), ("unit", "5 ft in cm"), ("theme", "nord"), ("emoji", ":heart"), ("timer", "pizza 12 min"), ("note", "note"), ("snip", "snip")] {
                let h = open_with(s, 0, q);
                view(h, |l| { l.shown.jump(1.0); l.paint(); l.surface.save(&format!("answer-{theme}-{n}.bmp")); });
                win::close(h);
            }
        }
    }
}
