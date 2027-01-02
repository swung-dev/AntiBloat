//! Whole looks: the ones that come with the program and the ones somebody saves.
use crate::config::{Config, OPTIONS, Opt, option, valid};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `linux`: Start as a page and a panel with pages. Otherwise Start as a list and a panel under the clock.
pub struct Template { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub linux: bool, pub sets: &'static [(&'static str, &'static str)] }
impl Template {
    /// Brings a wallpaper, see `ui::scenery`
    pub fn scene(&self) -> bool { self.id == "win11" }
}

/// What a template decides about. The next one puts all of it back first, or parts of the last would stay.
/// Never light or dark, anything that goes online, or what somebody typed. The wallpaper is separate.
const DECIDES: &[&str] = &["style", "colors", "colors_from", "accent", "color_all", "corners", "material", "solid", "font", "icon_style", "screen_corners", "density", "motion", "desk_icons", "bar", "bar_edge", "bar_shape", "bar_hide", "bar_windows", "bar_apps_at", "bar_start", "bar_height", "bar_title", "bar_media", "bar_moves", "bar_stats", "bar_tray", "bar_status", "bar_clock", "clock_date", "dock", "dock_edge", "dock_align", "dock_long", "dock_hide", "dock_size", "dock_start", "dock_zoom", "dock_color", "dock_bin", "dock_labels", "dock_corner", "dock_float", "launcher_place", "key_overview", "zones", "corner_tl", "music_show"];
/// Only what differs from the defaults
pub const TEMPLATES: &[Template] = &[
    Template { id: "linux", name: "WinLix", linux: true, about: "Linux on Windows: a clear bar with music and load, code letters, no icons. The dock and its corner stay away until you need them.", sets: &[
        ("material", "clear"), ("font", "Cascadia Code"), ("desk_icons", "on"), ("bar_tray", "off"), ("bar_status", "off"), ("bar_moves", "on"), ("dock_size", "32"), ("music_show", "ring"), ("key_find", "ctrl_e"), ("key_panel", "alt_space")
    ] },
    Template { id: "win11", name: "Windows 11", linux: false, about: "Icons in the middle of a frosted bar, Start above them, soft corners, nothing on the desktop.", sets: &[
        ("colors", "win11"), ("material", "frost"), ("solid", "85"), ("corners", "soft"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "48"), ("bar_windows", "icons"), ("bar_apps_at", "middle"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "dock"), ("desk_icons", "on"), ("key_overview", "win_tab")
    ] },
];
pub fn find(id: &str) -> Option<&'static Template> { TEMPLATES.iter().find(|t| t.id == id) }

/// A look somebody saved. `options` are complete, so later defaults don't change it.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Saved { pub name: String, pub options: BTreeMap<String, String>, pub bar_order: Vec<String>, pub seed: u32 }
pub const MOST: usize = 24;
/// Belongs to a saved look. Not what somebody typed, what goes into other programs, or what is not about the look.
fn kept(o: &Opt) -> bool {
    use crate::config::Kind;
    let page = matches!(o.page, "look" | "wall" | "desk" | "bar" | "dock") || matches!(o.key, "launcher_place" | "start_sort" | "key_overview" | "zones" | "corner_tl" | "corner_tr" | "corner_bl" | "corner_br" | "power_page" | "music_show");
    page && !matches!(o.kind, Kind::Words(..)) && !matches!(o.key, "look_apps" | "look_consoles" | "wall_template" | "weather" | "weather_unit" | "own_every" | "clock24")
}

/// Start and panel of a template that no longer exists
fn was_kind(id: &str) -> &'static str { if ["linux", "islands", "glass", "side", "bare", "gnome", "ubuntu", "pop", "elementary", "hyprland", "i3", "bspwm", "garuda", "terminal", "c64", "tube", "irix", "win8", "kali", "chromeos"].contains(&id) { "linux" } else { "clean" } }

impl Config {
    /// Everything about the look as it is now
    pub fn look_now(&self, name: &str) -> Saved { Saved { name: name.into(), options: OPTIONS.iter().filter(|o| kept(o)).map(|o| (o.key.to_string(), self.get(o.key).to_string())).collect(), bar_order: self.bar_order.clone(), seed: self.wall_seed } }
    pub(crate) fn dress(&mut self, t: &Template) {
        for k in DECIDES { self.put(k, option(k).map_or("", |o| o.normal)); }
        for (k, v) in t.sets { self.put(k, v); }
        self.own_now.clear();
        // Its wallpaper, and the way back to the one from before
        if t.scene() && self.on("wall_template") { self.scene_on(); } else { self.scene_off(); }
    }
    /// The wallpaper that is asked for. One of a template that has none, for example from a scene: the user's own
    pub fn wall_kind(&self) -> &str { match self.get("wall") { "template" if !find(self.get("design")).is_some_and(Template::scene) => "own", w => w } }
    fn scene_on(&mut self) {
        if self.get("wall") != "template" { self.wall_before = Some((self.get("wall").into(), self.get("wall_auto").into())); }
        self.put("wall", "template");
        self.put("wall_auto", "off");
    }
    pub(crate) fn scene_off(&mut self) {
        if self.get("wall") != "template" { return; }
        let (wall, auto) = self.wall_before.take().unwrap_or(("own".into(), "off".into()));
        self.put("wall", &wall);
        self.put("wall_auto", &auto);
    }
    /// Templates that no longer exist
    pub(crate) fn mend(&mut self) {
        // Until 1.0 there were only two pointers
        if let Some(ink) = match self.said("pointers").as_str() { "white" => Some("FFFFFF"), "black" => Some("101012"), _ => None } { self.put("pointers", "arrow"); self.put("pointer_ink", ink); }
        if !self.old() && !self.chosen("design") { return; }
        let id = if self.chosen("design") { self.said("design") } else { "clean".into() };
        if find(&id).is_some() { return; }
        // 1.25 had whole systems, and what they were made of is gone. "frame" was one of those options.
        if self.chosen("frame") {
            let to = if ["c64", "tube", "irix", "gnome", "ubuntu", "elementary", "hyprland", "i3", "kali"].contains(&id.as_str()) { "linux" } else { "win11" };
            return self.set("design", to);
        }
        // Up to 1.24 all of it is still there: the look stays, and is kept under a name
        if self.get("style") == "template" { self.put("style", was_kind(&id)); }
        self.put("design", "linux");
        if self.own_now.is_empty() { self.save_look("My look before 1.26"); }
    }
    /// Notes the look before another one is tried. Looking through several templates in a row keeps the first.
    pub(crate) fn note_look(&mut self) { let now = self.look_now(""); if self.look_tried.as_ref() != Some(&now) { self.look_before = Some(now); } }
    pub(crate) fn tried(&mut self) { self.look_tried = Some(self.look_now("")); }
    fn put_on(&mut self, s: &Saved) {
        let before = (self.get("wall").to_string(), self.get("wall_auto").to_string());
        // One from an older version does not know every option: as it was then, and that is the default
        for o in OPTIONS.iter().filter(|o| kept(o)) { self.put(o.key, s.options.get(o.key).filter(|v| valid(o, v)).map_or(o.normal, |v| v)); }
        if let Some(id) = s.options.get("design").filter(|id| find(id).is_none()) && self.get("style") == "template" { self.put("style", was_kind(id)); }
        (self.bar_order, self.wall_seed, self.own_now) = (s.bar_order.clone(), s.seed, s.name.clone());
        if self.get("wall") == "template" && before.0 != "template" { self.wall_before = Some(before); }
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
                assert!(option(k).unwrap().normal != *v || option(k).unwrap().page == "keys", "{} {k} is the default", t.id);
                assert!(!k.starts_with("wall") && !matches!(*k, "theme" | "weather" | "updates" | "own_text"), "{} {k} is not for a template", t.id);
                assert!(option(k).unwrap().page == "keys" || DECIDES.contains(k), "{k} would stay in the next one");
            }
            // The bar never lies on the dock or on the taskbar of Windows
            let c = wears(t.id);
            assert!(c.clash("bar_edge", c.get("bar_edge")).is_none() && c.linux() == t.linux, "{}", t.id);
            assert!(c.get("bar_edge") == "top" || if c.on("dock") { c.get("dock_edge") != "bottom" } else { c.get("bar_windows") != "off" }, "{} has two things at the bottom", t.id);
            assert!(c.get("bar_edge") == t.sets.iter().find(|s| s.0 == "bar_edge").map_or("top", |s| s.1), "{} was repaired", t.id);
            assert!(c.on("dock") || c.get("bar_windows") != "off", "{} has no place for apps", t.id);
        }
        assert!(DECIDES.iter().all(|k| option(k).is_some_and(kept)), "a saved look keeps all of it");
        // Each one is a look of its own
        for a in TEMPLATES { for b in TEMPLATES { if a.id != b.id { let (x, y) = (wears(a.id).look_now(""), wears(b.id).look_now("")); assert!(x.options.iter().filter(|(k, v)| y.options[*k] != **v).count() > 5, "{} is nearly {}", a.id, b.id); } } }
    }
    /// Nothing of the last template stays, and what is not about the look does
    #[test]
    fn one_after_another() {
        for a in TEMPLATES { for b in TEMPLATES {
            let mut c = wears(a.id);
            for (k, v) in [("theme", "light"), ("weather_place", "Oslo"), ("shelf", "on")] { c.set(k, v); }
            c.pick("design", b.id);
            let fresh = wears(b.id);
            for k in DECIDES { assert_eq!(c.get(k), fresh.get(k), "{k} of {} after {}", b.id, a.id); }
            assert_eq!(["theme", "weather_place", "shelf"].map(|k| c.get(k)), ["light", "Oslo", "on"]);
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
        c.pick("design", "win11");
        assert!(!c.linux());
        c.pick("design", "linux");
        assert!(c.linux());
    }
    #[test]
    fn saves_and_brings_back() {
        let mut c = wears("linux");
        for (k, v) in [("dock_size", "60"), ("own_text", "calc.exe"), ("colors", "nord"), ("updates", "on")] { c.pick(k, v); }
        c.bar_order = vec!["tray".into()];
        assert!(!c.save_look("  ") && c.save_look(" Mine ") && c.own.len() == 1 && c.own_worn() == Some((0, false)));
        assert!(!["own_text", "updates", "weather_place"].iter().any(|k| c.own[0].options.contains_key(*k)));
        let mine = c.look_now("");
        // Looking through templates, then back, and forward again
        for id in ["win11", "linux", "win11"] { c.pick("design", id); }
        assert!(c.own_worn().is_none() && c.get("own_text") == "calc.exe");
        c.look_back();
        assert!(c.look_now("") == mine);
        c.look_back();
        assert_eq!(c.get("design"), "win11");
        // Something changed in a template: that is what comes back
        c.pick("dock_size", "24");
        c.pick("design", "linux");
        c.look_back();
        assert_eq!((c.get("design"), c.get("dock_size")), ("win11", "24"));
        c.wear_own(0);
        assert!(c.look_now("") == mine && c.own_worn() == Some((0, false)));
        c.pick("dock_size", "24");
        assert_eq!(c.own_worn(), Some((0, true)));
        assert!(c.save_look("mine") && c.own.len() == 1 && c.own[0].options["dock_size"] == "24", "the same name replaces it");
        // As it is read from the file, also with values that no longer exist
        c.own[0].options.extend([("corners".to_string(), "star".to_string()), ("gone".into(), "x".into())]);
        let mut c: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c.pick("design", "win11");
        c.wear_own(0);
        assert_eq!((c.get("dock_size"), c.get("corners")), ("24", "round"));
        c.own.truncate(1);
        for n in 0..40 { c.save_look(&format!("Look {n}")); }
        assert_eq!(c.own.len(), MOST);
    }
    /// A template brings its picture, and the one from before comes back
    #[test]
    fn wallpaper_comes_back() {
        let mut c = Config::default();
        for (k, v) in [("wall", "picked"), ("wall_auto", "on")] { c.set(k, v); }
        c.pick("design", "win11");
        assert_eq!((c.get("wall"), c.on("wall_auto")), ("template", false));
        assert!(c.save_look("Mine"));
        c.pick("design", "linux");
        assert_eq!((c.get("wall"), c.on("wall_auto"), &c.wall_before), ("picked", true, &None));
        // Also through one that is saved, and with Go back
        c.wear_own(0);
        assert_eq!(c.get("wall"), "template");
        c.pick("design", "linux");
        assert_eq!(c.get("wall"), "picked");
        c.pick("dock_size", "44");
        c.pick("design", "win11");
        c.look_back();
        assert_eq!((c.get("wall"), c.on("wall_auto"), c.get("dock_size")), ("picked", true, "44"));
        c.look_back();
        assert_eq!((c.get("wall"), c.get("design")), ("template", "win11"));
        c.pick("design", "linux");
        assert_eq!((c.get("wall"), c.on("wall_auto")), ("picked", true));
        // Chosen while a template is worn: stays
        c.pick("design", "win11");
        c.set("wall", "moon");
        c.pick("design", "linux");
        assert_eq!(c.get("wall"), "moon");
        // Nothing black if the template has no picture
        c.set("wall", "template");
        assert_eq!(c.wall_kind(), "own");
        c.set("design", "win11");
        assert_eq!(c.wall_kind(), "template");
        c.set("design", "linux");
        c.set("wall", "moon");
        // Switched off
        c.set("wall_template", "off");
        c.pick("design", "win11");
        assert_eq!(c.get("wall"), "moon");
    }
    /// The systems of 1.25 are gone with all they were made of. Nobody is left with a half of one, and the wallpaper from before is still known.
    #[test]
    fn systems_make_way() {
        for (id, to) in [("temple", "win11"), ("xp", "win11"), ("macos", "win11"), ("hyprland", "linux"), ("tube", "linux")] {
            let old = serde_json::json!({ "options": { "design": id, "style": "template", "frame": "text", "font": "Hyper Tall", "colors": id, "corners": "square", "bar_height": "28", "dock_edge": "right", "wall": "template", "wall_auto": "off", "theme": "light", "own_text": "calc.exe" }, "wall_before": ["picked", "on"] });
            let mut c: Config = serde_json::from_value(old).unwrap();
            c.mend();
            let (mut now, mut want) = (c.look_now(""), wears(to).look_now(""));
            for l in [&mut now, &mut want] { for k in ["wall", "wall_auto"] { l.options.remove(k); } }
            assert_eq!(now, Saved { options: want.options.into_iter().chain([("theme".to_string(), "light".to_string())]).collect(), ..want }, "{id}");
            assert_eq!((c.get("wall"), c.get("own_text")), (if to == "win11" { "template" } else { "picked" }, "calc.exe"), "{id}");
            c.pick("design", "linux");
            assert_eq!((c.get("wall"), c.on("wall_auto")), ("picked", true), "{id}");
        }
    }
    /// Files from before 1.25: nothing may look different, whatever was worn
    #[test]
    fn old_templates_stay_as_they_were() {
        for (id, linux) in [("clean", false), ("gnome", true), ("retro", false), ("islands", true), ("linux", true)] {
            let old = serde_json::json!({ "options": { "design": id, "dock_size": "44", "bar_height": "34" } });
            let mut c: Config = serde_json::from_value(old).unwrap();
            c.mend();
            assert_eq!((c.linux(), c.get("dock_size"), c.get("bar_height"), c.get("wall")), (linux, "44", "34", "own"), "{id}");
            assert_eq!(c.own.len(), find(id).is_none() as usize, "{id}");
            let again = c.clone();
            c.mend();
            // One that was saved then, put on over something quite different
            let mut o = Config::default();
            o.pick("design", "win11");
            o.own = vec![Saved { name: "Old".into(), options: [("design", id), ("style", "template"), ("dock_size", "44"), ("wall", "own")].map(|(k, v)| (k.to_string(), v.to_string())).into(), ..Default::default() }];
            o.wear_own(0);
            assert_eq!((o.linux(), o.get("dock_size"), o.get("material"), o.get("bar_edge"), o.get("wall"), o.get("colors")), (linux, "44", "solid", "top", "own", "plain"), "{id}");
            assert!(c.own == again.own && c.get("design") == again.get("design"), "only once");
        }
    }
}
