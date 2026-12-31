//! Wallpaper page and sharing of looks.
use super::{Act, Settings, kit::Kit, templates::{mini, plain}};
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
    ("\u{E756}", "hTerm and Claude Code", "Frames stay whole, Shift + Enter is a new line, and the menu beside + starts the assistants you have installed.", "open:term"),
    ("\u{E72E}", "Allow Hyper", "When Windows Security does not let Hyper save, one button asks Windows to allow it. What could not be saved waits until then.", "page:system"),
    ("\u{E734}", "AntiBloat is Hyper now", "A new name, a new sign, and one style of icons in black and white. Your settings, tabs and sign-ins came along.", "page:look"),
    ("\u{E72E}", "How private", "hBrowser has one choice for it: Everyday, Strict or Maximum. It can forget a site a minute after you have closed it, and keeps the ones you sign in to.", "open:web"),
    ("\u{E720}", "Your voice in stereo", "In the menu of the icon of hCord: two channels, unfiltered. Use headphones with it.", "open:cord"),
    ("\u{E962}", "hBlur", "The blur of the pointer is one soft smear now, and its strength can be set.", "page:look"),
    ("\u{E8BD}", "hCord", "Discord in our design and in a window of its own, without the shop around it. Stays beside the clock, and mutes from every program during a call.", "open:cord"),
    ("\u{E774}", "hBrowser, new from the ground", "On Mozilla's engine instead of the one of Edge. Limits for memory and processor, Leak Guard, Airlock, Spaces, Hyper Private and more.", "open:web"),
    ("\u{E8D6}", "hMusic", "Another look for Spotify: colours, glass, pictures, GIFs or films behind it, letters, motion and plugins. Seen at once, taken out at any time.", "open:music"),
    ("\u{E823}", "Background", "What runs without a window, and whether anybody needs it. End it, or keep it closed.", "idle"),
    ("\u{E977}", "This PC", "Screens, sound, network, Bluetooth, power, mouse and keyboard, without Windows' own Settings.", "page:screens"),
    ("\u{E8B7}", "Files in every program", "Programs open and save with Files instead of the window of Windows. Nothing is loaded into them.", "files_pick"),
    ("\u{E8B0}", "Mouse pointers and blur", "Two sets of pointers, white and black, and a trail when the pointer moves fast.", "page:look"),
    ("\u{E756}", "Win + R", "Our own run box. It finishes names of programs and folders and remembers what you ran.", "key_run"),
    ("\u{E756}", "hTerm", "A terminal with tabs, splits and search, in the colours of your desktop. PowerShell, Command Prompt, Git Bash and WSL.", "open:term"),
    ("\u{E8D6}", "hBoard", "A soundboard with keys. Into your microphone through Voicemeeter or VB-CABLE, with Spotify if you like.", "open:board"),
    ("\u{E7C8}", "hClip", "Press a key in a game, and the last seconds are saved. Records as well, and takes your keys, quality and folder over from OBS.", "open:clip"),
    ("\u{E774}", "Browsers without the extras", "Edge, Chrome, Brave and Firefox on one page: no offers, no AI, no usage data, less memory. And your secure DNS stays on.", "page:browsers"),
    ("\u{EC4A}", "Optimize", "For games, for everyday use or for a weak PC. One list, chosen for this PC, with few processes and nothing that cannot be undone.", "page:optimize"),
    ("\u{E7FC}", "A boost while you play", "Programs behind the game step back, and Windows gives full power. What you hear, record or steer with is left alone, and so is the game.", "boost"),
    ("\u{E8D6}", "A player Windows can choose", "Hyper Viewer stands under \"Open with\" for music, videos and pictures. Make it the default app under Files, for each type.", "page:files"),
    ("\u{E8FD}", "Settings with room to breathe", "Eleven areas instead of 21 pages, closed groups, the rare settings behind one line, and a search for all of them at the upper left.", "page:debloat"),
    ("\u{E8B7}", "Files looks like File Explorer", "Columns with lines, exact sizes and dates, yellow folders, groups that fold, and the letters of Windows.", "page:files"),
    ("\u{F246}", "Two templates, and your own", "WinLix, or like Windows 11 with a wallpaper of its own. Save your look under a name, and go back to what you had.", "page:templates"),
    ("\u{F406}", "A full snipping tool", "Win + Shift + S: rectangle, window, whole screen or freehand. Copied and saved at once, and a press on the card opens the editor.", "shot_save"),
    ("\u{E790}", "Colours go everywhere", "A theme reaches the whole desktop and every window. Switch it off to keep black as it is. An accent colour only changes marks, switches and buttons.", "color_all"),
    ("\u{E9D9}", "The debloater tells you what is left", "Changes that wait for a restart, and Defender when Tamper Protection keeps it on. Gaming Services can go, too.", "page:debloat"),
    ("\u{E945}", "Uses much less", "The desktop, the sound bars and the animated wallpaper need a fraction of the processor time. Task Manager explains what Windows' own processes do.", "page:system"),
    ("\u{E91B}", "A gallery of wallpapers", "Browse by category, search, keep favourites. Categories are exact now, and Wallpaper Engine's videos and scenes show up, too.", "page:wall"),
    ("\u{E753}", "Pictures come alive", "Depth that follows the pointer, and rain, snow, petals or stars to match the picture. Under Wallpaper, Animated.", "wall_live"),
    ("\u{EA99}", "Clean up goes much deeper", "20 places, from logs of Windows to caches of every browser and program. Often many GB.", "page:clean"),
    ("\u{E896}", "Apps in sets", "Basics, Gaming, Code, Create or AI with one press. Claude and ChatGPT bring their command line tools.", "page:get"),
    ("\u{E9D9}", "Fewer processes", "What the debloater switches off stops at once, and four new entries save more. Run it again to end what is left from before.", "page:debloat"),
    ("\u{E950}", "Task Manager no longer freezes", "It keeps answering when other programs use the whole processor.", ""),
    ("\u{E91B}", "New wallpapers, also animated", "A black hole, planets, liquid metal, silk and more. Animated ones stop as soon as nobody can see them.", "page:wall"),
    ("\u{E790}", "Black is black", "Themes can leave the background alone and only change the accents.", "color_all"),
    ("\u{E896}", "Many more apps to get", "Over 130 programs, with Discord PTB and Canary.", "page:get"),
    ("\u{E7BA}", "Defender, SmartScreen and UAC", "They can be turned off now, at the end of the debloater. Recommended: keep them on.", "page:debloat"),
    ("\u{EA99}", "X-Lite level", "As few processes as Windows allows, and they stay off. Read the red lines first.", "page:debloat"),
    ("\u{E916}", "Smoother animations", "Everything slides out of the bar in one movement. You can turn them down here.", "page:look"),
    ("\u{E91B}", "Hyper picks your wallpaper", "Black pictures in the dark theme, white ones in the light theme. Anime, space, nature and more, changed as often as you like.", "page:wall"),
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
    ("\u{E74D}", "What a program left behind", "After its uninstaller Hyper finds folders, shortcuts and autostart that stayed. In the settings under Apps.", "page:apps"),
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
    ("\u{E72E}", "What it touches", "Every change, file and connection of Hyper on one page.", "page:trust"),
    ("\u{E895}", "New versions", "Hyper tells you when there is one. It asks GitHub once a day and sends nothing about you.", "updates"),
    ("\u{E790}", "Themes for everything", "Nineteen themes, frosted glass, icon styles and fonts. One press changes every window of Hyper.", "page:look"),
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
        let all = self.open.contains("more:news");
        for (n, (s, name, about, how)) in NEWS.iter().enumerate() {
            if *how == "page:vpn" && !super::there("vpn") { continue; }
            if n == 6 { y += self.fold(k, "more:news", if all { "Only the newest" } else { "From earlier versions" }, "", ("", t.ash), x, y, w); }
            if n >= 6 && !all { break; }
            let r = rect(x, y, w, 72.0);
            k.card(r);
            c.glyph(s, rect(r.x + 8.0, r.y, 44.0, r.h), 18.0, t.strong);
            c.text(name, rect(r.x + 58.0, r.y + 11.0, w - 220.0, 21.0), medium(14.0), t.strong, Align::Left);
            c.lines(about, rect(r.x + 58.0, r.y + 32.0, w - 190.0, 36.0), text(12.0), t.ash);
            if let Some(a) = how.strip_prefix("open:") { k.button("Open", r.right() - 16.0, r.y + 20.0, false, Act::Own(a)); } else if let Some(p) = how.strip_prefix("page:") { k.button("Look", r.right() - 16.0, r.y + 20.0, false, Act::Page(super::PAGES.iter().map(|x| x.0).find(|x| *x == p).unwrap_or("look"))); } else if let Some(o) = config::option(how) {
                let on = !matches!(cf.get(o.key), "off");
                let to = if matches!(o.kind, config::Kind::Toggle) { if on { "off" } else { "on" } } else if on { "off" } else { "bars" };
                k.switch(r.right() - 58.0, r.y + 25.0, on, true, Act::Opt(o.key, to.into()));
            }
            y += 78.0;
        }
        y + 30.0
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
            mini(c, s, &plain(|c| for (k, v) in o { c.set(k, v); }), dark);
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
            Act::CopyLook => { let ok = field::copy(self.me, &cfg().look_code()); self.note = Some(if ok { "Copied. Paste it anywhere".into() } else { "The clipboard is in use, try again".into() }); }
            Act::PasteLook => match field::pasted(self.me).ok_or("Copy a look first, it begins with AB1-".to_string()).and_then(|s| config::read_look(&s)) { Ok(l) => self.offered = Some(l), Err(e) => self.note = Some(e) },
            Act::TakeLook => if let Some(l) = self.offered.take() { self.mine = config::read_look(&cfg().look_code()).ok(); self.wear(&l); },
            Act::BackLook => if let Some(l) = self.mine.take() { self.wear(&l); },
            Act::LeaveLook => self.offered = None,
            Act::Postcard => {
                let me = self.me.0 as isize;
                self.note = Some("Painting".into());
                std::thread::spawn(move || {
                    let done = crate::shell::postcard::make((*cfg()).clone(), None, crate::shell::postcard::Show::Mine).map(|p| { let copied = crate::shell::postcard::to_clipboard(windows::Win32::Foundation::HWND(me as _), &p); (copied, keep(&p)) });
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
pub(super) fn pictures() -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); Some(std::path::PathBuf::from(s?).join("Hyper Desktop")) }
}
/// Unused file name in Downloads
fn keep(p: &crate::sys::media::Pixels) -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let d = unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok()?; windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); std::path::PathBuf::from(s) };
    let to = crate::files::ops::free(&d.join("Hyper desktop.png"));
    crate::viewer::picture::save((p.w, p.h, &p.data), &to).ok()?;
    Some(to)
}
