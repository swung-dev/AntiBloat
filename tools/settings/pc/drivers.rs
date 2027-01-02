//! Drivers of every part of the PC: what Windows Update and NVIDIA have that is newer, and how old those of the makers are. Nothing is asked before a button is pressed, see `sys::driver`.
use super::{End, Job, Row, graphics::{does, me, open, read, size}, group, job};
use crate::{sys::{self, driver::{self, Card, Found, From, Kind, Maker, Other, STEPS, State, Work}}, ui::{ask, sign}};
use std::time::{SystemTime, UNIX_EPOCH};

const INTEL: &str = "https://www.intel.com/content/www/us/en/support/detect.html";

/// Asks first, once for all of them
fn add(l: &[&Other]) -> Job {
    let ids: Vec<String> = l.iter().map(|o| o.id.clone()).collect();
    let mut texts: Vec<&str> = l.iter().filter_map(|o| if let From::Windows { licence, .. } = &o.offer.from { Some(licence.as_str()) } else { None }).filter(|t| !t.is_empty()).collect();
    texts.dedup();
    let licence = texts.join("\n\n\n");
    let title = if let [o] = l { format!("Install the driver for {} now?", o.name) } else { format!("Install {} drivers now?", l.len()) };
    let text = format!("Save your work and close games first. Sound, network, mouse or keyboard can stop for some seconds. Windows asks for your permission, and makes a restore point before it begins if that is turned on.{}", if licence.is_empty() { "" } else { " By installing you accept the licence of each driver." });
    job(move || loop {
        match ask::choose(me(), &title, &text, if licence.is_empty() { &[("Install", "")] } else { &[("Install", ""), ("Read the licence", "")] }) {
            Some(0) => { driver::add(ids.clone()); return Ok(None); }
            // Whoever has read it is asked again
            Some(_) => read(&From::Windows { id: String::new(), licence: licence.clone() }),
            None => return Ok(None),
        }
    })
}

/// As Windows counts: tenths of a microsecond since 1601
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() * 10_000_000 + 116_444_736_000_000_000) }
pub fn rows() -> Vec<Row> { told(&driver::state(), &driver::parts(), now()) }
fn told(s: &State, parts: &[Card], now: u64) -> Vec<Row> {
    let mut o = vec![];
    if let Some((good, text)) = &s.said { o.push(Row::new(if *good { sign::CHECK } else { sign::WARNING }, if *good { "Done" } else { "That did not work" }, text, End::None)); }
    let (looks, idle) = (s.work == Some(Work::Looking), s.work.is_none());
    let nvidia = s.cards.iter().any(|c| c.maker == Maker::Nvidia);
    let who = format!("{}Windows Update is asked for everything{}, as Windows does by itself. Microsoft learns which devices are in this PC. It can take a minute or two.", if nvidia { "NVIDIA is asked for its graphics card, at www.nvidia.com and gfwsl.geforce.com. It learns the model, whether this is Windows 10 or 11, and your internet address. " } else { "" }, if nvidia { " else" } else { "" });
    o.push(Row::new(sign::SEARCH, if looks { "Checking all drivers" } else { "Check all drivers" }, &who, if idle { End::Buttons(vec![(if s.rest.is_some() { "Check again" } else { "Check now" }.into(), false, does(driver::look_all))]) } else { End::None }));
    if let Some(rest) = &s.rest { o.push(group("Newer drivers")); newer(s, rest, idle, &mut o); }
    if !parts.is_empty() { o.push(group("Network, Bluetooth and sound, the oldest first")); }
    for c in parts {
        let (old, intel) = (c.old(now), c.by.to_lowercase().contains("intel"));
        let from = driver::date_text(c.date);
        let about = format!("Driver {}{}. Made by {}{}", c.version, if from.is_empty() { String::new() } else { format!(" from {from}") }, c.by, if !old { "" } else if intel { ". Intel often has a newer one than Windows Update. Its page opens in your browser" } else { ". More than two years old. The page of whoever made the PC may have a newer one" });
        o.push(Row::new(if old { sign::WARNING } else { "\u{E772}" }, &c.name, &about, if old && intel { End::Buttons(vec![("Open Intel".into(), false, open(INTEL))]) } else { End::None }));
    }
    o
}
/// The answers, after somebody has asked
fn newer(s: &State, rest: &Result<Vec<Other>, String>, idle: bool, o: &mut Vec<Row>) {
    let before = o.len();
    for (c, f) in s.cards.iter().zip(&s.found) {
        match f {
            Found::New(n) => o.push(Row::new("\u{E896}", &c.name, &format!("Driver {} is newer. It is installed on the page Graphics", n.version), End::Buttons(vec![("Open Graphics".into(), false, does(|| sys::ourselves("--settings graphics")))]))),
            Found::Not(why) if c.maker != Maker::Virtual => o.push(Row::new(sign::WARNING, &format!("Could not check {}", c.name), why, End::None)),
            _ => {}
        }
    }
    let l = match rest { Ok(l) => l, Err(why) => return o.push(Row::new(sign::WARNING, "Could not check the other parts", why, End::None)) };
    let plain: Vec<&Other> = l.iter().filter(|x| x.kind == Kind::Driver).collect();
    if idle && plain.len() > 1 { o.push(Row::new("\u{E896}", &format!("{} drivers from Windows Update", plain.len()), "All of them with one question of Windows", End::Buttons(vec![("Install all".into(), false, add(&plain))]))); }
    for x in l {
        let step = match &s.work { Some(Work::Adding(ids, n)) if ids.contains(&x.id) => STEPS.get(*n as usize).copied(), _ => None };
        let mut about = format!("Driver {}{}{}", if x.offer.version.is_empty() { "from Windows Update" } else { &x.offer.version }, if x.offer.date.is_empty() { String::new() } else { format!(" from {}", x.offer.date) }, if x.offer.size > 0 { format!(", up to {}", size(x.offer.size)) } else { String::new() });
        if !x.by.is_empty() { about += &format!(". Made by {}", x.by); }
        about += match x.kind { Kind::Driver => "", Kind::Addition => ". An addition to the driver: it can bring a program of the maker along", Kind::Firmware => ". This is for the board itself. Install it in Windows Update, and do not switch the PC off meanwhile" };
        let end = match x.kind { _ if !idle => End::None, Kind::Firmware => End::Buttons(vec![("Open Windows Update".into(), false, open("ms-settings:windowsupdate-optionalupdates"))]), _ => End::Buttons(vec![("Install".into(), false, add(&[x]))]) };
        o.push(Row::new("\u{E896}", &x.name, step.unwrap_or(&about), end));
    }
    if o.len() == before { o.push(Row::new(sign::CHECK, "Nothing newer", "Everything that Windows Update and the maker of the graphics card have for this PC is installed", End::None)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::driver::Offer;
    const NOW: u64 = 134_420_000_000_000_000;
    fn other(name: &str, kind: Kind, licence: &str) -> Other { Other { id: name.into(), name: name.into(), by: "SteelSeries ApS".into(), kind, offer: Offer { version: "2.8.0.0".into(), date: "23 Feb 2022".into(), size: 30_800_000, from: From::Windows { id: name.into(), licence: licence.into() } } } }
    fn states() -> Vec<(&'static str, Vec<Row>)> {
        let gtx = driver::card_for_test("NVIDIA GeForce GTX 1650", Maker::Nvidia, "32.0.16.2147", "NVIDIA");
        let new = || Found::New(Offer { version: "625.10".into(), date: "12 Jan 2027".into(), size: 1, from: From::Nvidia { url: String::new(), notes: String::new() } });
        let (mut wifi, mut lan) = (driver::card_for_test("Intel(R) Wi-Fi 6E AX211 160MHz", Maker::Intel, "22.180.0.4", "Intel"), driver::card_for_test("Realtek Gaming GbE Family Controller", Maker::Other, "10.50.511.2021", "Realtek"));
        (wifi.date, lan.date) = (133_105_000_000_000_000, 133_105_000_000_000_000);
        let sound = driver::card_for_test("NVIDIA High Definition Audio", Maker::Nvidia, "1.4.3.2", "NVIDIA Corporation");
        let l = || vec![other("Rival 5", Kind::Driver, ""), other("Voice Clarity", Kind::Driver, "Terms"), other("GG Extension", Kind::Addition, ""), other("System Firmware", Kind::Firmware, "")];
        let s = |found: Vec<Found>, rest: Option<Result<Vec<Other>, String>>, work: Option<Work>, said: Option<(bool, &str)>| told(&State { cards: vec![gtx.clone()], found, rest, work, said: said.map(|s| (s.0, s.1.into())) }, &[wifi.clone(), lan.clone(), sound.clone()], NOW);
        let fine = || vec![Found::Newest("NVIDIA", "621.47".into())];
        vec![
            ("first", s(vec![], None, None, None)), ("looking", s(vec![], None, Some(Work::Looking), None)), ("nothing", s(fine(), Some(Ok(vec![])), None, None)),
            ("new", s(vec![new()], Some(Ok(l())), None, None)), ("one", s(fine(), Some(Ok(vec![other("Rival 5", Kind::Driver, "")])), None, None)),
            ("adding", s(fine(), Some(Ok(l())), Some(Work::Adding(vec!["Rival 5".into()], 2)), None)), ("closed", s(vec![Found::Not("www.nvidia.com cannot be reached".into())], Some(Err("The service Windows Update is switched off on this PC".into())), None, None)),
            ("done", s(fine(), Some(Ok(vec![])), None, Some((true, "2 drivers are installed.")))),
        ]
    }
    #[test]
    fn every_state_offers_what_fits() {
        let l = states();
        let of = |n: &str| l.iter().find(|s| s.0 == n).unwrap().1.iter().flat_map(|r| if let End::Buttons(b) = &r.end { b.iter().map(|b| b.0.clone()).collect() } else { vec![] }).collect::<Vec<_>>();
        let all = |n: &str| l.iter().find(|s| s.0 == n).unwrap().1.iter().map(|r| format!("{} {}", r.title, r.about)).collect::<Vec<_>>().join("\n");
        assert_eq!(of("first"), ["Check now", "Open Intel"]);
        assert_eq!((of("looking"), of("adding")), (vec!["Open Intel".to_string()], vec!["Open Intel".to_string()]), "one thing at a time");
        assert_eq!(of("new"), ["Check again", "Open Graphics", "Install all", "Install", "Install", "Install", "Open Windows Update", "Open Intel"]);
        assert_eq!(of("one"), ["Check again", "Install", "Open Intel"]);
        assert!(all("new").contains("2 drivers from Windows Update") && all("new").contains("bring a program") && all("new").contains("Driver 625.10 is newer"));
        assert!(all("nothing").contains("Nothing newer") && !all("closed").contains("Nothing newer") && all("closed").contains("switched off") && all("closed").contains("cannot be reached"));
        assert!(all("adding").contains(STEPS[2]) && all("done").contains("2 drivers are installed."));
        // Before anybody presses a button it stands there who is asked and what they learn
        assert!(all("first").contains("Microsoft learns") && all("first").contains("internet address"));
    }
    /// One question for all of them, and a no is a no
    #[test]
    fn asks_before_it_installs() {
        let (a, b) = (other("Rival 5", Kind::Driver, ""), other("Voice Clarity", Kind::Driver, ""));
        for (l, title) in [(vec![&a], "Install the driver for Rival 5 now?"), (vec![&a, &b], "Install 2 drivers now?")] { assert!(add(&l)().is_ok()); assert_eq!(ask::asked(), [title]); }
        assert!(!driver::works());
    }
    #[test]
    fn can_be_read_in_every_state() {
        use crate::{monkey, settings::Settings};
        monkey::apart("drivers");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for (name, rows) in states() { for w in [660.0, 1080.0] {
                let mut s = Settings::sized_for_test("drivers", w, 1100.0);
                s.pc = super::super::Pc { page: "drivers", rows: rows.clone(), ..Default::default() };
                s.paint();
                for x in monkey::smudges(|| s.paint()) { wrong.push(format!("{theme} {name} {w}: {x}")); }
                for x in monkey::collisions(&s.hots, |_, _| false) { wrong.push(format!("{theme} {name} {w}: {x}")); }
                s.surface.save(&format!("drivers-{name}-{theme}-{w}.bmp"));
            } }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
}
