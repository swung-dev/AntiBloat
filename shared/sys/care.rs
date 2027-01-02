//! "Keep the screen smooth by itself", as soon as it is slow or every hour: a task looks for a moment at what a picture costs Windows' drawing process, see `composer`. When that is clogged up and nobody uses the PC, it is ended, and Windows starts a fresh one. Nothing stays in the background.
//! The task has administrator rights, so its program and what it writes down lie where only administrators can write.
use super::{composer::{self, Cost}, procs::{self, Lister}, reg::{self, Root}};
use crate::{debloat::{engine, journal, keep}, ui::{Glide, ask, draw::*, kit::Kit, theme, win::{self, DONE, View}}};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, path::{Path, PathBuf}, rc::Rc, time::Duration};
use windows::{
    Win32::{Foundation::*, Security::*, System::{Com::*, EventLog::*, Power::*, RemoteDesktop::*, SystemInformation::*, TaskScheduler::*, Threading::*}, UI::{Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, Shell::*, WindowsAndMessaging::*}},
    core::{BSTR, PWSTR, w},
};

/// What the task starts, followed by the path of the installed program
pub const LOOK: &str = "--screen-care";
const ON: &str = "--screen-care-on";
const OFF: &str = "--screen-care-off";
/// Every hour, whether the drawing is slow or not
const HOURLY: &str = "--screen-care-hourly";
/// The program is removed: this task and that of "Keep it switched off" go together
const LEAVE: &str = "--screen-care-leave";
/// They run with administrator rights
pub const WORDS: [&str; 5] = [LOOK, ON, HOURLY, OFF, LEAVE];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When { Never, Slow, Hourly }
const NAME: &str = "Hyper Screen";
fn program() -> PathBuf { journal::folder().join("HyperDesktop.screen.exe") }
fn record() -> PathBuf { journal::folder().join("screen.json") }

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
/// After signing in, and after a new drawing process: everything is still settling
const EARLY: u64 = 10 * MINUTE;
/// Nobody has touched anything for so long
const AWAY: u64 = 5 * MINUTE;
/// Between two refreshes, and after one that did not help
const REST: u64 = 6 * HOUR;
const LONG_REST: u64 = 24 * HOUR;
/// After "Later", and after a question that nobody has answered
const LATER: u64 = 4 * HOUR;
/// A process is fresh for so long. What a picture costs then is normal for this PC.
const FRESH: u64 = 3 * HOUR;
/// Every hour: the hand has to be still for so long, and at the end of the wait for so long
const QUIET: u64 = 20;
const PAUSE: u64 = 3;
/// Something seen while somebody was working still counts when they are gone
const REMEMBERED: u64 = 12 * HOUR;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Done { /** FILETIME */ pub at: u64, pub before: f32, /** `None`: not measured yet, for example because the screen was off */ pub after: Option<f32>, /** Windows let it be started again */ pub went: bool }
impl Done { fn helped(&self) -> bool { self.went && self.after.is_some_and(|a| a < self.before / 2.0) } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Record { /** Cost while the process was fresh, and which one that was */ pub normal: Option<(i64, f32)>, /** The clogged process, when that was seen, and the cost */ seen: Option<(i64, u64, f32)>, /** The newest is the last one */ pub done: Vec<Done>, /** When somebody wanted it later */ later: u64, /** Every hour */ pub hourly: bool }
impl Record {
    fn read() -> Record { std::fs::read(record()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    fn write(&self) { if let Err(e) = std::fs::write(record(), serde_json::to_vec(self).unwrap_or_default()) { crate::log(&format!("screen: nothing written down, {e}")); } }
    fn add(&mut self, d: Done) { self.done.push(d); let n = self.done.len().saturating_sub(10); self.done.drain(..n); }
    /// What was measured of the process `born`, `age` seconds after it was started
    fn learn(&mut self, born: i64, age: u64, now: u64, ms: f32, limit: f32) {
        if age < FRESH { self.normal = Some((born, match self.normal { Some((b, n)) if b == born => n.min(ms), _ => ms })); }
        // The first look at the one that came after a refresh
        if let Some(d) = self.done.last_mut() && d.went && d.after.is_none() && born as u64 >= d.at.saturating_sub(MINUTE * 10_000_000) { d.after = Some(ms); }
        self.seen = if ms > limit { Some(match self.seen { Some((b, at, m)) if b == born && m >= ms => (b, at, m), _ => (born, now, ms) }) } else { None };
    }
}

/// Everything the decision is made from. Times are seconds.
#[derive(Clone, Copy, Debug)]
struct Facts {
    /** Cost of a picture now, the lowest of several looks */ cost: Option<f32>, /** Clogged when somebody was working, and there is nothing to measure now */ before: Option<f32>, limit: f32, /** How much of the processor is in use, 0 to 1 */ load: f32,
    signed_in: u64, /** Of the drawing process */ age: u64, idle: u64, locked: bool, /** Somebody uses this PC from elsewhere */ remote: bool, /** A game, or another program that fills the screen */ whole: bool, /** A program asks Windows to leave the screen on */ film: bool, /** A microphone or camera is in use, or something records the screen */ call: bool,
    /** Since the last refresh, and whether that helped */ last: Option<(u64, bool)>, later: Option<u64>, /** How often the drawing process has crashed within a day */ fell: usize, /** Whether it is slow or not */ hourly: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { /** And why */ Nothing(&'static str), Ask, Refresh, /** For a moment in which it disturbs nobody */ Wait }

/// From here on it is clogged up: more than 3 ms for a picture, more than a quarter of the time a picture has, and more than three times of what this PC needs when it is fresh
fn limit(hz: u32, normal: Option<f32>) -> f32 { 3.0f32.max(250.0 / hz.max(1) as f32).max(normal.unwrap_or(0.0) * 3.0) }
/// Reasons to do nothing that need no measuring
fn rests(f: &Facts) -> Option<&'static str> {
    if f.signed_in < EARLY || f.age < EARLY { return Some("everything has only just started"); }
    if f.fell >= 2 { return Some("Windows had to start the drawing anew several times by itself"); }
    if f.remote || f.locked { return Some("nobody sits at this screen"); }
    // Not even measured, a game is to have all of the PC
    if f.whole { return Some("a program fills the screen"); }
    if f.hourly { return (f.age < HOUR - 5 * MINUTE).then_some("it was refreshed within the hour"); }
    if f.last.is_some_and(|(since, helped)| since < if helped { REST } else { LONG_REST }) { return Some("it was refreshed a short time ago"); }
    None
}
fn decide(f: &Facts) -> Do {
    if let Some(why) = rests(f) { return Do::Nothing(why); }
    if f.hourly { return if f.film || f.call || f.idle < QUIET { Do::Wait } else { Do::Refresh }; }
    let Some(ms) = f.cost.or(f.before) else { return Do::Nothing("there is nothing to measure") };
    if ms <= f.limit { return Do::Nothing("the screen is smooth"); }
    if f.cost.is_some() && f.load > 0.85 { return Do::Nothing("other programs take the processor"); }
    if f.film || f.call { return Do::Nothing("a video, a call or a recording"); }
    if f.idle >= AWAY { return Do::Refresh; }
    // Somebody is working, so only when it is bad
    if ms <= f.limit * 2.0 { return Do::Nothing("somebody is working"); }
    if f.later.is_some_and(|s| s < LATER) { return Do::Nothing("somebody wanted it later"); }
    Do::Ask
}

fn now() -> u64 { let t = unsafe { GetSystemTimeAsFileTime() }; (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 }
/// Seconds from `at` until `now`
fn past(now: u64, at: u64) -> u64 { now.saturating_sub(at) / 10_000_000 }
fn idle() -> u64 { let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; if unsafe { GetLastInputInfo(&mut i) }.as_bool() { unsafe { GetTickCount() }.wrapping_sub(i.dwTime) as u64 / 1000 } else { 0 } }
/// Who has signed in to this session, when, and whether it is locked
struct Session { name: String, at: u64, locked: bool }
fn session() -> Option<Session> {
    unsafe {
        let (mut p, mut n) = (PWSTR::null(), 0);
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).ok()?;
        let s = (n as usize >= size_of::<WTSINFOEXW>()).then(|| (p.0 as *const WTSINFOEXW).read_unaligned()).filter(|i| i.Level == 1).map(|i| {
            let i = i.Data.WTSInfoExLevel1;
            Session { name: String::from_utf16_lossy(i.UserName.split(|c| *c == 0).next().unwrap_or(&[])), at: i.LogonTime.max(0) as u64, locked: i.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK }
        });
        WTSFreeMemory(p.0 as _);
        s
    }
}
/// A program asks Windows to leave the screen on, as players, browsers with a film and presentations do
fn film() -> bool { let mut s = 0u32; unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut s as *mut _ as _), 4) }.is_ok() && s & ES_DISPLAY_REQUIRED.0 != 0 }
fn whole() -> bool { unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| matches!(s, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)) || win::screens().iter().any(win::covered) }

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Windows writes down which program uses a microphone, a camera or a picture of the screen: an end of 0 means that it still does
/// hClip can keep the last seconds of the screen all day, and begins anew when Windows draws anew. A film that somebody has started is another thing: the clock of hClip is there then.
fn films() -> bool { unsafe { FindWindowW(w!("Hyper.ClipClock"), None) }.is_ok_and(|h| !h.is_invalid()) }
fn ours(path: &str) -> bool { path.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("HyperDesktop.exe")) }
fn call() -> bool { films() || { let up = now().saturating_sub(unsafe { GetTickCount64() } * 10_000); let all = Cell::new(None); ["microphone", "webcam", "graphicsCaptureProgrammatic", "graphicsCaptureWithoutBorder"].iter().any(|k| uses(&format!(r"{STORE}\{k}"), up, &|path| !ours(path) && runs(path, &all))) } }
/// `up`: when Windows started. A program that crashed never gets an end, so older ones and those that do not run any more do not count.
fn uses(place: &str, up: u64, runs: &dyn Fn(&str) -> bool) -> bool {
    let time = |k: &str, n: &str| reg::read(Root::User, k, n).and_then(|v| Some(u64::from_le_bytes(v.data.get(..8)?.try_into().ok()?)));
    let on = |k: &str| time(k, "LastUsedTimeStop") == Some(0) && time(k, "LastUsedTimeStart").is_some_and(|t| t > up);
    let others = format!(r"{place}\NonPackaged");
    reg::keys(Root::User, place).iter().any(|k| k != "NonPackaged" && on(&format!(r"{place}\{k}"))) || reg::keys(Root::User, &others).iter().any(|k| on(&format!(r"{others}\{k}")) && runs(&k.replace('#', r"\")))
}
fn runs(path: &str, all: &Cell<Option<Vec<(u32, String)>>>) -> bool {
    let l = all.take().unwrap_or_else(|| Lister::default().read().into_iter().map(|p| (p.id, p.name)).collect());
    let name = path.rsplit('\\').next().unwrap_or("");
    let is = l.iter().any(|p| p.1.eq_ignore_ascii_case(name) && procs::path_of(p.0).eq_ignore_ascii_case(path));
    all.set(Some(l));
    is
}
/// Windows notes with which number the drawing process has ended. 1 is `composer::end`, all ones is a task manager, and high numbers are crashes.
fn crash(code: &str) -> bool { u32::from_str_radix(code.trim().trim_start_matches("0x"), 16).is_ok_and(|n| n >= 0x8000_0000 && n != u32::MAX) }
/// Crashes of the last 24 hours
fn fell() -> usize {
    let mut many = 0;
    unsafe {
        let Ok(q) = EvtQuery(None, w!("Application"), w!("*[System[Provider[@Name='Dwminit'] and TimeCreated[timediff(@SystemTime) <= 86400000]]]"), EvtQueryChannelPath.0) else { return 0 };
        if let Ok(c) = EvtCreateRenderContext(None, EvtRenderContextUser.0) {
            let (mut e, mut n) = ([0isize; 32], 0);
            let _ = EvtNext(q, &mut e, 1000, 0, &mut n);
            for e in &e[..n as usize] {
                let (mut b, mut used, mut count) = ([0u64; 512], 0, 0);
                if EvtRender(Some(c), EVT_HANDLE(*e), EvtRenderEventValues.0, size_of_val(&b) as u32, Some(b.as_mut_ptr() as _), &mut used, &mut count).is_ok() && count > 0 {
                    let v = &*(b.as_ptr() as *const EVT_VARIANT);
                    many += (v.Type == EvtVarTypeString.0 as u32 && crash(&v.Anonymous.StringVal.to_string().unwrap_or_default())) as usize;
                }
                let _ = EvtClose(EVT_HANDLE(*e));
            }
            let _ = EvtClose(c);
        }
        let _ = EvtClose(q);
    }
    many
}
/// How much of the processor was in use while `f` ran
fn load<T>(f: impl FnOnce() -> T) -> (T, f32) {
    let read = || { let (mut i, mut k, mut u) = Default::default(); let _ = unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }; let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (n(i), n(k) + n(u)) };
    let a = read();
    let r = f();
    let b = read();
    (r, 1.0 - b.0.saturating_sub(a.0) as f32 / b.1.saturating_sub(a.1).max(1) as f32)
}
/// Three looks some seconds apart, and the lowest of them. One is enough if that is fine.
fn costs(limit: f32, wait: Duration, measure: &mut dyn FnMut() -> Option<Cost>) -> (Option<f32>, f32) {
    let (mut least, mut most) = (None::<f32>, 0.0f32);
    for n in 0..3 {
        if n > 0 { std::thread::sleep(wait); }
        let (c, busy) = load(&mut *measure);
        let Some(c) = c else { return (None, most) };
        most = most.max(busy);
        least = Some(least.map_or(c.ms, |l| l.min(c.ms)));
        if c.ms <= limit { break; }
    }
    (least, most)
}

/// The task. `home`: the installed program. Once that is gone, the task takes itself away.
pub fn run(home: &str) {
    if !engine::is_admin() { return crate::log("screen: without rights"); }
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    if !crate::first("Hyper.ScreenCare") || !engine::trusted(&journal::folder()) { return; }
    // This file is in use, so it goes at the next start of Windows, and the folder with it if it is empty
    if !Path::new(home).exists() { take_away(); return keep::drop_file(&journal::folder()); }
    let (Some(s), Some((born, age))) = (session(), composer::since()) else { return };
    let mut r = Record::read();
    let (was, t, hz) = (r.clone(), now(), composer::rate());
    let mut f = Facts {
        cost: None, before: r.seen.filter(|x| x.0 == born && past(t, x.1) < REMEMBERED).map(|x| x.2), limit: limit(hz, r.normal.map(|n| n.1)), load: 0.0, signed_in: past(t, s.at), age, idle: 0, locked: s.locked, remote: unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 || GetSystemMetrics(SM_REMOTECONTROL) != 0 }, whole: whole(), film: false, call: false,
        last: r.done.last().map(|d| (past(t, d.at), d.helped())), later: (r.later > 0).then(|| past(t, r.later)), fell: fell(), hourly: r.hourly,
    };
    // A refresh whose effect is not known yet is looked at in any case
    let open = r.done.last().is_some_and(|d| d.went && d.after.is_none());
    if rests(&f).is_none() || open && age >= EARLY && !f.locked && !f.remote && !f.whole {
        (f.cost, f.load) = costs(f.limit, Duration::from_secs(4), &mut composer::measure);
        if let Some(ms) = f.cost && f.load <= 0.85 { r.learn(born, age, t, ms, f.limit); }
    }
    (f.idle, f.film, f.call) = (idle(), film(), call());
    let what = match decide(&f) { Do::Wait => wait(&mut f), d => d };
    if r != was { r.write(); }
    let go = match what { Do::Nothing(_) | Do::Wait => return, Do::Refresh => true, Do::Ask => offer() };
    if !go { r.later = now(); return r.write(); }
    let before = f.cost.or(f.before).unwrap_or(0.0);
    let went = composer::again().inspect_err(|e| crate::log(&format!("screen: {e}"))).is_ok();
    // It draws everything once at first
    if went { std::thread::sleep(Duration::from_secs(5)); }
    let after = went.then(composer::measure).flatten().map(|c| c.ms);
    r.seen = None;
    if let (Some(ms), Some((born, _))) = (after, composer::since()) { r.normal = Some((born, r.normal.map_or(ms, |n| n.1.min(ms)))); }
    r.add(Done { at: now(), before, after, went });
    r.write();
}

/// Looks for ten minutes for a moment in which it disturbs nobody. In the last one of them a short pause is enough.
fn wait(f: &mut Facts) -> Do {
    const EACH: u64 = 4;
    for n in 0..10 * MINUTE / EACH {
        std::thread::sleep(Duration::from_secs(EACH));
        f.idle = idle();
        if f.idle < if n * EACH < 9 * MINUTE { QUIET } else { PAUSE } { continue; }
        (f.whole, f.film, f.call, f.locked) = (whole(), film(), call(), session().is_none_or(|s| s.locked));
        if rests(f).is_none() && !f.film && !f.call { return Do::Refresh; }
    }
    Do::Nothing("there was no quiet moment")
}

/// Where the copy of the program lies and whose task it is. `home`: the installed program
fn plan(sid: &str, program: &Path, home: &Path, hourly: bool) -> String {
    let (each, most) = if hourly { ("PT15M", "PT14M") } else { ("PT30M", "PT2M") };
    let (program, home) = (keep::safe(&program.to_string_lossy()), keep::safe(&home.to_string_lossy()));
    format!(r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Hyper-Suite</Author><Description>Looks for a moment whether Windows still draws the screen quickly, and refreshes that part of Windows if not, or every hour if you have chosen that. Hyper-Suite removes it when you turn off "Keep the screen smooth by itself".</Description></RegistrationInfo>
<Triggers><TimeTrigger><Repetition><Interval>{each}</Interval></Repetition><StartBoundary>2026-01-01T00:07:00</StartBoundary><Enabled>true</Enabled></TimeTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><Hidden>true</Hidden><ExecutionTimeLimit>{most}</ExecutionTimeLimit><Priority>7</Priority></Settings>
<Actions Context="Author"><Exec><Command>"{program}"</Command><Arguments>{LOOK} "{home}"</Arguments></Exec></Actions>
</Task>"#)
}
fn task() -> windows::core::Result<IRegisteredTask> { unsafe { keep::root()?.GetTask(&BSTR::from(NAME)) } }
/// Whether it is switched on, and when it last looked
pub fn there() -> Option<u64> {
    let t = task().ok().filter(|t| program().is_file() && unsafe { t.Enabled() }.is_ok_and(|e| e.as_bool()))?;
    // Days since 1899 in local time. Before the first look it is a day of 1999.
    let days = unsafe { t.LastRunTime() }.unwrap_or(0.0);
    let local = ((days - 36526.0).max(0.0) * 864e9) as u64;
    let (l, mut u) = (FILETIME { dwLowDateTime: (local + 125_911_584_000_000_000) as u32, dwHighDateTime: ((local + 125_911_584_000_000_000) >> 32) as u32 }, FILETIME::default());
    Some(if local > 0 && unsafe { windows::Win32::Storage::FileSystem::LocalFileTimeToFileTime(&l, &mut u) }.is_ok() { (u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64 } else { 0 })
}
pub fn known() -> Record { Record::read() }
/// Whether this account is an administrator itself. A task of somebody else would not see this screen.
pub fn able() -> bool {
    if super::rights().up { return true; }
    unsafe {
        let (mut t, mut kind, mut n) = (HANDLE::default(), TOKEN_ELEVATION_TYPE::default(), 0);
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return false; }
        let t = procs::Open(t);
        GetTokenInformation(t.0, TokenElevationType, Some(&mut kind as *mut _ as _), 4, &mut n).is_ok() && kind == TokenElevationTypeLimited
    }
}

/// What the elevated start says as its exit code
const REASONS: [(i32, &str); 4] = [(2, "Windows gave no administrator rights. Nothing was changed."), (3, "This only works for an account that is an administrator itself. Nothing was changed."), (4, "The folder of Hyper-Suite in ProgramData could not be made safe. Nothing was changed."), (5, "Windows did not take the task. Nothing was changed.")];
/// Asks for administrator rights once. Not for the thread of a window.
pub fn switch(when: When) -> Result<(), String> { start(match when { When::Never => OFF, When::Slow => ON, When::Hourly => HOURLY }) }
/// What is chosen now
pub fn when() -> When { match there() { None => When::Never, Some(_) if known().hourly => When::Hourly, _ => When::Slow } }
fn start(word: &str) -> Result<(), String> {
    let p = composer::raise(word)?;
    match composer::answer(&p, 120) { Some(0) => Ok(()), Some(n) => Err(REASONS.iter().find(|r| r.0 == n).map_or("The start with administrator rights ended without an answer.", |r| r.1).into()), None => Err("The start with administrator rights did not answer.".into()) }
}
/// The elevated part of `start`
pub fn set(word: &str) -> i32 {
    if crate::DRY || !engine::is_admin() { return 2; }
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    if word == LEAVE && let Err(e) = keep::off() { crate::log(&format!("keep: the task is still there, {e}")); }
    if word != ON && word != HOURLY { take_away(); return if task().is_ok() { 5 } else { 0 }; }
    let _me = hold();
    if !mine() { return 3; }
    if engine::folder().is_err() { return 4; }
    let mut r = Record::read();
    r.hourly = word == HOURLY;
    r.write();
    if let Err(e) = put() { crate::log(&format!("screen: {e}")); take_away(); return 5; }
    0
}
/// What becomes the program of the task stays as it is meanwhile
pub fn hold() -> Option<std::fs::File> { std::env::current_exe().and_then(|p| engine::hold(&p)).ok() }
/// Not if somebody else has typed their password to allow this. The task would be theirs then.
fn mine() -> bool { let me = procs::open(std::process::id(), PROCESS_QUERY_LIMITED_INFORMATION).map(|p| p.user().0).unwrap_or_default(); session().is_some_and(|s| same(&s.name, &me)) }
/// `me` can have the name of the PC in front of it
fn same(session: &str, me: &str) -> bool { !session.is_empty() && me.rsplit('\\').next().is_some_and(|m| m.eq_ignore_ascii_case(session)) }
fn put() -> Result<(), String> { let home = keep::copy_to(&program())?; keep::register(&BSTR::from(NAME), &plan(&engine::sid(), &program(), &home, known().hourly), TASK_CREATION(TASK_CREATE_OR_UPDATE.0 | TASK_DONT_ADD_PRINCIPAL_ACE.0)).map_err(|e| e.message()) }
/// After an update of the program, from a start that has administrator rights
pub fn renew() { if there().is_some() && mine() && let Err(e) = put() { crate::log(&format!("screen: not renewed, {e}")); } }
/// When the program is removed. If Windows gets a no, the task takes itself away at its next look, because the program is gone then.
pub fn leave() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    if crate::DRY || task().is_err() { return; }
    ask::tell(HWND::default(), "Windows asks for permission once more", "The task that keeps the screen smooth has administrator rights, so Windows wants your permission to remove it. If you say no there, Hyper-Suite is removed all the same, and the task removes itself within half an hour.");
    if let Err(e) = start(LEAVE) { crate::log(&format!("screen: {e}")); }
}
/// The task, its program, what it has written down, and the folder if nothing else is in it
fn take_away() {
    if crate::DRY { return; }
    if let Err(e) = unsafe { keep::root().and_then(|r| r.DeleteTask(&BSTR::from(NAME), 0)) } && e.code() != ERROR_FILE_NOT_FOUND.to_hresult() { crate::log(&format!("screen: the task is still there, {e}")); }
    keep::drop_file(&program());
    keep::drop_file(&record());
    let _ = std::fs::remove_dir(journal::folder());
}

/// A small question at the lower right that never takes the keys from what somebody is typing in. After a minute without an answer it goes, and that means later.
fn offer() -> bool {
    let end = Rc::new(Cell::new(false));
    let s = win::screens().into_iter().next().unwrap_or_else(|| win::screen_at(win::pointer()));
    let mut n = Note::new(s.scale, end.clone());
    n.at = POINT { x: s.work.right - ((WIDE + ROOM) * s.scale) as i32 - (ROOM * s.scale) as i32, y: s.work.bottom - ((n.tall + 2.0 * ROOM) * s.scale) as i32 };
    let Ok((h, v)) = win::open(n, win::floating("Hyper.ScreenCare")) else { return false };
    { let mut v = v.borrow_mut(); v.me = h; v.shown.go(1.0, 180.0); v.paint(); }
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    win::animate(h);
    win::timer(h, 1, 60_000);
    win::run(|_| false);
    win::close(h);
    end.get()
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Refresh, Later }
const ROOM: f32 = 18.0;
const WIDE: f32 = 380.0;
const PAD: f32 = 18.0;
const TITLE: &str = "Windows' drawing has become slow";
const TEXT: &str = "Refresh the screen now? It goes black for a moment, and your windows stay open. Save your work first: in rare cases Windows signs you out.";
struct Note { me: HWND, scale: f32, at: POINT, tall: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, down: Option<Hit>, shown: Glide, end: Rc<Cell<bool>> }
impl Note {
    fn new(scale: f32, end: Rc<Cell<bool>>) -> Note { Note { me: HWND::default(), scale, at: POINT::default(), tall: PAD + 22.0 + 6.0 + height(TEXT, text(12.5), WIDE - 2.0 * PAD).ceil() + 14.0 + 32.0 + PAD, surface: Surface::default(), hots: vec![], hover: None, down: None, shown: Glide::at(0.0), end } }
    fn paint(&mut self) {
        let t = theme();
        self.surface.size(((WIDE + 2.0 * ROOM) * self.scale).ceil() as i32, ((self.tall + 2.0 * ROOM) * self.scale).ceil() as i32);
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            let (r, k) = (rect(ROOM, ROOM, WIDE, self.tall), Kit::new(c, t, self.hover));
            c.shadow(r, k.round(12.0), 14.0, t.shade(0.45));
            c.round(r, k.round(12.0), t.back.a(1.0 / t.back.1.max(0.01)));
            t.edge(c, r, k.round(12.0));
            let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
            k.say(TITLE, rect(x, r.y + PAD, w, 22.0), medium(14.0), t.strong);
            c.lines(TEXT, rect(x, r.y + PAD + 28.0, w, self.tall), text(12.5), t.text);
            let y = r.bottom() - PAD - 32.0;
            let left = k.button("", "Refresh", "", x + w, y, true, Hit::Refresh);
            k.button("", "Later", "", left - 8.0, y, false, Hit::Later);
            hots = k.hots.take();
        });
        self.hots = hots;
        self.put();
    }
    fn put(&self) { let v = self.shown.now(); self.surface.show(self.me, self.at.x, self.at.y + ((1.0 - v) * 14.0 * self.scale) as i32, v); }
    fn hit(&self, l: LPARAM) -> Option<Hit> { let at = win::spot(l, self.scale); self.hots.iter().find(|h| h.0.has(at)).map(|h| h.1) }
}
impl View for Note {
    fn message(&mut self, m: u32, _: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE | win::LEFT => { let h = if m == WM_MOUSEMOVE { win::tell_when_left(self.me); self.hit(l) } else { None }; if h != self.hover { self.hover = h; self.paint(); } }
            WM_LBUTTONDOWN => self.down = self.hit(l),
            WM_LBUTTONUP => if let Some(h) = self.down.take() && self.hit(l) == Some(h) { self.end.set(h == Hit::Refresh); unsafe { PostQuitMessage(0); } },
            WM_TIMER | WM_CLOSE => unsafe { PostQuitMessage(0) },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { win::hand(self.hit(l).is_some()) }
    fn frame(&mut self) -> bool { self.put(); self.shown.moving() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{monkey, sys::reg::Raw};
    /// A PC with 144 pictures a second that is clogged up, and nobody is there: the only state in which something happens by itself
    const CLOGGED: Facts = Facts { cost: Some(9.8), before: None, limit: 3.0, load: 0.1, signed_in: 9 * HOUR, age: 9 * HOUR, idle: 20 * MINUTE, locked: false, remote: false, whole: false, film: false, call: false, last: None, later: None, fell: 0, hourly: false };
    fn nothing(f: Facts) -> bool { matches!(decide(&f), Do::Nothing(_)) }
    #[test]
    fn what_clogged_up_means() {
        for (hz, normal, ms) in [(144, None, 3.0), (60, None, 4.1666), (240, None, 3.0), (30, None, 8.3333), (144, Some(0.5), 3.0), (144, Some(1.6), 4.8), (60, Some(4.0), 12.0), (0, None, 250.0)] { assert!((limit(hz, normal) - ms).abs() < 0.001, "{hz} {normal:?}: {}", limit(hz, normal)); }
        // The measured states of a real PC: fresh, and after 75 hours
        for (ms, slow) in [(0.5, false), (0.6, false), (2.9, false), (7.0, true), (9.8, true), (17.0, true)] { assert_eq!(decide(&Facts { cost: Some(ms), limit: limit(144, Some(0.5)), ..CLOGGED }) == Do::Refresh, slow, "{ms}"); }
    }
    #[test]
    fn it_only_happens_when_it_disturbs_nobody() {
        let c = CLOGGED;
        assert_eq!(decide(&c), Do::Refresh);
        // Alone, each of these is a reason to leave it
        for (why, f) in [
            ("just signed in", Facts { signed_in: 9 * MINUTE, ..c }), ("just started", Facts { age: 9 * MINUTE, ..c }), ("it crashes", Facts { fell: 2, ..c }), ("locked", Facts { locked: true, ..c }), ("remote", Facts { remote: true, ..c }),
            ("game", Facts { whole: true, ..c }), ("film", Facts { film: true, ..c }), ("call", Facts { call: true, ..c }), ("busy", Facts { load: 0.9, ..c }), ("nothing to measure", Facts { cost: None, ..c }), ("smooth", Facts { cost: Some(0.5), ..c }), ("smooth by now", Facts { cost: Some(0.5), before: Some(9.0), ..c }),
            ("helped 5 hours ago", Facts { last: Some((5 * HOUR, true)), ..c }), ("did not help yesterday", Facts { last: Some((23 * HOUR, false)), ..c }),
            ("game and somebody works", Facts { whole: true, idle: 0, ..c }), ("call and somebody works", Facts { call: true, idle: 0, ..c }), ("a little slow, and somebody works", Facts { cost: Some(5.9), idle: 0, ..c }), ("wanted later", Facts { idle: 0, later: Some(3 * HOUR), ..c }), ("4 minutes", Facts { cost: Some(5.0), idle: 4 * MINUTE, ..c }),
        ] { assert!(nothing(f), "{why}: {:?}", decide(&f)); }
        // And these are none
        for (why, f) in [("one crash", Facts { fell: 1, ..c }), ("helped 7 hours ago", Facts { last: Some((7 * HOUR, true)), ..c }), ("did not help the day before", Facts { last: Some((25 * HOUR, false)), ..c }), ("wanted later, but is gone now", Facts { later: Some(MINUTE), ..c }), ("seen before the screen went off", Facts { cost: None, before: Some(9.0), ..c }), ("some load", Facts { load: 0.8, ..c })] { assert_eq!(decide(&f), Do::Refresh, "{why}"); }
        // Somebody is working, and it is bad
        for f in [Facts { idle: 0, ..c }, Facts { idle: 4 * MINUTE, cost: Some(6.1), ..c }, Facts { idle: 0, later: Some(5 * HOUR), ..c }] { assert_eq!(decide(&f), Do::Ask, "{f:?}"); }
    }
    /// Whether it is slow or not, but not over a game, a film, a call or a film of hClip, and not while somebody types
    #[test]
    fn every_hour_in_a_quiet_moment() {
        let h = Facts { hourly: true, cost: Some(0.5), idle: QUIET, ..CLOGGED };
        for f in [h, Facts { cost: None, ..h }, Facts { last: Some((HOUR, false)), ..h }, Facts { age: 55 * MINUTE, ..h }, Facts { load: 0.95, ..h }] { assert_eq!(decide(&f), Do::Refresh, "{f:?}"); }
        for f in [Facts { idle: QUIET - 1, ..h }, Facts { film: true, ..h }, Facts { call: true, ..h }] { assert_eq!(decide(&f), Do::Wait, "{f:?}"); }
        for f in [Facts { age: 54 * MINUTE, ..h }, Facts { whole: true, ..h }, Facts { locked: true, ..h }, Facts { remote: true, ..h }, Facts { fell: 2, ..h }, Facts { signed_in: MINUTE, ..h }] { assert!(nothing(f), "{f:?}"); }
        assert!(ours(r"C:\Users\x\HyperDesktop.exe") && !ours(r"C:\x\Discord.exe"));
    }
    #[test]
    fn learns_what_is_normal_and_remembers_what_it_saw() {
        let (mut r, h) = (Record::default(), 36_000_000_000u64);
        // A process that was old when it was first seen says nothing about what is normal
        r.learn(1, 75 * HOUR, 100 * h, 9.0, 3.0);
        assert_eq!((r.normal, r.seen), (None, Some((1, 100 * h, 9.0))));
        r.learn(1, 76 * HOUR, 101 * h, 8.0, 3.0);
        assert_eq!(r.seen, Some((1, 100 * h, 9.0)), "the worst one counts");
        r.add(Done { at: 102 * h, before: 9.0, after: None, went: true });
        assert!(!r.done[0].helped());
        // The new one: its first look tells whether it helped
        let born = (102 * h) as i64;
        r.learn(born, 20 * MINUTE, 103 * h, 0.8, 3.0);
        r.learn(born, 50 * MINUTE, 104 * h, 0.5, 3.0);
        r.learn(born, 80 * MINUTE, 104 * h, 0.7, 3.0);
        r.learn(born, 9 * HOUR, 112 * h, 2.0, 3.0);
        assert_eq!((r.normal, r.seen, r.done[0].after, r.done[0].helped()), (Some((born, 0.5)), None, Some(0.8), true));
        // The next one is another screen or another driver
        r.learn(born + 5, HOUR, 113 * h, 1.5, 3.0);
        assert_eq!(r.normal, Some((born + 5, 1.5)));
        for (before, after, went, helped) in [(9.8, Some(0.6), true, true), (9.8, Some(4.9), true, false), (9.8, Some(9.0), true, false), (9.8, None, true, false), (9.8, None, false, false)] { assert_eq!(Done { at: 0, before, after, went }.helped(), helped); }
        for n in 0..30 { r.add(Done { at: n, before: 1.0, after: None, went: false }); }
        assert_eq!((r.done.len(), r.done[9].at), (10, 29));
        let b = serde_json::to_vec(&r).unwrap();
        assert_eq!(serde_json::from_slice::<Record>(&b).unwrap(), r);
        assert_eq!(serde_json::from_slice::<Record>(b"{}").unwrap(), Record::default());
    }
    #[test]
    fn looks_three_times_before_it_believes_it() {
        let go = |l: &[Option<f32>]| { let (mut l, mut n) = (l.iter(), 0); let r = costs(3.0, Duration::ZERO, &mut || { n += 1; l.next().copied().flatten().map(|ms| Cost { ms, pictures: 144.0 }) }).0; (r, n) };
        assert_eq!([go(&[Some(0.5)]), go(&[Some(9.0), Some(8.0), Some(10.0)]), go(&[Some(9.0), Some(0.5)]), go(&[None]), go(&[Some(9.0), None])], [(Some(0.5), 1), (Some(8.0), 3), (Some(0.5), 2), (None, 1), (None, 2)]);
    }
    /// Windows reads the task and finds no mistake. Nothing is registered.
    #[test]
    fn windows_takes_the_task() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let xml = plan(&engine::sid(), Path::new(r"C:\ProgramData\Hyper Desktop\HyperDesktop.screen.exe"), Path::new(r"C:\Tom & <Jerry>\HyperDesktop.exe"), false);
        let hourly = plan(&engine::sid(), Path::new(r"C:\a.exe"), Path::new(r"C:\b.exe"), true);
        keep::register(&BSTR::from(NAME), &hourly, TASK_VALIDATE_ONLY).unwrap();
        assert!(hourly.contains("<Interval>PT15M</Interval>") && hourly.contains("<ExecutionTimeLimit>PT14M</ExecutionTimeLimit>"));
        keep::register(&BSTR::from(NAME), &xml, TASK_VALIDATE_ONLY).unwrap();
        assert!(keep::register(&BSTR::from(NAME), &xml.replace("PT30M", "often"), TASK_VALIDATE_ONLY).is_err(), "a mistake is found");
        for must in ["<Interval>PT30M</Interval>", "<Hidden>true</Hidden>", "<ExecutionTimeLimit>PT2M</ExecutionTimeLimit>", "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>", "<LogonType>InteractiveToken</LogonType>", "<RunLevel>HighestAvailable</RunLevel>", r#"<Arguments>--screen-care "C:\Tom &amp; &lt;Jerry&gt;\HyperDesktop.exe"</Arguments>"#] { assert!(xml.contains(must), "{must}"); }
        assert!(task().is_err() || there().is_some() || !program().exists(), "a test registers nothing");
    }
    #[test]
    fn a_test_changes_nothing() {
        assert!([When::Slow, When::Hourly, When::Never].iter().all(|w| switch(*w).is_err()));
        assert_eq!([ON, HOURLY, OFF, LEAVE].map(set), [2; 4]);
        leave();
        assert_eq!(REASONS.map(|r| r.0), [2, 3, 4, 5]);
        assert!(same("Tom", r"PC-1\tom") && same("Tom", "Tom") && !same("Tom", r"PC-1\Tim") && !same("", ""));
    }
    /// The task removes its own program while it runs. Its place is free at once.
    #[test]
    fn a_program_that_runs_leaves_its_place() {
        let d = std::path::absolute(format!("target/run/care-{}", std::process::id())).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.exe");
        std::fs::copy(crate::sys::system("ping.exe"), &p).unwrap();
        let mut runs = std::process::Command::new(&p).args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        keep::drop_file(&p);
        let free = !p.exists();
        runs.kill().unwrap();
        runs.wait().unwrap();
        std::fs::write(&p, "new").unwrap();
        keep::drop_file(&p);
        keep::drop_file(&p);
        assert!(free && !p.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// The answers of this PC make sense. Nothing is asked that needs more rights.
    #[test]
    fn reads_this_pc() {
        let up = unsafe { GetTickCount64() } / 1000;
        if let Some(s) = session() { assert!(!s.name.is_empty() && past(now(), s.at) <= up + 60, "{} {}", past(now(), s.at), up); }
        println!("idle {} s, whole {}, film {}, call {}, crashes {}, able {}, {} Hz, {:?}", idle(), whole(), film(), call(), fell(), able(), composer::rate(), composer::since());
        assert!(idle() <= up + 60);
        let (n, busy) = load(|| { std::thread::sleep(Duration::from_millis(200)); 7 });
        assert!(n == 7 && (0.0..=1.0).contains(&busy));
        for (code, is) in [("0xc0000005", true), ("0xC0000409", true), ("0x8898008d", true), ("0xffffffff", false), ("0x1", false), ("0x0", false), ("", false), ("x", false)] { assert_eq!(crash(code), is, "{code}"); }
    }
    #[test]
    fn hears_a_call_and_not_an_old_one() {
        const T: &str = r"Software\Hyper Desktop.Test\consent";
        let put = |k: &str, from: u64, to: u64| for (n, v) in [("LastUsedTimeStart", from), ("LastUsedTimeStop", to)] { reg::write(Root::User, &format!(r"{T}\{k}"), n, &Raw { kind: 11, data: v.to_le_bytes().to_vec() }).unwrap(); };
        let is = |here: bool| uses(T, 1000, &|p| { assert_eq!(p, r"C:\a\b.exe"); here });
        let _ = reg::remove_tree(Root::User, T);
        assert!(!is(true), "no list");
        put(r"NonPackaged\C:#a#b.exe", 2000, 3000);
        put("App_x", 2000, 2500);
        assert!(!is(true), "all have ended");
        put(r"NonPackaged\C:#a#b.exe", 900, 0);
        assert!(!is(true), "from before Windows started");
        put(r"NonPackaged\C:#a#b.exe", 2000, 0);
        assert!(is(true) && !is(false), "only while it runs");
        put("App_x", 2000, 0);
        assert!(is(false));
        reg::remove_tree(Root::User, T).unwrap();
        let all = Cell::new(None);
        let me = std::env::current_exe().unwrap();
        assert!(runs(&me.to_string_lossy(), &all) && !runs(r"C:\none\no-such.exe", &all));
    }
    /// The question can be read in both themes, takes no focus, and only "Refresh" is a yes
    #[test]
    fn asks_without_taking_the_keys() {
        monkey::apart("screencare");
        for (theme, scale) in [("dark", 1.0), ("light", 1.5)] {
            monkey::furnish(true, theme);
            for (hit, yes) in [(Some(Hit::Refresh), true), (Some(Hit::Later), false), (None, false)] {
                let front = unsafe { GetForegroundWindow() };
                let end = Rc::new(Cell::new(false));
                let (h, v) = win::open(Note::new(scale, end.clone()), win::floating("Hyper.ScreenCare")).unwrap();
                { let mut v = v.borrow_mut(); v.me = h; v.shown = Glide::at(1.0); }
                let l = monkey::smudges(|| v.borrow_mut().paint());
                assert!(l.is_empty(), "{theme}: {l:?}");
                unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
                let at = { let v = v.borrow(); assert!(v.hots.len() == 2 && monkey::collisions(&v.hots, |_, _| false).is_empty()); hit.map(|x| { let r = v.hots.iter().find(|y| y.1 == x).unwrap().0; LPARAM(((r.x + 6.0) * scale) as isize | (((r.y + 6.0) * scale) as isize) << 16) }) };
                unsafe { match at { Some(l) => { SendMessageW(h, WM_LBUTTONDOWN, None, Some(l)); SendMessageW(h, WM_LBUTTONUP, None, Some(l)); } None => { SendMessageW(h, WM_TIMER, Some(WPARAM(1)), None); } } }
                assert_eq!((end.get(), unsafe { GetForegroundWindow() }), (yes, front), "{hit:?}");
                v.borrow().surface.save(&format!("screencare-{theme}.bmp"));
                win::close(h);
                monkey::pump(1);
            }
        }
    }
}
