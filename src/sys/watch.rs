//! Who uses the microphone and the camera, and what enters itself into autostart. Windows wakes these threads when something changes. Nothing is asked over and over.
use super::{apps, audio, reg::{self, Root}};
use crate::{debloat::startup::{self, Program}, ui::win};
use std::sync::{Mutex, atomic::{AtomicIsize, AtomicU64, Ordering::SeqCst}};
use windows::Win32::{Foundation::*, System::{Registry::*, Threading::*}};

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// `kind`: 0 the microphone, 1 the camera.
#[derive(Clone, PartialEq, Debug)]
pub struct Use { pub kind: usize, pub name: String, /** It goes on right now. */ pub now: bool, /** 100 ns since 1601: the last time. */ pub last: u64 }

fn time(path: &str, name: &str) -> Option<u64> { reg::read(Root::User, path, name).and_then(|r| r.data.get(..8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))) }
/// Windows notes a start, and a stop when it is over. A start with a stop of zero goes on.
fn used(kind: usize) -> Vec<Use> {
    let root = format!("{STORE}\\{}", ["microphone", "webcam"][kind]);
    let one = |path: String, name: String| { let (a, b) = (time(&path, "LastUsedTimeStart")?, time(&path, "LastUsedTimeStop")?); (a > 0).then(|| Use { kind, name, now: b == 0, last: a.max(b) }) };
    let store = reg::keys(Root::User, &root).into_iter().filter(|k| k != "NonPackaged").filter_map(|k| { let name = audio::player_name(k.split('_').next().unwrap_or(&k)); one(format!("{root}\\{k}"), name.rsplit('.').next().unwrap_or(&name).to_string()) });
    let own = reg::keys(Root::User, &format!("{root}\\NonPackaged")).into_iter().filter_map(|k| one(format!("{root}\\NonPackaged\\{k}"), apps::name_of(&k.replace('#', "\\"))));
    let mut l: Vec<Use> = store.chain(own).collect();
    l.sort_by_key(|u| std::cmp::Reverse((u.now, u.last)));
    l
}
/// Both, those that go on first.
pub fn uses() -> Vec<Use> { [0, 1].into_iter().flat_map(used).collect() }

/// A thread that sleeps until one of these keys changes. It ends when `turn` is another one.
fn sleeper(turn: &'static AtomicU64, mine: u64, keys: &[(Root, String)], bell: &'static AtomicIsize, mut woken: impl FnMut()) {
    unsafe {
        let open: Vec<HKEY> = keys.iter().filter_map(|(r, p)| { let mut k = HKEY::default(); RegOpenKeyExW(if *r == Root::User { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }, &windows::core::HSTRING::from(p.as_str()), None, KEY_NOTIFY | KEY_READ, &mut k).is_ok().then_some(k) }).collect();
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        bell.store(e.0 as isize, SeqCst);
        while turn.load(SeqCst) == mine {
            for k in &open { let _ = RegNotifyChangeKeyValue(*k, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, Some(e), true); }
            WaitForSingleObject(e, INFINITE);
            if turn.load(SeqCst) != mine { break; }
            // Several values are written one after another
            std::thread::sleep(std::time::Duration::from_millis(120));
            woken();
        }
        for k in open { let _ = RegCloseKey(k); }
        if turn.load(SeqCst) == mine { bell.store(0, SeqCst); }
        let _ = CloseHandle(e);
    }
}
fn ring(bell: &AtomicIsize) { let b = bell.swap(0, SeqCst); if b != 0 { unsafe { let _ = SetEvent(HANDLE(b as _)); } } }

static EARS: AtomicU64 = AtomicU64::new(0);
static EARS_BELL: AtomicIsize = AtomicIsize::new(0);
/// Tells `to` with a Box<Vec<Use>> of what goes on, each time that changes.
pub fn privacy(on: bool, to: HWND, message: u32) {
    static ON: Mutex<bool> = Mutex::new(false);
    let mut now = ON.lock().unwrap();
    if crate::DRY || *now == on { return; }
    *now = on;
    let mine = EARS.fetch_add(1, SeqCst) + 1;
    ring(&EARS_BELL);
    if !on { return; }
    let to = to.0 as isize;
    std::thread::spawn(move || {
        let tell = || win::post(HWND(to as _), message, Box::into_raw(Box::new(uses().into_iter().filter(|u| u.now).collect::<Vec<_>>())) as usize, 0);
        tell();
        let keys: Vec<_> = ["microphone", "webcam"].map(|k| (Root::User, format!("{STORE}\\{k}"))).into();
        sleeper(&EARS, mine, &keys, &EARS_BELL, tell);
    });
}

static STARTS: AtomicU64 = AtomicU64::new(0);
static STARTS_BELL: AtomicIsize = AtomicIsize::new(0);
/// What is in `new` and was not there before, by name and place.
fn arrived(old: &[Program], new: &[Program]) -> Vec<Program> { new.iter().filter(|n| n.on && !old.iter().any(|o| o.name == n.name && o.place == n.place && o.on)).cloned().collect() }
/// Tells `to` with a Box<Program> when a program enters itself into autostart.
pub fn autostart(on: bool, to: HWND, message: u32) {
    static ON: Mutex<bool> = Mutex::new(false);
    let mut now = ON.lock().unwrap();
    if crate::DRY || *now == on { return; }
    *now = on;
    let mine = STARTS.fetch_add(1, SeqCst) + 1;
    ring(&STARTS_BELL);
    if !on { return; }
    let to = to.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion";
        let keys = [(Root::User, format!(r"{RUN}\Run")), (Root::Machine, format!(r"{RUN}\Run")), (Root::Machine, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run".to_string())];
        let mut old = startup::list();
        sleeper(&STARTS, mine, &keys, &STARTS_BELL, || {
            let new = startup::list();
            for p in arrived(&old, &new) { if !p.command.to_lowercase().contains("antibloat.exe") { win::post(HWND(to as _), message, Box::into_raw(Box::new(p)) as usize, 0); } }
            old = new;
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debloat::startup::Place;
    #[test]
    fn only_what_is_new() {
        let p = |name: &str, place, on| Program { name: name.into(), title: name.into(), command: String::new(), place, on };
        let old = [p("a", Place::UserRun, true), p("b", Place::UserRun, false)];
        let new = [p("a", Place::UserRun, true), p("b", Place::UserRun, true), p("a", Place::MachineRun, true), p("c", Place::UserRun, false)];
        assert_eq!(arrived(&old, &new).iter().map(|p| (p.name.as_str(), p.place)).collect::<Vec<_>>(), [("b", Place::UserRun), ("a", Place::MachineRun)]);
        assert!(arrived(&new, &new).is_empty());
    }
    /// Only how many, never which.
    #[test]
    fn who_listens_here() { let l = uses(); println!("{} programs have used them, {} do now", l.len(), l.iter().filter(|u| u.now).count()); assert!(l.iter().all(|u| !u.name.is_empty() && u.last > 0)); }
}
