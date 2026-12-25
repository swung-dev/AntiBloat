# AntiBloat

A light desktop and an exact debloater for Windows 11, in one program of 3 MB.

![The desktop in the Linux look, with two Discord calls in the panel](docs/images/desktop.png)

**[Download the latest version](https://github.com/swung-dev/AntiBloat/releases/latest)**, unpack it anywhere and open `AntiBloat.exe`. Nothing is removed from Windows until you say so. Close AntiBloat, and the Windows taskbar is back.

Windows may say "Windows protected your PC", because the file is not signed yet: *More info*, then *Run anyway*.

## What it does

### Debloat, with a way back

![The page Debloat](docs/images/debloat.png)

177 entries in three levels, from ads and telemetry to apps, services and small settings. Among them is what [Win11Debloat](https://github.com/Raphire/Win11Debloat) offers for Windows 11. Every change is shown before it is made, noted with its old value, read back afterwards, and can be undone on its own. Updates, the firewall and Defender's protection are out of reach, and a test holds the catalogue against that list.

### A desktop of its own

![The desktop in the light look, with Start and the panel](docs/images/light.png)

- **Two looks:** *Clean* is the default. *Linux* has a small dock that grows out of the edge of the screen and a panel that drops from the top bar. Every part can be changed.
- **Start in groups:** Chat, Games, Internet, Music and so on. Uninstallers, manuals and links are left out; the search finds them.
- **Panel:** time, load, music, a mixer for every app, and your calls.
- **Light and dark:** also for Windows and every app that listens. Light turns the brightness of your wallpaper round and keeps its colours.

### Discord calls without opening Discord

Who is in the call, who speaks, mute, deafen, leave. A right click on somebody opens the menu Discord has for them: volume, mute and the rest. Discord, Canary and PTB can each be in a call; they stand next to each other. Discord stays where it is, also when it is minimised.

It is read from the window of Discord the way a screen reader does it. No token, no account, no key, and nothing is sent anywhere.

### Files, viewer and Task Manager

| | |
|---|---|
| ![Files](docs/images/files.png) | ![Task Manager](docs/images/tasks.png) |
| **Files:** tabs, search, previews, undo, drag and drop. Windows' own copy engine does the copying. Type `cmd` into the path, and it opens in that folder. | **Task Manager:** all pages of the one in Windows and more. Each process says what it is for, and the order stands still while the pointer is on the table. |
| ![Viewer](docs/images/viewer.png) | ![Music](docs/images/music.png) |
| **Viewer:** pictures, videos and music. The arrow keys go through the folder in the order Files shows. | **Music:** what plays, whichever player it is. With [Spicetify](https://spicetify.app) in Spotify also likes, the queue and lyrics. |

### What is not in it

No Windhawk, browser engine, account or telemetry. No code in other programs either, unless you switch on *Windows' own parts as well* (Settings, Look). Then a small library gives File Explorer, right click menus and quick settings the same look. It is off at first, because the protection of some games objects to such things.

## Use

Settings: right click on the bar, or the gear in the launcher. To install it: Settings, AntiBloat, Install. No administrator rights needed for that.

| Key | Opens |
|---|---|
| Windows key | Launcher |
| Alt + Space | Panel |
| Ctrl + E | Search (Linux template) |
| Ctrl + Shift + Esc | Task Manager |
| Ctrl + T | Files. Not in browsers, editors and games, where the key means something else |
| Shift + Left / Right | Next desktop (Linux template) |

All of them can be changed or turned off under Keys.

In Files: Ctrl + T new tab, Ctrl + W close, Ctrl + L path (a program such as `cmd` typed there starts in this folder), Ctrl + F search (Enter looks in all folders below), F2 rename, F11 whole screen, Ctrl + Z undo (also after dragging), Ctrl + H hidden files, Alt + arrows back, forward and up.

The icons of running apps are behind the arrow at the lower right. Shift + right click on one of them hides it or moves it to another group.

No taskbar? Ctrl + Shift + Esc, Run new task, `AntiBloat.exe --restore`.

In the viewer: left and right arrow for the previous and next file, Space play or pause, up and down volume, mouse wheel zoom (volume for videos and music), + and - zoom, 0 fit, 1 real size, R turn, H mirror, G small pictures, I details, M mute, L repeat, Ctrl + arrows five seconds, F11 whole screen, F5 slideshow, Del recycle bin, Esc close.

In Task Manager: just type to search, arrows, Del ends, Shift + Del with everything it started, Ctrl + 1 to 7 for the pages, Ctrl + N new task, F5 look again.

## Where it keeps things

| Place | What |
|---|---|
| `%APPDATA%\AntiBloat` | Settings, log, the turned wallpaper, and what light and dark have changed (`before.json`) |
| `usage.json` there | How long apps were used, for 31 days. Settings, AntiBloat switches it off |
| `spotify` there | The pages of Spotify as they were before Spicetify |
| `%LOCALAPPDATA%\AntiBloat\look` | The library for Windows' own parts, only if that is switched on |
| `C:\ProgramData\AntiBloat` | The journal with all old values. Only administrators can write to it |

## Build

Rust 1.100 and the Windows SDK. `cargo build --release` makes the program, `release.ps1` also packs the zip.

- `cargo test` checks the catalogue against the list of parts that must never be touched (`src/debloat/never.rs`), and makes and undoes every registry change on a play registry.
- `cargo test hold -- --ignored` clicks and types at random in every window, on a desktop nobody sees, with everything that reaches outside switched off.
- `cargo test real_run -- --ignored` makes real changes to your account and takes them back.
- The Discord part is tested against a page built like Discord (`src/sys/discord/standin.html`) in Electron: set `AB_BROWSER` to an `electron.exe`.

| Place | What |
|---|---|
| `catalog/catalog.txt` | The debloat entries. The first lines explain the format |
| `catalog/kinds.txt` | The groups of apps in Start |
| `look/` | The library for Windows' own parts, and its rules |
| `src/shell`, `src/files`, `src/viewer`, `src/tasks`, `src/settings` | The windows |
| `src/debloat` | The engine, the journal and the undo |
| `src/sys` | Everything that asks Windows, Spotify or Discord |

## Limits

Made for Windows 11 on Intel and AMD PCs. Not tested yet: several screens, laptops, and removing Edge or OneDrive. A new version of Discord can rename a part of its page; then the call page says "Not in a call" until AntiBloat follows.

## Licence

[MIT](LICENSE). The catalogue was compared with [Win11Debloat](https://github.com/Raphire/Win11Debloat), [WinUtil](https://github.com/ChrisTitusTech/winutil) and [Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows), all under the MIT licence. What was taken over is in [THIRD-PARTY.md](THIRD-PARTY.md).

AntiBloat does not belong to Microsoft, Discord or Spotify.
