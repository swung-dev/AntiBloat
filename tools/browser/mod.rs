//! The engine of hBrowser: Mozilla's Gecko, the version with long support. It is loaded from Mozilla by the PC of the user, its signature is checked, what nobody needs is taken out, and our own part (folder `inside`) is put in.
//! Nothing of Mozilla is part of Hyper, and nothing of it carries Mozilla's name here.
pub(crate) mod brand;
pub(crate) mod signed;

use crate::{sys::net, ui::win};
use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::BOOL};
use std::{collections::BTreeSet, io::{Error, Result}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};

// All files of `inside`: name and content
include!(concat!(env!("OUT_DIR"), "/inside.rs"));

const VERSIONS: &str = "https://product-details.mozilla.org/1.0/firefox_versions.json";
const HOSTS: &[&str] = &["product-details.mozilla.org", "download.mozilla.org"];
#[cfg(target_arch = "x86_64")]
const SYSTEM: &str = "win64";
#[cfg(target_arch = "aarch64")]
const SYSTEM: &str = "win64-aarch64";
/// The window that sends reports about crashes, updating by itself, an AI runtime, shaders for WebGPU (which is off), and what belongs to an installed Firefox. Beginnings of names in the main folder.
const NOBODY: &[&str] = &["crashreporter", "updater", "update-settings", "maintenanceservice", "default-browser-agent", "desktop-launcher", "pingsender", "private_browsing", "nmhproxy", "onnxruntime", "mozinference", "mozwer", "microsoft.", "coremessagingxp", "marshal", "dxcompiler", "removed-files", "precomplete", "uninstall"];

/// The folder of the profile
const WEB: &str = "profile";

fn no(s: impl Into<String>) -> Error { Error::other(s.into()) }
/// With a `portable.txt` beside the program the browser lives beside it as well, on a stick for example
fn stick(d: &Path) -> Option<PathBuf> { d.join("portable.txt").is_file().then(|| d.join(r"Hyper Desktop\Browser")) }
/// Engine, profile and what is passed between the browser and Hyper
pub fn home() -> PathBuf {
    if crate::DRY { return std::env::temp_dir().join(format!("hyper-fox-{}-{}", std::process::id(), unsafe { windows::Win32::System::Threading::GetCurrentThreadId() })); }
    if let Some(h) = std::env::current_exe().ok().and_then(|e| stick(e.parent()?)) { return h; }
    PathBuf::from(std::env::var_os("HYPER_WEB").or_else(|| std::env::var_os("LOCALAPPDATA")).unwrap_or_default()).join(r"Hyper Desktop\Browser")
}
fn engines() -> PathBuf { home().join("engine") }
/// "153.9.0esr": only numbers and dots, and the ending
fn good(v: &str) -> bool { v.strip_suffix("esr").is_some_and(|n| (2..=4).contains(&n.split('.').count()) && n.split('.').all(|p| (1..5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))) }
fn number(v: &str) -> Vec<u32> { v.trim_end_matches("esr").split('.').map(|p| p.parse().unwrap_or(0)).collect() }
/// The version in use and its folder
pub fn engine() -> Option<(String, PathBuf)> { let v = std::fs::read_to_string(home().join("engine.txt")).ok()?.trim().to_string(); let d = engines().join(&v); (good(&v) && d.join("firefox.exe").is_file()).then_some((v, d)) }
/// Whether newer versions are looked for. The user is asked before the engine is loaded, and can change it in the settings of the browser. Who had it before that question was there keeps what it did.
fn newer_wanted() -> bool { std::fs::read_to_string(home().join("updates.txt")).map_or(true, |s| s.trim() != "off") }
pub fn want_newer(on: bool) -> Result<()> { std::fs::create_dir_all(home())?; std::fs::write(home().join("updates.txt"), if on { "on" } else { "off" }) }
/// Whether a path in lower case belongs to it
pub fn ours(path: &str) -> bool { path.contains(r"\hyper desktop\browser\engine\") }

/// The newest version, asked at Mozilla
pub fn newest() -> std::result::Result<String, String> {
    let b = net::get(VERSIONS, HOSTS, 1 << 20)?;
    let v = serde_json::from_slice::<serde_json::Value>(&b).ok().and_then(|v| v["FIREFOX_ESR"].as_str().map(String::from)).filter(|v| good(v));
    v.ok_or_else(|| "Mozilla said something else than expected".into())
}
/// Loads a version and makes it the one in use. `on` hears how much of how much is there.
pub fn load(v: &str, on: &dyn Fn(usize, usize)) -> Result<()> {
    if !good(v) { return Err(no("no version")); }
    let (new, to) = (engines().join("new"), engines().join(v));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let r = (|| {
        let whole = std::cell::Cell::new(true);
        let b = net::fetch(&format!("https://download.mozilla.org/?product=firefox-{v}-ssl&os={SYSTEM}&lang=en-US"), HOSTS, 200 << 20, &|a, b| { whole.set(b == 0 || a == b); on(a, b); }).map_err(no)?;
        if !whole.get() { return Err(no("The download was cut off")); }
        let setup = new.join("setup.exe");
        std::fs::write(&setup, b)?;
        // Nothing runs that Mozilla has not signed
        if !signed::by(&setup, "Mozilla Corporation") { return Err(no("What arrived is not signed by Mozilla, so it was thrown away")); }
        let s = Command::new(&setup).raw_arg(format!("/ExtractDir={}", new.join("x").display())).creation_flags(0x0800_0000).status()?;
        let core = new.join("x").join("core");
        if !s.success() || !signed::by(&core.join("firefox.exe"), "Mozilla Corporation") || !signed::by(&core.join("xul.dll"), "Mozilla Corporation") { return Err(no("The engine could not be unpacked")); }
        // An older one is signed as well, and its holes are known
        let was = std::fs::read_to_string(home().join("engine.txt")).ok().filter(|w| good(w.trim())).map(|w| { let w = w.trim().to_string(); built(&engines().join(&w)).unwrap_or((number(&w), String::new())) });
        fits(built(&core), v, was).map_err(no)?;
        trim(&core)?;
        put(&core)?;
        brand::make(&brand::WEB, &core, v, ICON)?;
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&core, &to)?;
        std::fs::write(home().join("engine.txt"), v)
    })();
    let _ = std::fs::remove_dir_all(&new);
    r
}
/// Version and moment of an engine, as it says itself: "153.9.0" and "20261202012535"
type Built = (Vec<u32>, String);
fn built(d: &Path) -> Option<Built> { let t = std::fs::read_to_string(d.join("application.ini")).ok()?; let of = |k: &str| t.lines().find_map(|l| Some(l.strip_prefix(k)?.trim().to_string())); Some((number(&of("Version=")?), of("BuildID=").filter(|b| b.len() == 14 && b.bytes().all(|c| c.is_ascii_digit()))?)) }
/// What arrived is what was asked for, and not older than what was here
fn fits(new: Option<Built>, v: &str, was: Option<Built>) -> std::result::Result<(), &'static str> {
    let Some(new) = new.filter(|n| n.0 == number(v)) else { return Err("What arrived is another version than the one asked for, so it was thrown away") };
    if was.is_some_and(|w| w > new) { return Err("What arrived is older than what was here, so it was thrown away") }
    Ok(())
}
fn trim(d: &Path) -> Result<()> { for e in std::fs::read_dir(d)?.flatten() { let n = e.file_name().to_string_lossy().to_lowercase(); if NOBODY.iter().any(|b| n.starts_with(b)) { if e.path().is_dir() { std::fs::remove_dir_all(e.path())?; } else { std::fs::remove_file(e.path())?; } } } Ok(()) }
const ICON: &[u8] = include_bytes!("inside/web.ico");
/// Our program, or Mozilla's own if ours could not be made
fn program(d: &Path) -> PathBuf { let p = d.join(brand::NAME); if p.is_file() { p } else { d.join("firefox.exe") } }
/// Where a file of ours belongs in the engine
fn place(n: &str) -> String { match n { "bloat.cfg" => n.into(), "bloat.js" => format!(r"defaults\pref\{n}"), "policies.json" => format!(r"distribution\{n}"), _ => format!(r"bloat\{}", n.replace('/', r"\")) } }
/// Puts our part in, and takes out what is not ours in the places where something could be slipped in. Done before every start.
pub fn put(d: &Path) -> Result<()> {
    let mut mine: BTreeSet<PathBuf> = [d.join(r"defaults\pref\channel-prefs.js")].into();
    for (n, b) in INSIDE {
        let f = d.join(place(n));
        if std::fs::read(&f).ok().as_deref() != Some(*b) { if let Some(p) = f.parent() { std::fs::create_dir_all(p)?; } std::fs::write(&f, b)?; }
        mine.insert(f);
    }
    fn clean(d: &Path, mine: &BTreeSet<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { clean(&p, mine); let _ = std::fs::remove_dir(&p); } else if !mine.contains(&p) { let _ = std::fs::remove_file(&p); } } }
    for n in ["bloat", "defaults", "distribution"] { clean(&d.join(n), &mine); }
    Ok(())
}

/// What may be handed to the browser: an address or a file, never something it could take for an option
pub fn address(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('"');
    let low = s.to_lowercase();
    let safe = |s: &str| s.chars().map(|c| match c { '"' => "%22".into(), ' ' => "%20".into(), '<' => "%3C".into(), '>' => "%3E".into(), c if c.is_control() => String::new(), c => c.to_string() }).collect::<String>();
    if ["http://", "https://", "file:///"].iter().any(|p| low.starts_with(p)) { return Some(safe(s)); }
    let p = Path::new(s);
    if s.is_empty() || !p.is_absolute() || !p.exists() { return None; }
    let p = s.replace('\\', "/").replace('%', "%25").replace('#', "%23").replace('?', "%3F");
    Some(safe(&if p.starts_with("//") { format!("file:{p}") } else { format!("file:///{p}") }))
}
/// Starts the browser, or gives the address to the one that runs
pub fn start(private: bool, url: Option<&str>) -> Result<()> {
    let mut c = prepared()?;
    if let Some(u) = url { c.arg(if private { "-private-window" } else { "-new-tab" }).arg(u); } else if private { c.arg("-private-window"); }
    c.spawn().map(|_| ())
}
/// The browser asks what it should clear. It is started for that if it does not run.
pub fn clear() -> Result<()> { prepared()?.args(["-bloat", "clear"]).spawn().map(|_| ()) }
fn prepared() -> Result<Command> {
    let (v, d) = engine().ok_or_else(|| no("The engine is missing"))?;
    let profile = home().join(WEB);
    if !profile.exists() { std::fs::create_dir_all(&profile)?; old(); }
    ready(&v, &d);
    Ok(bare(&d, WEB))
}
/// Engines nobody uses any more
fn drop_old(v: &str) { for e in std::fs::read_dir(engines()).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != v && n != "new" && newer(v, &n) { let _ = std::fs::remove_dir_all(e.path()); } } }
/// Our part is put in new, unless something of the engine runs: half old and half new would not fit together
fn ready(v: &str, d: &Path) { if windows().is_empty() { if let Err(e) = put(d).and_then(|()| brand::make(&brand::WEB, d, v, ICON)) { crate::log(&format!("browser: {e}")); } drop_old(v); } look(); }
/// The browser is open
pub fn runs() -> bool { !windows().is_empty() }
/// All windows of the engine, also hidden ones
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if win::class_of(h) == "MozillaWindowClass" { let mut id = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut id)); (*(l.0 as *mut Vec<(HWND, u32)>)).push((h, id)); } }
        true.into()
    }
    let mut l: Vec<(HWND, u32)> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); }
    l.into_iter().filter(|w| ours(&crate::sys::windows::path_of(w.1).to_lowercase())).map(|w| w.0).collect()
}
/// Its windows are gone before the browser itself hears of it. The same again brings them back, and the browser may ask who is there first (`Acts.panic`).
pub fn panic() {
    let l = windows();
    if l.is_empty() { return; }
    for h in l { unsafe { if IsWindowVisible(h).as_bool() { let _ = ShowWindowAsync(h, SW_HIDE); } } }
    std::thread::spawn(|| if let Err(e) = tell("panic") { crate::log(&format!("browser: {e}")); });
}
/// One of the words of `words.sys.mjs` for the one that runs
fn tell(word: &str) -> Result<()> { let (_, d) = engine().ok_or_else(|| no("The engine is missing"))?; bare(&d, WEB).args(["-bloat", word]).spawn().map(|_| ()) }
/// Settings of somebody else that could switch the protection of the engine off, or have the keys of its connections written into a file
fn foreign(name: &str) -> bool { let n = name.to_uppercase(); ["MOZ_", "XRE_", "XPCOM_", "NSS_", "SSLKEYLOGFILE"].iter().any(|b| n.starts_with(b)) }
/// The engine with one of our profiles
fn bare(d: &Path, profile: &str) -> Command {
    let mut c = Command::new(program(d));
    c.arg("-profile").arg(home().join(profile)).creation_flags(0x0800_0000);
    c.current_dir(d);
    for (n, _) in std::env::vars_os() { if foreign(&n.to_string_lossy()) { c.env_remove(&n); } }
    c
}
fn newer(a: &str, b: &str) -> bool { number(a) > number(b) }
/// Once a day, beside everything: a browser without its security updates is an open door. The next start uses the new one. `now`: somebody has pressed for it.
pub fn renew(now: bool) {
    let note = home().join("asked.txt");
    if !now && !newer_wanted() { return; }
    if !now && std::fs::metadata(&note).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 20 * 3600) { return; }
    if !crate::first("Hyper.hBrowser.Renew") { return; }
    let Some((have, _)) = engine() else { return };
    match newest() {
        Ok(v) => { let _ = std::fs::write(&note, ""); if newer(&v, &have) { match load(&v, &|_, _| {}) { Ok(()) => crate::log(&format!("browser: engine {v} is there, it was {have}")), Err(e) => crate::log(&format!("browser: engine {v}: {e}")) } } }
        Err(e) => crate::log(&format!("browser, newest engine: {e}")),
    }
}

/// The colours of Hyper as the browser and hCord read them
pub(crate) fn colours() -> serde_json::Value {
    let t = crate::ui::theme().whole();
    // Colours that let something through become whole ones on the ground
    let c = |c: crate::ui::draw::Color| format!("#{:06x}", crate::ui::draw::Color(t.back.0, 1.0).mix(crate::ui::draw::Color(c.0, 1.0), c.1).0);
    serde_json::json!({ "dark": t.dark, "back": c(t.back), "card": c(t.card), "raised": c(t.raised), "line": c(t.line), "ink": c(t.strong), "quiet": c(t.ash), "accent": c(t.accent), "on": c(t.on_accent), "corner": t.corner.clamp(0.0, 16.0) as u32 })
}
/// The colours for the browser, see `look.sys.mjs`
pub fn look() {
    if !home().exists() { return; }
    // Then nothing is locked with the account of one PC, see `System.seal`
    if std::env::current_exe().ok().and_then(|e| stick(e.parent()?)).is_some() { let _ = std::fs::write(home().join("portable"), ""); } else { let _ = std::fs::remove_file(home().join("portable")); }
    let (s, f) = (colours().to_string(), home().join("look.json"));
    if std::fs::read_to_string(&f).is_ok_and(|o| o == s) || std::fs::write(f, s).is_err() || crate::DRY { return; }
    // One that runs does not look at the file by itself
    if runs() { std::thread::spawn(|| if let Err(e) = tell("look") { crate::log(&format!("browser: {e}")); }); }
}
/// A game runs: the browser unloads what nobody looks at
pub fn rest(on: bool) { let f = home().join("rest"); if on { if home().exists() { let _ = std::fs::write(f, ""); } } else { let _ = std::fs::remove_file(f); } }

/// What the first hBrowser kept, which ran on the engine of Edge. The browser takes it over at its first start (`bring.sys.mjs`).
fn old() {
    let was = home().with_file_name("Web");
    let read = |n: &str| std::fs::read(was.join(n)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
    let (marks, past, tabs) = (read("bookmarks.json"), read("history.json"), read("tabs.json"));
    let tabs: Vec<_> = tabs["tabs"].as_array().into_iter().flatten().filter_map(|t| Some(serde_json::json!({ "url": t[0].as_str()?, "title": t[1].as_str()? }))).collect();
    let none = |v: &serde_json::Value| v.as_array().is_none_or(Vec::is_empty);
    if none(&marks) && none(&past) && tabs.is_empty() { let _ = std::fs::remove_dir_all(was); return; }
    if std::fs::write(home().join("old.json"), serde_json::json!({ "marks": marks, "past": past, "tabs": tabs }).to_string()).is_ok() { let _ = std::fs::remove_dir_all(was); }
}
/// Hyper is uninstalled. The profile with bookmarks and passwords stays, it belongs to the user.
pub fn leave() { if !crate::DRY { let _ = std::fs::remove_dir_all(engines()); let _ = std::fs::remove_file(home().join("engine.txt")); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_addresses_reach_the_browser() {
        for (s, r) in [("https://a.example/x y\"z", Some("https://a.example/x%20y%22z")), ("HTTP://a", Some("HTTP://a")), ("-P", None), ("/profilemanager", None), ("javascript:alert(1)", None), ("chrome://bloat/content/settings.html", None), ("about:config", None), ("data:text/html,x", None), ("", None), ("-new-tab https://a", None), (r"C:\nothing here.html", None), ("ftp://x", None)] { assert_eq!(address(s).as_deref(), r, "{s}"); }
        let d = std::env::temp_dir().join(format!("hyper 100% #{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a b.html");
        std::fs::write(&f, "").unwrap();
        let u = address(&f.to_string_lossy()).unwrap();
        assert!(u.starts_with("file:///") && u.contains("100%25%20%23") && u.ends_with("/a%20b.html"), "{u}");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn portable_only_with_its_file() {
        let d = std::env::temp_dir().join(format!("hyper-stick-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(stick(&d), None);
        std::fs::write(d.join("portable.txt"), "").unwrap();
        assert!(stick(&d).is_some_and(|h| h.starts_with(&d) && ours(&h.join(r"engine\153.9.0esr\firefox.exe").to_string_lossy().to_lowercase())));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn versions_are_only_versions() {
        for (v, r) in [("153.9.0esr", true), ("140.10esr", true), ("162.0.2", false), (r"..\..\xesr", false), ("esr", false), ("1.2.3.4.5esr", false), ("153.9.0esr&os=x", false)] { assert_eq!(good(v), r, "{v}"); }
        assert!(newer("153.10.0esr", "153.9.0esr") && newer("166.0esr", "153.12.1esr") && !newer("153.9.0esr", "153.9.0esr"));
    }
    /// Signed by Mozilla says nothing about how old it is
    #[test]
    fn an_older_engine_is_noticed() {
        let d = home();
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(built(&d), None);
        let write = |v: &str, b: &str| std::fs::write(d.join("application.ini"), format!("[App]\r\nVendor=Mozilla\r\nVersion={v}\r\nBuildID={b}\r\n\r\n[Gecko]\r\nMinVersion=1\r\n")).unwrap();
        write("153.9.0", "x");
        assert_eq!(built(&d), None);
        write("153.9.0", "20261202012535");
        let b = |v: &str, m: &str| Some((number(v), m.to_string()));
        assert_eq!(built(&d), b("153.9.0", "20261202012535"));
        for (new, asked, was, good) in [("153.9.0", "153.9.0esr", None, true), ("153.8.0", "153.9.0esr", None, false), ("153.9.0", "153.9.0esr", b("153.8.0", "20261102012535"), true), ("153.9.0", "153.9.0esr", b("153.10.0", "20270102012535"), false), ("153.9.0", "153.9.0esr", b("153.9.0", "20261205000000"), false), ("153.9.0", "153.9.0esr", b("153.9.0", "20261202012535"), true)] { assert_eq!(fits(b(new, "20261202012535"), asked, was.clone()).is_ok(), good, "{new} {asked} {was:?}"); }
        assert!(fits(None, "153.9.0esr", None).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn newer_engines_only_as_the_user_wants() {
        assert!(newer_wanted());
        for on in [false, true] { want_newer(on).unwrap(); assert_eq!(newer_wanted(), on); }
        std::fs::remove_dir_all(home()).unwrap();
    }
    #[test]
    fn settings_of_others_stay_outside() {
        for (n, r) in [("MOZ_DISABLE_CONTENT_SANDBOX", true), ("xre_profile_path", true), ("SSLKEYLOGFILE", true), ("NSS_ALLOW_WEAK_SIGNATURE_ALG", true), ("PATH", false), ("LOCALAPPDATA", false)] { assert_eq!(foreign(n), r, "{n}"); }
    }
    /// Somebody else's script beside ours would run with all rights of the browser
    #[test]
    fn only_our_files_stay() {
        let d = home();
        std::fs::create_dir_all(d.join("uninstall")).unwrap();
        for n in [r"defaults\pref\channel-prefs.js", r"defaults\pref\evil.js", r"bloat\evil.sys.mjs", r"bloat\deep\evil.js", r"distribution\extensions\evil.xpi", "firefox.exe", "crashreporter.exe", "updater.exe", "xul.dll"] { let f = d.join(n); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "x").unwrap(); }
        trim(&d).unwrap();
        put(&d).unwrap();
        assert!(d.join("firefox.exe").exists() && d.join("xul.dll").exists() && !d.join("updater.exe").exists() && !d.join("crashreporter.exe").exists() && !d.join("uninstall").exists());
        assert!(d.join(r"defaults\pref\channel-prefs.js").exists() && !d.join(r"defaults\pref\evil.js").exists() && !d.join(r"bloat\evil.sys.mjs").exists() && !d.join(r"bloat\deep").exists() && !d.join(r"distribution\extensions").exists());
        for (n, b) in INSIDE { assert_eq!(std::fs::read(d.join(place(n))).unwrap(), *b, "{n}"); }
        std::fs::write(d.join("bloat.cfg"), "changed").unwrap();
        put(&d).unwrap();
        assert!(std::fs::read_to_string(d.join("bloat.cfg")).unwrap().contains("resource://bloat/main.sys.mjs"));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// What must never be missing, whatever else changes there
    #[test]
    fn the_browser_stays_closed() {
        let text = |n: &str| String::from_utf8(INSIDE.iter().find(|f| f.0 == n).unwrap().1.to_vec()).unwrap();
        let cfg = text("bloat.cfg");
        for l in [r#"lockPref("geo.enabled", false)"#, r#"lockPref("geo.provider.network.scan", false)"#, r#"lockPref("geo.provider.ms-windows-location", false)"#, r#"lockPref("toolkit.telemetry.enabled", false)"#, r#"lockPref("browser.region.network.url", "")"#, r#"lockPref("datareporting.healthreport.uploadEnabled", false)"#] { assert!(cfg.contains(l), "{l}"); }
        // Not even for a made-up place
        assert!(INSIDE.iter().filter(|f| f.0.ends_with("js")).all(|f| { let s = String::from_utf8_lossy(f.1); !s.contains("geo.enabled") && !s.contains("geo.provider") && !s.contains("setGeolocationServiceOverride") }));
        // These make it stricter than the engine is by itself
        const STRICTER: &[&str] = &[r#"defaultPref("security.tls.enable_0rtt_data", false);"#, r#"defaultPref("security.cert_pinning.enforcement_level", 2);"#, r#"lockPref("security.certerrors.mitm.priming.enabled", false);"#];
        for l in ["security.sandbox", "xpinstall.signatures.required", "fission.autostart", "security.tls", "browser.safebrowsing", "security.cert"] { assert!(!cfg.lines().any(|x| x.contains(l) && !STRICTER.contains(&x)), "{l} is not ours to weaken"); }
        let p: serde_json::Value = serde_json::from_str(&text("policies.json")).unwrap();
        assert!(p["policies"]["Permissions"]["Location"]["Locked"] == true && p["policies"]["DisableTelemetry"] == true);
        for (n, b) in INSIDE.iter().filter(|f| f.0.ends_with(".html")) { let s = String::from_utf8_lossy(b); assert!(s.contains("Content-Security-Policy") && s.contains("object-src 'none'") && !s.contains("unsafe"), "{n}"); }
    }
    /// Nothing is asked for by the browser itself before the user has said yes: every switch is off, and the settings of the engine say the same
    #[test]
    fn nothing_is_asked_for_by_default() {
        let text = |n: &str| String::from_utf8(INSIDE.iter().find(|f| f.0 == n).unwrap().1.to_vec()).unwrap();
        let (asks, store, cfg) = (text("asks.sys.mjs"), text("store.sys.mjs"), text("bloat.cfg"));
        let names: Vec<&str> = asks[asks.find("export const ASKS").unwrap()..].lines().skip(1).take_while(|l| !l.starts_with('}')).filter_map(|l| l.trim().split_once(": { title:")).map(|l| l.0).collect();
        assert!(names.len() >= 8 && names.iter().all(|n| store.contains(&format!("\"asks.{n}\": false"))), "{names:?}");
        for l in [r#"defaultPref("network.trr.mode", 5);"#, r#"defaultPref("extensions.update.enabled", false);"#, r#"defaultPref("media.eme.enabled", false);"#, r#"defaultPref("media.gmp-manager.updateEnabled", false);"#, r#"defaultPref("media.gmp-gmpopenh264.enabled", false);"#, r#"lockPref("extensions.systemAddon.update.enabled", false);"#, r#"lockPref("extensions.getAddons.cache.enabled", false);"#, r#"lockPref("network.proxy.allow_bypass", false);"#] { assert!(cfg.contains(l), "{l}"); }
    }
    /// Loads the real one into the temp folder
    #[test]
    #[ignore = "needs the internet and 100 MB"]
    fn the_real_engine() {
        net::REAL.store(true, std::sync::atomic::Ordering::SeqCst);
        let v = newest().unwrap();
        let t = std::time::Instant::now();
        load(&v, &|a, b| if a == b { println!("{a} bytes in {:?}", t.elapsed()) }).unwrap();
        let (have, d) = engine().unwrap();
        println!("{have}, {:?}, {}", t.elapsed(), program(&d).display());
        assert!(have == v && !d.join("updater.exe").exists() && d.join("bloat.cfg").exists() && program(&d).ends_with(brand::NAME));
        std::fs::remove_dir_all(home()).unwrap();
    }
}
