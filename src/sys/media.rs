//! What is playing, in any app that tells Windows. A thread of its own sleeps until the app says that something changed.
use crate::ui::win;
use std::{sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}}, time::{Duration, Instant}};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status}, Media::MediaPlaybackAutoRepeatMode as Repeat,
    Storage::Streams::DataReader,
    Win32::{Foundation::HWND, Graphics::Imaging::*, System::Com::*},
};

pub struct Pixels { pub w: u32, pub h: u32, pub data: Vec<u8> }

#[derive(Clone, Default)]
pub struct Song { pub title: String, pub artist: String, pub playing: bool, pub at: f64, pub length: f64, pub seen: Option<Instant>, pub can_seek: bool, pub cover: Option<Arc<Pixels>>, pub album: String, pub player: String, /** `None`: this player cannot. */ pub shuffle: Option<bool>, /** 0 off, 1 this song, 2 all. */ pub repeat: Option<u8>, /** The colour most of the lively pixels of the cover share. */ pub color: Option<u32> }
impl Song {
    pub fn position(&self) -> f64 { let run = if self.playing { self.seen.map_or(0.0, |s| s.elapsed().as_secs_f64()) } else { 0.0 }; (self.at + run).clamp(0.0, self.length.max(0.0)) }
}

pub enum Do { /** Another player. */ Who, /** Another song, or it was stopped. */ Look, /** Only where it stands. */ Line, Toggle, Next, Back, Seek(f64), Shuffle(bool), Repeat(u8), End }

pub struct Media { to: Sender<Do>, song: Arc<Mutex<Song>> }
impl Media {
    /// `message` comes to `h` whenever the song is another one or stands elsewhere.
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
    while let Ok(first) = from.recv() {
        // Players report a new song in several steps. Wait until they are through.
        let mut all = vec![first];
        if matches!(all[0], Do::Look | Do::Who) { std::thread::sleep(Duration::from_millis(60)); }
        all.extend(from.try_iter());
        for d in &all {
            let Some(s) = &session else { if matches!(d, Do::End) { return Ok(()); } continue };
            let _ = match d {
                Do::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                Do::Next => s.TrySkipNextAsync().map(|_| ()),
                Do::Back => s.TrySkipPreviousAsync().map(|_| ()),
                Do::Seek(p) => s.TryChangePlaybackPositionAsync((p * 1e7) as i64).map(|_| ()),
                Do::Shuffle(on) => s.TryChangeShuffleActiveAsync(*on).map(|_| ()),
                Do::Repeat(n) => s.TryChangeAutoRepeatModeAsync(match n { 1 => Repeat::Track, 2 => Repeat::List, _ => Repeat::None }).map(|_| ()),
                Do::Who | Do::Look | Do::Line => Ok(()),
                Do::End => return Ok(()),
            };
        }
        // Players say every second or oftener where the song stands. As long as that is where it was going to be, there is nothing to do
        if all.iter().all(|d| matches!(d, Do::Line)) && let Some(s) = &session && let Ok((at, length)) = stands(s, last.playing) && (at - last.position()).abs() < 1.0 && (length - last.length).abs() < 0.5 { continue; }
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

/// Where the song stands right now, and how long it is, in seconds.
fn stands(s: &Session, playing: bool) -> windows::core::Result<(f64, f64)> {
    let line = s.GetTimelineProperties()?;
    let sec = |t: windows::Foundation::TimeSpan| t.duration as f64 / 1e7;
    // The position was true at LastUpdatedTime, which counts 100 ns since 1601
    let since = line.LastUpdatedTime().map(|t| { let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()); now - (t.universal_time as f64 / 1e7 - 11_644_473_600.0) }).unwrap_or(0.0);
    let run = if playing && (0.0..86400.0).contains(&since) { since } else { 0.0 };
    Ok((sec(line.Position()?) + run, sec(line.EndTime()?) - sec(line.StartTime()?)))
}
fn read(s: &Session, last: &Song) -> windows::core::Result<Song> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let (at, length) = stands(s, playing)?;
    let can = info.Controls()?;
    let mut song = Song {
        album: p.AlbumTitle().map(|t| t.to_string_lossy()).unwrap_or_default(), player: super::audio::player_name(&s.SourceAppUserModelId()?.to_string_lossy()), color: None,
        shuffle: can.IsShuffleEnabled().unwrap_or(false).then(|| info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false)),
        repeat: can.IsRepeatEnabled().unwrap_or(false).then(|| match info.AutoRepeatMode().and_then(|v| v.Value()) { Ok(Repeat::Track) => 1, Ok(Repeat::List) => 2, _ => 0 }),
        title: p.Title()?.to_string_lossy(), artist: p.Artist()?.to_string_lossy(), playing, at, length,
        seen: Some(Instant::now()), can_seek: info.Controls()?.IsPlaybackPositionEnabled().unwrap_or(false), cover: None,
    };
    let same = song.title == last.title && song.artist == last.artist;
    song.cover = if same && last.cover.is_some() { last.cover.clone() } else { p.Thumbnail().ok().and_then(|t| cover(&t).ok()).map(Arc::new) };
    song.color = if same && last.cover.is_some() { last.color } else { song.cover.as_ref().and_then(|c| strongest(&c.data)) };
    Ok(song)
}

/// Grey pictures have none.
fn strongest(p: &[u8]) -> Option<u32> {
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

/// Any picture file Windows can read, cut to a square.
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
