//! The live spot: the middle of the bar says what is going on right now, one thing at a time, and goes back to the song.
use super::{sh, timers};
use crate::ui::win;
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink { Plain, Good, Warn, Bad }
/// `rank`: 1 comes before everything else. `ms`: how long it stays. `part`: shown as a line that is this full.
#[derive(Clone)]
pub struct News { pub rank: u8, pub sign: &'static str, pub text: String, pub ms: u64, pub part: Option<f32>, pub ink: Ink, pub act: Option<Rc<dyn Fn()>> }
struct Said { n: News, until: Instant }
thread_local!(static LIST: RefCell<Vec<Said>> = const { RefCell::new(vec![]) });

/// Which of them is seen: the lowest rank, and among equals the newest.
fn first(l: &[(u8, Instant)], now: Instant) -> Option<usize> { l.iter().enumerate().filter(|x| x.1.1 > now).min_by_key(|x| (x.1.0, std::cmp::Reverse(x.0))).map(|x| x.0) }

/// Something has happened. News with the same sign takes the place of the older one, so that a volume that is being turned stays one thing.
pub fn say(n: News) {
    let now = Instant::now();
    LIST.with_borrow_mut(|l| { l.retain(|s| s.until > now && s.n.sign != n.sign); l.push(Said { until: now + Duration::from_millis(n.ms), n }); });
    beat();
    super::tell_all(super::REDRAW);
}
/// Somebody has dealt with it.
pub fn dismiss(sign: &str) { LIST.with_borrow_mut(|l| l.retain(|s| s.n.sign != sign)); super::tell_all(super::REDRAW); }
/// Wakes up when the next one is over.
pub fn beat() {
    let now = Instant::now();
    let next = LIST.with_borrow_mut(|l| { l.retain(|s| s.until > now); l.iter().map(|s| s.until).min() });
    let hub = sh(|s| s.hub);
    match next { Some(t) => win::timer(hub, super::NEWSOVER, t.saturating_duration_since(now).as_millis() as u32 + 20), None => win::stop(hub, super::NEWSOVER) }
}
/// What the spot shows at the moment. A timer counts there for as long as it runs, below news of the first three ranks.
pub fn now() -> Option<News> {
    let now = Instant::now();
    let said = LIST.with_borrow(|l| first(&l.iter().map(|s| (s.n.rank, s.until)).collect::<Vec<_>>(), now).map(|i| l[i].n.clone()));
    let timer = timers::next().map(|(left, part, name, many)| News { rank: 4, sign: "\u{E916}", text: format!("{}{}{}", timers::short(left), if name.is_empty() { String::new() } else { format!("  {name}") }, if many > 1 { format!("  +{}", many - 1) } else { String::new() }), ms: 0, part: Some(part), ink: Ink::Plain, act: Some(Rc::new(timers::end)) });
    match (said, timer) { (Some(a), Some(b)) => Some(if a.rank <= b.rank { a } else { b }), (a, b) => a.or(b) }
}
#[cfg(test)]
pub fn clear() { LIST.with_borrow_mut(|l| l.clear()); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_most_important_is_seen() {
        let t = Instant::now();
        let (old, later) = (t - Duration::from_secs(1), t + Duration::from_secs(5));
        assert_eq!(first(&[], t), None);
        assert_eq!(first(&[(5, later), (2, later), (3, later)], t), Some(1));
        assert_eq!(first(&[(5, later), (2, old), (3, later)], t), Some(2), "that one is over");
        assert_eq!(first(&[(2, later), (2, later)], t), Some(1), "the newest of two equals");
        let n = |rank, sign, text: &str| News { rank, sign, text: text.into(), ms: 5000, part: None, ink: Ink::Plain, act: None };
        clear();
        say(n(5, "a", "a stick")); say(n(2, "b", "40%")); say(n(2, "b", "44%"));
        assert_eq!(now().unwrap().text, "44%");
        assert_eq!(LIST.with_borrow(|l| l.len()), 2);
        clear();
        assert!(now().is_none());
    }
}
