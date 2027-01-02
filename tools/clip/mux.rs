//! Puts pictures that are packed already and the sound into an MP4. Only the sound is packed here, so a clip is written in a moment.
use super::{engine::{Shape, Tap, now}, store::{Picture, RATE, SECOND, mix, moment}};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::Duration};
use windows::{Win32::{Foundation::E_FAIL, Media::MediaFoundation::*}, core::{GUID, HSTRING, PCWSTR, Result}};

pub struct Writer { w: IMFSinkWriter, film: u32, sounds: Vec<u32>, start: i64, one: i64 }
fn sample(data: &[u8], at: i64, long: i64) -> Result<IMFSample> {
    unsafe {
        let (b, s, mut p) = (MFCreateMemoryBuffer(data.len() as u32)?, MFCreateSample()?, std::ptr::null_mut());
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        b.Unlock()?;
        b.SetCurrentLength(data.len() as u32)?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(at)?;
        s.SetSampleDuration(long)?;
        Ok(s)
    }
}
fn heard(sub: &GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, sub)?;
        for (k, v) in [(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (&MF_MT_AUDIO_NUM_CHANNELS, 2)] { t.SetUINT32(k, v)?; }
        Ok(t)
    }
}
impl Writer {
    /// `head`: what a player has to know before the first picture. `sounds`: number of tracks. `start`: when the film begins.
    pub fn new(to: &Path, shape: &Shape, head: &[u8], sounds: usize, start: i64) -> Result<Writer> {
        super::engine::parts()?;
        unsafe {
            let mut how = None;
            MFCreateAttributes(&mut how, 2)?;
            let how = how.ok_or(E_FAIL)?;
            how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            // It would wait for a clock that only matters to live pictures
            how.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            let file = MFCreateFile(MF_ACCESSMODE_READWRITE, MF_OPENMODE_DELETE_IF_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(to))?;
            let w = MFCreateSinkWriterFromURL(PCWSTR::null(), &file, &how)?;
            let t = shape.packed()?;
            t.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, head)?;
            let film = w.AddStream(&t)?;
            // The same on both sides: it goes through as it is
            w.SetInputMediaType(film, &t, None)?;
            let sounds = (0..sounds).map(|_| {
                let (out, from) = (heard(&MFAudioFormat_AAC)?, heard(&MFAudioFormat_PCM)?);
                out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
                from.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                from.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE as u32 * 4)?;
                let n = w.AddStream(&out)?;
                w.SetInputMediaType(n, &from, None)?;
                Ok(n)
            }).collect::<Result<Vec<u32>>>()?;
            w.BeginWriting()?;
            Ok(Writer { w, film, sounds, start, one: SECOND / shape.fps as i64 })
        }
    }
    /// `to`: when the next one comes. A picture that stands still is there only once a second.
    pub fn picture(&self, p: &Picture, to: i64) -> Result<()> {
        let s = sample(&p.data, p.at - self.start, (to - p.at).max(self.one))?;
        if p.key { unsafe { s.SetUINT32(&MFSampleExtension_CleanPoint, 1)?; } }
        unsafe { self.w.WriteSample(self.film, &s) }
    }
    /// `at`: number of the first moment in `l`
    pub fn sound(&self, track: usize, at: i64, l: &[i16]) -> Result<()> {
        let Some(n) = self.sounds.get(track).filter(|_| !l.is_empty()) else { return Ok(()) };
        let s = sample(unsafe { std::slice::from_raw_parts(l.as_ptr() as *const u8, l.len() * 2) }, (at - moment(self.start)) * SECOND / RATE, l.len() as i64 / 2 * SECOND / RATE)?;
        unsafe { self.w.WriteSample(*n, &s) }
    }
    /// Without this there is no film
    pub fn end(self) -> Result<()> { unsafe { self.w.Finalize() } }
}

/// Which sound goes into the film: what the PC plays, and the microphone (0 off, 1 mixed in, 2 on its own track)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tracks { pub pc: bool, pub mic: u32 }
impl Tracks {
    fn many(&self) -> usize { if self.pc && self.mic == 2 { 2 } else { (self.pc || self.mic > 0) as usize } }
    fn of(&self, [mut pc, mic]: [Vec<i16>; 2]) -> Vec<Vec<i16>> { match (self.pc, self.mic) { (false, 0) => vec![], (true, 0) => vec![pc], (false, _) => vec![mic], (true, 2) => vec![pc, mic], _ => { mix(&mut pc, &mic); vec![pc] } } }
}
/// Pictures and their sound side by side, as a player reads them. `end`: how long the last picture is shown. `first`: number of the first moment in `sound`.
fn lay(w: &Writer, pictures: &[Arc<Picture>], end: i64, sound: &[Vec<i16>], first: i64) -> Result<()> {
    let mut told = 0;
    let mut hear = |to: usize| -> Result<()> { for (n, t) in sound.iter().enumerate() { let to = to.min(t.len()); if told < to { w.sound(n, first + told as i64 / 2, &t[told..to])?; } } told = told.max(to); Ok(()) };
    for (n, p) in pictures.iter().enumerate() {
        // Not in crumbs
        let to = (moment(p.at) - first).max(0) as usize * 2;
        if p.key || pictures.len() < 30 { hear(to)?; }
        w.picture(p, pictures.get(n + 1).map_or(end, |p| p.at))?;
    }
    hear(usize::MAX)
}
const NOTHING: &str = "No picture has come from the screen yet";
fn words(e: windows::core::Error) -> String { let s = e.message(); if s.trim().is_empty() { format!("Windows says {:#x}", e.code().0) } else { s.trim().trim_end_matches('.').to_string() } }

/// The time before `end`. Blocks until `to` is complete and returns how long it is.
pub fn clip(t: &Tap, how: Tracks, long: i64, end: i64, to: &Path) -> std::result::Result<i64, String> {
    // The sound comes a little later than the picture
    std::thread::sleep(Duration::from_millis(((end + SECOND / 5 - now()).max(0) / 10_000) as u64));
    let c = t.store.lock().ok().and_then(|s| s.cut(long, end)).ok_or(NOTHING)?;
    let start = c.pictures[0].at;
    let part = to.with_extension("part");
    let r = (|| { let w = Writer::new(&part, &t.shape, &t.head(), how.many(), start)?; let r = lay(&w, &c.pictures, end, &how.of(c.sound), moment(start)); w.end().and(r) })().map_err(words).and_then(|_| std::fs::rename(&part, to).map_err(|e| e.to_string()));
    if r.is_err() { let _ = std::fs::remove_file(&part); }
    r.map(|_| end - start)
}
/// Below this a recording ends by itself, while there is still room for the list of its pictures. Without that list no player can read it.
const ROOM: u64 = 200 << 20;
/// Bytes that a film at this place can still grow. Old file systems, as on many memory sticks, end at 4 GB for each file.
fn room(p: &Path) -> u64 {
    use windows::Win32::Storage::FileSystem::*;
    let d = HSTRING::from(p.parent().unwrap_or(p));
    let (mut free, mut root, mut kind) = (u64::MAX, [0u16; 300], [0u16; 16]);
    unsafe {
        let _ = GetDiskFreeSpaceExW(&d, Some(&mut free), None, None);
        let old = GetVolumePathNameW(&d, &mut root).and_then(|_| GetVolumeInformationW(PCWSTR(root.as_ptr()), None, None, None, None, Some(&mut kind))).is_ok() && String::from_utf16_lossy(&kind).starts_with("FAT");
        if old { free.min((4 << 30) - std::fs::metadata(p).map_or(0, |m| m.len()).min(4 << 30)) } else { free }
    }
}
/// Writes until `on` is false. What was written stays, also when something goes wrong in the middle.
/// shortcut: the list of pictures is written at the end, so a film is lost when the PC stops without warning. Pieces (fragmented MP4) would keep it, but many editors cannot read them.
pub fn record(t: &Tap, how: Tracks, to: &Path, on: &AtomicBool) -> std::result::Result<i64, String> { let part = to.with_extension("part"); write(t, how, to, &part, on, || room(&part)) }
const FULL: &str = "The disk is nearly full";
fn write(t: &Tap, how: Tracks, to: &Path, part: &Path, on: &AtomicBool, room: impl Fn() -> u64) -> std::result::Result<i64, String> {
    if room() < ROOM { return Err(FULL.into()); }
    let began = now();
    let start = loop {
        if let Some(at) = t.store.lock().ok().and_then(|s| s.pictures.iter().rev().find(|p| p.key && p.at <= began).or(s.pictures.front()).map(|p| p.at)) { break at; }
        if now() - began > 5 * SECOND || !on.load(SeqCst) { return Err(NOTHING.into()); }
        std::thread::sleep(Duration::from_millis(30));
    };
    let w = Writer::new(part, &t.shape, &t.head(), how.many(), start).map_err(words)?;
    // `held`: the last picture waits, because nobody knows yet how long it is shown
    let (mut last, mut heard, mut torn, mut held, mut looks) = (start - 1, moment(start), false, None, 0);
    let r = loop {
        looks += 1;
        let full = looks % 8 == 0 && room() < ROOM;
        let ends = full || !on.load(SeqCst);
        let until = if ends { let e = now(); std::thread::sleep(Duration::from_millis(250)); e } else { now() - SECOND / 2 };
        let Ok(s) = t.store.lock() else { break Err("Something else went wrong".into()) };
        // The disk was so slow that pictures are gone. The next ones build on them, so it goes on with a whole one.
        torn |= s.pictures.front().is_some_and(|p| p.at > last + 1 && last >= start);
        let mut l: Vec<Arc<Picture>> = { let a = s.pictures.partition_point(|p| p.at <= last); s.pictures.range(a..s.pictures.partition_point(|p| p.at <= until).max(a)).cloned().collect() };
        let to = moment(until).max(heard);
        let sound = how.of([0, 1].map(|n| s.sound[n].read(heard, to)));
        drop(s);
        if let Some(p) = l.last() { last = p.at; }
        if torn { l.drain(..l.iter().position(|p| p.key).unwrap_or(l.len())); torn = l.is_empty(); }
        l.splice(..0, held.take());
        let end = if ends { until } else { held = l.pop(); held.as_ref().map_or(until, |p| p.at) };
        if let Err(e) = lay(&w, &l, end, &sound, heard) { break Err(words(e)); }
        heard = to;
        if ends { last = last.max(until); break if full { Err(FULL.into()) } else { Ok(()) }; }
        std::thread::sleep(Duration::from_millis(250));
    };
    let done = w.end().map_err(words).and_then(|_| std::fs::rename(part, to).map_err(|e| e.to_string()));
    // Without its list nobody can play it, and it may be what fills the disk
    if done.is_err() { let _ = std::fs::remove_file(part); }
    done.and(r).map(|_| last - start)
}

#[cfg(test)]
mod tests {
    use super::{super::store::Store, *};
    use std::sync::Mutex;
    #[test]
    fn sound_lands_on_its_tracks() {
        let l = || [vec![1, 2], vec![10, 20]];
        let all = [(true, 0, vec![vec![1, 2]]), (true, 1, vec![vec![11, 22]]), (true, 2, vec![vec![1, 2], vec![10, 20]]), (false, 0, vec![]), (false, 1, vec![vec![10, 20]]), (false, 2, vec![vec![10, 20]])];
        for (pc, mic, want) in all { let t = Tracks { pc, mic }; assert_eq!((t.of(l()), t.many()), (want.clone(), want.len()), "{t:?}"); }
    }
    /// Packed by the processor, so that it runs on every PC: squares that move, and a tone
    fn tap(seconds: i64) -> Tap {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let d = std::env::temp_dir().join(format!("hyper-tap-{}-{:?}.mp4", std::process::id(), std::thread::current().id()));
        crate::viewer::save_tests::film(&d, (320, 200), seconds, 0);
        // Its pictures, still packed
        let mut l = vec![];
        let shape = Shape { w: 320, h: 200, fps: 30, quality: 1 };
        let head;
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(d.as_path()), None).unwrap();
            let t = r.GetNativeMediaType(0, 0).unwrap();
            let mut b = vec![0; t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).unwrap() as usize];
            t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut b, None).unwrap();
            head = b;
            loop {
                let (mut flags, mut at, mut s) = (0, 0, None);
                r.ReadSample(0, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s)).unwrap();
                if let Some(s) = s { let b = s.ConvertToContiguousBuffer().unwrap(); let (mut p, mut n) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut n)).unwrap(); l.push(Picture { at, key: s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1, data: std::slice::from_raw_parts(p, n as usize).to_vec() }); b.Unlock().unwrap(); }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
            }
        }
        std::fs::remove_file(d).unwrap();
        let began = now() - seconds * SECOND;
        let mut s = Store::new(600, usize::MAX);
        for t in &mut s.sound { t.put(moment(began), &(0..seconds as usize * RATE as usize).flat_map(|n| { let v = ((n as f32 * 0.0576).sin() * 9000.0) as i16; [v, v] }).collect::<Vec<_>>()); }
        for p in l { s.push(Picture { at: p.at + began, ..p }); }
        Tap { store: Arc::new(Mutex::new(s)), shape, first: Arc::new(Mutex::new(head)) }
    }
    fn folder(name: &str) -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("hyper-mux-{name}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn a_clip_plays_from_its_first_picture() {
        let (t, d) = (tap(8), folder("clip"));
        let end = t.store.lock().unwrap().pictures.back().unwrap().at;
        for (how, tracks) in [(Tracks { pc: true, mic: 2 }, 2), (Tracks { pc: true, mic: 1 }, 1), (Tracks { pc: false, mic: 0 }, 0)] {
            let to = d.join("a # 100%.mp4");
            let long = clip(&t, how, 3 * SECOND, end, &to).unwrap() as f64 / SECOND as f64;
            let (l, sounds, size) = crate::viewer::save_tests::seen(&to);
            assert!((2.95..4.1).contains(&long) && size == (320, 200) && l[0].0 == 0.0, "{long} {size:?} {}", l[0].0);
            assert!((l.len() as f64 / 30.0 - long).abs() < 0.1 && l.windows(2).all(|w| (w[1].0 - w[0].0 - 1.0 / 30.0).abs() < 0.002), "{} pictures, {long} seconds", l.len());
            assert!(sounds.len() == tracks && sounds.iter().all(|s| (s - long).abs() < 0.08), "{sounds:?} {long}");
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing unfinished stays");
        }
        assert!(clip(&t, Tracks { pc: true, mic: 0 }, SECOND, 5, &d.join("b.mp4")).is_err());
        assert!(clip(&t, Tracks { pc: true, mic: 0 }, SECOND, end, &d.join("not there").join("b.mp4")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn a_recording_reads_along() {
        let (all, d) = (tap(6), folder("film"));
        // Pictures come one after the other, as from the screen
        let t = Tap { store: Arc::new(Mutex::new(Store::new(0, usize::MAX))), ..all.clone() };
        let (on, to) = (Arc::new(AtomicBool::new(true)), d.join("a.mp4"));
        let (o, u, p) = (on.clone(), t.clone(), to.clone());
        let film = std::thread::spawn(move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } record(&u, Tracks { pc: true, mic: 0 }, &p, &o) });
        let from: Vec<Arc<Picture>> = all.store.lock().unwrap().pictures.iter().cloned().collect();
        let began = now();
        for p in from.iter().take(90) {
            let at = began + p.at - from[0].at;
            std::thread::sleep(Duration::from_micros(((at - now()).max(0) / 10) as u64));
            let mut s = t.store.lock().unwrap();
            s.sound[0].put(moment(at), &[500; 3200]);
            s.push(Picture { at, key: p.key, data: p.data.clone() });
        }
        on.store(false, SeqCst);
        let long = film.join().unwrap().unwrap() as f64 / SECOND as f64;
        let (l, sounds, _) = crate::viewer::save_tests::seen(&to);
        // Up to the moment it was stopped, which is a little after the last picture
        assert!(l.len() == 90 && (89.0 / 30.0 - 0.01..89.0 / 30.0 + 0.4).contains(&long), "{} pictures, {long}", l.len());
        assert!(sounds.len() == 1 && (sounds[0] - long).abs() < 0.12, "{sounds:?}");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        // Stopped at once, before anything is old enough to be written
        on.store(true, SeqCst);
        t.store.lock().unwrap().push(Picture { at: now() - SECOND / 10, key: true, data: from[0].data.clone() });
        let (o, u, p) = (on.clone(), t.clone(), d.join("b.mp4"));
        let film = std::thread::spawn(move || record(&u, Tracks { pc: true, mic: 0 }, &p, &o));
        std::thread::sleep(Duration::from_millis(60));
        on.store(false, SeqCst);
        assert!(film.join().unwrap().is_ok() && d.join("b.mp4").exists());
        // Stopped before a picture came
        let t = Tap { store: Arc::new(Mutex::new(Store::new(0, usize::MAX))), ..all };
        assert_eq!(record(&t, Tracks { pc: true, mic: 0 }, &to, &AtomicBool::new(false)), Err(NOTHING.into()));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A screen that stands still gives one picture a second. The film is as long as it was, each picture stands as long as it did, and the sound goes on.
    #[test]
    fn what_stands_still_keeps_its_time() {
        let (all, d) = (tap(4), folder("still"));
        let from: Vec<Arc<Picture>> = all.store.lock().unwrap().pictures.iter().cloned().collect();
        let began = now() - 6 * SECOND;
        let mut s = Store::new(600, usize::MAX);
        s.sound[0].put(moment(began), &vec![300; 6 * RATE as usize * 2]);
        // Half a second of movement, 2.6 seconds with one picture each, and movement again
        let at: Vec<i64> = (0..15).map(|n| n * SECOND / 30).chain([15, 25, 35].map(|n| n * SECOND / 10)).chain((0..15).map(|n| 41 * SECOND / 10 + n * SECOND / 30)).collect();
        for (p, at) in from.iter().zip(&at) { s.push(Picture { at: began + at, key: p.key, data: p.data.clone() }); }
        let t = Tap { store: Arc::new(Mutex::new(s)), ..all };
        let (to, end) = (d.join("a.mp4"), began + 55 * SECOND / 10);
        let long = clip(&t, Tracks { pc: true, mic: 0 }, 60 * SECOND, end, &to).unwrap();
        let (l, sounds, _) = crate::viewer::save_tests::seen(&to);
        assert_eq!((long, l.len()), (55 * SECOND / 10, at.len()));
        for (p, at) in l.iter().zip(&at) { assert!((p.0 - *at as f64 / SECOND as f64).abs() < 0.003, "{} instead of {at}", p.0); }
        assert!((sounds[0] - 5.5).abs() < 0.08, "{sounds:?}");
        let whole = unsafe { let r = MFCreateSourceReaderFromURL(&HSTRING::from(to.as_path()), None).unwrap(); u64::try_from(&r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).unwrap()).unwrap() };
        assert!((whole as i64 - 55 * SECOND / 10).abs() < SECOND / 10, "the last picture stays to the end: {whole}");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The disk is full before and in the middle: what is there can be played
    #[test]
    fn ends_before_the_disk_is_full() {
        let (t, d) = (tap(6), folder("full"));
        let (to, part, how) = (d.join("a.mp4"), d.join("a.part"), Tracks { pc: true, mic: 0 });
        assert_eq!(write(&t, how, &to, &part, &AtomicBool::new(true), || ROOM - 1), Err(FULL.into()));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "nothing is begun");
        let asked = std::cell::Cell::new(0);
        let r = write(&t, how, &to, &part, &AtomicBool::new(true), || { asked.set(asked.get() + 1); if asked.get() > 1 { 5 } else { ROOM } });
        assert!(r == Err(FULL.into()) && std::fs::read_dir(&d).unwrap().count() == 1);
        assert!(!crate::viewer::save_tests::seen(&to).0.is_empty());
        assert!(room(&d) > 0 && room(&d) < u64::MAX);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// More than the 4 GB that old MP4 files could hold: some minutes of a game. AB_FOLDER needs 5 GB.
    #[test]
    #[ignore = "writes 5 GB"]
    fn a_long_one() {
        let Some(d) = std::env::var_os("AB_FOLDER").map(std::path::PathBuf::from) else { return };
        let t = tap(4);
        let l: Vec<Arc<Picture>> = t.store.lock().unwrap().pictures.iter().cloned().collect();
        let to = d.join("long.mp4");
        let w = Writer::new(&to, &t.shape, &t.head(), 1, l[0].at).unwrap();
        let mut n = 0i64;
        while n * 1_000_000 < 4_800_000_000 {
            let p = &l[n as usize % l.len()];
            // Filler that decoders skip (NAL type 12)
            let mut data = p.data.clone();
            data.extend([0, 0, 0, 1, 12]);
            data.resize(1_000_000 - 1, 0xFF);
            data.push(0x80);
            let at = l[0].at + n * SECOND / 30;
            w.picture(&Picture { at, key: p.key, data }, 0).unwrap();
            w.sound(0, moment(at), &[0; 3200]).unwrap();
            n += 1;
        }
        w.end().unwrap();
        println!("{n} pictures, {} MB", std::fs::metadata(to).unwrap().len() >> 20);
    }
}
