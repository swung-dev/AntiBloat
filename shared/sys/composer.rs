//! Windows' drawing process (dwm.exe) puts all windows together into the picture on the screen. After days it can clog up: every picture then takes many times as long, and windows drag behind the pointer.
//! `measure` says what a picture costs. `renew` ends that process, and Windows starts a new one by itself at once. All windows stay open.
use super::procs::{self, Lister, Raw};
use std::time::{Duration, Instant};
use windows::{
    Win32::{Foundation::*, Graphics::Dwm::DwmFlush, Security::*, System::{Com::*, RemoteDesktop::ProcessIdToSessionId, SystemInformation::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}},
    core::{HSTRING, PCWSTR, w},
};

/// The word of the elevated start. It does one thing, and nothing can be added to it.
pub const WORD: &str = "--fresh-screen";
const SPAN: Duration = Duration::from_secs(1);
/// A new one is not ended again right away. Windows signs people out if it has to start it over and over.
const YOUNG: Duration = Duration::from_secs(60);
/// What the elevated start says as its exit code
const DONE: i32 = 0;
const MISSING: i32 = 2;
const REFUSED: i32 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cost { /** Processor time for one picture */ pub ms: f32, /** Pictures in a second */ pub pictures: f32 }

/// The one of this session. The name alone is not enough, every program can call itself like that.
fn ours() -> Option<Raw> {
    let (mut session, mut b) = (0, [0u16; 260]);
    let n = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session).ok()?; GetSystemDirectoryW(Some(&mut b)) } as usize;
    let path = format!("{}\\dwm.exe", String::from_utf16_lossy(b.get(..n)?));
    Lister::default().read().into_iter().find(|p| p.session == session && p.name.eq_ignore_ascii_case("dwm.exe") && procs::path_of(p.id).eq_ignore_ascii_case(&path))
}
fn age(born: i64) -> Duration { let t = unsafe { GetSystemTimeAsFileTime() }; Duration::from_nanos((((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).saturating_sub(born as u64)).saturating_mul(100)) }
/// `ran`: 100 ns
fn cost(ran: u64, pictures: u32, seconds: f32) -> Option<Cost> {
    // Without a screen Windows does not wait for a picture, and then the number means nothing
    let each = pictures as f32 / seconds;
    (pictures > 0 && each < 1000.0).then(|| Cost { ms: ran as f32 / 10_000.0 / pictures as f32, pictures: each })
}
/// Takes a second. `None`: there is no screen, or a new drawing process came in between.
pub fn measure() -> Option<Cost> {
    let (was, t) = (ours()?, Instant::now());
    let mut n = 0;
    while t.elapsed() < SPAN { unsafe { DwmFlush().ok()?; } n += 1; }
    let (now, s) = (ours()?, t.elapsed().as_secs_f32());
    if (now.id, now.born) != (was.id, was.born) { return None; }
    cost(now.ran.saturating_sub(was.ran), n, s)
}

/// Pictures a second that the main screen is set to
pub fn rate() -> u32 { use windows::Win32::Graphics::Gdi::*; let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() }; if unsafe { EnumDisplaySettingsExW(None, ENUM_CURRENT_SETTINGS, &mut m, ENUM_DISPLAY_SETTINGS_FLAGS(0)) }.as_bool() && m.dmDisplayFrequency > 1 { m.dmDisplayFrequency } else { 60 } }
/// The one that draws now: when it was started, and how many seconds ago
pub fn since() -> Option<(i64, u64)> { ours().map(|d| (d.born, age(d.born).as_secs())) }

const GONE: &str = "The part of Windows that draws the screen was not found. Nothing was changed.";
/// Asks for administrator rights once, and returns when the new drawing process is there. Not for the thread of a window: it can take a while.
pub fn renew() -> Result<(), String> { anew(|| { let p = raise(WORD)?; answer(&p, 60).ok_or("The start with administrator rights did not answer.".into()) }) }
/// The same from a start that has the rights already
pub fn again() -> Result<(), String> { anew(|| Ok(end())) }
fn anew(end: impl FnOnce() -> Result<i32, String>) -> Result<(), String> {
    let was = ours().ok_or(GONE)?;
    if age(was.born) < YOUNG { return Err("The part of Windows that draws the screen has only just started. Nothing was changed.".into()); }
    if crate::DRY { return Err("not in a test".into()); }
    match end()? { DONE => {} MISSING => return Err(GONE.into()), _ => return Err("Windows did not let it be started again. Nothing was changed. A restart of the PC does the same.".into()) }
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) {
        if ours().is_some_and(|n| (n.id, n.born) != (was.id, was.born)) && unsafe { DwmFlush() }.is_ok() { return Ok(()); }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("The part of Windows that draws the screen was ended, but the new one is not there yet. If the screen stays black, press Ctrl + Alt + Del and sign out.".into())
}
/// A start with administrator rights. Its program cannot be replaced as long as this is there.
pub(super) struct Up { process: procs::Open, _held: std::fs::File }
/// Starts this program with administrator rights, after one question of Windows. `args` are words of our own, and the other side checks them again.
pub(super) fn raise(args: &str) -> Result<Up, String> {
    if crate::DRY { return Err("not in a test".into()); }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let _held = crate::debloat::engine::hold(&me).map_err(|e| e.to_string())?;
    let (me, word) = (HSTRING::from(me.as_os_str()), HSTRING::from(args));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(me.as_ptr()), lpParameters: PCWSTR(word.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = ShellExecuteExW(&mut i);
        if com { CoUninitialize(); }
        r.map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { "Permission was declined in the Windows prompt. Nothing was changed.".into() } else { e.message() })?;
    }
    if i.hProcess.is_invalid() { return Err("Windows did not start it.".into()); }
    Ok(Up { process: procs::Open(i.hProcess), _held })
}
/// What it said when it ended. `None`: it is still at work after so many seconds.
pub(super) fn answer(p: &Up, seconds: u32) -> Option<i32> { let mut code = 0; unsafe { (WaitForSingleObject(p.process.0, seconds.saturating_mul(1000)) == WAIT_OBJECT_0).then(|| { let _ = GetExitCodeProcess(p.process.0, &mut code); code as i32 }) } }

/// The elevated part, see `WORD`: ends the drawing process of this session and nothing else
pub fn end() -> i32 {
    if crate::DRY { return REFUSED; }
    let Some(d) = ours() else { return MISSING };
    if age(d.born) < YOUNG { return REFUSED; }
    // It belongs to an account of its own, so administrators need this right to open it
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut t).is_ok() {
            let t = procs::Open(t);
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            if LookupPrivilegeValueW(None, SE_DEBUG_NAME, &mut p.Privileges[0].Luid).is_ok() { let _ = AdjustTokenPrivileges(t.0, false, Some(&p), 0, None, None); }
        }
    }
    let Some(h) = procs::open(d.id, PROCESS_TERMINATE) else { return REFUSED };
    // The number could belong to another program by now
    if ours().map(|n| (n.id, n.born)) != Some((d.id, d.born)) { return REFUSED; }
    if unsafe { TerminateProcess(h.0, 1) }.is_ok() { DONE } else { REFUSED }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_the_cost_of_a_picture() {
        // The two states of a real PC: clogged up after 75 hours, and fresh
        for (ran, n, ms) in [(9_000_000, 90, 10.0), (720_000, 144, 0.5), (0, 60, 0.0)] { let c = cost(ran, n, 1.0).unwrap(); assert!((c.ms - ms).abs() < 0.001 && c.pictures == n as f32, "{c:?}"); }
        assert_eq!((cost(5, 0, 1.0), cost(5, 90_000, 1.0)), (None, None));
    }
    #[test]
    fn finds_the_one_of_this_session() {
        // On a PC without a screen, such as a build server, there may be none
        let Some(d) = ours() else { return assert_eq!(measure(), None) };
        assert!(d.born > 0 && age(d.born) > Duration::ZERO && ours().unwrap().id == d.id);
        if let Some(c) = measure() { println!("{c:?}"); assert!(c.pictures > 0.0 && (0.0..1000.0).contains(&c.ms), "{c:?}"); }
    }
    #[test]
    fn does_nothing_in_tests() {
        let was = ours().map(|d| (d.id, d.born));
        assert_eq!(end(), REFUSED);
        assert!(renew().is_err() && again().is_err() && raise(WORD).is_err());
        assert_eq!(ours().map(|d| (d.id, d.born)), was);
    }
}
