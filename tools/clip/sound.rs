//! What the PC plays, and the microphone. One thread each, 25 looks a second.
use super::store::{Store, moment};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{Win32::{Media::Audio::*, System::Com::*}, core::{HSTRING, Result}};

/// Loudest moment since the last look, one for each track
pub static LOUD: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
pub fn loud(track: usize) -> f32 { f32::from_bits(LOUD[track].load(SeqCst)) }

/// `track` 0: what `device` plays, 1: what it hears. Empty: the one Windows uses, also when that changes.
pub fn listen(track: usize, device: String, on: Arc<AtomicBool>, to: Arc<Mutex<Store>>) {
    let _ = std::thread::Builder::new().name("clip sound".into()).stack_size(256 << 10).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut said = false;
        while on.load(SeqCst) {
            match take(track, &device, &on, &to) {
                Ok(()) => said = false,
                // Pulled out or in use by a program alone. It may come back.
                Err(e) => { if !said { crate::log(&format!("clip: sound {track}: {}", e.message())); said = true; } for _ in 0..10 { if on.load(SeqCst) { std::thread::sleep(Duration::from_millis(100)); } } }
            }
        }
        LOUD[track].store(0, SeqCst);
        unsafe { CoUninitialize(); }
    });
}
fn name(d: &IMMDevice) -> String { unsafe { d.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() } }
/// Returns when it is stopped or another device has to be used
fn take(track: usize, wanted: &str, on: &AtomicBool, to: &Mutex<Store>) -> Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let usual = || all.GetDefaultAudioEndpoint(if track == 0 { eRender } else { eCapture }, eConsole);
        // What the PC plays is meant on whatever it plays. But nobody is heard by another microphone than the one that was chosen: it waits until that is there again.
        let there = || if wanted.is_empty() { usual() } else { match all.GetDevice(&HSTRING::from(wanted)).and_then(|d| if d.GetState()? == DEVICE_STATE_ACTIVE { Ok(d) } else { Err(AUDCLNT_E_DEVICE_INVALIDATED.into()) }) { Err(_) if track == 0 => usual(), d => d } };
        let d = there()?;
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let form = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if track == 0 { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 5_000_000, 0, &form, None)?;
        let from: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let mut looked = Instant::now();
        // Windows says when a sound is heard. With Bluetooth that is a tenth of a second after the game made it, and it would be late in the film. What was heard cannot lie in the future, so this shows how much it is.
        let mut ahead = 0;
        let r = (|| -> Result<()> { while on.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(40));
            let mut peak = 0u16;
            while from.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0);
                from.GetBuffer(&mut data, &mut n, &mut flags, None, Some(&mut at))?;
                let quiet = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let long = n as i64 * 10_000_000 / 48_000;
                // Without a time of its own it was heard just now
                let at = if at == 0 || flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 { super::engine::now() - long } else { ahead = ahead.max(at as i64 + long - super::engine::now()); at as i64 - ahead };
                let still;
                let l = if quiet { still = vec![0; n as usize * 2]; &still[..] } else { std::slice::from_raw_parts(data as *const i16, n as usize * 2) };
                peak = l.iter().fold(peak, |a, v| a.max(v.unsigned_abs()));
                if let Ok(mut s) = to.lock() { s.sound[track].put(moment(at), l); }
                from.ReleaseBuffer(n)?;
            }
            LOUD[track].store((peak as f32 / 32768.0).to_bits(), SeqCst);
            if looked.elapsed().as_secs() >= 3 { looked = Instant::now(); if name(&there()?) != name(&d) { return Ok(()); } }
        } Ok(()) })();
        let _ = c.Stop();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Listens to every device that plays for a second, and says how loud Windows and we find it
    #[test]
    #[ignore = "needs something that plays"]
    fn hears_what_plays() {
        use super::super::store::SECOND;
        use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        std::thread::scope(|s| for (n, d) in crate::sys::audio::devices(false).into_iter().enumerate() { s.spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (on, to) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(Store::new(5, usize::MAX))));
            listen(0, d.id.clone(), on.clone(), to.clone());
            let m: IAudioMeterInformation = unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap().GetDevice(&HSTRING::from(&d.id)).unwrap().Activate(CLSCTX_ALL, None).unwrap() };
            let began = super::super::engine::now();
            let mut theirs = 0.0f32;
            for _ in 0..100 { theirs = theirs.max(unsafe { m.GetPeakValue() }.unwrap_or(0.0)); std::thread::sleep(Duration::from_millis(20)); }
            on.store(false, SeqCst);
            let l = to.lock().unwrap().sound[0].read(moment(began), moment(began + 2 * SECOND));
            println!("{n} {} {}: Windows {theirs:.4}, ours {:.4}", d.name, d.main, l.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0);
        }); });
    }
    /// A tone that nobody hears, 25 Hz and very quiet, on the default device: it is in the recording, at the moment it was played
    #[test]
    #[ignore = "plays something, though too low to hear"]
    fn hears_a_tone_in_time() {
        use super::super::{engine::now, store::{RATE, SECOND}};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let (on, to) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(Store::new(9, usize::MAX))));
            listen(0, String::new(), on.clone(), to.clone());
            std::thread::sleep(Duration::from_millis(700));
            let c: IAudioClient = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap().GetDefaultAudioEndpoint(eRender, eConsole).unwrap().Activate(CLSCTX_ALL, None).unwrap();
            let form = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: 48_000, nAvgBytesPerSec: 192_000, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 15_000_000, 0, &form, None).unwrap();
            let r: IAudioRenderClient = c.GetService().unwrap();
            let n = RATE as u32;
            let p = r.GetBuffer(n).unwrap() as *mut i16;
            for i in 0..n as usize { let v = ((i as f32 / RATE as f32 * 25.0 * std::f32::consts::TAU).sin() * 260.0) as i16; *p.add(i * 2) = v; *p.add(i * 2 + 1) = v; }
            r.ReleaseBuffer(n, 0).unwrap();
            let began = now();
            c.Start().unwrap();
            std::thread::sleep(Duration::from_millis(1500));
            let _ = c.Stop();
            on.store(false, SeqCst);
            let l = to.lock().unwrap().sound[0].read(moment(began - SECOND / 2), moment(began + 3 * SECOND / 2));
            let at: Vec<usize> = l.chunks(2).enumerate().filter(|(_, v)| v[0].unsigned_abs() > 60).map(|(i, _)| i).collect();
            let (first, last) = (at[0] as f64 / RATE as f64 - 0.5, at[at.len() - 1] as f64 / RATE as f64 - 0.5);
            println!("played at 0, heard from {first:.3} to {last:.3} s, loudest {}", l.iter().map(|v| v.unsigned_abs()).max().unwrap());
            assert!((-0.01..0.05).contains(&first) && (0.95..1.05).contains(&(last - first)));
        }
    }
}
