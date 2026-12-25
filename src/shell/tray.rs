//! Icons of running apps. Windows sends their news to the first window of the class "Shell_TrayWnd". Ours stands in front, reads along, and hands every message on to Explorer, so nothing is lost when AntiBloat closes.
//! The window has a thread of its own: other programs wait for the answer, and must never wait for our drawing.
use super::{NEWS, REDRAW, menu, sh};
use crate::{config::cfg, sys::{apps, kinds, media::Pixels, taskbar, windows as open}, ui::{draw::Image, sign, win}};
use std::{rc::Rc, sync::atomic::{AtomicIsize, Ordering::SeqCst}};
use windows::{
    Win32::{Foundation::*, System::DataExchange::COPYDATASTRUCT, UI::{Shell::*, WindowsAndMessaging::*}},
    core::{GUID, w},
};

pub struct Icon { pub owner: isize, id: u32, guid: GUID, pub message: u32, /** The form in which it wants to hear of clicks. */ pub version: u32, pub tip: String, pub image: Option<Rc<Image>>, pub hidden: bool, /** The program it belongs to. */ pub exe: String, pub kind: usize }

/// Explorer's own icons for sound, network and power. The bar and the island show these themselves.
const DOUBLE: [GUID; 3] = [GUID::from_u128(0x7820ae73_23e3_4229_82c1_e41cb67d5b9c), GUID::from_u128(0x7820ae74_23e3_4229_82c1_e41cb67d5b9c), GUID::from_u128(0x7820ae75_23e3_4229_82c1_e41cb67d5b9c)];

// As every program sends it, 32 bits or 64: handles are always 32 bits wide here
#[repr(C)] #[derive(Clone, Copy)]
struct Data { size: u32, owner: u32, id: u32, flags: u32, message: u32, icon: u32, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], version: u32, title: [u16; 64], kind: u32, guid: GUID, balloon: u32 }
#[repr(C)] #[derive(Clone, Copy)]
struct Parcel { sign: u32, act: u32, data: Data }
const _: () = assert!(size_of::<Data>() == 956);

/// Our window. 0: none, 1: on its way.
static ME: AtomicIsize = AtomicIsize::new(0);
static HUB: AtomicIsize = AtomicIsize::new(0);
/// What has arrived, with the picture already copied: the program may throw its icon away as soon as it has the answer.
pub struct Mail { parcel: Parcel, image: Option<Pixels> }

/// News of an icon, if the message is one. The older forms are shorter. What is missing counts as zero.
fn parcel(m: u32, l: LPARAM) -> Option<(Parcel, COPYDATASTRUCT)> {
    if m != WM_COPYDATA || l.0 == 0 { return None; }
    let c = unsafe { *(l.0 as *const COPYDATASTRUCT) };
    if c.dwData != 1 || (c.cbData as usize) < 8 + 24 || c.lpData.is_null() { return None; }
    let mut p: Parcel = unsafe { std::mem::zeroed() };
    unsafe { std::ptr::copy_nonoverlapping(c.lpData as *const u8, &mut p as *mut _ as *mut u8, (c.cbData as usize).min(size_of::<Parcel>())); }
    (p.sign == 0x3475_3423).then_some((p, c))
}

/// Not one of our views: while it waits for Explorer the next message can already come in, and that one must not be turned away.
extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some((p, _)) = parcel(m, l) {
        let image = (p.data.flags & NIF_ICON.0 != 0 && p.act < 2).then(|| apps::from_icon(HICON(p.data.icon as usize as _), 32)).flatten();
        win::post(HWND(HUB.load(SeqCst) as _), NEWS, Box::into_raw(Box::new(Mail { parcel: p, image })) as usize, 0);
    }
    if m == WM_DESTROY { unsafe { PostQuitMessage(0); } }
    // Everything meant for the taskbar goes on to the real one
    if (m == WM_COPYDATA || (WM_USER..WM_APP).contains(&m) || m == WM_ACTIVATE) && let Some(real) = taskbar::bars().first() {
        let mut out = 0;
        unsafe { SendMessageTimeoutW(*real, m, w, l, SMTO_ABORTIFHUNG, 2000, Some(&mut out)); }
        // After our start every program puts its icon there anew. Explorer still has it and says no, and then many (all that are made with Qt) stop, and never say how they want to hear of clicks. For us the icon is there, so the answer is yes
        if out == 0 && let Some((mut p, c)) = parcel(m, l) && p.act == 0 {
            p.act = 1;
            let again = COPYDATASTRUCT { dwData: c.dwData, cbData: c.cbData.min(size_of::<Parcel>() as u32), lpData: &mut p as *mut Parcel as _ };
            unsafe { SendMessageTimeoutW(*real, m, w, LPARAM(&again as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None); }
            out = 1;
        }
        return LRESULT(out as isize);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// On the thread that draws.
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
            0 | 1 => {
                let n = at.unwrap_or_else(|| { let exe = open::path_of(open::process_of(HWND(d.owner as usize as _))); s.tray.push(Icon { owner: d.owner as isize, id: d.id, guid: GUID::zeroed(), message: 0, version: 0, tip: String::new(), image: None, hidden: false, exe, kind: kinds::OTHER }); s.tray.len() - 1 });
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
    for b in sh(|s| s.bars.clone()) { win::post(b, REDRAW, 0, 0); }
}

/// For tests: seven icons of three kinds.
#[cfg(test)]
pub fn some() -> Vec<Icon> { let me = unsafe { GetDesktopWindow() }.0 as isize; (0..7u32).map(|n| Icon { owner: me, id: n, guid: GUID::zeroed(), message: 1, version: 4, tip: format!("Icon {n}"), image: Some(Rc::new(Image::new(16, 16, [40 * n as u8, 200, 255 - 30 * n as u8, 255].repeat(256)))), hidden: false, exe: String::new(), kind: [0, 0, 0, 3, 3, 8, 8][n as usize] }).collect() }
/// What an icon is for: as the user has put it, or as guessed.
pub fn kind(i: &Icon) -> usize { match cfg().kinds.get(&i.exe).map(String::as_str) { Some("hidden") => kinds::HIDDEN, Some(k) => kinds::KINDS.iter().position(|x| x.0 == k).unwrap_or(kinds::OTHER), None => i.kind } }

/// Our own menu for an icon: the right click alone belongs to its program.
pub fn arrange(n: usize, at: POINT) {
    let Some((exe, now)) = sh(|s| s.tray.get(n).map(|i| (i.exe.clone(), kind(i)))) else { return };
    let put = |k: Option<&'static str>| { let exe = exe.clone(); move || { crate::config::change(|c| match k { Some(k) => { c.kinds.insert(exe, k.into()); } None => { c.kinds.remove(&exe); } }); for b in sh(|s| [s.bars.clone(), vec![s.island]].concat()) { win::post(b, REDRAW, 0, 0); } } };
    let mut l: Vec<menu::Item> = kinds::KINDS.iter().enumerate().map(|(n, k)| menu::item(if n == now { sign::CHECK } else { "" }, k.1, put(Some(k.0)))).collect();
    l.push(menu::line());
    l.push(menu::item(sign::CLOSE, "Hide this icon", put(Some("hidden"))));
    if cfg().kinds.contains_key(&exe) { l.push(menu::item(sign::RESTART, "Where AntiBloat puts it", put(None))); }
    menu::show(l, at, true);
}
/// Programs whose icons the user has hidden.
pub fn put_away() -> Vec<String> { sh(|s| s.tray.iter().filter(|i| kind(i) == kinds::HIDDEN).map(|i| i.exe.clone()).collect()) }

/// Icons worth showing, by their place in the list, one kind after the other. The programs behind the others are gone.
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
/// Waits until the window is gone, so that whatever comes next goes to Explorer directly.
pub fn end() {
    let h = ME.swap(0, SeqCst);
    if h > 1 { win::post(HWND(h as _), WM_CLOSE, 0, 0); for _ in 0..50 { if !unsafe { IsWindow(Some(HWND(h as _))).as_bool() } { break; } std::thread::sleep(std::time::Duration::from_millis(10)); } }
    sh(|s| s.tray.clear());
}

/// Programs look for the first window of the class, so ours has to be above Explorer's.
pub fn stay_first() {
    let me = ME.load(SeqCst);
    if me < 2 { return; }
    let me = HWND(me as _);
    if unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok_and(|f| f != me) { win::place(me, RECT::default(), HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE); }
}

/// Asks Explorer for space on the screen. Not through our own window: within one process Windows hands over a bare pointer, which Explorer cannot read. So ours steps back for a moment.
pub fn ask(what: u32, d: &mut APPBARDATA) -> usize {
    let me = ME.load(SeqCst);
    if me > 1 { win::place(HWND(me as _), RECT::default(), HWND_BOTTOM, SWP_NOMOVE | SWP_NOSIZE); }
    let r = unsafe { SHAppBarMessage(what, d) };
    stay_first();
    r
}

/// Hands a click on to the program, in the way it has asked for.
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
