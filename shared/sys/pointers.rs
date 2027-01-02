//! Mouse pointers for all of Windows, drawn here and written as files Windows can read. The ones that were set before are noted and come back when somebody chooses "Yours", and when the program is removed.
use super::reg::{self, Raw, Root};
use crate::ui::draw::*;
use std::{collections::BTreeMap, path::{Path, PathBuf}};
use windows::Win32::UI::WindowsAndMessaging::*;

const KEY: &str = r"Control Panel\Cursors";
/// Raise it when a drawing changes
const EDITION: u32 = 3;
const SIZES: [i32; 5] = [32, 48, 64, 96, 128];
const TURNS: usize = 12;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Arrow, Help, Busy, Wait, Cross, Text, Pen, No, UpDown, Sides, Fall, Rise, All, Up, Hand, Pin, Person }
/// Name in the registry, what it shows, and the point that counts in a field of 32
const POINTERS: [(&str, Kind, (f32, f32)); 17] = [
    ("Arrow", Kind::Arrow, (4.0, 3.0)), ("Help", Kind::Help, (4.0, 3.0)), ("AppStarting", Kind::Busy, (4.0, 3.0)), ("Wait", Kind::Wait, (16.0, 16.0)), ("Crosshair", Kind::Cross, (16.0, 16.0)), ("IBeam", Kind::Text, (16.0, 16.0)), ("NWPen", Kind::Pen, (4.0, 28.0)), ("No", Kind::No, (16.0, 16.0)),
    ("SizeNS", Kind::UpDown, (16.0, 16.0)), ("SizeWE", Kind::Sides, (16.0, 16.0)), ("SizeNWSE", Kind::Fall, (16.0, 16.0)), ("SizeNESW", Kind::Rise, (16.0, 16.0)), ("SizeAll", Kind::All, (16.0, 16.0)), ("UpArrow", Kind::Up, (16.0, 4.0)), ("Hand", Kind::Hand, (12.0, 3.0)), ("Pin", Kind::Pin, (4.0, 3.0)), ("Person", Kind::Person, (4.0, 3.0)),
];
/// What was set before: every value, or that there was none
pub type Before = BTreeMap<String, Option<Raw>>;

/// What can be chosen, with its name. Those of the second group have their point in the middle.
pub const ARROWS: [(&str, &str); 4] = [("arrow", "Arrow"), ("modern", "Modern arrow"), ("hollow", "Hollow arrow"), ("triangle", "Triangle")];
pub const MIDDLES: [(&str, &str); 9] = [("plus", "Plus"), ("cross", "Crosshair"), ("crossdot", "Crosshair, dot"), ("dot", "Dot"), ("ring", "Ring"), ("target", "Ring and dot"), ("corners", "Corners"), ("x", "X"), ("diamond", "Diamond")];
#[derive(Clone, PartialEq, Debug)]
pub struct Look { pub shape: String, pub ink: Color, /** So that it can be seen on every ground */ pub edge: bool, pub size: String }
impl Look {
    pub fn chosen() -> Look {
        let c = crate::config::cfg();
        let hex = match c.get("pointer_ink") { "accent" => c.get("accent"), h => h };
        Look { shape: c.get("pointers").into(), ink: Color(u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xFFFFFF) & 0xFFFFFF, 1.0), edge: c.on("pointer_edge"), size: c.get("pointer_size").into() }
    }
    fn key(&self) -> String { format!("{}-{:06X}{}{}-{EDITION}", self.shape, self.ink.0, if self.edge { "" } else { "-bare" }, if self.size == "small" { "-small" } else { "" }) }
    fn middle(&self) -> bool { MIDDLES.iter().any(|m| m.0 == self.shape) }
    /// Ink and edge
    fn inks(&self) -> (Color, Color) { (self.ink, if self.edge { crate::ui::themes::ink_on(self.ink) } else { Color(0, 0.0) }) }
    /// Part of the field that is used. The rest stays empty at the right and below.
    fn part(&self) -> f32 { if self.size == "small" { 0.7 } else { 1.0 } }
    /// How large Windows shows them. `None`: as it is set in Windows
    fn base(&self) -> Option<u32> { match self.size.as_str() { "large" => Some(48), "huge" => Some(64), _ => None } }
    fn hot(&self, k: Kind, hot: (f32, f32)) -> (f32, f32) { let (x, y) = if self.middle() && k.tip() { (16.0, 16.0) } else { hot }; (x * self.part(), y * self.part()) }
}
impl Kind { /** Shows the pointer itself, alone or with a sign */ fn tip(self) -> bool { matches!(self, Kind::Arrow | Kind::Help | Kind::Busy | Kind::Hand | Kind::Pin | Kind::Person) } }
const SPOT: Color = Color(0x8A8A90, 1.0);
/// In a field of 32 by 32. `turn`: 0 to 1, only for those that move.
fn drawing(c: &Canvas, k: Kind, look: &Look, turn: f32) {
    let (ink, edge) = look.inks();
    // First everything a little larger in the colour of the edge, then the same in the ink
    let both = |f: &dyn Fn(Color, f32)| { f(edge, 1.5); f(ink, 0.0); };
    let line = |p: &[(f32, f32)], thick: f32, i: Color, more: f32| c.poly(p, false, i, Some(thick + 2.0 * more));
    let full = |p: &[(f32, f32)], i: Color, more: f32| { c.poly(p, true, i, None); c.poly(p, true, i, Some(1.6 + 2.0 * more)); };
    let round = |r: f32, t: Option<f32>, i: Color, more: f32| match t { Some(t) => c.oval(rect(16.0 - r, 16.0 - r, 2.0 * r, 2.0 * r), i, Some(t + 2.0 * more)), None => { let r = r + more; c.oval(rect(16.0 - r, 16.0 - r, 2.0 * r, 2.0 * r), i, None) } };
    let hair = |i: Color, m: f32| for (a, b) in [((16.0, 5.0), (16.0, 12.6)), ((16.0, 19.4), (16.0, 27.0)), ((5.0, 16.0), (12.6, 16.0)), ((19.4, 16.0), (27.0, 16.0))] { line(&[a, b], 1.8, i, m); };
    let arrow = || both(&|i, m| match look.shape.as_str() {
        "modern" => full(&[(4.9, 4.2), (10.6, 23.6), (13.6, 15.4), (21.8, 12.4)], i, m),
        "hollow" => line(&[(4.9, 4.4), (4.9, 22.4), (9.9, 17.9), (17.6, 17.9), (4.9, 4.4), (4.9, 9.0)], 1.7, i, m),
        "triangle" => full(&[(4.9, 4.2), (7.4, 20.6), (20.2, 10.8)], i, m),
        "plus" => for l in [[(16.0, 7.6), (16.0, 24.4)], [(7.6, 16.0), (24.4, 16.0)]] { line(&l, 2.4, i, m); },
        "cross" => hair(i, m),
        "crossdot" => { hair(i, m); round(1.5, None, i, m); }
        "dot" => round(4.2, None, i, m),
        "ring" => round(6.4, Some(2.2), i, m),
        "target" => { round(7.6, Some(1.9), i, m); round(1.9, None, i, m); }
        "corners" => { for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { let p = |a: f32, b: f32| (16.0 + x * a, 16.0 + y * b); line(&[p(3.6, 8.0), p(8.0, 8.0), p(8.0, 3.6)], 2.0, i, m); } round(1.5, None, i, m); }
        "x" => for l in [[(10.0, 10.0), (22.0, 22.0)], [(22.0, 10.0), (10.0, 22.0)]] { line(&l, 2.4, i, m); },
        "diamond" => line(&[(16.0, 8.0), (24.0, 16.0), (16.0, 24.0), (8.0, 16.0), (16.0, 8.0), (20.0, 12.0)], 2.0, i, m),
        _ => full(&[(4.9, 4.2), (4.9, 22.6), (9.9, 18.0), (17.8, 18.0)], i, m),
    });
    let ring = |x: f32, y: f32, r: f32, t: f32| {
        c.oval(rect(x - r, y - r, 2.0 * r, 2.0 * r), edge, Some(t + 3.0));
        c.oval(rect(x - r, y - r, 2.0 * r, 2.0 * r), ink, Some(t));
        let p: Vec<(f32, f32)> = (0..=14).map(|n| { let a = (turn + n as f32 / 14.0 * 0.3) * std::f32::consts::TAU; (x + a.sin() * r, y - a.cos() * r) }).collect();
        c.poly(&p, false, SPOT, Some(t));
    };
    let badge = |s: &dyn Fn()| { c.oval(rect(15.4, 15.4, 14.2, 14.2), edge, None); c.oval(rect(16.6, 16.6, 11.8, 11.8), SPOT, None); s(); };
    // Two heads and a line between them, turned
    let ends = |a: f32| { let (s, o) = a.sin_cos(); let p = |x: f32, y: f32| (16.0 + x * o - y * s, 16.0 + x * s + y * o); both(&|i, m| { line(&[p(-7.0, 0.0), p(7.0, 0.0)], 2.2, i, m); for d in [-1.0f32, 1.0] { full(&[p(d * 11.6, 0.0), p(d * 6.8, -4.2), p(d * 6.8, 4.2)], i, m); } }); };
    let q = std::f32::consts::FRAC_PI_4;
    let white = Color(0xFFFFFF, 1.0);
    match k {
        Kind::Arrow => arrow(),
        Kind::Help => { arrow(); badge(&|| { c.poly(&[(20.6, 20.9), (20.9, 19.7), (22.5, 19.1), (24.1, 19.8), (24.3, 21.2), (22.6, 22.7), (22.5, 23.6)], false, white, Some(1.4)); c.oval(rect(21.7, 24.9, 1.6, 1.6), white, None); }); }
        Kind::Busy => { arrow(); ring(22.5, 22.5, 5.0, 2.4); }
        // Clean ones stay as they are over a link
        Kind::Hand if look.middle() => arrow(),
        Kind::Wait => ring(16.0, 16.0, 9.0, 3.4),
        Kind::Cross => both(&|i, m| for (a, b) in [((16.0, 3.5), (16.0, 13.0)), ((16.0, 19.0), (16.0, 28.5)), ((3.5, 16.0), (13.0, 16.0)), ((19.0, 16.0), (28.5, 16.0))] { line(&[a, b], 1.6, i, m); }),
        Kind::Text => both(&|i, m| { line(&[(16.0, 7.0), (16.0, 25.0)], 1.8, i, m); for y in [6.2f32, 25.8] { line(&[(12.4, y), (19.6, y)], 1.8, i, m); } }),
        Kind::Pen => { both(&|i, m| full(&[(4.8, 27.2), (6.8, 20.2), (21.6, 5.4), (26.6, 10.4), (11.8, 25.2)], i, m)); c.poly(&[(4.8, 27.2), (5.9, 23.4), (8.6, 26.1)], true, SPOT, None); }
        Kind::No => { c.oval(rect(6.0, 6.0, 20.0, 20.0), edge, Some(6.4)); line(&[(9.4, 9.4), (22.6, 22.6)], 6.4, edge, 0.0); c.oval(rect(6.0, 6.0, 20.0, 20.0), SPOT, Some(3.4)); line(&[(9.4, 9.4), (22.6, 22.6)], 3.4, SPOT, 0.0); }
        Kind::UpDown => ends(2.0 * q), Kind::Sides => ends(0.0), Kind::Fall => ends(q), Kind::Rise => ends(-q),
        Kind::All => both(&|i, m| { for (dx, dy) in [(1.0f32, 0.0f32), (0.0, 1.0)] { line(&[(16.0 - 8.0 * dx, 16.0 - 8.0 * dy), (16.0 + 8.0 * dx, 16.0 + 8.0 * dy)], 2.0, i, m); } for (x, y) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { full(&[(16.0 + 12.4 * x, 16.0 + 12.4 * y), (16.0 + 8.6 * x + 3.2 * y, 16.0 + 8.6 * y + 3.2 * x), (16.0 + 8.6 * x - 3.2 * y, 16.0 + 8.6 * y - 3.2 * x)], i, m); } }),
        Kind::Up => both(&|i, m| { line(&[(16.0, 10.0), (16.0, 27.0)], 2.6, i, m); full(&[(16.0, 5.2), (10.8, 12.4), (21.2, 12.4)], i, m); }),
        Kind::Hand => {
            // Fingers as thick lines, and the palm they grow from
            both(&|i, m| { for (a, b) in [((12.0, 5.2), (12.0, 17.0)), ((15.9, 12.0), (15.9, 18.0)), ((19.5, 13.0), (19.5, 18.0)), ((22.8, 14.6), (22.8, 20.0)), ((7.4, 17.4), (12.4, 23.0))] { line(&[a, b], 3.4, i, m); } full(&[(11.2, 17.6), (23.7, 17.6), (23.4, 23.4), (21.4, 27.4), (13.6, 27.4), (10.4, 23.4)], i, m); });
            for x in [13.95f32, 17.7, 21.15] { line(&[(x, 14.6), (x, 18.6)], 0.8, edge, 0.0); }
        }
        Kind::Pin => { arrow(); badge(&|| { c.poly(&[(22.5, 26.6), (19.8, 21.9), (20.4, 19.8), (22.5, 18.9), (24.6, 19.8), (25.2, 21.9)], true, white, None); c.oval(rect(21.5, 20.5, 2.0, 2.0), SPOT, None); }); }
        Kind::Person => { arrow(); badge(&|| { c.oval(rect(20.7, 18.4, 3.6, 3.6), white, None); c.poly(&[(19.3, 26.2), (19.9, 23.8), (22.5, 22.8), (25.1, 23.8), (25.7, 26.2)], true, white, None); }); }
    }
}
/// Colours multiplied with their opacity, back to those without
fn loosen(v: u32) -> u32 { match v >> 24 { 0 => 0, 255 => v, a => { let c = |s: u32| ((v >> s & 255) * 255 + a / 2) / a; a << 24 | c(16).min(255) << 16 | c(8).min(255) << 8 | c(0).min(255) } } }
/// Pixels with colours that are not multiplied, as files want them
fn picture(s: &mut Surface, k: Kind, look: &Look, n: i32, turn: f32) -> Vec<u32> {
    s.size(n, n);
    s.draw(n as f32 / 32.0 * look.part(), |c| drawing(c, k, look, turn));
    s.dots().iter().map(|v| loosen(*v)).collect()
}
/// A file with one picture for each size
fn cur(l: &[(i32, Vec<u32>)], hot: (f32, f32)) -> Vec<u8> {
    let mut b: Vec<u8> = [0u16, 2, l.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut at = 6 + 16 * l.len() as u32;
    let row = |n: i32| (n as u32).div_ceil(32) * 4;
    for (n, _) in l {
        let long = 40 + (n * n * 4) as u32 + row(*n) * *n as u32;
        b.extend([*n as u8, *n as u8, 0, 0]);
        for v in [hot.0, hot.1] { b.extend(((v * *n as f32 / 32.0) as u16).to_le_bytes()); }
        b.extend(long.to_le_bytes());
        b.extend(at.to_le_bytes());
        at += long;
    }
    for (n, px) in l {
        // Twice as high: below the picture lies a mask from the time before opacity
        for v in [40u32, *n as u32, *n as u32 * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { b.extend(v.to_le_bytes()); }
        for l in px.chunks_exact(*n as usize).rev() { for p in l { b.extend(p.to_le_bytes()); } }
        for l in px.chunks_exact(*n as usize).rev() { let mut m = vec![0u8; row(*n) as usize]; for (x, p) in l.iter().enumerate() { if p >> 24 == 0 { m[x / 8] |= 128 >> (x % 8); } } b.extend(m); }
    }
    b
}
/// Several of them one after the other, `each` in sixtieths of a second
fn ani(l: &[Vec<u8>], each: u32) -> Vec<u8> {
    let mut f = b"fram".to_vec();
    for c in l { f.extend(b"icon"); f.extend((c.len() as u32).to_le_bytes()); f.extend(c); if !c.len().is_multiple_of(2) { f.push(0); } }
    let mut b = b"ACONanih".to_vec();
    b.extend(36u32.to_le_bytes());
    for v in [36, l.len() as u32, l.len() as u32, 0, 0, 32, 1, each, 1] { b.extend(v.to_le_bytes()); }
    b.extend(b"LIST"); b.extend((f.len() as u32).to_le_bytes()); b.extend(f);
    let mut all = b"RIFF".to_vec();
    all.extend((b.len() as u32).to_le_bytes()); all.extend(b);
    all
}
fn write(d: &Path, look: &Look) -> std::io::Result<()> {
    std::fs::create_dir_all(d)?;
    let mut s = Surface::default();
    for (name, k, hot) in POINTERS {
        let moves = matches!(k, Kind::Busy | Kind::Wait);
        // Windows refuses those that move when a picture of 128 is in them
        let sizes = if moves { &SIZES[..4] } else { &SIZES[..] };
        let mut one = |turn: f32| cur(&sizes.iter().map(|n| (*n, picture(&mut s, k, look, *n, turn))).collect::<Vec<_>>(), look.hot(k, hot));
        if moves { let l: Vec<Vec<u8>> = (0..TURNS).map(|n| one(n as f32 / TURNS as f32)).collect(); std::fs::write(d.join(format!("{name}.ani")), ani(&l, 5))?; } else { std::fs::write(d.join(format!("{name}.cur")), one(0.0))?; }
    }
    // Last, so that a set that was cut short is drawn again
    std::fs::write(d.join("done"), "")
}
fn home() -> PathBuf { crate::config::home().join("pointers") }
/// The user's own file, as it is used
fn own() -> Option<PathBuf> { ["own.cur", "own.ani"].iter().map(|n| home().join(n)).find(|p| p.is_file()) }
/// Takes a file of the user: a pointer of Windows as it is, a picture is made into one
pub fn take(from: &Path) -> Result<(), String> {
    let end = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (name, bytes) = if matches!(end.as_str(), "cur" | "ani") {
        let b = std::fs::read(from).map_err(|e| e.to_string())?;
        let is = |h: windows::core::Result<windows::Win32::Foundation::HANDLE>| h.map(|h| unsafe { let _ = DestroyCursor(HCURSOR(h.0)); }).is_ok();
        if b.len() > 8 << 20 || !is(unsafe { LoadImageW(None, &windows::core::HSTRING::from(from), IMAGE_CURSOR, 0, 0, LR_LOADFROMFILE) }) { return Err("Windows cannot read this pointer".into()); }
        (format!("own.{end}"), b)
    } else { ("own.cur".into(), made_from(from)?) };
    std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
    if let Some(old) = own() { let _ = std::fs::remove_file(old); }
    std::fs::write(home().join(name), bytes).map_err(|e| e.to_string())
}
/// A picture in each size. Its point is in the middle if it looks the same from all sides, such as a cross, and else at its upper left.
fn made_from(p: &Path) -> Result<Vec<u8>, String> {
    let f = crate::viewer::picture::read_for(p, Some((512, 512)), &|| true)?.film.into_iter().next().ok_or("This picture is empty")?.0;
    let mut l = vec![];
    for n in SIZES {
        let k = n as f32 / f.w.max(f.h) as f32;
        let (w, h) = (((f.w as f32 * k) as u32).clamp(1, n as u32), ((f.h as f32 * k) as u32).clamp(1, n as u32));
        let s = crate::viewer::picture::smaller((f.w, f.h, &f.data), w, h).ok_or("This picture could not be made smaller")?;
        let mut px = vec![0u32; (n * n) as usize];
        for (y, row) in s.data.chunks_exact(w as usize * 4).enumerate() { for (x, p) in row.as_chunks::<4>().0.iter().enumerate() { px[y * n as usize + x] = loosen(u32::from_le_bytes(*p)); } }
        l.push((n, px));
    }
    let (n, px) = &l[1];
    if px.iter().all(|v| v >> 24 < 40) { return Err("There is nothing to see in this picture".into()); }
    let solid = |x: i32, y: i32| px[(y * n + x) as usize] >> 24 >= 40;
    let all = || (0..n * n).map(|i| (i % n, i / n));
    let same = all().filter(|(x, y)| solid(*x, *y) == solid(n - 1 - x, *y) && solid(*x, *y) == solid(*x, n - 1 - y)).count() as f32 / (n * n) as f32;
    let hot = if same > 0.92 { (n / 2, n / 2) } else { all().filter(|(x, y)| solid(*x, *y)).min_by_key(|(x, y)| x + y).unwrap_or((0, 0)) };
    let to = |v: i32| v as f32 * 32.0 / *n as f32;
    Ok(cur(&l, (to(hot.0), to(hot.1))))
}
/// For the pages: draws one of them into `r`
pub fn sample(c: &Canvas, look: &Look, which: usize, r: Rect) { c.placed(r.x, r.y, r.w / 32.0 * look.part(), || drawing(c, POINTERS[which].1, look, 0.1)); }
/// Those that people see most, for `sample`, with a word for each
pub const OFTEN: [(usize, &str); 7] = [(0, "Normal"), (14, "Link"), (5, "Text"), (2, "Busy"), (9, "Size"), (12, "Move"), (7, "Not here")];
/// Windows reads them again
fn tell() { unsafe { let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE); } }
/// Windows' own setting for the size, 32 is the smallest. The number has no name in its headers.
fn large(n: u32) { unsafe { let _ = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x2029), 0, Some(n as usize as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); } }
const SIZE: &str = "CursorBaseSize";

/// Ours are in use now
pub fn worn() -> bool { reg::string(Root::User, KEY, "Arrow").is_some_and(|s| s.to_lowercase().starts_with(&home().to_string_lossy().to_lowercase())) }
/// Blocks. `keep` writes down what was set before, before anything is touched.
pub fn set(look: &Look, before: &mut Option<Before>, keep: impl Fn(&Option<Before>) -> bool) {
    let own = if look.shape == "file" { own() } else { None };
    if own.is_none() && !ARROWS.iter().chain(&MIDDLES).any(|s| s.0 == look.shape) { return back(before, keep); }
    // The others that go with an own file
    let look = if own.is_some() { &Look { shape: "arrow".into(), ..look.clone() } } else { look };
    let d = home().join(look.key());
    if !d.join("done").exists() && let Err(e) = write(&d, look) { return crate::log(&format!("pointers: {e}")); }
    let file = |name: &str, k: Kind| match &own { Some(p) if name == "Arrow" => p.clone(), _ => d.join(format!("{name}.{}", if matches!(k, Kind::Busy | Kind::Wait) { "ani" } else { "cur" })) }.to_string_lossy().to_string();
    let now = || reg::dword(Root::User, KEY, SIZE);
    let mut b = before.clone().unwrap_or_default();
    let had = b.len();
    // Older versions did not note the size
    for n in POINTERS.iter().map(|p| p.0).chain(["", "Scheme Source", SIZE]) { if !b.contains_key(n) && (had == 0 || n == SIZE) { b.insert(n.into(), reg::read(Root::User, KEY, n)); } }
    let was = b.get(SIZE).cloned().flatten().and_then(|r| r.as_dword()).unwrap_or(32);
    if b.len() > had { let old = before.replace(b); if !keep(before) { *before = old; return; } }
    let base = look.base().unwrap_or(was);
    if now().unwrap_or(32) != base { let _ = reg::write(Root::User, KEY, SIZE, &Raw::dword(base)); large(base); }
    // The own file can have another content under the same name
    if own.is_none() && POINTERS.iter().all(|p| reg::string(Root::User, KEY, p.0).is_some_and(|s| s.eq_ignore_ascii_case(&file(p.0, p.1)))) { return tell(); }
    for (name, k, _) in POINTERS { let _ = reg::write(Root::User, KEY, name, &Raw::text(&file(name, k))); }
    let _ = reg::write(Root::User, KEY, "", &Raw::text("Hyper-Suite"));
    let _ = reg::write(Root::User, KEY, "Scheme Source", &Raw::dword(0));
    tell();
    // Sets that were tried
    for e in std::fs::read_dir(home()).into_iter().flatten().flatten() { if e.path().is_dir() && e.path() != d { let _ = std::fs::remove_dir_all(e.path()); } }
}
pub fn back(before: &mut Option<Before>, keep: impl Fn(&Option<Before>) -> bool) {
    let Some(old) = before.take() else { return };
    // Somebody has chosen other ones since: they stay
    if worn() {
        for (n, v) in &old { let _ = match v { Some(r) => reg::write(Root::User, KEY, n, r).map(|_| ()), None => reg::remove(Root::User, KEY, n) }; }
        if let Some(v) = old.get(SIZE) { large(v.as_ref().and_then(|r| r.as_dword()).unwrap_or(32)); if v.is_none() { let _ = reg::remove(Root::User, KEY, SIZE); } }
        tell();
    }
    keep(before);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{Win32::Graphics::Gdi::*, core::HSTRING};
    /// Windows itself reads the files that are written. Nothing is set.
    #[test]
    fn windows_reads_them() {
        let d = std::env::temp_dir().join(format!("hyper-pointers-{}", std::process::id()));
        let t = std::time::Instant::now();
        let look = Look { shape: "plus".into(), ink: Color(0xFFFFFF, 1.0), edge: true, size: "small".into() };
        write(&d, &look).unwrap();
        assert_eq!((look.hot(Kind::Arrow, (4.0, 3.0)), look.hot(Kind::Pen, (4.0, 28.0))), ((11.2, 11.2), (2.8, 19.6)));
        println!("written in {:?}, {} KB", t.elapsed(), std::fs::read_dir(&d).unwrap().flatten().map(|f| f.metadata().unwrap().len()).sum::<u64>() / 1024);
        for (name, k, hot) in POINTERS {
            let hot = look.hot(k, hot);
            let f = d.join(format!("{name}.{}", if matches!(k, Kind::Busy | Kind::Wait) { "ani" } else { "cur" }));
            for n in [32, 48, 96] {
                unsafe {
                    let h = LoadImageW(None, &HSTRING::from(f.as_path()), IMAGE_CURSOR, n, n, LR_LOADFROMFILE).unwrap_or_else(|e| panic!("{name} {n}: {e}"));
                    let mut i = ICONINFO::default();
                    GetIconInfo(HICON(h.0), &mut i).unwrap();
                    let mut b = BITMAP::default();
                    GetObjectW(i.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
                    assert_eq!((b.bmWidth, b.bmHeight, i.xHotspot, i.yHotspot, i.fIcon.as_bool()), (n, n, (hot.0 * n as f32 / 32.0) as u32, (hot.1 * n as f32 / 32.0) as u32, false), "{name}");
                    let _ = DeleteObject(i.hbmColor.into());
                    let _ = DeleteObject(i.hbmMask.into());
                    let _ = DestroyCursor(HCURSOR(h.0));
                }
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn each_one_can_be_seen() {
        let mut s = Surface::default();
        for (shape, _) in ARROWS.into_iter().chain(MIDDLES) { for (name, k, hot) in POINTERS { for n in SIZES {
            let look = Look { shape: shape.into(), ink: Color(if n == 48 { 0x101012 } else { 0xFFFFFF }, 1.0), edge: true, size: String::new() };
            let (name, hot) = (format!("{shape} {name}"), look.hot(k, hot));
            let p = picture(&mut s, k, &look, n, 0.0);
            let there = p.iter().filter(|v| *v >> 24 > 200).count();
            assert!(there > (n * n / 40) as usize && there < (n * n * 2 / 3) as usize, "{name} {n}: {there}");
            // Nothing is cut off at the edge
            assert!(p.iter().enumerate().all(|(i, v)| { let (x, y) = (i as i32 % n, i as i32 / n); v >> 24 < 200 || x > 0 && y > 0 && x < n - 1 && y < n - 1 }), "{name} {n}");
            if !matches!(k, Kind::Cross | Kind::Wait | Kind::No) && !(k.tip() && matches!(shape, "ring" | "diamond")) { let r = n / 8; let (x, y) = ((hot.0 * n as f32 / 32.0) as i32, (hot.1 * n as f32 / 32.0) as i32); assert!((-r..=r).any(|b| (-r..=r).any(|a| p.get(((y + b) * n + x + a).max(0) as usize).is_some_and(|v| v >> 24 > 100))), "{name} {n}: nothing at its point"); }
        } } }
    }
    #[test]
    #[ignore = "only draws"]
    fn look() {
        let mut s = Surface::default();
        let all: Vec<&str> = ARROWS.iter().chain(&MIDDLES).map(|x| x.0).collect();
        let high = all.len() as i32 * 56;
        s.size(2 * 17 * 52, high);
        s.draw(1.0, |c| {
            c.fill(rect(0.0, 0.0, 884.0, high as f32), Color(0xE8E8EA, 1.0));
            c.fill(rect(884.0, 0.0, 884.0, high as f32), Color(0x26262A, 1.0));
            for (row, shape) in all.iter().enumerate() { for side in 0..2 { for n in 0..17 {
                let look = Look { shape: shape.to_string(), ink: Color([0xFFFFFF, 0x101012, 0xFF3B30, 0x30D158][row % 4], 1.0), edge: true, size: String::new() };
                sample(c, &look, n, rect(2.0 + (side * 17 + n) as f32 * 52.0, 4.0 + row as f32 * 56.0, 48.0, 48.0));
            } } }
        });
        s.save("pointers.bmp");
    }
    /// A picture of the user becomes a pointer: an arrow points with its tip, a cross with its middle
    #[test]
    fn pictures_become_pointers() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let d = std::env::temp_dir().join(format!("hyper-own-pointer-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let paint = |name: &str, on: &dyn Fn(u32, u32) -> bool| { let px: Vec<u8> = (0..96 * 96).flat_map(|i| if on(i % 96, i / 96) { [255u8, 255, 255, 255] } else { [0; 4] }).collect(); let p = d.join(name); crate::viewer::picture::save((96, 96, &px), &p).unwrap(); p };
        let hot = |p: &Path| { let b = made_from(p).unwrap(); let f = d.join("x.cur"); std::fs::write(&f, b).unwrap(); unsafe { let h = LoadImageW(None, &HSTRING::from(f.as_path()), IMAGE_CURSOR, 48, 48, LR_LOADFROMFILE).unwrap(); let mut i = ICONINFO::default(); GetIconInfo(HICON(h.0), &mut i).unwrap(); let _ = DeleteObject(i.hbmColor.into()); let _ = DeleteObject(i.hbmMask.into()); let _ = DestroyCursor(HCURSOR(h.0)); (i.xHotspot, i.yHotspot) } };
        assert_eq!(hot(&paint("cross.png", &|x, y| (44..52).contains(&x) || (44..52).contains(&y))), (24, 24));
        let (x, y) = hot(&paint("arrow.png", &|x, y| x >= 8 && y >= 8 && x + y < 70));
        assert!((3..=5).contains(&x) && (3..=5).contains(&y), "{x} {y}");
        assert!(made_from(&paint("none.png", &|_, _| false)).is_err() && made_from(&d.join("gone.png")).is_err() && take(&d.join("gone.cur")).is_err());
        std::fs::write(d.join("no.cur"), b"no pointer").unwrap();
        assert!(take(&d.join("no.cur")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
