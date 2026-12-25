//! Who is in the call, read from the window of Discord the way a screen reader does it. No account, no key, nothing sent anywhere. Every Discord that runs is read, each with its own call.
//! Only while somebody looks at it: a thread begins with the page and ends with it.
mod menu;
mod veil;
pub use veil::{from_tray, mend, rest};
pub use menu::{Menu, What};
#[cfg(test)]
pub use menu::Line;
use veil::{Now, Veil};
use super::{audio, media::Pixels, windows as open};
use crate::ui::win;
use std::{collections::HashMap, sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow}, System::Com::*, UI::{Accessibility::*, WindowsAndMessaging::*}}, core::Interface};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Person { pub name: String, pub mute: bool, pub deaf: bool, pub speaks: bool, /** Shows the screen. */ pub live: bool, pub me: bool }
#[derive(Clone, Default, Debug)]
pub struct Call { /** Its window, by which it is known. */ pub window: isize, /** Which Discord: Discord, Discord Canary, Discord PTB. */ pub client: String, pub name: String, pub place: String, pub people: Vec<Person>, /** They can be seen now. Otherwise Discord shows another server, and these are the last ones known. */ pub fresh: bool, pub mute: bool, pub deaf: bool, pub ping: u32, pub since: Option<Instant> }
impl Call {
    /// What a press will make of it, as Discord does it: who does not hear does not speak, who speaks again also hears again, and who hears again is as silent as `before`.
    pub fn press(&mut self, d: Do, before: bool) { match d { Do::Deaf => { self.deaf ^= true; self.mute = self.deaf || before; } Do::Mute => { self.mute ^= true; self.deaf &= self.mute; } _ => {} } }
}
/// What is known, and what was pressed and is not seen in the window yet.
#[derive(Default)]
struct Board { seen: Seen, wishes: HashMap<isize, Wish>, /** Whether the microphone was off when the ears were last on. */ before: HashMap<isize, bool> }
impl Board {
    /// Counts from now on, whatever an older look at the window says.
    fn press(&mut self, h: isize, d: Do) {
        let Some(c) = self.seen.calls.iter_mut().find(|c| c.window == h) else { return };
        if !c.deaf { self.before.insert(h, c.mute); }
        c.press(d, self.before.get(&h).copied().unwrap_or(false));
        if d != Do::Show { self.wishes.insert(h, Wish { mute: c.mute, deaf: c.deaf, gone: d == Do::Leave, since: Instant::now() }); }
        if d == Do::Leave { self.seen.calls.retain(|c| c.window != h); }
    }
    fn publish(&mut self, mut calls: Vec<Call>, small: impl Fn(isize) -> bool) {
        calls.retain_mut(|c| match self.wishes.get(&c.window).and_then(|w| w.still(c, small(c.window))) {
            Some(w) => { (c.mute, c.deaf) = (w.mute, w.deaf); !w.gone }
            None => { self.wishes.remove(&c.window); if !c.deaf { self.before.insert(c.window, c.mute); } true }
        });
        self.seen.calls = calls;
    }
}
#[derive(Clone, Default, Debug)]
pub struct Seen { /** Every Discord was looked at once. */ pub ready: bool, /** Those that run. */ pub clients: Vec<String>, pub calls: Vec<Call> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Mute, Deaf, Leave, /** Discord opens the channel, so that the people in it can be seen. */ Show }
enum In { Do(isize, Do), /** The menu of a person. */ Ask(isize, String), /** One of its lines, and how far for the volume. */ Line(String, Option<f32>), Shut, End }
/// The messages the reader sends. `face`: somebody's picture has come, w: Box<Face>. `menu`: w: Box<Option<Menu>>, `None` if Discord did not open one. `front`: Discord has something to show, w: its window.
#[derive(Clone, Copy, Default)]
pub struct Posts { pub to: isize, pub call: u32, pub face: u32, pub menu: u32, pub front: u32 }

/// Lives as long as somebody looks.
pub struct Reader { to: Sender<In>, all: Arc<Mutex<Board>> }
impl Reader {
    /// `last`: the calls as they were when nobody looked any more.
    /// `follow`: Discord opens the page of the call, because it only has the people then, and goes back when nobody looks any more.
    pub fn new(posts: Posts, last: Vec<Call>, follow: bool) -> Reader { Reader::of(posts, last, windows, !crate::DRY, follow) }
    /// `list`: the windows to read. `real`: their buttons are really pressed.
    fn of(posts: Posts, last: Vec<Call>, list: fn() -> Vec<(isize, &'static str)>, real: bool, follow: bool) -> Reader {
        let (to, from) = channel();
        let all = Arc::new(Mutex::new(Board { seen: Seen { calls: last.clone(), ..Default::default() }, ..Default::default() }));
        let mine = all.clone();
        let _ = std::thread::Builder::new().stack_size(2 << 20).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if let Err(e) = watch(&from, &mine, posts, last, list, real, follow) { crate::log(&format!("discord: {e}")); }
            unsafe { CoUninitialize(); }
        });
        Reader { to, all }
    }
    pub fn seen(&self) -> Seen { self.all.lock().map(|a| a.seen.clone()).unwrap_or_default() }
    /// `seen` already says what will come of it.
    pub fn tell(&self, window: isize, d: Do) { if let Ok(mut a) = self.all.lock() { a.press(window, d); } let _ = self.to.send(In::Do(window, d)); }
    /// Opens the menu of a person in Discord. The answer comes as a message, and again whenever something in it is different.
    pub fn ask(&self, window: isize, who: &str) { let _ = self.to.send(In::Ask(window, who.into())); }
    pub fn line(&self, id: &str, to: Option<f32>) { let _ = self.to.send(In::Line(id.into(), to)); }
    pub fn shut(&self) { let _ = self.to.send(In::Shut); }
}
impl Drop for Reader { fn drop(&mut self) { let _ = self.to.send(In::End); } }
/// Name and picture, for faces cut out of the window.
pub type Face = (String, Pixels);

/// What the window tells about one of its parts.
#[derive(Clone, Default)]
struct Node { class: String, name: String, kind: i32, on: Option<bool>, at: RECT, hidden: bool, kids: Vec<Node>, it: Option<IUIAutomationElement>, /** Only read for a menu: what it is called in the page, whether it leads to another menu, whether it cannot be pressed, and the number of a volume. */ id: String, more: bool, off: bool, range: Option<(f32, f32)> }
const BUTTON: i32 = 50000;
const LINK: i32 = 50005;
const TEXT: i32 = 50020;
impl Node {
    /// The classes of Discord have a name and a random end. The name stays, whatever the language.
    fn is(&self, class: &str) -> bool { self.class.split(' ').any(|c| c.strip_prefix(class).is_some_and(|r| r.starts_with('_'))) }
    fn each<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) { f(self); for k in &self.kids { k.each(f); } }
    fn find<'a>(&'a self, ok: &dyn Fn(&Node) -> bool) -> Option<&'a Node> { if ok(self) { return Some(self); } self.kids.iter().find_map(|k| k.find(ok)) }
    fn all(&self, kind: i32) -> Vec<&Node> { let mut l = vec![]; self.each(&mut |n| if n.kind == kind { l.push(n); }); l }
    fn texts(&self) -> Vec<&str> { let mut l = vec![]; self.each(&mut |n| if n.kind == TEXT && !n.name.trim().is_empty() { l.push(n.name.trim()); }); l }
}

/// Programs that are Discord, and how people call them.
fn client(exe: &str) -> Option<&'static str> { Some(match exe.rsplit('\\').next()? { "discord.exe" => "Discord", "discordcanary.exe" => "Discord Canary", "discordptb.exe" => "Discord PTB", "discorddevelopment.exe" => "Discord Development", "vesktop.exe" => "Vesktop", "equibop.exe" => "Equibop", "legcord.exe" => "Legcord", _ => return None }) }
/// The windows of all of them, also when they are minimised or in the tray.
fn windows() -> Vec<(isize, &'static str)> {
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { if GetWindowTextLengthW(h) > 0 && win::class_of(h) == "Chrome_WidgetWin_1" { (*(l.0 as *mut Vec<HWND>)).push(h); } } true.into() }
    let mut l: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); }
    l.into_iter().filter_map(|h| client(&open::path_of(open::process_of(h))).map(|c| (h.0 as isize, c))).collect()
}

struct Eyes { a: IUIAutomation, ask: IUIAutomationCacheRequest, /** The same with what a menu needs. */ full: IUIAutomationCacheRequest }
impl Eyes {
    fn new() -> windows::core::Result<Eyes> {
        // Two threads that begin with it in the same moment get in each other's way
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock();
        unsafe {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL)?;
            // Everything in one question. Asked for each part by itself it would take a hundred times as long
            let (ask, full) = (a.CreateCacheRequest()?, a.CreateCacheRequest()?);
            for r in [&ask, &full] {
                for p in [UIA_NamePropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_ToggleToggleStatePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId] { r.AddProperty(p)?; }
                r.SetTreeScope(TreeScope_Subtree)?;
                r.SetTreeFilter(&a.RawViewCondition()?)?;
            }
            for p in [UIA_AutomationIdPropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId, UIA_IsEnabledPropertyId, UIA_RangeValueValuePropertyId, UIA_RangeValueMaximumPropertyId] { full.AddProperty(p)?; }
            // A Discord that hangs must not hold anybody up
            if let Ok(a) = a.cast::<IUIAutomation2>() { 
                // Otherwise Windows first gives the focus to the window of a button that is pressed, and waits two seconds for it: Discord comes to the front, and everything here stands still
                let _ = a.SetAutoSetFocus(false);
                let _ = a.SetTransactionTimeout(3000); let _ = a.SetConnectionTimeout(2000); }
            Ok(Eyes { a, ask, full })
        }
    }
    fn window(&self, h: isize) -> Option<Node> { unsafe { self.a.ElementFromHandleBuildCache(HWND(h as _), &self.ask) }.ok().map(|e| node(&e, 0)) }
    fn again(&self, n: &Node) -> Option<Node> { unsafe { n.it.as_ref()?.BuildUpdatedCache(&self.ask) }.ok().map(|e| node(&e, 0)) }
}
fn node(e: &IUIAutomationElement, deep: u32) -> Node {
    unsafe {
        let mut n = Node { class: e.CachedClassName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default(), name: e.CachedName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default(), kind: e.CachedControlType().map_or(0, |k| k.0), at: e.CachedBoundingRectangle().unwrap_or_default(), hidden: e.CachedIsOffscreen().is_ok_and(|b| b.as_bool()), ..Default::default() };
        // Only the larger question has it
        if let Ok(id) = e.CachedAutomationId() {
            n.id = String::from_utf16_lossy(&id);
            n.off = e.CachedIsEnabled().is_ok_and(|b| !b.as_bool());
            let get = |p| e.GetCachedPropertyValueEx(p, true).ok();
            n.more = get(UIA_IsExpandCollapsePatternAvailablePropertyId).and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
            if let (Some(v), Some(m)) = (get(UIA_RangeValueValuePropertyId).and_then(|v| f64::try_from(&v).ok()), get(UIA_RangeValueMaximumPropertyId).and_then(|v| f64::try_from(&v).ok())) { n.range = Some((v as f32, m as f32)); }
        }
        if n.kind == BUTTON || !n.id.is_empty() { n.on = e.GetCachedPropertyValueEx(UIA_ToggleToggleStatePropertyId, true).ok().and_then(|v| i32::try_from(&v).ok()).map(|v| v == ToggleState_On.0); }
        if deep < 90 && let Ok(k) = e.GetCachedChildren() { n.kids = (0..k.Length().unwrap_or(0)).filter_map(|i| k.GetElement(i).ok()).map(|c| node(&c, deep + 1)).collect(); }
        n.it = Some(e.clone());
        n
    }
}

/// What the lower left corner of Discord tells about a call, and its buttons.
struct Panel<'a> { call: Call, time: Option<Duration>, link: &'a Node, /** The name shown, and that of the account. */ me: Vec<String>, mute: Option<&'a Node>, deaf: Option<&'a Node>, leave: Option<&'a Node> }
fn panel(all: &Node) -> Option<Panel<'_>> {
    let p = all.find(&|n| n.is("panels"))?;
    let mut l: Vec<&Node> = vec![];
    p.each(&mut |n| l.push(n));
    // The channel is the only link there. Without a call there is none
    let at = l.iter().position(|n| n.kind == LINK && !n.name.trim().is_empty())?;
    let (said, time) = timed(l[at].name.trim());
    let (name, place) = said.split_once(" / ").unwrap_or((said, ""));
    let audio: Vec<&Node> = l.iter().filter(|n| n.kind == BUTTON && n.is("audioButtonWithMenu")).copied().collect();
    let ping = l.iter().find(|n| n.is("clickablePing") || n.is("ping")).and_then(|n| n.texts().iter().find_map(|t| number(t))).unwrap_or(0);
    let on = |n: usize| audio.get(n).and_then(|b| b.on).unwrap_or(false);
    let me = l.iter().find(|n| n.is("accountPopoutButtonWrapper")).map(|n| n.texts().iter().take(2).map(|t| t.to_string()).collect()).unwrap_or_default();
    Some(Panel { time, call: Call { name: name.trim().into(), place: place.trim().into(), ping, deaf: on(1), mute: on(0) || on(1), ..Default::default() }, link: l[at], me, mute: audio.first().copied(), deaf: audio.get(1).copied(), leave: l[at + 1..].iter().find(|n| n.kind == BUTTON).copied() })
}
/// "Name 12:34": in a private call the time stands behind the name.
fn timed(t: &str) -> (&str, Option<Duration>) {
    let Some((name, clock)) = t.rsplit_once(' ') else { return (t, None) };
    let l: Vec<&str> = clock.split(':').collect();
    if !(2..=4).contains(&l.len()) || !l.iter().all(|p| (1..=2).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())) { return (t, None); }
    let unit = [1, 60, 3600, 86400];
    (name.trim_end(), Some(Duration::from_secs(l.iter().rev().zip(unit).map(|(p, u)| p.parse::<u64>().unwrap_or(0) * u).sum())))
}
fn number(t: &str) -> Option<u32> { let d: String = t.trim().chars().take_while(|c| c.is_ascii_digit()).collect(); d.parse().ok() }
/// Where the people of a call stand in the window.
struct Room<'a> { /** The smallest part that has all of them. */ all: &'a Node, people: Vec<&'a Node>, time: Option<Duration> }
/// Those in a voice channel stand below it in the list of channels, those in a private call at the top of the chat. Only if Discord shows it.
fn room<'a>(all: &'a Node, name: &str, place: &str) -> Option<Room<'a>> {
    let (mut rows, mut l): (Vec<(&Node, Vec<&Node>)>, Vec<&Node>) = (vec![], vec![]);
    all.each(&mut |n| l.push(n));
    if place.is_empty() && let Some(n) = l.iter().find(|n| n.is("voiceCallWrapper")) {
        let mut people = vec![];
        n.each(&mut |p| if p.is("participant") && caller(p).is_some() { people.push(p); });
        // Another private chat can have a call as well. This one is with somebody, or has the name of the group
        return (!people.is_empty()).then_some(Room { all: n, people, time: None });
    }
    for n in l { if n.is("voiceUser") && n.kind != BUTTON { if let Some(r) = rows.last_mut() { r.1.push(n); } } else if n.is("link") && matches!(n.kind, BUTTON | LINK) { rows.push((n, vec![])); } }
    // "Lounge (voice channel), 3 of 6 users, call duration 5 minutes, 2 seconds". What follows the name depends on the language
    let mine = |n: &str| n.strip_prefix(name).is_some_and(|r| r.is_empty() || r.starts_with(" (") || r.starts_with(',') || r.starts_with('\u{FF08}') || r.starts_with(" -"));
    let (link, people) = rows.into_iter().filter(|r| !r.1.is_empty() && mine(r.0.name.trim())).max_by_key(|r| (r.0.kind == LINK, r.1.len()))?;
    let has = |n: &Node, x: &Node| n.find(&|k| std::ptr::eq(k, x)).is_some();
    let (mut at, last) = (all, *people.last()?);
    while let Some(k) = at.kids.iter().find(|k| has(k, link) && has(k, last)) { at = k; }
    Some(Room { all: at, time: lasted(&link.name), people })
}
/// The name somebody has in a private call. A picture that is shared says before it what it is.
fn caller(n: &Node) -> Option<&str> { n.find(&|x| x.is("focusTarget") && !x.name.trim().is_empty()).map(|x| x.name.rsplit(", ").next().unwrap_or(&x.name).trim()) }
fn lasted(t: &str) -> Option<Duration> {
    let (_, t) = t.split_once("call duration")?;
    let w: Vec<&str> = t.split_whitespace().map(|w| w.trim_end_matches(',')).collect();
    let s = w.windows(2).filter_map(|p| Some(p[0].parse::<u64>().ok()? * match p[1] { "day" | "days" => 86400, "hour" | "hours" => 3600, "minute" | "minutes" => 60, "second" | "seconds" => 1, _ => return None })).sum();
    (s > 0).then(|| Duration::from_secs(s))
}
/// Somebody in a private call: a picture with a ring, and signs for what is off.
fn guest(name: &str, n: &Node, me: &[String]) -> Person {
    // There it is the name of the account, but everybody knows the other one of themselves
    let mine = me.iter().any(|m| m == name);
    let mut p = Person { name: if mine { me[0].clone() } else { name.into() }, me: mine, ..Default::default() };
    n.each(&mut |x| for c in x.class.split(' ').filter_map(|c| c.split('_').next()).map(|c| c.to_lowercase()) { p.speaks |= c.ends_with("speaking"); p.mute |= c.contains("mute") || c == "statuscontainer"; p.deaf |= c.contains("deaf"); p.live |= c == "live" || c == "livebadge"; });
    p.mute |= p.deaf;
    p.speaks &= !p.mute;
    p
}
fn person(n: &Node, me: &[String]) -> Option<Person> {
    if n.is("participant") { return Some(guest(caller(n)?, n, me)); }
    let name = n.find(&|x| x.is("username")).and_then(|x| x.texts().first().map(|t| t.to_string())).or_else(|| n.find(&|x| x.kind == BUTTON).map(|b| b.name.trim().to_string())).filter(|s| !s.is_empty())?;
    // Beside the name stand the badge of a stream, and a word for each sign: silenced, and then also deaf
    let (mut said, mut live, mut speaks) = (vec![], false, false);
    fn go<'a>(n: &'a Node, said: &mut Vec<&'a str>, live: &mut bool, speaks: &mut bool) {
        *speaks |= n.class.split(' ').any(|c| c.split('_').next().is_some_and(|c| c.to_lowercase().ends_with("speaking")));
        if n.is("username") || n.is("usernameContainer") { for k in &n.kids { let mut none = vec![]; go(k, &mut none, live, speaks); } return; }
        if n.is("badge") || n.is("live") { *live = true; return; }
        if n.kind == TEXT && !n.name.trim().is_empty() { said.push(n.name.trim()); }
        for k in &n.kids { go(k, said, live, speaks); }
    }
    go(n, &mut said, &mut live, &mut speaks);
    said.retain(|s| *s != name);
    let known = |w: &[&str]| said.iter().any(|s| w.contains(&s.to_lowercase().as_str()));
    let english = known(&["muted", "deafened", "server muted", "server deafened", "video"]);
    let (mute, deaf) = if english { (known(&["muted", "server muted", "deafened", "server deafened"]), known(&["deafened", "server deafened"])) } else { (!said.is_empty(), said.len() > 1) };
    Some(Person { me: me.contains(&name), name, mute, deaf, speaks: speaks && !mute, live })
}

/// One window with what is needed to look at only a part of it next time.
#[derive(Default)]
struct Known { /** `None`: no call. */ call: Option<Call>, /** The lower left corner, the people, and the places for menus. */ corner: Option<Node>, room: Option<Node>, layers: Vec<Node>, link: Option<Node>, mute: Option<Node>, deaf: Option<Node>, leave: Option<Node>, people: Vec<Node>, me: Vec<String>, faces: Vec<String>, /** Discord itself has said who speaks. */ rings: bool, ears: Option<Ears>,
    client: &'static str, cover: Cover, /** Since when it is under a menu that was not opened from here, and whether that one was asked to close. */ under: Option<Instant>, asked: bool, /** Since when nothing of Discord is in the window. */ lost: Option<Instant>, /** How long the call lasted when Discord last said so. */ said: Option<Duration>, /** When the whole window was read, how long that took, and whether something in it is new. */ looked: Option<Instant>, cost: Duration, soon: bool, /** Where a click does nothing. */ free: Option<POINT>, /** When a picture of the window was taken for the faces, and how often. */ taken: (Option<Instant>, u32) }
/// While something lies over the page, Discord hides the rest of it from screen readers. The call goes on meanwhile.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Cover { #[default] No, Menu, /** The settings, or something else as large as the window. */ Page }
/// A private call need not say who speaks. With two people the sound does: what Discord plays is the other one, the microphone is oneself.
struct Ears { out: Vec<audio::Channel>, mic: Option<audio::Main>, /** When the two were heard last. */ last: [Option<Instant>; 2] }
impl Ears {
    fn new(h: isize) -> Ears { let exe = open::path_of(open::process_of(HWND(h as _))); Ears { out: audio::channels().into_iter().filter(|c| c.exe.eq_ignore_ascii_case(&exe)).collect(), mic: audio::Main::new(true), last: [None; 2] } }
    fn hear(&mut self, people: &mut [Person]) { let (out, mic) = (self.out.iter().map(|c| c.peak()).fold(0.0, f32::max), self.mic.as_ref().map_or(0.0, |m| m.peak())); heard(&mut self.last, mic, out, people); }
}
/// Between two words there is a little silence, which does not count.
fn heard(last: &mut [Option<Instant>; 2], mic: f32, out: f32, people: &mut [Person]) {
    for (l, loud) in last.iter_mut().zip([mic > 0.04, out > 0.008]) { if loud { *l = Some(Instant::now()); } }
    for p in people { p.speaks = !p.mute && last[!p.me as usize].is_some_and(|t| t.elapsed().as_millis() < 300); }
}
impl Known {
    fn listen(&mut self) {
        let Some(c) = self.call.as_mut().filter(|c| c.fresh && c.place.is_empty() && c.people.len() == 2 && c.people.iter().filter(|p| p.me).count() == 1) else { return };
        self.rings |= c.people.iter().any(|p| p.speaks);
        if !self.rings { let h = c.window; self.ears.get_or_insert_with(|| Ears::new(h)).hear(&mut c.people); }
    }
    fn fresh(&self) -> bool { self.call.as_ref().is_some_and(|c| c.fresh) }
    /// What the corner says. `false`: it is another call than before, or none any more, or the first one.
    fn hear(&mut self, p: Option<Panel>) -> bool {
        let Some(p) = p else { return self.call.is_none() };
        let Some(c) = self.call.as_mut().filter(|c| c.name == p.call.name && c.place == p.call.place) else { return false };
        (c.mute, c.deaf, c.ping) = (p.call.mute, p.call.deaf, p.call.ping);
        lasts(c, &mut self.said, p.time);
        (self.link, self.mute, self.deaf, self.leave) = (Some(bare(p.link)), p.mute.map(bare), p.deaf.map(bare), p.leave.map(bare));
        true
    }
    fn meet(&mut self, r: &Room) {
        let Some(c) = &mut self.call else { return };
        let l: Vec<(Person, &Node)> = r.people.iter().filter_map(|n| person(n, &self.me).map(|p| (p, *n))).collect();
        (c.people, self.people) = (l.iter().map(|x| x.0.clone()).collect(), l.iter().map(|x| x.1.clone()).collect());
        // What is off here is known better than a picture tells it
        if let Some(p) = c.people.iter_mut().find(|p| p.me) { (p.mute, p.deaf) = (c.mute, c.deaf); p.speaks &= !c.mute; }
        c.fresh = true;
        lasts(c, &mut self.said, r.time);
    }
    /// A window without a call only has to be asked now and then. A large server takes longer to read: when it is not urgent, never more than a tenth of the time goes into it.
    fn due(&self) -> bool {
        let rest = match self.cover { Cover::No if self.soon => (self.cost * 2).max(Duration::from_millis(80)), Cover::No if self.call.is_some() && !self.fresh() => (self.cost * 9).max(Duration::from_millis(500)), Cover::No => self.cost * 9 + Duration::from_millis(if self.corner.is_some() { 3000 } else { 1000 }), _ => (self.cost * 9).max(Duration::from_millis(150)) };
        self.looked.is_none_or(|t| t.elapsed() > rest)
    }
    fn button(&self, d: Do) -> Option<&Node> { match d { Do::Mute => &self.mute, Do::Deaf => &self.deaf, Do::Leave => &self.leave, Do::Show => &self.link }.as_ref() }
    fn row(&self, who: &str) -> Option<&Node> { self.people.get(self.call.as_ref()?.people.iter().position(|p| p.name == who)?) }
    /// Reads the whole window.
    fn whole(&mut self, eyes: &Eyes, h: isize, posts: Posts) {
        let began = Instant::now();
        let n = eyes.window(h);
        self.read(n.as_ref(), h, posts);
        (self.looked, self.cost, self.soon) = (Some(Instant::now()), began.elapsed(), false);
    }
    fn read(&mut self, n: Option<&Node>, h: isize, posts: Posts) {
        let Some((n, corner)) = n.and_then(|n| Some((n, n.find(&|n| n.is("panels"))?))) else {
            self.cover = n.map_or(self.cover, |n| if n.find(&|n| n.kind == menu::MENU).is_some() { Cover::Menu } else if n.find(&|n| n.is("layer")).is_some() { Cover::Page } else { Cover::No });
            // Neither the page nor anything over it: Discord loads anew, or has crashed. That may also be a moment in between
            if self.cover != Cover::No { self.lost = None; } else if self.lost.get_or_insert_with(Instant::now).elapsed().as_secs() >= 5 { *self = Known { client: self.client, lost: self.lost, faces: std::mem::take(&mut self.faces), ..Default::default() }; }
            if self.cover == Cover::Page && let Some(c) = &mut self.call { c.fresh = false; }
            if let Some(c) = &mut self.call { for p in &mut c.people { p.speaks = false; } }
            return self.listen();
        };
        let mut layers = vec![];
        n.each(&mut |n| if n.is("layerContainer") { layers.push(bare(n)); });
        self.free = inner(HWND(h as _)).and_then(|r| menu::free(n, r));
        (self.corner, self.layers, self.cover, self.lost) = (Some(bare(corner)), layers, Cover::No, None);
        let Some(p) = panel(corner) else { *self = Known { client: self.client, corner: self.corner.take(), layers: std::mem::take(&mut self.layers), faces: std::mem::take(&mut self.faces), ..Default::default() }; return };
        if self.call.as_ref().is_none_or(|c| c.name != p.call.name || c.place != p.call.place) {
            (self.call, self.people, self.rings, self.ears, self.said) = (Some(Call { window: h, client: self.client.into(), ..p.call.clone() }), vec![], false, None, None);
        }
        self.me = p.me.clone();
        self.hear(Some(p));
        self.room = None;
        let Some(c) = &mut self.call else { return };
        c.fresh = false;
        for p in &mut c.people { p.speaks = false; }
        if let Some(r) = room(n, &c.name.clone(), &c.place.clone()) { self.room = Some(bare(r.all)); self.meet(&r); self.listen(); }
        self.see(h, posts);
    }
    /// Fetches the faces that are missing. Again and again at first, as Discord loads them late, and nobody who speaks: they have a ring over it.
    fn see(&mut self, h: isize, posts: Posts) {
        let Some(c) = &self.call else { return };
        if !c.fresh || self.cover != Cover::No || self.taken.0.is_some_and(|t| t.elapsed().as_millis() < if self.taken.1 < 15 { 300 } else { 3000 }) || !self.lacks() { return; }
        self.taken = (Some(Instant::now()), self.taken.1 + 1);
        cut(h, c, &self.people, &mut self.faces, posts);
    }
    fn lacks(&self) -> bool { self.call.as_ref().is_some_and(|c| c.people.iter().any(|p| !self.faces.contains(&p.name))) }
    /// Reads only the corner and the people again. What is not there any more, or another one, makes the whole window due.
    fn part(&mut self, eyes: &Eyes, h: isize, posts: Posts) {
        match self.corner.as_ref().and_then(|n| eyes.again(n)) { Some(n) => self.soon |= !self.hear(panel(&n)), None => self.soon |= self.corner.is_some() }
        let Some(c) = self.call.as_ref().filter(|c| c.fresh) else { return };
        let (name, place, were) = (c.name.clone(), c.place.clone(), c.people.len());
        let n = self.room.as_ref().and_then(|n| eyes.again(n));
        match n.as_ref().and_then(|n| room(n, &name, &place)) {
            Some(r) => { self.meet(&r); self.listen(); if self.call.as_ref().is_some_and(|c| c.people.len() != were) { self.taken.1 = 0; } self.see(h, posts); }
            None => self.soon = true,
        }
    }
}
/// Discord writes the time anew each second, but in a window nobody sees much later. So it only counts in the moment in which it is another one than before, and the clock does not jump back.
fn lasts(c: &mut Call, said: &mut Option<Duration>, new: Option<Duration>) {
    if new.is_none() || new == *said { return; }
    let now = new.and_then(|t| Instant::now().checked_sub(t));
    if let Some(n) = now && c.since.is_none_or(|o| n.max(o).duration_since(n.min(o)).as_secs() >= 3) { c.since = Some(n); }
    *said = new;
}
#[derive(Clone, Copy)]
struct Wish { mute: bool, deaf: bool, gone: bool, since: Instant }
impl Wish {
    /// `None`: it has come true, or it did not in all that time. A window that is small or covered may tell it late.
    fn still(self, c: &Call, small: bool) -> Option<Wish> { let came = !self.gone && (c.mute, c.deaf) == (self.mute, self.deaf); (!came && self.since.elapsed().as_millis() < if small { 20_000 } else { 2500 }).then_some(self) }
}
fn bare(n: &Node) -> Node { Node { class: n.class.clone(), name: n.name.clone(), kind: n.kind, on: n.on, at: n.at, hidden: n.hidden, kids: vec![], it: n.it.clone(), id: n.id.clone(), more: n.more, off: n.off, range: n.range } }

/// The whole window is only read when something in it is another one. In between, up to twenty times a second, just the corner with the buttons and the people of the call. Each Discord goes its own way: nothing that happens in one touches the call of another.
fn watch(from: &Receiver<In>, shared: &Mutex<Board>, posts: Posts, last: Vec<Call>, list: fn() -> Vec<(isize, &'static str)>, real: bool, follow: bool) -> windows::core::Result<()> {
    // The one before first puts everything back
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    let eyes = Eyes::new()?;
    let mut known: HashMap<isize, Known> = last.into_iter().map(|c| (c.window, Known { call: Some(c), ..Default::default() })).collect();
    let (mut told, mut listed): (String, Option<Instant>) = Default::default();
    let mut menu: Option<menu::Open> = None;
    let tell = |o: Option<&menu::Open>| win::post(HWND(posts.to as _), posts.menu, Box::into_raw(Box::new(o.map(|o| o.told()))) as usize, 0);
    let mut later: std::collections::VecDeque<In> = Default::default();
    // The windows that were sent to their call, with the page they showed before and the one that came
    let (mut sent, mut tried): (HashMap<isize, (String, Option<String>)>, Vec<(isize, String)>) = Default::default();
    // What hides the windows in which something is done
    let mut veils: HashMap<isize, Veil> = Default::default();
    loop {
        if listed.is_none_or(|t| t.elapsed().as_millis() > 1000) {
            let all = list();
            known.retain(|h, _| all.iter().any(|w| w.0 == *h));
            for (h, client) in all { known.entry(h).or_default().client = client; }
            listed = Some(Instant::now());
        }
        let began = Instant::now();
        for (h, k) in &mut known {
            if k.due() { k.whole(&eyes, *h, posts); } else if k.cover == Cover::No { k.part(&eyes, *h, posts); } else { k.listen(); }
            // A menu closes when Discord loses the keyboard. One that is open in the back was opened from here and forgotten, and hides the call. It is asked once
            let theirs = k.cover == Cover::Menu && menu.as_ref().is_none_or(|m| m.h != *h) && unsafe { GetForegroundWindow() } != HWND(*h as _);
            if !theirs { k.under = None; k.asked = false; } else if !k.asked && k.under.get_or_insert_with(Instant::now).elapsed().as_millis() > 1200 && real { k.asked = true; let v = veils.remove(h).unwrap_or_else(|| Veil::hang(*h)); eyes.uncover(*h, k.free); k.whole(&eyes, *h, posts); if !v.is_picture() || sent.contains_key(h) { veils.insert(*h, v); } }
            // Once for each call: whoever opens something else there afterwards wants to see that
            if let (Some(c), Some(l), Cover::No) = (&k.call, &k.link, k.cover) && follow && real && !tried.iter().any(|t| t.0 == *h && t.1 == c.name) {
                tried.push((*h, c.name.clone()));
                if !c.fresh { if !veil::small(HWND(*h as _)) { veils.entry(*h).or_insert_with(|| Veil::hang(*h)); } sent.entry(*h).or_insert_with(|| (page(*h), None)); press(l, Do::Show); k.soon = true; }
            }
            // A small window has nothing to show, so for faces nobody has seen yet it comes out once
            if real && k.fresh() && k.cover == Cover::No && veil::small(HWND(*h as _)) && !veils.contains_key(h) && FACES.lock().is_ok_and(|f| k.call.iter().flat_map(|c| &c.people).any(|p| !f.contains(&p.name))) { veils.insert(*h, Veil::hang(*h)); k.taken = (None, 0); k.whole(&eyes, *h, posts); }
        }
        // Somebody wants to use Discord itself: it is as before at once, and to the front
        for (h, now) in veils.iter().map(|v| (*v.0, v.1.state())).filter(|v| v.1 != Now::Fits).collect::<Vec<_>>() {
            let Some(v) = veils.remove(&h) else { continue };
            if now == Now::Small { continue; }
            if let Some(o) = menu.take_if(|m| m.h == h) { eyes.shut(o, known.get(&h).and_then(|k| k.free)); }
            if let Some((was, came)) = sent.remove(&h) { eyes.back(h, &was, came); }
            if v.is_picture() { drop(v); } else { v.lift(); }
            if now == Now::Wanted { win::post(HWND(posts.to as _), posts.front, h as usize, 0); }
        }
        let mut calls: Vec<Call> = known.values().filter_map(|k| k.call.clone()).collect();
        calls.sort_by(|a, b| (&a.client, a.window).cmp(&(&b.client, b.window)));
        let some = !calls.is_empty();
        let small = |h: isize| unsafe { IsIconic(HWND(h as _)).as_bool() || !IsWindowVisible(HWND(h as _)).as_bool() };
        let mut clients: Vec<String> = known.values().map(|k| k.client.to_string()).collect();
        clients.sort(); clients.dedup();
        let now = shared.lock().map(|mut a| { (a.seen.ready, a.seen.clients) = (true, clients); a.publish(calls, small); let s = &a.seen; format!("{:?}{:?}", s.clients, s.calls.iter().map(|c| (c.window, &c.name, &c.people, c.fresh, c.mute, c.deaf, c.ping)).collect::<Vec<_>>()) }).unwrap_or_default();
        if now != told { told = now; win::post(HWND(posts.to as _), posts.call, 0, 0); }
        for (h, (was, came)) in &mut sent { if came.is_none() && known.get(h).is_some_and(|k| k.fresh()) { *came = Some(page(*h)).filter(|p| p != was); } }
        // An open menu shows what Discord makes of it, whoever pressed there
        if let Some(o) = &menu && let Some(n) = eyes.renew(o) && n.told() != o.told() { tell(Some(&n)); menu = Some(n); }
        let next = match later.pop_front() { Some(n) => Ok(n), None => from.recv_timeout(if some { (began.elapsed() * 4).clamp(Duration::from_millis(50), Duration::from_millis(100)) } else { Duration::from_millis(250) }) };
        match next {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(In::Do(h, d)) => {
                if let Some(k) = known.get_mut(&h) && real {
                    // Under a menu the buttons are out of reach
                    if let Some(o) = menu.take_if(|m| m.h == h) { eyes.shut(o, k.free); k.whole(&eyes, h, posts); }
                    let hang = k.cover == Cover::Menu || d == Do::Show && !veil::small(HWND(h as _));
                    if hang { veils.entry(h).or_insert_with(|| Veil::hang(h)); }
                    if k.cover == Cover::Menu { eyes.uncover(h, k.free); k.whole(&eyes, h, posts); }
                    // Which button is which is looked up in this moment. Discord may have built its corner anew
                    k.part(&eyes, h, posts);
                    if d == Do::Show { sent.entry(h).or_insert_with(|| (page(h), None)); }
                    if !k.button(d).is_some_and(|n| press(n, d)) { k.whole(&eyes, h, posts); if let Some(n) = k.button(d) { press(n, d); } }
                    k.soon |= matches!(d, Do::Leave | Do::Show);
                    done(&mut veils, &sent, h);
                }
            }
            Ok(In::Ask(h, who)) => {
                if let Some(o) = menu.take() { let h = o.h; if let Some(k) = known.get_mut(&h) { eyes.shut(o, k.free); k.whole(&eyes, h, posts); } done(&mut veils, &sent, h); }
                if let Some(k) = known.get_mut(&h) && real {
                    if let std::collections::hash_map::Entry::Vacant(v) = veils.entry(h) { let out = veil::small(HWND(h as _)); v.insert(Veil::hang(h)); if out { k.whole(&eyes, h, posts); } }
                    if k.cover == Cover::Menu { eyes.uncover(h, k.free); k.whole(&eyes, h, posts); }
                    menu = eyes.menu_of(h, &who, k);
                    if menu.is_none() && k.cover == Cover::No { k.whole(&eyes, h, posts); menu = eyes.menu_of(h, &who, k); }
                    if menu.is_some() { k.cover = Cover::Menu; } else { done(&mut veils, &sent, h); }
                }
                tell(menu.as_ref());
            }
            Ok(In::Line(id, to)) => {
                // Of a pull only the last place counts
                let mut to = to;
                while let Ok(m) = from.try_recv() { match m { In::Line(i, t @ Some(_)) if i == id && later.is_empty() => to = t, m => later.push_back(m) } }
                // Somebody may have closed it in Discord
                let there = menu.take().and_then(|o| eyes.renew(&o).or_else(|| { let k = known.get_mut(&o.h)?; k.whole(&eyes, o.h, posts); let n = eyes.menu_of(o.h, &o.who, k); if n.is_some() { k.cover = Cover::Menu; } n }));
                let Some(mut o) = there else { tell(None); for h in known.keys() { done(&mut veils, &sent, *h); } continue };
                // Minimised since it was opened
                if real && veil::small(HWND(o.h as _)) { veils.remove(&o.h); veils.insert(o.h, Veil::hang(o.h)); match eyes.renew(&o) { Some(n) => o = n, None => { tell(None); continue } } }
                let Some((l, n)) = o.lines.iter().find(|l| l.0.id == id).cloned() else { menu = Some(o); continue };
                match (l.what, to) {
                    (What::Slide(..), Some(v)) => { if menu::slide(&eyes, &mut o, &id, v).is_none() { crate::log("discord: the volume could not be set"); } menu = Some(o); }
                    (What::Tick(_), _) if eyes.same(&l, &n) => { press(&n, Do::Mute); std::thread::sleep(Duration::from_millis(60)); menu = Some(o); }
                    (What::Press, _) if eyes.same(&l, &n) => {
                        let h = o.h;
                        press(&n, Do::Show);
                        if l.shows() {
                            // From here on it belongs to whoever pressed
                            sent.remove(&h);
                            if let Some(v) = veils.remove(&h) { if v.is_picture() { drop(v); } else { v.lift(); } }
                            win::post(HWND(posts.to as _), posts.front, h as usize, 0);
                        } else {
                            // The menu closes by itself. Whoever helps with that may press something else
                            if !eyes.gone(&o, 1500) { eyes.shut(o, known.get(&h).and_then(|k| k.free)); }
                            if let Some(k) = known.get_mut(&h) { k.whole(&eyes, h, posts); }
                            done(&mut veils, &sent, h);
                        }
                    }
                    _ => menu = Some(o),
                }
            }
            Ok(In::Shut) => if let Some(o) = menu.take() { let h = o.h; if let Some(k) = known.get_mut(&h) { eyes.shut(o, k.free); k.whole(&eyes, h, posts); } done(&mut veils, &sent, h); },
            _ => {
                if let Some(o) = menu.take() { let f = known.get(&o.h).and_then(|k| k.free); eyes.shut(o, f); }
                for (h, (was, came)) in sent { eyes.back(h, &was, came); }
                return Ok(())
            }
        }
    }
}
/// Nothing is done in the window any more: whoever can see it sees it itself again. One that was small stays out until the end, and one that shows another page than before is hidden as long as it does.
fn done(veils: &mut HashMap<isize, Veil>, sent: &HashMap<isize, (String, Option<String>)>, h: isize) { if !sent.contains_key(&h) && veils.get(&h).is_some_and(|v| v.is_picture()) { veils.remove(&h); } }
/// Where the inside of a window is on the screen. `None`: it has no place there.
fn inner(h: HWND) -> Option<RECT> {
    if veil::small(h) { return None; }
    let (mut r, mut p) = (RECT::default(), POINT::default());
    unsafe { GetClientRect(h, &mut r).ok()?; let _ = ClientToScreen(h, &mut p); }
    Some(RECT { left: p.x, top: p.y, right: p.x + r.right, bottom: p.y + r.bottom })
}
/// What the window shows, as its title says it, without the number of unread messages before it.
fn page(h: isize) -> String { let t = win::title_of(HWND(h as _)); t.trim_start_matches(|c: char| "()• ".contains(c) || c.is_ascii_digit()).to_string() }
impl Eyes {
    /// The menu of somebody, if it is still them who stand there.
    fn menu_of(&self, h: isize, who: &str, k: &Known) -> Option<menu::Open> { let n = k.row(who)?; person(&self.again(n)?, &k.me).filter(|p| p.name == who)?; self.bring(h, who, n, &k.layers) }
    /// Back to the page from before, with the button at the top of Discord. Not if somebody has opened another one meanwhile.
    fn back(&self, h: isize, was: &str, came: Option<String>) {
        let began = Instant::now();
        while page(h) == was { if began.elapsed().as_millis() > 500 { return; } std::thread::sleep(Duration::from_millis(20)); }
        if came.is_some_and(|c| c != page(h)) { return; }
        if let Some(w) = self.window(h) && let Some(b) = w.find(&|n| n.is("leading")).and_then(|n| n.find(&|b| b.kind == BUTTON && !b.is("disabled"))) { press(b, Do::Show); }
    }
}
/// Whether this window belongs to a Discord.
pub fn owns(h: HWND) -> bool { client(&open::path_of(open::process_of(h))).is_some() }
/// The same as a click on it. `false`: it is not there any more.
fn press(n: &Node, d: Do) -> bool {
    let Some(e) = &n.it else { return false };
    unsafe {
        if matches!(d, Do::Mute | Do::Deaf) && e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.Toggle()).is_ok() { return true; }
        let done = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke());
        if let Err(x) = &done { crate::log(&format!("discord {d:?}: {x}")); }
        done.is_ok()
    }
}
/// Whose face was ever sent. A window that is small has to come out for them, so that is not done twice.
static FACES: Mutex<Vec<String>> = Mutex::new(vec![]);
/// The faces are pictures without words, so they are cut out of the window. Once for each person, and only when the window shows them.
fn cut(h: isize, call: &Call, people: &[Node], had: &mut Vec<String>, posts: Posts) {
    let w = HWND(h as _);
    let want: Vec<(&Person, &Node)> = call.people.iter().zip(people).filter(|(p, n)| !n.hidden && !p.speaks && !had.contains(&p.name)).collect();
    if want.is_empty() || unsafe { !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() } { return; }
    let r = win::rect_of(w);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let Some(all) = picture(w, width, height) else { return };
    let scale = win::scale(w);
    for (p, n) in want {
        // 24 points wide, 8 from the left edge of the line, in the middle of its height. In a private call it is all there is of somebody
        let whole = n.is("participant");
        let size = if whole { (n.at.right - n.at.left).min(n.at.bottom - n.at.top) } else { (24.0 * scale).round() as i32 };
        let (x, y) = (n.at.left - r.left + if whole { 0 } else { (8.0 * scale).round() as i32 }, (n.at.top + n.at.bottom) / 2 - r.top - size / 2);
        if size < 16 { continue; }
        if x < 0 || y < 0 || x + size > width || y + size > height { continue; }
        let mut b = Vec::with_capacity((size * size * 4) as usize);
        for j in 0..size { let from = (((y + j) * width + x) * 4) as usize; b.extend_from_slice(&all[from..from + (size * 4) as usize]); }
        if !round(&b, size as usize) { continue; }
        for v in b.chunks_exact_mut(4) { v[3] = 255; }
        had.push(p.name.clone());
        if let Ok(mut f) = FACES.lock() && !f.contains(&p.name) { f.push(p.name.clone()); }
        win::post(HWND(posts.to as _), posts.face, Box::into_raw(Box::new((p.name.clone(), Pixels { w: size as u32, h: size as u32, data: b }) as Face)) as usize, 0);
    }
}
/// It is a round picture on one colour: its corners are alike, and its middle is not.
fn round(b: &[u8], n: usize) -> bool {
    let at = |x: usize, y: usize| [b[(y * n + x) * 4], b[(y * n + x) * 4 + 1], b[(y * n + x) * 4 + 2]].map(|v| v as i32);
    let far = |a: [i32; 3], c: [i32; 3]| a.iter().zip(c).map(|(a, c)| (a - c).abs()).max().unwrap_or(0);
    let c = at(0, 0);
    [(n - 1, 0), (0, n - 1), (n - 1, n - 1)].iter().all(|p| far(c, at(p.0, p.1)) < 10) && (0..n).filter(|i| far(c, at(*i, n / 2)) > 12).count() > n / 2
}
/// What a window shows, also when others are in front of it.
fn picture(h: HWND, w: i32, ht: i32) -> Option<Vec<u8>> {
    if !(1..=8000).contains(&w) || !(1..=8000).contains(&ht) { return None; }
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -ht, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let r = made.ok().and_then(|b| {
            let old = SelectObject(dc, b.into());
            // 2: also what the graphics card has drawn
            let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let _ = GdiFlush();
            let v = ok.then(|| std::slice::from_raw_parts(bits as *const u8, (w * ht * 4) as usize).to_vec());
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            v
        });
        let _ = DeleteDC(dc);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(kind: i32, class: &str, name: &str, kids: Vec<Node>) -> Node { Node { kind, class: class.into(), name: name.into(), kids, ..Default::default() } }
    fn t(name: &str) -> Node { n(TEXT, "", name, vec![]) }
    fn user(name: &str, speaks: bool, rest: Vec<Node>) -> Node {
        let mut k = vec![n(BUTTON, "focusTarget_EE", name, vec![]), n(50026, "container_kQ", "", vec![n(50026, "usernameContainer_kQ", "", vec![n(50026, if speaks { "username_YU usernameSpeaking_YU" } else { "username_YU" }, "", vec![t(name)])])])];
        k.extend(rest);
        n(50026, "voiceUser_YU clickable_YU", "", k)
    }
    fn button(class: &str, on: Option<bool>) -> Node { Node { on, ..n(BUTTON, class, "", vec![]) } }
    fn window(link: &str, rows: Vec<Node>) -> Node {
        n(50033, "", "", vec![n(50008, "", "", rows), n(50026, "panels_pog vc-dock", "", vec![
            button("button_Y", None), n(BUTTON, "clickablePing_4L", "", vec![t("21 ms")]), n(LINK, "", link, vec![]), button("button_Y", None), button("button_9", None),
            n(50026, "accountPopoutButtonWrapper_g6", "", vec![button("accountPopoutButton_g6", None), t("Me"), t("online")]), button("audioButtonWithMenu_gK", Some(true)), button("chevron_gK", None), button("audioButtonWithMenu_gK", Some(false)),
        ])])
    }
    #[test]
    fn reads_a_call() {
        let row = |kind: i32, name: &str, people: Vec<Node>| { let mut k = vec![n(kind, "link_TN", name, vec![])]; k.extend(people); n(50007, "containerDefault_Wx", "", k) };
        let w = window("Lounge / My / place", vec![
            row(BUTTON, "Lounge 2 (voice channel), 1 of 6 users", vec![user("Wrong one", false, vec![])]),
            row(LINK, "Lounge (voice channel), 4 of 6 users, call duration 1 hour, 2 minutes, 5 seconds", vec![user("Me", true, vec![]), user("Robin", true, vec![n(50026, "badge_4g", "", vec![t("LIVE")])]), user("Sam", true, vec![t("Muted")]), user("Kim", false, vec![t("Muted"), t("Deafened")])]),
        ]);
        let p = panel(&w).unwrap();
        assert_eq!((p.call.name.as_str(), p.call.place.as_str(), p.call.ping, p.call.mute, p.call.deaf, p.me.first().map(String::as_str)), ("Lounge", "My / place", 21, true, false, Some("Me")));
        assert!(std::ptr::eq(p.leave.unwrap(), &w.kids[1].kids[3]), "the button right behind the channel");
        let r = room(&w, "Lounge", "My / place").unwrap();
        assert_eq!(r.time, Some(Duration::from_secs(3725)));
        assert!(std::ptr::eq(r.all, &w.kids[0].kids[1]), "only the line of the channel is read again");
        let me = ["Me".to_string()];
        let l: Vec<Person> = r.people.iter().filter_map(|x| person(x, &me)).collect();
        let is = |i: usize| (l[i].name.as_str(), l[i].speaks, l[i].mute, l[i].deaf, l[i].live, l[i].me);
        assert_eq!([is(0), is(1), is(2), is(3)], [("Me", true, false, false, false, true), ("Robin", true, false, false, true, false), ("Sam", false, true, false, false, false), ("Kim", false, true, true, false, false)]);
        // Another language has other words, but as many of them
        let k = person(&user("Kim", false, vec![t("Stummgeschaltet"), t("Taub")]), &me).unwrap();
        assert!(k.mute && k.deaf && !person(&user("Kim", false, vec![]), &me).unwrap().mute);
        // Another server is open: the call is known, its people are not
        assert!(room(&window("Lounge / My place", vec![]), "Lounge", "My place").is_none());
    }
    #[test]
    fn reads_a_private_call() {
        let tile = |name: &str, ring: &str, more: Vec<Node>| { let mut k = vec![n(BUTTON, "focusTarget_E", name, vec![]), n(50026, "wrapper_a", "", vec![n(50026, "callAvatarMaskContainer_a", "", vec![n(50026, ring, "", vec![])])])]; k.extend(more); n(50007, "transition_F participant_F", "", k) };
        let w = window("Robin 1:02:05", vec![n(50008, "root_F voiceCallWrapper_F", "", vec![tile("Me", "border_a speaking_a", vec![]), tile("Call tile, Robin", "border_a", vec![n(50026, "mutedIcon_a", "", vec![])])])]);
        let p = panel(&w).unwrap();
        assert_eq!((p.call.name.as_str(), p.call.place.as_str(), p.time.map(|s| s.as_secs())), ("Robin", "", Some(3725)), "the time is not a part of the name");
        assert_eq!([timed("Room 12").0, timed("At 9:5x").0, timed("12:34").0], ["Room 12", "At 9:5x", "12:34"]);
        let l: Vec<Person> = room(&w, "Robin", "").unwrap().people.iter().filter_map(|x| person(x, &p.me)).collect();
        assert_eq!(l.iter().map(|p| (p.name.as_str(), p.me, p.speaks, p.mute)).collect::<Vec<_>>(), [("Me", true, true, false), ("Robin", false, false, true)]);
    }
    #[test]
    fn hears_who_speaks() {
        let mut l = [Person { me: true, ..Default::default() }, Person::default()];
        let mut last = [None; 2];
        let mut is = |mic, out, l: &mut [Person; 2]| { heard(&mut last, mic, out, l); (l[0].speaks, l[1].speaks) };
        assert_eq!([is(0.01, 0.0, &mut l), is(0.01, 0.2, &mut l), is(0.3, 0.0, &mut l)], [(false, false), (false, true), (true, true)], "the end of a word is not the end");
        l[0].mute = true;
        assert_eq!(is(0.3, 0.2, &mut l), (false, true), "whoever is silent does not speak");
    }
    #[test]
    fn reads_a_menu() {
        let item = |id: &str, name: &str, kids: Vec<Node>| { let mut k = vec![t(name)]; k.extend(kids); Node { id: format!("user-context-{id}"), kids: k, ..Node::default() } };
        let gap = || n(50038, "", "", vec![]);
        let slider = Node { kind: 50015, range: Some((80.0, 200.0)), ..Node::default() };
        let m = Node { id: "user-context".into(), kids: vec![item("note", "Add Note", vec![t("Only visible to you")]), gap(), item("user-volume", "User Volume", vec![slider]), gap(), Node { more: true, ..item("apps", "Apps", vec![]) }, gap(),
            Node { on: Some(true), ..item("mute", "Mute", vec![]) }, Node { class: "item_A colorDanger_A".into(), ..item("block", "Block", vec![]) }, gap()], ..Node::default() };
        let l: Vec<(String, What, bool)> = menu::lines(&m).into_iter().map(|l| (l.0.name, l.0.what, l.0.bad)).collect();
        let is = |s: &str, w, bad| (s.to_string(), w, bad);
        assert_eq!(l, [is("Add Note", What::Press, false), is("", What::Gap, false), is("User Volume", What::Slide(80.0, 200.0), false), is("", What::Gap, false), is("Mute", What::Tick(true), false), is("Block", What::Press, true)], "no way into another menu, and no line before nothing");
    }
    #[test]
    fn without_a_call_there_is_none() {
        assert!(panel(&n(50033, "", "", vec![n(50026, "panels_x", "", vec![button("audioButtonWithMenu_gK", Some(false))])])).is_none());
        assert!(panel(&Node::default()).is_none());
        assert_eq!([client(r"c:\a\discord.exe"), client(r"c:\a\discordcanary.exe"), client(r"c:\a\notdiscord.exe")], [Some("Discord"), Some("Discord Canary"), None]);
    }
    #[test]
    fn a_press_counts_until_the_window_shows_it() {
        let read = |mute, deaf| vec![Call { window: 7, mute, deaf, ..Default::default() }];
        let mut b = Board::default();
        let is = |b: &Board| b.seen.calls.first().map(|c| (c.mute, c.deaf));
        // Muted, then deaf: hearing again is still muted
        b.publish(read(true, false), |_| false);
        b.press(7, Do::Deaf);
        assert_eq!(is(&b), Some((true, true)));
        // Somebody speaks, and an older look at the window comes in
        for _ in 0..5 { b.publish(read(true, false), |_| false); assert_eq!(is(&b), Some((true, true)), "it jumped back"); }
        b.publish(read(true, true), |_| false);
        b.press(7, Do::Deaf);
        assert_eq!(is(&b), Some((true, false)));
        b.publish(read(true, false), |_| false);
        // Fast fingers: each press counts, before the window shows the first one
        b.press(7, Do::Mute); b.press(7, Do::Deaf); b.press(7, Do::Mute);
        assert_eq!(is(&b), Some((false, false)));
        // Discord did not do it, a server can forbid that: after a while the window is right
        b.publish(read(false, false), |_| false);
        b.press(7, Do::Mute);
        b.wishes.get_mut(&7).unwrap().since = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        b.publish(read(false, false), |_| true);
        assert_eq!(is(&b), Some((true, false)), "a minimised window tells it late");
        b.publish(read(false, false), |_| false);
        assert_eq!(is(&b), Some((false, false)));
        // Left: gone at once, although the window still shows the call
        b.press(7, Do::Leave);
        assert!(is(&b).is_none());
        b.publish(read(false, false), |_| false);
        assert!(is(&b).is_none());
    }
    #[test]
    fn a_face_is_round() {
        let make = |f: &dyn Fn(i32, i32) -> u8| (0..24 * 24).flat_map(|i| { let v = f(i % 24 - 12, i / 24 - 12); [v, v, v, 255] }).collect::<Vec<u8>>();
        assert!(round(&make(&|x, y| if x * x + y * y < 130 { 200 } else { 30 }), 24));
        assert!(!round(&make(&|_, _| 30), 24) && !round(&make(&|x, _| if x < 0 { 200 } else { 30 }), 24));
    }
    /// The stand-in in a browser, on a desktop nobody sees. AB_BROWSER: which one, with a profile of its own. Only Electron can open more than one.
    fn browser(f: impl FnOnce(isize)) { browsers(1, |l| f(l[0])) }
    fn browsers(count: usize, f: impl FnOnce(&[isize])) {
        let Some(b) = std::env::var_os("AB_BROWSER") else { return };
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let d = std::env::temp_dir().join(format!("antibloat-standin-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("page.html"), include_str!("discord/standin.html")).unwrap();
        // Electron is what Discord is made of: it goes on working while its window is small, which a browser does not
        let mut c = std::process::Command::new(&b);
        if b.to_string_lossy().ends_with("electron.exe") {
            std::fs::write(d.join("package.json"), r#"{"name":"standin","main":"main.js"}"#).unwrap();
            std::fs::write(d.join("main.js"), "const { app, BrowserWindow } = require('electron'); app.whenReady().then(() => { for (let i = COUNT; i--;) new BrowserWindow({ width: 700, height: 500, frame: false, webPreferences: { backgroundThrottling: false } }).loadFile('page.html'); }); app.on('window-all-closed', () => app.quit());".replace("COUNT", &count.to_string())).unwrap();
            c.arg(format!("--user-data-dir={}", d.join("profile").display())).arg(&d);
        } else {
            c.args(["--no-first-run", "--no-default-browser-check", "--disable-sync", "--disable-background-networking", "--force-renderer-accessibility", "--window-size=700,500", "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows"]).arg(format!("--user-data-dir={}", d.join("profile").display())).arg(format!("--app=file:///{}", d.join("page.html").display().to_string().replace('\\', "/")));
        }
        let mut c = c.spawn().unwrap();
        extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { if win::title_of(h) == "Stand-in" { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); } } true.into() }
        let mut l: Vec<isize> = vec![];
        let began = Instant::now();
        while l.len() < count && began.elapsed().as_secs() < 20 { l.clear(); unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)); } std::thread::sleep(Duration::from_millis(100)); }
        // Whatever happens, the browser goes
        let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&l)));
        for h in &l { win::post(HWND(*h as _), WM_CLOSE, 0, 0); }
        std::thread::sleep(Duration::from_millis(1500));
        let _ = c.kill(); let _ = c.wait();
        std::thread::sleep(Duration::from_millis(500));
        let _ = std::fs::remove_dir_all(&d);
        if let Err(e) = went { std::panic::resume_unwind(e); }
    }
    /// Presses the buttons for real, in a page built like Discord.
    #[test]
    #[ignore = "starts a browser"]
    fn presses_the_buttons() {
        browser(|h| {
        let eyes = Eyes::new().unwrap();
        let look = || eyes.window(h).unwrap_or_default();
        let state = || { let w = look(); panel(&w).map(|p| (p.call.mute, p.call.deaf, room(&w, "Lounge", "Place").map_or(0, |c| c.people.len()))) };
        let until = |want: Option<(bool, bool, usize)>| { let t = Instant::now(); loop { let s = state(); if s == want { return true; }
                if t.elapsed().as_secs() > 12 { println!("is {s:?}, should be {want:?}"); return false; } std::thread::sleep(Duration::from_millis(60)); } };
        let hit = |d: Do| { let w = look(); if let Some(p) = panel(&w) { let n = match d { Do::Mute => p.mute, Do::Deaf => p.deaf, Do::Leave => p.leave, Do::Show => Some(p.link) }; let t = Instant::now(); press(n.unwrap(), d); if t.elapsed().as_millis() > 100 { println!("{d:?}: BAD, took {:?}", t.elapsed()); } } };
        let mut all = vec![("found", h != 0), ("read", until(Some((false, false, 2))))];
        hit(Do::Mute); all.push(("mute", until(Some((true, false, 2)))));
        hit(Do::Mute); all.push(("unmute", until(Some((false, false, 2)))));
        hit(Do::Deaf); all.push(("deafen", until(Some((true, true, 2)))));
        hit(Do::Deaf); all.push(("hear again", until(Some((false, false, 2)))));
        // The way the panel sees it: one press is one change, and nothing jumps back while others talk
        static AT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
        AT.store(h, std::sync::atomic::Ordering::SeqCst);
        let r = Reader::of(Posts::default(), vec![], || vec![(AT.load(std::sync::atomic::Ordering::SeqCst), "Stand-in")], true, false);
        let now = || r.seen().calls.first().map(|c| (c.mute, c.deaf));
        let t = Instant::now();
        while now().is_none() && t.elapsed().as_secs() < 5 { std::thread::sleep(Duration::from_millis(5)); }
        for (name, d, want) in [("panel: deafen", Do::Deaf, (true, true)), ("panel: hear again", Do::Deaf, (false, false)), ("panel: mute", Do::Mute, (true, false)), ("panel: deafen when muted", Do::Deaf, (true, true)), ("panel: hear again, still muted", Do::Deaf, (true, false)), ("panel: deafen once more", Do::Deaf, (true, true)), ("panel: microphone on brings both", Do::Mute, (false, false))] {
            let (from, t) = (now(), Instant::now());
            r.tell(h, d);
            let (mut l, mut first) = (vec![(from, 0)], 0);
            while t.elapsed().as_millis() < 3200 { let s = now(); if l.last().unwrap().0 != s { l.push((s, t.elapsed().as_millis())); if first == 0 { first = t.elapsed().as_millis(); } } std::thread::sleep(Duration::from_millis(2)); }
            let good = l.len() == 2 && l[1].0 == Some(want) && first < 60 && state().map(|s| (s.0, s.1)) == Some(want);
            println!("{name}: {} {:?}", if good { "good" } else { "BAD" }, l);
            all.push((name, good));
        }
        drop(r);
        hit(Do::Show); std::thread::sleep(Duration::from_millis(500)); all.push(("show", win::title_of(HWND(h as _)) == "Page server"));
        // Minimised it can be pressed as well, and stays small. This browser only tells about it once it is large again, Discord at once: it has switched the rest for hidden windows off
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWMINNOACTIVE); }
        std::thread::sleep(Duration::from_millis(700));
        hit(Do::Deaf); all.push(("stays minimised", unsafe { IsIconic(HWND(h as _)) }.as_bool()));
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWNOACTIVATE); }
        all.push(("deafen while minimised", until(Some((true, true, 2)))));
        hit(Do::Leave); all.push(("leave", until(None)));
        println!("{all:?}");
        assert!(all.iter().all(|x| x.1));
        });
    }
    /// Others come, go and are silent, another page is open, a private call: how long it takes until it is known. Then the menu of somebody, pressed line by line.
    #[test]
    #[ignore = "starts a browser"]
    fn sees_everything_at_once() {
        browser(|h| {
        static AT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
        AT.store(h, std::sync::atomic::Ordering::SeqCst);
        let hub = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("Static"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.unwrap();
        let (menus, front) = (win::APP + 1, win::APP + 2);
        let r = Reader::of(Posts { to: hub.0 as isize, call: win::APP + 3, face: win::APP + 4, menu: menus, front }, vec![], || vec![(AT.load(std::sync::atomic::Ordering::SeqCst), "Stand-in")], true, false);
        let eyes = Eyes::new().unwrap();
        let mut good = true;
        let mut check = |what: &str, ok: bool, t: Instant| { println!("{what}: {} after {} ms", if ok { "good" } else { "BAD" }, t.elapsed().as_millis()); if !ok { println!("    title {:?}", win::title_of(HWND(h as _))); } good &= ok; };
        let until = |most: u64, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { if t.elapsed().as_millis() as u64 > most { return false; } std::thread::sleep(Duration::from_millis(3)); } true };
        let who = || r.seen().calls.first().map(|c| (c.fresh, c.people.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(" "))).unwrap_or_default();
        let is = |f: bool, l: &str| (f, l.to_string());
        let t = Instant::now(); check("the call", until(8000, &|| who() == is(true, "Me Robin")), t);
        let all = eyes.window(h).unwrap();
        let hit = |name: &str| { let b = all.find(&|n| n.kind == BUTTON && n.name == name).unwrap_or_else(|| panic!("no button {name}")); press(b, if name == "Mute" { Do::Mute } else { Do::Show }); Instant::now() };
        let title = || win::title_of(HWND(h as _));
        let t = hit("join"); check("somebody comes", until(400, &|| who() == is(true, "Me Robin Sam")), t);
        let t = hit("leave"); check("and goes", until(400, &|| who() == is(true, "Me Robin")), t);
        let t = hit("silent"); check("is silent", until(400, &|| r.seen().calls.first().is_some_and(|c| c.people.iter().any(|p| p.name == "Robin" && p.mute))), t);
        let t = hit("Mute"); check("my microphone, pressed in Discord", until(400, &|| r.seen().calls.first().is_some_and(|c| c.mute && c.people[0].mute)), t);
        hit("Mute");
        // The menu
        // Waits for the menu that is as it should be, and says what came instead
        let answer = |most: u64, ok: &dyn Fn(&Menu) -> bool| { let (t, mut last) = (Instant::now(), None); loop {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, Some(hub), 0, 0, PM_REMOVE) }.as_bool() {
                let new = if m.message == menus { *unsafe { Box::from_raw(m.wParam.0 as *mut Option<Menu>) } } else if m.message == front { Some(Menu { window: m.wParam.0 as isize, who: "front".into(), lines: vec![] }) } else { continue };
                if new.as_ref().is_some_and(ok) { return true; }
                last = Some(new);
            }
            if t.elapsed().as_millis() as u64 > most { if let Some(l) = last { println!("    came: {l:?}"); } return false; }
            std::thread::sleep(Duration::from_millis(3)); } };
        let what = |m: &Menu, id: &str| m.lines.iter().find(|l| l.id == format!("user-context-{id}")).map(|l| l.what);
        // The number in the title, however the edge of a point falls
        let near = |who: &str, v: i32| title().strip_prefix(&format!("volume {who} ")).and_then(|t| t.parse::<i32>().ok()).is_some_and(|n| (n - v).abs() < 2);
        for person in ["Robin", "Me"] {
            let t = Instant::now(); r.ask(h, person);
            check(&format!("menu of {person}"), answer(2500, &|m| m.who == person && m.lines.len() == 9 && what(m, "mute") == Some(What::Tick(false)) && what(m, "user-volume") == Some(What::Slide(100.0, 200.0)) && what(m, "apps").is_none()), t);
            let t = Instant::now(); r.line("user-context-mute", None);
            check("silenced", answer(1500, &|m| what(m, "mute") == Some(What::Tick(true))) && until(300, &|| title() == format!("user-context-mute {person} true")), t);
            let t = Instant::now(); r.line("user-context-user-volume", Some(150.0)); 
            check("volume", answer(1500, &|m| matches!(what(m, "user-volume"), Some(What::Slide(v, _)) if (v - 150.0).abs() < 2.0)) && until(300, &|| near(person, 150)), t);
            let t = Instant::now(); for v in 0..60 { r.line("user-context-user-volume", Some(200.0 - v as f32 * 3.0)); std::thread::sleep(Duration::from_millis(4)); }
            check("pulled to 23", until(1500, &|| near(person, 23)), t);
        }
        // Somebody closes it in Discord meanwhile: it is opened again for the next press
        menu::tap(HWND(h as _), 660, 440);
        check("closed there", until(500, &|| title() == "Closed by press"), Instant::now());
        let t = Instant::now(); r.line("user-context-mute", None); 
        check("and still taken back", answer(2500, &|m| what(m, "mute") == Some(What::Tick(false))) && until(300, &|| title() == "user-context-mute Me false"), t);
        // Minimised: the volume needs a place on the screen
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWMINNOACTIVE); } std::thread::sleep(Duration::from_millis(300));
        let t = Instant::now(); r.line("user-context-user-volume", Some(60.0));
        check("volume of a minimised one", until(3000, &|| near("Me", 60)), t);
        let t = Instant::now(); r.shut();
        check("closed, and nobody sees it", until(1500, &|| title().starts_with("Closed by")) && unsafe { !GetPropW(HWND(h as _), windows::core::w!("AntiBloat.Glass")).is_invalid() }, t);
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWNOACTIVATE); } std::thread::sleep(Duration::from_millis(300));
        // A line that needs Discord brings it to the front, others do not
        let robin = |m: &Menu| m.who == "Robin";
        r.ask(h, "Robin"); answer(2500, &robin); let t = Instant::now(); r.line("user-context-user-profile", None);
        check("profile", answer(1500, &|m| m.who == "front" && m.window == h) && until(300, &|| title() == "Closed by user-context-user-profile"), t);
        r.ask(h, "Robin"); answer(2500, &robin); let t = Instant::now(); r.line("user-context-copy-id", None);
        check("a number is copied", !answer(500, &|m| m.who == "front") && until(300, &|| title() == "Closed by user-context-copy-id"), t);
        // Other pages
        let t = hit("other"); check("another page", until(600, &|| who() == is(false, "Me Robin")), t);
        std::thread::sleep(Duration::from_millis(700));
        let t = Instant::now(); r.tell(h, Do::Show); check("and back", until(700, &|| who().0), t);
        let t = hit("private"); check("private call", until(900, &|| who() == is(true, "Me Robin") && r.seen().calls[0].people[0].me && r.seen().calls[0].name == "Robin"), t);
        check("somebody speaks there", until(900, &|| r.seen().calls[0].people[1].speaks), Instant::now());
        let t = Instant::now(); r.ask(h, "Robin"); check("menu there", answer(2500, &|m| m.who == "Robin" && m.lines.len() == 9), t);
        let t = Instant::now(); drop(r); check("the end closes it", until(1500, &|| title().starts_with("Closed by")), t); rest();
        // The page of the call opens by itself, and the other one is there again afterwards. Not if somebody went on to a third one
        let follow = || Reader::of(Posts::default(), vec![], || vec![(AT.load(std::sync::atomic::Ordering::SeqCst), "Stand-in")], true, true);
        let fresh = |r: &Reader| until(1500, &|| r.seen().calls.first().is_some_and(|c| c.fresh && c.people.len() == 2));
        for on in [false, true] {
            hit("other"); until(500, &|| title() == "Page other");
            let t = Instant::now(); let r = follow(); check("opened by itself", fresh(&r) && title() == "Page server", t);
            if on { std::thread::sleep(Duration::from_millis(300)); hit("private"); until(500, &|| title() == "Page private"); std::thread::sleep(Duration::from_millis(600)); }
            let t = Instant::now(); drop(r);
            if on { std::thread::sleep(Duration::from_millis(900)); check("a third page stays", title() == "Page private", t); } else { check("and the other one again", until(1500, &|| title() == "Page other"), t); }
        }
        hit("other"); until(500, &|| title() == "Page other");
        let t = Instant::now(); drop(follow()); check("opened and closed at once", until(1500, &|| title() != "Page other") || title() == "Page other", t);
        std::thread::sleep(Duration::from_millis(900)); check("nothing is left behind", title() == "Page other", t);
        unsafe { let _ = DestroyWindow(hub); }
        assert!(good);
        });
    }
    /// While a menu or the settings are open, Discord hides the rest of its window from screen readers. The call goes on, and its buttons still work.
    #[test]
    #[ignore = "starts a browser"]
    fn stays_while_something_covers_it() {
        browser(|h| {
        static AT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
        AT.store(h, std::sync::atomic::Ordering::SeqCst);
        let hub = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("Static"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.unwrap();
        let menus = win::APP + 1;
        let new = || Reader::of(Posts { to: hub.0 as isize, menu: menus, ..Default::default() }, vec![], || vec![(AT.load(std::sync::atomic::Ordering::SeqCst), "Stand-in")], true, false);
        let mut r = new();
        let eyes = Eyes::new().unwrap();
        let good = std::cell::Cell::new(true);
        let check = |what: &str, ok: bool, t: Instant| { println!("{what}: {} after {} ms", if ok { "good" } else { "BAD" }, t.elapsed().as_millis()); good.set(good.get() && ok); };
        let until = |most: u64, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { if t.elapsed().as_millis() as u64 > most { return false; } std::thread::sleep(Duration::from_millis(5)); } true };
        let people = |r: &Reader| r.seen().calls.first().map_or(0, |c| c.people.len());
        // The whole time, not only at the end
        let stays = |r: &Reader, ms: u64, fresh: bool| { let t = Instant::now(); while (t.elapsed().as_millis() as u64) < ms { let s = r.seen(); if s.calls.len() != 1 || s.calls[0].people.len() != 2 || s.calls[0].fresh != fresh { println!("    gone after {:?}: {} calls", t.elapsed(), s.calls.len()); return false; } std::thread::sleep(Duration::from_millis(5)); } true };
        let comes = |most: u64| until(most, &|| { let mut m = MSG::default(); let mut came = false; while unsafe { PeekMessageW(&mut m, Some(hub), 0, 0, PM_REMOVE) }.as_bool() { if m.message == menus { came |= unsafe { Box::from_raw(m.wParam.0 as *mut Option<Menu>) }.is_some(); } } came });
        let covered = || eyes.window(h).is_some_and(|w| w.find(&|n| n.is("panels")).is_none());
        // Small, or out where nobody can see it
        let small = || unsafe { IsIconic(HWND(h as _)).as_bool() || !GetPropW(HWND(h as _), windows::core::w!("AntiBloat.Glass")).is_invalid() };
        let title = || win::title_of(HWND(h as _));
        let theirs = || { let w = eyes.window(h).unwrap(); let n = w.find(&|n| n.is("username") && n.texts().contains(&"Robin")).unwrap(); unsafe { n.it.as_ref().unwrap().cast::<IUIAutomationElement3>().unwrap().ShowContextMenu().unwrap(); } until(1500, &covered) };
        let mute = |r: &Reader, on: bool| { r.tell(h, Do::Mute); until(1500, &|| eyes.window(h).is_some_and(|w| panel(&w).is_some_and(|p| p.call.mute == on))) };
        let t = Instant::now(); check("the call", until(8000, &|| people(&r) == 2), t);
        let t = Instant::now(); r.ask(h, "Robin"); check("menu", comes(2500) && covered(), t);
        let t = Instant::now(); check("the call stays while it is open", stays(&r, 4500, true), t);
        r.line("user-context-mute", None); check("also while something is pressed in it", until(700, &|| title() == "user-context-mute Robin true") && stays(&r, 1500, true), t);
        let t = Instant::now(); r.shut(); check("closed", until(1200, &|| !covered()), t);
        let t = Instant::now(); check("a menu of their own", theirs() && stays(&r, 4000, true), t);
        let t = Instant::now(); check("mute goes through it", mute(&r, true) && !covered(), t);
        let t = Instant::now(); check("and back", mute(&r, false) && stays(&r, 500, true), t);
        // Minimised all the time
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWMINNOACTIVE); } std::thread::sleep(Duration::from_millis(500));
        for who in ["Robin", "Me"] {
            let t = Instant::now(); r.ask(h, who); check(&format!("menu of {who} in a small window"), comes(2500) && stays(&r, 3500, true) && small(), t);
            if who == "Me" { let t = Instant::now(); r.shut(); check("closed there", until(2500, &|| !covered() && small()), t); }
        }
        let t = Instant::now(); check("mute after it", mute(&r, true) && mute(&r, false) && small(), t);
        // Left open by a version before this one: nobody can see it, and it hides the call
        drop(r); check("left open", theirs(), t);
        r = new(); let t = Instant::now(); check("a menu nobody sees is closed", until(3500, &|| people(&r) == 2) && !covered(), t);
        unsafe { let _ = ShowWindow(HWND(h as _), SW_SHOWNOACTIVATE); } std::thread::sleep(Duration::from_millis(500));
        let all = eyes.window(h).unwrap(); press(all.find(&|n| n.kind == BUTTON && n.name == "settings").unwrap(), Do::Show);
        let t = Instant::now(); check("settings cover it", until(1500, &|| covered() && !r.seen().calls[0].fresh) && stays(&r, 6500, false), t);
        press(eyes.window(h).unwrap().find(&|n| n.kind == BUTTON && n.name == "Close").unwrap(), Do::Show);
        let t = Instant::now(); check("and it is as before", until(1500, &|| r.seen().calls[0].fresh) && stays(&r, 500, true), t);
        drop(r);
        unsafe { let _ = DestroyWindow(hub); }
        assert!(good.get());
        });
    }
    /// Whatever is done in the window, nobody sees it, and afterwards everything is as it was. No click ever meets anything but a menu.
    #[test]
    #[ignore = "starts Electron"]
    fn nobody_sees_it() {
        browser(|h| {
        static AT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
        AT.store(h, std::sync::atomic::Ordering::SeqCst);
        let w = HWND(h as _);
        let hub = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("Static"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.unwrap();
        let (menus, faces) = (win::APP + 1, win::APP + 2);
        let new = || Reader::of(Posts { to: hub.0 as isize, menu: menus, face: faces, ..Default::default() }, vec![], || vec![(AT.load(std::sync::atomic::Ordering::SeqCst), "Stand-in")], true, true);
        let eyes = Eyes::new().unwrap();
        let good = std::cell::Cell::new(true);
        let check = |what: &str, ok: bool, t: Instant| { println!("{what}: {} after {} ms", if ok { "good" } else { "BAD" }, t.elapsed().as_millis()); good.set(good.get() && ok); };
        let title = || win::title_of(w);
        let look = || eyes.window(h).unwrap_or_default();
        let style = || unsafe { (GetWindowLongW(w, GWL_EXSTYLE), GetPropW(w, windows::core::w!("AntiBloat.Glass")).is_invalid()) };
        let was = style();
        let small = || unsafe { IsIconic(w) }.as_bool();
        // What somebody in front of the screen would see of it, looked at the whole time
        let seen = std::cell::Cell::new(0);
        let page = std::cell::RefCell::new(String::new());
        let watch = || unsafe {
            if small() { return; }
            let mut a = 255u8;
            let layered = GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
            if layered { let _ = GetLayeredWindowAttributes(w, None, Some(&mut a), None); }
            let over = FindWindowW(windows::core::w!("AntiBloat.Veil"), None).is_ok_and(|v| IsWindowVisible(v).as_bool() && win::rect_of(v) == veil::frame(w));
            if a != 0 && !over && (title() != *page.borrow() || a != 255) { seen.set(seen.get() + 1); }
        };
        let got = std::cell::RefCell::new(vec![]);
        // Waits for something and looks on
        let until = |most: u64, f: &dyn Fn(Option<&Menu>) -> bool| { let t = Instant::now(); loop {
            watch();
            let (mut m, mut menu) = (MSG::default(), None);
            while unsafe { PeekMessageW(&mut m, Some(hub), 0, 0, PM_REMOVE) }.as_bool() { if m.message == menus { menu = *unsafe { Box::from_raw(m.wParam.0 as *mut Option<Menu>) }; }
                if m.message == faces { got.borrow_mut().push(unsafe { Box::from_raw(m.wParam.0 as *mut Face) }.0); } }
            if f(menu.as_ref()) { return true; }
            if t.elapsed().as_millis() as u64 > most { return false; }
            std::thread::sleep(Duration::from_millis(2)); } };
        let strays = || look().find(&|n| n.name.starts_with("stray ")).map(|n| n.name.clone());
        let hit = |name: &str| { press(look().find(&|n| n.kind == BUTTON && n.name == name).unwrap(), Do::Show); std::thread::sleep(Duration::from_millis(200)); };
        until(8000, &|_| look().find(&|n| n.is("panels")).is_some());
        println!("a free place: {:?} in {:?}", inner(w).and_then(|r| menu::free(&look(), r)), win::rect_of(w));
        for minimised in [false, true] {
            println!("minimised: {minimised}");
            hit("other");
            if minimised { unsafe { let _ = ShowWindow(w, SW_SHOWMINNOACTIVE); } std::thread::sleep(Duration::from_millis(500)); FACES.lock().unwrap().clear(); }
            page.replace(title()); got.borrow_mut().clear(); seen.set(0);
            let r = new();
            let t = Instant::now(); check("the page of the call", until(3000, &|_| r.seen().calls.first().is_some_and(|c| c.fresh && c.people.len() == 2)), t);
            let t = Instant::now(); check("both faces", until(4000, &|_| ["Me", "Robin"].iter().all(|n| got.borrow().iter().any(|g| g == n))), t);
            for (id, to, want) in [("mute", None, "user-context-mute Robin"), ("user-volume", Some(140.0), "volume Robin 1"), ("copy-id", None, "Closed by user-context-copy-id")] {
                let t = Instant::now(); r.ask(h, "Robin"); check("menu", until(3000, &|m| m.is_some()), t);
                let t = Instant::now(); r.line(&format!("user-context-{id}"), to); check(id, until(1500, &|_| title().starts_with(want)), t);
                until(700, &|_| false);
                r.shut(); check("closed", until(1500, &|_| look().find(&|n| n.kind == menu::MENU).is_none()), t);
            }
            r.tell(h, Do::Mute); r.tell(h, Do::Mute);
            until(1000, &|_| false);
            let t = Instant::now(); drop(r); until(200, &|_| false); rest();
            check("as it was", until(1500, &|_| small() == minimised && style() == was) && look().find(&|n| n.is("link") && n.name.starts_with("Lounge")).is_none(), t);
            check("nobody saw anything", seen.get() == 0, t); println!("    seen {} times", seen.replace(0));
            check("no click went astray", strays().as_deref() == Some("stray 0"), t); println!("    {:?}", strays());
        }
        unsafe { let _ = ShowWindow(w, SW_SHOWNOACTIVATE); }
        std::thread::sleep(Duration::from_millis(400));
        // Somebody presses on the picture: Discord is there, on the page it had
        hit("other"); page.replace(title());
        let r = new(); until(3000, &|_| r.seen().calls.first().is_some_and(|c| c.fresh)); until(400, &|_| false);
        let v = unsafe { FindWindowW(windows::core::w!("AntiBloat.Veil"), None) };
        let t = Instant::now(); if let Ok(v) = v { menu::tap(v, 100, 100); }
        check("a press on the picture", v.is_ok() && until(1500, &|_| unsafe { FindWindowW(windows::core::w!("AntiBloat.Veil"), None) }.is_err()) && look().find(&|n| n.is("link") && n.name.starts_with("Lounge")).is_none() && strays().as_deref() == Some("stray 0"), t);
        drop(r); rest();
        unsafe { let _ = DestroyWindow(hub); }
        assert!(good.get());
        });
    }
    /// Two Discords, each in a call. Nothing that happens in one touches the other.
    #[test]
    #[ignore = "starts Electron"]
    fn two_at_once() {
        browsers(2, |l| {
        static ALL: Mutex<Vec<(isize, &'static str)>> = Mutex::new(vec![]);
        let (a, b) = (l[0], l[1]);
        *ALL.lock().unwrap() = vec![(a, "Discord"), (b, "Discord Canary")];
        let r = Reader::of(Posts::default(), vec![], || ALL.lock().unwrap().clone(), true, false);
        let eyes = Eyes::new().unwrap();
        let good = std::cell::Cell::new(true);
        let check = |what: &str, ok: bool, t: Instant| { println!("{what}: {} after {} ms", if ok { "good" } else { "BAD" }, t.elapsed().as_millis()); good.set(good.get() && ok); };
        let until = |most: u64, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { if t.elapsed().as_millis() as u64 > most { return false; } std::thread::sleep(Duration::from_millis(5)); } true };
        // Client, people, fresh, muted
        let now = || r.seen().calls.iter().map(|c| (c.client.clone(), c.people.len(), c.fresh, c.mute)).collect::<Vec<_>>();
        let is = |l: &[(&str, usize, bool, bool)]| l.iter().map(|c| (c.0.to_string(), c.1, c.2, c.3)).collect::<Vec<_>>();
        let hit = |h: isize, name: &str| { press(eyes.window(h).unwrap().find(&|n| n.kind == BUTTON && n.name == name).unwrap(), Do::Show); };
        let two = is(&[("Discord", 2, true, false), ("Discord Canary", 2, true, false)]);
        let t = Instant::now(); check("both calls", until(8000, &|| now() == two), t);
        r.ask(a, "Robin"); std::thread::sleep(Duration::from_millis(700));
        let t = Instant::now(); hit(b, "join"); check("somebody comes there while a menu is open here", until(500, &|| now() == is(&[("Discord", 2, true, false), ("Discord Canary", 3, true, false)])), t);
        hit(b, "leave");
        let t = Instant::now(); let mut ok = until(500, &|| now() == two); while t.elapsed().as_millis() < 4500 { ok &= now() == two; std::thread::sleep(Duration::from_millis(10)); } check("both stay", ok, t);
        let t = Instant::now(); r.tell(b, Do::Mute); check("mute only there", until(1500, &|| eyes.window(b).is_some_and(|w| panel(&w).is_some_and(|p| p.call.mute))) && now() == is(&[("Discord", 2, true, false), ("Discord Canary", 2, true, true)]), t);
        r.shut(); std::thread::sleep(Duration::from_millis(500));
        check("not here", panel(&eyes.window(a).unwrap()).is_some_and(|p| !p.call.mute), t);
        let t = Instant::now(); hit(a, "other"); check("another page here", until(900, &|| now() == is(&[("Discord", 2, false, false), ("Discord Canary", 2, true, true)])), t);
        let t = Instant::now(); r.tell(a, Do::Leave); check("left here", until(1500, &|| now() == is(&[("Discord Canary", 2, true, true)])), t);
        std::thread::sleep(Duration::from_millis(3500)); check("and it stays so", now() == is(&[("Discord Canary", 2, true, true)]) && r.seen().clients.len() == 2, t);
        ALL.lock().unwrap().pop();
        let t = Instant::now(); check("the other one was closed", until(1800, &|| now().is_empty() && r.seen().clients == ["Discord"]), t);
        assert!(good.get());
        });
    }
    /// The real ones on this PC. Says how much there is, never who or where.
    #[test]
    #[ignore = "reads the Discord that runs here"]
    fn the_real_one() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let eyes = Eyes::new().unwrap();
        for (h, c) in windows() {
            let b = Instant::now();
            let Some(w) = eyes.window(h) else { println!("{c}: cannot be read"); continue };
            let (mut count, took) = (0, b.elapsed());
            w.each(&mut |_| count += 1);
            let mut k = Known::default(); k.read(Some(&w), h, Posts::default()); println!("{c}: covered {:?}, call {}", k.cover, k.call.is_some());
            let Some(p) = panel(&w) else { println!("{c}: {count} parts in {took:?}, no call, visible {}, minimised {}", win::visible(HWND(h as _)), unsafe { IsIconic(HWND(h as _)) }.as_bool()); continue };
            println!("{c}: {count} parts in {took:?}; name {} place {} ping {} mute {} deaf {} me {} leave {}", !p.call.name.is_empty(), !p.call.place.is_empty(), p.call.ping, p.call.mute, p.call.deaf, !p.me.is_empty(), p.leave.is_some_and(|l| l.name == "Disconnect"));
            let Some(Room { people: l, time, all: part }) = room(&w, &p.call.name, &p.call.place) else { println!("  its channel is not shown"); continue };
            let mut parts = 0; part.each(&mut |_| parts += 1); let all = w.find(&|n| n.is("panels")).unwrap(); let mut corner = 0; all.each(&mut |_| corner += 1); let b = Instant::now(); for _ in 0..20 { eyes.again(part); eyes.again(all); } println!("  people {parts} parts and corner {corner} parts in {:?}", b.elapsed() / 20);
            let who: Vec<Person> = l.iter().filter_map(|x| person(x, &p.me)).collect();
            println!("  {} people, me among them {}, muted {}, deaf {}, live {}, lasted {time:?}, shown {}", who.len(), who.iter().any(|x| x.me), who.iter().filter(|x| x.mute).count(), who.iter().filter(|x| x.deaf).count(), who.iter().filter(|x| x.live).count(), l.iter().filter(|x| !x.hidden).count());
            let (began, mut spoke, mut rounds, mut spent) = (Instant::now(), 0, 0, Duration::ZERO);
            let mut classes = std::collections::BTreeSet::new();
            while began.elapsed().as_secs() < 8 { let b = Instant::now(); for x in &l { if let Some(x) = eyes.again(x) { if person(&x, &p.me).is_some_and(|p| p.speaks) { spoke += 1; } x.each(&mut |k| for c in k.class.split(' ') { classes.insert(c.split('_').next().unwrap_or("").to_string()); }); } } spent += b.elapsed(); rounds += 1; std::thread::sleep(Duration::from_millis(150)); }
            println!("  {rounds} rounds of {:?}, somebody spoke in {spoke}; classes {classes:?}", spent / rounds);
            let mut had = vec![];
            let call = Call { people: who, ..p.call };
            let b = Instant::now();
            cut(h, &call, &l.iter().map(|x| bare(x)).collect::<Vec<_>>(), &mut had, Posts::default());
            println!("  {} faces cut out in {:?}", had.len(), b.elapsed());
        }
        // The same as the panel does it
        let (r, b) = (Reader::new(Posts::default(), vec![], false), Instant::now());
        while !r.seen().ready { assert!(b.elapsed().as_secs() < 5, "never ready"); std::thread::sleep(Duration::from_millis(5)); }
        println!("ready after {:?}", b.elapsed());
        let (mut changes, mut last) = (0, String::new());
        while b.elapsed().as_secs() < 12 { let now = format!("{:?}", r.seen().calls.iter().map(|c| (&c.people, c.fresh)).collect::<Vec<_>>()); if now != last { changes += 1; last = now; } std::thread::sleep(Duration::from_millis(50)); }
        let s = r.seen();
        println!("clients {:?}, calls {}, fresh {}, people {:?}, {changes} changes in 12 s", s.clients, s.calls.len(), s.calls.iter().filter(|c| c.fresh).count(), s.calls.iter().map(|c| c.people.len()).collect::<Vec<_>>());
        let b = Instant::now();
        drop(r);
        println!("let go in {:?}", b.elapsed());
    }
}
