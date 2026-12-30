//! History, bookmarks and open tabs. Plain files in the folder of the browser, nothing leaves the PC.
use super::words::{bare, host};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Visit { pub url: String, pub title: String, pub count: u32, /** Seconds since 1970 */ pub last: u64 }
/// `folder`: names with "/" between them, empty: on the bar
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Mark { pub url: String, pub title: String, pub folder: String }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Open { pub tabs: Vec<(String, String)>, pub at: usize }
const MOST: usize = 12_000;

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn file(name: &str) -> PathBuf { super::engine::home().join(name) }
pub fn read<T: DeserializeOwned + Default>(name: &str) -> T { std::fs::read(file(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// The old file stays until the new one is whole
pub fn write<T: Serialize + ?Sized>(name: &str, v: &T) { let f = file(name); let half = f.with_extension("part"); let Ok(b) = serde_json::to_vec(v) else { return }; if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    if let Err(e) = std::fs::write(&half, b).and_then(|_| std::fs::rename(&half, &f)) { crate::log(&format!("browser, {name}: {e}")); } }

#[derive(Default)]
pub struct Past { pub list: Vec<Visit>, pub changed: bool }
impl Past {
    pub fn load() -> Past { Past { list: read("history.json"), changed: false } }
    pub fn save(&mut self) { if std::mem::take(&mut self.changed) { write("history.json", &self.list); } }
    pub fn visit(&mut self, url: &str, title: &str) {
        if !url.starts_with("http") || url.len() > 2000 { return; }
        self.changed = true;
        match self.list.iter().position(|v| v.url == url) {
            Some(n) => { let mut v = self.list.remove(n); (v.count, v.last) = (v.count + 1, now()); if !title.is_empty() { v.title = title.into(); } self.list.push(v); }
            None => { if self.list.len() >= MOST { self.list.drain(..MOST / 20); } self.list.push(Visit { url: url.into(), title: title.into(), count: 1, last: now() }); }
        }
    }
    /// The title often comes after the visit
    pub fn title(&mut self, url: &str, title: &str) { if let Some(v) = self.list.iter_mut().rev().take(50).find(|v| v.url == url) && v.title != title && !title.is_empty() { v.title = title.into(); self.changed = true; } }
    /// Everything since then
    pub fn forget(&mut self, since: u64) { self.list.retain(|v| v.last < since); self.changed = true; }
    /// Start pages of the sites that were visited most, one for each
    pub fn often(&self, many: usize) -> Vec<Visit> {
        let mut l: Vec<(f32, Visit)> = vec![];
        for v in &self.list {
            let h = host(&v.url);
            let s = worth(v);
            match l.iter_mut().find(|x| host(&x.1.url) == h) { Some(x) => { x.0 += s; if v.url.len() < x.1.url.len() { x.1 = v.clone(); } } None => l.push((s, v.clone())) }
        }
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        l.into_iter().take(many).map(|x| x.1).collect()
    }
}
/// Often and lately
fn worth(v: &Visit) -> f32 { let days = now().saturating_sub(v.last) as f32 / 86_400.0; v.count.min(50) as f32 / (1.0 + days / 7.0) }

#[derive(Clone, PartialEq, Debug)]
pub enum Kind { Search, Open, Mark, Past }
#[derive(Clone, PartialEq, Debug)]
pub struct Hint { pub kind: Kind, pub title: String, pub url: String }
/// What the typed words could mean, the best first. The first line is always what Enter does.
pub fn hints(typed: &str, past: &[Visit], marks: &[Mark], search: &str, many: usize) -> Vec<Hint> {
    let t = typed.trim();
    if t.is_empty() { return vec![]; }
    let g = super::words::address(t, search);
    let words = g.url.starts_with(search) && !search.is_empty();
    let mut l = vec![Hint { kind: if words { Kind::Search } else { Kind::Open }, title: t.into(), url: g.url }];
    let low = t.to_lowercase();
    let parts: Vec<&str> = low.split_whitespace().collect();
    let score = |url: &str, title: &str, more: f32| -> Option<f32> {
        let (u, n) = (url.to_lowercase(), title.to_lowercase());
        if !parts.iter().all(|p| u.contains(p) || n.contains(p)) { return None; }
        let h = bare(host(&u));
        Some(more.min(40.0) + if h.starts_with(&low) { 100.0 } else if h.contains(parts[0]) { 45.0 } else { 0.0 } + if n.starts_with(&low) { 30.0 } else { 0.0 } - (url.len() as f32 / 40.0).min(8.0))
    };
    let mut f: Vec<(f32, Hint)> = marks.iter().filter_map(|m| score(&m.url, &m.title, 25.0).map(|s| (s, Hint { kind: Kind::Mark, title: m.title.clone(), url: m.url.clone() }))).collect();
    f.extend(past.iter().filter_map(|v| score(&v.url, &v.title, worth(v)).map(|s| (s, Hint { kind: Kind::Past, title: v.title.clone(), url: v.url.clone() }))));
    f.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, h) in f { if l.len() >= many { break; }
        if !l.iter().any(|x| x.url.trim_end_matches('/') == h.url.trim_end_matches('/')) { l.push(h); } }
    l
}
/// The rest of an address that was visited, so that two letters are enough
pub fn finish(typed: &str, past: &[Visit]) -> Option<String> {
    let t = typed.to_lowercase();
    if t.len() < 2 || t.contains([' ', '/', ':']) { return None; }
    past.iter().filter(|v| v.count > 1 && bare(host(&v.url)).starts_with(&t)).max_by(|a, b| worth(a).total_cmp(&worth(b))).map(|v| bare(host(&v.url)).to_string()).filter(|h| h.len() > t.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(url: &str, title: &str, count: u32, days: u64) -> Visit { Visit { url: url.into(), title: title.into(), count, last: now() - days * 86_400 } }
    #[test]
    fn finds_the_right_one() {
        let past = vec![v("https://github.com/a/b/issues", "Issues", 3, 1), v("https://github.com/", "GitHub", 40, 0), v("https://news.example/git", "About git", 1, 100), v("https://www.youtube.com/", "YouTube", 9, 2)];
        let marks = vec![Mark { url: "https://docs.example/git".into(), title: "Git book".into(), folder: "Work".into() }];
        let l = hints("git", &past, &marks, "https://s/?q=", 8);
        assert_eq!((l[0].kind.clone(), l[1].url.as_str(), l.len()), (Kind::Search, "https://github.com/", 5));
        assert_eq!(hints("github.com", &past, &marks, "https://s/?q=", 8).iter().filter(|h| h.url.trim_end_matches('/') == "https://github.com").count(), 1, "not twice");
        assert_eq!((finish("gi", &past), finish("you", &past), finish("news", &past), finish("git h", &past)), (Some("github.com".into()), Some("youtube.com".into()), None, None));
        let mut p = Past { list: past, changed: false };
        assert_eq!(p.often(2).iter().map(|v| v.url.as_str()).collect::<Vec<_>>(), ["https://github.com/", "https://www.youtube.com/"]);
        p.visit("https://github.com/", "");
        p.title("https://github.com/", "GitHub 2");
        assert_eq!((p.list.last().map(|v| (v.count, v.title.clone())), p.list.len()), (Some((41, "GitHub 2".into())), 4));
        p.visit("about:blank", "x");
        p.forget(now() - 86_400 * 3);
        assert_eq!(p.list.len(), 1, "only the old one is left");
    }
    #[test]
    fn stays_quick_when_full() {
        let l: Vec<Visit> = (0..MOST).map(|n| v(&format!("https://site{}.example/page/{n}", n % 900), &format!("Page number {n}"), n as u32 % 9, n as u64 % 60)).collect();
        let t = std::time::Instant::now();
        for q in ["s", "site12", "page 77", "nothing like it"] { hints(q, &l, &[], "https://s/?q=", 8); }
        println!("four searches in {} visits: {:?}", l.len(), t.elapsed());
        let mut p = Past { list: l, changed: false };
        p.visit("https://new.example/", "New");
        assert!(p.list.len() < MOST && t.elapsed().as_millis() < 900);
    }
}
