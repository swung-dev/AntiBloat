//! Tray icons. Our window has the class "Shell_TrayWnd" and is above Explorer's, so it receives the notifications first and forwards them.
//! Own thread, because programs block until they get an answer.
use super::{NEWS, REDRAW, menu, sh};
use crate::{config::cfg, sys::{apps, kinds, media::Pixels, taskbar, windows as open}, ui::{draw::Image, sign, win}};
use std::{cell::{Cell, RefCell}, rc::Rc, sync::atomic::{AtomicIsize, Ordering::SeqCst}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, System::DataExchange::COPYDATASTRUCT, UI::{Shell::*, WindowsAndMessaging::*}},
    core::{GUID, w},
};

pub struct Icon { pub owner: isize, id: u32, guid: GUID, pub message: u32, /** Protocol version */ pub version: u32, pub tip: String, pub image: Option<Rc<Image>>, pub hidden: bool, pub exe: String, pub kind: usize }

/// Explorer's own network, sound and power icons
const DOUBLE: [GUID; 3] = [GUID::from_u128(0x7820ae73_23e3_4229_82c1_e41cb67d5b9c), GUID::from_u128(0x7820ae74_23e3_4229_82c1_e41cb67d5b9c), GUID::from_u128(0x7820ae75_23e3_4229_82c1_e41cb67d5b9c)];

// Wire format, handles are 32 bit even in 64 bit programs
#[repr(C)] #[derive(Clone, Copy)]
struct Data { size: u32, owner: u32, id: u32, flags: u32, message: u32, icon: u32, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], version: u32, title: [u16; 64], kind: u32, guid: GUID, balloon: u32 }
#[repr(C)] #[derive(Clone, Copy)]
struct Parcel { sign: u32, act: u32, data: Data }
const _: () = assert!(size_of::<Data>() == 956);

/// 0: none, 1: starting
static ME: AtomicIsize = AtomicIsize::new(0);
static HUB: AtomicIsize = AtomicIsize::new(0);
/// The icon is copied right away, the program may destroy it
pub struct Mail { parcel: Parcel, image: Option<Pixels>, /** Explorer does not know this icon */ refused: bool }

/// Parses NOTIFYICONDATA. Older, shorter versions are padded with zeros.
fn parcel(m: u32, l: LPARAM) -> Option<(Parcel, COPYDATASTRUCT)> {
    if m != WM_COPYDATA || l.0 == 0 { return None; }
    let c = unsafe { *(l.0 as *const COPYDATASTRUCT) };
    if c.dwData != 1 || (c.cbData as usize) < 8 + 24 || c.lpData.is_null() { return None; }
    let mut p: Parcel = unsafe { std::mem::zeroed() };
    unsafe { std::ptr::copy_nonoverlapping(c.lpData as *const u8, &mut p as *mut _ as *mut u8, (c.cbData as usize).min(size_of::<Parcel>())); }
    (p.sign == 0x3475_3423).then_some((p, c))
}

/// What an icon looks like after everything it sent. `own`: copy of an icon that still has to be passed on, `waits`: something has not been passed on.
struct Last { p: Parcel, at: Instant, waits: bool, own: HICON }
#[derive(PartialEq, Debug)]
enum Turn { Now, /** Nothing new in it */ Same, /** Soon, together with what may still come */ Later }
/// Programs with a moving icon send up to 50 changes a second. Everybody else notices a change at once, they get two a second.
const PACE: Duration = Duration::from_millis(500);
#[derive(Default)]
struct Calm(Vec<Last>);
impl Calm {
    fn find(&self, d: &Data) -> Option<usize> { self.0.iter().position(|l| if d.flags & NIF_GUID.0 != 0 && d.guid != GUID::zeroed() { l.p.data.guid == d.guid } else { l.p.data.owner == d.owner && l.p.data.id == d.id }) }
    fn turn(&mut self, p: &Parcel, now: Instant) -> Turn {
        let d = &p.data;
        let at = self.find(d);
        // New ones, deleted ones and balloons always go through. Some add the same one again and again.
        if p.act != 1 && !(p.act == 0 && at.is_some()) || d.flags & NIF_INFO.0 != 0 {
            if matches!(p.act, 0 | 2) && let Some(n) = at { self.drop(n); }
            if p.act == 0 { self.0.push(Last { p: *p, at: now, waits: false, own: HICON::default() }); }
            return Turn::Now;
        }
        let Some(l) = at.map(|n| &mut self.0[n]) else {
            // Closed programs don't always say goodbye
            if self.0.len() > 200 { for n in (0..self.0.len()).rev() { self.drop(n); } }
            self.0.push(Last { p: *p, at: now, waits: false, own: HICON::default() });
            return Turn::Now;
        };
        let has = |f: NOTIFY_ICON_DATA_FLAGS| d.flags & f.0 != 0;
        let k = &mut l.p.data;
        let icon = has(NIF_ICON) && d.icon != k.icon;
        if d.flags & !k.flags == 0 && !icon && (!has(NIF_TIP) || d.tip == k.tip) && (!has(NIF_MESSAGE) || d.message == k.message) && (!has(NIF_STATE) || (d.state, d.mask) == (k.state, k.mask)) { return Turn::Same; }
        k.flags |= d.flags;
        if has(NIF_ICON) { k.icon = d.icon; }
        if has(NIF_TIP) { k.tip = d.tip; }
        if has(NIF_MESSAGE) { k.message = d.message; }
        if has(NIF_STATE) { (k.state, k.mask) = (d.state, d.mask); }
        if now.duration_since(l.at) >= PACE && !l.waits { l.at = now; return Turn::Now; }
        l.waits = true;
        // The program may destroy its icon as soon as we answer
        if icon { unsafe { let old = std::mem::replace(&mut l.own, CopyIcon(HICON(d.icon as usize as _)).unwrap_or_default()); if !old.is_invalid() { let _ = DestroyIcon(old); } } }
        Turn::Later
    }
    /// What is due, each with the copy of its icon. `true`: more is waiting.
    fn due(&mut self, now: Instant) -> (Vec<(Parcel, HICON)>, bool) {
        let mut out = vec![];
        for l in self.0.iter_mut().filter(|l| l.waits && now.duration_since(l.at) >= PACE) {
            (l.waits, l.at) = (false, now);
            let own = std::mem::take(&mut l.own);
            let mut p = Parcel { act: 1, ..l.p };
            if own.is_invalid() { p.data.flags &= !NIF_ICON.0; } else { p.data.icon = own.0 as usize as u32; }
            out.push((p, own));
        }
        (out, self.0.iter().any(|l| l.waits))
    }
    fn drop(&mut self, n: usize) { let l = self.0.remove(n); if !l.own.is_invalid() { unsafe { let _ = DestroyIcon(l.own); } } }
}
thread_local!(static CALM: RefCell<Calm> = RefCell::default());
const DUE: usize = 1;

/// Not a `View`: it must be reentrant while waiting for Explorer
extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_TIMER && w.0 == DUE {
        let (l, more) = CALM.with_borrow_mut(|c| c.due(Instant::now()));
        if !more { win::stop(h, DUE); }
        for (mut p, own) in l {
            let c = COPYDATASTRUCT { dwData: 1, cbData: size_of::<Parcel>() as u32, lpData: &mut p as *mut Parcel as _ };
            pass(h, WM_COPYDATA, WPARAM(p.data.owner as usize), LPARAM(&c as *const _ as isize));
            if !own.is_invalid() { unsafe { let _ = DestroyIcon(own); } }
        }
        return LRESULT(0);
    }
    BUSY.with_borrow_mut(|b| b.count(m, w, l));
    if let Some((p, _)) = parcel(m, l) {
        let _ = real(); // a new Explorer has to hear of every icon again
        match CALM.with_borrow_mut(|c| c.turn(&p, Instant::now())) { Turn::Now => {} Turn::Same => return LRESULT(1), Turn::Later => { win::timer(h, DUE, 250); return LRESULT(1); } }
        let r = pass(h, m, w, l);
        // Explorer doesn't know it, so the program has to hear that each time
        if r.0 == 0 && p.act < 2 { CALM.with_borrow_mut(|c| if let Some(n) = c.find(&p.data) { c.drop(n); }); }
        return r;
    }
    if let Some(q) = question(m, w, l) {
        if let Some(r) = AGAIN.with_borrow_mut(|a| a.known(q, Instant::now())) { return LRESULT(r); }
        let r = pass(h, m, w, l);
        AGAIN.with_borrow_mut(|a| a.learn(q, r.0, Instant::now()));
        return r;
    }
    pass(h, m, w, l)
}
type Question = (u32, usize, isize);
/// What only wants an answer: messages of the taskbar's own, and whether it hides itself. The other questions of app bars are answered in memory of the program that asks, so they always go to Explorer.
fn question(m: u32, w: WPARAM, l: LPARAM) -> Option<Question> {
    if (WM_USER..WM_APP).contains(&m) { return Some((m, w.0, l.0)); }
    if m != WM_COPYDATA || l.0 == 0 { return None; }
    let c = unsafe { *(l.0 as *const COPYDATASTRUCT) };
    (c.dwData == 0 && c.cbData >= 44 && !c.lpData.is_null() && unsafe { (c.lpData as *const u8).add(40).cast::<u32>().read_unaligned() } == ABM_GETSTATE).then_some((m, ABM_GETSTATE as usize, 0))
}
/// Some programs ask the taskbar the same question more than a hundred times a second. They get Explorer's last answer, and a new one twice a second.
#[derive(Default)]
struct Again(Vec<Asked>);
struct Asked { what: Question, since: Instant, n: u32, often: bool, answer: isize, at: Instant }
thread_local!(static AGAIN: RefCell<Again> = RefCell::default());
impl Again {
    fn known(&mut self, q: Question, now: Instant) -> Option<isize> {
        let Some(a) = self.0.iter_mut().find(|a| a.what == q) else {
            if self.0.len() > 30 { self.0.clear(); }
            self.0.push(Asked { what: q, since: now, n: 1, often: false, answer: 0, at: now });
            return None;
        };
        a.n += 1;
        let s = now.duration_since(a.since).as_millis();
        if s >= 1000 { (a.often, a.n, a.since) = (a.n > 20 && s < 2000, 0, now); }
        (a.often && now.duration_since(a.at) < PACE).then_some(a.answer)
    }
    fn learn(&mut self, q: Question, r: isize, now: Instant) { if let Some(a) = self.0.iter_mut().find(|a| a.what == q) { (a.answer, a.at) = (r, now); } }
}
/// Explorer's taskbar. Looking for it costs more than asking it.
fn real() -> Option<HWND> {
    thread_local!(static REAL: Cell<isize> = const { Cell::new(0) });
    let h = HWND(REAL.get() as _);
    if !h.is_invalid() && unsafe { IsWindow(Some(h)) }.as_bool() { return Some(h); }
    let new = taskbar::bars().first().copied();
    REAL.set(new.map_or(0, |h| h.0 as isize));
    if !h.is_invalid() { CALM.with_borrow_mut(|c| for n in (0..c.0.len()).rev() { c.drop(n); }); AGAIN.with_borrow_mut(|a| a.0.clear()); }
    new
}
/// Finds programs that keep the taskbar busy. Each one is written to the log once, by its kind and not by its name.
#[derive(Default)]
struct Busy { since: Option<Instant>, l: Vec<((u32, usize, u32, u32), u32)>, told: Vec<u32> }
thread_local!(static BUSY: RefCell<Busy> = RefCell::default());
impl Busy {
    fn count(&mut self, m: u32, w: WPARAM, l: LPARAM) {
        let (mut kind, mut more, mut who) = (0, 0, open::process_of(HWND(w.0 as _)));
        if m == WM_COPYDATA && l.0 != 0 {
            let c = unsafe { *(l.0 as *const COPYDATASTRUCT) };
            let at = |n: usize| if !c.lpData.is_null() && c.cbData as usize >= n + 4 { unsafe { (c.lpData as *const u8).add(n).cast::<u32>().read_unaligned() } } else { 0 };
            kind = c.dwData;
            // 0: app bars, with the question and the process. 1 and 3: icons, with their window.
            match kind { 0 => (more, who) = (at(40), at(56)), 1 | 3 => (more, who) = (at(4), open::process_of(HWND(at(if kind == 1 { 12 } else { 8 }) as usize as _))), _ => {} }
        }
        let key = (m, kind, more, who);
        match self.l.iter_mut().find(|x| x.0 == key) { Some(x) => x.1 += 1, None => self.l.push((key, 1)) }
        let since = *self.since.get_or_insert_with(Instant::now);
        let s = since.elapsed().as_secs_f32();
        if s < 10.0 { return; }
        for ((m, kind, more, who), n) in std::mem::take(&mut self.l) {
            if n as f32 / s > 10.0 && !self.told.contains(&who) { self.told.push(who); let path = open::path_of(who); let kind_of = kinds::KINDS.get(kinds::guess("", path.rsplit('\\').next().unwrap_or_default(), &path)).map_or("other", |k| k.0); crate::log(&format!("the taskbar is asked {:.0} times a second by a program of the kind {kind_of} ({m} {kind} {more})", n as f32 / s)); }
        }
        self.since = None;
    }
}
fn pass(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Copied before the program goes on and may destroy it
    let tell = |refused: bool| if let Some((p, _)) = parcel(m, l) {
        let image = (p.data.flags & NIF_ICON.0 != 0 && p.act < 2).then(|| apps::from_icon(HICON(p.data.icon as usize as _), 32)).flatten();
        win::post(HWND(HUB.load(SeqCst) as _), NEWS, Box::into_raw(Box::new(Mail { parcel: p, image, refused })) as usize, 0);
    };
    if m == WM_DESTROY { unsafe { PostQuitMessage(0); } }
    if (m == WM_COPYDATA || (WM_USER..WM_APP).contains(&m) || m == WM_ACTIVATE) && let Some(real) = real() {
        let mut out = 0;
        unsafe { SendMessageTimeoutW(real, m, w, l, SMTO_ABORTIFHUNG, 2000, Some(&mut out)); }
        // NIM_ADD fails if Explorer already has the icon, and Qt programs then skip NIM_SETVERSION. Report success for them.
        if out == 0 && let Some((mut p, c)) = parcel(m, l) && p.act == 0 {
            p.act = 1;
            let again = COPYDATASTRUCT { dwData: c.dwData, cbData: c.cbData.min(size_of::<Parcel>() as u32), lpData: &mut p as *mut Parcel as _ };
            unsafe { SendMessageTimeoutW(real, m, w, LPARAM(&again as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None); }
            out = 1;
        }
        tell(out == 0);
        return LRESULT(out as isize);
    }
    tell(false);
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Icons of one program. More are a mistake of it, and would only cost memory.
const MOST: usize = 60;
/// UI thread
pub fn take(m: Mail) {
    let (p, mut image) = (m.parcel, m.image);
    let d = &p.data;
    let same = |i: &Icon| if d.flags & NIF_GUID.0 != 0 && d.guid != GUID::zeroed() { i.guid == d.guid } else { i.owner == d.owner as isize && i.id == d.id };
    sh(|s| {
        let apps = s.apps.clone();
        let at = s.tray.iter().position(same);
        match p.act {
            2 => { if let Some(n) = at { s.tray.remove(n); } }
            4 => { if let Some(n) = at { s.tray[n].version = d.version; } }
            // A change to an icon that was never added, which Windows does not show either
            1 if m.refused && at.is_none() => {}
            0 | 1 => {
                let n = if let Some(n) = at { n } else {
                    let exe = open::path_of(open::process_of(HWND(d.owner as usize as _)));
                    if s.tray.iter().filter(|i| i.exe == exe).count() >= MOST { return; }
                    s.tray.push(Icon { owner: d.owner as isize, id: d.id, guid: GUID::zeroed(), message: 0, version: 0, tip: String::new(), image: None, hidden: false, exe, kind: kinds::OTHER });
                    s.tray.len() - 1
                };
                let i = &mut s.tray[n];
                if d.flags & NIF_GUID.0 != 0 { i.guid = d.guid; }
                if d.flags & NIF_MESSAGE.0 != 0 { i.message = d.message; }
                if d.flags & NIF_TIP.0 != 0 { i.tip = String::from_utf16_lossy(&d.tip).split('\0').next().unwrap_or("").to_string(); }
                if d.flags & NIF_TIP.0 != 0 || at.is_none() { let name = apps.iter().find(|a| !i.exe.is_empty() && a.target == i.exe).map_or_else(|| i.tip.lines().next().unwrap_or("").to_string(), |a| a.name.clone()); i.kind = kinds::guess("", &name, &i.exe); }
                if d.flags & NIF_ICON.0 != 0 { i.image = image.take().map(|p| Rc::new(Image::new(p.w, p.h, p.data))); }
                if d.flags & NIF_STATE.0 != 0 && d.mask & NIS_HIDDEN.0 != 0 { i.hidden = d.state & NIS_HIDDEN.0 != 0; }
            }
            _ => (),
        }
    });
    // A program can add and remove icons as fast as it likes. They are drawn ten times a second at most.
    if !WAITS.replace(true) { win::timer(sh(|s| s.hub), super::TRAYS, 100); }
}
thread_local!(/** The icons have changed and are not drawn yet */ static WAITS: Cell<bool> = const { Cell::new(false) });
pub fn told() { WAITS.set(false); for b in sh(|s| [s.bars.clone(), vec![s.island]].concat()) { win::post(b, REDRAW, 0, 0); } }

#[cfg(test)]
pub fn some() -> Vec<Icon> { let me = unsafe { GetDesktopWindow() }.0 as isize; (0..7u32).map(|n| Icon { owner: me, id: n, guid: GUID::zeroed(), message: 1, version: 4, tip: format!("Icon {n}"), image: Some(Rc::new(Image::new(16, 16, [40 * n as u8, 200, 255 - 30 * n as u8, 255].repeat(256)))), hidden: false, exe: String::new(), kind: [0, 0, 0, 3, 3, 8, 8][n as usize] }).collect() }
/// User's choice, otherwise a guess
pub fn kind(i: &Icon) -> usize { match cfg().kinds.get(&i.exe).map(String::as_str) { Some("hidden") => kinds::HIDDEN, Some(k) => kinds::KINDS.iter().position(|x| x.0 == k).unwrap_or(kinds::OTHER), None => i.kind } }

pub fn arrange(n: usize, at: POINT) {
    let Some((exe, now)) = sh(|s| s.tray.get(n).map(|i| (i.exe.clone(), kind(i)))) else { return };
    let put = |k: Option<&'static str>| { let exe = exe.clone(); move || { crate::config::change(|c| match k { Some(k) => { c.kinds.insert(exe, k.into()); } None => { c.kinds.remove(&exe); } }); for b in sh(|s| [s.bars.clone(), vec![s.island]].concat()) { win::post(b, REDRAW, 0, 0); } } };
    let mut l: Vec<menu::Item> = kinds::KINDS.iter().enumerate().map(|(n, k)| menu::item(if n == now { sign::CHECK } else { "" }, k.1, put(Some(k.0)))).collect();
    l.push(menu::line());
    l.push(menu::item(sign::CLOSE, "Hide this icon", put(Some("hidden"))));
    if cfg().kinds.contains_key(&exe) { l.push(menu::item(sign::RESTART, "Where Hyper-Suite puts it", put(None))); }
    menu::show(l, at, true);
}
pub fn put_away() -> Vec<String> { sh(|s| s.tray.iter().filter(|i| kind(i) == kinds::HIDDEN).map(|i| i.exe.clone()).collect()) }

/// Visible icons by category, without those of dead processes
pub fn list() -> Vec<usize> {
    sh(|s| { s.tray.retain(|i| unsafe { IsWindow(Some(HWND(i.owner as _))).as_bool() }); let mut l: Vec<(usize, usize)> = s.tray.iter().enumerate().filter(|(_, i)| !i.hidden && i.image.is_some() && i.message != 0 && !DOUBLE.contains(&i.guid)).map(|(n, i)| (kind(i), n)).filter(|k| k.0 != kinds::HIDDEN).collect(); l.sort(); l.into_iter().map(|k| k.1).collect() })
}

pub fn begin(on: bool) {
    if !on { return end(); }
    if ME.compare_exchange(0, 1, SeqCst, SeqCst).is_err() { return stay_first(); }
    let hub = sh(|s| s.hub.0 as isize);
    let r = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
        HUB.store(hub, SeqCst);
        let made = unsafe {
            let c = WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
            RegisterClassW(&c);
            CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP | WS_CLIPCHILDREN, 0, 0, 0, 0, None, None, None, None)
        };
        let Ok(h) = made else { ME.store(0, SeqCst); return crate::log("no window for app icons") };
        ME.store(h.0 as isize, SeqCst);
        unsafe { let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None); }
        stay_first();
        taskbar::announce();
        win::run(|_| false);
    });
    if r.is_err() { ME.store(0, SeqCst); }
}
/// Blocks until the window is gone
pub fn end() {
    let h = ME.swap(0, SeqCst);
    if h > 1 { win::post(HWND(h as _), WM_CLOSE, 0, 0); for _ in 0..50 { if !unsafe { IsWindow(Some(HWND(h as _))).as_bool() } { break; } std::thread::sleep(std::time::Duration::from_millis(10)); } }
    sh(|s| s.tray.clear());
}

/// Must stay above Explorer's window
pub fn stay_first() {
    let me = ME.load(SeqCst);
    if me < 2 { return; }
    let me = HWND(me as _);
    if unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok_and(|f| f != me) { win::place(me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE); }
}

/// App bar messages must reach Explorer, but inside our process Windows would pass a raw pointer. So hide our window for the moment.
pub fn ask(what: u32, d: &mut APPBARDATA) -> usize {
    let me = ME.load(SeqCst);
    if me > 1 { win::place(HWND(me as _), RECT::default(), HWND_BOTTOM, SWP_NOMOVE | SWP_NOSIZE); }
    let r = unsafe { SHAppBarMessage(what, d) };
    stay_first();
    r
}

/// In the protocol version the icon asked for
pub fn click(n: usize, button: u32, at: POINT) {
    if crate::DRY { return; }
    let Some((owner, id, message, version)) = sh(|s| s.tray.get(n).map(|i| (HWND(i.owner as _), i.id, i.message, i.version))) else { return };
    if message == 0 { return; }
    unsafe { let _ = AllowSetForegroundWindow(open::process_of(owner)); }
    let send = |m: u32| {
        if version >= 4 { win::post(owner, message, (at.x as u16 as usize) | (at.y as u16 as usize) << 16, (m as isize & 0xFFFF) | (id as isize) << 16); } else { win::post(owner, message, id as usize, m as isize); }
    };
    match button {
        WM_LBUTTONUP => { send(WM_LBUTTONDOWN); send(WM_LBUTTONUP); if version >= 3 { send(NIN_SELECT); } }
        WM_LBUTTONDBLCLK => { send(WM_LBUTTONDBLCLK); send(WM_LBUTTONUP); }
        WM_RBUTTONUP => { send(WM_RBUTTONDOWN); send(WM_RBUTTONUP); if version >= 3 { send(WM_CONTEXTMENU); } }
        _ => { send(WM_MBUTTONDOWN); send(WM_MBUTTONUP); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn said(act: u32, flags: NOTIFY_ICON_DATA_FLAGS, icon: u32, tip: &str) -> Parcel {
        let mut p: Parcel = unsafe { std::mem::zeroed() };
        (p.sign, p.act, p.data.owner, p.data.id, p.data.flags, p.data.icon) = (0x3475_3423, act, 77, 3, flags.0, icon);
        for (to, c) in p.data.tip.iter_mut().zip(tip.encode_utf16()) { *to = c; }
        p
    }
    /// Only who asks all the time gets an answer that is up to half a second old
    #[test]
    fn the_same_question_is_answered_from_memory() {
        let (mut a, start) = (Again::default(), Instant::now());
        let q = (1263, 1, 2);
        let mut asked = |every: u64, many: u64, from: u64| (0..many).filter(|n| { let t = start + Duration::from_millis(from + n * every); match a.known(q, t) { Some(r) => { assert_eq!(r, 7); false } None => { a.learn(q, 7, t); true } } }).count();
        assert_eq!(asked(200, 20, 0), 20, "now and then");
        let n = asked(6, 1000, 10_000);
        assert!((160..200).contains(&n), "{n} of 1000 in six seconds");
        assert_eq!(asked(300, 10, 20_000), 10, "calm again");
        // An app bar's question whether the taskbar hides itself needs no memory of the program that asks, the one for its place does
        let ask = |what: u32| { let mut b = [0u32; 16]; b[10] = what; let c = COPYDATASTRUCT { dwData: 0, cbData: 64, lpData: b.as_mut_ptr() as _ }; question(WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize)) };
        assert_eq!((ask(ABM_GETSTATE), ask(ABM_GETTASKBARPOS), question(WM_COPYDATA, WPARAM(0), LPARAM(0)), question(WM_CLOSE, WPARAM(0), LPARAM(0))), (Some((WM_COPYDATA, ABM_GETSTATE as usize, 0)), None, None, None));
    }
    /// A program that adds icons without end, one that changes what it never added, and how often all of it is drawn
    #[test]
    fn a_flood_of_icons_stays_small() {
        let mail = |id: u32, act: u32, refused: bool| { let mut p = said(act, NIF_TIP | NIF_MESSAGE, 0, "x"); p.data.id = id; p.data.message = 5; Mail { parcel: p, image: None, refused } };
        sh(|s| s.tray.clear());
        take(mail(1, 1, true));
        assert_eq!(sh(|s| s.tray.len()), 0, "Windows does not show it either");
        for id in 0..5000 { take(mail(id, 0, false)); }
        assert!(sh(|s| s.tray.len()) == MOST && WAITS.get(), "and drawn once for all of them");
        take(mail(3, 1, true));
        for id in 0..5000 { take(mail(id, 2, false)); }
        assert_eq!(sh(|s| s.tray.len()), 0);
        told();
        assert!(!WAITS.get());
    }
    /// The same icon is added again and again
    #[test]
    fn adding_again_is_no_news() {
        let (mut c, now) = (Calm::default(), Instant::now());
        let p = said(0, NIF_TIP, 0, "a");
        assert_eq!([c.turn(&p, now), c.turn(&p, now), c.turn(&said(2, NIF_TIP, 0, ""), now), c.turn(&p, now)], [Turn::Now, Turn::Same, Turn::Now, Turn::Now]);
    }
    /// A program that sends 50 changes a second: few get through, and the last one always does
    #[test]
    fn a_busy_icon_is_calmed() {
        let mut c = Calm::default();
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let own = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap().0 as usize as u32;
        assert_eq!(c.turn(&said(0, NIF_ICON | NIF_TIP, 1, "a"), at(0)), Turn::Now);
        // The same again, whole or in part
        for ms in [1, 900] { assert_eq!([said(1, NIF_ICON | NIF_TIP, 1, "a"), said(1, NIF_TIP, 0, "a")].map(|p| c.turn(&p, at(ms))), [Turn::Same, Turn::Same]); }
        // The version of the protocol comes in between
        assert_eq!([said(4, NIF_TIP, 0, ""), said(1, NIF_TIP, 0, "a")].map(|p| c.turn(&p, at(950))), [Turn::Now, Turn::Same]);
        // A single change is passed on at once
        assert_eq!(c.turn(&said(1, NIF_TIP, 0, "b"), at(2000)), Turn::Now);
        let (mut now, mut sent) = (0, vec![]);
        for n in 0..100u64 {
            let ms = 2010 + n * 20;
            match c.turn(&said(1, NIF_ICON | NIF_TIP, own + (n % 2) as u32, &format!("{n}")), at(ms)) { Turn::Now => now += 1, Turn::Later => {} Turn::Same => panic!("{n} is new") }
            if n % 12 == 0 { sent.extend(c.due(at(ms)).0); }
        }
        assert!(now == 0 && (2..=5).contains(&sent.len()), "{now} {}", sent.len());
        let (last, more) = c.due(at(6000));
        assert!(last.len() == 1 && !more && last[0].0.data.tip[..3] == [57, 57, 0], "the last change is lost");
        assert_eq!(c.due(at(9000)).0.len(), 0);
        // Balloons and goodbyes don't wait
        assert_eq!([said(1, NIF_INFO, 0, ""), said(2, NIF_ICON, 0, "")].map(|p| c.turn(&p, at(9001))), [Turn::Now, Turn::Now]);
        assert!(c.0.is_empty());
        for (_, i) in sent.into_iter().chain(last) { unsafe { let _ = DestroyIcon(i); } }
    }
}
