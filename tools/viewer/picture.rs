//! Image decoding and encoding through WIC.
use crate::sys::media::Pixels;
use std::{path::Path, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
use windows::{
    Win32::{Foundation::*, Graphics::Imaging::*, System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, StructuredStorage::PROPVARIANT}, Variant::{VT_FILETIME, VT_UI1, VT_UI2}}, UI::Shell::{IShellItem2, PropertiesSystem::*, SHCreateItemFromParsingName}},
    core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, w},
};

/// Larger pictures are scaled down while decoding: 24 megapixels take 92 MB
const MOST: f64 = 24e6;
/// Largest frame of an animation, in bytes
const FRAME: usize = 96 << 20;

/// `film`: the picture. Of an animation it is the first frame and how many ms it is seen, `Reel` has the others.
pub struct Read { pub film: Vec<(Pixels, u32)>, /** Original size, after rotation */ pub real: (u32, u32), pub clear: bool, /** An animation, see `Reel` */ pub moves: bool }

pub fn factory() -> windows::core::Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
fn number(r: &IWICMetadataQueryReader, name: &str) -> Option<u32> {
    unsafe {
        let mut v = PROPVARIANT::default();
        r.GetMetadataByName(&HSTRING::from(name), &mut v).ok()?;
        let u = &v.Anonymous.Anonymous;
        if u.vt == VT_UI2 { Some(u.Anonymous.uiVal as u32) } else if u.vt == VT_UI1 { Some(u.Anonymous.bVal as u32) } else { None }
    }
}
/// `on`: asked between the strips, `false` stops. A picture of 2 gigapixels takes a while.
fn pixels(f: &IWICImagingFactory, s: &IWICBitmapSource, on: &dyn Fn() -> bool) -> windows::core::Result<Pixels> {
    unsafe {
        let c = f.CreateFormatConverter()?;
        c.Initialize(s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 1 << 28 { return Err(E_FAIL.into()); }
        let (line, all) = (w as usize * 4, w as usize * h as usize * 4);
        // Too little memory is an answer, not the end of the program
        let mut data = vec![];
        data.try_reserve_exact(all).map_err(|_| E_OUTOFMEMORY)?;
        data.resize(all, 0u8);
        for (n, part) in data.chunks_mut(line * STRIP as usize).enumerate() {
            if !on() { return Err(E_ABORT.into()); }
            let y = n as i32 * STRIP;
            c.CopyPixels(&WICRect { X: 0, Y: y, Width: w as i32, Height: (h as i32 - y).min(STRIP) }, line as u32, part)?;
        }
        Ok(Pixels { w, h, data })
    }
}
const STRIP: i32 = 256;
fn sized(f: &IWICImagingFactory, s: &IWICBitmapSource, w: u32, h: u32) -> windows::core::Result<IWICBitmapSource> { unsafe { let z = f.CreateBitmapScaler()?; z.Initialize(s, w.max(1), h.max(1), WICBitmapInterpolationModeFant)?; z.cast() } }

/// Colours of the file as the screen shows them. Most files say nothing about it, or that they have these already.
fn colours(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode, s: IWICBitmapSource) -> IWICBitmapSource {
    let work = || -> windows::core::Result<Option<IWICBitmapSource>> {
        unsafe {
            let mut n = 0;
            let _ = frame.GetColorContexts(&mut [], &mut n);
            let mut l = (0..n.min(4)).map(|_| f.CreateColorContext().map(Some)).collect::<windows::core::Result<Vec<_>>>()?;
            if l.is_empty() { return Ok(None); }
            frame.GetColorContexts(&mut l, &mut n)?;
            let own = l.into_iter().flatten().find(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile || c.GetExifColorSpace().is_ok_and(|e| e == ADOBE)));
            let Some(own) = own else { return Ok(None) };
            if own.GetType()? == WICColorContextProfile { let mut n = 0; let _ = own.GetProfileBytes(&mut [], &mut n); let mut b = vec![0u8; n as usize]; own.GetProfileBytes(&mut b, &mut n)?; if usual(&b) { return Ok(None); } }
            let (to, t) = (f.CreateColorContext()?, f.CreateColorTransformer()?);
            to.InitializeFromExifColorSpace(1)?;
            t.Initialize(&s, &own, &to, &GUID_WICPixelFormat32bppBGRA)?;
            Ok(Some(t.cast()?))
        }
    };
    // A broken profile: the numbers as they are, like without one
    work().inspect_err(|e| crate::log(&format!("colours of a picture: {e}"))).ok().flatten().unwrap_or(s)
}
/// Adobe RGB, as cameras name it without a profile
const ADOBE: u32 = 2;
/// Profile of sRGB, by its name in one byte or two for each letter
fn usual(b: &[u8]) -> bool { b.windows(4).any(|w| w == b"sRGB") || b.windows(8).any(|w| w == b"\0s\0R\0G\0B") }

/// What the camera says about how it was held
fn turn_of(way: u32) -> i32 { match way { 2 => WICBitmapTransformFlipHorizontal.0, 3 => WICBitmapTransformRotate180.0, 4 => WICBitmapTransformFlipVertical.0, 5 => WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0, 6 => WICBitmapTransformRotate90.0, 7 => WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0, 8 => WICBitmapTransformRotate270.0, _ => 0 } }
/// One turn after the other as one: quarter turns to the right, and 8 for left and right changed over before that
pub fn both(a: i32, b: i32) -> i32 {
    // Upside down is the same as a half turn of a mirrored one
    let parts = |t: i32| (if t & 16 != 0 { (t & 3) + 2 } else { t & 3 } % 4, (t & 8 != 0) != (t & 16 != 0));
    let ((ar, af), (br, bf)) = (parts(a), parts(b));
    let r = if bf { (br + 4 - ar) % 4 } else { (br + ar) % 4 };
    r | if af != bf { 8 } else { 0 }
}
/// Where a part of the turned picture lies in the one before. From 0 to 1.
fn before(turn: i32, [l, t, r, b]: [f32; 4]) -> [f32; 4] {
    let turn = both(0, turn);
    let [l, t, r, b] = match turn & 3 { 1 => [t, 1.0 - r, b, 1.0 - l], 2 => [1.0 - r, 1.0 - b, 1.0 - l, 1.0 - t], 3 => [1.0 - b, l, 1.0 - t, r], _ => [l, t, r, b] };
    if turn & 8 != 0 { [1.0 - r, t, 1.0 - l, b] } else { [l, t, r, b] }
}
/// Decoder, picture, its size as it lies in the file, and how it has to be turned
type Open = (IWICBitmapDecoder, IWICBitmapFrameDecode, (u32, u32), i32);
fn open(f: &IWICImagingFactory, p: &Path) -> windows::core::Result<Open> {
    unsafe {
        let d = f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        // Largest image of an ICO
        let size = |i: u32| d.GetFrame(i).and_then(|x| { let (mut w, mut h) = (0, 0); x.GetSize(&mut w, &mut h)?; Ok(w as u64 * h as u64) }).unwrap_or(0);
        let at = if d.GetContainerFormat()? == GUID_ContainerFormatIco { (0..d.GetFrameCount()?).max_by_key(|i| size(*i)).unwrap_or(0) } else { 0 };
        let frame = d.GetFrame(at)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        // EXIF orientation
        let way = frame.GetMetadataQueryReader().ok().and_then(|r| number(&r, "System.Photo.Orientation")).unwrap_or(1);
        Ok((d, frame, (w, h), turn_of(way)))
    }
}
/// What went wrong, in words. The second line says what helps.
fn said(p: &Path, e: &windows::core::Error) -> String {
    let store = |name: &str| format!("Windows needs an extension for this picture.\nThe Microsoft Store has it: \"{name}\".");
    let ending = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    match e.code() {
        _ if !p.exists() => "This file is not there any more.".into(),
        E_ACCESSDENIED => "Windows does not let you open this file.".into(),
        E_OUTOFMEMORY => "This picture is too large for the memory that is free.".into(),
        WINCODEC_ERR_COMPONENTNOTFOUND | WINCODEC_ERR_COMPONENTINITIALIZEFAILURE => match ending.as_str() {
            "heic" | "heif" => store("HEIF Image Extension"), "avif" => store("AV1 Video Extension"), "webp" => store("Webp Image Extension"), "jxl" => store("JPEG XL Image Extension"),
            "dng" | "cr2" | "cr3" | "nef" | "arw" | "raf" | "orf" | "rw2" => store("Raw Image Extension"),
            _ => "This is no picture that Windows knows.\nThe file may be damaged, or have the wrong ending.".into(),
        },
        _ => "This picture is damaged.".into(),
    }
}
/// Needs COM
pub fn read(p: &Path) -> Result<Read, String> { read_for(p, None, &|| true) }
/// `room`: a still is not read larger than it is needed there, because a photo of a phone takes 50 MB otherwise. `on`: `false` stops.
pub fn read_for(p: &Path, room: Option<(u32, u32)>, on: &dyn Fn() -> bool) -> Result<Read, String> {
    let work = || -> windows::core::Result<Read> {
        unsafe {
            let f = factory()?;
            let (d, frame, (w, h), turn) = open(&f, p)?;
            let n = d.GetFrameCount()?;
            if n > 1 && d.GetContainerFormat()? == GUID_ContainerFormatGif && let Some(r) = film(p) { return Ok(r); }
            let real = if turn & 1 == 1 { (h, w) } else { (w, h) };
            let all = w as f64 * h as f64;
            let fits = room.map_or(1.0, |r| (r.0 as f64 / real.0 as f64).min(r.1 as f64 / real.1 as f64));
            let k = (MOST / all).sqrt().min(fits).min(1.0);
            let s: IWICBitmapSource = frame.cast()?;
            let s = if k < 1.0 { sized(&f, &s, (w as f64 * k).round() as u32, (h as f64 * k).round() as u32)? } else { s };
            let mut p = pixels(&f, &colours(&f, &frame, s), on)?;
            if turn != 0 { p = turned((p.w, p.h, &p.data), WICBitmapTransformOptions(turn)).ok_or(E_OUTOFMEMORY)?; }
            let clear = p.data.chunks_exact(4).any(|c| c[3] < 250);
            Ok(Read { film: vec![(p, 0)], real, clear, moves: false })
        }
    };
    work().map_err(|e| said(p, &e))
}
/// A part of the picture with all pixels of the file. `turn`: what the user has turned it. `most`: longest side of what comes out, 0 keeps it.
pub fn part(p: &Path, turn: i32, area: [f32; 4], most: u32) -> Result<Pixels, String> {
    let work = || -> windows::core::Result<Pixels> {
        unsafe {
            let f = factory()?;
            let (_, frame, (w, h), own) = open(&f, p)?;
            let turn = both(own, turn);
            let a = before(turn, area);
            let side = |a: f32, b: f32, n: u32| { let x = ((a as f64 * n as f64).round() as u32).min(n - 1); (x, ((b as f64 * n as f64).round() as u32).clamp(x + 1, n) - x) };
            let ((x, cw), (y, ch)) = (side(a[0], a[2], w), side(a[1], a[3], h));
            let c = f.CreateBitmapClipper()?;
            c.Initialize(&frame, &WICRect { X: x as i32, Y: y as i32, Width: cw as i32, Height: ch as i32 })?;
            let mut s: IWICBitmapSource = c.cast()?;
            let long = cw.max(ch);
            if most > 0 && long > most { let k = most as f64 / long as f64; s = sized(&f, &s, (cw as f64 * k).round() as u32, (ch as f64 * k).round() as u32)?; }
            let q = pixels(&f, &colours(&f, &frame, s), &|| true)?;
            if turn == 0 { Ok(q) } else { turned((q.w, q.h, &q.data), WICBitmapTransformOptions(turn)).ok_or(E_OUTOFMEMORY.into()) }
        }
    };
    work().map_err(|e| said(p, &e))
}
fn film(p: &Path) -> Option<Read> {
    let first = Reel::open(p)?.next()?;
    Some(Read { real: (first.0.w, first.0.h), clear: first.0.data.chunks_exact(4).any(|c| c[3] < 250), film: vec![first], moves: true })
}
/// What a frame leaves for the next one
enum After { Stay, /** Its place is empty: left, top, width, height */ Clear([usize; 4]), /** As it was before */ Back(Vec<u8>) }
/// A GIF, one frame after the other, without end. Only the one that is seen is in memory.
pub struct Reel { f: IWICImagingFactory, d: IWICBitmapDecoder, many: u32, at: u32, w: u32, h: u32, all: Vec<u8>, after: After }
impl Reel {
    pub fn open(p: &Path) -> Option<Reel> {
        let f = factory().ok()?;
        let d = unsafe { f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand) }.ok()?;
        let (many, r) = unsafe { (d.GetFrameCount().ok()?, d.GetMetadataQueryReader().ok()?) };
        let (w, h) = (number(&r, "/logscrdesc/Width")?, number(&r, "/logscrdesc/Height")?);
        if w == 0 || h == 0 || w as usize * h as usize * 4 > FRAME { return None; }
        Some(Reel { f, d, many, at: 0, w, h, all: vec![0; w as usize * h as usize * 4], after: After::Stay })
    }
    /// The frame and how many ms it is seen
    pub fn next(&mut self) -> Option<(Pixels, u32)> {
        if self.at == self.many { (self.at, self.after) = (0, After::Stay); self.all.fill(0); }
        let row = self.w as usize * 4;
        match std::mem::replace(&mut self.after, After::Stay) { After::Stay => {} After::Clear([x, y, w, h]) => for y in y..y + h { self.all[y * row + x * 4..][..w * 4].fill(0); }, After::Back(old) => self.all = old }
        let Some((p, [left, top], wait, after)) = self.read() else {
            // One that cannot be read ends it, what was before it goes on
            if self.at == 0 { return None; }
            self.many = self.at;
            return self.next();
        };
        self.at += 1;
        let (w, h) = ((p.w as usize).min((self.w as usize).saturating_sub(left)), (p.h as usize).min((self.h as usize).saturating_sub(top)));
        match after { 2 if w > 0 => self.after = After::Clear([left, top, w, h]), 3 => self.after = After::Back(self.all.clone()), _ => {} }
        for y in (0..h).filter(|_| w > 0) { let to = &mut self.all[(y + top) * row + left * 4..][..w * 4]; for (b, a) in to.chunks_exact_mut(4).zip(p.data[y * p.w as usize * 4..].chunks_exact(4)) { if a[3] > 127 { b.copy_from_slice(a); } } }
        // Like browsers: a delay below 20 ms means 100 ms
        Some((Pixels { w: self.w, h: self.h, data: self.all.clone() }, if wait < 2 { 100 } else { wait * 10 }))
    }
    /// Its pixels, place, delay and what comes after it
    fn read(&self) -> Option<(Pixels, [usize; 2], u32, u32)> {
        unsafe {
            let x = self.d.GetFrame(self.at).ok()?;
            let m = x.GetMetadataQueryReader().ok()?;
            let (mut w, mut h) = (0, 0);
            x.GetSize(&mut w, &mut h).ok()?;
            // Far larger than the picture it belongs to: made to eat memory
            if w as usize * h as usize * 4 > FRAME { return None; }
            let of = |n: &str, usual: u32| number(&m, n).unwrap_or(usual);
            Some((pixels(&self.f, &x.cast().ok()?, &|| true).ok()?, [of("/imgdesc/Left", 0) as usize, of("/imgdesc/Top", 0) as usize], of("/grctlext/Delay", 10), of("/grctlext/Disposal", 0)))
        }
    }
}
type Raw<'a> = (u32, u32, &'a [u8]);
fn memory(f: &IWICImagingFactory, (w, h, data): Raw) -> windows::core::Result<IWICBitmap> { unsafe { f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, data) } }
/// High quality downscaling
pub fn smaller(p: Raw, w: u32, h: u32) -> Option<Pixels> { let f = factory().ok()?; let b = memory(&f, p).ok()?; pixels(&f, &sized(&f, &b.cast().ok()?, w, h).ok()?, &|| true).ok() }
pub fn turned(p: Raw, how: WICBitmapTransformOptions) -> Option<Pixels> { unsafe { let f = factory().ok()?; let b = memory(&f, p).ok()?; let r = f.CreateBitmapFlipRotator().ok()?; r.Initialize(&b, how).ok()?; pixels(&f, &r.cast().ok()?, &|| true).ok() } }

/// PNG by extension, otherwise JPEG. Writes a temp file and renames it. Needs COM.
pub fn save(p: Raw, to: &Path) -> windows::core::Result<()> {
    let (w, h, data) = p;
    let png = to.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let part = to.with_extension(format!("{}-{}.part", std::process::id(), MADE.fetch_add(1, SeqCst)));
    let write = || -> windows::core::Result<()> { unsafe {
        let f = factory()?;
        let s = f.CreateStream()?;
        s.InitializeFromFilename(&HSTRING::from(part.as_os_str()), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(if png { &GUID_ContainerFormatPng } else { &GUID_ContainerFormatJpeg }, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let (mut out, mut bag) = (None, None);
        e.CreateNewFrame(&mut out, &mut bag)?;
        let out = out.ok_or(E_FAIL)?;
        if !png && let Some(b) = &bag { let p = windows::Win32::System::Com::StructuredStorage::PROPBAG2 { pstrName: PWSTR(w!("ImageQuality").as_ptr() as _), ..Default::default() }; let _ = b.Write(1, &p, &windows::Win32::System::Variant::VARIANT::from(0.95f32)); }
        out.Initialize(bag.as_ref())?;
        out.SetSize(w, h)?;
        let want = if png { GUID_WICPixelFormat32bppBGRA } else { GUID_WICPixelFormat24bppBGR };
        let mut kind = want;
        out.SetPixelFormat(&mut kind)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&memory(&f, p)?, &want, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        debug_assert_eq!(data.len(), (w * h * 4) as usize);
        out.WriteSource(&c, std::ptr::null())?;
        out.Commit()?;
        e.Commit()
    } };
    write().and_then(|()| std::fs::rename(&part, to).map_err(|e| windows::core::Error::new(E_FAIL, e.to_string()))).inspect_err(|_| { let _ = std::fs::remove_file(&part); })
}

/// Shell properties, localised. Needs COM.
pub fn about(p: &Path) -> Vec<(&'static str, String)> {
    const fn key(g: u128, pid: u32) -> PROPERTYKEY { PROPERTYKEY { fmtid: GUID::from_u128(g), pid } }
    use windows::Win32::Storage::EnhancedStorage::*;
    const LIST: [(&str, PROPERTYKEY); 18] = [
        ("Title", PKEY_Title), ("Artist", PKEY_Music_Artist), ("Album", PKEY_Music_AlbumTitle), ("Year", PKEY_Media_Year), ("Length", PKEY_Media_Duration),
        ("Pixels", key(0x6444048f_4c8b_11d1_8b70_080036b11a03, 13)), ("Width", PKEY_Video_FrameWidth), ("Height", PKEY_Video_FrameHeight), ("Frames", PKEY_Video_FrameRate), ("Data rate", PKEY_Audio_EncodingBitrate),
        ("Taken", PKEY_Photo_DateTaken), ("Camera", PKEY_Photo_CameraModel), ("Exposure", PKEY_Photo_ExposureTime), ("Aperture", PKEY_Photo_FNumber), ("ISO", PKEY_Photo_ISOSpeed), ("Focal length", PKEY_Photo_FocalLength),
        ("Type", PKEY_ItemTypeText), ("Size", PKEY_Size),
    ];
    let Ok(i) = (unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(p), None) }) else { return vec![] };
    LIST.iter().filter_map(|(name, k)| unsafe {
        let v = i.GetProperty(k).ok()?;
        // Dates look the same in all tools
        if v.Anonymous.Anonymous.vt == VT_FILETIME { let t = v.Anonymous.Anonymous.Anonymous.filetime; return Some((*name, crate::files::list::time_text((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64))); }
        let t = PSFormatForDisplayAlloc(k, &v, PDFF_DEFAULT).ok()?;
        let s = PCWSTR(t.0).to_string().unwrap_or_default();
        CoTaskMemFree(Some(t.0 as _));
        // Strip Windows' left-to-right marks
        let s: String = s.chars().filter(|c| !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}')).collect();
        (!s.trim().is_empty()).then(|| (*name, s.trim().to_string()))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } }
    #[test]
    fn turning_and_shrinking() {
        ready();
        let data: Vec<u8> = (1..=6u8).flat_map(|n| [n, 0, 0, 255]).collect();
        let p: Raw = (3, 2, &data);
        let blue = |p: &Pixels| p.data.chunks_exact(4).map(|c| c[0]).collect::<Vec<_>>();
        let r = turned(p, WICBitmapTransformRotate90).unwrap();
        assert_eq!(((r.w, r.h), blue(&r)), ((2, 3), vec![4, 1, 5, 2, 6, 3]));
        assert_eq!(blue(&turned(p, WICBitmapTransformFlipHorizontal).unwrap()), [3, 2, 1, 6, 5, 4]);
        let t = |a: WICBitmapTransformOptions| blue(&turned(p, WICBitmapTransformOptions(a.0 | WICBitmapTransformFlipHorizontal.0)).unwrap());
        assert_eq!((t(WICBitmapTransformRotate270), t(WICBitmapTransformRotate90)), (vec![1, 4, 2, 5, 3, 6], vec![6, 3, 5, 2, 4, 1]));
        let s = smaller((400, 200, &vec![255; 400 * 200 * 4]), 40, 20).unwrap();
        assert!((s.w, s.h) == (40, 20) && s.data.iter().all(|b| *b > 250));
    }
    /// A picture with a colour for each place, turned in every way: the same part comes out of the file and out of the memory
    #[test]
    fn a_part_of_a_turned_picture() {
        ready();
        let (w, h) = (48u32, 32u32);
        let data: Vec<u8> = (0..w * h).flat_map(|n| [(n % w / 8 * 40) as u8, (n / w / 8 * 60) as u8, 90, 255]).collect();
        let d = std::env::temp_dir().join(format!("hyper-part-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.png");
        save((w, h, &data), &p).unwrap();
        let turn = |p: Raw, t: i32| if t == 0 { Pixels { w: p.0, h: p.1, data: p.2.to_vec() } } else { turned(p, WICBitmapTransformOptions(t)).unwrap() };
        let all: Vec<i32> = [0, 8, 16, 24].into_iter().flat_map(|f| (0..4).map(move |r| f | r)).collect();
        for a in &all { for b in &all {
            let one = turn((w, h, &data), *a);
            let two = turn((one.w, one.h, &one.data), *b);
            let same = turn((w, h, &data), both(*a, *b));
            assert!((two.w, two.h) == (same.w, same.h) && two.data == same.data, "{a} then {b}");
        } }
        for t in all {
            let seen = turn((w, h, &data), t);
            let q = part(&p, t, [0.25, 0.5, 0.75, 1.0], 0).unwrap();
            assert_eq!((q.w, q.h), (seen.w / 2, seen.h / 2), "{t}");
            for y in 0..q.h { for x in 0..q.w { let (i, k) = (((y * q.w + x) * 4) as usize, (((y + seen.h / 2) * seen.w + x + seen.w / 4) * 4) as usize); assert_eq!(q.data[i..i + 4], seen.data[k..k + 4], "{t} at {x}, {y}"); } }
        }
        let q = part(&p, 1, [0.0, 0.0, 1.0, 1.0], 24).unwrap();
        assert_eq!((q.w, q.h), (16, 24));
        for a in [[0.999, 0.999, 1.0, 1.0], [0.0, 0.0, 0.001, 0.001], [1.0, 1.0, 1.0, 1.0]] { let q = part(&p, 0, a, 0).unwrap(); assert_eq!((q.w, q.h), (1, 1), "never nothing"); }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no unfinished file");
        // A folder that is not there: said, and nothing is left
        assert!(save((w, h, &data), &d.join("gone").join("a.png")).is_err());
        std::fs::create_dir(d.join("b.png")).unwrap();
        assert!(save((w, h, &data), &d.join("b.png")).is_err() && std::fs::read_dir(&d).unwrap().count() == 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// What becomes of every file in AB_FOLDER, with its time and the memory at the most. AB_PICTURES: saves what is seen.
    #[test]
    #[ignore = "needs pictures, the more broken the better"]
    fn every_file() {
        use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        ready();
        let Some(d) = std::env::var_os("AB_FOLDER") else { return };
        let mut l: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_file()).collect();
        l.sort();
        for p in l { for room in [Some((1920, 1080)), None] {
            let t = std::time::Instant::now();
            let r = read_for(&p, room, &|| true);
            let ms = t.elapsed().as_millis();
            let mut m = PROCESS_MEMORY_COUNTERS::default();
            unsafe { let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size_of_val(&m) as u32); }
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            println!("{name} {}: {} in {ms} ms, so far at most {} MB", if room.is_some() { "for the screen" } else { "whole" }, match &r { Ok(r) => format!("{} x {} as {} x {}{}{}", r.real.0, r.real.1, r.film[0].0.w, r.film[0].0.h, if r.moves { ", moves" } else { "" }, if r.clear { ", clear" } else { "" }), Err(e) => e.replace('\n', " ") }, m.PeakPagefileUsage >> 20);
            if room.is_some() && let (Ok(r), Some(to)) = (r, std::env::var_os("AB_PICTURES")) { let q = &r.film[0].0; let _ = save((q.w, q.h, &q.data), &Path::new(&to).join(format!("pic-{name}.png"))); }
        } }
    }
    /// `exchanged.icc` is a profile whose red is green and the other way round: nobody can miss whether it counts
    #[test]
    fn colours_of_the_file() {
        ready();
        let d = std::env::temp_dir().join(format!("hyper-colours-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.png");
        let data = [40u8, 60, 200, 255].repeat(64 * 64);
        for (n, profile) in [None, Some(&include_bytes!("exchanged.icc")[..]), Some(&b"no profile at all"[..])].into_iter().enumerate() {
            save((64, 64, &data), &p).unwrap();
            if let Some(b) = profile {
                // A PNG with a chunk for it, the way every program writes it
                unsafe {
                    let f = factory().unwrap();
                    let (s, e) = (f.CreateStream().unwrap(), f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap());
                    s.InitializeFromFilename(&HSTRING::from(p.as_os_str()), GENERIC_WRITE.0).unwrap();
                    e.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
                    let (mut out, mut bag) = (None, None);
                    e.CreateNewFrame(&mut out, &mut bag).unwrap();
                    let out = out.unwrap();
                    out.Initialize(bag.as_ref()).unwrap();
                    out.SetSize(64, 64).unwrap();
                    let c = f.CreateColorContext().unwrap();
                    if c.InitializeFromMemory(b).is_ok() { let _ = out.SetColorContexts(&[Some(c)]); }
                    out.SetPixelFormat(&mut GUID_WICPixelFormat32bppBGRA.clone()).unwrap();
                    out.WriteSource(&memory(&f, (64, 64, &data)).unwrap(), std::ptr::null()).unwrap();
                    out.Commit().unwrap();
                    e.Commit().unwrap();
                }
            }
            let q = &read(&p).unwrap().film[0].0;
            let c = &q.data[..4];
            let want: [u8; 4] = if n == 1 { [40, 200, 60, 255] } else { [40, 60, 200, 255] };
            assert!(c.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 6), "{n}: {c:?}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn not_larger_than_needed() {
        ready();
        let d = std::env::temp_dir().join(format!("hyper-room-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let q = crate::ui::wall::paint("peaks", 3000, 2000, 3, crate::ui::wall::BLACK);
        for n in ["a.jpg", "a.png"] {
            save((q.w, q.h, &q.data), &d.join(n)).unwrap();
            let r = read_for(&d.join(n), Some((600, 1000)), &|| true).unwrap();
            assert_eq!((r.film[0].0.w, r.film[0].0.h, r.real), (600, 400, (3000, 2000)));
            // The strips fit together: like the whole one, made smaller afterwards
            let all = read(&d.join(n)).unwrap();
            let same = smaller((3000, 2000, &all.film[0].0.data), 600, 400).unwrap();
            let row = |p: &Pixels, y: usize| p.data[y * 2400..(y + 1) * 2400].iter().map(|b| *b as u64).collect::<Vec<_>>();
            let far: Vec<u64> = (0..400).map(|y| row(&r.film[0].0, y).iter().zip(row(&same, y)).map(|(a, b)| a.abs_diff(b)).sum::<u64>() / 2400).collect();
            assert!(far.iter().all(|f| *f < 12) && far.iter().sum::<u64>() / 400 < 4, "{n}: {far:?}");
            assert!(read_for(&d.join(n), None, &|| false).is_err());
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Three frames: a white one, a black square that goes again, a black square that brings back what was before
    #[test]
    fn an_animation_without_end() {
        ready();
        let d = std::env::temp_dir().join(format!("hyper-reel-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.gif");
        // Frames of one colour. LZW: clear, the colour once or as often as there are points, end
        let frame = |x: u8, y: u8, w: u8, h: u8, after: u8, wait: u8, white: bool| {
            let mut bits: Vec<bool> = vec![];
            let mut put = |v: u8| bits.extend((0..3).map(|k| v >> k & 1 == 1));
            for _ in 0..w as usize * h as usize { put(4); put(white as u8); }
            put(5);
            let b: Vec<u8> = bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |a, (k, v)| a | (*v as u8) << k)).collect();
            [&[0x21, 0xF9, 4, after << 2, wait, 0, 0, 0, 0x2C, x, 0, y, 0, w, 0, h, 0, 0, 2, b.len() as u8][..], &b, &[0]].concat()
        };
        let head = [&b"GIF89a"[..], &[8, 0, 8, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]].concat();
        std::fs::write(&p, [&head[..], &frame(0, 0, 8, 8, 1, 5, true), &frame(0, 0, 4, 4, 2, 0, false), &frame(4, 4, 4, 4, 3, 7, false), &[0x3B]].concat()).unwrap();
        let mut r = Reel::open(&p).unwrap();
        let look = |p: &Pixels| [(1, 1), (6, 6), (6, 1)].map(|(x, y): (usize, usize)| { let i = (y * 8 + x) * 4; (p.data[i], p.data[i + 3]) });
        for _ in 0..3 { for (want, ms) in [([(255, 255), (255, 255), (255, 255)], 50), ([(0, 255), (255, 255), (255, 255)], 100), ([(0, 0), (0, 255), (255, 255)], 70)] { let (p, wait) = r.next().unwrap(); assert_eq!((look(&p), wait), (want, ms)); } }
        drop(r);
        let first = read(&p).unwrap();
        assert!(first.film.len() == 1 && first.moves && first.real == (8, 8) && !first.clear);
        // Cut off in the middle: what is there goes round
        let b = std::fs::read(&p).unwrap();
        std::fs::write(&p, &b[..b.len() - 14]).unwrap();
        if let Some(mut r) = Reel::open(&p) { for _ in 0..9 { r.next(); } }
        // A frame that lies outside of the picture and wants its place empty afterwards
        const BITS: &[u8] = b"\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x0C\xC30\x05\x00";
        let whole = [b"!\xF9\x04\x04\x05\0\0\0,\0\0\0\0\x08\0\x08\0\0\x021", BITS].concat();
        std::fs::write(&p, [&b"GIF89a\x08\0\x08\0\x81\0\0\0\0\0\xFF\0\0\0\xFF\0\0\0\xFF"[..], &whole, b"!\xF9\x04\x08\x05\0\0\0,\xC8\0\x06\0\x04\0\x02\0\0\x02\x07\x0C\xC30\x0C\xC30\x05\0", &whole, b";"].concat()).unwrap();
        let mut r = Reel::open(&p).unwrap();
        for _ in 0..7 { assert_eq!(r.next().map(|(p, ms)| (p.w, p.h, ms)), Some((8, 8, 50))); }
        drop(r);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn what_is_no_picture_is_said_in_words() {
        ready();
        let d = std::env::temp_dir().join(format!("hyper-view-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("no.png"), "nothing").unwrap();
        std::fs::write(d.join("no.heic"), "nothing").unwrap();
        assert!(read(&d.join("no.png")).err().unwrap().contains("damaged") && read(&d.join("no.heic")).err().unwrap().contains("HEIF Image Extension") && read(&d.join("missing.png")).err().unwrap().contains("not there"));
        std::fs::remove_dir_all(&d).unwrap();
        let r = read(Path::new(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg")).unwrap();
        assert!(r.film.len() == 1 && r.real.0 > 1000 && !r.clear);
        assert!(about(Path::new(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg")).iter().any(|a| a.0 == "Size"));
    }
}
