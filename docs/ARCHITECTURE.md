# How AntiBloat works

One Rust program without a framework. It draws with Direct2D into plain windows and talks to Windows through the `windows` crate.

## Processes

| Start | What it does | Rights |
|---|---|---|
| `AntiBloat.exe` | The desktop: top bar, dock, Start, panel, tray | User |
| `--guard <id>` | Waits for the desktop to end. Brings the Windows taskbar back, and starts the desktop again after a crash, three times at most | User |
| `--settings [page]` | The settings and the debloater's window | User |
| `--files [path]` | The file manager | User |
| `--view <file>` | The viewer for a picture, video or song | User |
| `--edit [files]` | Notepad. A second start opens a tab in the first | User |
| `--tasks [page]` | Task Manager | User, or administrator if you ask for it |
| `--capture [area, words, color, ruler, film]` | A picture or a film of the screen, with its tools | User |
| `--engine <job>` | Makes the changes of the debloater | Administrator, asked each time |
| `--restore` | Emergency exit: the Windows taskbar comes back | User |

A window that you close ends its process, so it costs nothing afterwards.

## The source

| Folder | What is in it |
|---|---|
| `src/shell` | Bar, dock, Start, panel, tray and menus |
| `src/files`, `src/viewer`, `src/notepad`, `src/tasks`, `src/settings` | One window each |
| `src/debloat` | Catalogue, engine, journal, undo |
| `src/sys` | Everything that asks Windows, Spotify or Discord |
| `src/ui` | Window handling, drawing, text fields, themes |
| `look/` | The optional library for File Explorer and quick settings |
| `catalog/` | Debloat entries, the groups of apps in Start, emoji, and the programs of *Get apps* |

## The debloater

A run goes through the same steps for each change: look at the present state, write the old value to disk, change it, read it back. If one step fails, the others go on and the report names it.

Undo goes backwards through the journal. If somebody has changed a value since, undo leaves it alone and says so. If you go from one choice to another, AntiBloat first takes back the old one. That way your own value stays the one it returns to.

Some entries are more than a registry value: pinned apps in Start, rights on a file, optional parts of Windows. They live in `src/debloat/special.rs`, each with its own way back.

An entry can carry a red line for what can break. No level contains it, and the page before the start asks you to confirm it. Two tests watch over that.

`src/debloat/facts.rs` finds out what your PC uses. An entry with `? keep printer` stays out of all levels on a PC with a printer.

After a Windows update AntiBloat compares the journal with your PC once and offers to put right what came back.

## Notepad

- **Text.** `text.rs` keeps a file in pieces of 16 KB with a running count of bytes and lines. A change touches one piece. A copy shares all pieces, so saving, searching and colouring work on a copy in other threads while you go on writing.
- **Places.** Nobody measures the whole text. The window knows its first line and how far that one is pushed out, and sets only the rows you see. A line of many megabytes is set in pieces.
- **Colours.** `code.rs` reads line by line and hands on what is open at the end of a line: a comment, a text, a script inside of a page. Every 256th line it notes that, so a change near the end does not begin at the top. A language is one entry in the table `LANGS`.
- **Files.** `file.rs` writes the new file beside the old one and then swaps them. Before that it compares time and size, to see whether another program was there.
- **Unsaved text.** `keep.rs` writes it to `%APPDATA%\AntiBloat\notepad` some seconds after a change and when the window closes.

## Low cost

- AntiBloat waits for messages from Windows. It asks in a loop only for things Windows does not report, such as the load of the graphics card.
- It draws when something has changed. Animations stop as soon as nothing moves.
- The bars that move with the music are copied from a strip of ready pictures.
- Start frees its icons when it closes.

## The taskbar

AntiBloat hides the Windows taskbar and reserves the space of its own bar. The guard holds a handle to the desktop process. Whatever ends that process, the guard wakes up and shows the taskbar again.

The bar hides while something is full screen, and its space stays reserved. AntiBloat checks this by itself (`taken` in `src/shell/mod.rs`): Explorer has a message for it, but does not send it each time. A hook on the thread of the window in front reports when that window grows, as it does after F11 in a browser.

## What apps offer by themselves

"New private window" in the menu of a browser comes from the browser. Every program can leave such lines with Windows, which keeps them in `%APPDATA%\Microsoft\Windows\Recent\CustomDestinations`, one file for each app id. `src/sys/jump.rs` reads the tasks in it when you right-click the app, and skips what was opened lately. Only shortcuts are loaded from the file. Lines of apps from the Store are left out: they name no program that could be started.

## Looks

`src/ui/themes.rs` holds the colours as a table, `src/config.rs` the templates. `theme()` puts them together: the shapes of the template, the colours of the theme, then a colour from the wallpaper or the song. What is to be read gets as much contrast as reading needs, whatever colour comes in.

Frosted glass (`src/ui/ground.rs`) is one small, blurred picture of the wallpaper for each screen. Bar, dock and menus cut their piece out of it. It is made when the wallpaper changes and costs nothing afterwards. It shows the wallpaper and not the windows behind.

`src/ui/wall.rs` works out wallpapers from a kind, a number and four colours. The user's own picture is noted in `before.json` first and comes back when AntiBloat closes, also through the guard.

A shared look is a line of text with options from our own table and a checksum. Whatever is not in the table is left out, so nothing in it can start, open or reach anything.

## The sound of the player

`src/sys/hear.rs` asks Windows for the sound of one process and its children (process loopback). It takes 43 thousandths of a second apart into notes with a Fourier transform and forgets them. The thread lives only while the page Music is open and something plays. Only the piece with the bars is drawn anew, at most sixty times a second.

## Mullvad

`src/sys/mullvad.rs` finds `mullvad.exe` through the service of Mullvad, below *Program Files* only. `status --json listen` waits and reports each change, so nothing is asked over and over. Only places that `relay list` has named are handed to the tool. When it is not connected, Mullvad names the place where the user really is: that is thrown away at once.

## What is watched

`src/sys/watch.rs` sleeps until Windows says that a key in the registry has changed: who uses microphone and camera, and what is in autostart. The clipboard history (`src/shell/clips.rs`) first asks whether something is marked as not to be kept, and does not open it then.

## Discord

AntiBloat has no access to your account. `src/sys/discord.rs` reads the window through UI Automation, the interface for screen readers, and only while you look at the call.

- **Reading.** Up to twenty times a second it reads two small parts: the corner with the buttons, and the people in the call. It reads the whole window only when one of them has changed. Discord names its parts with a word and a random ending, so AntiBloat compares the word and works in every language.
- **Menus.** A right click asks Discord to open its own menu, reads the lines and shows them in AntiBloat. What you press there is pressed in Discord.
- **Out of sight.** `veil.rs` hides all of this. A minimised window comes out fully transparent. Over a visible one AntiBloat lays a picture of the window until the work is done.
- **Safe clicks.** Before each press AntiBloat looks up the button, the line and the person again. It closes a menu with Escape. If that fails, it clicks a spot with nothing on it, and only while the menu is still open.

## Spotify

With Spicetify, a small extension (`assets/antibloat.js`) runs inside of Spotify and connects to AntiBloat on 127.0.0.1 with a random key. It brings likes, the queue and lyrics. If Spotify does not start properly after Spicetify was put in, AntiBloat takes everything back.

## Windows' own parts

This switch is off by default. `look/` is a library that goes into Explorer and quick settings and gives them the same look. It holds a handle to AntiBloat and puts back each value and function when AntiBloat ends. If Explorer crashes twice within a minute of loading it, the switch turns itself off.

## Windows of others

- **Live pictures** in the overview, in previews and in *Keep an eye on it* are thumbnails of the window manager of Windows. AntiBloat only says where they go.
- **Places.** `src/shell/zones.rs` looks for the pointer only while somebody drags a window with Shift. `arrange.rs` notes places for each set of screens and gives each window its own one back, first by program and title, then by program alone.
- **Scenes** (`scenes.rs`) note how things were before. Leaving one compares: what the user has changed since stays.

## On the wallpaper

Each thing (`src/shell/widgets.rs`) is a window at the very bottom that says "not me" to every click. It paints only when its text has changed, and never while a window covers the screen. *Show the desktop* lifts the desktop over everything, so they are lifted along for that time.

## Pictures to hand on

Settings can draw a picture of the desktop, and the readme uses the same code (`src/shell/postcard.rs`). It draws everything anew on a thread of its own. Notes, photos, places, days and the text of a command are examples there, never the user's own.

## The internet

`src/sys/net.rs` is the only way out. It takes https only, and only hosts that the caller names. `fresh.rs` asks GitHub for a newer version, compares the SHA-256 of what it loads and lets the new program install itself. `weather.rs` asks Open-Meteo. Both are off until somebody switches them on.

## Files and Notepad in detail

- **Many names at once** (`src/files/many.rs`). Files may take each other's names. Whoever goes to a name that is still taken steps aside under another one first, and the undo goes the same way back.
- **What takes space** (`space.rs`). The upper two floors are handed out to several threads. Links are not followed, and what lies only in the cloud does not count. Of a folder the 70 largest parts keep their names.
- **Comparing** (`src/notepad/compare.rs`) finds the shortest way from one text to the other (Myers), with a limit. A test turns hundreds of random texts into each other with it.
- **Leftovers** (`src/debloat/gone.rs`). A folder is sure only if the program itself has named it, no other program lives in or around it, it is no link, and it is none of the places that belong to everybody. A test holds ten made-up programs with traps against that.

## Films

`src/film.rs` copies the area thirty times a second and hands it to the H.264 encoder of Windows. A picture that comes late is left out. The sign with the time and the red frame are kept off the film by Windows (`SetWindowDisplayAffinity`).
