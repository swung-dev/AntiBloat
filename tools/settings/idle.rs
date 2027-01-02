//! The page Background: programs without a window, what they cost, and which of them can go.
use super::{Act, Settings, desktop, kit::Kit, pages::many, read::Told};
use crate::{config::{self, cfg}, debloat::helpers::{Helper, Need as Whose}, sys::idle::{self, Behind, Need}, tasks::table::megabytes, ui::draw::*};

fn look() -> Told { #[cfg(test)] let l = idle::stand_in(); #[cfg(not(test))] let l = idle::now(&cfg().closed); Told::Behind(l, idle::ended()) }
pub(super) fn so_many(n: usize) -> String { if n == 1 { "1 service or task".into() } else { format!("{n} services and tasks") } }
impl Settings {
    pub(super) fn look_behind(&mut self) { self.ask(look); }
    /// Ends it now. It may come back when something opens it.
    pub(super) fn end_behind(&mut self, exe: &str) {
        let l: Vec<Behind> = self.behind.iter().filter(|b| if exe.is_empty() { b.need == Need::Nobody } else { b.exe == exe }).cloned().collect();
        self.ask(move || {
            for b in &l { if let Err(e) = idle::end(b) { crate::log(&format!("background: a program was not ended, {e:?}")); } }
            // They need a moment to go
            if !crate::DRY { std::thread::sleep(std::time::Duration::from_millis(400)); }
            look()
        });
    }
    /// From now on, or no longer
    pub(super) fn keep_closed(&mut self, exe: &str) {
        let b = self.behind.iter().find(|b| b.exe == exe).cloned();
        let on = !cfg().closed.iter().any(|k| k.0 == exe) && b.as_ref().is_some_and(|b| !b.kept);
        config::change(|c| if on { c.closed.push((exe.into(), b.as_ref().map(|b| b.title.clone()).unwrap_or_default())); } else { c.closed.retain(|k| k.0 != exe); });
        self.announce();
        if on { self.end_behind(exe); } else { self.look_behind(); }
    }

    /// Services and tasks of other programs, each with a tick. `all`: also those that somebody may need
    pub(super) fn helpers(&self, k: &Kit, all: bool, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        for (need, name) in [(Whose::Nobody, "Nobody needs these here"), (Whose::Yours, "Your choice")] {
            let l: Vec<&Helper> = self.helpers.iter().filter(|h| h.need == need && (all || need == Whose::Nobody)).collect();
            if l.is_empty() { continue; }
            if all { c.text(name, rect(x + 2.0, y, w, 22.0), medium(13.0), t.ash, Align::Left); y += 28.0; }
            for h in l {
                let wide = w - 70.0;
                let hb = height(&h.why, text(12.0), wide);
                let high = 42.0 + hb;
                if k.seen(y, high) {
                    let a = Act::Helper(h.id.clone());
                    let r = rect(x, y, w, high);
                    c.round(r, t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
                    k.hot(r, a.clone());
                    k.tick(x + 18.0, y + 11.0, self.helping.contains(&h.id), a);
                    let side = [h.maker.clone(), if h.memory > 1 << 20 { megabytes(h.memory) } else { String::new() }, if h.id.starts_with("task:") { "task".into() } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
                    let sw = width(&side, text(12.0)).min(wide * 0.45) + 4.0;
                    c.text(&h.title, rect(x + 52.0, y + 9.0, wide - sw - 12.0, 20.0), medium(13.5), t.strong, Align::Left);
                    c.text(&side, rect(x + w - 18.0 - sw, y + 10.0, sw, 19.0), text(12.0), t.ash, Align::Right);
                    c.lines(&h.why, rect(x + 52.0, y + 31.0, wide, hb + 4.0), text(12.0), t.ash);
                }
                y += high + 5.0;
            }
            y += 12.0;
        }
        y
    }

    pub(super) fn background(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Background", "Programs that run without a window. Windows, services, drivers, whatever plays sound and whatever guards a game are not listed and never closed.");
        let (all, none): (u64, Vec<&Behind>) = (self.behind.iter().map(|b| b.memory).sum(), self.behind.iter().filter(|b| b.need == Need::Nobody).collect());
        if self.behind.is_empty() && self.waits > 0 { k.say("Looking", x, y, w, text(13.5), t.ash); return y + 40.0; }
        k.card(rect(x, y, w, 70.0));
        let room = if none.is_empty() { w - 40.0 } else { k.button("Close all that are safe", x + w - 16.0, y + 19.0, true, Act::End(String::new())) - x - 30.0 };
        c.text(&if self.behind.is_empty() { "Nothing in the background".into() } else { format!("{}, {}", many(self.behind.len(), "program"), megabytes(all)) }, rect(x + 20.0, y + 13.0, room, 22.0), medium(14.5), t.strong, Align::Left);
        c.text(&if none.is_empty() { "Nothing here is safe to close without a thought".into() } else { format!("{} of it is safe to close", megabytes(none.iter().map(|b| b.memory).sum())) }, rect(x + 20.0, y + 37.0, room, 20.0), text(12.5), if none.is_empty() { t.good } else { t.ash }, Align::Left);
        y += 80.0;
        let keeps = desktop();
        if let Some(o) = config::option("idle").filter(|_| keeps) { y = self.option(k, x, y, w, o); }
        if let Some(e) = self.gone_by_itself.first() { k.say(&format!("Last closed by itself: {}, {}, {}", e.title, megabytes(e.memory), super::pages::when(&format!("{}:00", e.at))), x + 4.0, y + 2.0, w - 8.0, text(12.0), t.ash); y += 28.0; }
        for (need, name) in [(Need::Nobody, "Safe to close"), (Need::Yours, "Your choice")] {
            let l: Vec<&Behind> = self.behind.iter().filter(|b| b.need == need).collect();
            if l.is_empty() { continue; }
            k.say(name, x, y + 14.0, w - 120.0, bold(15.0), t.strong);
            if keeps { c.text("Keep closed", rect(x + w - 118.0, y + 16.0, 100.0, 20.0), text(12.0), t.ash, Align::Right); }
            y += 46.0;
            for b in l {
                let wide = w - 180.0;
                let hb = height(b.why, text(12.0), wide);
                let h = 42.0 + hb;
                if k.seen(y, h) {
                    k.card(rect(x, y, w, h));
                    let sum = if b.who.len() == 1 { megabytes(b.memory) } else { format!("{}, {} processes", megabytes(b.memory), b.who.len()) };
                    let tw = width(&b.title, medium(13.5)).min(wide - width(&sum, text(12.0)) - 14.0);
                    c.text(&b.title, rect(x + 18.0, y + 9.0, tw + 2.0, 20.0), medium(13.5), t.strong, Align::Left);
                    c.text(&sum, rect(x + 30.0 + tw, y + 10.0, wide - tw - 10.0, 19.0), text(12.0), t.ash, Align::Left);
                    c.lines(b.why, rect(x + 18.0, y + 31.0, wide, hb + 4.0), text(12.0), t.ash);
                    if keeps { k.switch(x + w - 58.0, y + (h - 22.0) / 2.0, b.kept, true, Act::Keep(b.exe.clone())); }
                    k.button("Close", x + w - if keeps { 74.0 } else { 16.0 }, y + (h - 32.0) / 2.0, false, Act::End(b.exe.clone()));
                }
                y += h + 5.0;
            }
        }
        let cf = cfg();
        let rest: Vec<_> = cf.closed.iter().filter(|q| !self.behind.iter().any(|b| b.kept && b.exe == q.0)).collect();
        if !rest.is_empty() {
            k.say("Kept closed", x, y + 14.0, w, bold(15.0), t.strong);
            y += 42.0;
            k.say(if keeps { "They open when you want them. After ten quiet minutes without a window they are closed." } else { "This works while the desktop of Hyper-Suite is on." }, x, y, w, text(12.0), t.ash);
            y += 26.0;
            for (exe, title) in rest {
                if k.seen(y, 44.0) { k.card(rect(x, y, w, 44.0)); c.text(if title.is_empty() { exe } else { title }, rect(x + 18.0, y, w - 100.0, 44.0), medium(13.5), t.strong, Align::Left); k.switch(x + w - 58.0, y + 11.0, true, true, Act::Keep(exe.clone())); }
                y += 49.0;
            }
        }
        if !self.helpers.is_empty() {
            y += 18.0;
            let n = self.help().len();
            let left = if n > 0 { k.button(&format!("Switch {n} off"), x + w, y, true, Act::Ask(Box::new(Act::Helpers))) } else { x + w };
            c.text("Services and tasks of other programs", rect(x, y, left - x - 12.0, 32.0), bold(15.0), t.strong, Align::Left);
            y += 40.0;
            y += c.lines("They start with Windows and run without a window. Protection, drivers, guards of games and the updates of browsers are left out.", rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.ash) + 12.0;
            y = self.helpers(k, true, x, y, w);
        }
        y + 8.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{debloat::catalog::Level, monkey, ui::{win, win::Style}};
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP}};
    #[test]
    fn keeps_closed_and_forgets_again() {
        monkey::apart("idle");
        for theme in ["dark", "light"] { for w in [860, 1080] {
            monkey::furnish(true, theme);
            config::change(|c| c.closed = vec![("old.exe".into(), monkey::ODD[9].into())]);
            let (me, v) = win::open(Settings::new("idle", 1.0), Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 1000 }, owner: None }).unwrap();
            {
                let mut v = v.borrow_mut();
                v.me = me;
                v.resize();
                v.paint();
                let l = monkey::smudges(|| v.paint());
                assert!(l.is_empty(), "{theme} {w}: {l:?}");
                v.surface.save(&format!("background-{theme}-{w}.bmp"));
                let has = |v: &Settings, a: Act| v.hots.iter().any(|h| h.1 == a);
                assert!(has(&v, Act::End(String::new())) && has(&v, Act::End("telegram.exe".into())) && has(&v, Act::Keep("old.exe".into())));
                v.act(Act::Keep("telegram.exe".into()));
                assert!(cfg().closed.iter().any(|k| k.0 == "telegram.exe" && k.1 == "Telegram Desktop"));
                v.act(Act::Keep("telegram.exe".into()));
                v.act(Act::Keep("old.exe".into()));
                assert!(cfg().closed.is_empty(), "{:?}", cfg().closed);
                v.act(Act::Keep("not here.exe".into()));
                assert!(cfg().closed.is_empty());
                // Services and tasks of other programs: what nobody needs is ticked, the rest is not, and nothing happens without a question
                assert_eq!(v.help(), ["service:Windhawk", "service:ipfsvc", r"task:\Old\Old one"]);
                v.act(Act::Helper("service:Windhawk".into()));
                v.act(Act::Helper("service:Everything".into()));
                assert_eq!(v.help(), ["service:ipfsvc", r"task:\Old\Old one", "service:Everything"]);
                let (title, text, verb) = v.question(&Act::Helpers);
                assert!(title == "Switch 3 off?" && text.starts_with("Intel(R) Innovation Platform Framework Service, Old one, ") && verb == "Switch off", "{title} {text}");
                // Read once more: a tick that was taken away stays away
                v.read();
                assert_eq!(v.help(), ["service:ipfsvc", r"task:\Old\Old one", "service:Everything"]);
                // A level from Recommended on takes along what nobody needs, a light one does not
                for (l, with) in [(Level::Light, false), (Level::Recommended, true)] {
                    v.act(Act::Plan(l));
                    v.paint();
                    let low = (v.tall - v.body.h).max(0.0);
                    v.scroll.jump(low);
                    v.paint();
                    v.surface.save(&format!("background-plan-{l:?}-{theme}-{w}.bmp"));
                    assert_eq!((v.helped, monkey::texts(|| v.paint()).iter().any(|t| t.2 == "Services and tasks of other programs")), (with, with), "{l:?}");
                    // What is ticked on the other page and not shown here is not done here
                    if with { assert!(v.help() == ["service:ipfsvc", r"task:\Old\Old one"] && monkey::texts(|| v.paint()).iter().any(|t| t.2 == "Start")); }
                    v.act(Act::Cancel);
                }
                assert_eq!(v.help().len(), 3);
            }
            win::close(me);
        } }
    }
}
