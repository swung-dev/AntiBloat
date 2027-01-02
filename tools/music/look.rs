//! Everything that can be set about how Spotify looks: one table that the files, the window and the styles go by.
use crate::ui;
use std::{collections::BTreeMap, path::{Path, PathBuf}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { /** Lowest, highest, step and unit */ Number(f32, f32, f32, &'static str), Switch, Choice(&'static [&'static str]), /** Empty: the look decides */ Colour, Font, /** A picture, a GIF, a film, or a folder with several */ Picture, File }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Colours, Background, Panels, Letters, Motion, Clean }
/// `needs`: another setting, and the values of it with which this one means anything
pub struct Field { pub group: Group, pub name: &'static str, pub kind: Kind, pub usual: &'static str, pub needs: Option<(&'static str, &'static [&'static str])>, pub note: &'static str }
use Group::*;
use Kind::*;
const fn f(group: Group, name: &'static str, kind: Kind, usual: &'static str, note: &'static str) -> Field { Field { group, name, kind, usual, needs: None, note } }
const fn b(name: &'static str, kind: Kind, usual: &'static str, with: &'static [&'static str], note: &'static str) -> Field { Field { group: Background, name, kind, usual, needs: Some(("behind", with)), note } }
const OWN: &[&str] = &["my own"];
const TWO: &[&str] = &["two colours"];
const SEEN: &[&str] = &["my own", "the cover"];
const ANY: &[&str] = &["my own", "the cover", "two colours"];
/// A choice about Spotify's terms and not about looks: another look never changes it
const OFFERS: &str = "hide offers";
pub const FIELDS: &[Field] = &[
    f(Colours, "tone", Choice(&["like Hyper", "light", "dark", "as Spotify made it"]), "like Hyper", ""),
    f(Colours, "accent", Colour, "", "Buttons, progress and what is chosen"),
    f(Colours, "accent from the cover", Switch, "no", "Follows the song that plays"),
    f(Colours, "page", Colour, "", "Behind everything"),
    f(Colours, "panels", Colour, "", ""),
    f(Colours, "letters", Colour, "", ""),
    f(Colours, "quiet letters", Colour, "", "Artists, times and hints"),
    f(Background, "behind", Choice(&["nothing", "my own", "the cover", "two colours"]), "nothing", ""),
    b("picture", Picture, "", OWN, "A picture, a GIF, an MP4 or WebM video, or a folder with several"),
    b("next picture", Number(0.0, 120.0, 1.0, "min"), "10", OWN, "For a folder"),
    b("fit", Choice(&["fill", "whole", "stretch", "tile"]), "fill", OWN, ""),
    b("speed", Number(25.0, 200.0, 5.0, "%"), "100", OWN, "For videos"),
    b("first colour", Colour, "", TWO, ""),
    b("second colour", Colour, "", TWO, ""),
    b("direction", Number(0.0, 360.0, 15.0, "\u{B0}"), "135", TWO, ""),
    b("blur", Number(0.0, 100.0, 2.0, "px"), "0", SEEN, ""),
    b("brightness", Number(10.0, 150.0, 5.0, "%"), "100", ANY, ""),
    b("colourfulness", Number(0.0, 200.0, 5.0, "%"), "100", ANY, ""),
    b("drift", Switch, "no", SEEN, "Moves slowly, like a living wallpaper"),
    b("rest in the background", Switch, "yes", ANY, "Nothing moves while Spotify is not seen"),
    f(Panels, "solid", Number(0.0, 100.0, 5.0, "%"), "100", "Less lets the background through"),
    f(Panels, "frosted", Number(0.0, 60.0, 2.0, "px"), "0", "Blurs what is behind the panels"),
    f(Panels, "rounding", Number(0.0, 32.0, 1.0, "px"), "14", ""),
    f(Panels, "gap", Number(0.0, 24.0, 1.0, "px"), "8", ""),
    f(Panels, "edges", Choice(&["none", "thin", "strong", "dashed"]), "thin", ""),
    f(Panels, "player", Choice(&["at the edge", "floating"]), "at the edge", ""),
    f(Panels, "covers", Choice(&["rounded", "square", "round"]), "rounded", ""),
    f(Letters, "font", Font, "", ""),
    f(Letters, "size", Number(80.0, 140.0, 5.0, "%"), "100", ""),
    f(Letters, "lyrics", Number(70.0, 200.0, 5.0, "%"), "100", "Size of the lyrics"),
    f(Letters, "thick", Switch, "no", ""),
    f(Motion, "motion", Choice(&["springy", "calm", "none"]), "springy", ""),
    f(Motion, "turning cover", Switch, "no", "The cover turns like a record while the song plays"),
    f(Motion, "soft lyrics", Switch, "yes", "Lines that are not sung right now blur a little"),
    f(Clean, OFFERS, Switch, "no", "Hides Premium buttons, banners and sponsored cards. Spotify's terms may not allow that. Spoken adverts stay"),
    f(Clean, "hide friends", Switch, "no", ""),
    f(Clean, "hide legal links", Switch, "yes", ""),
    f(Clean, "hide podcasts", Switch, "no", "Their row on the start page and in the library"),
    f(Clean, "hide song films", Switch, "no", "The short videos in place of the cover"),
    f(Clean, "own styles", File, "", "A CSS file of yours, on top of everything. What it would load from the internet is left out"),
];
/// Looks to begin with, each with what it changes
pub const READY: [(&str, &[(&str, &str)]); 8] = [
    ("Hyper-Suite", &[]),
    ("Night", &[("tone", "dark")]),
    ("Glass", &[("tone", "dark"), ("behind", "the cover"), ("blur", "60"), ("brightness", "60"), ("colourfulness", "140"), ("drift", "yes"), ("solid", "35"), ("frosted", "30"), ("rounding", "18"), ("player", "floating"), ("accent from the cover", "yes")]),
    ("Morning", &[("tone", "light"), ("behind", "two colours"), ("first colour", "FFD9B8"), ("second colour", "C9D8FF"), ("solid", "60"), ("frosted", "24"), ("rounding", "20"), ("player", "floating")]),
    ("Record", &[("tone", "dark"), ("page", "120D0A"), ("panels", "1C1511"), ("accent", "E8A860"), ("covers", "round"), ("turning cover", "yes")]),
    ("Terminal", &[("tone", "dark"), ("page", "0A0A0A"), ("panels", "0A0A0A"), ("accent", "FFFFFF"), ("font", "Cascadia Mono"), ("edges", "dashed"), ("rounding", "4"), ("gap", "14"), ("covers", "square"), ("motion", "calm")]),
    ("Paper", &[("tone", "light"), ("page", "EFE9DD"), ("panels", "FBF7EE"), ("letters", "3A3128"), ("quiet letters", "85796A"), ("accent", "B4542C"), ("font", "Georgia"), ("rounding", "6")]),
    ("Spotify", &[("tone", "as Spotify made it"), ("rounding", "8"), ("edges", "none"), ("motion", "none"), ("hide legal links", "no"), ("soft lyrics", "no")]),
];
/// How a setting or one of its values is called in the window. Its name in the files stays, or looks from before would lose it.
pub fn label(name: &str) -> String {
    match name { "letters" => "Text", "quiet letters" => "Secondary text", "size" => "Text size", "lyrics" => "Lyrics size", "thick" => "Bold", "behind" => "Background", "next picture" => "Change the picture every", "solid" => "Opacity", "drift" => "Slow movement", "rest in the background" => "Pause while hidden", "hide song films" => "Hide short videos", "like Hyper" => "Like Hyper-Suite", _ => return super::upper(name) }.into()
}
pub fn about(name: &str) -> Option<&'static Field> { FIELDS.iter().find(|f| f.name == name) }

/// What was chosen. Everything else is as usual.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Look(BTreeMap<String, String>);
impl Look {
    pub fn of(l: &[(&str, &str)]) -> Look { let mut k = Look::default(); for (n, v) in l { k.set(n, v); } k }
    /// Leaves out what is no setting, or not possible. Looks come from strangers too.
    pub fn read(text: &str) -> Look {
        let Ok(l) = serde_json::from_str::<BTreeMap<String, serde_json::Value>>(text) else { return Look::default() };
        let mut k = Look::default();
        for (n, v) in &l { if let Some(v) = v.as_str() { k.set(n, v); } }
        // Before 1.0 it was on as long as nothing else was written there, and whoever has it keeps it
        if !l.contains_key(OFFERS) { k.set(OFFERS, "yes"); }
        k
    }
    pub fn text(&self) -> String { let mut l = self.0.clone(); l.insert(OFFERS.into(), self.get(OFFERS).into()); serde_json::to_string_pretty(&l).unwrap_or_default() }
    /// This look with the choice that `now` has made about offers
    pub fn over(mut self, now: &Look) -> Look { self.set(OFFERS, now.get(OFFERS)); self }
    pub fn get(&self, name: &str) -> &str { self.0.get(name).map(String::as_str).or_else(|| about(name).map(|f| f.usual)).unwrap_or("") }
    pub fn number(&self, name: &str) -> f32 { self.get(name).parse().unwrap_or(0.0) }
    pub fn is(&self, name: &str) -> bool { self.get(name) == "yes" }
    pub fn colour(&self, name: &str) -> Option<u32> { colour(self.get(name)) }
    pub fn own(&self, name: &str) -> bool { self.0.contains_key(name) }
    pub fn set(&mut self, name: &str, v: &str) { let Some(f) = about(name).filter(|f| fits(f.kind, v)) else { return }; if v == f.usual { self.0.remove(name); } else { self.0.insert(name.into(), v.into()); } }
    /// Whether a setting does anything with the others as they are
    pub fn matters(&self, f: &Field) -> bool { f.needs.is_none_or(|(of, with)| with.contains(&self.get(of))) }
    pub fn dark(&self) -> bool { match self.get("tone") { "light" => false, "like Hyper" => ui::theme().dark, _ => true } }
    pub fn original(&self) -> bool { self.get("tone") == "as Spotify made it" }
}
fn fits(k: Kind, v: &str) -> bool {
    match k {
        Number(low, high, ..) => v.parse::<f32>().is_ok_and(|n| (low..=high).contains(&n)),
        Switch => ["yes", "no"].contains(&v),
        Choice(l) => l.contains(&v),
        Colour => v.is_empty() || colour(v).is_some(),
        // Stands between quotes in the styles
        Font => v.len() < 80 && !v.contains(['"', '\\', ';', '{', '}', '<', '\n']),
        // Nothing on another PC: a server would learn who opens the look
        Picture | File => !v.contains(['"', '\n']) && v.chars().take(2).filter(|c| "\\/".contains(*c)).count() < 2,
    }
}
pub fn colour(s: &str) -> Option<u32> { (s.len() == 6 && s.is_ascii()).then(|| u32::from_str_radix(s, 16).ok()).flatten() }

/// Everything of hMusic. Each test has a place of its own.
pub fn home() -> PathBuf {
    if crate::DRY { return std::env::temp_dir().join(format!("hyper-music-{}-{}", std::process::id(), unsafe { windows::Win32::System::Threading::GetCurrentThreadId() })); }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Hyper Desktop\Music") }
pub fn load() -> Look { of_file(&home().join("look.json")) }
/// A look is a few hundred letters. Anything large is something else.
pub fn of_file(p: &Path) -> Look { if p.metadata().is_ok_and(|m| m.len() < 1 << 20) { Look::read(&std::fs::read_to_string(p).unwrap_or_default()) } else { Look::default() } }
pub fn save(k: &Look) { let _ = std::fs::create_dir_all(home()); if let Err(e) = std::fs::write(home().join("look.json"), k.text()) { crate::log(&format!("music: the look was not saved: {e}")); } }
fn looks() -> PathBuf { home().join("looks") }
/// Looks that were kept, by name
pub fn kept() -> Vec<(String, Look)> {
    let mut l: Vec<_> = std::fs::read_dir(looks()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| Some((p.file_stem()?.to_string_lossy().to_string(), of_file(&p)))).collect();
    l.sort_by_key(|x| x.0.to_lowercase());
    l
}
fn file_of(name: &str) -> PathBuf { let n: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).take(60).collect(); looks().join(format!("{}.json", n.trim().trim_end_matches(['.', ' ']))) }
pub fn keep(name: &str, k: &Look) { let _ = std::fs::create_dir_all(looks()); if let Err(e) = std::fs::write(file_of(name), k.text()) { crate::log(&format!("music: {e}")); } }
/// `name`, or with a number behind it if a look has that name already
pub fn free(name: &str) -> String { (1..).map(|n| if n == 1 { name.to_string() } else { format!("{name} {n}") }).find(|n| !file_of(n).exists()).unwrap_or_default() }
pub fn forget(name: &str) { let _ = std::fs::remove_file(file_of(name)); }
pub const FILMS: [&str; 4] = ["mp4", "webm", "m4v", "mov"];
pub const STILLS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "svg"];
pub fn picture(p: &Path) -> bool { p.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| FILMS.contains(&e.as_str()) || STILLS.contains(&e.as_str())) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_takes_what_is_possible() {
        let k = Look::read(r#"{"tone":"dark","accent":"zz0000","blur":"400","rounding":"20","font":"a\";}","picture":"\\\\server\\x.png","drift":true,"nonsense":"1","gap":"8","hide offers":"no"}"#);
        assert_eq!(k, Look::of(&[("tone", "dark"), ("rounding", "20")]));
        for (p, good) in [("//server/x.png", false), (r"\/server\x.png", false), (r"\\?\UNC\server\x.png", false), (r"C:\x.png", true), ("", true)] { assert_eq!(fits(Picture, p) && fits(File, p), good, "{p}"); }
        assert_eq!(Look::read(&k.text()), k);
        // From before 1.0: what was on without a word stays on. New ones begin without it, and another look does not decide about it.
        assert!(Look::read("{}").is(OFFERS) && Look::read(r#"{"tone":"dark"}"#).is(OFFERS) && !Look::default().is(OFFERS) && !Look::read(&Look::default().text()).is(OFFERS));
        assert!(Look::of(READY[3].1).over(&Look::read("{}")).is(OFFERS) && !Look::read("{}").over(&k).is(OFFERS));
        assert!(Look::read("not json") == Look::default() && k.dark() && !k.original());
        for (name, l) in READY { let k = Look::of(l); assert!(l.iter().all(|(n, v)| k.get(n) == *v), "{name}"); }
        assert!(FIELDS.iter().all(|f| fits(f.kind, f.usual) && f.needs.is_none_or(|n| matches!(about(n.0).unwrap().kind, Choice(l) if n.1.iter().all(|v| l.contains(v))))));
        assert!(!Look::default().matters(about("blur").unwrap()) && Look::of(&[("behind", "the cover")]).matters(about("blur").unwrap()));
    }
    #[test]
    fn keeps_looks_by_name() {
        let k = Look::of(&[("gap", "20")]);
        keep("a/b: c?.", &k);
        assert_eq!(kept(), [("a b  c".to_string(), k.clone())]);
        assert_eq!((free("a b  c"), free("new")), ("a b  c 2".into(), "new".into()));
        keep(&free("a b  c"), &k);
        assert!(kept().len() == 2 && free("a b  c") == "a b  c 3");
        forget("a b  c 2");
        forget("a/b: c?.");
        assert!(kept().is_empty());
        let _ = std::fs::remove_dir_all(home());
    }
}
