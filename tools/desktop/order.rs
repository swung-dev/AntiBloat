//! Run box, Win + R. Finishes the names of programs, files and folders, and remembers what was run.
use crate::{config::{self, cfg}, sys, ui::{draw::*, field::{BLINK, Did, EDIT, Field}, kit::Kit, sign, theme, win::{self, DONE, View}}};
use std::{cell::Cell, path::Path};
use windows::{Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::*, Registry::*}, UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}, core::{HSTRING, PCWSTR, PWSTR, w}};

const KNOWN: u32 = win::APP + 60; // w: Box<Vec<String>>
const FOUND: u32 = win::APP + 61; // w: Box<(turn, Vec<Line>)>
const RAN: u32 = win::APP + 62; // w: Box<Result<String, String>>
const W: f32 = 560.0;
const HEAD: f32 = 56.0;
const ROW: f32 = 36.0;
const MOST: usize = 7;

#[derive(Clone, PartialEq, Debug)]
struct Line { s: String, /** It was run before */ old: bool }
struct Order { me: HWND, scale: f32, top: i32, left: i32, surface: Surface, field: Field, list: Vec<Line>, at: Option<usize>, known: Vec<String>, hots: Vec<(Rect, usize)>, bad: Option<String>, turn: u32, /** Windows is starting it. The program takes the focus before there is an answer. */ busy: bool }
thread_local!(static OPEN: Cell<isize> = const { Cell::new(0) });

pub fn toggle() {
    let h = HWND(OPEN.get() as _);
    if !h.is_invalid() { return win::post(h, WM_CLOSE, 0, 0); }
    let s = win::screen_at(win::pointer());
    let (x, y) = ((s.all.left + s.all.right - (W * s.scale) as i32) / 2, s.all.top + (s.all.bottom - s.all.top) * 22 / 100);
    let mut style = win::floating("Hyper.Run");
    style.title = "Run";
    style.style = WS_POPUP;
    style.ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    style.rect = RECT { left: x, top: y, right: x + (W * s.scale) as i32, bottom: y + (HEAD * s.scale) as i32 };
    let Ok((h, v)) = win::open(Order { me: HWND::default(), scale: s.scale, top: y, left: x, surface: Surface::default(), field: Field::default(), list: vec![], at: None, known: vec![], hots: vec![], bad: None, turn: 0, busy: false }, style) else { return };
    OPEN.set(h.0 as isize);
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
        let t = theme();
        let v = t.back.mix(t.strong, 0.14).0;
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &COLORREF((v >> 16 & 0xFF) | (v & 0xFF00) | (v & 0xFF) << 16) as *const _ as _, 4);
    }
    { let mut v = v.borrow_mut(); v.me = h; v.look(); }
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::focus(h);
    Field::beat(h, true);
    if !crate::DRY { let me = h.0 as isize; std::thread::spawn(move || win::post(HWND(me as _), KNOWN, Box::into_raw(Box::new(known())) as usize, 0)); }
}

/// Everything that can be started by its name: App Paths, and what lies in the folders of PATH
fn known() -> Vec<String> {
    let mut l = vec![];
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut k = HKEY::default();
            if RegOpenKeyExW(root, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths"), None, KEY_READ, &mut k).is_err() { continue; }
            for n in 0.. { let (mut b, mut z) = ([0u16; 256], 256); if RegEnumKeyExW(k, n, Some(PWSTR(b.as_mut_ptr())), &mut z, None, None, None, None).is_err() { break; } l.push(String::from_utf16_lossy(&b[..z as usize])); }
            let _ = RegCloseKey(k);
        }
    }
    for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        // A folder in the network could take its time
        if d.to_string_lossy().starts_with(r"\\") { continue; }
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); if n.rsplit_once('.').is_some_and(|e| ["exe", "msc", "cpl", "bat", "cmd"].iter().any(|x| e.1.eq_ignore_ascii_case(x))) { l.push(n); } }
    }
    for n in &mut l { if let Some(s) = n.get(..n.len().saturating_sub(4)).filter(|_| n.to_lowercase().ends_with(".exe")) { *n = s.to_string(); } }
    l.sort_by_key(|n| n.to_lowercase());
    l.dedup_by_key(|n| n.to_lowercase());
    l
}
fn expand(s: &str) -> String { let mut b = [0u16; 4096]; let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) }; if n == 0 || n > 4096 { s.into() } else { String::from_utf16_lossy(&b[..n as usize - 1]) } }
fn is_path(s: &str) -> bool { let s = s.trim_start_matches('"'); s.contains('\\') && !s.contains("://") }
/// What a path can go on with, folders first
fn paths(typed: &str) -> Vec<Line> {
    let t = typed.trim_start_matches('"');
    let Some(cut) = t.rfind('\\') else { return vec![] };
    let (dir, start) = (&t[..=cut], t[cut + 1..].to_lowercase());
    let mut l: Vec<(bool, String)> = std::fs::read_dir(expand(dir)).into_iter().flatten().flatten().filter_map(|f| {
        use std::os::windows::fs::MetadataExt;
        let n = f.file_name().to_string_lossy().to_string();
        let m = f.metadata().ok()?;
        (n.to_lowercase().starts_with(&start) && (m.file_attributes() & 2 == 0 || !start.is_empty())).then_some((!m.is_dir(), n))
    }).collect();
    l.sort_by_key(|x| (x.0, x.1.to_lowercase()));
    l.into_iter().take(MOST).map(|(file, n)| Line { s: format!("{dir}{n}{}", if file { "" } else { "\\" }), old: false }).collect()
}
/// Names that begin like this, those that were run before come first
fn names(typed: &str, known: &[String], old: &[String]) -> Vec<Line> {
    let t = typed.trim().to_lowercase();
    let mut l: Vec<Line> = old.iter().filter(|o| t.is_empty() || o.to_lowercase().starts_with(&t)).map(|s| Line { s: s.clone(), old: true }).collect();
    if !t.is_empty() { l.extend(known.iter().filter(|k| k.to_lowercase().starts_with(&t) && !old.iter().any(|o| o.eq_ignore_ascii_case(k))).map(|s| Line { s: s.clone(), old: false })); }
    l.retain(|x| !x.s.eq_ignore_ascii_case(typed.trim()));
    l.truncate(MOST);
    l
}
/// Ours instead of a program that is not there, or that they replace. The rest of the line goes along.
fn ours(what: &str, there: impl Fn(&str) -> bool) -> Option<&'static str> {
    let w = what.to_lowercase();
    match w.strip_suffix(".exe").unwrap_or(&w) { "taskmgr" if cfg().on("key_tasks") => Some("--tasks"), "notepad" if cfg().on("notepad") => Some("--edit"), "wt" if !there("wt") => Some("--term"), _ => None }
}
/// The program, and what goes along with it
fn parts(typed: &str) -> (String, String) {
    let t = expand(typed.trim());
    let bare = t.trim_matches('"');
    // A whole path with blanks needs no quotation marks here
    if t.contains("://") || t.to_lowercase().starts_with("www.") || t.to_lowercase().starts_with("shell:") || is_path(&t) && Path::new(bare).exists() { return (bare.into(), String::new()); }
    crate::settings::split(&t)
}
/// Blocks for as long as Windows asks for permission
fn run(typed: &str, admin: bool) -> Result<(), String> {
    let (what, args) = parts(typed);
    if what.is_empty() { return Ok(()); }
    let there = |n: &str| unsafe { let mut b = [0u16; 512]; windows::Win32::Storage::FileSystem::SearchPathW(None, &HSTRING::from(n), w!(".exe"), Some(&mut b), None) > 0 };
    if !admin && Path::new(&what).is_dir() && cfg().on("files_dock") { sys::ourselves(&format!("--files \"{}\"", what.trim_end_matches('\\'))); return Ok(()); }
    let me = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let (what, args) = match ours(&what, there) { Some(o) => (me, format!("{o} {args}")), None => (what, args) };
    let (file, line, home) = (HSTRING::from(&what), HSTRING::from(&args), HSTRING::from(std::env::var_os("USERPROFILE").unwrap_or_default()));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC, lpVerb: if admin { w!("runas") } else { PCWSTR::null() }, lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(line.as_ptr()), lpDirectory: PCWSTR(home.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    match unsafe { ShellExecuteExW(&mut i) } {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Err("Permission was declined".into()),
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() || e.code() == ERROR_PATH_NOT_FOUND.to_hresult() => Err(format!("Nothing is called \"{what}\"")),
        Err(e) => Err(e.message()),
    }
}

impl Order {
    /// Another text: what it could become
    fn look(&mut self) {
        self.at = None;
        self.turn += 1;
        if is_path(&self.field) {
            let (t, me, turn) = (self.field.to_string(), self.me.0 as isize, self.turn);
            // A drive that sleeps, or one in the network, does not hold up the typing
            if crate::DRY { self.list = paths(&t); } else { std::thread::spawn(move || win::post(HWND(me as _), FOUND, Box::into_raw(Box::new((turn, paths(&t)))) as usize, 0)); }
        } else { self.list = names(&self.field, &self.known, &cfg().runs); }
        self.paint();
    }
    fn paint(&mut self) {
        let h = HEAD + if self.list.is_empty() { 0.0 } else { self.list.len() as f32 * ROW + 8.0 } + if self.bad.is_some() { 32.0 } else { 0.0 };
        let (w, hh) = ((W * self.scale) as i32, (h * self.scale).round() as i32);
        if (w, hh) != (self.surface.w, self.surface.h) { self.surface.size(w, hh); win::place(self.me, RECT { left: self.left, top: self.top, right: self.left + w, bottom: self.top + hh }, HWND_TOPMOST, SET_WINDOW_POS_FLAGS(0)); }
        let t = theme().whole();
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::<usize>::new(c, t, self.at);
            c.glyph("\u{E756}", rect(10.0, 0.0, 40.0, HEAD), 16.0, t.ash);
            self.field.draw(c, &t, rect(54.0, 11.0, W - 74.0, 34.0), text(16.0), "A program, a folder or an address", true);
            let mut y = HEAD;
            if let Some(b) = &self.bad { k.say(b, rect(54.0, y - 8.0, W - 74.0, 26.0), text(12.5), t.bad); y += 24.0; }
            for (n, l) in self.list.iter().enumerate() {
                let r = rect(8.0, y + n as f32 * ROW, W - 16.0, ROW - 2.0);
                let on = self.at == Some(n);
                if on { c.round(r, k.round(8.0), t.raised); }
                c.glyph(if l.old { "\u{E81C}" } else if l.s.ends_with('\\') { sign::FOLDER } else { "\u{E7AC}" }, rect(r.x + 4.0, r.y, 34.0, r.h), 13.0, t.ash);
                // The end of a long path says more than its beginning
                let mut s = l.s.clone();
                if width(&s, text(13.5)) > r.w - 70.0 { while width(&s, text(13.5)) > r.w - 86.0 { s.remove(0); } s.insert(0, '\u{2026}'); }
                k.say(&s, rect(r.x + 46.0, r.y, r.w - 60.0, r.h), if on { medium(13.5) } else { text(13.5) }, t.strong);
                k.hot(r, n);
            }
            self.hots = k.hots.take();
        });
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn hit(&self, l: LPARAM) -> Option<usize> { let at = win::spot(l, self.scale); self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) }
    /// The chosen line, otherwise what was typed
    fn order(&self) -> String { self.at.and_then(|n| self.list.get(n)).map_or(self.field.to_string(), |l| l.s.clone()) }
    fn go(&mut self, admin: bool) {
        let t = self.order().trim().to_string();
        if t.is_empty() { return; }
        if crate::DRY { return self.ran(Ok(t)); }
        if std::mem::replace(&mut self.busy, true) { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let r = run(&t, admin).map(|_| t); win::post(HWND(me as _), RAN, Box::into_raw(Box::new(r)) as usize, 0); });
    }
    fn ran(&mut self, r: Result<String, String>) {
        self.busy = false;
        match r {
            Ok(t) => { config::change(|c| { c.runs.retain(|r| *r != t); c.runs.insert(0, t); c.runs.truncate(30); }); win::post(self.me, WM_CLOSE, 0, 0); }
            // Out of sight, so there is nobody to tell
            Err(_) if !win::visible(self.me) => win::post(self.me, WM_CLOSE, 0, 0),
            Err(e) => { self.bad = Some(e); self.paint(); }
        }
    }
    fn typed(&mut self, d: Did) { if d == Did::Changed { self.bad = None; self.look(); } else { self.paint(); } }
}
impl View for Order {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            KNOWN => { self.known = *unsafe { Box::from_raw(w.0 as *mut Vec<String>) }; if !is_path(&self.field) { self.look(); } }
            FOUND => { let (turn, l) = *unsafe { Box::from_raw(w.0 as *mut (u32, Vec<Line>)) }; if turn == self.turn { self.list = l; self.paint(); } }
            RAN => { let r = *unsafe { Box::from_raw(w.0 as *mut Result<String, String>) }; self.ran(r); }
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_SIZE if super::asked() => self.paint(),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => { if self.busy { win::hide(self.me); } else { win::post(self.me, WM_CLOSE, 0, 0); } return None; }
            WM_TIMER if w.0 == BLINK => self.paint(),
            WM_MOUSEMOVE => { if self.field.dragging() { self.field.drag(win::spot(l, self.scale).0); self.paint(); return DONE; }
                if let Some(n) = self.hit(l) && self.at != Some(n) { self.at = Some(n); self.paint(); } win::tell_when_left(self.me); }
            WM_MOUSELEAVE => {}
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let p = win::spot(l, self.scale); if p.1 < HEAD { self.field.down(p.0, m == WM_LBUTTONDBLCLK); unsafe { SetCapture(self.me); } self.paint(); } }
            WM_LBUTTONUP => { unsafe { let _ = ReleaseCapture(); } if self.field.dragging() { self.field.up(); } else if let Some(n) = self.hit(l) { self.at = Some(n); self.go(false); } }
            WM_KEYDOWN => {
                let (k, n) = (VIRTUAL_KEY(w.0 as u16), self.list.len());
                match k {
                    VK_ESCAPE => win::post(self.me, WM_CLOSE, 0, 0),
                    VK_RETURN => self.go(win::held(VK_CONTROL) && win::held(VK_SHIFT)),
                    VK_DOWN if n > 0 => { self.at = Some(self.at.map_or(0, |a| (a + 1) % n)); self.paint(); }
                    VK_UP if n > 0 => { self.at = Some(self.at.map_or(n - 1, |a| (a + n - 1) % n)); self.paint(); }
                    VK_TAB => if let Some(l) = self.list.get(self.at.unwrap_or(0)).cloned() { self.field.put(&l.s); self.look(); },
                    // One that is not wanted in the list any more
                    VK_DELETE if self.at.is_some_and(|a| self.list.get(a).is_some_and(|l| l.old)) => { let s = self.order(); config::change(|c| c.runs.retain(|r| *r != s)); self.look(); }
                    _ => { let me = self.me; let d = self.field.key(k, me); if d == Did::No { return None; } self.typed(d); }
                }
            }
            WM_CHAR => { let d = self.field.char(w.0 as u32); if d != Did::No { self.typed(d); } }
            EDIT => { let me = self.me; let d = self.field.command(w.0, me); self.typed(d); }
            WM_DESTROY => { OPEN.set(0); return None; }
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR { if win::spot(l, self.scale).1 < HEAD { IDC_IBEAM } else { win::hand(self.hit(l).is_some()) } }
    fn touched(&mut self) { self.paint(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn with(f: impl FnOnce(&mut Order)) { let v = win::find(HWND(OPEN.get() as _)).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Order) }) }
    #[test]
    fn names_and_paths() {
        let (known, old) = (["calc", "charmap", "cmd", "notepad"].map(String::from), ["cmd /k dir", "CALC"].map(String::from));
        let s = |l: Vec<Line>| l.into_iter().map(|l| l.s).collect::<Vec<_>>();
        assert_eq!(s(names("c", &known, &old)), ["cmd /k dir", "CALC", "charmap", "cmd"]);
        assert_eq!((s(names("", &known, &old)), s(names("cmd", &known, &old))), (vec!["cmd /k dir".into(), "CALC".into()], vec!["cmd /k dir".to_string()]));
        let l = s(paths(r"%SystemRoot%\sys"));
        assert!(l.contains(&r"%SystemRoot%\System32\".to_string()) && l.iter().all(|x| x.to_lowercase().starts_with(r"%systemroot%\sys")), "{l:?}");
        assert!(paths(r"C:\no such folder\x").is_empty() && paths("x").is_empty());
        assert_eq!(parts(r#""C:\Windows\explorer.exe" /e"#), (r"C:\Windows\explorer.exe".into(), "/e".into()));
        assert_eq!((parts(r"%SystemRoot%\System32"), parts("https://a.b/c d"), parts("ping -t x")), ((expand(r"%SystemRoot%\System32"), "".into()), ("https://a.b/c d".into(), "".into()), ("ping".into(), "-t x".into())));
        assert_eq!((ours("WT.exe", |_| false), ours("wt", |_| true), ours("cmd", |_| false)), (Some("--term"), None, None));
        let k = known_now();
        assert!(k.iter().any(|n| n.eq_ignore_ascii_case("cmd")) && k.iter().any(|n| n.eq_ignore_ascii_case("services.msc")), "{}", k.len());
    }
    fn known_now() -> Vec<String> { let t = std::time::Instant::now(); let l = known(); println!("{} names in {:?}", l.len(), t.elapsed()); l }
    #[test]
    fn typed_and_run() {
        monkey::apart("order");
        monkey::furnish(true, "dark");
        monkey::no_keys();
        config::change(|c| c.runs = vec!["regedit".into(), "cmd".into()]);
        toggle();
        let h = HWND(OPEN.get() as _);
        let key = |k: VIRTUAL_KEY| unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); };
        with(|o| { assert_eq!(o.list.len(), 2); o.known = vec!["calc".into(), "cmdkey".into()]; });
        for c in "cm".chars() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
        with(|o| assert_eq!(o.list.iter().map(|l| l.s.as_str()).collect::<Vec<_>>(), ["cmd", "cmdkey"]));
        for k in [VK_DOWN, VK_DOWN, VK_TAB] { key(k); }
        with(|o| { assert_eq!(&*o.field.to_string(), "cmdkey"); o.ran(Err("Nothing is called \"cmdkey\"".into())); let l = monkey::smudges(|| o.paint()); assert!(l.is_empty(), "{l:?}"); });
        key(VK_RETURN);
        monkey::pump(40);
        assert_eq!((OPEN.get(), cfg().runs.first().map(String::as_str)), (0, Some("cmdkey")));
        // The program is in front before Windows has answered: the box is out of sight, and still remembers it
        config::change(|c| { c.runs.remove(0); });
        toggle();
        let h = HWND(OPEN.get() as _);
        with(|o| { o.busy = true; o.message(WM_ACTIVATE, WPARAM(0), LPARAM(0)); });
        monkey::pump(20);
        assert!(OPEN.get() != 0 && !win::visible(h));
        with(|o| o.ran(Ok("cmdkey".into())));
        monkey::pump(40);
        assert_eq!((OPEN.get(), cfg().runs.first().map(String::as_str)), (0, Some("cmdkey")));
        // One is forgotten
        toggle();
        let h = HWND(OPEN.get() as _);
        for k in [VK_DOWN, VK_DELETE] { unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); } }
        assert_eq!(cfg().runs, ["regedit", "cmd"]);
        toggle();
        monkey::pump(40);
        assert_eq!(OPEN.get(), 0);
    }
    #[test]
    #[ignore = "only draws"]
    fn look() {
        monkey::apart("orderlook");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            config::change(|c| c.runs = vec!["services.msc".into(), r"D:\Videos\Recordings".into(), "https://github.com".into()]);
            toggle();
            with(|o| { o.known = vec!["sc".into(), "schtasks".into(), "setx".into(), "sfc".into(), "shutdown".into(), "systeminfo".into()]; o.field.put("s"); o.look(); o.at = Some(0); o.paint(); o.surface.save(&format!("run-{theme}.bmp")); o.field.put(r"C:\Windows\S"); o.look(); o.bad = Some("Nothing is called \"x\"".into()); o.paint(); o.surface.save(&format!("run-path-{theme}.bmp")); });
            toggle();
            monkey::pump(40);
        }
    }
}
