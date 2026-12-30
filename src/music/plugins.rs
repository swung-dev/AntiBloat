//! Plugins: the small programs people write for Spicetify. Spicetify's own program works them into a copy of Spotify's pages, away from Spotify, and the look goes over that copy as it does over Spotify's own pages.
use super::{look, weave::{copy, unpack}};
use crate::sys::{bridge, fresh::sha256, net, spicetify};
use std::{collections::BTreeSet, io::{Error, Read, Result}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant, UNIX_EPOCH}};

/// The versions that were tried together with ours, and what their files have to add up to
const TOOL: (&str, &str) = ("https://github.com/spicetify/cli/releases/download/v2.46.7/spicetify-2.46.7-windows-x64.zip", "c5a723d31eae529ba13f6922a7a027124238c7f3da7edd182a73eab03c447e9e");
const MARKET: (&str, &str) = ("https://github.com/spicetify/marketplace/releases/download/v1.0.12/marketplace.zip", "43c8ccff189636cf2a8e8b5ca77e87487d22599ff8dc53b692170f92cbbb4e16");
const HOSTS: &[&str] = &["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
const VERSIONS: &str = "2.46.7 1.0.12";
/// The one of AntiBloat, for likes, the queue and lyrics in the bar
const MINE: &str = "antibloat.js";
/// Names and words for the ones that come along, in place of what their files say
const KNOWN: [(&str, &str, &str); 15] = [
    (MINE, "AntiBloat in the bar", "Likes, the queue and the words of a song on the page Music of the bar"),
    ("marketplace", "Marketplace", "Everything people have shared, to add from inside Spotify"),
    ("lyrics-plus", "Lyrics", "Words from several places that move along with the song"),
    ("new-releases", "New releases", "What the artists you follow have just brought out"),
    ("reddit", "Reddit", "Songs that people post there"),
    ("autoSkipExplicit.js", "Skip explicit songs", "Turn it on in Spotify's menu behind your picture"),
    ("autoSkipVideo.js", "Skip videos", "Goes on to the next song when a video comes"),
    ("bookmark.js", "Bookmarks", "Keeps pages, songs and moments in them for later"),
    ("fullAppDisplay.js", "Full screen cover", "The cover of the song over the whole window"),
    ("keyboardShortcut.js", "More keys", "Go through Spotify without the mouse"),
    ("loopyLoop.js", "Loop a part", "Right-click the time line to repeat a piece of a song"),
    ("popupLyrics.js", "Lyrics window", "The words in a small window of their own"),
    ("shuffle+.js", "True shuffle", "Shuffles without favourites"),
    ("trashbin.js", "Bin", "Songs and artists you throw in there never play again"),
    ("webnowplaying.js", "Now playing", "Tells Rainmeter which song plays"),
];
/// `name`: file of a script or folder of an app
#[derive(Clone, PartialEq, Debug)]
pub struct Plugin { pub name: String, pub title: String, pub about: String, pub on: bool, at: PathBuf }
impl Plugin { fn app(&self) -> bool { !self.name.ends_with(".js") } }
/// `home`: where all of it lies. `theirs`: the folder of a Spicetify of the user's own.
pub struct Plugins { pub home: PathBuf, pub theirs: PathBuf }
fn no(s: &str) -> Error { Error::other(s) }

impl Plugins {
    pub fn here() -> Plugins { Plugins { home: look::home().join("plugins"), theirs: if crate::DRY { PathBuf::from("nowhere") } else { spicetify::folder() } } }
    fn tool(&self) -> PathBuf { self.home.join("program") }
    fn own(&self) -> PathBuf { self.home.join("own") }
    fn text(&self, n: &str) -> String { std::fs::read_to_string(self.home.join(n)).unwrap_or_default() }
    /// They were asked for
    pub fn wanted(&self) -> bool { self.home.join("versions.txt").exists() }
    fn off(&self) -> BTreeSet<String> { self.text("off.txt").lines().map(String::from).collect() }
    pub fn turn(&self, name: &str, on: bool) -> Result<()> { let mut l = self.off(); if on { l.remove(name); } else { l.insert(name.into()); } std::fs::write(self.home.join("off.txt"), l.into_iter().collect::<Vec<_>>().join("\n")) }
    /// The user's own first, then those of their Spicetify, then the ones that come along
    pub fn list(&self) -> Vec<Plugin> {
        let (mut l, off) = (Vec::<Plugin>::new(), self.off());
        if !self.wanted() { return l; }
        for at in [self.own(), self.theirs.clone(), self.tool()].iter().flat_map(|h| ["CustomApps", "Extensions"].map(|k| h.join(k))).flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()) {
            let name = at.file_name().unwrap_or_default().to_string_lossy().to_string();
            let good = if at.is_dir() { at.join("manifest.json").exists() && at.join("index.js").exists() } else { name.ends_with(".js") };
            // These signs part the names in the list Spicetify reads
            if !good || name.contains(['|', '\n', '\r', '=']) || l.iter().any(|p| p.name == name) { continue; }
            let (title, about) = told(&at, &name);
            l.push(Plugin { on: !off.contains(&name), title, about, at, name });
        }
        l.sort_by_key(|p| (p.name != MINE, !p.app(), p.name != "marketplace", p.title.to_lowercase()));
        l
    }
    /// A script, or the folder of an app
    pub fn add(&self, from: &Path) -> Result<()> { copy(from, &self.own().join(if from.is_dir() { "CustomApps" } else { "Extensions" }).join(from.file_name().ok_or_else(|| no("This cannot be added"))?)) }
    pub fn folder(&self) -> PathBuf { self.own().join("Extensions") }
    /// Loads Spicetify and its marketplace, if they are not there in the version that belongs to ours
    pub fn fetch(&self) -> Result<()> {
        if self.text("versions.txt") != VERSIONS {
            for ((url, sum), to, top) in [(TOOL, self.tool(), ""), (MARKET, self.own().join("CustomApps").join("marketplace"), "marketplace-dist")] {
                let b = net::get(url, HOSTS, 60 << 20).map_err(|e| no(&format!("The plugins could not be loaded: {e}")))?;
                if sha256(&b) != sum { return Err(no("What arrived is not what was asked for, so it was thrown away")); }
                let work = self.home.join("load");
                let _ = std::fs::remove_dir_all(&work);
                std::fs::create_dir_all(&work)?;
                std::fs::write(work.join("x.zip"), b)?;
                unpack(&work.join("x.zip"), &work.join("x"))?;
                let _ = std::fs::remove_dir_all(&to);
                if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
                std::fs::rename(work.join("x").join(top), &to)?;
                let _ = std::fs::remove_dir_all(work);
            }
        }
        std::fs::create_dir_all(self.folder())?;
        // Holds the key of the bar, and that can change
        let mine = bridge::extension();
        if std::fs::read_to_string(self.folder().join(MINE)).unwrap_or_default() != mine { std::fs::write(self.folder().join(MINE), mine)?; }
        std::fs::write(self.home.join("versions.txt"), VERSIONS)
    }
    /// What the pages depend on. Pages with another key are old, and no plugins have an empty one.
    pub fn key(&self, version: &str) -> String {
        let l: Vec<Plugin> = self.list().into_iter().filter(|p| p.on).collect();
        if l.is_empty() { return String::new(); }
        let when = |p: &Plugin| if p.app() { p.at.join("index.js") } else { p.at.clone() }.metadata().and_then(|m| m.modified()).map_or(0, |t| t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs());
        format!("{version} {VERSIONS}\n{}", l.iter().map(|p| format!("{} {}", p.name, when(p))).collect::<Vec<_>>().join("\n"))
    }
    /// Spotify's pages with the plugins in them, made from its package if they are not there yet
    pub fn pages(&self, version: &str, package: &Path) -> Result<Option<PathBuf>> {
        let (key, pages) = (self.key(version), self.home.join("pages"));
        if key.is_empty() { let _ = std::fs::remove_dir_all(pages); return Ok(None); }
        if self.text("pages.txt") == key && pages.join("index.html").exists() { return Ok(Some(pages)); }
        self.fetch()?;
        let work = self.home.join("work");
        let _ = std::fs::remove_dir_all(&work);
        let r = self.make(&work, version, package).and_then(|made| { let _ = std::fs::remove_dir_all(&pages); std::fs::rename(made, &pages)?; std::fs::write(self.home.join("pages.txt"), self.key(version)) });
        let _ = std::fs::remove_dir_all(work);
        r.map(|()| Some(pages))
    }
    /// Gives Spicetify a folder that looks like Spotify's, and lets it work there
    fn make(&self, work: &Path, version: &str, package: &Path) -> Result<PathBuf> {
        let (fake, config) = (work.join("Spotify"), work.join("config"));
        for d in [fake.join("Apps"), config.join("Extensions"), config.join("CustomApps")] { std::fs::create_dir_all(d)?; }
        std::fs::copy(package, fake.join("Apps").join("xpui.spa"))?;
        std::fs::write(fake.join("Spotify.exe"), "")?;
        std::fs::write(fake.join("prefs"), format!("app.last-launched-version=\"{version}.g0\"\n"))?;
        // Newer versions keep most of their scripts in there
        const SCRIPTS: &str = "v8_context_snapshot.bin";
        if let Some(s) = spicetify::spotify().map(|d| d.join(SCRIPTS)).filter(|p| p.exists()) { std::fs::copy(s, fake.join(SCRIPTS))?; }
        let (mut scripts, mut apps) = (vec![], vec![]);
        for p in self.list().into_iter().filter(|p| p.on) { let (d, l) = if p.app() { ("CustomApps", &mut apps) } else { ("Extensions", &mut scripts) }; copy(&p.at, &config.join(d).join(&p.name))?; l.push(p.name); }
        std::fs::write(config.join("config-xpui.ini"), settings(&fake, &scripts, &apps))?;
        // Everything it needs is there, so it gets no way out
        const NOWHERE: &str = "http://127.0.0.1:9";
        let mut c = Command::new(self.tool().join("spicetify.exe")).args(["-n", "-q", "backup", "apply"]).envs([("APPDATA", work), ("LOCALAPPDATA", work), ("SPICETIFY_CONFIG", &config)]).envs([("HTTP_PROXY", NOWHERE), ("HTTPS_PROXY", NOWHERE)])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_4000 /* no window, a little behind the others */).spawn()?;
        let t = Instant::now();
        let good = loop {
            if let Some(s) = c.try_wait()? { break s.success(); }
            if t.elapsed() > Duration::from_secs(180) { let _ = c.kill(); let _ = c.wait(); return Err(no("Getting the plugins ready took too long")); }
            std::thread::sleep(Duration::from_millis(100));
        };
        let made = fake.join("Apps").join("xpui");
        if good && whole(&made) { Ok(made) } else { Err(no("The plugins do not work with this version of Spotify yet")) }
    }
}
/// Every script the first page asks for is there, that of Spicetify among them
fn whole(pages: &Path) -> bool {
    let page = std::fs::read_to_string(pages.join("index.html")).unwrap_or_default();
    page.contains("spicetifyWrapper.js") && page.split("src=").skip(1).filter_map(|r| { let q = r.chars().next().filter(|c| "\"'".contains(*c))?; r[1..].split(q).next() }).all(|n| n.contains("://") || pages.join(n.trim_start_matches('/')).exists())
}
/// The look is ours, so Spicetify leaves the colours alone
fn settings(spotify: &Path, scripts: &[String], apps: &[String]) -> String {
    let d = spotify.display();
    format!("[Setting]\r\nspotify_path = {d}\r\nprefs_path = {d}\\prefs\r\ncurrent_theme =\r\ncolor_scheme =\r\ninject_css = 0\r\nreplace_colors = 0\r\ninject_theme_js = 0\r\noverwrite_assets = 0\r\nspotify_launch_flags =\r\nalways_enable_devtools = 0\r\ncheck_spicetify_update = 0\r\n\r\n\
        [Preprocesses]\r\ndisable_sentry = 1\r\ndisable_ui_logging = 1\r\nremove_rtl_rule = 1\r\nexpose_apis = 1\r\n\r\n\
        [AdditionalOptions]\r\nextensions = {}\r\ncustom_apps = {}\r\nsidebar_config = 0\r\nhome_config = 1\r\nexperimental_features = 1\r\n\r\n[Patch]\r\n\r\n[Backup]\r\nversion =\r\nwith =\r\n", scripts.join("|"), apps.join("|"))
}
/// Name of a plugin and what it does
fn told(at: &Path, name: &str) -> (String, String) {
    if let Some(k) = KNOWN.iter().find(|k| k.0 == name) { return (k.1.into(), k.2.into()); }
    let mut b = vec![];
    if at.is_file() { let _ = std::fs::File::open(at).map(|f| f.take(2048).read_to_end(&mut b)); }
    let start = String::from_utf8_lossy(&b).to_string();
    let said = |w: &str| start.lines().find_map(|l| l.trim_start_matches(['/', '*', ' ']).strip_prefix(w)).map(|r| r.trim_start_matches([':', ' ']).trim().chars().take(140).collect::<String>()).filter(|s| !s.is_empty());
    (said("NAME").unwrap_or_else(|| name.trim_end_matches(".js").replace(['-', '_'], " ")), said("DESCRIPTION").unwrap_or_default())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn some() -> Vec<Plugin> { KNOWN.iter().enumerate().map(|(n, k)| Plugin { name: k.0.into(), title: k.1.into(), about: if n == 4 { String::new() } else { k.2.into() }, on: n % 3 != 1, at: PathBuf::new() }).collect() }
    fn made(name: &str) -> Plugins { let d = std::env::temp_dir().join(format!("antibloat-plugins-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("home")).unwrap(); Plugins { home: d.join("home"), theirs: d.join("theirs") } }
    #[test]
    fn lists_switches_and_notices_changes() {
        let p = made("a");
        assert!(p.list().is_empty() && p.key("1").is_empty() && p.pages("1", Path::new("x")).unwrap().is_none(), "nobody asked for them");
        std::fs::write(p.home.join("versions.txt"), VERSIONS).unwrap();
        let put = |d: PathBuf, s: &str| { std::fs::create_dir_all(d.parent().unwrap()).unwrap(); std::fs::write(d, s).unwrap(); };
        put(p.tool().join("Extensions").join("shuffle+.js"), "x");
        put(p.tool().join("Extensions").join("readme.md"), "x");
        put(p.theirs.join("Extensions").join("my-thing.js"), "// NAME: Thing\n// DESCRIPTION: Does it\n");
        put(p.theirs.join("Extensions").join("a=b.js"), "x");
        for f in ["manifest.json", "index.js"] { put(p.own().join("CustomApps").join("marketplace").join(f), "{}"); }
        std::fs::create_dir_all(p.own().join("CustomApps").join("empty")).unwrap();
        put(p.home.join("in").join("antibloat.js"), "//");
        p.add(&p.home.join("in").join("antibloat.js")).unwrap();
        let l = p.list();
        assert_eq!(l.iter().map(|p| (p.title.as_str(), p.on)).collect::<Vec<_>>(), [("AntiBloat in the bar", true), ("Marketplace", true), ("Thing", true), ("True shuffle", true)]);
        assert_eq!(l[2].about, "Does it");
        let key = p.key("1");
        assert!(key.lines().count() == 5 && key != p.key("2"));
        p.turn("shuffle+.js", false).unwrap();
        assert!(!p.list()[3].on && p.key("1") != key);
        p.turn("shuffle+.js", true).unwrap();
        assert_eq!(p.key("1"), key);
        std::fs::remove_dir_all(p.home.parent().unwrap()).unwrap();
    }
    /// Loads Spicetify and works on a copy of the package
    #[test]
    #[ignore = "needs a Spotify on this PC and the internet"]
    fn the_whole_way() {
        let d = std::env::var_os("AB_KEEP_PLUGINS").map_or(std::env::temp_dir().join(format!("antibloat-whole-way-{}", std::process::id())), PathBuf::from);
        let p = Plugins { home: d.clone(), theirs: PathBuf::from("nowhere") };
        std::fs::create_dir_all(&d).unwrap();
        let there = spicetify::spotify().expect("no Spotify");
        let v = super::super::work::version(&there.join("Spotify.exe"));
        let t = Instant::now();
        net::REAL.store(true, std::sync::atomic::Ordering::SeqCst);
        p.fetch().unwrap();
        println!("loaded in {:?}: {:?}", t.elapsed(), p.list().iter().map(|p| p.title.clone()).collect::<Vec<_>>());
        let t = Instant::now();
        let source = super::super::weave::Place { apps: there.join("Apps"), safe: look::home() }.source(&v, &spicetify::folder()).unwrap();
        let pages = p.pages(&v, &source).unwrap().unwrap();
        println!("version {v}: made in {:?}, {}", t.elapsed(), pages.display());
        assert!(whole(&pages) && pages.join("extensions").join(MINE).exists());
        if std::env::var_os("AB_KEEP_PLUGINS").is_none() { std::fs::remove_dir_all(d).unwrap(); }
    }
    #[test]
    fn half_a_page_is_none() {
        let d = std::env::temp_dir().join(format!("antibloat-whole-{}", std::process::id()));
        std::fs::create_dir_all(d.join("helper")).unwrap();
        std::fs::write(d.join("index.html"), "<script src=\"helper/spicetifyWrapper.js\"></script><script src='/a.js'></script><script src=\"https://x/y.js\">").unwrap();
        std::fs::write(d.join("helper").join("spicetifyWrapper.js"), "").unwrap();
        assert!(!whole(&d));
        std::fs::write(d.join("a.js"), "").unwrap();
        assert!(whole(&d) && !whole(Path::new("nowhere")));
        std::fs::remove_dir_all(d).unwrap();
        let s = settings(Path::new(r"C:\x"), &["a.js".into(), "b.js".into()], &["m".into()]);
        assert!(s.contains("extensions = a.js|b.js\r\n") && s.contains("custom_apps = m\r\n") && s.contains(r"prefs_path = C:\x\prefs"));
    }
}
