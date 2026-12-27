//! What Spotify tells beyond what Windows passes on: whether a song is liked, what comes next, and the words. An extension for Spicetify inside of Spotify connects to this PC only, with a key that stands in the extension.
use super::web;
use crate::ui::win;
use serde_json::{Value, json};
use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, time::Duration};
use windows::Win32::Foundation::HWND;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Track { pub uri: String, pub uid: String, pub title: String, pub by: String }
#[derive(Clone, Default, Debug)]
pub struct Link { pub on: bool, /** Spotify has drawn its window: the changes have not broken it. */ pub shown: bool, pub uri: String, pub liked: Option<bool>, /** Of Spotify's own slider, and whether it is muted. */ pub volume: Option<(f32, bool)>, pub next: Vec<Track>, /** For which song, and its lines with the second in which each begins. Without seconds they are all below nothing. */ pub words: Option<(String, Vec<(f64, String)>)> }
static NOW: Mutex<Option<Link>> = Mutex::new(None);
static OUT: Mutex<Option<TcpStream>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);
static WORDS: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
static ALWAYS: AtomicBool = AtomicBool::new(false);

pub fn now() -> Link { NOW.lock().ok().and_then(|n| n.clone()).unwrap_or_default() }
type Place = Mutex<Option<Link>>;
fn change(at: &Place, f: impl FnOnce(&mut Link)) { if let Ok(mut n) = at.lock() { f(n.get_or_insert_with(Link::default)); } }
/// Port and key, made once. The key keeps other pages and programs from taking the place of Spotify.
pub fn door() -> (u16, String) {
    let c = crate::config::cfg();
    if let Some(d) = &c.spotify { return d.clone(); }
    let r = web::chance::<18>();
    let d = (40000 + u16::from_le_bytes([r[0], r[1]]) % 9000, web::hex(&r[2..]));
    crate::config::change(|c| c.spotify = Some(d.clone()));
    d
}
/// Waits for Spotify. Sleeps until it comes. `message` whenever something is different.
pub fn begin(hub: HWND, message: u32, (port, key): (u16, String)) {
    if RUNS.swap(true, SeqCst) { return; }
    let h = hub.0 as isize;
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
        super::spicetify::renew();
        let Ok(l) = TcpListener::bind(("127.0.0.1", port)) else { RUNS.store(false, SeqCst); return crate::log("the door for Spotify is taken") };
        for s in l.incoming().flatten() { talk(s, &key, &NOW, &|| win::post(HWND(h as _), message, 0, 0)); }
    });
}
fn talk(mut s: TcpStream, key: &str, at: &Place, tell: &dyn Fn()) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    if greet(&mut s, key).is_none() { let _ = s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); return; }
    let _ = s.set_read_timeout(None);
    let _ = s.set_nodelay(true);
    if let (Ok(mut o), Ok(c)) = (OUT.lock(), s.try_clone()) { *o = Some(c); }
    change(at, |l| *l = Link { on: true, ..Default::default() });
    say(json!({ "do": "words", "on": WORDS.load(SeqCst) }));
    while let Some(t) = hear(&mut s) { if let Ok(v) = serde_json::from_str::<Value>(&t) { change(at, |l| take(l, &v)); tell(); } }
    if let Ok(mut o) = OUT.lock() { *o = None; }
    change(at, |l| *l = Link::default());
    tell();
}
/// The first words of a web socket. `None`: it is not Spotify.
fn greet(s: &mut TcpStream, key: &str) -> Option<()> {
    let (mut b, mut one) = (vec![], [0u8; 512]);
    while !b.windows(4).any(|w| w == b"\r\n\r\n") { let n = s.read(&mut one).ok()?; if n == 0 || b.len() > 16 << 10 { return None; } b.extend_from_slice(&one[..n]); }
    let answer = answer(&String::from_utf8_lossy(&b), key)?;
    s.write_all(answer.as_bytes()).ok()
}
fn answer(t: &str, key: &str) -> Option<String> {
    let mut l = t.split("\r\n");
    if l.next()? != format!("GET /{key} HTTP/1.1") { return None; }
    let head = |k: &str| t.split("\r\n").skip(1).filter_map(|l| l.split_once(':')).find(|l| l.0.eq_ignore_ascii_case(k)).map(|l| l.1.trim().to_string());
    // A browser cannot lie about which page a connection comes from
    let from = head("Origin")?;
    if !from.strip_prefix("https://").is_some_and(|h| h == "spotify.com" || h.ends_with(".spotify.com")) { return None; }
    let k = head("Sec-WebSocket-Key")?;
    Some(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", web::base64(&web::sha1(format!("{k}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()))))
}
/// One whole message, whatever number of pieces it came in. `None`: it is over.
fn hear(s: &mut impl Read) -> Option<String> {
    let mut all: Vec<u8> = vec![];
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).ok()?;
        let long = match h[1] & 127 { 126 => { let mut b = [0u8; 2]; s.read_exact(&mut b).ok()?; u16::from_be_bytes(b) as usize } 127 => { let mut b = [0u8; 8]; s.read_exact(&mut b).ok()?; u64::from_be_bytes(b) as usize } n => n as usize };
        // Whoever comes from a browser has to mask what it sends
        if long + all.len() > 2 << 20 || h[1] & 128 == 0 { return None; }
        let (mut mask, mut b) = ([0u8; 4], vec![0u8; long]);
        s.read_exact(&mut mask).ok()?;
        s.read_exact(&mut b).ok()?;
        for (n, v) in b.iter_mut().enumerate() { *v ^= mask[n % 4]; }
        match h[0] & 15 { 0..=2 => { all.extend(b); if h[0] & 128 != 0 { return String::from_utf8(all).ok(); } } 8 => return None, _ => {} }
    }
}
fn frame(t: &str) -> Vec<u8> {
    let mut f = vec![0x81];
    match t.len() { n if n < 126 => f.push(n as u8), n if n < 1 << 16 => { f.push(126); f.extend((n as u16).to_be_bytes()); } n => { f.push(127); f.extend((n as u64).to_be_bytes()); } }
    f.extend(t.as_bytes());
    f
}
fn take(l: &mut Link, v: &Value) {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").chars().take(300).collect::<String>();
    match v["t"].as_str() {
        Some("hello") => l.shown = v["shown"].as_bool().unwrap_or(false),
        Some("song") => { l.uri = s(v, "uri"); l.liked = v["liked"].as_bool(); l.next = v["next"].as_array().into_iter().flatten().take(50).map(|t| Track { uri: s(t, "uri"), uid: s(t, "uid"), title: s(t, "title"), by: s(t, "by") }).collect(); }
        Some("volume") => l.volume = v["at"].as_f64().map(|a| (a.clamp(0.0, 1.0) as f32, v["mute"].as_bool().unwrap_or(false))),
        Some("words") => l.words = Some((s(v, "uri"), v["lines"].as_array().into_iter().flatten().take(1000).map(|x| (x[0].as_f64().unwrap_or(-1.0) / 1000.0, x[1].as_str().unwrap_or("").chars().take(300).collect())).collect())),
        _ => {}
    }
}
fn say(v: Value) { if let Ok(mut o) = OUT.lock() && let Some(s) = o.as_mut() && s.write_all(&frame(&v.to_string())).is_err() { *o = None; } }

pub fn like() { change(&NOW, |l| l.liked = l.liked.map(|v| !v)); say(json!({ "do": "like" })); }
/// Noted at once: the answer of Spotify comes a moment later.
pub fn volume(to: f32) { let to = to.clamp(0.0, 1.0); change(&NOW, |l| l.volume = Some((to, false))); say(json!({ "do": "volume", "at": to })); }
pub fn mute(on: bool) { change(&NOW, |l| l.volume = l.volume.map(|v| (v.0, on))); say(json!({ "do": "mute", "on": on })); }
/// Goes on where it was.
pub fn play() { say(json!({ "do": "play" })); }
/// A song from further down the list. `n`: how many stand before it.
pub fn jump(t: &Track, n: usize) { say(json!({ "do": "jump", "uri": t.uri, "uid": t.uid, "n": n })); }
/// The words are only fetched while somebody reads them.
pub fn words(on: bool) { ASKED.store(on, SeqCst); let on = on || ALWAYS.load(SeqCst); if WORDS.swap(on, SeqCst) != on { say(json!({ "do": "words", "on": on })); } }
/// The bar or the wallpaper shows them, whatever the panel does.
pub fn always(on: bool) { ALWAYS.store(on, SeqCst); words(ASKED.load(SeqCst)); }
/// The line that is being sung.
pub fn line_at(l: &[(f64, String)], at: f64) -> Option<usize> { if l.iter().all(|x| x.0 <= 0.0) { None } else { l.iter().rposition(|x| x.0 <= at + 0.15) } }
/// The extension with the port and the key of this PC in it.
pub fn extension() -> String { let (port, key) = door(); include_str!("../../assets/antibloat.js").replace("__PORT__", &port.to_string()).replace("__KEY__", &key) }

#[cfg(test)]
pub fn set_for_test(l: Link) { change(&NOW, |n| *n = l); }
#[cfg(test)]
mod tests {
    use super::*;
    fn masked(t: &[u8], first: u8) -> Vec<u8> { let mut f = vec![first]; if t.len() < 126 { f.push(128 | t.len() as u8); } else { f.push(128 | 126); f.extend((t.len() as u16).to_be_bytes()); } let m = [7u8, 1, 200, 33]; f.extend(m); f.extend(t.iter().enumerate().map(|(n, v)| v ^ m[n % 4])); f }
    #[test]
    fn only_spotify_gets_in() {
        let ask = |path: &str, origin: &str| answer(&format!("GET /{path} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"), "key");
        assert!(ask("key", "https://xpui.app.spotify.com").unwrap().contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        for (p, o) in [("wrong", "https://xpui.app.spotify.com"), ("key", "https://evil.com"), ("key", "https://spotify.com.evil.com"), ("key", "https://evilspotify.com"), ("key", "http://xpui.app.spotify.com"), ("key", "null")] { assert!(ask(p, o).is_none(), "{p} {o}"); }
        assert!(answer("GET /key HTTP/1.1\r\nSec-WebSocket-Key: x\r\n\r\n", "key").is_none());
    }
    #[test]
    fn a_whole_talk() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = l.local_addr().unwrap();
        // Not where the others look, because their tests run at the same time
        static HERE: Place = Mutex::new(None);
        let now = || HERE.lock().unwrap().clone().unwrap_or_default();
        let t = std::thread::spawn(move || talk(l.accept().unwrap().0, "k", &HERE, &|| {}));
        let mut c = TcpStream::connect(to).unwrap();
        c.write_all(b"GET /k HTTP/1.1\r\nOrigin: https://xpui.app.spotify.com\r\nSec-WebSocket-Key: a\r\n\r\n").unwrap();
        let mut b = [0u8; 400];
        assert!(c.read(&mut b).unwrap() > 0 && b.starts_with(b"HTTP/1.1 101"));
        let song = json!({ "t": "song", "uri": "spotify:track:1", "liked": true, "next": [{ "uri": "u", "uid": "i", "title": "Next — 👍", "by": "Somebody" }] }).to_string();
        // In two pieces, with a question in between whether anybody is there
        let (a, z) = song.as_bytes().split_at(30);
        for f in [masked(br#"{"t":"hello","shown":true}"#, 0x81), masked(a, 0x01), masked(b"", 0x89), masked(z, 0x80), masked(br#"{"t":"volume","at":0.4,"mute":false}"#, 0x81), masked(br#"{"t":"words","uri":"spotify:track:1","lines":[[0,"One"],[4200,"Two"]]}"#, 0x81)] { c.write_all(&f).unwrap(); }
        for _ in 0..100 { if now().words.is_some() { break; } std::thread::sleep(Duration::from_millis(10)); }
        let n = now();
        assert!(n.on && n.shown && n.liked == Some(true) && n.next[0].title == "Next — 👍" && n.volume == Some((0.4, false)), "{n:?}");
        let w = n.words.unwrap().1;
        assert_eq!([line_at(&w, 0.0), line_at(&w, 4.1), line_at(&w, 99.0), line_at(&[(-0.001, "x".into())], 5.0)], [Some(0), Some(1), Some(1), None]);
        c.write_all(&masked(b"", 0x88)).unwrap();
        t.join().unwrap();
        assert!(!now().on);
        assert_eq!(frame(&"x".repeat(200))[..4], [0x81, 126, 0, 200]);
    }
}
