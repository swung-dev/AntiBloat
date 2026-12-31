//! hClip: keeps the last seconds of a game in memory and writes them down when a key is pressed, and records. Its own process, and only there while a game, its window or a recording needs it.
mod engine;
pub mod key;
mod mux;
pub mod notice;
mod obs;
mod sound;
mod store;
mod window;

use crate::{config::{self, Clip, cfg}, debloat::facts, files::{list, ops}, shell::{boost, timers}, sys::{self, apps, windows as open}, ui::win::{self, DONE, View}, waiting};
use engine::{Engine, Shape, now};
use key::Key;
use mux::Tracks;
use std::{cell::RefCell, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, thread::JoinHandle, time::{Duration, Instant}};
use store::SECOND;
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::*, Ole::OleInitialize}, UI::{Accessibility::*, WindowsAndMessaging::*}},
    core::{HSTRING, w},
};

const CLASS: &str = "Hyper.ClipHub";
/// w: one of the words below
pub const DO: u32 = win::APP + 140;
const SAVED: u32 = win::APP + 141; // w: Box<Told>
const LOOK: usize = 1;
/// Something about it has changed, for the window
const NEWS: u32 = win::APP + 142;
pub const RECORDS: usize = 2;
pub const SAVE: usize = 3;
const WORDS: [&str; 6] = ["quiet", "open", "film", "save", "end", "settings"];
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
/// Before a new version takes its place. A recording is finished first. `true`: its window was open.
pub fn renew() -> bool { end(CLASS, "Hyper.Clip") }
/// The same with the names it has, see `was.rs`
pub fn end(hub: &str, seen: &str) -> bool {
    let find = |c: &str| unsafe { FindWindowW(&HSTRING::from(c), None) }.ok().filter(|h| !h.is_invalid());
    let Some(h) = find(hub) else { return false };
    let open = find(seen).is_some();
    win::post(h, DO, word("end"), 0);
    for _ in 0..80 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } std::thread::sleep(Duration::from_millis(100)); }
    open
}

pub fn run(what: &str) {
    unsafe { let _ = OleInitialize(None); }
    let n = word(what);
    if !crate::first("Hyper.hClip") {
        // Another one is there, or about to end
        for _ in 0..30 {
            if let Some(h) = hub() { if n == 1 && let Ok(w) = unsafe { FindWindowW(w!("Hyper.Clip"), None) } { unsafe { if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_RESTORE); } } return win::call_over(w); } return win::post(h, DO, n, 0); }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let style = win::Style { class: CLASS, title: "hClip", style: WS_POPUP, ex: WS_EX_TOOLWINDOW, rect: RECT::default(), owner: None };
    let Ok((h, v)) = win::open(Hub::default(), style).inspect_err(|e| crate::log(&format!("clip: {e}"))) else { return };
    v.borrow_mut().me = h;
    // At once when another window comes to the front, or a moment of it would be in the clip
    let hook = unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT) };
    v.borrow_mut().look();
    win::timer(h, LOOK, 1000);
    if n != 0 { win::post(h, DO, n, 0); }
    win::run(|_| false);
    unsafe { let _ = UnhookWinEvent(hook); }
    v.borrow_mut().end();
    drop(v);
    win::close(h);
    crate::shell::forget_all();
    win::forget();
}
extern "system" fn front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { if let Some(h) = hub() { win::post(h, WM_TIMER, LOOK, 0); } }

/// What the window shows
#[derive(Default, Clone, PartialEq)]
pub struct Now { pub runs: bool, /** Somebody looks at something else, so the picture stands still */ pub still: bool, pub game: String, pub film: Option<Instant>, /** Seconds that are there */ pub kept: u32, pub bytes: usize, pub wrong: String, /** Somebody else has the key */ pub taken: [bool; 2] }
thread_local!(static NOW: RefCell<Now> = RefCell::default());
pub fn state() -> Now { NOW.with_borrow(|n| n.clone()) }

struct Game { h: HWND, id: u32, name: String }
struct Film { n: u32, on: Arc<AtomicBool>, since: Instant, thread: Option<JoinHandle<()>> }
/// How the engine was started. Another value: it starts again.
#[derive(Clone, PartialEq)]
struct How { screen: isize, /** Size, pictures a second and quality as they were chosen */ asked: [u32; 3], shape: Shape, seconds: u32, sound: [Option<String>; 2] }
/// What became of a clip or a recording
struct Told { /** Number of the recording, `None`: a clip */ film: Option<u32>, to: PathBuf, /** Written, but Windows blocked the folder */ waits: bool, game: String, got: Result<i64, String> }

#[derive(Default)]
struct Hub { me: HWND, engine: Option<(Engine, How)>, game: Option<Game>, film: Option<Film>, /** What was in front the last time, and whether it filled the screen */ seen: (isize, bool), /** Clips that are being written */ saving: usize, /** Since when nothing needs it */ idle: Option<Instant>, /** Since when the game is not in front */ away: Option<Instant>, /** Recordings so far */ count: u32, /** Do not try again at once */ failed: Option<(Instant, String)>, keys: [Option<Key>; 2], taken: [bool; 2] }

/// Videos, hClip
fn usual() -> PathBuf { if crate::DRY { return std::env::temp_dir().join(format!("hyper-clips-{}", std::process::id())); } list::known(&windows::Win32::UI::Shell::FOLDERID_Videos).unwrap_or_else(std::env::temp_dir).join("hClip") }
pub fn folder(c: &Clip) -> PathBuf { if c.folder.is_empty() { usual() } else { PathBuf::from(&c.folder) } }
/// "VALORANT 2026-12-30 02.28.42.mp4"
fn named(d: &Path, game: &str, film: bool) -> PathBuf {
    let game: String = game.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(60).collect();
    let game = game.trim().trim_end_matches('.');
    ops::free(&d.join(format!("{} {}{}.mp4", if game.is_empty() { "Screen" } else { game }, if film { "recording " } else { "" }, crate::stamp().replace(':', "."))))
}
/// Writes it to its place, or lets it wait. Its length, the place, and whether it waits.
fn written(to: PathBuf, write: impl FnOnce(&Path) -> Result<i64, String>) -> (Result<i64, String>, PathBuf, bool) {
    let mut long = 0;
    match waiting::put(&to, |to| write(to).map(|n| long = n)) { Ok(Some(to)) => (Ok(long), to, false), Ok(None) => (Ok(long), to, true), Err(e) => (Err(e), to, false) }
}
/// An eighth of the memory, at most 1 GB, as OBS does it
fn most() -> usize { ((facts::memory() / 8) as usize).clamp(192 << 20, 1 << 30) }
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
        self.run(&c, self.film.is_some() || c.replay && (c.always || plays), front);
        if let Some((e, how)) = &self.engine {
            let beside = !front.is_invalid() && self.game.is_some() && unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) }.0 as isize != how.screen;
            let any = self.film.is_some() || c.always;
            if any { e.front.store(0, SeqCst); } else if !front.is_invalid() { e.front.store(front.0 as isize, SeqCst); }
            e.live.store(any || there || beside, SeqCst);
        }
        self.keys(&c);
        self.news();
        let needed = self.engine.is_some() || self.saving > 0 || self.window().is_some() || c.replay && !crate::DRY && win::hub().is_invalid();
        self.idle = if needed { None } else { Some(self.idle.unwrap_or_else(Instant::now)) };
        if self.idle.is_some_and(|t| t.elapsed().as_secs() >= 4) && !crate::DRY { unsafe { PostQuitMessage(0) }; }
    }
    fn run(&mut self, c: &Clip, on: bool, front: HWND) {
        if let Some(e) = self.engine.as_ref().and_then(|e| e.0.failed()) {
            crate::log(&format!("clip: stopped: {e}"));
            self.failed = Some((Instant::now(), e));
            self.stop_film();
            self.engine = None;
        }
        if !on { self.engine = None; return; }
        if crate::DRY || self.engine.is_some() && self.film.is_some() || self.failed.as_ref().is_some_and(|f| f.0.elapsed().as_secs() < 5) { return; }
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
        let (kept, bytes) = self.engine.as_ref().and_then(|e| e.0.tap.store.lock().ok().map(|s| ((s.long() / SECOND) as u32, s.bytes()))).unwrap_or_default();
        let new = Now { runs: self.engine.is_some(), still: self.engine.as_ref().is_some_and(|e| !e.0.live.load(SeqCst)), game: self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default(), film: self.film.as_ref().map(|f| f.since), kept, bytes, wrong: self.failed.as_ref().map(|f| f.1.clone()).unwrap_or_default(), taken: self.taken };
        let same = NOW.with_borrow_mut(|n| std::mem::replace(n, new.clone())) == new;
        if !same && let Some(h) = self.window() { win::post(h, NEWS, 0, 0); }
    }
    fn tracks(c: &Clip) -> Tracks { Tracks { pc: c.sound, mic: c.mic } }
    fn say(&self, n: notice::Notice) { notice::show(n, self.engine.as_ref().map_or_else(|| win::screen_at(win::pointer()), |e| win::screen_of_monitor(HMONITOR(e.1.screen as _)))); }
    /// The folder may be on a drive that is not there today
    fn place(&self, c: &Clip, film: bool) -> PathBuf { let d = [folder(c), usual()].into_iter().find(|d| std::fs::create_dir_all(d).is_ok()).unwrap_or_else(usual); named(&d, self.game.as_ref().map_or("", |g| &g.name), film) }
    fn save(&mut self) {
        let end = now();
        let c = cfg().clip.clone();
        let Some((e, how)) = &self.engine else {
            return self.say(if !c.replay { notice::Notice::bad("Replay is off", "Turn it on in hClip") } else if let Some(f) = &self.failed { notice::Notice::bad("Nothing to save", &f.1) } else { notice::Notice::bad("No game is open", "hClip can also keep the screen: choose Always") });
        };
        // Pressed twice by mistake
        if self.saving > 2 { return; }
        let (tap, to, long, tracks, me, game) = (e.tap.clone(), self.place(&c, false), how.seconds.max(5) as i64 * SECOND, Self::tracks(&c), self.me.0 as isize, self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default());
        self.saving += 1;
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (got, to, waits) = written(to, |to| mux::clip(&tap, tracks, long, end, to));
            win::post(HWND(me as _), SAVED, Box::into_raw(Box::new(Told { film: None, to, waits, game, got })) as usize, 0);
        });
    }
    fn film(&mut self) {
        if self.film.is_some() { self.stop_film(); return self.news(); }
        let c = cfg().clip.clone();
        self.failed = None;
        self.run(&c, true, unsafe { GetForegroundWindow() });
        let Some((e, _)) = &self.engine else { let why = self.failed.as_ref().map_or("", |f| &f.1); return self.say(notice::Notice::bad("Cannot record", why)) };
        e.front.store(0, SeqCst);
        e.live.store(true, SeqCst);
        // A slow disk may fall behind for a while
        if let Ok(mut s) = e.tap.store.lock() { s.keep = s.keep.max(20 * SECOND); }
        let (tap, to, tracks, me, game, on) = (e.tap.clone(), self.place(&c, true), Self::tracks(&c), self.me.0 as isize, self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default(), Arc::new(AtomicBool::new(true)));
        let (o, n) = (on.clone(), self.count);
        self.count += 1;
        let thread = std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (got, to, waits) = written(to, |to| mux::record(&tap, tracks, to, &o));
            win::post(HWND(me as _), SAVED, Box::into_raw(Box::new(Told { film: Some(n), to, waits, game, got })) as usize, 0);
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
        if let Some(t) = f.thread { WRITES.with_borrow_mut(|w| { w.retain(|t| !t.is_finished()); w.push(t); }); }
    }
    fn told(&mut self, t: Told) {
        // It ended by itself, for example because the disk is full. Another one may run by now.
        if t.film.is_some() && self.film.as_ref().map(|f| f.n) == t.film { self.film = None; } else { self.saving = self.saving.saturating_sub(1); }
        let there = t.to.is_file();
        match &t.got {
            Ok(_) if t.waits => self.say(waiting::kept()),
            Ok(n) => self.say(notice::Notice { sign: "\u{E73E}", title: if t.film.is_some() { "Recording saved" } else { "Clip saved" }.into(), text: [t.game.clone(), long(((*n + SECOND / 2) / SECOND) as u32)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), good: true, open: notice::view(&t.to) }),
            Err(e) => { crate::log(&format!("clip: not saved: {e}")); self.say(notice::Notice { sign: "\u{E7BA}", title: if there { "The recording ended early" } else { "Not saved" }.into(), text: e.clone(), good: false, open: notice::view(&t.to).filter(|_| there) }); }
        }
        // Back to what the replay needs
        if t.film.is_some() && self.film.is_none() && let Some((e, how)) = &self.engine && let Ok(mut s) = e.tap.store.lock() { s.keep = (how.seconds as i64 * SECOND).max(store::LEAST); }
        if let Some(h) = self.window() { win::post(h, NEWS, 1, 0); }
        self.look();
    }
    fn act(&mut self, n: usize) {
        match WORDS.get(n).copied().unwrap_or("") {
            "open" | "settings" => window::open(self.me, n == word("settings")),
            // While a key is chosen, the shell still holds the old one
            "film" if window::waits() => {}
            "film" => self.film(), "save" => self.save(),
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
        for id in [SAVES, FILMS] { Key::release(self.me, id); }
        // The shell may want the one for recordings
        if !crate::DRY { win::post(win::hub(), WM_TIMER, crate::shell::KEYS, 0); }
    }
}
thread_local!(static WRITES: RefCell<Vec<JoinHandle<()>>> = const { RefCell::new(vec![]) });

impl View for Hub {
    fn message(&mut self, m: u32, w: WPARAM, _: LPARAM) -> Option<LRESULT> {
        match m {
            WM_TIMER if w.0 == LOOK => self.look(),
            WM_HOTKEY => { let n = w.0 as i32; if (SAVES..SAVES + 4).contains(&n) { self.save(); } else if (FILMS..FILMS + 4).contains(&n) { self.film(); } }
            DO => self.act(w.0),
            SAVED => { let t = *unsafe { Box::from_raw(w.0 as *mut Told) }; self.told(t); }
            crate::shell::RELOAD => { config::reload(); self.look(); }
            WM_DISPLAYCHANGE => self.look(),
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
        assert_eq!((long(30), long(120), long(90)), ("30 s".into(), "2 min".into(), "1 min 30 s".into()));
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
