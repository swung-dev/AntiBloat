//! The pages about what goes on right now: the mixer, the call, and the words and the queue of a song.
use super::*;
use crate::{shell::{item, tile}, sys::{audio::{Channel, Device, Main}, bridge::{self, Track}, discord::{self, Call, Person}, spicetify}};
use windows::Win32::System::Com::*;

/// What the mixer shows. Collected on a thread of its own, because Windows takes a while for it.
pub struct Mixer { pub out: Option<Main>, pub mic: Option<Main>, pub out_name: (String, String), pub mic_name: (String, String), pub list: Vec<Channel> }
pub fn collect(h: HWND, message: u32) {
    let h = h.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let name = |input| audio::devices(input).into_iter().find(|d| d.main).map(|d| audio::short(&d.name)).unwrap_or_default();
        let m = Mixer { out: Main::new(false), mic: Main::new(true), out_name: name(false), mic_name: name(true), list: audio::channels() };
        win::post(HWND(h as _), message, Box::into_raw(Box::new(m)) as usize, 0);
    });
}
impl Mixer {
    /// 0 is the loudspeaker, 1 the microphone, then the programs.
    pub fn level(&self, n: usize) -> (f32, bool) { match n { 0 => self.out.as_ref().map_or((0.0, true), |m| m.level()), 1 => self.mic.as_ref().map_or((0.0, true), |m| m.level()), n => self.list.get(n - 2).map_or((0.0, true), |c| c.level()) } }
    pub fn peak(&self, n: usize) -> f32 { match n { 0 => self.out.as_ref().map_or(0.0, |m| m.peak()), 1 => self.mic.as_ref().map_or(0.0, |m| m.peak()), n => self.list.get(n - 2).map_or(0.0, |c| c.peak()) } }
    pub fn set(&self, n: usize, to: f32) { match n { 0 => if let Some(m) = &self.out { m.set(to) }, 1 => if let Some(m) = &self.mic { m.set(to) }, n => if let Some(c) = self.list.get(n - 2) && !c.voices.is_empty() { audio::player_set(&c.voices, to) } } }
    pub fn hush(&self, n: usize, on: bool) { match n { 0 => if let Some(m) = &self.out { m.mute(on) }, 1 => if let Some(m) = &self.mic { m.mute(on) }, n => if let Some(c) = self.list.get(n - 2) && !c.voices.is_empty() { audio::player_mute(&c.voices, on) } } }
}
/// The devices to choose from. The one in use has a tick.
pub fn choose(input: bool, me: HWND) {
    let me = me.0 as isize;
    let l: Vec<menu::Item> = audio::devices(input).into_iter().map(|d: Device| item(if d.main { "\u{E73E}" } else { "" }, d.name, move || { audio::choose(&d.id); win::post(HWND(me as _), super::MIXED, 0, 0); })).chain([menu::line(), item("\u{E713}", "Sound settings", || sys::start("ms-settings:sound", ""))]).collect();
    menu::show(l, win::pointer(), false);
}

pub const ROW: f32 = 45.0;
/// Somebody in one of several calls, and what is above and below the people there.
const SMALL: f32 = 36.0;
const LIST: (f32, f32) = (74.0, 54.0);
/// More Discords than that have no room next to each other.
pub const COLUMNS: usize = 4;
fn calls() -> Vec<Call> { sh(|s| s.calls.calls.iter().take(COLUMNS).cloned().collect()) }
fn column(n: usize, of: usize) -> Rect { let w = (700.0 - 10.0 * (of as f32 - 1.0)) / of as f32; rect(20.0 + n as f32 * (w + 10.0), 56.0, w, 274.0) }
impl Pages {
    /// A line with the volume, in which the sound itself moves.
    fn meter(&self, k: &Kit, r: Rect, n: usize, color: Color) {
        let Some(m) = &self.mixer else { return };
        let (v, mute) = m.level(n);
        let v = match self.drag { Some((Hit::Level(x), v)) if x == n => v, _ => v };
        let on = self.hover == Some(Hit::Level(n)) || self.drag.is_some_and(|d| d.0 == Hit::Level(n));
        let (y, h, t) = (r.y + r.h / 2.0, if on { 3.5 } else { 2.5 }, k.t);
        k.c.round(rect(r.x, y - h, r.w, 2.0 * h), h, t.raised);
        let w = r.w * v.clamp(0.0, 1.0);
        if !mute && w > 1.0 {
            k.c.round(rect(r.x, y - h, w, 2.0 * h), h, color.a(0.38));
            let loud = w * self.loud.get(n).copied().unwrap_or(0.0).sqrt();
            if loud > 2.0 { k.c.round(rect(r.x, y - h, loud, 2.0 * h), h, color); }
        }
        if on || mute { k.c.round(rect(r.x + w - 6.0, y - 6.0, 12.0, 12.0), 6.0, if mute { t.ash } else { t.strong }); }
        k.hots.borrow_mut().push((r, Hit::Level(n)));
    }
    fn main_card(&self, k: &Kit, r: Rect, n: usize, title: &str, sign: &str, name: &(String, String)) {
        let Some(m) = &self.mixer else { return };
        let (t, (v, mute)) = (k.t, m.level(n));
        k.card(r);
        let v = match self.drag { Some((Hit::Level(x), v)) if x == n => v, _ => v };
        k.say(title, rect(r.x + 18.0, r.y + 13.0, 120.0, 20.0), semi(13.0), t.text, Align::Left);
        k.say(&if mute { "Off".into() } else { bar::percent(v) }, rect(r.right() - 88.0, r.y + 13.0, 70.0, 20.0), semi(13.0), if mute { t.ash } else { t.strong }, Align::Right);
        // The device, and a way to another one
        let b = rect(r.x + 10.0, r.y + 38.0, r.w - 20.0, 40.0);
        k.press(b, Hit::Device(n == 1), k.round(11.0), Some(t.fold));
        k.c.glyph(sign, rect(b.x + 5.0, b.y, 32.0, b.h), 14.0, t.strong);
        k.say(if name.0.is_empty() { "None" } else { &name.0 }, rect(b.x + 40.0, b.y + 4.0, b.w - 66.0, 17.0), text(12.5), t.strong, Align::Left);
        k.say(&name.1, rect(b.x + 40.0, b.y + 20.0, b.w - 66.0, 15.0), text(11.0), t.ash, Align::Left);
        k.c.glyph("\u{E70D}", rect(b.right() - 26.0, b.y, 20.0, b.h), 8.0, t.ash);
        k.button(r.x + 27.0, r.bottom() - 25.0, 30.0, if n == 1 { if mute { "\u{F781}" } else { "\u{E720}" } } else { bar::sound_sign(Some((v, mute))) }, Hit::Hush(n), 14.0);
        self.meter(k, rect(r.x + 50.0, r.bottom() - 37.0, r.w - 68.0, 24.0), n, if n == 1 { t.sound } else { t.ring });
    }
    pub(super) fn mix(&self, k: &Kit) {
        let t = k.t;
        let Some(m) = &self.mixer else { return };
        k.arrive(0, || self.main_card(k, bx(20.0, 56.0, 268.0, 188.0), 0, "Output", "\u{E7F5}", &m.out_name));
        k.arrive(1, || self.main_card(k, bx(20.0, 198.0, 268.0, 330.0), 1, "Microphone", "\u{E720}", &m.mic_name));
        k.arrive(2, || {
            let r = bx(278.0, 56.0, 720.0, 330.0);
            k.card(r);
            if m.list.is_empty() { return k.say("No app makes a sound", r, text(13.0), t.ash, Align::Center); }
            let inner = rect(r.x, r.y + 3.0, r.w, r.h - 6.0);
            k.c.clipped(inner, || for (i, c) in m.list.iter().enumerate() {
                let y = inner.y + i as f32 * ROW - self.down.now();
                if y + ROW <= inner.y || y >= inner.bottom() { continue; }
                let n = i + 2;
                let (v, mute) = c.level();
                let v = match self.drag { Some((Hit::Level(x), v)) if x == n => v, _ => v };
                let a = rect(r.x + 16.0, y + 11.0, 24.0, 24.0);
                if c.exe.is_empty() { k.c.glyph("\u{E7F8}", a, 17.0, t.ash); } else { match crate::shell::icon(&c.exe, (24.0 * self.screen.scale).round() as i32) { Some(p) => k.c.image(&p, a, 0.0, if mute { 0.45 } else { 1.0 }), None => tile(k.c, a, &c.name) } }
                k.say(&c.name, rect(a.right() + 12.0, y, 126.0, ROW), text(13.0), if mute { t.ash } else { t.strong }, Align::Left);
                self.meter(k, rect(r.x + 184.0, y + 10.0, 168.0, 26.0), n, t.ring);
                k.say(&if mute { "Off".into() } else { bar::percent(v) }, rect(r.x + 354.0, y, 42.0, ROW), text(12.0), t.ash, Align::Right);
                k.button(r.right() - 26.0, y + ROW / 2.0, 30.0, bar::sound_sign(Some((v, mute))), Hit::Hush(n), 13.0);
            });
        });
        k.arrive(3, || k.pill(20.0, "\u{E713}", "Sound settings", Hit::Sound));
    }

    // ---- the call
    /// The one that is shown. With several Discords each can have its own.
    /// One call for each Discord, all of them next to each other.
    pub(super) fn call(&self, k: &Kit) {
        let (c, t) = (k.c, k.t);
        let l = calls();
        if l.len() > 1 { for (n, call) in l.iter().enumerate() { k.arrive(n, || self.column(k, call, column(n, l.len()), n)); } return; }
        let Some(call) = l.first() else {
            let (ready, clients) = sh(|s| (s.calls.ready, s.calls.clients.clone()));
            let (title, about) = if !ready { ("Looking at Discord", String::new()) } else if clients.is_empty() { ("Discord is not running", "Once it is open, your call shows up here".into()) } else { ("Not in a call", format!("Watching {}", clients.join(" and "))) };
            return k.arrive(0, || {
                k.card(bx(20.0, 56.0, 720.0, 330.0));
                c.glyph("\u{E717}", bx(0.0, 124.0, W, 172.0), 32.0, t.ash);
                k.say(title, bx(0.0, 182.0, W, 210.0), semi(17.0), t.strong, Align::Center);
                k.say(&about, bx(60.0, 211.0, W - 60.0, 233.0), text(13.0), t.ash, Align::Center);
            });
        };
        k.arrive(0, || {
            let r = bx(20.0, 56.0, 252.0, 330.0);
            k.card(r);
            k.say(&call.client, rect(r.x + 18.0, r.y + 9.0, r.w - 36.0, 24.0), semi(12.0), t.ash, Align::Left);
            let h = c.lines(&call.name, rect(r.x + 18.0, r.y + 40.0, r.w - 36.0, 46.0), semi(16.0), t.strong);
            k.say(&call.place, rect(r.x + 18.0, r.y + 42.0 + h, r.w - 36.0, 20.0), text(12.5), t.ash, Align::Left);
            if let Some(s) = call.since { k.say(&clock(s.elapsed().as_secs_f64()), rect(r.x + 18.0, r.y + 118.0, r.w - 36.0, 44.0), mono(32.0), t.strong, Align::Left); }
            let n = call.people.len();
            let mut s = if n == 0 { String::new() } else { format!("{n} {}", if n == 1 { "person" } else { "people" }) };
            if call.ping > 0 { s += &format!("{}{} ms", if n > 0 { ", " } else { "" }, call.ping); }
            k.say(&s, rect(r.x + 18.0, r.y + 163.0, r.w - 36.0, 20.0), text(12.5), t.ash, Align::Left);
            // Microphone, headphones, and out
            self.buttons(k, call, r.x + 24.0, r.bottom() - 62.0, 48.0, 66.0);
        });
        k.arrive(1, || {
            let r = bx(262.0, 56.0, 720.0, 330.0);
            k.card(r);
            // Discord only has the people while it shows them
            let foot = if call.fresh { 0.0 } else { 46.0 };
            // It opens by itself, so the way to it is only for when that does not work
            if !call.fresh && ms_since(self.entered) < 1800.0 { k.say("Opening the call in Discord", if call.people.is_empty() { r } else { rect(r.x, r.bottom() - 40.0, r.w, 30.0) }, text(12.5), t.ash, Align::Center); }
            else if !call.fresh {
                let (s, f) = ("Open the channel", medium(12.5));
                let w = width(s, f) + 28.0;
                let y = if call.people.is_empty() { r.y + r.h / 2.0 + 6.0 } else { r.bottom() - 40.0 };
                let b = rect(if call.people.is_empty() { r.x + (r.w - w) / 2.0 } else { r.right() - w - 12.0 }, y, w, 30.0);
                k.press(b, Hit::Show(call.window), k.round(15.0), Some(t.fold));
                k.say(s, b, f, t.strong, Align::Center);
                if call.people.is_empty() { k.say("Discord has another page open", rect(r.x, r.y + r.h / 2.0 - 30.0, r.w, 24.0), text(13.0), t.ash, Align::Center); } else { k.say("As last seen. Another page is open", rect(r.x + 16.0, y, r.w - w - 40.0, 30.0), text(12.0), t.ash, Align::Left); }
            }
            let inner = rect(r.x, r.y + 3.0, r.w, r.h - 6.0 - foot);
            c.fade.set(c.fade.get() * if call.fresh { 1.0 } else { 0.55 });
            self.people(k, call, inner, ROW, self.down.now());
        });
    }
    /// Microphone, headphones, and out.
    fn buttons(&self, k: &Kit, call: &Call, x: f32, y: f32, size: f32, step: f32) {
        let (t, w) = (k.t, call.window);
        for (i, (s, off, h)) in [(if call.mute { "\u{F781}" } else { "\u{E720}" }, call.mute, Hit::Mic(w)), (if call.deaf { "\u{E74F}" } else { "\u{E7F6}" }, call.deaf, Hit::Deaf(w)), ("\u{E778}", true, Hit::Leave(w))].into_iter().enumerate() {
            let b = rect(x + i as f32 * step, y, size, size);
            let (over, out) = (self.hover == Some(h), h == Hit::Leave(w));
            k.press(b, h, size / 2.0, Some(t.fold));
            if out { k.c.round(b, size / 2.0, if over { t.bad } else { t.bad.a(0.8) }); }
            k.c.glyph(s, b, size * 0.36 * t.give(over), if out { Color(0xFFFFFF, 1.0) } else if off { t.bad } else { t.strong });
        }
    }
    fn people(&self, k: &Kit, call: &Call, r: Rect, row: f32, down: f32) {
        k.c.clipped(r, || for (i, p) in call.people.iter().enumerate() {
            let y = r.y + i as f32 * row - down;
            if y + row <= r.y || y >= r.bottom() { continue; }
            let b = rect(r.x + 6.0, y + 1.0, r.w - 12.0, row - 2.0);
            if call.fresh {
                let h = Hit::Person(call.window, i);
                if self.hover == Some(h) { k.c.round(b, k.round(12.0), k.t.over()); }
                k.hots.borrow_mut().push((rect(b.x, b.y.max(r.y), b.w, b.bottom().min(r.bottom()) - b.y.max(r.y)), h));
            }
            self.person(k, p, rect(r.x, y, r.w, row));
        });
    }
    /// The same as for a single call, in a narrow card.
    fn column(&self, k: &Kit, call: &Call, r: Rect, n: usize) {
        let (c, t) = (k.c, k.t);
        k.card(r);
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        let time = call.since.map(|s| clock(s.elapsed().as_secs_f64())).unwrap_or_default();
        let tw = width(&time, mono(12.5)).ceil();
        k.say(&call.client, rect(x, r.y + 10.0, w - tw - 8.0, 20.0), semi(12.0), t.ash, Align::Left);
        k.say(&time, rect(r.right() - 16.0 - tw, r.y + 10.0, tw + 2.0, 20.0), mono(12.5), t.strong, Align::Left);
        k.say(&call.name, rect(x, r.y + 30.0, w, 22.0), semi(15.0), t.strong, Align::Left);
        let many = match call.people.len() { 0 => String::new(), 1 => "1 person".into(), n => format!("{n} people") };
        k.say(&[call.place.clone(), many, if call.ping > 0 { format!("{} ms", call.ping) } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), rect(x, r.y + 51.0, w, 18.0), text(12.0), t.ash, Align::Left);
        self.buttons(k, call, x, r.bottom() - 48.0, 36.0, 44.0);
        if !call.fresh && ms_since(self.entered) >= 1800.0 {
            let b = rect(r.right() - 66.0, r.bottom() - 45.0, 52.0, 30.0);
            k.press(b, Hit::Show(call.window), k.round(15.0), Some(t.fold));
            k.say("Show", b, medium(12.5), t.strong, Align::Center);
        }
        let list = rect(r.x, r.y + LIST.0, r.w, r.h - LIST.0 - LIST.1);
        if call.people.is_empty() { return k.say(if ms_since(self.entered) < 1800.0 { "Opening the call" } else { "Another page is open" }, list, text(12.5), t.ash, Align::Center); }
        c.fade.set(c.fade.get() * if call.fresh { 1.0 } else { 0.55 });
        self.people(k, call, list, SMALL, self.rolls[n].now());
    }
    fn person(&self, k: &Kit, p: &Person, r: Rect) {
        let (c, t) = (k.c, k.t);
        let d = r.h * 0.69;
        let a = rect(r.x + 16.0, r.y + (r.h - d) / 2.0, d, d);
        // Who speaks has a ring of light
        if p.speaks { c.glow(a, d / 2.0, 7.0, t.sound.a(0.5)); c.round(a.inset(-2.5), d / 2.0 + 2.5, t.sound); c.round(a.inset(-0.8), d / 2.0 + 0.8, t.card); }
        match sh(|s| s.faces.get(&p.name).cloned()) { Some(i) => c.image(&i, a, d / 2.0, 1.0), None => { c.round(a, d / 2.0, t.raised); k.say(&p.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect::<String>(), a, semi(14.0), t.strong, Align::Center); } }
        let mut end = r.right() - 18.0;
        for s in [(p.deaf, "\u{E74F}"), (p.mute, "\u{F781}")].into_iter().filter(|s| s.0).map(|s| s.1) { end -= 20.0; c.glyph(s, rect(end, r.y, 20.0, r.h), 13.0, t.bad); end -= 4.0; }
        if p.live { let b = rect(end - 38.0, r.y + (r.h - 18.0) / 2.0, 34.0, 18.0); c.round(b, k.round(9.0), t.bad); k.say("LIVE", b, semi(10.0), Color(0xFFFFFF, 1.0), Align::Center); end -= 46.0; }
        let x = a.right() + 13.0;
        let you = if p.me { 34.0 } else { 0.0 };
        let w = width(&p.name, medium(13.5)).min(end - x - you - 8.0);
        k.say(&p.name, rect(x, r.y, w + 2.0, r.h), medium(13.5), if p.speaks { t.strong } else { t.text }, Align::Left);
        if p.me { k.say("You", rect(x + w + 9.0, r.y, 30.0, r.h), text(12.0), t.ash, Align::Left); }
    }

    // ---- the words and the queue of a song
    /// The signs in the upper right corner of the song: what the piece inside Spotify makes possible, or the way to it.
    pub(super) fn extras(&self, k: &Kit, right: f32, y: f32, player: &str, color: Color) {
        if player != "Spotify" { return; }
        let l = bridge::now();
        let t = k.t;
        if let (Some(s), _) = &self.step { return k.say(&format!("{s}\u{2026}"), rect(right - 250.0, y - 10.0, 250.0, 20.0), text(12.0), t.ash, Align::Right); }
        if l.on {
            let mut x = right - 11.0;
            for (s, h, lit) in [("\u{E8FD}", Hit::Side(2), self.side_view == 2), ("\u{E8BD}", Hit::Side(1), self.side_view == 1), (if l.liked == Some(true) { "\u{EB52}" } else { "\u{EB51}" }, Hit::Like, l.liked == Some(true))] {
                if h == Hit::Like && l.liked.is_none() { continue; }
                let r = rect(x - 14.0, y - 14.0, 28.0, 28.0);
                let over = k.press(r, h, 14.0, None);
                k.c.glyph(s, r, 14.0 * t.give(over), if lit { color } else { t.ash });
                x -= 32.0;
            }
            return;
        }
        let says = match (&self.step.1, self.spice) { (Some(Err(_)), _) => "Spicetify did not work. Try again", (_, spicetify::State::Lost) => "Put Spicetify back", (_, spicetify::State::Missing) => "Add Spicetify", (_, spicetify::State::Plain) => "Add likes, queue and lyrics", _ => return };
        let w = width(says, medium(12.0)) + 26.0;
        let r = rect(right - w, y - 13.0, w, 26.0);
        k.press(r, Hit::Spice, k.round(13.0), Some(t.fold));
        k.say(says, r, medium(12.0), t.strong, Align::Center);
    }
    pub(super) fn words(&self, k: &Kit, r: Rect, at: f64, color: Color) {
        let (l, t) = (bridge::now(), k.t);
        let words = l.words.filter(|w| w.0 == l.uri);
        let Some((_, lines)) = words else { return k.say("Looking for the words", r, text(13.0), t.ash, Align::Center) };
        if lines.is_empty() { return k.say("Spotify has no words for this song", r, text(13.0), t.ash, Align::Center); }
        let song = sh(|s| s.song.length).max(1.0);
        let sung = bridge::line_at(&lines, at);
        // Words without times go along with the song
        let n = sung.unwrap_or(if lines.iter().any(|x| x.0 > 0.0) { 0 } else { ((at / song) * lines.len() as f64) as usize }).min(lines.len() - 1);
        let f = |i: usize| if Some(i) == sung { semi(17.0) } else { text(14.5) };
        let tall = |i: usize| height(if lines[i].1.is_empty() { "\u{266A}" } else { &lines[i].1 }, f(i), r.w) + 9.0;
        k.c.clipped(r, || {
            // The line that is sung stands a little below the top, and comes up from its place before
            let mut y = r.y + 38.0 + self.lift.now() * 30.0;
            let mut up = y;
            for i in (n.saturating_sub(2)..n).rev() { up -= tall(i); self.word(k, rect(r.x, up, r.w, tall(i)), i, &lines[i], f(i), t.ash.a(0.55)); }
            for (i, line) in lines.iter().enumerate().skip(n) { let h = tall(i); if y + h > r.bottom() + 10.0 { break; } self.word(k, rect(r.x, y, r.w, h), i, line, f(i), if Some(i) == sung { t.strong } else { t.ash }); if Some(i) == sung { k.c.round(rect(r.x - 11.0, y + 3.0, 3.0, h - 14.0), 1.5, color); } y += h; }
        });
    }
    fn word(&self, k: &Kit, r: Rect, n: usize, l: &(f64, String), f: Font, c: Color) {
        let over = l.0 >= 0.0 && self.hover == Some(Hit::Word(n));
        k.c.lines(if l.1.is_empty() { "\u{266A}" } else { &l.1 }, Rect { h: r.h + 4.0, ..r }, f, if over { k.t.text } else { c });
        if l.0 >= 0.0 { k.hots.borrow_mut().push((r, Hit::Word(n))); }
    }
    pub(super) fn queue(&self, k: &Kit, r: Rect) {
        let (l, t) = (bridge::now().next, k.t);
        if l.is_empty() { return k.say("Nothing comes after this", r, text(13.0), t.ash, Align::Center); }
        k.c.clipped(rect(r.x - 10.0, r.y, r.w + 20.0, r.h), || for (n, x) in l.iter().enumerate() {
            let y = r.y + n as f32 * 34.0 - self.down.now();
            if y + 34.0 <= r.y || y >= r.bottom() { continue; }
            let row = rect(r.x - 8.0, y, r.w + 16.0, 33.0);
            // Only the part that can be seen can be clicked
            let seen = rect(row.x, row.y.max(r.y), row.w, row.bottom().min(r.bottom()) - row.y.max(r.y));
            if self.hover == Some(Hit::Next2(n)) { k.c.round(row, k.round(9.0), t.over()); }
            k.hots.borrow_mut().push((seen, Hit::Next2(n)));
            k.say(&(n + 1).to_string(), rect(r.x, y, 20.0, 33.0), text(12.0), t.ash, Align::Left);
            let w = width(&x.title, text(13.5)).min(r.w * 0.6);
            k.say(&x.title, rect(r.x + 26.0, y, w + 2.0, 33.0), text(13.5), t.strong, Align::Left);
            k.say(&x.by, rect(r.x + 38.0 + w, y, r.w - w - 38.0, 33.0), text(12.0), t.ash, Align::Left);
        });
    }
    /// The call that a key is meant for: the one below the pointer, otherwise the first.
    pub(super) fn meant(&self) -> Option<isize> { match self.hover { Some(Hit::Mic(w) | Hit::Deaf(w) | Hit::Leave(w) | Hit::Show(w) | Hit::Person(w, _)) => Some(w), _ => calls().first().map(|c| c.window) } }
    /// Moves the people of the call at `x`. `by` 0 only sees to it that nobody is out of sight after others have left. `false`: there is nothing to move.
    pub(super) fn roll(&mut self, x: f32, by: f32) -> bool {
        let l = calls();
        if l.len() < 2 { return false; }
        let mut any = false;
        for (n, c) in l.iter().enumerate() {
            let r = column(n, l.len());
            let most = (c.people.len() as f32 * SMALL - (r.h - LIST.0 - LIST.1)).max(0.0);
            let to = (self.rolls[n].to + if x >= r.x && x < r.right() { by } else { 0.0 }).clamp(0.0, most);
            if to != self.rolls[n].to { self.rolls[n].go(to, 140.0); any = true; }
        }
        any
    }
    /// How far a list can go down.
    pub(super) fn deepest(&self) -> f32 {
        let (n, row, room) = match self.tab { MIXER => (self.mixer.as_ref().map_or(0, |m| m.list.len()), ROW, 268.0), CALL => calls().first().map_or((0, 0.0, 0.0), |c| (c.people.len(), ROW, if c.fresh { 268.0 } else { 222.0 })), MUSIC if self.side_view == 2 => (bridge::now().next.len(), 34.0, 136.0), _ => (0, 0.0, 0.0) };
        (n as f32 * row - room).max(0.0)
    }
    pub(super) fn live(&mut self, h: Hit) {
        match h {
            Hit::Hush(n) => if let Some(m) = &self.mixer { let on = !m.level(n).1; m.hush(n, on); },
            Hit::Device(input) => choose(input, self.me),
            Hit::Sound => { self.end(); sys::start("ms-settings:sound", ""); }
            Hit::Mic(w) | Hit::Deaf(w) | Hit::Leave(w) | Hit::Show(w) => {
                self.pressed = Some(Instant::now());
                crate::shell::press(w, match h { Hit::Mic(_) => discord::Do::Mute, Hit::Deaf(_) => discord::Do::Deaf, Hit::Leave(_) => discord::Do::Leave, _ => discord::Do::Show });
            }
            Hit::Person(w, n) => if let Some(c) = calls().into_iter().find(|c| c.window == w) && let Some(p) = c.people.get(n) { self.pressed = Some(Instant::now()); crate::shell::ask(w, &p.name); },
            Hit::Like => bridge::like(),
            Hit::Side(n) => { self.side_view = if self.side_view == n { 0 } else { n }; self.down.jump(0.0); bridge::words(self.side_view == 1); self.entered = Instant::now() - std::time::Duration::from_millis(400); }
            Hit::Word(n) => if let Some((_, l)) = bridge::now().words && let Some(x) = l.get(n) { sh(|s| (s.song.at, s.song.seen) = (x.0, Some(Instant::now()))); media(Do::Seek(x.0)); },
            Hit::Next2(n) => if let Some(t) = bridge::now().next.get(n) { let t: Track = t.clone(); bridge::jump(&t, n); },
            Hit::Spice => crate::shell::spice(true),
            _ => {}
        }
    }
}
