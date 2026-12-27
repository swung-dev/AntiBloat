//! Timers that count in the bar, and keeping the PC awake. Nothing runs while there is none.
use super::{live, sh};
use crate::ui::{sign, win};
use std::{cell::{Cell, RefCell}, time::{Duration, Instant}};
use windows::Win32::System::Power::*;

struct Timer { ends: Instant, all: u64, name: String }
thread_local! {
    static LIST: RefCell<Vec<Timer>> = const { RefCell::new(vec![]) };
    static AWAKE: Cell<Option<Option<Instant>>> = const { Cell::new(None) }; // on, and until when
}
/// 90 is "1:30", 3700 is "1:01:40".
pub fn short(n: u64) -> String { if n >= 3600 { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } else { format!("{}:{:02}", n / 60, n % 60) } }
/// "1 h 30 min".
pub fn long(n: u64) -> String { let l: Vec<String> = [(n / 3600, "h"), (n / 60 % 60, "min"), (n % 60, "s")].into_iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect(); l.join(" ") }

pub fn begin(n: u64, name: String) {
    LIST.with_borrow_mut(|l| { l.push(Timer { ends: Instant::now() + Duration::from_secs(n), all: n, name }); l.sort_by_key(|t| t.ends); });
    win::timer(sh(|s| s.hub), super::COUNT, 250);
    super::tell_all(super::REDRAW);
}
pub fn running() -> bool { LIST.with_borrow(|l| !l.is_empty()) }
/// Ends the one that is due next.
pub fn end() { LIST.with_borrow_mut(|l| if !l.is_empty() { l.remove(0); }); super::tell_all(super::REDRAW); }
/// So many seconds more for the one that is due next.
pub fn more(n: u64) { LIST.with_borrow_mut(|l| { if let Some(t) = l.first_mut() { t.ends += Duration::from_secs(n); t.all += n; } l.sort_by_key(|t| t.ends); }); super::tell_all(super::REDRAW); }
/// The one that is due next: seconds left, the part that has passed, its name, and how many there are.
pub fn next() -> Option<(u64, f32, String, usize)> { LIST.with_borrow(|l| l.first().map(|t| { let left = t.ends.saturating_duration_since(Instant::now()).as_secs_f32(); (left.ceil() as u64, 1.0 - left / t.all.max(1) as f32, t.name.clone(), l.len()) })) }
/// Four times a second while one runs, so that no second is shown late.
pub fn count() {
    let now = Instant::now();
    let over: Vec<Timer> = LIST.with_borrow_mut(|l| { let n = l.iter().take_while(|t| t.ends <= now).count(); l.drain(..n).collect() });
    for t in &over {
        live::say(live::News { rank: 1, sign: "\u{E916}", text: if t.name.is_empty() { format!("{} are over", long(t.all)) } else { format!("Time for {}", t.name) }, ms: 20_000, part: None, ink: live::Ink::Good, act: None });
        if !crate::DRY { unsafe { use windows::{Win32::Media::Audio::*, core::w}; let _ = PlaySoundW(w!("SystemNotification"), None, SND_ALIAS | SND_ASYNC); } }
    }
    if let Some(Some(until)) = AWAKE.get() && until <= now { awake(Some(None)); }
    if !running() && !matches!(AWAKE.get(), Some(Some(_))) { win::stop(sh(|s| s.hub), super::COUNT); }
    super::tell_all(super::REDRAW);
}
/// Screen and PC stay on. `None`: turns it over, otherwise for so many minutes, or off with an empty one.
pub fn awake(to: Option<Option<u64>>) {
    let on = match to { None => AWAKE.get().is_none(), Some(m) => m.is_some() };
    let until = to.flatten().filter(|m| *m > 0).map(|m| Instant::now() + Duration::from_secs(m * 60));
    AWAKE.set(on.then_some(until));
    if until.is_some() { win::timer(sh(|s| s.hub), super::COUNT, 1000); }
    if !crate::DRY { unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }); } }
    live::say(live::News { rank: 5, sign: sign::POWER, text: if on { "The PC stays awake".into() } else { "The PC may sleep again".into() }, ms: 2500, part: None, ink: live::Ink::Plain, act: None });
    super::tell_all(super::REDRAW);
}
pub fn is_awake() -> bool { AWAKE.get().is_some() }

#[cfg(test)]
mod tests {
    use super::*;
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
