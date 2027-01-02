//! How loud the PC is, as Windows tells it: when somebody changes it, and when another device takes over.
use crate::ui::win;
use std::cell::RefCell;
use windows::{Win32::{Foundation::*, Media::Audio::{Endpoints::*, *}, System::Com::*}, core::{PCWSTR, Result, implement}};

#[implement(IAudioEndpointVolumeCallback)]
struct Ear(isize);
impl IAudioEndpointVolumeCallback_Impl for Ear_Impl { fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> { win::post(HWND(self.0 as _), super::VOLUME, 0, 0); Ok(()) } }
#[implement(IMMNotificationClient)]
struct Door(isize);
impl IMMNotificationClient_Impl for Door_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> { if (flow, role) == (eRender, eMultimedia) { win::post(HWND(self.0 as _), super::VOLUME, 1, 0); } Ok(()) }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}
#[derive(Default)]
struct Here { all: Option<(IMMDeviceEnumerator, IMMNotificationClient)>, now: Option<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)> }
thread_local!(static HERE: RefCell<Here> = RefCell::default());

/// Also when the device is another one. The sound service of Windows may start after us, so it is tried again once a minute.
pub fn attach(hub: HWND) {
    // Taken out for as long as Windows works on it, a message can come in between
    let mut h = HERE.take();
    unsafe {
        if let Some((v, e)) = h.now.take() { let _ = v.UnregisterControlChangeNotify(&e); }
        if h.all.is_none() { h.all = (|| -> Result<_> { let (a, d) = (CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?, Door(hub.0 as isize).into()); a.RegisterEndpointNotificationCallback(&d)?; Ok((a, d)) })().ok(); }
        if let Some((a, _)) = &h.all { h.now = (|| -> Result<_> { let (v, e) = (a.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?, Ear(hub.0 as isize).into()); v.RegisterControlChangeNotify(&e)?; Ok((v, e)) })().ok(); }
    }
    HERE.set(h);
}
pub fn attached() -> bool { HERE.with_borrow(|h| h.now.is_some()) }
/// Volume and mute. `None`: no output device.
pub fn level() -> Option<(f32, bool)> { HERE.with_borrow(|h| h.now.as_ref().and_then(|(v, _)| unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) })) }
pub fn end() {
    let h = HERE.take();
    unsafe {
        if let Some((v, e)) = &h.now { let _ = v.UnregisterControlChangeNotify(e); }
        if let Some((a, d)) = &h.all { let _ = a.UnregisterEndpointNotificationCallback(d); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Read only: the same answer as when somebody asks
    #[test]
    fn knows_what_windows_knows() {
        crate::monkey::apart("loud");
        for _ in 0..3 { attach(HWND::default()); }
        let (told, asked) = (level(), crate::sys::audio::level());
        println!("{told:?}");
        assert_eq!((attached(), told.map(|v| v.1)), (asked.is_some(), asked.map(|v| v.1)));
        assert!(told.zip(asked).is_none_or(|(a, b)| (a.0 - b.0).abs() < 0.02));
        end();
        assert!(!attached() && level().is_none());
    }
}
