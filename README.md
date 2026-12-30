<div align="center">

<img src="assets/antibloat.png" width="96" alt="">

# AntiBloat

A lightweight desktop shell and debloater for Windows 11. One exe, about 6 MB.

[![Release](https://img.shields.io/github/v/release/swung-dev/AntiBloat?color=ff6b1a&label=release)](https://github.com/swung-dev/AntiBloat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/swung-dev/AntiBloat/total?label=downloads)](https://github.com/swung-dev/AntiBloat/releases)
[![Licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

[Install](#install) · [Debloat entries](docs/DEBLOAT.md) · [Architecture](docs/ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

<img src="docs/images/desktop.jpg" alt="Desktop with the Music page open">

</div>

AntiBloat replaces the taskbar and Start menu with its own bar, dock and launcher, and comes with a file manager, a text editor, an image viewer, a task manager, a terminal, a soundboard, a browser, a window for Discord, looks for Spotify and a clip recorder for games. The debloater removes ads, telemetry, AI features and preinstalled apps, and can undo every change.

It's written in Rust and uses Direct2D. There is no Electron, no account, and AntiBloat itself sends no telemetry. Only BloatBrowser, BloatCord and BloatGram use a web engine. It is loaded when you open one of them for the first time, and runs only while they are open.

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
Get-FileHash .\AntiBloat-1.41.0.zip
```

Nothing is removed from Windows until you start the debloater yourself. If you quit AntiBloat, the normal taskbar comes back.

## Debloater

<img src="docs/images/debloat.png" alt="Debloater" width="820">

There are [298 entries](docs/DEBLOAT.md). Pick a level, then change whatever you want:

| Level | |
|---|---|
| Light | Ads, suggestions, telemetry. No feature stops working |
| Recommended | Also AI, widgets and preinstalled apps hardly anyone opens |
| Strong | Also background services and features some people use |
| Maximum | Also apps and conveniences you might miss |
| X-Lite | As few processes as Windows allows, and they stay off: also Edge, the built-in apps, Gaming Services, printing, shared folders, indexing, Defender, SmartScreen, UAC and updates. Not recommended for most people |

- Every entry says what you lose. Entries that can break something are red and need a second confirmation. Only X-Lite includes them.
- The previous value of each setting is saved, and undo restores exactly that value.
- Things you use are left alone, for example the Xbox services if you play Xbox games, or the print spooler if you have a printer.
- What it switches off also stops right away: services, leftovers of removed apps and helper processes. Processes that Windows needs and programs with an open window are never ended.
- Each change is read back after it was made. You get a list of what didn't work.
- After a Windows update, AntiBloat tells you what came back. With X-Lite, a scheduled task also looks once after each sign-in, switches off again what Windows has switched on, and ends. It leaves your own settings, apps and protection alone, and removes itself when AntiBloat is gone.
- The firewall and the update services are never touched. There's a test for that.
- Defender's real-time protection, SmartScreen and UAC can be turned off and updates can be paused, but I recommend keeping all of them on. They need an extra confirmation, and a setup file can't include them. For Defender you have to turn off Tamper Protection in Windows Security yourself first.

<img src="docs/images/careful.png" alt="Second confirmation for red entries" width="820">

The settings come from Microsoft's [policy documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-configuration-service-provider), its [guidance on services](https://learn.microsoft.com/en-us/windows/iot/iot-enterprise/optimize/services), and from comparing Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI, CrapFixer, privacy.sexy, Winhance, Optimizer, Atlas, ReviOS, SlimBrave Neo, BraveDebloater, Just the Browser and the feature list of X-Lite. Registry tweaks that only claim to improve performance aren't included.

### Browsers

<img src="docs/images/browsers.png" alt="The page Browsers with Edge, Chrome, Brave and Firefox" width="820">

One page for Edge, Chrome, Brave and Firefox, with three levels:

- **Recommended:** no shopping offers, sponsored sites, surveys or "make this your default browser", no Copilot, Gemini, Leo or AI models on the disk, no usage data, and nothing keeps running after you close the browser
- **Strong:** tabs you don't look at give their memory back, and Rewards, News, Talk and VPN offers of Brave go
- **Maximum:** also the wallet of Brave, the menu on selected text, search in pictures and similar extras

It uses the policies that the browsers have for this, like SlimBrave, Just the Browser and other tools do. Two things are different:

- **Secure DNS stays on.** Chrome and Edge switch it off as soon as any policy is set, and Firefox takes back the one Mozilla has switched on. AntiBloat writes down your mode and your server first, so nothing changes for you.
- **Every policy is checked** against the current templates of Google, Microsoft and Brave. Policies that were removed, or that a browser ignores on private PCs, are not in the list.

A Brave wallet or Rewards account in use is left alone. Safe Browsing, updates, passwords, bookmarks and extensions are never touched.

### Optimize

<img src="docs/images/optimize.png" alt="The page Optimize with the goal Games" width="820">

Instead of a level you pick a goal, and AntiBloat suggests the one that fits the PC:

| Goal | |
|---|---|
| Everyday | Fewer processes and less work in the background |
| Games | Also Game Mode, the newer way to show games in a window, and no recording in the background |
| Weak PC | For 8 GB of memory or less, or four threads: browsers give the memory of old tabs back, no effects |

All goals keep the number of processes low and make the scans of Defender quieter without switching anything off in it. What has a cost, such as memory integrity or hardware-accelerated GPU scheduling, is listed but never chosen for you.

**Boost while you play** is off until you switch it on. While a game is in front:

- Programs behind it run at a lower priority, on the efficient cores if there are any, and Windows takes their memory first when it gets short
- Windows uses its power mode "Best performance", if the PC is plugged in and has the Balanced plan
- Programs that play or record sound, recorders, overlays, tools for mouse, keyboard and controller, and anti-cheat are left alone. The boost never touches the game, nor services or programs that run as administrator
- What was there before is written down first. It comes back as soon as another window is in front, and after a crash at the next start

It is a part of the desktop and not a process of its own, so there is nothing more in the background. Not included, because I found no reliable measurement that shows a gain on current Windows: memory cleaners, network tweaks, timer resolution, `Win32PrioritySeparation` and "ultimate" power plans.

There are also pages for leftovers of uninstalled programs, app permissions, autostart, and a setup file to repeat everything on another PC.

**Clean up** covers 20 places: temporary files, logs and old updates of Windows, caches of all browsers and of programs like Discord and Spotify, game launchers, driver installers, and downloads of npm, pip or cargo. Passwords, cookies, history and chats stay, programs that are open are left out, and crypto wallets and password managers are never touched. Your own files are never part of it. You can look through old installers, large files and duplicates yourself, and what you tick goes to the Recycle Bin. There's no registry cleaner, because those don't free anything worth the risk.

**Get apps** installs about 200 programs through winget, one by one or as a set (Basics, Gaming, Code, Create, AI). Claude and ChatGPT come with their command line tools, Claude Code and Codex.

## Desktop

<img src="docs/images/templates.jpg" alt="The two templates: WinLix and Windows 11" width="820">

- Two templates, WinLix and Windows 11, and room for your own (see below)
- 20 colour themes, including Catppuccin, Nord, Gruvbox, Everforest, Rosé Pine, Tokyo Night and Dracula, and an accent colour of your own. A theme reaches everything, or only the accents if you want black to stay black. Your own accent only changes marks, switches and buttons
- Bar at the top or bottom, whole, floating or in pieces, with the clock at the side or in the middle, workspaces as dots or numbers, media, tray, weather, load, or the output of your own script
- Dock at the bottom or the sides, floating or from corner to corner, with previews, folders, unread counts and drag and drop
- Dark and light mode by hand or by time, also for Windows and other apps
- Live activities in the bar for timers, volume, file copies, and microphone or camera use
- Window overview, Alt + Tab replacement, snap zones, hot corners
- Scenes that switch look, volume, VPN and open apps together
- Snipping tool: rectangle, window, whole screen or freehand, copied and saved at once, with an editor. Also OCR, colour picker, ruler and screen recording
- Share your setup as one line of text
- Settings in eleven areas, with a search that finds every option and debloat entry

### Background

<img src="docs/images/background.png" alt="The page Background with programs that nobody needs and programs you decide about" width="820">

Every program that runs without a window, what it uses, and whether anybody needs it. **End** ends it once. **Keep closed** ends it whenever it has been quiet and without a window for ten minutes.

**End what nobody needs by itself** does that for launchers without a game (Riot, Epic, EA, Ubisoft, GOG, Battle.net) and for leftovers of programs that are gone. It is off until you switch it on, waits while something is being downloaded, and does nothing while a game is open.

Windows, services, programs that run as administrator, guards of games, virus scanners, what you hear, and what runs your scripts are never listed and never ended.

### Templates

| | |
|---|---|
| **WinLix** | Linux on Windows: a clear bar with music and load, code letters, two desktops, no icons |
| **Windows 11** | Icons in the middle of a frosted bar, Start above them, soft corners, and a wallpaper of its own |

A template sets the bar, the dock, Start, colours, corners, material and font. Light or dark and your apps stay as they are. If it brings a wallpaper, yours is noted and comes back. You find them in Settings > Look > *Templates*, or type the name in Start.

Everything can be changed afterwards. Save your own under a name, change it, or copy it as one line of text for another PC. *Go back* returns to what you had before you tried a template.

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
<td><b>Files</b>: as clear as File Explorer, with tabs, split view, groups that fold, selecting with the mouse, search, previews, undo, batch rename, duplicate finder, disk usage map</td>
<td><b>Notepad</b>: over 40 languages, multiple cursors, regex search, command palette, Markdown preview, diff. Opens a 300 MB file in half a second and restores unsaved tabs</td>
</tr>
<tr>
<td><img src="docs/images/tasks.png" alt="Task Manager"></td>
<td><img src="docs/images/viewer.png" alt="Viewer"></td>
</tr>
<tr>
<td><b>Task Manager</b>: everything Windows' has, plus network connections and a page that explains why the PC is slow</td>
<td><b>Viewer</b>: images, video and music. Crop and compare pictures, blur and cut clips</td>
</tr>
</table>

<img src="docs/images/space.png" alt="Disk usage map" width="820">

### BloatBrowser

<img src="docs/images/web.png" alt="BloatBrowser with three tabs and its page of protections" width="820">

A browser for every day, in the look of everything else. It runs on Gecko, Mozilla's engine, in the version with long support. On the first start your PC loads it from Mozilla (90 MB, 320 MB on the disk). AntiBloat checks the signature, takes out what nobody needs (reports, the updater, the AI runtime) and puts its own part in. New versions come by themselves, once a day at most. BloatBrowser is not made or endorsed by Mozilla.

- **Limits you set.** How much memory it may take, how many tabs are loaded, and how much of the processor. Tabs you don't look at go first and come back when you press them. A tab that plays, is in a call or has something typed in it stays. In a game all others rest.
- **Ads, trackers and cookie banners** are blocked by uBlock Origin, which is loaded from Mozilla's store.
- **Leak Guard** stops pages from sending what you type to other companies before you press send. **Straight links** skip redirects that only count you. The **photo cleaner** takes place, time and camera out of pictures you upload. The **home network shield** keeps sites away from your router and your devices.
- **Airlock** cuts one tab off from the internet while its page keeps working. The **privacy receipt** lists whom a page has contacted, and **Burn this site** erases everything about it. The **Glass box** lists every connection the browser itself makes.
- **Spaces** have sign-ins of their own, for two accounts of one site, and if you like a proxy and a VPN lock.
- **Hyper Private** keeps everything in memory, is black in screenshots and shared screens, and locks itself.
- **Fingerprint** protection has four levels, and a lab shows what a site can read about your PC.
- **Warnings** before it is too late: addresses that only look like one you know, downloads in disguise, commands a page has put into your clipboard, weak and leaked passwords.
- **Ctrl + Alt + H** hides the browser and its sound at once. The same key brings it back after the sign-in of Windows.
- **Find everything** with Ctrl + Alt + F, or say what to do: "close all youtube tabs", "focus 25 min", "save as pdf". The words are compared with a list on your PC, nothing is sent.
- **My page, my rules**: hide parts of a site for good, change its size, width or colours, add styles and scripts of your own.
- **Nothing gets lost**: typed text comes back, Ctrl + Alt + Z undoes what was closed or deleted, notes stay with their page.
- **Save a page** as PDF, Markdown, EPUB or Excel, or as a screenshot with addresses and numbers covered.
- Trick spotter, reminders before a trial ends, watched pages, focus with daily limits, night comfort, split view, peek, mouse gestures, a second account for a site, a mode for old computers, and sync through an encrypted folder of your own.
- Sites never get your location. The engine's part for it is locked off. "Pretend" gives them a place you typed in.
- Bring over bookmarks, history and more from Chrome, Brave, Edge, Opera, Vivaldi or Firefox. Extensions of Firefox work.

Good to know:

- It needs more memory than Brave as soon as many sites are open, because every site runs in a process of its own. The limits are there for that.
- Passwords of other browsers have to be exported there as a CSV file first. They lock them to themselves.
- Saved passwords, and cookies while the browser is closed, are locked with your Windows account. Export the passwords before you reset the password of that account.
- Leak Guard finds plain, encoded and hashed text. It can't see what a page has garbled in a way of its own.
- Names of sites are looked up encrypted at Quad9. You can choose Mullvad, Cloudflare or Windows instead.
- Harmful sites are recognised by lists on your PC. For a program you download the engine asks Google, with its name, its address and a sum of it. One switch turns both off.
- "Find what I read" is off until you switch it on, because it keeps the words of pages. "Never lose text" is on. Both are locked with your Windows account, and private windows are left out.
- Watched pages are looked at without your sign-ins and without scripts, so pages that need those can't be watched.
- Portable: put an empty file `portable.txt` beside AntiBloat.exe and start `AntiBloat.exe --web`. Nothing can be locked with an account then, so keep that stick safe.
- Some films need DRM. The engine loads that part from Google when a site asks for it.

### BloatCord

<img src="docs/images/cord.png" alt="BloatCord with a made-up server: servers at the left, channels, a conversation and its people" width="820">

Discord in our design and in a window of its own, without the Discord app. It runs on the engine of BloatBrowser with a profile of its own and shows Discord's own page. That is on purpose: clients that sign in by themselves can get your account closed.

- **One calm look.** Cards instead of lines, one title bar instead of two, our letters, and your accent instead of blue. It follows the colours of AntiBloat, light and dark.
- **Without the shop.** Gifts, stickers, Nitro, quests, boosts and windows that point at new features are hidden. GIFs, emoji, threads, forums, calls and all settings stay.
- Stays beside the clock when you close it, and gives most of its memory back there. The icon tells how many messages are unread and whether you are muted.
- Ctrl + Shift + M mutes and Ctrl + Shift + D deafens from every program, but only while you are in a call.
- Discord's reports about how you use it are stopped. Links open in your browser.
- On request it is black in shared screens and screenshots, or opens PTB or Canary. All of this is in the menu of the icon.

Good to know:

- Discord's terms do not allow changes to its app. BloatCord only puts other styles over the page and presses nothing by itself, but nobody can promise what Discord thinks of that. "Our design" in the menu of the icon switches it off.
- What Discord's page can't do, and its app can: push to talk while another window is in front, an overlay in games, sound when you share a screen, and the noise filter Krisp. If you need those, keep the app. AntiBloat's call page reads the app, not BloatCord.

### BloatGram

<img src="docs/images/gram.png" alt="BloatGram with made-up chats: the list at the left, a group with a file, a voice message and a poll" width="820">

Telegram in a window of its own, in the design of AntiBloat. Enter your number and the code that Telegram sends to your phone, or scan the QR code. Nothing else is needed.

- It is Telegram's own page, so everything it can do works here: groups, channels, folders, voice messages, stickers, polls, several accounts, calls.
- No stories, Premium, Business or gifts in the way. "Our design" in the menu of the icon switches the look off.
- Closed it stays beside the clock and shows how many chats are unread.
- Off at first, in the menu of the icon: **ghost** (does not say that you read, type or are online; a chat counts as read when you answer), **deleted and changed messages stay** (a changed one shows what it said before when you point at its time), **no ads in channels**, and **copying where a chat does not allow it**.

Good to know:

- Telegram's rules do not allow these four in other apps, and it can limit or close an account for them. AntiBloat asks before it switches one on. While all four are off, nothing is added to Telegram's page but styles.
- Kept messages lie on your PC, beside the ones Telegram's page keeps there itself. They only cover what arrived while BloatGram was running. "Sign out and forget everything here" erases them.
- View-once and self-deleting messages still disappear: that was the choice of the person who sent them.
- Secret chats exist only in Telegram's own apps, not in its page.

### BloatMusic

<img src="docs/images/music.png" alt="BloatMusic with looks for Spotify and a small Spotify that shows the chosen one" width="820">

Another look for the Spotify that is installed, the one from spotify.com. Songs, signing in and spoken adverts stay Spotify's.

- **Looks.** Eight to begin with. Colours, glass, rounding, fonts and motion can be changed one by one, and a small Spotify beside them shows the result first.
- **Behind everything:** a picture, a GIF, a film, a folder that takes turns, the cover of the song, or two colours. Drop a file on the window.
- **Plugins** of [Spicetify](https://github.com/spicetify/cli) and its [Marketplace](https://github.com/spicetify/marketplace), each with a switch. They are loaded from their official releases when you ask for them, and their checksum is compared. Other people wrote them, and they can do in Spotify what you can.
- **Take it out** puts Spotify back bit by bit. Spotify closes for a moment for both.
- After an update of Spotify the look is put in again the next time Spotify is closed.

Good to know: Spotify does not support changed versions. If it redesigns its pages, a look can be wrong in places until AntiBloat follows. The idea and the styles come from Kify, a part of [K Suite](https://github.com/orangeapple5021621/ksuite).

### BloatClip

<img src="docs/images/bloatclip.png" alt="BloatClip with clips of today and yesterday" width="820">

Instant replay and recording without OBS. Turn *Replay* on once. From then on the last 30 seconds of a game are kept in memory, and F8 writes them to the disk. Alt + F9 starts and ends a recording.

- **Takes over your OBS setup** on the first start: keys, length, quality, devices and folder.
- **The graphics card does the work.** On an i5-12400 with a GTX 1650 a replay in 1080p with 60 pictures a second takes about 1 % of one core. It needs memory for the last seconds, about 180 MB for 30 seconds in the best quality.
- **Nothing is injected into the game.** The picture comes from Windows' own screen capture.
- **Only games, unless you say otherwise.** It starts with the game and ends with it. If you switch to a chat on the same screen, the clip shows a still picture of the game.
- The microphone is off by default. It can be mixed in, or go on its own track.

Clips are plain MP4 files. A recording is lost if the PC crashes before it ends, as with MP4 in OBS.

### BloatTerm

<img src="docs/images/term.png" alt="BloatTerm with two tabs and three splits" width="820">

A terminal for PowerShell, Command Prompt, Git Bash and WSL, with tabs, splits, search and links. It uses the same colours as the rest of AntiBloat, or one of eleven looks such as Dracula, Nord or Campbell. Full-screen programs, mouse support, true colour and emoji work. Every window is its own process and ends when you close it.

Windows itself still opens its own console when another program starts one. AntiBloat doesn't register as the default terminal.

### BloatBoard

<img src="docs/images/board.png" alt="BloatBoard with ten sounds" width="820">

A soundboard with keys that work in games. It needs no driver of its own: choose the input of Voicemeeter or VB-CABLE as the device for the others, and its output as the microphone in Discord. Your real microphone and the sound of one program can be mixed in.

### This PC

Screens, sound, network, Bluetooth, power, mouse and keyboard in the same settings window as everything else. A change of the picture goes back by itself after 15 seconds unless you keep it.

### Files in other programs

Turn on *Files as the window to open and save* under Settings > Files, and every program opens and saves with Files. Windows' own dialog stays hidden behind it and gets the answer as if you had typed it in, so nothing is loaded into other programs. Programs that run as administrator, and those that add controls of their own to the dialog, keep the one of Windows. Some programs only tell the name of a file type and not its endings. Then Files shows everything.

### Blur a clip

<img src="docs/images/clip.png" alt="A clip with a round blurred area that follows something" width="820">

Open a video in the viewer and press the pencil, or X. Drag over what nobody should see: a face, a name, a chat. Each area can be a blur, pixels or black, square or round, for the whole clip or only a part of it. With *Follow* it moves along. *Whole picture* blurs everything. You can also cut the start and the end and leave out the sound.

*Save a copy* writes an MP4 beside the original, which stays as it is. A blur can sometimes be undone, so use black for passwords, names and addresses.

## Resource use

On an i5-12400 with music playing: 0.05 % CPU, 0.1 % GPU and 24 MB of memory, including the watchdog process that restores the taskbar if AntiBloat crashes. The other windows are separate processes and end when you close them.

## Privacy

AntiBloat makes no connections on its own. These features do, once you turn them on:

| Feature | Connects to |
|---|---|
| Weather | open-meteo.com, with the place you typed in |
| Update checks, for AntiBloat and Spicetify | api.github.com |
| Wallpapers | wallhaven.cc, when AntiBloat chooses them or you open *Browse* |

Settings > AntiBloat > *What it touches* lists every change, file and connection.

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
| Win + R | Run a program, a folder or an address |
| F8 | Save the last seconds of a game, with BloatClip turned on |
| Alt + F9 | Start and end a recording, once BloatClip was opened |
| Win + Shift + S | Screenshot, copied and saved. Only if the Snipping Tool is gone |
| Win + V, Win + Tab, Alt + Tab, Print, Win + N | Clipboard history, overview, window switcher, screenshot, note (optional) |

All of them can be changed in Settings > Windows and keys > *Keys*.

<details>
<summary>Files, Notepad, viewer, Task Manager</summary>

**Files:** Space preview, F2 rename (several files: batch rename), F8 split view, F5 / F6 copy / move to the other side, Tab switch side, Ctrl + T new tab, Ctrl + W close, Ctrl + L path, Ctrl + F search, Ctrl + Shift + N new folder, Ctrl + Z undo, Ctrl + H hidden files, Alt + arrows navigate, F11 full screen. Pull a frame from the free strip at the right or the empty part of a row to select, with Ctrl to turn the selection around, with Shift to add

**Notepad:** Ctrl + Shift + P commands, Ctrl + P go to file, Ctrl + Shift + F search in files, Ctrl + B folder tree, Ctrl + F find, Ctrl + H replace, Ctrl + G go to line, Ctrl + D select next match, Alt + F3 select all matches, Ctrl + click add cursor, Alt + drag column selection, Alt + Up / Down move line, Ctrl + Shift + D duplicate, Ctrl + Shift + K delete line, Ctrl + J join lines, Ctrl + / comment, Ctrl + Shift + T reopen tab, F8 diff, F9 Markdown preview, Ctrl + M minimap, Alt + Z word wrap, F5 date and time, F11 full screen

**Default app:** in Files the viewer opens music, videos and pictures by itself. For File Explorer and other programs, choose *AntiBloat Viewer* once for each type, under Settings, Files, Default app. Windows lets no program do that for you.

**Viewer:** arrows previous / next, Space play, + / - / wheel zoom, 0 fit, 1 actual size, R rotate, H flip, X crop, C compare, G thumbnails, I details, M mute, L loop, F5 slideshow, F11 full screen, Del recycle

**Clips in the viewer:** X edit, drag a new area, Space play, Left / Right one picture, Ctrl + Left / Right 5 seconds, I / O the clip or the chosen area starts / ends here, Tab next area, Del remove it, Ctrl + Z undo, Enter save a copy, Esc back. The right mouse button has everything too

**BloatBrowser:** Ctrl + T new tab, Ctrl + W close, Ctrl + Shift + T open it again, Ctrl + Tab next, Ctrl + 1 to 8 go to a tab, Ctrl + N window, Ctrl + Shift + P private, Ctrl + L address, Ctrl + F find, Ctrl + D bookmark, Ctrl + H history, Ctrl + J downloads, Ctrl + plus / minus / 0 zoom, F5 load again, F9 reader, F11 full screen, F12 developer tools, Ctrl + Alt + F find everything, Ctrl + Alt + Z undo, Ctrl + Alt + H hide everything. A middle click opens in or closes a tab

**BloatCord:** Ctrl + Shift + M mute, Ctrl + Shift + D deafen, both from every program during a call

**BloatClip:** arrows choose, Enter play, Ctrl + E edit, Ctrl + C copy, Del recycle, Ctrl + Tab clips / settings

**BloatTerm:** Ctrl + Shift + T new tab, Ctrl + Shift + W close, Ctrl + Tab next tab, Ctrl + Shift + D split, Alt + Shift + plus / minus split beside / below, Alt + arrows go to a split, Alt + Shift + arrows resize it, Ctrl + Shift + F find, Ctrl + Shift + N new window, Ctrl + Shift + K clear, Ctrl + plus / minus / 0 size, Ctrl + V paste, F11 full screen. Alt while marking marks a block

**Task Manager:** type to search, Del end task, Shift + Del end process tree, Ctrl + 1 to 9 pages, Ctrl + N run

</details>

## FAQ

<details>
<summary>The taskbar is gone and AntiBloat isn't running</summary>

Press Ctrl + Shift + Esc, choose *Run new task* and enter the full path of `AntiBloat.exe` followed by `--restore`, or just `explorer.exe`.
</details>

<details>
<summary>How do I uninstall it?</summary>

If you want your Windows changes reverted, do that first in Settings > Debloat > *History and undo*. Then quit AntiBloat from the bar's context menu and uninstall it like any other app.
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
