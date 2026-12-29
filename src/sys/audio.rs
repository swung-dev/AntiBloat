//! Volume, sessions and devices (Core Audio).
use windows::Win32::{Media::Audio::{Endpoints::*, *}, System::Com::*};

fn volume() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}
/// Volume and mute. `None`: no output device.
pub fn level() -> Option<(f32, bool)> {
    // GetDefaultAudioEndpoint is slow, so cache it for a few seconds
    thread_local!(static KEPT: std::cell::RefCell<Option<(IAudioEndpointVolume, std::time::Instant)>> = const { std::cell::RefCell::new(None) });
    KEPT.with_borrow_mut(|k| unsafe {
        if k.as_ref().is_none_or(|k| k.1.elapsed().as_secs() >= 5) { *k = volume().ok().map(|v| (v, std::time::Instant::now())); }
        let v = &k.as_ref()?.0;
        let r = v.GetMasterVolumeLevelScalar().and_then(|l| Ok((l, v.GetMute()?.as_bool())));
        if r.is_err() { *k = None; }
        r.ok()
    })
}
pub fn set(to: f32) {
    if crate::DRY { return; }
    unsafe { if let Ok(v) = volume() { let _ = v.SetMasterVolumeLevelScalar(to.clamp(0.0, 1.0), std::ptr::null()); if to > 0.0 { let _ = v.SetMute(false, std::ptr::null()); } } } }
pub fn mute(on: bool) {
    if crate::DRY { return; }
    unsafe { if let Ok(v) = volume() { let _ = v.SetMute(on, std::ptr::null()); } } }


use super::windows::path_of;
use crate::ui::win;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}};
use windows::{Win32::Foundation::HWND, core::Interface};

/// "Spotify.exe" and "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify" -> "Spotify"
pub fn player_name(id: &str) -> String {
    let low = id.to_lowercase();
    const KNOWN: &[(&str, &str)] = &[("spotify", "Spotify"), ("chrome", "Chrome"), ("msedge", "Edge"), ("firefox", "Firefox"), ("308046b0af4a39cb", "Firefox"), ("brave", "Brave"), ("vlc", "VLC"), ("zunemusic", "Media Player"), ("tidal", "TIDAL"), ("foobar", "foobar2000"), ("discord", "Discord"), ("apple", "Apple Music"), ("youtube", "YouTube Music")];
    if let Some(k) = KNOWN.iter().find(|k| low.contains(k.0)) { return k.1.into(); }
    let n = id.rsplit(['!', '\\']).next().unwrap_or(id);
    super::apps::spaced(n.strip_suffix(".exe").unwrap_or(n))
}

pub struct Voice { id: u32, volume: ISimpleAudioVolume, meter: IAudioMeterInformation }
/// On all devices, a program can use another one than the default
pub fn voices(player: &str) -> Vec<Voice> {
    let mut l = vec![];
    if player.is_empty() { return l; }
    let mut look = || -> windows::core::Result<()> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let outs = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..outs.GetCount()? {
                let Ok(m) = outs.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let s = m.GetSessionEnumerator()?;
                for n in 0..s.GetCount()? {
                    let Ok(c) = s.GetSession(n).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                    let id = c.GetProcessId().unwrap_or(0);
                    let exe = path_of(id);
                    if exe.is_empty() || player_name(exe.rsplit('\\').next().unwrap_or("")) != player { continue; }
                    if let (Ok(volume), Ok(meter)) = (c.cast(), c.cast()) { l.push(Voice { id, volume, meter }); }
                }
            }
            Ok(())
        }
    };
    let _ = look();
    l
}
/// Loudest session of a player. Needs COM.
pub fn sounding(player: &str) -> Option<u32> { voices(player).iter().map(|v| (unsafe { v.meter.GetPeakValue() }.unwrap_or(0.0), v.id)).fold(None, |a: Option<(f32, u32)>, b| if a.is_none_or(|a| b.0 > a.0) { Some(b) } else { a }).map(|v| v.1) }
/// Session volume, or the master volume if there is no session
pub fn player_level(v: &[Voice]) -> Option<(f32, bool)> { match v.first() { Some(o) => unsafe { Some((o.volume.GetMasterVolume().ok()?, o.volume.GetMute().ok()?.as_bool())) }, None => level() } }
pub fn player_set(v: &[Voice], to: f32) {
    if crate::DRY { return; }
    if v.is_empty() { return set(to); } for o in v { unsafe { let _ = o.volume.SetMasterVolume(to.clamp(0.0, 1.0), std::ptr::null()); if to > 0.0 { let _ = o.volume.SetMute(false, std::ptr::null()); } } } }
pub fn player_mute(v: &[Voice], on: bool) {
    if crate::DRY { return; }
    if v.is_empty() { return mute(on); } for o in v { unsafe { let _ = o.volume.SetMute(on, std::ptr::null()); } } }

static WANTED: AtomicBool = AtomicBool::new(false);
static RUNS: AtomicBool = AtomicBool::new(false);
static LOUD: AtomicU32 = AtomicU32::new(0);
static PLAYER: Mutex<String> = Mutex::new(String::new());
static HEAR: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Peak meter, 0 to 1
pub fn loudness() -> f32 { f32::from_bits(LOUD.load(SeqCst)) }
/// Peak meter 8 times a second for the bars, posts `message`
pub fn listen(on: bool, player: &str, to: Vec<isize>, message: u32) {
    if let Ok(mut p) = PLAYER.lock() && *p != player { *p = player.into(); }
    if let Ok(mut h) = HEAR.lock() { *h = to; }
    WANTED.store(on, SeqCst);
    if !on || RUNS.swap(true, SeqCst) { return; }
    let tell = move || if let Ok(l) = HEAR.lock() { for h in l.iter() { win::post(HWND(*h as _), message, 0, 0); } };
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let (mut who, mut list, mut looked, mut quiet) = (String::new(), vec![], None::<std::time::Instant>, 0u32);
        while WANTED.load(SeqCst) {
            let p = PLAYER.lock().map(|p| p.clone()).unwrap_or_default();
            if p != who || (list.is_empty() && looked.is_none_or(|t| t.elapsed().as_secs() > 4)) { list = voices(&p); who = p; looked = Some(std::time::Instant::now()); }
            let peak = list.iter().filter_map(|v| unsafe { v.meter.GetPeakValue().ok() }).fold(0.0f32, f32::max);
            LOUD.store(peak.to_bits(), SeqCst);
            // Stop posting after two seconds of silence
            quiet = if peak > 0.0002 { 0 } else { quiet + 1 };
            if quiet < 16 { tell(); }
            std::thread::sleep(std::time::Duration::from_millis(if quiet < 16 { 125 } else { 500 }));
        }
        drop(list);
        LOUD.store(0, SeqCst);
        unsafe { CoUninitialize(); }
        RUNS.store(false, SeqCst);
        tell(); // so the bars come to rest
    });
}


/// One program with all of its sessions
pub struct Channel { pub exe: String, pub name: String, pub voices: Vec<Voice>, /** Active session */ pub active: bool }
impl Channel {
    pub fn peak(&self) -> f32 { self.voices.iter().filter_map(|v| unsafe { v.meter.GetPeakValue().ok() }).fold(0.0, f32::max) }
    pub fn level(&self) -> (f32, bool) { self.voices.first().map_or((0.0, true), |v| unsafe { (v.volume.GetMasterVolume().unwrap_or(0.0), v.volume.GetMute().is_ok_and(|m| m.as_bool())) }) }
}
fn all() -> windows::core::Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
/// By name, system sounds last. Sorting by volume would jump around.
pub fn channels() -> Vec<Channel> {
    let mut l: Vec<Channel> = vec![];
    let mut look = || -> windows::core::Result<()> {
        unsafe {
            let outs = all()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..outs.GetCount()? {
                let Ok(m) = outs.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let s = m.GetSessionEnumerator()?;
                for n in 0..s.GetCount()? {
                    let Ok(c) = s.GetSession(n).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                    let state = c.GetState().unwrap_or(AudioSessionStateExpired);
                    if state == AudioSessionStateExpired { continue; }
                    let system = c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                    let exe = if system { String::new() } else { path_of(c.GetProcessId().unwrap_or(0)) };
                    if exe.is_empty() && !system { continue; }
                    let (Ok(volume), Ok(meter)) = (c.cast(), c.cast()) else { continue };
                    let v = Voice { id: 0, volume, meter };
                    let active = state == AudioSessionStateActive;
                    match l.iter_mut().find(|x| x.exe == exe) { Some(x) => { x.active |= active; x.voices.push(v); } None => l.push(Channel { name: if system { "System sounds".into() } else { called(&exe) }, exe, voices: vec![v], active }) }
                }
            }
            Ok(())
        }
    };
    let _ = look();
    l.sort_by_key(|c| (c.exe.is_empty(), c.name.to_lowercase()));
    l
}
/// Programs that play or record sound right now, on any device: whole paths, lower case. Needs COM.
pub fn heard() -> std::collections::HashSet<String> {
    let mut l = std::collections::HashSet::new();
    let mut look = |way| -> windows::core::Result<()> {
        unsafe {
            let devices = all()?.EnumAudioEndpoints(way, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let Ok(s) = devices.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
                for n in 0..s.GetCount()? { if let Ok(c) = s.GetSession(n).and_then(|c| c.cast::<IAudioSessionControl2>()) && c.GetState().is_ok_and(|s| s == AudioSessionStateActive) { l.insert(path_of(c.GetProcessId().unwrap_or(0)).to_lowercase()); } }
            }
            Ok(())
        }
    };
    let _ = look(eRender);
    let _ = look(eCapture);
    l
}
fn called(exe: &str) -> String { let p = player_name(exe.rsplit('\\').next().unwrap_or("")); if p.contains(' ') || p.chars().next().is_some_and(|c| c.is_uppercase()) && !p.to_lowercase().starts_with("discord") && ["Spotify", "Chrome", "Edge", "Firefox", "Brave", "VLC"].contains(&p.as_str()) { p } else { super::apps::name_of(exe) } }

#[derive(Clone, PartialEq, Debug)]
pub struct Device { pub id: String, pub name: String, pub main: bool }
/// Outputs or inputs
pub fn devices(input: bool) -> Vec<Device> {
    let way = if input { eCapture } else { eRender };
    let look = || -> windows::core::Result<Vec<Device>> {
        unsafe {
            let e = all()?;
            let id = |d: &IMMDevice| d.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default();
            let main = e.GetDefaultAudioEndpoint(way, eMultimedia).map(|d| id(&d)).unwrap_or_default();
            let l = e.EnumAudioEndpoints(way, DEVICE_STATE_ACTIVE)?;
            Ok((0..l.GetCount()?).filter_map(|n| l.Item(n).ok()).map(|d| {
                let i = id(&d);
                let name = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
                Device { main: i == main, id: i, name }
            }).collect())
        }
    };
    look().unwrap_or_default()
}
/// "Speakers (Realtek(R) Audio)" -> "Speakers", "Realtek Audio"
pub fn short(name: &str) -> (String, String) { match name.split_once(" (") { Some((a, b)) => (a.into(), b.strip_suffix(')').unwrap_or(b).replace("(R)", "")), None => (name.into(), String::new()) } }

/// Undocumented interface to set the default device, unchanged since Windows 7
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn mix(&self) -> windows::core::HRESULT; fn format(&self) -> windows::core::HRESULT; fn reset(&self) -> windows::core::HRESULT; fn set_format(&self) -> windows::core::HRESULT; fn period(&self) -> windows::core::HRESULT;
    fn set_period(&self) -> windows::core::HRESULT; fn share(&self) -> windows::core::HRESULT; fn set_share(&self) -> windows::core::HRESULT; fn value(&self) -> windows::core::HRESULT; fn set_value(&self) -> windows::core::HRESULT;
    fn choose(&self, id: windows::core::PCWSTR, role: ERole) -> windows::core::HRESULT;
}
/// Sets the default device
pub fn choose(id: &str) {
    if crate::DRY { return; }
    let id = windows::core::HSTRING::from(id);
    unsafe { if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL) { for r in [eConsole, eMultimedia, eCommunications] { let _ = p.choose(windows::core::PCWSTR(id.as_ptr()), r); } } }
}

/// Default device with volume and peak meter
pub struct Main { volume: IAudioEndpointVolume, meter: IAudioMeterInformation }
impl Main {
    pub fn new(input: bool) -> Option<Main> { unsafe { let d = all().ok()?.GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eMultimedia).ok()?; Some(Main { volume: d.Activate(CLSCTX_ALL, None).ok()?, meter: d.Activate(CLSCTX_ALL, None).ok()? }) } }
    pub fn level(&self) -> (f32, bool) { unsafe { (self.volume.GetMasterVolumeLevelScalar().unwrap_or(0.0), self.volume.GetMute().is_ok_and(|m| m.as_bool())) } }
    pub fn peak(&self) -> f32 { unsafe { self.meter.GetPeakValue().unwrap_or(0.0) } }
    pub fn set(&self, to: f32) {
        if crate::DRY { return; }
        unsafe { let _ = self.volume.SetMasterVolumeLevelScalar(to.clamp(0.0, 1.0), std::ptr::null()); if to > 0.0 { let _ = self.volume.SetMute(false, std::ptr::null()); } }
    }
    pub fn mute(&self, on: bool) {
        if crate::DRY { return; }
        unsafe { let _ = self.volume.SetMute(on, std::ptr::null()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_programs_and_devices() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let l = channels();
        println!("{} programs in {:.1} ms: {:?}", l.len(), t.elapsed().as_secs_f64() * 1000.0, l.iter().map(|c| (c.name.as_str(), c.level(), c.peak(), c.active, c.voices.len())).collect::<Vec<_>>());
        for input in [false, true] { let d = devices(input); println!("{d:?} {:?}", Main::new(input).map(|m| (m.level(), m.peak()))); assert!(d.iter().filter(|d| d.main).count() <= 1 && d.iter().all(|d| !d.name.is_empty())); }
        assert_eq!(short("Speakers (Realtek(R) Audio)"), ("Speakers".into(), "Realtek Audio".into()));
        assert_eq!(short("Headset"), ("Headset".into(), String::new()));
    }
}
