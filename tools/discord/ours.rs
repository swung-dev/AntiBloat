//! hCord's own part: `hcord.exe` and `hcord.dll`, a project of its own (https://github.com/swung-dev/hCord, GPL). It comes along with the download of Hyper-Suite, in the folder `hCord` beside the program, and newer ones come from the releases of that project.
//!
//!     Cord/native/hcord.exe, hcord.dll, version.txt    the one in use
//!     Cord/native/next/                                a newer one, which takes its place at the next start
use super::{native::{root, runs_now}, no};
use crate::sys::{fresh::sha256, net};
use std::{io::Result, path::{Path, PathBuf}};

const PARTS: [&str; 2] = ["hcord.exe", "hcord.dll"];
const VERSION: &str = "version.txt";
const LATEST: &str = "https://api.github.com/repos/swung-dev/hCord/releases/latest";
const FROM: &str = "https://github.com/swung-dev/hCord/releases/download/";
const MOST: usize = 200 << 20;

/// "1.0.0". The parts from before there were numbers count as older than all of them
fn version(d: &Path) -> Option<String> { PARTS.iter().all(|n| d.join(n).is_file()).then(|| std::fs::read_to_string(d.join(VERSION)).ok().map(|v| v.trim().to_string()).filter(|v| good(v)).unwrap_or_else(|| "0.0.0".into())) }
fn good(v: &str) -> bool { v.split('.').count() == 3 && v.split('.').all(|n| (1..6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())) }
fn next() -> PathBuf { root().join("next") }
pub fn there() -> bool { version(&root()).is_some() }

/// A whole set into `next`. The version is written last, so half a set is never taken for one
fn lay(version: &str, parts: &[(&str, Vec<u8>)]) -> Result<()> {
    let d = next();
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    for (n, b) in parts { std::fs::write(d.join(n), b)?; }
    std::fs::write(d.join(VERSION), version)
}
/// What lies in `next` takes its place, if it is newer and nobody is using the old one
pub fn swap() -> Result<()> {
    let d = next();
    let Some(new) = version(&d).filter(|_| d.join(VERSION).is_file()) else { return Ok(()) };
    if version(&root()).is_some_and(|old| !crate::sys::fresh::newer(&new, &old)) { let _ = std::fs::remove_dir_all(d); return Ok(()); }
    if runs_now() { return Ok(()); }
    for n in PARTS.iter().chain([&VERSION]) { std::fs::rename(d.join(n), root().join(n))?; }
    let _ = std::fs::remove_dir_all(d);
    crate::log(&format!("cord: our part is {new} now"));
    Ok(())
}
/// The one that came along with the download, if it is newer than the one in use
pub fn bring(program: &Path) -> Result<()> {
    let Some(d) = program.parent().map(|p| p.join("hCord")) else { return Ok(()) };
    let Some(new) = version(&d) else { return Ok(()) };
    if version(&root()).is_some_and(|old| !crate::sys::fresh::newer(&new, &old)) { return Ok(()); }
    let read = |n: &'static str| std::fs::read(d.join(n)).map(|b| (n, b));
    lay(&new, &[read(PARTS[0])?, read(PARTS[1])?])?;
    swap()
}

/// Version, and for each part its address, SHA-256 and size
type Offer = (String, Vec<(&'static str, String, String, usize)>);
fn offer(b: &[u8]) -> Option<Offer> {
    let j: serde_json::Value = serde_json::from_slice(b).ok()?;
    let v = j["tag_name"].as_str()?.strip_prefix('v').filter(|v| good(v))?.to_string();
    let parts = PARTS.iter().map(|n| {
        let a = j["assets"].as_array()?.iter().find(|a| a["name"] == *n)?;
        let (url, sha, size) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase(), a["size"].as_u64()? as usize);
        // Only from its own place, and only for this version
        (url == format!("{FROM}v{v}/{n}") && sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) && (1..MOST).contains(&size)).then(|| (*n, url.to_string(), sha, size))
    }).collect::<Option<Vec<_>>>()?;
    Some((v, parts))
}
/// Loads the newest one, if it is newer than what is there. `on` hears how much of how much is there. `false`: nothing newer
pub fn load(on: &dyn Fn(usize, usize)) -> std::result::Result<bool, String> {
    let (v, parts) = offer(&net::get(LATEST, &["api.github.com"], 1 << 20)?).ok_or("GitHub said something else than expected")?;
    if [root(), next()].iter().filter_map(|d| version(d)).any(|have| !crate::sys::fresh::newer(&v, &have)) { return Ok(false); }
    let (all, mut before, mut got) = (parts.iter().map(|p| p.3).sum(), 0, vec![]);
    for (n, url, sha, size) in &parts {
        let b = net::fetch(url, &["github.com"], size + 1, &|a, _| on(before + a, all))?;
        if sha256(&b) != *sha { return Err("What arrived is not what the release page of hCord names, so it was thrown away".into()); }
        before += size;
        got.push((*n, b));
    }
    lay(&v, &got).and_then(|()| swap()).map_err(|e| e.to_string())?;
    Ok(true)
}
/// Hyper is uninstalled
pub fn leave() {
    let _ = std::fs::remove_dir_all(next());
    for n in PARTS.iter().chain([&VERSION]) { let _ = std::fs::remove_file(root().join(n)); }
}
pub fn missing() -> std::io::Error { no("hCord's own part is missing. Is there a connection to the internet?") }

#[cfg(test)]
mod tests {
    use super::*;
    fn set(d: &Path, v: Option<&str>, what: &str) { std::fs::create_dir_all(d).unwrap(); for n in PARTS { std::fs::write(d.join(n), what).unwrap(); } if let Some(v) = v { std::fs::write(d.join(VERSION), v).unwrap(); } }
    fn now() -> (Option<String>, String) { (version(&root()), std::fs::read_to_string(root().join("hcord.dll")).unwrap_or_default()) }
    #[test]
    fn it_comes_along_and_never_goes_back() {
        crate::monkey::apart("ours");
        let _ = std::fs::remove_dir_all(root());
        let unpacked = root().with_file_name("unpacked");
        let program = unpacked.join("HyperDesktop.exe");
        // The program alone: nothing happens
        bring(&program).unwrap();
        assert!(!there());
        set(&unpacked.join("hCord"), Some("1.2.0"), "new");
        bring(&program).unwrap();
        assert!(now() == (Some("1.2.0".into()), "new".into()) && !next().exists());
        // An older download does not take a newer one away, and neither does the same once more
        for v in ["1.1.9", "1.2.0"] { set(&unpacked.join("hCord"), Some(v), "old"); bring(&program).unwrap(); assert_eq!(now().1, "new", "{v}"); }
        // One without a number is from before, so any with a number is newer
        std::fs::remove_file(root().join(VERSION)).unwrap();
        bring(&program).unwrap();
        assert_eq!(now(), (Some("1.2.0".into()), "old".into()));
        let _ = std::fs::remove_dir_all(unpacked);
    }
    #[test]
    fn half_a_set_is_not_taken() {
        crate::monkey::apart("half");
        let _ = std::fs::remove_dir_all(root());
        set(&root(), Some("1.0.0"), "old");
        set(&next(), None, "cut off");
        swap().unwrap();
        assert_eq!(now(), (Some("1.0.0".into()), "old".into()));
        std::fs::write(next().join(VERSION), "1.0.1").unwrap();
        swap().unwrap();
        assert!(now() == (Some("1.0.1".into()), "cut off".into()) && !next().exists());
    }
    /// The release on GitHub, as a PC without hCord loads it
    #[test]
    #[ignore = "asks GitHub, about 40 MB"]
    fn the_real_release() {
        crate::monkey::apart("release");
        net::REAL.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(root());
        let most = std::cell::Cell::new((0, 0));
        assert!(load(&|a, b| most.set((a, b))).unwrap() && there() && !next().exists());
        assert!(most.get().0 == most.get().1 && most.get().0 > 10 << 20, "{:?}", most.get());
        println!("{:?}", version(&root()));
        // A second time there is nothing newer
        assert!(!load(&|_, _| {}).unwrap());
    }
    #[test]
    fn takes_only_what_its_release_page_names() {
        let page = |change: &dyn Fn(&mut serde_json::Value)| {
            let part = |n: &str| serde_json::json!({ "name": n, "size": 40_000_000, "digest": format!("sha256:{}", "A".repeat(64)), "browser_download_url": format!("{FROM}v1.4.0/{n}") });
            let mut j = serde_json::json!({ "tag_name": "v1.4.0", "assets": [part("hcord.dll"), part("other.zip"), part("hcord.exe")] });
            change(&mut j);
            offer(j.to_string().as_bytes())
        };
        let (v, parts) = page(&|_| {}).unwrap();
        assert!(v == "1.4.0" && parts.iter().map(|p| p.0).eq(PARTS) && parts[1].2 == "a".repeat(64));
        for bad in [&(|j: &mut serde_json::Value| j["tag_name"] = "v1.4.0/../x".into()) as &dyn Fn(&mut serde_json::Value), &|j| j["tag_name"] = "v1.5.0".into(), &|j| j["assets"][0]["digest"] = "md5:1".into(), &|j| j["assets"][0]["digest"] = serde_json::Value::Null, &|j| j["assets"][2]["browser_download_url"] = "https://github.com/evil/hCord/releases/download/v1.4.0/hcord.exe".into(), &|j| j["assets"][0]["size"] = 0.into(), &|j| j["assets"] = serde_json::json!([])] { assert!(page(bad).is_none()); }
        assert!(offer(b"<html>").is_none());
    }
}
