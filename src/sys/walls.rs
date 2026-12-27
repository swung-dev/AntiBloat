//! Wallpaper picker: dark pictures for the dark theme, white ones for the light theme, from wallhaven.cc or generated.
use super::{media::Pixels, net, web};
use crate::{config::{self, cfg}, ui::{wall, win}, viewer::picture};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::PathBuf, sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows::Win32::{Foundation::HWND, System::Com::*};

const HOSTS: [&str; 3] = ["wallhaven.cc", "th.wallhaven.cc", "w.wallhaven.cc"];
/// File name prefix
pub const PICKED: &str = "picked-";
/// Above this, screens share pictures
const SCREENS: usize = 4;
/// File size limit
const MOST: usize = 14 << 20;

/// Option key, name, queries per theme, wallhaven category (100 general, 010 anime)
pub struct Kind { pub key: &'static str, pub name: &'static str, dark: &'static [&'static str], light: &'static [&'static str], group: &'static str }
pub const KINDS: &[Kind] = &[
    Kind { key: "wall_k_anime", name: "Anime", group: "010", dark: &["+\"anime girls\" +\"simple background\"", "+\"anime girls\" +\"black background\"", "+\"anime girls\" +monochrome", "anime +minimalism"], light: &["+\"anime girls\" +\"white background\"", "+\"anime girls\" +\"simple background\"", "anime +minimalism"] },
    Kind { key: "wall_k_nature", name: "Nature", group: "100", dark: &["+landscape +night", "+mountains +dark", "+forest +dark", "+flowers +\"black background\""], light: &["+snow +landscape", "+mist", "+mountains +snow", "+flowers +\"white background\""] },
    Kind { key: "wall_k_space", name: "Space", group: "100", dark: &["+space", "+Moon", "+planet", "+astronaut"], light: &["+astronaut", "+planet +minimalism", "+space +\"white background\""] },
    Kind { key: "wall_k_city", name: "Cities", group: "100", dark: &["+cityscape +night", "+skyscraper +night", "+street +night"], light: &["+architecture +minimalism", "+building +mist", "+architecture +\"white background\""] },
    Kind { key: "wall_k_minimal", name: "Minimal", group: "110", dark: &["+minimalism", "+\"simple background\" +abstract", "+geometry"], light: &["+minimalism", "+\"white background\" +minimalism", "+geometry"] },
    Kind { key: "wall_k_art", name: "Art", group: "110", dark: &["+\"digital art\" +minimalism", "+\"digital art\" +\"black background\"", "+artwork +\"simple background\""], light: &["+\"digital art\" +\"white background\"", "+artwork +\"white background\"", "+drawing +\"white background\""] },
    Kind { key: "wall_k_animals", name: "Animals", group: "100", dark: &["+animals +\"black background\"", "+cats +\"simple background\"", "+wolf", "+birds +minimalism"], light: &["+animals +\"white background\"", "+cats +\"simple background\"", "+birds +minimalism"] },
    Kind { key: "wall_k_places", name: "Anime places", group: "010", dark: &["anime +landscape +night", "anime +cityscape +night", "anime +stars", "anime +clouds +night"], light: &["anime +landscape +clouds", "anime +sky", "anime +snow"] },
    Kind { key: "wall_k_cyber", name: "Cyberpunk", group: "110", dark: &["+cyberpunk", "+cyberpunk +night", "+neon +city", "+futuristic +city"], light: &["+cyberpunk +\"white background\"", "+futuristic +minimalism", "+cyborg +\"simple background\""] },
    Kind { key: "wall_k_scifi", name: "Science fiction", group: "100", dark: &["+\"science fiction\"", "+spaceship", "+robot +\"dark background\"", "+mech"], light: &["+\"science fiction\" +minimalism", "+robot +\"white background\"", "+mech +\"white background\""] },
    Kind { key: "wall_k_fantasy", name: "Fantasy", group: "100", dark: &["+\"fantasy art\" +dark", "+dragon", "+knight +dark", "+castle +night"], light: &["+\"fantasy art\" +snow", "+dragon +\"white background\"", "+castle +mist"] },
    Kind { key: "wall_k_japan", name: "Japan", group: "110", dark: &["+samurai", "+Japan +night", "+torii", "+katana"], light: &["+samurai +\"white background\"", "+Japan +snow", "+torii +mist"] },
    Kind { key: "wall_k_sea", name: "Sea", group: "100", dark: &["+sea +dark", "+waves +dark", "+underwater", "+jellyfish"], light: &["+sea +mist", "+sea +minimalism", "+beach +minimalism"] },
    Kind { key: "wall_k_flowers", name: "Flowers", group: "110", dark: &["+flowers +\"black background\"", "+rose +\"black background\"", "+\"cherry blossom\" +night", "+plants +\"dark background\""], light: &["+flowers +\"white background\"", "+\"cherry blossom\"", "+leaves +\"white background\""] },
    Kind { key: "wall_k_abstract", name: "Abstract", group: "100", dark: &["+abstract +\"black background\"", "+\"3D Abstract\"", "+abstract +dark", "+lines +\"black background\""], light: &["+abstract +\"white background\"", "+\"3D Abstract\"", "+lines +\"white background\""] },
    Kind { key: "wall_k_mono", name: "Black and white", group: "110", dark: &["+monochrome +dark", "+monochrome +minimalism", "+monochrome +\"black background\""], light: &["+monochrome +\"white background\"", "+monochrome +minimalism", "+monochrome +mist"] },
    Kind { key: "wall_k_cars", name: "Cars and bikes", group: "100", dark: &["+car +\"black background\"", "+car +\"dark background\"", "+car +minimalism", "+motorcycle +dark"], light: &["+car +\"white background\"", "+car +minimalism", "+motorcycle +\"white background\""] },
    Kind { key: "wall_k_games", name: "Games", group: "110", dark: &["+\"video games\" +minimalism", "+\"video games\" +\"black background\"", "+\"video games\" +\"simple background\""], light: &["+\"video games\" +minimalism", "+\"video games\" +\"white background\""] },
];
/// Generated ones
pub const PAINTED: &str = "wall_k_drawn";
/// Tags that are refused even though the picture is marked SFW
const NOT: &[&str] = &["ecchi", "lingerie", "bikini", "underwear", "cleavage", "swimwear", "nude", "nudity", "ass", "boobs", "big boobs", "huge breasts", "thighs", "thigh-highs", "panties", "bra", "stockings", "garter belt", "loli", "lolicon", "shota", "sideboob", "underboob", "bare midriff", "see-through clothing", "wet clothing", "legs", "armpits", "bondage", "tentacles", "blood", "gore", "gun to head"];
/// No text or memes
const BUSY_ONES: &[&str] = &["brand", "supreme", "crossover", "parody", "advertisements", "band logo", "company", "flag", "collage", "comic books", "comics", "quote", "text", "typography", "inspirational", "motivational", "meme", "humor", "diagram", "infographic", "chart", "logo", "watermarked", "writing", "calendar", "periodic table", "map", "news", "politics"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Pick { pub id: String, /** Key of its `Kind` */ pub kind: String, /** Empty for generated ones */ pub page: String, pub file: String, /** Unix time */ pub at: u64 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct State { pub dark: Vec<Pick>, pub light: Vec<Pick>, /** Recently shown, newest last */ seen: Vec<String>, /** Blocked */ never: Vec<String> }
impl State { pub fn of(&self, dark: bool) -> &Vec<Pick> { if dark { &self.dark } else { &self.light } } fn of_mut(&mut self, dark: bool) -> &mut Vec<Pick> { if dark { &mut self.dark } else { &mut self.light } } }

fn note() -> PathBuf { config::home().join("walls.json") }
static STATE: Mutex<Option<State>> = Mutex::new(None);
pub fn state() -> State { STATE.lock().ok().and_then(|mut s| s.get_or_insert_with(read_state).clone().into()).unwrap_or_default() }
fn read_state() -> State { std::fs::read_to_string(note()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
/// For the settings process
pub fn again() { if let Ok(mut s) = STATE.lock() { *s = None; } }
fn change(f: impl FnOnce(&mut State)) {
    let Ok(mut s) = STATE.lock() else { return };
    let s = s.get_or_insert_with(read_state);
    f(s);
    let _ = std::fs::create_dir_all(config::home());
    if let Err(e) = std::fs::write(note(), serde_json::to_string(s).unwrap_or_default()) { crate::log(&format!("walls: {e}")); }
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub fn on() -> bool { cfg().on("wall_auto") }
/// One per screen. Empty until something was picked for this theme.
pub fn files(dark: bool) -> Vec<PathBuf> { state().of(dark).iter().map(|p| config::home().join(&p.file)).filter(|p| p.is_file()).collect() }
/// In seconds. `None`: only on request.
fn long() -> Option<u64> { match cfg().get("wall_every") { "15" => Some(900), "60" => Some(3600), "180" => Some(3 * 3600), "day" => Some(86_400), _ => None } }
/// Came with 1.15. Whoever had already left some kinds out doesn't get these on top.
const LATER: [&str; 9] = ["wall_k_places", "wall_k_cyber", "wall_k_scifi", "wall_k_fantasy", "wall_k_japan", "wall_k_sea", "wall_k_flowers", "wall_k_abstract", "wall_k_mono"];
pub fn may(key: &str) -> bool { let c = cfg(); c.on(key) && (c.chosen(key) || !LATER.contains(&key) || !KINDS.iter().any(|k| !LATER.contains(&k.key) && c.chosen(k.key) && !c.on(k.key))) }
fn wanted() -> Vec<&'static str> { let c = cfg(); KINDS.iter().map(|k| k.key).filter(|k| c.on("wall_web") && may(k)).chain((c.on(PAINTED) || !c.on("wall_web")).then_some(PAINTED)).collect() }

static BUSY: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<Option<Instant>> = Mutex::new(None);
pub fn busy() -> bool { BUSY.load(SeqCst) }
pub fn due(dark: bool, screens: usize) -> bool {
    if !on() || busy() { return false; }
    let s = state();
    let l = s.of(dark);
    let few = l.is_empty() || files(dark).len() < l.len() || cfg().on("wall_each") && l.len() < screens.min(SCREENS);
    if !(few || long().is_some_and(|n| l.iter().map(|p| p.at).max().is_none_or(|at| now().saturating_sub(at) >= n))) { return false; }
    // Retry after ten minutes
    FAILED.lock().is_ok_and(|f| f.is_none_or(|t| t.elapsed() > Duration::from_secs(600)))
}
/// On a thread, posts `message` when done. `never`: block the current ones.
pub fn choose(dark: bool, sizes: Vec<(u32, u32)>, never: bool, to: HWND, message: u32) {
    if crate::DRY || BUSY.swap(true, SeqCst) { return; }
    let to = to.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        if never { change(|s| { let l: Vec<String> = s.of(dark).iter().map(|p| p.id.clone()).collect(); s.never.extend(l); }); }
        let new: Vec<Pick> = sizes.iter().take(if cfg().on("wall_each") { SCREENS } else { 1 }).filter_map(|s| one(dark, *s)).collect();
        if !new.is_empty() {
            change(|s| {
                for p in &new { s.seen.push(p.id.clone()); }
                let n = s.seen.len().saturating_sub(600);
                s.seen.drain(..n);
                *s.of_mut(dark) = new;
            });
        }
        BUSY.store(false, SeqCst);
        unsafe { CoUninitialize(); }
        win::post(HWND(to as _), message, 100, 0);
    });
}
/// Deletes files that aren't referenced any more
pub fn tidy() {
    let s = state();
    for f in std::fs::read_dir(config::home()).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); if n.starts_with(PICKED) && !s.dark.iter().chain(&s.light).any(|p| p.file == n) { let _ = std::fs::remove_file(f.path()); } }
}

fn lot(n: usize) -> usize { let r = web::chance::<8>(); (u64::from_le_bytes(r) % n.max(1) as u64) as usize }
/// From the web if enabled and reachable, otherwise generated
fn one(dark: bool, size: (u32, u32)) -> Option<Pick> {
    let mut l = wanted();
    let last = state().of(dark).first().map(|p| p.kind.clone()).unwrap_or_default();
    if l.len() > 1 { l.retain(|k| *k != last); }
    let kind = l.get(lot(l.len())).copied().unwrap_or(PAINTED);
    if let Some(k) = KINDS.iter().find(|k| k.key == kind) && !metered() {
        match fetch(k, dark, size) { Ok(p) => { if let Ok(mut f) = FAILED.lock() { *f = None; } return Some(p); } Err(e) => { crate::log(&format!("wallpaper from the internet: {e}")); if let Ok(mut f) = FAILED.lock() { *f = Some(Instant::now()); } } }
        // Keep the current one if generated pictures are off
        if !files(dark).is_empty() && !cfg().on(PAINTED) { return None; }
    }
    painted(dark, size).inspect_err(|e| crate::log(&format!("painting a wallpaper: {e}"))).ok()
}
fn painted(dark: bool, (w, h): (u32, u32)) -> Result<Pick, String> {
    let (name, seed) = (wall::KINDS[lot(wall::KINDS.len())].id, lot(9999) as u32 + 1);
    let p = wall::paint(name, w, h, seed, crate::ui::wall::inks(dark));
    keep(&p, dark, &format!("{name}-{seed}"), PAINTED, String::new())
}
fn keep(p: &Pixels, dark: bool, id: &str, kind: &str, page: String) -> Result<Pick, String> {
    let file = format!("{PICKED}{}-{id}-{}x{}.jpg", if dark { "dark" } else { "light" }, p.w, p.h);
    std::fs::create_dir_all(config::home()).map_err(|e| e.to_string())?;
    picture::save((p.w, p.h, &p.data), &config::home().join(&file)).map_err(|e| e.message())?;
    Ok(Pick { id: id.into(), kind: kind.into(), page, file, at: now() })
}
/// Metered connection
fn metered() -> bool {
    use windows::{Win32::Networking::NetworkListManager::*, core::Interface};
    let mut cost = 0u32;
    unsafe { CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).and_then(|m| m.cast::<INetworkCostManager>()).and_then(|m| m.GetCost(&mut cost, std::ptr::null())) }.is_ok_and(|_| cost & (NLM_CONNECTION_COST_FIXED.0 | NLM_CONNECTION_COST_VARIABLE.0) as u32 != 0)
}

/// Closest ratio that wallhaven knows
fn shape(w: u32, h: u32) -> &'static str {
    const ALL: &[(&str, f32)] = &[("16x9", 1.778), ("16x10", 1.6), ("21x9", 2.37), ("32x9", 3.556), ("4x3", 1.333), ("5x4", 1.25), ("3x2", 1.5), ("1x1", 1.0), ("9x16", 0.5625), ("10x16", 0.625)];
    let r = w as f32 / h.max(1) as f32;
    ALL.iter().min_by(|a, b| (a.1 - r).abs().total_cmp(&(b.1 - r).abs())).map_or("16x9", |a| a.0)
}
fn escaped(q: &str) -> String { q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn question(ask: &str, group: &str, dark: bool, (w, h): (u32, u32), tone: &str, page: usize) -> String {
    // Only the most important ones, the query length is limited
    let q = format!("{ask} {}", NOT[..14].iter().map(|n| if n.contains(' ') { format!("-\"{n}\"") } else { format!("-{n}") }).collect::<Vec<_>>().join(" "));
    let colour = if tone == "any" { "" } else if dark { "&colors=000000" } else { "&colors=ffffff" };
    format!("https://{}/api/v1/search?q={}&categories={group}&purity=100&atleast={}x{}&ratios={}{colour}&{}", HOSTS[0], escaped(&q), w.min(3840), h.min(2160), shape(w, h), if page == 0 { "sorting=random".to_string() } else { format!("sorting=favorites&page={page}") })
}
#[derive(Debug, PartialEq, Clone)]
struct Found { id: String, small: String, full: String, page: String }
fn found(v: &Value, taken: &[String]) -> Vec<Found> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    v["data"].as_array().into_iter().flatten().filter(|d| d["purity"] == "sfw" && d["favorites"].as_u64().unwrap_or(0) >= 3 && d["file_size"].as_u64().is_some_and(|n| n > 0 && n <= MOST as u64))
        .map(|d| Found { id: s(&d["id"]), small: s(&d["thumbs"]["original"]), full: s(&d["path"]), page: s(&d["url"]) })
        .filter(|f| !f.id.is_empty() && f.id.len() < 12 && f.id.bytes().all(|b| b.is_ascii_alphanumeric()) && !taken.contains(&f.id)).collect()
}
/// Checks the tags of the chosen picture
fn decent(v: &Value) -> bool { v["data"]["purity"] == "sfw" && v["data"]["tags"].as_array().is_some_and(|l| l.iter().all(|t| t["purity"] == "sfw" && t["name"].as_str().is_some_and(|n| { let n = n.to_lowercase(); !NOT.contains(&n.as_str()) && !BUSY_ONES.contains(&n.as_str()) }))) }

/// Checks a thumbnail: background black or white with something on it, or just dark or bright
fn fits(p: &Pixels, dark: bool, tone: &str) -> bool {
    let n = (p.w * p.h).max(1) as f32;
    let px = || p.data.chunks_exact(4);
    let (hi, lo) = (|c: &[u8]| c[0].max(c[1]).max(c[2]), |c: &[u8]| c[0].min(c[1]).min(c[2]));
    match tone {
        "any" => true,
        "dark" => { let m = px().map(|c| (c[0] as u32 + c[1] as u32 + c[2] as u32) as f32 / 765.0).sum::<f32>() / n; if dark { m < 0.30 } else { m > 0.66 } }
        _ => {
            let flat = |c: &[u8]| if dark { hi(c) <= 30 } else { lo(c) >= 228 };
            // Not blank
            let other = px().filter(|c| if dark { hi(c) > 90 } else { lo(c) < 160 }).count() as f32 / n;
            let (w, h) = (p.w as usize, p.h as usize);
            let (mut edge, mut all) = (0, 0);
            for (i, c) in px().enumerate() { let (x, y) = (i % w, i / w); if x < w / 40 + 1 || x + w / 40 + 1 >= w || y < h / 18 + 1 || y + h / 18 + 1 >= h { all += 1; edge += flat(c) as u32; } }
            px().filter(|c| flat(c)).count() as f32 / n >= 0.55 && edge as f32 / all.max(1) as f32 >= 0.6 && other >= 0.015
        }
    }
}
/// Levels: maps the background to pure black or white
fn settle(p: &mut Pixels, dark: bool) {
    // Distance from black or white
    let far = |c: &[u8]| if dark { c[0].max(c[1]).max(c[2]) } else { 255 - c[0].min(c[1]).min(c[2]) };
    let (w, h) = (p.w as usize, p.h as usize);
    let mut l: Vec<u8> = (0..w).step_by(3).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).step_by(3).flat_map(|y| [y * w, y * w + w - 1])).map(|i| far(&p.data[i * 4..i * 4 + 4])).filter(|v| *v <= 30).collect();
    l.sort_unstable();
    let ground = l.get(l.len() * 3 / 4).copied().unwrap_or(0) as f32;
    let part = |v: f32| { let t = (v / 16.0).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let k = 255.0 / (255.0 - ground);
    // Lookup table
    let level: Vec<f32> = (0..256).map(|v| ((v as f32 - ground) * k).max(0.0)).collect();
    for c in p.data.chunks_exact_mut(4) {
        let soft = part(level[far(c) as usize]);
        for v in &mut c[..3] { let n = level[if dark { *v } else { 255 - *v } as usize] * soft; *v = if dark { n + 0.5 } else { 255.5 - n } as u8; }
    }
}
/// Scales and crops to the screen
pub fn filled(p: Pixels, w: u32, h: u32) -> Option<Pixels> {
    if (p.w, p.h) == (w, h) { return Some(p); }
    let k = (w as f32 / p.w as f32).max(h as f32 / p.h as f32);
    let (zw, zh) = (((p.w as f32 * k).round() as u32).max(w), ((p.h as f32 * k).round() as u32).max(h));
    let z = picture::smaller((p.w, p.h, &p.data), zw, zh)?;
    let (x, y) = ((zw - w) / 2, (zh - h) / 2);
    Some(Pixels { w, h, data: (0..h).flat_map(|n| { let a = (((n + y) * zw + x) * 4) as usize; z.data[a..a + w as usize * 4].iter().copied() }).collect() })
}
fn load(url: &str, most: usize) -> Result<Pixels, String> {
    let b = net::get(url, &HOSTS, most)?;
    let f = config::home().join(format!("load-{:016x}.tmp", u64::from_le_bytes(web::chance::<8>())));
    std::fs::create_dir_all(config::home()).map_err(|e| e.to_string())?;
    std::fs::write(&f, b).map_err(|e| e.to_string())?;
    let r = picture::read(&f).map(|r| r.film.into_iter().next());
    let _ = std::fs::remove_file(&f);
    r?.map(|p| p.0).ok_or("empty".into())
}
fn fetch(k: &Kind, dark: bool, size: (u32, u32)) -> Result<Pick, String> {
    let tone = cfg().get("wall_tone").to_string();
    let taken = { let s = state(); [s.seen, s.never].concat() };
    let mut asks: Vec<&str> = if dark { k.dark } else { k.light }.to_vec();
    let json = |url: &str| net::get(url, &HOSTS, 1 << 20).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()));
    while !asks.is_empty() {
        let ask = asks.remove(lot(asks.len()));
        // The most liked ones first, any others when those have been shown
        let mut l = vec![];
        for page in [lot(4) + 1, 1, 0] { l = found(&json(&question(ask, k.group, dark, size, &tone, page))?, &taken); if l.len() > 5 { break; } }
        while l.len() > 14 { l.remove(lot(l.len())); }
        while !l.is_empty() {
            let f = l.remove(lot(l.len()));
            let Ok(small) = load(&f.small, 1 << 20) else { continue };
            if !fits(&small, dark, &tone) || !decent(&json(&format!("https://{}/api/v1/w/{}", HOSTS[0], f.id))?) { continue; }
            let Some(mut p) = load(&f.full, MOST).ok().and_then(|p| filled(p, size.0, size.1)) else { continue };
            if tone == "all" { settle(&mut p, dark); }
            let r = keep(&p, dark, &f.id, k.key, f.page);
            crate::trim();
            return r;
        }
    }
    Err(format!("nothing new for {}", k.name))
}

/// For tests that share walls.json
#[cfg(test)]
pub static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(test)]
pub fn put_for_test(p: &Pixels, dark: bool, kind: &str, page: &str) { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let p = keep(p, dark, "test", kind, page.into()).unwrap(); change(|s| *s.of_mut(dark) = vec![p]); }
#[cfg(test)]
mod tests {
    use super::*;
    fn flat(v: u8, spot: u8) -> Pixels { let (w, h) = (96u32, 54u32); Pixels { w, h, data: (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); let c = if (40..60).contains(&x) && (20..40).contains(&y) { spot } else { v }; [c, c, c, 255] }).collect() } }
    #[test]
    fn black_for_the_dark_and_white_for_the_light() {
        assert!(fits(&flat(5, 200), true, "all") && !fits(&flat(5, 200), false, "all"));
        assert!(fits(&flat(250, 60), false, "all") && !fits(&flat(250, 60), true, "all"));
        assert!(!fits(&flat(5, 5), true, "all"), "nothing on it");
        assert!(!fits(&flat(60, 200), true, "all") && fits(&flat(60, 200), true, "dark") && fits(&flat(128, 0), true, "any"));
        let mut p = flat(9, 200);
        settle(&mut p, true);
        assert!(p.data[0] == 0 && p.data[(30 * 96 + 50) * 4] > 190);
        let mut p = flat(24, 200);
        settle(&mut p, true);
        assert_eq!(p.data[0], 0, "dark grey becomes black");
        let mut p = flat(247, 60);
        settle(&mut p, false);
        assert!(p.data[0] == 255 && p.data[(30 * 96 + 50) * 4] < 65);
    }
    #[test]
    fn asks_for_what_everybody_may_see() {
        for k in KINDS { assert!(!k.dark.is_empty() && !k.light.is_empty()); for a in k.dark.iter().chain(k.light) { for dark in [true, false] {
            let q = question(a, k.group, dark, (2560, 1440), "all", 0);
            assert!(q.contains("&purity=100&atleast=2560x1440&ratios=16x9&colors=") && q.ends_with("&sorting=random") && question(a, k.group, dark, (2560, 1440), "all", 2).ends_with("&sorting=favorites&page=2") && q.contains("%2Decchi") && q.len() < 600 && q.is_ascii() && !q.contains(' '), "{q}");
        } } }
        assert_eq!([shape(1920, 1080), shape(3440, 1440), shape(1920, 1200), shape(1080, 1920), shape(5120, 1440)], ["16x9", "21x9", "16x10", "9x16", "32x9"]);
        let v = |tags: &str, purity: &str| serde_json::from_str::<Value>(&format!("{{\"data\":{{\"purity\":\"{purity}\",\"tags\":[{tags}]}}}}")).unwrap();
        let tag = |n: &str| format!("{{\"name\":\"{n}\",\"purity\":\"sfw\"}}");
        assert!(decent(&v(&[tag("anime girls"), tag("moon")].join(","), "sfw")));
        assert!(!decent(&v(&tag("quote"), "sfw")) && !decent(&v(&[tag("anime girls"), tag("Cleavage")].join(","), "sfw")) && !decent(&v(&tag("moon"), "sketchy")) && !decent(&Value::Null));
    }
    #[test]
    fn takes_only_what_is_new_and_whole() {
        let one = |id: &str, purity: &str, likes: u32, size: u64| format!("{{\"id\":\"{id}\",\"purity\":\"{purity}\",\"favorites\":{likes},\"file_size\":{size},\"path\":\"https://w.wallhaven.cc/full/x\",\"url\":\"https://wallhaven.cc/w/{id}\",\"thumbs\":{{\"original\":\"https://th.wallhaven.cc/x\"}}}}");
        let t = format!("{{\"data\":[{}]}}", [one("good11", "sfw", 9, 100_000), one("seen22", "sfw", 9, 100), one("bad333", "nsfw", 9, 100), one("dull44", "sfw", 0, 100), one("huge55", "sfw", 9, 1 << 30), one("../x", "sfw", 9, 100)].join(","));
        let l = found(&serde_json::from_str(&t).unwrap(), &["seen22".into()]);
        assert_eq!(l.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["good11"]);
        assert!(found(&Value::Null, &[]).is_empty());
    }
    #[test]
    fn stays_or_changes_as_the_user_wants() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::monkey::apart("walls");
        config::set_for_test("wall_auto", "on");
        *STATE.lock().unwrap() = Some(State::default());
        assert!(due(true, 1), "there is none yet");
        std::fs::create_dir_all(config::home()).unwrap();
        std::fs::write(config::home().join("picked-dark-a.jpg"), "x").unwrap();
        std::fs::write(config::home().join("picked-old.jpg"), "x").unwrap();
        let p = Pick { id: "a".into(), file: "picked-dark-a.jpg".into(), at: now() - 7200, ..Default::default() };
        change(|s| s.dark = vec![p]);
        for (every, want) in [("stay", false), ("60", true), ("180", false), ("day", false)] { config::set_for_test("wall_every", every); assert_eq!(due(true, 1), want, "{every}"); }
        assert!(due(false, 1), "the light half has none");
        config::set_for_test("wall_each", "on");
        assert!(due(true, 2) && !due(true, 1));
        tidy();
        assert!(files(true).len() == 1 && !config::home().join("picked-old.jpg").exists());
        assert!(may("wall_k_anime") && may("wall_k_sea"), "a new user gets all of them");
        config::set_for_test("wall_k_nature", "off");
        assert!(may("wall_k_anime") && !may("wall_k_nature") && !may("wall_k_sea"), "the choice from before the update stays");
        config::set_for_test("wall_k_sea", "on");
        assert!(may("wall_k_sea") && !may("wall_k_japan"));
        config::set_for_test("wall_web", "off");
        assert_eq!(wanted(), [PAINTED], "without the internet it paints");
        *STATE.lock().unwrap() = None;
    }
    #[test]
    #[ignore = "asks wallhaven.cc"]
    fn really_fetches() {
        use crate::ui::draw::*;
        crate::monkey::apart("wallsreal");
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        net::REAL.store(true, SeqCst);
        *STATE.lock().unwrap() = Some(State::default());
        let (mut l, mut bad) = (vec![], 0);
        // AB_KIND: only some, by key
        let only = std::env::var("AB_KIND").unwrap_or_default();
        for k in KINDS.iter().filter(|k| only.is_empty() || only.split(',').any(|o| k.key.ends_with(o))) { for dark in [true, false] {
            let t = Instant::now();
            match fetch(k, dark, (1920, 1080)) {
                Ok(p) => { println!("{} {dark}: {} in {:.1} s", k.name, p.page, t.elapsed().as_secs_f32()); let r = picture::read(&config::home().join(&p.file)).unwrap().film.remove(0).0; assert_eq!((r.w, r.h), (1920, 1080)); let z = picture::smaller((r.w, r.h, &r.data), 480, 270).unwrap(); l.push(Image::new(z.w, z.h, z.data)); }
                Err(e) => { println!("{} {dark}: {e}", k.name); bad += 1; }
            }
            // Rate limit: 45 requests per minute
            std::thread::sleep(Duration::from_millis(2500));
        } }
        net::REAL.store(false, SeqCst);
        let mut s = Surface::default();
        s.size(480 * 4, 270 * l.len().div_ceil(4) as i32);
        s.draw(1.0, |c| for (n, i) in l.iter().enumerate() { c.image(i, rect((n % 4) as f32 * 480.0, (n / 4) as f32 * 270.0, 480.0, 270.0), 0.0, 1.0); });
        s.save("fetched.bmp");
        *STATE.lock().unwrap() = None;
        assert!(bad < 4, "{bad} kinds find nothing");
    }
}
