//! The page Browsers: what each one brings along that nobody asked for, in one place.
use super::{Act, Settings, State, kit::Kit, pages::{many, size}};
use crate::{debloat::{browsers::{ALL, Browser}, catalog::{CATALOG, Entry, Level}}, sys::procs, ui::draw::*};

const DEPTHS: [(Level, &str, &str); 3] = [
    (Level::Recommended, "Recommended", "No offers, no AI, no usage data, and nothing runs after you close the browser."),
    (Level::Strong, "Strong", "Also tabs you do not look at give their memory back, and News, Rewards, Talk and VPN offers go."),
    (Level::Max, "Maximum", "Also small extras, such as the wallet, the menu on selected text and the search in pictures."),
];
fn of(b: &Browser) -> impl Iterator<Item = &'static Entry> { let id = format!("{}.", b.id); CATALOG.entries.iter().filter(move |e| e.id.starts_with(&id) && !CATALOG.goes_along(&e.id)) }

impl Settings {
    /// Chooses up to a level, only among the browsers
    pub(super) fn browse_to(&mut self, l: Level) {
        self.depth = l;
        for e in ALL.iter().flat_map(of).filter(|e| self.may(e)).collect::<Vec<_>>() {
            if e.level <= l && self.kept(e).is_none() { self.pick.insert(&e.id); } else if self.state(&e.id) == State::Open { self.pick.remove(e.id.as_str()); }
        }
        self.bring_along();
    }
    /// All or nothing of one browser, as far as the level goes
    pub(super) fn browse_one(&mut self, id: &str) {
        let Some(b) = ALL.iter().find(|b| b.id == id) else { return };
        let mut l: Vec<&'static Entry> = of(b).filter(|e| self.may(e) && matches!(self.state(&e.id), State::Open | State::Part)).collect();
        if l.iter().any(|e| self.pick.contains(e.id.as_str())) { for e in l { self.pick.remove(e.id.as_str()); } } else { l.retain(|e| e.level <= self.depth && self.kept(e).is_none()); self.pick.extend(l.iter().map(|e| e.id.as_str())); }
        self.bring_along();
    }
    /// What others need is chosen with them, and goes with the last of them
    pub(super) fn bring_along(&mut self) {
        for d in CATALOG.entries.iter().filter(|e| CATALOG.goes_along(&e.id)) {
            let needed = CATALOG.entries.iter().any(|e| e.with.contains(&d.id) && self.pick.contains(e.id.as_str()));
            if needed && self.may(d) { self.pick.insert(&d.id); } else if !needed { self.pick.remove(d.id.as_str()); }
        }
    }
    /// Browsers that lost their secure DNS because an earlier version set policies without it
    pub(super) fn broken(&self) -> Vec<&'static Entry> {
        let set = |e: &Entry| matches!(self.state(&e.id), State::Ours | State::Part | State::Already);
        CATALOG.entries.iter().filter(|d| CATALOG.goes_along(&d.id) && self.state(&d.id) == State::Open && !self.locked(d) && CATALOG.entries.iter().any(|e| e.with.contains(&d.id) && set(e))).collect()
    }
    /// A line above the page, with the button that repairs it
    pub(super) fn repair(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let l = self.broken();
        if l.is_empty() { return y; }
        let names: Vec<&str> = l.iter().filter_map(|e| crate::debloat::browsers::of(&e.id)).map(|b| b.name).collect();
        self.notice(k, x, y, w, &format!("{} secure DNS off, because policies are set for {} that say nothing about it. This gives you back what you had.", if names.len() == 1 { format!("{} has switched", names[0]) } else { format!("{} have switched", names.join(" and ")) }, if names.len() == 1 { "it" } else { "them" }), ("Repair", Act::Mend))
    }
    pub(super) fn count_browsers(&self) -> Vec<(usize, u64)> { if crate::DRY { return vec![(12, 1_420 << 20), (0, 0), (9, 870 << 20), (0, 0)]; } let l = procs::Lister::default().read(); ALL.iter().map(|b| b.runs(&l)).collect() }

    pub(super) fn browsers(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Browsers", "Offers, AI and background work of the browsers you have. Pages, passwords, bookmarks and extensions are not touched. Your secure DNS stays as you set it.");
        let here: Vec<(usize, &Browser)> = ALL.iter().enumerate().filter(|b| of(b.1).any(|e| self.state(&e.id) != State::NotHere)).collect();
        if here.is_empty() { k.say("None of these is here: Edge, Chrome, Brave, Firefox.", x, y, w, text(13.5), t.ash); return y + 30.0; }
        y = self.repair(k, x, y, w);
        let about = DEPTHS.iter().find(|d| d.0 == self.depth).map_or("", |d| d.2);
        let ha = height(about, text(13.0), w - 40.0);
        k.card(rect(x, y, w, 74.0 + ha));
        let l = DEPTHS.map(|d| (d.1, d.0 == self.depth, Act::Browse(d.0)));
        k.picks(x + 18.0 + Kit::picks_wide(&l).min(w - 36.0), y + 16.0, w - 36.0, &l);
        c.lines(about, rect(x + 20.0, y + 58.0, w - 40.0, ha + 4.0), text(13.0), t.text);
        y += 74.0 + ha + 14.0;
        for (n, b) in here {
            let l: Vec<&'static Entry> = of(b).filter(|e| self.state(&e.id) != State::NotHere).collect();
            let open = |e: &&&'static Entry| matches!(self.state(&e.id), State::Open | State::Part);
            let (chosen, left) = (l.iter().filter(open).filter(|e| self.pick.contains(e.id.as_str())).count(), l.iter().filter(open).filter(|e| e.level <= self.depth && self.kept(e).is_none() && self.may(e)).count());
            let runs = match self.running.get(n) { Some((p, m)) if *p > 0 => format!("{} now, with {} of memory", many(*p, "process").replace("processs", "processes"), size(*m)), _ => "Closed".into() };
            let say = if chosen > 0 { (format!("{chosen} chosen"), t.strong) } else if left > 0 { (format!("{left} left"), t.ash) } else { ("Clean".to_string(), t.good) };
            let id = format!("browser:{}", b.id);
            let can = chosen > 0 || left > 0;
            y += self.fold_at(k, &id, b.name, &runs, (&say.0, say.1), if can { 56.0 } else { 18.0 }, x, y, w);
            if can { k.tick(x + 18.0, y - 45.0, chosen > 0, Act::BrowseOne(b.id)); }
            if self.open.contains(&id) { for e in l { y += self.entry(k, e, x, y, w) + 6.0; } y += 10.0; }
        }
        y += 4.0 + c.lines("A browser says \"managed by your organisation\" as soon as one of these is set. That is how it tells you that a setting comes from Windows and not from its own page. Nobody else can see or change anything through it.", rect(x + 2.0, y + 4.0, w.min(700.0), 80.0), text(12.0), t.ash);
        y + 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::{journal::Record, steps::Was}, ui::win};
    use std::collections::BTreeSet;
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};
    #[test]
    fn browsers_and_their_page() {
        crate::monkey::apart("browsers");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 1080, 740), ("dark", 860, 520)] {
            crate::monkey::furnish(true, theme);
            let style = win::Style { class: "AntiBloat.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Settings::new("browsers", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            (v.records, v.pick) = (vec![], BTreeSet::new());
            for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); }
            for f in ["bravewallet", "braverewards"] { v.facts.insert(f, false); }
            let ids = |v: &Settings| v.to_make().iter().map(|e| e.id.as_str()).collect::<BTreeSet<_>>();
            for d in DEPTHS { v.act(Act::Browse(d.0)); let l = ids(&v); assert!(["edge.dns", "chrome.dns", "firefox.dns", "chrome.ai"].iter().all(|i| l.contains(i)) && l.iter().all(|i| CATALOG.groups[CATALOG.get(i).unwrap().group].id == "browser") && l.contains("brave.wallet") == (d.0 == Level::Max) && !l.contains("brave.tor"), "{l:?}"); }
            v.act(Act::Browse(Level::Recommended));
            v.open.insert("browser:brave".into());
            v.paint();
            v.surface.save(&format!("browsers-plain-{theme}-{w}.bmp"));
            v.open.clear();
            v.act(Act::Browse(Level::Max));
            // With the last entry of a browser its secure DNS goes as well
            v.act(Act::BrowseOne("chrome"));
            assert!(!ids(&v).iter().any(|i| i.starts_with("chrome.")) && ids(&v).contains("edge.dns"));
            v.act(Act::Pick("chrome.data".into()));
            assert!(ids(&v).contains("chrome.dns"));
            // A wallet in use is left alone
            v.facts.insert("bravewallet", true);
            v.pick.remove("brave.wallet");
            v.act(Act::Browse(Level::Max));
            assert!(!ids(&v).contains("brave.wallet"));
            // An earlier version has set policies without the one for secure DNS
            assert!(v.broken().is_empty());
            v.states.insert("chrome.ai", State::Ours);
            v.records = vec![Record { n: 1, run: "2026-12-27 15:23:13".into(), entry: "chrome.ai".into(), step: CATALOG.get("chrome.ai").unwrap().steps[0].clone(), was: Was::Reg { value: None, made: None } }];
            v.states.insert("edge.ads", State::Already);
            assert_eq!(v.broken().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["edge.dns", "chrome.dns"]);
            for shut in [true, false] {
                if !shut { for b in &ALL { v.open.insert(format!("browser:{}", b.id)); } }
                for at in [0.0, 700.0, 1e6] {
                    v.scroll.jump(at); v.paint();
                    let most = (v.tall - v.h).max(0.0); if v.scroll.now() > most { v.scroll.jump(most); }
                    let l = crate::monkey::smudges(|| v.paint());
                    assert!(l.is_empty(), "{w}: {l:?}");
                    v.surface.save(&format!("browsers-{theme}-{w}-{}-{at}.bmp", if shut { "shut" } else { "open" }));
                }
                v.scroll.jump(0.0); v.paint();
            }
            assert!(v.hots.iter().any(|h| h.1 == Act::Mend));
            v.act(Act::Review);
            let l = crate::monkey::smudges(|| v.paint());
            assert!(l.is_empty() && v.hots.iter().any(|h| h.1 == Act::Apply), "{l:?}");
            drop(v);
            win::close(me);
        }
    }
}
