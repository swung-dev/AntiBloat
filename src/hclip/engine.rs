//! Takes the pictures of one screen and lets the graphics card pack them. A picture never leaves the card before it is packed, which is why this costs so little.
use super::store::{Picture, SECOND, Store};
use crate::viewer::play;
use std::{mem::ManuallyDrop, collections::VecDeque, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::SeqCst}}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{
    Graphics::{Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession}, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32},
    Win32::{
        Foundation::*,
        Graphics::{Direct3D11::*, Dxgi::{Common::*, *}, Gdi::HMONITOR},
        Media::MediaFoundation::*,
        UI::WindowsAndMessaging::GetForegroundWindow, System::{Com::*, Performance::*, Threading::*, Variant::VARIANT, WinRT::{Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess}, Graphics::Capture::IGraphicsCaptureItemInterop}},
    },
    core::{GUID, Interface, Result},
};

pub fn now() -> i64 {
    static PER: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| { let mut f = 0; unsafe { let _ = QueryPerformanceFrequency(&mut f); } f.max(1) });
    let mut n = 0;
    unsafe { let _ = QueryPerformanceCounter(&mut n); }
    (n as i128 * SECOND as i128 / *PER as i128) as i64
}

/// How the film looks. `quality`: 0 cannot be told from the screen, 1 good, 2 small.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape { pub w: u32, pub h: u32, pub fps: u32, pub quality: u32 }
impl Shape {
    /// `tall` 0: as the screen, never larger than it. Both sides are even and within what every card can pack.
    pub fn of((w, h): (u32, u32), tall: u32, fps: u32, quality: u32) -> Shape {
        let (w, h) = (w.max(64) as f32, h.max(64) as f32);
        let k = (if tall == 0 { 1.0 } else { tall as f32 / h }).min(1.0).min(4096.0 / w.max(h));
        Shape { w: (w * k / 2.0).round() as u32 * 2, h: (h * k / 2.0).round() as u32 * 2, fps, quality }
    }
    /// The step of the packing: 16 and 23 are the two of OBS
    fn step(&self) -> u32 { [16, 23, 28][self.quality.min(2) as usize] }
    /// Bits a second for a game, measured with fast pictures. For what it will take, and for cards that want a number.
    pub fn bits(&self) -> u32 { ((self.w * self.h) as f64 * self.fps as f64 * [0.36, 0.155, 0.088][self.quality.min(2) as usize]) as u32 }
    fn kind(&self, sub: &GUID) -> Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, sub)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (self.w as u64) << 32 | self.h as u64)?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (self.fps as u64) << 32 | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            // The colours of HD television, or players guess
            for (k, v) in [(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0), (&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0), (&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0), (&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0)] { t.SetUINT32(k, v as u32)?; }
            Ok(t)
        }
    }
    pub fn packed(&self) -> Result<IMFMediaType> { let t = self.kind(&MFVideoFormat_H264)?; unsafe { t.SetUINT32(&MF_MT_AVG_BITRATE, self.bits())?; t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?; } Ok(t) }
}

/// Whether the card of this screen can pack. Without it the processor has to, and then the film has to be small.
pub fn has_card(m: HMONITOR) -> bool { play::ready(); card(m).is_ok_and(|(_, l)| !finds(MFT_ENUM_FLAG_HARDWARE, l).is_empty()) }
type Card = (ID3D11Device, IMFDXGIDeviceManager);
/// The card the screen hangs on, so that no picture travels from one to another
fn card(m: HMONITOR) -> Result<(Card, Option<LUID>)> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in (0..).map_while(|n| f.EnumAdapters1(n).ok()) {
            if (0..).map_while(|n| a.EnumOutputs(n).ok()).any(|o| o.GetDesc().is_ok_and(|d| d.Monitor == m)) { return Ok((play::card_of(Some(&a.cast()?))?, a.GetDesc1().ok().map(|d| d.AdapterLuid))); }
        }
        Ok((play::card()?, None))
    }
}

/// Fits a picture of any size into the film, in its colours, on the card
struct Fit { shape: Shape, dev: ID3D11VideoDevice, ctx: ID3D11VideoContext1, made: Option<((u32, u32), ID3D11VideoProcessorEnumerator, ID3D11VideoProcessor, Vec<ID3D11VideoProcessorOutputView>)>, to: Vec<ID3D11Texture2D>, at: usize }
/// Textures that take turns
const ROUND: usize = 12;
impl Fit {
    fn new(d: &ID3D11Device, shape: Shape) -> Result<Fit> {
        unsafe {
            let form = D3D11_TEXTURE2D_DESC { Width: shape.w, Height: shape.h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
            let to = (0..ROUND).map(|_| { let mut t = None; d.CreateTexture2D(&form, None, Some(&mut t))?; t.ok_or(E_FAIL.into()) }).collect::<Result<_>>()?;
            Ok(Fit { shape, dev: d.cast()?, ctx: d.GetImmediateContext()?.cast()?, made: None, to, at: 0 })
        }
    }
    fn take(&mut self, from: &ID3D11Texture2D, size: (u32, u32)) -> Result<()> {
        unsafe {
            if self.made.as_ref().is_none_or(|m| m.0 != size) {
                let s = self.shape;
                let rate = DXGI_RATIONAL { Numerator: s.fps, Denominator: 1 };
                let e = self.dev.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: rate, InputWidth: size.0, InputHeight: size.1, OutputFrameRate: rate, OutputWidth: s.w, OutputHeight: s.h, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL })?;
                let p = self.dev.CreateVideoProcessor(&e, 0)?;
                let c = &self.ctx;
                c.VideoProcessorSetStreamFrameFormat(&p, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
                // No "improvements" by the driver
                c.VideoProcessorSetStreamAutoProcessingMode(&p, 0, false);
                c.VideoProcessorSetStreamColorSpace1(&p, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
                c.VideoProcessorSetOutputColorSpace1(&p, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
                let r = fitted(size, (s.w, s.h));
                c.VideoProcessorSetStreamSourceRect(&p, 0, true, Some(&RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 }));
                c.VideoProcessorSetStreamDestRect(&p, 0, true, Some(&r));
                let views = self.to.iter().map(|t| { let mut v = None; self.dev.CreateVideoProcessorOutputView(t, &e, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut v))?; v.ok_or(E_FAIL.into()) }).collect::<Result<_>>()?;
                self.made = Some((size, e, p, views));
            }
            let (_, e, p, views) = self.made.as_ref().ok_or(E_FAIL)?;
            let mut v = None;
            self.dev.CreateVideoProcessorInputView(from, e, &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut v))?;
            let next = (self.at + 1) % ROUND;
            let mut one = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(v), ..Default::default() }];
            let r = self.ctx.VideoProcessorBlt(p, &views[next], 0, &one);
            ManuallyDrop::drop(&mut one[0].pInputSurface);
            r?;
            self.at = next;
            Ok(())
        }
    }
    fn picture(&self) -> &ID3D11Texture2D { &self.to[self.at] }
}
/// In the middle, whole, with black beside it if the shapes differ
fn fitted(from: (u32, u32), to: (u32, u32)) -> RECT {
    let k = (to.0 as f64 / from.0.max(1) as f64).min(to.1 as f64 / from.1.max(1) as f64);
    let (w, h) = ((from.0 as f64 * k).round() as i32, (from.1 as f64 * k).round() as i32);
    let (x, y) = ((to.0 as i32 - w) / 2, (to.1 as i32 - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Packs pictures as H.264
struct Encoder { t: IMFTransform, /** A card works beside us and says when it takes or has a picture. `None`: the processor does it, at once. */ card: Option<IMFMediaEventGenerator>, takes: usize, inside: usize, /** Pictures it has no time for yet. Another program may use the card's encoder as well, for example for a shared screen. */ queue: VecDeque<(ID3D11Texture2D, i64)>, /** Memory for the processor */ plain: Option<ID3D11Texture2D>, shape: Shape, d: ID3D11Device }
fn finds(flags: MFT_ENUM_FLAG, on: Option<LUID>) -> Vec<IMFActivate> {
    unsafe {
        let kind = |sub| MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: sub };
        let mut a = None;
        if MFCreateAttributes(&mut a, 1).is_err() { return vec![]; }
        if let (Some(a), Some(l)) = (&a, on) { let _ = a.SetBlob(&MFT_ENUM_ADAPTER_LUID, std::slice::from_raw_parts(&l as *const LUID as *const u8, size_of::<LUID>())); }
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        if MFTEnum2(MFT_CATEGORY_VIDEO_ENCODER, flags | MFT_ENUM_FLAG_SORTANDFILTER, Some(&kind(MFVideoFormat_NV12)), Some(&kind(MFVideoFormat_H264)), a.as_ref(), &mut p, &mut n).is_err() || p.is_null() { return vec![]; }
        let l = std::slice::from_raw_parts_mut(p, n as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(p as _));
        l
    }
}
impl Encoder {
    fn new((d, m): &Card, on: Option<LUID>, shape: Shape) -> Result<Encoder> {
        play::ready();
        let mut e = Err(E_FAIL.into());
        for (flags, on, hard) in [(MFT_ENUM_FLAG_HARDWARE, on, true), (MFT_ENUM_FLAG_SYNCMFT, None, false)] {
            #[cfg(test)]
            if hard && std::env::var_os("AB_PLAIN").is_some() { continue; }
            for a in finds(flags, on) { e = Encoder::of(&a, d, hard.then_some(m), shape); match &e { Ok(_) => return e, Err(x) => crate::log(&format!("clip: an encoder does not begin: {} {:#x}", x.message(), x.code().0)) } }
        }
        e
    }
    fn of(a: &IMFActivate, d: &ID3D11Device, m: Option<&IMFDXGIDeviceManager>, shape: Shape) -> Result<Encoder> {
        unsafe {
            let t: IMFTransform = a.ActivateObject()?;
            if let Some(m) = m {
                t.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, m.as_raw() as usize)?;
            }
            // Not every card knows every wish
            if let Ok(c) = t.cast::<ICodecAPI>() {
                let wish = |k: &GUID, v: VARIANT| c.SetValue(k, &v).is_ok();
                // As 64 bits with only the step in it. Every other form is taken as well, and does nothing.
                let good = wish(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_Quality.0 as u32).into()) && m.is_some() && (wish(&CODECAPI_AVEncVideoEncodeQP, (shape.step() as u64).into()) || wish(&CODECAPI_AVEncCommonQuality, [100u32, 76, 56][shape.quality.min(2) as usize].into()));
                if !good { wish(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32).into()); wish(&CODECAPI_AVEncCommonMeanBitRate, shape.bits().into()); }
                wish(&CODECAPI_AVEncMPVGOPSize, (shape.fps * 2).into());
                wish(&CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
                wish(&CODECAPI_AVLowLatencyMode, true.into());
            }
            t.SetOutputType(0, &shape.packed()?, 0)?;
            t.SetInputType(0, &shape.kind(&MFVideoFormat_NV12)?, 0)?;
            let card = m.map(|_| t.cast()).transpose()?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Encoder { t, card, takes: 0, inside: 0, queue: VecDeque::new(), plain: None, shape, d: d.clone() })
        }
    }
    fn head(&self) -> Option<Vec<u8>> { unsafe { let t = self.t.GetOutputCurrentType(0).ok()?; let n = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()?; let mut b = vec![0; n as usize]; t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut b, None).ok()?; (n > 0).then_some(b) } }
    /// `false`: it has more than enough to do, this picture is left out
    fn put(&mut self, p: &ID3D11Texture2D, at: i64) -> Result<bool> {
        if self.card.is_none() { self.give(p, at)?; return Ok(true); }
        // No more than there are textures, or one would be painted over before it is packed
        let room = self.inside + self.queue.len() + 2 < ROUND;
        if room { self.queue.push_back((p.clone(), at)); }
        self.feed()?;
        Ok(room)
    }
    fn feed(&mut self) -> Result<()> { while self.takes > 0 && let Some((p, at)) = self.queue.pop_front() { self.give(&p, at)?; } Ok(()) }
    fn give(&mut self, p: &ID3D11Texture2D, at: i64) -> Result<()> {
        unsafe {
            let b = if self.card.is_some() { MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, p, 0, false)? } else { self.read(p)? };
            if self.card.is_some() { b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?; }
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(SECOND / self.shape.fps as i64)?;
            self.t.ProcessInput(0, &s, 0)?;
            self.takes = self.takes.saturating_sub(1);
            self.inside += 1;
            Ok(())
        }
    }
    /// Out of the card, for the processor
    fn read(&mut self, p: &ID3D11Texture2D) -> Result<IMFMediaBuffer> {
        unsafe {
            let (w, h) = (self.shape.w as usize, self.shape.h as usize);
            if self.plain.is_none() {
                let mut form = D3D11_TEXTURE2D_DESC::default();
                p.GetDesc(&mut form);
                (form.Usage, form.BindFlags, form.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
                self.d.CreateTexture2D(&form, None, Some(&mut self.plain))?;
            }
            let t = self.plain.as_ref().ok_or(E_FAIL)?;
            let c = self.d.GetImmediateContext()?;
            c.CopyResource(t, p);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            c.Map(t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let b = MFCreateMemoryBuffer((w * h * 3 / 2) as u32).and_then(|b| {
                let mut to = std::ptr::null_mut();
                b.Lock(&mut to, None, None)?;
                // The colours lie right below the brightness
                for y in 0..h * 3 / 2 { std::ptr::copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), to.add(y * w), w); }
                b.Unlock()?;
                b.SetCurrentLength((w * h * 3 / 2) as u32)?;
                Ok(b)
            });
            c.Unmap(t, 0);
            b
        }
    }
    /// What is done by now. `end`: waits for all of it.
    #[allow(non_upper_case_globals)] // names of Windows
    fn take(&mut self, end: bool) -> Result<Vec<Picture>> {
        let mut l = vec![];
        let Some(card) = self.card.clone() else { while let Some(p) = self.out()? { l.push(p); } return Ok(l) };
        let t = Instant::now();
        loop {
            match unsafe { card.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(e) => match MF_EVENT_TYPE(unsafe { e.GetType()? } as i32) {
                    METransformNeedInput => self.takes += 1,
                    METransformHaveOutput => { if let Some(p) = self.out()? { l.push(p); } self.inside = self.inside.saturating_sub(1); }
                    METransformDrainComplete => return Ok(l),
                    _ => {}
                },
                Err(e) if e.code() != MF_E_NO_EVENTS_AVAILABLE => return Err(e),
                Err(_) if !end || t.elapsed() > Duration::from_millis(800) => return Ok(l),
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
            }
        }
    }
    fn out(&mut self) -> Result<Option<Picture>> {
        unsafe {
            let form = self.t.GetOutputStreamInfo(0)?;
            let own = if form.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 == 0 { let s = MFCreateSample()?; s.AddBuffer(&MFCreateMemoryBuffer(form.cbSize.max(self.shape.w * self.shape.h * 3 / 2))?)?; Some(s) } else { None };
            let (mut b, mut state) = ([MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(own), ..Default::default() }], 0);
            let r = self.t.ProcessOutput(0, &mut b, &mut state);
            let s = ManuallyDrop::take(&mut b[0].pSample);
            ManuallyDrop::drop(&mut b[0].pEvents);
            match r {
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => { let t = self.t.GetOutputAvailableType(0, 0)?; self.t.SetOutputType(0, &t, 0)?; return Ok(None); }
                r => r?,
            }
            let s = s.ok_or(E_FAIL)?;
            let b = s.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let data = std::slice::from_raw_parts(p, n as usize).to_vec();
            b.Unlock()?;
            Ok(Some(Picture { at: s.GetSampleTime()?, key: s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1, data }))
        }
    }
    /// The one of NVIDIA crashes now and then when it is let go in the middle of its work
    fn end(&mut self) -> Vec<Picture> {
        unsafe {
            let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.t.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0);
            let l = self.take(true).unwrap_or_default();
            let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            if let Ok(s) = self.t.cast::<IMFShutdown>() { let _ = s.Shutdown(); }
            l
        }
    }
}
/// The two parts at the beginning of a whole picture that say how to read the film
fn head_of(p: &[u8]) -> Vec<u8> {
    let begins: Vec<usize> = (0..p.len().min(4096).saturating_sub(3)).filter(|n| p[*n..*n + 3] == [0, 0, 1]).collect();
    let mut l = vec![];
    for (n, a) in begins.iter().enumerate() { if matches!(p[a + 3] & 31, 7 | 8) { let b = begins.get(n + 1).copied().unwrap_or(p.len()); let part = &p[*a..b]; let end = part.iter().rposition(|v| *v != 0).map_or(0, |e| e + 1); l.extend([0]); l.extend(&part[..end]); } }
    l
}

/// Pictures of a screen, as Windows puts it together. Nothing is put into the game.
struct Eye { dev: IDirect3DDevice, pool: Direct3D11CaptureFramePool, session: GraphicsCaptureSession, size: SizeInt32 }
fn item(m: HMONITOR) -> Result<GraphicsCaptureItem> { unsafe { windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(m) } }
pub fn size_of_screen(m: HMONITOR) -> Option<(u32, u32)> { item(m).and_then(|i| i.Size()).ok().map(|s| (s.Width as u32, s.Height as u32)) }
impl Eye {
    fn open(d: &ID3D11Device, m: HMONITOR, fps: u32) -> Result<Eye> {
        unsafe {
            let dev: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
            let i = item(m)?;
            let size = i.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
            let session = pool.CreateCaptureSession(&i)?;
            // Without the yellow frame. Twice as often as needed is enough, on a fast screen most pictures would be for nothing.
            let _ = session.SetIsBorderRequired(false);
            let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan::from_ticks(SECOND / fps as i64 / 2));
            session.StartCapture()?;
            Ok(Eye { dev, pool, session, size })
        }
    }
    /// The newest picture, if there is a new one. `since`: older ones waited here while nobody was meant to see them.
    fn look(&mut self, to: &mut Fit, since: i64) -> Result<bool> {
        let Some(f) = std::iter::from_fn(|| self.pool.TryGetNextFrame().ok()).last() else { return Ok(false) };
        if f.SystemRelativeTime()?.ticks() < since { return Ok(false); }
        let size = f.ContentSize()?;
        // The resolution was changed. This picture is cut off, the next one is right.
        if size != self.size { self.size = size; self.pool.Recreate(&self.dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?; return Ok(false); }
        let t: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        to.take(&t, (size.Width.max(1) as u32, size.Height.max(1) as u32))?;
        let _ = f.Close();
        Ok(true)
    }
}
impl Drop for Eye { fn drop(&mut self) { let _ = self.session.Close(); let _ = self.pool.Close(); } }

/// What is needed to write a film out of it
#[derive(Clone)]
pub struct Tap { pub store: Arc<Mutex<Store>>, pub shape: Shape, /** What a player has to know first, see `Encoder::head` */ pub first: Arc<Mutex<Vec<u8>>> }
impl Tap { pub fn head(&self) -> Vec<u8> { self.first.lock().map(|h| h.clone()).unwrap_or_default() } }
/// Runs until it is dropped
pub struct Engine { on: Arc<AtomicBool>, pub tap: Tap, /** The picture moves. Off: it stands still, for what nobody has to see. */ pub live: Arc<AtomicBool>, /** The window that has to be in front for it, 0: any. Looked at for every picture, because the word of a change comes a moment later than the change. */ pub front: Arc<AtomicIsize>, failed: Arc<Mutex<Option<String>>>, thread: Option<JoinHandle<()>>, /** Pictures the card had no time for */ pub missed: Arc<AtomicUsize> }
impl Engine {
    /// `sound`: devices for what the PC plays and for the microphone, `None` without
    pub fn new(m: HMONITOR, shape: Shape, seconds: u32, most: usize, sound: [Option<String>; 2]) -> Engine {
        let mut e = Engine { on: Arc::new(AtomicBool::new(true)), tap: Tap { store: Arc::new(Mutex::new(Store::new(seconds, most))), shape, first: Arc::default() }, live: Arc::new(AtomicBool::new(true)), front: Arc::default(), failed: Arc::default(), thread: None, missed: Arc::default() };
        for (n, d) in sound.into_iter().enumerate() { if let Some(d) = d { super::sound::listen(n, d, e.on.clone(), e.tap.store.clone()); } }
        let (on, store, live, front, head, failed, missed, m) = (e.on.clone(), e.tap.store.clone(), e.live.clone(), e.front.clone(), e.tap.first.clone(), e.failed.clone(), e.missed.clone(), m.0 as isize);
        e.thread = std::thread::Builder::new().name("clip".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); }
            if let Err(e) = work(HMONITOR(m as _), shape, &on, &store, (&live, &front), &head, &missed) { crate::log(&format!("clip: {} {:#x}", e.message(), e.code().0)); if let Ok(mut f) = failed.lock() { *f = Some(e.message().trim().to_string()); } }
            unsafe { CoUninitialize(); }
        }).ok();
        e
    }
    pub fn failed(&self) -> Option<String> { self.failed.lock().ok()?.clone().or_else(|| self.thread.as_ref().is_none_or(|t| t.is_finished()).then(|| "it has stopped".into())) }
}
impl Drop for Engine { fn drop(&mut self) { self.on.store(false, SeqCst); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

struct Bell(HANDLE);
impl Bell {
    fn new() -> Result<Bell> { unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).map(Bell) } }
    fn wait(&self, long: i64) { unsafe { if SetWaitableTimer(self.0, &-long.max(1), 0, None, None, false).is_ok() { WaitForSingleObject(self.0, 200); } } }
}
impl Drop for Bell { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

fn work(m: HMONITOR, shape: Shape, on: &AtomicBool, store: &Mutex<Store>, (live, front): (&AtomicBool, &AtomicIsize), head: &Mutex<Vec<u8>>, missed: &AtomicUsize) -> Result<()> {
    let (card, luid) = card(m)?;
    // The game must not wait for the clip, but the clip must not starve behind a game that takes all of the card either
    unsafe { let _ = card.0.cast::<IDXGIDevice>()?.SetGPUThreadPriority(7); }
    let mut fit = Fit::new(&card.0, shape)?;
    let mut eye = Eye::open(&card.0, m, shape.fps)?;
    let mut packer = Encoder::new(&card, luid, shape)?;
    let (bell, fps) = (Bell::new()?, shape.fps as i64);
    let (mut n, mut seen, mut since) = (now() * fps / SECOND, false, Some(0));
    let shows = || live.load(SeqCst) && { let (want, is) = (front.load(SeqCst), unsafe { GetForegroundWindow() }.0 as isize); want == 0 || want == is };
    let keep = |l: Vec<Picture>, packer: &Encoder| {
        for p in l {
            if p.key && let Ok(mut h) = head.lock() && h.is_empty() { *h = packer.head().unwrap_or_else(|| head_of(&p.data)); }
            if let Ok(mut s) = store.lock() { s.push(p); }
        }
    };
    let r = (|| -> Result<()> { while on.load(SeqCst) {
        n += 1;
        let at = n * SECOND / fps;
        let left = at - now();
        // A little behind: it catches up, with the same picture twice. Far behind, as after sleep: it goes on from here.
        if left > 0 { bell.wait(left); } else if -left > SECOND / 4 { let to = now() * fps / SECOND; missed.fetch_add((to - n) as usize, SeqCst); n = to; continue; }
        if shows() { let t = *since.get_or_insert_with(now); seen |= eye.look(&mut fit, t)?; } else { since = None; }
        let l = packer.take(false)?;
        keep(l, &packer);
        if seen && !packer.put(fit.picture(), at)? { missed.fetch_add(1, SeqCst); }
        // It takes one after the other. What had to wait is made up for before the next picture comes.
        while !packer.queue.is_empty() && now() < at + SECOND / fps / 2 { bell.wait(SECOND / 1000); let l = packer.take(false)?; keep(l, &packer); packer.feed()?; }
        if packer.card.is_none() { let l = packer.take(false)?; keep(l, &packer); }
    } Ok(()) })();
    drop(eye);
    let l = packer.end();
    keep(l, &packer);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_places() {
        assert_eq!(Shape::of((1920, 1080), 0, 60, 0), Shape { w: 1920, h: 1080, fps: 60, quality: 0 });
        assert_eq!((Shape::of((2560, 1440), 1080, 60, 0).w, Shape::of((3440, 1440), 1080, 60, 0).w, Shape::of((1366, 768), 1080, 60, 0).h), (1920, 2580, 768));
        let s = Shape::of((5120, 1440), 0, 60, 0);
        assert!((s.w, s.h) == (4096, 1152) && s.h.is_multiple_of(2));
        assert_eq!(fitted((1280, 960), (1920, 1080)), RECT { left: 240, top: 0, right: 1680, bottom: 1080 });
        assert_eq!(fitted((1920, 1080), (1920, 1080)), RECT { left: 0, top: 0, right: 1920, bottom: 1080 });
        assert_eq!(head_of(&[0, 0, 0, 1, 0x67, 5, 6, 0, 0, 0, 1, 0x68, 7, 0, 0, 1, 0x65, 9, 9]), [0, 0, 0, 1, 0x67, 5, 6, 0, 0, 0, 1, 0x68, 7]);
    }
    /// Packs the pictures in AB_RAW, BGRA in 1920 x 1080, into AB_TO, to compare both
    #[test]
    #[ignore = "needs pictures"]
    fn packs() {
        use std::io::Read;
        let (Some(from), Some(to)) = (std::env::var_os("AB_RAW"), std::env::var_os("AB_TO")) else { return };
        let ask = |k: &str, n: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(n);
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        play::ready();
        let shape = Shape::of((1920, 1080), ask("AB_TALL", 0), 60, ask("AB_QUALITY", 0));
        let (card, luid) = card(unsafe { windows::Win32::Graphics::Gdi::MonitorFromPoint(POINT::default(), windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY) }).unwrap();
        let (mut fit, mut packer) = (Fit::new(&card.0, shape).unwrap(), Encoder::new(&card, luid, shape).unwrap());
        let form = D3D11_TEXTURE2D_DESC { Width: 1920, Height: 1080, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let mut t = None;
        unsafe { card.0.CreateTexture2D(&form, None, Some(&mut t)).unwrap(); }
        let (t, mut f, mut b, mut l, mut n) = (t.unwrap(), std::fs::File::open(from).unwrap(), vec![0; 1920 * 1080 * 4], vec![], 0);
        let began = Instant::now();
        while f.read_exact(&mut b).is_ok() {
            unsafe { card.0.GetImmediateContext().unwrap().UpdateSubresource(&t, 0, None, b.as_ptr() as _, 1920 * 4, 0); }
            fit.take(&t, (1920, 1080)).unwrap();
            while !packer.put(fit.picture(), n * SECOND / 60).unwrap() { l.extend(packer.take(false).unwrap()); std::thread::sleep(Duration::from_millis(1)); }
            l.extend(packer.take(false).unwrap());
            n += 1;
        }
        let head = packer.head();
        l.extend(packer.end());
        let bytes: usize = l.iter().map(|p| p.data.len()).sum();
        println!("{shape:?}: {} of {n} pictures, {:.1} Mbit a second, {:.1} ms each, on the card {}, whole ones {:?}, head {}", l.len(), bytes as f64 * 8.0 / 1e6 / (n as f64 / 60.0), began.elapsed().as_secs_f64() * 1000.0 / n as f64, packer.card.is_some(), l.iter().enumerate().filter(|p| p.1.key).map(|p| p.0).collect::<Vec<_>>(), head.is_some());
        let w = super::super::mux::Writer::new(to.as_ref(), &shape, &head.unwrap_or_else(|| head_of(&l[0].data)), 0, 0).unwrap();
        for p in &l { w.picture(p).unwrap(); }
        w.end().unwrap();
    }
    /// Takes the real screen for AB_SECONDS and writes AB_TO. Shows what it costs.
    #[test]
    #[ignore = "records the screen, only when asked for"]
    fn real() {
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
        let Some(to) = std::env::var_os("AB_TO") else { return };
        let ask = |k: &str, n: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(n);
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        play::ready();
        let m = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let shape = Shape::of(size_of_screen(m).unwrap(), ask("AB_TALL", 0), ask("AB_FPS", 60), ask("AB_QUALITY", 0));
        let e = Engine::new(m, shape, 30, 1 << 30, [Some(std::env::var("AB_OUT").unwrap_or_default()), None]);
        let began = now();
        let used = || unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f64 / 1e7 };
        // Nothing is taken while the wrong window is in front
        e.front.store(1, SeqCst);
        std::thread::sleep(Duration::from_millis(900));
        assert!(e.tap.store.lock().unwrap().pictures.back().is_none_or(|p| p.at < began + SECOND / 2), "pictures of something else");
        e.front.store(0, SeqCst);
        std::thread::sleep(Duration::from_secs(1));
        let (t, u) = (Instant::now(), used());
        std::thread::sleep(Duration::from_secs(ask("AB_SECONDS", 5) as u64));
        println!("{shape:?}: {:.2} % of one core, failed {:?}, missed {}", (used() - u) / t.elapsed().as_secs_f64() * 100.0, e.failed(), e.missed.load(SeqCst));
        println!("sound {:.3}, microphone {:.3}", super::super::sound::loud(0), super::super::sound::loud(1));
        { let s = e.tap.store.lock().unwrap(); let l: Vec<i64> = s.pictures.iter().map(|p| (p.at * 60 + SECOND / 2) / SECOND).collect(); println!("{} pictures, {:.1} MB, gaps {:?}", s.pictures.len(), s.bytes() as f64 / 1e6, l.windows(2).filter(|w| w[1] - w[0] != 1).map(|w| (w[0] - l[0], w[1] - w[0])).collect::<Vec<_>>()); }
        let t = Instant::now();
        super::super::mux::clip(&e.tap, super::super::mux::Tracks { pc: true, mic: 0 }, 30 * SECOND, now(), to.as_ref()).unwrap();
        println!("written in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }
}
