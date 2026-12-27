//! Lock, sleep, restart and so on as five large signs over the dimmed desktop, with a letter for each.
use super::power;
use crate::ui::{Glide, draw::*, sign, theme, win::{self, DONE, Screen, View}};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const WAYS: [(&str, &str, &str, char); 5] = [("lock", "Lock", sign::LOCK, 'L'), ("sleep", "Sleep", sign::MOON, 'S'), ("leave", "Sign out", sign::LEAVE, 'O'), ("restart", "Restart", sign::RESTART, 'R'), ("off", "Shut down", sign::POWER, 'U')];
struct Page { me: HWND, screen: Screen, surface: Surface, shown: Glide, at: usize, hots: Vec<(Rect, usize)>, going: bool }

pub fn open() {
    let s = win::screen_at(win::pointer());
    let mut style = win::floating("AntiBloat.Power");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.title = "Power";
    let mut surface = Surface::default();
    surface.size(s.all.right - s.all.left, s.all.bottom - s.all.top);
    let Ok((h, v)) = win::open(Page { me: HWND::default(), screen: s, surface, shown: Glide::at(0.0), at: 0, hots: vec![], going: false }, style) else { return };
    let mut p = v.borrow_mut();
    p.me = h;
    p.shown.go(1.0, 200.0);
    p.paint();
    drop(p);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    win::animate(h);
}
impl Page {
    fn paint(&mut self) {
        let (t, k) = (theme(), self.screen.scale);
        let (w, h) = (self.surface.w as f32 / k, self.surface.h as f32 / k);
        let mut hots = vec![];
        self.surface.draw(k, |c| {
            c.clear(Color(0, 0.62));
            let (size, gap) = (112.0f32.min(w / 7.0), 22.0);
            let x = (w - 5.0 * size - 4.0 * gap) / 2.0;
            let y = (h - size) / 2.0 - 20.0;
            for (n, (_, name, s, key)) in WAYS.iter().enumerate() {
                let r = rect(x + n as f32 * (size + gap), y, size, size);
                let on = self.at == n;
                c.round(r, t.corner * 2.0, if on { t.accent } else { t.back.a(0.94) });
                c.glyph(s, r, size * 0.30, if on { t.on_accent } else { t.strong });
                c.text(name, rect(r.x - 10.0, r.bottom() + 12.0, size + 20.0, 22.0), medium(14.0), Color(0xFFFFFF, 1.0), Align::Center);
                c.text(&key.to_string(), rect(r.x, r.bottom() + 33.0, size, 18.0), text(12.0), Color(0xFFFFFF, 0.6), Align::Center);
                hots.push((r, n));
            }
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) { self.surface.show(self.me, self.screen.all.left, self.screen.all.top, self.shown.now()); }
    fn close(&mut self, what: Option<usize>) {
        if self.going { return; }
        self.going = true;
        win::hide(self.me);
        win::post(self.me, WM_CLOSE, 1, 0);
        if let Some(n) = what { power(WAYS[n].0); }
    }
    fn hit(&self, l: LPARAM) -> Option<usize> { let p = win::spot(l, self.screen.scale); self.hots.iter().find(|h| h.0.has(p)).map(|h| h.1) }
}
impl View for Page {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => self.close(None),
                VK_RIGHT | VK_TAB => { self.at = (self.at + 1) % 5; self.paint(); }
                VK_LEFT => { self.at = (self.at + 4) % 5; self.paint(); }
                VK_RETURN => { let n = self.at; self.close(Some(n)) }
                k => if let Some(n) = WAYS.iter().position(|x| x.3 as u16 == k.0) { self.close(Some(n)) } else { return None },
            },
            WM_MOUSEMOVE => if let Some(n) = self.hit(l) && n != self.at { self.at = n; self.paint(); },
            WM_LBUTTONUP => { let n = self.hit(l); self.close(n) }
            WM_RBUTTONUP => self.close(None),
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 { self.close(None); } return None; }
            WM_CLOSE if w.0 == 0 => self.close(None),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn frame(&mut self) -> bool { if self.going { return false; } self.put(); self.shown.moving() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_and_arrows() {
        crate::monkey::apart("goodbye");
        crate::monkey::furnish(true, "dark");
        for k in [VK_ESCAPE, VK_RETURN, VIRTUAL_KEY('R' as u16)] {
            open();
            let h = unsafe { FindWindowW(windows::core::w!("AntiBloat.Power"), None) }.expect("not there");
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0 as usize)), None); }
            { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); let p = unsafe { &mut *(&mut *v as *mut dyn View as *mut Page) }; assert_eq!((p.at, p.hots.len()), (4, 5)); p.shown.jump(1.0); p.paint(); p.surface.save("goodbye.bmp"); }
            unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), None); }
            crate::monkey::pump(30);
            assert!(unsafe { FindWindowW(windows::core::w!("AntiBloat.Power"), None) }.is_err());
        }
    }
}
