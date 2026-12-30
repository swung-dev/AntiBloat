//! The shell. A hidden window (the hub) receives Windows' events and updates the visible parts.
mod answers;
pub mod arrange;
mod bar;
pub mod boost;
mod clips;
mod corners;
mod dock;
mod eye;
mod goodbye;
mod hang;
mod hot;
mod hum;
mod island;
mod jot;
mod keyboard;
mod land;
mod launcher;
mod live;
pub mod menu;
mod meter;
mod order;
mod overview;
mod pages;
mod panel;
pub mod postcard;
mod preview;
pub mod search;
pub mod scenes;
mod shelf;
mod sums;
pub mod timers;
mod trail;
mod tray;
pub mod vpn;
pub mod widgets;
mod zones;

pub use bar::sound_sign;
pub use dock::start_mark;
pub use launcher::show_in_folder;
pub use menu::item;
use crate::{
    config::{self, cfg},
    sys::{guest, apps, bridge, discord, jump, kinds, audio, desktops, mullvad, own, spicetify, media::{Media, Pixels, Song}, stats::{self, Load, Meter, Net}, taskbar, watch, windows::{self as open, Window}},
    ui::{draw::Image, sign, win::{self, APP, DONE, View}},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::mpsc::{Sender, channel}, time::Duration};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Power::*, RemoteDesktop::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};

// Messages between the parts
pub const REDRAW: u32 = APP + 1; // something shown may have changed
pub const SONG: u32 = APP + 2;
pub const DESKS: u32 = APP + 3;
pub const RELOAD: u32 = APP + 4; // settings, screens or theme
pub const ICON: u32 = APP + 5; // a picture has arrived, w: Box<Arrived>
pub const LAUNCHER: u32 = APP + 6; // w 1: for files
pub const PANEL: u32 = APP + 7;
pub const APPS: u32 = APP + 8; // w: Box<Vec<App>>
pub const QUIT: u32 = APP + 9;
pub const FOUND: u32 = APP + 10; // w: Box<search::Found>
pub const SHOW: u32 = APP + 11; // the dock, for a while
pub const NEWS: u32 = APP + 13; // of app icons, w: Box<tray::Mail>
pub const NET: u32 = APP + 15; // w: how the internet is reached
pub const START: u32 = APP + 18; // pins of Windows' own Start, w: Box<Vec<String>>
pub const REPORT: u32 = APP + 19; // writes down how things stand, for somebody who looks for a fault. w 1: and asks for the words of the song
pub const CLOSE: u32 = APP + 20; // something was opened from here, so it is not needed any more
pub const LOAD: u32 = APP + 16; // new numbers of processor and memory
pub const SOUND: u32 = APP + 17; // a moment of loudness, or silence
pub const USED: u32 = APP + 21; // the use of apps is to be written down, w 1: forgotten
pub const LINK: u32 = APP + 22; // Spotify has said something, or its change has gone on
pub const CALL: u32 = APP + 23; // the call is another one
pub const FACE: u32 = APP + 24; // somebody's picture, w: Box<discord::Face>
pub const SPICE: u32 = APP + 25; // Spicetify into Spotify, w 0: out of it
pub const PERSON: u32 = APP + 26; // the menu of somebody in the call, w: Box<Option<discord::Menu>>
pub const FRONT: u32 = APP + 27; // Discord has something to show, w: its window
pub const VPN: u32 = APP + 28; // Mullvad has connected, or not any more
pub const GLASS: u32 = APP + 29; // the wallpaper as frosted glass, w: Box<Glass>
pub const PASTE: u32 = APP + 30; // into the window that was in front before Start
pub const KEYVOL: u32 = APP + 31; // a volume key, w 0: mute, 1: down, 2: up
pub const USES: u32 = APP + 32; // of microphone and camera, w: Box<Vec<watch::Use>>
pub const STARTS: u32 = APP + 33; // something new in autostart, w: Box<Program>
pub const OVERVIEW: u32 = APP + 34; // w: what of `overview`
pub const CAPTURE: u32 = APP + 35; // w 0: an area, 1: the text in it, 2: a colour
pub const NEWER: u32 = APP + 36; // a newer version, w: Box<fresh::News>
const SPICED: u32 = APP + 45; // a newer Spicetify, w: Box<String>
pub const WEATHER: u32 = APP + 37; // w 1: it could not be asked
pub const OWN: u32 = APP + 38; // the text of the user's own command is another one
pub const JOB: u32 = APP + 39; // Files is at work, w: a part of a thousand, and in the upper half what it does. l: its window
pub const PHOTO: u32 = APP + 40; // for the wallpaper, w: Box<(String, Pixels)>
pub const NOTE: u32 = APP + 41; // the sheet for a quick note
pub const RUN: u32 = APP + 47; // the box for commands
pub const SAYS: u32 = APP + 42; // a line for the bar, w: Box<String>
pub const WALLS: u32 = APP + 44; // the wallpaper that AntiBloat chooses. w 0: look whether it is time, 1: another one, 2: another one and this one never again, 100: it is there, 101: the settings put one there
pub const SCENE: u32 = APP + 43; // see `scenes::tell`
pub const RECORDS: u32 = APP + 46; // answers 1 if the key for recordings is ours
pub const RETURNED: u32 = APP + 12; // w: how much bloat has come back

const TICK: usize = 1;
const SCAN: usize = 2;
pub const KEYS: usize = 3;
const SLOW: usize = 4;
const TITLE: usize = 5;
const MINUTE: usize = 6;
const WALL: usize = 7;
const COUNT: usize = 8;
const NEWSOVER: usize = 9;
const PASTES: usize = 10;
const DRAGS: usize = 11;
const FINDS: usize = 12;
const FRESH: usize = 13;
const VERSE: usize = 14;
const GLANCE: usize = 15;
const SHOTS: usize = 40; // and the four after it
type Glass = (Vec<(RECT, Pixels)>, Option<u32>);

type Arrived = (String, i32, Option<Pixels>);

#[derive(Default)]
pub struct Shared {
    pub hub: HWND, pub bars: Vec<HWND>, pub dock: HWND, /** On other monitors */ pub docks: Vec<HWND>, pub island: HWND, pub launcher: HWND, pub panel: HWND,
    pub apps: Rc<Vec<apps::App>>, pub windows: Vec<Window>, pub front: isize,
    pub load: Load, pub net: Option<Net>, pub battery: Option<(u8, bool)>, pub volume: Option<(f32, bool)>,
    pub song: Song, pub cover: Option<Rc<Image>>, pub tray: Vec<tray::Icon>, /** Only while calls are shown */ pub discord: Option<discord::Reader>, pub calls: discord::Seen, pub faces: HashMap<String, Rc<Image>>, /** Position for the participant menu */ pub asked: Option<POINT>, /** Microphone and camera users */ pub uses: Vec<watch::Use>, /** Active window before Start opened */ pub before: isize, pub returned: usize,
    icons: HashMap<(String, i32), Option<Rc<Image>>>, /** Known to have no icon */ bare: std::collections::HashSet<(String, i32)>, /** Thumbnails, oldest first, and their size in bytes */ views: (std::collections::VecDeque<(String, i32)>, usize), worker: Option<Sender<(String, i32)>>, media: Option<Media>,
}
thread_local!(static SH: RefCell<Shared> = RefCell::default());
pub fn sh<T>(f: impl FnOnce(&mut Shared) -> T) -> T { SH.with(|s| f(&mut s.borrow_mut())) }
pub fn media(d: crate::sys::media::Do) { if crate::DRY { return; } sh(|s| if let Some(m) = &s.media { m.tell(d) }) }
fn tell_all(m: u32) { let (b, d, i, l, p) = sh(|s| (s.bars.clone(), s.dock, s.island, s.launcher, s.panel)); for h in b.into_iter().chain(sh(|s| s.docks.clone())) { win::post(h, m, 0, 0); } for h in [d, i, l, p] { win::post(h, m, 0, 0); } if m == REDRAW { widgets::tell(); } }

/// `None` while loading, `REDRAW` follows
pub fn icon(address: &str, size: i32) -> Option<Rc<Image>> {
    sh(|s| {
        let key = (address.to_string(), size);
        if let Some(i) = s.icons.get(&key) { return i.clone(); }
        s.icons.insert(key.clone(), None);
        let sent = s.worker.as_ref().is_some_and(|w| w.send(key.clone()).is_ok());
        if !sent {
            let (to, from) = channel::<(String, i32)>();
            let _ = to.send(key);
            s.worker = Some(to);
            let hub = s.hub.0 as isize;
            // The thread ends when idle, which also unloads the shell extensions it needed
            std::thread::spawn(move || {
                unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
                // Newest request first, the user may be scrolling through many files
                let mut wait = std::collections::VecDeque::new();
                while let Some(first) = wait.pop_front().or_else(|| from.recv_timeout(Duration::from_secs(4)).ok()) {
                    let new: Vec<(String, i32)> = from.try_iter().collect();
                    let (a, size) = if new.is_empty() { first } else { wait.push_front(first); for x in new.into_iter().rev() { wait.push_front(x); } wait.pop_front().unwrap() };
                    let p = apps::picture_of(&a, size);
                    win::post(HWND(hub as _), ICON, Box::into_raw(Box::new((a, size, p))) as usize, 0);
                }
                unsafe { CoUninitialize(); }
            });
        }
        None
    })
}
/// For processes without a hub
pub fn icon_arrived(w: WPARAM) {
    let (a, size, p) = *unsafe { Box::from_raw(w.0 as *mut Arrived) };
    sh(|s| {
        let key = (a, size);
        if p.is_none() { s.bare.insert(key.clone()); }
        if let Some(p) = &p && key.0.starts_with("view:") {
            // Memory limit for thumbnails, oldest first
            s.views.1 += p.data.len();
            s.views.0.push_back(key.clone());
            while s.views.1 > 64 << 20 && s.views.0.len() > 1 { let old = s.views.0.pop_front().unwrap(); if let Some(Some(i)) = s.icons.remove(&old) { s.views.1 -= i.data.len().min(s.views.1); } }
        }
        s.icons.insert(key, p.map(|p| Rc::new(Image::new(p.w, p.h, p.data))));
    });
}
/// No icon available
pub fn bare(address: &str, size: i32) -> bool { sh(|s| s.bare.contains(&(address.to_string(), size))) }
/// Fallback icon: the first letter
pub fn tile(c: &crate::ui::draw::Canvas, r: crate::ui::draw::Rect, name: &str) {
    use crate::ui::draw::{Align, bold};
    let t = crate::ui::theme();
    c.round(r.inset(r.w * 0.05), t.corner.min(r.w * 0.22), t.raised);
    c.text(&name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect::<String>(), r, bold(r.w * 0.42), t.strong, Align::Center);
}
/// Runs the Discord reader while calls are visible. `follow`: lets it open the call view.
pub fn calls(on: bool, follow: bool) {
    if crate::DRY { return; }
    let hub = sh(|s| s.hub);
    // Keep the last participants until the new ones arrive
    let last = sh(|s| s.calls.calls.clone());
    let new = on.then(|| discord::Reader::new(discord::Posts { to: hub.0 as isize, call: CALL, face: FACE, menu: PERSON, front: FRONT }, last, follow));
    // Drop it outside of the lock, its thread has to finish
    let old = sh(|s| { s.asked = None; s.calls.ready = false; std::mem::replace(&mut s.discord, new) });
    drop(old);
}
/// Shows the change at once, Discord follows
pub fn press(window: isize, d: discord::Do) {
    sh(|s| match &s.discord {
        Some(r) => { r.tell(window, d); s.calls = r.seen(); }
        None => if let Some(c) = s.calls.calls.iter_mut().find(|c| c.window == window) { c.press(d, false); },
    });
}
/// Opens a participant's menu at the pointer once Discord has answered
pub fn ask(window: isize, who: &str) { let at = win::pointer(); sh(|s| if let Some(r) = &s.discord { s.asked = Some(at); r.ask(window, who); }) }
fn person(m: Option<discord::Menu>) {
    use discord::What;
    let asked = sh(|s| s.asked.take());
    let Some(m) = m else { if let Some(at) = asked { menu::show(vec![menu::Item { text: "Discord did not open its menu".into(), ..Default::default() }], at, false); } return };
    let live = |w: What| match w { What::Tick(on) => Some(menu::Live::Tick(on)), What::Slide(v, most) => Some(menu::Live::Slide(v, most)), _ => None };
    let Some(at) = asked else { return menu::renew(&m.lines.iter().filter_map(|l| Some((l.id.clone(), live(l.what)?))).collect::<Vec<_>>()) };
    let tell = |id: &str, to: Option<f32>| sh(|s| if let Some(r) = &s.discord { r.line(id, to) });
    let l = m.lines.into_iter().map(|l| {
        let (id, key) = (l.id.clone(), l.id);
        let i = menu::Item { text: l.name, bad: l.bad, key, ..Default::default() };
        match live(l.what) {
            _ if l.what == What::Gap => menu::line(),
            _ if l.off => i,
            Some(now) => menu::Item { live: Some((now, Box::new(move |v| tell(&id, if let menu::Live::Slide(v, _) = v { Some(v) } else { None })))), ..i },
            None => menu::Item { act: Some(Box::new(move || tell(&id, None))), ..i },
        }
    }).collect();
    menu::show_until(l, at, false, Some(Box::new(|| sh(|s| if let Some(r) = &s.discord { r.shut() }))));
}
#[cfg(test)]
pub fn menu_of_somebody() {
    use discord::What::*;
    let l = |id: &str, name: &str, what| discord::Line { id: format!("user-context-{id}"), name: name.into(), what, bad: id == "block", off: false };
    let gap = || l("", "", Gap);
    sh(|s| s.asked = Some(POINT { x: 500, y: 200 }));
    person(Some(discord::Menu { window: 1, who: "Robin".into(), lines: vec![l("user-profile", "Profile", Press), l("mention", "Mention", Press), l("message-user", "Message", Press), l("call", "Start a Call", Press), l("note", "Add Note", Press), l("nickname", "Add Friend Nickname", Press), gap(), l("user-volume", "User Volume", Slide(120.0, 200.0)), gap(), l("mute", "Mute", Tick(true)), l("soundboard-mute", "Mute Soundboard", Tick(false)), l("disable-video", "Disable Video", Tick(false)), l("verify", "View Verification Code", Press), l("focus", "Focus This Person", Press), l("remove-friend", "Remove Friend", Press), l("ignore", "Ignore", Press), l("block", "Block", Press)] }));
}
/// The focus was lost because of our own button, not by a click elsewhere
pub fn by_discord(pressed: Option<std::time::Instant>) -> bool { pressed.is_some_and(|t| t.elapsed().as_millis() < 1500) }
/// `false`: the focus went to another window
pub fn take_back(me: HWND) -> bool {
    let f = unsafe { GetForegroundWindow() };
    if f != me { if !f.is_invalid() && !discord::owns(f) { return false; } crate::log("Discord came to the front after a press"); win::focus(me); }
    true
}
/// Installs or removes Spicetify
pub fn spice(on: bool) {
    if crate::DRY { return; }
    let hub = sh(|s| s.hub);
    let h = hub.0 as isize;
    let tell = move || win::post(HWND(h as _), LINK, 0, 0);
    if on { bridge::begin(hub, LINK, bridge::door()); let plays = sh(|s| s.song.playing && s.song.player == "Spotify"); spicetify::put_in(plays, tell); } else { spicetify::take_out(tell); }
}
/// Our own apps in Start: id, name and kind
const OURS: [(&str, &str, &str); 7] = [("own:web", "BloatBrowser", "web"), ("own:cord", "BloatCord", "social"), ("own:gram", "BloatGram", "social"), ("own:music", "BloatMusic", "media"), ("own:clip", "BloatClip", "media"), ("own:term", "BloatTerm", "work"), ("own:board", "BloatBoard", "media")];
/// Everything of ours that can be opened, as it stands together in Start
pub const BLOAT: [(&str, &str); 11] = [("own:web", "BloatBrowser"), ("own:cord", "BloatCord"), ("own:gram", "BloatGram"), ("own:music", "BloatMusic"), ("own:files", "Files"), ("own:term", "BloatTerm"), ("own:clip", "BloatClip"), ("own:board", "BloatBoard"), ("own:notepad", "Notepad"), ("own:tasks", "Task Manager"), ("own:settings", "AntiBloat")];
/// Windows' Notepad is replaced by ours
fn notepad(id: &str) -> bool { cfg().on("notepad") && (crate::notepad::theirs(id) || sh(|s| s.apps.iter().any(|a| a.id == id && crate::notepad::theirs(&a.target)))) }
pub fn picture(id: &str) -> String { if notepad(id) { "own:notepad".into() } else { apps::address(id) } }
/// Icon address with the chosen style. Contains the colours, so a theme change reloads it.
pub fn dressed(address: String) -> String {
    let t = crate::ui::theme();
    match cfg().get("icon_style") { "one" => format!("one:{:06x}:{:06x}|{address}", t.fold.0, if t.accent.0 == 0xFFFFFF || t.accent.0 == 0x111111 { t.strong.0 } else { t.accent.0 }), "tile" => format!("tile:{:06x}|{address}", t.raised.0), _ => address }
}
thread_local!(/** Last launched app, monitor, time */ static STARTED: RefCell<Option<(String, win::Screen, std::time::Instant)>> = const { RefCell::new(None) });
/// Opens an app on the current desktop. If it only runs on another one: new window if it supports that, otherwise move its window here.
pub fn launch(id: &str) {
    if cfg().on("apps_here") {
        if win::screens().len() > 1 { STARTED.set(Some((id.into(), win::screen_at(win::pointer()), std::time::Instant::now()))); }
        let list = sh(|s| s.apps.clone());
        if !crate::DRY && desktops::count() > 1 && sh(|s| s.windows.iter().all(|w| app_id(w, &list) != id)) && let Some(w) = open::away().into_iter().find(|w| app_id(w, &list) == id) && !w.exe.ends_with(r"\antibloat.exe") {
            // Chromium web app
            return match open::one_more(&w.exe).filter(|_| !w.app.to_lowercase().contains("_crx_")) { Some(args) => crate::sys::start(&w.exe, args), None => open::fetch(w.h) };
        }
    }
    begin_app(id);
}
/// Starts an app without looking at open windows
pub fn begin_app(id: &str) {
    let theirs = || sh(|s| s.apps.iter().any(|a| a.id == id && a.target.to_lowercase().ends_with(r"\taskmgr.exe")));
    match id { "own:tasks" => crate::sys::ourselves("--tasks"), "own:view" => {} "own:files" => crate::sys::ourselves("--files"), "own:settings" => crate::sys::ourselves("--settings"), "own:notepad" => crate::sys::ourselves("--edit"), "own:clip" => crate::sys::ourselves("--clip"), "own:term" => crate::sys::ourselves("--term"), "own:board" => crate::sys::ourselves("--board"), "own:web" => crate::sys::ourselves("--web"), "own:music" => crate::sys::ourselves("--music"), "own:cord" => crate::sys::ourselves("--cord"), "own:gram" => crate::sys::ourselves("--gram"), _ if notepad(id) => crate::sys::ourselves("--edit"), _ if cfg().on("key_tasks") && theirs() => crate::sys::ourselves("--tasks"), _ => crate::sys::start(&apps::address(id), "") }
}
/// Jump list tasks. A window may have its own id, e.g. per browser profile. `after`: runs after a choice.
fn offers(id: &str, windows: &[isize], scale: f32, after: impl Fn() + Clone + 'static) -> Vec<menu::Item> {
    let mut ids: Vec<String> = sh(|s| s.windows.iter().filter(|w| windows.contains(&w.h) && !w.app.is_empty()).map(|w| w.app.clone()).collect());
    ids.push(id.into());
    let own = ids.iter().map(|i| jump::tasks(i)).find(|l| !l.is_empty()).unwrap_or_default();
    own.into_iter().take(10).map(|t| {
        let (image, after) = (t.picture((16.0 * scale).round() as i32).map(|p| Rc::new(Image::new(p.w, p.h, p.data))), after.clone());
        menu::Item { image, ..item(crate::ui::sign::OPEN, t.name.clone(), move || { after(); t.start(); }) }
    }).collect()
}
pub fn forget_all() { sh(|s| { s.icons.clear(); s.bare.clear(); s.views = Default::default(); }); }
#[cfg(test)]
pub fn icon_given(address: &str, size: i32, p: crate::sys::media::Pixels) { sh(|s| s.icons.insert((address.into(), size), Some(Rc::new(Image::new(p.w, p.h, p.data))))); }
#[cfg(test)]
pub fn icon_now(address: &str, size: i32) { let p = apps::picture_of(address, size).map(|p| Rc::new(Image::new(p.w, p.h, p.data))); sh(|s| s.icons.insert((address.into(), size), p)); }
/// Drops icons of this size when a part closes
pub fn forget_icons(size: i32) { sh(|s| { s.icons.retain(|k, _| k.1 != size); s.bare.retain(|k| k.1 != size); }); }

/// Maps a window to an entry of the app list, otherwise its exe
pub fn app_id(w: &Window, list: &[apps::App]) -> String {
    if w.exe.ends_with(r"\windows\explorer.exe") { return "Microsoft.Windows.Explorer".into(); }
    if w.exe.ends_with(r"\antibloat.exe") {
        // Under our own icon when that one is in the dock, otherwise under the one of Windows that opens the same
        let class = win::class_of(HWND(w.h as _));
        for (c, id) in [("AntiBloat.Files", "own:files"), ("AntiBloat.Pick", "own:files"), ("AntiBloat.Notepad", "own:notepad"), ("AntiBloat.Settings", "own:settings")] { if class == c && dock::pinned(id) { return id.into(); } }
        if matches!(class.as_str(), "AntiBloat.Files" | "AntiBloat.Pick") { return "Microsoft.Windows.Explorer".into(); }
    }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.View" { return "own:view".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Tasks" { return "own:tasks".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Clip" { return "own:clip".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Term" { return "own:term".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Board" { return "own:board".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Browser" || crate::fox::ours(&w.exe) { return crate::fox::page_of(HWND(w.h as _)).map_or("own:web", crate::cord::App::tile).into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Music" { return "own:music".into(); }
    if w.exe.ends_with(r"\antibloat.exe") && win::class_of(HWND(w.h as _)) == "AntiBloat.Notepad" { return list.iter().find(|a| cfg().on("notepad") && (crate::notepad::theirs(&a.id) || crate::notepad::theirs(&a.target))).map_or("own:notepad".into(), |a| a.id.clone()); }
    if !w.app.is_empty() && list.iter().any(|a| a.id == w.app) { return w.app.clone(); }
    if let Some(a) = list.iter().find(|a| !a.target.is_empty() && a.target == w.exe) { return a.id.clone(); }
    // Squirrel apps: the shortcut points to Discord\Update.exe, the window belongs to Discord\app-1.0\Discord.exe
    let below = |a: &&apps::App| a.target.rsplit_once('\\').is_some_and(|(dir, file)| {
        let Some((at, own)) = w.exe.strip_prefix(dir).and_then(|r| r.strip_prefix('\\')).and_then(|r| r.rsplit_once('\\')) else { return false };
        file == own || (file == "update.exe" && at.starts_with("app-"))
    });
    if let Some(a) = list.iter().find(below) { return a.id.clone(); }
    if w.app.is_empty() || !w.exe.is_empty() { w.exe.clone() } else { w.app.clone() }
}

struct Hub { me: HWND, /** BloatBrowser is there, so its key is ours */ browser: bool, /** Colours of the terminals, empty: their own. `None`: not looked yet. */ consoles: Option<String>, /** Theme on the borders of open windows. `None`: as Windows has them. */ edges: Option<crate::ui::Theme>, /** First scan done */ scanned: bool, since: std::time::Instant, /** Place and time of the last weather query */ town: Option<String>, sky: Option<std::time::Instant>, /** We hid the desktop icons */ bare_desk: bool, /** Timer interval, 0 while paused */ pace: u32, /** Seconds without a shell */ bare: u32, /** Ctrl + T is registered */ files_key: bool, /** The key for recordings is ours */ record_key: bool, watch_bar: HWINEVENTHOOK, meter: Meter, ticks: u32, asked: bool, /** Last applied theme state */ look: String, /** Rounded screen corners and their key */ corners: (Vec<HWND>, String), /** Window positions per monitor setup */ spots: HashMap<String, Vec<arrange::Spot>>, settled: String, /** Hot corners and their key */ hot: (Vec<HWND>, String), /** Last VPN state */ vpn: Option<mullvad::State>, /** Key of the current blurred wallpaper */ glass: String, painted: String, linux: bool, shellhook: u32, explorer: u32, changed: u32, dark: bool, screens: Vec<win::Screen>, theme: crate::ui::Theme }

/// Ctrl + T means something in this window. The program decides: the title of a browser is that of the page, and that can be "YouTube" or "Discord".
fn uses_ctrl_t(class: &str, title: &str, exe: &str) -> bool {
    let its_own = |title: &str| matches!(kinds::KINDS[kinds::guess("", title, exe).min(kinds::OTHER)].0, "web" | "code" | "make" | "work" | "games");
    matches!(class, "CabinetWClass" | "AntiBloat.Files" | "AntiBloat.Notepad") || !matches!(class, "Progman" | "WorkerW") && (its_own("") || its_own(title))
}
impl Hub {
    /// Every two seconds, every second while somebody looks at the numbers
    fn pace(&self) -> u32 { if self.ticks < 3 { 350 } else if win::visible(sh(|s| s.panel)) || cfg().on("meter") { 1000 } else { 2000 } }
    fn tick(&mut self) {
        // Explorer is gone. Its own restart takes three seconds, so wait longer.
        let was = self.bare;
        if unsafe { GetShellWindow() }.is_invalid() { self.bare += self.pace.div_ceil(1000).max(1); if was < 15 && self.bare >= 15 { std::thread::spawn(crate::sys::explorer::ensure); } else if self.bare > 60 { self.bare = 0; } } else { self.bare = 0; }
        // Programs can move their windows without an event
        if cfg().on("bar") { let f = unsafe { GetForegroundWindow() }; if open::is_window(f) { open::uncover(f); } }
        self.ticks += 1;
        let panel = win::visible(sh(|s| s.panel));
        let load = if cfg().on("bar_stats") || cfg().on("meter") || panel { self.meter.read(panel) } else { Load::default() };
        let volume = audio::level();
        sh(|s| (s.load, s.volume) = (load, volume));
        win::post(sh(|s| s.panel), LOAD, 0, 0);
        tell_all(REDRAW);
        meter::tell();
        if self.pace != 0 && self.pace != self.pace() { self.rest(); }
    }
    fn slow(&mut self) {
        let b = stats::battery();
        let was = sh(|s| std::mem::replace(&mut s.battery, b));
        // Announce it once
        if let Some((p, false)) = b && p <= 10 && was.is_none_or(|w| w.0 > 10 || w.1) && cfg().on("live") { live::say(live::News { rank: 1, sign: "\u{EBA1}", text: format!("Battery {p}%"), ms: 12_000, part: Some(p as f32 / 100.0), ink: live::Ink::Bad, act: None }); }
    }
    fn scan(&mut self, w: &mut open::Watcher) {
        let list = w.list();
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        if let Some(t) = &self.edges { for x in &list { if sh(|s| s.windows.iter().all(|o| o.h != x.h)) { open::tint(HWND(x.h as _), Some(t)); } } }
        if let Some(c) = self.consoles.as_ref().filter(|c| !c.is_empty()) && list.iter().any(|x| win::class_of(HWND(x.h as _)) == "ConsoleWindowClass" && sh(|s| s.windows.iter().all(|o| o.h != x.h))) { crate::sys::ourselves(&format!("--consoles {c}")); }
        let other = sh(|s| s.front != front);
        // Windows from before the start stay where they are
        let first = std::mem::replace(&mut self.scanned, true);
        let come: Vec<Window> = if first { sh(|s| list.iter().filter(|w| s.windows.iter().all(|o| o.h != w.h)).cloned().collect()) } else { vec![] };
        let new = sh(|s| { let n = s.windows != list || s.front != front; (s.windows, s.front) = (list, front); n });
        if !come.is_empty() {
            scenes::meet(&come);
            let started = STARTED.take().filter(|s| s.2.elapsed().as_secs() < 12);
            if let Some((id, screen, _)) = &started { let list = sh(|s| s.apps.clone()); if let Some(w) = come.iter().find(|w| app_id(w, &list) == *id) { open::carry(w.h, screen); } else { STARTED.set(started); } }
        }
        if other { hum::tell(); widgets::front(HWND(front as _)); self.follow_front(HWND(front as _)); if cfg().on("history") { crate::tasks::history::front(&self.front_program()); } }
        // Also without a change, because full screen doesn't alter the list
        tell_all(REDRAW);
        if new && cfg().on("look_guest") { guest::meet(); }
        if cfg().on("bar") { let mut again = false; for x in sh(|s| s.windows.clone()) { let h = HWND(x.h as _); again |= open::uncover(h); open::lift(h, &win::screen_of(h)); } if again { win::timer(self.me, SCAN, 250); } }
        if cfg().on("arrange_auto") { let s = arrange::screens(&self.screens); if self.settled.is_empty() { self.settled = s.clone(); }
            if s == self.settled { let l = arrange::look(&sh(|x| x.windows.clone())); self.spots.insert(s, l); } }
        tray::stay_first();
        self.files_key();
        self.rest();
    }
    /// Notices when the active window changes its size by itself (F11 in browsers)
    fn follow_front(&mut self, h: HWND) {
        let mut id = 0;
        let thread = unsafe { GetWindowThreadProcessId(h, Some(&mut id)) };
        AHEAD.with(|f| { f.listen(false); f.of.set((h.0 as isize, id, thread)); f.listen(true); });
        win::stop(self.me, GLANCE);
    }
    /// Instead of the events while the pointer moves
    fn glance(&self) {
        AHEAD.with(|f| {
            let (at, p) = (win::rect_of(HWND(f.of.get().0 as _)), win::pointer());
            if f.at.replace(at) != at { win::timer(self.me, SCAN, 40); }
            if f.pointer.replace(p) == p { win::stop(self.me, GLANCE); f.listen(true); }
        });
    }
    /// Empty while the display is off
    fn front_program(&self) -> String { if self.dark { String::new() } else { sh(|s| s.windows.iter().find(|w| w.h == s.front).map(|w| w.exe.clone())).unwrap_or_default() } }
    /// Ctrl + T opens Files, but not in programs that use it themselves
    fn files_key(&mut self) {
        let on = self.takes_ctrl_t();
        if on == self.files_key { return; }
        unsafe { self.files_key = if on { RegisterHotKey(Some(self.me), 14, MOD_CONTROL | MOD_NOREPEAT, VK_T.0 as u32).is_ok() } else { let _ = UnregisterHotKey(Some(self.me), 14); false }; }
    }
    fn takes_ctrl_t(&self) -> bool {
        let c = cfg();
        let how = c.get("key_files");
        if how == "off" { return false; }
        let h = unsafe { GetForegroundWindow() };
        let class = win::class_of(h);
        if how == "always" { return !matches!(class.as_str(), "AntiBloat.Files" | "AntiBloat.Notepad"); }
        !self.screens.first().is_some_and(win::covered) && !uses_ctrl_t(&class, &win::title_of(h), &open::path_of(open::process_of(h)))
    }
    /// The window in front may have changed a moment ago: look again, and hand the key on if it is not ours
    fn files_pressed(&mut self) {
        if self.takes_ctrl_t() { return crate::sys::ourselves("--files"); }
        self.files_key();
        if win::down(VK_CONTROL) { win::keys(&[(VK_T, false), (VK_T, true)]); } else { win::keys(&[(VK_CONTROL, false), (VK_T, false), (VK_T, true), (VK_CONTROL, true)]); }
    }
    // Pause everything during full screen and while the display is off
    fn rest(&mut self) {
        let covered = self.screens.first().is_some_and(win::covered);
        for (i, h) in self.corners.0.iter().enumerate() { let off = self.screens.get(i / 4).is_some_and(taken); if win::visible(*h) == off { unsafe { let _ = ShowWindow(*h, if off { SW_HIDE } else { SW_SHOWNA }); } } }
        keyboard::rest(covered);
        trail::rest(covered || self.dark);
        { let h = unsafe { GetForegroundWindow() }; boost::look(h, boost::fills(h, &self.screens)); }
        own::rest(covered || self.dark);
        desktops::claim(!covered);
        let (c, song) = (cfg(), sh(|s| s.song.clone()));
        let hear = !covered && !self.dark && song.playing && c.on("bar") && c.on("bar_media") && c.on("bar_moves");
        audio::listen(hear, &song.player, sh(|s| s.bars.iter().map(|b| b.0 as isize).collect()), SOUND);
        // Setting a timer again restarts it, so only do that when the interval changes
        let pace = if covered && !c.on("meter") || self.dark { 0 } else { self.pace() };
        if pace == self.pace { return; }
        self.pace = pace;
        if pace == 0 { win::stop(self.me, TICK); win::stop(self.me, SLOW); } else { win::timer(self.me, TICK, pace); if sh(|s| s.battery.is_some()) { win::timer(self.me, SLOW, 30000); } }
    }
    fn keys(&mut self) {
        let c = cfg();
        let film = crate::bloatclip::film_key();
        self.browser = crate::fox::engine().is_some();
        unsafe { let _ = UnregisterHotKey(Some(self.me), 16); let _ = UnregisterHotKey(Some(self.me), 17); }
        self.record_key = false;
        let mut all = true;
        for (id, on, m, k) in [
            (16, film.is_some(), HOT_KEY_MODIFIERS(film.map_or(0, |k| k.with)), VIRTUAL_KEY(film.map_or(0, |k| k.vk))), (10, c.get("key_panel") == "alt_space", MOD_ALT, VK_SPACE), (11, c.get("key_find") == "ctrl_e", MOD_CONTROL, VK_E), (11, c.get("key_find") == "ctrl_shift_e", MOD_CONTROL | MOD_SHIFT, VK_E), (13, c.get("key_overview") == "ctrl_alt_space", MOD_CONTROL | MOD_ALT, VK_SPACE), (12, c.get("key_clips") == "ctrl_alt_v", MOD_CONTROL | MOD_ALT, VK_V), (15, c.get("key_note") == "ctrl_alt_n", MOD_CONTROL | MOD_ALT, VK_N),
            // Windows calls Pause another name while Ctrl is held
            (17, self.browser && c.get("key_panic") == "ctrl_alt_h", MOD_CONTROL | MOD_ALT, VK_H), (17, self.browser && c.get("key_panic") == "ctrl_shift_pause", MOD_CONTROL | MOD_SHIFT, VK_CANCEL),
        ] {
            unsafe { if on { let _ = UnregisterHotKey(Some(self.me), id); let ok = RegisterHotKey(Some(self.me), id, m | MOD_NOREPEAT, k.0 as u32).is_ok(); if id == 16 { self.record_key = ok; } else { all &= ok; } } }
        }
        // Another program may still hold the hotkey, retry
        if all { win::stop(self.me, KEYS); } else { win::timer(self.me, KEYS, 5000); }
        keyboard::want(c.get("win_key") == "ours", c.get("key_panel") == "win_a", c.on("key_tasks"), c.get("key_clips") == "win_v" && c.on("clips"), c.on("live") && c.on("live_volume") && c.on("bar"));
        keyboard::windows(c.get("key_overview") == "win_tab", c.on("alt_tab"), c.on("key_print"), c.get("key_note") == "win_n", c.on("key_run"));
        self.snip();
    }
    /// Without the Snipping Tool, Windows only copies on Win + Shift + S and saves nothing. Then our tool takes over.
    fn snip(&self) { keyboard::snip(cfg().on("key_snip") && sh(|s| !s.apps.is_empty() && !s.apps.iter().any(|a| a.id.starts_with("Microsoft.ScreenSketch")))); }
    /// Reminder for people who run it without installing, once a day
    fn keep(&self) {
        let c = cfg();
        if crate::DRY || crate::install::installed() || !c.on("live") || !c.on("bar") || self.since.elapsed().as_secs() < 1200 || self.dark || self.screens.first().is_some_and(taken) { return; }
        let day = bar::date_text(windows::core::w!("yyyy-MM-dd"));
        if c.asked_keep == day { return; }
        config::change(|c| c.asked_keep = day);
        live::say(live::News { rank: 4, sign: "\u{E8E1}", text: "Do you want to keep AntiBloat?".into(), ms: 40_000, part: None, ink: live::Ink::Plain, act: Some(Rc::new(|| { live::dismiss("\u{E8E1}"); crate::sys::ourselves("--settings keep"); })) });
    }
    /// Hourly
    fn weather(&mut self) {
        let c = cfg();
        if !c.on("weather") && !c.on("w_weather") { if self.town.take().is_some() { crate::sys::weather::forget(); } return; }
        let place = c.get("weather_place").to_string();
        let new = self.town.as_ref() != Some(&place);
        if self.dark || !new && self.sky.is_some_and(|t| t.elapsed().as_secs() < 3600) { return; }
        if new { crate::sys::weather::forget(); }
        (self.town, self.sky) = (Some(place.clone()), Some(std::time::Instant::now()));
        crate::sys::weather::ask(&place, self.me, WEATHER);
    }
    /// Next lyric line
    fn verse(&self) {
        let c = cfg();
        if !(c.on("bar_lyrics") && c.on("bar") || c.on("w_words")) || self.dark || self.screens.first().is_some_and(win::covered) { return win::stop(self.me, VERSE); }
        if c.on("bar_lyrics") { tell_all(REDRAW); }
        widgets::tell();
        let l = bridge::now();
        let (at, playing) = sh(|s| (s.song.position(), s.song.playing));
        match l.words.filter(|_| playing).and_then(|w| w.1.iter().map(|x| x.0).find(|x| *x > at + 0.15)) { Some(next) => win::timer(self.me, VERSE, ((next - at - 0.12) * 1000.0).clamp(20.0, 30_000.0) as u32), None => win::stop(self.me, VERSE) }
    }
    /// Daily, if enabled
    fn look_for_news(&self) {
        if crate::DRY { return; }
        let h = self.me.0 as isize;
        win::timer(self.me, FRESH, 86_400_000);
        if cfg().on("spice_updates") && !matches!(spicetify::state(), spicetify::State::None | spicetify::State::Missing) {
            std::thread::spawn(move || match spicetify::look() { Ok((_, Some(n))) => win::post(HWND(h as _), SPICED, Box::into_raw(Box::new(n)) as usize, 0), Ok(_) => {} Err(e) => crate::log(&format!("new Spicetify: {e}")) });
        }
        if !cfg().on("updates") { return; }
        std::thread::spawn(move || match crate::sys::fresh::look() { Ok(Some(n)) => win::post(HWND(h as _), NEWER, Box::into_raw(Box::new(n)) as usize, 0), Ok(None) => {} Err(e) => crate::log(&format!("new version: {e}")) });
    }
    /// Announces location changes and unexpected disconnects
    fn vpn_news(&mut self) {
        let now = mullvad::now();
        let was = std::mem::replace(&mut self.vpn, now.clone());
        let (Some(a), Some(b)) = (was, now) else { return };
        if !cfg().on("live") || a.stand == b.stand && a.city == b.city { return; }
        use mullvad::Stand::*;
        let (rank, text, ink, ms) = match (a.stand, b.stand) { (_, On) => (5, format!("Connected in {}", b.city), live::Ink::Good, 3000), (_, Blocked) => (1, "The VPN blocks the internet".to_string(), live::Ink::Warn, 6000), (On | Busy, Off) => (3, "The VPN is off".to_string(), live::Ink::Warn, 5000), _ => return };
        live::say(live::News { rank, sign: vpn::lock(b.stand), text, ms, part: None, ink, act: None });
    }
    /// Files, Notepad and the others are separate processes
    fn tell_windows(&self) { for c in ["AntiBloat.Files", "AntiBloat.Notepad", "AntiBloat.Tasks", "AntiBloat.View", "AntiBloat.Snip", "AntiBloat.Clip", "AntiBloat.Term", "AntiBloat.Board", "AntiBloat.Browser", "AntiBloat.Music", "AntiBloat.Cord"] { if let Ok(f) = unsafe { FindWindowW(&HSTRING::from(c), None) } { win::post(f, RELOAD, 0, 0); } } }
    fn walls(&mut self, how: usize) {
        use crate::sys::walls;
        if !walls::on() || crate::DRY { return; }
        let dark = self.theme.dark;
        // 101: the settings have chosen one
        if how == 101 { walls::again(); }
        if how >= 100 { self.build(false); scenes::renew(); return; }
        // Not during full screen or while the display is off
        if how == 0 && (self.dark || self.screens.first().is_some_and(win::covered) || !walls::due(dark, self.screens.len())) { return; }
        walls::choose(dark, self.screens.iter().map(|s| ((s.all.right - s.all.left) as u32, (s.all.bottom - s.all.top) as u32)).collect(), how == 2, self.me, WALLS);
        scenes::renew();
    }
    fn picture(&self) -> String { let c = cfg(); if crate::sys::walls::on() { return format!("{:?}", crate::sys::walls::files(self.theme.dark)); }
        if c.get("wall") == "own" { return String::new(); } format!("{}{}{}", c.get("wall"), c.wall_seed, if c.get("wall") == "template" { c.get("design") } else { "" }) }
    /// Rebuilds the blurred wallpaper if something uses it
    fn glass(&mut self) {
        let c = cfg();
        let needs = matches!(c.get("material"), "frost" | "clear") || c.get("colors_from") != "theme" || widgets::wanted() || c.get("key_overview") != "off" || c.on("alt_tab");
        let now = if needs { format!("{}{:?}", self.look, self.screens.iter().map(|s| s.all).collect::<Vec<_>>()) } else { String::new() };
        if now == self.glass { return; }
        self.glass = now;
        // The wallpaper may be changing right now
        if needs { win::timer(self.me, WALL, 500); } else { crate::ui::ground::take(vec![]); }
    }
    /// Creates or removes parts to match settings and monitors. Unchanged parts stay, because a new app bar would resize all windows.
    fn build(&mut self, anew: bool) {
        let c = cfg();
        let screens = win::screens();
        let anew = anew || screens != self.screens && (screens.len() != self.screens.len() || screens.iter().zip(&self.screens).any(|(a, b)| a.all != b.all || a.scale != b.scale));
        self.screens = screens;
        self.theme = crate::ui::theme();
        crate::music::work::follow(self.theme);
        crate::fox::look();
        let edges = (c.on("borders") && self.theme.dark).then_some(self.theme);
        if edges != self.edges { for x in sh(|s| s.windows.clone()) { open::tint(HWND(x.h as _), edges.as_ref()); } self.edges = edges; }
        let consoles = if c.on("look_consoles") && !self.theme.dark { format!("{:06X} {:06X}", self.theme.back.0, self.theme.strong.0) } else { String::new() };
        if self.consoles.as_ref() != Some(&consoles) {
            if !consoles.is_empty() || crate::sys::consoles::left() { crate::sys::ourselves(&format!("--consoles {consoles}")); }
            self.consoles = Some(consoles);
        }
        self.painted = self.picture();
        let take = |all: bool, on: bool, f: &dyn Fn(&mut Shared) -> Vec<HWND>| if all || !on { for h in sh(f) { if !h.is_invalid() { win::close(h); } } };
        take(anew, c.on("bar"), &|s| std::mem::take(&mut s.bars));
        take(anew, c.on("dock"), &|s| vec![std::mem::take(&mut s.dock)]);
        let corner = c.on("dock") && c.linux() && c.on("dock_corner") && !(c.on("dock_long") && c.get("dock_edge") == "bottom");
        let everywhere = c.on("dock") && c.get("dock_screens") == "all";
        take(anew, everywhere, &|s| std::mem::take(&mut s.docks));
        take(anew, corner, &|s| vec![std::mem::take(&mut s.island)]);
        // The Linux template uses other classes for these
        let other = std::mem::replace(&mut self.linux, c.linux()) != c.linux();
        take(anew || other, true, &|s| vec![std::mem::take(&mut s.launcher), std::mem::take(&mut s.panel)]);
        if c.on("bar") && sh(|s| s.bars.is_empty()) { for s in &self.screens { match bar::come(*s) { Ok(h) => sh(|x| x.bars.push(h)), Err(e) => crate::log(&format!("bar: {e}")) } } }
        let Some(main) = self.screens.first().copied() else { return };
        // Hide the taskbar if the dock or the bar replaces it
        let apps = c.on("bar") && c.get("bar_windows") != "off";
        if c.on("dock") || apps { taskbar::hide(); }
        if c.on("dock") {
            if sh(|s| s.dock.is_invalid()) { match dock::open(main) { Ok(h) => sh(|s| s.dock = h), Err(e) => { crate::log(&format!("dock: {e}")); taskbar::restore(); } } }
            if everywhere && sh(|s| s.docks.is_empty()) { for s in self.screens.iter().skip(1) { match dock::open(*s) { Ok(h) => sh(|x| x.docks.push(h)), Err(e) => crate::log(&format!("dock: {e}")) } } }
            if corner && sh(|s| s.island.is_invalid()) { match island::open(main) { Ok(h) => sh(|s| s.island = h), Err(e) => crate::log(&format!("island: {e}")) } }
        } else if !apps { taskbar::restore(); }
        if sh(|s| s.launcher.is_invalid()) { match launcher::open(main) { Ok(h) => sh(|s| s.launcher = h), Err(e) => crate::log(&format!("launcher: {e}")) } }
        if sh(|s| s.panel.is_invalid()) { match panel::open(main) { Ok(h) => sh(|s| s.panel = h), Err(e) => crate::log(&format!("panel: {e}")) } }
        let look = format!("{}{}{}{}{}{:?}{}", c.get("pointers"), c.get("theme"), self.theme.dark, c.get("look_apps"), c.get("look_wallpaper"), self.screens.iter().map(|s| s.all).collect::<Vec<_>>(), self.picture());
        if look != self.look { self.look = look; crate::sys::look::apply(); }
        self.glass();
        guest::show(c.on("look_guest"), &self.theme);
        tell_all(RELOAD);
        self.tell_windows();
        // Explorer may have restarted with a new PID
        unsafe {
            if !self.watch_bar.is_invalid() { let _ = UnhookWinEvent(self.watch_bar); }
            self.watch_bar = taskbar::bars().first().map(|t| SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(event), open::process_of(*t), GetWindowThreadProcessId(*t, None), WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)).unwrap_or_default();
        }
        let n = c.num("screen_corners");
        let round = if n > 0.0 { format!("{n}{:?}", self.screens.iter().map(|s| (s.all, s.scale.to_bits())).collect::<Vec<_>>()) } else { String::new() };
        if round != self.corners.1 {
            for h in self.corners.0.drain(..) { win::close(h); }
            if n > 0.0 { self.corners.0 = self.screens.iter().flat_map(|s| corners::open(s, n)).collect(); }
            self.corners.1 = round;
        }
        let does = format!("{}{:?}", hot::KEYS.map(|k| c.get(k)).join(" "), self.screens.iter().map(|s| s.all).collect::<Vec<_>>());
        if does != self.hot.1 { for h in self.hot.0.drain(..) { win::close(h); } self.hot = (self.screens.iter().flat_map(hot::open).collect(), does); }
        crate::alive::want();
        trail::want(c.get("trail").parse().unwrap_or(0));
        widgets::build(main);
        meter::build(main);
        hum::build(main);
        for b in sh(|s| s.bars.clone()) { shelf::accept(b, c.on("shelf")); }
        self.weather();
        own::want(if c.on("bar") { c.get("own_text") } else { "" }, c.num("own_every") as u64, self.me, OWN);
        bridge::always(c.on("bar") && c.on("bar_lyrics") || c.on("w_words"));
        self.verse();
        let hide = c.on("desk_icons");
        if hide || self.bare_desk { self.bare_desk = hide; crate::sys::explorer::icons(!hide); }
        self.keys();
        if let Some(d) = c.spotify.clone() { bridge::begin(self.me, LINK, d); }
        tray::begin((c.on("bar") && c.get("bar_tray") != "off") || corner);
        mullvad::want(c.on("mullvad"), self.me, VPN);
        clips::want(c.on("clips"), self.me);
        let live = c.on("bar") && c.on("live");
        watch::privacy(c.on("bar") && c.on("live_privacy"), self.me, USES);
        watch::autostart(live && c.on("watch_start"), self.me, STARTS);
        self.slow();
        self.tick();
        self.rest();
        desktops::keep();
        win::timer(self.me, SCAN, 60);
    }
}

struct HubView { hub: Hub, watch: open::Watcher }
impl View for HubView {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let me = &mut self.hub;
        if m == me.shellhook {
            // Debounce window events. Title changes can wait longer.
            if w.0 as u32 & 0x7FFF == HSHELL_REDRAW { win::timer(me.me, TITLE, 700); } else { win::timer(me.me, SCAN, 40); }
            return DONE;
        }
        if m == me.explorer {
            if !taskbar::was_us() {
                if cfg().on("look_guest") && guest::explorer_began() { crate::log("Explorer ended twice soon after it was given the look: switched off"); config::change(|c| c.set("look_guest", "off")); }
                me.build(true);
            }
            return DONE;
        }
        if m == me.changed { config::reload(); me.build(false); me.walls(0); return DONE; }
        match m {
            WM_TIMER => match w.0 {
                TICK => { me.tick(); if me.ticks == 3 { me.rest(); } }
                SLOW => me.slow(),
                SCAN | TITLE => { win::stop(me.me, w.0); me.scan(&mut self.watch); }
                KEYS => me.keys(),
                COUNT => timers::count(),
                VERSE => me.verse(),
                DRAGS => zones::look(),
                GLANCE => me.glance(),
                n if (SHOTS..SHOTS + 5).contains(&n) => { win::stop(me.me, n); crate::capture::begin(["area", "words", "color", "ruler", "film"][n - SHOTS]); }
                FINDS => { win::stop(me.me, FINDS); let s = arrange::screens(&me.screens); if let Some(l) = me.spots.get(&s) { arrange::back(&sh(|x| x.windows.clone()), l); } me.settled = s; }
                NEWSOVER => { live::beat(); tell_all(REDRAW); }
                PASTES => {
                    win::stop(me.me, PASTES);
                    let h = HWND(sh(|s| s.before) as _);
                    if !crate::DRY && open::is_window(h) { win::focus(h); win::keys(&[(VK_LCONTROL, false), (VK_V, false), (VK_V, true), (VK_LCONTROL, true)]); }
                }
                WALL => { win::stop(me.me, WALL); if !crate::DRY { let h = me.me.0 as isize; std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let g: Glass = crate::sys::look::glass(); win::post(HWND(h as _), GLASS, Box::into_raw(Box::new(g)) as usize, 0); unsafe { CoUninitialize(); } crate::trim(); }); } }
                // Also during full screen
                FRESH => { win::stop(me.me, FRESH); me.look_for_news(); }
                MINUTE => { crate::give_back(); if me.browser != crate::fox::engine().is_some() { me.keys(); } crate::sys::idle::minute(); crate::music::work::minute(); me.walls(0); me.weather(); me.keep(); { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; scenes::minute(t.wHour as u32 * 60 + t.wMinute as u32); } widgets::minute(me.me); if crate::ui::theme() != me.theme || me.picture() != me.painted { me.painted = me.picture(); me.build(false); }
                    if cfg().on("history") { crate::tasks::history::front(&me.front_program()); std::thread::spawn(crate::tasks::history::note); } }
                id => { desktops::tick(id); }
            },
            WM_HOTKEY => match w.0 as i32 { 13 => overview::tell(overview::TOGGLE), 15 => jot::toggle(), 16 => crate::bloatclip::tell("film"), 10 => panel::toggle(), 11 => launcher::toggle(true), 12 => win::post(sh(|s| s.launcher), LAUNCHER, 2, 0), 14 => me.files_pressed(), 17 => crate::fox::panic(), k if desktops::HOTKEYS.contains(&k) => desktops::hotkey(k as u16), _ => {} },
            SONG => {
                let song = sh(|s| s.media.as_ref().map(|m| m.song()).unwrap_or_default());
                sh(|s| {
                    let same = match (&s.song.cover, &song.cover) { (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b), (None, None) => true, _ => false };
                    if !same { s.cover = song.cover.as_ref().map(|p| Rc::new(Image::new(p.w, p.h, p.data.clone()))); }
                    s.song = song;
                });
                if cfg().get("colors_from") == "song" && crate::ui::sing(sh(|s| if s.song.playing { s.song.color } else { None })) { me.theme = crate::ui::theme(); tell_all(RELOAD); }
                me.rest();
                me.verse();
                hum::tell();
                tell_all(REDRAW);
            }
            DESKS => if desktops::heard(w.0) { win::timer(me.me, SCAN, 60); tell_all(REDRAW); },
            ICON => { icon_arrived(w); tell_all(REDRAW); }
            APPS => {
                let mut list = *unsafe { Box::from_raw(w.0 as *mut Vec<apps::App>) };
                if cfg().on("notepad") && !list.iter().any(|a| crate::notepad::theirs(&a.id) || crate::notepad::theirs(&a.target)) { let n = list.partition_point(|a| a.name.to_lowercase().as_str() < "notepad"); list.insert(n, apps::App { id: "own:notepad".into(), name: "Notepad".into(), target: String::new(), kind: crate::sys::kinds::KINDS.iter().position(|k| k.0 == "work").unwrap_or(0) }); }
                // Their links in the start menu are for the Start of Windows
                for (id, name, kind) in OURS { let low = name.to_lowercase(); list.retain(|a| !(a.name == name && a.target.ends_with(r"\antibloat.exe"))); let n = list.partition_point(|a| a.name.to_lowercase() < low); list.insert(n, apps::App { id: id.into(), name: name.into(), target: String::new(), kind: crate::sys::kinds::KINDS.iter().position(|k| k.0 == kind).unwrap_or(0) }); }
                if cfg().pins.is_none() { let pins = apps::windows_pins(&list); config::change(|c| c.pins = Some(pins)); }
                if cfg().start.is_none() && !me.asked { me.asked = true; let (l, h) = (list.clone(), me.me.0 as isize); std::thread::spawn(move || if let Some(p) = apps::start_pins(&l) { win::post(HWND(h as _), START, Box::into_raw(Box::new(p)) as usize, 0); }); }
                sh(|s| s.apps = Rc::new(list));
                me.snip();
                tell_all(REDRAW);
            }
            START => { let p = *unsafe { Box::from_raw(w.0 as *mut Vec<String>) }; config::change(|c| c.start = Some(p)); }
            NEWS => tray::take(*unsafe { Box::from_raw(w.0 as *mut tray::Mail) }),
            NET => { let n = [Net::None, Net::Wifi, Net::Cable][w.0.min(2)]; if sh(|s| s.net.replace(n)) != Some(n) { tell_all(REDRAW); } }
            REPORT => {
                // Log counts only, never content
                let l = bridge::now();
                crate::log(&format!("report: Spotify {}, window {}, liked {}, queue {}, words {:?}, calls {}", l.on, l.shown, l.liked.is_some(), l.next.len(), l.words.as_ref().map(|w| (w.1.len(), w.1.iter().filter(|x| x.0 > 0.0).count())), sh(|s| s.calls.calls.len())));
                if w.0 < 2 { bridge::words(w.0 == 1); }
                crate::log(&format!("report: version {}, screens {:?}", env!("CARGO_PKG_VERSION"), me.screens.iter().map(|s| (s.all.right - s.all.left, s.all.bottom - s.all.top, s.scale)).collect::<Vec<_>>()));
                sh(|s| for i in &s.tray { crate::log(&format!("icon {} form {} message {} picture {} hidden {} kind {}", i.exe.rsplit('\\').next().unwrap_or(""), i.version, i.message, i.image.is_some(), i.hidden, kinds::KINDS.get(tray::kind(i)).map_or("put away", |k| k.0))); });
            }
            PASTE => win::timer(me.me, PASTES, 90),
            WM_CLIPBOARDUPDATE => clips::heard(me.me),
            KEYVOL => {
                let now = audio::level();
                match (w.0, now) { (0, Some((_, m))) => audio::mute(!m), (d, Some((v, _))) => audio::set(((v * 50.0).round() + if d == 2 { 1.0 } else { -1.0 }) / 50.0), _ => {} }
                let v = audio::level();
                sh(|s| s.volume = v);
                if let Some((l, m)) = v { live::say(live::News { rank: 2, sign: sign::SOUND[3], text: if m { "Muted".into() } else { bar::percent(l) }, ms: 1200, part: Some(if m { 0.0 } else { l }), ink: live::Ink::Plain, act: None }); }
            }
            USES => { let u = *unsafe { Box::from_raw(w.0 as *mut Vec<watch::Use>) }; sh(|s| s.uses = u); tell_all(REDRAW); }
            STARTS => {
                let p = *unsafe { Box::from_raw(w.0 as *mut crate::debloat::startup::Program) };
                let name = p.title.clone();
                live::say(live::News { rank: 5, sign: sign::SHIELD, text: format!("{name} wants to start with Windows"), ms: 15_000, part: None, ink: live::Ink::Warn, act: Some(Rc::new(move || {
                    let c = crate::debloat::startup::Change { name: p.name.clone(), place: p.place, on: false };
                    menu::show(vec![item(sign::CHECK, format!("Let {} start with Windows", p.title), || live::dismiss(sign::SHIELD)), item(sign::CLOSE, "Switch it off", move || { live::dismiss(sign::SHIELD); if c.place.machine() { crate::sys::ourselves("--settings startup"); } else if let Err(e) = crate::debloat::startup::set(&c, &crate::debloat::steps::Whom(None)) { crate::log(&format!("startup: {e}")); } })], win::pointer(), false);
                })) });
            }
            WM_DEVICECHANGE => {
                // DBT_DEVICEARRIVAL of a volume
                if w.0 == 0x8000 && l.0 != 0 && cfg().on("live_devices") {
                    let d = unsafe { std::slice::from_raw_parts(l.0 as *const u32, 4) };
                    if d[1] == 2 { for n in (0..26u8).filter(|n| d[3] >> n & 1 == 1) {
                        let letter = (b'A' + n) as char;
                        live::say(live::News { rank: 5, sign: "\u{E88E}", text: format!("Drive {letter}: is here"), ms: 6000, part: None, ink: live::Ink::Plain, act: Some(Rc::new(move || crate::sys::ourselves(&format!("--files {letter}:\\")))) });
                    } }
                }
                return None;
            }
            NEWER => {
                let n = *unsafe { Box::from_raw(w.0 as *mut crate::sys::fresh::News) };
                live::say(live::News { rank: 5, sign: "\u{E896}", text: format!("AntiBloat {} is there", n.version), ms: 30_000, part: None, ink: live::Ink::Good, act: Some(Rc::new(|| { live::dismiss("\u{E896}"); crate::sys::ourselves("--settings system"); })) });
            }
            SPICED => {
                let n = *unsafe { Box::from_raw(w.0 as *mut String) };
                live::say(live::News { rank: 5, sign: "\u{E896}", text: format!("Spicetify {n} is there"), ms: 30_000, part: None, ink: live::Ink::Good, act: Some(Rc::new(|| { live::dismiss("\u{E896}"); crate::sys::ourselves("--settings link"); })) });
            }
            OVERVIEW => overview::tell(w.0),
            // Wait for Start to fade out before taking the picture
            CAPTURE => win::timer(me.me, SHOTS + w.0.min(4), if l.0 == 1 { 1 } else { 220 }),
            WALLS => me.walls(w.0),
            VPN => { me.vpn_news(); tell_all(REDRAW); vpn::heard(); }
            GLASS => {
                let (l, tint) = *unsafe { Box::from_raw(w.0 as *mut Glass) };
                crate::ui::ground::take(l);
                widgets::build(me.screens[0]);
                if tint != cfg().wall_tint { config::change(|c| c.wall_tint = tint); }
                me.theme = crate::ui::theme();
                me.tell_windows();
                tell_all(RELOAD);
            }
            LINK => { win::post(sh(|s| s.panel), LINK, 0, 0); me.verse(); }
            WEATHER => { me.sky = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(if w.0 == 1 { 3000 } else { 0 })); widgets::tell(); tell_all(REDRAW); }
            OWN => tell_all(REDRAW),
            WM_COPYDATA if unsafe { (*(l.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT)).dwData } == FILM => {
                let c = unsafe { &*(l.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT) };
                let s = if c.lpData.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, (c.cbData as usize / 2).min(2000)) }) };
                // Any process can send this, so only open existing MP4 files
                let bad = !(s.to_lowercase().ends_with(".mp4") && !s.contains('"') && std::path::Path::new(&s).is_file());
                live::say(live::News { rank: 2, sign: "\u{E714}", text: if bad { "The film could not be made".into() } else { "Film saved. Press to see it".into() }, ms: 9000, part: None, ink: if bad { live::Ink::Bad } else { live::Ink::Good }, act: (!bad).then(|| -> Rc<dyn Fn()> { Rc::new(move || { live::dismiss("\u{E714}"); crate::sys::ourselves(&format!("--view \"{s}\"")); }) }) });
                return Some(LRESULT(1));
            }
            NOTE => jot::toggle(),
            RUN => order::toggle(),
            RECORDS => return Some(LRESULT(me.record_key as isize)),
            SCENE => scenes::tell(w.0, l.0),
            SAYS => { let s = *unsafe { Box::from_raw(w.0 as *mut String) }; live::say(live::News { rank: 2, sign: "\u{E946}", text: s, ms: 5000, part: None, ink: live::Ink::Warn, act: None }); }
            JOB => job(w.0, l.0),
            PHOTO => { let (k, p) = *unsafe { Box::from_raw(w.0 as *mut (String, crate::sys::media::Pixels)) }; widgets::photo(k, p); }
            SPICE => spice(w.0 == 1),
            CALL => { sh(|s| if let Some(d) = &s.discord { s.calls = d.seen(); }); win::post(sh(|s| s.panel), CALL, 0, 0); }
            FACE => { let (a, p) = *unsafe { Box::from_raw(w.0 as *mut discord::Face) }; sh(|s| s.faces.insert(a, Rc::new(Image::new(p.w, p.h, p.data)))); win::post(sh(|s| s.panel), CALL, 0, 0); }
            PERSON => person(*unsafe { Box::from_raw(w.0 as *mut Option<discord::Menu>) }),
            FRONT => if !crate::DRY {
                // Close the panel first, it would take the focus back
                let (h, p) = (HWND(w.0 as _), sh(|s| s.panel));
                unsafe { SendMessageW(p, FRONT, None, None); let _ = ShowWindowAsync(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW }); }
                win::focus(h);
            },
            USED => if w.0 == 1 { crate::tasks::history::forget(); } else { crate::tasks::history::save(); },
            RETURNED => { config::change(|c| c.seen_build = crate::debloat::facts::exact_build()); sh(|s| s.returned = w.0); tell_all(REDRAW); }
            LAUNCHER => win::post(sh(|s| s.launcher), LAUNCHER, w.0, 0),
            PANEL => panel::toggle(),
            RELOAD => { me.build(false); me.walls(0); }
            QUIT | WM_CLOSE => unsafe { PostQuitMessage(0) },
            // Session end: restore the taskbar in time
            WM_ENDSESSION => if w.0 != 0 { taskbar::restore(); },
            WM_DISPLAYCHANGE => {
                me.build(false);
                // Windows has finished moving windows after the monitor change
                if cfg().on("arrange_auto") && arrange::screens(&me.screens) != me.settled { win::timer(me.me, FINDS, 1500); }
            }
            WM_SETTINGCHANGE => {
                let what = if l.0 != 0 { unsafe { windows::core::PCWSTR(l.0 as _).to_string().unwrap_or_default() } } else { String::new() };
                if what == "ImmersiveColorSet" && crate::ui::theme() != me.theme { me.build(false); me.walls(0); }
                if w.0 as u32 == SPI_SETDESKWALLPAPER.0 && !me.glass.is_empty() { win::timer(me.me, WALL, 700); }
            }
            WM_POWERBROADCAST => if w.0 as u32 == PBT_POWERSETTINGCHANGE { me.dark = unsafe { (*(l.0 as *const POWERBROADCAST_SETTING)).Data[0] == 0 }; me.rest(); },
            WM_WTSSESSION_CHANGE => if w.0 as u32 == WTS_SESSION_UNLOCK { me.tick(); },
            _ => return None,
        }
        DONE
    }
}

/// Explorer sometimes shows its taskbar again, and not every window change reaches the shell hook
/// Location events of the active window. All windows would be too many.
#[derive(Default)]
struct Front { hook: std::cell::Cell<HWINEVENTHOOK>, /** Window, process, thread */ of: std::cell::Cell<(isize, u32, u32)>, at: std::cell::Cell<RECT>, pointer: std::cell::Cell<POINT> }
thread_local!(static AHEAD: Front = Front::default());
impl Front {
    fn listen(&self, on: bool) {
        let old = self.hook.take();
        if !old.is_invalid() { unsafe { let _ = UnhookWinEvent(old); } }
        let (h, id, thread) = self.of.get();
        self.at.set(win::rect_of(HWND(h as _)));
        if on && thread != 0 { self.hook.set(unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(event), id, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }); }
    }
}
/// Files takes the place of a dialog for opening and saving. The process that does it is watched: without an answer Windows' own window is shown again.
fn pick(h: HWND) {
    use crate::files::pick::*;
    if crate::DRY || !is_one(h) || !hide(h) { return; }
    let h = h.0 as isize;
    std::thread::spawn(move || {
        let r = std::env::current_exe().and_then(|me| std::process::Command::new(me).args(["--pick", &h.to_string()]).spawn()).and_then(|mut c| c.wait());
        if let Err(e) = &r { crate::log(&format!("files for a dialog: {e}")); }
        if hidden(HWND(h as _)) { reveal(HWND(h as _)); }
    });
}
extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    // Windows mixes every step of the mouse into the events of the active window, 1000 a second with a fast one. So nobody listens while it moves, and a look now and then is enough.
    if object == OBJID_CURSOR.0 { return AHEAD.with(|f| if !f.hook.get().is_invalid() { f.listen(false); f.pointer.set(win::pointer()); win::timer(sh(|s| s.hub), GLANCE, 250); }); }
    if object != 0 { return; }
    if e == EVENT_OBJECT_SHOW { if (cfg().on("dock") || cfg().on("bar") && cfg().get("bar_windows") != "off") && matches!(win::class_of(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") && open::process_of(h) != std::process::id() { win::hide(h); } return; }
    // Comes before the window can be seen
    if e == EVENT_SYSTEM_FOREGROUND && !win::visible(h) && cfg().on("files_pick") { pick(h); }
    // Ignore child objects
    if e == EVENT_OBJECT_LOCATIONCHANGE && h != unsafe { GetForegroundWindow() } { return; }
    let hub = sh(|s| s.hub);
    if e == EVENT_SYSTEM_MOVESIZESTART { if zones::begin(h) { win::timer(hub, DRAGS, 16); } return; }
    if e == EVENT_SYSTEM_MOVESIZEEND { win::stop(hub, DRAGS); zones::end(); }
    win::timer(hub, SCAN, 40);
}

fn weather_now() -> Option<crate::sys::weather::Weather> {
    use crate::sys::weather::*;
    if !postcard::drawing() { return now(); }
    let day = |week, sky, low, high| Day { week, sky, low, high };
    Some(Weather { place: "Springfield".into(), sky: Sky::Some, night: false, now: 18.0, feels: 17.0, days: vec![day(0, Sky::Some, 11.0, 19.0), day(1, Sky::Clear, 12.0, 22.0), day(2, Sky::Rain, 10.0, 16.0), day(3, Sky::Cloud, 9.0, 17.0), day(4, Sky::Clear, 11.0, 21.0)] })
}
fn own_now() -> String { if postcard::drawing() { if cfg().get("own_text").is_empty() { String::new() } else { "3 builds green".into() } } else { own::now() } }
/// Current and next lyric line
pub fn words_now() -> Option<(String, String)> {
    if postcard::drawing() { return Some(("Every window on the street is gold".into(), "and nobody is going home".into())); }
    let l = bridge::now();
    let song = sh(|s| s.song.clone());
    let (_, lines) = l.words.filter(|w| w.0 == l.uri && song.player == "Spotify" && !song.title.is_empty())?;
    let n = bridge::line_at(&lines, song.position())?;
    let s = lines[n].1.trim().to_string();
    (s.chars().any(char::is_alphanumeric)).then(|| (s, lines.get(n + 1).map(|l| l.1.trim().to_string()).unwrap_or_default()))
}
static BIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn bin_full() -> bool { BIN.load(std::sync::atomic::Ordering::Relaxed) }
/// SHQueryRecycleBin scans all drives, so on a thread and rate limited
fn look_at_bin() {
    use std::sync::{Mutex, atomic::Ordering::Relaxed};
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if crate::DRY { return; }
    { let Ok(mut l) = LAST.lock() else { return }; if l.is_some_and(|t| t.elapsed().as_secs() < 8) { return; } *l = Some(std::time::Instant::now()); }
    std::thread::spawn(|| unsafe {
        use windows::Win32::UI::Shell::*;
        let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        if SHQueryRecycleBinW(None, &mut i).is_ok() && BIN.swap(i.i64NumItems > 0, Relaxed) != (i.i64NumItems > 0) { win::post(win::hub(), OWN, 0, 0); }
    });
}
fn name_of(id: &str) -> String { sh(|s| s.apps.iter().find(|a| a.id == id).map(|a| a.name.clone())).unwrap_or_else(|| "This app".into()) }
/// From any thread
/// Things that are moved by hand must not end up on each other. Says so, and the caller puts it back.
fn occupied(r: RECT, others: impl IntoIterator<Item = HWND>) -> bool {
    // Their pictures have some air around them
    let air = 8;
    let meets = others.into_iter().filter(|h| win::visible(*h)).map(win::rect_of).any(|o| r.left + air < o.right && r.right - air > o.left && r.top + air < o.bottom && r.bottom - air > o.top);
    if meets { live_says("Something is there already, so it went back".into()); }
    meets
}
fn live_says(s: String) { win::post(win::hub(), SAYS, Box::into_raw(Box::new(s)) as usize, 0); }
/// From the recorder process
/// From the process that made the film. `None`: it failed.
pub fn filmed(p: Option<std::path::PathBuf>) { let h = win::hub(); if h.is_invalid() { return; } let s = p.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(); let b: Vec<u16> = s.encode_utf16().collect(); let c = windows::Win32::System::DataExchange::COPYDATASTRUCT { dwData: FILM, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ }; unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 1000, None); } }
const FILM: usize = 0x4631;
/// Progress from Files, shown after one second
fn job(w: usize, from: isize) {
    thread_local!(static SINCE: RefCell<std::collections::BTreeMap<isize, std::time::Instant>> = const { RefCell::new(std::collections::BTreeMap::new()) });
    const SIGN: &str = "\u{E8C8}";
    let (part, what) = ((w & 0xFFFF) as f32 / 1000.0, ["Copying", "Moving", "Deleting"][(w >> 16).min(2)]);
    let c = cfg();
    if part > 1.0 || !c.on("live") || !c.on("live_jobs") { SINCE.with_borrow_mut(|s| s.remove(&from)); return live::dismiss(SIGN); }
    let gone = SINCE.with_borrow_mut(|s| s.entry(from).or_insert_with(std::time::Instant::now).elapsed().as_secs_f32());
    if gone < 1.0 { return; }
    let left = if part > 0.03 && gone > 3.0 { let n = (gone * (1.0 - part) / part).ceil() as u64; format!("{what}, {} left", timers::long(if n > 60 { n.div_ceil(60) * 60 } else { n.div_ceil(5) * 5 })) } else { what.to_string() };
    live::say(live::News { rank: 4, sign: SIGN, text: left, ms: 5000, part: Some(part), ink: live::Ink::Plain, act: Some(Rc::new(move || open::bring(HWND(from as _)))) });
}
fn taken(s: &win::Screen) -> bool { taken_by(s, unsafe { GetForegroundWindow() }, &sh(|x| x.windows.iter().map(|w| HWND(w.h as _)).collect::<Vec<_>>())) }
/// `list`: windows in z-order. Used while the focus is on another monitor or on a small window over a game. Only a window that reaches up to the bar brings it back.
fn taken_by(s: &win::Screen, front: HWND, list: &[HWND]) -> bool {
    let here = |h: HWND| { let (r, a) = (win::rect_of(h), s.all); let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2); x >= a.left && x < a.right && y >= a.top && y < a.bottom };
    let between = front.is_invalid() || matches!(win::class_of(front).as_str(), "XamlExplorerHostIslandWindow" | "ForegroundStaging");
    let low = cfg().get("bar_edge") == "bottom";
    let meets = |h: HWND| { let r = win::rect_of(h); if low { r.bottom >= s.work.bottom } else { r.top <= s.work.top } };
    win::fills(front, s) || (between || !here(front) || list.contains(&front)) && list.iter().find(|h| here(**h) && (win::fills(**h, s) || meets(**h))).is_some_and(|h| win::fills(*h, s))
}

pub fn read_apps(hub: isize) {
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        win::post(HWND(hub as _), APPS, Box::into_raw(Box::new(apps::all())) as usize, 0);
        unsafe { CoUninitialize(); }
    });
}

pub fn run(tries: u32) {
    unsafe {
        // Bar and Start have to answer when other programs use every core
        { use windows::Win32::System::Threading::*; let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS); }
        // OLE for drag and drop
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        let word = |n: &str| RegisterWindowMessageW(&HSTRING::from(n));
        let hub = Hub { me: HWND::default(), browser: false, consoles: None, edges: None, scanned: false, since: std::time::Instant::now(), town: None, sky: None, bare_desk: false, pace: 0, bare: 0, files_key: false, record_key: false, watch_bar: HWINEVENTHOOK::default(), meter: Meter::default(), ticks: 0, asked: false, look: String::new(), corners: Default::default(), spots: HashMap::new(), settled: String::new(), hot: Default::default(), vpn: None, glass: String::new(), painted: String::new(), linux: false, shellhook: word("SHELLHOOK"), explorer: word("TaskbarCreated"), changed: word("AntiBloat.Changed"), dark: false, screens: vec![], theme: crate::ui::theme() };
        // Message-only windows don't receive broadcasts
        let style = win::Style { class: "AntiBloat.Hub", title: "AntiBloat", style: WS_POPUP, ex: WS_EX_TOOLWINDOW, rect: RECT::default(), owner: None };
        let Ok((h, view)) = win::open(HubView { hub, watch: open::Watcher::default() }, style) else { return crate::log("no hub") };
        view.borrow_mut().hub.me = h;
        sh(|s| s.hub = h);
        for m in ["AntiBloat.Changed", "TaskbarCreated"] { let _ = ChangeWindowMessageFilterEx(h, word(m), MSGFLT_ALLOW, None); }
        // Start the guard before hiding the taskbar
        crate::sys::ourselves(&format!("--guard {} {tries}", std::process::id()));
        let _ = RegisterShellHookWindow(h);
        let mut hooks = vec![];
        let own = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)] { hooks.push(SetWinEventHook(a, b, None, Some(event), 0, 0, own)); }
        let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
        let screen = windows::core::GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
        let power = RegisterPowerSettingNotification(h.into(), &screen, DEVICE_NOTIFY_WINDOW_HANDLE);
        desktops::begin(h, DESKS);
        keyboard::begin(h);
        read_apps(h.0 as isize);
        sh(|s| s.media = Some(Media::new(h, SONG)));
        let new = config::first_time();
        view.borrow_mut().hub.build(true);
        // First start
        // The desktops of a new user stay until they choose
        if new { config::change(|c| { c.set("design", "linux"); c.set("desk_limit", "any"); }); crate::sys::ourselves("--settings hello"); }
        stats::hear_net(|| { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); win::post(win::hub(), NET, stats::net() as usize, 0); CoUninitialize(); });
        let v = env!("CARGO_PKG_VERSION");
        if cfg().told_news != v { config::change(|c| c.told_news = v.into()); if !new && cfg().on("live") && cfg().on("bar") { live::say(live::News { rank: 5, sign: "\u{E789}", text: format!("AntiBloat {v}: see what is new"), ms: 25_000, part: None, ink: live::Ink::Good, act: Some(Rc::new(|| { live::dismiss("\u{E789}"); crate::sys::ourselves("--settings new"); })) }); } }
        crate::debloat::watch::after_update(h);
        crate::sys::discord::mend();
        std::thread::spawn(boost::mend);
        win::timer(h, MINUTE, 60_000);
        win::post(h, WALLS, (cfg().get("wall_every") == "start") as usize, 0);
        win::timer(h, FRESH, 45_000);
        win::run(|m| shelf::drag(m) || jot::key(m));
        calls(false, false);
        mullvad::want(false, h, VPN);
        clips::want(false, h);
        meter::end();
        hum::end();
        watch::privacy(false, h, USES);
        watch::autostart(false, h, STARTS);
        crate::sys::discord::rest();
        boost::end();
        if cfg().on("history") { crate::tasks::history::save(); }

        // Clean exit: taskbar hooks first, then the taskbar, then the rest
        AHEAD.with(|f| f.listen(false));
        let bar = view.borrow().hub.watch_bar;
        for x in hooks.into_iter().chain([bar]) { let _ = UnhookWinEvent(x); }
        tray::end();
        // Make sure Explorer is running
        if !crate::sys::explorer::there() { crate::sys::explorer::ensure(); }
        taskbar::restore();
        crate::sys::look::restore();
        for b in sh(|s| { let mut l = std::mem::take(&mut s.bars); l.append(&mut s.docks); l.extend([std::mem::take(&mut s.dock), std::mem::take(&mut s.island)]); l }) { win::hide(b); win::close(b); }
        widgets::end();
        crate::alive::end();
        for x in sh(|s| s.windows.clone()) { open::tint(HWND(x.h as _), None); }
        if let Ok(p) = power { let _ = UnregisterPowerSettingNotification(p); }
        desktops::end();
        // Free images before the drawing tools
        drop(sh(std::mem::take));
        win::close(h);
        win::forget();
    }
}

pub fn power(what: &str) {
    if crate::DRY { return; }
    use windows::Win32::{Foundation::LUID, Security::*, System::{Shutdown::*, Threading::*}};
    unsafe {
        let mut token = HANDLE::default();
        if matches!(what, "restart" | "off" | "sleep") && OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).is_ok() {
            let mut id = LUID::default();
            let _ = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut id);
            let t = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
            let _ = AdjustTokenPrivileges(token, false, Some(&t), 0, None, None);
            let _ = CloseHandle(token);
        }
        let why = SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED;
        let _ = match what {
            "lock" => LockWorkStation(),
            "sleep" => { std::thread::spawn(|| { SetSuspendState(0, 0, 0); }); Ok(()) }
            "leave" => ExitWindowsEx(EWX_LOGOFF, why),
            "restart" => ExitWindowsEx(EWX_REBOOT | EWX_RESTARTAPPS, why),
            "off" => ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN | EWX_RESTARTAPPS, why),
            _ => Ok(()),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Read only: window to app mapping
    /// Whatever page is open, a browser keeps Ctrl + T
    #[test]
    fn ctrl_t_stays_in_browsers() {
        let pf = r"c:\program files";
        let browsers = [(format!(r"{pf}\mozilla firefox\firefox.exe"), "\u{2014} Mozilla Firefox"), (r"c:\program files\windowsapps\mozilla.firefox_144.0.0.0_x64__n80bbvh6b1yt2\vfs\programfiles\firefox package root\firefox.exe".into(), "\u{2014} Mozilla Firefox"), (format!(r"{pf}\google\chrome\application\chrome.exe"), "- Google Chrome"), (format!(r"{pf} (x86)\microsoft\edge\application\msedge.exe"), "- Microsoft Edge"), (format!(r"{pf}\bravesoftware\brave-browser\application\brave.exe"), "- Brave"), (r"c:\users\a\appdata\local\programs\opera gx\opera.exe".into(), "- Opera"), (format!(r"{pf}\zen browser\zen.exe"), "\u{2014} Zen Browser"), (r"c:\users\a\appdata\local\vivaldi\application\vivaldi.exe".into(), "- Vivaldi"), (format!(r"{pf}\librewolf\librewolf.exe"), "\u{2014} LibreWolf")];
        for (exe, end) in &browsers { for page in ["", "New Tab", "YouTube", "Discord | #general", "Spotify - Web Player", "ChatGPT", "Claude", "WhatsApp", "GitHub", "Twitch", "Steam Community", "Settings", "File Explorer", "Terminal"] {
            assert!(uses_ctrl_t("MozillaWindowClass", &format!("{page} {end}"), exe), "{page} {end}");
        } }
        // Tabs of File Explorer and of ours, and programs that are only known by their title
        assert!(uses_ctrl_t("CabinetWClass", "Downloads - File Explorer", r"c:\windows\explorer.exe") && uses_ctrl_t("AntiBloat.Files", "Home - Files", "") && uses_ctrl_t("AntiBloat.Notepad", "a.txt", ""));
        assert!(uses_ctrl_t("Chrome_WidgetWin_1", "main.rs - shop - Visual Studio Code", r"c:\users\a\appdata\local\programs\microsoft vs code\code.exe"));
        // Free on the desktop and where nothing uses it
        for (class, title, exe) in [("Progman", "Program Manager", r"c:\windows\explorer.exe"), ("WorkerW", "", r"c:\windows\explorer.exe"), ("", "", ""), ("Chrome_WidgetWin_1", "#general | Server - Discord", r"c:\users\a\appdata\local\discord\app-1.0.9\discord.exe"), ("Chrome_WidgetWin_0", "Spotify Premium", r"c:\users\a\appdata\roaming\spotify\spotify.exe")] { assert!(!uses_ctrl_t(class, title, exe), "{title}"); }
    }
    #[test]
    fn windows_and_their_apps() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let list = apps::all();
        for w in open::Watcher::default().list() { println!("told {:40} exe {:80} -> {}", w.app, w.exe, app_id(&w, &list)); }
        for a in list.iter().filter(|a| a.name.contains("iscord")) { println!("{a:?}"); }
    }
    /// Needs a browser on this PC
    #[test]
    fn apps_bring_their_own_lines() {
        crate::monkey::apart("lines");
        let list = apps::all();
        let Some(a) = list.iter().find(|a| jump::tasks(&a.id).iter().any(|t| t.name == "New window")) else { return println!("no browser") };
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            let s = crate::monkey::furnish(linux, theme);
            config::change(|c| { c.pins = Some(vec![a.id.clone()]); c.start = c.pins.clone(); });
            for (k, v) in [("dock_hide", "never"), ("dock_start", "off")] { config::set_for_test(k, v); }
            sh(|x| x.apps = Rc::new(vec![a.clone()]));
            for open in [false, true] {
                let w = Window { h: 1, title: "A page - Browser".into(), app: a.id.clone(), exe: a.target.clone() };
                sh(|x| x.windows = if open { vec![w] } else { vec![] });
                let d = dock::open(s).unwrap();
                unsafe { SendMessageW(d, SHOW, Some(WPARAM(1)), Some(LPARAM(0))); }
                for _ in 0..60 { crate::monkey::pump(5); if let Some(v) = win::find(d) { v.borrow_mut().message(REDRAW, WPARAM(0), LPARAM(0)); v.borrow_mut().frame(); } }
                let r = win::rect_of(d);
                let at = ((r.right - r.left) / 2) as isize | (((r.bottom - r.top) * 7 / 10) as isize) << 16;
                unsafe { SendMessageW(d, WM_RBUTTONUP, Some(WPARAM(0)), Some(LPARAM(at))); }
                let l = menu::lines();
                assert!(l.iter().map(|t| t.to_lowercase()).any(|t| t.contains("private") || t.contains("incognito")), "{l:?}");
                assert_eq!(l.iter().filter(|t| t.to_lowercase().contains("new window")).count(), 1, "{l:?}");
                assert_eq!(l.contains(&"Open".to_string()), !open, "{l:?}");
                crate::monkey::menu(&format!("browser-{theme}-{open}"));
                win::close(d);
            }
        }
    }
    #[test]
    fn the_bar_makes_room_for_a_film() {
        crate::monkey::apart("film");
        let s = crate::monkey::furnish(true, "dark");
        let RECT { left, top, right, bottom } = s.all;
        let window = |rect: RECT| { let h = win::open(Nothing, win::Style { class: "AntiBloat.Test", title: "x", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect, owner: None }).unwrap().0; unsafe { let _ = ShowWindow(h, SW_SHOWNA); } h };
        let (film, small, below) = (window(s.all), window(RECT { left: left + 50, top: top + 50, right: left + 700, bottom: top + 500 }), window(RECT { top: top + 36, ..s.all }));
        let far = window(RECT { left: right + 10, top, right: right + 500, bottom });
        let s = win::Screen { work: RECT { top: top + 36, ..s.all }, ..s };
        assert!(taken_by(&s, film, &[film]) && taken_by(&s, small, &[small, film]) && !taken_by(&s, below, &[below, film]), "a small window in front of it doesn't bring the bar, a large one does");
        assert!(!taken_by(&s, small, &[small, below, film]) && !taken_by(&s, small, &[small]) && !taken_by(&s, small, &[film]), "the film is behind a large window, there is none, or something of ours is in front");
        assert!(taken_by(&s, far, &[far, film]) && taken_by(&s, far, &[far, small, film]) && !taken_by(&s, far, &[far, below, film]), "the keyboard is on another screen");
        assert!(taken_by(&s, HWND::default(), &[film]) && !taken_by(&s, HWND::default(), &[]), "nothing is in front for a moment");
        let bar = bar::open(s).unwrap();
        let shows = |list: &[HWND]| { sh(|x| x.windows = list.iter().map(|h| Window { h: h.0 as isize, title: String::new(), app: String::new(), exe: String::new() }).collect()); unsafe { SendMessageW(bar, REDRAW, None, None); } let v = win::find(bar).unwrap(); let t = std::time::Instant::now(); while v.borrow_mut().frame() { assert!(t.elapsed().as_secs() < 3, "it never rests"); crate::monkey::pump(5); } (win::visible(bar), win::rect_of(bar)) };
        let there = shows(&[]);
        assert!(there.0 && there.1.top == top, "{there:?}");
        assert_eq!(shows(&[film]), (false, there.1));
        assert_eq!(shows(&[small, film]), (false, there.1));
        assert_eq!(shows(&[below, film]), there);
        sh(|x| x.windows = vec![Window { h: film.0 as isize, title: String::new(), app: String::new(), exe: String::new() }]);
        assert!(!win::visible(bar::open(s).unwrap()), "a new bar while the film goes on");
    }
    /// VALORANT, as it was reported: 1920 x 1080 at 0,36
    #[test]
    fn a_game_below_the_bar_goes_up() {
        crate::monkey::apart("game");
        let s = crate::monkey::furnish(true, "dark");
        let s = win::Screen { work: RECT { top: s.all.top + 36, ..s.all }, ..s };
        let low = RECT { top: s.all.top + 36, bottom: s.all.bottom + 36, ..s.all };
        let window = |style, rect| { let h = win::open(Nothing, win::Style { class: "AntiBloat.Test", title: "x", style, ex: WINDOW_EX_STYLE(0), rect, owner: None }).unwrap().0; unsafe { let _ = ShowWindow(h, SW_SHOWNA); } h };
        let game = window(WS_POPUP | WS_MINIMIZEBOX, low);
        assert!(win::fills(game, &s) && taken_by(&s, game, &[game]), "the bar goes although the game is not at the edge");
        open::lift(game, &s);
        crate::monkey::pump(20);
        assert_eq!(win::rect_of(game), s.all);
        assert!(win::fills(game, &s));
        // One line less while a small window is in front, as measured there
        let small = window(WS_POPUP, RECT { left: s.all.left + 50, top: s.all.top + 90, right: s.all.left + 700, bottom: s.all.top + 500 });
        for top in [s.all.top, low.top] {
            unsafe { let _ = SetWindowPos(game, None, low.left, top, s.all.right - s.all.left, s.all.bottom - s.all.top - 1, SWP_NOZORDER | SWP_NOACTIVATE); }
            assert!(taken_by(&s, small, &[small, game]), "{top}");
            open::lift(game, &s);
            crate::monkey::pump(20);
            assert_eq!(win::rect_of(game), RECT { bottom: s.all.bottom - 1, ..s.all });
        }
        unsafe { let _ = SetWindowPos(game, None, 0, 0, s.all.right - s.all.left, s.all.bottom - s.all.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        // Not a game: a frame, not as large as the screen, or somewhere else
        for (style, rect) in [(WS_POPUP | WS_THICKFRAME, low), (WS_POPUP, RECT { bottom: s.all.bottom, ..low }), (WS_POPUP, RECT { top: low.top + 1, bottom: low.bottom + 1, ..low })] {
            let h = window(style, rect);
            let was = win::rect_of(h);
            open::lift(h, &s);
            crate::monkey::pump(20);
            assert!(!win::fills(h, &s) && win::rect_of(h) == was, "{rect:?}");
        }
        // One that always goes back is left alone after a few times
        let mut times = 0;
        for _ in 0..20 { unsafe { let _ = SetWindowPos(game, None, low.left, low.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } open::lift(game, &s); crate::monkey::pump(5); times += (win::rect_of(game) == s.all) as i32; }
        assert!((1..6).contains(&times), "{times}");
        assert!(win::fills(game, &s), "the bar stays away all the same");
    }
    struct Nothing;
    impl View for Nothing { fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None } }
    #[test]
    fn odd_things_are_drawn() {
        crate::monkey::apart("odd");
        for (linux, theme, corners, size) in [(true, "dark", "round", "36"), (true, "light", "none", "64"), (false, "dark", "soft", "24"), (false, "light", "round", "64")] {
            let s = crate::monkey::furnish(linux, theme);
            for (k, v) in [("dock_hide", "never"), ("bar_tray", "show"), ("bar_status", "on"), ("bar_title", "on"), ("bar_moves", "on"), ("corners", corners), ("dock_size", size)] { config::set_for_test(k, v); }
            for (wide, scale) in [(1920, 1.0), (2880, 1.5), (800, 2.0), (200, 1.0)] {
                let s = win::Screen { scale, all: RECT { left: 0, top: 0, right: wide, bottom: 1080 }, work: RECT { left: 0, top: 36, right: wide, bottom: 1080 }, ..s };
                let parts = [(launcher::open(s).unwrap(), LAUNCHER, 0), (launcher::open(s).unwrap(), LAUNCHER, 1), (panel::open(s).unwrap(), PANEL, 0), (dock::open(s).unwrap(), SHOW, 1), (island::open(s).unwrap(), SHOW, 1), (bar::open(s).unwrap(), REDRAW, 0)];
                for (h, m, w) in parts {
                    unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(0))); }
                    for _ in 0..12 { if let Some(v) = win::find(h) { v.borrow_mut().frame(); } }
                    if m == LAUNCHER { for c in "👍🏽שלום\u{7}e\u{301}   ".encode_utf16().chain([0xD83D, 0xDC4D, 0xDC4D, 0xFFFF]) { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } } }
                    if let Some(v) = win::find(h) { v.borrow_mut().frame(); }
                    assert!(unsafe { IsWindow(Some(h)) }.as_bool());
                    win::close(h);
                }
            }
            crate::monkey::pump(20);
        }
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn shell_holds() {
        crate::monkey::apart("shell");
        for (seed, (linux, theme)) in [(true, "dark"), (true, "light"), (false, "dark"), (false, "light")].into_iter().enumerate() {
            let s = crate::monkey::furnish(linux, theme);
            for (k, v) in [("dock_hide", "never"), ("bar_tray", "show"), ("bar_status", "on"), ("bar_title", "on"), ("bar_moves", "on")] { config::set_for_test(k, v); }
            let parts: Vec<(&str, HWND, Option<u32>)> = vec![("launcher", launcher::open(s).unwrap(), Some(LAUNCHER)), ("panel", panel::open(s).unwrap(), Some(PANEL)), ("dock", dock::open(s).unwrap(), Some(SHOW)), ("island", island::open(s).unwrap(), Some(SHOW)), ("bar", bar::open(s).unwrap(), None)];
            for (n, (name, h, begin)) in parts.into_iter().enumerate() {
                for round in 0..5usize {
                    if let Some(m) = begin { unsafe { SendMessageW(h, m, Some(WPARAM(if m == SHOW { 1 } else { round % 2 })), Some(LPARAM(0))); } }
                    let r = win::rect_of(h);
                    crate::monkey::play(h, ((r.right - r.left).max(200), (r.bottom - r.top).max(60)), (seed * 1000 + n * 10 + round + 1) as u64, 70);
                    assert!(unsafe { IsWindow(Some(h)) }.as_bool(), "{name} is gone");
                }
                win::close(h);
            }
            crate::monkey::pump(30);
        }
    }
    #[test]
    fn start_closes_behind_an_app() {
        crate::monkey::apart("start");
        for linux in [true, false] {
            let s = crate::monkey::furnish(linux, "dark");
            sh(|s| s.apps = Rc::new(["Notes", "Discord Canary", "Paint"].iter().map(|n| apps::App { id: format!("test.{n}"), name: n.to_string(), target: String::new(), kind: 0 }).collect()));
            config::change(|c| (c.pins, c.start) = (None, None));
            let h = launcher::open(s).unwrap();
            let send = |m: u32, w: usize, l: isize| unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(l))); };
            let gone = || (0..60).any(|_| { crate::monkey::pump(10); if let Some(v) = win::find(h) { v.borrow_mut().frame(); }
                !win::visible(h) });
            for files in if linux { 0..2 } else { 0..1 } {
                send(LAUNCHER, files, 0);
                assert!(win::visible(h), "not open, {linux} {files}");
                for c in "disc".encode_utf16() { send(WM_CHAR, c as usize, 0); }
                send(WM_KEYDOWN, VK_RETURN.0 as usize, 0);
                assert!(gone(), "Enter, {linux} {files}");
                assert_eq!(cfg().recent.first().map(String::as_str), Some("test.Discord Canary"));
            }
            let at = launcher::first_item(h, || send(LAUNCHER, 0, 0));
            send(WM_LBUTTONDOWN, 1, at); send(WM_LBUTTONUP, 0, at);
            assert!(gone(), "click, {linux}");
            let at = launcher::first_item(h, || send(LAUNCHER, 0, 0));
            send(WM_RBUTTONUP, 0, at);
            let m = unsafe { FindWindowW(windows::core::w!("AntiBloat.Menu"), None) }.expect("no menu");
            unsafe { SendMessageW(m, WM_KEYDOWN, Some(WPARAM(VK_DOWN.0 as usize)), Some(LPARAM(0))); SendMessageW(m, WM_KEYDOWN, Some(WPARAM(VK_RETURN.0 as usize)), Some(LPARAM(0))); }
            assert!(gone(), "Open in the menu, {linux}");
            win::close(h);
        }
    }
    /// Renders all parts at 150 %, saved with AB_SHOW
    #[test]
    fn as_usual() {
        crate::monkey::apart("usual");
        for (linux, theme) in [(true, "dark"), (true, "light"), (false, "dark"), (false, "light")] {
            let s = crate::monkey::furnish(linux, theme);
            let list = apps::all();
            config::change(|c| { c.pins = Some(apps::windows_pins(&list)); c.start = c.pins.clone(); });
            let wins: Vec<Window> = list.iter().filter(|a| ["Spotify", "Discord Canary", "Notepad", "Brave"].contains(&a.name.as_str())).enumerate().map(|(n, a)| Window { h: n as isize + 1, title: a.name.clone(), app: a.id.clone(), exe: a.target.clone() }).collect();
            sh(|x| { x.apps = Rc::new(list); x.front = 1; x.windows = wins; x.song.title = "Sweet Dreams".into(); x.song.artist = "Koe Wetzel".into(); x.song.album = "9 Lives".into(); x.song.at = 66.0; x.battery = Some((70, false)); x.volume = Some((0.6, false)); x.returned = 0; x.load = Load { cpu: 0.17, ram: 0.65, gpu: Some(0.3), used: 10 << 30, total: 16 << 30 }; });
            config::set_for_test("dock_hide", "never");
            let s = win::Screen { scale: 1.5, all: RECT { left: 0, top: 0, right: 2880, bottom: 1800 }, work: RECT { left: 0, top: 54, right: 2880, bottom: 1800 }, ..s };
            let hub = win::open(Icons, win::Style { class: "AntiBloat.Icons", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT::default(), owner: None }).unwrap().0;
            sh(|x| x.hub = hub);
            let parts = [(launcher::open(s).unwrap(), LAUNCHER, 0usize), (panel::open(s).unwrap(), PANEL, 0), (dock::open(s).unwrap(), SHOW, 1), (island::open(s).unwrap(), SHOW, 1), (bar::open(s).unwrap(), REDRAW, 0)];
            for (h, m, w) in parts {
                unsafe { std::env::set_var("AB_SHOW", format!("tidy/{}-{theme}-", if linux { "linux" } else { "clean" })); }
                unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(0))); }
                for _ in 0..90 { crate::monkey::pump(8); if let Some(v) = win::find(h) { v.borrow_mut().message(REDRAW, WPARAM(0), LPARAM(0)); v.borrow_mut().frame(); } }
                unsafe { std::env::remove_var("AB_SHOW"); }
                win::close(h);
            }
            win::close(hub);
        }
    }
    #[test]
    #[ignore = "only draws, for the readme"]
    fn for_the_readme() {
        use crate::sys::discord::{Call, Person, Seen};
        crate::monkey::apart("readme");
        let known = ["File Explorer", "Discord", "Spotify", "Brave", "Google Chrome", "Visual Studio Code", "Notepad", "Settings", "Microsoft Store", "Snipping Tool", "Photos", "WhatsApp", "Telegram", "Signal", "Steam", "Terminal", "Paint", "Calculator", "Control Panel", "Task Manager", "Media Player", "Camera", "OBS Studio", "Blender", "Outlook", "Phone Link"];
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            let s = crate::monkey::furnish(linux, theme);
            let list: Vec<apps::App> = apps::all().into_iter().filter(|a| known.contains(&a.name.as_str())).collect();
            let id = |n: &str| list.iter().find(|a| a.name == n).map(|a| a.id.clone());
            let pins: Vec<String> = ["File Explorer", "Spotify", "Visual Studio Code", "Notepad", "Google Chrome", "Discord"].iter().filter_map(|n| id(n)).collect();
            config::change(|c| { c.pins = Some(pins[..3.min(pins.len())].to_vec()); c.start = Some(pins); });
            config::set_for_test("dock_hide", "never");
            let wins: Vec<Window> = list.iter().filter(|a| ["Discord", "Google Chrome", "Spotify"].contains(&a.name.as_str())).enumerate().map(|(n, a)| Window { h: n as isize + 1, title: a.name.clone(), app: a.id.clone(), exe: a.target.clone() }).collect();
            let cover = crate::ui::wall::paint("planet", 300, 300, 5, crate::ui::wall::Inks { light: 0xFFC98A, white: false });
            sh(|x| {
                (x.apps, x.front, x.windows, x.battery, x.volume, x.returned) = (Rc::new(list), 1, wins, None, Some((0.6, false)), 0);
                (x.song.title, x.song.artist, x.song.album, x.song.length, x.song.at, x.song.color) = ("Evening light".into(), "The Examples".into(), "Samples".into(), 204.0, 66.0, Some(0xE0803A));
                x.song.seen = Some(std::time::Instant::now());
                x.cover = Some(Rc::new(Image::new(300, 300, cover.data)));
                x.load = Load { cpu: 0.17, ram: 0.45, gpu: Some(0.08), ..Default::default() };
                let person = |name: &str| Person { name: name.into(), ..Default::default() };
                let one = Call { window: 1, client: "Discord".into(), name: "Lounge".into(), place: "Example server".into(), fresh: true, since: Some(std::time::Instant::now() - std::time::Duration::from_secs(754)), ping: 21, people: vec![Person { me: true, ..person("Alex") }, Person { speaks: true, ..person("Robin") }, Person { mute: true, ..person("Sam") }, Person { live: true, ..person("Kim") }], ..Default::default() };
                let two = Call { window: 2, client: "Discord Canary".into(), name: "Charlie".into(), place: String::new(), since: Some(std::time::Instant::now() - std::time::Duration::from_secs(95)), mute: true, people: vec![Person { me: true, mute: true, ..person("Alex") }, Person { speaks: true, ..person("Charlie") }], ..one.clone() };
                for (n, c) in [("Alex", 0xE0563Fu32), ("Robin", 0x3F7FE0), ("Sam", 0x45B36B), ("Kim", 0xB070D8), ("Charlie", 0xE0A030)] { x.faces.insert(n.into(), Rc::new(Image::new(48, 48, (0..48 * 48).flat_map(|i| { let k = 1.0 - (i / 48) as f32 / 90.0; let v = |s: u32| ((c >> s & 255) as f32 * k) as u8; [v(0), v(8), v(16), 255] }).collect()))); }
                x.calls = Seen { ready: true, clients: vec!["Discord".into(), "Discord Canary".into()], calls: vec![one, two] };
            });
            let s = win::Screen { scale: 1.5, all: RECT { left: 0, top: 0, right: 2880, bottom: 1620 }, work: RECT { left: 0, top: 54, right: 2880, bottom: 1620 }, ..s };
            let hub = win::open(Icons, win::Style { class: "AntiBloat.Icons", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT::default(), owner: None }).unwrap().0;
            sh(|x| x.hub = hub);
            for (h, m, w) in [(launcher::open(s).unwrap(), LAUNCHER, 0usize), (panel::open(s).unwrap(), PANEL, 0), (dock::open(s).unwrap(), SHOW, 1), (bar::open(s).unwrap(), REDRAW, 0)] {
                unsafe { std::env::set_var("AB_SHOW", format!("readme-{}-", if linux { "linux" } else { "clean" })); }
                unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(0))); }
                for _ in 0..90 { crate::monkey::pump(8); if let Some(v) = win::find(h) { v.borrow_mut().message(REDRAW, WPARAM(0), LPARAM(0)); v.borrow_mut().frame(); } }
                unsafe { std::env::remove_var("AB_SHOW"); }
                win::close(h);
            }
            if linux { pages::for_the_readme(s); }
            win::close(hub);
        }
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn menus_and_icons() {
        crate::monkey::apart("menus");
        for (linux, theme) in [(true, "dark"), (false, "light")] {
            let s = crate::monkey::furnish(linux, theme);
            let list = apps::all();
            config::change(|c| { c.pins = Some(apps::windows_pins(&list)); c.start = c.pins.clone(); });
            config::set_for_test("dock_hide", "never");
            sh(|x| x.apps = Rc::new(list.clone()));
            let hub = win::open(Icons, win::Style { class: "AntiBloat.Icons", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: RECT::default(), owner: None }).unwrap().0;
            sh(|x| x.hub = hub);
            bar::settings_menu(POINT { x: 500, y: 300 }, false);
            crate::monkey::menu(&format!("bar-{theme}"));
            let h = launcher::open(s).unwrap();
            let at = launcher::first_item(h, || unsafe { SendMessageW(h, LAUNCHER, Some(WPARAM(0)), Some(LPARAM(0))); });
            unsafe { SendMessageW(h, WM_RBUTTONUP, Some(WPARAM(0)), Some(LPARAM(at))); }
            crate::monkey::menu(&format!("start-{theme}"));
            win::close(h);
            let d = dock::open(s).unwrap();
            unsafe { SendMessageW(d, SHOW, Some(WPARAM(1)), Some(LPARAM(0))); }
            for _ in 0..60 { crate::monkey::pump(8); if let Some(v) = win::find(d) { v.borrow_mut().message(REDRAW, WPARAM(0), LPARAM(0)); v.borrow_mut().frame(); } }
            let r = win::rect_of(d);
            let at = ((r.right - r.left) / 2) as isize | (((r.bottom - r.top) * 6 / 10) as isize) << 16;
            unsafe { SendMessageW(d, WM_RBUTTONUP, Some(WPARAM(0)), Some(LPARAM(at))); }
            crate::monkey::menu(&format!("dock-{theme}"));
            win::close(d);
            let (t, mut out) = (theme_now(), crate::ui::draw::Surface::default());
            out.size(1500, 100 * (list.len() as i32 / 15 + 1));
            let l: Vec<_> = list.iter().map(|a| apps::picture_of(&apps::address(&a.id), 48).map(|p| Image::new(p.w, p.h, p.data))).collect();
            out.draw(1.0, |c| { use crate::ui::draw::*; c.clear(t.back.a(1.0)); for (n, (a, p)) in list.iter().zip(&l).enumerate() { let (x, y) = ((n % 15) as f32 * 100.0, (n / 15) as f32 * 100.0); let r = rect(x + 26.0, y + 12.0, 48.0, 48.0); match p { Some(p) => c.image(p, r, 0.0, 1.0), None => tile(c, r, &a.name) } c.text(&a.name, rect(x + 3.0, y + 66.0, 94.0, 18.0), text(11.0), t.text, Align::Center); } });
            out.save(&format!("menus/icons-{theme}.bmp"));
            win::close(hub);
        }
    }
    fn theme_now() -> crate::ui::Theme { crate::ui::theme() }
    struct Icons;
    impl View for Icons { fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> { if m == ICON { icon_arrived(w); return Some(LRESULT(0)); } None } }
}
