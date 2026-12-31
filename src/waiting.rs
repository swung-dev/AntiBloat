//! Files that Windows Security does not let us write (Controlled folder access, see `debloat::allow`). They wait in a folder of Hyper until it is allowed, so nothing is lost, and a program that was started after that carries them to where they belong.
use crate::{debloat::{allow, engine::{Job, News, Running}}, files::ops, hclip::notice::{self, Notice}, sys, ui::win};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, Threading::GetCurrentThreadId}, UI::WindowsAndMessaging::*}, core::{HSTRING, w}};

/// What a message about it says, and the button beside it
pub const BLOCKED: &str = "Windows Security blocked this folder";
pub const WAITS: &str = "Windows Security blocked this folder, so the file waits";
pub const ALLOW: &str = "Allow Hyper";
/// Where the file belongs, written beside it
const TO: &str = "to.txt";

/// Beside the files of the program, where nothing is protected
pub fn folder() -> PathBuf {
    if crate::DRY { return std::env::temp_dir().join(format!("hyper-waiting-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], "")); }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Hyper Desktop\Waiting")
}
/// Each file has a folder of its own: the file, and where it belongs
fn all() -> Vec<(PathBuf, PathBuf)> {
    std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| {
        let to = PathBuf::from(std::fs::read_to_string(e.path().join(TO)).ok()?);
        let at = e.path().join(to.file_name()?);
        (to.is_absolute() && at.is_file()).then_some((at, to))
    }).collect()
}
pub fn many() -> usize { all().len() }

/// Whether this program may write here. Only a try tells. It leaves nothing behind.
fn may(to: &Path) -> bool {
    let there = to.exists();
    let yes = to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::OpenOptions::new().append(true).create(true).open(to).is_ok();
    if yes && !there { let _ = std::fs::remove_file(to); }
    yes
}
/// Writes a file, or lets it wait where Windows blocks the folder. Gives back where it is, `None`: it waits.
pub fn put<E>(to: &Path, write: impl FnOnce(&Path) -> Result<(), E>) -> Result<Option<PathBuf>, E> {
    if !to.parent().is_some_and(ops::guarded) || may(to) { if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); } return write(to).map(|()| Some(to.into())); }
    allow::refused();
    // What lies there already is never replaced later
    let to = ops::free(to);
    let own = folder().join(format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let _ = std::fs::create_dir_all(&own);
    if let Err(e) = write(&own.join(to.file_name().unwrap_or_default())) { let _ = std::fs::remove_dir_all(&own); return Err(e); }
    if std::fs::write(own.join(TO), to.to_string_lossy().as_bytes()).is_err() { crate::log(&format!("a file waits without its place: {}", own.display())); }
    // Allowed by now, only this program is older than that
    if allow::too_old() { carry(); }
    Ok((to.is_file() && !own.exists()).then_some(to))
}
/// A new process brings them
fn carry() { if crate::DRY { bring(); } else if let Ok(me) = std::env::current_exe() { let _ = std::process::Command::new(me).arg("--put").status(); } }
/// Takes everything that waits to its place, and gives back how many came there. It never replaces a file: whoever puts something into the folder must not reach through us what Windows protects.
pub fn bring() -> usize {
    all().into_iter().filter(|(at, to)| {
        let to = ops::free(to);
        let done = to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && unsafe { MoveFileExW(&HSTRING::from(at.as_path()), &HSTRING::from(to.as_path()), MOVEFILE_COPY_ALLOWED) }.is_ok();
        if done && let Some(d) = at.parent() { let _ = std::fs::remove_file(d.join(TO)); let _ = std::fs::remove_dir(d); }
        let _ = std::fs::remove_dir(folder());
        done
    }).count()
}
/// When the shell starts: somebody may have allowed Hyper in Windows itself, or switched the protection off
pub fn look() { if many() > 0 && (!allow::on() || allow::seen().is_some()) { sys::ourselves("--put"); } }

/// The button was pressed. Its own process, because the window that asks may be gone before Windows has an answer.
pub fn ask() { if !crate::DRY && let Ok(me) = std::env::current_exe() { sys::start_now(&me.to_string_lossy(), "--allow", None, false); } }
/// For those who have no line for it. A press asks Windows.
pub fn kept() -> Notice { Notice { open: Some("--allow".into()), ..Notice::bad("Kept, not saved yet", "Windows blocks the folder. Press to allow Hyper") } }
/// One question of Windows, then the list. What follows is up to a new process, see `Running::news`.
pub fn allow() {
    if !crate::first("Hyper.Allow") { return; }
    // A copy that lies elsewhere can only be allowed by the user, in Windows itself
    if !crate::install::installed() { return sys::start_now("windowsdefender://threatsettings", "", None, false); }
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    // It is allowed, only the window that asks is older than that
    if allow::seen().is_some() && (many() == 0 || bring() > 0) { return allowed(); }
    let (mut yes, mut why) = (false, None);
    match Running::start(Job { make: vec![allow::ID.into()], ..Default::default() }) {
        Ok(mut r) => loop {
            let (news, over) = r.news();
            for n in news { match n { News::Allowed { yes: y } => yes = y, News::Said { good: false, text } => why = Some(text), _ => {} } }
            // An engine that ends without a word has written down why
            if over { if !yes && why.is_none() { why = Some("Windows Security does not say which programs are allowed".into()); } break; }
            std::thread::sleep(Duration::from_millis(100));
        },
        // Most of the time somebody has said no to Windows
        Err(e) => { crate::log(&format!("not allowed: {e}")); tell(Notice::bad("Hyper is not allowed", if many() > 0 { "Nothing was changed. What waits is kept" } else { "Nothing was changed" })); }
    }
    if yes { return; }
    let Some(why) = why else { return };
    crate::log(&format!("not allowed: {why}"));
    let text = format!("Hyper is not allowed. {}.\n\nYou can do it yourself in Windows Security: Virus & threat protection, Ransomware protection, Allow an app through Controlled folder access.{}", why.trim_end_matches('.'), if many() > 0 { "\n\nWhat could not be saved waits in Hyper and is not lost." } else { "" });
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Hyper"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
}
/// Hyper is allowed now. That counts for programs which start from now on, as this one: what waits goes to its place, and what was open before is opened again.
pub fn allowed() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let (n, me) = (bring(), std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
    let mut stays = vec![];
    // They come back with their tabs and texts. Files stays if it is just copying something.
    for (class, how, word, name) in [("Hyper.Files", crate::files::RENEW, "--files", "Files"), ("Hyper.Notepad", crate::notepad::RENEW, "--edit", "Notepad")] {
        let Some(h) = unsafe { FindWindowW(&HSTRING::from(class), None) }.ok().filter(|h| !h.is_invalid()) else { continue };
        win::post(h, how, 1, 0);
        let t = Instant::now();
        while unsafe { IsWindow(Some(h)) }.as_bool() && t.elapsed() < Duration::from_secs(4) { std::thread::sleep(Duration::from_millis(50)); }
        if unsafe { IsWindow(Some(h)) }.as_bool() { stays.push(name); } else { std::thread::sleep(Duration::from_millis(300)); sys::start_now(&me, word, None, false); }
    }
    if !win::hub().is_invalid() { crate::install::stop(); sys::start_now(&me, "", None, false); }
    if crate::fox::runs() { stays.push("hBrowser"); }
    let left = many();
    tell(Notice { sign: "\u{E73E}", title: "Hyper is allowed".into(), text: said(n, left, &stays), good: true, open: None });
}
fn said(came: usize, left: usize, stays: &[&str]) -> String {
    let files = |n: usize| if n == 1 { "1 file".to_string() } else { format!("{n} files") };
    let mut l = vec![];
    if came > 0 { l.push(format!("{} saved", files(came))); }
    if left > 0 { l.push(format!("{} could not be moved", files(left))); }
    if !stays.is_empty() { l.push(format!("Close and reopen {}", stays.join(" and "))); }
    if l.is_empty() { "You can save now".into() } else { l.join(". ") }
}
/// Shows it until it goes by itself
pub fn tell(n: Notice) {
    notice::show(n, win::screen_at(win::pointer()));
    let me = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || { while unsafe { FindWindowW(w!("Hyper.ClipSign"), None) }.is_ok_and(|h| !h.is_invalid()) { std::thread::sleep(Duration::from_millis(200)); } unsafe { let _ = PostThreadMessageW(me, WM_QUIT, WPARAM(0), LPARAM(0)); } });
    win::run(|_| false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, debloat::allow::tests::ON};
    /// A file stands where a folder is needed: that blocks as well as Windows does
    fn blocked(name: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("hyper-guarded-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(folder());
        std::fs::create_dir_all(&d).unwrap();
        ON.set(true);
        ops::GUARDED.set(Some(d.clone()));
        let shut = d.join("Screenshots");
        std::fs::write(&shut, "").unwrap();
        (d, shut)
    }
    fn write(t: &'static str) -> impl FnOnce(&Path) -> Result<(), String> { move |p| std::fs::write(p, t).map_err(|e| e.to_string()) }
    #[test]
    fn nothing_is_lost() {
        let (d, shut) = blocked("lost");
        let to = shut.join("a.png");
        assert_eq!(put(&to, write("one")), Ok(None));
        assert_eq!(put(&to, write("two")), Ok(None));
        assert!(many() == 2 && bring() == 0 && many() == 2, "still blocked, and still there");
        assert_eq!(put(&to, |_| Err::<(), _>("no")), Err("no"));
        assert_eq!(std::fs::read_dir(folder()).unwrap().count(), 2, "what failed leaves nothing");
        // Allowed, and somebody else has written a file with this name
        std::fs::remove_file(&shut).unwrap();
        std::fs::create_dir_all(&shut).unwrap();
        std::fs::write(&to, "theirs").unwrap();
        assert_eq!((bring(), many(), folder().exists()), (2, 0, false));
        let mut l: Vec<String> = std::fs::read_dir(&shut).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        l.sort();
        assert!(l == ["one", "theirs", "two"] && std::fs::read_to_string(&to).unwrap() == "theirs", "{l:?}");
        // Not blocked: written at once, also over the own file, and the try leaves nothing
        assert_eq!(put(&to, write("new")), Ok(Some(to.clone())));
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");
        assert!(put(&shut.join("b.png"), |_| Err::<(), _>("no")).is_err() && !shut.join("b.png").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// This program is older than the permission: a new one brings the file, and nobody has to press anything
    #[test]
    fn an_old_window_still_saves() {
        let (d, shut) = blocked("older");
        allow::remember(true);
        let to = shut.join("a.png");
        // Stands for Windows, which lets the new process write
        let r = put(&to, |p| { std::fs::remove_file(&shut).unwrap(); std::fs::write(p, "x").map_err(|e| e.to_string()) });
        assert_eq!(r, Ok(Some(to.clone())));
        assert!(std::fs::read_to_string(&to).unwrap() == "x" && many() == 0 && allow::seen().is_some());
        // Younger than the permission and still blocked: it is not allowed any more
        config::change(|c| c.allowed.as_mut().unwrap().at = 1);
        std::fs::remove_dir_all(&shut).unwrap();
        std::fs::write(&shut, "").unwrap();
        assert!(put(&to, write("y")) == Ok(None) && allow::seen().is_none());
        let _ = std::fs::remove_dir_all(folder());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn says_what_became_of_it() {
        assert_eq!([said(0, 0, &[]), said(1, 0, &[]), said(3, 1, &["hBrowser"]), said(0, 0, &["Files", "hBrowser"])], ["You can save now", "1 file saved", "3 files saved. 1 file could not be moved. Close and reopen hBrowser", "Close and reopen Files and hBrowser"]);
    }
}
