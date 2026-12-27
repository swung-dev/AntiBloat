# Changes

## 1.9.0

**Looks**
- Fourteen themes for everything at once: the desktop, Files, Notepad with its code, Task Manager and the settings. Each has a dark and a light half, and a test sees to it that all text can be read.
- Three new templates: *Islands*, *Classic* with a bar at the bottom and windows by name, and *Bare*.
- Frosted glass, clear and paper as materials. Icons in one colour or on tiles. Fonts. Round corners for the whole screen.
- Wallpapers that AntiBloat paints itself, also in the light of the day. Your own comes back exactly.
- Colours from your wallpaper or from the song. Dark and light by the clock.
- Your whole look as one line of text, and a picture of your desktop to show around, without your windows, files and names.

**Music you can see**
- The page Music moves with the real sound of your player: as bars on the line of the song, as a wave, or as a ring around the cover. A press on the cover gives it the whole page.

**Mullvad in the bar**
- Location, on and off, search, pinned places and places used last, without opening Mullvad.

**Start answers**
- Sums, units, times and dates. Every switch of AntiBloat, commands, open windows, timers, emoji, snippets, the web, and what you copied.
- It learns what you choose. You can switch each of these off.

**The bar**
- A live spot in the middle for timers and for what has just happened. If you switch it on also for the volume, for drives, and for programs that enter themselves into autostart.
- A dot shows which program uses the microphone or the camera.
- It can stand at the bottom, hide by itself, or hold your apps.

**Also**
- A page *What's new* in the settings. New things that watch or keep something are off until you switch them on.
- Animations follow the switch of Windows until you choose for yourself.
- The pictures in the readme show made-up drives, hardware and wallpapers.

## 1.8.4

- A right click on an app, in the dock or in Start, shows what the app itself offers, as the taskbar of Windows does: *New window* and *New private window* in Brave, Chrome, Edge and Firefox, *New Window* in VS Code, and so on. With its own icons, and in the language of the app.
- What you opened lately in an app is not shown there.

## 1.8.3

- The top bar goes away when something is full screen: a video, a game, or a browser after F11. Until now it stayed on top when the window was in front already. It comes back when you leave full screen, change to another window, or open Start or the panel.
- With several screens, a film keeps its screen to itself while you work on another one.

## 1.8.2

- Files sorts exactly like File Explorer, compared with it in every order and direction. With the newest on top, files of all types stand among each other and folders come after them. Until now folders stood first and hid the newest file.
- Files of the same time or size go from A to Z in both directions, and "Type" goes by the name of the type.
- Folders inside of Downloads begin with the newest too, in groups by date.
- New in the settings under Files: *Default order*, by name as in File Explorer or the newest first.

## 1.8.1

- The sidebar of Files is in groups: Home, then Desktop, Downloads and Documents, then Pictures, Music and Videos, then your pinned folders, the drives, and the Recycle Bin.

## 1.8.0

**Notepad**
- A text editor of our own: tabs, line numbers, word wrap, zoom, search and replace also with patterns, several carets at once, undo and redo.
- It colours over 40 languages, from Rust, Python, TypeScript and C++ to HTML with its scripts and styles, SQL, YAML and Markdown.
- Large files: 300 MB with 4.5 million lines are open in half a second and scroll like a page. Saving and searching go on beside you.
- Closing it loses nothing. Tabs and unsaved text are there again next time, also after a crash or an update. You can switch that off.
- A file comes back byte for byte: encoding (UTF-8, UTF-16, ANSI), its mark at the beginning and its line ends stay as they were, and you can change them.
- If another program changes a file you have open, Notepad says so and never writes over it without asking.
- Text files open in it from Files, and it takes the place of Windows' Notepad in Start and in the dock. Files that belong to your code editor stay with that. In File Explorer it stands under *Open with*.

**Also**
- Menus that are longer than the screen can be scrolled.

## 1.7.0

**More to take out**
- 235 entries instead of 177. New among them: AI agents, Copilot in Office, usage data of Office, Firefox, NVIDIA and developer tools, listening for a wake word, settings and clipboard in the cloud, open hotspots, SMB 1 and other old parts of Windows, AutoPlay, Remote Desktop, and more.
- The settings come from a comparison of ten open debloaters, checked against Microsoft's documentation.
- A fourth level, *Maximum*, takes out everything that can go without breaking something.

**Red warnings**
- Entries that can break something say so in red: printing, the search, Memory integrity, System Restore, the Store and others.
- No level contains a red entry. If you pick one, AntiBloat asks you to confirm it before it starts.
- No entry can switch off SmartScreen or the question for administrator rights, just like updates, the firewall and Defender.

**On GitHub**
- The readme has a tutorial for building AntiBloat from source, which is the recommended way.

## 1.6.1

- The settings say which version you have, who makes AntiBloat, and have a button to the page on GitHub.
- The program file names its maker and its licence.
- `build.cmd` builds AntiBloat with a double-click. With `-Install` it also fetches Rust and the C++ build tools.
- New pages: [all debloat entries](https://github.com/swung-dev/AntiBloat/blob/main/docs/DEBLOAT.md), [how AntiBloat works](https://github.com/swung-dev/AntiBloat/blob/main/docs/ARCHITECTURE.md) and [how to work on it](https://github.com/swung-dev/AntiBloat/blob/main/CONTRIBUTING.md).

## 1.6.0

**Debloat**
- 177 entries instead of 96, with everything Win11Debloat offers for Windows 11: snapping, tabs in Alt + Tab, Windows' own Start menu and taskbar, drive letters, apps of PC makers, Num Lock, Windows Sandbox, Linux and more.
- Where only one of several choices is possible, they stand next to each other.
- Pinned apps of the Windows Start menu can be cleared, and come back exactly as they were.

**Discord calls**
- Every Discord has its own call on the page: Discord, Canary and PTB next to each other.
- Discord no longer comes to the front, opens pages or shows menus while it is used from the panel. That also goes for a Discord that is minimised or in the tray.
- Fixed: the call disappeared as long as a menu or the settings were open in Discord.
- Fixed: after "Copy User ID" a click could meet the voice channel behind the menu. Now nothing is clicked unless the menu is still there, and then only where nothing else is.
- Fixed: a hint in the list of a channel was counted as a person, and the time could jump back.
- Pictures of people load while Discord is minimised, and changes show up to twice as fast.

**Files and Task Manager**
- "New" is gone from the head of both. In Files a right click has New file and New folder.
- The path in Files no longer begins with the drive, and the arrow up is gone. Alt + Up still goes there.
- After an update entries that have grown are no longer reported as "came back".

## 1.5.0

- The call page follows Discord within a third of a second, and private calls work.
- A right click on somebody in a call opens the menu Discord has for them.

## 1.4.5

- A program such as `cmd` typed into the path of Files starts in the open folder.
