//! hBrowser. The browser itself runs in the engine (`fox`). Here is only its start, and the small window that loads the engine the first time.
use crate::{
    config, files::ops, fox, shell::{self, sh},
    ui::{draw::*, kit::{self, Kit}, theme, win::{self, DONE, View}},
};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::Ole::OleInitialize, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::PCWSTR,
};

const CLASS: &str = "Hyper.Browser";
const STEP: u32 = win::APP + 160; // w: bytes that are there, l: all of them
const DONE_WITH: u32 = win::APP + 161; // w: Box<Result<(), String>>
const TOP: f32 = 44.0;

/// `--web [--private] [address]`, `--web renew [now]`: only looks for a newer engine
pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "renew") { unsafe { let _ = windows::Win32::System::Threading::SetPriorityClass(windows::Win32::System::Threading::GetCurrentProcess(), windows::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS); } return fox::renew(args.get(1).is_some_and(|a| a == "now")); }
    if args.iter().any(|a| a == "--clear") && fox::engine().is_some() { if let Err(e) = fox::clear() { crate::log(&format!("browser: {e}")); } return; }
    let private = args.iter().any(|a| a == "--private");
    let url = args.iter().filter(|a| *a != "--private").find_map(|a| fox::address(a));
    let mut why = None;
    if fox::engine().is_some() {
        match fox::start(private, url.as_deref()) { Ok(()) => return crate::sys::ourselves("--web renew"), Err(e) => { crate::log(&format!("browser: {e}")); why = Some(e.to_string()); } }
    }
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("Hyper.Browser") && let Some(h) = win::other(CLASS) { return win::call_over(h); }
    window(private, url, why, false);
}
/// hCord needs Discord's program, and asks for it in the same way
pub fn load_for_cord(why: Option<String>) { unsafe { let _ = OleInitialize(None); } if !crate::first("Hyper.Browser") && let Some(h) = win::other(CLASS) { return win::call_over(h); } window(false, None, why, true); }
fn window(private: bool, url: Option<String>, why: Option<String>, cord: bool) {
    let Ok(h) = made(0.0, private, url, why, cord).inspect_err(|e| crate::log(&format!("browser: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, SW_SHOWNORMAL); }
    win::focus(h);
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
fn said(e: std::io::Error) -> String { crate::log(&format!("browser: {e}")); if e.raw_os_error().is_some() { "The files could not be put in their place. Is there enough room?".into() } else { e.to_string() } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, /** And whether newer versions are looked for later */ Load(bool) }
struct Window { me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, /** Where the keys are */ focus: Option<Hit>, active: bool, private: bool, url: Option<String>, why: Option<String>, /** For hCord, not for the browser */ cord: bool, /** Bytes that are there, and all of them */ loads: Option<(usize, usize)> }
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32, private: bool, url: Option<String>, why: Option<String>, cord: bool) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(None, (580.0, 360.0), (580.0, 360.0), scale);
    let v = Window { me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, focus: None, active: true, private, url, why, cord, loads: None };
    let (h, v) = win::open(v, win::Style { class: "Hyper.Browser", title: "hBrowser", style: WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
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
    v.paint();
    Ok(h)
}
impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            let name = if self.cord { "hCord" } else { "hBrowser" };
            if let Some(i) = shell::icon(if self.cord { "own:cord" } else { "own:web" }, (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
            k.say(name, rect(42.0, 0.0, 160.0, TOP), medium(12.5), if self.active { t.strong } else { t.ash });
            let (x, w) = (34.0, self.w - 68.0);
            let mut y = TOP + 22.0;
            k.say(if self.loads.is_some() { if self.cord { "Downloading Discord's program" } else { "Downloading the browser engine" } } else if self.cord { "Download Discord's program" } else { "Download the browser engine" }, rect(x, y, w, 30.0), bold(20.0), t.strong);
            y += 40.0;
            let about = if self.cord { &*format!("hCord puts stereo, plugins and a look of its own into Discord's own program. That program comes from Discord (discordapp.net): {size}, and it has to be signed by Discord. hCord is not made or endorsed by Discord, and Discord's terms do not allow changed programs: it may close an account for that.", size = crate::cord::size()) } else { "hBrowser uses Gecko, the engine Mozilla makes for Firefox. It comes from download.mozilla.org: 90 MB to download, 320 MB on the disk, and its signature is checked. hBrowser is not made or endorsed by Mozilla." };
            y += c.lines(about, rect(x, y, w, 90.0), text(13.0), t.ash) + 10.0;
            if self.loads.is_none() && self.why.is_none() { y += c.lines(if self.cord { "Discord changes its program often, and closes security holes that way. With updates, updates.discord.com and api.github.com are asked once a day for newer versions of it and of hCord. Nothing about you is sent. Without updates it stays as it is today." } else { "Security holes in every engine are found and closed each month. With updates, product-details.mozilla.org is asked once a day for the newest version while you use it. Nothing about you is sent. Without updates the engine stays as it is today." }, rect(x, y, w, 90.0), text(13.0), t.ash) + 10.0; }
            if let Some(e) = &self.why { y += c.lines(e, rect(x, y, w, 40.0), text(12.5), t.warn) + 8.0; }
            match self.loads {
                Some((a, b)) => {
                    let part = if b > 0 { a as f32 / b as f32 } else { 0.0 };
                    let y = self.h - 62.0;
                    c.round(rect(x, y, w, 6.0), 3.0, t.raised);
                    if part > 0.0 { c.round(rect(x, y, (w * part).max(6.0), 6.0), 3.0, t.accent); }
                    let s = if b > 0 && a >= b { "Checking and unpacking".to_string() } else if b > 0 { format!("{} of {} MB", a >> 20, b >> 20) } else if self.cord { "Asking Discord".into() } else { "Asking Mozilla".into() };
                    k.say(&s, rect(x, y + 12.0, w, 22.0), text(12.0), t.ash);
                }
                None => {
                    let left = k.button("", "Download with updates", "", self.w - 34.0, self.h - 56.0, true, Hit::Load(true));
                    let left = k.button("", "Without updates", "", left - 8.0, self.h - 56.0, false, Hit::Load(false));
                    k.button("", "Not now", "", left - 8.0, self.h - 56.0, false, Hit::Close);
                }
            }
            let _ = y;
            k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
            // It has one size, so Minimise stands where other windows have Maximise
            let r = rect(self.w - 84.0, 0.0, 42.0, 30.0);
            c.fill(rect(self.w - 126.0, 0.0, 84.0, 30.0), t.back.a(1.0));
            if self.hover == Some(Hit::Min) { c.fill(r, t.over()); }
            c.glyph("\u{E921}", r, 9.5, if self.active { t.strong } else { t.ash });
            if let Some(f) = self.focus { k.ring(f); }
            hots = k.hots.take();
        });
        hots.retain(|h| h.1 != Hit::Max);
        for h in &mut hots { if h.1 == Hit::Min { h.0 = rect(self.w - 84.0, 0.0, 42.0, 30.0); } }
        self.hots = hots;
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn load(&mut self, newer: bool) {
        if self.loads.is_some() { return; }
        (self.loads, self.why, self.focus) = (Some((0, 0)), None, None);
        self.paint();
        if crate::DRY { return; }
        if let Err(e) = if self.cord { crate::cord::want_newer(newer) } else { fox::want_newer(newer) } { crate::log(&format!("browser: {e}")); }
        let (me, cord) = (self.me.0 as isize, self.cord);
        std::thread::spawn(move || {
            let at = std::cell::Cell::new(0);
            let on = |a: usize, b: usize| if a == b || a - at.get() > 1 << 20 { at.set(a); win::post(HWND(me as _), STEP, a, b as isize); };
            let r = if cord { crate::cord::newest().and_then(|l| crate::cord::load(&l, &on).map_err(said)) } else { fox::newest().and_then(|v| fox::load(&v, &on).map_err(said)) };
            win::post(HWND(me as _), DONE_WITH, Box::into_raw(Box::new(r)) as usize, 0);
        });
    }
    fn act(&mut self, h: Hit) { match h { Hit::Load(newer) => self.load(newer), Hit::Close => win::post(self.me, WM_CLOSE, 0, 0), Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => {} } }
    /// From one button to the next. Those of the title bar have keys of Windows.
    fn step(&mut self, back: bool) { let l: Vec<(Rect, Hit)> = self.hots.iter().filter(|h| h.0.y >= TOP).copied().collect(); self.focus = kit::step(&l, self.focus, back); self.paint(); }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
}
impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            STEP => { self.loads = Some((w.0, l.0 as usize)); self.paint(); }
            DONE_WITH => {
                let r = *unsafe { Box::from_raw(w.0 as *mut Result<(), String>) };
                self.loads = None;
                match r.and_then(|()| if self.cord { crate::cord::start(false).map_err(|e| e.to_string()) } else { fox::start(self.private, self.url.as_deref()).map_err(|e| e.to_string()) }) { Ok(()) => win::post(self.me, WM_CLOSE, 0, 0), Err(e) => { self.why = Some(e); self.paint(); } }
            }
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => { let r = kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|_| false)); return Some(if matches!(r.0 as u32, HTCLIENT | HTCAPTION) { r } else { LRESULT(HTCLIENT as isize) }); }
            WM_SIZE => if w.0 as u32 != SIZE_MINIMIZED { self.resize(); self.paint(); },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_MOUSEMOVE => { let h = self.hit(at); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN => self.paint(),
            WM_LBUTTONUP => if let Some(h) = self.hit(at) { self.act(h); },
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_TAB => self.step(win::held(VK_SHIFT)), VK_RETURN => self.act(self.focus.unwrap_or(Hit::Load(true))), VK_SPACE => if let Some(h) = self.focus { self.act(h); }, VK_ESCAPE => win::post(self.me, WM_CLOSE, 0, 0), _ => return None },
            WM_DESTROY => if !crate::DRY { unsafe { PostQuitMessage(0) } },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { if self.hit(win::spot(l, self.scale)).is_some() { IDC_HAND } else { IDC_ARROW } }
    fn touched(&mut self) { self.paint(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    #[test]
    fn says_what_it_loads() {
        monkey::apart("web");
        for (theme, cord) in [("dark", false), ("light", false), ("dark", true), ("light", true)] {
            monkey::furnish(true, theme);
            let h = made(1.0, false, None, None, cord).unwrap();
            let v = win::find(h).unwrap();
            for step in 0..4 {
                let mut b = v.borrow_mut();
                let v = unsafe { &mut *(&mut *b as *mut dyn View as *mut Window) };
                match step { 1 => v.why = Some("What arrived is not signed by Mozilla, so it was thrown away. Try again later, or in another network".into()), 2 => v.load(true), 3 => v.loads = Some((40 << 20, 86 << 20)), _ => {} }
                v.paint();
                let l = monkey::smudges(|| v.paint());
                assert!(l.is_empty(), "{theme} {step}: {l:?}");
                assert_eq!(v.hots.iter().filter(|h| matches!(h.1, Hit::Load(_))).count(), if step < 2 { 2 } else { 0 });
                v.surface.save(&format!("engine-{}{theme}-{step}.bmp", if cord { "cord-" } else { "" }));
                if step == 0 {
                    // Whoever has no mouse can also say no to updates, and sees where the keys are
                    let mut way = vec![];
                    for _ in 0..4 { v.message(WM_KEYDOWN, WPARAM(VK_TAB.0 as usize), LPARAM(0)); way.push(v.focus); }
                    assert_eq!(way, [Some(Hit::Load(true)), Some(Hit::Load(false)), Some(Hit::Close), Some(Hit::Load(true))]);
                    v.focus = Some(Hit::Load(false));
                    v.paint();
                    v.surface.save(&format!("engine-{}{theme}-keys.bmp", if cord { "cord-" } else { "" }));
                    v.focus = None;
                }
            }
            win::close(h);
        }
    }
}
