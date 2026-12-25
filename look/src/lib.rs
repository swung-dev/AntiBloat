//! A guest in File Explorer and in the panels of Windows, as long as AntiBloat runs and the user wants it. It waits for one of two things: a word of AntiBloat, or its end. At its end everything is put back.
mod files;
mod hot;
mod rules;
mod tree;

use rules::Look;
use std::{ffi::c_void, panic::catch_unwind, sync::{Mutex, RwLock, atomic::{AtomicIsize, Ordering::SeqCst}}};
use windows::{
    Win32::{Foundation::*, System::{Com::{IClassFactory, IClassFactory_Impl}, LibraryLoader::*, SystemServices::DLL_PROCESS_ATTACH, Threading::*}, UI::WindowsAndMessaging::*},
    core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, implement, w},
};

pub const CLASS: GUID = GUID::from_u128(0x3c1ce5a5_6f0b_4d55_9a0f_a17b10a7d00c);
pub static LOOK: RwLock<Look> = RwLock::new(Look { on: false, dark: true, log: false, corner: 14.0, colors: vec![] });
static ME: AtomicIsize = AtomicIsize::new(0);
/// Set when Explorer has loaded another library.
static LOADED: AtomicIsize = AtomicIsize::new(0);
static BUSY: Mutex<bool> = Mutex::new(false);

pub fn me() -> HMODULE { HMODULE(ME.load(SeqCst) as _) }
fn file_of(m: Option<HMODULE>) -> String { let mut b = [0u16; 1024]; let n = unsafe { GetModuleFileNameW(m, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }
pub fn path() -> String { file_of(Some(me())) }
/// The program that this is a guest in.
pub fn host() -> String { file_of(None).rsplit('\\').next().unwrap_or("").to_lowercase() }
pub fn log(s: &str) {
    if !LOOK.read().is_ok_and(|l| l.log) { return; }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join(format!("antibloat-look-{}.log", host()))) { let _ = writeln!(f, "{s}"); }
}
fn read() { let t = path(); let t = t.rsplit_once('\\').and_then(|(d, _)| std::fs::read_to_string(format!("{d}\\look.txt")).ok()).unwrap_or_default(); if let Ok(mut l) = LOOK.write() { let log = l.log; *l = Look::parse(&t); l.log |= log; } }

/// Stays until AntiBloat ends or says that it is enough. `owner`: AntiBloat itself, `news`: set when look.txt has changed. Both are ours to close.
pub fn begin(owner: isize, news: isize) {
    if std::mem::replace(&mut *BUSY.lock().unwrap_or_else(|e| e.into_inner()), true) { return; }
    let (owner, news) = (HANDLE(owner as _), HANDLE(news as _));
    read();
    log(&format!("begins in {}", host()));
    let explorer = host() == "explorer.exe";
    unsafe {
        let loaded = CreateEventW(None, false, true, None).unwrap_or_default();
        LOADED.store(loaded.0 as isize, SeqCst);
        if explorer { hear_libraries(); files::on(); } else { tree::listen(); }
        loop {
            let r = WaitForMultipleObjects(&[owner, news, loaded], false, INFINITE);
            if r.0 == 2 { if explorer { tree::connect(); } continue; }
            if r.0 == 1 { read(); if LOOK.read().is_ok_and(|l| l.on) { tree::again(); if explorer { files::repaint(); } continue; } }
            break;
        }
        if let Ok(mut l) = LOOK.write() { l.on = false; }
        tree::off();
        if explorer { files::off(); }
        LOADED.store(0, SeqCst);
        for h in [owner, news, loaded] { let _ = CloseHandle(h); }
    }
    log("ended");
    *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = false;
}

/// XAML comes into Explorer with the first folder window. Windows tells about every library that is loaded.
fn hear_libraries() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    extern "system" fn heard(_: u32, _: *const c_void, _: *const c_void) { let h = LOADED.load(SeqCst); if h != 0 { unsafe { let _ = SetEvent(HANDLE(h as _)); } } }
    ONCE.call_once(|| unsafe {
        let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, windows::core::s!("LdrRegisterDllNotification"))) else { return };
        let f: extern "system" fn(u32, extern "system" fn(u32, *const c_void, *const c_void), *const c_void, *mut *mut c_void) -> i32 = std::mem::transmute(f);
        let mut cookie = std::ptr::null_mut();
        f(0, heard, std::ptr::null(), &mut cookie);
    });
}

/// How AntiBloat comes into Explorer: Windows loads the library for this, which is meant for looking at messages. The message "AntiBloat.Look" carries the two handles.
#[unsafe(no_mangle)]
pub extern "system" fn door(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && l.0 != 0 {
        let m = unsafe { &*(l.0 as *const CWPSTRUCT) };
        static WORD: AtomicIsize = AtomicIsize::new(0);
        if WORD.load(SeqCst) == 0 { WORD.store(unsafe { RegisterWindowMessageW(w!("AntiBloat.Look")) } as isize, SeqCst); }
        if m.message as isize == WORD.load(SeqCst) && m.wParam.0 != 0 {
            let (owner, news) = (m.wParam.0 as isize, m.lParam.0);
            unsafe {
                // From here on the library stays: threads of Explorer can be inside of it at any time
                let mut h = HMODULE::default();
                let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, windows::core::PCWSTR(door as *const u16), &mut h);
            }
            std::thread::spawn(move || {
                unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
                let _ = catch_unwind(|| begin(owner, news));
            });
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

#[implement(IClassFactory)]
struct Maker;
impl IClassFactory_Impl for Maker_Impl {
    fn CreateInstance(&self, _: Ref<IUnknown>, id: *const GUID, out: *mut *mut c_void) -> windows::core::Result<()> { let e: IUnknown = tree::End.into(); unsafe { e.query(id, out).ok() } }
    fn LockServer(&self, _: BOOL) -> windows::core::Result<()> { Ok(()) }
}
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, out: *mut *mut c_void) -> HRESULT {
    unsafe { if *class != CLASS { return CLASS_E_CLASSNOTAVAILABLE; } let f: IClassFactory = Maker.into(); f.query(id, out) }
}
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT { S_FALSE }
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(m: HMODULE, why: u32, _: *mut c_void) -> BOOL { if why == DLL_PROCESS_ATTACH { ME.store(m.0 as isize, SeqCst); unsafe { let _ = DisableThreadLibraryCalls(m); } } true.into() }
