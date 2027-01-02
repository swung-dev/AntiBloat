//! Loads Discord's program from Discord: the setup it offers on its page, and the parts its own updater would load. The setup has to be signed by Discord, the parts have to be the ones in Discord's list (SHA-256).
//! The setup is never started. It carries a package with the program, and only that is taken out.
use super::{ICON, PROGRAM, bare, engines, good, home, no, put, stereo};
use crate::{files::pack, fox::{brand, signed}, sys::{fresh::sha256, net}};
use std::{io::Result, path::Path};

const HOSTS: &[&str] = &["updates.discord.com", "stable.dl2.discordapp.net"];
const LIST: &str = "https://updates.discord.com/distributions/app/manifests/latest?channel=stable&platform=win&arch=x64";
const FROM: &str = "https://stable.dl2.discordapp.net/distro/app/stable/win/x64/";
const MAKER: &str = "Discord Inc.";
/// Parts that stay away, also if Discord calls them needed. The first two are what two Discords on one PC would fight over: the port and the pipe other programs look for, which also open the browser for signing in, and the hook that is put into games. Krisp only runs in a program that Discord has signed. The others are clips, the overlays for games, the shop for games and its saves, NDI, and what only tells about the PC.
pub const WITHOUT: [&str; 11] = ["discord_rpc", "discord_hook", "discord_krisp", "discord_clips", "discord_desktop_overlay", "discord_overlay2", "discord_dispatch", "discord_cloudsync", "discord_ndi", "discord_sysimg", "discord_premap"];
/// Its updater, which would bring back what was taken out
const NOBODY: &[&str] = &["updater.node", "updater_bootstrap.exe", "updater_launcher.exe", "installer.db", r"resources\bootstrap"];

#[derive(Debug, PartialEq)]
pub(super) struct Part { pub(super) name: String, pub(super) url: String, pub(super) sha: String, pub(super) size: usize }
/// What Discord offers
#[derive(Debug, PartialEq)]
pub struct List { /** See `good` */ pub v: String, pub(super) host: String, pub(super) parts: Vec<Part> }

/// The newest version, asked at Discord
pub fn newest() -> std::result::Result<List, String> { list(&net::get(LIST, HOSTS, 4 << 20)?).ok_or_else(|| "Discord said something else than expected".into()) }
fn list(b: &[u8]) -> Option<List> {
    let j: serde_json::Value = serde_json::from_slice(b).ok()?;
    let host = |v: &serde_json::Value| Some(v["host_version"].as_array()?.iter().map(|n| n.as_u64().map(|n| n.to_string())).collect::<Option<Vec<_>>>()?.join("."));
    let (of, mut renewed) = (host(&j["full"])?, 0);
    let needed: Vec<&str> = j["required_modules"].as_array()?.iter().filter_map(|n| n.as_str()).collect();
    let all = j["modules"].as_object()?;
    if needed.is_empty() || needed.iter().any(|n| !all.contains_key(*n)) { return None; }
    let parts = all.iter().filter(|(n, _)| !WITHOUT.contains(&n.as_str())).map(|(name, m)| {
        // It becomes the name of a folder
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') { return None; }
        let m = &m["full"];
        let (n, url, sha) = (m["module_version"].as_u64()?, m["url"].as_str()?, m["package_sha256"].as_str()?);
        renewed += n;
        // Only from its own place, and only for this version
        (url == format!("{FROM}{}/{name}/{n}/full.distro", host(m)?) && sha.len() == 64).then(|| Part { name: name.clone(), url: url.into(), sha: sha.to_lowercase(), size: m["package_size"].as_u64().unwrap_or(0) as usize })
    }).collect::<Option<Vec<_>>>()?;
    let v = format!("{of}.{renewed}");
    good(&v).then_some(List { v, host: of, parts })
}
/// Where the archive with the package begins in the setup
fn inside(b: &[u8]) -> Option<usize> {
    (0..b.len().saturating_sub(30)).filter(|&i| b[i..].starts_with(b"PK\x03\x04")).find(|&i| b.get(i + 30..i + 30 + u16::from_le_bytes([b[i + 26], b[i + 27]]) as usize).is_some_and(|n| n.starts_with(b"Discord-") && n.ends_with(b".nupkg")))
}
fn unpack(from: &Path, to: &Path) -> Result<()> { std::fs::create_dir_all(to)?; pack::unpack(from, to, pack::SPARE, &mut |_, _| true).map(|_| ()).map_err(no) }
/// Loads a version and makes it the one in use. `on` hears how much of how much is there.
pub fn load(l: &List, on: &dyn Fn(usize, usize)) -> Result<()> {
    let (new, to) = (engines().join("new"), engines().join(&l.v));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let r = (|| {
        let rest: usize = l.parts.iter().map(|p| p.size).sum();
        let setup = new.join("setup.exe");
        let b = net::fetch(&format!("{FROM}{}/DiscordSetup.exe", l.host), HOSTS, 400 << 20, &|a, b| on(a, if b > 0 { b + rest } else { 0 })).map_err(no)?;
        std::fs::write(&setup, &b)?;
        if !signed::by(&setup, MAKER) { return Err(no("What arrived is not signed by Discord, so it was thrown away")); }
        let other = || no("Discord's setup looks different than expected");
        std::fs::write(new.join("setup.zip"), &b[inside(&b).ok_or_else(other)?..])?;
        let mut there = b.len();
        let all = there + rest;
        drop(b);
        unpack(&new.join("setup.zip"), &new.join("s"))?;
        let package = std::fs::read_dir(new.join("s"))?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "nupkg")).ok_or_else(other)?;
        unpack(&package, &new.join("p"))?;
        let d = new.join(r"p\lib\net45");
        if !signed::by(&d.join(PROGRAM.from), MAKER) { return Err(other()); }
        for n in NOBODY { let p = d.join(n); let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; }
        let res = d.join("resources");
        std::fs::rename(res.join("app.asar"), res.join("_app.asar"))?;
        let mut info: serde_json::Value = serde_json::from_slice(&std::fs::read(res.join("build_info.json"))?)?;
        // Discord's own switches for a copy that brings its parts along and is not renewed by itself
        for k in ["disableUpdater", "standaloneModules"] { info[k] = true.into(); }
        std::fs::write(res.join("build_info.json"), info.to_string())?;
        put(&d)?;
        brand::make(&PROGRAM, &d, &l.host, ICON)?;
        std::fs::remove_file(d.join(PROGRAM.from))?;
        let m = new.join("m");
        std::fs::create_dir_all(&m)?;
        for p in &l.parts {
            let b = net::fetch(&p.url, HOSTS, 100 << 20, &|a, _| on(there + a, all)).map_err(no)?;
            if sha256(&b) != p.sha { return Err(no(format!("{} is not what Discord has in its list, so it was thrown away", p.name))); }
            std::fs::write(m.join(format!("{}.distro", p.name)), &b)?;
            there += b.len();
        }
        on(all, all);
        if !bare(&d).arg("--hyper-unpack").arg(&m).status()?.success() { return Err(no("Discord's parts could not be unpacked")); }
        for p in &l.parts {
            let (from, to) = (m.join(&p.name), res.join("standalone_modules").join(&p.name));
            unpack(&m.join(format!("{}.tar", p.name)), &from)?;
            std::fs::create_dir_all(to.parent().unwrap_or(&res))?;
            std::fs::rename(from.join("files"), to)?;
        }
        voice(&res.join(r"standalone_modules\discord_voice"))?;
        put(&d)?;
        let _ = std::fs::remove_dir_all(&to);
        // A scanner may still look at the new files
        if !crate::was::until(10, || std::fs::rename(&d, &to).is_ok()) { std::fs::rename(&d, &to)?; }
        std::fs::write(home().join("engine.txt"), &l.v)
    })();
    let _ = std::fs::remove_dir_all(&new);
    r
}
/// Discord's part for voice, and beside it the one for stereo. If that does not fit, hCord works without it.
fn voice(d: &Path) -> Result<()> {
    let own = d.join("discord_voice.node");
    if !signed::by(&own, MAKER) { return Err(no("The part for voice is not signed by Discord, so it was thrown away")); }
    std::fs::rename(d.join("index.js"), d.join("discord.js"))?;
    let mut b = std::fs::read(own)?;
    match stereo::script(&std::fs::read_to_string(d.join("discord.js"))?) {
        Some(s) if stereo::wide(&mut b) => { std::fs::write(d.join("stereo.node"), b)?; std::fs::write(d.join("stereo.js"), s) }
        _ => { crate::log("cord: stereo does not fit this version of Discord"); Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(change: &dyn Fn(&mut serde_json::Value)) -> Vec<u8> {
        let m: serde_json::Map<_, _> = ["discord_voice", "discord_utils", "discord_clips", "discord_new"].iter().map(|n| (n.to_string(), serde_json::json!({ "full": { "host_version": [1, 0, 9275], "module_version": 1, "package_sha256": "A".repeat(64), "package_size": 10, "url": format!("{FROM}1.0.9275/{n}/1/full.distro") }, "deltas": [] }))).collect();
        let mut j = serde_json::json!({ "full": { "host_version": [1, 0, 9275], "url": "x" }, "modules": m, "required_modules": ["discord_voice"] });
        change(&mut j);
        j.to_string().into_bytes()
    }
    #[test]
    fn reads_the_list_of_discord() {
        let l = list(&answer(&|_| {})).unwrap();
        assert!(l.v == "1.0.9275.3" && l.host == "1.0.9275" && l.parts[0].sha == "a".repeat(64));
        // What is not wanted stays away, whatever Discord says, and a new part comes along
        let names = |b: &[u8]| { let mut n: Vec<String> = list(b).unwrap().parts.into_iter().map(|p| p.name).collect(); n.sort(); n };
        assert_eq!(names(&answer(&|_| {})), ["discord_new", "discord_utils", "discord_voice"]);
        assert_eq!(names(&answer(&|j| j["required_modules"] = serde_json::json!(["discord_clips", "discord_voice"]))).len(), 3);
        // One part was renewed
        assert_eq!(list(&answer(&|j| { let m = &mut j["modules"]["discord_voice"]["full"]; m["module_version"] = 3.into(); m["url"] = format!("{FROM}1.0.9275/discord_voice/3/full.distro").into(); })).unwrap().v, "1.0.9275.5");
    }
    #[test]
    fn takes_nothing_from_another_place() {
        for u in ["https://evil.example/distro/app/stable/win/x64/1.0.9275/discord_voice/1/full.distro", "http://stable.dl2.discordapp.net/distro/app/stable/win/x64/1.0.9275/discord_voice/1/full.distro", "https://stable.dl2.discordapp.net/distro/app/stable/win/x64/1.0.9275/discord_utils/1/full.distro"] { assert_eq!(list(&answer(&|j| j["modules"]["discord_voice"]["full"]["url"] = u.into())), None, "{u}"); }
        for f in [&(|j: &mut serde_json::Value| j["full"]["host_version"] = serde_json::json!(["..", "x"])) as &dyn Fn(&mut serde_json::Value), &|j| j["modules"]["discord_voice"] = serde_json::Value::Null, &|j| { j["modules"].as_object_mut().unwrap().remove("discord_voice"); }, &|j| { let p = j["modules"]["discord_voice"].clone(); j["modules"]["..\\x"] = p; }, &|j| j["modules"]["discord_voice"]["full"]["package_sha256"] = "".into()] { assert_eq!(list(&answer(f)), None); }
        assert!(list(b"<html>").is_none());
    }
    #[test]
    fn finds_the_package_in_the_setup() {
        let entry = |n: &str| [b"PK\x03\x04".as_slice(), &[0; 22], &(n.len() as u16).to_le_bytes(), &[0; 2], n.as_bytes()].concat();
        let b = [b"MZ PK\x03\x04 ".as_slice(), &[1; 40], &entry("other.txt"), &entry("Discord-1.0.9275-full.nupkg"), &[0; 40]].concat();
        assert_eq!(inside(&b), Some(8 + 40 + 30 + 9));
        assert!(inside(b"PK\x03\x04").is_none() && inside(&entry("other.txt")).is_none());
    }
    /// Loads the real one into the temp folder
    #[test]
    #[ignore = "needs the internet and 1 GB"]
    fn the_real_program() {
        net::REAL.store(true, std::sync::atomic::Ordering::SeqCst);
        let (l, t) = (newest().unwrap(), std::time::Instant::now());
        load(&l, &|a, b| if a == b { println!("{a} bytes in {:?}", t.elapsed()) }).unwrap();
        let (v, d) = super::super::engine().unwrap();
        println!("{v}, {:?}, {}", t.elapsed(), d.display());
        assert!(v == l.v && !d.join("Discord.exe").exists() && !d.join("updater.node").exists() && d.join(r"resources\standalone_modules\discord_voice\stereo.node").exists() && WITHOUT.iter().all(|n| !d.join(r"resources\standalone_modules").join(n).exists()));
        if std::env::var_os("KEEP").is_none() { std::fs::remove_dir_all(home()).unwrap(); }
    }
}
