//! What is typed into the address field, and how addresses are shown.

/// Pages of the engine itself. Nobody gets there from here, also no site.
pub fn foreign(url: &str) -> bool { let u = url.trim_start().to_lowercase(); ["edge:", "edge-", "chrome:", "chrome-un", "chrome-se", "devtools:"].iter().any(|s| u.starts_with(s)) }
#[derive(Clone, PartialEq, Debug)]
pub struct Go { pub url: String, /** Without encryption, for the few sites that have none */ pub plain: Option<String> }
fn go(url: String) -> Go { Go { url, plain: None } }
pub fn escaped(q: &str) -> String { q.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// `search`: address that the words are added to
pub fn address(typed: &str, search: &str) -> Go {
    let t = typed.trim();
    let low = t.to_lowercase();
    let find = || go(format!("{search}{}", escaped(t)));
    if ["http://", "https://", "file:", "about:", "view-source:", "data:", "blob:"].iter().any(|s| low.starts_with(s)) { return go(t.into()); }
    // A path on this PC
    if t.len() > 2 && t.as_bytes()[1] == b':' && t.as_bytes()[0].is_ascii_alphabetic() && matches!(t.as_bytes()[2], b'\\' | b'/') { return go(format!("file:///{}", t.replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23"))); }
    let first = t.split(['/', '?', '#']).next().unwrap_or("");
    if t.is_empty() || first.contains(char::is_whitespace) || t.starts_with('?') { return if let Some(r) = t.strip_prefix('?') { go(format!("{search}{}", escaped(r.trim()))) } else { find() }; }
    let (name, port) = match first.rsplit_once(':') { Some((n, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (n, true), Some(_) => return find(), None => (first, false) };
    let number = name.split('.').count() == 4 && name.split('.').all(|p| p.parse::<u8>().is_ok());
    // Machines at home rarely have a certificate
    if name.eq_ignore_ascii_case("localhost") || number || name.to_lowercase().ends_with(".local") { return go(format!("http://{t}")); }
    let last = name.rsplit('.').next().unwrap_or("");
    let site = name.contains('.') && !name.contains("..") && !name.starts_with('.') && last.chars().count() > 1 && last.chars().all(|c| c.is_alphabetic() || c == '-') && name.chars().all(|c| c.is_alphanumeric() || ".-_".contains(c)) && !name.contains('@');
    if site && !(name.split('.').count() == 2 && FILES.contains(&last.to_lowercase().as_str())) || port && !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || ".-".contains(c)) { return Go { url: format!("https://{t}"), plain: Some(format!("http://{t}")) }; }
    find()
}
/// "main.rs" is meant as words, although there is a country with that ending
const FILES: [&str; 12] = ["rs", "py", "md", "sh", "cpp", "js", "ts", "exe", "dll", "txt", "json", "toml"];
pub fn host(url: &str) -> &str { let r = url.split_once("://").map_or("", |x| x.1); let r = r.split(['/', '?', '#']).next().unwrap_or(""); let r = r.rsplit_once('@').map_or(r, |x| x.1); match r.rsplit_once(':') { Some((h, p)) if p.bytes().all(|b| b.is_ascii_digit()) => h, _ => r } }
pub fn bare(host: &str) -> &str { host.strip_prefix("www.").unwrap_or(host) }
/// What stands before the site, the site, and what comes after it
pub fn shown(url: &str) -> (String, String, String) {
    let Some((scheme, rest)) = url.split_once("://") else { return (String::new(), String::new(), url.into()) };
    if scheme == "file" { return (String::new(), String::new(), url.trim_start_matches("file:///").replace("%20", " ")); }
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (h, path) = rest.split_at(cut);
    let h = h.rsplit_once('@').map_or(h, |x| x.1);
    let h = bare(h);
    let s = site(h);
    let (front, own) = h.split_at(h.rfind(s).unwrap_or(0));
    (front.into(), own.into(), if path == "/" { String::new() } else { path.into() })
}
/// The part somebody has bought: "mail.example.co.uk" is "example.co.uk"
pub fn site(host: &str) -> &str {
    let name = host.split(':').next().unwrap_or(host);
    if name.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return host; }
    let l: Vec<&str> = name.split('.').collect();
    let two = l.len() > 2 && l[l.len() - 1].len() == 2 && matches!(l[l.len() - 2], "co" | "com" | "org" | "net" | "gov" | "ac" | "edu" | "or" | "ne" | "go" | "gob" | "nom");
    let n = if two { 3 } else { 2 };
    if l.len() <= n { host } else { &host[l[..l.len() - n].iter().map(|p| p.len() + 1).sum()..] }
}
pub fn why(n: i32) -> &'static str { match n { 1..=5 => "The certificate of this site is not in order", 6 | 12 => "The server does not answer", 7 => "The server took too long", 9 | 10 => "The connection was cut off", 11 => "This PC is not connected", 13 => "There is no site with this name", 15 => "The site leads in a circle", _ => "The page could not be opened" } }

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "https://s.example/?q=";
    #[test]
    fn typed() {
        let a = |t: &str| address(t, S).url;
        for (t, want) in [("example.com", "https://example.com"), ("example.com/a b", "https://example.com/a b"), ("  EXAMPLE.com ", "https://EXAMPLE.com"), ("localhost:3000/x", "http://localhost:3000/x"), ("192.168.0.1", "http://192.168.0.1"), ("nas:5000", "https://nas:5000"), ("http://a.b/c", "http://a.b/c"), (r"C:\My files\a.html", "file:///C:/My%20files/a.html"), ("sub.example.co.uk/?q=1", "https://sub.example.co.uk/?q=1"), ("bücher.de", "https://bücher.de")] { assert_eq!(a(t), want, "{t}"); }
        for t in ["hello world", "what is 1.5", "3.14", "main.rs", "c++", "a@b.com", "who is example.com?", "note: x", ".hidden", "a..b", "C#", "file name.txt", "version 2.0"] { assert!(a(t).starts_with(S), "{t} gives {}", a(t)); }
        assert_eq!((a("? example.com"), a("a&b=c d")), (format!("{S}example.com"), format!("{S}a%26b%3Dc%20d")));
        assert_eq!((address("example.com", S).plain, address("https://example.com", S).plain), (Some("http://example.com".into()), None));
        assert!(foreign("EDGE://settings") && foreign("chrome://flags") && !foreign("https://edge.example") && !foreign("chrome-extension://x/y"));
    }
    #[test]
    fn parts() {
        assert_eq!((host("https://user:pw@www.Example.com:8080/a?b"), host("about:blank"), host("https://a.b")), ("www.Example.com", "", "a.b"));
        for (h, s) in [("mail.example.co.uk", "example.co.uk"), ("www.example.com", "example.com"), ("example.com", "example.com"), ("a.b.c.example.de", "example.de"), ("192.168.0.1", "192.168.0.1"), ("localhost", "localhost"), ("t.co", "t.co")] { assert_eq!(site(h), s); }
        // The site stands out, also when the front pretends to be another one
        assert_eq!(shown("https://login.bank.com.evil.example/x?y"), ("login.bank.com.".into(), "evil.example".into(), "/x?y".into()));
        assert_eq!((shown("https://www.example.com/"), shown("file:///C:/a%20b.html").2), ((String::new(), "example.com".into(), String::new()), "C:/a b.html".into()));
    }
}
