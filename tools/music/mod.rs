//! hMusic: another look for the Spotify that is installed. Colours, pictures, GIFs and films behind it, glass, letters, motion and plugins.
//! The idea, the styles in `inside` and much of the way it works come from Kify of K Suite (MIT, see THIRD-PARTY.md). Songs, signing in and spoken adverts stay Spotify's.
mod dress;
mod look;
mod paint;
mod plugins;
mod preview;
mod relight;
mod weave;
pub mod work;

use crate::{
    config::{self, cfg}, files::ops, shell::{self, menu::{self, item}, sh}, sys,
    ui::{Glide, ask as question, draw::*, field::{BLINK, Did, EDIT, Field}, kit, sign, theme, win::{self, DONE, View}},
};
use look::{FIELDS, Group, Kind, Look, READY};
use plugins::{Plugin, Plugins};
use preview::Preview;
use std::path::{Path, PathBuf};
use weave::State;
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Com::*, Ole::OleInitialize}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};
use work::{Job, News, ask};

const CLASS: &str = "Hyper.Music";
const NEWS: u32 = win::APP + 160; // w: Box<News>
const READ: u32 = win::APP + 161; // w: Box<preview::Read>
const CHOSE: u32 = win::APP + 162; // w: Box<(&'static str, PathBuf)>
/// A new version is about to take its place
pub const RENEW: u32 = win::APP + 163;
/// The next small picture that is still missing
const MORE: u32 = win::APP + 164;
const SAVE: usize = 1;
const TOP: f32 = 44.0;
const PAD: f32 = 18.0;
const NAV: f32 = 172.0;
const SIDE: f32 = 356.0;
const LEAST: (f32, f32) = (900.0, 560.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page { Looks, Of(Group), Plugins, /** A list that the page about letters opens */ Fonts }
const PAGES: [(Page, &str, &str); 8] = [(Page::Looks, "\u{E771}", "Looks"), (Page::Of(Group::Colours), "\u{E790}", "Colours"), (Page::Of(Group::Background), "\u{E8B9}", "Background"), (Page::Of(Group::Panels), "\u{E8A9}", "Panels"), (Page::Of(Group::Letters), "\u{E8D2}", "Text"), (Page::Of(Group::Motion), "\u{E945}", "Motion"), (Page::Of(Group::Clean), "\u{E74D}", "Tidy up"), (Page::Plugins, "\u{EA86}", "Plugins")];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Min, Max, Close, Go(usize), Back, Bar, Slide(&'static str), Switch(&'static str), Choice(&'static str), Colour(&'static str), Usual(&'static str), Font, PickFont(usize), File(&'static str), Folder, Wear(usize), WearOwn(usize), DropOwn(usize), Keep, Name,
    Plugin(usize), AddPlugins, RemovePlugins, PluginFolder, Hue, Shade, Hex, /** Puts the look on, or opens Spotify */ Main, TakeOut,
}
/// Colour, strength and light, from 0 to 1
struct Picker { name: &'static str, hue: f32, full: f32, light: f32 }
struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, /** Where the keyboard is */ focus: Option<Hit>, active: bool, scroll: Glide, tall: f32, drag: Option<Hit>,
    look: Look, kept: Vec<(String, Look)>, page: Page, preview: Preview, fonts: Vec<String>, plugins: Vec<Plugin>, /** Spicetify is there for them */ ready: bool, news: Option<News>, busy: bool, picker: Option<Picker>, /** What is typed: `Hex` or `Name` */ typing: Option<(Hit, Field)>,
}
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }

/// `play`: only opens Spotify, with the look on it
pub fn run(what: &str) {
    if what == "play" { let k = look::load(); work::refresh(&k); if let Some(d) = sys::spicetify::spotify() { sys::start_now(&d.join("Spotify.exe").to_string_lossy(), "", None, false); } return; }
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("Hyper.hMusic") && let Some(h) = win::other(CLASS) { if unsafe { IsIconic(h) }.as_bool() { unsafe { let _ = ShowWindow(h, SW_RESTORE); } } return win::call_over(h); }
    let Ok(h) = made(0.0).inspect_err(|e| crate::log(&format!("music: {e}"))) else { return };
    unsafe { DragAcceptFiles(h, true); let _ = ShowWindow(h, if cfg().music.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    ask(Job::See, h, NEWS);
    win::run(|_| false);
    work::finish();
    shell::forget_all();
    win::forget();
}
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(cfg().music.size, (1080.0, 700.0), LEAST, scale);
    let v = Window { me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, focus: None, active: true, scroll: Glide::at(0.0), tall: 0.0, drag: None, look: look::load(), kept: look::kept(), page: Page::Looks, preview: Preview::new(), fonts: vec![], plugins: vec![], ready: true, news: None, busy: false, picker: None, typing: None };
    let (h, v) = win::open(v, win::Style { class: "Hyper.Music", title: "hMusic", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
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
    v.pictures();
    v.paint();
    Ok(h)
}
fn hsv(h: f32, s: f32, v: f32) -> u32 { [5.0, 3.0, 1.0].iter().fold(0, |a, n| { let k = (n + h * 6.0) % 6.0; a << 8 | ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 }) }
fn to_hsv(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0);
    let (high, span) = (r.max(g).max(b), r.max(g).max(b) - r.min(g).min(b));
    let h = if span == 0.0 { 0.0 } else if high == r { ((g - b) / span).rem_euclid(6.0) } else if high == g { (b - r) / span + 2.0 } else { (r - g) / span + 4.0 };
    (h / 6.0, if high == 0.0 { 0.0 } else { span / high }, high)
}

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    /// Reads the pictures that looks want
    fn pictures(&mut self) { let me = self.me; self.preview.ask(&self.look, me, READ); for k in &self.kept { self.preview.ask(&k.1, me, READ); } }
    fn page_rect(&self) -> Rect { rect(NAV, TOP, self.w - NAV - self.side(), self.h - TOP) }
    /// Narrower on a small screen with large text
    fn side(&self) -> f32 { SIDE.min(self.w * 0.39) }
    fn most(&self) -> f32 { (self.tall - self.page_rect().h).max(0.0) }
    fn scroll_to(&mut self, y: f32) { self.scroll.go(y.clamp(0.0, self.most()), 140.0); win::animate(self.me); }
    fn go(&mut self, p: Page) {
        self.typed(true);
        if self.page != p { self.scroll.jump(0.0); }
        if !matches!(self.focus, Some(Hit::Go(_))) { self.focus = None; }
        (self.page, self.picker) = (p, None);
        if p == Page::Fonts && self.fonts.is_empty() { self.fonts = families(); }
        if p == Page::Plugins { self.look_for_plugins(); }
        self.paint();
    }
    fn look_for_plugins(&mut self) { let p = Plugins::here(); (self.plugins, self.ready) = (p.list(), p.ready()); }
    /// Seen here at once. Spotify follows when the hand rests for a moment.
    fn changed(&mut self) { win::timer(self.me, SAVE, 140); self.pictures(); self.paint(); }
    fn save(&mut self) { win::stop(self.me, SAVE); look::save(&self.look); ask(Job::Dress(self.look.clone()), self.me, NEWS); }
    fn set(&mut self, name: &str, v: &str) { if self.look.get(name) != v { self.look.set(name, v); self.changed(); } }
    fn wear(&mut self, k: Look) { self.look = k.over(&self.look); self.picker = None; self.changed(); }
    /// The next thing that can be pressed. The page moves along if it goes on above or below.
    fn step(&mut self, back: bool) {
        let l: Vec<(Rect, Hit)> = self.hots.iter().filter(|h| !matches!(h.1, Hit::Min | Hit::Max | Hit::Close | Hit::Bar | Hit::Shade)).copied().collect();
        let Some(h) = kit::step(&l, self.focus, back) else { return };
        self.focus = Some(h);
        let (r, p) = (self.spot(h), self.page_rect());
        if r.x >= p.x && r.right() <= p.right() { let by = if r.bottom() > p.bottom() - 60.0 { r.y - p.y - 60.0 } else if r.y < p.y + 60.0 { r.bottom() - p.bottom() + 60.0 } else { 0.0 }; self.scroll.jump((self.scroll.to + by).clamp(0.0, self.most())); }
        self.paint();
    }
    fn spot(&self, h: Hit) -> Rect { self.hots.iter().find(|q| q.1 == h).map_or(rect(0.0, 0.0, 0.0, 0.0), |q| q.0) }
    /// An arrow on a slider
    fn nudge(&mut self, up: bool) -> bool {
        let by = if up { 1.0 } else { -1.0 };
        match self.focus {
            Some(Hit::Slide(n)) => if let Some(Kind::Number(low, high, step, _)) = look::about(n).map(|f| f.kind) { let v = (self.look.number(n) + by * step).clamp(low, high); self.set(n, &format!("{v}")); },
            Some(Hit::Hue) => { let Some(p) = &mut self.picker else { return false }; p.hue = (p.hue + by / 72.0).clamp(0.0, 0.9999); let (n, c) = (p.name, hsv(p.hue, p.full, p.light)); self.set(n, &format!("{c:06X}")); }
            _ => return false,
        }
        true
    }
    /// Menus open under what was pressed: at the pointer, or at the keyboard's place
    fn under(&self, h: Hit) -> POINT { if self.focus != Some(h) { return win::pointer(); } let r = self.spot(h); let mut p = POINT { x: (r.x * self.scale) as i32, y: (r.bottom() * self.scale) as i32 }; unsafe { let _ = ClientToScreen(self.me, &mut p); } p }
    fn type_in(&mut self, h: Hit) { if h == Hit::Hex && self.typing.is_none() && let Some(p) = &self.picker { let mut f = Field::default(); f.put(&format!("{:06X}", hsv(p.hue, p.full, p.light))); f.all(); self.typing = Some((h, f)); Field::beat(self.me, true); } }
    fn ask(&mut self, j: Job) { self.busy = !matches!(j, Job::See | Job::Dress(_)); ask(j, self.me, NEWS); self.paint(); }
    /// The colour a setting has now, also if the look decides about it
    fn colour(&self, name: &str) -> u32 {
        let (p, two) = (dress::palette(&self.look), dress::two(&self.look));
        self.look.colour(name).unwrap_or(match name { "accent" => p.accent, "page" => p.page, "panels" => p.card, "letters" => p.ink, "quiet letters" => p.quiet, "first colour" => two[0], _ => two[1] })
    }
    /// Takes over what was typed, or forgets it
    fn typed(&mut self, takes: bool) {
        let Some((what, f)) = self.typing.take() else { return };
        Field::beat(self.me, false);
        let s = f.trim().to_string();
        if takes && what == Hit::Hex { let s = s.trim_start_matches('#').to_uppercase(); if let (Some(c), Some(p)) = (look::colour(&s), &mut self.picker) { (p.hue, p.full, p.light) = to_hsv(c); let n = p.name; self.set(n, &s); } }
        if takes && what == Hit::Name && !s.is_empty() { look::keep(&look::free(&s), &self.look); self.kept = look::kept(); }
        self.paint();
    }
    fn slide(&mut self, h: Hit, (x, y): (f32, f32)) {
        let Some(r) = self.hots.iter().find(|q| q.0.w > 0.0 && q.1 == h).map(|q| q.0) else { return };
        let part = |from: f32, long: f32, at: f32| ((at - from) / long.max(1.0)).clamp(0.0, 1.0);
        match h {
            Hit::Slide(n) => if let Some(Kind::Number(low, high, step, _)) = look::about(n).map(|f| f.kind) { let v = (low + ((high - low) * part(r.x + 8.0, r.w - 16.0, x) / step).round() * step).clamp(low, high); self.set(n, &format!("{v}")); },
            Hit::Hue | Hit::Shade => { let Some(p) = &mut self.picker else { return }; if h == Hit::Hue { p.hue = part(r.x, r.w, x).min(0.9999); } else { (p.full, p.light) = (part(r.x, r.w, x), 1.0 - part(r.y, r.h, y)); } let (n, c) = (p.name, hsv(p.hue, p.full, p.light)); self.typing = None; self.set(n, &format!("{c:06X}")); }
            Hit::Bar => { let r = self.page_rect(); let y = (y - r.y) / r.h * self.tall - r.h / 2.0; self.scroll.jump(y.clamp(0.0, self.most())); self.paint(); }
            _ => {}
        }
    }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }, Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Go(n) => return self.go(PAGES[n].0), Hit::Back => return self.go(Page::Of(Group::Letters)),
            Hit::Switch(n) => { let v = if self.look.is(n) { "no" } else { "yes" }; self.set(n, v); }
            Hit::Usual(n) => { self.picker = None; self.set(n, look::about(n).map_or("", |f| f.usual)); }
            Hit::Colour(n) => { let was = self.picker.take().is_some_and(|p| p.name == n); if !was { let (hue, full, light) = to_hsv(self.colour(n)); self.picker = Some(Picker { name: n, hue, full, light }); } }
            Hit::Font => return self.go(Page::Fonts), Hit::PickFont(n) => { let f = if n == 0 { String::new() } else { self.fonts.get(n - 1).cloned().unwrap_or_default() }; self.set("font", &f); }
            Hit::Choice(n) => {
                let Some(Kind::Choice(l)) = look::about(n).map(|f| f.kind) else { return };
                let (now, me, at) = (self.look.get(n).to_string(), self.me.0 as isize, self.under(h));
                menu::show(l.iter().map(|v| item(if *v == now { sign::CHECK } else { "" }, look::label(v), move || with(HWND(me as _), |w| w.set(n, v)))).collect(), at, false);
            }
            Hit::File(n) => return choose(self.me, n, false), Hit::Folder => return choose(self.me, "picture", true),
            Hit::Wear(n) => self.wear(Look::of(READY[n].1)), Hit::WearOwn(n) => if let Some(k) = self.kept.get(n) { let k = k.1.clone(); self.wear(k); },
            Hit::DropOwn(n) => if let Some(k) = self.kept.get(n) && question::sure(self.me, &format!("Delete the look \"{}\"?", k.0), "Its file is gone for good. Spotify keeps what it wears.", "Delete") { look::forget(&k.0); self.kept = look::kept(); },
            Hit::Keep => { let mut f = Field::default(); f.put(&look::free("My look")); f.all(); self.typing = Some((Hit::Name, f)); Field::beat(self.me, true); }
            Hit::Plugin(n) => if let Some(p) = self.plugins.get_mut(n) { if Plugins::here().turn(&p.name, !p.on).is_ok() { p.on ^= true; } ask(Job::See, self.me, NEWS); },
            Hit::AddPlugins if !self.busy => return self.ask(Job::Plugins(self.look.clone())),
            Hit::RemovePlugins if !self.busy => return self.ask(Job::Unplug(self.look.clone())),
            Hit::Hex => self.type_in(h),
            Hit::PluginFolder => sys::start(&Plugins::here().folder().to_string_lossy(), ""),
            Hit::Main if !self.busy => match &self.news { Some(n) if n.state == State::Missing => sys::start("https://www.spotify.com/download/windows/", ""), Some(n) if n.state == State::Ours && n.current => self.ask(Job::Open(self.look.clone())), Some(_) => return self.ask(Job::PutOn(self.look.clone())), None => {} },
            Hit::TakeOut if !self.busy => return self.ask(Job::TakeOut),
            _ => {}
        }
        self.paint();
    }
    /// A file that was chosen or dropped: a picture, styles, a plugin, or a look of somebody else
    fn take(&mut self, what: &str, p: &Path) {
        let end = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let path = p.to_string_lossy().to_string();
        match end.as_str() {
            "css" => { self.set("own styles", &path); self.go(Page::Of(Group::Clean)); }
            // Paths in it would be those of another PC
            "json" => { let mut k = look::of_file(p).over(&self.look); k.set("picture", ""); k.set("own styles", ""); if k != Look::default() { look::keep(&look::free(&p.file_stem().unwrap_or_default().to_string_lossy()), &k); self.kept = look::kept(); self.wear(k); self.go(Page::Looks); } }
            "js" => { if let Err(e) = Plugins::here().add(p) { crate::log(&format!("music: {e}")); if let Some(n) = &mut self.news { n.problem = Some("The script could not be added".into()); } } self.go(Page::Plugins); ask(Job::See, self.me, NEWS); }
            _ if what != "own styles" && (p.is_dir() || look::picture(p)) => {
                self.preview.forget(&path);
                self.look.set("behind", "my own");
                self.look.set("picture", &path);
                // Panels that are solid would hide it
                if !self.look.own("solid") { self.look.set("solid", "60"); self.look.set("frosted", "24"); }
                self.changed();
                self.go(Page::Of(Group::Background));
            }
            _ => {}
        }
    }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
}
fn upper(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn choose(me: HWND, what: &'static str, folder: bool) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    std::thread::spawn(move || {
        let pick = || -> windows::core::Result<PathBuf> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let ends = if what == "picture" { look::FILMS.iter().chain(&look::STILLS).map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";") } else { "*.css".into() };
            let ends = HSTRING::from(ends);
            if folder { d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?; } else { d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: if what == "picture" { w!("Pictures and videos") } else { w!("Styles") }, pszSpec: PCWSTR(ends.as_ptr()) }])?; d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM)?; }
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s.into())
        } };
        if let Ok(p) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new((what, p))) as usize, 0); }
    });
}

impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            NEWS => { let n = *unsafe { Box::from_raw(w.0 as *mut News) }; let was = self.news.take(); self.busy = false; let problem = n.problem.clone().or(was.filter(|w| n.state == w.state && !n.current && !w.current).and_then(|w| w.problem)); self.news = Some(News { problem, ..n }); if self.page == Page::Plugins { self.look_for_plugins(); } self.paint(); }
            READ => { let r = *unsafe { Box::from_raw(w.0 as *mut preview::Read) }; self.preview.arrived(r); self.paint(); }
            CHOSE => { let (what, p) = *unsafe { Box::from_raw(w.0 as *mut (&'static str, PathBuf)) }; self.take(what, &p); }
            MORE => if self.preview.next() { self.paint(); },
            RENEW => win::post(self.me, WM_CLOSE, 0, 0),
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => if w.0 as u32 == SIZE_MINIMIZED { crate::trim(); } else { self.resize(); self.paint(); },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { let s = win::screen_of(self.me).work; (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((LEAST.0 * self.scale) as i32).min(s.right - s.left), y: ((LEAST.1 * self.scale) as i32).min(s.bottom - s.top) }; },
            // Spotify may have been started, closed or updated in the meantime
            WM_ACTIVATE => { let on = w.0 & 0xFFFF != 0; if on && !self.active && !self.busy { ask(Job::See, self.me, NEWS); } self.active = on; if !on { self.typed(true); } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.preview.fresh(); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_TIMER => match w.0 { SAVE => self.save(), BLINK => if self.typing.is_some() { self.paint() } else { Field::beat(self.me, false) }, _ => return None },
            WM_MOUSEMOVE => {
                if let Some(d) = self.drag { self.slide(d, at); return DONE; }
                if let Some((_, f)) = &mut self.typing && f.dragging() { f.drag(at.0); self.paint(); return DONE; }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let h = self.hit(at);
                self.focus = None;
                if self.typing.as_ref().is_some_and(|t| Some(t.0) != h) { self.typed(true); }
                match h {
                    Some(d @ (Hit::Slide(_) | Hit::Hue | Hit::Shade | Hit::Bar)) => { self.drag = Some(d); self.slide(d, at); }
                    Some(t @ (Hit::Hex | Hit::Name)) => { self.type_in(t);
                        if let Some((_, f)) = &mut self.typing { f.down(at.0, m == WM_LBUTTONDBLCLK); } }
                    _ => {}
                }
                unsafe { SetCapture(self.me); }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if let Some((_, f)) = &mut self.typing && f.dragging() { f.up(); self.paint(); return DONE; }
                if self.drag.take().is_some() { self.paint(); return DONE; }
                if let Some(h) = self.hit(at).filter(|h| !matches!(h, Hit::Hex | Hit::Name)) { self.act(h); }
            }
            WM_MOUSEWHEEL => { let y = self.scroll.to - win::wheel(w) * 90.0; self.scroll_to(y); }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let k = VIRTUAL_KEY(w.0 as u16);
                if self.typing.is_some() { match k { VK_RETURN => self.typed(true), VK_ESCAPE => self.typed(false), _ => { let me = self.me; if self.typing.as_mut().map_or(Did::No, |t| t.1.key(k, me)) == Did::No { return None; } self.paint(); } } return DONE; }
                let here = PAGES.iter().position(|p| p.0 == self.page).unwrap_or(4);
                match k {
                    VK_ESCAPE if self.picker.take().is_some() => self.paint(), VK_ESCAPE if self.page == Page::Fonts => self.act(Hit::Back),
                    VK_TAB if !win::held(VK_CONTROL) => self.step(win::held(VK_SHIFT)), VK_DOWN | VK_UP => self.step(k == VK_UP),
                    VK_LEFT | VK_RIGHT if self.nudge(k == VK_RIGHT) => {}
                    // Without a place of its own, Enter means the button that stands out
                    VK_RETURN if self.focus.is_none() => self.act(Hit::Main),
                    VK_RETURN | VK_SPACE => if let Some(h) = self.focus.filter(|h| self.hots.iter().any(|q| q.1 == *h)) { self.act(h); },
                    VK_TAB => self.go(PAGES[(here + if win::held(VK_SHIFT) { PAGES.len() - 1 } else { 1 }) % PAGES.len()].0),
                    VK_NEXT | VK_PRIOR => { let y = self.scroll.to + self.page_rect().h * if k == VK_NEXT { 0.9 } else { -0.9 }; self.scroll_to(y); }
                    VK_W if win::held(VK_CONTROL) => self.act(Hit::Close), _ => return None,
                }
            }
            WM_CHAR => if let Some((_, f)) = &mut self.typing { f.char(w.0 as u32); self.paint(); },
            EDIT => { let me = self.me; if let Some((_, f)) = &mut self.typing { f.command(w.0, me); } self.paint(); }
            WM_DROPFILES => unsafe { let d = HDROP(w.0 as _); let mut b = vec![0u16; DragQueryFileW(d, 0, None) as usize + 1]; DragQueryFileW(d, 0, Some(&mut b)); DragFinish(d); let p = PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])); self.take("", &p); },
            WM_CLOSE => { self.typed(true); if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { config::change(|c| c.music.size = Some(s)); } look::save(&self.look); return None; }
            // What was changed last still has to reach Spotify, see `finish`
            WM_DESTROY => { ask(Job::Dress(self.look.clone()), self.me, NEWS); if !crate::DRY { unsafe { PostQuitMessage(0) } } }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Name | Hit::Hex) => IDC_IBEAM, Some(Hit::Shade) => IDC_CROSS, None | Some(Hit::Bar) => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.paint(); self.scroll.moving() }
}
#[cfg(test)]
mod tests;
