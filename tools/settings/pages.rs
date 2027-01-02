//! Content of the settings pages.
use super::{Act, NAV, RAIL, AREAS, PAGES, Settings, State, areas, desktop, kit::Kit, options, there};
use crate::{
    config::{Kind, cfg},
    debloat::{catalog::{CATALOG, Entry, Level, Risk, Step, Way}, cleanup, facts, measure, special, startup::Place, steps::Was},
    sys::reg::{self, Root},
    ui::{Theme, draw::*, sign, theme},
};
use crate::ui::field::Field;
use std::cell::RefCell;

pub fn size(b: u64) -> String { let g = b as f64 / 1073741824.0; if g >= 0.95 { format!("{g:.1} GB") } else { format!("{:.0} MB", b as f64 / 1048576.0) } }
pub(super) fn many(n: usize, one: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {}", if let Some(s) = one.strip_suffix('y') { format!("{s}ies") } else if one.ends_with('s') { format!("{one}es") } else { format!("{one}s") }) } }
pub(super) const LOOKING: &str = "Looking at this PC";
/// A time of the journal or the log, "2026-12-27 15:23:13", as this PC writes dates
pub(super) fn when(stamp: &str) -> String {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime}};
    let n: Vec<u16> = stamp.split(['-', ' ', ':']).filter_map(|p| p.parse().ok()).collect();
    let [y, m, d, h, min, ..] = n[..] else { return stamp.into() };
    let (local, mut utc, mut f) = (SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wHour: h, wMinute: min, ..Default::default() }, SYSTEMTIME::default(), FILETIME::default());
    if unsafe { TzSpecificLocalTimeToSystemTime(None, &local, &mut utc).and_then(|()| SystemTimeToFileTime(&utc, &mut f)) }.is_err() { return stamp.into(); }
    crate::files::list::time_text((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64)
}
/// Name, edition and build of this Windows
pub(super) fn windows() -> String {
    let id = reg::string(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "EditionID").unwrap_or_default();
    let edition = match id.as_str() { "Core" | "CoreSingleLanguage" | "CoreCountrySpecific" => "Home", "Professional" => "Pro", "ProfessionalWorkstation" => "Pro for Workstations", "EnterpriseS" => "Enterprise LTSC", x => x };
    format!("Windows {} {edition} {}, build {}", if facts::build() >= 22000 { 11 } else { 10 }, measure::edition(), facts::exact_build()).replace("  ", " ")
}
fn level_name(l: Level) -> &'static str { match l { Level::Light => "Light", Level::Recommended => "Recommended", Level::Strong => "Strong", Level::Max => "Maximum", Level::Minimal => "Bare", Level::Hand => "Only if you choose it" } }
const LEVELS: [(Level, &str); 5] = [(Level::Light, "The safe start: ads, suggestions and telemetry. Nothing you use stops working."), (Level::Recommended, "Also AI, widgets and preinstalled apps that few people open."), (Level::Strong, "Also background services and features that some people use."), (Level::Max, "Also apps and comforts you may miss. Nothing breaks. Read the list."), (Level::Minimal, "As little Windows as possible: also Edge, built-in apps, printing, shared folders and indexing go. Some of it can't be undone. Protection and updates stay on.")];

/// Font of paths and values, and the room one line of them needs
const CODE: Font = Font(Face::Mono, 11.0, 400);
/// What an entry does in detail, in lines that are never cut: where it is, and what it becomes. `was`: the value from before for each step, empty if it is not known. `true`: only the place
pub(super) fn detail(e: &Entry, steps: &[&Step], was: impl Fn(&Step) -> String) -> Vec<(String, bool)> {
    let mut l = vec![(format!("{}. {}. For Windows {}. {}", risk(e), if e.level == Level::Hand { level_name(e.level).to_string() } else { format!("Level {}", level_name(e.level)) }, e.system(), match e.way() { Way::Exact => "Undo restores it exactly", Way::Store => "Undo brings the app back from Windows or the Microsoft Store", Way::Lost => "Undo cannot bring all of it back" }), false)];
    for s in steps {
        let (all, was) = (words(s), was(s));
        let tail = if was.is_empty() { String::new() } else { format!(", {was}") };
        // The place in the registry has a line of its own, it is long
        match all.split_once("  ") { Some((path, what)) if matches!(s, Step::Reg { .. }) => l.extend([(path.to_string(), true), (format!("{what}{tail}"), false)]), _ => l.push((format!("{all}{tail}"), false)) }
    }
    l
}
pub(super) fn risk(e: &Entry) -> &'static str { match e.risk() { Risk::Low => "Low risk", Risk::Medium => "Medium risk", Risk::High => "High risk" } }
pub(super) fn risk_ink(e: &Entry, t: &Theme) -> Color { match e.risk() { Risk::Low => t.ash, Risk::Medium => t.warn, Risk::High => t.bad } }
/// Height of these lines
pub(super) fn tall(l: &[(String, bool)], w: f32) -> f32 { l.iter().enumerate().map(|(n, (s, place))| height(s, if n == 0 { text(12.0) } else { CODE }, w) + if *place { 1.0 } else { 7.0 }).sum() }
/// Describes a step with its registry path or name
pub(super) fn words(s: &Step) -> String {
    match s {
        Step::Reg { user, path, name, to } => {
            let v = to.as_ref().map_or("removed".to_string(), |r| r.as_dword().map(|d| d.to_string()).or_else(|| r.as_text().map(|t| if t.is_empty() { "empty".into() } else { t })).unwrap_or_else(|| "bytes".into()));
            format!("{}\\{path}  {} = {v}", if *user { "HKCU" } else { "HKLM" }, if name.is_empty() { "(Default)" } else { name })
        }
        Step::Service { name, start } => format!("Service {name}: {}", if *start == 4 { "off" } else { "only when needed" }),
        Step::Task(p) => format!("Task {}: off", p.trim_start_matches("\\Microsoft\\Windows\\")),
        Step::App(n) => format!("App {n}: removed"),
        Step::Gone(p) => format!("HKLM\\{p}: removed"),
        Step::Special(n) => special::words(n),
    }
}
/// The value from before, in the past: it was changed since
pub(super) fn before(w: &Was) -> String {
    match w {
        Was::Reg { value: None, .. } => "was not set".into(),
        Was::Reg { value: Some(v), .. } => format!("was {}", v.as_dword().map(|d| d.to_string()).or_else(|| v.as_text()).unwrap_or_else(|| "bytes".into())),
        Was::Service { start, .. } => format!("was {}", match start { 2 => "automatic", 3 => "manual", 4 => "off", _ => "at start" }),
        Was::Task { on } | Was::Special { on } => if *on { "was on" } else { "was off" }.into(),
        Was::App { .. } => "was installed".into(),
        Was::Values { .. } | Was::Files { .. } | Was::Rights { .. } | Was::Key { .. } | Was::Allowed { .. } => String::new(),
    }
}

impl Settings {
    pub fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let tall = RefCell::new(0.0f32);
        let hots = RefCell::new(vec![]);
        let nav = self.nav_wide();
        let body = std::cell::Cell::new(Rect::default());
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            c.fill(rect(0.0, 0.0, self.w, self.h), t.back.a(1.0 / t.back.1.max(0.01)));
            let k = Kit { c, t, hots: RefCell::new(vec![]), s: self, view: std::cell::Cell::new(rect(0.0, 0.0, self.w, self.h)), ringed: std::cell::Cell::new(false) };
            if self.page == "hello" && self.work.is_none() { body.set(rect(0.0, 0.0, self.w, self.h - 68.0)); *tall.borrow_mut() = self.hello(&k); hots.replace(k.hots.take()); return; }
            self.nav(&k);
            let pending = matches!(self.page, "debloat" | "optimize" | "browsers") && self.seek.trim().is_empty() && !self.review && self.work.is_none() && !(self.to_make().is_empty() && self.to_undo().is_empty());
            let chosen = self.page == "get" && self.seek.trim().is_empty() && self.work.is_none() && !self.wish.is_empty() && self.getting.as_ref().is_none_or(|g| g.done.len() >= g.list.len());
            let foot = if pending || chosen { 64.0 } else { 0.0 };
            let view = rect(nav, 0.0, self.w - nav, self.h - foot);
            k.view.set(view);
            body.set(view);
            let side = if self.narrow() { 22.0 } else { 36.0 };
            let w = (view.w - 2.0 * side).min(880.0);
            let x = nav + ((view.w - w) / 2.0).clamp(side, 60.0);
            let mut end = 0.0;
            let come = self.come.now();
            let seeks = !self.seek.trim().is_empty() || self.narrow() && self.typing == "seek";
            let bare = self.work.is_some() || self.review || seeks;
            let tabs = if bare { 0.0 } else { self.tabs(&k, x, 28.0 - self.scroll.now(), w, view) };
            c.fade.set(come);
            c.clipped(view, || c.moved(0.0, self.side_of * 46.0 * (1.0 - come), || {
                let y = 30.0 + tabs - self.scroll.now();
                end = if self.work.is_some() { self.working(&k, x, y, w) } else if self.review { self.reviewing(&k, x, y, w) } else if seeks { self.sought(&k, x, y, w) } else {
                    match self.page { p if super::pc::PAGES.contains(&p) => self.pc_paint(&k, x, y, w), "home" => self.home(&k, x, y, w), "debloat" => self.debloat(&k, x, y, w), "optimize" => self.optimize(&k, x, y, w), "idle" => self.background(&k, x, y, w), "cursor" => self.cursor(&k, x, y, w), "browsers" => self.browsers(&k, x, y, w), "apps" => self.apps(&k, x, y, w), "startup" => self.starts(&k, x, y, w), "clean" => self.cleaning(&k, x, y, w), "history" => self.history(&k, x, y, w), "link" => self.links(&k, x, y, w), "vpn" => self.vpn(&k, x, y, w), "wall" => self.walls(&k, x, y, w), "new" => self.news(&k, x, y, w), "get" => self.get_apps(&k, x, y, w), "trust" => self.trust(&k, x, y, w), "tools" => self.tools(&k, x, y, w), "desktop" => self.desk(&k, x, y, w), "scenes" => self.scenes(&k, x, y, w), "templates" => self.templates_page(&k, x, y, w), "rights" => self.rights_page(&k, x, y, w), p => self.choices(&k, x, y, w, p) }
                } + self.scroll.now() + 36.0;
            }));
            c.fade.set(1.0);
            let most = end + foot;
            if most > self.h + 1.0 { let part = view.h / end; let h = (view.h * part).max(36.0); let y = self.scroll.now() / (most - self.h) * (view.h - h - 8.0); c.round(rect(self.w - 8.0, 4.0 + y, 4.0, h), 2.0, t.faint); }
            if chosen {
                k.view.set(rect(nav, self.h - foot, self.w - nav, foot));
                c.fill(rect(nav, self.h - foot, self.w - nav, 1.0), t.line);
                let names: Vec<&str> = self.wish.iter().map(|n| super::more::apps()[*n].name).collect();
                let bw = width("Install", medium(13.0)) + 30.0 + width("Clear", medium(13.0)) + 38.0;
                c.text(&many(names.len(), "program"), rect(x, self.h - 58.0, w - bw, 26.0), medium(14.0), t.strong, Align::Left);
                c.text(&names.join(", "), rect(x, self.h - 34.0, w - bw - 10.0, 20.0), text(12.0), t.ash, Align::Left);
                let b = k.button("Install", x + w, self.h - 48.0, true, Act::GetGo);
                k.button("Clear", b - 8.0, self.h - 48.0, false, Act::Set(usize::MAX));
            }
            if pending {
                k.view.set(rect(nav, self.h - foot, self.w - nav, foot));
                c.fill(rect(nav, self.h - foot, self.w - nav, 1.0), t.line);
                let (a, b) = (self.to_make().len(), self.to_undo().len());
                let s = match (a, b) { _ if self.page != "debloat" => many(a + b, "change"), (a, 0) => format!("{} ticked", many(a, "change")), (0, b) => format!("{} to undo", many(b, "change")), (a, b) => format!("{} ticked, {b} to undo", many(a, "change")) };
                let left = k.button("See what will change", x + w, self.h - foot + 16.0, true, Act::Review);
                c.text(&s, rect(x, self.h - foot, left - x - 10.0, foot), medium(14.0), t.strong, Align::Left);
            }
            self.name_beside(&k);
            *tall.borrow_mut() = most;
            hots.replace(k.hots.take());
        });
        self.tall = tall.into_inner();
        self.body = body.get();
        self.hots = hots.into_inner();
        self.show();
    }

    fn nav(&self, k: &Kit) {
        let (c, t, wide, narrow) = (k.c, k.t, self.nav_wide(), self.narrow());
        c.fill(rect(wide - 1.0, 0.0, 1.0, self.h), t.line);
        c.moved(0.0, 0.0, || crate::shell::start_mark(c, rect(if narrow { 15.0 } else { 20.0 }, 17.0, 27.0, 27.0), t.strong));
        if narrow { k.small(sign::SEARCH, 14.0, 60.0, self.typing == "seek", Act::Type("seek")); } else {
            c.text("Hyper-Suite", rect(55.0, 14.0, 150.0, 32.0), bold(16.0), t.strong, Align::Left);
            k.field(rect(12.0, 60.0, NAV - 25.0, 30.0), "seek", &self.seek, "Find a setting");
        }
        let step = self.side_step();
        let (top, end) = (100.0, self.h - if narrow { 8.0 } else { 40.0 });
        self.side_most.set((step * areas().count() as f32 + 8.0 - (end - top)).max(0.0));
        let off = self.side.now().min(self.side_most.get());
        k.view.set(rect(0.0, top, wide, end - top));
        let mut tip = None;
        c.clipped(rect(0.0, top, wide - 1.0, end - top), || for (n, (name, sign, pages, first)) in areas().enumerate() {
            let y = top + 4.0 - off + n as f32 * step;
            let r = rect(10.0, y, wide - 21.0, step - 3.0);
            // Back to the first tab, or stay
            let on = pages.contains(&self.page) && self.seek.trim().is_empty();
            let a = Act::Page(first);
            if on { c.round(r, t.corner.min(9.0), t.fold); } else if k.over(&a) { c.round(r, t.corner.min(9.0), t.card); }
            let color = if on { t.strong } else { t.ash };
            let sx = if narrow { r.x + 4.0 } else { r.x + 6.0 };
            if sign.is_empty() { let b = rect(sx + 6.5, y + (step - 15.0) / 2.0, 15.0, 12.0); c.edge(b, 2.5, color, 1.2); c.round(rect(b.x + 3.0, b.y + 7.2, 9.0, 2.0), 1.0, color); } else { c.glyph(sign, rect(sx, y, 28.0, step - 3.0), 14.5, color); }
            if narrow { if k.over(&a) || self.focus.as_ref().is_some_and(|f| f.0 == a && !f.1) { tip = Some((name, y)); } } else { c.text(name, rect(r.x + 41.0, y, 140.0, step - 4.0), if on { medium(13.5) } else { text(13.5) }, if on { t.strong } else { t.text }, Align::Left); }
            if pages.contains(&"new") && self.fresh_news() { c.round(rect(r.right() - if narrow { 8.0 } else { 18.0 }, r.y + if narrow { 2.0 } else { r.h / 2.0 - 3.5 }, 7.0, 7.0), 3.5, t.ring); }
            k.hot(r, a);
        });
        k.view.set(rect(0.0, 0.0, self.w, self.h));
        if off > 0.0 { c.glyph(sign::UP, rect(wide - if narrow { 39.0 } else { 28.0 }, 89.0, 20.0, 11.0), 8.0, t.ash); }
        if off < self.side_most.get() - 1.0 { c.glyph(sign::DOWN, rect(wide - if narrow { 39.0 } else { 28.0 }, end - if narrow { 4.0 } else { 0.0 }, 20.0, 12.0), 8.0, t.ash); }
        if !narrow { c.text(concat!("Version ", env!("CARGO_PKG_VERSION")), rect(22.0, self.h - 34.0, 160.0, 20.0), text(11.5), t.ash, Align::Left); }
        self.tip.set(tip);
    }
    /// Names beside the icons, in a window that has no room for them all the time
    fn name_beside(&self, k: &Kit) {
        let Some((name, y)) = self.tip.take() else { return };
        let r = rect(RAIL + 4.0, y, width(name, medium(12.5)) + 22.0, 30.0);
        k.c.round(r, k.t.corner.min(8.0), k.t.raised);
        k.c.text(name, r, medium(12.5), k.t.strong, Align::Center);
    }
    /// Somebody who has just begun has not missed anything
    fn fresh_news(&self) -> bool { let c = cfg(); !c.seen_news.is_empty() && c.seen_news != env!("CARGO_PKG_VERSION") }
    /// The pages of an area side by side. Returns the height they take.
    fn tabs(&self, k: &Kit, x: f32, y: f32, w: f32, view: Rect) -> f32 {
        let l: Vec<&(&str, &str, &str)> = AREAS.iter().find(|a| a.2.contains(&self.page)).map_or(vec![], |a| a.2.iter().filter(|p| there(p)).filter_map(|p| PAGES.iter().find(|x| x.0 == *p)).collect());
        if l.len() < 2 { return 0.0; }
        let names: Vec<String> = l.iter().map(|p| if p.0 == "new" && self.fresh_news() { format!("{} \u{2022}", p.1) } else { p.1.to_string() }).collect();
        let p: Vec<(&str, bool, Act)> = l.iter().zip(&names).map(|(p, s)| (s.as_str(), p.0 == self.page, Act::Page(p.0))).collect();
        k.c.clipped(view, || k.picks(x + Kit::picks_wide(&p).min(w), y, w, &p));
        50.0
    }
    /// One line that opens and closes what is below it. `right`: a word about it
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold(&self, k: &Kit, id: &str, title: &str, about: &str, right: (&str, Color), x: f32, y: f32, w: f32) -> f32 { self.fold_at(k, id, title, about, right, 18.0, x, y, w) }
    /// `inset`: where the text begins, for a box to tick before it
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold_at(&self, k: &Kit, id: &str, title: &str, about: &str, right: (&str, Color), inset: f32, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, a) = (k.c, k.t, Act::Unfold(id.into()));
        let rw = width(right.0, text(12.5)) + 4.0;
        let room = w - rw - 60.0 - inset;
        let ha = if about.is_empty() { 0.0 } else { height(about, text(12.0), room) };
        let h = if about.is_empty() { 44.0 } else { 42.0 + ha.max(16.0) };
        if !k.seen(y, h) { return h + 6.0; }
        let r = rect(x, y, w, h);
        c.round(r, t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
        if about.is_empty() { c.text(title, rect(x + inset, y, room, h), medium(13.5), t.text, Align::Left); } else {
            c.text(title, rect(x + inset, y + 9.0, room, 21.0), medium(14.0), t.strong, Align::Left);
            c.lines(about, rect(x + inset, y + 31.0, room, ha + 2.0), text(12.0), t.ash);
        }
        c.text(right.0, rect(x + w - 48.0 - rw, y, rw, h), text(12.5), right.1, Align::Right);
        c.glyph(if self.open.contains(id) { sign::UP } else { sign::DOWN }, rect(x + w - 40.0, y, 24.0, h), 10.0, t.ash);
        k.hot(r, a);
        h + 6.0
    }
    /// What the search in the sidebar finds: pages, settings to change right here, and entries of the debloater
    fn sought(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let q = self.seek.trim().to_lowercase();
        if self.narrow() { k.field(rect(x, y, w, 34.0), "seek", &self.seek, "Find a setting"); y += 52.0; if q.is_empty() { return y; } } else { y = self.head(k, x, y, w, "Settings", ""); }
        let fits = |s: &str| { let s = s.to_lowercase(); q.split_whitespace().all(|w| s.contains(w)) };
        let mut found = 0;
        for p in PAGES.iter().filter(|p| !p.0.is_empty() && there(p.0) && fits(p.1)) {
            y += self.door(k, p.1, AREAS.iter().find(|a| a.2.contains(&p.0)).map_or("", |a| a.0), Act::Page(p.0), x, y, w);
            found += 1;
        }
        let n = CATALOG.entries.iter().filter(|e| self.state(&e.id) != State::NotHere && fits(&format!("{} {}", e.title, e.about))).count();
        if n > 0 { y += self.door(k, &format!("{} to Windows", many(n, "change")), "With what they do and what you lose", Act::ToDebloat, x, y, w); found += 1; }
        for p in PAGES.iter().filter(|p| !p.0.is_empty() && there(p.0)) {
            let l: Vec<_> = options(p.0).filter(|o| self.shown_here(o) && fits(&format!("{} {} {}", o.title, o.about, p.1)) && !fits(p.1)).collect();
            if l.is_empty() { continue; }
            k.say(p.1, x, y + 8.0, w, bold(14.5), k.t.strong);
            y += 38.0;
            found += l.len();
            for o in l { y = self.option(k, x, y, w, o); }
        }
        if found == 0 { k.say("Nothing has that name. Try another word.", x, y, w, text(13.5), k.t.ash); y += 30.0; }
        y
    }
    /// A line that leads to a page
    pub(super) fn door(&self, k: &Kit, title: &str, about: &str, a: Act, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, r) = (k.c, k.t, rect(x, y, w, 58.0));
        if k.seen(y, 58.0) {
            c.round(r, t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
            c.text(title, rect(x + 18.0, y + 9.0, w - 70.0, 21.0), medium(14.0), t.strong, Align::Left);
            c.text(about, rect(x + 18.0, y + 31.0, w - 70.0, 18.0), text(12.0), t.ash, Align::Left);
            c.glyph(sign::RIGHT, rect(x + w - 40.0, y, 24.0, 58.0), 10.0, t.ash);
            k.hot(r, a);
        }
        64.0
    }
    /// A switch with a title and as many words as it needs
    pub(super) fn row(&self, k: &Kit, x: f32, y: f32, w: f32, title: &str, about: &str, on: bool, a: Act) -> f32 {
        let (c, t, ha) = (k.c, k.t, height(about, text(12.5), w - 110.0));
        let h = 48.0 + ha;
        k.card(rect(x, y, w, h));
        c.text(title, rect(x + 18.0, y + 11.0, w - 110.0, 21.0), medium(14.0), t.strong, Align::Left);
        c.lines(about, rect(x + 18.0, y + 34.0, w - 110.0, ha + 2.0), text(12.5), t.ash);
        k.switch(x + w - 58.0, y + h / 2.0 - 11.0, on, true, a);
        y + h + 6.0
    }
    pub(super) fn head(&self, k: &Kit, x: f32, y: f32, w: f32, title: &str, about: &str) -> f32 {
        // The tab above says it already
        let named = AREAS.iter().any(|a| a.2.contains(&self.page) && a.2.iter().filter(|p| there(p)).count() > 1) && PAGES.iter().any(|p| p.0 == self.page && p.1 == title) && self.seek.trim().is_empty() && !self.review && self.work.is_none();
        if named { return if about.is_empty() { y + 8.0 } else { y + 2.0 + k.c.lines(about, rect(x, y, w.min(640.0), 60.0), text(13.5), k.t.ash) + 18.0 }; }
        k.say(title, x, y, w, bold(25.0), k.t.strong);
        if about.is_empty() { return y + 56.0; }
        y + 44.0 + k.c.lines(about, rect(x, y + 42.0, w.min(640.0), 60.0), text(13.5), k.t.ash) + 18.0
    }

    /// One safe path: a level, the list of what will change, the start. Everything else is quieter and below.
    fn home(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Remove the bloat from Windows", "Hyper-Suite turns off ads and tracking, and removes apps that nobody asked for. It notes each old value first, so you can undo what you do not like.");
        if let Some(Ok(Some(n))) = &self.fresh { y = self.notice(k, x, y, w, &format!("Hyper-Suite {} is there. You have {}.", n.version, env!("CARGO_PKG_VERSION")), ("Open its page", Act::Release)); }
        let back = self.returned;
        if back > 0 { y = self.notice(k, x, y, w, &format!("{} came back, or could not be done completely.", many(back, "change")), ("Do it again", Act::Again)); }
        let wait = self.waiting(&self.started);
        if !wait.is_empty() { y = self.restart(k, x, y, w, &wait); }
        y = self.repair(k, x, y, w);

        // Nobody is led to a stronger level than Recommended, and those with a real price stand on the page Debloat
        const HERE: usize = 3;
        let level = self.level.unwrap_or(if self.ready && self.left(Level::Light) == 0 { Level::Recommended } else { Level::Light });
        let about = LEVELS.iter().find(|l| l.0 == level).map_or("", |l| l.1);
        let left = self.rest(level);
        let apps = left.iter().filter(|e| self.takes_app(e)).count();
        let help = self.idle_helpers(level);
        let say = if !self.ready { LOOKING.to_string() } else if left.is_empty() && help > 0 { format!("{} of other programs that nobody needs here", super::idle::so_many(help)) } else if left.is_empty() { "All of this is done on this PC".into() } else { format!("{} for this PC{}", many(left.len(), "change"), if apps > 0 { format!(", {} of them {} apps", apps, if apps == 1 { "removes" } else { "remove" }) } else { String::new() }) };
        let ha = height(about, text(13.0), w - 40.0);
        k.card(rect(x, y, w, 144.0 + ha));
        let l: Vec<(&str, bool, Act)> = LEVELS.iter().take(HERE).map(|(l, _)| (level_name(*l), *l == level, Act::Show(*l))).collect();
        k.picks(x + 18.0 + Kit::picks_wide(&l).min(w - 36.0), y + 16.0, w - 36.0, &l);
        c.lines(about, rect(x + 20.0, y + 60.0, w - 40.0, ha + 4.0), text(13.0), t.text);
        c.text(&say, rect(x + 20.0, y + 64.0 + ha, w - 40.0, 22.0), medium(13.5), if self.ready && left.is_empty() && help == 0 { t.good } else { t.strong }, Align::Left);
        let by = y + 96.0 + ha;
        let mut right = x + w - 18.0;
        if !left.is_empty() || help > 0 { right = k.button("See what will change", right, by, true, Act::Plan(level)) - 8.0; }
        k.button("Choose one by one", right, by, false, Act::Level(level));
        y += 144.0 + ha + 10.0;
        y += c.lines("Nothing happens until you have seen the list, and you can leave out any line of it. Then Windows makes a restore point and asks for your permission.", rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.ash) + 22.0;

        if let Some(last) = self.records.last() {
            let ids: std::collections::BTreeSet<&str> = self.records.iter().map(|r| r.entry.as_str()).collect();
            y += self.door(k, &format!("{} in effect", many(ids.len(), "change")), &format!("Last: {}. See them, or undo one, a run or all", when(&last.run)), Act::Page("history"), x, y, w) + 16.0;
        }
        k.say("This PC", x, y, w, bold(16.0), t.strong);
        k.say(&windows(), x, y + 24.0, w, text(12.5), t.ash);
        if !self.records.is_empty() { k.button(self.note.as_deref().unwrap_or("Copy as a picture"), x + w, y + 6.0, false, Act::Proof); }
        y += 54.0;
        let (n, f) = (self.now, self.first);
        let g = 10.0;
        let per = if w < 640.0 { 3 } else { 5 };
        let cw = (w - (per - 1) as f32 * g) / per as f32;
        // What it was before is only of interest after a change
        let l = [("Processes", n.processes.to_string(), f.processes.to_string(), n.processes < f.processes), ("Services", n.services.to_string(), f.services.to_string(), n.services < f.services), ("Memory in use", size(n.memory), size(f.memory), n.memory + (200 << 20) < f.memory), ("At startup", n.startup.to_string(), f.startup.to_string(), n.startup < f.startup), ("Free on C:", size(n.free), size(f.free), n.free > f.free + (200 << 20))];
        let then = !self.records.is_empty() && l.iter().any(|x| x.1 != x.2);
        let high = if then { 92.0 } else { 72.0 };
        for (i, (label, now, was, less)) in l.into_iter().enumerate() {
            let r = rect(x + (i % per) as f32 * (cw + g), y + (i / per) as f32 * (high + g), cw, high);
            k.card(r);
            c.text(label, rect(r.x + 14.0, r.y + 12.0, cw - 20.0, 18.0), text(12.0), t.ash, Align::Left);
            c.text(if self.ready { &now } else { "\u{2026}" }, rect(r.x + 14.0, r.y + 31.0, cw - 20.0, 30.0), bold(21.0), t.strong, Align::Left);
            if then && now != was { c.text(&format!("was {was}"), rect(r.x + 14.0, r.y + 64.0, cw - 20.0, 18.0), text(11.5), if less { t.good } else { t.ash }, Align::Left); }
        }
        y += 5usize.div_ceil(per) as f32 * (high + g) + 2.0;
        if self.ready && measure::uptime() < 5 { k.say("Windows has just started, so these numbers are still high.", x + 2.0, y, w, text(12.0), t.ash); y += 24.0; }
        y += 18.0;
        k.say("Also here", x, y, w, bold(16.0), t.strong);
        y += 34.0;
        let l = [("Optimise", "For games, everyday use or a weak PC", "optimize"), ("Clean up", "Temporary files, caches and old logs", "clean"), ("Tools", "Files, Notepad, terminal, Task Manager and more", "tools"), ("Desktop", if desktop() { "Bar, dock and Start are on" } else { "A bar, a dock and a Start in place of the taskbar. Off" }, "desktop")];
        let two = w > 560.0;
        let dw = if two { (w - 8.0) / 2.0 } else { w };
        for (i, (name, about, page)) in l.into_iter().enumerate() {
            let (col, row) = if two { (i % 2, i / 2) } else { (0, i) };
            self.door(k, name, about, Act::Page(page), x + col as f32 * (dw + 8.0), y + row as f32 * 66.0, dw);
        }
        y + if two { 132.0 } else { 264.0 }
    }
    /// What waits for a restart, and the button for it
    fn restart(&self, k: &Kit, x: f32, y: f32, w: f32, wait: &[&Entry]) -> f32 {
        let s = format!("{} for a restart: {}", if wait.len() == 1 { "1 change waits".into() } else { format!("{} changes wait", wait.len()) }, wait.iter().map(|e| e.title.as_str()).collect::<Vec<_>>().join(", "));
        self.notice(k, x, y, w, &s, ("Restart the PC", Act::Ask(Box::new(Act::Pc))))
    }

    fn debloat(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Debloat", "Tick what should change, or choose a level. Nothing happens before you press Start on the next page. Levels leave alone what is locked, apps you have opened in the last half year, and apps that may hold something saved nowhere else.");
        let all = |l: Level| CATALOG.entries.iter().all(|e| !self.may(e) || self.kept(e).is_some() || self.taken(e) || e.level == Level::Hand || e.guarded() || self.pick.contains(e.id.as_str()) == (e.level <= l));
        let level = LEVELS.into_iter().map(|l| l.0).find(|l| self.left(Level::Minimal) > 0 && all(*l));
        let picks = LEVELS.map(|(l, _)| (if l == Level::Minimal { "!Bare" } else { level_name(l) }, level == Some(l), Act::Level(l)));
        let pw = Kit::picks_wide(&picks);
        // In a narrow window the search has its own line
        let beside = pw + 170.0 < w;
        k.picks(x + if beside { w } else { pw.min(w) }, y, w, &picks);
        k.field(if beside { rect(x, y, (w - pw - 12.0).min(260.0), 32.0) } else { rect(x, y + 42.0, w, 32.0) }, "find", &self.find, "Find a change");
        y += if beside { 50.0 } else { 92.0 };
        if !self.ready { k.say(LOOKING, x, y, w, text(13.5), t.ash); return y + 40.0; }
        if let Some(l) = self.level.filter(|l| self.rest(*l).is_empty()) { k.say(&format!("Nothing left to do in the level {}", level_name(l)), x + 2.0, y - 4.0, w, medium(13.0), t.good); y += 26.0; }
        if level == Some(Level::Minimal) { y += c.lines("Read the red lines below. Changes that turn off protection or updates stand at the end, and no level ticks them. Recommended: leave them alone.", rect(x + 2.0, y - 4.0, w - 4.0, 60.0), text(13.0), t.text) + 12.0; }
        let wait = self.waiting(&self.started);
        if !wait.is_empty() { y = self.restart(k, x, y, w, &wait); }
        if self.still_on() { y = self.notice(k, x, y, w, "Microsoft Defender is still on and its processes keep running. Tamper Protection locks it, and only you can turn that off. Recommended: leave it on.", ("Windows Security", Act::Tamper)); }
        y = self.repair(k, x, y, w);
        let q = self.find.to_lowercase();
        for (n, g) in CATALOG.groups.iter().enumerate() {
            let l: Vec<&Entry> = CATALOG.entries.iter().filter(|e| e.group == n && (q.is_empty() || format!("{} {} {} {} {}", e.title, e.about, e.loss, e.danger, g.title).to_lowercase().contains(&q))).collect();
            // Entries that don't apply are collapsed
            let l: Vec<&Entry> = l.into_iter().filter(|e| !q.is_empty() || self.state(&e.id) != State::NotHere).filter(|e| !CATALOG.goes_along(&e.id)).collect();
            if l.is_empty() { continue; }
            let (done, todo): (Vec<&Entry>, Vec<&Entry>) = l.into_iter().partition(|e| q.is_empty() && e.one.is_empty() && self.state(&e.id) == State::Already);
            let chunks: Vec<&[&Entry]> = todo.chunk_by(|a, b| a.against(b)).collect();
            if q.is_empty() {
                // Closed: one line for each group, with what matters about it
                let id = format!("group:{}", g.id);
                let chosen = todo.iter().filter(|e| self.pick.contains(e.id.as_str()) && matches!(self.state(&e.id), State::Open | State::Part)).count();
                let free = chunks.iter().filter(|l| l.len() == 1 && matches!(self.state(&l[0].id), State::Open | State::Part)).count();
                let say = if chosen > 0 { (format!("{chosen} ticked"), t.strong) } else if free > 0 { (format!("{free} left"), t.ash) } else { ("Done".to_string(), t.good) };
                y += self.fold(k, &id, &g.title, &g.about, (&say.0, say.1), x, y, w);
                if !self.open.contains(&id) { continue; }
            } else { k.say(&g.title, x, y + 10.0, w, bold(15.0), t.strong); y += 40.0; }
            for l in chunks { y += if l.len() > 1 { self.several(k, l, x, y, w) } else { self.entry(k, l[0], x, y, w) } + 6.0; }
            if !done.is_empty() {
                let id = format!("done:{}", g.id);
                y += self.fold(k, &id, &format!("{} already set", many(done.len(), "change")), "", ("", t.ash), x, y, w);
                if self.open.contains(&id) { for e in done { y += self.entry(k, e, x, y, w) + 6.0; } }
            }
            y += 12.0;
        }
        if q.is_empty() { self.hand_on(k, x, y + 14.0, w) } else { y }
    }
    /// A line above the entries with something to press
    pub(super) fn notice(&self, k: &Kit, x: f32, y: f32, w: f32, s: &str, (name, act): (&str, Act)) -> f32 {
        let h = height(s, text(13.0), w - 190.0).clamp(18.0, 108.0);
        k.c.glyph(sign::WARNING, rect(x, y + 6.0, 16.0, 18.0), 12.0, k.t.warn);
        k.c.lines(s, rect(x + 22.0, y + 6.0, w - 190.0, h), text(13.0), k.t.text);
        k.button(name, x + w, y, false, act);
        y + h.max(26.0) + 14.0
    }
    /// Red warning text
    pub(super) fn red(&self, k: &Kit, s: &str, x: f32, y: f32, w: f32) { self.alert(k, s, x, y, w, k.t.bad); }
    pub(super) fn alert(&self, k: &Kit, s: &str, x: f32, y: f32, w: f32, ink: Color) { k.c.glyph(sign::WARNING, rect(x - 2.0, y, 16.0, 17.0), 11.5, ink); k.c.lines(s, rect(x + 20.0, y, w - 20.0, 100.0), medium(12.5), ink); }
    pub(super) fn entry(&self, k: &Kit, e: &'static Entry, x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let (state, kept) = (self.state(&e.id), self.kept(e));
        let (tx, tw) = (x + 52.0, w - 214.0);
        let open = self.open.contains(&e.id);
        // Short until it is chosen or opened. What one loses is said before anything happens, here and once more in the review.
        let full = open || !self.find.is_empty() || self.pick.contains(e.id.as_str()) || self.blocked(e);
        if !full { return self.brief(k, e, x, y, w); }
        let note = match (kept, state) { (Some(r), State::Open | State::Part) if self.blocked(e) => format!("{r}."), (Some(r), State::Open | State::Part) => format!("{r}. Levels leave this alone."), _ if !e.loss.is_empty() => format!("You lose: {}", e.loss), _ => String::new() };
        let gone = e.way() == Way::Lost;
        let note_h = |s: &str| if gone { height(s, medium(12.5), tw - 20.0) } else { height(s, text(12.5), tw) };
        let (ha, hb) = (height(&e.about, text(12.5), tw), if note.is_empty() { 0.0 } else { note_h(&note) + 2.0 });
        let hr = if e.danger.is_empty() { 0.0 } else { height(&e.danger, medium(12.5), tw - 20.0) + 3.0 };
        let hb = hb + hr;
        let all = if open { let l: Vec<&Step> = e.steps.iter().collect(); detail(e, &l, |s| self.records.iter().find(|r| r.entry == e.id && r.step == *s).map(|r| before(&r.was)).unwrap_or_default()) } else { vec![] };
        let h = 38.0 + ha + hb + if open { 16.0 + tall(&all, w - 70.0) + e.ends.len() as f32 * 19.0 } else { 0.0 } + 10.0;
        if !k.seen(y, h) { return h; }
        c.round(rect(x, y, w, h), t.corner.min(12.0), t.card);
        k.hot(rect(x, y, w, h), Act::Unfold(e.id.clone()));
        c.text(&e.title, rect(tx, y + 10.0, tw, 22.0), medium(14.0), if state == State::NotHere { t.ash } else { t.strong }, Align::Left);
        c.lines(&e.about, rect(tx, y + 34.0, tw, ha + 4.0), text(12.5), t.ash);
        // What cannot come back stands in red, like everything that needs care
        if !note.is_empty() { if gone { self.red(k, &note, tx, y + 36.0 + ha, tw); } else { c.lines(&note, rect(tx, y + 36.0 + ha, tw, hb), text(12.5), t.warn.mix(t.ash, 0.25)); } }
        if hr > 0.0 { self.red(k, &e.danger, tx, y + 36.0 + ha + hb - hr, tw); }
        self.mark(k, e, x, y + 11.0, w, true);
        if open {
            self.details(k, e, &all, tx, y + 44.0 + ha + hb, w - 70.0, true);
        }
        h
    }
    /// The lines of `detail`, below a line across. `ends`: also the programs that are closed
    pub(super) fn details(&self, k: &Kit, e: &Entry, l: &[(String, bool)], x: f32, y: f32, w: f32, ends: bool) {
        let (c, t) = (k.c, k.t);
        c.fill(rect(x, y, w, 1.0), t.line);
        let mut y = y + 7.0;
        for (n, (s, place)) in l.iter().enumerate() { let f = if n == 0 { text(12.0) } else { CODE }; let h = height(s, f, w); c.lines(s, rect(x, y, w, h + 2.0), f, if *place || n == 0 { t.ash } else { t.text }); y += h + if *place { 1.0 } else { 7.0 }; }
        if ends { for s in &e.ends { c.text(&format!("Closes {s}"), rect(x, y, w, 18.0), CODE, t.text, Align::Left); y += 19.0; } }
    }
    /// The box to tick at the left, and at the right how it stands with it and the lock. Returns where the words at the right begin.
    fn mark(&self, k: &Kit, e: &'static Entry, x: f32, y: f32, w: f32, near: bool) -> f32 {
        let (c, t, state, lock) = (k.c, k.t, self.state(&e.id), self.locked(e));
        let gone = e.way() == Way::Lost;
        let (label, color) = match state {
            State::Ours => ("Done", t.good), State::Open | State::Part if self.blocked(e) => ("", t.ash), State::Part => ("Partly", t.warn), State::Already => ("Already set", t.ash), State::NotHere => ("Not on this PC", t.ash),
            State::Open if lock => ("Locked", t.ash), State::Open if e.guarded() => ("Not recommended", t.bad), State::Open if gone => ("Can't be undone", t.bad), State::Open => (risk(e), risk_ink(e, &t)),
        };
        let mut right = x + w - 18.0;
        if self.blocked(e) && !matches!(state, State::NotHere | State::Already) { return k.button("Windows Security", x + w - 14.0, y - 3.0, false, Act::Tamper) - 12.0; }
        if state == State::Already { c.glyph(sign::CHECK, rect(x + 18.0, y, 20.0, 20.0), 12.0, t.ash); } else if state != State::NotHere {
            k.tick_if(x + 18.0, y, self.pick.contains(e.id.as_str()), !lock, Act::Pick(e.id.clone()));
            // The lock only shows up when the pointer is there
            let (r, l) = (rect(x + w - 44.0, y - 5.0, 30.0, 30.0), Act::Lock(e.id.clone()));
            if lock || near || k.over(&l) { c.glyph(if lock { sign::LOCK } else { sign::UNLOCK }, r, 13.5, if lock || k.over(&l) { t.strong } else { t.ash }); }
            k.hot(r, l);
            right = r.x - 6.0;
        }
        let lw = if label.is_empty() { 0.0 } else { width(label, text(12.0)) + 4.0 };
        c.text(label, rect(right - lw, y, lw, 20.0), text(12.0), color, Align::Right);
        right - lw - 12.0
    }

    /// One nobody has touched: the box, what it is, and a red word if it needs care
    fn brief(&self, k: &Kit, e: &'static Entry, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, h) = (k.c, k.t, 58.0);
        if !k.seen(y, h) { return h; }
        let a = Act::Unfold(e.id.clone());
        let near = [&a, &Act::Pick(e.id.clone()), &Act::Lock(e.id.clone())].iter().any(|a| k.over(a));
        c.round(rect(x, y, w, h), t.corner.min(12.0), if near { t.fold } else { t.card });
        k.hot(rect(x, y, w, h), a);
        let room = self.mark(k, e, x, y + 19.0, w, false) - x - 52.0;
        c.text(&e.title, rect(x + 52.0, y + 9.0, room, 21.0), medium(14.0), if self.state(&e.id) == State::NotHere { t.ash } else { t.strong }, Align::Left);
        c.text(&e.about, rect(x + 52.0, y + 31.0, room, 18.0), text(12.0), t.ash, Align::Left);
        h
    }

    /// Mutually exclusive entries in one card
    fn several(&self, k: &Kit, l: &[&'static Entry], x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let on = l.iter().find(|e| self.pick.contains(e.id.as_str())).or_else(|| l.iter().find(|e| self.state(&e.id) == State::Already));
        let labels: Vec<(&str, bool, Act)> = l.iter().map(|e| (e.choice().1, on.is_some_and(|o| o.id == e.id), Act::Pick(e.id.clone()))).collect();
        let pw = Kit::picks_wide(&labels);
        let below = pw > w * 0.6;
        let tw = if below { w - 36.0 } else { w - pw - 48.0 };
        let note = on.filter(|e| !e.loss.is_empty()).map(|e| format!("You lose: {}", e.loss)).unwrap_or_default();
        let danger = on.map(|e| e.danger.as_str()).unwrap_or_default();
        let hr = if danger.is_empty() { 0.0 } else { height(danger, medium(12.5), tw - 20.0) + 3.0 };
        let (ha, hb) = (height(&l[0].about, text(12.5), tw), hr + if note.is_empty() { 0.0 } else { height(&note, text(12.5), tw) + 2.0 });
        let id = format!("one:{}", l[0].one);
        let open = self.open.contains(&id);
        let all: Vec<String> = if open { l.iter().flat_map(|e| e.steps.iter().map(|s| format!("{}: {}", e.choice().1, words(s)))).collect() } else { vec![] };
        let h = 48.0 + ha + hb + if below { 40.0 } else { 0.0 } + if open { 16.0 + all.iter().map(|s| height(s, CODE, w - 36.0) + 5.0).sum::<f32>() } else { 0.0 };
        if !k.seen(y, h) { return h; }
        c.round(rect(x, y, w, h), t.corner.min(12.0), t.card);
        k.hot(rect(x, y, w, h), Act::Unfold(id));
        c.text(l[0].choice().0, rect(x + 18.0, y + 10.0, tw, 22.0), medium(14.0), t.strong, Align::Left);
        c.lines(&l[0].about, rect(x + 18.0, y + 34.0, tw, 80.0), text(12.5), t.ash);
        if !note.is_empty() { c.lines(&note, rect(x + 18.0, y + 36.0 + ha, tw, 80.0), text(12.5), t.warn.mix(t.ash, 0.25)); }
        if hr > 0.0 { self.red(k, danger, x + 18.0, y + 36.0 + ha + hb - hr, tw); }
        k.picks(if below { x + 18.0 + pw.min(tw) } else { x + w - 14.0 }, if below { y + 42.0 + ha + hb } else { y + (48.0 + ha + hb - 32.0) / 2.0 }, if below { tw } else { pw }, &labels);
        if open {
            let mut yy = y + 44.0 + ha + hb + if below { 40.0 } else { 0.0 };
            c.fill(rect(x + 18.0, yy, w - 36.0, 1.0), t.line);
            yy += 6.0;
            for s in &all { let h = height(s, CODE, w - 36.0); c.lines(s, rect(x + 18.0, yy, w - 36.0, h + 2.0), CODE, t.text); yy += h + 5.0; }
        }
        h
    }

    fn apps(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Apps", "Everything installed, from the Store or elsewhere. Parts that Windows needs are not listed.");
        y = self.leaving_card(k, x, y, w);
        if let Some(n) = &self.note { y += c.lines(n, rect(x + 2.0, y, w - 4.0, 60.0), medium(12.5), t.strong) + 12.0; }
        let Some(l) = &self.installed else { k.say("Loading apps", x, y, w, text(13.5), t.ash); return y + 30.0 };
        k.field(rect(x, y, 260.0, 32.0), "find", &self.find, "Find an app");
        c.text(&many(l.len(), "app"), rect(x + w - 200.0, y, 200.0, 32.0), text(13.0), t.ash, Align::Right);
        y += 48.0;
        let q = self.find.to_lowercase();
        for (n, i) in l.iter().enumerate().filter(|(_, i)| format!("{} {}", i.title, i.maker).to_lowercase().contains(&q)) {
            if k.seen(y, 54.0) {
                k.card(rect(x, y, w, 50.0));
                c.text(&i.title, rect(x + 18.0, y + 6.0, w - 170.0, 20.0), medium(13.5), t.strong, Align::Left);
                c.text(&i.maker, rect(x + 18.0, y + 26.0, w - 170.0, 18.0), text(12.0), t.ash, Align::Left);
                // Other programs bring an uninstaller that asks by itself
                if matches!(i.how, super::Remove::Package(_)) { k.button("Uninstall", x + w - 10.0, y + 9.0, false, Act::Ask(Box::new(Act::Uninstall(n)))); } else { k.button("Uninstall", x + w - 10.0, y + 9.0, false, Act::Uninstall(n)); }
            }
            y += 55.0;
        }
        y
    }

    fn starts(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Startup", "Programs that start when you sign in. Turned off, they still open normally.");
        if let Some(n) = &self.note { y += c.lines(n, rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.warn) + 12.0; }
        if !self.ready { k.say(LOOKING, x, y, w, text(13.5), t.ash); return y + 30.0; }
        if self.startup.is_empty() { k.say("Nothing starts with Windows.", x, y, w, text(13.5), t.ash); return y + 30.0; }
        for (n, p) in self.startup.iter().enumerate() {
            if k.seen(y, 60.0) {
                k.card(rect(x, y, w, 56.0));
                c.text(&p.title, rect(x + 18.0, y + 8.0, w - 260.0, 20.0), medium(13.5), t.strong, Align::Left);
                c.text(&super::split(&p.command).0, rect(x + 18.0, y + 29.0, w - 260.0, 18.0), text(12.0), t.ash, Align::Left);
                c.text(if p.place.machine() { "All users" } else if p.place == Place::UserFolder { "Startup folder" } else { "" }, rect(x + w - 200.0, y, 120.0, 56.0), text(12.0), t.ash, Align::Right);
                k.switch(x + w - 58.0, y + 17.0, p.on, true, Act::Start(n));
            }
            y += 61.0;
        }
        y
    }

    fn cleaning(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        if let Some(l) = &self.look { return self.looking(k, l, x, y, w); }
        let (c, t) = (k.c, k.t);
        k.button("Disk usage", x + w, y + 2.0, false, Act::Space);
        y = self.head(k, x, y, w, "Clean up", "Files that are made again when they are needed. Your own files are never part of it, and programs that are open are left out. What is cleaned is gone, there is no undo for it.");
        let sum: u64 = self.clean.iter().filter_map(|n| self.sizes[*n].as_ref()?.bytes).sum();
        let ready = self.sizes.iter().all(Option::is_some);
        let r = rect(x, y, w, 76.0);
        k.card(r);
        c.text(&if sum == 0 && !ready { "Looking".into() } else { size(sum) }, rect(x + 18.0, y + 12.0, w - 200.0, 30.0), bold(22.0), t.strong, Align::Left);
        c.text(if ready { "can go with what is ticked below" } else { "so far, still looking" }, rect(x + 18.0, y + 44.0, w - 200.0, 20.0), text(12.5), t.ash, Align::Left);
        // What somebody may miss is asked for once more
        if self.clean.iter().any(|n| !cleanup::PLACES[*n].pick) { k.button("Clean up", x + w - 18.0, y + 22.0, true, Act::Ask(Box::new(Act::CleanGo))); } else if !self.clean.is_empty() { k.button("Clean up", x + w - 18.0, y + 22.0, true, Act::CleanGo); }
        y += 92.0;
        for (g, name) in cleanup::GROUPS.iter().enumerate() {
            let l: Vec<usize> = (0..cleanup::PLACES.len()).filter(|n| cleanup::PLACES[*n].group == g).collect();
            let on = l.iter().filter(|n| self.clean.contains(n)).count();
            let much: u64 = l.iter().filter_map(|n| self.sizes[*n].as_ref()?.bytes).sum();
            let known = l.iter().all(|n| self.sizes[*n].is_some());
            let id = format!("clean:{g}");
            let top = y;
            y += self.fold_at(k, &id, name, &format!("{on} of {} chosen", l.len()), (&if known { size(much) } else { "\u{2026}".into() }, t.text), 56.0, x, y, w);
            k.tick(x + 18.0, top + 19.0, on > 0, Act::CleanAll(g));
            if !self.open.contains(&id) { continue; }
            for (n, p) in cleanup::PLACES.iter().enumerate().filter(|p| p.1.group == g) {
                let s = self.sizes[n].as_ref();
                // Only few PCs have one
                if p.id == "old" && s.is_none_or(|s| s.bytes == Some(0)) { continue; }
                let a = Act::Clean(n);
                let empty = s.is_some_and(|s| s.bytes == Some(0));
                if k.seen(y, 54.0) {
                    c.round(rect(x, y, w, 54.0), t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
                    k.tick(x + 18.0, y + 17.0, self.clean.contains(&n), a.clone());
                    c.text(p.title, rect(x + 56.0, y + 8.0, w - 200.0, 20.0), medium(13.5), if empty { t.ash } else { t.strong }, Align::Left);
                    let busy = s.map_or(&[][..], |s| &s.busy);
                    let about = if busy.is_empty() { p.about.to_string() } else { format!("Open now and left out: {}", busy.join(", ")) };
                    c.text(&about, rect(x + 56.0, y + 28.0, w - 200.0, 18.0), text(12.0), if busy.is_empty() { t.ash } else { t.warn }, Align::Left);
                    let much = match s { None => "…".into(), Some(s) => match s.bytes { None => "Known afterwards".into(), Some(0) => "Nothing".into(), Some(b) => size(b) } };
                    c.text(&much, rect(x + w - 150.0, y, 132.0, 54.0), medium(13.0), if empty { t.ash } else { t.text }, Align::Right);
                    k.hot(rect(x, y, w, 54.0), a);
                }
                y += 59.0;
            }
            y += 14.0;
        }
        y += 18.0;
        k.say("Your own files", x, y, w, bold(15.0), t.strong);
        k.say("Nothing is ticked, and what you tick goes to the Recycle Bin", x, y + 23.0, w, text(12.5), t.ash);
        y += 52.0;
        for (n, (sign, title, about)) in [("\u{E896}", "Old installers and archives", "In Downloads, older than two weeks"), ("\u{E9F9}", "Large files", "Over 200 MB, anywhere in your folders"), ("\u{E8C8}", "Duplicates", "Compared by their content, one copy always stays")].into_iter().enumerate() {
            let (r, a) = (rect(x, y, w, 58.0), Act::See(n));
            c.round(r, t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
            c.glyph(sign, rect(x + 12.0, y, 34.0, 58.0), 16.0, t.text);
            c.text(title, rect(x + 56.0, y + 9.0, w - 110.0, 20.0), medium(13.5), t.strong, Align::Left);
            c.text(about, rect(x + 56.0, y + 30.0, w - 110.0, 18.0), text(12.0), t.ash, Align::Left);
            c.glyph(sign::RIGHT, rect(x + w - 42.0, y, 24.0, 58.0), 11.0, t.ash);
            k.hot(r, a);
            y += 63.0;
        }
        y + 30.0
    }

    fn gallery(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        use crate::ui::{themes::LOOKS, wall};
        let (c, t) = (k.c, k.t);
        k.say("Colours", x, y, w, bold(15.0), t.strong);
        k.say("For the desktop, Files, Notepad with its code, Task Manager and this window.", x, y + 23.0, w, text(12.5), t.ash);
        let y = y + 52.0;
        let n = 5usize;
        let (gap, high) = (12.0, 128.0);
        let cw = (w - gap * (n as f32 - 1.0)) / n as f32;
        // Your own desktop in each of them
        let mut mine = super::templates::plain(|c| c.wear_like(&cfg()));
        // Two rows and the one in use, the others on request
        let (id, now) = ("more:colors", LOOKS.iter().position(|l| l.id == cfg().get("colors")).unwrap_or(0));
        let list: Vec<usize> = if self.open.contains(id) { (0..LOOKS.len()).collect() } else { (0..9).chain([now.max(9)]).collect() };
        for (at, i) in list.iter().copied().enumerate() {
            let l = &LOOKS[i];
            let r = rect(x + (at % n) as f32 * (cw + gap), y + (at / n) as f32 * high, cw, high - 14.0);
            if !k.seen(r.y, r.h) { continue; }
            let (a, on) = (Act::Opt("colors", l.id.into()), cfg().get("colors") == l.id);
            let s = rect(r.x, r.y, cw, 88.0);
            let round = t.corner.min(10.0);
            if let Some(p) = super::looks::small(self.me, i % wall::KINDS.len(), i as u32 * 5 + 2, crate::ui::wall::inks(t.dark)) { c.image(&p, s, round, 1.0); } else { c.round(s, round, t.fold); }
            mine.set("colors", l.id);
            super::templates::mini(c, s, &mine, t.dark);
            if round > 0.0 { c.edge(s.inset(-4.0), round + 3.0, t.back.a(1.0), 4.0); }
            if on { c.edge(s.inset(-3.0), round + 3.0, t.accent, 1.8); } else if k.over(&a) { c.edge(s.inset(-3.0), round + 3.0, t.faint, 1.5); }
            c.text(l.name, rect(r.x, s.bottom() + 5.0, cw, 20.0), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text }, Align::Center);
            k.hot(rect(r.x, r.y, cw, r.h), a);
        }
        let y = y + list.len().div_ceil(n) as f32 * high;
        y + self.fold(k, id, &if self.open.contains(id) { "Fewer colours".to_string() } else { format!("{} more colours", LOOKS.len() - list.len()) }, "", ("", t.ash), x, y, w) + 14.0
    }

    /// Apps with their own theme setting
    fn followers(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        use crate::sys::follow::How;
        let (c, t) = (k.c, k.t);
        k.say("Apps with their own theme", x, y, w, bold(15.0), t.strong);
        y += 24.0;
        y += c.lines("These choose light or dark on their own. Let them follow Windows and they change with everything else. Browsers, Office and most other apps do that already. Spotify and Steam are always dark.", rect(x, y, w, 60.0), text(12.5), t.ash) + 12.0;
        for (n, a) in self.follow.iter().enumerate() {
            let r = rect(x, y, w, 62.0);
            k.card(r);
            k.say(&a.name, x + 18.0, y + 10.0, w - 260.0, medium(13.5), t.strong);
            let told = self.told.as_ref().filter(|m| m.0 == a.name).map(|m| &m.1);
            let (s, ink) = match (told, &a.how, a.on) {
                (Some(Err(e)), ..) => (e.as_str(), t.warn),
                (Some(Ok(())), How::Discord(_), _) => ("Follows Windows now", t.good),
                (_, How::Discord(_), _) => ("Opens its settings and chooses \u{201C}Sync with computer\u{201D} there", t.ash),
                (.., Some(true)) => ("Follows Windows", t.good),
                _ => ("Uses its own theme", t.ash),
            };
            c.text(s, rect(x + 18.0, y + 32.0, w - 220.0, 18.0), text(12.0), ink, Align::Left);
            let label = if self.asking { "Working" } else if matches!(a.how, How::Discord(_)) { "Follow Windows" } else if a.on == Some(true) { "Undo" } else { "Follow Windows" };
            // Only what Hyper changed can be undone
            if a.on != Some(true) || crate::sys::follow::ours(a) { k.button(label, x + w - 16.0, y + 15.0, false, if self.asking { Act::Nothing } else { Act::Follow(n) }); }
            y += 68.0;
        }
        y
    }

    fn links(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        use crate::sys::spicetify::{self, State as Spice};
        y = self.head(k, x, y, w, "Spotify", "What the page Music of the panel shows.");
        y = self.table(k, x, y, w, "link") + 8.0;
        let worn = !crate::DRY && crate::music::work::worn();
        y += self.door(k, if worn { "hMusic dresses Spotify" } else { "hMusic" }, if worn { "Looks, plugins, and the way to remove it from Spotify" } else { "Another look for Spotify: colours, glass, pictures or videos behind it, and plugins" }, Act::Own("music"), x, y, w) + 8.0;
        if worn { return y; }
        // What an earlier version has put there, or somebody else. hMusic brings what is needed by itself.
        let (told, here) = (spicetify::told(), matches!(spicetify::state(), Spice::On | Spice::Plain));
        let busy = matches!(told, Some(Ok(_)));
        if !here && told.is_none() { return y; }
        let about = match &told { Some(Ok(s)) | Some(Err(s)) => s.clone(), None => "It changes the look of Spotify. Spotify restarts when you remove it".into() };
        self.offer(k, x, y, w, "Spicetify is in Spotify", &about, (here && !busy).then_some(("Remove from Spotify", Act::Unspice)))
    }

    fn vpn(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        use crate::{shell::vpn::{Line, Places, lock}, sys::mullvad::{self, Stand}};
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Mullvad VPN", "Change the place without opening Mullvad. Account and lockdown mode stay in its own app.");
        let s = mullvad::now().unwrap_or_default();
        let on = matches!(s.stand, Stand::On | Stand::Busy);
        k.card(rect(x, y, w, 72.0));
        c.glyph(lock(s.stand), rect(x + 14.0, y, 34.0, 72.0), 21.0, match s.stand { Stand::Blocked => t.warn, Stand::Off => t.ash, _ => t.strong });
        let (title, about, bad) = self.places.words();
        c.text(&title, rect(x + 60.0, y + 15.0, w - 330.0, 22.0), medium(14.5), t.strong, Align::Left);
        let warns = on && self.places.locked() && k.over(&Act::Connect);
        c.text(if warns { "Turning it off blocks your internet" } else { &about }, rect(x + 60.0, y + 37.0, w - 330.0, 19.0), text(12.5), if bad || warns { t.warn } else { t.ash }, Align::Left);
        let left = k.button(if on { "Disconnect" } else { "Connect" }, x + w - 16.0, y + 20.0, !on, Act::Connect);
        if s.stand == Stand::On { k.button("Another server here", left - 8.0, y + 20.0, false, Act::OtherServer); }
        y += 86.0;
        y = self.table(k, x, y, w, "vpn") + 12.0;
        k.field(rect(x, y, 300.0, 34.0), "place", &self.places.query, "Country or city");
        c.text("A right click pins a place", rect(x + 316.0, y, w - 316.0, 34.0), text(12.0), t.ash, Align::Left);
        y += 46.0;
        if self.places.lines.is_empty() { k.say(if self.places.query.is_empty() { "Mullvad names no places yet" } else { "No place with this name" }, x, y, w, text(13.0), t.ash); y += 30.0; }
        for (n, l) in self.places.lines.iter().enumerate() {
            let h = Places::tall(l) + 2.0;
            let r = rect(x, y, w, h);
            y += h;
            if !k.seen(r.y, h) { continue; }
            match l {
                Line::Title(s) => c.text(s, rect(r.x + 4.0, r.y + 4.0, w, h - 4.0), medium(12.0), t.ash, Align::Left),
                Line::Place { code, name, about, deep, open } => {
                    let (place, fold) = (Act::Place(n), Act::Fold(n));
                    if k.over(&place) || k.over(&fold) { c.round(r, t.corner.min(8.0), t.fold); }
                    let here = Places::here(code);
                    let mut xx = r.x + 12.0 + *deep as f32 * 18.0;
                    if here { c.round(rect(xx, r.y + h / 2.0 - 3.0, 6.0, 6.0), 3.0, t.accent.seen(t.back, 3.0)); xx += 14.0; }
                    let f = if *deep == 2 { text(12.5) } else { text(13.5) };
                    c.text(name, rect(xx, r.y, w - 300.0, h), f, if here { t.strong } else if *deep == 2 { t.ash } else { t.text }, Align::Left);
                    if !about.is_empty() { let nw = width(name, f) + 10.0; c.text(about, rect(xx + nw, r.y, (w - 60.0 - nw - (xx - x)).max(0.0), h), text(12.0), t.ash, Align::Left); }
                    k.hot(Rect { w: w - if open.is_some() { 40.0 } else { 0.0 }, ..r }, place);
                    if let Some(o) = open { let b = rect(r.right() - 36.0, r.y, 36.0, h); c.glyph(if *o { sign::UP } else { sign::DOWN }, b, 9.5, t.ash); k.hot(b, fold); }
                }
            }
        }
        y + 20.0
    }

    fn choices(&self, k: &Kit, x: f32, mut y: f32, w: f32, page: &'static str) -> f32 {
        let (c, t) = (k.c, k.t);
        let title = PAGES.iter().find(|p| p.0 == page).map_or("", |p| p.1);
        y = self.head(k, x, y, w, title, match page { "look" => if desktop() { "Changes show at once." } else { "For all windows of Hyper-Suite. Changes show at once." }, "keys" => "Shortcuts that work everywhere.", "dock" => "Drag icons to sort them. Right-click for more.", "bar" => "The line along the edge of the screen.", "launcher" => "Start and search in one place.", "desk" => "Right click a free place of the bar to move them.", "windows" => "See them, watch them, and give them a place.", "files" => "The file manager, the viewer and Notepad.", "system" => "The program itself. What it stores and what goes online stands under Privacy.", _ => "" });
        if page == "look" && desktop() {
            let cf = cfg();
            let name = if cf.own_now.is_empty() { crate::templates::find(cf.get("design")).map_or("", |t| t.name).to_string() } else { cf.own_now.clone() };
            k.card(rect(x, y, w, 66.0));
            let left = k.button("All templates", x + w - 16.0, y + 17.0, false, Act::Page("templates"));
            c.text(&format!("Template: {name}"), rect(x + 18.0, y + 12.0, left - x - 30.0, 21.0), medium(13.5), t.strong, Align::Left);
            c.text(&format!("{} whole looks, and room for your own", crate::templates::TEMPLATES.len()), rect(x + 18.0, y + 34.0, left - x - 30.0, 18.0), text(12.0), t.ash, Align::Left);
            y += 92.0;
        }
        if page == "look" { y = self.gallery(k, x, y, w); }
        y = self.table(k, x, y, w, page);
        if page == "files" { y += self.door(k, "Default app for music, videos and pictures", "For File Explorer and other programs. Windows asks you for each type", Act::Defaults, x, y, w); }
        y += 8.0;
        if page == "windows" { y = self.rules(k, x, y + 14.0, w); }
        k.button("Reset this page", x + w, y, false, Act::Ask(Box::new(Act::Reset(page))));
        if page == "look" && desktop() { y = self.sharing(k, x, y + 52.0, w) - 52.0; }
        if page == "look" && !self.follow.is_empty() { y = self.followers(k, x, y + 52.0, w); }
        if page == "system" {
            y = self.version(k, x, y + 48.0, w);
            if !crate::install::installed() {
                k.card(rect(x, y, w, 66.0));
                c.text("Install on this PC", rect(x + 18.0, y + 13.0, w - 200.0, 20.0), medium(14.0), t.strong, Align::Left);
                c.text("For you alone and without administrator rights. Remove it like any other app.", rect(x + 18.0, y + 34.0, w - 140.0, 18.0), text(12.5), t.ash, Align::Left);
                k.button("Install", x + w - 18.0, y + 17.0, true, Act::Install);
                y += 90.0;
            }
            y = self.guard(k, x, y, w);
            k.card(rect(x, y, w, 66.0));
            c.text(concat!("Hyper-Suite ", env!("CARGO_PKG_VERSION")), rect(x + 18.0, y + 13.0, w - 160.0, 20.0), medium(14.0), t.strong, Align::Left);
            c.text("Made by swung-dev. Open source under the MIT licence.", rect(x + 18.0, y + 34.0, w - 140.0, 18.0), text(12.5), t.ash, Align::Left);
            k.button("GitHub", x + w - 18.0, y + 17.0, false, Act::Source);
            y += 66.0;
        }
        y + 40.0
    }
    /// Whether Hyper may save in the folders that Windows Security guards
    fn guard(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        use crate::debloat::allow::Stand;
        let (c, t, (stand, waits, here)) = (k.c, k.t, self.guard);
        let (state, about) = stand.says();
        let asks = here && !matches!(stand, Stand::Off | Stand::Yes(_, None));
        let mut l = vec![(about, t.text)];
        if waits > 0 { l.push((format!("{} and could not be saved yet.", if waits == 1 { "1 file waits".into() } else { format!("{waits} files wait") }), t.warn)); }
        if asks { l.push(("Windows asks you once. Then Hyper-Suite and hBrowser are on its list of allowed programs. Nothing else is allowed, the protection stays on, and History takes it back.".into(), t.ash)); }
        else if !here && stand != Stand::Off { l.push(("This copy is not installed, so only you can allow it: Windows Security, Ransomware protection.".into(), t.ash)); }
        let f = text(12.5);
        let tall: Vec<f32> = l.iter().map(|l| height(&l.0, f, w - 36.0)).collect();
        let h = 44.0 + tall.iter().map(|h| h + 6.0).sum::<f32>() + if asks || waits > 0 { 44.0 } else { 8.0 };
        k.card(rect(x, y, w, h));
        const NAME: &str = "Controlled folder access of Windows";
        c.text(NAME, rect(x + 18.0, y + 13.0, w - 140.0, 20.0), medium(14.0), t.strong, Align::Left);
        c.text(state, rect(x + w - 138.0, y + 13.0, 120.0, 20.0), medium(12.5), match stand { Stand::Yes(_, None) => t.good, Stand::Off => t.ash, _ => t.warn }, Align::Right);
        let mut ty = y + 40.0;
        for ((s, ink), tall) in l.iter().zip(tall) { ty += c.lines(s, rect(x + 18.0, ty, w - 36.0, tall + 2.0), f, *ink).max(tall) + 6.0; }
        let mut right = x + w - 18.0;
        if asks { right = k.button(if matches!(stand, Stand::Yes(..)) { "Allow it once more" } else { "Allow Hyper-Suite" }, right, y + h - 44.0, true, Act::Allow) - 8.0; }
        if waits > 0 { k.button("Show the files", right, y + h - 44.0, false, Act::Waiting); }
        y + h + 16.0
    }
    /// Returns the bottom edge
    pub(super) fn table(&self, k: &Kit, x: f32, mut y: f32, w: f32, page: &'static str) -> f32 {
        let (few, id) = (super::first(page), format!("more:{page}"));
        let (now, later): (Vec<_>, Vec<_>) = options(page).filter(|o| self.shown_here(o) && !super::desk::ELSEWHERE.contains(&o.key)).partition(|o| few.is_none_or(|f| f.contains(&o.key)));
        for o in now { y = self.option(k, x, y, w, o); }
        if later.is_empty() { return y; }
        let open = self.open.contains(&id);
        y += 8.0;
        y += self.fold(k, &id, &if open { "Fewer settings".to_string() } else { format!("{} more settings", later.len()) }, "", ("", k.t.ash), x, y, w);
        if open { for o in later { y = self.option(k, x, y, w, o); } if page == "bar" { y = self.arrange_bar(k, x, y, w); } }
        y
    }
    /// Not those with a place of their own, and none that has no effect right now
    pub(super) fn shown_here(&self, o: &crate::config::Opt) -> bool {
        let cf = cfg();
        super::works(o.key) && !(matches!(o.key, "design" | "colors" | "wall") || o.key.starts_with("wall_"))
            && !(o.key == "boost_apps" && !cf.on("boost") || o.key == "trail_strong" && cf.get("trail") == "off" || o.key.starts_with("light_") && cf.get("theme") != "time" || o.key == "mullvad_bar" && !cf.on("mullvad") || o.key == "mullvad_city" && !(cf.on("mullvad") && cf.on("mullvad_bar")) || o.key == "dock_corner" && !cf.linux() || o.key == "bar_apps_at" && cf.get("bar_windows") == "off" || o.key == "bar_start" && cf.get("bar_windows") != "off" || matches!(o.key, "weather_place" | "weather_unit") && !cf.on("weather") && !cf.on("w_weather") || o.key == "own_every" && cf.get("own_text").is_empty() || o.key == "dock_own" && cf.get("dock_screens") != "all")
    }
    pub(super) fn option(&self, k: &Kit, x: f32, y: f32, w: f32, o: &'static crate::config::Opt) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        let v = cf.get(o.key);
        let l: Vec<(&str, bool, Act)> = if let Kind::Choice(p) = o.kind { p.iter().filter(|p| o.key != "font" || has_font(p.0)).map(|p| (p.1, p.0 == v, Act::Opt(o.key, p.0.into()))).collect() } else { vec![] };
        let pw = Kit::picks_wide(&l);
        // The buttons go below a title that would not fit next to them
        let below = !l.is_empty() && width(o.title, medium(13.5)) > w - pw - 48.0;
        let why = self.clash.filter(|c| c.0 == o.key).map(|c| (c.1, height(c.1, medium(12.0), w - 36.0)));
        let tw = w - if matches!(o.kind, Kind::Toggle) { 100.0 } else if below { 36.0 } else if l.is_empty() { 330.0 } else { pw + 48.0 };
        // A description is never cut, it takes the lines it needs
        let ha = if o.about.is_empty() { 0.0 } else { height(o.about, text(12.0), tw) };
        let top = if o.about.is_empty() { 52.0 } else { 46.0 + ha };
        let h = top + if below { 38.0 } else { 0.0 } + why.map_or(0.0, |w| w.1 + 12.0);
        k.card(rect(x, y, w, h));
        if o.about.is_empty() { c.text(o.title, rect(x + 18.0, y, tw, top), medium(13.5), t.strong, Align::Left); } else {
            c.text(o.title, rect(x + 18.0, y + 10.0, tw, 21.0), medium(13.5), t.strong, Align::Left);
            c.lines(o.about, rect(x + 18.0, y + 32.0, tw, ha + 2.0), text(12.0), t.ash);
        }
        if let Some((s, tall)) = why { c.lines(s, rect(x + 18.0, y + h - tall - 12.0, w - 36.0, tall + 2.0), medium(12.0), t.warn); }
        let mid = y + top / 2.0;
        match o.kind {
            Kind::Toggle => { let on = if o.key == "autostart" { crate::sys::reg::string(crate::sys::reg::Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", "Hyper Desktop").is_some() } else { v == "on" }; k.switch(x + w - 58.0, mid - 11.0, on, true, Act::Opt(o.key, if on { "off" } else { "on" }.into())); }
            Kind::Choice(_) => if below { k.picks(x + 18.0 + pw.min(tw), y + top - 6.0, tw, &l) } else { k.picks(x + w - 18.0, mid - 16.0, pw, &l) },
            Kind::Range(a, b, _, unit) => {
                let n = self.slide.filter(|s| s.0 == o.key).map_or(cf.num(o.key), |s| s.1);
                let r = rect(x + w - 280.0, mid - 14.0, 196.0, 28.0);
                let p = (n - a as f32) / (b - a) as f32;
                let line = rect(r.x + 8.0, mid - 2.0, r.w - 16.0, 4.0);
                c.round(line, 2.0, t.faint);
                c.round(rect(line.x, line.y, line.w * p, 4.0), 2.0, t.accent);
                c.round(rect(line.x + line.w * p - 7.0, mid - 7.0, 14.0, 14.0), 7.0, t.strong);
                c.text(&format!("{n:.0}{unit}"), rect(x + w - 80.0, y, 62.0, top), medium(12.5), t.text, Align::Right);
                k.hot(r, Act::Slide(o.key));
            }
            Kind::Words(hint, _) => {
                let mut shown = Field::default();
                shown.put(v);
                k.field(rect(x + w - 318.0, mid - 16.0, 300.0, 32.0), o.key, if self.typing == o.key { &self.words } else { &shown }, hint);
            }
            Kind::Color => {
                let mut xx = x + w - 18.0 - 92.0;
                let mut shown = Field::default();
                shown.put(v);
                k.field(rect(xx, mid - 15.0, 92.0, 30.0), "hex", if self.typing == "hex" { &self.hex } else { &shown }, "RRGGBB");
                for h in ["FFFFFF", "4C8DFF", "4CC38A", "F2A33A", "F2686B", "B07CFF"].iter().rev() {
                    xx -= 32.0;
                    let r = rect(xx, mid - 11.0, 22.0, 22.0);
                    c.round(r, 11.0, Color(u32::from_str_radix(h, 16).unwrap_or(0), 1.0));
                    if *h == v { c.edge(r.inset(-3.5), 14.5, t.strong, 1.5); } else { c.edge(r, 11.0, t.faint, 1.0); }
                    k.hot(r.inset(-4.0), Act::Opt(o.key, h.to_string()));
                }
            }
        }
        y + h + 6.0
    }
    /// Reorder the right side of the bar by dragging
    fn arrange_bar(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        let r = rect(x, y, w, 108.0);
        k.card(r);
        c.text("Order at the right side", rect(x + 18.0, y + 10.0, w - 40.0, 21.0), medium(13.5), t.strong, Align::Left);
        c.text("Drag the parts past each other. Those that are off keep their place", rect(x + 18.0, y + 32.0, w - 40.0, 18.0), text(12.0), t.ash, Align::Left);
        let order: Vec<String> = match &self.part { Some((_, l)) => l.clone(), None => cf.bar_order().iter().map(|s| s.to_string()).collect() };
        let name = |id: &str| crate::config::BAR_PARTS.iter().find(|p| p.0 == id).map_or("", |p| p.1);
        let f = medium(12.0);
        let free = w - 36.0 - 4.0 * (order.len() as f32 - 1.0);
        let need: f32 = order.iter().map(|p| width(name(p), f) + 14.0).sum();
        let mut xx = x + w - 18.0;
        for (n, p) in order.iter().enumerate() {
            let pw = (width(name(p), f) + 14.0) * (free / need).min(1.25);
            xx -= pw;
            let b = rect(xx, y + 60.0, pw, 34.0);
            let held = self.part.as_ref().is_some_and(|x| x.0 == n);
            let on = match p.as_str() { "clock" => true, "status" => cf.on("bar_status"), "vpn" => cf.on("mullvad") && cf.on("mullvad_bar"), "weather" => cf.on("weather"), "own" => !cf.get("own_text").is_empty(), "stats" => cf.on("bar_stats"), "tray" => cf.get("bar_tray") != "off", "uses" => cf.on("live_privacy"), "shelf" => cf.on("shelf"), _ => true };
            c.round(b, t.corner.min(8.0), if held { t.accent } else if k.over(&Act::Part(n)) { t.raised } else { t.fold });
            c.text(name(p), b, f, if held { t.on_accent } else if on { t.strong } else { t.ash }, Align::Center);
            k.hot(b, Act::Part(n));
            xx -= 4.0;
        }
        y + 114.0
    }
}
