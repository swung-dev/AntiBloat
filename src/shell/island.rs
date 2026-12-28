//! Corner island of the Linux template: tray icons, microphone, network, sound, battery. Shown together with the dock.
use super::{REDRAW, SHOW, bar, menu, sh, tray};
use crate::{config::cfg, sys::{audio, kinds, stats::Net, reg::{self, Root}}, ui::{Glide, draw::*, ground::{Material, material}, sign, theme, win::{self, DONE, Screen, View}}};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Arrow, Mic, Net, Sound, Battery, Tray(usize) }
struct Island { me: HWND, screen: Screen, surface: Surface, shown: Glide, more: Glide, open: bool, hover: Option<Hit>, hots: Vec<(Rect, Hit)>, last: String, wide: f32 }

const ROOM: f32 = 24.0; // around everything, for the shadow
const CELL: f32 = 34.0;
const TIP: f32 = 28.0; // the line with the name
const MOST: usize = 5; // icons in one row of the flyout

pub fn open(screen: Screen) -> windows::core::Result<HWND> {
    let (h, v) = win::open(Island { me: HWND::default(), screen, surface: Surface::default(), shown: Glide::at(0.0), more: Glide::at(0.0), open: false, hover: None, hots: vec![], last: String::new(), wide: 0.0 }, win::floating("AntiBloat.Island"))?;
    v.borrow_mut().me = h;
    Ok(h)
}
pub fn busy(h: HWND) -> bool {
    if h.is_invalid() || !win::visible(h) { return false; }
    let (p, r) = (win::pointer(), win::rect_of(h));
    // Transparent parts are click-through
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom && unsafe { WindowFromPoint(p) } == h
}

/// LastUsedTimeStop is 0 while recording
fn mic() -> bool {
    const K: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    let on = |p: &str| reg::read(Root::User, p, "LastUsedTimeStart").is_some_and(|s| s.data.iter().any(|b| *b != 0)) && reg::read(Root::User, p, "LastUsedTimeStop").is_some_and(|s| s.data.iter().all(|b| *b == 0));
    reg::keys(Root::User, K).iter().filter(|k| *k != "NonPackaged").any(|k| on(&format!("{K}\\{k}"))) || reg::keys(Root::User, &format!("{K}\\NonPackaged")).iter().any(|k| on(&format!("{K}\\NonPackaged\\{k}")))
}

impl Island {
    fn high(&self) -> f32 { super::dock::plain() }
    fn state(&self) -> String { let l = tray::list(); sh(|s| format!("{:?}{:?}{:?}{:?}{}", s.net, s.battery, s.volume.map(|v| ((v.0 * 3.0) as i32, v.1)), self.hover, l.iter().map(|n| (tray::kind(&s.tray[*n]), s.tray[*n].image.as_ref().map_or(0, |i| std::rc::Rc::as_ptr(i) as usize))).map(|x| format!("{x:?}")).collect::<String>())) }
    fn paint(&mut self) {
        let (t, sc, h) = (theme().for_bar(), self.screen.scale, self.high());
        let icons = tray::list();
        let (battery, net, volume, mic) = (sh(|s| s.battery), sh(|s| s.net), sh(|s| s.volume), mic());
        let mut cells: Vec<(Hit, f32)> = vec![];
        if !icons.is_empty() { cells.push((Hit::Arrow, 36.0)); }
        if mic { cells.push((Hit::Mic, 32.0)); }
        cells.extend([(Hit::Net, 34.0), (Hit::Sound, 34.0)]);
        if battery.is_some() { cells.push((Hit::Battery, 34.0)); }
        let w = cells.iter().map(|c| c.1).sum::<f32>() + 8.0;
        let mut groups: Vec<(usize, Vec<usize>)> = vec![];
        for n in icons.iter() { let k = sh(|s| tray::kind(&s.tray[*n])); match groups.last_mut() { Some(g) if g.0 == k => g.1.push(*n), _ => groups.push((k, vec![*n])) } }
        let head = if groups.len() > 1 { 22.0 } else { 0.0 };
        let cols = groups.iter().map(|g| g.1.len()).max().unwrap_or(1).clamp(if head > 0.0 { 4 } else { 1 }, MOST);
        let (fw, fh) = (cols as f32 * CELL + 12.0, groups.iter().map(|g| g.1.len().div_ceil(cols) as f32 * CELL + head).sum::<f32>() + 12.0 + TIP);
        let tip = self.hover.and_then(|h| if let Hit::Tray(n) = h { sh(|s| s.tray.get(n).map(|i| if i.tip.trim().is_empty() { crate::sys::apps::name_of(&i.exe) } else { i.tip.lines().next().unwrap_or("").to_string() })) } else { None }).unwrap_or_default();
        let fw = fw.max(w - 8.0);
        self.wide = w.max(fw + 8.0) + 2.0 * ROOM;
        let top = ROOM + fh + 10.0; // where the island begins, below the place of the flyout
        self.surface.size((self.wide * sc) as i32, ((top + h + ROOM) * sc) as i32);
        let hover = self.hover;
        let mut hots = vec![];
        let more = self.more.now();
        self.surface.at.set(Some(self.stands()));
        self.surface.draw(sc, |c| {
            let all = rect(self.wide - ROOM - w, top, w, h);
            t.base(c, all, cfg().num("dock_float"), true);
            let mut x = all.x + 4.0;
            for (id, cw) in &cells {
                let r = rect(x, all.y, *cw, h);
                let k = t.give(hover == Some(*id));
                if hover == Some(*id) { let k = (cw - 2.0).min(h - 8.0); c.round(rect(x + (cw - k) / 2.0, all.y + (h - k) / 2.0, k, k), t.corner.min(9.0), t.over()); }
                match id {
                    Hit::Arrow => c.glyph(if self.open { sign::DOWN } else { sign::UP }, r, 12.0 * k, t.strong),
                    Hit::Mic => c.glyph("\u{E720}", r, 15.5 * k, t.ash),
                    Hit::Net => c.glyph(bar::net_sign(net), r, 15.5 * k, t.strong),
                    Hit::Sound => c.glyph(bar::sound_sign(volume), r, 15.5 * k, t.strong),
                    Hit::Battery => if let Some((p, plugged)) = battery { let s = char::from_u32((if plugged { sign::CHARGING } else { sign::BATTERY }) + p as u32 / 10).unwrap_or(' ').to_string(); c.glyph(&s, r, 17.0 * k, if p <= 15 && !plugged { t.bad } else { t.strong }); },
                    Hit::Tray(_) => {}
                }
                hots.push((r, *id));
                if hover == Some(*id) && more < 0.01 {
                    let name = match id {
                        Hit::Arrow => "Hidden icons".to_string(), Hit::Mic => "Microphone in use".into(), Hit::Tray(_) => String::new(),
                        Hit::Net => match net { Some(Net::Wifi) => "Wi-Fi", Some(Net::None) => "Not connected", _ => "Ethernet" }.into(),
                        Hit::Sound => volume.map_or("Sound".into(), |(v, mute)| if mute { "Muted".to_string() } else { format!("Volume {}", bar::percent(v)) }),
                        Hit::Battery => battery.map_or(String::new(), |(p, plugged)| format!("Battery {p}%{}", if plugged { ", charging" } else { "" })),
                    };
                    super::dock::chip(c, &name, x + cw / 2.0, all.y - 8.0, all.right() - 6.0, 1.0);
                }
                x += cw;
            }
            if more > 0.01 && !icons.is_empty() {
                c.fade.set(more);
                let up = (1.0 - more) * 10.0;
                let b = rect((all.x + 20.0 - fw / 2.0).clamp(ROOM, self.wide - ROOM - 8.0 - fw), ROOM + up, fw, fh);
                // Icons and names need a ground, also when everything else is clear
                if material() == Material::Clear { t.ground(c, b, t.corner * 1.36); c.edge(b, t.corner * 1.36, t.line, 1.0); } else { t.island(c, b); }
                // The way up from the arrow belongs to it, or it would close on the way
                let from = b.bottom() - t.corner * 1.36;
                c.fill(rect(b.x, from, b.w, all.y - from + 1.0), TOUCH);
                let mut y = b.y + 6.0;
                for (k, l) in &groups {
                    if head > 0.0 { c.text(kinds::KINDS[*k].1, rect(b.x + 16.0, y + 4.0, fw - 24.0, 18.0), medium(11.0), t.ash, Align::Left); y += head; }
                    for (i, n) in l.iter().enumerate() {
                    let r = rect(b.x + 6.0 + (i % cols) as f32 * CELL, y + (i / cols) as f32 * CELL, CELL, CELL);
                    if hover == Some(Hit::Tray(*n)) { c.round(r.inset(2.0), t.corner.min(10.0), t.over()); }
                    if let Some(p) = sh(|s| s.tray.get(*n).and_then(|i| i.image.clone())) { { let k = if hover == Some(Hit::Tray(*n)) { 18.0 * t.give(true) } else { 16.0 }; c.image(&p, rect(r.x + (CELL - k) / 2.0, r.y + (CELL - k) / 2.0, k, k), 0.0, 1.0); } }
                    if self.open { hots.push((r, Hit::Tray(*n))); }
                    }
                    y += l.len().div_ceil(cols) as f32 * CELL;
                }
                c.fill(rect(b.x + 12.0, b.bottom() - TIP, fw - 24.0, 1.0), t.line);
                c.text(if tip.is_empty() { "Point at an icon" } else { &tip }, rect(b.x + 14.0, b.bottom() - TIP + 1.0, fw - 28.0, TIP - 2.0), text(11.5), if tip.is_empty() { t.ash } else { t.strong }, Align::Left);
                c.fade.set(1.0);
            }
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) {
        let (p, sc) = (self.shown.now(), self.screen.scale);
        let float = cfg().num("dock_float");
        let below = ((self.high() + float + 6.0) * sc * (1.0 - p)) as i32;
        let at = self.stands();
        self.surface.show(self.me, at.x, at.y + below, (p * 1.6).min(1.0));
    }
    /// On top of the bar, if that is at the bottom
    fn stands(&self) -> POINT { let (s, sc, float) = (self.screen.all, self.screen.scale, cfg().num("dock_float")); let bar = if cfg().on("bar") && cfg().get("bar_edge") == "bottom" { cfg().num("bar_height") } else { 0.0 }; POINT { x: s.right - self.surface.w + ((ROOM - if float > 0.0 { 8.0 } else { 0.0 }) * sc) as i32, y: s.bottom - self.surface.h + ((ROOM - float - bar) * sc) as i32 } }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let p = win::spot(l, self.screen.scale); self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    fn fold(&mut self, open: bool) { if open != self.open { self.open = open; self.more.slide(open as i32 as f32, 360.0); win::animate(self.me); } }
}

impl View for Island {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            SHOW => {
                let out = w.0 == 1;
                if out { self.last = self.state(); self.paint(); unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); } win::place(self.me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE); } else { self.fold(false); }
                self.shown.slide(out as i32 as f32, if out { 440.0 } else { 320.0 });
                win::animate(self.me);
            }
            REDRAW => if self.shown.to > 0.0 { let s = self.state(); if s != self.last { self.last = s; self.paint(); } },
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => { let h = self.hit(l); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); win::post(sh(|s| s.dock), SHOW, 0, 0); }
            WM_LBUTTONDBLCLK => if let Some(Hit::Tray(n)) = self.hit(l) { tray::click(n, m, win::pointer()); },
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => match self.hit(l) {
                Some(Hit::Tray(n)) if m == WM_RBUTTONUP && win::held(VK_SHIFT) => tray::arrange(n, win::pointer()),
                Some(Hit::Tray(n)) => { tray::click(n, m, win::pointer()); if m == WM_LBUTTONUP { self.fold(false); } }
                Some(Hit::Arrow) if m == WM_LBUTTONUP => self.fold(!self.open),
                Some(Hit::Arrow) if m == WM_RBUTTONUP && !tray::put_away().is_empty() => menu::show(vec![menu::item(sign::RESTART, "Show hidden icons again", || { let l = tray::put_away(); crate::config::change(|c| c.kinds.retain(|k, _| !l.contains(k))); win::post(sh(|s| s.island), REDRAW, 0, 0); })], win::pointer(), true),
                Some(Hit::Mic) => crate::sys::start("ms-settings:privacy-microphone", ""),
                // Quick settings
                Some(Hit::Net | Hit::Sound | Hit::Battery) if m == WM_LBUTTONUP => win::keys(&[(VK_LWIN, false), (VK_A, false), (VK_A, true), (VK_LWIN, true)]),
                _ if m == WM_RBUTTONUP => bar::settings_menu(win::pointer(), true),
                _ => {}
            },
            WM_MOUSEWHEEL => { let v = audio::level().map_or(0.0, |v| v.0) + win::wheel(w) * 0.04; audio::set(v); sh(|s| s.volume = audio::level()); self.paint(); }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool {
        if self.more.moving() || self.surface.w == 0 { self.paint(); } else { self.put(); }
        if self.shown.to == 0.0 && !self.shown.moving() { win::hide(self.me); self.surface.free(); return false; }
        if !self.shown.moving() && !self.more.moving() { self.paint(); return false; }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Windows passes clicks through pixels that are fully transparent, and between the signs of the corner nothing was drawn with "Clear"
    #[test]
    fn takes_clicks_in_every_material() {
        crate::monkey::apart("islandclicks");
        for material in ["solid", "frost", "clear", "paper"] { for float in ["0", "8"] {
            let s = crate::monkey::furnish(true, "dark");
            for (k, v) in [("material", material), ("dock_float", float)] { crate::config::set_for_test(k, v); }
            sh(|s| (s.volume, s.battery) = (Some((0.6, false)), Some((70, false))));
            let (_, v) = win::open(Island { me: HWND::default(), screen: s, surface: Surface::default(), shown: Glide::at(1.0), more: Glide::at(0.0), open: false, hover: None, hots: vec![], last: String::new(), wide: 0.0 }, win::floating("AntiBloat.Test")).unwrap();
            let mut v = v.borrow_mut();
            sh(|s| s.tray = tray::some());
            v.paint();
            let whole = |v: &Island, what: &str| for (r, h) in &v.hots { assert_eq!(v.surface.holes(s.scale, r.inset(5.0)), 0, "{material}, {float}, {what}: {h:?}"); };
            assert!(v.hots.iter().any(|h| h.1 == Hit::Arrow && h.0.w >= 34.0));
            whole(&v, "closed");
            (v.open, v.more) = (true, Glide::at(1.0));
            v.paint();
            whole(&v, "open");
            v.surface.save(&format!("island-open-{material}-{float}.bmp"));
            // The way from the arrow up to the icons
            let (a, l) = (v.hots.iter().find(|h| h.1 == Hit::Arrow).unwrap().0, v.hots.iter().filter(|h| matches!(h.1, Hit::Tray(_))).map(|h| h.0.bottom()).fold(0.0, f32::max));
            assert_eq!(v.surface.holes(s.scale, rect(a.x + 8.0, l, a.w - 16.0, a.y - l)), 0, "{material}, {float}: a hole on the way to the icons");
        } }
    }
    #[test]
    fn island_is_drawn() {
        crate::monkey::apart("island");
        for theme in ["dark", "light"] {
            let s = crate::monkey::furnish(true, theme);
            sh(|s| (s.volume, s.battery) = (Some((0.6, false)), Some((70, false))));
            let (_, v) = win::open(Island { me: HWND::default(), screen: s, surface: Surface::default(), shown: Glide::at(1.0), more: Glide::at(1.0), open: true, hover: Some(Hit::Sound), hots: vec![], last: String::new(), wide: 0.0 }, win::floating("AntiBloat.Test")).unwrap();
            let mut v = v.borrow_mut();
            sh(|s| s.tray = tray::some());
            v.paint();
            v.surface.save(&format!("island-{theme}.bmp"));
            assert!(v.hots.iter().filter(|h| matches!(h.1, Hit::Tray(_))).count() == 7);
            for (n, h, open) in [("arrow", Hit::Arrow, false), ("net", Hit::Net, false), ("sound", Hit::Sound, false), ("battery", Hit::Battery, false), ("tray", Hit::Tray(3), true)] { (v.hover, v.open, v.more) = (Some(h), open, Glide::at(open as i32 as f32)); v.paint(); v.surface.save(&format!("hover-{theme}-{n}.bmp")); }
        }
    }
}
