//! Pages: leftovers, app permissions, last Windows update, and setup files for another PC.
use super::{Act, Settings, kit::Kit, more, pages::size, read::Told};
use crate::{config::{self, cfg}, debloat::{catalog::CATALOG, cleanup::{self, Item}, facts, gone::{self, Known, Left, What}, rights::{self, KINDS}}, files::list::{size_text, time_text}, sys, ui::{draw::*, sign, win}};
use windows::{Win32::{Foundation::HWND, System::Com::*, UI::Shell::{Common::COMDLG_FILTERSPEC, *}}, core::{HSTRING, w}};

pub struct Leaving { pub who: Known, pub left: Option<Vec<(Left, bool)>>, pub said: Option<String>, pub looks: bool }
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Setup { pub entries: Vec<String>, pub apps: Vec<String>, pub look: Option<String> }
/// w: Box<News>
pub enum News { Left(Vec<Left>), Taken(Vec<String>), Opened(Result<Setup, String>), Saved(Result<(), String>) }

impl Setup {
    fn mine(ticked: Vec<String>) -> Setup { let here = gone::all(); let has = |n: &str| { let n = n.to_lowercase(); here.iter().any(|k| { let t = k.title.to_lowercase(); t == n || t.starts_with(&format!("{n} ")) || t.ends_with(&format!(" {n}")) }) }; Setup { entries: ticked, apps: more::apps().iter().filter(|a| has(a.name)).map(|a| a.id.to_string()).collect(), look: Some(cfg().look_code()) } }
    fn text(&self) -> String { serde_json::to_string_pretty(&serde_json::json!({ "hyper": 1, "debloat": self.entries, "apps": self.apps, "look": self.look })).unwrap_or_default() }
    /// Ids and names that aren't in our own lists are dropped
    pub(super) fn read(t: &str) -> Result<Setup, String> {
        if t.len() > 200_000 { return Err("This file is too large for that".into()); }
        let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{FEFF}')).map_err(|_| "This is no setup of Hyper-Suite")?;
        if v["hyper"].as_u64() != Some(1) { return Err("This is no setup of Hyper-Suite".into()); }
        let l = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        let s = Setup { entries: l("debloat").into_iter().filter(|e| CATALOG.get(e).is_some_and(|e| !e.guarded())).collect(), apps: l("apps").into_iter().filter(|a| more::apps().iter().any(|x| x.is(a))).collect(), look: v["look"].as_str().filter(|s| config::read_look(s).is_ok()).map(String::from) };
        if s == Setup::default() { return Err("There is nothing in it that this version knows".into()); }
        Ok(s)
    }
}
/// File dialog on its own thread, so the window keeps drawing
fn file(me: isize, save: Option<String>) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let kinds = [COMDLG_FILTERSPEC { pszName: w!("Setup of Hyper-Suite"), pszSpec: w!("*.hyper") }];
        let pick = || -> windows::core::Result<std::path::PathBuf> {
            let d: IFileDialog = if save.is_some() { CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.into() } else { CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.into() };
            d.SetFileTypes(&kinds)?;
            d.SetDefaultExtension(w!("hyper"))?;
            if save.is_some() { d.SetFileName(&HSTRING::from("My setup.hyper"))?; }
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s.into())
        };
        let Ok(p) = pick() else { return };
        let n = match save { Some(t) => News::Saved(match crate::waiting::put(&p, |p| std::fs::write(p, &t)) { Ok(Some(_)) => Ok(()), Ok(None) => Err(format!("{}. Allow it under Hyper-Suite, Settings", crate::waiting::WAITS)), Err(e) => Err(e.to_string()) }), None => News::Opened(std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Setup::read(&t))) };
        win::post(HWND(me as _), super::CARE, Box::into_raw(Box::new(n)) as usize, 0);
    });
}

/// List of the user's own files to look through
pub struct Look { pub kind: usize, /** `None`: still looking */ pub list: Option<Vec<Item>>, pub ticked: std::collections::BTreeSet<usize> }

impl Settings {
    pub(super) fn look_through(&mut self, kind: usize) {
        self.look = Some(Look { kind, list: None, ticked: Default::default() });
        self.scroll.jump(0.0);
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let l = if kind == 0 { crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_Downloads).map(|d| cleanup::downloads(&d)) } else { std::env::var_os("USERPROFILE").map(|d| cleanup::large(std::path::Path::new(&d))) };
            win::post(HWND(me as _), super::LOOKED, Box::into_raw(Box::new(l.unwrap_or_default())) as usize, kind as isize);
        });
    }
    pub(super) fn act_look_through(&mut self, a: Act) {
        match a {
            // Files has a finder for duplicates
            Act::See(2) => if !crate::DRY { sys::ourselves(&format!("--files \"twice:{}\"", std::env::var("USERPROFILE").unwrap_or_default())); },
            Act::See(n) => { self.turn(1.0); self.note = None; self.look_through(n); }
            Act::SeeBack => { self.turn(-1.0); self.note = None; self.look = None; self.scroll.jump(0.0); }
            Act::SeeTick(n) => if let Some(l) = &mut self.look && !l.ticked.remove(&n) { l.ticked.insert(n); },
            Act::SeeOpen(n) => if let Some(i) = self.look.as_ref().and_then(|l| l.list.as_ref()?.get(n)) { sys::ourselves(&format!("--files \"{}\"", i.path.display())); },
            Act::SeeGo => if let Some(l) = &mut self.look && let Some(list) = l.list.take() {
                let files: Vec<std::path::PathBuf> = l.ticked.iter().filter_map(|n| list.get(*n)).map(|i| i.path.clone()).collect();
                let me = self.me.0 as isize;
                std::thread::spawn(move || {
                    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
                    let _ = crate::files::ops::run(&crate::files::ops::Job::Delete(files.clone(), false), HWND(me as _));
                    win::post(HWND(me as _), super::BINNED, 0, files.iter().any(|f| f.exists()) as isize);
                });
            },
            _ => {}
        }
    }
    pub(super) fn looking(&self, k: &Kit, l: &Look, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let (title, about) = if l.kind == 0 { ("Old installers and archives", "Programs you have installed, and archives you have unpacked, are no longer needed here. Only you know which.") } else { ("Large files", "Over 200 MB, largest first. Look twice: videos, games and virtual machines can be among them.") };
        k.button("Back", x + w, y + 2.0, false, Act::SeeBack);
        y = self.head(k, x, y, w, title, about);
        if let Some(n) = &self.note { k.say(n, x, y - 6.0, w, medium(13.0), t.text); y += 24.0; }
        let Some(list) = &l.list else { k.say("Looking", x, y, w, text(13.5), t.ash); return y + 40.0; };
        if list.is_empty() { k.say("Nothing here.", x, y, w, text(13.5), t.ash); return y + 40.0; }
        let sum: u64 = l.ticked.iter().filter_map(|n| list.get(*n)).map(|i| i.size).sum();
        let r = rect(x, y, w, 56.0);
        k.card(r);
        c.text(&if l.ticked.is_empty() { format!("{} files, {}", list.len(), size(list.iter().map(|i| i.size).sum())) } else { format!("{} ticked, {}", l.ticked.len(), size(sum)) }, rect(x + 18.0, y, w - 240.0, 56.0), medium(14.0), t.strong, Align::Left);
        if !l.ticked.is_empty() { k.button("Move to the Recycle Bin", x + w - 14.0, y + 12.0, true, Act::SeeGo); }
        y += 66.0;
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        for (n, i) in list.iter().enumerate() {
            if k.seen(y, 48.0) {
                let a = Act::SeeTick(n);
                c.round(rect(x, y, w, 48.0), t.corner.min(10.0), if k.over(&a) { t.fold } else { t.card });
                k.hot(rect(x, y, w - 50.0, 48.0), a.clone());
                k.tick(x + 16.0, y + 14.0, l.ticked.contains(&n), a);
                let folder = i.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let folder = folder.strip_prefix(&home).map_or(folder.clone(), |f| f.trim_start_matches('\\').to_string());
                c.text(&i.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), rect(x + 52.0, y + 5.0, w - 290.0, 20.0), medium(13.0), t.strong, Align::Left);
                c.text(&folder, rect(x + 52.0, y + 25.0, w - 290.0, 17.0), text(11.5), t.ash, Align::Left);
                c.text(&match i.days { 0 => "today".into(), 1 => "1 day old".into(), d if d < 60 => format!("{d} days old"), d if d < 730 => format!("{} months old", d / 30), d => format!("{} years old", d / 365) }, rect(x + w - 232.0, y, 90.0, 48.0), text(12.0), t.ash, Align::Right);
                c.text(&size(i.size), rect(x + w - 136.0, y, 78.0, 48.0), medium(13.0), t.text, Align::Right);
                k.small(sign::FOLDER, x + w - 42.0, y + 9.0, false, Act::SeeOpen(n));
            }
            y += 53.0;
        }
        y + 20.0
    }
    pub(super) fn leaving_card(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let Some(l) = &self.leaving else { return y };
        let (c, t) = (k.c, k.t);
        let n = l.left.as_ref().map_or(0, |v| v.len());
        let h = 74.0 + n as f32 * 46.0 + if n > 0 { 46.0 } else { 0.0 };
        k.card(rect(x, y, w, h));
        c.text(&l.who.title, rect(x + 18.0, y + 12.0, w - 280.0, 22.0), medium(14.5), t.strong, Align::Left);
        let text1 = l.said.clone().unwrap_or_else(|| match &l.left { None if l.looks => "Looking".into(), None => "When its own uninstaller is done, Hyper-Suite can look for what it has left behind".into(), Some(v) if v.is_empty() => "It has left nothing behind that belongs to it".into(), Some(v) => format!("{} places. Only what is sure is ticked", v.len()) });
        c.text(&text1, rect(x + 18.0, y + 36.0, w - 280.0, 18.0), text(12.0), t.ash, Align::Left);
        let r = k.button("Close", x + w - 16.0, y + 20.0, false, Act::Leave(1));
        if l.left.is_none() && !l.looks { k.button("Search", r - 8.0, y + 20.0, true, Act::Leave(0)); }
        let mut ry = y + 70.0;
        for (i, (v, on)) in l.left.iter().flatten().enumerate() {
            let told = matches!(v.what, What::Service(_));
            if !told { k.tick(x + 20.0, ry + 12.0, *on, Act::Leave(10 + i)); }
            c.text(&gone::title_of(&v.what), rect(x + 54.0, ry + 4.0, w - 170.0, 20.0), medium(12.5), t.strong, Align::Left);
            c.text(&format!("{}{}", v.why, if told { ". Remove it with the list of services of Windows" } else if v.sure { "" } else { ". Check it first" }), rect(x + 54.0, ry + 23.0, w - 170.0, 17.0), text(11.5), if v.sure { t.ash } else { t.warn }, Align::Left);
            if v.size > 0 { c.text(&size_text(v.size), rect(x + w - 118.0, ry, 100.0, 42.0), text(12.0), t.ash, Align::Right); }
            ry += 46.0;
        }
        if n > 0 { let m = l.left.iter().flatten().filter(|x| x.1).count(); if m > 0 { k.button(&format!("Remove {m}"), x + w - 16.0, ry + 4.0, true, Act::Leave(2)); } c.text("Files go to the Recycle Bin, keys are copied into a file first", rect(x + 18.0, ry + 4.0, w - 200.0, 32.0), text(12.0), t.ash, Align::Left); }
        y += h + 14.0;
        y
    }
    pub(super) fn act_leaving(&mut self, n: usize) {
        let me = self.me.0 as isize;
        let Some(l) = &mut self.leaving else { return };
        match n {
            0 => {
                if gone::there(&l.who) { l.said = Some("It is still installed. Finish its uninstaller first".into()); return; }
                (l.said, l.looks) = (None, true);
                let k = l.who.clone();
                if !crate::DRY { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let v = gone::look(&k); win::post(HWND(me as _), super::CARE, Box::into_raw(Box::new(News::Left(v))) as usize, 0); }); }
            }
            1 => self.leaving = None,
            2 => {
                let v: Vec<Left> = l.left.iter().flatten().filter(|x| x.1).map(|x| x.0.clone()).collect();
                let name = l.who.title.clone();
                l.looks = true;
                if !crate::DRY { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let bad = gone::take(&v, &name); win::post(HWND(me as _), super::CARE, Box::into_raw(Box::new(News::Taken(bad))) as usize, 0); }); }
            }
            n => if let Some(x) = l.left.as_mut().and_then(|v| v.get_mut(n - 10)) && !matches!(x.0.what, What::Service(_)) { x.1 ^= true; },
        }
    }
    pub(super) fn care_news(&mut self, n: News) {
        match n {
            News::Left(v) => if let Some(l) = &mut self.leaving { l.looks = false; l.left = Some(v.into_iter().map(|x| { let on = x.sure; (x, on) }).collect()); },
            News::Taken(bad) => if let Some(l) = &mut self.leaving { l.looks = false; l.said = Some(if bad.is_empty() { "It is gone. The files lie in the Recycle Bin".into() } else { bad.join(". ") }); if let Some(v) = &mut l.left { v.retain(|x| !x.1); } },
            News::Saved(r) => self.note = Some(match r { Ok(()) => "Saved. It holds the names of changes and programs, and your look. Nothing else".into(), Err(e) => e }),
            News::Opened(Ok(s)) => self.setup = Some(s),
            News::Opened(Err(e)) => self.note = Some(e),
        }
        self.paint();
    }

    pub(super) fn rights_page(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "App permissions", "Which apps can use your microphone, camera, location and more, and when they last did. These are the switches of Windows itself.");
        if let Some(n) = &self.note { k.say(n, x, y, w, text(12.5), t.warn); y += 26.0; }
        let when = |last: u64, now: bool| if now { "Right now".to_string() } else if last == 0 { "Never yet".into() } else { time_text(last) };
        for (i, r) in self.rights.iter().enumerate() {
            let (_, name, s) = KINDS[r.kind];
            let id = format!("right:{name}");
            let open = self.open.contains(&id);
            let may = r.apps.iter().filter(|a| a.may == Some(true)).count();
            k.card(rect(x, y, w, 56.0));
            if k.over(&Act::Unfold(id.clone())) { c.round(rect(x, y, w, 56.0), t.corner.min(12.0), t.fold); }
            c.glyph(s, rect(x + 12.0, y, 36.0, 56.0), 16.0, if r.on { t.strong } else { t.ash });
            c.text(name, rect(x + 58.0, y + 8.0, 300.0, 21.0), medium(13.5), t.strong, Align::Left);
            let last = r.apps.first().filter(|a| a.last > 0);
            c.text(&format!("{}{}", match may { 0 => "No app of the Store may".to_string(), 1 => "1 app may".into(), n => format!("{n} apps may") }, last.map_or(String::new(), |a| format!(". Last: {}, {}", a.name, when(a.last, a.now)))), rect(x + 58.0, y + 29.0, w - 170.0, 18.0), text(12.0), t.ash, Align::Left);
            k.hot(rect(x, y, w - 80.0, 56.0), Act::Unfold(id));
            k.switch(x + w - 58.0, y + 17.0, r.on, true, Act::May(i, 0));
            y += 60.0;
            if !open { continue; }
            let line = |y: f32, title: &str, about: &str, on: Option<bool>, a: Act| { if k.seen(y, 38.0) { c.text(title, rect(x + 58.0, y, w * 0.45, 38.0), text(13.0), if r.on { t.text } else { t.ash }, Align::Left); c.text(about, rect(x + w * 0.5, y, w * 0.5 - 78.0, 38.0), text(12.0), t.ash, Align::Right); if let Some(on) = on { k.switch(x + w - 58.0, y + 8.0, on, r.on, a); } } y + 38.0 };
            if let Some(p) = r.programs { y = line(y, "Programs that are not from the Store", "One switch for all of them", Some(p), Act::May(i, 1)); }
            for (n, a) in r.apps.iter().enumerate() { y = line(y, &a.name, &when(a.last, a.now), a.may, Act::May(i, 2 + n)); }
            y += 10.0;
        }
        if self.rights.is_empty() { k.say(if self.waits > 0 { "Looking" } else { "Windows says nothing about this on this PC." }, x, y, w, text(13.5), t.ash); y += 30.0; }
        y
    }
    pub(super) fn act_may(&mut self, i: usize, n: usize) {
        let Some(r) = self.rights.get(i) else { return };
        let (kind, app, on) = match n { 0 => (r.kind, None, !r.on), 1 => (r.kind, Some("NonPackaged".to_string()), !r.programs.unwrap_or(true)), n => { let Some(a) = r.apps.get(n - 2) else { return }; let Some(m) = a.may else { return }; (r.kind, Some(a.key.clone()), !m) } };
        self.ask(move || { let bad = rights::set(kind, app.as_deref(), on).err(); Told::Rights(rights::list(), bad) });
    }

    pub(super) fn story(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        let Some(u) = cf.updates_seen.last() else { return y };
        let back: Vec<&str> = u.returned.iter().filter_map(|id| CATALOG.get(id)).map(|e| e.title.as_str()).collect();
        let still = u.returned.iter().filter(|id| matches!(self.state(id), super::State::Part)).count();
        let new: Vec<&str> = CATALOG.entries.iter().filter(|e| e.build > u.before && e.build <= facts::build() && matches!(self.state(&e.id), super::State::Open)).map(|e| e.title.as_str()).collect();
        let names = |l: &[&str]| { let s = l.iter().take(4).copied().collect::<Vec<_>>().join(", "); if l.len() > 4 { format!("{s} and {} more", l.len() - 4) } else { s } };
        let mut lines = vec![if back.is_empty() { "It has brought back nothing that you had removed or turned off".to_string() } else { format!("Came back: {}", names(&back)) }];
        if !back.is_empty() { lines.push(if still == 0 { "All of it is removed or turned off again".into() } else { format!("{still} of them are still open") }); }
        if !new.is_empty() { lines.push(format!("New in this Windows, and could go: {}", names(&new))); }
        let h = 44.0 + lines.len() as f32 * 21.0 + 8.0;
        k.card(rect(x, y, w, h));
        c.text(&format!("The last update of Windows, {}", u.at), rect(x + 18.0, y + 12.0, w - 200.0, 22.0), medium(14.0), t.strong, Align::Left);
        c.text(&u.build, rect(x + 18.0, y + 12.0, w - 36.0 - if still > 0 { 110.0 } else { 0.0 }, 22.0), text(12.0), t.ash, Align::Right);
        if still > 0 { k.button("Do it again", x + w - 12.0, y + 8.0, true, Act::Again); }
        for (n, l) in lines.iter().enumerate() { c.text(l, rect(x + 18.0, y + 38.0 + n as f32 * 21.0, w - 36.0, 20.0), text(12.5), t.text, Align::Left); }
        y += h + 18.0;
        y
    }

    pub(super) fn along(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        if let Some(s) = &self.setup {
            let h = 150.0;
            k.card(rect(x, y, w, h));
            c.text("A setup from another PC", rect(x + 18.0, y + 13.0, w - 40.0, 22.0), medium(15.0), t.strong, Align::Left);
            let can = s.entries.iter().filter(|e| CATALOG.get(e).is_some_and(|e| self.may(e) && matches!(self.state(&e.id), super::State::Open | super::State::Part))).count();
            let l = [format!("{} changes to Windows, {can} of them are still to be done here", s.entries.len()), format!("{} programs through winget, {} of them are here already", s.apps.len(), s.apps.iter().filter(|a| self.have.contains(a.as_str())).count()), if s.look.is_some() { "A look. You can go back to your own".to_string() } else { "No look".into() }];
            for (n, s) in l.iter().enumerate() { c.glyph(sign::CHECK, rect(x + 16.0, y + 42.0 + n as f32 * 22.0, 20.0, 20.0), 10.0, t.good); c.text(s, rect(x + 42.0, y + 42.0 + n as f32 * 22.0, w - 60.0, 20.0), text(12.5), t.text, Align::Left); }
            let r = k.button("Do all of it", x + w - 16.0, y + h - 42.0, true, Act::Along(2));
            let r = k.button("Only tick it", r - 8.0, y + h - 42.0, false, Act::Along(3));
            k.button("No", r - 8.0, y + h - 42.0, false, Act::Along(4));
            c.text("You see the list of changes before anything starts", rect(x + 18.0, y + h - 42.0, 320.0, 32.0), text(12.0), t.ash, Align::Left);
            y += h + 10.0;
        }
        k.card(rect(x, y, w, 62.0));
        c.text("Take this setup along", rect(x + 18.0, y + 10.0, w - 320.0, 21.0), medium(13.5), t.strong, Align::Left);
        c.text(self.note.as_deref().unwrap_or("One file for a new PC: your changes to Windows, these programs, and your look"), rect(x + 18.0, y + 32.0, w - 330.0, 18.0), text(12.0), t.ash, Align::Left);
        let r = k.button("Open a setup", x + w - 16.0, y + 15.0, false, Act::Along(1));
        k.button("Save", r - 8.0, y + 15.0, false, Act::Along(0));
        y + 78.0
    }
    pub(super) fn act_along(&mut self, n: usize) {
        self.note = None;
        let me = self.me.0 as isize;
        match n {
            0 => { let t = Setup::mine(self.records.iter().filter(|r| CATALOG.get(&r.entry).is_none_or(|e| !e.guarded())).map(|r| r.entry.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect()).text(); if !crate::DRY { file(me, Some(t)); } }
            1 => if !crate::DRY { file(me, None); },
            2 | 3 => if let Some(s) = self.setup.take() {
                for id in &s.entries { if let Some(e) = CATALOG.get(id) && self.may(e) && matches!(self.state(&e.id), super::State::Open | super::State::Part) && self.pick.insert(&e.id) { for o in CATALOG.entries.iter().filter(|o| o.against(e)) { self.pick.remove(o.id.as_str()); } } }
                self.wish = more::apps().iter().enumerate().filter(|(_, a)| s.apps.iter().any(|x| a.is(x)) && !self.have.contains(a.id)).map(|x| x.0).collect();
                if n == 3 { return; }
                if let Some(l) = s.look.as_ref().and_then(|l| config::read_look(l).ok()) { self.offered = Some(l); self.act_look(Act::TakeLook); }
                // Install programs first, that takes the longest
                if !self.wish.is_empty() { self.act_more(Act::GetGo); }
                // A setup file only preselects. The user still has to go through the review page.
                if !self.to_make().is_empty() { self.page = "debloat"; self.act(Act::Review); }
            },
            _ => self.setup = None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_setup_travels() {
        let ids: Vec<String> = CATALOG.entries.iter().take(5).map(|e| e.id.clone()).collect();
        let s = Setup { entries: ids.clone(), apps: vec!["Mozilla.Firefox".into()], look: Some(cfg().look_code()) };
        assert_eq!(Setup::read(&s.text()).unwrap(), s);
        let evil = format!(r#"{{"hyper":1,"debloat":["{}","rm -rf","calc.exe"],"apps":["Evil.App","Git.Git","Git.Git & calc"],"look":"AB1-xx-000000","run":"calc.exe"}}"#, ids[0]);
        assert_eq!(Setup::read(&evil).unwrap(), Setup { entries: vec![ids[0].clone()], apps: vec!["Git.Git".into()], look: None });
        for bad in ["", "{}", "[]", r#"{"hyper":2}"#, r#"{"hyper":1,"apps":["Evil.App"]}"#, &"x".repeat(300_000)] { assert!(Setup::read(bad).is_err()); }
    }
}
