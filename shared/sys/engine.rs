//! What the user has from Wallpaper Engine: videos, and the pictures of scenes. Only reads. The files are made by strangers, so sizes and paths are checked.
use super::{media::Pixels, reg};
use crate::viewer::picture;
use serde_json::Value;
use std::{collections::HashMap, io::{Read, Seek, SeekFrom}, path::{Component, Path, PathBuf}};

#[derive(Clone, PartialEq, Debug)]
pub enum What { Film(PathBuf), Scene }
#[derive(Clone, PartialEq, Debug)]
pub struct Item { pub id: String, pub title: String, /** In small letters */ pub tags: Vec<String>, pub folder: PathBuf, pub what: What, pub preview: Option<PathBuf> }
/// Their tags, our categories
const TAGS: &[(&str, &str)] = &[
    ("anime", "wall_k_anime"), ("girls", "wall_k_anime"), ("landscape", "wall_k_nature"), ("nature", "wall_k_nature"), ("animal", "wall_k_animals"), ("cyberpunk", "wall_k_cyber"), ("technology", "wall_k_scifi"), ("sci-fi", "wall_k_scifi"),
    ("fantasy", "wall_k_fantasy"), ("medieval", "wall_k_fantasy"), ("abstract", "wall_k_abstract"), ("vehicle", "wall_k_cars"), ("game", "wall_k_games"), ("cgi", "wall_k_art"), ("pixel art", "wall_k_art"), ("cartoon", "wall_k_art"), ("relaxing", "wall_k_nature"),
];
/// Largest texture, in bytes
const MOST: usize = 160 << 20;

impl Item {
    pub fn kinds(&self) -> Vec<&'static str> { TAGS.iter().filter(|t| self.tags.iter().any(|x| x == t.0)).map(|t| t.1).collect() }
    /// Whether it belongs to the chosen categories. Without any, everything does.
    pub fn suits(&self, chosen: &[&str]) -> bool { let l: Vec<&&str> = chosen.iter().filter(|c| super::walls::KINDS.iter().any(|k| k.key == **c)).collect(); l.is_empty() || self.kinds().iter().any(|k| l.contains(&k)) }
    pub fn picture(&self, size: (u32, u32)) -> Option<Pixels> {
        let small = || picture::read(self.preview.as_ref()?).ok()?.film.into_iter().next().map(|p| p.0);
        match &self.what { What::Film(f) => super::apps::picture_of(&format!("view:{}", f.display()), 1024).or_else(small), What::Scene => scene(&Files::open(&self.folder)?, size).or_else(small) }
    }
}
/// Every Steam library
fn libraries() -> Vec<PathBuf> {
    let Some(s) = reg::string(reg::Root::User, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    std::fs::read_to_string(Path::new(&s).join(r"steamapps\libraryfolders.vdf")).unwrap_or_default().lines().filter_map(|l| l.trim().strip_prefix("\"path\"")).map(|l| PathBuf::from(l.trim().trim_matches('"').replace(r"\\", r"\"))).collect()
}
pub fn here() -> bool { libraries().iter().any(|l| l.join(r"steamapps\common\wallpaper_engine").is_dir()) }
pub fn library() -> Vec<Item> {
    if crate::DRY { return vec![]; }
    let mut l: Vec<Item> = libraries().iter().flat_map(|l| [r"steamapps\workshop\content\431960", r"steamapps\common\wallpaper_engine\projects\myprojects"].map(|p| l.join(p))).flat_map(|d| read(&d)).collect();
    l.sort_by_key(|i| i.title.to_lowercase());
    l
}
fn read(d: &Path) -> Vec<Item> { std::fs::read_dir(d).into_iter().flatten().flatten().take(4000).filter_map(|e| one(&e.path())).collect() }
/// Inside of its folder, or nothing
fn inside(d: &Path, name: &str) -> Option<PathBuf> { let p = Path::new(name); (!name.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)))).then(|| d.join(p)) }
fn one(d: &Path) -> Option<Item> {
    let f = d.join("project.json");
    if f.metadata().ok()?.len() > 4 << 20 { return None; }
    let v: Value = serde_json::from_str(std::fs::read_to_string(f).ok()?.trim_start_matches('\u{FEFF}')).ok()?;
    // Marked by its maker as not for everybody
    if v["contentrating"].as_str().is_some_and(|r| !r.eq_ignore_ascii_case("everyone")) { return None; }
    let file = v["file"].as_str().unwrap_or_default();
    let what = match v["type"].as_str()?.to_lowercase().as_str() {
        "video" => What::Film(inside(d, file).filter(|p| !crate::alive::films(p).is_empty())?),
        "scene" => { if !d.join("scene.pkg").is_file() && !d.join("scene.json").is_file() { return None; } What::Scene }
        // Websites and programs would need their own engine
        _ => return None,
    };
    Some(Item {
        id: d.file_name()?.to_string_lossy().chars().filter(char::is_ascii_alphanumeric).take(24).collect(), title: v["title"].as_str().unwrap_or("Without a name").chars().filter(|c| !c.is_control()).take(90).collect(),
        tags: v["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_lowercase)).collect(), folder: d.into(), what, preview: v["preview"].as_str().and_then(|p| inside(d, p)).filter(|p| p.is_file()),
    })
}

/// Loose files, or packed in one
enum Files { Loose(PathBuf), Pack { file: PathBuf, start: u64, list: HashMap<String, (u64, u64)> } }
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let (a, b) = self.0.split_at_checked(n)?; self.0 = b; Some(a) }
    fn int(&mut self) -> Option<i32> { Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn size(&mut self) -> Option<usize> { usize::try_from(self.int()?).ok() }
    fn word(&mut self) -> Option<String> { let n = self.0.iter().position(|b| *b == 0)?; let s = String::from_utf8_lossy(self.take(n)?).to_string(); self.take(1)?; Some(s) }
}
impl Files {
    fn open(d: &Path) -> Option<Files> {
        let file = d.join("scene.pkg");
        if !file.is_file() { return Some(Files::Loose(d.into())); }
        let mut head = vec![];
        std::fs::File::open(&file).ok()?.take(4 << 20).read_to_end(&mut head).ok()?;
        let mut b = Bytes(&head);
        let n = b.size()?;
        if !b.take(n)?.starts_with(b"PKGV") { return None; }
        let mut list = HashMap::new();
        for _ in 0..b.size()?.min(20_000) { let n = b.size()?; let name = String::from_utf8_lossy(b.take(n)?).to_lowercase(); list.insert(name, (b.size()? as u64, b.size()? as u64)); }
        Some(Files::Pack { file, start: (head.len() - b.0.len()) as u64, list })
    }
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        let mut out = vec![];
        match self {
            Files::Loose(d) => { std::fs::File::open(inside(d, name)?).ok()?.take(MOST as u64).read_to_end(&mut out).ok()?; }
            Files::Pack { file, start, list } => { let (at, n) = *list.get(&name.to_lowercase())?; let mut f = std::fs::File::open(file).ok()?; f.seek(SeekFrom::Start(start.checked_add(at)?)).ok()?; f.take(n.min(MOST as u64)).read_to_end(&mut out).ok()?; }
        }
        Some(out)
    }
    fn json(&self, name: &str) -> Option<Value> { serde_json::from_slice(&self.get(name)?).ok() }
}

/// A value, or one that a setting of the scene can change
fn plain(v: &Value) -> &Value { if v.is_object() { &v["value"] } else { v } }
fn three(v: &Value, or: f32) -> [f32; 3] { let mut l = plain(v).as_str().unwrap_or_default().split_whitespace().map(|n| n.parse::<f32>().unwrap_or(or)); [0; 3].map(|_| l.next().filter(|n| n.is_finite()).unwrap_or(or)) }
/// Puts the pictures of a scene on top of each other. Its own effects are left out, `walls::suits` finds one instead.
fn scene(f: &Files, (w, h): (u32, u32)) -> Option<Pixels> {
    let v = f.json("scene.json")?;
    let o = &v["general"]["orthogonalprojection"];
    let of = |k: &str| plain(&o[k]).as_f64().filter(|n| (16.0..=16384.0).contains(n)).map(|n| n as f32);
    // A file of half a megabyte can hold sixty layers of 160 MB each. What does not fit any more is left out.
    let (mut layers, mut room) = (vec![], 256 << 20);
    for x in v["objects"].as_array()?.iter().filter(|x| x["image"].is_string() && plain(&x["visible"]).as_bool() != Some(false)).take(60) {
        let Some(pass) = f.json(x["image"].as_str()?).and_then(|m| f.json(m["material"].as_str()?)).map(|m| m["passes"][0].clone()) else { continue };
        let Some(p) = pass["textures"][0].as_str().and_then(|t| f.get(&format!("materials/{t}.tex"))).and_then(|b| texture(&b, room)) else { continue };
        room -= p.data.len().min(room);
        let (at, k, size) = (three(&x["origin"], 0.0), three(&x["scale"], 1.0), three(&x["size"], 0.0));
        let size = if size[0] > 0.0 && size[1] > 0.0 { (size[0], size[1]) } else { (p.w as f32, p.h as f32) };
        layers.push((p, at, (size.0 * k[0].abs(), size.1 * k[1].abs()), plain(&x["alpha"]).as_f64().unwrap_or(1.0).clamp(0.0, 1.0) as f32, pass["blending"] == "additive"));
    }
    // Without a size, the largest picture says it
    let (sw, sh) = match (of("width"), of("height")) { (Some(a), Some(b)) => (a, b), _ => layers.iter().map(|l| l.2).max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))? };
    if layers.is_empty() { return None; }
    let k = (w as f32 / sw).max(h as f32 / sh);
    let (ox, oy) = ((w as f32 - sw * k) / 2.0, (h as f32 - sh * k) / 2.0);
    let mut out = Pixels { w, h, data: [0, 0, 0, 255].repeat(w as usize * h as usize) };
    for (p, at, size, alpha, adds) in layers {
        let (lw, lh) = (size.0 * k, size.1 * k);
        if !(1.0..=20_000.0).contains(&lw) || !(1.0..=20_000.0).contains(&lh) { continue; }
        // From the lower left, at the centre of the layer
        let (x0, y0) = (ox + at[0] * k - lw / 2.0, oy + (sh - at[1]) * k - lh / 2.0);
        for y in (y0.floor().max(0.0) as u32)..((y0 + lh).ceil().clamp(0.0, h as f32) as u32) {
            let v = ((y as f32 + 0.5 - y0) / lh * p.h as f32 - 0.5).clamp(0.0, p.h as f32 - 1.0);
            for x in (x0.floor().max(0.0) as u32)..((x0 + lw).ceil().clamp(0.0, w as f32) as u32) {
                let u = ((x as f32 + 0.5 - x0) / lw * p.w as f32 - 0.5).clamp(0.0, p.w as f32 - 1.0);
                let (x1, y1, fx, fy) = (u as u32, v as u32, u.fract(), v.fract());
                let c = |dx: u32, dy: u32, n: usize| p.data[(((y1 + dy).min(p.h - 1) * p.w + (x1 + dx).min(p.w - 1)) * 4) as usize + n] as f32;
                let s = |n: usize| (c(0, 0, n) * (1.0 - fx) + c(1, 0, n) * fx) * (1.0 - fy) + (c(0, 1, n) * (1.0 - fx) + c(1, 1, n) * fx) * fy;
                let a = s(3) / 255.0 * alpha;
                if a <= 0.0 { continue; }
                let i = ((y * w + x) * 4) as usize;
                for n in 0..3 { let was = out.data[i + n] as f32; out.data[i + n] = (if adds { was + s(n) * a } else { was + (s(n) - was) * a }).clamp(0.0, 255.0) as u8; }
            }
        }
    }
    // Nothing but black says that the picture is made by something that is not read here
    out.data.chunks_exact(4).any(|c| c[..3].iter().any(|v| *v > 24)).then_some(out)
}

/// Their texture format: a header, then the picture in several sizes, packed with LZ4 or not, as a file or in blocks for the graphics card
/// `room`: bytes it may have, known before anything is unpacked
fn texture(b: &[u8], room: usize) -> Option<Pixels> {
    let mut b = Bytes(b);
    if !b.word()?.starts_with("TEXV") || !b.word()?.starts_with("TEXI") { return None; }
    let (format, _flags, _tw, _th, w, h, _) = (b.int()?, b.int()?, b.int()?, b.int()?, b.size()?, b.size()?, b.int()?);
    let version = b.word()?.strip_prefix("TEXB")?.parse::<u32>().ok()?;
    if b.size()? == 0 { return None; }
    let mut kind = -1;
    if version >= 3 { kind = b.int()?; }
    let video = version >= 4 && b.int()? == 1;
    if b.size()? == 0 || video { return None; }
    if version >= 4 && b.0.get(..8) == Some(&[1, 0, 0, 0, 2, 0, 0, 0]) { b.take(8)?; b.word()?; b.take(4)?; }
    let (mw, mh) = (b.size()?, b.size()?);
    if mw == 0 || mh == 0 || mw > 16384 || mh > 16384 || mw * mh * 4 > room { return None; }
    let (packed, whole) = if version >= 2 { (b.int()? == 1, b.size()?) } else { (false, 0) };
    let n = b.size()?;
    let raw = b.take(n)?;
    let data = if packed { if whole > MOST { return None; } unpacked(raw, whole)? } else { raw.to_vec() };
    // A picture file
    if kind >= 0 { let mut p = decoded(&data)?; cut(&mut p, w, h); return Some(p); }
    let px = mw.checked_mul(mh)?;
    if px * 4 > MOST { return None; }
    let mut out = match format {
        0 => { let mut d = data.get(..px * 4)?.to_vec(); for c in d.chunks_exact_mut(4) { c.swap(0, 2); } d }
        4 | 6 | 7 => blocks(&data, mw, mh, format)?,
        8 => data.get(..px * 2)?.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        9 => data.get(..px)?.iter().flat_map(|c| [*c, *c, *c, 255]).collect(),
        _ => return None,
    };
    out.truncate(px * 4);
    let mut p = Pixels { w: mw as u32, h: mh as u32, data: out };
    cut(&mut p, w, h);
    Some(p)
}
fn decoded(b: &[u8]) -> Option<Pixels> {
    let f = crate::config::home().join(format!("load-{:016x}.tmp", u64::from_le_bytes(super::web::chance::<8>())));
    std::fs::create_dir_all(crate::config::home()).ok()?;
    std::fs::write(&f, b).ok()?;
    let p = picture::read(&f).ok().and_then(|r| r.film.into_iter().next()).map(|p| p.0);
    let _ = std::fs::remove_file(f);
    p
}
/// Textures are padded to a power of two
fn cut(p: &mut Pixels, w: usize, h: usize) {
    if w == 0 || h == 0 || w > p.w as usize || h > p.h as usize || (w, h) == (p.w as usize, p.h as usize) { return; }
    let row = p.w as usize * 4;
    p.data = (0..h).flat_map(|y| p.data[y * row..y * row + w * 4].to_vec()).collect();
    (p.w, p.h) = (w as u32, h as u32);
}
/// LZ4 block
fn unpacked(b: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut b = Bytes(b);
    let mut out: Vec<u8> = Vec::with_capacity(most);
    let long = |b: &mut Bytes, n: usize| -> Option<usize> { let mut n = n; if n == 15 { loop { let x = b.take(1)?[0]; n += x as usize; if x < 255 { break; } } } Some(n) };
    while !b.0.is_empty() {
        let t = b.take(1)?[0] as usize;
        let n = long(&mut b, t >> 4)?;
        out.extend(b.take(n)?);
        if out.len() > most { return None; }
        if b.0.is_empty() { break; }
        let back = u16::from_le_bytes(b.take(2)?.try_into().ok()?) as usize;
        let n = long(&mut b, t & 15)? + 4;
        if back == 0 || back > out.len() || out.len() + n > most { return None; }
        for _ in 0..n { out.push(out[out.len() - back]); }
    }
    (out.len() == most).then_some(out)
}
/// DXT1 (7), DXT3 (6), DXT5 (4) to BGRA
fn blocks(b: &[u8], w: usize, h: usize, format: i32) -> Option<Vec<u8>> {
    let size = if format == 7 { 8 } else { 16 };
    let mut out = vec![0u8; w * h * 4];
    let mut l = b.chunks_exact(size);
    for by in (0..h).step_by(4) { for bx in (0..w).step_by(4) {
        let c = l.next()?;
        let col = &c[size - 8..];
        let (a, z) = (u16::from_le_bytes([col[0], col[1]]), u16::from_le_bytes([col[2], col[3]]));
        let wide = |v: u16| { let (r, g, b) = ((v >> 11) as u32, (v >> 5 & 63) as u32, (v & 31) as u32); [b << 3 | b >> 2, g << 2 | g >> 4, r << 3 | r >> 2] };
        let (p, q) = (wide(a), wide(z));
        let mix = |m: u32, n: u32| [0, 1, 2].map(|i| (p[i] * m + q[i] * n) / (m + n));
        let clear = format == 7 && a <= z;
        let ink = [p, q, if clear { mix(1, 1) } else { mix(2, 1) }, if clear { [0; 3] } else { mix(1, 2) }];
        let bits = u32::from_le_bytes(col[4..8].try_into().ok()?);
        let alpha: [u8; 16] = match format {
            6 => std::array::from_fn(|i| (c[i / 2] >> (i % 2 * 4) & 15) * 17),
            4 => {
                let (m, n) = (c[0] as u32, c[1] as u32);
                let l: [u32; 8] = std::array::from_fn(|i| { let i = i as u32; match i { 0 => m, 1 => n, _ if m > n => (m * (8 - i) + n * (i - 1)) / 7, 6 => 0, 7 => 255, _ => (m * (6 - i) + n * (i - 1)) / 5 } });
                let bits = c[2..8].iter().rev().fold(0u64, |a, b| a << 8 | *b as u64);
                std::array::from_fn(|i| l[(bits >> (i * 3) & 7) as usize] as u8)
            }
            _ => std::array::from_fn(|i| if clear && bits >> (i * 2) & 3 == 3 { 0 } else { 255 }),
        };
        for i in 0..16 { let (x, y) = (bx + i % 4, by + i / 4); if x < w && y < h { let c = ink[(bits >> (i * 2) & 3) as usize]; out[(y * w + x) * 4..][..4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, alpha[i]]); } }
    } }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-engine-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn tex(format: i32, w: i32, h: i32, real: (i32, i32), packed: Option<usize>, data: &[u8]) -> Vec<u8> {
        let mut b = b"TEXV0005\0TEXI0001\0".to_vec();
        for n in [format, 0, w, h, real.0, real.1, 0] { b.extend(n.to_le_bytes()); }
        b.extend(b"TEXB0003\0");
        for n in [1, -1, 1, w, h, packed.is_some() as i32, packed.unwrap_or(0) as i32, data.len() as i32] { b.extend(n.to_le_bytes()); }
        b.extend(data);
        b
    }
    #[test]
    fn lists_what_is_there() {
        let d = made("list");
        let put = |n: &str, json: &str, files: &[&str]| { std::fs::create_dir_all(d.join(n)).unwrap(); std::fs::write(d.join(n).join("project.json"), json).unwrap(); for f in files { std::fs::write(d.join(n).join(f), "x").unwrap(); } };
        put("1", r#"{"type":"video","file":"rain.mp4","title":"Rain","tags":["Anime"],"contentrating":"Everyone","preview":"preview.jpg"}"#, &["rain.mp4", "preview.jpg"]);
        put("2", r#"{"type":"Scene","file":"scene.json","title":"Lake","tags":["Landscape"]}"#, &["scene.pkg"]);
        put("3", r#"{"type":"video","file":"x.mp4","title":"Not for everybody","contentrating":"Mature"}"#, &["x.mp4"]);
        put("4", r#"{"type":"video","file":"..\\1\\rain.mp4","title":"Outside"}"#, &[]);
        put("5", r#"{"type":"web","file":"index.html","title":"Website"}"#, &["index.html"]);
        put("6", "broken", &[]);
        let mut l = read(&d);
        l.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(l.iter().map(|i| (i.title.as_str(), i.kinds())).collect::<Vec<_>>(), [("Rain", vec!["wall_k_anime"]), ("Lake", vec!["wall_k_nature"])]);
        assert!(matches!(&l[0].what, What::Film(f) if f.ends_with("rain.mp4")) && l[0].preview.is_some() && l[1].what == What::Scene);
        assert!(l[0].suits(&["wall_k_anime", "wall_k_engine"]) && !l[0].suits(&["wall_k_sea"]) && l[0].suits(&["wall_k_engine"]));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn reads_their_textures() {
        // Red and half clear, 4 x 4 with one column too many
        let p = texture(&tex(0, 4, 4, (3, 4), None, &[200, 10, 20, 128].repeat(16)), MOST).unwrap();
        assert!(texture(&tex(0, 4, 4, (3, 4), None, &[200, 10, 20, 128].repeat(16)), 63).is_none(), "no room for it");
        assert_eq!((p.w, p.h, &p.data[..4], p.data.len()), (3, 4, &[20, 10, 200, 128][..], 48));
        // One value repeated: a literal of four bytes, then a copy of itself
        let packed = [vec![0x4F, 1, 2, 3, 4, 4, 0, 41, 0x00], vec![]].concat();
        assert_eq!(unpacked(&packed, 64).unwrap(), [1, 2, 3, 4].repeat(16));
        assert_eq!(texture(&tex(0, 4, 4, (4, 4), Some(64), &packed), MOST).unwrap().data[..4], [3, 2, 1, 4]);
        for bad in [&[0x4F, 1, 2][..], &[0x14, 9, 9, 0], &[0x10, 9, 0, 0, 0], &[0xFF, 255]] { assert!(unpacked(bad, 64).is_none(), "{bad:?}"); }
        // Pure red and pure blue in one block
        let dxt = [0x00, 0xF8, 0x1F, 0x00, 0b0100_0100, 0, 0, 0];
        let p = texture(&tex(7, 4, 4, (4, 4), None, &dxt), MOST).unwrap();
        assert_eq!((&p.data[..4], &p.data[4..8]), (&[0, 0, 255, 255][..], &[255, 0, 0, 255][..]));
        let p = texture(&tex(4, 4, 4, (4, 4), None, &[&[90, 10, 0, 0, 0, 0, 0, 0][..], &dxt].concat()), MOST).unwrap();
        assert_eq!(p.data[3], 90);
        // Cut off anywhere, or with wild sizes: no picture, and no crash
        let whole = tex(4, 8, 8, (8, 8), Some(64), &packed);
        for n in 0..whole.len() { let _ = texture(&whole[..n], MOST); }
        for i in 0..whole.len() { for v in [0, 127, 255] { let mut b = whole.clone(); b[i] = v; let _ = texture(&b, MOST); } }
        assert!(texture(&tex(0, 16384, 16384, (1, 1), None, &[0; 8]), MOST).is_none() && texture(&tex(0, -1, 4, (1, 1), None, &[0; 8]), MOST).is_none());
    }
    #[test]
    fn puts_a_scene_together() {
        let d = made("scene");
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("scene.json", br#"{"general":{"orthogonalprojection":{"width":100,"height":50}},"objects":[{"image":"models/a.json","origin":"50 25 0","size":"100 50"},{"image":"models/b.json","origin":"75 40 0","size":"20 10","alpha":{"value":1}},{"image":"models/b.json","origin":"25 25 0","size":"50 50","visible":{"value":false}},{"particle":"x"}]}"#.to_vec()),
            ("models/a.json", br#"{"material":"materials/a.json"}"#.to_vec()), ("materials/a.json", br#"{"passes":[{"textures":["a"]}]}"#.to_vec()), ("materials/a.tex", tex(0, 2, 2, (2, 2), None, &[0, 90, 0, 255].repeat(4))),
            ("models/b.json", br#"{"material":"materials/b.json"}"#.to_vec()), ("materials/b.json", br#"{"passes":[{"textures":["b"],"blending":"translucent"}]}"#.to_vec()), ("materials/b.tex", tex(0, 2, 2, (2, 2), None, &[250, 0, 0, 255].repeat(4))),
        ];
        let mut b = 8i32.to_le_bytes().to_vec();
        b.extend(b"PKGV0019"); b.extend((files.len() as i32).to_le_bytes());
        let mut at = 0i32;
        for (n, f) in &files { b.extend((n.len() as i32).to_le_bytes()); b.extend(n.as_bytes()); b.extend(at.to_le_bytes()); b.extend((f.len() as i32).to_le_bytes()); at += f.len() as i32; }
        for (_, f) in &files { b.extend(f); }
        std::fs::write(d.join("scene.pkg"), &b).unwrap();
        let check = |f: &Files| { let p = scene(f, (200, 100)).unwrap(); let c = |x: usize, y: usize| p.data[(y * 200 + x) * 4..][..3].to_vec(); assert_eq!((c(10, 90), c(150, 20), c(50, 50)), (vec![0, 90, 0], vec![0, 0, 250], vec![0, 90, 0])); };
        check(&Files::open(&d).unwrap());
        // The same, not packed
        std::fs::remove_file(d.join("scene.pkg")).unwrap();
        for (n, f) in &files { let p = d.join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, f).unwrap(); }
        check(&Files::open(&d).unwrap());
        assert!(Files::open(&d).unwrap().get(r"..\x").is_none() && Files::open(&d).unwrap().get(r"C:\Windows\win.ini").is_none());
        for n in (0..b.len()).step_by(7) { std::fs::write(d.join("scene.pkg"), &b[..n]).unwrap(); if let Some(f) = Files::open(&d) { let _ = scene(&f, (40, 20)); } }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Read only, and prints no names
    #[test]
    #[ignore = "looks at Wallpaper Engine on this PC"]
    fn what_is_on_this_pc() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        for l in libraries() { for i in [r"steamapps\workshop\content\431960", r"steamapps\common\wallpaper_engine\projects\myprojects"].iter().flat_map(|p| read(&l.join(p))) { let t = std::time::Instant::now(); let p = i.picture((1920, 1080)); println!("{}: picture {:?}, {:.1} s", if i.what == What::Scene { "scene" } else { "video" }, p.map(|p| (p.w, p.h, p.data.chunks_exact(4).filter(|c| c[..3].iter().any(|v| *v > 24)).count() * 100 / (p.w * p.h) as usize)), t.elapsed().as_secs_f32()); } }
    }
}
