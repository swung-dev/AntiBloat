//! Popup menus. They take the focus and close when they lose it.
use super::REDRAW;
use crate::ui::{Glide, draw::*, theme, win::{self, DONE, View}};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// Item that stays open when used: checkbox or slider
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Live { Tick(bool), Slide(f32, f32) }
#[derive(Default)]
pub struct Item { pub sign: &'static str, pub text: String, pub image: Option<std::rc::Rc<Image>>, pub act: Option<Box<dyn FnOnce()>>, /** With its change handler */ pub live: Option<(Live, Box<dyn Fn(Live)>)>, /** Destructive, red */ pub bad: bool, /** Id for `renew` */ pub key: String, /** Shortcut hint */ pub keys: &'static str }
impl Item { fn can(&self) -> bool { self.act.is_some() || self.live.is_some() } }
pub fn item(sign: &'static str, text: impl Into<String>, act: impl FnOnce() + 'static) -> Item { Item { sign, text: text.into(), act: Some(Box::new(act)), ..Default::default() } }
pub fn line() -> Item { Item::default() }

const PAD: f32 = 6.0;
const EDGE: f32 = 18.0; // room for the shadow
struct Menu { me: HWND, items: Vec<Item>, at: Option<usize>, /** Set if attached to the bar */ hangs: Option<win::Screen>, blind: super::hang::Blind, surface: Surface, scale: f32, x: i32, y: i32, shown: Glide, up: bool, /** Row height and text offset */ row: f32, lead: f32, /** Slider being dragged */ drag: Option<usize>, done: Option<Box<dyn FnOnce()>>, /** Scroll offset and maximum */ off: f32, most: f32 }

fn tall(i: &Item, row: f32) -> f32 { match i.live { Some((Live::Slide(..), _)) => row + 16.0, _ if !i.can() && i.text.is_empty() => 9.0, _ => row } }
thread_local!(/** Open sideways: 1 right, -1 left */ static BESIDE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });
pub fn beside(n: i32) { BESIDE.set(n); }
pub fn take_beside() -> i32 { BESIDE.take() }
thread_local!(static OPEN: std::cell::Cell<isize> = const { std::cell::Cell::new(0) });
/// The owner should stay visible meanwhile
pub fn is_open() -> bool { let h = OPEN.get(); h != 0 && win::visible(HWND(h as _)) }

/// `up`: opens above the point
pub fn show(items: Vec<Item>, at: POINT, up: bool) { show_until(items, at, up, None) }
/// `done`: called after closing, whatever was chosen
pub fn show_until(items: Vec<Item>, at: POINT, up: bool, done: Option<Box<dyn FnOnce()>>) {
    let s = win::screen_at(at);
    // Tighter rows in long menus, no icon column without icons
    let row = if items.iter().filter(|i| i.can()).count() > 9 { 28.0 } else { 34.0 } + crate::ui::air();
    let lead = if items.iter().any(|i| !i.sign.is_empty() || i.image.is_some()) { 34.0 } else { 10.0 };
    let live = if items.iter().any(|i| i.live.is_some()) { 40.0 } else { 0.0 } + items.iter().map(|i| width(i.keys, text(12.0))).fold(0.0, f32::max) + if items.iter().any(|i| !i.keys.is_empty()) { 24.0 } else { 0.0 };
    let w = items.iter().map(|i| width(&i.text, text(13.5))).fold(120.0, f32::max).min(340.0) + lead + live + 18.0 + 2.0 * PAD;
    let all: f32 = items.iter().map(|i| tall(i, row)).sum::<f32>() + 2.0 * PAD;
    let h = all.min((s.all.bottom - s.all.top) as f32 / s.scale - 12.0 - super::hang::from(&s, at).filter(|_| !up).map_or(0.0, |b| (b - s.all.top) as f32 / s.scale));
    let (pw, ph) = (((w + 2.0 * EDGE) * s.scale) as i32, ((h + 2.0 * EDGE) * s.scale) as i32);
    let edge = (EDGE * s.scale) as i32;
    let b = take_beside();
    let bar = (b == 0 && !up).then(|| super::hang::from(&s, at)).flatten();
    let air = if bar.is_some() { (super::hang::CURVE * s.scale) as i32 } else { 6 };
    let x = (at.x - pw / 2).clamp(s.all.left - edge + air, (s.all.right - pw + edge - air).max(s.all.left));
    let y = if let Some(b) = bar { b - edge } else if up { at.y - ph + edge } else { at.y - edge }.clamp(s.all.top - edge + 6, (s.all.bottom - ph + edge - 6).max(s.all.top));
    let (x, y) = if b == 0 { (x, y) } else { (if b > 0 { at.x - edge } else { at.x - pw + edge }, (at.y - ph / 2).clamp(s.all.top - edge + 6, (s.all.bottom - ph + edge - 6).max(s.all.top))) };
    let mut surface = Surface::default();
    surface.size(pw, ph);
    let mut style = win::floating("Hyper.Menu");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    // The owner window gets the focus back
    let front = unsafe { GetForegroundWindow() };
    if win::class_of(front).starts_with("Hyper.") && win::class_of(front) != "Hyper.Menu" { style.owner = Some(front); }
    let Ok((h, v)) = win::open(Menu { me: HWND::default(), items, at: None, hangs: bar.map(|_| s), blind: Default::default(), surface, scale: s.scale, x, y, shown: Glide::at(0.0), up, row, lead, drag: None, done, off: 0.0, most: all - h }, style) else { return };
    let h_of = ph as f32 / s.scale;
    OPEN.set(h.0 as isize);
    let mut m = v.borrow_mut();
    m.me = h;
    m.shown.slide(1.0, super::hang::out(h_of));
    m.paint();
    drop(m);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    win::animate(h);
}

#[cfg(test)]
pub fn window() -> HWND { HWND(OPEN.get() as _) }
/// Value and end of the slider with this name in the open menu
#[cfg(test)]
pub fn slider(name: &str) -> Option<(f32, f32)> {
    let v = win::find(HWND(OPEN.get() as _))?;
    let mut v = v.borrow_mut();
    let m = unsafe { &mut *(&mut *v as *mut dyn View as *mut Menu) };
    m.items.iter().find(|i| i.text == name).and_then(|i| match i.live { Some((Live::Slide(v, most), _)) => Some((v, most)), _ => None })
}
#[cfg(test)]
pub fn lines() -> Vec<String> {
    let Some(v) = is_open().then(|| win::find(HWND(OPEN.get() as _))).flatten() else { return vec![] };
    let mut v = v.borrow_mut();
    let m = unsafe { &mut *(&mut *v as *mut dyn View as *mut Menu) };
    m.items.iter().map(|i| i.text.clone()).collect()
}
/// Updates checkboxes and sliders of the open menu, except one that is being dragged
pub fn renew(now: &[(String, Live)]) {
    let Some(v) = is_open().then(|| win::find(HWND(OPEN.get() as _))).flatten() else { return };
    let Ok(mut v) = v.try_borrow_mut() else { return };
    let m = unsafe { &mut *(&mut *v as *mut dyn View as *mut Menu) };
    let drag = m.drag;
    for (n, i) in m.items.iter_mut().enumerate() { if Some(n) != drag && let Some((l, _)) = &mut i.live && let Some(x) = now.iter().find(|x| x.0 == i.key) { *l = x.1; } }
    m.paint();
}

impl Menu {
    fn paint(&mut self) {
        let (t, sc) = (theme(), self.scale);
        self.surface.at.set(Some(POINT { x: self.x, y: self.y }));
        self.surface.draw(sc, |c| {
            let all = rect(EDGE, EDGE, self.surface.w as f32 / sc - 2.0 * EDGE, self.surface.h as f32 / sc - 2.0 * EDGE);
            let r = if t.linux { t.corner } else { t.corner.min(12.0) };
            if let Some(s) = &self.hangs { super::hang::body(c, &t, all, r, s, self.x); } else { c.shadow(all, r, 14.0, t.shade(0.45)); t.ground(c, all, r); t.edge(c, all, r); }
            let mut y = all.y + PAD - self.off;
            c.clipped(rect(all.x, all.y + PAD, all.w, all.h - 2.0 * PAD), || for (n, i) in self.items.iter().enumerate() {
                let h = tall(i, self.row);
                let row = rect(all.x + PAD, y, all.w - 2.0 * PAD, h);
                y += h;
                if !i.can() && i.text.is_empty() { c.fill(rect(row.x + 6.0, row.y + 4.0, row.w - 12.0, 1.0), t.line); continue; }
                if self.at == Some(n) && i.can() { c.round(row, (r - 4.0).max(0.0), t.fold); }
                let color = if !i.can() { t.ash } else if i.bad { t.bad } else { t.strong };
                match &i.image { Some(p) => c.image(p, rect(row.x + 8.0, row.y + (h - 16.0) / 2.0, 16.0, 16.0), 0.0, 1.0), None => c.glyph(i.sign, rect(row.x, row.y, 34.0, h), 14.0, t.ash) }
                c.text(&i.text, rect(row.x + self.lead, row.y, row.w - self.lead - 10.0, self.row), text(13.5), color, Align::Left);
                c.text(i.keys, rect(row.x, row.y, row.w - 10.0, self.row), text(12.0), t.ash, Align::Right);
                match &i.live {
                    Some((Live::Tick(on), _)) => {
                        let b = rect(row.right() - 26.0, row.y + (h - 16.0) / 2.0, 16.0, 16.0);
                        if *on { c.round(b, 5.0, t.accent); c.glyph("\u{E73E}", b, 10.0, t.on_accent); } else { c.edge(b, 5.0, t.ash, 1.2); }
                    }
                    Some((Live::Slide(v, most), _)) => {
                        c.text(&format!("{v:.0}%"), rect(row.x, row.y, row.w - 10.0, self.row), text(12.5), t.ash, Align::Right);
                        let r = self.rail(row);
                        let x = r.w * (v / most).clamp(0.0, 1.0);
                        c.round(r, 2.0, t.raised);
                        c.round(Rect { w: x.max(4.0), ..r }, 2.0, t.accent);
                        c.round(rect(r.x + x - 6.0, r.y - 4.0, 12.0, 12.0), 6.0, t.strong);
                    }
                    None => {}
                }
            });
            if self.most > 0.0 { let long = all.h * all.h / (all.h + self.most); c.round(rect(all.right() - 5.0, all.y + PAD + (all.h - 2.0 * PAD - long) * self.off / self.most, 3.0, long), 1.5, t.faint); }
        });
        let p = self.shown.now();
        if self.hangs.is_some() { return self.blind.show(&self.surface, self.me, POINT { x: self.x, y: self.y }, p, rect(EDGE, EDGE, self.surface.w as f32 / sc - 2.0 * EDGE, self.surface.h as f32 / sc - 2.0 * EDGE), sc); }
        let slide = ((1.0 - p) * 14.0 * sc) as i32 * if self.up { 1 } else { -1 };
        self.surface.show(self.me, self.x, self.y + slide, p);
    }
    fn rail(&self, row: Rect) -> Rect { rect(row.x + 14.0, row.bottom() - 13.0, row.w - 28.0, 4.0) }
    fn set(&mut self, n: usize, to: Live) { if let Some((l, act)) = &mut self.items[n].live && *l != to { *l = to; act(to); self.paint(); } }
    /// Snaps to the middle
    fn pull(&mut self, n: usize, l: LPARAM) {
        let Some((Live::Slide(_, most), _)) = self.items[n].live else { return };
        let r = self.rail(rect(EDGE + PAD, 0.0, self.surface.w as f32 / self.scale - 2.0 * (EDGE + PAD), 0.0));
        let v = ((win::spot(l, self.scale).0 - r.x) / r.w).clamp(0.0, 1.0) * most;
        self.set(n, Live::Slide(if most > 100.0 && (v - 100.0).abs() < 4.0 { 100.0 } else { v.round() }, most));
    }
    fn step(&mut self, by: f32) -> bool { let Some(n) = self.at else { return false }; let Some((Live::Slide(v, most), _)) = self.items[n].live else { return false }; self.set(n, Live::Slide((v + by).clamp(0.0, most), most)); true }
    fn row(&self, l: LPARAM) -> Option<usize> {
        let (x, y) = win::spot(l, self.scale);
        let mut at = EDGE + PAD - self.off;
        if y < EDGE + PAD || y > self.surface.h as f32 / self.scale - EDGE - PAD || x < EDGE + PAD || x > self.surface.w as f32 / self.scale - EDGE - PAD { return None; }
        self.items.iter().position(|i| { let hit = y >= at && y < at + tall(i, self.row); at += tall(i, self.row); hit && i.can() })
    }
    fn go(&mut self, by: isize) {
        let n = self.items.len() as isize;
        let mut at = self.at.map_or(if by > 0 { -1 } else { n }, |a| a as isize);
        for _ in 0..n { at = (at + by).rem_euclid(n); if self.items[at as usize].can() { self.at = Some(at as usize); break; } }
        if let Some(n) = self.at { let y: f32 = self.items[..n].iter().map(|i| tall(i, self.row)).sum(); let room = self.surface.h as f32 / self.scale - 2.0 * (EDGE + PAD); self.off = self.off.clamp((y + tall(&self.items[n], self.row) - room).max(0.0), y.max(0.0)).min(self.most); }
        self.paint();
    }
    fn choose(&mut self) {
        // Checkboxes and sliders keep the menu open
        if let Some(n) = self.at && let Some((l, _)) = &self.items[n].live { let l = *l; if let Live::Tick(on) = l { self.set(n, Live::Tick(!on)); }
            return;
        }
        let act = self.at.and_then(|n| self.items.get_mut(n)).and_then(|i| i.act.take());
        win::hide(self.me);
        win::post(self.me, WM_CLOSE, 0, 0);
        if let Some(a) = act { a(); }
    }
}
impl View for Menu {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_SIZE if super::asked() => self.paint(),
            WM_MOUSEMOVE if w.0 & 1 == 0 && self.drag.is_some() => { self.drag = None; self.paint(); }
            WM_MOUSEMOVE => { if let Some(n) = self.drag { self.pull(n, l); return DONE; } let at = self.row(l); if at != self.at { self.at = at; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => if self.drag.is_none() { self.at = None; self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if let Some(n) = self.row(l) && matches!(self.items[n].live, Some((Live::Slide(..), _))) { (self.at, self.drag) = (Some(n), Some(n)); unsafe { SetCapture(self.me); } self.pull(n, l); },
            WM_LBUTTONUP if self.drag.is_some() => { self.drag = None; unsafe { let _ = ReleaseCapture(); } }
            WM_MOUSEWHEEL => if !self.step(win::wheel(w) * 5.0) && self.most > 0.0 { self.off = (self.off - win::wheel(w) * 3.0 * self.row).clamp(0.0, self.most); self.at = None; self.paint(); },
            WM_LBUTTONUP | WM_RBUTTONUP => { self.at = self.row(l); if self.at.is_some() { self.choose(); } }
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => win::post(self.me, WM_CLOSE, 0, 0), VK_DOWN | VK_TAB => self.go(1), VK_UP => self.go(-1), VK_LEFT => { self.step(-5.0); } VK_RIGHT => { self.step(5.0); } VK_RETURN | VK_SPACE => self.choose(), _ => return None },
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 { win::post(self.me, WM_CLOSE, 0, 0); } return None; }
            WM_DESTROY => {
                super::hang::tell(self.me, None);
                if let Some(d) = self.done.take() { d(); }
                if OPEN.get() == self.me.0 as isize { OPEN.set(0); win::post(super::sh(|s| s.dock), REDRAW, 0, 0); }
                return None;
            }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.row(l).is_some()) }
    fn frame(&mut self) -> bool { self.paint(); self.shown.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    #[test]
    fn ticks_and_the_volume_stay() {
        crate::monkey::apart("ticks");
        let said: Rc<RefCell<Vec<String>>> = Default::default();
        let say = |what: &str| { let (s, w) = (said.clone(), what.to_string()); move |l: Live| s.borrow_mut().push(format!("{w} {l:?}")) };
        let (a, b) = (said.clone(), said.clone());
        let l = vec![
            Item { text: "Volume".into(), key: "v".into(), live: Some((Live::Slide(100.0, 200.0), Box::new(say("v")))), ..Default::default() }, line(),
            Item { text: "Mute".into(), key: "m".into(), live: Some((Live::Tick(false), Box::new(say("m")))), ..Default::default() },
            item("", "Profile", move || a.borrow_mut().push("profile".into())),
        ];
        show_until(l, POINT { x: 300, y: 300 }, false, Some(Box::new(move || b.borrow_mut().push("gone".into()))));
        let h = HWND(OPEN.get() as _);
        let scale = with(h, |m| m.scale);
        let send = |k: u32, x: f32, y: f32| unsafe { SendMessageW(h, k, None, Some(LPARAM(((x * scale) as isize) | ((y * scale) as isize) << 16))); };
        let held = |x: f32, y: f32| unsafe { SendMessageW(h, WM_MOUSEMOVE, Some(WPARAM(1)), Some(LPARAM(((x * scale) as isize) | ((y * scale) as isize) << 16))); };
        let (wide, top) = (with(h, |m| m.surface.w as f32) / scale, EDGE + PAD);
        let at = |part: f32| EDGE + PAD + 14.0 + (wide - 2.0 * (EDGE + PAD) - 28.0) * part;
        send(WM_LBUTTONDOWN, at(0.25), top + 37.0);
        renew(&[("v".into(), Live::Slide(7.0, 200.0))]);
        assert!(matches!(with(h, |m| m.items[0].live.as_ref().unwrap().0), Live::Slide(v, _) if (v - 50.0).abs() < 2.0), "not taken away while it is pulled");
        held(at(0.51), top + 90.0); send(WM_LBUTTONUP, at(0.51), top + 90.0);
        assert_eq!(said.borrow().last().unwrap(), "v Slide(100.0, 200.0)");
        send(WM_MOUSEMOVE, at(0.5), top + 50.0 + 9.0 + 10.0); send(WM_LBUTTONUP, at(0.5), top + 50.0 + 9.0 + 10.0);
        assert_eq!(said.borrow().last().unwrap(), "m Tick(true)");
        renew(&[("m".into(), Live::Tick(false))]);
        assert_eq!(with(h, |m| m.items[2].live.as_ref().unwrap().0), Live::Tick(false), "Discord did not allow it");
        assert!(is_open());
        send(WM_LBUTTONUP, at(0.5), top + 50.0 + 9.0 + 34.0 + 10.0);
        crate::monkey::pump(60);
        assert!(!is_open() && said.borrow().ends_with(&["profile".into(), "gone".into()]), "{:?}", said.borrow());
    }
    /// What Narrator hears: each line, where it stands, and that it can be pressed
    #[test]
    fn can_be_read_aloud() {
        crate::monkey::apart("menualoud");
        show(vec![item("", "Open", || {}), line(), item("", "Close window", || {})], POINT { x: 300, y: 300 }, false);
        let h = HWND(OPEN.get() as _);
        for _ in 0..200 { crate::monkey::pump(3); if !win::find(h).unwrap().borrow_mut().frame() { break; } }
        let (texts, _) = crate::ui::draw::heard(|| unsafe { SendMessageW(h, WM_SIZE, None, None); });
        let k = win::scale(h);
        assert_eq!(texts.iter().map(|t| t.2.as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>(), ["Open", "Close window"]);
        for t in texts.iter().filter(|t| !t.2.is_empty()) { let at = LPARAM((((t.0.x + 5.0) * k) as isize) | (((t.0.y + t.0.h / 2.0) * k) as isize) << 16); assert!(win::find(h).unwrap().borrow().cursor(at) == IDC_HAND, "{t:?}"); }
        win::close(h);
    }
    /// Longer than the screen: scrolls by wheel and keys
    #[test]
    fn longer_than_the_screen() {
        crate::monkey::apart("longmenu");
        let said: Rc<RefCell<Vec<usize>>> = Default::default();
        let l = (0..200).map(|n| { let s = said.clone(); item("", n.to_string(), move || s.borrow_mut().push(n)) }).collect();
        show(l, POINT { x: 300, y: 300 }, false);
        let h = HWND(OPEN.get() as _);
        let r = win::rect_of(h);
        let s = win::screen_at(POINT { x: 300, y: 300 });
        assert!(r.bottom - r.top <= s.all.bottom - s.all.top + (2.0 * EDGE * s.scale) as i32);
        unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_UP.0 as usize)), None); }
        with(h, |m| { assert_eq!((m.at, m.off), (Some(199), m.most)); });
        unsafe { SendMessageW(h, WM_MOUSEWHEEL, Some(WPARAM((12000i16 as u16 as usize) << 16)), None); }
        with(h, |m| assert_eq!(m.off, 0.0));
        unsafe { SendMessageW(h, WM_MOUSEWHEEL, Some(WPARAM((-12000i16 as u16 as usize) << 16)), None); }
        let low = with(h, |m| m.surface.h as f32 / m.scale) - EDGE - PAD - 5.0;
        unsafe { SendMessageW(h, WM_LBUTTONUP, None, Some(LPARAM(((60.0 * s.scale) as isize) | ((low * s.scale) as isize) << 16))); }
        assert_eq!(*said.borrow(), [199]);
        crate::monkey::pump(40);
    }
    fn with<T>(h: HWND, f: impl FnOnce(&mut Menu) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Menu) }) }
}
