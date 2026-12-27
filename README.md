<div align="center">

<img src="assets/antibloat.png" width="96" alt="">

# AntiBloat

**A light desktop and an exact debloater for Windows 11, in one program of 3 MB.**

[![Release](https://img.shields.io/github/v/release/swung-dev/AntiBloat?color=ff6b1a&label=release)](https://github.com/swung-dev/AntiBloat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/swung-dev/AntiBloat/total?label=downloads)](https://github.com/swung-dev/AntiBloat/releases)
[![Licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

[Build it](#build-it-from-source-recommended) · [Download](https://github.com/swung-dev/AntiBloat/releases/latest) · [All debloat entries](docs/DEBLOAT.md) · [How it works](docs/ARCHITECTURE.md) · [Changes](CHANGELOG.md)

<img src="docs/images/desktop.png" alt="The Linux look with two Discord calls in the panel">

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
**Check it first:** `.\build.cmd -Test` runs about 150 tests before it builds. They change nothing on your PC.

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
Get-FileHash .\AntiBloat-1.8.4.zip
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
- **Hard limits.** No entry can switch off updates, the firewall, Defender's protection, SmartScreen or the question for administrator rights. A test fails if one tries.

<img src="docs/images/careful.png" alt="Red entries need a second confirmation" width="820">

**Where the entries come from.** I compared ten open debloaters value by value: Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI, CrapFixer, privacy.sexy, Winhance, Optimizer, Atlas and ReviOS. Then I checked the settings against Microsoft's own [policy documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-configuration-service-provider). What only claims to make a PC faster stayed out.

## A desktop of its own

<img src="docs/images/light.png" alt="The Clean look with Start and the panel" width="820">

- **Two looks.** *Clean* is the default. *Linux* has a small dock that grows out of the edge of the screen and a panel that drops from the top bar. You can change each part of both.
- **Start in groups.** Chat, Games, Internet, Music and more. Start leaves out uninstallers, manuals and links; the search finds them.
- **Right click an app.** You get what the app itself offers, like *New private window* in your browser.
- **Panel.** Time, load, music, a mixer for each app, and your calls.
- **Light and dark.** AntiBloat switches Windows and your apps too. Light turns the brightness of your wallpaper round and keeps its colours.

## Discord calls without opening Discord

See who is in the call and who speaks. Mute, deafen or leave. Right click somebody for the menu Discord has for them, with volume and mute. If Discord, Canary and PTB are each in a call, you see them side by side. Discord stays in the background, also minimised.

AntiBloat reads the window of Discord the way a screen reader does. It uses no token, no account and no key, and sends nothing anywhere.

## Notepad for text and code

<img src="docs/images/notepad.png" alt="Notepad with a Rust file" width="820">

- **Opens anything.** 300 MB with 4.5 million lines are there in half a second and scroll like a page. Encoding and line ends stay as they were.
- **Reads code.** Colours for over 40 languages, also for scripts and styles inside of HTML. Brackets show their partner.
- **Edits like a code editor.** Several carets at once, moving and doubling lines, comments with one key, search and replace with patterns.
- **Loses nothing.** Close it, and tabs and unsaved text are there again next time. If another program changes your file, Notepad asks before it writes.

It opens when you start Notepad or open a text file in Files. Your code editor keeps its own files. Settings, Files, *Built-in Notepad* switches it off.

## Files, viewer, Task Manager, music

<table>
<tr>
<td width="50%"><img src="docs/images/files.png" alt="Files"></td>
<td width="50%"><img src="docs/images/tasks.png" alt="Task Manager"></td>
</tr>
<tr>
<td><b>Files.</b> Tabs, search, previews, undo, drag and drop. The copying is done by Windows' own engine. Type <code>cmd</code> into the path to open it in that folder.</td>
<td><b>Task Manager.</b> All pages of the one in Windows. Each process says what it is for, and the rows stand still while your pointer is on them.</td>
</tr>
<tr>
<td><img src="docs/images/viewer.png" alt="Viewer"></td>
<td><img src="docs/images/music.png" alt="Music"></td>
</tr>
<tr>
<td><b>Viewer.</b> Pictures, videos and music. The arrow keys follow the order you see in Files.</td>
<td><b>Music.</b> Works with any player. With <a href="https://spicetify.app">Spicetify</a> in Spotify you also get likes, the queue and lyrics.</td>
</tr>
</table>

## What it costs you

Measured on an i5-12400 with music playing: 0.14 % of the processor, 0.1 % of the graphics card, 23 MB of memory for the desktop and its guard. The guard is a second, tiny process that brings the Windows taskbar back if AntiBloat ever crashes.

AntiBloat has no browser engine, no account and no telemetry. It puts no code into other programs unless you switch on *Windows' own parts as well* (Settings, Look), which gives File Explorer and quick settings the same look. Leave that off if you play games with anti-cheat.

## Keys

| Key | Opens |
|---|---|
| Windows key | Start |
| Alt + Space | Panel |
| Ctrl + Shift + Esc | Task Manager |
| Ctrl + T | Files. In browsers, editors and games the key keeps its own meaning |
| Ctrl + E | Search (Linux look) |
| Shift + Left / Right | Next desktop (Linux look) |

You can change or turn off all of them under Settings, Keys.

<details>
<summary>Keys in Notepad, Files, the viewer and Task Manager</summary>

**Notepad:** Ctrl + N new tab, Ctrl + O open, Ctrl + S save, Ctrl + Shift + S save as, Ctrl + W close the tab, Ctrl + Shift + T open it again, Ctrl + F find, Ctrl + H replace, F3 next, Ctrl + G line, Ctrl + D select the next match, Alt + F3 all of them, Ctrl + click or Ctrl + Alt + Up and Down more carets, Alt + drag a column, Alt + Up and Down move the line, Ctrl + Shift + D double it, Ctrl + Shift + K delete it, Ctrl + L select it, Ctrl + J join lines, Ctrl + / comment, Tab and Shift + Tab indent, Alt + Z word wrap, Ctrl + wheel zoom, F5 time and date, F11 whole screen.

**Files:** Ctrl + T new tab, Ctrl + W close, Ctrl + L path, Ctrl + F search (Enter looks in all folders below), Ctrl + Shift + N new folder, F2 rename, F11 whole screen, Ctrl + Z undo, Ctrl + H hidden files, Alt + arrows back, forward and up.

**Viewer:** Left and Right previous and next file, Space play or pause, Up and Down volume, mouse wheel zoom, + and - zoom, 0 fit, 1 real size, R turn, H mirror, G small pictures, I details, M mute, L repeat, Ctrl + arrows five seconds, F5 slideshow, F11 whole screen, Del recycle bin, Esc close.

**Task Manager:** type to search, Del ends a task, Shift + Del with everything it started, Ctrl + 1 to 7 pages, Ctrl + N run a new task, F5 look again.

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
| `%APPDATA%\AntiBloat` | Settings, log, the light wallpaper, how long you used which app, and in `notepad` your tabs and unsaved text (you can turn both off) |
| `C:\ProgramData\AntiBloat` | The journal with your old values. Only administrators can write to it |
| `%LOCALAPPDATA%\Programs\AntiBloat` | The program, once you have installed it |
</details>

<details>
<summary>Files cannot change anything in Pictures or Documents</summary>

"Controlled folder access" is on in Windows Security. Allow AntiBloat there, under *Ransomware protection*.
</details>

## Limits

AntiBloat runs on Windows 11 with an Intel or AMD processor. Nobody has tried it yet with several screens or on a laptop, and nobody has removed Edge or OneDrive with it on a real PC. If Discord renames parts of its page, the call page shows "Not in a call" until the next version of AntiBloat.

Want to work on it? [CONTRIBUTING.md](CONTRIBUTING.md) has the tests and the layout of the code. Found something? [Open an issue](https://github.com/swung-dev/AntiBloat/issues/new/choose).

## Credits

AntiBloat is made by [swung-dev](https://github.com/swung-dev) and free under the [MIT licence](LICENSE). [THIRD-PARTY.md](THIRD-PARTY.md) lists what comes from others.

AntiBloat has no connection to Microsoft, Discord or Spotify.
