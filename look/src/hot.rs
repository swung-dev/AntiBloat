//! Puts a function of ours in front of one of Windows, the way Windows' own hot patches do: a jump of two bytes at its first instruction, and the way on in the gap that is left free before every function. The two bytes are written at once, so no thread can meet half a jump, and the same two bytes bring the original back.
use std::{ffi::c_void, sync::atomic::{AtomicU16, AtomicUsize, Ordering::SeqCst}};
use windows::Win32::System::Memory::*;

pub struct Hook { at: usize, was: u16 }

/// Length of the first instruction, if it is one of the few that functions begin with and that work at another place as well.
fn first(b: &[u8]) -> Option<usize> {
    Some(match *b {
        [0x40 | 0x41, 0x50..=0x57, ..] => 2,                                   // push
        [0x48, 0x8B, 0xC4, ..] | [0x4C, 0x8B, 0xDC, ..] => 3,                  // mov rax or r11, rsp
        [0x48 | 0x4C | 0x44, 0x89, m, 0x24, ..] if m & 0xC7 == 0x44 => 5,      // mov [rsp+x], register
        [0x89, m, 0x24, ..] if m & 0xC7 == 0x44 => 4,
        [0x48, 0x83, 0xEC, ..] => 4,                                           // sub rsp, x
        [0x48, 0x81, 0xEC, ..] => 7,
        [0x48 | 0x4C | 0x49, 0x8B, m, ..] if m >= 0xC0 => 3,                   // mov register, register
        _ => return None,
    })
}

/// Memory for the way there and back, near enough for a jump.
unsafe fn near(at: usize) -> Option<*mut u8> {
    let step = 0x1_0000;
    let base = at & !(step - 1);
    (1..0x7000).flat_map(|n| [base.checked_sub(n * step), base.checked_add(n * step)]).flatten()
        .map(|p| unsafe { VirtualAlloc(Some(p as *const c_void), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) } as *mut u8).find(|p| !p.is_null())
}

/// `None`: this function cannot be patched safely, or somebody else already has. Then nothing is changed. `real` gets the original function before the first thread can reach ours.
pub unsafe fn put(at: usize, ours: usize, real: &AtomicUsize) -> Option<Hook> {
    unsafe {
        let head = std::slice::from_raw_parts(at as *const u8, 16);
        let gap = std::slice::from_raw_parts((at - 5) as *const u8, 5);
        // The gap is free, or holds the jump of an older version of this library that has gone to sleep
        if !at.is_multiple_of(2) || !(gap.iter().all(|b| *b == 0xCC || *b == 0x90) || (gap[0] == 0xE9 && head[..2] != [0xEB, 0xF9])) { return None; }
        let n = first(head)?;
        let page = near(at)?;
        let far = |p: *mut u8, to: usize| { std::ptr::copy_nonoverlapping([0xFFu8, 0x25, 0, 0, 0, 0].as_ptr(), p, 6); (p.add(6) as *mut usize).write_unaligned(to); };
        // To ours, and behind it the original: its first instruction, then on with the second
        far(page, ours);
        std::ptr::copy_nonoverlapping(head.as_ptr(), page.add(16), n);
        far(page.add(16 + n), at + n);
        let mut old = PAGE_PROTECTION_FLAGS(0);
        VirtualProtect(page as _, 4096, PAGE_EXECUTE_READ, &mut old).ok()?;
        let way = page as i64 - at as i64; // E9 counts from its own end, which is `at`
        let mut jump = [0xE9u8; 5];
        jump[1..].copy_from_slice(&i32::try_from(way).ok()?.to_le_bytes());
        let first = (at - 5) as *mut u8;
        VirtualProtect(first as _, 8, PAGE_EXECUTE_READWRITE, &mut old).ok()?;
        std::ptr::copy_nonoverlapping(jump.as_ptr(), first, 5);
        real.store(page as usize + 16, SeqCst);
        let was = AtomicU16::from_ptr(at as *mut u16).swap(u16::from_le_bytes([0xEB, 0xF9]), SeqCst);
        let _ = VirtualProtect(first as _, 8, old, &mut old);
        Some(Hook { at, was })
    }
}
impl Hook {
    /// The original comes back. The way there stays in memory for threads that are still on it.
    pub fn off(&self) {
        unsafe {
            let mut old = PAGE_PROTECTION_FLAGS(0);
            if VirtualProtect(self.at as _, 2, PAGE_EXECUTE_READWRITE, &mut old).is_err() { return; }
            AtomicU16::from_ptr(self.at as *mut u16).store(self.was, SeqCst);
            let _ = VirtualProtect(self.at as _, 2, old, &mut old);
        }
    }
    pub fn on(&self) {
        unsafe {
            let mut old = PAGE_PROTECTION_FLAGS(0);
            if VirtualProtect(self.at as _, 2, PAGE_EXECUTE_READWRITE, &mut old).is_err() { return; }
            AtomicU16::from_ptr(self.at as *mut u16).store(u16::from_le_bytes([0xEB, 0xF9]), SeqCst);
            let _ = VirtualProtect(self.at as _, 2, old, &mut old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{Win32::{Foundation::COLORREF, Graphics::Gdi::*, System::LibraryLoader::*}, core::{s, w}};
    static REAL: AtomicUsize = AtomicUsize::new(0);
    extern "system" fn ours(c: u32) -> isize { let f: extern "system" fn(u32) -> isize = unsafe { std::mem::transmute(REAL.load(SeqCst)) }; f(c ^ 0xFFFFFF) }
    /// On a real function of Windows: ours is asked, the original still works through it, and comes back.
    #[test]
    fn there_and_back() {
        unsafe {
            let color = || { let b = CreateSolidBrush(COLORREF(0x112233)); let mut l = LOGBRUSH::default(); GetObjectW(b.into(), size_of::<LOGBRUSH>() as i32, Some(&mut l as *mut _ as _)); let _ = DeleteObject(b.into()); l.lbColor.0 };
            assert_eq!(color(), 0x112233);
            let at = GetProcAddress(GetModuleHandleW(w!("gdi32.dll")).unwrap(), s!("CreateSolidBrush")).unwrap() as usize;
            let h = put(at, ours as *const () as usize, &REAL).expect("begins with an instruction we know");
            assert_eq!(color(), 0xEEDDCC);
            assert!(put(at, 1, &AtomicUsize::new(0)).is_none(), "somebody is there already");
            h.off();
            assert_eq!(color(), 0x112233);
            h.on();
            assert_eq!(color(), 0xEEDDCC);
            h.off();
        }
    }
}
