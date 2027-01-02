//! Scenes: look, volume, apps and window positions under one name. Leaving a scene restores what it changed, except for later changes by the user.
use super::{answers, arrange::{self, Spot}, live, sh, timers, vpn};
use crate::{config::{self, OPTIONS, cfg}, sys::{audio, mullvad, windows::Window}, ui::win};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::BTreeMap, time::{Duration, Instant}};
use windows::Win32::Foundation::HWND;

/// `None` and empty: unchanged
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Scene {
    pub name: String, /** Start time in minutes after midnight */ pub at: Option<u32>,
    pub look: BTreeMap<String, String>, pub seed: Option<u32>, /** Percent */ pub volume: Option<u32>, pub awake: Option<bool>, /** Location, or "off" */ pub vpn: Option<String>,
    /// App ids and positions of all windows
    pub apps: Vec<String>, pub spots: Vec<Spot>,
}
pub const PARTS: [(&str, &str); 5] = [("look", "Look"), ("volume", "Volume"), ("awake", "Stay awake"), ("vpn", "VPN"), ("apps", "Open apps")];
impl Scene {
    pub fn has(&self, part: &str) -> bool { match part { "look" => !self.look.is_empty(), "volume" => self.volume.is_some(), "awake" => self.awake.is_some(), "vpn" => self.vpn.is_some(), _ => !self.apps.is_empty() } }
    pub fn says(&self) -> String {
        let mut l: Vec<String> = vec![];
        if let Some(c) = self.look.get("colors") { l.push(format!("{}, {}", crate::ui::themes::find(c).name, self.look.get("theme").map_or("", |t| t.as_str()))); }
        if let Some(v) = self.volume { l.push(format!("volume {v}%")); }
        if self.awake == Some(true) { l.push("stays awake".into()); }
        if let Some(v) = &self.vpn { l.push(if v == "off" { "VPN off".into() } else { format!("VPN {v}") }); }
        match self.apps.len() { 0 => {} 1 => l.push("1 app".into()), n => l.push(format!("{n} apps in their places")) }
        if l.is_empty() { "Nothing yet. Press what belongs to it".into() } else { l.join("  \u{B7}  ") }
    }
}
/// Options that belong to the look
fn looks(key: &str, page: &str) -> bool { matches!(page, "look" | "wall") && !matches!(key, "look_apps" | "design" | "style") || matches!(key, "bar" | "dock" | "bar_hide" | "dock_hide") }
fn capture(s: &mut Scene, part: &str, on: bool) {
    let c = cfg();
    match part {
        "look" => { s.look = if on { OPTIONS.iter().filter(|o| looks(o.key, o.page)).map(|o| (o.key.to_string(), c.get(o.key).to_string())).collect() } else { BTreeMap::new() }; s.seed = on.then_some(c.wall_seed); }
        "volume" => s.volume = if on { audio::level().map(|v| (v.0 * 100.0).round() as u32) } else { None },
        "awake" => s.awake = on.then_some(true),
        "vpn" => s.vpn = if on { place() } else { None },
        _ => {
            let (list, wins) = sh(|x| (x.apps.clone(), x.windows.clone()));
            s.apps = if on { let mut l: Vec<String> = wins.iter().map(|w| super::app_id(w, &list)).filter(|i| !i.is_empty()).collect(); l.sort(); l.dedup(); l } else { vec![] };
            s.spots = if on { arrange::look(&wins) } else { vec![] };
        }
    }
}
/// `None`: no Mullvad
fn place() -> Option<String> { let v = mullvad::now()?; Some(if v.stand == mullvad::Stand::Off { "off".into() } else { cfg().vpn_last.first().cloned().unwrap_or("off".into()) }) }
fn travel(to: &str) { if to == "off" { vpn::switch(false) } else { vpn::travel(to) } }

thread_local!(/** Positions for windows that are about to open, with a deadline */ static WAITS: RefCell<Option<(Vec<Spot>, Instant)>> = const { RefCell::new(None) });

pub fn begin(name: &str) {
    if cfg().scene_now.is_some() { end(); }
    let Some(s) = cfg().scenes.iter().find(|s| s.name == name).cloned() else { return };
    // State to return to. Apps aren't closed again, there may be unsaved work.
    let mut was = Scene { name: s.name.clone(), ..Default::default() };
    for p in ["look", "volume", "vpn"] { if s.has(p) { capture(&mut was, p, true); } }
    was.awake = s.awake.map(|_| timers::is_awake());
    config::change(|c| { for (k, v) in &s.look { c.set(k, v); } if let Some(n) = s.seed { c.wall_seed = n; } c.scene_now = Some((s.clone(), was)); });
    if let Some(v) = s.volume { audio::set(v as f32 / 100.0); }
    if s.awake == Some(true) && !timers::is_awake() { timers::awake(Some(Some(0))); }
    if let Some(v) = &s.vpn && place().as_ref() != Some(v) { travel(v); }
    let (list, wins) = sh(|x| (x.apps.clone(), x.windows.clone()));
    let open: Vec<String> = wins.iter().map(|w| super::app_id(w, &list)).collect();
    arrange::back(&wins, &s.spots);
    let new: Vec<&String> = s.apps.iter().filter(|a| !open.contains(a)).collect();
    if !new.is_empty() { WAITS.set(Some((s.spots.clone(), Instant::now() + Duration::from_secs(25)))); for a in new { if !crate::DRY { super::begin_app(a); } } }
    said(&s.name, "\u{E81E}");
}
pub fn end() {
    let Some((s, was)) = cfg().scene_now.clone() else { return };
    config::change(|c| {
        for (k, v) in &s.look { if c.get(k) == v && let Some(o) = was.look.get(k) { c.set(k, o); } }
        if s.seed == Some(c.wall_seed) && let Some(n) = was.seed { c.wall_seed = n; }
        c.scene_now = None;
    });
    if let (Some(a), Some(b), Some(now)) = (s.volume, was.volume, audio::level()) && ((now.0 * 100.0).round() as u32).abs_diff(a) <= 1 { audio::set(b as f32 / 100.0); }
    if s.awake == Some(true) && was.awake == Some(false) && timers::is_awake() { timers::awake(Some(None)); }
    if let (Some(a), Some(b)) = (&s.vpn, &was.vpn) && a != b && place().as_ref() == Some(a) { travel(b); }
    WAITS.set(None);
    said(&format!("{} is over", s.name), "\u{E81E}");
}
fn said(s: &str, sign: &'static str) {
    if !crate::DRY { win::post(sh(|s| s.hub), super::RELOAD, 0, 0); }
    live::say(live::News { rank: 3, sign, text: s.into(), ms: 3500, part: None, ink: live::Ink::Plain, act: None });
    renew();
}
pub fn renew() { use windows::{Win32::UI::WindowsAndMessaging::*, core::w}; if !crate::DRY && let Ok(h) = unsafe { FindWindowW(w!("Hyper.Settings"), None) } { win::post(h, crate::settings::RENEW, 0, 0); } }
/// From the settings process. `w`: 0 start, 1 leave, 2+: toggle a part. `l`: index.
pub fn tell(w: usize, l: isize) {
    config::reload();
    let Some(name) = cfg().scenes.get(l as usize).map(|s| s.name.clone()) else {
        if w == 1 { end(); }
        return;
    };
    match w {
        0 => begin(&name), 1 => end(),
        n => if let Some((p, _)) = PARTS.get(n - 2) { let mut s = cfg().scenes[l as usize].clone(); let on = !s.has(p); capture(&mut s, p, on); config::change(|c| if let Some(x) = c.scenes.iter_mut().find(|x| x.name == name) { *x = s; }); renew(); },
    }
}
/// Whether `at` lies after `was` and not after `now`, in minutes of the day. After a longer pause only this minute counts.
fn due(at: u32, was: u32, now: u32) -> bool { let gone = (now + 1440 - was % 1440) % 1440; (now + 1440 - at) % 1440 < if (1..=5).contains(&gone) { gone } else { 1 } }
/// Scheduled start, once. A busy PC can miss a minute.
pub fn minute(now: u32) {
    thread_local!(static LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) });
    let was = LAST.replace(now);
    if was == now { return; }
    let c = cfg();
    if let Some(s) = c.scenes.iter().find(|s| s.at.is_some_and(|a| due(a.min(1439), if was == u32::MAX { now + 1439 } else { was }, now))) && c.scene_now.as_ref().is_none_or(|n| n.0.name != s.name) { let n = s.name.clone(); begin(&n); }
}
/// Places new windows by rule or scene
pub fn meet(new: &[Window]) {
    let c = cfg();
    let wait = WAITS.with_borrow_mut(|w| { if w.as_ref().is_some_and(|x| x.1 < Instant::now()) { *w = None; } w.as_ref().map(|x| x.0.clone()) });
    for w in new {
        let rule = c.rules.iter().find(|r| r.exe == w.exe);
        if let Some(s) = rule.and_then(|r| r.at.as_ref()).filter(|s| seen(s)) { arrange::back(std::slice::from_ref(w), &[Spot { exe: w.exe.clone(), ..s.clone() }]); }
        else if let Some(l) = &wait { arrange::back(std::slice::from_ref(w), l); }
        if rule.is_some_and(|r| r.top) { on_top(w.h, true); }
    }
}
/// Its centre is on a connected monitor
fn seen(s: &Spot) -> bool { let (x, y) = ((s.at[0] + s.at[2]) / 2, (s.at[1] + s.at[3]) / 2); win::screens().iter().any(|m| x >= m.all.left && x < m.all.right && y >= m.all.top && y < m.all.bottom) }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Rule { pub exe: String, pub at: Option<Spot>, pub top: bool }
pub fn on_top(h: isize, on: bool) { use windows::Win32::UI::WindowsAndMessaging::*; if !crate::DRY { unsafe { let _ = SetWindowPos(HWND(h as _), Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); } } }
fn change(exe: &str, f: impl FnOnce(&mut Rule)) { config::change(|c| { let mut r = c.rules.iter().position(|r| r.exe == exe).map(|n| c.rules.remove(n)).unwrap_or(Rule { exe: exe.into(), ..Default::default() }); f(&mut r); if r.at.is_some() || r.top { c.rules.push(r); } }); }
/// Entries for the app menu
pub fn lines(w: &Window) -> Vec<super::menu::Item> {
    use super::menu::item;
    if w.exe.is_empty() { return vec![]; }
    let r = cfg().rules.iter().find(|r| r.exe == w.exe).cloned().unwrap_or_default();
    let (a, b) = (w.clone(), w.clone());
    let place = if r.at.is_some() { item(crate::ui::sign::UNPIN, "Forget its place", move || change(&a.exe, |r| r.at = None)) } else { item("\u{E707}", "Always open it here", move || { let s = arrange::look(std::slice::from_ref(&a)).pop(); change(&a.exe, |r| r.at = s.map(|s| Spot { title: String::new(), how: s.how.min(1), ..s })); }) };
    let top = item("\u{E70E}", if r.top { "Not on top any more" } else { "Always on top" }, move || { let on = !cfg().rules.iter().any(|r| r.exe == b.exe && r.top); on_top(b.h, on); change(&b.exe, |r| r.top = on); });
    vec![place, top]
}
pub fn deeds(q: &str) -> Vec<(u32, String, String, answers::Deed)> {
    let c = cfg();
    let mut l = vec![];
    for s in &c.scenes { let n = super::search::score(&s.name, q).max(super::search::score(&format!("Scene {}", s.name), q)); if n > 0 { l.push((n, format!("Scene: {}", s.name), s.says(), answers::Deed::Scene(s.name.clone()))); } }
    if let Some((s, _)) = &c.scene_now && super::search::score(&format!("Leave the scene {}", s.name), q) > 0 { l.push((900, format!("Leave the scene {}", s.name), "Puts back what it has changed".into(), answers::Deed::SceneEnd)); }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wear(k: &str, v: &str) { config::set_for_test(k, v); }
    #[test]
    fn there_and_back_except_what_was_changed() {
        crate::monkey::apart("scenes");
        crate::monkey::furnish(true, "dark");
        for (k, v) in [("colors", "nord"), ("theme", "dark"), ("dock", "off"), ("corners", "square")] { wear(k, v); }
        let mut s = Scene { name: "Work".into(), at: Some(540), ..Default::default() };
        capture(&mut s, "look", true);
        assert!(s.has("look") && !s.look.contains_key("design") && !s.look.contains_key("own_text") && s.says().starts_with("Nord, dark"));
        for (k, v) in [("colors", "rose"), ("theme", "light"), ("dock", "on"), ("corners", "round")] { wear(k, v); }
        config::change(|c| c.scenes = vec![s]);
        begin("nobody knows this");
        assert!(cfg().scene_now.is_none());
        minute(541);
        assert!(cfg().scene_now.is_none());
        minute(540);
        assert_eq!((cfg().get("colors"), cfg().get("theme"), cfg().get("dock"), cfg().get("corners")), ("nord", "dark", "off", "square"));
        wear("colors", "ember");
        end();
        assert_eq!((cfg().get("colors"), cfg().get("theme"), cfg().get("dock"), cfg().get("corners")), ("ember", "light", "on", "round"));
        assert!(cfg().scene_now.is_none());
        config::change(|c| { let mut b = c.scenes[0].clone(); b.name = "Night".into(); b.look.insert("colors".into(), "forest".into()); c.scenes.push(b); });
        begin("Work"); begin("Night");
        assert_eq!(cfg().get("colors"), "forest");
        end();
        assert_eq!((cfg().get("colors"), cfg().get("theme")), ("ember", "light"));
    }
    #[test]
    fn a_missed_minute_is_made_up_for() {
        for (at, was, now, yes) in [(540, 539, 540, true), (540, 538, 541, true), (540, 540, 541, false), (540, 300, 541, false), (540, 300, 540, true), (1439, 1438, 1, true), (0, 1438, 1, true), (2, 1438, 1, false), (540, 541, 540, true)] { assert_eq!(due(at, was, now), yes, "{at} {was} {now}"); }
    }
    #[test]
    fn rules_for_programs() {
        crate::monkey::apart("rules");
        change("a.exe", |r| r.top = true);
        change("a.exe", |r| r.at = Some(Spot { at: [0, 0, 100, 100], ..Default::default() }));
        change("b.exe", |r| r.top = true);
        assert_eq!(cfg().rules.len(), 2);
        change("a.exe", |r| r.top = false);
        change("a.exe", |r| r.at = None);
        assert_eq!(cfg().rules.iter().map(|r| r.exe.as_str()).collect::<Vec<_>>(), ["b.exe"], "an empty rule goes away");
        assert!(!seen(&Spot { at: [900_000, 0, 900_100, 100], ..Default::default() }));
        meet(&[Window { h: 1, title: "x".into(), app: String::new(), exe: "b.exe".into() }]);
    }
}
