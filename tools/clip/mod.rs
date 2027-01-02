//! hClip: keeps the last seconds of a game in memory and writes them down when a key is pressed, and records. Its own process, and only there while a game, its window or a recording needs it.
mod beside;
mod engine;
pub mod icon;
pub mod key;
mod mux;
pub mod notice;
mod obs;
mod sound;
mod store;
mod window;

use crate::{config::{self, Clip, cfg}, debloat::facts, files::{list, ops}, shell::{boost, timers}, sys::{self, apps, reg::{self, Raw, Root}, windows as open}, ui::win::{self, DONE, View}, waiting};
use beside::Beside;
use engine::{Engine, Shape, now};
use key::Key;
use mux::Tracks;
use std::{cell::RefCell, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, thread::JoinHandle, time::{Duration, Instant}};
use store::SECOND;
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::*, Ole::OleInitialize, Power::*, RemoteDesktop::*, SystemServices::GUID_CONSOLE_DISPLAY_STATE}, UI::{Accessibility::*, WindowsAndMessaging::*}},
    core::{HSTRING, w},
};

const CLASS: &str = "Hyper.ClipHub";
/// w: one of the words below
pub const DO: u32 = win::APP + 140;
const SAVED: u32 = win::APP + 141; // w: Box<Told>
const FOUND: u32 = win::APP + 147; // w: Box<Beside>
const LOOK: usize = 1;
/// Something about it has changed, for the window
const NEWS: u32 = win::APP + 142;
pub const RECORDS: usize = 2;
pub const SAVE: usize = 3;
const WORDS: [&str; 9] = ["quiet", "open", "film", "save", "end", "settings", "off", "stop", /* in place of one that ends */ "again"];
/// Numbers of the keys, each takes four
const SAVES: i32 = 10;
const FILMS: i32 = 20;

/// "30 s", "2 min"
pub fn long(seconds: u32) -> String { timers::long(seconds as u64) }
fn hub() -> Option<HWND> { unsafe { FindWindowW(&HSTRING::from(CLASS), None) }.ok().filter(|h| !h.is_invalid()) }
/// A game is in front: from the shell, so that nothing of this runs before
pub fn wake() { if hub().is_none() { sys::ourselves("--clip quiet"); } }
/// The shell and the installer tell it what to do. Starts it if that makes sense.
pub fn tell(what: &str) { if let Some(h) = hub() { win::post(h, DO, word(what), 0); } else if what != "end" { sys::ourselves(&format!("--clip {what}")); } }
fn word(s: &str) -> usize { WORDS.iter().position(|w| *w == s).unwrap_or(1) }
/// Before a new version takes its place. A recording is finished first. With this it is started again: it also works without a window.
pub fn renew() -> Option<&'static str> { end(CLASS, "Hyper.Clip") }
/// The same with the names it has, see `was.rs`
pub fn end(hub: &str, seen: &str) -> Option<&'static str> {
    let find = |c: &str| unsafe { FindWindowW(&HSTRING::from(c), None) }.ok().filter(|h| !h.is_invalid());
    let h = find(hub)?;
    let open = find(seen).is_some();
    win::post(h, DO, word("end"), 0);
    for _ in 0..80 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } std::thread::sleep(Duration::from_millis(100)); }
    Some(if open { "--clip" } else { "--clip quiet" })
}

pub fn run(what: &str) {
    unsafe { let _ = OleInitialize(None); }
    let n = word(what);
    if n == word("again") {
        for _ in 0..100 { if hub().is_none() { break; } std::thread::sleep(Duration::from_millis(100)); }
        return run("quiet");
    }
    if !crate::first("Hyper.hClip") {
        // Another one is there, or about to end
        for _ in 0..30 {
            if let Some(h) = hub() { if n == 1 && let Ok(w) = unsafe { FindWindowW(w!("Hyper.Clip"), None) } { unsafe { if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_RESTORE); } } return win::call_over(w); } return win::post(h, DO, n, 0); }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let style = win::Style { class: CLASS, title: "hClip", style: WS_POPUP, ex: WS_EX_TOOLWINDOW, rect: RECT::default(), owner: None };
    let Ok((h, v)) = win::open(Hub::default(), style).inspect_err(|e| crate::log(&format!("clip: {e}"))) else { return };
    { let mut v = v.borrow_mut(); v.me = h; v.again = icon::again(); }
    // At once when another window comes to the front, or a moment of it would be in the clip
    let hook = unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT) };
    if !crate::DRY { unsafe { let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION); let _ = RegisterPowerSettingNotification(h.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE); } }
    // Whoever opens the window sees it first, and the card is looked for after that
    if n == 0 { v.borrow_mut().look(); } else { win::post(h, DO, n, 0); }
    win::run(|_| false);
    unsafe { let _ = UnhookWinEvent(hook); }
    v.borrow_mut().end();
    drop(v);
    win::close(h);
    crate::shell::forget_all();
    win::forget();
}
extern "system" fn front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { if let Some(h) = hub() { win::post(h, WM_TIMER, LOOK, 0); } }

/// Whether the replay is there again after the next sign-in
const RUN: (&str, &str) = (r"Software\Microsoft\Windows\CurrentVersion\Run", "Hyper hClip");
fn starts() -> bool { !crate::DRY && reg::string(Root::User, RUN.0, RUN.1).is_some() }
fn start(on: bool) {
    if crate::DRY { return; }
    let me = std::env::current_exe().map(|p| format!("\"{}\" --clip quiet", p.display())).unwrap_or_default();
    let r = if on { reg::write(Root::User, RUN.0, RUN.1, &Raw::text(&me)).map(|_| ()) } else { reg::remove(Root::User, RUN.0, RUN.1) };
    if let Err(e) = r { crate::log(&format!("clip: autostart: {e}")); }
}

/// What the window shows
#[derive(Default, Clone, PartialEq)]
pub struct Now { pub runs: bool, /** Somebody looks at something else, so the picture stands still */ pub still: bool, pub game: String, pub film: Option<Instant>, /** Seconds that are there */ pub kept: u32, pub wrong: String, /** Who else records */ pub beside: Beside, /** Somebody else has the key */ pub taken: [bool; 2] }
thread_local!(static NOW: RefCell<Now> = RefCell::default());
pub fn state() -> Now { NOW.with_borrow(|n| n.clone()) }

struct Game { h: HWND, id: u32, name: String }
struct Film { n: u32, on: Arc<AtomicBool>, since: Instant, thread: Option<JoinHandle<()>> }
/// How the engine was started. Another value: it starts again.
#[derive(Clone, PartialEq)]
struct How { screen: isize, /** Size, pictures a second and quality as they were chosen */ asked: [u32; 3], shape: Shape, seconds: u32, sound: [Option<String>; 2] }
/// What became of a clip or a recording
struct Told { /** Number of the recording, `None`: a clip */ film: Option<u32>, to: PathBuf, /** Written, but Windows blocked the folder */ waits: bool, /** The chosen folder is not there, so it is in the usual one */ away: bool, game: String, got: Result<i64, String> }

#[derive(Default)]
struct Hub { me: HWND, /** Since when a fresh one is due */ anew: Option<Instant>, /** The clock over the screen while a recording runs */ clock: Option<HWND>, /** What was said to be recorded the last time: the window of the game, 0 for the whole screen */ greeted: Option<isize>, /** What the picture near the clock says, empty: there is none */ sign: String, /** The bar of Windows is there again */ again: u32, /** How often it looks */ pace: u32, /** Nobody is signed in in front of the screen */ locked: bool, /** The screen is switched off */ dark: bool, /** How often it has stopped by itself, one after the other */ stops: u32, beside: Beside, /** When the key was pressed the last time */ pressed: Option<Instant>, engine: Option<(Engine, How)>, game: Option<Game>, film: Option<Film>, /** What was in front the last time, and whether it filled the screen */ seen: (isize, bool), /** Clips that are being written */ saving: usize, /** Since when nothing needs it */ idle: Option<Instant>, /** Since when the game is not in front */ away: Option<Instant>, /** Recordings so far */ count: u32, /** Do not try again at once */ failed: Option<(Instant, String)>, keys: [Option<Key>; 2], taken: [bool; 2] }

/// Videos, hClip
fn usual() -> PathBuf { if crate::DRY { return std::env::temp_dir().join(format!("hyper-clips-{}", std::process::id())); } list::known(&windows::Win32::UI::Shell::FOLDERID_Videos).unwrap_or_else(std::env::temp_dir).join("hClip") }
pub fn folder(c: &Clip) -> PathBuf { if c.folder.is_empty() { usual() } else { PathBuf::from(&c.folder) } }
/// "VALORANT 2026-12-30 02.28.42.mp4"
fn named(d: &Path, game: &str, film: bool) -> PathBuf {
    let game: String = game.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(60).collect();
    let game = game.trim().trim_end_matches('.');
    ops::free(&d.join(format!("{} {}{}.mp4", if game.is_empty() { "Screen" } else { game }, if film { "recording " } else { "" }, crate::stamp().replace(':', "."))))
}
/// Seconds until it is tried again after it has stopped by itself: 5, 15, 45, then every ten minutes at the latest
fn pause(stops: u32) -> u64 { (5 * 3u64.pow(stops.saturating_sub(1).min(5))).min(600) }
/// Whether something can be put there. A folder that Windows blocks is there: what belongs into it waits.
fn there(d: &Path) -> bool { std::fs::create_dir_all(d).is_ok() || ops::guarded(d) }
/// Writes it to its place, or lets it wait. Its length, the place, and whether it waits.
fn written(to: PathBuf, write: impl FnOnce(&Path) -> Result<i64, String>) -> (Result<i64, String>, PathBuf, bool) {
    let mut long = 0;
    match waiting::put(&to, |to| write(to).map(|n| long = n)) { Ok(Some(to)) => (Ok(long), to, false), Ok(None) => (Ok(long), to, true), Err(e) => (Err(e), to, false) }
}
/// A sixteenth of the memory, at most 1 GB. Half a minute in full HD takes 75 to 170 MB.
fn most() -> usize { ((facts::memory() / 16) as usize).clamp(192 << 20, 1 << 30) }
/// Without an encoder on the card the processor does it, and that has to stay small
fn shape(c: &Clip, screen: (u32, u32), card: bool) -> Shape { let s = |tall, fps| Shape::of(screen, tall, fps, c.quality); if card { s(c.tall, c.fps.clamp(10, 144)) } else { s(if c.tall == 0 { 720 } else { c.tall.min(720) }, 30) } }
pub fn has_card(m: HMONITOR) -> bool { static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *HAS.get_or_init(|| engine::has_card(m)) }

impl Hub {
    fn window(&self) -> Option<HWND> { unsafe { FindWindowW(w!("Hyper.Clip"), None) }.ok().filter(|h| !h.is_invalid()) }
    /// Whether the game is in front, and whether somebody plays
    fn judge(&mut self, c: &Clip, front: HWND) -> (bool, bool) {
        let new = (front.0 as isize, win::fills(front, &win::screen_of(front)));
        if !front.is_invalid() && self.game.as_ref().is_none_or(|g| g.h != front) && std::mem::replace(&mut self.seen, new) != new && let Some(p) = boost::game(front, new.1) { self.game = Some(Game { h: front, id: open::process_of(front), name: apps::name_of(&p) }); }
        self.game = self.game.take().filter(|g| unsafe { IsWindow(Some(g.h)) }.as_bool());
        let there = self.game.as_ref().is_some_and(|g| front == g.h || front.is_invalid() || open::process_of(front) == g.id);
        self.away = if there || self.game.is_none() { None } else { Some(self.away.unwrap_or_else(Instant::now)) };
        // Somebody who does something else for minutes needs no last seconds of the game
        (there, self.game.is_some() && self.away.is_none_or(|t| t.elapsed().as_secs() < c.seconds as u64 + 60))
    }
    /// Looks what is in front, and starts, stops or holds the picture
    fn look(&mut self) {
        let c = cfg().clip.clone();
        let front = unsafe { GetForegroundWindow() };
        let (there, plays) = self.judge(&c, front);
        if self.anew() { return; }
        let wants = self.film.is_some() || c.replay && !self.locked && !self.dark && (c.always || plays);
        self.run(&c, wants, front);
        if let Some((e, how)) = &self.engine {
            let beside = !front.is_invalid() && self.game.is_some() && unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) }.0 as isize != how.screen;
            let any = self.film.is_some() || c.always;
            // A screen that is off or locked gives no pictures, and none are missed
            e.show((any || there || beside) && !self.locked && !self.dark, if any || front.is_invalid() { 0 } else { front.0 as isize });
        }
        self.keys(&c);
        self.news();
        self.icon(&c);
        // It also stays while the screen cannot be taken yet, and "At any time" through a night with the screen off
        let needed = self.engine.is_some() || wants || c.replay && c.always || self.saving > 0 || self.window().is_some() || c.replay && !crate::DRY && win::hub().is_invalid();
        self.idle = if needed { None } else { Some(self.idle.unwrap_or_else(Instant::now)) };
        // Without a picture to keep only a window in front matters, and Windows tells about that. A game may fill the screen a little later.
        let pace = if self.engine.is_some() || self.idle.is_some() { 1000 } else { 4000 };
        if self.pace != pace { self.pace = pace; win::timer(self.me, LOOK, pace); }
        if self.idle.is_some_and(|t| t.elapsed().as_secs() >= 4) && !crate::DRY { unsafe { PostQuitMessage(0) }; }
    }
    /// Windows' drawing process is a new one: this program makes room for a fresh one, see `engine::RENEWS`. It gets some seconds to settle. `true`: it ends
    fn anew(&mut self) -> bool {
        let free = !crate::DRY && self.film.is_none() && self.saving == 0 && self.window().is_none();
        engine::RENEWS.store(free, std::sync::atomic::Ordering::SeqCst);
        if engine::NEW.swap(false, std::sync::atomic::Ordering::SeqCst) && self.anew.is_none() { self.anew = Some(Instant::now()); }
        if !free || self.anew.is_none_or(|t| t.elapsed().as_secs() < 5) { return false; }
        crate::log("clip: Windows' drawing process is a new one, so hClip begins anew");
        sys::ourselves("--clip again");
        unsafe { PostQuitMessage(0); }
        true
    }
    fn run(&mut self, c: &Clip, on: bool, front: HWND) {
        if let Some(e) = self.engine.as_ref().and_then(|e| e.0.failed()) {
            crate::log(&format!("clip: stopped: {e}"));
            self.stop_film();
            self.engine = None;
            // Said once, however often it is tried again
            if self.stops == 0 && self.anew.is_none() { self.say(notice::Notice::bad("hClip has stopped recording", &e)); }
            self.stops += 1;
            self.failed = Some((Instant::now(), e));
        }
        if !on { self.engine = None; return; }
        if crate::DRY || self.engine.is_some() && self.film.is_some() || self.failed.as_ref().is_some_and(|f| f.0.elapsed().as_secs() < pause(self.stops)) { return; }
        // Runs well for a while: the next time counts as the first
        if self.engine.as_ref().is_some_and(|e| e.0.tap.store.lock().is_ok_and(|s| s.long() > 20 * SECOND)) { self.stops = 0; }
        let m = unsafe { match &self.game { Some(g) => MonitorFromWindow(g.h, MONITOR_DEFAULTTONEAREST), None => self.engine.as_ref().map(|e| HMONITOR(e.1.screen as _)).filter(|m| GetMonitorInfoW(*m, &mut MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }).as_bool()).unwrap_or_else(|| if front.is_invalid() { MonitorFromPoint(win::pointer(), MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY) }) } };
        let old = self.engine.as_ref().map(|e| e.1.clone());
        // The size of the film stays when the game changes the resolution
        let asked = [c.tall, c.fps, c.quality];
        let was = old.as_ref().filter(|o| o.screen == m.0 as isize && self.game.is_some() && o.asked == asked).map(|o| o.shape);
        let Some(shape) = was.or_else(|| engine::size_of_screen(m).map(|s| shape(c, s, has_card(m)))) else { return self.failed = Some((Instant::now(), "Windows does not let anybody take this screen".into())) };
        let how = How { screen: m.0 as isize, asked, shape, seconds: if c.replay { c.seconds.clamp(5, 600) } else { 0 }, sound: [c.sound.then(|| c.speaker.clone()), (c.mic > 0).then(|| c.mic_id.clone())] };
        if old.as_ref() == Some(&how) { return; }
        self.engine = None;
        self.engine = Some((Engine::new(m, how.shape, how.seconds, most(), how.sound.clone()), how));
        self.failed = None;
        self.ask(c);
    }
    /// Looks who else records, beside everything else
    fn ask(&self, c: &Clip) {
        let (me, c) = (self.me.0 as isize, c.clone());
        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(2)); win::post(HWND(me as _), FOUND, Box::into_raw(Box::new(beside::look(&c))) as usize, 0); });
    }
    /// The picture near the clock is there as long as something is recorded
    fn icon(&mut self, c: &Clip) {
        let what = self.game.as_ref().map_or("the whole screen", |g| &g.name);
        let s = if self.engine.is_none() { String::new() } else if self.film.is_some() { format!("hClip records {what}") } else { format!("hClip keeps the last {} of {what}", long(c.seconds)) };
        self.greet(c);
        // As long as a film is written, everybody sees it
        match (&self.film, self.clock.filter(|h| unsafe { IsWindow(Some(*h)) }.as_bool())) {
            (Some(f), None) => if let Some((_, how)) = &self.engine { self.clock = notice::clock(win::screen_of_monitor(HMONITOR(how.screen as _)), f.since, self.me, (DO, word("stop"))); },
            (None, Some(h)) => { win::close(h); self.clock = None; }
            _ => {}
        }
        if s == self.sign { return; }
        if s.is_empty() { icon::gone(self.me); } else { icon::show(self.me, "own:clip", true, &s); }
        self.sign = s;
    }
    /// Says once for each game, and once for the whole screen, that the last seconds are kept from now on
    fn greet(&mut self, c: &Clip) {
        if self.engine.is_none() || self.film.is_some() || !c.replay { return; }
        let what = self.game.as_ref().map_or(0, |g| g.h.0 as isize);
        if self.greeted == Some(what) { return; }
        self.greeted = Some(what);
        let voice = if c.mic > 0 { ", with your microphone" } else { "" };
        self.say(notice::Notice { sign: crate::ui::kit::DOT, title: if what == 0 { "The whole screen is recorded" } else { "The game is recorded" }.into(), text: format!("Only the last {} are kept{voice}{}", long(c.seconds), if c.key_save.is_empty() { String::new() } else { format!(". {} saves them", c.key_save) }), good: true, open: Some("--clip settings".into()) });
    }
    fn menu(&self) {
        let c = &cfg().clip;
        let key = |k: &str| if k.is_empty() { String::new() } else { format!(" ({k})") };
        let one = |s: String, what: &str| (s, DO, word(what));
        let mut l = vec![one("Open hClip".into(), "open"), one(String::new(), "")];
        if c.replay { l.push(one(format!("Save the last {}{}", long(c.seconds), key(&c.key_save)), "save")); }
        l.push(if self.film.is_some() { one(format!("Stop recording{}", key(&c.key_film)), "stop") } else { one(format!("Record{}", key(&c.key_film)), "film") });
        if c.replay { l.extend([one(String::new(), ""), one("Turn the replay off".into(), "off")]); }
        icon::menu(self.me, l);
    }
    /// Only while they do something, so that they are free for other programs otherwise
    fn keys(&mut self, c: &Clip) {
        let waits = window::waits();
        let want = [Key::parse(&c.key_save).filter(|_| !waits && c.replay && (self.engine.is_some() || self.window().is_some())), Key::parse(&c.key_film).filter(|_| !waits && c.asked)];
        for (n, (id, k)) in [SAVES, FILMS].into_iter().zip(want).enumerate() {
            if self.keys[n] == k && !self.taken[n] { continue; }
            match k { Some(k) => self.taken[n] = !k.claim(self.me, id), None => { Key::release(self.me, id); self.taken[n] = false; } }
            self.keys[n] = k;
        }
        // The shell holds this one, and tells us
        if self.taken[1] && self.keys[1].is_some() { let mut has = 0; unsafe { SendMessageTimeoutW(win::hub(), crate::shell::RECORDS, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut has)); } if has == 1 { self.taken[1] = false; } }
    }
    fn news(&self) {
        let kept = self.engine.as_ref().and_then(|e| e.0.tap.store.lock().ok().map(|s| (s.long() / SECOND) as u32)).unwrap_or_default();
        let new = Now { runs: self.engine.is_some(), still: self.engine.as_ref().is_some_and(|e| e.0.still()), game: self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default(), film: self.film.as_ref().map(|f| f.since), kept: kept.min(cfg().clip.seconds), wrong: self.failed.as_ref().map(|f| f.1.clone()).unwrap_or_default(), beside: self.beside.clone(), taken: self.taken };
        let same = NOW.with_borrow_mut(|n| std::mem::replace(n, new.clone())) == new;
        if !same && let Some(h) = self.window() { win::post(h, NEWS, 0, 0); }
    }
    fn tracks(c: &Clip) -> Tracks { Tracks { pc: c.sound, mic: c.mic } }
    fn say(&self, n: notice::Notice) { notice::show(n, self.engine.as_ref().map_or_else(|| win::screen_at(win::pointer()), |e| win::screen_of_monitor(HMONITOR(e.1.screen as _)))); }
    /// The folder may be on a drive that is not there today. `true`: then it is in the usual one.
    fn place(&self, c: &Clip, film: bool) -> (PathBuf, bool) { let away = !there(&folder(c)); (named(&if away { usual() } else { folder(c) }, self.game.as_ref().map_or("", |g| &g.name), film), away) }
    fn save(&mut self) {
        let end = now();
        let c = cfg().clip.clone();
        let Some((e, how)) = &self.engine else {
            return self.say(if !c.replay { notice::Notice::bad("Replay is off", "Turn it on in hClip") } else if let Some(f) = &self.failed { notice::Notice::bad("Nothing to save", &f.1) } else { notice::Notice::bad("No game is open", "Record works at any time") });
        };
        // Pressed twice by mistake: it would be the same clip again, under the same name
        if self.saving > 2 || self.pressed.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) { return; }
        self.pressed = Some(Instant::now());
        let (tap, (to, away), long, tracks, me, game) = (e.tap.clone(), self.place(&c, false), how.seconds.max(5) as i64 * SECOND, Self::tracks(&c), self.me.0 as isize, self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default());
        self.saving += 1;
        writes(std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (got, to, waits) = written(to, |to| mux::clip(&tap, tracks, long, end, to));
            win::post(HWND(me as _), SAVED, Box::into_raw(Box::new(Told { film: None, to, waits, away, game, got })) as usize, 0);
        }));
    }
    fn film(&mut self) {
        if self.film.is_some() { self.stop_film(); return self.news(); }
        let c = cfg().clip.clone();
        self.failed = None;
        self.run(&c, true, unsafe { GetForegroundWindow() });
        let Some((e, _)) = &self.engine else { let why = self.failed.as_ref().map_or("", |f| &f.1); return self.say(notice::Notice::bad("Cannot record", why)) };
        e.show(true, 0);
        // A slow disk may fall behind for a while
        if let Ok(mut s) = e.tap.store.lock() { s.keep = s.keep.max(20 * SECOND); }
        let (tap, (to, away), tracks, me, game, on) = (e.tap.clone(), self.place(&c, true), Self::tracks(&c), self.me.0 as isize, self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default(), Arc::new(AtomicBool::new(true)));
        let (o, n) = (on.clone(), self.count);
        self.count += 1;
        let thread = std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (got, to, waits) = written(to, |to| mux::record(&tap, tracks, to, &o));
            win::post(HWND(me as _), SAVED, Box::into_raw(Box::new(Told { film: Some(n), to, waits, away, game, got })) as usize, 0);
        });
        self.film = Some(Film { n, on, since: Instant::now(), thread: Some(thread) });
        self.say(notice::Notice { sign: "\u{E7C8}", title: "Recording".into(), text: if c.key_film.is_empty() { "Stop it in hClip".into() } else { format!("{} stops it", c.key_film) }, good: true, open: None });
        self.news();
    }
    /// The film is written to its end in the background
    fn stop_film(&mut self) {
        let Some(f) = self.film.take() else { return };
        f.on.store(false, SeqCst);
        self.saving += 1;
        if let Some(t) = f.thread { writes(t); }
    }
    fn told(&mut self, t: Told) {
        // It ended by itself, for example because the disk is full. Another one may run by now.
        if t.film.is_some() && self.film.as_ref().map(|f| f.n) == t.film { self.film = None; } else { self.saving = self.saving.saturating_sub(1); }
        let there = t.to.is_file();
        match &t.got {
            Ok(_) if t.waits => self.say(waiting::kept()),
            Ok(n) => self.say(notice::Notice { sign: "\u{E73E}", title: if t.film.is_some() { "Recording saved" } else { "Clip saved" }.into(), text: [t.game.clone(), long((((*n + SECOND / 2) / SECOND) as u32).max(1)), if t.away { "in Videos, because your folder is not there".into() } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), good: true, open: notice::view(&t.to) }),
            Err(e) => { crate::log(&format!("clip: not saved: {e}")); self.say(notice::Notice { sign: "\u{E7BA}", title: if there { "The recording ended early" } else { "Not saved" }.into(), text: e.clone(), good: false, open: notice::view(&t.to).filter(|_| there) }); }
        }
        // Back to what the replay needs
        if t.film.is_some() && self.film.is_none() && let Some((e, how)) = &self.engine && let Ok(mut s) = e.tap.store.lock() { s.keep = (how.seconds as i64 * SECOND).max(store::LEAST); }
        if let Some(h) = self.window() { win::post(h, NEWS, 1, 0); }
        self.look();
    }
    fn act(&mut self, n: usize) {
        match WORDS.get(n).copied().unwrap_or("") {
            "open" | "settings" => { window::open(self.me, n == word("settings")); self.ask(&cfg().clip); }
            // While a key is chosen, the shell still holds the old one
            "film" if window::waits() => {}
            "film" => self.film(), "save" => self.save(),
            // Not the same as "film": a press that comes a moment too late must not begin another one
            "stop" => self.stop_film(),
            "off" => { config::change(|c| c.clip.replay = false); start(false); if let Some(h) = self.window() { win::post(h, crate::shell::RELOAD, 0, 0); } }
            "end" => {
                if let Some(h) = self.window() { win::post(h, WM_CLOSE, 0, 0); }
                unsafe { PostQuitMessage(0) };
            }
            _ => {}
        }
        self.look();
    }
    /// Everything that is being written is finished first
    fn end(&mut self) {
        self.stop_film();
        let t = Instant::now();
        for w in WRITES.take() { while !w.is_finished() && t.elapsed() < Duration::from_secs(6) { std::thread::sleep(Duration::from_millis(20)); } }
        self.engine = None;
        icon::gone(self.me);
        if let Some(h) = self.clock.take() { win::close(h); }
        for id in [SAVES, FILMS] { Key::release(self.me, id); }
        // The shell may want the one for recordings
        if !crate::DRY { win::post(win::hub(), WM_TIMER, crate::shell::KEYS, 0); }
    }
}
thread_local!(static WRITES: RefCell<Vec<JoinHandle<()>>> = const { RefCell::new(vec![]) });
/// `Hub::end` waits for it
fn writes(t: JoinHandle<()>) { WRITES.with_borrow_mut(|w| { w.retain(|t| !t.is_finished()); w.push(t); }); }

impl View for Hub {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_TIMER if w.0 == LOOK => self.look(),
            WM_HOTKEY => { let n = w.0 as i32; if (SAVES..SAVES + 4).contains(&n) { self.save(); } else if (FILMS..FILMS + 4).contains(&n) { self.film(); self.look(); } }
            DO => self.act(w.0),
            SAVED => { let t = *unsafe { Box::from_raw(w.0 as *mut Told) }; self.told(t); }
            crate::shell::RELOAD => { config::reload(); (self.failed, self.stops) = (None, 0); self.look(); }
            // Windows' drawing process is a new one
            WM_DWMCOMPOSITIONCHANGED => if let Some((e, _)) = &self.engine { e.renew(); },
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE && l.0 != 0 => { let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) }; if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE { self.dark = s.Data[0] == 0; self.look(); } return None; }
            // The clock goes to the new corner
            WM_DISPLAYCHANGE => { if let Some(h) = self.clock.take() { win::close(h); } self.look(); }
            // What is said in the room while nobody sits here is nobody's business. A recording goes on, because somebody has started it.
            WM_WTSSESSION_CHANGE => { match w.0 as u32 { WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT => self.locked = true, WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT => self.locked = false, _ => return None } self.look(); }
            FOUND => {
                let b = *unsafe { Box::from_raw(w.0 as *mut Beside) };
                // Once, and only if it surely does the same
                if b.keeps.is_some() && b.keeps != self.beside.keeps && cfg().clip.replay { self.say(notice::Notice::bad("Two programs keep a replay", &b.says())); }
                self.beside = b;
                self.news();
            }
            icon::PRESSED => match l.0 as u32 { WM_LBUTTONUP => self.act(word("open")), WM_RBUTTONUP | WM_CONTEXTMENU => self.menu(), _ => {} },
            _ if m == self.again && m != 0 => { self.sign.clear(); self.look(); }
            // Windows is about to end everything
            WM_ENDSESSION => if w.0 != 0 { self.end(); },
            _ => return None,
        }
        DONE
    }
}
/// The shell keeps the key for recordings, because this process is not always there. Nobody loses a key before hClip was opened once.
pub fn film_key() -> Option<Key> { let c = cfg(); Key::parse(&c.clip.key_film).filter(|_| c.clip.asked) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_that_windows_takes() {
        let d = std::env::temp_dir().join("hyper-clip-names");
        let n = |game: &str, film| named(&d, game, film).file_name().unwrap().to_string_lossy().to_string();
        assert!(n("VALORANT", false).starts_with("VALORANT 2") && n("VALORANT", false).ends_with(".mp4") && !n("a", false).contains(':'));
        assert!(n("", true).starts_with("Screen recording 2") && n(" A/B: C? ", false).starts_with("AB C 2") && n("..", false).starts_with("Screen 2") && n(&"x".repeat(300), false).len() < 100);
        let c = Clip::default();
        assert_eq!(shape(&c, (1920, 1080), true), Shape { w: 1920, h: 1080, fps: 60, quality: 0 });
        assert_eq!(shape(&c, (1920, 1080), false), Shape { w: 1280, h: 720, fps: 30, quality: 0 });
        assert!((192 << 20..=1 << 30).contains(&most()));
        assert_eq!([0, 1, 2, 3, 6, 40].map(pause), [5, 5, 15, 45, 600, 600]);
        assert_eq!((long(30), long(120), long(90)), ("30 s".into(), "2 min".into(), "1 min 30 s".into()));
    }
    /// A folder on a stick that is not plugged in: the film goes to the usual place, and that is said. One that Windows blocks is there, so the film waits for it.
    #[test]
    fn finds_a_place() {
        let (h, d) = (Hub::default(), std::env::temp_dir().join(format!("hyper-clip-place-{}", std::process::id())));
        let of = |p: &Path| h.place(&Clip { folder: p.display().to_string(), ..Clip::default() }, false);
        let (p, away) = of(&d.join("new"));
        assert!(!away && p.starts_with(d.join("new")) && d.join("new").is_dir());
        // A file where the folder should be cannot be written into either, like a drive that is gone
        std::fs::write(d.join("file"), "").unwrap();
        let (p, away) = of(&d.join("file").join("clips"));
        assert!(away && p.starts_with(usual()), "{p:?}");
        ops::GUARDED.set(Some(d.clone()));
        let (p, away) = of(&d.join("file").join("clips"));
        ops::GUARDED.set(None);
        assert!(!away && p.starts_with(&d));
        let _ = std::fs::remove_dir_all(usual());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The words near the clock and its menu say what is recorded, and both end it
    #[test]
    fn there_is_a_way_to_end_it() {
        crate::monkey::apart("clipmenu");
        crate::monkey::furnish(true, "dark");
        let clip = |c: Clip| { let mut n = (*cfg()).clone(); n.clip = c; config::wear(n); };
        clip(Clip { replay: true, always: true, ..Clip::default() });
        let mut h = Hub::default();
        h.menu();
        assert_eq!(crate::shell::menu::lines(), ["Open hClip", "", "Save the last 30 s (F8)", "Record (Alt + F9)", "", "Turn the replay off"]);
        win::close(crate::shell::menu::window());
        h.act(word("off"));
        assert!(!cfg().clip.replay);
        h.menu();
        assert_eq!(crate::shell::menu::lines(), ["Open hClip", "", "Record (Alt + F9)"]);
        win::close(crate::shell::menu::window());
        assert!(WORDS.iter().enumerate().all(|(n, w)| word(w) == n) && word("record") == word("open"));
    }
    /// The window of a test is the game here
    #[test]
    fn follows_a_game() {
        crate::monkey::apart("clipgame");
        crate::monkey::furnish(true, "dark");
        struct Play;
        impl View for Play { fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None } }
        let window = || win::open(Play, win::Style { class: "Hyper.TestPlay", title: "", style: WS_POPUP | WS_VISIBLE, ex: WINDOW_EX_STYLE(0), rect: win::screens()[0].all, owner: None }).unwrap().0;
        let (mut h, c, other) = (Hub::default(), Clip::default(), HWND(1 as _));
        let a = window();
        assert_eq!(h.judge(&c, a), (false, false), "not a game");
        config::set_for_test("boost_apps", &std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy());
        let mut h2 = Hub::default();
        assert_eq!((h2.judge(&c, other), h2.judge(&c, a)), ((false, false), (true, true)));
        assert!(h2.game.as_ref().is_some_and(|g| !g.name.is_empty()) && h2.away.is_none());
        assert_eq!((h2.judge(&c, HWND::default()), h2.judge(&c, other)), ((true, true), (false, true)), "somebody looks at something else");
        assert!(h2.away.is_some());
        h2.away = Instant::now().checked_sub(Duration::from_secs(95));
        assert_eq!(h2.judge(&c, other), (false, false), "and does so for minutes");
        assert_eq!(h2.judge(&c, a), (true, true));
        let b = window();
        win::close(a);
        assert_eq!((h2.judge(&c, other), h2.game.is_none(), h2.judge(&c, b)), ((false, false), true, (true, true)), "ended, and another one");
        win::close(b);
    }
}
