//! Image decoding and encoding through WIC.
use crate::sys::media::Pixels;
use std::path::Path;
use windows::{
    Win32::{Foundation::*, Graphics::Imaging::*, System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, StructuredStorage::PROPVARIANT}, Variant::{VT_UI1, VT_UI2}}, UI::Shell::{IShellItem2, PropertiesSystem::*, SHCreateItemFromParsingName}},
    core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, w},
};

/// Larger pictures are scaled down while decoding: 24 megapixels take 92 MB
const MOST: f64 = 24e6;
/// Memory limit for animations, further frames are dropped
const FILM: usize = 192 << 20;

/// `film`: frames with their duration in ms. Stills have one.
pub struct Read { pub film: Vec<(Pixels, u32)>, /** Original size, after rotation */ pub real: (u32, u32), pub clear: bool }

pub fn factory() -> windows::core::Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
fn number(r: &IWICMetadataQueryReader, name: &str) -> Option<u32> {
    unsafe {
        let mut v = PROPVARIANT::default();
        r.GetMetadataByName(&HSTRING::from(name), &mut v).ok()?;
        let u = &v.Anonymous.Anonymous;
        if u.vt == VT_UI2 { Some(u.Anonymous.uiVal as u32) } else if u.vt == VT_UI1 { Some(u.Anonymous.bVal as u32) } else { None }
    }
}
fn pixels(f: &IWICImagingFactory, s: &IWICBitmapSource) -> windows::core::Result<Pixels> {
    unsafe {
        let c = f.CreateFormatConverter()?;
        c.Initialize(s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 1 << 28 { return Err(E_FAIL.into()); }
        let mut data = vec![0u8; w as usize * h as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        Ok(Pixels { w, h, data })
    }
}
fn sized(f: &IWICImagingFactory, s: &IWICBitmapSource, w: u32, h: u32) -> windows::core::Result<IWICBitmapSource> { unsafe { let z = f.CreateBitmapScaler()?; z.Initialize(s, w.max(1), h.max(1), WICBitmapInterpolationModeFant)?; z.cast() } }

/// What the camera says about how it was held
fn turn_of(way: u32) -> i32 { match way { 2 => WICBitmapTransformFlipHorizontal.0, 3 => WICBitmapTransformRotate180.0, 4 => WICBitmapTransformFlipVertical.0, 5 => WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0, 6 => WICBitmapTransformRotate90.0, 7 => WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0, 8 => WICBitmapTransformRotate270.0, _ => 0 } }
/// Needs COM
pub fn read(p: &Path) -> Result<Read, String> {
    let work = || -> windows::core::Result<Read> {
        unsafe {
            let f = factory()?;
            let d = f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let n = d.GetFrameCount()?;
            if n > 1 && d.GetContainerFormat()? == GUID_ContainerFormatGif && let Some(r) = film(&f, &d, n) { return Ok(r); }
            // Largest image of an ICO
            let size = |i: u32| d.GetFrame(i).and_then(|x| { let (mut w, mut h) = (0, 0); x.GetSize(&mut w, &mut h)?; Ok(w * h) }).unwrap_or(0);
            let at = if d.GetContainerFormat()? == GUID_ContainerFormatIco { (0..n).max_by_key(|i| size(*i)).unwrap_or(0) } else { 0 };
            let frame = d.GetFrame(at)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            // EXIF orientation
            let way = frame.GetMetadataQueryReader().ok().and_then(|r| number(&r, "System.Photo.Orientation")).unwrap_or(1);
            let mut s: IWICBitmapSource = frame.cast()?;
            let all = w as f64 * h as f64;
            if all > MOST { let k = (MOST / all).sqrt(); s = sized(&f, &s, (w as f64 * k) as u32, (h as f64 * k) as u32)?; }
            // WIC flips before it rotates
            let turn = turn_of(way);
            let mut p = pixels(&f, &s)?;
            if turn != 0 { p = turned((p.w, p.h, &p.data), WICBitmapTransformOptions(turn)).ok_or(E_FAIL)?; }
            let clear = p.data.chunks_exact(4).any(|c| c[3] < 250);
            Ok(Read { film: vec![(p, 0)], real: if way > 4 { (h, w) } else { (w, h) }, clear })
        }
    };
    work().map_err(|_| if p.exists() { "This picture cannot be read. It is damaged, or Windows has no decoder for it.".into() } else { "This file is not there any more.".into() })
}
fn film(f: &IWICImagingFactory, d: &IWICBitmapDecoder, n: u32) -> Option<Read> {
    unsafe {
        let r = d.GetMetadataQueryReader().ok()?;
        let (w, h) = (number(&r, "/logscrdesc/Width")?, number(&r, "/logscrdesc/Height")?);
        if w == 0 || h == 0 || w as usize * h as usize * 8 > FILM { return None; }
        let (row, mut all) = (w as usize * 4, vec![0u8; w as usize * h as usize * 4]);
        let mut film: Vec<(Pixels, u32)> = vec![];
        for i in 0..n {
            if (film.len() + 1) * all.len() > FILM { break; }
            let x = d.GetFrame(i).ok()?;
            let m = x.GetMetadataQueryReader().ok()?;
            let (left, top) = (number(&m, "/imgdesc/Left").unwrap_or(0) as usize, number(&m, "/imgdesc/Top").unwrap_or(0) as usize);
            let (wait, after) = (number(&m, "/grctlext/Delay").unwrap_or(10), number(&m, "/grctlext/Disposal").unwrap_or(0));
            let p = pixels(f, &x.cast().ok()?).ok()?;
            let before = (after == 3).then(|| all.clone());
            let (pw, ph) = ((p.w as usize).min((w as usize).saturating_sub(left)), (p.h as usize).min((h as usize).saturating_sub(top)));
            for y in 0..ph { for x in 0..pw { let (a, b) = ((y * p.w as usize + x) * 4, (y + top) * row + (x + left) * 4); if p.data[a + 3] > 127 { all[b..b + 4].copy_from_slice(&p.data[a..a + 4]); } } }
            // Like browsers: a delay below 20 ms means 100 ms
            film.push((Pixels { w, h, data: all.clone() }, if wait < 2 { 100 } else { wait * 10 }));
            if after == 2 { for y in 0..ph { let b = (y + top) * row + left * 4; all[b..b + pw * 4].fill(0); } }
            if let Some(b) = before { all = b; }
        }
        let clear = film.first()?.0.data.chunks_exact(4).any(|c| c[3] < 250);
        Some(Read { film, real: (w, h), clear })
    }
}
type Raw<'a> = (u32, u32, &'a [u8]);
fn memory(f: &IWICImagingFactory, (w, h, data): Raw) -> windows::core::Result<IWICBitmap> { unsafe { f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, data) } }
/// High quality downscaling
pub fn smaller(p: Raw, w: u32, h: u32) -> Option<Pixels> { let f = factory().ok()?; let b = memory(&f, p).ok()?; pixels(&f, &sized(&f, &b.cast().ok()?, w, h).ok()?).ok() }
pub fn turned(p: Raw, how: WICBitmapTransformOptions) -> Option<Pixels> { unsafe { let f = factory().ok()?; let b = memory(&f, p).ok()?; let r = f.CreateBitmapFlipRotator().ok()?; r.Initialize(&b, how).ok()?; pixels(&f, &r.cast().ok()?).ok() } }

/// For editing: every pixel as it is in the file, 0xAARRGGBB, colours not multiplied with their opacity. Needs COM.
pub fn exact(from: Result<&Path, &[u8]>) -> windows::core::Result<(usize, usize, Vec<u32>)> {
    unsafe {
        let f = factory()?;
        let d = match from { Ok(p) => f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?, Err(b) => { let s = f.CreateStream()?; s.InitializeFromMemory(b)?; f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)? } };
        let (n, ico) = (d.GetFrameCount()?, d.GetContainerFormat()? == GUID_ContainerFormatIco);
        let size = |i: u32| d.GetFrame(i).and_then(|x| { let (mut w, mut h) = (0, 0); x.GetSize(&mut w, &mut h)?; Ok(w * h) }).unwrap_or(0);
        let frame = d.GetFrame(if ico { (0..n).max_by_key(|i| size(*i)).unwrap_or(0) } else { 0 })?;
        let turn = turn_of(frame.GetMetadataQueryReader().ok().and_then(|r| number(&r, "System.Photo.Orientation")).unwrap_or(1));
        let mut s: IWICBitmapSource = frame.cast()?;
        if turn != 0 { let r = f.CreateBitmapFlipRotator()?; r.Initialize(&f.CreateBitmapFromSource(&s, WICBitmapCacheOnLoad)?, WICBitmapTransformOptions(turn))?; s = r.cast()?; }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&s, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 { return Err(E_OUTOFMEMORY.into()); }
        let mut data = vec![0u32; w as usize * h as usize];
        c.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(data.as_mut_ptr() as *mut u8, data.len() * 4))?;
        Ok((w as usize, h as usize, data))
    }
}
/// The other way round, as a file in memory. `to`: ending in small letters.
pub fn packed((w, h, px): (usize, usize, &[u32]), to: &str, quality: f32) -> windows::core::Result<Vec<u8>> {
    use windows::Win32::System::Com::{STREAM_SEEK_SET, StructuredStorage::*};
    unsafe {
        let f = factory()?;
        let s = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let (kind, form) = match to { "jpg" | "jpeg" => (&GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR), "png24" => (&GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR), "bmp" => (&GUID_ContainerFormatBmp, GUID_WICPixelFormat24bppBGR), "tif" | "tiff" => (&GUID_ContainerFormatTiff, GUID_WICPixelFormat32bppBGRA), _ => (&GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA) };
        let e = f.CreateEncoder(kind, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let (mut out, mut bag) = (None, None);
        e.CreateNewFrame(&mut out, &mut bag)?;
        let out = out.ok_or(E_FAIL)?;
        if kind == &GUID_ContainerFormatJpeg && let Some(b) = &bag { let p = PROPBAG2 { pstrName: PWSTR(w!("ImageQuality").as_ptr() as _), ..Default::default() }; let _ = b.Write(1, &p, &windows::Win32::System::Variant::VARIANT::from(quality)); }
        out.Initialize(bag.as_ref())?;
        out.SetSize(w as u32, h as u32)?;
        let mut real = form;
        out.SetPixelFormat(&mut real)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&f.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppBGRA, w as u32 * 4, std::slice::from_raw_parts(px.as_ptr() as *const u8, px.len() * 4))?, &real, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        out.WriteSource(&c, std::ptr::null())?;
        out.Commit()?;
        e.Commit()?;
        let mut long = 0;
        s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_END, Some(&mut long))?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        let mut b = vec![0u8; long as usize];
        s.Read(b.as_mut_ptr() as _, b.len() as u32, None).ok()?;
        Ok(b)
    }
}

/// PNG by extension, otherwise JPEG. Writes a temp file and renames it. Needs COM.
pub fn save(p: Raw, to: &Path) -> windows::core::Result<()> {
    let (w, h, data) = p;
    let png = to.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let part = to.with_extension("part");
    unsafe {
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
        e.Commit()?;
    }
    std::fs::rename(part, to).map_err(|e| { windows::core::Error::new(E_FAIL, e.to_string()) })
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
    #[test]
    fn what_is_no_picture_is_said_in_words() {
        ready();
        let d = std::env::temp_dir().join(format!("antibloat-view-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("no.png"), "nothing").unwrap();
        assert!(read(&d.join("no.png")).is_err() && read(&d.join("missing.png")).err().unwrap().contains("not there"));
        std::fs::remove_dir_all(&d).unwrap();
        let r = read(Path::new(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg")).unwrap();
        assert!(r.film.len() == 1 && r.real.0 > 1000 && !r.clear);
        assert!(about(Path::new(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg")).iter().any(|a| a.0 == "Size"));
    }
}
