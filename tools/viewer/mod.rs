//! Viewer for pictures, video and music. The arrow keys follow the order of the folder in Files.
mod blur;
mod clip;
mod paint;
pub mod picture;
pub mod play;
mod save;
#[cfg(test)]
pub use save::tests as save_tests;
mod trim;

use crate::{
    config::{self, cfg}, files::{self, ops},
    shell::{self, menu::{self, item, line}, sh},
    sys::{self, media::Pixels},
    ui::{Glide, ask, draw::*, kit, sign, win::{self, DONE, View}},
    waiting,
};
use play::Player;
use std::{path::{Path, PathBuf}, rc::Rc, sync::{Arc, atomic::{AtomicUsize, Ordering::SeqCst}, mpsc::{Receiver, Sender, channel}}, time::Instant};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*, Imaging::*}, Media::MediaFoundation::*, System::{Ole::OleInitialize, Power::*}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR},
};

const LOADED: u32 = win::APP + 120; // w: Box<Loaded>
const MEDIA: u32 = win::APP + 121; // w: what the engine says, l: turn
const ABOUT: u32 = win::APP + 122; // w: Box<(turn, lines)>
const OVER: u32 = win::APP + 123; // the pointer on the bar that floats in full screen. w: message, l: place
const SAVED: u32 = win::APP + 124; // w: Box<Told>, l: which one
const CUT: u32 = win::APP + 125; // w: Box<trim::Cut>, l: turn
const GONE: u32 = win::APP + 126; // w: Box<Gone>
/// A question is asked outside of the view, because the thread that writes a copy goes on talking to it. w: 1 closes afterwards
const ASK: u32 = win::APP + 127;
const HIDE: usize = 1;
const CLOCK: usize = 2;
const SHARP: usize = 3;
const FILM: usize = 4;
const SLIDE: usize = 5;
const TOAST: usize = 6;
const READ: usize = 7;
/// After so many ms it is said that a picture is still being read
const SLOW: u32 = 350;
/// Points of a picture that is kept while another one is shown
const KEPT: u32 = 4096 * 2304;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Picture, Video, Music }
pub const ENDINGS: [(Kind, &str); 3] = [
    (Kind::Picture, "jpg jpeg jpe jfif png gif bmp dib webp tif tiff heic heif avif jxl ico dds dng cr2 cr3 nef arw raf orf rw2"),
    (Kind::Video, "mp4 m4v mov mkv webm avi wmv mpg mpeg 3gp m2ts mts"),
    (Kind::Music, "mp3 wav flac m4a aac wma ogg opus"),
];
impl Kind {
    /// Windows' own icon for it. The one of a type is blank when its program is gone.
    pub fn icon(self) -> &'static str { match self { Kind::Picture => "stock:72", Kind::Video => "stock:73", Kind::Music => "stock:71" } }
}
/// `e` in lower case
pub fn by_ending(e: &str) -> Option<Kind> { ENDINGS.iter().find(|k| k.1.split(' ').any(|x| x == e)).map(|k| k.0) }
pub fn kind(p: &Path) -> Option<Kind> { by_ending(&p.extension()?.to_string_lossy().to_lowercase()) }

/// What a file is by its first bytes, if they leave no doubt. A picture that was renamed to .mp4 is still one.
fn really(p: &Path, by: Option<Kind>) -> Option<Kind> {
    let mut b = [0u8; 12];
    std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).ok()?;
    // These hold films and music
    let either = if by == Some(Kind::Picture) { Some(Kind::Video) } else { None };
    match &b {
        [0xFF, 0xD8, 0xFF, ..] | [0x89, b'P', b'N', b'G', ..] | [b'G', b'I', b'F', b'8', ..] => Some(Kind::Picture),
        [b'R', b'I', b'F', b'F', _, _, _, _, k @ ..] => match k { b"WEBP" => Some(Kind::Picture), b"AVI " => Some(Kind::Video), b"WAVE" => Some(Kind::Music), _ => None },
        [_, _, _, _, b'f', b't', b'y', b'p', k @ ..] => match k { b"heic" | b"heix" | b"mif1" | b"avif" => Some(Kind::Picture), b"M4A " => Some(Kind::Music), _ => either },
        [b'I', b'D', b'3', ..] => Some(Kind::Music), [0x1A, 0x45, 0xDF, 0xA3, ..] | [b'O', b'g', b'g', b'S', ..] => either, _ => None,
    }
}

/// `turn`: what the user has turned it, see `picture::both`. `whole`: with all pixels that are ever read.
struct Shot { pic: Image, real: (u32, u32), clear: bool, /** An animation. This is its first frame. */ moves: bool, turn: i32, whole: bool }
struct Loaded { path: PathBuf, turn: usize, got: Result<(picture::Read, Option<Pixels>), String>, whole: bool }
/// The place in the window, and the whole screen
type Room = ((u32, u32), (u32, u32));
enum Want { /** Current picture, as large as the screen needs it */ See(PathBuf, usize, Room), /** The same with all pixels, to zoom in */ More(PathBuf, usize), /** Preload */ Ahead(PathBuf, usize, Room), About(PathBuf, usize) }
impl Want { fn turn(&self) -> usize { match self { Want::See(_, t, _) | Want::More(_, t) | Want::Ahead(_, t, _) | Want::About(_, t) => *t } } }
/// File, where it was in the list, and why it is still there
type Gone = (PathBuf, usize, Option<String>);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, /** Hyper may write into this folder */ Allow, Back, Next, Left, Right, Play, Seek, Mute, Loud, Again, Out, In, Fit, Turn, Flip, Strip, Info, Full, More, Bin, Thumb(usize), Other, /** Crop: ratio, size, result */ Ratio(usize), Size(usize), Cancel, Save, Line,
    /** Editing a clip: everything, the look of an area, its line, and the ends of the clip and of an area */ Edit, All, Undo, How(usize), Strong, Round, Follow, Gone, Lane(usize), Start, End, From, To }
#[derive(Clone, Copy, PartialEq)]
enum Drag { Pan((f32, f32)), Seek, Loud, Line, Strong, Start, End, From, To }

/// Host window for the video, transparent for the mouse
struct Stage;
impl View for Stage { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { match m { WM_NCHITTEST => Some(LRESULT(HTTRANSPARENT as isize)), WM_ERASEBKGND => Some(LRESULT(1)), _ => None } } }
/// Floating controls in full screen
struct Lid { to: isize }
impl View for Lid {
    fn message(&mut self, m: u32, _: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK => win::post(HWND(self.to as _), OVER, m as usize, l.0),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> PCWSTR { IDC_HAND }
}

struct Viewer {
    me: HWND, stage: HWND, lid: HWND, scale: f32, w: f32, h: f32, surface: Surface, float: Surface,
    hots: Vec<(Rect, Hit)>, lids: Vec<(Rect, Hit)>, hover: Option<Hit>, /** Chosen with Tab */ focus: Option<Hit>, active: bool, full: Option<WINDOWPLACEMENT>, /** Controls are visible (full screen) */ lit: bool, was: (f32, f32),
    list: Vec<PathBuf>, at: usize, kind: Kind, turn: usize, now: Arc<AtomicUsize>, to: Sender<Want>, kept: Vec<(PathBuf, Rc<Shot>)>, /** Asked for with all pixels already */ asked: Vec<PathBuf>, /** Closes when what still goes on is done */ leaves: bool, /** The user has said that changes may go */ sure: bool,
    shot: Option<Rc<Shot>>, /** Scaled exactly to the displayed size */ sharp: Option<Image>, wrong: Option<String>, since: Instant,
    /** `None`: fit to window */ zoom: Option<f32>, /** Picture point at the centre */ mid: (f32, f32), /** An animation and the frame that is seen */ reel: Option<picture::Reel>, frame: Option<Image>,
    play: Option<Player>, shape: Option<(u32, u32)>, /** Where to go on, once the player is ready */ from: Option<f64>, about: Vec<(&'static str, String)>,
    trim: Option<trim::Trim>, clip: Option<clip::Clip>, pair: Option<trim::Pair>, drag: Option<Drag>, slides: bool, strip: Glide, loud: (f32, bool), again: bool, toast: Option<String>, /** The line says that Windows blocked something */ blocked: bool, /** The editor opens as soon as the clip is there */ edits: bool,
}

/// `edit`: a clip opens in the editor
pub fn run(path: &str, edit: bool) {
    unsafe { let _ = OleInitialize(None); }
    let p = PathBuf::from(path.trim_matches('"'));
    let Ok((_, _view)) = window(&p, 0.0).inspect_err(|e| crate::log(&format!("viewer: {e}"))) else { return };
    if edit { _view.borrow_mut().edits = true; }
    win::run(|m| { let mine = m.message == ASK; if mine { clip::question(m.hwnd, m.wParam.0 == 1); } mine });
    shell::forget_all();
    win::forget();
}
/// `scale`: only for tests, 0 uses the screen's
fn window(p: &Path, scale: f32) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Viewer>>)> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = cfg().viewer.size.filter(|_| scale == 0.0).map_or((960.0, 640.0), |w| ((w.0 as f32).max(520.0), (w.1 as f32).max(340.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let (to, from) = channel();
    let now = Arc::new(AtomicUsize::new(0));
    let c = cfg();
    let v = Viewer {
        me: HWND::default(), stage: HWND::default(), lid: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), float: Surface::default(),
        hots: vec![], lids: vec![], hover: None, focus: None, active: true, full: None, lit: true, was: (0.0, 0.0), list: vec![], at: 0, kind: Kind::Picture, turn: 0, now: now.clone(), to, kept: vec![], asked: vec![], leaves: false, sure: false,
        shot: None, sharp: None, wrong: None, since: Instant::now(), zoom: None, mid: (0.0, 0.0), reel: None, frame: None, play: None, shape: None, from: None, about: vec![],
        trim: None, clip: None, pair: None, drag: None, slides: false, strip: Glide::at(0.0), loud: (c.viewer.loud.unwrap_or(80) as f32 / 100.0, c.viewer.mute), again: false, toast: None, blocked: false, edits: false,
    };
    // WS_CLIPCHILDREN, don't paint over the video
    let style = win::Style { class: "Hyper.View", title: "Viewer", style: WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = win::open(v, style)?;
    let (stage, _) = win::open(Stage, win::Style { class: "Hyper.Stage", title: "", style: WS_CHILD | WS_CLIPSIBLINGS, ex: WINDOW_EX_STYLE(0), rect: RECT::default(), owner: Some(h) })?;
    let mut lid = win::floating("Hyper.Lid");
    lid.owner = Some(h);
    lid.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let (lid, _) = win::open(Lid { to: h.0 as isize }, lid)?;
    let me = h.0 as isize;
    std::thread::spawn(move || work(from, me, now));
    {
        let mut v = v.borrow_mut();
        (v.me, v.stage, v.lid) = (h, stage, lid);
        sh(|s| s.hub = h); // the small pictures of the strip come to this window
        ops::menus_dark(crate::ui::theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    // The window first. Reading the folder and starting the player can take a second on a slow disk.
    if scale == 0.0 { unsafe { let _ = ShowWindow(h, if cfg().viewer.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); } win::focus(h); }
    {
        let mut v = v.borrow_mut();
        v.resize();
        v.list = files::in_order(p.parent().unwrap_or(p)).into_iter().filter(|f| kind(f).is_some()).collect();
        // Hidden files are skipped, unless opened directly
        let n = v.list.iter().position(|f| f == p).unwrap_or_else(|| { v.list.insert(0, p.into()); 0 });
        v.show(n);
    }
    Ok((h, v))
}

/// `now`: newest request, older ones are dropped
fn work(from: Receiver<Want>, me: isize, now: Arc<AtomicUsize>) {
    unsafe { let _ = OleInitialize(None); }
    let mut l: Vec<Want> = vec![];
    loop {
        if l.is_empty() { match from.recv() { Ok(w) => l.push(w), Err(_) => return } }
        l.extend(from.try_iter());
        // Order: the shown picture, its details, then preloading. What is old by now is asked for again if it is still needed.
        l.retain(|w| w.turn() == now.load(SeqCst));
        let Some(last) = l.len().checked_sub(1) else { continue };
        let n = l.iter().position(|w| matches!(w, Want::See(..) | Want::More(..))).or_else(|| l.iter().position(|w| matches!(w, Want::About(..)))).unwrap_or(last);
        let send = |m: u32, b: usize| win::post(HWND(me as _), m, b, 0);
        let read = |p: PathBuf, turn: usize, room: Option<Room>| {
            let on = || turn == now.load(SeqCst);
            let got = picture::read_for(&p, room.map(|r| r.1), &on).map(|r| {
                let (w, h) = room.map_or(r.real, |r| r.0);
                let k = (w as f32 / r.real.0 as f32).min(h as f32 / r.real.1 as f32);
                let (i, to) = (&r.film[0].0, ((r.real.0 as f32 * k).round() as u32, (r.real.1 as f32 * k).round() as u32));
                let fit = (to.0 < i.w && !r.moves).then(|| picture::smaller((i.w, i.h, &i.data), to.0, to.1)).flatten();
                (r, fit)
            });
            let whole = room.is_none() || got.as_ref().is_ok_and(|g| g.0.moves || (g.0.film[0].0.w, g.0.film[0].0.h) == g.0.real);
            if on() { send(LOADED, Box::into_raw(Box::new(Loaded { path: p, turn, got, whole })) as usize); }
        };
        match l.remove(n) {
            Want::See(p, t, r) | Want::Ahead(p, t, r) => read(p, t, Some(r)),
            Want::More(p, t) => read(p, t, None),
            Want::About(p, t) => send(ABOUT, Box::into_raw(Box::new((t, picture::about(&p)))) as usize),
        }
    }
}

impl Viewer {
    fn path(&self) -> &Path { self.list.get(self.at).map_or(Path::new(""), |p| p.as_path()) }
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
        self.set_stage();
        self.sharpen_soon();
    }
    fn room_for(&self) -> Room { let r = win::rect_of(self.me); let s = win::screen_at(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }).all; (self.space(), ((s.right - s.left).max(1) as u32, (s.bottom - s.top).max(1) as u32)) }
    fn space(&self) -> (u32, u32) { let r = self.inner(); ((r.w * self.scale).max(1.0) as u32, (r.h * self.scale).max(1.0) as u32) }

    fn show(&mut self, n: usize) {
        if self.list.is_empty() { return win::post(self.me, WM_CLOSE, 0, 0); }
        self.at = n.min(self.list.len() - 1);
        self.turn = self.now.fetch_add(1, SeqCst) + 1;
        (self.shot, self.sharp, self.wrong, self.play, self.shape, self.zoom, self.reel, self.frame, self.drag) = (None, None, None, None, None, None, None, None, None);
        (self.trim, self.clip, self.pair, self.from) = (None, None, None, None);
        self.about.clear();
        self.asked.clear();
        self.since = Instant::now();
        for t in [FILM, CLOCK, READ] { win::stop(self.me, t); }
        win::hide(self.stage);
        let (p, room) = (self.path().to_path_buf(), self.room_for());
        let by = kind(&p);
        self.kind = really(&p, by).or(by).unwrap_or(Kind::Picture);
        // A photo with all of its pixels takes 50 MB and more, so only the one that is shown has them
        self.kept.retain(|k| k.0 == p || k.1.pic.w * k.1.pic.h <= KEPT);
        unsafe { let _ = SetWindowTextW(self.me, &HSTRING::from(p.file_name().unwrap_or_default().to_string_lossy().as_ref())); }
        match self.kind {
            Kind::Picture => match self.kept.iter().find(|k| k.0 == p).map(|k| k.1.clone()) { Some(s) => self.take(s, None), None => { let _ = self.to.send(Want::See(p.clone(), self.turn, room)); win::timer(self.me, READ, SLOW); } },
            _ => match Player::open(&p, self.stage, self.me, MEDIA, self.turn) {
                Ok(e) => { e.loud(self.loud.0, self.loud.1); e.again(self.again); e.play(!crate::DRY); self.play = Some(e); }
                Err(_) => self.wrong = Some(play::why(&p, false)),
            },
        }
        let _ = self.to.send(Want::About(p, self.turn));
        // Preload the neighbours, but nothing that would have to come from the cloud
        for d in [self.list.len() - 1, 1] { let p = &self.list[(self.at + d) % self.list.len()]; if self.list.len() > 1 && kind(p) == Some(Kind::Picture) && !self.kept.iter().any(|k| k.0 == *p) && !crate::notepad::file::away(p) { let _ = self.to.send(Want::Ahead(p.clone(), self.turn, room)); } }
        self.strip_to();
        self.awake();
        if self.slides { win::timer(self.me, SLIDE, 4000); }
        self.paint();
    }
    fn go(&mut self, by: isize) { let n = self.list.len() as isize; if n > 1 && self.clip.is_none() { self.show((self.at as isize + by).rem_euclid(n) as usize); } }
    fn take(&mut self, s: Rc<Shot>, fit: Option<Pixels>) {
        self.mid = (s.real.0 as f32 / 2.0, s.real.1 as f32 / 2.0);
        self.reel = if s.moves { picture::Reel::open(self.path()) } else { None };
        self.sharp = fit.map(|p| Image::new(p.w, p.h, p.data));
        self.shot = Some(s);
        self.film();
        self.sharpen_soon();
    }
    /// The next frame of an animation
    fn film(&mut self) {
        let Some((p, ms)) = self.reel.as_mut().and_then(|r| r.next()) else { return win::stop(self.me, FILM) };
        let turn = self.shot.as_ref().map_or(0, |s| s.turn);
        self.frame = if turn == 0 { Some(p) } else { picture::turned((p.w, p.h, &p.data), WICBitmapTransformOptions(turn)) }.map(|p| Image::new(p.w, p.h, p.data));
        win::timer(self.me, FILM, ms);
        self.paint();
    }
    fn loaded(&mut self, l: Loaded) {
        let (mine, new) = (self.path() == l.path, self.shot.is_none());
        match l.got {
            Ok((r, fit)) => {
                // All pixels of one that was turned meanwhile
                let turn = self.kept.iter().find(|k| k.0 == l.path).map_or(0, |k| k.1.turn);
                let Some(p) = r.film.into_iter().next().and_then(|(p, _)| if turn == 0 { Some(p) } else { picture::turned((p.w, p.h, &p.data), WICBitmapTransformOptions(turn)) }) else { return };
                let s = Rc::new(Shot { pic: Image::new(p.w, p.h, p.data), moves: r.moves, real: if turn & 1 == 1 { (r.real.1, r.real.0) } else { r.real }, clear: r.clear, turn, whole: l.whole });
                self.kept.retain(|k| k.0 != l.path);
                self.kept.push((l.path, s.clone()));
                self.pair_loaded();
                let n = self.list.len().max(1);
                let near: Vec<&PathBuf> = [n - 1, 0, 1].iter().filter_map(|d| self.list.get((self.at + d) % n)).chain(self.pair.as_ref().map(|p| &p.path)).collect();
                self.kept.retain(|k| near.contains(&&k.0));
                if mine && new { self.take(s, fit); } else if mine { (self.shot, self.sharp) = (Some(s), None); self.sharpen_soon(); }
            }
            Err(e) => if mine && new && l.turn == self.turn { self.wrong = Some(e); },
        }
        if mine { self.paint(); }
    }
    fn delete(&mut self) {
        if self.list.is_empty() { return; }
        // Both hold their file
        (self.play, self.reel) = (None, None);
        let (at, p) = (self.at, self.list.remove(self.at));
        self.kept.retain(|k| k.0 != p);
        let me = self.me.0 as isize;
        let done = move |p: PathBuf, why: Option<String>| win::post(HWND(me as _), GONE, Box::into_raw(Box::new((p, at, why) as Gone)) as usize, 0);
        if crate::DRY { done(p, None); } else { std::thread::spawn(move || { unsafe { let _ = OleInitialize(None); } let r = ops::run(&ops::Job::Delete(vec![p.clone()], false), HWND(me as _)); done(p, r.error); }); }
        if self.list.is_empty() { self.leaves = true; return win::hide(self.me); }
        self.show(self.at);
    }
    /// Windows has deleted it, or not
    fn gone(&mut self, (p, at, why): Gone) {
        if !crate::DRY && p.exists() {
            self.leaves = false;
            let n = at.min(self.list.len());
            self.list.insert(n, p);
            self.show(n);
            unsafe { let _ = ShowWindow(self.me, SW_SHOW); }
            return self.say(&why.map_or("Not deleted".into(), |e| format!("Not deleted: {e}")));
        }
        if self.leaves { return win::post(self.me, WM_CLOSE, 0, 0); }
        self.say("Moved to the Recycle Bin");
    }
    fn say(&mut self, s: &str) { (self.toast, self.blocked) = (Some(s.into()), false); win::timer(self.me, TOAST, (s.len() as u32 * 60).max(2200)); self.paint(); }
    /// What was made waits, and there is a button
    fn say_blocked(&mut self) { (self.toast, self.blocked) = (Some(waiting::WAITS.into()), true); win::timer(self.me, TOAST, 15_000); self.paint(); }

    /// Scale that fits the window, never above 100 %
    fn whole(&self) -> f32 { let (Some(s), (w, h)) = (&self.shot, self.space()) else { return 1.0 }; (w as f32 / s.real.0 as f32).min(h as f32 / s.real.1 as f32).min(1.0) }
    fn z(&self) -> f32 { self.zoom.unwrap_or_else(|| self.whole()) }
    /// Centred if smaller than the window, otherwise clamped to its edges
    fn lies(&self) -> Rect {
        let Some(s) = &self.shot else { return Rect::default() };
        let (r, k) = (self.inner(), self.z() / self.scale);
        let (w, h) = (s.real.0 as f32 * k, s.real.1 as f32 * k);
        let put = |from: f32, room: f32, long: f32, mid: f32| { let c = from + room / 2.0; if long <= room { c - long / 2.0 } else { (c - mid * k).clamp(from + room - long, from) } };
        let whole = |v: f32| (v * self.scale).round() / self.scale;
        rect(whole(put(r.x, r.w, w, self.mid.0)), whole(put(r.y, r.h, h, self.mid.1)), w, h)
    }
    /// Zooms around `at`
    fn zoom_to(&mut self, z: f32, at: Option<(f32, f32)>) {
        if self.shot.is_none() { return; }
        let (l, whole, old, r) = (self.lies(), self.whole(), self.z() / self.scale, self.inner());
        let c = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let at = at.unwrap_or(c);
        let z = z.clamp(whole * 0.25, 32.0);
        let new = z / self.scale;
        self.mid = ((at.0 - l.x) / old - (at.0 - c.0) / new, (at.1 - l.y) / old - (at.1 - c.1) / new);
        self.zoom = ((z / whole - 1.0).abs() > 0.02).then_some(z);
        self.sharpen_soon();
        self.paint();
    }
    fn zoom_by(&mut self, k: f32, at: Option<(f32, f32)>) { self.zoom_to(self.z() * k, at); }
    fn sharpen_soon(&mut self) { if self.shot.is_some() { win::timer(self.me, SHARP, 90); } }
    /// Target size, if smaller than the original
    fn wanted(&self) -> Option<(u32, u32)> { let s = self.shot.as_ref()?; let z = self.z(); (z < 0.999 && !s.moves).then(|| (((s.real.0 as f32 * z).round() as u32).max(1), ((s.real.1 as f32 * z).round() as u32).max(1))) }
    fn sharpen(&mut self) {
        // Zoomed in further than it was read: now with all pixels
        let wide = self.z() * self.shot.as_ref().map_or(0, |s| s.real.0) as f32;
        let mut more = vec![];
        if let Some(s) = &self.shot && !s.whole && wide > s.pic.w as f32 * 1.02 { more.push(self.path().to_path_buf()); }
        if let Some(p) = &self.pair && let Some(s) = &p.shot && !s.whole && self.z() > self.whole() * 1.02 { more.push(p.path.clone()); }
        for p in more { if !self.asked.contains(&p) { let _ = self.to.send(Want::More(p.clone(), self.turn)); self.asked.push(p); } }
        let Some((w, h)) = self.wanted() else { self.sharp = None; return };
        if self.sharp.as_ref().is_some_and(|i| (i.w, i.h) == (w, h)) { return; }
        let Some(s) = &self.shot else { return };
        let i = &s.pic;
        if w >= i.w { self.sharp = None; return; }
        self.sharp = picture::smaller((i.w, i.h, &i.data), w, h).map(|p| Image::new(p.w, p.h, p.data));
        self.paint();
    }
    /// Only the view, not the file
    fn turn(&mut self, how: WICBitmapTransformOptions) {
        let Some(s) = &self.shot else { return };
        let Some(p) = picture::turned((s.pic.w, s.pic.h, &s.pic.data), how) else { return };
        let side = how != WICBitmapTransformFlipHorizontal;
        let s = Rc::new(Shot { pic: Image::new(p.w, p.h, p.data), moves: s.moves, real: if side { (s.real.1, s.real.0) } else { s.real }, clear: s.clear, turn: picture::both(s.turn, how.0), whole: s.whole });
        let p = self.path().to_path_buf();
        self.kept.retain(|k| k.0 != p);
        self.kept.push((p, s.clone()));
        self.zoom = None;
        self.take(s, None);
        self.sharpen();
        self.paint();
    }

    fn set_stage(&mut self) {
        if self.clip.is_some() { win::hide(self.stage); return self.clip_sized(); }
        let Some(e) = &self.play else { return };
        let Some((vw, vh)) = self.shape else { return win::hide(self.stage) };
        let (r, sc) = (self.inner(), self.scale);
        let k = (r.w / vw as f32).min(r.h / vh as f32);
        let (w, h) = (vw as f32 * k, vh as f32 * k);
        let r = if self.full.is_some() { self.inner() } else { rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h) };
        let q = RECT { left: (r.x * sc).round() as i32, top: (r.y * sc).round() as i32, right: (r.right() * sc).round() as i32, bottom: (r.bottom() * sc).round() as i32 };
        unsafe { let _ = SetWindowPos(self.stage, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        e.fit(q.right - q.left, q.bottom - q.top);
    }
    fn heard(&mut self, what: i32) {
        match MF_MEDIA_ENGINE_EVENT(what) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA | MF_MEDIA_ENGINE_EVENT_FORMATCHANGE => { self.shape = self.play.as_ref().and_then(|e| e.shape()); self.set_stage(); if let (Some(e), Some(t)) = (&self.play, self.from.take()) { e.seek(t); } self.clip_heard(); if self.kind == Kind::Video && self.shape.is_none() && what == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 { self.wrong = Some(play::why(self.path(), true)); } }
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY | MF_MEDIA_ENGINE_EVENT_FRAMESTEPCOMPLETED | MF_MEDIA_ENGINE_EVENT_SEEKED | MF_MEDIA_ENGINE_EVENT_PLAYING if self.clip.is_some() => self.clip_heard(),
            MF_MEDIA_ENGINE_EVENT_ERROR => { (self.play, self.clip) = (None, None); self.shape = None; win::hide(self.stage); self.wrong = Some(play::why(self.path(), false)); }
            MF_MEDIA_ENGINE_EVENT_ENDED if self.slides => return self.go(1),
            // The clock only ticks while it plays
            MF_MEDIA_ENGINE_EVENT_PLAYING => win::timer(self.me, CLOCK, 250), MF_MEDIA_ENGINE_EVENT_PAUSE | MF_MEDIA_ENGINE_EVENT_ENDED => win::stop(self.me, CLOCK),
            MF_MEDIA_ENGINE_EVENT_SEEKED | MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE => {}
            _ => return,
        }
        if self.edits && self.shape.is_some() && self.clip.is_none() { self.edits = false; return self.clip_begin(); }
        self.awake();
        self.paint();
    }
    /// Keeps the display on during video and slideshows
    fn awake(&self) {
        if crate::DRY { return; }
        let on = self.slides || self.clip.as_ref().is_some_and(|c| c.saving.is_some()) || self.shape.is_some() && self.play.as_ref().is_some_and(|e| e.plays());
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }); }
    }
    fn pause(&mut self) { if let Some(e) = &self.play { e.play(!e.plays()); self.awake(); self.paint(); } }
    fn louder(&mut self, to: f32, mute: bool) { self.loud = (to.clamp(0.0, 1.0), mute); let none = self.clip.as_ref().is_some_and(|c| c.plan.mute); if let Some(e) = &self.play { e.loud(self.loud.0, mute || none); } self.paint(); }
    fn seek_by(&mut self, s: f64) { if let Some(e) = &self.play { e.seek(e.at() + s); self.paint(); } }

    fn whole_screen(&mut self) {
        win::whole(self.me, &mut self.full);
        self.lit = true;
        self.stir();
    }
    /// Shows the full screen controls for a moment
    fn stir(&mut self) { if self.full.is_some() { if !self.lit { self.lit = true; self.paint(); } win::timer(self.me, HIDE, 2200); } }
    fn slideshow(&mut self) { self.slides ^= true; if self.slides { win::timer(self.me, SLIDE, 4000); if self.full.is_none() { self.whole_screen(); } } else { win::stop(self.me, SLIDE); } self.awake(); let on = self.slides; self.say(if on { "Slideshow. F5 ends it" } else { "Slideshow ended" }); }
    fn strip_to(&mut self) { let (all, room) = (self.list.len() as f32 * paint::THUMB, self.w - 20.0); self.strip.go(((self.at as f32 + 0.5) * paint::THUMB - room / 2.0).clamp(0.0, (all - room).max(0.0)), 220.0); win::animate(self.me); }
    fn keep(&self, f: impl FnOnce(&mut config::Viewer)) { config::change(|c| f(&mut c.viewer)); }
    fn menu(&mut self) {
        if self.clip.is_some() { return self.clip_menu(); }
        let p = self.path().to_path_buf();
        if p.as_os_str().is_empty() { return; }
        let (me, name) = (self.me.0 as isize, |f: &Path| f.to_string_lossy().to_string());
        let act = |s: &'static str, t: &str, f: fn(&mut Viewer)| item(s, t, move || { with(HWND(me as _), f); });
        let (b, c, d) = (name(&p), p.clone(), p.clone());
        let mut l = vec![
            act("\u{E7AC}", "Open with", |v| v.open_with()),
            item(sign::FOLDER, "Open file location", move || sys::ourselves(&format!("--files \"{b}\""))), line(),
            item("\u{E8C8}", "Copy", move || { ops::put(HWND(me as _), &[c], false); }),
            act("\u{E71B}", "Copy path", |v| { let t = v.path().to_string_lossy().to_string(); crate::ui::field::copy(v.me, &t); v.say("Path copied"); }),
        ];
        if self.kind == Kind::Picture { l.extend([act("\u{E7A8}", "Cut and make smaller", |v| v.trim_begin()), act("\u{E89F}", if self.pair.is_some() { "End comparing" } else { "Compare with the next one" }, |v| v.pair_begin())]); }
        if self.shape.is_some() { l.push(act("\u{E70F}", "Hide parts and cut", |v| v.clip_begin())); }
        if self.kind == Kind::Picture { l.push(item("\u{E771}", "Set as background", move || { if let Err(e) = background(&d) { crate::log(&format!("background: {e}")); } })); }
        l.extend([act("\u{E786}", if self.slides { "End slideshow" } else { "Slideshow" }, |v| v.slideshow()), line(), act(sign::BIN, "Delete", |v| v.delete()), act("\u{E946}", "Properties", |v| ops::properties(v.me, &[v.path().to_path_buf()]))]);
        menu::show(l, win::pointer(), true);
    }
    fn open_with(&self) { let (p, me) = (self.path().to_path_buf(), self.me.0 as isize); std::thread::spawn(move || { unsafe { let _ = OleInitialize(None); } ops::open_with(HWND(me as _), &p); }); }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Allow => { self.toast = None; self.paint(); waiting::ask(); }
            Hit::Play if self.clip.is_some() => self.clip_play(),
            Hit::Edit => self.clip_begin(),
            Hit::Cancel | Hit::Save | Hit::Mute | Hit::All | Hit::Undo | Hit::How(_) | Hit::Round | Hit::Follow | Hit::Gone if self.clip.is_some() => self.clip_act(h),
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max if self.full.is_some() => self.whole_screen(),
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Back | Hit::Left => self.go(-1), Hit::Next | Hit::Right => self.go(1), Hit::Thumb(n) => self.show(n),
            Hit::Play => self.pause(), Hit::Mute => self.louder(self.loud.0, !self.loud.1),
            Hit::Again => { self.again ^= true; if let Some(e) = &self.play { e.again(self.again); } self.paint(); }
            Hit::Out => self.zoom_by(1.0 / 1.25, None), Hit::In => self.zoom_by(1.25, None),
            Hit::Fit => if (self.z() - 1.0).abs() < 0.01 && self.whole() < 0.99 { self.zoom = None; self.sharpen_soon(); self.paint(); } else { self.zoom_to(1.0, None) },
            Hit::Turn => self.turn(WICBitmapTransformRotate90), Hit::Flip => self.turn(WICBitmapTransformFlipHorizontal),
            Hit::Strip => { self.keep(|v| v.strip ^= true); self.changed(); } Hit::Info => { self.keep(|v| v.info ^= true); self.changed(); }
            Hit::Full => self.whole_screen(), Hit::More => self.menu(), Hit::Bin => self.delete(),
            // With a choice: the usual app is often this one
            Hit::Other => self.open_with(),
            Hit::Ratio(_) | Hit::Size(_) | Hit::Cancel | Hit::Save => self.trim_act(h),
            _ => {}
        }
    }
    fn changed(&mut self) { self.set_stage(); self.sharpen_soon(); self.strip_to(); self.paint(); }
    /// Buttons that Tab goes through, from left to right. What moves with the pointer has its own keys.
    fn steps(&self) -> Vec<(Rect, Hit)> { let l = if self.full.is_some() { &self.lids } else { &self.hots }; let mut l: Vec<(Rect, Hit)> = l.iter().filter(|h| !matches!(h.1, Hit::Min | Hit::Max | Hit::Close | Hit::Left | Hit::Right | Hit::Thumb(_) | Hit::Seek | Hit::Loud | Hit::Line)).copied().collect(); l.sort_by(|a, b| (a.0.y as i32 / 20).cmp(&(b.0.y as i32 / 20)).then(a.0.x.total_cmp(&b.0.x))); l }
    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, shift, media) = (win::held(VK_CONTROL), win::held(VK_SHIFT), self.play.is_some());
        if k == VK_F10 && shift { self.menu(); return true; }
        if self.clip.is_some() { return self.clip_key(k); }
        match k {
            VK_TAB if !ctrl => { self.stir(); self.focus = kit::step(&self.steps(), self.focus, shift); self.paint(); }
            VK_RETURN | VK_SPACE if let Some(h) = self.focus.filter(|f| self.steps().iter().any(|h| h.1 == *f)) => self.act(h),
            VK_ESCAPE if self.focus.is_some() => { self.focus = None; self.paint(); }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.trim.is_some() && !ctrl => self.trim_key(k, shift),
            VK_ESCAPE if self.trim.is_some() => self.trim_act(Hit::Cancel), VK_RETURN if self.trim.is_some() => self.trim_act(Hit::Save), _ if self.trim.is_some() && !ctrl => {}
            VK_ESCAPE if self.pair.is_some() => { self.pair = None; self.paint(); } VK_LEFT | VK_PRIOR if self.pair.is_some() => self.pair_go(-1), VK_RIGHT | VK_NEXT | VK_SPACE if self.pair.is_some() => self.pair_go(1),
            VK_B if self.pair.is_some() => { if let Some(p) = &mut self.pair { p.beside ^= true; } self.paint(); }
            VK_LEFT if ctrl && media => self.seek_by(-5.0), VK_RIGHT if ctrl && media => self.seek_by(5.0),
            VK_LEFT | VK_PRIOR => self.go(-1), VK_RIGHT | VK_NEXT => self.go(1), VK_HOME => self.show(0), VK_END => self.show(usize::MAX),
            VK_SPACE if media => self.pause(), VK_SPACE => self.go(1),
            VK_UP if media => self.louder(self.loud.0 + 0.05, false), VK_DOWN if media => self.louder(self.loud.0 - 0.05, false),
            VK_UP | VK_OEM_PLUS | VK_ADD => self.zoom_by(1.25, None), VK_DOWN | VK_OEM_MINUS | VK_SUBTRACT => self.zoom_by(1.0 / 1.25, None),
            VK_0 | VK_NUMPAD0 => { self.zoom = None; self.sharpen_soon(); self.paint(); } VK_1 | VK_NUMPAD1 => self.zoom_to(1.0, None),
            VK_C if ctrl => { ops::put(self.me, &[self.path().to_path_buf()], false); self.say("Copied"); } VK_W if ctrl => self.act(Hit::Close),
            _ if ctrl => return false,
            VK_R if !media => self.turn(if shift { WICBitmapTransformRotate270 } else { WICBitmapTransformRotate90 }), VK_H if !media => self.act(Hit::Flip),
            VK_X | VK_E if self.shape.is_some() => self.clip_begin(), VK_X if !media => self.trim_begin(), VK_C if !media => self.pair_begin(),
            VK_M => self.act(Hit::Mute), VK_L => self.act(Hit::Again), VK_G => self.act(Hit::Strip), VK_I => self.act(Hit::Info),
            VK_F | VK_F11 | VK_RETURN => self.whole_screen(), VK_F5 => self.slideshow(), VK_DELETE => self.delete(), VK_APPS => self.menu(),
            VK_ESCAPE if self.full.is_some() => { if self.slides { self.slideshow(); } self.whole_screen(); } VK_ESCAPE => self.act(Hit::Close),
            _ => return false,
        }
        true
    }

    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    fn over(&self, at: (f32, f32)) -> Option<Hit> { self.lids.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    /// Position on a slider, 0 to 1. `lid`: on the floating controls.
    fn along(&self, h: Hit, x: f32, lid: bool) -> f32 { let l = if lid { &self.lids } else { &self.hots }; l.iter().find(|x| x.1 == h).map_or(0.0, |r| ((x - r.0.x) / r.0.w).clamp(0.0, 1.0)) }
    fn pull(&mut self, at: (f32, f32), lid: bool) {
        match self.drag {
            Some(d @ (Drag::Seek | Drag::Start | Drag::End | Drag::From | Drag::To)) if self.clip.is_some() => { let p = self.along(Hit::Seek, at.0, lid); self.clip_line(d, p); }
            Some(Drag::Strong) => { let p = self.along(Hit::Strong, at.0, lid); self.clip_strong(p); }
            Some(Drag::Seek) => { let p = self.along(Hit::Seek, at.0, lid) as f64; if let Some(e) = &self.play { e.seek(p * e.long()); } self.paint(); }
            Some(Drag::Loud) => { let p = self.along(Hit::Loud, at.0, lid); self.louder(p, false); }
            Some(Drag::Pan(was)) => { let k = self.scale / self.z(); let l = self.lies(); let r = self.inner(); self.mid = ((r.x + r.w / 2.0 - l.x) * k - (at.0 - was.0) * k, (r.y + r.h / 2.0 - l.y) * k - (at.1 - was.1) * k); self.drag = Some(Drag::Pan(at)); self.paint(); }
            Some(Drag::Line) => { let r = self.inner(); if let Some(p) = &mut self.pair { p.line = ((at.0 - r.x) / r.w).clamp(0.02, 0.98); } self.paint(); }
            _ => {}
        }
    }
    fn point(&mut self, m: u32, at: (f32, f32), lid: bool) {
        let h = if lid { self.over(at) } else { self.hit(at) };
        if self.trim.is_some() && !lid && (h.is_none() || self.trim.as_ref().is_some_and(|t| t.held.is_some())) && self.trim_point(m, at) { return; }
        if !lid && self.drag.is_none() && (h.is_none() || !matches!(m, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)) && self.clip_point(m, at) { return; }
        match m {
            WM_MOUSEMOVE => {
                // WM_MOUSEMOVE also arrives without movement
                if at != self.was { self.was = at; self.stir(); }
                if self.drag.is_some() { return self.pull(at, lid); }
                if h != self.hover { self.hover = h; self.paint(); }
                if !lid { win::tell_when_left(self.me); }
            }
            WM_LBUTTONDBLCLK if h.is_none() && !lid && at.1 > self.stage_top() => { if self.kind == Kind::Picture && self.full.is_none() && self.wrong.is_none() { let to = if self.zoom.is_some() { None } else { Some(if self.whole() < 0.99 { 1.0 } else { 2.0 }) }; match to { Some(z) => self.zoom_to(z, Some(at)), None => { self.zoom = None; self.sharpen_soon(); self.paint(); } } } else { self.whole_screen() } }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.focus = None;
                self.drag = match h { Some(Hit::Seek) => Some(Drag::Seek), Some(Hit::Loud) => Some(Drag::Loud), Some(Hit::Line) => Some(Drag::Line), Some(h) if self.clip.is_some() => self.clip_grab(h), None if !lid && self.shot.is_some() => Some(Drag::Pan(at)), _ => None };
                unsafe { SetCapture(if lid { self.lid } else { self.me }); }
                if !matches!(self.drag, Some(Drag::Pan(_))) { self.pull(at, lid); }
                self.was = at;
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if self.drag.take().is_some() { return self.paint(); }
                if let Some(h) = h { self.act(h); } else if !lid && self.shape.is_some() && self.clip.is_none() && at.1 > self.stage_top() { self.pause(); }
            }
            _ => {}
        }
    }
}

fn with<T>(h: HWND, f: impl FnOnce(&mut Viewer) -> T) -> Option<T> { let v = win::find(h)?; let mut v = v.try_borrow_mut().ok()?; Some(f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Viewer) })) }
fn background(p: &Path) -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    if crate::DRY { return Ok(()); }
    unsafe { CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)?.SetWallpaper(None, &HSTRING::from(p)) }
}

impl View for Viewer {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if let Some(r) = ops::menu_message(m, w, l) { return Some(r); }
        let at = win::spot(l, self.scale);
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => unsafe {
                let r = DefWindowProcW(self.me, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                let _ = ScreenToClient(self.me, &mut p);
                let at = (p.x as f32 / self.scale, p.y as f32 / self.scale);
                if self.full.is_some() { return Some(LRESULT(HTCLIENT as isize)); }
                if at.1 < 5.0 && !IsZoomed(self.me).as_bool() { return Some(LRESULT(HTTOP as isize)); }
                let h = self.hit(at);
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < paint::TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => if w.0 as u32 != SIZE_MINIMIZED { self.resize(); self.strip_to(); self.paint(); },
            WM_MOVE => { if self.full.is_some() { self.paint(); } return None; }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (520.0 * self.scale) as i32, y: (340.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(crate::ui::theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            LOADED => { let l = *unsafe { Box::from_raw(w.0 as *mut Loaded) }; self.loaded(l); }
            ABOUT => { let (t, l) = *unsafe { Box::from_raw(w.0 as *mut (usize, Vec<(&'static str, String)>)) }; if t == self.turn { self.about = l; self.paint(); } }
            CUT => { let r = *unsafe { Box::from_raw(w.0 as *mut trim::Cut) }; self.trim_done(r, l.0 as usize); if self.leaves { win::post(self.me, WM_CLOSE, 0, 0); } }
            GONE => { let g = *unsafe { Box::from_raw(w.0 as *mut Gone) }; self.gone(g); }
            SAVED => { let t = *unsafe { Box::from_raw(w.0 as *mut clip::Told) }; self.clip_told(t, l.0 as usize); }
            MEDIA => if l.0 as usize == self.turn { self.heard(w.0 as i32); },
            OVER => { let s = self.scale; self.point(w.0 as u32, win::spot(l, s), true); }
            WM_TIMER => match w.0 {
                HIDE => { if self.full.is_none() || self.over(self.was).is_some() && self.hover.is_some() || menu::is_open() { return DONE; } win::stop(self.me, HIDE); self.lit = false; self.paint(); unsafe { SetCursor(None); } }
                CLOCK => if self.play.as_ref().is_some_and(|e| e.plays()) && (self.full.is_none() || self.lit) { self.paint(); },
                SHARP => { win::stop(self.me, SHARP); self.sharpen(); }
                FILM if unsafe { IsIconic(self.me) }.as_bool() => win::timer(self.me, FILM, 1000),
                READ => { win::stop(self.me, READ); if self.shot.is_none() { self.paint(); } }
                FILM => self.film(),
                // Let a video finish during a slideshow
                SLIDE => if self.slides && self.play.is_none() { self.go(1); },
                TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); }
                _ => {}
            },
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK => self.point(m, at, false),
            WM_MOUSELEAVE => if self.drag.is_none() && self.hover.is_some() { self.hover = None; self.paint(); },
            WM_RBUTTONUP => self.menu(),
            WM_XBUTTONUP => { self.go(if (w.0 >> 16) as u16 == 1 { -1 } else { 1 }); return Some(LRESULT(1)); }
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                unsafe { let _ = ScreenToClient(self.me, &mut p); }
                let (at, by) = ((p.x as f32 / self.scale, p.y as f32 / self.scale), win::wheel(w));
                self.stir();
                if self.strip_at().is_some_and(|r| r.has(at)) { let (all, room) = (self.list.len() as f32 * paint::THUMB, self.w - 20.0); let s = (self.strip.to - by * paint::THUMB * 3.0).clamp(0.0, (all - room).max(0.0)); self.strip.go(s, 160.0); win::animate(self.me); }
                else if self.play.is_some() { self.louder(self.loud.0 + by * 0.05, false); } else { self.zoom_by(1.2f32.powf(by), Some(at)); }
            }
            // F10 comes as a key of the system
            WM_KEYDOWN | WM_SYSKEYDOWN if m == WM_KEYDOWN || w.0 == VK_F10.0 as usize => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            WM_CLOSE => {
                if !self.sure && self.clip_asks(true) { return DONE; }
                // A copy is being written: it ends when that is done
                if self.trim.as_ref().is_some_and(|t| t.saves) { self.leaves = true; win::hide(self.me); return DONE; }
                if let Some(c) = self.clip.take() { c.end(); }
                let (l, m) = self.loud; self.keep(|v| (v.loud, v.mute) = (Some((l * 100.0).round() as u32), m)); if let Some((w, h, big)) = win::size_to_keep(self.me, &self.full, self.scale) { self.keep(|v| v.size = Some((w, h, big))); } self.play = None; return None; }
            WM_DESTROY => unsafe { PostQuitMessage(0); },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR {
        if self.full.is_some() && !self.lit { return PCWSTR::null(); }
        // Resize cursors
        if self.hit(win::spot(l, self.scale)).is_none() && let Some(e) = self.trim_edges(win::spot(l, self.scale)) { return trim::arrows(e); }
        if self.clip.is_some() && self.hit(win::spot(l, self.scale)).is_none() { return self.clip_cursor(win::spot(l, self.scale)); }
        match self.hit(win::spot(l, self.scale)) { Some(Hit::Line) => IDC_SIZEWE, Some(_) => IDC_HAND, None => if self.shot.is_some() && self.zoom.is_some_and(|z| z > self.whole()) { IDC_SIZEALL } else { IDC_ARROW } }
    }
    fn frame(&mut self) -> bool { if self.clip.is_some() { return self.clip_frame(); } self.paint(); self.strip.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pump(ms: u64) { crate::monkey::pump(ms); }
    pub fn until(what: &str, f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 10, "never: {what}"); pump(15); } }
    fn bmp(p: &Path, w: i32, h: i32) {
        let row = (w * 3 + 3) / 4 * 4;
        let mut b = b"BM".to_vec();
        b.extend((54 + row * h).to_le_bytes()); b.extend([0; 4]); b.extend(54i32.to_le_bytes()); b.extend(40i32.to_le_bytes()); b.extend(w.to_le_bytes()); b.extend(h.to_le_bytes()); b.extend(1i16.to_le_bytes()); b.extend(24i16.to_le_bytes()); b.extend([0; 24]);
        b.extend(vec![120u8; (row * h) as usize]);
        std::fs::write(p, b).unwrap();
    }
    #[test]
    fn knows_what_it_can_show() {
        for (f, k) in [("a.JPG", Some(Kind::Picture)), ("b.mp4", Some(Kind::Video)), ("c.mp3", Some(Kind::Music)), ("d.rs", None), ("e.pdf", None), ("f", None), ("g.txt", None)] { assert_eq!(kind(Path::new(f)), k, "{f}"); }
    }
    #[test]
    fn files_with_a_wrong_ending() {
        let d = std::env::temp_dir().join(format!("hyper-viewkind-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a");
        for (b, by, k) in [
            (&b"\xFF\xD8\xFF\xE0          "[..], Some(Kind::Video), Some(Kind::Picture)), (b"RIFF1234AVI LIST", Some(Kind::Picture), Some(Kind::Video)), (b"RIFF1234WEBPVP8 ", Some(Kind::Music), Some(Kind::Picture)),
            (b"\0\0\0\x20ftypisom    ", Some(Kind::Picture), Some(Kind::Video)), (b"\0\0\0\x20ftypisom    ", Some(Kind::Music), None), (b"\0\0\0\x20ftypheic    ", None, Some(Kind::Picture)), (b"ID3             ", Some(Kind::Picture), Some(Kind::Music)), (b"short", Some(Kind::Picture), None), (b"nothing that is known", None, None),
        ] { std::fs::write(&p, b).unwrap(); assert_eq!(really(&p, by), k, "{b:?}"); }
        assert_eq!(really(&d.join("gone"), None), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Only as many pixels as the screen needs, all of them after zooming in, and what was turned stays turned
    #[test]
    fn a_large_photo_takes_little_memory() {
        crate::monkey::apart("viewerlarge");
        crate::monkey::furnish(true, "dark");
        unsafe { let _ = OleInitialize(None); }
        let d = std::env::temp_dir().join(format!("hyper-viewerlarge-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let q = crate::ui::wall::paint("peaks", 6000, 4000, 3, crate::ui::wall::BLACK);
        for n in ["a.jpg", "b.jpg"] { picture::save((q.w, q.h, &q.data), &d.join(n)).unwrap(); }
        let (h, v) = window(&d.join("a.jpg"), 1.0).unwrap();
        let points = |v: &Viewer| v.kept.iter().map(|k| k.1.pic.w as usize * k.1.pic.h as usize).sum::<usize>();
        until("both", || v.borrow().shot.is_some() && v.borrow().kept.len() == 2);
        let most = { let v = v.borrow(); let s = v.shot.as_ref().unwrap(); assert!(s.real == (6000, 4000) && !s.whole); points(&v) };
        assert!(most < 6000 * 4000 / 2, "{most} points for two");
        v.borrow_mut().turn(WICBitmapTransformRotate90);
        { let mut v = v.borrow_mut(); v.zoom_to(1.0, None); v.sharpen(); }
        until("all pixels", || v.borrow().shot.as_ref().unwrap().whole);
        { let v = v.borrow(); let s = v.shot.as_ref().unwrap(); assert_eq!((s.real, s.pic.w, s.pic.h, s.turn), ((4000, 6000), 4000, 6000, 1)); assert_eq!(v.z(), 1.0, "it stays zoomed in"); }
        // The next one: the pixels of this one go
        v.borrow_mut().go(1);
        until("the next one", || v.borrow().shot.is_some());
        assert!(points(&v.borrow()) <= most);
        v.borrow_mut().go(1);
        until("the first one", || v.borrow().shot.is_some());
        // Cut out of the file, not out of what is on the screen
        { let mut v = v.borrow_mut(); v.trim_begin(); v.act(Hit::Ratio(1)); v.act(Hit::Save); assert!(v.trim.as_ref().unwrap().saves); v.message(WM_CLOSE, WPARAM(0), LPARAM(0)); }
        assert!(unsafe { IsWindow(Some(h)) }.as_bool(), "it waits for the copy");
        until("the end", || !unsafe { IsWindow(Some(h)) }.as_bool());
        let r = picture::read(&d.join("a cut.jpg")).unwrap();
        assert!(r.real == (4000, 4000) && std::fs::read_dir(&d).unwrap().count() == 3, "{:?}", r.real);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Everything on the bar without a mouse, also while cutting
    #[test]
    fn with_keys_alone() {
        crate::monkey::apart("viewerkeys");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-viewerkeys-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.bmp", "b.bmp"] { bmp(&d.join(n), 400, 300); }
        let (h, v) = window(&d.join("a.bmp"), 1.0).unwrap();
        until("the picture", || v.borrow().shot.is_some());
        v.borrow_mut().paint();
        let press = |with: &[VIRTUAL_KEY], k: VIRTUAL_KEY| unsafe { let mut s = [0u8; 256]; for k in with { s[k.0 as usize] = 0x80; } let _ = SetKeyboardState(&s); SendMessageW(h, if k == VK_F10 { WM_SYSKEYDOWN } else { WM_KEYDOWN }, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); let _ = SetKeyboardState(&[0u8; 256]); };
        let all: Vec<Hit> = v.borrow().steps().into_iter().map(|h| h.1).collect();
        assert!(all.starts_with(&[Hit::Back, Hit::Next, Hit::Out]) && all.ends_with(&[Hit::Full, Hit::More]), "{all:?}");
        for want in all.iter().chain(&all[..1]) { press(&[], VK_TAB); assert_eq!(v.borrow().focus, Some(*want)); }
        press(&[VK_SHIFT], VK_TAB); assert_eq!(v.borrow().focus, Some(Hit::More));
        while v.borrow().focus != Some(Hit::Turn) { press(&[VK_SHIFT], VK_TAB); }
        press(&[], VK_RETURN); assert_eq!(v.borrow().shot.as_ref().unwrap().real, (300, 400), "Enter presses it, and is no full screen");
        v.borrow_mut().surface.save("view-focus.bmp");
        press(&[], VK_ESCAPE); assert!(v.borrow().focus.is_none() && unsafe { IsWindow(Some(h)) }.as_bool());
        press(&[VK_SHIFT], VK_F10);
        let m = unsafe { FindWindowW(windows::core::w!("Hyper.Menu"), None) }.expect("the menu");
        win::close(m);
        press(&[], VK_X);
        for _ in 0..30 { press(&[VK_SHIFT], VK_LEFT); press(&[VK_SHIFT], VK_UP); }
        for _ in 0..10 { press(&[], VK_RIGHT); }
        let a = v.borrow().trim.as_ref().unwrap().area;
        assert!(a.iter().zip([0.1, 0.0, 0.8, 0.7]).all(|(a, b)| (a - b).abs() < 0.001), "{a:?}");
        press(&[], VK_TAB); assert!(matches!(v.borrow().focus, Some(Hit::Ratio(0))), "{:?}", v.borrow().focus);
        press(&[], VK_ESCAPE); press(&[], VK_RETURN);
        until("the copy", || v.borrow().path().ends_with("a cut.jpg") && v.borrow().shot.is_some());
        assert_eq!(v.borrow().shot.as_ref().unwrap().real, (210, 280));
        win::close(h);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn deleting_the_last_one_ends_it() {
        crate::monkey::apart("viewerdelete");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-viewerdelete-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.bmp", "b.bmp"] { bmp(&d.join(n), 40, 30); }
        let (h, v) = window(&d.join("a.bmp"), 1.0).unwrap();
        v.borrow_mut().delete();
        until("its end", || v.borrow().toast.as_deref() == Some("Moved to the Recycle Bin"));
        assert_eq!(v.borrow().list, [d.join("b.bmp")]);
        v.borrow_mut().delete();
        until("closed", || !unsafe { IsWindow(Some(h)) }.as_bool());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn through_a_folder() {
        crate::monkey::apart("viewer");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-viewer-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (n, w, h) in [("pic 1.bmp", 1600, 900), ("pic 2.bmp", 100, 60), ("pic 10.bmp", 400, 1200)] { bmp(&d.join(n), w, h); }
        std::fs::write(d.join("notes.txt"), "x").unwrap();
        std::fs::write(d.join("pic 3.png"), "broken").unwrap();
        let (h, v) = window(&d.join("pic 2.bmp"), 1.0).unwrap();
        let name = || v.borrow().path().file_name().unwrap().to_string_lossy().to_string();
        let ready = || v.borrow().shot.is_some() || v.borrow().wrong.is_some();
        let key = |k: VIRTUAL_KEY| unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); };
        until("the first picture", ready);
        assert_eq!((name(), v.borrow().list.len()), ("pic 2.bmp".into(), 4), "text is not in the list");
        assert!(v.borrow().z() == 1.0 && v.borrow().lies().w == 100.0, "a small picture is not blown up");
        for want in ["pic 3.png", "pic 10.bmp", "pic 1.bmp", "pic 2.bmp"] { key(VK_RIGHT); assert_eq!(name(), want); until(want, ready); assert_eq!(v.borrow().wrong.is_some(), want == "pic 3.png"); }
        key(VK_LEFT); key(VK_END); assert_eq!(name(), "pic 10.bmp"); key(VK_HOME); assert_eq!(name(), "pic 1.bmp");
        until("a large picture", ready);
        until("its pixels for this size", || v.borrow().sharp.is_some());
        {
            let mut v = v.borrow_mut();
            let (l, r) = (v.lies(), v.inner());
            assert!(v.zoom.is_none() && l.w <= r.w + 1.0 && l.h <= r.h + 1.0 && (l.w > r.w - 2.0 || l.h > r.h - 2.0), "fills its place: {l:?} {r:?}");
            let at = (l.x + l.w * 0.5, l.y + l.h * 0.5);
            let on = |v: &Viewer| { let l = v.lies(); ((at.0 - l.x) / l.w, (at.1 - l.y) / l.h) };
            let was = on(&v);
            for _ in 0..6 { v.zoom_by(1.3, Some(at)); let now = on(&v); assert!((now.0 - was.0).abs() < 0.01 && (now.1 - was.1).abs() < 0.01, "{was:?} {now:?}"); }
            for by in [4000.0, -4000.0] { v.drag = Some(Drag::Pan(at)); v.pull((at.0 + by, at.1 + by), false); let l = v.lies(); assert!(l.x <= r.x + 0.6 && l.y <= r.y + 0.6 && l.right() >= r.right() - 0.6 && l.bottom() >= r.bottom() - 0.6, "{l:?} {r:?}"); }
            v.drag = None;
        }
        key(VK_0); assert!(v.borrow().zoom.is_none());
        key(VK_R); assert_eq!(v.borrow().shot.as_ref().unwrap().real, (900, 1600), "turned on its side");
        for k in [VK_G, VK_I] { key(k); }
        assert!(cfg().viewer.strip && cfg().viewer.info && v.borrow().strip_at().is_some());
        let old = win::rect_of(h);
        key(VK_F11); pump(60);
        assert!(v.borrow().full.is_some() && v.borrow().lit && !v.borrow().lids.is_empty(), "the bar floats in full screen");
        { let mut v = v.borrow_mut(); v.message(WM_TIMER, WPARAM(HIDE), LPARAM(0)); assert!(!v.lit && v.lids.is_empty(), "and goes"); v.point(WM_MOUSEMOVE, (300.0, 300.0), false); assert!(v.lit && !v.lids.is_empty(), "and comes with the pointer"); }
        key(VK_ESCAPE); pump(60);
        assert!(v.borrow().full.is_none() && win::rect_of(h) == old);
        for size in [(1400, 900), (520, 340)] {
            unsafe { let _ = SetWindowPos(h, None, 0, 0, size.0, size.1, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            pump(150);
            let hots = v.borrow().hots.clone();
            assert!(hots.iter().any(|x| x.1 == Hit::Full) && hots.iter().all(|x| x.0.x >= -0.1 && x.0.right() <= v.borrow().w + 0.1), "{size:?}");
            for (_, x) in hots { if !matches!(x, Hit::Close | Hit::Min | Hit::Max | Hit::Bin | Hit::More | Hit::Full) { v.borrow_mut().act(x); pump(10); } }
        }
        win::close(h);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn cuts_and_compares() {
        crate::monkey::apart("viewercut");
        crate::monkey::furnish(true, "dark");
        unsafe { let _ = OleInitialize(None); }
        let d = std::env::temp_dir().join(format!("hyper-viewercut-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (n, k, s) in [("a.jpg", "peaks", 3), ("b.png", "silk", 5)] { let p = crate::ui::wall::paint(k, 1200, 800, s, crate::ui::wall::BLACK); picture::save((p.w, p.h, &p.data), &d.join(n)).unwrap(); }
        let before = std::fs::read(d.join("a.jpg")).unwrap();
        let (h, v) = window(&d.join("a.jpg"), 1.0).unwrap();
        until("the picture", || v.borrow().shot.is_some());
        { let mut v = v.borrow_mut(); v.pair_begin(); }
        until("the second one", || v.borrow().pair.as_ref().is_some_and(|p| p.shot.is_some()));
        { let mut v = v.borrow_mut(); v.say_blocked(); let l = crate::monkey::smudges(|| v.paint()); assert!(l.is_empty() && v.hots.iter().filter(|h| h.1 == Hit::Allow).count() == 1, "{l:?}"); v.surface.save("view-blocked.bmp"); v.act(Hit::Allow); assert!(v.toast.is_none()); }
        { let mut v = v.borrow_mut(); v.toast = None; v.paint(); v.surface.save("view-line.bmp"); let r = v.hots.iter().find(|h| h.1 == Hit::Line).unwrap().0; let y = r.y + 100.0; v.point(WM_LBUTTONDOWN, (r.x + 14.0, y), false); v.point(WM_MOUSEMOVE, (r.x - 150.0, y), false); v.point(WM_LBUTTONUP, (r.x - 150.0, y), false); assert!(v.pair.as_ref().unwrap().line < 0.4); assert!(v.key(VK_B)); v.surface.save("view-beside.bmp"); assert!(v.key(VK_ESCAPE)); assert!(v.pair.is_none()); }
        { let mut v = v.borrow_mut(); v.trim_begin(); v.act(Hit::Ratio(1)); let l = v.lies(); v.point(WM_LBUTTONDOWN, (l.x + l.w * 0.5, l.y + l.h * 0.5), false); v.point(WM_MOUSEMOVE, (l.x + l.w * 0.4, l.y + l.h * 0.5), false); v.point(WM_LBUTTONUP, (l.x + l.w * 0.4, l.y + l.h * 0.5), false); v.act(Hit::Size(3)); v.paint(); v.surface.save("view-cut.bmp"); v.act(Hit::Save); }
        until("the copy", || v.borrow().path().file_name().is_some_and(|n| n == "a cut.jpg") && v.borrow().shot.is_some());
        assert_eq!((v.borrow().shot.as_ref().unwrap().real, v.borrow().list.len()), ((800, 800), 3));
        assert_eq!(std::fs::read(d.join("a.jpg")).unwrap(), before);
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "needs real videos and music"]
    fn plays() {
        let Some(d) = std::env::var_os("AB_FOLDER").map(PathBuf::from) else { return };
        crate::monkey::apart("viewerplay");
        crate::monkey::furnish(true, "dark");
        let mut n = 0;
        for p in std::fs::read_dir(&d).unwrap().flatten().map(|f| f.path()).filter(|p| matches!(kind(p), Some(Kind::Video | Kind::Music))) {
            let (h, v) = window(&PathBuf::from(p.to_string_lossy().replace('/', "\\")), 1.0).unwrap();
            v.borrow_mut().louder(0.0, true);
            let at = || v.borrow().play.as_ref().map_or(-1.0, |e| e.at());
            until("a length", || v.borrow().play.as_ref().is_some_and(|e| e.long() > 0.0));
            v.borrow_mut().pause();
            until("a second played", || at() > 1.0);
            assert_eq!(v.borrow().shape.is_some(), kind(&p) == Some(Kind::Video), "{}", p.display());
            if let Some((w, h)) = v.borrow().shape { let r = win::rect_of(v.borrow().stage); let (a, b) = ((r.right - r.left) as f32 / (r.bottom - r.top) as f32, w as f32 / h as f32); assert!((a - b).abs() < 0.02, "the video keeps its shape: {a} {b}"); }
            v.borrow_mut().pause(); pump(200);
            let still = at(); pump(400);
            assert!((at() - still).abs() < 0.05, "it stands: {still} {}", at());
            v.borrow_mut().seek_by(2.0);
            until("a jump", || at() > still + 1.5);
            println!("{} {still:.2} {:.2}", p.display(), at());
            win::close(h);
            n += 1;
        }
        assert!(n > 0);
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn viewer_holds() {
        crate::monkey::apart("viewerhold");
        let d = std::env::temp_dir().join(format!("hyper-viewerhold-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in 0..24 { bmp(&d.join(format!("{}{n}.bmp", crate::monkey::ODD[n % 9].trim())), 40 + n as i32 * 90, 900 - n as i32 * 30); }
        for n in ["x.png", "y.mp4", "z.mp3"] { std::fs::write(d.join(n), "broken").unwrap(); }
        save::tests::film(&d.join("w.mp4"), (320, 200), 2, 0);
        for (seed, (linux, theme, w, h)) in [(true, "dark", 960, 640), (false, "light", 520, 340), (true, "light", 1900, 1000)].into_iter().enumerate() {
            crate::monkey::furnish(linux, theme);
            let (me, v) = window(&d.join("x.png"), 1.0).unwrap();
            unsafe { let _ = SetWindowPos(me, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
            pump(200);
            crate::monkey::play(me, (w, h), seed as u64 + 71, 500);
            win::close(me);
            drop(v);
            // The same in the editor of a clip. It opens again when a key has closed it.
            let (me, v) = window(&d.join("w.mp4"), 1.0).unwrap();
            unsafe { let _ = SetWindowPos(me, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
            for round in 0..25 {
                if !unsafe { IsWindow(Some(me)) }.as_bool() { break; }
                if v.borrow().clip.is_none() { let n = v.borrow().list.iter().position(|p| p.ends_with("w.mp4")); if let Some(n) = n { v.borrow_mut().show(n); until("its size", || v.borrow().shape.is_some()); v.borrow_mut().clip_begin(); } }
                crate::monkey::play(me, (w, h), seed as u64 * 100 + round + 171, 40);
            }
            win::close(me);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Readme picture
    #[test]
    #[ignore = "only draws, for the readme"]
    fn for_the_readme() {
        crate::monkey::apart("viewerreadme");
        crate::monkey::furnish(true, "dark");
        let d = crate::monkey::Album::new("Photos");
        let (h, v) = window(&d.0.join("Last light.jpg"), 1.0).unwrap();
        v.borrow_mut().keep(|v| (v.strip, v.info) = (true, true));
        v.borrow_mut().changed();
        until("the picture", || v.borrow().shot.is_some());
        pump(1500);
        { let mut v = v.borrow_mut(); v.hover = None; v.paint(); v.surface.save("readme-viewer.bmp"); }
        win::close(h);
    }
    /// Renders every file in AB_FOLDER
    #[test]
    #[ignore = "only draws, for a look"]
    fn look() {
        let Some(d) = std::env::var_os("AB_FOLDER").map(PathBuf::from) else { return };
        crate::monkey::apart("viewerlook");
        crate::monkey::furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
        let first = std::fs::read_dir(&d).unwrap().flatten().map(|f| f.path()).find(|p| kind(p).is_some()).unwrap();
        let (h, v) = window(&PathBuf::from(first.to_string_lossy().replace('/', "\\")), 1.0).unwrap();
        v.borrow_mut().keep(|v| (v.strip, v.info) = (true, false));
        v.borrow_mut().changed();
        let n = v.borrow().list.len();
        for i in 0..n {
            v.borrow_mut().show(i);
            until("something", || { let v = v.borrow(); v.shot.is_some() || v.wrong.is_some() || v.play.is_some() });
            pump(900);
            { let mut v = v.borrow_mut(); if i == 1 { v.keep(|v| v.info = true); v.changed(); }
                if i == 2 { v.keep(|v| v.info = false); v.changed(); } v.hover = (i == 0).then_some(Hit::Right); v.paint(); println!("{} {:?} {:?} {:?}", v.path().display(), v.shape, v.play.as_ref().map(|p| p.long()), v.about.iter().take(5).collect::<Vec<_>>()); let name = v.path().file_name().unwrap().to_string_lossy().replace(['.', ' '], "-"); v.surface.save(&format!("view-{name}.bmp")); }
        }
        v.borrow_mut().show(0); pump(600);
        v.borrow_mut().whole_screen(); pump(200);
        { let mut v = v.borrow_mut(); v.paint(); v.float.save("view-lid.bmp"); v.surface.save("view-full.bmp"); }
        win::close(h);
    }
}
