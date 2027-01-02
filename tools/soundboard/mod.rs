//! hBoard: sounds on keys, for the others in a call and for oneself. Goes into any device that is a microphone on its other side, such as Voicemeeter or VB-CABLE.
mod engine;

use crate::{
    hclip::{icon, key::Key, notice::{self, Notice}}, config::{self, Board, Noise, cfg}, files::ops,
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
/// w: which output is not there
const WRONG: u32 = win::APP + 164;
const HUSH: u32 = win::APP + 165;
const TOAST: usize = 2;
const BEAT: usize = 3;
/// Writes down what a slider has changed, once it stands still
const KEEP: usize = 4;
const TOP: f32 = 44.0;
const PAD: f32 = 16.0;
const SIDE: f32 = 268.0;
const TALL: f32 = 82.0;
const GAP: f32 = 10.0;
/// Smallest size, as far as the screen has room
const LEAST: (f32, f32) = (600.0, 560.0);
/// Bytes of sounds that are kept, so that they begin at once the next time. A minute takes 11 MB.
const MOST: usize = 48 << 20;
/// Endings that are sounds, or have one
const ENDINGS: [&str; 14] = ["mp3", "wav", "flac", "m4a", "aac", "wma", "ogg", "opus", "mp4", "webm", "mkv", "mov", "aiff", "aif"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Pad(usize), More(usize), Add, Hush, HushKey, Bar, /** 0 others, 1 me, 2 microphone */ Device(usize), Mic, Program, /** 0 others, 1 me, 2 microphone, 3 program, 4 bass, 5 treble */ Slide(usize), Stays, Name, Other }
struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, scroll: Glide, tall: f32, toast: Option<String>, drag: Option<Hit>, pull: Option<(usize, (f32, f32), bool)>,
    engine: Engine, sounds: HashMap<PathBuf, Sound>, /** Being read, to be played then */ waits: Vec<u32>, outs: Vec<Device>, ins: Vec<Device>, /** A key is chosen for this one, `u32::MAX`: for silence */ picks: Option<u32>, names: Option<(u32, Field)>, plays: Vec<(usize, f32)>, keys: usize, /** What the last picture showed of it */ drawn: Vec<i32>, /** Where the keyboard is */ focus: Option<Hit>, /** Hidden, and only its keys work */ away: bool, /** The bar of Windows is there again */ again: u32, /** Changed, but not written down yet */ loose: bool,
}
fn keep(f: impl FnOnce(&mut Board)) { config::change(|c| f(&mut c.board)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }
/// Before a new version takes its place
pub fn renew() -> bool { end("Hyper.Board") }
pub fn end(class: &str) -> bool { let Some(h) = unsafe { FindWindowW(&windows::core::HSTRING::from(class), None) }.ok().filter(|h| !h.is_invalid()) else { return false }; let seen = win::visible(h); win::post(h, END, 0, 0); for _ in 0..30 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } std::thread::sleep(std::time::Duration::from_millis(100)); } seen }

pub fn run() {
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("Hyper.hBoard") && let Some(h) = win::other("Hyper.Board") { win::post(h, SHOW, 0, 0); return win::call_over(h); }
    let Ok(h) = made(0.0).inspect_err(|e| crate::log(&format!("board: {e}"))) else { return };
    unsafe { DragAcceptFiles(h, true); let _ = ShowWindow(h, if cfg().board.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(cfg().board.size, (860.0, 560.0), LEAST, scale);
    let v = Window { me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, scroll: Glide::at(0.0), tall: 0.0, toast: None, drag: None, pull: None, engine: Engine::new(WRONG), sounds: HashMap::new(), waits: vec![], outs: vec![], ins: vec![], picks: None, names: None, plays: vec![], keys: 0, drawn: vec![], focus: None, away: false, again: icon::again(), loose: false };
    let (h, v) = win::open(v, win::Style { class: "Hyper.Board", title: "hBoard", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        v.engine.tell.0.store(h.0 as isize, std::sync::atomic::Ordering::SeqCst);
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
    // Microphone and program go along again, as they did the last time
    v.taps();
    v.paint();
    Ok(h)
}
const CABLES: [&str; 5] = ["Voicemeeter Input", "CABLE Input", "Voicemeeter AUX Input", "VB-Audio", "Virtual"];
/// The input of a cable: what goes in there comes out as a microphone
fn cable(l: &[Device]) -> Option<&Device> { CABLES.iter().find_map(|n| l.iter().find(|d| !d.main && d.name.contains(n))) }

/// Both ends of one cable. What goes in comes out and would go in again, louder each time.
fn howls(out: &Device, input: &Device) -> bool { let (a, b) = (short(&out.name).1, short(&input.name).1); !a.is_empty() && a == b && CABLES.iter().any(|c| out.name.contains(c)) }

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
        self.dials();
        self.claim();
    }
    fn dials(&self) {
        let b = &cfg().board;
        for (n, v) in b.loud.iter().enumerate() { self.engine.dials.set(n, *v as f32 / 100.0); }
        for (n, v) in b.tone.iter().enumerate() { self.engine.dials.tone(n, *v as f32); }
    }
    /// Whether this microphone is the other end of the cable
    fn howls(&self, input: &str) -> bool { let b = &cfg().board; let one = |l: &[Device], id: &str| l.iter().find(|d| if id.is_empty() { d.main } else { d.id == id }).cloned(); b.others.as_ref().and_then(|o| one(&self.outs, o)).zip(one(&self.ins, input)).is_some_and(|(a, b)| howls(&a, &b)) }
    fn taps(&mut self) {
        let b = cfg().board.clone();
        let (on, howls) = (b.others.is_some() && !crate::DRY, b.mic && self.howls(&b.mic_id));
        if howls { self.say("This microphone is the other end of the cable and would howl. Choose your real one"); }
        self.engine.microphone((on && b.mic && !howls).then(|| b.mic_id.clone())); self.engine.program((on && !b.program.is_empty()).then(|| b.program.clone()));
        self.beat();
    }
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
    /// Changes it at once and writes it down a moment later: a slider would write the file a hundred times
    fn soon(&mut self, f: impl FnOnce(&mut Board)) { let mut c = (*cfg()).clone(); f(&mut c.board); config::wear(c); self.loose = true; win::timer(self.me, KEEP, 500); }
    fn write(&mut self) { win::stop(self.me, KEEP); if std::mem::take(&mut self.loose) { let now = cfg().board.clone(); keep(|b| *b = now); } }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 4000); self.paint(); }
    fn set(&mut self, f: impl FnOnce(&mut Board)) { self.write(); keep(f); self.apply(); self.paint(); }
    /// Only while something moves and somebody can see it
    fn beat(&self) { let b = &cfg().board; if win::visible(self.me) && !unsafe { IsIconic(self.me) }.as_bool() && (!self.plays.is_empty() || !self.waits.is_empty() || b.others.is_some() && (b.mic || !b.program.is_empty())) { win::timer(self.me, BEAT, 66); } else { win::stop(self.me, BEAT); } }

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
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let r = engine::read(&p).map_err(|_| if !crate::viewer::play::ready() { crate::viewer::play::NONE.replace('\n', " ") } else if p.exists() { "Windows cannot play this file".into() } else { "The file is not there any more".into() }); win::post(HWND(me as _), READ, Box::into_raw(Box::new((id, r))) as usize, 0); unsafe { CoUninitialize(); } });
    }
    fn look(&mut self) { self.plays = self.engine.playing(); self.beat(); if self.moved() { self.paint(); } }
    /// Whether anything can be seen of what has changed: a level by a dot, a sound by a dot of its width
    fn moved(&mut self) -> bool {
        let d = &self.engine.dials;
        let new: Vec<i32> = self.plays.iter().flat_map(|p| [p.0 as i32, (p.1 * 150.0 * self.scale) as i32]).chain((0..3).map(|n| (d.level(n).sqrt().min(1.0) * 180.0 * self.scale) as i32)).collect();
        std::mem::replace(&mut self.drawn, new) != self.drawn
    }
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
            if let Some(f) = self.focus { k.ring(f); }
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
        k.say("hBoard", rect(42.0, 0.0, 90.0, TOP), medium(12.5), if self.active { t.strong } else { t.ash });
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
            if !b.program.is_empty() { slide(y, 3, "Volume", b.loud[3] as f32 / 150.0, Some(d.level(2))); }
            // A full HD screen at 200 % has no room for these two
            if !b.program.is_empty() && self.h >= 545.0 { slide(y + 26.0, 4, "Bass", b.tone[0] as f32 / 36.0 + 0.5, None); slide(y + 52.0, 5, "Treble", b.tone[1] as f32 / 36.0 + 0.5, None); }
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
    fn louder(&mut self, id: u32, v: f32) { self.engine.louder(id as usize, v / 100.0); self.soon(|b| if let Some(s) = b.sounds.iter_mut().find(|s| s.id == id) { s.loud = v as u32; }); }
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
        done(self, s.clone());
        if (0x60..=0x6F).contains(&k.vk) && k.with & !MOD_SHIFT.0 == 0 { self.say(format!("{s} plays this now. It writes nothing anywhere while hBoard is open")); }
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
        l.extend([line(), item(sign::FOLDER, "Show in the folder", move || shell::show_in_folder(&path)), self.entry(sign::CLOSE, "Remove from the board", move |v| { v.engine.stop(Some(id as usize)); v.set(|b| b.sounds.retain(|s| s.id != id)); })]);
        menu::show(l, self.under(), false);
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
        menu::show(l, self.under(), false);
    }
    fn menu_program(&mut self) {
        let now = cfg().board.program.clone();
        let mut names: Vec<String> = if crate::DRY { vec![] } else { audio::channels().into_iter().filter(|c| !c.exe.is_empty() && !c.exe.to_lowercase().ends_with(r"\hyperdesktop.exe")).map(|c| audio::player_name(c.exe.rsplit('\\').next().unwrap_or(""))).collect() };
        if !now.is_empty() { names.push(now.clone()); }
        names.sort();
        names.dedup();
        let mut l = vec![self.entry(if now.is_empty() { sign::CHECK } else { "" }, "None", |v| { v.set(|b| b.program.clear()); v.taps(); }), line()];
        if names.is_empty() { l.push(self.entry("", "Nothing plays right now", |_| {})); }
        l.extend(names.into_iter().map(|n| self.entry(if n == now { sign::CHECK } else { "" }, n.clone(), move |v| { v.set(|b| b.program = n); v.taps(); })));
        menu::show(l, self.under(), false);
    }
    fn slide(&mut self, n: usize, x: f32) {
        // The same line as in `paint_side`
        let v = ((x - (self.w - SIDE + 82.0)) / (SIDE - PAD - 90.0)).clamp(0.0, 1.0);
        self.soon(|b| if n < 4 { let p = (v * 150.0).round() as u32; b.loud[n] = if (95..=105).contains(&p) { 100 } else { p }; } else { let d = (v * 36.0 - 18.0).round() as i32; b.tone[n - 4] = if d.abs() < 2 { 0 } else { d }; });
        self.dials();
        self.paint();
    }
    /// What goes on while the window is closed
    fn words(&self) -> String { let b = &cfg().board; let talks = b.others.is_some() && (b.mic || !b.program.is_empty()); format!("Its keys work{}. End it near the clock", if !talks { "" } else if b.mic { " and your microphone goes along" } else { " and the program goes along" }) }
    fn sign(&self) { icon::show(self.me, "own:board", false, &format!("hBoard. {}", self.words())); }
    /// The next thing that can be pressed. The sounds move along if they go on above or below.
    fn step(&mut self, back: bool) {
        let l: Vec<(Rect, Hit)> = self.hots.iter().filter(|h| !matches!(h.1, Hit::Min | Hit::Max | Hit::Close | Hit::Bar | Hit::More(_) | Hit::Name | Hit::Other)).copied().collect();
        let Some(h) = kit::step(&l, self.focus, back) else { return };
        self.at(h);
    }
    fn at(&mut self, h: Hit) {
        self.focus = Some(h);
        if let Hit::Pad(_) | Hit::Add = h {
            let l = self.lay(cfg().board.sounds.len());
            let (r, h) = (l[if let Hit::Pad(n) = h { n.min(l.len() - 1) } else { l.len() - 1 }], self.page().h);
            if r.y < self.scroll.to { self.scroll.jump((r.y - 4.0).clamp(0.0, self.most())); } else if r.bottom() + PAD > self.scroll.to + h { self.scroll.jump((r.bottom() + PAD - h).clamp(0.0, self.most())); }
        }
        self.paint();
    }
    /// The arrows move a slider, or go from sound to sound, in lines as they lie there
    fn go(&mut self, k: VIRTUAL_KEY) {
        if let Some(Hit::Slide(n)) = self.focus {
            let (b, up) = (cfg(), if matches!(k, VK_RIGHT | VK_UP) { 1 } else { -1 });
            self.soon(|c| if n < 4 { c.loud[n] = (b.board.loud[n] as i32 + up * 5).clamp(0, 150) as u32; } else { c.tone[n - 4] = (b.board.tone[n - 4] + up * 2).clamp(-18, 18); });
            self.dials();
            return self.paint();
        }
        let many = cfg().board.sounds.len();
        let l = self.lay(many);
        let wide = l.iter().take_while(|r| r.y == l[0].y).count();
        let now = match self.focus { Some(Hit::Pad(n)) => Some(n), Some(Hit::Add) => Some(many), _ => None };
        let n = match (now, k) { (None, _) => 0, (Some(n), VK_LEFT) => n.saturating_sub(1), (Some(n), VK_RIGHT) => n + 1, (Some(n), VK_UP) => n.checked_sub(wide).unwrap_or(n), (Some(n), _) => if n + wide < l.len() { n + wide } else { n } }.min(many);
        self.at(if n == many { Hit::Add } else { Hit::Pad(n) });
    }
    /// Menus open at the pointer, or under what the keyboard has chosen
    fn under(&self) -> POINT {
        let Some(r) = self.focus.and_then(|f| self.hots.iter().find(|h| h.1 == f)).map(|h| h.0) else { return win::pointer() };
        let mut p = POINT { x: ((r.x + r.w / 2.0) * self.scale) as i32, y: (r.bottom() * self.scale) as i32 };
        unsafe { let _ = ClientToScreen(self.me, &mut p); }
        p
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
                match r { Ok(d) => { /* A song of some minutes is only there while it plays */ let big = |d: &Sound| d.len() * 2; if big(&d) <= MOST / 2 { if self.sounds.values().map(big).sum::<usize>() + big(&d) > MOST { self.sounds.clear(); } self.sounds.insert(s.path.clone().into(), d.clone()); } self.engine.play(id as usize, d, s.loud as f32 / 100.0, s.loops); self.look(); } Err(e) => self.say(format!("{}: {e}", s.name)) }
            }
            CHOSE => { let l = *unsafe { Box::from_raw(w.0 as *mut Vec<PathBuf>) }; self.add(l); }
            SHOW => { self.away = false; icon::gone(self.me); unsafe { let _ = ShowWindow(self.me, if IsIconic(self.me).as_bool() { SW_RESTORE } else { SW_SHOW }); } self.look(); }
            END => win::post(self.me, WM_CLOSE, 1, 0),
            HUSH => self.act(Hit::Hush),
            WRONG => { self.devices(); let s = format!("{} is not there now, so nobody hears it", self.device(w.0)); if self.away { notice::show(Notice::bad("hBoard", &s), win::screen_at(win::pointer())); } else { self.say(s); } self.look(); }
            icon::PRESSED => match l.0 as u32 { WM_LBUTTONUP => win::post(self.me, SHOW, 0, 0), WM_RBUTTONUP | WM_CONTEXTMENU => icon::menu(self.me, vec![("Open hBoard".into(), SHOW, 0), ("Silence".into(), HUSH, 0), (String::new(), 0, 0), ("End hBoard and its keys".into(), END, 0)]), _ => {} },
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { if w.0 as u32 == SIZE_MINIMIZED { crate::trim(); } else { self.resize(); self.paint(); } self.beat(); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { let s = win::screen_of(self.me).work; (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((LEAST.0 * self.scale) as i32).min(s.right - s.left), y: ((LEAST.1 * self.scale) as i32).min(s.bottom - s.top) }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if !self.active { self.named(true); if self.picks.take().is_some() { self.claim(); } } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { self.write(); config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_TIMER => match w.0 { BLINK => if self.names.is_some() { self.paint() } else { Field::beat(self.me, false) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } BEAT => self.look(), KEEP => self.write(), _ => return None },
            WM_MOUSEMOVE => {
                match self.drag { Some(Hit::Slide(n)) => { self.slide(n, at.0); return DONE; } Some(Hit::Bar) => { let r = self.page(); let y = (at.1 - r.y) / r.h * self.tall - r.h / 2.0; self.scroll.jump(y.clamp(0.0, self.most())); self.paint(); return DONE; } _ => {} }
                if let Some((n, from, moves)) = self.pull {
                    if !moves && (at.0 - from.0).abs() + (at.1 - from.1).abs() < 8.0 { return DONE; }
                    let off = self.page().y - self.scroll.now();
                    let many = cfg().board.sounds.len();
                    let to = self.lay(many).iter().take(many).position(|r| Rect { y: r.y + off, ..*r }.has(at)).unwrap_or(n);
                    if to != n { self.soon(|b| { let s = b.sounds.remove(n); b.sounds.insert(to, s); }); }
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
                self.focus = None;
                match h { Some(Hit::Slide(n)) => { self.drag = h; self.slide(n, at.0); } Some(Hit::Bar) => self.drag = h, Some(Hit::Pad(n)) => self.pull = Some((n, at, false)), Some(Hit::Name) => if let Some((_, f)) = &mut self.names { f.down(at.0, m == WM_LBUTTONDBLCLK); }, _ => {} }
                unsafe { SetCapture(self.me); }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if let Some((_, f)) = &mut self.names && f.dragging() { f.up(); self.paint(); return DONE; }
                if self.drag.take().is_some() { self.paint(); return DONE; }
                if let Some((_, _, true)) = self.pull.take() { self.write(); self.claim(); self.paint(); return DONE; }
                if let Some(h) = self.hit(at).filter(|h| *h != Hit::Name) { self.act(h); }
            }
            WM_RBUTTONUP => if let Some(Hit::Pad(n) | Hit::More(n)) = self.hit(at) { self.menu(n); },
            WM_MOUSEWHEEL => { let y = self.scroll.to - win::wheel(w) * 90.0; self.scroll_to(y); }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let k = VIRTUAL_KEY(w.0 as u16);
                if let Some(id) = self.picks { self.chosen(id, k); return DONE; }
                if self.names.is_some() { match k { VK_RETURN => self.named(true), VK_ESCAPE => self.named(false), _ => { let me = self.me; let d = self.names.as_mut().map_or(Did::No, |n| n.1.key(k, me)); if d == Did::No { return None; } self.paint(); } } return DONE; }
                match k { VK_ESCAPE => self.act(Hit::Hush), VK_W if win::held(VK_CONTROL) => self.act(Hit::Close),
                    VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => self.go(k),
                    VK_TAB if !win::held(VK_CONTROL) => self.step(win::held(VK_SHIFT)),
                    VK_RETURN | VK_SPACE => if let Some(h) = self.focus.filter(|f| self.hots.iter().any(|h| h.1 == *f)) { self.act(h); },
                    VK_APPS => if let Some(Hit::Pad(n)) = self.focus { self.menu(n); },
                    VK_F10 if win::held(VK_SHIFT) => if let Some(Hit::Pad(n)) = self.focus { self.menu(n); },
                    _ => return None }
            }
            WM_CHAR => if let Some((_, f)) = &mut self.names { f.char(w.0 as u32); self.paint(); },
            EDIT => { let me = self.me; if let Some((_, f)) = &mut self.names { f.command(w.0, me); } self.paint(); }
            WM_DROPFILES => unsafe { let d = HDROP(w.0 as _); let l = (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])) }).collect(); DragFinish(d); self.add(l); },
            // w 1: for good
            WM_CLOSE => {
                self.named(true);
                self.write();
                if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|b| b.size = Some(s)); }
                if w.0 != 1 && cfg().board.stays && !crate::DRY {
                    win::hide(self.me);
                    self.beat();
                    self.away = true;
                    self.sign();
                    notice::show(Notice { sign: "\u{E767}", title: "hBoard stays".into(), text: self.words(), good: true, open: None }, win::screen_of(self.me));
                    if self.engine.playing().is_empty() { self.sounds.clear(); }
                    crate::trim();
                    return DONE;
                }
                for n in 0..self.keys { Key::release(self.me, 100 + n as i32 * 4); }
                return None;
            }
            WM_DESTROY => { icon::gone(self.me); if !crate::DRY { unsafe { PostQuitMessage(0) } } }
            _ if m == self.again && m != 0 && self.away => self.sign(),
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
            for (w, hh, b) in [(600, 560, full(23)), (600, 492, full(5)), (860, 560, Board::default()), (1700, 900, full(40)), (860, 620, Board { others: None, ..full(3) })] {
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
        let d = std::env::temp_dir().join(format!("hyper-sounds-{}", std::process::id()));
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
    /// A microphone that is the other end of the cable would go round and round, louder each time
    #[test]
    fn no_cable_into_itself() {
        let d = |id: &str, name: &str, main| Device { id: id.into(), name: name.into(), main };
        let (cable, ear) = (d("a", "CABLE Input (VB-Audio Virtual Cable)", false), d("b", "Speakers (USB Headset)", true));
        assert!(howls(&cable, &d("c", "CABLE Output (VB-Audio Virtual Cable)", false)) && !howls(&cable, &d("c", "Microphone (USB Headset)", true)));
        assert!(!howls(&ear, &d("c", "Microphone (USB Headset)", true)), "a headset has both and is no cable");
        monkey::apart("boardhowl");
        monkey::furnish(true, "dark");
        set(Board { others: Some("a".into()), mic: true, ..full(3) });
        let h = made(1.0).unwrap();
        with(h, |v| {
            v.outs = vec![cable.clone(), ear];
            // The one Windows uses is the cable
            v.ins = vec![d("c", "CABLE Output (VB-Audio Virtual Cable)", true), d("e", "Microphone (USB Headset)", false)];
            assert!(v.howls("") && v.howls("c") && !v.howls("e") && !v.howls("gone"));
            v.toast = None;
            v.taps();
            assert!(v.toast.as_ref().is_some_and(|t| t.contains("howl")));
            assert!(v.words().contains("your microphone goes along"));
        });
        win::close(h);
    }
    #[test]
    fn works_without_a_mouse() {
        monkey::apart("boardkeys");
        monkey::furnish(true, "dark");
        set(Board { others: None, hear: false, ..full(7) });
        let h = made(1.0).unwrap();
        with(h, |v| {
            let wide = v.lay(7).iter().take_while(|r| r.y == 4.0).count();
            for (k, want) in [(VK_DOWN, 0), (VK_RIGHT, 1), (VK_DOWN, 1 + wide), (VK_UP, 1), (VK_LEFT, 0), (VK_LEFT, 0), (VK_UP, 0)] { v.go(k); assert_eq!(v.focus, Some(Hit::Pad(want)), "{k:?}"); }
            for _ in 0..20 { v.go(VK_RIGHT); }
            assert_eq!(v.focus, Some(Hit::Add), "the last one adds more");
            // Tab goes through everything once and comes round, also through what cannot be seen yet
            let mut seen = vec![];
            v.focus = None;
            for _ in 0..40 { v.step(false); let f = v.focus.unwrap(); if seen.contains(&f) { break; } assert!(v.hots.iter().any(|h| h.1 == f), "{f:?} cannot be seen"); seen.push(f); }
            assert!((0..7).all(|n| seen.contains(&Hit::Pad(n))) && [Hit::Add, Hit::Device(0), Hit::Device(1), Hit::HushKey, Hit::Stays].iter().all(|h| seen.contains(h)), "{seen:?}");
            v.focus = Some(Hit::Slide(1));
            let was = cfg().board.loud[1];
            v.go(VK_RIGHT);
            assert_eq!(cfg().board.loud[1], was + 5);
            v.focus = Some(Hit::Pad(2));
            v.toast = None;
            v.message(WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
            assert!(v.toast.as_ref().is_some_and(|t| t.contains("Nobody would hear it")));
            // Sliders are written down once, and nothing is drawn that looks the same
            v.slide(1, v.w);
            assert!(v.loose && cfg().board.loud[1] == 150);
            v.message(WM_TIMER, WPARAM(KEEP), LPARAM(0));
            assert!(!v.loose && cfg().board.loud[1] == 150);
            v.moved();
            assert!(!v.moved());
            v.plays = vec![(1, 0.5)];
            assert!(v.moved() && !v.moved());
            v.pick(1);
            v.chosen(1, VK_NUMPAD5);
            assert!(cfg().board.sounds[0].key == "Num 5" && v.toast.as_ref().is_some_and(|t| t.contains("writes nothing")));
        });
        win::close(h);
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
