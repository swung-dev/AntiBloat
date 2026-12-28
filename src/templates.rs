//! Whole looks: the ones AntiBloat brings and the ones somebody saves.
use crate::config::{Config, OPTIONS, Opt, option, valid};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group { Ours, First, Nineties, Later, Linux, Today }
/// `linux`: Start as a page and a panel with pages. Otherwise Start as a list and a panel under the clock.
pub struct Template { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub group: Group, pub linux: bool, pub sets: &'static [(&'static str, &'static str)] }
impl Template {
    /// Brings a wallpaper, see `ui::scenery`
    pub fn scene(&self) -> bool { crate::ui::scenery::ALL.contains(&self.id) }
}

use Group::*;
/// What a template decides about. The next one puts all of it back first, or parts of the last would stay.
/// Never light or dark, anything that goes online, or what somebody typed. The wallpaper is separate.
const DECIDES: &[&str] = &["style", "colors", "colors_from", "accent", "color_all", "corners", "frame", "titles", "win_buttons", "material", "solid", "font", "icon_style", "screen_corners", "density", "motion", "desk_icons", "bar", "bar_edge", "bar_shape", "bar_hide", "bar_windows", "bar_apps_at", "bar_start", "start_word", "bar_words", "bar_height", "bar_desks", "bar_desks_look", "bar_title", "bar_media", "bar_moves", "bar_stats", "bar_tray", "bar_status", "bar_clock", "clock_date", "dock", "dock_edge", "dock_align", "dock_long", "dock_tiles", "dock_clock", "dock_names", "dock_hide", "dock_size", "dock_start", "dock_zoom", "dock_color", "dock_bin", "dock_labels", "dock_corner", "dock_float", "start_look", "launcher_place", "key_overview", "zones", "corner_tl", "music_show"];
/// Only what differs from the defaults
pub const TEMPLATES: &[Template] = &[
    Template { id: "linux", name: "WinLix", group: Ours, linux: true, about: "Linux on Windows: a clear bar with music and load, code letters, two desktops, no icons. The dock and its corner stay away until you need them.", sets: &[
        ("material", "clear"), ("font", "Cascadia Code"), ("desk_icons", "on"), ("bar_tray", "off"), ("bar_status", "off"), ("bar_moves", "on"), ("dock_size", "32"), ("music_show", "ring"), ("desk_limit", "2"), ("key_find", "ctrl_e"), ("key_desks", "on"), ("key_panel", "alt_space")
    ] },
    Template { id: "temple", name: "TempleOS", group: First, linux: false, about: "White, blue and yellow in tall letters of eight by eight dots. Boxes with double lines, sixteen colours, and a temple.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "temple"), ("frame", "text"), ("font", "AntiBloat Tall"), ("icon_style", "vga"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "Menu"), ("bar_desks_look", "numbers"), ("bar_moves", "on"), ("bar_tray", "off"), ("bar_status", "off"), ("dock_size", "40"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_words", "on")
    ] },
    Template { id: "dos", name: "DOS", group: First, linux: false, about: "The blue screens of text programs: two columns side by side, a grey line of commands below, yellow on blue in boxes, with hard shadows.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "dos"), ("frame", "text"), ("font", "AntiBloat Pixel"), ("icon_style", "vga"), ("bar_edge", "bottom"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "Start"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_tray", "show"), ("bar_status", "off"), ("dock", "off"), ("launcher_place", "corner"), ("start_look", "columns"), ("bar_words", "on"), ("bar_stats", "off"), ("bar_media", "off")
    ] },
    Template { id: "c64", name: "Commodore 64", group: First, linux: true, about: "Light blue around dark blue, and a cursor that waits. The bar is the border of the screen.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "c64"), ("frame", "text"), ("font", "AntiBloat Tall"), ("icon_style", "vga"), ("bar_height", "38"), ("bar_start", "on"), ("start_word", "RUN"), ("bar_desks_look", "numbers"), ("bar_tray", "off"), ("bar_status", "off"), ("dock_size", "40"), ("launcher_place", "corner"), ("bar_stats", "off"), ("bar_media", "off"), ("start_look", "menu")
    ] },
    Template { id: "amiga", name: "Amiga", group: First, linux: false, about: "Workbench in its four colours: blue, white, black and orange. A white line at the top, and the sun over the sea.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "amiga"), ("frame", "ink"), ("font", "AntiBloat Tall"), ("icon_style", "vga"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "Workbench"), ("bar_desks", "off"), ("bar_media", "off"), ("bar_title", "on"), ("bar_tray", "off"), ("dock_size", "44"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "atari", name: "Atari", group: First, linux: false, about: "White boxes with black lines on bright green, as on the desktop of the ST.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "atari"), ("frame", "ink"), ("font", "AntiBloat Pixel"), ("icon_style", "mono"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "Desk"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "off"), ("bar_stats", "off"), ("dock_edge", "right"), ("dock_align", "start"), ("dock_hide", "cover"), ("dock_size", "44"), ("dock_bin", "on"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "macintosh", name: "Macintosh", group: First, linux: false, about: "Black or white, nothing in between. A line with menus at the top, a list that hangs from it, the close box at the left, and grey made of dots.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "macintosh"), ("frame", "ink"), ("font", "Verdana"), ("icon_style", "mono"), ("bar_height", "28"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "off"), ("bar_stats", "off"), ("bar_status", "off"), ("dock_hide", "cover"), ("dock_size", "44"), ("dock_bin", "on"), ("dock_float", "6"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "tube", name: "Unix terminal", group: First, linux: true, about: "Amber light on a dark tube. Numbers, load and time as text, icons in one colour.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "tube"), ("frame", "text"), ("font", "AntiBloat Pixel"), ("icon_style", "one"), ("desk_icons", "on"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "menu"), ("bar_desks_look", "numbers"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "off"), ("bar_status", "off"), ("desk_limit", "4"), ("launcher_place", "corner"), ("start_look", "menu")
    ] },
    Template { id: "next", name: "NeXTSTEP", group: Nineties, linux: false, about: "Grey tiles one below the other at the right edge with the clock among them, a menu with a black title, buttons on both sides. The bar waits at the upper edge.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "next"), ("frame", "carved"), ("font", "Arial"), ("icon_style", "pixel"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "Workspace"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_stats", "off"), ("bar_tray", "off"), ("dock_edge", "right"), ("dock_align", "start"), ("dock_tiles", "on"), ("dock_hide", "never"), ("dock_size", "48"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_hide", "auto"), ("dock_clock", "on"), ("win_buttons", "split")
    ] },
    Template { id: "win95", name: "Windows 95", group: Nineties, linux: false, about: "The grey bar with its raised buttons, Start as a narrow list with its banner, the clock in a sunken box, dark blue titles, and teal.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "win95"), ("frame", "raised"), ("font", "Microsoft Sans Serif"), ("icon_style", "pixel"), ("bar_edge", "bottom"), ("bar_height", "30"), ("bar_start", "on"), ("start_word", "Start"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_stats", "off"), ("bar_tray", "show"), ("clock_date", "off"), ("dock", "off"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_media", "off")
    ] },
    Template { id: "warp", name: "OS/2 Warp", group: Nineties, linux: false, about: "Broad slopes in grey, pages in pale yellow. The bar with all windows is at the top, a launch pad waits below.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "warp"), ("frame", "thick"), ("font", "Microsoft Sans Serif"), ("icon_style", "pixel"), ("bar_height", "32"), ("bar_start", "on"), ("start_word", "Warp"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_tray", "show"), ("dock_tiles", "on"), ("dock_hide", "cover"), ("launcher_place", "corner"), ("win_buttons", "split")
    ] },
    Template { id: "cde", name: "CDE", group: Nineties, linux: false, about: "The big Unix machines: a front panel across the lower edge with a clock and deep slopes, four workspaces, blue-grey and pink. The bar waits at the upper edge.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "cde"), ("frame", "thick"), ("font", "Lucida Sans Unicode"), ("icon_style", "pixel"), ("bar_height", "32"), ("bar_desks_look", "numbers"), ("bar_tray", "off"), ("bar_clock", "middle"), ("dock_tiles", "on"), ("dock_hide", "never"), ("dock_size", "48"), ("desk_limit", "4"), ("bar_hide", "auto"), ("dock_clock", "on"), ("win_buttons", "split"), ("dock_long", "on"), ("start_look", "menu"), ("launcher_place", "dock")
    ] },
    Template { id: "irix", name: "IRIX", group: Nineties, linux: true, about: "From the workstations that made films: a chest of tools at the upper left, pieces that float, grey-green marble.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "irix"), ("frame", "thick"), ("font", "Arial"), ("icon_style", "pixel"), ("bar_shape", "pieces"), ("bar_height", "38"), ("bar_start", "on"), ("start_word", "Toolchest"), ("bar_desks_look", "numbers"), ("bar_tray", "off"), ("dock_size", "44"), ("dock_float", "6"), ("dock_hide", "cover"), ("launcher_place", "corner"), ("desk_limit", "4"), ("start_look", "menu"), ("win_buttons", "split")
    ] },
    Template { id: "beos", name: "BeOS", group: Nineties, linux: false, about: "Yellow tabs on light grey, and the Deskbar at the upper right: menu, clock and all programs with their names. The bar waits at the upper edge.", sets: &[
        ("corners", "square"), ("motion", "quick"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "beos"), ("frame", "soft"), ("font", "Arial"), ("icon_style", "pixel"), ("bar_height", "30"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_tray", "show"), ("bar_stats", "off"), ("launcher_place", "corner"), ("start_look", "menu"), ("win_buttons", "left"), ("bar_hide", "auto"), ("dock_clock", "on"), ("dock_names", "on"), ("dock_edge", "right"), ("dock_align", "start"), ("dock_hide", "never"), ("dock_size", "24"), ("bar_media", "off")
    ] },
    Template { id: "platinum", name: "Mac OS 8", group: Nineties, linux: false, about: "Platinum: light grey with thin dark lines, the menu line at the top, a strip of small tiles at the lower left.", sets: &[
        ("corners", "square"), ("motion", "quick"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "platinum"), ("frame", "soft"), ("font", "Verdana"), ("icon_style", "pixel"), ("bar_height", "28"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_stats", "off"), ("bar_tray", "off"), ("dock_align", "start"), ("dock_tiles", "on"), ("dock_hide", "cover"), ("dock_size", "32"), ("dock_bin", "on"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "plan9", name: "Plan 9", group: Nineties, linux: false, about: "Pale yellow paper, pale cyan lines, plain grey behind. For people who think a mouse has three buttons.", sets: &[
        ("corners", "square"), ("motion", "off"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "plan9"), ("frame", "ink"), ("font", "Lucida Sans Unicode"), ("icon_style", "pixel"), ("desk_icons", "on"), ("bar_height", "28"), ("bar_start", "on"), ("start_word", "New"), ("bar_desks_look", "numbers"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "off"), ("dock_edge", "right"), ("launcher_place", "corner"), ("start_look", "menu")
    ] },
    Template { id: "win2000", name: "Windows 2000", group: Later, linux: false, about: "The quiet one for work: warm grey, thin edges, a blue that goes from dark to light.", sets: &[
        ("corners", "square"), ("motion", "quick"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("titles", "on"), ("colors", "win2000"), ("frame", "raised"), ("font", "Tahoma"), ("bar_edge", "bottom"), ("bar_height", "32"), ("bar_start", "on"), ("start_word", "Start"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_stats", "off"), ("bar_tray", "show"), ("clock_date", "off"), ("dock", "off"), ("launcher_place", "corner"), ("start_look", "menu"), ("bar_media", "off")
    ] },
    Template { id: "xp", name: "Windows XP", group: Later, linux: false, about: "The blue bar with the green Start button, Start in two columns with your folders, round blue windows, and two green hills under a summer sky.", sets: &[
        ("colors", "xp"), ("frame", "luna"), ("corners", "soft"), ("font", "Tahoma"), ("titles", "on"), ("motion", "quick"), ("bar_edge", "bottom"), ("bar_height", "34"), ("bar_start", "on"), ("start_word", "start"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_stats", "off"), ("bar_tray", "show"), ("clock_date", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("start_look", "columns"), ("bar_media", "off")
    ] },
    Template { id: "aqua", name: "Mac OS X", group: Later, linux: false, about: "Drops of blue gel on fine stripes, a light bar with menus, lights at the left of each window, and a dock whose icons grow under the pointer.", sets: &[
        ("colors", "aqua"), ("frame", "gel"), ("corners", "soft"), ("font", "Lucida Sans Unicode"), ("titles", "on"), ("bar_height", "28"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "56"), ("dock_bin", "on"), ("dock_corner", "off"), ("start_look", "full"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "win7", name: "Windows 7", group: Later, linux: false, about: "Glass with a shine: a round Start button, large icons in a dark bar, light windows, and rays through deep blue.", sets: &[
        ("colors", "win7"), ("frame", "gloss"), ("material", "frost"), ("solid", "60"), ("corners", "soft"), ("font", "Segoe UI"), ("titles", "on"), ("bar_edge", "bottom"), ("bar_height", "46"), ("bar_start", "on"), ("bar_windows", "icons"), ("bar_desks", "off"), ("bar_stats", "off"), ("bar_tray", "show"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("start_look", "columns")
    ] },
    Template { id: "win8", name: "Windows 8", group: Later, linux: true, about: "Start full of flat tiles in the colours of their icons, large plain areas in violet and cyan. No round corner anywhere.", sets: &[
        ("colors", "win8"), ("corners", "square"), ("font", "Segoe UI"), ("titles", "on"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "42"), ("bar_start", "on"), ("bar_windows", "icons"), ("bar_desks", "off"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("start_look", "tiles")
    ] },
    Template { id: "gnome", name: "GNOME", group: Linux, linux: true, about: "A black line with the clock in the middle, and a large round dock that makes way. The upper left corner shows all windows.", sets: &[
        ("colors", "gnome"), ("density", "normal"), ("bar_height", "32"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "52"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("dock_float", "12"), ("key_overview", "win_tab"), ("corner_tl", "overview"), ("start_look", "full")
    ] },
    Template { id: "ubuntu", name: "Ubuntu", group: Linux, linux: true, about: "The dock at the left from top to bottom, always there, the bin at its end. Aubergine that turns into orange.", sets: &[
        ("colors", "ubuntu"), ("density", "normal"), ("bar_height", "30"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_edge", "left"), ("dock_align", "start"), ("dock_long", "on"), ("dock_hide", "never"), ("dock_size", "48"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_bin", "on"), ("dock_corner", "off"), ("key_overview", "win_tab"), ("start_look", "full")
    ] },
    Template { id: "plasma", name: "Plasma", group: Linux, linux: false, about: "One frosted panel that floats at the bottom: Start and its menu in the corner, numbered desktops, apps, tray and clock.", sets: &[
        ("colors", "breeze"), ("material", "frost"), ("solid", "75"), ("corners", "soft"), ("bar_edge", "bottom"), ("bar_shape", "float"), ("bar_height", "48"), ("bar_start", "on"), ("bar_windows", "icons"), ("bar_desks_look", "numbers"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("key_overview", "win_tab"), ("corner_tl", "overview"), ("start_look", "columns")
    ] },
    Template { id: "mint", name: "Linux Mint", group: Linux, linux: false, about: "Everything where it has always been: a bar at the bottom, the menu in the corner, windows with their names. Fresh green.", sets: &[
        ("colors", "mint"), ("corners", "soft"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "42"), ("bar_start", "on"), ("start_word", "Menu"), ("bar_windows", "names"), ("bar_desks", "off"), ("bar_tray", "show"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("start_look", "columns"), ("bar_media", "off")
    ] },
    Template { id: "elementary", name: "elementary", group: Linux, linux: true, about: "Quiet and light: the clock in the middle of a frosted line, a dock that makes way, ridges in the mist.", sets: &[
        ("colors", "elementary"), ("material", "frost"), ("solid", "60"), ("corners", "soft"), ("density", "normal"), ("bar_height", "30"), ("bar_desks", "off"), ("bar_clock", "middle"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "52"), ("dock_float", "6"), ("dock_corner", "off"), ("key_overview", "win_tab"), ("win_buttons", "split"), ("start_look", "full")
    ] },
    Template { id: "hyprland", name: "Hyprland", group: Linux, linux: true, about: "Frosted pieces with numbers, load and music, soft lights behind them, four desktops, and quarters for windows.", sets: &[
        ("colors", "catppuccin"), ("material", "frost"), ("font", "Cascadia Code"), ("desk_icons", "on"), ("bar_shape", "pieces"), ("bar_height", "42"), ("bar_desks_look", "numbers"), ("bar_clock", "middle"), ("bar_moves", "on"), ("dock_corner", "off"), ("dock_float", "10"), ("key_overview", "win_tab"), ("zones", "four"), ("desk_limit", "4")
    ] },
    Template { id: "i3", name: "i3", group: Linux, linux: true, about: "Only what you need for work: numbers, the title of the window, load and time in one flat black line. Nothing moves.", sets: &[
        ("colors", "i3"), ("corners", "square"), ("font", "Consolas"), ("motion", "off"), ("titles", "on"), ("desk_icons", "on"), ("bar_edge", "bottom"), ("bar_height", "28"), ("bar_desks_look", "numbers"), ("bar_title", "on"), ("bar_media", "off"), ("bar_tray", "show"), ("dock_edge", "left"), ("dock_size", "32"), ("dock_zoom", "off"), ("dock_color", "off"), ("dock_corner", "off"), ("zones", "three"), ("desk_limit", "4")
    ] },
    Template { id: "kali", name: "Kali", group: Linux, linux: true, about: "Dark slate and electric blue, windows with their names at the top, and a honeycomb that glows.", sets: &[
        ("colors", "kali"), ("corners", "soft"), ("font", "Cascadia Code"), ("titles", "on"), ("bar_height", "34"), ("bar_start", "on"), ("bar_windows", "names"), ("bar_desks_look", "numbers"), ("bar_tray", "show"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "corner"), ("desk_limit", "4"), ("start_look", "columns")
    ] },
    Template { id: "win11", name: "Windows 11", group: Today, linux: false, about: "Icons in the middle of a frosted bar, Start above them, soft corners.", sets: &[
        ("colors", "win11"), ("material", "frost"), ("solid", "85"), ("corners", "soft"), ("density", "normal"), ("bar_edge", "bottom"), ("bar_height", "48"), ("bar_windows", "icons"), ("bar_apps_at", "middle"), ("bar_desks", "off"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "dock"), ("key_overview", "win_tab")
    ] },
    Template { id: "macos", name: "macOS", group: Today, linux: false, about: "A thin frosted line with menus, large icons in the middle, the three lights at the left of a window, and a round dock of glass whose icons grow.", sets: &[
        ("colors", "macos"), ("material", "frost"), ("solid", "60"), ("density", "normal"), ("bar_height", "28"), ("bar_start", "on"), ("bar_desks", "off"), ("bar_title", "on"), ("bar_media", "off"), ("bar_stats", "off"), ("dock_hide", "cover"), ("dock_size", "56"), ("dock_bin", "on"), ("dock_corner", "off"), ("dock_float", "8"), ("key_overview", "win_tab"), ("start_look", "full"), ("bar_words", "on"), ("win_buttons", "left")
    ] },
    Template { id: "chromeos", name: "ChromeOS", group: Today, linux: true, about: "A calm shelf with round icons in its middle, the clock at its end, and paper cut into circles.", sets: &[
        ("colors", "chromeos"), ("font", "Verdana"), ("density", "roomy"), ("bar_edge", "bottom"), ("bar_height", "48"), ("bar_windows", "icons"), ("bar_apps_at", "middle"), ("bar_desks", "off"), ("bar_stats", "off"), ("dock", "off"), ("dock_corner", "off"), ("launcher_place", "dock"), ("key_overview", "win_tab"), ("start_look", "full")
    ] },
];
pub fn find(id: &str) -> Option<&'static Template> { TEMPLATES.iter().find(|t| t.id == id) }

/// A look somebody saved. `options` are complete, so later defaults don't change it.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Saved { pub name: String, pub options: BTreeMap<String, String>, pub bar_order: Vec<String>, pub seed: u32 }
pub const MOST: usize = 24;
/// Belongs to a saved look. Not what somebody typed, what goes into other programs, or what is not about the look.
fn kept(o: &Opt) -> bool {
    use crate::config::Kind;
    let page = matches!(o.page, "look" | "wall" | "desk" | "bar" | "dock") || matches!(o.key, "launcher_place" | "start_look" | "start_sort" | "key_overview" | "zones" | "corner_tl" | "corner_tr" | "corner_bl" | "corner_br" | "power_page" | "music_show" | "desk_limit");
    (page && !matches!(o.kind, Kind::Words(..)) || o.key == "start_word") && !matches!(o.key, "look_apps" | "look_consoles" | "look_guest" | "wall_template" | "weather" | "weather_unit" | "own_every" | "clock24")
}

/// Start and panel of a template that no longer exists
fn was_kind(id: &str) -> &'static str { if ["clean", "classic", "xfce", "cupertino", "eleven", "paper", "retro"].contains(&id) { "clean" } else { "linux" } }

impl Config {
    /// Everything about the look as it is now
    pub fn look_now(&self, name: &str) -> Saved { Saved { name: name.into(), options: OPTIONS.iter().filter(|o| kept(o)).map(|o| (o.key.to_string(), self.get(o.key).to_string())).collect(), bar_order: self.bar_order.clone(), seed: self.wall_seed } }
    pub(crate) fn dress(&mut self, t: &Template) {
        for k in DECIDES { self.put(k, option(k).map_or("", |o| o.normal)); }
        for (k, v) in t.sets { self.put(k, v); }
        self.own_now.clear();
        // Its wallpaper, and the way back to the one from before
        if t.scene() && self.on("wall_template") { self.scene_on(); } else { self.scene_off(); }
    }
    /// The wallpaper that is asked for. One of a template that has none, for example from a scene: the user's own
    pub fn wall_kind(&self) -> &str { match self.get("wall") { "template" if !find(self.get("design")).is_some_and(Template::scene) => "own", w => w } }
    fn scene_on(&mut self) {
        if self.get("wall") != "template" { self.wall_before = Some((self.get("wall").into(), self.get("wall_auto").into())); }
        self.put("wall", "template");
        self.put("wall_auto", "off");
    }
    pub(crate) fn scene_off(&mut self) {
        if self.get("wall") != "template" { return; }
        let (wall, auto) = self.wall_before.take().unwrap_or(("own".into(), "off".into()));
        self.put("wall", &wall);
        self.put("wall_auto", &auto);
    }
    /// Templates that no longer exist: the look stays as it is, and is kept under a name
    pub(crate) fn mend(&mut self) {
        let id = if self.chosen("design") { self.said("design") } else { "clean".into() };
        if find(&id).is_some() { return; }
        if self.get("style") == "template" { self.put("style", was_kind(&id)); }
        self.put("design", "linux");
        if self.own_now.is_empty() { self.save_look("My look before 1.25"); }
    }
    /// Notes the look before another one is tried. Looking through several templates in a row keeps the first.
    pub(crate) fn note_look(&mut self) { let now = self.look_now(""); if self.look_tried.as_ref() != Some(&now) { self.look_before = Some(now); } }
    pub(crate) fn tried(&mut self) { self.look_tried = Some(self.look_now("")); }
    fn put_on(&mut self, s: &Saved) {
        let before = (self.get("wall").to_string(), self.get("wall_auto").to_string());
        // One from an older version does not know every option: as it was then, and that is the default
        for o in OPTIONS.iter().filter(|o| kept(o)) { self.put(o.key, s.options.get(o.key).filter(|v| valid(o, v)).map_or(o.normal, |v| v)); }
        if let Some(id) = s.options.get("design").filter(|id| find(id).is_none()) && self.get("style") == "template" { self.put("style", was_kind(id)); }
        (self.bar_order, self.wall_seed, self.own_now) = (s.bar_order.clone(), s.seed, s.name.clone());
        if self.get("wall") == "template" && before.0 != "template" { self.wall_before = Some(before); }
    }
    /// For previews
    pub fn wear_like(&mut self, c: &Config) { self.put_on(&c.look_now("")); }
    pub fn wear_own(&mut self, n: usize) { if let Some(s) = self.own.get(n).cloned() { self.note_look(); self.put_on(&s); self.tried(); } }
    /// And with another press forward again
    pub fn look_back(&mut self) { if let Some(b) = self.look_before.take() { let now = Saved { name: self.own_now.clone(), ..self.look_now("") }; self.put_on(&b); self.tried(); self.look_before = Some(now); } }
    /// The same name replaces it. `false`: no name, or there are too many
    pub fn save_look(&mut self, name: &str) -> bool {
        let name: String = name.trim().chars().take(30).collect();
        if name.is_empty() { return false; }
        let s = self.look_now(&name);
        match self.own.iter().position(|o| o.name.to_lowercase() == name.to_lowercase()) { Some(n) => self.own[n] = s, None if self.own.len() < MOST => self.own.push(s), None => return false }
        self.own_now = name;
        true
    }
    /// The one that is worn, and whether something has been changed since
    pub fn own_worn(&self) -> Option<(usize, bool)> { let n = self.own.iter().position(|o| !self.own_now.is_empty() && o.name == self.own_now)?; let (a, b) = (&self.own[n], self.look_now("")); Some((n, a.options.iter().any(|(k, v)| b.options.get(k).is_some_and(|x| x != v)) || a.bar_order != b.bar_order)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Kind;
    fn wears(id: &str) -> Config { let mut c = Config::default(); c.pick("design", id); c }
    #[test]
    fn templates_only_set_what_exists() {
        let Some(Kind::Choice(l)) = option("design").map(|o| &o.kind) else { panic!() };
        assert_eq!(l.to_vec(), TEMPLATES.iter().map(|t| (t.id, t.name)).collect::<Vec<_>>(), "the option names the same ones");
        for (n, t) in TEMPLATES.iter().enumerate() {
            assert!(TEMPLATES[..n].iter().all(|o| o.id != t.id && o.name != t.name));
            for (i, (k, v)) in t.sets.iter().enumerate() {
                assert!(option(k).is_some_and(|o| valid(o, v)), "{} {k} {v}", t.id);
                assert!(t.sets[..i].iter().all(|s| s.0 != *k), "{} {k} twice", t.id);
                assert!(option(k).unwrap().normal != *v || option(k).unwrap().page == "keys", "{} {k} is the default", t.id);
                assert!(!k.starts_with("wall") && !matches!(*k, "theme" | "weather" | "updates" | "own_text"), "{} {k} is not for a template", t.id);
                assert!(option(k).unwrap().page == "keys" || *k == "desk_limit" || DECIDES.contains(k), "{k} would stay in the next one");
            }
            // The bar never lies on the dock or on the taskbar of Windows
            let c = wears(t.id);
            assert!(c.clash("bar_edge", c.get("bar_edge")).is_none() && c.linux() == t.linux, "{}", t.id);
            assert!(c.get("bar_edge") == "top" || if c.on("dock") { c.get("dock_edge") != "bottom" } else { c.get("bar_windows") != "off" }, "{} has two things at the bottom", t.id);
            assert!(c.get("bar_edge") == t.sets.iter().find(|s| s.0 == "bar_edge").map_or("top", |s| s.1), "{} was repaired", t.id);
            assert!(c.on("dock") || c.get("bar_windows") != "off", "{} has no place for apps", t.id);
        }
        assert!(DECIDES.iter().all(|k| option(k).is_some_and(kept)), "a saved look keeps all of it");
        assert!(TEMPLATES.iter().all(|t| t.scene() || t.id == "linux") && crate::ui::scenery::ALL.iter().all(|s| find(s).is_some()));
        // Each one is a look of its own
        for a in TEMPLATES { for b in TEMPLATES { if a.id != b.id { let (x, y) = (wears(a.id).look_now(""), wears(b.id).look_now("")); assert!(x.options.iter().filter(|(k, v)| y.options[*k] != **v).count() > 5, "{} is nearly {}", a.id, b.id); } } }
    }
    /// Nothing of the last template stays, and what is not about the look does
    #[test]
    fn one_after_another() {
        for a in TEMPLATES { for b in TEMPLATES {
            let mut c = wears(a.id);
            for (k, v) in [("theme", "light"), ("weather_place", "Oslo"), ("shelf", "on")] { c.set(k, v); }
            c.pick("design", b.id);
            let fresh = wears(b.id);
            for k in DECIDES { assert_eq!(c.get(k), fresh.get(k), "{k} of {} after {}", b.id, a.id); }
            assert_eq!(["theme", "weather_place", "shelf"].map(|k| c.get(k)), ["light", "Oslo", "on"]);
        } }
    }
    #[test]
    fn reset_goes_back_to_the_template() {
        let mut c = wears("linux");
        c.set("dock_size", "60");
        c.reset("dock");
        c.reset("look");
        assert!(c.linux() && c.get("dock_size") == "32" && c.get("material") == "clear");
        // Start and the panel on their own
        c.set("style", "clean");
        assert!(!c.linux());
        c.pick("design", "gnome");
        assert!(c.linux());
    }
    #[test]
    fn saves_and_brings_back() {
        let mut c = wears("linux");
        for (k, v) in [("dock_size", "60"), ("own_text", "calc.exe"), ("colors", "nord"), ("updates", "on")] { c.pick(k, v); }
        c.bar_order = vec!["tray".into()];
        assert!(!c.save_look("  ") && c.save_look(" Mine ") && c.own.len() == 1 && c.own_worn() == Some((0, false)));
        assert!(!["own_text", "updates", "look_guest", "weather_place"].iter().any(|k| c.own[0].options.contains_key(*k)));
        let mine = c.look_now("");
        // Looking through templates, then back, and forward again
        for id in ["gnome", "plasma", "next"] { c.pick("design", id); }
        assert!(c.own_worn().is_none() && c.get("own_text") == "calc.exe");
        c.look_back();
        assert!(c.look_now("") == mine);
        c.look_back();
        assert_eq!(c.get("design"), "next");
        // Something changed in a template: that is what comes back
        c.pick("dock_size", "24");
        c.pick("design", "gnome");
        c.look_back();
        assert_eq!((c.get("design"), c.get("dock_size")), ("next", "24"));
        c.wear_own(0);
        assert!(c.look_now("") == mine && c.own_worn() == Some((0, false)));
        c.pick("dock_size", "24");
        assert_eq!(c.own_worn(), Some((0, true)));
        assert!(c.save_look("mine") && c.own.len() == 1 && c.own[0].options["dock_size"] == "24", "the same name replaces it");
        // As it is read from the file, also with values that no longer exist
        c.own[0].options.extend([("corners".to_string(), "star".to_string()), ("gone".into(), "x".into())]);
        let mut c: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c.pick("design", "temple");
        c.wear_own(0);
        assert_eq!((c.get("dock_size"), c.get("corners")), ("24", "round"));
        c.own.truncate(1);
        for n in 0..40 { c.save_look(&format!("Look {n}")); }
        assert_eq!(c.own.len(), MOST);
    }
    /// A template brings its picture, and the one from before comes back
    #[test]
    fn wallpaper_comes_back() {
        let mut c = Config::default();
        for (k, v) in [("wall", "picked"), ("wall_auto", "on")] { c.set(k, v); }
        for id in ["temple", "xp", "kali"] { c.pick("design", id); assert_eq!((c.get("wall"), c.on("wall_auto")), ("template", false)); }
        assert!(c.save_look("Mine"));
        c.pick("design", "linux");
        assert_eq!((c.get("wall"), c.on("wall_auto"), &c.wall_before), ("picked", true, &None));
        // Also through one that is saved, and with Go back
        c.wear_own(0);
        assert_eq!(c.get("wall"), "template");
        c.pick("design", "linux");
        assert_eq!(c.get("wall"), "picked");
        c.pick("dock_size", "44");
        c.pick("design", "xp");
        c.look_back();
        assert_eq!((c.get("wall"), c.on("wall_auto"), c.get("dock_size")), ("picked", true, "44"));
        c.look_back();
        assert_eq!((c.get("wall"), c.get("design")), ("template", "xp"));
        c.pick("design", "linux");
        assert_eq!((c.get("wall"), c.on("wall_auto")), ("picked", true));
        // Chosen while a template is worn: stays
        c.pick("design", "xp");
        c.set("wall", "moon");
        c.pick("design", "linux");
        assert_eq!(c.get("wall"), "moon");
        // Nothing black if the template has no picture
        c.set("wall", "template");
        assert_eq!(c.wall_kind(), "own");
        c.set("design", "xp");
        assert_eq!(c.wall_kind(), "template");
        c.set("design", "linux");
        c.set("wall", "moon");
        // Switched off
        c.set("wall_template", "off");
        c.pick("design", "temple");
        assert_eq!(c.get("wall"), "moon");
    }
    /// Files from before 1.25: nothing may look different, whatever was worn
    #[test]
    fn old_templates_stay_as_they_were() {
        for (id, linux) in [("clean", false), ("gnome", true), ("retro", false), ("islands", true), ("linux", true)] {
            let old = serde_json::json!({ "options": { "design": id, "dock_size": "44", "bar_height": "34" } });
            let mut c: Config = serde_json::from_value(old).unwrap();
            c.mend();
            assert_eq!((c.linux(), c.get("dock_size"), c.get("bar_height"), c.get("frame"), c.get("wall")), (linux, "44", "34", "flat", "own"), "{id}");
            assert_eq!(c.own.len(), find(id).is_none() as usize, "{id}");
            let again = c.clone();
            c.mend();
            // One that was saved then, put on over something quite different
            let mut o = Config::default();
            o.pick("design", "temple");
            o.own = vec![Saved { name: "Old".into(), options: [("design", id), ("style", "template"), ("dock_size", "44"), ("wall", "own")].map(|(k, v)| (k.to_string(), v.to_string())).into(), ..Default::default() }];
            o.wear_own(0);
            assert_eq!((o.linux(), o.get("dock_size"), o.get("frame"), o.get("titles"), o.get("wall"), o.get("font")), (linux, "44", "flat", "off", "own", ""), "{id}");
            assert!(c.own == again.own && c.get("design") == again.get("design"), "only once");
        }
    }
}
