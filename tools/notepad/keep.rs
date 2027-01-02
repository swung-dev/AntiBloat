//! Session: open tabs and unsaved texts are kept in their own folder and survive closing, updates and crashes.
use super::{file::{Enc, Eol, Stamp}, text::Text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, fs::{self, File}, io::Write, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, sync::Mutex};

/// Larger texts are only asked about on close
pub const MOST: usize = 64 << 20;

#[derive(Serialize, Deserialize, Clone)]
pub struct Kept { pub path: Option<PathBuf>, pub title: String, pub at: usize, pub top: usize, /** File with the unsaved text */ pub draft: Option<String>, pub enc: Enc, pub eol: Eol, pub lang: String, pub stamp: Stamp, #[serde(default)] pub broken: bool }
impl Kept { fn new() -> Kept { Kept { path: None, title: String::new(), at: 0, top: 0, draft: None, enc: Enc::UTF8, eol: Eol::Crlf, lang: String::new(), stamp: None, broken: false } } }
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Session { pub tabs: Vec<Kept>, pub at: usize }

pub fn home() -> PathBuf { if crate::DRY { std::env::temp_dir().join(format!("hyper-notepad-{}", std::process::id())).join(std::thread::current().name().unwrap_or("x").replace(':', "-")) } else { crate::config::home().join("notepad") } }
/// A second window has a folder of its own, so that none deletes the texts of the other. As long as the file is held, the window is there.
pub fn second(born: u64) -> Option<(PathBuf, File)> { let d = home().join(format!("window-{born:x}-{}", std::process::id())); fs::create_dir_all(&d).ok()?; let f = File::options().write(true).create(true).truncate(true).share_mode(0).open(d.join("open")).ok()?; Some((d, f)) }
/// Folders of second windows that ended without closing
pub fn left() -> Vec<PathBuf> { fs::read_dir(home()).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.is_dir() && title(d).starts_with("window-") && File::options().write(true).create(true).truncate(true).share_mode(0).open(d.join("open")).is_ok()).collect() }
fn title(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().to_string() }
/// What this process knows of a folder: the turn of the last write, and the texts it has read or written there. Only those are ever deleted.
struct Known { d: PathBuf, turn: u64, texts: HashSet<String> }
static KNOWN: Mutex<Vec<Known>> = Mutex::new(vec![]);
fn known<T>(d: &Path, f: impl FnOnce(&mut Known) -> T) -> T {
    let mut l = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let n = l.iter().position(|k| k.d == d).unwrap_or_else(|| { l.push(Known { d: d.into(), turn: 0, texts: HashSet::new() }); l.len() - 1 });
    f(&mut l[n])
}

/// `turn`: older writes never overwrite newer ones. File names are unique per text, existing ones are skipped.
pub fn write(d: &Path, turn: u64, s: &Session, drafts: &[(String, Text)]) -> Result<(), String> {
    known(d, |k| {
        if k.turn > turn { return Ok(()); }
        k.turn = turn;
        let wrong = |e: std::io::Error| e.to_string();
        fs::create_dir_all(d).map_err(wrong)?;
        // On the disk before it gets its name, or it can be empty after a power cut
        let put = |to: &Path, l: &mut dyn Iterator<Item = &str>| -> std::io::Result<()> { let new = to.with_extension("new"); let mut f = File::create(&new)?; for p in l { f.write_all(p.as_bytes())?; } f.sync_all()?; drop(f); fs::rename(&new, to) };
        for (name, t) in drafts { let to = d.join(name); if !to.exists() { put(&to, &mut t.pieces()).map_err(wrong)?; } k.texts.insert(name.clone()); }
        put(&d.join(LIST), &mut std::iter::once(serde_json::to_string_pretty(s).map_err(|e| e.to_string())?.as_str())).map_err(wrong)?;
        // Old texts only after the new list is written, and never one that this process has not seen
        k.texts.retain(|n| s.tabs.iter().any(|t| t.draft.as_ref() == Some(n)) || { let to = d.join(n); fs::remove_file(&to).is_err() && to.exists() });
        for n in names(d, ".new") { let _ = fs::remove_file(d.join(n)); }
        Ok(())
    })
}
/// Deletes a folder. What is still on its way there does not come any more.
pub fn end(d: &Path) { known(d, |k| { k.turn = u64::MAX; let _ = fs::remove_dir_all(d); }) }
fn names(d: &Path, ending: &str) -> Vec<String> { let mut l: Vec<String> = fs::read_dir(d).into_iter().flatten().flatten().map(|e| title(&e.path())).filter(|n| n.ends_with(ending)).collect(); l.sort(); l }
/// Every text that lies there gets its tab, also when the list is damaged, was written by a newer version, or does not name it
pub fn read(d: &Path) -> Session {
    let raw = fs::read(d.join(LIST)).unwrap_or_default();
    let list: Value = serde_json::from_slice(&raw).unwrap_or_default();
    let mut s = Session { tabs: list["tabs"].as_array().into_iter().flatten().filter_map(tab).collect(), at: list["at"].as_u64().unwrap_or(0) as usize };
    let texts = names(d, ".txt");
    // Name of the tab in the draft, and how old it is
    let parts = |n: &str| n.strip_suffix(".txt").and_then(|n| n.rsplit_once('-')).and_then(|(tab, age)| Some((tab.to_string(), age.parse::<u64>().ok()?)));
    let mut found = 0;
    for n in &texts {
        if s.tabs.iter().any(|t| t.draft.as_ref() == Some(n)) { continue; }
        // Written, and then the power went before the list was: it is the newer text of the same tab
        if let Some(new) = parts(n) && let Some(t) = s.tabs.iter_mut().find(|t| t.draft.as_deref().and_then(parts).is_some_and(|old| old.0 == new.0)) { if t.draft.as_deref().and_then(parts).is_some_and(|old| old.1 < new.1) { t.draft = Some(n.clone()); } continue; }
        found += 1;
        s.tabs.push(Kept { title: format!("Found again {found}"), draft: Some(n.clone()), ..Kept::new() });
    }
    if raw.is_empty() || list["tabs"].is_array() { known(d, |k| k.texts.extend(texts)); return s; }
    // What cannot be read stays as it is, beside the new one
    let _ = fs::rename(d.join(LIST), d.join("tabs.damaged.json"));
    known(d, |k| k.texts.extend(texts));
    s
}
/// A tab of the list. If a part of it has another form than here, what counts most is taken: the file and the text.
fn tab(v: &Value) -> Option<Kept> {
    if let Ok(k) = serde_json::from_value(v.clone()) { return Some(k); }
    let of = |n: &str| v[n].as_str().map(str::to_string);
    let (path, draft) = (of("path").map(PathBuf::from), of("draft"));
    if path.is_none() && draft.is_none() { return None; }
    Some(Kept { title: of("title").unwrap_or_else(|| "Found again".into()), path, draft, ..Kept::new() })
}
/// Only names, so that a changed list cannot reach another folder
pub fn draft(d: &Path, name: &str) -> Option<Text> { if title(Path::new(name)) != name { return None; }
    // One that cannot be read now is not deleted either
    let b = fs::read(d.join(name)).inspect_err(|_| { known(d, |k| k.texts.remove(name)); }).ok()?;
    Some(Text::from(String::from_utf8_lossy(&b).as_ref()))
}
const LIST: &str = "tabs.json";
#[cfg(test)]
pub fn clear() { let _ = fs::remove_dir_all(home()); }

#[cfg(test)]
mod tests {
    use super::*;
    fn kept(name: &str) -> Session { Session { tabs: vec![Kept { title: "a".into(), draft: Some(name.into()), ..Kept::new() }], at: 0 } }
    fn texts(d: &Path) -> Vec<String> { read(d).tabs.iter().filter_map(|t| draft(d, t.draft.as_ref()?)).map(|t| t.slice(0..t.len())).collect() }
    fn there(d: &Path) -> Vec<String> { names(d, "") }
    #[test]
    fn a_damaged_list_loses_no_text() {
        let d = super::super::file::tests::folder("keep");
        write(&d, 1, &kept("1-1-1.txt"), &[("1-1-1.txt".into(), Text::from("one\ntwo"))]).unwrap();
        let good = fs::read_to_string(d.join(LIST)).unwrap();
        // What a power cut leaves, half a list, and values and tabs that only a newer version knows
        let newer = good.replace("\"Utf8\"", "\"Utf64\"").replace("\"tabs\": [", "\"tabs\": [ 7, {\"kind\": \"new\"},");
        assert!(newer.contains("Utf64") && newer.contains("kind"));
        for (n, b) in [&[0u8; 300][..], b"", b"{", &good.as_bytes()[..good.len() / 2], b"[]", b"{\"tabs\": 3}", newer.as_bytes()].into_iter().enumerate() {
            fs::write(d.join(LIST), b).unwrap();
            assert_eq!(texts(&d), ["one\ntwo"], "{n}");
            // And the next save does not take it away
            let s = read(&d);
            write(&d, 2 + n as u64, &s, &[]).unwrap();
            assert_eq!(texts(&d), ["one\ntwo"], "{n}");
        }
        assert!(there(&d).contains(&"tabs.damaged.json".to_string()), "what cannot be read is kept");
        fs::write(d.join("1-1-2.new"), "half").unwrap();
        write(&d, 20, &Session::default(), &[]).unwrap();
        assert!(there(&d).iter().all(|n| n.ends_with(".json")), "nothing of a closed text stays: {:?}", there(&d));
        fs::write(d.join("other"), "x").unwrap();
        assert!(draft(&d, r"..\other").is_none() && draft(&d, "other").is_some());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn texts_that_no_list_names() {
        let d = super::super::file::tests::folder("keepmore");
        write(&d, 1, &kept("a-1-4.txt"), &[("a-1-4.txt".into(), Text::from("old"))]).unwrap();
        // Another process wrote these: a save here does not touch them
        fs::write(d.join("b-1-1.txt"), "of somebody else").unwrap();
        write(&d, 2, &kept("a-1-4.txt"), &[]).unwrap();
        write(&d, 3, &Session::default(), &[]).unwrap();
        assert_eq!(texts(&d), ["of somebody else"]);
        // The power went between the text and the list: the newer one belongs to the same tab
        write(&d, 4, &kept("a-1-4.txt"), &[("a-1-4.txt".into(), Text::from("old"))]).unwrap();
        for (n, t) in [("a-1-12.txt", "new"), ("a-1-3.txt", "older"), ("my notes.txt", "put there by hand")] { fs::write(d.join(n), t).unwrap(); }
        let s = read(&d);
        assert_eq!((s.tabs.len(), s.tabs[0].title.as_str(), s.tabs[0].draft.as_deref()), (2, "a", Some("a-1-12.txt")));
        assert_eq!(texts(&d), ["new", "put there by hand"]);
        // Locked by another program at the wrong moment: not shown, but not deleted
        let held = File::options().read(true).share_mode(0).open(d.join("my notes.txt")).unwrap();
        assert!(draft(&d, "my notes.txt").is_none());
        drop(held);
        write(&d, 5, &Session::default(), &[]).unwrap();
        assert_eq!(texts(&d), ["put there by hand"]);
        end(&d);
        assert!(write(&d, 6, &s, &[]).is_ok() && !d.exists(), "a late write does not bring the folder back");
    }
}
