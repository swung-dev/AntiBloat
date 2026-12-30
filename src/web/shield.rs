//! Against advertising and tracking. The lists of EasyList are turned into rules of the engine (declarativeNetRequest), which checks them itself, so no request waits for this program. They are loaded by the browser when it is used, not shipped with it.
use super::engine;
use serde_json::{Value, json};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::PathBuf};

const HOSTS: [&str; 1] = ["easylist.to"];
const LISTS: [&str; 2] = ["https://easylist.to/easylist/easylist.txt", "https://easylist.to/easylist/easyprivacy.txt"];
/// Seconds until the lists are looked at again
const AGE: u64 = 4 * 86_400;
/// What follows people from link to link
const FOLLOW: [&str; 22] = ["utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id", "fbclid", "gclid", "gbraid", "wbraid", "dclid", "msclkid", "yclid", "twclid", "ttclid", "igshid", "mc_eid", "mc_cid", "_hsenc", "_hsmi", "mkt_tok", "oly_enc_id"];

#[derive(Default)]
pub struct Rules { /** For the engine */ pub net: Vec<Value>, /** Names that are blocked wherever they are asked for by others */ pub names: HashSet<String>, pub hide: Hide }
/// What is hidden in pages
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Hide { /** On these sites */ sites: HashMap<String, Vec<String>>, /** Not on these */ not: HashMap<String, Vec<String>>, /** Everywhere, by the class or id they are for */ names: HashMap<String, Vec<String>>, /** Everywhere, without one */ all: Vec<String> }

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Default, Debug)]
struct How { allow: bool, important: bool, whole: bool, third: Option<bool>, kinds: Vec<&'static str>, not: Vec<&'static str>, on: Vec<String>, off: Vec<String>, exact: bool }
fn kind(k: &str) -> Option<&'static str> { Some(match k { "script" => "script", "image" => "image", "stylesheet" | "css" => "stylesheet", "xmlhttprequest" | "xhr" => "xmlhttprequest", "subdocument" | "frame" => "sub_frame", "object" | "object-subrequest" => "object", "media" => "media", "font" => "font", "websocket" => "websocket", "ping" | "beacon" => "ping", "other" => "other", _ => return None }) }
fn name(d: &str) -> bool { !d.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && d.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-') }
/// `None`: the engine has nothing like it
fn options(o: &str) -> Option<How> {
    let mut h = How::default();
    for p in o.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (no, k) = p.strip_prefix('~').map_or((false, p), |k| (true, k));
        match k {
            "third-party" | "3p" => h.third = Some(!no), "first-party" | "1p" => h.third = Some(no),
            "match-case" => h.exact = true, "important" => h.important = true, "document" | "doc" if !no => h.whole = true, "all" => {}
            k if k.starts_with("domain=") || k.starts_with("from=") => for d in k.split_once('=')?.1.split('|') { let (n, d) = d.strip_prefix('~').map_or((false, d), |d| (true, d)); let d = d.to_lowercase(); if !name(&d) { if n { continue } else { return None; } }
                if n { h.off.push(d) } else { h.on.push(d) } },
            k => { let k = kind(k)?; if no { h.not.push(k) } else { h.kinds.push(k) } }
        }
    }
    h.kinds.sort(); h.not.sort(); h.on.sort(); h.off.sort();
    Some(h)
}
fn rule(id: usize, h: &How, filter: Option<&str>, names: &[String]) -> Value {
    let mut c = serde_json::Map::new();
    if let Some(f) = filter { c.insert("urlFilter".into(), json!(f)); if h.exact { c.insert("isUrlFilterCaseSensitive".into(), json!(true)); } }
    if !names.is_empty() { c.insert("requestDomains".into(), json!(names)); }
    if let Some(t) = h.third { c.insert("domainType".into(), json!(if t { "thirdParty" } else { "firstParty" })); }
    if !h.on.is_empty() { c.insert("initiatorDomains".into(), json!(h.on)); }
    if !h.off.is_empty() { c.insert("excludedInitiatorDomains".into(), json!(h.off)); }
    let all = h.allow && h.whole;
    // Without a kind it is everything but the page itself
    if all { c.insert("resourceTypes".into(), json!(["main_frame", "sub_frame"])); } else if !h.kinds.is_empty() { c.insert("resourceTypes".into(), json!(h.kinds)); } else if !h.not.is_empty() { let mut n = h.not.clone(); n.push("main_frame"); c.insert("excludedResourceTypes".into(), json!(n)); }
    json!({ "id": id, "priority": if h.important { 4 } else if all { 3 } else if h.allow { 2 } else { 1 }, "action": { "type": if all { "allowAllRequests" } else if h.allow { "allow" } else { "block" } }, "condition": c })
}
pub fn made(lists: &[&str]) -> Rules {
    let mut r = Rules::default();
    let mut names: BTreeMap<How, Vec<String>> = BTreeMap::new();
    let mut single: Vec<(How, String)> = vec![];
    let mut had = HashSet::new();
    for l in lists.iter().flat_map(|l| l.lines()).map(str::trim) {
        if l.is_empty() || l.starts_with(['!', '[']) || !had.insert(l) { continue; }
        if let Some((on, what, not)) = hiding(l) { r.hide.add(on, what, not); continue; }
        if l.contains("##") || l.contains("#@") || l.contains("#?") || l.contains("#$") { continue; }
        let (allow, l) = l.strip_prefix("@@").map_or((false, l), |l| (true, l));
        // A pattern can have a $ in it, options come after the last one
        let (f, o) = match l.rsplit_once('$') { Some((f, o)) if !o.is_empty() && !o.contains('/') => (f, o), _ => (l, "") };
        let Some(mut h) = options(o) else { continue };
        h.allow = allow;
        if h.whole && !allow { h.whole = false; }
        if f.starts_with('/') && f.ends_with('/') && f.len() > 1 || !f.is_ascii() { continue; }
        let f = f.trim_matches('*');
        if let Some(d) = f.strip_prefix("||").and_then(|d| d.strip_suffix('^')) && name(d) {
            if !allow && h.kinds.is_empty() && h.on.is_empty() && h.off.is_empty() { r.names.insert(d.into()); }
            names.entry(h).or_default().push(d.into());
            continue;
        }
        // Too short to mean only one thing, or a beginning the engine refuses
        if f.len() < 3 && h.on.is_empty() || f.starts_with("||*") || f == "|" || f == "||" || f.contains(char::is_whitespace) { continue; }
        single.push((h, f.into()));
    }
    // Allowed ones first, in case there are more rules than the engine takes
    for (h, d) in &names { for part in d.chunks(4000) { r.net.push(rule(r.net.len() + 1, h, None, part)); } }
    single.sort_by_key(|s| !s.0.allow);
    for (h, f) in &single { if r.net.len() >= 150_000 { break; } r.net.push(rule(r.net.len() + 1, h, (!f.is_empty()).then_some(f), &[])); }
    r
}
/// Sites, what is hidden there, and whether it is an exception
fn hiding(l: &str) -> Option<(&str, &str, bool)> {
    let (on, what, not) = if let Some((a, b)) = l.split_once("#@#") { (a, b, true) } else { let (a, b) = l.split_once("##")?; (a, b, false) };
    // Commands other blockers understand
    if on.contains(['/', '$', ' ']) || what.is_empty() || what.starts_with(['+', '^']) || what.contains(['{', '}', '\\']) || [":-abp-", ":matches-", ":has-text", ":xpath", ":style(", ":remove(", ":upward", ":contains", ":min-text"].iter().any(|b| what.contains(b)) { return None; }
    Some((on, what, not))
}
impl Hide {
    fn add(&mut self, on: &str, what: &str, not: bool) {
        for d in on.split(',').map(str::trim) {
            let (no, d) = d.strip_prefix('~').map_or((false, d), |d| (true, d));
            if !d.is_empty() { if name(d) { (if not != no { &mut self.not } else { &mut self.sites }).entry(d.into()).or_default().push(what.into()); }
                if !no { continue; } }
            if not { continue; }
            // By its first class or id, which the page has to have
            let key: String = what.strip_prefix(['.', '#']).map(|r| r.chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect()).unwrap_or_default();
            if key.is_empty() { if !self.all.iter().any(|x| x == what) { self.all.push(what.into()); } } else { let l = self.names.entry(format!("{}{key}", &what[..1])).or_default(); if !l.iter().any(|x| x == what) { l.push(what.into()); } }
        }
    }
    /// "a.b.example.com", "b.example.com", "example.com"
    fn up(host: &str) -> impl Iterator<Item = &str> { std::iter::successors(Some(host), |h| h.split_once('.').map(|x| x.1).filter(|x| x.contains('.'))) }
    fn css(l: Vec<&String>, not: &HashSet<&String>) -> String { l.into_iter().filter(|s| !not.contains(s)).map(|s| format!("{s}{{display:none!important}}\n")).collect() }
    fn except<'a>(&'a self, host: &'a str) -> HashSet<&'a String> { Self::up(host).filter_map(|h| self.not.get(h)).flatten().collect() }
    /// At once, when a page has been read
    pub fn first(&self, host: &str) -> String { Self::css(Self::up(host).filter_map(|h| self.sites.get(h)).flatten().chain(&self.all).collect(), &self.except(host)) }
    /// For the classes and ids that are in the page: `[".ad-box","#banner"]`
    pub fn then(&self, host: &str, there: &str) -> String { let l: Vec<String> = serde_json::from_str(there).unwrap_or_default(); Self::css(l.iter().filter_map(|n| self.names.get(n)).flatten().collect(), &self.except(host)) }
}
/// Puts styles into a page in a way its own rules cannot forbid
pub fn dress(css: &str) -> String { format!("(()=>{{try{{const s=new CSSStyleSheet();s.replaceSync({});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}}catch(e){{}}}})()", json!(css)) }
/// Classes and ids of a page
pub const LOOK: &str = "(()=>{const s=new Set();for(const e of document.querySelectorAll('[class],[id]')){if(e.id)s.add('#'+e.id);for(const c of e.classList)s.add('.'+c);if(s.size>6000)break}return[...s]})()";
/// Takes the advertising out of what the player of YouTube is told. Works until they change it.
pub const PLAYER: &str = r#"(()=>{if(!/(^|\.)youtube(-nocookie)?\.com$/.test(self.location.hostname))return;const K=['adPlacements','playerAds','adSlots','adBreakHeartbeatParams'];const cut=o=>{try{if(o&&typeof o==='object'){for(const k of K)if(k in o)delete o[k];if(o.playerResponse)cut(o.playerResponse);if(Array.isArray(o))for(const x of o)if(x&&x.playerResponse)cut(x.playerResponse)}}catch(e){}return o};const p=JSON.parse;JSON.parse=new Proxy(p,{apply:(f,t,a)=>cut(Reflect.apply(f,t,a))});const j=Response.prototype.json;Response.prototype.json=new Proxy(j,{apply:(f,t,a)=>Reflect.apply(f,t,a).then(cut)});let v;try{Object.defineProperty(window,'ytInitialPlayerResponse',{configurable:true,get:()=>v,set:x=>{v=cut(x)}})}catch(e){}})()"#;

pub fn folder() -> PathBuf { engine::home().join("Shield") }
/// The sites where somebody has switched it off
fn own(off: &[String]) -> Vec<Value> {
    let mut l = vec![json!({ "id": 1, "priority": 1, "action": { "type": "redirect", "redirect": { "transform": { "queryTransform": { "removeParams": FOLLOW } } } }, "condition": { "regexFilter": "[?&](utm_[a-z]+|fbclid|[gd]clid|[gw]braid|msclkid|yclid|t[wt]clid|igshid|mc_[ec]id|_hs(enc|mi)|mkt_tok|oly_enc_id)=", "resourceTypes": ["main_frame"] } })];
    let off: Vec<&String> = off.iter().filter(|d| name(d)).collect();
    if !off.is_empty() { l.push(json!({ "id": 2, "priority": 9, "action": { "type": "allowAllRequests" }, "condition": { "requestDomains": off, "resourceTypes": ["main_frame"] } })); }
    l
}
/// Writes the part that is for the engine. `rules`: only when the lists are new.
pub fn write(rules: Option<&Rules>, off: &[String]) -> std::io::Result<()> {
    let d = folder();
    std::fs::create_dir_all(&d)?;
    if let Some(r) = rules {
        std::fs::write(d.join("lists.json"), serde_json::to_vec(&r.net)?)?;
        std::fs::write(d.join("hide.json"), serde_json::to_vec(&r.hide)?)?;
        let mut n: Vec<&str> = r.names.iter().map(String::as_str).collect();
        n.sort();
        std::fs::write(d.join("names.txt"), n.join("\n"))?;
    } else if !d.join("lists.json").exists() { std::fs::write(d.join("lists.json"), "[]")?; }
    std::fs::write(d.join("own.json"), serde_json::to_vec(&own(off))?)?;
    std::fs::write(d.join("manifest.json"), serde_json::to_vec(&json!({ "manifest_version": 3, "name": "BloatBrowser shield", "version": "1.0", "permissions": ["declarativeNetRequest"], "host_permissions": ["<all_urls>"], "declarative_net_request": { "rule_resources": [{ "id": "lists", "enabled": true, "path": "lists.json" }, { "id": "own", "enabled": true, "path": "own.json" }] } }))?)
}
/// Seconds since the lists were loaded
pub fn age() -> Option<u64> { std::fs::metadata(folder().join("names.txt")).ok()?.modified().ok()?.elapsed().ok().map(|d| d.as_secs()) }
pub fn old() -> bool { age().is_none_or(|a| a > AGE) }
/// Loads the lists again. Blocks for some seconds. Gives how many rules there are.
pub fn renew(off: &[String]) -> Result<usize, String> {
    let l = LISTS.map(|u| crate::sys::net::get(u, &HOSTS, 12 << 20).map(|b| String::from_utf8_lossy(&b).to_string()));
    let l: Vec<String> = l.into_iter().collect::<Result<_, _>>()?;
    // Half a list, or a page that says sorry
    if l.iter().any(|t| !t.starts_with("[Adblock") || t.len() < 100_000) { return Err("The lists came in pieces".into()); }
    let r = made(&l.iter().map(String::as_str).collect::<Vec<_>>());
    write(Some(&r), off).map_err(|e| e.to_string())?;
    Ok(r.net.len() + r.names.len())
}
pub fn hide() -> Hide { std::fs::read(folder().join("hide.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// For private windows, where the engine takes no extension
pub fn names() -> HashSet<String> { std::fs::read_to_string(folder().join("names.txt")).unwrap_or_default().lines().map(String::from).collect() }
pub fn blocked(names: &HashSet<String>, url: &str, page: &str) -> bool { let h = super::words::host(url).to_lowercase(); let s = super::words::site(&h); s != super::words::site(super::words::host(page)) && Hide::up(&h).any(|d| names.contains(d)) }

#[cfg(test)]
mod tests {
    use super::*;
    const L: &str = "[Adblock Plus 2.0]\n! note\n||ads.example^\n||track.example^$third-party\n||track2.example^$third-party\n||cdn.example/ads/*$script,domain=a.com|~b.a.com\n@@||good.example^$document\n@@||ads.example/ok.js$script\n/regex[0-9]/\n&ad_box=\n||bad.example^$popup\n||x.example^$csp=script-src\n||only.example^$~image,important\n##.ad-box\n##a[href^=\"https://ads\"]\nshop.example,~old.shop.example##.promo > div\nshop.example#@#.ad-box\n##+js(no)\nx.example#?#div:-abp-has(a)\n###banner\n||wild.example^$domain=google.*\n";
    #[test]
    fn turns_lists_into_rules() {
        let r = made(&[L]);
        let find = |s: &str| r.net.iter().find(|v| v.to_string().contains(s)).unwrap_or_else(|| panic!("{s} is missing"));
        assert_eq!(find("\"ads.example\"")["action"]["type"], "block");
        let t = find("track.example");
        assert!(t["condition"]["domainType"] == "thirdParty" && t["condition"]["requestDomains"].as_array().unwrap().len() == 2, "together in one rule");
        let c = find("||cdn.example/ads/");
        assert_eq!((c["condition"]["resourceTypes"].to_string(), c["condition"]["initiatorDomains"].to_string(), c["condition"]["excludedInitiatorDomains"].to_string()), ("[\"script\"]".into(), "[\"a.com\"]".into(), "[\"b.a.com\"]".into()));
        assert_eq!((find("good.example")["action"]["type"].as_str(), find("ok.js")["priority"].as_i64(), find("only.example")["priority"].as_i64()), (Some("allowAllRequests"), Some(2), Some(4)));
        for s in ["bad.example", "x.example", "wild.example", "regex"] { assert!(!r.net.iter().any(|v| v.to_string().contains(&format!("\"{s}"))), "{s}"); }
        let ids: HashSet<i64> = r.net.iter().map(|v| v["id"].as_i64().unwrap()).collect();
        assert_eq!(ids.len(), r.net.len());
        assert!(blocked(&r.names, "https://x.track.example/p.gif", "https://news.example/") && !blocked(&r.names, "https://track.example/", "https://www.track.example/a") && !blocked(&r.names, "https://fine.example/", "https://news.example/"));
    }
    #[test]
    fn hides_what_is_there() {
        let r = made(&[L]);
        assert_eq!(r.hide.first("www.shop.example"), ".promo > div{display:none!important}\na[href^=\"https://ads\"]{display:none!important}\n");
        assert!(!r.hide.first("old.shop.example").contains("promo"));
        assert_eq!((r.hide.then("news.example", "[\".ad-box\",\"#banner\",\".x\"]"), r.hide.then("shop.example", "[\".ad-box\"]"), r.hide.then("a.b", "nonsense")), (".ad-box{display:none!important}\n#banner{display:none!important}\n".into(), String::new(), String::new()));
        let back: Hide = serde_json::from_slice(&serde_json::to_vec(&r.hide).unwrap()).unwrap();
        assert_eq!(back.first("shop.example"), r.hide.first("shop.example"));
        assert!(dress("a\"b").contains("a\\\"b"));
    }
    /// With the real lists: `AB_LISTS=<folder>`
    #[test]
    #[ignore = "needs the real lists"]
    fn real_lists() {
        let d = PathBuf::from(std::env::var("AB_LISTS").unwrap());
        let l: Vec<String> = ["easylist.txt", "easyprivacy.txt"].iter().map(|f| std::fs::read_to_string(d.join(f)).unwrap()).collect();
        let t = std::time::Instant::now();
        let r = made(&l.iter().map(String::as_str).collect::<Vec<_>>());
        println!("{} rules, {} names, {} KB for the engine, {} KB to hide, in {:?}", r.net.len(), r.names.len(), serde_json::to_vec(&r.net).unwrap().len() / 1024, serde_json::to_vec(&r.hide).unwrap().len() / 1024, t.elapsed());
        let t = std::time::Instant::now();
        println!("example.com: {} letters, {} without a name, in {:?}", r.hide.first("example.com").len(), r.hide.all.len(), t.elapsed());
        assert!(r.net.len() > 10_000 && r.net.len() < 150_000 && r.names.len() > 30_000);
    }
}
