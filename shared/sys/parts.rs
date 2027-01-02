//! Libraries of Windows that are only loaded when they are used first (`/DELAYLOAD` in build.rs). No tool needs all of them, and not every Windows has all of them: the N editions come without the media parts, and Windows 10 before 2004 does not know every function. The program starts everywhere, and what is missing answers every call with an error, like anything else that did not work.
use std::ffi::{c_char, c_void};
use windows::{Win32::{Foundation::E_NOTIMPL, System::LibraryLoader::*}, core::PCSTR};

/// What the part of the C library that loads late says about a call (DelayLoadInfo in delayimp.h). Only the beginning: its size, two addresses, and the name.
#[repr(C)]
pub struct Call { _before: [usize; 3], library: *const c_char }
pub type Hook = unsafe extern "system" fn(u32, *const Call) -> *const c_void;

/// All functions that can be missing give back a number, and anything but 0 is an error
extern "system" fn nothing() -> i32 { E_NOTIMPL.0 }
fn ourselves() -> *const c_void { unsafe { GetModuleHandleW(None) }.map_or(std::ptr::null(), |m| m.0 as _) }
unsafe extern "system" fn hook(what: u32, c: *const Call) -> *const c_void {
    match what {
        // Before a library is loaded: only from Windows' own folder, never from beside the program. If it is not there our own handle stands for it, in which nothing will be found.
        1 => unsafe { LoadLibraryExA(PCSTR((*c).library as _), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_or_else(|_| ourselves(), |m| m.0 as _),
        // There is no such function in it
        4 => nothing as *const () as _,
        _ => std::ptr::null(),
    }
}
// The C library looks for these names
#[unsafe(no_mangle)]
#[used]
#[allow(non_upper_case_globals)]
pub static __pfnDliNotifyHook2: Hook = hook;
#[unsafe(no_mangle)]
#[used]
#[allow(non_upper_case_globals)]
pub static __pfnDliFailureHook2: Hook = hook;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;
    #[test]
    fn what_is_missing_answers_with_an_error() {
        let ask = |name: &CStr| unsafe { hook(1, &Call { _before: [0; 3], library: name.as_ptr() }) };
        assert!(!ourselves().is_null() && ask(c"hyper-has-no-such.dll") == ourselves() && ask(c"winmm.dll") != ourselves());
        unsafe {
            assert!(hook(5, std::ptr::null()).is_null());
            let f: extern "system" fn(usize, usize) -> i32 = std::mem::transmute(hook(4, std::ptr::null()));
            assert!(f(1, 2) < 0);
        }
    }
    /// None of them is loaded with the program, or it would not start where they are missing
    #[test]
    fn they_are_loaded_late() {
        use windows::Win32::System::{Diagnostics::Debug::*, SystemServices::*};
        unsafe {
            let base = GetModuleHandleW(None).unwrap().0 as *const u8;
            let nt = &*(base.add((*(base as *const IMAGE_DOS_HEADER)).e_lfanew as usize) as *const IMAGE_NT_HEADERS64);
            let mut at = base.add(nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT.0 as usize].VirtualAddress as usize) as *const IMAGE_IMPORT_DESCRIPTOR;
            let mut names = vec![];
            while (*at).Name != 0 { names.push(CStr::from_ptr(base.add((*at).Name as usize) as _).to_string_lossy().to_lowercase()); at = at.add(1); }
            assert!(names.iter().any(|n| n == "kernel32.dll"));
            for late in ["mfplat.dll", "mfreadwrite.dll", "iphlpapi.dll", "uiautomationcore.dll", "winhttp.dll"] { assert!(!names.iter().any(|n| n == late), "{late}"); }
        }
    }
}
