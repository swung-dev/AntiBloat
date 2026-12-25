# Changes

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
