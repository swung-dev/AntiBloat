//! Wallpaper page and sharing of looks.
use super::{Act, Settings, kit::Kit, pages::small_desktop};
use crate::{config::{self, cfg}, sys, ui::{draw::*, field, themes, wall}};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use windows::Win32::Foundation::HWND;

pub type Offered = Vec<(&'static str, String)>;

/// Preview of a generated wallpaper. Drawn on a thread, `None` until it is ready.
pub(super) fn small(me: HWND, kind: usize, seed: u32, i: wall::Inks) -> Option<Rc<Image>> {
    type Key = (usize, u32, u32, bool);
    thread_local!(static KEPT: RefCell<BTreeMap<Key, Option<Rc<Image>>>> = const { RefCell::new(BTreeMap::new()) });
    static READY: std::sync::Mutex<Vec<(Key, crate::sys::media::Pixels)>> = std::sync::Mutex::new(vec![]);
    let key = (kind, seed, i.light, i.white);
    let paint = move || wall::paint(wall::KINDS[kind].id, 400, 225, seed, i);
    KEPT.with_borrow_mut(|k| {
        if let Ok(mut l) = READY.lock() { for (key, p) in l.drain(..) { k.insert(key, Some(Rc::new(Image::new(p.w, p.h, p.data)))); } }
        if k.len() > 80 { k.clear(); }
        k.entry(key).or_insert_with(|| {
            if crate::DRY { let p = paint(); return Some(Rc::new(Image::new(p.w, p.h, p.data))); }
            let me = me.0 as isize;
            std::thread::spawn(move || { let p = paint(); if let Ok(mut l) = READY.lock() { l.push((key, p)); } crate::ui::win::post(HWND(me as _), super::DRAWN, 0, 0); });
            None
        }).clone()
    })
}

/// Icon, name, text, and the option or page behind the button
const NEWS: &[(&str, &str, &str, &str)] = &[
    ("\u{EA99}", "Clean up goes much deeper", "20 places, from logs of Windows to caches of every browser and program. Often many GB.", "page:clean"),
    ("\u{E896}", "Apps in sets", "Basics, Gaming, Code, Create or AI with one press. Claude and ChatGPT bring their command line tools.", "page:get"),
    ("\u{E9D9}", "Fewer processes", "What the debloater switches off stops at once, and four new entries save more. Run it again to end what is left from before.", "page:debloat"),
    ("\u{E950}", "Task Manager no longer freezes", "It keeps answering when other programs use the whole processor.", ""),
    ("\u{E91B}", "New wallpapers, also animated", "A black hole, planets, liquid metal, silk and more. Animated ones stop as soon as nobody can see them.", "page:wall"),
    ("\u{E790}", "Black is black", "No theme tints the background any more. They only change the accents.", "page:look"),
    ("\u{E896}", "Many more apps to get", "Over 130 programs, with Discord PTB and Canary.", "page:get"),
    ("\u{E7BA}", "Defender, SmartScreen and UAC", "They can be turned off now, at the end of the debloater. Recommended: keep them on.", "page:debloat"),
    ("\u{EA99}", "X-Lite level", "Removes what Windows X-Lite removes, on top of Maximum. Read the red lines first.", "page:debloat"),
    ("\u{E916}", "Smoother animations", "Everything slides out of the bar in one movement. You can turn them down here.", "page:look"),
    ("\u{E91B}", "AntiBloat picks your wallpaper", "Black pictures in the dark theme, white ones in the light theme. Anime, space, nature and more, changed as often as you like.", "page:wall"),
    ("\u{E72E}", "Mullvad moved", "It has its own page in the panel and here in the settings. The lock in the bar is optional now.", "page:vpn"),
    ("\u{E7F4}", "Apps open where you are", "Start an app on Desktop 2 and it stays on Desktop 2.", "apps_here"),
    ("\u{E767}", "Spotify's own volume", "The slider on the Music page now moves the one in Spotify. Restart Spotify once.", "page:link"),
    ("\u{EA18}", "More telemetry removed", "15 new entries in the debloater.", "page:debloat"),
    ("\u{E8B7}", "Files can do more", "Batch rename with F2, disk usage, duplicates, two folders side by side, and folder colours.", "files_colors"),
    ("\u{E70F}", "Notepad can do more", "Ctrl + Shift + P finds every command. A folder at the side, search in all files, a page for Markdown, comparing, a map, printing.", ""),
    ("\u{E8B9}", "Viewer", "Press X to cut a picture and C to compare two. What you save is a copy, without place and camera.", ""),
    ("\u{E9D9}", "Task Manager", "New pages for slowdowns and connections, and a small overlay with the load.", "meter"),
    ("\u{E714}", "Films of the screen", "Type film in Start, choose an area, press Stop. The ruler beside it measures between edges.", "film_sound"),
    ("\u{E767}", "Sound on the wallpaper", "Bars along the lower edge that move with your music.", "page:desk"),
    ("\u{E8D7}", "App permissions", "Which app may use your microphone, camera or location, and when it last did.", "page:rights"),
    ("\u{E74D}", "What a program left behind", "After its uninstaller AntiBloat finds folders, shortcuts and autostart that stayed. In the settings under Apps.", "page:apps"),
    ("\u{E8A9}", "A setup for a new PC", "One file with what you took out of Windows, your programs and your look.", "page:get"),
    ("\u{E121}", "On the wallpaper", "A clock with five faces, the song and its words, weather, month, load, a photo, days until something, your last note.", "page:desk"),
    ("\u{E7C4}", "All windows at a glance", "An overview, our own Alt + Tab, places for windows with Shift, corners that do something, rules for apps. Keep an eye on any window as a small live picture.", "page:windows"),
    ("\u{E7A8}", "Pictures of the screen", "Choose, draw on it, hide something, copy its text, pin it. In Start under screenshot, and on the key Print if you like.", "key_print"),
    ("\u{E81E}", "Scenes", "How everything is right now, under a name: look, volume, VPN, open apps in their places. And back again.", "page:scenes"),
    ("\u{E90E}", "The dock can do more", "Left or right, on all screens, with the Recycle Bin, folders, gaps and numbers. Drop files on an icon.", "page:dock"),
    ("\u{E8A7}", "Space shows a file", "In Files: a picture, a text or what is in a folder, without opening it.", "files_peek"),
    ("\u{E70B}", "Quick note", "A small sheet below the bar. Or type note and what you want to keep in Start.", "page:keys"),
    ("\u{E8F1}", "Shelf", "Drop files on the bar and drag them on from there later.", "shelf"),
    ("\u{E753}", "The bar can do more", "Weather, the words of the song, copying, a text of your own, and the order you like.", "page:bar"),
    ("\u{E896}", "Get apps", "49 good programs for a new PC. Tick them and press once.", "page:get"),
    ("\u{E72E}", "What it touches", "Every change, file and connection of AntiBloat on one page.", "page:trust"),
    ("\u{E895}", "New versions", "AntiBloat tells you when there is one. It asks GitHub once a day and sends nothing about you.", "updates"),
    ("\u{E790}", "Themes for everything", "Fourteen themes, five templates, frosted glass, icon styles and fonts. One press changes every window of AntiBloat.", "page:look"),
    ("\u{E91B}", "Wallpapers it paints itself", "Hills, waves, an aurora and more, in the colours of your theme and in the size of your screen. Your own comes back exactly.", "page:wall"),
    ("\u{E8D6}", "Music you can see", "The page Music moves with the real sound of your player. Press the cover for the whole page. A right click there changes the kind.", "music_show"),
    ("\u{E72E}", "Mullvad in the panel", "Change the location, connect and disconnect without opening Mullvad.", "page:vpn"),
    ("\u{E721}", "Start answers", "Try 15% of 80, 5 ft in cm, 10 min, :heart, nord, lock, yt cats or vpn sweden.", "page:launcher"),
    ("\u{E8C8}", "Clipboard history", "Everything you copied, in Start under clip. In memory only, and nothing from password managers.", "clips"),
    ("\u{E767}", "Volume in the bar", "The middle of the bar shows it instead of the box of Windows.", "live_volume"),
    ("\u{E720}", "Who listens, who watches", "A dot in the bar while a program uses your microphone or camera, with its name.", "live_privacy"),
    ("\u{EA18}", "Guard for autostart", "When a program enters itself into autostart you hear about it, and can say no.", "watch_start"),
    ("\u{E88E}", "Drives", "A stick you plug in shows in the bar and opens with a press.", "live_devices"),
];

impl Settings {
    pub(super) fn news(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "What's new", "Everything here is optional. What is off costs nothing.");
        for (s, name, about, how) in NEWS {
            if *how == "page:vpn" && !super::there("vpn") { continue; }
            let r = rect(x, y, w, 72.0);
            k.card(r);
            c.glyph(s, rect(r.x + 8.0, r.y, 44.0, r.h), 18.0, t.strong);
            c.text(name, rect(r.x + 58.0, r.y + 11.0, w - 220.0, 21.0), medium(14.0), t.strong, Align::Left);
            c.lines(about, rect(r.x + 58.0, r.y + 32.0, w - 190.0, 36.0), text(12.0), t.ash);
            if let Some(p) = how.strip_prefix("page:") { k.button("Look", r.right() - 16.0, r.y + 20.0, false, Act::Page(super::PAGES.iter().map(|x| x.0).find(|x| *x == p).unwrap_or("look"))); } else if let Some(o) = config::option(how) {
                let on = !matches!(cf.get(o.key), "off");
                let to = if matches!(o.kind, config::Kind::Toggle) { if on { "off" } else { "on" } } else if on { "off" } else { "bars" };
                k.switch(r.right() - 58.0, r.y + 25.0, on, true, Act::Opt(o.key, to.into()));
            }
            y += 78.0;
        }
        y + 30.0
    }
    pub(super) fn look_at_wall(&mut self) {
        if self.engine.is_none() && !crate::DRY { self.engine = crate::alive::engine(); }
        let own = sys::walls::on().then(|| sys::walls::files(crate::ui::dark()).into_iter().next()).flatten().map(|f| f.to_string_lossy().to_string());
        let Some(f) = own.or_else(|| (!crate::DRY).then(sys::look::path_of_main).flatten()) else { return self.shown = None };
        if self.shown.as_ref().is_some_and(|s| s.0 == f) { return; }
        let small = crate::viewer::picture::read(std::path::Path::new(&f)).ok().and_then(|r| r.film.into_iter().next()).and_then(|p| { let p = p.0; let k = 640.0 / p.w.max(1) as f32; crate::viewer::picture::smaller((p.w, p.h, &p.data), 640, ((p.h as f32 * k) as u32).max(1)) });
        self.shown = small.map(|p| (f, std::rc::Rc::new(Image::new(p.w, p.h, p.data))));
    }
    fn chosen(&self) -> Option<sys::walls::Pick> { sys::walls::on().then(|| sys::walls::state().of(crate::ui::dark()).first().cloned()).flatten() }
    fn chooser(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        use sys::walls;
        let (c, t, cf) = (k.c, k.t, cfg());
        let on = cf.on("wall_auto");
        let (pw, ph) = (352.0, 198.0);
        let r = rect(x, y, w, ph + 28.0);
        k.card(r);
        let p = rect(x + 14.0, y + 14.0, pw, ph);
        let round = t.corner.min(10.0);
        c.round(p, round, t.fold);
        match &self.shown { Some((_, i)) => { let high = i.h as f32 * pw / i.w as f32; if high >= ph { c.clipped(p, || c.image(i, rect(p.x, p.y - (high - ph) / 2.0, pw, high), 0.0, 1.0)); } else { let wide = i.w as f32 * ph / i.h as f32; c.clipped(p, || c.image(i, rect(p.x - (wide - pw) / 2.0, p.y, wide, ph), 0.0, 1.0)); } } None => c.glyph("\u{E91B}", p, 28.0, t.ash) }
        c.edge(p, round, t.line, 1.0);
        let (lx, lw) = (p.right() + 24.0, r.right() - p.right() - 44.0);
        k.switch(r.right() - 58.0, y + 20.0, on, true, Act::Opt("wall_auto", if on { "off" } else { "on" }.into()));
        c.lines("Let AntiBloat choose your wallpaper", rect(lx, y + 16.0, lw - 60.0, 44.0), bold(15.0), t.strong);
        let pick = self.chosen();
        let kind = |p: &walls::Pick| walls::KINDS.iter().find(|k| k.key == p.kind).map_or("Painted by AntiBloat".to_string(), |k| format!("{}, from wallhaven.cc", k.name));
        let about = match (&self.note, &pick, on) { (Some(n), ..) => n.clone(), (_, Some(p), _) => kind(p), (_, None, true) => "Looking for the first one".into(), _ => "All black in the dark theme, all white in the light one. Your own picture comes back when you switch it off.".into() };
        c.lines(&about, rect(lx, y + 64.0, lw, 60.0), text(12.5), t.ash);
        if on {
            let top = r.bottom() - 90.0;
            let main = width("Another one", medium(13.0)) + 30.0;
            k.button("Another one", lx + main, top, true, Act::NextWall);
            if let Some(p) = &pick {
                let never = width("Never this one", medium(13.0)) + 30.0;
                k.button("Never this one", lx + main + 8.0 + never, top, false, Act::NeverWall);
                let keep = width("Keep a copy", medium(13.0)) + 30.0;
                k.button("Keep a copy", lx + keep, top + 40.0, false, Act::KeepWall);
                if !p.page.is_empty() { let from = width("Where it is from", medium(13.0)) + 30.0; k.button("Where it is from", lx + keep + 8.0 + from, top + 40.0, false, Act::WallPage); }
            }
        }
        y = r.bottom() + 16.0;
        if !on { return y; }
        k.say("What it may show", x, y, w, bold(14.0), t.strong);
        y += 28.0;
        let mut xx = x;
        for (key, name) in walls::KINDS.iter().map(|k| (k.key, k.name)).filter(|_| cf.on("wall_web")).chain([(walls::PAINTED, "Painted by AntiBloat")]) {
            let on = walls::may(key) || !cf.on("wall_web");
            let cw = width(name, medium(13.0)) + 28.0;
            if xx + cw > x + w { xx = x; y += 40.0; }
            let (b, a) = (rect(xx, y, cw, 32.0), Act::Opt(key, if on { "off" } else { "on" }.into()));
            c.round(b, t.corner.min(16.0), if on { t.accent } else if k.over(&a) { t.over() } else { t.fold });
            c.text(name, b, medium(13.0), if on { t.on_accent } else { t.text }, Align::Center);
            if cf.on("wall_web") { k.hot(b, a); }
            xx += cw + 8.0;
        }
        y += 48.0;
        for o in super::options("wall").filter(|o| matches!(o.key, "wall_every" | "wall_tone" | "wall_each" | "wall_web")) { y = self.option(k, x, y, w, o); }
        y + 20.0
    }
    fn animated(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let cf = cfg();
        k.say("Animated", x, y + 4.0, w, bold(15.0), k.t.strong);
        k.say("Works with every wallpaper: generated ones move by themselves, pictures drift a little and get dust in the air, videos play.", x, y + 27.0, w, text(12.5), k.t.ash);
        y += 56.0;
        for o in super::options("wall").filter(|o| o.key == "wall_live" || cf.on("wall_live") && (o.key.starts_with("wall_live") || o.key == "wall_film")) { y = self.option(k, x, y, w, o); }
        if cf.on("wall_live") && let Some(e) = self.engine.as_ref().map(|e| e.to_string_lossy().to_string()).filter(|e| e != cf.get("wall_film")) { k.button("Use the videos of Wallpaper Engine", x + w, y + 2.0, false, Act::Opt("wall_film", e)); y += 44.0; }
        y + 14.0
    }
    pub(super) fn walls(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "Wallpaper", "Your own picture is noted and comes back exactly as it was.");
        if sys::look::moving_pictures() && (cf.on("wall_auto") || cf.get("wall") != "own") { y += c.lines("Windows shows a slide show or Spotlight at the moment, and AntiBloat would end that for good. Choose a single picture in the Windows settings first, then it can be painted over and brought back.", rect(x, y, w, 60.0), text(12.5), t.warn) + 14.0; }
        y = self.chooser(k, x, y, w);
        y = self.animated(k, x, y, w);
        if cf.on("wall_auto") { return y + 20.0; }
        k.say("Or choose one yourself", x, y + 4.0, w, bold(15.0), t.strong);
        k.say("Made by your graphics card, for the size of your screen.", x, y + 27.0, w, text(12.5), t.ash);
        y += 56.0;
        let inks = crate::ui::wall::inks(t.dark);
        let (n, gap) = (3usize, 14.0);
        let cw = (w - gap * (n as f32 - 1.0)) / n as f32;
        let (ph, high) = (cw * 9.0 / 16.0, cw * 9.0 / 16.0 + 40.0);
        let round = t.corner.min(12.0);
        for (i, (id, name)) in [("own", "Yours")].into_iter().chain(wall::KINDS.iter().map(|k| (k.id, k.name))).enumerate() {
            let r = rect(x + (i % n) as f32 * (cw + gap), y + (i / n) as f32 * high, cw, ph);
            if !k.seen(r.y, high) { continue; }
            let (a, on) = (Act::Opt("wall", id.to_string()), cf.get("wall") == id);
            if i == 0 { c.round(r, round, t.fold); c.glyph("\u{E91B}", r, 26.0, t.ash); } else { if let Some(p) = small(self.me, i - 1, cf.wall_seed, inks) { c.image(&p, r, round, 1.0); } else { c.round(r, round, t.fold); } }
            if on { c.edge(r.inset(-3.0), round + 3.0, t.accent, 1.8); } else if k.over(&a) { c.edge(r.inset(-3.0), round + 3.0, t.faint, 1.5); }
            c.text(name, rect(r.x, r.bottom() + 6.0, cw, 20.0), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text }, Align::Center);
            k.hot(r, a);
        }
        let i = wall::KINDS.len() + 1;
        let r = rect(x + (i % n) as f32 * (cw + gap), y + (i / n) as f32 * high, cw, ph);
        let a = Act::NextWall;
        c.round(r, round, if k.over(&a) { t.over() } else { t.card });
        c.glyph("\u{E8B1}", rect(r.x, r.y, r.w, r.h - 22.0), 22.0, t.strong);
        c.text("Others of each", rect(r.x, r.y + r.h / 2.0 + 14.0, r.w, 20.0), medium(12.5), t.text, Align::Center);
        k.hot(r, a);
        y += (i / n + 1) as f32 * high + 4.0;
        y + 40.0
    }

    pub(super) fn sharing(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        k.say("Share your look", x, y, w, bold(15.0), t.strong);
        k.say("One line of text with colours, shapes and sizes. No programs, no files, no names.", x, y + 23.0, w, text(12.5), t.ash);
        y += 52.0;
        if let Some(o) = &self.offered {
            let get = |key: &str| o.iter().find(|v| v.0 == key).map_or_else(|| cfg().get(key).to_string(), |v| v.1.clone());
            let look = themes::find(&get("colors"));
            let dark = match get("theme").as_str() { "light" => false, "dark" => true, _ => t.dark };
            let r = rect(x, y, w, 176.0);
            k.card(r);
            let s = rect(r.x + 14.0, r.y + 14.0, 263.0, 148.0);
            let kind = wall::KINDS.iter().position(|n| n.id == get("wall")).unwrap_or(0);
            if let Some(p) = small(self.me, kind, o.iter().find(|v| v.0 == "seed").and_then(|v| v.1.parse().ok()).unwrap_or(2), crate::ui::wall::inks(dark)) { c.image(&p, s, t.corner.min(10.0), 1.0); } else { c.round(s, t.corner.min(10.0), t.fold); }
            small_desktop(c, s, &look.half(dark), get("design") == "linux");
            let tx = s.right() + 20.0;
            c.text(look.name, rect(tx, r.y + 18.0, w - 310.0, 24.0), bold(16.0), t.strong, Align::Left);
            c.lines(&format!("{} settings of the look, {}. Yours stays one press away.", o.len(), if dark { "dark" } else { "light" }), rect(tx, r.y + 46.0, w - 310.0, 60.0), text(12.5), t.ash);
            let b = k.button("Use it", r.right() - 16.0, r.bottom() - 48.0, true, Act::TakeLook);
            k.button("Leave it", b - 8.0, r.bottom() - 48.0, false, Act::LeaveLook);
            y += 190.0;
        }
        let r = rect(x, y, w, 66.0);
        k.card(r);
        let mut right = r.right() - 16.0;
        for (label, a) in [("Make a picture", Act::Postcard), ("Use a look", Act::PasteLook), ("Copy my look", Act::CopyLook)] { right = k.button(label, right, y + 17.0, false, a) - 8.0; }
        if self.mine.is_some() { right = k.button("Back to mine", right, y + 17.0, true, Act::BackLook) - 8.0; }
        c.text(self.note.as_deref().unwrap_or("Copy it and paste it anywhere"), rect(x + 18.0, y, (right - x - 26.0).max(0.0), 66.0), text(12.5), if self.note.is_some() { t.strong } else { t.ash }, Align::Left);
        y + 90.0
    }

    pub(super) fn act_look(&mut self, a: Act) {
        self.note = None;
        match a {
            Act::NextWall | Act::NeverWall if cfg().on("wall_auto") => { self.note = Some("Looking for another one".into()); if !crate::DRY { crate::ui::win::post(crate::ui::win::hub(), crate::shell::WALLS, if a == Act::NeverWall { 2 } else { 1 }, 0); } }
            Act::WallPage => if let Some(p) = self.chosen().filter(|p| p.page.starts_with("https://wallhaven.cc/w/")) { sys::start(&p.page, ""); },
            Act::KeepWall => if let Some(f) = sys::walls::files(crate::ui::dark()).into_iter().next() && let Some(d) = pictures() {
                let to = crate::files::ops::free(&d.join(f.file_name().map(|n| n.to_string_lossy().replace("picked-", "wallpaper ")).unwrap_or_default()));
                self.note = Some(match std::fs::create_dir_all(&d).and_then(|_| std::fs::copy(&f, &to)) { Ok(_) => "A copy is in Pictures, AntiBloat".into(), Err(e) => format!("It could not be copied: {e}") });
            },
            Act::NextWall => { config::change(|c| c.wall_seed = c.wall_seed % 9999 + 1); self.announce(); }
            Act::CopyLook => { let ok = field::copy(self.me, &cfg().look_code()); self.note = Some(if ok { "Copied. Paste it anywhere".into() } else { "The clipboard is in use, try again".into() }); }
            Act::PasteLook => match field::pasted(self.me).ok_or("Copy a look first, it begins with AB1-".to_string()).and_then(|s| config::read_look(&s)) { Ok(l) => self.offered = Some(l), Err(e) => self.note = Some(e) },
            Act::TakeLook => if let Some(l) = self.offered.take() { self.mine = config::read_look(&cfg().look_code()).ok(); self.wear(&l); },
            Act::BackLook => if let Some(l) = self.mine.take() { self.wear(&l); },
            Act::LeaveLook => self.offered = None,
            Act::Postcard => {
                let me = self.me.0 as isize;
                self.note = Some("Painting".into());
                std::thread::spawn(move || {
                    let done = crate::shell::postcard::make(None, None, 3, 1.25).map(|p| { let copied = crate::shell::postcard::to_clipboard(windows::Win32::Foundation::HWND(me as _), &p); (copied, keep(&p)) });
                    crate::ui::win::post(windows::Win32::Foundation::HWND(me as _), super::PAINTED, Box::into_raw(Box::new(match done { Some((_, Some(f))) => { sys::ourselves(&format!("--view \"{}\"", f.display())); "Copied, and saved in Downloads".to_string() } Some((true, None)) => "Copied. Paste it anywhere".into(), _ => "That did not work".into() })) as usize, 0);
                });
            }
            _ => {}
        }
    }
    fn wear(&mut self, l: &Offered) {
        config::change(|c| { for (k, v) in l { if *k == "seed" { c.wall_seed = v.parse().unwrap_or(0); } else { c.set(k, v); } } });
        self.announce();
        self.frame_colors();
    }
}
fn pictures() -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); Some(std::path::PathBuf::from(s?).join("AntiBloat")) }
}
/// Unused file name in Downloads
fn keep(p: &crate::sys::media::Pixels) -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let d = unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok()?; windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); std::path::PathBuf::from(s) };
    let to = crate::files::ops::free(&d.join("AntiBloat desktop.png"));
    crate::viewer::picture::save((p.w, p.h, &p.data), &to).ok()?;
    Some(to)
}
