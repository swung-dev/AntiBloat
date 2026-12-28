//! Colour themes. With "Colour everywhere" they reach backgrounds, lines and texts, without it only the accents. "Black and white" never has a tint.
use super::{Theme, draw::Color};
use crate::config::cfg;

/// Background, card, fold, raised, line, faint, ash, text, strong, accent, ring, good, warn, bad
pub type Half = [u32; 14];
/// Background, card, fold, raised, line, faint, ash, text, strong
const GREYS: [[u32; 9]; 2] = [[0x000000, 0x0F0F0F, 0x1C1C1C, 0x232323, 0x262626, 0x3A3A3A, 0x909090, 0xDADADA, 0xFFFFFF], [0xF6F6F6, 0xFFFFFF, 0xE7E7E7, 0xE4E4E4, 0xDCDCDC, 0xC4C4C4, 0x646464, 0x242424, 0x0A0A0A]];
/// Syntax colours: keywords, types, functions, strings, numbers, tags. `None`: defaults.
pub(super) type Code = Option<[u32; 6]>;
pub struct Look {
    pub id: &'static str, pub name: &'static str, pub(super) dark: Half, pub(super) light: Half, pub(super) code: [Code; 2],
    /// Always dark or always light, whatever Windows is
    pub fixed: Option<bool>,
    /// Bar and dock, if they are different: background, active, line, second text, text, accent
    pub bar: Option<[u32; 6]>,
    /// Title bars of other windows: background, text, border
    pub win: Option<[u32; 3]>,
}

/// The first is the original look. `theme()` provides its colours, these are only for the preview.
pub const LOOKS: &[Look] = &[
    Look { fixed: None, bar: None, win: None, id: "plain", name: "Black and white", code: [None, None],
        dark: [0x000000, 0x0F0F0F, 0x1C1C1C, 0x232323, 0x262626, 0x3A3A3A, 0x909090, 0xDADADA, 0xFFFFFF, 0xFFFFFF, 0xFF6B1A, 0x4CC38A, 0xE8B04B, 0xF2686B],
        light: [0xF6F6F6, 0xFFFFFF, 0xE7E7E7, 0xE4E4E4, 0xDCDCDC, 0xC4C4C4, 0x646464, 0x242424, 0x0A0A0A, 0x111111, 0xFF6B1A, 0x18794E, 0x8F5B00, 0xC62A2F] },
    Look { fixed: None, bar: None, win: None, id: "midnight", name: "Midnight", code: [None, None],
        dark: [0x0B1020, 0x111831, 0x19223F, 0x222D52, 0x1E2846, 0x3C4A78, 0x8F9CC4, 0xD3DBF5, 0xF5F7FF, 0x7AA2FF, 0x5B8CFF, 0x57C79B, 0xE9BC62, 0xF27B8A],
        light: [0xEEF2FC, 0xFFFFFF, 0xDEE6F8, 0xD3DDF4, 0xCDD8F0, 0xADBCE0, 0x4F5E86, 0x1A2340, 0x0A1024, 0x2F5FD0, 0x3F74EA, 0x17764F, 0x865906, 0xBC2F45] },
    Look { fixed: None, bar: None, win: None, id: "forest", name: "Forest", code: [None, None],
        dark: [0x0C1410, 0x121D17, 0x1A2A21, 0x23372C, 0x1F3027, 0x3F5C4C, 0x8FAA9B, 0xD2E2D8, 0xF2FAF5, 0x6FCF97, 0x4FB87E, 0x6FCF97, 0xDDB760, 0xE97C74],
        light: [0xEFF5F0, 0xFFFFFF, 0xDEE9E1, 0xD3E1D7, 0xCBDACF, 0xA9C0B1, 0x4B6455, 0x1B2A21, 0x0B1710, 0x1F7A48, 0x2E9A5E, 0x1F7A48, 0x7D5A08, 0xB23A30] },
    Look { fixed: None, bar: None, win: None, id: "ember", name: "Ember", code: [None, None],
        dark: [0x120C09, 0x1B130E, 0x291C15, 0x37261C, 0x2F2119, 0x604333, 0xB39685, 0xEBDACF, 0xFFF6F0, 0xFF8A4C, 0xFF6B1A, 0x7CC08A, 0xF0B54A, 0xF4705F],
        light: [0xFBF3EE, 0xFFFFFF, 0xF3E3D9, 0xEDD8CB, 0xE6CFC1, 0xD3B29F, 0x77594A, 0x33211A, 0x1C0F09, 0xB8440A, 0xE0611C, 0x35733F, 0x8A5605, 0xBB3222] },
    Look { fixed: None, bar: None, win: None, id: "rose", name: "Rose", code: [None, None],
        dark: [0x150D13, 0x1F141C, 0x2D1D29, 0x3C2737, 0x33212E, 0x66435C, 0xB794AC, 0xEEDCE8, 0xFFF5FB, 0xF28DB8, 0xE86BA0, 0x79C79C, 0xEBBB6B, 0xF47C88],
        light: [0xFBF1F6, 0xFFFFFF, 0xF4E0EA, 0xEED5E2, 0xE8CAD9, 0xD6A9BF, 0x7A5268, 0x351E2B, 0x1D0C15, 0xB02F6C, 0xD6478A, 0x2B7650, 0x8A5A0A, 0xB92D44] },
    Look { fixed: None, bar: None, win: None, id: "sand", name: "Sand", code: [None, None],
        dark: [0x14120D, 0x1D1A13, 0x2A261C, 0x383226, 0x302B20, 0x5F5641, 0xAFA38A, 0xE8E0CF, 0xFBF7EE, 0xD9B978, 0xC9A050, 0x8DBE84, 0xE4B458, 0xE67E69],
        light: [0xF8F4EA, 0xFFFDF7, 0xEEE6D5, 0xE6DCC7, 0xDFD4BD, 0xC7B998, 0x6B5F47, 0x2E281B, 0x17130A, 0x85600F, 0xB0842A, 0x3D7340, 0x85600F, 0xB0402B] },
    Look { fixed: None, bar: None, win: None, id: "phosphor", name: "Phosphor", code: [Some([0x4DFF6A, 0x9DF7A9, 0x7CEB8B, 0x5FC36E, 0xC8FFCF, 0x8BE59A]), Some([0x14772A, 0x2A6A38, 0x1C6B30, 0x3F6645, 0x0E5A1F, 0x2F7340])],
        dark: [0x050805, 0x0A110B, 0x101B12, 0x17271A, 0x142316, 0x2C5233, 0x5FA86B, 0xA8EBB0, 0xD9FFDD, 0x4DFF6A, 0x33E052, 0x4DFF6A, 0xD8F05A, 0xFF7A5C],
        light: [0xEFF7EF, 0xFFFFFF, 0xDDEBDD, 0xD0E2D1, 0xC7DBC8, 0x9CC3A0, 0x3F6645, 0x14301A, 0x071A0B, 0x14772A, 0x1E9A3A, 0x14772A, 0x6E6300, 0xB0402B] },
    // Sources are listed in THIRD-PARTY.md
    Look { fixed: None, bar: None, win: None, id: "catppuccin", name: "Catppuccin", code: [Some([0xCBA6F7, 0xF9E2AF, 0x89B4FA, 0xA6E3A1, 0xFAB387, 0xF38BA8]), Some([0x8839EF, 0xA9690F, 0x1E66F5, 0x2F7D1F, 0xC2470A, 0xD20F39])],
        dark: [0x1E1E2E, 0x181825, 0x313244, 0x45475A, 0x313244, 0x585B70, 0xA6ADC8, 0xCDD6F4, 0xF2F4FF, 0xCBA6F7, 0x89B4FA, 0xA6E3A1, 0xF9E2AF, 0xF38BA8],
        light: [0xEFF1F5, 0xFAFBFD, 0xDCE0E8, 0xCCD0DA, 0xD5D9E2, 0xBCC0CC, 0x5C5F77, 0x4C4F69, 0x2B2D42, 0x8839EF, 0x1E66F5, 0x2F7D1F, 0x8A5A0A, 0xD20F39] },
    Look { fixed: None, bar: None, win: None, id: "nord", name: "Nord", code: [Some([0x81A1C1, 0x8FBCBB, 0x88C0D0, 0xA3BE8C, 0xB48EAD, 0xD08770]), Some([0x3B6A9C, 0x2F6E6D, 0x2A6E80, 0x4F6E36, 0x84547C, 0xA5502F])],
        dark: [0x2E3440, 0x353C4A, 0x3B4252, 0x434C5E, 0x3E4657, 0x5B6579, 0xA9B3C4, 0xD8DEE9, 0xECEFF4, 0x88C0D0, 0x81A1C1, 0xA3BE8C, 0xEBCB8B, 0xE08A93],
        light: [0xECEFF4, 0xF8F9FB, 0xDFE4EC, 0xD3DAE5, 0xD0D7E2, 0xB4BECE, 0x4C566A, 0x2E3440, 0x1C212B, 0x3A6EA5, 0x5E81AC, 0x4F6E36, 0x80590B, 0xB03A46] },
    Look { fixed: None, bar: None, win: None, id: "gruvbox", name: "Gruvbox", code: [Some([0xFB4934, 0xFABD2F, 0xB8BB26, 0x8EC07C, 0xD3869B, 0x83A598]), Some([0x9D0006, 0x8A5A0B, 0x66640C, 0x3A6B4C, 0x8F3F71, 0x076678])],
        dark: [0x282828, 0x1D2021, 0x3C3836, 0x504945, 0x3C3836, 0x665C54, 0xBDAE93, 0xEBDBB2, 0xFBF1C7, 0xFE8019, 0xFABD2F, 0xB8BB26, 0xFABD2F, 0xFB6A55],
        light: [0xFBF1C7, 0xFDF7DA, 0xEBDBB2, 0xD5C4A1, 0xE0CFA4, 0xBDAE93, 0x665C54, 0x3C3836, 0x1D1C1A, 0xAF3A03, 0xD65D0E, 0x66640C, 0x8A5A0B, 0x9D0006] },
    Look { fixed: None, bar: None, win: None, id: "everforest", name: "Everforest", code: [Some([0xE67E80, 0xDBBC7F, 0xA7C080, 0x83C092, 0xD699B6, 0xE69875]), Some([0xB93B38, 0x8A6400, 0x5E6E00, 0x23714F, 0xA8437C, 0xB1500D])],
        dark: [0x2D353B, 0x343F44, 0x3D484D, 0x475258, 0x414C52, 0x5E6A6F, 0xAEB9AF, 0xD3C6AA, 0xF0E6CE, 0xA7C080, 0x83C092, 0xA7C080, 0xDBBC7F, 0xE98F90],
        light: [0xFDF6E3, 0xFFFBEF, 0xEFEBD4, 0xE6E2CC, 0xE5E0C8, 0xC4C2AC, 0x5C6A72, 0x414B50, 0x262D30, 0x5E6E00, 0x35A77C, 0x5E6E00, 0x8A6400, 0xB93B38] },
    Look { fixed: None, bar: None, win: None, id: "rosepine", name: "Ros\u{E9} Pine", code: [Some([0xC4A7E7, 0x9CCFD8, 0xEBBCBA, 0xF6C177, 0xEB6F92, 0x5DA9C4]), Some([0x7A5FA0, 0x34717D, 0xA4554F, 0x9A5F10, 0xB4637A, 0x286983])],
        dark: [0x191724, 0x1F1D2E, 0x26233A, 0x393552, 0x2B283F, 0x524F67, 0xA09CBC, 0xE0DEF4, 0xF6F5FF, 0xEBBCBA, 0xC4A7E7, 0x9CCFD8, 0xF6C177, 0xEB6F92],
        light: [0xFAF4ED, 0xFFFAF3, 0xF2E9E1, 0xE9DFD8, 0xE6DCD3, 0xCECACD, 0x645F7D, 0x4A4569, 0x2B2742, 0xA4554F, 0x907AA9, 0x286983, 0x8F5A0D, 0xA64560] },
    Look { fixed: None, bar: None, win: None, id: "tokyo", name: "Tokyo Night", code: [Some([0xBB9AF7, 0x2AC3DE, 0x7AA2F7, 0x9ECE6A, 0xFF9E64, 0xF7768E]), Some([0x7847BD, 0x006A83, 0x2E5FB5, 0x4B642C, 0xA3530A, 0xC0304A])],
        dark: [0x1A1B26, 0x16161E, 0x292E42, 0x343A55, 0x24283B, 0x4A5178, 0x9AA5CE, 0xC0CAF5, 0xEEF1FF, 0x7AA2F7, 0xBB9AF7, 0x9ECE6A, 0xE0AF68, 0xF7768E],
        light: [0xE6E7ED, 0xF4F5F9, 0xD6D8E3, 0xCACDDB, 0xCDD0DD, 0xAFB4C9, 0x4C5372, 0x343B58, 0x1A1E30, 0x2959AA, 0x7847BD, 0x4B642C, 0x7E5410, 0xB3283F] },
    Look { fixed: None, bar: None, win: None, id: "dracula", name: "Dracula", code: [Some([0xFF79C6, 0x8BE9FD, 0x50FA7B, 0xF1FA8C, 0xBD93F9, 0xFF79C6]), Some([0xA3144D, 0x036A96, 0x14710A, 0x7A6410, 0x644AC9, 0xA3144D])],
        dark: [0x282A36, 0x21222C, 0x363949, 0x44475A, 0x3B3E50, 0x6272A4, 0xB3B9D6, 0xF0F0EA, 0xF8F8F2, 0xBD93F9, 0xFF79C6, 0x50FA7B, 0xF1FA8C, 0xFF8080],
        light: [0xFFFBEB, 0xFFFFFF, 0xEFEBDA, 0xE4E0CE, 0xDDD9C6, 0xC0BBA6, 0x5F5B49, 0x2A2A26, 0x161616, 0x644AC9, 0xA3144D, 0x14710A, 0x7A6410, 0xCB3A2A] },
    // In the spirit of the desktops they stand for, with values of our own
    Look { fixed: None, bar: None, win: None, id: "graphite", name: "Graphite", code: [None, None],
        dark: [0x1D1D20, 0x26262A, 0x333338, 0x404046, 0x393940, 0x606068, 0xACACB4, 0xE6E6EA, 0xFFFFFF, 0x78AEED, 0x4A90E2, 0x6FD49A, 0xF8C65A, 0xFF8A7E],
        light: [0xF6F5F4, 0xFFFFFF, 0xE7E6E5, 0xDEDDDA, 0xD6D4D1, 0xB8B5B1, 0x5A5957, 0x2A2A2A, 0x111111, 0x1C65BF, 0x3584E4, 0x1B7A3D, 0x8A5A05, 0xB8232C] },
    Look { fixed: None, bar: None, win: None, id: "breeze", name: "Breeze", code: [None, None],
        dark: [0x1B1E20, 0x232629, 0x2F3439, 0x3B4248, 0x343A40, 0x59636C, 0xA6B0B8, 0xE1E6EA, 0xFCFCFC, 0x3DAEE9, 0x3DAEE9, 0x5FCB8A, 0xF6B453, 0xED7681],
        light: [0xEFF0F1, 0xFCFCFC, 0xE0E3E6, 0xD4D9DD, 0xCDD2D7, 0xACB4BB, 0x4F5A63, 0x232629, 0x101214, 0x1873A6, 0x3DAEE9, 0x1C7A48, 0x865906, 0xB92D3C] },
    Look { fixed: None, bar: None, win: None, id: "mint", name: "Mint", code: [None, None],
        dark: [0x1E211F, 0x272B28, 0x343A35, 0x414842, 0x393F3A, 0x5F6A61, 0xA8B3AA, 0xE1E8E2, 0xF8FBF8, 0x8FD14F, 0x6FB92F, 0x8FD14F, 0xE9C05C, 0xF28379],
        light: [0xF3F6F1, 0xFFFFFF, 0xE3EADF, 0xD8E1D3, 0xD0DACB, 0xB0BFA9, 0x505F4A, 0x222B1E, 0x0F150C, 0x43740F, 0x6FA62F, 0x43740F, 0x7D5A08, 0xB23A30] },
    Look { fixed: None, bar: None, win: None, id: "cosmic", name: "Cosmic", code: [None, None],
        dark: [0x1A1918, 0x232120, 0x302D2B, 0x3D3936, 0x36322F, 0x5F5853, 0xAFA69F, 0xE8E2DC, 0xFCF9F6, 0x63D0DF, 0xFAA41A, 0x7CC9A2, 0xFAC253, 0xF58A7E],
        light: [0xF3F1EF, 0xFFFFFF, 0xE4E0DC, 0xDAD5D0, 0xD3CDC7, 0xB8AFA7, 0x5E5650, 0x2A2623, 0x151210, 0x0B6F7D, 0xC97A06, 0x23714F, 0x85560A, 0xB23A30] },
    Look { fixed: None, bar: None, win: None, id: "aubergine", name: "Aubergine", code: [None, None],
        dark: [0x2C001E, 0x380A29, 0x481637, 0x5A2347, 0x4D1C3C, 0x7C4767, 0xC7A9BC, 0xF2E3EC, 0xFFFFFF, 0xF0703F, 0xE95420, 0x6FCF97, 0xF0B54A, 0xFF8A93],
        light: [0xF8F4F6, 0xFFFFFF, 0xEEE5EA, 0xE4D7DE, 0xDDCED7, 0xC3ABB8, 0x6A4B5D, 0x3A1A2C, 0x240818, 0xBF3D0D, 0xE95420, 0x1F7A48, 0x8A5605, 0xB92D44] },
];

/// Ours, then those of other systems
pub fn all() -> impl Iterator<Item = &'static Look> { LOOKS.iter().chain(super::systems::SYSTEMS) }
pub fn find(id: &str) -> &'static Look { all().find(|l| l.id == id).unwrap_or(&LOOKS[0]) }
impl Look {
    /// For the previews
    pub fn half(&self, dark: bool) -> Half { self.shades(dark, cfg().on("color_all")) }
    /// `all`: not only the accents
    pub fn shades(&self, dark: bool, all: bool) -> Half { let h = if self.fixed.unwrap_or(dark) { self.dark } else { self.light }; if all || self.fixed.is_some() { h } else { std::array::from_fn(|n| if n < 9 { GREYS[!dark as usize][n] } else { h[n] }) } }
    /// Applies a theme and fixes contrast where needed. `own`: the user picked an accent. `all`: not only the accents.
    pub fn dress(&self, t: &mut Theme, own: bool, all: bool) {
        if self.id == "plain" { return; }
        let [back, card, fold, raised, line, faint, ash, text, strong, accent, ring, good, warn, bad] = if t.dark { self.dark } else { self.light }.map(|c| Color(c, 1.0));
        if all || self.fixed.is_some() { (t.back, t.card, t.fold, t.raised, t.line, t.faint, t.ash, t.text, t.strong) = (Color(back.0, t.back.1), card, fold, raised, line, faint, ash, text, strong); }
        if !own { (t.accent, t.ring, t.sound) = (accent.seen(t.back, 3.0), ring.seen(t.back, 3.0), accent.seen(t.back, 3.0)); }
        t.on_accent = ink_on(t.accent);
        (t.good, t.warn, t.bad) = (good, warn, bad);
        t.legible();
    }
}
impl Theme {
    /// Bar and dock in their own colours, where a system had those
    pub fn for_bar(mut self) -> Theme {
        let Some(b) = find(cfg().get("colors")).bar else { return self };
        let [back, fold, line, ash, strong, accent] = b.map(|c| Color(c, 1.0));
        (self.back, self.fold, self.raised, self.line, self.faint, self.ash, self.text, self.strong) = (Color(back.0, self.back.1), fold, fold.mix(strong, 0.12), line, line, ash, strong, strong);
        self.dark = back.bright() < 0.35;
        (self.accent, self.on_accent, self.ring, self.sound) = (accent, ink_on(accent), accent, accent);
        self
    }
    /// `fold` is the worst case for contrast in ours, on other systems it may be the ground
    fn legible(&mut self) {
        // Not even white or black can be read on some colours in the middle
        for _ in 0..8 { if self.strong.seen(self.fold, 7.0).against(self.fold) >= 6.99 { break; } self.fold = self.fold.mix(self.back.a(1.0 / self.back.1.max(0.01)), 0.3); }
        let all = |c: Color| c.seen(self.back.a(1.0 / self.back.1.max(0.01)), 4.5).seen(self.card, 4.5).seen(self.fold, 4.5);
        (self.strong, self.text, self.ash) = (self.strong.seen(self.fold, 7.0), all(self.text), all(self.ash));
        (self.good, self.warn, self.bad) = (self.good.seen(self.card, 4.5), self.warn.seen(self.card, 4.5), self.bad.seen(self.card, 4.5));
    }
}
pub fn ink_on(c: Color) -> Color { let (b, w) = (Color(0x000000, 1.0), Color(0xFFFFFF, 1.0)); if b.against(c) >= w.against(c) { b } else { w } }
/// Syntax colours of the current theme
pub fn code(t: &Theme) -> Option<[Color; 6]> {
    // Called per token, so cached
    type Key = (usize, bool, u32);
    thread_local!(static KEPT: std::cell::Cell<Option<(Key, Option<[Color; 6]>)>> = const { std::cell::Cell::new(None) });
    let l = find(cfg().get("colors"));
    let key = (l as *const Look as usize, t.dark, t.back.0);
    if let Some((k, c)) = KEPT.get() && k == key { return c; }
    // Fallback for themes without syntax colours, adjusted for contrast
    let own = [[0xC49BFFu32, 0x6CC7F5, 0x7AB0FF, 0x9CCB86, 0xF2A272, 0xF07E86], [0x7A3EB8, 0x0B649E, 0x2456C4, 0x22703A, 0xA8420B, 0xB02C38]][!t.dark as usize];
    let c = if l.id == "plain" { None } else { Some(l.code[!t.dark as usize].unwrap_or(own).map(|c| Color(c, 1.0).seen(t.back, 4.5))) };
    KEPT.set(Some((key, c)));
    c
}

/// Applies a single colour: the user's accent, or the one of the wallpaper or song. `all`: not only as accent.
pub fn tinted(t: &mut Theme, c: Color, all: bool) {
    let c = c.seen(t.back, 3.0);
    if all && c.vivid() {
        let part = if t.dark { 0.16 } else { 0.11 };
        for x in [&mut t.back, &mut t.card, &mut t.fold, &mut t.raised, &mut t.line, &mut t.faint, &mut t.ash, &mut t.text] { *x = Color(x.mix(c, part).0, x.1); }
        t.strong = Color(t.strong.mix(c, 0.05).0, t.strong.1);
        t.legible();
    }
    t.accent = c.seen(t.back, 3.0);
    (t.ring, t.sound, t.on_accent) = (t.accent, t.accent, ink_on(t.accent));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, ui::theme};
    fn fine(t: &Theme, name: &str) {
        for (n, c, on, least) in [("text on back", t.text, t.back, 4.5), ("text on card", t.text, t.card, 4.5), ("text on fold", t.text, t.fold, 4.5), ("ash on back", t.ash, t.back, 4.5), ("ash on card", t.ash, t.card, 4.5), ("ash on fold", t.ash, t.fold, 4.4), ("strong", t.strong, t.fold, 7.0), ("accent", t.accent, t.back, 3.0), ("on accent", t.on_accent, t.accent, 4.5), ("ring", t.ring, t.back, 2.5), ("warn", t.warn, t.card, 4.4), ("bad", t.bad, t.card, 4.4), ("good", t.good, t.card, 4.4)] {
            assert!(c.against(on) >= least - 0.02, "{name}: {n} has only {:.2}", c.against(on));
        }
    }
    #[test]
    fn all_can_be_read() {
        for l in all().skip(1) {
            for half in ["dark", "light"] {
                for design in ["linux", "clean"] {
                    config::set_for_test("design", design); config::set_for_test("theme", half); config::set_for_test("colors", l.id);
                    let t = theme();
                    fine(&t, &format!("{} {half} {design}", l.name));
                    if let Some(c) = code(&t) { for c in c { assert!(c.against(t.back) >= 4.48, "{} {half}: code", l.name); } }
                    for c in [0xFFFFFF, 0x000000, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x808080, 0x301008] {
                        config::set_for_test("accent", &format!("{c:06X}"));
                        fine(&theme(), &format!("{} {half} with {c:06X}", l.name));
                        let mut x = t;
                        tinted(&mut x, Color(c, 1.0), false);
                        fine(&x, &format!("{} {half} with a song in {c:06X}", l.name));
                    }
                    config::set_for_test("accent", "FFFFFF");
                }
            }
        }
        for (n, l) in all().enumerate() { assert!(all().take(n).all(|o| o.id != l.id && o.name != l.name), "{}", l.id); }
        let Some(config::Kind::Choice(names)) = config::option("colors").map(|o| &o.kind) else { panic!() };
        assert!(names.iter().copied().eq(all().map(|l| (l.id, l.name))), "the option names the same ones");
        // Title bars, and bar and dock in their own colours
        for l in all() {
            config::set_for_test("colors", l.id);
            if let Some([back, ink, _]) = l.win { assert!(Color(ink, 1.0).against(Color(back, 1.0)) >= 4.5, "{}: title", l.name); }
            let t = theme().for_bar();
            for (n, c, on, least) in [("text", t.strong, t.back, 4.5), ("ash", t.ash, t.back, 4.5), ("text on fold", t.strong, t.fold, 4.0), ("accent", t.accent, t.back, 3.0), ("on accent", t.on_accent, t.accent, 4.5)] { assert!(c.against(on) >= least, "{}: {n} on the bar has only {:.2}", l.name, c.against(on)); }
        }
    }
    fn grounds(t: &Theme) -> [Color; 9] { [t.back, t.card, t.fold, t.raised, t.line, t.faint, t.ash, t.text, t.strong] }
    /// Without "Colour everywhere" backgrounds, lines and texts have no colour, whatever theme, accent, wallpaper or song
    #[test]
    fn black_stays_black_if_wanted() {
        for l in LOOKS { for accent in ["FFFFFF", "4C8DFF"] { for half in ["dark", "light"] { for design in ["linux", "clean"] {
            for (k, v) in [("design", design), ("color_all", "off"), ("theme", half), ("colors", l.id), ("accent", accent)] { config::set_for_test(k, v); }
            let mut t = theme();
            for _ in 0..2 {
                assert!(grounds(&t).iter().all(|c| c.0 >> 16 == c.0 >> 8 & 255 && c.0 >> 8 & 255 == c.0 & 255) && (half == "light" || t.back.0 == 0), "{} {half} {design}", l.name);
                tinted(&mut t, Color(0x3060F0, 1.0), false);
            }
        } } } }
    }
    /// With it a theme or an own colour reaches everything, on the wallpaper as well
    #[test]
    fn colours_go_everywhere() {
        for half in ["dark", "light"] { for design in ["linux", "clean"] {
            let show = |colors: &str, accent: &str| { for (k, v) in [("design", design), ("theme", half), ("colors", colors), ("accent", accent)] { config::set_for_test(k, v); } theme() };
            let plain = show("plain", "FFFFFF");
            assert!(grounds(&plain).iter().all(|c| !c.vivid()) && [0.02, 0.9].iter().all(|b| { let w = plain.on_wall(*b); !w.strong.vivid() && !w.accent.vivid() }));
            for t in LOOKS[1..].iter().map(|l| show(l.id, "FFFFFF")).chain(["4C8DFF", "4CC38A", "F2A33A", "F2686B", "B07CFF"].map(|a| show("plain", a))) {
                assert!(t.back != plain.back && t.line != plain.line && t.text != plain.text && t.accent != plain.accent, "{half} {design} {:06X}", t.accent.0);
                fine(&t, half);
                for (b, wall) in [(0.0, 0x000000), (0.02, 0x2A2A2A), (0.9, 0xF3F3F3), (1.0, 0xFFFFFF)] { let w = t.on_wall(b); assert!(w.accent.vivid() && w.strong.against(Color(wall, 1.0)) > 4.3 && w.accent.against(Color(wall, 1.0)) > 2.8, "{half} {b} {:06X} {:06X}", w.strong.0, w.accent.0); }
            }
            assert!(grounds(&show("plain", "808080")).iter().all(|c| !c.vivid()), "grey is no colour");
        } }
    }
    /// A theme after an own colour, and the other way round
    #[test]
    fn the_last_press_decides() {
        let mut c = config::Config::default();
        for (k, v, want) in [("accent", "4C8DFF", ["plain", "4C8DFF", "theme"]), ("colors", "forest", ["forest", "FFFFFF", "theme"]), ("colors_from", "song", ["forest", "FFFFFF", "song"]), ("accent", "F2A33A", ["forest", "F2A33A", "theme"]), ("colors_from", "wallpaper", ["forest", "F2A33A", "wallpaper"]), ("colors", "nord", ["nord", "FFFFFF", "theme"])] {
            c.pick(k, v);
            assert_eq!(["colors", "accent", "colors_from"].map(|k| c.get(k)), want, "{k} {v}");
        }
    }
    /// The default theme must match 1.8.4 exactly
    #[test]
    fn the_old_look_stays() {
        config::set_for_test("colors", "plain");
        let want = [("linux", "dark", "000000 0C0C0C 161616 232323 2A2A2A 4A4A4A 8C8C8C E4E4E4 FFFFFF FFFFFF FF6B1A 4CC38A E8B04B F2686B 1ED760"), ("linux", "light", "FFFFFF F7F7F7 F1F1F1 E4E4E4 E2E2E2 C4C4C4 666666 1C1C1C 000000 111111 FF6B1A 18794E 8F5B00 C62A2F 12A84A"),
            ("clean", "dark", "000000 0F0F0F 1C1C1C 232323 262626 3A3A3A 909090 DADADA FFFFFF FFFFFF FF6B1A 4CC38A E8B04B F2686B 1ED760"), ("clean", "light", "F6F6F6 FFFFFF E7E7E7 E4E4E4 DCDCDC C4C4C4 646464 242424 0A0A0A 111111 FF6B1A 18794E 8F5B00 C62A2F 12A84A")];
        for (design, half, all) in want {
            config::set_for_test("design", design); config::set_for_test("theme", half);
            let t = theme();
            let is: Vec<String> = [t.back, t.card, t.fold, t.raised, t.line, t.faint, t.ash, t.text, t.strong, t.accent, t.ring, t.good, t.warn, t.bad, t.sound].iter().map(|c| format!("{:06X}", c.0)).collect();
            assert_eq!(is.join(" "), all, "{design} {half}");
            assert_eq!((t.back.1, t.corner), (1.0, 14.0));
        }
        config::set_for_test("accent", "4C8DFF");
        config::set_for_test("color_all", "off");
        assert_eq!((theme().accent.0, theme().ring.0, theme().sound.0), (0x4C8DFF, 0x4C8DFF, 0x4C8DFF));
    }
}
