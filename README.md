<div align="center">

<img src="assets/antibloat.png" width="96" alt="">

# AntiBloat

**A light desktop and an exact debloater for Windows 11, in one program of 4 MB.**

[![Release](https://img.shields.io/github/v/release/swung-dev/AntiBloat?color=ff6b1a&label=release)](https://github.com/swung-dev/AntiBloat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/swung-dev/AntiBloat/total?label=downloads)](https://github.com/swung-dev/AntiBloat/releases)
[![Licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

[Build it](#build-it-from-source-recommended) · [Download](https://github.com/swung-dev/AntiBloat/releases/latest) · [All debloat entries](docs/DEBLOAT.md) · [How it works](docs/ARCHITECTURE.md) · [Changes](CHANGELOG.md)

<img src="docs/images/desktop.jpg" alt="A desktop in the theme Catppuccin with frosted glass and the page Music">

</div>

## Start

**I recommend building AntiBloat from source.** It changes deep settings of your PC, so you should be able to see what it does. You run exactly the code you can read here, and Windows shows no warning for a program you built yourself. One command does the work.

### Build it from source (recommended)

**1. Open a terminal.** Press Windows + X and choose *Terminal*.

**2. Get the source.**

```powershell
winget install --exact --id Git.Git      # only if you do not have Git
git clone https://github.com/swung-dev/AntiBloat
cd AntiBloat
```

Open a new terminal after installing Git. Without Git: click *Code*, *Download ZIP* at the top of this page, unpack it, and open a terminal in that folder.

**3. Build.**

```powershell
.\build.cmd -Install
```

The script looks for Rust and Microsoft's C++ build tools and fetches what is missing with `winget`. Windows asks for permission. The build tools need several gigabytes, and the first run takes a while. Later runs take one to three minutes.

**4. Start it.**

```powershell
.\dist\AntiBloat.exe
```

**5. Keep it.** In AntiBloat go to Settings, AntiBloat, *Install*. You need no administrator rights for that.

**Update later:** `git pull`, then `.\build.cmd` and install again.
**Check it first:** `.\build.cmd -Test` runs about 180 tests before it builds. They change nothing on your PC.

<details>
<summary>The build does not work</summary>

| You see | Do this |
|---|---|
| `winget` is not recognized | Install *App Installer* from the Microsoft Store, or get [Rust](https://rustup.rs) and the [Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (tick *Desktop development with C++*) yourself |
| Rust or the build tools are still missing after `-Install` | Close the terminal, open a new one and run `.\build.cmd` again |
| `linker link.exe not found` | The C++ part of the Build Tools is missing. Run `.\build.cmd -Install` |
| `rustc 1.x is not supported` | Run `rustup update` |
| Access denied to `dist\AntiBloat.exe` | AntiBloat from this folder is still running. Quit it with a right click on its bar |

You can also build with `cargo build --release`. The program is then in `target\release`.
</details>

### Or take the finished program

[Download the zip](https://github.com/swung-dev/AntiBloat/releases/latest), unpack it anywhere and open `AntiBloat.exe`. Windows may say "Windows protected your PC", because the file is not signed: *More info*, then *Run anyway*. Each release has the SHA-256 of its zip. Compare it with:

```powershell
Get-FileHash .\AntiBloat-1.11.0.zip
```

AntiBloat removes nothing from Windows until you press *Start* in the debloater. Quit it, and the Windows taskbar is back.

## Debloat with a way back

<img src="docs/images/debloat.png" alt="The page Debloat" width="820">

AntiBloat has [235 entries](docs/DEBLOAT.md), from ads and telemetry to apps, services and small settings. You pick a level and change what you like:

| Level | What goes |
|---|---|
| **Light** | Ads, suggestions, telemetry. Nothing you use stops working |
| **Recommended** | Also AI, widgets and preinstalled apps that few people open |
| **Strong** | Also background services and features that some people use |
| **Maximum** | Also apps and comforts you may miss. Nothing breaks |

- **Yellow and red.** A yellow line says what you lose. A red one says what can break, for example "You cannot print any more". No level contains a red entry. If you pick one yourself, AntiBloat asks you to confirm it before it starts.
- **Exact undo.** AntiBloat notes your own value before each change and puts that one back, not a "Windows default".
- **It checks your PC first.** If you play Xbox games or own a printer, the levels leave those parts alone and tell you why.
- **It checks itself.** AntiBloat reads each value back from Windows and reports what did not stick.
- **Nothing left behind.** After the uninstaller of a program AntiBloat looks for its folders, shortcuts and lines in autostart. It says why each one belongs to that program, and ticks only what is sure.
- **Who may what.** One page shows which app may use your microphone, camera, location and more, and when it last did.
- **A setup for a new PC.** One file holds what you took out of Windows, your programs and your look. On the new PC you see the list before anything starts.
- **Hard limits.** No entry can switch off updates, the firewall, Defender's protection, SmartScreen or the question for administrator rights. A test fails if one tries.

<img src="docs/images/careful.png" alt="Red entries need a second confirmation" width="820">

**Where the entries come from.** I compared ten open debloaters value by value: Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI, CrapFixer, privacy.sexy, Winhance, Optimizer, Atlas and ReviOS. Then I checked the settings against Microsoft's own [policy documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-configuration-service-provider). What only claims to make a PC faster stayed out.

## A desktop of its own

<img src="docs/images/looks.jpg" alt="Four looks: Islands in Rosé Pine, Classic in Graphite, Islands in Forest with icons in one colour, Linux in Tokyo Night" width="820">

- **Five templates.** *Clean* with large icons, *Linux* with a small dock and a panel from the top, *Islands* with a bar in floating pieces, *Classic* with one bar at the bottom and your windows by name, and *Bare* with nothing until you touch the edge of the screen. You can change each part of all of them.
- **Fourteen themes.** From plain black and white to Catppuccin, Nord, Gruvbox, Everforest, Rosé Pine and Tokyo Night. One press changes the desktop, Files, Notepad with its code, and Task Manager. The colours can also come from your wallpaper or from the song.
- **Frosted glass, clear or paper**, icons in one colour or on tiles, your font, round corners for the whole screen.
- **Wallpapers it paints itself**, in the colours of your theme and the size of your screen. They can follow the light of the day. Your own comes back exactly.
- **Share your look.** Settings, Look copies all of it as one line of text. Paste one from somebody else and you see it before you take it.
- **Live spot.** The middle of the bar shows a timer, the volume, a drive you plug in, or a program that has just entered itself into autostart. An orange or green dot says that something uses your microphone or camera, and which program it is.
- **Dock.** Below, left or right, on one screen or on all. If you like with the Recycle Bin, with folders that show their newest files, and with the number of new messages. Drop files on an icon to open them with that app.
- **Scenes.** *Work*, *Evening*, *Game*: look, volume, VPN and open apps in their places under one name. Leaving a scene puts back what it has changed.
- **Start in groups.** Chat, Games, Internet, Music and more. Start leaves out uninstallers, manuals and links; the search finds them.
- **Right click an app.** You get what the app itself offers, like *New private window* in your browser.
- **Panel.** Time, load, music, a mixer for each app, and your calls.
- **Light and dark.** By hand or by the clock. AntiBloat switches Windows and your apps too. Light turns the brightness of your wallpaper round and keeps its colours.

## Things on the wallpaper

<img src="docs/images/things.jpg" alt="A desktop with a clock, weather, the song and its words, a photo and the days until summer on the wallpaper" width="820">

A clock with five faces, the song and its words, the weather, the month, the load, a photo or a folder of them, the days until something, and your last quick note. They lie below all windows and let every click through. All of them are off until you switch them on.

## Windows

- **Overview.** All open windows as live pictures. Type to filter them, press W to close one. AntiBloat can take Win + Tab and Alt + Tab for it.
- **Places.** Hold Shift while you drag a window, and drop it on a half, a third or a quarter of the screen.
- **Your order comes back.** AntiBloat can remember where your windows stand, for each set of screens. An app can always open in the same place or stay on top.
- **Keep an eye on it.** Right click an app in the dock: its window becomes a small live picture that stays on top.

## Pictures of the screen

Type `screenshot` in Start, or give the key Print to AntiBloat. Choose a window or an area, draw arrows, boxes and numbers on it, cover what nobody should see, copy it, save it or pin it to the screen. It also reads text out of a picture, with the text recognition of Windows on your PC, picks colours, measures between edges, and films an area as MP4 for up to five minutes.

## Start answers

<img src="docs/images/start.png" alt="Start calculates, and finds emoji" width="820">

| Type | You get |
|---|---|
| `15% of 80`, `5 ft in cm`, `14:30 + 95 min`, `days until 24 dec` | The result. Enter copies it |
| `10 min`, `pizza 12 min` | A timer in the bar |
| `nord`, `desktop dots`, `theme light` | Any switch of AntiBloat, turned right there |
| `lock`, `next song`, `mute`, `restart` | It is done. What ends your work asks twice |
| `:heart`, `:rocket`, `:euro` | Emoji and signs, put where you write |
| `yt cats`, `gh rust`, `w berlin` | A search on that site, in your browser |
| `note buy milk` | Kept as a quick note |
| `clip`, `snip` | What you copied, and texts you need again. The clipboard history is off until you switch it on, stays in memory, and never keeps what password managers copy |

## Music you can see

<img src="docs/images/music.png" alt="The page Music with bars that stand on the line of the song" width="620">

The bars stand on the line of the song and move with its real sound. AntiBloat listens to your player alone, never to the microphone, and only while you look. There is a wave and a ring around the cover too. Press the cover and the music gets the whole page.

It works with any player. With [Spicetify](https://spicetify.app) in Spotify you also get likes, the queue and lyrics.

## Mullvad without opening Mullvad

<img src="docs/images/mullvad.png" alt="The panel for Mullvad with countries, cities and servers" width="620">

A small lock in the bar shows where you are connected. Press it, type `mal`, press Enter, and you are in Malmö. AntiBloat asks Mullvad's own command line tool, so the Mullvad app does not have to run. Your account, lockdown mode and DNS are never touched, and your address and place are written down nowhere.

## Discord calls without opening Discord

<img src="docs/images/calls.png" alt="Two Discord calls in the panel" width="820">

See who is in the call and who speaks. Mute, deafen or leave. Right click somebody for the menu Discord has for them, with volume and mute. If Discord, Canary and PTB are each in a call, you see them side by side. Discord stays in the background, also minimised.

AntiBloat reads the window of Discord the way a screen reader does. It uses no token, no account and no key, and sends nothing anywhere.

## Notepad for text and code

<img src="docs/images/notepad.png" alt="Notepad with a Rust file" width="820">

- **Opens anything.** 300 MB with 4.5 million lines are there in half a second and scroll like a page. Encoding and line ends stay as they were.
- **Reads code.** Colours for over 40 languages, also for scripts and styles inside of HTML. Brackets show their partner.
- **Edits like a code editor.** Several carets at once, moving and doubling lines, comments with one key, search and replace with patterns.
- **Finds everything.** Ctrl + Shift + P lists every command, Ctrl + P opens a file of the folder by a few letters, Ctrl + Shift + F searches in all of its files.
- **Markdown and comparing.** F9 shows Markdown as a page beside the text. F8 compares with the saved file, and you take over single places with a press.
- **Loses nothing.** Close it, and tabs and unsaved text are there again next time. If another program changes your file, Notepad asks before it writes.

It opens when you start Notepad or open a text file in Files. Your code editor keeps its own files. Settings, Files, *Built-in Notepad* switches it off.

## Files, viewer, Task Manager

<table>
<tr>
<td width="50%"><img src="docs/images/files.png" alt="Files"></td>
<td width="50%"><img src="docs/images/tasks.png" alt="Task Manager"></td>
</tr>
<tr>
<td><b>Files.</b> Tabs, search, previews, undo, drag and drop. It renames many files at once, shows on a map what takes space, finds files that are there twice, and puts two folders side by side. The copying is done by Windows' own engine. Type <code>cmd</code> into the path to open it in that folder.</td>
<td><b>Task Manager.</b> All pages of the one in Windows, and two more: what is slow right now, in plain sentences, and which program is connected where. Each process says what it is for, and the rows stand still while your pointer is on them.</td>
</tr>
<tr>
<td><img src="docs/images/viewer.png" alt="Viewer"></td>
<td><img src="docs/images/light.jpg" alt="The Clean template in the light"></td>
</tr>
<tr>
<td><b>Viewer.</b> Pictures, videos and music. The arrow keys follow the order you see in Files. X cuts a picture, C compares two of them.</td>
<td><b>Quick panel.</b> Time, sound, music, load and calendar under the clock, here in the light.</td>
</tr>
</table>

<img src="docs/images/space.png" alt="A map of a made-up drive: games, videos, a backup, pictures and music as areas" width="820">

What takes space: each area is as large as what is in it. A press goes inside, a right click moves it to the Recycle Bin.

## What it costs you

Measured on an i5-12400 with music playing: 0.14 % of the processor, 0.1 % of the graphics card, 23 MB of memory for the desktop and its guard. The guard is a second, tiny process that brings the Windows taskbar back if AntiBloat ever crashes.

AntiBloat has no browser engine, no account and no telemetry. By itself it opens no connection to the internet. Two things do so once you switch them on: the weather asks open-meteo.com for the place you typed, and the check for new versions asks GitHub. *What it touches* in the settings lists every change, file and connection. It puts no code into other programs unless you switch on *Windows' own parts as well* (Settings, Look), which gives File Explorer and quick settings the same look. Leave that off if you play games with anti-cheat.

## Keys

| Key | Opens |
|---|---|
| Windows key | Start |
| Alt + Space | Panel |
| Ctrl + Shift + Esc | Task Manager |
| Ctrl + T | Files. In browsers, editors and games the key keeps its own meaning |
| Ctrl + E | Search (Linux look) |
| Win + V | Clipboard history, if you switch it on |
| Win + Tab, Alt + Tab, Print, Win + N | Overview, windows, picture of the screen, quick note, if you switch them on |
| Shift + Left / Right | Next desktop (Linux look) |

You can change or turn off all of them under Settings, Keys.

<details>
<summary>Keys in Notepad, Files, the viewer and Task Manager</summary>

**Notepad:** Ctrl + N new tab, Ctrl + O open, Ctrl + S save, Ctrl + Shift + S save as, Ctrl + W close the tab, Ctrl + Shift + T open it again, Ctrl + F find, Ctrl + H replace, F3 next, Ctrl + G line, Ctrl + D select the next match, Alt + F3 all of them, Ctrl + click or Ctrl + Alt + Up and Down more carets, Alt + drag a column, Alt + Up and Down move the line, Ctrl + Shift + D double it, Ctrl + Shift + K delete it, Ctrl + L select it, Ctrl + J join lines, Ctrl + / comment, Tab and Shift + Tab indent, Ctrl + Shift + P all commands, Ctrl + P a file of the folder, Ctrl + Shift + F search in all files, Ctrl + B folder at the side, F9 page, F8 compare, Ctrl + M map, Alt + Z word wrap, Ctrl + wheel zoom, F5 time and date, F11 whole screen.

**Files:** Space shows the chosen file, F2 renames it or all that are chosen, F8 two folders side by side (then F5 copies and F6 moves across, Tab changes the side), Ctrl + T new tab, Ctrl + W close, Ctrl + L path, Ctrl + F search (Enter looks in all folders below), Ctrl + Shift + N new folder, F2 rename, F11 whole screen, Ctrl + Z undo, Ctrl + H hidden files, Alt + arrows back, forward and up.

**Viewer:** Left and Right previous and next file, Space play or pause, Up and Down volume, mouse wheel zoom, + and - zoom, 0 fit, 1 real size, R turn, H mirror, X cut, C compare, G small pictures, I details, M mute, L repeat, Ctrl + arrows five seconds, F5 slideshow, F11 whole screen, Del recycle bin, Esc close.

**Task Manager:** type to search, Del ends a task, Shift + Del with everything it started, Ctrl + 1 to 9 pages, Ctrl + N run a new task, F5 look again.

</details>

## Questions

<details>
<summary>There is no taskbar and no AntiBloat</summary>

Press Ctrl + Shift + Esc, choose *Run new task* and type `AntiBloat.exe --restore` with its full path, or `explorer.exe`.
</details>

<details>
<summary>How do I get rid of it?</summary>

Undo your changes first if you want them gone: Settings, *History and undo*. Then right click the bar and choose *Quit AntiBloat*. If you installed it, remove it in the Windows settings under Apps.
</details>

<details>
<summary>Where does it keep things?</summary>

| Place | What |
|---|---|
| `%APPDATA%\AntiBloat` | Settings, log, the light wallpaper, how long you used which app, what you chose in Start, snippets, quick notes, a wallpaper it has painted, and in `notepad` your tabs and unsaved text (you can turn both off) |
| `C:\ProgramData\AntiBloat` | The journal with your old values. Only administrators can write to it |
| `%LOCALAPPDATA%\Programs\AntiBloat` | The program, once you have installed it |
</details>

<details>
<summary>Files cannot change anything in Pictures or Documents</summary>

"Controlled folder access" is on in Windows Security. Allow AntiBloat there, under *Ransomware protection*.
</details>

## Limits

AntiBloat runs on Windows 11 with an Intel or AMD processor. Nobody has tried it yet with several screens, with HDR or on a laptop, and nobody has removed Edge or OneDrive with it on a real PC. Programs that run as administrator do not let AntiBloat move their windows. If Discord renames parts of its page, the call page shows "Not in a call" until the next version of AntiBloat.

Want to work on it? [CONTRIBUTING.md](CONTRIBUTING.md) has the tests and the layout of the code. Found something? [Open an issue](https://github.com/swung-dev/AntiBloat/issues/new/choose).

## Credits

AntiBloat is made by [swung-dev](https://github.com/swung-dev) and free under the [MIT licence](LICENSE). [THIRD-PARTY.md](THIRD-PARTY.md) lists what comes from others.

AntiBloat has no connection to Microsoft, Discord or Spotify.
