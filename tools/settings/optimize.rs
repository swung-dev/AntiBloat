//! The page Optimize: goals instead of levels, the boost for games, and what else makes a PC faster.
use super::{Act, Settings, State, desktop, kit::Kit, pages::many};
use crate::{config::{self, cfg}, debloat::catalog::{CATALOG, Entry, GOALS}, ui::draw::*};

impl Settings {
    /// Chooses what belongs to a goal, and nothing else
    pub(super) fn aim(&mut self, goal: &'static str) {
        (self.goal, self.extra) = (goal, true);
        for e in CATALOG.entries.iter().filter(|e| self.may(e)).collect::<Vec<_>>() {
            if e.goals.contains(&goal) && self.kept(e).is_none() && !self.taken(e) { self.pick.insert(&e.id); } else if self.state(&e.id) == State::Open { self.pick.remove(e.id.as_str()); }
        }
        self.bring_along();
    }
    /// On this page only the entries of the goal are changed, whatever else is chosen or has come back
    pub(super) fn aimed(&self, e: &Entry) -> bool {
        let here = |e: &Entry| match self.page { "optimize" => e.goals.contains(&self.goal) || e.also.contains(&self.goal), "browsers" => CATALOG.groups[e.group].id == "browser", _ => true };
        here(e) || CATALOG.entries.iter().any(|o| o.with.contains(&e.id) && here(o) && self.pick.contains(o.id.as_str()))
    }
    /// The option of Hyper that belongs to the goal, if it is still off
    pub(super) fn bonus(&self) -> Option<(&'static str, &'static str)> {
        let o = match self.goal { "daily" => ("idle", "Also end programs in the background that nobody needs"), "games" => ("boost", "Also switch on the boost while you play"), "weak" => ("lean", "Also keep Hyper-Suite light: no animations, sound bars or moving wallpaper"), _ => return None };
        (self.page == "optimize" && super::works(o.0) && !cfg().on(o.0)).then_some(o)
    }

    pub(super) fn optimize(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Optimise", "Faster, with fewer programs running. Only what Microsoft documents or what can be measured.");
        let about = GOALS.iter().find(|g| g.0 == self.goal).map_or("", |g| g.2);
        let ha = height(about, text(13.0), w - 40.0);
        let h = 108.0 + ha;
        k.card(rect(x, y, w, h));
        let l = GOALS.map(|g| (g.1, g.0 == self.goal, Act::Aim(g.0)));
        let wide = Kit::picks_wide(&l).min(w - 36.0);
        k.picks(x + 18.0 + wide, y + 16.0, w - 36.0, &l);
        if self.goal == self.suits && wide < w - 190.0 { c.text("Fits this PC", rect(x + w - 138.0, y + 16.0, 120.0, 32.0), text(12.0), t.ash, Align::Right); }
        c.lines(about, rect(x + 20.0, y + 60.0, w - 40.0, ha + 4.0), text(13.0), t.text);
        let left = self.to_make().len();
        c.text(&if !self.ready { super::pages::LOOKING.into() } else if left == 0 { "All done".to_string() } else { format!("{} chosen below", many(left, "change")) }, rect(x + 20.0, y + h - 38.0, w - 40.0, 24.0), medium(13.0), if self.ready && left == 0 { t.good } else { t.strong }, Align::Left);
        y += h + 14.0;
        if !self.ready { return y; }

        for key in ["boost", "boost_apps"] { if let Some(o) = config::option(key).filter(|o| self.shown_here(o)) { y = self.option(k, x, y, w, o); } }
        if cfg().on("boost") && desktop() {
            let s = self.boosted.as_ref().map_or("Nothing yet. After your next game it says here what it did.".into(), |l| format!("Last time: {}, {}. {} stepped back{}.", l.game, many(l.minutes as usize, "minute"), many(l.programs, "program"), if l.power { ", with full power" } else { "" }));
            c.text(&s, rect(x + 18.0, y, w - 36.0, 20.0), text(12.0), t.ash, Align::Left);
            y += 26.0;
        }
        y += 12.0;

        let of = |f: &dyn Fn(&Entry) -> bool| CATALOG.entries.iter().filter(|e| f(e) && self.state(&e.id) != State::NotHere).collect::<Vec<&'static Entry>>();
        let (done, mut todo): (Vec<_>, Vec<_>) = of(&|e| e.goals.contains(&self.goal)).into_iter().partition(|e| self.state(&e.id) == State::Already);
        // What has to do with games comes first there
        todo.sort_by_key(|e| !(self.goal == "games" && CATALOG.groups[e.group].id == "games"));
        if !todo.is_empty() {
            k.say("What changes", x, y, w, bold(15.0), t.strong);
            y += 32.0;
            for e in todo { y += self.entry(k, e, x, y, w) + 6.0; }
        }
        for (id, name, about, l) in [("optimize:done", format!("{} already set", many(done.len(), "change")), "", done), ("optimize:also", "Also possible".into(), "Not chosen for you, because each has a cost or a risk", of(&|e| e.also.contains(&self.goal)))] {
            if l.is_empty() { continue; }
            y += self.fold(k, id, &name, about, (&if about.is_empty() { String::new() } else { l.len().to_string() }, t.ash), x, y, w);
            if self.open.contains(id) { for e in l { y += self.entry(k, e, x, y, w) + 6.0; } }
        }
        y += 14.0;
        k.say("Often helps the most", x, y, w, bold(15.0), t.strong);
        y += 32.0;
        let on = self.startup.iter().filter(|p| p.on).count();
        y += self.door(k, &if on == 0 { "Nothing starts with Windows".into() } else { format!("{} with Windows", if on == 1 { "1 program starts".into() } else { format!("{on} programs start") }) }, "Each one takes memory and time, also while you do not use it", Act::Page("startup"), x, y, w);
        y += self.door(k, "Clean up", "A full drive makes Windows and games slower", Act::Page("clean"), x, y, w);
        if let Some(o) = config::option("lean").filter(|_| desktop()) { y = self.option(k, x, y, w, o); }
        y + 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::catalog::Level, settings::PAGES, ui::win};
    use std::collections::BTreeSet;
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};
    #[test]
    fn goals_and_their_page() {
        crate::monkey::apart("optimize");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 1080, 740), ("dark", 860, 520)] {
            crate::monkey::furnish(true, theme);
            for k in ["boost", "lean"] { config::set_for_test(k, "off"); }
            let style = win::Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None };
            let (me, v) = win::open(Settings::new("optimize", 1.0), style).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            let ids: Vec<&str> = CATALOG.entries.iter().map(|e| e.id.as_str()).collect();
            for (n, id) in ids.into_iter().enumerate() { v.states.insert(id, if n % 9 == 0 { State::Already } else { State::Open }); }
            for id in ["games.dvr", "games.windowed", "games.memory"] { v.states.insert(id, State::Open); }
            // Came back after an update, and has nothing to do with this page
            for id in ["security.uac", "ads.start"] { v.states.insert(id, State::Part); v.pick.insert(id); }
            (v.records, v.suits) = (vec![], "games");
            for f in ["x3d", "lowmem", "xbox", "battery"] { v.facts.insert(f, false); }
            for (goal, ..) in GOALS {
                v.act(Act::Aim(goal));
                let l: BTreeSet<&str> = v.to_make().iter().map(|e| e.id.as_str()).collect();
                assert!(l.len() > 10 && l.iter().all(|i| CATALOG.get(i).unwrap().goals.contains(&goal) || CATALOG.goes_along(i)) && v.to_undo().is_empty(), "{goal}: {l:?}");
                assert!(!v.to_make().iter().any(|e| e.guarded() || !e.danger.is_empty()));
                for at in [0.0, 500.0, 1e6] { v.scroll.jump(at); let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty(), "{goal} {w}: {l:?}"); v.surface.save(&format!("optimize-{goal}-{theme}-{w}-{at}.bmp")); let most = (v.tall - v.h).max(0.0); if v.scroll.now() > most { v.scroll.jump(most); v.paint(); v.surface.save(&format!("optimize-{goal}-{theme}-{w}-end.bmp")); } }
                v.scroll.jump(0.0);
                v.act(Act::Review);
                let l = crate::monkey::smudges(|| v.paint());
                assert!(l.is_empty() && [Act::Apply, Act::Extra].iter().all(|a| v.hots.iter().any(|h| h.1 == *a)), "{l:?}");
                v.surface.save(&format!("optimize-{goal}-{theme}-{w}-review.bmp"));
                v.act(Act::Cancel);
            }
            // A processor with two halves keeps Game Bar's part
            v.act(Act::Aim("games"));
            assert!(v.pick.contains("games.dvr") && v.pick.contains("games.windowed") && !v.pick.contains("games.memory"));
            v.facts.insert("x3d", true);
            v.pick.remove("games.dvr");
            v.act(Act::Aim("games"));
            assert!(!v.pick.contains("games.dvr"));
            // With the switch already on there is nothing to offer
            assert_eq!(v.bonus().map(|b| b.0), Some("boost"));
            config::set_for_test("boost", "on");
            assert!(v.bonus().is_none());
            v.boosted = Some(crate::shell::boost::Last { game: "Some Game".into(), minutes: 42, programs: 31, power: true });
            let l = crate::monkey::smudges(|| v.paint());
            assert!(l.is_empty(), "{l:?}");
            v.surface.save(&format!("optimize-boost-{theme}-{w}.bmp"));
            // What is chosen here does not go along to the debloater
            v.act(Act::Page("debloat"));
            assert!(v.page == "debloat" && v.pick.iter().all(|i| matches!(v.state(i), State::Ours | State::Part)));
            v.choose(Level::Light);
            assert!(v.to_make().iter().all(|e| e.level == Level::Light || v.state(&e.id) == State::Part));
            drop(v);
            win::close(me);
        }
        assert!(PAGES.iter().any(|p| p.0 == "optimize"));
    }
}
