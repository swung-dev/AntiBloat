//! Batch rename with a live preview.
use super::{list::Item, paint::Kit, *};
use crate::notepad::find::{Finder, Query};
use std::collections::HashMap;

/// When pictures were taken
pub(super) type Dates = HashMap<PathBuf, Option<String>>;
pub(super) struct Many { pub list: Vec<Rc<Item>>, /** Pattern, search, replace */ pub fields: [Field; 3], pub pattern: bool, pub new: Vec<(String, Option<&'static str>)>, pub scroll: f32, /** `None`: nobody has asked for it */ taken: Option<Dates>, /** They are being read, which takes a while for many pictures */ waits: bool }
pub(super) const FIELDS: [&str; 3] = ["many0", "many1", "many2"];
/// Names that mean a device to Windows, with any ending
pub(super) fn reserved(name: &str) -> bool {
    let low = name.split('.').next().unwrap_or("").trim_end().to_lowercase();
    ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&&*low) || ["com", "lpt"].iter().any(|p| low.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| "123456789\u{B9}\u{B2}\u{B3}".contains(c))))
}

fn day(i: &Item) -> String {
    use windows::Win32::System::Time::*;
    let (mut u, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let f = FILETIME { dwLowDateTime: i.time as u32, dwHighDateTime: (i.time >> 32) as u32 };
    unsafe { if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut s).is_err() { return String::new(); } }
    format!("{:04}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay)
}
/// `n`: index from 0. `day`: date of the file.
fn name(i: &Item, n: usize, all: usize, form: &str, find: Option<&Finder>, with: &str, day: &dyn Fn() -> String) -> String {
    let (mut stem, ext) = match i.name.rsplit_once('.') { Some((a, b)) if !i.dir && !a.is_empty() => (a.to_string(), format!(".{b}")), _ => (i.name.clone(), String::new()) };
    if let Some(f) = find {
        let (mut out, mut last) = (String::new(), 0);
        f.each(&stem, |h| { out.push_str(&stem[last..h.0.start]); out.push_str(&f.fill(&stem, &h, with)); last = h.0.end; true });
        out.push_str(&stem[last..]);
        stem = out;
    }
    let form = if form.trim().is_empty() { "{name}" } else { form };
    let mut out = String::new();
    let mut rest = form;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}').map(|b| a + b) else { break };
        out.push_str(&rest[..a]);
        let word = &rest[a + 1..b];
        match word {
            "name" => out.push_str(&stem),
            "date" => out.push_str(&day()),
            "n" => out.push_str(&(n + 1).to_string()),
            // Pad to the pattern's width, or wider if the last number needs it
            w if !w.is_empty() && w.bytes().all(|b| b == b'n') => out.push_str(&format!("{:0>1$}", n + 1, w.len().max(all.to_string().len()))),
            _ => out.push_str(&rest[a..=b]),
        }
        rest = &rest[b + 1..];
    }
    out.push_str(rest);
    // Keep the original extension even if the pattern contains one
    out.trim().to_string() + &ext
}
/// Why Windows does not take a name
pub(super) fn refused(n: &str) -> Option<&'static str> {
    if n.is_empty() || n == "." { Some("has no name") }
    else if n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || n.chars().any(char::is_control) { Some("Windows does not take these signs") }
    else if n.ends_with(['.', ' ']) || reserved(n) { Some("Windows does not take this name") }
    else { None }
}
/// Error for each new name. `there`: lower case names in the folder.
fn check(old: &[String], new: Vec<String>, there: &HashSet<String>) -> Vec<(String, Option<&'static str>)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for n in &new { *seen.entry(n.to_lowercase()).or_default() += 1; }
    let old: HashSet<String> = old.iter().map(|o| o.to_lowercase()).collect();
    new.into_iter().map(|n| {
        let low = n.to_lowercase();
        let bad = refused(&n).or(if n.chars().count() > 240 { Some("too long") } else if seen[&low] > 1 { Some("twice") } else if there.contains(&low) && !old.contains(&low) { Some("is there already") } else { None });
        (n, bad)
    }).collect()
}
impl Many {
    pub fn new(list: Vec<Rc<Item>>) -> Many { let f = || Field::only(|c| (!c.is_control()).then_some(c), 200); let mut m = Many { list, fields: [f(), f(), f()], pattern: false, new: vec![], scroll: 0.0, taken: None, waits: false }; m.fields[0].put("{name}"); m.fields[0].all(); m.work(&HashSet::new()); m }
    pub fn work(&mut self, there: &HashSet<String>) {
        let q = Query { what: self.fields[1].to_string(), case: false, whole: false, pattern: self.pattern };
        let find = if q.what.is_empty() { None } else { Finder::new(&q).ok() };
        let (form, with, all) = (self.fields[0].to_string(), self.fields[2].to_string(), self.list.len());
        let new = self.list.iter().enumerate().map(|(n, i)| name(i, n, all, &form, find.as_ref(), &with, &|| self.taken.as_ref().and_then(|t| t.get(&i.path)?.clone()).unwrap_or_else(|| day(i)))).collect();
        self.new = check(&self.list.iter().map(|i| i.name.clone()).collect::<Vec<_>>(), new, there);
    }
    fn changed(&self) -> Vec<(PathBuf, String)> { self.list.iter().zip(&self.new).filter(|(i, n)| i.name != n.0).map(|(i, n)| (i.path.clone(), n.0.clone())).collect() }
    fn wrong(&self) -> usize { self.new.iter().filter(|n| n.1.is_some()).count() }
}
const LINE: f32 = 24.0;
impl Files {
    pub(super) fn many_begin(&mut self) {
        let l = self.chosen_items();
        if l.len() < 2 { return; }
        self.over = Some(over::Over::Many(Box::new(Many::new(l))));
        self.write_in(FIELDS[0]);
        self.paint();
    }
    fn names_there(&self) -> HashSet<String> { self.tab().all.iter().map(|i| i.name.to_lowercase()).collect() }
    pub(super) fn many_typed(&mut self) {
        let (there, me) = (self.names_there(), self.me.0 as isize);
        let Some(over::Over::Many(m)) = &mut self.over else { return };
        m.work(&there);
        if !m.fields[0].contains("{date}") || m.taken.is_some() || std::mem::replace(&mut m.waits, true) { return; }
        let l: Vec<PathBuf> = m.list.iter().filter(|i| !i.dir).map(|i| i.path.clone()).collect();
        std::thread::spawn(move || { unsafe { let _ = OleInitialize(None); } let d: Dates = l.into_iter().map(|p| { let t = list::taken(&p); (p, t) }).collect(); win::post(HWND(me as _), DATES, Box::into_raw(Box::new(d)) as usize, 0); });
    }
    pub(super) fn many_dates(&mut self, d: Dates) { if let Some(over::Over::Many(m)) = &mut self.over && m.waits && m.list.iter().all(|i| i.dir || d.contains_key(&i.path)) { (m.taken, m.waits) = (Some(d), false); self.many_typed(); self.paint(); } }
    pub(super) fn many_act(&mut self, n: usize) {
        let there = self.names_there();
        let Some(over::Over::Many(m)) = &mut self.over else { return };
        match n {
            1 => { m.pattern ^= true; m.work(&there); }
            2 => { let l = m.changed(); if m.wrong() == 0 && !m.waits && !l.is_empty() { self.over = None; self.write_in(""); self.job(Job::Many(l)); } }
            // Placeholders that can be inserted at the caret
            n @ 3..=5 => { let d = ["{n}", "{nn}", "{date}"][n - 3]; let s = format!("{}{d}", &*m.fields[0]); m.fields[0].put(&s); self.many_typed(); self.write_in(FIELDS[0]); }
            _ => {}
        }
        self.paint();
    }
    pub(super) fn paint_many(&self, k: &Kit, m: &Many, a: Rect) {
        let (c, t) = (k.c, k.t);
        let wrong = m.wrong();
        let many = m.changed().len();
        k.head(a, "\u{E8AC}", "Rename", &format!("{} chosen", m.list.len()));
        let mut y = a.y + 46.0;
        let fw = (a.w - 40.0) / 3.0;
        for (n, (title, empty)) in [("New name", "{name}"), ("Look for", "nothing"), ("Put instead", "nothing")].into_iter().enumerate() {
            let x = a.x + 14.0 + n as f32 * (fw + 6.0);
            k.say(title, rect(x, y, fw, 18.0), text(11.5), t.ash);
            let r = rect(x, y + 20.0, fw, 28.0);
            let on = self.typing == FIELDS[n];
            c.round(r, k.round(8.0), t.fold);
            if on { c.edge(r, k.round(8.0), t.ash, 1.0); }
            m.fields[n].draw(c, &t, rect(r.x + 9.0, r.y, r.w - 14.0, r.h), text(12.5), empty, on);
            k.hot(r, Hit::Over(20 + n));
        }
        y += 56.0;
        let mut x = a.x + 14.0;
        for (n, s) in [(3, "Number"), (4, "Number 01"), (5, "Date")] { x = k.chip(s, x, y, false, Hit::Over(n)) + 6.0; }
        k.chip("Patterns", x + 10.0, y, m.pattern, Hit::Over(1));
        y += 36.0;
        let foot = 48.0;
        let body = rect(a.x, y, a.w, a.bottom() - y - foot);
        c.fill(rect(a.x + 14.0, y - 4.0, a.w - 28.0, 1.0), t.line);
        c.clipped(body, || {
            let half = (a.w - 28.0) / 2.0;
            for (n, (i, (new, bad))) in m.list.iter().zip(&m.new).enumerate() {
                let ry = y + n as f32 * LINE - m.scroll;
                if ry + LINE < y || ry > body.bottom() { continue; }
                k.say(&i.name, rect(a.x + 14.0, ry, half - 30.0, LINE), text(12.5), t.ash);
                c.glyph(sign::RIGHT, rect(a.x + half - 14.0, ry, 24.0, LINE), 8.0, t.faint);
                let same = i.name == *new;
                let why = bad.map_or(0.0, |b| width(b, text(11.5)) + 14.0);
                k.say(new, rect(a.x + half + 16.0, ry, half - 8.0 - why, LINE), if same { text(12.5) } else { medium(12.5) }, if bad.is_some() { t.bad } else if same { t.ash } else { t.strong });
                if let Some(b) = bad { c.text(b, rect(a.right() - 14.0 - why, ry, why, LINE), text(11.5), t.bad, Align::Right); }
            }
        });
        let fy = a.bottom() - foot;
        c.fill(rect(a.x + 14.0, fy, a.w - 28.0, 1.0), t.line);
        k.say(&if m.waits { "Reading when the pictures were taken".into() } else if wrong > 0 { format!("{wrong} cannot be named like that") } else if many == 0 { "Nothing changes yet".into() } else { "Ctrl + Z takes all of it back".into() }, rect(a.x + 14.0, fy, a.w - 220.0, foot), text(12.0), if wrong > 0 { t.bad } else { t.ash });
        k.main(&format!("Rename {many}"), a.right() - 14.0, fy + 9.0, wrong == 0 && many > 0 && !m.waits, Hit::Over(2));
    }
    pub(super) fn many_scroll(&mut self, by: f32) { let h = self.h; if let Some(over::Over::Many(m)) = &mut self.over { m.scroll = (m.scroll - by * 72.0).clamp(0.0, (m.list.len() as f32 * LINE - (h - 270.0)).max(0.0)); } self.paint(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(n: &str) -> Item { Item { name: n.into(), path: Path::new(r"C:\x").join(n), dir: !n.contains('.'), size: 1, time: 0, hidden: false, from: String::new(), tint: 0 } }
    fn all(names: &[&str], form: &str, find: &str, with: &str, pattern: bool) -> Vec<String> {
        let f = Finder::new(&Query { what: find.into(), pattern, ..Default::default() }).unwrap();
        names.iter().enumerate().map(|(n, s)| name(&item(s), n, names.len(), form, (!find.is_empty()).then_some(&f), with, &|| "2026-12-27".into())).collect()
    }
    #[test]
    fn new_names() {
        assert_eq!(all(&["a.jpg", "b.JPG", "folder"], "Trip {n}", "", "", false), ["Trip 1.jpg", "Trip 2.JPG", "Trip 3"]);
        assert_eq!(all(&["a.jpg"; 12], "{nn} {date}", "", "", false)[..2], ["01 2026-12-27.jpg", "02 2026-12-27.jpg"]);
        assert_eq!(all(&["IMG_0042.png", "img_7.png"], "", "img_", "Photo ", false), ["Photo 0042.png", "Photo 7.png"]);
        assert_eq!(all(&["Song - Band.mp3"], "{name}", r"(.+) - (.+)", "$2 - $1", true), ["Band - Song.mp3"]);
        assert_eq!(all(&["a.txt", ".hidden"], "{what} {name", "", "", false), ["{what} {name.txt", "{what} {name"], "what nobody knows stays as it is");
    }
    #[test]
    fn what_cannot_be() {
        let there: HashSet<String> = ["a.txt", "b.txt", "c.txt", "taken.txt"].map(String::from).into();
        let old = ["a.txt", "b.txt", "c.txt"].map(String::from);
        let bad = |l: [&str; 3]| check(&old, l.map(String::from).to_vec(), &there).into_iter().map(|x| x.1).collect::<Vec<_>>();
        assert_eq!(bad(["b.txt", "c.txt", "a.txt"]), [None, None, None], "they may take each other's places");
        assert_eq!(bad(["x.txt", "X.TXT", "taken.txt"]), [Some("twice"), Some("twice"), Some("is there already")]);
        assert_eq!(bad(["a?b.txt", "nul.txt", "com1"]), [Some("Windows does not take these signs"), Some("Windows does not take this name"), Some("Windows does not take this name")]);
        assert_eq!(bad(["", "end.", "fine.txt"]), [Some("has no name"), Some("Windows does not take this name"), None]);
        assert!(["CON", "Aux.tar.gz", "lpt\u{B2}.x", "com9 .txt"].iter().all(|n| reserved(n)) && !["cone", "com", "com10", "com0", "null", "a.con"].iter().any(|n| reserved(n)));
    }
}
