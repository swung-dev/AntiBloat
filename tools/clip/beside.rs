//! Whether another program keeps the last seconds as well. Two of them pack every picture twice, for nothing. Only looks: nothing of theirs is changed.
use super::{key::Key, obs};
use crate::{config::Clip, sys::{procs::{self, Lister, Raw}, reg::{self, Root}, stats}};
use std::time::Duration;
use windows::Win32::System::Threading::PROCESS_QUERY_INFORMATION;

/// Programs that record or send the screen: file name in small letters, `*` for any end, and what people call them. Only those are asked what they do on the card, never a game: some watch over who opens them.
const KNOWN: [(&str, &str); 21] = [
    ("obs64", "OBS"), ("obs32", "OBS"), ("discord*", "Discord"), ("hcord*", "hCord"), ("nvidia *", "NVIDIA"), ("nvcontainer", "NVIDIA"), ("nvsphelper*", "NVIDIA"), ("amdrsserv", "AMD"), ("radeonsoftware", "AMD"), ("gamebar*", "Xbox Game Bar"), ("bcastdvr*", "Xbox Game Bar"),
    ("medal", "Medal"), ("medalencoder", "Medal"), ("overwolf*", "Overwolf"), ("outplayed", "Outplayed"), ("steelseries*", "SteelSeries"), ("streamlabs*", "Streamlabs"), ("xsplit.*", "XSplit"), ("bdcam", "Bandicam"), ("action", "Action!"), ("steam", "Steam"),
];
fn called(file: &str) -> Option<&'static str> {
    let f = file.to_lowercase();
    let f = f.strip_suffix(".exe").unwrap_or(&f);
    KNOWN.iter().find(|k| k.0.strip_suffix('*').map_or(f == k.0, |k| f.starts_with(k))).map(|k| k.1)
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Beside { /** Set up to keep a replay, and running */ pub keeps: Option<&'static str>, /** Who else does something with one of our keys, and which */ pub key: Option<(&'static str, String)>, /** Packs a film on the card right now: a replay, a recording or a stream */ pub packs: Option<&'static str> }
impl Beside {
    /// For the settings. Empty: nobody.
    pub fn says(&self) -> String {
        match (self.keeps, &self.key, self.packs) {
            (Some(n), k, _) => format!("{n} keeps a replay too{}. One of the two is enough", k.as_ref().map_or(String::new(), |k| format!(", with the same key ({})", k.1))),
            (_, Some((n, k)), _) => format!("{n} uses {k} as well, so both of them act on it"),
            (_, _, Some(n)) => format!("{n} records or streams right now. The graphics card does both"),
            _ => String::new(),
        }
    }
}

/// Switches of others in the registry
struct Marks { /** Xbox Game Bar: "Record what happened" */ windows: bool, /** Instant Replay. NVIDIA describes it nowhere; it is 1 while that is on. */ nvidia: bool }
fn marks() -> Marks {
    const DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
    let on = |n: &str| reg::user_dword(DVR, n);
    Marks {
        windows: on("HistoricalCaptureEnabled") == Some(1) && on("AppCaptureEnabled") != Some(0) && reg::dword(Root::Machine, r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR") != Some(0),
        nvidia: reg::read(Root::User, r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS", "{1B1D3DAA-601D-49E5-8508-81736CA28C6D}").is_some_and(|v| v.data.first() == Some(&1)),
    }
}
/// `obs`: how OBS is set up. `runs`: file names of what runs.
fn judge(m: &Marks, obs: Option<&obs::Obs>, runs: &[String], c: &Clip) -> Beside {
    let there = |n: &str| runs.iter().any(|r| called(r) == Some(n));
    // The part of NVIDIA that hears its keys
    let overlay = runs.iter().any(|r| { let r = r.to_lowercase(); r.starts_with("nvidia overlay") || r.starts_with("nvidia share") });
    let ours = [&c.key_save, &c.key_film].map(|k| Key::parse(k));
    let obs = obs.filter(|_| there("OBS"));
    let theirs = obs.map_or(vec![], |o| vec![("OBS", o.save.filter(|_| o.seconds.is_some())), ("OBS", o.film)]).into_iter().chain([("NVIDIA", Key::parse("Alt + F10")), ("NVIDIA", Key::parse("Alt + F9"))].into_iter().filter(|_| overlay));
    let keeps = if obs.is_some_and(|o| o.seconds.is_some()) { Some("OBS") } else if m.nvidia && overlay { Some("NVIDIA") } else if m.windows { Some("Xbox Game Bar") } else { None };
    let mut keys = theirs.filter_map(|(n, k)| Some((n, k.filter(|k| ours.contains(&Some(*k)))?.text())));
    Beside { keeps, key: keys.find(|k| keeps.is_none_or(|n| n == k.0)), packs: None }
}
/// Which of them use the encoder of a card. Asks the card first: when it packs nothing but ours, nobody else is asked.
fn packing(l: &[Raw]) -> Option<&'static str> {
    let nodes: Vec<([u32; 2], u32)> = stats::all_cards().into_iter().flat_map(|c| { let l = c.luid; c.engines.into_iter().filter(|e| e.1 == "Video encode").map(move |e| (l, e.0)) }).collect();
    let ran = |p: usize| nodes.iter().filter_map(|n| stats::engine_ran(n.0, n.1, p)).sum::<u64>();
    let open = |id| procs::open(id, PROCESS_QUERY_INFORMATION);
    let me = open(std::process::id());
    // All of it without ours
    let others = || ran(0).saturating_sub(me.as_ref().map_or(0, |m| ran(m.0.0 as usize)));
    let before = others();
    std::thread::sleep(Duration::from_millis(1000));
    // Less than a hundredth is noise
    if nodes.is_empty() || others().saturating_sub(before) < 50_000 { return None; }
    let l: Vec<_> = l.iter().filter_map(|p| Some((called(&p.name)?, open(p.id)?))).map(|(n, o)| { let r = ran(o.0.0 as usize); (n, o, r) }).collect();
    std::thread::sleep(Duration::from_millis(1000));
    l.into_iter().find(|(_, o, was)| ran(o.0.0 as usize) > *was).map(|p| p.0)
}
/// Takes a second or two, most of it asleep
pub fn look(c: &Clip) -> Beside {
    if crate::DRY { return Beside::default(); }
    let l = Lister::default().read();
    let runs: Vec<String> = l.iter().map(|p| p.name.clone()).collect();
    let b = judge(&marks(), obs::read(&obs::home()).as_ref(), &runs, c);
    Beside { packs: packing(&l), ..b }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tells_who_does_the_same() {
        let (c, off) = (Clip::default(), Marks { windows: false, nvidia: false });
        let runs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mine = obs::Obs { save: Key::parse("F8"), seconds: Some(30), ..Default::default() };
        let of = |m: &Marks, o: Option<&obs::Obs>, l: &[&str]| judge(m, o, &runs(l), &c);
        assert_eq!(of(&off, Some(&mine), &["explorer.exe", "game.exe"]).says(), "", "OBS is set up, but it is not open");
        assert_eq!(of(&off, Some(&mine), &["OBS64.exe"]).says(), "OBS keeps a replay too, with the same key (F8). One of the two is enough");
        assert_eq!(of(&off, Some(&obs::Obs { seconds: None, ..mine.clone() }), &["obs64.exe"]), Beside::default(), "OBS without its replay");
        // Alt + F9 records in both
        assert_eq!(of(&Marks { nvidia: true, ..off }, None, &["NVIDIA Overlay.exe"]).says(), "NVIDIA keeps a replay too, with the same key (Alt + F9). One of the two is enough");
        assert_eq!(of(&Marks { nvidia: true, ..off }, None, &["explorer.exe"]).says(), "", "the switch is from a program that is gone");
        assert_eq!(of(&off, None, &["NVIDIA Overlay.exe"]).says(), "NVIDIA uses Alt + F9 as well, so both of them act on it");
        assert_eq!(judge(&off, None, &runs(&["NVIDIA Overlay.exe"]), &Clip { key_film: "Ctrl + F9".into(), ..Clip::default() }), Beside::default());
        assert_eq!(of(&Marks { windows: true, ..off }, None, &[]).says(), "Xbox Game Bar keeps a replay too. One of the two is enough");
        assert_eq!(Beside { packs: Some("Discord"), ..Default::default() }.says(), "Discord records or streams right now. The graphics card does both");
        assert_eq!([called("hCordApp.exe"), called("hCord.exe"), called("Discord.exe"), called("DiscordPTB.exe"), called("obs64.exe"), called("steam.exe"), called("SteamWorld Dig.exe"), called("ActionHeroes.exe")], [Some("hCord"), Some("hCord"), Some("Discord"), Some("Discord"), Some("OBS"), Some("Steam"), None, None]);
    }
}
