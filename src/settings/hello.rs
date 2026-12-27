//! The first minute: how it should look, what it should do, and how to get back. And the page for scenes.
use super::{Act, Settings, kit::Kit};
use crate::{config::{self, cfg}, shell::{self, scenes::{PARTS, Scene}}, ui::{draw::*, field::Field, sign, win}};

/// What somebody may like at once: key, and why in one line.
const GOOD: &[(&str, &str)] = &[
    ("live_volume", "The volume keys show it in the bar and not in the box of Windows"), ("clips", "Type clip in Start. In memory only, and never what a password manager copies"), ("key_print", "The key Print: choose, draw, copy, read text out of a picture"),
    ("alt_tab", "Large live pictures of all windows"), ("live_privacy", "A dot in the bar while something uses your microphone or camera"), ("shelf", "Drop files on the bar, take them from there later"), ("dock_bin", "The Recycle Bin at the end of the dock"), ("watch_start", "Says so when a program enters itself into autostart"),
];
pub const STEPS: usize = 3;
/// Seven spots for the colours that differ most.
const COLORS: [&str; 7] = ["plain", "graphite", "midnight", "forest", "ember", "rose", "nord"];

impl Settings {
    /// Without the pages at the side. Everything that is pressed shows on the desktop behind at once.
    pub(super) fn hello(&self, k: &Kit) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        let w = (self.w - 96.0).min(860.0);
        let x = (self.w - w) / 2.0;
        let mut y = 40.0 - self.scroll.now();
        let foot = 68.0;
        k.view.set(rect(0.0, 0.0, self.w, self.h - foot));
        c.clipped(rect(0.0, 0.0, self.w, self.h - foot), || match self.step {
            0 => {
                shell::start_mark(c, rect(x, y, 34.0, 34.0), t.strong, t.ring);
                y = self.head(k, x, y + 52.0, w, "How should it look?", "Look at the desktop behind this window: it changes with every press. Nothing has been taken out of Windows.");
                k.card(rect(x, y, w, 62.0));
                c.text("Light or dark", rect(x + 18.0, y, 200.0, 62.0), medium(13.5), t.strong, Align::Left);
                let now = cf.get("theme");
                k.picks(x + w - 18.0, y + 15.0, &[("As Windows", now == "system", Act::Opt("theme", "system".into())), ("Dark", now == "dark", Act::Opt("theme", "dark".into())), ("Light", now == "light", Act::Opt("theme", "light".into())), ("By time", now == "time", Act::Opt("theme", "time".into()))]);
                y += 68.0;
                k.card(rect(x, y, w, 62.0));
                c.text("Colours", rect(x + 18.0, y, 200.0, 62.0), medium(13.5), t.strong, Align::Left);
                let mut xx = x + w - 18.0;
                for id in COLORS.iter().rev() {
                    let h = crate::ui::themes::find(id).half(t.dark);
                    let (a, r) = (Act::Opt("colors", id.to_string()), rect(xx - 30.0, y + 16.0, 30.0, 30.0));
                    c.round(r, 15.0, Color(h[0], 1.0));
                    c.round(rect(r.x + 9.0, r.y + 9.0, 12.0, 12.0), 6.0, Color(h[9], 1.0));
                    if cf.get("colors") == *id { c.edge(r.inset(-3.0), 18.0, t.accent, 1.8); } else { c.edge(r, 15.0, if k.over(&a) { t.ash } else { t.faint }, 1.0); }
                    k.hot(r.inset(-4.0), a);
                    xx -= 42.0;
                }
                y += 76.0;
                y = self.templates(k, x, y, w);
            }
            1 => {
                y = self.head(k, x, y, w, "What should it do?", "All of this is off, and it can stay that way. You find it again in the settings, with a lot more.");
                for (key, about) in GOOD {
                    let Some(o) = config::option(key) else { continue };
                    k.card(rect(x, y, w, 60.0));
                    c.text(o.title, rect(x + 18.0, y + 9.0, w - 110.0, 21.0), medium(13.5), t.strong, Align::Left);
                    c.text(about, rect(x + 18.0, y + 31.0, w - 110.0, 18.0), text(12.0), t.ash, Align::Left);
                    let on = cf.on(key);
                    k.switch(x + w - 58.0, y + 19.0, on, true, Act::Opt(o.key, if on { "off" } else { "on" }.into()));
                    y += 66.0;
                }
            }
            _ => {
                y = self.head(k, x, y, w, "You can always go back", "AntiBloat stands beside Windows. It has not removed anything, and it takes nothing away without asking.");
                for (s, a, b) in [
                    ("\u{E7A7}", "Back to the taskbar of Windows", "Right-click the dock or the bar and press Quit AntiBloat. The taskbar is there again at once"),
                    ("\u{E765}", "If nothing reacts any more", "Press Ctrl + Alt + Del and choose Task Manager. End AntiBloat there, and the taskbar comes back by itself"),
                    (sign::GEAR, "Everything else", "Right-click the dock for the settings. The page Debloat shows what Windows could do without, and starts nothing by itself"),
                ] {
                    k.card(rect(x, y, w, 72.0));
                    c.glyph(s, rect(x + 12.0, y, 40.0, 72.0), 17.0, t.strong);
                    c.text(a, rect(x + 64.0, y + 14.0, w - 80.0, 21.0), medium(14.0), t.strong, Align::Left);
                    c.text(b, rect(x + 64.0, y + 37.0, w - 80.0, 20.0), text(12.5), t.ash, Align::Left);
                    y += 78.0;
                }
                y += 14.0;
                let here = crate::install::installed();
                k.card(rect(x, y, w, 96.0));
                c.text(if here { "It is installed" } else { "Keep it?" }, rect(x + 18.0, y + 16.0, w - 40.0, 22.0), medium(15.0), t.strong, Align::Left);
                c.lines(if here { "It starts with Windows. In the settings you can switch that off." } else { "Keep it puts it beside your other programs, for you alone and without administrator rights, and it starts with Windows. Just try it leaves nothing behind but its settings." }, rect(x + 18.0, y + 42.0, w - 40.0, 44.0), text(12.5), t.ash);
                y += 110.0;
            }
        });
        // What leads on stays where it is while the page moves
        let fy = self.h - foot;
        k.view.set(rect(0.0, fy, self.w, foot));
        c.fill(rect(0.0, fy, self.w, 1.0), t.line);
        for n in 0..STEPS { let r = rect(self.w / 2.0 - 26.0 + n as f32 * 18.0, fy + 31.0, 7.0, 7.0); c.round(if n == self.step { Rect { x: r.x - 4.0, w: 16.0, ..r } } else { r }, 3.5, if n == self.step { t.strong } else { t.faint }); }
        let by = fy + 18.0;
        if self.step + 1 < STEPS {
            k.button("Next", x + w, by, true, Act::Step(self.step + 1));
            let r = rect(x - 12.0, by, 60.0, 32.0);
            c.text("Skip", r, medium(13.0), if k.over(&Act::Done(0)) { t.strong } else { t.ash }, Align::Center);
            k.hot(r, Act::Done(0));
        } else if crate::install::installed() { k.button("Done", x + w, by, true, Act::Done(0)); } else {
            let l = k.button("Keep it", x + w, by, true, Act::Install);
            let l = k.button("Just try it", l - 8.0, by, false, Act::Done(0));
            k.button("Back to Windows", l - 8.0, by, false, Act::Done(1));
        }
        if self.step > 0 { let r = rect(x - 12.0, by, 60.0, 32.0); if self.step + 1 < STEPS { k.view.set(Rect::default()); } c.text(if self.step + 1 < STEPS { "" } else { "Back" }, r, medium(13.0), t.ash, Align::Center); k.hot(r, Act::Step(self.step - 1)); }
        y + self.scroll.now() + foot + 20.0
    }

    pub(super) fn scenes(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "Scenes", "How everything is right now, under a name: look, volume, VPN, open apps and their places. Start it here, in Start by its name, or at a time. Leaving one puts back what it has changed.");
        for (n, s) in cf.scenes.iter().enumerate() {
            let on = cf.scene_now.as_ref().is_some_and(|x| x.0.name == s.name);
            k.card(rect(x, y, w, 146.0));
            c.text(&s.name, rect(x + 18.0, y + 12.0, w - 240.0, 24.0), bold(15.5), t.strong, Align::Left);
            c.text(&s.says(), rect(x + 18.0, y + 37.0, w - 240.0, 18.0), text(12.0), t.ash, Align::Left);
            k.small(sign::BIN, x + w - 44.0, y + 13.0, false, Act::Scene(9, n));
            k.button(if on { "Leave" } else { "Start" }, x + w - 50.0, y + 12.0, !on, Act::Scene(on as usize, n));
            let mut xx = x + 18.0;
            for (i, (id, name)) in PARTS.iter().enumerate() {
                let (a, has) = (Act::Scene(2 + i, n), s.has(id));
                let bw = width(name, medium(12.5)) + 40.0;
                let r = rect(xx, y + 66.0, bw, 30.0);
                c.round(r, t.corner.min(8.0), if has { t.accent } else if k.over(&a) { t.raised } else { t.fold });
                c.glyph(if has { sign::CHECK } else { "\u{E710}" }, rect(r.x + 6.0, r.y, 22.0, 30.0), 10.5, if has { t.on_accent } else { t.ash });
                c.text(name, rect(r.x + 28.0, r.y, bw - 32.0, 30.0), medium(12.5), if has { t.on_accent } else { t.text }, Align::Left);
                k.hot(r, a);
                xx += bw + 6.0;
            }
            c.text("By itself", rect(x + 18.0, y + 107.0, 70.0, 28.0), text(12.5), t.ash, Align::Left);
            let time = s.at.map_or("Never".to_string(), |m| format!("{:02}:{:02}", m / 60, m % 60));
            k.small("\u{E738}", x + 84.0, y + 106.0, false, Act::Scene(7, n));
            c.text(&time, rect(x + 114.0, y + 107.0, 56.0, 28.0), medium(13.0), t.strong, Align::Center);
            k.small("\u{E710}", x + 170.0, y + 106.0, false, Act::Scene(8, n));
            if s.at.is_some() { let r = rect(x + 208.0, y + 107.0, 60.0, 28.0); c.text("Never", r, text(12.5), if k.over(&Act::Scene(10, n)) { t.strong } else { t.ash }, Align::Left); k.hot(r, Act::Scene(10, n)); }
            y += 154.0;
        }
        k.card(rect(x, y, w, 66.0));
        c.text("A new scene", rect(x + 18.0, y, 200.0, 66.0), medium(13.5), t.strong, Align::Left);
        let l = k.button("Add", x + w - 18.0, y + 17.0, true, Act::Scene(11, 0));
        let empty = Field::default();
        k.field(rect(l - 268.0, y + 17.0, 260.0, 32.0), "scene", if self.typing == "scene" || !self.words.is_empty() && self.typing.is_empty() { &self.words } else { &empty }, "Work, Evening, Game");
        y + 96.0
    }
    /// What always counts for the windows of a program, below the options for windows.
    pub(super) fn rules(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        k.say("Rules for apps", x, y, w, bold(15.0), t.strong);
        k.say("Right-click an open app in the dock: Always open it here, Always on top.", x, y + 23.0, w, text(12.5), t.ash);
        y += 52.0;
        for (n, r) in cf.rules.iter().enumerate() {
            k.card(rect(x, y, w, 46.0));
            let name = r.exe.rsplit('\\').next().unwrap_or(&r.exe);
            c.text(name, rect(x + 18.0, y, 260.0, 46.0), medium(13.5), t.strong, Align::Left);
            c.text(match (r.at.is_some(), r.top) { (true, true) => "Opens in its place, always on top", (true, false) => "Opens in its place", _ => "Always on top" }, rect(x + 290.0, y, w - 360.0, 46.0), text(12.5), t.ash, Align::Left);
            k.small(sign::CLOSE, x + w - 42.0, y + 8.0, false, Act::DropRule(n));
            y += 52.0;
        }
        y + 10.0
    }
    pub(super) fn act_scene(&mut self, what: usize, n: usize) {
        match what {
            // The desktop does it: it knows what is open, and how loud it is
            0..=6 => { if !crate::DRY { win::post(win::hub(), shell::SCENE, what, n as isize); } }
            7 | 8 => config::change(|c| if let Some(s) = c.scenes.get_mut(n) { let m = s.at.unwrap_or(if what == 8 { 17 * 60 + 30 } else { 18 * 60 + 30 }) as i32; s.at = Some((m + if what == 8 { 30 } else { -30 }).rem_euclid(24 * 60) as u32); }),
            9 => config::change(|c| if n < c.scenes.len() { c.scenes.remove(n); }),
            10 => config::change(|c| if let Some(s) = c.scenes.get_mut(n) { s.at = None; }),
            _ => {
                let name: String = self.words.trim().chars().take(30).collect();
                if name.is_empty() || cfg().scenes.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) { self.write_in("scene"); return; }
                config::change(|c| c.scenes.push(Scene { name, ..Default::default() }));
                self.words.clear();
                self.write_in("");
                // Its look at once. The rest is one press each
                if !crate::DRY { win::post(win::hub(), shell::SCENE, 2, cfg().scenes.len() as isize - 1); }
            }
        }
    }
}
