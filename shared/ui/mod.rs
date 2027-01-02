mod access;
pub mod ask;
pub mod draw;
pub mod field;
pub mod ground;
pub mod kit;
pub mod scenery;
pub mod themes;
mod tip;
pub mod wall;
pub mod win;
use crate::config::cfg;
use draw::Color;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
pub struct Theme { pub dark: bool, pub back: Color, pub card: Color, pub fold: Color, pub line: Color, pub strong: Color, pub text: Color, pub ash: Color, pub faint: Color, pub accent: Color, pub on_accent: Color, pub good: Color, pub warn: Color, pub bad: Color, pub corner: f32, /** Linux template */ pub linux: bool, pub raised: Color, /** Meters and graphs */ pub ring: Color, pub sound: Color }

/// Template, then theme, then accent from wallpaper or song
pub fn theme() -> Theme {
    let c = cfg();
    let mut t = base();
    if let Some(k) = contrast() { return stark(t, k); }
    let (own, all) = (c.get("accent") != "FFFFFF", c.on("color_all"));
    let from = match c.get("colors_from") { "wallpaper" => c.wall_tint, "song" => SONG.get().or(c.wall_tint), _ => None }.map(|x| Color(x, 1.0));
    themes::find(c.get("colors")).dress(&mut t, own, all && !from.is_some_and(Color::vivid));
    // An own accent never reaches backgrounds, lines and texts
    if let Some(x) = from { themes::tinted(&mut t, x, all); } else if own { let a = t.accent; themes::tinted(&mut t, a, false); }
    t
}
thread_local!(static SONG: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) });
/// Sets the song colour. `true`: it changed.
pub fn sing(c: Option<u32>) -> bool { SONG.replace(c) != c }
/// The colours of Windows' contrast themes, for people who need them: ground, text, mark, and text on a mark. `None`: none is on.
fn contrast() -> Option<[Color; 4]> {
    use windows::Win32::{Graphics::Gdi::*, UI::{Accessibility::*, WindowsAndMessaging::*}};
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let on = !crate::DRY && unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()) }.is_ok() && h.dwFlags.contains(HCF_HIGHCONTRASTON);
    on.then(|| [COLOR_WINDOW, COLOR_WINDOWTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT].map(|n| { let c = unsafe { GetSysColor(n) }; Color((c & 255) << 16 | c & 0xFF00 | c >> 16 & 255, 1.0) }))
}
/// They count more than anything chosen here: no greys, no colours of a theme, and nothing lets something else through
fn stark(t: Theme, [back, ink, mark, on_mark]: [Color; 4]) -> Theme {
    let state = |c: Color| c.seen(back, 4.5);
    Theme { dark: back.bright() < 0.18, back, card: back, fold: back.mix(ink, 0.12), line: ink, strong: ink, text: ink, ash: ink, faint: back.mix(ink, 0.6), accent: mark, on_accent: on_mark, good: state(t.good), warn: state(t.warn), bad: state(t.bad), raised: back.mix(ink, 0.2), ring: mark, sound: mark, ..t }
}
/// By setting, by Windows, or by time of day
pub fn dark() -> bool {
    let c = cfg();
    match c.get("theme") {
        "dark" => true, "light" => false,
        "time" => !day(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour as i32, c.num("light_from") as i32, c.num("light_to") as i32),
        // Tests look the same on every PC
        _ => crate::DRY || crate::sys::reg::user_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme").unwrap_or(0) == 0,
    }
}
/// Whether an hour is between two others, also across midnight. Equal hours: never.
fn day(now: i32, from: i32, to: i32) -> bool { if from <= to { now >= from && now < to } else { now >= from || now < to } }
fn base() -> Theme {
    let c = cfg();
    let dark = dark();
    let k = |h: u32| Color(h, 1.0);
    let mut accent = k(u32::from_str_radix(c.get("accent"), 16).unwrap_or(0xFFFFFF));
    // The accent must stay visible in the other theme
    if !dark && accent.light() > 0.85 { accent = k(0x111111); } else if dark && accent.light() < 0.12 || dark && c.get("accent") == "FFFFFF" { accent = k(0xECECEC); }
    let on_accent = if accent.light() > 0.55 { k(0x000000) } else { k(0xFFFFFF) };
    let corner = match c.get("corners") { "round" => 14.0, "soft" => 8.0, _ => 0.0 };
    let solid = c.num("solid") / 100.0;
    let linux = c.linux();
    let (raised, ring, sound) = (if dark { k(0x2A2A2A) } else { k(0xE4E4E4) }, accent, accent);
    if linux {
        let (bg, ink) = if dark { (0x0C0C0C, 0xECECEC) } else { (0xFFFFFF, 0x000000) };
        let corner = match c.get("corners") { "round" => 14.0, "soft" => 8.0, _ => 2.0 };
        return Theme { dark, back: Color(bg, solid), card: k(if dark { 0x141414 } else { 0xF7F7F7 }), fold: k(if dark { 0x1D1D1D } else { 0xF1F1F1 }), line: k(if dark { 0x2C2C2C } else { 0xE2E2E2 }), strong: k(ink), text: k(if dark { 0xD6D6D6 } else { 0x1C1C1C }), ash: k(if dark { 0x969696 } else { 0x666666 }), faint: k(if dark { 0x4A4A4A } else { 0xC4C4C4 }), accent, on_accent, good: k(if dark { 0x4CC38A } else { 0x18794E }), warn: k(if dark { 0xE8B04B } else { 0x8F5B00 }), bad: k(if dark { 0xF2686B } else { 0xC62A2F }), corner, linux, raised, ring, sound };
    }
    if dark {
        Theme { dark, back: Color(0x0E0E0E, solid), card: k(0x161616), fold: k(0x202020), line: k(0x2B2B2B), strong: k(0xECECEC), text: k(0xD2D2D2), ash: k(0x9A9A9A), faint: k(0x464646), accent, on_accent, good: k(0x4CC38A), warn: k(0xE8B04B), bad: k(0xF2686B), corner, linux, raised, ring, sound }
    } else {
        Theme { dark, back: Color(0xF6F6F6, solid), card: k(0xFFFFFF), fold: k(0xE7E7E7), line: k(0xDCDCDC), strong: k(0x0A0A0A), text: k(0x242424), ash: k(0x646464), faint: k(0xC4C4C4), accent, on_accent, good: k(0x18794E), warn: k(0x8F5B00), bad: k(0xC62A2F), corner, linux, raised, ring, sound }
    }
}

impl Theme {
    /// Colours for text directly on the wallpaper
    pub fn on_wall(mut self, bright: f32) -> Theme {
        self.dark = bright < 0.32;
        let v = (bright.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u32;
        let wall = Color(v << 16 | v << 8 | v, 1.0);
        let ink = Color(if self.dark { 0xFFFFFF } else { 0x000000 }, 1.0);
        let accent = if self.accent.vivid() { self.accent.seen(wall, 3.0) } else { ink };
        // Texts only take on a colour if the backgrounds have one, too
        let ink = if self.back.vivid() { ink.mix(accent, 0.22).seen(wall, 4.5) } else { ink };
        let k = |v: f32| Color(ink.0, v);
        (self.strong, self.text, self.ash, self.faint, self.raised, self.fold, self.line) = (k(1.0), k(0.95), k(0.78), k(0.34), k(0.18), k(0.14), k(0.0));
        (self.accent, self.on_accent) = (accent, themes::ink_on(accent));
        self
    }
    /// For marks that are white or black without a colour
    pub fn mark(&self) -> Color { if self.accent.vivid() { self.accent } else { self.strong } }
    /// For whole windows: only panels let the wallpaper through
    pub fn whole(mut self) -> Theme { self.back.1 = 1.0; self }
    /// Hover and pressed background
    pub fn over(&self) -> Color { if win::pressed() { self.raised.mix(self.strong, 0.16) } else { self.raised } }
    /// Shadows are lighter in the light theme
    pub fn shade(&self, v: f32) -> f32 { if self.dark { v } else { v * 0.35 } }
    /// Icons shrink a little while pressed
    pub fn give(&self, over: bool) -> f32 { if over && win::pressed() { 0.86 } else { 1.0 } }
    pub fn light(&self) -> [(f32, Color); 4] { let i = if self.dark { 0xFFFFFF } else { 0x000000 }; let v = if self.dark { [0x8C, 0x33, 0x17, 0x1F] } else { [0x40, 0x26, 0x17, 0x1F] }; [0.0, 0.28, 0.6, 1.0].into_iter().zip(v).map(|(p, a)| (p, Color(i, a as f32 / 255.0))).collect::<Vec<_>>().try_into().unwrap() }
    fn wash(&self) -> [(f32, Color); 3] { [(0.0, self.strong.a(if self.dark { 0.085 } else { 0.0 })), (0.55, self.strong.a(0.012)), (1.0, self.strong.a(if self.dark { 0.0 } else { 0.035 }))] }
    pub fn island(&self, c: &draw::Canvas, r: draw::Rect) {
        let k = self.corner * 1.36;
        if ground::material() != ground::Material::Clear { c.shadow(r, k, 16.0, self.shade(0.5)); }
        self.stand(c, r, k, self.back, true);
        if ground::material() == ground::Material::Clear { return; }
        c.blend(r, k, (0.0, r.y), (0.0, r.bottom()), &self.wash());
        self.edge(c, r, k);
    }
    /// Dock background. Without a gap it is attached to the screen edge.
    pub fn base(&self, c: &draw::Canvas, r: draw::Rect, gap: f32, corner: bool) {
        if gap > 0.0 { return self.island(c, r); }
        let g = ground::of(self, c, self.back, true);
        if matches!(g, ground::Ground::Nothing) { return c.fill_with(r, 0.0, &g); }
        let line = if self.linux { self.light().to_vec() } else { vec![(0.0, self.line), (1.0, self.line)] };
        c.grown(r, self.corner * 1.15, self.corner * 0.6, corner, &g, self.shade(0.4), &self.wash(), &line);
    }
    /// Gradient of the bar's line, across the whole screen
    pub fn rail(&self) -> Vec<(f32, Color)> { if self.linux { let i = if self.dark { 0xFFFFFF } else { 0x000000 }; [(0.0, 0.48), (0.5, 0.42), (1.0, 0.34)].map(|(p, a)| (p, Color(i, a))).to_vec() } else { vec![(0.0, self.line), (1.0, self.line)] } }
    pub fn hang(&self, c: &draw::Canvas, r: draw::Rect, k: f32, f: f32, across: (f32, f32)) {
        let g = ground::of(self, c, self.back, false);
        c.hung(r, k, f, &g, self.shade(0.45), across, &self.rail());
        if ground::material() == ground::Material::Paper { ground::fibres(c, draw::Rect { y: r.y + 0.5, h: r.h - 0.5, ..r }, k); }
    }
    pub fn edge(&self, c: &draw::Canvas, r: draw::Rect, radius: f32) { if self.linux { c.lit(r, radius, &self.light()) } else { c.edge(r, radius, self.line, 1.0) } }
}

/// Title bar of Windows in the colours of the theme
pub fn caption(h: windows::Win32::Foundation::HWND) {
    use windows::Win32::Graphics::Dwm::*;
    let t = theme();
    let c = |c: Color| (c.0 & 255) << 16 | (c.0 & 0xFF00) | c.0 >> 16 & 255;
    for (a, v) in [(DWMWA_CAPTION_COLOR, c(t.back)), (DWMWA_TEXT_COLOR, c(t.strong)), (DWMWA_BORDER_COLOR, c(t.line)), (DWMWA_USE_IMMERSIVE_DARK_MODE, t.dark as u32)] { unsafe { let _ = DwmSetWindowAttribute(h, a, &v as *const u32 as _, 4); } }
}

/// Extra row height from the density option
pub fn air() -> f32 { match cfg().get("density") { "normal" => 4.0, "roomy" => 10.0, _ => 0.0 } }
/// Which tabs to show when not all fit: first index, count, width
pub fn strip(n: usize, at: usize, room: f32, least: f32, most: f32) -> (usize, usize, f32) {
    let fit = ((room / least) as usize).clamp(1, n.max(1));
    let first = if n > fit { at.saturating_sub(fit / 2).min(n - fit) } else { 0 };
    (first, fit.min(n), (room / fit.min(n).max(1) as f32).min(most))
}
/// Animation time after the motion option. 0: none.
pub fn ms(full: f32) -> f32 {
    // Defaults to the Windows setting "Animation effects"
    static MOVES: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| unsafe { use windows::Win32::UI::WindowsAndMessaging::*; let mut on = windows::core::BOOL(1); let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()); crate::DRY || on.as_bool() });
    match cfg().get("motion") { "full" if !cfg().chosen("motion") && !*MOVES => 0.0, "full" => full, "quick" => full * 0.5, _ => 0.0 }
}

/// Animation from one value to another
#[derive(Clone, Copy)]
pub struct Glide { pub from: f32, pub to: f32, since: Instant, ms: f32, /** Per ms, at the start of a spring. `None`: eased. */ speed: Option<f32> }
impl Glide {
    pub fn at(v: f32) -> Glide { Glide { from: v, to: v, since: Instant::now(), ms: 0.0, speed: None } }
    pub fn go(&mut self, to: f32, full: f32) { if to != self.to { *self = Glide { from: self.now(), to, since: Instant::now(), ms: ms(full), speed: None }; } }
    /// Critically damped spring for things that slide. Turned around halfway, it keeps its speed. `full`: until it rests, 95 % is done after half of it.
    pub fn slide(&mut self, to: f32, full: f32) { if to != self.to { *self = Glide { from: self.now(), to, since: Instant::now(), ms: ms(full), speed: Some(self.speed()) }; } }
    fn spring(&self, v: f32) -> (f32, f32, f32, f32) { let (w, a) = (9.2 / self.ms, self.from - self.to); let t = self.part() * self.ms; (w, a, v + w * a, t) }
    fn speed(&self) -> f32 {
        let p = self.part();
        if p >= 1.0 { return 0.0; }
        match self.speed { Some(v) => { let (w, a, b, t) = self.spring(v); (b - w * (a + b * t)) * (-w * t).exp() } None => (self.to - self.from) * 4.0 * (1.0 - p).powi(3) / self.ms }
    }
    pub fn jump(&mut self, to: f32) { *self = Glide::at(to); }
    fn part(&self) -> f32 { if self.ms <= 0.0 { 1.0 } else { (self.since.elapsed().as_secs_f32() * 1000.0 / self.ms).min(1.0) } }
    pub fn now(&self) -> f32 {
        if let Some(v) = self.speed { if self.part() >= 1.0 { return self.to; } let (w, a, b, t) = self.spring(v); return self.to + (a + b * t) * (-w * t).exp(); }
        let p = 1.0 - (1.0 - self.part()).powi(4); self.from + (self.to - self.from) * p
    }
    pub fn moving(&self) -> bool { self.part() < 1.0 && (self.from != self.to || self.speed.is_some_and(|v| v != 0.0)) }
}

/// Segoe Fluent Icons, and all of them are in Segoe MDL2 Assets of Windows 10 as well
pub mod sign {
    pub const SEARCH: &str = "\u{E721}"; pub const GEAR: &str = "\u{E713}"; pub const POWER: &str = "\u{E7E8}"; pub const LOCK: &str = "\u{E72E}"; pub const UNLOCK: &str = "\u{E785}"; pub const PLACE: &str = "\u{E707}";
    pub const SOUND: [&str; 4] = ["\u{E992}", "\u{E993}", "\u{E994}", "\u{E995}"]; pub const MUTE: &str = "\u{E74F}";
    pub const WIFI: &str = "\u{E701}"; pub const CABLE: &str = "\u{E839}"; pub const OFFLINE: &str = "\u{EB55}"; pub const BLUETOOTH: &str = "\u{E702}";
    pub const UP: &str = "\u{E70E}"; pub const DOWN: &str = "\u{E70D}"; pub const LEFT: &str = "\u{E76B}"; pub const RIGHT: &str = "\u{E76C}";
    pub const CLOSE: &str = "\u{E8BB}"; pub const CHECK: &str = "\u{E73E}"; pub const PIN: &str = "\u{E718}"; pub const UNPIN: &str = "\u{E77A}";
    pub const FOLDER: &str = "\u{E8B7}"; pub const SNIP: &str = "\u{E722}"; pub const SCREEN: &str = "\u{E7F4}"; pub const APPS: &str = "\u{E71D}";
    pub const HOME: &str = "\u{E80F}"; pub const SHIELD: &str = "\u{EA18}"; pub const BROOM: &str = "\u{EA99}"; pub const START: &str = "\u{E7B5}"; pub const HISTORY: &str = "\u{E81C}";
    pub const BIN: &str = "\u{E74D}"; pub const KEYS: &str = "\u{E765}";
    pub const WARNING: &str = "\u{E7BA}"; pub const MOON: &str = "\u{E708}"; pub const RESTART: &str = "\u{E777}"; pub const LEAVE: &str = "\u{F3B1}"; pub const PAINT: &str = "\u{E790}";
    pub const PLAY: &str = "\u{F5B0}"; pub const PAUSE: &str = "\u{F8AE}"; pub const BACK: &str = "\u{F8AC}"; pub const NEXT: &str = "\u{F8AD}";
    pub const NOTE: &str = "\u{E8D6}"; pub const PULSE: &str = "\u{E9D9}"; pub const OPEN: &str = "\u{E8A7}"; pub const BATTERY: u32 = 0xEBA0; pub const CHARGING: u32 = 0xEBAB;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn after(g: &Glide, ms: u64) -> Glide { Glide { since: g.since.checked_sub(std::time::Duration::from_millis(ms)).unwrap(), ..*g } }
    /// Every contrast theme of Windows 11: all of it can be read
    #[test]
    fn contrast_themes_count_more() {
        let k = |h: u32| Color(h, 1.0);
        for (name, c) in [("Aquatic", [0x202020, 0xFFFFFF, 0x8EE3F0, 0x263B50]), ("Desert", [0xFFFAEF, 0x3D3D3D, 0x903909, 0xFFF5E3]), ("Dusk", [0x2D3236, 0xFFFFFF, 0xABCFF2, 0x212D3B]), ("Night sky", [0x000000, 0xFFFFFF, 0xD6B4FD, 0x2B2B2B])] {
            let c = c.map(k);
            let t = stark(theme(), c);
            for ink in [t.strong, t.text, t.ash] { for ground in [t.back, t.card, t.fold, t.raised] { assert!(ink.against(ground) >= 4.5, "{name}"); } }
            for ink in [t.good, t.warn, t.bad] { assert!(ink.against(t.back) >= 4.5, "{name}"); }
            assert!(t.on_accent.against(t.accent) >= 4.5 && t.back.1 == 1.0 && t.dark == (name != "Desert"), "{name}");
        }
    }
    /// Never runs over its end, rests exactly there, and doesn't jump when it is turned around
    #[test]
    fn slides_like_a_spring() {
        let mut g = Glide::at(0.0);
        g.slide(1.0, 500.0);
        let way: Vec<f32> = (0..=50).map(|n| after(&g, n * 10).now()).collect();
        assert!(way.windows(2).all(|w| w[1] >= w[0]) && way.iter().all(|v| (0.0..=1.0).contains(v)), "{way:?}");
        assert!(way[2] < 0.1 && way[25] > 0.93 && (1.0 - way[49]).abs() < 0.002 && way[50] == 1.0 && !after(&g, 500).moving(), "{way:?}");
        let mut back = after(&g, 80);
        let (at, speed) = (back.now(), back.speed());
        back.slide(0.0, 300.0);
        assert!((back.now() - at).abs() < 0.02 && speed > 0.0 && (back.speed() - speed).abs() < speed * 0.3, "{at} {speed} {}", back.speed());
        assert!(after(&back, 300).now() == 0.0);
    }
}
