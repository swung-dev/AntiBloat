//! What the pages know about this PC. All of it is read on threads: on a slow disk it can take seconds, and the window goes on answering.
use super::{SOON, Settings, State, TOLD, desktop, pc};
use crate::{config::{self, cfg}, debloat::{allow, browsers, catalog::{CATALOG, Step}, engine::{News, Running}, facts::{self, Facts}, helpers::{self, Helper}, journal::{self, Record}, measure::{self, Numbers}, packages, rights::Right, special, startup, steps::{self, How, Whom}}, sys::{self, composer::{self, Cost}, idle::{Behind, Ended}, media::Pixels, procs, reg::{self, Root}}, ui::{draw::Image, win}};
use std::collections::BTreeMap;
use windows::Win32::{Foundation::HWND, System::Com::{COINIT, COINIT_MULTITHREADED, CoInitializeEx}};

/// The state of this PC, for all pages that take something out of Windows
pub(super) struct Seen { facts: Facts, how: BTreeMap<&'static str, Vec<How>>, records: Vec<Record>, startup: Vec<startup::Program>, now: Numbers, first: Numbers, points: Option<bool>, suits: &'static str, boosted: Option<crate::shell::boost::Last>, helpers: Vec<Helper> }
/// An answer from a thread
pub(super) enum Told {
    Seen(Box<Seen>), Startup(Vec<startup::Program>, Option<String>), Behind(Vec<Behind>, Vec<Ended>), /** Whether a file became the mouse pointer, or why not */ Pointer(Result<bool, String>), Browsers(Vec<(usize, u64)>), Follow(Vec<sys::follow::App>), Rights(Vec<Right>, Option<String>), Guard((allow::Stand, usize, bool)),
    /** What the steps of a review find now */ Old(Vec<(&'static Step, String)>), /** File of the wallpaper, and the picture unless it is shown already */ Wall(Option<(String, Option<Pixels>)>), /** The engine works, or why it does not */ Began(Result<Running, String>),
    /** An app of the Store, what came of it, and all that are left */ Removed(String, Result<(), String>, Vec<super::Installed>), /** This program was installed, or why not */ Installed(Result<(), String>), /** What a picture costs, and how many a second the screen can show */ Drawn(Option<Cost>, u32), Renewed(Result<(), String>, Option<Cost>, u32),
}
fn see() -> Seen {
    let (apps, startup) = (packages::of(""), startup::list());
    Seen {
        facts: facts::look(), how: CATALOG.entries.iter().map(|e| (e.id.as_str(), e.steps.iter().map(|s| steps::how(s, &Whom(None), &apps)).collect())).collect(), records: journal::standing(),
        now: measure::quick(startup.iter().filter(|s| s.on).count() as u32), first: measure::first(), startup,
        // 0 when System Protection is switched off for every drive
        points: reg::dword(Root::Machine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore", "RPSessionInterval").map(|v| v != 0), suits: facts::goal(), boosted: crate::shell::boost::last(),
        #[cfg(test)] helpers: helpers::stand_in(), #[cfg(not(test))] helpers: helpers::list(),
    }
}

/// How well Windows draws the screen, see `sys::composer`
#[derive(Default)]
pub(super) struct Drawing { pub cost: Option<Cost>, /** Before it was refreshed */ pub before: Option<Cost>, pub hz: u32, /** 1 it is measured, 2 it is refreshed */ pub busy: u8, /** Good news or bad news */ pub said: Option<(bool, String)> }
/// In a word, and whether that is fine. The part of one processor core it would take at the full rate of the screen: a fresh one needs less than a tenth, a clogged one more than all of it.
pub(super) fn means(c: Cost, hz: u32) -> (&'static str, bool) { match c.ms * hz.max(1) as f32 / 1000.0 { p if p < 0.25 => ("Smooth", true), p if p < 0.5 => ("Slower than usual", false), _ => ("Slow", false) } }

impl Settings {
    /// Asks something on a thread, and hears the answer in `hear_told`. Tests wait for it.
    pub(super) fn ask(&mut self, f: impl FnOnce() -> Told + Send + 'static) {
        self.ask_as(COINIT_MULTITHREADED, f);
    }
    /// `how`: the shell of Windows wants an apartment of its own
    pub(super) fn ask_as(&mut self, how: COINIT, f: impl FnOnce() -> Told + Send + 'static) {
        self.waits += 1;
        if crate::DRY { let t = f(); return self.hear_told(t); }
        let me = self.me.0 as isize;
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, how); } win::post(HWND(me as _), TOLD, Box::into_raw(Box::new(f())) as usize, 0); });
    }
    pub(super) fn read(&mut self) {
        if std::mem::replace(&mut self.reading, true) { return; }
        self.ask(|| Told::Seen(Box::new(see())));
    }
    pub(super) fn hear_told(&mut self, t: Told) {
        self.waits = self.waits.saturating_sub(1);
        match t {
            Told::Seen(s) => self.take(*s),
            Told::Startup(l, bad) => { (self.startup, self.note) = (l, bad); self.now.startup = self.startup.iter().filter(|s| s.on).count() as u32; }
            Told::Behind(l, ended) => (self.behind, self.gone_by_itself) = (l, ended),
            Told::Pointer(r) => self.pointer_told(r),
            Told::Browsers(l) => self.running = l,
            Told::Follow(l) => self.follow = l,
            Told::Rights(l, bad) => { self.rights = l; self.note = bad; }
            Told::Guard(g) => self.guard = g,
            Told::Old(l) => self.old = l,
            Told::Wall(None) => self.shown = None,
            Told::Wall(Some((f, p))) => if let Some(p) = p { self.shown = Some((f, std::rc::Rc::new(Image::new(p.w, p.h, p.data)))); } else if self.shown.as_ref().is_none_or(|s| s.0 != f) { self.shown = None; },
            Told::Began(r) => if let Some(w) = &mut self.work {
                w.asks = false;
                match r {
                    Ok(r) => { (w.running, w.again) = (Some(r), None); w.now = "Starting".into(); win::timer(self.me, super::WORK, 150); }
                    Err(e) => { w.said.push((false, e)); w.end = Some(News::End { made: 0, undone: 0, failed: 0, store: 0, explorer: false, pc: false }); }
                }
            },
            Told::Removed(name, r, l) => { self.installed = Some(l); self.note = Some(match r { Ok(()) => format!("{name} is gone. It can be installed again from the Microsoft Store"), Err(e) => format!("{name} could not be removed: {e}") }); }
            Told::Installed(Ok(())) => return win::close(self.me),
            Told::Installed(Err(e)) => { crate::log(&format!("install: {e}")); self.work = Some(super::Work::not(e)); }
            Told::Drawn(c, hz) => { let d = &mut self.drawing; (d.cost, d.hz, d.busy) = (c, hz, 0); d.said = c.is_none().then(|| (false, "Windows shows no pictures right now, so there is nothing to measure.".into())); }
            Told::Renewed(r, c, hz) => {
                let d = &mut self.drawing;
                d.busy = 0;
                match r { Ok(()) => { (d.before, d.cost, d.hz) = (d.cost, c, hz); d.said = Some((true, "The screen is refreshed".into())); } Err(e) => d.said = Some((false, e)) }
            }
        }
        self.paint();
    }
    fn take(&mut self, s: Seen) {
        (self.facts, self.records, self.startup, self.now, self.first, self.points, self.boosted, self.reading) = (s.facts, s.records, s.startup, s.now, s.first, s.points, s.boosted, false);
        if !self.ready { self.goal = s.suits; }
        self.suits = s.suits;
        // What nobody needs is ticked when it is found, and a tick that somebody has taken away stays away
        let known: std::collections::BTreeSet<String> = std::mem::replace(&mut self.helpers, s.helpers).into_iter().map(|h| h.id).collect();
        self.helping.retain(|id| self.helpers.iter().any(|h| h.id == *id));
        self.helping.extend(self.helpers.iter().filter(|h| h.need == helpers::Need::Nobody && !known.contains(&h.id)).map(|h| h.id.clone()));
        let anew = !std::mem::replace(&mut self.ready, true) | std::mem::take(&mut self.anew);
        let was = std::mem::take(&mut self.states);
        if anew { self.pick.clear(); }
        (self.how, self.returned) = (s.how, 0);
        let mut other = false;
        for e in &CATALOG.entries {
            let mine = |s: &Step| self.records.iter().any(|r| r.entry == e.id && r.step == *s);
            let Some(h) = self.how.get_mut(e.id.as_str()) else { continue };
            for (s, h) in e.steps.iter().zip(h.iter_mut()) { if let Step::Special(n) = s && *h == How::Open && special::waits(n) && mine(s) { *h = How::Done; } }
            let has = |x: How| h.contains(&x);
            let here = e.build <= facts::build() && e.needs.iter().all(|n| self.facts.get(n.as_str()) == Some(&true));
            let ours = self.records.iter().any(|r| r.entry == e.id);
            // A newer version may add steps to an entry. That doesn't count as "came back".
            self.returned += e.steps.iter().zip(h.iter()).any(|(s, h)| *h == How::Open && mine(s)) as usize;
            let s = if !here || !(has(How::Open) || has(How::Done)) && !ours { State::NotHere } else if has(How::Open) { if ours { State::Part } else { State::Open } } else if ours { State::Ours } else { State::Already };
            self.states.insert(&e.id, s);
            // What was chosen by hand stays, unless this entry has changed
            if !anew && was.get(e.id.as_str()) == Some(&s) { continue; }
            other = true;
            if matches!(s, State::Ours | State::Part) { self.pick.insert(&e.id); } else { self.pick.remove(e.id.as_str()); }
        }
        self.bring_along();
        if anew || other { match self.page { "optimize" => self.aim(self.goal), "browsers" => self.browse_to(self.depth), _ => {} } }
    }
    /// Chosen is what is done already, and nothing else
    pub(super) fn settle(&mut self) {
        self.pick = self.states.iter().filter(|s| matches!(s.1, State::Ours | State::Part)).map(|s| *s.0).collect();
        self.bring_along();
    }
    /// A moment after something was started: what is true now
    pub(super) fn soon(&mut self) {
        win::stop(self.me, SOON);
        if self.tiny { return; }
        // Another process works on it
        if self.page == "link" && matches!(sys::spicetify::told(), Some(Ok(_))) { win::timer(self.me, SOON, 1000); }
        if self.shell_due > 0 {
            self.shell_due -= 1;
            if cfg().on("desktop") == win::hub().is_invalid() { win::timer(self.me, SOON, 700); } else { self.shell_due = 0; }
        }
        self.paint();
    }
    /// The values that the review is about to change
    pub(super) fn look_at_old(&mut self) {
        let l: Vec<&'static Step> = self.list.iter().filter_map(|id| CATALOG.get(id)).flat_map(|e| &e.steps).collect();
        self.ask(move || { let apps = packages::of(""); Told::Old(l.into_iter().filter_map(|s| Some((s, super::pages::before(&steps::was(s, &Whom(None), &apps)?)))).map(|(s, w)| (s, w.replacen("was", "now", 1))).collect()) });
    }
    pub(super) fn look_at_guard(&mut self) { self.ask(|| Told::Guard((allow::stand(), crate::waiting::many(), crate::install::installed()))); }
    pub(super) fn count_browsers(&mut self) {
        self.ask(|| { if crate::DRY { return Told::Browsers(vec![(12, 1_420 << 20), (0, 0), (9, 870 << 20), (0, 0)]); } let l = procs::Lister::default().read(); Told::Browsers(browsers::ALL.iter().map(|b| b.runs(&l)).collect()) });
    }

    pub(super) fn measure_drawing(&mut self) {
        if self.drawing.busy > 0 { return; }
        self.drawing.busy = 1;
        self.ask(|| if crate::DRY { Told::Drawn(Some(Cost { ms: 0.5, pictures: 144.0 }), 144) } else { Told::Drawn(composer::measure(), pc::rate()) });
    }
    pub(super) fn renew_drawing(&mut self) {
        if self.drawing.busy > 0 { return; }
        self.drawing.busy = 2;
        self.ask(|| { let r = composer::renew(); let c = r.as_ref().ok().and_then(|()| composer::measure()); Told::Renewed(r, c, pc::rate()) });
    }
    /// The log, and everything that was noted about what somebody uses and opens. Settings, own texts and scenes stay.
    pub(super) fn forget(&mut self) {
        crate::tasks::history::forget();
        if desktop() { win::post(win::hub(), crate::shell::USED, 1, 0); }
        let bad = ["log.txt", "log.old.txt", "usage.json", "idle.json", "boost-last.json"].iter().filter(|f| std::fs::remove_file(config::home().join(f)).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)).count();
        config::change(|c| {
            for l in [&mut c.recent, &mut c.runs, &mut c.vpn_last, &mut c.emoji, &mut c.tabs, &mut c.fetch_left] { l.clear(); }
            (c.picked, c.notepad.folder) = (None, None);
            c.picks.clear(); c.folders.clear(); c.arranged.clear();
            // Programs and places of a scene are what it is made of. The titles of its windows are not needed.
            for s in c.scenes.iter_mut().chain(c.scene_now.iter_mut().flat_map(|(a, b)| [a, b])) { for p in &mut s.spots { p.title.clear(); } }
        });
        (self.boosted, self.gone_by_itself) = (None, vec![]);
        self.announce();
        self.note = Some(if bad == 0 { "It is gone".into() } else { "Some of it is in use. Close the other windows of Hyper-Suite and try again".to_string() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Act;
    #[test]
    fn a_clogged_screen_is_told_from_a_smooth_one() {
        // Both were measured on the same screen of 144 Hz: after 75 hours, and with a fresh dwm
        for (ms, pictures, hz, want) in [(10.0, 66.0, 144, "Slow"), (0.5, 144.0, 144, "Smooth"), (2.0, 60.0, 60, "Smooth"), (6.0, 58.0, 60, "Slower than usual"), (12.0, 40.0, 60, "Slow"), (0.0, 60.0, 0, "Smooth")] { assert_eq!(means(Cost { ms, pictures }, hz).0, want, "{ms} ms at {hz}"); }
    }
    /// Writes something into every place that notes what somebody does, and looks for what is left of it
    #[test]
    fn nothing_noted_is_left_behind() {
        use crate::shell::{arrange::Spot, scenes::Scene};
        const MARK: &str = "Results of Dr Weber";
        crate::monkey::apart("forget");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("trust", 1.0);
        let m = || MARK.to_string();
        let spot = || Spot { title: m(), exe: "example.exe".into(), ..Default::default() };
        let scene = |name: &str| Scene { name: name.into(), spots: vec![spot()], ..Default::default() };
        config::change(|c| {
            (c.recent, c.runs, c.vpn_last, c.emoji, c.tabs, c.fetch_left) = (vec![m()], vec![m()], vec![m()], vec![m()], vec![m()], vec![m()]);
            (c.picked, c.notepad.folder) = (Some(m()), Some(m()));
            c.picks.insert(m(), m()); c.folders.insert(m(), m()); c.arranged.insert("screens".into(), vec![spot()]);
            (c.scenes, c.scene_now) = (vec![scene("Work")], Some((scene("Work"), scene("before"))));
            c.set("bar_height", "44");
        });
        let files = ["log.txt", "log.old.txt", "usage.json", "idle.json", "boost-last.json"].map(|f| config::home().join(f));
        std::fs::create_dir_all(config::home()).unwrap();
        for f in &files { std::fs::write(f, MARK).unwrap(); }
        v.forget();
        assert!(files.iter().all(|f| !f.exists()) && v.note.as_deref() == Some("It is gone"));
        let left = serde_json::to_string(&*cfg()).unwrap();
        assert!(!left.contains(MARK), "{left}");
        assert!(cfg().get("bar_height") == "44" && cfg().scenes[0].name == "Work" && cfg().scenes[0].spots[0].exe == "example.exe", "settings and scenes stay");
    }
    /// What somebody has chosen stays while the PC is read once more, and only what has changed is put right
    #[test]
    fn reading_again_keeps_the_choice() {
        crate::monkey::apart("readagain");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("debloat", 1.0);
        assert!(v.ready && !v.reading && !v.states.is_empty());
        let open: Vec<&'static str> = CATALOG.entries.iter().filter(|e| e.one.is_empty() && v.state(&e.id) == State::Open && v.may(e) && !CATALOG.goes_along(&e.id)).map(|e| e.id.as_str()).take(3).collect();
        // A PC on which everything is done already has nothing to choose
        let [a, b, ..] = open[..] else { return };
        v.pick.extend([a, b]);
        v.read();
        assert!(v.pick.contains(a) && v.pick.contains(b));
        // It was done by somebody else in the meantime
        v.states.insert(a, State::Ours);
        v.read();
        assert!(!v.pick.contains(a) && v.pick.contains(b), "the state has changed, so the choice for it is old");
        v.anew = true;
        v.read();
        assert!(!v.pick.contains(b), "after a run the choice begins anew");
    }
    #[test]
    fn answers_find_their_place() {
        crate::monkey::apart("answers");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::new("startup", 1.0);
        v.hear_told(Told::Startup(vec![], Some("Example could not be switched: access is denied".into())));
        assert!(v.startup.is_empty() && v.note.is_some() && v.now.startup == 0);
        v.act(Act::Drawing);
        assert!(v.drawing.busy == 0 && v.drawing.cost.is_some_and(|c| means(c, v.drawing.hz).1));
        v.hear_told(Told::Renewed(Err("Permission was declined in the Windows prompt. Nothing was changed.".into()), None, 144));
        assert!(v.drawing.cost.is_some() && v.drawing.before.is_none() && v.drawing.said.as_ref().is_some_and(|s| !s.0), "a no changes nothing");
        v.hear_told(Told::Renewed(Ok(()), Some(Cost { ms: 0.4, pictures: 143.0 }), 144));
        assert!(v.drawing.before.is_some_and(|c| c.ms == 0.5) && v.drawing.cost.is_some_and(|c| c.ms == 0.4));
        v.hear_told(Told::Drawn(None, 144));
        assert!(v.drawing.cost.is_none() && v.drawing.said.is_some());
        // A no to Windows' question leaves the way back to the list and one to try again
        v.work = Some(crate::settings::Work { asks: true, again: Some(Default::default()), ..crate::settings::Work::on("x") });
        v.hear_told(Told::Began(Err("Permission was declined in the Windows prompt. Nothing was changed.".into())));
        let w = v.work.as_ref().unwrap();
        assert!(!w.asks && w.end.is_some() && w.again.is_some() && !w.said[0].0);
    }
}
