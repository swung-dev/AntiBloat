//! Reads the built-in catalogue. It is part of the program, so nobody can put another one in its place.
use crate::sys::reg::Raw;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level { Light, Recommended, Strong, Hand }
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Step { Reg { user: bool, path: String, name: String, to: Option<Raw> }, Service { name: String, start: u32 }, Task(String), App(String), Special(String), /** A key of the PC that is taken away. */ Gone(String) }
#[derive(Debug)]
pub struct Entry { pub id: String, pub group: usize, pub title: String, pub level: Level, pub about: String, pub loss: String, pub build: u32, pub needs: Vec<String>, pub keep: Vec<String>, /** Of the entries with the same name here only one can be chosen. */ pub one: String, pub restart: Restart, pub steps: Vec<Step> }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Restart { No, Explorer, Pc }
pub struct Group { pub id: String, pub title: String, pub about: String }
pub struct Catalog { pub groups: Vec<Group>, pub entries: Vec<Entry> }

impl Catalog { pub fn get(&self, id: &str) -> Option<&Entry> { self.entries.iter().find(|e| e.id == id) } }
impl Entry {
    /// "What: Choice" in its two parts.
    pub fn choice(&self) -> (&str, &str) { if self.one.is_empty() { (&self.title, "") } else { self.title.split_once(": ").unwrap_or((&self.title, "")) } }
    pub fn against(&self, o: &Entry) -> bool { !self.one.is_empty() && self.one == o.one && self.id != o.id }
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
        let level = match level { "light" => Level::Light, "recommended" => Level::Recommended, "strong" => Level::Strong, "hand" => Level::Hand, _ => return Err("unknown level".into()) };
        let group = c.groups.len().checked_sub(1).ok_or("no group yet")?;
        c.entries.push(Entry { id: id.into(), group, title: title.into(), level, about: String::new(), loss: String::new(), build: 0, needs: vec![], keep: vec![], one: String::new(), restart: Restart::No, steps: vec![] });
        return Ok(());
    }
    let e = c.entries.last_mut().ok_or("no entry yet")?;
    match word {
        ">" => e.about = rest.into(),
        "!" => e.loss = rest.into(),
        "?" => match rest.split_once(' ').ok_or("condition without value")? {
            ("build", n) => e.build = n.parse().map_err(|_| "not a number")?,
            ("needs", x) => e.needs.push(x.into()),
            ("keep", x) => e.keep.push(x.into()),
            ("one", x) => e.one = x.into(),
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
        "special" if super::special::NAMES.contains(&rest) => e.steps.push(Step::Special(rest.into())),
        "feature" if super::special::known(&format!("feature:{rest}")) => e.steps.push(Step::Special(format!("feature:{rest}"))),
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
        assert!(c.entries.len() > 170);
        for (i, e) in c.entries.iter().enumerate() {
            assert!(c.entries[..i].iter().all(|o| o.id != e.id), "{} twice", e.id);
            assert!(!e.steps.is_empty() && e.about.ends_with('.') && (e.loss.is_empty() || e.loss.ends_with('.')), "{}", e.id);
            for f in e.needs.iter().chain(&e.keep) { assert!(facts::KNOWN.iter().any(|k| k.0 == f), "{}: {f}", e.id); }
            // Whoever loses something has to be told. "light" means that nothing worth a warning gets lost
            if e.level == Level::Strong { assert!(!e.loss.is_empty() || e.steps.iter().all(|s| matches!(s, Step::Service { start: 3, .. } | Step::Task(_))), "{} says nothing of a loss", e.id); }
        }
    }
    /// They stand next to each other, share what they are about, and no choice is there twice.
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
        // Whoever changes the same thing in another way has to be one of several
        let regs: Vec<(&Entry, &String, &String, bool)> = c.entries.iter().flat_map(|e| e.steps.iter().filter_map(move |s| if let Step::Reg { user, path, name, .. } = s { Some((e, path, name, *user)) } else { None })).collect();
        for (i, a) in regs.iter().enumerate() { for b in &regs[..i] { assert!(!(a.1.eq_ignore_ascii_case(b.1) && a.2.eq_ignore_ascii_case(b.2) && a.3 == b.3) || a.0.against(b.0), "{} and {}: {}", a.0.id, b.0.id, a.2); } }
    }
    #[test]
    fn never_touches_what_is_protected() {
        for e in &CATALOG.entries { for s in &e.steps { match s {
            Step::Service { name, .. } => assert!(!never::service(name), "{}: {name}", e.id),
            Step::App(name) => { assert!(!never::app(name), "{}: {name}", e.id); let p = name.trim_matches('*').to_lowercase(); if p.len() < name.len() { assert!(p.len() >= 7 && never::APPS.iter().chain(never::LAST).all(|a| !a.to_lowercase().contains(&p) && (name.starts_with('*') || !p.starts_with(&a.to_lowercase()))), "{}: {name} is too wide", e.id); } }
            Step::Gone(path) => assert!(!never::key(path, "") && path.matches('\\').count() > 5, "{}: {path}", e.id),
            Step::Reg { path, name, .. } => assert!(!never::key(path, name), "{}: {path} {name}", e.id),
            _ => {}
        } } }
        assert!(never::key(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoUpdate"));
        assert!(never::app("Microsoft.StorePurchaseApp_1") && never::service("wuauserv"));
    }
    #[test]
    fn no_step_twice() {
        let all: Vec<_> = CATALOG.entries.iter().flat_map(|e| e.steps.iter().map(move |s| (&e.id, s))).collect();
        for (i, (id, s)) in all.iter().enumerate() { if let Some((o, _)) = all[..i].iter().find(|(_, o)| o == s) { panic!("{id} and {o}: {s:?}"); } }
    }
    #[test]
    fn mistakes_are_found() {
        for bad in ["# x | X | light", "== a | b", "== g | G | g\n# x | X | extreme", "== g | G | g\n# x | X | light\nreg HKXX\\a :: b = dword:1", "== g | G | g\n# x | X | light\nsvc a boot", "== g | G | g\n# x | X | light\nrun cmd"] { assert!(read(bad).is_err(), "{bad}"); }
    }
}
