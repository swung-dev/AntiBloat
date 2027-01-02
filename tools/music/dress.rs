//! Turns a look into what Spotify's page reads: a style sheet, and a short list for the script.
use super::{look::{FILMS, Look, picture}, weave::OURS};
use crate::ui::{draw::Color, theme};
use std::{fmt::Write, hash::{DefaultHasher, Hash, Hasher}, io::Result, path::{Path, PathBuf}};

/// Of a folder with pictures, no more than these take turns
const MOST: usize = 100;
#[derive(Clone, Copy, Debug)]
pub struct Palette { pub accent: u32, pub page: u32, pub card: u32, pub ink: u32, pub quiet: u32 }
fn mix(a: u32, b: u32, t: f32) -> u32 { Color(a, 1.0).mix(Color(b, 1.0), t).0 }
/// How light a colour seems, from 0 to 1
pub fn light(c: u32) -> f32 { Color(c, 1.0).light() }
/// The colours that run into each other behind everything
pub fn two(k: &Look) -> [u32; 2] { let a = palette(k).accent; [k.colour("first colour").unwrap_or(a), k.colour("second colour").unwrap_or(mix(a, 0x5050FF, 0.6))] }
pub fn palette(k: &Look) -> Palette {
    if k.original() { return Palette { accent: 0x1ED760, page: 0x000000, card: 0x121212, ink: 0xFFFFFF, quiet: 0xB3B3B3 }; }
    let t = theme();
    // Like the windows of Hyper: the same colours, whatever is chosen there
    let usual = if k.get("tone") == "like Hyper" { [t.back.0, mix(t.back.0, t.card.0, t.card.1), t.strong.0, t.ash.0] } else if k.dark() { [0x0E0E10, 0x18181B, 0xF5F5F7, 0xA1A1A8] } else { [0xF5F5F7, 0xFFFFFF, 0x1D1D1F, 0x6E6E76] };
    let own = |n: &str, u: u32| k.colour(n).unwrap_or(u);
    let card = own("panels", usual[1]);
    let ink = own("letters", usual[2]);
    // It has to be seen on the panels. A white one, which is no colour at all, turns with the letters.
    let accent = if t.accent.vivid() { t.accent.seen(Color(card, 1.0), 3.0).0 } else if t.accent.against(Color(card, 1.0)) < 3.0 { ink } else { t.accent.0 };
    Palette { accent: own("accent", accent), page: own("page", usual[0]), card, ink, quiet: own("quiet letters", usual[3]) }
}
pub fn css(k: &Look) -> String {
    let mut o = String::new();
    let part = |n: &str| k.number(n) / 100.0;
    let p = palette(k);
    if !k.original() {
        // What a panel is made of tells more than the name of the look: its colours may be anybody's own
        let dark = light(p.card) < 0.5;
        let accent = if k.is("accent from the cover") { format!("var(--k-cover, #{:06x})", p.accent) } else { format!("#{:06x}", p.accent) };
        let _ = writeln!(o, ":root {{ --k-accent: {accent}; --k-on-accent: #{:06x}; --k-ground: #{:06x}; --k-panel: #{:06x}; --k-page: var(--k-ground); --k-card: var(--k-panel); --k-lift: #{:06x}; --k-press: #{:06x}; --k-ink: #{:06x}; --k-quiet: #{:06x}; --k-line: #{:06x}; --k-under: #{:06x}; --k-shade: {}; }}\nhtml {{ color-scheme: {} !important; }}",
            if light(p.accent) > 0.72 { 0x000000 } else { 0xFFFFFF }, p.page, p.card, mix(p.card, p.ink, 0.05), mix(p.card, p.ink, 0.11), p.ink, p.quiet, mix(p.card, p.ink, 0.10), p.card, if dark { 1.0 } else { 0.35 }, if dark { "dark" } else { "light" });
        o += include_str!("inside/colours.css");
        o += include_str!("inside/suite.css");
    }
    o += include_str!("inside/plugins.css");
    for (names, c) in [("text selected-row", p.ink), ("subtext misc", p.quiet), ("main player", p.card), ("main-elevated highlight card", mix(p.card, p.ink, 0.05)), ("highlight-elevated tab-active button-disabled", mix(p.card, p.ink, 0.11)), ("sidebar", p.page), ("shadow", 0), ("button button-active notification", p.accent)] {
        for n in names.split(' ') { let _ = writeln!(o, ":root {{ --spice-rgb-{n}: {},{},{}; }}", c >> 16 & 255, c >> 8 & 255, c & 255); }
    }
    let behind = k.get("behind");
    let _ = writeln!(o, ":root {{ --k-round: {}px; --k-gap: {}px; --k-solid: {}%; --k-frost: {}px; --k-blur: {}px; --k-bright: {}; --k-full: {}; --k-lyrics: {}; }}", k.number("rounding"), k.number("gap"), if behind == "nothing" { 100.0 } else { k.number("solid") }, k.number("frosted"), k.number("blur"), part("brightness"), part("colourfulness"), part("lyrics"));
    o += include_str!("inside/shape.css");
    if behind != "nothing" {
        o += include_str!("inside/behind.css");
        // Only where they do something: a filter that changes nothing costs as much as any other, and Chromium sometimes left the page behind it empty
        if ["blur", "brightness", "colourfulness"].iter().any(|n| k.number(n) != if *n == "blur" { 0.0 } else { 100.0 }) { o += "#hmusic-back { filter: blur(var(--k-blur)) brightness(var(--k-bright)) saturate(var(--k-full)); }\n"; }
        if k.number("frosted") > 0.0 && k.number("solid") < 100.0 { o += "#Desktop_LeftSidebar_Id, #main-view, #Desktop_PanelContainer_Id, #global-nav-bar { backdrop-filter: blur(var(--k-frost)) saturate(1.25); }\n"; }
    }
    if behind == "two colours" { let [a, b] = two(k); let _ = writeln!(o, "#hmusic-back {{ background: linear-gradient({}deg, #{a:06x}, #{b:06x}); }}", k.number("direction")); }
    let _ = writeln!(o, "#hmusic-back > * {{ object-fit: {}; }}", match k.get("fit") { "whole" => "contain", "stretch" => "fill", _ => "cover" });
    let font = match k.get("font") { "" if !k.original() => "Segoe UI Variable Text", f => f };
    if !font.is_empty() { let s = format!("\"{font}\", \"Segoe UI\", sans-serif"); let _ = writeln!(o, ":root, body, body * {{ --encore-body-font-stack: {s} !important; --encore-title-font-stack: {s} !important; --encore-variable-font-stack: {s} !important; }}\nbody, body :is(button, input) {{ font-family: {s}; }}"); }
    if k.number("size") != 100.0 { let _ = writeln!(o, "body {{ zoom: {}; }}", part("size")); }
    let mut say = |s: &str| { o += s; o += "\n"; };
    if k.is("thick") { say("body, body * { font-weight: 600 !important; }"); }
    match k.get("edges") { "none" => {} e => say(&format!(":root {{ --k-edge: {} color-mix(in srgb, var(--k-ink, #fff) {}%, transparent); }}", if e == "strong" { "2px solid" } else if e == "dashed" { "1px dashed" } else { "1px solid" }, if e == "strong" { 26 } else if e == "dashed" { 40 } else { 9 })) }
    if k.get("player") == "floating" { say(include_str!("inside/floating.css")); }
    say(match k.get("covers") { "square" => ":root { --k-cover-round: 0px; }", "round" => ":root { --k-cover-round: 50%; }", _ => ":root { --k-cover-round: min(var(--k-round), 14px); }" });
    match k.get("motion") { "none" => say("*, ::before, ::after { transition-duration: 0s !important; animation-duration: 0s !important; }"), "calm" => {} _ => say(include_str!("inside/springy.css")) }
    for (n, s) in [
        ("turning cover", include_str!("inside/turning.css")), ("soft lyrics", include_str!("inside/lyrics.css")), ("hide offers", include_str!("inside/offers.css")),
        ("hide friends", "[data-testid=\"friend-activity\"], [data-testid=\"buddy-feed\"], #global-nav-bar button[aria-label*=\"friend\" i] { display: none !important; }"),
        ("hide legal links", "[data-testid=\"left-sidebar-legal-links\"], [data-testid=\"left-sidebar-footer\"], [data-testid=\"footer-div\"], .main-view-container__mh-footer-container { display: none !important; }"),
        ("hide podcasts", "#main-view section:has(a[href^=\"/show/\"], a[href^=\"/episode/\"]):not(:has(a[href^=\"/playlist/\"], a[href^=\"/album/\"], a[href^=\"/artist/\"])), #main-view a[href*=\"podcasts\"], #main-view a[href*=\"audiobooks\"] { display: none !important; }"),
        ("hide song films", "#Desktop_PanelContainer_Id [data-testid*=\"canvas\" i] video { display: none !important; }"),
    ] { if k.is(n) { say(s); } }
    if let Ok(own) = std::fs::read_to_string(k.get("own styles")) { say(&at_home(&own)); }
    o
}
/// Styles without what they would load from the internet: whoever keeps such a font or picture would learn who listens to music, and when.
fn at_home(css: &str) -> String {
    let (low, mut o, mut at) = (css.to_ascii_lowercase(), String::new(), 0);
    while let Some((n, import)) = [("@import", true), ("url(", false)].iter().filter_map(|w| low[at..].find(w.0).map(|n| (at + n, w.1))).min() {
        o += &css[at..n];
        if import { at = low[n..].find(';').map_or(css.len(), |e| n + e + 1); continue; }
        let inner = low[n + 4..].trim_start();
        let from = css.len() - inner.len();
        let quote = inner.chars().next().filter(|c| "\"'".contains(*c));
        // The end of the address, and then the bracket behind it
        let end = quote.map_or(from, |q| low[from + 1..].find(q).map_or(css.len(), |e| from + e + 2));
        let end = low[end..].find(')').map_or(css.len(), |e| end + e + 1);
        let address = inner.trim_start_matches(['"', '\'', ' ']);
        o += if ["http:", "https:", "//", "\\"].iter().any(|s| address.starts_with(s)) { "none" } else { &css[n..end] };
        at = end;
    }
    o + &css[at..]
}
/// The pictures a look wants: one, or all of a folder
pub fn pictures(k: &Look) -> Vec<PathBuf> {
    let p = PathBuf::from(k.get("picture"));
    if k.get("behind") != "my own" || k.get("picture").is_empty() { return vec![]; }
    if !p.is_dir() { return if p.is_file() && picture(&p) { vec![p] } else { vec![] }; }
    let mut l: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && picture(p)).collect();
    l.sort();
    l.truncate(MOST);
    l
}
/// Writes everything into our folder at Spotify. A page that is open notices by itself.
pub fn put(k: &Look, ours: &Path) -> Result<()> {
    debug_assert!(ours.ends_with(OURS));
    std::fs::create_dir_all(ours)?;
    let mut back = vec![];
    for f in pictures(k) {
        let mut h = DefaultHasher::new();
        let m = f.metadata()?;
        (&f, m.len(), m.modified().ok()).hash(&mut h);
        let end = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let name = format!("back-{:016x}.{end}", h.finish());
        let to = ours.join(&name);
        // Another name for the same file takes no room. To another drive only a copy is possible.
        if !to.exists() && std::fs::hard_link(&f, &to).is_err() { std::fs::copy(&f, &to)?; }
        back.push((name, FILMS.contains(&end.as_str())));
    }
    for e in std::fs::read_dir(ours)?.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("back-") && !back.iter().any(|b| b.0 == n) { let _ = std::fs::remove_file(e.path()); } }
    let css = css(k);
    std::fs::write(ours.join("look.css"), &css)?;
    let mut l = serde_json::json!({
        "behind": k.get("behind"), "back": back.iter().map(|b| serde_json::json!({ "name": b.0, "film": b.1 })).collect::<Vec<_>>(), "every": k.number("next picture"), "tile": k.get("fit") == "tile", "speed": k.number("speed") / 100.0,
        "drift": k.is("drift"), "rest": k.is("rest in the background"), "cover": k.is("accent from the cover"), "turns": k.is("turning cover"), "dark": light(palette(k).card) < 0.5,
    });
    let mut h = DefaultHasher::new();
    (css, l.to_string()).hash(&mut h);
    l["mark"] = format!("{:016x}", h.finish()).into();
    std::fs::write(ours.join("look.new"), l.to_string())?;
    std::fs::rename(ours.join("look.new"), ours.join("look.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::look::READY;
    /// Brackets are whole in every look, and nothing is written twice as far as a browser would mind
    #[test]
    fn styles_are_whole() {
        crate::monkey::furnish(true, "dark");
        for (name, l) in READY {
            let s = css(&Look::of(l));
            assert_eq!(s.matches('{').count(), s.matches('}').count(), "{name}");
            assert!(!s.contains("ksuite") && s.contains("--k-round") && s.contains("--spice-rgb-main"), "{name}");
        }
        assert!(!css(&Look::of(READY[7].1)).contains("--k-accent: #"), "Spotify's own colours stay");
        assert!(css(&Look::of(&[("behind", "two colours"), ("first colour", "112233"), ("direction", "90")])).contains("linear-gradient(90deg, #112233, #"));
        let (clear, soft) = (css(&Look::of(READY[3].1)), css(&Look::of(READY[2].1)));
        assert!(!clear.contains("#hmusic-back { filter") && soft.contains("#hmusic-back { filter") && clear.contains("{ backdrop-filter: blur(var(--k-frost))"));
        let p = palette(&Look::default());
        assert!(Color(p.accent, 1.0).against(Color(p.card, 1.0)) >= 2.9 && Color(p.ink, 1.0).against(Color(p.card, 1.0)) > 7.0, "{p:?}");
    }
    #[test]
    fn own_styles_stay_at_home() {
        for (css, wanted) in [
            ("@import url('https://fonts.example/x.css'); a{b:c}", " a{b:c}"), ("@IMPORT \"//x\"", ""),
            ("a{background:URL( \"https://x.example/a)b.png\" ) red}", "a{background:none red}"), ("a{src:url(//x/y),url(HTTP://z)}", "a{src:none,none}"),
            ("a{background:url(\"data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'/>\")}é", "a{background:url(\"data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'/>\")}é"),
            ("a{background:url(/hmusic/x.png)}", "a{background:url(/hmusic/x.png)}"), ("url(", "url("), ("url('", "url('"), ("", ""),
        ] { assert_eq!(at_home(css), wanted, "{css}"); }
    }
    #[test]
    fn brings_pictures_and_cleans_up() {
        let d = std::env::temp_dir().join(format!("hyper-dress-{}", std::process::id()));
        let ours = d.join(OURS);
        std::fs::create_dir_all(d.join("p")).unwrap();
        for f in ["b.PNG", "a.mp4", "c.txt"] { std::fs::write(d.join("p").join(f), f).unwrap(); }
        let look = |ours: &Path| serde_json::from_slice::<serde_json::Value>(&std::fs::read(ours.join("look.json")).unwrap()).unwrap();
        let k = Look::of(&[("behind", "my own"), ("picture", &d.join("p").to_string_lossy())]);
        put(&k, &ours).unwrap();
        let v = look(&ours);
        assert!(v["back"].as_array().unwrap().len() == 2 && v["back"][0]["film"] == true && v["back"][1]["film"] == false && v["tile"] == false);
        put(&k, &ours).unwrap();
        assert_eq!(look(&ours)["mark"], v["mark"], "nothing new, nothing to load again");
        put(&Look::default(), &ours).unwrap();
        assert!(look(&ours)["mark"] != v["mark"] && !std::fs::read_dir(&ours).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("back-")));
        assert!(d.join("p").join("a.mp4").exists(), "the picture of the user stays");
        std::fs::remove_dir_all(d).unwrap();
    }
}
