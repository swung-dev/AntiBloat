//! Wallpaper page and sharing of looks.
use super::{Act, Settings, kit::Kit, templates::{mini, plain}};
use crate::{config::{self, cfg}, sys, ui::{draw::*, field, sign, themes, wall}};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use windows::Win32::Foundation::HWND;

pub type Offered = Vec<(&'static str, String)>;

/// Preview of a generated wallpaper. Drawn on a thread, `None` until it is ready.
pub(super) fn small(me: HWND, kind: usize, seed: u32, i: wall::Inks) -> Option<Rc<Image>> {
    type Key = (usize, u32, u32, bool);
    thread_local!(static KEPT: RefCell<BTreeMap<Key, Option<Rc<Image>>>> = const { RefCell::new(BTreeMap::new()) });
    static READY: std::sync::Mutex<Vec<(Key, crate::sys::media::Pixels)>> = std::sync::Mutex::new(vec![]);
    let key = (kind, seed, i.light, i.white);
    let paint = move || wall::paint(wall::KINDS[kind].id, 400, 225, seed, i);
    KEPT.with_borrow_mut(|k| {
        if let Ok(mut l) = READY.lock() { for (key, p) in l.drain(..) { k.insert(key, Some(Rc::new(Image::new(p.w, p.h, p.data)))); } }
        if k.len() > 80 { k.clear(); }
        k.entry(key).or_insert_with(|| {
            if crate::DRY { let p = paint(); return Some(Rc::new(Image::new(p.w, p.h, p.data))); }
            let me = me.0 as isize;
            std::thread::spawn(move || { let p = paint(); if let Ok(mut l) = READY.lock() { l.push((key, p)); } crate::ui::win::post(HWND(me as _), super::DRAWN, 0, 0); });
            None
        }).clone()
    })
}

/// Icon, name, text, and the page behind the button
const NEWS: &[(&str, &str, &str, &str)] = &[
    (sign::SHIELD, "A debloater you can follow", "Choose a level, see every change, untick what you want to keep, and start. Undo works for one change, for one run or for all of them", "home"),
    (sign::SCREEN, "When Windows draws slowly", "After days without a restart, windows can drag behind the pointer. Refresh the screen while your programs stay open, or let that happen by itself when nobody uses the PC", "screens"),
    ("\u{E950}", "Newer drivers", "For the graphics card and every other part of the PC: look whether there are any, and install them from here. NVIDIA's comes without its app", "drivers"),
    ("\u{EC7A}", "All tools on one page", "Files, Notepad, terminal, Task Manager and the others open from here, each on its own", "tools"),
    ("\u{E90E}", "The desktop is a choice", "One switch for bar, dock and Start. All the tools work without them", "desktop"),
    (sign::LOCK, "Privacy on one page", "What goes online and to whom, what is stored, and a button that deletes what was noted about your use", "trust"),
    (sign::KEYS, "Keyboard and small screens", "Tab, Enter and the arrow keys reach everything in this window, and it fits on a small screen at 200 %", ""),
];

impl Settings {
    pub(super) fn news(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        y = self.head(k, x, y, w, "What's new", concat!("In version ", env!("CARGO_PKG_VERSION"), "."));
        for (s, name, about, page) in NEWS {
            let room = w - if page.is_empty() { 76.0 } else { 160.0 };
            let ha = height(about, text(12.5), room);
            let r = rect(x, y, w, 46.0 + ha);
            k.card(r);
            c.glyph(s, rect(r.x + 8.0, r.y, 44.0, r.h), 18.0, t.strong);
            c.text(name, rect(r.x + 58.0, r.y + 10.0, room, 21.0), medium(14.0), t.strong, Align::Left);
            c.lines(about, rect(r.x + 58.0, r.y + 32.0, room, ha + 2.0), text(12.5), t.ash);
            if let Some(p) = super::PAGES.iter().map(|x| x.0).find(|x| x == page && !x.is_empty()) { k.button("Show", r.right() - 16.0, r.y + (r.h - 32.0) / 2.0, false, Act::Page(p)); }
            y += r.h + 6.0;
        }
        y + 30.0
    }

    pub(super) fn sharing(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        k.say("Share your look", x, y, w, bold(15.0), t.strong);
        k.say("One line of text with colours, shapes and sizes. No programs, no files, no names.", x, y + 23.0, w, text(12.5), t.ash);
        y += 52.0;
        if let Some(o) = &self.offered {
            let get = |key: &str| o.iter().find(|v| v.0 == key).map_or_else(|| cfg().get(key).to_string(), |v| v.1.clone());
            let look = themes::find(&get("colors"));
            let dark = match get("theme").as_str() { "light" => false, "dark" => true, _ => t.dark };
            let r = rect(x, y, w, 176.0);
            k.card(r);
            let s = rect(r.x + 14.0, r.y + 14.0, 263.0, 148.0);
            let kind = wall::KINDS.iter().position(|n| n.id == get("wall")).unwrap_or(0);
            if let Some(p) = small(self.me, kind, o.iter().find(|v| v.0 == "seed").and_then(|v| v.1.parse().ok()).unwrap_or(2), crate::ui::wall::inks(dark)) { c.image(&p, s, t.corner.min(10.0), 1.0); } else { c.round(s, t.corner.min(10.0), t.fold); }
            mini(c, s, &plain(|c| for (k, v) in o { c.set(k, v); }), dark);
            let tx = s.right() + 20.0;
            c.text(look.name, rect(tx, r.y + 18.0, w - 310.0, 24.0), bold(16.0), t.strong, Align::Left);
            c.lines(&format!("{} settings of the look, {}. You can go back to your own.", o.len(), if dark { "dark" } else { "light" }), rect(tx, r.y + 46.0, w - 310.0, 60.0), text(12.5), t.ash);
            let b = k.button("Use it", r.right() - 16.0, r.bottom() - 48.0, true, Act::TakeLook);
            k.button("Leave it", b - 8.0, r.bottom() - 48.0, false, Act::LeaveLook);
            y += 190.0;
        }
        let r = rect(x, y, w, 66.0);
        k.card(r);
        let mut right = r.right() - 16.0;
        for (label, a) in [("Make a picture", Act::Postcard), ("Use a look", Act::PasteLook), ("Copy this look", Act::CopyLook)] { right = k.button(label, right, y + 17.0, false, a) - 8.0; }
        if self.mine.is_some() { right = k.button("Back to yours", right, y + 17.0, true, Act::BackLook) - 8.0; }
        c.text(self.note.as_deref().unwrap_or("Copy it and paste it anywhere"), rect(x + 18.0, y, (right - x - 26.0).max(0.0), 66.0), text(12.5), if self.note.is_some() { t.strong } else { t.ash }, Align::Left);
        y + 90.0
    }

    pub(super) fn act_look(&mut self, a: Act) {
        self.note = None;
        match a {
            Act::CopyLook => { let ok = field::copy(self.me, &cfg().look_code()); self.note = Some(if ok { "Copied. Paste it anywhere".into() } else { "The clipboard is in use, try again".into() }); }
            Act::PasteLook => match field::pasted(self.me).ok_or("Copy a look first, it begins with AB1-".to_string()).and_then(|s| config::read_look(&s)) { Ok(l) => self.offered = Some(l), Err(e) => self.note = Some(e) },
            Act::TakeLook => if let Some(l) = self.offered.take() { self.mine = config::read_look(&cfg().look_code()).ok(); self.wear(&l); },
            Act::BackLook => if let Some(l) = self.mine.take() { self.wear(&l); },
            Act::LeaveLook => self.offered = None,
            Act::Postcard => {
                let me = self.me.0 as isize;
                self.note = Some("Painting".into());
                std::thread::spawn(move || {
                    let done = crate::shell::postcard::make((*cfg()).clone(), None, crate::shell::postcard::Show::Mine).map(|p| { let copied = crate::shell::postcard::to_clipboard(windows::Win32::Foundation::HWND(me as _), &p); (copied, keep(&p)) });
                    crate::ui::win::post(windows::Win32::Foundation::HWND(me as _), super::PAINTED, Box::into_raw(Box::new(match done { Some((_, Some(f))) => { sys::ourselves(&format!("--view \"{}\"", f.display())); "Copied, and saved in Downloads".to_string() } Some((true, None)) => "Copied. Paste it anywhere".into(), _ => "That did not work".into() })) as usize, 0);
                });
            }
            _ => {}
        }
    }
    fn wear(&mut self, l: &Offered) {
        config::change(|c| { for (k, v) in l { if *k == "seed" { c.wall_seed = v.parse().unwrap_or(0); } else { c.set(k, v); } } });
        self.announce();
        self.frame_colors();
    }
}
pub(super) fn pictures() -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); Some(std::path::PathBuf::from(s?).join("Hyper Desktop")) }
}
/// Unused file name in Downloads
fn keep(p: &crate::sys::media::Pixels) -> Option<std::path::PathBuf> {
    if crate::DRY { return None; }
    use windows::Win32::UI::Shell::*;
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let d = unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok()?; windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); std::path::PathBuf::from(s) };
    let to = crate::files::ops::free(&d.join("Hyper-Suite desktop.png"));
    crate::viewer::picture::save((p.w, p.h, &p.data), &to).ok()?;
    Some(to)
}
