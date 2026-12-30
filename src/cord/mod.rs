//! BloatCord and BloatGram: the own page of Discord or Telegram in a window of the browser's engine, with a profile of its own. Here is only what stands beside it: the icon near the clock, the two keys, and the start. The window itself is `fox/inside/cord.sys.mjs`.
//! They are no other clients. Discord and Telegram see their page in a browser, and nothing here reads a message or a sign-in.
use crate::{
    config::{self, cfg}, files::ops, fox,
    ui::{theme, win::{self, DONE, View}},
};
use std::time::{Duration, Instant};
use windows::{
    Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Ole::OleInitialize}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};

/// The two pages with a window of their own, see `PAGES` in `cord.sys.mjs`
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App { Cord, Gram }
impl App {
    pub const ALL: [App; 2] = [App::Cord, App::Gram];
    /// Folder of the profile, and the entry in `look.json`
    pub fn id(self) -> &'static str { match self { App::Cord => "cord", App::Gram => "gram" } }
    pub fn name(self) -> &'static str { match self { App::Cord => "BloatCord", App::Gram => "BloatGram" } }
    /// Class of the window beside the clock, and the mark on the window of the engine
    pub fn class(self) -> &'static str { match self { App::Cord => "AntiBloat.Cord", App::Gram => "AntiBloat.Gram" } }
    /// How Start and the dock call it
    pub fn tile(self) -> &'static str { match self { App::Cord => "own:cord", App::Gram => "own:gram" } }
    /// What starts it
    pub fn word(self) -> &'static str { match self { App::Cord => "--cord", App::Gram => "--gram" } }
    /// Number of its icon in `antibloat.rc`
    fn picture(self) -> usize { match self { App::Cord => 11, App::Gram => 12 } }
    fn of(self, c: &config::Config) -> &config::Cord { match self { App::Cord => &c.cord, App::Gram => &c.gram } }
}
/// The engine has written `cord.txt` or `gram.txt`, see `Cord.tell`
const NEWS: u32 = WM_APP + 171;
const TRAY: u32 = win::APP + 172;
const SHOW: u32 = win::APP + 173;
/// A new version of AntiBloat takes over. The page itself stays open.
pub const RENEW: u32 = win::APP + 174;
const LOOK: usize = 1;
const MUTE: i32 = 1;
const DEAF: i32 = 2;

/// What the page tells: numbers and switches, nothing else
#[derive(serde::Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct State { pub unread: u32, pub dot: bool, pub call: bool, pub mute: bool, pub deaf: bool, pub shares: bool, pub hidden: bool }
fn note(app: App) -> std::path::PathBuf { fox::home().join(format!("{}.txt", app.id())) }
fn read(app: App) -> Option<State> { let s = std::fs::read_to_string(note(app)).ok()?; if s == "gone" { None } else { serde_json::from_str(&s).ok() } }

/// `--cord`, `--gram`: opens the window, or brings it back. `--cord again`: only the icon, for a window that is there.
pub fn run(app: App, args: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    if fox::engine().is_none() { return crate::web::load_for(app); }
    if !crate::first(&format!("{}.App", app.class())) { if let Some(h) = win::other(app.class()) { win::post(h, SHOW, 0, 0); } return; }
    let there = fox::window_of(app).is_some();
    if !there { if args.first().is_some_and(|a| a == "again") { return; } let _ = std::fs::remove_file(note(app)); }
    let Ok(h) = made(app) else { return };
    if there { win::post(h, NEWS, 0, 0); }
    if args.is_empty() && let Err(e) = fox::page(app) { crate::log(&format!("{}: {e}", app.id())); icon(app, h, None, true); return; }
    win::timer(h, LOOK, 5000);
    win::run(|_| false);
    icon(app, h, None, true);
    win::forget();
}
struct Beside { app: App, me: HWND, state: State, /** The page was there once */ up: bool, since: Instant, keys: bool, /** The bar of Windows came again and has forgotten the icon */ again: u32 }
fn made(app: App) -> windows::core::Result<HWND> {
    let v = Beside { app, me: HWND::default(), state: State::default(), up: false, since: Instant::now(), keys: false, again: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } };
    let (h, v) = win::open(v, win::Style { class: app.class(), title: app.name(), style: WS_OVERLAPPED, ex: WS_EX_TOOLWINDOW, rect: RECT::default(), owner: None })?;
    v.borrow_mut().me = h;
    ops::menus_dark(theme().dark);
    icon(app, h, Some(&State::default()), false);
    Ok(h)
}
/// What stands at the icon near the clock
fn words(app: App, s: &State) -> String {
    let mut l = vec![app.name().to_string()];
    if s.unread > 0 { l.push(format!("{} unread", s.unread)); } else if s.dot { l.push("new messages".into()); }
    if s.call { l.push(if s.deaf { "in a call, deafened" } else if s.mute { "in a call, muted" } else { "in a call" }.into()); }
    l.join(", ")
}
fn icon(app: App, h: HWND, s: Option<&State>, gone: bool) {
    if crate::DRY { return; }
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: TRAY, ..Default::default() };
    unsafe {
        if gone { let _ = Shell_NotifyIconW(NIM_DELETE, &d); return; }
        d.hIcon = GetModuleHandleW(None).ok().and_then(|m| LoadIconW(Some(m.into()), PCWSTR(app.picture() as _)).ok()).unwrap_or_default();
        let t: Vec<u16> = words(app, s.unwrap_or(&State::default())).encode_utf16().take(d.szTip.len() - 1).collect();
        d.szTip[..t.len()].copy_from_slice(&t);
        if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Show = 1, Mute, Deaf, Design, Stay, Unseen, Stable, Ptb, Canary, Reload, Forget, Quit, Stereo, Ghost, Kept, Ads, Copy }
/// The menu of the icon: text, what it does, whether it has a mark. `None`: a line.
fn lines(app: App, s: &State) -> Vec<Option<(&'static str, Act, bool)>> {
    let all = cfg();
    let c = app.of(&all);
    // Telegram has one page, and its microphone belongs to the call on it
    if app == App::Gram { return vec![Some((if s.hidden { "Show" } else { "Bring to the front" }, Act::Show, false)), None, Some(("Our design", Act::Design, c.design)), Some(("Stay here when the window is closed", Act::Stay, c.stay)), Some(("Black in shared screens and screenshots", Act::Unseen, c.unseen)), None,
        Some(("Ghost: do not say that I read, type or am online", Act::Ghost, c.ghost)), Some(("Keep deleted and changed messages", Act::Kept, c.kept)), Some(("No ads in channels", Act::Ads, c.ads)), Some(("Copy where a chat does not allow it", Act::Copy, c.copy)), None,
        Some(("Load again", Act::Reload, false)), Some(("Sign out and forget everything here", Act::Forget, false)), Some(("Quit", Act::Quit, false))]; }
    vec![Some((if s.hidden { "Show" } else { "Bring to the front" }, Act::Show, false)), Some(("Mute", Act::Mute, s.mute)), Some(("Deafen", Act::Deaf, s.deaf)), Some(("My voice in stereo, unfiltered (use headphones)", Act::Stereo, c.stereo)), None,
        Some(("Our design", Act::Design, c.design)), Some(("Stay here when the window is closed", Act::Stay, c.stay)), Some(("Black in shared screens and screenshots", Act::Unseen, c.unseen)), None,
        Some(("Stable", Act::Stable, c.place == "stable")), Some(("Public test (PTB)", Act::Ptb, c.place == "ptb")), Some(("Canary", Act::Canary, c.place == "canary")), None,
        Some(("Load again", Act::Reload, false)), Some(("Sign out and forget everything here", Act::Forget, false)), Some(("Quit", Act::Quit, false))]
}
fn choose(app: App, h: HWND, s: &State) -> Option<Act> {
    let l = lines(app, s);
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for i in &l { let _ = match i { None => AppendMenuW(m, MF_SEPARATOR, 0, None), Some((t, a, on)) => AppendMenuW(m, if *on { MF_CHECKED } else { MF_STRING }, *a as usize, &HSTRING::from(*t)) }; }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Windows leaves the menu open otherwise when somebody clicks beside it
        let _ = SetForegroundWindow(h);
        let n = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, p.x, p.y, h, None).0;
        let _ = DestroyMenu(m);
        l.into_iter().flatten().map(|i| i.1).find(|a| *a as i32 == n)
    }
}
impl Beside {
    fn take(&mut self) {
        let Some(s) = read(self.app) else {
            // Closed from inside, or it ended
            if self.up { win::post(self.me, WM_CLOSE, 0, 0); }
            return;
        };
        self.up = true;
        if s == self.state { return; }
        let call = s.call;
        self.state = s;
        icon(self.app, self.me, Some(&self.state), false);
        self.keys(call);
    }
    /// The keys of Discord work from every program, but only while there is a call
    fn keys(&mut self, on: bool) {
        if on == self.keys || crate::DRY || self.app != App::Cord { return; }
        self.keys = on;
        for (id, k) in [(MUTE, VK_M), (DEAF, VK_D)] { unsafe { let _ = if on { RegisterHotKey(Some(self.me), id, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, k.0 as u32) } else { UnregisterHotKey(Some(self.me), id) }; } }
    }
    fn say(&self, word: &'static str) { let id = self.app.id(); if !crate::DRY { std::thread::spawn(move || if let Err(e) = fox::tell(id, word) { crate::log(&format!("{id}: {e}")); }); } }
    /// Asked before one of the things that Telegram does not allow is switched on. Off goes without a question.
    fn sure(&self, on: bool) -> bool {
        on || unsafe { MessageBoxW(Some(self.me), w!("Telegram's rules do not allow this in other apps. It can limit or close an account for it, and nobody can say how likely that is.\n\nView-once and self-deleting messages still disappear.\n\nSwitch it on anyway? The page loads once more."), w!("BloatGram"), MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) } == IDOK
    }
    fn act(&mut self, a: Act) {
        let app = self.app;
        let set = |f: &dyn Fn(&mut config::Cord)| { config::change(|c| f(match app { App::Cord => &mut c.cord, App::Gram => &mut c.gram })); fox::look(); self.say("look"); };
        match a {
            Act::Show => self.say("show"), Act::Mute => self.say("mute"), Act::Deaf => self.say("deafen"), Act::Reload => self.say("reload"), Act::Quit => self.say("quit"),
            Act::Design => set(&|c| c.design ^= true), Act::Stay => set(&|c| c.stay ^= true), Act::Unseen => set(&|c| c.unseen ^= true),
            Act::Stereo => set(&|c| c.stereo ^= true),
            Act::Ghost if self.sure(cfg().gram.ghost) => set(&|c| c.ghost ^= true), Act::Kept if self.sure(cfg().gram.kept) => set(&|c| c.kept ^= true),
            Act::Ads if self.sure(cfg().gram.ads) => set(&|c| c.ads ^= true), Act::Copy if self.sure(cfg().gram.copy) => set(&|c| c.copy ^= true),
            Act::Ghost | Act::Kept | Act::Ads | Act::Copy => {}
            Act::Stable => set(&|c| c.place = "stable".into()), Act::Ptb => set(&|c| c.place = "ptb".into()), Act::Canary => set(&|c| c.place = "canary".into()),
            Act::Forget => {
                let of = if app == App::Cord { "Discord" } else { "Telegram" };
                let sure = unsafe { MessageBoxW(Some(self.me), &HSTRING::from(format!("You are signed out of {of} in {}, and everything it has kept here is erased. Your account and your messages stay as they are.", app.name())), &HSTRING::from(app.name()), MB_OKCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND) };
                if sure == IDOK { self.say("forget"); }
            }
        }
    }
}
impl View for Beside {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            NEWS => self.take(),
            SHOW => self.say("show"),
            RENEW => win::post(self.me, WM_CLOSE, 0, 0),
            TRAY => match l.0 as u32 {
                WM_LBUTTONUP => self.say("toggle"),
                WM_RBUTTONUP | WM_CONTEXTMENU => if let Some(a) = choose(self.app, self.me, &self.state) { self.act(a) },
                _ => {}
            },
            WM_HOTKEY => self.say(if w.0 as i32 == MUTE { "mute" } else { "deafen" }),
            // The engine is gone without a word, or it never came
            WM_TIMER => { self.take(); if self.since.elapsed() > Duration::from_secs(40) && fox::window_of(self.app).is_none() { win::post(self.me, WM_CLOSE, 0, 0); } }
            WM_SETTINGCHANGE | crate::shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); return None; }
            WM_DESTROY => { self.keys(false); if !crate::DRY { unsafe { PostQuitMessage(0) } } }
            _ if m == self.again => icon(self.app, self.me, Some(&self.state), false),
            _ => return None,
        }
        DONE
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_icon_says_how_it_is() {
        let s = |unread, dot, call, mute, deaf| words(App::Cord, &State { unread, dot, call, mute, deaf, ..Default::default() });
        assert_eq!(s(0, false, false, false, false), "BloatCord");
        assert_eq!(s(3, true, true, true, false), "BloatCord, 3 unread, in a call, muted");
        assert_eq!(s(0, true, true, true, true), "BloatCord, new messages, in a call, deafened");
        assert_eq!(words(App::Gram, &State { unread: 2, ..Default::default() }), "BloatGram, 2 unread");
    }
    /// The page is somebody else's, so nothing of it is taken for more than numbers
    #[test]
    fn only_numbers_and_switches_come_in() {
        let of = |t: &str| serde_json::from_str::<State>(t).ok();
        assert_eq!(of(r#"{"unread":4,"call":true,"evil":"x"}"#), Some(State { unread: 4, call: true, ..Default::default() }));
        assert!(of(r#"{"unread":"<b>"}"#).is_none() && of(r#"{"unread":-1}"#).is_none() && of("gone").is_none());
    }
    #[test]
    fn every_line_of_the_menu_does_something_else() { for (app, many) in [(App::Cord, 13), (App::Gram, 11)] { let l: Vec<_> = lines(app, &State::default()).into_iter().flatten().map(|l| l.1 as i32).collect(); let mut u = l.clone(); u.sort_unstable(); u.dedup(); assert!(u.len() == many && l.len() == many && l.iter().all(|n| *n > 0)); } }
}
