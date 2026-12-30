//! The engine of BloatBrowser: Mozilla's Gecko, the version with long support. It is loaded from Mozilla by the PC of the user, its signature is checked, what nobody needs is taken out, and our own part (folder `inside`) is put in.
//! Nothing of Mozilla is part of AntiBloat, and nothing of it carries Mozilla's name here.
mod brand;
mod signed;

use crate::{cord::App, sys::net, ui::win};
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
/// The window that sends reports about crashes, updating by itself, an AI runtime, and what belongs to an installed Firefox. Beginnings of names in the main folder.
const NOBODY: &[&str] = &["crashreporter", "updater", "update-settings", "maintenanceservice", "default-browser-agent", "pingsender", "private_browsing", "nmhproxy", "onnxruntime", "mozinference", "mozwer", "microsoft.", "coremessagingxp", "marshal", "removed-files", "precomplete", "uninstall"];

/// Folder of the profile of the browser. BloatCord and BloatGram have their own, see `App::id`.
const WEB: &str = "profile";

fn no(s: impl Into<String>) -> Error { Error::other(s.into()) }
/// With a `portable.txt` beside the program the browser lives beside it as well, on a stick for example
fn stick(d: &Path) -> Option<PathBuf> { d.join("portable.txt").is_file().then(|| d.join(r"AntiBloat\Browser")) }
/// Engine, profile and what is passed between the browser and AntiBloat
pub fn home() -> PathBuf {
    if crate::DRY { return std::env::temp_dir().join(format!("antibloat-fox-{}-{}", std::process::id(), unsafe { windows::Win32::System::Threading::GetCurrentThreadId() })); }
    if let Some(h) = std::env::current_exe().ok().and_then(|e| stick(e.parent()?)) { return h; }
    PathBuf::from(std::env::var_os("ANTIBLOAT_WEB").or_else(|| std::env::var_os("LOCALAPPDATA")).unwrap_or_default()).join(r"AntiBloat\Browser")
}
fn engines() -> PathBuf { home().join("engine") }
/// "153.9.0esr": only numbers and dots, and the ending
fn good(v: &str) -> bool { v.strip_suffix("esr").is_some_and(|n| (2..=4).contains(&n.split('.').count()) && n.split('.').all(|p| (1..5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))) }
fn number(v: &str) -> Vec<u32> { v.trim_end_matches("esr").split('.').map(|p| p.parse().unwrap_or(0)).collect() }
/// The version in use and its folder
pub fn engine() -> Option<(String, PathBuf)> { let v = std::fs::read_to_string(home().join("engine.txt")).ok()?.trim().to_string(); let d = engines().join(&v); (good(&v) && d.join("firefox.exe").is_file()).then_some((v, d)) }
/// Whether a path in lower case belongs to it
pub fn ours(path: &str) -> bool { path.contains(r"\antibloat\browser\engine\") }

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
        let b = net::fetch(&format!("https://download.mozilla.org/?product=firefox-{v}-ssl&os={SYSTEM}&lang=en-US"), HOSTS, 200 << 20, on).map_err(no)?;
        let setup = new.join("setup.exe");
        std::fs::write(&setup, b)?;
        // Nothing runs that Mozilla has not signed
        if !signed::by(&setup, "Mozilla Corporation") { return Err(no("What arrived is not signed by Mozilla, so it was thrown away")); }
        let s = Command::new(&setup).raw_arg(format!("/ExtractDir={}", new.join("x").display())).creation_flags(0x0800_0000).status()?;
        let core = new.join("x").join("core");
        if !s.success() || !signed::by(&core.join("firefox.exe"), "Mozilla Corporation") || !signed::by(&core.join("xul.dll"), "Mozilla Corporation") { return Err(no("The engine could not be unpacked")); }
        trim(&core)?;
        put(&core)?;
        brand::make(&core, v, ICON)?;
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&core, &to)?;
        std::fs::write(home().join("engine.txt"), v)
    })();
    let _ = std::fs::remove_dir_all(&new);
    r
}
fn trim(d: &Path) -> Result<()> { for e in std::fs::read_dir(d)?.flatten() { let n = e.file_name().to_string_lossy().to_lowercase(); if e.path().is_file() && NOBODY.iter().any(|b| n.starts_with(b)) { std::fs::remove_file(e.path())?; } } Ok(()) }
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
    let (v, d) = engine().ok_or_else(|| no("The engine is missing"))?;
    let profile = home().join(WEB);
    if !profile.exists() { std::fs::create_dir_all(&profile)?; old(); }
    ready(&v, &d);
    let mut c = bare(&d, WEB);
    if let Some(u) = url { c.arg(if private { "-private-window" } else { "-new-tab" }).arg(u); } else if private { c.arg("-private-window"); }
    // BloatCord may still run on an older one
    let quiet = windows().is_empty();
    c.spawn()?;
    if quiet { for e in std::fs::read_dir(engines()).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != v && n != "new" && newer(&v, &n) { let _ = std::fs::remove_dir_all(e.path()); } } }
    Ok(())
}
/// Our part is put in new, unless something of the engine runs: half old and half new would not fit together
fn ready(v: &str, d: &Path) { if windows().is_empty() && let Err(e) = put(d).and_then(|()| brand::make(d, v, ICON)) { crate::log(&format!("browser: {e}")); } look(); }
/// Starts BloatCord or BloatGram, or shows it if it runs
pub fn page(app: App) -> Result<()> {
    let (v, d) = engine().ok_or_else(|| no("The engine is missing"))?;
    std::fs::create_dir_all(home().join(app.id()))?;
    ready(&v, &d);
    bare(&d, app.id()).spawn().map(|_| ())
}
/// Whether a window of the engine is the one of BloatCord or BloatGram (`System.mark`)
pub fn page_of(h: HWND) -> Option<App> { App::ALL.into_iter().find(|a| unsafe { !GetPropW(h, &windows::core::HSTRING::from(a.class())).is_invalid() }) }
pub fn window_of(app: App) -> Option<HWND> { windows().into_iter().find(|h| page_of(*h) == Some(app)) }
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
    let l: Vec<HWND> = windows().into_iter().filter(|h| page_of(*h).is_none()).collect();
    if l.is_empty() { return; }
    for h in l { unsafe { if IsWindowVisible(h).as_bool() { let _ = ShowWindowAsync(h, SW_HIDE); } } }
    std::thread::spawn(|| if let Err(e) = tell(WEB, "panic") { crate::log(&format!("browser: {e}")); });
}
/// One of the words of `words.sys.mjs` for the one that runs with this profile
pub fn tell(profile: &str, word: &str) -> Result<()> { let (_, d) = engine().ok_or_else(|| no("The engine is missing"))?; bare(&d, profile).args(["-bloat", word]).spawn().map(|_| ()) }
/// The engine with one of our profiles, and without somebody else's settings, which could switch its protection off
fn bare(d: &Path, profile: &str) -> Command {
    let mut c = Command::new(program(d));
    c.arg("-profile").arg(home().join(profile)).creation_flags(0x0800_0000);
    c.current_dir(d);
    for (n, _) in std::env::vars_os() { let s = n.to_string_lossy().to_uppercase(); if s.starts_with("MOZ_") || s.starts_with("XRE_") || s.starts_with("XPCOM_") { c.env_remove(&n); } }
    c
}
fn newer(a: &str, b: &str) -> bool { number(a) > number(b) }
/// Once a day, beside everything: a browser without its security updates is an open door. The next start uses the new one.
pub fn renew() {
    let note = home().join("asked.txt");
    if std::fs::metadata(&note).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 20 * 3600) || !crate::first("AntiBloat.BloatBrowser.Renew") { return; }
    let Some((have, _)) = engine() else { return };
    match newest() {
        Ok(v) => { let _ = std::fs::write(&note, ""); if newer(&v, &have) { match load(&v, &|_, _| {}) { Ok(()) => crate::log(&format!("browser: engine {v} is there, it was {have}")), Err(e) => crate::log(&format!("browser: engine {v}: {e}")) } } }
        Err(e) => crate::log(&format!("browser, newest engine: {e}")),
    }
}

/// The colours of AntiBloat for the browser, see `look.sys.mjs`
pub fn look() {
    if !home().exists() { return; }
    // Then nothing is locked with the account of one PC, see `System.seal`
    if std::env::current_exe().ok().and_then(|e| stick(e.parent()?)).is_some() { let _ = std::fs::write(home().join("portable"), ""); } else { let _ = std::fs::remove_file(home().join("portable")); }
    let (t, cf) = (crate::ui::theme().whole(), crate::config::cfg());
    // Colours that let something through become whole ones on the ground
    let c = |c: crate::ui::draw::Color| format!("#{:06x}", crate::ui::draw::Color(t.back.0, 1.0).mix(crate::ui::draw::Color(c.0, 1.0), c.1).0);
    let s = serde_json::json!({ "dark": t.dark, "back": c(t.back), "card": c(t.card), "raised": c(t.raised), "line": c(t.line), "ink": c(t.strong), "quiet": c(t.ash), "accent": c(t.accent), "on": c(t.on_accent), "corner": t.corner.clamp(0.0, 16.0) as u32, "cord": { "place": &cf.cord.place, "design": cf.cord.design, "stay": cf.cord.stay, "unseen": cf.cord.unseen, "stereo": cf.cord.stereo }, "gram": { "design": cf.gram.design, "stay": cf.gram.stay, "unseen": cf.gram.unseen, "ghost": cf.gram.ghost, "kept": cf.gram.kept, "ads": cf.gram.ads, "copy": cf.gram.copy } }).to_string();
    let f = home().join("look.json");
    if std::fs::read_to_string(&f).is_ok_and(|o| o == s) { return; }
    let _ = std::fs::write(f, s);
}
/// A game runs: the browser unloads what nobody looks at
pub fn rest(on: bool) { let f = home().join("rest"); if on { if home().exists() { let _ = std::fs::write(f, ""); } } else { let _ = std::fs::remove_file(f); } }

/// What the first BloatBrowser kept, which ran on the engine of Edge. The browser takes it over at its first start (`bring.sys.mjs`).
fn old() {
    let was = home().with_file_name("Web");
    let read = |n: &str| std::fs::read(was.join(n)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
    let (marks, past, tabs) = (read("bookmarks.json"), read("history.json"), read("tabs.json"));
    let tabs: Vec<_> = tabs["tabs"].as_array().into_iter().flatten().filter_map(|t| Some(serde_json::json!({ "url": t[0].as_str()?, "title": t[1].as_str()? }))).collect();
    let none = |v: &serde_json::Value| v.as_array().is_none_or(Vec::is_empty);
    if none(&marks) && none(&past) && tabs.is_empty() { let _ = std::fs::remove_dir_all(was); return; }
    if std::fs::write(home().join("old.json"), serde_json::json!({ "marks": marks, "past": past, "tabs": tabs }).to_string()).is_ok() { let _ = std::fs::remove_dir_all(was); }
}
/// AntiBloat is uninstalled. The profile with bookmarks and passwords stays, it belongs to the user.
pub fn leave() { if !crate::DRY { let _ = std::fs::remove_dir_all(engines()); let _ = std::fs::remove_file(home().join("engine.txt")); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_addresses_reach_the_browser() {
        for (s, r) in [("https://a.example/x y\"z", Some("https://a.example/x%20y%22z")), ("HTTP://a", Some("HTTP://a")), ("-P", None), ("/profilemanager", None), ("javascript:alert(1)", None), ("chrome://bloat/content/settings.html", None), ("about:config", None), ("data:text/html,x", None), ("", None), ("-new-tab https://a", None), (r"C:\nothing here.html", None), ("ftp://x", None)] { assert_eq!(address(s).as_deref(), r, "{s}"); }
        let d = std::env::temp_dir().join(format!("antibloat 100% #{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a b.html");
        std::fs::write(&f, "").unwrap();
        let u = address(&f.to_string_lossy()).unwrap();
        assert!(u.starts_with("file:///") && u.contains("100%25%20%23") && u.ends_with("/a%20b.html"), "{u}");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn portable_only_with_its_file() {
        let d = std::env::temp_dir().join(format!("antibloat-stick-{}", std::process::id()));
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
    /// Somebody else's script beside ours would run with all rights of the browser
    #[test]
    fn only_our_files_stay() {
        let d = home();
        for n in [r"defaults\pref\channel-prefs.js", r"defaults\pref\evil.js", r"bloat\evil.sys.mjs", r"bloat\deep\evil.js", r"distribution\extensions\evil.xpi", "firefox.exe", "crashreporter.exe", "updater.exe", "xul.dll"] { let f = d.join(n); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "x").unwrap(); }
        trim(&d).unwrap();
        put(&d).unwrap();
        assert!(d.join("firefox.exe").exists() && d.join("xul.dll").exists() && !d.join("updater.exe").exists() && !d.join("crashreporter.exe").exists());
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
        for l in ["security.sandbox", "xpinstall.signatures.required", "fission.autostart", "security.tls", "browser.safebrowsing", "security.cert"] { assert!(!cfg.contains(l), "{l} is not ours to weaken"); }
        let p: serde_json::Value = serde_json::from_str(&text("policies.json")).unwrap();
        assert!(p["policies"]["Permissions"]["Location"]["Locked"] == true && p["policies"]["DisableTelemetry"] == true);
        for (n, b) in INSIDE.iter().filter(|f| f.0.ends_with(".html")) { let s = String::from_utf8_lossy(b); assert!(s.contains("Content-Security-Policy") && s.contains("object-src 'none'") && !s.contains("unsafe"), "{n}"); }
    }
    /// A place in the design that nobody looks up would be left out without a word. And a style may never ask for something from outside.
    #[test]
    fn the_design_of_discord_fits_its_parts() {
        let text = |n: &str| String::from_utf8(INSIDE.iter().find(|f| f.0 == n).unwrap().1.to_vec()).unwrap();
        let (css, parts) = (text("discord.css"), text("parts.sys.mjs"));
        let list = &parts[parts.find("export const PARTS").unwrap()..parts.find("const CLASS").unwrap()];
        let used: BTreeSet<&str> = css.split('@').skip(1).filter_map(|p| p.split_once('.')).map(|p| p.0).collect();
        assert!(used.len() > 30 && used.iter().all(|p| list.contains(&format!(" {p}: \""))), "{:?}", used.iter().filter(|p| !list.contains(&format!(" {p}: \""))).collect::<Vec<_>>());
        assert!(!css.contains("url(") && !css.contains("@import") && !css.contains("http"));
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }
    /// What stands beside Telegram asks for nothing outside, and what others wanted to disappear is never kept
    #[test]
    fn nothing_of_bloatgram_goes_outside() {
        let text = |n: &str| String::from_utf8(INSIDE.iter().find(|f| f.0 == n).unwrap().1.to_vec()).unwrap();
        for n in ["telegram.css", "gram.js", "stereo.js", "actors/BloatGramChild.sys.mjs"] { let t = text(n); assert!(!["url(", "@import", "http:", "https:", "fetch(", "XMLHttpRequest", "WebSocket", "sendBeacon"].iter().any(|w| t.contains(w)), "{n}"); assert_eq!(t.matches('{').count(), t.matches('}').count(), "{n}"); }
        let js = text("gram.js");
        assert!(js.contains("ttl_period") && js.contains("ttl_seconds") && js.matches("fleeting(").count() == 2);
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
