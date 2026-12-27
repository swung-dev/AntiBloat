//! Getting programs, what AntiBloat touches, a newer version, and handing on what somebody has ticked.
use super::{Act, Settings, State, kit::Kit};
use crate::{config::{self, cfg}, debloat::{catalog::CATALOG, measure::Numbers}, sys::{self, fresh, media::Pixels, web}, ui::{draw::*, field, sign, themes, wall, win}};
use std::collections::BTreeSet;
use windows::Win32::Foundation::HWND;

pub struct App { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub group: &'static str }
/// `catalog/apps.txt`.
pub fn apps() -> &'static [App] {
    static ALL: std::sync::LazyLock<Vec<App>> = std::sync::LazyLock::new(|| {
        let mut group = "";
        include_str!("../../catalog/apps.txt").lines().filter_map(|l| {
            if let Some(g) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { group = g; return None; }
            if l.starts_with('#') { return None; }
            let mut p = l.split('|').map(str::trim);
            Some(App { id: p.next().filter(|s| !s.is_empty())?, name: p.next()?, about: p.next()?, group })
        }).collect()
    });
    &ALL
}
/// What has become of each program so far, in the order they are fetched.
#[derive(Default)]
pub struct Getting { pub list: Vec<usize>, pub done: Vec<Result<(), String>> }
/// winget says with numbers what was wrong.
fn meant(code: i32) -> Result<(), String> { match code as u32 { 0 => Ok(()), 0x8A15_002B | 0x8A15_0061 => Err("already here".into()), 0x8A15_0014 => Err("not found".into()), 0x8A15_010B | 0x8A15_0109 => Err("wants a restart".into()), 0x8A15_010C | 1602 => Err("cancelled".into()), c => Err(format!("did not work ({c:#x})")) } }
fn fetch(list: Vec<usize>, to: isize) {
    use std::os::windows::process::CommandExt;
    std::thread::spawn(move || for n in list {
        let r = std::process::Command::new("winget").args(["install", "--id", apps()[n].id, "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]).creation_flags(0x0800_0000).output();
        let r = match r { Ok(o) => meant(o.status.code().unwrap_or(-1)), Err(_) => Err("winget is not here. It comes with App Installer from the Microsoft Store".into()) };
        win::post(HWND(to as _), super::GOT, Box::into_raw(Box::new(r)) as usize, 0);
    });
}
/// A log that says nothing about its owner: no name, no folders, no addresses, no places.
pub fn clean(log: &str, user: &str) -> String {
    log.lines().map(|l| {
        let mut out = String::new();
        let mut rest = l;
        // Whole paths first, they say the most
        while let Some(i) = rest.char_indices().zip(rest.char_indices().skip(1)).find(|(a, b)| a.1.is_ascii_alphabetic() && b.1 == ':' && rest[b.0 + 1..].starts_with(['\\', '/'])).map(|x| x.0.0) {
            out.push_str(&rest[..i]);
            let r = &rest[i..];
            let e = r.find(['"', '\'', ')', ',', ';']).unwrap_or_else(|| r.find(" ").unwrap_or(r.len()));
            out.push_str("(path)");
            rest = &r[e..];
        }
        out.push_str(rest);
        let words: Vec<String> = out.split(' ').map(|w| { let bare = w.trim_matches(|c: char| !c.is_alphanumeric()); if w.contains('@') || bare.split('.').count() == 4 && bare.split('.').all(|p| p.parse::<u8>().is_ok()) || bare.matches(':').count() >= 4 { "(address)".into() } else { w.into() } }).collect();
        let out = words.join(" ");
        if user.len() > 1 { let (low, u) = (out.to_lowercase(), user.to_lowercase()); if low.contains(&u) && low.len() == out.len() { let mut s = String::new(); let mut at = 0; while let Some(i) = low[at..].find(&u) { s.push_str(&out[at..at + i]); s.push_str("(name)"); at += i + u.len(); } s.push_str(&out[at..]); return s; } }
        out
    }).collect::<Vec<_>>().join("\n")
}

const NEVER: [&str; 6] = ["Send telemetry, or anything you have not switched on or asked for yourself", "Read passwords, messages or what you type in other programs", "Switch off updates, the firewall, Defender, SmartScreen or the administrator question", "Use your Discord token or your Mullvad account", "Keep what a password manager puts into the clipboard", "Change something in Windows without noting the old value first"];

impl Settings {
    pub(super) fn get_apps(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Get apps", "Good programs for a new PC. Tick them, press once, and they come one after the other through winget, the package manager of Windows. Nobody pays to be on this list.");
        y = self.along(k, x, y, w);
        let open = self.getting.as_ref().filter(|g| g.done.len() < g.list.len());
        if let Some(g) = &self.getting {
            let r = rect(x, y, w, 74.0);
            k.card(r);
            let bad = g.done.iter().filter(|d| d.is_err()).count();
            let title = match open { Some(g) => format!("Installing {}", apps()[g.list[g.done.len()]].name), None => format!("{} of {} are there", g.done.len() - bad, g.list.len()) };
            c.text(&title, rect(r.x + 18.0, r.y + 12.0, w - 60.0, 22.0), medium(14.0), t.strong, Align::Left);
            c.text(&if open.is_some() { format!("{} of {}. Windows may ask for permission", g.done.len() + 1, g.list.len()) } else if bad > 0 { "What did not work says why below".into() } else { "All of them work now".into() }, rect(r.x + 18.0, r.y + 34.0, w - 60.0, 18.0), text(12.0), t.ash, Align::Left);
            let b = rect(r.x + 18.0, r.bottom() - 13.0, w - 36.0, 4.0);
            c.round(b, 2.0, t.raised);
            c.round(Rect { w: (b.w * g.done.len() as f32 / g.list.len().max(1) as f32).max(4.0), ..b }, 2.0, t.accent);
            y += 88.0;
        }
        let mut last = "";
        let cw = (w - 10.0) / 2.0;
        let mut left = true;
        for (n, a) in apps().iter().enumerate() {
            if a.group != last { if !left { y += 46.0; } left = true; y += if last.is_empty() { 0.0 } else { 12.0 }; k.say(a.group, x, y, w, bold(14.5), t.strong); y += 28.0; last = a.group; }
            let r = rect(if left { x } else { x + cw + 10.0 }, y, cw, 42.0);
            if k.seen(r.y, r.h) {
                let here = self.have.contains(a.id);
                let act = Act::Wish(n);
                c.round(r, t.corner.min(10.0), if k.over(&act) && !here { t.fold } else { t.card });
                let tick = rect(r.x + 13.0, r.y + 12.0, 18.0, 18.0);
                let on = self.wish.contains(&n);
                if on { c.round(tick, 5.0, t.accent); c.glyph(sign::CHECK, tick, 11.0, t.on_accent); } else if !here { c.edge(tick, 5.0, t.faint, 1.4); }
                let nw = width(a.name, medium(13.5));
                c.text(a.name, rect(r.x + 44.0, r.y, nw + 4.0, r.h), medium(13.5), if here { t.ash } else { t.strong }, Align::Left);
                let told = self.getting.as_ref().and_then(|g| g.list.iter().position(|x| *x == n).and_then(|i| g.done.get(i)));
                let (s, ink) = match told { Some(Ok(())) => ("installed", t.good), Some(Err(e)) => (e.as_str(), t.warn), None if here => ("on this PC", t.good), None => (a.about, t.ash) };
                c.text(s, rect(r.x + 56.0 + nw, r.y, (r.w - nw - 68.0).max(0.0), r.h), text(12.0), ink, Align::Left);
                if !here { k.hot(r, act); }
            }
            if !left { y += 46.0; }
            left = !left;
        }
        if !left { y += 46.0; }
        y += 16.0;
        if open.is_none() {
            let right = if self.wish.is_empty() { x + w } else { k.button(&if self.wish.len() == 1 { "Install 1 program".to_string() } else { format!("Install {} programs", self.wish.len()) }, x + w, y, true, Act::GetGo) - 8.0 };
            k.button("Bring all my programs up to date", right, y, false, Act::Upgrade);
        }
        y + 70.0
    }
    pub(super) fn trust(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "What AntiBloat touches", "All of it, taken from its own records.");
        let line = |y: f32, title: &str, about: &str, button: Option<(&str, Act)>| { let r = rect(x, y, w, 62.0); k.card(r); c.text(title, rect(x + 18.0, y + 10.0, w - 200.0, 21.0), medium(13.5), t.strong, Align::Left); c.text(about, rect(x + 18.0, y + 32.0, w - 170.0, 18.0), text(12.0), t.ash, Align::Left); if let Some((s, a)) = button { k.button(s, x + w - 16.0, y + 15.0, false, a); } y + 68.0 };
        let head = |y: f32, s: &str| { k.say(s, x, y + 10.0, w, bold(15.0), t.strong); y + 42.0 };
        y = head(y, "In Windows");
        let n = self.records.iter().map(|r| &r.entry).collect::<BTreeSet<_>>().len();
        y = line(y, &if n == 0 { "Nothing from the debloater".into() } else if n == 1 { "1 entry of the debloater".into() } else { format!("{n} entries of the debloater") }, "Each with the value that was there before. Every one can be put back", Some(("Look", Act::Page("history"))));
        let own = cf.get("wall") != "own" || !crate::ui::dark() && cf.on("look_wallpaper");
        y = line(y, if own { "Your wallpaper is another one" } else { "Your wallpaper is your own" }, "Your picture is noted and comes back when you choose it, or when AntiBloat closes", Some(("Wallpaper", Act::Page("wall"))));
        y = head(y, "On this PC");
        y = line(y, "Settings, log and notes", "In %APPDATA%\\AntiBloat. Nobody else reads them", Some(("Open", Act::Folder(0))));
        y = line(y, "The journal", "In C:\\ProgramData\\AntiBloat, where only administrators can write", Some(("Open", Act::Folder(1))));
        y = head(y, "On the internet");
        for (name, about, on) in [
            ("New versions", "Asks api.github.com once a day for the newest one", cf.on("updates")), ("Weather", "Asks open-meteo.com once an hour for the place you typed", cf.on("weather") || cf.on("w_weather")), ("Your own text", "Your own command. What it does is up to you", !cf.get("own_text").is_empty()), ("Get apps", "winget loads the programs you tick, from their makers", false), ("Spicetify", "winget and Spicetify load themselves when you press Install", false), ("Search the web", "Opens your browser with what you typed, once you choose that line", false),
        ] {
            let r = rect(x, y, w, 50.0);
            k.card(r);
            c.text(name, rect(x + 18.0, y, 130.0, 50.0), medium(13.5), t.strong, Align::Left);
            c.text(about, rect(x + 160.0, y, w - 290.0, 50.0), text(12.0), t.ash, Align::Left);
            c.text(if on { "On" } else if matches!(name, "New versions" | "Weather" | "Your own text") { "Off" } else { "Only when you ask" }, rect(x, y, w - 18.0, 50.0), medium(12.0), if on { t.strong } else { t.ash }, Align::Right);
            y += 56.0;
        }
        y = head(y, "What it never does");
        for s in NEVER { c.glyph(sign::CLOSE, rect(x, y, 22.0, 22.0), 8.5, t.ash); c.text(s, rect(x + 26.0, y, w - 30.0, 22.0), text(13.0), t.text, Align::Left); y += 25.0; }
        y = head(y + 6.0, "Something is wrong");
        y = line(y, "Report a problem", self.note.as_deref().unwrap_or("Copies the log without names, folders and addresses, and opens the page for it"), Some(("Report", Act::Report)));
        y + 30.0
    }
    /// Whether there is a newer version, below the options of AntiBloat.
    pub(super) fn version(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let r = rect(x, y, w, 62.0);
        k.card(r);
        let (title, about, button) = match &self.fresh {
            None => ("Is there a newer version?".to_string(), "Asks GitHub once, now".to_string(), Some(("Look", Act::Fresh))),
            Some(Ok(None)) => ("This is the newest version".into(), concat!("AntiBloat ", env!("CARGO_PKG_VERSION")).into(), Some(("Look again", Act::Fresh))),
            Some(Ok(Some(n))) => (format!("AntiBloat {} is there", n.version), "Its sum is compared before it is installed. Your settings and open files stay".into(), Some(("Install", Act::TakeFresh))),
            Some(Err(e)) => (if e.is_empty() { "Looking".into() } else { "That did not work".into() }, e.clone(), if e.is_empty() { None } else { Some(("Try again", Act::Fresh)) }),
        };
        c.text(&title, rect(x + 18.0, y + 10.0, w - 200.0, 21.0), medium(13.5), t.strong, Align::Left);
        c.text(&about, rect(x + 18.0, y + 32.0, w - 170.0, 18.0), text(12.0), t.ash, Align::Left);
        if let Some((s, a)) = button { let main = a == Act::TakeFresh; k.button(s, x + w - 16.0, y + 15.0, main, a); }
        y + 78.0
    }
    /// Below the entries of the debloater.
    pub(super) fn hand_on(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let r = rect(x, y, w, 62.0);
        k.card(r);
        c.text("Hand on your choice", rect(x + 18.0, y + 10.0, w - 340.0, 21.0), medium(13.5), t.strong, Align::Left);
        c.text(self.note.as_deref().unwrap_or("The names of what is ticked, as one line. For another PC or a friend"), rect(x + 18.0, y + 32.0, w - 330.0, 18.0), text(12.0), t.ash, Align::Left);
        let b = k.button("Use a choice", x + w - 16.0, y + 15.0, false, Act::PastePick);
        k.button("Copy mine", b - 8.0, y + 15.0, false, Act::CopyPick);
        y + 78.0
    }

    pub(super) fn act_more(&mut self, a: Act) {
        self.note = None;
        let me = self.me.0 as isize;
        match a {
            Act::Wish(n) => if !self.wish.remove(&n) { self.wish.insert(n); },
            Act::GetGo => { let l: Vec<usize> = std::mem::take(&mut self.wish).into_iter().collect(); if !l.is_empty() { self.getting = Some(Getting { list: l.clone(), done: vec![] }); let left: Vec<String> = l.iter().map(|n| apps()[*n].id.to_string()).collect(); config::change(|c| c.fetch_left = left); if !crate::DRY { fetch(l, me); } } }
            Act::Upgrade => sys::start("cmd.exe", "/k winget upgrade --all --accept-source-agreements"),
            Act::Folder(n) => sys::start(&if n == 0 { config::home() } else { std::path::PathBuf::from(r"C:\ProgramData\AntiBloat") }.to_string_lossy(), ""),
            Act::Report => {
                let log = std::fs::read_to_string(config::home().join("log.txt")).unwrap_or_default();
                let l: Vec<&str> = log.lines().collect();
                let user = std::env::var("USERNAME").unwrap_or_default();
                let text = format!("AntiBloat {}, Windows build {}\n\n{}", env!("CARGO_PKG_VERSION"), crate::debloat::facts::exact_build(), clean(&l[l.len().saturating_sub(60)..].join("\n"), &user));
                field::copy(self.me, &text);
                sys::start(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new?template=bug.yml"), "");
                self.note = Some("The log is in the clipboard. Paste it there, and look it over first".into());
            }
            Act::Fresh => { self.fresh = Some(Err(String::new())); if !crate::DRY { std::thread::spawn(move || win::post(HWND(me as _), super::ASKED, Box::into_raw(Box::new(fresh::look())) as usize, 0)); } }
            Act::TakeFresh => if let Some(Ok(Some(n))) = self.fresh.clone() { self.fresh = Some(Err(String::new())); if !crate::DRY { std::thread::spawn(move || if let Err(e) = fresh::take(&n) { win::post(HWND(me as _), super::ASKED, Box::into_raw(Box::new(Err::<Option<fresh::News>, String>(e))) as usize, 0); }); } },
            Act::CopyPick => { let ids: Vec<&str> = self.pick.iter().copied().collect(); let ok = field::copy(self.me, &pack(&ids)); self.note = Some(if ok { format!("{} entries copied", ids.len()) } else { "The clipboard is in use, try again".into() }); }
            Act::PastePick => match field::pasted(self.me).ok_or(String::new()).and_then(|s| unpack(&s)) {
                Ok(ids) => {
                    // Only ticked, exactly as if somebody had done it by hand. Nothing starts by itself
                    let mut n = 0;
                    for id in ids { if let Some(e) = CATALOG.get(&id) && self.may(e) && matches!(self.state(&e.id), State::Open | State::Part | State::Ours) && self.pick.insert(&e.id) { for o in CATALOG.entries.iter().filter(|o| o.against(e)) { self.pick.remove(o.id.as_str()); } n += 1; } }
                    self.note = Some(format!("{n} more are ticked now. Look them over"));
                }
                Err(_) => self.note = Some("Copy a choice first, it begins with ABD1-".into()),
            },
            Act::Proof => { let p = proof(&self.first, &self.now, &crate::debloat::measure::edition(), self.records.len()); let ok = crate::shell::postcard::to_clipboard(self.me, &p); self.note = Some(if ok { "Copied as a picture".into() } else { "The clipboard is in use, try again".into() }); }
            _ => {}
        }
    }
}
/// Names of entries in one line. No values, no commands.
fn pack(ids: &[&str]) -> String { let t = ids.join(","); format!("ABD1-{}-{}", web::base64(t.as_bytes()).trim_end_matches('='), &web::hex(&web::sha1(t.as_bytes()))[..6]) }
fn unpack(s: &str) -> Result<Vec<String>, String> {
    let bad = || "not a choice".to_string();
    if s.len() > 20_000 { return Err(bad()); }
    let p: Vec<&str> = s.trim().split('-').collect();
    let [_, body, sum] = p[..] else { return Err(bad()) };
    let t = web::from_base64(body).filter(|_| p[0] == "ABD1").ok_or_else(bad)?;
    if sum.len() != 6 || !web::hex(&web::sha1(&t)).starts_with(sum) { return Err(bad()); }
    Ok(String::from_utf8(t).map_err(|_| bad())?.split(',').filter(|i| CATALOG.get(i).is_some()).map(String::from).collect())
}
/// Before and after, as a picture. Only what was measured, also when it is nothing to be proud of.
fn proof(first: &Numbers, now: &Numbers, edition: &str, changes: usize) -> Pixels {
    let (w, h) = (1200, 630);
    let l = themes::find(cfg().get("colors"));
    let t = crate::ui::theme();
    let p = wall::paint("mist", w, h, 3, l.inks[!t.dark as usize]);
    let back = Image::new(w, h, p.data);
    let mut s = Surface::default();
    s.size(w as i32, h as i32);
    s.draw(1.0, |c| {
        c.image(&back, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0);
        let r = rect(60.0, 60.0, 1080.0, 510.0);
        c.shadow(r, 24.0, 36.0, 0.45);
        c.round(r, 24.0, t.back.a(1.0));
        crate::shell::start_mark(c, rect(r.x + 40.0, r.y + 36.0, 46.0, 46.0), t.strong, t.ring);
        c.text("Windows, before and after", rect(r.x + 104.0, r.y + 32.0, 700.0, 54.0), bold(33.0), t.strong, Align::Left);
        c.text(&format!("Windows 11 {edition}, {changes} changes, all of them can be undone"), rect(r.x + 42.0, r.y + 96.0, 900.0, 30.0), text(18.0), t.ash, Align::Left);
        let gb = |b: u64| format!("{:.1} GB", b as f64 / 1073741824.0);
        let rows = [("Processes", first.processes.to_string(), now.processes.to_string(), now.processes < first.processes, now.processes as f32 / first.processes.max(1) as f32), ("Services", first.services.to_string(), now.services.to_string(), now.services < first.services, now.services as f32 / first.services.max(1) as f32), ("Memory in use", gb(first.memory), gb(now.memory), now.memory < first.memory, now.memory as f32 / first.memory.max(1) as f32), ("In autostart", first.startup.to_string(), now.startup.to_string(), now.startup < first.startup, now.startup as f32 / first.startup.max(1) as f32)];
        for (n, (name, a, b, less, part)) in rows.into_iter().enumerate() {
            let y = r.y + 158.0 + n as f32 * 76.0;
            c.text(name, rect(r.x + 42.0, y, 260.0, 40.0), medium(21.0), t.text, Align::Left);
            let bar = rect(r.x + 300.0, y + 14.0, 420.0, 12.0);
            c.round(bar, 6.0, t.raised);
            c.round(Rect { w: (bar.w * part.clamp(0.02, 1.0)).max(12.0), ..bar }, 6.0, if less { t.accent } else { t.ash });
            c.text(&a, rect(r.x + 730.0, y, 130.0, 40.0), text(21.0), t.ash, Align::Right);
            c.glyph(sign::RIGHT, rect(r.x + 866.0, y, 34.0, 40.0), 13.0, t.ash);
            c.text(&b, rect(r.x + 896.0, y, 146.0, 40.0), bold(25.0), if less { t.good } else { t.strong }, Align::Right);
        }
        c.text("github.com/swung-dev/AntiBloat", rect(r.x, r.bottom() - 44.0, r.w - 40.0, 28.0), medium(15.0), t.ash, Align::Right);
    });
    Pixels { w, h, data: s.pixels() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_list_is_whole() {
        let l = apps();
        assert!(l.len() > 40 && l.iter().all(|a| !a.name.is_empty() && !a.about.is_empty() && !a.group.is_empty() && a.id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))));
        for (n, a) in l.iter().enumerate() { assert!(l[..n].iter().all(|b| b.id != a.id), "{}", a.id); }
        assert!(meant(0).is_ok() && meant(0x8A15_002Bu32 as i32).unwrap_err() == "already here" && meant(5).is_err());
    }
    /// Looks each one up. Needs the internet and a minute.
    #[test]
    #[ignore = "asks winget"]
    fn winget_knows_them() { for a in apps() { assert!(std::process::Command::new("winget").args(["show", "--id", a.id, "-e", "--accept-source-agreements", "--disable-interactivity"]).output().unwrap().status.success(), "{}", a.id); } }
    #[test]
    fn a_choice_travels() {
        let ids: Vec<&str> = CATALOG.entries.iter().take(60).map(|e| e.id.as_str()).collect();
        assert_eq!(unpack(&pack(&ids)).unwrap(), ids);
        assert_eq!(unpack(&pack(&["no.such.entry", ids[0], "calc.exe"])).unwrap(), [ids[0]], "only what is in our own list");
        let s = pack(&ids);
        for bad in ["", "ABD1", "ABD1--", "AB1-e30-bf21a9", &s[..s.len() - 1], &s.replace("ABD1", "ABD2"), &s.replacen('a', "b", 1)] { assert!(unpack(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn a_log_without_its_owner() {
        let c = clean("2026-12-27 08:00:00 not saved: C:\\Users\\robin\\AppData\\x y.txt\n12:00:01 Robin has \"D:\\My things\\a b.txt\", from 192.168.1.20 and fe80::1:2:3:4 to robin@example.com\nversion 1.9.0 ok", "Robin");
        for s in ["robin", "Robin", "Users", "My things", "192.168", "fe80", "example"] { assert!(!c.contains(s), "{s}: {c}"); }
        assert!(c.contains("2026-12-27 08:00:00 not saved: (path)") && c.contains("version 1.9.0 ok") && c.contains("(name) has"));
    }
    #[test]
    fn before_and_after() {
        crate::monkey::furnish(true, "dark");
        let n = |p, s, m: u64, a| Numbers { processes: p, services: s, memory: m << 20, startup: a, free: 0 };
        let p = proof(&n(212, 118, 7100, 14), &n(148, 86, 4700, 5), "26H2", 65);
        assert_eq!(p.data.len(), 1200 * 630 * 4);
        if let Some(d) = std::env::var_os("AB_PICTURES") { crate::viewer::picture::save((p.w, p.h, &p.data), &std::path::Path::new(&d).join("proof.png")).unwrap(); }
    }
}
