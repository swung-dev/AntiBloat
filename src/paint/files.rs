//! Opens and saves pictures. With layers: OpenRaster, which Krita, GIMP and MyPaint know as well, and PSD of Photoshop for reading.
use super::art::{Art, Layer, MODES, Mode, scaled};
use crate::viewer::picture;
use std::{collections::HashMap, path::Path, sync::Arc};

/// Larger ones would fill the memory
const MOST: usize = 120_000_000;
const BROKEN: &str = "This file is damaged, or a kind that is not known here";
fn ending(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// Can keep layers
pub fn layered(p: &Path) -> bool { ending(p) == "ora" }

/// Needs COM
pub fn open(p: &Path) -> Result<Art, String> {
    let b = || std::fs::read(p).map_err(|e| e.to_string());
    match ending(p).as_str() {
        "ora" => read_ora(&b()?).ok_or(BROKEN.to_string()),
        "psd" | "psb" => read_psd(&b()?).ok_or("This PSD is damaged, or has colours that are not known here (only RGB and grey)".into()),
        _ => { let (w, h, px) = picture::exact(Ok(p)).map_err(|_| if p.exists() { "Windows cannot read this picture, or it is too large" } else { "This file is not there any more" }.to_string())?; Ok(Art::new(w, h, px)) }
    }
}
/// By the ending of `p`. The old file stays until the new one is whole.
pub fn save(a: &Art, p: &Path, quality: f32) -> Result<(), String> {
    let e = ending(p);
    let b = if e == "ora" { write_ora(a)? } else {
        // JPEG and BMP know nothing that shines through
        let flat: Vec<u32>;
        let px = if matches!(e.as_str(), "jpg" | "jpeg" | "bmp") { flat = a.all.iter().map(|v| super::art::over(0xFFFF_FFFF, *v, 256, Mode::Normal)).collect(); &flat } else { &a.all };
        picture::packed((a.w, a.h, px), &e, quality).map_err(|e| e.message().to_string())?
    };
    let half = p.with_extension(format!("{e}.part"));
    std::fs::write(&half, b).and_then(|_| std::fs::rename(&half, p)).map_err(|e| { let _ = std::fs::remove_file(&half); e.to_string() })
}

fn crc(b: &[u8]) -> u32 { static T: std::sync::LazyLock<[u32; 256]> = std::sync::LazyLock::new(|| std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ c >> 1 } else { c >> 1 }))); !b.iter().fold(!0, |c, v| T[((c ^ *v as u32) & 255) as usize] ^ c >> 8) }
/// Files next to each other, not packed: PNG is packed already
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, b) in files {
        let at = out.len() as u32;
        let mut about = vec![];
        for v in [10u16, 0, 0, 0, 0x5D9E] { about.extend(v.to_le_bytes()); }
        for v in [crc(b), b.len() as u32, b.len() as u32] { about.extend(v.to_le_bytes()); }
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0, 0]);
        out.extend(b"PK\x03\x04"); out.extend(&about); out.extend(name.bytes()); out.extend(b);
        list.extend(b"PK\x01\x02\x0A\x00"); list.extend(&about); list.extend([0; 10]); list.extend(at.to_le_bytes()); list.extend(name.bytes());
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    for v in [files.len() as u16; 2] { out.extend(v.to_le_bytes()); }
    out.extend((list.len() as u32).to_le_bytes()); out.extend(at.to_le_bytes()); out.extend([0, 0]);
    out
}
/// Reads numbers one after the other. `None`: it ends too early.
struct Bytes<'a> { b: &'a [u8], at: usize }
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let s = self.b.get(self.at..self.at.checked_add(n)?)?; self.at += n; Some(s) }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn be16(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn be32(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?)) }
}
fn le(b: &[u8], at: usize, n: usize) -> Option<usize> { Some(b.get(at..at + n)?.iter().rev().fold(0, |a, v| a << 8 | *v as usize)) }
fn unzip(b: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    let end = b.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (many, mut at) = (le(b, end + 10, 2)?, le(b, end + 16, 4)?);
    let (mut l, mut all) = (HashMap::new(), 0);
    for _ in 0..many {
        if b.get(at..at + 4)? != b"PK\x01\x02" { return None; }
        let (how, long, real, n, x, c, from) = (le(b, at + 10, 2)?, le(b, at + 20, 4)?, le(b, at + 24, 4)?, le(b, at + 28, 2)?, le(b, at + 30, 2)?, le(b, at + 32, 2)?, le(b, at + 42, 4)?);
        let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + n)?).to_string();
        let data = from + 30 + le(b, from + 26, 2)? + le(b, from + 28, 2)?;
        let data = b.get(data..data + long)?;
        all += real;
        if all > MOST * 8 { return None; }
        l.insert(name, match how { 0 => data.to_vec(), 8 => inflate(data, real)?, _ => return None });
        at += 46 + n + x + c;
    }
    Some(l)
}
/// Deflate, as in ZIP and PNG. `most`: no more bytes than this.
fn inflate(b: &[u8], most: usize) -> Option<Vec<u8>> {
    struct Bits<'a> { b: &'a [u8], at: usize, have: u32, n: u32 }
    impl Bits<'_> {
        fn take(&mut self, n: u32) -> Option<u32> { while self.n < n { self.have |= (*self.b.get(self.at)? as u32) << self.n; self.at += 1; self.n += 8; } let v = self.have & ((1u64 << n) - 1) as u32; self.have = ((self.have as u64) >> n) as u32; self.n -= n; Some(v) }
    }
    /// How many codes there are of each length, and what they mean
    struct Tree { many: [u16; 16], sign: Vec<u16> }
    impl Tree {
        fn new(l: &[u8]) -> Tree { let mut many = [0u16; 16]; for v in l { many[*v as usize] += 1; } many[0] = 0; let mut at = [0u16; 16]; for n in 1..16 { at[n] = at[n - 1] + many[n - 1]; } let mut sign = vec![0; l.len()]; for (s, v) in l.iter().enumerate() { if *v > 0 { sign[at[*v as usize] as usize] = s as u16; at[*v as usize] += 1; } } Tree { many, sign } }
        fn read(&self, b: &mut Bits) -> Option<u16> { let (mut code, mut first, mut at) = (0i32, 0i32, 0i32); for n in 1..16 { code |= b.take(1)? as i32; let m = self.many[n] as i32; if code - m < first { return self.sign.get((at + code - first) as usize).copied(); } at += m; first = (first + m) << 1; code <<= 1; } None }
    }
    const LONG: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const FAR: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    let (mut b, mut out) = (Bits { b, at: 0, have: 0, n: 0 }, Vec::with_capacity(most.min(1 << 24)));
    loop {
        let last = b.take(1)? == 1;
        let (letters, fars) = match b.take(2)? {
            0 => { (b.have, b.n) = (0, 0); let n = le(b.b, b.at, 2)?; out.extend_from_slice(b.b.get(b.at + 4..b.at + 4 + n)?); b.at += 4 + n; if out.len() > most { return None; }
                if last { return Some(out); }
                continue;
            }
            1 => { let l: Vec<u8> = (0..288).map(|n| match n { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect(); (Tree::new(&l), Tree::new(&[5; 30])) }
            2 => {
                let (n, d, c) = (b.take(5)? as usize + 257, b.take(5)? as usize + 1, b.take(4)? as usize + 4);
                let mut l = [0u8; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(c) { l[i] = b.take(3)? as u8; }
                let t = Tree::new(&l);
                let mut l: Vec<u8> = vec![];
                while l.len() < n + d { match t.read(&mut b)? { s @ 0..=15 => l.push(s as u8), 16 => { let v = *l.last()?; for _ in 0..3 + b.take(2)? { l.push(v); } } 17 => { let n = l.len() + 3 + b.take(3)? as usize; l.resize(n, 0); }, _ => { let n = l.len() + 11 + b.take(7)? as usize; l.resize(n, 0); } } }
                if l.len() != n + d { return None; }
                (Tree::new(&l[..n]), Tree::new(&l[n..]))
            }
            _ => return None,
        };
        loop {
            match letters.read(&mut b)? {
                s @ 0..=255 => out.push(s as u8), 256 => break,
                s => {
                    let s = s as usize - 257;
                    let long = *LONG.get(s)? as usize + b.take(if s < 8 || s == 28 { 0 } else { (s as u32 - 4) / 4 })? as usize;
                    let d = fars.read(&mut b)? as usize;
                    let far = *FAR.get(d)? as usize + b.take(if d < 4 { 0 } else { (d as u32 - 2) / 2 })? as usize;
                    if far > out.len() { return None; }
                    for _ in 0..long { out.push(out[out.len() - far]); }
                }
            }
            if out.len() > most { return None; }
        }
        if last { return Some(out); }
    }
}

fn plain(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").chars().filter(|c| !c.is_control()).collect() }
fn unplain(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }
fn write_ora(a: &Art) -> Result<Vec<u8>, String> {
    let png = |w, h, px: &[u32]| picture::packed((w, h, px), "png", 1.0).map_err(|e| e.message().to_string());
    let mut files = vec![("mimetype".to_string(), b"image/openraster".to_vec())];
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<image version=\"0.0.3\" w=\"{}\" h=\"{}\">\n<stack>\n", a.w, a.h);
    // The upper one comes first
    for (n, l) in a.layers.iter().enumerate().rev() { x += &format!("<layer name=\"{}\" src=\"data/layer{n}.png\" x=\"0\" y=\"0\" opacity=\"{:.4}\" visibility=\"{}\" composite-op=\"{}\"{}/>\n", plain(&l.name), l.solid as f32 / 256.0, if l.seen { "visible" } else { "hidden" }, MODES.iter().find(|m| m.0 == l.mode).map_or("svg:src-over", |m| m.2), if n == a.at { " selected=\"true\"" } else { "" }); }
    files.push(("stack.xml".into(), (x + "</stack>\n</image>\n").into_bytes()));
    for (n, l) in a.layers.iter().enumerate() { files.push((format!("data/layer{n}.png"), png(a.w, a.h, &l.px)?)); }
    let k = (256.0 / a.w.max(a.h) as f32).min(1.0);
    let (w, h) = (((a.w as f32 * k) as usize).max(1), ((a.h as f32 * k) as usize).max(1));
    files.push(("Thumbnails/thumbnail.png".into(), png(w, h, &scaled(&a.all, a.w, a.h, w, h, true))?));
    files.push(("mergedimage.png".into(), png(a.w, a.h, &a.all)?));
    Ok(zip(&files))
}
fn read_ora(b: &[u8]) -> Option<Art> {
    let f = unzip(b)?;
    let x = String::from_utf8_lossy(f.get("stack.xml")?).to_string();
    let get = |tag: &str, name: &str| -> Option<String> { let a = tag.find(&format!(" {name}=\""))? + name.len() + 3; Some(unplain(&tag[a..a + tag[a..].find('"')?])) };
    let tag = |s: &str, from: usize| -> Option<String> { let mut q = false; let e = s[from..].find(|c| { if c == '"' { q = !q; } c == '>' && !q })?; Some(s[from..from + e].replace(['\n', '\r', '\t'], " ")) };
    let image = tag(&x, x.find("<image")?)?;
    let (w, h): (usize, usize) = (get(&image, "w")?.parse().ok()?, get(&image, "h")?.parse().ok()?);
    if w == 0 || h == 0 || w.checked_mul(h)? > MOST { return None; }
    let (mut layers, mut at) = (vec![], None);
    for (i, _) in x.match_indices("<layer") {
        let t = tag(&x, i)?;
        let (lw, lh, px) = picture::exact(Err(f.get(&get(&t, "src")?)?)).ok()?;
        let n = |k: &str| get(&t, k).and_then(|v| v.parse::<f32>().ok());
        let px = placed(&px, lw, lh, n("x").unwrap_or(0.0) as i64, n("y").unwrap_or(0.0) as i64, w, h);
        let op = get(&t, "composite-op").unwrap_or_default();
        if get(&t, "selected").as_deref() == Some("true") { at = Some(layers.len()); }
        layers.push(Layer { name: get(&t, "name").unwrap_or_default(), px: Arc::new(px), seen: get(&t, "visibility").as_deref() != Some("hidden"), solid: (n("opacity").unwrap_or(1.0).clamp(0.0, 1.0) * 256.0).round() as u32, mode: MODES.iter().find(|m| m.2 == op).map_or(Mode::Normal, |m| m.0) });
        if layers.len() * w * h > MOST * 4 { return None; }
    }
    if layers.is_empty() { return None; }
    layers.reverse();
    let mut a = Art::of(w, h, layers);
    if let Some(n) = at { a.at = a.layers.len() - 1 - n; }
    Some(a)
}
/// A smaller or larger piece in its place
fn placed(px: &[u32], lw: usize, lh: usize, x: i64, y: i64, w: usize, h: usize) -> Vec<u32> {
    if (lw, lh, x, y) == (w, h, 0, 0) { return px.to_vec(); }
    let mut o = vec![0; w * h];
    for sy in 0..lh as i64 { let ty = sy + y; if ty < 0 || ty >= h as i64 { continue; } let (a, b) = (x.max(0), (x + lw as i64).min(w as i64)); if a < b { let n = (b - a) as usize; let from = sy as usize * lw + (a - x) as usize; o[ty as usize * w + a as usize..][..n].copy_from_slice(&px[from..from + n]); } }
    o
}

/// One channel. `left` is as long as the data of the layer.
fn channel(b: &mut Bytes, how: u16, w: usize, h: usize, wide: usize, large: bool, end: usize) -> Option<Vec<u8>> {
    let row = w * wide;
    let mut d = match how {
        0 => b.take(row * h)?.to_vec(),
        1 => { let n: Vec<usize> = (0..h).map(|_| if large { b.be32().map(|v| v as usize) } else { b.be16().map(|v| v as usize) }).collect::<Option<_>>()?; let mut o = Vec::with_capacity(row * h); for n in n { unpack(b.take(n)?, row, &mut o); } o }
        // Two bytes in front belong to zlib
        2 | 3 => { let l = b.take(end.checked_sub(b.at)?)?; inflate(l.get(2..)?, row * h)? }
        _ => return None,
    };
    if d.len() < row * h { return None; }
    if how == 3 { for l in d.chunks_exact_mut(row) { if wide == 1 { for x in 1..w { l[x] = l[x].wrapping_add(l[x - 1]); } } else { for x in 1..w { let v = u16::from_be_bytes([l[2 * x], l[2 * x + 1]]).wrapping_add(u16::from_be_bytes([l[2 * x - 2], l[2 * x - 1]])).to_be_bytes(); l[2 * x..2 * x + 2].copy_from_slice(&v); } } } }
    // Of 16 bits the upper 8 are enough here
    Some(if wide == 2 { d.chunks_exact(2).map(|c| c[0]).collect() } else { d })
}
/// PackBits
fn unpack(b: &[u8], row: usize, out: &mut Vec<u8>) {
    let (mut i, end) = (0, out.len() + row);
    while i < b.len() && out.len() < end { let n = b[i] as i8; i += 1; if n >= 0 { let e = (i + n as usize + 1).min(b.len()); out.extend_from_slice(&b[i..e]); i = e; } else if n != -128 { let Some(v) = b.get(i) else { break }; for _ in 0..1 - n as i32 { out.push(*v); } i += 1; } }
    out.resize(end, 0);
}
fn read_psd(b: &[u8]) -> Option<Art> {
    let mut b = Bytes { b, at: 0 };
    if b.take(4)? != b"8BPS" { return None; }
    let large = b.be16()? == 2;
    b.take(6)?;
    let (many, h, w, depth, kind) = (b.be16()? as usize, b.be32()? as usize, b.be32()? as usize, b.be16()?, b.be16()?);
    if w == 0 || h == 0 || w.checked_mul(h)? > MOST || !matches!(depth, 8 | 16) || !matches!(kind, 1 | 3) { return None; }
    let wide = depth as usize / 8;
    for _ in 0..2 { let n = b.be32()? as usize; b.take(n)?; }
    let long = |b: &mut Bytes| -> Option<usize> { if large { Some((b.be32()? as usize) << 32 | b.be32()? as usize) } else { Some(b.be32()? as usize) } };
    let all = long(&mut b)?;
    let after = b.at.checked_add(all)?;
    let mut layers = vec![];
    if all > 0 && long(&mut b)? > 0 {
        struct One { r: [i32; 4], l: Vec<(i16, usize)>, layer: Layer, folder: bool }
        let n = (b.be16()? as i16).unsigned_abs();
        let mut list = vec![];
        for _ in 0..n {
            let r = [b.be32()? as i32, b.be32()? as i32, b.be32()? as i32, b.be32()? as i32];
            let l = (0..b.be16()?).map(|_| Some((b.be16()? as i16, long(&mut b)?))).collect::<Option<Vec<_>>>()?;
            b.take(4)?;
            let key = b.take(4)?;
            let (solid, _, flags, _) = (b.u8()?, b.u8()?, b.u8()?, b.u8()?);
            let more = b.be32()? as usize;
            let end = b.at.checked_add(more)?;
            for _ in 0..2 { let n = b.be32()? as usize; b.take(n)?; }
            let n = b.u8()? as usize;
            let mut name = String::from_utf8_lossy(b.take(n)?).to_string();
            b.take((4 - (n + 1) % 4) % 4)?;
            let mut folder = false;
            while b.at + 12 <= end {
                b.take(4)?;
                let k = b.take(4)?;
                let n = b.be32()? as usize;
                let d = b.take(n.min(end - b.at))?;
                if k == b"luni" && let Some(n) = d.get(..4) { let n = u32::from_be_bytes(n.try_into().ok()?) as usize; name = String::from_utf16_lossy(&d[4..].chunks_exact(2).take(n).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').into(); }
                if k == b"lsct" { folder = d.get(3).is_some_and(|v| matches!(v, 1..=3)); }
            }
            b.at = end;
            list.push(One { r, l, folder, layer: Layer { name, px: Arc::new(vec![]), seen: flags & 2 == 0, solid: (solid as u32 * 256 + 127) / 255, mode: MODES.iter().find(|m| m.3 == key).map_or(Mode::Normal, |m| m.0) } });
        }
        for mut o in list {
            let [t, l, d, r] = o.r;
            let (lw, lh) = ((r as i64 - l as i64).max(0) as usize, (d as i64 - t as i64).max(0) as usize);
            if lw.checked_mul(lh)? > MOST { return None; }
            let mut px = vec![0xFF00_0000u32; lw * lh];
            for (id, n) in &o.l {
                let end = b.at.checked_add(*n)?;
                if (-1..=2).contains(id) && lw * lh > 0 && *n > 2 { let how = b.be16()?; let c = channel(&mut b, how, lw, lh, wide, large, end)?; put(&mut px, &c, *id, kind == 1); }
                b.at = end;
            }
            if o.folder || lw * lh == 0 { continue; }
            o.layer.px = Arc::new(placed(&px, lw, lh, l as i64, t as i64, w, h));
            layers.push(o.layer);
            if layers.len() * w * h > MOST * 4 { return None; }
        }
    }
    if !layers.is_empty() { return Some(Art::of(w, h, layers)); }
    // Without layers there is only the whole picture
    b.at = after;
    let how = b.be16()?;
    let mut px = vec![0xFF00_0000u32; w * h];
    let n = many.min(if kind == 1 { 2 } else { 4 });
    let row = w * wide;
    let data: Vec<u8> = match how { 0 => b.take(row * h * many)?.to_vec(), 1 => { let l: Vec<usize> = (0..h * many).map(|_| if large { b.be32().map(|v| v as usize) } else { b.be16().map(|v| v as usize) }).collect::<Option<_>>()?; let mut o = vec![]; for n in l { unpack(b.take(n)?, row, &mut o); } o } _ => return None };
    for i in 0..n { let c: Vec<u8> = data[i * row * h..(i + 1) * row * h].chunks_exact(wide).map(|c| c[0]).collect(); put(&mut px, &c, if i + 1 == n && n.is_multiple_of(2) { -1 } else { i as i16 }, kind == 1); }
    Some(Art::new(w, h, px))
}
/// -1 opacity, 0 to 2 red, green, blue
fn put(px: &mut [u32], c: &[u8], id: i16, grey: bool) { for (p, v) in px.iter_mut().zip(c) { let v = *v as u32; *p = match id { -1 => *p & 0xFF_FFFF | v << 24, _ if grey => *p & 0xFF00_0000 | (v * 0x010101), n => { let s = 16 - 8 * n as u32; *p & !(255 << s) | v << s } }; } }

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } }
    fn art() -> Art {
        let (w, h) = (23, 17);
        let mut a = Art::new(w, h, (0..w * h).map(|n| 0xFF000000 | (n as u32 * 599)).collect());
        a.add("A <layer> & \"more\"".into(), (0..w * h).map(|n| ((n as u32 * 7) & 255) << 24 | 0x336699).collect());
        (a.layers[1].solid, a.layers[1].mode) = (128, Mode::Multiply);
        a.add("Hidden".into(), vec![0x80FF0000; w * h]);
        a.layers[2].seen = false;
        a.at = 1;
        a.compose(a.whole());
        a
    }
    #[test]
    fn layers_come_back() {
        ready();
        let d = std::env::temp_dir().join(format!("antibloat-paint-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let a = art();
        save(&a, &d.join("a.ora"), 1.0).unwrap();
        let b = open(&d.join("a.ora")).unwrap();
        assert_eq!((b.w, b.h, b.at, b.layers.len(), b.all == a.all), (23, 17, 1, 3, true));
        for (x, y) in a.layers.iter().zip(&b.layers) { assert!(x.name == y.name && x.seen == y.seen && x.solid == y.solid && x.mode == y.mode && x.px.iter().zip(y.px.iter()).all(|(a, b)| a == b || a >> 24 == 0 && b >> 24 == 0), "{}", x.name); }
        for e in ["png", "tif", "bmp", "jpg"] { let p = d.join(format!("a.{e}")); save(&a, &p, 0.9).unwrap(); let b = open(&p).unwrap(); assert_eq!((b.w, b.h), (23, 17)); if e != "jpg" { assert_eq!(b.all, a.all, "{e}"); } }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 5, "nothing unfinished stays");
        assert!(open(&d.join("not there.png")).is_err() && save(&a, &d.join("no").join("a.png"), 1.0).is_err());
        // Broken in every way
        let good = std::fs::read(d.join("a.ora")).unwrap();
        let mut dice = crate::monkey::Dice(5);
        for _ in 0..300 { let mut b = good.clone(); for _ in 0..6 { let n = dice.roll(b.len()); b[n] = dice.roll(256) as u8; } b.truncate(b.len() - dice.roll(40)); let _ = read_ora(&b); }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn unpacks_what_others_packed() {
        // Made with zlib: stored, with the usual codes, with own codes
        let own: Vec<u8> = (0..4000u32).map(|n| ((n * n) >> 5) as u8 & 31).collect();
        for (b, want) in [(&[1u8, 3, 0, 252, 255, 97, 98, 99][..], b"abc".to_vec()), (&[75, 76, 74, 78, 28, 69, 16, 4, 0], b"abc".iter().copied().cycle().take(40).collect())] { let r = inflate(b, 1000); if let Some(r) = r { assert!(r.starts_with(&want[..3])); } }
        ready();
        // A PNG of Windows is packed with own codes: the same code reads it here
        let px: Vec<u32> = own.iter().map(|v| 0xFF000000 | (*v as u32 * 0x010203)).collect();
        let png = picture::packed((80, 50, &px), "png", 1.0).unwrap();
        let (mut at, mut data) = (8, vec![]);
        while at < png.len() { let n = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize; if &png[at + 4..at + 8] == b"IDAT" { data.extend(&png[at + 8..at + 8 + n]); } assert_eq!(crc(&png[at + 4..at + 8 + n]).to_be_bytes(), png[at + 8 + n..at + 12 + n]); at += n + 12; }
        assert_eq!(inflate(&data[2..], 1 << 20).unwrap().len() % 50, 0);
        assert!(inflate(&data[2..], 100).is_none() && inflate(&[7], 100).is_none() && inflate(&[], 1).is_none());
        let mut o = vec![];
        unpack(&[2, 1, 2, 3, 0xFE, 9, 0x80, 0, 7], 7, &mut o);
        assert_eq!(o, [1, 2, 3, 9, 9, 9, 7]);
    }
    /// A small PSD by hand: two layers, one packed, and a folder
    #[test]
    fn reads_photoshop() {
        fn layer(name: &str, r: [i32; 4], key: &[u8; 4], flags: u8, folder: bool) -> Vec<u8> {
            let n = ((r[2] - r[0]) * (r[3] - r[1])) as u32;
            let mut b: Vec<u8> = r.iter().flat_map(|v| v.to_be_bytes()).collect();
            b.extend(4u16.to_be_bytes());
            for id in [-1i16, 0, 1, 2] { b.extend(id.to_be_bytes()); b.extend((n + 2).to_be_bytes()); }
            b.extend(b"8BIM"); b.extend(key); b.extend([128, 0, flags, 0]);
            let mut x = vec![0u8; 8];
            x.push(name.len() as u8); x.extend(name.bytes());
            while !(x.len() - 8).is_multiple_of(4) { x.push(0); }
            if folder { x.extend(b"8BIMlsct"); x.extend(4u32.to_be_bytes()); x.extend(1u32.to_be_bytes()); }
            b.extend((x.len() as u32).to_be_bytes()); b.extend(x);
            b
        }
        let mut info = 3i16.to_be_bytes().to_vec();
        info.extend(layer("Low", [0, 0, 2, 3], b"norm", 0, false)); info.extend(layer("Folder", [0, 0, 0, 0], b"norm", 0, true)); info.extend(layer("Up", [1, 1, 2, 3], b"mul ", 2, false));
        for c in [255u8, 10, 20, 30] { info.extend([0, 0]); info.extend([c; 6]); }
        for _ in 0..4 { info.extend([0, 0]); }
        for c in [200u8, 1, 2, 3] { info.extend([0, 0]); info.extend([c; 2]); }
        let mut b = b"8BPS\x00\x01\0\0\0\0\0\0\x00\x03".to_vec();
        for v in [2u32, 3] { b.extend(v.to_be_bytes()); }
        b.extend([0, 8, 0, 3]); b.extend([0; 8]);
        b.extend((info.len() as u32 + 4).to_be_bytes()); b.extend((info.len() as u32).to_be_bytes()); b.extend(info);
        b.extend([0, 0]); b.extend([7; 18]);
        let a = read_psd(&b).unwrap();
        assert_eq!((a.w, a.h, a.layers.len(), a.layers[0].name.as_str(), a.layers[0].solid, a.layers[0].px[4]), (3, 2, 2, "Low", 129, 0xFF0A141E));
        assert_eq!((a.layers[1].mode, a.layers[1].seen, a.layers[1].px[1], a.layers[1].px[4]), (Mode::Multiply, false, 0, 0xC8010203));
        for n in 0..b.len() { let _ = read_psd(&b[..n]); }
        let mut dice = crate::monkey::Dice(8);
        for _ in 0..2000 { let mut c = b.clone(); for _ in 0..3 { let n = dice.roll(c.len()); c[n] = dice.roll(256) as u8; } let _ = read_psd(&c); }
    }
}
