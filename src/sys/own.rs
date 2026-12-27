//! A command of the user whose first line stands in the bar. It is typed into the settings by hand and is never part of a look that somebody hands on.
use crate::ui::win;
use std::{io::Read, os::windows::{io::AsRawHandle, process::CommandExt}, process::{Command, Stdio}, sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, System::JobObjects::*};

static SAYS: Mutex<String> = Mutex::new(String::new());
/// Goes up with each change. A thread that finds another number than its own ends.
static TURN: AtomicU32 = AtomicU32::new(0);
static REST: AtomicBool = AtomicBool::new(false);
const MOST: Duration = Duration::from_secs(3);

pub fn now() -> String { SAYS.lock().map(|s| s.clone()).unwrap_or_default() }
/// While a game or a film has the screen.
pub fn rest(on: bool) { REST.store(on, SeqCst); }
/// The first line that says something, without what cannot be seen.
fn first(b: &[u8]) -> String { String::from_utf8_lossy(b).lines().map(|l| l.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()).find(|l| !l.is_empty()).unwrap_or_default() }
/// Runs it without a window. After three seconds it and everything it has started is ended.
fn run(line: &str, most: Duration) -> Option<String> {
    unsafe {
        let job = CreateJobObjectW(None, None).ok()?;
        let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32);
        let r = (|| {
            let mut c = Command::new("cmd.exe").raw_arg(format!("/d /s /c \"{line}\"")).creation_flags(0x0800_0000).stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn().ok()?;
            let _ = AssignProcessToJobObject(job, HANDLE(c.as_raw_handle() as _));
            let mut out = c.stdout.take()?;
            let reader = std::thread::spawn(move || { let mut b = vec![]; let _ = out.by_ref().take(16 << 10).read_to_end(&mut b); b });
            let t = Instant::now();
            while c.try_wait().ok()?.is_none() { if t.elapsed() > most { let _ = TerminateJobObject(job, 1); let _ = c.wait(); let _ = reader.join(); return None; } std::thread::sleep(Duration::from_millis(20)); }
            let _ = TerminateJobObject(job, 0); // what it has left running would hold the pipe open
            Some(first(&reader.join().ok()?))
        })();
        let _ = CloseHandle(job);
        r
    }
}
/// Begins again whenever the command or the pace is another one. "": nothing runs.
pub fn want(line: &str, every: u64, to: HWND, message: u32) {
    static IS: Mutex<String> = Mutex::new(String::new());
    let now = if line.trim().is_empty() { String::new() } else { format!("{every} {line}") };
    { let Ok(mut i) = IS.lock() else { return }; if *i == now { return; } *i = now.clone(); }
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    if let Ok(mut s) = SAYS.lock() { s.clear(); }
    if now.is_empty() || crate::DRY { return; }
    let (line, h) = (line.trim().to_string(), to.0 as isize);
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || while TURN.load(SeqCst) == turn {
        if !REST.load(SeqCst) {
            let s = run(&line, MOST).unwrap_or("no answer".into());
            if TURN.load(SeqCst) != turn { return; }
            let new = SAYS.lock().is_ok_and(|mut n| { let d = *n != s; *n = s; d });
            if new { win::post(HWND(h as _), message, 0, 0); }
        }
        for _ in 0..every.max(5) { std::thread::sleep(Duration::from_secs(1)); if TURN.load(SeqCst) != turn { return; } }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runs_and_ends() {
        assert_eq!(run("echo hello & echo second", MOST).unwrap(), "hello");
        assert_eq!(run("echo.& echo  a \"b\" ", MOST).unwrap(), "a \"b\"");
        assert_eq!(run("exit 3", MOST).unwrap(), "");
        let t = Instant::now();
        assert!(run("ping -n 9 127.0.0.1", Duration::from_millis(400)).is_none());
        assert!(t.elapsed().as_secs() < 3, "it is ended, not waited for");
        assert_eq!(first("\u{7}\r\n  x\ty\u{1B}  \n".as_bytes()), "xy");
        assert_eq!(first("ä".repeat(99).as_bytes()).chars().count(), 60);
    }
}
