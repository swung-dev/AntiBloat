//! The pages Tools and Desktop: what else is here, and that it stays off until somebody wants it.
use super::{Act, Settings, desktop, kit::Kit};
use crate::{config, ui::{draw::*, sign}};

/// Options that stand on the page Desktop and not on the one they belong to
pub(super) const ELSEWHERE: [&str; 2] = ["desktop", "autostart"];
/// Icon, name, what it is for, what it needs beyond this PC, and its word
const TOOLS: &[(&str, &str, &str, &str, &str)] = &[
    (sign::FOLDER, "Files", "Folders in tabs, side by side, with a preview. Finds duplicates and what takes up space", "", "files"),
    ("\u{E70F}", "Notepad", "Texts and code in tabs. Unsaved text is still there the next time", "", "edit"),
    ("\u{E756}", "hTerm", "A terminal with tabs for PowerShell, Command Prompt, Git Bash and WSL", "", "term"),
    (sign::PULSE, "Task Manager", "What runs, what it costs, and what the processes of Windows are for", "", "tasks"),
    (sign::SNIP, "Screenshot", "An area, a window or the whole screen. Draw on it, or copy its text", "", "capture"),
    ("\u{E7C8}", "hClip", "Records games, or saves the last seconds when you press a key. Off until you turn it on in there", "", "clip"),
    ("\u{E8D6}", "hBoard", "A soundboard with keys. Into your microphone with Voicemeeter or VB-CABLE", "", "board"),
    ("\u{E774}", "hBrowser", "A browser on the engine of Firefox, without reports, sponsored links and AI", "Asks before it downloads its engine from Mozilla, about 90 MB", "web"),
    ("\u{E8BD}", "hCord", "Discord as a client of its own: your voice in stereo, 280 plugins, and a fraction of the memory", "Asks before it downloads Discord's program from Discord, about 230 MB", "cord"),
    ("\u{E8D6}", "hMusic", "Another look for Spotify: colours, pictures and fonts. Removed again at any time", "Needs the Spotify program", "music"),
];

impl Settings {
    pub(super) fn tools(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Tools", "Each one opens on its own, and is gone when you close its window.");
        for (sign, name, about, needs, word) in TOOLS {
            let room = w - 160.0;
            let (ha, hn) = (height(about, text(12.5), room), if needs.is_empty() { 0.0 } else { height(needs, text(12.0), room) + 2.0 });
            let h = 44.0 + ha + hn;
            if k.seen(y, h) {
                k.card(rect(x, y, w, h));
                c.glyph(sign, rect(x + 10.0, y, 40.0, h), 17.0, t.strong);
                c.text(name, rect(x + 58.0, y + 9.0, room, 21.0), medium(14.0), t.strong, Align::Left);
                c.lines(about, rect(x + 58.0, y + 31.0, room, ha + 2.0), text(12.5), t.ash);
                if hn > 0.0 { c.lines(needs, rect(x + 58.0, y + 33.0 + ha, room, hn + 2.0), text(12.0), t.text); }
                k.button("Open", x + w - 16.0, y + (h - 32.0) / 2.0, false, Act::Own(word));
            }
            y += h + 6.0;
        }
        let native = crate::cord::native();
        y += 8.0;
        y = self.row(k, x, y, w, "hCord on Discord's new program", if native { "Discord decides which accounts may use it. If hCord says \u{201C}No Access\u{201D}, turn this off and open hCord again: it then uses the program most people have, without the plugins. Each of them has a sign-in of its own" } else { "hCord uses Discord's usual program now, without the plugins. Turn this on for the new one, which needs far less. It has a sign-in of its own" }, native, Act::Native(!native));
        y + 20.0
    }

    pub(super) fn desk(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, on) = (k.c, k.t, desktop());
        y = self.head(k, x, y, w, "Desktop", "A bar, a dock and a Start in place of the taskbar of Windows. Nothing else in Hyper-Suite needs it.");
        y = self.row(k, x, y, w, "Use this desktop", if on { "Turn it off, and the taskbar of Windows is back at once. It also no longer starts with Windows then" } else { "The taskbar of Windows makes room for it, and one process stays open. Turn it off here at any time, and the taskbar is back at once" }, on, Act::Shell(!on));
        if on {
            if let Some(o) = config::option("autostart") { y = self.option(k, x, y, w, o); }
            y += 10.0;
            y += self.door(k, "Look", "Templates, colours, light and dark, wallpaper", Act::Page("look"), x, y, w);
            y += self.door(k, "Bar and Start", "The bar, the dock and Start", Act::Page("bar"), x, y, w);
            y += self.door(k, "Windows and keys", "Overview, places for windows, shortcuts", Act::Page("windows"), x, y, w);
        } else {
            y += 14.0;
            k.say("What changes while it is on", x + 2.0, y, w, bold(15.0), t.strong);
            y += 32.0;
            for s in ["The Windows key opens the Start of Hyper-Suite, Win + R its run box and Ctrl + Shift + Esc its Task Manager. You can give each key back to Windows.", "Alt + Space opens a panel with volume, music and switches.", "Windows and your apps follow its theme, dark or light. You can turn that off under Look.", "What it hides or replaces, such as the taskbar, comes back when you turn it off.", "If it ever stops working, press Ctrl + Alt + Del, open the Task Manager and end Hyper-Suite. The taskbar comes back by itself."] {
                let h = height(s, text(13.0), w - 34.0);
                c.glyph(sign::CHECK, rect(x, y, 22.0, 20.0), 11.0, t.ash);
                c.lines(s, rect(x + 28.0, y, w - 34.0, h + 2.0), text(13.0), t.text);
                y += h + 9.0;
            }
        }
        y + 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, settings::{AREAS, DESK, OF_THE_DESKTOP, PAGES, areas, there}, ui::{win, win::Style}};
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP}};
    /// Without the desktop only pages and options are there that do something, and each word starts a tool
    #[test]
    fn off_until_somebody_wants_it() {
        monkey::apart("deskoff");
        for k in OF_THE_DESKTOP { assert!(config::option(k).is_some(), "{k}"); }
        for t in TOOLS { assert!(include_str!("../../src/main.rs").contains(&format!("\"--{}\"", t.4)), "{} cannot be started", t.1); }
        for (theme, w) in [("dark", 1080), ("light", 640)] { for on in [false, true] {
            DESK.set(on);
            monkey::furnish(true, theme);
            for page in PAGES.iter().map(|p| p.0).filter(|p| !p.is_empty() && there(p)) {
                let (me, v) = win::open(Settings::new(page, 1.0), Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 740 }, owner: None }).unwrap();
                let mut v = v.borrow_mut();
                v.me = me;
                v.resize();
                v.paint();
                let has = |a: Act| v.hots.iter().any(|h| h.1 == a);
                // The list beside the page only leads to pages that are there
                for h in &v.hots {
                    if let Act::Page(p) = h.1 { assert!(there(p), "{page} leads to {p}"); }
                    if let Act::Opt(o, _) | Act::Slide(o) = &h.1 { assert!(on || !OF_THE_DESKTOP.contains(o), "{page}: {o} does nothing"); }
                }
                if page == "desktop" { assert!(has(Act::Shell(!on)) && has(Act::Opt("autostart", "on".into())) == on || has(Act::Opt("autostart", "off".into())) == on); }
                if matches!(page, "desktop" | "tools" | "look" | "home" | "idle" | "system") {
                    let tall = v.tall.max(740.0);
                    v.h = tall;
                    v.surface.size(w, tall as i32);
                    let l = monkey::smudges(|| v.paint());
                    assert!(l.is_empty(), "{page} {w}: {l:?}");
                    if page == "tools" { assert!(v.hots.iter().any(|h| h.1 == Act::Native(false))); }
                    v.surface.save(&format!("desk-{}-{page}-{theme}-{w}.bmp", if on { "on" } else { "off" }));
                }
                drop(v);
                win::close(me);
            }
            assert_eq!(areas().count(), if on { AREAS.len() } else { AREAS.len() - 3 });
        } }
        DESK.set(true);
    }
}
