//! Direct answers in Start: sums, switches, commands, windows, emoji, snippets, clipboard, web search. Nothing typed leaves the PC unless a web result is opened.
use super::{clips, launcher::{Row, What}, media, menu, search::score, sh, sums, vpn};
use crate::{config::{self, Kind, OPTIONS, cfg}, sys::{self, audio, media::Do, mullvad}, ui::{sign, win}};
use windows::Win32::Foundation::HWND;

#[derive(Clone, PartialEq, Debug)]
pub enum Deed {
    Copy(String), /** Into the previous window */ Paste(String), Clip(u64), Set(&'static str, String), Page(&'static str), Power(&'static str), Media(&'static str), Mute, Window(isize), Url(String),
    Vpn(String), VpnOff, VpnOn, Bin, Desktop, Wall, Awake, Overview, Remember, PutBack, Goodbye, Capture(&'static str), Timer(u64, String), EndTimer, Snippets, Note(String), NoteSheet, Notes, Icons, Scene(String), SceneEnd, Forget,
}
/// Result with its score
type Line = (u32, Row);
fn line(points: u32, sign: &'static str, name: impl Into<String>, more: impl Into<String>, d: Deed) -> Line { (points, Row { what: What::Do(sign, d), name: name.into(), more: more.into() }) }

const COMMANDS: &[(&str, &str, &str, Deed)] = &[
    ("Lock", "lock pc screen", sign::LOCK, Deed::Power("lock")), ("Sleep", "standby suspend", sign::MOON, Deed::Power("sleep")), ("Restart the PC", "reboot", sign::RESTART, Deed::Power("restart")), ("Shut down", "power off", sign::POWER, Deed::Power("off")), ("Sign out", "log off leave", sign::LEAVE, Deed::Power("leave")),
    ("Play or pause", "music song", sign::PLAY, Deed::Media("toggle")), ("Next song", "skip music", sign::NEXT, Deed::Media("next")), ("Previous song", "back music", sign::BACK, Deed::Media("back")), ("Mute or unmute the PC", "sound volume silent", sign::MUTE, Deed::Mute),
    ("Empty the Recycle Bin", "trash delete", sign::BIN, Deed::Bin), ("Show the desktop", "minimise all windows", sign::SCREEN, Deed::Desktop), ("Another wallpaper", "background next picture", "\u{E91B}", Deed::Wall), ("Record the screen", "film video capture", "\u{E714}", Deed::Capture("film")), ("Measure on the screen", "ruler pixels distance", "\u{E759}", Deed::Capture("ruler")), ("Quick note", "write jot memo", "\u{E70B}", Deed::NoteSheet), ("All quick notes", "memo jot open", "\u{E70B}", Deed::Notes), ("Icons of the desktop, on or off", "hide show", sign::SCREEN, Deed::Icons), ("Keep the PC awake", "caffeine no sleep on off", "\u{E7E8}", Deed::Awake), ("Overview of all windows", "expose windows switch", "\u{E7C4}", Deed::Overview), ("Remember my windows", "arrangement layout save", "\u{E737}", Deed::Remember), ("Put my windows back", "arrangement layout restore", "\u{E737}", Deed::PutBack), ("Power page", "goodbye", sign::POWER, Deed::Goodbye), ("Screenshot", "picture of the screen capture snip snipping tool", sign::SNIP, Deed::Capture("area")), ("Text from the screen", "ocr read copy words", "\u{E8C1}", Deed::Capture("words")), ("Pick a colour from the screen", "color picker eyedropper hex", "\u{EF3C}", Deed::Capture("color")), ("Edit snippets", "texts templates", "\u{E70F}", Deed::Snippets),
    ("Forget what I searched, opened and ran", "history clear delete privacy recent", sign::BIN, Deed::Forget),
];
/// Web shortcuts and their URLs
const SITES: &[(&str, &str, &str)] = &[
    ("yt", "YouTube", "https://www.youtube.com/results?search_query="), ("gh", "GitHub", "https://github.com/search?q="), ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="), ("r", "Reddit", "https://www.reddit.com/search/?q="), ("maps", "Google Maps", "https://www.google.com/maps/search/"),
    ("rust", "Rust docs", "https://doc.rust-lang.org/std/?search="), ("npm", "npm", "https://www.npmjs.com/search?q="), ("so", "Stack Overflow", "https://stackoverflow.com/search?q="), ("g", "Google", "https://www.google.com/search?q="), ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q="),
];
fn escaped(q: &str) -> String { q.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn engine() -> (&'static str, &'static str) { let c = cfg(); let id = match c.get("web_search") { "ddg" => "ddg", "bing" => return ("Bing", "https://www.bing.com/search?q="), "brave" => return ("Brave Search", "https://search.brave.com/search?q="), _ => "g" }; SITES.iter().find(|s| s.0 == id).map(|s| (s.1, s.2)).unwrap() }

pub fn today() -> (i64, i64, i64) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; (t.wYear as i64, t.wMonth as i64, t.wDay as i64) }

pub fn lines(raw: &str, q: &str) -> Vec<Line> {
    let c = cfg();
    let mut l: Vec<Line> = vec![];
    if q.is_empty() { return l; }
    // Something long was pasted. It can be a note or a question for the web, and comparing it with every name would only hold up the typing.
    let long = q.len() > sums::MOST;
    if !long && c.on("find_sums") && let Some((shown, copied)) = sums::answer(raw, today()) { l.push(line(3000, "\u{E8EF}", shown, "Enter copies it", Deed::Copy(copied))); }
    if c.on("find_commands") && let Some(s) = raw.trim().get(..5).filter(|p| p.eq_ignore_ascii_case("note ")).map(|_| raw.trim()[5..].trim()) && !s.is_empty() { l.push(line(2800, "\u{E70B}", s.chars().take(sums::MOST).collect::<String>(), "Enter keeps it as a note", Deed::Note(s.into()))); }
    if !long && c.on("find_commands") {
        if let Some((n, name)) = sums::timer(q) { l.push(line(2900, "\u{E916}", format!("Timer, {}", super::timers::long(n)), if name.is_empty() { "Enter starts it".to_string() } else { format!("For {name}") }, Deed::Timer(n, name))); }
        if super::timers::running() && score("Stop the timer", q) > 0 { l.push(line(900, "\u{E916}", "Stop the timer", "Command", Deed::EndTimer)); }
        for (name, words, s, d) in COMMANDS {
            let n = score(name, q).max(if q.len() > 2 && words.split(' ').any(|w| w.starts_with(q)) { 300 } else { 0 });
            if n > 0 && !(matches!(d, Deed::Wall) && matches!(c.get("wall"), "own" | "template") && !c.on("wall_auto")) { l.push(line(n.saturating_sub(70), s, *name, "Command", d.clone())); }
        }
        for (n, name, more, d) in super::scenes::deeds(q) { l.push(line(n, "\u{E81E}", name, more, d)); }
        for o in OPTIONS {
            let about = PAGE.iter().find(|p| p.0 == o.page).map_or("Settings", |p| p.1);
            let title = score(o.title, q);
            match o.kind {
                Kind::Toggle if title > 0 => { let on = c.on(o.key); l.push(line(title.saturating_sub(90), if on { sign::CHECK } else { sign::GEAR }, format!("{}: {}", o.title, if on { "on" } else { "off" }), format!("{about}. Enter switches it"), if o.key == "autostart" { Deed::Page(o.page) } else { Deed::Set(o.key, if on { "off" } else { "on" }.into()) })); }
                Kind::Choice(picks) => for (id, name) in picks.iter().filter(|p| !p.0.is_empty() || o.key != "font") {
                    // "nord" finds "Colours: Nord", "theme light" finds "Theme: Light"
                    let n = if title >= 400 || q.len() > 3 { score(&format!("{} {name}", o.title), q) } else { 0 }.max(if q.len() > 2 && !matches!(*id, "on" | "off") { score(name, q).saturating_sub(120) } else { 0 });
                    if n > 0 { let now = c.get(o.key) == *id; l.push(line(n.saturating_sub(100), if now { sign::CHECK } else { sign::PAINT }, format!("{}: {name}", o.title), if now { "In use".into() } else { about.to_string() }, Deed::Set(o.key, id.to_string()))); }
                },
                _ => if title > 0 { l.push(line(title.saturating_sub(90), sign::GEAR, o.title, about, Deed::Page(o.page))); },
            }
        }
        if let Some(to) = q.strip_prefix("vpn").or(q.strip_prefix("mullvad")).map(str::trim) && c.on("mullvad") && let Some(now) = mullvad::now() {
            let on = matches!(now.stand, mullvad::Stand::On | mullvad::Stand::Busy);
            if to.is_empty() || "off".starts_with(to) && on { l.push(line(1500, sign::UNLOCK, if on { "Disconnect the VPN" } else { "Connect the VPN" }, now.place(), if on { Deed::VpnOff } else { Deed::VpnOn })); } else if to == "on" { l.push(line(1500, sign::LOCK, "Connect the VPN", now.place(), Deed::VpnOn)); }
            if !matches!(to, "" | "on" | "off") { for (code, name) in vpn::fitting(to, 5) { l.push(line(1400, sign::PLACE, name, "Mullvad goes there", Deed::Vpn(code))); } }
        }
    }
    if !long && c.on("find_windows") && q.len() > 1 {
        let me = win::hub();
        for w in sh(|s| s.windows.clone()) { let n = score(&w.title, q); if n > 0 && w.h != me.0 as isize { l.push(line(n.saturating_sub(35), sign::SCREEN, w.title.clone(), "Open window", Deed::Window(w.h))); } }
    }
    // No address may be longer than this
    if c.on("find_web") && raw.len() < 2000 {
        if let Some((k, rest)) = raw.trim().split_once(' ') && let Some(s) = SITES.iter().find(|s| s.0.eq_ignore_ascii_case(k)) && !rest.trim().is_empty() { l.push(line(850, "\u{E774}", rest.trim(), format!("Search on {}", s.1), Deed::Url(format!("{}{}", s.2, escaped(rest.trim()))))); }
        let (name, url) = engine();
        l.push(line(1, "\u{E774}", raw.trim(), format!("Search with {name}"), Deed::Url(format!("{url}{}", escaped(raw.trim())))));
    }
    l
}
const PAGE: &[(&str, &str)] = &[("look", "Look"), ("wall", "Wallpaper"), ("desk", "On the wallpaper"), ("windows", "Windows"), ("bar", "Bar"), ("dock", "Dock"), ("launcher", "Start"), ("files", "Files"), ("keys", "Keys"), ("link", "Music"), ("system", "Hyper-Suite")];

/// Lists that replace the files column: emoji, snippets, clipboard
pub fn aside(raw: &str, clips_only: bool) -> Option<(&'static str, Vec<Row>)> {
    if raw.len() > sums::MOST { return clips_only.then(|| ("Clipboard", vec![])); }
    let q = raw.trim().to_lowercase();
    if clips_only || q == "clip" || q.starts_with("clip ") || q.starts_with("clipboard") {
        if !cfg().on("clips") { return clips_only.then(|| ("Clipboard", vec![Row { what: What::Do(sign::GEAR, Deed::Set("clips", "on".into())), name: "Remember what is copied".into(), more: "On this PC only. Enter switches it on".into() }])); }
        let q = if clips_only { q.as_str() } else { q.trim_start_matches("clipboard").trim_start_matches("clip").trim() };
        return Some(("Clipboard", clips::found(q).into_iter().map(|c| Row { name: c.title(), more: c.about(), what: What::Do(c.sign(), Deed::Clip(c.id)) }).collect()));
    }
    if let Some(q) = q.strip_prefix(':') {
        let mut l: Vec<(u32, &str, &str)> = emoji().iter().filter_map(|(s, name, more)| { let n = if q.is_empty() { 1 } else { score(name, q).max(if more.split(' ').any(|w| w == q) { 940 } else if q.len() > 1 && more.split(' ').any(|w| w.starts_with(q)) { 600 } else { 0 }) }; (n > 100 || q.is_empty()).then_some((n, *s, *name)) }).collect();
        let last = cfg().emoji.clone();
        l.sort_by_key(|x| (std::cmp::Reverse(if q.is_empty() { last.iter().rev().position(|e| e == x.1).map_or(0, |n| n + 2) as u32 } else { x.0 }), 0));
        return Some(("Emoji and signs", l.into_iter().take(80).map(|(_, s, name)| { let mut n = name.to_string(); if let Some(c) = n.get_mut(..1) { c.make_ascii_uppercase(); } Row { what: What::Do("", Deed::Paste(s.into())), name: format!("{s}   {n}"), more: "Enter puts it where you write".into() } }).collect()));
    }
    if cfg().on("snippets") && (q == "snip" || q.starts_with("snip ") || q.starts_with("snippet")) {
        let q = q.trim_start_matches("snippets").trim_start_matches("snippet").trim_start_matches("snip").trim().to_string();
        let mut l: Vec<Row> = snippets().into_iter().filter(|s| q.is_empty() || score(&s.0, &q) > 0 || s.1.to_lowercase().contains(&q)).map(|(name, text)| Row { name, more: text.lines().next().unwrap_or("").chars().take(60).collect(), what: What::Do("\u{E8A5}", Deed::Paste(text)) }).collect();
        l.push(Row { what: What::Do("\u{E70F}", Deed::Snippets), name: "Edit snippets".into(), more: "One file, opened in Notepad".into() });
        return Some(("Snippets", l));
    }
    None
}
/// Emoji, name, keywords
fn emoji() -> &'static [(&'static str, &'static str, &'static str)] {
    static ALL: std::sync::LazyLock<Vec<(&str, &str, &str)>> = std::sync::LazyLock::new(|| include_str!("emoji.txt").lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?, p.next()?, p.next().unwrap_or(""))) }).collect());
    &ALL
}

fn snippet_file() -> std::path::PathBuf { config::home().join("snippets.txt") }
const FIRST: &str = "Snippets for Start. Type \"snip\" and a part of the name there.\nA name stands in brackets, and everything below it is the text. {date}, {time} and {clipboard} are filled in.\n\n[Kind regards]\nKind regards,\n\n[Today]\n{date}\n\n[Shrug]\n\u{AF}\\_(\u{30C4})_/\u{AF}\n";
fn read_snippets(t: &str) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = vec![];
    for line in t.lines() {
        if let Some(n) = line.trim_end().strip_prefix('[').and_then(|s| s.strip_suffix(']')).filter(|n| !n.trim().is_empty()) { l.push((n.trim().into(), String::new())); } else if let Some(s) = l.last_mut() { s.1.push_str(line); s.1.push('\n'); }
    }
    for s in &mut l { s.1.truncate(s.1.trim_end().len()); }
    l.retain(|s| !s.1.is_empty());
    l
}
fn snippets() -> Vec<(String, String)> { if crate::DRY { return read_snippets(FIRST); } std::fs::read_to_string(snippet_file()).map(|t| read_snippets(&t)).unwrap_or_else(|_| read_snippets(FIRST)) }
fn filled(t: &str, me: HWND) -> String {
    use windows::core::w;
    let mut t = t.replace("{date}", &super::bar::date_text(w!("d MMMM yyyy"))).replace("{time}", &super::bar::time_text(false));
    if t.contains("{clipboard}") { t = t.replace("{clipboard}", &crate::ui::field::pasted(me).unwrap_or_default()); }
    t
}

/// `true`: Start stays open and refreshes
pub fn run(d: Deed, me: HWND) -> bool {
    let hub = sh(|s| s.hub);
    match d {
        Deed::Copy(s) => { crate::ui::field::copy(me, &s); }
        Deed::Paste(s) => { if s.chars().count() < 9 && emoji().iter().any(|e| e.0 == s) { config::change(|c| { c.emoji.retain(|e| *e != s); c.emoji.insert(0, s.clone()); c.emoji.truncate(24); }); } let t = filled(&s, me); crate::ui::field::copy(me, &t); win::post(hub, super::PASTE, 0, 0); }
        Deed::Clip(id) => if clips::back(id, me) { win::post(hub, super::PASTE, 0, 0); },
        Deed::Set(k, v) => { config::change(|c| c.pick(k, &v)); win::post(hub, super::RELOAD, 0, 0); return true; }
        Deed::Page(p) => sys::ourselves(&format!("--settings {p}")),
        Deed::Power(p) => super::power(p),
        Deed::Media(m) => media(match m { "next" => Do::Next, "back" => Do::Back, _ => Do::Toggle }),
        Deed::Mute => audio::mute(!audio::level().is_some_and(|l| l.1)),
        Deed::Window(h) => sys::windows::bring(HWND(h as _)),
        Deed::Url(u) => sys::start(&u, ""),
        Deed::Vpn(code) => vpn::travel(&code), Deed::VpnOn => vpn::switch(true), Deed::VpnOff => vpn::switch(false),
        Deed::Note(s) => super::jot::keep(&s), Deed::NoteSheet => win::post(hub, super::NOTE, 0, 0), Deed::Notes => super::jot::all(),
        Deed::Icons => { let to = if cfg().on("desk_icons") { "off" } else { "on" }; config::change(|c| c.set("desk_icons", to)); win::post(hub, super::RELOAD, 0, 0); }
        Deed::Scene(n) => super::scenes::begin(&n), Deed::SceneEnd => super::scenes::end(),
        Deed::Forget => {
            config::change(|c| { c.picks.clear(); c.recent.clear(); c.runs.clear(); c.emoji.clear(); });
            clips::forget(None);
            super::live::say(super::live::News { rank: 5, sign: sign::BIN, text: "Forgotten. What is pinned stays".into(), ms: 3000, part: None, ink: super::live::Ink::Good, act: None });
        }
        Deed::Bin => empty_bin(),
        Deed::Desktop => show_desktop(),
        Deed::Wall if cfg().on("wall_auto") => win::post(hub, super::WALLS, 1, 0),
        Deed::Wall if crate::sys::walls::on() => win::post(hub, super::WALLS, 1, 0),
        Deed::Wall => { config::change(|c| c.wall_seed = c.wall_seed % 9999 + 1); win::post(hub, super::RELOAD, 0, 0); }
        Deed::Awake => super::timers::awake(None),
        Deed::Overview => win::post(hub, super::OVERVIEW, super::overview::TOGGLE, 0),
        Deed::Goodbye => super::goodbye::open(),
        Deed::Capture(w) => win::post(hub, super::CAPTURE, match w { "words" => 1, "color" => 2, "ruler" => 3, "film" => 4, _ => 0 }, 0),
        Deed::Remember | Deed::PutBack => {
            let (l, s) = (sh(|s| s.windows.clone()), super::arrange::screens(&win::screens()));
            let text = if d == Deed::Remember { format!("{} windows remembered", super::arrange::remember(&l, &s)) } else { let n = super::arrange::noted(&s); if n.is_empty() { "Nothing remembered for these screens".into() } else { format!("{} windows are back in their places", super::arrange::back(&l, &n)) } };
            super::live::say(super::live::News { rank: 5, sign: "\u{E737}", text, ms: 2500, part: None, ink: super::live::Ink::Plain, act: None });
        }
        Deed::Timer(n, name) => super::timers::begin(n, name),
        Deed::EndTimer => super::timers::end(),
        Deed::Snippets => if !crate::DRY { let f = snippet_file(); if !f.exists() { let _ = std::fs::create_dir_all(config::home()); let _ = std::fs::write(&f, FIRST); } sys::ourselves(&format!("--edit \"{}\"", f.display())); },
    }
    false
}
/// Something can be lost, so there is a question first: title, what is lost, and the answer
pub fn grave(d: &Deed) -> Option<(&'static str, &'static str, &'static str)> {
    const OPEN: &str = "All programs are closed, and what is not saved in them is lost.";
    match d {
        Deed::Power("restart") => Some(("Restart the PC?", OPEN, "Restart")), Deed::Power("off") => Some(("Shut down the PC?", OPEN, "Shut down")), Deed::Power("leave") => Some(("Sign out?", OPEN, "Sign out")),
        Deed::Forget => Some(("Forget what you searched, opened and ran?", "The lists in Start and in the run box are deleted, and so is the clipboard history. What is pinned stays.", "Forget")),
        _ => None,
    }
}
/// On a thread, because the question waits for its answer and a full bin takes a while
pub fn empty_bin() {
    if crate::DRY { return; }
    std::thread::spawn(|| unsafe {
        use windows::Win32::{System::Com::*, UI::Shell::*};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        let n = if SHQueryRecycleBinW(None, &mut i).is_ok() { i.i64NumItems } else { 0 };
        if n == 0 { super::live_says("The Recycle Bin is empty".into()); }
        else if crate::ui::ask::sure(HWND::default(), "Empty the Recycle Bin?", &if n == 1 { "One item is deleted permanently.".to_string() } else { format!("{n} items are deleted permanently.") }, "Delete permanently") {
            if SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI).is_err() { super::live_says("Not everything could be deleted. A program still uses it".into()); }
            super::look_at_bin();
        }
        crate::ui::draw::leave();
        CoUninitialize();
    });
}
pub fn show_desktop() { unsafe { use windows::Win32::{System::Com::*, UI::Shell::*}; if !crate::DRY && let Ok(s) = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL) { let _ = s.ToggleDesktop(); } } }
pub fn options(d: &Deed) -> Vec<menu::Item> {
    match d.clone() {
        Deed::Clip(id) => { let on = clips::pinned(id); vec![menu::item(if on { sign::UNPIN } else { sign::PIN }, if on { "Unpin" } else { "Pin" }, move || clips::pin(id, !on)), menu::item(sign::BIN, "Forget this", move || clips::forget(Some(id))), menu::item(sign::BIN, "Forget everything that is not pinned", || clips::forget(None))] }
        Deed::Window(h) => vec![menu::item("\u{E7B3}", "Live thumbnail on top", move || super::eye::begin(HWND(h as _)))],
        Deed::Url(u) => vec![menu::item("\u{E8C8}", "Copy the address", move || { crate::ui::field::copy(HWND::default(), &u); })],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best(q: &str) -> Option<Deed> { let mut l = lines(q, &q.to_lowercase()); l.sort_by_key(|l| std::cmp::Reverse(l.0)); l.into_iter().next().map(|l| match l.1.what { What::Do(_, d) => d, _ => unreachable!() }) }
    #[test]
    fn finds_what_is_meant() {
        crate::monkey::furnish(true, "dark");
        for (q, d) in [("15% of 80", Deed::Copy("12".into())), ("lock", Deed::Power("lock")), ("reboot", Deed::Power("restart")), ("next song", Deed::Media("next")), ("nord", Deed::Set("colors", "nord".into())), ("tokyo", Deed::Set("colors", "tokyo".into())), ("windows 11", Deed::Set("design", "win11".into())), ("winlix", Deed::Set("design", "linux".into())), ("theme light", Deed::Set("theme", "light".into())), ("round corners of the screen", Deed::Page("look")), ("10 min", Deed::Timer(600, String::new())), ("trash", Deed::Bin), ("yt cats and dogs", Deed::Url("https://www.youtube.com/results?search_query=cats%20and%20dogs".into()))] { assert_eq!(best(q), Some(d), "{q}"); }
        assert_eq!(best("date next to the clock"), Some(Deed::Set("clock_date", "off".into())), "it is on, so Enter switches it off");
        assert_eq!(best("some long text nobody has"), Some(Deed::Url("https://www.google.com/search?q=some%20long%20text%20nobody%20has".into())));
        assert!(lines("", "").is_empty());
        for q in crate::monkey::ODD { for k in ["", ":", "clip ", "snip ", "vpn ", "yt "] { let q = format!("{k}{q}"); lines(&q, &q.to_lowercase()); aside(&q, false); aside(&q, true); } }
    }
    /// A whole book from the clipboard
    #[test]
    fn a_long_text_does_not_hold_up_the_typing() {
        crate::monkey::furnish(true, "dark");
        let book = "word \u{130} 12 ".repeat(60_000);
        let t = std::time::Instant::now();
        let l = lines(&book, &book.to_lowercase());
        assert!(aside(&book, false).is_none() && l.iter().all(|x| matches!(x.1.what, What::Do(_, Deed::Url(_)))), "{}", l.len());
        assert_eq!(best(&format!("note {book}")), Some(Deed::Note(book.trim().into())), "a note may be long");
        assert!(t.elapsed().as_millis() < 1500, "{:?}", t.elapsed());
    }
    #[test]
    fn forgets_what_it_has_learned() {
        config::change(|c| { c.picks.insert("no".into(), "x".into()); c.recent = vec!["x".into()]; c.runs = vec!["cmd".into()]; c.emoji = vec!["x".into()]; });
        assert!(best("forget what i searched") == Some(Deed::Forget) && grave(&Deed::Forget).is_some());
        run(Deed::Forget, HWND::default());
        assert!({ let c = cfg(); c.picks.is_empty() && c.recent.is_empty() && c.runs.is_empty() && c.emoji.is_empty() });
        super::super::live::clear();
    }
    #[test]
    fn emoji_and_snippets() {
        let first = |q: &str| aside(q, false).and_then(|l| l.1.first().map(|r| r.name.clone())).unwrap_or_default();
        for (q, s) in [(":heart", "\u{2764}\u{FE0F}"), (":laugh", "\u{1F602}"), (":rocket", "\u{1F680}"), (":euro", "\u{20AC}"), (":arrow right", "\u{2192}"), (":pizza", "\u{1F355}")] { assert!(first(q).starts_with(s), "{q}: {}", first(q)); }
        assert!(emoji().len() > 700 && emoji().iter().all(|e| !e.0.is_empty() && e.1.len() > 1));
        let l = read_snippets("words before\n[A]\none\ntwo\n\n[B]\n\n[ C ]\n  x\n[not closed\n");
        assert_eq!(l, [("A".to_string(), "one\ntwo".to_string()), ("C".into(), "  x\n[not closed".into())]);
        assert_eq!(first("snip shrug"), "Shrug");
        assert!(filled("{date} {time}", HWND::default()).len() > 8);
    }
}

#[cfg(test)]
mod speed {
    use super::*;
    /// Timings, only meaningful with `--release`
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_letter_takes() {
        crate::monkey::furnish(true, "dark");
        let time = |n: &str, f: &mut dyn FnMut()| { f(); let t = std::time::Instant::now(); for _ in 0..20 { f(); } println!("{n:24} {:.2} ms", t.elapsed().as_secs_f64() * 50.0); };
        for q in ["n", "no", "nord", "15% of 80", "desktop dots", "some words that fit nothing"] { time(q, &mut || { lines(q, q); }); }
        time(":heart", &mut || { aside(":heart", false); });
        time("sums", &mut || { sums::answer("5 ft in cm", today()); });
        time("found apps", &mut || { super::super::launcher::best_names(&sh(|s| s.apps.clone()), "note"); });
    }
}
