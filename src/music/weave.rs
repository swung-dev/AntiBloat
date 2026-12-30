//! Puts our part into Spotify's pages, and takes it out again. Spotify reads its pages from a folder as well as from a package: the folder becomes ours, and the package waits in a safe place.
use super::{look, relight::relight};
use crate::sys::spicetify;
use std::{io::{Error, ErrorKind, Result}, path::{Path, PathBuf}};

const PACKAGE: &str = "xpui.spa";
const FOLDER: &str = "xpui";
/// Our own files, inside Spotify's folder
pub const OURS: &str = "hmusic";
/// As it was called until 1.45, see `was.rs`. What lies there is ours too, and never the way Spotify came.
const BEFORE: &str = "bloatmusic";
const KEY: &str = "plugins.txt";
const HEAD: &str = r#"<link rel="stylesheet" id="hmusic-look" href="/hmusic/look.css"><script src="/hmusic/page.js"></script>"#;

#[derive(Clone)]
pub struct Place { /** Where Spotify's pages are */ pub apps: PathBuf, /** Where the package waits, and what was there before us */ pub safe: PathBuf }
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum State { /** As Spotify came */ Plain, Ours, /** Changed by something else, such as Spicetify */ Others, Missing }
fn read(p: PathBuf) -> String { std::fs::read_to_string(p).unwrap_or_default() }
impl Place {
    pub fn here() -> Place { Place { apps: if crate::DRY { look::home().join("Apps") } else { spicetify::spotify().unwrap_or_default().join("Apps") }, safe: look::home() } }
    fn folder(&self) -> PathBuf { self.apps.join(FOLDER) }
    fn package(&self) -> PathBuf { self.apps.join(PACKAGE) }
    pub fn ours(&self) -> PathBuf { let (new, old) = (self.folder().join(OURS), self.folder().join(BEFORE)); if !new.exists() && old.exists() { old } else { new } }
    pub fn state(&self) -> State {
        // An update of Spotify brings a fresh package, and that wins over what lies there from before
        if self.package().exists() { State::Plain } else if self.ours().join("page.js").exists() { State::Ours } else if self.folder().join("index.html").exists() { State::Others } else { State::Missing }
    }
    /// The package that belongs to this Spotify. Spicetify moves it into a place of its own.
    pub fn source(&self, version: &str, theirs: &Path) -> Result<PathBuf> {
        if self.package().exists() { return Ok(self.package()); }
        // Spicetify writes more behind the version: "1.2.88.484.g3a9ab868"
        let fits = |v: &str| !version.is_empty() && v.trim().strip_prefix(version).is_some_and(|r| r.is_empty() || r.starts_with('.'));
        if fits(&read(self.safe.join("version.txt"))) && self.safe.join(PACKAGE).exists() { return Ok(self.safe.join(PACKAGE)); }
        let old = theirs.join("Backup").join(PACKAGE);
        if old.exists() && read(theirs.join("config-xpui.ini")).lines().filter_map(|l| l.split_once('=')).any(|(n, v)| n.trim() == "version" && fits(v)) { return Ok(old); }
        Err(Error::new(ErrorKind::NotFound, "Spotify's own pages are missing. Install Spotify once more, then try again"))
    }
    /// Puts our part in, over pages with plugins in them if there are some. `key` tells later which plugins those are. Spotify has to be closed.
    pub fn put(&self, version: &str, source: &Path, plugins: Option<&Path>, key: &str) -> Result<()> {
        let was = self.state();
        let fresh = self.apps.join("xpui.fresh");
        let _ = std::fs::remove_dir_all(&fresh);
        std::fs::create_dir_all(&fresh)?;
        match plugins { Some(p) => copy(p, &fresh)?, None => unpack(source, &fresh)? }
        weave(&fresh)?;
        std::fs::create_dir_all(fresh.join(OURS))?;
        std::fs::write(fresh.join(OURS).join("page.js"), script())?;
        std::fs::write(fresh.join(OURS).join(KEY), key)?;
        // The package is safe before anything of Spotify is touched
        std::fs::create_dir_all(&self.safe)?;
        let safe = self.safe.join(PACKAGE);
        if source != safe { std::fs::copy(source, self.safe.join("package.new"))?; std::fs::rename(self.safe.join("package.new"), &safe)?; }
        std::fs::write(self.safe.join("version.txt"), version)?;
        let before = self.safe.join("before");
        // An update has made it useless
        if was != State::Ours { let _ = std::fs::remove_dir_all(&before); }
        if was == State::Others { copy(&self.folder(), &before)?; }
        // What the look needs moves along
        if self.ours().exists() { for e in std::fs::read_dir(self.ours())?.flatten().filter(|e| e.file_name() != "page.js" && e.file_name() != KEY) { let _ = std::fs::rename(e.path(), fresh.join(OURS).join(e.file_name())); } }
        // The old folder goes last, so that Spotify is never without pages
        let old = self.apps.join("xpui.old");
        let _ = std::fs::remove_dir_all(&old);
        if self.folder().exists() { std::fs::rename(self.folder(), &old)?; }
        if let Err(e) = std::fs::rename(&fresh, self.folder()) { let _ = std::fs::rename(&old, self.folder()); return Err(e); }
        let _ = std::fs::remove_dir_all(&old);
        if self.package().exists() { std::fs::remove_file(self.package())?; }
        Ok(())
    }
    /// Leaves Spotify as it was before us
    pub fn take_out(&self) -> Result<()> {
        if self.state() == State::Ours {
            let (before, package) = (self.safe.join("before"), self.safe.join(PACKAGE));
            // Back first, then away: Spotify always has pages
            if !before.exists() { std::fs::copy(&package, self.package())?; }
            std::fs::remove_dir_all(self.folder())?;
            if before.exists() { copy(&before, &self.folder())?; let _ = std::fs::remove_dir_all(before); }
        }
        for n in [PACKAGE, "version.txt"] { let _ = std::fs::remove_file(self.safe.join(n)); }
        Ok(())
    }
    /// It was put in, also if an update of Spotify or of Hyper came in between
    pub fn wanted(&self) -> bool { self.safe.join("version.txt").exists() }
    /// It is there just as this program would put it in, with the plugins `key` stands for
    pub fn current(&self, key: &str) -> bool { self.state() == State::Ours && read(self.ours().join("page.js")) == script() && read(self.ours().join(KEY)) == key }
}
/// Says which version it is from, so that an older one is noticed
fn script() -> String { format!("// {}\n{}", env!("CARGO_PKG_VERSION"), include_str!("inside/page.js")) }
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    if from.is_file() { if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; } return std::fs::copy(from, to).map(drop); }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? { let e = e?; copy(&e.path(), &to.join(e.file_name()))?; }
    Ok(())
}
/// A package of Spotify is a ZIP. Windows' own tar.exe reads it, and does not write outside of the folder.
pub fn unpack(file: &Path, to: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(to)?;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\tar.exe");
    let o = std::process::Command::new(tar).arg("-xf").arg(file).arg("-C").arg(to).creation_flags(0x0800_0000).output()?;
    if o.status.success() { Ok(()) } else { Err(Error::new(ErrorKind::InvalidData, "Spotify's package cannot be read")) }
}
fn weave(d: &Path) -> Result<()> {
    let no = || Error::new(ErrorKind::InvalidData, "Spotify's pages have changed too much");
    let page = std::fs::read_to_string(d.join("index.html")).map_err(|_| no())?;
    let at = page.find("</head>").ok_or_else(no)?;
    std::fs::write(d.join("index.html"), format!("{}{HEAD}{}", &page[..at], &page[at..]))?;
    fn styles(d: &Path) -> Result<()> {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            if p.is_dir() { styles(&p)?; } else if p.extension().is_some_and(|e| e == "css") && let Ok(s) = std::fs::read_to_string(&p) { std::fs::write(&p, relight(&s))?; }
        }
        Ok(())
    }
    styles(d)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A small Spotify: a package with a page and styles
    pub fn stand_in(name: &str) -> Place {
        let d = std::env::temp_dir().join(format!("hyper-weave-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (p, s) = (Place { apps: d.join("Apps"), safe: d.join("safe") }, d.join("in"));
        std::fs::create_dir_all(s.join("sub")).unwrap();
        std::fs::create_dir_all(&p.apps).unwrap();
        std::fs::write(s.join("index.html"), "<html><head><title>x</title></head><body></body></html>").unwrap();
        std::fs::write(s.join("sub").join("a.css"), ".a{color:#fff;background-color:#121212}").unwrap();
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        assert!(std::process::Command::new(tar).args(["-a", "-c", "-f"]).arg(d.join("x.zip")).arg("-C").arg(&s).arg(".").status().unwrap().success());
        std::fs::rename(d.join("x.zip"), p.apps.join(PACKAGE)).unwrap();
        p
    }
    fn done(p: &Place) { std::fs::remove_dir_all(p.apps.parent().unwrap()).unwrap(); }
    #[test]
    fn goes_in_and_comes_out() {
        let p = stand_in("a");
        let nobody = Path::new("nowhere");
        let own = std::fs::read(p.package()).unwrap();
        assert!(p.state() == State::Plain && !p.wanted());
        p.put("1.2.3", &p.source("1.2.3", nobody).unwrap(), None, "").unwrap();
        assert!(p.state() == State::Ours && p.wanted() && p.current("") && !p.current("other plugins") && !p.package().exists());
        let page = read(p.folder().join("index.html"));
        assert!(page.contains("/hmusic/page.js") && page.find(HEAD).unwrap() < page.find("</head>").unwrap());
        assert!(read(p.folder().join("sub").join("a.css")).contains("var(--k-card,#121212)"));
        // Once more, with what the look has put there
        std::fs::write(p.ours().join("look.json"), "{}").unwrap();
        p.put("1.2.3", &p.source("1.2.3", nobody).unwrap(), None, "k").unwrap();
        assert!(p.current("k") && p.ours().join("look.json").exists() && read(p.folder().join("index.html")).matches("page.js").count() == 1);
        assert!(p.source("1.2.4", nobody).is_err(), "the package of another version does not fit");
        p.take_out().unwrap();
        assert!(p.state() == State::Plain && !p.wanted() && !p.folder().exists() && std::fs::read(p.package()).unwrap() == own, "bit by bit as it was");
        p.take_out().unwrap();
        done(&p);
    }
    /// Put in while this was AntiBloat: ours, and never kept as the way Spotify came
    #[test]
    fn knows_its_own_old_name() {
        let p = stand_in("old");
        p.put("1.2.3", &p.source("1.2.3", Path::new("nowhere")).unwrap(), None, "").unwrap();
        std::fs::rename(p.folder().join(OURS), p.folder().join(BEFORE)).unwrap();
        std::fs::write(p.ours().join("look.css"), "a{}").unwrap();
        assert!(p.state() == State::Ours && p.wanted());
        std::fs::write(p.ours().join("page.js"), "// 1.45.0").unwrap();
        assert!(!p.current(""), "so it is put in anew");
        p.put("1.2.3", &p.source("1.2.3", Path::new("nowhere")).unwrap(), None, "").unwrap();
        assert!(p.current("") && p.folder().join(OURS).join("look.css").exists() && !p.folder().join(BEFORE).exists() && !p.safe.join("before").exists());
        std::fs::rename(p.folder().join(OURS), p.folder().join(BEFORE)).unwrap();
        p.take_out().unwrap();
        assert!(p.state() == State::Plain && !p.folder().exists());
        done(&p);
    }
    /// Works on a copy. AB_KEEP: a folder where the pages are left to be looked at.
    #[test]
    #[ignore = "needs a Spotify on this PC"]
    fn the_real_one() {
        let d = std::env::var_os("AB_KEEP").map_or(std::env::temp_dir().join(format!("hyper-real-{}", std::process::id())), PathBuf::from);
        let there = spicetify::spotify().expect("no Spotify");
        let v = super::super::work::version(&there.join("Spotify.exe"));
        let real = Place { apps: there.join("Apps"), safe: look::home() };
        println!("version {v}, {:?}", real.state());
        let p = Place { apps: d.join("Apps"), safe: d.join("safe") };
        std::fs::create_dir_all(&p.apps).unwrap();
        std::fs::copy(real.source(&v, &spicetify::folder()).unwrap(), p.package()).unwrap();
        let own = std::fs::read(p.package()).unwrap();
        let t = std::time::Instant::now();
        p.put(&v, &p.source(&v, Path::new("x")).unwrap(), None, "").unwrap();
        super::super::dress::put(&look::Look::of(look::READY[2].1), &p.ours()).unwrap();
        println!("put in within {:?}", t.elapsed());
        // What the styles hold on to has to be somewhere in Spotify
        fn all(d: &Path, o: &mut Vec<u8>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.file_name().is_some_and(|n| n == OURS) { continue; }
            if p.is_dir() { all(&p, o); } else if p.extension().is_some_and(|e| e == "js" || e == "css" || e == "html") { o.extend(std::fs::read(p).unwrap()); } } }
        let mut b = vec![];
        all(&p.folder(), &mut b);
        if let Ok(s) = std::fs::read(there.join("v8_context_snapshot.bin")) { b.extend(s); }
        let has = |s: &str| b.windows(s.len()).any(|w| w == s.as_bytes()) || { let u: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect(); b.windows(u.len()).any(|w| w == u) };
        let css = std::fs::read_to_string(p.ours().join("look.css")).unwrap() + include_str!("inside/turning.css") + include_str!("inside/lyrics.css") + include_str!("inside/page.js");
        let mut names: Vec<&str> = css.split("data-testid=\"").skip(1).filter_map(|r| r.split('"').next()).chain(["Desktop_LeftSidebar_Id", "Desktop_PanelContainer_Id", "main-view", "global-nav-bar", "encore-dark-theme", "encore-inverted-light-set", "encore-bright-accent-set"]).collect();
        names.sort();
        names.dedup();
        let gone: Vec<&str> = names.iter().copied().filter(|n| !has(n)).collect();
        println!("{} names, not found: {gone:?}", names.len());
        println!("{} colours have a name now", String::from_utf8_lossy(&b).matches("var(--k-").count());
        if let Some(film) = std::env::var_os("AB_FILM") {
            for (n, (name, l)) in look::READY.iter().enumerate() { super::super::dress::put(&look::Look::of(l), &d.join("looks").join(format!("{n} {name}")).join(OURS)).unwrap(); }
            super::super::dress::put(&look::Look::of(&[("tone", "dark"), ("behind", "my own"), ("picture", &film.to_string_lossy()), ("solid", "50"), ("frosted", "20")]), &d.join("looks").join("8 Film").join(OURS)).unwrap();
        }
        if std::env::var_os("AB_KEEP").is_none() { p.take_out().unwrap(); assert_eq!(std::fs::read(p.package()).unwrap(), own); std::fs::remove_dir_all(d).unwrap(); }
    }
    #[test]
    fn an_update_of_spotify_is_noticed() {
        let p = stand_in("b");
        p.put("1", &p.source("1", Path::new("x")).unwrap(), None, "").unwrap();
        std::fs::write(p.package(), "new").unwrap();
        assert!(p.state() == State::Plain && p.wanted() && !p.current(""));
        assert!(p.put("2", &p.package(), None, "").is_err() && p.package().exists(), "what cannot be read leaves Spotify alone");
        done(&p);
    }
    #[test]
    fn spicetify_comes_back() {
        let p = stand_in("c");
        let theirs = p.safe.join("theirs");
        std::fs::create_dir_all(theirs.join("Backup")).unwrap();
        std::fs::rename(p.package(), theirs.join("Backup").join(PACKAGE)).unwrap();
        std::fs::write(theirs.join("config-xpui.ini"), "[Backup]\nversion = 1.2.88.484.g3a9ab868\n").unwrap();
        std::fs::create_dir_all(p.folder()).unwrap();
        std::fs::write(p.folder().join("index.html"), "theirs").unwrap();
        assert_eq!(p.state(), State::Others);
        assert!(p.source("1.2.8", &theirs).is_err());
        p.put("1.2.88.484", &p.source("1.2.88.484", &theirs).unwrap(), None, "").unwrap();
        assert_eq!(p.state(), State::Ours);
        p.take_out().unwrap();
        assert!(p.state() == State::Others && read(p.folder().join("index.html")) == "theirs" && !p.safe.join("before").exists());
        done(&p);
    }
}
