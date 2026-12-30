//! HTTPS GET with a host whitelist. Sends no identifying headers.
use windows::{Win32::Networking::WinHttp::*, core::{HSTRING, PCWSTR, w}};

pub fn get(url: &str, hosts: &[&str], most: usize) -> Result<Vec<u8>, String> { fetch(url, hosts, most, &|_, _| {}) }
/// `on` hears how much of how much is there, 0 if nobody says
pub fn fetch(url: &str, hosts: &[&str], most: usize, on: &dyn Fn(usize, usize)) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("not https")?;
    let (host, path) = rest.split_once('/').ok_or("no path")?;
    if !hosts.contains(&host) { return Err("another host".into()); }
    if crate::DRY && !allowed() { return Err("not in a test".into()); }
    struct H(*mut core::ffi::c_void);
    impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
    let bad = |s: &str| format!("{s}: {}", windows::core::Error::from_thread().message());
    unsafe {
        let s = H(WinHttpOpen(w!("AntiBloat"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if s.0.is_null() { return Err(bad("open")); }
        let _ = WinHttpSetTimeouts(s.0, 5000, 5000, 10_000, 30_000);
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), 443, 0));
        if c.0.is_null() { return Err(bad("connect")); }
        let r = H(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if r.0.is_null() { return Err(bad("ask")); }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(|e| e.message())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|e| e.message())?;
        let (mut code, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut());
        if code != 200 { return Err(format!("{host} answered {code}")); }
        let (mut long, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut long as *mut _ as _), &mut n, std::ptr::null_mut());
        let mut out = vec![];
        loop {
            let (mut b, mut got) = ([0u8; 16 << 10], 0u32);
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut got).map_err(|e| e.message())?;
            if got == 0 { return Ok(out); }
            out.extend(&b[..got as usize]);
            on(out.len(), long as usize);
            if out.len() > most { return Err("more than expected".into()); }
        }
    }
}
/// For ignored tests that talk to real servers
#[cfg(test)]
pub static REAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn allowed() -> bool {
    #[cfg(test)]
    { REAL.load(std::sync::atomic::Ordering::SeqCst) }
    #[cfg(not(test))]
    true
}
#[cfg(test)]
mod tests { #[test] fn only_where_it_may() { for bad in ["http://github.com/x", "https://example.com/x", "file:///c:/x", "https://github.com", "https://github.com.example.com/x", "https://github.com@example.com/x"] { let e = super::get(bad, &["github.com"], 10).unwrap_err(); assert_ne!(e, "not in a test", "{bad}"); } assert_eq!(super::get("https://github.com/x", &["github.com"], 10).unwrap_err(), "not in a test"); } }
