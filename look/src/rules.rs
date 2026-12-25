//! `rules.txt` and the colours, as they are looked up.
use std::sync::LazyLock;

#[derive(Debug, PartialEq)]
pub struct Part { pub kind: String, pub name: String }
#[derive(Debug)]
pub struct Rule { /** The element itself first, then what it is in. */ pub path: Vec<Part>, pub set: Vec<(String, String)> }

/// Rules for Explorer and for the panels.
pub static EXPLORER: LazyLock<Vec<Rule>> = LazyLock::new(|| read(include_str!("../rules.txt"), "explorer"));
pub static PANELS: LazyLock<Vec<Rule>> = LazyLock::new(|| read(include_str!("../rules.txt"), "panels"));

fn read(text: &str, of: &str) -> Vec<Rule> {
    let (mut l, mut names, mut set, mut here): (Vec<Rule>, Vec<&str>, Vec<(String, String)>, bool) = (vec![], vec![], vec![], false);
    let mut end = |names: &mut Vec<&str>, set: &mut Vec<(String, String)>| {
        let s = std::mem::take(set);
        for n in names.drain(..) { l.push(Rule { path: n.split(" > ").map(|p| { let (k, n) = p.trim().split_once('#').unwrap_or((p.trim(), "")); Part { kind: k.into(), name: n.into() } }).collect::<Vec<_>>().into_iter().rev().collect(), set: s.clone() }); }
    };
    for line in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        if let Some(s) = line.strip_prefix('[') { end(&mut names, &mut set); let s = s.trim_end_matches(']'); here = s == of || s == "both"; }
        else if !here { continue; }
        else if let Some(p) = line.strip_prefix("  ") { if let Some((k, v)) = p.split_once(" = ") { set.push((k.trim().into(), v.trim().into())); } }
        else { end(&mut names, &mut set); names = line.split(", ").collect(); }
    }
    end(&mut names, &mut set);
    l
}

impl Part {
    /// "Grid" fits "Windows.UI.Xaml.Controls.Grid". With a dot in it the whole name has to fit.
    pub fn fits(&self, kind: &str, name: &str) -> bool {
        (self.name.is_empty() || self.name == name) && (self.kind == "*" || if self.kind.contains('.') { self.kind == kind } else { kind.rsplit('.').next() == Some(&self.kind) })
    }
}

/// The colours AntiBloat has written next to this library.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Look { pub on: bool, pub dark: bool, pub log: bool, pub corner: f32, pub colors: Vec<(String, String)> }
impl Look {
    pub fn parse(text: &str) -> Look {
        let mut l = Look { corner: 14.0, ..Default::default() };
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k { "on" => l.on = v == "1", "dark" => l.dark = v == "1", "log" => l.log = v == "1", "corner" => l.corner = v.parse().unwrap_or(14.0), _ => l.colors.push((k.into(), v.into())) }
        }
        l
    }
    pub fn color(&self, name: &str) -> Option<&str> { self.colors.iter().find(|c| c.0 == name).map(|c| c.1.as_str()) }
    /// RRGGBB as Windows' drawing functions want it.
    pub fn gdi(&self, name: &str) -> u32 { let n = self.color(name).and_then(|c| u32::from_str_radix(c.get(c.len().saturating_sub(6)..)?, 16).ok()).unwrap_or(0); (n & 255) << 16 | n & 0xFF00 | n >> 16 & 255 }
    /// A value of the rules as XAML understands it.
    pub fn value(&self, property: &str, value: &str) -> Value {
        const X: &str = "xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"";
        match property {
            "Background" | "BorderBrush" | "Foreground" | "Fill" => Value::Xaml(match value {
                "clear" => format!("<SolidColorBrush {X} Color=\"#00000000\"/>"),
                "edge" => format!("<LinearGradientBrush {X} StartPoint=\"0,0\" EndPoint=\"1,1\">{}</LinearGradientBrush>", ["0", "0.28", "0.6", "1"].iter().enumerate().map(|(n, o)| format!("<GradientStop Offset=\"{o}\" Color=\"#{}\"/>", self.color(&format!("edge{}", n + 1)).unwrap_or("00000000"))).collect::<String>()),
                c => format!("<SolidColorBrush {X} Color=\"#FF{}\"/>", self.color(c).unwrap_or("808080")),
            }),
            "CornerRadius" => Value::Made("CornerRadius", format!("{:.1}", value.parse::<f32>().unwrap_or(0.0) * self.corner / 14.0)),
            "BorderThickness" | "Margin" | "Padding" => Value::Made("Thickness", value.into()),
            "Visibility" => Value::Made("Visibility", value.into()),
            "FontFamily" => Value::Made("Media.FontFamily", value.into()),
            _ => Value::Plain("Double", value.into()),
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum Value { /** Read as XAML. */ Xaml(String), /** A type of XAML, and its text. */ Made(&'static str, String), /** A number. */ Plain(&'static str, String) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_are_whole() {
        assert!(EXPLORER.len() > 15 && PANELS.len() > 15);
        let known = ["back", "card", "fold", "raised", "line", "strong", "ash", "accent", "clear", "edge"];
        for r in EXPLORER.iter().chain(PANELS.iter()) {
            assert!(!r.set.is_empty() && r.path.iter().all(|p| !p.kind.is_empty() && !p.kind.contains(' ')), "{r:?}");
            for (k, v) in &r.set {
                assert!(["Background", "BorderBrush", "Foreground", "Fill", "CornerRadius", "BorderThickness", "Margin", "Padding", "Visibility", "FontFamily", "FontSize", "Height"].contains(&k.as_str()), "{k}");
                if ["Background", "BorderBrush", "Foreground"].contains(&k.as_str()) { assert!(known.contains(&v.as_str()), "{v}"); }
            }
        }
    }
    #[test]
    fn elements_are_told_apart() {
        let p = Part { kind: "Grid".into(), name: "LayoutRoot".into() };
        assert!(p.fits("Windows.UI.Xaml.Controls.Grid", "LayoutRoot") && p.fits("Microsoft.UI.Xaml.Controls.Grid", "LayoutRoot"));
        assert!(!p.fits("Windows.UI.Xaml.Controls.GridView", "LayoutRoot") && !p.fits("Windows.UI.Xaml.Controls.Grid", "Other"));
        assert_eq!(EXPLORER.iter().find(|r| r.path[0].name == "TextBox").unwrap().path.len(), 3);
    }
    #[test]
    fn values() {
        let l = Look::parse("on=1\ndark=1\ncorner=7\nback=102030\nedge1=8CFFFFFF");
        assert!(l.on && l.dark && l.gdi("back") == 0x302010);
        assert_eq!(l.value("CornerRadius", "14"), Value::Made("CornerRadius", "7.0".into()));
        assert!(matches!(l.value("Background", "back"), Value::Xaml(x) if x.contains("#FF102030")));
        assert!(matches!(l.value("BorderBrush", "edge"), Value::Xaml(x) if x.contains("#8CFFFFFF")));
    }
}
