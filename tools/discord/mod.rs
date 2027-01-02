//! hCord: Discord's own desktop program as a client of its own, usually the native one, see `native.rs`. What stands in this file is the other one, on the program most people have: loaded from Discord, with its own profile, without its updater, and with our part in front (`inside`): colours, no reports, stereo for the own voice, and plugins if they are there (`plugins`, a project of its own).
//! A Discord that is installed is not touched and not needed. Nothing here reads a message or a sign-in, and nothing of Discord is part of Hyper.
mod load;
mod native;
mod ours;
mod stereo;

use crate::{config::cfg, fox::{self, brand::Brand}, sys::reg::{self, Raw, Root}, ui::ask};
pub use {load::List, native::{use_it, wanted as native}};
use std::{collections::BTreeSet, io::{Error, Result}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use windows::Win32::{Foundation::{CloseHandle, HWND}, System::{ProcessStatus::K32EmptyWorkingSet, Threading::*}};

// All files of `inside`: name and content
include!(concat!(env!("OUT_DIR"), "/discord.rs"));

const PROGRAM: Brand = Brand { from: "Discord.exe", to: "hCord.exe", name: "hCord", rights: "Made from Discord's program on this PC. Not made or endorsed by Discord." };
const ICON: &[u8] = include_bytes!("inside/cord.ico");
/// Where Windows looks up who a notification is from
const NAMED: &str = r"Software\Classes\AppUserModelId\Hyper.Cord";
/// Who hears a press on a notification, the same number as in `index.js`
const HEARS: &str = "{6E0B7C52-3D1F-4B0A-9C7E-1F5A2D84C3B6}";

fn no(s: impl Into<String>) -> Error { Error::other(s.into()) }
/// The newest version, asked at Discord
pub fn newest() -> std::result::Result<List, String> { if native::wanted() { native::newest() } else { load::newest() } }
/// Loads a version and makes it the one in use. `on` hears how much of how much is there.
pub fn load(l: &List, on: &dyn Fn(usize, usize)) -> Result<()> { if native::wanted() { native::load(l, on) } else { load::load(l, on) } }
/// What loading it takes, for the question before
pub fn size() -> &'static str { if native::wanted() { "230 MB to download, 680 MB on the disk" } else { "180 MB to download, 430 MB on the disk" } }
/// What the user has chosen for hCord
fn wishes() -> serde_json::Value { std::fs::read(home().join("hcord.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(serde_json::Value::is_object).unwrap_or_else(|| serde_json::json!({})) }
/// The part that came along with the download of Hyper-Suite is put in its place
pub fn bring(program: &Path) { if let Err(e) = ours::bring(program) { crate::log(&format!("cord: the part that came along could not be put in its place: {e}")); } }
/// The program, the profile (`data`) and the wishes (`hcord.json`)
pub fn home() -> PathBuf { if crate::DRY { let mut h = fox::home().into_os_string(); h.push("-cord"); h.into() } else { fox::home().with_file_name("Cord") } }
fn engines() -> PathBuf { home().join("engine") }
/// "1.0.9275.14": Discord's version, and how often its parts were renewed since
fn good(v: &str) -> bool { v.split('.').count() == 4 && v.split('.').all(|p| (1..7).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())) }
fn newer(a: &str, b: &str) -> bool { let n = |v: &str| v.split('.').map(|p| p.parse().unwrap_or(0)).collect::<Vec<u32>>(); n(a) > n(b) }
/// The version in use and its folder
pub fn engine() -> Option<(String, PathBuf)> { if native::wanted() { return native::engine(); } let v = std::fs::read_to_string(home().join("engine.txt")).ok()?.trim().to_string(); let d = engines().join(&v); (good(&v) && d.join(PROGRAM.to).is_file()).then_some((v, d)) }
/// Whether a path in lower case belongs to it
pub fn ours(path: &str) -> bool { [r"\hyper desktop\cord\engine\", r"\hyper desktop\cord\native\engine\"].iter().any(|d| path.contains(d)) }
/// Windows lets nobody write into a program that runs
fn runs(d: &Path) -> bool { std::fs::OpenOptions::new().write(true).open(d.join(PROGRAM.to)).is_err() }
/// Whether newer versions are looked for. The user is asked before the first one is loaded.
pub fn want_newer(on: bool) -> Result<()> { std::fs::create_dir_all(home())?; std::fs::write(home().join("updates.txt"), if on { "on" } else { "off" }) }

/// `--cord [--start-minimized]`, `--cord renew`: only looks for a newer version, `--cord forget`: signs out, after a question, `--cord rest <process>`: see `rest`
pub fn run(args: &[String]) {
    match args.first().map(String::as_str) { Some("renew") => { unsafe { let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); } return renew(); } Some("forget") => return forget(), Some("rest") => { rest(args.get(1).and_then(|p| p.parse().ok()).unwrap_or(0)); return; } _ => {} }
    // Opened from the unpacked folder, without installing
    if let Ok(me) = std::env::current_exe() { bring(&me); }
    if engine().is_none() || native::wanted() && !ours::there() { return crate::web::load_for_cord(None); }
    match start(args.iter().any(|a| a == "--start-minimized")) { Ok(()) => crate::sys::ourselves("--cord renew"), Err(e) => { crate::log(&format!("cord: {e}")); crate::web::load_for_cord(Some(e.to_string())); } }
}
/// Starts it, or shows the one that runs
pub fn start(quiet: bool) -> Result<()> {
    if native::wanted() { return native::start(quiet); }
    let (v, d) = engine().ok_or_else(|| no("The program of Discord is missing"))?;
    let wishes = home().join("hcord.json");
    // What was chosen while hCord was a window of the browser
    let mut now = self::wishes();
    if now.get("design").is_none() { let c = &cfg().cord; for (n, v) in [("place", c.place.clone().into()), ("design", c.design.into()), ("unseen", c.unseen.into()), ("stereo", c.stereo.into())] { now[n] = v; } std::fs::write(wishes, now.to_string())?; }
    if !runs(&d) {
        put(&d)?;
        for e in std::fs::read_dir(engines())?.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != "new" && newer(&v, &n) { let _ = std::fs::remove_dir_all(e.path()); } }
    }
    look();
    if !crate::DRY { for (n, t) in [("DisplayName", PROGRAM.name.to_string()), ("IconUri", d.join(r"resources\app.asar\cord.ico").display().to_string()), ("CustomActivator", HEARS.to_string())] { let _ = reg::write(Root::User, NAMED, n, &Raw::text(&t)); } }
    let mut c = bare(&d);
    if quiet { c.arg("--start-minimized"); }
    c.spawn().map(|_| ())
}
/// Settings of somebody else that could put code into it or lead it to another folder
fn foreign(name: &str) -> bool { let n = name.to_uppercase(); ["ELECTRON_", "NODE_", "DISCORD_", "EQUICORD_", "VENCORD_", "HYPER_STEREO"].iter().any(|b| n.starts_with(b)) }
/// Its parts find each other only from its own folder
fn bare(d: &Path) -> Command {
    let mut c = Command::new(d.join(PROGRAM.to));
    c.current_dir(d).creation_flags(CREATE_NO_WINDOW.0);
    for (n, _) in std::env::vars_os() { if foreign(&n.to_string_lossy()) { c.env_remove(&n); } }
    c
}
/// Puts our part in, and takes out what is not ours in front of Discord. Done before every start.
fn put(d: &Path) -> Result<()> {
    let (app, parts) = (d.join(r"resources\app.asar"), d.join(r"resources\standalone_modules"));
    let voice = parts.join("discord_voice");
    for n in load::WITHOUT { let _ = std::fs::remove_dir_all(parts.join(n)); }
    // It would become a service of Windows that an installed Discord has as well
    let _ = std::fs::remove_file(parts.join(r"discord_utils\DiscordSystemHelper.exe"));
    std::fs::create_dir_all(&app)?;
    let mut mine = BTreeSet::new();
    for (n, b) in INSIDE {
        let f = if *n == "voice.js" { if !voice.is_dir() { continue; } voice.join("index.js") } else { mine.insert(n.to_string()); app.join(n) };
        if std::fs::read(&f).ok().as_deref() != Some(*b) { std::fs::write(f, b)?; }
    }
    for e in std::fs::read_dir(&app)?.flatten() { if !mine.contains(&*e.file_name().to_string_lossy()) { let p = e.path(); let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; } }
    Ok(())
}
/// The colours of Hyper, and where its program lies. One that runs looks at the file by itself.
pub fn look() {
    if !home().exists() { return; }
    native::look();
    let mut l = fox::colours();
    l["program"] = std::env::current_exe().unwrap_or_default().to_string_lossy().into();
    let (s, f) = (l.to_string(), home().join("look.json"));
    if !std::fs::read_to_string(&f).is_ok_and(|o| o == s) { let _ = std::fs::write(f, s); }
}
/// At most every 20 hours, beside everything: Discord closes holes in its program as well. The next start uses the new one.
fn renew() {
    let (note, wanted) = (home().join("asked.txt"), std::fs::read_to_string(home().join("updates.txt")).is_ok_and(|s| s.trim() == "on"));
    if !wanted || std::fs::metadata(&note).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 20 * 3600) || !crate::first("Hyper.hCord.Renew") { return; }
    let Some((have, _)) = engine() else { return };
    if native::wanted() && let Err(e) = ours::load(&|_, _| {}) { crate::log(&format!("cord, newest part of ours: {e}")); }
    match newest() {
        Ok(l) => { let _ = std::fs::write(&note, ""); if newer(&l.v, &have) && !native::given_up(&l.v) { match load(&l, &|_, _| {}) { Ok(()) => crate::log(&format!("cord: {} is there, it was {have}", l.v)), Err(e) => crate::log(&format!("cord: {}: {e}", l.v)) } } }
        Err(e) => crate::log(&format!("cord, newest version: {e}")),
    }
}
/// Nobody sees an hCord that is minimized or only an icon, so Windows gets its memory back. Nothing is lost: what is used again comes back page by page. Says how many of its processes that were.
fn rest(id: u32) -> usize {
    let program = PathBuf::from(crate::sys::windows::path_of(id));
    if !program.file_name().is_some_and(|n| n.eq_ignore_ascii_case(PROGRAM.to)) { return 0; }
    let Some(dir) = program.parent() else { return 0 };
    crate::was::alive(&[dir.to_path_buf()]).into_iter().filter(|p| unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, *p).is_ok_and(|h| { let done = K32EmptyWorkingSet(h).as_bool(); let _ = CloseHandle(h); done }) }).count()
}
/// Ends the one that runs. `false`: it did not go.
fn quit() -> bool {
    if native::wanted() { return native::quit(); }
    let Some((_, d)) = engine() else { return true };
    if !runs(&d) { return true; }
    let _ = bare(&d).arg("--hyper-quit").status();
    crate::was::until(15, || !runs(&d))
}
/// Asked for by the menu of its icon
fn forget() {
    let nobody = HWND::default();
    if !ask::sure(nobody, "Sign out of Discord here?", "Everything hCord has kept on this PC is erased, also the settings of its plugins. Your account and your messages stay as they are.", "Sign out") || crate::DRY { return; }
    if !quit() { return ask::tell(nobody, "hCord is still running", "Nothing was erased. Quit hCord from its icon near the clock, and try it again."); }
    if let Err(e) = std::fs::remove_dir_all(if native::wanted() { native::profile() } else { home().join("data") }) { crate::log(&format!("cord: {e}")); return ask::tell(nobody, "Not everything could be erased", &format!("Windows says: {e}")); }
    if let Err(e) = start(false) { crate::log(&format!("cord: {e}")); }
}
/// Where programs name what Windows should call when they crash
const CRASHES: &str = r"Software\Microsoft\Windows\Windows Error Reporting\RuntimeExceptionHelperModules";
/// Whether the file `p` lies somewhere in the folder `d`
fn inside(p: &str, d: &Path) -> bool { p.to_lowercase().strip_prefix(&d.to_string_lossy().to_lowercase()).is_some_and(|r| r.starts_with('\\')) }
/// Hyper is uninstalled. The sign-in stays with what the user has saved.
pub fn leave() {
    if crate::DRY { return; }
    quit();
    native::leave();
    for n in ["engine", "plugins"] { let _ = std::fs::remove_dir_all(home().join(n)); }
    let _ = std::fs::remove_file(home().join("engine.txt"));
    // The other hCord names its crash library to Windows, once for every version
    for v in reg::values(Root::User, CRASHES) { if inside(&v, &home()) { let _ = reg::remove(Root::User, CRASHES, &v); } }
    for k in [NAMED.to_string(), format!(r"Software\Classes\CLSID\{HEARS}")] { let _ = reg::remove_tree(Root::User, &k); }
    for k in [r"Software\Microsoft\Windows\CurrentVersion\Run", r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"] { let _ = reg::remove(Root::User, k, PROGRAM.name); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(n: &str) -> String { String::from_utf8(INSIDE.iter().find(|f| f.0 == n).unwrap().1.to_vec()).unwrap() }
    #[test]
    fn versions_are_only_versions() {
        for (v, r) in [("1.0.9275.14", true), ("1.0.9275", false), (r"1.0.9275.14\..", false), ("..\\x.0.0.1", false), ("", false), ("1.0..4", false)] { assert_eq!(good(v), r, "{v}"); }
        assert!(newer("1.0.9275.15", "1.0.9275.14") && newer("1.0.9300.1", "1.0.9275.99") && !newer("1.0.9275.14", "1.0.9275.14"));
    }
    #[test]
    fn only_what_lies_in_the_folder_is_taken_out() {
        let d = Path::new(r"C:\x\Cord");
        for (p, r) in [(r"c:\X\cord\engine\1.0.9275.10\discord_wer.dll", true), (r"C:\x\Cord2\discord_wer.dll", false), (r"C:\x\Discord\discord_wer.dll", false), (r"C:\x\Cord", false)] { assert_eq!(inside(p, d), r, "{p}"); }
    }
    #[test]
    fn settings_of_others_stay_outside() { for (n, r) in [("NODE_OPTIONS", true), ("electron_run_as_node", true), ("DISCORD_USER_DATA_DIR", true), ("PATH", false), ("APPDATA", false)] { assert_eq!(foreign(n), r, "{n}"); } }
    /// Somebody else's script there would run before Discord, with all its rights
    #[test]
    fn only_our_files_stand_in_front() {
        let d = home().join("x");
        let (app, parts) = (d.join(r"resources\app.asar"), d.join(r"resources\standalone_modules"));
    let voice = parts.join("discord_voice");
    for n in load::WITHOUT { let _ = std::fs::remove_dir_all(parts.join(n)); }
    // It would become a service of Windows that an installed Discord has as well
    let _ = std::fs::remove_file(parts.join(r"discord_utils\DiscordSystemHelper.exe"));
        let rpc = d.join(r"resources\standalone_modules\discord_rpc");
        for p in [app.join("deep"), voice.clone(), rpc.clone()] { std::fs::create_dir_all(p).unwrap(); }
        for f in [app.join("evil.js"), app.join(r"deep\evil.js"), app.join("index.js"), voice.join("index.js"), voice.join("discord.js")] { std::fs::write(f, "x").unwrap(); }
        put(&d).unwrap();
        assert!(!rpc.exists());
        let mut l: Vec<String> = std::fs::read_dir(&app).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        l.sort();
        assert_eq!(l, ["cord.ico", "discord.css", "index.js", "package.json", "page.js", "sign.css"]);
        assert!(std::fs::read_to_string(app.join("index.js")).unwrap() == text("index.js") && std::fs::read_to_string(voice.join("index.js")).unwrap() == text("voice.js") && std::fs::read_to_string(voice.join("discord.js")).unwrap() == "x");
        std::fs::remove_dir_all(home()).unwrap();
    }
    /// A place in the design that nobody looks up would be left out without a word. And a style may never ask for something from outside.
    #[test]
    fn the_design_fits_its_parts() {
        let (css, page) = (text("discord.css") + &text("sign.css"), text("page.js"));
        let list = &page[page.find("const PARTS").unwrap()..page.find("const CLASS").unwrap()];
        let used: BTreeSet<&str> = css.split('@').skip(1).filter_map(|p| p.split_once('.')).map(|p| p.0).collect();
        assert!(used.len() > 30 && used.iter().all(|p| list.contains(&format!(" {p}: \""))), "{:?}", used.iter().filter(|p| !list.contains(&format!(" {p}: \""))).collect::<Vec<_>>());
        assert!(!css.contains("url(") && !css.contains("@import") && !css.contains("http"));
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }
    /// White on white, black on black: Discord's own pairs of ground and text stay pairs
    #[test]
    fn what_is_written_can_be_read() {
        let (css, js, page) = (text("discord.css"), text("index.js"), text("page.js"));
        for (name, on) in [("critical-primary", "#ffffff"), ("connected", "#ffffff"), ("primary", "var(--b-on)")] { for part in ["text", "icon"] { for now in ["default", "hover", "active"] { assert!(css.contains(&format!("--control-{name}-{part}-{now}: {on} !important")), "{name} {part} {now}"); } } }
        // Discord writes white on these in hundreds of places, so they may never be the accent, which can be white
        for name in ["background-brand", "background-feedback-notification", "blurple-50", "brand-400", "brand-430", "brand-460", "brand-500"] { assert!(css.contains(&format!("--{name}: var(--b-brand) !important")), "{name}"); }
        assert!(js.contains("const brand = deep(l.accent)") && page.contains("const BRAND ="));
        assert!(css.contains("@toggle.container:has(input:checked) > @toggle.switchIndicator rect { fill: var(--b-on)"));
    }
    /// Discord joins edge and shadow into one list, and "none" in a list takes both away from the window
    #[test]
    fn every_small_window_has_an_edge() {
        let css = text("discord.css");
        assert!(css.contains("--shadow-border: 0 0 0 1px var(--b-line)"));
        for l in css.split(';').filter(|l| l.contains("--shadow-") || l.contains("elevation-")) { assert!(!l.contains(": none"), "{l}"); }
    }
    /// Each of these has cost room or time once
    #[test]
    fn it_stays_light() {
        let (css, js, page) = (text("discord.css"), text("index.js"), text("page.js"));
        // The room for the panel is kept once, or the list of channels stops short
        assert!(css.contains("@shell.sidebarList > *, @shell.guilds > * { --custom-app-panels-height: 8px"));
        // A hint without a size makes Discord look for a place for it with every movement
        assert!(!css.contains("@hint.popoverGradientWrapper { display: none"));
        // Discord has reactions, sliders and calls twice
        assert!(page.contains("map(f => f[0])") && page.contains("letters[part].map("));
        for s in ["enable-low-end-device-mode", "--heap-growing-percent=150", r#"hyper("rest", String(process.pid))"#] { assert!(js.contains(s), "{s}"); }
    }
    /// Nothing of ours asks anybody on the internet
    #[test]
    fn nothing_is_sent_anywhere() {
        for n in ["page.js", "voice.js", "index.js"] { let js = text(n).to_lowercase(); assert!(!["fetch(", "xmlhttprequest", "websocket", "sendbeacon", "require(\"http", "token"].iter().any(|w| js.contains(w)), "{n}"); }
        assert!(text("index.js").contains(HEARS));
    }
    /// hCord and an installed Discord run side by side, and nothing opens the browser by itself
    #[test]
    fn it_keeps_to_itself() {
        let (js, page) = (text("index.js"), text("page.js"));
        assert!(js.contains("BROWSER.test(") && js.contains(r#"app.setPath("temp""#) && page.contains(r#"localStorage.setItem("BrowserHandoffStore", "false")"#) && !js.contains("setAsDefaultProtocolClient"));
        assert!(["discord_rpc", "discord_hook"].iter().all(|n| load::WITHOUT.contains(n)));
    }
    /// A number somebody else could pass in must not reach other programs
    #[test]
    fn only_hcord_is_put_to_rest() { assert_eq!((rest(std::process::id()), rest(0), rest(4)), (0, 0, 0)); }
    #[test]
    fn it_asks_before_it_erases() { forget(); assert!(ask::asked().iter().any(|t| t.contains("Sign out"))); }
}
