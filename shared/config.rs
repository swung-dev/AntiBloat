//! All shell options in one table. The settings window is generated from it.
use crate::templates;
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
/// Shapes of the mouse pointer, see `sys::pointers`
const POINTERS: &[(&str, &str)] = &[("own", "Yours"), ("arrow", "Arrow"), ("modern", "Modern arrow"), ("hollow", "Hollow arrow"), ("triangle", "Triangle"), ("plus", "Plus"), ("cross", "Crosshair"), ("crossdot", "Crosshair, dot"), ("dot", "Dot"), ("ring", "Ring"), ("target", "Ring and dot"), ("corners", "Corners"), ("x", "X"), ("diamond", "Diamond"), ("file", "Your file")];
pub const OPTIONS: &[Opt] = &[
    o("look", "design", "Template", "", Choice(&[("linux", "WinLix"), ("win11", "Windows 11")]), "linux"),
    o("look", "style", "Start and panel", "Clean: Start as a list, a panel under the clock. Linux: Start as a page, a panel that rolls out of the bar", Choice(&[("template", "As in the template"), ("clean", "Clean"), ("linux", "Linux")]), "template"),
    o("look", "theme", "Theme", "Follows Windows, or sets Windows as well", Choice(&[("system", "Windows"), ("dark", "Dark"), ("light", "Light"), ("time", "By time")]), "system"),
    o("look", "light_from", "Light from", "With \"By time\"", Range(0, 23, 1, ":00"), "7"),
    o("look", "light_to", "Dark from", "With \"By time\"", Range(0, 23, 1, ":00"), "19"),
    o("look", "colors", "Colours", "", Choice(&[("plain", "Black and white"), ("midnight", "Midnight"), ("forest", "Forest"), ("ember", "Ember"), ("rose", "Rose"), ("sand", "Sand"), ("phosphor", "Phosphor"), ("catppuccin", "Catppuccin"), ("nord", "Nord"), ("gruvbox", "Gruvbox"), ("everforest", "Everforest"), ("rosepine", "Ros\u{E9} Pine"), ("tokyo", "Tokyo Night"), ("dracula", "Dracula"), ("graphite", "Graphite"), ("breeze", "Breeze"), ("mint", "Mint"), ("cosmic", "Cosmic"), ("aubergine", "Aubergine"), ("win11", "Windows 11")]), "plain"),
    o("look", "colors_from", "Colours come from", "The strongest colour of your wallpaper or of the song's cover", Choice(&[("theme", "Theme"), ("wallpaper", "Wallpaper"), ("song", "Song")]), "theme"),
    o("look", "look_apps", "Apps and Windows follow the theme", "Light and dark in Settings, File Explorer and every app that listens", Toggle, "on"),
    o("look", "look_consoles", "Terminals follow the theme", "Command Prompt and PowerShell are white with black text in the light theme, open windows too", Toggle, "off"),
    o("look", "look_wallpaper", "Lighten or darken my wallpaper with the theme", "Turns the brightness of your picture round in the light theme. Yours is kept and comes back", Toggle, "off"),
    o("look", "accent", "Accent colour", "Only for marks, switches and buttons", Color, "FFFFFF"),
    o("look", "color_all", "Colour everywhere", "Themes colour backgrounds and text as well. Off: only marks and switches", Toggle, "on"),
    o("look", "corners", "Corners", "", Choice(&[("round", "Round"), ("soft", "Soft"), ("square", "Square")]), "round"),
    o("look", "material", "Material", "What the bar, the dock, Start and menus are made of", Choice(&[("solid", "Solid"), ("frost", "Frost"), ("clear", "Clear"), ("paper", "Paper")]), "solid"),
    o("look", "solid", "Background strength", "For the bar, the dock and the menus", Range(60, 100, 5, "%"), "100"),
    o("look", "font", "Font", "Only those this PC has. Files keeps that of Windows", Choice(&[("", "Windows"), ("Segoe UI", "Segoe UI"), ("Aptos", "Aptos"), ("Inter", "Inter"), ("Bahnschrift", "Bahnschrift"), ("Cascadia Code", "Cascadia"), ("Georgia", "Georgia")]), ""),
    o("look", "icon_style", "App icons", "In the dock, in Start and in the bar", Choice(&[("own", "Original"), ("one", "One colour"), ("tile", "On tiles")]), "own"),
    o("look", "screen_corners", "Round corners of the screen", "Small black corners, gone in full screen", Range(0, 24, 2, " px"), "0"),
    o("cursor", "pointers", "Shape", "For all of Windows, in every program", Choice(POINTERS), "own"),
    o("cursor", "pointer_ink", "Colour", "Six letters and numbers as on websites, or \"accent\" for the accent of Hyper-Suite", Words("FFFFFF", 7), "FFFFFF"),
    o("cursor", "pointer_edge", "Outline", "A thin line in black or white, so that it can be seen on every ground", Toggle, "on"),
    o("cursor", "pointer_size", "Size", "", Choice(&[("small", "Small"), ("own", "As in Windows"), ("large", "Large"), ("huge", "Very large")]), "own"),
    o("look", "trail", "hBlur", "Motion blur for the pointer: a soft trail when it moves fast. Not in full screen", Choice(&[("off", "Off"), ("40", "Short"), ("80", "Medium"), ("140", "Long"), ("200", "Longest")]), "off"),
    o("look", "trail_strong", "How strong the blur is", "", Range(20, 100, 10, "%"), "60"),
    o("look", "density", "Density", "Space between the lines of menus, lists and Files", Choice(&[("compact", "Compact"), ("normal", "Normal"), ("roomy", "Roomy")]), "compact"),
    o("look", "motion", "Animations", "", Choice(&[("full", "Full"), ("quick", "Quick"), ("off", "Off")]), "full"),
    o("look", "borders", "Black window borders", "Also the title bars of terminals. Dark theme only", Toggle, "on"),
    o("wall", "wall_auto", "Let Hyper-Suite choose your wallpaper", "All black in the dark theme, all white in the light one", Toggle, "off"),
    o("wall", "wall_every", "Another one", "", Choice(&[("stay", "When I ask"), ("15", "15 min"), ("60", "1 hour"), ("180", "3 hours"), ("day", "1 day"), ("start", "At each start")]), "180"),
    o("wall", "wall_tone", "How strict", "", Choice(&[("all", "All black or white"), ("dark", "Dark or light"), ("any", "Any colour")]), "all"),
    o("wall", "wall_each", "A different one on each screen", "", Toggle, "off"),
    o("wall", "wall_web", "Pictures from wallhaven.cc", "It learns what you search for, the size of your screen, and your address on the internet, as every website does. Off: only painted ones", Toggle, "off"),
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
    o("wall", "wall_k_drawn", "Painted by Hyper-Suite", "", Toggle, "on"),
    o("wall", "wall_k_liked", "Favourites", "", Toggle, "off"),
    o("wall", "wall_k_engine", "Wallpaper Engine", "", Toggle, "off"),
    o("wall", "wall_words", "Your own search", "Also takes pictures for these words, for example: samurai, or the name of a series", Words("Words in English", 60), ""),
    o("wall", "wall_live", "Animated", "Moves only while you can see the desktop. Stands still behind full windows, in games, when locked and on battery", Toggle, "off"),
    o("wall", "wall_live_rate", "Smoothness", "Calm needs about half as much", Choice(&[("calm", "Calm"), ("normal", "Normal"), ("smooth", "Smooth")]), "normal"),
    o("wall", "wall_live_battery", "Also on battery", "", Toggle, "off"),
    o("wall", "wall_fx", "Effect on pictures", "To match: rain where it rains, petals under cherry trees, stars at night", Choice(&[("match", "To match"), ("off", "None"), ("dust", "Dust"), ("rain", "Rain"), ("snow", "Snow"), ("petals", "Petals"), ("embers", "Embers"), ("stars", "Stars"), ("glow", "Fireflies"), ("water", "Water"), ("flow", "Flowing"), ("fog", "Mist"), ("neon", "Neon and rain"), ("light", "Passing light")]), "match"),
    o("wall", "wall_depth", "Depth", "The front moves a little more than the back when you move the pointer", Toggle, "on"),
    o("wall", "wall_film", "A video, or a folder of them", "Plays instead of a picture while Animated is on, without sound. A folder shows another one every hour", Words("C:\\Users\\...\\Videos\\rain.mp4", 260), ""),
    o("wall", "wall_template", "Wallpaper of the template", "Windows 11 brings one. Yours is noted and comes back", Toggle, "on"),
    o("wall", "wall", "Wallpaper", "", Choice(&[("own", "Yours"), ("picked", "Chosen in the gallery"), ("template", "Of the template"), ("hole", "Black hole"), ("planet", "Planet"), ("saturn", "Rings"), ("moon", "Moon"), ("chrome", "Liquid metal"), ("silk", "Silk"), ("peaks", "Mountains"), ("dunes", "Dunes"), ("smoke", "Smoke"), ("waves", "Particles"), ("lines", "Ridges")]), "own"),
    o("desk", "w_clock", "Clock on the wallpaper", "Below all windows. Clicks go through it", Choice(&[("off", "Off"), ("large", "Large"), ("stack", "Stacked"), ("words", "In words"), ("line", "One line"), ("hands", "With hands")]), "off"),
    o("desk", "w_song", "The song that plays", "", Toggle, "off"),
    o("desk", "w_month", "This month", "", Toggle, "off"),
    o("desk", "w_load", "Processor, memory and graphics", "", Toggle, "off"),
    o("desk", "w_words", "Lyrics", "Large, following along. Needs Spicetify, see Music and VPN", Toggle, "off"),
    o("desk", "w_weather", "The weather", "Needs a place, see Bar. Asks open-meteo.com for it once an hour, which sees your address on the internet", Toggle, "off"),
    o("desk", "w_note", "Your last quick note", "", Toggle, "off"),
    o("desk", "w_photo", "A photo, or a folder of them", "A folder shows another one every ten minutes. Files has a line for it in its menu", Words("C:\\Users\\...\\Pictures", 260), ""),
    o("desk", "w_count", "Days until", "A name and a day, such as Holiday, 21 jun", Words("Holiday, 21 jun", 60), ""),
    o("desk", "desk_icons", "Hide the icons of the desktop", "The switch Windows has for it. They come back when Hyper-Suite closes", Toggle, "off"),
    o("desk", "wall_sound", "The sound along the lower edge", "Moves with the music, only while the desktop can be seen", Choice(&[("off", "Off"), ("bars", "Bars"), ("soft", "Soft")]), "off"),
    o("desk", "w_size", "Size", "Of everything on the wallpaper", Range(50, 200, 10, "%"), "100"),
    o("bar", "bar", "Bar", "Maximised windows leave its place free", Toggle, "on"),
    o("bar", "bar_edge", "Place", "", Choice(&[("top", "Top"), ("bottom", "Bottom")]), "top"),
    o("bar", "bar_shape", "Shape", "In pieces, the space between them belongs to the window behind", Choice(&[("whole", "Whole"), ("float", "Floating"), ("pieces", "Pieces")]), "whole"),
    o("bar", "bar_clock", "Clock", "In the middle, the song stands before it", Choice(&[("side", "At the side"), ("middle", "In the middle")]), "side"),
    o("bar", "bar_start", "Start button", "", Toggle, "off"),
    o("bar", "bar_hide", "Hide", "Comes when the pointer touches the edge of the screen", Choice(&[("never", "Never"), ("auto", "When not in use")]), "never"),
    o("bar", "bar_windows", "Apps in the bar", "Start, pinned apps and open windows. Then you need no dock", Choice(&[("off", "Off"), ("icons", "Icons"), ("names", "With names")]), "off"),
    o("bar", "bar_apps_at", "Apps begin", "", Choice(&[("start", "At the left"), ("middle", "In the middle")]), "start"),
    o("bar", "bar_height", "Height", "", Range(28, 48, 2, " px"), "36"),
    o("bar", "bar_title", "Title of the active window", "", Toggle, "off"),
    o("bar", "bar_media", "Now playing", "", Toggle, "on"),
    o("bar", "live", "Live spot", "The middle of the bar shows timers and what has just happened", Toggle, "on"),
    o("bar", "live_volume", "Volume in the live spot", "Instead of the box Windows shows when you press the volume keys", Toggle, "off"),
    o("bar", "live_privacy", "Who uses microphone and camera", "An orange dot for the microphone, a green one for the camera. Press it to see who", Toggle, "off"),
    o("bar", "live_devices", "Drives that are plugged in", "With a press they open in Files", Toggle, "off"),
    o("bar", "shelf", "Shelf", "Drop files on the bar and drag them on from there later. They stay where they are", Toggle, "off"),
    o("bar", "bar_moves", "Sound bars", "Move with the music, only while something plays", Toggle, "off"),
    o("bar", "bar_lyrics", "Lyrics", "Take the place of the title, in time with the music. Needs Spicetify, see Music and VPN", Toggle, "off"),
    o("bar", "live_jobs", "Copying in the live spot", "How far Files is with copying, moving and deleting", Toggle, "off"),
    o("bar", "weather", "Weather", "Asks open-meteo.com once an hour for the place you type. It sees your address on the internet, as every website does", Toggle, "off"),
    o("bar", "weather_place", "Place for the weather", "Windows is not asked where you are", Words("Name of a town", 60), ""),
    o("bar", "weather_unit", "Degrees", "", Choice(&[("c", "Celsius"), ("f", "Fahrenheit")]), "c"),
    o("bar", "own_text", "Your own text", "A command that runs with your rights. Its first line stands in the bar", Words("powershell -NoProfile -File C:\\my.ps1", 300), ""),
    o("bar", "own_every", "Runs every", "For your own text", Range(5, 300, 5, " s"), "30"),
    o("bar", "bar_stats", "CPU, GPU and memory", "", Toggle, "on"),
    o("bar", "bar_tray", "Tray icons", "The app icons Windows shows next to the clock", Choice(&[("fold", "Behind an arrow"), ("show", "Always"), ("off", "Off")]), "fold"),
    o("bar", "bar_status", "Network, sound and battery", "", Toggle, "on"),
    o("bar", "clock24", "Hours", "", Choice(&[("system", "Windows"), ("24", "24 hours"), ("12", "12 hours")]), "system"),
    o("bar", "clock_date", "Date next to the clock", "", Toggle, "on"),
    o("dock", "dock", "Dock", "Without it and without apps in the bar, the Windows taskbar stays", Toggle, "on"),
    o("dock", "dock_edge", "Place", "", Choice(&[("bottom", "Bottom"), ("left", "Left"), ("right", "Right")]), "bottom"),
    o("dock", "dock_align", "Begins", "", Choice(&[("middle", "In the middle"), ("start", "At the corner")]), "middle"),
    o("dock", "dock_long", "From corner to corner", "Along the whole edge, if it has no distance to it", Toggle, "off"),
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
    o("dock", "dock_corner", "Network and sound in the corner", "Beside the dock, with the app icons behind an arrow. Only with Start and panel as in Linux", Toggle, "on"),
    o("dock", "dock_float", "Distance from the edge", "At 0 the dock grows out of the edge of the screen", Range(0, 20, 2, " px"), "0"),
    o("vpn", "mullvad", "Mullvad in the panel and in Start", "In Start type vpn and a city", Toggle, "on"),
    o("vpn", "mullvad_bar", "Also in the bar", "A lock that opens the list of places", Toggle, "off"),
    o("vpn", "mullvad_city", "Name of the place beside the lock", "", Toggle, "on"),
    o("launcher", "win_key", "Windows key opens", "", Choice(&[("ours", "Hyper-Suite"), ("windows", "Windows Start")]), "ours"),
    o("windows", "key_overview", "Overview", "All open windows at a glance, live. Type to filter", Choice(&[("off", "Off"), ("win_tab", "Win + Tab"), ("ctrl_alt_space", "Ctrl + Alt + Space")]), "off"),
    o("windows", "alt_tab", "Alt + Tab shows Hyper-Suite's", "Large live pictures. W closes a window. Over programs that run as administrator the one of Windows comes", Toggle, "off"),
    o("windows", "zones", "Places for windows", "Hold Shift while you drag a window, and let go over one of them", Choice(&[("off", "Off"), ("two", "Halves"), ("three", "Thirds"), ("four", "Quarters"), ("wide", "Wide middle"), ("main", "One large")]), "off"),
    o("windows", "apps_here", "Apps open where you are", "With several screens an app opens on the one with the pointer", Toggle, "on"),
    o("windows", "arrange_auto", "Windows find their place again", "When a screen comes back, each window goes where it stood with these screens", Toggle, "off"),
    o("windows", "corner_tl", "Upper left corner", "When the pointer rests there", Choice(CORNER), "off"),
    o("windows", "corner_tr", "Upper right corner", "", Choice(CORNER), "off"),
    o("windows", "corner_bl", "Lower left corner", "", Choice(CORNER), "off"),
    o("windows", "corner_br", "Lower right corner", "", Choice(CORNER), "off"),
    o("windows", "power_page", "Power as a page", "Five large signs over the dimmed desktop instead of the menu", Toggle, "off"),
    o("files", "files_dock", "Folder in the dock opens Files", "Off: it opens File Explorer", Toggle, "on"),
    o("files", "files_viewer", "Built-in viewer", "Opens pictures, videos and music here. Off: in the app Windows uses for them", Toggle, "on"),
    o("files", "notepad", "Built-in Notepad", "Opens text files and takes the place of Windows' Notepad. Files of your code editor stay with it", Toggle, "on"),
    o("files", "notepad_keep", "Notepad keeps tabs and unsaved text", "Next time everything is there again. Until then the texts lie readable in your own folder. Off: it asks about each unsaved file when you close it", Toggle, "on"),
    o("files", "term", "Built-in terminal", "\"Terminal here\" opens hTerm. Off: Windows Terminal", Toggle, "on"),
    o("files", "files_pick", "Files as the window to open and save", "In all programs, instead of the one of Windows. That one stays for programs with administrator rights and for those that add buttons of their own to it", Toggle, "off"),
    o("files", "files_view", "Default view", "Each folder remembers its own view and order", Choice(&[("list", "Details"), ("names", "List"), ("tiles", "Tiles"), ("small", "Small"), ("grid", "Medium"), ("large", "Large"), ("huge", "Extra large")]), "list"),
    o("files", "files_order", "Default order", "Downloads and Screenshots always begin with the newest", Choice(&[("name", "Name"), ("new", "Newest first")]), "name"),
    o("files", "files_ext", "File extensions", "Like .png in photo.png", Toggle, "on"),
    o("files", "files_hidden", "Hidden files", "", Toggle, "off"),
    o("files", "files_peek", "Space shows a file", "A picture, a text or what is in a folder, without opening it", Toggle, "on"),
    o("files", "files_colors", "Colours for folders", "In the menu of a folder. File Explorer shows them as well", Toggle, "off"),
    o("files", "files_details", "Details pane", "Larger preview, size and date of the selected file", Toggle, "off"),
    o("launcher", "launcher_place", "Place", "", Choice(&[("middle", "Middle of the screen"), ("dock", "Above the dock"), ("corner", "In the corner")]), "middle"),
    o("launcher", "find_files", "Find files", "Searches your own folders. Uses Everything if it is running", Toggle, "on"),
    o("launcher", "find_sums", "Calculate", "15% of 80, 5 ft in cm, 14:30 + 95 min, days until 24 dec", Toggle, "on"),
    o("launcher", "find_commands", "Switches and commands", "Every switch of Hyper-Suite, lock, mute, timers such as 10 min, and vpn sweden", Toggle, "on"),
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
    o("keys", "key_print", "Print takes a Hyper-Suite screenshot", "An area, a window, the whole screen or freehand. Off: the tool of Windows", Toggle, "off"),
    o("keys", "key_snip", "Win + Shift + S takes a Hyper-Suite screenshot", "Only without the Snipping Tool. Windows alone copies the screenshot and does not save it", Toggle, "on"),
    o("keys", "shot_save", "Screenshots are saved at once", "Under Pictures, Screenshots, and they are in the clipboard. Off: only in the clipboard", Toggle, "on"),
    o("keys", "film_sound", "Screen recordings have sound", "What the PC plays. The microphone is never on them", Toggle, "off"),
    o("keys", "key_clips", "Clipboard history", "Needs the clipboard history of Start", Choice(&[("off", "Off"), ("win_v", "Win + V"), ("ctrl_alt_v", "Ctrl + Alt + V")]), "off"),
    o("keys", "key_panic", "Hide hBrowser", "Its windows and its sound are gone at once. The same key brings them back", Choice(&[("off", "Off"), ("ctrl_alt_h", "Ctrl + Alt + H"), ("ctrl_shift_pause", "Ctrl + Shift + Pause")]), "ctrl_alt_h"),
    o("keys", "key_note", "Quick note", "A small sheet below the bar. Also in Start: note, and what you want to keep", Choice(&[("off", "Off"), ("ctrl_alt_n", "Ctrl + Alt + N"), ("win_n", "Win + N")]), "off"),
    o("keys", "key_run", "Win + R opens Hyper-Suite's run box", "Finishes names of programs and folders, and remembers what you ran. Ctrl + Shift + Enter runs it as administrator. Off: the one of Windows", Toggle, "on"),
    o("keys", "key_files", "Files", "", Choice(&[("smart", "Ctrl + T, except in browsers and editors"), ("always", "Ctrl + T everywhere"), ("off", "Off")]), "off"),
    o("keys", "key_tasks", "Ctrl + Shift + Esc opens Hyper-Suite's Task Manager", "Off: the one of Windows", Toggle, "on"),
    o("keys", "wheel_volume", "Scroll over the sound icon to change the volume", "", Toggle, "on"),
    o("link", "music_show", "Visualiser", "Moves with the sound of your player on the page Music. A press on the cover gives it the whole page", Choice(&[("bars", "Bars"), ("wave", "Wave"), ("ring", "Ring"), ("off", "Off")]), "bars"),
    o("optimize", "boost", "Boost while you play", "Programs behind a game step back and Windows gives full power, until you leave it", Toggle, "off"),
    o("optimize", "boost_apps", "Also for these programs", "Games that are not noticed by themselves", Words("game.exe, other.exe", 300), ""),
    o("idle", "idle", "End what nobody needs by itself", "Launchers without a game and leftovers of programs that are gone. After ten quiet minutes, and never while a game is open", Toggle, "off"),
    o("optimize", "lean", "Keep Hyper-Suite light", "No animations, sound bars or moving wallpaper. Off: they come back as you had them", Toggle, "off"),
    o("desktop", "desktop", "Desktop of Hyper-Suite", "A bar, a dock and a Start of its own in place of the taskbar. Off: Windows looks as it always does", Toggle, "off"),
    o("system", "autostart", "Start the desktop with Windows", "Only while the desktop is on", Toggle, "off"),
    o("system", "updates", "Tell me about new versions", "Asks api.github.com once a day, which sees your address on the internet. Nothing is loaded: the page of the new version opens when you want it", Toggle, "off"),
    o("system", "history", "Count how long apps are used", "For App history in Task Manager. Stays on this PC, for 31 days", Toggle, "off"),
    o("system", "watch_start", "Tell me when a program adds itself to startup", "In the live spot, with a switch to turn it off again", Toggle, "off"),
    o("system", "meter", "Small meter that stays on top", "Processor, graphics card, memory and temperature, also over games in a window. Drag it where you like", Toggle, "off"),
    o("system", "watch", "Tell me when Windows brings bloat back", "Checks once after each Windows update", Toggle, "on"),
];

/// What was the default before Hyper-Suite 1.0.0. Somebody who comes from there keeps it, see `Config::as_before`.
const BEFORE: [(&str, &str); 7] = [("desktop", "on"), ("theme", "dark"), ("look_consoles", "on"), ("look_wallpaper", "on"), ("wall_web", "on"), ("key_files", "smart"), ("history", "on")];
/// What costs the most processor time, and its cheapest value
const LEAN: [(&str, &str); 6] = [("motion", "off"), ("bar_moves", "off"), ("wall_live", "off"), ("wall_sound", "off"), ("music_show", "off"), ("dock_zoom", "off")];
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

/// One sound of hBoard
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Noise { pub id: u32, pub name: String, pub path: String, pub key: String, /** Percent */ pub loud: u32, pub loops: bool, /** Pressed while it plays: 0 stops it, 1 from the start, 2 once more */ pub again: u32 }
impl Default for Noise { fn default() -> Noise { Noise { id: 0, name: String::new(), path: String::new(), key: String::new(), loud: 100, loops: false, again: 0 } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Board {
    pub size: Option<(i32, i32, bool)>, pub sounds: Vec<Noise>, /** Device for the others. `None`: nobody hears it. */ pub others: Option<String>, pub hear: bool, /** Device for the one who plays, empty: the one Windows uses */ pub me: String,
    pub mic: bool, pub mic_id: String, /** Name of a program that goes along */ pub program: String, /** Percent: others, me, microphone, program */ pub loud: [u32; 4], /** Bass and treble of the program in dB */ pub tone: [i32; 2],
    /** Key that ends all sounds */ pub hush: String, /** Closing hides it, so that the keys go on */ pub stays: bool, /** A cable was looked for */ pub asked: bool,
}
impl Default for Board { fn default() -> Board { Board { size: None, sounds: vec![], others: None, hear: true, me: String::new(), mic: false, mic_id: String::new(), program: String::new(), loud: [100, 60, 100, 60], tone: [0, 0], hush: String::new(), stays: false, asked: false } } }

/// hMusic. The look itself is in a file of its own.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Music { pub size: Option<(i32, i32, bool)> }

/// hCord, before it got its own file (`hcord.json`). Read once, see `cord::start`
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Cord { /** stable, ptb or canary */ pub place: String, /** Discord wears our design */ pub design: bool, /** Black in shared screens */ pub unseen: bool, /** The own voice in two channels */ pub stereo: bool }
impl Default for Cord { fn default() -> Cord { Cord { place: "stable".into(), design: true, unseen: false, stereo: false } } }

/// How hTerm looks and what it starts
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Terminal {
    pub size: Option<(i32, i32, bool)>, /** Name of the shell for new tabs, empty: the first */ pub shell: String, /** Empty: the usual one */ pub font: String, pub letters: u32, /** See `term::draw::LOOKS`, empty: as the theme */ pub colours: String,
    /** 0 bar, 1 block, 2 line */ pub cursor: u32, /** It does not blink */ pub still: bool, /** Behind the letters, and how much the ground covers it in percent */ pub picture: String, pub dim: u32, /** Lines that are kept */ pub lines: u32, /** A right click pastes */ pub right: bool, /** Own ones: name and command */ pub shells: Vec<(String, String)>, /** Windows Terminal was looked at */ pub asked: bool,
}
impl Default for Terminal { fn default() -> Terminal { Terminal { size: None, shell: String::new(), font: String::new(), letters: 12, colours: String::new(), cursor: 0, still: false, picture: String::new(), dim: 78, lines: 10_000, right: false, shells: vec![], asked: false } } }

/// How hClip records. Off until somebody turns it on.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Clip {
    pub size: Option<(i32, i32, bool)>,
    pub replay: bool, /** Also without a game */ pub always: bool, /** Length of a clip */ pub seconds: u32,
    /** 0 best, 1 good, 2 small */ pub quality: u32, /** Lines, 0: as the screen */ pub tall: u32, pub fps: u32,
    /** What the PC plays. Devices: empty for the one Windows uses */ pub sound: bool, pub speaker: String, /** 0 off, 1 mixed with the sound, 2 on its own track */ pub mic: u32, pub mic_id: String,
    pub key_save: String, pub key_film: String, /** Empty: Videos, hClip */ pub folder: String, /** The settings of OBS were offered */ pub asked: bool,
}
impl Default for Clip { fn default() -> Clip { Clip { size: None, replay: false, always: false, seconds: 30, quality: 0, tall: 0, fps: 60, sound: true, speaker: String::new(), mic: 0, mic_id: String::new(), key_save: "F8".into(), key_film: "Alt + F9".into(), folder: String::new(), asked: false } } }

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Which defaults the file was made with. 0: those from before Hyper-Suite 1.0.0
    made: u32,
    options: BTreeMap<String, String>,
    /// Pinned apps by AppUserModelID. `None`: never set, take over the taskbar pins.
    pub pins: Option<Vec<String>>,
    /// Same for the top of Start in the Linux template
    pub start: Option<Vec<String>>,
    /// App id -> kind from `sys::kinds`, or "hidden"
    pub kinds: BTreeMap<String, String>,
    /// Open tabs, kept while an update restarts Files
    pub tabs: Vec<String>,
    /// Programs that are not to stay in the background: file name and title
    pub closed: Vec<(String, String)>,
    /// Width and height at 100 %, maximised
    pub window: Option<(i32, i32, bool)>,
    pub viewer: Viewer,
    pub tasks: Tasks,
    pub notepad: Notepad,
    pub clip: Clip,
    pub term: Terminal,
    pub music: Music,
    pub cord: Cord,
    pub board: Board,
    /// Port and key for the Spotify extension
    pub spotify: Option<(u16, String)>,
    pub folders: BTreeMap<String, String>,
    pub places: Vec<String>,
    /// Controlled folder access: when our programs were seen on the list of allowed ones, and which. `None`: not known
    pub allowed: Option<crate::debloat::allow::Seen>,
    /// Locked catalogue entries. No level or button changes them.
    pub locked: Vec<String>,
    pub recent: Vec<String>,
    /// Folder in which another program opened or saved something last
    pub picked: Option<String>,
    /// What was run with Win + R, the last one first
    pub runs: Vec<String>,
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
    /// Day of the last question whether to keep it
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
    /// Looks somebody saved, the name of the one that is worn, the look before the last template, and that one as it was
    pub own: Vec<crate::templates::Saved>,
    pub own_now: String,
    pub look_before: Option<crate::templates::Saved>,
    pub look_tried: Option<crate::templates::Saved>,
    /// What was chosen for the wallpaper before a template brought its own: `wall` and `wall_auto`
    pub wall_before: Option<(String, String)>,
    /// What "Keep Hyper-Suite light" has switched off: options and what the user had there. `None`: nothing, it was the default
    pub lean_before: BTreeMap<String, Option<String>>,
}

impl Config {
    pub fn get(&self, key: &str) -> &str {
        let o = option(key).unwrap_or_else(|| panic!("no option {key}"));
        self.options.get(key).map(String::as_str).filter(|v| valid(o, v)).unwrap_or(o.normal)
    }
    pub fn chosen(&self, key: &str) -> bool { self.options.contains_key(key) }
    /// As it is in the file, valid or not
    pub(crate) fn said(&self, key: &str) -> String { self.options.get(key).cloned().unwrap_or_default() }
    pub fn on(&self, key: &str) -> bool { self.get(key) == "on" }
    pub fn num(&self, key: &str) -> f32 { self.get(key).parse().unwrap_or(0.0) }
    /// Start and panel of the Linux kind
    pub fn linux(&self) -> bool { match self.get("style") { "linux" => true, "clean" => false, _ => templates::find(self.get("design")).is_some_and(|t| t.linux) } }
    pub(crate) fn put(&mut self, key: &str, value: &str) { self.options.insert(key.into(), value.into()); }
    pub fn set(&mut self, key: &str, value: &str) {
        if key == "design" && let Some(t) = templates::find(value) { self.dress(t); }
        if option(key).is_some_and(|o| valid(o, value)) { self.options.insert(key.into(), value.into()); }
    }
    /// A choice made by hand. What was pressed last decides the colours, or a press would seem to do nothing.
    pub fn pick(&mut self, key: &str, value: &str) {
        if key == "design" { self.note_look(); }
        self.set(key, value);
        if key == "design" { self.tried(); }
        if key == "colors" { self.set("accent", "FFFFFF"); }
        // Those of Windows have no colour of ours
        if key.starts_with("pointer_") && self.get("pointers") == "own" { self.set("pointers", "arrow"); }
        if matches!(key, "colors" | "accent") { self.set("colors_from", "theme"); }
        if key == "lean" { self.lighten(value == "on"); }
    }
    /// Sets the costly options, or brings back what was there. What was changed in the meantime stays.
    fn lighten(&mut self, on: bool) {
        if on {
            for (k, v) in LEAN { if self.get(k) != v { self.lean_before.insert(k.into(), self.options.insert(k.into(), v.into())); } }
        } else {
            for (k, was) in std::mem::take(&mut self.lean_before) { if LEAN.iter().any(|l| l.0 == k && self.get(l.0) == l.1) { match was { Some(v) => { self.options.insert(k, v); } None => { self.options.remove(&k); } } } }
        }
    }
    /// From before Hyper-Suite 1.0.0
    pub(crate) fn old(&self) -> bool { self.made == 0 }
    /// Without a file: the defaults of today
    fn fresh() -> Config { Config { made: 1, ..Default::default() } }
    /// Defaults have changed. What somebody had without having chosen it is written down as chosen, so nothing changes for them.
    fn as_before(&mut self) {
        if !self.old() { return; }
        for (k, v) in BEFORE { if option(k).is_some_and(|o| !valid(o, &self.said(k))) { self.put(k, v); } }
        self.made = 1;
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
            ("dock_edge", _) => "The bar is there already. Move the bar to the top first: Bar, Place",
            ("dock", "dock") => "The bar is where the dock would be. Move the bar to the top first: Bar, Place",
            ("dock" | "bar_windows", _) => "The taskbar of Windows would come back where the bar is. Move the bar to the top first: Bar, Place",
            _ => return None,
        })
    }
    /// Templates, shared looks and settings from before 1.23.1 can still ask for both. The dock keeps its place.
    fn part(&mut self) { if self.low() && self.below() == Some("dock") { self.options.insert("bar_edge".into(), "top".into()); } }
    /// Every part once, including ones that are newer than the saved order
    pub fn bar_order(&self) -> Vec<&'static str> { let mut l: Vec<&'static str> = self.bar_order.iter().filter_map(|k| BAR_PARTS.iter().find(|p| p.0 == k).map(|p| p.0)).collect(); for (n, p) in BAR_PARTS.iter().enumerate() { if !l.contains(&p.0) { l.insert(n.min(l.len()), p.0); } } l }
    /// The look as one line of text with a checksum
    pub fn look_code(&self) -> String {
        let mut m: BTreeMap<&str, String> = OPTIONS.iter().filter(|o| shared(o)).map(|o| (o.key, self.get(o.key).to_string())).filter(|(k, v)| matches!(*k, "design" | "theme") || option(k).is_some_and(|o| o.normal != v)).filter(|(k, v)| !(*k == "wall" && v == "picked")).collect();
        if !matches!(self.get("wall"), "own" | "picked" | "template") { m.insert("seed", self.wall_seed.to_string()); }
        let text = serde_json::to_string(&m).unwrap_or_default();
        format!("AB1-{}-{}", crate::sys::web::base64(text.as_bytes()).trim_end_matches('='), &crate::sys::web::hex(&crate::sys::web::sha1(text.as_bytes()))[..6])
    }
    pub fn reset(&mut self, page: &str) {
        self.options.retain(|k, _| k == "design" || option(k).is_some_and(|o| o.page != page));
        let design = self.get("design").to_string();
        for (k, v) in templates::find(&design).iter().flat_map(|t| t.sets) { if option(k).is_some_and(|o| o.page == page) { self.options.insert(k.to_string(), v.to_string()); } }
    }

    /// A damaged file is renamed, never overwritten
    pub fn load() -> Config { Config::read().unwrap_or_else(Config::fresh) }
    /// And whether all of it could be read. `None`: nothing could.
    fn of(text: &str) -> Option<(Config, bool)> {
        let v: serde_json::Value = serde_json::from_str(text).ok().filter(serde_json::Value::is_object)?;
        let read = |v: serde_json::Value| serde_json::from_value::<Config>(v);
        let (mut c, whole) = match read(v.clone()) { Ok(c) => (c, true), Err(_) => (sound(v, &|v| read(v).is_ok()).and_then(|v| read(v).ok())?, false) };
        c.mend();
        c.as_before();
        c.part();
        Some((c, whole))
    }
    /// `None`: the file exists but can't be read right now, so don't fall back to defaults
    fn read() -> Option<Config> {
        for _ in 0..5 {
            match std::fs::read(file()) {
                Ok(b) => {
                    let text = String::from_utf8_lossy(&b);
                    let (c, whole) = Config::of(text.trim_start_matches('\u{FEFF}')).unwrap_or_else(|| (Config::fresh(), false));
                    if !whole {
                        // The file is kept beside the new one, so that nothing is lost for good
                        let old = (1..100).map(|n| file().with_extension(format!("broken-{n}.json"))).find(|p| !p.exists()).unwrap_or_else(|| file().with_extension("broken.json"));
                        crate::log(&format!("the settings were damaged. What could be read is kept, and the file is now {}", old.file_name().unwrap_or_default().to_string_lossy()));
                        if std::fs::rename(file(), old).is_ok() { let _ = c.save(); }
                    }
                    return Some(c);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Config::fresh()),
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
        write_whole(&to, serde_json::to_string_pretty(self)?.as_bytes())
    }
}
/// Either the old file or the new one is there, whatever happens in between, also when the power goes. For everything that is needed to put something back.
pub fn write_whole(to: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    // Every app is a process of its own, and two may save at once
    let new = to.with_extension(format!("{}.new", std::process::id()));
    let write = || -> std::io::Result<()> { let mut f = std::fs::File::create(&new)?; f.write_all(b)?; f.sync_all()?; drop(f); std::fs::rename(&new, to) };
    write().inspect_err(|_| { let _ = std::fs::remove_file(&new); })
}
/// What of a value `ok` can read. Parts of a wrong kind, from a newer version or a hand that slipped, are left out, and only those.
fn sound(v: serde_json::Value, ok: &dyn Fn(serde_json::Value) -> bool) -> Option<serde_json::Value> {
    use serde_json::Value::*;
    if ok(v.clone()) { return Some(v); }
    let v = match v {
        Object(o) => Object(o.into_iter().filter_map(|(k, x)| sound(x, &|x| ok(Object([(k.clone(), x)].into_iter().collect()))).map(|x| (k.clone(), x))).collect()),
        Array(l) => Array(l.into_iter().filter_map(|x| sound(x, &|x| ok(Array(vec![x])))).collect()),
        _ => return None,
    };
    ok(v.clone()).then_some(v)
}

/// Options that are part of a shared look. Nothing that starts programs, reaches outside, or says something about the user.
fn shared(o: &Opt) -> bool { matches!(o.page, "look" | "wall" | "desk" | "bar" | "dock" | "launcher") && !matches!(o.key, "look_apps" | "look_consoles" | "find_files" | "find_settings" | "win_key" | "wall_auto" | "wall_web" | "wall_live" | "wall_live_battery" | "wall_template") && !matches!(o.kind, Words(..)) }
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
    // It may be a template that no longer exists
    let mut m = m;
    let mut old = Config::default();
    for (k, v) in &m { old.put(k, v); }
    if m.get("design").is_none_or(|d| templates::find(d).is_none()) { old.mend(); m.insert("style".into(), old.get("style").into()); }
    let design = old.get("design").to_string();
    let mut l: Vec<(&'static str, String)> = vec![("design", design)];
    for o in OPTIONS.iter().filter(|o| shared(o) && o.key != "design") { l.push((o.key, m.get(o.key).filter(|v| valid(o, v)).cloned().unwrap_or(if o.key == "theme" { "dark" /* the default when that was not written down */ } else { o.normal }.into()))); }
    if let Some(n) = m.get("seed").and_then(|v| v.parse::<u32>().ok()) { l.push(("seed", n.to_string())); }
    Ok(l)
}

/// The desktop was never started, and nobody has chosen a look for it
pub fn first_time() -> bool { !cfg().chosen("design") }
fn file() -> PathBuf { home().join("settings.json") }
/// Tests get a folder of their own, they must never read or write the user's
pub fn home() -> PathBuf {
    #[cfg(test)]
    {
        // What earlier test programs left behind: their number stands in the name, and they have ended
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(id) = n.strip_prefix("hyper-").or(n.strip_prefix("Hyper.Test.")).and_then(|n| n.split(['-', '.']).find_map(|p| p.parse::<u32>().ok())) else { continue };
            if crate::sys::procs::open(id, windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION).is_none() { let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) }; }
        });
    }
    if crate::DRY { return std::env::temp_dir().join(format!("hyper-home-{}", std::process::id())); }
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Hyper Desktop")
}

thread_local!(static NOW: RefCell<Rc<Config>> = RefCell::new(Rc::new(Config::load())));
pub fn cfg() -> Rc<Config> { NOW.with(|c| c.borrow().clone()) }
pub fn reload() { if !crate::DRY && let Some(n) = Config::read() { NOW.with(|c| *c.borrow_mut() = Rc::new(n)); } }
/// Rereads the file first: the shell and the settings window both write it
pub fn change(f: impl FnOnce(&mut Config)) {
    // Two of our programs that save at the same moment: one after the other, or the second would undo the first
    let _one = (!crate::DRY).then(Turn::wait);
    let old = if crate::DRY { (*cfg()).clone() } else { Config::read().unwrap_or_else(|| (*cfg()).clone()) };
    let mut new = old.clone();
    f(&mut new);
    new.part();
    if new != old && !crate::DRY && let Err(e) = new.save() { crate::log(&format!("settings not saved: {e}")); }
    NOW.with(|c| *c.borrow_mut() = Rc::new(new));
}

/// Held while the file is read, changed and written
struct Turn(windows::Win32::Foundation::HANDLE);
impl Turn {
    fn wait() -> Option<Turn> { use windows::Win32::System::Threading::*; unsafe { let m = CreateMutexW(None, false, windows::core::w!("Hyper.SettingsFile")).ok()?; WaitForSingleObject(m, 3000); Some(Turn(m)) } }
}
impl Drop for Turn { fn drop(&mut self) { unsafe { let _ = windows::Win32::System::Threading::ReleaseMutex(self.0); let _ = windows::Win32::Foundation::CloseHandle(self.0); } } }

pub fn wear(c: Config) { NOW.with(|n| *n.borrow_mut() = Rc::new(c)); }
#[cfg(test)]
pub fn set_for_test(key: &str, value: &str) {
    let mut c = (*cfg()).clone();
    // Any test in another template
    let other = std::env::var("AB_DESIGN").ok();
    let value = other.as_deref().filter(|_| key == "design").unwrap_or(value);
    // Everything as it is by default, with Start as a list
    if (key, value) == ("design", "clean") { c.set("design", "linux"); c.dress(&templates::Template { id: "clean", name: "", about: "", linux: false, sets: &[("style", "clean")] }); } else { c.set(key, value); }
    NOW.with(|n| *n.borrow_mut() = Rc::new(c)); }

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
            (&[("design", "win11")], "dock", "on", true),
            (&[("design", "win11")], "bar_windows", "off", true),
            (&[("design", "win11")], "bar_edge", "top", false),
            (&[("design", "win11")], "design", "linux", false),
            (&[("design", "linux")], "dock_size", "48", false),
        ] { assert_eq!(of(there).clash(key, value).is_some(), no, "{there:?}: {key} {value}"); }
        for t in templates::TEMPLATES { let mut c = of(&[("design", t.id)]); let was = c.get("bar_edge").to_string(); c.part(); assert_eq!(c.get("bar_edge"), was, "{}", t.id); }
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
        for (k, v) in [("design", "linux"), ("colors", "nord"), ("material", "frost"), ("wall", "waves"), ("dock_size", "48"), ("bar_stats", "off"), ("autostart", "on"), ("win_key", "windows")] { c.set(k, v); }
        c.wall_seed = 77;
        c.pins = Some(vec!["Somebody.App".into()]);
        let s = c.look_code();
        assert!(s.starts_with("AB1-") && s.len() < 900, "{s}");
        let l = read_look(&format!("  {s}\n")).unwrap();
        let mut d = Config::default();
        for (k, v) in &l { if *k == "seed" { d.wall_seed = v.parse().unwrap(); } else { d.set(k, v); } }
        for o in OPTIONS.iter().filter(|o| shared(o)) { assert_eq!(d.get(o.key), c.get(o.key), "{}", o.key); }
        assert_eq!((d.wall_seed, d.on("autostart"), d.get("win_key"), d.pins.is_none()), (77, false, "ours", true));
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
    /// "Keep Hyper-Suite light" takes nothing away for good
    #[test]
    fn light_and_back() {
        let mut c = Config::default();
        c.set("motion", "quick"); c.set("wall_live", "on");
        let before = c.options.clone();
        c.pick("lean", "on");
        assert!(LEAN.iter().all(|(k, v)| c.get(k) == *v && option(k).is_some_and(|o| valid(o, v))));
        // Pressed twice, and one of them changed by hand
        c.pick("lean", "on");
        c.pick("motion", "full");
        c.pick("lean", "off");
        assert_eq!((c.get("motion"), c.get("wall_live"), c.chosen("dock_zoom")), ("full", "on", false));
        c.set("motion", "quick");
        c.options.remove("lean");
        assert_eq!(c.options, before);
        assert!(c.lean_before.is_empty());
    }
    #[test]
    fn nonsense_in_the_file_falls_back() {
        let c: Config = serde_json::from_str(r#"{"options":{"theme":"pink","bar_height":"9999"},"unknown":1}"#).unwrap();
        assert_eq!(c.get("theme"), "system");
        assert_eq!(c.num("bar_height"), 36.0);
        assert!(Config::of("").is_none() && Config::of("{ broken").is_none() && Config::of("[]").is_none());
        // A setting that is gone since, as 2.1.0 wrote it, does not make the file a damaged one
        let (c, whole) = Config::of(r#"{"options":{"theme":"light"},"music":{"size":[900,600,false],"rests":false}}"#).unwrap();
        assert!(whole && c.music.size == Some((900, 600, false)) && c.get("theme") == "light");
    }
    /// One wrong value costs that value and nothing else, however deep it is
    #[test]
    fn one_wrong_value_takes_nothing_along() {
        let mut c = Config::fresh();
        for (k, v) in [("motion", "quick"), ("corners", "soft")] { c.set(k, v); }
        c.locked = vec!["a".into(), "b".into()];
        c.wall_seed = 7;
        c.notepad = Notepad { letters: Some(15), numbers: Some(true), size: Some((800, 600, true)), ..Default::default() };
        c.board.sounds = vec![Noise { name: "One".into(), ..Default::default() }, Noise { name: "Two".into(), loud: 50, ..Default::default() }];
        let v = serde_json::to_value(&c).unwrap();
        let of = |f: &dyn Fn(&mut serde_json::Value)| { let mut v = v.clone(); f(&mut v); Config::of(&v.to_string()).unwrap() };
        assert!(of(&|_| {}) == (c.clone(), true));
        let (d, whole) = of(&|v| { v["wall_seed"] = (-1).into(); v["options"]["motion"] = 5.into(); v["notepad"]["letters"] = "large".into(); v["notepad"]["size"][2] = 3.into(); v["locked"][0] = serde_json::Value::Null; v["board"]["sounds"][0]["loud"] = "x".into(); });
        assert!(!whole);
        assert_eq!((d.wall_seed, d.get("motion"), d.get("corners"), &d.locked[..], d.notepad.letters, d.notepad.numbers, d.notepad.size), (0, "full", "soft", &["b".to_string()][..], None, Some(true), None));
        assert_eq!(d.board.sounds.iter().map(|s| (s.name.as_str(), s.loud)).collect::<Vec<_>>(), [("One", 100), ("Two", 50)]);
    }
    /// Two programs that save at the same moment: the second waits for the first
    #[test]
    fn one_after_the_other() {
        let first = Turn::wait();
        let t = std::time::Instant::now();
        let second = std::thread::spawn(move || { let _turn = Turn::wait(); t.elapsed().as_millis() });
        std::thread::sleep(std::time::Duration::from_millis(250));
        drop(first);
        assert!((240..2900).contains(&second.join().unwrap()));
    }
    #[test]
    fn a_file_is_there_as_a_whole_or_not_at_all() {
        let d = std::env::temp_dir().join(format!("hyper-whole-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        write_whole(&d.join("a.json"), b"one").unwrap();
        write_whole(&d.join("a.json"), b"two").unwrap();
        assert_eq!(std::fs::read(d.join("a.json")).unwrap(), b"two");
        // A folder stands in the way: the error is told, and nothing is left beside it
        std::fs::create_dir(d.join("b.json")).unwrap();
        assert!(write_whole(&d.join("b.json"), b"x").is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Somebody new: nothing starts, nothing is asked for on the internet, nothing about them is written down, and Windows stays as it is
    #[test]
    fn a_new_user_is_left_alone() {
        let c = Config::fresh();
        for k in ["desktop", "autostart", "updates", "weather", "w_weather", "wall_auto", "wall_web", "history", "clips", "look_consoles", "look_wallpaper", "files_pick", "boost", "idle", "own_text"] { assert!(!c.on(k), "{k}"); }
        assert_eq!((c.get("theme"), c.get("key_files"), c.get("wall"), c.get("pointers")), ("system", "off", "own", "own"));
        // As it is read again, still somebody new
        let mut c = c;
        c.pick("motion", "quick");
        let d = Config::of(&serde_json::to_string(&c).unwrap()).unwrap().0;
        assert!(d == c && !d.chosen("design") && d.own.is_empty() && !d.on("desktop"));
    }
    /// Files from 2.1.0 and before keep every value, the ones nobody ever chose too
    #[test]
    fn who_comes_from_before_keeps_everything() {
        let c = Config::of(r#"{"options":{"design":"linux","bar_height":"40","autostart":"on"},"seen_news":"2.1.0"}"#).unwrap().0;
        for (k, v) in BEFORE { assert_eq!(c.get(k), v, "{k}"); }
        assert_eq!((c.get("bar_height"), c.on("autostart"), c.on("updates")), ("40", true, false));
        // Chosen by hand stays chosen, and what cannot be read is as it was then
        let c = Config::of(r#"{"options":{"design":"win11","theme":"light","wall_web":"off","key_files":"always","history":"?"}}"#).unwrap().0;
        assert_eq!((c.get("theme"), c.get("wall_web"), c.get("key_files"), c.get("history"), c.on("desktop")), ("light", "off", "always", "on", true));
        // An option that no longer exists does no harm
        assert_eq!(Config::of(r#"{"options":{"spice_updates":"on","bar_height":"40"}}"#).unwrap().0.get("bar_height"), "40");
        // Only once: what is switched off later stays off
        let mut c = c;
        c.pick("desktop", "off");
        assert!(!Config::of(&serde_json::to_string(&c).unwrap()).unwrap().0.on("desktop"));
        // A look from then without a word about light and dark
        let text = r#"{"design":"linux"}"#;
        let l = read_look(&format!("AB1-{}-{}", crate::sys::web::base64(text.as_bytes()), &crate::sys::web::hex(&crate::sys::web::sha1(text.as_bytes()))[..6])).unwrap();
        assert!(l.contains(&("theme", "dark".into())));
    }
}
