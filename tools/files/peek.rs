//! Quick preview on Space: picture, start of a text, or folder contents.
use super::{paint::Kit, *};
use crate::{sys::media::Pixels, viewer};

pub(super) enum What { Picture(Image), Text(Vec<String>), Folder(Vec<(String, bool)>, usize), Other }
pub(super) struct Peek { pub path: PathBuf, pub what: Option<What>, pub since: Instant }
/// w: Box<Arrived>
pub(super) type Arrived = (PathBuf, Found);
pub(super) enum Found { Picture(Pixels), Text(Vec<String>), Folder(Vec<(String, bool)>, usize), Other }

fn look(p: &Path, w: u32, h: u32) -> Found {
    if p.is_dir() {
        let mut l: Vec<(String, bool)> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.file_type().is_ok_and(|t| t.is_dir()))).collect();
        l.sort_by_key(|e| (!e.1, e.0.to_lowercase()));
        let n = l.len();
        l.truncate(60);
        return Found::Folder(l, n);
    }
    // A look does not fetch a whole file from OneDrive
    if std::fs::metadata(p).is_ok_and(|m| list::cloud(std::os::windows::fs::MetadataExt::file_attributes(&m))) { return Found::Other; }
    if viewer::kind(p) == Some(viewer::Kind::Picture) && let Ok(r) = viewer::picture::read_for(p, Some((w, h)), &|| true) && let Some((f, _)) = r.film.into_iter().next() {
        let k = (w as f32 / f.w as f32).min(h as f32 / f.h as f32).min(1.0);
        if k >= 1.0 { return Found::Picture(f); }
        return viewer::picture::smaller((f.w, f.h, &f.data), (f.w as f32 * k) as u32, (f.h as f32 * k) as u32).map_or(Found::Other, Found::Picture);
    }
    // Files with zero bytes aren't text
    use std::io::Read;
    let mut b = vec![];
    if std::fs::File::open(p).and_then(|f| f.take(48 << 10).read_to_end(&mut b)).is_err() || b.is_empty() { return Found::Other; }
    let s = if b.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else if b.contains(&0) { return Found::Other } else { String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b)).to_string() };
    Found::Text(s.lines().take(120).map(|l| l.replace('\t', "    ").chars().take(220).collect()).collect())
}

impl Files {
    pub(super) fn peek(&mut self, on: bool) {
        let p = self.tab().items.iter().find(|i| self.tab().chosen.contains(&i.path)).map(|i| i.path.clone());
        let Some(p) = p.filter(|_| on) else { if self.peeks.take().is_some() { self.paint(); } return };
        if self.peeks.as_ref().is_some_and(|x| x.path == p) { return; }
        let since = self.peeks.as_ref().map_or_else(Instant::now, |x| x.since);
        self.peeks = Some(Peek { path: p.clone(), what: None, since });
        let (me, k) = (self.me.0 as isize, self.scale);
        let (w, h) = (((self.w - 120.0) * k) as u32, ((self.h - 130.0) * k) as u32);
        std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } let f = look(&p, w.max(64), h.max(64)); win::post(HWND(me as _), PEEKED, Box::into_raw(Box::new((p, f) as Arrived)) as usize, 0); });
        self.paint();
    }
    pub(super) fn peeked(&mut self, (p, f): Arrived) {
        if let Some(x) = &mut self.peeks && x.path == p { x.what = Some(match f { Found::Picture(p) => What::Picture(Image::new(p.w, p.h, p.data)), Found::Text(t) => What::Text(t), Found::Folder(l, n) => What::Folder(l, n), Found::Other => What::Other }); self.paint(); }
    }
    pub(super) fn paint_peek(&self, k: &Kit) {
        let Some(p) = &self.peeks else { return };
        let (c, t) = (k.c, k.t);
        c.fill(rect(0.0, 0.0, self.w, self.h), Color(0, if t.dark { 0.55 } else { 0.35 }));
        let name = p.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let (mw, mh) = (self.w - 80.0, self.h - 70.0);
        let (w, h) = match &p.what { Some(What::Picture(i)) => ((i.w as f32 / self.scale + 20.0).max(260.0).min(mw), (i.h as f32 / self.scale + 54.0).min(mh)), Some(What::Text(_)) => (mw.min(820.0), mh), Some(What::Folder(l, _)) => (mw.min(520.0), (l.len().min(18) as f32 * 24.0 + 66.0).min(mh)), _ => (380.0, 150.0) };
        let r = rect((self.w - w) / 2.0, (self.h - h) / 2.0, w, h);
        c.shadow(r, 14.0, 24.0, 0.5);
        c.round(r, k.round(14.0), t.back.a(1.0));
        c.edge(r, k.round(14.0), t.line, 1.0);
        c.text(&name, rect(r.x + 16.0, r.y, w - 110.0, 40.0), medium(13.0), t.strong, Align::Left);
        c.text("Space closes", rect(r.x, r.y, w - 16.0, 40.0), text(11.5), t.ash, Align::Right);
        let b = rect(r.x + 10.0, r.y + 40.0, w - 20.0, h - 50.0);
        match &p.what {
            Some(What::Picture(i)) => { let (iw, ih) = (i.w as f32 / self.scale, i.h as f32 / self.scale); c.image(i, rect(b.x + (b.w - iw) / 2.0, b.y + (b.h - ih) / 2.0, iw, ih), k.round(6.0), 1.0); }
            Some(What::Text(l)) => c.clipped(b, || for (n, s) in l.iter().enumerate() { let y = b.y + n as f32 * 17.0; if y > b.bottom() { break; } c.text(s, rect(b.x + 8.0, y, b.w - 12.0, 17.0), Font(Face::Mono, 11.5, 400), t.text, Align::Left); }),
            Some(What::Folder(l, n)) => c.clipped(b, || { c.text(&if *n == 0 { "Empty".into() } else { format!("{n} items") }, rect(b.x + 8.0, b.y, b.w, 20.0), text(12.0), t.ash, Align::Left); for (i, (s, dir)) in l.iter().enumerate() { let y = b.y + 22.0 + i as f32 * 24.0; c.glyph(if *dir { sign::FOLDER } else { "\u{E8A5}" }, rect(b.x + 4.0, y, 24.0, 24.0), 12.5, t.ash); c.text(s, rect(b.x + 34.0, y, b.w - 40.0, 24.0), text(12.5), t.text, Align::Left); } }),
            Some(What::Other) => { let i = self.tab().items.iter().find(|i| i.path == p.path); c.text(&i.map_or(String::new(), |i| list::size_text(i.size)), rect(b.x, b.y + 10.0, b.w, 24.0), medium(14.0), t.strong, Align::Center); c.text("Enter opens it", rect(b.x, b.y + 36.0, b.w, 20.0), text(12.0), t.ash, Align::Center); }
            None => if p.since.elapsed().as_millis() > 200 { c.text("Reading", b, text(12.5), t.ash, Align::Center); },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shows_what_is_there() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let d = std::env::temp_dir().join(format!("hyper-peek-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Sub")).unwrap();
        let w = crate::ui::wall::paint("dunes", 900, 500, 1, crate::ui::wall::BLACK);
        viewer::picture::save((w.w, w.h, &w.data), &d.join("a.png")).unwrap();
        std::fs::write(d.join("b.txt"), "one\n\ttwo\n").unwrap();
        std::fs::write(d.join("c.bin"), [0u8, 1, 2, 0]).unwrap();
        std::fs::write(d.join("d.txt"), "").unwrap();
        assert!(matches!(look(&d.join("a.png"), 300, 300), Found::Picture(p) if p.w == 300 && (166..=167).contains(&p.h)));
        assert!(matches!(look(&d.join("b.txt"), 300, 300), Found::Text(l) if l == ["one", "    two"]));
        assert!(matches!(look(&d, 300, 300), Found::Folder(l, 5) if l[0] == ("Sub".to_string(), true)));
        for f in ["c.bin", "d.txt", "gone"] { assert!(matches!(look(&d.join(f), 300, 300), Found::Other), "{f}"); }
        std::fs::remove_dir_all(d).unwrap();
    }
}
