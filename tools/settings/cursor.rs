//! The page Cursor: shapes, colours and sizes of the mouse pointer for all of Windows, and a file of the user.
use super::{Act, Settings, kit::Kit, read::Told};
use crate::{config::{self, cfg}, sys::pointers::{self, ARROWS, Look, MIDDLES, OFTEN}, ui::{draw::*, sign}};
use windows::{Win32::{Foundation::HWND, System::Com::*, UI::Shell::{Common::COMDLG_FILTERSPEC, *}}, core::w};

const INKS: [(&str, &str); 10] = [("FFFFFF", "White"), ("101012", "Black"), ("accent", "Accent"), ("FF3B30", "Red"), ("FF9F0A", "Orange"), ("FFD60A", "Yellow"), ("30D158", "Green"), ("0A84FF", "Blue"), ("BF5AF2", "Purple"), ("FF2D92", "Pink")];

/// Asks for a file and makes a pointer of it. `Ok(false)`: nothing was chosen
fn choose(me: isize) -> Result<bool, String> {
    let pick = || unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Pointers and pictures"), pszSpec: w!("*.cur;*.ani;*.png;*.ico;*.gif;*.bmp;*.webp") }])?;
        d.Show(Some(HWND(me as _)))?;
        let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        windows::core::Result::Ok(s)
    };
    match pick() { Ok(p) => pointers::take(std::path::Path::new(&p)).map(|()| true), Err(_) => Ok(false) }
}

impl Settings {
    /// Something about the pointer was changed
    pub(super) fn point(key: &str) { if key.starts_with("pointer") || key == "accent" && cfg().get("pointer_ink") == "accent" { crate::sys::look::pointers(); } }
    pub(super) fn own_pointer(&mut self) { if crate::DRY { return; } let me = self.me.0 as isize; self.ask_as(COINIT_APARTMENTTHREADED, move || Told::Pointer(choose(me))); }
    pub(super) fn pointer_told(&mut self, r: Result<bool, String>) { match r { Ok(true) => { self.note = None; self.set("pointers", "file"); } Ok(false) => {} Err(e) => self.note = Some(format!("This file cannot be used: {e}")) } }

    pub(super) fn cursor(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, now) = (k.c, k.t, Look::chosen());
        y = self.head(k, x, y, w, "Cursor", "The mouse pointer for all of Windows, in every program. It changes at once and stays, also without the desktop. \u{22}Yours\u{22} brings back what you had before.");
        if let Some(n) = &self.note { y += c.lines(n, rect(x + 2.0, y, w - 4.0, 60.0), text(12.5), t.warn) + 12.0; }
        // How they look on a dark and on a light ground
        if now.shape != "own" {
            let look = if now.shape == "file" { Look { shape: "arrow".into(), ..now.clone() } } else { now.clone() };
            let half = (w - 8.0) / 2.0;
            for (side, ground) in [Color(0x1B1B1E, 1.0), Color(0xF1F1F3, 1.0)].into_iter().enumerate() {
                let r = rect(x + side as f32 * (half + 8.0), y, half, 72.0);
                c.round(r, t.corner.min(12.0), ground);
                c.edge(r, t.corner.min(12.0), t.line, 1.0);
                let each = (half - 16.0) / OFTEN.len() as f32;
                for (n, (which, _)) in OFTEN.iter().enumerate() { let d = 40.0f32.min(each - 4.0); pointers::sample(c, &look, *which, rect(r.x + 8.0 + n as f32 * each + (each - d) / 2.0, r.y + (72.0 - d) / 2.0, d, d)); }
            }
            y += 88.0;
        }
        let own = [("own", "Yours"), ("file", "Your own file")];
        for (title, l) in [("Clean", &MIDDLES[..]), ("Arrows", &ARROWS[..]), ("Others", &own[..])] {
            k.say(title, x + 2.0, y, w, bold(15.0), t.strong);
            y += 32.0;
            let per = ((w + 8.0) / 134.0).floor().max(2.0);
            let wide = (w + 8.0) / per - 8.0;
            for (n, (id, name)) in l.iter().enumerate() {
                let (col, row) = (n as f32 % per, (n as f32 / per).floor());
                let r = rect(x + col * (wide + 8.0), y + row * 112.0, wide, 104.0);
                if !k.seen(r.y, r.h) { continue; }
                let a = if *id == "file" { Act::OwnPointer } else { Act::Opt("pointers", id.to_string()) };
                let on = now.shape == *id;
                c.round(r, t.corner.min(12.0), if k.over(&a) { t.fold } else { t.card });
                if on { c.edge(r, t.corner.min(12.0), t.accent, 2.0); }
                k.hot(r, a);
                let at = rect(r.x + (wide - 48.0) / 2.0, r.y + 14.0, 48.0, 48.0);
                match *id {
                    "own" => c.glyph("\u{E8B0}", at, 24.0, t.ash),
                    "file" => c.glyph("\u{E8E5}", at, 24.0, t.ash),
                    // In the colour of the theme, so that all can be compared: the chosen one has its own colour above
                    _ => pointers::sample(c, &Look { shape: id.to_string(), ink: t.strong.a(1.0), edge: false, size: String::new() }, 0, at),
                }
                c.text(name, rect(r.x + 6.0, r.y + 74.0, wide - 12.0, 20.0), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text }, Align::Center);
                if on { c.glyph(sign::CHECK, rect(r.right() - 24.0, r.y + 6.0, 18.0, 18.0), 10.0, t.accent); }
            }
            y += (l.len() as f32 / per).ceil() * 112.0 + 12.0;
        }
        k.say("Colour and size", x + 2.0, y, w, bold(15.0), t.strong);
        y += 32.0;
        let (ink, each) = (cfg().get("pointer_ink").to_string(), ((w - 36.0) / INKS.len() as f32).min(44.0));
        k.card(rect(x, y, w, 56.0));
        for (n, (hex, _)) in INKS.iter().enumerate() {
            let a = Act::Opt("pointer_ink", hex.to_string());
            let r = rect(x + 18.0 + n as f32 * each, y + 14.0, 28.0, 28.0);
            let color = u32::from_str_radix(if *hex == "accent" { cfg().get("accent").to_string() } else { hex.to_string() }.as_str(), 16).unwrap_or(0xFFFFFF);
            if ink.eq_ignore_ascii_case(hex) || k.over(&a) { c.oval(rect(r.x - 3.0, r.y - 3.0, 34.0, 34.0), if ink.eq_ignore_ascii_case(hex) { t.accent } else { t.faint }, Some(2.0)); }
            c.oval(r, Color(color, 1.0), None);
            c.oval(r, t.line, Some(1.0));
            if *hex == "accent" { c.text("A", r, bold(12.0), crate::ui::themes::ink_on(Color(color, 1.0)), Align::Center); }
            k.hot(r, a);
        }
        y += 61.0;
        for key in ["pointer_ink", "pointer_edge", "pointer_size"] { if let Some(o) = config::option(key) { y = self.option(k, x, y, w, o); } }
        y + 8.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, ui::{win, win::Style}};
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP}};
    /// Every shape and colour can be reached, nothing overlaps, and in a test nothing is set in Windows
    #[test]
    fn every_pointer_can_be_chosen() {
        monkey::apart("cursor");
        for theme in ["dark", "light"] { for w in [640, 1080] {
            monkey::furnish(true, theme);
            let (me, v) = win::open(Settings::new("cursor", 1.0), Style { class: "Hyper.SettingsTest", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 0, top: 0, right: w, bottom: 1500 }, owner: None }).unwrap();
            {
                let mut v = v.borrow_mut();
                v.me = me;
                v.resize();
                v.paint();
                let has = |v: &Settings, a: Act| v.hots.iter().any(|h| h.1 == a);
                assert!(has(&v, Act::OwnPointer));
                // A colour for those of Windows would do nothing, so it takes ours
                v.act(Act::Opt("pointer_ink", "30D158".into()));
                assert_eq!(cfg().get("pointers"), "arrow");
                for (id, _) in ARROWS.iter().chain(&MIDDLES) { assert!(has(&v, Act::Opt("pointers", id.to_string())), "{id}"); }
                v.act(Act::Opt("pointers", "plus".into()));
                v.act(Act::Opt("pointer_ink", "FF3B30".into()));
                v.paint();
                assert_eq!(Look::chosen(), Look { shape: "plus".into(), ink: Color(0xFF3B30, 1.0), edge: true, size: "own".into() });
                let l = monkey::smudges(|| v.paint());
                assert!(l.is_empty(), "{theme} {w}: {l:?}");
                v.surface.save(&format!("cursor-{theme}-{w}.bmp"));
                v.pointer_told(Err("Windows cannot read this pointer".into()));
                assert!(v.note.as_ref().is_some_and(|n| n.contains("cannot read")));
                v.pointer_told(Ok(true));
                assert!(v.note.is_none() && cfg().get("pointers") == "file");
                v.act(Act::Opt("pointers", "own".into()));
            }
            win::close(me);
        } }
        // As versions before wrote it
        for (old, ink) in [("white", 0xFFFFFF), ("black", 0x101012)] { config::change(|c| { c.put("pointers", old); c.put("pointer_ink", "FFFFFF"); c.mend(); }); assert_eq!((Look::chosen().shape.as_str(), Look::chosen().ink.0), ("arrow", ink)); }
    }
}
