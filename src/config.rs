//! All shell options in one table. The settings window is generated from it.
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc};

pub enum Kind {
    Toggle,
    Choice(&'static [(&'static str, &'static str)]),
    /// From, to, step, unit
    Range(i32, i32, i32, &'static str),
    Color,
    /// Free text: placeholder and maximum length
    Words(&'static str, usize),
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
const CORNER: &[(&str, &str)] = &[("off", "Nothing"), ("overview", "Overview"), ("desktop", "Desktop"), ("start", "Start"), ("panel", "Panel"), ("lock", "Lock")];
pub const OPTIONS: &[Opt] = &[
    o("look", "design", "Template", "", Choice(&[("clean", "Clean"), ("linux", "Linux"), ("islands", "Islands"), ("classic", "Classic"), ("bare", "Bare")]), "clean"),
    o("look", "theme", "Theme", "Follows Windows, or sets Windows as well", Choice(&[("system", "Windows"), ("dark", "Dark"), ("light", "Light"), ("time", "By time")]), "dark"),
    o("look", "light_from", "Light from", "With \"By time\"", Range(0, 23, 1, ":00"), "7"),
    o("look", "light_to", "Dark from", "With \"By time\"", Range(0, 23, 1, ":00"), "19"),
    o("look", "colors", "Colours", "", Choice(&[("plain", "Black and white"), ("midnight", "Midnight"), ("forest", "Forest"), ("ember", "Ember"), ("rose", "Rose"), ("sand", "Sand"), ("phosphor", "Phosphor"), ("catppuccin", "Catppuccin"), ("nord", "Nord"), ("gruvbox", "Gruvbox"), ("everforest", "Everforest"), ("rosepine", "Ros\u{E9} Pine"), ("tokyo", "Tokyo Night")]), "plain"),
    o("look", "colors_from", "Colours come from", "The strongest colour of your wallpaper or of the song's cover", Choice(&[("theme", "Theme"), ("wallpaper", "Wallpaper"), ("song", "Song")]), "theme"),
    o("look", "look_apps", "Apps and Windows follow the theme", "Light and dark in Settings, File Explorer and every app that listens", Toggle, "on"),
    o("look", "look_consoles", "Terminals follow the theme", "Command Prompt and PowerShell are white with black text in the light theme, open windows too", Toggle, "on"),
    o("look", "look_guest", "Windows' own parts as well", "File Explorer, right-click menus, quick settings and notifications. Runs a small library inside them", Toggle, "off"),
    o("look", "look_wallpaper", "Wallpaper follows the theme", "Light inverts the brightness of your picture. Dark brings the original back", Toggle, "on"),
    o("look", "accent", "Accent colour", "Your own colour instead of the one of the theme", Color, "FFFFFF"),
    o("look", "color_all", "Colour everywhere", "Themes and colours also reach backgrounds, lines and text. Off: black stays black, only marks and switches change", Toggle, "on"),
    o("look", "corners", "Corners", "", Choice(&[("round", "Round"), ("soft", "Soft"), ("square", "Square")]), "round"),
    o("look", "material", "Material", "What the bar, the dock, Start and menus are made of", Choice(&[("solid", "Solid"), ("frost", "Frost"), ("clear", "Clear"), ("paper", "Paper")]), "solid"),
    o("look", "solid", "Background strength", "For the bar, the dock and the menus", Range(60, 100, 5, "%"), "100"),
    o("look", "font", "Font", "Only those this PC has", Choice(&[("", "Windows"), ("Segoe UI", "Segoe UI"), ("Aptos", "Aptos"), ("Inter", "Inter"), ("Bahnschrift", "Bahnschrift"), ("Cascadia Code", "Cascadia"), ("Georgia", "Georgia")]), ""),
    o("look", "icon_style", "App icons", "In the dock, in Start and in the bar", Choice(&[("own", "Original"), ("one", "One colour"), ("tile", "On tiles")]), "own"),
    o("look", "screen_corners", "Round corners of the screen", "Small black corners, gone in full screen", Range(0, 24, 2, " px"), "0"),
    o("look", "density", "Density", "Space between the lines of menus, lists and Files", Choice(&[("compact", "Compact"), ("normal", "Normal"), ("roomy", "Roomy")]), "compact"),
    o("look", "motion", "Animations", "", Choice(&[("full", "Full"), ("quick", "Quick"), ("off", "Off")]), "full"),
    o("look", "borders", "Black window borders", "Also the title bars of terminals. Dark theme only", Toggle, "on"),
    o("wall", "wall_auto", "Let AntiBloat choose your wallpaper", "All black in the dark theme, all white in the light one", Toggle, "off"),
    o("wall", "wall_every", "Another one", "", Choice(&[("stay", "When I ask"), ("15", "15 min"), ("60", "1 hour"), ("180", "3 hours"), ("day", "1 day"), ("start", "At each start")]), "180"),
    o("wall", "wall_tone", "How strict", "", Choice(&[("all", "All black or white"), ("dark", "Dark or light"), ("any", "Any colour")]), "all"),
    o("wall", "wall_each", "A different one on each screen", "", Toggle, "off"),
    o("wall", "wall_web", "Pictures from wallhaven.cc", "It learns what you search for and your address, as every website does. Off: only painted ones", Toggle, "on"),
    o("wall", "wall_k_anime", "Anime", "", Toggle, "on"),
    o("wall", "wall_k_nature", "Nature", "", Toggle, "on"),
    o("wall", "wall_k_space", "Space", "", Toggle, "on"),
    o("wall", "wall_k_city", "Cities", "", Toggle, "on"),
    o("wall", "wall_k_minimal", "Minimal", "", Toggle, "on"),
    o("wall", "wall_k_art", "Art", "", Toggle, "on"),
    o("wall", "wall_k_animals", "Animals", "", Toggle, "on"),
    o("wall", "wall_k_places", "Anime places", "", Toggle, "on"),
    o("wall", "wall_k_cyber", "Cyberpunk", "", Toggle, "on"),
    o("wall", "wall_k_scifi", "Science fiction", "", Toggle, "on"),
    o("wall", "wall_k_fantasy", "Fantasy", "", Toggle, "on"),
    o("wall", "wall_k_japan", "Japan", "", Toggle, "on"),
    o("wall", "wall_k_sea", "Sea", "", Toggle, "on"),
    o("wall", "wall_k_flowers", "Flowers", "", Toggle, "on"),
    o("wall", "wall_k_abstract", "Abstract", "", Toggle, "on"),
    o("wall", "wall_k_mono", "Black and white", "", Toggle, "on"),
    o("wall", "wall_k_cars", "Cars and bikes", "", Toggle, "off"),
    o("wall", "wall_k_games", "Games", "", Toggle, "off"),
    o("wall", "wall_k_drawn", "Painted by AntiBloat", "", Toggle, "on"),
    o("wall", "wall_k_liked", "Favourites", "", Toggle, "off"),
    o("wall", "wall_k_engine", "Wallpaper Engine", "", Toggle, "off"),
    o("wall", "wall_words", "Your own search", "Also takes pictures for these words, for example: samurai, or the name of a series", Words("Words in English", 60), ""),
    o("wall", "wall_live", "Animated", "Moves only while you can see the desktop. Stands still behind full windows, in games, when locked and on battery", Toggle, "off"),
    o("wall", "wall_live_rate", "Smoothness", "Calm needs about half as much", Choice(&[("calm", "Calm"), ("normal", "Normal"), ("smooth", "Smooth")]), "normal"),
    o("wall", "wall_live_battery", "Also on battery", "", Toggle, "off"),
    o("wall", "wall_fx", "Effect on pictures", "To match: rain where it rains, petals under cherry trees, stars at night", Choice(&[("match", "To match"), ("off", "None"), ("dust", "Dust"), ("rain", "Rain"), ("snow", "Snow"), ("petals", "Petals"), ("embers", "Embers"), ("stars", "Stars"), ("glow", "Fireflies"), ("water", "Water"), ("flow", "Flowing"), ("fog", "Mist"), ("neon", "Neon and rain"), ("light", "Passing light")]), "match"),
    o("wall", "wall_depth", "Depth", "The front moves a little more than the back when you move the pointer", Toggle, "on"),
    o("wall", "wall_film", "A video, or a folder of them", "Plays instead of a picture while Animated is on, without sound. A folder shows another one every hour", Words("C:\\Users\\...\\Videos\\rain.mp4", 260), ""),
    o("wall", "wall", "Wallpaper", "", Choice(&[("own", "Yours"), ("picked", "Chosen in the gallery"), ("hole", "Black hole"), ("planet", "Planet"), ("saturn", "Rings"), ("moon", "Moon"), ("chrome", "Liquid metal"), ("silk", "Silk"), ("peaks", "Mountains"), ("dunes", "Dunes"), ("smoke", "Smoke"), ("waves", "Particles"), ("lines", "Ridges")]), "own"),
    o("desk", "w_clock", "Clock on the wallpaper", "Below all windows. Clicks go through it", Choice(&[("off", "Off"), ("large", "Large"), ("stack", "Stacked"), ("words", "In words"), ("line", "One line"), ("hands", "With hands")]), "off"),
    o("desk", "w_song", "The song that plays", "", Toggle, "off"),
    o("desk", "w_month", "This month", "", Toggle, "off"),
    o("desk", "w_load", "Processor, memory and graphics", "Also needs them in the top bar", Toggle, "off"),
    o("desk", "w_words", "The words of the song", "Large, following along. Needs Spicetify, see Music", Toggle, "off"),
    o("desk", "w_weather", "The weather", "Needs a place, see Top bar", Toggle, "off"),
    o("desk", "w_note", "Your last quick note", "", Toggle, "off"),
    o("desk", "w_photo", "A photo, or a folder of them", "A folder shows another one every ten minutes. Files has a line for it in its menu", Words("C:\\Users\\...\\Pictures", 260), ""),
    o("desk", "w_count", "Days until", "A name and a day, such as Holiday, 21 jun", Words("Holiday, 21 jun", 60), ""),
    o("desk", "desk_icons", "Hide the icons of the desktop", "The switch Windows has for it. They come back when AntiBloat closes", Toggle, "off"),
    o("desk", "wall_sound", "The sound along the lower edge", "Moves with the music, only while the desktop can be seen", Choice(&[("off", "Off"), ("bars", "Bars"), ("soft", "Soft")]), "off"),
    o("desk", "w_size", "Size", "Of everything on the wallpaper", Range(50, 200, 10, "%"), "100"),
    o("bar", "bar", "Top bar", "Maximised windows stop below it", Toggle, "on"),
    o("bar", "bar_edge", "Place", "", Choice(&[("top", "Top"), ("bottom", "Bottom")]), "top"),
    o("bar", "bar_shape", "Shape", "In pieces, the space between them belongs to the window behind", Choice(&[("whole", "Whole"), ("pieces", "Pieces")]), "whole"),
    o("bar", "bar_hide", "Hide", "Comes when the pointer touches the edge of the screen", Choice(&[("never", "Never"), ("auto", "When not in use")]), "never"),
    o("bar", "bar_windows", "Apps in the bar", "Start, pinned apps and open windows. Then you need no dock", Choice(&[("off", "Off"), ("icons", "Icons"), ("names", "With names")]), "off"),
    o("bar", "bar_height", "Height", "", Range(28, 48, 2, " px"), "36"),
    o("bar", "bar_desks", "Desktop dots", "", Toggle, "on"),
    o("bar", "bar_title", "Title of the active window", "", Toggle, "off"),
    o("bar", "bar_media", "Now playing", "", Toggle, "on"),
    o("bar", "live", "Live spot", "The middle of the bar shows timers and what has just happened", Toggle, "on"),
    o("bar", "live_volume", "Volume in the live spot", "Instead of the box Windows shows when you press the volume keys", Toggle, "off"),
    o("bar", "live_privacy", "Who uses microphone and camera", "An orange dot for the microphone, a green one for the camera. Press it to see who", Toggle, "off"),
    o("bar", "live_devices", "Drives that are plugged in", "With a press they open in Files", Toggle, "off"),
    o("bar", "shelf", "Shelf", "Drop files on the bar and drag them on from there later. They stay where they are", Toggle, "off"),
    o("bar", "bar_moves", "Sound bars", "Move with the music, only while something plays", Toggle, "off"),
    o("bar", "bar_lyrics", "Words of the song", "Take the place of the title, in time with the music. Needs Spicetify, see Music", Toggle, "off"),
    o("bar", "live_jobs", "Copying in the live spot", "How far Files is with copying, moving and deleting", Toggle, "off"),
    o("bar", "weather", "Weather", "Asks open-meteo.com once an hour, without an account. It learns the place you type and nothing else", Toggle, "off"),
    o("bar", "weather_place", "Place for the weather", "Windows is not asked where you are", Words("Name of a town", 60), ""),
    o("bar", "weather_unit", "Degrees", "", Choice(&[("c", "Celsius"), ("f", "Fahrenheit")]), "c"),
    o("bar", "own_text", "Your own text", "A command that runs with your rights. Its first line stands in the bar", Words("powershell -NoProfile -File C:\\my.ps1", 300), ""),
    o("bar", "own_every", "Runs every", "For your own text", Range(5, 300, 5, " s"), "30"),
    o("bar", "bar_stats", "CPU, GPU and memory", "", Toggle, "on"),
    o("bar", "bar_tray", "Tray icons", "The app icons Windows shows next to the clock", Choice(&[("fold", "Behind an arrow"), ("show", "Always"), ("off", "Off")]), "fold"),
    o("bar", "bar_status", "Network, sound and battery", "", Toggle, "on"),
    o("bar", "clock24", "Clock", "", Choice(&[("system", "Windows"), ("24", "24 hours"), ("12", "12 hours")]), "system"),
    o("bar", "clock_date", "Date next to the clock", "", Toggle, "on"),
    o("dock", "dock", "Dock", "Without it and without apps in the bar, the Windows taskbar stays", Toggle, "on"),
    o("dock", "dock_edge", "Place", "", Choice(&[("bottom", "Bottom"), ("left", "Left"), ("right", "Right")]), "bottom"),
    o("dock", "dock_align", "Begins", "", Choice(&[("middle", "In the middle"), ("start", "At the corner")]), "middle"),
    o("dock", "dock_hide", "Hide", "", Choice(&[("auto", "When not in use"), ("cover", "When a window needs the space"), ("never", "Never")]), "auto"),
    o("dock", "dock_size", "Icon size", "", Range(24, 64, 4, " px"), "36"),
    o("dock", "dock_start", "Start button", "", Toggle, "on"),
    o("dock", "dock_running", "Show running apps that are not pinned", "", Toggle, "on"),
    o("dock", "dock_zoom", "Icons grow under the pointer", "Their neighbours grow a little too", Toggle, "on"),
    o("dock", "dock_color", "Marks in the app's colour", "Off: accent colour", Toggle, "on"),
    o("dock", "dock_sort", "Group similar apps", "For open apps that are not pinned: chat next to chat", Toggle, "on"),
    o("dock", "dock_wheel", "Wheel over an icon changes the volume of that app", "", Toggle, "off"),
    o("dock", "dock_bin", "Recycle Bin at the end", "Opens in Files. Drop files on it to delete them", Toggle, "off"),
    o("dock", "dock_count", "Numbers on icons", "New messages, where a program writes them into its title, as in (3) Chat", Toggle, "off"),
    o("dock", "dock_drop", "Drop files on an icon", "They open with that app. On a folder they are copied into it", Toggle, "off"),
    o("dock", "dock_screens", "On which screens", "", Choice(&[("main", "The main one"), ("all", "All")]), "main"),
    o("dock", "dock_own", "Only the windows of its screen", "With a dock on all screens", Toggle, "off"),
    o("dock", "dock_labels", "Show names on hover", "", Toggle, "on"),
    o("dock", "dock_preview", "Show window previews on hover", "", Toggle, "on"),
    o("dock", "dock_corner", "Network and sound in the corner", "Beside the dock, with the app icons behind an arrow. Not in the Clean and Classic templates", Toggle, "on"),
    o("dock", "dock_float", "Distance from the edge", "At 0 the dock grows out of the edge of the screen", Range(0, 20, 2, " px"), "0"),
    o("vpn", "mullvad", "Mullvad in the panel and in Start", "In Start type vpn and a city", Toggle, "on"),
    o("vpn", "mullvad_bar", "Also in the bar", "A lock that opens the list of places", Toggle, "off"),
    o("vpn", "mullvad_city", "Name of the place beside the lock", "", Toggle, "on"),
    o("launcher", "win_key", "Windows key opens", "", Choice(&[("ours", "AntiBloat"), ("windows", "Windows Start")]), "ours"),
    o("windows", "key_overview", "Overview", "All open windows at a glance, live. Type to filter", Choice(&[("off", "Off"), ("win_tab", "Win + Tab"), ("ctrl_alt_space", "Ctrl + Alt + Space")]), "off"),
    o("windows", "alt_tab", "Alt + Tab shows ours", "Large live pictures. W closes a window. Over programs that run as administrator the one of Windows comes", Toggle, "off"),
    o("windows", "zones", "Places for windows", "Hold Shift while you drag a window, and let go over one of them", Choice(&[("off", "Off"), ("two", "Halves"), ("three", "Thirds"), ("four", "Quarters"), ("wide", "Wide middle"), ("main", "One large")]), "off"),
    o("windows", "apps_here", "Apps open where you are", "On Desktop 2 a browser gets a new window there, and an app with one window comes over. The same with several screens", Toggle, "on"),
    o("windows", "arrange_auto", "Windows find their place again", "When a screen comes back, each window goes where it stood with these screens", Toggle, "off"),
    o("windows", "corner_tl", "Upper left corner", "When the pointer rests there", Choice(CORNER), "off"),
    o("windows", "corner_tr", "Upper right corner", "", Choice(CORNER), "off"),
    o("windows", "corner_bl", "Lower left corner", "", Choice(CORNER), "off"),
    o("windows", "corner_br", "Lower right corner", "", Choice(CORNER), "off"),
    o("windows", "power_page", "Power as a page", "Five large signs over the dimmed desktop instead of the menu", Toggle, "off"),
    o("files", "files_dock", "Folder in the dock opens Files", "Off: it opens File Explorer", Toggle, "on"),
    o("files", "files_viewer", "Built-in viewer", "Opens pictures, videos and music here. Off: in the app Windows uses for them", Toggle, "on"),
    o("files", "notepad", "Built-in Notepad", "Opens text files and takes the place of Windows' Notepad. Files of your code editor stay with it", Toggle, "on"),
    o("files", "notepad_keep", "Notepad keeps tabs and unsaved text", "Next time everything is there again. Off: it asks about each unsaved file when you close it", Toggle, "on"),
    o("files", "files_view", "Default view", "Each folder remembers its own view and order", Choice(&[("list", "Details"), ("names", "List"), ("tiles", "Tiles"), ("small", "Small"), ("grid", "Medium"), ("large", "Large"), ("huge", "Extra large")]), "list"),
    o("files", "files_order", "Default order", "Downloads and Screenshots always begin with the newest", Choice(&[("name", "Name"), ("new", "Newest first")]), "name"),
    o("files", "files_ext", "File extensions", "Like .png in photo.png", Toggle, "on"),
    o("files", "files_hidden", "Hidden files", "", Toggle, "off"),
    o("files", "files_peek", "Space shows a file", "A picture, a text or what is in a folder, without opening it", Toggle, "on"),
    o("files", "files_colors", "Colours for folders", "In the menu of a folder. File Explorer shows them as well", Toggle, "off"),
    o("files", "files_details", "Details pane", "Larger preview, size and date of the selected file", Toggle, "off"),
    o("launcher", "launcher_place", "Place", "", Choice(&[("middle", "Middle of the screen"), ("dock", "Above the dock")]), "middle"),
    o("launcher", "find_files", "Find files", "Searches your own folders. Uses Everything if it is running", Toggle, "on"),
    o("launcher", "find_sums", "Calculate", "15% of 80, 5 ft in cm, 14:30 + 95 min, days until 24 dec", Toggle, "on"),
    o("launcher", "find_commands", "Switches and commands", "Every switch of AntiBloat, lock, mute, timers such as 10 min, and vpn sweden", Toggle, "on"),
    o("launcher", "find_windows", "Open windows", "By their title", Toggle, "on"),
    o("launcher", "find_web", "Search the web", "The last line of the results. Nothing is sent before you choose it", Toggle, "on"),
    o("launcher", "web_search", "With", "", Choice(&[("google", "Google"), ("ddg", "DuckDuckGo"), ("bing", "Bing"), ("brave", "Brave")]), "google"),
    o("launcher", "find_learn", "Learn what I choose", "What you chose for the same letters comes first. Stays on this PC", Toggle, "on"),
    o("launcher", "snippets", "Snippets", "Texts you need again. Type snip in Start", Toggle, "on"),
    o("launcher", "clips", "Clipboard history", "Type clip in Start. In memory only. What password managers copy is never kept", Toggle, "off"),
    o("launcher", "clips_keep", "Keep pinned texts over a restart", "Locked with your Windows sign-in", Toggle, "off"),
    o("launcher", "start_sort", "Sort apps", "", Choice(&[("kind", "By category"), ("letter", "A to Z")]), "kind"),
    o("launcher", "start_all", "Show everything", "Also uninstallers, manuals and links. Search finds them anyway", Toggle, "off"),
    o("launcher", "find_settings", "Find Windows settings", "", Toggle, "on"),
    o("keys", "key_panel", "Quick panel", "", Choice(&[("alt_space", "Alt + Space"), ("win_a", "Win + A"), ("off", "Off")]), "alt_space"),
    o("keys", "key_find", "Find files", "Other programs no longer receive this shortcut", Choice(&[("ctrl_e", "Ctrl + E"), ("ctrl_shift_e", "Ctrl + Shift + E"), ("off", "Off")]), "off"),
    o("keys", "key_print", "Print takes our picture of the screen", "An area, a window, the whole screen or freehand. Off: the tool of Windows", Toggle, "off"),
    o("keys", "key_snip", "Win + Shift + S takes our picture of the screen", "Only without the Snipping Tool. Windows alone copies the picture and does not save it", Toggle, "on"),
    o("keys", "shot_save", "Pictures of the screen are saved at once", "Under Pictures, Screenshots, and they are in the clipboard. Off: only in the clipboard", Toggle, "on"),
    o("keys", "film_sound", "Films of the screen have sound", "What the PC plays. The microphone is never on them", Toggle, "off"),
    o("keys", "key_clips", "Clipboard history", "Needs the clipboard history of Start", Choice(&[("off", "Off"), ("win_v", "Win + V"), ("ctrl_alt_v", "Ctrl + Alt + V")]), "off"),
    o("keys", "key_note", "Quick note", "A small sheet below the bar. Also in Start: note, and what you want to keep", Choice(&[("off", "Off"), ("ctrl_alt_n", "Ctrl + Alt + N"), ("win_n", "Win + N")]), "off"),
    o("keys", "key_files", "Files", "", Choice(&[("smart", "Ctrl + T, except in browsers and editors"), ("always", "Ctrl + T everywhere"), ("off", "Off")]), "smart"),
    o("keys", "key_tasks", "Ctrl + Shift + Esc opens our Task Manager", "Off: the one of Windows", Toggle, "on"),
    o("keys", "key_desks", "Shift + arrows switch desktops", "In a text field with text they still select", Toggle, "off"),
    o("keys", "wheel_volume", "Scroll over the sound icon to change the volume", "", Toggle, "on"),
    o("keys", "desk_limit", "Desktops", "Extra desktops close, and their windows move over", Choice(&[("1", "One"), ("2", "Two"), ("4", "Four"), ("any", "Any")]), "any"),
    o("keys", "desk_label", "Desktop name after switching", "The \"Desktop 2\" label Windows shows at the bottom", Toggle, "off"),
    o("link", "spice_updates", "Tell me about new versions of Spicetify", "Asks api.github.com once a day. You decide when, because Spotify restarts for it", Toggle, "off"),
    o("link", "music_show", "Visualizer", "Moves with the sound of your player on the page Music. A press on the cover gives it the whole page", Choice(&[("bars", "Bars"), ("wave", "Wave"), ("ring", "Ring"), ("off", "Off")]), "bars"),
    o("system", "autostart", "Start with Windows", "", Toggle, "off"),
    o("system", "updates", "Tell me about new versions", "Asks api.github.com once a day and sends nothing about you. You decide whether to install", Toggle, "off"),
    o("system", "history", "Count how long apps are used", "For App history in Task Manager. Stays on this PC, for 31 days", Toggle, "on"),
    o("system", "watch_start", "Tell me when a program enters itself into autostart", "In the live spot, with a switch to turn it off again", Toggle, "off"),
    o("system", "meter", "Small meter that stays on top", "Processor, graphics card, memory and temperature, also over games in a window. Drag it where you like", Toggle, "off"),
    o("system", "watch", "Tell me when Windows brings bloat back", "Checks once after each Windows update", Toggle, "on"),
];

/// What a template sets on top of the look
pub const TEMPLATES: &[(&str, &str, &str, &[(&str, &str)])] = &[
    ("clean", "Clean", "Large icons with names, all apps in one place, a quick panel under the clock.", &[("dock_size", "36"), ("dock_float", "0"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_moves", "off"), ("bar_height", "36"), ("dock_labels", "on"), ("desk_limit", "any"), ("bar", "on"), ("bar_shape", "whole"), ("bar_edge", "top"), ("bar_hide", "never"), ("bar_windows", "off"), ("bar_desks", "on"), ("dock", "on"), ("dock_hide", "auto"), ("dock_corner", "on"), ("launcher_place", "middle")]),
    ("linux", "Linux", "A small dock at the edge, network and sound in the corner, Start in the middle and a panel with pages from the top.", &[("dock_size", "32"), ("dock_float", "0"), ("bar_tray", "off"), ("bar_status", "off"), ("bar_moves", "on"), ("bar_height", "36"), ("dock_labels", "on"), ("desk_limit", "2"), ("key_find", "ctrl_e"), ("key_desks", "on"), ("win_key", "ours"), ("key_panel", "alt_space"), ("bar", "on"), ("bar_shape", "whole"), ("bar_edge", "top"), ("bar_hide", "never"), ("bar_windows", "off"), ("bar_desks", "on"), ("dock", "on"), ("dock_hide", "auto"), ("dock_corner", "on"), ("launcher_place", "middle")]),
    ("islands", "Islands", "The bar in three pieces that float over the wallpaper, and a dock that floats with them.", &[("dock_size", "36"), ("dock_float", "8"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_moves", "on"), ("bar_height", "42"), ("dock_labels", "on"), ("bar", "on"), ("bar_shape", "pieces"), ("bar_edge", "top"), ("bar_hide", "never"), ("bar_windows", "off"), ("bar_desks", "on"), ("dock", "on"), ("dock_hide", "auto"), ("dock_corner", "off"), ("launcher_place", "middle")]),
    ("classic", "Classic", "One bar at the bottom with Start, your apps and open windows with their names, and the clock.", &[("dock_size", "36"), ("dock_float", "0"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_moves", "off"), ("bar_height", "44"), ("dock_labels", "on"), ("bar", "on"), ("bar_shape", "whole"), ("bar_edge", "bottom"), ("bar_hide", "never"), ("bar_windows", "names"), ("bar_desks", "off"), ("dock", "off"), ("dock_hide", "auto"), ("dock_corner", "off"), ("launcher_place", "dock")]),
    ("bare", "Bare", "Nothing on the screen. Touch the upper edge for the bar and the lower one for the dock.", &[("dock_size", "32"), ("dock_float", "0"), ("bar_tray", "fold"), ("bar_status", "on"), ("bar_moves", "on"), ("bar_height", "36"), ("dock_labels", "on"), ("bar", "on"), ("bar_shape", "whole"), ("bar_edge", "top"), ("bar_hide", "auto"), ("bar_windows", "off"), ("bar_desks", "on"), ("dock", "on"), ("dock_hide", "auto"), ("dock_corner", "off"), ("launcher_place", "middle")]),
];

/// Right side of the bar, from the edge inwards
pub const BAR_PARTS: [(&str, &str); 11] = [("clock", "Clock"), ("awake", "Awake"), ("shelf", "Shelf"), ("uses", "Microphone"), ("status", "Network, sound"), ("vpn", "VPN"), ("weather", "Weather"), ("own", "Own text"), ("shield", "Returned bloat"), ("stats", "Load"), ("tray", "Tray")];
pub fn option(key: &str) -> Option<&'static Opt> { OPTIONS.iter().find(|o| o.key == key) }

pub fn valid(o: &Opt, v: &str) -> bool {
    match o.kind {
        Toggle => v == "on" || v == "off",
        Choice(picks) => picks.iter().any(|p| p.0 == v),
        Range(from, to, ..) => v.parse::<i32>().is_ok_and(|n| (from..=to).contains(&n)),
        Color => v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit()),
        Words(_, most) => v.chars().count() <= most && !v.chars().any(char::is_control),
    }
}

/// One Windows update: build before and after, date, entries it brought back
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Update { pub build: String, pub before: u32, pub at: String, pub returned: Vec<String> }
/// Saved viewer state: size, strip, details, volume
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Viewer { pub size: Option<(i32, i32, bool)>, pub strip: bool, pub info: bool, pub loud: Option<u32>, pub mute: bool }

/// Saved Notepad state. The flags are only set where the user changed the default.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Notepad { pub size: Option<(i32, i32, bool)>, pub letters: Option<u32>, pub text_long: bool, pub code_wraps: bool, pub numbers: Option<bool>, pub case: bool, pub whole: bool, pub pattern: bool, pub map: bool, /** Empty: default font. Second: ligatures off. */ pub font: String, pub plain: bool, pub folder: Option<String>, pub side: bool }

/// Saved Task Manager state
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Tasks { pub size: Option<(i32, i32, bool)>, pub page: usize, pub pace: Option<u32>, pub top: bool, pub pane: bool, pub cores: bool }

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    options: BTreeMap<String, String>,
    /// Pinned apps by AppUserModelID. `None`: never set, take over the taskbar pins.
    pub pins: Option<Vec<String>>,
    /// Same for the top of Start in the Linux template
    pub start: Option<Vec<String>>,
    /// App id -> kind from `sys::kinds`, or "hidden"
    pub kinds: BTreeMap<String, String>,
    /// Open tabs, kept while an update restarts Files
    pub tabs: Vec<String>,
    /// Width and height at 100 %, maximised
    pub window: Option<(i32, i32, bool)>,
    pub viewer: Viewer,
    pub tasks: Tasks,
    pub notepad: Notepad,
    /// Port and key for the Spotify extension
    pub spotify: Option<(u16, String)>,
    pub folders: BTreeMap<String, String>,
    pub places: Vec<String>,
    /// Locked catalogue entries. No level or button changes them.
    pub locked: Vec<String>,
    pub recent: Vec<String>,
    /// Version whose news were read, and the one that was announced in the bar
    pub seen_news: String,
    pub told_news: String,
    /// Window positions per set of screens
    pub arranged: BTreeMap<String, Vec<crate::shell::arrange::Spot>>,
    pub spots: crate::shell::widgets::Spots,
    /// Empty: default order
    pub bar_order: Vec<String>,
    /// Empty: default tiles
    pub quick: Vec<String>,
    /// Scenes, the active one with the state before it, and rules per program
    pub scenes: Vec<crate::shell::scenes::Scene>,
    pub scene_now: Option<(crate::shell::scenes::Scene, crate::shell::scenes::Scene)>,
    pub rules: Vec<crate::shell::scenes::Rule>,
    /// Day of the last "keep AntiBloat?" question
    pub asked_keep: String,
    /// Column widths in Files: size, type, date
    pub columns: Option<[u32; 3]>,
    /// Results of Windows updates, newest last, and programs still to install
    pub updates_seen: Vec<Update>,
    pub fetch_left: Vec<String>,
    pub emoji: Vec<String>,
    /// Start: what was typed and what was picked for it
    pub picks: BTreeMap<String, String>,
    pub wall_seed: u32,
    pub wall_tint: Option<u32>,
    /// Mullvad: pinned and recent places
    pub vpn_pins: Vec<String>,
    pub vpn_last: Vec<String>,
    /// Windows build of the last check for returned bloat
    pub seen_build: String,
}

impl Config {
    pub fn get(&self, key: &str) -> &str {
        let o = option(key).unwrap_or_else(|| panic!("no option {key}"));
        self.options.get(key).map(String::as_str).filter(|v| valid(o, v)).unwrap_or(o.normal)
    }
    pub fn chosen(&self, key: &str) -> bool { self.options.contains_key(key) }
    pub fn on(&self, key: &str) -> bool { self.get(key) == "on" }
    pub fn num(&self, key: &str) -> f32 { self.get(key).parse().unwrap_or(0.0) }
    pub fn linux(&self) -> bool { matches!(self.get("design"), "linux" | "islands" | "bare") }
    pub fn set(&mut self, key: &str, value: &str) {
        if key == "design" && let Some(t) = TEMPLATES.iter().find(|t| t.0 == value) { for (k, v) in t.3 { self.options.insert(k.to_string(), v.to_string()); } }
        if option(key).is_some_and(|o| valid(o, value)) { self.options.insert(key.into(), value.into()); }
    }
    /// A choice made by hand. What was pressed last decides the colours, or a press would seem to do nothing.
    pub fn pick(&mut self, key: &str, value: &str) {
        self.set(key, value);
        if key == "colors" { self.set("accent", "FFFFFF"); }
        if matches!(key, "colors" | "accent") { self.set("colors_from", "theme"); }
    }
    fn low(&self) -> bool { self.on("bar") && self.get("bar_edge") == "bottom" }
    /// What stands at the lower edge besides the bar
    fn below(&self) -> Option<&'static str> { if self.on("dock") { (self.get("dock_edge") == "bottom").then_some("dock") } else { (self.get("bar_windows") == "off").then_some("taskbar") } }
    /// Why `key` cannot become `value`: the bar would lie on the dock or on the taskbar of Windows, and nobody could reach what is under it
    pub fn clash(&self, key: &str, value: &str) -> Option<&'static str> {
        let mut new = self.clone();
        new.pick(key, value);
        let what = new.below().filter(|_| new.low() && !(self.low() && self.below().is_some()))?;
        Some(match (key, what) {
            ("bar_edge" | "bar", "dock") => "Your dock is there already. Move the dock to the left or right first: Dock, Place",
            ("bar_edge" | "bar", _) => "The taskbar of Windows is there already. Turn on the dock or \"Apps in the bar\" first",
            ("dock_edge", _) => "The bar is there already. Move the bar to the top first: Top bar, Place",
            ("dock", "dock") => "The bar is where the dock would be. Move the bar to the top first: Top bar, Place",
            ("dock" | "bar_windows", _) => "The taskbar of Windows would come back where the bar is. Move the bar to the top first: Top bar, Place",
            _ => return None,
        })
    }
    /// Templates, shared looks and settings from before 1.23.1 can still ask for both. The dock keeps its place.
    fn part(&mut self) { if self.low() && self.below() == Some("dock") { self.options.insert("bar_edge".into(), "top".into()); } }
    /// Every part once, including ones that are newer than the saved order
    pub fn bar_order(&self) -> Vec<&'static str> { let mut l: Vec<&'static str> = self.bar_order.iter().filter_map(|k| BAR_PARTS.iter().find(|p| p.0 == k).map(|p| p.0)).collect(); for (n, p) in BAR_PARTS.iter().enumerate() { if !l.contains(&p.0) { l.insert(n.min(l.len()), p.0); } } l }
    /// The look as one line of text with a checksum
    pub fn look_code(&self) -> String {
        let mut m: BTreeMap<&str, String> = OPTIONS.iter().filter(|o| shared(o)).map(|o| (o.key, self.get(o.key).to_string())).filter(|(k, v)| *k == "design" || option(k).is_some_and(|o| o.normal != v)).filter(|(k, v)| !(*k == "wall" && v == "picked")).collect();
        if !matches!(self.get("wall"), "own" | "picked") { m.insert("seed", self.wall_seed.to_string()); }
        let text = serde_json::to_string(&m).unwrap_or_default();
        format!("AB1-{}-{}", crate::sys::web::base64(text.as_bytes()).trim_end_matches('='), &crate::sys::web::hex(&crate::sys::web::sha1(text.as_bytes()))[..6])
    }
    pub fn reset(&mut self, page: &str) {
        self.options.retain(|k, _| k == "design" || option(k).is_some_and(|o| o.page != page));
        let design = self.get("design").to_string();
        for (k, v) in TEMPLATES.iter().filter(|t| t.0 == design).flat_map(|t| t.3) { if option(k).is_some_and(|o| o.page == page) { self.options.insert(k.to_string(), v.to_string()); } }
    }

    /// A broken file is renamed, never overwritten
    pub fn load() -> Config { Config::read().unwrap_or_default() }
    /// `None`: the file exists but can't be read right now, so don't fall back to defaults
    fn read() -> Option<Config> {
        for _ in 0..5 {
            match std::fs::read_to_string(file()) {
                Ok(text) => {
                    let mut c: Config = serde_json::from_str(&text).unwrap_or_else(|_| {
                        let _ = std::fs::rename(file(), file().with_extension("broken.json"));
                        Config::default()
                    });
                    c.part();
                    return Some(c);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Config::default()),
                // The other process is replacing the file
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(15)),
            }
        }
        None
    }
    /// Write to a temp file and rename, so a power cut can't lose both
    pub fn save(&self) -> std::io::Result<()> {
        let to = file();
        std::fs::create_dir_all(to.parent().unwrap())?;
        let new = to.with_extension("new");
        std::fs::write(&new, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(new, to)
    }
}

/// Options that are part of a shared look. Nothing that starts programs, reaches outside, or says something about the user.
fn shared(o: &Opt) -> bool { matches!(o.page, "look" | "wall" | "desk" | "bar" | "dock" | "launcher") && !matches!(o.key, "look_apps" | "look_consoles" | "look_guest" | "find_files" | "find_settings" | "win_key" | "wall_auto" | "wall_web" | "wall_live" | "wall_live_battery") && !matches!(o.kind, Words(..)) }
/// Parses a shared look. Unknown keys and values are dropped.
pub fn read_look(s: &str) -> Result<Vec<(&'static str, String)>, String> {
    if s.len() > 4096 { return Err("This is too long for a look".into()); }
    let mut p = s.trim().split('-');
    if p.next() != Some("AB1") { return Err("Copy a look first, it begins with AB1-".into()); }
    let whole = || -> Option<String> {
        let (body, sum) = (p.next()?, p.next()?);
        let text = crate::sys::web::from_base64(body)?;
        (p.next().is_none() && crate::sys::web::hex(&crate::sys::web::sha1(&text)).starts_with(sum) && sum.len() == 6).then(|| String::from_utf8(text).ok()).flatten()
    };
    let mut whole = whole;
    let text = whole().ok_or("Part of this look is missing")?;
    let m: BTreeMap<String, String> = serde_json::from_str(&text).map_err(|_| "This is not a look")?;
    // The template first, because it sets other options too
    let design = m.get("design").filter(|v| option("design").is_some_and(|o| valid(o, v))).cloned().unwrap_or("clean".into());
    let mut l: Vec<(&'static str, String)> = vec![("design", design)];
    for o in OPTIONS.iter().filter(|o| shared(o) && o.key != "design") { l.push((o.key, m.get(o.key).filter(|v| valid(o, v)).cloned().unwrap_or(o.normal.into()))); }
    if let Some(n) = m.get("seed").and_then(|v| v.parse::<u32>().ok()) { l.push(("seed", n.to_string())); }
    Ok(l)
}

pub fn first_time() -> bool { !file().exists() }
fn file() -> PathBuf { home().join("settings.json") }
/// Tests get a folder of their own, they must never read or write the user's
pub fn home() -> PathBuf {
    #[cfg(test)]
    {
        // What earlier test runs left behind
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if (n.starts_with("antibloat-home-") || n.starts_with("antibloat-notepad-") || n.starts_with("antibloat-tints-")) && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t.as_secs() > 3600)) { let _ = std::fs::remove_dir_all(e.path()); } });
    }
    if crate::DRY { return std::env::temp_dir().join(format!("antibloat-home-{}", std::process::id())); }
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("AntiBloat")
}

thread_local!(static NOW: RefCell<Rc<Config>> = RefCell::new(Rc::new(Config::load())));
pub fn cfg() -> Rc<Config> { NOW.with(|c| c.borrow().clone()) }
pub fn reload() { if !crate::DRY && let Some(n) = Config::read() { NOW.with(|c| *c.borrow_mut() = Rc::new(n)); } }
/// Rereads the file first: the shell and the settings window both write it
pub fn change(f: impl FnOnce(&mut Config)) {
    let old = if crate::DRY { (*cfg()).clone() } else { Config::read().unwrap_or_else(|| (*cfg()).clone()) };
    let mut new = old.clone();
    f(&mut new);
    new.part();
    if new != old && !crate::DRY && let Err(e) = new.save() { crate::log(&format!("settings not saved: {e}")); }
    NOW.with(|c| *c.borrow_mut() = Rc::new(new));
}

pub fn wear(c: Config) { NOW.with(|n| *n.borrow_mut() = Rc::new(c)); }
#[cfg(test)]
pub fn set_for_test(key: &str, value: &str) { let mut c = (*cfg()).clone(); c.set(key, value); NOW.with(|n| *n.borrow_mut() = Rc::new(c)); }

#[cfg(test)]
mod tests {
    use super::*;
    /// The bar never ends up on the dock or on the taskbar of Windows, whichever is moved last
    #[test]
    fn nothing_takes_the_place_of_another() {
        let of = |l: &[(&str, &str)]| { let mut c = Config::default(); for (k, v) in l { c.set(k, v); } c };
        // What is there, what somebody presses, and whether that is refused
        for (there, key, value, no) in [
            (&[("design", "linux")][..], "bar_edge", "bottom", true),
            (&[("design", "linux"), ("dock_edge", "left")], "bar_edge", "bottom", false),
            (&[("design", "linux"), ("dock_edge", "left"), ("bar_edge", "bottom")], "dock_edge", "right", false),
            (&[("design", "linux"), ("dock_edge", "left"), ("bar_edge", "bottom")], "dock_edge", "bottom", true),
            (&[("design", "linux"), ("dock_edge", "left"), ("bar_edge", "bottom")], "dock", "off", true),
            (&[("design", "linux"), ("bar", "off"), ("bar_edge", "bottom")], "bar", "on", true),
            (&[("design", "linux"), ("dock", "off")], "bar_edge", "bottom", true),
            (&[("design", "linux"), ("dock", "off"), ("bar_windows", "names")], "bar_edge", "bottom", false),
            (&[("design", "classic")], "dock", "on", true),
            (&[("design", "classic")], "bar_windows", "off", true),
            (&[("design", "classic")], "bar_edge", "top", false),
            (&[("design", "classic")], "design", "linux", false),
            (&[("design", "linux")], "dock_size", "48", false),
        ] { assert_eq!(of(there).clash(key, value).is_some(), no, "{there:?}: {key} {value}"); }
        for t in TEMPLATES { let mut c = of(&[("design", t.0)]); let was = c.get("bar_edge").to_string(); c.part(); assert_eq!(c.get("bar_edge"), was, "{}", t.0); }
        // From before this rule, or from the look of somebody else
        for (k, v) in [("design", "linux"), ("dock_edge", "bottom")] { set_for_test(k, v); }
        change(|c| c.set("bar_edge", "bottom"));
        assert_eq!((cfg().get("bar_edge"), cfg().get("dock_edge")), ("top", "bottom"));
    }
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
        // The default options are the first template
        for (k, v) in TEMPLATES[0].3 { assert_eq!(option(k).unwrap().normal, *v, "{k}"); }
    }
    #[test]
    fn each_part_of_the_bar_once() {
        let mut c = Config::default();
        let usual: Vec<&str> = BAR_PARTS.iter().map(|p| p.0).collect();
        assert_eq!(c.bar_order(), usual);
        c.bar_order = ["tray", "nonsense", "clock"].map(String::from).to_vec();
        let l = c.bar_order();
        assert_eq!((l.len(), l.iter().collect::<std::collections::BTreeSet<_>>().len()), (usual.len(), usual.len()));
        assert!(l.iter().position(|p| *p == "tray") < l.iter().position(|p| *p == "clock"));
    }
    #[test]
    fn a_look_travels() {
        let mut c = Config::default();
        for (k, v) in [("design", "linux"), ("colors", "nord"), ("material", "frost"), ("wall", "waves"), ("dock_size", "48"), ("bar_stats", "off"), ("look_guest", "on"), ("autostart", "on"), ("win_key", "windows")] { c.set(k, v); }
        c.wall_seed = 77;
        c.pins = Some(vec!["Somebody.App".into()]);
        let s = c.look_code();
        assert!(s.starts_with("AB1-") && s.len() < 900, "{s}");
        let l = read_look(&format!("  {s}\n")).unwrap();
        let mut d = Config::default();
        for (k, v) in &l { if *k == "seed" { d.wall_seed = v.parse().unwrap(); } else { d.set(k, v); } }
        for o in OPTIONS.iter().filter(|o| shared(o)) { assert_eq!(d.get(o.key), c.get(o.key), "{}", o.key); }
        assert_eq!((d.wall_seed, d.on("look_guest"), d.on("autostart"), d.get("win_key"), d.pins.is_none()), (77, false, false, "ours", true));
        let mut e = Config::default();
        for (k, v) in [("bar_height", "48"), ("corners", "square")] { e.set(k, v); }
        for (k, v) in &l { if *k != "seed" { e.set(k, v); } }
        assert_eq!((e.get("bar_height"), e.get("corners")), (c.get("bar_height"), c.get("corners")));
        // Hand-made code with keys that don't belong in a look
        let text = r#"{"design":"linux","autostart":"on","look_guest":"on","dock_size":"9999","program":"calc.exe","seed":"x"}"#;
        let own = format!("AB1-{}-{}", crate::sys::web::base64(text.as_bytes()), &crate::sys::web::hex(&crate::sys::web::sha1(text.as_bytes()))[..6]);
        let l = read_look(&own).unwrap();
        assert!(l.iter().all(|v| !matches!(v.0, "autostart" | "look_guest" | "seed")) && l.iter().any(|v| v.0 == "dock_size" && v.1 == "36"));
        let mut dice = crate::monkey::Dice(99);
        for _ in 0..10_000 {
            let mut b: Vec<u8> = s.bytes().collect();
            for _ in 0..1 + dice.roll(4) { let n = dice.roll(b.len()); match dice.roll(3) { 0 => { b.remove(n); } 1 => b[n] = 32 + dice.roll(95) as u8, _ => b.insert(n, 32 + dice.roll(95) as u8) } }
            let t = String::from_utf8(b).unwrap();
            if t.trim() != s { assert!(read_look(&t).is_err(), "{t}"); }
        }
        for bad in ["", "AB1", "AB1-", "AB1--", "AB1-e30-", "AB2-e30-bf21a9", "hello", &"AB1-".repeat(2000)] { assert!(read_look(bad).is_err()); }
    }
    #[test]
    fn nonsense_in_the_file_falls_back() {
        let c: Config = serde_json::from_str(r#"{"options":{"theme":"pink","bar_height":"9999"},"unknown":1}"#).unwrap();
        assert_eq!(c.get("theme"), "dark");
        assert_eq!(c.num("bar_height"), 36.0);
    }
}
