//! Current song from the system media session (GSMTC). Event driven.
use crate::ui::win;
use std::{sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, time::{Duration, Instant}};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status}, Media::MediaPlaybackAutoRepeatMode as Repeat,
    Storage::Streams::DataReader,
    Win32::{Foundation::HWND, Graphics::Imaging::*, System::Com::*},
};

pub struct Pixels { pub w: u32, pub h: u32, pub data: Vec<u8> }

#[derive(Clone, Default)]
pub struct Song { pub title: String, pub artist: String, pub playing: bool, pub at: f64, pub length: f64, pub seen: Option<Instant>, pub can_seek: bool, pub cover: Option<Arc<Pixels>>, pub album: String, pub player: String, /** `None`: not supported */ pub shuffle: Option<bool>, /** 0 off, 1 track, 2 all */ pub repeat: Option<u8>, /** Dominant colour of the cover */ pub color: Option<u32>, /** When the player reported its position */ stamp: i64 }
impl Song {
    pub fn position(&self) -> f64 { let run = if self.playing { self.seen.map_or(0.0, |s| s.elapsed().as_secs_f64()) } else { 0.0 }; (self.at + run).clamp(0.0, self.length.max(0.0)) }
}

pub enum Do { Who, Look, Line, Toggle, Next, Back, Seek(f64), Shuffle(bool), Repeat(u8), End }

pub struct Media { to: Sender<Do>, song: Arc<Mutex<Song>> }
impl Media {
    pub fn new(h: HWND, message: u32) -> Media {
        let (to, from) = channel();
        let song = Arc::new(Mutex::new(Song::default()));
        let (mine, back, h) = (song.clone(), to.clone(), h.0 as isize);
        std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if let Err(e) = listen(from, back, &mine, h, message) { crate::log(&format!("media: {e}")); }
        }).ok();
        Media { to, song }
    }
    pub fn song(&self) -> Song { self.song.lock().map(|s| s.clone()).unwrap_or_default() }
    pub fn tell(&self, d: Do) { let _ = self.to.send(d); }
}
impl Drop for Media { fn drop(&mut self) { self.tell(Do::End); } }

fn listen(from: Receiver<Do>, to: Sender<Do>, out: &Mutex<Song>, h: isize, message: u32) -> windows::core::Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let t = to.clone();
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Do::Who); Ok(()) }))?;
    let mut session: Option<Session> = None;
    let mut last = Song::default();
    let _ = to.send(Do::Who);
    let mut asked = false;
    loop {
        // A player that does nothing with a button sends nothing either, so look after a moment
        let first = match if asked { from.recv_timeout(Duration::from_millis(700)) } else { from.recv().map_err(|_| RecvTimeoutError::Disconnected) } { Ok(d) => d, Err(RecvTimeoutError::Timeout) => Do::Look, Err(_) => break };
        // Players update a new song in several steps, so debounce
        let mut all = vec![first];
        if matches!(all[0], Do::Look | Do::Who) { std::thread::sleep(Duration::from_millis(60)); }
        all.extend(from.try_iter());
        for d in &all {
            let Some(s) = &session else { if matches!(d, Do::End) { return Ok(()); } continue };
            let _ = match d {
                Do::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                Do::Next => s.TrySkipNextAsync().map(|_| ()),
                Do::Back => s.TrySkipPreviousAsync().map(|_| ()),
                // Remembered, so that a player that ends up somewhere else is noticed
                Do::Seek(p) => { (last.at, last.seen) = (*p, Some(Instant::now())); s.TryChangePlaybackPositionAsync((p * 1e7) as i64).map(|_| ()) }
                Do::Shuffle(on) => s.TryChangeShuffleActiveAsync(*on).map(|_| ()),
                Do::Repeat(n) => s.TryChangeAutoRepeatModeAsync(match n { 1 => Repeat::Track, 2 => Repeat::List, _ => Repeat::None }).map(|_| ()),
                Do::Who | Do::Look | Do::Line => Ok(()),
                Do::End => return Ok(()),
            };
        }
        // Right after a button the player still says the old thing, and the bar would jump back and forth
        asked = !all.iter().any(|d| matches!(d, Do::Who | Do::Look | Do::Line));
        if asked { continue; }
        // Ignore position updates that match the extrapolated position
        if all.iter().all(|d| matches!(d, Do::Line)) && let Some(s) = &session && let Ok((at, length, stamp)) = stands(s, last.playing, Some(&last)) && (at - last.position()).abs() < 1.0 && (length - last.length).abs() < 0.5 { (last.at, last.seen, last.stamp) = (last.position(), Some(Instant::now()), stamp); continue; }
        let now = if all.iter().any(|d| matches!(d, Do::Who)) { manager.GetCurrentSession().ok() } else { session.clone() };
        if now != session {
            if let Some(s) = &now {
                let (a, b, c) = (to.clone(), to.clone(), to.clone());
                let _ = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Do::Look); Ok(()) }));
                let _ = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Do::Look); Ok(()) }));
                let _ = s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = c.send(Do::Line); Ok(()) }));
            }
            session = now;
        }
        let song = session.as_ref().and_then(|s| read(s, &last).ok()).unwrap_or_default();
        last = song.clone();
        if let Ok(mut o) = out.lock() { *o = song; }
        win::post(HWND(h as _), message, 0, 0);
    }
    Ok(())
}

/// Players report their position every few seconds, here `since` seconds ago. `last`: the same song at the last look.
fn runs(told: f64, since: f64, stamp: i64, playing: bool, last: Option<&Song>) -> f64 {
    match last {
        // Nothing new. What was reported may be from before a pause or a jump.
        Some(l) if stamp > 0 && stamp == l.stamp => l.position(),
        // Paused just now: it has played on since then
        l if playing || l.is_some_and(|l| l.playing) => told + since,
        _ => told,
    }
}
/// Position and length in seconds, and when the player reported them
fn stands(s: &Session, playing: bool, last: Option<&Song>) -> windows::core::Result<(f64, f64, i64)> {
    let line = s.GetTimelineProperties()?;
    let sec = |t: windows::Foundation::TimeSpan| t.duration as f64 / 1e7;
    // LastUpdatedTime: 100 ns since 1601
    let stamp = line.LastUpdatedTime().map_or(0, |t| t.universal_time);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let since = Some(now - (stamp as f64 / 1e7 - 11_644_473_600.0)).filter(|s| (0.0..86400.0).contains(s)).unwrap_or(0.0);
    Ok((runs(sec(line.Position()?), since, stamp, playing, last), sec(line.EndTime()?) - sec(line.StartTime()?), stamp))
}
fn read(s: &Session, last: &Song) -> windows::core::Result<Song> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let (title, artist) = (p.Title()?.to_string_lossy(), p.Artist()?.to_string_lossy());
    let same = title == last.title && artist == last.artist;
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let (at, length, stamp) = stands(s, playing, Some(last).filter(|_| same))?;
    let can = info.Controls()?;
    let mut song = Song {
        album: p.AlbumTitle().map(|t| t.to_string_lossy()).unwrap_or_default(), player: super::audio::player_name(&s.SourceAppUserModelId()?.to_string_lossy()), color: None,
        shuffle: can.IsShuffleEnabled().unwrap_or(false).then(|| info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false)),
        repeat: can.IsRepeatEnabled().unwrap_or(false).then(|| match info.AutoRepeatMode().and_then(|v| v.Value()) { Ok(Repeat::Track) => 1, Ok(Repeat::List) => 2, _ => 0 }),
        title, artist, playing, at, length, stamp,
        seen: Some(Instant::now()), can_seek: info.Controls()?.IsPlaybackPositionEnabled().unwrap_or(false), cover: None,
    };
    song.cover = if same && last.cover.is_some() { last.cover.clone() } else { p.Thumbnail().ok().and_then(|t| cover(&t).ok()).map(Arc::new) };
    song.color = if same && last.cover.is_some() { last.color } else { song.cover.as_ref().and_then(|c| strongest(&c.data)) };
    Ok(song)
}

/// `None` for grey pictures
pub fn strongest(p: &[u8]) -> Option<u32> {
    let (mut weight, mut sum) = ([0f64; 24], [[0f64; 3]; 24]);
    for c in p.chunks_exact(4).step_by(7) {
        let (b, g, r) = (c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let d = hi - lo;
        if hi < 0.2 || d < 0.14 { continue; }
        let h = if hi == r { ((g - b) / d + 6.0) % 6.0 } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        let (n, w) = (((h * 4.0) as usize).min(23), d * hi);
        weight[n] += w;
        for (s, v) in sum[n].iter_mut().zip([r, g, b]) { *s += v * w; }
    }
    let n = (0..24).max_by(|a, b| weight[*a].total_cmp(&weight[*b]))?;
    if weight[n] < p.len() as f64 / 28.0 * 0.012 { return None; }
    let c = sum[n].map(|v| v / weight[n]);
    let lift = (0.82 / c[0].max(c[1]).max(c[2])).max(1.0); // bright enough on black
    Some(c.iter().fold(0, |a, v| a << 8 | ((v * lift).min(1.0) * 255.0 + 0.5) as u32))
}

fn cover(t: &windows::Storage::Streams::IRandomAccessStreamReference) -> windows::core::Result<Pixels> {
    let s = t.OpenReadAsync()?.join()?;
    let size = s.Size()?.min(16 << 20) as u32;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    r.LoadAsync(size)?.join()?;
    let mut bytes = vec![0u8; size as usize];
    r.ReadBytes(&mut bytes)?;
    picture(&bytes, 548)
}

/// Decodes and crops to a square
pub fn picture(bytes: &[u8], size: u32) -> windows::core::Result<Pixels> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = f.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let frame = f.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let side = w.min(h).max(1);
        let cut = f.CreateBitmapClipper()?;
        cut.Initialize(&frame, &WICRect { X: ((w - side) / 2) as i32, Y: ((h - side) / 2) as i32, Width: side as i32, Height: side as i32 })?;
        let scaled = f.CreateBitmapScaler()?;
        scaled.Initialize(&cut, size, size, WICBitmapInterpolationModeFant)?;
        let out = f.CreateFormatConverter()?;
        out.Initialize(&scaled, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut data = vec![0u8; (size * size * 4) as usize];
        out.CopyPixels(std::ptr::null(), size * 4, &mut data)?;
        Ok(Pixels { w: size, h: size, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The position never jumps back on a pause, a jump or when it goes on, whether or not the player reports it
    #[test]
    fn the_position_does_not_jump() {
        let ago = |s: f64| Instant::now().checked_sub(Duration::from_secs_f64(s));
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.1, "{a} instead of {b}");
        let song = |at: f64, seen: f64, playing: bool, stamp: i64| Song { at, seen: ago(seen), playing, stamp, length: 200.0, ..Default::default() };
        // Playing: reported 4 seconds ago at 30
        near(runs(30.0, 4.0, 9, true, None), 34.0);
        // Paused 4 seconds after the report, which is the newest there is, or newer than the last look
        near(runs(30.0, 4.0, 9, false, Some(&song(31.0, 3.0, true, 9))), 34.0);
        near(runs(30.0, 4.0, 9, false, Some(&song(10.0, 24.0, true, 5))), 34.0);
        // Still paused a minute later, and then it goes on
        for playing in [false, true] { near(runs(30.0, 64.0, 9, playing, Some(&song(34.0, 60.0, false, 9))), 34.0); }
        // Moved to 120 by hand, the player has said nothing yet. Then it does.
        near(runs(30.0, 4.0, 9, true, Some(&song(120.0, 0.0, true, 9))), 120.0);
        near(runs(120.0, 1.0, 10, true, Some(&song(120.0, 1.0, true, 9))), 121.0);
        near(runs(50.0, 1.0, 10, false, Some(&song(120.0, 5.0, false, 9))), 50.0);
        // Another song, paused, and a player that never says when
        near(runs(12.0, 500.0, 9, false, None), 12.0);
        near(runs(12.0, 0.0, 0, false, Some(&song(80.0, 5.0, false, 0))), 12.0);
    }
}
