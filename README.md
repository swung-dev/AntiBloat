<div align="center">

<img src="assets/antibloat.png" width="96" alt="">

# AntiBloat

A lightweight desktop shell and debloater for Windows 11. One exe, about 4 MB.

[![Release](https://img.shields.io/github/v/release/swung-dev/AntiBloat?color=ff6b1a&label=release)](https://github.com/swung-dev/AntiBloat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/swung-dev/AntiBloat/total?label=downloads)](https://github.com/swung-dev/AntiBloat/releases)
[![Licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

[Install](#install) · [Debloat entries](docs/DEBLOAT.md) · [Architecture](docs/ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

<img src="docs/images/desktop.jpg" alt="Desktop with the Music page open">

</div>

AntiBloat replaces the taskbar and Start menu with its own bar, dock and launcher, and comes with a file manager, a text editor, an image viewer and a task manager. The debloater removes ads, telemetry, AI features and preinstalled apps, and can undo every change.

It's written in Rust and uses Direct2D. There is no Electron, no web view, no account and no telemetry.

## Install

### Build from source

This is what I recommend, since the debloater changes system settings and you can read what it does first. SmartScreen also doesn't complain about something you built yourself.

```powershell
winget install --exact --id Git.Git      # if you don't have Git
git clone https://github.com/swung-dev/AntiBloat
cd AntiBloat
.\build.cmd -Install
.\dist\AntiBloat.exe
```

`build.cmd -Install` gets Rust and the C++ build tools through winget if they're missing. That is a download of several GB, so the first build takes a while. After that it's one to three minutes.

To keep it, open Settings > AntiBloat > Install. This doesn't need admin rights. To update, run `git pull` and `.\build.cmd`, then install again.

`.\build.cmd -Test` runs the test suite before building. The tests run on a hidden desktop and don't change your system.

<details>
<summary>Build problems</summary>

| Error | Fix |
|---|---|
| `winget` is not recognized | Install *App Installer* from the Microsoft Store, or install [Rust](https://rustup.rs) and the [Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (*Desktop development with C++*) manually |
| Tools are still missing after `-Install` | Open a new terminal and run `.\build.cmd` again |
| `linker link.exe not found` | The C++ workload is missing, run `.\build.cmd -Install` |
| `rustc 1.x is not supported` | `rustup update` |
| Access denied to `dist\AntiBloat.exe` | It's still running. Right click the bar and quit |

`cargo build --release` works too.
</details>

### Download

Get the zip from the [latest release](https://github.com/swung-dev/AntiBloat/releases/latest), unpack it and run `AntiBloat.exe`. It isn't signed, so SmartScreen will warn you: *More info* > *Run anyway*. The SHA-256 is in the release notes.

```powershell
Get-FileHash .\AntiBloat-1.25.1.zip
```

Nothing is removed from Windows until you start the debloater yourself. If you quit AntiBloat, the normal taskbar comes back.

## Debloater

<img src="docs/images/debloat.png" alt="Debloater" width="820">

There are [262 entries](docs/DEBLOAT.md). Pick a level, then change whatever you want:

| Level | |
|---|---|
| Light | Ads, suggestions, telemetry. No feature stops working |
| Recommended | Also AI, widgets and preinstalled apps hardly anyone opens |
| Strong | Also background services and features some people use |
| Maximum | Also apps and conveniences you might miss |
| X-Lite | What Windows X-Lite removes: also Edge, the built-in apps, Gaming Services, indexing, Defender, SmartScreen, UAC and updates. Not recommended for most people |

- Every entry says what you lose. Entries that can break something are red and need a second confirmation. Only X-Lite includes them.
- The previous value of each setting is saved, and undo restores exactly that value.
- Things you use are left alone, for example the Xbox services if you play Xbox games, or the print spooler if you have a printer.
- What it switches off also stops right away: services, leftovers of removed apps and helper processes. Processes that Windows needs and programs with an open window are never ended.
- Each change is read back after it was made. You get a list of what didn't work.
- After a Windows update, AntiBloat tells you what came back.
- The firewall and the update services are never touched. There's a test for that.
- Defender's real-time protection, SmartScreen and UAC can be turned off and updates can be paused, but I recommend keeping all of them on. They need an extra confirmation, and a setup file can't include them. For Defender you have to turn off Tamper Protection in Windows Security yourself first.

<img src="docs/images/careful.png" alt="Second confirmation for red entries" width="820">

The settings come from Microsoft's [policy documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-configuration-service-provider) and from comparing Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI, CrapFixer, privacy.sexy, Winhance, Optimizer, Atlas, ReviOS and the feature list of X-Lite. Registry tweaks that only claim to improve performance aren't included.

There are also pages for leftovers of uninstalled programs, app permissions, autostart, and a setup file to repeat everything on another PC.

**Clean up** covers 20 places: temporary files, logs and old updates of Windows, caches of all browsers and of programs like Discord and Spotify, game launchers, driver installers, and downloads of npm, pip or cargo. Passwords, cookies, history and chats stay, programs that are open are left out, and crypto wallets and password managers are never touched. Your own files are never part of it. You can look through old installers, large files and duplicates yourself, and what you tick goes to the Recycle Bin. There's no registry cleaner, because those don't free anything worth the risk.

**Get apps** installs about 200 programs through winget, one by one or as a set (Basics, Gaming, Code, Create, AI). Claude and ChatGPT come with their command line tools, Claude Code and Codex.

## Desktop

<img src="docs/images/templates.jpg" alt="Fifteen templates: WinLix, TempleOS, DOS, Commodore 64, Amiga, Macintosh, NeXTSTEP, Windows 95, CDE, BeOS, Windows XP, Mac OS X, Windows 7, Hyprland, Ubuntu" width="820">

- 32 templates: your PC like TempleOS, Windows 95, NeXTSTEP, macOS or Ubuntu, and room for your own (see below)
- 47 colour themes: Catppuccin, Nord, Gruvbox, Everforest, Rosé Pine, Tokyo Night, Dracula and those of 28 systems, or any colour of your own. They reach everything, or only the accents if you want black to stay black
- Bar at the top or bottom, whole, floating or in pieces, with the clock at the side or in the middle, workspaces as dots or numbers, media, tray, weather, load, or the output of your own script
- Start in groups, as a narrow list, in two columns, as tiles or with large icons
- Dock at the bottom or the sides, floating or from corner to corner, with names, a clock, previews, folders, unread counts and drag and drop
- Dark and light mode by hand or by time, also for Windows and other apps
- Live activities in the bar for timers, volume, file copies, and microphone or camera use
- Window overview, Alt + Tab replacement, snap zones, hot corners
- Scenes that switch look, volume, VPN and open apps together
- Snipping tool: rectangle, window, whole screen or freehand, copied and saved at once, with an editor. Also OCR, colour picker, ruler and screen recording
- Share your setup as one line of text

### Templates

| | |
|---|---|
| **Ours** | WinLix |
| **Eighties** | TempleOS, DOS, Commodore 64, Amiga, Atari, Macintosh, Unix terminal |
| **Nineties** | NeXTSTEP, Windows 95, OS/2 Warp, CDE, IRIX, BeOS, Mac OS 8, Plan 9 |
| **2000s** | Windows 2000, Windows XP, Mac OS X, Windows 7, Windows 8 |
| **Linux** | GNOME, Ubuntu, Plasma, Linux Mint, elementary, Hyprland, i3, Kali |
| **Today** | Windows 11, macOS, ChromeOS |

Each one is arranged and drawn like the system it is named after: raised buttons and a narrow Start list for Windows 95, a column of tiles and black title bars for NeXTSTEP, menus in the bar and the close box at the left for the Macintosh, boxes of characters for TempleOS and DOS. Colours, fonts, icons, window buttons and a wallpaper come with it, also in Files, Notepad, Task Manager and the settings. Title bars of other programs take on the colours, unless they draw their own.

Your wallpaper is noted and comes back. Your apps stay as they are. In Settings > *Templates* every one has a preview, or type its name in Start. Edges, window buttons, icon styles and everything else can also be chosen on their own.

Save your own under a name, change it, copy it as one line of text for another PC. *Go back* returns to what you had before you tried a template, even after looking through several.

They are drawn from scratch in the style of those systems. They contain no code, pictures or fonts from them, and AntiBloat is not connected with their makers.

### Wallpapers

<img src="docs/images/walls.jpg" alt="Generated wallpapers: black hole, planet, rings, moon, liquid metal, silk, mountains, dunes, smoke, particles, ridges" width="820">

AntiBloat can pick your wallpaper and change it every few minutes, hours or days. With the dark theme you get black ones, with the light theme white ones. Choose from 18 categories like anime, nature, space, cyberpunk, Japan or cars, or add your own search. The tags of each picture are checked, so that anime is anime and nature is nature. They come from [wallhaven.cc](https://wallhaven.cc), SFW only. If you'd rather stay offline, your graphics card draws eleven kinds of its own.

Or pick one yourself: *Browse* shows the most liked pictures of each category, has a search, and keeps your favourites and the last twelve.

Turn on *Animated* and they move. Pictures get depth that follows the pointer, and an effect that suits them: rain, snow, petals, embers, stars, fireflies, water, mist or neon. Generated ones are animated scenes. You can also play a video or a folder of videos.

If you own Wallpaper Engine on Steam, what you have from its Workshop appears under *Browse*, sorted into the same categories. Videos play, and scenes are shown as a picture with an effect. Websites and programs as wallpapers aren't supported.

All of this runs in its own process with 8 to 24 pictures a second, more only while the pointer moves it. It stands still while windows cover the desktop, in games, when the processor is busy, after three minutes without input, when the PC is locked and on battery.

Your previous wallpaper is restored when you turn this off or quit.

### Widgets

<img src="docs/images/things.jpg" alt="Clock, weather, song with lyrics, photo and countdown on the wallpaper" width="820">

Clock, song and lyrics, weather, calendar, load, photos, countdown, notes and an audio visualiser. All off by default.

### Start

<img src="docs/images/start.png" alt="Start as a calculator and emoji picker" width="820">

| Input | Result |
|---|---|
| `15% of 80`, `5 ft in cm`, `14:30 + 95 min`, `days until 24 dec` | The answer, Enter copies it |
| `10 min`, `pizza 12 min` | Timer |
| `nord`, `desktop dots`, `theme light` | AntiBloat's own settings |
| `lock`, `next song`, `mute`, `restart` | Runs the command |
| `:heart`, `:rocket`, `:euro` | Emoji and symbols |
| `yt cats`, `gh rust`, `w berlin` | Web search |
| `vpn malmö` | Changes the Mullvad location |
| `note buy milk` | Quick note |
| `clip`, `snip` | Clipboard history (off by default) and text snippets |

### Music, Discord, Mullvad

<img src="docs/images/music.png" alt="Music page with visualiser" width="620">

The panel drops down from the bar. The Music page works with any player. With [Spicetify](https://spicetify.app) it also controls Spotify's volume and shows likes, queue and lyrics.

<img src="docs/images/calls.png" alt="Two Discord calls in the panel" width="620">

The Call page shows who is in your Discord call and lets you mute, deafen, leave or change someone's volume. It reads Discord's window through UI Automation, the interface screen readers use. No token is involved.

<img src="docs/images/mullvad.png" alt="Mullvad page" width="620">

If you use Mullvad, you can connect and switch locations without opening its app.

## Apps

<table>
<tr>
<td width="50%"><img src="docs/images/files.png" alt="Files"></td>
<td width="50%"><img src="docs/images/notepad.png" alt="Notepad"></td>
</tr>
<tr>
<td><b>Files</b>: tabs, split view, search, previews, undo, batch rename, duplicate finder, disk usage map</td>
<td><b>Notepad</b>: over 40 languages, multiple cursors, regex search, command palette, Markdown preview, diff. Opens a 300 MB file in half a second and restores unsaved tabs</td>
</tr>
<tr>
<td><img src="docs/images/tasks.png" alt="Task Manager"></td>
<td><img src="docs/images/viewer.png" alt="Viewer"></td>
</tr>
<tr>
<td><b>Task Manager</b>: everything Windows' has, plus network connections and a page that explains why the PC is slow</td>
<td><b>Viewer</b>: images, video and music. Crop and compare</td>
</tr>
</table>

<img src="docs/images/space.png" alt="Disk usage map" width="820">

## Resource use

On an i5-12400 with music playing: 0.05 % CPU, 0.1 % GPU and 24 MB of memory, including the watchdog process that restores the taskbar if AntiBloat crashes. The other windows are separate processes and end when you close them.

## Privacy

AntiBloat makes no connections on its own. These features do, once you turn them on:

| Feature | Connects to |
|---|---|
| Weather | open-meteo.com, with the place you typed in |
| Update checks, for AntiBloat and Spicetify | api.github.com |
| Wallpapers | wallhaven.cc, when AntiBloat chooses them or you open *Browse* |

Settings > *What it touches* lists every change, file and connection.

The option *Windows' own parts as well* loads a DLL into Explorer to theme it. It's off by default. Leave it off if you play games with anti-cheat.

## Shortcuts

| Key | |
|---|---|
| Win | Start |
| Alt + Space | Panel |
| Ctrl + Shift + Esc | Task Manager |
| Ctrl + T | Files, unless the active program uses it |
| Ctrl + E | Search (Linux layout) |
| Shift + Left / Right | Switch desktop (Linux layout) |
| Win + Shift + S | Screenshot, copied and saved. Only if the Snipping Tool is gone |
| Win + V, Win + Tab, Alt + Tab, Print, Win + N | Clipboard history, overview, window switcher, screenshot, note (optional) |

All of them can be changed in Settings > Keys.

<details>
<summary>Files, Notepad, viewer, Task Manager</summary>

**Files:** Space preview, F2 rename (several files: batch rename), F8 split view, F5 / F6 copy / move to the other side, Tab switch side, Ctrl + T new tab, Ctrl + W close, Ctrl + L path, Ctrl + F search, Ctrl + Shift + N new folder, Ctrl + Z undo, Ctrl + H hidden files, Alt + arrows navigate, F11 full screen

**Notepad:** Ctrl + Shift + P commands, Ctrl + P go to file, Ctrl + Shift + F search in files, Ctrl + B folder tree, Ctrl + F find, Ctrl + H replace, Ctrl + G go to line, Ctrl + D select next match, Alt + F3 select all matches, Ctrl + click add cursor, Alt + drag column selection, Alt + Up / Down move line, Ctrl + Shift + D duplicate, Ctrl + Shift + K delete line, Ctrl + J join lines, Ctrl + / comment, Ctrl + Shift + T reopen tab, F8 diff, F9 Markdown preview, Ctrl + M minimap, Alt + Z word wrap, F5 date and time, F11 full screen

**Viewer:** arrows previous / next, Space play, + / - / wheel zoom, 0 fit, 1 actual size, R rotate, H flip, X crop, C compare, G thumbnails, I details, M mute, L loop, F5 slideshow, F11 full screen, Del recycle

**Task Manager:** type to search, Del end task, Shift + Del end process tree, Ctrl + 1 to 9 pages, Ctrl + N run

</details>

## FAQ

<details>
<summary>The taskbar is gone and AntiBloat isn't running</summary>

Press Ctrl + Shift + Esc, choose *Run new task* and enter the full path of `AntiBloat.exe` followed by `--restore`, or just `explorer.exe`.
</details>

<details>
<summary>How do I uninstall it?</summary>

If you want your Windows changes reverted, do that first in Settings > *History and undo*. Then quit AntiBloat from the bar's context menu and uninstall it like any other app.
</details>

<details>
<summary>Where are the files?</summary>

| Path | Content |
|---|---|
| `%APPDATA%\AntiBloat` | Settings, log, notes, snippets, wallpapers, app usage, unsaved Notepad tabs |
| `C:\ProgramData\AntiBloat` | Journal of the debloater, writable by administrators only |
| `%LOCALAPPDATA%\Programs\AntiBloat` | The program, if installed |
</details>

<details>
<summary>Files can't change anything in Documents or Pictures</summary>

Controlled folder access is on. Allow AntiBloat in Windows Security > *Ransomware protection*.
</details>

## Known limits

- Windows 11 on x64 only
- Not tested yet with several monitors, HDR or on laptops
- Removing Edge and OneDrive is implemented, but hasn't been tried on a real PC
- Windows of elevated programs can't be moved
- The Call page depends on Discord's page structure and can break with a Discord update

Bug reports are welcome in the [issues](https://github.com/swung-dev/AntiBloat/issues/new/choose). See [CONTRIBUTING.md](CONTRIBUTING.md) if you want to work on it.

## Licence

[MIT](LICENSE). Third party components are listed in [THIRD-PARTY.md](THIRD-PARTY.md). Not affiliated with Microsoft, Discord, Spotify, Mullvad, wallhaven or Wallpaper Engine.
