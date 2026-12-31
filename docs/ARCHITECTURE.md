# Architecture

One Rust binary, no framework. Drawing is Direct2D in software mode into layered windows. System access goes through the `windows` crate.

## Processes

| Command line | Purpose | Rights |
|---|---|---|
| `HyperDesktop.exe` | Shell: bar, dock, Start, panel, tray | User |
| `--guard <pid>` | Watchdog. Restarts the shell after a crash (up to three times) and restores the taskbar | User |
| `--settings [page]` | Settings and debloater UI | User |
| `--files [path]` | File manager | User |
| `--view <file> [edit]` | Image, video and music viewer, edits clips | User |
| `--term [folder] [-d folder] [-p shell] [-e command]` | hTerm | User, or elevated on request |
| `--board` | hBoard | User |
| `--web [--private] [address]` | hBrowser | User |
| `--cord` | hCord: the icon beside the clock, and the start of its window | User |
| `--music [play]` | hMusic, or only Spotify with its look | User |
| `--pick window` | Files for a dialog of another program | User |
| `--clip [open, quiet, film, save, end]` | hClip: replay, recording and its window. Only while a game, a recording or the window needs it | User |
| `--edit [files]` | Notepad. A second start opens a tab in the first | User |
| `--consoles <back> <text>` | Colours of the classic consoles, ends at once | User |
| `--tasks [page]` | Task Manager | User, or elevated on request |
| `--capture [area, words, color, ruler, film]` | Screenshots, OCR, colour picker, ruler, recording | User |
| `--wallpaper` | Animated wallpaper, only while it is on | User |
| `--engine <job>` | Applies debloat changes | Elevated, with a prompt each time |
| `--allow` | Asks Windows to allow Hyper in protected folders, ends when it has an answer | User, starts `--engine` |
| `--allowed`, `--put` | Takes files that wait to their place. `--allowed` also opens Files, Notepad and the shell again | User |
| `--restore` | Restores the Windows taskbar | User |

Closing a window ends its process.

## Source

| Path | Content |
|---|---|
| `src/shell` | Bar, dock, Start, panel, tray, menus, widgets |
| `src/files`, `src/viewer`, `src/notepad`, `src/tasks`, `src/settings` | The other windows |
| `src/hclip` | Replay and recording |
| `src/term` | Terminal |
| `src/board` | Soundboard |
| `src/ui/kit.rs` | Buttons, sliders and title bar for the windows of the newer apps |
| `src/debloat` | Catalogue, engine, journal, undo |
| `src/sys` | Windows APIs, Spotify, Discord, Mullvad, network |
| `src/ui` | Windows, message loop, drawing, text input, themes |
| `look/` | Optional DLL that themes Explorer |
| `catalog/` | Debloat entries, app categories, emoji, winget list |

## Debloater

For each change the engine reads the current state, writes it to the journal, applies the change, and reads it back. A failed step doesn't stop the others.

Undo walks the journal backwards. Values that were changed by someone else in the meantime are left alone and reported. Switching between exclusive options reverts the old one first, so the journal always holds the original value.

Changes that aren't plain registry values (Start layout, ACLs, optional features) are in `special.rs`. `facts.rs` detects what the PC uses; an entry with `? keep printer` isn't part of a level if there's a printer. `watch.rs` compares the journal with the system after a Windows update.

## Controlled folder access

`debloat/allow.rs` puts Hyper's own programs on the list of allowed ones in Windows Security: the entry `system.allowed` of the catalogue, through WMI (`MSFT_MpPreference`, methods `Add` and `Remove`, the same as `Add-MpPreference`). Windows allows a program by its path and takes `*` for a folder, so the engine of hBrowser stays allowed after its updates. Only the user can turn off what stands in the way (Tamper Protection, rules of a company); then it is told and nothing stays behind.

- The list can only be read with rights. Every elevated run says whether Hyper is on it (`News::Allowed`), and the settings keep that with the time. The log of Defender (event 1123) tells everybody what was blocked and when.
- A permission counts for programs that start after it. `waiting::put` writes a file, or lets it wait in Hyper's folder when Windows blocks the place. A process that is started afterwards moves it. It never replaces a file that is there, so nobody can use Hyper to change what Windows protects.
- Copying in Files cannot wait and is done once more. Files and Notepad are opened again with their tabs and texts.

Check on a real PC, as administrator: `set HYPER_REAL=1`, then the test program with `--ignored --exact debloat::allow::tests::the_real_list --nocapture`. It adds two paths that do not exist and takes them away.

## Browsers

`debloat/browsers.rs` knows the browsers, their policy keys and their folders. Chromium turns secure DNS off when it finds a machine policy and `DnsOverHttpsMode` is not one of them (`stub_resolver_config_reader.cc`); Brave has taken that out, Firefox does something similar for its rollout. So `chrome.dns`, `edge.dns` and `firefox.dns` copy the setting of the user into a policy. They are never chosen by hand: `? with chrome.dns` brings one along with every entry that needs it, and it goes with the last of them (`catalog::along`).

Policies that Chromium marks as sensitive are ignored on PCs without a domain, `MetricsReportingEnabled` for example. To check all names against the templates of the makers: put `chrome.admx`, `brave.admx` and `msedge.admx` in a folder and run `AB_TEMPLATES=<folder> cargo test every_policy_exists -- --ignored`.

## Optimize

The page Optimize (`settings/optimize.rs`) is another way to choose from the same catalogue: `? for games` lets a goal choose an entry, `? also games` only shows it there. `facts::goal()` suggests a goal from memory, threads and the games Windows knows.

`shell/boost.rs` works while a game is in front. The hub tells it about each new window in front; a thread starts with the first game and ends with the last. It writes the priority, power throttling and memory priority of each program to `boost.json` before it changes them, looks every 20 seconds for programs that came later or are heard by now, and puts everything back as soon as another window is in front. Programs that were started by one that had stepped back inherit its priority, so those are put right as well. After a crash the next start reads the file.

`sys/idle.rs` finds programs without a window. `sort` is pure: it leaves out the families of everything with a window and of everything that runs scripts, groups the rest by the folder of the program, and says which of them nobody needs (`KNOWN`). The shell calls `minute`, which looks every third minute and only when something is switched on. `due` wants ten minutes without work before a program is ended.

## hClip

One process with two parts: a hidden hub (`mod.rs`) and the window (`window.rs`). The shell starts it when `boost::game` finds a game in front and Replay is on; it ends 4 seconds after nothing needs it.

- `engine.rs`: Windows.Graphics.Capture gives the picture of the screen as a texture, the video processor of Direct3D 11 fits it into the film and turns it into NV12, and a hardware encoder of Media Foundation packs it as H.264. One thread, one tick per picture. The rate is constant: without a new picture the last one is packed again. Another program can keep the encoder busy, so up to 10 pictures wait in a queue.
- The quality is a fixed quantizer. Drivers accept `AVEncVideoEncodeQP` in every form, but NVIDIA's only follows a plain 64 bit number.
- `store.rs`: ring of packed pictures and PCM, all in time since Windows started. It is cut at whole pictures, which come every 2 seconds, so a clip can be up to 2 seconds longer than asked for.
- `sound.rs`: WASAPI loopback and microphone. Windows stamps loopback sound with the moment it will be heard, about 90 ms ahead with Bluetooth, and that is taken out.
- `mux.rs`: the sink writer puts the packed pictures into an MP4 as they are and packs only the sound. Replay and recording share one encoder.
- `obs.rs`: reads `user.ini`, `basic.ini`, the scene file and `recordEncoder.json`.

Measure on the real screen: `AB_TO=<file.mp4> AB_SECONDS=20 cargo test --release hclip::engine::tests::real -- --ignored --exact --nocapture`.

## hTerm

- `pty.rs`: a pseudo console of Windows (ConPTY). One thread reads, one writes, one waits for the end. The program waits when more than 2 MB are not shown yet.
- `vt.rs`: turns the output into cells. A cell takes 16 bytes; letters with signs on them are kept once in a list. Lines have a number that never changes, so a selection stays in place while text scrolls.
- `draw.rs`: letters of one weight are drawn in one go, wide and unusual ones each in their own cell. Lines, blocks, braille and arrows are drawn by hand, because fonts leave gaps between them.
- `shells.rs`: PowerShell and Command Prompt are started with a prompt that reports the folder (OSC 9;9). Other shells are asked through their memory.
- Only `http` and `https` links open. The clipboard can be written by programs, never read.
- `keys.rs`: Windows asks for whole keys (win32-input-mode) and makes bytes or key records of them, as the program wants it. Programs that ask for the keyboard protocol of kitty get its first flag. Shift + Enter carries a line feed for programs that take pastes, so it is a new line in them without any protocol.
- The console of Windows answers some questions itself and never passes them on: DA1, DECRQM and the colours (OSC 10 and 11). `COLORFGBG` tells programs whether the ground is dark. Marks such as synchronized output arrive before the text they enclose.
- A program without a path is looked up in the PATH of a new sign-in, also when it is a script. Claude Code, Codex, Gemini and OpenCode are typed into a shell, which is still there when they end.

## hBoard

`engine.rs` has one thread for each output, because two devices have two clocks. Both keep their own place in every sound and sleep while nothing plays. Microphone and program go through a buffer of at most a tenth of a second.

## Files for other programs

- The shell hears that a dialog comes to the front (`EVENT_SYSTEM_FOREGROUND`), 30 to 200 ms before it can be seen. If it is one for files, it is made transparent and `--pick` starts for it.
- `files/pick.rs` reads kind, folder, types and name from the dialog with ordinary window messages. The answer is typed into its name field and its button is pressed. A folder needs the button twice.
- When anything is not as expected, or the process ends without an answer, Windows' dialog is shown again. The tests open real dialogs on an invisible desktop.

## Settings about the PC

`settings/pc`: every page is a list of rows with a title and one kind of control. They are read and changed on a thread. Wi-Fi networks nearby are never asked for, because Windows treats that as a question about the location of the PC. A test keeps such calls out of the source. A change that could make the screen black comes with its way back.

## hBrowser

`web` is only the start and the small window that loads the engine. `fox` looks after the engine: `load` gets the newest ESR from Mozilla, checks the signature (`signed.rs`), unpacks it, removes the files in `NOBODY` and calls `put`. `put` runs before every start as well. It restores each file of ours and deletes everything else in the folders where a script could be slipped in.

Everything the browser does itself is JavaScript in `src/fox/inside` and runs in the engine with all rights. `build.rs` puts the folder into the program.

- `bloat.cfg` is read by the engine while it starts. It sets the defaults, locks what must stay off, and loads `main.sys.mjs`. The settings of the user are not there yet at that point, so `begin` only does what cannot wait and `rest` does the others.
- `brand.rs` makes `hBrowser.exe` out of `firefox.exe`: its signature comes off, name, details and icon are ours. The licence and Mozilla's rules for its names ask for that. The unchanged file stays beside it, because the part for protected video (Widevine) checks it.
- `crashhelper.exe` stays. Without a catcher Windows shows a message box for every helper that breaks, if its error reports are switched off. `crash.sys.mjs` deletes what it writes.
- `net.sys.mjs` is the one place every request passes. `guard.sys.mjs` adds the rules: each gets a request and answers with a reason to stop it, another address, or nothing.
- `actors/` stand beside each page. The page cannot see them. What they send is only believed as far as it concerns their own page. Processes of pages cannot read settings that are text, so only numbers and switches reach them.
- `limits.sys.mjs` measures the private working set of every process and unloads tabs. The processor is limited by a job object (`system.sys.mjs`), which works while the browser runs.
- `cookies.sys.mjs`: the engine opens its cookies after `begin`, so the file is unlocked there. It is locked again in `profile-before-change-telemetry`, when the engine has closed it. The write-ahead log has to be folded in first.
- `logins.sys.mjs` gives the store of passwords a random primary password and keeps that with DPAPI. Setting the same password again signs in without a question.
- `pretend.sys.mjs`: the engine's part for places stays locked off. Even its own way of overriding a place asks Windows first, so the page gets an object of ours.
- Pages of ours are `chrome://bloat/content/`. No site can open or embed them. They get the modules with `ChromeUtils.importESModule`, because a normal import would make a second copy.
- `look.json`, `rest` and `old.json` in `%LOCALAPPDATA%\Hyper Desktop\Browser` are how Hyper talks to it: colours, a game runs, data of the first hBrowser. The other way is `-bloat word`, with the words in `words.sys.mjs`.
- On a desktop nobody sees the engine cannot start its graphics process. Tests set `security.sandbox.gpu.level` to 0 there. The product never does.

- `keep.sys.mjs` holds the small things (notes, rules, typed text, reminders). Each kind is one file, locked with DPAPI. Settings of the engine are never used for them, because those lie open.
- `rules.sys.mjs`: a page process asks for the rules of its own site only. Whose rules it gets is decided by what the engine says about the page. Scripts of the user run in a sandbox with the rights of the page.
- `commands.sys.mjs` is one list of patterns. What is not in it goes to the search.
- `tricks.sys.mjs` and `grabbing.sys.mjs` run beside the page and only hand over plain data. `grab.sys.mjs` writes the files and escapes everything. Cells of a table are written as text, so a page cannot bring a formula.
- `sync.sys.mjs`: every PC writes one file and reads the others. AES-256-GCM, the key from the word with PBKDF2 (600,000 rounds). What comes in is checked like something from outside.

## hCord

- `cord/mod.rs` is a small process with the icon, its menu and the two keys. The window is the engine with the profile `cord`, see `cord.sys.mjs`. `System.mark` puts a property on that window, so the shell can tell it from the browser.
- The window tells its state through `cord.txt` and a message: numbers and switches only. The other way is `-bloat word`.
- `hCordChild` finds the two switches in Discord's corner by the part of the class name before the hash, like `sys/discord.rs` does. It presses and reads them and loads the design, nothing else.
- `discord.css` is the design. It names places like `@chat.form` and never a class of Discord, because those end in letters that change. `parts.sys.mjs` reads Discord's style sheets, finds the letters by names that belong together, and puts them in. A rule whose place is missing is left out. Discord loads styles when it needs them, so this happens again whenever a sheet is added.
- Entries of lists are hidden by `data-list-item-id`, links by their address. Never by words, because those depend on the language.
- To work on it without an account, Discord's page can run against a small server with made-up data (gateway, messages, members). Nothing of it is in the repository.
- Every page that is not Discord's is stopped before it is asked for and handed to the browser of the user. Only `http` and `https` go to `ShellExecute`.

## hMusic

- `look.rs` is one table of everything that can be set. The files, the window and the styles go by it, and what is not in it is left out when a look is read.
- `weave.rs`: Spotify reads its pages from a folder as well as from `xpui.spa`. The package moves to `%LOCALAPPDATA%\Hyper Desktop\Music`, and the folder gets our script and style sheet. `relight.rs` gives the colours in Spotify's own styles names.
- `dress.rs` writes `look.css` and `look.json` into that folder. `inside/page.js` reads them every few seconds, so changes need no restart.
- `plugins.rs` lets Spicetify work on a copy, without a way to the internet, and takes the result.
- `work.rs` does all of it beside the window. The shell calls `minute` and `follow`.
- `the_real_one` and `the_whole_way` (ignored tests) work on a copy of the Spotify of this PC. The first one says which names the styles hold on to are gone after an update of Spotify.

## Notepad

- `text.rs`: text as 16 KB chunks with running byte and line counts. Clones share chunks, so worker threads get cheap snapshots.
- `view.rs`: only visible rows are laid out. The scroll position is a line plus an offset, because the total height is unknown with word wrap.
- `code.rs`: line based tokenizer. The state at every 256th line is cached.
- `file.rs`: writes to a temp file and swaps it in, after checking for outside changes.
- `keep.rs`: session and unsaved texts in `%APPDATA%\Hyper Desktop\notepad`.

## Shell

- `order.rs`: the box behind Win + R. Names come from App Paths and the folders in `PATH`, read each time it opens.
- `trail.rs`: pointer blur. One raw input message wakes its thread, then it follows the pointer once per picture of the screen until the pointer rests.
- `sys/pointers.rs`: draws the pointers and writes them as `.cur` and `.ani`. Windows refuses an `.ani` that holds a picture of 128 pixels.

The hub window receives shell hook, WinEvent and session notifications and posts them to the parts. Polling is only used where Windows has no event, e.g. GPU load. Windows repaint when their state string changes, and animation timers stop when nothing moves.

The taskbar is hidden and the bar registers itself as an app bar. In full screen the bar hides but keeps its space. `ABN_FULLSCREENAPP` isn't reliable, so `taken()` checks the active window itself, and what lies behind it if that window is small. Some games in windowed full screen start where the free area starts, as large as the screen: `win::sunk` recognises them and `windows::lift` moves them to the corner of the screen, with one `SetWindowPos` from outside.

Dropdowns (`hang.rs`) report their horizontal position to the bar, which interrupts its bottom line there. Both draw the same curve, so it looks like one outline.

There is one desktop. `sys/desktops.rs` closes extra ones with Windows' own shortcut, because there is no public API, and Windows moves their windows over. Nothing is sent while something is in full screen.

Jump list tasks are read from `%APPDATA%\Microsoft\Windows\Recent\CustomDestinations` (`sys/jump.rs`).

## Themes

`ui/themes.rs` has the palettes, `config.rs` the layouts. `theme()` merges layout, palette and accent, and raises contrast where it's too low. The frosted background (`ui/ground.rs`) is a small blurred copy of the wallpaper per monitor.

A shared look is a list of option values with a checksum. Unknown options are dropped, and options that start programs or use the network are never part of it.

## Wallpapers

`assets/wall.hlsl` holds one pixel shader per generated wallpaper. `build.rs` compiles them into the program, and `ui/wall.rs` runs them, in tiles for still pictures. Landscapes are split: the terrain is drawn once into a texture, only mist, sand and stars are drawn in every frame.

`alive.rs` is the process for animated wallpapers. It puts one window per screen between the wallpaper and the desktop icons (`Progman` since Windows 11 24H2, `WorkerW` before), draws at a reduced size and at the frame rate of the effect (`FX` in `ui/wall.rs`), and looks every 0.6 seconds at 112 points of the screen to see how much of the desktop is free. It stands still below 6 %, when other programs use more than 80 % of the processor, and after three minutes without input.

`sys/walls.rs` picks one. Each category has its queries, tags that a picture must have, and tags that rule it out. It searches wallhaven.cc (`purity=100`), rates the thumbnails by how much of them is black or white, checks the tags of the chosen picture, and maps the background to pure black or white. If a category has nothing, the next chosen one is asked, and the current picture stays if none has. The gallery in the settings (`settings/gallery.rs`) uses the same queries.

Pictures move through `ps_still`. `ui/wall.rs` writes a soft depth map into the alpha channel: subjects stand out from a flat ground, landscapes are nearer at the bottom. The shader shifts near parts more than far ones and draws the effect in front of and behind the subject. `walls::suits` chooses the effect from the tags.

`sys/engine.rs` reads what Wallpaper Engine has on the PC: `project.json`, and for scenes the pictures in `scene.pkg` (LZ4, DXT1/3/5, or image files), put on top of each other.

`sys/look.rs` sets the wallpaper. The user's own is saved in `before.json` and restored on exit, or by the watchdog.

## Audio

`sys/hear.rs` captures a single process with process loopback and runs an FFT for the visualiser. The thread only runs while the visualiser is visible.

## Spotify

`assets/hyper.js` is a Spicetify extension that connects to a WebSocket on 127.0.0.1 with a random key. It provides likes, queue, lyrics and volume. If Spotify doesn't start properly after patching, everything is rolled back.

## Mullvad

`sys/mullvad.rs` uses `mullvad.exe` from the installed service. `status --json listen` pushes changes. While disconnected Mullvad reports the real location, which is discarded.

## Discord

`sys/discord.rs` reads the window with UI Automation while the call page is open. Only the voice panel and the participants are polled, a full read happens when the structure changes. Elements are matched by CSS class names without their hash, so the language doesn't matter.

`discord/veil.rs` keeps the automation invisible: minimised windows are restored fully transparent, visible ones are covered with a screenshot of themselves. Before every click the target element is looked up again.

## Explorer theming

Off by default. The DLL in `look/` is loaded into Explorer and the shell flyouts and restores everything when Hyper exits. If Explorer crashes twice shortly after loading it, the option turns itself off.

## Network

`sys/net.rs` is the only code that opens connections: HTTPS with a host whitelist per caller. Used by the update check, the weather and the wallpapers.
