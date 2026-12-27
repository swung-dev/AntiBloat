//! Playback with IMFMediaEngine, rendering straight into a window.
use crate::ui::win;
use std::path::Path;
use windows::{
    Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM}, Media::MediaFoundation::*, System::Com::{CLSCTX_ALL, CoCreateInstance}},
    core::{BSTR, HSTRING, IUnknown, Interface, implement},
};

#[implement(IMFMediaEngineNotify)]
struct Told { to: isize, message: u32, turn: usize }
#[allow(non_snake_case)]
impl IMFMediaEngineNotify_Impl for Told_Impl { fn EventNotify(&self, event: u32, _: usize, _: u32) -> windows::core::Result<()> { win::post(HWND(self.to as _), self.message, event as usize, self.turn as isize); Ok(()) } }

pub struct Player { engine: IMFMediaEngineEx }
impl Player {
    /// `stage`: video window. `message` is sent to `tell` with the event and `turn`.
    pub fn open(p: &Path, stage: HWND, tell: HWND, message: u32, turn: usize) -> windows::core::Result<Player> {
        unsafe {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| { let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL); });
            let mut a = None;
            MFCreateAttributes(&mut a, 4)?;
            let a = a.ok_or(E_FAIL)?;
            let n: IMFMediaEngineNotify = Told { to: tell.0 as isize, message, turn }.into();
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &n)?;
            a.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, stage.0 as u64)?;
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            // Falls back to software decoding
            if let Ok(m) = card() { a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &m.cast::<IUnknown>()?)?; }
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let engine: IMFMediaEngineEx = f.CreateInstance(0, &a)?.cast()?;
            // As a byte stream, because # and % would break a URL
            let b = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(p))?;
            engine.SetSourceFromByteStream(&b, &BSTR::from(p.to_string_lossy().as_ref()))?;
            Ok(Player { engine })
        }
    }
    pub fn play(&self, on: bool) { unsafe { let _ = if on { if self.engine.IsEnded().as_bool() { let _ = self.engine.SetCurrentTime(0.0); } self.engine.Play() } else { self.engine.Pause() }; } }
    pub fn plays(&self) -> bool { unsafe { !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool() } }
    pub fn at(&self) -> f64 { unsafe { self.engine.GetCurrentTime() } }
    pub fn long(&self) -> f64 { let d = unsafe { self.engine.GetDuration() }; if d.is_finite() { d.max(0.0) } else { 0.0 } }
    pub fn seek(&self, to: f64) { unsafe { let _ = self.engine.SetCurrentTime(to.clamp(0.0, self.long())); } }
    pub fn loud(&self, v: f32, mute: bool) { unsafe { let _ = self.engine.SetVolume(v.clamp(0.0, 1.0) as f64); let _ = self.engine.SetMuted(mute); } }
    pub fn again(&self, on: bool) { unsafe { let _ = self.engine.SetLoop(on); } }
    /// Aspect ratio. `None`: audio only.
    pub fn shape(&self) -> Option<(u32, u32)> {
        unsafe {
            if !self.engine.HasVideo().as_bool() { return None; }
            let (mut w, mut h) = (0, 0);
            self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)).ok()?;
            (w > 0 && h > 0).then_some((w, h))
        }
    }
    /// Fills the window with the middle of the picture, `x` and `y`: the part of it that can be seen
    pub fn fill(&self, w: i32, h: i32, x: f32, y: f32) { unsafe { let _ = self.engine.UpdateVideoStream(Some(&MFVideoNormalizedRect { left: (1.0 - x) / 2.0, top: (1.0 - y) / 2.0, right: (1.0 + x) / 2.0, bottom: (1.0 + y) / 2.0 }), Some(&RECT { left: 0, top: 0, right: w, bottom: h }), None); } }
    /// In physical pixels
    pub fn fit(&self, w: i32, h: i32) { unsafe { let _ = self.engine.UpdateVideoStream(None, Some(&RECT { left: 0, top: 0, right: w, bottom: h }), Some(&MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 })); } }
}
impl Drop for Player { fn drop(&mut self) { unsafe { let _ = self.engine.Shutdown(); } } }

fn card() -> windows::core::Result<IMFDXGIDeviceManager> {
    unsafe {
        let mut d = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        let d = d.ok_or(E_FAIL)?;
        let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let (mut token, mut m) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut m)?;
        let m = m.ok_or(E_FAIL)?;
        m.ResetDevice(&d, token)?;
        Ok(m)
    }
}
