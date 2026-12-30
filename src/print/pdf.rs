//! Writes a PDF by itself, so that it works without a printer and without the print service of Windows. Text stays text, with its font in the file.
use super::page::{Pages, Set, Sheet, Work, cells, lines, seen};
use crate::viewer::picture;
use std::collections::BTreeMap;
use windows::{Win32::Graphics::Gdi::*, core::w};

const PT: f32 = 72.0 / 25.4;
struct File { b: Vec<u8>, at: Vec<usize> }
impl File {
    /// Number of the object that comes next
    fn next(&self) -> usize { self.at.len() + 1 }
    fn put(&mut self, s: &str, data: Option<&[u8]>) -> usize {
        self.at.push(self.b.len());
        let n = self.at.len();
        self.b.extend(format!("{n} 0 obj\n").bytes());
        match data { Some(d) => { self.b.extend(format!("<<{s}/Length {}>>\nstream\n", d.len()).bytes()); self.b.extend(d); self.b.extend(b"\nendstream"); } None => self.b.extend(s.bytes()) }
        self.b.extend(b"\nendobj\n");
        n
    }
}
/// What a PNG holds is also a stream a PDF understands, and so is packed without a packer of our own
fn png(px: &[u32], w: usize, h: usize) -> Option<(String, Vec<u8>)> {
    let b = picture::packed((w, h, px), "png24", 1.0).ok()?;
    let (mut at, mut out) = (8, vec![]);
    while let Some(n) = b.get(at..at + 4) { let n = u32::from_be_bytes(n.try_into().ok()?) as usize; if b.get(at + 4..at + 8)? == b"IDAT" { out.extend(b.get(at + 8..at + 8 + n)?); } at += n + 12; }
    Some((format!("/Filter/FlateDecode/DecodeParms<</Predictor 15/Colors 3/BitsPerComponent 8/Columns {w}>>"), out))
}
/// Any bytes, three to a pixel
fn packed(b: &[u8]) -> Option<(String, Vec<u8>)> { let w = 1024; let mut px: Vec<u32> = b.chunks(3).map(|c| 0xFF00_0000 | (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32).collect(); px.resize(px.len().next_multiple_of(w), 0xFF00_0000); png(&px, w, px.len() / w) }
fn image(f: &mut File, px: &[u32], w: usize, h: usize, photo: bool) -> Option<usize> {
    let mut best = png(px, w, h)?;
    // Photos are smaller as JPEG, pictures of a screen as PNG
    if photo && let Ok(j) = picture::packed((w, h, px), "jpg", 0.95) && j.len() < best.1.len() { best = ("/Filter/DCTDecode".into(), j); }
    Some(f.put(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8{}", best.0), Some(&best.1)))
}

/// Consolas as it lies in Windows
struct Letters { dc: HDC, font: HFONT, data: Vec<u8>, /** Of 1000 */ up: i32, down: i32, wide: i32 }
impl Letters {
    fn new() -> Option<Letters> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let font = CreateFontW(-1000, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, w!("Consolas"));
            SelectObject(dc, font.into());
            let n = GetFontData(dc, 0, 0, None, 0);
            let mut l = Letters { dc, font, data: vec![], up: 0, down: 0, wide: 550 };
            // An error is the largest number there is
            if n == 0 || n > 50_000_000 { return None; }
            l.data = vec![0; n as usize];
            if GetFontData(dc, 0, 0, Some(l.data.as_mut_ptr() as _), n) != n { return None; }
            let mut m = TEXTMETRICW::default();
            if !GetTextMetricsW(dc, &mut m).as_bool() { return None; }
            (l.up, l.down, l.wide) = (m.tmAscent, m.tmDescent, m.tmAveCharWidth);
            Some(l)
        }
    }
    /// `None`: one of the letters is not in the font
    fn signs(&self, s: &str) -> Option<Vec<u16>> {
        let u: Vec<u16> = s.encode_utf16().collect();
        if u.is_empty() { return Some(vec![]); }
        let mut g = vec![0u16; u.len()];
        let n = unsafe { GetGlyphIndicesW(self.dc, windows::core::PCWSTR(u.as_ptr()), u.len() as i32, g.as_mut_ptr(), GGI_MARK_NONEXISTING_GLYPHS) };
        (n == u.len() as u32 && !g.contains(&0xFFFF)).then_some(g)
    }
}
impl Drop for Letters { fn drop(&mut self) { unsafe { let _ = DeleteDC(self.dc); let _ = DeleteObject(self.font.into()); } } }

fn plain(s: &str) -> String { let mut o = String::from("<FEFF"); for u in s.encode_utf16() { o += &format!("{u:04X}"); } o + ">" }

/// `None`: the memory does not suffice, or Windows did not pack a picture
pub fn write(work: &Work, set: &Set, sheet: &Sheet, g: &Pages, list: &[usize], tell: impl Fn(usize) -> bool) -> Option<Vec<u8>> {
    let mut f = File { b: b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![] };
    let (catalog, tree) = (f.put("", None), f.put("", None));
    let font = if let Work::Text { .. } = work { Letters::new() } else { None };
    // Filled at the end, when it is known which letters there are
    let face = font.as_ref().map(|_| f.put("", None));
    let mut used: BTreeMap<u16, u16> = BTreeMap::new();
    let (mut pages, mut had) = (vec![], BTreeMap::new());
    for (n, p) in list.iter().enumerate() {
        let (mut body, mut own) = (String::new(), vec![]);
        let at = |x: f32, y: f32| (x * PT, (sheet.h - y) * PT);
        // Text of the font, or the whole page as a picture where letters are missing
        let text = font.as_ref().and_then(|l| {
            let mut s = String::new();
            for r in lines(set, sheet, g, &work.title(), *p) {
                let signs = l.signs(&r.s)?;
                if signs.is_empty() { continue; }
                for (a, b) in signs.iter().zip(r.s.encode_utf16()) { used.insert(*a, b); }
                let size = r.points;
                let wide = signs.len() as f32 * size * l.wide as f32 / 1000.0;
                let (x, y) = at(r.x, r.y);
                s += &format!("BT /F {size} Tf {} g 1 0 0 1 {:.3} {:.3} Tm <{}> Tj ET\n", r.ink as f32 / 255.0, if r.right { x - wide } else { x }, y - size * l.up as f32 / 1000.0, signs.iter().map(|g| format!("{g:04X}")).collect::<String>());
            }
            Some(s)
        });
        match (work, text) {
            (Work::Text { .. }, Some(s)) => body = s,
            (Work::Text { .. }, None) => { let (w, h, px) = seen(work, set, sheet, g, *p, 9.0); let i = image(&mut f, &px, w, h, false)?; own.push(i); body = format!("q {:.3} 0 0 {:.3} 0 0 cm /I{i} Do Q\n", sheet.w * PT, sheet.h * PT); }
            (Work::Pictures(l), _) => for c in cells(set, sheet, l, *p * g.per) {
                let i = match had.get(&c.n) { Some(i) => *i, None => { let s = &l[c.n]; let grey: Vec<u32>; let px = if set.grey { grey = s.px.iter().map(|v| super::page::grey(*v)).collect(); &grey } else { &*s.px }; let i = image(&mut f, px, s.w, s.h, true)?; had.insert(c.n, i); i } };
                own.push(i);
                let ((cx, cy), (x, y)) = (at(c.cell.0, c.cell.1 + c.cell.3), at(c.at.0, c.at.1 + c.at.3));
                body += &format!("q {cx:.3} {cy:.3} {:.3} {:.3} re W n {:.3} 0 0 {:.3} {x:.3} {y:.3} cm /I{i} Do Q\n", c.cell.2 * PT, c.cell.3 * PT, c.at.2 * PT, c.at.3 * PT);
            },
        }
        let stream = f.put("", Some(body.as_bytes()));
        let own: String = own.iter().map(|i| format!("/I{i} {i} 0 R")).collect();
        pages.push(f.put(&format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 {:.3} {:.3}]/Contents {stream} 0 R/Resources<<{}/XObject<<{own}>>>>>>", sheet.w * PT, sheet.h * PT, face.map_or(String::new(), |n| format!("/Font<</F {n} 0 R>>"))), None));
        if !tell(n + 1) { return None; }
    }
    let mut late = vec![(catalog, format!("<</Type/Catalog/Pages {tree} 0 R>>")), (tree, format!("<</Type/Pages/Count {}/Kids[{}]>>", pages.len(), pages.iter().map(|p| format!("{p} 0 R ")).collect::<String>()))];
    if let (Some(l), Some(face)) = (&font, face) {
        // Not one letter: nothing has to go along
        let file = if used.is_empty() { None } else { let (how, data) = packed(&l.data)?; Some(f.put(&format!("/Length1 {}{how}", l.data.len()), Some(&data))) };
        let about = f.put(&format!("<</Type/FontDescriptor/FontName/Consolas/Flags 33/FontBBox[0 -{} {} {}]/ItalicAngle 0/Ascent {}/Descent -{}/CapHeight 640/StemV 80{}>>", l.down, l.wide, l.up, l.up, l.down, file.map_or(String::new(), |n| format!("/FontFile2 {n} 0 R"))), None);
        let child = f.put(&format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/Consolas/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {about} 0 R/DW {}/CIDToGIDMap/Identity>>", l.wide), None);
        // So that one can search it and copy from it
        let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /X def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        for part in used.iter().collect::<Vec<_>>().chunks(100) { map += &format!("{} beginbfchar\n", part.len()); for (g, u) in part { map += &format!("<{g:04X}> <{u:04X}>\n"); } map += "endbfchar\n"; }
        let map = f.put("", Some((map + "endcmap end end").as_bytes()));
        late.push((face, format!("<</Type/Font/Subtype/Type0/BaseFont/Consolas/Encoding/Identity-H/DescendantFonts[{child} 0 R]/ToUnicode {map} 0 R>>")));
    }
    let info = f.put(&format!("<</Title {}/Producer(AntiBloat)>>", plain(&work.title())), None);
    for (n, s) in late { f.at[n - 1] = f.b.len(); f.b.extend(format!("{n} 0 obj\n{s}\nendobj\n").bytes()); }
    let (at, many) = (f.b.len(), f.next());
    f.b.extend(format!("xref\n0 {many}\n0000000000 65535 f \n").bytes());
    for a in f.at.clone() { f.b.extend(format!("{a:010} 00000 n \n").bytes()); }
    f.b.extend(format!("trailer\n<</Size {many}/Root {catalog} 0 R/Info {info} 0 R>>\nstartxref\n{at}\n%%EOF\n").bytes());
    Some(f.b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::page::Shot;
    use std::sync::Arc;
    const SET: Set = Set { margin: 18.0, fit: 0, many: 1, letters: 10.0, numbers: true, head: true, grey: false };
    const A4: Sheet = Sheet { w: 210.0, h: 297.0 };
    /// The pages as Windows' own reader draws them
    fn drawn(b: &[u8], wide: u32) -> Vec<(usize, usize, Vec<u32>)> {
        use windows::{Data::Pdf::*, Storage::Streams::*};
        let s = InMemoryRandomAccessStream::new().unwrap();
        let w = DataWriter::CreateDataWriter(&s).unwrap();
        w.WriteBytes(b).unwrap();
        w.StoreAsync().unwrap().join().unwrap();
        s.Seek(0).unwrap();
        let d = PdfDocument::LoadFromStreamAsync(&s).unwrap().join().unwrap();
        (0..d.PageCount().unwrap()).map(|n| {
            let (o, to) = (PdfPageRenderOptions::new().unwrap(), InMemoryRandomAccessStream::new().unwrap());
            o.SetDestinationWidth(wide).unwrap();
            d.GetPage(n).unwrap().RenderWithOptionsToStreamAsync(&to, &o).unwrap().join().unwrap();
            let r = DataReader::CreateDataReader(&to.GetInputStreamAt(0).unwrap()).unwrap();
            let size = to.Size().unwrap() as u32;
            r.LoadAsync(size).unwrap().join().unwrap();
            let mut b = vec![0u8; size as usize];
            r.ReadBytes(&mut b).unwrap();
            picture::exact(Err(&b)).unwrap()
        }).collect()
    }
    /// How far two pages are apart, 0 to 255, in squares of 8, because letters are smoothed in different ways
    fn apart(a: &(usize, usize, Vec<u32>), b: &(usize, usize, Vec<u32>)) -> f32 {
        let (w, h) = (a.0.min(b.0) / 8, a.1.min(b.1) / 8);
        let mean = |p: &(usize, usize, Vec<u32>), x: usize, y: usize, s: u32| (0..64).map(|i| (p.2[(y * 8 + i / 8) * p.0 + x * 8 + i % 8] >> s & 255) as f32).sum::<f32>() / 64.0;
        (0..w * h).flat_map(|i| [16, 8, 0].map(|s| (mean(a, i % w, i / w, s) - mean(b, i % w, i / w, s)).abs())).fold(0.0, f32::max)
    }
    #[test]
    fn reads_as_it_looks() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let text: String = (0..150).map(|n| format!("line {n}: Grüße, naïve (brackets) \\ and <signs>\n")).collect();
        let odd = "plain\n漢字 and \u{1F600}\n".to_string();
        let shot = |w: usize, h: usize| Shot { name: "a".into(), w, h, px: Arc::new((0..w * h).map(|n| 0xFF000000 | ((n % w * 255 / w) as u32) << 16 | ((n / w * 255 / h) as u32) << 8 | if (n % w / 20 + n / w / 20).is_multiple_of(2) { 200 } else { 0 }).collect()) };
        let t = |s: &str| Work::Text { text: crate::notepad::text::Text::from(s), title: "Übersicht (1).txt".into(), tab: 4 };
        let pictures = Work::Pictures(Arc::new(vec![shot(400, 300), shot(200, 500), shot(333, 333)]));
        for (name, work, set, sheet) in [("text", t(&text), SET, A4), ("letters that are missing", t(&odd), SET, A4), ("nothing", t(""), Set { numbers: false, head: false, ..SET }, A4), ("whole", pictures.clone(), SET, A4), ("two on a page", pictures.clone(), Set { many: 2, margin: 8.0, ..SET }, Sheet { w: 297.0, h: 210.0 }), ("full and grey", pictures.clone(), Set { fit: 1, grey: true, margin: 0.0, ..SET }, A4)] {
            let g = Pages::new(&work, &set, &sheet);
            let list: Vec<usize> = (0..g.many).collect();
            let b = write(&work, &set, &sheet, &g, &list, |_| true).unwrap();
            let wide = sheet.w * 6.0;
            let l = drawn(&b, wide as u32);
            assert_eq!(l.len(), g.many, "{name}");
            for (n, p) in l.iter().enumerate() {
                let want = seen(&work, &set, &sheet, &g, n, 6.0);
                let d = apart(p, &want);
                if let Ok(to) = std::env::var("AB_PICTURES") { for (k, q) in [("pdf", p), ("seen", &want)] { std::fs::write(format!("{to}/{name}-{n}-{k}.png"), picture::packed((q.0, q.1, &q.2), "png24", 1.0).unwrap()).unwrap(); } }
                println!("{name} {n}: {} bytes, {}x{} against {}x{}, {d:.1} apart", b.len(), p.0, p.1, want.0, want.1);
                assert!(p.0.abs_diff(want.0) < 3 && p.1.abs_diff(want.1) < 3 && d < if matches!(work, Work::Text { .. }) { 100.0 } else { 60.0 }, "{name} {n}: {d}");
                // Windows' reader draws letters thicker, but they have to be in the same place: moved by 3 pixels it fits worse
                if name == "text" { let all = |dx: i32, dy: i32| (20..1700).step_by(3).flat_map(|y| (100..1100).step_by(3).map(move |x| (x, y))).map(|(x, y)| (p.2[(y + dy) as usize * p.0 + (x + dx) as usize] & 255).abs_diff(want.2[y as usize * want.0 + x as usize] & 255) as u64).sum::<u64>(); let here = all(0, 0); for (dx, dy) in [(3, 0), (-3, 0), (0, 3), (0, -3)] { assert!(all(dx, dy) > here * 3 / 2, "{dx} {dy}: {} against {here}", all(dx, dy)); } }
            }
        }
        // Stopped after the first page
        let g = Pages::new(&pictures, &SET, &A4);
        assert!(write(&pictures, &SET, &A4, &g, &[0, 1, 2], |_| false).is_none());
    }
}
