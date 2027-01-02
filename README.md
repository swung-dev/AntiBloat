# Hyper-Suite

Hyper-Suite takes ads, tracking and unwanted apps out of Windows, can undo it, and brings a set of small, light tools along.

![The first page of Hyper-Suite: choose a level, see what will change](docs/images/home.png)

**Contents:** [What it does](#what-it-does-and-what-it-never-touches) · [Tools](#the-tools) · [Quick start](#quick-start) · [How to use each tool](#how-to-use-each-tool) · [Undo](#how-to-undo-everything) · [Requirements](#what-you-need) · [Privacy](#privacy) · [Measured](#how-much-it-uses) · [Problems](#problems-and-what-helps) · [Build](#build-it-yourself) · [Licence](#licence-and-credits)

## What it does, and what it never touches

New Windows PCs come with a lot that nobody asked for: ads in Start, apps that install themselves, reports to Microsoft, AI buttons, and programs that run in the background all day. The main part of Hyper-Suite, the **debloater**, turns that off.

- You see every change before it is made. You can leave out any line.
- The value from before is written down first. Undo brings back exactly that value.
- Every line says what it does and what you lose.

It never touches the firewall, signing in, your internet connection, audio or Bluetooth. No level turns off Microsoft Defender, Windows Update or the Microsoft Store. If you want to do that against our advice, you have to pick it by hand, and what lowers your protection has to be confirmed twice.

It also promises no wonders. There is no "RAM cleaner" and no "registry cleaner" in it, because they do not help.

Beside the debloater it can look for a newer driver for your graphics card, and keep the drawing of Windows smooth. The rest are light tools for every day, such as a file manager and a notepad.

## The tools

Each tool opens on its own and is gone when you close its window. Hyper-Suite is one program file, and the part of hCord lies beside it in the download.

| Tool | What it is for | Administrator rights | Risk |
|---|---|---|---|
| **Debloater** | Takes ads, tracking, AI and unwanted apps out of Windows | Yes. Windows asks each time | Low with *Light* and *Recommended*. Higher levels take away things some people use |
| **Clean up** | Deletes temporary files and caches | Only for files of Windows | Low. Deleted caches do not come back, your own files are not part of it |
| **Graphics driver** | Finds a newer driver for the card in your PC and installs it | Yes. Windows asks | Medium. The screen goes black for some seconds. It makes a restore point first if that is turned on |
| **Smooth screen** | Starts the drawing of Windows afresh when it has become slow. Off until you turn it on | Yes. Windows asks once | Low. In rare cases Windows signs you out |
| **Files** | File manager with tabs and two sides | No | Low. Deleted files go to the Recycle Bin |
| **Notepad** | Text and code, keeps unsaved tabs | No | None |
| **Viewer** | Pictures, videos and music. Cuts and blurs clips | No | None. Your original stays as it is |
| **Task Manager** | What runs, what it uses, why the PC is slow | Only if you want to end programs of the system | Medium. Ending a program loses what is not saved in it |
| **Screenshot** | An area, a window or the whole screen, to draw on or to copy text from | No | None |
| **hTerm** | A terminal with tabs | No, or yes if you ask for it | What you type decides |
| **hClip** | Saves the last seconds of a game as a video | No | None |
| **hBoard** | Plays sounds with keys, also into calls | No | None |
| **hBrowser** | A private browser on Mozilla's engine | No | Low. Its engine is downloaded from Mozilla first, about 90 MB |
| **[hCord](https://github.com/swung-dev/hCord)** | Discord as a client of its own, with your voice in stereo and 280 plugins. Comes along, ready in the Start menu | No | Medium. Discord's terms do not allow changed clients, and it may close an account for it |
| **hMusic** | Gives your Spotify another look | No | Medium. Spotify does not support changed versions |
| **Desktop** | A bar, a dock and a Start menu instead of the taskbar. Off until you turn it on | No | Low. The taskbar comes back when you turn it off |

## Quick start

1. Open the [newest release](https://github.com/swung-dev/Hyper-Suite/releases/latest) and download `Hyper-Suite-1.0.0.zip`.
2. Check that the download is the right one. Press Start, type `PowerShell`, open it, and enter these two lines:

   ```powershell
   cd $HOME\Downloads
   Get-FileHash .\Hyper-Suite-1.0.0.zip
   ```

   The long line of letters and numbers has to be the same as the SHA-256 on the release page. Capital or small letters make no difference. If it is not the same, delete the file.
3. Right-click the ZIP, choose **Extract All**, and open `HyperDesktop.exe` in the new folder.
4. Windows may say "Windows protected your PC". [Here is why](#problems-and-what-helps). Click **More info**, then **Run anyway**.
5. The page **Home** opens. Nothing has changed yet. Leave the level on **Light**. It only takes away ads, suggestions and reports, and nothing you use stops working.
6. Click **See what will change**. Read the list. Take the tick off every line you want to keep as it is.
7. Leave the tick at **Make a Windows restore point first**. It is a second way back that Windows itself keeps. If System Protection is off on your PC, the page says so and has a button to turn it on.
8. Click **Start**. Windows asks for permission. Click **Yes**.
9. Wait for the page **Done**. It lists what was changed and what was not possible, each read back from Windows. If it offers a restart, save your work first.

That was the first safe cleanup. Use your PC for a few days. If you miss something, [undo it](#how-to-undo-everything). If all is well, you can try *Recommended* the same way.

To keep the program, click **Hyper-Suite** at the left and then **Install** at *Install on this PC*. It needs no administrator rights and starts nothing with Windows. All tools are in the Start menu after that, in the folder *Hyper-Suite*, and hCord is one of them.

Only here for hCord? Skip steps 5 to 9. Install Hyper-Suite, open **hCord** from the Start menu, and go on with [its setup](#hcord).

## How to use each tool

Open Hyper-Suite and click **Tools** at the left. Every tool has a button there. After installing, they are in the Start menu of Windows as well. All details, options and keys are in [docs/TOOLS.md](docs/TOOLS.md).

### Debloater

![The list of changes before anything happens](docs/images/plan.png)

1. Click **Debloat** at the left.
2. Choose a level at the top. Each one includes the levels before it.

   | Level | Changes | What it covers |
   |---|---|---|
   | Light | 24 | Ads, suggestions and telemetry. Nothing you use stops working |
   | Recommended | 60 more | Also AI, widgets and preinstalled apps that few people open |
   | Strong | 38 more | Also background services and features that some people use |
   | Maximum | 27 more | Also apps and comforts you may miss |
   | Bare | 20 more | As little Windows as possible: also Edge, built-in apps, printing, shared folders and indexing. Some of it cannot be undone. Not for most people |

   Another 111 changes belong to no level. They are only made if you pick them by hand.

3. Or tick single changes. Each one says how risky it is and what you lose. Red text means that something can break.
4. Go on as in steps 6 to 9 of the [quick start](#quick-start).

Changes that do not fit your version of Windows are not shown. Levels leave alone what you use: the print service if you have a printer, apps you have opened in the last half year, and apps that may hold work saved nowhere else, such as notes or an unfinished video. An app is removed for every account of the PC, so the list names those before you start. The full list is in [docs/DEBLOAT.md](docs/DEBLOAT.md).

**Browsers** does the same for Edge, Chrome, Brave and Firefox. **Optimise** chooses for a goal: everyday use, games or a weak PC. **Startup** shows what starts with Windows. **Background** (under **Optimise**) shows what runs without a window: programs, and the services and tasks that other programs have left running. It looks at your PC and says for each one why nobody needs it here, for example because its program is gone, or because it is made for laptops. *Recommended* and higher levels take those along.

### Clean up

1. Click **Clean up**. It looks for temporary files, caches and old logs, and shows how much room each place takes.
2. Tick what may go. Passwords, cookies and chats are never part of it.
3. Click the button at the top. The result says how much was freed.

### Graphics driver

1. Click **This PC**, then **Graphics**. You see your card and the driver it has now.
2. Click **Check now**. For cards of NVIDIA, NVIDIA is asked. For all others, Windows Update is asked, which has drivers of every maker.
3. If there is a newer one, you can download and install it. Save your work and close games first: the screen flickers, and can be black for some seconds.
4. If something looks wrong afterwards, restart the PC once. If that does not help, use the restore point.

### Smooth screen

Windows has one process that draws everything on the screen (dwm.exe). When a PC runs for days, it can become slow, and dragging a window stutters.

1. Click **This PC**, then **Screens**.
2. At **Keep the screen smooth by itself** choose **When it is slow** or **Every hour**. Windows asks for permission once.

*When it is slow* looks for a second every half hour, and starts the drawing afresh when it has become slow and nobody has used the PC for 5 minutes. *Every hour* does it about once an hour, as soon as nobody has touched the PC for 20 seconds. The screen is black for a moment. Neither does it during a game, a video, a call or a film of hClip; the replay of hClip begins anew by itself. Your windows stay open. In rare cases Windows signs you out, and what was not saved is lost. Leave it off if you do not want that risk.

### Cursor

![The page Cursor with its shapes](docs/images/cursor.png)

1. Click **Look**, then **Cursor**.
2. Choose a shape: a plus, a crosshair, a dot, a ring and others, or one of four arrows. It changes at once in all of Windows.
3. Below, choose a colour, the outline and the size. **Your own file** takes a pointer (`.cur`, `.ani`) or a picture.
4. **Yours** brings back what you had before.

### Files

![Files](docs/images/files.png)

1. Open a folder at the left, or click the path at the top and type one.
2. **Ctrl + T** opens a tab, **F8** shows two folders side by side.
3. The right mouse button has everything else: copy, rename, pack, compare, find duplicates, show what takes the room.
4. **Ctrl + Z** takes back moving, renaming and deleting.

### Notepad

![Notepad](docs/images/notepad.png)

1. Write. Tabs and unsaved text are still there the next time.
2. **Ctrl + S** saves, **Ctrl + F** finds, **Ctrl + H** replaces.
3. **Ctrl + Shift + P** lists everything it can do.

### Viewer

![Viewer](docs/images/viewer.png)

1. Open a picture, a video or a song in Files.
2. The arrow keys show the next one. The mouse wheel zooms.
3. In a video, press **X** to edit: drag over what nobody should see, or cut the start and the end. **Save a copy** writes a new file.

A blur can sometimes be made readable again. Use black for passwords, names and addresses.

### Task Manager

![Task Manager](docs/images/tasks.png)

1. *Processes* shows what runs and what it uses. Click a column to sort.
2. To end a program, choose it and click **End**. Text that is not saved in it is lost.
3. The page *Why is it slow* says in plain words what holds the PC up.

### Screenshot

1. Click **Open** beside *Screenshot* on the page **Tools**. The screen gets a little darker.
2. Pull a frame, or click a window. **Esc** stops it.
3. The picture is in the clipboard and saved. Click the small picture in the corner to draw on it.

### hTerm

![hTerm](docs/images/term.png)

1. Type a command and press Enter, as in any terminal.
2. **Ctrl + Shift + T** opens a tab, **Ctrl + Shift + D** splits the window.
3. The menu beside **+** chooses PowerShell, Command Prompt, Git Bash or WSL.

### hClip

![hClip](docs/images/hclip.png)

1. Turn on **Replay**. While a game is open, the last 30 seconds are kept in memory.
2. Press **F8** in the game. The clip is saved in *Videos\hClip*.
3. **Alt + F9** starts and ends a longer recording.

The microphone is off until you turn it on.

### hBoard

![hBoard](docs/images/board.png)

1. Drop sound files on the window. Click one to hear it.
2. Give a sound a key. It works in games too.
3. For calls you need a virtual cable such as VB-CABLE or Voicemeeter: choose its input in hBoard, and its output as the microphone in Discord.

### hBrowser

![hBrowser](docs/images/web.png)

1. Open it. The first time it asks to download its engine from Mozilla, about 90 MB. Mozilla's signature is checked.
2. Use it like any browser. On the first page you choose whether uBlock Origin blocks ads and trackers, and whether Privacy Badger helps as a second net. Extensions of Firefox work.
3. The button with the two sliders at the upper right has the rest: how private it is, and how much memory it may use.
4. **Ctrl + Alt + H** hides the browser at once.

It is not made or approved by Mozilla.

### hCord

![hCord](docs/images/cord.png)

hCord is installed together with Hyper-Suite. It is a client of its own: a Discord you already have stays as it is, and both can be open at once.

1. Press Start, type `hCord` and open it.
2. Click **Download with updates**. It gets Discord's new native program from Discord, about 230 MB, and checks Discord's signature. *Without updates* works too, but Discord closes security holes in its updates.
3. Sign in, with the QR code or your password.
4. Click the button with the sound bars at the top of the window. Press **Hear yourself** and speak: that is what the others get, in stereo, without Discord's filters. Set volume, width, tone and boost as you like them. They save themselves.
5. Open Discord's settings and click **Plugins** below *hCord*. Switch on what you want. Nothing needs a restart.

People on hCord see a badge at each other, and hCord's icon instead of "Desktop". For that your status says "Playing hCord". Turn it off in the settings of the plugin *HCordBadge* if you do not want that.

**"No Access"?** Discord decides which accounts may use its new program. Open Hyper-Suite, click **Tools**, and turn off **hCord on Discord's new program**. hCord then uses the program most people have, with stereo but without the plugins.

Discord's terms do not allow changed clients, and it may close an account for it. hCord has its own page with everything else: [github.com/swung-dev/hCord](https://github.com/swung-dev/hCord).

### hMusic

![hMusic](docs/images/music.png)

1. You need the Spotify from spotify.com. The one from the Microsoft Store cannot be changed.
2. Choose a look, or change colours, background, panels and text yourself. The small Spotify at the right shows the result.
3. Click **Apply to Spotify**. Spotify closes for a moment.
4. **Remove from Spotify** puts Spotify back as it was.

Spotify does not support changed versions, and its terms may not allow them. After an update of Spotify you may have to apply the look again.

### Desktop

![The desktop with bar and dock](docs/images/desktop.jpg)

1. Click **Desktop** at the left and turn it on. The taskbar of Windows goes, a bar and a dock come.
2. Press the Windows key and type: an app, a file, a sum such as `15% of 80`, or `10 min` for a timer.
3. Right-click the bar for its settings.
4. To get the taskbar back, turn the desktop off on the same page.

## How to undo everything

**One change, one run, or all of them:**

1. Open Hyper-Suite and click **History and undo**. It lists every change that is in effect, with the value from before.
2. Click **Undo** beside a change, **Undo this run** for everything from one time, or **Undo everything** at the top.
3. Windows asks for permission. Click **Yes**.
4. Restart the PC if the page offers it.

A value that somebody else has changed since then is left alone, and the page tells you.

**With the restore point,** if Hyper-Suite no longer starts:

1. Press Start, type `restore point`, and open **Create a restore point**.
2. Click **System Restore**, choose the point named *Hyper-Suite*, and follow the steps. Your own files stay.

**The tools:**

- *hMusic:* click **Remove from Spotify**.
- *Smooth screen:* turn the switch off again on the page **Screens**.
- *Desktop:* turn it off on the page **Desktop**.
- *Everything:* undo the changes to Windows first. Then remove Hyper-Suite under Windows Settings, Apps. It asks whether to keep what you have saved, and tells you if changes to Windows are still in effect.

**What cannot be undone completely:**

- **Removed apps** are installed again from the Microsoft Store. If the Store no longer has an app, it does not come back. Settings and data inside a removed app are gone. The list says so before you start.
- **Deleted files** of *Clean up* are gone. Windows and your programs make new ones when they need them.
- **A new graphics driver** has no undo button. The restore point from before the installation brings the old one back.

## What you need

- Windows 11, or Windows 10 22H2 (build 19045), on a normal Intel or AMD PC (64 bit).
- About 50 MB of room, 40 of them for hCord's part. hBrowser needs about 320 MB more for its engine, hCord about 680 MB for Discord's program. Both are only loaded when you open them.
- No other program, no account, no .NET.

**Really tested on:**

- **Windows 11 Enterprise 26H2** (build 26300) in a virtual PC: the strongest level with all below it, 148 changes with 312 single steps. None failed. After a restart, Defender, the firewall, the internet, sound, the Store and Windows Update still worked. After undo and another restart, every setting was back at its old value. Windows had no copy left of the 32 removed apps, so they have to come from the Store again.
- **Windows 11 Home 26H2** on a normal PC: the tools, the desktop, the update from version 2.1.0, and the refresh of the screen every hour while hClip keeps its replay.

**Not tested:** a real Windows 10 (the settings only in a stand-in), the 111 changes by hand on a real Windows, removing Hyper-Suite again, and installing a graphics driver from the page. No PC with a card of AMD or Intel was there to try it.

Windows on ARM and Windows in S mode are not supported.

## Privacy

Hyper-Suite sends nothing by default. It has no account, no telemetry and no adverts.

| What can go online | When |
|---|---|
| Weather, wallpapers from the internet, the check for new versions | Off until you turn it on |
| A newer graphics driver, new apps, *Download Spicetify*, a web search | Only when you press it |
| hBrowser and hCord | Only while you use them. hBrowser asks you first about everything it does beyond the sites you open. hCord is Discord's program without its reports. If you chose updates, it asks GitHub and Discord once a day for newer versions |

Each switch says beside it who is asked and what is sent. Nothing ever asks where you are.

| What is stored | Where |
|---|---|
| Settings, notes, open tabs, what you used last, the log | `%APPDATA%\Hyper Desktop` |
| Data of hBrowser and hCord, looks for Spotify | `%LOCALAPPDATA%\Hyper Desktop` |
| The list of changes to Windows, for undo | `C:\ProgramData\Hyper Desktop` |

To see or delete it, click **Hyper-Suite** at the left and open **Privacy**. Every connection and every file is listed in [docs/PRIVACY.md](docs/PRIVACY.md).

## How much it uses

Measured with the finished program on an ordinary PC (Intel Core i5-12400, 16 GB, Windows 11 26H2, 1920 x 1080), over 12 to 30 seconds while the PC was in use:

| Part | Memory | Processor, of one core |
|---|---|---|
| Hyper-Suite, the window with all pages | 25 MB | 0 to 2 % |
| The desktop: bar, dock and Start, with music playing | 30 MB | 1 to 2 % |
| Task Manager, open | 34 MB | 0.4 to 1.8 % |
| hClip, keeping the last 30 seconds of the whole screen at 60 pictures a second | 129 MB | 0.9 % |

hCord is heavier, because it is Discord's own program. But it needs far less than the Discord most people have. All did the same kind of things with a made-up account: channels full of pictures, the emoji list and the settings, then minimized. The native ones went through six channels twice, the others through twelve.

| | Discord | hCord | The other hCord |
|---|---|---|---|
| In memory after use | 870 to 920 MB | 112 MB | 590 to 600 MB |
| In memory while minimized | 550 to 600 MB | 103 MB | 50 to 60 MB |
| Processor at rest, of one core | 0.3 % | about 1 % | 0.2 % |
| Processor for the browsing | 27 s | 6 s | 33 s |
| Processes | 6 | 1, and a guard of 1 MB | 6 |

hCord uses Discord's native program, and its plugins are included in the numbers. A real account with many servers needs more: about 320 MB after a call, and up to 590 MB while it shares the screen. Both were measured before hCord learned to save there: in the test, sharing the screen now takes about 40 MB less memory, 40 MB less of the graphics card's, and no video decoder, and ten servers full of pictures add 11 MB instead of 35. At rest it uses no measurable part of the graphics card. The other hCord is described in [Tools](docs/TOOLS.md#the-other-hcord).

On a new Windows 11 in a virtual PC, the first window took 17 MB and no processor time at rest, and nothing kept running after it was closed. hBrowser needs far more, as every browser does: about 250 MB when empty, 466 MB with ten tabs in our test.

## Problems and what helps

**"Windows protected your PC".** This is SmartScreen. It warns about programs that are not signed or that few people have opened yet. Hyper-Suite is not signed, because a certificate costs money every year. The warning does not say that something was found. Compare the checksum as in step 2 of the [quick start](#quick-start). If it is the same, the file is the one from the release page. Then click **More info** and **Run anyway**. If you would rather not trust a finished file, [build it yourself](#build-it-yourself).

**My antivirus reports it.** A program that changes many settings of Windows can look suspicious to a scanner. Do not turn your antivirus off. Compare the checksum first. If it is not the same, delete the file. If it is the same, you can have the file looked at on [virustotal.com](https://www.virustotal.com), and please [report it](https://github.com/swung-dev/Hyper-Suite/issues).

**The question for administrator rights says "Unknown publisher".** That is because the program is not signed. Only click **Yes** if you have just started something in Hyper-Suite. More about this is in [SECURITY.md](SECURITY.md).

**Something is missing after debloating.** Open **History and undo**, find the change, click **Undo**, and restart the PC.

**Something came back after a Windows update.** Windows does that. The page **Home** tells you what came back, with a button to remove it again.

**Dragging windows stutters.** Open **This PC**, **Screens**. The page measures what a picture costs Windows, and has a button to refresh the drawing at once.

**hCord says "No Access".** See [hCord](#hcord): one switch on the page **Tools** helps.

**No taskbar.** Open `HyperDesktop.exe` again: while the desktop runs, that opens the settings, and you can turn it off there. If there is nothing on the screen at all, press **Ctrl + Shift + Esc**, choose *Run new task*, and type `explorer.exe`.

**Files or hClip cannot save something.** "Controlled folder access" of Windows Security blocks programs it does not know. The page **Hyper-Suite** says so and has a button to allow Hyper-Suite.

**Spotify looks wrong or stays empty.** Open hMusic and click **Remove from Spotify**.

Something else? [Open an issue](https://github.com/swung-dev/Hyper-Suite/issues). For security problems, please use the way described in [SECURITY.md](SECURITY.md).

## Build it yourself

You need Git, and a lot of patience the first time: the build tools of Microsoft are several GB. Open PowerShell and enter:

```powershell
winget install --exact --id Git.Git
git clone https://github.com/swung-dev/Hyper-Suite
cd Hyper-Suite
.\scripts\build.cmd -Install
```

`-Install` gets Rust and Microsoft's C++ build tools if they are missing. If Git was new, open a new PowerShell window before the second line. The finished program is `dist\HyperDesktop.exe`. hCord's part is not in it: hCord loads that from its own releases when you open it the first time, or you [build it](https://github.com/swung-dev/hCord#build-it-yourself) as well.

To run the tests:

```powershell
cargo test
python tests/run.py
```

The first line runs the tests in the code. The second one starts the built program, opens every tool, measures it and closes it. It needs [Python](https://www.python.org) 3.10 or newer. Both use an invisible desktop and change nothing on your PC. How the program is made is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and how to help in [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md).

## Licence and credits

Hyper-Suite is under the [MIT licence](LICENSE). hCord, which comes along in the download, is a program of its own under the [GPL 3 or later](https://github.com/swung-dev/hCord/blob/main/LICENSE), with its source at [swung-dev/hCord](https://github.com/swung-dev/hCord). Hyper-Suite contains work of other people, among them Win11Debloat, K Suite and the libraries of the Rust project. All of them are named with their licences in [docs/THIRD-PARTY.md](docs/THIRD-PARTY.md).

Windows, Discord, Spotify, Firefox and other names belong to their owners, who have nothing to do with this project.
