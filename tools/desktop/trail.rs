//! Motion blur for the mouse pointer: a click-through window that is only there while the pointer moves. On its own thread, away during full screen and while a window is dragged, and asleep until the mouse moves again.
use crate::ui::{draw::*, win::{self, View}};
use std::{collections::VecDeque, sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Graphics::{Dwm::DwmFlush, Gdi::*}, UI::{Input::*, WindowsAndMessaging::*}};

/// Milliseconds the trail is long, 0: none
static WANT: AtomicU32 = AtomicU32::new(0);
/// Percent
static STRONG: AtomicU32 = AtomicU32::new(60);
static RESTS: AtomicBool = AtomicBool::new(false);
static ME: AtomicIsize = AtomicIsize::new(0);
const WAKE: u32 = win::APP + 63;

pub fn want(ms: u32, strong: u32) {
    if crate::DRY { return; }
    STRONG.store(strong.clamp(10, 100), Relaxed);
    if WANT.swap(ms, Relaxed) == ms { return; }
    let h = HWND(ME.load(Relaxed) as _);
    if !h.is_invalid() { win::post(h, WAKE, 0, 0); } else if ms > 0 { let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(run); }
}
/// During full screen, while the display is off, and while a window is dragged
pub fn rest(on: bool) { if RESTS.swap(on, Relaxed) != on { let h = HWND(ME.load(Relaxed) as _); if !h.is_invalid() { win::post(h, WAKE, 0, 0); } } }

struct Trail;
impl View for Trail { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { (m == WM_NCHITTEST).then_some(LRESULT(HTTRANSPARENT as isize)) } }
/// The next movement of the mouse comes as a message, also from other windows
fn listen(h: HWND, on: bool) { let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { h } else { HWND::default() } }; unsafe { let _ = RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32); } }

fn run() {
    let mut style = win::floating("Hyper.Trail");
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
    let (mut at, mut last, mut shape, mut s, mut sum, mut seen, mut frame) = (VecDeque::<Spot>::new(), Instant::now(), Shape::default(), Surface::default(), Sum::default(), false, 7.0);
    let begin = Instant::now();
    loop {
        let (now, ms) = (Instant::now(), WANT.load(Relaxed));
        if ms == 0 || RESTS.load(Relaxed) { break; }
        let Some(c) = pointer() else { break };
        // Games and films hide it
        if c.flags != CURSOR_SHOWING { at.clear(); }
        let p = Spot { t: (now - begin).as_secs_f32() * 1000.0, x: c.ptScreenPos.x as f32, y: c.ptScreenPos.y as f32 };
        if let Some(a) = at.back().copied() {
            if (a.x, a.y) != (p.x, p.y) { last = now; }
            frame += ((p.t - a.t).clamp(2.0, 40.0) - frame) * 0.1;
            // A program has put it somewhere else, that was no hand
            if a.far(&p) > 600.0 && p.t - a.t < 40.0 { at.clear(); }
        }
        at.push_back(p);
        while at.len() > 2 && p.t - at[1].t > ms as f32 { at.pop_front(); }
        if now - last > Duration::from_millis(ms as u64 + 100) { break; }
        if c.hCursor.0 as isize != shape.id { shape = Shape::of(c.hCursor); }
        // What is drawn now is on the screen one to two pictures later, and the pointer itself does not wait for it
        let mut path: Vec<Spot> = at.iter().copied().collect();
        path.extend(ahead(&path, frame * 1.5));
        match streak(&path, ms as f32, STRONG.load(Relaxed) as f32 / 100.0, &shape, &mut s, &mut sum) { Some((x, y)) => { s.show(h, x, y, 1.0); if !seen { seen = true; unsafe { let _ = ShowWindow(h, SW_SHOWNA); let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } } None => if seen { seen = false; win::hide(h); } }
        wait();
    }
    win::hide(h);
}
/// Where the pointer was, and when, in milliseconds
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot { t: f32, x: f32, y: f32 }
impl Spot { fn far(&self, o: &Spot) -> f32 { (self.x - o.x).hypot(self.y - o.y) } }
/// Where the pointer will be in `lead` milliseconds. Less far when it slows down, so that the trail never runs past the place where it stops.
fn ahead(l: &[Spot], lead: f32) -> Option<Spot> {
    let [.., a, b, c] = l else { return None };
    let speed = |a: &Spot, b: &Spot| { let t = (b.t - a.t).max(0.1); ((b.x - a.x) / t, (b.y - a.y) / t) };
    let (was, is) = (speed(a, b), speed(b, c));
    let (old, new) = (was.0.hypot(was.1), is.0.hypot(is.1));
    if new == 0.0 || is.0 * was.0 + is.1 * was.1 <= 0.0 { return None; }
    let k = lead * (new / old).min(1.0);
    let k = k.min(200.0 / new);
    Some(Spot { t: c.t + lead, x: c.x + is.0 * k, y: c.y + is.1 * k })
}
/// The way as a curve through all spots, in steps of about `step` pixels: place, and its time
fn curve(l: &[Spot], step: f32, mut each: impl FnMut(Spot, f32)) {
    let turn = |i: usize| { let (a, b) = (l[i.saturating_sub(1)], l[(i + 1).min(l.len() - 1)]); let t = (b.t - a.t).max(0.1); ((b.x - a.x) / t, (b.y - a.y) / t) };
    for i in 0..l.len() - 1 {
        let (a, b) = (l[i], l[i + 1]);
        let far = a.far(&b);
        if far == 0.0 { continue; }
        let (from, to, t, n) = (turn(i), turn(i + 1), b.t - a.t, (far / step).ceil());
        for k in 0..n as usize {
            let u = (k as f32 + 0.5) / n;
            let (u2, u3) = (u * u, u * u * u);
            let (p, q, v, w) = (2.0 * u3 - 3.0 * u2 + 1.0, 3.0 * u2 - 2.0 * u3, (u3 - 2.0 * u2 + u) * t, (u3 - u2) * t);
            each(Spot { t: a.t + t * u, x: p * a.x + q * b.x + v * from.0 + w * to.0, y: p * a.y + q * b.y + v * from.1 + w * to.1 }, far / n);
        }
    }
}

/// The pointer as it looks now: pixels with multiplied colours, the point that counts, in which part of each row there is something, and how wide it would be as a full square. `px` holds it `parts` x `parts` times, each a part of a pixel further, because a trail of whole steps has ribs.
#[derive(Default)]
struct Shape { id: isize, parts: usize, n: i32, hot: (i32, i32), px: Vec<[f32; 4]>, rows: Vec<(usize, usize)>, wide: f32 }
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
            s.size(n, n); // empty when it is new
            let _ = DrawIconEx(s.dc(), 0, 0, HICON(h.0), n, n, 0, None, DI_NORMAL);
            Shape::from(h.0 as isize, n, (i.xHotspot as i32, i.yHotspot as i32), s.dots())
        }
    }
    fn from(id: isize, n: i32, hot: (i32, i32), dots: &[u32]) -> Shape {
        let (old, new, parts) = (n as usize, n as usize + 1, if n > 96 { 1 } else { 4 });
        let part = |v: u32, by: u32| (v >> by & 255) as f32 / 255.0;
        let wide = dots.iter().map(|v| part(*v, 24)).sum::<f32>().sqrt().max(3.0);
        let mut px = vec![[0.0; 4]; new * new * parts * parts];
        for (at, one) in px.chunks_exact_mut(new * new).enumerate() {
            let (x, y) = ((at % parts) as f32 / parts as f32, (at / parts) as f32 / parts as f32);
            for (d, v) in dots.iter().enumerate().filter(|d| d.1 >> 24 > 0) {
                let (v, to) = ([part(*v, 0), part(*v, 8), part(*v, 16), part(*v, 24)], d / old * new + d % old);
                for (o, k) in [(0, (1.0 - x) * (1.0 - y)), (1, x * (1.0 - y)), (new, (1.0 - x) * y), (new + 1, x * y)] { for i in 0..4 { one[to + o][i] += v[i] * k; } }
            }
        }
        // Wide enough for every one of them
        let rows = (0..new).map(|r| px.chunks_exact(new).skip(r).step_by(new).fold((new, 0), |(a, b), l| (a.min(l.iter().position(|v| v[3] > 0.0).unwrap_or(new)), b.max(l.iter().rposition(|v| v[3] > 0.0).map_or(0, |p| p + 1))))).collect();
        Shape { id, parts, n: new as i32, hot, rows, wide, px }
    }
}
/// More than this many pixels at once are not worth it: a longer trail loses its end
const MOST: i64 = 1_200_000;
/// The window grows and shrinks in steps of this many pixels. Windows makes a new surface for every other size, and with each picture that would be over a hundred of them a second.
const GRID: i32 = 128;
/// Everything added up, and the part of each row in which there is something. Outside of it `px` is always empty, so nobody has to clean or read the rest.
#[derive(Default)]
struct Sum { px: Vec<[f32; 4]>, rows: Vec<(usize, usize)> }
/// Draws the way into `s` and gives its upper left corner. `None`: there is nothing to see. All places of the pointer are added up first, which makes one smear of them instead of many pointers.
fn streak(path: &[Spot], ms: f32, strong: f32, c: &Shape, s: &mut Surface, sum: &mut Sum) -> Option<(i32, i32)> {
    if c.px.is_empty() || path.len() < 2 { return None; }
    let mut path = path;
    let room = |l: &[Spot]| {
        let b = l.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y)));
        // A curve goes a little past its spots
        let past = ((b.2 - b.0).max(b.3 - b.1) * 0.15).min(60.0) as i32 + 1;
        let wide = |v: f32| (v.ceil() as i32 + c.n + 2 * past + 1 + GRID - 1) / GRID * GRID;
        (b.0.floor() as i32 - c.hot.0 - past, b.1.floor() as i32 - c.hot.1 - past, wide(b.2 - b.0), wide(b.3 - b.1))
    };
    let mut b = room(path);
    while b.2 as i64 * b.3 as i64 > MOST { path = &path[1..]; if path.len() < 2 { return None; } b = room(path); }
    let all: f32 = path.windows(2).map(|p| p[0].far(&p[1])).sum();
    // Slow movements stay sharp
    if all < 10.0 { return None; }
    let (left, top, w, h) = b;
    s.size(w, h);
    let out = s.dots();
    if out.is_empty() { return None; }
    out.fill(0);
    if sum.px.len() < (w * h) as usize { sum.px.resize((w * h) as usize, [0.0; 4]); }
    sum.rows.clear();
    sum.rows.resize(h as usize, (usize::MAX, 0));
    let end = path[path.len() - 1].t;
    // One pixel at a time. Only a large pointer that goes far takes longer steps, or drawing would take longer than a picture is there.
    let area: usize = c.rows.iter().map(|r| r.1.saturating_sub(r.0)).sum();
    curve(path, (all * area as f32 / 1_500_000.0).max(1.0), |p, far| {
        let life = 1.0 - (end - p.t) / ms;
        if life <= 0.0 { return; }
        // By the way it went and not by the time, so it looks the same at every speed
        let k = far / c.wide * life * life.sqrt();
        let (fx, fy, parts) = (p.x - (c.hot.0 + left) as f32, p.y - (c.hot.1 + top) as f32, c.parts as f32);
        let (qx, qy) = ((fx * parts).round() as i32, (fy * parts).round() as i32);
        let (x, y) = (qx.div_euclid(c.parts as i32), qy.div_euclid(c.parts as i32));
        let px = &c.px[(qy.rem_euclid(c.parts as i32) * c.parts as i32 + qx.rem_euclid(c.parts as i32)) as usize * (c.n * c.n) as usize..];
        if x < 0 || y < 0 || x + c.n > w || y + c.n > h { return; }
        for (r, (from, to)) in c.rows.iter().enumerate() {
            if from >= to { continue; }
            let at = (y as usize + r) * w as usize + x as usize;
            let row = &mut sum.rows[y as usize + r];
            *row = (row.0.min(at + from), row.1.max(at + to));
            for (o, v) in sum.px[at + from..at + to].iter_mut().zip(&px[r * c.n as usize + from..r * c.n as usize + to]) { for i in 0..4 { o[i] += v[i] * k; } }
        }
    });
    for (from, to) in sum.rows.iter().filter(|r| r.0 < r.1) {
        for (o, v) in out[*from..*to].iter_mut().zip(&mut sum.px[*from..*to]) {
            let v = std::mem::take(v);
            if v[3] < 0.002 { continue; }
            let a = strong * (1.0 - (-1.5 * v[3]).exp()) * 255.0;
            let part = |i: usize| (v[i] / v[3] * a + 0.5) as u32;
            *o = ((a + 0.5) as u32) << 24 | part(2) << 16 | part(1) << 8 | part(0);
        }
    }
    Some((left, top))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dot(n: i32) -> Shape { Shape::from(1, n, (4, 4), &vec![0xFFFFFFFF; (n * n) as usize]) }
    /// `n` pictures at 144 Hz with this many pixels in a millisecond
    fn line(fast: f32, n: usize) -> Vec<Spot> { (0..n).map(|i| { let t = i as f32 * 1000.0 / 144.0; Spot { t, x: 100.0 + fast * t, y: 50.0 } }).collect() }
    #[test]
    fn a_smear_without_holes() {
        let (mut s, mut sum) = (Surface::default(), Sum::default());
        for fast in [1.0, 4.0, 15.0] {
            let path = line(fast, 11);
            let (left, top) = streak(&path, 80.0, 0.6, &dot(16), &mut s, &mut sum).unwrap();
            let (w, y) = (s.w as usize, (50 - top) as usize);
            let from = (100 - left) as usize;
            let row: Vec<i32> = s.dots()[y * w + from..y * w + from + (fast * path[10].t) as usize - 8].iter().map(|v| (v >> 24) as i32).collect();
            assert!(row.windows(2).all(|p| p[1] >= p[0] - 4 && p[1] - p[0] < 12), "{fast}: stronger towards the pointer, and no single pointers in it: {row:?}");
            assert!((90..=153).contains(row.last().unwrap()) && row[0] < 12, "{fast}: {row:?}");
            // Colours never stand above their opacity, or Windows would draw them wrong
            assert!(s.dots().iter().all(|v| (v & 255) <= v >> 24 && (v >> 8 & 255) <= v >> 24 && (v >> 16 & 255) <= v >> 24));
        }
    }
    #[test]
    fn nothing_where_nothing_is() {
        let (mut s, mut sum) = (Surface::default(), Sum::default());
        let mut no = |l: &[Spot], c: &Shape| streak(l, 80.0, 0.6, c, &mut s, &mut sum).is_none();
        assert!(no(&line(0.05, 11), &dot(16)) && no(&line(4.0, 1), &dot(16)) && no(&line(4.0, 11), &Shape::default()) && no(&[], &dot(16)));
        // Over several large screens at once: shorter, not away and not too much memory
        let far: Vec<Spot> = (0..20).map(|i| Spot { t: i as f32 * 4.0, x: i as f32 * 300.0, y: i as f32 * 200.0 }).collect();
        assert!(streak(&far, 80.0, 0.6, &dot(32), &mut s, &mut sum).is_some() && (s.w as i64 * s.h as i64) <= MOST);
    }
    /// A hand that gets faster and slower: a few sizes, not one for every picture
    #[test]
    fn few_sizes_for_many_pictures() {
        let (mut s, mut sum, mut sizes, mut drawn) = (Surface::default(), Sum::default(), std::collections::HashSet::new(), 0);
        for n in 0..200 { if streak(&line(1.0 + (n as f32 * 0.1).sin().abs() * 5.0, 11), 80.0, 0.6, &dot(16), &mut s, &mut sum).is_some() { drawn += 1; sizes.insert((s.w, s.h)); assert!(s.w % GRID == 0 && s.h % GRID == 0); } }
        assert!(drawn > 190 && sizes.len() <= 10, "{} sizes for {drawn} pictures", sizes.len());
    }
    #[test]
    fn reaches_the_pointer_and_never_passes_a_stop() {
        let l = line(6.0, 9);
        let p = ahead(&l, 10.0).unwrap();
        assert!((p.x - l[8].x - 60.0).abs() < 0.5 && p.y == 50.0, "{p:?}");
        let mut slow = l.clone();
        slow.push(Spot { t: l[8].t + 7.0, x: l[8].x + 2.0, y: 50.0 });
        assert!(ahead(&slow, 10.0).unwrap().x - l[8].x < 3.0, "it is stopping");
        let mut back = l.clone();
        back.push(Spot { t: l[8].t + 7.0, x: l[8].x - 30.0, y: 50.0 });
        assert!(ahead(&back, 10.0).is_none() && ahead(&l[..2], 10.0).is_none());
    }
    #[test]
    fn goes_through_every_spot_as_a_curve() {
        let l = [Spot { t: 0.0, x: 0.0, y: 0.0 }, Spot { t: 7.0, x: 100.0, y: 60.0 }, Spot { t: 14.0, x: 200.0, y: 0.0 }];
        let (mut all, mut last): (Vec<Spot>, Option<Spot>) = (vec![], None);
        curve(&l, 1.0, |p, _| { assert!(last.is_none_or(|a| a.far(&p) < 3.0), "a hole at {p:?}"); last = Some(p); all.push(p); });
        assert!(l.iter().all(|a| all.iter().any(|p| p.far(a) < 2.0)));
        assert!(all.iter().any(|p| (p.x - 50.0).abs() < 1.0 && p.y > 33.0), "round, not a straight line to the next spot");
    }
    #[test]
    fn takes_the_real_pointer() {
        let h = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap();
        let c = Shape::of(h);
        assert!(c.n > 32 && c.px.len() == (c.n * c.n) as usize * 16 && c.px.iter().any(|v| v[3] == 1.0) && c.px.contains(&[0.0; 4]) && c.rows.len() == c.n as usize && c.wide > 5.0, "{}", c.n);
    }
    /// The whole way with a hand that moves for a third of a second and then rests
    #[test]
    fn comes_and_goes() {
        crate::monkey::apart("trail");
        let mut style = win::floating("Hyper.Trail");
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
    #[ignore = "a picture to look at"]
    fn to_look_at() {
        let (mut s, mut sum) = (Surface::default(), Sum::default());
        let c = Shape::of(unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap());
        for (name, ms) in [("short", 40.0), ("medium", 80.0), ("longest", 200.0)] {
            let path: Vec<Spot> = (0..(ms / 7.0) as usize + 1).map(|i| { let a = i as f32 * 0.19; Spot { t: i as f32 * 7.0, x: 60.0 + i as f32 * 26.0, y: 160.0 + a.sin() * 110.0 } }).collect();
            streak(&path, ms, 0.6, &c, &mut s, &mut sum).unwrap();
            s.save(&format!("hblur-{name}.bmp"));
        }
    }
    #[test]
    #[ignore = "only measures"]
    fn how_fast() {
        let (mut s, mut sum) = (Surface::default(), Sum::default());
        for (n, far) in [(32, 300.0), (48, 900.0), (64, 2000.0)] {
            let path: Vec<Spot> = (0..10).map(|i| Spot { t: i as f32 * 7.0, x: i as f32 * far / 10.0, y: (i as f32 * 0.7).sin() * far / 6.0 + 400.0 }).collect();
            let t = Instant::now();
            for _ in 0..200 { streak(&path, 70.0, 0.6, &dot(n), &mut s, &mut sum); }
            println!("pointer of {n}, {far} pixels far: {:?} for a picture of {} x {}", t.elapsed() / 200, s.w, s.h);
        }
    }
}
