//! Quick note popup. Notes are prepended to one text file.
use super::{bar, live};
use crate::{config, sys, ui::{draw::*, sign, theme, win::{self, DONE, View}}};
use std::{cell::Cell, path::{Path, PathBuf}};
use windows::{Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{Controls::{EM_SETCUEBANNER, EM_SETMARGINS, SetWindowTheme}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::{HSTRING, w}};

pub fn file() -> PathBuf { if crate::DRY { std::env::temp_dir().join(format!("hyper-notes-{}.txt", std::process::id())) } else { config::home().join("Quick notes.txt") } }
const LINE: &str = "----------------------------------------";
/// Prepends, using a temp file and rename
fn put(f: &Path, when: &str, text: &str) -> std::io::Result<()> {
    let old = match std::fs::read(f) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![], Err(e) => return Err(e) };
    let mut new = format!("{when}\r\n{}\r\n{LINE}\r\n", text.trim_end().replace("\r\n", "\n").replace('\n', "\r\n")).into_bytes();
    new.extend(old.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&old));
    if let Some(d) = f.parent() { std::fs::create_dir_all(d)?; }
    config::write_whole(f, &new)
}
/// Without its date. The file is only read when it has changed, because the wallpaper asks for this every few seconds.
pub fn newest() -> String {
    if super::postcard::drawing() { return "Call Sam about Friday\nCoffee, bread, limes".into(); }
    thread_local!(static KNOWN: std::cell::RefCell<(Option<(std::time::SystemTime, u64)>, String)> = const { std::cell::RefCell::new((None, String::new())) });
    let is = std::fs::metadata(file()).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
    KNOWN.with_borrow_mut(|k| {
        if k.0 != is || is.is_none() { *k = (is, std::fs::read_to_string(file()).map(|t| t.lines().skip(1).take_while(|l| *l != LINE).take(12).collect::<Vec<_>>().join("\n")).unwrap_or_default()); }
        k.1.clone()
    })
}
pub fn keep(text: &str) {
    if text.trim().is_empty() { return; }
    match put(&file(), &format!("{}, {}", bar::date_text(w!("d MMMM yyyy")), bar::time_text(false)), text) {
        Ok(()) => live::say(live::News { rank: 3, sign: "\u{E70B}", text: "Note kept".into(), ms: 2500, part: None, ink: live::Ink::Good, act: Some(std::rc::Rc::new(all)) }),
        Err(e) => { crate::log(&format!("note: {e}")); let there = crate::ui::field::copy(HWND::default(), text); live::say(live::News { rank: 1, sign: "\u{E70B}", text: if there { "The note could not be written. It is in the clipboard" } else { "The note could not be kept" }.into(), ms: 8000, part: None, ink: live::Ink::Bad, act: None }) }
    }
    super::widgets::tell();
}
pub fn all() { if !file().exists() { let _ = std::fs::write(file(), ""); } sys::ourselves(&format!("--edit \"{}\"", file().display())); }

thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });
/// Hyper or Windows ends: what is written is kept
pub fn end() { let h = HWND(OPEN.get() as _); if !h.is_invalid() { unsafe { SendMessageW(h, WM_CLOSE, None, None); } } }
const W: f32 = 380.0;
const H: f32 = 236.0;
const HEAD: f32 = 38.0;
struct Jot { me: HWND, edit: HWND, scale: f32, surface: Surface, brush: HBRUSH, font: HFONT, hover: Option<bool> }
pub fn toggle() {
    let h = HWND(OPEN.get() as _);
    if !h.is_invalid() { return win::post(h, WM_CLOSE, 0, 0); }
    let s = win::screen_at(win::pointer());
    let k = s.scale;
    let low = config::cfg().get("bar_edge") == "bottom";
    let (w, hh) = ((W * k) as i32, (H * k) as i32);
    let x = (s.all.left + s.all.right - w) / 2;
    let gap = ((config::cfg().num("bar_height") + 10.0) * k) as i32;
    let y = if low { s.all.bottom - gap - hh } else { s.all.top + gap };
    let mut style = win::floating("Hyper.Note");
    style.title = "Quick note";
    style.style = WS_POPUP | WS_CLIPCHILDREN;
    style.ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.rect = RECT { left: x, top: y, right: x + w, bottom: y + hh };
    let Ok((h, v)) = win::open(Jot { me: HWND::default(), edit: HWND::default(), scale: k, surface: Surface::default(), brush: HBRUSH::default(), font: HFONT::default(), hover: None }, style) else { return };
    OPEN.set(h.0 as isize);
    let t = theme();
    let ink = |c: Color| { let v = c.0; COLORREF((v >> 16 & 0xFF) | (v & 0xFF00) | (v & 0xFF) << 16) };
    let edit = unsafe {
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let line = ink(t.back.mix(t.strong, 0.14));
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &line as *const _ as _, 4);
        // A native EDIT control, for IME and screen reader support
        let p = (14.0 * k) as i32;
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32), p, (HEAD * k) as i32, w - p - (4.0 * k) as i32, hh - ((HEAD + 10.0) * k) as i32, Some(h), None, GetModuleHandleW(None).ok().map(|m| m.into()), None).unwrap_or_default()
    };
    {
        let mut v = v.borrow_mut();
        (v.me, v.edit) = (h, edit);
        unsafe {
            v.brush = CreateSolidBrush(ink(t.back.a(1.0)));
            v.font = CreateFontW(-(15.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &HSTRING::from("Segoe UI"));
        }
        v.paint();
    }
    let font = v.borrow().font;
    unsafe {
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        SendMessageW(edit, EM_SETMARGINS, Some(WPARAM(3)), Some(LPARAM(0)));
        let cue = HSTRING::from("Write. Esc keeps it");
        SendMessageW(edit, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
        if t.dark { let _ = SetWindowTheme(edit, w!("DarkMode_Explorer"), None); }
        let _ = ShowWindow(h, SW_SHOWNA);
    }
    win::focus(h);
    unsafe { let _ = SetFocus(Some(edit)); }
}
/// Escape and Ctrl + Enter. `true`: handled.
pub fn key(m: &MSG) -> bool {
    if m.message != WM_KEYDOWN || OPEN.get() == 0 || unsafe { GetParent(m.hwnd) }.unwrap_or_default().0 as isize != OPEN.get() { return false; }
    let done = m.wParam.0 as u16 == VK_ESCAPE.0 || m.wParam.0 as u16 == VK_RETURN.0 && win::held(VK_CONTROL);
    if m.wParam.0 as u16 == VK_A.0 && win::held(VK_CONTROL) { unsafe { SendMessageW(m.hwnd, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); } return true; }
    if done { win::post(HWND(OPEN.get() as _), WM_CLOSE, 0, 0); }
    done
}
impl Jot {
    fn paint(&mut self) {
        let t = theme();
        self.surface.size((W * self.scale) as i32, (H * self.scale) as i32);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            c.glyph("\u{E70B}", rect(8.0, 0.0, 34.0, HEAD), 13.5, t.ash);
            c.text("Quick note", rect(42.0, 0.0, 200.0, HEAD), medium(13.0), t.strong, Align::Left);
            for (all, x, s) in [(true, W - 72.0, "\u{E8A7}"), (false, W - 38.0, sign::CLOSE)] { let r = rect(x, 4.0, 30.0, 30.0); if self.hover == Some(all) { c.round(r, 8.0, t.over()); } c.glyph(s, r, if all { 13.0 } else { 10.0 }, t.ash); }
        });
        if !self.me.is_invalid() { unsafe { let _ = InvalidateRect(Some(self.me), None, false); } }
    }
    fn hit(&self, l: LPARAM) -> Option<bool> { let (x, y) = win::spot(l, self.scale); if !(4.0..34.0).contains(&y) { None } else if x >= W - 38.0 { Some(false) } else if x >= W - 72.0 { Some(true) } else { None } }
}
impl View for Jot {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_CTLCOLOREDIT => unsafe { let t = theme(); let c = |c: Color| COLORREF((c.0 >> 16 & 0xFF) | (c.0 & 0xFF00) | (c.0 & 0xFF) << 16); let dc = HDC(w.0 as _); SetTextColor(dc, c(t.strong)); SetBkColor(dc, c(t.back)); return Some(LRESULT(self.brush.0 as isize)); },
            WM_SETFOCUS => unsafe { let e = self.edit; if !e.is_invalid() { let _ = SetFocus(Some(e)); } },
            WM_MOUSEMOVE => { let h = self.hit(l); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN if self.hit(l).is_none() => unsafe { let _ = ReleaseCapture(); win::post(self.me, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0); },
            WM_LBUTTONUP => { let all = self.hit(l)?; win::post(self.me, WM_CLOSE, all as usize, 0); }
            WM_CLOSE => {
                let mut b = vec![0u16; unsafe { GetWindowTextLengthW(self.edit) }.max(0) as usize + 1];
                let n = unsafe { GetWindowTextW(self.edit, &mut b) }.max(0) as usize;
                keep(&String::from_utf16_lossy(&b[..n]));
                if w.0 == 1 { all(); }
                return None;
            }
            WM_DESTROY => { unsafe { let _ = DeleteObject(self.brush.into()); let _ = DeleteObject(self.font.into()); } OPEN.set(0); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_newest_stands_first() {
        crate::monkey::apart("jot");
        let _ = std::fs::remove_file(file());
        put(&file(), "1 January, 9:00", "buy milk\nand bread\n\n").unwrap();
        put(&file(), "2 January, 9:00", "call the bank").unwrap();
        assert_eq!(newest(), "call the bank");
        let t = std::fs::read_to_string(file()).unwrap();
        assert!(t.contains("1 January, 9:00\r\nbuy milk\r\nand bread\r\n----"), "{t}");
        toggle();
        let h = HWND(OPEN.get() as _);
        let e = unsafe { GetWindow(h, GW_CHILD) }.unwrap();
        unsafe { let _ = SetWindowTextW(e, w!("from the sheet")); }
        let k = |v: VIRTUAL_KEY, to: HWND| MSG { hwnd: to, message: WM_KEYDOWN, wParam: WPARAM(v.0 as usize), ..Default::default() };
        assert!(!key(&k(VK_ESCAPE, h)) && !key(&k(VK_B, e)) && key(&k(VK_ESCAPE, e)));
        crate::monkey::pump(60);
        assert_eq!((OPEN.get(), newest().as_str()), (0, "from the sheet"));
        // Hyper ends while the sheet is open
        toggle();
        let e = unsafe { GetWindow(HWND(OPEN.get() as _), GW_CHILD) }.unwrap();
        unsafe { let _ = SetWindowTextW(e, w!("not finished")); }
        end();
        assert_eq!((OPEN.get(), newest().as_str()), (0, "not finished"));
        std::fs::remove_file(file()).unwrap();
    }
}
