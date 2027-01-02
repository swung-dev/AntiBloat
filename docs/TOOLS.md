# The tools in detail

The [README](../README.md) shows the first steps. This page has the options, the keys, and what is good to know.

[Debloater](#debloater) · [Clean up](#clean-up) · [Graphics driver](#graphics-driver) · [Drivers](#drivers) · [Smooth screen](#smooth-screen) · [Files](#files) · [Notepad](#notepad) · [Viewer](#viewer) · [Task Manager](#task-manager) · [Screenshot](#screenshot) · [hTerm](#hterm) · [hClip](#hclip) · [hBoard](#hboard) · [hBrowser](#hbrowser) · [hCord](#hcord) · [hMusic](#hmusic) · [Desktop](#desktop)

## Debloater

Every change is listed in [DEBLOAT.md](DEBLOAT.md), with its risk, how far it can be undone, and the versions of Windows it is for.

- **What is left alone.** What you use stays out of the levels, for example the Xbox services if you play Xbox games, or the print service if you have a printer. Services and apps that Windows needs stand on a fixed list and are never touched.
- **What it switches off stops at once:** services, leftovers of removed apps and helper processes. Programs with an open window are never ended.
- **Each change is read back** from Windows after it was made. What did not work is listed.
- **After a Windows update** the page *Home* tells you what came back.
- **Keep it switched off** belongs to the level *Bare*, and can be picked by hand. A scheduled task then looks once after each sign-in, switches off again what Windows has turned on, and ends. It leaves your own settings, apps and protection alone, and removes itself when Hyper-Suite is gone.
- **Protection.** Defender, SmartScreen and the question for administrator rights can be turned off and updates can be paused. No level does it, each has to be picked by hand and confirmed twice, and a setup file cannot contain it. Keep them on.

The settings come from Microsoft's [policy documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-configuration-service-provider), its [guidance on services](https://learn.microsoft.com/en-us/windows/iot/iot-enterprise/optimize/services), and from a comparison with other debloaters. Changes that only claim to make Windows faster are not in it.

### Browsers

One page for Edge, Chrome, Brave and Firefox, with three levels:

- **Recommended:** no shopping offers, sponsored sites, surveys or "make this your default browser", no AI, no usage data, and nothing keeps running after you close the browser
- **Strong:** tabs you do not look at give their memory back, and Rewards, News, Talk and VPN offers of Brave go
- **Maximum:** also the wallet of Brave, the menu on selected text, search in pictures and similar extras

It uses the policies the browsers have for this. Chrome and Edge switch secure DNS off as soon as any policy is set, so your own setting is written down first and kept. A Brave wallet or Rewards account in use is left alone. Safe Browsing, updates, passwords, bookmarks and extensions are never touched.

### Optimise

Choose a goal instead of a level: *Everyday*, *Games*, or *Weak PC* (8 GB of memory or less, or four threads). What has a price, such as switching off memory integrity, is listed but never chosen for you.

**Boost while you play** is off until you turn it on, and needs the desktop. While a game is in front, programs behind it run at a lower priority. Programs that play or record sound, recorders, tools for mouse and keyboard, and anti-cheat are left alone. The boost never touches the game. What was there before comes back as soon as another window is in front, and after a crash at the next start.

## Clean up

Temporary files, logs and old updates of Windows, caches of browsers and of programs such as Discord and Spotify, game launchers, driver installers, and downloads of npm, pip or cargo. Programs that are open are left out. Passwords, cookies, history, chats, crypto wallets and password managers are never touched. Old installers, large files and duplicates are only listed; what you tick goes to the Recycle Bin.

## Graphics driver

The page *Graphics* under *This PC* works with every card:

- **NVIDIA:** NVIDIA's own list is asked, and the driver comes from NVIDIA. Its signature is checked before anything is started, and only the driver is installed, not the NVIDIA app.
- **AMD, Intel and all others:** Windows Update is asked, which has drivers of every maker, signed by Microsoft. The page of the maker may have a newer one; there is a button that opens it.
- Nothing is asked and nothing is downloaded before you press a button. On a metered connection it asks once more.
- A download that breaks off goes on from where it stopped. A download you do not need can be deleted on the same page.

## Drivers

The page *Drivers* under *This PC* looks after everything else in the PC, such as sound, network, mouse and printer:

- *Check now* asks Windows Update for every part, and NVIDIA for its own cards. You install one driver or all of them, with one question of Windows and a restore point before it, if that is turned on.
- Additions of a maker can bring a program along, so *Install all* leaves them out. A BIOS is only shown; installing it is left to Windows.
- Drivers of network, Bluetooth and sound are listed with their age. Windows Update does not always have the newest one: for an old one of Intel there is a button that opens Intel's page.

## Smooth screen

*Keep the screen smooth by itself* on the page *Screens* is a scheduled task with administrator rights that you allow once. *When it is slow*: every half hour it measures for a second what one picture costs the drawing process of Windows (dwm.exe), and starts that process afresh if the cost has become much too high and nobody has used the PC for 5 minutes. If it is bad while you work, it asks you. *Every hour*: it does so about once an hour, slow or not, as soon as nobody has touched the PC for 20 seconds. In both cases never during a game, a video, a call or a film of hClip, and no more on a day on which the process has crashed twice. The replay of hClip begins anew by itself. In rare cases Windows signs you out, and what is not saved is lost.

The same page can measure and refresh at any time, without the task.

## Files

- Tabs, two sides, groups that fold, previews, undo, renaming many files at once, search, a map of what takes the room, and a finder for duplicates
- Click the path and type `cmd`, `powershell` or `code .`: it opens in this folder
- **Files as the window to open and save** (Settings, Files) lets other programs open and save with Files. Programs that run as administrator keep the window of Windows
- Search is fastest while the free program [Everything](https://www.voidtools.com) runs in the background

| Key | |
|---|---|
| Space | Preview |
| F2 | Rename, with several files all of them |
| F8, Tab | Two sides, other side |
| F5, F6 | Copy, move to the other side |
| Ctrl + T, Ctrl + W | New tab, close it |
| Ctrl + L, Ctrl + F | Path, search |
| Ctrl + Shift + N | New folder |
| Ctrl + Z | Take back |
| Ctrl + H | Hidden files |
| Alt + arrows | Back, forward, up |
| F11 | Full screen |

## Notepad

Over 40 languages in colour, several cursors, search with patterns and in whole folders, a preview for Markdown, and a comparison of two texts. To open text files from other programs in it, choose it once in Windows.

| Key | |
|---|---|
| Ctrl + Shift + P, Ctrl + P | All commands, go to a file |
| Ctrl + F, Ctrl + H, Ctrl + Shift + F | Find, replace, search in files |
| Ctrl + G | Go to a line |
| Ctrl + D, Alt + F3 | Mark the next match, all matches |
| Ctrl + click, Alt + drag | Another cursor, a column |
| Alt + Up / Down | Move the line |
| Ctrl + Shift + D, Ctrl + Shift + K, Ctrl + J | Double, delete, join lines |
| Ctrl + / | Comment |
| Ctrl + B, Ctrl + M, Alt + Z | Folder tree, small map, wrap lines |
| F8, F9 | Compare, preview of Markdown |
| Ctrl + Shift + T | Open the last closed tab again |

## Viewer

| Key | |
|---|---|
| Left, Right | Previous, next file |
| Space | Play and stop |
| + - 0 1, wheel | Zoom, fit, real size |
| R, H, X | Turn, mirror, cut a picture |
| C | Compare two pictures |
| G, I | Small pictures, details |
| M, L | Sound off, repeat |
| F5, F11 | Slide show, full screen |
| Del | Into the Recycle Bin |

**Editing a video:** press X. Drag a new area; it can be a blur, pixels or black, for the whole clip or a part of it, and *Follow* moves it along. I and O set where the clip or the chosen area starts and ends, Ctrl + Z takes back, Enter saves a copy, Esc goes back.

For File Explorer and other programs, choose *Hyper Viewer* once for each type under Settings, Files, *Default app*. Windows lets no program do that for you.

## Task Manager

Processes, performance, the use of apps, startup, details, services, connections to the internet, and a page that says why the PC is slow. Counting the use of apps is off until you turn it on. For processes of the system, the menu restarts it as administrator.

## Screenshot

An area, a window, the whole screen or a free shape. The picture is copied and saved. You can draw on it, cover parts, or copy the text in it. The menu also has a colour picker, a ruler and recording of an area.

## hTerm

PowerShell, Command Prompt, Git Bash and WSL, with tabs, splits, search and links. Programs that fill the window, the mouse in them, full colour and emoji work. The menu beside **+** also starts Claude Code, Codex, Gemini and OpenCode when they are installed.

| Key | |
|---|---|
| Ctrl + Shift + T, Ctrl + Shift + D | New tab, split |
| Shift + Enter | New line in programs that take several |

Windows still opens its own console when another program starts one.

## hClip

- On the first start it takes over keys, length, quality, devices and folder of OBS, if you have it.
- The graphics card packs the picture. Nothing is put into the game: the picture comes from Windows' own capture.
- It starts with a game and ends with it, unless you choose *At any time*. If you switch to a chat on the same screen, the clip shows a still picture of the game.
- The microphone is off. It can be mixed in, or go on its own track.
- A recording is lost if the PC crashes before it ends.

| Key | |
|---|---|
| F8 | Save the last seconds |
| Alt + F9 | Start and end a recording |

## hBoard

It needs no driver of its own. Choose the input of Voicemeeter or VB-CABLE as the device for the others, and its output as the microphone in Discord. Your real microphone and the sound of one program can be mixed in.

## hBrowser

It runs on Gecko, Mozilla's engine, in the version with long support. On the first start your PC loads it from Mozilla (90 MB, 320 MB on the disk). Hyper-Suite checks the signature, takes out what nobody needs (reports, the updater, the AI parts) and puts its own part in. New versions of the engine are looked for once a day while you use it.

- **Limits you set:** memory, the number of loaded tabs, and the processor. Tabs you do not look at go first and come back when you press them.
- **How private:** *Everyday*, *Strict* or *Maximum*. Strict forgets a site a minute after you have closed it. Maximum also looks like everybody else and turns off what attacks like to use.
- **Leak Guard** stops pages from sending what you type to other companies before you press send. It finds plain, encoded and hashed text, not what a page has garbled in a way of its own.
- **Spaces** have sign-ins of their own, for two accounts of one site.
- **Airlock** cuts one tab off from the internet. The **privacy receipt** lists whom a page has contacted. **Burn this site** deletes everything about it. The **Glass box** lists every connection the browser itself makes.
- **Private windows** keep everything in memory and are black in screenshots.
- **Your place:** sites never get it. The part of the engine for that is locked off.
- Bookmarks and history of other browsers can be brought over. Passwords have to be exported there as a CSV file first.

Good to know: every site runs in a process of its own, so many open sites need much memory. Saved passwords are locked with your Windows account; export them before you reset the password of that account. Some films need a part that the engine loads from Google when a site asks for it.

| Key | |
|---|---|
| Ctrl + T, Ctrl + W, Ctrl + Shift + T | New tab, close, open again |
| Ctrl + Shift + P | Private window |
| Ctrl + Alt + F | Find everything, or say what to do |
| Ctrl + Alt + Z | Undo what was closed or deleted |
| Ctrl + Alt + H | Hide the browser and its sound |

## hCord

Discord as a client of its own, next to the Discord you may have. It is Discord's new native program, written in Rust, loaded from Discord, with its own name, icon and sign-in. It starts in about a second and needs a fraction of the memory of the usual Discord.

Its own part comes along with Hyper-Suite and is installed with it. It is [a project of its own](https://github.com/swung-dev/hCord). With updates switched on, hCord asks once a day whether there is a newer one, and the next start uses it.

**Stereo** has a button at the top of the window. Your voice goes out with two channels in every call, without doing anything for it. What opens below the button:

| | |
|---|---|
| The line at the top | What is sent right now: two channels or one, and how much data |
| L and R | How loud both sides are, after everything set below, as a bar and in dB. If both are the same, it says so: then your source is mono |
| Config 1 to 4 | Four sets of everything below. Each keeps itself with every change, and switching works at once, also during a call |
| Hear yourself | Plays your microphone back as the others get it, in a call or without one. In a call the others go on hearing you. It stops when you close the panel. Wear headphones |
| Sound | Volume (-12 to +24 dB), width (mono to twice as wide), balance, and which input is used: both, or one for both sides |
| Tone | Bass, middle and treble, and a boost: 2, 3 or 4 times as loud, on top of the volume |
| Quality | 64 to 510 kbit/s, 320 from the start |
| Discord's filters off | No echo cancellation, no noise suppression, no automatic gain, the sensitivity all the way to the left, past the sound processing of Windows. Also gone is what no setting of Discord reaches: the cut below 100 Hz, and the splitting into bands that bends a voice. What your microphone hears arrives at the encoder unchanged. On from the start, and set again at every start. Push to talk stays as you have it |
| Never too loud | Turns down before a peak distorts |
| Steady bitrate, Repair lost packets | For special cases. The second one costs quality |

Everything can be heard at once, also during a call. *Hear yourself*, and *Mic Test* in Discord's voice settings, play back exactly what the others get: both channels, with everything set here. During a call use *Hear yourself*: Discord's own *Mic Test* mutes you for the others until it ends, and says so. The last line of the panel says which version of Discord's program is running.

Stereo needs a source with two channels, like an audio interface or Voicemeeter. Wear headphones, or the others hear themselves.

**Plugins and themes** are in Discord's settings under *hCord*: 280 of them, built from Equicord's version for the native program. Switching one on or off works at once, without a restart. *UserVoiceShow* puts an icon beside everybody who is in a voice channel: in the member list, in messages, in direct messages and in profiles. Point at it to see where, click it to go there. *MessageLogger* is always on: deleted messages stay and turn red, edited ones keep their old text below, both until you close hCord.

**The hCord badge** stands beside Discord's own badges in your profile, and *PlatformIndicators* shows hCord's icon instead of a monitor, in the color of the status. For that your status says "Playing hCord" to everybody who can see it, because Discord has no quieter way to tell others. Switch off *Let others see that you use hCord* in the settings of *HCordBadge* if you do not want that. You still see your own badge then.

**Motion.** Menus, profiles, pinned messages, the inbox, the emoji list, the pages of the settings and the Stereo panel come in within 150 ms, from the side your mouse is on. In the panel the mark goes from one choice to the next, and the bars fall back slowly. Discord moves the rest itself: reactions that count up, new messages, people who join a call, pictures that open. Channels, servers and the suggestions while you type are there at once, as before.

All of it follows one switch of Discord: *Settings > Accessibility > Enable Reduced Motion*. From the start it does what Windows does (*Sync with computer setting*). So if nothing moves, animations are switched off in Windows, which the Debloater does as well. Turn both switches off in Discord, and hCord moves while Windows stays still.

- **It keeps to itself.** hCord and an installed Discord run side by side. What Discord's program would change for an installed Discord is refused: its links, its notifications, its place for `discord:` links. It opens no port for other programs and puts nothing into games. So the game you play is shown by your other Discord, not by hCord.
- **It saves where Discord does not.** While you share the screen, Discord decodes its own stream a second time to rate the picture. hCord leaves that out; what the others see stays the same. Of the pictures in channels a quarter stays in memory, the rest comes back from the disk. The small preview of your own stream stands still while another window is in front; the menu of the stream has the switch for it.
- Discord's reports about how you use it are stopped, and there is no process for crash reports.
- The noise filter Krisp is missing, because it only runs in a program signed by Discord. hCord does not have the overlay for games either. hClip records games.
- If a new version of Discord's program does not work with hCord, it goes back to the one before by itself.
- If hCord crashes, or stands still for the better part of a minute because the graphics driver hangs, it starts again by itself.
- Discord decides which accounts may use its native program. If yours may not yet, it says "No Access". Then turn off **hCord on Discord's new program** on the page **Tools**, and you get the other hCord.

### The other hCord

With the switch **hCord on Discord's new program** turned off, hCord uses the program most people have. It has a sign-in of its own.

The menu of its icon near the clock has Discord's lines, and below them:

| Line | |
|---|---|
| Plugins, themes and stereo | Switches the plugins on and off, see below |
| My voice in stereo | Only there without plugins: two channels at 320 kbit/s. hCord starts again for it |
| Colours of Hyper-Suite | Switches our design on and off |
| Black in shared screens and screenshots | Others cannot see the window in a picture or a stream |
| Version | Stable, public test or Canary. Each has a sign-in of its own |
| Sign out and erase everything here | Deletes everything hCord keeps on this PC |

**Plugins** are not part of the download for this hCord. Whoever builds them from Equicord gets all its official ones. You find them in Discord's settings under *hCord Settings*. The plugin **Stereo** has a button next to your microphone:

- Both channels of your input go out as they are, with up to 510 kbit/s. That needs a stereo source, like an audio interface or Voicemeeter. Wear headphones, or the others hear themselves.
- **Your input now** shows both sides of your microphone while the window is open, and says whether they differ. If both are the same, your source is mono, and others hear you in the middle. Nothing of it is kept or sent.
- You can switch it during a call.
- **Everything off** keeps your voice as it is: no echo cancellation, no noise suppression, no automatic volume, no turning others down. It is on from the start and is set again at every start. Voice activity or push to talk stays as you have it. Switch it off to choose the filters one by one. In stereo they are passed by in any case, because they only know one channel.

- Gifts, stickers, quests, the shop and the pages that sell Nitro are hidden while the design is on. What you have paid for stays under *Subscriptions*, *Server Boost* and *Gift Inventory*.
- hCord tidies its memory after the start, a minute after you have left it, and then every half hour. While it is minimized or only an icon near the clock, Windows gets back what is not in use. Calls and notifications go on, and the window is back in about 0.2 seconds.
- Discord's reports about how you use it are stopped.
- **It keeps to itself.** hCord and an installed Discord run side by side. It opens no port for other programs, puts nothing into games, and does not take over links. So the game you play is shown by your other Discord, not by hCord.
- Signing in happens in its window, never in your browser. Only links you press open there.
- The noise filter Krisp is missing, because it only runs in a program signed by Discord. Discord's *Standard* filter works while stereo is off.
- hCord does not have the overlay for games and Discord's clips. hClip records games.
- If Discord changes its part for voice, stereo can be missing until hCord knows the new one. Everything else goes on.

Good to know: Discord's terms do not allow changed programs, and it may close an account for that.

## hMusic

It works with the Spotify from spotify.com. Songs, signing in and spoken adverts stay Spotify's.

| Page | What it changes |
|---|---|
| Looks | Eight to begin with, and those you keep. A look of somebody else is a small file: drop it on the window. It can hold no code, no paths and no addresses |
| Colours | Light, dark or like Hyper-Suite, and each colour on its own. The accent can follow the cover |
| Background | A picture, a GIF, a video, a folder that takes turns, the cover of the song, or two colours |
| Panels | How solid, frosted and round they are, their edges, and a player that floats |
| Text | Font and size, also of the lyrics |
| Motion | How things move, and a cover that turns while the song plays |
| Tidy up | Hides friends, podcasts, legal links or short videos. *Hide offers* hides Premium buttons, banners and sponsored cards. It is off, because Spotify's terms may not allow it. *Own styles* takes a CSS file of yours; what it would load from the internet is left out |
| Plugins | One small program of Hyper-Suite that brings likes, the queue and the lyrics to the bar, and scripts you add yourself. This needs Spicetify, see below |

- **Remove from Spotify** puts Spotify back bit by bit, also when Spotify has updated itself in between. If you had Spicetify on Spotify before, that comes back as it was.
- **After an update of Spotify** its own pages are back. With the desktop turned on, the look is put in again once Spotify is closed. Without it, open hMusic and click *Apply again*.
- **Spicetify** is only downloaded when you click *Download Spicetify*: one fixed version from its official release on GitHub, and only if its checksum is the known one. *Remove the plugins* deletes it again.
- If Spotify redesigns its pages, a look can be wrong in places until there is a new version of Hyper-Suite.

Keys: Tab goes through everything, Enter presses, Ctrl + Tab changes the page, and the arrows left and right move a slider.

## Desktop

Off until you turn it on. It takes the place of the taskbar and the Start menu, and the ones of Windows come back when you turn it off.

- Two templates, *WinLix* and *Windows 11*, 20 colour themes, and templates of your own
- A bar with clock, tray, media and load, a dock with previews, widgets for the wallpaper, and a panel for music, calls and the VPN Mullvad
- Wallpapers your graphics card draws itself, also moving ones. Pictures from wallhaven.cc only if you turn them on

**In Start** you can type:

| Input | Result |
|---|---|
| `15% of 80`, `5 ft in cm`, `14:30 + 95 min` | The answer, Enter copies it |
| `10 min`, `pizza 12 min` | A timer |
| `lock`, `mute`, `restart` | Does it |
| `:heart`, `:euro` | Emoji and signs |
| `yt cats`, `w berlin` | Searches the web in your browser |
| `note buy milk` | A quick note |

| Key | |
|---|---|
| Win | Start |
| Alt + Space | Panel |
| Win + R | Run a program, a folder or an address |
| Ctrl + Shift + Esc | Task Manager |

All keys can be changed on the page *Keys* of the settings.
