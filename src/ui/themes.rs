//! Colours that belong together. A template decides the shapes, a theme the colours, and each has a dark and a light half.
use super::{Theme, draw::Color, wall::Inks};

/// back, card, fold, raised, line, faint, ash, text, strong, accent, meters, good, warn, bad
pub type Half = [u32; 14];
/// Colours for code: words, types, calls, texts, numbers, tags. `None`: those of AntiBloat.
type Code = Option<[u32; 6]>;
pub struct Look { pub id: &'static str, pub name: &'static str, pub dark: Half, pub light: Half, code: [Code; 2], /** What wallpapers are painted with, dark and light. */ pub inks: [Inks; 2] }

const fn i(high: u32, low: u32, glow: u32, land: u32) -> Inks { Inks { high, low, glow, land } }
/// The first is the look AntiBloat always had: `theme` in `mod.rs` gives its colours, and those here are only for its small picture.
pub const LOOKS: &[Look] = &[
    Look { id: "plain", name: "Black and white", code: [None, None],
        dark: [0x000000, 0x0F0F0F, 0x1C1C1C, 0x232323, 0x262626, 0x3A3A3A, 0x909090, 0xDADADA, 0xFFFFFF, 0xFFFFFF, 0xFF6B1A, 0x4CC38A, 0xE8B04B, 0xF2686B],
        light: [0xF6F6F6, 0xFFFFFF, 0xE7E7E7, 0xE4E4E4, 0xDCDCDC, 0xC4C4C4, 0x646464, 0x242424, 0x0A0A0A, 0x111111, 0xFF6B1A, 0x18794E, 0x8F5B00, 0xC62A2F], inks: [i(0x1B2340, 0xD98A6A, 0xFFC98A, 0x120E1C), i(0x7FB4D8, 0xF3D9C2, 0xFFF1D6, 0x23425A)] },
    Look { id: "graphite", name: "Graphite", code: [None, None],
        dark: [0x15171A, 0x1C1F23, 0x252930, 0x2E333B, 0x2C3138, 0x4A515C, 0x98A1AE, 0xD5DAE1, 0xF4F6F8, 0x9DB2CE, 0x7F9BC4, 0x6CC39A, 0xE3B765, 0xEE7B7E],
        light: [0xF1F3F5, 0xFFFFFF, 0xE3E7EB, 0xDCE1E6, 0xD5DAE0, 0xBCC4CD, 0x5A6470, 0x23282E, 0x0E1114, 0x46607F, 0x5B7BA6, 0x1D7A52, 0x85590A, 0xB93338], inks: [i(0x23282F, 0x6B7A8D, 0xC2CEDC, 0x0E1013), i(0xB9C6D4, 0xE9EDF1, 0xFFFFFF, 0x566577)] },
    Look { id: "midnight", name: "Midnight", code: [None, None],
        dark: [0x0B1020, 0x111831, 0x19223F, 0x222D52, 0x1E2846, 0x3C4A78, 0x8F9CC4, 0xD3DBF5, 0xF5F7FF, 0x7AA2FF, 0x5B8CFF, 0x57C79B, 0xE9BC62, 0xF27B8A],
        light: [0xEEF2FC, 0xFFFFFF, 0xDEE6F8, 0xD3DDF4, 0xCDD8F0, 0xADBCE0, 0x4F5E86, 0x1A2340, 0x0A1024, 0x2F5FD0, 0x3F74EA, 0x17764F, 0x865906, 0xBC2F45], inks: [i(0x0B1330, 0x3E5BB8, 0xA9C2FF, 0x060A18), i(0x86A9EE, 0xDFE8FF, 0xFFFFFF, 0x2D4687)] },
    Look { id: "forest", name: "Forest", code: [None, None],
        dark: [0x0C1410, 0x121D17, 0x1A2A21, 0x23372C, 0x1F3027, 0x3F5C4C, 0x8FAA9B, 0xD2E2D8, 0xF2FAF5, 0x6FCF97, 0x4FB87E, 0x6FCF97, 0xDDB760, 0xE97C74],
        light: [0xEFF5F0, 0xFFFFFF, 0xDEE9E1, 0xD3E1D7, 0xCBDACF, 0xA9C0B1, 0x4B6455, 0x1B2A21, 0x0B1710, 0x1F7A48, 0x2E9A5E, 0x1F7A48, 0x7D5A08, 0xB23A30], inks: [i(0x123026, 0x5FA57C, 0xD8EFC0, 0x07120D), i(0xA7CDB4, 0xE9F2DC, 0xFFFDEB, 0x2F5A42)] },
    Look { id: "ember", name: "Ember", code: [None, None],
        dark: [0x120C09, 0x1B130E, 0x291C15, 0x37261C, 0x2F2119, 0x604333, 0xB39685, 0xEBDACF, 0xFFF6F0, 0xFF8A4C, 0xFF6B1A, 0x7CC08A, 0xF0B54A, 0xF4705F],
        light: [0xFBF3EE, 0xFFFFFF, 0xF3E3D9, 0xEDD8CB, 0xE6CFC1, 0xD3B29F, 0x77594A, 0x33211A, 0x1C0F09, 0xB8440A, 0xE0611C, 0x35733F, 0x8A5605, 0xBB3222], inks: [i(0x3A1710, 0xE36A2A, 0xFFC27A, 0x140906), i(0xF2B48C, 0xFCE3CC, 0xFFF6E6, 0x8A3E1C)] },
    Look { id: "rose", name: "Rose", code: [None, None],
        dark: [0x150D13, 0x1F141C, 0x2D1D29, 0x3C2737, 0x33212E, 0x66435C, 0xB794AC, 0xEEDCE8, 0xFFF5FB, 0xF28DB8, 0xE86BA0, 0x79C79C, 0xEBBB6B, 0xF47C88],
        light: [0xFBF1F6, 0xFFFFFF, 0xF4E0EA, 0xEED5E2, 0xE8CAD9, 0xD6A9BF, 0x7A5268, 0x351E2B, 0x1D0C15, 0xB02F6C, 0xD6478A, 0x2B7650, 0x8A5A0A, 0xB92D44], inks: [i(0x3A2358, 0xE07A9A, 0xFFC2B0, 0x160C24), i(0xE9B3D0, 0xFBE3E4, 0xFFF7EE, 0x8C4472)] },
    Look { id: "sand", name: "Sand", code: [None, None],
        dark: [0x14120D, 0x1D1A13, 0x2A261C, 0x383226, 0x302B20, 0x5F5641, 0xAFA38A, 0xE8E0CF, 0xFBF7EE, 0xD9B978, 0xC9A050, 0x8DBE84, 0xE4B458, 0xE67E69],
        light: [0xF8F4EA, 0xFFFDF7, 0xEEE6D5, 0xE6DCC7, 0xDFD4BD, 0xC7B998, 0x6B5F47, 0x2E281B, 0x17130A, 0x85600F, 0xB0842A, 0x3D7340, 0x85600F, 0xB0402B], inks: [i(0x3C3324, 0xC9A668, 0xF6E2B4, 0x15110A), i(0xD8C8A2, 0xF5ECD6, 0xFFFBEF, 0x7D6A42)] },
    Look { id: "phosphor", name: "Phosphor", code: [Some([0x4DFF6A, 0x9DF7A9, 0x7CEB8B, 0x5FC36E, 0xC8FFCF, 0x8BE59A]), Some([0x14772A, 0x2A6A38, 0x1C6B30, 0x3F6645, 0x0E5A1F, 0x2F7340])],
        dark: [0x050805, 0x0A110B, 0x101B12, 0x17271A, 0x142316, 0x2C5233, 0x5FA86B, 0xA8EBB0, 0xD9FFDD, 0x4DFF6A, 0x33E052, 0x4DFF6A, 0xD8F05A, 0xFF7A5C],
        light: [0xEFF7EF, 0xFFFFFF, 0xDDEBDD, 0xD0E2D1, 0xC7DBC8, 0x9CC3A0, 0x3F6645, 0x14301A, 0x071A0B, 0x14772A, 0x1E9A3A, 0x14772A, 0x6E6300, 0xB0402B], inks: [i(0x031006, 0x1C7A34, 0x7CFF95, 0x020603), i(0xB6DDBD, 0xE8F6E8, 0xFFFFFF, 0x2C6B3A)] },
    // Known ones. Where the values are from stands in THIRD-PARTY.md
    Look { id: "catppuccin", name: "Catppuccin", code: [Some([0xCBA6F7, 0xF9E2AF, 0x89B4FA, 0xA6E3A1, 0xFAB387, 0xF38BA8]), Some([0x8839EF, 0xA9690F, 0x1E66F5, 0x2F7D1F, 0xC2470A, 0xD20F39])],
        dark: [0x1E1E2E, 0x181825, 0x313244, 0x45475A, 0x313244, 0x585B70, 0xA6ADC8, 0xCDD6F4, 0xF2F4FF, 0xCBA6F7, 0x89B4FA, 0xA6E3A1, 0xF9E2AF, 0xF38BA8],
        light: [0xEFF1F5, 0xFAFBFD, 0xDCE0E8, 0xCCD0DA, 0xD5D9E2, 0xBCC0CC, 0x5C5F77, 0x4C4F69, 0x2B2D42, 0x8839EF, 0x1E66F5, 0x2F7D1F, 0x8A5A0A, 0xD20F39], inks: [i(0x24243A, 0xB58BD9, 0xF5C2E7, 0x11111B), i(0xB7BDF8, 0xF2D5E5, 0xFFF4E8, 0x5B5F8A)] },
    Look { id: "nord", name: "Nord", code: [Some([0x81A1C1, 0x8FBCBB, 0x88C0D0, 0xA3BE8C, 0xB48EAD, 0xD08770]), Some([0x3B6A9C, 0x2F6E6D, 0x2A6E80, 0x4F6E36, 0x84547C, 0xA5502F])],
        dark: [0x2E3440, 0x353C4A, 0x3B4252, 0x434C5E, 0x3E4657, 0x5B6579, 0xA9B3C4, 0xD8DEE9, 0xECEFF4, 0x88C0D0, 0x81A1C1, 0xA3BE8C, 0xEBCB8B, 0xE08A93],
        light: [0xECEFF4, 0xF8F9FB, 0xDFE4EC, 0xD3DAE5, 0xD0D7E2, 0xB4BECE, 0x4C566A, 0x2E3440, 0x1C212B, 0x3A6EA5, 0x5E81AC, 0x4F6E36, 0x80590B, 0xB03A46], inks: [i(0x2E3440, 0x5E81AC, 0xB8D8E0, 0x1B202A), i(0xA3BFD9, 0xE5E9F0, 0xFFFFFF, 0x4C6A8A)] },
    Look { id: "gruvbox", name: "Gruvbox", code: [Some([0xFB4934, 0xFABD2F, 0xB8BB26, 0x8EC07C, 0xD3869B, 0x83A598]), Some([0x9D0006, 0x8A5A0B, 0x66640C, 0x3A6B4C, 0x8F3F71, 0x076678])],
        dark: [0x282828, 0x1D2021, 0x3C3836, 0x504945, 0x3C3836, 0x665C54, 0xBDAE93, 0xEBDBB2, 0xFBF1C7, 0xFE8019, 0xFABD2F, 0xB8BB26, 0xFABD2F, 0xFB6A55],
        light: [0xFBF1C7, 0xFDF7DA, 0xEBDBB2, 0xD5C4A1, 0xE0CFA4, 0xBDAE93, 0x665C54, 0x3C3836, 0x1D1C1A, 0xAF3A03, 0xD65D0E, 0x66640C, 0x8A5A0B, 0x9D0006], inks: [i(0x3C3836, 0xD79921, 0xFBF1C7, 0x1D2021), i(0xD5C4A1, 0xFBF1C7, 0xFFFBEA, 0x8F6A2A)] },
    Look { id: "everforest", name: "Everforest", code: [Some([0xE67E80, 0xDBBC7F, 0xA7C080, 0x83C092, 0xD699B6, 0xE69875]), Some([0xB93B38, 0x8A6400, 0x5E6E00, 0x23714F, 0xA8437C, 0xB1500D])],
        dark: [0x2D353B, 0x343F44, 0x3D484D, 0x475258, 0x414C52, 0x5E6A6F, 0xAEB9AF, 0xD3C6AA, 0xF0E6CE, 0xA7C080, 0x83C092, 0xA7C080, 0xDBBC7F, 0xE98F90],
        light: [0xFDF6E3, 0xFFFBEF, 0xEFEBD4, 0xE6E2CC, 0xE5E0C8, 0xC4C2AC, 0x5C6A72, 0x414B50, 0x262D30, 0x5E6E00, 0x35A77C, 0x5E6E00, 0x8A6400, 0xB93B38], inks: [i(0x2D3B3A, 0x83A878, 0xE8DDB5, 0x161D1F), i(0xBCD2B0, 0xF4EFD8, 0xFFFDF2, 0x5C7A5E)] },
    Look { id: "rosepine", name: "Ros\u{E9} Pine", code: [Some([0xC4A7E7, 0x9CCFD8, 0xEBBCBA, 0xF6C177, 0xEB6F92, 0x5DA9C4]), Some([0x7A5FA0, 0x34717D, 0xA4554F, 0x9A5F10, 0xB4637A, 0x286983])],
        dark: [0x191724, 0x1F1D2E, 0x26233A, 0x393552, 0x2B283F, 0x524F67, 0xA09CBC, 0xE0DEF4, 0xF6F5FF, 0xEBBCBA, 0xC4A7E7, 0x9CCFD8, 0xF6C177, 0xEB6F92],
        light: [0xFAF4ED, 0xFFFAF3, 0xF2E9E1, 0xE9DFD8, 0xE6DCD3, 0xCECACD, 0x645F7D, 0x4A4569, 0x2B2742, 0xA4554F, 0x907AA9, 0x286983, 0x8F5A0D, 0xA64560], inks: [i(0x2A2540, 0xC4899B, 0xF6D5B8, 0x12101B), i(0xD9C4DC, 0xF8E4DB, 0xFFF8EE, 0x7D6A8E)] },
    Look { id: "tokyo", name: "Tokyo Night", code: [Some([0xBB9AF7, 0x2AC3DE, 0x7AA2F7, 0x9ECE6A, 0xFF9E64, 0xF7768E]), Some([0x7847BD, 0x006A83, 0x2E5FB5, 0x4B642C, 0xA3530A, 0xC0304A])],
        dark: [0x1A1B26, 0x16161E, 0x292E42, 0x343A55, 0x24283B, 0x4A5178, 0x9AA5CE, 0xC0CAF5, 0xEEF1FF, 0x7AA2F7, 0xBB9AF7, 0x9ECE6A, 0xE0AF68, 0xF7768E],
        light: [0xE6E7ED, 0xF4F5F9, 0xD6D8E3, 0xCACDDB, 0xCDD0DD, 0xAFB4C9, 0x4C5372, 0x343B58, 0x1A1E30, 0x2959AA, 0x7847BD, 0x4B642C, 0x7E5410, 0xB3283F], inks: [i(0x1A1B3A, 0x7A5CC8, 0xF7A8B8, 0x0C0D17), i(0xA9B8E8, 0xE6DDF0, 0xFFF6F0, 0x4B568C)] },
];

pub fn find(id: &str) -> &'static Look { LOOKS.iter().find(|l| l.id == id).unwrap_or(&LOOKS[0]) }
impl Look {
    pub fn half(&self, dark: bool) -> &Half { if dark { &self.dark } else { &self.light } }
    /// Puts these colours into a theme. What is to be read gets as much contrast as reading needs. `own`: the user has an accent of their own.
    pub fn dress(&self, t: &mut Theme, own: bool) {
        if self.id == "plain" { return; }
        let [back, card, fold, raised, line, faint, ash, text, strong, accent, ring, good, warn, bad] = self.half(t.dark).map(|c| Color(c, 1.0));
        (t.back, t.card, t.fold, t.raised, t.line, t.faint, t.strong) = (Color(back.0, t.back.1), card, fold, raised, line, faint, strong);
        // The lightest ground of the dark ones and the darkest of the light ones is the hardest
        (t.strong, t.text, t.ash) = (strong.seen(fold, 7.0), text.seen(fold, 4.5), ash.seen(fold, 4.5));
        (t.good, t.warn, t.bad) = (good.seen(card, 4.5), warn.seen(card, 4.5), bad.seen(card, 4.5));
        if !own { (t.accent, t.ring, t.sound) = (accent.seen(back, 3.0), ring.seen(back, 3.0), accent.seen(back, 3.0)); }
        t.on_accent = ink_on(t.accent);
    }
}
/// Black or white, whichever can be read better on a colour.
pub fn ink_on(c: Color) -> Color { let (b, w) = (Color(0x000000, 1.0), Color(0xFFFFFF, 1.0)); if b.against(c) >= w.against(c) { b } else { w } }
/// The colours for code of the theme in use: words, types, calls, texts, numbers, tags.
pub fn code(t: &Theme) -> Option<[Color; 6]> {
    // Asked for each word that is drawn, so it is worked out once for a ground
    type Key = (usize, bool, u32);
    thread_local!(static KEPT: std::cell::Cell<Option<(Key, Option<[Color; 6]>)>> = const { std::cell::Cell::new(None) });
    let l = find(crate::config::cfg().get("colors"));
    let key = (l as *const Look as usize, t.dark, t.back.0);
    if let Some((k, c)) = KEPT.get() && k == key { return c; }
    // Themes without colours for code of their own have grounds other than black and white, and those of AntiBloat are made for these two
    let own = [[0xC49BFFu32, 0x6CC7F5, 0x7AB0FF, 0x9CCB86, 0xF2A272, 0xF07E86], [0x7A3EB8, 0x0B649E, 0x2456C4, 0x22703A, 0xA8420B, 0xB02C38]][!t.dark as usize];
    let c = if l.id == "plain" { None } else { Some(l.code[!t.dark as usize].unwrap_or(own).map(|c| Color(c, 1.0).seen(t.back, 4.5))) };
    KEPT.set(Some((key, c)));
    c
}

/// A theme with a colour from somewhere else, as from the wallpaper: it becomes the accent, and a breath of it goes into everything behind.
pub fn tinted(t: &mut Theme, c: Color) {
    let breath = |to: Color, part: f32| Color(to.mix(c, part).0, to.1);
    let part = if t.dark { 0.07 } else { 0.05 };
    (t.back, t.card, t.fold, t.raised, t.line) = (breath(t.back, part), breath(t.card, part), breath(t.fold, part), breath(t.raised, part), breath(t.line, part));
    t.accent = c.seen(t.back, 3.0);
    (t.ring, t.sound, t.on_accent) = (t.accent, t.accent, ink_on(t.accent));
    (t.strong, t.text, t.ash) = (t.strong.seen(t.fold, 7.0), t.text.seen(t.fold, 4.5), t.ash.seen(t.fold, 4.5));
    (t.good, t.warn, t.bad) = (t.good.seen(t.card, 4.5), t.warn.seen(t.card, 4.5), t.bad.seen(t.card, 4.5));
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
    /// Everything can be read in every theme, in both halves, and with any colour a wallpaper can bring.
    #[test]
    fn all_can_be_read() {
        for l in &LOOKS[1..] {
            for half in ["dark", "light"] {
                for design in ["linux", "clean"] {
                    config::set_for_test("design", design); config::set_for_test("theme", half); config::set_for_test("colors", l.id);
                    let t = theme();
                    fine(&t, &format!("{} {half} {design}", l.name));
                    if let Some(c) = code(&t) { for c in c { assert!(c.against(t.back) >= 4.48, "{} {half}: code", l.name); } }
                    for c in [0xFFFFFF, 0x000000, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x808080, 0x301008] { let mut x = t; tinted(&mut x, Color(c, 1.0)); fine(&x, &format!("{} {half} with {c:06X}", l.name)); }
                }
            }
        }
        for (n, l) in LOOKS.iter().enumerate() { assert!(LOOKS[..n].iter().all(|o| o.id != l.id && o.name != l.name)); }
    }
    /// With nothing chosen everything looks as it did in 1.8.4, to the last value.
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
        assert_eq!((theme().accent.0, theme().ring.0, theme().sound.0), (0x4C8DFF, 0x4C8DFF, 0x4C8DFF));
    }
}
