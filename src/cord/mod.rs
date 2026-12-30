//! BloatCord: Discord's own page in a window of the browser's engine, with a profile of its own. Here is only what stands beside it: the icon near the clock, the two keys, and the start. The window itself is `fox/inside/cord.sys.mjs`.
//! It is no other Discord client. Discord sees its page in a browser, and nothing here reads a message or a sign-in.
use crate::{
    config::{self, cfg}, files::ops, fox,
    ui::{theme, win::{self, DONE, View}},
};
use std::time::{Duration, Instant};
use windows::{
    Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Ole::OleInitialize}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};

pub const CLASS: &str = "AntiBloat.Cord";
/// The engine has written `cord.txt`, see `Cord.tell`
const NEWS: u32 = WM_APP + 171;
const TRAY: u32 = win::APP + 172;
const SHOW: u32 = win::APP + 173;
/// A new version of AntiBloat takes over. Discord itself stays open.
pub const RENEW: u32 = win::APP + 174;
const LOOK: usize = 1;
const MUTE: i32 = 1;
const DEAF: i32 = 2;

/// What the page tells: numbers and switches, nothing else
#[derive(serde::Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct State { pub unread: u32, pub dot: bool, pub call: bool, pub mute: bool, pub deaf: bool, pub shares: bool, pub hidden: bool }
fn read() -> Option<State> { let s = std::fs::read_to_string(fox::home().join("cord.txt")).ok()?; if s == "gone" { None } else { serde_json::from_str(&s).ok() } }

/// `--cord`: opens the window, or brings it back. `--cord again`: only the icon, for a window that is there.
pub fn run(args: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    if fox::engine().is_none() { return crate::web::load_for_cord(); }
    if !crate::first("AntiBloat.Cord.App") { if let Some(h) = win::other(CLASS) { win::post(h, SHOW, 0, 0); } return; }
    let there = fox::cord_window().is_some();
    if !there { if args.first().is_some_and(|a| a == "again") { return; } let _ = std::fs::remove_file(fox::home().join("cord.txt")); }
    let Ok(h) = made() else { return };
    if there { win::post(h, NEWS, 0, 0); }
    if args.is_empty() && let Err(e) = fox::cord() { crate::log(&format!("cord: {e}")); icon(h, None, true); return; }
    win::timer(h, LOOK, 5000);
    win::run(|_| false);
    icon(h, None, true);
    win::forget();
}
struct Cord { me: HWND, state: State, /** Discord was there once */ up: bool, since: Instant, keys: bool, /** The bar of Windows came again and has forgotten the icon */ again: u32 }
fn made() -> windows::core::Result<HWND> {
    let v = Cord { me: HWND::default(), state: State::default(), up: false, since: Instant::now(), keys: false, again: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } };
    let (h, v) = win::open(v, win::Style { class: CLASS, title: "BloatCord", style: WS_OVERLAPPED, ex: WS_EX_TOOLWINDOW, rect: RECT::default(), owner: None })?;
    v.borrow_mut().me = h;
    ops::menus_dark(theme().dark);
    icon(h, Some(&State::default()), false);
    Ok(h)
}
/// What stands at the icon near the clock
fn words(s: &State) -> String {
    let mut l = vec!["BloatCord".to_string()];
    if s.unread > 0 { l.push(format!("{} unread", s.unread)); } else if s.dot { l.push("new messages".into()); }
    if s.call { l.push(if s.deaf { "in a call, deafened" } else if s.mute { "in a call, muted" } else { "in a call" }.into()); }
    l.join(", ")
}
fn icon(h: HWND, s: Option<&State>, gone: bool) {
    if crate::DRY { return; }
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: TRAY, ..Default::default() };
    unsafe {
        if gone { let _ = Shell_NotifyIconW(NIM_DELETE, &d); return; }
        d.hIcon = GetModuleHandleW(None).ok().and_then(|m| LoadIconW(Some(m.into()), PCWSTR(11 as _)).ok()).unwrap_or_default();
        let t: Vec<u16> = words(s.unwrap_or(&State::default())).encode_utf16().take(d.szTip.len() - 1).collect();
        d.szTip[..t.len()].copy_from_slice(&t);
        if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { Show = 1, Mute, Deaf, Design, Stay, Unseen, Stable, Ptb, Canary, Reload, Forget, Quit, Stereo }
/// The menu of the icon: text, what it does, whether it has a mark. `None`: a line.
fn lines(s: &State) -> Vec<Option<(&'static str, Act, bool)>> {
    let c = &cfg().cord;
    vec![Some((if s.hidden { "Show" } else { "Bring to the front" }, Act::Show, false)), Some(("Mute", Act::Mute, s.mute)), Some(("Deafen", Act::Deaf, s.deaf)), Some(("My voice in stereo, unfiltered (use headphones)", Act::Stereo, c.stereo)), None,
        Some(("Our design", Act::Design, c.design)), Some(("Stay here when the window is closed", Act::Stay, c.stay)), Some(("Black in shared screens and screenshots", Act::Unseen, c.unseen)), None,
        Some(("Stable", Act::Stable, c.place == "stable")), Some(("Public test (PTB)", Act::Ptb, c.place == "ptb")), Some(("Canary", Act::Canary, c.place == "canary")), None,
        Some(("Load again", Act::Reload, false)), Some(("Sign out and forget everything here", Act::Forget, false)), Some(("Quit", Act::Quit, false))]
}
fn choose(h: HWND, s: &State) -> Option<Act> {
    let l = lines(s);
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
impl Cord {
    fn take(&mut self) {
        let Some(s) = read() else {
            // Closed from inside, or it ended
            if self.up { win::post(self.me, WM_CLOSE, 0, 0); }
            return;
        };
        self.up = true;
        if s == self.state { return; }
        let call = s.call;
        self.state = s;
        icon(self.me, Some(&self.state), false);
        self.keys(call);
    }
    /// The keys of Discord work from every program, but only while there is a call
    fn keys(&mut self, on: bool) {
        if on == self.keys || crate::DRY { return; }
        self.keys = on;
        for (id, k) in [(MUTE, VK_M), (DEAF, VK_D)] { unsafe { let _ = if on { RegisterHotKey(Some(self.me), id, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, k.0 as u32) } else { UnregisterHotKey(Some(self.me), id) }; } }
    }
    fn say(&self, word: &'static str) { if !crate::DRY { std::thread::spawn(move || if let Err(e) = fox::tell(fox::CORD, word) { crate::log(&format!("cord: {e}")); }); } }
    fn act(&mut self, a: Act) {
        let set = |f: &dyn Fn(&mut config::Cord)| { config::change(|c| f(&mut c.cord)); fox::look(); self.say("look"); };
        match a {
            Act::Show => self.say("show"), Act::Mute => self.say("mute"), Act::Deaf => self.say("deafen"), Act::Reload => self.say("reload"), Act::Quit => self.say("quit"),
            Act::Design => set(&|c| c.design ^= true), Act::Stay => set(&|c| c.stay ^= true), Act::Unseen => set(&|c| c.unseen ^= true),
            Act::Stereo => set(&|c| c.stereo ^= true),
            Act::Stable => set(&|c| c.place = "stable".into()), Act::Ptb => set(&|c| c.place = "ptb".into()), Act::Canary => set(&|c| c.place = "canary".into()),
            Act::Forget => {
                let sure = unsafe { MessageBoxW(Some(self.me), w!("You are signed out of Discord in BloatCord, and everything it has kept here is erased. Your account and your messages stay as they are."), w!("BloatCord"), MB_OKCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND) };
                if sure == IDOK { self.say("forget"); }
            }
        }
    }
}
impl View for Cord {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            NEWS => self.take(),
            SHOW => self.say("show"),
            RENEW => win::post(self.me, WM_CLOSE, 0, 0),
            TRAY => match l.0 as u32 {
                WM_LBUTTONUP => self.say("toggle"),
                WM_RBUTTONUP | WM_CONTEXTMENU => if let Some(a) = choose(self.me, &self.state) { self.act(a) },
                _ => {}
            },
            WM_HOTKEY => self.say(if w.0 as i32 == MUTE { "mute" } else { "deafen" }),
            // The engine is gone without a word, or it never came
            WM_TIMER => { self.take(); if self.since.elapsed() > Duration::from_secs(40) && fox::cord_window().is_none() { win::post(self.me, WM_CLOSE, 0, 0); } }
            WM_SETTINGCHANGE | crate::shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); return None; }
            WM_DESTROY => { self.keys(false); if !crate::DRY { unsafe { PostQuitMessage(0) } } }
            _ if m == self.again => icon(self.me, Some(&self.state), false),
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
        let s = |unread, dot, call, mute, deaf| words(&State { unread, dot, call, mute, deaf, ..Default::default() });
        assert_eq!(s(0, false, false, false, false), "BloatCord");
        assert_eq!(s(3, true, true, true, false), "BloatCord, 3 unread, in a call, muted");
        assert_eq!(s(0, true, true, true, true), "BloatCord, new messages, in a call, deafened");
    }
    /// The page is Discord's, so nothing of it is taken for more than numbers
    #[test]
    fn only_numbers_and_switches_come_in() {
        let of = |t: &str| serde_json::from_str::<State>(t).ok();
        assert_eq!(of(r#"{"unread":4,"call":true,"evil":"x"}"#), Some(State { unread: 4, call: true, ..Default::default() }));
        assert!(of(r#"{"unread":"<b>"}"#).is_none() && of(r#"{"unread":-1}"#).is_none() && of("gone").is_none());
    }
    #[test]
    fn every_line_of_the_menu_does_something_else() { let l: Vec<_> = lines(&State::default()).into_iter().flatten().map(|l| l.1 as i32).collect(); let mut u = l.clone(); u.dedup(); assert!(u.len() == 13 && l.iter().all(|n| *n > 0)); }
}
