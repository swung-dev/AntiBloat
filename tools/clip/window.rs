//! The window of hClip: what there is, and how it records.
use super::{NEWS, Now, RECORDS, SAVE, engine::Shape, key::Key, long, obs, sound, state};
use crate::{
    config::{self, Clip, cfg}, files::{list::{self, size_text}, ops},
    shell::{self, menu::{self, item}, sh},
    sys::{self, audio::{self, Device}},
    ui::{Glide, draw::*, kit::{self, DOT}, sign, theme, win::{self, DONE, View}},
};
use std::{cell::Cell, collections::HashMap, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::Com::*, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR},
};

const FOUND: u32 = win::APP + 143; // w: Box<Vec<Film>>
const LASTS: u32 = win::APP + 144; // w: Box<Vec<(PathBuf, u32)>>
const CHOSE: u32 = win::APP + 145; // w: Box<PathBuf>
const KNOWS: u32 = win::APP + 148; // w: Box<Known>
const CARD: u32 = win::APP + 149; // w: 1 if the card can pack
const TOAST: usize = 2;
/// Levels and the length of a recording
const BEAT: usize = 3;
const TOP: f32 = 44.0;
const BAND: f32 = 66.0;
const PAD: f32 = 18.0;
const GAP: f32 = 14.0;
/// Below a picture
const FOOT: f32 = 46.0;
const HEAD: f32 = 34.0;

thread_local!(static WAITS: Cell<bool> = const { Cell::new(false) });
/// Somebody is choosing a key, so none of them may do anything
pub fn waits() -> bool { WAITS.get() }

#[derive(Clone, PartialEq, Debug)]
struct Film { path: PathBuf, name: String, size: u64, at: u64, day: String, time: String, /** Hyper or the PC stopped while it was written, so nobody can play it */ torn: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Page(bool), Replay, Save, Record, Tile(usize), Edit(usize), Copy(usize), Show(usize), Bin(usize), Bar, Always(bool), /** The same as `Always(false)`, on a button of its own */ Games, Long(u32), Quality(u32), Tall(u32), Fps(u32), Sound, Speaker, Mic(u32), MicId, Key(usize), Folder, Change, Obs, Starts, Other }
/// What takes a moment to find out: how OBS is set up, and the devices for sound
struct Known { obs: Option<obs::Obs>, outs: Vec<Device>, ins: Vec<Device> }
struct Window {
    me: HWND, hub: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, set: bool, scroll: Glide, tall: f32, drag: Option<f32>, toast: Option<String>,
    films: Vec<Film>, /** Seconds of each film */ lasts: HashMap<PathBuf, u32>, ready: bool, sel: Option<usize>, /** Where Tab has gone */ focus: Option<Hit>, outs: Vec<Device>, ins: Vec<Device>, obs: Option<obs::Obs>, /** Which key is being chosen */ picks: Option<usize>, loud: [f32; 2], now: Now, /** It starts with Windows */ starts: bool, screen: (u32, u32), card: bool, /** Whether that was looked for */ asked: bool,
}

fn keep(f: impl FnOnce(&mut Clip)) { config::change(|c| f(&mut c.clip)); }
pub fn open(hub: HWND, set: bool) {
    if let Ok(h) = unsafe { FindWindowW(windows::core::w!("Hyper.Clip"), None) } { unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } } if set { with(h, |v| v.act(Hit::Page(true))); } return win::call_over(h); }
    config::reload();
    let Ok(h) = made(hub, set, 0.0).inspect_err(|e| crate::log(&format!("clip: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().clip.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
}
/// `scale`: only for tests, 0 uses the screen's
fn made(hub: HWND, set: bool, scale: f32) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(cfg().clip.size, (940.0, 640.0), (480.0, 360.0), scale);
    let v = Window { me: HWND::default(), hub, scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, set, scroll: Glide::at(0.0), tall: 0.0, drag: None, toast: None, films: vec![], lasts: HashMap::new(), ready: false, sel: None, focus: None, outs: vec![], ins: vec![], obs: None, picks: None, loud: [0.0; 2], now: state(), starts: super::starts(), screen: ((s.all.right - s.all.left) as u32, (s.all.bottom - s.all.top) as u32), card: true, asked: false };
    let (h, v) = win::open(v, win::Style { class: "Hyper.Clip", title: "hClip", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h); // the small pictures come to this window
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    let mut v = v.borrow_mut();
    v.resize();
    v.read();
    v.beat();
    if set { v.ask_card(); }
    if !crate::DRY { let me = h.0 as isize; std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let k = Known { obs: obs::read(&obs::home()), outs: audio::devices(false), ins: audio::devices(true) }; win::post(HWND(me as _), KNOWS, Box::into_raw(Box::new(k)) as usize, 0); unsafe { CoUninitialize(); } }); }
    Ok(h)
}
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }

/// Something of ours that was never finished: our kind of name, and nobody writes it any more
fn torn(p: &std::path::Path) -> bool {
    let ours = |s: &str| { let s = s.rsplit_once(" (").filter(|x| x.1.ends_with(')')).map_or(s, |x| x.0).as_bytes(); s.len() > 20 && s[s.len() - 19..].iter().zip(b"0000-00-00 00.00.00").all(|(c, w)| if *w == b'0' { c.is_ascii_digit() } else { c == w }) };
    p.extension().is_some_and(|e| e == "part") && p.file_stem().is_some_and(|s| ours(&s.to_string_lossy())) && std::fs::File::options().write(true).open(p).is_ok()
}
/// Films in the folder, newest first
fn films(d: &std::path::Path) -> Vec<Film> {
    use std::os::windows::fs::MetadataExt;
    let mut l: Vec<Film> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
        let (path, m) = (e.path(), e.metadata().ok()?);
        let torn = m.is_file() && torn(&path);
        if !m.is_file() || !torn && crate::viewer::kind(&path) != Some(crate::viewer::Kind::Video) { return None; }
        let at = m.last_write_time();
        let text = list::time_text(at);
        let (day, time) = text.rsplit_once(", ").map_or((text.clone(), String::new()), |(a, b)| (a.into(), b.into()));
        Some(Film { name: path.file_stem()?.to_string_lossy().into(), path, size: m.len(), at, day, time, torn })
    }).collect();
    l.sort_by(|a, b| b.at.cmp(&a.at).then(a.name.cmp(&b.name)));
    l
}
/// Seconds of a film in an MP4 or MOV: written in the box `mvhd`, the first one in `moov`. Asking Windows for it loads its whole video part and reads a thousand times as much.
fn lasts(p: &std::path::Path) -> Option<u32> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p).ok()?;
    let (mut at, end) = (0u64, f.metadata().ok()?.len());
    let big = |b: &[u8]| b.iter().fold(0u64, |a, v| a << 8 | *v as u64);
    // Boxes stand one after the other. A few are enough, or the file is something else.
    for _ in 0..64 {
        let mut b = [0u8; 16];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut b).ok()?;
        let long = match big(&b[..4]) { 0 => end.checked_sub(at)?, 1 => big(&b[8..]), n => n };
        if &b[4..8] == b"moov" {
            let mut m = [0u8; 40];
            f.seek(SeekFrom::Start(at + 8)).ok()?;
            f.read_exact(&mut m).ok()?;
            if &m[4..8] != b"mvhd" { return None; }
            // The second form has numbers of 64 bits
            let (scale, n) = if m[8] == 1 { (big(&m[28..32]), big(&m[32..40])) } else { (big(&m[20..24]), big(&m[24..28])) };
            return u32::try_from((n + scale / 2).checked_div(scale)?).ok();
        }
        at = at.checked_add(long.max(8)).filter(|a| *a < end)?;
    }
    None
}
fn clock(n: u32) -> String { if n >= 3600 { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } else { format!("{}:{:02}", n / 60, n % 60) } }

type Kit<'a> = kit::Kit<'a, Hit>;
/// A line of the settings
struct Row { name: &'static str, about: String, warns: bool, with: With, /** Level of a sound track below it */ level: Option<usize> }
enum With { Picks(Vec<(String, bool, Hit)>), /** Buttons from the right, and one that is a choice */ Buttons(Vec<(String, bool, Hit)>) }
enum Part { Head(&'static str), Row(Row) }

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    /// The settings of OBS are taken over once, when somebody opens this for the first time
    fn first(&mut self) {
        if cfg().clip.asked { return; }
        let Some(o) = self.obs.clone() else { return keep(|c| c.asked = true) };
        let (a, b) = (self.outs.clone(), self.ins.clone());
        // Nobody is heard without having said so here
        keep(|c| { obs::take(c, &o, &a, &b); (c.mic, c.asked) = (0, true); });
        self.say(format!("Set up as in OBS: {}", obs::says(&obs::Obs { mic: None, ..o })));
        self.tell();
    }
    /// Only the settings show it, and to find out takes 40 MB for a moment
    fn ask_card(&mut self) {
        if crate::DRY || std::mem::replace(&mut self.asked, true) { return; }
        let (me, m) = (self.me.0 as isize, unsafe { MonitorFromWindow(self.me, MONITOR_DEFAULTTOPRIMARY) }.0 as isize);
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } win::post(HWND(me as _), CARD, super::has_card(HMONITOR(m as _)) as usize, 0); unsafe { CoUninitialize(); } });
    }
    fn devices(&mut self) { self.starts = super::starts(); if !crate::DRY { (self.outs, self.ins) = (audio::devices(false), audio::devices(true)); } }
    fn read(&mut self) {
        let (me, d, known) = (self.me.0 as isize, super::folder(&cfg().clip), self.lasts.clone());
        std::thread::spawn(move || {
            let l = films(&d);
            let new: Vec<PathBuf> = l.iter().take(600).map(|f| f.path.clone()).filter(|p| !known.contains_key(p)).collect();
            win::post(HWND(me as _), FOUND, Box::into_raw(Box::new(l)) as usize, 0);
            for some in new.chunks(16) {
                if !unsafe { IsWindow(Some(HWND(me as _))) }.as_bool() { break; }
                let l: Vec<(PathBuf, u32)> = some.iter().filter_map(|p| Some((p.clone(), lasts(p)?))).collect();
                win::post(HWND(me as _), LASTS, Box::into_raw(Box::new(l)) as usize, 0);
            }
        });
    }
    /// The other parts read the settings again
    fn tell(&self) {
        win::post(self.hub, shell::RELOAD, 0, 0);
        if !crate::DRY { unsafe { win::post(win::hub(), RegisterWindowMessageW(&HSTRING::from("Hyper.Changed")), 0, 0); } }
    }
    fn set(&mut self, f: impl FnOnce(&mut Clip)) { keep(f); self.tell(); }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 4200); self.paint(); }
    /// Only while there is something to see
    fn beat(&self) { let shown = !unsafe { IsIconic(self.me) }.as_bool(); if shown && self.set && self.now.runs { win::timer(self.me, BEAT, 100); } else if shown && self.now.film.is_some() { win::timer(self.me, BEAT, 500); } else { win::stop(self.me, BEAT); } }
    fn page(&self) -> Rect { rect(0.0, TOP + BAND, self.w, (self.h - TOP - BAND).max(10.0)) }
    fn most(&self) -> f32 { (self.tall - self.page().h).max(0.0) }
    fn scroll_to(&mut self, y: f32, ms: f32) { self.scroll.go(y.clamp(0.0, self.most()), ms); win::animate(self.me); }
    /// Heads and pictures in their places, without the scrolling
    fn lay(&self) -> (Vec<(Rect, String)>, Vec<Rect>, f32) {
        let room = self.w - 2.0 * PAD;
        let n = (((room + GAP) / (214.0 + GAP)) as usize).max(1);
        let w = (room - (n - 1) as f32 * GAP) / n as f32;
        let h = (w * 9.0 / 16.0).round() + FOOT;
        let (mut heads, mut l, mut y, mut at) = (vec![], vec![], 0.0, 0);
        for (i, f) in self.films.iter().enumerate() {
            if i == 0 || self.films[i - 1].day != f.day { if at > 0 { y += h + 4.0; } heads.push((rect(PAD, y, room, HEAD), f.day.clone())); y += HEAD; at = 0; }
            if at == n { y += h + 4.0; at = 0; }
            l.push(rect(PAD + at as f32 * (w + GAP), y, w, h));
            at += 1;
        }
        (heads, l, if self.films.is_empty() { 0.0 } else { y + h + 12.0 })
    }

    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let (mut hots, mut tall) = (vec![], 0.0);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            k.view.set(Some(self.page()));
            c.clipped(self.page(), || tall = if self.set { self.paint_set(&k) } else { self.paint_films(&k) });
            k.view.set(None);
            self.paint_bar(&k, tall);
            self.paint_top(&k);
            self.paint_band(&k);
            if let Some(f) = self.focus { k.ring(f); }
            self.paint_toast(&k);
            hots = k.hots.take();
        });
        (self.hots, self.tall) = (hots, tall);
        if self.scroll.to > self.most() { self.scroll.jump(self.most()); }
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_bar(&self, k: &Kit, tall: f32) {
        let r = self.page();
        if tall <= r.h { return; }
        let h = (r.h * r.h / tall).max(28.0);
        let y = r.y + (r.h - h) * (self.scroll.now() / (tall - r.h)).clamp(0.0, 1.0);
        let over = k.over(Hit::Bar) || self.drag.is_some();
        k.c.round(rect(self.w - if over { 9.0 } else { 7.0 }, y, if over { 6.0 } else { 3.0 }, h), 3.0, if over { k.t.ash } else { k.t.faint });
        k.hot(rect(self.w - 12.0, y, 12.0, h), Hit::Bar);
    }
    fn paint_top(&self, k: &Kit) {
        let (c, t, w) = (k.c, k.t, self.w);
        let ink = if self.active { t.strong } else { t.ash };
        if let Some(i) = shell::icon("own:clip", (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
        k.say("hClip", rect(42.0, 0.0, 80.0, TOP), medium(12.5), ink);
        let mut x = 124.0;
        for (name, set) in [("Clips", false), ("Settings", true)] {
            let r = rect(x, 8.0, width(name, medium(12.5)).ceil() + 24.0, 28.0);
            let h = Hit::Page(set);
            if self.set == set { c.round(r, k.round(8.0), t.raised); } else if k.over(h) { c.round(r, k.round(8.0), t.fold); }
            c.text(name, r, medium(12.5), if self.set == set { t.strong } else { t.ash }, Align::Center);
            k.hot(r, h);
            x = r.right() + 4.0;
        }
        k.frame(self.me, w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
    }
    /// What it does right now, in words. `true`: something is wrong.
    fn doing(&self) -> (String, bool) {
        let (c, n) = (&cfg().clip, &self.now);
        let what = if n.game.is_empty() { "The whole screen" } else { &n.game };
        let kept = if n.kept >= c.seconds { format!("the last {} are kept", long(c.seconds)) } else { format!("{} so far", long(n.kept.max(1))) };
        if !n.wrong.is_empty() { (format!("It cannot record: {}", n.wrong), true) } else if n.film.is_some() && !c.replay { (format!("{what} is being recorded"), false) } else if !c.replay { ("Off. Turn it on, and the last seconds of a game are always there".into(), false) } else if let Some(who) = n.beside.keeps { (format!("{who} keeps a replay too, see Settings"), true) } else if !n.runs { ("Waits for a game. Nothing is recorded now".into(), false) } else if n.still { (format!("{what} is not in front, so the picture stands still"), false) } else { (format!("{what} is recorded, {kept}"), false) }
    }
    fn paint_band(&self, k: &Kit) {
        let (t, c, y) = (k.t, cfg(), TOP);
        let cl = &c.clip;
        let keys = self.w > 700.0;
        let chip = |s: &str| if keys { s.to_string() } else { String::new() };
        let film = self.now.film.map(|f| f.elapsed().as_secs() as u32);
        let mut x = k.button(if film.is_some() { "\u{E71A}" } else { DOT }, &film.map_or("Record".into(), |n| format!("Stop {}", clock(n))), &chip(&cl.key_film), self.w - PAD, y + 15.0, film.is_some(), Hit::Record);
        if cl.replay { x = k.button("\u{E74E}", &if self.w > 560.0 { format!("Save {}", long(cl.seconds)) } else { "Save".into() }, &chip(&cl.key_save), x - 8.0, y + 15.0, false, Hit::Save); }
        k.switch(PAD, y + 20.0, cl.replay, Hit::Replay);
        let room = x - 12.0 - PAD - 54.0;
        k.say("Replay", rect(PAD + 54.0, y + 11.0, room, 20.0), medium(13.5), t.strong);
        if (self.now.runs && !self.now.still || film.is_some()) && self.now.wrong.is_empty() { k.c.glyph(DOT, rect(PAD + 58.0 + width("Replay", medium(13.5)), y + 11.0, 16.0, 20.0), 9.0, t.bad); }
        let (s, bad) = self.doing();
        k.say(&s, rect(PAD + 54.0, y + 32.0, room, 18.0), text(12.0), if bad { t.warn } else { t.ash });
    }
    fn paint_toast(&self, k: &Kit) {
        let Some(s) = &self.toast else { return };
        k.toast(s, self.w, self.h, Hit::Other);
    }
    fn paint_films(&self, k: &Kit) -> f32 {
        let (c, t, page) = (k.c, k.t, self.page());
        if self.films.is_empty() {
            if !self.ready { return 0.0; }
            let cl = &cfg().clip;
            let mid = page.y + page.h / 2.0 - 60.0;
            c.glyph("\u{E714}", rect(0.0, mid, self.w, 44.0), 34.0, t.faint);
            c.text("No clips yet", rect(PAD, mid + 52.0, self.w - 2.0 * PAD, 24.0), medium(15.0), t.strong, Align::Center);
            c.text(&format!("Press {} {}, and the last {} are here", cl.key_save, if cl.always { "at any time" } else { "in a game" }, long(cl.seconds)), rect(PAD, mid + 78.0, self.w - 2.0 * PAD, 20.0), text(12.5), t.ash, Align::Center);
            return 0.0;
        }
        let off = page.y - self.scroll.now();
        let (heads, l, tall) = self.lay();
        for (r, s) in &heads { let y = r.y + off; if y < page.bottom() && y + r.h > page.y { k.say(s, rect(r.x, y, r.w, r.h), medium(12.5), t.ash); } }
        for (n, r) in l.iter().enumerate() {
            let r = Rect { y: r.y + off, ..*r };
            if r.y > page.bottom() || r.bottom() < page.y { continue; }
            let f = &self.films[n];
            let pic = rect(r.x, r.y, r.w, r.h - FOOT);
            let over = matches!(self.hover, Some(Hit::Tile(i) | Hit::Edit(i) | Hit::Copy(i) | Hit::Show(i) | Hit::Bin(i)) if i == n);
            c.round(pic, k.round(9.0), t.card);
            let a = format!("view:{:x}:{}", f.at, f.path.display());
            // Windows makes them in this shape
            let px = (pic.w * self.scale).round() as i32;
            if let Some(i) = shell::icon(&a, px) {
                let z = (pic.w / i.w as f32).max(pic.h / i.h as f32);
                let (w, h) = (i.w as f32 * z, i.h as f32 * z);
                if (w - pic.w).abs() < 2.0 && (h - pic.h).abs() < 2.0 { c.image(&i, pic, k.round(9.0), 1.0); } else { c.clipped(pic, || c.image(&i, rect(pic.x + (pic.w - w) / 2.0, pic.y + (pic.h - h) / 2.0, w, h), 0.0, 1.0)); }
            } else if shell::bare(&a, px) { c.glyph("\u{E714}", pic, 24.0, t.faint); }
            if self.sel == Some(n) { c.edge(pic.inset(-2.0), k.round(10.0), t.accent, 2.0); }
            k.hot(r, Hit::Tile(n));
            if let Some(s) = self.lasts.get(&f.path).map(|n| clock(*n)) { let w = width(&s, medium(11.0)).ceil() + 12.0; let b = rect(pic.right() - w - 7.0, pic.bottom() - 25.0, w, 18.0); c.round(b, k.round(5.0), Color(0, 0.68)); c.text(&s, b, medium(11.0), Color(0xFFFFFF, 1.0), Align::Center); }
            if over {
                let mut x = pic.right() - 6.0;
                for (s, h) in [(sign::BIN, Hit::Bin(n)), (sign::FOLDER, Hit::Show(n)), ("\u{E8C8}", Hit::Copy(n)), ("\u{E70F}", Hit::Edit(n))] {
                    x -= 32.0;
                    let b = rect(x, pic.y + 6.0, 29.0, 29.0);
                    let on = k.over(h);
                    c.round(b, k.round(8.0), Color(0, if on { 0.88 } else { 0.62 }));
                    c.glyph(s, b, 13.0 * t.give(on), if on && matches!(h, Hit::Bin(_)) { Color(0xFF6B6E, 1.0) } else { Color(0xFFFFFF, 1.0) });
                    k.hot(b, h);
                }
            }
            k.say(&f.name, rect(r.x + 1.0, pic.bottom() + 5.0, r.w - 2.0, 18.0), medium(12.5), t.strong);
            let says = match self.hover { Some(Hit::Edit(i)) if i == n => "Edit: cut, blur, sound".into(), Some(Hit::Copy(i)) if i == n => "Copy, to paste it into a chat".into(), Some(Hit::Show(i)) if i == n => "Show in the folder".into(), Some(Hit::Bin(i)) if i == n => "Delete: it goes to the Recycle Bin".into(), _ if f.torn => "Not finished, cannot be played".into(), _ => [f.time.clone(), size_text(f.size)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<String>>().join(", ") };
            k.say(&says, rect(r.x + 1.0, pic.bottom() + 23.0, r.w - 2.0, 16.0), text(11.5), t.ash);
        }
        tall
    }

    fn shape(&self) -> Shape { super::shape(&cfg().clip, self.screen, self.card) }
    fn rows(&self) -> Vec<Part> {
        let (c, s) = (cfg().clip.clone(), self.shape());
        let picks = |l: &[(&str, bool, Hit)]| With::Picks(l.iter().map(|p| (p.0.to_string(), p.1, p.2)).collect());
        let row = |name, about: String, with| Part::Row(Row { name, about, warns: false, with, level: None });
        let mb = |seconds: f64| (s.bits() as f64 / 8.0 + 24_000.0) * seconds / 1e6;
        let (need, most) = (mb(c.seconds as f64) + if c.mic > 0 { 0.384 } else { 0.192 } * c.seconds as f64, super::most() as f64 / 1e6);
        let device = |l: &[Device], id: &str| if id.is_empty() { "Default device".to_string() } else { l.iter().find(|d| d.id == id).map_or("Not there now".into(), |d| audio::short(&d.name).0) };
        let key = |n: usize, k: &str| (if self.picks == Some(n) { "Press a key".to_string() } else if k.is_empty() { "None".into() } else { k.to_string() }, self.picks == Some(n), Hit::Key(n));
        let taken = |n: usize, s: &str| if self.now.taken[n] { ("Another program has this key already".to_string(), true) } else { (s.to_string(), false) };
        let (a, b) = (taken(0, "Writes the last seconds to the disk. Works in every game"), taken(1, "Starts a recording, and ends it"));
        let folder = super::folder(&c).display().to_string();
        let mut l = vec![
            Part::Head("Replay"),
            row("When", if c.always { "All day, whatever is on the screen" } else { "Only while a game is open. Otherwise nothing is recorded" }.into(), picks(&[("In games", !c.always, Hit::Always(false)), ("At any time", c.always, Hit::Always(true))])),
            row("How long", if need > most { format!("{most:.0} MB of memory at most, so a fast game may leave less than that") } else { format!("About {need:.0} MB of memory while it runs") }, With::Picks([15, 30, 60, 120, 300].iter().map(|n| (long(*n), c.seconds == *n, Hit::Long(*n))).chain((![15, 30, 60, 120, 300].contains(&c.seconds)).then(|| (long(c.seconds), true, Hit::Long(c.seconds)))).collect())),
            Part::Head("Video"),
            row("Quality", format!("{}. A minute of a game takes about {:.0} MB", ["Looks like the screen", "Good, and smaller", "Small files"][c.quality.min(2) as usize], mb(60.0)), picks(&[("Best", c.quality == 0, Hit::Quality(0)), ("Good", c.quality == 1, Hit::Quality(1)), ("Small", c.quality >= 2, Hit::Quality(2))])),
            row("Size", format!("{} \u{D7} {}{}", s.w, s.h, if self.card { "" } else { ". This graphics card cannot encode video, so the processor does it, and it stays small" }), picks(&[("As the screen", c.tall == 0, Hit::Tall(0)), ("1080p", c.tall == 1080, Hit::Tall(1080)), ("720p", c.tall == 720, Hit::Tall(720))])),
            row("Frames per second", "60 is usual for games. 30 is enough on a slow PC, 120 is twice the work and space".into(), picks(&[("30", c.fps == 30, Hit::Fps(30)), ("60", c.fps == 60, Hit::Fps(60)), ("120", c.fps == 120, Hit::Fps(120))])),
            Part::Head("Sound"),
            Part::Row(Row { name: "What the PC plays", about: "The game, calls and music, as you hear them".into(), warns: false, with: With::Buttons(if c.sound { vec![("On".into(), true, Hit::Sound), (device(&self.outs, &c.speaker), false, Hit::Speaker)] } else { vec![("Off".into(), false, Hit::Sound)] }), level: c.sound.then_some(0) }),
            Part::Row(Row { name: "Microphone", about: ["Not in the clip", "In the same track as the game", "On a second track, so that it can be taken out later"][c.mic.min(2) as usize].into(), warns: false, with: picks(&[("Off", c.mic == 0, Hit::Mic(0)), ("Mixed in", c.mic == 1, Hit::Mic(1)), ("Own track", c.mic >= 2, Hit::Mic(2))]), level: (c.mic > 0).then_some(1) }),
        ];
        // Behind "When", which is the first
        if c.always { l.insert(2, Part::Row(Row { name: "This records the whole screen, not only games", about: "Also what you read and write. The graphics card works whenever something moves, and the memory stays taken. The red dot near the clock ends it".into(), warns: true, with: With::Buttons(vec![("Only in games".into(), true, Hit::Games)]), level: None })); }
        if c.replay && (c.always || win::hub().is_invalid()) { let n = l.iter().position(|p| matches!(p, Part::Head("Video"))).unwrap_or(0); l.insert(n, row("Start with Windows", if self.starts { "hClip is there after you sign in, with a dot near the clock while it records" } else { "Off: after a restart there is no replay until you open hClip" }.into(), With::Buttons(vec![(if self.starts { "On" } else { "Off" }.into(), self.starts, Hit::Starts)]))); }
        if c.replay && !self.now.beside.says().is_empty() { l.insert(1, Part::Row(Row { name: "Not alone", about: self.now.beside.says(), warns: self.now.beside.keeps.is_some(), with: With::Buttons(vec![]), level: None })); }
        if c.mic > 0 { l.push(row("Which microphone", String::new(), With::Buttons(vec![(device(&self.ins, &c.mic_id), false, Hit::MicId)]))); }
        l.extend([
            Part::Head("Keys"),
            Part::Row(Row { name: "Save the last seconds", about: a.0, warns: a.1, with: With::Buttons(vec![key(0, &c.key_save)]), level: None }),
            Part::Row(Row { name: "Record", about: b.0, warns: b.1, with: With::Buttons(vec![key(1, &c.key_film)]), level: None }),
            Part::Head("Folder"),
            row("Clips are saved here", folder, With::Buttons(vec![("Change".into(), false, Hit::Change), ("Open".into(), false, Hit::Folder)])),
        ]);
        if let Some(o) = &self.obs { l.extend([Part::Head("OBS"), row("Use the settings of OBS", obs::says(o), With::Buttons(vec![("Use them".into(), false, Hit::Obs)]))]); }
        l
    }
    fn paint_set(&self, k: &Kit) -> f32 {
        let (c, t, page) = (k.c, k.t, self.page());
        let wide = (self.w - 2.0 * PAD).min(860.0);
        let left = (self.w - wide) / 2.0;
        let (from, mut y) = (page.y - self.scroll.now(), page.y - self.scroll.now());
        for p in self.rows() {
            let r = match p { Part::Head(s) => { k.say(s, rect(left, y + 6.0, wide, 26.0), medium(12.5), t.ash); y += 36.0; continue; } Part::Row(r) => r };
            let need = match &r.with { With::Picks(l) => Kit::picks_wide(l), With::Buttons(l) => (l.iter().map(|b| Kit::wide("", &short(&b.0), "") + 8.0).sum::<f32>() - 8.0).max(0.0) };
            // On a narrow window the choice goes below the text
            let low = need > wide * 0.56;
            let room = if low { wide - 28.0 } else { wide - need - 42.0 };
            // What it costs has to be read to its end
            let more = if width(&r.about, text(12.0)) > room && r.about.contains(' ') && !r.about.contains('\\') { 16.0 } else { 0.0 };
            let h = if low { 98.0 } else { 58.0 } + more;
            let card = rect(left, y, wide, h);
            if card.bottom() > page.y && card.y < page.bottom() {
                c.round(card, k.round(11.0), t.card);
                let (cy, right) = if low { (y + 54.0 + more, left + wide - 14.0) } else { (y + (h - 32.0) / 2.0, left + wide - 14.0) };
                let ty = if r.about.is_empty() { y + 19.0 } else { y + 11.0 };
                k.say(r.name, rect(left + 14.0, ty, room, 19.0), medium(13.0), t.strong);
                let ink = if r.warns { t.warn } else { t.ash };
                if more > 0.0 { c.lines(&r.about, rect(left + 14.0, y + 30.0, room, 34.0), text(12.0), ink); } else { k.say(&r.about, rect(left + 14.0, y + 30.0, room, 18.0), text(12.0), ink); }
                if let Some(n) = r.level && self.now.runs { let b = rect(left + 14.0, y + 50.0 + more, room.min(150.0), 3.0); c.round(b, 1.5, t.raised); let v = self.loud[n]; if v > 0.01 { c.round(rect(b.x, b.y, (b.w * v).max(3.0), 3.0), 1.5, if v > 0.92 { t.bad } else { t.good }); } }
                match r.with {
                    With::Picks(l) => { k.picks(right, cy, if low { room } else { need }, &l); }
                    With::Buttons(l) => { let mut x = right; for (s, main, h) in l { x = k.button("", &short(&s), "", x, cy, main, h) - 8.0; } }
                }
            }
            y += h + 6.0;
        }
        y + 14.0 - from
    }

    /// Menus open at the pointer, or under what the keyboard has chosen
    fn under(&self) -> POINT {
        let Some(r) = self.focus.and_then(|f| self.hots.iter().find(|h| h.1 == f)).map(|h| h.0) else { return win::pointer() };
        let mut p = POINT { x: ((r.x + r.w / 2.0) * self.scale) as i32, y: (r.bottom() * self.scale) as i32 };
        unsafe { let _ = ClientToScreen(self.me, &mut p); }
        p
    }
    fn path(&self, n: usize) -> Option<PathBuf> { self.films.get(n).map(|f| f.path.clone()) }
    fn torn(&self, n: usize) -> bool { self.films.get(n).is_some_and(|f| f.torn) }
    fn act(&mut self, h: Hit) {
        if !matches!(h, Hit::Key(_)) { self.pick(None); }
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Page(p) => { (self.set, self.sel, self.hover) = (p, None, None); if !matches!(self.focus, Some(Hit::Page(_))) { self.focus = None; } self.scroll.jump(0.0); if p { self.devices(); self.ask_card(); } self.beat(); }
            Hit::Replay => { self.set(|c| c.replay ^= true); if !cfg().clip.replay && self.starts { super::start(false); self.starts = super::starts(); } }
            Hit::Starts => { super::start(!self.starts); self.starts = super::starts(); }
            Hit::Save => win::post(self.hub, super::DO, SAVE, 0), Hit::Record => win::post(self.hub, super::DO, RECORDS, 0),
            Hit::Tile(n) | Hit::Edit(n) | Hit::Copy(n) if self.torn(n) => { self.sel = Some(n); return self.say("The PC stopped while this was written, so it cannot be played"); }
            Hit::Tile(n) => if let Some(p) = self.path(n) { self.sel = Some(n); sys::ourselves(&format!("--view \"{}\"", p.display())); },
            Hit::Edit(n) => if let Some(p) = self.path(n) { sys::ourselves(&format!("--view \"{}\" edit", p.display())); },
            Hit::Copy(n) => if let Some(p) = self.path(n) { let ok = ops::put(self.me, &[p], false); return self.say(if ok { "Copied. Paste it into a chat with Ctrl + V" } else { "Another program holds the clipboard" }); },
            Hit::Show(n) => if let Some(p) = self.path(n) && !crate::DRY { shell::show_in_folder(&p.display().to_string()); },
            Hit::Bin(n) => return self.bin(n),
            Hit::Games => { self.focus = None; self.set(|c| c.always = false); }
            Hit::Always(v) => self.set(|c| c.always = v), Hit::Long(n) => self.set(|c| c.seconds = n), Hit::Quality(n) => self.set(|c| c.quality = n), Hit::Tall(n) => self.set(|c| c.tall = n), Hit::Fps(n) => self.set(|c| c.fps = n),
            Hit::Sound => self.set(|c| c.sound ^= true), Hit::Mic(n) => self.set(|c| c.mic = n),
            Hit::Speaker => return self.choose(false), Hit::MicId => return self.choose(true),
            Hit::Key(n) => { let on = self.picks != Some(n); self.pick(on.then_some(n)); }
            Hit::Folder => { let d = super::folder(&cfg().clip); let _ = std::fs::create_dir_all(&d); if !crate::DRY { sys::ourselves(&format!("--files \"{}\"", d.display())); } }
            Hit::Change => self.change(),
            Hit::Obs => if let Some(o) = self.obs.clone() { self.devices(); let (a, b) = (self.outs.clone(), self.ins.clone()); self.set(|c| obs::take(c, &o, &a, &b)); self.read(); return self.say("Set up as in OBS"); },
            Hit::Bar | Hit::Other => {}
        }
        self.paint();
    }
    fn bin(&mut self, n: usize) {
        let Some(p) = self.path(n) else { return };
        if let Some(e) = ops::run(&ops::Job::Delete(vec![p], false), self.me).error { return self.say(e); }
        self.films.remove(n);
        self.sel = self.sel.filter(|_| !self.films.is_empty()).map(|s| s.min(self.films.len() - 1));
        self.hover = None;
        self.say("It is in the Recycle Bin now");
    }
    fn choose(&mut self, input: bool) {
        self.devices();
        let c = cfg();
        let (l, now) = if input { (&self.ins, c.clip.mic_id.clone()) } else { (&self.outs, c.clip.speaker.clone()) };
        let me = self.me.0 as isize;
        let one = |id: String, name: String| item(if id == now { sign::CHECK } else { "" }, name, move || with(HWND(me as _), |v| { v.set(|c| if input { c.mic_id = id } else { c.speaker = id }); v.paint(); }));
        let mut items = vec![one(String::new(), "Default device, also when it changes".into()), menu::line()];
        items.extend(l.iter().map(|d| one(d.id.clone(), d.name.clone())));
        menu::show(items, self.under(), false);
    }
    fn change(&self) {
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let pick = || -> windows::core::Result<PathBuf> {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
                d.Show(Some(HWND(me as _)))?;
                let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                Ok(s.into())
            };
            if let Ok(p) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new(p)) as usize, 0); }
            CoUninitialize();
        });
    }
    /// While a key is chosen, the ones that work everywhere are let go
    fn pick(&mut self, n: Option<usize>) { if n == self.picks { return; } self.picks = n; WAITS.set(n.is_some()); win::post(self.hub, shell::RELOAD, 0, 0); }
    fn chosen(&mut self, n: usize, vk: VIRTUAL_KEY) {
        match vk {
            VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN => return,
            VK_ESCAPE => { self.pick(None); return self.paint(); }
            VK_BACK => { self.pick(None); self.set(|c| if n == 0 { c.key_save.clear() } else { c.key_film.clear() }); return self.say("Without a key now"); }
            _ => {}
        }
        let k = Key::pressed(vk);
        let c = cfg();
        if k.text().is_empty() { return self.say("This key does not work here"); }
        if !k.may() { return self.say("You write with this key. Hold Ctrl or Alt as well"); }
        if Key::parse(if n == 0 { &c.clip.key_film } else { &c.clip.key_save }) == Some(k) { return self.say("The other one has this key already"); }
        self.pick(None);
        self.set(|c| if n == 0 { c.key_save = k.text() } else { c.key_film = k.text() });
        self.paint();
    }
    fn key(&mut self, vk: VIRTUAL_KEY) -> bool {
        if let Some(n) = self.picks { self.chosen(n, vk); return true; }
        let ctrl = win::held(VK_CONTROL);
        match vk {
            VK_TAB if ctrl => self.act(Hit::Page(!self.set)), VK_TAB => self.step(win::held(VK_SHIFT)),
            VK_RETURN | VK_SPACE if self.focus.is_some() => if let Some(h) = self.focus.filter(|f| self.hots.iter().any(|h| h.1 == *f)) { self.act(h); },
            VK_APPS => if let Some(n) = self.sel { self.menu(n); }, VK_F10 if win::held(VK_SHIFT) => if let Some(n) = self.sel { self.menu(n); },
            VK_W if ctrl => self.act(Hit::Close), VK_F5 => self.read(),
            VK_ESCAPE if self.set => self.act(Hit::Page(false)),
            VK_NEXT => { let h = self.page().h; self.scroll_to(self.scroll.to + h, 160.0); } VK_PRIOR => { let h = self.page().h; self.scroll_to(self.scroll.to - h, 160.0); }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !self.set && !self.films.is_empty() => self.go(vk),
            VK_UP | VK_DOWN => self.scroll_to(self.scroll.to + if vk == VK_DOWN { 60.0 } else { -60.0 }, 120.0),
            VK_RETURN => if let Some(n) = self.sel { self.act(Hit::Tile(n)); }, VK_E if ctrl => if let Some(n) = self.sel { self.act(Hit::Edit(n)); },
            VK_C if ctrl => if let Some(n) = self.sel { self.act(Hit::Copy(n)); }, VK_DELETE => if let Some(n) = self.sel { self.act(Hit::Bin(n)); },
            _ => return false,
        }
        true
    }
    /// The next thing that can be pressed. The page moves along if it goes on above or below. Films have the arrows, and what is done with one stands in its menu.
    fn step(&mut self, back: bool) {
        let l: Vec<(Rect, Hit)> = self.hots.iter().filter(|h| !matches!(h.1, Hit::Min | Hit::Max | Hit::Close | Hit::Bar | Hit::Other | Hit::Edit(_) | Hit::Copy(_) | Hit::Show(_) | Hit::Bin(_))).copied().collect();
        let Some(h) = kit::step(&l, self.focus, back) else { return };
        self.focus = Some(h);
        if let Hit::Tile(n) = h { self.sel = Some(n); }
        let (r, p) = (l.iter().find(|q| q.1 == h).map_or(rect(0.0, 0.0, 0.0, 0.0), |q| q.0), self.page());
        if r.y >= p.y { let by = if !back && r.bottom() > p.bottom() - 120.0 { r.y - p.y - 60.0 } else if back && r.y < p.y + 120.0 { r.bottom() - p.bottom() + 60.0 } else { 0.0 }; self.scroll.jump((self.scroll.to + by).clamp(0.0, self.most())); }
        self.paint();
    }
    fn go(&mut self, vk: VIRTUAL_KEY) {
        self.focus = None;
        let l = self.lay().1;
        let n = match self.sel {
            None => 0,
            Some(n) if vk == VK_LEFT => n.saturating_sub(1), Some(n) if vk == VK_RIGHT => (n + 1).min(l.len() - 1),
            // The nearest one in the next line
            Some(n) => { let r = l[n]; let down = vk == VK_DOWN; let y = l.iter().map(|o| o.y).filter(|y| if down { *y > r.y } else { *y < r.y }).fold(None, |a: Option<f32>, y| Some(a.map_or(y, |a| if down { a.min(y) } else { a.max(y) }))); y.and_then(|y| (0..l.len()).filter(|i| l[*i].y == y).min_by(|a, b| (l[*a].x - r.x).abs().total_cmp(&(l[*b].x - r.x).abs()))).unwrap_or(n) }
        };
        self.sel = Some(n);
        let (r, h) = (l[n], self.page().h);
        if r.y - HEAD < self.scroll.to { self.scroll_to(r.y - HEAD, 140.0); } else if r.bottom() > self.scroll.to + h { self.scroll_to(r.bottom() - h + 10.0, 140.0); }
        self.paint();
    }
    fn menu(&mut self, n: usize) {
        self.sel = Some(n);
        let me = self.me.0 as isize;
        let one = |s, name: &str, h: Hit| item(s, name, move || with(HWND(me as _), |v| v.act(h)));
        menu::show(vec![one(sign::PLAY, "Play", Hit::Tile(n)), one("\u{E70F}", "Edit", Hit::Edit(n)), one("\u{E8C8}", "Copy", Hit::Copy(n)), one(sign::FOLDER, "Show in the folder", Hit::Show(n)), menu::line(), menu::Item { bad: true, ..one(sign::BIN, "Delete", Hit::Bin(n)) }], self.under(), false);
        self.paint();
    }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
}
/// Names of devices and folders can be long
fn short(s: &str) -> String { if s.chars().count() > 30 { s.chars().take(28).collect::<String>().trim_end().to_string() + "\u{2026}" } else { s.into() } }

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => {
                let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max);
                if h != self.hover { self.hover = h; self.paint(); }
                kit::wait_outside(self.me);
                return None;
            }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { if w.0 as u32 == SIZE_MINIMIZED { shell::forget_all(); crate::trim(); } else { self.resize(); self.paint(); } self.beat(); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { let s = win::screen_of(self.me).work; (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((480.0 * self.scale) as i32).min(s.right - s.left), y: ((360.0 * self.scale) as i32).min(s.bottom - s.top) }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if self.active { if self.ready { self.read(); } } else { self.pick(None); } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            FOUND => {
                let l = *unsafe { Box::from_raw(w.0 as *mut Vec<Film>) };
                let (same, was) = (self.ready && l == self.films, self.sel.and_then(|n| self.path(n)));
                (self.films, self.ready) = (l, true);
                self.sel = was.and_then(|p| self.films.iter().position(|f| f.path == p));
                if !same { self.paint(); }
            }
            KNOWS => { let k = *unsafe { Box::from_raw(w.0 as *mut Known) }; (self.obs, self.outs, self.ins) = (k.obs, k.outs, k.ins); self.first(); self.paint(); }
            CARD => if self.card != (w.0 == 1) { self.card = w.0 == 1; self.paint(); },
            LASTS => { let l = *unsafe { Box::from_raw(w.0 as *mut Vec<(PathBuf, u32)>) }; self.lasts.extend(l); self.paint(); }
            CHOSE => { let p = *unsafe { Box::from_raw(w.0 as *mut PathBuf) }; self.set(|c| c.folder = p.display().to_string()); self.read(); self.paint(); }
            NEWS => {
                let was = std::mem::replace(&mut self.now, state());
                if w.0 == 1 { self.read(); }
                if (was.runs, was.film) != (self.now.runs, self.now.film) { self.beat(); }
                self.paint();
            }
            WM_TIMER => match w.0 {
                TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); }
                BEAT => { for (n, l) in self.loud.iter_mut().enumerate() { *l = sound::loud(n).sqrt().max(*l * 0.82); } self.paint(); }
                _ => return None,
            },
            WM_MOUSEMOVE => {
                if let Some(off) = self.drag { let r = self.page(); let h = (r.h * r.h / self.tall).max(28.0); let y = ((at.1 - off - r.y) / (r.h - h).max(1.0) * self.most()).clamp(0.0, self.most()); self.scroll.jump(y); self.paint(); return DONE; }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.focus = None;
                if self.hit(at) == Some(Hit::Bar) { let r = self.page(); let h = (r.h * r.h / self.tall).max(28.0); self.drag = Some(at.1 - r.y - (r.h - h) * self.scroll.now() / self.most().max(1.0)); unsafe { SetCapture(self.me); } } else if self.hit(at).is_none() { self.sel = None; self.pick(None); }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if self.drag.take().is_some() { self.paint(); return DONE; }
                if let Some(h) = self.hit(at) { self.act(h); }
            }
            WM_RBUTTONUP => if let Some(Hit::Tile(n) | Hit::Edit(n) | Hit::Copy(n) | Hit::Show(n) | Hit::Bin(n)) = self.hit(at) { self.menu(n); },
            WM_MOUSEWHEEL => { let y = self.scroll.to - win::wheel(w) * 90.0; self.scroll_to(y, 140.0); }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            WM_CLOSE => { self.pick(None); if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|c| c.size = Some(s)); } return None; }
            // The process stays while something is kept or recorded
            WM_DESTROY => { shell::forget_all(); sh(|s| s.hub = HWND::default()); win::post(self.hub, WM_TIMER, super::LOOK, 0); self.surface.free(); crate::trim(); }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { win::hand(!matches!(self.hit(win::spot(l, self.scale)), None | Some(Hit::Bar | Hit::Other))) }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn clip(c: Clip) { let mut n = (*cfg()).clone(); n.clip = c; config::wear(n); }
    /// Names, sizes and lengths of all kinds, on three days
    fn some(v: &mut Window, pictures: bool) {
        let names = ["VALORANT 2026-12-30 02.28.42", "VALORANT recording 2026-12-30 01.46.43", "Rocket League 2026-12-30 00.12.09", "Screen 2026-12-29 23.01.55", monkey::ODD[8], monkey::ODD[3], monkey::ODD[4], "a", "Cyberpunk 2077 2026-12-28 20.10.00"];
        v.films = names.iter().enumerate().map(|(n, s)| Film { path: format!(r"C:\clips\{n}.mp4").into(), name: s.to_string(), size: [294_000_000, 5_600_000_000, 88_000_000][n % 3], at: 9 - n as u64, day: ["Today", "Today", "Today", "Yesterday", "Yesterday", "Yesterday", "Yesterday", "Yesterday", "28 Dec 2026"][n].into(), time: format!("{:02}:{:02}", 23 - n, n * 7 % 60), torn: n == 5 }).collect();
        v.lasts = v.films.iter().enumerate().map(|(n, f)| (f.path.clone(), [30, 4215, 61][n % 3])).collect();
        v.ready = true;
        if pictures { v.paint(); let l = v.lay().1; let px = (l[0].w * v.scale).round() as i32; for (n, f) in v.films.iter().enumerate() { let p = crate::ui::wall::paint(["planet", "peaks", "dunes", "smoke"][n % 4], px as u32, px as u32 * 9 / 16, n as u32 * 7 + 3, crate::ui::wall::Inks { light: [0xFFB27A, 0x9CC2FF, 0xFFC98A, 0xFFA9C4][n % 4], white: false }); shell::icon_given(&format!("view:{:x}:{}", f.at, f.path.display()), px, p); } }
    }
    fn states() -> Vec<(&'static str, Clip, Now)> {
        let c = Clip::default();
        let now = Now { runs: true, game: "VALORANT".into(), kept: 30, ..Default::default() };
        vec![
            ("off", c.clone(), Now::default()),
            ("waits", Clip { replay: true, ..c.clone() }, Now::default()),
            ("runs", Clip { replay: true, mic: 1, key_film: "Ctrl + Alt + Shift + Page Down".into(), seconds: 75, folder: format!(r"D:\{}", "Videos\\".repeat(20)), ..c.clone() }, Now { film: std::time::Instant::now().checked_sub(std::time::Duration::from_secs(3725)), ..now.clone() }),
            ("wrong", Clip { replay: true, mic: 2, always: true, key_save: String::new(), ..c }, Now { wrong: monkey::ODD[9].into(), taken: [true; 2], ..now.clone() }),
            ("beside", Clip { replay: true, always: true, seconds: 300, ..Clip::default() }, Now { beside: super::super::beside::Beside { keeps: Some("Xbox Game Bar"), key: Some(("Xbox Game Bar", "Ctrl + Alt + Shift + F9".into())), packs: None }, game: String::new(), ..now }),
        ]
    }
    #[test]
    fn nothing_overlaps() {
        monkey::apart("clipwindow");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for (name, c, now) in states() {
                clip(c);
                let h = made(HWND::default(), false, 1.0).unwrap();
                monkey::pump(30);
                for (w, hh) in [(480, 360), (700, 520), (940, 640), (1900, 1000)] {
                    unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
                    for set in [false, true] {
                        with(h, |v| {
                            (v.set, v.now, v.loud, v.obs) = (set, now.clone(), [0.7, 0.95], Some(obs::Obs { save: Key::parse("F8"), seconds: Some(60), quality: Some(0), fps: Some(60), mic: Some(String::new()), folder: Some(r"D:\Videos\Recordings".into()), ..Default::default() }));
                            if name != "off" { some(v, false); } else { (v.films, v.ready) = (vec![], true); }
                            for (at, hover) in [(0.0, None), (0.0, Some(Hit::Copy(1))), (1e6, None)] {
                                v.hover = hover;
                                v.paint();
                                v.scroll.jump(f32::min(at, v.most()));
                                let l = monkey::smudges(|| v.paint());
                                wrong.extend(l.into_iter().map(|s| format!("{name} {w} {set} {at}: {s}")));
                                wrong.extend(monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Tile(_), Hit::Edit(_) | Hit::Copy(_) | Hit::Show(_) | Hit::Bin(_)))).into_iter().map(|s| format!("{name} {w} {set}: {s}")));
                                for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 { wrong.push(format!("{name} {w} {set}: {x:?} is outside")); } }
                            }
                        });
                    }
                }
                win::close(h);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    fn keys_are_chosen() {
        monkey::apart("clipkeys");
        monkey::furnish(true, "dark");
        clip(Clip::default());
        let h = made(HWND::default(), true, 1.0).unwrap();
        with(h, |v| {
            v.act(Hit::Key(0));
            assert!(waits() && v.picks == Some(0));
            v.chosen(0, VK_SHIFT);
            v.chosen(0, VK_K);
            assert!(waits() && cfg().clip.key_save == "F8" && v.toast.as_ref().is_some_and(|t| t.contains("Ctrl")), "a letter alone");
            v.chosen(0, VK_F6);
            assert!(!waits() && cfg().clip.key_save == "F6");
            v.act(Hit::Key(1));
            v.chosen(1, VK_F6);
            assert!(waits() && cfg().clip.key_film == "Alt + F9", "taken by the other one");
            v.chosen(1, VK_ESCAPE);
            assert!(!waits() && cfg().clip.key_film == "Alt + F9");
            v.act(Hit::Key(1));
            v.chosen(1, VK_BACK);
            assert_eq!(cfg().clip.key_film, "");
            v.act(Hit::Key(1));
            v.act(Hit::Page(false));
            assert!(!waits(), "something else was pressed");
        });
        win::close(h);
    }
    #[test]
    fn finds_films_and_deletes_them() {
        monkey::apart("clipfilms");
        monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-clipfilms-{}", std::process::id()));
        std::fs::create_dir_all(d.join("folder.mp4")).unwrap();
        for (n, f) in ["old.mp4", "new.MKV", "half.part", "no.txt", "Game 2026-12-30 02.28.42.part", "Game 2026-12-30 02.28.42 (2).part"].into_iter().enumerate() { std::fs::write(d.join(f), vec![0; 100 * (n + 1)]).unwrap(); std::fs::File::options().write(true).open(d.join(f)).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(500 - n as u64 * 100)).unwrap(); }
        assert_eq!(films(&d).iter().map(|f| (f.name.as_str(), f.size, f.torn)).collect::<Vec<_>>(), [("Game 2026-12-30 02.28.42 (2)", 600, true), ("Game 2026-12-30 02.28.42", 500, true), ("new", 200, false), ("old", 100, false)], "what was never finished can be seen and deleted, what belongs to others is left alone");
        // Still being written
        { let _writes = { use std::os::windows::fs::OpenOptionsExt; std::fs::File::options().write(true).share_mode(1).open(d.join("Game 2026-12-30 02.28.42.part")).unwrap() }; assert_eq!(films(&d).len(), 3); }
        for n in ["", " (2)"] { std::fs::remove_file(d.join(format!("Game 2026-12-30 02.28.42{n}.part"))).unwrap(); }
        assert!(films(&d.join("not there")).is_empty());
        clip(Clip { folder: d.display().to_string(), ..Clip::default() });
        let h = made(HWND::default(), false, 1.0).unwrap();
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < 5 { monkey::pump(20); let mut n = 0; with(h, |v| n = v.films.len()); if n == 2 { break; } }
        with(h, |v| {
            v.go(VK_DOWN); v.go(VK_RIGHT); v.go(VK_RIGHT);
            assert_eq!(v.sel, Some(1));
            v.go(VK_LEFT);
            v.act(Hit::Bin(0));
            assert!(v.films.len() == 1 && !d.join("new.MKV").exists() && d.join("old.mp4").exists() && v.sel == Some(0), "{:?}", v.toast);
            v.act(Hit::Bin(7));
        });
        assert_eq!((clock(9), clock(75), clock(4215)), ("0:09".into(), "1:15".into(), "1:10:15".into()));
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The length stands in the file: in ours, in one with large numbers, and in nothing that is no film
    #[test]
    fn reads_how_long_it_is() {
        let d = std::env::temp_dir().join(format!("hyper-cliplong-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        crate::viewer::save_tests::film(&d.join("a.mp4"), (320, 200), 3, 1);
        assert_eq!(lasts(&d.join("a.mp4")), Some(3));
        let put = |name: &str, parts: &[&[u8]]| { std::fs::write(d.join(name), parts.concat()).unwrap(); lasts(&d.join(name)) };
        // Longer than 4 GB: the size of the pictures has 64 bits, and here they end right behind it
        let (scale, n) = (1000u32.to_be_bytes(), 4_215_400u64.to_be_bytes());
        assert_eq!(put("b.mp4", &[&[0, 0, 0, 8], b"ftyp", &[0, 0, 0, 1], b"mdat", &20u64.to_be_bytes(), &[7; 4], &[0, 0, 0, 60], b"moov", &[0, 0, 0, 52], b"mvhd", &[1, 0, 0, 0], &[0; 16], &scale, &n, &[0; 8]]), Some(4215));
        assert_eq!([put("c.mp4", &[b"no film at all, only words that stand here"]), put("d.mp4", &[]), put("e.mp4", &[&[0, 0, 0, 0], b"mdat", &[0; 90]]), put("f.mp4", &[&[0xFF; 80]]), lasts(&d.join("none"))], [None; 5]);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Tab reaches every choice of the settings, also below the edge, and says plainly what "At any time" means
    #[test]
    fn works_without_a_mouse() {
        monkey::apart("cliptab");
        monkey::furnish(true, "dark");
        clip(Clip { replay: true, always: true, mic: 1, ..Clip::default() });
        let h = made(HWND::default(), true, 1.0).unwrap();
        monkey::pump(20);
        with(h, |v| {
            let mut seen = vec![];
            for _ in 0..80 { v.step(false); let f = v.focus.unwrap(); if seen.contains(&f) { break; } assert!(v.hots.iter().any(|h| h.1 == f), "{f:?} cannot be seen"); seen.push(f); }
            for want in [Hit::Replay, Hit::Save, Hit::Record, Hit::Page(false), Hit::Always(false), Hit::Games, Hit::Long(300), Hit::Fps(120), Hit::Sound, Hit::Mic(2), Hit::MicId, Hit::Key(1), Hit::Change, Hit::Folder, Hit::Starts] { assert!(seen.contains(&want), "{want:?} is not in {seen:?}"); }
            // And back, over the upper edge
            while v.focus != Some(Hit::Folder) { v.step(false); }
            for _ in 0..seen.len() { if v.focus == Some(Hit::Always(false)) { break; } v.step(true); assert!(v.focus.is_some_and(|f| v.hots.iter().any(|h| h.1 == f))); }
            assert_eq!(v.focus, Some(Hit::Always(false)));
            let about = |v: &Window| v.rows().into_iter().filter_map(|p| match p { Part::Row(r) if r.warns => Some(r.about), _ => None }).collect::<Vec<_>>();
            assert!(about(v).iter().any(|a| a.contains("what you read and write") && a.contains("red dot near the clock")));
            // The way back stands right there
            v.focus = Some(Hit::Games);
            assert!(v.key(VK_RETURN) && !cfg().clip.always && about(v).is_empty());
            // Off is off, and nothing says that something is recorded
            v.act(Hit::Replay);
            assert!(!cfg().clip.replay && v.doing().0.starts_with("Off."));
        });
        win::close(h);
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn window_holds() {
        monkey::apart("cliphold");
        for (seed, (theme, w, hh)) in [("dark", 940, 640), ("light", 480, 360), ("dark", 1900, 1000)].into_iter().enumerate() {
            monkey::furnish(true, theme);
            clip(states()[2].1.clone());
            let h = made(HWND::default(), seed == 1, 1.0).unwrap();
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            for round in 0..12 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } with(h, |v| { some(v, false); v.now = states()[2].2.clone(); }); monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 5, 60); }
            if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
            WAITS.set(false);
        }
    }
    /// Pictures for a look and for the readme
    #[test]
    #[ignore = "only draws"]
    fn look() {
        monkey::apart("cliplook");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            shell::icon_now("own:clip", 27);
            shell::icon_now("own:clip", 18);
            for (name, c, now) in states() {
                clip(if name == "runs" { Clip { key_film: "Alt + F9".into(), seconds: 30, folder: r"D:\Videos\Clips".into(), replay: true, mic: 1, ..Clip::default() } } else { c });
                let h = made(HWND::default(), false, 1.0).unwrap();
                monkey::pump(60);
                for set in [false, true] { with(h, |v| {
                    (v.set, v.now, v.loud, v.hover) = (set, now.clone(), [0.6, 0.3], (!set).then_some(Hit::Copy(1)));
                    if name != "off" { some(v, true); v.films.retain(|f| f.name.contains("202")); } else { (v.films, v.ready) = (vec![], true); }
                    v.paint();
                    v.surface.save(&format!("clip-{name}-{}-{theme}.bmp", if set { "set" } else { "films" }));
                }); }
                win::close(h);
            }
        }
        monkey::furnish(true, "dark");
        clip(Clip { replay: true, mic: 1, ..Clip::default() });
        let h = made(HWND::default(), false, 1.0).unwrap();
        monkey::pump(60);
        with(h, |v| {
            unsafe { let _ = SetWindowPos(v.me, None, 0, 0, 800, 560, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            v.resize();
            v.now = Now { runs: true, game: "Far Planet".into(), kept: 30, ..Default::default() };
            let l = [("Far Planet", "21.48.10", "planet", 0xFFB27A, 30, 171), ("Far Planet", "21.31.52", "saturn", 0xFFE2B8, 31, 182), ("Hill Climb", "19.02.33", "peaks", 0x9CC2FF, 30, 164), ("Dune Runner recording", "23.10.05", "dunes", 0xFFC98A, 1564, 7200), ("Dune Runner", "22.57.41", "hole", 0xFFFFFF, 30, 158), ("Night Shift", "20.15.27", "smoke", 0xFFA9C4, 32, 143)];
            v.films = l.iter().enumerate().map(|(n, x)| Film { path: format!(r"C:\clips\{n}.mp4").into(), name: format!("{} 2026-12-{} {}", x.0, if n < 3 { 28 } else { 27 }, x.1), size: x.5 << 20, at: 99 - n as u64, day: if n < 3 { "Today" } else { "Yesterday" }.into(), time: x.1[..5].replace('.', ":"), torn: false }).collect();
            v.lasts = v.films.iter().zip(l).map(|(f, x)| (f.path.clone(), x.4)).collect();
            v.ready = true;
            shell::icon_now("own:clip", 18);
            let px = (v.lay().1[0].w * v.scale).round() as i32;
            for (n, f) in v.films.iter().enumerate() { let p = crate::ui::wall::paint(l[n].2, px as u32, px as u32 * 9 / 16, n as u32 * 7 + 3, crate::ui::wall::Inks { light: l[n].3, white: false }); shell::icon_given(&format!("view:{:x}:{}", f.at, f.path.display()), px, p); }
            v.hover = Some(Hit::Tile(1));
            v.paint();
            v.surface.save("readme-hclip.bmp");
        });
        win::close(h);
    }
}
