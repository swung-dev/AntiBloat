//! Files that nobody needs any more. Links are never followed, and what is in use stays.
use std::{path::{Path, PathBuf}, time::{Duration, SystemTime}};

pub struct Place { pub id: &'static str, pub title: &'static str, pub about: &'static str, pub admin: bool, paths: &'static [&'static str], /** Only what is older than this many hours. */ hours: u64, /** Only files whose name begins so. */ only: &'static str }
pub const PLACES: &[Place] = &[
    Place { id: "temp", title: "Temporary files", about: "Left behind by programs. Only files older than a day", admin: false, paths: &["%LOCALAPPDATA%\\Temp"], hours: 24, only: "" },
    Place { id: "wintemp", title: "Windows temporary files", about: "Only files older than a day", admin: true, paths: &["%SystemRoot%\\Temp"], hours: 24, only: "" },
    Place { id: "update", title: "Downloaded updates", about: "Already installed. Windows downloads again what it needs", admin: true, paths: &["%SystemRoot%\\SoftwareDistribution\\Download"], hours: 240, only: "" },
    Place { id: "dumps", title: "Crash reports", about: "Memory dumps of programs that crashed", admin: true, paths: &["%LOCALAPPDATA%\\CrashDumps", "%ProgramData%\\Microsoft\\Windows\\WER\\ReportArchive", "%ProgramData%\\Microsoft\\Windows\\WER\\ReportQueue", "%SystemRoot%\\LiveKernelReports", "%SystemRoot%\\Minidump"], hours: 24, only: "" },
    Place { id: "shader", title: "Graphics cache", about: "Games rebuild it and may stutter for the first minutes", admin: false, paths: &["%LOCALAPPDATA%\\D3DSCache", "%LOCALAPPDATA%\\NVIDIA\\DXCache", "%LOCALAPPDATA%\\NVIDIA\\GLCache", "%LOCALAPPDATA%\\AMD\\DxCache"], hours: 0, only: "" },
    Place { id: "thumbs", title: "Thumbnails", about: "File Explorer creates them again", admin: false, paths: &["%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer"], hours: 0, only: "thumbcache_" },
];

fn real(p: &str) -> Option<PathBuf> {
    let rest = p.strip_prefix('%')?;
    let (var, rest) = rest.split_once('%')?;
    let base = PathBuf::from(std::env::var_os(var)?);
    // An empty or odd variable must never turn this into the root of a drive
    (base.is_absolute() && base.components().count() >= 2).then(|| base.join(rest.trim_start_matches('\\')))
}

fn walk(p: &Path, old: Option<SystemTime>, only: &str, act: &mut impl FnMut(&Path, u64)) {
    use std::os::windows::fs::MetadataExt;
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
        let Ok(m) = e.path().symlink_metadata() else { continue };
        if m.file_attributes() & 0x400 != 0 { continue; } // a link to somewhere else
        if m.is_dir() { walk(&e.path(), old, only, act); act(&e.path(), 0); }
        else if e.file_name().to_string_lossy().starts_with(only) && old.is_none_or(|o| m.modified().is_ok_and(|t| t < o)) { act(&e.path(), m.len()); }
    }
}
fn each(id: &str, mut act: impl FnMut(&Path, u64)) {
    let Some(p) = PLACES.iter().find(|p| p.id == id) else { return };
    let old = (p.hours > 0).then(|| SystemTime::now() - Duration::from_secs(p.hours * 3600));
    for r in p.paths.iter().filter_map(|x| real(x)) { walk(&r, old, p.only, &mut act); }
}
pub fn size(id: &str) -> u64 { let mut n = 0; each(id, |_, s| n += s); n }
/// How much it has freed.
pub fn clean(id: &str) -> u64 {
    let mut n = 0;
    // A folder only goes when it is empty, which Windows itself checks
    each(id, |p, s| if p.is_dir() { let _ = std::fs::remove_dir(p); } else if std::fs::remove_file(p).is_ok() { n += s; });
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_variables_give_no_place() {
        assert!(real("%NOT_THERE_AT_ALL%\\x").is_none());
        assert!(real("C:\\Windows").is_none());
        for p in PLACES { for x in p.paths { if let Some(r) = real(x) { assert!(r.components().count() >= 4, "{r:?}"); } } }
    }
    #[test]
    fn links_are_not_followed_and_new_files_stay() {
        let d = std::env::temp_dir().join("AntiBloat.Clean");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a")).unwrap();
        std::fs::create_dir_all(d.join("outside")).unwrap();
        std::fs::write(d.join("outside/keep.txt"), "x").unwrap();
        std::fs::write(d.join("a/new.txt"), "x").unwrap();
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("a").join("link")).arg(d.join("outside")).output().unwrap().status.success();
        let mut seen = vec![];
        walk(&d.join("a"), None, "", &mut |p, _| seen.push(p.to_path_buf()));
        assert!(made && seen.len() == 1 && seen[0].ends_with("new.txt"), "{seen:?}");
        let mut old = 0;
        walk(&d.join("a"), Some(SystemTime::now() - Duration::from_secs(3600)), "", &mut |_, _| old += 1);
        assert_eq!(old, 0);
        std::fs::remove_dir(d.join("a").join("link")).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
}
