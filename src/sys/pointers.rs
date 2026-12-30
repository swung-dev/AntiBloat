//! Own mouse pointers, drawn here and written as files Windows can read. The ones that were set before come back when AntiBloat ends.
use super::reg::{self, Raw, Root};
use crate::ui::draw::*;
use std::{collections::BTreeMap, path::{Path, PathBuf}};
use windows::Win32::UI::WindowsAndMessaging::*;

const KEY: &str = r"Control Panel\Cursors";
/// Raise it when a drawing changes
const EDITION: u32 = 1;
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

/// Ink and edge
fn inks(style: &str) -> (Color, Color) { let (b, w) = (Color(0x101012, 1.0), Color(0xFFFFFF, 1.0)); if style == "black" { (b, w) } else { (w, b) } }
const ORANGE: Color = Color(0xFF6B1A, 1.0);
/// In a field of 32 by 32. `turn`: 0 to 1, only for those that move.
fn drawing(c: &Canvas, k: Kind, (ink, edge): (Color, Color), turn: f32) {
    // First everything a little larger in the colour of the edge, then the same in the ink
    let both = |f: &dyn Fn(Color, f32)| { f(edge, 1.5); f(ink, 0.0); };
    let line = |p: &[(f32, f32)], thick: f32, i: Color, more: f32| c.poly(p, false, i, Some(thick + 2.0 * more));
    let full = |p: &[(f32, f32)], i: Color, more: f32| { c.poly(p, true, i, None); c.poly(p, true, i, Some(1.6 + 2.0 * more)); };
    let arrow = || both(&|i, m| full(&[(4.9, 4.2), (4.9, 22.6), (9.9, 18.0), (17.8, 18.0)], i, m));
    let ring = |x: f32, y: f32, r: f32, t: f32| {
        c.oval(rect(x - r, y - r, 2.0 * r, 2.0 * r), edge, Some(t + 3.0));
        c.oval(rect(x - r, y - r, 2.0 * r, 2.0 * r), ink, Some(t));
        let p: Vec<(f32, f32)> = (0..=14).map(|n| { let a = (turn + n as f32 / 14.0 * 0.3) * std::f32::consts::TAU; (x + a.sin() * r, y - a.cos() * r) }).collect();
        c.poly(&p, false, ORANGE, Some(t));
    };
    let badge = |s: &dyn Fn()| { c.oval(rect(15.4, 15.4, 14.2, 14.2), edge, None); c.oval(rect(16.6, 16.6, 11.8, 11.8), ORANGE, None); s(); };
    // Two heads and a line between them, turned
    let ends = |a: f32| { let (s, o) = a.sin_cos(); let p = |x: f32, y: f32| (16.0 + x * o - y * s, 16.0 + x * s + y * o); both(&|i, m| { line(&[p(-7.0, 0.0), p(7.0, 0.0)], 2.2, i, m); for d in [-1.0f32, 1.0] { full(&[p(d * 11.6, 0.0), p(d * 6.8, -4.2), p(d * 6.8, 4.2)], i, m); } }); };
    let q = std::f32::consts::FRAC_PI_4;
    let white = Color(0xFFFFFF, 1.0);
    match k {
        Kind::Arrow => arrow(),
        Kind::Help => { arrow(); badge(&|| { c.poly(&[(20.6, 20.9), (20.9, 19.7), (22.5, 19.1), (24.1, 19.8), (24.3, 21.2), (22.6, 22.7), (22.5, 23.6)], false, white, Some(1.4)); c.oval(rect(21.7, 24.9, 1.6, 1.6), white, None); }); }
        Kind::Busy => { arrow(); ring(22.5, 22.5, 5.0, 2.4); }
        Kind::Wait => ring(16.0, 16.0, 9.0, 3.4),
        Kind::Cross => both(&|i, m| for (a, b) in [((16.0, 3.5), (16.0, 13.0)), ((16.0, 19.0), (16.0, 28.5)), ((3.5, 16.0), (13.0, 16.0)), ((19.0, 16.0), (28.5, 16.0))] { line(&[a, b], 1.6, i, m); }),
        Kind::Text => both(&|i, m| { line(&[(16.0, 7.0), (16.0, 25.0)], 1.8, i, m); for y in [6.2f32, 25.8] { line(&[(12.4, y), (19.6, y)], 1.8, i, m); } }),
        Kind::Pen => { both(&|i, m| full(&[(4.8, 27.2), (6.8, 20.2), (21.6, 5.4), (26.6, 10.4), (11.8, 25.2)], i, m)); c.poly(&[(4.8, 27.2), (5.9, 23.4), (8.6, 26.1)], true, ORANGE, None); }
        Kind::No => { c.oval(rect(6.0, 6.0, 20.0, 20.0), edge, Some(6.4)); line(&[(9.4, 9.4), (22.6, 22.6)], 6.4, edge, 0.0); c.oval(rect(6.0, 6.0, 20.0, 20.0), ORANGE, Some(3.4)); line(&[(9.4, 9.4), (22.6, 22.6)], 3.4, ORANGE, 0.0); }
        Kind::UpDown => ends(2.0 * q), Kind::Sides => ends(0.0), Kind::Fall => ends(q), Kind::Rise => ends(-q),
        Kind::All => both(&|i, m| { for (dx, dy) in [(1.0f32, 0.0f32), (0.0, 1.0)] { line(&[(16.0 - 8.0 * dx, 16.0 - 8.0 * dy), (16.0 + 8.0 * dx, 16.0 + 8.0 * dy)], 2.0, i, m); } for (x, y) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { full(&[(16.0 + 12.4 * x, 16.0 + 12.4 * y), (16.0 + 8.6 * x + 3.2 * y, 16.0 + 8.6 * y + 3.2 * x), (16.0 + 8.6 * x - 3.2 * y, 16.0 + 8.6 * y - 3.2 * x)], i, m); } }),
        Kind::Up => both(&|i, m| { line(&[(16.0, 10.0), (16.0, 27.0)], 2.6, i, m); full(&[(16.0, 5.2), (10.8, 12.4), (21.2, 12.4)], i, m); }),
        Kind::Hand => {
            // Fingers as thick lines, and the palm they grow from
            both(&|i, m| { for (a, b) in [((12.0, 5.2), (12.0, 17.0)), ((15.9, 12.0), (15.9, 18.0)), ((19.5, 13.0), (19.5, 18.0)), ((22.8, 14.6), (22.8, 20.0)), ((7.4, 17.4), (12.4, 23.0))] { line(&[a, b], 3.4, i, m); } full(&[(11.2, 17.6), (23.7, 17.6), (23.4, 23.4), (21.4, 27.4), (13.6, 27.4), (10.4, 23.4)], i, m); });
            for x in [13.95f32, 17.7, 21.15] { line(&[(x, 14.6), (x, 18.6)], 0.8, edge, 0.0); }
        }
        Kind::Pin => { arrow(); badge(&|| { c.poly(&[(22.5, 26.6), (19.8, 21.9), (20.4, 19.8), (22.5, 18.9), (24.6, 19.8), (25.2, 21.9)], true, white, None); c.oval(rect(21.5, 20.5, 2.0, 2.0), ORANGE, None); }); }
        Kind::Person => { arrow(); badge(&|| { c.oval(rect(20.7, 18.4, 3.6, 3.6), white, None); c.poly(&[(19.3, 26.2), (19.9, 23.8), (22.5, 22.8), (25.1, 23.8), (25.7, 26.2)], true, white, None); }); }
    }
}
/// Colours multiplied with their opacity, back to those without
fn loosen(v: u32) -> u32 { match v >> 24 { 0 => 0, 255 => v, a => { let c = |s: u32| ((v >> s & 255) * 255 + a / 2) / a; a << 24 | c(16).min(255) << 16 | c(8).min(255) << 8 | c(0).min(255) } } }
/// Pixels with colours that are not multiplied, as files want them
fn picture(s: &mut Surface, k: Kind, i: (Color, Color), n: i32, turn: f32) -> Vec<u32> {
    s.size(n, n);
    s.draw(n as f32 / 32.0, |c| drawing(c, k, i, turn));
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
fn write(d: &Path, style: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(d)?;
    let (mut s, i) = (Surface::default(), inks(style));
    for (name, k, hot) in POINTERS {
        let moves = matches!(k, Kind::Busy | Kind::Wait);
        // Windows refuses those that move when a picture of 128 is in them
        let sizes = if moves { &SIZES[..4] } else { &SIZES[..] };
        let mut one = |turn: f32| cur(&sizes.iter().map(|n| (*n, picture(&mut s, k, i, *n, turn))).collect::<Vec<_>>(), hot);
        if moves { let l: Vec<Vec<u8>> = (0..TURNS).map(|n| one(n as f32 / TURNS as f32)).collect(); std::fs::write(d.join(format!("{name}.ani")), ani(&l, 5))?; } else { std::fs::write(d.join(format!("{name}.cur")), one(0.0))?; }
    }
    // Last, so that a set that was cut short is drawn again
    std::fs::write(d.join("done"), "")
}
fn folder(style: &str) -> PathBuf { crate::config::home().join("pointers").join(format!("{style}-{EDITION}")) }
/// Windows reads them again
fn tell() { unsafe { let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE); } }

/// `style`: "white", "black" or something else for those of Windows. Blocks. Gives whether `before` has changed, and `keep` writes it down before anything is touched.
pub fn set(style: &str, before: &mut Option<Before>, keep: impl Fn(&Option<Before>) -> bool) {
    if !matches!(style, "white" | "black") { return back(before, keep); }
    let d = folder(style);
    if !d.join("done").exists() && let Err(e) = write(&d, style) { return crate::log(&format!("pointers: {e}")); }
    let file = |name: &str, k: Kind| d.join(format!("{name}.{}", if matches!(k, Kind::Busy | Kind::Wait) { "ani" } else { "cur" })).to_string_lossy().to_string();
    if POINTERS.iter().all(|p| reg::string(Root::User, KEY, p.0).is_some_and(|s| s.eq_ignore_ascii_case(&file(p.0, p.1)))) { return; }
    if before.is_none() {
        *before = Some(POINTERS.iter().map(|p| p.0).chain(["", "Scheme Source"]).map(|n| (n.to_string(), reg::read(Root::User, KEY, n))).collect());
        if !keep(before) { *before = None; return; }
    }
    for (name, k, _) in POINTERS { let _ = reg::write(Root::User, KEY, name, &Raw::text(&file(name, k))); }
    let _ = reg::write(Root::User, KEY, "", &Raw::text("AntiBloat"));
    let _ = reg::write(Root::User, KEY, "Scheme Source", &Raw::dword(0));
    tell();
}
pub fn back(before: &mut Option<Before>, keep: impl Fn(&Option<Before>) -> bool) {
    let Some(old) = before.take() else { return };
    // Somebody has chosen other ones since: they stay
    let ours = crate::config::home().join("pointers").to_string_lossy().to_lowercase();
    if reg::string(Root::User, KEY, "Arrow").is_some_and(|s| s.to_lowercase().starts_with(&ours)) {
        for (n, v) in &old { let _ = match v { Some(r) => reg::write(Root::User, KEY, n, r).map(|_| ()), None => reg::remove(Root::User, KEY, n) }; }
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
        let d = std::env::temp_dir().join(format!("antibloat-pointers-{}", std::process::id()));
        let t = std::time::Instant::now();
        write(&d, "white").unwrap();
        println!("written in {:?}, {} KB", t.elapsed(), std::fs::read_dir(&d).unwrap().flatten().map(|f| f.metadata().unwrap().len()).sum::<u64>() / 1024);
        for (name, k, hot) in POINTERS {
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
        for style in ["white", "black"] { for (name, k, hot) in POINTERS { for n in SIZES {
            let p = picture(&mut s, k, inks(style), n, 0.0);
            let there = p.iter().filter(|v| *v >> 24 > 200).count();
            assert!(there > (n * n / 40) as usize && there < (n * n * 2 / 3) as usize, "{name} {n}: {there}");
            // Nothing is cut off at the edge
            assert!(p.iter().enumerate().all(|(i, v)| { let (x, y) = (i as i32 % n, i as i32 / n); v >> 24 < 200 || x > 0 && y > 0 && x < n - 1 && y < n - 1 }), "{name} {n}");
            if !matches!(k, Kind::Cross | Kind::Wait | Kind::No) { let r = n / 8; let (x, y) = ((hot.0 * n as f32 / 32.0) as i32, (hot.1 * n as f32 / 32.0) as i32); assert!((-r..=r).any(|b| (-r..=r).any(|a| p.get(((y + b) * n + x + a).max(0) as usize).is_some_and(|v| v >> 24 > 100))), "{name} {n}: nothing at its point"); }
        } } }
    }
    #[test]
    #[ignore = "only draws"]
    fn look() {
        let mut s = Surface::default();
        s.size(17 * 72, 4 * 72 + 40);
        let l: Vec<Image> = ["white", "black", "white", "black"].iter().flat_map(|style| POINTERS.map(|p| { let mut o = Surface::default(); o.size(64, 64); o.draw(2.0, |c| drawing(c, p.1, inks(style), 0.1)); Image::new(64, 64, o.dots().iter().flat_map(|v| v.to_le_bytes()).collect()) })).collect();
        s.draw(1.0, |c| {
            c.fill(rect(0.0, 0.0, 1300.0, 164.0), Color(0xE8E8EA, 1.0));
            c.fill(rect(0.0, 164.0, 1300.0, 200.0), Color(0x26262A, 1.0));
            for (n, i) in l.iter().enumerate() { c.image(i, rect(4.0 + (n % 17) as f32 * 72.0, 8.0 + (n / 17) as f32 * 78.0, 64.0, 64.0), 0.0, 1.0); }
        });
        s.save("pointers.bmp");
    }
}
