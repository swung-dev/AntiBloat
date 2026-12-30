//! Motion blur for the mouse pointer: a click-through window that is only there while the pointer moves. On its own thread, away during full screen, and asleep until the mouse moves again.
use crate::ui::{draw::*, win::{self, View}};
use std::{collections::VecDeque, sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Graphics::{Dwm::DwmFlush, Gdi::*}, UI::{Input::*, WindowsAndMessaging::*}};

/// Milliseconds the trail is long, 0: none
static WANT: AtomicU32 = AtomicU32::new(0);
static RESTS: AtomicBool = AtomicBool::new(false);
static ME: AtomicIsize = AtomicIsize::new(0);
const WAKE: u32 = win::APP + 63;

pub fn want(ms: u32) {
    if crate::DRY { return; }
    if WANT.swap(ms, Relaxed) == ms { return; }
    let h = HWND(ME.load(Relaxed) as _);
    if !h.is_invalid() { win::post(h, WAKE, 0, 0); } else if ms > 0 { let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(run); }
}
/// During full screen
pub fn rest(on: bool) { if RESTS.swap(on, Relaxed) != on { let h = HWND(ME.load(Relaxed) as _); if !h.is_invalid() { win::post(h, WAKE, 0, 0); } } }

struct Trail;
impl View for Trail { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { (m == WM_NCHITTEST).then_some(LRESULT(HTTRANSPARENT as isize)) } }
/// The next movement of the mouse comes as a message, also from other windows
fn listen(h: HWND, on: bool) { let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { h } else { HWND::default() } }; unsafe { let _ = RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32); } }

fn run() {
    let mut style = win::floating("AntiBloat.Trail");
    style.ex |= WS_EX_TRANSPARENT;
    let Ok((h, _)) = win::open(Trail, style) else { return };
    ME.store(h.0 as isize, Relaxed);
    unsafe {
        let mut m = MSG::default();
        while WANT.load(Relaxed) > 0 {
            if RESTS.load(Relaxed) { if !GetMessageW(&mut m, None, 0, 0).as_bool() { break; } DispatchMessageW(&m); continue; }
            listen(h, true);
            if !GetMessageW(&mut m, None, 0, 0).as_bool() { break; }
            DispatchMessageW(&m);
            if m.message == WM_INPUT { listen(h, false); follow(h, pointer, flush); while PeekMessageW(&mut m, None, WM_INPUT, WM_INPUT, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        }
    }
    listen(h, false);
    win::close(h);
    win::forget();
    ME.store(0, Relaxed);
    // Switched on again in the meantime
    if WANT.load(Relaxed) > 0 { run(); }
}
/// Where the pointer is and what it looks like. `None`: nothing can be said now.
fn pointer() -> Option<CURSORINFO> { let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() }; unsafe { GetCursorInfo(&mut c) }.ok().map(|_| c) }
/// Until the next picture of the screen. Without it, as when the screen is off, not in a circle.
fn flush() { let t = Instant::now(); if unsafe { DwmFlush() }.is_err() || t.elapsed() < Duration::from_micros(300) { std::thread::sleep(Duration::from_millis(8)); } }
/// Until the pointer rests
fn follow(h: HWND, mut pointer: impl FnMut() -> Option<CURSORINFO>, wait: impl Fn()) {
    let (mut at, mut last, mut shape, mut s, mut seen) = (VecDeque::new(), Instant::now(), Shape::default(), Surface::default(), false);
    loop {
        let (now, ms) = (Instant::now(), WANT.load(Relaxed));
        if ms == 0 || RESTS.load(Relaxed) { break; }
        let Some(c) = pointer() else { break };
        // Games and films hide it
        if c.flags != CURSOR_SHOWING { at.clear(); }
        let p = (c.ptScreenPos.x as f32, c.ptScreenPos.y as f32);
        if at.back().is_none_or(|a: &(Instant, (f32, f32))| a.1 != p) { last = now; }
        at.push_back((now, p));
        while at.len() > 2 && now - at[1].0 > Duration::from_millis(ms as u64) { at.pop_front(); }
        if now - last > Duration::from_millis(ms as u64 + 100) { break; }
        if c.hCursor.0 as isize != shape.id { shape = Shape::of(c.hCursor); }
        let path: Vec<(f32, f32)> = at.iter().filter(|a| now - a.0 <= Duration::from_millis(ms as u64)).map(|a| a.1).collect();
        match streak(&path, &shape, &mut s) { Some((x, y)) => { s.show(h, x, y, 1.0); if !seen { seen = true; unsafe { let _ = ShowWindow(h, SW_SHOWNA); let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } } None => if seen { seen = false; win::hide(h); } }
        wait();
    }
    win::hide(h);
}

/// The pointer as it looks now: pixels with multiplied colours, and the point that counts
#[derive(Default)]
struct Shape { id: isize, n: i32, hot: (i32, i32), px: Vec<u32> }
impl Shape {
    fn of(h: HCURSOR) -> Shape {
        let none = Shape { id: h.0 as isize, ..Default::default() };
        unsafe {
            let mut i = ICONINFO::default();
            if GetIconInfo(HICON(h.0), &mut i).is_err() { return none; }
            let mut b = BITMAP::default();
            let coloured = !i.hbmColor.is_invalid() && GetObjectW(i.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) > 0;
            let _ = DeleteObject(i.hbmColor.into());
            let _ = DeleteObject(i.hbmMask.into());
            let n = b.bmWidth.max(b.bmHeight);
            // The old ones that turn what is below them around leave no trail
            if !coloured || !(8..=256).contains(&n) { return none; }
            let mut s = Surface::default();
            s.size(n, n);
            s.draw(1.0, |_| {});
            let _ = DrawIconEx(s.dc(), 0, 0, HICON(h.0), n, n, 0, None, DI_NORMAL);
            Shape { id: h.0 as isize, n, hot: (i.xHotspot as i32, i.yHotspot as i32), px: s.dots().to_vec() }
        }
    }
}
/// Draws the way from the first to the last point into `s` and gives its upper left corner. `None`: there is nothing to see.
fn streak(path: &[(f32, f32)], c: &Shape, s: &mut Surface) -> Option<(i32, i32)> {
    if c.px.is_empty() || path.len() < 2 { return None; }
    let long: Vec<f32> = path.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).collect();
    let all: f32 = long.iter().sum();
    // Slow movements stay sharp. A jump, as programs make it, is not a movement.
    if all < 14.0 || long.iter().any(|l| *l > 2500.0) { return None; }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in path { (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)); }
    let (left, top) = (x0.floor() as i32 - c.hot.0, y0.floor() as i32 - c.hot.1);
    let (w, h) = (x1.ceil() as i32 - x0.floor() as i32 + c.n + 1, y1.ceil() as i32 - y0.floor() as i32 + c.n + 1);
    if w as i64 * h as i64 > 4_000_000 { return None; }
    s.size(w, h);
    let out = s.dots();
    if out.is_empty() { return None; }
    out.fill(0);
    let step = (all / 140.0).max(1.5);
    // So strong that the pointers together have half its colour near the end
    let strong = (step / (c.n as f32 * 0.3)).min(1.0);
    let (mut n, mut done) = (0, 0.0);
    let mut at = 0.0;
    while at < all {
        while n + 1 < long.len() && at > done + long[n] { done += long[n]; n += 1; }
        let k = if long[n] > 0.0 { ((at - done) / long[n]).clamp(0.0, 1.0) } else { 0.0 };
        let (x, y) = (path[n].0 + (path[n + 1].0 - path[n].0) * k, path[n].1 + (path[n + 1].1 - path[n].1) * k);
        let a = ((at / all).powf(1.4) * strong * 256.0) as u32;
        let (px, py) = (x as i32 - c.hot.0 - left, y as i32 - c.hot.1 - top);
        if a > 0 { for r in 0..c.n { let o = &mut out[((py + r) * w + px) as usize..][..c.n as usize]; for (o, v) in o.iter_mut().zip(&c.px[(r * c.n) as usize..]) {
            if v >> 24 == 0 { continue; }
            // Both channels of a pair at once
            let (b, g) = (((v & 0xFF00FF) * a) >> 8 & 0xFF00FF, ((v >> 8 & 0xFF00FF) * a) >> 8 & 0xFF00FF);
            let left = 256 - (((v >> 24) * a) >> 8);
            *o = (b + (((*o & 0xFF00FF) * left) >> 8 & 0xFF00FF)) | (g + (((*o >> 8 & 0xFF00FF) * left) >> 8 & 0xFF00FF)) << 8;
        } } }
        at += step;
    }
    Some((left, top))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dot(n: i32) -> Shape { Shape { id: 1, n, hot: (4, 4), px: vec![0xFFFFFFFF; (n * n) as usize] } }
    #[test]
    fn stronger_towards_the_pointer() {
        let mut s = Surface::default();
        let path: Vec<(f32, f32)> = (0..8).map(|n| (100.0 + n as f32 * 40.0, 50.0)).collect();
        assert_eq!(streak(&path, &dot(16), &mut s), Some((96, 46)));
        let w = s.w;
        assert_eq!((w, s.h), (297, 17));
        let row: Vec<u32> = (0..w as usize).map(|x| s.dots()[8 * w as usize + x] >> 24).collect();
        assert!(row[20] < 20 && row[150] > row[60] && row[260] > row[150] && (100..=255).contains(&row[270]), "{} {} {} {}", row[20], row[60], row[150], row[270]);
        // Colours never stand above their opacity, or Windows would draw them wrong
        assert!(s.dots().iter().all(|v| (v & 255) <= v >> 24 && (v >> 8 & 255) <= v >> 24 && (v >> 16 & 255) <= v >> 24));
        assert!(streak(&[(5.0, 5.0), (9.0, 5.0)], &dot(16), &mut s).is_none() && streak(&[(0.0, 0.0), (9000.0, 0.0)], &dot(16), &mut s).is_none() && streak(&path, &Shape::default(), &mut s).is_none() && streak(&path[..1], &dot(16), &mut s).is_none());
    }
    #[test]
    fn takes_the_real_pointer() {
        let h = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap();
        let c = Shape::of(h);
        assert!(c.n >= 32 && c.px.len() == (c.n * c.n) as usize && c.px.iter().any(|v| v >> 24 == 255) && c.px.contains(&0), "{}", c.n);
    }
    /// The whole way with a hand that moves for a third of a second and then rests
    #[test]
    fn comes_and_goes() {
        crate::monkey::apart("trail");
        let mut style = win::floating("AntiBloat.Trail");
        style.ex |= WS_EX_TRANSPARENT;
        let (h, _) = win::open(Trail, style).unwrap();
        let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap();
        WANT.store(60, Relaxed);
        let (begin, mut asked, mut seen) = (Instant::now(), 0, 0);
        follow(h, || {
            asked += 1;
            seen += win::visible(h) as i32;
            let t = begin.elapsed().as_secs_f32().min(0.35);
            Some(CURSORINFO { flags: CURSOR_SHOWING, hCursor: arrow, ptScreenPos: POINT { x: 100 + (t * 3000.0) as i32, y: 300 }, ..Default::default() })
        }, || std::thread::sleep(Duration::from_millis(6)));
        let took = begin.elapsed().as_secs_f32();
        println!("{asked} pictures in {took:.2} s, seen in {seen}");
        // The upper end leaves room for a PC that is busy with all the other tests
        assert!((0.45..6.0).contains(&took), "it ends after the hand rests: {took}");
        assert!(seen > 2 && !win::visible(h) && asked < 400, "{seen} of {asked}");
        // In full screen it stops at once
        RESTS.store(true, Relaxed);
        follow(h, || unreachable!(), || {});
        RESTS.store(false, Relaxed);
        WANT.store(0, Relaxed);
        win::close(h);
    }
    #[test]
    #[ignore = "only measures"]
    fn how_fast() {
        let mut s = Surface::default();
        for (n, far) in [(32, 300.0), (48, 900.0), (64, 2000.0)] {
            let path: Vec<(f32, f32)> = (0..10).map(|i| (i as f32 * far / 10.0, (i as f32 * 0.7).sin() * far / 6.0 + 400.0)).collect();
            let t = Instant::now();
            for _ in 0..200 { streak(&path, &dot(n), &mut s); }
            println!("pointer of {n}, {far} pixels far: {:?} for a picture of {} x {}", t.elapsed() / 200, s.w, s.h);
        }
    }
}
