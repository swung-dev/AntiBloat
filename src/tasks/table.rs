//! What stands in the tables. Nothing here asks Windows for anything, so all of it can be tested with made-up processes.
use super::{data::Proc, history::Use, services::Service};
use crate::{debloat::startup, files::list::size_text};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key { /** A heading. */ Head(&'static str), /** All processes of one app. */ Group(String), Proc(u32, i64), Person(u32), Used(String), Start(usize), Service(String), /** A connection of a group. */ Link(String, usize) }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Cell { pub text: String, /** How much of the PC that is, 0 to 1. */ pub heat: f32 }
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub key: Key, pub name: String, /** In grey behind the name. */ pub note: String, /** Address of its picture. */ pub icon: String, pub depth: u8, /** Can be unfolded, and is or is not. */ pub fold: Option<bool>, pub cells: Vec<Cell>,
    pub eased: bool, pub asleep: bool, pub hung: bool, /** Its switch. */ pub on: Option<bool>,
}
impl Line { pub fn new(key: Key, name: &str) -> Line { Line { key, name: name.into(), note: String::new(), icon: String::new(), depth: 0, fold: None, cells: vec![], eased: false, asleep: false, hung: false, on: None } } }
pub struct Column { pub name: &'static str, pub wide: f32, pub right: bool }
const fn c(name: &'static str, wide: f32, right: bool) -> Column { Column { name, wide, right } }

pub const LOAD: [Column; 5] = [c("CPU", 78.0, true), c("Memory", 84.0, true), c("Disk", 84.0, true), c("Network", 84.0, true), c("GPU", 78.0, true)];
pub const DETAILS: [Column; 8] = [c("PID", 58.0, true), c("Status", 84.0, false), c("User", 100.0, false), c("CPU", 74.0, true), c("Memory", 78.0, true), c("Threads", 62.0, true), c("Handles", 66.0, true), c("Type", 50.0, false)];
pub const USED: [Column; 3] = [c("In front", 110.0, true), c("CPU time", 110.0, true), c("Network", 110.0, true)];
pub const START: [Column; 3] = [c("Made by", 170.0, false), c("Started from", 130.0, false), c("Starts with Windows", 140.0, true)];
pub const SERVICES: [Column; 4] = [c("PID", 60.0, true), c("Status", 84.0, false), c("Starts", 84.0, false), c("Group", 150.0, false)];

pub fn percent(v: f32) -> String { let v = v * 100.0; if v < 0.05 { "0 %".into() } else if v < 9.95 { format!("{v:.1} %") } else { format!("{v:.0} %") } }
pub fn speed(b: f64) -> String { if b < 1024.0 { "0 KB/s".into() } else if b < 1048576.0 * 0.9 { format!("{:.0} KB/s", b / 1024.0) } else if b < 1048576.0 * 999.0 { format!("{:.1} MB/s", b / 1048576.0) } else { format!("{:.1} GB/s", b / 1073741824.0) } }
pub fn megabytes(b: u64) -> String { let m = b as f64 / 1048576.0; if m < 10.0 { format!("{m:.1} MB") } else if m < 1000.0 { format!("{m:.0} MB") } else { format!("{:.2} GB", m / 1024.0) } }
pub fn span(s: f64) -> String { let s = s as u64; if s >= 3600 { format!("{} h {:02} min", s / 3600, s / 60 % 60) } else if s >= 60 { format!("{} min", s / 60) } else { format!("{s} s") } }

/// The numbers that a process adds up to.
#[derive(Clone, Copy, Default, Debug)]
pub struct Sum { pub cpu: f32, pub memory: u64, pub disk: f64, pub net: f64, pub gpu: f32 }
impl Sum {
    pub fn of<'a>(l: impl Iterator<Item = &'a Proc>) -> Sum { l.fold(Sum::default(), |s, p| Sum { cpu: s.cpu + p.cpu, memory: s.memory + p.raw.memory, disk: s.disk + p.disk, net: s.net + p.net, gpu: (s.gpu + p.gpu).min(1.0) }) }
    /// By a column of the table. The first one is the processor.
    fn by(&self, n: usize) -> f64 { match n { 0 => self.cpu as f64, 1 => self.memory as f64, 2 => self.disk, 3 => self.net, _ => self.gpu as f64 } }
    fn cells(&self, total: u64) -> Vec<Cell> {
        // A little is a little, and not nothing: the root lifts small values up to where the eye sees them
        let warm = |v: f64| (v.clamp(0.0, 1.0) as f32).sqrt();
        vec![Cell { text: percent(self.cpu), heat: warm(self.cpu as f64) }, Cell { text: megabytes(self.memory), heat: warm(self.memory as f64 / total.max(1) as f64 * 1.5) }, Cell { text: speed(self.disk), heat: warm(self.disk / 200e6) }, Cell { text: speed(self.net), heat: warm(self.net / 30e6) }, Cell { text: percent(self.gpu), heat: warm(self.gpu as f64) }]
    }
}

pub struct Group { pub key: String, pub title: String, pub icon: String, pub kind: usize, pub members: Vec<usize>, pub sum: Sum }
pub const KINDS: [&str; 3] = ["Apps", "Background", "Windows"];

/// Helpers that belong to whoever has started them.
fn helper(exe: &str) -> bool { matches!(exe, "conhost.exe" | "openconsole.exe" | "msedgewebview2.exe" | "crashpad_handler.exe" | "werfault.exe") }
/// Processes of one program are one app, whatever their number.
pub fn groups(l: &[Proc]) -> Vec<Group> {
    let at: HashMap<u32, usize> = l.iter().enumerate().map(|(n, p)| (p.raw.id, n)).collect();
    let owner = |mut n: usize| {
        for _ in 0..8 {
            let p = &l[n];
            if !helper(&p.raw.name.to_lowercase()) { break; }
            match at.get(&p.raw.parent) { Some(up) if *up != n && l[*up].raw.born <= p.raw.born && !matches!(l[*up].raw.name.to_lowercase().as_str(), "svchost.exe" | "explorer.exe" | "services.exe" | "csrss.exe") => n = *up, _ => break }
        }
        n
    };
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut all: Vec<Group> = vec![];
    for (n, p) in l.iter().enumerate().filter(|p| p.1.raw.id != 0) {
        let o = &l[owner(n)];
        // Each host of services does something else
        let key = if o.facts.services.is_empty() && !o.facts.path.is_empty() { o.facts.path.to_lowercase() } else { format!("{} {}", o.raw.name, o.raw.id) };
        let g = *place.entry(key.clone()).or_insert_with(|| { all.push(Group { key, title: o.facts.title.clone(), icon: o.facts.path.clone(), kind: if o.facts.system { 2 } else { 1 }, members: vec![], sum: Sum::default() }); all.len() - 1 });
        if !p.windows.is_empty() { all[g].kind = 0; }
        all[g].members.push(n);
    }
    for g in &mut all { g.members.sort_by_key(|n| (l[*n].windows.is_empty(), l[*n].raw.born)); g.sum = Sum::of(g.members.iter().map(|n| &l[*n])); }
    all
}

/// Programs built like a browser say in their command line what each of their processes is for.
pub fn role(command: &str) -> Option<&'static str> {
    let word = |k: &str| command.split_once(k).map(|r| r.1.split([' ', '"']).next().unwrap_or(""));
    Some(match word("--type=")? {
        "renderer" if command.contains("--extension-process") => "Extension", "renderer" => "Page", "gpu-process" => "Graphics", "crashpad-handler" => "Crash reports",
        "utility" => match word("--utility-sub-type=").unwrap_or("") { s if s.contains("Network") => "Network", s if s.contains("Audio") => "Sound", s if s.contains("Storage") => "Storage", s if s.contains("VideoCapture") => "Camera", _ => "Helper" },
        _ => "Helper",
    })
}
fn child(p: &Proc) -> Line {
    let mut l = Line::new(Key::Proc(p.raw.id, p.raw.born), &match (p.windows.first(), role(&p.facts.command)) { (Some(w), _) => w.1.clone(), (None, Some(r)) => r.into(), _ => p.facts.title.clone() });
    l.note = format!("{}", p.raw.id);
    (l.eased, l.asleep, l.hung, l.depth, l.icon) = (p.eased, p.raw.asleep, p.hung, 1, p.facts.path.clone());
    l
}
fn found(p: &Proc, q: &str) -> bool { q.split_whitespace().all(|w| p.facts.title.to_lowercase().contains(w) || p.raw.name.to_lowercase().contains(w) || p.raw.id.to_string() == w || p.facts.path.to_lowercase().contains(w) || p.windows.iter().any(|x| x.1.to_lowercase().contains(w)) || p.facts.services.iter().any(|s| s.0.to_lowercase().contains(w) || s.1.to_lowercase().contains(w))) }

/// How a table is to be shown.
pub struct Wish<'a> { pub find: &'a str, /** 0 is the name, then the columns. */ pub by: usize, pub down: bool, pub open: &'a HashSet<String>, /** While the pointer is on the table nothing jumps away from under it: the order of the last picture. */ pub hold: Option<&'a [Line]> }

fn order<T>(l: &mut [T], w: &Wish, name: impl Fn(&T) -> String, value: impl Fn(&T, usize) -> f64, key: impl Fn(&T) -> Key) {
    if w.by == 0 { l.sort_by_cached_key(|x| name(x).to_lowercase()); if w.down { l.reverse(); } } else {
        l.sort_by(|a, b| { let o = value(a, w.by - 1).total_cmp(&value(b, w.by - 1)); if w.down { o.reverse() } else { o } });
    }
    if let Some(old) = w.hold {
        let at: HashMap<&Key, usize> = old.iter().enumerate().map(|(n, l)| (&l.key, n)).collect();
        // New ones wait at the end until the pointer has gone
        l.sort_by_key(|x| at.get(&key(x)).copied().unwrap_or(usize::MAX));
    }
}

pub fn processes(l: &[Proc], total: u64, w: &Wish) -> Vec<Line> {
    let mut all = groups(l);
    let q = w.find.to_lowercase();
    if !q.is_empty() { all.retain(|g| g.members.iter().any(|n| found(&l[*n], &q))); }
    order(&mut all, w, |g| g.title.clone(), |g, n| g.sum.by(n), |g| Key::Group(g.key.clone()));
    let mut out = vec![];
    for (kind, name) in KINDS.iter().enumerate() {
        let part: Vec<&Group> = all.iter().filter(|g| g.kind == kind).collect();
        if part.is_empty() { continue; }
        let mut h = Line::new(Key::Head(name), name);
        h.note = part.len().to_string();
        out.push(h);
        for g in part {
            let open = w.open.contains(&g.key);
            let mut x = Line::new(Key::Group(g.key.clone()), &g.title);
            (x.icon, x.cells) = (g.icon.clone(), g.sum.cells(total));
            let m: Vec<&Proc> = g.members.iter().map(|n| &l[*n]).collect();
            if m.len() > 1 { x.note = m.len().to_string(); }
            (x.eased, x.asleep, x.hung) = (m.iter().all(|p| p.eased), m.iter().all(|p| p.raw.asleep), m.iter().any(|p| p.hung));
            x.fold = (m.len() > 1).then_some(open);
            out.push(x);
            if open && m.len() > 1 { for p in m { let mut x = child(p); x.cells = Sum::of(std::iter::once(p)).cells(total); out.push(x); } }
        }
    }
    out
}
fn status(p: &Proc) -> &'static str { if p.hung { "Not responding" } else if p.raw.asleep { "Suspended" } else { "Running" } }
pub fn details(l: &[Proc], total: u64, w: &Wish) -> Vec<Line> {
    let q = w.find.to_lowercase();
    let mut all: Vec<&Proc> = l.iter().filter(|p| q.is_empty() || found(p, &q)).collect();
    if matches!(w.by, 2 | 3 | 8) { all.sort_by_key(|p| match w.by { 2 => status(p).to_string(), 3 => p.facts.user.to_lowercase(), _ => p.facts.arch.to_string() }); if w.down { all.reverse(); } }
    else { order(&mut all, w, |p| p.raw.name.clone(), |p, n| match n { 0 => p.raw.id as f64, 3 => p.cpu as f64, 4 => p.raw.memory as f64, 5 => p.raw.threads as f64, 6 => p.raw.handles as f64, _ => 0.0 }, |p| Key::Proc(p.raw.id, p.raw.born)); }
    all.into_iter().map(|p| {
        let mut x = Line::new(Key::Proc(p.raw.id, p.raw.born), &p.raw.name);
        if p.raw.name.is_empty() { x.name = p.facts.title.clone(); }
        (x.icon, x.eased, x.asleep, x.hung) = (p.facts.path.clone(), p.eased, p.raw.asleep, p.hung);
        let s = Sum::of(std::iter::once(p)).cells(total);
        let t = |s: String| Cell { text: s, heat: 0.0 };
        x.cells = vec![t(p.raw.id.to_string()), t(status(p).into()), t(p.facts.user.clone()), if p.raw.id == 0 { t(percent(p.cpu)) } else { s[0].clone() }, s[1].clone(), t(p.raw.threads.to_string()), t(p.raw.handles.to_string()), t(p.facts.arch.into())];
        x
    }).collect()
}
/// Somebody who is signed in: number of the session, name, and whether it is seen on this screen.
pub type Person = (u32, String, bool);
pub fn users(l: &[Proc], people: &[Person], total: u64, w: &Wish) -> Vec<Line> {
    let mut out = vec![];
    for (id, name, here) in people {
        let mine: Vec<Proc> = l.iter().filter(|p| p.raw.session == *id).cloned().collect();
        let key = format!("session {id}");
        let mut x = Line::new(Key::Person(*id), name);
        (x.note, x.cells, x.fold) = (if *here { format!("{}, on this screen", mine.len()) } else { format!("{}, disconnected", mine.len()) }, Sum::of(mine.iter()).cells(total), Some(w.open.contains(&key)));
        out.push(x);
        if w.open.contains(&key) { out.extend(processes(&mine, total, &Wish { hold: w.hold, open: w.open, ..*w }).into_iter().filter(|x| !matches!(x.key, Key::Head(_))).map(|mut x| { x.depth += 1; x })); }
    }
    out
}
pub fn used(l: &[(String, Use)], names: &dyn Fn(&str) -> String, w: &Wish) -> Vec<Line> {
    let q = w.find.to_lowercase();
    let mut all: Vec<(String, &(String, Use))> = l.iter().map(|x| (names(&x.0), x)).filter(|x| (x.1.1.front >= 1.0 || x.1.1.cpu >= 1.0) && (q.is_empty() || x.0.to_lowercase().contains(&q) || x.1.0.contains(&q))).collect();
    order(&mut all, w, |x| x.0.clone(), |x, n| match n { 0 => x.1.1.front, 1 => x.1.1.cpu, _ => x.1.1.net as f64 }, |x| Key::Used(x.1.0.clone()));
    let most = |f: &dyn Fn(&Use) -> f64| l.iter().map(|x| f(&x.1)).fold(1.0, f64::max);
    let (a, b, c) = (most(&|u| u.front), most(&|u| u.cpu), most(&|u| u.net as f64));
    all.into_iter().map(|(name, (path, u))| {
        let mut x = Line::new(Key::Used(path.clone()), &name);
        x.icon = path.clone();
        x.cells = vec![Cell { text: if u.front >= 1.0 { span(u.front) } else { "\u{2013}".into() }, heat: (u.front / a) as f32 }, Cell { text: span(u.cpu), heat: (u.cpu / b) as f32 }, Cell { text: size_text(u.net), heat: (u.net as f64 / c) as f32 }];
        x
    }).collect()
}
pub fn startup(l: &[startup::Program], makers: &dyn Fn(&str) -> String, w: &Wish) -> Vec<Line> {
    let q = w.find.to_lowercase();
    let place = |p: &startup::Program| match p.place { startup::Place::UserRun => "Registry", startup::Place::MachineRun | startup::Place::MachineRun32 => "Registry, all users", startup::Place::UserFolder => "Startup folder", startup::Place::MachineFolder => "Folder, all users" };
    let mut all: Vec<(usize, &startup::Program)> = l.iter().enumerate().filter(|p| q.is_empty() || p.1.title.to_lowercase().contains(&q) || p.1.command.to_lowercase().contains(&q)).collect();
    order(&mut all, w, |p| p.1.title.clone(), |p, n| if n == 2 { p.1.on as u8 as f64 } else { 0.0 }, |p| Key::Start(p.0));
    if matches!(w.by, 1 | 2) { all.sort_by_cached_key(|p| if w.by == 1 { makers(&p.1.command) } else { place(p.1).into() }); if w.down { all.reverse(); } }
    all.into_iter().map(|(n, p)| {
        let mut x = Line::new(Key::Start(n), &p.title);
        x.icon = if p.command.ends_with(".lnk") { p.command.clone() } else { super::expand(&crate::settings::split(&p.command).0) };
        x.on = Some(p.on);
        x.cells = vec![Cell { text: makers(&p.command), heat: 0.0 }, Cell { text: place(p).into(), heat: 0.0 }, Cell::default()];
        x
    }).collect()
}
pub fn services(l: &[Service], w: &Wish) -> Vec<Line> {
    let q = w.find.to_lowercase();
    let mut all: Vec<&Service> = l.iter().filter(|s| q.is_empty() || s.title.to_lowercase().contains(&q) || s.name.to_lowercase().contains(&q) || s.about.to_lowercase().contains(&q) || s.id > 0 && s.id.to_string() == q).collect();
    order(&mut all, w, |s| s.title.clone(), |s, n| match n { 0 => s.id as f64, 1 => s.runs as u8 as f64, _ => 0.0 }, |s| Key::Service(s.name.clone()));
    if w.by >= 3 { all.sort_by_key(|s| if w.by == 3 { s.start.to_string() } else { s.group.to_lowercase() }); if w.down { all.reverse(); } }
    all.into_iter().map(|s| {
        let mut x = Line::new(Key::Service(s.name.clone()), &s.title);
        let t = |s: &str| Cell { text: s.into(), heat: 0.0 };
        x.cells = vec![t(&if s.id > 0 { s.id.to_string() } else { String::new() }), t(if s.moving { "Changing" } else if s.runs { "Running" } else { "Stopped" }), t(s.start), t(&s.group)];
        x.asleep = !s.runs;
        x
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{super::data::Facts, *};
    use std::sync::Arc;
    pub fn made(id: u32, parent: u32, path: &str, cpu: f32, window: &str, command: &str) -> Proc {
        let name = path.rsplit('\\').next().unwrap().to_string();
        let system = path.to_lowercase().starts_with(r"c:\windows");
        Proc { raw: crate::sys::procs::Raw { id, parent, born: id as i64, name: name.clone(), memory: id as u64 * 1048576, ..Default::default() }, facts: Arc::new(Facts { title: name.trim_end_matches(".exe").into(), path: path.into(), command: command.into(), system, ..Default::default() }), cpu, windows: if window.is_empty() { vec![] } else { vec![(1, window.into())] }, ..Default::default() }
    }
    fn some() -> Vec<Proc> { vec![
        made(10, 1, r"C:\A\Web.exe", 0.1, "A page", ""), made(11, 10, r"C:\A\Web.exe", 0.2, "", "Web.exe --type=renderer --lang=en"), made(12, 11, r"C:\Edge\msedgewebview2.exe", 0.05, "", "x --type=utility --utility-sub-type=network.mojom.NetworkService"),
        made(20, 1, r"C:\B\Tool.exe", 0.5, "", ""), made(30, 1, r"C:\Windows\System32\thing.exe", 0.0, "", ""),
    ] }
    #[test]
    fn apps_hold_their_helpers() {
        let l = some();
        let open = HashSet::from([r"c:\a\web.exe".to_string()]);
        let w = Wish { find: "", by: 1, down: true, open: &open, hold: None };
        let t = processes(&l, 1 << 30, &w);
        let names: Vec<&str> = t.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Apps", "Web", "A page", "Page", "Network", "Background", "Tool", "Windows", "thing"]);
        assert_eq!((t[1].cells[0].text.as_str(), t[1].note.as_str(), t[1].fold), ("35 %", "3", Some(true)));
        // Nothing moves while the pointer is there, and it does afterwards
        let mut later = some();
        later.push(made(40, 1, r"C:\C\New.exe", 0.9, "Hello", ""));
        let closed = HashSet::new();
        let first = |hold| processes(&later, 1 << 30, &Wish { find: "", by: 1, down: true, open: &closed, hold })[1].name.clone();
        assert_eq!((first(Some(&t)), first(None)), ("Web".into(), "New".into()));
        // Searched by window, number and program
        for (q, n) in [("a page", 1), ("20", 1), ("web", 1), ("nothing", 0)] { assert_eq!(processes(&l, 1, &Wish { find: q, by: 0, down: false, open: &closed, hold: None }).iter().filter(|x| matches!(x.key, Key::Group(_))).count(), n, "{q}"); }
        assert_eq!(details(&l, 1, &Wish { find: "", by: 4, down: true, open: &closed, hold: None })[0].name, "Tool.exe");
        for by in 0..9 { assert_eq!(details(&l, 1, &Wish { find: "", by, down: by % 2 == 0, open: &closed, hold: None }).len(), 5); }
    }
    #[test]
    fn numbers_as_people_read_them() {
        assert_eq!([0.0, 0.004, 0.0999, 0.5].map(percent), ["0 %", "0.4 %", "10 %", "50 %"]);
        assert_eq!([10.0, 5000.0, 3e6].map(speed), ["0 KB/s", "5 KB/s", "2.9 MB/s"]);
        assert_eq!([5u64 << 20, 300 << 20, 3 << 30].map(megabytes), ["5.0 MB", "300 MB", "3.00 GB"]);
        assert_eq!([5.0, 61.0, 7260.0].map(span), ["5 s", "1 min", "2 h 01 min"]);
    }
}
