//! Every option of the shell in one table. The settings window is drawn from it, so an option cannot exist without its page.
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc};

pub enum Kind {
    Toggle,
    Choice(&'static [(&'static str, &'static str)]),
    /// From, to, step, unit.
    Range(i32, i32, i32, &'static str),
    Color,
}

pub struct Opt {
    pub page: &'static str,
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    pub normal: &'static str,
}

const fn o(page: &'static str, key: &'static str, title: &'static str, about: &'static str, kind: Kind, normal: &'static str) -> Opt {
    Opt { page, key, title, about, kind, normal }
}

use Kind::*;
pub const OPTIONS: &[Opt] = &[
    o("look", "design", "Template", "", Choice(&[("clean", "Clean"), ("linux", "Linux")]), "clean"),
    o("look", "theme", "Theme", "Follows Windows, or sets Windows as well", Choice(&[("system", "Windows"), ("dark", "Dark"), ("light", "Light")]), "dark"),
    o("look", "look_apps", "Apps and Windows follow the theme", "Light and dark in Settings, File Explorer and every app that listens", Toggle, "on"),
    o("look", "look_guest", "Windows' own parts as well", "File Explorer, right-click menus, quick settings and notifications. Runs a small library inside them", Toggle, "off"),
    o("look", "look_wallpaper", "Wallpaper follows the theme", "Light inverts the brightness of your picture. Dark brings the original back", Toggle, "on"),
    o("look", "accent", "Accent colour", "For active marks, switches and meters", Color, "FFFFFF"),
    o("look", "corners", "Corners", "", Choice(&[("round", "Round"), ("soft", "Soft"), ("square", "Square")]), "round"),
    o("look", "solid", "Background strength", "For the bar, the dock and the menus", Range(60, 100, 5, "%"), "100"),
    o("look", "motion", "Animations", "", Choice(&[("full", "Full"), ("quick", "Quick"), ("off", "Off")]), "full"),
    o("look", "borders", "Black window borders", "Also the title bars of terminals. Dark theme only", Toggle, "on"),
    o("bar", "bar", "Top bar", "Maximised windows stop below it", Toggle, "on"),
    o("bar", "bar_height", "Height", "", Range(28, 48, 2, " px"), "36"),
    o("bar", "bar_desks", "Desktop dots", "", Toggle, "on"),
    o("bar", "bar_title", "Title of the active window", "", Toggle, "off"),
    o("bar", "bar_media", "Now playing", "", Toggle, "on"),
    o("bar", "bar_moves", "Sound bars", "Move with the music, only while something plays", Toggle, "off"),
    o("bar", "bar_stats", "CPU, GPU and memory", "", Toggle, "on"),
    o("bar", "bar_tray", "Tray icons", "The app icons Windows shows next to the clock", Choice(&[("fold", "Behind an arrow"), ("show", "Always"), ("off", "Off")]), "fold"),
    o("bar", "bar_status", "Network, sound and battery", "", Toggle, "on"),
    o("bar", "mullvad", "Mullvad VPN", "Location, on and off, without opening Mullvad. Only if it is on this PC", Toggle, "on"),
    o("bar", "mullvad_city", "Name of the VPN location", "Off: only the lock", Toggle, "on"),
    o("bar", "clock24", "Clock", "", Choice(&[("system", "Windows"), ("24", "24 hours"), ("12", "12 hours")]), "system"),
    o("bar", "clock_date", "Date next to the clock", "", Toggle, "on"),
    o("dock", "dock", "Dock", "Off: the Windows taskbar stays", Toggle, "on"),
    o("dock", "dock_hide", "Hide", "", Choice(&[("auto", "When not in use"), ("cover", "When a window needs the space"), ("never", "Never")]), "auto"),
    o("dock", "dock_size", "Icon size", "", Range(24, 64, 4, " px"), "36"),
    o("dock", "dock_start", "Start button", "", Toggle, "on"),
    o("dock", "dock_running", "Show running apps that are not pinned", "", Toggle, "on"),
    o("dock", "dock_zoom", "Icons grow under the pointer", "Their neighbours grow a little too", Toggle, "on"),
    o("dock", "dock_color", "Marks in the app's colour", "Off: accent colour", Toggle, "on"),
    o("dock", "dock_sort", "Group similar apps", "For open apps that are not pinned: chat next to chat", Toggle, "on"),
    o("dock", "dock_labels", "Show names on hover", "", Toggle, "on"),
    o("dock", "dock_preview", "Show window previews on hover", "", Toggle, "on"),
    o("dock", "dock_float", "Distance from the edge", "At 0 the dock grows out of the edge of the screen", Range(0, 20, 2, " px"), "0"),
    o("launcher", "win_key", "Windows key opens", "", Choice(&[("ours", "AntiBloat"), ("windows", "Windows Start")]), "ours"),
    o("files", "files_dock", "Folder in the dock opens Files", "Off: it opens File Explorer", Toggle, "on"),
    o("files", "files_viewer", "Built-in viewer", "Opens pictures, videos and music here. Off: in the app Windows uses for them", Toggle, "on"),
    o("files", "notepad", "Built-in Notepad", "Opens text files and takes the place of Windows' Notepad. Files of your code editor stay with it", Toggle, "on"),
    o("files", "notepad_keep", "Notepad keeps tabs and unsaved text", "Next time everything is there again. Off: it asks about each unsaved file when you close it", Toggle, "on"),
    o("files", "files_view", "Default view", "Each folder remembers its own view and order", Choice(&[("list", "Details"), ("names", "List"), ("tiles", "Tiles"), ("small", "Small"), ("grid", "Medium"), ("large", "Large"), ("huge", "Extra large")]), "list"),
    o("files", "files_order", "Default order", "Downloads and Screenshots always begin with the newest", Choice(&[("name", "Name"), ("new", "Newest first")]), "name"),
    o("files", "files_ext", "File extensions", "Like .png in photo.png", Toggle, "on"),
    o("files", "files_hidden", "Hidden files", "", Toggle, "off"),
    o("files", "files_details", "Details pane", "Larger preview, size and date of the selected file", Toggle, "off"),
    o("launcher", "launcher_place", "Place", "", Choice(&[("middle", "Middle of the screen"), ("dock", "Above the dock")]), "middle"),
    o("launcher", "find_files", "Find files", "Searches your own folders. Uses Everything if it is running", Toggle, "on"),
    o("launcher", "start_sort", "Sort apps", "", Choice(&[("kind", "By category"), ("letter", "A to Z")]), "kind"),
    o("launcher", "start_all", "Show everything", "Also uninstallers, manuals and links. Search finds them anyway", Toggle, "off"),
    o("launcher", "find_settings", "Find Windows settings", "", Toggle, "on"),
    o("keys", "key_panel", "Quick panel", "", Choice(&[("alt_space", "Alt + Space"), ("win_a", "Win + A"), ("off", "Off")]), "alt_space"),
    o("keys", "key_find", "Find files", "Other programs no longer receive this shortcut", Choice(&[("ctrl_e", "Ctrl + E"), ("ctrl_shift_e", "Ctrl + Shift + E"), ("off", "Off")]), "off"),
    o("keys", "key_files", "Files", "", Choice(&[("smart", "Ctrl + T, except in browsers and editors"), ("always", "Ctrl + T everywhere"), ("off", "Off")]), "smart"),
    o("keys", "key_tasks", "Ctrl + Shift + Esc opens our Task Manager", "Off: the one of Windows", Toggle, "on"),
    o("keys", "key_desks", "Shift + arrows switch desktops", "In a text field with text they still select", Toggle, "off"),
    o("keys", "wheel_volume", "Scroll over the sound icon to change the volume", "", Toggle, "on"),
    o("keys", "desk_limit", "Desktops", "Extra desktops close, and their windows move over", Choice(&[("1", "One"), ("2", "Two"), ("4", "Four"), ("any", "Any")]), "any"),
    o("keys", "desk_label", "Desktop name after switching", "The \"Desktop 2\" label Windows shows at the bottom", Toggle, "off"),
    o("link", "music_show", "Visualizer", "Moves with the sound of your player on the page Music. A press on the cover gives it the whole page", Choice(&[("bars", "Bars"), ("wave", "Wave"), ("ring", "Ring"), ("off", "Off")]), "bars"),
    o("system", "autostart", "Start with Windows", "", Toggle, "off"),
    o("system", "history", "Count how long apps are used", "For App history in Task Manager. Stays on this PC, for 31 days", Toggle, "on"),
    o("system", "watch", "Tell me when Windows brings bloat back", "Checks once after each Windows update", Toggle, "on"),
];

/// What a template sets besides the look itself. Everything can be changed afterwards.
pub const TEMPLATES: &[(&str, &str, &str, &[(&str, &str)])] = &[
    ("clean", "Clean", "Large icons with names, all apps in one place, a quick panel under the clock.", &[("dock_size", "36"), ("dock_float", "0"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_moves", "off"), ("bar_height", "36"), ("dock_labels", "on"), ("desk_limit", "any")]),
    ("linux", "Linux", "A small dock at the edge, network and sound in the corner, Start in the middle and a panel with pages from the top.", &[("dock_size", "32"), ("dock_float", "0"), ("bar_tray", "off"), ("bar_status", "off"), ("bar_moves", "on"), ("bar_height", "36"), ("dock_labels", "on"), ("desk_limit", "2"), ("key_find", "ctrl_e"), ("key_desks", "on"), ("win_key", "ours"), ("key_panel", "alt_space")]),
];

pub fn option(key: &str) -> Option<&'static Opt> { OPTIONS.iter().find(|o| o.key == key) }

pub fn valid(o: &Opt, v: &str) -> bool {
    match o.kind {
        Toggle => v == "on" || v == "off",
        Choice(picks) => picks.iter().any(|p| p.0 == v),
        Range(from, to, ..) => v.parse::<i32>().is_ok_and(|n| (from..=to).contains(&n)),
        Color => v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit()),
    }
}

/// What the viewer keeps: its size as for Files, whether the strip and the details are shown, and how loud it is in percent.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Viewer { pub size: Option<(i32, i32, bool)>, pub strip: bool, pub info: bool, pub loud: Option<u32>, pub mute: bool }

/// What Notepad keeps: its size, how large its letters are, what the user has switched away from the usual (long lines are wrapped in text and not in code, numbers stand beside code), and how it searches.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Notepad { pub size: Option<(i32, i32, bool)>, pub letters: Option<u32>, pub text_long: bool, pub code_wraps: bool, pub numbers: Option<bool>, pub case: bool, pub whole: bool, pub pattern: bool }

/// What Task Manager keeps: size, page, milliseconds between two looks, over all windows, without the details at the side, each core by itself.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Tasks { pub size: Option<(i32, i32, bool)>, pub page: usize, pub pace: Option<u32>, pub top: bool, pub pane: bool, pub cores: bool }

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    options: BTreeMap<String, String>,
    /// Apps in the dock, by the id Windows knows them under. `None`: never set, so the pins of the Windows taskbar are taken over.
    pub pins: Option<Vec<String>>,
    /// Apps at the top of Start in the Linux template. `None`: not taken over from Windows yet.
    pub start: Option<Vec<String>>,
    /// Where the user has put an app: its id, and a kind of `sys::kinds` or "hidden".
    pub kinds: BTreeMap<String, String>,
    /// Tabs of Files over an update.
    pub tabs: Vec<String>,
    /// The window of Files when it was closed: width and height at 100 percent, and whether it was maximised.
    pub window: Option<(i32, i32, bool)>,
    /// The window for pictures, videos and music.
    pub viewer: Viewer,
    pub tasks: Tasks,
    pub notepad: Notepad,
    /// Port and key of the door that Spotify comes in by.
    pub spotify: Option<(u16, String)>,
    /// How folders are shown in Files where the user has changed it: view, order, direction.
    pub folders: BTreeMap<String, String>,
    /// Folders the user has put into the sidebar of Files.
    pub places: Vec<String>,
    /// Catalogue entries the user has locked. No level and no button changes them.
    pub locked: Vec<String>,
    /// What was started last from the launcher, the newest first.
    pub recent: Vec<String>,
    /// Places of Mullvad: put there by the user, and gone to last.
    pub vpn_pins: Vec<String>,
    pub vpn_last: Vec<String>,
    /// The Windows build the last look for returned bloat was made on.
    pub seen_build: String,
}

impl Config {
    pub fn get(&self, key: &str) -> &str {
        let o = option(key).unwrap_or_else(|| panic!("no option {key}"));
        self.options.get(key).map(String::as_str).filter(|v| valid(o, v)).unwrap_or(o.normal)
    }
    pub fn on(&self, key: &str) -> bool { self.get(key) == "on" }
    pub fn num(&self, key: &str) -> f32 { self.get(key).parse().unwrap_or(0.0) }
    pub fn linux(&self) -> bool { self.get("design") == "linux" }
    pub fn set(&mut self, key: &str, value: &str) {
        if key == "design" && let Some(t) = TEMPLATES.iter().find(|t| t.0 == value) { for (k, v) in t.3 { self.options.insert(k.to_string(), v.to_string()); } }
        if option(key).is_some_and(|o| valid(o, value)) { self.options.insert(key.into(), value.into()); }
    }
    /// A page as the template in use has it. The template itself stays.
    pub fn reset(&mut self, page: &str) {
        self.options.retain(|k, _| k == "design" || option(k).is_some_and(|o| o.page != page));
        let design = self.get("design").to_string();
        for (k, v) in TEMPLATES.iter().filter(|t| t.0 == design).flat_map(|t| t.3) { if option(k).is_some_and(|o| o.page == page) { self.options.insert(k.to_string(), v.to_string()); } }
    }

    /// A file that cannot be read is put aside, not overwritten: somebody may want to repair it.
    pub fn load() -> Config { Config::read().unwrap_or_default() }
    /// `None`: the file is there but cannot be read just now, so nobody may take the defaults for the user's settings.
    fn read() -> Option<Config> {
        for _ in 0..5 {
            match std::fs::read_to_string(file()) {
                Ok(text) => return Some(serde_json::from_str(&text).unwrap_or_else(|_| {
                    let _ = std::fs::rename(file(), file().with_extension("broken.json"));
                    Config::default()
                })),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Config::default()),
                // The other window is putting its new file there
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(15)),
            }
        }
        None
    }
    /// Written next to the old file first, so a power cut leaves one of the two whole.
    pub fn save(&self) -> std::io::Result<()> {
        let to = file();
        std::fs::create_dir_all(to.parent().unwrap())?;
        let new = to.with_extension("new");
        std::fs::write(&new, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(new, to)
    }
}

/// Nobody has started it here before.
pub fn first_time() -> bool { !file().exists() }
fn file() -> PathBuf { home().join("settings.json") }
pub fn home() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("AntiBloat") }

thread_local!(static NOW: RefCell<Rc<Config>> = RefCell::new(Rc::new(Config::load())));
pub fn cfg() -> Rc<Config> { NOW.with(|c| c.borrow().clone()) }
pub fn reload() { if !crate::DRY && let Some(n) = Config::read() { NOW.with(|c| *c.borrow_mut() = Rc::new(n)); } }
/// Changes the settings in memory and on disk. Begins with what is on disk: the desktop and the settings window are two programs, and both write there.
pub fn change(f: impl FnOnce(&mut Config)) {
    let old = if crate::DRY { (*cfg()).clone() } else { Config::read().unwrap_or_else(|| (*cfg()).clone()) };
    let mut new = old.clone();
    f(&mut new);
    if new != old && !crate::DRY && let Err(e) = new.save() { crate::log(&format!("settings not saved: {e}")); }
    NOW.with(|c| *c.borrow_mut() = Rc::new(new));
}

/// Changes a setting for one test, in memory only.
#[cfg(test)]
pub fn set_for_test(key: &str, value: &str) { let mut c = (*cfg()).clone(); c.set(key, value); NOW.with(|n| *n.borrow_mut() = Rc::new(c)); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_valid_and_keys_unique() {
        for (i, o) in OPTIONS.iter().enumerate() {
            assert!(valid(o, o.normal), "{}", o.key);
            assert!(OPTIONS[..i].iter().all(|p| p.key != o.key), "{}", o.key);
        }
    }
    #[test]
    fn templates_only_set_what_exists() {
        for t in TEMPLATES { for (k, v) in t.3 { assert!(option(k).is_some_and(|o| valid(o, v)), "{} {k}", t.0); } }
        let mut c = Config::default();
        c.set("design", "linux");
        c.set("dock_size", "60");
        c.reset("dock");
        c.reset("look");
        assert!(c.linux() && c.get("dock_size") == "32");
        c.set("design", "linux");
        assert!(c.linux() && c.num("dock_size") == 32.0);
        // The default of a new user is the first template, value for value
        for (k, v) in TEMPLATES[0].3 { assert_eq!(option(k).unwrap().normal, *v, "{k}"); }
    }
    #[test]
    fn nonsense_in_the_file_falls_back() {
        let c: Config = serde_json::from_str(r#"{"options":{"theme":"pink","bar_height":"9999"},"unknown":1}"#).unwrap();
        assert_eq!(c.get("theme"), "dark");
        assert_eq!(c.num("bar_height"), 36.0);
    }
}
