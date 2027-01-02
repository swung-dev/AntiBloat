//! What takes a moment and happens beside the window: dressing Spotify, taking our part out, starting it.
use super::{dress, look::{self, Look}, plugins::Plugins, weave::{Place, State}};
use crate::{sys::{apps, procs::Lister, spicetify, windows as open}, tasks::act, ui::win};
use std::{io::Result, path::{Path, PathBuf}, sync::{LazyLock, Mutex, atomic::{AtomicUsize, Ordering::SeqCst}, mpsc::{Sender, channel}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::{CloseHandle, HANDLE, HWND}, System::Threading::*, UI::WindowsAndMessaging::{RegisterWindowMessageW, WM_CLOSE}}, core::{HSTRING, w}};

#[derive(Clone, Debug)]
pub enum Job { /** Only looks how things are */ See, Dress(Look), PutOn(Look), /** Loads Spicetify and puts the plugins on with the look */ Plugins(Look), /** Takes them out and deletes Spicetify */ Unplug(Look), TakeOut, Open(Look) }
/// `current`: Spotify has everything that was chosen. It takes over another plugin only when it starts. `wanted`: it was put on, also if Spotify has its own pages back.
#[derive(Clone, PartialEq, Debug)]
pub struct News { pub state: State, pub current: bool, pub wanted: bool, pub version: String, pub runs: bool, pub problem: Option<String> }

/// Such as "1.3.14.3042", empty without Spotify
pub fn version(exe: &Path) -> String { let v = apps::told(&exe.to_string_lossy(), "FileVersion").unwrap_or_default(); let l: Vec<&str> = v.split(' ').next().unwrap_or("").split('.').take_while(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).take(4).collect(); if l.len() < 3 { String::new() } else { l.join(".") } }
fn program() -> PathBuf { if crate::DRY { return PathBuf::new(); } spicetify::spotify().map(|d| d.join("Spotify.exe")).unwrap_or_default() }
/// The processes of this Spotify, and of no other
fn running(exe: &Path) -> Vec<act::Who> { let p = exe.to_string_lossy().to_lowercase(); if p.is_empty() { return vec![]; } Lister::default().read().iter().filter(|r| r.name.eq_ignore_ascii_case("spotify.exe") && open::path_of(r.id) == p).map(|r| (r.id, r.born)).collect() }
/// Asks it to close, and ends it if it only hides. Its songs and settings are kept by then: it writes them down as they change.
fn close(exe: &Path) {
    let l = running(exe);
    if l.is_empty() { return; }
    for w in open::Watcher::default().list().iter().filter(|w| l.iter().any(|p| p.0 == open::process_of(HWND(w.h as _)))) { win::post(HWND(w.h as _), WM_CLOSE, 0, 0); }
    let t = Instant::now();
    while !running(exe).is_empty() { if t.elapsed() > Duration::from_millis(1500) { let _ = act::end(&running(exe)); std::thread::sleep(Duration::from_millis(400)); break; } std::thread::sleep(Duration::from_millis(100)); }
}
/// At once and not on a thread of its own: the program may end right after this
fn start(exe: &Path) { if !crate::DRY { crate::sys::start_now(&exe.to_string_lossy(), "", None, false); } }
/// The window, the desktop and `--music play` are programs of their own. Only one of them works on Spotify at a time.
struct Turn(HANDLE);
impl Turn { fn take() -> Option<Turn> { unsafe { let h = CreateMutexW(None, false, w!("Hyper.hMusic.Turn")).ok()?; WaitForSingleObject(h, INFINITE); Some(Turn(h)) } } }
impl Drop for Turn { fn drop(&mut self) { unsafe { let _ = ReleaseMutex(self.0); let _ = CloseHandle(self.0); } } }

/// Everything is ready before Spotify is closed. A look without plugins is better than none, so what is wrong with them is only told.
fn put_on(place: &Place, k: &Look, exe: &Path, closes: bool) -> Result<()> {
    let (plugins, v) = (Plugins::here(), version(exe));
    let source = place.source(&v, &plugins.theirs)?;
    let (pages, problem) = match plugins.pages(&v, &source) { Ok(p) => (p, Ok(())), Err(e) => (None, Err(e)) };
    if closes { close(exe); }
    place.put(&v, &source, pages.as_deref(), &plugins.key(&v))?;
    dress::put(k, &place.ours())?;
    problem
}
fn carry_out(j: Job) -> Result<()> {
    let _turn = Turn::take();
    let (place, exe) = (Place::here(), program());
    place.mend();
    match j {
        Job::See => Ok(()),
        Job::Dress(k) => if place.state() == State::Ours { dress::put(&k, &place.ours()) } else { Ok(()) },
        Job::PutOn(k) => { let r = put_on(&place, &k, &exe, true); if place.state() != State::Missing { start(&exe); } r }
        Job::Plugins(k) => { Plugins::here().fetch()?; /* The bar opens its door for the plugin */ unsafe { win::post(win::hub(), RegisterWindowMessageW(&HSTRING::from("Hyper.Changed")), 0, 0); } carry_out(Job::PutOn(k)) }
        Job::Unplug(k) => { Plugins::here().remove()?; if place.state() == State::Ours { carry_out(Job::PutOn(k)) } else { Ok(()) } }
        // Pages of its own that came with an update are in use, and stay
        Job::TakeOut => {
            let ran = place.state() == State::Ours && !running(&exe).is_empty();
            if ran { close(&exe); }
            let r = place.take_out().map(|()| Plugins::here().no_pages());
            if ran { start(&exe); }
            r
        }
        Job::Open(k) => { refresh(&k); start(&exe); Ok(()) }
    }
}
/// Puts our part in again if an update has taken it away. Music without our look is better than none, so nothing is said if that fails.
pub fn refresh(k: &Look) {
    let _turn = Turn::take();
    let (place, exe) = (Place::here(), program());
    place.mend();
    if place.wanted() && !place.current(&Plugins::here().key(&version(&exe))) && running(&exe).is_empty() && let Err(e) = put_on(&place, k, &exe, false) { crate::log(&format!("music: not put in again, {e}")); }
    if place.state() == State::Ours { let _ = dress::put(k, &place.ours()); }
}
/// What was asked for and is not done yet
static OPEN: AtomicUsize = AtomicUsize::new(0);
/// Beside the window, one after the other: the look that was chosen last has to be the last one that is written
fn aside(f: impl FnOnce() + Send + 'static) {
    static LINE: LazyLock<Sender<Box<dyn FnOnce() + Send>>> = LazyLock::new(|| { let (to, from) = channel::<Box<dyn FnOnce() + Send>>(); std::thread::spawn(move || for f in from { f(); OPEN.fetch_sub(1, SeqCst); }); to });
    OPEN.fetch_add(1, SeqCst);
    if LINE.send(Box::new(f)).is_err() { OPEN.fetch_sub(1, SeqCst); }
}
/// The window is closed. The program stays until everything is carried out, or Spotify would be left halfway, or closed and never started again.
pub fn finish() { while OPEN.load(SeqCst) > 0 { std::thread::sleep(Duration::from_millis(20)); } }
/// `message` tells the window how it went: w is a `News`
pub fn ask(j: Job, me: HWND, message: u32) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    aside(move || {
        // Our own words where there are some, instead of a number of Windows
        let problem = carry_out(j).err().map(|e| { crate::log(&format!("music: {e}")); if e.raw_os_error().is_some() { "Spotify's files could not be changed. Close Spotify and try once more".into() } else { e.to_string() } });
        let (place, exe) = (Place::here(), program());
        let v = version(&exe);
        let n = News { state: place.state(), current: place.current(&Plugins::here().key(&v)), wanted: place.wanted(), version: v, runs: !running(&exe).is_empty(), problem };
        win::post(HWND(me as _), message, Box::into_raw(Box::new(n)) as usize, 0);
    });
}

/// The desktop calls it every minute: after an update of Spotify the look comes back, as soon as Spotify is closed
pub fn minute() {
    /// The version that could not be dressed
    static LAST: Mutex<String> = Mutex::new(String::new());
    let place = Place::here();
    if crate::DRY || !place.wanted() || place.state() == State::Ours { return; }
    std::thread::spawn(move || {
        let Ok(mut last) = LAST.try_lock() else { return };
        let exe = program();
        let v = version(&exe);
        if !updated(&place, &v) || *last == v || !running(&exe).is_empty() { return; }
        refresh(&look::load());
        if place.state() != State::Ours { *last = v; }
    });
}
/// Its own pages are back because Spotify is another version now. If it is the same one, somebody took ours out by other means, and that is respected.
fn updated(place: &Place, version: &str) -> bool { place.wanted() && place.state() == State::Plain && !version.is_empty() && place.version() != version }
/// The colours of Hyper have changed, and a look that follows them does so
pub fn follow(t: crate::ui::Theme) {
    static LAST: Mutex<Option<crate::ui::Theme>> = Mutex::new(None);
    if crate::DRY || LAST.lock().is_ok_and(|mut l| l.replace(t) == Some(t)) { return; }
    std::thread::spawn(|| { let _turn = Turn::take(); let (place, k) = (Place::here(), look::load()); if k.get("tone") == "like Hyper" && place.state() == State::Ours { let _ = dress::put(&k, &place.ours()); } });
}
/// Hyper is uninstalled: nobody could take it out any more, nor what is left of it beside new pages of Spotify
pub fn leave() { if !crate::DRY && (worn() || Place::here().wanted()) && let Err(e) = carry_out(Job::TakeOut) { crate::log(&format!("music: not taken out, {e}")); } }
/// Spotify wears one of our looks
pub fn worn() -> bool { Place::here().state() == State::Ours }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_versions() {
        let v = version(&PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("explorer.exe"));
        assert!(v.starts_with("10.0.") && v.split('.').count() == 4, "{v}");
        assert!(version(Path::new(r"C:\nothing.exe")).is_empty() && running(Path::new("")).is_empty());
    }
    fn explorer() -> PathBuf { PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("explorer.exe") }
    /// Everything the window does with a small Spotify, but for closing and starting it
    #[test]
    fn dresses_a_stand_in() {
        let p = super::super::weave::tests::stand_in("work");
        let k = Look::of(look::READY[2].1);
        put_on(&p, &k, &explorer(), false).unwrap();
        assert!(p.state() == State::Ours && p.current("") && p.version() == version(&explorer()));
        assert!(std::fs::read_to_string(p.ours().join("look.css")).unwrap().contains("--k-accent") && p.ours().join("look.json").exists());
        p.take_out().unwrap();
        assert!(p.state() == State::Plain && !p.wanted());
        // Without Spotify there is nothing to do, and nothing is left behind
        assert!(put_on(&Place { apps: p.safe.join("no"), safe: p.safe.join("empty") }, &k, Path::new("x"), false).is_err() && !p.safe.join("empty").exists());
        std::fs::remove_dir_all(p.apps.parent().unwrap()).unwrap();
    }
    #[test]
    fn comes_back_only_after_an_update() {
        let p = super::super::weave::tests::stand_in("minute");
        let package = p.apps.join("xpui.spa");
        assert!(!updated(&p, "1.2.3"), "it was never put on");
        p.put("1.2.3", &package, None, "").unwrap();
        assert!(!updated(&p, "1.2.4"), "ours is still there");
        std::fs::write(&package, "new").unwrap();
        assert!(updated(&p, "1.2.4") && !updated(&p, "1.2.3") && !updated(&p, ""));
        std::fs::remove_dir_all(p.apps.parent().unwrap()).unwrap();
    }
    /// The window closes while something is still being done
    #[test]
    fn finishes_in_the_order_it_was_asked() {
        static SEEN: Mutex<Vec<usize>> = Mutex::new(vec![]);
        for n in 0..40 { aside(move || { if n == 0 { std::thread::sleep(Duration::from_millis(120)); } SEEN.lock().unwrap().push(n); }); }
        finish();
        assert_eq!(*SEEN.lock().unwrap(), (0..40).collect::<Vec<_>>());
    }
}
