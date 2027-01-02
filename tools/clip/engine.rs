//! Takes the pictures of one screen and lets the graphics card pack them. A picture never leaves the card before it is packed, which is why this costs so little.
use super::store::{Picture, SECOND, Store};
use crate::viewer::play;
use std::{mem::ManuallyDrop, collections::VecDeque, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::SeqCst}}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{
    Foundation::TypedEventHandler, Graphics::{Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession}, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32},
    Win32::{
        Foundation::*,
        Graphics::{Direct3D11::*, Dxgi::{Common::*, *}, Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO}},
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

/// Editions N of Windows have no parts for video, and then nothing of Media Foundation may be called
pub fn parts() -> Result<()> { if play::ready() { Ok(()) } else { Err(windows::core::Error::new(E_FAIL, play::NONE.replace('\n', " "))) } }
/// Whether the card of this screen can pack. Without it the processor has to, and then the film has to be small.
pub fn has_card(m: HMONITOR) -> bool { play::ready() && card(m).is_ok_and(|(_, l)| !finds(MFT_ENUM_FLAG_HARDWARE, l).is_empty()) }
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
struct Fit { shape: Shape, d: ID3D11Device, dev: ID3D11VideoDevice, ctx: ID3D11VideoContext1, made: Option<((u32, u32), ID3D11VideoProcessorEnumerator, ID3D11VideoProcessor)>, /** They take turns */ to: Vec<(ID3D11Texture2D, Option<ID3D11VideoProcessorOutputView>)>, at: usize }
/// Textures there can be. They are made when they are needed: mostly the card is done before the next picture comes, and each of them takes 3 MB in full HD and 12 MB in 4K.
const ROUND: usize = 12;
impl Fit {
    fn new(d: &ID3D11Device, shape: Shape) -> Result<Fit> { unsafe { Ok(Fit { shape, d: d.clone(), dev: d.cast()?, ctx: d.GetImmediateContext()?.cast()?, made: None, to: vec![], at: 0 }) } }
    /// The place for the next picture. `busy`: how many of the last ones are not packed yet, so nobody may paint over them.
    fn next(&mut self, busy: usize) -> Result<usize> {
        if self.to.len() > busy.max(1) || self.to.len() >= ROUND { return Ok((self.at + 1) % self.to.len()); }
        let form = D3D11_TEXTURE2D_DESC { Width: self.shape.w, Height: self.shape.h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let mut t = None;
        unsafe { self.d.CreateTexture2D(&form, None, Some(&mut t))?; }
        // Right behind the last one, so that the oldest is always the next in turn
        let n = if self.to.is_empty() { 0 } else { self.at + 1 };
        self.to.insert(n, (t.ok_or(E_FAIL)?, None));
        Ok(n)
    }
    fn take(&mut self, from: &ID3D11Texture2D, size: (u32, u32), busy: usize) -> Result<()> {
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
                for t in &mut self.to { t.1 = None; }
                self.made = Some((size, e, p));
            }
            let next = self.next(busy)?;
            let (_, e, p) = self.made.as_ref().ok_or(E_FAIL)?;
            let (t, view) = &mut self.to[next];
            if view.is_none() { self.dev.CreateVideoProcessorOutputView(&*t, e, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(view))?; }
            let mut v = None;
            self.dev.CreateVideoProcessorInputView(from, e, &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut v))?;
            let mut one = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(v), ..Default::default() }];
            let r = self.ctx.VideoProcessorBlt(p, view.as_ref().ok_or(E_FAIL)?, 0, &one);
            ManuallyDrop::drop(&mut one[0].pInputSurface);
            r?;
            self.at = next;
            Ok(())
        }
    }
    fn picture(&self) -> Option<&ID3D11Texture2D> { self.to.get(self.at).map(|t| &t.0) }
}
/// In the middle, whole, with black beside it if the shapes differ
fn fitted(from: (u32, u32), to: (u32, u32)) -> RECT {
    let k = (to.0 as f64 / from.0.max(1) as f64).min(to.1 as f64 / from.1.max(1) as f64);
    let (w, h) = ((from.0 as f64 * k).round() as i32, (from.1 as f64 * k).round() as i32);
    let (x, y) = ((to.0 as i32 - w) / 2, (to.1 as i32 - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// A picture that needs no other one, this often. A film can only begin with one of them.
const WHOLE: i64 = 2 * SECOND;
/// Packs pictures as H.264
struct Encoder { t: IMFTransform, /** Asks for a whole picture. `None`: this encoder makes them by counting, and does nothing else. */ whole: Option<ICodecAPI>, /** When the last one was */ last: i64, /** A card works beside us and says when it takes or has a picture. `None`: the processor does it, at once. */ card: Option<IMFMediaEventGenerator>, takes: usize, inside: usize, /** Pictures it has no time for yet. Another program may use the card's encoder as well, for example for a shared screen. */ queue: VecDeque<(ID3D11Texture2D, i64)>, /** Memory for the processor */ plain: Option<ID3D11Texture2D>, shape: Shape, d: ID3D11Device }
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
        parts()?;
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
            let mut whole = None;
            if let Ok(c) = t.cast::<ICodecAPI>() {
                let wish = |k: &GUID, v: VARIANT| c.SetValue(k, &v).is_ok();
                // As 64 bits with only the step in it. Every other form is taken as well, and does nothing.
                let good = wish(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_Quality.0 as u32).into()) && m.is_some() && (wish(&CODECAPI_AVEncVideoEncodeQP, (shape.step() as u64).into()) || wish(&CODECAPI_AVEncCommonQuality, [100u32, 76, 56][shape.quality.min(2) as usize].into()));
                if !good { wish(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32).into()); wish(&CODECAPI_AVEncCommonMeanBitRate, shape.bits().into()); }
                if c.IsSupported(&CODECAPI_AVEncVideoForceKeyFrame).is_ok() { whole = Some(c.clone()); }
                wish(&CODECAPI_AVEncMPVGOPSize, (shape.fps * if whole.is_some() { 4 } else { 2 }).into());
                wish(&CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
                wish(&CODECAPI_AVLowLatencyMode, true.into());
            }
            t.SetOutputType(0, &shape.packed()?, 0)?;
            t.SetInputType(0, &shape.kind(&MFVideoFormat_NV12)?, 0)?;
            let card = m.map(|_| t.cast()).transpose()?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Encoder { t, whole, last: i64::MIN / 2, card, takes: 0, inside: 0, queue: VecDeque::new(), plain: None, shape, d: d.clone() })
        }
    }
    fn head(&self) -> Option<Vec<u8>> { unsafe { let t = self.t.GetOutputCurrentType(0).ok()?; let n = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()?; let mut b = vec![0; n as usize]; t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut b, None).ok()?; (n > 0).then_some(b) } }
    /// `false`: it has more than enough to do, this picture is left out
    fn put(&mut self, p: &ID3D11Texture2D, at: i64) -> Result<bool> {
        if self.card.is_none() { self.give(p, at)?; return Ok(true); }
        if self.full() { return Ok(false); }
        self.queue.push_back((p.clone(), at));
        self.feed()?;
        Ok(true)
    }
    /// Pictures that are not packed yet
    fn busy(&self) -> usize { self.inside + self.queue.len() }
    /// No more than there are textures, or one would be painted over before it is packed
    fn full(&self) -> bool { self.busy() + 2 >= ROUND }
    fn feed(&mut self) -> Result<()> { while self.takes > 0 && let Some((p, at)) = self.queue.pop_front() { self.give(&p, at)?; } Ok(()) }
    fn give(&mut self, p: &ID3D11Texture2D, at: i64) -> Result<()> {
        unsafe {
            let b = if self.card.is_some() { MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, p, 0, false)? } else { self.read(p)? };
            if self.card.is_some() { b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?; }
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(SECOND / self.shape.fps as i64)?;
            // By time and not by number, because a picture that stands still is not packed again
            if at - self.last >= WHOLE { self.whole = self.whole.take().filter(|c| c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &1u32.into()).is_ok()); self.last = at; }
            self.t.ProcessInput(0, &s, 0)?;
            self.takes = self.takes.saturating_sub(1);
            if self.card.is_some() { self.inside += 1; }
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
            let p = Picture { at: s.GetSampleTime()?, key: s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1, data };
            // It says that it can, and does not
            if !p.key && (p.at - self.last).abs() < SECOND / 1000 { self.whole = None; }
            Ok(Some(p))
        }
    }
    fn end(&mut self) -> Vec<Picture> {
        unsafe {
            let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.t.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0);
            let l = self.take(true).unwrap_or_default();
            let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            if let Ok(s) = self.t.cast::<IMFShutdown>() { let _ = s.Shutdown(); }
            if self.card.is_some() && let Ok(c) = CoIncrementMTAUsage() { let late = Late(self.t.clone(), c); std::thread::spawn(move || { let Late(t, c) = { late }; std::thread::sleep(Duration::from_secs(2)); drop(t); let _ = CoDecrementMTAUsage(c); }); }
            l
        }
    }
}
/// The encoder of NVIDIA still has work in a queue of Windows when it says that it is done. Let go at once, that work runs into nothing and the program crashes: two of three times, if it had little to do before. So it stays a moment longer, and COM with it.
struct Late(IMFTransform, CO_MTA_USAGE_COOKIE);
// Encoders of cards are made for every thread, and the other one is only a number
unsafe impl Send for Late {}
/// The two parts at the beginning of a whole picture that say how to read the film
fn head_of(p: &[u8]) -> Vec<u8> {
    let begins: Vec<usize> = (0..p.len().min(4096).saturating_sub(3)).filter(|n| p[*n..*n + 3] == [0, 0, 1]).collect();
    let mut l = vec![];
    for (n, a) in begins.iter().enumerate() { if matches!(p[a + 3] & 31, 7 | 8) { let b = begins.get(n + 1).copied().unwrap_or(p.len()); let part = &p[*a..b]; let end = part.iter().rposition(|v| *v != 0).map_or(0, |e| e + 1); l.extend([0]); l.extend(&part[..end]); } }
    l
}

#[cfg(test)]
thread_local!(/** So often the wish to leave out the frame is refused, as after a new drawing process */ static REFUSED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
/// Pictures of a screen, as Windows puts it together. Nothing is put into the game.
struct Eye { /** Says when it is over, as long as it is held */ _item: GraphicsCaptureItem, dev: IDirect3DDevice, pool: Direct3D11CaptureFramePool, session: GraphicsCaptureSession, size: SizeInt32 }
fn item(m: HMONITOR) -> Result<GraphicsCaptureItem> { unsafe { windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(m) } }
pub fn size_of_screen(m: HMONITOR) -> Option<(u32, u32)> { item(m).and_then(|i| i.Size()).ok().map(|s| (s.Width as u32, s.Height as u32)) }
impl Eye {
    fn open(d: &ID3D11Device, m: HMONITOR, fps: u32, nudge: Arc<Nudge>) -> Result<Eye> {
        unsafe {
            let dev: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
            let i = item(m)?;
            let size = i.Size()?;
            let end = nudge.clone();
            i.Closed(&TypedEventHandler::new(move |_, _| { end.over(); Ok(()) }))?;
            // A pool takes one session in its life, a second one is a "catastrophic failure"
            let (pool, session) = frameless(|| {
                let (pool, nudge) = (Direct3D11CaptureFramePool::CreateFreeThreaded(&dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?, nudge.clone());
                pool.FrameArrived(&TypedEventHandler::new(move |_, _| { nudge.ring(); Ok(()) }))?;
                let s = pool.CreateCaptureSession(&i)?;
                Ok((pool, s))
            }, |(_, s)| {
                #[cfg(test)]
                if REFUSED.with(|r| r.replace(r.get().saturating_sub(1))) > 0 { return Err(DWM_E_COMPOSITIONDISABLED.into()); }
                s.SetIsBorderRequired(false)
            }, |(p, s)| { let _ = (s.Close(), p.Close()); })?;
            // Twice as often as needed is enough, on a fast screen most pictures would be for nothing
            let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan::from_ticks(SECOND / fps as i64 / 2));
            session.StartCapture()?;
            Ok(Eye { _item: i, dev, pool, session, size })
        }
    }
    /// The newest picture, if there is a new one. `since`: older ones waited here while nobody was meant to see them.
    fn look(&mut self, to: &mut Fit, since: i64, busy: usize) -> Result<bool> {
        let Some(f) = std::iter::from_fn(|| self.pool.TryGetNextFrame().ok()).last() else { return Ok(false) };
        if f.SystemRelativeTime()?.ticks() < since { return Ok(false); }
        let size = f.ContentSize()?;
        // The resolution was changed. This picture is cut off, the next one is right.
        if size != self.size { self.size = size; self.pool.Recreate(&self.dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?; return Ok(false); }
        let t: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        to.take(&t, (size.Width.max(1) as u32, size.Height.max(1) as u32), busy)?;
        let _ = f.Close();
        Ok(true)
    }
}
/// A capture without the coloured frame that Windows draws around the screen. After its drawing process has begun anew, the first wish to leave the frame out is refused with "composition is disabled", and the next one is heard. So nothing is captured before that. Windows 10 cannot leave it out at all and says something else.
fn frameless<S>(open: impl Fn() -> Result<S>, bare: impl Fn(&S) -> Result<()>, close: impl Fn(&S)) -> Result<S> {
    for n in 1.. {
        let s = open()?;
        match bare(&s) {
            Err(e) if e.code() == DWM_E_COMPOSITIONDISABLED => {
                close(&s);
                if n == 8 { if RENEWS.load(SeqCst) { NEW.store(true, SeqCst); } return Err(e); }
                std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) { 1 } else { 250 }));
            }
            r => { if n > 1 || r.is_err() { crate::log(&format!("clip: the frame around the screen, try {n}: {}", r.map_or_else(|e| e.message(), |()| "left out".into()))); } return Ok(s); }
        }
    }
    unreachable!()
}
/// When Windows' drawing process is a new one, the hub makes room for a fresh program, so that nothing of the old one is left in it. `RENEWS`: the hub can start a new one now. `NEW`: it should.
pub static RENEWS: AtomicBool = AtomicBool::new(false);
pub static NEW: AtomicBool = AtomicBool::new(false);
/// Whether the screen is still there
fn there(m: HMONITOR) -> bool { unsafe { GetMonitorInfoW(m, &mut MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }) }.as_bool() }
/// Windows' drawing process can end and begin anew (`sys::care` does that on purpose), and the capture with it. Sometimes it says so, sometimes there are only no more pictures. A screen that stands still looks just the same, so then a new capture is tried after a while, and once a minute from then on: each begins with a picture. Pure, in the time of `now`.
struct Care { /** When a silence is long enough */ next: i64, tries: Vec<i64> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Nothing, Again, GiveUp }
const MINUTE: i64 = 60 * SECOND;
impl Care {
    fn new(at: i64) -> Care { Care { next: at + 4 * SECOND, tries: vec![at] } }
    /// A picture came. The first one of a new capture says nothing about whether the screen moves.
    fn picture(&mut self, at: i64) { self.next = at + if self.tries.is_empty() { 10 * SECOND } else { MINUTE }; self.tries.clear(); }
    /// Nobody has to see anything now, so silence means nothing
    fn rest(&mut self, at: i64) { self.next = at + 10 * SECOND; }
    /// `over`: Windows says that it is. A new drawing process needs a moment, so three tries take twelve seconds.
    fn look(&mut self, at: i64, over: bool) -> Do {
        self.tries.retain(|t| at - t < MINUTE);
        if self.tries.last().is_some_and(|t| at - t < 4 * SECOND) || !over && at < self.next { return Do::Nothing; }
        if self.tries.len() >= 3 { return Do::GiveUp; }
        self.tries.push(at);
        self.next = at + 4 * SECOND;
        Do::Again
    }
}
impl Drop for Eye { fn drop(&mut self) { let _ = self.session.Close(); let _ = self.pool.Close(); } }

/// What is needed to write a film out of it
#[derive(Clone)]
pub struct Tap { pub store: Arc<Mutex<Store>>, pub shape: Shape, /** What a player has to know first, see `Encoder::head` */ pub first: Arc<Mutex<Vec<u8>>> }
impl Tap { pub fn head(&self) -> Vec<u8> { self.first.lock().map(|h| h.clone()).unwrap_or_default() } }
/// Runs until it is dropped
pub struct Engine { on: Arc<AtomicBool>, pub tap: Tap, /** The picture moves. Off: it stands still, for what nobody has to see. */ live: Arc<AtomicBool>, /** The window that has to be in front for it, 0: any. Looked at for every picture, because the word of a change comes a moment later than the change. */ front: Arc<AtomicIsize>, nudge: Arc<Nudge>, failed: Arc<Mutex<Option<String>>>, thread: Option<JoinHandle<()>>, /** Pictures the card had no time for */ pub missed: Arc<AtomicUsize> }
impl Engine {
    /// `sound`: devices for what the PC plays and for the microphone, `None` without
    pub fn new(m: HMONITOR, shape: Shape, seconds: u32, most: usize, sound: [Option<String>; 2]) -> Engine {
        let mut e = Engine { on: Arc::new(AtomicBool::new(true)), tap: Tap { store: Arc::new(Mutex::new(Store::new(seconds, most))), shape, first: Arc::default() }, live: Arc::new(AtomicBool::new(true)), front: Arc::default(), nudge: Arc::new(Nudge::new()), failed: Arc::default(), thread: None, missed: Arc::default() };
        for (n, d) in sound.into_iter().enumerate() { if let Some(d) = d { super::sound::listen(n, d, e.on.clone(), e.tap.store.clone()); } }
        let (on, store, live, front, nudge, head, failed, missed, m) = (e.on.clone(), e.tap.store.clone(), e.live.clone(), e.front.clone(), e.nudge.clone(), e.tap.first.clone(), e.failed.clone(), e.missed.clone(), m.0 as isize);
        e.thread = std::thread::Builder::new().name("clip".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if let Err(e) = work(HMONITOR(m as _), shape, &on, &store, (&live, &front), &nudge, &head, &missed) { crate::log(&format!("clip: {} {:#x}", e.message(), e.code().0)); if let Ok(mut f) = failed.lock() { *f = Some(e.message().trim().to_string()); } }
            unsafe { CoUninitialize(); }
        }).ok();
        e
    }
    /// Whether the picture moves, and the window that has to be in front for it
    pub fn show(&self, live: bool, front: isize) { if self.live.swap(live, SeqCst) != live || self.front.swap(front, SeqCst) != front { self.nudge.ring(); } }
    pub fn still(&self) -> bool { !self.live.load(SeqCst) }
    /// Windows' drawing process is a new one. The replay stays, only the capture begins anew.
    pub fn renew(&self) { self.nudge.over(); }
    pub fn failed(&self) -> Option<String> { self.failed.lock().ok()?.clone().or_else(|| self.thread.as_ref().is_none_or(|t| t.is_finished()).then(|| "it has stopped".into())) }
}
impl Drop for Engine { fn drop(&mut self) { self.on.store(false, SeqCst); self.nudge.ring(); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

struct Bell(HANDLE);
impl Bell {
    fn new() -> Result<Bell> { unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).map(Bell) } }
    fn wait(&self, long: i64) { unsafe { if SetWaitableTimer(self.0, &-long.max(1), 0, None, None, false).is_ok() { WaitForSingleObject(self.0, 200); } } }
}
impl Drop for Bell { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
/// Wakes the engine while nothing moves: a new picture, another window in front, or the end
struct Nudge(HANDLE, /** The capture is over, or Windows' drawing process is a new one */ AtomicBool);
// An event of Windows, made for several threads
unsafe impl Send for Nudge {}
unsafe impl Sync for Nudge {}
impl Nudge {
    fn new() -> Nudge { Nudge(unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default(), AtomicBool::new(false)) }
    fn ring(&self) { unsafe { let _ = SetEvent(self.0); } }
    fn over(&self) { self.1.store(true, SeqCst); self.ring(); }
    /// At most this long
    fn wait(&self, long: i64) { let ms = (long / 10_000).clamp(1, 1000) as u32; if self.0.is_invalid() { std::thread::sleep(Duration::from_millis(ms as u64)); } else { unsafe { WaitForSingleObject(self.0, ms); } } }
}
impl Drop for Nudge { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

fn work(m: HMONITOR, shape: Shape, on: &AtomicBool, store: &Mutex<Store>, (live, front): (&AtomicBool, &AtomicIsize), nudge: &Arc<Nudge>, head: &Mutex<Vec<u8>>, missed: &AtomicUsize) -> Result<()> {
    parts()?;
    let (card, luid) = card(m)?;
    // The game goes first. Beside something that takes all of the card no picture was missed that way either, see `what_it_costs`.
    unsafe { let _ = card.0.cast::<IDXGIDevice>()?.SetGPUThreadPriority(-7); }
    let mut fit = Fit::new(&card.0, shape)?;
    let mut eye = Some(Eye::open(&card.0, m, shape.fps, nudge.clone())?);
    let mut packer = Encoder::new(&card, luid, shape)?;
    // With a card there is next to nothing to do here, but it has to be done in time. Without one it is real work, and the game goes first.
    unsafe { if packer.card.is_some() { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); } else { let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); } }
    let (bell, fps) = (Bell::new()?, shape.fps as i64);
    // `moved`: when the last new picture came. `put`: which one was packed last.
    let (mut n, mut since, mut moved, mut put) = (now() * fps / SECOND, Some(0), now(), 0);
    let mut care = Care::new(now());
    let shows = || live.load(SeqCst) && { let (want, is) = (front.load(SeqCst), unsafe { GetForegroundWindow() }.0 as isize); want == 0 || want == is };
    let keep = |l: Vec<Picture>, packer: &Encoder| {
        for p in l {
            if p.key && let Ok(mut h) = head.lock() && h.is_empty() { *h = packer.head().unwrap_or_else(|| head_of(&p.data)); }
            if let Ok(mut s) = store.lock() { s.push(p); }
        }
    };
    let r = (|| -> Result<()> { while on.load(SeqCst) {
        // Nothing moves and the card is done: nobody has to wake 60 times a second for that
        if packer.busy() == 0 && packer.whole.is_some() && now() - moved > SECOND / 2 {
            nudge.wait(if fit.to.is_empty() { SECOND } else { put + SECOND - now() });
            n = n.max(now() * fps / SECOND);
            if !there(m) { return Err(windows::core::Error::new(E_FAIL, "This screen is not there any more")); }
        }
        n += 1;
        let at = n * SECOND / fps;
        let left = at - now();
        // A little behind: it catches up. Far behind, as after sleep: it goes on from here.
        if left > 0 { bell.wait(left); } else if -left > SECOND / 4 { let to = now() * fps / SECOND; missed.fetch_add((to - n) as usize, SeqCst); n = to; continue; }
        let l = packer.take(false)?;
        keep(l, &packer);
        let new = if !shows() { since = None; care.rest(at); false } else if packer.full() { missed.fetch_add(1, SeqCst); false } else {
            match care.look(now(), nudge.1.load(SeqCst)) {
                Do::Nothing => {}
                // Not said to be over any more only by the end of this program
                Do::Again if nudge.1.load(SeqCst) && RENEWS.load(SeqCst) => { eye = None; NEW.store(true, SeqCst); }
                Do::Again => { eye = None; nudge.1.store(false, SeqCst); eye = Eye::open(&card.0, m, shape.fps, nudge.clone()).inspect_err(|e| { crate::log(&format!("clip: the capture does not begin again: {}", e.message())); nudge.over(); }).ok(); since = Some(0); }
                Do::GiveUp => return Err(windows::core::Error::new(E_FAIL, "Windows gives no more pictures of this screen")),
            }
            #[cfg(test)]
            if CUT.swap(false, SeqCst) && let Some(e) = &eye { let _ = e.session.Close(); let _ = e.pool.Close(); }
            let t = *since.get_or_insert_with(now);
            // Without the card nothing goes on. Everything else can be begun anew.
            match eye.as_mut().map_or(Ok(false), |e| e.look(&mut fit, t, packer.busy())) { Ok(new) => new, Err(e) => { unsafe { card.0.GetDeviceRemovedReason()?; } crate::log(&format!("clip: the capture ends: {}", e.message())); nudge.over(); false } }
        };
        if new { moved = now(); care.picture(moved); }
        // What has not changed is not packed again, only once a second, so that a film never ends long before its sound. An encoder that counts its pictures needs all of them.
        if (new || at - put >= SECOND || packer.whole.is_none()) && let Some(p) = fit.picture() && packer.put(p, at)? { put = at; }
        // It takes one after the other. What had to wait is made up for before the next picture comes.
        while !packer.queue.is_empty() && now() < at + SECOND / fps / 2 { bell.wait(SECOND / 1000); let l = packer.take(false)?; keep(l, &packer); packer.feed()?; }
        if packer.card.is_none() { let l = packer.take(false)?; keep(l, &packer); }
    } Ok(()) })();
    drop(eye);
    let l = packer.end();
    keep(l, &packer);
    if packer.card.is_none() { unsafe { let _ = SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS); } }
    r
}

/// Ends the capture from outside, for a test
#[cfg(test)]
static CUT: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
mod tests {
    /// The first wish after a refresh of the drawing process is refused, as on 31 December
    #[test]
    fn nothing_is_captured_with_a_frame() {
        use windows::{Win32::Foundation::{DWM_E_COMPOSITIONDISABLED, E_NOINTERFACE}, core::Error};
        use std::cell::Cell;
        let (opened, closed) = (Cell::new(0), Cell::new(0));
        let go = |bad: i32, code: windows::core::HRESULT| { opened.set(0); closed.set(0); super::frameless(|| { opened.set(opened.get() + 1); Ok(opened.get()) }, |n| if *n <= bad { Err(Error::from_hresult(code)) } else { Ok(()) }, |_| closed.set(closed.get() + 1)) };
        assert_eq!((go(0, DWM_E_COMPOSITIONDISABLED).unwrap(), closed.get()), (1, 0));
        assert_eq!((go(1, DWM_E_COMPOSITIONDISABLED).unwrap(), closed.get()), (2, 1), "the second one, and the first is closed");
        assert!(go(99, DWM_E_COMPOSITIONDISABLED).is_err() && opened.get() == closed.get(), "rather nothing than a frame");
        assert_eq!((go(99, E_NOINTERFACE).unwrap(), closed.get()), (1, 0), "Windows 10 has no such wish");
    }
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
    /// Windows' drawing process ends: it says so, or no picture comes any more. Seconds, and what happens.
    /// With the real capture of Windows, for a moment and without keeping a picture
    #[test]
    #[ignore = "takes the screen for a moment, only when asked for"]
    fn opens_after_it_was_refused() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let m = unsafe { use windows::Win32::Graphics::Gdi::*; MonitorFromPoint(Default::default(), MONITOR_DEFAULTTOPRIMARY) };
        let (card, _) = card(m).unwrap();
        for times in [0, 1, 3] {
            REFUSED.set(times);
            let e = Eye::open(&card.0, m, 60, Arc::new(Nudge::new())).unwrap_or_else(|e| panic!("refused {times} times: {} {:#x}", e.message(), e.code().0));
            let came = (0..100).any(|_| { std::thread::sleep(Duration::from_millis(10)); e.pool.TryGetNextFrame().is_ok() });
            let _ = (e.session.Close(), e.pool.Close());
            assert!(came, "refused {times} times: no picture");
        }
    }
    #[test]
    fn begins_again_and_gives_up() {
        let run = |pictures: &dyn Fn(i64) -> bool, over: &dyn Fn(i64) -> bool, to: i64| {
            let (mut c, mut l, mut tried) = (Care::new(0), vec![], 0);
            for s in 0..to { let at = s * SECOND; match c.look(at, over(s)) { Do::Nothing => {} d => { l.push((s, d)); tried = s; if d == Do::GiveUp { break; } } } if pictures(s) || s == tried && pictures(-1) { c.picture(at); } }
            l
        };
        // A game that runs
        assert_eq!(run(&|_| true, &|_| false, 500), []);
        // A screen that stands still, and gives a picture to each new capture: no more than one a minute, and never the end
        assert_eq!(run(&|s| s <= 0, &|_| false, 200), [(60, Do::Again), (120, Do::Again), (180, Do::Again)]);
        // A game that is silent all at once: a new capture after ten seconds, and it goes on
        assert_eq!(run(&|s| !(100..110).contains(&s), &|_| false, 300), [(109, Do::Again)]);
        // Windows says so, and is there again after a second
        assert_eq!(run(&|s| (0..50).contains(&s) || s > 55, &|s| (50..=54).contains(&s), 300), [(50, Do::Again), (54, Do::Again)]);
        // It never comes back: three tries, then the end
        assert_eq!(run(&|s| (0..50).contains(&s), &|s| s >= 50, 300), [(50, Do::Again), (54, Do::Again), (58, Do::Again), (62, Do::GiveUp)]);
        assert_eq!(run(&|s| (0..50).contains(&s), &|_| false, 300), [(59, Do::Again), (63, Do::Again), (67, Do::Again), (71, Do::GiveUp)]);
        // Nothing from the start
        assert_eq!(run(&|_| false, &|_| false, 300), [(4, Do::Again), (8, Do::Again), (12, Do::GiveUp)]);
    }
    /// The capture of the real screen is closed under it, as when Windows' drawing process ends: the pictures go on, and what was there stays
    #[test]
    #[ignore = "takes the screen, only when asked for"]
    fn a_new_capture_keeps_the_replay() {
        let m = screen();
        let e = Engine::new(m, Shape::of(size_of_screen(m).unwrap(), 720, 60, 1), 60, 256 << 20, [None, None]);
        std::thread::sleep(Duration::from_secs(5));
        let first = e.tap.store.lock().unwrap().pictures[0].at;
        for n in 0..2 {
            let (at, before) = (now(), e.tap.store.lock().unwrap().pictures.len());
            CUT.store(true, SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            assert!(!CUT.load(SeqCst));
            e.renew();
            std::thread::sleep(Duration::from_secs(5));
            let s = e.tap.store.lock().unwrap();
            println!("cut {n}: {before} pictures before, {} after, the first new one {:.0} ms later", s.pictures.len(), s.pictures.iter().find(|p| p.at > at + 3 * SECOND / 10).map_or(-1.0, |p| (p.at - at) as f64 / 10_000.0));
            assert!(e.failed().is_none() && s.pictures[0].at == first && s.pictures.len() > before + 3, "{:?}", e.failed());
        }
    }
    /// Packs the pictures in AB_RAW, BGRA in 1920 x 1080, into AB_TO, to compare both
    #[test]
    #[ignore = "needs pictures"]
    fn packs() {
        use std::io::Read;
        let (Some(from), Some(to)) = (std::env::var_os("AB_RAW"), std::env::var_os("AB_TO")) else { return };
        let shape = Shape::of((1920, 1080), ask("AB_TALL", 0), 60, ask("AB_QUALITY", 0));
        let (card, luid) = card(screen()).unwrap();
        let (mut fit, mut packer) = (Fit::new(&card.0, shape).unwrap(), Encoder::new(&card, luid, shape).unwrap());
        let form = D3D11_TEXTURE2D_DESC { Width: 1920, Height: 1080, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let mut t = None;
        unsafe { card.0.CreateTexture2D(&form, None, Some(&mut t)).unwrap(); }
        let (t, mut f, mut b, mut l, mut n) = (t.unwrap(), std::fs::File::open(from).unwrap(), vec![0; 1920 * 1080 * 4], vec![], 0);
        let began = Instant::now();
        while f.read_exact(&mut b).is_ok() {
            unsafe { card.0.GetImmediateContext().unwrap().UpdateSubresource(&t, 0, None, b.as_ptr() as _, 1920 * 4, 0); }
            fit.take(&t, (1920, 1080), packer.busy()).unwrap();
            while !packer.put(fit.picture().unwrap(), n * SECOND / 60).unwrap() { l.extend(packer.take(false).unwrap()); std::thread::sleep(Duration::from_millis(1)); }
            l.extend(packer.take(false).unwrap());
            n += 1;
        }
        let head = packer.head();
        l.extend(packer.end());
        let bytes: usize = l.iter().map(|p| p.data.len()).sum();
        println!("{shape:?}: {} of {n} pictures, {:.1} Mbit a second, {:.1} ms each, on the card {}, whole ones {:?}, head {}", l.len(), bytes as f64 * 8.0 / 1e6 / (n as f64 / 60.0), began.elapsed().as_secs_f64() * 1000.0 / n as f64, packer.card.is_some(), l.iter().enumerate().filter(|p| p.1.key).map(|p| p.0).collect::<Vec<_>>(), head.is_some());
        let w = super::super::mux::Writer::new(to.as_ref(), &shape, &head.unwrap_or_else(|| head_of(&l[0].data)), 0, 0).unwrap();
        for p in &l { w.picture(p, 0).unwrap(); }
        w.end().unwrap();
    }
    fn ask(k: &str, n: u32) -> u32 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(n) }
    fn screen() -> HMONITOR { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); play::ready(); windows::Win32::Graphics::Gdi::MonitorFromPoint(POINT::default(), windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY) } }
    /// Processor time of this process in seconds
    fn used() -> f64 { unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f64 / 1e7 } }
    /// Stands for a game that takes all of the card, 10 ms a picture. Counts its pictures.
    fn hog(on: Arc<AtomicBool>, made: Arc<AtomicUsize>) -> JoinHandle<()> {
        std::thread::spawn(move || unsafe {
            let ((d, _), _) = card(screen()).unwrap();
            let form = D3D11_TEXTURE2D_DESC { Width: 4096, Height: 4096, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
            let (mut a, mut b, mut q) = (None, None, None);
            d.CreateTexture2D(&form, None, Some(&mut a)).unwrap(); d.CreateTexture2D(&form, None, Some(&mut b)).unwrap();
            let ends: Vec<ID3D11Query> = (0..3).map(|_| { d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut q)).unwrap(); q.take().unwrap() }).collect();
            let (a, b, c) = (a.unwrap(), b.unwrap(), d.GetImmediateContext().unwrap());
            let over = |q: &ID3D11Query| { let mut over = windows::core::BOOL(0); while c.GetData(q, Some(&mut over as *mut _ as _), 4, 0).is_err() || !over.as_bool() { std::thread::sleep(Duration::from_micros(200)); } };
            let begin = |n: usize, q: &ID3D11Query| { for _ in 0..n { c.CopyResource(&a, &b); } c.End(q); c.Flush(); };
            begin(20, &ends[0]);
            over(&ends[0]);
            let t = Instant::now();
            for _ in 0..5 { begin(20, &ends[0]); over(&ends[0]); }
            let n = ((20.0 * 0.010 / (t.elapsed().as_secs_f64() / 5.0)) as usize).max(1);
            // Two pictures always wait behind the one that is made, as in a game that the card holds back
            for q in &ends { begin(n, q); }
            for k in (0..3).cycle() { if !on.load(SeqCst) { break; } over(&ends[k]); made.fetch_add(1, SeqCst); begin(n, &ends[k]); }
        })
    }
    /// Pictures that move are fitted and packed as in `work`, for AB_SECONDS. With AB_LOAD=1 beside something that takes all of the card. AB_PLAIN=1: by the processor.
    #[test]
    #[ignore = "only measures"]
    fn what_it_costs() {
        let shape = Shape::of((ask("AB_WIDE", 1920), ask("AB_HIGH", 1080)), ask("AB_TALL", 0), ask("AB_FPS", 60), ask("AB_QUALITY", 0));
        let (card, luid) = card(screen()).unwrap();
        let (w, h) = (ask("AB_WIDE", 1920), ask("AB_HIGH", 1080));
        let form = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        // Soft waves with a little grain, moved a bit from one to the next, there and back
        let pictures: Vec<ID3D11Texture2D> = (0..12u32).map(|n| {
            let b: Vec<u32> = (0..w * h).map(|i| { let (x, y) = ((i % w + n * 9) as f32, (i / w) as f32); let v = (128.0 + 60.0 * (x * 0.013).sin() + 50.0 * (y * 0.021 + x * 0.004).cos()) as u32 + (x as u32).wrapping_mul(2654435761).wrapping_add((y as u32).wrapping_mul(40503)) % 11; 0xFF00_0000 | (v << 16) | ((v * 3 / 4) << 8) | (v / 2) }).collect();
            let mut t = None;
            unsafe { card.0.CreateTexture2D(&form, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: b.as_ptr() as _, SysMemPitch: w * 4, SysMemSlicePitch: 0 }), Some(&mut t)).unwrap(); }
            t.unwrap()
        }).collect();
        let (on, made) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
        let mut alone = 0.0;
        let game = (ask("AB_LOAD", 0) == 1).then(|| { let g = hog(on.clone(), made.clone()); std::thread::sleep(Duration::from_secs(2)); let n = made.load(SeqCst); std::thread::sleep(Duration::from_secs(4)); alone = (made.load(SeqCst) - n) as f64 / 4.0; g });
        let level = ask("AB_LEVEL", 7) as i32 - if ask("AB_BELOW", 0) == 1 { 14 } else { 0 };
        unsafe { let r = card.0.cast::<IDXGIDevice>().unwrap().SetGPUThreadPriority(level); println!("level {level}: {:?}", r.is_ok()); }
        let (mut fit, mut packer, bell, fps) = (Fit::new(&card.0, shape).unwrap(), Encoder::new(&card, luid, shape).unwrap(), Bell::new().unwrap(), shape.fps as i64);
        let (long, mut n, mut l, mut missed, mut most) = (ask("AB_SECONDS", 10) as i64, now() * fps / SECOND, vec![], 0, 0);
        let (first, before, u, t) = (n, made.load(SeqCst), used(), Instant::now());
        while n < first + long * fps {
            n += 1;
            let at = n * SECOND / fps;
            let left = at - now();
            if left > 0 { bell.wait(left); } else if -left > SECOND / 4 { let to = now() * fps / SECOND; missed += to - n; n = to; continue; }
            l.extend(packer.take(false).unwrap());
            most = most.max(packer.busy());
            if packer.full() { missed += 1; continue; }
            let k = (n % 22) as usize;
            fit.take(&pictures[if k < 12 { k } else { 22 - k }], (w, h), packer.busy()).unwrap();
            packer.put(fit.picture().unwrap(), at).unwrap();
            while !packer.queue.is_empty() && now() < at + SECOND / fps / 2 { bell.wait(SECOND / 1000); l.extend(packer.take(false).unwrap()); packer.feed().unwrap(); }
            if packer.card.is_none() { l.extend(packer.take(false).unwrap()); }
        }
        let (s, u) = (t.elapsed().as_secs_f64(), used() - u);
        let game_now = (made.load(SeqCst) - before) as f64 / s;
        l.extend(packer.end());
        on.store(false, SeqCst);
        if let Some(g) = game { g.join().unwrap(); }
        println!("{shape:?}: {:.2} % of a core, {} pictures, {missed} missed, at most {most} at once, {} textures, {:.1} Mbit a second, whole ones each {:?}", u / s * 100.0, l.len(), fit.to.len(), l.iter().map(|p| p.data.len()).sum::<usize>() as f64 * 8.0 / 1e6 / s, l.iter().enumerate().filter(|p| p.1.key).map(|p| p.0).collect::<Vec<_>>().windows(2).map(|w| w[1] - w[0]).collect::<std::collections::BTreeSet<_>>());
        if alone > 0.0 { println!("the game: {alone:.1} pictures a second alone, {game_now:.1} with the clip"); }
    }
    /// Starts and ends AB_TIMES times on the real screen. Nothing of it may stay, here or in dwm, and nothing may crash: with AB_LONG=1200 the encoder has nothing to do when it ends, see `Late`.
    #[test]
    #[ignore = "takes the screen again and again, only when asked for"]
    fn nothing_stays() {
        let m = screen();
        let shape = Shape::of(size_of_screen(m).unwrap(), 0, 60, 0);
        let open = || unsafe { let mut n = 0; let _ = GetProcessHandleCount(GetCurrentProcess(), &mut n); n };
        let (mut first, times) = (0, ask("AB_TIMES", 20));
        for n in 0..times {
            let e = Engine::new(m, shape, 5, 64 << 20, [None, None]);
            let t = Instant::now();
            while e.tap.store.lock().unwrap().pictures.is_empty() && t.elapsed().as_secs() < 5 { std::thread::sleep(Duration::from_millis(5)); }
            if n == 0 { println!("first picture after {} ms", t.elapsed().as_millis()); }
            std::thread::sleep(Duration::from_millis(ask("AB_LONG", 400) as u64));
            assert!(e.failed().is_none() && !e.tap.store.lock().unwrap().pictures.is_empty(), "{:?}", e.failed());
            drop(e);
            if n == 4 { std::thread::sleep(Duration::from_millis(2500)); first = open(); }
            if n % 20 == 19 { println!("{} times: {} handles", n + 1, open()); }
        }
        std::thread::sleep(Duration::from_millis(2500));
        println!("{first} handles after 5 times, {} after {times}", open());
        assert!(times < 10 || open() <= first + 12);
    }
    /// Takes the real screen for AB_SECONDS and writes AB_TO. Shows what it costs.
    #[test]
    #[ignore = "records the screen, only when asked for"]
    fn real() {
        let Some(to) = std::env::var_os("AB_TO") else { return };
        let m = screen();
        let shape = Shape::of(size_of_screen(m).unwrap(), ask("AB_TALL", 0), ask("AB_FPS", 60), ask("AB_QUALITY", 0));
        // AB_OUT=none: without sound
        let sound = std::env::var("AB_OUT").unwrap_or_default();
        let e = Engine::new(m, shape, 30, 1 << 30, [(sound != "none").then_some(sound), None]);
        let began = now();
        // Nothing is taken while the wrong window is in front
        e.show(true, 1);
        std::thread::sleep(Duration::from_millis(900));
        assert!(e.tap.store.lock().unwrap().pictures.back().is_none_or(|p| p.at < began + SECOND / 2), "pictures of something else");
        e.show(true, 0);
        std::thread::sleep(Duration::from_secs(1));
        let (t, u) = (Instant::now(), used());
        std::thread::sleep(Duration::from_secs(ask("AB_SECONDS", 5) as u64));
        println!("{shape:?}: {:.2} % of one core, failed {:?}, missed {}", (used() - u) / t.elapsed().as_secs_f64() * 100.0, e.failed(), e.missed.load(SeqCst));
        println!("sound {:.3}, microphone {:.3}", super::super::sound::loud(0), super::super::sound::loud(1));
        { let s = e.tap.store.lock().unwrap(); let l: Vec<f64> = s.pictures.iter().map(|p| p.at as f64 / SECOND as f64).collect(); let keys: Vec<f64> = s.pictures.iter().filter(|p| p.key).map(|p| p.at as f64 / SECOND as f64).collect(); let most = |l: &[f64]| l.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max); println!("{} pictures in {:.1} s, {:.1} MB, at most {:.2} s between two, {:.2} s between whole ones", l.len(), l[l.len() - 1] - l[0], s.bytes() as f64 / 1e6, most(&l), most(&keys)); assert!(most(&l) < 1.3 && most(&keys) < 3.3); }
        let t = Instant::now();
        super::super::mux::clip(&e.tap, super::super::mux::Tracks { pc: true, mic: 0 }, 30 * SECOND, now(), to.as_ref()).unwrap();
        println!("written in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }
}
