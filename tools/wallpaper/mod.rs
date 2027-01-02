//! Animated wallpaper. A process of its own that draws between the wallpaper and the desktop icons, and stands still whenever nobody can see it.
use crate::{config::{self, cfg}, sys::{look, media::Pixels, walls}, ui::{wall::{self, Gpu, PHOTO, Say}, win::{self, Screen, Style, View}}, viewer::{picture, play::Player}};
use std::{path::{Path, PathBuf}, time::Instant};
use windows::{
    Win32::{Foundation::*, Graphics::{Direct3D11::*, Dxgi::{Common::*, *}, Gdi::{GetDeviceCaps, GetDC, MapWindowPoints, ReleaseDC, VREFRESH}}, System::{Com::*, Power::*, StationsAndDesktops::*, SystemServices::GUID_CONSOLE_DISPLAY_STATE, Threading::*}, UI::WindowsAndMessaging::*},
    core::{Interface, w},
};

pub const RELOAD: u32 = win::APP + 1;
const FILM: u32 = win::APP + 2;
/// How often it looks whether somebody can see it, while it moves and while it stands still
const LOOK: u32 = 600;
const REST: u32 = 1500;
/// The same with the display off. Windows says when it is on again, so this is only for a hub that is gone.
const DARK: u32 = 10_000;
/// Pictures per second while it follows the pointer
const QUICK: u32 = 30;
/// Without a hub for this long it ends
const ALONE: u128 = 15_000;

pub fn window() -> HWND { unsafe { FindWindowW(w!("Hyper.Alive"), None).unwrap_or_default() } }
/// From the hub: starts, tells or ends the process, as the options say
pub fn want() {
    if crate::DRY { return; }
    let h = window();
    if !cfg().on("wall_live") { win::post(h, WM_CLOSE, 0, 0); } else if h.is_invalid() { crate::sys::ourselves("--wallpaper"); } else { win::post(h, RELOAD, 0, 0); }
}
pub fn end() { win::post(window(), WM_CLOSE, 0, 0); }

/// What a screen shows
#[derive(Clone, PartialEq, Debug)]
enum Show { Motif { kind: usize, seed: u32 }, Picture(PathBuf, usize), Film(PathBuf) }
/// Videos in a folder and in its subfolders, which is how Wallpaper Engine keeps them
pub fn films(p: &Path) -> Vec<PathBuf> {
    let film = |p: &Path| p.extension().is_some_and(|e| ["mp4", "webm", "mkv", "mov", "m4v", "wmv"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    if p.is_file() { return if film(p) { vec![p.into()] } else { vec![] }; }
    let inside = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()).collect::<Vec<_>>();
    let mut l: Vec<PathBuf> = inside(p).into_iter().take(4000).flat_map(|f| if f.is_dir() { inside(&f) } else { vec![f] }).filter(|f| film(f)).collect();
    l.sort();
    l
}
fn shows(n: usize, s: &Screen) -> Option<Show> {
    let c = cfg();
    let film = PathBuf::from(c.get("wall_film"));
    if !film.as_os_str().is_empty() {
        let l = films(&film);
        // A folder shows another one every hour
        let turn = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 3600) as usize;
        if !l.is_empty() { return Some(Show::Film(l[(turn + n) % l.len()].clone())); }
    }
    // The effect: a certain one, or what suits the picture
    let fx = |suits: &str| wall::effect(match c.get("wall_fx") { "match" => if suits.is_empty() || !crate::ui::dark() && matches!(suits, "stars" | "glow") { "dust" } else { suits }, x => x });
    let motif = |id: &str| wall::KINDS.iter().position(|k| k.id == id);
    if walls::on() {
        let l = walls::shown(crate::ui::dark());
        let p = l.get(n % l.len().max(1))?;
        if p.kind == walls::PAINTED && let Some((id, seed)) = p.id.split_once('-') && let Some(kind) = motif(id) { return Some(Show::Motif { kind, seed: seed.parse().unwrap_or(1) }); }
        if !p.film.is_empty() && Path::new(&p.film).is_file() { return Some(Show::Film(p.film.clone().into())); }
        return Some(Show::Picture(p.path(), fx(if p.fx.is_empty() { walls::suits(&[], &p.kind, &p.id) } else { &p.fx })));
    }
    // That of a template stands still
    if c.wall_kind() == "template" { return None; }
    if let Some(kind) = motif(c.get("wall")) { return Some(Show::Motif { kind, seed: c.wall_seed }); }
    look::path_on(s).map(|p| Show::Picture(p.into(), fx("")))
}

struct Blank;
impl View for Blank { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { if m == WM_NCHITTEST { Some(LRESULT(HTTRANSPARENT as isize)) } else { None } } }
/// Puts a window between the wallpaper and the icons
fn behind(h: HWND, s: &Screen) -> bool {
    unsafe {
        let Ok(desk) = FindWindowW(w!("Progman"), None) else { return false };
        // Since 24H2 the icons are a layered child of Progman. Before, a message splits off a window for the wallpaper.
        let layered = |desk: HWND| WINDOW_EX_STYLE(GetWindowLongW(desk, GWL_EXSTYLE) as u32).contains(WS_EX_NOREDIRECTIONBITMAP);
        let (to, after) = if layered(desk) && let Ok(icons) = FindWindowExW(Some(desk), None, w!("SHELLDLL_DefView"), None) { (desk, icons) } else {
            SendMessageTimeoutW(desk, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
            extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
                unsafe { if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() && let Ok(w) = FindWindowExW(None, Some(h), w!("WorkerW"), None) { *(l.0 as *mut HWND) = w; return false.into(); } }
                true.into()
            }
            let mut w = HWND::default();
            let _ = EnumWindows(Some(each), LPARAM(&mut w as *mut HWND as isize));
            if w.is_invalid() { return false; }
            (w, HWND_TOP)
        };
        under(h, to, after, s)
    }
}
fn under(h: HWND, to: HWND, after: HWND, s: &Screen) -> bool {
    unsafe {
        SetWindowLongW(h, GWL_STYLE, (WS_CHILD | WS_CLIPSIBLINGS).0 as i32);
        SetWindowLongW(h, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY).0 as i32);
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        if SetParent(h, Some(to)).is_err() { return false; }
        let mut p = [POINT { x: s.all.left, y: s.all.top }];
        MapWindowPoints(None, Some(to), &mut p);
        SetWindowPos(h, Some(after), p[0].x, p[0].y, s.all.right - s.all.left, s.all.bottom - s.all.top, SWP_NOACTIVATE | SWP_FRAMECHANGED).is_ok()
    }
}

struct Stage { me: HWND, screen: Screen, show: Show, chain: Option<(IDXGISwapChain1, ID3D11RenderTargetView, (u32, u32))>, photo: Option<ID3D11ShaderResourceView>, film: Option<Player>, say: Say, fps: u32, /** Seconds shown so far */ time: f32, plays: bool, /** Still on its way to the pointer */ follows: bool }
impl Stage {
    fn open(gpu: &mut Gpu, screen: Screen, show: Show, place: impl Fn(HWND, &Screen) -> bool, tell: HWND, turn: usize) -> Result<Stage, String> {
        let e = |e: windows::core::Error| e.message();
        let (h, _) = win::open(Blank, Style { class: "Hyper.Alive.Stage", title: "", style: WS_POPUP, ex: WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, rect: screen.all, owner: None }).map_err(e)?;
        if !place(h, &screen) { win::close(h); return Err("the desktop could not be found".into()); }
        let (w, high) = ((screen.all.right - screen.all.left) as u32, (screen.all.bottom - screen.all.top) as u32);
        let c = cfg();
        let (part, fps) = match &show { Show::Motif { kind, .. } => (wall::KINDS[*kind].part, wall::KINDS[*kind].fps), Show::Picture(_, fx) => (1.0, wall::FX[*fx].2), Show::Film(_) => (1.0, 24) };
        let fps = match c.get("wall_live_rate") { "calm" => fps / 2 + 1, "smooth" => fps * 3 / 2, _ => fps };
        let mut s = Stage { me: h, screen, chain: None, photo: None, film: None, say: Say::default(), fps, time: 0.0, plays: true, follows: false, show };
        let seed = if let Show::Motif { seed, .. } = s.show { seed } else { 1 };
        let size = ((w as f32 * part) as u32, (high as f32 * part) as u32);
        s.say = Say::new(size.0, size.1, seed, crate::ui::wall::inks(crate::ui::dark()));
        let r = match &s.show {
            Show::Film(p) => Player::open(p, h, tell, FILM, turn).map(|p| { p.loud(0.0, true); p.again(true); s.film = Some(p); }).map_err(e),
            Show::Picture(p, fx) => fitting(p, w, high).ok_or("the picture cannot be read".to_string()).and_then(|mut p| { let white = !crate::ui::dark(); s.say.fx = *fx as f32; s.say.deep = c.on("wall_depth") as u32 as f32; if let Some(i) = crate::sys::media::strongest(&p.data) { s.say.ink = [16, 8, 0].map(|n| (i >> n & 255) as f32 / 255.0); } wall::depth(&mut p, white); gpu.picture(&p).map_err(e) }).and_then(|v| { s.photo = Some(v); chain(gpu, h, size).map_err(e) }).map(|c| s.chain = Some(c)),
            Show::Motif { kind, .. } => gpu.bake(*kind, size, &s.say).and_then(|b| { s.photo = b; chain(gpu, h, size) }).map(|c| s.chain = Some(c)).map_err(e),
        };
        if let Err(e) = r { win::close(h); return Err(e); }
        Ok(s)
    }
    fn draw(&mut self, gpu: &mut Gpu) -> windows::core::Result<()> {
        let Some((chain, view, size)) = &self.chain else { return Ok(()) };
        self.say.time = self.time;
        gpu.draw(if let Show::Motif { kind, .. } = self.show { kind } else { PHOTO }, view, *size, &self.say, self.photo.as_ref())?;
        unsafe { chain.Present(0, DXGI_PRESENT(0)).ok() }
    }
    /// Looks for the pointer, also between two pictures
    fn look(&mut self, step: f32) { if self.say.deep > 0.0 && self.chain.is_some() { self.follows = look_at(&mut self.say.eye, &self.screen, step); } }
    /// Few pictures while everything only drifts, more while it follows the pointer
    fn rate(&self) -> u32 { if self.follows { self.fps.max(QUICK) } else { self.fps } }
    fn play(&mut self, on: bool) { if on != self.plays { self.plays = on; if let Some(f) = &self.film { f.play(on); } } }
    /// The film is ready: fills the screen, and the edges are cut off
    fn filmed(&self) {
        let (w, h) = (self.screen.all.right - self.screen.all.left, self.screen.all.bottom - self.screen.all.top);
        if let Some(f) = &self.film && let Some((fw, fh)) = f.shape() { let k = (w as f32 / fw as f32).max(h as f32 / fh as f32); f.fill(w, h, w as f32 / k / fw as f32, h as f32 / k / fh as f32); f.play(self.plays); }
    }
}
impl Drop for Stage { fn drop(&mut self) { self.film = None; self.chain = None; if unsafe { IsWindow(Some(self.me)) }.as_bool() { win::hide(self.me); win::close(self.me); } } }

fn fitting(p: &Path, w: u32, h: u32) -> Option<Pixels> { walls::filled(picture::read(p).ok()?.film.into_iter().next()?.0, w, h) }
fn chain(gpu: &Gpu, h: HWND, (w, high): (u32, u32)) -> windows::core::Result<(IDXGISwapChain1, ID3D11RenderTargetView, (u32, u32))> {
    unsafe {
        let device: IDXGIDevice1 = gpu.device.cast()?;
        device.SetMaximumFrameLatency(1)?;
        let factory: IDXGIFactory2 = device.GetAdapter()?.GetParent()?;
        // Smaller than the window, stretched on its way to the screen
        let d = DXGI_SWAP_CHAIN_DESC1 { Width: w.max(1), Height: high.max(1), Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
        let c = factory.CreateSwapChainForHwnd(&gpu.device, h, &d, None, None).or_else(|_| factory.CreateSwapChainForHwnd(&gpu.device, h, &DXGI_SWAP_CHAIN_DESC1 { SwapEffect: DXGI_SWAP_EFFECT_DISCARD, BufferCount: 1, ..d }, None, None))?;
        let _ = factory.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
        let mut v = None;
        gpu.device.CreateRenderTargetView(&c.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut v))?;
        Ok((c, v.ok_or(E_FAIL)?, (w.max(1), high.max(1))))
    }
}

/// Top-level window that the hub talks to
struct Ear { news: Option<u32>, films: Vec<usize>, dark: bool }
impl View for Ear {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            RELOAD | WM_CLOSE | WM_DISPLAYCHANGE => { self.news = Some(m); Some(LRESULT(0)) }
            // canplay
            FILM => { if w.0 == 14 { self.films.push(l.0 as usize); } Some(LRESULT(0)) }
            WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => { self.news = Some(RELOAD); None }
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => { let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) }; if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE { self.dark = s.Data[0] == 0; self.news = self.news.or((!self.dark).then_some(WM_NULL)); } Some(LRESULT(1)) }
            _ => None,
        }
    }
}

/// Somebody drags a window or makes one larger. It is to have all of the graphics card.
fn dragged() -> bool { let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() }; unsafe { GetGUIThreadInfo(0, &mut i) }.is_ok() && i.flags.contains(GUI_INMOVESIZE) }
/// Nobody is at the desktop: locked, screen off, remote, or on battery
fn asleep(dark: bool) -> bool {
    unsafe {
        if dark || GetSystemMetrics(SM_REMOTESESSION) != 0 { return true; }
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p).is_ok() && p.ACLineStatus == 0 && !cfg().on("wall_live_battery") { return true; }
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) { Ok(d) => { let _ = CloseDesktop(d); false } Err(_) => true }
    }
}
/// How much of a screen is free of windows, 0 to 1. Several small windows can hide it as well as a large one.
fn free(s: &Screen, desktop: impl Fn(HWND) -> bool) -> f32 {
    const N: (i32, i32) = (14, 8);
    let (w, h) = (s.work.right - s.work.left, s.work.bottom - s.work.top);
    let mut n = 0;
    for i in 0..N.0 * N.1 {
        let p = POINT { x: s.work.left + (i % N.0 * 2 + 1) * w / (N.0 * 2), y: s.work.top + (i / N.0 * 2 + 1) * h / (N.1 * 2) };
        n += desktop(unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) }) as i32;
    }
    n as f32 / (N.0 * N.1) as f32
}
fn hidden(s: &Screen) -> bool { free(s, |h| matches!(win::class_of(h).as_str(), "Progman" | "WorkerW")) < 0.06 }
/// Nobody has touched the PC for three minutes
fn away() -> bool { use windows::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}}; let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; unsafe { GetLastInputInfo(&mut i).as_bool() && GetTickCount().wrapping_sub(i.dwTime) > 180_000 } }
/// Whether other programs need the processor. Starts at 80 %, ends below 60 %.
#[derive(Default)]
struct Busy { idle: u64, all: u64, on: bool }
impl Busy {
    fn look(&mut self) -> bool {
        let (mut i, mut k, mut u) = Default::default();
        if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_err() { return false; }
        let long = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        self.told(long(i), long(k) + long(u))
    }
    fn told(&mut self, idle: u64, all: u64) -> bool {
        let (di, da) = (idle.saturating_sub(self.idle), all.saturating_sub(self.all));
        if self.all > 0 && da > 0 { let load = 1.0 - di as f32 / da as f32; self.on = load > if self.on { 0.6 } else { 0.8 }; }
        (self.idle, self.all) = (idle, all);
        self.on
    }
}
/// Follows the pointer softly. On another screen it goes back to the middle. `true`: it is not there yet.
fn look_at(eye: &mut [f32; 2], s: &Screen, step: f32) -> bool {
    let (mut p, r) = (POINT::default(), s.all);
    let here = unsafe { GetCursorPos(&mut p) }.is_ok() && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
    let part = |v: i32, a: i32, b: i32| (v - a) as f32 / (b - a).max(1) as f32 * 2.0 - 1.0;
    let to = if here { [part(p.x, r.left, r.right), -part(p.y, r.top, r.bottom)] } else { [0.0; 2] };
    let mut far = 0.0f32;
    for (e, t) in eye.iter_mut().zip(to) { far = far.max((t - *e).abs()); *e += (t - *e) * (1.0 - (-step * 3.2).exp()); }
    far > 0.04
}
/// Milliseconds between frames, a whole number of screen refreshes, so that it runs evenly
fn pace(fps: u32, refresh: u32) -> f32 { let r = if refresh < 24 { 60 } else { refresh } as f32; (r / fps.clamp(1, 60) as f32).round().max(1.0) * 1000.0 / r }

fn build(me: HWND, gpu: &mut Option<Gpu>, old: Vec<Stage>) -> Vec<Stage> {
    let mut old = old;
    let screens = win::screens();
    let want: Vec<(Screen, Show)> = screens.iter().enumerate().take(6).filter_map(|(n, s)| Some((*s, shows(n, s)?))).collect();
    // What stays the same goes on
    let mut l = vec![];
    for (n, (s, show)) in want.into_iter().enumerate() {
        let inks = crate::ui::wall::inks(crate::ui::dark());
        if let Some(i) = old.iter().position(|o| o.screen == s && o.show == show && unsafe { IsWindow(Some(o.me)) }.as_bool() && (o.say.white > 0.5) == inks.white && o.say.deep == if matches!(o.show, Show::Picture(..)) { cfg().on("wall_depth") as u32 as f32 } else { 0.0 }) { l.push(old.remove(i)); continue; }
        if gpu.is_none() { *gpu = Gpu::new().ok(); }
        let Some(g) = gpu.as_mut() else { return vec![] };
        match Stage::open(g, s, show, behind, me, n) {
            Ok(mut x) => {
                if let Err(e) = x.draw(g) { crate::log(&format!("animated wallpaper: {}", e.message())); }
                unsafe { let _ = ShowWindow(x.me, SW_SHOWNA); }
                l.push(x);
            }
            Err(e) => crate::log(&format!("animated wallpaper: {e}")),
        }
    }
    drop(old);
    crate::trim();
    l
}

pub fn run() {
    if !crate::first("Hyper.Alive") { return; }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        // Efficiency mode of Windows 11
        let eco = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED };
        let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &eco as *const _ as _, size_of_val(&eco) as u32);
        let Ok((me, ear)) = win::open(Ear { news: None, films: vec![], dark: false }, Style { class: "Hyper.Alive", title: "", style: WS_POPUP, ex: WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, rect: RECT::default(), owner: None }) else { return };
        let power = RegisterPowerSettingNotification(HANDLE(me.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let Ok(timer) = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) else { return };
        let rate = || { let d = GetDC(None); let n = GetDeviceCaps(Some(d), VREFRESH); ReleaseDC(None, d); n.max(0) as u32 };
        let mut refresh = rate();
        let mut gpu = None;
        let mut stages = build(me, &mut gpu, vec![]);
        let (mut looked, mut hub, mut hour, mut wait) = (None::<Instant>, Instant::now(), Instant::now(), 0.0f32);
        let (mut last, mut busy) = (Instant::now(), Busy::default());
        loop {
            let every = if ear.borrow().dark { DARK } else if wait > 0.0 { LOOK } else { REST };
            if looked.is_none_or(|t| t.elapsed().as_millis() >= every as u128) {
                looked = Some(Instant::now());
                if !win::hub().is_invalid() { hub = Instant::now(); } else if hub.elapsed().as_millis() > ALONE { break; }
                let asleep = busy.look() || away() || asleep(ear.borrow().dark);
                for s in &mut stages { let on = !asleep && !hidden(&s.screen); s.play(on); }
                // Explorer has restarted and took the windows with it, or a folder of videos has another turn
                if stages.iter().any(|s| !IsWindow(Some(s.me)).as_bool()) || stages.is_empty() && hour.elapsed().as_secs() > 20 || hour.elapsed().as_secs() > 600 { hour = Instant::now(); stages = build(me, &mut gpu, stages); wait = 0.0; }
            }
            let now = stages.iter().filter(|s| s.plays && s.chain.is_some()).map(Stage::rate).max().map_or(0.0, |f| pace(f, refresh));
            if now != wait { wait = now; last = Instant::now(); if wait > 0.0 { let _ = SetWaitableTimer(timer, &-((wait * 10_000.0) as i64), 0, None, None, false); } else { let _ = CancelWaitableTimer(timer); crate::trim(); } }
            let r = MsgWaitForMultipleObjectsEx(Some(&[timer][..if wait > 0.0 { 1 } else { 0 }]), every, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if wait > 0.0 && r == WAIT_OBJECT_0 {
                let _ = SetWaitableTimer(timer, &-((wait * 10_000.0 - last.elapsed().as_micros() as f32 * 10.0 % (wait * 10_000.0)).max(10_000.0) as i64), 0, None, None, false);
                let step = last.elapsed().as_secs_f32().min(0.1);
                last = Instant::now();
                if !dragged() { for s in stages.iter_mut().filter(|s| s.plays) { s.time += step; s.look(step); if let Some(g) = &mut gpu && let Err(e) = s.draw(g) { crate::log(&format!("animated wallpaper: {}", e.message())); (gpu, looked) = (None, None); break; } } }
                if gpu.is_none() { stages.clear(); std::thread::sleep(std::time::Duration::from_secs(2)); stages = build(me, &mut gpu, vec![]); wait = 0.0; }
            }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
            let (news, films) = { let mut e = ear.borrow_mut(); (e.news.take(), std::mem::take(&mut e.films)) };
            for n in films { if let Some(s) = stages.get(n) { s.filmed(); } }
            match news { Some(WM_CLOSE) => break, Some(WM_NULL) => looked = None, Some(_) => { refresh = rate(); config::reload(); walls::again(); stages = build(me, &mut gpu, stages); (looked, wait) = (None, 0.0); } None => {} }
        }
        stages.clear();
        if let Ok(p) = power { let _ = UnregisterPowerSettingNotification(p); }
        let _ = CloseHandle(timer);
        win::close(me);
        win::forget();
        CoUninitialize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, ui::wall::{BLACK, KINDS}};
    struct Desk;
    impl View for Desk { fn message(&mut self, _: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { None } }
    #[test]
    fn even_steps() {
        for (fps, refresh, want) in [(30, 60, 33.33), (30, 143, 34.97), (24, 60, 50.0), (15, 144, 69.44), (60, 60, 16.67), (30, 0, 33.33)] { assert!((pace(fps, refresh) - want).abs() < 0.1, "{fps} at {refresh}: {}", pace(fps, refresh)); }
    }
    #[test]
    fn finds_films_like_wallpaper_engine_keeps_them() {
        let d = std::env::temp_dir().join(format!("hyper-films-{}", std::process::id()));
        std::fs::create_dir_all(d.join("123")).unwrap();
        for f in ["a.mp4", "b.txt", r"123\rain.WEBM", r"123\project.json"] { std::fs::write(d.join(f), "x").unwrap(); }
        assert_eq!(films(&d), [d.join(r"123\rain.WEBM"), d.join("a.mp4")]);
        assert!(films(&d.join("b.txt")).is_empty() && films(&d.join("a.mp4")).len() == 1 && films(&d.join("none")).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A stand-in for the desktop: the window goes under the icons, draws, and takes no clicks
    #[test]
    fn stands_behind_the_icons() {
        monkey::apart("alive");
        let s = monkey::furnish(true, "dark");
        let style = |class, ex| Style { class, title: "", style: WS_POPUP | WS_CLIPCHILDREN, ex, rect: s.all, owner: None };
        let (desk, _) = win::open(Desk, style("Hyper.Test.Desk", WS_EX_NOREDIRECTIONBITMAP)).unwrap();
        let (icons, _) = win::open(Desk, style("Hyper.Test.Icons", WS_EX_LAYERED)).unwrap();
        unsafe { SetWindowLongW(icons, GWL_STYLE, (WS_CHILD | WS_VISIBLE).0 as i32); SetParent(icons, Some(desk)).unwrap(); let _ = ShowWindow(desk, SW_SHOWNA); }
        let mut g = Gpu::new().unwrap();
        std::fs::create_dir_all(config::home()).unwrap();
        let photo = config::home().join("alive-photo.jpg");
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let p = wall::paint("saturn", 640, 360, 3, BLACK);
        picture::save((p.w, p.h, &p.data), &photo).unwrap();
        for show in [Show::Motif { kind: 0, seed: 3 }, Show::Motif { kind: 5, seed: 3 }, Show::Picture(photo.clone(), wall::effect("petals")), Show::Picture(photo.clone(), wall::effect("rain"))] {
            let mut st = Stage::open(&mut g, s, show, |h, s| under(h, desk, icons, s), HWND::default(), 0).unwrap();
            unsafe {
                let _ = ShowWindow(st.me, SW_SHOWNA);
                assert_eq!((GetParent(st.me).unwrap(), GetWindow(icons, GW_HWNDNEXT).unwrap(), win::rect_of(st.me)), (desk, st.me, s.all));
                assert_eq!(SendMessageW(st.me, WM_NCHITTEST, None, None).0, HTTRANSPARENT as isize);
            }
            for n in 0..5 { st.time = n as f32; st.draw(&mut g).unwrap(); }
            let h = st.me;
            drop(st);
            assert!(!unsafe { IsWindow(Some(h)) }.as_bool());
        }
        win::close(icons); win::close(desk);
    }
    #[test]
    fn follows_the_pointer_softly() {
        let s = win::screens()[0];
        let far = Screen { all: RECT { left: -9000, top: -9000, right: -8000, bottom: -8000 }, ..s };
        let mut eye = [1.0, -0.6];
        assert!(look_at(&mut eye, &far, 1.0 / 24.0));
        assert!(eye[0] > 0.8 && eye[0] < 1.0, "no jump: {eye:?}");
        for _ in 0..90 { look_at(&mut eye, &far, 1.0 / 24.0); }
        assert!(!look_at(&mut eye, &far, 1.0 / 24.0), "and then it needs few pictures again");
        assert!(eye.iter().all(|e| e.abs() < 0.01), "back to the middle, the pointer is on another screen");
        for _ in 0..90 { look_at(&mut eye, &s, 1.0 / 24.0); }
        assert!(eye.iter().all(|e| (-1.0..=1.0).contains(e)));
    }
    #[test]
    fn stands_still_when_others_need_the_pc() {
        let mut b = Busy::default();
        let (mut idle, mut all) = (1000, 5000);
        let mut at = |load: u64| { idle += 100 - load; all += 100; b.told(idle, all) };
        assert!(!at(50) && !at(75) && at(90) && at(70) && !at(50) && !at(75), "on above 80 %, off below 60 %");
    }
    /// Windows that cover a screen only together
    #[test]
    fn sees_how_much_is_free() {
        monkey::apart("alivefree");
        let s = win::screens()[0];
        let (w, h) = (s.work.right - s.work.left, s.work.bottom - s.work.top);
        let place = |l: i32, t: i32, r: i32, b: i32| { let (h, _) = win::open(Desk, Style { class: "Hyper.Test.Desk", title: "", style: WS_POPUP, ex: WS_EX_NOACTIVATE, rect: RECT { left: s.work.left + l, top: s.work.top + t, right: s.work.left + r, bottom: s.work.top + b }, owner: None }).unwrap(); unsafe { let _ = ShowWindow(h, SW_SHOWNA); } h };
        let ours = |h: HWND| win::class_of(h) != "Hyper.Test.Desk";
        assert!(free(&s, ours) > 0.99);
        let a = place(0, 0, w / 2, h);
        let half = free(&s, ours);
        assert!((half - 0.5).abs() < 0.1, "{half}");
        let b = place(w / 2, 0, w, h);
        assert!(free(&s, ours) < 0.01);
        win::close(a); win::close(b);
    }
    /// Processor time for ten seconds of each kind, without the desktop's own part
    #[test]
    #[ignore = "measures"]
    fn what_a_second_costs() {
        monkey::apart("alivecost");
        let s = monkey::furnish(true, "dark");
        let photo = config::home().join("alive-cost.jpg");
        std::fs::create_dir_all(config::home()).unwrap();
        let p = wall::paint("saturn", 1920, 1080, 3, BLACK);
        picture::save((p.w, p.h, &p.data), &photo).unwrap();
        let (desk, _) = win::open(Desk, Style { class: "Hyper.Test.Desk", title: "", style: WS_POPUP, ex: WINDOW_EX_STYLE(0), rect: s.all, owner: None }).unwrap();
        let used = || unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).unwrap(); ((k.dwLowDateTime as u64 + u.dwLowDateTime as u64) + ((k.dwHighDateTime as u64 + u.dwHighDateTime as u64) << 32)) as f32 / 10_000.0 };
        let mut g = Gpu::new().unwrap();
        for (n, k) in wall::FX.iter().enumerate() {
            let mut st = Stage::open(&mut g, s, Show::Picture(photo.clone(), n), |h, s| under(h, desk, HWND_TOP, s), HWND::default(), 0).unwrap();
            unsafe { let _ = ShowWindow(st.me, SW_SHOWNA); let _ = ShowWindow(desk, SW_SHOWNA); }
            let (a, count) = (used(), 60);
            for i in 0..count { st.time = i as f32 / 20.0; st.draw(&mut g).unwrap(); std::thread::sleep(std::time::Duration::from_millis(8)); }
            let each = (used() - a) / count as f32;
            println!("{:7} {each:5.2} ms each, {:2} a second: {:4.1} % of one core", k.0, st.fps, each * st.fps as f32 / 10.0);
        }
        win::close(desk);
    }
    /// Time per frame on the graphics card, in the size and number used for the animation
    #[test]
    #[ignore = "measures"]
    fn what_a_frame_costs() {
        let mut g = Gpu::new().unwrap();
        for (n, k) in KINDS.iter().enumerate() {
            let size = ((1920.0 * k.part) as u32, (1080.0 * k.part) as u32);
            let ms = wall::cost(&mut g, n, size, &Say::new(size.0, size.1, 3, BLACK), None);
            println!("{:9} {:4} x {:4}  {ms:6.2} ms, {} fps: {:4.1} % of the graphics card", k.id, size.0, size.1, k.fps, ms * k.fps as f32 / 10.0);
        }
    }
}
