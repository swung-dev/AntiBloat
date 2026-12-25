<div align="center">

<img src="assets/antibloat.png" width="96" alt="">

# AntiBloat

**A light desktop and an exact debloater for Windows 11, in one program of 3 MB.**

[![Release](https://img.shields.io/github/v/release/swung-dev/AntiBloat?color=ff6b1a&label=release)](https://github.com/swung-dev/AntiBloat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/swung-dev/AntiBloat/total?label=downloads)](https://github.com/swung-dev/AntiBloat/releases)
[![Licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

[Download](https://github.com/swung-dev/AntiBloat/releases/latest) · [All debloat entries](docs/DEBLOAT.md) · [Build it](#build-it-yourself) · [How it works](docs/ARCHITECTURE.md) · [Changes](CHANGELOG.md)

<img src="docs/images/desktop.png" alt="The Linux look with two Discord calls in the panel">

</div>

## Start

1. [Download the zip](https://github.com/swung-dev/AntiBloat/releases/latest) and unpack it anywhere.
2. Open `AntiBloat.exe`. Windows may say "Windows protected your PC", because the file is not signed: *More info*, then *Run anyway*.
3. Pick a look in the settings. To keep AntiBloat: Settings, AntiBloat, *Install*. You need no administrator rights for that.

AntiBloat removes nothing from Windows until you press *Start* in the debloater. Quit it, and the Windows taskbar is back.

## Debloat with a way back

<img src="docs/images/debloat.png" alt="The page Debloat" width="820">

AntiBloat has [177 entries](docs/DEBLOAT.md) in three levels, from ads and telemetry to apps, services and small settings. They include what [Win11Debloat](https://github.com/Raphire/Win11Debloat) offers for Windows 11.

- **Exact undo.** AntiBloat notes your own value before each change and puts that one back, not a "Windows default".
- **It checks your PC first.** If you play Xbox games or own a printer, the levels leave those parts alone and tell you why.
- **It checks itself.** AntiBloat reads each value back from Windows and reports what did not stick.
- **Hard limits.** No entry can switch off updates, the firewall or Defender's protection. A test fails if one tries.

You see the full list before anything happens, and you can undo each entry on its own.

## A desktop of its own

<img src="docs/images/light.png" alt="The Clean look with Start and the panel" width="820">

- **Two looks.** *Clean* is the default. *Linux* has a small dock that grows out of the edge of the screen and a panel that drops from the top bar. You can change each part of both.
- **Start in groups.** Chat, Games, Internet, Music and more. Start leaves out uninstallers, manuals and links; the search finds them.
- **Panel.** Time, load, music, a mixer for each app, and your calls.
- **Light and dark.** AntiBloat switches Windows and your apps too. Light turns the brightness of your wallpaper round and keeps its colours.

## Discord calls without opening Discord

See who is in the call and who speaks. Mute, deafen or leave. Right click somebody for the menu Discord has for them, with volume and mute. If Discord, Canary and PTB are each in a call, you see them side by side. Discord stays in the background, also minimised.

AntiBloat reads the window of Discord the way a screen reader does. It uses no token, no account and no key, and sends nothing anywhere.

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
<summary>Keys in Files, the viewer and Task Manager</summary>

**Files:** Ctrl + T new tab, Ctrl + W close, Ctrl + L path, Ctrl + F search (Enter looks in all folders below), Ctrl + Shift + N new folder, F2 rename, F11 whole screen, Ctrl + Z undo, Ctrl + H hidden files, Alt + arrows back, forward and up.

**Viewer:** Left and Right previous and next file, Space play or pause, Up and Down volume, mouse wheel zoom, + and - zoom, 0 fit, 1 real size, R turn, H mirror, G small pictures, I details, M mute, L repeat, Ctrl + arrows five seconds, F5 slideshow, F11 whole screen, Del recycle bin, Esc close.

**Task Manager:** type to search, Del ends a task, Shift + Del with everything it started, Ctrl + 1 to 7 pages, Ctrl + N run a new task, F5 look again.

</details>

## Build it yourself

```
git clone https://github.com/swung-dev/AntiBloat
cd AntiBloat
.\build.cmd -Install
```

The script looks for Rust and Microsoft's C++ build tools, fetches what is missing with `winget`, and puts the program into `dist\AntiBloat.exe`. If you have both already, `cargo build --release` does the same. [CONTRIBUTING.md](CONTRIBUTING.md) has the tests and the layout of the code.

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
| `%APPDATA%\AntiBloat` | Settings, log, the light wallpaper, how long you used which app (you can turn that off) |
| `C:\ProgramData\AntiBloat` | The journal with your old values. Only administrators can write to it |
| `%LOCALAPPDATA%\Programs\AntiBloat` | The program, once you have installed it |
</details>

<details>
<summary>Files cannot change anything in Pictures or Documents</summary>

"Controlled folder access" is on in Windows Security. Allow AntiBloat there, under *Ransomware protection*.
</details>

## Limits

AntiBloat runs on Windows 11 with an Intel or AMD processor. Nobody has tried it yet with several screens or on a laptop, and nobody has removed Edge or OneDrive with it on a real PC. If Discord renames parts of its page, the call page shows "Not in a call" until the next version of AntiBloat.

Found something? [Open an issue](https://github.com/swung-dev/AntiBloat/issues/new/choose).

## Credits

AntiBloat is made by [swung-dev](https://github.com/swung-dev) and free under the [MIT licence](LICENSE). The debloat entries were compared with Win11Debloat, [WinUtil](https://github.com/ChrisTitusTech/winutil) and [Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows). [THIRD-PARTY.md](THIRD-PARTY.md) lists what comes from others.

AntiBloat has no connection to Microsoft, Discord or Spotify.
