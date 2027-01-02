//! Graphics: the cards of this PC, their drivers, and a newer one from NVIDIA or Windows Update, see `sys::driver`. Nothing is asked before a button is pressed.
use super::{End, Job, Row, group, job};
use crate::{sys::{self, driver::{self, Card, Found, From, Maker, Offer, STEPS, State, Work}}, ui::{ask, sign}};
use windows::{Win32::{Foundation::HWND, UI::WindowsAndMessaging::FindWindowW}, core::w};

const LICENCE: &str = "https://www.nvidia.com/en-us/drivers/geforce-license/";
/// "1.04 GB"
pub(super) fn size(n: u64) -> String { if n >= 1_000_000_000 { format!("{:.2} GB", n as f64 / 1e9) } else { format!("{:.0} MB", (n as f64 / 1e6).max(1.0)) } }
pub(super) fn open(url: &str) -> Job { let url = url.to_string(); job(move || { sys::start(&url, ""); Ok(None) }) }
pub(super) fn does(f: impl Fn() + Send + Sync + 'static) -> Job { job(move || { f(); Ok(None) }) }
/// The window that asks
pub(super) fn me() -> HWND { unsafe { FindWindowW(w!("Hyper.Settings"), None) }.unwrap_or_default() }

fn load(n: usize, bytes: u64) -> Job { does(move || if !driver::metered() || ask::choose(me(), "Download it over this connection?", &format!("Windows says that this connection is metered. The driver has {}.", size(bytes)), &[("Download", "")]).is_some() { driver::load(n); }) }
fn install(n: usize, o: &Offer) -> Job {
    let ((title, text), from) = (question(o), o.from.clone());
    let answers: &[(&str, &str)] = if matches!(&from, From::Windows { licence, .. } if licence.is_empty()) { &[("Install", "")] } else { &[("Install", ""), ("Read the licence", "")] };
    // Whoever has read it is asked again
    does(move || loop { match ask::choose(me(), &title, &text, answers) { Some(0) => return driver::install(n), Some(_) => read(&from), None => return } })
}
/// Opens the licence: a page of NVIDIA in the browser, or the text of Windows Update in Notepad
pub(super) fn read(from: &From) {
    let From::Windows { licence, .. } = from else { return sys::start(LICENCE, "") };
    let p = std::env::temp_dir().join("Licence of the driver.txt");
    match std::fs::write(&p, licence) { Ok(()) => sys::ourselves(&format!("--edit \"{}\"", p.display())), Err(e) => ask::tell(me(), "The licence could not be opened", &e.to_string()) }
}
/// What will happen, said once before it does
fn question(o: &Offer) -> (String, String) {
    const BEFORE: &str = "Save your work and close games and videos first. The screen flickers and can be black for some seconds. Windows asks for your permission, and makes a restore point before it begins if that is turned on.";
    let text = match &o.from {
        From::Nvidia { .. } => format!("{BEFORE} It takes 1 to 3 minutes. Only the driver is installed, without the NVIDIA app. By installing you accept NVIDIA's licence for the driver."),
        From::Windows { licence, .. } => format!("{BEFORE} Windows Update downloads it{} and installs it. That can take some minutes, and it goes on if you close this window.{}", if o.size > 0 { format!(", up to {},", size(o.size)) } else { String::new() }, if licence.is_empty() { "" } else { " By installing you accept the licence of this driver." }),
    };
    (if o.version.is_empty() { "Install this driver now?".into() } else { format!("Install driver {} now?", o.version) }, text)
}

pub fn rows() -> Vec<Row> { let s = driver::state(); told(&s, &|o| (driver::ready(o), driver::part(o)), driver::left(), driver::unpacks()) }
/// `have`: whether the package is on the disk, and how much of it. `left`: bytes in the folder for packages.
fn told(s: &State, have: &dyn Fn(&Offer) -> (bool, u64), left: u64, unpacks: bool) -> Vec<Row> {
    let mut o = vec![];
    if s.cards.is_empty() { return vec![Row::new("\u{E950}", "Windows names no graphics card", "Some virtual machines and connections from elsewhere have none", End::None)]; }
    if let Some((good, text)) = &s.said { o.push(Row::new(if *good { sign::CHECK } else { sign::WARNING }, if *good { "Done" } else { "That did not work" }, text, End::None)); }
    let (mut known, idle) = (false, s.work.is_none());
    for (n, c) in s.cards.iter().enumerate() {
        o.push(group(&c.name));
        o.push(driver_of(c));
        let row = match (&s.work, s.found.get(n)) {
            (Some(Work::Loading(k, at, all, fast)), Some(Found::New(f))) if *k == n => {
                let rest = if *fast > 1000.0 { let m = (all.saturating_sub(*at) as f64 / fast / 60.0).ceil() as u64; format!("{:.0} MB a second, about {m} minute{} left", fast / 1e6, if m == 1 { "" } else { "s" }) } else { "Waiting for the first part".into() };
                Row::new("\u{E896}", &format!("Downloading {}: {} of {}", f.version, size(*at), size(*all)), &rest, End::Buttons(vec![("Cancel".into(), false, does(driver::stop))]))
            }
            (Some(Work::Installing(k, step)), Some(Found::New(f))) if *k == n => Row::new("\u{E90F}", &format!("Installing {}", f.version), STEPS.get(*step as usize).copied().unwrap_or(""), End::None),
            (_, Some(Found::New(f))) => new(n, c, f, have(f), idle, unpacks),
            (_, Some(Found::Newest(who, what))) => Row::new(sign::CHECK, "This is the newest driver", &if *who == "NVIDIA" { format!("NVIDIA has {what}") } else { format!("{who} has no newer one for this card{}", if c.maker.page().is_some() { ". The page of the maker below may have one" } else { "" }) }, End::None),
            (_, Some(Found::Not(why))) => Row::new(sign::WARNING, "Could not check for a newer driver", why, End::None),
            (_, None) => continue,
        };
        known = true;
        o.push(row);
    }
    o.push(group("A newer driver"));
    let (nvidia, others) = (s.cards.iter().any(|c| c.maker == Maker::Nvidia), s.cards.iter().any(|c| !matches!(c.maker, Maker::Nvidia | Maker::Virtual)));
    let mut who = vec![];
    if nvidia { who.push("NVIDIA is asked at www.nvidia.com and gfwsl.geforce.com. It learns the model of the card, whether this is Windows 10 or 11, and your internet address. If it does not know the card, Windows Update is asked."); }
    if others { who.push("Windows Update is asked, as Windows does by itself. Microsoft learns which devices are in this PC. It can take a minute or two."); }
    if who.is_empty() { who.push("Nothing is sent for the card of a virtual machine."); }
    let looks = s.work == Some(Work::Looking);
    o.push(Row::new(sign::SEARCH, if looks { "Checking for a newer driver" } else { "Check for a newer driver" }, &who.join(" "), if idle { End::Buttons(vec![(if known { "Check again" } else { "Check now" }.into(), false, does(driver::look))]) } else { End::None }));
    let mut makers: Vec<_> = s.cards.iter().filter_map(|c| c.maker.page()).collect();
    makers.dedup();
    if !makers.is_empty() { o.push(Row::new("\u{E774}", "The page of the maker", if others { "It may have an even newer driver than Windows Update. It opens in your browser" } else { "All drivers, also older ones. It opens in your browser" }, End::Buttons(makers.iter().map(|m| (format!("Open {}", m.0), false, open(m.1))).collect()))); }
    // From an earlier time, when nobody has asked yet which version it is
    if idle && left > 0 && !s.found.iter().any(|f| matches!(f, Found::New(f) if have(f).0 || have(f).1 > 0)) { o.push(Row::new("\u{E74D}", &format!("A driver that was downloaded earlier takes {}", size(left)), "Check for a newer driver to continue with it, or delete it", End::Buttons(vec![("Delete".into(), true, does(driver::delete))]))); }
    o
}
fn driver_of(c: &Card) -> Row {
    let from = driver::date_text(c.date);
    if c.bare() { return Row::new("\u{E950}", "No driver of its maker", "Windows shows the picture with a simple driver of its own", End::None); }
    let says = c.says();
    Row::new("\u{E950}", &format!("Driver {says}{}", if from.is_empty() { String::new() } else { format!(" from {from}") }), &if says == c.version { format!("Made by {}", c.by) } else { format!("Made by {}. Windows calls it {}", c.by, c.version) }, End::None)
}
/// A newer one, and what can be done with it now
fn new(n: usize, c: &Card, o: &Offer, (ready, part): (bool, u64), idle: bool, unpacks: bool) -> Row {
    let title = format!("Driver {} is newer", if o.version.is_empty() { "from Windows Update" } else { &o.version });
    let date = if o.date.is_empty() { String::new() } else { format!(", {}", o.date) };
    let b = |name: &str, red: bool, f: Job| (name.to_string(), red, f);
    let From::Nvidia { notes, .. } = &o.from else {
        let about = format!("From Windows Update{date}{}. Made by the maker of the card and signed by Microsoft", if o.size > 0 { format!(", up to {}", size(o.size)) } else { String::new() });
        return Row::new("\u{E896}", &title, &about, if idle { End::Buttons(vec![b("Install", false, install(n, o))]) } else { End::None });
    };
    let mut l = vec![];
    if !notes.is_empty() { l.push(b("What's new", false, open(notes))); }
    let about = if ready {
        l.push(b("Delete", true, does(driver::delete)));
        if unpacks { l.push(b("Install", false, install(n, o))); "Downloaded, and signed by NVIDIA. Nothing is installed yet".to_string() }
        else { l.push(b("Open the installer", false, does(move || driver::open(n)))); "Downloaded, and signed by NVIDIA. This Windows cannot unpack it, so NVIDIA's own installer has to do it. Choose \"Custom\" there if you do not want the NVIDIA app, and delete the download here afterwards".into() }
    } else if part > 0 {
        l.push(b("Delete", true, does(driver::delete)));
        l.push(b("Continue", false, load(n, o.size - part.min(o.size))));
        format!("{} of {} are here", size(part), size(o.size))
    } else {
        l.push(b("Download", false, load(n, o.size)));
        format!("From NVIDIA{date}, {}. {} is installed. Nothing is installed before you say so", size(o.size), if c.bare() { "No driver".into() } else { c.says() })
    };
    Row::new("\u{E896}", &title, &about, if idle { End::Buttons(l) } else { End::None })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn offer(from: From) -> Offer { Offer { version: "625.10".into(), date: "12 Jan 2027".into(), size: 1_040_000_000, from } }
    fn nvidia() -> Offer { offer(From::Nvidia { url: String::new(), notes: "https://www.nvidia.com/x".into() }) }
    /// Every state that the page can be in: name, and the rows
    pub fn states() -> Vec<(&'static str, Vec<Row>)> {
        let c = |name: &str, maker: Maker, version: &str, by: &str| driver::card_for_test(name, maker, version, by);
        let (gtx, amd) = (c("NVIDIA GeForce GTX 1650", Maker::Nvidia, "32.0.16.2147", "NVIDIA"), c("AMD Radeon(TM) Graphics", Maker::Amd, "32.0.21045.20006", "Advanced Micro Devices, Inc."));
        let s = |cards: &[&Card], found: Vec<Found>, work: Option<Work>, said: Option<(bool, &str)>| State { cards: cards.iter().map(|c| (*c).clone()).collect(), found, work, said: said.map(|s| (s.0, s.1.into())), ..Default::default() };
        let new = || vec![Found::New(nvidia())];
        let none = |_: &Offer| (false, 0);
        let at = |s: State, have: &dyn Fn(&Offer) -> (bool, u64), left: u64, can: bool| told(&s, have, left, can);
        vec![
            ("first", at(s(&[&gtx], vec![], None, None), &none, 0, true)), ("looking", at(s(&[&gtx], vec![], Some(Work::Looking), None), &none, 0, true)), ("newest", at(s(&[&gtx], vec![Found::Newest("NVIDIA", "621.47 from 1 Dec 2026".into())], None, None), &none, 0, true)),
            ("new", at(s(&[&gtx], new(), None, None), &none, 0, true)), ("loading", at(s(&[&gtx], new(), Some(Work::Loading(0, 412_000_000, 1_035_605_192, 11.8e6)), None), &none, 0, true)), ("cut", at(s(&[&gtx], new(), None, Some((false, "The connection to us.download.nvidia.com broke off. What has arrived is kept, and you can go on from there."))), &|_| (false, 412_000_000), 412_000_000, true)),
            ("ready", at(s(&[&gtx], new(), None, None), &|_| (true, 0), 1_035_605_192, true)), ("ready-old", at(s(&[&gtx], new(), None, None), &|_| (true, 0), 1_035_605_192, false)), ("installing", at(s(&[&gtx], new(), Some(Work::Installing(0, 4)), None), &none, 0, true)),
            ("done", at(s(&[&gtx], vec![Found::Newest("NVIDIA", "625.10".into())], None, Some((true, "Driver 625.10 is installed and in use. There is no restore point, Windows did not make one. If something looks odd, restart the PC once."))), &none, 0, true)),
            ("two", at(s(&[&amd, &gtx], vec![Found::New(offer(From::Windows { id: "x".into(), licence: String::new() })), Found::Not("www.nvidia.com cannot be reached. Is there a connection to the internet?".into())], None, None), &none, 0, true)),
            ("basic", at(s(&[&c("Microsoft Basic Display Adapter", Maker::Intel, "10.0.26100.1", "Microsoft")], vec![Found::Not("Drivers are switched off for Windows Update on this PC. If you did that here, it stands on the page Debloat as \"Stop drivers from Windows Update\"".into())], None, None), &none, 0, true)),
            ("left", at(s(&[&gtx], vec![], None, None), &none, 1_035_605_192, true)), ("nothing", at(s(&[], vec![], None, None), &none, 0, true)),
        ]
    }
    fn buttons(l: &[Row]) -> Vec<String> { l.iter().flat_map(|r| if let End::Buttons(b) = &r.end { b.iter().map(|b| b.0.clone()).collect() } else { vec![] }).collect() }
    #[test]
    fn every_state_offers_what_fits() {
        let l = states();
        let of = |n: &str| buttons(&l.iter().find(|s| s.0 == n).unwrap().1);
        let all = |n: &str| l.iter().find(|s| s.0 == n).unwrap().1.iter().map(|r| format!("{} {}", r.title, r.about)).collect::<Vec<_>>().join("\n");
        assert_eq!(of("first"), ["Check now", "Open NVIDIA"]);
        assert_eq!(of("new"), ["What's new", "Download", "Check again", "Open NVIDIA"]);
        assert_eq!(of("loading"), ["Cancel", "Open NVIDIA"]);
        assert_eq!(of("cut"), ["What's new", "Delete", "Continue", "Check again", "Open NVIDIA"]);
        assert_eq!(of("ready"), ["What's new", "Delete", "Install", "Check again", "Open NVIDIA"]);
        assert_eq!(of("ready-old"), ["What's new", "Delete", "Open the installer", "Check again", "Open NVIDIA"]);
        // While something is at work only that can be stopped
        assert_eq!((of("looking"), of("installing")), (vec!["Open NVIDIA".to_string()], vec!["Open NVIDIA".to_string()]));
        assert_eq!(of("two"), ["Install", "Check again", "Open AMD", "Open NVIDIA"]);
        assert_eq!(of("left"), ["Check now", "Open NVIDIA", "Delete"]);
        assert!(of("nothing").is_empty());
        // Before anybody presses a button it stands there who is asked and what they learn
        assert!(all("first").contains("www.nvidia.com") && all("first").contains("internet address") && !all("first").contains("Microsoft learns") && all("two").contains("Microsoft learns"));
        assert!(all("loading").contains("412 MB of 1.04 GB") && all("loading").contains("12 MB a second, about 1 minute left"), "{}", all("loading"));
        let (t, q) = question(&nvidia());
        assert!(t == "Install driver 625.10 now?" && ["Save your work", "flickers", "1 to 3 minutes", "By installing you accept NVIDIA's licence for the driver.", "restore point"].iter().all(|w| q.contains(w)));
        let update = |licence: &str| offer(From::Windows { id: String::new(), licence: licence.into() });
        let q = question(&update("")).1;
        assert!(q.contains("Windows Update") && !q.contains("NVIDIA") && !q.contains("licence"));
        assert!(question(&update("Terms")).1.ends_with("By installing you accept the licence of this driver."));
    }
    /// The licence can be opened from the question, which comes back afterwards. Without one there is no such button.
    #[test]
    fn the_licence_can_be_read_before_the_answer() {
        const NONE: usize = 99;
        for (from, asks) in [(nvidia().from, 2), (From::Windows { id: String::new(), licence: "Terms".into() }, 2)] {
            for a in [Some(1), Some(0)] { ask::answer(a); }
            assert!(install(NONE, &offer(from))().is_ok());
            assert_eq!(ask::asked(), vec!["Install driver 625.10 now?"; asks]);
        }
        let p = std::env::temp_dir().join("Licence of the driver.txt");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "Terms");
        std::fs::remove_file(p).unwrap();
        // A no is a no
        assert!(install(NONE, &nvidia())().is_ok() && ask::asked().len() == 1);
    }
    /// Drawn in both themes, in a small and in a usual window
    #[test]
    fn can_be_read_in_every_state() {
        use crate::{monkey, settings::Settings};
        monkey::apart("graphics");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for (name, rows) in states() { for w in [660.0, 1080.0] {
                let mut s = Settings::sized_for_test("graphics", w, 740.0);
                s.pc = super::super::Pc { page: "graphics", rows: rows.clone(), ..Default::default() };
                s.paint();
                for x in monkey::smudges(|| s.paint()) { wrong.push(format!("{theme} {name} {w}: {x}")); }
                for x in monkey::collisions(&s.hots, |_, _| false) { wrong.push(format!("{theme} {name} {w}: {x}")); }
                s.surface.save(&format!("graphics-{name}-{theme}-{w}.bmp"));
            } }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
}
