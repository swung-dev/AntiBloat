//! BloatBoard: sounds on keys, for the others in a call and for oneself. Goes into any device that is a microphone on its other side, such as Voicemeeter or VB-CABLE.
mod engine;

use crate::{
    bloatclip::key::Key, config::{self, Board, Noise, cfg}, files::ops,
    shell::{self, menu::{self, Item, item, line}, sh},
    sys::audio::{self, Device, short},
    ui::{Glide, draw::*, field::{BLINK, Did, EDIT, Field}, kit::{self, Kit}, sign, theme, win::{self, DONE, View}},
};
use engine::{Engine, Sound};
use std::{collections::HashMap, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Com::*, Ole::OleInitialize}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{PCWSTR, w},
};

const READ: u32 = win::APP + 160; // w: Box<(id, Result<Sound, String>)>
const CHOSE: u32 = win::APP + 161; // w: Box<Vec<PathBuf>>
pub const SHOW: u32 = win::APP + 162;
pub const END: u32 = win::APP + 163;
const TOAST: usize = 2;
const BEAT: usize = 3;
const TOP: f32 = 44.0;
const PAD: f32 = 16.0;
const SIDE: f32 = 268.0;
const TALL: f32 = 82.0;
const GAP: f32 = 10.0;
/// Endings that are sounds, or have one
const ENDINGS: [&str; 14] = ["mp3", "wav", "flac", "m4a", "aac", "wma", "ogg", "opus", "mp4", "webm", "mkv", "mov", "aiff", "aif"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Pad(usize), More(usize), Add, Hush, HushKey, Bar, /** 0 others, 1 me, 2 microphone */ Device(usize), Mic, Program, /** 0 others, 1 me, 2 microphone, 3 program, 4 bass, 5 treble */ Slide(usize), Stays, Name, Other }
struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, scroll: Glide, tall: f32, toast: Option<String>, drag: Option<Hit>, pull: Option<(usize, (f32, f32), bool)>,
    engine: Engine, sounds: HashMap<PathBuf, Sound>, /** Being read, to be played then */ waits: Vec<u32>, outs: Vec<Device>, ins: Vec<Device>, /** A key is chosen for this one, `u32::MAX`: for silence */ picks: Option<u32>, names: Option<(u32, Field)>, plays: Vec<(usize, f32)>, keys: usize,
}
fn keep(f: impl FnOnce(&mut Board)) { config::change(|c| f(&mut c.board)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }
fn there() -> Option<HWND> { unsafe { FindWindowW(w!("AntiBloat.Board"), None) }.ok().filter(|h| !h.is_invalid()) }
/// Before a new version takes its place
pub fn renew() -> bool { let Some(h) = there() else { return false }; let seen = win::visible(h); win::post(h, END, 0, 0); for _ in 0..30 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } std::thread::sleep(std::time::Duration::from_millis(100)); } seen }

pub fn run() {
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("AntiBloat.BloatBoard") && let Some(h) = win::other("AntiBloat.Board") { win::post(h, SHOW, 0, 0); return win::call_over(h); }
    let Ok(h) = made(0.0).inspect_err(|e| crate::log(&format!("board: {e}"))) else { return };
    unsafe { DragAcceptFiles(h, true); let _ = ShowWindow(h, if cfg().board.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(cfg().board.size, (860.0, 560.0), (600.0, 420.0), scale);
    let v = Window { me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, scroll: Glide::at(0.0), tall: 0.0, toast: None, drag: None, pull: None, engine: Engine::new(), sounds: HashMap::new(), waits: vec![], outs: vec![], ins: vec![], picks: None, names: None, plays: vec![], keys: 0 };
    let (h, v) = win::open(v, win::Style { class: "AntiBloat.Board", title: "BloatBoard", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h);
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    let mut v = v.borrow_mut();
    v.resize();
    v.devices();
    v.first();
    v.apply();
    v.paint();
    Ok(h)
}
/// The input of a cable: what goes in there comes out as a microphone
fn cable(l: &[Device]) -> Option<&Device> { ["Voicemeeter Input", "CABLE Input", "Voicemeeter AUX Input", "VB-Audio", "Virtual"].iter().find_map(|n| l.iter().find(|d| !d.main && d.name.contains(n))) }

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn devices(&mut self) { if !crate::DRY { (self.outs, self.ins) = (audio::devices(false), audio::devices(true)); } }
    /// The first time it looks for a cable by itself
    fn first(&mut self) { if cfg().board.asked || crate::DRY { return; } let c = cable(&self.outs).map(|d| d.id.clone()); keep(|b| { b.asked = true; b.others = c; }); }
    /// The engine and the keys follow the settings
    fn apply(&mut self) {
        let b = cfg().board.clone();
        self.engine.device(0, b.others.clone());
        self.engine.device(1, b.hear.then(|| b.me.clone()));
        for (n, v) in b.loud.iter().enumerate() { self.engine.dials.set(n, *v as f32 / 100.0); }
        for (n, v) in b.tone.iter().enumerate() { self.engine.dials.tone(n, *v as f32); }
        self.claim();
    }
    fn taps(&mut self) { let b = cfg().board.clone(); let on = b.others.is_some() && !crate::DRY; self.engine.microphone((on && b.mic).then(|| b.mic_id.clone())); self.engine.program((on && !b.program.is_empty()).then(|| b.program.clone())); self.beat(); }
    fn claim(&mut self) {
        for n in 0..self.keys { Key::release(self.me, 100 + n as i32 * 4); }
        self.keys = 0;
        if self.picks.is_some() { return; }
        let b = cfg().board.clone();
        self.keys = b.sounds.len() + 1;
        let mut taken = vec![];
        for (n, (name, key)) in [("Silence".to_string(), b.hush.clone())].into_iter().chain(b.sounds.iter().map(|s| (s.name.clone(), s.key.clone()))).enumerate() { if let Some(k) = Key::parse(&key) && !k.claim(self.me, 100 + n as i32 * 4) { taken.push(format!("{} ({name})", k.text())); } }
        if !taken.is_empty() { self.say(format!("Another program has {}", taken.join(", "))); }
    }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 4000); self.paint(); }
    fn set(&mut self, f: impl FnOnce(&mut Board)) { keep(f); self.apply(); self.paint(); }
    /// Only while something moves and somebody can see it
    fn beat(&self) { let b = &cfg().board; if win::visible(self.me) && !unsafe { IsIconic(self.me) }.as_bool() && (!self.plays.is_empty() || !self.waits.is_empty() || b.others.is_some() && (b.mic || !b.program.is_empty())) { win::timer(self.me, BEAT, 50); } else { win::stop(self.me, BEAT); } }

    fn play(&mut self, id: u32) {
        let b = cfg();
        let Some(s) = b.board.sounds.iter().find(|s| s.id == id) else { return };
        if b.board.others.is_none() && !b.board.hear { return self.say("Nobody would hear it. Choose a device at the right"); }
        let n = id as usize;
        if self.engine.playing().iter().any(|p| p.0 == n) { match s.again { 0 => { self.engine.stop(Some(n)); return self.look(); } 1 => self.engine.stop(Some(n)), _ => {} } }
        let p = PathBuf::from(&s.path);
        if let Some(d) = self.sounds.get(&p) { self.engine.play(n, d.clone(), s.loud as f32 / 100.0, s.loops); return self.look(); }
        if self.waits.contains(&id) { return; }
        self.waits.push(id);
        let me = self.me.0 as isize;
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let r = engine::read(&p).map_err(|_| if p.exists() { "Windows cannot play this file" } else { "The file is not there any more" }.to_string()); win::post(HWND(me as _), READ, Box::into_raw(Box::new((id, r))) as usize, 0); unsafe { CoUninitialize(); } });
    }
    fn look(&mut self) { self.plays = self.engine.playing(); self.beat(); self.paint(); }
    fn add(&mut self, l: Vec<PathBuf>) {
        let good: Vec<PathBuf> = l.into_iter().flat_map(|p| if p.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect() } else { vec![p] }).filter(|p| p.extension().is_some_and(|e| ENDINGS.iter().any(|x| e.eq_ignore_ascii_case(x)))).take(200).collect();
        if good.is_empty() { return self.say("There is no sound in it"); }
        self.set(|b| for p in good { let path = p.display().to_string(); if b.sounds.iter().any(|s| s.path == path) { continue; } let id = b.sounds.iter().map(|s| s.id).max().unwrap_or(0) + 1; b.sounds.push(Noise { id, name: p.file_stem().map(|s| s.to_string_lossy().chars().take(60).collect()).unwrap_or_default(), path, ..Noise::default() }); });
    }

    fn page(&self) -> Rect { rect(0.0, TOP, self.w - SIDE, self.h - TOP) }
    fn most(&self) -> f32 { (self.tall - self.page().h).max(0.0) }
    fn scroll_to(&mut self, y: f32) { self.scroll.go(y.clamp(0.0, self.most()), 140.0); win::animate(self.me); }
    /// Places of the sounds, and the one to add more
    fn lay(&self, n: usize) -> Vec<Rect> { let room = self.w - SIDE - 2.0 * PAD; let k = (((room + GAP) / (150.0 + GAP)) as usize).max(1); let w = (room - (k - 1) as f32 * GAP) / k as f32; (0..=n).map(|i| rect(PAD + (i % k) as f32 * (w + GAP), 4.0 + (i / k) as f32 * (TALL + GAP), w, TALL)).collect() }
    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let (mut hots, mut tall) = (vec![], 0.0);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            k.view.set(Some(self.page()));
            c.clipped(self.page(), || tall = self.paint_pads(&k));
            k.view.set(None);
            let r = self.page();
            if tall > r.h { let h = (r.h * r.h / tall).max(28.0); let y = r.y + (r.h - h) * (self.scroll.now() / (tall - r.h)).clamp(0.0, 1.0); c.round(rect(r.right() - 7.0, y, 3.0, h), 1.5, if k.over(Hit::Bar) { t.ash } else { t.faint }); k.hot(rect(r.right() - 11.0, y, 11.0, h), Hit::Bar); }
            self.paint_top(&k);
            self.paint_side(&k);
            if let Some(id) = self.picks { let b = cfg(); let name = b.board.sounds.iter().find(|s| s.id == id).map_or("silence".into(), |s| s.name.clone()); k.toast(&format!("Press a key for {}. Esc leaves it, Backspace takes it away", cut(&name, 24)), self.w, self.h, Hit::Other); } else if let Some(s) = &self.toast { k.toast(s, self.w, self.h, Hit::Other); }
            hots = k.hots.take();
        });
        (self.hots, self.tall) = (hots, tall);
        if self.scroll.to > self.most() { self.scroll.jump(self.most()); }
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_top(&self, k: &Kit<Hit>) {
        let t = k.t;
        if let Some(i) = shell::icon("own:board", (18.0 * self.scale).round() as i32) { k.c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
        k.say("BloatBoard", rect(42.0, 0.0, 90.0, TOP), medium(12.5), if self.active { t.strong } else { t.ash });
        if !self.plays.is_empty() { let x = k.button("\u{E71A}", "Silence", &cfg().board.hush, self.w - SIDE - PAD, 6.0, true, Hit::Hush); let _ = x; }
        k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
    }
    fn paint_pads(&self, k: &Kit<Hit>) -> f32 {
        let (c, t, b, page) = (k.c, k.t, cfg(), self.page());
        let l = self.lay(b.board.sounds.len());
        let off = page.y - self.scroll.now();
        for (n, s) in b.board.sounds.iter().enumerate() {
            let mut r = Rect { y: l[n].y + off, ..l[n] };
            if let Some((m, _, true)) = self.pull && m == n { r = r.inset(4.0); }
            if r.y > page.bottom() || r.bottom() < page.y { continue; }
            let part = self.plays.iter().find(|p| p.0 == s.id as usize).map(|p| p.1);
            let over = matches!(self.hover, Some(Hit::Pad(m) | Hit::More(m)) if m == n);
            c.round(r, k.round(11.0), if over { t.fold } else { t.card });
            if let Some(p) = part { c.clipped(r, || c.round(Rect { w: r.w * p, ..r }, k.round(11.0), t.accent.a(0.16))); c.edge(r, k.round(11.0), t.accent, 1.5); }
            k.hot(r, Hit::Pad(n));
            let chip = if s.key.is_empty() { String::new() } else { s.key.clone() };
            if let Some((_, f)) = self.names.as_ref().filter(|x| x.0 == s.id) { let q = rect(r.x + 9.0, r.y + 8.0, r.w - 18.0, 26.0); c.round(q, k.round(6.0), t.back.a(1.0)); f.draw(c, &t, rect(q.x + 5.0, q.y, q.w - 10.0, q.h), medium(13.0), "Name", true); k.hot(q, Hit::Name); } else { k.say(&s.name, rect(r.x + 13.0, r.y + 10.0, r.w - if over { 44.0 } else { 24.0 }, 21.0), medium(13.0), t.strong); }
            let mut x = r.x + 13.0;
            if !chip.is_empty() { let w = (width(&chip, text(11.0)).ceil() + 12.0).min(r.w - 26.0); let q = rect(x, r.bottom() - 28.0, w, 18.0); c.round(q, k.round(5.0), t.raised); c.text(&chip, q, text(11.0), t.text, Align::Center); x += w + 8.0; }
            if s.loops && x + 20.0 < r.right() { c.glyph("\u{E8EE}", rect(x, r.bottom() - 28.0, 18.0, 18.0), 11.0, t.ash); }
            if over && self.names.is_none() { k.sign("\u{E712}", rect(r.right() - 34.0, r.y + 7.0, 27.0, 25.0), 12.0, false, Hit::More(n)); }
        }
        let last = l[b.board.sounds.len()];
        let r = Rect { y: last.y + off, ..last };
        let over = k.over(Hit::Add);
        c.edge(r, k.round(11.0), if over { t.ash } else { t.faint }, 1.0);
        c.glyph("\u{E710}", rect(r.x, r.y + 15.0, r.w, 24.0), 15.0, if over { t.strong } else { t.ash });
        c.text(if b.board.sounds.is_empty() { "Add sounds, or drop them here" } else { "Add sounds" }, rect(r.x + 6.0, r.y + 44.0, r.w - 12.0, 20.0), text(12.0), if over { t.strong } else { t.ash }, Align::Center);
        k.hot(r, Hit::Add);
        last.bottom() + PAD
    }
    fn device(&self, n: usize) -> String {
        let b = &cfg().board;
        let (l, id) = match n { 0 => (&self.outs, b.others.clone()), 1 => (&self.outs, b.hear.then(|| b.me.clone())), _ => (&self.ins, Some(b.mic_id.clone())) };
        match id { None => if n == 0 { "Choose a device".into() } else { "Off".into() }, Some(i) if i.is_empty() => "Default device".into(), Some(i) => l.iter().find(|d| d.id == i).map_or("Not there now".into(), |d| short(&d.name).0) }
    }
    fn paint_side(&self, k: &Kit<Hit>) {
        let (c, t, b) = (k.c, k.t, cfg());
        let b = &b.board;
        let (x, w) = (self.w - SIDE + 4.0, SIDE - PAD - 4.0);
        let mut y = TOP;
        let on = b.others.is_some();
        let button = |y: f32, s: &str, h: Hit| { let r = rect(x, y, w, 29.0); c.round(r, k.round(8.0), if k.over(h) { t.over() } else { t.fold }); k.say(s, rect(r.x + 11.0, y, w - 34.0, 29.0), text(12.5), t.strong); c.glyph(sign::DOWN, rect(r.right() - 25.0, y, 20.0, 29.0), 8.5, t.ash); k.hot(r, h); };
        let slide = |y: f32, n: usize, name: &str, v: f32, level: Option<f32>| {
            k.say(name, rect(x + 1.0, y, 74.0, 24.0), text(12.0), t.ash);
            let r = rect(x + 78.0, y, w - 86.0, 24.0);
            k.slide(r, v, Hit::Slide(n));
            if let Some(l) = level.filter(|l| *l > 0.01) { c.round(rect(r.x, r.bottom() - 2.0, r.w * l.sqrt().min(1.0), 2.0), 1.0, if l > 0.92 { t.bad } else { t.good }); }
        };
        let d = &self.engine.dials;
        for (n, name) in [(0, "The others hear it through"), (1, "I hear it through")] {
            k.say(name, rect(x + 1.0, y, w, 20.0), medium(12.5), t.strong);
            button(y + 22.0, &self.device(n), Hit::Device(n));
            y += 55.0;
            if n == 0 && !on { c.lines("Sounds have to go into a microphone. Voicemeeter and VB-CABLE have one: choose its input here, and its output as microphone in Discord.", rect(x + 1.0, y, w, 64.0), text(11.5), t.ash); y += 66.0; } else if n == 0 || b.hear { slide(y, n, "Volume", b.loud[n] as f32 / 150.0, (n == 0).then(|| d.level(0))); y += 28.0; }
            y += 8.0;
        }
        if on {
            c.fill(rect(x, y, w, 1.0), t.line);
            y += 10.0;
            k.say("My microphone too", rect(x + 1.0, y, w - 50.0, 24.0), medium(12.5), t.strong);
            k.switch(x + w - 40.0, y + 1.0, b.mic, Hit::Mic);
            y += 31.0;
            if b.mic { button(y, &self.device(2), Hit::Device(2)); slide(y + 33.0, 2, "Volume", b.loud[2] as f32 / 150.0, Some(d.level(1))); y += 60.0; }
            y += 6.0;
            k.say("A program too", rect(x + 1.0, y, w, 20.0), medium(12.5), t.strong);
            button(y + 22.0, if b.program.is_empty() { "None" } else { &b.program }, Hit::Program);
            y += 55.0;
            if !b.program.is_empty() { slide(y, 3, "Volume", b.loud[3] as f32 / 150.0, Some(d.level(2))); slide(y + 26.0, 4, "Bass", b.tone[0] as f32 / 36.0 + 0.5, None); slide(y + 52.0, 5, "Treble", b.tone[1] as f32 / 36.0 + 0.5, None); }
        }
        let y = self.h - 76.0;
        c.fill(rect(x, y - 8.0, w, 1.0), t.line);
        k.say("Silence", rect(x + 1.0, y, 80.0, 28.0), text(12.0), t.ash);
        k.button("", if b.hush.is_empty() { "Choose a key" } else { &b.hush }, "", x + w, y - 2.0, false, Hit::HushKey);
        k.say("Keys work when closed", rect(x + 1.0, y + 38.0, w - 50.0, 24.0), text(12.0), t.ash);
        k.switch(x + w - 40.0, y + 39.0, b.stays, Hit::Stays);
    }

    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    fn sound(&self, n: usize) -> Option<u32> { cfg().board.sounds.get(n).map(|s| s.id) }
    fn change(&mut self, id: u32, f: impl FnOnce(&mut Noise)) { self.set(|b| if let Some(s) = b.sounds.iter_mut().find(|s| s.id == id) { f(s); }); }
    /// Percent, 200 at most, also while it plays
    fn louder(&mut self, id: u32, v: f32) { self.engine.louder(id as usize, v / 100.0); keep(|b| if let Some(s) = b.sounds.iter_mut().find(|s| s.id == id) { s.loud = v as u32; }); }
    fn act(&mut self, h: Hit) {
        if !matches!(h, Hit::HushKey) && self.picks.take().is_some() { self.claim(); }
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }, Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Pad(n) => if let Some(id) = self.sound(n) { self.play(id); }, Hit::More(n) => return self.menu(n), Hit::Add => return choose(self.me),
            Hit::Hush => { self.engine.stop(None); self.look(); }
            Hit::HushKey => self.pick(u32::MAX),
            Hit::Device(n) => return self.menu_device(n), Hit::Program => return self.menu_program(),
            Hit::Mic => { self.set(|b| b.mic ^= true); self.taps(); } Hit::Stays => self.set(|b| b.stays ^= true),
            _ => {}
        }
        self.paint();
    }
    fn pick(&mut self, id: u32) { self.picks = Some(id); self.claim(); self.paint(); }
    fn chosen(&mut self, id: u32, vk: VIRTUAL_KEY) {
        let done = |v: &mut Window, s: String| { v.picks = None; v.set(|b| if id == u32::MAX { b.hush = s } else if let Some(x) = b.sounds.iter_mut().find(|x| x.id == id) { x.key = s; }); };
        match vk { VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN => return, VK_ESCAPE => { self.picks = None; self.claim(); return self.paint(); } VK_BACK => return done(self, String::new()), _ => {} }
        let k = Key::pressed(vk);
        if k.text().is_empty() { return self.say("This key does not work here"); }
        if !k.may() { return self.say("You write with this key. Hold Ctrl or Alt as well"); }
        let (b, s) = (cfg(), k.text());
        if b.board.sounds.iter().any(|x| x.id != id && x.key == s) || id != u32::MAX && b.board.hush == s { self.picks = None; self.claim(); return self.say(format!("{s} is taken here already")); }
        done(self, s);
    }
    fn entry(&self, s: &'static str, name: impl Into<String>, f: impl FnOnce(&mut Window) + 'static) -> Item { let me = self.me.0 as isize; item(s, name, move || with(HWND(me as _), f)) }
    fn menu(&mut self, n: usize) {
        let b = cfg();
        let Some(s) = b.board.sounds.get(n).cloned() else { return };
        let (id, me, path) = (s.id, self.me.0 as isize, s.path.clone());
        let tick = |name: &str, on: bool, f: fn(&mut Noise, bool)| Item { live: Some((menu::Live::Tick(on), Box::new(move |x| if let menu::Live::Tick(on) = x { with(HWND(me as _), |v| v.change(id, |s| f(s, on))); }))), ..item("", name, || {}) };
        let mut l = vec![
            self.entry("\u{E765}", if s.key.is_empty() { "Give it a key" } else { "Another key" }, move |v| v.pick(id)),
            self.entry("\u{E70F}", "Rename", move |v| { let mut f = Field::default(); f.put(&s.name); f.all(); v.names = Some((id, f)); Field::beat(v.me, true); v.paint(); }),
            Item { live: Some((menu::Live::Slide(s.loud as f32, 200.0), Box::new(move |x| if let menu::Live::Slide(v, _) = x { with(HWND(me as _), |w| w.louder(id, v)); }))), ..item(sign::SOUND[2], "Volume", || {}) },
            line(), tick("Over and over", s.loops, |s, on| s.loops = on), line(),
        ];
        for (a, name) in ["Pressed again: it stops", "Pressed again: from the start", "Pressed again: on top of itself"].into_iter().enumerate() { l.push(self.entry(if s.again == a as u32 { sign::CHECK } else { "" }, name, move |v| v.change(id, |s| s.again = a as u32))); }
        l.extend([line(), item(sign::FOLDER, "Show in the folder", move || shell::show_in_folder(&path)), self.entry(sign::CLOSE, "Take it off the board", move |v| { v.engine.stop(Some(id as usize)); v.set(|b| b.sounds.retain(|s| s.id != id)); })]);
        menu::show(l, win::pointer(), false);
    }
    fn menu_device(&mut self, n: usize) {
        self.devices();
        let b = cfg().board.clone();
        let now = match n { 0 => b.others, 1 => b.hear.then_some(b.me), _ => Some(b.mic_id) };
        let set = move |v: &mut Window, id: Option<String>| { v.set(|b| match n { 0 => b.others = id, 1 => { b.hear = id.is_some(); b.me = id.unwrap_or_default(); } _ => b.mic_id = id.unwrap_or_default() }); v.taps(); };
        let mut l = vec![];
        if n < 2 { l.push(self.entry(if now.is_none() { sign::CHECK } else { "" }, if n == 0 { "Nobody" } else { "Off" }, move |v| set(v, None))); }
        if n > 0 { l.push(self.entry(if now.as_deref() == Some("") { sign::CHECK } else { "" }, "Default device, also when it changes", move |v| set(v, Some(String::new())))); }
        l.push(line());
        for d in if n < 2 { &self.outs } else { &self.ins } { let id = d.id.clone(); l.push(self.entry(if now.as_ref() == Some(&id) { sign::CHECK } else { "" }, d.name.clone(), move |v| set(v, Some(id)))); }
        menu::show(l, win::pointer(), false);
    }
    fn menu_program(&mut self) {
        let now = cfg().board.program.clone();
        let mut names: Vec<String> = if crate::DRY { vec![] } else { audio::channels().into_iter().filter(|c| !c.exe.is_empty() && !c.exe.to_lowercase().ends_with(r"\antibloat.exe")).map(|c| audio::player_name(c.exe.rsplit('\\').next().unwrap_or(""))).collect() };
        if !now.is_empty() { names.push(now.clone()); }
        names.sort();
        names.dedup();
        let mut l = vec![self.entry(if now.is_empty() { sign::CHECK } else { "" }, "None", |v| { v.set(|b| b.program.clear()); v.taps(); }), line()];
        if names.is_empty() { l.push(self.entry("", "Nothing plays right now", |_| {})); }
        l.extend(names.into_iter().map(|n| self.entry(if n == now { sign::CHECK } else { "" }, n.clone(), move |v| { v.set(|b| b.program = n); v.taps(); })));
        menu::show(l, win::pointer(), false);
    }
    fn slide(&mut self, n: usize, x: f32) {
        // The same line as in `paint_side`
        let v = ((x - (self.w - SIDE + 82.0)) / (SIDE - PAD - 90.0)).clamp(0.0, 1.0);
        self.set(|b| if n < 4 { let p = (v * 150.0).round() as u32; b.loud[n] = if (95..=105).contains(&p) { 100 } else { p }; } else { let d = (v * 36.0 - 18.0).round() as i32; b.tone[n - 4] = if d.abs() < 2 { 0 } else { d }; });
    }
    fn named(&mut self, save: bool) { if let Some((id, f)) = self.names.take() { Field::beat(self.me, false); let s = f.trim().chars().take(60).collect::<String>(); if save && !s.is_empty() { self.change(id, |x| x.name = s); } self.paint(); } }
}
fn cut(s: &str, n: usize) -> String { if s.chars().count() > n { s.chars().take(n - 1).collect::<String>().trim_end().to_string() + "\u{2026}" } else { s.into() } }
fn choose(me: HWND) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    std::thread::spawn(move || {
        let pick = || -> windows::core::Result<Vec<PathBuf>> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let ends = windows::core::HSTRING::from(ENDINGS.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";"));
            d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: w!("Sounds"), pszSpec: PCWSTR(ends.as_ptr()) }])?;
            d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(me as _)))?;
            let l = d.GetResults()?;
            (0..l.GetCount()?).map(|n| { let p = l.GetItemAt(n)?.GetDisplayName(SIGDN_FILESYSPATH)?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); Ok(s.into()) }).collect()
        } };
        if let Ok(l) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new(l)) as usize, 0); }
    });
}

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            WM_HOTKEY => { let n = (w.0 as i32 - 100) / 4; if n == 0 { self.engine.stop(None); self.look(); } else if let Some(id) = self.sound(n as usize - 1) { self.play(id); } }
            READ => {
                let (id, r) = *unsafe { Box::from_raw(w.0 as *mut (u32, Result<Sound, String>)) };
                self.waits.retain(|x| *x != id);
                let b = cfg();
                let Some(s) = b.board.sounds.iter().find(|s| s.id == id) else { return DONE };
                match r { Ok(d) => { /* 200 MB at most */ if self.sounds.values().map(|d| d.len() * 2).sum::<usize>() > 200 << 20 { self.sounds.clear(); } self.sounds.insert(s.path.clone().into(), d.clone()); self.engine.play(id as usize, d, s.loud as f32 / 100.0, s.loops); self.look(); } Err(e) => self.say(format!("{}: {e}", s.name)) }
            }
            CHOSE => { let l = *unsafe { Box::from_raw(w.0 as *mut Vec<PathBuf>) }; self.add(l); }
            SHOW => { unsafe { let _ = ShowWindow(self.me, if IsIconic(self.me).as_bool() { SW_RESTORE } else { SW_SHOW }); } self.look(); }
            END => win::post(self.me, WM_CLOSE, 1, 0),
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { if w.0 as u32 == SIZE_MINIMIZED { crate::trim(); } else { self.resize(); self.paint(); } self.beat(); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (600.0 * self.scale) as i32, y: (560.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if !self.active { self.named(true); if self.picks.take().is_some() { self.claim(); } } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_TIMER => match w.0 { BLINK => if self.names.is_some() { self.paint() } else { Field::beat(self.me, false) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } BEAT => self.look(), _ => return None },
            WM_MOUSEMOVE => {
                match self.drag { Some(Hit::Slide(n)) => { self.slide(n, at.0); return DONE; } Some(Hit::Bar) => { let r = self.page(); let y = (at.1 - r.y) / r.h * self.tall - r.h / 2.0; self.scroll.jump(y.clamp(0.0, self.most())); self.paint(); return DONE; } _ => {} }
                if let Some((n, from, moves)) = self.pull {
                    if !moves && (at.0 - from.0).abs() + (at.1 - from.1).abs() < 8.0 { return DONE; }
                    let off = self.page().y - self.scroll.now();
                    let many = cfg().board.sounds.len();
                    let to = self.lay(many).iter().take(many).position(|r| Rect { y: r.y + off, ..*r }.has(at)).unwrap_or(n);
                    if to != n { keep(|b| { let s = b.sounds.remove(n); b.sounds.insert(to, s); }); }
                    self.pull = Some((to, from, true));
                    self.paint();
                    return DONE;
                }
                if let Some((_, f)) = &mut self.names && f.dragging() { f.drag(at.0); self.paint(); return DONE; }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let h = self.hit(at);
                if h != Some(Hit::Name) { self.named(true); }
                match h { Some(Hit::Slide(n)) => { self.drag = h; self.slide(n, at.0); } Some(Hit::Bar) => self.drag = h, Some(Hit::Pad(n)) => self.pull = Some((n, at, false)), Some(Hit::Name) => if let Some((_, f)) = &mut self.names { f.down(at.0, m == WM_LBUTTONDBLCLK); }, _ => {} }
                unsafe { SetCapture(self.me); }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if let Some((_, f)) = &mut self.names && f.dragging() { f.up(); self.paint(); return DONE; }
                if self.drag.take().is_some() { self.paint(); return DONE; }
                if let Some((_, _, true)) = self.pull.take() { self.claim(); self.paint(); return DONE; }
                if let Some(h) = self.hit(at).filter(|h| *h != Hit::Name) { self.act(h); }
            }
            WM_RBUTTONUP => if let Some(Hit::Pad(n) | Hit::More(n)) = self.hit(at) { self.menu(n); },
            WM_MOUSEWHEEL => { let y = self.scroll.to - win::wheel(w) * 90.0; self.scroll_to(y); }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let k = VIRTUAL_KEY(w.0 as u16);
                if let Some(id) = self.picks { self.chosen(id, k); return DONE; }
                if self.names.is_some() { match k { VK_RETURN => self.named(true), VK_ESCAPE => self.named(false), _ => { let me = self.me; let d = self.names.as_mut().map_or(Did::No, |n| n.1.key(k, me)); if d == Did::No { return None; } self.paint(); } } return DONE; }
                match k { VK_ESCAPE => self.act(Hit::Hush), VK_W if win::held(VK_CONTROL) => self.act(Hit::Close), _ => return None }
            }
            WM_CHAR => if let Some((_, f)) = &mut self.names { f.char(w.0 as u32); self.paint(); },
            EDIT => { let me = self.me; if let Some((_, f)) = &mut self.names { f.command(w.0, me); } self.paint(); }
            WM_DROPFILES => unsafe { let d = HDROP(w.0 as _); let l = (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])) }).collect(); DragFinish(d); self.add(l); },
            // w 1: for good
            WM_CLOSE => {
                self.named(true);
                if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|b| b.size = Some(s)); }
                if w.0 != 1 && cfg().board.stays && !crate::DRY { win::hide(self.me); self.beat(); crate::trim(); return DONE; }
                for n in 0..self.keys { Key::release(self.me, 100 + n as i32 * 4); }
                return None;
            }
            WM_DESTROY => if !crate::DRY { unsafe { PostQuitMessage(0) } },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Name) => IDC_IBEAM, None | Some(Hit::Bar | Hit::Other) => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn set(b: Board) { let mut n = (*cfg()).clone(); n.board = b; config::wear(n); }
    fn full(n: usize) -> Board { Board { sounds: (0..n).map(|i| Noise { id: i as u32 + 1, name: monkey::ODD[i % 12].into(), path: format!(r"C:\sounds\{i}.mp3"), key: ["", "Ctrl + Alt + Shift + Page Down", "Num 7"][i % 3].into(), loops: i % 4 == 0, ..Noise::default() }).collect(), others: Some("x".into()), mic: true, program: "Spotify".into(), ..Board::default() } }
    #[test]
    fn nothing_overlaps() {
        monkey::apart("board");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            for (w, hh, b) in [(600, 560, full(23)), (860, 560, Board::default()), (1700, 900, full(40)), (860, 620, Board { others: None, ..full(3) })] {
                set(b);
                let h = made(1.0).unwrap();
                unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
                with(h, |v| for step in 0..3 {
                    v.plays = vec![(1, 0.4), (3, 0.9)];
                    match step { 1 => v.picks = Some(3), 2 => { v.picks = None; let mut f = Field::default(); f.put(monkey::ODD[9]); v.names = Some((2, f)); } _ => {} }
                    v.hover = Some(Hit::Pad(1));
                    v.paint();
                    for s in monkey::smudges(|| v.paint()) { if !s.contains("Press a key for") { wrong.push(format!("{theme} {w} {step}: {s}")); } }
                    for s in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Pad(_), Hit::More(_) | Hit::Name) | (Hit::Other, _))) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 || r.bottom() > v.h + 1.0 { wrong.push(format!("{theme} {w} {step}: {x:?} is outside")); } }
                });
                win::close(h);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    fn sounds_come_and_go() {
        monkey::apart("boardadd");
        monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("antibloat-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.mp3", "b.WAV", "c.txt"] { std::fs::write(d.join(n), "x").unwrap(); }
        set(Board::default());
        let h = made(1.0).unwrap();
        with(h, |v| {
            v.add(vec![d.clone(), d.join("a.mp3")]);
            let mut names: Vec<String> = cfg().board.sounds.iter().map(|s| s.name.clone()).collect();
            names.sort();
            assert_eq!(names, ["a", "b"]);
            v.add(vec![d.join("c.txt")]);
            assert!(cfg().board.sounds.len() == 2 && v.toast.is_some());
            v.pick(1);
            v.chosen(1, VK_F7);
            v.pick(2);
            v.chosen(2, VK_F7);
            assert_eq!(cfg().board.sounds.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["F7", ""], "one key, one sound");
            v.pick(1);
            v.chosen(1, VK_BACK);
            assert!(cfg().board.sounds[0].key.is_empty() && v.picks.is_none());
            v.slide(0, v.w);
            v.slide(4, 0.0);
            assert_eq!((cfg().board.loud[0], cfg().board.tone[0]), (150, -18));
            // The slider in the menu of a sound works in percent, like all others
            v.louder(1, 130.0);
            assert_eq!(cfg().board.sounds[0].loud, 130);
            v.menu(0);
        });
        assert_eq!(menu::slider("Volume"), Some((130.0, 200.0)));
        win::close(menu::window());
        let d2 = |n: &str, main| Device { id: n.into(), name: n.into(), main };
        assert_eq!(cable(&[d2("Speakers", true), d2("CABLE Input (VB-Audio)", false), d2("Voicemeeter Input (VB)", false)]).map(|d| d.id.as_str()), Some("Voicemeeter Input (VB)"));
        assert!(cable(&[d2("Speakers", true)]).is_none());
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn window_holds() {
        monkey::apart("boardhold");
        for (seed, (theme, w, hh)) in [("dark", 860, 560), ("light", 600, 560)].into_iter().enumerate() {
            monkey::furnish(true, theme);
            set(full(17));
            let h = made(1.0).unwrap();
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            for round in 0..12 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 5, 80); }
            if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
        }
    }
    #[test]
    #[ignore = "only draws"]
    fn look() {
        monkey::apart("boardlook");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            let l = [("Air horn", "Num 1"), ("Drum roll", "Num 2"), ("Applause", "Num 3"), ("Sad trombone", "Num 4"), ("Crickets", ""), ("Rain", "Ctrl + F2"), ("Door bell", ""), ("Countdown", "Num 9"), ("Laughter", ""), ("Victory", "F7")];
            set(Board { sounds: l.iter().enumerate().map(|(i, s)| Noise { id: i as u32 + 1, name: s.0.into(), key: s.1.into(), loops: s.0 == "Rain", ..Noise::default() }).collect(), others: Some("c".into()), mic: true, program: "Spotify".into(), hush: "Num 0".into(), tone: [6, 0], ..Board::default() });
            let h = made(1.0).unwrap();
            monkey::pump(20);
            with(h, |v| {
                v.outs = vec![Device { id: "c".into(), name: "Voicemeeter Input (VB-Audio)".into(), main: false }];
                v.plays = vec![(2, 0.62), (6, 0.3)];
                shell::icon_now("own:board", 18);
                for (n, l) in [0.4f32, 0.12, 0.3].into_iter().enumerate() { v.engine.dials.now[n].store(l.to_bits(), std::sync::atomic::Ordering::SeqCst); }
                v.paint();
                v.surface.save(&format!("board-{theme}.bmp"));
            });
            win::close(h);
        }
    }
}
