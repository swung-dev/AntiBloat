//! What the door for Spotify needs: a checksum, chance and two ways to write bytes. All of it by Windows itself.
use windows::Win32::Security::Cryptography::*;

pub fn sha1(b: &[u8]) -> [u8; 20] { let mut o = [0; 20]; unsafe { let _ = BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, b, &mut o); } o }
pub fn chance<const N: usize>() -> [u8; N] { let mut b = [0; N]; let r = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }; assert!(r.is_ok(), "no random numbers"); b }
pub fn hex(b: &[u8]) -> String { b.iter().map(|v| format!("{v:02x}")).collect() }
pub fn base64(b: &[u8]) -> String {
    let set = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { if i <= c.len() { s.push(set[(n >> (18 - 6 * i) & 63) as usize] as char); } else { s.push('='); } }
    }
    s
}

/// The way back. `None`: there is something in it that does not belong there.
pub fn from_base64(s: &str) -> Option<Vec<u8>> {
    let (mut n, mut bits, mut out) = (0u32, 0, vec![]);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        (n, bits) = (n << 6 | v as u32, bits + 6);
        if bits >= 8 { bits -= 8; out.push((n >> bits) as u8); n &= (1 << bits) - 1; }
    }
    (n == 0 && bits < 6).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_answers() {
        // From RFC 6455
        assert_eq!(base64(&sha1(b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11")), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v")] { assert_eq!(base64(a.as_bytes()), b); assert_eq!(from_base64(b).unwrap(), a.as_bytes()); }
        assert_ne!(chance::<16>(), chance::<16>());
    }
}
