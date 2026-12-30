//! Installs and repairs Spicetify. Rolls back if Spotify doesn't start properly afterwards.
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

const NEWEST: &str = "https://api.github.com/repos/spicetify/cli/releases/latest";
/// "v2.46.7", as GitHub and the tool itself say it
fn number(s: &str) -> Option<String> { let n = s.trim().trim_start_matches('v'); (n.split('.').count() == 3 && n.split('.').all(|p| (1..6).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))).then(|| n.to_string()) }
fn version() -> Option<String> { let o = Command::new(tool()?).arg("-v").creation_flags(0x0800_0000).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; plain(&String::from_utf8_lossy(&o.stdout)).lines().find_map(number) }
/// What is installed, and the newest version if that is a newer one
pub fn look() -> Result<(String, Option<String>), String> {
    if crate::DRY { return Err("not in a test".into()); }
    let have = version().ok_or("Spicetify is not on this PC")?;
    let t = super::net::get(NEWEST, &["api.github.com"], 1 << 20)?;
    let new = serde_json::from_slice::<serde_json::Value>(&t).ok().and_then(|v| number(v["tag_name"].as_str()?)).ok_or("GitHub said something else than expected")?;
    let more = super::fresh::newer(&new, &have);
    Ok((have, more.then_some(new)))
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
    let out = std::env::temp_dir().join("antibloat-spicetify.txt");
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
    crate::log(&format!("spicetify {}: {} {}", args.join(" "), if ok { "done" } else { "failed" }, said.chars().rev().take(400).collect::<String>().chars().rev().collect::<String>()));
    if ok { Ok(said) } else { Err(said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Spicetify stopped").trim().chars().take(160).collect()) }
}
/// Strips ANSI colours
fn plain(s: &str) -> String { let mut o = String::new(); let mut c = s.chars(); while let Some(x) = c.next() { if x == '\u{1B}' { for y in c.by_ref() { if y.is_ascii_alphabetic() { break; } } } else if x != '\r' { o.push(x); } } o.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n") }

fn close_spotify() { let _ = Command::new("taskkill.exe").args(["/F", "/IM", "Spotify.exe"]).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).status(); std::thread::sleep(Duration::from_millis(900)); }
fn start_spotify(dir: &Path) { super::start(&dir.join("Spotify.exe").to_string_lossy(), ""); }
/// The extension connected and saw Spotify's main view
fn comes_up(most: u64) -> bool { let t = Instant::now(); while t.elapsed().as_secs() < most { let l = bridge::now(); if l.on && l.shown { return true; } std::thread::sleep(Duration::from_millis(300)); } false }

/// Install and apply. About 30 s, restarts Spotify. `tell` on every step.
/// `plays`: resume playback afterwards
pub fn put_in(plays: bool, tell: impl Fn() + Send + 'static) {
    if crate::DRY || STEP.lock().is_ok_and(|s| s.0.is_some()) { return; }
    let say = move |s: Option<&'static str>, end: Option<Result<(), String>>| { set(s, end); tell(); };
    std::thread::spawn(move || {
        say(Some("Getting ready"), None);
        let r = all(&|s| say(Some(s), None));
        if let Err(e) = &r { crate::log(&format!("spicetify: {e}")); }
        if plays && r.is_ok() { std::thread::sleep(Duration::from_millis(1500)); bridge::play(); }
        say(None, Some(r));
    });
}
fn all(say: &dyn Fn(&'static str)) -> Result<(), String> {
    let dir = spotify().ok_or("Spotify from spotify.com is not on this PC")?;
    if tool().is_none() {
        say("Installing Spicetify");
        run(Path::new("winget.exe"), &["install", "--id", "Spicetify.Spicetify", "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"], 180)?;
    } else {
        say("Updating Spicetify");
        // Offline: use the installed version
        let _ = run(&tool().unwrap(), &["update"], 120);
    }
    let tool = tool().ok_or("Spicetify was not installed")?;
    let apps = dir.join("Apps");
    // Creates its config
    if !config().exists() { let _ = run(&tool, &["config"], 30); }
    say("Keeping a copy of Spotify");
    keep(&apps)?;
    let ext = config().parent().unwrap().join("Extensions");
    std::fs::create_dir_all(&ext).and_then(|_| std::fs::write(ext.join("antibloat.js"), bridge::extension())).map_err(|e| e.to_string())?;
    let now = |k: &str| std::fs::read_to_string(config()).ok().and_then(|t| setting(&t, k)).unwrap_or_default();
    if !now("extensions").split('|').any(|e| e == "antibloat.js") { run(&tool, &["config", "extensions", "antibloat.js"], 30)?; }
    let apply = || { close_spotify(); if apps.join("xpui.spa").exists() || !apps.join("xpui").exists() { run(&tool, &["-n", "backup", "apply"], 180) } else { run(&tool, &["-n", "restore", "backup", "apply"], 180) } };
    say("Changing Spotify");
    let mut r = apply().map(|_| ());
    if r.is_ok() {
        say("Starting Spotify");
        start_spotify(&dir);
        if comes_up(50) { return Ok(()); }
        // experimental_features leaves a black window on some versions
        if now("experimental_features") == "1" {
            say("Trying once more, more carefully");
            run(&tool, &["config", "experimental_features", "0"], 30)?;
            r = apply().map(|_| ());
            if r.is_ok() { start_spotify(&dir); if comes_up(50) { return Ok(()); } }
        }
        if r.is_ok() { r = Err("This version of Spotify is too new for Spicetify".into()); }
    }
    say("Taking it back");
    back(&dir);
    start_spotify(&dir);
    r.map_err(|e| format!("{e}. Spotify is as it was"))
}
fn store() -> PathBuf { crate::config::home().join("spotify") }
/// Backup of the original .spa files
fn keep(apps: &Path) -> Result<(), String> {
    if !apps.join("xpui.spa").exists() { return Ok(()); }
    let _ = std::fs::create_dir_all(store());
    for f in ["xpui.spa", "login.spa"] { if apps.join(f).exists() { std::fs::copy(apps.join(f), store().join(f)).map_err(|e| format!("No copy of Spotify could be made: {e}"))?; } }
    Ok(())
}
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
    std::thread::spawn(move || { say(Some("Taking it out"), None); if let Some(d) = spotify() { back(&d); start_spotify(&d); } say(None, Some(Ok(()))); });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_what_an_update_did() {
        let d = std::env::temp_dir().join(format!("antibloat-spotify-{}", std::process::id()));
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
        assert_eq!(["2.46.7", " v2.50.0\r", "2.46", "v2.46.x", "", "2..7", "Dev"].map(number), [Some("2.46.7".into()), Some("2.50.0".into()), None, None, None, None, None]);
        assert_eq!(plain("\u{1B}[32msuccess\u{1B}[0m  Done\r\n\r\n x "), "success  Done\nx");
    }
}
