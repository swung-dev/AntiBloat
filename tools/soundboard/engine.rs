//! Plays sounds into a microphone and for the one who plays them. Two devices have two clocks, so each has its own thread and its own place in every sound. Without anything to do both sleep.
use crate::{sys::{audio, hear}, ui::win};
use std::{collections::VecDeque, path::Path, sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::{E_FAIL, HWND}, Media::{Audio::*, MediaFoundation::*}, System::{Com::*, Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST}}},
    core::{HSTRING, Result},
};

const RATE: usize = 48_000;
/// Longer ones are cut off, or a film would fill the memory
const MOST: usize = 20 * 60 * RATE * 2;
pub type Sound = Arc<Vec<i16>>;
/// Reads any file that Windows can play. Editions N of Windows play none.
pub fn read(p: &Path) -> Result<Sound> {
    if !crate::viewer::play::ready() { return Err(E_FAIL.into()); }
    unsafe {
        let file = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(p))?;
        let r = MFCreateSourceReaderFromByteStream(&file, None)?;
        let n = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        r.SetStreamSelection(n, true)?;
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        for (k, v) in [(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE as u32 * 4)] { t.SetUINT32(k, v)?; }
        r.SetCurrentMediaType(n, None, &t)?;
        let mut l: Vec<i16> = vec![];
        while l.len() < MOST {
            let (mut flags, mut s) = (0, None);
            r.ReadSample(n, 0, None, Some(&mut flags), None, Some(&mut s))?;
            if let Some(s) = s { let b = s.ConvertToContiguousBuffer()?; let (mut p, mut many) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut many))?; l.extend_from_slice(std::slice::from_raw_parts(p as *const i16, many as usize / 2)); b.Unlock()?; }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 { break; }
        }
        l.truncate(l.len() & !1);
        if l.is_empty() { return Err(E_FAIL.into()); }
        Ok(Arc::new(l))
    }
}

/// `n`: which sound it is. Two outputs each have one.
struct Voice { n: usize, data: Sound, at: usize, loud: f32, again: bool }
/// Sound on its way from a microphone or a program
#[derive(Default)]
struct Pipe { l: VecDeque<i16> }
/// A tenth of a second. More would be heard as an echo.
const LATE: usize = RATE / 10 * 2;
impl Pipe { fn put(&mut self, l: &[i16]) { self.l.extend(l); if self.l.len() > LATE { let n = (self.l.len() - LATE / 2) & !1; self.l.drain(..n); } } }

#[derive(Default)]
pub struct Dials { /** 0 to 2: sounds for the others, sounds for me, microphone, program */ pub loud: [AtomicU32; 4], /** How loud it is right now: sounds, microphone, program */ pub now: [AtomicU32; 3], /** Bass and treble of the program in dB */ pub tone: [AtomicU32; 2] }
fn get(a: &AtomicU32) -> f32 { f32::from_bits(a.load(SeqCst)) }
impl Dials { pub fn set(&self, n: usize, v: f32) { self.loud[n].store(v.to_bits(), SeqCst); } pub fn tone(&self, n: usize, v: f32) { self.tone[n].store(v.to_bits(), SeqCst); } pub fn level(&self, n: usize) -> f32 { get(&self.now[n]) } }

/// Keeps ears safe. Files from the internet are often as loud as numbers can be, and many at once add up. Short beats pass, but nothing stays louder than a loud song.
#[derive(Default)]
struct Guard { /** Mean of the last moments, squared */ power: f32, turned: f32 }
/// 10 dB below the loudest there is, on average
const LOUD: f32 = 0.316;
impl Guard {
    /// In pieces of 5 ms, for both ears together
    fn hold(&mut self, mix: &mut [i32]) {
        for l in mix.chunks_mut(RATE / 100) {
            let now = l.iter().map(|v| (*v as f32 / 32768.0).powi(2)).sum::<f32>() / l.len() as f32;
            // Louder within 40 ms, quieter again within half a second
            self.power += (now - self.power) * if now > self.power { 0.12 } else { 0.01 };
            let (from, to) = (1.0 - self.turned, (LOUD / self.power.sqrt().max(LOUD)));
            self.turned = 1.0 - to;
            if from > 0.999 && to > 0.999 { continue; }
            let many = l.len() as f32;
            for (n, v) in l.iter_mut().enumerate() { *v = (*v as f32 * (from + (to - from) * n as f32 / many)) as i32; }
        }
    }
}
/// Sounds at the same time. More are only noise, and each takes time.
const VOICES: usize = 24;

/// What one output plays
#[derive(Default)]
struct Out { voices: Vec<Voice>, guard: Guard, /** Microphone and program, only for the others */ pipes: [Pipe; 2], /** Device. `None`: off, empty: the one Windows uses. */ device: Option<String>, /** Another device was chosen */ turn: u32, live: [bool; 2], ends: bool }
type Shared = Arc<(Mutex<Out>, Condvar)>;
/// 0: into the microphone, 1: for the one who plays
pub struct Engine { outs: [Shared; 2], pub dials: Arc<Dials>, taps: [Option<Arc<AtomicBool>>; 2], /** Window and message for: this output is not there */ pub tell: Arc<(AtomicIsize, u32)> }

impl Engine {
    pub fn new(message: u32) -> Engine {
        let e = Engine { outs: Default::default(), dials: Arc::default(), taps: [None, None], tell: Arc::new((AtomicIsize::new(0), message)) };
        for n in 0..4 { e.dials.set(n, 1.0); }
        for (n, o) in e.outs.iter().enumerate() { let (o, d, t) = (o.clone(), e.dials.clone(), e.tell.clone()); let _ = std::thread::Builder::new().name("board".into()).stack_size(256 << 10).spawn(move || run(n, &o, &d, &t)); }
        e
    }
    fn with<T>(&self, n: usize, f: impl FnOnce(&mut Out) -> T) -> Option<T> { let r = self.outs[n].0.lock().ok().map(|mut o| f(&mut o)); self.outs[n].1.notify_all(); r }
    pub fn device(&self, n: usize, d: Option<String>) { self.with(n, |o| if o.device != d { o.device = d; o.turn += 1; }); }
    /// One that goes round is only there once, or nobody could count them
    pub fn play(&self, n: usize, data: Sound, loud: f32, again: bool) { for k in 0..2 { let data = data.clone(); self.with(k, |o| if o.device.is_some() {
        if again { o.voices.retain(|v| v.n != n); }
        if o.voices.len() >= VOICES { o.voices.remove(0); }
        o.voices.push(Voice { n, data, at: 0, loud, again });
    }); } }
    pub fn stop(&self, n: Option<usize>) { for k in 0..2 { self.with(k, |o| o.voices.retain(|v| n.is_some_and(|n| n != v.n))); } }
    /// While it plays
    pub fn louder(&self, n: usize, loud: f32) { for k in 0..2 { self.with(k, |o| for v in &mut o.voices { if v.n == n { v.loud = loud; } }); } }
    /// What plays and how far it is, 0 to 1
    pub fn playing(&self) -> Vec<(usize, f32)> {
        let mut l: Vec<(usize, f32)> = vec![];
        for out in &self.outs { if let Ok(o) = out.0.lock() { for v in &o.voices { let part = v.at as f32 / v.data.len() as f32; if !l.iter().any(|x| x.0 == v.n) { l.push((v.n, part)); } } } }
        l
    }
    /// A microphone goes along. `None`: not.
    pub fn microphone(&mut self, device: Option<String>) { self.tap(0, device.map(|d| move || Ok(d))); }
    /// What a program plays goes along, by its name as in `audio::sounding`
    pub fn program(&mut self, name: Option<String>) { self.tap(1, name.map(|d| move || Ok(d))); }
    fn tap(&mut self, n: usize, from: Option<impl FnOnce() -> Result<String> + Send + 'static>) {
        if let Some(old) = self.taps[n].take() { old.store(false, SeqCst); }
        self.with(0, |o| { o.live[n] = from.is_some(); o.pipes[n].l.clear(); });
        let Some(from) = from else { return };
        let on = Arc::new(AtomicBool::new(true));
        self.taps[n] = Some(on.clone());
        let (out, dials) = (self.outs[0].clone(), self.dials.clone());
        let _ = std::thread::Builder::new().name("board tap".into()).stack_size(256 << 10).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let what = from().unwrap_or_default();
            while on.load(SeqCst) {
                // The device may be gone for a while, and a program may be silent
                let _ = capture(n, &what, &on, &out, &dials);
                dials.now[n + 1].store(0, SeqCst);
                for _ in 0..8 { if on.load(SeqCst) { std::thread::sleep(Duration::from_millis(100)); } }
            }
            unsafe { CoUninitialize(); }
        });
    }
}
impl Drop for Engine { fn drop(&mut self) { for t in self.taps.iter().flatten() { t.store(false, SeqCst); } for n in 0..2 { self.with(n, |o| o.ends = true); } } }

fn form() -> WAVEFORMATEX { WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 } }
const HOW: u32 = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
fn device(way: EDataFlow, id: &str) -> Result<IMMDevice> { unsafe { let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; if id.is_empty() { all.GetDefaultAudioEndpoint(way, eConsole) } else { all.GetDevice(&HSTRING::from(id)) } } }
fn capture(n: usize, what: &str, on: &AtomicBool, out: &Shared, dials: &Dials) -> Result<()> {
    unsafe {
        let (client, from, _bell) = if n == 0 {
            let c: IAudioClient = device(eCapture, what)?.Activate(CLSCTX_ALL, None)?;
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, HOW, 400_000, 0, &form(), None)?;
            let f: IAudioCaptureClient = c.GetService()?;
            c.Start()?;
            (c, f, None)
        } else { let (c, f, b) = hear::tap(audio::sounding(what).ok_or(E_FAIL)?)?; (c, f, Some(b)) };
        let (mut last, mut tone) = (Instant::now(), Tone::default());
        let mut own = vec![];
        let r = (|| -> Result<()> { while on.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(8));
            let mut peak = 0u16;
            while from.GetNextPacketSize()? > 0 {
                let (mut data, mut many, mut flags) = (std::ptr::null_mut(), 0, 0);
                from.GetBuffer(&mut data, &mut many, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                    last = Instant::now();
                    own.clear();
                    own.extend_from_slice(std::slice::from_raw_parts(data as *const i16, many as usize * 2));
                    if n == 1 { tone.run(&mut own, get(&dials.tone[0]), get(&dials.tone[1])); }
                    peak = own.iter().fold(peak, |a, v| a.max(v.unsigned_abs()));
                    if let Ok(mut o) = out.0.lock() { o.pipes[n].put(&own); }
                    out.1.notify_all();
                }
                from.ReleaseBuffer(many)?;
            }
            show(&dials.now[n + 1], peak as f32 / 32768.0);
            // The program may have started anew
            if n == 1 && last.elapsed().as_secs() > 4 { return Ok(()); }
        } Ok(()) })();
        let _ = client.Stop();
        r
    }
}
/// Rises at once and falls slowly
fn show(to: &AtomicU32, v: f32) { let was = get(to); to.store(v.max(was * 0.9).to_bits(), SeqCst); }

fn run(n: usize, shared: &Shared, dials: &Dials, tell: &(AtomicIsize, u32)) {
    // Little to do, but late would be heard
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); }
    let mut said = false;
    loop {
        // Sleeps until something is to be played
        let (id, turn) = {
            let Ok(o) = shared.0.lock() else { return };
            let Ok(o) = shared.1.wait_while(o, |o| !o.ends && (o.device.is_none() || o.voices.is_empty() && o.pipes.iter().all(|p| p.l.is_empty()))) else { return };
            if o.ends { break; }
            (o.device.clone().unwrap_or_default(), o.turn)
        };
        match play(n, &id, turn, shared, dials) {
            Ok(()) => said = false,
            Err(e) => {
                if !said { crate::log(&format!("board: {}", e.message())); win::post(HWND(tell.0.load(SeqCst) as _), tell.1, n, 0); }
                said = true;
                let Ok(mut o) = shared.0.lock() else { return };
                // Nothing plays on into a device that is not there
                o.voices.clear();
                for p in &mut o.pipes { p.l.clear(); }
                // A microphone may go on, and the device come back
                let _ = shared.1.wait_timeout_while(o, Duration::from_secs(2), |o| !o.ends && o.turn == turn && o.voices.is_empty());
            }
        }
        show(&dials.now[0], 0.0);
    }
    unsafe { CoUninitialize(); }
}
fn name(d: &IMMDevice) -> String { unsafe { d.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() } }
/// Plays until there is nothing more, or until another device has to be used
fn play(n: usize, id: &str, turn: u32, shared: &Shared, dials: &Dials) -> Result<()> {
    unsafe {
        let d = device(eRender, id)?;
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, HOW, 600_000, 0, &form(), None)?;
        let (size, to): (u32, IAudioRenderClient) = (c.GetBufferSize()?, c.GetService()?);
        let (mut began, mut quiet, mut looked, mut all) = (false, Instant::now(), Instant::now(), vec![0i32; size as usize * 2]);
        let r = (|| -> Result<()> { loop {
            let room = (size - c.GetCurrentPadding()?).min(size / 2) as usize;
            let mut others = false;
            if room > 0 {
                let mix = &mut all[..room * 2];
                mix.fill(0);
                {
                    let Ok(mut o) = shared.0.lock() else { return Err(E_FAIL.into()) };
                    if o.ends || o.turn != turn { return Ok(()); }
                    others = o.live.contains(&true);
                    if add(&mut o, mix, get(&dials.loud[n]), [get(&dials.loud[2]), get(&dials.loud[3])], n == 0) { quiet = Instant::now(); }
                }
                let b = std::slice::from_raw_parts_mut(to.GetBuffer(room as u32)? as *mut i16, room * 2);
                let mut peak = 0;
                for (b, v) in b.iter_mut().zip(mix.iter()) { *b = soft(*v); peak = peak.max(b.unsigned_abs()); }
                to.ReleaseBuffer(room as u32, 0)?;
                if n == 0 || peak > 0 { show(&dials.now[0], peak as f32 / 32768.0); }
                if !began { c.Start()?; began = true; }
            }
            if quiet.elapsed() > Duration::from_millis(700) { return Ok(()); }
            // Somebody has put on a headset: it goes on there
            if id.is_empty() && looked.elapsed().as_secs() >= 2 { looked = Instant::now(); if name(&device(eRender, id)?) != name(&d) { return Ok(()); } }
            // A voice has to be there at once. Sounds have 60 ms in advance.
            std::thread::sleep(Duration::from_millis(if others { 6 } else { 15 }));
        } })();
        let _ = c.Stop();
        // Pulled out while it played: the one that Windows uses instead goes on, if there is one
        r.or_else(|e| if began && id.is_empty() && e.code() == AUDCLNT_E_DEVICE_INVALIDATED { Ok(()) } else { Err(e) })
    }
}
/// `true`: there was something
fn add(o: &mut Out, mix: &mut [i32], loud: f32, [mic, app]: [f32; 2], others: bool) -> bool {
    // Held back before the own slider, so that quieter is always quieter
    let mut some = !o.voices.is_empty();
    for v in &mut o.voices {
        let k = (v.loud * 256.0) as i32;
        let mut m = &mut mix[..];
        while !m.is_empty() {
            let part = &v.data[v.at..(v.at + m.len()).min(v.data.len())];
            for (m, d) in m.iter_mut().zip(part) { *m += (*d as i32 * k) >> 8; }
            v.at += part.len();
            m = &mut m[part.len()..];
            if v.at >= v.data.len() { if v.again { v.at = 0; } else { break; } }
        }
    }
    o.voices.retain(|v| v.at < v.data.len());
    if some { o.guard.hold(mix); for m in mix.iter_mut() { *m = (*m as f32 * loud) as i32; } }
    if others { for (p, k) in o.pipes.iter_mut().zip([mic, app]) { let k = (k * 256.0) as i32; let n = mix.len().min(p.l.len()); for (m, d) in mix.iter_mut().zip(p.l.drain(..n)) { *m += (d as i32 * k) >> 8; some = true; } } }
    some
}
/// Too loud is made round instead of cut, which would crackle
fn soft(v: i32) -> i16 { let x = v as f32 / 32768.0; (if x.abs() <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((x.abs() - 0.8) / 0.2).tanh()) } * 32767.0) as i16 }

/// Two shelves: below 150 Hz and above 5 kHz
#[derive(Default)]
struct Tone { past: [[[f32; 4]; 2]; 2] }
impl Tone {
    fn run(&mut self, l: &mut [i16], bass: f32, treble: f32) {
        for (n, (hz, db)) in [(150.0, bass), (5000.0, treble)].into_iter().enumerate() {
            if db.abs() < 0.1 { continue; }
            // Shelves as in the cookbook by R. Bristow-Johnson
            let (a, w) = (10f32.powf(db / 40.0), std::f32::consts::TAU * hz / RATE as f32);
            let (s, c, up) = (w.sin(), w.cos(), if n == 0 { 1.0 } else { -1.0 });
            let q = s / 2.0 * 2f32.sqrt() * a.sqrt() * 2.0;
            let b = [a * ((a + 1.0) - up * (a - 1.0) * c + q), 2.0 * up * a * ((a - 1.0) - up * (a + 1.0) * c), a * ((a + 1.0) - up * (a - 1.0) * c - q)];
            let d = [(a + 1.0) + up * (a - 1.0) * c + q, -2.0 * up * ((a - 1.0) + up * (a + 1.0) * c), (a + 1.0) + up * (a - 1.0) * c - q];
            for (i, v) in l.iter_mut().enumerate() { let p = &mut self.past[n][i & 1]; let x = *v as f32; let y = (b[0] * x + b[1] * p[0] + b[2] * p[1] - d[1] * p[2] - d[2] * p[3]) / d[0]; *p = [x, p[0], y, p[2]]; *v = y.clamp(-32768.0, 32767.0) as i16; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, many: usize) -> Vec<i16> { (0..many).flat_map(|i| { let v = ((i as f32 / RATE as f32 * hz * std::f32::consts::TAU).sin() * 4000.0) as i16; [v, v] }).collect() }
    fn loud(l: &[i16]) -> f32 { (l.iter().skip(l.len() / 2).map(|v| (*v as f32).powi(2)).sum::<f32>() / (l.len() / 2) as f32).sqrt() }
    #[test]
    fn mixes_loops_and_ends() {
        let mut o = Out { voices: vec![Voice { n: 1, data: Arc::new(vec![100; 6]), at: 0, loud: 1.0, again: false }, Voice { n: 2, data: Arc::new(vec![10, 20]), at: 0, loud: 2.0, again: true }], ..Default::default() };
        o.pipes[0].put(&[1000; 4]);
        let mut m = [0; 10];
        assert!(add(&mut o, &mut m, 0.5, [1.0, 1.0], true));
        assert_eq!(m, [1060, 1070, 1060, 1070, 60, 70, 10, 20, 10, 20]);
        assert_eq!((o.voices.len(), o.voices[0].n), (1, 2));
        assert!(add(&mut o, &mut m, 1.0, [1.0, 1.0], false));
        o.voices.clear();
        assert!(!add(&mut o, &mut [0; 4], 1.0, [1.0; 2], true));
        assert_eq!((soft(1000), soft(-1000), soft(200_000) > 32_000, soft(i32::MIN) < -32_000), (999, -999, true, true));
        // What comes too late is left out, in whole pairs
        let mut p = Pipe::default();
        for n in 0..50 { p.put(&[n; 960]); }
        assert!(p.l.len() <= LATE && p.l.len().is_multiple_of(2) && p.l.back() == Some(&49));
    }
    /// As loud as numbers can be, or many at once: it comes down to a loud song. What is not loud stays as it is.
    #[test]
    fn nothing_hurts() {
        let rough = |l: &[i16]| (l.iter().map(|v| (*v as f32 / 32768.0).powi(2)).sum::<f32>() / l.len() as f32).sqrt();
        let run = |voices: Vec<Voice>, loud: f32| {
            let (mut o, mut all) = (Out { voices, ..Default::default() }, vec![]);
            for _ in 0..200 { let mut m = vec![0i32; 960]; add(&mut o, &mut m, loud, [1.0; 2], false); all.extend(m.iter().map(|v| soft(*v))); }
            all
        };
        let of = |n: usize, l: Vec<i16>, loud: f32| Voice { n, data: Arc::new(l), at: 0, loud, again: true };
        let square: Vec<i16> = (0..RATE * 2).map(|n| if n / 2 / 100 % 2 == 0 { i16::MAX } else { i16::MIN }).collect();
        let worst = run(vec![of(1, square.clone(), 2.0)], 1.0);
        let (first, later) = (rough(&worst[..9600]), rough(&worst[48_000..]));
        assert!(first < 0.75 && (0.28..0.34).contains(&later), "{first} {later}");
        let many = run((0..VOICES).map(|n| of(n, tone(200.0 + n as f32 * 37.0, RATE), 2.0)).collect(), 1.0);
        assert!(rough(&many[48_000..]) < 0.36, "{}", rough(&many[48_000..]));
        assert!(rough(&run(vec![of(1, square, 2.0)], 0.5)[48_000..]) < 0.18, "the own slider still counts");
        // A usual sound is not touched
        let usual = tone(440.0, RATE);
        assert!(run(vec![of(1, usual.clone(), 1.0)], 1.0).iter().zip(usual.iter().cycle()).all(|(a, b)| (a - b).abs() <= 1));
        // No jumps where it steps in
        let smooth = run(vec![of(1, tone(100.0, RATE).iter().map(|v| v.saturating_mul(8)).collect(), 1.0)], 1.0);
        assert!(smooth.chunks(2).collect::<Vec<_>>().windows(2).all(|w| (w[0][0] as i32 - w[1][0] as i32).abs() < 1500));
    }
    #[test]
    fn loops_do_not_pile_up() {
        let e = Engine { outs: Default::default(), dials: Arc::default(), taps: [None, None], tell: Arc::new((AtomicIsize::new(0), 0)) };
        e.device(0, Some("x".into()));
        for _ in 0..5 { e.play(1, Arc::new(vec![1; 10]), 1.0, true); }
        assert_eq!(e.playing().len(), 1);
        for _ in 0..90 { e.play(2, Arc::new(vec![1; 10]), 1.0, false); }
        assert!(e.with(0, |o| (o.voices.len(), o.voices.iter().filter(|v| v.n == 1).count())) == Some((VOICES, 0)));
        e.stop(Some(2));
        assert!(e.playing().is_empty());
    }
    /// A device that is not there: said once, and nothing stays that would be heard later
    #[test]
    fn a_device_that_is_gone() {
        let e = Engine::new(0);
        e.device(0, Some("{0.0.0.00000000}.{00000000-0000-0000-0000-000000000000}".into()));
        e.play(1, Arc::new(vec![1; RATE * 20]), 1.0, false);
        let t = Instant::now();
        while !e.playing().is_empty() { assert!(t.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(20)); }
    }
    #[test]
    fn bass_and_treble() {
        for (hz, bass, treble, want) in [(50.0, 12.0, 0.0, 3.9), (50.0, 0.0, 12.0, 1.0), (1000.0, 12.0, 0.0, 1.0), (12_000.0, 0.0, -12.0, 0.26), (50.0, -12.0, 0.0, 0.26)] {
            let (a, mut b) = (tone(hz, 20_000), tone(hz, 20_000));
            Tone::default().run(&mut b, bass, treble);
            let k = loud(&b) / loud(&a);
            assert!((k / want - 1.0).abs() < 0.12, "{hz} Hz, {bass} {treble}: {k}");
        }
    }
    /// Too low and too quiet to hear, but Windows measures it
    #[test]
    #[ignore = "plays something, though too low to hear"]
    fn really_plays() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let e = Engine::new(0);
        e.device(1, Some(String::new()));
        let m = audio::Main::new(false).unwrap();
        let quiet: Vec<i16> = tone(25.0, RATE).into_iter().map(|v| v / 16).collect();
        let peak = |ms: u64| { let t = Instant::now(); let mut p = 0.0f32; while t.elapsed().as_millis() < ms as u128 { p = p.max(m.peak()); std::thread::sleep(Duration::from_millis(5)); } p };
        e.play(1, Arc::new(quiet), 1.0, false);
        let loud = peak(900);
        println!("while it plays {loud:.5}, far {:?}", e.playing());
        assert!(e.playing().iter().any(|p| p.0 == 1 && p.1 > 0.5));
        std::thread::sleep(Duration::from_millis(500));
        assert!(e.playing().is_empty() && loud > 0.002, "{loud}");
        e.play(1, Arc::new(vec![0; RATE * 10]), 1.0, true);
        std::thread::sleep(Duration::from_millis(100));
        e.stop(None);
        assert!(e.playing().is_empty());
    }
    #[test]
    fn reads_files() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let p = std::env::temp_dir().join(format!("hyper-board-{}.wav", std::process::id()));
        // Mono, 22 kHz, half a second
        let data: Vec<u8> = (0..11_025).flat_map(|i| (((i as f32 * 0.2).sin() * 9000.0) as i16).to_le_bytes()).collect();
        let mut f = b"RIFF".to_vec();
        f.extend((36 + data.len() as u32).to_le_bytes()); f.extend(b"WAVEfmt "); f.extend(16u32.to_le_bytes()); f.extend([1, 0, 1, 0]); f.extend(22_050u32.to_le_bytes()); f.extend(44_100u32.to_le_bytes()); f.extend([2, 0, 16, 0]); f.extend(b"data"); f.extend((data.len() as u32).to_le_bytes()); f.extend(data);
        std::fs::write(&p, f).unwrap();
        let s = read(&p).unwrap();
        assert!((s.len() as f32 / 2.0 / RATE as f32 - 0.5).abs() < 0.02 && loud(&s) > 3000.0 && s.chunks(2).all(|c| c[0] == c[1]), "{}", s.len());
        std::fs::write(&p, "nothing").unwrap();
        assert!(read(&p).is_err());
        std::fs::remove_file(&p).unwrap();
        assert!(read(&p).is_err());
    }
}
