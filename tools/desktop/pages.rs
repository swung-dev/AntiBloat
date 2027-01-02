//! Panel of the Linux template with pages: Home, System, Music, Mixer, Call, Mullvad, Quick.
pub(super) mod live;
mod stage;
use super::{REDRAW, bar, hang, media, menu, sh};
use crate::{config::cfg, sys::{self, audio::{self, Voice}, bridge, hardware::{self, Hardware}, hear, media::Do, spicetify}, ui::{Glide, Theme, draw::*, theme, win::{self, DONE, Screen, View}}};
use std::{rc::Rc, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::Instant};
use windows::{Win32::{Foundation::*, Storage::FileSystem::GetDiskFreeSpaceExW, System::SystemInformation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::w};

const W: f32 = 740.0;
const H: f32 = 404.0;
/// Margin for the concave corners and the shadow
const SIDE: f32 = 20.0;
fn measure(k: f32) -> (i32, i32) { (((W + 2.0 * SIDE) * k) as i32, ((H + SIDE) * k) as i32) }
const HARD: u32 = win::APP + 60;
const BEAT: usize = 1;
pub(super) const MIXED: u32 = win::APP + 61; // w: Box<Mixer>, or nothing: look again
const METER: usize = 2;
const AGAIN: usize = 4; // the keyboard back from Discord
const VERSE: usize = 3; // the next line of the words
const TABS: [(&str, &str); 8] = [("\u{E80F}", "Home"), ("\u{E950}", "System"), ("\u{E8D6}", "Music"), ("\u{E9E9}", "Mixer"), ("\u{E717}", "Call"), ("\u{E72E}", "Mullvad"), ("\u{E945}", "Quick"), ("\u{E713}", "Settings")];
const SYSTEM: usize = 1;
const MUSIC: usize = 2;
const MIXER: usize = 3;
const CALL: usize = 4;
const VPNS: usize = 5;
const QUICKS: usize = 6;
const SETTINGS: usize = 7;
/// Visible tabs. Mullvad only if it is installed and enabled.
fn tabs() -> Vec<usize> { let vpn = cfg().on("mullvad") && sys::mullvad::now().is_some(); (0..TABS.len()).filter(|n| *n != VPNS || vpn).collect() }
fn place(tab: usize) -> f32 { tabs().iter().position(|t| *t == tab).unwrap_or(0) as f32 }
const FIND: Rect = Rect { x: 322.0, y: 68.0, w: 386.0, h: 32.0 };
const LIST: Rect = Rect { x: 312.0, y: 108.0, w: 406.0, h: 214.0 };
const LIGHTS: u32 = win::APP + 67; // w: Box<Vec<Light>>
/// Tiles of the Quick page: id, icon, name, URI. The first twelve are the default.
const QUICK: &[(&str, &str, &str, &str)] = &[
    ("downloads", "\u{E896}", "Downloads", "shell:Downloads"), ("documents", "\u{E8A5}", "Documents", "shell:Personal"), ("pictures", "\u{EB9F}", "Pictures", "shell:My Pictures"), ("videos", "\u{E714}", "Videos", "shell:My Video"),
    ("capture", "\u{F406}", "Screenshot", ""), ("color", "\u{EF3C}", "Pick a colour", ""), ("overview", "\u{E7C4}", "Overview", ""), ("tasks", "\u{E9D9}", "Task Manager", ""),
    ("theme", "\u{E793}", "Dark or light", ""), ("awake", "\u{E706}", "Keep awake", ""), ("display", "\u{E7F4}", "Display", "ms-settings:display"), ("lock", "\u{E72E}", "Lock", ""),
    ("note", "\u{E70B}", "Quick note", ""), ("words", "\u{E8C1}", "Text on screen", ""), ("film", "\u{E714}", "Record screen", ""), ("ruler", "\u{E759}", "Measure", ""), ("wall", "\u{E91B}", "Next wallpaper", ""), ("bin", "\u{E74D}", "Empty Recycle Bin", ""), ("timer", "\u{E916}", "Timer, 10 min", ""), ("mic", "\u{E720}", "Microphone", ""), ("shelf", "\u{E8F1}", "Shelf", ""), ("vpn", "\u{E72E}", "Mullvad", ""), ("icons", "\u{E8FC}", "Desktop icons", ""), ("screen", "\u{E708}", "Screen off", ""), ("files", "\u{E8B7}", "Files", ""), ("settings", "\u{E713}", "Hyper-Suite", ""), ("clip", "\u{E714}", "hClip", ""), ("term", "\u{E756}", "hTerm", ""), ("board", "\u{E8D6}", "hBoard", ""), ("web", "\u{E774}", "hBrowser", ""), ("cord", "\u{E8BD}", "hCord", ""), ("music", "\u{E8D6}", "hMusic", ""), ("record", "\u{E7C8}", "Record", ""), ("wifi", "\u{E701}", "Network", "ms-availablenetworks:"), ("bluetooth", "\u{E702}", "Bluetooth", "ms-settings:bluetooth"), ("sound", "\u{E767}", "Sound", "ms-settings:sound"),
];
const TILES: usize = 12;
type Tile = &'static (&'static str, &'static str, &'static str, &'static str);
fn tiles() -> Vec<Tile> { let c = cfg(); (0..TILES).map(|n| c.quick.get(n).and_then(|id| QUICK.iter().find(|q| q.0 == id)).unwrap_or(&QUICK[n])).collect() }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Tab(usize), Close, Month(i32), Today, Tasks, Windows, Back, Play, Next, Shuffle, Repeat, Seek, Volume, Mute, Quick(usize), Level(usize), Hush(usize), /** Input device */ Device(bool), Sound, /** Window handle of the call */ Mic(isize), Deaf(isize), Leave(isize), Person(isize, usize), /** Join the call view */ Show(isize), Like, /** 1 lyrics, 2 queue */ Side(u8), Connect, Other, /** Full page view */ Large, /** Monitor index */ Light(usize), Word(usize), Next2(usize), Spice }

struct Pages {
    me: HWND, screen: Screen, surface: Surface, blind: hang::Blind, places: super::vpn::Places, shown: Glide, open: bool, tab: usize, dot: Glide, entered: Instant, side: f32, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, focus: Option<usize>, drag: Option<(Hit, f32)>, month: i32, closed: Option<Instant>,
    cpu: Glide, gpu: Glide, ram: Glide, history: Vec<f32>, stepped: Instant, hard: Option<Hardware>, watch: Option<Arc<AtomicBool>>, name: String, voices: Vec<Voice>, player: String, level: Option<(f32, bool)>, cover: Option<Rc<Image>>, before: Option<Rc<Image>>, turned: Instant,
    mixer: Option<live::Mixer>, /** Smoothed peak levels */ loud: Vec<f32>, down: Glide, side_view: u8, /** Current lyric line, and its scroll animation */ line: Option<usize>, lift: Glide, spice: spicetify::State, step: (Option<&'static str>, Option<Result<(), String>>), looked: Instant, /** Scroll position per call */ rolls: [Glide; live::COLUMNS], /** Time of the last click on a Discord button */ pressed: Option<Instant>,
    lights: Vec<sys::bright::Light>, ear: Option<hear::Ear>, show: hear::Show, /** Background below the visualiser */ ground: Surface, large: bool, danced: Instant, /** Slide animation is done */ placed: bool, /** The page before, while it slides out */ old: Option<Image>, over: Glide,
}

pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    let mut style = win::floating("Hyper.Panel");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Panel";
    let (h, v) = win::open(fresh(screen), style)?;
    v.borrow_mut().me = h;
    Ok(h)
}
/// For previews: the Music page without a window
pub(super) fn picture(screen: Screen) -> Option<(Surface, POINT)> {
    let mut p = fresh(screen);
    let long_ago = Instant::now().checked_sub(std::time::Duration::from_secs(5))?;
    (p.tab, p.dot, p.entered, p.turned, p.shown, p.level, p.cover) = (MUSIC, Glide::at(MUSIC as f32), long_ago, long_ago, Glide::at(1.0), Some((0.6, false)), sh(|s| s.cover.clone()));
    let (w, h) = measure(screen.scale);
    p.surface.size(w, h);
    p.show.bars = (0..62).map(|i| { let x = i as f32 / 62.0; ((x * 9.0).sin() * 0.25 + (x * 31.0).sin() * 0.2 + 0.5) * (1.1 - x * 0.75) }).collect();
    p.paint();
    let at = p.stands();
    let left = at.x + (SIDE * screen.scale).round() as i32;
    hang::tell(HWND::default(), hang::edge(&screen).map(|_| (left, left + (W * screen.scale).round() as i32)));
    Some((p.surface, at))
}
fn fresh(screen: Screen) -> Pages {
    let (n, z) = (Instant::now(), Glide::at(0.0));
    Pages { old: None, over: Glide::at(1.0), me: HWND::default(), screen, surface: Surface::default(), blind: Default::default(), places: super::vpn::Places::new(LIST.h), shown: z, open: false, tab: 1, dot: Glide::at(1.0), entered: n, side: 0.0, hots: vec![], hover: None, focus: None, drag: None, month: 0, closed: None, cpu: z, gpu: z, ram: z, history: vec![], stepped: n, hard: None, watch: None, name: hardware::processor(), voices: vec![], player: String::new(), level: None, cover: None, before: None, turned: n, mixer: None, loud: vec![], down: z, side_view: 0, line: None, lift: z, spice: spicetify::State::None, step: (None, None), looked: n, rolls: [z; live::COLUMNS], pressed: None, lights: vec![], ear: None, show: hear::Show::default(), ground: Surface::default(), large: false, danced: n, placed: false }
}
fn ms_since(t: Instant) -> f32 { t.elapsed().as_secs_f32() * 1000.0 }
/// Ease out
fn part(at: f32, full: f32) -> f32 { let m = crate::ui::ms(full); if m <= 0.0 { 1.0 } else { 1.0 - (1.0 - (at / m).clamp(0.0, 1.0)).powi(3) } }
fn bx(l: f32, t: f32, r: f32, b: f32) -> Rect { rect(l, t, r - l, b - t) }
fn semi(s: f32) -> Font { Font(Face::Text, s, 600) }
fn mono(s: f32) -> Font { Font(Face::Mono, s, 400) }
fn clock(s: f64) -> String { let a = s as u32; if a >= 3600 { format!("{}:{:02}:{:02}", a / 3600, a / 60 % 60, a % 60) } else { format!("{}:{:02}", a / 60, a % 60) } }
fn speed(b: f64) -> String { if b >= 1048576.0 { format!("{:.1} MB/s", b / 1048576.0) } else { format!("{:.0} KB/s", b / 1024.0) } }

struct Kit<'a> { c: &'a Canvas<'a>, t: Theme, p: &'a Pages, hots: std::cell::RefCell<Vec<(Rect, Hit)>> }
impl Kit<'_> {
    fn round(&self, k: f32) -> f32 { k * self.t.corner / 14.0 }
    /// Staggered entrance
    fn arrive(&self, n: usize, f: impl FnOnce()) {
        // Follows the panel down, or the page sideways
        let p = part(ms_since(self.p.entered) - n as f32 * crate::ui::ms(24.0), 460.0);
        if self.p.side != 0.0 { return self.c.moved(44.0 * self.p.side * (1.0 - p), 0.0, f); }
        self.c.fade.set(part(ms_since(self.p.entered) - n as f32 * crate::ui::ms(12.0), 240.0));
        self.c.moved(0.0, -16.0 * (1.0 - p), f);
        self.c.fade.set(1.0);
    }
    fn card(&self, r: Rect) {
        let (i, a) = if self.t.dark { (0xFFFFFF, 0.22) } else { (0x000000, 0.12) };
        self.c.round(r, self.round(18.0), self.t.card);
        self.c.lit(r, self.round(18.0), &[(0.0, Color(i, a)), (1.0, Color(i, 0.05))]);
    }
    fn press(&self, r: Rect, id: Hit, radius: f32, rest: Option<Color>) -> bool {
        let hot = self.p.hover == Some(id);
        if hot { self.c.round(r, radius, self.t.over()) } else if let Some(c) = rest { self.c.round(r, radius, c) }
        if self.p.focus == Some(self.hots.borrow().len()) { self.c.edge(r.inset(-2.0), radius + 2.0, self.t.strong, 1.5); }
        self.hots.borrow_mut().push((r, id));
        hot
    }
    fn button(&self, x: f32, y: f32, size: f32, s: &str, id: Hit, glyph: f32) { let r = rect(x - size / 2.0, y - size / 2.0, size, size); let hot = self.press(r, id, size / 2.0, None); self.c.glyph(s, r, glyph * self.t.give(hot), self.t.text); }
    fn say(&self, s: &str, r: Rect, f: Font, c: Color, a: Align) { self.c.text(s, r, f, c, a) }
    fn ring(&self, x: f32, y: f32, v: Option<f32>, n: usize) {
        let shown = v.unwrap_or(0.0).clamp(0.0, 1.0) * part(ms_since(self.p.entered) - n as f32 * crate::ui::ms(45.0), 850.0);
        let none = Color(0, 0.0);
        self.c.ring(x, y, 42.0, 0.0, 8.0, self.t.raised, none);
        if v.is_some() { self.c.ring(x, y, 42.0, shown, 15.0, none, self.t.ring.a(0.22)); self.c.ring(x, y, 42.0, shown, 8.0, none, self.t.ring); }
        self.say(&v.map_or("–".into(), |_| bar::percent(shown)), bx(x - 44.0, y - 18.0, x + 44.0, y + 18.0), semi(21.0), self.t.strong, Align::Center);
    }
    fn pill(&self, x: f32, s: &str, name: &str, id: Hit) { let w = width(name, text(13.0)).ceil() + 52.0; self.press(rect(x, 351.0, w, 32.0), id, self.round(16.0), Some(self.t.fold)); self.c.glyph(s, rect(x + 12.0, 351.0, 18.0, 32.0), 13.0, self.t.text); self.say(name, rect(x + 37.0, 351.0, w - 37.0, 32.0), text(13.0), self.t.text, Align::Left); }
    fn track(&self, r: Rect, v: f32, id: Hit, c: Color, can: bool) {
        let on = can && (self.p.hover == Some(id) || self.p.drag.is_some_and(|d| d.0 == id));
        let (y, k, x) = (r.y + r.h / 2.0, if on { 3.0 } else { 2.0 }, r.w * v.clamp(0.0, 1.0));
        self.c.round(rect(r.x, y - k, r.w, 2.0 * k), k, self.t.raised);
        if x > 1.0 { self.c.round(rect(r.x, y - k, x, 2.0 * k), k, c); }
        if on { self.c.round(rect(r.x + x - 6.0, y - 6.0, 12.0, 12.0), 6.0, self.t.strong); }
        if can { self.hots.borrow_mut().push((r, id)); }
    }
}

impl Pages {
    fn begin(&mut self) {
        self.open = true;
        // The numbers come every second now
        win::post(sh(|s| s.hub), WM_TIMER, super::TICK, 0);
        self.screen = win::screen_at(win::pointer());
        let (w, h) = measure(self.screen.scale);
        self.surface.size(w, h);
        (self.month, self.hover, self.focus, self.side, self.entered) = (0, None, None, 0.0, Instant::now());
        if !tabs().contains(&self.tab) { self.tab = SYSTEM; }
        self.dot.jump(place(self.tab));
        self.enter();
        self.step();
        (self.placed, self.large) = (false, false);
        (self.old, self.over) = (None, Glide::at(1.0));
        self.shown.slide(1.0, hang::out(H));
        self.paint();
        unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); }
        hang::below_bar(self.me);
        win::focus(self.me);
        super::tell_all(super::REDRAW); // the bar comes along, also over a film
        win::timer(self.me, BEAT, 1000);
        win::animate(self.me);
    }
    fn end(&mut self) { if self.open { self.open = false; self.closed = Some(Instant::now()); self.leave(); win::stop(self.me, BEAT); self.placed = false; self.shown.slide(0.0, hang::back(H)); win::animate(self.me); } }
    /// Starts what the page needs, `leave` stops it
    fn enter(&mut self) {
        self.down.jump(0.0);
        self.rolls = [Glide::at(0.0); live::COLUMNS];
        if self.tab == SYSTEM { self.watch = Some(hardware::watch(self.me, HARD)); }
        if self.tab == MIXER { live::collect(self.me, MIXED); self.looked = Instant::now(); win::timer(self.me, METER, 50); }
        if self.tab == QUICKS && !crate::DRY { let me = self.me.0 as isize; std::thread::spawn(move || win::post(HWND(me as _), LIGHTS, Box::into_raw(Box::new(sys::bright::all())) as usize, 0)); }
        if self.tab == CALL { super::calls(true, true); }
        if self.tab == VPNS { self.places = super::vpn::Places::new(LIST.h); self.places.begin(self.me); crate::ui::field::Field::beat(self.me, true); }
        if self.tab == MUSIC {
            (self.spice, self.step, self.line) = (spicetify::state(), spicetify::step(), None);
            bridge::words(self.side_view == 1); self.sound(); (self.cover, self.before) = (sh(|s| s.cover.clone()), None); }
        self.tune();
    }
    fn leave(&mut self) {
        win::stop(self.me, METER);
        win::stop(self.me, VERSE);
        crate::ui::field::Field::beat(self.me, false);
        self.mixer = None;
        self.loud.clear();
        self.ear = None;
        self.show.bars.clear();
        bridge::words(false);
        if self.tab == CALL { super::calls(false, false); }
        if let Some(w) = self.watch.take() { w.store(false, SeqCst); } self.voices.clear(); self.player.clear(); }
    fn sound(&mut self) {
        let p = sh(|s| s.song.player.clone());
        if p != self.player || self.voices.is_empty() { self.voices = audio::voices(&p); self.player = p; }
        self.level = self.loudness();
    }
    /// Spotify's own volume through the extension, `None` without it
    fn own_volume(&self) -> Option<(f32, bool)> { if self.player == "Spotify" { bridge::now().volume } else { None } }
    fn loudness(&self) -> Option<(f32, bool)> { self.own_volume().or_else(|| audio::player_level(&self.voices)) }
    fn louder(&mut self, to: f32) { let to = to.clamp(0.0, 1.0); if self.own_volume().is_some() { bridge::volume(to); } else { audio::player_set(&self.voices, to); } self.level = Some((to, false)); }
    fn go(&mut self, tab: usize) {
        if tab == SETTINGS { self.end(); return sys::ourselves("--settings"); }
        if tab == self.tab { return; }
        if self.surface.w > 0 && crate::ui::ms(1.0) > 0.0 {
            let (mut s, t) = (Surface::default(), theme());
            s.size(self.surface.w, self.surface.h);
            s.draw(self.screen.scale, |c| c.moved(SIDE, 0.0, || self.page(&Kit { c, t, p: self, hots: Default::default() }, &mut vec![])));
            self.old = Some(Image::new(s.w as u32, s.h as u32, s.pixels()));
            self.over.jump(0.0);
            self.over.slide(1.0, 520.0);
        }
        self.leave();
        self.side = if tab > self.tab { 1.0 } else { -1.0 };
        (self.tab, self.entered, self.hover) = (tab, Instant::now(), None);
        self.dot.slide(place(tab), 480.0);
        self.enter();
        self.paint();
        win::animate(self.me);
    }
    /// Skips the settings, which are a separate window
    fn next_to(&mut self, by: isize) { let l = tabs(); let at = l.iter().position(|t| *t == self.tab).unwrap_or(0) as isize + by; if let Some(t) = usize::try_from(at).ok().and_then(|n| l.get(n)).filter(|t| **t != SETTINGS) { self.go(*t); } }
    fn step(&mut self) {
        let l = sh(|s| s.load);
        self.cpu.go(l.cpu, 320.0);
        self.ram.go(l.ram, 320.0);
        if let Some(g) = self.hard.and_then(|h| h.gpu).or(l.gpu) { self.gpu.go(g, 320.0); }
        self.stepped = Instant::now();
    }
    fn moving(&self) -> bool { ms_since(self.entered) < 1100.0 || self.over.moving() || self.dot.moving() || self.tab == SYSTEM && (self.cpu.moving() || self.gpu.moving() || self.ram.moving() || ms_since(self.stepped) < 330.0) || ms_since(self.turned) < 500.0 || self.down.moving() || self.rolls.iter().any(|r| r.moving()) || self.lift.moving() || self.tab == VPNS && self.places.moving() }

    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme();
        let (mut hots, mut places) = (vec![], vec![]);
        self.surface.at.set(Some(self.stands()));
        let at = self.stands();
        // Below a bar in pieces it floats
        let floats = hang::edge(&self.screen).is_none() && cfg().on("bar") && cfg().get("bar_edge") == "top";
        let round = 24.0 * t.corner / 14.0;
        self.surface.draw(self.screen.scale, |c| { if floats { let r = rect(SIDE, 4.0, W, H - 4.0); c.shadow(r, round, 16.0, t.shade(0.45)); t.ground(c, r, round); t.edge(c, r, round); } else { hang::body(c, &t, rect(SIDE, 0.0, W, H), round, &self.screen, at.x); } c.moved(SIDE, 0.0, || {
            let k = Kit { c, t, p: self, hots: Default::default() };
            c.round(bx(18.0, 13.0, 46.0, 41.0), k.round(9.0), t.mark());
            c.glyph(TABS[self.tab].0, bx(18.0, 13.0, 46.0, 41.0), 14.0, t.back.a(1.0));
            let title = width(TABS[self.tab].1, semi(15.0)).ceil();
            k.say(TABS[self.tab].1, bx(56.0, 13.0, 62.0 + title, 41.0), semi(15.0), t.strong, Align::Left);
            c.fill(rect(70.0 + title, 19.0, 1.0, 16.0), t.raised);
            k.say(&bar::date_text(w!("dddd, d MMM")), bx(84.0 + title, 13.0, 420.0, 41.0), text(13.0), t.ash, Align::Left);
            // The old page leaves on one side while the new one comes from the other
            c.clipped(bx(0.0, 46.0, W, H - 1.0), || match self.old.as_ref().filter(|_| self.over.moving()) {
                Some(old) => {
                    let (s, k2) = (self.over.now(), self.screen.scale);
                    c.image(old, rect(-SIDE - self.side * W * s, 0.0, old.w as f32 / k2, old.h as f32 / k2), 0.0, 1.0);
                    c.moved(self.side * W * (1.0 - s), 0.0, || self.page(&k, &mut places));
                }
                None => self.page(&k, &mut places),
            });
            let (step, y) = (44.0, 344.0);
            let tabs = tabs();
            let wide = tabs.len() as f32 * step + 8.0;
            let left = (W - wide) / 2.0;
            c.round(rect(left, y, wide, 46.0), k.round(23.0), t.fold);
            let at = |n: f32| left + 4.0 + step / 2.0 + step * n;
            for (n, tab) in tabs.iter().enumerate() { k.press(rect(at(n as f32) - 18.0, y + 5.0, 36.0, 36.0), Hit::Tab(*tab), k.round(18.0), None); }
            let dot = at(self.dot.now());
            c.round(rect(dot - 18.0, y + 5.0, 36.0, 36.0), k.round(18.0), t.accent);
            for (n, tab) in tabs.iter().enumerate() { let x = at(n as f32); c.glyph(TABS[*tab].0, rect(x - 18.0, y + 5.0, 36.0, 36.0), 15.0, if (x - dot).abs() < 16.0 { t.on_accent } else { t.text }); }
            // Signs alone say little
            if let Some(Hit::Tab(t)) = self.hover && let Some(n) = tabs.iter().position(|x| *x == t) { super::dock::chip(c, TABS[t].1, at(n as f32), y - 4.0, W, 1.0); }
            k.button(W - 36.0, 27.0, 30.0, "\u{E8BB}", Hit::Close, 10.0);
            hots = k.hots.take();
        }); });
        self.hots = hots;
        self.places.take_hots(places);
        self.set();
        self.put();
    }

    fn page(&self, k: &Kit, places: &mut Vec<(Rect, super::vpn::Hit)>) {
        match self.tab { 0 => self.home(k), SYSTEM => self.system(k), MUSIC => self.music(k), MIXER => self.mix(k), CALL => self.call(k), VPNS => self.vpn(k, places), _ => self.quick(k) }
    }
    fn home(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        k.arrive(0, || {
            k.card(bx(20.0, 56.0, 376.0, 330.0));
            let s = bar::time_text(false);
            let (time, half) = s.split_once(' ').unwrap_or((&s, ""));
            k.say(time, bx(20.0, 118.0, 376.0, 206.0), mono(78.0), t.strong, Align::Center);
            if !half.is_empty() { k.say(half, bx(300.0, 70.0, 358.0, 92.0), text(14.0), t.ash, Align::Right); }
            k.say(&bar::date_text(w!("dddd")), bx(20.0, 214.0, 376.0, 240.0), semi(18.0), t.text, Align::Center);
            k.say(&bar::date_text(w!("d MMMM yyyy")), bx(20.0, 240.0, 376.0, 264.0), text(14.0), t.ash, Align::Center);
        });
        k.arrive(1, || {
            k.card(bx(386.0, 56.0, 720.0, 330.0));
            let now = unsafe { GetLocalTime() };
            let n = now.wYear as i32 * 12 + now.wMonth as i32 - 1 + self.month;
            let (year, m) = (n.div_euclid(12), n.rem_euclid(12) + 1);
            let (left, cell, top, row) = (406.0, 42.0, 70.0, 32.0);
            k.hots.borrow_mut().push((rect(left, top, 170.0, 24.0), Hit::Today));
            k.say(&format!("{} {year}", super::panel::MONTHS[m as usize - 1]), rect(left + 10.0, top, 170.0, 24.0), semi(14.0), t.strong, Align::Left);
            k.button(left + 7.0 * cell - 50.0, top + 12.0, 26.0, "\u{E76B}", Hit::Month(-1), 10.0);
            k.button(left + 7.0 * cell - 18.0, top + 12.0, 26.0, "\u{E76C}", Hit::Month(1), 10.0);
            let start = super::panel::first_day() as i32; // 0 is Monday
            for i in 0..7 { k.say(["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"][((start + i) % 7) as usize], rect(left + i as f32 * cell, top + 32.0, cell, 20.0), text(12.0), t.ash, Align::Center); }
            let (first, days) = super::panel::month(year, m);
            let skip = (first + 6 - start).rem_euclid(7);
            for d in 1..=days {
                let i = skip + d - 1;
                let (x, y) = (left + (i % 7) as f32 * cell, top + 56.0 + (i / 7) as f32 * row);
                let today = self.month == 0 && d == now.wDay as i32;
                if today { c.round(rect(x + 7.0, y + 2.0, cell - 14.0, row - 4.0), k.round(14.0), t.accent); }
                k.say(&d.to_string(), rect(x, y, cell, row), if today { semi(12.5) } else { text(12.5) }, if today { t.on_accent } else { t.text }, Align::Center);
            }
        });
    }

    fn system(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let gb = 1073741824.0;
        let l = sh(|s| s.load);
        let since = ms_since(self.entered);
        k.arrive(0, || {
            k.card(bx(20.0, 56.0, 388.0, 226.0));
            k.say("Processor", bx(38.0, 68.0, 200.0, 88.0), semi(13.0), t.text, Align::Left);
            k.say(&self.name, bx(180.0, 68.0, 370.0, 88.0), text(12.0), t.ash, Align::Right);
            k.say(&bar::percent(self.cpu.now() * part(since, 850.0)), bx(36.0, 90.0, 240.0, 142.0), mono(42.0), t.strong, Align::Left);
            // Scrolls with every new sample
            let r = bx(21.0, 128.0, 387.0, 217.0);
            let n = self.history.len();
            let top = self.history.iter().fold(0.3f32, |a, v| a.max(v * 1.1));
            let step = r.w / 59.0;
            let shift = (1.0 - part(ms_since(self.stepped), 320.0)) * step;
            let p: Vec<(f32, f32)> = self.history.iter().enumerate().map(|(i, v)| (r.right() - (n - 1 - i) as f32 * step + shift, r.bottom() - 3.0 - v / top * (r.h - 8.0))).collect();
            c.clipped(Rect { w: r.w * part(since, 1000.0), ..r }, || c.graph(&p, r.bottom(), t.ring));
        });
        k.arrive(1, || {
            k.card(bx(398.0, 56.0, 554.0, 226.0));
            let known = self.hard.and_then(|h| h.gpu).or(l.gpu).is_some();
            k.ring(476.0, 116.0, known.then(|| self.gpu.now()), 1);
            k.say("Graphics", bx(402.0, 172.0, 550.0, 192.0), semi(13.0), t.text, Align::Center);
            let heat = self.hard.map_or(0, |h| h.heat);
            k.say(&if heat > 0 { format!("{heat} °C") } else if known { "3D load".into() } else { "No data".into() }, bx(402.0, 192.0, 550.0, 212.0), text(12.0), t.ash, Align::Center);
        });
        k.arrive(2, || {
            k.card(bx(564.0, 56.0, 720.0, 226.0));
            k.ring(642.0, 116.0, Some(self.ram.now()), 2);
            k.say("Memory", bx(568.0, 172.0, 716.0, 192.0), semi(13.0), t.text, Align::Center);
            k.say(&format!("{:.1} of {:.0} GB", l.used as f64 / gb, (l.total as f64 / gb).ceil()), bx(568.0, 192.0, 716.0, 212.0), text(12.0), t.ash, Align::Center);
        });
        k.arrive(3, || {
            k.card(bx(20.0, 236.0, 268.0, 326.0));
            let drive = std::env::var("SystemDrive").unwrap_or("C:".into());
            let (mut free, mut all) = (0u64, 0u64);
            unsafe { let _ = GetDiskFreeSpaceExW(&hs(&format!("{drive}\\")), None, Some(&mut all), Some(&mut free)); }
            k.say(&format!("Disk {}", drive.trim_end_matches(':')), bx(38.0, 250.0, 160.0, 270.0), semi(13.0), t.text, Align::Left);
            k.say(&format!("{:.0} GB free", free as f64 / gb), bx(130.0, 250.0, 250.0, 270.0), text(12.0), t.ash, Align::Right);
            c.round(bx(38.0, 288.0, 250.0, 296.0), 4.0, t.raised);
            let used = if all > 0 { 1.0 - free as f32 / all as f32 } else { 0.0 };
            c.round(rect(38.0, 288.0, (212.0 * used * part(since - 135.0, 850.0)).max(8.0), 8.0), 4.0, t.ring);
        });
        k.arrive(4, || {
            k.card(bx(278.0, 236.0, 526.0, 326.0));
            let h = self.hard.unwrap_or_default();
            k.say("Network", bx(296.0, 250.0, 420.0, 270.0), semi(13.0), t.text, Align::Left);
            c.text("\u{E74B}", bx(296.0, 282.0, 312.0, 304.0), icon(12.0), t.ring, Align::Left);
            k.say(&speed(h.down), bx(317.0, 281.0, 410.0, 303.0), text(14.0), t.strong, Align::Left);
            c.text("\u{E74A}", bx(412.0, 282.0, 428.0, 304.0), icon(12.0), t.ash, Align::Left);
            k.say(&speed(h.up), bx(433.0, 281.0, 524.0, 303.0), text(14.0), t.strong, Align::Left);
        });
        k.arrive(5, || {
            k.card(bx(536.0, 236.0, 720.0, 326.0));
            k.say("Running for", bx(554.0, 250.0, 710.0, 270.0), semi(13.0), t.text, Align::Left);
            let m = crate::debloat::measure::uptime();
            k.say(&if m >= 1440 { format!("{}d {}h {}m", m / 1440, m / 60 % 24, m % 60) } else { format!("{}h {}m", m / 60, m % 60) }, bx(554.0, 278.0, 716.0, 306.0), mono(19.0), t.strong, Align::Left);
        });
        k.arrive(6, || { k.pill(20.0, "\u{E9D9}", "Task Manager", Hit::Tasks); k.pill(720.0 - width("Windows Settings", text(13.0)).ceil() - 52.0, "\u{E713}", "Windows Settings", Hit::Windows); });
    }

    fn volume(&self, k: &Kit, color: Color) {
        k.arrive(3, || {
            let v = match self.drag { Some((Hit::Volume, v)) => v, _ => self.level.map_or(0.0, |l| if l.1 { 0.0 } else { l.0 }) };
            k.button(585.0, 367.0, 30.0, bar::sound_sign(Some((v, v <= 0.0))), Hit::Mute, 14.0);
            k.track(bx(608.0, 355.0, 712.0, 379.0), v, Hit::Volume, color, true);
        });
    }
    fn music(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let song = sh(|s| s.song.clone());
        if song.title.is_empty() {
            k.arrive(0, || {
                k.card(bx(20.0, 56.0, 720.0, 330.0));
                c.glyph("\u{E8D6}", bx(0.0, 124.0, W, 172.0), 34.0, t.ash);
                k.say("Nothing is playing", bx(0.0, 180.0, W, 208.0), semi(17.0), t.text, Align::Center);
                k.say("Start a song or video and it shows up here", bx(0.0, 208.0, W, 230.0), text(13.0), t.ash, Align::Center);
            });
            return self.volume(k, t.ring);
        }
        let color = song.color.map_or(t.ring, |x| Color(x, 1.0));
        let shows = stage::form();
        if self.large && shows.is_some() { return self.whole_page(k, &song, color); }
        let turn = part(ms_since(self.turned), 500.0);
        k.arrive(0, || {
            let r = bx(20.0, 56.0, 294.0, 330.0);
            k.card(r);
            if shows == Some(stage::Form::Ring) { let (x, y, w) = (r.x + r.w / 2.0, r.y + r.h / 2.0, stage::COVER); return self.cover_at(k, rect(x - w, y - w, 2.0 * w, 2.0 * w), w, turn); }
            if self.cover.is_none() { c.glyph("\u{E8D6}", r, 58.0, t.raised); }
            if turn < 1.0 && let Some(b) = &self.before { c.image(b, r, k.round(18.0), 1.0 - turn); }
            if let Some(i) = &self.cover { c.image(i, r, k.round(18.0), turn); c.edge(r, k.round(18.0), k.t.strong.a(0.1 * turn), 1.0); }
            if shows.is_some() { k.hots.borrow_mut().push((r, Hit::Large)); }
        });
        k.arrive(1, || {
            let r = bx(304.0, 56.0, 720.0, 330.0);
            k.card(r);
            if self.side_view > 0 && bridge::now().on && song.player == "Spotify" {
                self.extras(k, 706.0, 79.0, &song.player, color);
                k.say(&song.title, bx(326.0, 66.0, 600.0, 88.0), semi(15.5), t.strong, Align::Left);
                k.say(&song.artist, bx(326.0, 86.0, 600.0, 104.0), text(12.5), t.ash, Align::Left);
                let r = bx(326.0, 112.0, 700.0, 248.0);
                return if self.side_view == 1 { self.words(k, r, song.position(), color) } else { self.queue(k, r) };
            }
            k.say(&song.player, bx(326.0, 70.0, 460.0, 90.0), semi(12.0), color, Align::Left);
            self.extras(k, 706.0, 80.0, &song.player, color);
            // A long title gets one line if the visualiser is on
            let one = matches!(shows, Some(stage::Form::Bars | stage::Form::Wave));
            let f = if one && width(&song.title, semi(24.0)) > 374.0 { semi(19.0) } else { semi(24.0) };
            let h = if one { 32.0 } else { height(&song.title, f, 374.0).min(68.0) };
            if one { k.say(&song.title, rect(326.0, 92.0, 374.0, h), f, t.strong, Align::Left); } else { c.lines(&song.title, rect(326.0, 92.0, 374.0, 68.0), f, t.strong); }
            let by = if song.album.is_empty() || song.album == song.title { song.artist.clone() } else if song.artist.is_empty() { song.album.clone() } else { format!("{}, {}", song.artist, song.album) };
            k.say(&by, rect(326.0, 96.0 + h, 374.0, 22.0), text(14.0), t.ash, Align::Left);
        });
        let low = if self.side_view > 0 && bridge::now().on && song.player == "Spotify" { 18.0 } else { 0.0 };
        k.arrive(2, || {
            if song.length > 0.0 {
                let at = match self.drag { Some((Hit::Seek, v)) => v as f64 * song.length, _ => song.position() };
                if low > 0.0 {
                    k.track(bx(372.0, 250.0, 652.0, 274.0), (at / song.length) as f32, Hit::Seek, color, song.can_seek);
                    k.say(&clock(at), bx(320.0, 252.0, 364.0, 272.0), mono(12.0), t.ash, Align::Right);
                    k.say(&clock(song.length), bx(660.0, 252.0, 712.0, 272.0), mono(12.0), t.ash, Align::Left);
                } else {
                    k.track(bx(326.0, 200.0, 698.0, 224.0), (at / song.length) as f32, Hit::Seek, color, song.can_seek);
                    k.say(&clock(at), bx(326.0, 222.0, 420.0, 240.0), mono(12.0), t.ash, Align::Left);
                    k.say(&clock(song.length), bx(600.0, 222.0, 698.0, 240.0), mono(12.0), t.ash, Align::Right);
                }
            }
            let option = |x: f32, s: &str, id: Hit, on: Option<bool>| { let r = rect(x - 18.0, 264.0 + low, 36.0, 36.0); if on.is_some() { k.press(r, id, 18.0, None); } c.glyph(s, r, 15.0, match on { None => t.raised, Some(true) => color, _ => t.ash }); };
            option(372.0, "\u{E8B1}", Hit::Shuffle, song.shuffle);
            option(652.0, if song.repeat == Some(1) { "\u{E8ED}" } else { "\u{E8EE}" }, Hit::Repeat, song.repeat.map(|r| r != 0));
            k.button(440.0, 282.0 + low, 44.0, "\u{E892}", Hit::Back, 16.0);
            k.button(584.0, 282.0 + low, 44.0, "\u{E893}", Hit::Next, 16.0);
            let r = if low > 0.0 { bx(490.0, 278.0, 534.0, 322.0) } else { bx(484.0, 254.0, 540.0, 310.0) };
            self.play_button(k, r, song.playing);
        });
        self.volume(k, color);
    }

    fn vpn(&self, k: &Kit, places: &mut Vec<(Rect, super::vpn::Hit)>) {
        use sys::mullvad::Stand;
        let (c, t) = (k.c, k.t);
        let s = sys::mullvad::now().unwrap_or_default();
        let on = matches!(s.stand, Stand::On | Stand::Busy);
        k.arrive(0, || {
            k.card(bx(20.0, 56.0, 300.0, 330.0));
            let (x, w) = (20.0, 280.0);
            c.round(rect(x + w / 2.0 - 34.0, 80.0, 68.0, 68.0), 34.0, if s.stand == Stand::On { t.accent } else { t.fold });
            c.glyph(super::vpn::lock(s.stand), rect(x + w / 2.0 - 34.0, 80.0, 68.0, 68.0), 27.0, match s.stand { Stand::On => t.on_accent, Stand::Blocked => t.warn, _ => t.ash });
            let (title, about, bad) = self.places.words();
            k.say(&title, rect(x + 12.0, 162.0, w - 24.0, 26.0), semi(17.0), t.strong, Align::Center);
            k.say(&about, rect(x + 12.0, 188.0, w - 24.0, 20.0), text(13.0), if bad { t.warn } else { t.ash }, Align::Center);
            if s.stand == Stand::On { k.say(&s.host, rect(x + 12.0, 208.0, w - 24.0, 18.0), mono(11.5), t.ash, Align::Center); }
            let b = rect(x + 24.0, 240.0, w - 48.0, 36.0);
            let hot = k.press(b, Hit::Connect, k.round(18.0), Some(if on { t.fold } else { t.accent }));
            k.say(if on { "Disconnect" } else { "Connect" }, b, medium(13.5), if on || hot { t.strong } else { t.on_accent }, Align::Center);
            if s.stand == Stand::On { let b = rect(x + 24.0, 284.0, w - 48.0, 30.0); k.press(b, Hit::Other, k.round(15.0), None); k.say("Another server here", b, text(12.5), t.text, Align::Center); }
        });
        k.arrive(1, || { k.card(bx(310.0, 56.0, 720.0, 330.0)); self.places.draw_list(c, &t, FIND, LIST, places); });
    }

    fn quick(&self, k: &Kit) {
        let w = (W - 40.0 - 30.0) / 4.0;
        let lights = &self.lights;
        let h = if lights.is_empty() { 84.0 } else { 66.0 };
        for (i, q) in tiles().into_iter().enumerate() {
            let r = rect(20.0 + (i % 4) as f32 * (w + 10.0), 56.0 + (i / 4) as f32 * (h + 11.0), w, h);
            let lit = match q.0 { "awake" => super::timers::is_awake(), "vpn" => sys::mullvad::now().is_some_and(|v| v.stand == sys::mullvad::Stand::On), "icons" => cfg().on("desk_icons"), _ => false };
            k.arrive(i % 4 + i / 4, || {
                k.card(r);
                let hot = k.press(r, Hit::Quick(i), k.round(18.0), None);
                k.c.glyph(q.1, rect(r.x + 14.0, r.y, 34.0, h), 19.0, if hot || lit { k.t.ring } else { k.t.strong });
                k.say(q.2, rect(r.x + 54.0, r.y, w - 60.0, h), text(13.5), k.t.text, Align::Left);
            });
        }
        let lw = (700.0 - 10.0 * (lights.len().max(1) as f32 - 1.0)) / lights.len().max(1) as f32;
        for (i, l) in lights.iter().enumerate() {
            let r = rect(20.0 + i as f32 * (lw + 10.0), 288.0, lw, 42.0);
            k.arrive(4 + i, || {
                k.card(r);
                k.c.glyph("\u{E706}", rect(r.x + 8.0, r.y, 34.0, r.h), 15.0, k.t.strong);
                let v = match self.drag { Some((Hit::Light(n), v)) if n == i => v, _ => l.now };
                let name = if lights.len() > 1 { l.name.as_str() } else { "" };
                let nw = if name.is_empty() { 0.0 } else { width(name, text(12.0)).min(110.0) + 12.0 };
                k.say(name, rect(r.x + 44.0, r.y, nw, r.h), text(12.0), k.t.ash, Align::Left);
                k.track(rect(r.x + 48.0 + nw, r.y, r.w - 118.0 - nw, r.h), v, Hit::Light(i), k.t.ring, true);
                k.say(&bar::percent(v), rect(r.right() - 58.0, r.y, 46.0, r.h), medium(12.5), k.t.strong, Align::Right);
            });
        }
    }

    fn verse(&mut self) {
        if self.side_view != 1 { return; }
        let Some((_, l)) = bridge::now().words else { return };
        let (at, playing) = sh(|s| (s.song.position(), s.song.playing));
        let n = bridge::line_at(&l, at);
        if n != self.line { if self.line.is_some() && n > self.line { self.lift.jump(1.0); self.lift.go(0.0, 320.0); } self.line = n; win::animate(self.me); self.paint(); }
        if playing && let Some(next) = l.iter().find(|x| x.0 > at + 0.15) { win::timer(self.me, VERSE, ((next.0 - at - 0.12) * 1000.0).clamp(20.0, 30_000.0) as u32); }
    }
    fn put(&mut self) { let at = self.stands(); self.blind.show(&self.surface, self.me, at, self.shown.now(), rect(SIDE, 0.0, W, H), self.screen.scale); }
    fn stands(&self) -> POINT {
        let s = self.screen;
        let bar = if cfg().on("bar") && cfg().get("bar_edge") == "top" { (cfg().num("bar_height") * s.scale).round() as i32 } else { 0 };
        let top = hang::edge(&s).unwrap_or(s.all.top + bar);
        POINT { x: (s.all.left + s.all.right - self.surface.w) / 2, y: top }
    }
    fn spot(&self, l: LPARAM) -> (f32, f32) { let (x, y) = win::spot(l, self.screen.scale); (x - SIDE, y) }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = self.spot(l); self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    fn pull(&mut self, id: Hit, l: LPARAM) {
        let x = self.spot(l).0;
        if let Some((r, _)) = self.hots.iter().find(|h| h.1 == id) { self.drag = Some((id, ((x - r.x) / r.w).clamp(0.0, 1.0))); }
        if let Some((Hit::Level(n), v)) = self.drag && let Some(m) = &self.mixer { m.set(n, v); }
        if let Some((Hit::Light(n), v)) = self.drag && let Some(l) = self.lights.get_mut(n) { l.now = v; sys::bright::set(l, v); }
        if let Some((Hit::Volume, v)) = self.drag { self.louder(v); }
        self.paint();
    }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Tab(n) => return self.go(n),
            Hit::Close => return self.end(),
            Hit::Month(by) => self.month += by,
            Hit::Today => self.month = 0,
            Hit::Tasks => { self.end(); return sys::ourselves("--tasks"); }
            Hit::Windows => { self.end(); return sys::start("ms-settings:", ""); }
            Hit::Back => media(Do::Back), Hit::Next => media(Do::Next),
            // Optimistic update
            Hit::Play => { sh(|s| { s.song.at = s.song.position(); s.song.seen = Some(Instant::now()); s.song.playing ^= true; }); media(Do::Toggle); self.tune(); win::animate(self.me); }
            Hit::Shuffle => if let Some(on) = sh(|s| { let o = s.song.shuffle; s.song.shuffle = o.map(|v| !v); o }) { media(Do::Shuffle(!on)); },
            Hit::Repeat => if let Some(n) = sh(|s| { let o = s.song.repeat; s.song.repeat = o.map(next); o }) { media(Do::Repeat(next(n))); },
            Hit::Mute => { let m = self.level.is_some_and(|l| l.1); if self.own_volume().is_some() { bridge::mute(!m); } else { audio::player_mute(&self.voices, !m); } self.level = self.loudness(); }
            Hit::Quick(n) => {
                let q = tiles()[n];
                let hub = sh(|s| s.hub);
                let flip = |key: &'static str| { let to = if cfg().on(key) { "off" } else { "on" }; crate::config::change(|c| c.set(key, to)); win::post(hub, super::RELOAD, 0, 0); };
                // These tiles keep the panel open
                match q.0 {
                    "theme" => { let to = if theme().dark { "light" } else { "dark" }; crate::config::change(|c| c.set("theme", to)); win::post(hub, super::RELOAD, 0, 0); return self.paint(); }
                    "awake" => { super::timers::awake(None); return self.paint(); }
                    "icons" => { flip("desk_icons"); return self.paint(); }
                    "wall" if cfg().on("wall_auto") => { win::post(hub, super::WALLS, 1, 0); return; }
                    "wall" => { crate::config::change(|c| { c.wall_seed = c.wall_seed % 9999 + 1; if matches!(c.get("wall"), "own" | "template") { c.set("wall", "hills"); } }); win::post(hub, super::RELOAD, 0, 0); return; }
                    "vpn" => { super::vpn::switch(!sys::mullvad::now().is_some_and(|v| v.stand != sys::mullvad::Stand::Off)); return self.paint(); }
                    _ => {}
                }
                self.end();
                match q.0 {
                    "tasks" => sys::ourselves("--tasks"), "files" => sys::ourselves("--files"), "clip" => sys::ourselves("--clip"), "term" => sys::ourselves("--term"), "board" => sys::ourselves("--board"), "web" => sys::ourselves("--web"), "cord" => sys::ourselves("--cord"), "music" => sys::ourselves("--music"), "record" => crate::hclip::tell("film"), "settings" => sys::ourselves("--settings"), "lock" => super::power("lock"),
                    "capture" => win::post(hub, super::CAPTURE, 0, 0), "words" => win::post(hub, super::CAPTURE, 1, 0), "color" => win::post(hub, super::CAPTURE, 2, 0), "ruler" => win::post(hub, super::CAPTURE, 3, 0), "film" => win::post(hub, super::CAPTURE, 4, 0),
                    "overview" => win::post(hub, super::OVERVIEW, 0, 0), "note" => win::post(hub, super::NOTE, 0, 0), "bin" => super::answers::empty_bin(), "timer" => super::timers::begin(600, String::new()),
                    "mic" => { let m = audio::Main::new(true); if let Some(m) = m { let on = m.level().1; m.mute(!on); super::live_says(if on { "The microphone is on".into() } else { "The microphone is off".into() }); } }
                    "shelf" => super::shelf::open(POINT { x: (self.screen.all.left + self.screen.all.right) / 2, y: self.screen.all.top + (cfg().num("bar_height") * self.screen.scale) as i32 }, true),
                    "screen" => if !crate::DRY { unsafe { let _ = PostMessageW(Some(hub), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)); } },
                    _ => sys::start(q.3, ""),
                }
                return;
            }
            Hit::Connect => self.places.turn(),
            Hit::Other => self.places.other(),
            Hit::Large => { self.large ^= true; (self.entered, self.side) = (Instant::now(), 0.0); if self.large { self.side_view = 0; } bridge::words(self.large || self.side_view == 1); self.show.bars.clear(); win::animate(self.me); }
            Hit::Seek | Hit::Volume | Hit::Level(_) | Hit::Light(_) => {}
            h => self.live(h),
        }
        self.paint();
    }
}
fn exchange(n: usize, me: isize) {
    let now = tiles();
    let put = move |id: Option<&'static str>| { crate::config::change(|c| match id { Some(id) => { c.quick = tiles().iter().map(|t| t.0.to_string()).collect(); c.quick[n] = id.into(); } None => c.quick.clear() }); win::post(HWND(me as _), super::REDRAW, 7, 0); };
    let mut l: Vec<super::menu::Item> = QUICK.iter().filter(|q| now.iter().all(|t| t.0 != q.0) && (q.0 != "vpn" || sys::mullvad::now().is_some())).map(|q| super::menu::item(q.1, q.2, move || put(Some(q.0)))).collect();
    l.extend([super::menu::line(), super::menu::item("\u{E72C}", "All as usual", move || put(None))]);
    super::menu::show(l, win::pointer(), false);
}
fn next(n: u8) -> u8 { match n { 0 => 2, 2 => 1, _ => 0 } }

impl View for Pages {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if self.open && self.tab == VPNS {
            let (at, k) = (self.spot(l), self.screen.scale);
            // Wheel coordinates are screen based. Outside of the list the wheel switches pages.
            let ours = m != WM_MOUSEWHEEL || { let p = win::pointer(); let o = win::rect_of(self.me); LIST.has(((p.x - o.left) as f32 / k - SIDE, (p.y - o.top) as f32 / k)) };
            if ours && self.places.hear(m, w, l, at, k).is_some() { self.paint(); if !matches!(m, WM_MOUSEMOVE | win::LEFT) { return DONE; } }
        }
        match m {
            super::VPN => if self.open { self.paint() },
            super::PANEL => if self.open { self.end() } else if self.closed.is_none_or(|t| t.elapsed().as_millis() > 200) { self.begin() },
            REDRAW if w.0 == 7 => self.paint(),
            REDRAW => if self.open && self.tab == MUSIC && self.drag.is_none() {
                self.sound();
                self.tune();
                self.verse();
                let c = sh(|s| s.cover.clone());
                if c.as_ref().map(Rc::as_ptr) != self.cover.as_ref().map(Rc::as_ptr) { self.before = std::mem::replace(&mut self.cover, c); self.turned = Instant::now(); win::animate(self.me); }
                self.paint();
            },
            super::LINK => if self.open && self.tab == MUSIC { (self.spice, self.step) = (spicetify::state(), spicetify::step()); if self.drag.is_none() { self.level = self.loudness(); } self.tune(); self.verse(); self.paint(); win::animate(self.me); },
            WM_SIZE if super::asked() && self.open => self.paint(),
            super::FRONT => { self.pressed = None; self.end(); }
            super::CALL => if self.open && self.tab == CALL && self.drag.is_none() { if self.roll(0.0, 0.0) { win::animate(self.me); } self.paint(); },
            MIXED => if w.0 == 0 { live::collect(self.me, MIXED); } else { let m = *unsafe { Box::from_raw(w.0 as *mut live::Mixer) }; if self.open && self.tab == MIXER && self.drag.is_none() { self.mixer = Some(m); self.paint(); } },
            WM_TIMER if w.0 == AGAIN => { win::stop(self.me, AGAIN); if self.open && !super::take_back(self.me) { self.end(); } }
            WM_TIMER if w.0 == METER => {
                let Some(m) = &self.mixer else { return DONE };
                let n = m.list.len() + 2;
                self.loud.resize(n, 0.0);
                let mut moves = false;
                for (i, l) in self.loud.iter_mut().enumerate() { let new = m.peak(i).max(*l * 0.82); let new = if new < 0.0004 { 0.0 } else { new }; moves |= new != *l; *l = new; }
                // Refresh the program list
                if self.looked.elapsed().as_millis() > 2500 && self.drag.is_none() { self.looked = Instant::now(); live::collect(self.me, MIXED); }
                if moves && ms_since(self.entered) > 700.0 { self.paint(); }
            }
            WM_TIMER if w.0 == VERSE => { win::stop(self.me, VERSE); self.verse(); }
            WM_TIMER => { self.step(); if self.open { if self.tab == SYSTEM { win::animate(self.me); } else { self.paint(); } } }
            // Collected in the background, so the graph isn't empty
            super::LOAD => { self.history.push(sh(|s| s.load.cpu)); if self.history.len() > 62 { self.history.remove(0); } }
            LIGHTS => { let l = *unsafe { Box::from_raw(w.0 as *mut Vec<sys::bright::Light>) }; if l != self.lights && self.drag.is_none() { self.lights = l; self.lights.truncate(3); if self.open && self.tab == QUICKS { self.paint(); } } }
            HARD => { self.hard = Some(*unsafe { Box::from_raw(w.0 as *mut Hardware) }); }
            WM_MOUSEMOVE if w.0 & 1 == 0 && self.drag.is_some() => { self.drag = None; self.paint(); }
            WM_MOUSEMOVE => { if let Some((d, _)) = self.drag { self.pull(d, l); return DONE; } self.focus = None; let h = self.hit(l); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if let Some(h @ (Hit::Volume | Hit::Seek | Hit::Level(_) | Hit::Light(_))) = self.hit(l) { unsafe { SetCapture(self.me); } self.pull(h, l); },
            WM_LBUTTONUP => {
                if let Some((d, v)) = self.drag.take() {
                    unsafe { let _ = ReleaseCapture(); }
                    if d == Hit::Seek { let to = v as f64 * sh(|s| s.song.length); sh(|s| (s.song.at, s.song.seen) = (to, Some(Instant::now()))); media(Do::Seek(to)); }
                    self.paint();
                } else if let Some(h) = self.hit(l) { self.act(h); }
            }
            WM_RBUTTONUP if matches!(self.hit(l), Some(Hit::Quick(_))) => if let Some(Hit::Quick(n)) = self.hit(l) { let me = self.me.0 as isize; exchange(n, me); },
            WM_RBUTTONUP => if let Some(h @ Hit::Person(..)) = self.hit(l) { self.act(h); } else if self.tab == MUSIC { self.choose_show(); },
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                unsafe { let _ = windows::Win32::Graphics::Gdi::ScreenToClient(self.me, &mut p); }
                let over = self.hit(LPARAM((p.x as u16 as isize) | (p.y as u16 as isize) << 16));
                if let (Some(Hit::Level(n) | Hit::Hush(n)), Some(m)) = (over, &self.mixer) { m.set(n, m.level(n).0 + win::wheel(w) * 0.04); self.paint(); return DONE; }
                if self.tab == CALL && self.roll(p.x as f32 / self.screen.scale - SIDE, -win::wheel(w) * 68.0) { win::animate(self.me); return DONE; }
                if self.deepest() > 0.0 && (self.tab != MUSIC || matches!(over, Some(Hit::Next2(_)))) { let to = (self.down.to - win::wheel(w) * 68.0).clamp(0.0, self.deepest()); self.down.go(to, 140.0); win::animate(self.me); return DONE; }
                if self.tab == MUSIC { let v = self.level.map_or(0.0, |v| v.0) + win::wheel(w) * 0.04; self.louder(v); self.paint(); } else { self.next_to(-win::wheel(w).signum() as isize); } }
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => if self.large && self.tab == MUSIC { self.act(Hit::Large) } else { self.end() },
                VK_M | VK_D if self.tab == CALL => if let Some(c) = self.meant() { self.act(if w.0 as u16 == VK_M.0 { Hit::Mic(c) } else { Hit::Deaf(c) }); },
                VK_LEFT => self.next_to(-1), VK_RIGHT => self.next_to(1),
                VK_TAB => { let n = self.hots.len(); if n > 0 { self.focus = Some(self.focus.map_or(0, |f| (f + if win::held(VK_SHIFT) { n - 1 } else { 1 }) % n)); self.paint(); } }
                VK_RETURN | VK_SPACE => match self.focus.and_then(|f| self.hots.get(f)) { Some(h) => { let h = h.1; self.act(h) } None if self.tab == MUSIC => self.act(Hit::Play), _ => {} },
                _ => return None,
            },
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !menu::is_open() { if super::by_discord(self.pressed) { win::timer(self.me, AGAIN, 40); } else { self.end(); } } return None; }
            WM_DESTROY => { self.leave(); hang::tell(self.me, None); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { match self.places.hit(self.spot(l)).filter(|_| self.tab == VPNS) { Some(super::vpn::Hit::Field) => IDC_IBEAM, Some(_) => IDC_HAND, None => win::hand(self.hit(l).is_some()) } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool {
        let moves = self.open && self.moving();
        if moves { self.paint(); } else if self.shown.moving() || !self.placed { self.put(); self.placed = !self.shown.moving(); }
        if !self.over.moving() { self.old = None; }
        if !self.open && !self.shown.moving() { win::hide(self.me); hang::tell(self.me, None); self.surface.free(); self.ground.free(); (self.cover, self.before, self.hard) = (None, None, None); crate::trim(); return false; }
        let dances = self.open && self.dance(moves);
        self.shown.moving() || moves || dances
    }
}

#[cfg(test)]
pub(super) fn for_the_readme(s: Screen) {
    let h = open(s).unwrap();
    let with = |f: &mut dyn FnMut(&mut Pages)| { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Pages) }) };
    with(&mut |p| p.begin());
    for (tab, n) in [(CALL, "call"), (MUSIC, "music"), (SYSTEM, "system")] {
        with(&mut |p| { p.screen = s; let (w, h) = measure(s.scale); p.surface.size(w, h); p.go(tab); p.spice = spicetify::State::On; });
        crate::monkey::pump(900);
        with(&mut |p| { p.entered = Instant::now() - std::time::Duration::from_secs(3); p.turned = p.entered; p.shown.jump(1.0); p.dot.jump(tab as f32); p.show.bars = (0..62).map(|i| { let x = i as f32 / 62.0; ((x * 9.0).sin() * 0.25 + (x * 31.0).sin() * 0.2 + 0.5) * (1.1 - x * 0.75) }).collect(); p.paint(); p.surface.save(&format!("readme-page-{n}.bmp")); });
    }
    win::close(h);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, sys::{bridge::{Link, Track}, discord::{Call, Person, Seen}}};
    fn with<T>(h: HWND, f: impl FnOnce(&mut Pages) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Pages) }) }
    #[test]
    fn pages_of_the_panel() {
        monkey::apart("pages");
        let s = monkey::furnish(true, "dark");
        let h = open(s).unwrap();
        with(h, |p| p.begin());
        for tab in 0..SETTINGS {
            with(h, |p| p.go(tab));
            monkey::pump(if tab == MIXER { 400 } else { 30 });
            with(h, |p| { p.entered = Instant::now() - std::time::Duration::from_secs(3); p.dot.jump(place(tab)); p.over.jump(1.0); let l = monkey::smudges(|| p.paint()); assert!(l.is_empty(), "page {tab}: {l:?}"); assert!(p.hots.len() > 8, "page {tab}"); for (r, id) in &p.hots { assert!(r.x >= -0.1 && r.right() <= W + 0.1 && r.bottom() <= H + 0.1, "{tab}: {id:?} {r:?}"); } });
        }
        with(h, |p| {
            p.go(CALL);
            let (was, one) = sh(|s| (s.calls.calls[0].deaf, s.calls.calls[0].window));
            p.act(Hit::Deaf(one));
            assert!(sh(|s| s.calls.calls[0].deaf != was && s.calls.calls[0].mute != was), "shown at once");
            p.message(WM_ACTIVATE, WPARAM(0), LPARAM(0));
            p.message(WM_TIMER, WPARAM(AGAIN), LPARAM(0));
            assert!(p.open, "closed by its own button");
            p.act(Hit::Mic(one)); p.act(Hit::Leave(one)); p.act(Hit::Show(one));
            p.message(WM_ACTIVATE, WPARAM(0), LPARAM(0));
            assert!(p.open);
            p.pressed = Instant::now().checked_sub(std::time::Duration::from_secs(2));
            p.message(WM_ACTIVATE, WPARAM(0), LPARAM(0));
            assert!(!p.open, "a click elsewhere still closes it");
        });
        with(h, |p| p.begin());
        with(h, |p| {
            p.go(MUSIC);
            p.live(Hit::Side(1));
            sh(|s| (s.song.at, s.song.seen, s.song.playing) = (31.0, None, false));
            p.verse();
            assert_eq!(p.line, Some(10));
            p.paint();
            assert!(p.hots.iter().any(|x| x.1 == Hit::Word(10)) && p.hots.iter().any(|x| x.1 == Hit::Play), "the buttons stay");
            p.live(Hit::Word(12));
            assert_eq!(sh(|s| s.song.at), 36.0);
            p.live(Hit::Side(2));
            p.paint();
            assert!(p.deepest() > 500.0 && p.hots.iter().any(|x| x.1 == Hit::Next2(0)));
        });
        win::close(h);
    }
    #[test]
    fn mullvad_in_the_panel() {
        use crate::sys::mullvad::{self, Stand, State};
        let (_one, _s) = mullvad::tests::stand_in(true);
        monkey::apart("pagesvpn");
        for theme in ["dark", "light"] {
            let s = monkey::furnish(true, theme);
            mullvad::set_for_test(None);
            assert!(!tabs().contains(&VPNS));
            let h = open(s).unwrap();
            with(h, |p| p.begin());
            for (stand, n) in [(Stand::On, "on"), (Stand::Off, "off"), (Stand::Blocked, "blocked")] {
                mullvad::set_for_test(Some(State { stand, country: "Sweden".into(), city: "Malmö".into(), host: "se-mma-wg-001".into() }));
                crate::config::change(|c| c.vpn_last = vec!["de ber".into(), "jp tyo".into()]);
                with(h, |p| {
                    p.go(CALL); p.next_to(1);
                    assert_eq!(p.tab, VPNS);
                    p.places.fill_for_test();
                    p.entered = Instant::now() - std::time::Duration::from_secs(3); p.dot.jump(place(VPNS)); p.over.jump(1.0); p.shown.jump(1.0);
                    p.paint();
                    p.surface.save(&format!("page-vpn-{theme}-{n}.bmp"));
                    if theme == "dark" && stand == Stand::On { p.surface.save("readme-page-mullvad.bmp"); }
                    for (r, id) in &p.hots { assert!(r.x >= 0.0 && r.right() <= W && r.bottom() <= H, "{id:?} {r:?}"); }
                    for c in "malmo".encode_utf16() { p.message(WM_CHAR, WPARAM(c as usize), LPARAM(0)); }
                    assert_eq!(p.places.lines.len(), 1);
                    p.message(WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
                    assert_eq!(cfg().vpn_last[0], "se mma");
                    p.message(WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
                    assert!(p.open && p.places.query.is_empty(), "the first Esc clears the search");
                    p.message(WM_KEYDOWN, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
                    assert_eq!(p.tab, QUICKS);
                });
            }
            win::close(h);
        }
        mullvad::set_for_test(None);
    }
    #[test]
    #[ignore = "only draws, for a look"]
    fn look() {
        monkey::apart("pageslook");
        let s = monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        let person = |name: &str| Person { name: name.into(), ..Default::default() };
        let face = |c: u32| Rc::new(Image::new(48, 48, (0..48 * 48).flat_map(|i| { let k = 1.0 - (i / 48) as f32 / 90.0; let v = |s: u32| ((c >> s & 255) as f32 * k) as u8; [v(0), v(8), v(16), 255] }).collect()));
        sh(|s| {
            (s.song.title, s.song.artist, s.song.album, s.song.length, s.song.at, s.song.playing, s.song.color, s.song.shuffle, s.song.repeat) = ("Evening light".into(), "The Examples".into(), "Samples".into(), 204.0, 47.0, true, Some(0x4FA3FF), Some(true), Some(0));
            s.song.seen = Some(Instant::now());
            s.cover = Some(Rc::new(Image::new(64, 64, (0..64 * 64).flat_map(|i| { let (x, y) = (i % 64, i / 64); [(120 + y * 2) as u8, (40 + x * 2) as u8, (20 + x) as u8, 255] }).collect())));
            for (n, c) in [("You there", 0xE0563Fu32), ("Robin", 0x3F7FE0), ("Sam", 0x45B36B), ("Alex with a long name", 0xB070D8)] { s.faces.insert(n.to_string(), face(c)); }
let one = Call { window: 1, client: "Discord Canary".into(), name: "Lounge".into(), place: "Example server".into(), fresh: true, since: Some(Instant::now() - std::time::Duration::from_secs(754)), ping: 21, people: vec![Person { me: true, ..person("You there") }, Person { speaks: true, live: true, ..person("Robin") }, Person { mute: true, ..person("Sam") }, Person { mute: true, deaf: true, ..person("Alex with a long name") }, person("Kim")], ..Default::default() };
            s.calls = Seen { ready: true, clients: vec!["Discord".into(), "Discord Canary".into()], calls: vec![one.clone(), Call { window: 2, client: "Discord".into(), name: "Games".into(), fresh: false, mute: true, ..one }] };
        });
        let words = ["When the evening light is low", "I count the windows as we go", "", "And every street that I have known", "Is leading me the long way home", "The long way home", "Oh, the long way home"];
        bridge::set_for_test(Link { on: true, shown: true, volume: Some((0.7, false)), uri: "u".into(), liked: Some(true), next: [("Northern road", "The Examples"), ("Paper boats", "Somebody Else"), ("Glass", "Anna Example"), ("A title that is much longer than the place there is for it here", "Many People, More People"), ("Five", "Six")].map(|(a, b)| Track { title: a.into(), by: b.into(), ..Default::default() }).to_vec(), words: Some(("u".into(), words.iter().enumerate().map(|(n, w)| (30.0 + n as f64 * 5.0, w.to_string())).collect())) });
        let h = open(s).unwrap();
        with(h, |p| { p.begin(); p.spice = spicetify::State::On; });
        let save = |n: &str| { monkey::pump(150); with(h, |p| { p.entered = Instant::now() - std::time::Duration::from_secs(3); p.turned = p.entered; p.shown.jump(1.0); p.verse(); p.lift.jump(0.0); p.paint(); p.surface.save(&format!("panel-{n}.bmp")); }) };
        for (tab, n) in [(0, "home"), (MUSIC, "music")] { with(h, |p| p.go(tab)); save(n); }
        with(h, |p| p.live(Hit::Side(1))); save("words");
        with(h, |p| { p.live(Hit::Side(2)); p.hover = Some(Hit::Next2(1)); }); save("queue");
        with(h, |p| { p.go(MIXER); }); monkey::pump(700); save("mixer");
        with(h, |p| p.go(CALL)); save("calls");
        let two = sh(|s| s.calls.calls.clone());
        sh(|s| s.calls.calls.push(Call { window: 3, client: "Discord PTB".into(), name: "Robin".into(), place: String::new(), people: two[0].people[..2].to_vec(), ..two[0].clone() })); save("calls-three");
        sh(|s| { s.calls.calls = two[..1].to_vec(); }); save("call");
        with(h, |p| p.hover = Some(Hit::Person(1, 1))); save("call-over");
        sh(|s| { s.calls.calls = two[1..].to_vec(); }); save("call-other");
        super::super::menu_of_somebody();
        monkey::menu(&format!("person-{}", std::env::var("AB_THEME").unwrap_or("dark".into())));
        sh(|s| s.calls.calls.clear()); save("call-none");
        bridge::set_for_test(Link::default());
        with(h, |p| { p.go(MUSIC); p.spice = spicetify::State::Lost; }); save("lost");
        win::close(h);
    }
}
