//! Screen recording of an area to MP4 (Media Foundation, H.264/AAC), with a small timer window that stops it.
use crate::{config::cfg, hclip::notice::{self, Notice}, ui::{draw::*, win::{self, DONE, View}}, waiting};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Graphics::Gdi::{HALFTONE, SRCCOPY, SetStretchBltMode, StretchBlt}, Media::{Audio::*, MediaFoundation::*}, Storage::FileSystem::GetDiskFreeSpaceExW, System::{Com::*, LibraryLoader::*, Performance::*, Power::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}, core::{HSTRING, w}};

const PACE: u32 = 30;
/// Somebody has forgotten it by then
const MOST: Duration = Duration::from_secs(4 * 3600);
/// Bytes that stay free. The end of the film needs some of them, or there is no film.
const SPARE: u64 = 300 << 20;
/// In 100 ns units
const SECOND: i64 = 10_000_000;
/// Moments of sound in a second
const RATE: i64 = 48_000;
const FULL: &str = "The disk is nearly full";
const LONG: &str = "Stopped after four hours";
const BROKE: &str = "Windows stopped the recording";
const NONE: &str = "This edition of Windows has no media parts. The Media Feature Pack of Microsoft adds them";
/// Editions with an N in their name have none
fn able() -> bool { [w!("mfplat.dll"), w!("mfreadwrite.dll")].into_iter().all(|n| unsafe { LoadLibraryExW(n, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_ok()) }
/// Time since Windows started, as Windows stamps sound
fn now() -> i64 { let (mut n, mut f) = (0, 0); unsafe { let _ = QueryPerformanceCounter(&mut n); let _ = QueryPerformanceFrequency(&mut f); } (n as i128 * SECOND as i128 / f.max(1) as i128) as i64 }
fn moment(at: i64) -> i64 { at * 3 / 625 }

pub struct Writer { w: IMFSinkWriter, picture: u32, sound: Option<u32>, size: (u32, u32) }
impl Writer {
    /// Both sides must be even. Needs COM and Media Foundation.
    pub fn new(to: &Path, w: u32, h: u32, sound: bool) -> windows::core::Result<Writer> {
        unsafe {
            let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
            let mut set = None;
            MFCreateAttributes(&mut set, 1)?;
            let set = set.ok_or(E_FAIL)?;
            set.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            let s = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, &set)?;
            let video = |kind: &windows::core::GUID| -> windows::core::Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, kind)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?; t.SetUINT64(&MF_MT_FRAME_RATE, pair(PACE, 1))?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?; Ok(t) };
            let out = video(&MFVideoFormat_H264)?;
            // Text needs more bitrate than video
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
    /// 48 kHz stereo
    pub fn sound(&self, l: &[i16], at: i64) -> windows::core::Result<()> { let Some(s) = self.sound else { return Ok(()) }; if l.is_empty() { return Ok(()); } self.put(s, unsafe { std::slice::from_raw_parts(l.as_ptr() as *const u8, l.len() * 2) }, at, l.len() as i64 / 2 * SECOND / 48_000) }
    pub fn end(self) -> windows::core::Result<()> { unsafe { self.w.Finalize() } }
}
/// What was heard since the film began
#[derive(Default)]
struct Track { /** Moments that are in the film already */ told: i64, l: Vec<i16> }
impl Track {
    fn end(&self) -> i64 { self.told + self.l.len() as i64 / 2 }
    /// `at`: number of the first moment in `l`. Nothing comes while nothing plays. Up to 40 ms are only inexact, and it follows on without a gap.
    fn put(&mut self, at: i64, l: &[i16]) {
        let off = at - self.end();
        if off > RATE / 25 { self.l.resize(self.l.len() + off as usize * 2, 0); }
        let twice = if off < -RATE / 25 { -off as usize * 2 } else { 0 };
        if twice < l.len() { self.l.extend(&l[twice..]); }
    }
    /// All before `to`, with silence where nothing was heard
    fn take(&mut self, to: i64) -> Vec<i16> {
        let n = (to - self.told).max(0) as usize * 2;
        if self.l.len() < n { self.l.resize(n, 0); }
        self.told += n as i64 / 2;
        self.l.drain(..n).collect()
    }
}
/// What the PC plays, while `on`. It goes on when another device is chosen or this one is pulled out.
fn listen(on: &AtomicBool, began: i64, to: &Mutex<Track>) {
    let mut said = false;
    while on.load(SeqCst) {
        if let Err(e) = hear(on, began, to) { if !said { crate::log(&format!("sound of the film: {}", e.message())); said = true; } std::thread::sleep(Duration::from_millis(500)); }
    }
}
fn name(d: &IMMDevice) -> String { unsafe { d.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() } }
fn hear(on: &AtomicBool, began: i64, to: &Mutex<Track>) -> windows::core::Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let form = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &form, None)?;
        let from: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        // Windows stamps a sound with the moment it is heard, which is later than now with Bluetooth. What was heard cannot lie in the future, so this shows how much it is.
        let (mut ahead, mut looked) = (0, Instant::now());
        let r = (|| -> windows::core::Result<()> { while on.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(30));
            while from.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0);
                from.GetBuffer(&mut data, &mut n, &mut flags, None, Some(&mut at))?;
                let (now, long) = (now(), n as i64 * SECOND / RATE);
                let at = if at == 0 || flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 { now - long } else { ahead = ahead.max(at as i64 + long - now); at as i64 - ahead };
                let still;
                let l = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 { still = vec![0; n as usize * 2]; &still[..] } else { std::slice::from_raw_parts(data as *const i16, n as usize * 2) };
                if let Ok(mut t) = to.lock() { t.put(moment(at - began), l); }
                from.ReleaseBuffer(n)?;
            }
            if looked.elapsed().as_secs() >= 3 { looked = Instant::now(); if name(&all.GetDefaultAudioEndpoint(eRender, eConsole)?) != name(&d) { return Ok(()); } }
        } Ok(()) })();
        let _ = c.Stop();
        r
    }
}
/// The picture of an area, as large as the encoder takes it
struct Eye { area: RECT, all: Surface, small: Option<Surface> }
impl Eye {
    fn new(area: RECT) -> Eye {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let (sw, sh) = fitting(w as u32, h as u32);
        let (mut all, mut small) = (Surface::default(), Surface::default());
        if w <= 4096 && h <= 2304 { all.size(sw as i32, sh as i32); return Eye { area, all, small: None }; }
        all.size(w, h);
        small.size(sw as i32, sh as i32);
        unsafe { SetStretchBltMode(small.dc(), HALFTONE); }
        Eye { area, all, small: Some(small) }
    }
    fn size(&self) -> (u32, u32) { let s = self.small.as_ref().unwrap_or(&self.all); (s.w as u32, s.h as u32) }
    fn look(&self) -> &[u8] {
        self.all.take_screen(self.area.left, self.area.top);
        self.all.take_pointer(self.area.left, self.area.top);
        self.shrunk()
    }
    fn shrunk(&self) -> &[u8] { match &self.small { None => self.all.raw(), Some(s) => { unsafe { let _ = StretchBlt(s.dc(), 0, 0, s.w, s.h, Some(self.all.dc()), 0, 0, self.all.w, self.all.h, SRCCOPY); } s.raw() } } }
}
fn free_at(p: &Path) -> u64 { let mut n = u64::MAX; if let Some(d) = p.parent() { let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(d), Some(&mut n), None, None) }; } n }
/// `area` in physical pixels. What was written stays a film, whatever ends it: gives back why, if it was not the button. `spare`: bytes that stay free.
fn record(area: RECT, to: &Path, sound: bool, on: &Arc<AtomicBool>, spare: u64) -> windows::core::Result<Option<&'static str>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // The screen stays on, and the PC awake, as long as this thread runs
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        let eye = Eye::new(area);
        let f = Writer::new(to, eye.size().0, eye.size().1, sound)?;
        let (heard, began) = (Arc::new(Mutex::new(Track::default())), now());
        if sound { let (on, l) = (on.clone(), heard.clone()); std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); listen(&on, began, &l); }); }
        // What was heard until then. It comes a little later than the picture.
        let hear = |until: i64| -> windows::core::Result<()> { if !sound { return Ok(()); } let (from, l) = heard.lock().map(|mut t| (t.told, t.take(moment(until)))).unwrap_or_default(); f.sound(&l, from * SECOND / RATE) };
        let t = Instant::now();
        let (mut n, mut last, mut looked) = (0u32, 0, None::<Instant>);
        let why = loop {
            if !on.load(SeqCst) { break None; }
            if t.elapsed() >= MOST { break Some(LONG); }
            if looked.is_none_or(|l| l.elapsed().as_secs() >= 2) { looked = Some(Instant::now()); if free_at(to) < spare { break Some(FULL); } }
            last = now() - began;
            if let Err(e) = f.picture(eye.look(), last).and_then(|()| hear(last - SECOND / 5)) { crate::log(&format!("film: {}", e.message())); break Some(BROKE); }
            n += 1;
            let next = Duration::from_nanos(n as u64 * 1_000_000_000 / PACE as u64);
            // Drop late frames instead of queueing them
            match next.checked_sub(t.elapsed()) { Some(d) => std::thread::sleep(d), None => n = (t.elapsed().as_nanos() as u64 * PACE as u64 / 1_000_000_000) as u32 }
        };
        if sound { std::thread::sleep(Duration::from_millis(200)); let _ = hear(last); }
        on.store(false, SeqCst);
        // Not a single picture is no film
        if last == 0 && why.is_some() { return Err(windows::core::Error::new(E_FAIL, why.unwrap_or(BROKE))); }
        f.end()?;
        Ok(why)
    }
}
/// Even, and within the encoder's limits. Larger areas are made smaller, not cut.
fn fitting(w: u32, h: u32) -> (u32, u32) { let k = (4096.0 / w.max(1) as f64).min(2304.0 / h.max(1) as f64).min(1.0); let fit = |n: u32| ((n as f64 * k).round() as u32 & !1).max(64); (fit(w), fit(h)) }

/// Timer window and frame. Both are excluded from the capture. `done`: the file is complete.
struct Sign { me: HWND, scale: f32, at: POINT, surface: Surface, since: Instant, on: Arc<AtomicBool>, done: Arc<AtomicBool>, hover: bool }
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
            c.text(&if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }, rect(29.0, 0.0, 51.0, 36.0), medium(if s < 3600 { 13.5 } else { 12.0 }), Color(0xFFFFFF, 1.0), Align::Left);
            let b = rect(80.0, 5.0, 62.0, 26.0);
            c.round(b, 13.0, Color(0xFFFFFF, if self.hover { 0.26 } else { 0.14 }));
            c.text("Stop", b, medium(12.5), Color(0xFFFFFF, 1.0), Align::Center);
        });
        self.surface.show(self.me, self.at.x, self.at.y, 1.0);
    }
}
impl View for Sign {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match m {
            WM_TIMER => { self.paint(); if !self.on.load(SeqCst) { win::stop(self.me, 1); } }
            WM_CLOSE => self.on.store(false, SeqCst),
            // Signing out ends this process as soon as this is answered, and a film without its end cannot be played
            WM_ENDSESSION if w.0 != 0 => { self.on.store(false, SeqCst); for _ in 0..90 { if self.done.load(SeqCst) { break; } std::thread::sleep(Duration::from_millis(50)); } }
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
    // The same folder as the one of Windows
    let d = crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_Videos).unwrap_or(d).join("Screen Recordings");
    crate::files::ops::free(&d.join(format!("Screen recording {}.mp4", crate::stamp().replace(':', "-"))))
}
/// Blocks until the recording is finished and the file is complete
pub fn run(area: RECT, scale: f32) {
    if !able() { crate::log(NONE); return waiting::tell(Notice::bad("The screen cannot be recorded", NONE)); }
    let to = place();
    let (on, done) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    let mut style = win::floating("Hyper.Film");
    style.ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    let s = win::screen_at(POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 }).all;
    let (w, h, gap) = ((148.0 * scale) as i32, (36.0 * scale) as i32, (10.0 * scale) as i32);
    let at = POINT { x: ((area.left + area.right - w) / 2).clamp(s.left + gap, s.right - w - gap), y: if area.bottom + h + 2 * gap < s.bottom { area.bottom + gap } else if area.top - h - gap > s.top { area.top - h - gap } else { area.bottom - h - gap } };
    let Ok((me, v)) = win::open(Sign { me: HWND::default(), scale, at, surface: Surface::default(), since: Instant::now(), on: on.clone(), done: done.clone(), hover: false }, style) else { return };
    let mut style = win::floating("Hyper.FilmEdge");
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
    let t = std::thread::spawn(move || {
        let mut why = None;
        let r = waiting::put(&p, |p| record(area, p, sound, &o, SPARE).map(|w| why = w).inspect_err(|e| { crate::log(&format!("film: {}", e.message())); let _ = std::fs::remove_file(p); }));
        o.store(false, SeqCst);
        done.store(true, SeqCst);
        unsafe { let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)); }
        (r.map_err(|e| e.message()), why)
    });
    win::run(|_| false);
    for h in [me, edge] { win::close(h); }
    let Ok((r, why)) = t.join() else { return };
    // The desktop says it if there is one, but it does not know why something ended
    match r {
        Ok(Some(f)) if why.is_none() && !win::hub().is_invalid() => crate::shell::filmed(Some(f)),
        Ok(Some(f)) => waiting::tell(Notice { sign: "\u{E714}", title: why.unwrap_or("Screen recording saved").into(), text: if why.is_some() { "Everything up to here is saved. Press to see it" } else { "Press to see it" }.into(), good: why.is_none(), open: notice::view(&f) }),
        Ok(None) => waiting::tell(waiting::kept()),
        Err(e) => waiting::tell(Notice::bad("The screen could not be recorded", e.trim())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_the_encoder_takes() { assert_eq!([fitting(1921, 1081), fitting(3, 5), fitting(9000, 9000), fitting(5120, 1440), fitting(4096, 2304)], [(1920, 1080), (64, 64), (2304, 2304), (4096, 1152), (4096, 2304)]); }
    /// A screen that is wider than the encoder takes: its right edge is in the film
    #[test]
    fn a_wide_screen_is_not_cut() {
        let e = Eye::new(RECT { left: 0, top: 0, right: 5120, bottom: 1440 });
        e.all.draw(1.0, |c| { c.clear(Color(0x0000FF, 1.0)); c.fill(rect(5000.0, 0.0, 120.0, 1440.0), Color(0xFF0000, 1.0)); });
        let (w, l) = (e.size().0 as usize, e.shrunk());
        assert_eq!((e.size(), l.len()), ((4096, 1152), 4096 * 1152 * 4));
        let at = |x: usize| { let i = (600 * w + x) * 4; (l[i], l[i + 2]) };
        assert_eq!((at(100), at(4060)), ((255, 0), (0, 255)));
    }
    /// Sound that begins after a silence was 200 ms early
    #[test]
    fn sound_lies_where_it_was_heard() {
        let mut t = Track::default();
        assert_eq!(t.take(moment(SECOND)).len(), 96_000, "silence until then");
        t.put(48_000 + 24_000, &[7; 960]);
        t.put(48_000 + 24_480 + 900, &[8; 960]);
        let l = t.take(96_000);
        let first = |v: i16| l.iter().position(|x| *x == v).unwrap() / 2;
        assert_eq!((l.len(), first(7), first(8)), (96_000, 24_000, 24_480), "a few ms follow on without a gap");
        // What comes too late for the film is left out, and the rest stays in its place
        t.put(93_000, &[9; 8000]);
        assert_eq!((t.end(), t.told), (97_000, 96_000));
        assert_eq!((moment(SECOND), moment(3 * SECOND / 2)), (48_000, 72_000));
    }
    /// Stops, disk full: both times there is a film that can be played
    #[test]
    fn whatever_ends_it_the_film_is_whole() {
        crate::monkey::apart("film");
        let d = std::env::temp_dir().join(format!("hyper-films-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let area = RECT { left: 0, top: 0, right: 322, bottom: 200 };
        let on = Arc::new(AtomicBool::new(true));
        let o = on.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(900)); o.store(false, SeqCst); });
        assert_eq!(record(area, &d.join("a.mp4"), false, &on, 0).unwrap(), None);
        let long = |p: &Path| unsafe { let r = MFCreateSourceReaderFromURL(&HSTRING::from(p), None).unwrap(); u64::try_from(&r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).unwrap()).unwrap() as f64 / SECOND as f64 };
        assert!((0.4..1.4).contains(&long(&d.join("a.mp4"))), "{}", long(&d.join("a.mp4")));
        // Not enough room from the start: no file, and why
        let on = Arc::new(AtomicBool::new(true));
        assert_eq!(record(area, &d.join("b.mp4"), false, &on, u64::MAX).unwrap_err().message(), FULL);
        assert!(!on.load(SeqCst) && able());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_film_can_be_read_back() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let p = std::env::temp_dir().join(format!("hyper-film-{}.mp4", std::process::id()));
            let (w, h) = (320u32, 200u32);
            let f = Writer::new(&p, w, h, true).unwrap();
            for n in 0..60u32 {
                // Red on top, blue below: catches a vertically flipped video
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
