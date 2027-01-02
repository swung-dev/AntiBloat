//! Command Prompt, PowerShell and everything else in the classic console. New windows take their 16 colours from the registry, open ones have their own.
//! Runs as `--consoles`, because a process can only visit another console if it has none itself, and leaves with it if that closes.
use super::reg::{self, Raw, Root};
use crate::ui::draw::Color;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
use windows::{
    Win32::{Foundation::*, Storage::FileSystem::*, System::{Console::*, Threading::*}, UI::WindowsAndMessaging::*},
    core::w,
};

const KEY: &str = "Console";
/// Colours of Windows for entries that are not in the registry. All of them are 0xBBGGRR here.
const USUAL: Table = [0x0C0C0C, 0xDA3700, 0x0EA113, 0xDD963A, 0x1F0FC5, 0x981788, 0x009CC1, 0xCCCCCC, 0x767676, 0xFF783B, 0x0CC616, 0xD6D661, 0x5648E7, 0x9E00B4, 0xA5F1F9, 0xF2F2F2];
type Table = [u32; 16];
fn name(n: usize) -> String { format!("ColorTable{n:02}") }

/// What was there before. Written before anything changes.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Notes { /** Key -> entry -> previous and new value */ keys: BTreeMap<String, BTreeMap<String, (Option<u32>, u32)>>, /** Window -> process and its colours */ open: BTreeMap<isize, (u32, Table)> }
fn note() -> PathBuf { crate::config::home().join("consoles.json") }
fn load() -> Notes { std::fs::read_to_string(note()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
impl Notes {
    fn save(&self) -> bool {
        if self.keys.is_empty() && self.open.is_empty() { let _ = std::fs::remove_file(note()); return true; }
        let _ = std::fs::create_dir_all(crate::config::home());
        crate::config::write_whole(&note(), serde_json::to_string(self).unwrap_or_default().as_bytes()).is_ok()
    }
    /// The colours a window had before. One that opened with ours has never had others, so they come from the registry.
    fn before(&self, h: isize, id: u32, now: Table) -> Table {
        if let Some((_, t)) = self.open.get(&h).filter(|o| o.0 == id) { return *t; }
        std::array::from_fn(|n| self.keys.values().filter_map(|k| k.get(&name(n))).find(|v| v.1 == now[n]).map_or(now[n], |v| v.0.unwrap_or(USUAL[n])))
    }
}
pub fn left() -> bool { note().exists() }

/// Background and text trade places. The other colours get darker until they can be read, and so can text on them.
fn turned(n: usize, c: u32, (back, ink): (Color, Color)) -> u32 {
    let swap = |c: u32| (c & 255) << 16 | (c & 0xFF00) | c >> 16 & 255;
    // The two of the blue PowerShell window
    if n == 0 || c == 0x562401 { return swap(back.0); }
    if n == 7 || n == 15 || c == 0xF0EDEE { return swap(ink.0); }
    swap(Color(swap(c), 1.0).seen(back, 4.5).0)
}

/// Below `top` are the keys of single programs. They only have what differs.
fn registry(notes: &mut Notes, top: &str, to: (Color, Color)) {
    let mut l = vec![];
    for key in std::iter::once(top.to_string()).chain(reg::keys(Root::User, top).into_iter().map(|k| format!("{top}\\{k}"))) {
        for (n, usual) in USUAL.into_iter().enumerate() {
            let now = reg::dword(Root::User, &key, &name(n));
            let old = match notes.keys.get(&key).and_then(|k| k.get(&name(n))) { Some((old, new)) if now == Some(*new) => *old, _ => now };
            if old.is_none() && key != top { continue; }
            let new = turned(n, old.unwrap_or(usual), to);
            notes.keys.entry(key.clone()).or_default().insert(name(n), (old, new));
            if now != Some(new) { l.push((key.clone(), n, new)); }
        }
    }
    if !notes.save() { return; }
    for (key, n, new) in l { if let Err(e) = reg::write(Root::User, &key, &name(n), &Raw::dword(new)) { crate::log(&format!("consoles: {e}")); } }
}
/// Entries the user has changed since stay
fn registry_back(notes: &mut Notes) {
    for (key, l) in std::mem::take(&mut notes.keys) { for (n, (old, new)) in l {
        if reg::dword(Root::User, &key, &n) != Some(new) { continue; }
        let _ = match old { Some(v) => reg::write(Root::User, &key, &n, &Raw::dword(v)).map(|_| ()), None => reg::remove(Root::User, &key, &n) };
    } }
}

/// Visits the open consoles. Those of an administrator don't let us in.
fn each(mut f: impl FnMut(isize, u32, HANDLE)) {
    unsafe {
        let mut h = HWND::default();
        while let Ok(next) = FindWindowExW(None, Some(h), w!("ConsoleWindowClass"), None) {
            h = next;
            if h.is_invalid() { break; }
            let mut id = 0;
            GetWindowThreadProcessId(h, Some(&mut id));
            if IsWindowVisible(h).as_bool() { visit(id, |out| f(h.0 as isize, id, out)); }
        }
    }
}
fn visit(id: u32, f: impl FnOnce(HANDLE)) -> bool {
    unsafe {
        // These three are a no: more rights than we have, no console, or gone. On a busy PC others come for a moment (1 and 31 seen), and a window that is skipped would keep its old colours.
        const NO: [WIN32_ERROR; 3] = [ERROR_ACCESS_DENIED, ERROR_INVALID_HANDLE, ERROR_INVALID_PARAMETER];
        let mut tries = 0;
        while let Err(e) = AttachConsole(id) { tries += 1; if NO.iter().any(|n| n.to_hresult() == e.code()) || tries > 20 { return false; } std::thread::sleep(std::time::Duration::from_millis(25)); }
        let out = CreateFileW(w!("CONOUT$"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None);
        if let Ok(out) = out { f(out); let _ = CloseHandle(out); }
        let _ = FreeConsole();
        out.is_ok()
    }
}
fn read(out: HANDLE) -> Option<CONSOLE_SCREEN_BUFFER_INFOEX> {
    let mut i = CONSOLE_SCREEN_BUFFER_INFOEX { cbSize: size_of::<CONSOLE_SCREEN_BUFFER_INFOEX>() as u32, ..Default::default() };
    unsafe { GetConsoleScreenBufferInfoEx(out, &mut i) }.ok()?;
    Some(i)
}
fn table(out: HANDLE) -> Option<Table> { read(out).map(|i| i.ColorTable.map(|c| c.0)) }
fn put(out: HANDLE, t: Table) {
    let Some(mut i) = read(out) else { return };
    if i.ColorTable.map(|c| c.0) == t { return; }
    i.ColorTable = t.map(COLORREF);
    // Windows says which column and row are the last, but wants the ones after them
    i.srWindow.Right += 1;
    i.srWindow.Bottom += 1;
    unsafe { let _ = SetConsoleScreenBufferInfoEx(out, &i); }
}

fn light(notes: &mut Notes, top: &str, to: (Color, Color)) {
    notes.open.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
    // First, so that a window that opens meanwhile is light already
    registry(notes, top, to);
    each(|h, id, out| {
        let Some(now) = table(out) else { return };
        let old = notes.before(h, id, now);
        notes.open.insert(h, (id, old));
        if notes.save() { put(out, std::array::from_fn(|n| turned(n, old[n], to))); }
    });
}
fn back(notes: &mut Notes) {
    each(|h, id, out| if let Some(now) = table(out) { put(out, notes.before(h, id, now)); });
    registry_back(notes);
    notes.open.clear();
    notes.save();
}

/// One after another, however fast somebody clicks
fn alone(f: impl FnOnce()) {
    unsafe {
        let m = CreateMutexW(None, false, w!("Hyper.Consoles")).ok();
        if let Some(m) = m { WaitForSingleObject(m, 8000); }
        // Ctrl + C in a console we are visiting is not for us
        let _ = SetConsoleCtrlHandler(None, true);
        f();
        if let Some(m) = m { let _ = ReleaseMutex(m); let _ = CloseHandle(m); }
    }
}
/// `--consoles <background> <text>`, without them everything goes back
pub fn run(ground: &str, ink: &str) {
    let of = |s: &str| u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6).map(|c| Color(c, 1.0));
    match (of(ground), of(ink)) { (Some(b), Some(i)) if !crate::DRY => alone(|| light(&mut load(), KEY, (b, i))), _ => restore() }
}
pub fn restore() { if !crate::DRY && left() { alone(|| back(&mut load())); } }

#[cfg(test)]
mod tests {
    use super::*;
    const TO: (Color, Color) = (Color(0xFFFFFF, 1.0), Color(0, 1.0));
    #[test]
    fn everything_can_be_read_on_white() {
        let mine: Table = [0, 0xFF8D4C, 0x71BF2F, 0xC4B83B, 0x4B53E5, 0xFF6B9B, 0x14A5D9, 0xE4E4E4, 0x6E6E6E, 0xFFB07F, 0x9AE05F, 0xE6DC6F, 0x727BFF, 0xFFA5C4, 0x5CD3FF, 0xFFFFFF];
        for t in [USUAL, mine] {
            let new: Table = std::array::from_fn(|n| turned(n, t[n], TO));
            assert_eq!((new[0], new[7], new[15]), (0xFFFFFF, 0, 0));
            for c in &new[1..] { let c = Color((c & 255) << 16 | (c & 0xFF00) | c >> 16 & 255, 1.0); assert!(c.against(TO.0) >= 4.5, "{:06X}", c.0); }
            // Text on a coloured ground
            for n in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] { let c = Color((new[n] & 255) << 16 | (new[n] & 0xFF00) | new[n] >> 16 & 255, 1.0); assert!(c.against(TO.1) >= 2.5, "{n} {:06X}", c.0); }
        }
        assert_eq!((turned(5, 0x562401, TO), turned(6, 0xF0EDEE, TO)), (0xFFFFFF, 0), "the blue window of PowerShell");
    }
    #[test]
    fn the_registry_and_back() {
        let top = format!(r"Software\Hyper Desktop test consoles {}", std::process::id());
        let sub = format!(r"{top}\%SystemRoot%_powershell.exe");
        let set = |k: &str, n: &str, v: u32| { reg::write(Root::User, k, n, &Raw::dword(v)).unwrap(); };
        set(&top, "ColorTable00", 0x111111);
        set(&top, "FontSize", 7);
        set(&sub, "ColorTable05", 0x562401);
        let all = || [&top, &sub].map(|k| { let mut l: Vec<_> = reg::values(Root::User, k).into_iter().map(|n| (reg::dword(Root::User, k, &n), n)).collect(); l.sort(); l });
        let before = all();
        let mut n = Notes::default();
        registry(&mut n, &top, TO);
        assert_eq!((reg::dword(Root::User, &top, "ColorTable00"), reg::dword(Root::User, &top, "ColorTable07"), reg::dword(Root::User, &sub, "ColorTable05"), reg::values(Root::User, &sub).len()), (Some(0xFFFFFF), Some(0), Some(0xFFFFFF), 1));
        // Another light theme, and a window that opened in between
        registry(&mut n, &top, (Color(0xFFF0E0, 1.0), Color(0x102030, 1.0)));
        assert_eq!(reg::dword(Root::User, &top, "ColorTable00"), Some(0xE0F0FF));
        let now: Table = std::array::from_fn(|i| reg::dword(Root::User, &top, &name(i)).unwrap());
        assert_eq!(n.before(1, 1, now), std::array::from_fn(|i| if i == 0 { 0x111111 } else { USUAL[i] }));
        // As it is read again by the next process
        let mut n: Notes = serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
        registry_back(&mut n);
        assert_eq!(all(), before);
        // What the user sets meanwhile stays
        registry(&mut n, &top, TO);
        set(&top, "ColorTable00", 0x123456);
        registry_back(&mut n);
        assert_eq!(reg::dword(Root::User, &top, "ColorTable00"), Some(0x123456));
        reg::remove_tree(Root::User, &top).unwrap();
    }
    /// With a real console on an invisible desktop
    #[test]
    fn an_open_window_and_back() {
        use windows::core::{HSTRING, PWSTR};
        crate::monkey::apart("consoles");
        let desk = HSTRING::from(format!("Hyper test consoles {}", std::process::id()));
        let mut line: Vec<u16> = "conhost.exe cmd.exe /k \"title Hyper test & echo Ready\"\0".encode_utf16().collect();
        let s = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk.as_ptr() as _), ..Default::default() };
        let mut p = PROCESS_INFORMATION::default();
        unsafe { CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_NEW_CONSOLE, None, None, &s, &mut p).unwrap(); }
        let look = || { let mut l = vec![]; each(|h, id, out| if let Some(i) = read(out) { l.push((h, id, i.ColorTable.map(|c| c.0), (i.srWindow.Right - i.srWindow.Left, i.srWindow.Bottom - i.srWindow.Top, i.dwSize.X, i.dwSize.Y))); }); l };
        // A process can only visit others while it has no console
        unsafe { let _ = FreeConsole(); }
        let mut was = vec![];
        for _ in 0..80 { std::thread::sleep(std::time::Duration::from_millis(100)); was = look(); if !was.is_empty() { break; } }
        std::thread::sleep(std::time::Duration::from_millis(400));
        was = look();
        let top = format!(r"Software\Hyper Desktop test open consoles {}", std::process::id());
        reg::write(Root::User, &top, "FontSize", &Raw::dword(7)).unwrap();
        let mut n = Notes::default();
        light(&mut n, &top, TO);
        let now = look();
        // Once more, as for each new window
        light(&mut n, &top, TO);
        let again = look();
        back(&mut n);
        let end = look();
        reg::remove_tree(Root::User, &top).unwrap();
        for (h, ..) in &was { unsafe { let _ = PostMessageW(Some(HWND(*h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
        unsafe { if WaitForSingleObject(p.hProcess, 4000) != WAIT_OBJECT_0 { let _ = TerminateProcess(p.hProcess, 1); } let _ = CloseHandle(p.hThread); let _ = CloseHandle(p.hProcess); }
        assert_eq!(was.len(), 1, "one console on this desktop");
        assert_eq!((now[0].2[0], now[0].2[7], now[0].3), (0xFFFFFF, 0, was[0].3), "white, and as large as before");
        assert_eq!(again, now);
        assert_eq!(end, was);
        assert!(!left());
    }
}
