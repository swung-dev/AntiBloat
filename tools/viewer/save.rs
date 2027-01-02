//! Writes a copy of a clip as MP4, with everything hidden that the plan names. Windows decodes and encodes.
use super::{blur::{self, Plan}, play};
use std::{path::Path, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
use windows::{
    Win32::{Foundation::*, Media::MediaFoundation::*, System::Com::{COINIT_MULTITHREADED, CoInitializeEx}},
    core::{GUID, HSTRING, IUnknown, Interface, PCWSTR},
};

const SECOND: f64 = 1e7;
/// Why there is no copy, in words
pub struct No(pub String);
impl From<windows::core::Error> for No { fn from(e: windows::core::Error) -> No { No(e.message().trim().to_string()) } }

fn notes(n: u32) -> windows::core::Result<IMFAttributes> { unsafe { let mut a = None; MFCreateAttributes(&mut a, n)?; a.ok_or(E_FAIL.into()) } }
fn kind(major: &GUID, sub: &GUID) -> windows::core::Result<IMFMediaType> { unsafe { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, major)?; t.SetGUID(&MF_MT_SUBTYPE, sub)?; Ok(t) } }
fn pair(t: &IMFMediaType, k: &GUID) -> Option<(u32, u32)> { let v = unsafe { t.GetUINT64(k) }.ok()?; Some(((v >> 32) as u32, v as u32)).filter(|v| v.0 > 0 && v.1 > 0) }
fn pack((a, b): (u32, u32)) -> u64 { (a as u64) << 32 | b as u64 }

/// The part of a decoded picture that is seen. Decoders add lines below it.
#[derive(Clone, Copy)]
struct Part { x: usize, y: usize, w: usize, h: usize }
fn part(t: &IMFMediaType) -> Result<Part, No> {
    let (w, h) = pair(t, &MF_MT_FRAME_SIZE).ok_or(No("This clip has no picture.".into()))?;
    let mut a = MFVideoArea::default();
    let there = unsafe { t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, std::slice::from_raw_parts_mut(&mut a as *mut _ as *mut u8, size_of::<MFVideoArea>()), None) }.is_ok() && a.Area.cx > 1 && a.Area.cy > 1;
    let whole = Part { x: 0, y: 0, w: w as usize, h: h as usize };
    let p = if there { Part { x: a.OffsetX.value.max(0) as usize, y: a.OffsetY.value.max(0) as usize, w: a.Area.cx as usize, h: a.Area.cy as usize } } else { whole };
    // What the file says about itself can be wrong
    let p = if p.x + p.w <= whole.w && p.y + p.h <= whole.h { p } else { whole };
    // Colours come for two points at a time
    Ok(Part { x: p.x & !1, y: p.y & !1, w: p.w & !1, h: p.h & !1 })
}
/// Takes the picture out of the decoder's memory, or the graphics card's
fn take(s: &IMFSample, p: Part, out: &mut [u8]) -> Result<(), No> {
    assert!(out.len() >= p.w * p.h * 3 / 2);
    unsafe {
        let b = if s.GetBufferCount()? == 1 { s.GetBufferByIndex(0)? } else { s.ConvertToContiguousBuffer()? };
        let mut lines = |first: *const u8, line: usize, all: usize| {
            let rows = all * 2 / 3 / line.max(1);
            if line < p.x + p.w || rows < p.y + p.h { return Err(No("Windows gave a picture of an unknown shape.".into())); }
            for y in 0..p.h { std::ptr::copy_nonoverlapping(first.add((p.y + y) * line + p.x), out.as_mut_ptr().add(y * p.w), p.w); }
            for y in 0..p.h / 2 { std::ptr::copy_nonoverlapping(first.add((rows + p.y / 2 + y) * line + p.x), out.as_mut_ptr().add((p.h + y) * p.w), p.w); }
            Ok(())
        };
        let (mut first, mut line, mut start, mut all) = (std::ptr::null_mut(), 0, std::ptr::null_mut(), 0);
        let d: IMF2DBuffer2 = b.cast()?;
        d.Lock2DSize(MF2DBuffer_LockFlags_Read, &mut first, &mut line, &mut start, &mut all)?;
        let r = lines(first, line.max(0) as usize, all as usize);
        let _ = d.Unlock2D();
        r
    }
}
/// Memory for the writer
fn sample(at: i64, long: i64, many: usize, fill: impl FnOnce(&mut [u8]) -> Result<(), No>) -> Result<IMFSample, No> {
    unsafe {
        let (b, s, mut p) = (MFCreateMemoryBuffer(many as u32)?, MFCreateSample()?, std::ptr::null_mut());
        b.Lock(&mut p, None, None)?;
        let r = fill(std::slice::from_raw_parts_mut(p, many));
        let _ = b.Unlock();
        r?;
        b.SetCurrentLength(many as u32)?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(at)?;
        s.SetSampleDuration(long)?;
        Ok(s)
    }
}

struct Sound { from: u32, to: u32, /** Bytes of one moment, all channels */ block: usize, rate: i64 }

/// The type of the pictures, as they go in and as they are written
fn picture_types(seen: &IMFMediaType, p: Part, own: &IMFMediaType) -> windows::core::Result<(IMFMediaType, IMFMediaType)> {
    unsafe {
        let rate = pair(own, &MF_MT_FRAME_RATE).or(pair(seen, &MF_MT_FRAME_RATE)).unwrap_or((30, 1));
        let fps = (rate.0 as f64 / rate.1 as f64).clamp(1.0, 240.0);
        // Not smaller than the clip was, and enough for its size where another format did with less
        let was = own.GetUINT32(&MF_MT_AVG_BITRATE).unwrap_or(0) as f64;
        let bits = (was * 1.2).max((p.w * p.h) as f64 * fps.min(60.0) * 0.09).clamp(4e5, 1.2e8) as u32;
        let large = p.w.max(p.h) > 4096;
        let (to, put) = (kind(&MFMediaType_Video, if large { &MFVideoFormat_HEVC } else { &MFVideoFormat_H264 })?, kind(&MFMediaType_Video, &MFVideoFormat_NV12)?);
        for t in [&to, &put] {
            t.SetUINT64(&MF_MT_FRAME_SIZE, pack((p.w as u32, p.h as u32)))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, pack(rate))?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(pair(seen, &MF_MT_PIXEL_ASPECT_RATIO).unwrap_or((1, 1))))?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            for k in [&MF_MT_YUV_MATRIX, &MF_MT_VIDEO_PRIMARIES, &MF_MT_TRANSFER_FUNCTION, &MF_MT_VIDEO_NOMINAL_RANGE] { if let Ok(v) = seen.GetUINT32(k) { t.SetUINT32(k, v)?; } }
        }
        put.SetUINT32(&MF_MT_DEFAULT_STRIDE, p.w as u32)?;
        to.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
        if !large { to.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?; }
        Ok((put, to))
    }
}
/// AAC in stereo or mono. The other way round for the reader.
fn sound_types(own: &IMFMediaType) -> windows::core::Result<(IMFMediaType, IMFMediaType, usize, u32)> {
    unsafe {
        let many = own.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(2).clamp(1, 2);
        let rate = own.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).ok().filter(|r| [44100, 48000].contains(r)).unwrap_or(48000);
        let (put, to) = (kind(&MFMediaType_Audio, &MFAudioFormat_PCM)?, kind(&MFMediaType_Audio, &MFAudioFormat_AAC)?);
        for t in [&put, &to] { t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, many)?; t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?; }
        put.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, many * 2)?;
        put.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, many * 2 * rate)?;
        to.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000)?;
        Ok((put, to, many as usize * 2, rate))
    }
}

/// `card`: with the graphics card. `false`: stopped by `told`, which hears how far it is.
fn copy(from: &Path, to: &Path, plan: &Plan, card: bool, told: &dyn Fn(f32) -> bool) -> Result<bool, No> {
    unsafe {
        let how = notes(4)?;
        how.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        if card { how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?; how.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &play::card()?.1.cast::<IUnknown>()?)?; }
        // As a byte stream, because # and % would break a URL
        let file = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(from))?;
        let reader = MFCreateSourceReaderFromByteStream(&file, &how)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;

        let how = notes(3)?;
        how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card as u32)?;
        let file = MFCreateFile(MF_ACCESSMODE_READWRITE, MF_OPENMODE_DELETE_IF_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(to))?;
        let writer = MFCreateSinkWriterFromURL(PCWSTR::null(), &file, &how)?;

        let (mut film, mut sounds) = (None, vec![]);
        for n in 0.. {
            let Ok(own) = reader.GetNativeMediaType(n, 0) else { break };
            match own.GetMajorType()? {
                t if t == MFMediaType_Video && film.is_none() => {
                    reader.SetStreamSelection(n, true)?;
                    reader.SetCurrentMediaType(n, None, &kind(&MFMediaType_Video, &MFVideoFormat_NV12)?)?;
                    let seen = reader.GetCurrentMediaType(n)?;
                    let p = part(&seen)?;
                    let (put, out) = picture_types(&seen, p, &own)?;
                    // Clips of phones often lie on their side, and say so
                    let turned = own.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0);
                    out.SetUINT32(&MF_MT_VIDEO_ROTATION, turned)?;
                    let to = writer.AddStream(&out)?;
                    // Pictures that depend on later ones would start one picture after the sound
                    let how = notes(1)?;
                    how.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0)?;
                    writer.SetInputMediaType(to, &put, &how)?;
                    let rate = pair(&put, &MF_MT_FRAME_RATE).unwrap_or((30, 1));
                    film = Some((n, to, p, turned / 90, (SECOND * rate.1 as f64 / rate.0 as f64) as i64));
                }
                t if t == MFMediaType_Audio && !plan.mute => {
                    let (put, out, block, rate) = sound_types(&own)?;
                    reader.SetStreamSelection(n, true)?;
                    reader.SetCurrentMediaType(n, None, &put).map_err(|_| No("Windows cannot read the sound of this clip. Turn the sound off to save it without.".into()))?;
                    let to = writer.AddStream(&out)?;
                    writer.SetInputMediaType(to, &put, None)?;
                    sounds.push(Sound { from: n, to, block, rate: rate as i64 });
                }
                _ => {}
            }
        }
        let (film, to, mut p, turned, usual) = film.ok_or(No("This clip has no picture.".into()))?;
        let long = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok().and_then(|v| u64::try_from(&v).ok()).unwrap_or(0) as f64;
        let (start, end) = ((plan.from * SECOND) as i64, if plan.to.is_finite() { (plan.to * SECOND) as i64 } else { i64::MAX });
        if start > 0 { reader.SetCurrentPosition(&GUID::zeroed(), &start.into())?; }
        writer.BeginWriting()?;
        // A picture is seen until the next one comes, whatever length the file gives it. So each waits for the next one: an area that begins in between has to hide it as well. `false`: it is over before the start.
        type Held = (IMFSample, i64, i64, Part);
        let write = |(s, at, long, p): Held, next: Option<i64>| -> Result<bool, No> {
            let lasts = next.map(|n| n - at).filter(|l| *l > 0).unwrap_or(long);
            // A ten-thousandth of a second is a rounding error, here and at the end
            if at + lasts <= start + 1000 { return Ok(false); }
            let t = (at - start).max(0);
            let s = sample(t, (at + lasts).min(end) - start - t, p.w * p.h * 3 / 2, |d| { take(&s, p, d)?; blur::hide_nv12(d, (p.w, p.h), &plan.areas, at as f64 / SECOND, lasts as f64 / SECOND, turned); Ok(()) })?;
            writer.WriteSample(to, &s)?;
            Ok(true)
        };
        let mut run = || {
            // Every stream and how far it is
            let mut left: Vec<(u32, i64)> = std::iter::once(film).chain(sounds.iter().map(|s| s.from)).map(|n| (n, 0)).collect();
            let mut pictures = 0;
            let mut held: Option<Held> = None;
            // Always the one that is behind, so that picture and sound lie together in the file
            while let Some(k) = (0..left.len()).min_by_key(|k| left[*k].1) {
                let (n, mut flags, mut at, mut s) = (left[k].0, 0, 0, None);
                reader.ReadSample(n, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s))?;
                let flags = MF_SOURCE_READER_FLAG(flags as i32);
                if flags.contains(MF_SOURCE_READERF_ERROR) { return Err(No("The clip is damaged.".into())); }
                let sound = sounds.iter().find(|s| s.from == n);
                if flags.contains(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) && n == film { let new = part(&reader.GetCurrentMediaType(n)?)?; if (new.w, new.h) != (p.w, p.h) { return Err(No("The picture changes its size in the middle of this clip.".into())); } p = new; }
                if flags.contains(MF_SOURCE_READERF_ENDOFSTREAM) || s.is_some() && at >= end - 1000 {
                    left.remove(k);
                    if n == film && let Some(h) = held.take() { pictures += write(h, s.is_some().then_some(at))? as usize; }
                    writer.NotifyEndOfSegment(sound.map_or(to, |s| s.to))?;
                    continue;
                }
                left[k].1 = left[k].1.max(at);
                let Some(s) = s else { continue };
                let lasts = s.GetSampleDuration().ok().filter(|d| *d > 0).unwrap_or(usual);
                if let Some(o) = sound {
                    if at + lasts <= start + 1000 { continue; }
                    let b = s.ConvertToContiguousBuffer()?;
                    let (mut from, mut many) = (std::ptr::null_mut(), 0);
                    b.Lock(&mut from, None, Some(&mut many))?;
                    let all = std::slice::from_raw_parts(from, many as usize);
                    let place = |t: i64| ((t.max(0) as i128 * o.rate as i128 / SECOND as i128) as usize * o.block).min(all.len());
                    let (a, z) = (place(start - at), if end == i64::MAX { all.len() } else { place(end - at) });
                    let r = if a < z { sample((at - start).max(0), ((z - a) / o.block) as i64 * SECOND as i64 / o.rate, z - a, |d| { d.copy_from_slice(&all[a..z]); Ok(()) }).map(Some) } else { Ok(None) };
                    let _ = b.Unlock();
                    if let Some(s) = r? { writer.WriteSample(o.to, &s)?; }
                    continue;
                }
                if let Some(h) = held.replace((s, at, lasts, p)) { pictures += write(h, Some(at))? as usize; }
                if !told(((at - start) as f64 / (long.min(end as f64) - start as f64).max(1.0)).clamp(0.0, 1.0) as f32) { return Ok(false); }
            }
            if pictures == 0 { return Err(No("There is no picture between the start and the end.".into())); }
            Ok(true)
        };
        let r = run();
        // Also when it was stopped: the encoder of NVIDIA crashes now and then when it is let go in the middle of its work
        let end = writer.Finalize();
        if matches!(r, Ok(true)) { end?; }
        r
    }
}

/// Blocks. `to` appears when everything is written. `false`: stopped.
pub fn save(from: &Path, to: &Path, plan: &Plan, told: &dyn Fn(f32) -> bool) -> Result<bool, String> {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    if !play::ready() { return Err(play::NONE.replace('\n', " ")); }
    // Each has its own unfinished file, because one that was stopped may still hold it for a moment
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let half = to.with_extension(format!("{}-{}.part", std::process::id(), MADE.fetch_add(1, SeqCst)));
    // The graphics card is faster, the processor can do more formats
    let r = copy(from, &half, plan, true, told).or_else(|e| { crate::log(&format!("clip: with the graphics card: {}", e.0)); copy(from, &half, plan, false, told) });
    let r = r.map_err(|e| { crate::log(&format!("clip: {}", e.0)); e.0 }).and_then(|done| if done { std::fs::rename(&half, to).map(|_| true).map_err(|e| e.to_string()) } else { Ok(false) });
    if !matches!(r, Ok(true)) { let _ = std::fs::remove_file(&half); }
    r
}

#[cfg(test)]
pub mod tests {
    use super::{super::blur::{Area, How}, *};
    use std::path::PathBuf;
    pub const FPS: i64 = 30;
    /// Squares of 8 points that move a little, and a tone on each sound track
    pub fn film(to: &Path, size: (usize, usize), seconds: i64, tracks: usize) { let one = SECOND as i64 / FPS; film_at(to, size, &(0..seconds * FPS).map(|n| (n * one, one)).collect::<Vec<_>>(), tracks) }
    /// `times`: moment and length of each picture
    pub fn film_at(to: &Path, (w, h): (usize, usize), times: &[(i64, i64)], tracks: usize) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            play::ready();
            let how = notes(1).unwrap();
            how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4).unwrap();
            let file = MFCreateFile(MF_ACCESSMODE_READWRITE, MF_OPENMODE_DELETE_IF_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(to)).unwrap();
            let writer = MFCreateSinkWriterFromURL(PCWSTR::null(), &file, &how).unwrap();
            let own = kind(&MFMediaType_Video, &MFVideoFormat_NV12).unwrap();
            own.SetUINT64(&MF_MT_FRAME_RATE, pack((FPS as u32, 1))).unwrap();
            let (put, out) = picture_types(&own, Part { x: 0, y: 0, w, h }, &own).unwrap();
            let film = writer.AddStream(&out).unwrap();
            // Each picture in its order, and a whole one every second
            let how = notes(2).unwrap();
            how.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0).unwrap();
            how.SetUINT32(&CODECAPI_AVEncMPVGOPSize, FPS as u32).unwrap();
            writer.SetInputMediaType(film, &put, &how).unwrap();
            let sounds: Vec<u32> = (0..tracks).map(|_| { let (put, out, ..) = sound_types(&kind(&MFMediaType_Audio, &MFAudioFormat_PCM).unwrap()).unwrap(); let n = writer.AddStream(&out).unwrap(); writer.SetInputMediaType(n, &put, None).unwrap(); n }).collect();
            writer.BeginWriting().unwrap();
            for (n, &(at, one)) in times.iter().enumerate() {
                let s = sample(at, one, w * h * 3 / 2, |d| { for (i, v) in d[..w * h].iter_mut().enumerate() { *v = if ((i % w + n) / 8 + i / w / 8).is_multiple_of(2) { 60 } else { 200 }; } d[w * h..].fill(128); Ok(()) }).ok().unwrap();
                writer.WriteSample(film, &s).unwrap();
                for (k, t) in sounds.iter().enumerate() { let many = 48000 / FPS as usize; let s = sample(at, one, many * 4, |d| { for (i, v) in d.chunks_exact_mut(4).enumerate() { let a = ((n * many + i) as f32 / 48000.0 * 440.0 * (k + 1) as f32 * std::f32::consts::TAU).sin(); let b = ((a * 9000.0) as i16).to_le_bytes(); v.copy_from_slice(&[b[0], b[1], b[0], b[1]]); } Ok(()) }).ok().unwrap(); writer.WriteSample(*t, &s).unwrap(); }
            }
            writer.Finalize().unwrap();
        }
    }
    /// Moment and brightness of every picture, and the seconds of every sound track
    pub fn seen(p: &Path) -> (Vec<(f64, Vec<u8>)>, Vec<f64>, (usize, usize)) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            play::ready();
            let how = notes(1).unwrap();
            how.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).unwrap();
            let r = MFCreateSourceReaderFromByteStream(&MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(p)).unwrap(), &how).unwrap();
            let (mut film, mut sounds, mut size) = (vec![], vec![], (0, 0));
            for n in 0.. {
                let Ok(own) = r.GetNativeMediaType(n, 0) else { break };
                r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).unwrap();
                r.SetStreamSelection(n, true).unwrap();
                r.SetCurrentPosition(&GUID::zeroed(), &0i64.into()).unwrap();
                let video = own.GetMajorType().unwrap() == MFMediaType_Video;
                r.SetCurrentMediaType(n, None, &if video { kind(&MFMediaType_Video, &MFVideoFormat_NV12).unwrap() } else { sound_types(&own).unwrap().0 }).unwrap();
                let mut last = 0.0;
                loop {
                    let (mut flags, mut at, mut s) = (0, 0, None);
                    r.ReadSample(n, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s)).unwrap();
                    if let Some(s) = s {
                        last = (at + s.GetSampleDuration().unwrap()) as f64 / SECOND;
                        if video { let q = part(&r.GetCurrentMediaType(n).unwrap()).ok().unwrap(); let mut d = vec![0; q.w * q.h * 3 / 2]; take(&s, q, &mut d).ok().unwrap(); d.truncate(q.w * q.h); size = (q.w, q.h); film.push((at as f64 / SECOND, d)); }
                    }
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
                }
                if !video { sounds.push(last); }
            }
            (film, sounds, size)
        }
    }
    /// Lowest and highest brightness in a part of the picture
    pub fn range(d: &[u8], w: usize, h: usize, r: [f32; 4]) -> (u8, u8) { let l = ((r[1] * h as f32) as usize..(r[3] * h as f32) as usize).flat_map(|y| d[y * w + (r[0] * w as f32) as usize..y * w + (r[2] * w as f32) as usize].iter().copied()); (l.clone().min().unwrap(), l.max().unwrap()) }

    #[test]
    #[ignore = "looks for a crash of the encoder, run a few at the same time"]
    fn stopped_again_and_again() {
        let d = std::env::temp_dir().join(format!("hyper-again-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        film(&d.join("a.mp4"), (640, 360), 2, 1);
        for n in 0..25 { assert_eq!(save(&d.join("a.mp4"), &d.join("b.mp4"), &Plan { mute: n % 2 == 0, ..Plan::new() }, &|p| p < 0.02 * n as f32), Ok(false)); }
        // Its threads go on for a moment
        std::thread::sleep(std::time::Duration::from_millis(500));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_copy_hides_cuts_and_keeps_the_rest() {
        let d = std::env::temp_dir().join(format!("hyper-clip-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (from, to) = (d.join("a # 100%.mp4"), d.join("a edited.mp4"));
        film(&from, (640, 360), 2, 2);
        let before = std::fs::read(&from).unwrap();
        let plan = Plan { areas: vec![Area { how: How::Black, ..Area::new([0.0, 0.0, 0.3, 0.3]) }, Area { from: 1.0, to: 1.2, strong: 0.8, ..Area::new([0.5, 0.5, 0.9, 0.9]) }], from: 0.5, to: 1.5, mute: false };
        let far = std::cell::Cell::new(0.0);
        assert_eq!(save(&from, &to, &plan, &|p| { assert!(p >= far.replace(p)); true }), Ok(true));
        let (l, sounds, (w, h)) = seen(&to);
        assert_eq!((l.len(), l[0].0, w, h), (30, 0.0, 640, 360));
        assert!(sounds.len() == 2 && sounds.iter().all(|s| (0.97..1.06).contains(s)), "{sounds:?}");
        assert!(far.get() > 0.9);
        for (t, p) in &l {
            let (black, blur, free) = (range(p, w, h, [0.01, 0.01, 0.29, 0.29]), range(p, w, h, [0.52, 0.52, 0.88, 0.88]), range(p, w, h, [0.4, 0.1, 0.9, 0.4]));
            assert!(black.1 < 30, "{t}: {black:?}");
            assert!(free.0 < 80 && free.1 > 180, "{t}: {free:?}");
            // In the clip it is half a second later
            let hidden = (0.47..0.73).contains(t);
            if hidden { assert!(blur.1 - blur.0 < 50, "{t}: {blur:?}"); }
            if !(0.44..0.76).contains(t) { assert!(blur.0 < 80 && blur.1 > 180, "{t}: {blur:?}"); }
        }
        assert_eq!(save(&from, &to, &Plan { mute: true, ..plan.clone() }, &|_| true), Ok(true));
        assert!(seen(&to).1.is_empty(), "no sound");
        std::fs::remove_file(&to).unwrap();
        assert_eq!(save(&from, &to, &plan, &|p| p < 0.3), Ok(false));
        assert!(save(&d.join("not there.mp4"), &to, &plan, &|_| true).is_err());
        std::fs::write(d.join("broken.mp4"), "broken").unwrap();
        assert!(save(&d.join("broken.mp4"), &to, &plan, &|_| true).is_err());
        assert!(save(&from, &to, &Plan { from: 9.0, ..Plan::new() }, &|_| true).is_err(), "nothing left");
        let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
        left.sort();
        assert_eq!(left, ["a # 100%.mp4", "broken.mp4"], "nothing unfinished stays");
        assert_eq!(std::fs::read(&from).unwrap(), before, "the original is as it was");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Films of the screen have a picture only when something changes. An area that begins while one stands still hides it too, and cutting in the middle of one keeps it.
    #[test]
    fn pictures_that_stand_for_seconds() {
        let d = std::env::temp_dir().join(format!("hyper-slow-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (from, to) = (d.join("a.mp4"), d.join("b.mp4"));
        let s = SECOND as i64;
        film_at(&from, (320, 200), &[(0, s), (s, 2 * s), (3 * s, s), (4 * s, s)], 0);
        let black = Area { how: How::Black, from: 2.0, to: 3.5, ..Area::new([0.0, 0.0, 1.0, 1.0]) };
        assert_eq!(save(&from, &to, &Plan { areas: vec![black.clone()], ..Plan::new() }, &|_| true), Ok(true));
        let (l, _, (w, h)) = seen(&to);
        let dark: Vec<bool> = l.iter().map(|p| range(&p.1, w, h, [0.0, 0.0, 1.0, 1.0]).1 < 40).collect();
        assert_eq!((l.len(), dark), (4, vec![false, true, true, false]), "{:?}", l.iter().map(|p| p.0).collect::<Vec<_>>());
        assert_eq!(save(&from, &to, &Plan { from: 1.5, to: 3.5, ..Plan::new() }, &|_| true), Ok(true));
        let times: Vec<f64> = seen(&to).0.iter().map(|p| (p.0 * 100.0).round() / 100.0).collect();
        assert_eq!(times, [0.0, 1.5]);
        // Nothing about the clip or its author, no small picture
        let b = std::fs::read(&to).unwrap();
        for tag in [&b"covr"[..], b"thmb", b"XMP_", b"\xFF\xD8\xFF"] { assert!(!b.windows(tag.len()).any(|w| w == tag), "{tag:?}"); }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Every clip in AB_FOLDER, copies go to its folder "out"
    #[test]
    #[ignore = "needs real clips"]
    fn every_kind() {
        let Some(d) = std::env::var_os("AB_FOLDER").map(PathBuf::from) else { return };
        std::fs::create_dir_all(d.join("out")).unwrap();
        let only = std::env::var("AB_ONLY").unwrap_or_default();
        for p in std::fs::read_dir(&d).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_file() && p.to_string_lossy().contains(&only)) {
            for card in [true, false] {
                let plan = Plan { areas: vec![Area { how: How::Black, ..Area::new([0.0, 0.0, 0.5, 0.25]) }, Area::new([0.5, 0.5, 1.0, 1.0])], from: 1.0, to: 3.0, mute: false };
                let to = d.join("out").join(format!("{}-{}.mp4", p.file_name().unwrap().to_string_lossy(), if card { "card" } else { "plain" }));
                unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                play::ready();
                let t = std::time::Instant::now();
                let r = copy(&p, &to, &plan, card, &|_| true);
                println!("{} card {card}: {:?} in {:.2} s", p.file_name().unwrap().to_string_lossy(), r.map_err(|e| e.0), t.elapsed().as_secs_f64());
            }
        }
    }
}
