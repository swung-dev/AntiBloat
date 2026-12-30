//! Journal of changes and previous values. Every line is flushed before the change is made.
use super::{catalog::Step, steps::Was};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Record { pub n: u32, pub run: String, pub entry: String, pub step: Step, pub was: Was }
#[derive(Serialize, Deserialize)]
enum Line { Made(Record), /** Topmost registry key that was created */ Key { n: u32, top: String }, Failed { n: u32 }, Undone { n: u32 } }

/// The list began while this was AntiBloat. It stays where it is then: only an administrator can move it, and it is what puts Windows back.
pub fn old() -> bool { static OLD: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| !cfg!(test) && crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_ProgramData).is_some_and(|d| d.join("AntiBloat").join("journal.jsonl").exists() && !d.join("Hyper Desktop").exists())); *OLD }
pub fn folder() -> PathBuf {
    if cfg!(test) { return std::env::temp_dir().join(format!("Hyper.Test.{}.{:?}", std::process::id(), std::thread::current().id()).replace('(', "").replace(')', "")); }
    // Asked from Windows: a user can set the variable to a folder of their own, and the engine trusts what is in here
    crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_ProgramData).unwrap_or("C:\\ProgramData".into()).join(if old() { "AntiBloat" } else { "Hyper Desktop" })
}
fn file() -> PathBuf { folder().join("journal.jsonl") }

/// Changes still in effect, oldest first. Ignores a truncated last line.
pub fn standing() -> Vec<Record> {
    let mut l: Vec<Record> = vec![];
    for x in std::fs::read_to_string(file()).unwrap_or_default().lines() {
        match serde_json::from_str(x) {
            Ok(Line::Made(r)) => l.push(r),
            Ok(Line::Key { n, top }) => if let Some(Record { was: Was::Reg { made, .. }, .. }) = l.iter_mut().find(|r| r.n == n) { *made = Some(top); },
            Ok(Line::Failed { n } | Line::Undone { n }) => l.retain(|r| r.n != n),
            Err(_) => {}
        }
    }
    l
}

fn append(l: &Line) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file())?;
    f.write_all((serde_json::to_string(l)? + "\n").as_bytes())?;
    f.sync_data()
}
fn next() -> u32 { std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(|x| match serde_json::from_str(x) { Ok(Line::Made(r)) => Some(r.n), _ => None }).max().unwrap_or(0) + 1 }

pub fn note(run: &str, entry: &str, step: &Step, was: &Was) -> std::io::Result<u32> { let n = next(); append(&Line::Made(Record { n, run: run.into(), entry: entry.into(), step: step.clone(), was: was.clone() }))?; Ok(n) }
pub fn key(n: u32, top: String) { let _ = append(&Line::Key { n, top }); }
pub fn failed(n: u32) { let _ = append(&Line::Failed { n }); }
pub fn undone(n: u32) { let _ = append(&Line::Undone { n }); }
