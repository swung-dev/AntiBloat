//! Session: open tabs and unsaved texts are kept in their own folder and survive closing, updates and crashes.
use super::{file::{Enc, Eol, Stamp}, text::Text};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::Mutex};

/// Larger texts are only asked about on close
pub const MOST: usize = 64 << 20;

#[derive(Serialize, Deserialize, Clone)]
pub struct Kept { pub path: Option<PathBuf>, pub title: String, pub at: usize, pub top: usize, /** File with the unsaved text */ pub draft: Option<String>, pub enc: Enc, pub eol: Eol, pub lang: String, pub stamp: Stamp }
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Session { pub tabs: Vec<Kept>, pub at: usize }

pub fn home() -> PathBuf { if crate::DRY { std::env::temp_dir().join(format!("antibloat-notepad-{}", std::process::id())).join(std::thread::current().name().unwrap_or("x").replace(':', "-")) } else { crate::config::home().join("notepad") } }
static LAST: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(vec![]);

/// `turn`: older writes never overwrite newer ones. File names are unique per text, existing ones are skipped.
pub fn write(d: &Path, turn: u64, s: &Session, drafts: &[(String, Text)]) -> Result<(), String> {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.iter().any(|l| l.0 == d && l.1 > turn) { return Ok(()); }
    last.retain(|l| l.0 != d);
    last.push((d.into(), turn));
    let wrong = |e: std::io::Error| e.to_string();
    fs::create_dir_all(d).map_err(wrong)?;
    for (name, t) in drafts {
        let to = d.join(name);
        if to.exists() { continue; }
        let new = to.with_extension("new");
        let mut f = fs::File::create(&new).map_err(wrong)?;
        for p in t.pieces() { f.write_all(p.as_bytes()).map_err(wrong)?; }
        f.sync_all().map_err(wrong)?;
        fs::rename(&new, &to).map_err(wrong)?;
    }
    let new = d.join("tabs.new");
    fs::write(&new, serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(wrong)?;
    fs::rename(&new, d.join("tabs.json")).map_err(wrong)?;
    // Delete old texts only after the new list is written
    for f in fs::read_dir(d).map_err(wrong)?.flatten() {
        let n = f.file_name().to_string_lossy().to_string();
        if n.ends_with(".txt") && !s.tabs.iter().any(|t| t.draft.as_ref() == Some(&n)) { let _ = fs::remove_file(f.path()); }
    }
    Ok(())
}
pub fn read() -> Session { fs::read_to_string(home().join("tabs.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
pub fn draft(name: &str) -> Option<Text> { Some(Text::from(fs::read_to_string(home().join(name)).ok()?.as_str())) }
#[cfg(test)]
pub fn clear() { let _ = fs::remove_dir_all(home()); }
