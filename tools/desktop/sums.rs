//! Calculator, units, dates and timers for Start. It works while somebody types, so everything here ends at once, whatever stands there.

/// Longer lines are no sum, no date and no name of anything
pub const MOST: usize = 200;

struct Read<'a> { s: &'a [u8], at: usize, deep: u32, /** Contains an operation */ did: bool }
impl Read<'_> {
    fn skip(&mut self) { while self.s.get(self.at) == Some(&b' ') { self.at += 1; } }
    fn eat(&mut self, w: &str) -> bool { self.skip(); if self.s[self.at..].starts_with(w.as_bytes()) { self.at += w.len(); true } else { false } }
    fn word(&mut self, w: &str) -> bool { self.skip(); let e = self.at + w.len(); if self.s[self.at..].starts_with(w.as_bytes()) && !self.s.get(e).is_some_and(|c| c.is_ascii_alphanumeric()) { self.at = e; true } else { false } }
    fn sum(&mut self) -> Option<f64> {
        let mut a = self.product()?;
        loop {
            let minus = if self.eat("+") { false } else if self.eat("-") { true } else { return Some(a) };
            self.did = true;
            let from = self.at;
            let b = self.product()?;
            // 200 + 10% = 220
            let part = self.s[from..self.at].iter().rev().find(|c| **c != b' ') == Some(&b'%');
            let b = if part { a * b } else { b };
            a += if minus { -b } else { b };
        }
    }
    fn product(&mut self) -> Option<f64> {
        let mut a = self.power()?;
        loop {
            if self.s[self.at..].starts_with(b"**") { return None; }
            if self.eat("*") || self.word("x") || self.word("of") { self.did = true; a *= self.power()?; } else if self.eat("/") { self.did = true; let b = self.power()?; if b == 0.0 { return None; } a /= b; } else if self.word("mod") { self.did = true; let b = self.power()?; if b == 0.0 { return None; } a = a.rem_euclid(b); } else { return Some(a); }
        }
    }
    fn power(&mut self) -> Option<f64> {
        if self.eat("-") { return self.power().map(|v| -v); }
        let a = self.value()?;
        if self.eat("^") { self.did = true; return Some(a.powf(self.power()?)); }
        Some(a)
    }
    fn value(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 200 { return None; }
        self.skip();
        let mut v = if self.eat("(") { let v = self.sum()?; if !self.eat(")") { return None; } v } else {
            type One = fn(f64) -> f64;
            const NAMED: [(&str, One); 11] = [("sqrt", f64::sqrt), ("sin", |v| v.to_radians().sin()), ("cos", |v| v.to_radians().cos()), ("tan", |v| v.to_radians().tan()), ("ln", f64::ln), ("log", f64::log10), ("abs", f64::abs), ("round", f64::round), ("floor", f64::floor), ("ceil", f64::ceil), ("exp", f64::exp)];
            if let Some(f) = NAMED.iter().find(|f| self.word(f.0)).map(|f| f.1) { self.did = true; f(self.value()?) } else if self.word("pi") { self.did = true; std::f64::consts::PI } else { self.number()? }
        };
        loop { if self.eat("%") { v /= 100.0; self.did = true; } else if self.eat("!") { if !(0.0..=170.0).contains(&v) || v.fract() != 0.0 { return None; } v = (1..=v as u32).map(f64::from).product(); self.did = true; } else { break; } }
        self.deep -= 1;
        v.is_finite().then_some(v)
    }
    fn number(&mut self) -> Option<f64> {
        let r = &self.s[self.at..];
        for (sign, base) in [("0x", 16), ("0b", 2)] {
            if r.starts_with(sign.as_bytes()) {
                let n = r[2..].iter().take_while(|c| (**c as char).is_digit(base)).count();
                let v = i64::from_str_radix(std::str::from_utf8(&r[2..2 + n]).ok()?, base).ok()?;
                (self.at, self.did) = (self.at + 2 + n, true);
                return Some(v as f64);
            }
        }
        let n = r.iter().take_while(|c| c.is_ascii_digit() || matches!(c, b'.' | b',')).count();
        self.at += n;
        written(std::str::from_utf8(&r[..n]).ok()?, english())
    }
}
/// Windows writes numbers with a point here, so a comma before three digits stands between thousands
fn english() -> bool {
    use windows::Win32::Globalization::*;
    static IS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| { let mut b = [0u16; 8]; unsafe { GetLocaleInfoEx(None, LOCALE_SDECIMAL, Some(&mut b)) > 0 && b[0] == b'.' as u16 } });
    *IS
}
/// 1,234,567.8, 1.234.567,8 and 1,5. "1,234" is a thousand or a little more than one, that depends on the country.
fn written(t: &str, english: bool) -> Option<f64> {
    let (dot, comma) = (t.matches('.').count(), t.matches(',').count());
    let thousands = english && comma == 1 && dot == 0 && t.split_once(',').is_some_and(|(a, b)| (1..=3).contains(&a.len()) && a != "0" && b.len() == 3);
    let t = if dot > 0 && comma > 0 { if t.rfind('.') > t.rfind(',') { t.replace(',', "") } else { t.replace('.', "").replace(',', ".") } } else if comma > 1 || dot > 1 || thousands { t.replace([',', '.'], "") } else { t.replace(',', ".") };
    t.parse().ok()
}
/// `None`: not a calculation, or just a number
fn sum(s: &str) -> Option<f64> {
    let s = s.replace('\u{D7}', "*").replace('\u{F7}', "/").replace('\u{221A}', "sqrt ").replace('\u{2212}', "-");
    if !s.is_ascii() || s.len() > MOST { return None; }
    let mut r = Read { s: s.as_bytes(), at: 0, deep: 0, did: false };
    let v = r.sum()?;
    r.skip();
    (r.at == r.s.len() && r.did && v.is_finite()).then_some(v)
}
/// Rounds away floating point noise
pub fn show(v: f64) -> String {
    if v == 0.0 { return "0".into(); }
    let a = v.abs();
    if !(1e-6..1e15).contains(&a) { return format!("{v:.8e}").replace(".00000000e", "e"); }
    let digits = (11 - a.log10().floor() as i32).clamp(0, 12) as usize;
    let s = format!("{v:.digits$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// Names and factor to the base unit
const UNITS: &[&[(&str, f64)]] = &[
    &[("m meter metre meters metres", 1.0), ("km kilometer kilometre kilometers kilometres", 1000.0), ("cm centimeter centimetre centimeters", 0.01), ("mm millimeter millimetre millimeters", 0.001), ("mi mile miles", 1609.344), ("yd yard yards", 0.9144), ("ft foot feet", 0.3048), ("in inch inches", 0.0254), ("nmi", 1852.0)],
    &[("kg kilogram kilograms kilo kilos", 1.0), ("g gram grams", 0.001), ("mg", 1e-6), ("t ton tons tonne tonnes", 1000.0), ("lb lbs pound pounds", 0.45359237), ("oz ounce ounces", 0.028349523125), ("st stone", 6.35029318)],
    &[("s sec second seconds", 1.0), ("ms", 0.001), ("min mins minute minutes", 60.0), ("h hr hour hours", 3600.0), ("d day days", 86400.0), ("w week weeks", 604800.0), ("y year years", 31556952.0), ("month months", 2629746.0)],
    &[("b byte bytes", 1.0), ("kb", 1e3), ("mb", 1e6), ("gb", 1e9), ("tb", 1e12), ("pb", 1e15), ("kib", 1024.0), ("mib", 1048576.0), ("gib", 1073741824.0), ("tib", 1099511627776.0), ("bit bits", 0.125), ("mbit", 125e3), ("gbit", 125e6)],
    &[("l liter litre liters litres", 1.0), ("ml", 0.001), ("cl", 0.01), ("dl", 0.1), ("gal gallon gallons", 3.785411784), ("pt pint pints", 0.473176473), ("cup cups", 0.2365882365), ("floz", 0.0295735295625), ("m3", 1000.0)],
    &[("m2 sqm", 1.0), ("km2", 1e6), ("ha hectare hectares", 1e4), ("acre acres", 4046.8564224), ("ft2 sqft", 0.09290304)],
    &[("km/h kmh kph", 1.0), ("m/s", 3.6), ("mph", 1.609344), ("kn knot knots", 1.852)],
    &[("j", 1.0), ("kj", 1000.0), ("cal", 4.184), ("kcal", 4184.0), ("wh", 3600.0), ("kwh", 3.6e6)],
    &[("w watt", 1.0), ("kw", 1000.0), ("hp ps", 735.49875)],
    &[("bar", 1.0), ("psi", 0.0689475729), ("pa", 1e-5), ("hpa", 0.001), ("kpa", 0.01), ("atm", 1.01325)],
];
fn unit(s: &str) -> Option<(usize, f64, &'static str)> { UNITS.iter().enumerate().find_map(|(k, l)| l.iter().find(|u| u.0.split(' ').any(|n| n == s)).map(|u| (k, u.1, u.0.split(' ').next().unwrap_or("")))) }
/// "5 ft in cm", "72 f to c", "2.5 h in min"
fn convert(s: &str) -> Option<(String, String)> {
    let (left, to) = [" in ", " to ", " as "].iter().find_map(|w| s.rsplit_once(w))?;
    let (left, to) = (left.trim(), to.trim());
    let cut = left.char_indices().find(|(i, c)| c.is_alphabetic() || *c == '\u{B0}' && *i > 0)?.0;
    let (n, from) = (left[..cut].trim(), left[cut..].trim());
    let v = if n.is_empty() { 1.0 } else { written(n, english()).or_else(|| sum(n))? };
    let heat = |u: &str| match u.trim_start_matches('\u{B0}') { "c" | "celsius" => Some(0), "f" | "fahrenheit" => Some(1), "k" | "kelvin" => Some(2), _ => None };
    if let (Some(a), Some(b)) = (heat(from), heat(to)) {
        let c: f64 = match a { 0 => v, 1 => (v - 32.0) / 1.8, _ => v - 273.15 };
        let r = match b { 0 => c, 1 => c * 1.8 + 32.0, _ => c + 273.15 };
        return Some((format!("{} {}", show((r * 1e4).round() / 1e4), ["\u{B0}C", "\u{B0}F", "K"][b]), show((r * 1e4).round() / 1e4)));
    }
    let ((ka, fa, _), (kb, fb, name)) = (unit(from)?, unit(to)?);
    if ka != kb { return None; }
    let r = show(v * fa / fb);
    Some((format!("{r} {name}"), r))
}
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
fn days(y: i64, m: i64, d: i64) -> i64 { let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) }; 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * (m - 3) + 2) / 5 + d }
fn date(n: i64) -> (i64, i64, i64) { let mut y = n * 400 / 146_097; while days(y + 1, 1, 1) <= n { y += 1; } while days(y, 1, 1) > n { y -= 1; } let m = (1..=12).rev().find(|m| days(y, *m, 1) <= n).unwrap_or(1); (y, m, n - days(y, m, 1) + 1) }
/// "24 dec", "dec 24", "24.12.", "2027-01-31". Without a year: the next one.
fn day_of(s: &str, today: (i64, i64, i64)) -> Option<i64> {
    let p: Vec<&str> = s.split([' ', '.', '-', '/', ',']).filter(|p| !p.is_empty()).collect();
    let num = |s: &str| s.trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th").parse::<i64>().ok();
    let month = |s: &str| if s.len() >= 3 { MONTHS.iter().position(|m| s.starts_with(m)).map(|m| m as i64 + 1) } else { None };
    let (y, m, d) = match p.as_slice() {
        [a, b, r @ ..] if month(b).is_some() => (r.first().map(|y| num(y)), month(b)?, num(a)?),
        [a, b, r @ ..] if month(a).is_some() => (r.first().map(|y| num(y)), month(a)?, num(b)?),
        [y, m, d] if y.len() == 4 => (Some(num(y)), num(m)?, num(d)?),
        [d, m, r @ ..] if s.contains('.') => (r.first().map(|y| num(y)), num(m)?, num(d)?),
        _ => return None,
    };
    // `date` counts years one by one
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y.flatten().is_some_and(|y| !(1..=9999).contains(&y)) { return None; }
    let now = days(today.0, today.1, today.2);
    let n = match y { Some(y) => days(y?, m, d), None => { let n = days(today.0, m, d); if n < now { days(today.0 + 1, m, d) } else { n } } };
    (date(n) == (y.flatten().unwrap_or(date(n).0), m, d)).then_some(n)
}
/// "Holiday, 21 jun" -> name and days left, negative if it is over
pub fn until(s: &str, today: (i64, i64, i64)) -> Option<(String, i64)> { let (name, day) = s.rsplit_once(',')?; Some((name.trim().to_string(), day_of(&day.trim().to_lowercase(), today)? - days(today.0, today.1, today.2))) }
/// "14:30 + 95 min", "days until 24 dec"
fn time(s: &str, today: (i64, i64, i64)) -> Option<(String, String)> {
    if let Some(r) = ["days until ", "days to ", "until "].iter().find_map(|w| s.strip_prefix(w)) {
        let n = day_of(r, today)? - days(today.0, today.1, today.2);
        return Some((match n { 0 => "Today".into(), 1 => "1 day".into(), n => format!("{n} days") }, n.to_string()));
    }
    if let Some(r) = ["days since ", "since "].iter().find_map(|w| s.strip_prefix(w)) {
        let mut n = days(today.0, today.1, today.2) - day_of(r, today)?;
        if n < 0 { let (y, m, d) = date(day_of(r, today)?); n = days(today.0, today.1, today.2) - days(y - 1, m, d); }
        return (n >= 0).then(|| (if n == 1 { "1 day".into() } else { format!("{n} days") }, n.to_string()));
    }
    let clock = |s: &str| -> Option<i64> { let (h, m) = s.trim().split_once(':')?; let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?); ((0..24).contains(&h) && (0..60).contains(&m) && s.trim().len() >= 4).then_some(h * 60 + m) };
    let i = s.char_indices().skip(1).find(|c| matches!(c.1, '+' | '-'))?.0;
    let (a, b, minus) = (clock(&s[..i])?, s[i + 1..].trim(), s.as_bytes()[i] == b'-');
    if let (Some(b), true) = (clock(b), minus) { let d = (a - b).rem_euclid(1440); return Some((format!("{} h {} min", d / 60, d % 60), format!("{}:{:02}", d / 60, d % 60))); }
    let cut = b.find(|c: char| c.is_alphabetic())?;
    let (kind, size, _) = unit(b[cut..].trim())?;
    let n = (b[..cut].trim().replace(',', ".").parse::<f64>().ok()? * size / 60.0).round() as i64;
    if kind != 2 || n > 10_000_000 { return None; }
    let r = (a + if minus { -n } else { n }).rem_euclid(1440);
    let t = format!("{:02}:{:02}", r / 60, r % 60);
    Some((t.clone(), t))
}
/// Display text and copy text. `today`: year, month, day.
pub fn answer(s: &str, today: (i64, i64, i64)) -> Option<(String, String)> {
    if s.len() > MOST { return None; }
    let s = s.trim().trim_end_matches('=').trim().to_lowercase();
    if !s.chars().any(|c| c.is_ascii_digit()) && !s.contains(" in ") && !s.contains("pi") { return None; }
    time(&s, today).or_else(|| convert(&s)).or_else(|| sum(&s).map(|v| { let t = show(v); (t.clone(), t) }))
}
/// "10 min", "1h 30m", "7:30", "pizza 12 min" -> seconds and label
pub fn timer(s: &str) -> Option<(u64, String)> {
    if s.len() > MOST { return None; }
    let s = s.trim();
    let s = s.strip_prefix("timer ").or(s.strip_suffix(" timer")).unwrap_or(s).trim();
    let i = s.find(|c: char| c.is_ascii_digit())?;
    let (name, rest) = (s[..i].trim(), s[i..].trim());
    if !name.is_empty() && !s[..i].ends_with(' ') || name.contains(|c: char| !c.is_alphanumeric() && c != ' ') { return None; }
    if let Some((m, sec)) = rest.split_once(':') { let (m, sec) = (m.parse::<u64>().ok()?, sec.parse::<u64>().ok().filter(|v| *v < 60 && sec.len() == 2)?); return (m < 600 && !name.is_empty() || s.len() < rest.len() + 1 && m < 600).then(|| (m * 60 + sec, name.to_string())).filter(|t| t.0 > 0); }
    let (mut all, mut r) = (0.0, rest);
    while !r.is_empty() {
        let n = r.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')?;
        let v: f64 = r[..n].replace(',', ".").parse().ok()?;
        let w = r[n..].trim_start();
        let e = w.find(|c: char| !c.is_alphabetic()).unwrap_or(w.len());
        all += v * match w[..e].to_lowercase().as_str() { "s" | "sec" | "second" | "seconds" => 1.0, "m" | "min" | "mins" | "minute" | "minutes" => 60.0, "h" | "hr" | "hour" | "hours" => 3600.0, _ => return None };
        r = w[e..].trim_start();
    }
    (1.0..=86_400.0).contains(&all).then_some((all as u64, name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: (i64, i64, i64) = (2026, 12, 27);
    fn a(s: &str) -> String { answer(s, TODAY).map_or("-".into(), |r| r.0) }
    #[test]
    fn sums() {
        for (s, r) in [("15% of 80", "12"), ("(3+4)*2^8", "1792"), ("1920/16*9", "1080"), ("0xff", "255"), ("0b1010 + 1", "11"), ("2+2=", "4"), ("200 + 10%", "220"), ("200 - 10%", "180"), ("-3^2", "-9"), ("2^3^2", "512"), ("1,5 * 2", "3"), ("1,234.5 + 1", "1235.5"), ("1.234,5 + 1", "1235.5"), ("0.1+0.2", "0.3"), ("sqrt(2)", "1.41421356237"), ("5!", "120"), ("sin(30)", "0.5"), ("10 mod 3", "1"), ("7 x 6", "42"), ("2 \u{D7} 3", "6"), ("1/3", "0.333333333333"), ("2^100", "1.26765060e30"), ("pi*2", "6.28318530718"),
            ("5 ft in cm", "152.4 cm"), ("72 f in c", "22.2222 \u{B0}C"), ("100 c to f", "212 \u{B0}F"), ("3 days in hours", "72 h"), ("2,5 h in min", "150 min"), ("1 gib in mb", "1073.741824 mb"), ("100 km/h in mph", "62.1371192237 mph"), ("180 lb in kg", "81.6466266 kg"),
            ("14:30 + 95 min", "16:05"), ("23:50 + 20 min", "00:10"), ("8:00 - 30 min", "07:30"), ("17:15 - 9:00", "8 h 15 min"), ("days until 24 dec", "362 days"), ("days until 28.12.", "1 day"), ("days until 27 dec", "Today"), ("days until 1 january 2027", "5 days"), ("days since 2026-01-01", "360 days")] { assert_eq!(a(s), r, "{s}"); }
        for s in ["", "5", "chrome", "7-zip", "c++", "2+", "(2", "1/0", "5 ft in kg", "in", "a in b", "32 bit", "hello 5", "days until 31 feb", "days until x", "10:99 + 5 min", "sqrt(-1)", "171!", "x", "of", "%", "--", "1 2", "3d viewer", "vs code 2022", "24 dec", "0x", "1e999*1e999"] { assert_eq!(a(s), "-", "{s}"); }
        for n in days(2000, 1, 1)..days(2040, 1, 1) { let (y, m, d) = date(n); assert_eq!(days(y, m, d), n); }
        assert_eq!(days(2027, 1, 1) - days(2026, 12, 27), 5);
    }
    #[test]
    fn numbers_as_each_country_writes_them() {
        for (s, english, v) in [("1,234", true, 1234.0), ("1,234", false, 1.234), ("0,125", true, 0.125), ("1,5", true, 1.5), ("12,50", true, 12.5), ("1234,567", true, 1234.567), ("1.234", true, 1.234), ("1.234", false, 1.234), ("1,234,567.8", false, 1_234_567.8), ("1.234.567,8", true, 1_234_567.8)] { assert_eq!(written(s, english), Some(v), "{s}"); }
        assert_eq!(written("", true), None);
    }
    #[test]
    fn timers() {
        for (s, r) in [("10 min", (600, "")), ("7:30", (450, "")), ("pizza 12 min", (720, "pizza")), ("1h 30m", (5400, "")), ("timer 5 minutes", (300, "")), ("tea timer 3 min", (180, "tea timer")), ("90 s", (90, "")), ("1.5 h", (5400, "")), ("tea 4:00", (240, "tea"))] { assert_eq!(timer(s).map(|t| (t.0, t.1)), Some((r.0, r.1.to_string())), "{s}"); }
        for s in ["10", "min", "10 km", "windows 11", "0 min", "7:77", "99999 h", "a:b", "7-zip", ""] { assert_eq!(timer(s), None, "{s}"); }
    }
    /// Years far away once counted one by one and never ended, and the desktop stood still with them
    #[test]
    fn nothing_takes_long() {
        let nine = "9".repeat(180);
        let l = ["days until 24 dec 99999999999999".to_string(), "days since 24 dec 99999999999999".into(), "days until 24 dec 99999999999".into(), "days until 9999-12-31".into(), "days until 0-1-1".into(), "days until 1.1.10000".into(), format!("days until {nine}-1-1"), format!("days until 24 dec {nine}"), format!("14:30 + {nine} years"), format!("{nine} years in ms"), format!("{nine}!"), format!("170!^{nine}"), format!("{nine} h"), format!("tea {nine}:59"), "-".repeat(199), "(".repeat(199), "2^".repeat(99) + "2", "sqrt ".repeat(39) + "2", "1s".repeat(400_000), "5 ft in ".repeat(100_000), format!("x{}", ", 24 dec 99999999999999".repeat(3))];
        let (done, from) = std::sync::mpsc::channel();
        std::thread::spawn(move || for s in l { let t = std::time::Instant::now(); let _ = (answer(&s, TODAY), timer(&s), until(&s, TODAY)); let _ = done.send((s.chars().take(40).collect::<String>(), t.elapsed())); });
        let mut n = 0;
        while let Ok((s, took)) = from.recv_timeout(std::time::Duration::from_secs(20)) { n += 1; assert!(took.as_millis() < 500, "{s}: {took:?}"); }
        assert_eq!(n, 21, "one of them never ends");
        assert_eq!((a("days until 9999-12-31"), a("days until 24 dec 10000")), ("2912082 days".into(), "-".into()));
    }
    #[test]
    fn any_line() {
        let mut d = crate::monkey::Dice(7);
        let bits = ["(", ")", "+", "-", "*", "/", "^", "%", "!", " ", "1", "23", "0x", "0b1", ",", ".", "sqrt", "sin", "pi", "of", "mod", " in ", " to ", "ft", "cm", "min", "h", "days until ", "dec", "31", "2027", ":", "14:30", "\u{E4}", "\u{1F600}", "e", "99999999999999999999", "x", "="];
        for _ in 0..60_000 { let s: String = (0..1 + d.roll(9)).map(|_| d.one(&bits)).collect(); let _ = (answer(&s, TODAY), timer(&s)); }
        let _ = answer(&"(".repeat(199), TODAY);
        let _ = answer(&"-".repeat(199), TODAY);
        let _ = answer(&format!("1{}", "^9".repeat(90)), TODAY);
    }
}
