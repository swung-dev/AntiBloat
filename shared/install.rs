//! Per-user install and uninstall. The program does it itself, without administrator rights.
use crate::{config::{self, cfg}, debloat::journal, sys::{self, reg::{self, Raw, Root}}, ui::{ask, win}, viewer::{ENDINGS, Kind}};
use crate::was::until;
use std::{io::Write, path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}, core::{HSTRING, Interface}};

const NAME: &str = "Hyper-Suite";
const EXE: &str = "HyperDesktop.exe";
/// The new one, before it takes the place of the other
const NEW: &str = "HyperDesktop.new.exe";
/// One that still ran when it was replaced
const OLD: &str = "HyperDesktop.old";
const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyper Desktop";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = r"Software\Classes\Applications\HyperDesktop.exe";
fn folder(var: &str) -> PathBuf { PathBuf::from(std::env::var_os(var).unwrap_or_default()) }
/// Of the program, and of what it keeps on this PC. The settings are in `config::home`
fn home() -> PathBuf { folder("LOCALAPPDATA").join(r"Programs\Hyper Desktop") }
fn data() -> PathBuf { folder("LOCALAPPDATA").join("Hyper Desktop") }
/// Where the installed program is
pub fn program() -> PathBuf { home().join(EXE) }
fn links() -> PathBuf { folder("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs") }
/// Links in the Start menu, in a folder of their own: name, start option, what it is, number of the icon. Those with the same name as a program of Windows say whose they are.
const LINKS: [(&str, &str, &str, i32); 11] = [
    (NAME, "", "Takes out of Windows what you do not need, and puts it back", 0), ("Files", "--files", "File manager", 1), ("Task Manager (Hyper-Suite)", "--tasks", "What runs, and what it costs", 3), ("Notepad (Hyper-Suite)", "--edit", "Text and code", 4), ("Screenshot (Hyper-Suite)", "--capture", "Take, draw on and read a picture of the screen", 0),
    ("hClip", "--clip", "Replay and recording of games", 5), ("hTerm", "--term", "Terminal with tabs", 6), ("hBoard", "--board", "Soundboard", 7), ("hBrowser", "--web", "Browser", 8), ("hMusic", "--music", "Another look for Spotify", 9), ("hCord", "--cord", "Discord in a window of its own", 10),
];
/// How they were called before Hyper-Suite 1.0.0, without a folder
const BEFORE: [&str; 9] = ["Hyper", "Hyper Desktop", "Files", "hBrowser", "hCord", "hMusic", "hClip", "hTerm", "hBoard"];
/// Windows writes one path in many ways
fn same(a: &Path, b: &Path) -> bool { a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|d| same(d, &home()))) }

/// The page in Windows' settings where it can be made the default app. The name in there is the one it is registered with
pub const DEFAULTS: &str = "ms-settings:defaultapps?registeredAppUser=Hyper%20Desktop";
const ABOUT: &str = r"Software\Hyper Desktop\Capabilities";
const KNOWN: &str = r"Software\RegisteredApplications";
fn class(k: Kind) -> String { format!("Hyper.{k:?}") }
/// Key, name and text of everything that makes the viewer a player Windows can choose. Which program opens what stays the user's choice.
fn viewer(exe: &str) -> Vec<(String, String, String)> {
    let mut l = vec![];
    let mut put = |key: String, name: &str, text: String| l.push((key, name.to_string(), text));
    put(ABOUT.into(), "ApplicationName", NAME.into());
    put(ABOUT.into(), "ApplicationDescription", "Opens pictures, music and videos".into());
    put(ABOUT.into(), "ApplicationIcon", format!("{exe},0"));
    for (k, ends) in ENDINGS {
        let c = format!(r"Software\Classes\{}", class(k));
        // Without a name of its own the type stays "MP3 File"
        if let Some(i) = sys::apps::stock_text(k.icon()) { put(format!(r"{c}\DefaultIcon"), "", i); }
        put(format!(r"{c}\Application"), "ApplicationName", "Viewer (Hyper-Suite)".into());
        put(format!(r"{c}\Application"), "ApplicationIcon", format!("{exe},-3"));
        put(format!(r"{c}\shell\open"), "FriendlyAppName", "Viewer (Hyper-Suite)".into());
        put(format!(r"{c}\shell\open\command"), "", format!("\"{exe}\" --view \"%1\""));
        for e in ends.split(' ') {
            put(format!(r"Software\Classes\.{e}\OpenWithProgids"), &class(k), String::new());
            put(format!(r"{ABOUT}\FileAssociations"), &format!(".{e}"), class(k));
        }
    }
    put(KNOWN.into(), "Hyper Desktop", ABOUT.into());
    l.extend(browser(exe));
    l
}
const BROWSER: &str = r"Software\Clients\StartMenuInternet\hBrowser";
/// The same for hBrowser, for links and pages
fn browser(exe: &str) -> Vec<(String, String, String)> {
    const PAGE: &str = "Hyper.Page";
    let (c, about) = (format!(r"Software\Classes\{PAGE}"), format!(r"{BROWSER}\Capabilities"));
    let mut l: Vec<(String, String, String)> = [
        (c.clone(), "", "Web page".to_string()), (format!(r"{c}\DefaultIcon"), "", format!("{exe},-9")), (format!(r"{c}\Application"), "ApplicationName", "hBrowser".into()), (format!(r"{c}\Application"), "ApplicationIcon", format!("{exe},-9")), (format!(r"{c}\shell\open\command"), "", format!("\"{exe}\" --web \"%1\"")),
        (BROWSER.into(), "", "hBrowser".into()), (format!(r"{BROWSER}\DefaultIcon"), "", format!("{exe},-9")), (format!(r"{BROWSER}\shell\open\command"), "", format!("\"{exe}\" --web")),
        (about.clone(), "ApplicationName", "hBrowser".into()), (about.clone(), "ApplicationDescription", "Browser of Hyper-Suite".into()), (about.clone(), "ApplicationIcon", format!("{exe},-9")), (format!(r"{about}\Startmenu"), "StartMenuInternet", "hBrowser".into()),
    ].into_iter().map(|(k, n, t)| (k, n.to_string(), t)).collect();
    for p in ["http", "https"] { l.push((format!(r"{about}\URLAssociations"), p.into(), PAGE.into())); }
    for e in ["htm", "html", "xhtml", "shtml", "mht", "mhtml", "pdf", "svg"] { l.push((format!(r"{about}\FileAssociations"), format!(".{e}"), PAGE.into())); l.push((format!(r"Software\Classes\.{e}\OpenWithProgids"), PAGE.into(), String::new())); }
    l.push((KNOWN.into(), "hBrowser".into(), about));
    l
}
/// Takes back what `viewer` has written. Keys that others use as well stay.
fn no_viewer() {
    for (key, name, _) in viewer("") { let _ = reg::remove(Root::User, &key, &name); }
    for (k, ends) in ENDINGS {
        let _ = reg::remove_tree(Root::User, &format!(r"Software\Classes\{}", class(k)));
        for e in ends.split(' ') { let top = format!(r"Software\Classes\.{e}"); reg::remove_empty(Root::User, &format!(r"{top}\OpenWithProgids"), &top); }
    }
    reg::remove_empty(Root::User, &format!(r"{ABOUT}\FileAssociations"), r"Software\Hyper Desktop");
    let _ = reg::remove_tree(Root::User, r"Software\Classes\Hyper.Page");
    let _ = reg::remove_tree(Root::User, BROWSER);
    reg::remove_empty(Root::User, r"Software\Clients\StartMenuInternet", r"Software\Clients\StartMenuInternet");
    for e in ["htm", "html", "xhtml", "shtml", "mht", "mhtml", "pdf", "svg"] { let top = format!(r"Software\Classes\.{e}"); reg::remove_empty(Root::User, &format!(r"{top}\OpenWithProgids"), &top); }
}

fn window(class: &str) -> Option<HWND> { unsafe { FindWindowW(&HSTRING::from(class), None) }.ok().filter(|h| !h.is_invalid()) }
/// Ends the desktop and waits until the taskbar is back
pub fn stop() { let h = win::hub(); if h.is_invalid() { return; } win::post(h, crate::shell::QUIT, 0, 0); until(5, || win::hub().is_invalid()); std::thread::sleep(Duration::from_millis(400)); }

/// The new program beside the one that is there. If this fails nothing has been changed: a full disk, or a folder that nobody may write to.
fn bring(me: &Path, dir: &Path) -> Result<(), String> {
    let there = dir.exists();
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        // Not as a copy: that brings the mark of a download along, and Windows would ask again what the user has just answered
        let mut f = std::fs::File::create(dir.join(NEW))?;
        f.write_all(&std::fs::read(me)?)?;
        f.sync_all()
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(dir.join(NEW));
        if !there { let _ = std::fs::remove_dir(dir); }
        format!("The program could not be put into {}. Nothing was changed. Windows says: {e}", dir.display())
    })
}
/// The new one takes its place. A program that runs cannot be written over, but it can get another name.
fn swap(dir: &Path) -> Result<(), String> {
    // A virus scanner can hold on to a new file for a moment
    let go = |from: &Path, to: &Path| { let t = Instant::now(); loop { match std::fs::rename(from, to) { Err(_) if t.elapsed() < Duration::from_secs(4) => std::thread::sleep(Duration::from_millis(100)), r => return r } } };
    let (to, new) = (dir.join(EXE), dir.join(NEW));
    let old = dir.join(format!("{OLD}{}.exe", (0..1000).find(|n| !dir.join(format!("{OLD}{n}.exe")).exists()).unwrap_or(0)));
    let was = to.exists();
    let r = if was { go(&to, &old) } else { Ok(()) }.and_then(|_| go(&new, &to).inspect_err(|_| if was { let _ = go(&old, &to); }));
    if r.is_err() { let _ = std::fs::remove_file(&new); }
    clear(dir);
    r.map_err(|e| format!("The new program could not take the place of the old one in {}. The old one is still there. Windows says: {e}", dir.display()))
}
/// Older ones that are not in use any more
fn clear(dir: &Path) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(OLD)) { let _ = std::fs::remove_file(e.path()); } }
/// Takes away what an update had to leave behind, because it was still in use
pub fn tidy() { if !crate::DRY && installed() { clear(&home()); } }

/// What is open puts its things away and ends. These are the words to start it with again.
fn put_away() -> Vec<&'static str> {
    let mut open = vec![];
    // Versions before 1.2 don't know the message and are just closed
    for (class, renew, word) in [("Hyper.Files", crate::files::RENEW, "--files"), ("Hyper.Notepad", crate::notepad::RENEW, "--edit"), ("Hyper.Music", crate::music::RENEW, "--music")] {
        let Some(h) = window(class) else { continue };
        let gone = || !unsafe { IsWindow(Some(h)) }.as_bool();
        open.push(word);
        win::post(h, renew, 0, 0);
        if !until(1, gone) { win::post(h, WM_CLOSE, 0, 0); until(3, gone); }
    }
    // The icon of the hCord that was a window of the browser. The new one is a program of its own and stays open
    if let Some(h) = window("Hyper.Cord") { win::post(h, WM_CLOSE, 0, 0); }
    // The page that shows the version. If this process belongs to it, it closes itself.
    if let Some(h) = window("Hyper.Settings").filter(|h| sys::windows::process_of(*h) != std::process::id()) { win::post(h, WM_CLOSE, 0, 0); }
    // A recording is finished first
    open.extend(crate::hclip::renew());
    if crate::board::renew() { open.push("--board"); }
    open
}
/// Puts the program beside the others of the user, or over an older version. Nothing starts with Windows from now on that did not before.
pub fn install() -> Result<(), String> {
    if crate::DRY { return Err("not in a test".into()); }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if ["LOCALAPPDATA", "APPDATA"].iter().any(|v| !folder(v).is_dir()) { return Err("Windows does not say where the programs of this user belong. Nothing was changed.".into()); }
    let (to, here) = (program(), installed());
    if !here { bring(&me, &home())?; }
    let mut open = crate::was::settle();
    let r = if here { Ok(()) } else { open.extend(put_away()); stop(); swap(&home()) };
    if r.is_ok() {
        enter(&to);
        crate::cord::bring(&me);
        crate::was::stand_in();
        if cfg().on("autostart") { autostart(true); }
    }
    // Also after an error: what was open comes back, in the old one then
    let to = to.to_string_lossy();
    if program().is_file() {
        sys::start_now(&to, if r.is_ok() { "--installed" } else { "" }, None, false);
        for w in open { sys::start_now(&to, w, None, false); }
    }
    r
}
/// `--install`, without the window of the settings: nobody else would tell that it did not work
pub fn run() {
    let Err(e) = install() else { return };
    crate::log(&format!("install: {e}"));
    ask::tell(HWND::default(), "Hyper-Suite was not installed", &e);
    std::process::exit(1);
}
/// The installed one starts while the window that has installed it is still closing
pub fn settled() { until(6, || window("Hyper.Settings").is_none()); }
/// The desktop starts with Windows. If it is switched off, `--desktop` ends at once.
pub fn autostart(on: bool) {
    if crate::DRY { return; }
    let exe = if program().is_file() { program() } else { std::env::current_exe().unwrap_or_default() };
    let r = if on { reg::write(Root::User, RUN, "Hyper Desktop", &Raw::text(&format!("\"{}\" --desktop", exe.display()))).map(|_| ()) } else { reg::remove(Root::User, RUN, "Hyper Desktop") };
    if let Err(e) = r { crate::log(&format!("autostart: {e}")); }
}

/// Everything about the program that Windows has in its registry: key, name and value
fn entries(exe: &str, size: u32) -> Vec<(String, String, Raw)> {
    let mut l: Vec<(String, String, Raw)> = vec![];
    let mut put = |key: &str, name: &str, v: Raw| l.push((key.into(), name.into(), v));
    let dir = Path::new(exe).parent().unwrap_or(Path::new("")).display().to_string();
    for (n, v) in [("DisplayName", NAME), ("DisplayVersion", env!("CARGO_PKG_VERSION")), ("Publisher", "swung-dev"), ("URLInfoAbout", env!("CARGO_PKG_REPOSITORY")), ("DisplayIcon", exe), ("UninstallString", &*format!("\"{exe}\" --uninstall")), ("InstallLocation", &*dir)] { put(LISTED, n, Raw::text(v)); }
    for (n, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] { put(LISTED, n, Raw::dword(v)); }
    // Listed under "Open with". The default app stays the user's choice.
    put(APP, "FriendlyAppName", Raw::text("Notepad (Hyper-Suite)"));
    put(&format!(r"{APP}\shell\open\command"), "", Raw::text(&format!("\"{exe}\" --edit \"%1\"")));
    put(&format!(r"{APP}\DefaultIcon"), "", Raw::text(&format!("{exe},-5")));
    for e in crate::notepad::endings() { put(&format!(r"{APP}\SupportedTypes"), &format!(".{e}"), Raw::text("")); }
    for (key, name, text) in viewer(exe) { put(&key, &name, Raw::text(&text)); }
    l
}
/// Start menu, list of programs, "Open with". One part that fails does not stop the others.
fn enter(exe: &Path) {
    no_library();
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    if let Err(e) = write_links(&links().join(NAME), exe) { crate::log(&format!("Start menu: {e}")); }
    drop_links(&links(), &BEFORE);
    if com { unsafe { CoUninitialize(); } }
    let size = std::fs::metadata(exe).map_or(0, |m| m.len() / 1024) as u32;
    let bad: Vec<String> = entries(&exe.to_string_lossy(), size).into_iter().filter_map(|(k, n, v)| reg::write(Root::User, &k, &n, &v).err().map(|e| format!("{k}: {e}"))).collect();
    if let Some(e) = bad.first() { crate::log(&format!("{} entries in the registry failed, the first is {e}", bad.len())); }
    tell_windows();
}
/// Icons and types of files have changed
fn tell_windows() { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); } }
fn write_links(dir: &Path, exe: &Path) -> windows::core::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, args, about, icon) in LINKS { unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetDescription(&HSTRING::from(about))?;
        l.SetIconLocation(&HSTRING::from(exe.as_os_str()), icon)?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(dir.join(format!("{name}.lnk")).as_os_str()), true)?;
    } }
    Ok(())
}
/// Whether a link leads to this program. Others can have one with the same name: there is a terminal that is called Hyper too.
fn leads_here(link: &Path) -> bool {
    let read = || -> windows::core::Result<String> { unsafe {
        let (l, mut b): (IShellLinkW, _) = (CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?, [0u16; 1024]);
        l.cast::<IPersistFile>()?.Load(&HSTRING::from(link.as_os_str()), STGM_READ)?;
        l.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        Ok(String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])))
    } };
    read().is_ok_and(|p| p.to_lowercase().ends_with(r"\hyperdesktop.exe"))
}
fn drop_links(dir: &Path, names: &[&str]) { for n in names { let l = dir.join(format!("{n}.lnk")); if l.is_file() && leads_here(&l) { let _ = std::fs::remove_file(l); } } }

/// Processes of ours, apart from this one: the program, and the engine of hBrowser
fn alive() -> Vec<u32> { crate::was::alive(&[home(), data()]) }
fn windows_of(ids: &[u32]) -> Vec<HWND> {
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h); } true.into() }
    let mut l: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); }
    l.retain(|h| win::visible(*h) && !win::title_of(*h).is_empty() && ids.contains(&sys::windows::process_of(*h)));
    l
}
/// Asks all our windows to close. They put away what they have, and some have a question first.
pub fn close_windows() {
    if crate::DRY { return; }
    for h in windows_of(&alive()) { win::post(h, WM_CLOSE, 0, 0); }
}
/// `false`: a window is still open, perhaps with a question in it
fn all_closed() -> bool {
    close_windows();
    crate::hclip::renew();
    crate::board::renew();
    stop();
    until(10, || windows_of(&alive()).is_empty());
    if !windows_of(&alive()).is_empty() { return false; }
    // Without a window there is nothing to lose
    if !until(3, || alive().is_empty()) { for id in alive() { if let Some(p) = sys::procs::open(id, PROCESS_TERMINATE) { unsafe { let _ = TerminateProcess(p.0, 0); } } } until(3, || alive().is_empty()); }
    true
}

/// Removes the program. What it has changed in Windows, and what the user has saved in it, only goes if the user says so.
pub fn uninstall() {
    if crate::DRY { return; }
    let (nobody, folder) = (HWND::default(), journal::folder());
    if !journal::standing().is_empty() {
        match ask::choose(nobody, "Undo the changes to Windows first?", "Hyper-Suite has changed Windows on this PC.", &[("Undo the changes first", "Opens History, where \"Undo everything\" turns all of it back. Remove Hyper-Suite afterwards."), ("Remove Hyper-Suite, keep the changes", &format!("The list of them stays in {}.", folder.display()))]) { Some(0) => return crate::settings::run("history"), Some(_) => {} None => return }
    }
    let list = if folder.is_dir() { format!("\n\nThe list of changes to Windows in {} stays in any case. Only an administrator can delete it.", folder.display()) } else { String::new() };
    let all = match ask::choose(nobody, "Remove Hyper-Suite?", &format!("What about the things you have saved in it?{list}"), &[("Remove it, keep what I have saved", "Settings, looks, notes, and the bookmarks and passwords of hBrowser stay on this PC and are there again if you come back."), ("Remove it and delete everything", "Also your settings and looks, notes and texts that were never saved as a file, and the bookmarks, passwords and sign-ins of hBrowser and hCord. This cannot be undone.")]) { Some(n) => n == 1, None => return };
    while !all_closed() {
        if ask::choose(nobody, "Some windows of Hyper-Suite are still open", "Save what you need there and close them.", &[("Continue", "")]).is_none() { return sys::start_now(&program().to_string_lossy(), "--desktop", None, false); }
    }
    sys::care::leave();
    crate::was::no_stand_in();
    crate::music::work::leave();
    // Its files could not be changed. What came with Spotify lies in our folder then, and nowhere else.
    let worn = crate::music::work::worn();
    crate::fox::leave();
    crate::cord::leave();
    sys::taskbar::restore();
    sys::look::restore();
    sys::look::pointers_back();
    leave();
    let stays: Vec<&str> = [(crate::waiting::many() > 0, "Waiting"), (worn, MUSIC)].iter().filter(|s| s.0).map(|s| s.1).collect();
    forget(&config::home(), &data(), all, &stays, &reg::string(Root::User, r"Control Panel\Desktop", "WallPaper").unwrap_or_default());
    no_library();
    clear(&home());
    let _ = std::fs::remove_file(home().join(NEW));
    if worn { ask::tell(nobody, "Spotify still wears the look of hMusic", &still_worn(&data().join(MUSIC))); }
    if installed() { let _ = after_us(&home()); } else { let _ = std::fs::remove_file(program()); let _ = std::fs::remove_dir(home()); }
}
/// Below `data`: what hMusic keeps, and Spotify's own pages while it wears a look of ours
const MUSIC: &str = "Music";
fn still_worn(kept: &Path) -> String { format!("Spotify's files could not be changed, so the look is still in there. Everything else of Hyper-Suite is removed. Spotify's own pages are kept in {}. To get them back, install Spotify once more. Or install Hyper-Suite again, close Spotify, and take the look off in hMusic.", kept.display()) }
/// Until 2.1 a library of ours could be loaded into Explorer. Where Explorer still holds it, it goes at the next sign-in.
fn no_library() {
    let old = data().join("look");
    if old.exists() && std::fs::remove_dir_all(&old).is_err() { let _ = reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\RunOnce", "Hyper Desktop", &Raw::text(&format!("\"{}\" /d /c rmdir /s /q \"{}\"", sys::system("cmd.exe").display(), old.display()))); }
}
/// Links and entries in the registry
fn leave() {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    drop_links(&links().join(NAME), &LINKS.map(|l| l.0));
    let _ = std::fs::remove_dir(links().join(NAME));
    drop_links(&links(), &BEFORE);
    if com { unsafe { CoUninitialize(); } }
    autostart(false);
    let _ = reg::remove(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", "Hyper Desktop");
    for k in [LISTED, APP] { let _ = reg::remove_tree(Root::User, k); }
    no_viewer();
    tell_windows();
}
/// Without `all` only what can be made again goes, and what the program has written about itself. `stays`: folders of `data` that are kept in any case, such as files that wait for their place in a protected folder. The picture that is on the desktop is kept as well.
fn forget(settings: &Path, data: &Path, all: bool, stays: &[&str], picture: &str) {
    let gone = |p: &Path| { let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; };
    let inside = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let is = |p: &Path, name: &str| p.file_name().is_some_and(|n| n == name);
    for p in inside(settings) {
        let hangs = p.is_dir() && picture.to_lowercase().starts_with(&format!(r"{}\", p.display()).to_lowercase());
        if !hangs && (all || ["log.txt", "log.old.txt", "HyperDesktop.old.exe"].iter().any(|n| is(&p, n))) { gone(&p); }
    }
    for p in inside(data) { if !(stays.iter().any(|n| is(&p, n)) || !all && (is(&p, "Browser") || is(&p, "Cord") || is(&p, MUSIC))) { gone(&p); } }
    for d in [settings, data] { let _ = std::fs::remove_dir(d); }
}
/// A program that runs cannot delete itself. Windows' own cmd waits for the end of this one, half a minute at most, and takes it and its folder away.
fn after_us(dir: &Path) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    // The folder comes as a variable: names of users can have signs in them that mean something in a command
    std::process::Command::new(sys::system("cmd.exe")).env("HYPER_GONE", dir).current_dir(sys::system("")).creation_flags(0x0800_0000)
        .raw_arg(format!("/d /v:off /c \"for /l %n in (1,1,30) do @if exist \"%HYPER_GONE%\\{EXE}\" (del /q /f \"%HYPER_GONE%\\{EXE}\" >nul 2>nul & \"{}\" -n 2 127.0.0.1 >nul) else (rmdir \"%HYPER_GONE%\" >nul 2>nul)\"", sys::system("PING.EXE").display())).spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The number in the file info is written by hand
    #[test]
    fn one_version_everywhere() {
        let (rc, v) = (include_str!("../assets/hyper.rc"), env!("CARGO_PKG_VERSION"));
        assert!(rc.matches(&format!("\"{v}\"")).count() == 2 && rc.matches(&format!("VERSION {},0", v.replace('.', ","))).count() == 2);
        assert!(include_str!("../CHANGELOG.md").contains(&format!("\n## {v}")));
    }
    fn place(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-install-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn names(d: &Path) -> Vec<String> { let mut l: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(); l.sort(); l }
    /// Stands for an old version that is still open
    #[test]
    #[ignore]
    fn runs_for_a_while() { if std::env::var_os("HYPER_WAITS").is_some() { std::thread::sleep(Duration::from_secs(20)); } }
    /// Over a version that still runs, and once more while both do
    #[test]
    fn takes_the_place_of_one_that_runs() {
        let me = std::env::current_exe().unwrap();
        // Beside the tests and not with the temporary files, where virus scanners look twice at programs
        let dir = me.parent().unwrap().join(format!("hyper-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut run = vec![];
        for n in 0..3 {
            bring(&me, &dir).and_then(|_| swap(&dir)).unwrap();
            assert_eq!(names(&dir).len(), n + 1, "the ones that run stay, under other names: {:?}", names(&dir));
            if n < 2 { run.push(crate::monkey::hidden(dir.join(EXE)).args(["--exact", "install::tests::runs_for_a_while", "--ignored"]).env("HYPER_WAITS", "1").stdout(std::process::Stdio::null()).spawn().unwrap()); }
        }
        assert!(run.iter_mut().all(|c| c.try_wait().unwrap().is_none()), "nobody ended them");
        assert_eq!(crate::was::alive(std::slice::from_ref(&dir)).len(), 2);
        for mut c in run { c.kill().unwrap(); c.wait().unwrap(); }
        until(5, || { clear(&dir); names(&dir).len() == 1 });
        assert_eq!(names(&dir), [EXE]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// A folder that cannot be made, and a program that cannot be replaced: what was there is still there, and nothing else
    #[test]
    fn a_failure_changes_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = place("fails");
        let me = d.join("new.exe");
        std::fs::write(&me, "new").unwrap();
        std::fs::write(d.join("file"), "").unwrap();
        assert!(bring(&me, &d.join("file")).unwrap_err().contains("Nothing was changed"));
        assert!(bring(&d.join("none.exe"), &d.join("folder")).is_err() && !d.join("folder").exists());
        let dir = d.join("there");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(EXE), "old").unwrap();
        bring(&me, &dir).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join(EXE)).unwrap();
        assert!(swap(&dir).unwrap_err().contains("still there"));
        drop(held);
        assert_eq!((names(&dir), std::fs::read_to_string(dir.join(EXE)).unwrap()), (vec![EXE.to_string()], "old".into()));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The installed program has no mark of a download, although the one it comes from has
    #[test]
    fn the_answer_of_the_user_counts() {
        let d = place("mark");
        let me = d.join("new.exe");
        std::fs::write(&me, "x").unwrap();
        std::fs::write(d.join("new.exe:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        bring(&me, &d.join("to")).unwrap();
        assert!(std::fs::read(d.join("to").join(format!("{NEW}:Zone.Identifier"))).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn links_come_and_only_ours_go() {
        crate::monkey::apart("links");
        let d = place("links");
        let (exe, to) = (d.join(EXE), d.join(NAME));
        std::fs::write(&exe, "").unwrap();
        write_links(&to, &exe).unwrap();
        assert_eq!(names(&to).len(), LINKS.len());
        // Somebody else's Files and Hyper, and one of ours from before
        let other = d.join("Hyper.exe");
        std::fs::write(&other, "").unwrap();
        write_links(&d, &other).unwrap();
        std::fs::rename(d.join("Hyper-Suite.lnk"), d.join("Hyper.lnk")).unwrap();
        std::fs::copy(to.join("hTerm.lnk"), d.join("hTerm.lnk")).unwrap();
        drop_links(&d, &BEFORE);
        assert!(d.join("Files.lnk").exists() && d.join("Hyper.lnk").exists() && !d.join("hTerm.lnk").exists());
        drop_links(&to, &LINKS.map(|l| l.0));
        assert!(names(&to).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_goes_and_what_stays() {
        let d = place("forget");
        let (s, l) = (d.join("settings"), d.join("data"));
        let fill = || for f in ["settings/settings.json", "settings/log.txt", "settings/HyperDesktop.old.exe", "settings/notepad/a.txt", "settings/own/a.jpg", "data/Browser/profile/key4.db", "data/Waiting/1/a.png", "data/Music/own/a.css", "data/look/x/a.dll", "data/taskbar"] { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "").unwrap(); };
        fill();
        forget(&s, &l, false, &[], "");
        assert_eq!((names(&s), names(&l)), (vec!["notepad".into(), "own".into(), "settings.json".into()], vec!["Browser".to_string(), "Music".into()]));
        fill();
        forget(&s, &l, true, &["Waiting"], &s.join(r"OWN\a.jpg").to_string_lossy());
        assert_eq!((names(&s), names(&l)), (vec!["own".to_string()], vec!["Waiting".to_string()]));
        // Spotify still wears our look, and its own pages lie nowhere else
        fill();
        forget(&s, &l, true, &[MUSIC], "");
        assert_eq!((names(&s), names(&l), l.join(r"Music\own\a.css").is_file()), (vec![], vec![MUSIC.to_string()], true));
        assert!(still_worn(&l.join(MUSIC)).contains(&l.join(MUSIC).display().to_string()));
        fill();
        forget(&s, &l, true, &[], r"C:\Windows\Web\img0.jpg");
        assert!(!s.exists() && !l.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The program is still in use for a while, and its folder has a name that means something to cmd
    #[test]
    fn the_folder_goes_after_the_program() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = place("Tom & %PATH% (1)^!");
        std::fs::write(d.join(EXE), "").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.join(EXE)).unwrap();
        let mut c = after_us(&d).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        assert!(d.join(EXE).exists());
        drop(held);
        assert!(c.wait().unwrap().success() || !d.exists());
        assert!(!d.exists());
    }
    /// Only below the user's own keys, and nothing that starts by itself
    #[test]
    fn every_entry_is_known_to_the_way_back() {
        let l = entries(r"C:\x\HyperDesktop.exe", 5);
        assert!(l.iter().any(|e| e.1 == "DisplayName" && e.2.as_text().as_deref() == Some("Hyper-Suite")) && l.iter().any(|e| e.1 == "UninstallString" && e.2.as_text().as_deref() == Some(r#""C:\x\HyperDesktop.exe" --uninstall"#)));
        for (k, n, _) in &l { assert!(k.starts_with(LISTED) || k.starts_with(APP) || k.starts_with(BROWSER) || k.starts_with(ABOUT) || k == KNOWN || k.starts_with(r"Software\Classes\Hyper.") || k.ends_with("OpenWithProgids") && n.starts_with("Hyper."), "{k} {n}"); }
        assert!(l.iter().all(|e| !e.0.ends_with(r"\Run") && e.2.as_text().is_none_or(|t| !t.contains("Hyper of") && t != "Hyper")));
    }
    /// Every type once, all below the user's own keys, and nothing that decides for the user
    #[test]
    fn the_viewer_can_be_chosen() {
        let l = viewer(r"C:\x\HyperDesktop.exe");
        for (k, e) in ENDINGS.iter().flat_map(|k| k.1.split(' ').map(|e| (k.0, e))) {
            assert_eq!(crate::viewer::kind(std::path::Path::new(&format!("a.{}", e.to_uppercase()))), Some(k));
            assert_eq!(l.iter().filter(|x| x.1 == format!(".{e}") && x.2 == class(k)).count(), 1, "{e}");
        }
        for (key, name, text) in &l {
            assert!(key.starts_with(r"Software\Classes\Hyper.") || key.starts_with(ABOUT) || key.starts_with(BROWSER) || key == KNOWN || key.ends_with(r"\OpenWithProgids") && text.is_empty() && name.starts_with("Hyper."), "{key} {name}");
        }
        assert!(l.iter().any(|x| x.0 == r"Software\Classes\Hyper.Music\shell\open\command" && x.2 == r#""C:\x\HyperDesktop.exe" --view "%1""#));
    }
}
