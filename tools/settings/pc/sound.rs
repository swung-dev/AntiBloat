//! Sound: devices, volume, programs.
use super::{End, Row, group, job};
use crate::sys::audio::{self, Main};

fn called(c: &audio::Channel) -> String { if c.exe.is_empty() { "Sounds of Windows".into() } else { audio::player_name(c.exe.rsplit('\\').next().unwrap_or("")) } }
pub fn rows() -> Vec<Row> {
    let mut o = vec![];
    for input in [false, true] {
        let mut l = audio::devices(input);
        l.sort_by_key(|d| !d.main);
        o.push(group(if input { "Microphones" } else { "Speakers and headphones" }));
        if l.is_empty() { o.push(Row::new(if input { "\u{E720}" } else { "\u{E7F5}" }, "None is connected", "", End::None)); continue; }
        if let Some((v, off)) = Main::new(input).map(|m| m.level()) {
            o.push(Row::new(if input { "\u{E720}" } else { "\u{E767}" }, "Volume", "", End::Slide { now: v, unit: "%", most: 100.0, to: std::sync::Arc::new(move |v| if let Some(m) = Main::new(input) { m.set(v); }), live: true }));
            o.push(Row::new(if off { "\u{E74F}" } else { "\u{E995}" }, if input { "Microphone on" } else { "Sound on" }, "", End::Switch(!off, job(move || { let m = Main::new(input).ok_or("The device is gone")?; m.mute(!off); if m.level().1 == !off { Ok(None) } else { Err("Windows did not take it".into()) } }))));
        }
        for d in l { let (name, about) = audio::short(&d.name); let id = d.id.clone(); let mut r = Row::new(if input { "\u{E720}" } else { "\u{E7F5}" }, &name, &about, if d.main { End::None } else { End::Buttons(vec![("Use this one".into(), false, job(move || { audio::choose(&id); if audio::devices(input).iter().any(|d| d.main && d.id == id) { Ok(None) } else { Err("Windows did not change to this device".into()) } }))]) }); r.lit = d.main; o.push(r); }
    }
    let l = audio::channels();
    if !l.is_empty() { o.push(group("Programs that play")); }
    let mut had: Vec<String> = vec![];
    for c in l {
        let (v, _) = c.level();
        let name = called(&c);
        // A program can play from several of its files
        if had.contains(&name) { continue; }
        had.push(name.clone());
        let same = name.clone();
        o.push(Row::new("\u{E8D6}", &name, "", End::Slide { now: v, unit: "%", most: 100.0, to: std::sync::Arc::new(move |v| for c in audio::channels().iter().filter(|c| called(c) == same) { audio::player_set(&c.voices, v); }), live: true }));
    }
    o
}
