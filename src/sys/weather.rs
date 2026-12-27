//! The weather of a place that somebody has typed in, from Open-Meteo: without an account, without a key, and without asking Windows where this PC is.
use super::net;
use crate::ui::win;
use std::sync::Mutex;
use windows::Win32::Foundation::HWND;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sky { Clear, Some, Cloud, Fog, Rain, Snow, Storm }
#[derive(Clone, PartialEq, Debug)]
pub struct Day { /** Of the week, 0 is Monday. */ pub week: usize, pub sky: Sky, pub low: f32, pub high: f32 }
#[derive(Clone, PartialEq, Debug)]
pub struct Weather { pub place: String, pub sky: Sky, pub night: bool, pub now: f32, pub feels: f32, pub days: Vec<Day> }
static NOW: Mutex<Option<Weather>> = Mutex::new(None);
/// What was asked for, and where that is.
static PLACE: Mutex<Option<(String, String, f64, f64)>> = Mutex::new(None);
const HOSTS: [&str; 2] = ["geocoding-api.open-meteo.com", "api.open-meteo.com"];

pub fn now() -> Option<Weather> { NOW.lock().ok()?.clone() }
pub fn forget() { if let Ok(mut n) = NOW.lock() { *n = None; } }

/// The numbers of the World Meteorological Organization.
fn sky(code: u64) -> Sky { match code { 0 => Sky::Clear, 1 | 2 => Sky::Some, 3 => Sky::Cloud, 45 | 48 => Sky::Fog, 71..=77 | 85 | 86 => Sky::Snow, 95..=99 => Sky::Storm, _ => Sky::Rain } }
impl Sky { pub fn says(self) -> &'static str { match self { Sky::Clear => "Clear", Sky::Some => "Some clouds", Sky::Cloud => "Cloudy", Sky::Fog => "Fog", Sky::Rain => "Rain", Sky::Snow => "Snow", Sky::Storm => "Thunderstorm" } } }
/// In the unit of the user.
pub fn degrees(c: f32, f: bool) -> String { let v = (if f { c * 1.8 + 32.0 } else { c }).round() as i32; format!("{v}\u{B0}") }
/// 0 is Monday.
fn week(date: &str) -> Option<usize> {
    let p: Vec<i64> = date.split('-').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = p[..] else { return None };
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let n = 365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + d;
    Some(((n + 1) % 7) as usize)
}
fn read(t: &[u8], place: &str) -> Option<Weather> {
    let v: serde_json::Value = serde_json::from_slice(t).ok()?;
    let (c, d) = (&v["current"], &v["daily"]);
    let n = |v: &serde_json::Value| v.as_f64().map(|v| v as f32);
    let l = |k: &str, i: usize| d[k].get(i).cloned().unwrap_or_default();
    let days = (0..d["time"].as_array()?.len().min(7)).filter_map(|i| Some(Day { week: week(l("time", i).as_str()?)?, sky: sky(l("weather_code", i).as_u64()?), low: n(&l("temperature_2m_min", i))?, high: n(&l("temperature_2m_max", i))? })).collect();
    Some(Weather { place: place.into(), sky: sky(c["weather_code"].as_u64()?), night: c["is_day"].as_u64() == Some(0), now: n(&c["temperature_2m"])?, feels: n(&c["apparent_temperature"])?, days })
}
fn found(t: &[u8]) -> Option<(String, f64, f64)> { let v: serde_json::Value = serde_json::from_slice(t).ok()?; let r = v["results"].get(0)?; Some((r["name"].as_str()?.into(), r["latitude"].as_f64()?, r["longitude"].as_f64()?)) }
fn escaped(q: &str) -> String { q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn look(asked: &str) -> Result<Weather, String> {
    let known = PLACE.lock().ok().and_then(|p| p.clone()).filter(|p| p.0 == asked);
    let (_, name, lat, lon) = match known {
        Some(p) => p,
        None => {
            let (n, a, b) = found(&net::get(&format!("https://{}/v1/search?count=1&format=json&name={}", HOSTS[0], escaped(asked)), &HOSTS, 1 << 16)?).ok_or("no such place")?;
            let p = (asked.to_string(), n, a, b);
            if let Ok(mut l) = PLACE.lock() { *l = Some(p.clone()); }
            p
        }
    };
    // Two digits are a kilometre. Nobody needs to know it better
    let t = net::get(&format!("https://{}/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,apparent_temperature,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5", HOSTS[1]), &HOSTS, 1 << 16)?;
    read(&t, &name).ok_or("another answer than expected".into())
}
/// On a thread of its own. `message` once there is something new, w 1: it did not work.
pub fn ask(place: &str, to: HWND, message: u32) {
    if crate::DRY || place.trim().is_empty() { return; }
    let (p, h) = (place.trim().to_string(), to.0 as isize);
    std::thread::spawn(move || {
        let r = look(&p);
        if let Err(e) = &r { crate::log(&format!("weather: {e}")); }
        let bad = r.is_err();
        if let (Ok(w), Ok(mut n)) = (r, NOW.lock()) { *n = Some(w); }
        win::post(HWND(h as _), message, bad as usize, 0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_answer() {
        let t = br#"{"current":{"temperature_2m":7.3,"apparent_temperature":3.1,"weather_code":3,"is_day":0},"daily":{"time":["2026-12-27","2026-12-28"],"weather_code":[61,95],"temperature_2m_max":[9.1,8.9],"temperature_2m_min":[3.8,-3.7]}}"#;
        let w = read(t, "Berlin").unwrap();
        assert_eq!((w.sky, w.night, w.now, w.days.len()), (Sky::Cloud, true, 7.3, 2));
        assert_eq!((w.days[0].week, w.days[1].week, w.days[1].sky), (6, 0, Sky::Storm), "27 December 2026 is a Sunday");
        assert_eq!((degrees(-3.7, false), degrees(-3.7, true)), ("-4\u{B0}".into(), "25\u{B0}".into()));
        for bad in [&b""[..], b"{}", b"[]", br#"{"current":{},"daily":{"time":["x"]}}"#] { assert!(read(bad, "x").is_none()); }
        assert_eq!(found(br#"{"results":[{"name":"Bern","latitude":46.9,"longitude":7.4}]}"#).unwrap().0, "Bern");
        assert!(found(b"{}").is_none() && week("2024-02-29") == Some(3) && week("nonsense").is_none());
    }
}
