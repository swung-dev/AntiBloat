//! BloatBrowser. The browser itself runs in the engine (`fox`). Here is only its start, and the small window that loads the engine the first time.
use crate::{
    config, cord::App, files::ops, fox, shell::{self, sh},
    ui::{draw::*, kit::{self, Kit}, theme, win::{self, DONE, View}},
};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::Ole::OleInitialize, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::PCWSTR,
};

const CLASS: &str = "AntiBloat.Browser";
const STEP: u32 = win::APP + 160; // w: bytes that are there, l: all of them
const DONE_WITH: u32 = win::APP + 161; // w: Box<Result<(), String>>
const TOP: f32 = 44.0;

/// `--web [--private] [address]`, `--web renew`: only looks for a newer engine
pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "renew") { unsafe { let _ = windows::Win32::System::Threading::SetPriorityClass(windows::Win32::System::Threading::GetCurrentProcess(), windows::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS); } return fox::renew(); }
    let private = args.iter().any(|a| a == "--private");
    let url = args.iter().filter(|a| *a != "--private").find_map(|a| fox::address(a));
    let mut why = None;
    if fox::engine().is_some() {
        match fox::start(private, url.as_deref()) { Ok(()) => return crate::sys::ourselves("--web renew"), Err(e) => { crate::log(&format!("browser: {e}")); why = Some(e.to_string()); } }
    }
    unsafe { let _ = OleInitialize(None); }
    if !crate::first("AntiBloat.Browser") && let Some(h) = win::other(CLASS) { return win::call_over(h); }
    window(private, url, why, None);
}
/// BloatCord and BloatGram need the same engine
pub fn load_for(app: App) { if !crate::first("AntiBloat.Browser") && let Some(h) = win::other(CLASS) { return win::call_over(h); } window(false, None, None, Some(app)); }
fn window(private: bool, url: Option<String>, why: Option<String>, page: Option<App>) {
    let Ok(h) = made(0.0, private, url, why, page).inspect_err(|e| crate::log(&format!("browser: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, SW_SHOWNORMAL); }
    win::focus(h);
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Load }
struct Window { me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, private: bool, url: Option<String>, why: Option<String>, /** Not for the browser, but for one of these */ page: Option<App>, /** Bytes that are there, and all of them */ loads: Option<(usize, usize)> }
/// `scale`: only for tests, 0 uses the screen's
fn made(scale: f32, private: bool, url: Option<String>, why: Option<String>, page: Option<App>) -> windows::core::Result<HWND> {
    let (s, place) = kit::place(None, (560.0, 330.0), (560.0, 330.0), scale);
    let v = Window { me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, private, url, why, page, loads: None };
    let (h, v) = win::open(v, win::Style { class: "AntiBloat.Browser", title: "BloatBrowser", style: WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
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
            let name = self.page.map_or("BloatBrowser", App::name);
            if let Some(i) = shell::icon(self.page.map_or("own:web", App::tile), (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
            k.say(name, rect(42.0, 0.0, 160.0, TOP), medium(12.5), if self.active { t.strong } else { t.ash });
            let (x, w) = (34.0, self.w - 68.0);
            let mut y = TOP + 22.0;
            k.say(if self.loads.is_some() { "Loading the engine" } else { "One thing is missing: the engine" }, rect(x, y, w, 30.0), bold(20.0), t.strong);
            y += 40.0;
            let about = format!("{name} runs on Gecko, the engine of Firefox. It is loaded from Mozilla once, about 90 MB, and its signature is checked. What nobody needs is taken out: reports, advertising, the account, the AI. Security updates come by themselves.");
            y += c.lines(&about, rect(x, y, w, 90.0), text(13.0), t.ash) + 14.0;
            if let Some(e) = &self.why { y += c.lines(e, rect(x, y, w, 40.0), text(12.5), t.warn) + 8.0; }
            match self.loads {
                Some((a, b)) => {
                    let part = if b > 0 { a as f32 / b as f32 } else { 0.0 };
                    let y = self.h - 62.0;
                    c.round(rect(x, y, w, 6.0), 3.0, t.raised);
                    if part > 0.0 { c.round(rect(x, y, (w * part).max(6.0), 6.0), 3.0, t.accent); }
                    let s = if b > 0 && a >= b { "Checking and unpacking".to_string() } else if b > 0 { format!("{} of {} MB", a >> 20, b >> 20) } else { "Asking Mozilla".into() };
                    k.say(&s, rect(x, y + 12.0, w, 22.0), text(12.0), t.ash);
                }
                None => { k.button("", if self.why.is_some() { "Try again" } else { "Load it" }, "", self.w - 34.0, self.h - 62.0, true, Hit::Load); }
            }
            let _ = y;
            k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
            hots = k.hots.take();
        });
        // It has one size
        hots.retain(|h| h.1 != Hit::Max);
        self.hots = hots;
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn load(&mut self) {
        if self.loads.is_some() { return; }
        (self.loads, self.why) = (Some((0, 0)), None);
        self.paint();
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || {
            let at = std::cell::Cell::new(0);
            let r = fox::newest().and_then(|v| fox::load(&v, &|a, b| if a == b || a - at.get() > 1 << 20 { at.set(a); win::post(HWND(me as _), STEP, a, b as isize); }).map_err(|e| { crate::log(&format!("browser: {e}")); if e.raw_os_error().is_some() { "The engine could not be put in its place. Is there enough room?".into() } else { e.to_string() } }));
            win::post(HWND(me as _), DONE_WITH, Box::into_raw(Box::new(r)) as usize, 0);
        });
    }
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
                match r.and_then(|()| if let Some(a) = self.page { crate::sys::ourselves(a.word()); Ok(()) } else { fox::start(self.private, self.url.as_deref()).map_err(|e| e.to_string()) }) { Ok(()) => win::post(self.me, WM_CLOSE, 0, 0), Err(e) => { self.why = Some(e); self.paint(); } }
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
            WM_LBUTTONUP => match self.hit(at) { Some(Hit::Load) => self.load(), Some(Hit::Close) => win::post(self.me, WM_CLOSE, 0, 0), Some(Hit::Min) => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, _ => {} },
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_RETURN => self.load(), VK_ESCAPE => win::post(self.me, WM_CLOSE, 0, 0), _ => return None },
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
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            let h = made(1.0, false, None, None, None).unwrap();
            let v = win::find(h).unwrap();
            for step in 0..4 {
                let mut b = v.borrow_mut();
                let v = unsafe { &mut *(&mut *b as *mut dyn View as *mut Window) };
                match step { 1 => v.why = Some("What arrived is not signed by Mozilla, so it was thrown away. Try again later, or in another network".into()), 2 => v.load(), 3 => v.loads = Some((40 << 20, 86 << 20)), _ => {} }
                v.paint();
                let l = monkey::smudges(|| v.paint());
                assert!(l.is_empty(), "{theme} {step}: {l:?}");
                assert_eq!(v.hots.iter().any(|h| h.1 == Hit::Load), step < 2);
                v.surface.save(&format!("engine-{theme}-{step}.bmp"));
            }
            win::close(h);
        }
    }
}
