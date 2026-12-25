//! Apps that choose light or dark by themselves instead of asking Windows. Some keep that in a file, where it can be changed and put back exactly. Discord only has it in its own settings, so there it is clicked.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

#[derive(Clone, PartialEq, Debug)]
pub enum How { /** Editors made from Visual Studio Code. */ Editor(PathBuf), Terminal(PathBuf), /** The program, and what its window belongs to. */ Discord(PathBuf) }
#[derive(Clone, PartialEq, Debug)]
pub struct App { pub name: String, pub how: How, /** `None`: it does not say. */ pub on: Option<bool> }

/// What was changed in a file: the new piece, and the old one in its place.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Notes { files: BTreeMap<String, Vec<(String, String)>> }
fn note() -> PathBuf { crate::config::home().join("follow.json") }
fn notes() -> Notes { std::fs::read_to_string(note()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }

/// The apps of this kind on this PC.
pub fn all() -> Vec<App> {
    let (Some(roaming), Some(local)) = (std::env::var_os("APPDATA").map(PathBuf::from), std::env::var_os("LOCALAPPDATA").map(PathBuf::from)) else { return vec![] };
    let mut l = vec![];
    for (dir, name) in [("Discord", "Discord"), ("DiscordCanary", "Discord Canary"), ("DiscordPTB", "Discord PTB")] {
        // The newest version stands in the folder with the highest number
        let versions = std::fs::read_dir(local.join(dir)).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("app-"));
        let key = |p: &Path| p.file_name().map(|n| n.to_string_lossy()[4..].split('.').map(|x| x.parse().unwrap_or(0)).collect::<Vec<u32>>());
        if let Some(exe) = versions.map(|e| e.path()).max_by_key(|p| key(p)).map(|p| p.join(format!("{dir}.exe"))).filter(|p| p.exists()) { l.push(App { name: name.into(), how: How::Discord(exe), on: None }); }
    }
    for (dir, name) in [("Code", "Visual Studio Code"), ("Code - Insiders", "Visual Studio Code Insiders"), ("VSCodium", "VSCodium"), ("Cursor", "Cursor"), ("Windsurf", "Windsurf")] {
        let f = roaming.join(dir).join("User").join("settings.json");
        if roaming.join(dir).join("User").is_dir() { let t = std::fs::read_to_string(&f).unwrap_or_default(); l.push(App { name: name.into(), how: How::Editor(f), on: Some(editor_on(&t)) }); }
    }
    let f = local.join(r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json");
    if let Ok(t) = std::fs::read_to_string(&f) { l.push(App { name: "Windows Terminal".into(), how: How::Terminal(f), on: Some(piece(&t, "theme").is_none_or(|p| p.2.starts_with('{') || p.2 == "\"system\"")) }); }
    l
}

const KEY: &str = "window.autoDetectColorScheme";
/// A setting in the text of a file with comments in it: where the whole piece begins and ends, and its value as it stands there. Only simple values and flat groups.
fn piece(t: &str, key: &str) -> Option<(usize, usize, String)> {
    let k = format!("\"{key}\"");
    let mut from = 0;
    while let Some(a) = t[from..].find(&k).map(|a| a + from) {
        from = a + k.len();
        // In a line that is only a comment
        let line = t[..a].rfind('\n').map_or(0, |n| n + 1);
        if t[line..a].trim_start().starts_with("//") { continue; }
        let rest = &t[from..];
        let Some(v) = rest.trim_start().strip_prefix(':').map(str::trim_start) else { continue };
        let at = t.len() - v.len();
        let n = match v.chars().next()? {
            '"' => { let mut e = 1; let b = v.as_bytes(); while e < b.len() && b[e] != b'"' { e += if b[e] == b'\\' { 2 } else { 1 }; } e + 1 }
            '{' => v.find('}')? + 1,
            _ => v.find([',', '}', '\n', '\r', ' ', '/']).unwrap_or(v.len()),
        };
        return Some((a, (at + n).min(t.len()), v.get(..n)?.to_string()));
    }
    None
}
fn editor_on(t: &str) -> bool { piece(t, KEY).is_some_and(|p| p.2 == "true") }
/// The changed text, and what has to be noted to change it back. `None`: it is as it should be, or not to be understood.
fn editor(t: &str) -> Option<(String, Vec<(String, String)>)> {
    if editor_on(t) { return None; }
    if t.trim().is_empty() { return Some((format!("{{\n    \"{KEY}\": true\n}}\n"), vec![(format!("{{\n    \"{KEY}\": true\n}}\n"), String::new())])); }
    if let Some((a, b, _)) = piece(t, KEY) { let new = format!("\"{KEY}\": true"); return Some((format!("{}{new}{}", &t[..a], &t[b..]), vec![(new, t[a..b].into())])); }
    let a = t.find('{')? + 1;
    let empty = t[a..].trim_start().starts_with('}');
    let new = format!("\n    \"{KEY}\": true{}", if empty { "\n" } else { "," });
    Some((format!("{}{new}{}", &t[..a], &t[a..]), vec![(new, String::new())]))
}
/// The terminal keeps its dark look as it is and gets a light one next to it.
fn terminal(t: &str) -> Option<(String, Vec<(String, String)>)> {
    let (mut t, mut l) = (t.to_string(), vec![]);
    for (key, light) in [("theme", "light"), ("colorScheme", "One Half Light")] {
        let Some((a, b, v)) = piece(&t, key) else { continue };
        if !v.starts_with('"') || v == "\"system\"" || v == "\"light\"" { continue; }
        let new = format!("\"{key}\": {{ \"dark\": {v}, \"light\": \"{light}\" }}");
        l.push((new.clone(), t[a..b].to_string()));
        t.replace_range(a..b, &new);
    }
    (!l.is_empty()).then_some((t, l))
}

/// Whether it was us who changed the file.
pub fn ours(a: &App) -> bool { match &a.how { How::Editor(f) | How::Terminal(f) => notes().files.contains_key(&*f.to_string_lossy()), How::Discord(_) => false } }
/// Lets an app follow Windows, or puts its file back.
pub fn set(a: &App, on: bool) -> Result<(), String> {
    if crate::DRY { return Ok(()); }
    let (f, change): (&PathBuf, fn(&str) -> _) = match &a.how { How::Editor(f) => (f, editor), How::Terminal(f) => (f, terminal), How::Discord(e) => return discord(e) };
    let key = f.to_string_lossy().to_string();
    let t = std::fs::read_to_string(f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(String::new()) } else { Err(e.to_string()) })?;
    let mut n = notes();
    let new = if on {
        let Some((new, l)) = change(&t) else { return Ok(()) };
        n.files.entry(key).or_default().extend(l);
        new
    } else {
        // Whatever somebody has changed since then stays
        let l = n.files.remove(&key).unwrap_or_default();
        l.iter().rev().fold(t, |t, (new, old)| t.replacen(new, old, 1))
    };
    // The notes first: without them there is no exact way back
    std::fs::write(note(), serde_json::to_string_pretty(&n).unwrap_or_default()).map_err(|e| e.to_string())?;
    let part = f.with_extension("antibloat");
    std::fs::write(&part, new).and_then(|_| std::fs::rename(&part, f)).map_err(|e| e.to_string())
}

/// "Sync with computer", as Discord calls it in some languages.
const NAMES: [&str; 9] = ["sync with computer", "mit computer synchronisieren", "synchroniser avec l", "sincronizar con ", "sincronizar com ", "sincronizza con ", "synchroniseren met ", "zsynchronizuj z ", "синхронизир"];
/// Opens the page in Discord and chooses it there, through the interface that Windows has for screen readers.
fn discord(exe: &Path) -> Result<(), String> {
    use windows::{Win32::{System::Com::*, UI::{Accessibility::*, WindowsAndMessaging::*}}, core::Interface};
    let low = exe.to_string_lossy().to_lowercase();
    let was_small = window(&low).is_some_and(|h| unsafe { IsIconic(h) }.as_bool());
    super::start(&exe.to_string_lossy(), "--url -- discord://-/settings/appearance");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let work = || -> windows::core::Result<bool> {
            let u: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let kind = u.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_RadioButtonControlTypeId.0))?;
            let since = std::time::Instant::now();
            while since.elapsed().as_secs() < 25 {
                std::thread::sleep(std::time::Duration::from_millis(400));
                let Some(h) = window(&low) else { continue };
                // A window that is minimised has nothing on its page
                if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); continue; }
                let Ok(l) = u.ElementFromHandle(h).and_then(|e| e.FindAll(TreeScope_Descendants, &kind)) else { continue };
                for i in 0..l.Length().unwrap_or(0) {
                    let Ok(e) = l.GetElement(i) else { continue };
                    let name = e.CurrentName().map(|n| String::try_from(&n).unwrap_or_default()).unwrap_or_default().to_lowercase();
                    if !NAMES.iter().any(|n| name.contains(n)) { continue; }
                    let s: IUIAutomationSelectionItemPattern = e.GetCurrentPattern(UIA_SelectionItemPatternId)?.cast()?;
                    if !s.CurrentIsSelected()?.as_bool() { s.Select()?; std::thread::sleep(std::time::Duration::from_millis(300)); }
                    return Ok(s.CurrentIsSelected()?.as_bool());
                }
            }
            Ok(false)
        };
        let r = work();
        if was_small && matches!(r, Ok(true)) && let Some(h) = window(&low) { let _ = ShowWindow(h, SW_MINIMIZE); }
        CoUninitialize();
        match r { Ok(true) => Ok(()), Ok(false) => Err("Choose \"Sync with computer\" on the page that has opened".into()), Err(e) => { crate::log(&format!("discord: {e}")); Err("Choose \"Sync with computer\" on the page that has opened".into()) } }
    }
}
/// The window of a program that can be seen.
fn window(exe: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::BOOL};
    struct Look<'a> { exe: &'a str, found: Option<HWND> }
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let l = unsafe { &mut *(l.0 as *mut Look) };
        if unsafe { IsWindowVisible(h) }.as_bool() && !crate::ui::win::title_of(h).is_empty() && super::windows::path_of(super::windows::process_of(h)) == l.exe { l.found = Some(h); return false.into(); }
        true.into()
    }
    let mut l = Look { exe, found: None };
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut Look as isize)); }
    l.found
}

#[cfg(test)]
mod tests {
    use super::*;
    fn back(t: &str, f: fn(&str) -> Option<(String, Vec<(String, String)>)>) -> String { let (new, l) = f(t).unwrap(); assert_ne!(new, t); l.iter().rev().fold(new, |t, (n, o)| t.replacen(n, o, 1)) }
    #[test]
    fn editors_and_back() {
        for t in ["{}", "{\n}", "", "{\n    // a comment\n    \"a\": 1,\n    \"b\": \"x\"\n}\n", "{ \"window.autoDetectColorScheme\": false, \"c\": [1] }", "{\r\n  //\"window.autoDetectColorScheme\": true,\r\n  \"a\": 1\r\n}"] {
            let (new, _) = editor(t).unwrap();
            assert!(editor_on(&new), "{new}");
            assert_eq!(back(t, editor), t);
            // Still a file that can be read, apart from the comments
            let plain: String = new.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            serde_json::from_str::<serde_json::Value>(&plain).unwrap_or_else(|e| panic!("{e}: {plain}"));
        }
        assert!(editor("{ \"window.autoDetectColorScheme\": true }").is_none());
    }
    #[test]
    fn the_terminal_and_back() {
        let t = "{\n  \"theme\": \"Full Black\",\n  \"profiles\": { \"defaults\": { \"colorScheme\": \"Pure Black\", \"opacity\": 45 } }\n}";
        let (new, _) = terminal(t).unwrap();
        let v: serde_json::Value = serde_json::from_str(&new).unwrap();
        assert_eq!((v["theme"]["dark"].as_str(), v["theme"]["light"].as_str(), v["profiles"]["defaults"]["colorScheme"]["dark"].as_str()), (Some("Full Black"), Some("light"), Some("Pure Black")));
        assert_eq!(back(t, terminal), t);
        assert!(terminal(&new).is_none());
        assert!(terminal("{ \"theme\": \"system\" }").is_none());
    }
    /// Only looks.
    #[test]
    fn this_pc() { for a in all() { println!("{a:?}"); } }
}
