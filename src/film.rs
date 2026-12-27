//! A short film of an area of the screen, as MP4 through the encoder of Windows. A small sign shows how long it runs already, and ends it.
use crate::{config::cfg, ui::{draw::*, win::{self, DONE, View}}};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Media::{Audio::*, MediaFoundation::*}, System::Com::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::{HSTRING, Interface}};

const PACE: u32 = 30;
const MOST: Duration = Duration::from_secs(300);
/// 100 ns, as Media Foundation counts.
const SECOND: i64 = 10_000_000;

pub struct Writer { w: IMFSinkWriter, picture: u32, sound: Option<u32>, size: (u32, u32) }
impl Writer {
    /// Both sides have to be even numbers. Needs COM and Media Foundation.
    pub fn new(to: &Path, w: u32, h: u32, sound: bool) -> windows::core::Result<Writer> {
        unsafe {
            let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
            let mut set = None;
            MFCreateAttributes(&mut set, 1)?;
            let set = set.ok_or(E_FAIL)?;
            set.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            let s = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, &set)?;
            let video = |kind: &windows::core::GUID| -> windows::core::Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, kind)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?; t.SetUINT64(&MF_MT_FRAME_RATE, pair(PACE, 1))?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?; Ok(t) };
            let out = video(&MFVideoFormat_H264)?;
            // Letters on a screen need more than faces on a photo
            out.SetUINT32(&MF_MT_AVG_BITRATE, ((w * h) as f64 * PACE as f64 * 0.14).clamp(1.5e6, 24e6) as u32)?;
            let picture = s.AddStream(&out)?;
            let from = video(&MFVideoFormat_RGB32)?;
            from.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?; // from the upper line down
            s.SetInputMediaType(picture, &from, None)?;
            let sound = if sound {
                let form = |kind: &windows::core::GUID| -> windows::core::Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; t.SetGUID(&MF_MT_SUBTYPE, kind)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?; t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000)?; t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?; Ok(t) };
                let out = form(&MFAudioFormat_AAC)?;
                out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
                let n = s.AddStream(&out)?;
                let from = form(&MFAudioFormat_PCM)?;
                from.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                from.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192_000)?;
                s.SetInputMediaType(n, &from, None)?;
                Some(n)
            } else { None };
            s.BeginWriting()?;
            Ok(Writer { w: s, picture, sound, size: (w, h) })
        }
    }
    fn put(&self, stream: u32, data: &[u8], at: i64, long: i64) -> windows::core::Result<()> {
        unsafe {
            let b = MFCreateMemoryBuffer(data.len() as u32)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            b.Unlock()?;
            b.SetCurrentLength(data.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            self.w.WriteSample(stream, &s)
        }
    }
    pub fn picture(&self, data: &[u8], at: i64) -> windows::core::Result<()> { debug_assert_eq!(data.len(), (self.size.0 * self.size.1 * 4) as usize); self.put(self.picture, data, at, SECOND / PACE as i64) }
    /// Two channels of 48,000 values a second.
    pub fn sound(&self, l: &[i16], at: i64) -> windows::core::Result<()> { let Some(s) = self.sound else { return Ok(()) }; if l.is_empty() { return Ok(()); } self.put(s, unsafe { std::slice::from_raw_parts(l.as_ptr() as *const u8, l.len() * 2) }, at, l.len() as i64 / 2 * SECOND / 48_000) }
    pub fn end(self) -> windows::core::Result<()> { unsafe { self.w.Finalize() } }
}
/// What the PC plays, as long as `on`. Silence comes as nothing at all from Windows, so the time tells how much of it there was.
fn listen(on: &AtomicBool, to: &Mutex<Vec<i16>>) -> windows::core::Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let form = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &form, None)?;
        let from: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        while on.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(12));
            while from.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                from.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                if let Ok(mut l) = to.lock() { if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 { let k = l.len() + n as usize * 2; l.resize(k, 0); } else { l.extend_from_slice(std::slice::from_raw_parts(data as *const i16, n as usize * 2)); } }
                from.ReleaseBuffer(n)?;
            }
        }
        c.Stop()
    }
}
/// `area` in real dots of the desktop.
fn record(area: RECT, to: &Path, sound: bool, on: &Arc<AtomicBool>) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let (w, h) = fitting((area.right - area.left) as u32, (area.bottom - area.top) as u32);
        let mut s = Surface::default();
        s.size(w as i32, h as i32);
        let f = Writer::new(to, w, h, sound)?;
        let heard: Arc<Mutex<Vec<i16>>> = Arc::default();
        if sound { let (on, l) = (on.clone(), heard.clone()); std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); if let Err(e) = listen(&on, &l) { crate::log(&format!("sound of the film: {}", e.message())); } }); }
        let t = Instant::now();
        let (mut n, mut told) = (0u32, 0u64);
        while on.load(SeqCst) && t.elapsed() < MOST {
            let at = t.elapsed();
            s.take_screen(area.left, area.top);
            s.take_pointer(area.left, area.top);
            f.picture(s.raw(), (at.as_nanos() / 100) as i64)?;
            if sound {
                let mut l = heard.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
                // Behind the picture by more than a fifth of a second: it was silent
                let should = (at.as_millis() as u64 * 48).saturating_sub(9_600);
                let have = told + l.len() as u64 / 2;
                if have < should { let mut quiet = vec![0i16; ((should - have) * 2) as usize]; quiet.append(&mut l); l = quiet; }
                f.sound(&l, told as i64 * SECOND / 48_000)?;
                told += l.len() as u64 / 2;
            }
            n += 1;
            let next = Duration::from_nanos(n as u64 * 1_000_000_000 / PACE as u64);
            // Late ones are left out instead of piling up
            match next.checked_sub(t.elapsed()) { Some(d) => std::thread::sleep(d), None => n = (t.elapsed().as_nanos() as u64 * PACE as u64 / 1_000_000_000) as u32 }
        }
        on.store(false, SeqCst);
        f.end()?;
        let _ = MFShutdown();
        Ok(())
    }
}
/// Even numbers, and not more than the encoder takes.
fn fitting(w: u32, h: u32) -> (u32, u32) { ((w.min(4096) & !1).max(64), (h.min(2304) & !1).max(64)) }

/// The sign with the time, and the frame around what is filmed. Neither is on the film.
struct Sign { me: HWND, scale: f32, at: POINT, surface: Surface, since: Instant, on: Arc<AtomicBool>, hover: bool }
struct Frame;
impl View for Frame { fn message(&mut self, m: u32, _: WPARAM, _: LPARAM) -> Option<LRESULT> { (m == WM_NCHITTEST).then_some(LRESULT(HTTRANSPARENT as isize)) } }
impl Sign {
    fn paint(&mut self) {
        let k = self.scale;
        let s = self.since.elapsed().as_secs();
        self.surface.size((148.0 * k) as i32, (36.0 * k) as i32);
        self.surface.draw(k, |c| {
            let r = rect(0.5, 0.5, 147.0, 35.0);
            c.round(r, 17.5, Color(0x141414, 0.96));
            c.edge(r, 17.5, Color(0xFFFFFF, 0.16), 1.0);
            c.round(rect(13.0, 13.0, 10.0, 10.0), 5.0, Color(0xFF3B30, if s.is_multiple_of(2) { 1.0 } else { 0.45 }));
            c.text(&format!("{}:{:02}", s / 60, s % 60), rect(31.0, 0.0, 44.0, 36.0), medium(13.5), Color(0xFFFFFF, 1.0), Align::Left);
            let b = rect(80.0, 5.0, 62.0, 26.0);
            c.round(b, 13.0, Color(0xFFFFFF, if self.hover { 0.26 } else { 0.14 }));
            c.text("Stop", b, medium(12.5), Color(0xFFFFFF, 1.0), Align::Center);
        });
        self.surface.show(self.me, self.at.x, self.at.y, 1.0);
    }
}
impl View for Sign {
    fn message(&mut self, m: u32, _: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_TIMER => { self.paint(); if !self.on.load(SeqCst) { win::stop(self.me, 1); } }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => { if !self.hover { self.hover = true; self.paint(); } win::tell_when_left(self.me); }
            win::LEFT => { self.hover = false; self.paint(); }
            WM_LBUTTONDOWN if win::spot(l, self.scale).0 < 78.0 => unsafe { let _ = ReleaseCapture(); SendMessageW(self.me, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); let r = win::rect_of(self.me); self.at = POINT { x: r.left, y: r.top }; },
            WM_LBUTTONUP if win::spot(l, self.scale).0 >= 78.0 => self.on.store(false, SeqCst),
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> windows::core::PCWSTR { IDC_HAND }
}
fn place() -> PathBuf {
    let d = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Videos");
    let d = crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_Videos).unwrap_or(d).join("Screen films");
    let _ = std::fs::create_dir_all(&d);
    crate::files::ops::free(&d.join(format!("Film {}.mp4", crate::stamp().replace(':', "."))))
}
/// Films until somebody stops it. Comes back when the file is whole.
pub fn run(area: RECT, scale: f32) {
    let to = place();
    let on = Arc::new(AtomicBool::new(true));
    let mut style = win::floating("AntiBloat.Film");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    let s = win::screen_at(POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 }).all;
    let (w, h, gap) = ((148.0 * scale) as i32, (36.0 * scale) as i32, (10.0 * scale) as i32);
    let at = POINT { x: ((area.left + area.right - w) / 2).clamp(s.left + gap, s.right - w - gap), y: if area.bottom + h + 2 * gap < s.bottom { area.bottom + gap } else if area.top - h - gap > s.top { area.top - h - gap } else { area.bottom - h - gap } };
    let Ok((me, v)) = win::open(Sign { me: HWND::default(), scale, at, surface: Surface::default(), since: Instant::now(), on: on.clone(), hover: false }, style) else { return };
    let mut style = win::floating("AntiBloat.FilmEdge");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
    let edge = win::open(Frame, style).map(|x| x.0).unwrap_or_default();
    let mut f = Surface::default();
    let b = (3.0 * scale) as i32;
    f.size(area.right - area.left + 2 * b, area.bottom - area.top + 2 * b);
    f.draw(1.0, |c| c.edge(rect(b as f32 / 2.0, b as f32 / 2.0, (f.w - b) as f32, (f.h - b) as f32), 0.0, Color(0xFF3B30, 0.9), b as f32 * 0.8));
    f.show(edge, area.left - b, area.top - b, 1.0);
    unsafe { for h in [me, edge] { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); let _ = ShowWindow(h, SW_SHOWNA); } }
    { let mut v = v.borrow_mut(); v.me = me; v.paint(); }
    win::timer(me, 1, 500);
    let (o, p, sound, thread) = (on.clone(), to.clone(), cfg().on("film_sound"), unsafe { windows::Win32::System::Threading::GetCurrentThreadId() });
    std::thread::spawn(move || {
        let r = record(area, &p, sound, &o);
        o.store(false, SeqCst);
        if let Err(e) = &r { crate::log(&format!("film: {}", e.message())); let _ = std::fs::remove_file(&p); }
        crate::shell::filmed(r.is_ok().then_some(p));
        unsafe { let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)); }
    });
    win::run(|_| false);
    let _ = IMFSinkWriter::IID;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_the_encoder_takes() { assert_eq!([fitting(1921, 1081), fitting(3, 5), fitting(9000, 9000)], [(1920, 1080), (64, 64), (4096, 2304)]); }
    /// Two seconds of made-up pictures and a tone, read back by Windows.
    #[test]
    fn a_film_can_be_read_back() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let p = std::env::temp_dir().join(format!("antibloat-film-{}.mp4", std::process::id()));
            let (w, h) = (320u32, 200u32);
            let f = Writer::new(&p, w, h, true).unwrap();
            for n in 0..60u32 {
                // Red above, blue below, so that a film that stands on its head would be seen
                let d: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| if y < 100 { [0, 0, 200 + (x + n) as u8 % 50, 255] } else { [220, 0, 0, 255] })).collect();
                f.picture(&d, n as i64 * SECOND / 30).unwrap();
                let s: Vec<i16> = (0..1600).flat_map(|i| { let v = (((n * 1600 + i) as f32 * 0.0576).sin() * 9000.0) as i16; [v, v] }).collect();
                f.sound(&s, (n * 1600) as i64 * SECOND / 48_000).unwrap();
            }
            f.end().unwrap();
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_path()), None).unwrap();
            let mut set = None;
            MFCreateAttributes(&mut set, 1).unwrap();
            set.as_ref().unwrap().SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).unwrap();
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_path()), set.as_ref()).unwrap_or(r);
            let t = MFCreateMediaType().unwrap();
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).unwrap();
            let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            r.SetCurrentMediaType(video, None, &t).unwrap();
            let stride = r.GetCurrentMediaType(video).unwrap().GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(w * 4) as i32;
            let (mut n, mut last, mut top) = (0, 0, [0u8; 4]);
            loop {
                let (mut flags, mut at, mut s) = (0, 0, None);
                r.ReadSample(video, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s)).unwrap();
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
                let Some(s) = s else { continue };
                if n == 10 { let b = s.ConvertToContiguousBuffer().unwrap(); let (mut q, mut len) = (std::ptr::null_mut(), 0); b.Lock(&mut q, None, Some(&mut len)).unwrap(); let d = std::slice::from_raw_parts(q, len as usize); let row = if stride < 0 { h as usize - 21 } else { 20 }; top.copy_from_slice(&d[row * 320 * 4 + 400..][..4]); b.Unlock().unwrap(); }
                (n, last) = (n + 1, at);
            }
            assert!((55..=61).contains(&n) && (last as f64 / SECOND as f64 - 1.97).abs() < 0.1, "{n} pictures, the last at {last}");
            assert!(top[2] > 150 && top[0] < 90, "red is above: {top:?}, {stride}");
            assert!(r.GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32).is_ok(), "with sound");
            drop(r);
            std::fs::remove_file(p).unwrap();
        }
    }
}
