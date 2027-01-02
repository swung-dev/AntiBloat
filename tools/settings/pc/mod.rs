//! What stands in Windows' own Settings about the PC itself: screens, sound, network, Bluetooth, power, devices.
//! Every page is a list of rows. They are read and changed on a thread, because drivers can take their time.
mod blue;
mod devices;
mod drivers;
mod graphics;
mod net;
mod power;
mod screens;
mod sound;
use super::{Act, Settings, kit::Kit, read::means};
use crate::{shell::menu, sys::composer::Cost, ui::{draw::*, sign, win}};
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

pub const PAGES: [&str; 8] = ["screens", "graphics", "drivers", "sound", "network", "bluetooth", "power", "devices"];
/// Title, and where Windows has the rest
fn about(page: &str) -> (&'static str, &'static str, &'static str) {
    match page {
        "screens" => ("Screens", "A change of the picture goes back by itself after 15 seconds, unless you keep it.", "ms-settings:display"), "graphics" => ("Graphics", "The graphics card, its driver, and a newer one if there is one.", "ms-settings:windowsupdate-optionalupdates"), "drivers" => ("Drivers", "Newer drivers for every part of the PC, when you ask for them.", "ms-settings:windowsupdate-optionalupdates"), "sound" => ("Sound", "Which device plays and listens, and how loud every program is.", "ms-settings:sound"),
        "network" => ("Network", "Your connections, and the servers that turn names into addresses.", "ms-settings:network"), "bluetooth" => ("Bluetooth", "Headphones, controllers and keyboards without a cable.", "ms-settings:bluetooth"),
        "power" => ("Power", "When the screen and the PC go to sleep, and what the buttons do.", "ms-settings:powersleep"), _ => ("Mouse and keyboard", "Speed, buttons, and what happens with a new stick.", "ms-settings:mousetouchpad"),
    }
}
fn read(page: &str) -> Vec<Row> { match page { "screens" => screens::rows(), "graphics" => graphics::rows(), "drivers" => drivers::rows(), "sound" => sound::rows(), "network" => net::rows(), "bluetooth" => blue::rows(), "power" => power::rows(), _ => devices::rows() } }

pub(super) use crate::sys::composer::rate;

pub(super) const READ: u32 = win::APP + 155; // w: Box<(&'static str, Vec<Row>)>
pub(super) const DID: u32 = win::APP + 156; // w: Box<Done>
pub(super) const TICK: usize = 78;
/// Seconds until a change of the screen goes back
const PATIENCE: u64 = 15;
#[derive(Default)]
pub(super) struct Pc { page: &'static str, rows: Vec<Row>, /** Something is on its way */ busy: bool, reads: bool, bad: Option<String>, /** Since when, and the way back */ back: Option<(Instant, Job)>, /** Slider that is pulled, and where it is */ pull: Option<(usize, f32)> }

fn away<T: Send + 'static>(me: HWND, m: u32, f: impl FnOnce() -> T + Send + 'static) { if crate::DRY { return; } let me = me.0 as isize; std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let r = f(); win::post(HWND(me as _), m, Box::into_raw(Box::new(r)) as usize, 0); }); }

/// Not while the view is busy with a message
fn with(h: HWND, f: impl FnOnce(&mut Settings)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn win::View as *mut Settings) }) } }
impl Settings {
    /// Nothing is asked again and again. What others change is read when Windows says so, see `pc_look_again`
    pub(super) fn pc_open(&mut self) {
        let page = PAGES.iter().find(|p| **p == self.page).copied().unwrap_or("");
        if page.is_empty() { if self.pc.back.is_none() { win::stop(self.me, TICK); self.pc = Pc::default(); } return; }
        if self.pc.page != page { let back = self.pc.back.take(); self.pc = Pc { page, back, ..Pc::default() }; }
        self.pc_read();
        self.pc_beat();
    }
    /// The seconds count down while a change of the screen waits for a yes. Other programs change volumes without a word to us, so that page looks from time to time while it is in front.
    fn pc_beat(&self) { if self.pc.back.is_some() { win::timer(self.me, TICK, 1000); } else if self.pc.page == "sound" { win::timer(self.me, TICK, 3000); } else if matches!(self.pc.page, "graphics" | "drivers") && crate::sys::driver::works() { win::timer(self.me, TICK, 500); } else { win::stop(self.me, TICK); } }
    /// The window comes to the front, or Windows has changed something
    pub(super) fn pc_look_again(&mut self) { if !self.pc.busy && !crate::DRY { self.pc_read(); } }
    fn pc_read(&mut self) { if self.pc.reads { return; } let page = self.pc.page; if page.is_empty() { return; } self.pc.reads = true; away(self.me, READ, move || (page, read(page))); }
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
        match r { Ok(Some(Back(back))) => { self.pc.bad = None; self.pc.back = Some((Instant::now(), back)); } Ok(None) => self.pc.bad = None, Err(e) => self.pc.bad = Some(e) }
        self.pc_beat();
        self.pc_read();
        self.paint();
    }
    pub(super) fn pc_tick(&mut self) {
        if self.pc.back.as_ref().is_some_and(|b| b.0.elapsed().as_secs() >= PATIENCE) { return self.pc_back(true); }
        if self.pc.back.is_some() { self.paint(); }
        // While a driver is loaded or installed. After its end this reads once more, and the timer stops.
        if matches!(self.pc.page, "graphics" | "drivers") && !self.pc.reads { self.pc_beat(); self.pc_read(); }
        if self.pc.page == "sound" && !self.pc.busy && win::visible(self.me) && unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } == self.me { self.pc_read(); }
    }
    /// `true`: as it was before
    pub(super) fn pc_back(&mut self, undo: bool) { let Some((_, f)) = self.pc.back.take() else { return }; if undo { self.pc.busy = true; away(self.me, DID, move || -> Done { f().map(|_| None) }); } self.pc_beat(); self.paint(); }
    pub(super) fn pc_end(&mut self) { if let Some((_, f)) = self.pc.back.take() && !crate::DRY && let Err(e) = f() { crate::log(&format!("the screen did not go back: {e}")); } }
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
        let to = to.clone();
        // What came of it is read back at the end
        if end { away(self.me, DID, move || -> Done { to(v); Ok(None) }); } else if *live && !crate::DRY { to(v); }
        self.pc.pull = (!end).then_some((row, v));
        self.paint();
    }
    /// With the arrow keys
    pub(super) fn pc_nudge(&mut self, row: usize, by: f32) {
        let Some(Row { end: End::Slide { now, to, .. }, .. }) = self.pc.rows.get_mut(row) else { return };
        *now = (*now + by).clamp(0.0, 1.0);
        let (v, to) = (*now, to.clone());
        away(self.me, DID, move || -> Done { to(v); Ok(None) });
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
        if self.page == "screens" { y = self.drawn(k, x, y, w); }
        if let Some(b) = &self.pc.bad { let r = rect(x, y, w, 44.0); k.card(r); c.glyph(sign::WARNING, rect(x + 12.0, y, 24.0, 44.0), 13.0, t.warn); c.text(b, rect(x + 44.0, y, w - 60.0, 44.0), text(13.0), t.strong, Align::Left); y += 52.0; }
        if self.pc.rows.is_empty() { k.say("Windows is being asked", x, y + 4.0, w, text(13.0), t.ash); y += 34.0; }
        for (n, r) in self.pc.rows.iter().enumerate() {
            if let End::Group = r.end { c.text(&r.title, rect(x + 2.0, y + if n == 0 { 0.0 } else { 10.0 }, w, 24.0), medium(13.0), t.ash, Align::Left); y += if n == 0 { 28.0 } else { 38.0 }; continue; }
            // Buttons get a line of their own where they would not fit
            let wide = match &r.end { End::Picks(l) => Kit::picks_wide(&l.iter().map(|p| (p.0.as_str(), p.1, Act::Row(n, 0))).collect::<Vec<_>>()), End::Buttons(l) => l.iter().map(|b| width(&b.0, medium(13.0)) + 38.0).sum(), End::List(s, _) => (width(s, medium(13.0)) + 44.0).min(260.0), End::Slide { .. } => 270.0, End::Switch(..) => 50.0, _ => 0.0 };
            let below = matches!(r.end, End::Picks(_) | End::Buttons(_)) && width(&r.title, medium(13.5)).min(260.0) + wide > w - 86.0;
            let tw = if below { w - 74.0 } else { w - 74.0 - wide };
            let ha = if r.about.is_empty() { 0.0 } else { height(&r.about, text(12.0), tw) };
            let h = if r.about.is_empty() { 50.0 } else { 44.0 + ha };
            let all = rect(x, y, w, h + if below { 40.0 } else { 0.0 });
            y = all.bottom() + 5.0;
            if !k.seen(all.y, all.h) { continue; }
            k.card(all);
            if r.lit { c.edge(all, t.corner.min(12.0), t.accent.a(0.7), 1.0); }
            c.glyph(r.sign, rect(x + 10.0, all.y, 34.0, h), 15.0, if r.lit { t.strong } else { t.ash });
            if r.about.is_empty() { c.text(&r.title, rect(x + 52.0, all.y, tw, h), medium(13.5), t.strong, Align::Left); } else {
                c.text(&r.title, rect(x + 52.0, all.y + 10.0, tw, 21.0), medium(13.5), t.strong, Align::Left);
                c.lines(&r.about, rect(x + 52.0, all.y + 31.0, tw, ha + 2.0), text(12.0), t.ash);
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
        y + 8.0 + self.door(k, "The rest is in Windows", match self.page { "screens" => "Night light, colour profiles, wireless screens", "graphics" | "drivers" => "Optional updates, as Windows lists them", "sound" => "Formats, spatial sound", "network" => "Wi-Fi networks, hotspot, flight mode", "bluetooth" => "Sharing files, more kinds of devices", "power" => "Energy saver, battery health", _ => "Pens, touchpad, cameras" }, Act::PcMore(more), x, y + 8.0, w) + 20.0
    }
}

impl Settings {
    /// How well Windows draws the screen, and a way to refresh it. Measured when somebody asks.
    fn drawn(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, d) = (k.c, k.t, &self.drawing);
        const WHY: &str = "Windows puts all windows together into one picture. After days without a restart that can become slow, and windows drag behind the pointer.";
        const HOW: &str = "Refreshing starts that part of Windows anew. The screen is black for a moment and your programs stay open. Save your work first: in rare cases Windows signs you out.";
        let cost = |c: &Cost| format!("{:.1} ms of the processor for a picture, {:.0} pictures a second", c.ms, c.pictures);
        let now = match (&d.cost, d.busy) { (_, 1) => "Measuring".to_string(), (_, 2) => "Refreshing the screen".into(), (Some(c), _) => cost(c), _ => WHY.into() };
        let mut l = vec![(now, t.text)];
        if d.busy == 0 {
            if let Some(b) = &d.before { l.push((format!("Before: {}.", cost(b)), t.ash)); }
            if let Some((good, s)) = &d.said { l.push((s.clone(), if *good { t.good } else { t.warn })); }
            if d.cost.is_some() { l.push((HOW.into(), t.ash)); }
        }
        let f = text(12.5);
        let tall: Vec<f32> = l.iter().map(|l| height(&l.0, f, w - 70.0)).collect();
        let h = 44.0 + tall.iter().map(|h| h + 5.0).sum::<f32>() + if d.busy == 0 { 46.0 } else { 8.0 };
        k.card(rect(x, y, w, h));
        c.glyph("\u{E9D9}", rect(x + 10.0, y, 34.0, 46.0), 15.0, t.ash);
        c.text("How fast Windows draws", rect(x + 52.0, y + 12.0, w - 230.0, 21.0), medium(13.5), t.strong, Align::Left);
        if let Some((s, fine)) = d.cost.map(|c| means(c, d.hz)).filter(|_| d.busy == 0) { c.text(s, rect(x + w - 176.0, y + 12.0, 160.0, 21.0), medium(13.0), if fine { t.good } else { t.warn }, Align::Right); }
        let mut ty = y + 38.0;
        for ((s, ink), tall) in l.iter().zip(tall) { ty += c.lines(s, rect(x + 52.0, ty, w - 70.0, tall + 2.0), f, *ink).max(tall) + 5.0; }
        if d.busy == 0 {
            let by = y + h - 44.0;
            if let Some(cost) = d.cost {
                let slow = !means(cost, d.hz).1;
                let left = k.button("Refresh now", x + w - 16.0, by, slow, Act::Ask(Box::new(Act::Renew)));
                k.button("Measure again", left - 8.0, by, false, Act::Drawing);
            } else { let left = k.button("Measure", x + w - 16.0, by, true, Act::Drawing); k.button("Refresh now", left - 8.0, by, false, Act::Ask(Box::new(Act::Renew))); }
        }
        y + h + 5.0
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
