//! Get apps, "What it touches", updates, copying a selection.
use super::{Act, Settings, State, kit::Kit};
use crate::{config::{self, cfg}, debloat::{catalog::CATALOG, measure::Numbers}, sys::{self, fresh, media::Pixels, web}, ui::{draw::*, field, sign, wall, win}};
use std::collections::BTreeSet;
use windows::Win32::Foundation::HWND;

/// `id`: may be several that belong together, see the head of `catalog/apps.txt`
pub struct App { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub group: &'static str }
impl App {
    /// winget id, and for command line tools the command
    pub fn parts(&self) -> impl Iterator<Item = (&'static str, Option<&'static str>)> { self.id.split(" + ").map(|p| p.split_once(':').map_or((p, None), |(i, c)| (i, Some(c)))) }
    /// Also for setup files from before the parts were put together
    pub fn is(&self, id: &str) -> bool { self.id == id || self.parts().any(|p| p.0 == id) }
}
/// Ready-made sets: name, places in `apps()`
pub fn sets() -> &'static [(&'static str, Vec<usize>)] {
    static ALL: std::sync::LazyLock<Vec<(&'static str, Vec<usize>)>> = std::sync::LazyLock::new(|| include_str!("apps.txt").lines().filter_map(|l| l.strip_prefix('{')?.split_once('}')).map(|(n, l)| (n, l.split(',').filter_map(|x| apps().iter().position(|a| a.name == x.trim())).collect())).collect());
    &ALL
}
/// By its whole path: a file of that name beside this program must not be started instead
fn winget() -> std::process::Command { std::process::Command::new(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\WindowsApps\winget.exe")) }
/// Named with every question, or winget asks both. Numbers of the Microsoft Store have no dot in them.
fn source(id: &str) -> &'static str { if id.contains('.') { "winget" } else { "msstore" } }
/// Whether a command can be found, in PATH or where winget and the makers put them
fn command(name: &str) -> bool {
    let of = |v: &str, rest: &str| std::env::var_os(v).map(|d| std::path::PathBuf::from(d).join(rest));
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain([of("LOCALAPPDATA", r"Microsoft\WinGet\Links"), of("USERPROFILE", r".local\bin"), of("APPDATA", "npm")].into_iter().flatten()).any(|d| ["exe", "cmd"].iter().any(|e| d.join(format!("{name}.{e}")).is_file()))
}
/// Programs that are here completely, and those of which only a part is here. Compared on this PC: winget would ask the internet about each one.
pub fn here(titles: &[String]) -> [BTreeSet<&'static str>; 2] {
    let named = |a: &App| { let n = a.name.to_lowercase(); titles.iter().any(|t| *t == n || t.strip_prefix(&n).is_some_and(|r| r.starts_with([' ', '(', '-'])) || t.strip_prefix("mozilla ").or(t.strip_prefix("google ")).or(t.strip_prefix("microsoft ")).is_some_and(|t| t.starts_with(&n))) };
    let (mut all, mut some) = (BTreeSet::new(), BTreeSet::new());
    for a in apps() {
        let l: Vec<bool> = a.parts().map(|(_, c)| match c { Some(c) => command(c), None => named(a) }).collect();
        if l.iter().all(|x| *x) { all.insert(a.id); } else if l.iter().any(|x| *x) { some.insert(a.id); }
    }
    [all, some]
}
/// `catalog/apps.txt`
pub fn apps() -> &'static [App] {
    static ALL: std::sync::LazyLock<Vec<App>> = std::sync::LazyLock::new(|| {
        let mut group = "";
        include_str!("apps.txt").lines().filter_map(|l| {
            if let Some(g) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { group = g; return None; }
            if l.starts_with(['#', '{']) { return None; }
            let mut p = l.split('|').map(str::trim);
            Some(App { id: p.next().filter(|s| !s.is_empty())?, name: p.next()?, about: p.next()?, group })
        }).collect()
    });
    &ALL
}
/// Results in the order of installation
#[derive(Default)]
pub struct Getting { pub list: Vec<usize>, pub done: Vec<Result<(), String>> }
const HERE: &str = "already here";
/// winget exit codes
fn meant(code: i32) -> Result<(), String> { match code as u32 { 0 => Ok(()), 0x8A15_002B | 0x8A15_0061 => Err(HERE.into()), 0x8A15_0014 => Err("not found".into()), 0x8A15_010B | 0x8A15_0109 => Err("wants a restart".into()), 0x8A15_010C | 1602 => Err("cancelled".into()), c => Err(format!("did not work ({c:#x})")) } }
fn fetch(list: Vec<usize>, to: isize) {
    use std::os::windows::process::CommandExt;
    std::thread::spawn(move || for n in list {
        let one = |id: &str| match winget().args(["install", "--id", id, "--source", source(id), "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]).creation_flags(0x0800_0000).output() {
            Ok(o) => meant(o.status.code().unwrap_or(-1)), Err(_) => Err("winget is not here. It comes with App Installer from the Microsoft Store".into()),
        };
        let l: Vec<(&str, Result<(), String>)> = apps()[n].parts().map(|p| (p.0, one(p.0))).collect();
        // One part may be here already, then the others are what was wanted
        let r = if l.len() == 1 { l.into_iter().next().unwrap().1 } else { l.into_iter().find_map(|(id, r)| r.err().filter(|e| e != HERE).map(|e| Err(format!("{}: {e}", id.rsplit('.').next().unwrap_or(id))))).unwrap_or(Ok(())) };
        win::post(HWND(to as _), super::GOT, Box::into_raw(Box::new(r)) as usize, 0);
    });
}
/// How many bytes of `s` are `name`, in whatever case. Letters can be longer or shorter in the other case, so the text in lower case says nothing about places in this one.
fn begins(s: &str, name: &str) -> Option<usize> {
    let mut want = name.chars().flat_map(char::to_lowercase).peekable();
    for (n, c) in s.char_indices() { if want.peek().is_none() { return Some(n); } for l in c.to_lowercase() { if want.next() != Some(l) { return None; } } }
    want.peek().is_none().then_some(s.len())
}
/// Where something begins in a line that could say who somebody is or what they have: a path, an address, a quoted name, the name of the user. `true`: exactly there, otherwise a name with blanks may have begun before it.
fn private(l: &str, names: &[String]) -> Option<(usize, bool)> {
    let mut found: Vec<(usize, bool)> = vec![];
    for (n, c) in l.char_indices() {
        let (rest, first) = (&l[n..], l[..n].chars().next_back().is_none_or(|b| !b.is_alphanumeric()));
        let drive = c.is_ascii_alphabetic() && first && matches!(rest.as_bytes().get(1..3), Some(b":\\" | b":/"));
        if drive || rest.starts_with(r"\\") || c == '%' && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) || matches!(c, '"' | '\u{201C}' | '\u{201E}' | '\u{AB}') || first && names.iter().any(|u| begins(rest, u).is_some()) { found.push((n, true)); break; }
    }
    let mut at = 0;
    for w in l.split(' ') {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        let numbers = bare.split('.').count() == 4 && bare.split('.').all(|p| p.parse::<u8>().is_ok()) || w.matches(':').count() >= 4 || w.contains("::");
        // A site or a file, but not 1.9.0 or 26300.1500
        let named = bare.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && b.chars().any(char::is_alphabetic));
        // A place in our own code
        let ours = bare.starts_with(r"src\") || bare.starts_with("src/");
        if !ours && (numbers || named || w.contains(['@', '\\']) || w.contains("//")) { found.push((at, false)); break; }
        at += w.len() + 1;
    }
    found.into_iter().min_by_key(|f| (f.0, !f.1))
}
/// A log that somebody may show to everybody: of each line the time and the words before the first thing that could be about them
pub fn clean(log: &str, names: &[String]) -> String {
    const OUT: &str = "(left out)";
    log.lines().map(|l| match private(l, names) {
        None => l.to_string(),
        Some((n, true)) => format!("{}{OUT}", &l[..n]),
        // Back to the last colon, or to the time
        Some((n, false)) => { let time = l.char_indices().nth(20).map_or(0, |t| t.0).min(n) * l.starts_with("20") as usize; format!("{}{OUT}", &l[..l[..n].rfind(": ").map_or(time, |c| (c + 2).max(time))]) }
    }).collect::<Vec<_>>().join("\n")
}
/// What the user is called here, also by the folder
fn names() -> Vec<String> { let folder = std::env::var("USERPROFILE").ok().and_then(|p| p.rsplit('\\').next().map(String::from)); std::env::var("USERNAME").ok().into_iter().chain(folder).chain(std::env::var("COMPUTERNAME").ok()).filter(|n| n.chars().count() > 1).collect() }

const NEVER: [&str; 7] = [
    "Go online for anything you have not switched on or opened yourself. No reports, no account, no ads", "Ask Windows where you are", "Keep or send what you type in other programs", "Use your Discord token or your Mullvad account",
    "Keep what a password manager puts into the clipboard", "Turn off the firewall. Protection and updates only if you choose that by hand and say yes twice", "Take something out of Windows without noting first how it was",
];
const REPORTED: &str = "The text is in the clipboard. Paste it on the page that is open now";
const SEES: &str = "Asks GitHub once, now. It sees your IP address, as every website does";
/// Options that go online, whom they ask, and what goes along
const ONLINE: [(&str, &str); 4] = [
    ("updates", "Asks api.github.com once a day for the number of the newest version. Nothing is downloaded"), ("weather", "Asks open-meteo.com once an hour for the place you type"), ("w_weather", "On the wallpaper. Asks open-meteo.com in the same way"),
    ("wall_web", "Asks wallhaven.cc for the kinds or words you choose. The size of your screen, and whether it is light or dark, go along"),
];
/// What only goes online when somebody presses it: name, where to, and whether it belongs to the desktop
const PRESSED: [(&str, &str, bool); 8] = [
    ("Newer drivers", "Asks NVIDIA for its own cards and Windows Update for everything else. The kind of card and of Windows go along, and Microsoft learns which devices are in this PC.", false),
    ("Check for a new version", "Asks api.github.com for the number of the newest one, once for each press. Nothing is downloaded.", false), ("Get apps", "winget, the package manager of Windows, downloads the programs you tick from their makers. Those of the Microsoft Store come from there, and it learns the region of this PC.", false), ("hBrowser", "The sites you open, and Mozilla for the engine when you download it. Everything else is off until you turn it on in there.", false), ("hCord", "Discord, but not its reports about how you use it. With updates, updates.discord.com and api.github.com are asked once a day for newer versions.", false),
    ("hMusic", "\u{22}Download Spicetify\u{22} gets one file from github.com, about 10 MB, for plugins in Spotify. Nothing about you or your music goes along.", false),
    ("Search the web", "Opens your browser with what you typed, once you choose that line.", true), ("Report a problem", "Opens a page of GitHub in your browser. The text you have seen before only goes there if you paste it.", false),
];

impl Settings {
    pub(super) fn get_apps(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "Get apps", "Tick what you want and press once. They come one after the other through winget, the package manager of Windows. Nobody pays to be on this list.");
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
        // Ready-made sets and a search
        let q = self.find.to_lowercase();
        let all: f32 = sets().iter().map(|s| width(s.0, medium(13.0)) + 36.0).sum();
        // In a narrow window the search has its own line
        let beside = all + 250.0 < w;
        k.field(if beside { rect(x + w - 240.0, y, 240.0, 34.0) } else { rect(x, y + 44.0, w, 34.0) }, "find", &self.find, "Find a program");
        let mut xx = x;
        for (n, (name, l)) in sets().iter().enumerate() {
            let on = l.iter().all(|n| self.wish.contains(n) || self.have.contains(apps()[*n].id));
            let (bw, a) = (width(name, medium(13.0)) + 28.0, Act::Set(n));
            let b = rect(xx, y, bw, 34.0);
            c.round(b, t.corner.min(17.0), if on { t.accent } else if k.over(&a) { t.over() } else { t.card });
            c.text(name, b, medium(13.0), if on { t.on_accent } else { t.text }, Align::Center);
            k.hot(b, a);
            xx += bw + 8.0;
        }
        y += if beside { 52.0 } else { 96.0 };
        let (mut last, mut shown) = ("", true);
        let per = if w > 760.0 { 3 } else { 2 };
        let cw = (w - 10.0 * (per - 1) as f32) / per as f32;
        let mut col = 0;
        for (n, a) in apps().iter().enumerate() {
            if !q.is_empty() && !q.split_whitespace().all(|w| [a.name, a.about, a.group].iter().any(|s| s.to_lowercase().contains(w))) { continue; }
            if a.group != last {
                if col > 0 { y += 46.0; }
                (col, last) = (0, a.group);
                if !q.is_empty() { k.say(a.group, x, y + 6.0, w, bold(14.5), t.strong); y += 34.0; shown = true; } else {
                    // Closed, unless something in it has just been installed or failed
                    let l: Vec<usize> = (0..apps().len()).filter(|n| apps()[*n].group == a.group).collect();
                    let told = self.getting.as_ref().is_some_and(|g| g.list.iter().any(|n| l.contains(n)));
                    let (id, on) = (format!("get:{}", a.group), l.iter().filter(|n| self.wish.contains(n)).count());
                    let say = if on > 0 { (format!("{on} chosen"), t.strong) } else { (format!("{}", l.len()), t.ash) };
                    y += self.fold(k, &id, a.group, "", (&say.0, say.1), x, y, w);
                    shown = told || self.open.contains(&id);
                }
            }
            if !shown { continue; }
            let r = rect(x + col as f32 * (cw + 10.0), y, cw, 42.0);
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
                let (s, ink) = match told { Some(Ok(())) => ("installed", t.good), Some(Err(e)) => (e.as_str(), t.warn), None if here => ("on this PC", t.good), None if self.half.contains(a.id) => ("adds the rest", t.ash), None => (a.about, t.ash) };
                c.text(s, rect(r.x + 56.0 + nw, r.y, (r.w - nw - 68.0).max(0.0), r.h), text(12.0), ink, Align::Left);
                if !here { k.hot(r, act); }
            }
            col = (col + 1) % per;
            if col == 0 { y += 46.0; }
        }
        if col > 0 { y += 46.0; }
        if last.is_empty() { k.say("Nothing found. Winget has many more, try the Store or its website.", x, y, w, text(13.5), t.ash); y += 30.0; }
        y += 16.0;
        if open.is_none() {
            let right = x + w;
            k.button("Bring all my programs up to date", right, y, false, Act::Upgrade);
        }
        y + 70.0
    }
    pub(super) fn trust(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf, desk) = (k.c, k.t, cfg(), super::desktop());
        if let Some(t) = &self.report { return self.reporting(k, t, x, y, w); }
        y = self.head(k, x, y, w, "Privacy", "What goes online, what is stored, and what was changed. Everything works without an account.");
        let head = |y: f32, s: &str, about: &str| { k.say(s, x + 2.0, y + 8.0, w, bold(15.0), t.strong); y + 36.0 + if about.is_empty() { 0.0 } else { c.lines(about, rect(x + 2.0, y + 32.0, w - 4.0, 60.0), text(12.5), t.ash) + 6.0 } };
        y = head(y - 8.0, "On the internet", "Off until you switch it on. Whoever is asked sees your IP address, as every website does.");
        for (o, about) in ONLINE.iter().filter_map(|(k, about)| Some((config::option(k)?, about))).filter(|o| super::there(o.0.page) || cf.on(o.0.key)) { let on = cf.on(o.key); y = self.row(k, x, y, w, if o.key == "w_weather" { "Weather on the wallpaper" } else { o.title }, about, on, Act::Opt(o.key, if on { "off" } else { "on" }.into())); }
        if desk && !cf.get("own_text").is_empty() { y = self.offer(k, x, y, w, "Your own text in the bar", "Runs your own command. What it does is up to you", Some(("Show", Act::Page("bar")))) - 10.0; }
        y = head(y, "Only when you press it", "");
        for (name, about, _) in PRESSED.iter().filter(|p| desk || !p.2) {
            let s = format!("{name}: {about}");
            let h = height(&s, text(12.5), w - 4.0);
            c.lines(&s, rect(x + 2.0, y, w - 4.0, h + 2.0), text(12.5), t.text);
            y += h + 7.0;
        }
        y = head(y, "On this PC", "All of it stays here, in your account.");
        y = self.offer(k, x, y, w, "Settings and notes", "In %APPDATA%\\Hyper Desktop", Some(("Open", Act::Folder(0)))) - 10.0;
        y = self.offer(k, x, y, w, "Browser, waiting files and looks", "In %LOCALAPPDATA%\\Hyper Desktop", Some(("Open", Act::Folder(2)))) - 10.0;
        if crate::fox::engine().is_some() { y = self.offer(k, x, y, w, "What hBrowser keeps", "History, cookies and typed text. hBrowser opens and clears them itself", Some(("Clear", Act::ClearWeb))) - 10.0; }
        y = self.offer(k, x, y, w, "What was noted about your use", self.note.as_deref().filter(|n| *n != REPORTED).unwrap_or("The log, how long apps were used, what you opened last, and where windows and folders were. Your settings and texts stay"), Some(("Delete", Act::Ask(Box::new(Act::Forget))))) - 10.0;
        y = self.offer(k, x, y, w, "The journal of changes", &format!("In {}. Only administrators can write there, and undo needs it", crate::debloat::journal::folder().display()), Some(("Open", Act::Folder(1)))) - 10.0;
        y = self.offer(k, x, y, w, "Clips and recordings", if !cf.clip.asked { "hClip was never opened, so nothing is recorded" } else if !cf.clip.replay { "Replay is off. hClip only records when you press its key" } else if cf.clip.always { "The last seconds of the screen are kept in memory. On the disk only when you press the key" } else { "The last seconds of a game are kept in memory. On the disk only when you press the key" }, Some(("hClip", Act::Own("clip")))) - 10.0;
        y = head(y, "In Windows", "");
        let n = self.records.iter().map(|r| &r.entry).collect::<BTreeSet<_>>().len();
        y = self.offer(k, x, y, w, &if n == 0 { "Nothing was changed".into() } else { format!("{} in effect", super::pages::many(n, "change")) }, "Each with the value that was there before", Some(("History", Act::Page("history")))) - 10.0;
        if desk {
            let own = cf.get("wall") != "own" || cf.on("wall_auto") || !crate::ui::dark() && cf.on("look_wallpaper");
            y = self.offer(k, x, y, w, if own { "Your wallpaper is replaced" } else { "Your wallpaper is your own" }, "Your picture is noted and comes back when you choose it, or when the desktop is switched off", Some(("Wallpaper", Act::Page("wall")))) - 10.0;
            if cf.on("boost") { y = self.offer(k, x, y, w, "Priority of other programs, while you play", "Noted before it changes, and restored when you leave the game or at the next start", Some(("Optimise", Act::Page("optimize")))) - 10.0; }
        }
        y = head(y, "What it never does", "");
        for s in NEVER { let h = height(s, text(13.0), w - 30.0); c.glyph(sign::CLOSE, rect(x, y, 22.0, 19.0), 8.5, t.ash); c.lines(s, rect(x + 26.0, y, w - 30.0, h + 2.0), text(13.0), t.text); y += h + 7.0; }
        y = head(y, "Something is wrong", "");
        self.offer(k, x, y, w, "Report a problem", self.note.as_deref().filter(|n| *n == REPORTED).unwrap_or("Shows you a short log without names, folders and addresses first. Nothing is sent"), Some(("Report", Act::Report))) + 20.0
    }
    /// The text of the report, before anything is opened or copied
    fn reporting(&self, k: &Kit, all: &str, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        k.say("Read it first", x, y, w, bold(25.0), t.strong);
        y += 44.0;
        y += c.lines("This is all that is copied. The page on GitHub can be read by everybody, so leave out there what you do not want to show.", rect(x, y, w, 60.0), text(13.5), t.ash) + 14.0;
        let left = k.button("Copy it and open the page", x + w, y, true, Act::SendReport);
        k.button("Do not", left - 8.0, y, false, Act::NoReport);
        y += 46.0;
        let f = Font(Face::Mono, 11.5, 400);
        let tall: Vec<f32> = all.lines().map(|l| if l.is_empty() { 9.0 } else { height(l, f, w - 36.0) + 3.0 }).collect();
        k.card(rect(x, y, w, tall.iter().sum::<f32>() + 26.0));
        let mut ty = y + 13.0;
        for (l, h) in all.lines().zip(&tall) { if k.seen(ty, *h) { c.lines(l, rect(x + 18.0, ty, w - 36.0, *h), f, t.text); } ty += h; }
        ty + 34.0
    }
    /// Without the desktop nobody else asks for a new version. Once a day, and only when that is switched on.
    pub(super) fn ask_for_news(&mut self) {
        let (note, today) = (config::home().join("asked.txt"), crate::stamp().chars().take(10).collect::<String>());
        if crate::DRY || !cfg().on("updates") || super::desktop() || std::fs::read_to_string(&note).is_ok_and(|t| t == today) { return; }
        if std::fs::write(&note, today).is_ok() { self.act_more(Act::Fresh); }
    }
    pub(super) fn version(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (title, about, button) = match &self.fresh {
            None => ("Is there a newer version?".to_string(), SEES.to_string(), Some(("Check now", Act::Fresh))),
            Some(Ok(None)) => ("This is the newest version".into(), concat!("Hyper-Suite ", env!("CARGO_PKG_VERSION")).into(), Some(("Check now", Act::Fresh))),
            Some(Ok(Some(n))) => (format!("Hyper-Suite {} is there", n.version), "Download it there and install it over this one. Your settings stay".into(), Some(("Open the page of the release", Act::Release))),
            Some(Err(e)) => (if e.is_empty() { "Looking".into() } else { "That did not work".into() }, e.clone(), if e.is_empty() { None } else { Some(("Try again", Act::Fresh)) }),
        };
        self.offer(k, x, y, w, &title, &about, button)
    }
    /// A card about a newer version
    pub(super) fn offer(&self, k: &Kit, x: f32, y: f32, w: f32, title: &str, about: &str, button: Option<(&str, Act)>) -> f32 {
        let (c, t) = (k.c, k.t);
        // In a narrow window the button may need more room than the words
        let room = w - 36.0 - button.as_ref().map_or(0.0, |(s, _)| width(s, medium(13.0)) + 44.0);
        let ha = height(about, text(12.0), room);
        let h = 44.0 + ha;
        k.card(rect(x, y, w, h));
        c.text(title, rect(x + 18.0, y + 10.0, room, 21.0), medium(13.5), t.strong, Align::Left);
        c.lines(about, rect(x + 18.0, y + 32.0, room, ha + 2.0), text(12.0), t.ash);
        if let Some((s, a)) = button { let main = matches!(a, Act::Release); k.button(s, x + w - 16.0, y + (h - 32.0) / 2.0, main, a); }
        y + h + 16.0
    }
    pub(super) fn hand_on(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let r = rect(x, y, w, 62.0);
        k.card(r);
        c.text("Pass on what is ticked", rect(x + 18.0, y + 10.0, w - 340.0, 21.0), medium(13.5), t.strong, Align::Left);
        c.text(self.note.as_deref().unwrap_or("The names of the changes, as one line of text. For another PC or a friend"), rect(x + 18.0, y + 32.0, w - 330.0, 18.0), text(12.0), t.ash, Align::Left);
        let b = k.button("Paste", x + w - 16.0, y + 15.0, false, Act::PastePick);
        k.button("Copy", b - 8.0, y + 15.0, false, Act::CopyPick);
        y + 78.0
    }

    pub(super) fn act_more(&mut self, a: Act) {
        self.note = None;
        let me = self.me.0 as isize;
        match a {
            Act::Wish(n) => if !self.wish.remove(&n) { self.wish.insert(n); },
            Act::Set(usize::MAX) => self.wish.clear(),
            Act::Set(n) => { let l: Vec<usize> = sets()[n].1.iter().copied().filter(|n| !self.have.contains(apps()[*n].id)).collect(); if l.iter().all(|n| self.wish.contains(n)) { for n in l { self.wish.remove(&n); } } else { self.wish.extend(l); } }
            Act::GetGo => { let l: Vec<usize> = std::mem::take(&mut self.wish).into_iter().collect(); if !l.is_empty() { self.getting = Some(Getting { list: l.clone(), done: vec![] }); let left: Vec<String> = l.iter().map(|n| apps()[*n].id.to_string()).collect(); config::change(|c| c.fetch_left = left); if !crate::DRY { fetch(l, me); } } }
            Act::Upgrade => sys::start(&sys::system("cmd.exe").to_string_lossy(), r#"/s /k ""%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe" upgrade --all --source winget --accept-source-agreements""#),
            Act::Folder(n) => sys::start(&match n { 0 => config::home(), 1 => crate::debloat::journal::folder(), _ => std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Hyper Desktop") }.to_string_lossy(), ""),
            Act::Report => {
                let log = std::fs::read(config::home().join("log.txt")).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
                let l: Vec<&str> = log.lines().collect();
                self.report = Some(format!("Hyper-Suite {}, {}\n\n{}", env!("CARGO_PKG_VERSION"), super::pages::windows(), clean(&l[l.len().saturating_sub(60)..].join("\n"), &names())));
                self.scroll.jump(0.0);
            }
            Act::SendReport => if let Some(t) = self.report.take() {
                self.note = Some(if field::copy(self.me, &t) { REPORTED.into() } else { "The clipboard is in use, try again".into() });
                sys::start(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new?template=bug.yml"), "");
                self.scroll.jump(0.0);
            },
            Act::NoReport => { self.report = None; self.scroll.jump(0.0); }
            Act::ClearWeb => sys::ourselves("--web --clear"),
            Act::Fresh => { self.fresh = Some(Err(String::new())); if !crate::DRY { std::thread::spawn(move || win::post(HWND(me as _), super::ASKED, Box::into_raw(Box::new(fresh::look())) as usize, 0)); } }
            Act::Release => if let Some(Ok(Some(n))) = &self.fresh { sys::start(&format!("{}/releases/tag/v{}", env!("CARGO_PKG_REPOSITORY"), n.version), ""); },
            Act::CopyPick => { let ids: Vec<&str> = self.pick.iter().copied().filter(|i| CATALOG.get(i).is_some_and(|e| !e.guarded())).collect(); let ok = field::copy(self.me, &pack(&ids)); self.note = Some(if ok { format!("{} changes copied", ids.len()) } else { "The clipboard is in use, try again".into() }); }
            Act::PastePick => match field::pasted(self.me).ok_or(String::new()).and_then(|s| unpack(&s)) {
                Ok(ids) => {
                    // Only preselects, nothing starts on its own
                    let mut n = 0;
                    for id in ids { if let Some(e) = CATALOG.get(&id) && self.may(e) && matches!(self.state(&e.id), State::Open | State::Part | State::Ours) && self.pick.insert(&e.id) { for o in CATALOG.entries.iter().filter(|o| o.against(e)) { self.pick.remove(o.id.as_str()); } n += 1; } }
                    self.note = Some(format!("{n} more are ticked now. Check them before you start"));
                }
                Err(_) => self.note = Some("Copy such a line first, it begins with ABD1-".into()),
            },
            Act::Proof => { let p = proof(&self.first, &self.now, &super::pages::windows(), self.records.len()); let ok = crate::shell::postcard::to_clipboard(self.me, &p); self.note = Some(if ok { "Copied as a picture".into() } else { "The clipboard is in use, try again".into() }); }
            _ => {}
        }
    }
}
/// Entry ids in one line, no commands
pub(super) fn pack(ids: &[&str]) -> String { let t = ids.join(","); format!("ABD1-{}-{}", web::base64(t.as_bytes()).trim_end_matches('='), &web::hex(&web::sha1(t.as_bytes()))[..6]) }
pub(super) fn unpack(s: &str) -> Result<Vec<String>, String> {
    let bad = || "not a choice".to_string();
    if s.len() > 20_000 { return Err(bad()); }
    let p: Vec<&str> = s.trim().split('-').collect();
    let [_, body, sum] = p[..] else { return Err(bad()) };
    let t = web::from_base64(body).filter(|_| p[0] == "ABD1").ok_or_else(bad)?;
    if sum.len() != 6 || !web::hex(&web::sha1(&t)).starts_with(sum) { return Err(bad()); }
    Ok(String::from_utf8(t).map_err(|_| bad())?.split(',').filter(|i| CATALOG.get(i).is_some_and(|e| !e.guarded())).map(String::from).collect())
}
/// Before and after as a picture, measured values only
fn proof(first: &Numbers, now: &Numbers, windows: &str, changes: usize) -> Pixels {
    let (w, h) = (1200, 630);
    let t = crate::ui::theme().whole();
    let p = wall::paint("smoke", w, h, 3, crate::ui::wall::inks(t.dark));
    let back = Image::new(w, h, p.data);
    let mut s = Surface::default();
    s.size(w as i32, h as i32);
    s.draw(1.0, |c| {
        c.image(&back, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0);
        let r = rect(60.0, 60.0, 1080.0, 510.0);
        c.shadow(r, 24.0, 36.0, 0.45);
        c.round(r, 24.0, t.back.a(1.0));
        crate::shell::start_mark(c, rect(r.x + 40.0, r.y + 36.0, 46.0, 46.0), t.strong);
        c.text("Windows, before and after", rect(r.x + 104.0, r.y + 32.0, 700.0, 54.0), bold(33.0), t.strong, Align::Left);
        c.text(&format!("{windows}, {changes} changes, each with its old value noted"), rect(r.x + 42.0, r.y + 96.0, 900.0, 30.0), text(18.0), t.ash, Align::Left);
        let gb = |b: u64| format!("{:.1} GB", b as f64 / 1073741824.0);
        let rows = [("Processes", first.processes.to_string(), now.processes.to_string(), now.processes < first.processes, now.processes as f32 / first.processes.max(1) as f32), ("Services", first.services.to_string(), now.services.to_string(), now.services < first.services, now.services as f32 / first.services.max(1) as f32), ("Memory in use", gb(first.memory), gb(now.memory), now.memory < first.memory, now.memory as f32 / first.memory.max(1) as f32), ("At startup", first.startup.to_string(), now.startup.to_string(), now.startup < first.startup, now.startup as f32 / first.startup.max(1) as f32)];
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
        c.text(env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://"), rect(r.x, r.bottom() - 44.0, r.w - 40.0, 28.0), medium(15.0), t.ash, Align::Right);
    });
    Pixels { w, h, data: s.pixels() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_list_is_whole() {
        let l = apps();
        assert!(l.len() > 40 && l.iter().all(|a| !a.name.is_empty() && !a.about.is_empty() && !a.group.is_empty() && a.parts().all(|p| p.0.bytes().chain(p.1.unwrap_or_default().bytes()).all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+')))));
        for (n, a) in l.iter().enumerate() { assert!(l[..n].iter().all(|b| b.id != a.id), "{}", a.id); }
        // The names in the sets are right, and app and command line come together
        for l in include_str!("apps.txt").lines().filter(|l| l.starts_with('{')) { for n in l.split_once('}').unwrap().1.split(',') { assert!(l.starts_with("{") && apps().iter().any(|a| a.name == n.trim()), "{n} is not in the list"); } }
        for (app, want) in [("Claude", vec![("Anthropic.Claude", None), ("Anthropic.ClaudeCode", Some("claude"))]), ("ChatGPT", vec![("OpenAI.ChatGPT", None), ("OpenAI.Codex", Some("codex"))])] { let a = l.iter().find(|a| a.name == app).unwrap(); assert_eq!(a.parts().collect::<Vec<_>>(), want); assert!(a.is(want[0].0) && a.is(a.id) && !a.is("x")); }
        assert_eq!(["Git.Git", "9NKSQGP7F2NH", "XP8CLZL93F5Z4P"].map(source), ["winget", "msstore", "msstore"]);
        assert!(l.iter().flat_map(|a| a.parts()).all(|p| p.0.contains('.') || p.0.starts_with(['9', 'X']) && p.0.len() > 11));
        assert!(meant(0).is_ok() && meant(0x8A15_002Bu32 as i32).unwrap_err() == "already here" && meant(5).is_err());
    }
    /// Checks every id with winget. Needs internet and about a minute.
    /// Read only: what is found on this PC
    #[test]
    #[ignore = "looks through this PC"]
    fn finds_what_is_here() { let l: Vec<String> = super::super::installed().into_iter().map(|i| i.title.to_lowercase()).collect(); let [all, some] = here(&l); println!("here {}: {all:?}\npartly: {some:?}", all.len()); }
    #[test]
    #[ignore = "asks winget"]
    fn winget_knows_them() { for (id, _) in apps().iter().flat_map(|a| a.parts()) { assert!(crate::monkey::hidden("winget").args(["show", "--id", id, "--source", source(id), "-e", "--accept-source-agreements", "--disable-interactivity"]).output().unwrap().status.success(), "{id}"); } }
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
        let who = ["Tom Muster".to_string(), "jürgen".into(), "MY-PC".into()];
        for (line, want) in [
            (r"2026-12-27 08:00:00 cannot open C:\Users\Tom Muster\Documents\Divorce letter.docx: 5", "2026-12-27 08:00:00 cannot open (left out)"),
            (r"2026-12-27 08:00:00 not copied: \\nas\photos\Holiday with Anna", "2026-12-27 08:00:00 not copied: (left out)"),
            ("2026-12-27 08:00:00 cannot open www.klinik-example.de/termin", "2026-12-27 08:00:00 (left out)"),
            ("2026-12-27 08:00:00 not saved: Divorce letter.docx", "2026-12-27 08:00:00 not saved: (left out)"),
            ("2026-12-27 08:00:00 TOM MUSTER and Anna Muster have a printer", "2026-12-27 08:00:00 (left out)"),
            ("2026-12-27 08:00:00 mail for robin@example.com", "2026-12-27 08:00:00 (left out)"),
            ("2026-12-27 08:00:00 asked: https://example.com/a?b=c", "2026-12-27 08:00:00 asked: (left out)"),
            ("2026-12-27 08:00:00 from 192.168.1.20 and fe80::1:2:3:4", "2026-12-27 08:00:00 (left out)"),
            ("2026-12-27 08:00:00 sign in at fe80::1", "2026-12-27 08:00:00 (left out)"),
            ("2026-12-27 08:00:00 ended \u{201C}Dr. Weber, results\u{201D}", "2026-12-27 08:00:00 ended (left out)"),
            ("2026-12-27 08:00:00 ended \"My chat\" at once", "2026-12-27 08:00:00 ended (left out)"),
            ("2026-12-27 08:00:00 no way to my-pc over the network", "2026-12-27 08:00:00 no way to (left out)"),
            (r"2026-12-27 08:00:00 İẞ d:/privat/x", "2026-12-27 08:00:00 İẞ (left out)"), ("JÜRGEN was here", "(left out)"), (r"%APPDATA%\x", "(left out)"),
            // What helps to find a mistake stays
            ("2026-12-27 08:00:00 version 1.9.0 on 26300.1500 ok", "2026-12-27 08:00:00 version 1.9.0 on 26300.1500 ok"),
            ("2026-12-27 08:00:00 crash 0xc0000005, at 1a2b 3c4d", "2026-12-27 08:00:00 crash 0xc0000005, at 1a2b 3c4d"),
            (r"2026-12-27 08:00:00 stopped at src\..\tools\files\ops.rs:321: index out of bounds", r"2026-12-27 08:00:00 stopped at src\..\tools\files\ops.rs:321: index out of bounds"), ("2026-12-27 08:00:00 at 90 % of it", "2026-12-27 08:00:00 at 90 % of it"),
            ("2026-12-27 08:00:00 no keyboard hook: Access is denied", "2026-12-27 08:00:00 no keyboard hook: Access is denied"), ("", ""),
        ] { assert_eq!(clean(line, &who), want, "{line}"); }
    }
    /// The text is seen before anything is copied or opened
    #[test]
    fn a_report_is_shown_first() {
        crate::monkey::apart("report");
        crate::monkey::furnish(true, "dark");
        let mut v = Settings::sized_for_test("trust", 860.0, 1600.0);
        v.act(Act::Report);
        let shown = v.report.clone().unwrap();
        let l = crate::monkey::texts(|| v.paint());
        assert!(shown.starts_with("Hyper-Suite ") && l.iter().any(|t| shown.starts_with(&t.2) && t.2.len() > 12) && v.note.is_none());
        assert!([Act::SendReport, Act::NoReport].iter().all(|a| v.hots.iter().any(|h| h.1 == *a)));
        v.act(Act::NoReport);
        assert!(v.report.is_none() && v.note.is_none());
    }
    #[test]
    fn before_and_after() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        crate::monkey::furnish(true, "dark");
        let n = |p, s, m: u64, a| Numbers { processes: p, services: s, memory: m << 20, startup: a, free: 0 };
        let p = proof(&n(212, 118, 7100, 14), &n(148, 86, 4700, 5), "Windows 11 Home 26H2, build 26300.1500", 65);
        assert_eq!(p.data.len(), 1200 * 630 * 4);
        if let Some(d) = std::env::var_os("AB_PICTURES") { crate::viewer::picture::save((p.w, p.h, &p.data), &std::path::Path::new(&d).join("proof.png")).unwrap(); }
    }
}
