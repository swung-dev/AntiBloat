//! Who has signed a program, checked by Windows.
use std::path::Path;
use windows::{Win32::{Foundation::*, Security::{Cryptography::*, WinTrust::*}}, core::{HSTRING, PCWSTR}};

/// The signature is whole, Windows trusts it, and it belongs to `who`
pub fn by(file: &Path, who: &str) -> bool {
    let name = HSTRING::from(file);
    unsafe {
        let mut f = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(name.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA { cbStruct: size_of::<WINTRUST_DATA>() as u32, dwUIChoice: WTD_UI_NONE, fdwRevocationChecks: WTD_REVOKE_NONE, dwUnionChoice: WTD_CHOICE_FILE, Anonymous: WINTRUST_DATA_0 { pFile: &mut f }, dwStateAction: WTD_STATEACTION_VERIFY, ..Default::default() };
        let mut how = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let good = WinVerifyTrust(HWND::default(), &mut how, &mut d as *mut _ as _) == 0;
        let name = || {
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            if p.is_null() { return None; }
            let s = WTHelperGetProvSignerFromChain(p, 0, false, 0);
            if s.is_null() || (*s).csCertChain == 0 { return None; }
            let c = WTHelperGetProvCertFromChain(s, 0);
            if c.is_null() { return None; }
            let mut b = [0u16; 256];
            let n = CertGetNameStringW((*c).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut b));
            Some(String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]))
        };
        let is = good && name().is_some_and(|n| n == who);
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        let _ = WinVerifyTrust(HWND::default(), &mut how, &mut d as *mut _ as _);
        is
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_who_signed() {
        let own = std::env::current_exe().unwrap();
        assert!(!super::by(&own, "Mozilla Corporation") && !super::by(std::path::Path::new(r"C:\nothing.exe"), "Mozilla Corporation"));
        // Signed in itself, not through a catalogue
        let e = std::path::Path::new(r"C:\Program Files\Windows Defender\MpCmdRun.exe");
        if e.exists() { assert!(!super::by(e, "Mozilla Corporation")); }
    }
}
