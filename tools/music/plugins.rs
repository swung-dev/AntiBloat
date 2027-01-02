//! Plugins: small programs that run inside Spotify. Ours is the only one that comes along, and nothing is loaded from strangers; the user can add scripts of their own.
//! Spicetify's own program works them into a copy of Spotify's pages, away from Spotify, and the look goes over that copy as it does over Spotify's own pages.
use super::{look, weave::{copy, unpack}};
use crate::sys::{bridge, fresh::sha256, net, spicetify};
use std::{collections::BTreeSet, io::{Error, Read, Result}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant, UNIX_EPOCH}};

/// The version that was tried together with ours, where its makers put it, and what the file has to add up to
const VERSION: &str = "2.46.7";
const TOOL: (&str, &str) = ("https://github.com/spicetify/cli/releases/download/v2.46.7/spicetify-2.46.7-windows-x64.zip", "c5a723d31eae529ba13f6922a7a027124238c7f3da7edd182a73eab03c447e9e");
const HOSTS: &[&str] = &["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
/// The one of Hyper, for likes, the queue and lyrics in the bar
const MINE: &str = "antibloat.js";
/// Names and words for the ones that come with Spicetify, in place of what their files say. They are not offered any more. Who had them before 1.0 or has them in a Spicetify of their own keeps them.
const KNOWN: [(&str, &str, &str); 15] = [
    (MINE, "Music in the bar", "Likes, the queue and the lyrics on the page Music of the bar"),
    ("marketplace", "Marketplace", "Everything people have shared, to add from inside Spotify"),
    ("lyrics-plus", "Lyrics", "Lyrics from several places that move along with the song"),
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
/// `home`: where all of it lies. `theirs`: the folder of a Spicetify of the user's own. `spotify`: only read.
pub struct Plugins { pub home: PathBuf, pub theirs: PathBuf, pub spotify: PathBuf }
fn no(s: &str) -> Error { Error::other(s) }

impl Plugins {
    pub fn here() -> Plugins { Plugins { home: look::home().join("plugins"), theirs: if crate::DRY { PathBuf::from("nowhere") } else { spicetify::folder() }, spotify: if crate::DRY { None } else { spicetify::spotify() }.unwrap_or("nowhere".into()) } }
    fn tool(&self) -> PathBuf { self.home.join("program") }
    fn own(&self) -> PathBuf { self.home.join("own") }
    fn text(&self, n: &str) -> String { std::fs::read_to_string(self.home.join(n)).unwrap_or_default() }
    /// They were asked for
    pub fn wanted(&self) -> bool { self.home.join("versions.txt").exists() }
    /// Spicetify is there in the version that belongs to ours. A virus scanner may have taken it away.
    pub fn ready(&self) -> bool { self.text("versions.txt").starts_with(VERSION) && self.tool().join("spicetify.exe").exists() }
    /// Before 1.0 a second number stood there, that of a marketplace
    fn is_older(&self) -> bool { self.text("versions.txt").contains(' ') }
    fn off(&self) -> BTreeSet<String> { self.text("off.txt").lines().map(String::from).collect() }
    pub fn turn(&self, name: &str, on: bool) -> Result<()> { let mut l = self.off(); if on { l.remove(name); } else { l.insert(name.into()); } std::fs::write(self.home.join("off.txt"), l.into_iter().collect::<Vec<_>>().join("\n")) }
    /// The user's own first, then those of their Spicetify
    pub fn list(&self) -> Vec<Plugin> {
        let (mut l, off) = (Vec::<Plugin>::new(), self.off());
        if !self.wanted() { return l; }
        for at in [Some(self.own()), Some(self.theirs.clone()), self.is_older().then(|| self.tool())].iter().flatten().flat_map(|h| ["CustomApps", "Extensions"].map(|k| h.join(k))).flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()) {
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
    /// Loads Spicetify if it is not there. Only after somebody has pressed the button that says so.
    pub fn fetch(&self) -> Result<()> {
        if !self.ready() {
            let b = net::get(TOOL.0, HOSTS, 60 << 20).map_err(|e| no(&format!("Spicetify could not be downloaded: {e}")))?;
            self.take_in(&b, TOOL.1)?;
        }
        self.mine()
    }
    /// Nothing of it is unpacked or run before it has been checked
    fn take_in(&self, zip: &[u8], sum: &str) -> Result<()> {
        if sha256(zip) != sum { return Err(no("What arrived is not what was asked for, so it was thrown away")); }
        let work = self.home.join("load");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work)?;
        std::fs::write(work.join("x.zip"), zip)?;
        unpack(&work.join("x.zip"), &work.join("x"))?;
        let _ = std::fs::remove_dir_all(self.tool());
        std::fs::rename(work.join("x"), self.tool())?;
        let _ = std::fs::remove_dir_all(work);
        std::fs::write(self.home.join("versions.txt"), if self.is_older() { format!("{VERSION} and before") } else { VERSION.into() })
    }
    /// Ours holds the key of the bar, and that can change
    fn mine(&self) -> Result<()> {
        std::fs::create_dir_all(self.folder())?;
        let (to, mine) = (self.folder().join(MINE), bridge::extension());
        if std::fs::read_to_string(&to).unwrap_or_default() == mine { Ok(()) } else { std::fs::write(to, mine) }
    }
    /// Deletes Spicetify and what was made with it. Scripts the user has added stay in their folder.
    pub fn remove(&self) -> Result<()> {
        for f in ["versions.txt", "pages.txt", "off.txt"] { match std::fs::remove_file(self.home.join(f)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} } }
        for d in [self.tool(), self.home.join("work"), self.home.join("load"), self.own().join("CustomApps").join("marketplace")] { let _ = std::fs::remove_dir_all(d); }
        self.no_pages();
        let _ = std::fs::remove_file(self.folder().join(MINE));
        // Only what is empty by now
        for d in [self.folder(), self.own().join("CustomApps"), self.own(), self.home.clone()] { let _ = std::fs::remove_dir(d); }
        Ok(())
    }
    /// They can be made again at any time, and take the most room
    pub fn no_pages(&self) { let _ = std::fs::remove_dir_all(self.home.join("pages")); }
    /// What the pages depend on. Pages with another key are old, and no plugins have an empty one.
    pub fn key(&self, version: &str) -> String {
        let l: Vec<Plugin> = self.list().into_iter().filter(|p| p.on).collect();
        if l.is_empty() { return String::new(); }
        let when = |p: &Plugin| if p.app() { p.at.join("index.js") } else { p.at.clone() }.metadata().and_then(|m| m.modified()).map_or(0, |t| t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs());
        format!("{version} {VERSION}\n{}", l.iter().map(|p| format!("{} {}", p.name, when(p))).collect::<Vec<_>>().join("\n"))
    }
    /// Spotify's pages with the plugins in them, made from its package if they are not there yet
    pub fn pages(&self, version: &str, package: &Path) -> Result<Option<PathBuf>> {
        let (key, pages) = (self.key(version), self.home.join("pages"));
        if key.is_empty() { self.no_pages(); return Ok(None); }
        if self.text("pages.txt") == key && pages.join("index.html").exists() { return Ok(Some(pages)); }
        if !self.ready() { return Err(no("Spicetify is missing or too old for the plugins. Download it again on the page Plugins")); }
        self.mine()?;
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
        if self.spotify.join(SCRIPTS).exists() { std::fs::copy(self.spotify.join(SCRIPTS), fake.join(SCRIPTS))?; }
        let (mut scripts, mut apps) = (vec![], vec![]);
        for p in self.list().into_iter().filter(|p| p.on) { let (d, l) = if p.app() { ("CustomApps", &mut apps) } else { ("Extensions", &mut scripts) }; copy(&p.at, &config.join(d).join(&p.name))?; l.push(p.name); }
        std::fs::write(config.join("config-xpui.ini"), settings(&fake, &scripts, &apps))?;
        // Everything it needs is there, so it gets no way out
        const NOWHERE: &str = "http://127.0.0.1:9";
        let mut c = Command::new(self.tool().join("spicetify.exe")).args(["-n", "-q", "backup", "apply"]).envs([("APPDATA", work), ("LOCALAPPDATA", work), ("SPICETIFY_CONFIG", &config)]).envs([("HTTP_PROXY", NOWHERE), ("HTTPS_PROXY", NOWHERE)])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_4000 /* no window, a little behind the others */).spawn().map_err(|e| no(&format!("Spicetify could not be started: {e}")))?;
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
    fn made(name: &str) -> Plugins { let d = std::env::temp_dir().join(format!("hyper-plugins-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("home")).unwrap(); Plugins { home: d.join("home"), theirs: d.join("theirs"), spotify: d.join("spotify") } }
    #[test]
    fn lists_switches_and_notices_changes() {
        let p = made("a");
        assert!(p.list().is_empty() && p.key("1").is_empty() && p.pages("1", Path::new("x")).unwrap().is_none(), "nobody asked for them");
        std::fs::write(p.home.join("versions.txt"), "2.46.7 1.0.12").unwrap();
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
        assert_eq!(l.iter().map(|p| (p.title.as_str(), p.on)).collect::<Vec<_>>(), [("Music in the bar", true), ("Marketplace", true), ("Thing", true), ("True shuffle", true)]);
        assert_eq!(l[2].about, "Does it");
        let key = p.key("1");
        assert!(key.lines().count() == 5 && key != p.key("2"));
        p.turn("shuffle+.js", false).unwrap();
        assert!(!p.list()[3].on && p.key("1") != key);
        p.turn("shuffle+.js", true).unwrap();
        assert_eq!(p.key("1"), key);
        // Somebody who starts today only gets ours, and what they have themselves
        std::fs::write(p.home.join("versions.txt"), VERSION).unwrap();
        assert!(!p.list().iter().any(|p| p.name == "shuffle+.js") && p.list().iter().any(|p| p.name == MINE));
        std::fs::remove_dir_all(p.home.parent().unwrap()).unwrap();
    }
    /// A ZIP with a program in it that is none
    fn small_zip(d: &Path) -> Vec<u8> {
        std::fs::create_dir_all(d.join("in")).unwrap();
        std::fs::write(d.join("in").join("spicetify.exe"), "none").unwrap();
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        assert!(crate::monkey::hidden(tar).args(["-a", "-c", "-f"]).arg(d.join("x.zip")).arg("-C").arg(d.join("in")).arg(".").status().unwrap().success());
        std::fs::read(d.join("x.zip")).unwrap()
    }
    #[test]
    fn checks_what_arrives_and_goes_without_a_trace() {
        let p = made("load");
        let zip = small_zip(p.home.parent().unwrap());
        assert!(p.take_in(&zip, TOOL.1).is_err() && !p.tool().exists() && !p.wanted() && !p.home.join("load").exists(), "another file than the one we know");
        p.take_in(&zip, &sha256(&zip)).unwrap();
        assert!(p.ready() && p.wanted() && !p.home.join("load").exists());
        p.mine().unwrap();
        assert_eq!(p.list().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), [MINE]);
        // The scanner took it, or it is no program: told, and nothing is loaded without being asked
        let package = p.home.parent().unwrap().join("x.zip");
        assert!(p.pages("1", &package).unwrap_err().to_string().contains("could not be started") && !p.home.join("work").exists());
        std::fs::remove_file(p.tool().join("spicetify.exe")).unwrap();
        assert!(p.pages("1", &package).unwrap_err().to_string().contains("Download it again"));
        std::fs::write(p.home.parent().unwrap().join("mine.js"), "// NAME: Mine").unwrap();
        p.add(&p.home.parent().unwrap().join("mine.js")).unwrap();
        p.remove().unwrap();
        assert!(!p.wanted() && p.list().is_empty() && !p.tool().exists() && !p.folder().join(MINE).exists() && p.folder().join("mine.js").exists(), "the script of the user stays");
        std::fs::remove_file(p.folder().join("mine.js")).unwrap();
        p.remove().unwrap();
        assert!(!p.home.exists());
        std::fs::remove_dir_all(p.home.parent().unwrap()).unwrap();
    }
    /// The file its makers offer is the one we know. Works away from Spotify.
    #[test]
    #[ignore = "loads 10 MB from github.com"]
    fn the_official_file_is_the_known_one() {
        let p = made("official");
        net::REAL.store(true, std::sync::atomic::Ordering::SeqCst);
        p.fetch().unwrap();
        assert!(p.ready());
        let o = crate::monkey::hidden(p.tool().join("spicetify.exe")).arg("-v").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), VERSION);
        std::fs::remove_dir_all(p.home.parent().unwrap()).unwrap();
    }
    /// Loads Spicetify and works on a copy of the package
    #[test]
    #[ignore = "needs a Spotify on this PC and the internet"]
    fn the_whole_way() {
        let d = std::env::var_os("AB_KEEP_PLUGINS").map_or(std::env::temp_dir().join(format!("hyper-whole-way-{}", std::process::id())), PathBuf::from);
        let there = spicetify::spotify().expect("no Spotify");
        let p = Plugins { home: d.clone(), theirs: PathBuf::from("nowhere"), spotify: there.clone() };
        std::fs::create_dir_all(&d).unwrap();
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
        let d = std::env::temp_dir().join(format!("hyper-whole-{}", std::process::id()));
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
