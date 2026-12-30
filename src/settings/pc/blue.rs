//! Bluetooth: the radio, what is paired, and what is near.
use super::{Done, End, Row, group, job};
use std::sync::Mutex;
use windows::{Devices::{Bluetooth::*, Enumeration::*, Radios::*}, Foundation::TypedEventHandler, core::{HSTRING, Result}};

/// Found by the last search: name and id
static NEAR: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
fn radio() -> Option<Radio> { Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth)) }
/// Classic and low energy devices
fn all(paired: bool) -> Vec<(String, String, bool)> {
    let look = |f: Result<HSTRING>| -> Vec<DeviceInformation> { f.and_then(|f| DeviceInformation::FindAllAsyncAqsFilter(&f)?.join()).map(|l| l.into_iter().collect()).unwrap_or_default() };
    let mut l: Vec<(String, String, bool)> = vec![];
    for (low, d) in look(BluetoothDevice::GetDeviceSelectorFromPairingState(paired)).into_iter().map(|d| (false, d)).chain(look(BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired)).into_iter().map(|d| (true, d))) {
        let (Ok(name), Ok(id)) = (d.Name(), d.Id()) else { continue };
        let (name, id) = (name.to_string_lossy(), id);
        if name.is_empty() { continue; }
        let on = paired && if low { BluetoothLEDevice::FromIdAsync(&id).and_then(|d| d.join()).and_then(|d| d.ConnectionStatus()) } else { BluetoothDevice::FromIdAsync(&id).and_then(|d| d.join()).and_then(|d| d.ConnectionStatus()) }.is_ok_and(|s| s == BluetoothConnectionStatus::Connected);
        // Many devices are both kinds at once
        if let Some(x) = l.iter_mut().find(|x| x.0 == name) { x.2 |= on; } else { l.push((name, id.to_string_lossy(), on)); }
    }
    l.sort_by_key(|x| (!x.2, x.0.to_lowercase()));
    l
}
fn device(id: &str) -> Result<DeviceInformation> { DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join() }
fn pair(id: &str) -> Done {
    let go = || -> Result<DevicePairingResultStatus> {
        let c = device(id)?.Pairing()?.Custom()?;
        let t = c.PairingRequested(&TypedEventHandler::<DeviceInformationCustomPairing, DevicePairingRequestedEventArgs>::new(|_, a| { if let Some(a) = a.as_ref() { a.Accept()?; } Ok(()) }))?;
        // Only ways in which nothing has to be typed or compared
        let r = c.PairAsync(DevicePairingKinds::ConfirmOnly)?.join()?.Status();
        c.RemovePairingRequested(t)?;
        r
    };
    match go() {
        Ok(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired) => { if let Ok(mut l) = NEAR.lock() { l.retain(|x| x.1 != id); } Ok(None) }
        Ok(DevicePairingResultStatus::RequiredHandlerNotRegistered | DevicePairingResultStatus::ProtectionLevelCouldNotBeMet) => { crate::sys::start("ms-settings:bluetooth", ""); Err("This one wants a code. Windows' page for it is open now".into()) }
        Ok(_) => Err("It did not answer. Is it in pairing mode?".into()),
        Err(e) => Err(e.message()),
    }
}

pub fn rows() -> Vec<Row> {
    let Some(r) = radio() else { return vec![Row::new("\u{E702}", "This PC has no Bluetooth", "Or its service is turned off. A small USB adapter adds it", End::None)] };
    let on = r.State().is_ok_and(|s| s == RadioState::On);
    let mut o = vec![Row::new("\u{E702}", "Bluetooth", "", End::Switch(on, job(move || { let _ = Radio::RequestAccessAsync().and_then(|a| a.join()); let r = radio().ok_or("The radio is gone")?; match r.SetStateAsync(if on { RadioState::Off } else { RadioState::On }).and_then(|a| a.join()) { Ok(RadioAccessStatus::Allowed) => Ok(None), Ok(_) => Err("Windows does not let programs switch it".into()), Err(e) => Err(e.message()) } })))];
    if !on { return o; }
    o.push(group("Known to this PC"));
    let l = all(true);
    if l.is_empty() { o.push(Row::new("\u{E702}", "Nothing yet", "", End::None)); }
    for (name, id, on) in l { let mut r = Row::new("\u{E702}", &name, if on { "Connected" } else { "Not connected. Most devices connect when they are switched on" }, End::Buttons(vec![("Remove".into(), true, job(move || match device(&id).and_then(|d| d.Pairing()?.UnpairAsync()?.join()?.Status()) { Ok(DeviceUnpairingResultStatus::Unpaired | DeviceUnpairingResultStatus::AlreadyUnpaired) => Ok(None), Ok(_) => Err("Windows did not remove it".into()), Err(e) => Err(e.message()) }))])); r.lit = on; o.push(r); }
    o.push(group("Add one"));
    o.push(Row::new("\u{E721}", "Look around", "Put the device into pairing mode first. This takes about half a minute", End::Buttons(vec![("Search".into(), false, job(|| { let l = all(false).into_iter().map(|x| (x.0, x.1)).collect(); if let Ok(mut n) = NEAR.lock() { *n = l; if n.is_empty() { return Err("Nothing is near that wants to be found".into()); } } Ok(None) }))])));
    for (name, id) in NEAR.lock().map(|l| l.clone()).unwrap_or_default() { o.push(Row::new("\u{E702}", &name, "", End::Buttons(vec![("Pair".into(), false, job(move || pair(&id)))]))); }
    o
}
