//! The page Background: programs without a window, what they cost, and which of them can go.
use super::{Act, Settings, kit::Kit, pages::many};
use crate::{config::{self, cfg}, sys::idle::{self, Behind, Need}, tasks::table::megabytes, ui::draw::*};

impl Settings {
    pub(super) fn look_behind(&self) -> Vec<Behind> { #[cfg(test)] { idle::stand_in() } #[cfg(not(test))] { idle::now(&cfg().closed) } }
    /// Ends it now. It may come back when something opens it.
    pub(super) fn end_behind(&mut self, exe: &str) {
        for b in self.behind.iter().filter(|b| if exe.is_empty() { b.need == Need::Nobody } else { b.exe == exe }) { if let Err(e) = idle::end(b) { crate::log(&format!("background: {} was not ended, {e:?}", b.title)); } }
        self.behind = self.look_behind();
    }
    /// From now on, or no longer
    pub(super) fn keep_closed(&mut self, exe: &str) {
        let b = self.behind.iter().find(|b| b.exe == exe).cloned();
        let on = !cfg().closed.iter().any(|k| k.0 == exe) && b.as_ref().is_some_and(|b| !b.kept);
        config::change(|c| if on { c.closed.push((exe.into(), b.as_ref().map(|b| b.title.clone()).unwrap_or_default())); } else { c.closed.retain(|k| k.0 != exe); });
        self.announce();
        if on { self.end_behind(exe); } else { self.behind = self.look_behind(); }
    }

    pub(super) fn background(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Background", "Programs that run without a window. Windows, services, drivers, anything you hear and anything that guards a game are not listed and never ended.");
        let (all, none): (u64, Vec<&Behind>) = (self.behind.iter().map(|b| b.memory).sum(), self.behind.iter().filter(|b| b.need == Need::Nobody).collect());
        k.card(rect(x, y, w, 70.0));
        let room = if none.is_empty() { w - 40.0 } else { k.button("End what nobody needs", x + w - 16.0, y + 19.0, true, Act::End(String::new())) - x - 30.0 };
        c.text(&if self.behind.is_empty() { "Nothing in the background".into() } else { format!("{}, {}", many(self.behind.len(), "program"), megabytes(all)) }, rect(x + 20.0, y + 13.0, room, 22.0), medium(14.5), t.strong, Align::Left);
        c.text(&if none.is_empty() { "Nothing of it is there for no reason".into() } else { format!("{} of it is not needed", megabytes(none.iter().map(|b| b.memory).sum())) }, rect(x + 20.0, y + 37.0, room, 20.0), text(12.5), if none.is_empty() { t.good } else { t.ash }, Align::Left);
        y += 80.0;
        if let Some(o) = config::option("idle") { y = self.option(k, x, y, w, o); }
        if let Some(e) = self.gone_by_itself.first() { k.say(&format!("Last ended by itself: {}, {}, {}", e.title, megabytes(e.memory), e.at), x + 4.0, y + 2.0, w - 8.0, text(12.0), t.ash); y += 28.0; }
        for (need, name) in [(Need::Nobody, "Nobody needs these"), (Need::Yours, "You decide")] {
            let l: Vec<&Behind> = self.behind.iter().filter(|b| b.need == need).collect();
            if l.is_empty() { continue; }
            k.say(name, x, y + 14.0, w - 120.0, bold(15.0), t.strong);
            c.text("Keep closed", rect(x + w - 118.0, y + 16.0, 100.0, 20.0), text(12.0), t.ash, Align::Right);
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
                    k.switch(x + w - 58.0, y + (h - 22.0) / 2.0, b.kept, true, Act::Keep(b.exe.clone()));
                    k.button("End", x + w - 74.0, y + (h - 32.0) / 2.0, false, Act::End(b.exe.clone()));
                }
                y += h + 5.0;
            }
        }
        let cf = cfg();
        let rest: Vec<_> = cf.closed.iter().filter(|q| !self.behind.iter().any(|b| b.kept && b.exe == q.0)).collect();
        if !rest.is_empty() {
            k.say("Kept closed", x, y + 14.0, w, bold(15.0), t.strong);
            y += 42.0;
            k.say("They open when you want them. Ten quiet minutes without a window, and they end.", x, y, w, text(12.0), t.ash);
            y += 26.0;
            for (exe, title) in rest {
                if k.seen(y, 44.0) { k.card(rect(x, y, w, 44.0)); c.text(if title.is_empty() { exe } else { title }, rect(x + 18.0, y, w - 100.0, 44.0), medium(13.5), t.strong, Align::Left); k.switch(x + w - 58.0, y + 11.0, true, true, Act::Keep(exe.clone())); }
                y += 49.0;
            }
        }
        y + 8.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, ui::{win, win::Style}};
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP}};
    #[test]
    fn keeps_closed_and_forgets_again() {
        monkey::apart("idle");
        for theme in ["dark", "light"] { for w in [860, 1080] {
            monkey::furnish(true, theme);
            config::change(|c| c.closed = vec![("old.exe".into(), monkey::ODD[9].into())]);
            let (me, v) = win::open(Settings::new("idle", 1.0), Style { class: "AntiBloat.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 1000 }, owner: None }).unwrap();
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
            }
            win::close(me);
        } }
    }
}
