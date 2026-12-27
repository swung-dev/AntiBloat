//! What one program plays, taken apart into low and high notes for the eye. Nothing is kept: the last few hundredths of a second are looked at and written over. The microphone has no part in it.
use super::audio;
use std::{f32::consts::TAU, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{Sender, channel}}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, Media::Audio::*, System::{Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0}}, Threading::CreateEventW, Variant::VT_BLOB}},
    core::{Interface, Ref, implement},
};

/// So many moments are looked at together. At this pace they are 43 thousandths of a second.
const N: usize = 2048;
const RATE: f32 = 48_000.0;

/// The latest moments, and where the next one is written.
struct Ring { v: Vec<f32>, at: usize }
/// Listens to one player until it is dropped.
pub struct Ear { on: Arc<AtomicBool>, ring: Arc<Mutex<Ring>>, pub player: String }
impl Ear {
    pub fn new(player: &str) -> Ear {
        let e = Ear { on: Arc::new(AtomicBool::new(true)), ring: Arc::new(Mutex::new(Ring { v: vec![0.0; N], at: 0 })), player: player.into() };
        let (on, ring, who) = (e.on.clone(), e.ring.clone(), e.player.clone());
        let _ = std::thread::Builder::new().name("hear".into()).stack_size(256 << 10).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            while on.load(SeqCst) {
                // A player gets its place among the sounds only when it plays
                if let Some(id) = audio::sounding(&who) && let Err(e) = listen(id, &on, &ring) { crate::log(&format!("listening to {who}: {e}")); }
                for _ in 0..10 { if on.load(SeqCst) { std::thread::sleep(Duration::from_millis(100)); } }
            }
            unsafe { CoUninitialize(); }
        });
        e
    }
    /// The last moments, the oldest first.
    pub fn now(&self) -> Vec<f32> { self.ring.lock().map(|r| r.v[r.at..].iter().chain(&r.v[..r.at]).copied().collect()).unwrap_or_default() }
}
impl Drop for Ear { fn drop(&mut self) { self.on.store(false, SeqCst); } }

struct Owned(HANDLE);
impl Drop for Owned { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl { fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> { let _ = self.0.send(()); Ok(()) } }

/// The sound of a process and of those it has started, as Windows mixes it. Comes back when nobody wants it any more, or the program stops being there.
fn listen(process: u32, on: &AtomicBool, ring: &Mutex<Ring>) -> windows::core::Result<()> {
    unsafe {
        let ask = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: process, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } } };
        let blob = BLOB { cbSize: size_of_val(&ask) as u32, pBlobData: &ask as *const _ as *mut u8 };
        // Held back from being dropped: it would free memory that was never asked for
        let v = std::mem::ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, Anonymous: PROPVARIANT_0_0_0 { blob }, ..Default::default() }) } });
        let (tell, heard) = channel();
        let ready: IActivateAudioInterfaceCompletionHandler = Ready(tell).into();
        let work = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &ready)?;
        if heard.recv_timeout(Duration::from_secs(3)).is_err() { return Err(E_FAIL.into()); }
        let (mut how, mut got) = (S_OK, None);
        work.GetActivateResult(&mut how, &mut got)?;
        how.ok()?;
        let client: IAudioClient = got.ok_or(E_FAIL)?.cast()?;
        let form = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 0, 0, &form, None)?;
        // Without a bell nothing comes at all. But nobody waits for it: it rings a hundred times a second, and the eye wants no more than sixty
        let bell = Owned(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(bell.0)?;
        let from: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut last = Instant::now();
        let r = (|| -> windows::core::Result<()> { while on.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(18));
            while from.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                from.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                if let Ok(mut r) = ring.lock() {
                    let quiet = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                    for s in std::slice::from_raw_parts(data as *const [i16; 2], n as usize) { let at = r.at; r.v[at] = if quiet { 0.0 } else { (s[0] as f32 + s[1] as f32) / 65536.0 }; r.at = (at + 1) % N; }
                    if !quiet { last = Instant::now(); }
                }
                from.ReleaseBuffer(n)?;
            }
            // Silent for long: the sound may come from another process now, as after a change of the output
            if last.elapsed().as_secs() > 5 { return Ok(()); }
        } Ok(()) })();
        let _ = client.Stop();
        r
    }
}

/// In place, over a number of moments that is a power of two.
fn transform(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j |= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-TAU / len as f32).sin_cos();
        for i in (0..n).step_by(len) {
            let (mut c, mut s) = (1.0f32, 0.0f32);
            for k in i..i + len / 2 {
                let o = k + len / 2;
                let (x, y) = (re[o] * c - im[o] * s, re[o] * s + im[o] * c);
                (re[o], im[o]) = (re[k] - x, im[k] - y);
                (re[k], im[k]) = (re[k] + x, im[k] + y);
                (c, s) = (c * wc - s * ws, c * ws + s * wc);
            }
        }
        len <<= 1;
    }
}

const LOW: f32 = 45.0;
const HIGH: f32 = 14_000.0;
/// What the eye sees of the sound: bars that go up at once and come down softly.
#[derive(Default)]
pub struct Show { pub bars: Vec<f32>, /** The loudest of the last seconds. Quiet listening is measured against it as well. */ top: f32, at: Option<Instant> }
impl Show {
    /// How strong each of `n` notes is, from low to high, in steps the ear hears as equal. In decibels.
    fn notes(moments: &[f32], n: usize) -> Vec<f32> {
        if moments.len() != N { return vec![-120.0; n]; }
        let mut re: Vec<f32> = moments.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos())).collect();
        let mut im = vec![0.0; N];
        transform(&mut re, &mut im);
        let strong = |i: usize| (re[i] * re[i] + im[i] * im[i]).sqrt() / (N as f32 / 4.0);
        let place = |k: f32| LOW * (HIGH / LOW).powf(k / n as f32) * N as f32 / RATE;
        (0..n).map(|k| {
            let (a, b) = (place(k as f32), place(k as f32 + 1.0));
            // Low notes lie between two of the measured ones, high ones take the strongest of many
            let v = if b - a < 1.5 { let (m, i) = ((a + b) / 2.0, ((a + b) / 2.0) as usize); strong(i) + (strong(i + 1) - strong(i)) * m.fract() } else { (a as usize..=(b as usize).min(N / 2 - 1)).map(strong).fold(0.0, f32::max) };
            // Music has less and less strength upwards, and the ear makes up for it
            let lift = ((a + b) / 2.0 * RATE / N as f32 / 1000.0).powf(0.5);
            20.0 * (v * lift).max(1e-6).log10()
        }).collect()
    }
    /// One step. `moments`: `None` when nothing plays, then everything sinks. `true` while something still moves.
    pub fn step(&mut self, moments: Option<&[f32]>, n: usize) -> bool {
        let now = Instant::now();
        let dt = self.at.replace(now).map_or(0.016, |t| now.duration_since(t).as_secs_f32()).min(0.1);
        self.advance(moments, n, dt)
    }
    fn advance(&mut self, moments: Option<&[f32]>, n: usize, dt: f32) -> bool {
        if self.bars.len() != n { self.bars = vec![0.0; n]; }
        let db = moments.map(|m| Show::notes(m, n));
        let want: Vec<f32> = match &db {
            Some(db) => {
                let peak = db.iter().copied().fold(-120.0, f32::max);
                // Measured against the loud moments of the last seconds. A single beat lifts that only a little
                if self.top == 0.0 { self.top = peak.max(-60.0); }
                let quick = if peak > self.top { 1.0 - (-dt / 0.25).exp() } else { 1.0 - (-dt / 2.5).exp() };
                self.top = (self.top + (peak - self.top) * quick).max(-66.0);
                db.iter().map(|v| ((v - self.top + 32.0) / 36.0).clamp(0.0, 1.0).powf(1.1)).collect()
            }
            None => vec![0.0; n],
        };
        // Up within a moment, down in a third of a second
        let (up, down) = (1.0 - (-dt / 0.022).exp(), 1.0 - (-dt / if db.is_some() { 0.13 } else { 0.10 }).exp());
        let mut moves = db.is_some();
        for i in 0..n {
            let to = want[i] * 0.6 + (want[i.saturating_sub(1)] + want[(i + 1).min(n - 1)]) * 0.2;
            let b = &mut self.bars[i];
            *b += (to - *b) * if to > *b { up } else { down };
            if *b < 0.004 && to == 0.0 { *b = 0.0; } else { moves = true; }
        }
        if !moves { self.at = None; }
        moves
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, loud: f32) -> Vec<f32> { (0..N).map(|i| (TAU * hz * i as f32 / RATE).sin() * loud).collect() }
    #[test]
    fn notes_light_the_right_bars() {
        let place = |hz: f32| (hz / LOW).ln() / (HIGH / LOW).ln() * 60.0;
        for hz in [60.0, 250.0, 1000.0, 8000.0] {
            let mut s = Show::default();
            for _ in 0..30 { s.advance(Some(&tone(hz, 0.4)), 60, 0.016); }
            let best = s.bars.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
            assert!((best.0 as f32 - place(hz)).abs() < 3.5 && *best.1 > 0.45, "{hz} Hz: bar {} is {}, not {}", best.0, best.1, place(hz));
            let far = s.bars.iter().enumerate().filter(|b| (b.0 as f32 - place(hz)).abs() > 16.0).map(|b| *b.1).fold(0.0, f32::max);
            assert!(far < 0.15, "{hz} Hz shows far away as well: {far}");
        }
        // Quiet listening moves them too, a little later
        let mut s = Show::default();
        for _ in 0..900 { s.advance(Some(&tone(1000.0, 0.01)), 60, 0.016); }
        assert!(s.bars.iter().copied().fold(0.0, f32::max) > 0.5);
        // Silence lies flat, and a pause comes to rest
        let mut flat = Show::default();
        for _ in 0..40 { flat.advance(Some(&vec![0.0; N]), 60, 0.016); }
        assert!(flat.bars.iter().all(|b| *b < 0.01), "{:?}", flat.bars);
        let mut n = 0;
        while s.advance(None, 60, 0.016) { n += 1; assert!(n < 60, "never at rest"); }
        assert!(s.bars.iter().all(|b| *b == 0.0) && (10..45).contains(&n), "{n} steps to rest");
    }
    /// What is playing right now, for a second. Only looks, and shows no more than how strong the notes are.
    #[test]
    #[ignore = "needs something that plays"]
    fn hears_a_player() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        for who in ["Spotify", "Brave", "Chrome", "Firefox", "VLC"] {
            if audio::sounding(who).is_none() { println!("{who}: silent"); continue; }
            let (e, mut s) = (Ear::new(who), Show::default());
            std::thread::sleep(Duration::from_millis(700));
            let used = || unsafe { use windows::Win32::System::Threading::*; let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f64 / 1e4 };
            let (c, t) = (used(), Instant::now());
            std::thread::sleep(Duration::from_secs(2));
            println!("{who}: listening alone takes {:.2} % of a core", (used() - c) / t.elapsed().as_secs_f64() / 10.0);
            let (mut mean, mut most, n) = (0.0, 0.0, 240);
            for i in 0..n {
                s.step(Some(&e.now()), 60);
                mean += s.bars.iter().sum::<f32>() / 60.0;
                most += s.bars.iter().copied().fold(0.0, f32::max);
                if i % 40 == 39 { println!("{}", s.bars.iter().map(|b| [' ', '.', ':', '|', '#'][(b * 4.99) as usize]).collect::<String>()); }
                std::thread::sleep(Duration::from_millis(16));
            }
            println!("on average a bar is {:.2} high and the highest {:.2}, top {:.0}", mean / n as f32, most / n as f32, s.top);
        }
    }
}
