//! The browsers on this PC, and what they do when they are managed by policies.
//! Chrome, Edge and Firefox switch secure DNS off as soon as they find any policy that says nothing about it. So the choice of the user is written down as a policy as well. Brave leaves it alone.
use super::{reach, steps::{How, Was, Whom, text}};
use crate::sys::{procs, reg::{self, Raw, Root}};
use std::path::{Path, PathBuf};

pub struct Browser { /** Also the beginning of its entries */ pub id: &'static str, pub name: &'static str, pub exe: &'static str, /** Part of its path, others have the same file name */ mark: &'static str, policies: &'static str, /** Below the folder of the user */ data: &'static str }
pub const ALL: [Browser; 4] = [
    Browser { id: "edge", name: "Edge", exe: "msedge.exe", mark: r"\microsoft\edge\", policies: r"SOFTWARE\Policies\Microsoft\Edge", data: r"AppData\Local\Microsoft\Edge\User Data" },
    Browser { id: "chrome", name: "Chrome", exe: "chrome.exe", mark: r"\google\chrome\", policies: r"SOFTWARE\Policies\Google\Chrome", data: r"AppData\Local\Google\Chrome\User Data" },
    Browser { id: "brave", name: "Brave", exe: "brave.exe", mark: r"\bravesoftware\", policies: r"SOFTWARE\Policies\BraveSoftware\Brave", data: r"AppData\Local\BraveSoftware\Brave-Browser\User Data" },
    Browser { id: "firefox", name: "Firefox", exe: "firefox.exe", mark: r"\firefox.exe", policies: r"SOFTWARE\Policies\Mozilla\Firefox", data: r"AppData\Roaming\Mozilla\Firefox\Profiles" },
];
pub fn of(entry: &str) -> Option<&'static Browser> { let id = entry.split('.').next()?; ALL.iter().find(|b| b.id == id) }
impl Browser {
    pub fn path(&self) -> Option<PathBuf> {
        [Root::Machine, Root::User].iter().filter_map(|r| reg::string(*r, &format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{}", self.exe), "")).map(|p| p.trim_matches('"').to_string()).find(|p| p.to_lowercase().contains(self.mark)).map(PathBuf::from)
    }
    /// Number of its processes, and their memory
    pub fn runs(&self, all: &[procs::Raw]) -> (usize, u64) { all.iter().filter(|p| p.name.eq_ignore_ascii_case(self.exe) && procs::path_of(p.id).to_lowercase().contains(self.mark)).fold((0, 0), |a, p| (a.0 + 1, a.1 + p.memory)) }
}

/// The user looks after crypto or earnings in there, so nothing takes that away without a word
pub fn brave_in_use() -> (bool, bool) {
    let Some(d) = crate::files::list::known(&windows::Win32::UI::Shell::FOLDERID_Profile).map(|h| h.join(ALL[2].data)) else { return (false, false) };
    let l: Vec<serde_json::Value> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| { let n = e.file_name().to_string_lossy().to_string(); n == "Default" || n.starts_with("Profile ") }).filter_map(|e| json(&e.path().join("Preferences"))).collect();
    (l.iter().any(wallet), l.iter().any(rewards))
}
fn wallet(p: &serde_json::Value) -> bool { p["brave"]["wallet"]["keyrings"].as_object().is_some_and(|k| !k.is_empty()) }
fn rewards(p: &serde_json::Value) -> bool { let r = &p["brave"]["rewards"]; r["enabled"].as_bool() == Some(true) || r["external_wallet_type"].as_str().is_some_and(|t| !t.is_empty()) }
fn json(p: &Path) -> Option<serde_json::Value> { if std::fs::metadata(p).ok()?.len() > 64 << 20 { return None; } serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() }


/// Mode and server of secure DNS as the user has them in the browser. `None`: the policy would change nothing for them
fn wish(b: &Browser, home: &Path) -> Option<(String, String)> {
    if b.id == "firefox" {
        // Where Mozilla has switched it on by itself. Whoever has chosen it by hand keeps it anyway.
        let on = std::fs::read_dir(home.join(b.data)).ok()?.flatten().filter_map(|e| std::fs::read_to_string(e.path().join("prefs.js")).ok()).any(|t| ["\"doh-rollout.self-enabled\", true", "\"doh-rollout.skipHeuristicsCheck\", true"].iter().any(|p| t.contains(p)));
        return on.then(Default::default);
    }
    let s = json(&home.join(b.data).join("Local State")).unwrap_or_default();
    let d = &s["dns_over_https"];
    let mode = d["mode"].as_str().filter(|m| ["off", "automatic", "secure"].contains(m)).unwrap_or("automatic");
    let server = d["templates"].as_str().filter(|t| fits(t)).unwrap_or("");
    // Without a server, "secure" would leave the browser without any answer
    Some((if mode == "secure" && server.is_empty() { "automatic" } else { mode }.into(), if mode == "off" { "" } else { server }.into()))
}
/// The file belongs to the user and the engine has more rights, so only what can be a list of servers goes through
fn fits(t: &str) -> bool { t.len() < 2000 && !t.trim().is_empty() && t.split_whitespace().all(|u| u.starts_with("https://") && u.len() > 12) && t.chars().all(|c| c.is_ascii_graphic() || c == ' ') }

fn places(b: &Browser) -> [(String, &'static str); 2] { if b.id == "firefox" { let k = format!(r"{}\DNSOverHTTPS", b.policies); [(k.clone(), "Enabled"), (k, "Locked")] } else { [(b.policies.into(), "DnsOverHttpsMode"), (b.policies.into(), "DnsOverHttpsTemplates")] } }
fn values(b: &Browser, (mode, server): &(String, String)) -> [Option<Raw>; 2] { if b.id == "firefox" { [Some(Raw::dword(1)), Some(Raw::dword(0))] } else { [Some(Raw::text(mode)), (!server.is_empty()).then(|| Raw::text(server))] } }
fn now(b: &Browser) -> Vec<Option<Raw>> { places(b).iter().map(|(k, n)| reg::read(Root::Machine, k, n)).collect() }

/// `name`: "chrome" and so on
pub fn dns_how(name: &str, whom: &Whom) -> How {
    let Some(b) = ALL.iter().find(|b| b.id == name) else { return How::Missing };
    // Somebody has decided it already
    if now(b)[0].is_some() { return How::Done; }
    if super::special::home(whom).and_then(|h| wish(b, &h)).is_some() { How::Open } else { How::Missing }
}
pub fn dns_was(name: &str) -> Option<Was> { Some(Was::Values { list: now(ALL.iter().find(|b| b.id == name)?) }) }
pub fn dns_make(name: &str, whom: &Whom) -> Result<(), String> {
    let b = ALL.iter().find(|b| b.id == name).ok_or("unknown browser")?;
    let home = super::special::home(whom).ok_or("no folder")?;
    if !reach::real(&home).is_some_and(|h| reach::straight(&h.join(b.data))) { return Err("the folder of the browser leads somewhere else".into()); }
    let w = wish(b, &home).ok_or("nothing to keep")?;
    for ((k, n), v) in places(b).iter().zip(values(b, &w)) { if let Some(v) = v { reg::write(Root::Machine, k, n, &v).map_err(text)?; } }
    Ok(())
}
pub fn dns_undo(name: &str, old: &[Option<Raw>]) -> Result<(), String> {
    let b = ALL.iter().find(|b| b.id == name).ok_or("unknown browser")?;
    for ((k, n), v) in places(b).iter().zip(old) { match v { Some(v) => { reg::write(Root::Machine, k, n, v).map_err(text)?; } None => { reg::remove(Root::Machine, k, n).map_err(text)?; reg::remove_empty(Root::Machine, k, k); } } }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn home(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-browser-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn keeps_the_server_of_the_user() {
        let h = home("dns");
        let f = h.join(ALL[1].data);
        std::fs::create_dir_all(&f).unwrap();
        let w = |t: &str| { std::fs::write(f.join("Local State"), t).unwrap(); let w = wish(&ALL[1], &h).unwrap(); (w.0, w.1) };
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(w(r#"{"dns_over_https":{"mode":"secure","templates":"https://dns.quad9.net/dns-query"}}"#), is("secure", "https://dns.quad9.net/dns-query"));
        assert_eq!(w(r#"{"dns_over_https":{"mode":"off","templates":"https://dns.quad9.net/dns-query"}}"#), is("off", ""));
        for t in ["{}", "broken", r#"{"dns_over_https":{"mode":"strange"}}"#, r#"{"dns_over_https":{"mode":"secure"}}"#, r#"{"dns_over_https":{"mode":"secure","templates":"http://plain.example/x"}}"#, "{\"dns_over_https\":{\"mode\":\"secure\",\"templates\":\"https://a.example/x\\u0000y\"}}"] { assert_eq!(w(t), is("automatic", ""), "{t}"); }
        std::fs::remove_file(f.join("Local State")).unwrap();
        assert_eq!(wish(&ALL[1], &h).unwrap(), is("automatic", ""), "a browser that was never open");
        let p = h.join(ALL[3].data).join("abc.default");
        assert!(wish(&ALL[3], &h).is_none());
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("prefs.js"), "user_pref(\"network.trr.mode\", 3);\n").unwrap();
        assert!(wish(&ALL[3], &h).is_none(), "chosen by hand, stays by itself");
        std::fs::write(p.join("prefs.js"), "user_pref(\"doh-rollout.self-enabled\", true);\n").unwrap();
        assert!(wish(&ALL[3], &h).is_some());
        std::fs::remove_dir_all(h).unwrap();
    }
    #[test]
    fn sees_a_wallet() {
        let j = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap();
        assert!(wallet(&j(r#"{"brave":{"wallet":{"keyrings":{"default":{}}}}}"#)) && !wallet(&j(r#"{"brave":{"wallet":{"keyrings":{}}}}"#)) && !wallet(&j("{}")));
        assert!(rewards(&j(r#"{"brave":{"rewards":{"enabled":true}}}"#)) && !rewards(&j(r#"{"brave":{"rewards":{"badge_text":"1"}}}"#)));
    }
    /// Read only
    #[test]
    fn the_ones_here() {
        let l = procs::Lister::default().read();
        for b in &ALL { println!("{}: {:?}, {:?}, {}", b.name, b.path().is_some(), b.runs(&l), match dns_how(b.id, &Whom(None)) { How::Done => "secure DNS is decided", How::Open => "can be kept", How::Missing => "nothing to keep" }); }
        println!("wallet, rewards: {:?}", brave_in_use());
        assert_eq!(of("chrome.ai").map(|b| b.name), Some("Chrome"));
        assert!(of("games.dvr").is_none());
    }
    /// Checks the browser entries against the official templates. AB_TEMPLATES: a folder with chrome.admx, brave.admx and msedge.admx, from the policy_templates of each maker.
    #[test]
    #[ignore = "needs the templates of the browsers"]
    fn every_policy_exists() {
        let d = PathBuf::from(std::env::var_os("AB_TEMPLATES").expect("AB_TEMPLATES"));
        let mut wrong = vec![];
        for (b, f) in ALL.iter().zip(["msedge.admx", "chrome.admx", "brave.admx"]) {
            let raw = std::fs::read(d.join(f)).unwrap();
            let t = if raw.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&raw[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&raw).to_string() };
            let known: std::collections::HashMap<&str, bool> = t.split("<policy ").skip(1).filter_map(|p| Some((p.split(" name=\"").nth(1)?.split('"').next()?, ["DeprecatedPolicies", "RemovedPolicies", "obsolete"].iter().any(|w| p.split("</policy>").next().unwrap_or("").contains(w))))).collect();
            assert!(known.len() > 300);
            for e in &super::super::catalog::CATALOG.entries { for s in &e.steps { if let super::super::catalog::Step::Reg { path, name, .. } = s && path.eq_ignore_ascii_case(b.policies) && known.get(name.as_str()) != Some(&false) { wrong.push(format!("{}: {name}", e.id)); } } }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
