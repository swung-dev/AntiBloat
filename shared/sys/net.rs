//! The only code of the program that asks something on the internet. HTTPS and GET only, and only hosts that are both on the list here and on that of the caller. What is switched off is not asked, whoever calls.
//! A request carries the name of the program and nothing about the PC or the user: no cookies, no account, no number.
use crate::config::cfg;
use serde::{Deserialize, Serialize};
use std::{fs::OpenOptions, io::{Seek, SeekFrom, Write}, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}};
use windows::{Win32::{Networking::WinHttp::*, Storage::FileSystem::{FILE_SHARE_READ, GetDiskFreeSpaceExW}}, core::{HSTRING, PCWSTR, w}};

/// Host, the switches of which one has to be on, and what it is for. No switch: only after a press, or by a switch its caller looks at.
const MAY: &[(&str, &[&str])] = &[
    // New versions of the program and of Spicetify, and Spicetify itself for hMusic
    ("api.github.com", &[]), ("github.com", &[]),
    // The engine of hBrowser, when somebody opens it
    ("product-details.mozilla.org", &[]), ("download.mozilla.org", &[]),
    // Discord's program for hCord, in the same way
    ("updates.discord.com", &[]), ("stable.dl2.discordapp.net", &[]),
    ("geocoding-api.open-meteo.com", &["weather", "w_weather"]), ("api.open-meteo.com", &["weather", "w_weather"]),
    ("wallhaven.cc", &["wall_web"]), ("th.wallhaven.cc", &["wall_web"]), ("w.wallhaven.cc", &["wall_web"]),
];
/// Where these keep their files, and send us on to
const ON: &[(&str, &[&str])] = &[("github.com", &["release-assets.githubusercontent.com", "objects.githubusercontent.com"]), ("download.mozilla.org", &["download-installer.cdn.mozilla.net"])];
/// So often somebody may send us on
const HOPS: usize = 4;
/// NVIDIA's list of drivers. Not in `MAY`: only `graphics` and `graphics_file` reach these, and only the page about graphics calls those, after its button was pressed.
fn of_nvidia(host: &str) -> bool { matches!(host, "www.nvidia.com" | "gfwsl.geforce.com") || host.strip_suffix(".download.nvidia.com").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) }

/// Host and path, if it may be asked
fn split<'a>(url: &'a str, may: &dyn Fn(&str) -> bool) -> Result<(&'a str, String), String> {
    let rest = url.strip_prefix("https://").ok_or("not https")?;
    let (host, path) = rest.split_once('/').ok_or("no path")?;
    if !may(host) || path.bytes().any(|b| b <= b' ' || b == 127) { return Err("another host".into()); }
    Ok((host, format!("/{}", path.split('#').next().unwrap_or(""))))
}
/// Whether it is switched on
fn wanted(host: &str) -> Result<(), String> {
    let switches = MAY.iter().find(|m| m.0 == host).ok_or("another host")?.1;
    if switches.is_empty() || switches.iter().any(|s| cfg().on(s)) { Ok(()) } else { Err(format!("{host} is switched off in the settings")) }
}
/// The address somebody sends us on to: never without encryption, and never to somebody else
fn onward(first: &str, now: &str, to: &str) -> Result<String, String> {
    let to = if to.starts_with('/') && !to.starts_with("//") { format!("https://{now}{to}") } else { to.to_string() };
    let more = ON.iter().find(|o| o.0 == first).map_or(&[][..], |o| o.1);
    split(&to, &|h| h == first || more.contains(&h) || of_nvidia(first) && of_nvidia(h)).map_err(|_| format!("{first} sends us on to an address that is not known"))?;
    Ok(to)
}

pub fn get(url: &str, hosts: &[&str], most: usize) -> Result<Vec<u8>, String> { fetch(url, hosts, most, &|_, _| {}) }
/// `on` hears how much of how much is there, 0 if nobody says
pub fn fetch(url: &str, hosts: &[&str], most: usize, on: &dyn Fn(usize, usize)) -> Result<Vec<u8>, String> {
    let first = split(url, &|h| hosts.contains(&h))?.0;
    wanted(first)?;
    whole(follow(url, first, "")?, most, on)
}
/// Goes along until somebody has more than another address
fn follow(url: &str, first: &str, more: &str) -> Result<Got, String> {
    if crate::DRY && !allowed() { return Err("not in a test".into()); }
    let mut at = url.to_string();
    for _ in 0..=HOPS {
        let rest = at.strip_prefix("https://").and_then(|r| r.split_once('/')).ok_or("no path")?;
        let got = send(rest.0, 443, &format!("/{}", rest.1), more)?;
        if !matches!(got.code, 301 | 302 | 303 | 307 | 308) { return Ok(got); }
        at = onward(first, rest.0, &got.words(WINHTTP_QUERY_LOCATION).unwrap_or_default())?;
    }
    Err(format!("{first} sends us around in circles"))
}
struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
/// An answer, of which nothing was read yet. The handles close in this order.
struct Got { r: H, _c: H, _s: H, host: String, code: u32 }
/// Messages of WinHTTP are codes to most people. These are the ones that happen.
fn bad(host: &str, e: windows::core::Error) -> String { match e.code().0 as u32 & 0xFFFF { 12002 | 12007 | 12029 | 12030 => format!("{host} cannot be reached. Is there a connection to the internet?"), 12037..=12045 | 12157 | 12169 | 12170 | 12175 => format!("{host} could not prove that it is {host}, so nothing was loaded"), n => format!("{host}: error {n}") } }
/// Any port but 443 is a server of a test on this PC. `more`: lines of the head
fn send(host: &str, port: u16, path: &str, more: &str) -> Result<Got, String> {
    let bad = |e: windows::core::Error| bad(host, e);
    let last = || bad(windows::core::Error::from_thread());
    let safe = port == 443 || !cfg!(test);
    unsafe {
        let s = H(WinHttpOpen(w!("Hyper-Suite"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if s.0.is_null() { return Err(last()); }
        WinHttpSetTimeouts(s.0, 5000, 5000, 10_000, 30_000).map_err(bad)?;
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), port, 0));
        if c.0.is_null() { return Err(last()); }
        let r = H(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }));
        if r.0.is_null() { return Err(last()); }
        // Where it goes next is decided here and not by Windows, and the sign-in of the user is never offered to anybody
        for (what, v) in [(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES), (WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH)] { WinHttpSetOption(Some(r.0), what, Some(&v.to_ne_bytes())).map_err(bad)?; }
        let more: Vec<u16> = more.encode_utf16().collect();
        WinHttpSendRequest(r.0, (!more.is_empty()).then_some(&more[..]), None, 0, 0, 0).map_err(bad)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(bad)?;
        let mut got = Got { r, _c: c, _s: s, host: host.into(), code: 0 };
        got.code = got.number(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
        Ok(got)
    }
}
impl Got {
    fn number(&self, what: u32) -> Option<u32> { let (mut v, mut n) = (0u32, 4u32); unsafe { WinHttpQueryHeaders(self.r.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as _), &mut n, std::ptr::null_mut()) }.is_ok().then_some(v) }
    fn words(&self, what: u32) -> Option<String> { let mut b = vec![0u16; 8 << 10]; let mut n = (b.len() * 2) as u32; unsafe { WinHttpQueryHeaders(self.r.0, what, PCWSTR::null(), Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut()) }.ok().map(|_| String::from_utf16_lossy(&b[..n as usize / 2])) }
    /// 0: that was all, or the line was cut
    fn read(&self, b: &mut [u8]) -> Result<usize, String> { let mut got = 0; unsafe { WinHttpReadData(self.r.0, b.as_mut_ptr() as _, b.len() as u32, &mut got) }.map_err(|e| bad(&self.host, e))?; Ok(got as usize) }
    fn refused(&self) -> String { match self.code { 403 | 429 => format!("{} wants no more questions for now. Try again later", self.host), n => format!("{} answered {n}", self.host) } }
}
fn whole(got: Got, most: usize, on: &dyn Fn(usize, usize)) -> Result<Vec<u8>, String> {
    if got.code != 200 { return Err(got.refused()); }
    let long = got.number(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as usize;
    if long > most { return Err("more than expected".into()); }
    let mut out = Vec::with_capacity(long);
    let mut b = vec![0u8; 64 << 10];
    loop {
        let n = got.read(&mut b)?;
        if n == 0 { break; }
        if out.len() + n > most { return Err("more than expected".into()); }
        out.extend_from_slice(&b[..n]);
        on(out.len(), long);
    }
    // The line was cut
    if long > 0 && out.len() < long { return Err(format!("{}: only a part of it arrived", got.host)); }
    Ok(out)
}

/// A small answer of NVIDIA, see `of_nvidia`
pub fn graphics(url: &str, most: usize) -> Result<Vec<u8>, String> { let first = split(url, &of_nvidia)?.0; whole(follow(url, first, "")?, most, &|_, _| {}) }
/// Why a large file is not there
#[derive(Debug, PartialEq)]
pub enum Stop { /** Nothing is left of it */ Cancelled, /** The line was cut, and the next try goes on from here */ Cut(String), /** Nothing is left of it */ Failed(String) }
/// What the part on the disk belongs to
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Mark { url: String, size: u64, /** ETag, or else Last-Modified */ is: String }
fn beside(to: &Path, end: &str) -> PathBuf { let mut n = to.file_name().unwrap_or_default().to_os_string(); n.push(end); to.with_file_name(n) }
/// How much of a file is there from an earlier try
pub fn part(to: &Path) -> u64 { if beside(to, ".json").is_file() { beside(to, ".part").metadata().map_or(0, |m| m.len()) } else { 0 } }
/// Takes away the file and what belongs to it
pub fn forget(to: &Path) { for p in [beside(to, ".json"), beside(to, ".part"), to.to_path_buf()] { let _ = std::fs::remove_file(p); } }
/// Loads a driver of NVIDIA straight to the disk. `most`: bytes. `spare`: what has to stay free. `on` hears how much of how much is there, and `false` cancels.
pub fn graphics_file(url: &str, to: &Path, most: u64, spare: u64, on: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Stop> {
    let first = split(url, &of_nvidia).map_err(Stop::Failed)?.0;
    load(url, to, most, spare, on, &|more| follow(url, first, more))
}
fn load(url: &str, to: &Path, most: u64, spare: u64, on: &mut dyn FnMut(u64, u64) -> bool, ask: &dyn Fn(&str) -> Result<Got, String>) -> Result<(), Stop> {
    let (file, note) = (beside(to, ".part"), beside(to, ".json"));
    let fail = |e: String| { forget(to); Stop::Failed(e) };
    let old: Option<Mark> = std::fs::read(&note).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(|m: &Mark| m.url == url && !m.is.is_empty() && !m.is.contains(['\r', '\n']));
    let have = file.metadata().map_or(0, |m| m.len());
    let old = old.filter(|m| have > 0 && have < m.size);
    // If it is another file by now, the server sends all of it
    let got = match &old { Some(m) => ask(&format!("Range: bytes={have}-\r\nIf-Range: {}\r\n", m.is)), None => ask("") }.map_err(|e| if old.is_some() { Stop::Cut(e) } else { fail(e) })?;
    let is = got.words(WINHTTP_QUERY_ETAG).filter(|e| !e.is_empty() && !e.starts_with("W/")).or_else(|| got.words(WINHTTP_QUERY_LAST_MODIFIED)).unwrap_or_default();
    let long = got.number(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64;
    let from = match (got.code, &old) {
        (200, _) => 0,
        // Exactly the rest of the same file
        (206, Some(m)) if m.is == is && got.words(WINHTTP_QUERY_CONTENT_RANGE).is_some_and(|r| r == format!("bytes {have}-{}/{}", m.size - 1, m.size)) && long == m.size - have => have,
        (206, _) => return Err(fail(format!("{} answered with another part than the one that was asked for", got.host))),
        _ => return Err(fail(got.refused())),
    };
    let size = from + long;
    if long == 0 { return Err(fail(format!("{} does not say how large the file is", got.host))); }
    if size > most { return Err(fail("The file is larger than announced, so it was not loaded".into())); }
    let dir = to.parent().unwrap_or(Path::new(""));
    let mut free = 0;
    if unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None) }.is_err() || free < long + spare { return Err(fail(format!("There is not enough free space. {:.0} GB are needed, and {:.1} GB are free", ((long + spare) as f64 / 1e9).ceil(), free as f64 / 1e9))); }
    let disk = |e: std::io::Error| format!("The file could not be written. Windows says: {e}");
    if from == 0 { forget(to); std::fs::write(&note, serde_json::to_vec(&Mark { url: url.into(), size, is }).unwrap_or_default()).map_err(|e| fail(disk(e)))?; }
    // Nobody else writes into it meanwhile
    let mut f = OpenOptions::new().write(true).create_new(from == 0).share_mode(FILE_SHARE_READ.0).open(&file).map_err(|e| fail(disk(e)))?;
    if let Err(e) = f.seek(SeekFrom::Start(from)) { drop(f); return Err(fail(disk(e))); }
    let (mut b, mut at) = (vec![0u8; 256 << 10], from);
    loop {
        if !on(at, size) { drop(f); forget(to); return Err(Stop::Cancelled); }
        let n = got.read(&mut b).map_err(Stop::Cut)?;
        if n == 0 { break; }
        if at + n as u64 > size { drop(f); return Err(fail("More arrived than was announced, so it was thrown away".into())); }
        if let Err(e) = f.write_all(&b[..n]) { drop(f); return Err(fail(disk(e))); }
        at += n as u64;
    }
    if at < size { return Err(Stop::Cut(format!("The connection to {} broke off", got.host))); }
    let r = f.sync_all();
    drop(f);
    r.and_then(|()| std::fs::rename(&file, to)).map_err(|e| fail(disk(e)))?;
    let _ = std::fs::remove_file(note);
    Ok(())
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
mod tests {
    use super::*;
    use crate::config;
    #[test]
    fn only_where_it_may() {
        for bad in ["http://github.com/x", "https://example.com/x", "file:///c:/x", "https://github.com", "https://github.com.example.com/x", "https://github.com@example.com/x", "https://github.com:444/x", "https://github.com/x y", "https://github.com/x\r\nCookie: a", "HTTPS://github.com/x"] { let e = get(bad, &["github.com"], 10).unwrap_err(); assert_ne!(e, "not in a test", "{bad}"); }
        assert_eq!(get("https://github.com/x", &["github.com"], 10).unwrap_err(), "not in a test");
        // A caller cannot add a host of its own
        assert_ne!(get("https://example.com/x", &["example.com"], 10).unwrap_err(), "not in a test");
    }
    /// The switch decides, not the one who calls
    #[test]
    fn switched_off_is_not_asked() {
        for (host, key) in [("wallhaven.cc", "wall_web"), ("w.wallhaven.cc", "wall_web"), ("api.open-meteo.com", "weather"), ("geocoding-api.open-meteo.com", "w_weather")] {
            let ask = || get(&format!("https://{host}/x"), &[host], 10).unwrap_err();
            assert!(ask().ends_with("switched off in the settings"), "{host}");
            config::set_for_test(key, "on");
            assert_eq!(ask(), "not in a test", "{host}");
            config::set_for_test(key, "off");
        }
        for (_, keys) in MAY { for k in *keys { assert!(config::option(k).is_some_and(|o| o.normal == "off"), "{k}"); } }
    }
    #[test]
    fn nobody_sends_us_to_somebody_else() {
        let to = |t: &str| onward("github.com", "github.com", t);
        for t in ["https://release-assets.githubusercontent.com/a?b=c", "https://objects.githubusercontent.com/a", "https://github.com/b"] { assert_eq!(to(t).as_deref(), Ok(t)); }
        assert_eq!(onward("download.mozilla.org", "download-installer.cdn.mozilla.net", "/pub/a.exe").as_deref(), Ok("https://download-installer.cdn.mozilla.net/pub/a.exe"));
        for t in ["http://github.com/a", "https://evil.example/a", "//evil.example/a", "https://github.com.evil.example/a", "https://api.github.com/a", "ftp://github.com/a", "", "a.zip", "https://github.com/a b"] { assert!(to(t).is_err(), "{t}"); }
        assert!(onward("wallhaven.cc", "wallhaven.cc", "https://github.com/a").is_err());
        let to = |t: &str| onward("us.download.nvidia.com", "us.download.nvidia.com", t);
        for t in ["https://international.download.nvidia.com/a.exe", "/b.exe", "https://www.nvidia.com/a"] { assert!(to(t).is_ok(), "{t}"); }
        for t in ["https://evil.example/a.exe", "http://us.download.nvidia.com/a.exe", "https://github.com/a", "https://xdownload.nvidia.com/a"] { assert!(to(t).is_err(), "{t}"); }
        assert!(onward("github.com", "github.com", "https://us.download.nvidia.com/a").is_err());
    }
    /// The hosts of NVIDIA are there for the page about graphics and for nobody else
    #[test]
    fn nvidia_is_only_asked_for_drivers() {
        for h in ["www.nvidia.com", "gfwsl.geforce.com", "us.download.nvidia.com", "de-1.download.nvidia.com"] { assert!(of_nvidia(h), "{h}"); assert_ne!(get(&format!("https://{h}/x"), &[h], 10).unwrap_err(), "not in a test", "{h}"); assert_eq!(graphics(&format!("https://{h}/x"), 10).unwrap_err(), "not in a test"); }
        for h in ["nvidia.com", "xdownload.nvidia.com", ".download.nvidia.com", "download.nvidia.com", "evildownload.nvidia.com.example", "us.download.nvidia.com.example", "a.b.download.nvidia.com", "us.download.nvidia.com:444", "x@us.download.nvidia.com", "images.nvidia.com", "github.com"] { assert!(!of_nvidia(h), "{h}"); assert_ne!(graphics(&format!("https://{h}/x"), 10).unwrap_err(), "not in a test", "{h}"); }
        assert_ne!(graphics("http://www.nvidia.com/x", 10).unwrap_err(), "not in a test");
        let mut todo: Vec<PathBuf> = ["src", "shared", "tools"].iter().map(Into::into).collect();
        while let Some(d) = todo.pop() { for p in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()) {
            if p.is_dir() { todo.push(p); continue; }
            if p.ends_with("sys/net.rs") || p.ends_with("sys/driver.rs") { continue; }
            assert!(!std::fs::read_to_string(&p).unwrap_or_default().contains(concat!("net::", "graphics")), "{} asks NVIDIA", p.display());
        } }
    }

    /// A server on this PC. It gives these answers one after the other and closes the line after each. Gives its port, and what it was asked.
    fn server(answers: Vec<(&'static str, Vec<u8>)>) -> (u16, std::thread::JoinHandle<Vec<String>>) {
        use std::io::Read;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        (l.local_addr().unwrap().port(), std::thread::spawn(move || answers.into_iter().map(|(head, body)| {
            let (mut s, _) = l.accept().unwrap();
            let (mut ask, mut b) = (String::new(), [0u8; 4096]);
            while !ask.contains("\r\n\r\n") { let n = s.read(&mut b).unwrap(); assert!(n > 0); ask += &String::from_utf8_lossy(&b[..n]); }
            s.write_all(format!("{}\r\nConnection: close\r\n\r\n", head.replace('\n', "\r\n")).as_bytes()).unwrap();
            let _ = s.write_all(&body);
            ask
        }).collect()))
    }
    #[test]
    fn a_large_file_goes_on_where_it_broke_off() {
        let d = std::env::temp_dir().join(format!("hyper-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (to, body) = (d.join("a.exe"), (0..900_000u32).map(|n| (n * 7 % 251) as u8).collect::<Vec<u8>>());
        let left = || std::fs::read_dir(&d).unwrap().count();
        const NEW: &str = "HTTP/1.1 200 OK\nETag: \"one\"\nContent-Length: 900000";
        const REST: &str = "HTTP/1.1 206 Partial Content\nETag: \"one\"\nContent-Range: bytes 400000-899999/900000\nContent-Length: 500000";
        let go = |url: &str, answers: Vec<(&'static str, Vec<u8>)>, most: u64, spare: u64, stop: u64| { let (port, s) = server(answers); let r = load(url, &to, most, spare, &mut |at, _| at < stop, &|more| send("127.0.0.1", port, "/a", more)); (r, s.join().unwrap()) };
        let cut = |r: &Result<(), Stop>| matches!(r, Err(Stop::Cut(_)));
        let all = u64::MAX;
        // Cut off, and then the rest of it
        let (r, asked) = go("u", vec![(NEW, body[..400_000].to_vec())], 1_000_000, 0, all);
        assert!(cut(&r) && !to.exists() && part(&to) == 400_000 && !asked[0].contains("Range"), "{r:?}");
        let (r, asked) = go("u", vec![(REST, body[400_000..].to_vec())], 1_000_000, 0, all);
        assert!(r == Ok(()) && asked[0].contains("Range: bytes=400000-\r\n") && asked[0].contains("If-Range: \"one\"\r\n"), "{r:?} {asked:?}");
        assert!(std::fs::read(&to).unwrap() == body && left() == 1 && part(&to) == 0);
        // Another file by now: the server sends all of it, and nothing of the old part stays
        let begin = || { forget(&to); assert!(cut(&go("u", vec![(NEW, body[..400_000].to_vec())], 1_000_000, 0, all).0)); };
        begin();
        let r = go("u", vec![("HTTP/1.1 200 OK\nETag: \"two\"\nContent-Length: 5", b"other".to_vec())], 1_000_000, 0, all).0;
        assert!(r == Ok(()) && std::fs::read(&to).unwrap() == b"other");
        // A server that says it goes on, but with another file, another size or from another place
        for head in ["HTTP/1.1 206 Partial Content\nETag: \"two\"\nContent-Range: bytes 400000-899999/900000\nContent-Length: 500000", "HTTP/1.1 206 Partial Content\nETag: \"one\"\nContent-Range: bytes 400000-899999/900001\nContent-Length: 500000", "HTTP/1.1 206 Partial Content\nETag: \"one\"\nContent-Range: bytes 0-499999/900000\nContent-Length: 500000"] { begin(); let r = go("u", vec![(head, body[400_000..].to_vec())], 1_000_000, 0, all).0; assert!(matches!(r, Err(Stop::Failed(_))) && left() == 0, "{r:?}"); }
        // The part belongs to another address
        begin();
        let (r, asked) = go("v", vec![(NEW, body.clone())], 1_000_000, 0, all);
        assert!(r == Ok(()) && !asked[0].contains("Range"));
        // Cancelled, larger than announced, without a size, no room, refused, sent away: nothing is left
        forget(&to);
        assert_eq!((go("u", vec![(NEW, body.clone())], 1_000_000, 0, 300_000).0, left()), (Err(Stop::Cancelled), 0));
        for (head, most, spare) in [(NEW, 899_999, 0), ("HTTP/1.1 200 OK\nETag: \"one\"", 1_000_000, 0), (NEW, 1_000_000, 1 << 60), ("HTTP/1.1 404 Not Found\nContent-Length: 0", 1_000_000, 0), ("HTTP/1.1 302 Found\nLocation: https://evil.example/a\nContent-Length: 0", 1_000_000, 0)] { let r = go("u", vec![(head, body.clone())], most, spare, all).0; assert!(matches!(r, Err(Stop::Failed(_))) && left() == 0, "{head}: {r:?}"); }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
