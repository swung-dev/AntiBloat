//! Parser of the catalogue, which is compiled into the exe.
use crate::sys::reg::Raw;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level { Light, Recommended, Strong, /** Everything that can go without breaking something */ Max, /** As few processes as Windows allows */ Minimal, Hand }
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Step { Reg { user: bool, path: String, name: String, to: Option<Raw> }, Service { name: String, start: u32 }, Task(String), App(String), Special(String), /** Deletes a key below HKLM */ Gone(String) }
/// How much can go wrong
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Risk { /** Nothing else needs it */ Low, /** Something that some people use stops until it is undone */ Medium, /** Can break something, see `danger` */ High }
/// What undo can do
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { /** Everything is as it was before */ Exact, /** Apps come back from Windows or from the Store, without what was saved in them */ Store, /** At least one app does not come back at all */ Lost }
#[derive(Debug)]
pub struct Entry { pub id: String, pub group: usize, pub title: String, pub level: Level, pub about: String, pub loss: String, /** Shown in red */ pub danger: String, /** First build of Windows it is for, 0: all */ pub build: u32, /** The last one, 0: no end */ pub until: u32, pub needs: Vec<String>, /** Levels leave it alone if one of these is true, see `facts::KNOWN`. An entry with apps has its own name here: they are in use */ pub keep: Vec<String>, /** Only one entry of this group can be active */ pub one: String, /** Entries that have to go along with this one */ pub with: Vec<String>, /** Goals of the page Optimize that choose it */ pub goals: Vec<&'static str>, /** Goals that only show it */ pub also: Vec<&'static str>, pub restart: Restart, /** Programs that are still running afterwards and are ended */ pub ends: Vec<String>, /** Those for this Windows. Empty: the entry is not for it */ pub steps: Vec<Step>, /** Apps that the Store has no longer */ pub lost: Vec<String> }
/// What a PC can be optimised for: id, name, and what that means
pub const GOALS: [(&str, &str, &str); 3] = [
    ("daily", "Everyday", "Fewer processes and less work in the background. Nothing you use every day goes."),
    ("games", "Games", "The game gets the PC: no recording in the background, fewer processes, and what Microsoft recommends for games."),
    ("weak", "Weak PC", "For 8 GB of memory or less and slow processors: browsers give memory back, no effects, as little as possible in the background."),
];
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Restart { No, Explorer, Pc }
pub struct Group { pub id: String, pub title: String, pub about: String }
pub struct Catalog { pub groups: Vec<Group>, pub entries: Vec<Entry>, /** Names of entries from earlier versions, which can still stand in the journal */ old: Vec<(String, String)> }
/// The Windows that the catalogue is read for
#[derive(Clone, Copy, Debug)]
pub struct Pc { pub build: u32, /** Enterprise and Education, which follow some policies that others ignore */ pub ent: bool }
/// First build of Windows 11
const ELEVEN: u32 = 22000;

impl Catalog {
    pub fn get(&self, id: &str) -> Option<&Entry> { self.entries.iter().find(|e| e.id == id) }
    /// Also of entries that are not in it any more
    pub fn title<'a>(&'a self, id: &'a str) -> &'a str { self.get(id).map(|e| e.title.as_str()).or_else(|| self.old.iter().find(|o| o.0 == id).map(|o| o.1.as_str())).or_else(|| super::helpers::name(id)).unwrap_or(id) }
    /// Never chosen by itself, only together with those that need it
    pub fn goes_along(&self, id: &str) -> bool { self.entries.iter().any(|e| e.with.iter().any(|w| w == id)) }
}
impl Entry {
    /// "What: Choice" split in two
    pub fn choice(&self) -> (&str, &str) { if self.one.is_empty() { (&self.title, "") } else { self.title.split_once(": ").unwrap_or((&self.title, "")) } }
    pub fn risk(&self) -> Risk { if !self.danger.is_empty() { Risk::High } else if self.way() != Way::Exact || self.precious() || !self.loss.is_empty() && self.level >= Level::Strong { Risk::Medium } else { Risk::Low } }
    pub fn way(&self) -> Way { if !self.lost.is_empty() { Way::Lost } else if self.steps.iter().any(|s| matches!(s, Step::App(_)) || matches!(s, Step::Special(n) if n == "edge" || n == "onedrive")) { Way::Store } else { Way::Exact } }
    /// Which Windows it is for, in words
    pub fn system(&self) -> String {
        const NAMES: [(u32, &str); 7] = [(22000, "21H2"), (22621, "22H2"), (22631, "23H2"), (26100, "24H2"), (26200, "25H2"), (28000, "26H1"), (u32::MAX, "")];
        let name = |b: u32| NAMES.iter().rev().find(|n| n.0 <= b).map_or("", |n| n.1);
        match (self.build, self.until) { (0, 0) => "10 and 11".into(), (0, u) if u < ELEVEN => "10".into(), (0, u) => format!("10, and 11 to {}", name(u)), (ELEVEN, 0) => "11".into(), (b, 0) => format!("11 from {}", name(b)), (b, u) => format!("11, {} to {}", name(b), name(u)) }
    }
    /// Turns off protection or updates. Never part of a level, never imported, and never repeated by itself.
    pub fn guarded(&self) -> bool { self.id.starts_with("security.") }
    pub fn against(&self, o: &Entry) -> bool { !self.one.is_empty() && self.one == o.one && self.id != o.id }
}

/// What goes along with a job: entries that the new ones need, and those that nobody needs any more. `standing`: what is switched off by now
pub fn along(make: &[String], undo: &[String], standing: &[String]) -> (Vec<String>, Vec<String>) {
    let needed = |by: &dyn Fn(&String) -> bool, id: &String| CATALOG.entries.iter().any(|e| e.with.contains(id) && by(&e.id));
    let mut all: Vec<&String> = CATALOG.entries.iter().flat_map(|e| &e.with).collect();
    all.sort(); all.dedup();
    all.retain(|id| !make.contains(id) && !undo.contains(id));
    let more = all.iter().filter(|id| needed(&|e| make.contains(e), id)).map(|id| id.to_string()).collect();
    let less = all.iter().filter(|id| standing.contains(id) && !needed(&|e| make.contains(e) || standing.contains(e) && !undo.contains(e), id)).map(|id| id.to_string()).collect();
    (more, less)
}

const TEXT: &str = include_str!("catalog.txt");
pub static CATALOG: LazyLock<Catalog> = LazyLock::new(|| read(TEXT, here()).expect("catalogue"));
#[cfg(not(test))]
fn here() -> Pc { Pc { build: super::facts::build(), ent: super::facts::edition().1 } }
/// The same for every PC that runs the tests. HYPER_BUILD: another one
#[cfg(test)]
fn here() -> Pc { std::env::var("HYPER_BUILD").ok().and_then(|b| b.parse().ok()).map_or(Pc { build: 26200, ent: false }, |build| Pc { build, ent: true }) }

fn value(s: &str) -> Result<Option<Raw>, String> {
    let s = s.trim();
    if s == "-" { return Ok(None); }
    let (kind, v) = s.split_once(':').ok_or("value without kind")?;
    Ok(Some(match kind {
        "dword" => Raw::dword(v.parse().map_err(|_| "not a number")?),
        "sz" => Raw::text(v),
        "exp" => Raw { kind: 2, ..Raw::text(v) },
        "hex" => Raw { kind: 3, data: v.split(',').map(|b| u8::from_str_radix(b, 16)).collect::<Result<_, _>>().map_err(|_| "not hexadecimal")? },
        _ => return Err(format!("unknown kind {kind}")),
    }))
}

pub fn read(text: &str, pc: Pc) -> Result<Catalog, String> {
    let mut c = Catalog { groups: vec![], entries: vec![], old: vec![] };
    for (n, line) in text.lines().enumerate() {
        one(&mut c, line.trim_end(), pc).map_err(|e| format!("line {}: {e}: {line}", n + 1))?;
    }
    for e in &mut c.entries {
        if pc.build < e.build || e.until > 0 && pc.build > e.until { e.steps.clear(); e.ends.clear(); }
        if e.steps.iter().any(|s| matches!(s, Step::App(_))) { e.keep.push(e.id.clone()); }
    }
    Ok(c)
}
impl Entry {
    /// It takes something along that is saved nowhere else. Such an entry says so with these words, and levels are more careful with it (`facts::look`).
    pub fn precious(&self) -> bool { self.loss.contains("gone for good") }
}
/// "11 ent": both. "10|22631+": one of them
fn fits(place: &str, pc: Pc) -> Result<bool, String> {
    let number = |s: &str| s.parse::<u32>().map_err(|_| "not a build".to_string());
    let word = |w: &str| Ok::<bool, String>(match w { "10" => pc.build < ELEVEN, "11" => pc.build >= ELEVEN, "ent" => pc.ent, w => if let Some(n) = w.strip_suffix('+') { pc.build >= number(n)? } else { let (a, b) = w.split_once('-').ok_or("unknown place")?; (number(a)?..=number(b)?).contains(&pc.build) } });
    let mut any = false;
    for part in place.split('|') { let mut all = true; for w in part.split(' ') { all &= word(w)?; } any |= all; }
    Ok(any)
}

fn one(c: &mut Catalog, l: &str, pc: Pc) -> Result<(), String> {
    if l.is_empty() || l.starts_with("//") { return Ok(()); }
    let (l, here) = match l.strip_prefix('[') { Some(r) => { let (place, step) = r.split_once("] ").ok_or("no ]")?; (step, fits(place, pc)?) } None => (l, true) };
    let (word, rest) = l.split_once(' ').ok_or("a word is missing")?;
    if word == "==" {
        let p: Vec<&str> = rest.split('|').map(str::trim).collect();
        let [id, title, about] = p[..] else { return Err("needs three parts".into()) };
        c.groups.push(Group { id: id.into(), title: title.into(), about: about.into() });
        return Ok(());
    }
    if word == "#" {
        let p: Vec<&str> = rest.split('|').map(str::trim).collect();
        let [id, title, level] = p[..] else { return Err("needs three parts".into()) };
        let level = match level { "light" => Level::Light, "recommended" => Level::Recommended, "strong" => Level::Strong, "max" => Level::Max, "minimal" => Level::Minimal, "hand" => Level::Hand, _ => return Err("unknown level".into()) };
        let group = c.groups.len().checked_sub(1).ok_or("no group yet")?;
        c.entries.push(Entry { id: id.into(), group, title: title.into(), level, about: String::new(), loss: String::new(), danger: String::new(), build: 0, until: 0, lost: vec![], needs: vec![], keep: vec![], one: String::new(), with: vec![], goals: vec![], also: vec![], restart: Restart::No, ends: vec![], steps: vec![] });
        return Ok(());
    }
    if word == "old" { let (id, title) = rest.split_once(" | ").ok_or("no name")?; c.old.push((id.into(), title.into())); return Ok(()); }
    let e = c.entries.last_mut().ok_or("no entry yet")?;
    let (steps, ends) = (e.steps.len(), e.ends.len());
    match word {
        ">" => e.about = rest.into(),
        "!" => e.loss = rest.into(),
        "!!" => e.danger = rest.into(),
        "?" => match rest.split_once(' ').ok_or("condition without value")? {
            ("build", n) => e.build = n.parse().map_err(|_| "not a number")?,
            ("until", n) => e.until = n.parse().map_err(|_| "not a number")?,
            ("needs", x) => e.needs.push(x.into()),
            ("keep", x) => e.keep.push(x.into()),
            ("one", x) => e.one = x.into(),
            ("with", x) => e.with.push(x.into()),
            (w @ ("for" | "also"), x) => for g in x.split(' ') { let g = GOALS.iter().find(|k| k.0 == g).ok_or("unknown goal")?.0; if w == "for" { e.goals.push(g) } else { e.also.push(g) } },
            ("restart", "explorer") => e.restart = Restart::Explorer,
            ("restart", "pc") => e.restart = Restart::Pc,
            _ => return Err("unknown condition".into()),
        },
        "reg" => {
            let (key, v) = rest.split_once(" :: ").ok_or("no ::")?;
            let (name, v) = v.split_once(" = ").ok_or("no =")?;
            let (root, path) = key.split_once('\\').ok_or("no path")?;
            let user = match root { "HKCU" => true, "HKLM" => false, _ => return Err("unknown root".into()) };
            let path = path.replace("~CV", r"Software\Microsoft\Windows\CurrentVersion").replace("~POL", r"Software\Policies\Microsoft");
            e.steps.push(Step::Reg { user, path, name: if name == "@" { String::new() } else { name.into() }, to: value(v)? });
        }
        "svc" => { let (name, how) = rest.split_once(' ').ok_or("no start")?; e.steps.push(Step::Service { name: name.into(), start: match how { "manual" => 3, "disabled" => 4, _ => return Err("unknown start".into()) } }); }
        "task" if rest.starts_with('\\') => e.steps.push(Step::Task(rest.into())),
        "app" => e.steps.push(Step::App(rest.into())),
        "last" => { e.steps.push(Step::App(rest.into())); e.lost.push(rest.into()); }
        "end" if super::quiet::may(rest) => e.ends.push(rest.into()),
        "special" if super::special::NAMES.contains(&rest) => e.steps.push(Step::Special(rest.into())),
        "feature" if super::special::known(&format!("feature:{rest}")) => e.steps.push(Step::Special(format!("feature:{rest}"))),
        "off" if super::special::known(&format!("off:{rest}")) => e.steps.push(Step::Special(format!("off:{rest}"))),
        "gone" => e.steps.push(Step::Gone(rest.strip_prefix(r"HKLM\").ok_or("only keys of the PC")?.replace("~CV", r"Software\Microsoft\Windows\CurrentVersion"))),
        _ => return Err("not understood".into()),
    }
    // Understood, but not for this Windows
    if !here { e.steps.truncate(steps); e.ends.truncate(ends); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debloat::{facts, never};
    /// Windows 10 22H2, Windows 11 from 21H2 to the newest, small and large editions
    const PCS: [Pc; 8] = [Pc { build: 19045, ent: false }, Pc { build: 19045, ent: true }, Pc { build: 22000, ent: false }, Pc { build: 22621, ent: false }, Pc { build: 22631, ent: false }, Pc { build: 26100, ent: false }, Pc { build: 26200, ent: false }, Pc { build: 28000, ent: true }];
    fn all() -> Vec<(Pc, Catalog)> { PCS.iter().map(|p| (*p, read(TEXT, *p).unwrap())).collect() }
    const HAND: Level = Level::Hand;
    #[test]
    fn every_entry_is_whole() {
        for (pc, c) in all() {
            assert!(c.entries.len() > 230);
            for (i, e) in c.entries.iter().enumerate() {
                assert!(c.entries[..i].iter().all(|o| o.id != e.id) && c.old.iter().all(|o| o.0 != e.id), "{} twice", e.id);
                assert!(e.about.ends_with('.') && [&e.loss, &e.danger].iter().all(|s| s.is_empty() || s.ends_with(['.', '"'])), "{}", e.id);
                // Nobody sees an entry that does nothing on this Windows, and no other one is empty
                let here = pc.build >= e.build && (e.until == 0 || pc.build <= e.until);
                assert!(here || e.steps.is_empty(), "{} on {pc:?}", e.id);
                for w in &e.with { assert!(c.get(w).is_some_and(|w| w.with.is_empty() && w.level == HAND), "{}: {w}", e.id); }
                for f in e.needs.iter().chain(&e.keep) { assert!(facts::KNOWN.iter().any(|k| k.0 == f) || *f == e.id, "{}: {f}", e.id); }
                assert!(e.build != 1 && (e.build == 0 || e.build >= ELEVEN) && (e.until == 0 || e.until > e.build), "{}", e.id);
                // Everybody hears what goes. The lightest level takes nothing at all.
                if e.level == Level::Light { assert!(e.loss.is_empty() && e.danger.is_empty() && e.way() == Way::Exact, "{} is light and costs something", e.id); }
                if matches!(e.level, Level::Strong | Level::Max | Level::Minimal) { assert!(!e.loss.is_empty() || !e.danger.is_empty() || e.steps.iter().all(|s| matches!(s, Step::Service { start: 3, .. } | Step::Task(_))), "{} says nothing of a loss", e.id); }
                if e.way() == Way::Store { assert!(!e.loss.is_empty() || !e.danger.is_empty() || ["apps.office", "apps.camera", "apps.spotify"].contains(&e.id.as_str()), "{} takes an app and says nothing", e.id); }
            }
        }
        // Each one is for somebody
        let l = all();
        for e in &CATALOG.entries { assert!(l.iter().any(|(_, c)| !c.get(&e.id).unwrap().steps.is_empty()), "{} is for no Windows", e.id); }
    }
    /// What cannot come back is said before it goes, and nobody but the user or a high level chooses it
    #[test]
    fn what_is_lost_is_said() {
        for (_, c) in all() { for e in c.entries.iter().filter(|e| e.way() == Way::Lost) { assert!(e.level >= Level::Strong && e.goals.is_empty() && e.loss.contains("cannot come back"), "{}", e.id); } }
        assert!(["apps.old", "apps.maps", "apps.outlook"].iter().all(|i| CATALOG.get(i).unwrap().way() == Way::Lost) && CATALOG.get("apps.photos").unwrap().way() == Way::Store && CATALOG.get("ads.start").unwrap().way() == Way::Exact);
    }
    #[test]
    fn each_windows_gets_its_own() {
        let l = all();
        let on = |n: usize, id: &str| !l[n].1.get(id).unwrap().steps.is_empty();
        assert_eq!([0, 2, 4, 6].map(|n| on(n, "explorer.menu")), [false, true, true, true]);
        assert_eq!([0, 2, 6].map(|n| on(n, "start.news")), [true, false, false]);
        assert_eq!([0, 2, 3, 4, 6].map(|n| on(n, "start.combine.full")), [true, false, false, true, true]);
        assert_eq!([0, 2, 4, 6].map(|n| on(n, "start.buttons")), [true, true, false, false]);
        assert_eq!([4, 5].map(|n| on(n, "parts.powershell2")), [true, false]);
        let consumer = |n: usize| l[n].1.get("ads.silent").unwrap().steps.iter().any(|s| matches!(s, Step::Reg { name, .. } if name == "DisableWindowsConsumerFeatures"));
        assert_eq!([0, 1, 6, 7].map(consumer), [false, true, false, true]);
        assert_eq!(["ads.start", "start.news", "explorer.menu", "ai.recall", "parts.powershell2"].map(|i| CATALOG.get(i).unwrap().system()), ["10 and 11", "10", "11", "11 from 24H2", "10, and 11 to 23H2"]);
        let f = |s: &str, build, ent| fits(s, Pc { build, ent });
        assert_eq!([f("10", 19045, false), f("11 ent", 26100, false), f("10|22631+", 22621, false), f("10|22631+", 22631, false), f("22000-22630", 22621, false)], [Ok(true), Ok(false), Ok(false), Ok(true), Ok(true)]);
        assert!(f("12", 1, true).is_err() && f("x+", 1, true).is_err() && f("", 1, true).is_err());
    }
    /// The level that is chosen for you, on every Windows: nothing in it can reach what must always work
    #[test]
    fn the_usual_level_breaks_nothing() {
        // Service by service, so that a new one has to be thought about here
        const MAY: &[&str] = &["DiagTrack", "RemoteRegistry", "WerSvc", "WSAIFabricSvc", "NvTelemetryContainer"];
        const NEVER: &[&str] = &["windowsupdate|", r"\windowsupdate\au", "windows defender|", "real-time", "firewall", "windowsstore", "webview", "edgeupdate", "bluetooth", "\\print", "audio", "tcpip", "wlansvc", "dnsclient", "winlogon", "logonui", r"policies\system|", "deviceinstall", "device installer", "driversearching", "xbox", "gameconfigstore", "featuremanagement"];
        for (pc, c) in all() {
            let l: Vec<&Entry> = c.entries.iter().filter(|e| e.level <= Level::Recommended).flat_map(|e| std::iter::once(e).chain(e.with.iter().filter_map(|w| c.get(w)))).collect();
            assert!(l.len() > 60);
            for e in l {
                assert!(e.danger.is_empty() && !e.guarded() && e.way() != Way::Lost && e.risk() < Risk::High, "{} on {pc:?}", e.id);
                for s in &e.steps { match s {
                    Step::Service { name, .. } => assert!(MAY.contains(&name.as_str()), "{}: {name}", e.id),
                    Step::Task(p) => assert!(!never::task(p), "{}: {p}", e.id),
                    Step::App(a) => { let a = a.to_lowercase(); assert!(!never::app(&a) && !never::last(&a) && !["xbox", "gaming", "windowsstore", "windows.photos", "calculator", "camera", "notepad", "screensketch", "zune", "terminal", "remotedesktop", "quickassist", "yourphone"].iter().any(|n| a.contains(n)), "{}: {a}", e.id); }
                    Step::Reg { path, name, .. } => { let k = format!("{path}|{name}").to_lowercase(); let bad: Vec<_> = NEVER.iter().filter(|n| k.contains(*n)).collect(); assert!(bad.is_empty(), "{}: {k} {bad:?}", e.id); }
                    Step::Special(n) => assert!(n.starts_with("dns.") || n == "off:Recall", "{}: {n}", e.id),
                    Step::Gone(p) => panic!("{}: {p}", e.id),
                } }
            }
        }
    }
    /// Dangerous entries are marked, explained and in no level but the last
    #[test]
    fn red_is_never_chosen_for_you() {
        for (_, c) in all() { for e in &c.entries {
            assert!(e.danger.is_empty() || e.level >= Level::Minimal && e.goals.is_empty(), "{} is dangerous and in a level or a goal", e.id);
            for s in &e.steps { let careful = match s { Step::Reg { path, name, .. } => never::careful(&format!("{path}|{name}")), Step::Service { name, start: 4 } => never::careful(&format!("service|{name}")), Step::App(a) => never::last(a), Step::Special(n) => ["edge", "onedrive", "keys.help"].contains(&n.as_str()), _ => false }; assert!(!careful || !e.danger.is_empty(), "{} has to be red: {s:?}", e.id); }
        } }
    }
    /// Every policy of these browsers brings along what keeps their secure DNS on
    #[test]
    fn browsers_keep_their_dns() {
        let l = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for e in &CATALOG.entries { for b in ["edge", "chrome", "firefox"] {
            let place = match b { "edge" => r"Policies\Microsoft\Edge", "chrome" => r"Policies\Google\Chrome", _ => r"Policies\Mozilla\Firefox" };
            if e.steps.iter().any(|s| matches!(s, Step::Reg { path, .. } if path.contains(place))) { assert!(e.with.contains(&format!("{b}.dns")), "{}", e.id); }
        } }
        assert_eq!(along(&l(&["chrome.ai"]), &[], &[]), (l(&["chrome.dns"]), vec![]));
        assert_eq!(along(&[], &l(&["chrome.ai"]), &l(&["chrome.ai", "chrome.data", "chrome.dns"])), (vec![], vec![]), "another one still needs it");
        assert_eq!(along(&[], &l(&["chrome.ai", "chrome.data"]), &l(&["chrome.ai", "chrome.data", "chrome.dns"])), (vec![], l(&["chrome.dns"])));
        assert_eq!(along(&l(&["chrome.offers"]), &l(&["chrome.ai"]), &l(&["chrome.ai", "chrome.dns"])).1, l(&[]), "the new one needs it");
        assert_eq!(along(&l(&["brave.data", "games.dvr"]), &[], &[]), (vec![], vec![]));
    }
    #[test]
    fn choices_belong_together() {
        for (_, c) in all() {
            let mut names: Vec<&str> = c.entries.iter().map(|e| e.one.as_str()).collect();
            names.dedup();
            for n in names.iter().filter(|n| !n.is_empty()) {
                assert_eq!(names.iter().filter(|m| m == &n).count(), 1, "{n} is torn apart");
                let l: Vec<&Entry> = c.entries.iter().filter(|e| e.one == **n).collect();
                assert!(l.len() > 1 && l.iter().all(|e| !e.choice().1.is_empty() && e.choice().0 == l[0].choice().0 && e.group == l[0].group && e.about == l[0].about), "{n}");
            }
            let regs: Vec<(&Entry, &String, &String, bool)> = c.entries.iter().flat_map(|e| e.steps.iter().filter_map(move |s| if let Step::Reg { user, path, name, .. } = s { Some((e, path, name, *user)) } else { None })).collect();
            for (i, a) in regs.iter().enumerate() { for b in &regs[..i] { assert!(!(a.1.eq_ignore_ascii_case(b.1) && a.2.eq_ignore_ascii_case(b.2) && a.3 == b.3) || a.0.against(b.0), "{} and {}: {}", a.0.id, b.0.id, a.2); } }
        }
    }
    /// A goal chooses nothing dangerous, no protection, and only one of a kind
    #[test]
    fn goals_choose_what_is_safe() {
        for (g, _, about) in GOALS {
            let l: Vec<&Entry> = CATALOG.entries.iter().filter(|e| e.goals.contains(&g)).collect();
            assert!(l.len() > 12 && about.ends_with('.'), "{g}: {}", l.len());
            for e in &l { assert!(e.danger.is_empty() && !e.guarded() && e.way() != Way::Lost && e.one.is_empty() && !e.also.contains(&g), "{g}: {}", e.id); }
            // Fewer processes belong to each of them
            for id in ["services.split", "privacy.tasks", "system.scans"] { assert!(l.iter().any(|e| e.id == id), "{g}: {id}"); }
        }
        assert!(read("== g | G | g\n# x | X | light\n? for speed", PCS[0]).is_err());
    }
    #[test]
    fn never_touches_what_is_protected() {
        for (_, c) in all() { for e in &c.entries { for s in &e.steps { match s {
            Step::Service { name, .. } => assert!(!never::service(name) && (e.guarded() || !never::RISKY_SERVICES.contains(&name.as_str())), "{}: {name}", e.id),
            Step::App(name) => { assert!(!never::app(name), "{}: {name}", e.id); let p = name.trim_matches('*').to_lowercase(); if p.len() < name.len() { assert!(p.len() >= 7 && never::APPS.iter().chain(never::LAST).all(|a| !a.to_lowercase().contains(&p) && (name.starts_with('*') || !p.starts_with(&a.to_lowercase()))), "{}: {name} is too wide", e.id); } }
            Step::Gone(path) => assert!(!never::key(path, "") && path.matches('\\').count() > 5, "{}: {path}", e.id),
            Step::Reg { path, name, .. } => assert!(!never::key(path, name), "{}: {path} {name}", e.id),
            Step::Task(p) => assert!(!never::task(p) && (e.guarded() || !p.to_lowercase().starts_with(never::RISKY_TASKS)), "{}: {p}", e.id),
            Step::Special(n) => assert!(super::super::special::known(n), "{}: {n}", e.id),
        } } } }
        assert!(never::key(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoUpdate"));
        for (p, n) in [(r"Software\Policies\Microsoft\Windows Defender", "DisableAntiSpyware"), (r"Software\Policies\Microsoft\Windows Defender\Real-Time Protection", "Other"), (r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA"), (r"Software\Policies\Microsoft\Windows\System", "ShellSmartScreenLevel")] { assert!(never::key(p, n), "{n}"); }
        assert!(never::app("Microsoft.StorePurchaseApp_1") && never::service("wuauserv"));
        assert!(never::task(r"\Microsoft\Windows\UpdateOrchestrator\Schedule Scan") && never::task(r"\Microsoft\Windows\Windows Defender\Other") && !never::task(r"\Microsoft\Windows\Maps\MapsUpdateTask") && !never::task(r"\Microsoft\Windows\Management Tools\x"));
    }
    /// Protection can only be turned off by entries that advise against it and that no level contains, and every exception in `never` belongs to one of them
    #[test]
    fn security_is_kept_apart() {
        let l: Vec<&Entry> = CATALOG.entries.iter().filter(|e| e.guarded()).collect();
        assert_eq!(l.len(), 4);
        assert_eq!(CATALOG.entries.iter().rev().take(4).filter(|e| e.guarded()).count(), 4, "at the end of the list");
        for e in &l { assert!(e.level == HAND && e.goals.is_empty() && e.also.is_empty() && e.danger.starts_with("Recommended: keep this on.") && CATALOG.groups[e.group].id == "security" && CATALOG.groups[e.group].about.starts_with("Recommended: keep"), "{}", e.id); }
        let used: Vec<String> = CATALOG.entries.iter().flat_map(|e| e.steps.iter().filter_map(move |s| if let Step::Reg { path, name, .. } = s && never::risky(path, name) { assert!(e.guarded(), "{}", e.id); Some(format!("{path}|{name}").to_lowercase()) } else { None })).collect();
        for r in never::RISKY.iter().filter(|r| !never::ONCE.contains(r)) { assert!(used.iter().any(|u| u == r), "{r} is allowed for nobody"); }
    }
    #[test]
    fn no_step_twice() {
        for (_, c) in all() {
            let l: Vec<_> = c.entries.iter().flat_map(|e| e.steps.iter().map(move |s| (&e.id, s))).collect();
            for (i, (id, s)) in l.iter().enumerate() { if let Some((o, _)) = l[..i].iter().find(|(_, o)| o == s) { panic!("{id} and {o}: {s:?}"); } }
        }
    }
    /// Entries of earlier versions keep their name, so that History is not a list of codes
    #[test]
    fn what_is_gone_has_a_name() { assert_eq!([CATALOG.title("privacy.licence"), CATALOG.title("ads.start"), CATALOG.title("no.such")], ["Licence reports", "Remove suggestions from Start", "no.such"]); }
    /// Generates docs/DEBLOAT.md
    fn page() -> String {
        // The newest Windows, and what is only for others comes from those
        let c = read(TEXT, Pc { build: 26200, ent: true }).unwrap();
        let ten = read(TEXT, PCS[1]).unwrap();
        let level = |l: Level| match l { Level::Light => "Light", Level::Recommended => "Recommended", Level::Strong => "Strong", Level::Max => "Maximum", Level::Minimal => "Bare", Level::Hand => "By hand" };
        let risk = |r: Risk| match r { Risk::Low => "low", Risk::Medium => "medium", Risk::High => "high" };
        let way = |w: Way| match w { Way::Exact => "exact", Way::Store => "from Windows or the Store", Way::Lost => "not all of it" };
        let full = |e: &Entry| if e.steps.is_empty() { let o = ten.get(&e.id).unwrap(); (o.risk(), o.way()) } else { (e.risk(), e.way()) };
        let count = |l: Level| c.entries.iter().filter(|e| e.level == l).count();
        let link = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect::<String>().replace(' ', "-");
        let mut t = format!("# What Hyper-Suite can change\n\n<!-- Made from tools/debloat/catalog.txt. To make it anew: set AB_WRITE=1 and run: cargo test the_page_is_current -->\n\n{} changes. A level selects its own changes and those of the levels before it. Those \"by hand\" are only made when you pick them yourself. Nothing happens before you have seen the list and pressed Start.\n\n| Level | Changes | What it covers |\n|---|---|---|\n| Light | {} | Ads, suggestions, telemetry. Nothing you use stops working |\n| Recommended | {} | Also AI, widgets and preinstalled apps that few people open. The usual choice |\n| Strong | {} | Also background services and features that some people use |\n| Maximum | {} | Also apps and comforts you may miss |\n| Bare | {} | As few processes as Windows allows, and it stays that way: also Edge, the built-in apps, printing, shared folders and indexing |\n| By hand | {} | Your choice, never part of a level |\n\n", c.entries.len(), count(Level::Light), count(Level::Recommended), count(Level::Strong), count(Level::Max), count(Level::Minimal), count(Level::Hand));
        t += &format!("Risk: **low** means that nothing else needs it. **Medium** means that something some people use stops until you undo it. **High** can break something. Such changes are marked 🔴, there are {} of them, and Hyper-Suite asks once more before it makes one. No level switches off protection or updates.\n\nUndo: **exact** means that everything is as it was before, with the values this PC had. **From Windows or the Store** means that an app is restored, without what was saved only in it. **Not all of it** means that at least one app cannot be restored.\n\nWindows: the versions a change is for. On others it is not shown. \"10\" is version 22H2. Microsoft documents most policies for Pro and higher. On Home some may have no effect.\n\nTested: every change of a setting is made and undone in a registry of its own, as Windows 10 and as Windows 11, with empty and with odd values. The strongest level with all below it was also made and undone on a real Windows 11 (build 26300, in a virtual PC), and every setting was back at its old value. The changes by hand were not tried there, and nothing was tried on a real Windows 10.\n\nThe page Optimise chooses by goal instead: {}.\n\n", c.entries.iter().filter(|e| !e.danger.is_empty()).count(), GOALS.map(|g| format!("{} ({} changes)", g.1, c.entries.iter().filter(|e| e.goals.contains(&g.0)).count())).join(", "));
        for g in &c.groups { t += &format!("- [{}](#{})\n", g.title, link(&g.title)); }
        for (n, g) in c.groups.iter().enumerate() {
            t += &format!("\n## {}\n\n{}\n\n| Change | Level | Risk | Windows | What it does | What you lose | Undo |\n|---|---|---|---|---|---|---|\n", g.title, g.about);
            for l in c.entries.iter().filter(|e| e.group == n).collect::<Vec<_>>().chunk_by(|a, b| a.against(b)) {
                let e = l[0];
                let (title, about) = if e.one.is_empty() { (e.title.clone(), e.about.clone()) } else { (e.choice().0.into(), format!("{} One of: {}.", e.about, l.iter().map(|e| e.choice().1).collect::<Vec<_>>().join(", "))) };
                let loss = l.iter().filter(|e| !e.loss.is_empty()).map(|x| if l.len() > 1 { format!("{}: {}", x.choice().1, x.loss) } else { x.loss.clone() }).collect::<Vec<_>>().join(" ");
                let red = l.iter().filter(|e| !e.danger.is_empty()).map(|x| if l.len() > 1 { format!("🔴 {}: {}", x.choice().1, x.danger) } else { format!("🔴 {}", x.danger) }).collect::<Vec<_>>().join(" ");
                t += &format!("| {title} | {} | {} | {} | {about} | {} | {} |\n", level(e.level), risk(l.iter().map(|e| full(e).0).max().unwrap()), e.system(), [loss, red].join(" ").trim(), way(full(e).1));
            }
        }
        t
    }
    #[test]
    fn the_page_is_current() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/DEBLOAT.md");
        if std::env::var_os("AB_WRITE").is_some() { std::fs::write(&p, page()).unwrap(); }
        assert!(std::fs::read_to_string(&p).unwrap_or_default().replace("\r\n", "\n") == page(), "docs/DEBLOAT.md is older than the catalogue. Set AB_WRITE=1 and run: cargo test the_page_is_current");
    }
    #[test]
    fn mistakes_are_found() {
        for bad in ["# x | X | light", "== a | b", "== g | G | g\n# x | X | extreme", "== g | G | g\n# x | X | light\nreg HKXX\\a :: b = dword:1", "== g | G | g\n# x | X | light\nsvc a boot", "== g | G | g\n# x | X | light\nrun cmd", "== g | G | g\n# x | X | light\n[9] task \\a", "== g | G | g\n# x | X | light\n[10 task \\a"] { assert!(read(bad, PCS[0]).is_err(), "{bad}"); }
    }
}
