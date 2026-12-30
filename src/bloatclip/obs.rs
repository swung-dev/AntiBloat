//! Reads how somebody has set up OBS, so that nothing has to be set twice. Only reads, and never the keys for streaming.
use super::key::Key;
use crate::{config::Clip, sys::audio::Device};
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Default, PartialEq, Debug, Clone)]
pub struct Obs { pub save: Option<Key>, pub film: Option<Key>, pub seconds: Option<u32>, pub quality: Option<u32>, pub tall: Option<u32>, pub fps: Option<u32>, /** Sound of the PC and microphone: `None` is off */ pub speaker: Option<String>, pub mic: Option<String>, pub folder: Option<String> }

pub fn home() -> PathBuf { if crate::DRY { return std::env::temp_dir().join("antibloat-no-obs"); } PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("obs-studio") }
/// "Section/Key" -> value
fn ini(p: &Path) -> HashMap<String, String> {
    let (mut l, mut part) = (HashMap::new(), String::new());
    for s in std::fs::read_to_string(p).unwrap_or_default().trim_start_matches('\u{FEFF}').lines() {
        let s = s.trim();
        if let Some(p) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) { part = p.into(); } else if let Some((k, v)) = s.split_once('=') { l.insert(format!("{part}/{k}"), v.to_string()); }
    }
    l
}
/// A name out of a settings file must not lead anywhere else
fn plain(s: &str) -> bool { !s.is_empty() && !s.contains(['/', '\\', ':']) && !s.contains("..") }
fn json(p: PathBuf) -> Value { std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn by_rate(kbit: u32) -> u32 { if kbit >= 30_000 { 0 } else if kbit >= 10_000 { 1 } else { 2 } }

pub fn read(home: &Path) -> Option<Obs> {
    // Since OBS 31 in user.ini, before in global.ini
    let (user, global) = (ini(&home.join("user.ini")), ini(&home.join("global.ini")));
    let who = |k: &str| user.get(k).or(global.get(k)).filter(|s| plain(s)).cloned();
    let dir = home.join("basic").join("profiles").join(who("Basic/ProfileDir")?);
    let c = ini(&dir.join("basic.ini"));
    if c.is_empty() { return None; }
    let get = |k: &str| c.get(k).map(String::as_str).unwrap_or("");
    let num = |k: &str| get(k).parse::<u32>().ok();
    let simple = !get("Output/Mode").eq_ignore_ascii_case("advanced");
    let part = if simple { "SimpleOutput" } else { "AdvOut" };
    let quality = if simple {
        match get("SimpleOutput/RecQuality") { "HQ" | "Lossless" => Some(0), "Small" => Some(1), _ => num("SimpleOutput/VBitrate").map(by_rate) }
    } else {
        let own = !matches!(get("AdvOut/RecEncoder"), "none" | "");
        let e = json(dir.join(if own { "recordEncoder.json" } else { "streamEncoder.json" }));
        let n = |k: &str| e.get(k).and_then(Value::as_u64).map(|v| v as u32);
        if matches!(e.get("rate_control").and_then(Value::as_str), Some("CQP" | "CRF" | "CQVBR" | "ICQ")) { n("cqp").or(n("crf")).map(|q| if q <= 18 { 0 } else if q <= 25 { 1 } else { 2 }) } else { n("bitrate").map(by_rate) }
    };
    let fps = match num("Video/FPSType") { Some(1) => num("Video/FPSInt"), Some(2) => num("Video/FPSNum").zip(num("Video/FPSDen").filter(|d| *d > 0)).map(|(a, b)| (a as f32 / b as f32).round() as u32), _ => get("Video/FPSCommon").split([' ', '.']).next().and_then(|s| s.parse::<u32>().ok()).map(|n| if n % 10 == 9 { n + 1 } else { n }) };
    // Two spellings: {"name":[keys]} and {"bindings":[keys]}
    let key = |k: &str| { let v: Value = serde_json::from_str(get(k)).ok()?; v.as_object()?.values().filter_map(Value::as_array).flatten().find_map(Key::of_obs) };
    let s = json(home.join("basic").join("scenes").join(who("Basic/SceneCollectionFile").map(|f| if f.ends_with(".json") { f } else { f + ".json" }).unwrap_or_default()));
    let sound = |k: &str| { let d = s.get(k)?; if d.get("muted").and_then(Value::as_bool) == Some(true) || d.get("enabled").and_then(Value::as_bool) == Some(false) { return None; } d.get("settings").and_then(|s| s.get("device_id")).and_then(Value::as_str).or(Some("default")).map(|i| if i == "default" { String::new() } else { i.into() }) };
    let on = get(&format!("{part}/RecRB")).eq_ignore_ascii_case("true");
    let folder = get(&format!("{part}/{}", if simple { "FilePath" } else { "RecFilePath" })).replace("\\\\", "\\").replace('/', "\\");
    Some(Obs {
        save: key("Hotkeys/ReplayBuffer"), film: key("Hotkeys/OBSBasic.StartRecording"), seconds: num(&format!("{part}/RecRBTime")).filter(|n| on && (5..=600).contains(n)),
        quality, tall: num("Video/OutputCY").zip(num("Video/BaseCY")).map(|(out, base)| if out >= base { 0 } else { out }), fps: fps.filter(|f| (10..=240).contains(f)),
        speaker: sound("DesktopAudioDevice1"), mic: sound("AuxAudioDevice1"), folder: Some(folder).filter(|f| !f.is_empty()),
    })
}
/// Takes over what is known. `outs`, `ins`: the devices that are there.
pub fn take(c: &mut Clip, o: &Obs, outs: &[Device], ins: &[Device]) {
    // The one Windows uses is followed, also when it changes
    let known = |id: &str, l: &[Device]| l.iter().find(|d| d.id == id && !d.main).map(|d| d.id.clone()).unwrap_or_default();
    if let Some(k) = o.save { c.key_save = k.text(); }
    if let Some(k) = o.film.filter(|k| Some(*k) != Key::parse(&c.key_save)) { c.key_film = k.text(); }
    if let Some(n) = o.seconds { c.seconds = n; }
    if let Some(q) = o.quality { c.quality = q; }
    if let Some(t) = o.tall { c.tall = t; }
    if let Some(f) = o.fps { c.fps = if f <= 40 { 30 } else if f <= 75 { 60 } else { 120 }; }
    c.sound = o.speaker.is_some();
    c.speaker = known(o.speaker.as_deref().unwrap_or(""), outs);
    c.mic = o.mic.is_some() as u32;
    c.mic_id = known(o.mic.as_deref().unwrap_or(""), ins);
    if let Some(f) = o.folder.as_ref().filter(|f| Path::new(f).is_dir()) { c.folder = f.clone(); }
}
/// For the settings, in one line
pub fn says(o: &Obs) -> String {
    let mut l: Vec<String> = vec![];
    if let Some(k) = o.save { l.push(format!("{} saves", k.text())); }
    if let Some(n) = o.seconds { l.push(super::long(n)); }
    if let Some(q) = o.quality { l.push(format!("{} quality", ["best", "good", "small"][q.min(2) as usize])); }
    if let Some(f) = o.fps { l.push(format!("{f} pictures a second")); }
    if o.mic.is_some() { l.push("microphone".into()); }
    if let Some(f) = &o.folder { l.push(f.clone()); }
    l.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(name: &str, basic: &str, scene: &str, encoder: &str) -> Option<Obs> {
        let d = std::env::temp_dir().join(format!("antibloat-obs-{name}-{}", std::process::id()));
        for p in ["basic/profiles/My", "basic/scenes"] { std::fs::create_dir_all(d.join(p)).unwrap(); }
        std::fs::write(d.join("user.ini"), "\u{FEFF}[Basic]\r\nProfile=Mine\r\nProfileDir=My\r\nSceneCollectionFile=One.json\r\n").unwrap();
        std::fs::write(d.join("basic/profiles/My/basic.ini"), basic).unwrap();
        std::fs::write(d.join("basic/profiles/My/recordEncoder.json"), encoder).unwrap();
        std::fs::write(d.join("basic/scenes/One.json"), scene).unwrap();
        let o = read(&d);
        std::fs::remove_dir_all(d).unwrap();
        o
    }
    fn device(id: &str, main: bool) -> Device { Device { id: id.into(), name: id.into(), main } }
    #[test]
    fn takes_over_both_kinds() {
        let here = std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string();
        let basic = format!("\u{FEFF}[Output]\r\nMode=Simple\r\n\r\n[SimpleOutput]\r\nFilePath={}\r\nVBitrate=1400\r\nRecQuality=HQ\r\nRecRB=true\r\nRecRBTime=60\r\n[AdvOut]\r\nRecRBTime=20\r\n[Video]\r\nBaseCY=1080\r\nOutputCY=1080\r\nFPSType=0\r\nFPSCommon=60\r\n[Hotkeys]\r\nReplayBuffer={{\"ReplayBuffer.Save\":[{{\"key\":\"OBS_KEY_F8\"}}]}}\r\n", here.replace('\\', "/"));
        let scene = r#"{"DesktopAudioDevice1":{"enabled":true,"muted":false,"settings":{"device_id":"{out}"}},"AuxAudioDevice1":{"enabled":true,"muted":false,"settings":{"device_id":"{mic}"}}}"#;
        let o = made("simple", &basic, scene, "").unwrap();
        assert_eq!(o, Obs { save: Key::parse("F8"), film: None, seconds: Some(60), quality: Some(0), tall: Some(0), fps: Some(60), speaker: Some("{out}".into()), mic: Some("{mic}".into()), folder: Some(here.clone()) });
        assert!(says(&o).starts_with("F8 saves, 1 min, best quality, 60 pictures a second, microphone, "), "{}", says(&o));
        let mut c = Clip::default();
        take(&mut c, &o, &[device("{out}", true), device("{x}", false)], &[device("{y}", true), device("{mic}", false)]);
        assert_eq!((c.key_save.as_str(), c.seconds, c.quality, c.fps, c.sound, c.speaker.as_str(), c.mic, c.mic_id.as_str(), c.folder == here, c.replay), ("F8", 60, 0, 60, true, "", 1, "{mic}", true, false));

        let basic = "[Output]\nMode=Advanced\n[AdvOut]\nRecFilePath=Q:/not there\nRecEncoder=obs_nvenc_h264_tex\nRecRB=false\nRecRBTime=20\n[Video]\nBaseCY=1440\nOutputCY=1080\nFPSType=2\nFPSNum=30000\nFPSDen=1001\n[Hotkeys]\nReplayBuffer={\"ReplayBuffer.Save\":[{\"alt\":true,\"key\":\"OBS_KEY_R\"}]}\nOBSBasic.StartRecording={\"bindings\":[{\"control\":true,\"key\":\"OBS_KEY_F1\"}]}\n";
        let o = made("advanced", basic, r#"{"AuxAudioDevice1":{"muted":true,"settings":{"device_id":"default"}},"DesktopAudioDevice1":{"settings":{}}}"#, r#"{"rate_control":"CQP","cqp":22,"bitrate":90000}"#).unwrap();
        assert_eq!(o, Obs { save: Key::parse("Alt + R"), film: Key::parse("Ctrl + F1"), seconds: None, quality: Some(1), tall: Some(1080), fps: Some(30), speaker: Some(String::new()), mic: None, folder: Some(r"Q:\not there".into()) });
        let mut c = Clip::default();
        let before = c.clone();
        take(&mut c, &o, &[], &[]);
        assert_eq!((c.key_film.as_str(), c.folder == before.folder, c.mic, c.seconds == before.seconds, c.fps), ("Ctrl + F1", true, 0, true, 30));
        assert_eq!(made("bits", "[Output]\nMode=Advanced\n[AdvOut]\nRecEncoder=x\n", "", r#"{"rate_control":"CBR","bitrate":12000}"#).unwrap().quality, Some(1));
        assert!(made("broken", "", "{", "{").is_none() && read(Path::new(r"Q:\nothing")).is_none());
        assert!(!plain("..\\x") && !plain("C:x") && plain("My profile"));
    }
}
