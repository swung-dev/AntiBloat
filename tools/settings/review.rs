//! From the choice to the result: what will change, the work itself, what came of it, and the way back.
use super::{Act, Settings, State, kit::Kit, pages::{before, detail, many, risk, risk_ink, size, tall, when}};
use crate::{debloat::{catalog::{CATALOG, Entry, Step, Way}, engine::News, steps::How}, ui::{draw::*, sign}};

const CARE: &str = "Careful";
const LOST: &str = "Can't be undone";
/// What a change takes away that Windows cannot simply switch on again
pub(super) const APPS: &str = "They go for every account on this PC. Undo brings an app back from Windows, or opens its page in the Microsoft Store if Windows has no copy left. What was saved only inside the app is gone.";
impl Settings {
    /// Steps of an entry that are still to be done here. Apps that are not on this PC are none.
    fn open_steps(&self, e: &'static Entry) -> Vec<&'static Step> { let h = self.how.get(e.id.as_str()); e.steps.iter().enumerate().filter(|(n, _)| h.and_then(|h| h.get(*n)).is_none_or(|h| *h == How::Open)).map(|s| s.1).collect() }
    /// What is about to go and may hold what is saved nowhere else: apps that are here, and parts of Windows that have saved something
    pub(super) fn for_good(&self) -> Vec<&'static str> { self.to_make().into_iter().filter(|e| e.precious() && if e.way() == Way::Exact { self.kept(e).is_some() } else { self.takes_app(e) }).map(|e| e.title.trim_start_matches("Remove ").trim_start_matches("Turn off ")).collect() }
    /// Removes an app that is here
    pub(super) fn takes_app(&self, e: &'static Entry) -> bool { e.way() != Way::Exact && self.open_steps(e).iter().any(|s| !matches!(s, Step::Reg { .. } | Step::Service { .. } | Step::Task(_) | Step::Gone(_))) }

    pub(super) fn reviewing(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let (make, undo) = (self.to_make(), self.to_undo());
        y = self.head(k, x, y, w, "What will change", "Nothing has happened yet. Untick what you want to keep, then press Start. Windows asks for your permission next.");
        // Dangerous entries need a second confirmation
        let red = make.iter().filter(|e| !e.danger.is_empty()).count();
        // Turning off protection needs one more
        let open = make.iter().filter(|e| e.guarded()).count();
        let help = if self.helped { self.help().len() } else { 0 };
        let go = !(make.is_empty() && undo.is_empty() && help == 0) && (red == 0 || self.sure) && (open == 0 || self.unsafe_ok);
        let b = width("Start", medium(13.0)) + 30.0;
        // Apps that may hold something for good are named once more
        let start = if self.for_good().is_empty() { Act::Apply } else { Act::Ask(Box::new(Act::Apply)) };
        if go { k.button("Start", x + w, y, true, start); } else { let r = rect(x + w - b, y, b, 32.0); c.round(r, t.corner.min(9.0), t.card); c.text("Start", r, medium(13.0), t.faint, Align::Center); }
        let left = k.button("Back", x + w - b - 10.0, y, false, Act::Cancel);
        let steps: usize = make.iter().map(|e| self.open_steps(e).len()).sum();
        let mut l = vec![];
        if !make.is_empty() { l.push(format!("{}, {}", many(make.len(), "change"), many(steps, "setting"))); }
        if help > 0 { l.push(super::idle::so_many(help)); }
        if !undo.is_empty() { l.push(format!("{} to undo", undo.len())); }
        c.text(&if l.is_empty() { "Nothing is ticked".into() } else { l.join(", ") }, rect(x + 2.0, y, left - x - 12.0, 32.0), medium(14.0), t.strong, Align::Left);
        y += 46.0;
        if !make.is_empty() {
            let off = self.points == Some(false);
            let about = if off { "System Protection is switched off here, so Windows will not make one. Undo works without it." } else { "A second way back that Windows itself keeps. It takes up to a minute." };
            let room = w - 74.0 - if off { width("Switch it on", medium(13.0)) + 34.0 } else { 0.0 };
            let ha = height(about, text(12.0), room);
            k.card(rect(x, y, w, 38.0 + ha));
            k.tick(x + 16.0, y + 14.0, self.point, Act::Point);
            c.text("Make a Windows restore point first", rect(x + 50.0, y + 9.0, room, 20.0), medium(13.5), t.strong, Align::Left);
            c.lines(about, rect(x + 50.0, y + 29.0, room, ha + 2.0), text(12.0), if off { t.warn } else { t.ash });
            if off { k.button("Switch it on", x + w - 14.0, y + 13.0, false, Act::Points); }
            y += 38.0 + ha + 14.0;
        }
        if let Some((_, name)) = self.bonus() {
            k.tick(x + 16.0, y, self.extra, Act::Extra);
            c.text(name, rect(x + 50.0, y - 6.0, w - 60.0, 32.0), text(13.5), t.text, Align::Left);
            y += 38.0;
        }
        if red > 0 {
            let s = format!("{} can break something you use. Read the red lines below", many(red, "change"));
            let r = rect(x, y, w, if open > 0 { 102.0 } else { 74.0 });
            c.round(r, t.corner.min(12.0), t.bad.a(0.12));
            c.glyph(sign::WARNING, rect(x + 14.0, r.y, 30.0, 40.0), 16.0, t.bad);
            c.text(&s, rect(x + 50.0, r.y + 9.0, w - 70.0, 22.0), medium(13.5), t.strong, Align::Left);
            k.tick(x + 52.0, r.y + 41.0, self.sure, Act::Sure);
            c.text("I have read them and want this anyway", rect(x + 82.0, r.y + 40.0, w - 100.0, 22.0), text(13.0), t.text, Align::Left);
            if open > 0 { k.tick(x + 52.0, r.y + 69.0, self.unsafe_ok, Act::Unsafe); c.text("Turn off protection on this PC, although it isn't recommended", rect(x + 82.0, r.y + 68.0, w - 100.0, 22.0), text(13.0), t.text, Align::Left); }
            y += r.h + 14.0;
        }
        // The list stays as it was when the page was opened, so nothing jumps when a line is switched off
        let all: Vec<&'static Entry> = self.list.iter().filter_map(|id| CATALOG.get(id)).collect();
        let (back, make): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| self.state(&e.id) == State::Ours || self.state(&e.id) == State::Part && undo.iter().any(|u| u.id == e.id));
        let (danger, make): (Vec<_>, Vec<_>) = make.into_iter().partition(|e| !e.danger.is_empty());
        let (lost, make): (Vec<_>, Vec<_>) = make.into_iter().partition(|e| e.way() == Way::Lost);
        let (apps, make): (Vec<_>, Vec<_>) = make.into_iter().partition(|e| self.takes_app(e));
        for (title, about, l) in [(CARE, "", danger), (LOST, "Something in these does not come back with undo. It stands in red.", lost), ("Apps that are removed", APPS, apps), ("Settings", "The old value of each is noted first, and undo restores exactly that.", make), ("Undone", "", back)] {
            if l.is_empty() { continue; }
            k.say(title, x + 2.0, y + 4.0, w, bold(15.0), if title == CARE || title == LOST { t.bad } else { t.strong });
            y += 30.0;
            if !about.is_empty() { y += c.lines(about, rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.ash) + 8.0; }
            for e in l { y += self.planned(k, e, title == "Undone", x, y, w) + 6.0; }
            y += 14.0;
        }
        if self.helped && self.idle_helpers(crate::debloat::catalog::Level::Recommended) > 0 {
            k.say("Services and tasks of other programs", x + 2.0, y + 4.0, w, bold(15.0), t.strong);
            y += 30.0;
            y += c.lines("They run all the time, and nobody on this PC needs them. The programs stay. Undo switches them on again.", rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.ash) + 8.0;
            y = self.helpers(k, false, x, y, w);
        }
        y
    }
    /// One entry of the review: what it does, what one loses, and the box to leave it out
    fn planned(&self, k: &Kit, e: &'static Entry, back: bool, x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        // Belongs to others that are chosen, and goes with the last of them
        let along = CATALOG.goes_along(&e.id);
        let on = self.pick.contains(e.id.as_str()) != back;
        let (id, tw) = (format!("plan:{}", e.id), w - 70.0);
        let (tx, gone) = (x + 52.0, !back && (e.way() == Way::Lost || e.precious()));
        let open = self.open.contains(&id);
        let note = if back || e.loss.is_empty() { String::new() } else { format!("You lose: {}", e.loss) };
        let (ha, hn) = (height(&e.about, text(12.5), tw), if note.is_empty() { 0.0 } else if gone { height(&note, medium(12.5), tw - 20.0) + 2.0 } else { height(&note, text(12.5), tw) + 2.0 });
        let hr = if back || e.danger.is_empty() { 0.0 } else { height(&e.danger, medium(12.5), tw - 20.0) + 3.0 };
        let l: Vec<&Step> = if back { self.records.iter().filter(|r| r.entry == e.id).map(|r| &r.step).collect() } else { self.open_steps(e) };
        // The value of now beside the one it gets, or the one it had before beside the one it has
        let all = if open { detail(e, &l, |s| if back { self.records.iter().find(|r| r.entry == e.id && r.step == *s).map(|r| before(&r.was)).unwrap_or_default() } else { self.old.iter().find(|o| std::ptr::eq(o.0, s)).map(|o| o.1.clone()).unwrap_or_default() }) } else { vec![] };
        let h = 38.0 + ha + hn + hr + 10.0 + if open { 14.0 + tall(&all, tw) + if back { 0.0 } else { e.ends.len() as f32 * 19.0 } } else { 0.0 };
        let rw = width(risk(e), text(12.0)) + 4.0;
        if !k.seen(y, h) { return h; }
        let a = Act::Unfold(id);
        c.round(rect(x, y, w, h), t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
        k.hot(rect(x, y, w, h), a);
        c.text(&e.title, rect(tx, y + 10.0, tw - rw - 10.0, 22.0), medium(14.0), if on { t.strong } else { t.ash }, Align::Left);
        c.lines(&e.about, rect(tx, y + 34.0, tw, ha + 4.0), text(12.5), t.ash);
        if gone && hn > 0.0 { self.alert(k, &note, tx, y + 36.0 + ha, tw, if e.way() == Way::Lost { t.bad } else { t.warn }); } else if hn > 0.0 { c.lines(&note, rect(tx, y + 36.0 + ha, tw, hn + 2.0), text(12.5), t.warn.mix(t.ash, 0.25)); }
        if hr > 0.0 { self.red(k, &e.danger, tx, y + 36.0 + ha + hn, tw); }
        c.text(risk(e), rect(x + w - 18.0 - rw, y + 12.0, rw, 20.0), text(12.0), risk_ink(e, &t), Align::Right);
        // One that goes along with others has no box of its own
        if along { c.glyph(sign::CHECK, rect(x + 18.0, y + 11.0, 20.0, 20.0), 12.0, t.ash); } else { k.tick(x + 18.0, y + 11.0, on, Act::Pick(e.id.clone())); }
        if open {
            self.details(k, e, &all, tx, y + 44.0 + ha + hn + hr, tw, !back);
        }
        h
    }

    pub(super) fn working(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let Some(j) = &self.work else { return y };
        let Some(News::End { made, undone, failed, store, explorer, pc }) = &j.end else {
            if j.asks { return self.head(k, x, y, w, "Windows asks for your permission", "Press Yes in the window of Windows to go on. If you press No, nothing is changed."); }
            // Only the part with administrator rights goes on without this window
            y = self.head(k, x, y, w, "Working", if j.running.is_some() { "You can close this window. The changes will finish on their own." } else { "This takes a moment." });
            let part = j.done as f32 / j.total.max(1) as f32;
            c.round(rect(x, y, w, 6.0), 3.0, t.fold);
            c.round(rect(x, y, (w * part.min(1.0)).max(6.0), 6.0), 3.0, t.accent);
            if j.total > 1 { c.text(&format!("{} of {}", j.done.min(j.total), j.total), rect(x + w - 120.0, y + 18.0, 120.0, 21.0), text(13.0), t.ash, Align::Right); }
            k.say(&j.now, x, y + 18.0, w - 130.0, medium(14.0), t.strong);
            y += 56.0;
            for (good, s) in j.said.iter().rev().take(14) { y += self.said(k, x, y, w, *good, s); }
            return y;
        };
        let mut l = vec![];
        if *made > 0 { l.push(format!("{} changed", many(*made, "setting"))); }
        if *undone > 0 { l.push(format!("{undone} undone")); }
        if j.freed > 0 { l.push(format!("{} freed", size(j.freed))); }
        if let Some((a, b)) = j.count.filter(|c| c.0 > c.1) { l.push(format!("{a} processes before, {b} now")); }
        if *failed > 0 { l.push(format!("{failed} not possible")); }
        if *store > 0 { l.push(format!("{} to get from the Store", many(*store, "app"))); }
        let done = *made + *undone > 0 || j.freed > 0;
        let about = if l.is_empty() { String::new() } else { format!("{}.{}", l.join(", "), if *made + *undone > 0 { " Each change was read back from Windows to make sure." } else { "" }) };
        y = self.head(k, x, y, w, if !done && *store > 0 && *failed == 0 { "One more step for you" } else if !done { "Nothing was changed" } else if *failed + *store > 0 { "Done, with exceptions" } else { "Done" }, &about);
        let mut r = k.button(if self.review { "Back to the list" } else { "Close" }, x + w, y, !(*pc || *explorer || j.again.is_some()), Act::Close) - 10.0;
        if j.again.is_some() { r = k.button("Try again", r, y, true, Act::Retry) - 10.0; }
        if *pc { r = k.button("Restart the PC", r, y, true, Act::Ask(Box::new(Act::Pc))) - 10.0; } else if *explorer { r = k.button("Restart File Explorer", r, y, true, Act::Explorer) - 10.0; }
        // Only what this run has done. Until the journal was read again it is not known.
        if let Some(run) = self.records.last().filter(|n| *made > 0 && n.run >= j.since) { k.button("Undo all of this", r, y, false, Act::Ask(Box::new(Act::UndoRun(run.run.clone())))); }
        y += 44.0;
        if *pc || *explorer { y += c.lines(if *pc { "Some changes need a restart" } else { "Some changes show after File Explorer restarts. Its open windows will close" }, rect(x, y, w, 40.0), text(13.0), t.ash) + 12.0; }
        // The switches of the page Startup are not part of the journal
        if self.records.last().is_some_and(|n| *made > 0 && n.run >= j.since) { y += c.lines("Each change stands under History and undo", rect(x, y, w, 40.0), text(13.0), t.ash) + 14.0; }
        if self.page == "debloat" && *made > 0 { y += self.door(k, "Next: Optimise", "What makes games and a weak PC faster, chosen for this one", Act::Page("optimize"), x, y, w) + 8.0; }
        for f in &j.stores {
            k.card(rect(x, y, w, 50.0));
            c.text(&format!("{} has to come from the Store", if let Some((name, _)) = f.split_once('_') { crate::sys::apps::spaced(name.rsplit('.').next().unwrap_or(name)) } else { "Microsoft Edge".into() }), rect(x + 18.0, y, w - 160.0, 50.0), medium(13.5), t.strong, Align::Left);
            k.button("Open Store", x + w - 10.0, y + 9.0, false, Act::Store(f.clone()));
            y += 56.0;
        }
        for (good, s) in j.said.iter().filter(|s| !s.0).chain(j.said.iter().filter(|s| s.0)) { y += self.said(k, x, y, w, *good, s); }
        y
    }
    /// One line of the result, longer if it has to be. Returns its height.
    fn said(&self, k: &Kit, x: f32, y: f32, w: f32, good: bool, s: &str) -> f32 {
        let h = height(s, text(13.0), w - 30.0).max(18.0) + 10.0;
        if k.seen(y, h) {
            k.c.glyph(if good { sign::CHECK } else { sign::WARNING }, rect(x, y, 22.0, 24.0), 12.5, if good { k.t.good } else { k.t.warn });
            k.c.lines(s, rect(x + 30.0, y + 3.0, w - 30.0, h), text(13.0), k.t.text);
        }
        h
    }

    pub(super) fn history(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "History and undo", "Every change that is in effect. Undo restores the value from before. What another program has changed since then stays as it is, and so do the switches on the page Startup.");
        y = self.story(k, x, y, w);
        if self.records.is_empty() { k.say(if self.ready { "Nothing has been changed yet." } else { super::pages::LOOKING }, x, y, w, text(13.5), t.ash); return y + 30.0; }
        let ids: std::collections::BTreeSet<&str> = self.records.iter().map(|r| r.entry.as_str()).collect();
        let left = k.button("Undo everything", x + w, y, false, Act::Ask(Box::new(Act::UndoAll)));
        c.text(&format!("{}, {}", many(ids.len(), "change"), many(self.records.len(), "setting")), rect(x + 2.0, y, left - x - 12.0, 32.0), medium(14.0), t.strong, Align::Left);
        y += 44.0;
        if ids.iter().filter_map(|i| CATALOG.get(i)).any(|e| e.way() != Way::Exact) { y += c.lines(APPS, rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.ash) + 14.0; }
        let mut runs: Vec<&str> = self.records.iter().map(|r| r.run.as_str()).collect();
        runs.dedup();
        for run in runs.into_iter().rev() {
            let mut ids: Vec<&str> = self.records.iter().filter(|r| r.run == run).map(|r| r.entry.as_str()).collect();
            ids.dedup();
            if k.seen(y, 32.0) {
                k.say(&when(run), x + 2.0, y + 6.0, w - 220.0, bold(14.0), t.strong);
                if ids.len() > 1 { k.button("Undo these", x + w - 9.0, y, false, Act::Ask(Box::new(Act::UndoRun(run.into())))); }
            }
            y += 40.0;
            for id in ids {
                if k.seen(y, 50.0) {
                    let part = self.state(id) == State::Part;
                    k.card(rect(x, y, w, 46.0));
                    let left = k.button("Undo", x + w - 9.0, y + 7.0, false, Act::UndoEntry(id.into()));
                    let n = self.records.iter().filter(|r| r.run == run && r.entry == id).count();
                    let s = if part { "Partly undone".into() } else { many(n, "setting") };
                    let sw = width(&s, text(12.0)) + 4.0;
                    c.text(&s, rect(left - sw - 12.0, y, sw, 46.0), text(12.0), if part { t.warn } else { t.ash }, Align::Right);
                    c.text(CATALOG.title(id), rect(x + 18.0, y, left - sw - x - 40.0, 46.0), medium(13.5), t.strong, Align::Left);
                }
                y += 51.0;
            }
            y += 14.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::{journal::Record, steps::Was}, monkey, settings::Work, ui::{ask, win, win::Style}};
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP}};
    /// A PC on which nothing was done yet and every app is there
    fn untouched(v: &mut Settings) {
        (v.records, v.how, v.points) = (vec![], Default::default(), Some(true));
        v.pick.clear();
        for e in &CATALOG.entries { v.states.insert(&e.id, State::Open); }
    }
    fn look(v: &mut Settings, name: &str) {
        for at in [0.0, 1e6] {
            v.scroll.jump(at); v.paint();
            let most = (v.tall - v.h).max(0.0); if v.scroll.now() > most { v.scroll.jump(most); }
            let l = monkey::smudges(|| v.paint());
            assert!(l.is_empty(), "{name}: {l:?}");
            assert!(v.hots.iter().all(|h| h.0.right() <= v.w + 0.5), "{name}: something sticks out");
            v.surface.save(&format!("{name}{}.bmp", if at > 0.0 { "-end" } else { "" }));
        }
        v.scroll.jump(0.0); v.paint();
    }
    /// The one safe path of the first page: level, list, start, result, undo. And every way out of it.
    #[test]
    fn from_the_first_page_and_back() {
        monkey::apart("safepath");
        for (theme, w, h) in [("dark", 1080, 740), ("light", 860, 520), ("dark", 640, 360)] {
            monkey::furnish(true, theme);
            let (me, v) = win::open(Settings::new("home", 1.0), Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: h }, owner: None }).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            untouched(&mut v);
            for f in ["tamper", "xbox", "printer", "onedrive"] { v.facts.insert(f, false); }
            look(&mut v, &format!("path-1-home-{theme}-{w}"));
            let has = |v: &Settings, a: &Act| v.hots.iter().any(|h| h.1 == *a);
            // The safe level is chosen by itself
            assert!(has(&v, &Act::Plan(crate::debloat::catalog::Level::Light)), "{w}");
            v.act(Act::Plan(crate::debloat::catalog::Level::Light));
            assert!(v.review && v.page == "home" && v.to_make().iter().all(|e| e.danger.is_empty() && !e.guarded()) && v.to_make().len() > 10);
            look(&mut v, &format!("path-2-review-{theme}-{w}"));
            assert!(has(&v, &Act::Apply) && has(&v, &Act::Point) && v.point, "a restore point is offered and ticked");
            // Each line can be left out, and stays where it is
            let (n, id) = (v.list.len(), v.list[0].to_string());
            v.act(Act::Pick(id.clone()));
            assert!(v.list.len() == n && !v.to_make().iter().any(|e| e.id == id));
            v.act(Act::Unfold(format!("plan:{id}")));
            // Risk, Windows versions and the value of now stand beside the new one
            let (h, l) = (v.h, { v.h = 3000.0; v.surface.size(w, 3000); let l = monkey::texts(|| v.paint()); v.resize(); l });
            assert!(v.h == h && l.iter().any(|t| t.2 == "Low risk") && l.iter().any(|t| t.2.contains(" risk. Level ") && t.2.contains("For Windows ")) && l.iter().any(|t| t.2.contains(" = ") && t.2.contains(", now ")), "{:?}", l.iter().map(|t| &t.2).filter(|s| s.contains(" = ")).collect::<Vec<_>>());
            look(&mut v, &format!("path-2-open-{theme}-{w}"));
            for id in v.list.clone() { if v.pick.contains(id) { v.act(Act::Pick(id.into())); } }
            v.paint();
            assert!(!has(&v, &Act::Apply), "with nothing chosen there is nothing to start");
            v.act(Act::Cancel);
            assert!(!v.review && v.page == "home");
            // Windows asks, and somebody says no
            v.act(Act::Plan(crate::debloat::catalog::Level::Light));
            v.begin(Default::default());
            look(&mut v, &format!("path-3-asks-{theme}-{w}"));
            assert!(!has(&v, &Act::Retry) && !has(&v, &Act::Close));
            v.hear_told(crate::settings::read::Told::Began(Err("Permission was declined in the Windows prompt. Nothing was changed.".into())));
            look(&mut v, &format!("path-4-no-{theme}-{w}"));
            assert!(has(&v, &Act::Retry) && has(&v, &Act::Close));
            v.act(Act::Close);
            assert!(v.review && !v.to_make().is_empty(), "back to the list, and nothing of the choice is lost");
            // Halfway through
            let long = "Tasks that collect usage data: Windows did not keep the change, because the settings of a company say something else about it and come back every ninety minutes";
            v.work = Some(Work { total: 80, done: 31, now: "Suggestions in Start".into(), said: vec![(true, "Restore point made".into()), (false, long.into())], ..Work::default() });
            look(&mut v, &format!("path-5-works-{theme}-{w}"));
            // Done, with something that did not work
            v.review = false;
            let e = CATALOG.get("ads.start").unwrap();
            v.records = vec![Record { n: 1, run: "2026-12-27 15:23:13".into(), entry: e.id.clone(), step: e.steps[0].clone(), was: Was::Reg { value: None, made: None } }];
            let end = |pc| Some(News::End { made: 62, undone: 2, failed: 1, store: 1, explorer: true, pc });
            v.work = Some(Work { since: "2026-12-27 15:23:00".into(), said: vec![(true, "Suggestions in Start".into()), (false, long.into())], count: Some((212, 188)), end: end(true), stores: vec!["Microsoft.BingWeather_8wekyb3d8bbwe".into()], ..Work::default() });
            look(&mut v, &format!("path-6-done-{theme}-{w}"));
            let undo = Act::UndoRun("2026-12-27 15:23:13".into());
            assert!(has(&v, &Act::Ask(Box::new(undo.clone()))) && !has(&v, &undo), "one press only asks");
            assert!(has(&v, &Act::Ask(Box::new(Act::Pc))) && !has(&v, &Act::Pc));
            let says = |v: &mut Settings| monkey::texts(|| v.paint()).iter().any(|t| t.2.contains("stands under History"));
            assert!(says(&mut v));
            // An app that has to come from the Store is no change that was made
            assert!(monkey::texts(|| v.paint()).iter().any(|t| t.2.contains("2 undone, ") && t.2.contains("1 app to get from the Store")));
            // The journal was not read again yet, or it was a switch of the page Startup: the last run in it is an older one
            v.work.as_mut().unwrap().since = "2026-12-27 15:30:00".into();
            assert!(!says(&mut v));
            assert!(!v.hots.iter().any(|h| matches!(&h.1, Act::Ask(a) if matches!(**a, Act::UndoRun(_)))), "never the run before");
            v.work = Some(Work { freed: 700 << 20, end: Some(News::End { made: 0, undone: 0, failed: 0, store: 0, explorer: false, pc: false }), ..Work::default() });
            let l = monkey::texts(|| v.paint());
            assert!(!l.iter().any(|t| t.2.contains("read back")), "a clean-up is not read back");
            drop(v);
            win::close(me);
        }
    }
    /// Ticked by hand, an app that may hold something for good is named before the start, and that it goes for everybody
    #[test]
    fn names_what_is_gone_for_good() {
        monkey::apart("forgood");
        monkey::furnish(true, "dark");
        let mut v = Settings::sized_for_test("debloat", 1080.0, 900.0);
        untouched(&mut v);
        for f in ["tamper", "xbox", "printer", "onedrive"] { v.facts.insert(f, false); }
        let start = |v: &mut Settings| { v.act(Act::Review); v.paint(); [Act::Apply, Act::Ask(Box::new(Act::Apply))].map(|a| v.hots.iter().any(|h| h.1 == a)) };
        v.act(Act::Pick("ads.start".into()));
        assert_eq!(start(&mut v), [true, false], "nothing is asked for a setting");
        v.act(Act::Cancel);
        let e = CATALOG.get("apps.clipchamp").unwrap();
        assert!(e.precious());
        v.act(Act::Pick(e.id.clone()));
        assert_eq!(start(&mut v), [false, true]);
        assert!(monkey::texts(|| v.paint()).iter().any(|t| t.2.starts_with("You lose: ") && t.2.contains(&e.loss)), "the loss stands in the review");
        v.surface.save("forgood.bmp");
        let _ = ask::asked();
        v.act(Act::Ask(Box::new(Act::Apply)));
        let title = &ask::asked()[0];
        let (asked, text, verb) = v.question(&Act::Apply);
        assert!(*title == asked && text.contains("Clipchamp") && text.contains("every account") && verb == "Remove" && v.work.is_none(), "{title} {text}");
        // Left out again, there is nothing to ask
        v.act(Act::Pick(e.id.clone()));
        v.paint();
        assert!(v.hots.iter().any(|h| h.1 == Act::Apply));
        v.act(Act::Cancel);
        // Recall is no app, and asks only where it has saved something. Levels leave it alone then.
        for (saved, want) in [(false, [true, false]), (true, [false, true])] {
            v.facts.insert("recall", saved);
            v.pick.clear();
            v.choose(crate::debloat::catalog::Level::Recommended);
            assert_eq!(v.pick.contains("ai.recall"), !saved);
            v.pick = ["ai.recall"].into();
            assert_eq!(start(&mut v), want);
            v.act(Act::Cancel);
        }
        v.pick = ["ai.recall"].into();
        assert_eq!(v.question(&Act::Apply).0, "Remove Recall for good?");
    }
    #[test]
    fn times_as_this_pc_writes_them() {
        let (a, now) = (when("2026-03-03 09:05:44"), when(&crate::stamp()));
        assert!(a.contains("2026") && a.contains("05") && !a.contains("2026-03-03") && now.starts_with("Today"), "{a} | {now}");
        for odd in ["", "x", "2026-99-99 99:99:99", "2026-12-12"] { assert_eq!(when(odd), odd); }
    }
    /// Undo of one entry, of one run and of everything, and what is said about apps
    #[test]
    fn history_takes_back_in_three_sizes() {
        monkey::apart("undopage");
        for (theme, w) in [("dark", 1080), ("light", 640)] {
            monkey::furnish(true, theme);
            let (me, v) = win::open(Settings::new("history", 1.0), Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 900 }, owner: None }).unwrap();
            let mut v = v.borrow_mut();
            v.me = me;
            v.resize();
            untouched(&mut v);
            let r = |n: u32, run: &str, id: &str| Record { n, run: run.into(), entry: id.into(), step: CATALOG.get(id).unwrap().steps[0].clone(), was: Was::Reg { value: None, made: None } };
            let (a, b) = ("2026-12-27 15:23:13", "2026-12-30 09:01:44");
            v.records = vec![r(1, a, "ads.start"), r(2, a, "ads.tips"), r(3, a, "privacy.telemetry"), r(4, b, "services.search")];
            for id in ["ads.start", "ads.tips", "privacy.telemetry", "services.search"] { v.states.insert(CATALOG.get(id).unwrap().id.as_str(), State::Ours); }
            look(&mut v, &format!("undo-{theme}-{w}"));
            let asks = |v: &Settings, a: Act| v.hots.iter().any(|h| h.1 == Act::Ask(Box::new(a.clone())));
            assert!(asks(&v, Act::UndoAll) && asks(&v, Act::UndoRun(a.into())) && v.hots.iter().filter(|h| matches!(h.1, Act::UndoEntry(_))).count() == 4);
            assert!(!asks(&v, Act::UndoRun(b.into())), "a run of one entry has that one button");
            assert!(!monkey::texts(|| v.paint()).iter().any(|t| t.2 == APPS));
            v.records.push(r(5, b, "ai.copilot"));
            assert!(monkey::texts(|| v.paint()).iter().any(|t| t.2 == APPS), "an app may have to come from the Store");
            drop(v);
            win::close(me);
        }
    }
}
