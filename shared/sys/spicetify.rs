//! Whether Spicetify is in Spotify, for likes, queue and lyrics on the page Music, and the way to take it out. hMusic puts it in.
use super::bridge;
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, sync::Mutex, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { /** No Spotify, or the Store version, which can't be patched */ None, /** Not installed */ Missing, /** Not applied, or removed by a Spotify update */ Lost, /** Applied, but without our extension */ Plain, On }

fn var(k: &str) -> PathBuf { PathBuf::from(std::env::var_os(k).unwrap_or_default()) }
pub fn folder() -> PathBuf { var("APPDATA").join("spicetify") }
fn config() -> PathBuf { var("APPDATA").join("spicetify").join("config-xpui.ini") }
/// INI value
fn setting(text: &str, key: &str) -> Option<String> { text.lines().filter_map(|l| l.split_once('=')).find(|l| l.0.trim() == key).map(|l| l.1.trim().to_string()).filter(|v| !v.is_empty()) }
pub fn spotify() -> Option<PathBuf> {
    let own = std::fs::read_to_string(config()).ok().and_then(|t| setting(&t, "spotify_path")).map(PathBuf::from);
    [own, Some(var("APPDATA").join("Spotify"))].into_iter().flatten().find(|d| d.join("Spotify.exe").is_file())
}
fn tool() -> Option<PathBuf> { [var("LOCALAPPDATA").join(r"spicetify\spicetify.exe"), var("LOCALAPPDATA").join(r"Microsoft\WinGet\Links\spicetify.exe")].into_iter().find(|p| p.is_file()) }
/// Checks files only
pub fn state() -> State {
    let Some(s) = spotify() else { return State::None };
    if tool().is_none() { return State::Missing; }
    of(&s.join("Apps"), &bridge::extension())
}
fn of(apps: &Path, extension: &str) -> State {
    // Spotify prefers the packed xpui.spa
    if apps.join("xpui.spa").exists() || !apps.join("xpui").join("index.html").exists() { return State::Lost; }
    if std::fs::read_to_string(apps.join(r"xpui\extensions\antibloat.js")).is_ok_and(|t| t == extension) { State::On } else { State::Plain }
}

/// Updates our extension in place, Spotify loads it on its next start
pub fn renew() {
    if crate::DRY || crate::config::cfg().spotify.is_none() { return; }
    let new = bridge::extension();
    let places = [spotify().map(|d| d.join(r"Apps\xpui\extensions\antibloat.js")), config().parent().map(|d| d.join(r"Extensions\antibloat.js"))];
    for f in places.into_iter().flatten() { if std::fs::read_to_string(&f).is_ok_and(|t| replaces(&t, &new)) && std::fs::write(&f, &new).is_err() { crate::log("the extension in Spotify could not be renewed"); } }
}
/// Same first line, different content
fn replaces(old: &str, new: &str) -> bool { let first = |t: &str| t.lines().next().unwrap_or("").to_string(); old != new && !old.is_empty() && first(old) == first(new) }

/// Current step for the UI, and the last result
static STEP: Mutex<(Option<&'static str>, Option<Result<(), String>>)> = Mutex::new((None, None));
pub fn step() -> (Option<&'static str>, Option<Result<(), String>>) { STEP.lock().map(|s| s.clone()).unwrap_or_default() }
fn note() -> PathBuf { crate::config::home().join("spotify-step.txt") }
fn set(s: Option<&'static str>, end: Option<Result<(), String>>) {
    // For the settings process
    let _ = std::fs::write(note(), match (&s, &end) { (Some(s), _) => format!("{s}\u{2026}"), (_, Some(Err(e))) => format!("!{e}"), _ => String::new() });
    if let Ok(mut n) = STEP.lock() { *n = (s, end); }
}
/// Status of the other process, ignored when old
pub fn told() -> Option<Result<String, String>> {
    let new = std::fs::metadata(note()).ok()?.modified().ok()?.elapsed().ok()?.as_secs() < 240;
    let t = std::fs::read_to_string(note()).ok().filter(|t| new && !t.is_empty())?;
    Some(t.strip_prefix('!').map(|e| Err(e.to_string())).unwrap_or(Ok(t.clone())))
}

fn run(exe: &Path, args: &[&str], most: u64) -> Result<String, String> {
    // Output goes to a file, a full pipe would block it
    let out = std::env::temp_dir().join("hyper-spicetify.txt");
    let f = std::fs::File::create(&out).map_err(|e| e.to_string())?;
    let mut c = Command::new(exe).args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(f.try_clone().map_err(|e| e.to_string())?).stderr(f).spawn().map_err(|e| e.to_string())?;
    let t = Instant::now();
    let ok = loop {
        if let Some(s) = c.try_wait().map_err(|e| e.to_string())? { break s.success(); }
        if t.elapsed().as_secs() > most { let _ = c.kill(); let _ = c.wait(); return Err("It took too long".into()); }
        std::thread::sleep(Duration::from_millis(150));
    };
    let said = plain(&std::fs::read_to_string(&out).unwrap_or_default());
    let _ = std::fs::remove_file(&out);
    crate::log(&format!("spicetify {}: {} {}", args.join(" "), if ok { "done" } else { "failed" }, said.replace(&*var("USERPROFILE").to_string_lossy(), "~").chars().rev().take(400).collect::<String>().chars().rev().collect::<String>()));
    if ok { Ok(said) } else { Err(said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Spicetify stopped").trim().chars().take(160).collect()) }
}
/// Strips ANSI colours
fn plain(s: &str) -> String { let mut o = String::new(); let mut c = s.chars(); while let Some(x) = c.next() { if x == '\u{1B}' { for y in c.by_ref() { if y.is_ascii_alphabetic() { break; } } } else if x != '\r' { o.push(x); } } o.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n") }

fn close_spotify() { let _ = Command::new(super::system("taskkill.exe")).args(["/F", "/IM", "Spotify.exe"]).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).status(); std::thread::sleep(Duration::from_millis(900)); }
fn start_spotify(dir: &Path) { super::start(&dir.join("Spotify.exe").to_string_lossy(), ""); }
/// The original files of Spotify, kept by versions before 1.0.0
fn store() -> PathBuf { crate::config::home().join("spotify") }
/// Uses our backup if Spicetify can't restore
fn back(dir: &Path) {
    close_spotify();
    if let Some(t) = tool() { let _ = run(&t, &["-n", "restore"], 90); }
    let apps = dir.join("Apps");
    if !apps.join("xpui.spa").exists() && store().join("xpui.spa").exists() && std::fs::copy(store().join("xpui.spa"), apps.join("xpui.spa")).is_ok() && std::fs::remove_dir_all(apps.join("xpui")).is_err() { crate::log("spicetify: the old pages of Spotify are still there, but it uses its own"); }
}
pub fn take_out(tell: impl Fn() + Send + 'static) {
    if crate::DRY || STEP.lock().is_ok_and(|s| s.0.is_some()) { return; }
    let say = move |s: Option<&'static str>, end| { set(s, end); tell(); };
    std::thread::spawn(move || { say(Some("Removing it"), None); if let Some(d) = spotify() { back(&d); start_spotify(&d); } say(None, Some(Ok(()))); });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_what_an_update_did() {
        let d = std::env::temp_dir().join(format!("hyper-spotify-{}", std::process::id()));
        std::fs::create_dir_all(d.join(r"xpui\extensions")).unwrap();
        assert_eq!(of(&d, "x"), State::Lost);
        std::fs::write(d.join(r"xpui\index.html"), "").unwrap();
        assert_eq!(of(&d, "x"), State::Plain);
        std::fs::write(d.join(r"xpui\extensions\antibloat.js"), "x").unwrap();
        assert_eq!(of(&d, "x"), State::On);
        // Another key, or a new version of ours
        assert_eq!(of(&d, "y"), State::Plain);
        // Spotify has updated itself: its own pages are back beside the changed ones
        std::fs::write(d.join("xpui.spa"), "").unwrap();
        assert_eq!(of(&d, "x"), State::Lost);
        std::fs::remove_dir_all(d).unwrap();
        println!("this PC: {:?}", state());
    }
    #[test]
    fn reads_its_settings() {
        let t = "[Setting]\nspotify_path           = C:\\Spotify\ncolor_scheme           = \n[AdditionalOptions]\nextensions            = a.js|antibloat.js\n";
        assert_eq!((setting(t, "spotify_path").as_deref(), setting(t, "color_scheme"), setting(t, "extensions").as_deref()), (Some("C:\\Spotify"), None, Some("a.js|antibloat.js")));
        assert!(replaces("// ours\nold", "// ours\nnew") && !replaces("// ours\nnew", "// ours\nnew") && !replaces("// theirs\nold", "// ours\nnew") && !replaces("", "\nnew"));
        assert_eq!(plain("\u{1B}[32msuccess\u{1B}[0m  Done\r\n\r\n x "), "success  Done\nx");
    }
}
