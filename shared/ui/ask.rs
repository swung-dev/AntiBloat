//! The one way to ask the user something, or to tell them something, in the colours and the form of the suite. It works in a window of a tool as in a process that has none.
//!
//! ```ignore
//! // Something is lost: Enter and Esc both cancel, the button is marked
//! if ask::sure(self.me, "Delete the history?", "The times of all apps start again at zero.", "Delete") { history::forget(); }
//! // Nothing is lost: Enter takes the first answer
//! match ask::choose(self.me, "Save the changes?", "report.txt", &[("Save", ""), ("Don't save", "")]) { Some(0) => self.save(), Some(_) => self.drop(), None => {} }
//! // With a line below each answer they stand one under the other
//! ask::choose(HWND::default(), "Remove Hyper-Suite", "...", &[("Remove it", "Your settings stay."), ("Remove everything", "This cannot be undone.")]);
//! ask::tell(self.me, "The file could not be saved", "The disk is full. Free some space and save again.");
//! ```
//! The title is the question, the text one or two sentences: what is lost, or what to do. An answer is a verb and says what happens, never Yes or No. Cancel is always there and comes by itself. `me`: the window that asks, which waits meanwhile. `HWND::default()`: there is none.
//! A test gets `None`, or what it has put into `ask::answer`. `ask::asked()` gives the titles.
use super::{Glide, Theme, draw::*, kit::{Kit, step}, theme, win::{self, DONE, View}};
#[cfg(test)]
use std::cell::RefCell;
use std::{cell::Cell, rc::Rc};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// Something is lost if the user says yes
pub fn sure(me: HWND, title: &str, text: &str, verb: &str) -> bool { open(me, title, text, &[(verb, "")], How::Loses).is_some() }
/// Which of the answers. `None`: Cancel
pub fn choose(me: HWND, title: &str, text: &str, answers: &[(&str, &str)]) -> Option<usize> { open(me, title, text, answers, How::Keeps) }
/// Only says something
pub fn tell(me: HWND, title: &str, text: &str) { open(me, title, text, &[], How::Tells); }

#[derive(Clone, Copy, PartialEq, Debug)]
enum How { Loses, Keeps, Tells }
/// Number of an answer, or the last button: Cancel, or Close
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Answer(usize), Out }
/// Around the window, for its shadow
const ROOM: f32 = 22.0;
const PAD: f32 = 22.0;
struct Page { me: HWND, title: String, text: String, answers: Vec<(String, String)>, how: How, scale: f32, surface: Surface, at: POINT, wide: f32, tall: f32, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, /** Where a click has begun */ down: Option<Hit>, focus: Hit, /** The keys were used, so it is shown where they are */ ring: bool, shown: Glide, end: Rc<Cell<Option<Option<usize>>>> }

const TITLE: Font = bold(16.0);
const TEXT: Font = text(13.0);
impl Page {
    /// Answers with a line of their own stand one under the other
    fn rows(&self) -> bool { self.answers.iter().any(|a| !a.1.is_empty()) }
    fn new(title: &str, text: &str, answers: &[(&str, &str)], how: How, scale: f32) -> Page {
        let mut p = Page { me: HWND::default(), title: title.into(), text: text.trim().into(), answers: answers.iter().map(|a| (a.0.into(), a.1.into())).collect(), how, scale, surface: Surface::default(), at: POINT::default(), wide: 0.0, tall: 0.0, hots: vec![], hover: None, down: None, focus: if how == How::Keeps { Hit::Answer(0) } else { Hit::Out }, ring: false, shown: Glide::at(0.0), end: Rc::default() };
        let buttons = p.answers.iter().map(|a| Kit::<Hit>::wide("", &a.0, "") + 8.0).sum::<f32>() + 90.0;
        p.wide = if p.rows() || p.text.len() > 260 { 520.0 } else { (width(title, TITLE) + 2.0 * PAD).max(buttons + 2.0 * PAD).clamp(380.0, 520.0) };
        p.tall = p.lay(None, &theme());
        p
    }
    /// Smaller when large letters and a long text would put its buttons below a small screen
    fn fit(&mut self, s: &win::Screen) {
        let part = |all: i32, long: f32| all as f32 / ((long + 2.0 * ROOM) * s.scale);
        self.scale = s.scale * part(s.work.right - s.work.left, self.wide).min(part(s.work.bottom - s.work.top, self.tall)).min(1.0);
    }
    /// Draws it, or only measures. Gives the height.
    fn lay(&self, k: Option<&Kit<Hit>>, t: &Theme) -> f32 {
        let (x, w) = (ROOM + PAD, self.wide - 2.0 * PAD);
        let mut y = ROOM + PAD - 2.0;
        let say = |s: &str, f: Font, c: Color, x: f32, w: f32, y: f32| { let h = height(s, f, w).ceil(); if let Some(k) = k { k.c.lines(s, rect(x, y, w, h + 2.0), f, c); } h };
        y += say(&self.title, TITLE, t.strong, x, w, y);
        if !self.text.is_empty() { y += 8.0; y += say(&self.text, TEXT, t.text, x, w, y); }
        y += 18.0;
        if self.rows() {
            for (n, (verb, about)) in self.answers.iter().enumerate() {
                let tall = 24.0 + 20.0 + height(about, text(12.5), w - 32.0).ceil();
                let r = rect(x, y, w, tall);
                if let Some(k) = k { k.c.round(r, k.round(10.0), if k.over(Hit::Answer(n)) { t.over() } else { t.raised }); k.hot(r, Hit::Answer(n)); }
                say(verb, medium(13.5), t.strong, x + 16.0, w - 32.0, y + 11.0);
                say(about, text(12.5), t.ash, x + 16.0, w - 32.0, y + 32.0);
                y += tall + 8.0;
            }
            y += 6.0;
        }
        if let Some(k) = k {
            let mut right = k.button("", if self.how == How::Tells { "Close" } else { "Cancel" }, "", x + w, y, self.how == How::Tells, Hit::Out) - 8.0;
            if !self.rows() { for (n, (verb, _)) in self.answers.iter().enumerate().rev() { let h = Hit::Answer(n); right = if self.how == How::Loses { k.danger(verb, right, y, h) } else { k.button("", verb, "", right, y, n == 0, h) } - 8.0; } }
        }
        y + 32.0 + PAD - ROOM
    }
    fn paint(&mut self) {
        let t = theme();
        self.surface.size(((self.wide + 2.0 * ROOM) * self.scale).ceil() as i32, ((self.tall + 2.0 * ROOM) * self.scale).ceil() as i32);
        self.surface.at.set(Some(self.at));
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            let (r, k) = (rect(ROOM, ROOM, self.wide, self.tall), Kit::new(c, t, self.hover));
            c.shadow(r, k.round(12.0), 18.0, t.shade(0.5));
            c.round(r, k.round(12.0), t.back.a(1.0 / t.back.1.max(0.01)));
            t.edge(c, r, k.round(12.0));
            self.lay(Some(&k), &t);
            if self.ring { k.ring(self.focus); }
            hots = k.hots.take();
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) { let v = self.shown.now(); self.surface.show(self.me, self.at.x, self.at.y + ((1.0 - v) * 8.0 * self.scale) as i32, v); }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let at = win::spot(l, self.scale); self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) }
    /// The one who asks goes on after this
    fn done(&self, h: Hit) { if self.end.get().is_none() { self.end.set(Some(match h { Hit::Answer(n) => Some(n), Hit::Out => None })); unsafe { PostQuitMessage(0); } } }
    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let back = match k { VK_TAB => win::held(VK_SHIFT), VK_LEFT | VK_UP => true, VK_RIGHT | VK_DOWN => false, VK_RETURN | VK_SPACE => { self.done(self.focus); return true; } VK_ESCAPE => { self.done(Hit::Out); return true; } _ => return false };
        // The buttons are drawn from the right, and the way goes from the left
        let mut l = self.hots.clone();
        if !self.rows() { l.reverse(); } else if let Some(out) = l.iter().position(|h| h.1 == Hit::Out) { let o = l.remove(out); l.push(o); }
        if let Some(h) = step(&l, Some(self.focus), back) { (self.focus, self.ring) = (h, true); }
        true
    }
}
impl View for Page {
    fn attach(&mut self, me: HWND) { self.me = me; }
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEMOVE | win::LEFT => { let h = if m == WM_MOUSEMOVE { win::tell_when_left(self.me); self.hit(l) } else { None }; if h != self.hover { self.hover = h; self.paint(); } }
            // The end of a click that has begun in the window behind is no answer
            WM_LBUTTONDOWN => self.down = self.hit(l),
            WM_LBUTTONUP => if let Some(h) = self.down.take() && self.hit(l) == Some(h) { self.done(h); },
            // Enter that is still held from before the question is no answer to it
            WM_KEYDOWN if l.0 >> 30 & 1 == 1 && matches!(VIRTUAL_KEY(w.0 as u16), VK_RETURN | VK_SPACE) => {}
            WM_KEYDOWN => { if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; } self.paint(); }
            // Everything but the buttons moves the window
            WM_NCHITTEST => { let r = win::rect_of(self.me); let at = LPARAM(((l.0 as u16 as i16 as i32 - r.left) as u16 as isize) | (((l.0 >> 16) as u16 as i16 as i32 - r.top) as u16 as isize) << 16); let on = rect(ROOM, ROOM, self.wide, self.tall).has(win::spot(at, self.scale)); return Some(LRESULT(if self.hit(at).is_some() { HTCLIENT as isize } else if on { HTCAPTION as isize } else { HTTRANSPARENT as isize })); }
            WM_MOVE => { let r = win::rect_of(self.me); if !self.shown.moving() { self.at = POINT { x: r.left, y: r.top }; } }
            WM_SIZE => self.paint(),
            WM_CLOSE => self.done(Hit::Out),
            // Windows signs out. The window that asks can save what it has only when this is over.
            WM_QUERYENDSESSION => { self.done(Hit::Out); return Some(LRESULT(1)); }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; self.at = POINT { x: r.left, y: r.top }; self.fit(&win::screen_of(self.me)); self.paint(); }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool { self.put(); self.shown.moving() }
}

fn open(me: HWND, title: &str, text: &str, answers: &[(&str, &str)], how: How) -> Option<usize> {
    #[cfg(test)]
    if crate::DRY { ASKED.with_borrow_mut(|l| l.push(title.into())); return ANSWERS.with_borrow_mut(|l| if l.is_empty() { None } else { l.remove(0) }); }
    let me = Some(me).filter(|h| win::visible(*h));
    let s = me.map_or_else(|| win::screen_at(win::pointer()), win::screen_of);
    let mut p = Page::new(title, text, answers, how, s.scale);
    let end = p.end.clone();
    p.fit(&s);
    p.at = middle(me.map(win::rect_of).filter(|_| me.is_some_and(|h| !unsafe { IsIconic(h) }.as_bool())).unwrap_or(s.work), s.work, ((p.wide + 2.0 * ROOM) * p.scale) as i32, ((p.tall + 2.0 * ROOM) * p.scale) as i32);
    // Narrator reads the name of a window that comes to the front
    let name = format!("{title} {text}");
    let mut style = win::Style { class: "Hyper.Ask", title: "Hyper-Suite", style: WS_POPUP, ex: WS_EX_LAYERED, rect: RECT { left: p.at.x, top: p.at.y, right: p.at.x + 1, bottom: p.at.y + 1 }, owner: me };
    if me.is_none() { style.ex |= WS_EX_TOPMOST | WS_EX_APPWINDOW; }
    let (h, v) = match win::open(p, style) { Ok(x) => x, Err(e) => { crate::log(&format!("no question: {e}")); return None; } };
    unsafe {
        let _ = SetWindowTextW(h, &hs(&name));
        { let mut v = v.borrow_mut(); v.shown.go(1.0, 130.0); v.paint(); }
        // As with a question of Windows the window behind it waits
        let could = me.is_some_and(|m| !EnableWindow(m, false).as_bool());
        let _ = ShowWindow(h, SW_SHOWNORMAL);
        win::focus(h);
        win::animate(h);
        win::run(|_| false);
        // Before the question goes, or another program would come to the front
        if let Some(m) = me && could { let _ = EnableWindow(m, true); let _ = SetForegroundWindow(m); }
        win::close(h);
        // The program ends, and nobody has answered
        if end.get().is_none() { PostQuitMessage(0); }
    }
    end.get().flatten()
}
/// Over the middle of `on`, and all of it on the screen
fn middle(on: RECT, work: RECT, w: i32, h: i32) -> POINT {
    let at = |a: i32, b: i32, from: i32, to: i32, long: i32| ((a + b - long) / 2).min(to - long).max(from);
    POINT { x: at(on.left, on.right, work.left, work.right, w), y: at(on.top, on.bottom, work.top, work.bottom, h) }
}

#[cfg(test)]
thread_local!(static ANSWERS: RefCell<Vec<Option<usize>>> = const { RefCell::new(vec![]) }; static ASKED: RefCell<Vec<String>> = const { RefCell::new(vec![]) });
/// What the next question of this test gets
#[cfg(test)]
pub fn answer(n: Option<usize>) { ANSWERS.with_borrow_mut(|l| l.push(n)); }
/// The titles since the last time
#[cfg(test)]
pub fn asked() -> Vec<String> { ASKED.take() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    const LONG: &str = "Settings, looks, notes, and the bookmarks and passwords of hBrowser stay on this PC and are there again if you come back.";
    fn pages(scale: f32) -> Vec<(&'static str, Page)> {
        vec![
            ("sure", Page::new("Delete the history?", "The times of all apps start again at zero.", &[("Delete", "")], How::Loses, scale)),
            ("save", Page::new("Save the changes?", "report.txt was changed. Without saving, what you typed is lost.", &[("Save", ""), ("Don't save", "")], How::Keeps, scale)),
            ("rows", Page::new("Remove Hyper-Suite", "What about the things you have saved in it?", &[("Remove it, keep what I have saved", LONG), ("Remove it and delete everything", "This cannot be undone.")], How::Keeps, scale)),
            ("tell", Page::new("The file could not be saved", "The disk is full. Free some space and save again.", &[], How::Tells, scale)),
            ("odd", Page::new(monkey::ODD[9], monkey::ODD[8], &[(monkey::ODD[3], ""), (monkey::ODD[5], "")], How::Keeps, scale)),
        ]
    }
    fn shown(p: Page) -> (HWND, Rc<RefCell<Page>>) { let (h, v) = win::open(p, win::Style { class: "Hyper.AskTest", title: "", style: WS_POPUP, ex: WS_EX_LAYERED, rect: RECT::default(), owner: None }).unwrap(); { let mut v = v.borrow_mut(); v.shown = Glide::at(1.0); v.paint(); } (h, v) }
    /// As it lies on a window of the same theme: its edge can be seen, and its ground is solid. Saves it over that and over grey.
    fn stands_out(p: &Page, name: &str, theme: &str) {
        let (w, h, k) = (p.surface.w as f32, p.surface.h as f32, p.scale);
        let i = Image::new(w as u32, h as u32, p.surface.pixels());
        for (under, ground) in [("own", Color(if theme == "dark" { 0 } else { 0xFFFFFF }, 1.0)), ("grey", Color(0x808080, 1.0))] {
            let mut s = Surface::default();
            s.size(p.surface.w, p.surface.h);
            s.draw(1.0, |c| { c.fill(rect(0.0, 0.0, w, h), ground); c.image(&i, rect(0.0, 0.0, w, h), 0.0, 1.0); });
            s.save(&format!("ask-{name}-{theme}-{under}.bmp"));
            let d = s.pixels();
            let light = |x: f32, y: f32| { let n = (y as usize * w as usize + x as usize) * 4; (d[n] as i32 + d[n + 1] as i32 + d[n + 2] as i32) / 3 };
            // Straight down through the left part of the upper edge, where nothing else is drawn
            let x = (ROOM + 60.0) * k;
            let across: Vec<i32> = (0..((ROOM + 8.0) * k) as usize).map(|y| light(x, y as f32)).collect();
            let (far, inside) = (across[0], *across.last().unwrap());
            let edge = across.iter().map(|v| (v - far).abs().max((v - inside).abs())).max().unwrap();
            assert!(edge >= 20, "{name} {theme} on {under}: the edge is lost, {across:?}");
        }
        let a = i.data[(((ROOM + 8.0) * k) as usize * w as usize + ((ROOM + 60.0) * k) as usize) * 4 + 3];
        assert_eq!(a, 255, "{name} {theme}: something can be seen through it");
    }
    /// Everything has its place, in both themes, and can be read
    #[test]
    fn nothing_lies_on_something_else() {
        monkey::apart("ask");
        for theme in ["dark", "light"] { monkey::furnish(true, theme); for (name, p) in pages(if theme == "dark" { 1.0 } else { 1.5 }) {
            let (h, v) = shown(p);
            let l = monkey::smudges(|| v.borrow_mut().paint());
            assert!(l.is_empty(), "{name}: {l:?}");
            stands_out(&v.borrow(), name, theme);
            let v = v.borrow();
            let all = rect(ROOM, ROOM, v.wide, v.tall);
            for (r, _) in monkey::texts(|| v.surface.draw(v.scale, |c| { v.lay(Some(&Kit::new(c, crate::ui::theme(), None)), &crate::ui::theme()); })).iter().map(|t| (t.0, t.1)) { assert!(r.x >= all.x + 8.0 && r.right() <= all.right() - 8.0 && r.y >= all.y && r.bottom() <= all.bottom(), "{name}: {r:?} in {all:?}"); }
            assert!(v.hots.len() == v.answers.len() + 1 && monkey::collisions(&v.hots, |_, _| false).is_empty(), "{name}");
            win::close(h);
        } }
    }
    /// Enter never loses anything, Esc and closing always cancel, and every button can be reached with the keys
    #[test]
    fn keys_cancel_what_would_be_lost() {
        monkey::apart("askkeys");
        let press = |n: usize, keys: &[VIRTUAL_KEY]| { let (h, v) = shown(pages(1.0).swap_remove(n).1); let end = v.borrow().end.clone(); for k in keys { unsafe { SendMessageW(h, if *k == VK_F4 { WM_CLOSE } else { WM_KEYDOWN }, Some(WPARAM(k.0 as usize)), None); } } win::close(h); monkey::pump(1); end.get() };
        assert_eq!(press(0, &[VK_RETURN]), Some(None), "sure");
        assert_eq!(press(0, &[VK_TAB, VK_RETURN]), Some(Some(0)));
        assert_eq!((press(1, &[VK_RETURN]), press(1, &[VK_TAB, VK_SPACE]), press(1, &[VK_RIGHT, VK_RIGHT, VK_RETURN]), press(1, &[VK_LEFT, VK_RETURN])), (Some(Some(0)), Some(Some(1)), Some(None), Some(None)));
        assert_eq!((press(2, &[VK_DOWN, VK_RETURN]), press(2, &[VK_ESCAPE]), press(2, &[VK_F4]), press(3, &[VK_RETURN]), press(1, &[VK_A])), (Some(Some(1)), Some(None), Some(None), Some(None), None));
    }
    /// A held Enter that has opened the question, and Windows that signs out
    #[test]
    fn answers_only_what_was_read() {
        monkey::apart("askheld");
        let send = |m: u32, w: usize, l: isize| { let (h, v) = shown(pages(1.0).swap_remove(1).1); let end = v.borrow().end.clone(); let r = unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(l))) }.0; win::close(h); monkey::pump(1); (r, end.get()) };
        for k in [VK_RETURN, VK_SPACE] { assert_eq!((send(WM_KEYDOWN, k.0 as usize, 1 << 30), send(WM_KEYDOWN, k.0 as usize, 1).1), ((0, None), Some(Some(0)))); }
        assert_eq!(send(WM_QUERYENDSESSION, 0, 0), (1, Some(None)));
    }
    /// The longest questions of the suite on a small screen with large letters: the buttons are on it
    #[test]
    fn buttons_stay_on_a_small_screen() {
        monkey::apart("asksmall");
        let long = LONG.repeat(6);
        for (w, h, scale) in [(1366, 728, 1.0), (1366, 728, 1.875), (1024, 560, 1.5), (3840, 2080, 2.0)] {
            let s = win::Screen { all: RECT { left: 0, top: 0, right: w, bottom: h }, work: RECT { left: 0, top: 0, right: w, bottom: h }, scale, main: true };
            for mut p in pages(scale).into_iter().map(|p| p.1).chain([Page::new("Remove these apps for good?", &long, &[("Remove", "")], How::Loses, scale)]) {
                p.fit(&s);
                let (pw, ph) = ((p.wide + 2.0 * ROOM) * p.scale, (p.tall + 2.0 * ROOM) * p.scale);
                assert!(pw <= w as f32 + 1.0 && ph <= h as f32 + 1.0 && p.scale <= scale && (h < 2000 || p.scale == scale), "{}: {pw} x {ph} on {w} x {h}", p.title);
            }
        }
    }
    /// In every template, dark and light, and in the contrast themes: words and buttons on what is below them
    #[test]
    fn every_colour_can_be_read() {
        for t in crate::templates::TEMPLATES { for half in ["dark", "light"] {
            crate::config::change(|c| { c.dress(t); c.set("theme", half); });
            let (id, t) = (t.id, theme());
            for (what, ink, on, least) in [("title", t.strong, t.back, 7.0), ("text", t.text, t.back, 4.5), ("answer", t.strong, t.raised, 4.5), ("line below", t.ash, t.raised, 4.5), ("main button", t.on_accent, t.accent, 4.5), ("quiet button", t.strong, if t.dark { t.fold } else { t.raised }, 4.5), ("red button", super::super::themes::ink_on(t.bad), t.bad, 4.5)] { assert!(ink.against(on) >= least - 0.05, "{id} {half}: {what} has {:.2}", ink.against(on)); }
        } }
    }
    #[test]
    fn a_press_answers_and_the_first_one_counts() {
        monkey::apart("askpress");
        let (h, v) = shown(pages(1.5).swap_remove(1).1);
        let (hots, end) = (v.borrow().hots.clone(), v.borrow().end.clone());
        let at = |n: usize| { let r = hots.iter().find(|x| x.1 == Hit::Answer(n)).unwrap().0; LPARAM((((r.x + 9.0) * 1.5) as isize) | (((r.y + 9.0) * 1.5) as isize) << 16) };
        let send = |m: u32, n: usize| unsafe { SendMessageW(h, m, None, Some(at(n))); };
        // The end of the second click of two, and one that was pulled from one button to the other
        send(WM_LBUTTONUP, 0);
        send(WM_LBUTTONDOWN, 0);
        send(WM_LBUTTONUP, 1);
        assert_eq!(end.get(), None);
        for n in [1, 0] { send(WM_LBUTTONDOWN, n); send(WM_LBUTTONUP, n); }
        assert_eq!(end.get(), Some(Some(1)));
        win::close(h);
        monkey::pump(1);
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        assert_eq!((middle(r(100, 100, 900, 700), r(0, 0, 1920, 1040), 400, 200), middle(r(-300, 900, 100, 1100), r(0, 0, 1920, 1040), 400, 200)), (POINT { x: 300, y: 300 }, POINT { x: 0, y: 840 }));
        // What other tests use
        answer(Some(0));
        assert!(sure(HWND::default(), "One?", "", "Go") && !sure(HWND::default(), "Two?", "", "Go"));
        assert_eq!(asked(), ["One?", "Two?"]);
    }
}
