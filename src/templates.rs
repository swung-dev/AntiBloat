//! Whole looks: the ones AntiBloat brings and the ones somebody saves.
use crate::config::{Config, OPTIONS, Opt, option, valid};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group { Ours, Linux, More }
/// `linux`: Start in the middle and a panel with pages. Otherwise Start as a list and a panel under the clock.
pub struct Template { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub group: Group, pub linux: bool, pub sets: &'static [(&'static str, &'static str)] }

use Group::*;
/// Only what differs from the defaults. The first one is the defaults, and names what every template decides about.
/// Never the wallpaper, light or dark, anything that goes online, or what somebody typed.
pub const TEMPLATES: &[Template] = &[
    Template { id: "clean", name: "Clean", group: Ours, linux: false, about: "A bar at the top, a dock that comes when you need it, and a quick panel under the clock.", sets: &[
        ("style", "template"), ("colors", "plain"), ("colors_from", "theme"), ("accent", "FFFFFF"), ("color_all", "on"), ("corners", "round"), ("material", "solid"), ("solid", "100"), ("font", ""), ("icon_style", "own"), ("screen_corners", "0"), ("density", "compact"), ("motion", "full"), ("desk_icons", "off"),
        ("bar", "on"), ("bar_edge", "top"), ("bar_shape", "whole"), ("bar_hide", "never"), ("bar_windows", "off"), ("bar_apps_at", "start"), ("bar_start", "off"), ("bar_height", "36"), ("bar_desks", "on"), ("bar_desks_look", "dots"), ("bar_title", "off"), ("bar_media", "on"), ("bar_moves", "off"), ("bar_stats", "on"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_clock", "side"),
        ("dock", "on"), ("dock_edge", "bottom"), ("dock_align", "middle"), ("dock_long", "off"), ("dock_hide", "auto"), ("dock_size", "36"), ("dock_zoom", "on"), ("dock_color", "on"), ("dock_bin", "off"), ("dock_labels", "on"), ("dock_corner", "on"), ("dock_float", "0"),
        ("launcher_place", "middle"), ("key_overview", "off"), ("zones", "off"), ("corner_tl", "off"), ("music_show", "bars"), ("desk_limit", "any"),
    ] },
    Template { id: "linux", name: "WinLix", group: Ours, linux: true, about: "Linux on Windows: a clear bar with music and load, code letters, two desktops, no icons. The dock and its corner stay away until you need them.", sets: &[
        ("material", "clear"), ("font", "Cascadia Code"), ("desk_icons", "on"), ("bar_tray", "off"), ("bar_status", "off"), ("bar_moves", "on"), ("dock_size", "32"), ("music_show", "ring"), ("desk_limit", "2"), ("key_find", "ctrl_e"), ("key_desks", "on"), ("key_panel", "alt_space"),
    ] },
    Template { id: "islands", name: "Islands", group: Ours, linux: true, about: "The bar in three pieces that float over the wallpaper, and a dock that floats with them.", sets: &[
        ("bar_shape", "pieces"), ("bar_height", "42"), ("bar_moves", "on"), ("dock_corner", "off"), ("dock_float", "8"),
    ] },
    Template { id: "glass", name: "Glass", group: Ours, linux: true, about: "One frosted bar and a frosted dock, both free of the edge, on a screen with round corners.", sets: &[
        ("material", "frost"), ("solid", "80"), ("screen_corners", "14"), ("bar_shape", "float"), ("bar_height", "42"), ("bar_moves", "on"), ("dock_hide", "cover"), ("dock_size", "40"), ("dock_corner", "off"), ("dock_float", "10"),
    ] },
    Template { id: "classic", name: "Classic", group: Ours, linux: false, about: "One bar at the bottom with Start, your apps and open windows with their names, and the clock.", sets: &[
        ("bar_edge", "bottom"), ("bar_windows", "names"), ("bar_height", "44"), ("bar_desks", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"),
    ] },
    Template { id: "side", name: "Sideways", group: Ours, linux: true, about: "The dock stands at the left and leaves the height to your windows. Shift puts them in place. Made for wide screens.", sets: &[
        ("bar_height", "32"), ("dock_edge", "left"), ("dock_align", "start"), ("dock_hide", "cover"), ("dock_size", "40"), ("dock_corner", "off"), ("zones", "wide"),
    ] },
    Template { id: "bare", name: "Bare", group: Ours, linux: true, about: "Nothing on the screen. Touch the upper edge for the bar and the lower one for the dock.", sets: &[
        ("bar_hide", "auto"), ("bar_moves", "on"), ("desk_icons", "on"), ("dock_size", "32"), ("dock_corner", "off"),
    ] },

    Template { id: "gnome", name: "GNOME", group: Linux, linux: true, about: "A slim bar with the clock in the middle and nothing it does not need. The upper left corner shows all windows.", sets: &[
        ("colors", "graphite"), ("density", "normal"), ("bar_height", "32"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "48"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("dock_float", "10"), ("key_overview", "win_tab"), ("corner_tl", "overview"),
    ] },
    Template { id: "ubuntu", name: "Ubuntu", group: Linux, linux: true, about: "The dock at the left from top to bottom, always there, with the bin at its end. Aubergine and orange.", sets: &[
        ("colors", "aubergine"), ("density", "normal"), ("bar_height", "30"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_edge", "left"), ("dock_align", "start"), ("dock_long", "on"), ("dock_hide", "never"), ("dock_size", "44"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_bin", "on"), ("dock_corner", "off"), ("key_overview", "win_tab"),
    ] },
    Template { id: "plasma", name: "Plasma", group: Linux, linux: false, about: "One floating bar at the bottom: Start and its menu in the corner, numbered desktops, apps, tray and clock.", sets: &[
        ("colors", "breeze"), ("corners", "soft"), ("bar_edge", "bottom"), ("bar_shape", "float"), ("bar_height", "46"), ("bar_windows", "icons"), ("bar_desks_look", "numbers"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("key_overview", "win_tab"), ("corner_tl", "overview"),
    ] },
    Template { id: "mint", name: "Mint", group: Linux, linux: false, about: "Everything where it has always been: a bar at the bottom, the menu in the corner, windows with their names. In green.", sets: &[
        ("colors", "mint"), ("corners", "soft"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "40"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"),
    ] },
    Template { id: "pop", name: "Pop", group: Linux, linux: true, about: "Numbered desktops, the clock in the middle, a dock that keeps its place, and places for windows with Shift.", sets: &[
        ("colors", "cosmic"), ("corners", "soft"), ("bar_height", "32"), ("bar_desks_look", "numbers"), ("bar_clock", "middle"), ("bar_stats", "off"), ("dock_hide", "never"), ("dock_size", "44"), ("dock_zoom", "off"), ("dock_corner", "off"), ("dock_float", "8"), ("key_overview", "win_tab"), ("zones", "main"),
    ] },
    Template { id: "elementary", name: "elementary", group: Linux, linux: true, about: "A clear bar that is hardly there, the clock in the middle, and a dock that makes way for windows.", sets: &[
        ("accent", "3689E6"), ("color_all", "off"), ("corners", "soft"), ("material", "clear"), ("density", "normal"), ("bar_height", "30"), ("bar_desks", "off"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "48"), ("dock_corner", "off"), ("key_overview", "win_tab"),
    ] },
    Template { id: "xfce", name: "Xfce", group: Linux, linux: false, about: "Light and quick. Menu, windows and desktops in a slim bar at the top, the apps you like in a dock below.", sets: &[
        ("colors", "graphite"), ("corners", "square"), ("motion", "quick"), ("bar_height", "28"), ("bar_windows", "names"), ("bar_desks_look", "numbers"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock_size", "40"), ("dock_zoom", "off"), ("dock_color", "off"), ("launcher_place", "corner"),
    ] },
    Template { id: "hyprland", name: "Hyprland", group: Linux, linux: true, about: "Frosted pieces with numbered desktops, load and music in Catppuccin, four desktops, and quarters for windows.", sets: &[
        ("colors", "catppuccin"), ("material", "frost"), ("font", "Cascadia Code"), ("desk_icons", "on"), ("bar_shape", "pieces"), ("bar_height", "40"), ("bar_desks_look", "numbers"), ("bar_clock", "middle"), ("bar_moves", "on"), ("dock_corner", "off"), ("dock_float", "10"), ("key_overview", "win_tab"), ("zones", "four"), ("desk_limit", "4"),
    ] },
    Template { id: "i3", name: "i3", group: Linux, linux: true, about: "Only what you need for work: numbers, the title of the window, load and time in one flat line. Nothing moves.", sets: &[
        ("accent", "5294C4"), ("color_all", "off"), ("corners", "square"), ("font", "Cascadia Code"), ("motion", "off"), ("desk_icons", "on"), ("bar_edge", "bottom"), ("bar_height", "28"), ("bar_desks_look", "numbers"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "show"), ("dock_edge", "left"), ("dock_size", "32"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("zones", "three"), ("desk_limit", "4"),
    ] },
    Template { id: "bspwm", name: "bspwm", group: Linux, linux: true, about: "Square pieces in Nord, as slim as they get, with numbered desktops, music and load.", sets: &[
        ("colors", "nord"), ("corners", "square"), ("font", "Cascadia Code"), ("motion", "quick"), ("desk_icons", "on"), ("bar_shape", "pieces"), ("bar_height", "34"), ("bar_desks_look", "numbers"), ("bar_clock", "middle"), ("dock_size", "32"), ("dock_zoom", "off"), ("dock_corner", "off"), ("dock_float", "6"), ("zones", "two"), ("desk_limit", "4"),
    ] },
    Template { id: "garuda", name: "Garuda", group: Linux, linux: true, about: "The colourful one: Dracula on frosted glass, a floating bar with music, and a large dock whose icons grow.", sets: &[
        ("colors", "dracula"), ("material", "frost"), ("screen_corners", "10"), ("bar_shape", "float"), ("bar_height", "40"), ("bar_clock", "middle"), ("bar_moves", "on"), ("dock_hide", "never"), ("dock_size", "52"), ("dock_corner", "off"), ("dock_float", "10"), ("key_overview", "win_tab"), ("music_show", "wave"),
    ] },

    Template { id: "cupertino", name: "Cupertino", group: More, linux: false, about: "Frosted glass: a slim bar with the name of the window at the left, and a large floating dock whose icons grow.", sets: &[
        ("material", "frost"), ("solid", "80"), ("density", "normal"), ("screen_corners", "10"), ("bar_height", "30"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "52"), ("dock_corner", "off"), ("dock_float", "8"), ("key_overview", "win_tab"),
    ] },
    Template { id: "eleven", name: "Eleven", group: More, linux: false, about: "Like the taskbar you know: icons in the middle of a frosted bar at the bottom, Start above them.", sets: &[
        ("accent", "4CC2FF"), ("color_all", "off"), ("corners", "soft"), ("material", "frost"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "48"), ("bar_windows", "icons"), ("bar_apps_at", "middle"), ("bar_desks", "off"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "dock"), ("key_overview", "win_tab"),
    ] },
    Template { id: "paper", name: "Paper", group: More, linux: false, about: "Paper with fibres, printed letters and the colours of sand. Beautiful in the light theme.", sets: &[
        ("colors", "sand"), ("corners", "soft"), ("material", "paper"), ("font", "Georgia"), ("density", "roomy"), ("bar_height", "40"), ("bar_stats", "off"), ("dock_float", "6"), ("dock_color", "off"), ("dock_corner", "off"),
    ] },
    Template { id: "terminal", name: "Terminal", group: More, linux: true, about: "Green on black in the letters of a console. Desktops, windows and load in one slim line, no dock.", sets: &[
        ("colors", "phosphor"), ("corners", "square"), ("font", "Cascadia Code"), ("motion", "quick"), ("desk_icons", "on"), ("bar_height", "28"), ("bar_windows", "names"), ("bar_desks_look", "numbers"), ("bar_tray", "show"), ("dock", "off"), ("dock_corner", "off"), ("desk_limit", "4"),
    ] },
    Template { id: "retro", name: "Retro", group: More, linux: false, about: "As it was in the nineties: square, flat, windows with their names, the menu in the corner. Nothing moves.", sets: &[
        ("colors", "graphite"), ("corners", "square"), ("motion", "off"), ("bar_edge", "bottom"), ("bar_height", "32"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"),
    ] },
];
pub fn find(id: &str) -> Option<&'static Template> { TEMPLATES.iter().find(|t| t.id == id) }

/// What a template decides about. The next one puts all of it back first, or parts of the last would stay. Keys and desktops stay as they are.
fn reach() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| { let mut l: Vec<&str> = TEMPLATES.iter().flat_map(|t| t.sets).map(|s| s.0).filter(|k| option(k).is_some_and(|o| o.page != "keys")).collect(); l.sort_unstable(); l.dedup(); l })
}

/// A look somebody saved. `options` are complete, so later defaults don't change it.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Saved { pub name: String, pub options: BTreeMap<String, String>, pub bar_order: Vec<String>, pub seed: u32 }
pub const MOST: usize = 24;
/// Belongs to a saved look. Not what somebody typed, what goes into other programs, or what is not about the look.
fn kept(o: &Opt) -> bool {
    use crate::config::Kind;
    let page = matches!(o.page, "look" | "wall" | "desk" | "bar" | "dock") || matches!(o.key, "launcher_place" | "start_sort" | "key_overview" | "zones" | "corner_tl" | "corner_tr" | "corner_bl" | "corner_br" | "power_page" | "music_show" | "desk_limit");
    page && !matches!(o.kind, Kind::Words(..)) && !matches!(o.key, "look_apps" | "look_consoles" | "look_guest" | "weather" | "weather_unit" | "own_every" | "clock24")
}

impl Config {
    /// Everything about the look as it is now
    pub fn look_now(&self, name: &str) -> Saved { Saved { name: name.into(), options: OPTIONS.iter().filter(|o| kept(o)).map(|o| (o.key.to_string(), self.get(o.key).to_string())).collect(), bar_order: self.bar_order.clone(), seed: self.wall_seed } }
    pub(crate) fn dress(&mut self, t: &Template) {
        for k in reach() { self.put(k, option(k).map_or("", |o| o.normal)); }
        for (k, v) in t.sets { self.put(k, v); }
        self.own_now.clear();
    }
    /// Notes the look before another one is tried. Looking through several templates in a row keeps the first.
    pub(crate) fn note_look(&mut self) { let now = self.look_now(""); if self.look_tried.as_ref() != Some(&now) { self.look_before = Some(now); } }
    pub(crate) fn tried(&mut self) { self.look_tried = Some(self.look_now("")); }
    fn put_on(&mut self, s: &Saved) {
        for o in OPTIONS.iter().filter(|o| kept(o)) { if let Some(v) = s.options.get(o.key).filter(|v| valid(o, v)) { self.put(o.key, v); } }
        (self.bar_order, self.wall_seed, self.own_now) = (s.bar_order.clone(), s.seed, s.name.clone());
    }
    /// For previews
    pub fn wear_like(&mut self, c: &Config) { self.put_on(&c.look_now("")); }
    pub fn wear_own(&mut self, n: usize) { if let Some(s) = self.own.get(n).cloned() { self.note_look(); self.put_on(&s); self.tried(); } }
    /// And with another press forward again
    pub fn look_back(&mut self) { if let Some(b) = self.look_before.take() { let now = Saved { name: self.own_now.clone(), ..self.look_now("") }; self.put_on(&b); self.tried(); self.look_before = Some(now); } }
    /// The same name replaces it. `false`: no name, or there are too many
    pub fn save_look(&mut self, name: &str) -> bool {
        let name: String = name.trim().chars().take(30).collect();
        if name.is_empty() { return false; }
        let s = self.look_now(&name);
        match self.own.iter().position(|o| o.name.to_lowercase() == name.to_lowercase()) { Some(n) => self.own[n] = s, None if self.own.len() < MOST => self.own.push(s), None => return false }
        self.own_now = name;
        true
    }
    /// The one that is worn, and whether something has been changed since
    pub fn own_worn(&self) -> Option<(usize, bool)> { let n = self.own.iter().position(|o| !self.own_now.is_empty() && o.name == self.own_now)?; let (a, b) = (&self.own[n], self.look_now("")); Some((n, a.options.iter().any(|(k, v)| b.options.get(k).is_some_and(|x| x != v)) || a.bar_order != b.bar_order)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Kind;
    fn wears(id: &str) -> Config { let mut c = Config::default(); c.pick("design", id); c }
    #[test]
    fn templates_only_set_what_exists() {
        let Some(Kind::Choice(l)) = option("design").map(|o| &o.kind) else { panic!() };
        assert_eq!(l.to_vec(), TEMPLATES.iter().map(|t| (t.id, t.name)).collect::<Vec<_>>(), "the option names the same ones");
        for (n, t) in TEMPLATES.iter().enumerate() {
            assert!(TEMPLATES[..n].iter().all(|o| o.id != t.id && o.name != t.name));
            for (i, (k, v)) in t.sets.iter().enumerate() {
                assert!(option(k).is_some_and(|o| valid(o, v)), "{} {k} {v}", t.id);
                assert!(t.sets[..i].iter().all(|s| s.0 != *k), "{} {k} twice", t.id);
                assert!(n == 0 || option(k).unwrap().page == "keys" || option(k).unwrap().normal != *v, "{} {k} is the default", t.id);
                assert!(!k.starts_with("wall") && !matches!(*k, "theme" | "weather" | "updates" | "own_text"), "{} {k} is not for a template", t.id);
                assert!(option(k).unwrap().page == "keys" || TEMPLATES[0].sets.iter().any(|s| s.0 == *k), "{k} is missing in the first one");
            }
            // The bar never lies on the dock or on the taskbar of Windows
            let c = wears(t.id);
            assert!(c.clash("bar_edge", c.get("bar_edge")).is_none() && c.linux() == t.linux, "{}", t.id);
            assert!(c.get("bar_edge") == "top" || if c.on("dock") { c.get("dock_edge") != "bottom" } else { c.get("bar_windows") != "off" }, "{} has two things at the bottom", t.id);
            assert!(c.get("bar_edge") == t.sets.iter().find(|s| s.0 == "bar_edge").map_or("top", |s| s.1), "{} was repaired", t.id);
            assert!(c.on("dock") || c.get("bar_windows") != "off", "{} has no place for apps", t.id);
        }
        for (k, v) in TEMPLATES[0].sets { assert_eq!(option(k).unwrap().normal, *v, "{k}"); }
        // Each one is a look of its own
        for a in TEMPLATES { for b in TEMPLATES { if a.id != b.id { let (a, b) = (wears(a.id).look_now(""), wears(b.id).look_now("")); assert!(a.options.iter().filter(|(k, v)| b.options[*k] != **v).count() > 5); } } }
    }
    /// Nothing of the last template stays, and what is not about the look does
    #[test]
    fn one_after_another() {
        for a in TEMPLATES { for b in TEMPLATES {
            let mut c = wears(a.id);
            for (k, v) in [("theme", "light"), ("weather_place", "Oslo"), ("shelf", "on"), ("wall", "moon")] { c.set(k, v); }
            c.pick("design", b.id);
            let fresh = wears(b.id);
            for k in reach() { assert_eq!(c.get(k), fresh.get(k), "{k} of {} after {}", b.id, a.id); }
            assert_eq!(["theme", "weather_place", "shelf", "wall"].map(|k| c.get(k)), ["light", "Oslo", "on", "moon"]);
        } }
    }
    #[test]
    fn reset_goes_back_to_the_template() {
        let mut c = wears("linux");
        c.set("dock_size", "60");
        c.reset("dock");
        c.reset("look");
        assert!(c.linux() && c.get("dock_size") == "32" && c.get("material") == "clear");
        // Start and the panel on their own
        c.set("style", "clean");
        assert!(!c.linux());
        c.pick("design", "gnome");
        assert!(c.linux());
    }
    #[test]
    fn saves_and_brings_back() {
        let mut c = wears("linux");
        for (k, v) in [("dock_size", "60"), ("own_text", "calc.exe"), ("colors", "nord"), ("updates", "on")] { c.pick(k, v); }
        c.bar_order = vec!["tray".into()];
        assert!(!c.save_look("  ") && c.save_look(" Mine ") && c.own.len() == 1 && c.own_worn() == Some((0, false)));
        assert!(!["own_text", "updates", "look_guest", "weather_place"].iter().any(|k| c.own[0].options.contains_key(*k)));
        let mine = c.look_now("");
        // Looking through templates, then back, and forward again
        for id in ["gnome", "plasma", "retro"] { c.pick("design", id); }
        assert!(c.own_worn().is_none() && c.get("own_text") == "calc.exe");
        c.look_back();
        assert!(c.look_now("") == mine);
        c.look_back();
        assert_eq!(c.get("design"), "retro");
        // Something changed in a template: that is what comes back
        c.pick("dock_size", "24");
        c.pick("design", "gnome");
        c.look_back();
        assert_eq!((c.get("design"), c.get("dock_size")), ("retro", "24"));
        c.wear_own(0);
        assert!(c.look_now("") == mine && c.own_worn() == Some((0, false)));
        c.pick("dock_size", "24");
        assert_eq!(c.own_worn(), Some((0, true)));
        assert!(c.save_look("mine") && c.own.len() == 1 && c.own[0].options["dock_size"] == "24", "the same name replaces it");
        // As it is read from the file, also with values that no longer exist
        c.own[0].options.extend([("corners".to_string(), "star".to_string()), ("gone".into(), "x".into())]);
        let mut c: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c.pick("design", "clean");
        c.wear_own(0);
        assert_eq!((c.get("dock_size"), c.get("corners")), ("24", "round"));
        for n in 0..40 { c.save_look(&format!("Look {n}")); }
        assert_eq!(c.own.len(), MOST);
    }
}
