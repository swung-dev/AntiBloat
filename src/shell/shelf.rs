//! The shelf: files dropped on the bar wait there until they are dragged on. It keeps where they are, not copies of them.
use super::menu::{self, item, line};
use crate::{files::ops, sys, ui::{Glide, draw::*, sign, theme, win::{self, DONE, View}}};
use std::{cell::{Cell, RefCell}, path::{Path, PathBuf}};
use windows::{Win32::{Foundation::*, System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}, core::{Ref, implement}};

thread_local! { static LIST: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) }; static OPEN: Cell<isize> = const { Cell::new(0) }; /** Since when files are held over the bar. */ static SINCE: Cell<Option<std::time::Instant>> = const { Cell::new(None) }; static ABLE: Cell<bool> = const { Cell::new(false) }; }
const W: f32 = 300.0;
const EDGE: f32 = 24.0;
const ROW: f32 = 32.0;
const MOST: usize = 9;

pub fn count() -> usize { LIST.with_borrow(|l| l.len()) }
fn add(new: Vec<PathBuf>) { LIST.with_borrow_mut(|l| for p in new { l.retain(|x| *x != p); l.push(p); }); super::tell_all(super::REDRAW); if let Some(v) = win::find(HWND(OPEN.get() as _)) && let Ok(mut v) = v.try_borrow_mut() { v.message(super::REDRAW, WPARAM(0), LPARAM(0)); } }

/// Files of something that is dragged.
fn files(d: &IDataObject) -> Vec<PathBuf> {
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    unsafe {
        let Ok(mut m) = d.GetData(&f) else { return vec![] };
        let h = HDROP(m.u.hGlobal.0);
        let l = (0..DragQueryFileW(h, u32::MAX, None).min(500)).map(|i| { let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1]; let n = DragQueryFileW(h, i, Some(&mut b)) as usize; PathBuf::from(String::from_utf16_lossy(&b[..n])) }).collect();
        ReleaseStgMedium(&mut m);
        l
    }
}
/// The bar takes files. Over it the shelf opens, a moment later, so that nobody meets it by accident.
#[implement(IDropTarget)]
struct Take { bar: isize }
impl IDropTarget_Impl for Take_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> { ABLE.set(d.as_ref().is_some_and(|d| !files(d).is_empty())); SINCE.set(Some(std::time::Instant::now())); unsafe { *effect = if ABLE.get() { DROPEFFECT_LINK | DROPEFFECT_COPY } else { DROPEFFECT_NONE }; } Ok(()) }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { *effect = if !ABLE.get() { DROPEFFECT_NONE } else if (*effect).0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else { DROPEFFECT_COPY }; }
        if ABLE.get() && OPEN.get() == 0 && SINCE.get().is_some_and(|t| t.elapsed().as_millis() > 150) { let r = win::rect_of(HWND(self.bar as _)); open(POINT { x: p.x, y: r.bottom }, false); }
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> { SINCE.set(None); Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> { if let Some(d) = d.as_ref() { add(files(d)); } unsafe { *effect = if (*effect).0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else { DROPEFFECT_COPY }; } Ok(()) }
}
/// For a window that takes files onto the shelf.
pub fn accept(h: HWND, on: bool) { if crate::DRY { return; } unsafe { let _ = RevokeDragDrop(h); if on { let t: IDropTarget = Take { bar: h.0 as isize }.into(); let _ = RegisterDragDrop(h, &t); } } }

struct Shelf { me: HWND, scale: f32, x: i32, y: i32, surface: Surface, shown: Glide, hover: Option<usize>, press: Option<(usize, (f32, f32))>, going: bool, hots: Vec<(Rect, usize)> }
/// Numbers above the files: all of them at once, and the menu.
const ALL: usize = 1000;
const MORE: usize = 1001;
/// `keys`: it takes the keyboard, and goes when it loses it.
pub fn open(under: POINT, keys: bool) {
    let h = HWND(OPEN.get() as _);
    if !h.is_invalid() { return win::post(h, WM_CLOSE, 0, 0); }
    let s = win::screen_at(under);
    let mut style = win::floating("AntiBloat.Shelf");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | if keys { WINDOW_EX_STYLE(0) } else { WS_EX_NOACTIVATE };
    let w = ((W + 2.0 * EDGE) * s.scale) as i32;
    let edge = (EDGE * s.scale) as i32;
    let v = Shelf { me: HWND::default(), scale: s.scale, x: (under.x - w / 2).clamp(s.all.left - edge + 8, s.all.right - w + edge - 8), y: under.y - edge + (6.0 * s.scale) as i32, surface: Surface::default(), shown: Glide::at(0.0), hover: None, press: None, going: false, hots: vec![] };
    let Ok((h, v)) = win::open(v, style) else { return };
    OPEN.set(h.0 as isize);
    let mut v = v.borrow_mut();
    v.me = h;
    v.shown.go(1.0, 180.0);
    v.paint();
    drop(v);
    accept(h, true);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    if keys { win::focus(h); }
    win::animate(h);
}
impl Shelf {
    fn paint(&mut self) {
        let l = LIST.with_borrow(|l| l.clone());
        let t = theme();
        let rows = l.len().clamp(1, MOST);
        let h = 44.0 + rows as f32 * ROW + 10.0;
        self.surface.size(((W + 2.0 * EDGE) * self.scale) as i32, ((h + 2.0 * EDGE) * self.scale) as i32);
        self.surface.at.set(Some(POINT { x: self.x, y: self.y }));
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            let all = rect(EDGE, EDGE, W, h);
            c.shadow(all, t.corner, 16.0, t.shade(0.5));
            t.ground(c, all, t.corner);
            t.edge(c, all, t.corner);
            let head = rect(all.x + 8.0, all.y + 6.0, W - 16.0 - 34.0, 32.0);
            if self.hover == Some(ALL) && !l.is_empty() { c.round(head, t.corner.min(8.0), t.fold); }
            c.glyph("\u{E8F1}", rect(head.x, head.y, 32.0, 32.0), 14.0, t.ash);
            c.text(&match l.len() { 0 => "Shelf".to_string(), 1 => "1 file waits here".into(), n => format!("{n} files. Drag here for all") }, rect(head.x + 34.0, head.y, head.w - 38.0, 32.0), medium(12.5), t.strong, Align::Left);
            hots.push((head, ALL));
            let m = rect(all.right() - 42.0, all.y + 6.0, 32.0, 32.0);
            if self.hover == Some(MORE) { c.round(m, t.corner.min(8.0), t.over()); }
            c.glyph("\u{E712}", m, 14.0, t.ash);
            hots.push((m, MORE));
            if l.is_empty() { c.text("Drop files here and take them somewhere else", rect(all.x, all.y + 44.0, W, ROW), text(12.0), t.ash, Align::Center); }
            for (n, p) in l.iter().rev().take(MOST).enumerate() {
                let r = rect(all.x + 8.0, all.y + 44.0 + n as f32 * ROW, W - 16.0, ROW - 2.0);
                if self.hover == Some(n) { c.round(r, t.corner.min(8.0), t.fold); }
                let a = p.to_string_lossy().to_string();
                let px = (18.0 * self.scale).round() as i32;
                if let Some(i) = super::icon(&a, px) { c.image(&i, rect(r.x + 7.0, r.y + 6.0, 18.0, 18.0), 0.0, 1.0); }
                c.text(&p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(a), rect(r.x + 34.0, r.y, r.w - 40.0, r.h), text(13.0), if n + 1 == MOST && l.len() > MOST { t.ash } else { t.text }, Align::Left);
                hots.push((r, n));
            }
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) { let p = self.shown.now(); self.surface.show(self.me, self.x, self.y - ((1.0 - p) * 10.0 * self.scale) as i32, p); }
    fn hit(&self, l: LPARAM) -> Option<usize> { let p = win::spot(l, self.scale); self.hots.iter().rev().find(|h| h.0.has(p)).map(|h| h.1) }
    /// Which files a place stands for.
    fn of(&self, n: usize) -> Vec<PathBuf> { LIST.with_borrow(|l| if n == ALL { l.clone() } else { l.iter().rev().nth(n).cloned().into_iter().collect() }) }
}
impl View for Shelf {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            super::REDRAW => if !self.going { self.paint() },
            WM_MOUSEMOVE => {
                if let Some((n, from)) = self.press && w.0 & 1 != 0 {
                    let p = win::spot(l, self.scale);
                    if (p.0 - from.0).abs() + (p.1 - from.1).abs() > 6.0 { self.press = None; let f = self.of(n); if !f.is_empty() { win::post(self.me, DRAG, Box::into_raw(Box::new(f)) as usize, 0); } }
                    return DONE;
                }
                let h = self.hit(l);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            win::LEFT => { self.hover = None; self.paint(); }
            WM_LBUTTONDOWN => self.press = self.hit(l).map(|n| (n, win::spot(l, self.scale))),
            WM_LBUTTONDBLCLK => if let Some(p) = self.hit(l).filter(|n| *n < MOST).and_then(|n| self.of(n).pop()) { sys::start(&p.to_string_lossy(), ""); },
            WM_LBUTTONUP => { self.press = None; if self.hit(l) == Some(MORE) { more(); } }
            WM_RBUTTONUP => match self.hit(l).filter(|n| *n < MOST).and_then(|n| self.of(n).pop()) { Some(p) => { let (a, b) = (p.clone(), p.clone()); menu::show(vec![item(sign::OPEN, "Open", move || sys::start(&a.to_string_lossy(), "")), item(sign::FOLDER, "Show in Files", move || sys::ourselves(&format!("--files \"{}\"", b.display()))), line(), item(sign::CLOSE, "Take it off the shelf", move || { LIST.with_borrow_mut(|l| l.retain(|x| *x != p)); add(vec![]); })], win::pointer(), false); } None => more() },
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => win::post(self.me, WM_CLOSE, 0, 0),
            WM_ACTIVATE => { if w.0 & 0xFFFF == 0 && !win::class_of(HWND(l.0 as _)).starts_with("AntiBloat.Menu") { win::post(self.me, WM_CLOSE, 0, 0); } return None; }
            WM_CLOSE if w.0 == 0 => if !self.going { self.going = true; self.shown.go(0.0, 120.0); win::animate(self.me); },
            WM_DESTROY => { accept(self.me, false); OPEN.set(0); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn frame(&mut self) -> bool { self.put(); if self.going && !self.shown.moving() { win::hide(self.me); win::post(self.me, WM_CLOSE, 1, 0); return false; } self.shown.moving() }
}
/// This stays inside of Windows until it is over, so it runs without the view being held: `true` if the message was this one.
pub const DRAG: u32 = win::APP + 66;
pub fn drag(m: &MSG) -> bool { if m.message != DRAG { return false; } let l = *unsafe { Box::from_raw(m.wParam.0 as *mut Vec<PathBuf>) }; if !crate::DRY { ops::drag(m.hwnd, &l); } true }
fn more() {
    let l = LIST.with_borrow(|l| l.clone());
    if l.is_empty() { return; }
    let paths = l.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join("\r\n");
    let first = l[0].parent().map(Path::to_path_buf);
    menu::show(vec![
        item("\u{E8C8}", "Copy the paths", move || { crate::ui::field::copy(HWND::default(), &paths); }),
        item("\u{F012}", "Make a ZIP beside the first", move || if let Some(d) = first { let h = super::sh(|s| s.hub).0 as isize; std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let _ = ops::run(&ops::Job::Zip(l, ops::free(&d.join("Shelf.zip"))), HWND(h as _)); }); }),
        line(),
        item(sign::BIN, "Empty the shelf", || { LIST.with_borrow_mut(|l| l.clear()); add(vec![]); }),
    ], win::pointer(), false);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_each_file_once() {
        crate::monkey::apart("shelf");
        crate::monkey::furnish(true, "dark");
        LIST.with_borrow_mut(|l| l.clear());
        add(vec![r"C:\a.txt".into(), r"C:\b.txt".into()]);
        add(vec![r"C:\a.txt".into()]);
        assert_eq!((count(), LIST.with_borrow(|l| l[1].clone())), (2, PathBuf::from(r"C:\a.txt")));
        open(POINT { x: 700, y: 36 }, true);
        let h = HWND(OPEN.get() as _);
        { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); let s = unsafe { &mut *(&mut *v as *mut dyn View as *mut Shelf) }; s.shown.jump(1.0); s.hover = Some(0); s.paint(); s.surface.save("shelf.bmp"); assert_eq!((s.of(0), s.of(ALL).len(), s.of(5).len()), (vec![PathBuf::from(r"C:\a.txt")], 2, 0)); }
        win::post(h, WM_CLOSE, 0, 0);
        for _ in 0..40 { crate::monkey::pump(6); if let Some(v) = win::find(h) { v.borrow_mut().frame(); } }
        assert_eq!(OPEN.get(), 0);
        LIST.with_borrow_mut(|l| l.clear());
    }
}
