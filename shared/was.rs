//! Until 1.45 this was AntiBloat. What that version left on a PC is carried over once, so that nobody loses settings, tabs, sign-ins or the list of changes to Windows. Nothing here runs on a PC that never had it.
use crate::{sys::reg::{self, Raw, Root}, ui::win};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, Threading::*}, UI::WindowsAndMessaging::*}, core::HSTRING};

const OLD: &str = "AntiBloat";
/// Folder of the program and of everything it keeps. Not "Hyper": a terminal of that name uses such folders already.
pub const NEW: &str = "Hyper Desktop";
fn local() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()) }
fn roaming() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()) }
fn program() -> PathBuf { local().join("Programs").join(OLD) }
fn window(class: &str) -> Option<HWND> { unsafe { FindWindowW(&HSTRING::from(class), None) }.ok().filter(|h| !h.is_invalid()) }
/// `false`: it did not become so in this many seconds
pub fn until(most: u64, done: impl Fn() -> bool) -> bool { let t = Instant::now(); while !done() { if t.elapsed() > Duration::from_secs(most) { return false; } std::thread::sleep(Duration::from_millis(100)); } true }

/// Processes whose program lies in one of the old folders
fn left() -> Vec<u32> { alive(&[program(), local().join(OLD)]) }
/// Processes whose program lies in one of these folders, without this one
pub fn alive(dirs: &[PathBuf]) -> Vec<u32> {
    let (dirs, me): (Vec<String>, u32) = (dirs.iter().map(|d| format!(r"{}\", d.display()).to_lowercase()).collect(), std::process::id());
    let mut l = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return l };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more { let p = crate::sys::windows::path_of(e.th32ProcessID).to_lowercase(); if e.th32ProcessID != me && dirs.iter().any(|d| p.starts_with(d.as_str())) { l.push(e.th32ProcessID); } more = Process32NextW(s, &mut e).is_ok(); }
        let _ = CloseHandle(s);
    }
    l
}
/// What the icon of its two Discord windows heard when a new version took over
const CORD: u32 = win::APP + 174;
/// Ends the old one. What was open comes back in the new one: these are the words to start it with.
fn stop() -> Vec<&'static str> {
    let mut open = vec![];
    // They put away their tabs first
    for (class, how, word) in [("Files", crate::files::RENEW, "--files"), ("Notepad", crate::notepad::RENEW, "--edit"), ("Music", crate::music::RENEW, "--music"), ("Cord", CORD, "--cord"), ("Gram", CORD, "")] {
        if let Some(h) = window(&format!("{OLD}.{class}")) { if !word.is_empty() { open.push(word); } win::post(h, how, 0, 0); }
    }
    open.extend(crate::hclip::end(&format!("{OLD}.ClipHub"), &format!("{OLD}.Clip")));
    if crate::board::end(&format!("{OLD}.Board")) { open.push("--board"); }
    if let Some(h) = window(&format!("{OLD}.Hub")) { win::post(h, crate::shell::QUIT, 0, 0); until(6, || window(&format!("{OLD}.Hub")).is_none()); }
    // The browser remembers its tabs. The window of Discord hides when it is closed, so its engine is asked to end.
    let web = local().join(OLD).join("Browser");
    if let Some(engine) = std::fs::read_to_string(web.join("engine.txt")).ok().map(|v| web.join("engine").join(v.trim()).join("BloatBrowser.exe")).filter(|p| p.is_file()) {
        for p in ["cord", "gram"] { if web.join(format!("{p}.txt")).exists() && !left().is_empty() { use std::os::windows::process::CommandExt; let _ = std::process::Command::new(&engine).arg("-profile").arg(web.join(p)).args(["-bloat", "quit"]).creation_flags(0x0800_0000).status(); } }
    }
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { let mut id = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut id)); let w = &mut *(l.0 as *mut (Vec<u32>, bool)); if IsWindowVisible(h).as_bool() && w.0.contains(&id) { w.1 |= win::class_of(h) == "MozillaWindowClass"; let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } } true.into() }
    let mut w = (left(), false);
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut w as *mut _ as isize)); }
    if w.1 { open.push("--web"); }
    // It is our own program, so the rest is ended if it does not go by itself
    if !until(12, || left().is_empty()) { for id in left() { crate::log(&format!("the old program did not end by itself: {id}")); unsafe { if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, id) { let _ = TerminateProcess(p, 0); let _ = CloseHandle(p); } } } until(3, || left().is_empty()); }
    open
}

/// Moves a folder. If the new one is there already, only what it does not have yet. `false`: something had to stay.
fn carry(from: &Path, to: &Path) -> bool {
    if !from.exists() { return true; }
    if !to.exists() && until(3, || std::fs::rename(from, to).is_ok()) { return true; }
    let _ = std::fs::create_dir_all(to);
    let mut all = true;
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let t = to.join(e.file_name());
        if t.exists() && e.path().is_dir() && t.is_dir() { all &= carry(&e.path(), &t); } else if t.exists() || std::fs::rename(e.path(), &t).is_err() { all = false; }
    }
    let _ = std::fs::remove_dir(from);
    all
}
/// Our own files: paths go to the new folder, and what is gone is not in any list any more
fn renewed(v: &mut serde_json::Value) {
    use serde_json::Value::*;
    const GONE: &str = "own:gram";
    match v {
        String(s) => *s = s.replace(r"\AntiBloat\", &format!(r"\{NEW}\")).replace("/AntiBloat/", &format!("/{NEW}/")),
        Array(l) => { l.retain(|x| x != GONE); l.iter_mut().for_each(renewed); }
        Object(o) => { o.retain(|k, _| k != GONE); o.values_mut().for_each(renewed); }
        _ => {}
    }
}

/// Our own file in place of the old program, see `stand_in`
fn stands(program: &Path) -> bool { std::fs::metadata(program.join("AntiBloat.exe")).is_ok_and(|m| m.len() < 2000) }
/// Whether the old one is still on this PC
fn there(program: &Path, data: [PathBuf; 2]) -> bool { program.exists() && !stands(program) || data.iter().any(|d| d.exists()) }

/// Before the new version is installed. Gives back what was open.
pub fn settle() -> Vec<&'static str> {
    if crate::DRY || !there(&program(), [roaming().join(OLD), local().join(OLD)]) { return vec![]; }
    let open = stop();
    let (home, data) = (roaming().join(NEW), local().join(NEW));
    // This program may have written a log already, which must not stand in the way
    let _ = std::fs::rename(home.join("log.txt"), home.join("log-new.txt"));
    for (a, b) in [(roaming().join(OLD), &home), (local().join(OLD), &data)] { if !carry(&a, b) { crate::log("not everything of AntiBloat could be moved"); } }
    for e in std::fs::read_dir(&home).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
        let Some(was) = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        let mut now = was.clone();
        renewed(&mut now);
        if now != was { let _ = std::fs::write(e.path(), now.to_string()); }
    }
    crate::config::reload();
    // It was there for one version
    let _ = std::fs::remove_dir_all(data.join(r"Browser\gram"));
    let _ = std::fs::remove_file(data.join(r"Browser\gram.txt"));
    for e in std::fs::read_dir(data.join(r"Browser\engine")).into_iter().flatten().flatten() { let _ = std::fs::remove_file(e.path().join("BloatBrowser.exe")); }
    wallpaper();
    registry();
    let links = roaming().join(r"Microsoft\Windows\Start Menu\Programs");
    for n in ["AntiBloat", "BloatBrowser", "BloatCord", "BloatGram", "BloatMusic", "BloatClip", "BloatTerm", "BloatBoard", "BloatPaint"] { let _ = std::fs::remove_file(links.join(format!("{n}.lnk"))); }
    until(3, || std::fs::remove_dir_all(program()).is_ok() || !program().exists());
    // Explorer may still hold the old library. It goes at the next sign-in.
    let left = local().join(OLD);
    if left.exists() && std::fs::remove_dir_all(&left).is_err() && !left.join("Browser").exists() { let _ = reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\RunOnce", "Hyper Desktop, old folder", &Raw::text(&format!("cmd.exe /c rmdir /s /q \"{}\"", left.display()))); }
    open
}
/// The task that keeps things switched off was made with the old path, and takes itself away when nothing lies there any more. Only an administrator can change it, so until one does (`keep::renew`) a file stands in for the program.
pub fn stand_in() {
    if crate::DRY || program().exists() || !crate::debloat::journal::old() || !crate::debloat::keep::there() { return; }
    let _ = std::fs::create_dir_all(program());
    let _ = std::fs::write(program().join("AntiBloat.exe"), "This is not a program. AntiBloat is called Hyper-Suite now. The task \"AntiBloat Keep\" looks whether something lies here, and would take itself away otherwise.\r\nIt goes by itself the next time Hyper-Suite changes something in Windows, and when Hyper-Suite is removed.\r\n");
}
/// The task knows the new path now, or the program is removed
pub fn no_stand_in() { if !crate::DRY && stands(&program()) { let _ = std::fs::remove_file(program().join("AntiBloat.exe")); let _ = std::fs::remove_dir(program()); } }
/// Windows remembers the way to the picture
fn wallpaper() {
    const KEY: &str = r"Control Panel\Desktop";
    let Some(was) = reg::string(Root::User, KEY, "WallPaper") else { return };
    let now = was.replace(r"\AntiBloat\", &format!(r"\{NEW}\"));
    if now != was && Path::new(&now).is_file() { let w = HSTRING::from(now); unsafe { let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); } }
}
fn registry() {
    let _ = reg::remove(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", OLD);
    let _ = reg::remove(Root::User, r"Software\RegisteredApplications", OLD);
    let _ = reg::remove(Root::User, r"Software\RegisteredApplications", "BloatBrowser");
    for k in [r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AntiBloat", r"Software\AntiBloat", r"Software\Classes\Applications\AntiBloat.exe", r"Software\Clients\StartMenuInternet\BloatBrowser"] { let _ = reg::remove_tree(Root::User, k); }
    // Somebody may have made it the usual program for a kind of file. Only the user can change that, so the old name stays there and starts the new program.
    let (was, now) = (program().join("AntiBloat.exe").display().to_string(), local().join("Programs").join(NEW).join("HyperDesktop.exe").display().to_string());
    let ends = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
    let chosen: Vec<String> = reg::keys(Root::User, ends).iter().filter_map(|e| reg::string(Root::User, &format!(r"{ends}\{e}\UserChoice"), "ProgId")).chain(["http", "https"].iter().filter_map(|s| reg::string(Root::User, &format!(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{s}\UserChoice"), "ProgId"))).filter(|p| p.starts_with("AntiBloat.")).collect();
    for c in ["AntiBloat.Picture", "AntiBloat.Music", "AntiBloat.Video", "AntiBloat.Page"] {
        let top = format!(r"Software\Classes\{c}");
        if !chosen.iter().any(|p| p == c) { let _ = reg::remove_tree(Root::User, &top); continue; }
        for k in [r"\shell\open\command", r"\DefaultIcon"] { let k = format!("{top}{k}"); if let Some(v) = reg::string(Root::User, &k, "") { let _ = reg::write(Root::User, &k, "", &Raw::text(&v.replace(&was, &now))); } }
    }
    for e in reg::keys(Root::User, r"Software\Classes").into_iter().filter(|k| k.starts_with('.')) {
        let (top, k) = (format!(r"Software\Classes\{e}"), format!(r"Software\Classes\{e}\OpenWithProgids"));
        for n in reg::values(Root::User, &k).into_iter().filter(|n| n.starts_with("AntiBloat.") && !chosen.contains(n)) { let _ = reg::remove(Root::User, &k, &n); reg::remove_empty(Root::User, &k, &top); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carries_everything_and_overwrites_nothing() {
        let d = std::env::temp_dir().join(format!("hyper-was-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b) = (d.join("a"), d.join("b"));
        let put = |p: PathBuf, t: &str| { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        put(a.join("settings.json"), "old"); put(a.join(r"Browser\profile\places.sqlite"), "marks"); put(a.join(r"Browser\look.json"), "old");
        assert!(carry(&a, &b) && !a.exists() && b.join(r"Browser\profile\places.sqlite").is_file(), "all at once");
        put(a.join("settings.json"), "older"); put(a.join(r"Browser\cord\cookies.sqlite"), "sign-in");
        assert!(!carry(&a, &b), "one file is there already");
        assert_eq!(std::fs::read_to_string(b.join("settings.json")).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(a.join("settings.json")).unwrap(), "older", "and it is not thrown away");
        assert!(b.join(r"Browser\cord\cookies.sqlite").is_file() && !a.join("Browser").exists() && carry(&d.join("none"), &b));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The file that stands in for the old program is not the old program: every installation would look for its things again
    #[test]
    fn knows_when_nothing_is_left() {
        let d = std::env::temp_dir().join(format!("hyper-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (program, data) = (d.join("program"), [d.join("roaming"), d.join("local")]);
        let put = |n: usize| std::fs::write(program.join("AntiBloat.exe"), vec![0; n]).unwrap();
        assert!(!there(&program, data.clone()));
        std::fs::create_dir_all(&program).unwrap();
        put(250);
        assert!(!there(&program, data.clone()));
        std::fs::create_dir_all(&data[1]).unwrap();
        assert!(there(&program, data.clone()));
        std::fs::remove_dir(&data[1]).unwrap();
        put(9000);
        assert!(there(&program, data));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn paths_and_lists_in_our_files() {
        let mut v = serde_json::json!({ "last": r"C:\Users\a\AppData\Roaming\AntiBloat\picked.jpg", "url": "file:///C:/Users/a/AntiBloat/x.png", "word": "AntiBloat", "pins": ["own:web", "own:gram", ["own:gram", 3]], "used": { "own:gram": 7, "own:cord": 2 }, "size": 1.5 });
        renewed(&mut v);
        assert_eq!(v, serde_json::json!({ "last": r"C:\Users\a\AppData\Roaming\Hyper Desktop\picked.jpg", "url": "file:///C:/Users/a/Hyper Desktop/x.png", "word": "AntiBloat", "pins": ["own:web", [3]], "used": { "own:cord": 2 }, "size": 1.5 }));
    }
}
