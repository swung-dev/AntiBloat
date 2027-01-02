//! hCord on Discord's own native program, which Discord calls Phoenix. The PC loads it from Discord, as one package from the same public list Discord's updater asks, and checks it: SHA-256 from that list, and the signature of Discord on every program in it.
//! What starts it and what stands inside of it (colours, plugins, stereo) is a project of its own under the GPL, see `ours.rs`. Hyper only calls its `hCord.exe`. Whoever switches it off gets the other hCord, see `mod.rs`.
//!
//!     Cord/native/hcord.exe, hcord.dll    that project
//!     Cord/native/engine/<version>/       Discord's program, and hCord.exe as the way in
//!     Cord/native/data/                   the profile
use super::{ICON, List, home, load::Part, no, ours};
use crate::{fox::{brand::{self, Brand}, signed}, sys::{fresh::sha256, net}};
use std::{io::Result, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const HOSTS: &[&str] = &["updates.discord.com", "stable.dl2.discordapp.net"];
const LIST: &str = "https://updates.discord.com/distributions/phoenix/manifests/latest?channel=stable&platform=win&arch=x64";
const FROM: &str = "https://stable.dl2.discordapp.net/distro/phoenix/stable/win/x64/";
const MAKER: &str = "Discord Inc.";
const WAY_IN: &str = "hCord.exe";
const PROGRAM: Brand = Brand { from: "Discord.exe", to: "hCordApp.exe", name: "hCord", rights: super::PROGRAM.rights };
/// What is not taken over: help for the overlay, which looks into games, a service of Windows, reports about crashes, and Krisp, which only works in an unchanged program of Discord
const WITHOUT: [&str; 11] = ["DiscordHook.dll", "DiscordHook64.dll", "DiscordHookHelper.exe", "DiscordHookHelper64.exe", "DiscordSystemHelper.exe", "Discord Helper (Crash Handler).exe", "krisp-bvc-o-pro-v3.kef", "krisp-nc-o-lite-v1.kef", "krisp-nc-o-med-v7.kef", "krisp-nc-o-nb-v2.kef", "krisp-vad-o-v2.kef"];

pub(super) fn root() -> PathBuf { home().join("native") }
fn engines() -> PathBuf { root().join("engine") }
/// Nobody chose the other hCord, see `use_it`
pub fn wanted() -> bool { super::wishes()["native"] != false }
/// Whether hCord uses this program, or the one most people have
pub fn use_it(on: bool) -> Result<()> { let mut j = super::wishes(); j["native"] = on.into(); std::fs::create_dir_all(home())?; std::fs::write(home().join("hcord.json"), j.to_string()) }
/// Whether hCord is open
pub(super) fn runs_now() -> bool { engine().is_some_and(|(_, d)| runs(&d)) }
pub fn engine() -> Option<(String, PathBuf)> { let v = std::fs::read_to_string(root().join("engine.txt")).ok()?.trim().to_string(); let d = engines().join(&v); (super::good(&v) && d.join(PROGRAM.to).is_file()).then_some((v, d)) }
/// Windows lets nobody write into a program that runs
fn runs(d: &Path) -> bool { let p = d.join(PROGRAM.to); p.is_file() && std::fs::OpenOptions::new().write(true).open(p).is_err() }

pub fn newest() -> std::result::Result<List, String> { list(&net::get(LIST, HOSTS, 1 << 20)?).ok_or_else(|| "Discord said something else than expected".into()) }
/// Whether this version was given up before, see `choose`
pub fn given_up(v: &str) -> bool { std::fs::read_to_string(root().join("not.txt")).is_ok_and(|s| s.trim() == v) }
fn list(b: &[u8]) -> Option<List> {
    let j: serde_json::Value = serde_json::from_slice(b).ok()?;
    let j = &j["full"];
    let host = j["host_version"].as_array()?.iter().map(|n| n.as_u64().map(|n| n.to_string())).collect::<Option<Vec<_>>>()?.join(".");
    let (url, sha, size) = (j["url"].as_str()?, j["package_sha256"].as_str()?.to_lowercase(), j["package_size"].as_u64()? as usize);
    // Only from its own place, and only for this version
    let fits = url == format!("{FROM}{host}/full.distro") && sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) && (1..1 << 30).contains(&size);
    let v = format!("{host}.0");
    (fits && super::good(&v)).then(|| List { v, host, parts: vec![Part { name: "phoenix".into(), url: url.into(), sha, size }] })
}
fn call(program: &Path, d: &Path) -> Command { let mut c = Command::new(program); c.current_dir(d).creation_flags(CREATE_NO_WINDOW.0); c }
/// Loads a version and makes it the one in use. `on` hears how much of how much is there.
pub fn load(l: &List, on: &dyn Fn(usize, usize)) -> Result<()> {
    if !ours::there() { ours::load(on).map_err(no)?; if !ours::there() { return Err(ours::missing()); } }
    let p = l.parts.first().ok_or_else(|| no("Discord offers no program"))?;
    let b = net::fetch(&p.url, HOSTS, p.size + 1, &|a, _| on(a.min(p.size - 1), p.size)).map_err(no)?;
    if sha256(&b) != p.sha { return Err(no("What arrived is not what Discord has in its list, so it was thrown away")); }
    put(&b, l)?;
    on(p.size, p.size);
    Ok(())
}
/// Unpacks a checked package, and makes hCord out of it
fn put(package: &[u8], l: &List) -> Result<()> {
    let (new, to) = (engines().join("new"), engines().join(&l.v));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let r = (|| {
        let (file, d) = (new.join("package"), new.join("p"));
        std::fs::write(&file, package)?;
        let out = call(&root().join("hcord.exe"), &new).arg("--hcord-unpack").arg(&file).arg(&d).output()?;
        if !out.status.success() { return Err(no(format!("Discord's package could not be unpacked: {}", String::from_utf8_lossy(&out.stderr).trim()))); }
        std::fs::remove_file(file)?;
        for n in WITHOUT { let _ = std::fs::remove_file(d.join(n)); }
        // Every program in it has to be one of Discord
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|e| e == "exe" || e == "dll") && !signed::by(&p, MAKER) { return Err(no(format!("{} is not signed by Discord, so it was thrown away", e.file_name().to_string_lossy()))); }
        }
        brand::make(&PROGRAM, &d, &l.host, ICON)?;
        std::fs::remove_file(d.join(PROGRAM.from))?;
        std::fs::copy(root().join("hcord.exe"), d.join(WAY_IN))?;
        let _ = std::fs::remove_dir_all(&to);
        // A scanner may still look at the new files
        if !crate::was::until(10, || std::fs::rename(&d, &to).is_ok()) { std::fs::rename(&d, &to)?; }
        std::fs::write(root().join("engine.txt"), &l.v)
    })();
    let _ = std::fs::remove_dir_all(&new);
    r
}
/// What `name` in the folder of hCord's part says
fn note(name: &str) -> Option<String> { std::fs::read_to_string(root().join(r"data\hcord").join(name)).ok().map(|s| s.trim().to_string()) }
/// A new version of Discord's program has to prove itself: hCord's part writes `works.txt` after it has run for a while with stereo. One that was started three times and never got that far gives way to the one before, and is not loaded again. Three times, because somebody may have closed it early.
fn choose(now: &str, works: Option<&str>, tries: usize, there: &[String]) -> Option<String> {
    let before = works.filter(|w| *w != now && there.iter().any(|t| t == w))?;
    (tries >= 3).then(|| before.to_string())
}
fn prove() -> Result<()> {
    let Some((v, _)) = engine() else { return Ok(()) };
    let there: Vec<String> = std::fs::read_dir(engines())?.flatten().filter(|e| e.path().join(PROGRAM.to).is_file()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    // "2.0.102170.0 2": started twice
    let tries = note("tried.txt").and_then(|t| t.strip_prefix(&v).and_then(|n| n.trim().parse().ok())).unwrap_or(0);
    match choose(&v, note("works.txt").as_deref(), tries, &there) {
        Some(old) => { crate::log(&format!("cord: {v} did not work, back to {old}")); std::fs::write(root().join("not.txt"), &v)?; std::fs::write(root().join("engine.txt"), old) }
        None => std::fs::create_dir_all(root().join(r"data\hcord")).and_then(|()| std::fs::write(root().join(r"data\hcord\tried.txt"), format!("{v} {}", tries + 1))),
    }
}
/// Starts it, or shows the one that runs
pub fn start(quiet: bool) -> Result<()> {
    if let Err(e) = ours::swap() { crate::log(&format!("cord: the newer part has to wait: {e}")); }
    if engine().is_some_and(|(_, d)| !runs(&d)) { prove()?; }
    let (v, d) = engine().ok_or_else(|| no("The program of Discord is missing"))?;
    if !runs(&d) {
        // The way in may be newer than the program
        let (ours, there) = (std::fs::read(root().join("hcord.exe"))?, std::fs::read(d.join(WAY_IN)).ok());
        if there.as_ref() != Some(&ours) { std::fs::write(d.join(WAY_IN), ours)?; }
        // The one before stays until this one has proven itself
        if note("works.txt").as_deref() == Some(&v) { for e in std::fs::read_dir(engines())?.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n != "new" && super::newer(&v, &n) { let _ = std::fs::remove_dir_all(e.path()); } } }
    }
    look();
    let mut c = call(&d.join(WAY_IN), &d);
    if quiet { c.arg("--start-minimized"); }
    let out = c.output()?;
    if out.status.success() { Ok(()) } else { Err(no(String::from_utf8_lossy(&out.stderr).trim().to_string())) }
}
/// The colours of Hyper. One that runs looks at the file by itself.
pub fn look() {
    let d = root().join(r"data\hcord");
    if !root().exists() { return; }
    let (s, f) = (crate::fox::colours().to_string(), d.join("look.json"));
    if !std::fs::read_to_string(&f).is_ok_and(|o| o == s) { let _ = std::fs::create_dir_all(&d).and_then(|()| std::fs::write(f, s)); }
}
/// Ends the one that runs. `false`: it did not go.
pub fn quit() -> bool {
    let Some((_, d)) = engine() else { return true };
    if !runs(&d) { return true; }
    let _ = call(&d.join(WAY_IN), &d).arg("--hcord-quit").status();
    crate::was::until(15, || !runs(&d))
}
pub fn profile() -> PathBuf { root().join("data") }
/// Hyper is uninstalled. The sign-in stays with what the user has saved.
pub fn leave() {
    quit();
    let _ = std::fs::remove_dir_all(engines());
    ours::leave();
    let _ = std::fs::remove_file(root().join("engine.txt"));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(change: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let mut j = serde_json::json!({ "full": { "host_version": [2, 0, 102170], "package_sha256": "A".repeat(64), "package_size": 231358939, "url": format!("{FROM}2.0.102170/full.distro") }, "deltas": [], "modules": {}, "required_modules": [] });
        change(&mut j);
        j.to_string().into_bytes()
    }
    #[test]
    fn reads_the_list_of_discord() {
        let l = list(&answer(&|_| {})).unwrap();
        assert!(l.v == "2.0.102170.0" && l.host == "2.0.102170" && l.parts.len() == 1 && l.parts[0].sha == "a".repeat(64));
        assert!(super::super::good(&l.v) && super::super::newer("2.0.102999.0", &l.v));
    }
    #[test]
    fn takes_nothing_from_another_place() {
        for u in ["https://evil.example/distro/phoenix/stable/win/x64/2.0.102170/full.distro", "http://stable.dl2.discordapp.net/distro/phoenix/stable/win/x64/2.0.102170/full.distro", "https://stable.dl2.discordapp.net/distro/phoenix/stable/win/x64/2.0.1/full.distro"] { assert!(list(&answer(&|j| j["full"]["url"] = u.into())).is_none(), "{u}"); }
        for f in [&(|j: &mut serde_json::Value| j["full"]["host_version"] = serde_json::json!(["..", "x"])) as &dyn Fn(&mut serde_json::Value), &|j| j["full"]["package_sha256"] = "abc".into(), &|j| j["full"]["package_size"] = 0.into(), &|j| j["full"] = serde_json::Value::Null] { assert!(list(&answer(f)).is_none()); }
    }
    /// Two Discords on one PC: what both would fight over, and what reaches into games, is not taken over
    #[test]
    fn it_keeps_to_itself() {
        for n in ["DiscordHook64.dll", "DiscordSystemHelper.exe", "Discord Helper (Crash Handler).exe"] { assert!(WITHOUT.contains(&n), "{n}"); }
        assert!(super::super::ours(r"c:\users\x\appdata\local\hyper desktop\cord\native\engine\2.0.1.0\hcordapp.exe") && !super::super::ours(r"c:\users\x\appdata\local\discord\phoenix-2.0.1\discord.exe"));
    }
    #[test]
    fn a_version_that_does_not_work_gives_way() {
        let there = ["2.0.1.0".to_string(), "2.0.2.0".to_string()];
        // New: it gets its chance. Tried and never said that it works: the one before. Proven: it stays.
        assert_eq!(choose("2.0.2.0", Some("2.0.1.0"), 2, &there), None);
        assert_eq!(choose("2.0.2.0", Some("2.0.1.0"), 3, &there).as_deref(), Some("2.0.1.0"));
        assert_eq!(choose("2.0.2.0", Some("2.0.2.0"), 9, &there), None);
        // Nothing to go back to
        assert_eq!(choose("2.0.2.0", None, 9, &there), None);
        assert_eq!(choose("2.0.2.0", Some("2.0.0.0"), 9, &there), None);
    }
    #[test]
    fn after_three_tries_the_one_before_starts() {
        crate::monkey::apart("prove");
        for v in ["2.0.1.0", "2.0.2.0"] { let d = engines().join(v); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join(PROGRAM.to), "x").unwrap(); }
        let now = || engine().unwrap().0;
        std::fs::write(root().join("engine.txt"), "2.0.2.0").unwrap();
        std::fs::create_dir_all(root().join(r"data\hcord")).unwrap();
        std::fs::write(root().join(r"data\hcord\works.txt"), "2.0.1.0").unwrap();
        for _ in 0..3 { prove().unwrap(); assert_eq!(now(), "2.0.2.0"); }
        prove().unwrap();
        assert!(now() == "2.0.1.0" && given_up("2.0.2.0") && !given_up("2.0.3.0"));
        // The old one is known to work and stays, however often it is started
        for _ in 0..5 { prove().unwrap(); assert_eq!(now(), "2.0.1.0"); }
    }
    /// AB_PHOENIX: a package of Discord, AB_HCORD: the folder with hcord.exe and hcord.dll
    #[test]
    #[ignore]
    fn the_real_program() {
        crate::monkey::apart("phoenix");
        let (p, h) = (std::env::var("AB_PHOENIX").unwrap(), PathBuf::from(std::env::var("AB_HCORD").unwrap()));
        std::fs::create_dir_all(root()).unwrap();
        for n in ["hcord.exe", "hcord.dll"] { std::fs::copy(h.join(n), root().join(n)).unwrap(); }
        let b = std::fs::read(p).unwrap();
        let l = List { v: "2.0.102170.0".into(), host: "2.0.102170".into(), parts: vec![] };
        let t = std::time::Instant::now();
        put(&b, &l).unwrap();
        let (v, d) = engine().unwrap();
        assert!(ours::there() && wanted() && v == l.v && !d.join("Discord.exe").exists() && WITHOUT.iter().all(|n| !d.join(n).exists()) && d.join(WAY_IN).is_file());
        println!("{} after {:.1} s", d.display(), t.elapsed().as_secs_f32());
    }
}
