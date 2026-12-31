# Changelog

## 2.1.0

**hTerm**
- Programs like Claude Code look right. Windows gives every sign a cell of its own, ⚠️ takes two, and hTerm counted one. Each line with such a sign pushed the lines below it to the left until frames fell apart.
- ✳, ✔, ⚠ and other signs are letters in the colour of the text now and no longer coloured pictures, also in the tabs. Real emoji stay in colour.
- Frames and tables have no gaps at any size, and round corners are round. Slanted text is slanted, dim text can still be read.
- Calmer colours for "As Hyper", more room around the text, tabs as wide as their titles need
- Shift + Enter is a new line in Claude Code and in other programs that take several lines. All other combinations of keys reach programs as they are.
- The menu beside + starts Claude Code, Codex, Gemini and OpenCode when they are installed. They run inside your usual shell, which is still there when they end.
- Ctrl + V with only a picture in the clipboard hands the picture to the program
- Programs made with Node, such as Claude Code, show their real signs instead of plain ones: ❯ and ✔, not > and √
- Programs that npm has installed start with `-e` as well. A program that is not found says so, and Enter tries it again.
- Making the window narrower no longer cuts lines off for good
- Ctrl + C could be without effect in every program, depending on who had started hTerm
- Touchpads scroll as far as the finger moves
- The dot on a tab also shows messages of programs (OSC 9, 777 and 99), and programs know whether you are looking at them

**Controlled folder access**
- Hyper could not save screenshots, clips and pictures when "Controlled folder access" of Windows Security is on, because Windows knows the new Hyper as little as any other new program. Now there is a button: *Allow Hyper*. Windows asks once, and then Hyper and hBrowser are on its list of allowed programs, also after updates. Nothing else is allowed, the protection stays on, and History takes it back.
- What Windows did not let Hyper save is no longer lost. It waits and goes to its place as soon as Hyper is allowed.
- Settings, page Hyper, says whether Hyper is allowed, and when Windows blocked it last.
- hBrowser says when Windows Security may be the reason that a download was not saved

**Fixed**
- After the new name, every installation looked for things of AntiBloat again and put the log aside

## 2.0.1

**Fixed**
- "Keep it switched off" from the time of AntiBloat would have ended by itself at the next sign-in, because its task looked for the old program. It goes on now, and is moved to the new name the next time Hyper changes something in Windows.

Everything else new is in 2.0.0: AntiBloat is Hyper, with new icons and a calmer look, more privacy in hBrowser, stereo in hCord, and hBlur.

## 2.0.0

**AntiBloat is Hyper now**
- A new name and a new sign, and new icons for everything: black and white, one style. BloatBrowser is hBrowser, BloatCord is hCord, and so on with hMusic, hClip, hTerm and hBoard.
- Settings, open texts, tabs, bookmarks, sign-ins and the list of changes to Windows are carried over. The old program is ended and removed by itself.
- The program lies in a folder called Hyper Desktop, because there is a terminal called Hyper. The two don't touch each other.
- AntiBloat can't update to this version by itself, because the address on GitHub is another one. Load it once by hand.

**Look**
- Dark grey in clear steps and a soft white instead of pure white on pure black, in every app. Orange and green are gone where they only decorated.

**hBrowser**
- "How private" in Settings: Everyday, Strict or Maximum, one choice instead of a dozen.
- Forgets sites when you leave them, if you like: cookies, storage and cache go a minute after the last tab of a site is closed. Sites where you type a password or use "Sign in with" are kept, others with "Keep this site".
- Other sites only see from which site you come, not from which page. Certificates are checked with lists on this PC instead of asking somebody. Links can't reach Windows shares, which could give away your Windows sign-in. No early data, no pictures of pages on the disk, no memory of what you typed into forms.
- Google is no longer told with every search which browser it came from
- A new start page with a search field. A site without a picture shows its first letter instead of a black globe.

**hCord**
- "My voice in stereo, unfiltered" in the menu of the icon: two channels and at least 128 kbit/s, without echo cancelling, noise filter and automatic volume. Use headphones with it. It uses what Discord's own page does when a screen is shared with sound, and changes no file of Discord.

**hBlur**
- The blur of the pointer is one soft smear along a curve now and reaches up to the pointer. Its strength can be set.

**Gone**
- Several desktops: the dots in the bar, their keys, search and settings. Extra desktops close by themselves, and their windows move over.
- BloatGram

**Fixed**
- Removing the program also erased bookmarks and passwords of the browser. They stay now.

## 1.45.0

**BloatGram**
- New: Telegram in a window of its own and in our design. Sign in with your number and the code from your phone, or scan the QR code. No key and no developer account are needed.
- It is Telegram's own page, so chats, groups, channels, voice messages, stickers, polls, folders, several accounts and calls come from Telegram itself.
- No patterned wallpapers, no tails, no colour for everybody's name, and no stories, Premium, Business or gifts in the way. It follows light, dark and your accent.
- Closed it stays beside the clock and shows how many chats are unread. It can be black in shared screens.
- Four switches in the menu of the icon, all off at first: ghost (does not say that you read, type or are online, until you answer), deleted and changed messages stay, no ads in channels, and copying where a chat does not allow it. Telegram's rules do not allow them in other apps, so AntiBloat asks before it switches one on.
- View-once and self-deleting messages still disappear

## 1.44.0

**BloatCord**
- Discord wears our design: servers on the ground, channels, conversation and people as calm cards, one title bar instead of two, our letters, and your accent instead of blue. It follows light, dark and the colours of AntiBloat at once.
- Gifts, stickers, the shop, Nitro, quests, server boosts, "Download Apps" and windows that only point at new features are out of the way. Everything else is where it was.
- The parts of Discord's page are looked up while it runs, so the design goes on after an update of Discord. A part it cannot find just looks like Discord.
- Beside the clock it gives its memory back: 846 MB became 239 with a test server.
- "Our design" in the menu of the icon switches it off, and Discord looks like Discord

## 1.43.0

**BloatCord**
- New app: Discord in a window of its own, on the engine of BloatBrowser. It shows Discord's own page, so nothing about your account changes, and its reports about use are stopped.
- Closed, it stays beside the clock and goes on. The icon shows unread messages and whether you are muted.
- Ctrl + Shift + M and Ctrl + Shift + D mute and deafen from every program while you are in a call
- Links open in your browser. On request in the colours of AntiBloat, black in shared screens, PTB or Canary.

**BloatBrowser**
- Find everything (Ctrl + Alt + F): tabs, bookmarks, notes, downloads, tools and what you have read. It also takes plain words, like "close all youtube tabs" or "remind me in 20 minutes to call Anna".
- My page, my rules: hide parts of a site for good, larger or darker, own styles and scripts
- Never lose text, undo everything (Ctrl + Alt + Z), notes on pages, second account, peek at links, mouse gestures, tidy up, split view with up to four tabs
- Save a page as PDF, text, book or Excel table. Safe screenshots cover addresses and numbers.
- Trick spotter, reminders before a trial ends, pages that are watched for changes
- Focus with closed sites and daily limits, night comfort, simple mode, old computer mode
- Sync through a folder of your own, encrypted with a word only you know
- "Site not working?" goes through what can be switched off, and opens the page in another browser
- "What's slowing me down?" shows processor and memory for each site
- Portable, with an empty file `portable.txt` beside AntiBloat.exe
- The program is called BloatBrowser.exe now, with its own icon and details, also in the Task Manager
- A helper of the engine that breaks no longer brings up a message of Windows. What it writes down is thrown away.
- The engine's own pages wear the colours of AntiBloat, and what belongs to Mozilla's services is gone from its settings
- The memory limit unloads only as many tabs as it has to

**Everywhere**
- Animations follow the screen: 120, 144 or 165 pictures a second instead of 60 to 80. Slow PCs still draw fewer.

## 1.42.0

**BloatBrowser**
- New from the ground up, on Gecko, Mozilla's engine, instead of the one of Edge. The first start loads it from Mozilla and checks its signature. Bookmarks, history and tabs of the old one are taken over, sign-ins are not.
- Limits for memory, loaded tabs and the processor, with a list of what takes how much. The memory stands beside the address.
- uBlock Origin blocks ads, trackers and cookie banners. Extensions of Firefox work.
- Leak Guard, straight links, photo cleaner, home network shield, click to load, VPN lock, permissions that run out
- Airlock, privacy receipt, Burn this site, Glass box, New identity, letters that ask companies for your data
- Spaces with sign-ins, proxy and VPN lock of their own
- Hyper Private: nothing on the disk, black in screenshots, locks itself
- Four levels against fingerprints, and a lab that shows what a site reads
- Warnings of lookalike addresses, downloads in disguise and commands in the clipboard. A check for weak, repeated and leaked passwords.
- Passwords, and cookies while the browser is closed, are locked with your Windows account
- Ctrl + Alt + H hides the browser and its sound at once
- Streamer mode hides private things, by itself when you share your screen

## 1.41.0

**BloatMusic**
- New app: another look for the Spotify you have. Eight looks to begin with, and everything can be changed: colours, the accent also from the cover of the song, glass, rounding, gaps, fonts, motion, a floating player.
- A picture, a GIF, a film (MP4, WebM), a folder that takes turns, the cover of the song or two colours behind everything.
- A small Spotify in the window shows each look before anything is changed. Once Spotify wears one, changes arrive there in about a second.
- Hides offers for Premium, and on request friends, podcasts and the films of songs. Spoken adverts of free accounts stay.
- Plugins of Spicetify and its Marketplace, each with a switch. The one of AntiBloat is among them, for likes, the queue and lyrics in the bar.
- "Take it out" puts Spotify back exactly as it was. After an update of Spotify the look comes back by itself.
- Looks are small files. Keep your own, or drop one from somebody else on the window.
- Spotify gives memory back while nobody looks at it. Can be switched off.

## 1.40.0

**BloatBrowser**
- Fixed: on the first start a page or a search often stayed empty. The rules for ads were given to the engine while the page was loading, which broke it off for good. The rules come first now, and a page that is broken off is opened again.
- Fixed: a tab that could not open anything showed an empty page. It shows the start page now.
- Tabs you don't look at give memory back after 20 seconds, sleep after three minutes and go after half an hour. Tabs with something typed in them stay, and a page comes back where you left it.

**Background**
- New page beside Optimize: every program that runs without a window, what it uses, and whether anybody needs it. End it once, or keep it closed.
- "End what nobody needs by itself" ends launchers without a game and leftovers of programs that are gone, after ten quiet minutes and never while a game is open. Off until you switch it on.
- Windows, services, guards of games, virus scanners, what you hear and what runs your scripts are not listed and never ended.

## 1.39.0

**BloatBrowser**
- New app: a browser with tabs, bookmarks, history, downloads, private windows and search in the page. It uses the Chromium engine Windows already has, which Microsoft keeps up to date.
- Blocks ads and trackers with EasyList and EasyPrivacy, and takes the parts out of links that follow you. One press switches that off for a site.
- Sites never get your location and can't ask for it. Pop-ups nobody clicked for stay closed, and pages can't start programs that were used for attacks.
- Tabs you don't look at sleep, and all of them sleep while a game runs. An empty tab starts no engine at all.
- Brings bookmarks and history from Brave, Chrome, Edge, Vivaldi, Opera and Firefox
- Can be chosen as the main browser in Windows. Settings of the browser, "Open links with BloatBrowser".

**Fixed**
- Two apps that saved settings in the same moment could lose one of the changes

## 1.38.0

**Start**
- New group "Bloat apps" below the pinned ones: Files, BloatTerm, BloatClip, BloatBoard, Notepad, Task Manager and AntiBloat in one place

**Fixed**
- An app that closed itself, for example Notepad during an update, could stay behind without a window and then not open again
- Files, Notepad, BloatBoard, Task Manager and the settings now open a new window when the one that is there hangs

**Removed**
- BloatPaint, the print window and printing from Notepad. Pictures and documents stay as they are.

**Settings, This PC**
- Six new pages for what used to need Windows' own Settings: screens, sound, network, Bluetooth, power, and mouse and keyboard
- Screens: resolution, refresh rate, size, direction, HDR, main screen, brightness. A change goes back by itself after 15 seconds unless you keep it.
- Sound: devices, microphones, and the volume of every program
- Network: addresses, and name servers from Cloudflare, Quad9 or Google. Nothing asks for your location. Warns when everything goes through another PC, as some malware sets it up.
- Bluetooth: switch, pair and remove devices. Power: plan, sleep, buttons, for cable and battery.
- What is missing there is one press away in Windows

**Files**
- Can take the place of Windows' window for opening and saving, in all programs. Off at first: Settings, Files, "Files as the window to open and save".
- Nothing is loaded into other programs. Windows' own window stays for programs with administrator rights and for those that add buttons of their own, and one button brings it back at any time.

## 1.37.0

**Print**
- New print window for pictures and text, with a preview of every page. Opens from Files, the viewer, Notepad and BloatPaint.
- Printer, paper, direction, pages, copies, both sides, colour or grey, margins, letter size, and up to nine pictures on one page
- "Save as PDF" needs no printer and works with the print service of Windows turned off. Text stays text that you can search and copy.
- If printing was turned off to save memory, one press turns it on again

**Win + R**
- Opens a run box of our own. It finishes the names of programs and folders, and remembers what you ran. Ctrl + Shift + Enter runs it as administrator, Delete takes an entry out of the list.
- Settings, Keys, "Win + R opens our run box" switches back to the one of Windows

**Mouse pointer**
- Two sets of pointers, white and black, sharp in every size. Off at first. The ones you had come back when AntiBloat ends.
- "Pointer blur": a short trail when the pointer moves fast. Off at first. Not in full screen, and it uses nothing while the mouse rests.

## 1.36.0

**BloatPaint**
- New app: a picture editor with layers, 21 tools, 18 ways to mix layers and 70 effects with a live preview
- Selections by rectangle, ellipse, hand or colour, with soft edges. What is selected can be moved, scaled and turned.
- Opens PSD files of Photoshop with their layers. Saves OpenRaster, which Krita and GIMP open too, and PNG, JPEG, BMP and TIFF.
- Text in any font of the PC, eight shapes, lines with arrows, gradients, and a brush that copies from another place
- "Edit in BloatPaint" in Files and in the viewer. Pictures can be dropped into the window or pasted, and become a layer.

**BloatBoard**
- Fixed: the volume of a single sound could only be set to 0 % or 200 %

## 1.35.0

**BloatTerm**
- New app: a terminal with tabs and splits, for PowerShell, Command Prompt, Git Bash and every WSL system on the PC
- Follows the theme of AntiBloat, or wears one of eleven other looks. Any fixed-width font, and a picture behind the letters if you like.
- Search with Ctrl + Shift + F, addresses open with Ctrl + click, a new tab begins in the folder of the last one
- Asks before it pastes several lines that would run at once, and before it closes something that still works
- Takes over font, size and default shell from Windows Terminal on the first start
- "Terminal here" in Files opens it. Settings, Files, "Built-in terminal" switches that back to Windows Terminal.

**BloatBoard**
- New app: a soundboard. Plays sounds with a press or a key, for you and into any device that is a microphone on its other side, such as Voicemeeter or VB-CABLE.
- Your microphone and what a program plays can go along, for example Spotify, with bass and treble
- Reads whatever Windows can play, also the sound of videos

**Other**
- The three new apps share their buttons, sliders and title bar

## 1.34.0

**BloatClip**
- New app: press F8 in a game, and the last 30 seconds are saved as MP4. Any key and 15 seconds to 5 minutes are possible. Alt + F9 starts and ends a recording of any length.
- On the first start it takes over what you have set up in OBS: keys, length, quality, size, devices and folder. The keys for streaming are never read.
- The graphics card packs the pictures, so a replay needs about 1 % of one processor core on an i5-12400. The best quality is packed as finely as "Indistinguishable quality" in OBS. Without such a card the processor does it, in 720p. Tested with NVIDIA; AMD and Intel go through the same interface of Windows.
- Nothing is put into the game. BloatClip takes the picture of the screen from Windows, as screen sharing does.
- Replay runs only while a game is open, and ends with it. While you look at something else on the same screen, the picture stands still, so your chats are not in the clip. "Always" also keeps the desktop.
- What the PC plays is on the clip, and the microphone if you want: mixed in, or on a track of its own
- All clips are in one window with previews: play, copy into a chat, edit in the viewer, show in the folder, delete
- Off until you turn it on. Find it in Start, in the menu of the bar, or as a tile in the panel.

**Other**
- `--view <file> edit` opens a clip in the editor

## 1.33.2

- Fixed: the boost also slowed helpers of the game that lie in other folders, for example the launcher `VALORANT.exe` and the web pages inside of the game. What started a game and what the game starts is left alone now.

## 1.33.1

- Fixed: the bar stayed over games in windowed full screen, for example VALORANT. Such a game starts below the bar, so its lower edge was outside the screen as well. The bar goes away now, and the game's window is moved up to the edge.
- A small window in front of a game or a film no longer brings the bar back. A maximised or snapped one still does.

## 1.33.0

**Clips**
- The viewer edits videos: the pencil in its bar, or X. Drag over a part of the picture to blur it, or press "Whole picture". As many areas as you like, each with its own look: blur, pixels or black, how strong, square or round.
- Each area has a line below the clip. Pull its ends to hide something only for a while.
- "Follow" lets an area move along: put it in place at two moments and it glides in between, or hold it with the mouse while the clip plays
- Cut the start and the end, and leave out the sound
- What you see is what is saved. The result is an MP4 beside the original, which is never changed. Every sound track stays, and clips of phones stay upright.
- The graphics card decodes and encodes where it can, so the processor has little to do
- A blur can sometimes be undone. For names, addresses and passwords choose black.

## 1.32.1

- The boost finds out which program is in front without opening it, so it also notices games whose anti-cheat does not allow that
- Fixed: on a busy PC an open Command Prompt or PowerShell could keep its old colours after the theme changed
- The text that comes with the download explains Browsers, Optimize and the boost

## 1.32.0

**Browsers**
- A new page under Debloat for Edge, Chrome, Brave and Firefox, with three levels, and with the processes and the memory each browser uses right now
- Fixed: Chrome and Edge switch secure DNS off as soon as any policy is set for them. The entries for these browsers did that too, without a word. Now your mode and your server are written down along with them, and stay on. If an earlier version has set such entries on your PC, Home and Debloat show a line with a button that repairs it.
- New for Brave: usage data, AI with its models on the disk, small extras, and Tor by hand. Rewards, News, VPN and Talk are an entry of their own now, and so is the wallet. Both stay when you use them.
- New for Chrome: offers and surveys, and what it tells Google. AI in Chrome is a part of Recommended now, as it is for the other browsers.
- New for Firefox: adverts and tips, stories, AI, work in the background, and extras
- New for Edge: what you type, extras, and more of its adverts, experiments and Copilot
- Four entries for the AI of Chrome are gone, because Chrome has removed what they switched off
- All policies are compared with the current templates of Google, Microsoft and Brave

**Debloater**
- Office, developer tools and the NVIDIA driver are in a group of their own: Programs
- After a run it says which browsers have to be closed and opened once

## 1.31.0

**Optimize**
- A new page with three goals: Everyday, Games and Weak PC. AntiBloat suggests the one that fits the PC, shows the list, and does it with a restore point and undo, as in the debloater. Each goal also lowers the number of processes. Nothing red is ever chosen for you.
- "Boost while you play", off until you switch it on: programs behind a game run at a lower priority and on the efficient cores, and Windows gives full power while the PC is plugged in. All of it goes back when you leave the game. The game, sound, recorders, controllers, anti-cheat, services and programs of the administrator are left alone. It is not a process of its own.
- "Keep AntiBloat light" switches off animations, sound bars and moving wallpapers in one go, and brings them back as you had them

**New in the debloater, and in its levels**
- Quieter scans of Defender: they aim for a fifth of the processor instead of half, at low priority, while you are away. The protection stays as it is.
- Game Mode, games in a window, Chrome and Brave in the background, and sleeping tabs for Edge, Chrome and Brave
- By hand: GPU scheduling, and the Virtual Machine Platform
- "Saving power for programs in the back" is no longer a part of X-Lite. It made background programs use more of the processor. If you have it, take it back under History and undo.
- Game Bar and its recording stay on processors such as the Ryzen 9 7950X3D, which ask Game Bar for the faster half of their cores
- Preloading apps (SysMain) stays on PCs with 8 GB or less, because Windows compresses memory with it

**Lighter on slow PCs**
- Settings open about a quarter faster, and Home no longer reads the list of startup programs every two seconds
- Animations draw fewer pictures when the processor can't keep up, so that a part of its time stays free. They also reach their end there: the last picture could be missing, and Files could stop scrolling while you pulled a frame.
- Clean up looks for files on half of the cores at most, behind everything else

## 1.30.0

**Files: select with the mouse as in File Explorer**
- The columns stand further to the left, and a strip at the right stays free. Press there and pull over the files to select them. One long name no longer pushes the columns to the edge.
- Pulling also works from the empty part of a row, between the pictures, and from the title of a group. The icon and the name drag the file, as before.
- Ctrl while pulling turns the selection around for what you touch, Shift adds to it
- The list scrolls on while the mouse rests above or below it, faster further away. Before, it only moved while the mouse did.
- Fixed: the frame could stay on the screen when another window came to the front while you pulled

## 1.29.0

**X-Lite: fewer processes, and they stay off**
- "Keep it switched off" is new. Windows and its updates switch services and tasks on again. A minute after you sign in, AntiBloat looks once, switches them off again, ends the helpers that came with them, and closes. Nothing stays in the background. Your own settings, your apps, and protection such as Defender are not part of it.
- Some services were set to "only when needed", and Windows started them at almost every start anyway. X-Lite switches these off: the compatibility assistant, calls, payment by NFC, links to moved files and the AI service.
- More that Windows X-Lite switches off: printing and shared folders. Both are red and stay as they are when you have a printer, a network drive or a shared folder.
- Also new in X-Lite: the services for VPN and dial-up of Windows, the clipboard history, streams and MIDI, the icon of Windows Security, and "Windows Health and Optimized Experiences"
- If you have used X-Lite before, open Debloat and choose it again to get the new entries
- Not taken over from Windows X-Lite: switching off the firewall and the update service. That frees no process, and the Store stops working without them.

**Debloater**
- The folder of the journal is asked from Windows now, and no longer from a variable that programs can change

## 1.28.0

**Music, videos and pictures**
- AntiBloat Viewer is a program Windows can choose now: under "Open with", and as the default app. A line under Settings, Files leads to the page in Windows' settings. Windows asks you once for each type, no program can do that for you.
- Files shows a music note and "MP3 audio", or a film strip and "MP4 video", instead of a blank page and "VLC.mp3". That happened when the program Windows had for the type was removed, for example with the debloater. Photos in formats such as .webp, .heic and .dng have their icon as well.
- A song or video without a preview shows its icon in the large views, the viewer's strip and the shelf
- The debloater says that Media Player and Photos leave their files without a program until you choose another one

## 1.27.1

- Fixed: an accent colour tinted backgrounds, lines and text as well. It only changes marks, switches, buttons and meters now, and everything else stays as the theme has it. Themes still colour everything.
- An accent and a theme can be used together: pick the theme first, then the accent

## 1.27.0

**Calmer settings**
- Ten areas instead of 21 pages, with the related pages as tabs
- A search at the upper left finds every setting and every entry of the debloater. Typing anywhere starts it.
- The debloater shows one line for each group, with what is chosen or left in it. An entry is short until you open or choose it, then it says what you lose. Red entries still need their second confirmation.
- Each page shows the settings most people look for. The others are behind one line.
- Clean up, Get apps, What's new and the colours are folded as well. A whole group of the clean-up can be ticked at once, and only what is harmless.
- Home shows one level at a time and always starts with Recommended

**Files looks like File Explorer**
- Columns with lines between them that stand next to the names, the full date, and exact sizes
- The icon of the type in lists, yellow folders, the font of Windows
- Groups fold with a press on their title. What is folded can't be selected or deleted by accident.
- The details pane only takes its place when the list has enough of it

**Templates**
- Both hide the icons of the desktop, also on the first start. They come back when AntiBloat closes, and the switch is under Look, On the wallpaper.

## 1.26.0

**Simpler**
- Two templates are left: WinLix and Windows 11. The other systems are gone, and so are the parts made for them: kinds of edges, pixel fonts and icons, title bars of other programs, window buttons at the left, the menu in the bar, the clock and names in the dock, the extra arrangements of Start and 27 colour themes.
- If you use one of the removed systems, you get Windows 11, or WinLix instead of the Linux ones. Your wallpaper from before comes back with WinLix.
- A look from 1.24 or older stays as it is, and is kept as a template of your own
- Your own templates stay. Parts that no longer exist are left out.

## 1.25.1

**Fixed**
- Ctrl + T opened Files instead of a new tab in Firefox, Chrome and other browsers when the title of the page began with the name of a program, such as YouTube, Discord or ChatGPT. The program decides now, not the title.
- Ctrl + T in File Explorer opens a tab there again
- Right after a switch to another window, Ctrl + T goes to that window

## 1.25.0

**Your PC as another system**
- The templates are new. WinLix stays, the others are replaced by 31 after real systems: TempleOS, DOS, Commodore 64, Amiga, Atari, Macintosh, Unix terminal, NeXTSTEP, Windows 95, OS/2 Warp, CDE, IRIX, BeOS, Mac OS 8, Plan 9, Windows 2000, XP, Mac OS X, Windows 7, Windows 8, GNOME, Ubuntu, Plasma, Linux Mint, elementary, Hyprland, i3, Kali, Windows 11, macOS and ChromeOS
- They are arranged like the originals: Start as a narrow list, in two columns with your folders, as tiles or with large icons, menus in the bar, a clock and names in the dock, window buttons at the left or on both sides
- They are drawn like the originals: ten kinds of edges, from raised buttons to boxes of characters, gel and glass, in the bar, the dock, Start, the panel, Files, Notepad, Task Manager, the viewer and the settings
- Each one has a wallpaper of its own, painted by AntiBloat. Yours is noted and comes back. You can switch this off.
- Title bars of other programs take on the colours and corners, unless they draw their own
- The previews on the page Templates are real pictures of each desktop
- If you use a template that is gone, nothing changes on your screen. Your look is kept as a template of your own, “My look before 1.25”.

**New, also without a template**
- Edges, window buttons, five arrangements of Start, a menu in the bar, a word on the Start button, a clock and names in the dock, tiles behind dock icons
- Icons in large pixels, in 16 colours, or in black and white
- 28 more colour themes and twelve more fonts, two of them made of pixels

**Fixed**
- With a transparent material, Files, Task Manager and the viewer were darker than the theme
- A template saved in an older version could keep parts of the look you had before
- With names in the bar there was always room kept for a song, also with the song switched off

## 1.24.0

**Templates**
- 23 whole looks on a page of their own, each with a small preview. New ones after Linux: GNOME, Ubuntu, Plasma, Mint, Pop, elementary, Xfce, Hyprland, i3, bspwm and Garuda. And Glass, Sideways, Cupertino, Eleven, Paper, Terminal and Retro.
- The Linux template is now WinLix: a clear bar with music and load, code letters, two desktops and no icons
- A template now also sets colours, corners, material, font, Start and more, and nothing of the last one stays. Light or dark, your wallpaper and your apps are left alone. What you have now does not change until you choose one.
- Save your own templates under a name, keep changes to them, delete them and bring them back, or copy one for another PC
- *Go back* returns to the look you had before, also after trying several
- Type the name of a template in Start

**New for the bar, the dock and Start**
- A floating bar, the clock in the middle, desktops as numbers, a Start button, and apps in the middle of the bar
- A dock from corner to corner, and Start in the corner
- Start and the panel can be chosen on their own: as a list and under the clock, or as pages
- Six more colour themes: Dracula, Graphite, Breeze, Mint, Cosmic and Aubergine

**Fixed**
- A bar 28 px high with apps in it ended AntiBloat, again and again

## 1.23.1

**Fixed**
- Opening AntiBloat while it is already running did nothing. It shows the settings now, as it should.
- Ending AntiBloat in its own Task Manager closed the Task Manager and left the rest running, or left the PC without a taskbar. It quits properly now: the taskbar, wallpaper and colours of Windows come back, and the Task Manager stays open.
- Suspending AntiBloat in its own Task Manager no longer freezes that window
- With the bar at the bottom, the dock was under it and could not be reached

**Nothing on top of each other**
- The bar and the dock, or the bar and the taskbar of Windows, can't share the lower edge any more. The settings say what is there already and what to move first.
- If your bar and dock are both at the bottom now, the bar moves to the top with this update
- Things on the wallpaper and the meter go back when you drop them on something else
- A long dock at the side ends where the bar begins, and the signs in the corner stand on a bar at the bottom

## 1.23.0

**Light terminals**
- In the light theme, Command Prompt, PowerShell and every other classic console window are white with black text. Windows that are already open change too.
- Your own console colours are kept: they get darker until they can be read on white, and in the dark theme they are exactly as before
- Off switch: Settings > Look > *Terminals follow the theme*. Windows Terminal has its own button on the same page.

**Spicetify updates**
- Settings > Spotify looks for a newer Spicetify and installs it with one press. If Spotify doesn't come up with it, everything is taken back.
- If you turn it on, AntiBloat asks GitHub once a day and tells you in the bar

## 1.22.1

**Now playing in the bar**
- Short artist names were squeezed onto the progress line. They have their own place now, and a name that fits is never cut.
- Songs, streams and videos without a length: no more hole between the title and the buttons
- The progress line and the play button no longer jump back and forth after a click, a pause or a jump to another place. They follow the player again if it ends up somewhere else.
- The sound bars stay visible while something else in the bar moves
- A drag on the line ends when another window takes the pointer

**Settings**
- With a wide font, the choices no longer cover the title of an option. They go below it when there is no room.
- The same for the names under the round buttons of the quick panel

## 1.22.0

**Files**
- Two buttons in the bottom right corner switch between details and large icons, as in File Explorer. The button at the top still has all seven views.

**Uses less**
- Moving the mouse: Windows reported every step of it to AntiBloat, up to 1000 a second with a gaming mouse, also in games. It no longer listens while the mouse moves.
- Busy programs: some ask the taskbar the same thing more than a hundred times a second. AntiBloat answers from memory now and asks Explorer twice a second, which saves work in both.
- Icons that send many changes: the same again is ignored, and moving ones are passed on twice a second. The last change always arrives.
- Task Manager: idle engines of the graphics card take turns, so each look at the PC costs less
- The log names a program that keeps the taskbar busy

## 1.21.0

**A full snipping tool**
- Win + Shift + S, or "Picture of the screen" in Start, opens a small bar at the top: rectangle, window, whole screen, freehand, film, copy text, pick a colour, measure. The keys 1 to 8 choose, too.
- Clean: the screen is only a little darker. No window is outlined and no magnifier follows the pointer unless you ask for it.
- Let go, and it is done: the picture is in the clipboard and under Pictures, Screenshots, like with the Snipping Tool
- A card in the corner shows the picture for a few seconds. Press it to edit, show the file or delete it. The card is never on the next picture.
- The editor has its own window: arrow, box, line, pen, marker, text, numbers, hide, crop, undo. Copy, copy with a frame, copy the text, pin, save. It asks before a drawing is lost.
- The clock starts again in 3, 5 or 10 seconds, so that you can open a menu first
- Fixed: closing a pinned picture left its process running, and it could block the next screenshot

## 1.20.1

**Pictures of the screen are saved again**
- After the debloater removed the Snipping Tool, Win + Shift + S only copied the picture and saved nothing. AntiBloat's own tool takes over now: choose an area, and the picture is in the clipboard and under Pictures, Screenshots. With the Snipping Tool on the PC, nothing changes.
- AntiBloat's tool saves every picture at once. What you draw afterwards goes into the same file. "Pictures of the screen are saved at once" under Keys turns that off.
- The debloater's entry for the Snipping Tool says what you lose

## 1.20.0

**Colours go everywhere again**
- A theme colours backgrounds, lines and text, not only marks and switches: desktop, Files, Notepad, Task Manager, viewer, settings, and the borders of open windows
- Your own accent colour does the same, and so do the colours of the wallpaper or the song
- New option "Colour everywhere" under Look. Switch it off and black stays black, as in 1.15 to 1.19. "Black and white" never has a tint.
- Fixed: after you had picked an accent colour, choosing a theme changed almost nothing. Now the last press decides.
- Fixed: with the material "Clear", the bar and the things on the wallpaper stayed white or black in every theme

## 1.19.1

**Debloater**
- New: "Gaming Services", part of the X-Lite level. It removes the package behind Game Pass and stops the two input services it installs. Until now they kept running although everything else of Xbox was switched off.
- Fixed: helper programs of switched-off parts, for example `CrossDeviceResume.exe` and `SearchHost.exe`, kept running. With administrator rights Windows lists processes by their whole path, and AntiBloat looked for the name only.
- Says at the top when changes still wait for a restart, and which ones
- Says at the top when Defender is still on because Tamper Protection locks it, if other protection is off. Before, X-Lite left it out without a word.

**Task Manager**
- "What it is" for the processes of Defender, Windows Security, Gaming Services and GameInput

## 1.19.0

**Uses less of everything**
- Animated wallpaper: needs a fraction of the processor time. Each effect has its own low frame rate, and only following the pointer is faster. It also stands still when other programs need the processor, after three minutes without input, and when several windows together cover the desktop.
- Desktop: a third of the processor time of 1.18, measured with music playing. Reading the graphics card asked the driver six times every two seconds, now twice every four. The sound bars no longer wake Direct2D's helper threads. Everything that is only checked now and then is checked half as often.
- Animations draw at most about 80 pictures a second. On a 144 Hz screen that halves their cost.
- Freed memory goes back to Windows
- Task Manager: updates every two seconds while it is in the background

**Task Manager explains Windows**
- "What it is" for processes of Windows, for example the Desktop Window Manager, which draws all windows and can't be removed
- "What's slow" says when the screen is redrawn all the time, and what usually causes it

**Debloater**
- "Transparency effects" is part of the X-Lite level, so that the Desktop Window Manager has less to draw

## 1.18.1

- Fixed: with the material "Clear", clicks on the bar, the dock and the corner went to the window behind unless they hit a sign exactly, and the corner hid itself while you moved to the arrow
- The arrow for the app icons is larger, and its popup has a background with "Clear", too

## 1.18.0

**Wallpapers**
- Categories are exact now: each picture needs tags that belong to its category, and some tags rule it out. Searches are more precise and start with the most liked pictures. A category that finds nothing is no longer replaced by a painted picture.
- Browse: a gallery for each category with search, favourites, and the last twelve to go back to
- Your own search words can be part of what AntiBloat chooses from
- Animated pictures have depth that follows the pointer, and twelve effects. By default the effect matches the picture: rain where it rains, petals under cherry trees, stars at night.
- Wallpaper Engine: videos and scenes that you have there appear in the gallery, in the same categories. Scenes become a picture with an effect.
- The page has four tabs instead of one long list
- Fixed: "Another wallpaper" in the launcher did nothing while AntiBloat chooses the wallpaper
- Fixed: the settings and the desktop could overwrite each other's list of shown pictures

## 1.17.0

**Clean up**
- 20 places instead of 6: also logs of Windows (they can grow to many GB), caches of every browser and of all programs built on one, old logs and versions of programs, game launchers, unpacked driver installers, Recycle Bin, replaced parts of updates, a previous Windows, Telegram's media, and downloads of npm, pip, cargo and others
- Programs that are open are left out and named. Wallets, password managers and chat histories are never touched.
- New lists to look through yourself: old installers in Downloads, large files, and duplicates in all of your folders. Nothing is ticked, and it goes to the Recycle Bin.
- Fixed: with the password of another administrator, it would have cleaned that account instead of yours

**Get apps**
- Claude installs the app and Claude Code, ChatGPT the app and Codex. If one part is here already, only the other one is added.
- About 60 more programs, among them AyuGram, 64Gram, Vesktop, Viber, LINE, WeChat, Element, Session and TeamSpeak
- Search, and ready-made sets: Basics, Gaming, Code, Create, AI
- It asks winget what is installed, instead of only comparing names

## 1.16.0

**Debloater**
- Everything it switches off now stops at once: services set to "manual" too, leftovers of removed apps, running tasks, and helpers such as `CrossDeviceResume.exe` or the browser processes of Windows search. This includes what earlier runs left behind.
- It never ends a process that Windows needs, or a program with an open window
- The result shows how many processes ran before and after
- New entries: one process for each service (saves 30 to 60 processes), counting data per app, looking for devices on the network, Intel's helper services. SmartScreen's two services now go with its entry. 262 in total.

**Task Manager**
- Fixed: it froze for up to two seconds when other programs used the whole processor. It now runs at high priority, like the one in Windows.
- Fixed: the numbers stood still for up to three seconds under load, because it asked Windows for every network interface each second. The System page in the panel did the same.
- The order of the list only holds still while you move the pointer to a row, not as long as the pointer rests on the list

## 1.15.1

- If you had turned off some kinds of wallpapers, the new kinds from 1.15.0 stay off until you choose them

## 1.15.0

**Wallpapers**
- New generated wallpapers, drawn by the graphics card: black hole, planet, rings, moon, liquid metal, silk, mountains, dunes, smoke, particles, ridges. They replace the old ones. If you used one of those, choose a new one; your own picture is shown until then.
- Animated wallpapers (off by default): generated scenes move, pictures drift, videos play. Works with a video, a folder of them, or Wallpaper Engine's videos. In Files, right-click a video > "Use as animated wallpaper".
- The animation stops behind full windows, in games, when locked and on battery
- Nine more kinds to pick from: anime places, cyberpunk, science fiction, fantasy, Japan, sea, flowers, abstract, black and white. The most liked pictures come first.

**Look**
- No more tints: backgrounds, lines and text are neutral in every theme, and black is black. Themes only change the accents.
- Removed the Graphite theme and "Follows the time of day"

**Get apps**
- Over 130 programs in twelve groups, among them Discord PTB and Canary, more browsers, launchers, runtimes and developer tools
- Removed CrystalDiskInfo, CPU-Z and HWiNFO

## 1.14.0

**Debloater**
- New level "X-Lite": everything from Maximum plus what Windows X-Lite removes. That adds Edge, the built-in apps, the search index, drive encryption, power throttling, Defender, SmartScreen, UAC and updates.
- It leaves the Store in place, because undo needs it for the other apps, and Edge if it is your only browser
- Protection and updates still need a second confirmation. Every change is listed under History and undo; removed apps come back through the Store.
- New entries: pause updates, suggested actions, seconds in the clock, startup sound, Dynamic Lighting. 258 in total.

**Animations**
- Panel, menus and popups slide out of the bar in one movement, and reverse smoothly if you close them halfway
- Pages in the panel push each other aside instead of just appearing
- The bar slides in at startup and after full screen. New items drop in, the others move over.
- Pages in Settings and Task Manager slide in too
- Settings > Look > Animations still makes all of it faster or turns it off

## 1.13.0

**Debloater**
- New group "Security": turn off Defender's real-time protection, SmartScreen or UAC prompts. Recommended: keep all three on.
- These entries aren't part of any level, setup file or copied choice, and need a second confirmation. 253 entries in total.
- Defender's entry stays locked until you turn off Tamper Protection in Windows Security

**Fixed**
- A bar that hides itself stays open while something hangs from it
- Tests no longer write into the settings folder of the installed version

## 1.12.0

**Wallpapers**
- AntiBloat can pick your wallpaper: black pictures in the dark theme, white ones in the light theme. Kinds, interval, strictness and one per screen are up to you.
- Pictures come from wallhaven.cc (SFW only, with an extra tag filter) or are generated offline
- Seven new generated wallpapers: planet, moon, silk, dunes, heights, city, orbits

**Desktop**
- Dropdowns are attached to the bar, with one continuous outline
- Apps open on the virtual desktop and monitor you're on. Before, starting a running app on Desktop 2 switched back to Desktop 1.
- Mullvad has its own page in the panel and in the settings. The lock in the bar is optional and off by default.
- The volume slider on the Music page controls Spotify's own volume. Needs the Spicetify extension; restart Spotify once after the update.

**Debloater**
- 15 new entries, mostly telemetry: diagnostic data details, usage counting tasks, appraisal service, licence reports, online fonts, and more. 250 in total.

**Fixed**
- Bar: apps, meters and tray icons overlapped on small or scaled screens. Items that don't fit move into a menu.
- Files and Notepad: tabs became unreadable when many were open
- The dock was wider than the screen with many apps
- Settings: the last pages couldn't be reached in a small window
- Task Manager: overlapping numbers on the Performance page in small windows

## 1.11.0

**Files**
- Batch rename with numbering, dates, search and replace, and a live preview
- Disk usage map and duplicate finder
- Split view (F8), adjustable columns, folder colours that Explorer shows too

**Notepad**
- Command palette (Ctrl + Shift + P), go to file (Ctrl + P), search in files (Ctrl + Shift + F), folder tree (Ctrl + B)
- Markdown preview (F9), diff (F8), minimap (Ctrl + M)
- Printing, a second window, font choice, multi-line regex, commands for sorting and removing duplicate lines

**Viewer and capture**
- Crop and resize into a copy without metadata, compare two pictures
- Screen recording to MP4 with optional audio, on-screen ruler

**Task Manager**
- Pages for network connections and for what slows the PC down
- Small always-on-top overlay for CPU, GPU, memory and temperature

**Debloater**
- Finds leftovers after an uninstall
- App permissions: microphone, camera, location and more
- Shows what the last Windows update brought back
- Setup file for moving to another PC

**Wallpaper**
- Audio visualiser along the bottom edge

## 1.10.0

**Widgets**
- Clock with five faces, song and lyrics, weather, month, load, photos, countdown and last note on the wallpaper
- Option to hide the desktop icons

**Windows**
- Window overview, Alt + Tab replacement, snap zones (Shift while dragging), hot corners, power page
- Window positions are remembered per monitor setup. Rules for position and always on top per app.
- Live thumbnail of a window that stays on top
- Scenes for look, volume, VPN and open apps

**Capture**
- Screenshots with annotations, OCR, colour picker, pin to screen

**Dock, bar and panel**
- Dock at the sides and on all monitors, recycle bin, folders, spacers, unread counts, drop files on icons, volume with the wheel
- Weather, lyrics, copy progress and the output of your own command in the bar. Its parts can be reordered.
- Shelf for files, quick notes, 27 quick tiles, monitor brightness

**Other**
- Quick preview with Space in Files
- Installing 49 programs through winget
- Page with every change, file and connection. Problem reports copy the log without personal data.
- Optional update check
- First run setup

## 1.9.0

**Themes and layouts**
- Fourteen themes with a dark and a light half
- New layouts: Islands, Classic, Bare
- Frosted, transparent and paper backgrounds, icon styles, fonts, rounded screen corners
- Generated wallpapers, accent colour from the wallpaper or the song, dark mode by time
- Share your setup as text, or as a picture without private content

**Music**
- Visualiser as bars, wave or ring, and a full page view

**Mullvad**
- Connect, disconnect and change locations without its app

**Start**
- Calculator, units, dates, settings, commands, windows, timers, emoji, snippets, web search, clipboard history

**Bar**
- Live activities for timers and events, optionally volume, drives and new autostart entries
- Indicator for microphone and camera use
- Can be at the bottom, hide automatically, or contain the apps

## 1.8.4

- The context menu of an app in the dock and in Start shows its jump list tasks, such as *New private window* in browsers. Recent files aren't shown.

## 1.8.3

- Fixed: the bar stayed on top when the active window went full screen, e.g. a browser with F11
- With several monitors, the bar stays hidden on the one with the full screen app

## 1.8.2

- Files sorts like File Explorer. Sorted by date, newest first, folders come last.
- Subfolders of Downloads are sorted by date too
- New option: default order

## 1.8.1

- The sidebar of Files is grouped

## 1.8.0

**Notepad**
- Text editor with tabs, line numbers, word wrap, search and replace with regex, multiple cursors and undo
- Syntax highlighting for over 40 languages
- Large files: 300 MB with 4.5 million lines open in half a second
- Tabs and unsaved text are restored, also after a crash
- Keeps encoding, BOM and line breaks, and can convert them
- Asks before overwriting a file that another program changed
- Replaces Windows' Notepad in Start and the dock. Files of your code editor stay with it.

**Other**
- Menus longer than the screen can be scrolled

## 1.7.0

- 235 debloat entries instead of 177: AI agents, Copilot in Office, telemetry of Office, Firefox, NVIDIA and developer tools, cloud sync, SMB 1, AutoPlay, Remote Desktop and more
- New level *Maximum*
- Entries that can break something are marked in red, aren't part of any level, and need a second confirmation
- SmartScreen and UAC can't be turned off, like updates, the firewall and Defender
- Build instructions in the readme

## 1.6.1

- Version and link to the repository in the settings
- `build.cmd`, with `-Install` for Rust and the C++ build tools
- New documents: [debloat entries](docs/DEBLOAT.md), [architecture](docs/ARCHITECTURE.md), [contributing](CONTRIBUTING.md)

## 1.6.0

**Debloater**
- 177 entries instead of 96, covering everything Win11Debloat has for Windows 11
- Mutually exclusive options are grouped
- Pinned apps of Windows' Start menu can be cleared and restored

**Discord calls**
- Several Discord clients at once
- Discord no longer comes to the front while it's controlled from the panel
- Fixed: the call disappeared while a menu or the settings were open in Discord
- Fixed: a click could hit a voice channel behind a closed menu
- Fixed: wrong participant count, jumping call duration
- Avatars load while Discord is minimised

**Files and Task Manager**
- "New" moved to the context menu in Files
- The path no longer starts with the drive
- Entries that got new steps in an update aren't reported as "came back" any more

## 1.5.0

- The call page follows Discord within a third of a second and supports private calls
- Context menu for participants

## 1.4.5

- Programs typed into the path of Files start in the current folder
