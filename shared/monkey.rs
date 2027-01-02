//! Random input for tests, on a separate invisible desktop (`DRY`).
use crate::{config, shell::sh, ui::{draw::Image, win::{self, Screen}}};
use std::rc::Rc;
use windows::{
    Win32::{Foundation::*, System::StationsAndDesktops::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
    core::HSTRING,
};

/// The keys that somebody holds down while the tests run are not meant for them
pub fn no_keys() { unsafe { let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetKeyboardState(&[0u8; 256]); } }
/// Gives this test, which has a thread of its own, an invisible desktop of its own, and closes those of the tests that have ended. Only a few are ever open at once: with hundreds of them the drawing process of Windows gets slow, and stays so.
pub fn apart(name: &str) {
    use windows::Win32::System::Threading::*;
    /// Thread and its desktop. A thread takes its windows along when it ends, and only then can the desktop be closed.
    static OPEN: std::sync::Mutex<Vec<(isize, isize)>> = std::sync::Mutex::new(vec![]);
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        open.retain(|(t, d)| {
            // One that something still uses, such as a program that is just ending, stays for the next time
            let gone = WaitForSingleObject(HANDLE(*t as _), 0) == WAIT_OBJECT_0 && CloseDesktop(HDESK(*d as _)).is_ok();
            if gone { let _ = CloseHandle(HANDLE(*t as _)); }
            !gone
        });
        let d = CreateDesktopW(&HSTRING::from(format!("Hyper test {name} {}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).expect("no desktop");
        // Must come first: SetThreadDesktop fails once the thread owns a window, and COM creates one
        SetThreadDesktop(d).expect("no way to it");
        open.push((OpenThread(THREAD_SYNCHRONIZE, false, GetCurrentThreadId()).expect("no thread").0 as isize, d.0 as isize));
        drop(open);
        let _ = windows::Win32::System::Ole::OleInitialize(None);
    }
    no_keys();
}
/// Without a console window, which would flash up on the real desktop
pub fn hidden(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new(program); c.creation_flags(0x0800_0000); c }
/// Seeded random numbers
pub struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n.max(1) as u64) as usize }
    pub fn one<T: Copy>(&mut self, l: &[T]) -> T { l[self.roll(l.len())] }
}
pub fn pump(ms: u64) {
    let t = std::time::Instant::now();
    loop {
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message != WM_QUIT { DispatchMessageW(&m); } } }
        if t.elapsed().as_millis() >= ms as u128 { return; }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}
/// Saves the open menu as a picture and closes it, see `AB_SHOW`
pub fn menu(name: &str) {
    let m = unsafe { FindWindowW(windows::core::w!("Hyper.Menu"), None) }.unwrap_or_else(|_| panic!("no menu: {name}"));
    unsafe { std::env::set_var("AB_SHOW", format!("menus/{name}-")); }
    for _ in 0..30 { pump(8); if let Some(v) = win::find(m) { v.borrow_mut().frame(); } }
    unsafe { std::env::remove_var("AB_SHOW"); }
    win::close(m);
}
/// Awkward names
pub const ODD: [&str; 12] = ["", " ", "a", "Ünïcödé Ñame — ™", "👩‍💻🏽 emoji 👨‍👩‍👧‍👦", "שלום עולם", "العربية", "中文字体测试程序名称很长很长很长很长很长", "Averyveryveryverylongnamewithoutanyspaceinitthatgoesonandonandonandonforever", "A very long name with many many words in it that has to be cut somewhere in the middle", "tab\tand\nline", "\u{202E}reversed"];

const KEYS: [VIRTUAL_KEY; 41] = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_TAB, VK_RETURN, VK_SPACE, VK_BACK, VK_DELETE, VK_INSERT, VK_F2, VK_F3, VK_F4, VK_F5, VK_A, VK_C, VK_X, VK_V, VK_Z, VK_Y, VK_T, VK_W, VK_L, VK_F, VK_H, VK_N, VK_R, VK_1, VK_2, VK_9, VK_D, VK_APPS, VK_F10, VK_E, VK_ESCAPE, VK_F6, VK_F11];

thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
pub fn play(h: HWND, (w, hh): (i32, i32), seed: u64, steps: usize) {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut at = (0i32, 0i32);
    let send = |m: u32, w: usize, l: isize| unsafe { let t = std::time::Instant::now(); SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(l))); if t.elapsed().as_millis() > 900 { println!("slow: {} ms, message {m:#x} w {w:#x}, {}", t.elapsed().as_millis(), LAST.with(|l| l.borrow().clone())); } };
    for n in 0..steps {
        if !unsafe { IsWindow(Some(h)) }.as_bool() { return; }
        let mut k = [0u8; 256];
        if d.roll(5) == 0 { k[VK_CONTROL.0 as usize] = 0x80; }
        if d.roll(6) == 0 { k[VK_SHIFT.0 as usize] = 0x80; }
        // Mostly near the last position, sometimes outside
        at = match d.roll(6) { 0..=3 => (d.roll(w as usize) as i32, d.roll(hh as usize) as i32), 4 => (at.0 + d.roll(30) as i32 - 15, at.1 + d.roll(30) as i32 - 15), _ => (d.roll(4000) as i32 - 1000, d.roll(3000) as i32 - 1000) };
        let l = (at.0 as u16 as isize) | (at.1 as u16 as isize) << 16;
        let what = d.roll(24);
        // Printed when it hangs or panics
        LAST.with(|l| *l.borrow_mut() = format!("{} seed {seed} step {n}: {what} at {at:?}", win::class_of(h)));
        if (6..=9).contains(&what) { k[VK_LBUTTON.0 as usize] = 0x80; }
        unsafe { let _ = SetKeyboardState(&k); }
        match what {
            0..=5 => send(WM_MOUSEMOVE, 0, l),
            6 => { send(WM_LBUTTONDOWN, 1, l); send(WM_LBUTTONUP, 0, l); }
            7 => { send(WM_LBUTTONDOWN, 1, l); for _ in 0..4 { let (x, y) = (at.0 + d.roll(200) as i32 - 100, at.1 + d.roll(200) as i32 - 100); send(WM_MOUSEMOVE, 1, (x as u16 as isize) | (y as u16 as isize) << 16); } send(WM_LBUTTONUP, 0, l); }
            8 => { send(WM_LBUTTONDOWN, 1, l); send(WM_LBUTTONUP, 0, l); send(WM_LBUTTONDBLCLK, 1, l); send(WM_LBUTTONUP, 0, l); }
            9 => send(WM_LBUTTONUP, 0, l),
            10 => send(WM_MBUTTONUP, 0, l),
            11 => send(WM_RBUTTONUP, 0, l),
            12 | 13 => { let by = d.one(&[120i32, -120, 1, -1, 12000, -12000]); send(WM_MOUSEWHEEL, (by as i16 as u16 as usize) << 16, l); }
            14 => send(win::LEFT, 0, 0),
            15 => send(WM_SETCURSOR, h.0 as usize, HTCLIENT as isize),
            16..=18 => send(if d.roll(9) == 0 { WM_SYSKEYDOWN } else { WM_KEYDOWN }, d.one(&KEYS).0 as usize, 0),
            19 | 20 => for c in d.one(&["song", "x", "👍🏽", "e\u{301}", "\u{7}", "שלום", "C:\\Windows", "....", "\"", "%TEMP%", "   "]).encode_utf16() { send(WM_CHAR, c as usize, 0); },
            // Lone surrogate
            21 => send(WM_CHAR, d.one(&[0xD83Dusize, 0xDC4D, 0, 0xFFFF]), 0),
            22 => { let t = d.one(&[1usize, 2, 31, 973]); send(WM_TIMER, t, 0); }
            _ => pump(0),
        }
        if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { v.frame(); }
        // Popups get input too, then close
        if n % 7 == 0 { menus(&mut d); }
        if n % 40 == 0 { pump(2); }
    }
    unsafe { let _ = SetKeyboardState(&[0u8; 256]); }
}
fn menus(d: &mut Dice) {
    while let Ok(m) = unsafe { FindWindowW(&HSTRING::from("Hyper.Menu"), None) } {
        let send = |k: u32, w: usize, l: isize| unsafe { SendMessageW(m, k, Some(WPARAM(w)), Some(LPARAM(l))); };
        for _ in 0..3 { send(WM_KEYDOWN, d.one(&[VK_DOWN, VK_UP, VK_TAB]).0 as usize, 0); }
        if d.roll(3) == 0 { send(WM_KEYDOWN, VK_RETURN.0 as usize, 0); } else { let l = (30 + d.roll(120) as isize) | (20 + d.roll(300) as isize) << 16; send(WM_MOUSEMOVE, 0, l); send(WM_LBUTTONUP, 0, l); }
        pump(0);
        unsafe { if IsWindow(Some(m)).as_bool() { let _ = DestroyWindow(m); } }
    }
}

/// Folder of generated pictures for the readme, under a neutral path
pub struct Album(pub std::path::PathBuf);
impl Album {
    pub fn new(name: &str) -> Album {
        use crate::ui::wall;
        let d = std::path::PathBuf::from(std::env::var_os("PUBLIC").unwrap_or(r"C:\Users\Public".into())).join(name);
        assert!(!d.exists(), "{} is there already", d.display());
        std::fs::create_dir(&d).unwrap();
        for (n, (kind, file)) in [("peaks", "Morning hills"), ("dunes", "Blue dunes"), ("hole", "Far away"), ("saturn", "Rings"), ("smoke", "Quiet"), ("planet", "Last light"), ("silk", "Rose silk"), ("chrome", "Mercury")].into_iter().enumerate() {
            let p = wall::paint(kind, 1280, 800, n as u32 * 7 + 3, wall::Inks { light: [0xFFFFFF, 0x9CC2FF, 0xFFC98A, 0xFFE2B8, 0xFFFFFF, 0xFFB27A, 0xFFA9C4, 0xFFFFFF][n], white: false });
            crate::viewer::picture::save((p.w, p.h, &p.data), &d.join(format!("{file}.jpg"))).unwrap();
            let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_796_000_000 - n as u64 * 93_700);
            std::fs::File::options().write(true).open(d.join(format!("{file}.jpg"))).unwrap().set_modified(t).unwrap();
        }
        Album(d)
    }
}
impl Drop for Album { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
/// Paints and returns every text with its place. `true`: an icon
pub fn texts(paint: impl FnOnce()) -> Vec<(crate::ui::draw::Rect, bool, String)> {
    use crate::ui::draw::TEXTS;
    TEXTS.with_borrow_mut(|t| *t = Some(vec![]));
    paint();
    TEXTS.with_borrow_mut(|t| t.take()).unwrap_or_default()
}
/// Paints and returns overlapping texts
pub fn smudges(paint: impl FnOnce()) -> Vec<String> {
    let l = texts(paint);
    let mut out = vec![];
    for (n, a) in l.iter().enumerate() { for b in &l[n + 1..] {
        let (w, h) = (a.0.right().min(b.0.right()) - a.0.x.max(b.0.x), a.0.bottom().min(b.0.bottom()) - a.0.y.max(b.0.y));
        if w > 2.0 && h > 2.0 && !(a.1 && b.1) { out.push(format!("\"{}\" and \"{}\": {w:.0} x {h:.0} at {:.0}, {:.0}", a.2.chars().take(30).collect::<String>(), b.2.chars().take(30).collect::<String>(), b.0.x, b.0.y)); }
    } }
    out
}
/// Returns overlapping click areas. `may`: pairs that are allowed to nest.
pub fn collisions<T: std::fmt::Debug + PartialEq>(l: &[(crate::ui::draw::Rect, T)], may: impl Fn(&T, &T) -> bool) -> Vec<String> {
    let mut out = vec![];
    for (n, a) in l.iter().enumerate() { for b in &l[n + 1..] {
        let (w, h) = (a.0.right().min(b.0.right()) - a.0.x.max(b.0.x), a.0.bottom().min(b.0.bottom()) - a.0.y.max(b.0.y));
        if w > 1.0 && h > 1.0 && a.1 != b.1 && !may(&a.1, &b.1) && !may(&b.1, &a.1) { out.push(format!("{:?} and {:?}: {w:.0} x {h:.0}", a.1, b.1)); }
    } }
    out
}
pub fn seen(h: HWND) -> Image { crate::ui::draw::SHOWN.with_borrow(|s| s.as_ref().and_then(|s| s.get(&(h.0 as isize))).map(|(w, h, p)| Image::new(*w as u32, *h as u32, p.clone()))).expect("nothing shown") }

/// Fills the shell state with odd names
pub fn furnish(linux: bool, theme: &str) -> Screen {
    crate::ui::draw::SHOWN.with_borrow_mut(|s| { s.get_or_insert_default(); });
    config::set_for_test("design", if linux { "linux" } else { "clean" });
    if let Ok(a) = std::env::var("AB_ACCENT") { config::set_for_test("accent", &a); }
    // Another template, with Start and panel of the kind that is asked for
    if std::env::var_os("AB_DESIGN").is_some() { config::set_for_test("style", if linux { "linux" } else { "clean" }); }
    // Tests choose material and letters themselves
    if std::env::var_os("AB_DESIGN").is_none() { for (k, v) in [("material", "solid"), ("font", ""), ("desk_icons", "off"), ("music_show", "bars")] { config::set_for_test(k, v); } }
    config::set_for_test("theme", theme);
    if let Ok(f) = std::env::var("AB_FONT") { config::set_for_test("font", &f); }
    let apps: Vec<crate::sys::apps::App> = (0..90).map(|n| crate::sys::apps::App { id: format!("test.app{n}"), name: format!("{}{}", ODD[n % ODD.len()], if n < 12 { String::new() } else { n.to_string() }), target: String::new(), kind: n % 13 }).collect();
    sh(|s| {
        s.apps = Rc::new(apps);
        s.song.title = ODD[8].into(); s.song.artist = ODD[4].into(); s.song.album = ODD[7].into(); s.song.length = 200.0; s.song.at = 500.0; s.song.can_seek = true; s.song.playing = true;
        s.cover = Some(Rc::new(Image::new(3, 5, vec![200; 60])));
        s.battery = Some((3, false)); s.volume = Some((7.5, false)); s.returned = 99;
        s.load.cpu = f32::NAN; s.load.ram = 3.0; s.load.gpu = Some(-1.0);
    });
    use crate::sys::{bridge::{self, Link, Track}, discord::{Call, Person, Seen}};
    sh(|s| {
        s.song.player = "Spotify".into();
let call = |n: isize| Call { window: n, client: ODD[n as usize + 6].into(), name: ODD[8].into(), place: ODD[4].into(), fresh: n == 1, since: Some(std::time::Instant::now()), ping: 23, people: (0..12).map(|n| Person { name: ODD[n].into(), mute: n % 3 == 0, deaf: n % 5 == 0, speaks: n % 4 == 1, live: n % 4 == 0, me: n == 2 }).collect(), ..Default::default() };
        s.calls = Seen { ready: true, clients: vec![ODD[7].into(), ODD[8].into()], calls: vec![call(1), call(2)] };
    });
    bridge::set_for_test(Link { on: true, shown: true, volume: Some((0.7, false)), uri: "u".into(), liked: Some(true), next: (0..30).map(|n| Track { uri: n.to_string(), uid: String::new(), title: ODD[n % ODD.len()].into(), by: ODD[(n + 5) % ODD.len()].into() }).collect(), words: Some(("u".into(), (0..60).map(|n| (n as f64 * 3.0, ODD[n % ODD.len()].to_string())).collect())) });
    config::change(|c| { c.pins = Some((0..14).map(|n| format!("test.app{n}")).chain(["gone.app".into()]).collect()); c.start = c.pins.clone(); });
    Screen { scale: 1.0, ..win::screens().first().copied().unwrap_or(win::screen_at(POINT::default())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Many tests one after another leave no desktops behind
    #[test]
    fn a_desktop_goes_with_its_test() {
        extern "system" fn each(name: windows::core::PCWSTR, l: LPARAM) -> windows::core::BOOL { unsafe { (*(l.0 as *mut Vec<String>)).push(name.to_string().unwrap_or_default()); } true.into() }
        let ours = || { let mut l: Vec<String> = vec![]; unsafe { let _ = EnumDesktopsW(Some(GetProcessWindowStation().unwrap()), Some(each), LPARAM(&mut l as *mut _ as isize)); } l.into_iter().filter(|n| n.starts_with("Hyper test many ") && n.ends_with(&format!(" {}", std::process::id()))).count() };
        let mut most = 0;
        for n in 0..30 {
            std::thread::spawn(move || { apart(&format!("many {n}")); let h = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("STATIC"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None) }; assert!(h.is_ok()); pump(1); }).join().unwrap();
            most = most.max(ours());
        }
        assert!((1..=3).contains(&most), "{most}");
    }
}
