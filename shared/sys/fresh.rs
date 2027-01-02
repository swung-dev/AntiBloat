//! Looks for a new version. One question to GitHub, and only if the switch for it is on or somebody has pressed the button. Nothing is loaded or installed: the page of the new version opens in the browser of the user, and the rest is up to them.
use super::net;

#[derive(Clone, Debug, PartialEq)]
pub struct News { pub version: String }
const WHERE: &str = "https://api.github.com/repos/swung-dev/Hyper-Suite/releases/latest";
/// 1.10.0 is newer than 1.9.3
pub fn newer(a: &str, b: &str) -> bool { let p = |s: &str| s.trim_start_matches('v').split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(); p(a) > p(b) }
/// Three numbers and nothing else, because it becomes a part of an address
fn read(t: &[u8]) -> Option<News> {
    let v: serde_json::Value = serde_json::from_slice(t).ok()?;
    let version = v["tag_name"].as_str()?.strip_prefix('v')?;
    (version.split('.').count() == 3 && version.split('.').all(|n| (1..6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))).then(|| News { version: version.into() })
}
/// `None`: up to date
pub fn look() -> Result<Option<News>, String> {
    if crate::DRY { return Err("not in a test".into()); }
    let n = read(&net::get(WHERE, &["api.github.com"], 1 << 20)?).ok_or("GitHub said something else than expected")?;
    Ok(newer(&n.version, env!("CARGO_PKG_VERSION")).then_some(n))
}
pub fn sha256(b: &[u8]) -> String { use windows::Win32::Security::Cryptography::*; let mut o = [0u8; 32]; unsafe { let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o); } super::web::hex(&o) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_answers() {
        for (a, b, r) in [("1.10.0", "1.9.3", true), ("v1.9.0", "1.9.0", false), ("1.9.0", "1.9.1", false), ("2.0", "1.99.99", true), ("x", "1.0.0", false)] { assert_eq!(newer(a, b), r, "{a} {b}"); }
        let of = |tag: &str| read(format!(r#"{{"tag_name":"{tag}","assets":[]}}"#).as_bytes());
        assert_eq!(of("v9.10.9"), Some(News { version: "9.10.9".into() }));
        for bad in ["", "9.9.9", "v9.9", "v9.9.", "v9.9.9.9", "v9.9.9/../../x", "v9.9.9999999", "v9.9.9 ", "v1.0.0-beta", "vv1.0.0"] { assert_eq!(of(bad), None, "{bad}"); }
        for bad in ["", "{}", "[]", "<html>"] { assert_eq!(read(bad.as_bytes()), None, "{bad}"); }
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
