//! Timers and "keep awake".
use super::{live, sh};
use crate::ui::{sign, win};
use std::{cell::{Cell, RefCell}, time::{Duration, Instant}};
use windows::Win32::System::Power::*;

struct Timer { ends: Instant, all: u64, name: String }
thread_local! {
    static LIST: RefCell<Vec<Timer>> = const { RefCell::new(vec![]) };
    static AWAKE: Cell<Option<Option<Instant>>> = const { Cell::new(None) }; // on, and until when
}
/// 90 -> "1:30", 3700 -> "1:01:40"
pub fn short(n: u64) -> String { if n >= 3600 { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } else { format!("{}:{:02}", n / 60, n % 60) } }
/// "1 h 30 min"
pub fn long(n: u64) -> String { let l: Vec<String> = [(n / 3600, "h"), (n / 60 % 60, "min"), (n % 60, "s")].into_iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect(); l.join(" ") }

pub fn begin(n: u64, name: String) {
    LIST.with_borrow_mut(|l| { l.push(Timer { ends: Instant::now() + Duration::from_secs(n), all: n, name }); l.sort_by_key(|t| t.ends); });
    beat();
    super::tell_all(super::REDRAW);
}
/// Milliseconds until something changes: the next whole second of the timer that is due first, or the end of "keep awake"
fn wait(now: Instant, timer: Option<Instant>, awake: Option<Instant>) -> Option<u32> {
    let left = |t: Instant| t.saturating_duration_since(now).as_millis() as u64;
    let next = |t: Instant| match left(t) { 0 => 0, n => (n - 1) % 1000 + 1 };
    timer.map(next).into_iter().chain(awake.map(left)).min().map(|n| n.clamp(10, 60_000_000) as u32)
}
fn beat() {
    let hub = sh(|s| s.hub);
    match wait(Instant::now(), LIST.with_borrow(|l| l.first().map(|t| t.ends)), AWAKE.get().flatten()) { Some(ms) => win::timer(hub, super::COUNT, ms), None => win::stop(hub, super::COUNT) }
}
pub fn running() -> bool { LIST.with_borrow(|l| !l.is_empty()) }
pub fn end() { LIST.with_borrow_mut(|l| if !l.is_empty() { l.remove(0); }); super::tell_all(super::REDRAW); }
pub fn more(n: u64) { LIST.with_borrow_mut(|l| { if let Some(t) = l.first_mut() { t.ends += Duration::from_secs(n); t.all += n; } l.sort_by_key(|t| t.ends); }); beat(); super::tell_all(super::REDRAW); }
/// Next timer: seconds left, progress, label, number of timers
pub fn next() -> Option<(u64, f32, String, usize)> { LIST.with_borrow(|l| l.first().map(|t| { let left = t.ends.saturating_duration_since(Instant::now()).as_secs_f32(); (left.ceil() as u64, 1.0 - left / t.all.max(1) as f32, t.name.clone(), l.len()) })) }
/// As each second begins
pub fn count() {
    let now = Instant::now();
    let over: Vec<Timer> = LIST.with_borrow_mut(|l| { let n = l.iter().take_while(|t| t.ends <= now).count(); l.drain(..n).collect() });
    for t in &over {
        live::say(live::News { rank: 1, sign: "\u{E916}", text: if t.name.is_empty() { format!("{} are over", long(t.all)) } else { format!("Time for {}", t.name) }, ms: 20_000, part: None, ink: live::Ink::Good, act: None });
        if !crate::DRY { unsafe { use windows::{Win32::Media::Audio::*, core::w}; let _ = PlaySoundW(w!("SystemNotification"), None, SND_ALIAS | SND_ASYNC); } }
    }
    if let Some(Some(until)) = AWAKE.get() && until <= now { awake(Some(None)); }
    beat();
    super::tell_all(super::REDRAW);
}
/// `None`: toggle. `Some(n)`: for n minutes. `Some(None)`: off.
pub fn awake(to: Option<Option<u64>>) {
    let on = match to { None => AWAKE.get().is_none(), Some(m) => m.is_some() };
    let until = to.flatten().filter(|m| *m > 0).map(|m| Instant::now() + Duration::from_secs(m * 60));
    AWAKE.set(on.then_some(until));
    beat();
    if !crate::DRY { unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }); } }
    live::say(live::News { rank: 5, sign: sign::POWER, text: if on { "The PC stays awake".into() } else { "The PC may sleep again".into() }, ms: 2500, part: None, ink: live::Ink::Plain, act: None });
    super::tell_all(super::REDRAW);
}
pub fn is_awake() -> bool { AWAKE.get().is_some() }

#[cfg(test)]
mod tests {
    use super::*;
    /// It wakes once a second and not more, and at the end
    #[test]
    fn wakes_when_a_second_begins() {
        let now = Instant::now();
        let at = |ms: u64| Some(now + Duration::from_millis(ms));
        for (timer, awake, ms) in [(at(5_300), None, 300), (at(5_000), None, 1000), (at(5_001), None, 10), (at(0), None, 10), (at(700), at(200), 200), (None, at(7_200_000), 7_200_000)] { assert_eq!(wait(now, timer, awake), Some(ms), "{timer:?} {awake:?}"); }
        assert_eq!(wait(now, None, None), None);
    }
    #[test]
    fn counts_down() {
        assert_eq!((short(90), short(3700), long(5400), long(75)), ("1:30".into(), "1:01:40".into(), "1 h 30 min".into(), "1 min 15 s".into()));
        begin(600, "pizza".into());
        begin(5, String::new());
        let n = next().unwrap();
        assert!(n.0 <= 5 && n.1 < 0.5 && n.3 == 2, "the one that is due first");
        LIST.with_borrow_mut(|l| l[0].ends = Instant::now());
        count();
        assert_eq!(next().unwrap().2, "pizza");
        assert!(live::now().unwrap().text.contains("5 s"));
        end();
        assert!(!running() && next().is_none());
        live::clear();
        awake(None); assert!(is_awake()); awake(None); assert!(!is_awake());
        live::clear();
    }
}
