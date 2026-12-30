//! What stands in Windows' own Settings about the PC itself: screens, sound, network, Bluetooth, power, devices.
//! Every page is a list of rows. They are read and changed on a thread, because drivers can take their time.
mod blue;
mod devices;
mod net;
mod power;
mod screens;
mod sound;
use super::{Act, Settings, kit::Kit};
use crate::{shell::menu, ui::{draw::*, sign, win}};
use std::{sync::Arc, time::Instant};
use windows::Win32::{Foundation::*, System::Com::*};

/// The way back, for a change that can make the screen black
pub(super) struct Back(Job);
pub(super) type Done = Result<Option<Back>, String>;
pub(super) type Job = Arc<dyn Fn() -> Done + Send + Sync>;
pub(super) fn job(f: impl Fn() -> Done + Send + Sync + 'static) -> Job { Arc::new(f) }
#[derive(Clone)]
pub(super) enum End {
    None, /** Title above a group */ Group, Switch(bool, Job), /** Name, chosen, what it does */ Picks(Vec<(String, bool, Job)>), /** The same behind a button that says what is set */ List(String, Vec<(String, bool, Job)>), /** Name, red, what it does */ Buttons(Vec<(String, bool, Job)>),
    /** `now` from 0 to 1. `live`: also while it is pulled. */ Slide { now: f32, unit: &'static str, most: f32, to: Arc<dyn Fn(f32) + Send + Sync>, live: bool },
}
#[derive(Clone)]
pub(super) struct Row { pub sign: &'static str, pub title: String, pub about: String, pub end: End, /** The one that is used */ pub lit: bool }
impl Row { pub fn new(sign: &'static str, title: &str, about: &str, end: End) -> Row { Row { sign, title: title.into(), about: about.into(), end, lit: false } } }
pub(super) fn group(title: &str) -> Row { Row::new("", title, "", End::Group) }

pub const PAGES: [&str; 6] = ["screens", "sound", "network", "bluetooth", "power", "devices"];
/// Title, and where Windows has the rest
fn about(page: &str) -> (&'static str, &'static str, &'static str) {
    match page {
        "screens" => ("Screens", "A change of the picture goes back by itself after 15 seconds, unless you keep it.", "ms-settings:display"), "sound" => ("Sound", "Which device plays and listens, and how loud every program is.", "ms-settings:sound"),
        "network" => ("Network", "Your connections, and the servers that turn names into addresses.", "ms-settings:network"), "bluetooth" => ("Bluetooth", "Headphones, controllers and keyboards without a cable.", "ms-settings:bluetooth"),
        "power" => ("Power", "When the screen and the PC go to sleep, and what the buttons do.", "ms-settings:powersleep"), _ => ("Mouse and keyboard", "Speed, buttons, and what happens with a new stick.", "ms-settings:mousetouchpad"),
    }
}
fn read(page: &str) -> Vec<Row> { match page { "screens" => screens::rows(), "sound" => sound::rows(), "network" => net::rows(), "bluetooth" => blue::rows(), "power" => power::rows(), _ => devices::rows() } }

pub(super) const READ: u32 = win::APP + 155; // w: Box<(&'static str, Vec<Row>)>
pub(super) const DID: u32 = win::APP + 156; // w: Box<Done>
pub(super) const TICK: usize = 78;
/// Seconds until a change of the screen goes back
const PATIENCE: u64 = 15;
#[derive(Default)]
pub(super) struct Pc { page: &'static str, rows: Vec<Row>, /** Something is on its way */ busy: bool, reads: bool, bad: Option<String>, /** Since when, and the way back */ back: Option<(Instant, Job)>, /** Slider that is pulled, and where it is */ pull: Option<(usize, f32)>, last: Option<Instant> }

fn away<T: Send + 'static>(me: HWND, m: u32, f: impl FnOnce() -> T + Send + 'static) { if crate::DRY { return; } let me = me.0 as isize; std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let r = f(); win::post(HWND(me as _), m, Box::into_raw(Box::new(r)) as usize, 0); }); }

/// Not while the view is busy with a message
fn with(h: HWND, f: impl FnOnce(&mut Settings)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn win::View as *mut Settings) }) } }
impl Settings {
    pub(super) fn pc_open(&mut self) {
        let page = PAGES.iter().find(|p| **p == self.page).copied().unwrap_or("");
        if page.is_empty() { win::stop(self.me, TICK); if self.pc.back.is_none() { self.pc = Pc::default(); } return; }
        if self.pc.page != page { let back = self.pc.back.take(); self.pc = Pc { page, back, ..Pc::default() }; }
        self.pc_read();
        win::timer(self.me, TICK, 1000);
    }
    fn pc_read(&mut self) { if self.pc.reads { return; } let page = self.pc.page; if page.is_empty() { return; } self.pc.reads = true; self.pc.last = Some(Instant::now()); away(self.me, READ, move || (page, read(page))); }
    pub(super) fn pc_heard(&mut self, page: &str, rows: Vec<Row>) {
        self.pc.reads = false;
        if page != self.pc.page { return self.pc_read(); }
        // Not under the hand that is just pulling or choosing
        if self.pc.pull.is_some() || menu::is_open() { return; }
        self.pc.rows = rows;
        self.paint();
    }
    pub(super) fn pc_did(&mut self, r: Done) {
        self.pc.busy = false;
        match r { Ok(Some(Back(back))) => { self.pc.bad = None; self.pc.back = Some((Instant::now(), back)); win::timer(self.me, TICK, 1000); } Ok(None) => self.pc.bad = None, Err(e) => self.pc.bad = Some(e) }
        self.pc.last = None;
        self.pc_read();
        self.paint();
    }
    pub(super) fn pc_tick(&mut self) {
        if self.pc.back.as_ref().is_some_and(|b| b.0.elapsed().as_secs() >= PATIENCE) { return self.pc_back(true); }
        if self.pc.back.is_some() { self.paint(); }
        if self.pc.page.is_empty() { if self.pc.back.is_none() { win::stop(self.me, TICK); } return; }
        // What others change is seen after a few seconds. Bluetooth asks the radio, so not as often.
        let every = if self.pc.page == "bluetooth" { 8 } else { 3 };
        if !self.pc.busy && self.pc.last.is_none_or(|l| l.elapsed().as_secs() >= every) && win::visible(self.me) && unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } == self.me { self.pc_read(); }
    }
    /// `true`: as it was before
    pub(super) fn pc_back(&mut self, undo: bool) { let Some((_, f)) = self.pc.back.take() else { return }; if undo { self.pc.busy = true; away(self.me, DID, move || -> Done { f().map(|_| None) }); } self.paint(); }
    pub(super) fn pc_run(&mut self, f: Job) { if self.pc.busy { return; } (self.pc.busy, self.pc.bad) = (true, None); away(self.me, DID, move || f()); self.paint(); }
    /// `n`: which of several, in rows that have more than one
    pub(super) fn pc_act(&mut self, row: usize, n: usize) {
        let Some(r) = self.pc.rows.get(row).cloned() else { return };
        match r.end {
            End::Switch(_, f) => self.pc_run(f),
            End::Picks(l) | End::Buttons(l) => if let Some(x) = l.get(n) { self.pc_run(x.2.clone()); },
            End::List(_, l) => { let me = self.me.0 as isize; menu::show(l.into_iter().map(|(name, on, f)| menu::item(if on { sign::CHECK } else { "" }, name, move || with(HWND(me as _), |s| s.pc_run(f)))).collect(), win::pointer(), false); }
            End::None | End::Group | End::Slide { .. } => {}
        }
        self.paint();
    }
    pub(super) fn pc_pull(&mut self, row: usize, at: f32, end: bool) {
        let Some(r) = self.hots.iter().find(|h| h.1 == Act::Row(row, 0)).map(|h| h.0) else { return };
        let v = ((at - r.x - 8.0) / (r.w - 16.0)).clamp(0.0, 1.0);
        let Some(Row { end: End::Slide { now, to, live, .. }, .. }) = self.pc.rows.get_mut(row) else { return };
        *now = v;
        if (*live || end) && !crate::DRY { let to = to.clone(); if *live { to(v); } else { std::thread::spawn(move || to(v)); } }
        self.pc.pull = (!end).then_some((row, v));
        self.paint();
    }
    pub(super) fn pc_pulls(&self) -> Option<usize> { self.pc.pull.map(|p| p.0) }
    pub(super) fn pc_slides(&self, row: usize) -> bool { matches!(self.pc.rows.get(row), Some(Row { end: End::Slide { .. }, .. })) }

    pub(super) fn pc_paint(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let (title, says, more) = about(self.page);
        y = self.head(k, x, y, w, title, says);
        if let Some((since, _)) = &self.pc.back {
            let r = rect(x, y, w, 60.0);
            k.card(r);
            c.edge(r, t.corner.min(12.0), t.accent.a(0.6), 1.0);
            c.text(&format!("Is everything fine? Otherwise it goes back in {} s", PATIENCE.saturating_sub(since.elapsed().as_secs())), rect(x + 18.0, y, w - 260.0, 60.0), medium(13.5), t.strong, Align::Left);
            let left = k.button("Keep it", x + w - 16.0, y + 14.0, true, Act::PcBack(false));
            k.button("Go back", left - 8.0, y + 14.0, false, Act::PcBack(true));
            y += 68.0;
        }
        if let Some(b) = &self.pc.bad { let r = rect(x, y, w, 44.0); k.card(r); c.glyph(sign::WARNING, rect(x + 12.0, y, 24.0, 44.0), 13.0, t.warn); c.text(b, rect(x + 44.0, y, w - 60.0, 44.0), text(13.0), t.strong, Align::Left); y += 52.0; }
        if self.pc.rows.is_empty() { k.say("Windows is being asked", x, y + 4.0, w, text(13.0), t.ash); y += 34.0; }
        for (n, r) in self.pc.rows.iter().enumerate() {
            if let End::Group = r.end { c.text(&r.title, rect(x + 2.0, y + if n == 0 { 0.0 } else { 10.0 }, w, 24.0), medium(13.0), t.ash, Align::Left); y += if n == 0 { 28.0 } else { 38.0 }; continue; }
            // Buttons get a line of their own where they would not fit
            let wide = match &r.end { End::Picks(l) => Kit::picks_wide(&l.iter().map(|p| (p.0.as_str(), p.1, Act::Row(n, 0))).collect::<Vec<_>>()), End::Buttons(l) => l.iter().map(|b| width(&b.0, medium(13.0)) + 38.0).sum(), End::List(s, _) => (width(s, medium(13.0)) + 44.0).min(260.0), End::Slide { .. } => 270.0, End::Switch(..) => 50.0, _ => 0.0 };
            let below = matches!(r.end, End::Picks(_) | End::Buttons(_)) && width(&r.title, medium(13.5)).min(260.0) + wide > w - 86.0;
            let h = if r.about.is_empty() { 50.0 } else { 60.0 };
            let all = rect(x, y, w, h + if below { 40.0 } else { 0.0 });
            y = all.bottom() + 5.0;
            if !k.seen(all.y, all.h) { continue; }
            k.card(all);
            if r.lit { c.edge(all, t.corner.min(12.0), t.accent.a(0.7), 1.0); }
            c.glyph(r.sign, rect(x + 10.0, all.y, 34.0, h), 15.0, if r.lit { t.strong } else { t.ash });
            let tw = if below { w - 74.0 } else { w - 74.0 - wide };
            if r.about.is_empty() { c.text(&r.title, rect(x + 52.0, all.y, tw, h), medium(13.5), t.strong, Align::Left); } else {
                c.text(&r.title, rect(x + 52.0, all.y + 10.0, tw, 21.0), medium(13.5), t.strong, Align::Left);
                c.text(&r.about, rect(x + 52.0, all.y + 31.0, tw, 18.0), text(12.0), t.ash, Align::Left);
            }
            let (right, mid) = (x + w - 16.0, all.y + if below { h + 14.0 } else { h / 2.0 });
            match &r.end {
                End::Switch(on, _) => k.switch(right - 40.0, mid - 11.0, *on, !self.pc.busy, Act::Row(n, 0)),
                End::Picks(l) => k.picks(right, mid - 16.0, w - 40.0, &l.iter().enumerate().map(|(i, p)| (p.0.as_str(), p.1, Act::Row(n, i))).collect::<Vec<_>>()),
                End::Buttons(l) => { let mut b = right; for (i, x) in l.iter().enumerate().rev() { b = k.button(&x.0, b, mid - 16.0, false, Act::Row(n, i)) - 8.0; } }
                End::List(s, _) => {
                    let r = rect(right - wide, mid - 16.0, wide, 32.0);
                    c.round(r, t.corner.min(9.0), if k.over(&Act::Row(n, 0)) { t.over() } else { t.fold });
                    c.text(s, rect(r.x + 13.0, r.y, r.w - 38.0, r.h), medium(13.0), t.strong, Align::Left);
                    c.glyph(sign::DOWN, rect(r.right() - 26.0, r.y, 18.0, r.h), 8.5, t.ash);
                    k.hot(r, Act::Row(n, 0));
                }
                End::Slide { now, unit, most, .. } => {
                    let r = rect(right - 262.0, mid - 14.0, 206.0, 28.0);
                    let line = rect(r.x + 8.0, mid - 2.0, r.w - 16.0, 4.0);
                    c.round(line, 2.0, t.faint);
                    c.round(rect(line.x, line.y, (line.w * now).max(3.0), 4.0), 2.0, t.accent);
                    c.round(rect(line.x + line.w * now - 7.0, mid - 7.0, 14.0, 14.0), 7.0, t.strong);
                    c.text(&format!("{:.0}{}", now * most, if unit.is_empty() { String::new() } else { format!(" {unit}") }), rect(right - 52.0, all.y, 52.0, h), medium(12.5), t.text, Align::Right);
                    k.hot(r, Act::Row(n, 0));
                }
                End::None | End::Group => {}
            }
        }
        if self.pc.rows.is_empty() { return y + 20.0; }
        y + 8.0 + self.door(k, "The rest is in Windows", match self.page { "screens" => "Night light, colour profiles, wireless screens", "sound" => "Formats, spatial sound", "network" => "Wi-Fi networks, hotspot, flight mode", "bluetooth" => "Sharing files, more kinds of devices", "power" => "Energy saver, battery health", _ => "Pens, touchpad, cameras" }, Act::PcMore(more), x, y + 8.0, w) + 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reads everything from this PC and draws it in a wide and a narrow window. Changes nothing.
    #[test]
    fn pages_of_this_pc() {
        use crate::monkey;
        monkey::apart("pc");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for page in PAGES {
                let t = Instant::now();
                let rows = read(page);
                if theme == "dark" { println!("{page}: {} rows in {:?}", rows.len(), t.elapsed()); for r in &rows { println!("   {} | {} | {}", r.title, r.about, match &r.end { End::None => "".into(), End::Group => "group".into(), End::Switch(on, _) => format!("switch {on}"), End::Picks(l) => format!("{} picks", l.len()), End::List(s, l) => format!("{s} of {}", l.len()), End::Buttons(l) => l.iter().map(|b| b.0.clone()).collect::<Vec<_>>().join(", "), End::Slide { now, most, .. } => format!("{:.0} of {most}", now * most) }); } }
                for (w, h) in [(860.0, 2600.0), (1300.0, 2600.0)] {
                    let mut s = Settings::sized_for_test(page, w, h);
                    s.pc = Pc { page, rows: rows.clone(), bad: Some("The graphics driver refused it".into()), back: Some((Instant::now(), job(|| Ok(None)))), ..Pc::default() };
                    s.paint();
                    for x in monkey::smudges(|| s.paint()) { wrong.push(format!("{theme} {page} {w}: {x}")); }
                    for x in monkey::collisions(&s.hots, |_, _| false) { wrong.push(format!("{theme} {page} {w}: {x}")); }
                    if w < 900.0 { s.pc.bad = None; s.pc.back = None; s.paint(); s.surface.save(&format!("pc-{page}-{theme}.bmp")); }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
}
