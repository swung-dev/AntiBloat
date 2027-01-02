//! Wallpaper picker: dark pictures for the dark theme, white ones for the light theme, from wallhaven.cc, from Wallpaper Engine, or generated.
use super::{engine, media::Pixels, net, web};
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

/// One category
pub struct Kind {
    pub key: &'static str, pub name: &'static str, /** On wallhaven: 100 general, 010 anime */ group: &'static str, /** Queries per theme */ dark: &'static [&'static str], light: &'static [&'static str],
    /** A picture needs one tag of each group */ must: &'static [&'static [&'static str]], /** and none of these */ not: &'static [&'static str], /** Effects that suit it */ fx: &'static [&'static str],
}
pub const KINDS: &[Kind] = &[
    Kind { key: "wall_k_anime", name: "Anime", group: "010", dark: &["+\"anime girls\" +\"black background\"", "+\"anime girls\" +\"dark background\"", "+\"anime girls\" +\"selective coloring\"", "+\"anime girls\" +minimalism", "+\"anime girls\" +dark", "+\"anime girls\" +katana", "+\"anime girls\" +night", "+\"anime girls\" +rain"], light: &["+\"anime girls\" +\"white background\"", "+\"anime girls\" +minimalism", "+\"anime girls\" +flowers", "+\"anime girls\" +bright"],
        must: &[&["anime girls"]], not: &["pixel art", "chibi", "pokémon", "collage"], fx: &["petals", "dust", "snow", "rain"] },
    Kind { key: "wall_k_nature", name: "Nature", group: "100", dark: &["+nature +night", "+landscape +dark", "+mountains +night", "+forest +dark", "+mountains +monochrome +dark", "+trees +monochrome +dark", "+waterfall +dark"], light: &["+nature +snow", "+mountains +mist", "+landscape +winter", "+trees +snow"],
        must: &[&["nature", "landscape", "mountains", "forest", "trees", "waterfall", "lake", "winter"]], not: &["anime", "anime girls", "anime boys", "women", "men", "car", "video games", "city", "cityscape", "spaceship", "flowers", "flower", "closeup", "fruit", "food"], fx: &["fog", "glow"] },
    Kind { key: "wall_k_space", name: "Space", group: "100", dark: &["+space +stars", "+galaxy", "+planet +space", "+nebula", "+\"black holes\"", "+Earth +space"], light: &["+astronaut", "+planet", "+rocket", "+space +minimalism"],
        must: &[&["space", "galaxy", "planet", "nebula", "black holes", "astronaut", "rocket", "universe", "moon", "solar system"]], not: &["anime", "anime girls", "anime boys", "women", "video games", "car", "animals"], fx: &["stars"] },
    Kind { key: "wall_k_city", name: "Cities", group: "100", dark: &["+architecture +\"black background\"", "+building +monochrome +dark", "+skyscraper +dark", "+city +night", "+cityscape +dark", "+\"city lights\"", "+skyline +night"], light: &["+architecture +monochrome", "+skyscraper", "+city +\"white background\"", "+architecture +white", "+building +mist", "+architecture +minimalism", "+cityscape +mist"],
        must: &[&["city", "cityscape", "city lights", "skyline", "skyscraper", "architecture", "building", "street"]], not: &["anime", "anime girls", "anime boys", "women", "video games", "spaceship", "floor plan", "blueprint", "blueprints", "interior", "interior design", "3d", "cgi"], fx: &["rain", "light"] },
    Kind { key: "wall_k_minimal", name: "Minimal", group: "110", dark: &["+minimalism", "+minimalism +\"black background\"", "+\"simple background\" +abstract", "+geometry +dark"], light: &["+minimalism", "+minimalism +\"white background\"", "+geometry"],
        must: &[&["minimalism", "geometry", "abstract"]], not: &["anime girls", "women", "video games"], fx: &["light", "dust"] },
    Kind { key: "wall_k_art", name: "Art", group: "110", dark: &["+\"digital art\" +minimalism", "+\"digital art\" +\"black background\"", "+artwork +dark", "+painting +dark"], light: &["+\"digital art\" +\"white background\"", "+artwork +\"white background\"", "+drawing +\"white background\""],
        must: &[&["digital art", "artwork", "painting", "drawing", "illustration", "concept art"]], not: &["anime girls", "video games", "women", "photography"], fx: &["dust", "flow"] },
    Kind { key: "wall_k_animals", name: "Animals", group: "100", dark: &["+animals +dark", "+cats +\"black background\"", "+owl", "+wolf +dark", "+animals +\"black background\"", "+birds +dark"], light: &["+animals +snow", "+cats +white", "+animals +\"white background\"", "+birds +minimalism"],
        must: &[&["animals", "wolf", "cats", "cat", "lion", "owl", "tiger", "birds", "bird", "dog", "dogs", "fox", "horse", "deer", "panther", "leopard"]], not: &["anime", "anime girls", "women", "video games", "car"], fx: &["dust", "snow", "fog"] },
    Kind { key: "wall_k_places", name: "Anime places", group: "010", dark: &["+anime +landscape", "+anime +cityscape", "+anime +\"night sky\"", "+anime +scenery", "+anime +city +night"], light: &["+anime +landscape", "+anime +sky +clouds", "+anime +scenery"],
        must: &[&["anime", "manga"], &["landscape", "cityscape", "scenery", "sky", "clouds", "night sky", "stars", "nature", "city", "sea", "trees", "street"]], not: &["anime girls", "anime boys", "simple background", "white background", "black background", "closeup", "looking at viewer", "face", "vaporwave", "school uniform"], fx: &["petals", "stars", "glow"] },
    Kind { key: "wall_k_cyber", name: "Cyberpunk", group: "110", dark: &["+cyberpunk +city", "+cyberpunk", "+\"neon lights\"", "+\"futuristic city\""], light: &["+cyberpunk", "+futuristic"],
        must: &[&["cyberpunk", "neon", "neon lights", "futuristic city", "futuristic"]], not: &["car wash"], fx: &["neon"] },
    Kind { key: "wall_k_scifi", name: "Science fiction", group: "110", dark: &["+spaceship", "+robot", "+mechs", "+\"science fiction\" +dark"], light: &["+robot", "+spaceship", "+mechs"],
        must: &[&["science fiction", "spaceship", "robot", "mechs", "mech", "cyborg", "futuristic"]], not: &["anime girls", "women", "cyberpunk"], fx: &["stars", "dust", "embers"] },
    Kind { key: "wall_k_fantasy", name: "Fantasy", group: "110", dark: &["+\"fantasy art\" +dark", "+\"dark fantasy\"", "+\"fantasy art\" +dragon", "+castle +dark", "+\"fantasy art\" +night"], light: &["+\"fantasy art\" +snow", "+\"fantasy art\" +dragon", "+\"fantasy art\" +\"white background\"", "+castle"],
        must: &[&["fantasy art", "castle", "dark fantasy", "knight", "wizard", "fantasy city", "fantasy landscape"]], not: &["photography", "car", "anime", "anime girls", "dragon ball", "dragon ball z", "dragon ball super", "manga"], fx: &["embers", "fog"] },
    Kind { key: "wall_k_japan", name: "Japan", group: "110", dark: &["+samurai", "+torii", "+Japan +night", "+samurai +dark"], light: &["+samurai", "+Japan", "+\"Mount Fuji\""],
        must: &[&["samurai", "japan", "torii", "katana", "japanese", "mount fuji", "japanese garden", "ninja", "pagoda", "tokyo", "kyoto"]], not: &["car", "cars", "anime girls", "jdm"], fx: &["petals", "rain", "fog"] },
    Kind { key: "wall_k_sea", name: "Sea", group: "100", dark: &["+sea +night", "+jellyfish", "+whale", "+underwater +dark", "+sea +dark"], light: &["+whale", "+sea +monochrome", "+boat +minimalism", "+fish +\"white background\"", "+sea +minimalism", "+sea +mist", "+beach", "+sea +white"],
        must: &[&["sea", "underwater", "jellyfish", "whale", "beach", "ocean", "waves", "fish", "coast", "boat"]], not: &["anime", "anime girls", "women", "car", "video games"], fx: &["water"] },
    Kind { key: "wall_k_flowers", name: "Flowers", group: "110", dark: &["+flowers +\"black background\"", "+flowers +dark", "+rose +dark", "+plants +dark"], light: &["+flowers +\"white background\"", "+flowers +white", "+\"cherry blossom\""],
        must: &[&["flowers", "flower", "rose", "cherry blossom", "leaves", "plants", "petals", "tulips", "lotus"]], not: &["anime girls", "women", "car", "video games"], fx: &["petals", "dust"] },
    Kind { key: "wall_k_abstract", name: "Abstract", group: "100", dark: &["+abstract +\"black background\"", "+\"3D Abstract\"", "+abstract +dark", "+lines +\"black background\""], light: &["+abstract +\"white background\"", "+\"3D Abstract\"", "+lines +\"white background\""],
        must: &[&["abstract", "3d abstract", "lines", "shapes", "geometry", "fractal", "pattern", "texture"]], not: &["anime girls", "women", "car", "video games"], fx: &["flow"] },
    Kind { key: "wall_k_mono", name: "Black and white", group: "110", dark: &["+monochrome +dark", "+monochrome +\"black background\"", "+monochrome +minimalism"], light: &["+monochrome +\"white background\"", "+monochrome +minimalism", "+monochrome +mist"],
        must: &[&["monochrome"]], not: &[], fx: &["dust", "fog", "rain"] },
    Kind { key: "wall_k_cars", name: "Cars and bikes", group: "100", dark: &["+car +dark", "+car +\"black background\"", "+car +\"black cars\"", "+motorcycle +dark"], light: &["+car +\"white background\"", "+\"white cars\"", "+car +snow"],
        must: &[&["car", "cars", "motorcycle", "black cars", "white cars", "sports car", "supercars"]], not: &["women", "anime girls", "video games"], fx: &["light", "fog"] },
    Kind { key: "wall_k_games", name: "Games", group: "110", dark: &["+\"video games\" +\"black background\"", "+\"video games\" +dark", "+\"video game art\" +dark", "+\"Elden Ring\""], light: &["+\"video games\" +\"white background\"", "+\"video game characters\" +\"white background\"", "+\"video games\" +minimalism"],
        must: &[&["video games", "video game art", "video game characters"]], not: &["cosplay", "women"], fx: &["embers", "dust"] },
];
/// Generated ones, favourites, what comes from Wallpaper Engine, and a search of the user
pub const PAINTED: &str = "wall_k_drawn";
pub const LIKED: &str = "wall_k_liked";
pub const ENGINE: &str = "wall_k_engine";
pub const WORDS: &str = "wall_k_words";
pub fn name_of(key: &str) -> &'static str { KINDS.iter().find(|k| k.key == key).map_or(match key { ENGINE => "Wallpaper Engine", WORDS => "Your search", LIKED => "Favourites", _ => "Painted by Hyper-Suite" }, |k| k.name) }
/// Effect for a picture: what its tags say, otherwise what suits the category
const SAYS: &[(&str, &[&str])] = &[
    ("rain", &["rain", "raining", "water drops", "storm", "umbrella"]), ("petals", &["cherry blossom", "petals", "sakura", "sakura (tree)"]), ("snow", &["snow", "winter", "snowing", "ice", "snowy peak"]), ("embers", &["fire", "flames", "lava", "embers", "burning", "explosion", "volcano", "dark souls", "elden ring"]),
    ("neon", &["neon", "neon lights", "cyberpunk"]), ("stars", &["stars", "night sky", "starry night", "galaxy", "nebula", "space", "shooting stars", "milky way", "spaceship"]), ("water", &["sea", "underwater", "lake", "river", "ocean", "waves", "waterfall", "jellyfish", "reflection"]),
    ("glow", &["fireflies", "forest", "lantern", "magic"]), ("fog", &["mist", "fog", "smoke", "clouds", "mountains"]), ("light", &["car", "motorcycle", "chrome", "metal"]),
];
/// Same picture, same effect
pub fn suits(tags: &[String], kind: &str, id: &str) -> &'static str {
    if let Some(f) = SAYS.iter().find(|s| tags.iter().any(|t| s.1.contains(&t.as_str()))) { return f.0; }
    let l = KINDS.iter().find(|k| k.key == kind).map_or(&["dust"][..], |k| k.fx);
    l[id.bytes().fold(7usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize)) % l.len()]
}
/// Tags that are refused even though the picture is marked SFW
const NOT: &[&str] = &["ecchi", "lingerie", "bikini", "underwear", "cleavage", "swimwear", "nude", "nudity", "ass", "boobs", "big boobs", "huge breasts", "thighs", "thigh-highs", "panties", "bra", "stockings", "garter belt", "loli", "lolicon", "shota", "sideboob", "underboob", "bare midriff", "see-through clothing", "wet clothing", "legs", "armpits", "bondage", "tentacles", "blood", "gore", "gun to head"];
/// No text or memes
const BUSY_ONES: &[&str] = &["brand", "supreme", "crossover", "parody", "advertisements", "band logo", "company", "flag", "collage", "comic books", "comics", "quote", "text", "typography", "inspirational", "motivational", "meme", "humor", "diagram", "infographic", "chart", "logo", "watermarked", "writing", "calendar", "periodic table", "map", "news", "politics", "linux", "kali linux", "ascii art", "hacking", "operating system", "software", "code", "programming", "computer"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Pick { pub id: String, /** Key of its `Kind` */ pub kind: String, /** Empty for generated ones */ pub page: String, pub file: String, /** Unix time */ pub at: u64, /** Effect while it is animated */ pub fx: String, /** Video that plays instead */ pub film: String, pub title: String }
impl Pick { pub fn path(&self) -> PathBuf { config::home().join(&self.file) } pub fn dark(&self) -> bool { self.file.starts_with("picked-dark") } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct State { pub dark: Vec<Pick>, pub light: Vec<Pick>, /** Recently shown, newest last */ seen: Vec<String>, /** Blocked */ never: Vec<String>, /** Favourites */ pub liked: Vec<Pick>, /** Shown before, newest last */ pub old: Vec<Pick> }
impl State { pub fn of(&self, dark: bool) -> &Vec<Pick> { if dark { &self.dark } else { &self.light } } fn of_mut(&mut self, dark: bool) -> &mut Vec<Pick> { if dark { &mut self.dark } else { &mut self.light } } }

fn note() -> PathBuf { config::home().join("walls.json") }
static STATE: Mutex<Option<State>> = Mutex::new(None);
pub fn state() -> State { STATE.lock().ok().and_then(|mut s| s.get_or_insert_with(read_state).clone().into()).unwrap_or_default() }
fn read_state() -> State { std::fs::read_to_string(note()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
/// For the settings process
pub fn again() { if let Ok(mut s) = STATE.lock() { *s = None; } }
fn change(f: impl FnOnce(&mut State)) {
    let Ok(mut s) = STATE.lock() else { return };
    // The settings write it too
    let s = s.insert(read_state());
    f(s);
    let _ = std::fs::create_dir_all(config::home());
    if let Err(e) = std::fs::write(note(), serde_json::to_string(s).unwrap_or_default()) { crate::log(&format!("walls: {e}")); }
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Whether a picture from here is the wallpaper: changed by itself, or chosen once in the settings
pub fn on() -> bool { let c = cfg(); c.on("wall_auto") || c.get("wall") == "picked" }
/// How many are kept to go back to
const OLD: usize = 12;
/// Makes them the wallpaper of this theme
pub fn show(new: Vec<Pick>, dark: bool) {
    change(|s| {
        for p in &new { s.seen.retain(|i| *i != p.id); s.seen.push(p.id.clone()); }
        let n = s.seen.len().saturating_sub(600);
        s.seen.drain(..n);
        let was = std::mem::replace(s.of_mut(dark), new.clone());
        s.old.retain(|o| !was.iter().chain(&new).any(|p| p.id == o.id && p.dark() == o.dark()));
        s.old.extend(was.into_iter().filter(|w| !new.iter().any(|p| p.id == w.id)));
        let n = s.old.len().saturating_sub(OLD);
        s.old.drain(..n);
    });
}
pub fn liked(id: &str) -> bool { state().liked.iter().any(|p| p.id == id) }
/// Adds a favourite, or takes it out again
pub fn like(p: &Pick) { change(|s| if s.liked.iter().any(|l| l.id == p.id) { s.liked.retain(|l| l.id != p.id); } else { s.liked.push(p.clone()); }); }
/// One per screen. Empty until something was picked for this theme.
pub fn files(dark: bool) -> Vec<PathBuf> { shown(dark).iter().map(Pick::path).collect() }
/// Same, with everything that is known about them. One that was chosen by hand also stays when the theme changes.
pub fn shown(dark: bool) -> Vec<Pick> {
    let s = state();
    let of = |d: bool| s.of(d).iter().filter(|p| p.path().is_file()).cloned().collect::<Vec<_>>();
    let l = of(dark);
    if l.is_empty() && !cfg().on("wall_auto") { of(!dark) } else { l }
}
/// In seconds. `None`: only on request.
fn long() -> Option<u64> { match cfg().get("wall_every") { "15" => Some(900), "60" => Some(3600), "180" => Some(3 * 3600), "day" => Some(86_400), _ => None } }
/// Came with 1.15. Whoever had already left some kinds out doesn't get these on top.
const LATER: [&str; 9] = ["wall_k_places", "wall_k_cyber", "wall_k_scifi", "wall_k_fantasy", "wall_k_japan", "wall_k_sea", "wall_k_flowers", "wall_k_abstract", "wall_k_mono"];
pub fn may(key: &str) -> bool { let c = cfg(); c.on(key) && (c.chosen(key) || !LATER.contains(&key) || !KINDS.iter().any(|k| !LATER.contains(&k.key) && c.chosen(k.key) && !c.on(k.key))) }
fn wanted() -> Vec<&'static str> { let c = cfg(); KINDS.iter().map(|k| k.key).filter(|k| c.on("wall_web") && may(k)).chain((c.on("wall_web") && !c.get("wall_words").trim().is_empty()).then_some(WORDS)).chain([LIKED, ENGINE].into_iter().filter(|k| c.on(k))).chain((c.on(PAINTED) || !c.on("wall_web") && !c.on(LIKED) && !c.on(ENGINE)).then_some(PAINTED)).collect() }

static BUSY: AtomicBool = AtomicBool::new(false);
/// When it failed, for how many seconds it waits, and for which categories
static FAILED: Mutex<Option<(Instant, u64, Vec<&'static str>)>> = Mutex::new(None);
pub fn busy() -> bool { BUSY.load(SeqCst) }
pub fn due(dark: bool, screens: usize) -> bool {
    if !cfg().on("wall_auto") || busy() { return false; }
    let s = state();
    let l = s.of(dark);
    let few = l.is_empty() || files(dark).len() < l.len() || cfg().on("wall_each") && l.len() < screens.min(SCREENS);
    if !(few || long().is_some_and(|n| l.iter().map(|p| p.at).max().is_none_or(|at| now().saturating_sub(at) >= n))) { return false; }
    FAILED.lock().is_ok_and(|f| f.as_ref().is_none_or(|(t, wait, kinds)| t.elapsed() > Duration::from_secs(*wait) || *kinds != wanted()))
}
/// On a thread, posts `message` when done. `never`: block the current ones.
pub fn choose(dark: bool, sizes: Vec<(u32, u32)>, never: bool, to: HWND, message: u32) {
    if crate::DRY || BUSY.swap(true, SeqCst) { return; }
    let to = to.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        if never { change(|s| { let l: Vec<String> = s.of(dark).iter().map(|p| p.id.clone()).collect(); s.never.extend(l); }); }
        let new: Vec<Pick> = sizes.iter().take(if cfg().on("wall_each") { SCREENS } else { 1 }).filter_map(|s| one(dark, *s)).collect();
        if !new.is_empty() { show(new, dark); }
        BUSY.store(false, SeqCst);
        unsafe { CoUninitialize(); }
        win::post(HWND(to as _), message, 100, 0);
    });
}
/// Deletes files that aren't referenced any more
pub fn tidy() {
    let s = state();
    for f in std::fs::read_dir(config::home()).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); if n.starts_with(PICKED) && !s.dark.iter().chain(&s.light).chain(&s.liked).chain(&s.old).any(|p| p.file == n) { let _ = std::fs::remove_file(f.path()); } }
}

fn lot(n: usize) -> usize { let r = web::chance::<8>(); (u64::from_le_bytes(r) % n.max(1) as u64) as usize }
/// One of the chosen categories, never something else. If one has nothing, the next is asked.
fn one(dark: bool, size: (u32, u32)) -> Option<Pick> {
    let mut l = wanted();
    let last = state().of(dark).first().map(|p| p.kind.clone()).unwrap_or_default();
    // Not the same category twice, if there are others
    let mut order = vec![];
    while !l.is_empty() { order.push(l.remove(lot(l.len()))); }
    if let Some(n) = order.iter().position(|k| *k == last) { let k = order.remove(n); order.push(k); }
    let mut offline = metered();
    for kind in &order {
        let r = match *kind {
            PAINTED => painted(dark, size, &order),
            LIKED => { let s = state(); let mut l: Vec<Pick> = s.liked.iter().filter(|p| p.dark() == dark && p.path().is_file() && !s.of(dark).iter().any(|o| o.id == p.id)).cloned().collect(); if l.is_empty() { Err("no other favourite".into()) } else { let mut p = l.swap_remove(lot(l.len())); p.at = now(); Ok(p) } }
            ENGINE => { let seen = state().seen; let mut l: Vec<engine::Item> = engine::library().into_iter().filter(|i| i.suits(&order)).collect(); if l.iter().any(|i| !seen.contains(&format!("we{}", i.id))) { l.retain(|i| !seen.contains(&format!("we{}", i.id))); }
                if l.is_empty() { Err("nothing in Wallpaper Engine for these categories".into()) } else { from_engine(&l.swap_remove(lot(l.len())), dark, size) } }
            _ if offline => continue,
            k => ask(k, dark).ok_or("unknown".to_string()).and_then(|a| fetch(&a, dark, size, false).or_else(|e| if e.starts_with(NOTHING) { fetch(&a, dark, size, true) } else { Err(e) })).inspect_err(|e| offline = !e.starts_with(NOTHING)),
        };
        match r { Ok(p) => { if let Ok(mut f) = FAILED.lock() { *f = None; } return Some(p); } Err(e) => crate::log(&format!("wallpaper, {}: {e}", name_of(kind))) }
    }
    if let Ok(mut f) = FAILED.lock() { *f = Some((Instant::now(), if offline { 600 } else { 3 * 3600 }, wanted())); }
    // Keeps the current one. Only without any, something is painted.
    if files(dark).is_empty() { painted(dark, size, &order).ok() } else { None }
}
/// A generated one that suits the categories
fn painted(dark: bool, (w, h): (u32, u32), kinds: &[&str]) -> Result<Pick, String> {
    let mut l: Vec<&wall::Kind> = wall::KINDS.iter().filter(|k| kinds.contains(&k.group)).collect();
    if l.is_empty() { l = wall::KINDS.iter().collect(); }
    let (name, seed) = (l[lot(l.len())].id, lot(9999) as u32 + 1);
    let p = wall::paint(name, w, h, seed, crate::ui::wall::inks(dark));
    wall::rest(); // or the driver of the graphics card stays in memory
    keep(&p, dark, &format!("{name}-{seed}"), PAINTED, String::new())
}
fn keep(p: &Pixels, dark: bool, id: &str, kind: &str, page: String) -> Result<Pick, String> {
    let file = format!("{PICKED}{}-{id}-{}x{}.jpg", if dark { "dark" } else { "light" }, p.w, p.h);
    std::fs::create_dir_all(config::home()).map_err(|e| e.to_string())?;
    picture::save((p.w, p.h, &p.data), &config::home().join(&file)).map_err(|e| e.message())?;
    Ok(Pick { id: id.into(), kind: kind.into(), page, file, at: now(), ..Default::default() })
}
/// Something from the Workshop that the user has: a video plays, a scene becomes a picture with an effect
pub fn from_engine(i: &engine::Item, dark: bool, size: (u32, u32)) -> Result<Pick, String> {
    let p = i.picture(size).and_then(|p| filled(p, size.0, size.1)).ok_or("there is no picture in it")?;
    let r = keep(&p, dark, &format!("we{}", i.id), ENGINE, String::new())?;
    Ok(Pick { fx: suits(&i.tags, i.kinds().first().unwrap_or(&""), &i.id).into(), film: match &i.what { engine::What::Film(f) => f.to_string_lossy().to_string(), engine::What::Scene => String::new() }, title: i.title.clone(), ..r })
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
/// What to ask for a category, or for the words of the user
struct Ask { key: String, group: &'static str, asks: Vec<String>, must: &'static [&'static [&'static str]], not: &'static [&'static str] }
fn ask(key: &str, dark: bool) -> Option<Ask> {
    if key == WORDS { return Some(words(cfg().get("wall_words"))); }
    KINDS.iter().find(|k| k.key == key).map(|k| Ask { key: key.into(), group: k.group, asks: if dark { k.dark } else { k.light }.iter().map(|s| s.to_string()).collect(), must: k.must, not: k.not })
}
fn words(s: &str) -> Ask { Ask { key: WORDS.into(), group: "110", asks: vec![s.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_string()], must: &[], not: &[] } }
fn question(ask: &str, group: &str, dark: bool, (w, h): (u32, u32), tone: &str, page: usize) -> String {
    // Only the most important ones, the query length is limited
    let q = format!("{ask} {}", NOT[..14].iter().map(|n| if n.contains(' ') { format!("-\"{n}\"") } else { format!("-{n}") }).collect::<Vec<_>>().join(" "));
    let colour = if tone == "any" { "" } else if dark { "&colors=000000" } else { "&colors=ffffff" };
    format!("https://{}/api/v1/search?q={}&categories={group}&purity=100&atleast={}x{}&ratios={}{colour}&{}", HOSTS[0], escaped(&q), w.min(3840), h.min(2160), shape(w, h), if page == 0 { "sorting=random".to_string() } else { format!("sorting=favorites&page={page}") })
}
#[derive(Debug, PartialEq, Clone)]
pub struct Found { pub id: String, small: String, full: String, page: String, pub likes: u64 }
fn found(v: &Value, taken: &[String]) -> Vec<Found> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    v["data"].as_array().into_iter().flatten().filter(|d| d["purity"] == "sfw" && d["favorites"].as_u64().unwrap_or(0) >= 5 && d["file_size"].as_u64().is_some_and(|n| n > 0 && n <= MOST as u64))
        .map(|d| Found { id: s(&d["id"]), small: s(&d["thumbs"]["original"]), full: s(&d["path"]), page: s(&d["url"]), likes: d["favorites"].as_u64().unwrap_or(0) })
        .filter(|f| !f.id.is_empty() && f.id.len() < 12 && f.id.bytes().all(|b| b.is_ascii_alphanumeric()) && !taken.contains(&f.id)).collect()
}
fn tags(v: &Value) -> Vec<String> { v["data"]["tags"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(str::to_lowercase)).collect() }
/// Whether a tag is a kind of it: "black cat" is a cat, "dragon ball" is no dragon
fn is_a(tag: &str, what: &str) -> bool { tag == what || tag.strip_suffix(what).is_some_and(|r| r.ends_with(' ')) }
/// Whether a tag names it, alone or as one word of several
fn names(tag: &str, what: &str) -> bool { tag == what || !what.contains(' ') && tag.split([' ', '(', ')', ',']).any(|w| w == what) }
/// Whether the tags really belong to the category
fn belongs(tags: &[String], must: &[&[&str]], not: &[&str]) -> bool { must.iter().all(|g| tags.iter().any(|t| g.iter().any(|m| is_a(t, m)))) && !tags.iter().any(|t| not.iter().any(|n| names(t, n))) }
/// Fit for everybody, according to its tags
fn safe(v: &Value) -> bool { v["data"]["purity"] == "sfw" && v["data"]["tags"].as_array().is_some_and(|l| l.iter().all(|t| t["purity"] == "sfw" && t["name"].as_str().is_some_and(|n| !NOT.contains(&n.to_lowercase().as_str())))) }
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
const NOTHING: &str = "nothing new";
/// How many previews one search looks at, about 3 MB
const PREVIEWS: usize = 160;
fn json(url: &str) -> Result<Value, String> { net::get(url, &HOSTS, 1 << 20).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) }
fn detail(id: &str) -> Result<Value, String> { json(&format!("https://{}/api/v1/w/{id}", HOSTS[0])) }
/// `again`: also what was shown before
fn fetch(k: &Ask, dark: bool, size: (u32, u32), again: bool) -> Result<Pick, String> {
    let tone = cfg().get("wall_tone").to_string();
    let taken = { let s = state(); if again { [s.of(dark).iter().map(|p| p.id.clone()).collect(), s.never].concat() } else { [s.seen, s.never].concat() } };
    let mut asks = k.asks.clone();
    let mut tried = std::collections::HashSet::new();
    while !asks.is_empty() {
        let ask = asks.remove(lot(asks.len()));
        // Somewhere in the most liked ones, then the very best, then any
        for page in [lot(8) + 1, 1, 0] {
            let mut l = found(&json(&question(&ask, k.group, dark, size, &tone, page))?, &taken);
            while !l.is_empty() && tried.len() < PREVIEWS {
                let f = l.remove(lot(l.len()));
                if !tried.insert(f.id.clone()) { continue; }
                let Ok(small) = load(&f.small, 1 << 20) else { continue };
                if !fits(&small, dark, &tone) { continue; }
                let d = detail(&f.id)?;
                if !decent(&d) || !belongs(&tags(&d), k.must, k.not) { continue; }
                let Some(mut p) = load(&f.full, MOST).ok().and_then(|p| filled(p, size.0, size.1)) else { continue };
                if tone == "all" { settle(&mut p, dark); }
                let r = keep(&p, dark, &f.id, &k.key, f.page).map(|r| Pick { fx: suits(&tags(&d), &k.key, &f.id).into(), ..r });
                crate::trim();
                crate::ui::draw::leave(); // `trim` looks for texts that were drawn, and makes what drawing needs
                return r;
            }
        }
    }
    Err(format!("{NOTHING} for {}", name_of(&k.key)))
}

/// One entry of the gallery
#[derive(Clone, PartialEq, Debug)]
pub enum Card { Web { found: Found, kind: String }, Kept(Pick), Engine(engine::Item) }
impl Card {
    pub fn id(&self) -> String { match self { Card::Web { found, .. } => found.id.clone(), Card::Kept(p) => p.id.clone(), Card::Engine(i) => format!("we{}", i.id) } }
    pub fn moves(&self) -> bool { match self { Card::Kept(p) => !p.film.is_empty(), Card::Engine(i) => matches!(i.what, engine::What::Film(_)), _ => false } }
    pub fn title(&self) -> String { match self { Card::Web { found, .. } => format!("{} likes", found.likes), Card::Kept(p) if p.title.is_empty() => name_of(&p.kind).into(), Card::Kept(p) => p.title.clone(), Card::Engine(i) => i.title.clone() } }
    pub fn small(&self) -> Option<Pixels> {
        let p = match self { Card::Web { found, .. } => load(&found.small, 1 << 20).ok(), Card::Kept(p) => first(&p.path()), Card::Engine(i) => i.preview.as_ref().and_then(|p| first(p)) }?;
        filled(p, 480, 270)
    }
    /// Fetches it in full size
    pub fn take(&self, dark: bool, size: (u32, u32)) -> Result<Pick, String> {
        match self {
            Card::Kept(p) => Ok(Pick { at: now(), ..p.clone() }),
            Card::Engine(i) => from_engine(i, dark, size),
            Card::Web { found: f, kind } => {
                let d = detail(&f.id)?;
                if !safe(&d) { return Err("This one has tags that are not shown here".into()); }
                let mut p = filled(load(&f.full, MOST)?, size.0, size.1).ok_or("it cannot be read")?;
                // Only if its ground is meant to be black or white
                if cfg().get("wall_tone") == "all" && picture::smaller((p.w, p.h, &p.data), 320, 180).is_some_and(|s| fits(&s, dark, "all")) { settle(&mut p, dark); }
                keep(&p, dark, &f.id, kind, f.page.clone()).map(|r| Pick { fx: suits(&tags(&d), kind, &f.id).into(), ..r })
            }
        }
    }
}
fn first(p: &std::path::Path) -> Option<Pixels> { picture::read(p).ok()?.film.into_iter().next().map(|p| p.0) }
/// A page of the gallery, and whether there are more. `key`: a category, `LIKED`, `ENGINE`, `WORDS`, or "old".
pub fn browse(key: &str, look: &str, dark: bool, size: (u32, u32), page: usize) -> Result<(Vec<Card>, bool), String> {
    let s = state();
    let kept = |l: &[Pick]| l.iter().rev().filter(|p| p.dark() == dark && p.path().is_file()).cloned().map(Card::Kept).collect::<Vec<_>>();
    match key {
        "old" => return Ok((kept(&s.old), false)),
        LIKED => return Ok((kept(&s.liked), false)),
        ENGINE => { let q = look.to_lowercase(); return Ok((engine::library().into_iter().filter(|i| q.split_whitespace().all(|w| i.title.to_lowercase().contains(w) || i.tags.iter().any(|t| t.contains(w)))).map(Card::Engine).collect(), false)); }
        _ => {}
    }
    let a = if key == WORDS { words(look) } else { ask(key, dark).ok_or("unknown")? };
    let n = a.asks.len();
    let v = json(&question(&a.asks[page % n], a.group, dark, size, cfg().get("wall_tone"), page / n + 1))?;
    let more = n > 1 || v["meta"]["last_page"].as_u64().unwrap_or(0) > page as u64 + 1;
    Ok((found(&v, &s.never).into_iter().map(|found| Card::Web { found, kind: a.key.clone() }).collect(), more))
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
        assert!(!decent(&v(&tag("Kali Linux"), "sfw")) && !decent(&v(&tag("quote"), "sfw")) && !decent(&v(&[tag("anime girls"), tag("Cleavage")].join(","), "sfw")) && !decent(&v(&tag("moon"), "sketchy")) && !decent(&Value::Null));
    }
    /// What was wrong with "Anime" before: a boxer, a Pokémon, a mountain
    #[test]
    fn keeps_to_the_category() {
        let of = |key: &str, l: &[&str]| { let k = KINDS.iter().find(|k| k.key == key).unwrap(); belongs(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>(), k.must, k.not) };
        assert!(of("wall_k_anime", &["anime girls", "simple background"]));
        for bad in [&["hajime no ippo", "boxing", "anime boys", "minimalism"][..], &["pokémon", "pixel art", "minimalism", "anime girls"], &["snowy peak", "mountains"], &["kill la kill", "anime"]] { assert!(!of("wall_k_anime", bad), "{bad:?}"); }
        assert!(of("wall_k_nature", &["mountains", "night"]) && !of("wall_k_nature", &["mountains", "car interior"]) && !of("wall_k_nature", &["women outdoors", "forest"]));
        assert!(of("wall_k_places", &["anime", "night sky"]) && !of("wall_k_places", &["anime", "anime girls"]) && !of("wall_k_places", &["landscape"]));
        assert!(!of("wall_k_fantasy", &["dragon ball", "manga"]) && !of("wall_k_fantasy", &["dragon ball"]) && !of("wall_k_fantasy", &["dragon", "kali linux"]) && of("wall_k_fantasy", &["dragon", "fantasy art"]) && !of("wall_k_city", &["architecture", "floor plan"]));
        assert!(names("black cars", "cars") && !names("scarf", "car") && !names("cartoon", "car"));
        for k in KINDS { assert!(!k.must.is_empty() && !k.fx.is_empty() && k.fx.iter().all(|f| wall::FX.iter().any(|x| x.0 == *f)), "{}", k.name); }
        for (f, _) in SAYS { assert!(wall::FX.iter().any(|x| x.0 == *f), "{f}"); }
        let t = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!([suits(&t(&["anime girls", "rain"]), "wall_k_anime", "a"), suits(&t(&["torii", "cherry blossom"]), "wall_k_japan", "a"), suits(&t(&["sea"]), "wall_k_sea", "a")], ["rain", "petals", "water"]);
        assert!(suits(&t(&["abstract", "hills"]), "wall_k_nature", "x") != "flow" && suits(&[], "wall_k_cyber", "x") == "neon" && suits(&[], "nothing", "x") == "dust");
    }
    #[test]
    fn favourites_and_the_ones_before() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::monkey::apart("wallsliked");
        std::fs::create_dir_all(config::home()).unwrap();
        let _ = std::fs::remove_file(note());
        let p = |n: usize| { let file = format!("picked-dark-liked{n}.jpg"); std::fs::write(config::home().join(&file), "x").unwrap(); Pick { id: format!("liked{n}"), file, ..Default::default() } };
        for n in 0..20 { show(vec![p(n)], true); }
        like(&p(3));
        assert!(liked("liked3") && state().old.len() == OLD && state().old.last().unwrap().id == "liked18");
        tidy();
        assert!(p(19).path().is_file() && config::home().join("picked-dark-liked3.jpg").is_file() && !config::home().join("picked-dark-liked2.jpg").is_file(), "the current one, favourites and the last ones stay");
        assert_eq!(browse("old", "", true, (1, 1), 0).unwrap().0.first().unwrap().id(), "liked18");
        assert!(browse(LIKED, "", false, (1, 1), 0).unwrap().0.is_empty(), "a black one is not offered in the light theme");
        show(vec![p(10)], true);
        assert!(!state().old.iter().any(|o| o.id == "liked10") && state().old.last().unwrap().id == "liked19");
        like(&p(3));
        assert!(!liked("liked3"));
        config::set_for_test("wall_auto", "off"); config::set_for_test("wall", "picked");
        assert!(on() && !due(true, 1) && files(false) == files(true), "chosen by hand: stays, also when the theme changes");
        config::set_for_test("wall", "own");
        let _ = std::fs::remove_file(note());
        *STATE.lock().unwrap() = None;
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
        config::set_for_test("wall_web", "on");
        config::set_for_test("wall_k_drawn", "off");
        assert!(!wanted().contains(&PAINTED) && !wanted().contains(&LIKED) && !wanted().contains(&ENGINE) && !wanted().contains(&WORDS), "only what was chosen");
        assert!(due(false, 1));
        *FAILED.lock().unwrap() = Some((Instant::now(), 600, wanted()));
        assert!(!due(false, 1), "not again right after it failed");
        config::set_for_test("wall_k_cars", "on");
        assert!(due(false, 1), "but with other categories at once");
        config::set_for_test("wall_k_cars", "off");
        *FAILED.lock().unwrap() = None;
        *STATE.lock().unwrap() = None;
    }
    /// What the gallery does: a category, its next page, a search, a preview, and one in full
    #[test]
    #[ignore = "asks wallhaven.cc"]
    fn really_browses() {
        crate::monkey::apart("wallsbrowse");
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        net::REAL.store(true, SeqCst);
        config::set_for_test("wall_web", "on");
        let size = (1920, 1080);
        let (a, more) = browse("wall_k_anime", "", true, size, 0).unwrap();
        let (b, _) = browse("wall_k_anime", "", true, size, 1).unwrap();
        let (c, _) = browse(WORDS, "samurai", true, size, 0).unwrap();
        let (none, _) = browse(WORDS, "qzxwvkjq", true, size, 0).unwrap();
        println!("{} and {} pictures, {} for samurai, {} for nonsense, more: {more}", a.len(), b.len(), c.len(), none.len());
        assert!(a.len() > 15 && b.len() > 15 && c.len() > 15 && none.is_empty() && more && a[0].id() != b[0].id());
        let t = Instant::now();
        let l: Vec<Pixels> = a.iter().take(8).filter_map(Card::small).collect();
        println!("8 previews in {:.1} s", t.elapsed().as_secs_f32());
        assert!(l.len() == 8 && l.iter().all(|p| (p.w, p.h) == (480, 270)));
        let p = c.iter().find_map(|c| c.take(true, size).ok()).unwrap();
        println!("{} with {}", p.page, p.fx);
        assert!(p.path().is_file() && p.kind == WORDS);
        net::REAL.store(false, SeqCst);
    }
    #[test]
    #[ignore = "asks wallhaven.cc"]
    fn really_fetches() {
        use crate::ui::draw::*;
        crate::monkey::apart("wallsreal");
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        net::REAL.store(true, SeqCst);
        config::set_for_test("wall_web", "on");
        *STATE.lock().unwrap() = Some(State::default());
        let (mut l, mut bad) = (vec![], 0);
        // AB_KIND: only some, by key
        let only = std::env::var("AB_KIND").unwrap_or_default();
        for k in KINDS.iter().filter(|k| only.is_empty() || only.split(',').any(|o| k.key.ends_with(o))) { for dark in [true, false] {
            let t = Instant::now();
            match fetch(&ask(k.key, dark).unwrap(), dark, (1920, 1080), false) {
                Ok(p) => { println!("{} {dark}: {} in {:.1} s, {}", k.name, p.page, t.elapsed().as_secs_f32(), p.fx); assert!(belongs(&tags(&detail(&p.id).unwrap()), k.must, k.not), "{} is not {}", p.page, k.name); let r = picture::read(&config::home().join(&p.file)).unwrap().film.remove(0).0; assert_eq!((r.w, r.h), (1920, 1080)); let z = picture::smaller((r.w, r.h, &r.data), 480, 270).unwrap(); l.push(Image::new(z.w, z.h, z.data)); }
                Err(e) => { println!("{} {dark}: {e}", k.name); bad += 1; }
            }
            // Rate limit: 45 requests per minute
            std::thread::sleep(Duration::from_millis(4500));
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
