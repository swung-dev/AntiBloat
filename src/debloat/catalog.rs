//! Parser of the catalogue, which is compiled into the exe.
use crate::sys::reg::Raw;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level { Light, Recommended, Strong, /** Everything that can go without breaking something */ Max, /** What Windows X-Lite removes on top of that */ XLite, Hand }
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Step { Reg { user: bool, path: String, name: String, to: Option<Raw> }, Service { name: String, start: u32 }, Task(String), App(String), Special(String), /** Deletes a key below HKLM */ Gone(String) }
#[derive(Debug)]
pub struct Entry { pub id: String, pub group: usize, pub title: String, pub level: Level, pub about: String, pub loss: String, /** Shown in red */ pub danger: String, pub build: u32, pub needs: Vec<String>, pub keep: Vec<String>, /** Only one entry of this group can be active */ pub one: String, /** Entries that have to go along with this one */ pub with: Vec<String>, /** Goals of the page Optimize that choose it */ pub goals: Vec<&'static str>, /** Goals that only show it */ pub also: Vec<&'static str>, pub restart: Restart, /** Programs that are still running afterwards and are ended */ pub ends: Vec<String>, pub steps: Vec<Step> }
/// What a PC can be optimised for: id, name, and what that means
pub const GOALS: [(&str, &str, &str); 3] = [
    ("daily", "Everyday", "Fewer processes and less work in the background. Nothing you use every day goes."),
    ("games", "Games", "The game gets the PC: no recording in the background, fewer processes, and what Microsoft recommends for games."),
    ("weak", "Weak PC", "For 8 GB of memory or less and slow processors: browsers give memory back, no effects, as little as possible in the background."),
];
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Restart { No, Explorer, Pc }
pub struct Group { pub id: String, pub title: String, pub about: String }
pub struct Catalog { pub groups: Vec<Group>, pub entries: Vec<Entry> }

impl Catalog {
    pub fn get(&self, id: &str) -> Option<&Entry> { self.entries.iter().find(|e| e.id == id) }
    /// Never chosen by itself, only together with those that need it
    pub fn goes_along(&self, id: &str) -> bool { self.entries.iter().any(|e| e.with.iter().any(|w| w == id)) }
}
impl Entry {
    /// "What: Choice" split in two
    pub fn choice(&self) -> (&str, &str) { if self.one.is_empty() { (&self.title, "") } else { self.title.split_once(": ").unwrap_or((&self.title, "")) } }
    /// Turns off protection or updates. Never imported or repeated automatically, only the X-Lite level preselects it.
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

pub static CATALOG: LazyLock<Catalog> = LazyLock::new(|| read(include_str!("../../catalog/catalog.txt")).expect("catalogue"));

fn value(s: &str) -> Result<Option<Raw>, String> {
    let s = s.trim();
    if s == "-" { return Ok(None); }
    let (kind, v) = s.split_once(':').ok_or("value without kind")?;
    Ok(Some(match kind {
        "dword" => Raw::dword(v.parse().map_err(|_| "not a number")?),
        "sz" => Raw::text(v),
        "hex" => Raw { kind: 3, data: v.split(',').map(|b| u8::from_str_radix(b, 16)).collect::<Result<_, _>>().map_err(|_| "not hexadecimal")? },
        _ => return Err(format!("unknown kind {kind}")),
    }))
}

pub fn read(text: &str) -> Result<Catalog, String> {
    let mut c = Catalog { groups: vec![], entries: vec![] };
    for (n, line) in text.lines().enumerate() {
        one(&mut c, line.trim_end()).map_err(|e| format!("line {}: {e}: {line}", n + 1))?;
    }
    Ok(c)
}

fn one(c: &mut Catalog, l: &str) -> Result<(), String> {
    if l.is_empty() || l.starts_with("//") { return Ok(()); }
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
        let level = match level { "light" => Level::Light, "recommended" => Level::Recommended, "strong" => Level::Strong, "max" => Level::Max, "xlite" => Level::XLite, "hand" => Level::Hand, _ => return Err("unknown level".into()) };
        let group = c.groups.len().checked_sub(1).ok_or("no group yet")?;
        c.entries.push(Entry { id: id.into(), group, title: title.into(), level, about: String::new(), loss: String::new(), danger: String::new(), build: 0, needs: vec![], keep: vec![], one: String::new(), with: vec![], goals: vec![], also: vec![], restart: Restart::No, ends: vec![], steps: vec![] });
        return Ok(());
    }
    let e = c.entries.last_mut().ok_or("no entry yet")?;
    match word {
        ">" => e.about = rest.into(),
        "!" => e.loss = rest.into(),
        "!!" => e.danger = rest.into(),
        "?" => match rest.split_once(' ').ok_or("condition without value")? {
            ("build", n) => e.build = n.parse().map_err(|_| "not a number")?,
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
        "end" if super::quiet::may(rest) => e.ends.push(rest.into()),
        "special" if super::special::NAMES.contains(&rest) => e.steps.push(Step::Special(rest.into())),
        "feature" if super::special::known(&format!("feature:{rest}")) => e.steps.push(Step::Special(format!("feature:{rest}"))),
        "off" if super::special::known(&format!("off:{rest}")) => e.steps.push(Step::Special(format!("off:{rest}"))),
        "gone" => e.steps.push(Step::Gone(rest.strip_prefix(r"HKLM\").ok_or("only keys of the PC")?.replace("~CV", r"Software\Microsoft\Windows\CurrentVersion"))),
        _ => return Err("not understood".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debloat::{facts, never};
    #[test]
    fn every_entry_is_whole() {
        let c = &*CATALOG;
        assert!(c.entries.len() > 230);
        for (i, e) in c.entries.iter().enumerate() {
            assert!(c.entries[..i].iter().all(|o| o.id != e.id), "{} twice", e.id);
            assert!(!e.steps.is_empty() && e.about.ends_with('.') && (e.loss.is_empty() || e.loss.ends_with('.')), "{}", e.id);
            for w in &e.with { assert!(c.get(w).is_some_and(|w| w.with.is_empty() && w.level == Level::Hand), "{}: {w}", e.id); }
            for f in e.needs.iter().chain(&e.keep) { assert!(facts::KNOWN.iter().any(|k| k.0 == f), "{}: {f}", e.id); }
            // Every entry with a cost must say so, "light" ones have none
            if matches!(e.level, Level::Strong | Level::Max) { assert!(!e.loss.is_empty() || e.steps.iter().all(|s| matches!(s, Step::Service { start: 3, .. } | Step::Task(_))), "{} says nothing of a loss", e.id); }
        }
    }
    /// Dangerous entries are marked, explained and in no level but X-Lite
    #[test]
    fn red_is_never_chosen_for_you() {
        for e in &CATALOG.entries {
            assert!(e.danger.is_empty() || e.level >= Level::XLite && e.goals.is_empty() && e.danger.ends_with('.'), "{} is dangerous and in a level or a goal", e.id);
            for s in &e.steps { let careful = match s { Step::Reg { path, name, .. } => never::careful(&format!("{path}|{name}")), Step::Service { name, start: 4 } => never::careful(&format!("service|{name}")), Step::App(a) => never::last(a), Step::Special(n) => ["edge", "onedrive"].contains(&n.as_str()), _ => false }; assert!(!careful || !e.danger.is_empty(), "{} has to be red: {s:?}", e.id); }
        }
    }
    /// Every policy of these browsers brings along what keeps their secure DNS on
    #[test]
    fn browsers_keep_their_dns() {
        let l = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for e in &CATALOG.entries { for b in ["edge", "chrome", "firefox"] {
            let place = match b { "edge" => r"Policies\Microsoft\Edge", "chrome" => r"Policies\Google\Chrome", _ => r"Policies\Mozilla\Firefox" };
            if !e.guarded() && e.steps.iter().any(|s| matches!(s, Step::Reg { path, .. } if path.contains(place))) { assert!(e.with.contains(&format!("{b}.dns")), "{}", e.id); }
        } }
        assert_eq!(along(&l(&["chrome.ai"]), &[], &[]), (l(&["chrome.dns"]), vec![]));
        assert_eq!(along(&[], &l(&["chrome.ai"]), &l(&["chrome.ai", "chrome.data", "chrome.dns"])), (vec![], vec![]), "another one still needs it");
        assert_eq!(along(&[], &l(&["chrome.ai", "chrome.data"]), &l(&["chrome.ai", "chrome.data", "chrome.dns"])), (vec![], l(&["chrome.dns"])));
        assert_eq!(along(&l(&["chrome.offers"]), &l(&["chrome.ai"]), &l(&["chrome.ai", "chrome.dns"])).1, l(&[]), "the new one needs it");
        assert_eq!(along(&l(&["brave.data", "games.dvr"]), &[], &[]), (vec![], vec![]));
    }
    #[test]
    fn choices_belong_together() {
        let c = &*CATALOG;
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
    /// A goal chooses nothing dangerous, no protection, and only one of a kind
    #[test]
    fn goals_choose_what_is_safe() {
        for (g, _, about) in GOALS {
            let l: Vec<&Entry> = CATALOG.entries.iter().filter(|e| e.goals.contains(&g)).collect();
            assert!(l.len() > 12 && about.ends_with('.'), "{g}: {}", l.len());
            for e in &l { assert!(e.danger.is_empty() && !e.guarded() && e.one.is_empty() && !e.also.contains(&g), "{g}: {}", e.id); }
            // Fewer processes belong to each of them
            for id in ["services.split", "privacy.tasks", "system.scans"] { assert!(l.iter().any(|e| e.id == id), "{g}: {id}"); }
        }
        assert!(read("== g | G | g\n# x | X | light\n? for speed").is_err());
    }
    #[test]
    fn never_touches_what_is_protected() {
        for e in &CATALOG.entries { for s in &e.steps { match s {
            Step::Service { name, .. } => assert!(!never::service(name) && (e.guarded() || !never::RISKY_SERVICES.contains(&name.as_str())), "{}: {name}", e.id),
            Step::App(name) => { assert!(!never::app(name), "{}: {name}", e.id); let p = name.trim_matches('*').to_lowercase(); if p.len() < name.len() { assert!(p.len() >= 7 && never::APPS.iter().chain(never::LAST).all(|a| !a.to_lowercase().contains(&p) && (name.starts_with('*') || !p.starts_with(&a.to_lowercase()))), "{}: {name} is too wide", e.id); } }
            Step::Gone(path) => assert!(!never::key(path, "") && path.matches('\\').count() > 5, "{}: {path}", e.id),
            Step::Reg { path, name, .. } => assert!(!never::key(path, name), "{}: {path} {name}", e.id),
            _ => {}
        } } }
        assert!(never::key(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoUpdate"));
        for (p, n) in [(r"Software\Policies\Microsoft\Windows Defender", "DisableAntiSpyware"), (r"Software\Policies\Microsoft\Windows Defender\Real-Time Protection", "Other"), (r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA"), (r"Software\Policies\Microsoft\Windows\System", "ShellSmartScreenLevel")] { assert!(never::key(p, n), "{n}"); }
        assert!(never::app("Microsoft.StorePurchaseApp_1") && never::service("wuauserv"));
    }
    /// Protection can only be turned off by entries that advise against it, and every exception in `never` belongs to one of them
    #[test]
    fn security_is_kept_apart() {
        let l: Vec<&Entry> = CATALOG.entries.iter().filter(|e| e.guarded()).collect();
        assert_eq!(l.len(), 4);
        for e in &l { assert!(e.level == Level::XLite && e.danger.starts_with("Recommended: keep this on.") && CATALOG.groups[e.group].id == "security" && CATALOG.groups[e.group].about.starts_with("Recommended: keep"), "{}", e.id); }
        let used: Vec<String> = CATALOG.entries.iter().flat_map(|e| e.steps.iter().filter_map(move |s| if let Step::Reg { path, name, .. } = s && never::risky(path, name) { assert!(e.guarded(), "{}", e.id); Some(format!("{path}|{name}").to_lowercase()) } else { None })).collect();
        for r in never::RISKY { assert!(used.iter().any(|u| u == r), "{r} is allowed for nobody"); }
    }
    #[test]
    fn no_step_twice() {
        let all: Vec<_> = CATALOG.entries.iter().flat_map(|e| e.steps.iter().map(move |s| (&e.id, s))).collect();
        for (i, (id, s)) in all.iter().enumerate() { if let Some((o, _)) = all[..i].iter().find(|(_, o)| o == s) { panic!("{id} and {o}: {s:?}"); } }
    }
    /// Generates docs/DEBLOAT.md
    fn page() -> String {
        let c = &*CATALOG;
        let level = |l: Level| match l { Level::Light => "Light", Level::Recommended => "Recommended", Level::Strong => "Strong", Level::Max => "Maximum", Level::XLite => "X-Lite", Level::Hand => "By hand" };
        let count = |l: Level| c.entries.iter().filter(|e| e.level == l).count();
        let link = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect::<String>().replace(' ', "-");
        let mut t = format!("# What AntiBloat can change\n\n<!-- Made from catalog/catalog.txt. To make it anew: set AB_WRITE=1 and run: cargo test the_page_is_current -->\n\n{} entries. A level selects its own entries and those of the levels before it. Entries \"by hand\" are only changed when you pick them yourself.\n\n| Level | Entries | What it covers |\n|---|---|---|\n| Light | {} | Ads, suggestions, telemetry. Nothing you use stops working |\n| Recommended | {} | Also AI, widgets and preinstalled apps that few people open |\n| Strong | {} | Also background services and features that some people use |\n| Maximum | {} | Also apps and comforts you may miss. Nothing breaks |\n| X-Lite | {} | As few processes as Windows allows, and it stays that way: also Edge, the built-in apps, printing, shared folders, indexing, Defender, SmartScreen, UAC and updates |\n| By hand | {} | Your choice, never part of a level |\n\n🔴 marks what can break something for people who do not expect it. Only the X-Lite level contains such entries, and AntiBloat asks once more before it touches one. There are {} of them.\n\nThe page Optimize chooses by goal instead: {}.\n\n", c.entries.len(), count(Level::Light), count(Level::Recommended), count(Level::Strong), count(Level::Max), count(Level::XLite), count(Level::Hand), c.entries.iter().filter(|e| !e.danger.is_empty()).count(), GOALS.map(|g| format!("{} ({} entries)", g.1, c.entries.iter().filter(|e| e.goals.contains(&g.0)).count())).join(", "));
        for g in &c.groups { t += &format!("- [{}](#{})\n", g.title, link(&g.title)); }
        for (n, g) in c.groups.iter().enumerate() {
            t += &format!("\n## {}\n\n{}\n\n| Entry | Level | What it does | What you lose |\n|---|---|---|---|\n", g.title, g.about);
            for l in c.entries.iter().filter(|e| e.group == n).collect::<Vec<_>>().chunk_by(|a, b| a.against(b)) {
                let e = l[0];
                let (title, about) = if e.one.is_empty() { (e.title.clone(), e.about.clone()) } else { (e.choice().0.into(), format!("{} One of: {}.", e.about, l.iter().map(|e| e.choice().1).collect::<Vec<_>>().join(", "))) };
                let loss = l.iter().filter(|e| !e.loss.is_empty()).map(|x| if l.len() > 1 { format!("{}: {}", x.choice().1, x.loss) } else { x.loss.clone() }).collect::<Vec<_>>().join(" ");
                let red = l.iter().filter(|e| !e.danger.is_empty()).map(|x| if l.len() > 1 { format!("🔴 {}: {}", x.choice().1, x.danger) } else { format!("🔴 {}", x.danger) }).collect::<Vec<_>>().join(" ");
                t += &format!("| {title} | {} | {about} | {} |\n", level(e.level), [loss, red].join(" ").trim());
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
        for bad in ["# x | X | light", "== a | b", "== g | G | g\n# x | X | extreme", "== g | G | g\n# x | X | light\nreg HKXX\\a :: b = dword:1", "== g | G | g\n# x | X | light\nsvc a boot", "== g | G | g\n# x | X | light\nrun cmd"] { assert!(read(bad).is_err(), "{bad}"); }
    }
}
