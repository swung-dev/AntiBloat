//! The page with whole looks: WinLix, those of other systems, and the user's own.
use super::{Act, Settings, kit::Kit, looks};
use crate::{config::{self, Config, cfg}, templates::{self, Group, Saved, TEMPLATES}, ui::{draw::*, field::Field, sign, themes, wall}, sys::media::Pixels};
use std::rc::Rc;
use windows::Win32::Foundation::HWND;

/// As in `Group`, with those of the user at the end
pub(super) const GROUPS: [(&str, Option<Group>); 8] = [("All", None), ("Ours", Some(Group::Ours)), ("Eighties", Some(Group::First)), ("Nineties", Some(Group::Nineties)), ("2000s", Some(Group::Later)), ("Linux", Some(Group::Linux)), ("Today", Some(Group::Today)), ("Yours", None)];
const YOURS: usize = GROUPS.len() - 1;
const APPS: [u32; 7] = [0xFFCA45, 0x5865F2, 0x1ED760, 0xF24E4E, 0x34A7FF, 0xF9A62B, 0xB07CFF];

/// A small desktop with these settings: what is where, how it is shaped, and in which colours
pub fn mini(c: &Canvas, s: Rect, cf: &Config, dark: bool) {
    let mut h = themes::find(cf.get("colors")).shades(dark, cf.on("color_all")).map(|c| Color(c, 1.0));
    if let Some(a) = u32::from_str_radix(cf.get("accent"), 16).ok().filter(|a| *a != 0xFFFFFF).map(|a| Color(a, 1.0)) {
        if cf.on("color_all") { for x in &mut h[..9] { *x = x.mix(a, 0.14); } }
        (h[9], h[10]) = (a, a);
    }
    let clear = cf.get("material") == "clear";
    let solid = match cf.get("material") { "clear" => 0.30, "frost" => 0.74, _ => 1.0 };
    let (back, fold, line, ash, ink, mark) = (h[0], h[2], h[4], h[6], h[8], h[9]);
    let k = match cf.get("corners") { "round" => 1.0, "soft" => 0.55, _ => 0.0 };
    // Drawn as if the screen were 320 wide
    let u = s.w / 320.0;
    let (w, high) = (320.0, s.h / u);
    let at = |x: f32, y: f32, w: f32, h: f32| rect(s.x + x * u, s.y + y * u, w * u, h * u);
    let block = |x: f32, y: f32, w: f32, h: f32, r: f32, c1: Color| c.round(at(x, y, w, h), r * u, c1);
    let app = |n: usize| if cf.get("icon_style") == "one" { ink } else { Color(APPS[n % APPS.len()], 1.0) };
    // A panel with its outline
    let plate = |x: f32, y: f32, w: f32, h: f32, r: f32| { let p = at(x, y, w, h); c.round(p, r * k * u, back.a(solid)); if !clear { c.edge(p, r * k * u, line, 1.0); } };

    let (bar, low, shape) = (cf.on("bar"), cf.get("bar_edge") == "bottom", cf.get("bar_shape"));
    let bh = if bar { (cf.num("bar_height") * 0.42).round() } else { 0.0 };
    let by = if low { high - bh } else { 0.0 };
    c.clipped(s, || {
        // The dock first: a bar would be above it
        if cf.on("dock") {
            let edge = cf.get("dock_edge");
            let z = cf.num("dock_size") * 0.34;
            let (n, thick, float) = (6, z + 7.0, cf.num("dock_float") * 0.55);
            let long = n as f32 * (z + 4.0) + 4.0;
            let full = cf.on("dock_long") && float == 0.0;
            // One that hides looks out a little
            let away = if cf.get("dock_hide") == "auto" { thick * 0.42 } else { 0.0 };
            let (from, to) = if edge == "bottom" { (0.0, w) } else { (if low { 0.0 } else { bh }, if low { high - bh } else { high }) };
            let begin = if cf.get("dock_align") == "start" { from + if full { 0.0 } else { 6.0 } } else { (from + to - long) / 2.0 };
            let (a, len) = if full { (from, to - from) } else { (begin, long) };
            let more = if float > 0.0 { 0.0 } else { 8.0 };
            match edge { "left" => plate(-more - away, a, thick + more + float, len, 6.0), "right" => plate(w - thick - float + away, a, thick + more, len, 6.0), _ => plate(a, high - thick - float + away, len, thick + more, 6.0) }
            for i in 0..n {
                let p = begin + 4.0 + i as f32 * (z + 4.0);
                let (x, y) = match edge { "left" => (3.0 - away + float * 0.6, p), "right" => (w - thick - float + away + 4.0, p), _ => (p, high - thick - float + away + 3.0) };
                if i == 0 { for d in 0..9 { block(x + z * (0.16 + 0.27 * (d % 3) as f32), y + z * (0.16 + 0.27 * (d / 3) as f32), z * 0.15, z * 0.15, z * 0.08, ink); } } else { block(x, y, z, z, z * 0.26 * k.max(0.4), app(i)); }
                if (i == 1 || i == 3) && edge == "bottom" { block(x + z / 2.0 - 2.0, y + z + 1.2, 4.0, 1.3, 0.6, mark); }
            }
        }
        if bar {
            c.fade.set(if cf.get("bar_hide") == "auto" { 0.42 } else { 1.0 });
            let (floats, pieces, mid) = (shape == "float", shape == "pieces", by + bh / 2.0);
            let bit = |x: f32, w: f32, c1: Color| block(x, mid - 1.3, w, 2.6, 1.3 * k, c1);
            let apps = cf.get("bar_windows");
            let clock = cf.get("bar_clock") == "middle" && !(apps != "off" && cf.get("bar_apps_at") == "middle");
            if floats { plate(4.0, by + 2.5, w - 8.0, bh - 3.0, 7.0); } else if pieces { for (x, l) in [(4.0, 62.0), (w / 2.0 - if clock { 26.0 } else { 44.0 }, if clock { 52.0 } else { 88.0 }), (w - 88.0, 84.0)] { plate(x, by + 2.5, l, bh - 3.0, 7.0); } } else { c.fill(at(0.0, by, w, bh), back.a(solid)); if !clear { c.fill(at(0.0, if low { by } else { by + bh - 0.6 }, w, 0.6), line); } }
            // Left
            let mut x = if floats || pieces { 11.0 } else { 7.0 };
            let start = |x: f32| for (a, b) in [(0.0, 0.0), (4.2, 0.0), (0.0, 4.2), (4.2, 4.2)] { block(x + a, mid - 3.9 + b, 3.4, 3.4, k, ink); };
            if cf.on("bar_start") && apps == "off" { start(x); x += 14.0; }
            if cf.on("bar_desks") { if cf.get("bar_desks_look") == "numbers" { for i in 0..4 { let z = (bh * 0.6).min(8.5); if i == 0 { block(x, mid - z / 2.0, z, z, 2.4 * k, mark); } else { block(x + i as f32 * 10.5 + z / 2.0 - 0.8, mid - 2.0, 1.6, 4.0, 0.6 * k, ash); } } x += 45.0; } else { block(x, mid - 1.7, 10.0, 3.4, 1.7, mark); block(x + 13.0, mid - 1.7, 3.4, 3.4, 1.7, h[5]); block(x + 19.0, mid - 1.7, 3.4, 3.4, 1.7, h[5]); x += 28.0; } }
            if apps != "off" {
                let z = (bh * 0.56).min(10.0);
                if apps == "names" {
                    start(x); x += 13.0;
                    for i in 0..3 { let l = 38.0; if i == 0 { block(x, by + 2.0, l, bh - 4.0, 3.0 * k, fold); } block(x + 3.0, mid - z / 2.0, z, z, 2.0 * k, app(i)); bit(x + z + 6.0, l - z - 12.0, if i == 0 { ink } else { ash }); x += l + 2.0; }
                } else {
                    let all = 13.0 + 6.0 * (z + 4.0);
                    if cf.get("bar_apps_at") == "middle" { x = (w - all) / 2.0; }
                    start(x); x += 13.0;
                    for i in 0..6 { block(x, mid - z / 2.0, z, z, z * 0.24 * k.max(0.4), app(i)); if i == 1 { block(x + z / 2.0 - 2.0, if low { by + bh - 2.2 } else { by + 0.9 }, 4.0, 1.2, 0.6, mark); } x += z + 4.0; }
                }
            } else if cf.on("bar_title") { bit(x, 34.0, ash); }
            // Right
            let mut r = w - if floats || pieces { 12.0 } else { 8.0 };
            if !clock { bit(r - 17.0, 17.0, ink); bit(r - 34.0, 14.0, ash); r -= 42.0; }
            if cf.on("bar_status") { for _ in 0..2 { r -= 6.0; block(r, mid - 2.0, 4.0, 4.0, 1.2, ink); } r -= 5.0; }
            if cf.on("bar_stats") { for _ in 0..3 { r -= 8.0; c.edge(at(r, mid - 2.8, 5.6, 5.6), 2.8 * u, h[10], 1.0); } r -= 5.0; }
            if cf.get("bar_tray") == "show" { for i in 0..3 { r -= 7.0; block(r, mid - 2.3, 4.6, 4.6, 1.4 * k, app(i + 3)); } r -= 4.0; }
            // Middle
            if clock { bit(w / 2.0 - 19.0, 14.0, ash); bit(w / 2.0 - 1.0, 20.0, ink); }
            if cf.on("bar_media") && apps == "off" { let x = if clock { (w / 2.0 + 34.0).min(r - 40.0) } else { w / 2.0 - 34.0 }; block(x, mid - 3.2, 6.4, 6.4, 1.6 * k, app(5)); bit(x + 9.0, if clock { 24.0 } else { 26.0 }, ink); if !clock { bit(x + 39.0, 26.0, h[5]); bit(x + 39.0, 15.0, mark); } }
            c.fade.set(1.0);
        }
        // Start, where it opens
        let linux = cf.linux();
        let (pw, ph) = if linux { (104.0, 70.0) } else { (78.0, 84.0) };
        let (x, y) = match cf.get("launcher_place") {
            "corner" => (7.0, if low { by - ph - 5.0 } else { bh + 5.0 }),
            "dock" => ((w - pw) / 2.0, high - ph - if low { bh } else { cf.num("dock_size") * 0.34 + 7.0 } - 6.0),
            _ => ((w - pw) / 2.0, (high - ph) / 2.0 + if low { -4.0 } else { 2.0 }),
        };
        let p = at(x, y, pw, ph);
        c.round(p, 7.0 * k * u, back.a(solid.max(0.62)));
        c.edge(p, 7.0 * k * u, if clear { line.a(0.6) } else { line }, 1.0);
        block(x + 7.0, y + 6.0, pw - 14.0, 8.0, 3.0 * k, fold);
        block(x + 11.0, y + 9.0, 24.0, 2.0, 1.0, ash);
        if linux { for i in 0..12 { block(x + 10.0 + (i % 6) as f32 * 14.6, y + 21.0 + (i / 6) as f32 * 21.0, 10.0, 10.0, 2.8 * k.max(0.35), app(i * 3 + i / 6)); block(x + 11.0 + (i % 6) as f32 * 14.6, y + 33.5 + (i / 6) as f32 * 21.0, 8.0, 1.8, 0.9, ash); } } else { for i in 0..5 { if i == 0 { block(x + 5.0, y + 17.5, pw - 10.0, 12.0, 3.0 * k, fold); } let yy = y + 20.0 + i as f32 * 12.2; block(x + 9.0, yy, 7.2, 7.2, 2.0 * k.max(0.35), app(i)); block(x + 20.0, yy + 2.4, [38.0, 27.0, 44.0, 31.0, 24.0][i], 2.4, 1.2, if i == 0 { ink } else { h[7] }); } }
    });
}
type Key = (String, bool);
type Shots = std::collections::BTreeMap<Key, Option<Rc<Image>>>;
thread_local!(static KEPT: std::cell::RefCell<Shots> = const { std::cell::RefCell::new(Shots::new()) });
/// What is still to be painted, whether somebody is at it, and what is done
struct Work { todo: Vec<(Key, Config)>, busy: bool, done: Vec<(Key, Pixels)> }
static WORK: std::sync::Mutex<Work> = std::sync::Mutex::new(Work { todo: vec![], busy: false, done: vec![] });
/// Frees the pictures when the page is left
pub(super) fn rest() { KEPT.with_borrow_mut(|k| k.clear()); if let Ok(mut w) = WORK.lock() { w.todo.clear(); w.done.clear(); } }
/// Picture of a desktop with this look. One thread paints them one after another, the last one asked for first. `None`: not ready
fn shot(me: HWND, key: Key, look: &Config) -> Option<Rc<Image>> {
    if crate::DRY && std::env::var_os("AB_SHOTS").is_none() { return None; }
    let paint = |c: Config| crate::shell::postcard::of_template(c).and_then(|p| crate::viewer::picture::smaller((p.w, p.h, &p.data), 480, 270));
    KEPT.with_borrow_mut(|k| {
        if let Ok(mut w) = WORK.lock() { for (key, p) in w.done.drain(..) { k.insert(key, Some(Rc::new(Image::new(p.w, p.h, p.data)))); } }
        if k.len() > 90 { k.clear(); }
        if let Some(p) = k.get(&key) { return p.clone(); }
        let mut look = look.clone();
        look.pins = cfg().pins.clone();
        look.put("theme", if key.1 { "dark" } else { "light" });
        if crate::DRY { let p = paint(look).map(|p| Rc::new(Image::new(p.w, p.h, p.data))); k.insert(key, p.clone()); return p; }
        k.insert(key.clone(), None);
        let Ok(mut w) = WORK.lock() else { return None };
        w.todo.push((key, look));
        if !std::mem::replace(&mut w.busy, true) {
            let me = me.0 as isize;
            std::thread::spawn(move || loop {
                let next = { let Ok(mut w) = WORK.lock() else { return }; let n = w.todo.pop(); if n.is_none() { w.busy = false; } n };
                let Some((key, look)) = next else { return };
                if let (Some(p), Ok(mut w)) = (paint(look), WORK.lock()) { w.done.push((key, p)); }
                crate::ui::win::post(HWND(me as _), super::DRAWN, 0, 0);
            });
        }
        None
    })
}
/// Config with only the look in it, cheap to copy
pub fn plain(f: impl FnOnce(&mut Config)) -> Config { let mut c = Config::default(); f(&mut c); c }

/// What makes a saved look, in a few words
fn says(c: &Config) -> String {
    let mut l = vec![themes::find(c.get("colors")).name.to_string()];
    l.push(match (c.on("bar"), c.get("bar_edge"), c.get("bar_shape")) { (false, ..) => "no bar", (_, "bottom", "whole") => "bar at the bottom", (_, "bottom", _) => "floating bar at the bottom", (_, _, "pieces") => "bar in pieces", (_, _, "float") => "floating bar", _ => "bar at the top" }.into());
    l.push(match (c.on("dock"), c.get("dock_edge")) { (false, _) => "no dock", (_, "left") => "dock at the left", (_, "right") => "dock at the right", _ => "dock at the bottom" }.into());
    if let Some(config::Kind::Choice(m)) = config::option("material").map(|o| &o.kind) { l.push(m.iter().find(|m| m.0 == c.get("material")).map_or("", |m| m.1).to_lowercase()); }
    if !c.get("font").is_empty() { l.push(c.get("font").trim_end_matches(" Code").into()); }
    l.join(", ")
}

impl Settings {
    pub(super) fn templates_page(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "Templates", "The whole look at once, arranged and drawn like other systems: bar, dock, Start, windows, colours, letters and icons. Your apps stay as they are.");
        // Save
        k.card(rect(x, y, w, 66.0));
        let left = k.button("Save", x + w - 16.0, y + 17.0, true, Act::SaveLook);
        let fw = (w * 0.30).clamp(150.0, 240.0);
        let empty = Field::default();
        k.field(rect(left - fw - 8.0, y + 17.0, fw, 32.0), "template", if self.typing == "template" || !self.words.is_empty() && self.typing.is_empty() { &self.words } else { &empty }, "Name");
        let room = left - fw - 26.0 - x - 18.0;
        c.text("Your own template", rect(x + 18.0, y + 12.0, room, 21.0), medium(13.5), t.strong, Align::Left);
        c.text(self.note.as_deref().unwrap_or("Keeps everything as it looks now"), rect(x + 18.0, y + 34.0, room, 18.0), text(12.0), if self.note.is_some() { t.strong } else { t.ash }, Align::Left);
        y += 72.0;
        if let Some(o) = config::option("wall_template") { y = self.option(k, x, y, w, o); }
        // Back
        if cf.look_before.is_some() || self.gone.is_some() {
            k.card(rect(x, y, w, 54.0));
            let mut right = x + w - 16.0;
            if self.gone.is_some() { right = k.button("Bring it back", right, y + 11.0, false, Act::Undrop) - 8.0; }
            if cf.look_before.is_some() { right = k.button("Go back", right, y + 11.0, false, Act::LookBefore) - 8.0; }
            let s = match (&self.gone, &cf.look_before) { (Some(g), _) => format!("\u{201C}{}\u{201D} is deleted", g.1.name), _ => "The look you had before is still there. Another press brings this one back".into() };
            c.text(&s, rect(x + 18.0, y, right - x - 26.0, 54.0), text(12.5), t.ash, Align::Left);
            y += 60.0;
        }
        y += 14.0;
        self.templates(k, x, y, w) + 20.0
    }

    /// The groups with their cards, also on the first page of all
    pub(super) fn templates(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let cf = cfg();
        let own = cf.own.len();
        let names: Vec<String> = GROUPS.iter().enumerate().map(|(n, (s, g))| format!("{s} {}", if n == 0 { TEMPLATES.len() + own } else { g.map_or(own, |g| TEMPLATES.iter().filter(|t| t.group == g).count()) })).collect();
        let l: Vec<(&str, bool, Act)> = names.iter().enumerate().filter(|(n, _)| *n < YOURS || own > 0).map(|(n, s)| (s.as_str(), self.group == n, Act::Group(n))).collect();
        k.picks(x + Kit::picks_wide(&l).min(w), y, w, &l);
        y += 46.0;
        let shows = |n: usize| self.group == 0 || self.group == n;
        if shows(YOURS) && own > 0 {
            let worn = cf.own_worn();
            let l: Vec<Card> = cf.own.iter().enumerate().map(|(n, s)| { let look = plain(|c| { c.own = vec![s.clone()]; c.wear_own(0); }); Card { about: says(&look), look, name: s.name.clone(), on: worn.is_some_and(|w| w.0 == n), own: Some((n, worn == Some((n, true)))), act: Act::WearOwn(n) } }).collect();
            y = self.cards(k, x, y, w, "Yours", l);
        }
        for (n, (name, g)) in GROUPS.iter().enumerate() {
            let Some(g) = g.filter(|_| shows(n)) else { continue };
            let l = TEMPLATES.iter().filter(|t| t.group == g).map(|t| Card { look: plain(|c| c.set("design", t.id)), name: t.name.into(), about: t.about.into(), on: cf.own_now.is_empty() && cf.get("design") == t.id, own: None, act: Act::Opt("design", t.id.into()) }).collect();
            y = self.cards(k, x, y, w, name, l);
        }
        y
    }
    fn cards(&self, k: &Kit, x: f32, mut y: f32, w: f32, title: &str, l: Vec<Card>) -> f32 {
        let (c, t) = (k.c, k.t);
        k.say(title, x, y, w, bold(15.0), t.strong);
        y += 32.0;
        let n = if w > 640.0 { 3 } else { 2 };
        let cw = ((w - 12.0 * (n as f32 - 1.0)) / n as f32).floor();
        let (sw, tw) = (cw - 20.0, cw - 28.0);
        let sh = (sw * 0.5625).round();
        for (row, l) in l.chunks(n).enumerate() {
            let words = l.iter().map(|x| height(&x.about, text(12.0), tw)).fold(0.0, f32::max);
            let high = sh + 48.0 + words + if l.iter().any(|x| x.own.is_some()) { 42.0 } else { 6.0 };
            if k.seen(y, high) { for (i, card) in l.iter().enumerate() {
                let r = rect(x + i as f32 * (cw + 12.0), y, cw, high);
                let (corner, over) = (t.corner.min(12.0), k.over(&card.act));
                let ground = if over { t.fold } else { t.card };
                c.round(r, corner, ground);
                if card.on { c.edge(r, corner, t.accent, 1.5); }
                let s = rect(r.x + 10.0, r.y + 10.0, sw, sh);
                let key = (match card.own { Some((n, _)) => cfg().own.get(n).map_or(String::new(), |o| format!("{}{:?}", o.name, o.options)), None => card.name.clone() }, t.dark);
                if let Some(p) = shot(self.me, key, &card.look) { c.image(&p, s, 0.0, 1.0); } else {
                // Until it is ready: a sketch on a calm picture
                if let Some(p) = looks::small(self.me, [6, 1, 10, 5, 8][(row * n + i) % 5] % wall::KINDS.len(), (row * n + i) as u32 % 5 * 7 + 3, wall::inks(t.dark)) { c.image(&p, s, 0.0, 1.0); } else { c.fill(s, t.raised); }
                crate::ui::skin::plainly(|| mini(c, s, &card.look, t.dark));
                }
                // Round corners for what is in it
                let round = t.corner.min(9.0);
                if round > 0.0 { crate::ui::skin::plainly(|| c.edge(s.inset(-4.0), round + 3.0, ground, 4.0)); }
                let mark = if card.on { "In use" } else { "" };
                let mw = if card.on { width(mark, medium(11.5)) + 6.0 } else { 0.0 };
                c.text(&card.name, rect(r.x + 14.0, s.bottom() + 10.0, tw - mw, 20.0), medium(14.0), t.strong, Align::Left);
                c.text(mark, rect(r.right() - 14.0 - mw, s.bottom() + 10.0, mw, 20.0), medium(11.5), t.ash, Align::Right);
                c.lines(&card.about, rect(r.x + 14.0, s.bottom() + 32.0, tw, words + 2.0), text(12.0), t.ash);
                k.hot(r, card.act.clone());
                if let Some((n, changed)) = card.own {
                    let yy = r.bottom() - 38.0;
                    k.small(sign::BIN, r.right() - 40.0, yy, false, Act::DropOwn(n));
                    k.small("\u{E8C8}", r.right() - 72.0, yy, false, Act::CopyOwn(n));
                    if changed { let s = "Save changes"; k.button(s, r.x + 10.0 + width(s, medium(13.0)) + 30.0, yy - 1.0, true, Act::KeepOwn(n)); }
                }
            } }
            y += high + 12.0;
        }
        y + 16.0
    }

    pub(super) fn act_template(&mut self, a: Act) {
        self.note = None;
        let tell = |v: &Settings| { v.announce(); v.frame_colors(); };
        if !matches!(a, Act::Undrop) { self.gone = None; }
        match a {
            Act::Group(n) => { self.group = n; self.words.clear(); }
            Act::SaveLook => {
                let name = self.words.trim().to_string();
                if name.is_empty() { self.write_in("template"); return; }
                if self.typing == "template" { self.write_in(""); }
                let mut ok = false;
                config::change(|c| ok = c.save_look(&name));
                self.note = Some(if ok { format!("\u{201C}{name}\u{201D} is saved") } else { format!("There is room for {} of them. Delete one first", templates::MOST) });
                self.words.clear();
            }
            Act::WearOwn(n) => { config::change(|c| c.wear_own(n)); tell(self); }
            Act::KeepOwn(n) => { let Some(name) = cfg().own.get(n).map(|s| s.name.clone()) else { return }; config::change(|c| { c.save_look(&name); }); self.note = Some(format!("\u{201C}{name}\u{201D} is saved")); }
            Act::DropOwn(n) => { let Some(s) = cfg().own.get(n).cloned() else { return }; config::change(|c| if n < c.own.len() { c.own.remove(n); if c.own_now == s.name { c.own_now.clear(); } }); self.gone = Some((n, s)); if cfg().own.is_empty() && self.group == YOURS { self.group = 0; } }
            Act::Undrop => if let Some((n, s)) = self.gone.take() { config::change(|c| { let n = n.min(c.own.len()); c.own.insert(n, s); }); },
            Act::CopyOwn(n) => { let Some(s) = cfg().own.get(n).cloned() else { return }; let code = plain(|c| { c.own = vec![s]; c.wear_own(0); }).look_code(); let ok = crate::ui::field::copy(self.me, &code); self.note = Some(if ok { "Copied. Look, Use a look takes it on another PC".into() } else { "The clipboard is in use, try again".into() }); }
            Act::LookBefore => { config::change(|c| c.look_back()); tell(self); }
            _ => {}
        }
    }
}
struct Card { look: Config, name: String, about: String, on: bool, /** Place in the list, and whether it has changed */ own: Option<(usize, bool)>, act: Act }
pub(super) type Gone = Option<(usize, Saved)>;
