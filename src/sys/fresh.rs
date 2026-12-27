//! Looks for a newer AntiBloat, if the user wants that, and puts it in place. One question to GitHub, which says nothing about who asks.
use super::net;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct News { pub version: String, pub zip: String, pub sum: String }
/// Address of the only place that is ever asked.
pub const WHERE: &str = "https://api.github.com/repos/swung-dev/AntiBloat/releases/latest";

const HOSTS: [&str; 2] = ["api.github.com", "github.com"];
/// 1.10.0 is newer than 1.9.3.
fn newer(a: &str, b: &str) -> bool { let p = |s: &str| s.trim_start_matches('v').split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(); p(a) > p(b) }
fn read(t: &str) -> Option<News> {
    let v: serde_json::Value = serde_json::from_str(t).ok()?;
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    let of = |end: &str| v["assets"].as_array()?.iter().filter_map(|a| a["browser_download_url"].as_str()).find(|u| u.ends_with(end) && u.starts_with("https://github.com/swung-dev/AntiBloat/releases/download/")).map(String::from);
    Some(News { zip: of(".zip")?, sum: of(".zip.sha256")?, version })
}
/// `None`: this is the newest.
pub fn look() -> Result<Option<News>, String> {
    if crate::DRY { return Err("not in a test".into()); }
    let t = String::from_utf8_lossy(&net::get(WHERE, &HOSTS, 1 << 20)?).to_string();
    let n = read(&t).ok_or("GitHub said something else than expected")?;
    Ok(newer(&n.version, env!("CARGO_PKG_VERSION")).then_some(n))
}
fn sha256(b: &[u8]) -> String { use windows::Win32::Security::Cryptography::*; let mut o = [0u8; 32]; unsafe { let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o); } super::web::hex(&o) }
/// Loads it, compares the sum that stands beside it, unpacks it and lets it install itself. The old program stays as `AntiBloat.old.exe`.
pub fn take(n: &News) -> Result<(), String> {
    if crate::DRY { return Err("not in a test".into()); }
    let zip = net::get(&n.zip, &HOSTS, 64 << 20)?;
    let sum = String::from_utf8_lossy(&net::get(&n.sum, &HOSTS, 4096)?).split_whitespace().next().unwrap_or("").to_lowercase();
    if sum.len() != 64 || sha256(&zip) != sum { return Err("The file is not the one that belongs to this version, so it was thrown away".into()); }
    let d = std::env::temp_dir().join(format!("AntiBloat-{}", n.version));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("new.zip"), &zip).map_err(|e| e.to_string())?;
    unpack(&d.join("new.zip"), &d)?;
    let exe = find(&d, 3).ok_or("there is no AntiBloat in it")?;
    if let Some(p) = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Programs\AntiBloat\AntiBloat.exe")) && p.exists() { let _ = std::fs::copy(&p, crate::config::home().join("AntiBloat.old.exe")); }
    super::start(&exe.to_string_lossy(), "--install");
    Ok(())
}
/// With the tar of Windows, which knows zip files as well.
fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or(r"C:\Windows".into())).join(r"System32\tar.exe");
    let s = std::process::Command::new(tar).arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(0x0800_0000).status().map_err(|e| e.to_string())?;
    if s.success() { Ok(()) } else { Err("the file could not be unpacked".into()) }
}
fn find(d: &Path, deep: u32) -> Option<PathBuf> { let l: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).collect(); l.iter().find(|p| p.file_name().is_some_and(|n| n == "AntiBloat.exe")).cloned().or_else(|| if deep > 0 { l.iter().filter(|p| p.is_dir()).find_map(|p| find(p, deep - 1)) } else { None }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_answers() {
        for (a, b, r) in [("1.10.0", "1.9.3", true), ("v1.9.0", "1.9.0", false), ("1.9.0", "1.9.1", false), ("2.0", "1.99.99", true), ("x", "1.0.0", false)] { assert_eq!(newer(a, b), r, "{a} {b}"); }
        let u = "https://github.com/swung-dev/AntiBloat/releases/download/v9.9.9/AntiBloat-9.9.9.zip";
        let t = |zip: &str| format!(r#"{{"tag_name":"v9.9.9","assets":[{{"browser_download_url":"{zip}.sha256"}},{{"browser_download_url":"{zip}"}}]}}"#);
        assert_eq!(read(&t(u)), Some(News { version: "9.9.9".into(), zip: u.into(), sum: format!("{u}.sha256") }));
        for bad in ["", "{}", "[]", &t("https://evil.example/AntiBloat-9.9.9.zip"), &t("http://github.com/swung-dev/AntiBloat/releases/download/a.zip"), &t("https://github.com/other/AntiBloat/releases/download/v1/a.zip")] { assert_eq!(read(bad), None, "{bad}"); }
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn unpacks_and_finds() {
        let d = std::env::temp_dir().join(format!("antibloat-fresh-{}", std::process::id()));
        std::fs::create_dir_all(d.join("in").join("AntiBloat")).unwrap();
        std::fs::write(d.join("in").join("AntiBloat").join("AntiBloat.exe"), "not really").unwrap();
        let tar = r"C:\Windows\System32\tar.exe";
        assert!(std::process::Command::new(tar).args(["-a", "-cf"]).arg(d.join("a.zip")).arg("-C").arg(d.join("in")).arg("AntiBloat").status().unwrap().success());
        std::fs::create_dir_all(d.join("out")).unwrap();
        unpack(&d.join("a.zip"), &d.join("out")).unwrap();
        assert!(find(&d.join("out"), 3).unwrap().ends_with(r"AntiBloat\AntiBloat.exe") && unpack(&d.join("none.zip"), &d).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
