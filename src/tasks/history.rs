//! How long each app was in front, how much it has worked and what it has sent, day by day. Kept on this PC only, and only by the desktop, which runs all the time.
use crate::sys::procs::{self, Lister};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, path::PathBuf, sync::Mutex, time::Instant};
use windows::Win32::{System::{SystemInformation::*, Threading::PROCESS_QUERY_LIMITED_INFORMATION}, UI::Input::KeyboardAndMouse::*};

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Use { /** Seconds of the processor. */ pub cpu: f64, /** Seconds in front. */ pub front: f64, /** Bytes over the network. */ pub net: u64 }
/// Day, program, use.
pub type Days = BTreeMap<String, BTreeMap<String, Use>>;
const KEEP: usize = 31;

fn file() -> PathBuf { crate::config::home().join("usage.json") }
pub fn read() -> Days { std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn write(d: &Days) { if crate::DRY { return; } let new = file().with_extension("new"); if serde_json::to_string(d).is_ok_and(|t| std::fs::write(&new, t).is_ok()) { let _ = std::fs::rename(new, file()); } }
/// Everything is forgotten.
pub fn forget() {
    if !crate::DRY { let _ = std::fs::remove_file(file()); }
    if let Ok(mut k) = KEEPER.lock() { *k = None; }
}
/// The last `n` days together, the most used app first.
pub fn sum(d: &Days, n: usize) -> Vec<(String, Use)> {
    let mut all: BTreeMap<&str, Use> = BTreeMap::new();
    let from = day(n as i64 - 1);
    for (_, apps) in d.iter().filter(|x| *x.0 >= from) { for (p, u) in apps { let a = all.entry(p).or_default(); a.cpu += u.cpu; a.front += u.front; a.net += u.net; } }
    let mut l: Vec<(String, Use)> = all.into_iter().map(|(p, u)| (p.to_string(), u)).collect();
    l.sort_by(|a, b| b.1.front.total_cmp(&a.1.front).then(b.1.cpu.total_cmp(&a.1.cpu)));
    l
}
/// The date `ago` days before today.
fn day(ago: i64) -> String {
    let t = unsafe { GetLocalTime() };
    date(days_since(t.wYear as i64, t.wMonth as i64, t.wDay as i64) - ago)
}
// The calendar as a count of days, after Howard Hinnant
fn days_since(y: i64, m: i64, d: i64) -> i64 { let y = if m <= 2 { y - 1 } else { y }; let e = y.div_euclid(400); let o = y - e * 400; let n = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; e * 146097 + o * 365 + o / 4 - o / 100 + n }
fn date(z: i64) -> String { let e = z.div_euclid(146097); let d = z - e * 146097; let o = (d - d / 1460 + d / 36524 - d / 146096) / 365; let n = d - (365 * o + o / 4 - o / 100); let m = (5 * n + 2) / 153; let (day, month) = (n - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 }); format!("{:04}-{month:02}-{day:02}", o + e * 400 + if month <= 2 { 1 } else { 0 }) }

#[derive(Default)]
struct Keeper { days: Days, lister: Lister, /** Of each process: its program, its time and its bytes so far. */ last: HashMap<(u32, i64), (String, u64, u64)>, began: bool, front: String, since: Option<Instant>, saved: u32 }
static KEEPER: Mutex<Option<Keeper>> = Mutex::new(None);

/// Another window is in front, or still the same one: the time since the last call belongs to the one before.
pub fn front(exe: &str) {
    let Ok(mut k) = KEEPER.lock() else { return };
    let k = k.get_or_insert_with(|| Keeper { days: read(), ..Default::default() });
    let spent = k.since.replace(Instant::now()).map_or(0.0, |s| s.elapsed().as_secs_f64());
    // Nobody has touched anything for five minutes: not used, unless it fills the screen like a film
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let away = unsafe { GetLastInputInfo(&mut i).as_bool() && GetTickCount().wrapping_sub(i.dwTime) > 300_000 } && !crate::ui::win::screens().first().is_some_and(crate::ui::win::covered);
    let was = std::mem::replace(&mut k.front, exe.to_lowercase());
    if !was.is_empty() && !away && spent < 180.0 { k.days.entry(day(0)).or_default().entry(was).or_default().front += spent; }
}
/// Once a minute, on a thread of its own: what everything has done since.
pub fn note() {
    let Ok(mut k) = KEEPER.lock() else { return };
    let k = k.get_or_insert_with(|| Keeper { days: read(), ..Default::default() });
    let today = day(0);
    let list = k.lister.read();
    let mut last = HashMap::with_capacity(list.len());
    for p in list.iter().filter(|p| p.id != 0) {
        let key = (p.id, p.born);
        let net = procs::open(p.id, PROCESS_QUERY_LIMITED_INFORMATION).and_then(|o| o.net()).map_or(0, |n| n.0 + n.1);
        let old = k.last.remove(&key);
        // One that was there before anybody counted begins at what it has now, a new one at nothing
        let (path, ran, sent) = old.unwrap_or_else(|| (procs::path_of(p.id).to_lowercase(), if k.began { 0 } else { p.ran }, if k.began { 0 } else { net }));
        let (cpu, bytes) = (p.ran.saturating_sub(ran) as f64 / 1e7, net.saturating_sub(sent));
        if path.contains(":\\") && (cpu > 0.0 || bytes > 0) { let u = k.days.entry(today.clone()).or_default().entry(path.clone()).or_default(); u.cpu += cpu; u.net += bytes; }
        last.insert(key, (path, p.ran, net));
    }
    (k.last, k.began) = (last, true);
    while k.days.len() > KEEP { k.days.pop_first(); }
    k.saved += 1;
    if k.saved.is_multiple_of(5) { write(&k.days); }
}
/// Before the end, or when somebody wants to look.
pub fn save() { if let Ok(k) = KEEPER.lock() && let Some(k) = k.as_ref() { write(&k.days); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_days() {
        for (y, m, d, s) in [(2026, 12, 25, "2026-12-25"), (2028, 2, 29, "2028-02-29"), (2027, 1, 1, "2027-01-01"), (2000, 3, 1, "2000-03-01")] { assert_eq!(date(days_since(y, m, d)), s); }
        assert_eq!(date(days_since(2027, 1, 1) - 1), "2026-12-31");
        let u = |f: f64| Use { cpu: 1.0, front: f, net: 10 };
        let d = Days::from([(day(0), BTreeMap::from([("a".to_string(), u(5.0)), ("b".into(), u(9.0))])), (day(3), BTreeMap::from([("a".to_string(), u(50.0))])), (day(20), BTreeMap::from([("c".to_string(), u(1.0))]))]);
        assert_eq!(sum(&d, 1).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(sum(&d, 7)[0], ("a".into(), Use { cpu: 2.0, front: 55.0, net: 20 }));
        assert_eq!(sum(&d, 30).len(), 3);
    }
    #[test]
    fn notes_what_works() {
        note();
        let t = Instant::now();
        while t.elapsed().as_millis() < 300 { std::hint::black_box(1); }
        let began = Instant::now();
        note();
        println!("one note takes {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
        let me = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        let k = KEEPER.lock().unwrap();
        assert!(k.as_ref().unwrap().days[&day(0)][&me].cpu > 0.2);
    }
}
