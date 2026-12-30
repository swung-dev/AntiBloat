//! Playback with IMFMediaEngine, rendering straight into a window or giving away single pictures.
use crate::{sys::media::Pixels, ui::win};
use std::{cell::{Cell, RefCell}, path::Path};
use windows::{
    Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{IDXGIAdapter, Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC}}, Imaging::{GUID_WICPixelFormat32bppBGRA, WICBitmapCacheOnLoad}}, Media::MediaFoundation::*, System::Com::{CLSCTX_ALL, CoCreateInstance}},
    core::{BSTR, HSTRING, IUnknown, Interface, implement},
};

#[implement(IMFMediaEngineNotify)]
struct Told { to: isize, message: u32, turn: usize }
#[allow(non_snake_case)]
impl IMFMediaEngineNotify_Impl for Told_Impl { fn EventNotify(&self, event: u32, _: usize, _: u32) -> windows::core::Result<()> { win::post(HWND(self.to as _), self.message, event as usize, self.turn as isize); Ok(()) } }

pub struct Player { engine: IMFMediaEngineEx, /** `None`: the processor decodes */ card: Option<ID3D11Device>, /** Where the card puts a picture, and where it can be read */ made: RefCell<Option<((u32, u32), [ID3D11Texture2D; 2])>>, /** Moment of the last picture */ last: Cell<f64> }
impl Player {
    /// `stage`: video window. None at all: the pictures come from `picture`. `message` is sent to `tell` with the event and `turn`.
    pub fn open(p: &Path, stage: HWND, tell: HWND, message: u32, turn: usize) -> windows::core::Result<Player> {
        unsafe {
            ready();
            let mut a = None;
            MFCreateAttributes(&mut a, 4)?;
            let a = a.ok_or(E_FAIL)?;
            let n: IMFMediaEngineNotify = Told { to: tell.0 as isize, message, turn }.into();
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &n)?;
            if !stage.is_invalid() { a.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, stage.0 as u64)?; }
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            // Falls back to software decoding
            let card = card().ok();
            if let Some((_, m)) = &card { a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &m.cast::<IUnknown>()?)?; }
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            let engine: IMFMediaEngineEx = f.CreateInstance(0, &a)?.cast()?;
            // As a byte stream, because # and % would break a URL
            let b = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(p))?;
            engine.SetSourceFromByteStream(&b, &BSTR::from(p.to_string_lossy().as_ref()))?;
            Ok(Player { engine, card: card.map(|c| c.0), made: RefCell::default(), last: Cell::new(0.0) })
        }
    }
    pub fn play(&self, on: bool) { unsafe { let _ = if on { if self.engine.IsEnded().as_bool() { let _ = self.engine.SetCurrentTime(0.0); } self.engine.Play() } else { self.engine.Pause() }; } }
    pub fn plays(&self) -> bool { unsafe { !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool() } }
    pub fn at(&self) -> f64 { unsafe { self.engine.GetCurrentTime() } }
    pub fn long(&self) -> f64 { let d = unsafe { self.engine.GetDuration() }; if d.is_finite() { d.max(0.0) } else { 0.0 } }
    pub fn seek(&self, to: f64) { unsafe { let _ = self.engine.SetCurrentTime(to.clamp(0.0, self.long())); } }
    pub fn seeks(&self) -> bool { unsafe { self.engine.IsSeeking().as_bool() } }
    /// To the next or the last picture
    pub fn step(&self, on: bool) { unsafe { let _ = self.engine.FrameStep(on); } }
    /// The newest picture in this size, and its moment. `again`: also one that was there before.
    pub fn picture(&self, (w, h): (u32, u32), again: bool) -> Option<(f64, Pixels)> {
        unsafe {
            let mut at = 0i64;
            // By hand, because "no new one" is a success too
            let new = (Interface::vtable(&self.engine).base__.OnVideoStreamTick)(self.engine.as_raw(), &mut at) == S_OK;
            if new { self.last.set(at as f64 / 1e7); } else if !again { return None; }
            let (all, black) = (RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 });
            let mut data = vec![0u8; (w * h * 4) as usize];
            if let Some(d) = &self.card {
                let mut made = self.made.borrow_mut();
                if made.as_ref().is_none_or(|m| m.0 != (w, h)) {
                    let make = |usage, bind: D3D11_BIND_FLAG, read: D3D11_CPU_ACCESS_FLAG| { let mut t = None; d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind.0 as u32, CPUAccessFlags: read.0 as u32, MiscFlags: 0 }, None, Some(&mut t)).ok()?; t };
                    *made = Some(((w, h), [make(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_FLAG(0))?, make(D3D11_USAGE_STAGING, D3D11_BIND_FLAG(0), D3D11_CPU_ACCESS_READ)?]));
                }
                let [to, read] = &made.as_ref()?.1;
                self.engine.TransferVideoFrame(&to.cast::<IUnknown>().ok()?, None, &all, Some(&black)).ok()?;
                let c = d.GetImmediateContext().ok()?;
                c.CopyResource(read, to);
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                c.Map(read, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
                for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() { std::ptr::copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), row.as_mut_ptr(), row.len()); }
                c.Unmap(read, 0);
            } else {
                let b = super::picture::factory().ok()?.CreateBitmap(w, h, &GUID_WICPixelFormat32bppBGRA, WICBitmapCacheOnLoad).ok()?;
                self.engine.TransferVideoFrame(&b.cast::<IUnknown>().ok()?, None, &all, Some(&black)).ok()?;
                b.CopyPixels(std::ptr::null(), w * 4, &mut data).ok()?;
            }
            for d in data.chunks_exact_mut(4) { d[3] = 255; }
            Some((self.last.get(), Pixels { w, h, data }))
        }
    }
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

pub fn ready() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| unsafe { let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL); }); }
pub fn card() -> windows::core::Result<(ID3D11Device, IMFDXGIDeviceManager)> { card_of(None) }
/// `None`: the first one
pub fn card_of(a: Option<&IDXGIAdapter>) -> windows::core::Result<(ID3D11Device, IMFDXGIDeviceManager)> {
    #[cfg(test)]
    if std::env::var_os("AB_NOCARD").is_some() { return Err(E_FAIL.into()); }
    unsafe {
        let mut d = None;
        D3D11CreateDevice(a, if a.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE }, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        let d = d.ok_or(E_FAIL)?;
        let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let (mut token, mut m) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut m)?;
        let m = m.ok_or(E_FAIL)?;
        m.ResetDevice(&d, token)?;
        Ok((d, m))
    }
}
