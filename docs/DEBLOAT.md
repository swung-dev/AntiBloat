# What Hyper can change

<!-- Made from catalog/catalog.txt. To make it anew: set AB_WRITE=1 and run: cargo test the_page_is_current -->

299 entries. A level selects its own entries and those of the levels before it. Entries "by hand" are only changed when you pick them yourself.

| Level | Entries | What it covers |
|---|---|---|
| Light | 36 | Ads, suggestions, telemetry. Nothing you use stops working |
| Recommended | 70 | Also AI, widgets and preinstalled apps that few people open |
| Strong | 35 | Also background services and features that some people use |
| Maximum | 33 | Also apps and comforts you may miss. Nothing breaks |
| X-Lite | 27 | As few processes as Windows allows, and it stays that way: also Edge, the built-in apps, printing, shared folders, indexing, Defender, SmartScreen, UAC and updates |
| By hand | 98 | Your choice, never part of a level |

🔴 marks what can break something for people who do not expect it. Only the X-Lite level contains such entries, and Hyper asks once more before it touches one. There are 24 of them.

The page Optimize chooses by goal instead: Everyday (15 entries), Games (19 entries), Weak PC (29 entries).

- [Ads and suggestions](#ads-and-suggestions)
- [Telemetry and tracking](#telemetry-and-tracking)
- [AI](#ai)
- [Preinstalled apps](#preinstalled-apps)
- [Apps from the maker of your PC](#apps-from-the-maker-of-your-pc)
- [Search, Start and taskbar](#search-start-and-taskbar)
- [Windows side by side](#windows-side-by-side)
- [File Explorer](#file-explorer)
- [Browsers](#browsers)
- [Programs](#programs)
- [Games](#games)
- [Background services](#background-services)
- [Windows Update](#windows-update)
- [Speed and system](#speed-and-system)
- [Old parts of Windows](#old-parts-of-windows)
- [Parts to switch on](#parts-to-switch-on)
- [Security](#security)

## Ads and suggestions

Windows recommending things you did not ask for.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Suggestions in Start | Light | Takes the recommended tips, apps and websites out of Start. |  |
| Apps that install themselves | Light | Stops Windows from installing sponsored apps on its own. |  |
| Ads in the Settings app | Light | No Microsoft 365, OneDrive and Game Pass offers in Settings. |  |
| Tips, welcome pages and "finish setting up" | Light | No pop-ups with tips, no welcome page after updates, no reminder to finish the setup. |  |
| Ads on the lock screen | Light | Keeps the picture, removes the facts and tips. |  |
| OneDrive ads in File Explorer | Light | No sync offers above your files. | OneDrive's own notices in File Explorer. |
| "Use Windows with your phone" offers | Light | Stops the offers. Phone Link itself keeps working. |  |
| Suggested apps when sharing | Light | Only your own apps appear in the share window. |  |
| Spotlight on the desktop | Recommended | No rotating pictures with links on the desktop background. | The Spotlight background and its icon. |
| "Learn about this picture" on the desktop | By hand | Hides the icon and keeps the Spotlight background. |  |
| "Search the Store" for unknown files | Recommended | When Windows does not know a kind of file, it shows your programs and no offer from the Store. |  |
| Daily pictures on the lock screen | Maximum | The lock screen keeps one picture and loads nothing from Microsoft. | The new picture each day. |

## Telemetry and tracking

What Windows tells Microsoft, and apps tell each other.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Diagnostic data | Light | Sets it to the lowest level this edition allows and stops the service that sends it. |  |
| Tasks that collect usage data | Light | Switches off the compatibility appraiser and the customer experience program. They also cause sudden disk and processor load. |  |
| Advertising ID | Light | Apps no longer get a number that follows you from one to the next. |  |
| Tailored experiences | Light | Diagnostic data is not used for offers. |  |
| Feedback questions | Light | Windows stops asking how likely you are to recommend it. |  |
| Typing and handwriting data | Light | What you type and write is not collected to improve recognition. | Suggestions learn less from you. |
| Online speech recognition | Light | Your voice is not sent to Microsoft. Voice access works without it. | Dictation with Win + H. |
| Activity history | Light | Windows no longer records or sends which files and pages you opened. |  |
| App launch tracking | Recommended | Windows stops tracking app starts. | "Most used" in the Windows Start menu. |
| Language list for websites | Light | Websites do not see which languages you have installed. |  |
| Error reports | Recommended | Crash reports are not sent. | Microsoft is not told about crashes on this PC, and Windows keeps fewer notes about them. |
| App inventory | Light | Windows no longer compiles a list of your programs for Microsoft. |  |
| Automatic file uploads to Defender | By hand | Defender asks before it uploads a suspicious file. Protection stays on. | 🔴 Defender protects you less well: it cannot check an unknown file in time. |
| Location | Strong | Apps and Windows cannot ask where you are. | Weather, maps, automatic time zone and Find my device no longer know your location. |
| Store apps in the background | Strong | Apps from the Store only work while they are open. | Notifications from closed apps: mail, chats, alarms. |
| Find my device | Maximum | Windows no longer sends the location of this PC to your Microsoft account. | Finding a lost laptop. |
| Customer Experience Program | Light | Windows takes no part in Microsoft's program that measures how people use it. |  |
| Reports of the Malicious Software Removal Tool | Recommended | The tool still cleans. It no longer tells Microsoft what it found. |  |
| Joining open hotspots | Light | Windows no longer connects by itself to open networks that it finds nearby. |  |
| More of the diagnostic data | Light | Leaves the name of this PC out of diagnostic data, stops the download of new telemetry settings, and keeps telemetry from using your sign-in for a proxy. |  |
| Tasks that count what you use | Light | Windows no longer counts in the background which of its features you use, how much energy that takes, and what this PC is made of. |  |
| Tips and ratings in help and settings | Light | The Settings app loads no tips from Microsoft, and help does not report what you read. |  |
| Updates for speech recognition | Light | Windows no longer downloads new speech models by itself. |  |
| Map data in the background | Light | Offline maps are not updated by themselves, and their page in the settings asks nobody. |  |
| Licence reports | Recommended | Windows stops sending reports about its activation. It stays activated. |  |
| Fonts from the internet | Recommended | Windows no longer asks a server for fonts it does not have. | Text in a font you have not installed shows in another one. |
| Apps sent to this PC from elsewhere | Recommended | Nobody can start an installation on this PC from the Store's website or another device. | Installing an app here from the website of the Store. |
| Repairs that Microsoft suggests | Recommended | Windows no longer looks in the background for problems that Microsoft knows, and does not report them. | Windows does not repair known problems by itself. You can still start the troubleshooters. |
| Check of your programs for large updates | Strong | The service that makes a list of your programs and devices for Microsoft stays off. | Windows warns you no longer before a large update that a program will not work with it. |
| Windows Ink Workspace | Strong | The panel for the pen goes, and with it its suggested apps. The pen itself keeps working. | The button for the pen on the taskbar. |
| Backup of your apps and settings to Microsoft | Strong | Windows no longer keeps a list of your apps and settings in your Microsoft account. | A new PC does not offer you the apps and settings of this one. |
| Family safety in the background | Maximum | The tasks that report to the family of a Microsoft account stay off. | Parental controls on this PC. |
| Energy reports | Maximum | Windows no longer examines the energy use of this PC when it is idle. | The report that Windows makes by itself. You can still make one with powercfg. |
| Windows Health and Optimized Experiences | X-Lite | A newer service that watches this PC "for a better user experience". Microsoft does not say what it reports. | Nobody has described what else it does. If something feels odd afterwards, take this back first. |
| Text messages in the cloud | Light | Windows stores no text messages on Microsoft's servers. |  |
| Listening for a wake word | Recommended | No app listens to your microphone while it waits for its name. | Starting an assistant by voice, such as "Hey Copilot". |
| Steps Recorder | Recommended | Takes away the old tool that records your clicks and screens for support. | Steps Recorder. |
| Your name and other apps | Strong | Store apps cannot ask for your name and picture, or look at which other apps run. | Your name in a few Store apps. |
| Windows test versions | Strong | Hides the Insider program, stops its service and Microsoft's trials of new features on your PC. | Joining the Windows Insider program. |
| Camera on the lock screen | Strong | Nobody can start the camera before signing in. | Taking pictures without signing in. |
| Clipboard on your other devices | Strong | What you copy stays on this PC. The history on Win + V keeps working. | Copying on one PC and pasting on another, or on your phone. |
| Settings in your Microsoft account | Maximum | Windows no longer copies your theme, Wi-Fi passwords and settings to your account. | The same settings on your other PCs and on a new one. |
| Going on with something on another device | Maximum | Windows does not look for your phone and other PCs. | Phone Link, sharing with nearby PCs, and opening a page from your phone. |
| Recent files in Start and in the dock's menus | Maximum | Windows no longer lists what you opened last. | The recent files in the right-click menu of a program. |
| Notifications on the lock screen | By hand | Nobody can read your messages on a locked PC. | Seeing a notification without signing in. |
| Clipboard history | By hand | Windows remembers only the last thing you copied. | Win + V. |
| Old way of finding devices by name | By hand | Your PC no longer asks everybody in the network for a name. Others can use that question to fool it. | Finding very old devices by name. Their address still works. |

## AI

Copilot, Recall and the AI in small tools.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Copilot | Recommended | Removes the Copilot app, its button and its key. | Copilot. It can be installed again from the Store. |
| Recall | Recommended | Windows takes and stores no pictures of your screen. | Recall, on PCs that have it. |
| Click to Do | Recommended | No AI actions on what is on your screen. |  |
| AI in the Settings app | Recommended | Settings search works as before, without an AI agent. |  |
| AI service at startup | Recommended | Starts only when a program asks for it. |  |
| AI in Paint | Recommended | No Cocreator, image generation or generative fill. |  |
| AI in Notepad | Recommended | No Rewrite or Summarise. |  |
| AI Hub app | Recommended | Microsoft's showcase for AI apps. |  |
| AI agents | Recommended | No AI agent can connect to your files and programs through Windows. |  |
| Apps that use the AI of Windows | Recommended | Store apps cannot use the AI models that come with Windows. | AI functions of a few Store apps. |

## Preinstalled apps

Each can be installed again from the Store.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Bing news, weather, sports, money | Recommended | Removes the Bing apps. | The Weather app. Any browser can show the weather. |
| Sponsored apps and games | Light | Candy Crush, TikTok, Instagram, Facebook, Netflix, Disney+, Prime Video and others that came with the PC. | The ones you use yourself. Lock this entry to keep them. |
| Microsoft 365 promo app | Recommended | The "Microsoft 365 Copilot" app that opens the website. Installed Office programs stay. |  |
| Clipchamp | Recommended | Microsoft's video editor. |  |
| Teams | Recommended | Both versions that came with Windows. | Teams. Lock this if you need it for work or school. |
| New Outlook and the old Mail | Maximum | Removes both mail apps. Classic Outlook of Office stays. | Mail and Calendar in these apps. |
| Widgets | Recommended | Removes the news and weather board with its background processes. | The Widgets board. |
| Tips and Feedback Hub | Recommended | Two apps that mostly link to websites. |  |
| Get Help | Maximum | Microsoft's support app. | The troubleshooters of the Settings app, which open in it. |
| Small Microsoft apps | Recommended | PC Manager, Journal, Power BI, Network Speed Test and OneNote for Windows 10. | Notes in these apps that are not synced with your account. |
| Maps | Recommended | The Maps app, its service and its downloads. |  |
| Old and discontinued apps | Recommended | 3D Viewer, Paint 3D, Print 3D, Mixed Reality, Skype, Cortana, People, Messaging, Movies & TV, the old Xbox app. |  |
| Power Automate and Dev Home | Recommended | Automation and developer tools that few people open. |  |
| Family and Quick Assist | Recommended | Family Safety and remote help. | Parental controls and remote help with these apps. |
| To Do and Sticky Notes | Maximum | Removes both. | Notes that are not synced with your account. |
| Sound Recorder and Alarms | Maximum | Removes both. | Alarms and timers you have set. |
| Phone Link | Maximum | Removes the app and its background process. | Messages and calls of your phone on this PC. |
| Camera | X-Lite | Removes the app. Other programs can still use the camera. |  |
| Media Player | X-Lite | Removes the new player. The old Windows Media Player stays. | The program that music and videos open in. Windows asks once for another one, and Hyper Viewer is on that list. |
| OneDrive | Maximum | Takes OneDrive out of autostart and stops it. The program stays, your files too. | Syncing, until you open OneDrive yourself. |
| The OneDrive program | By hand | Runs OneDrive's own uninstaller. Files that are on this PC stay. | 🔴 Files that are only in the cloud vanish from this PC, and nothing backs up your folders any more. |
| Paint | X-Lite | Removes the app. | Paint and its edits in Snipping Tool. |
| Snipping Tool | X-Lite | Removes the app. On Win + Shift + S Hyper's own tool takes over, which also copies and saves the picture. | The Snipping Tool with its editor and recorder. While Hyper's desktop is off, Win + Shift + S only copies. |
| Photos | X-Lite | Removes the app. | The viewer that pictures open in. Windows asks once for another one, and Hyper Viewer is on that list. |
| Calculator | X-Lite | Removes the app. | The calculator, also on the key for it. |
| Notepad | X-Lite | Removes the app. | The editor that text files open in, unless you have set another one. |
| Whiteboard | Maximum | Removes the app. | Boards that are not synced with your account. |
| Remote Desktop and Windows 365 | Maximum | Removes both apps. The old Remote Desktop program stays. | The newer app for connecting to other PCs. |
| Surface Hub | Maximum | Removes the app. | The settings of a Surface Hub. |
| Spotify from the Store | By hand | Removes the version that often comes with a PC. One from Spotify's website stays. |  |
| WhatsApp | By hand | Removes the app. | Messages on this PC. Your phone keeps them. |
| Windows Terminal | X-Lite | Removes the app. Commands open in the old window again. | Tabs and settings of the terminal. 🔴 Shortcuts and tools that expect the terminal can fail to open. |
| Xbox sign-in | By hand | Removes the two parts that sign games in to Xbox. | 🔴 Minecraft, Forza, Sea of Thieves and other games no longer start or save. |
| Microsoft Store | By hand | Removes the Store. | 🔴 You cannot install or update Store apps, and Windows cannot repair its own. Undo asks Windows to download the Store again. |
| Microsoft Edge | X-Lite | Runs Edge's own uninstaller, also where Windows does not offer it. The part that other programs show web pages with stays. | 🔴 Bookmarks and passwords that are not synced are gone. Some programs, help pages and widgets open only in Edge. |

## Apps from the maker of your PC

Only what is installed here shows up.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| HP | By hand | Removes the Store apps of HP. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| Dell | By hand | Removes the Store apps of Dell. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| Lenovo | By hand | Removes the Store apps of Lenovo. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| ASUS | By hand | Removes the Store apps of ASUS. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| Acer | By hand | Removes the Store apps of Acer. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| MSI | By hand | Removes the Store apps of MSI. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| Samsung | By hand | Removes the Store apps of Samsung. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |
| LG | By hand | Removes the Store apps of LG. Drivers stay. | Support, warranty and special keys or lights that these apps look after. |

## Search, Start and taskbar

How Windows' own search, Start menu and taskbar behave when Hyper is closed.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Web results in search | Recommended | Search finds what is on this PC and does not send every letter to Bing. | Answers from the web in Windows search. |
| Pictures and events in search | Light | A plain search window without daily pictures. |  |
| Searching your Microsoft account | Recommended | Search stays on this PC. | OneDrive and Outlook results in Windows search. |
| Task View and Chat on the taskbar | Recommended | A clean Windows taskbar for when Hyper is closed. The shortcuts still work. |  |
| "End task" on the taskbar | Light | Adds End task to the right-click menu of the Windows taskbar, for programs that hang. |  |
| Search on the Windows taskbar | Recommended | What stands beside the Start button. One of: Hidden, Icon, Icon and text, Box. |  |
| Suggested actions when you copy something | Recommended | No bar with suggestions after you copy a phone number or a date. |  |
| Seconds in the taskbar clock | By hand | Shows seconds in the clock of the Windows taskbar. |  |
| A click goes to the last window | By hand | Clicking an app on the Windows taskbar opens the window you used last, without the little pictures first. |  |
| Windows taskbar on the left | By hand | The Start button moves to the corner, as in Windows 10. |  |
| Windows of one app on the taskbar | By hand | Whether they share a button. Only on their own do they have names. One of: One button, When full, On their own. |  |
| The same on other screens | By hand | For the taskbars of a second and third screen. One of: One button, When full, On their own. |  |
| Apps on several taskbars | By hand | On which screens the button of an app stands. One of: All, Main and its own, Only its own. |  |
| "Recommended" in the Windows Start menu | Maximum | Leaves only pinned apps and the list of all apps. | New apps and recent files there. |
| Pinned apps in the Windows Start menu | By hand | Empties the place for pinned apps. Undo brings back exactly those that were there. One of: Clear mine, Clear everybody's. | Clear mine: Your arrangement there, until you undo it. Clear everybody's: The arrangement of everybody on this PC, until you undo it. |
| All apps in the Windows Start menu | By hand | How the long list looks. One of: Categories, Grid, List, Hidden. | 🔴 Hidden: Without this list you only reach pinned apps and the search in the Windows Start menu. |
| Your name in the Windows Start menu | Maximum | Hides your name and picture there. | Your name and the way to your account settings there. |
| Store apps in Windows search | Maximum | Search no longer suggests apps from the Store. Windows keeps them in a file, which is closed for reading. | Finding a new app in the Windows search. |
| Web parts of Windows search | Maximum | The search window no longer keeps a browser in memory. | Pictures and web content in that window. |

## Windows side by side

Snapping windows and switching between them.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Window snapping | By hand | Windows stay where you drop them. | 🔴 Win and the arrow keys do nothing any more, and dragging to an edge neither. |
| Suggestions beside a snapped window | By hand | Windows no longer asks what should go on the other half. |  |
| Snap layouts | By hand | No layouts at the top of the screen and on the maximise button. |  |
| Browser tabs in Alt + Tab | By hand | How many of the last tabs stand between the windows. One of: None, 3, 5, 20. |  |

## File Explorer

Less clutter around your files.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Show file extensions | Light | photo.jpg.exe no longer looks like a photo. |  |
| Full right-click menu | Recommended | No "Show more options". | The short menu of Windows 11. |
| Gallery | Recommended | Removes Gallery from the sidebar. |  |
| File Explorer opens | By hand | The first folder of a new window. One of: This PC, Home, Downloads, OneDrive. |  |
| Home in the sidebar | By hand | Removes Home from the sidebar. |  |
| OneDrive in the sidebar | By hand | Removes OneDrive from the sidebar. Syncing goes on. |  |
| USB drives listed twice | By hand | They stay under "This PC" and no longer stand in the sidebar a second time. |  |
| Your folders under "This PC" | By hand | Desktop, Documents, Downloads, Music, Pictures and Videos stand there again, as in Windows 10. |  |
| Drive letters | By hand | Where C: stands beside the name of a drive. One of: After, Before, Before, network only, Hidden. |  |
| Recent files and folders | Maximum | File Explorer no longer lists what you opened recently. | Quick access to recent files. |
| Show hidden files | By hand | For people who want to see everything. |  |
| Preloading File Explorer | Maximum | Saves memory. | The first folder opens slightly slower. |
| AutoPlay | Strong | Windows does nothing by itself when you plug in a stick, a phone or a card. | The question what to do with it. |
| Guessing what a folder holds | By hand | All folders open in the same view. Folders with many files open faster. | Large pictures by themselves in folders with photos. |
| Less space between files | By hand | File Explorer shows more files at once. |  |
| Boxes for choosing files | By hand | Takes the tick boxes beside files away. |  |

## Browsers

Offers, AI and background work. Passwords, bookmarks and extensions are not touched.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Secure DNS of Edge stays as it is | By hand | Edge switches secure DNS off as soon as one of the entries below is set. This writes down the mode and the server you have now, so it stays on. It comes along by itself. |  |
| Edge in the background | Light | Edge does not start with Windows or keep running after you close it. |  |
| Tabs of Edge go to sleep | Strong | A tab you have not looked at for five minutes gives its memory and processor time back. | Such a tab needs a moment when you go back to it. |
| Ads and shopping in Edge | Recommended | No shopping offers, rewards, news or "make Edge your default". |  |
| Usage data of Edge | Recommended | Edge sends no diagnostic data, does not personalise ads, and takes part in no experiments. |  |
| Copilot in Edge | Recommended | No sidebar, and Copilot does not read your pages. | Copilot and the sidebar in Edge. |
| What you type in Edge | Strong | The words you write on websites no longer go to Microsoft for predictions and spelling. The dictionary on this PC checks them. | Suggestions for the rest of a sentence, and the grammar check. |
| Extras in Edge | Maximum | No menu when you select text, no search in pictures, no Drop, no surf game. | These parts of Edge. |
| Secure DNS of Chrome stays as it is | By hand | Chrome switches secure DNS off as soon as one of the entries below is set. This writes down the mode and the server you have now, so it stays on. It comes along by itself. |  |
| Chrome in the background | Recommended | Chrome does not start with Windows or keep running after you close it. | Apps and extensions of Chrome that work without a window. |
| Memory Saver of Chrome | Strong | Tabs you have not looked at for a while give their memory back. | Such a tab loads again when you go back to it. |
| Offers and questions in Chrome | Recommended | No shopping offers, no surveys, no adverts for other parts of Chrome, no "make Chrome your default". | The cards on the new tab page, and alerts about prices. |
| What Chrome tells Google | Recommended | The addresses you visit and the words you write are not sent to make Chrome better. The usage statistics can only be switched off in Chrome itself, under "You and Google", because Chrome ignores the policy for them on private PCs. | The spelling check of Google. The dictionary on this PC checks your words. |
| AI in Chrome | Recommended | No Gemini, and no AI model of several gigabytes on your disk. | Gemini and the help with writing in Chrome. |
| Brave in the background | Recommended | Brave does not start with Windows or keep running after you close it. | Apps and extensions of Brave that work without a window. |
| Memory Saver of Brave | Strong | Tabs you have not looked at for a while give their memory back. | Such a tab loads again when you go back to it. |
| Usage data of Brave | Recommended | No daily ping, no product statistics, no crash reports, and no taking part in Web Discovery. |  |
| Rewards, News, VPN and Talk in Brave | Strong | The offers of Brave go, and with Rewards also its own adverts: the sponsored pictures on the new tab page and the ones that pop up. Shields and the ad blocker stay. | These parts of Brave. The VPN also when you pay for it. |
| AI in Brave | Recommended | No Leo, and no AI models on your disk. | The assistant Leo. |
| Wallet of Brave | Maximum | No wallet for crypto, and websites can no longer ask for one. | The wallet. What is in it stays there, and you see it again when you undo this. |
| Small extras of Brave | Maximum | No reader view for whole sites, no offers of archive.org, no addresses for forwarding mail. | Speedreader, the Wayback Machine and Email Aliases. |
| Tor in Brave | By hand | Takes Tor and its files out of Brave. | Private windows with Tor. |
| Secure DNS of Firefox stays as it is | By hand | Where Mozilla has switched secure DNS on, Firefox takes it back as soon as one of the entries below is set. This keeps it on. It comes along by itself. |  |
| Usage data of Firefox | Recommended | Firefox sends no usage data, runs no studies, and stops asking to be your standard browser. |  |
| Adverts and tips in Firefox | Recommended | No sponsored sites and stories on the new tab page, no sponsored suggestions while you type, no recommended extensions and features. |  |
| Stories on the new tab page of Firefox | Strong | The new tab page shows your own sites and nothing to read. | The recommended stories. |
| AI in Firefox | Recommended | No chatbot in the sidebar, no summaries of links, no groups of tabs by AI. Translating pages works on this PC and stays. | These parts of Firefox. |
| Firefox in the background | Strong | Firefox does not start with Windows, and no task looks for updates while it is closed. | Firefox only updates itself while it is open. |
| Extras in Firefox | Maximum | No VPN offer of Mozilla, no search in pictures. | These parts of Firefox. |

## Programs

Usage data and extras of other programs you have.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Usage data of Office | Recommended | Word, Excel and the others send neither required nor optional diagnostic data. |  |
| Copilot in Office | Strong | No Copilot in Word, Excel, PowerPoint and OneNote. | Copilot in Office, also if you pay for it. |
| Moving to the new Outlook | Recommended | The Outlook you know stays, and does not switch over by itself. |  |
| Usage data of developer tools | Recommended | Visual Studio, PowerShell and .NET send no usage data. |  |
| Usage data of the NVIDIA driver | Recommended | Takes back your consent and stops the service that sends it, on older drivers. |  |

## Games

Nothing here touches the games themselves.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Background recording | Recommended | Games are not recorded all the time. | "Record what happened" in Game Bar. |
| Game Bar | Strong | Removes the overlay on Win + G, and the message that asks for it when a game starts. | The overlay, its screenshots and recordings. |
| Xbox app | Maximum | Removes the app. You can still sign in to games. | Game Pass on this PC. |
| Xbox services | Strong | They start only when a game asks for them. |  |
| Gaming Services | X-Lite | The package behind Game Pass, and the two input services it installs. All of them start with Windows, also without a single Xbox game. The input services stay, but start only when something asks for them. | 🔴 Game Pass and games from the Xbox app no longer start. A few new games may not see a controller. The Store has the package under "Gaming Services". |
| Game Mode | Recommended | Makes sure it is on. While you play, Windows installs no drivers and does not ask for a restart. |  |
| Games in a window | Recommended | Older games (DirectX 10 and 11) in a window or without a border show their pictures in the newer way of Windows. They answer faster, and screens with a variable rate can follow them. |  |
| The graphics card plans its own work | By hand | "Hardware-accelerated GPU scheduling". It takes a little work off the processor, and DLSS needs it for generated frames. Some games gain from it, some lose, so compare. Old cards ignore it. |  |
| Virtual Machine Platform | By hand | A layer below Windows for virtual PCs. Microsoft names it, next to memory integrity, as something that can cost frames in games. | Linux (WSL), Docker, Windows Sandbox and Android emulators that use it no longer start. |
| Mouse acceleration | By hand | Turns it off, so the pointer moves exactly as far as your hand. Many players want this. |  |
| Memory integrity | By hand | Takes away a shield around the core of Windows. Microsoft names it as a way to get more frames in games. | 🔴 A bad driver can take over the whole PC. Some games with anti-cheat and some work PCs ask for this shield and refuse to start without it. |

## Background services

"Manual" means that Windows starts a service only when something needs it.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Shop demo mode | Light | For PCs on display in a shop. |  |
| Fax | Recommended | The fax service. | Sending faxes through a modem. |
| Remote registry | Light | Nobody can change your registry over the network. |  |
| Media sharing on the network | Recommended | The old Media Player does not offer your library to other devices. |  |
| Wallet, NFC payment and phone service | Strong | Parts for tablets with a payment chip or a SIM card. | Paying by NFC and calls on such devices. |
| Tracking moved files on a network | Strong | Keeps shortcuts working when files move between PCs in a company network. |  |
| Compatibility assistant | Strong | Watches old programs and suggests fixes. | The prompt that asks whether an old program was installed correctly. |
| One process for each service | Strong | Windows gives every service a process of its own. This puts them together again, which saves 30 to 60 processes. The services stay the same. | If one service crashes, others in the same process stop with it. |
| Counting data per app | Maximum | Windows no longer counts how much each app sends and receives. | The page "Data usage" in the settings, and data limits. |
| Looking for devices on the network | Maximum | No search for TVs, media servers and similar devices in the background. | Casting to a TV from Windows, and routers that open ports for games by UPnP. |
| Intel's helper services | Maximum | Three small programs that come with Intel's drivers. The drivers work without them. | Messages from Intel's storage and management tools. |
| Parental controls | Strong | The service behind Family Safety. | Time limits for children's accounts. |
| Printing | X-Lite | Stops the print service, which several attacks have used. | 🔴 You cannot print any more, not even to a PDF file. |
| Search index | X-Lite | No indexing in the background. | 🔴 The Windows search gets slow and misses files. Outlook no longer finds old mail. |
| Preloading apps (SysMain) | By hand | Helps PCs with a hard disk. With an SSD it changes little either way. | Apps you use often may open a moment later. Windows compresses its memory with the help of this service, and with 8 GB or less it needs that. |
| Collectors for diagnosis | Strong | Two services that gather data for Microsoft's support and for developers. | The troubleshooters in the Settings app. |
| Offline files | Strong | For folders of a company server that go along on a laptop. | Working on files of a company server without a connection to it. |
| Sensors | Maximum | For tablets and laptops that turn the picture and adapt the brightness. | Turning the picture and adapting the brightness by themselves. |
| Windows Mixed Reality | Strong | Starts only for headsets of this kind. SteamVR and Quest do not need it. |  |
| Remote Desktop to this PC | By hand | Nobody can sign in to this PC over the network, even with your password. | 🔴 If you control this PC from elsewhere, you lock yourself out. Connecting from here to others still works. |
| Services that start again by themselves | X-Lite | "Only when needed" is not enough for these: Windows finds a need at almost every start. They are switched off for good: the compatibility assistant, calls, payment by NFC, links to moved files and the AI service. | Calls on the PC, also through Phone Link, paying by NFC, and AI functions of Windows and its apps. |
| Shared folders in the network | X-Lite | The two services for folders and drives of other PCs, and for sharing your own. | 🔴 Network drives, a NAS and shared folders no longer open, and nobody reaches yours. Programs that keep their files there stop working. |
| VPN and dial-up of Windows | X-Lite | The services for VPN connections made in the Windows settings, and for internet through a modem with a user name. VPN programs with a driver of their own, such as Mullvad, do not need them. | 🔴 Such connections no longer work, and neither do VPN programs that use the VPN of Windows. A PC that goes online that way loses its internet. |
| Service of the clipboard history | X-Lite | Copy and paste work without it. | Win + V, and pasting what you copied on another device. |
| Measuring the network for streams | X-Lite | Helps a few programs that send video through your home network. | Casting and streaming games to another device can stutter more often. |
| MIDI | X-Lite | For keyboards and other instruments that are connected to the PC. | Such instruments, and music programs that use them. |

## Windows Update

Updates stay on, unless you pause them under Security.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Automatic restarts while you are signed in | Light | Windows waits until you restart it yourself. |  |
| Sending updates to other PCs | Light | Your connection is not used to pass updates on to strangers. |  |
| Early access to new features | Recommended | Security updates still arrive right away. Features arrive when they are finished. |  |
| Drivers from Windows Update | By hand | Windows does not replace drivers you installed yourself. | New devices may need a driver from the maker's website. |
| Software pushed by hardware makers | Recommended | Plugging in a mouse no longer installs its maker's software. |  |

## Speed and system

Only what can be measured. No "network boosters" or magic numbers.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Startup delay for apps | Light | Startup apps open right after you sign in. |  |
| Hibernation | Strong | Frees several gigabytes on the system drive. | Hibernating and fast startup. Sleep stays. |
| Fast startup | By hand | Shutting down really shuts down. Helps when devices or a second system misbehave. | Starting takes a few seconds longer. |
| Sticky Keys after pressing Shift five times | Recommended | The prompt no longer interrupts games. You can still turn Sticky Keys on in Accessibility. |  |
| Transparency effects | X-Lite | The Desktop Window Manager of Windows has less to draw. Menus and the taskbar get plain colours. |  |
| Software hidden in the firmware | Recommended | Some makers build programs into the firmware that install themselves in every new Windows. This stops them. | A maker's anti-theft software on some business laptops. |
| Long file paths | By hand | Programs may use paths longer than 260 characters. |  |
| Num Lock at sign-in | By hand | For the number keys on the right. One of: On, Off. |  |
| Animations of Windows | By hand | Windows opens and closes everything at once. Hyper has a setting of its own for this. |  |
| All notifications | By hand | Nothing pops up any more. | 🔴 You miss every notification: alarms, mail, chats, and warnings of Windows Security. |
| Lock screen | By hand | The PC starts with the password at once. | The picture before it. The password stays. |
| Home page of the Settings app | By hand | Settings opens with "System". |  |
| Storage Sense | Maximum | Windows no longer cleans up on its own. | The cleaning. "Clean up" here does it when you ask for it. |
| Automatic encryption of the drive | X-Lite | Windows does not encrypt the drive on its own. One that is encrypted already stays as it is. | 🔴 Somebody who steals the PC can read everything on it, if the drive is not encrypted yet. |
| Network while the PC sleeps | By hand | Saves battery on laptops that stay online in sleep. | Mail, messages and updates during sleep. |
| Remote Assistance | Recommended | Nobody can be invited to look at your screen through the old tool of Windows. Quick Assist is another one. | Help through Remote Assistance. |
| Quieter music during calls | Recommended | Windows no longer turns other sounds down when you talk to somebody. |  |
| Large files after a crash | Strong | After a blue screen Windows keeps a small file instead of one with up to all of your memory. | Details that only a developer needs. |
| Apps that Windows puts aside | Recommended | Windows no longer removes apps you have not opened for a while, to fetch them again later. |  |
| Signing in by itself after an update | Strong | After an update the PC waits for your password. | Your programs being ready again after a restart at night. |
| Blur behind the sign-in screen | By hand | The picture stays sharp. |  |
| Delay before a menu opens | By hand | Menus of Windows open at once instead of after 0.4 seconds. |  |
| Compressing the wallpaper | By hand | Your picture keeps its full quality. |  |
| Shaking a window | By hand | Shaking a window no longer minimises all others. |  |
| Startup sound | By hand | Windows starts without its sound. |  |
| Dynamic Lighting | By hand | Windows leaves the lights of keyboards and mice to the maker's program. | The colours you set in Windows for them. |
| Print key opens the Snipping Tool | By hand | The key copies the whole screen, as it used to. |  |
| Details on the blue screen | By hand | A crash shows its numbers, which helps when you look for the reason. |  |
| Messages while Windows starts and stops | By hand | Windows says what it is doing instead of "Please wait". |  |
| Keys for accessibility | By hand | Holding Shift, holding Num Lock and similar no longer ask anything in the middle of a game. | 🔴 People who need filter keys, toggle keys, mouse keys or high contrast can no longer switch them on from the keyboard. The Settings app still can. |
| Saving power for programs in the back | By hand | Windows no longer slows down programs you do not look at. Only for people whose long tasks run in the background. | Those programs take more of the processor while you play or work, and the boost for games does less. A laptop runs shorter on its battery and gets warmer. |
| Quieter scans of Microsoft Defender | Recommended | Scheduled scans aim for a fifth of the processor instead of half of it, at low priority, and wait until you are away. The protection itself stays exactly as it is. | A full scan takes longer. |
| Icon of Windows Security | X-Lite | The shield next to the clock is a program of its own. Windows Security itself stays as it is, and you find it in Start. | The icon, and the warning sign on it when something is wrong. |
| Keep it switched off | X-Lite | Windows and its updates switch services and tasks on again. A minute after you sign in, Hyper looks once, switches them off again, ends the helpers that came with them, and closes. Nothing stays in the background. | What you switch on again elsewhere, for example in the list of services, is off after the next sign-in. Take the entry back in Hyper instead. Your own settings, apps and protection are not part of this. |
| Hyper may save in protected folders | By hand | With "Controlled folder access", Windows Security keeps programs it does not know from changing Documents, Pictures, Videos and Music. Hyper is one of them. This puts Hyper and hBrowser on its list of allowed programs. The protection stays on, and nothing else is allowed. | Windows goes by the place of a program there. Another program that takes the place of Hyper's own file would be allowed as well. |
| Automatic maintenance | By hand | Windows does nothing by itself at night. | 🔴 Windows no longer trims your SSD, checks the drive for errors or cleans up. Over months the PC gets slower, and you hear of a failing drive too late. |
| System Restore | By hand | Frees the space that restore points take. | 🔴 If a driver or an update breaks Windows, you have no earlier state to go back to. Hyper's own undo keeps working. |

## Old parts of Windows

Tools from earlier versions that hardly anybody uses. Undo switches them on again.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| SMB 1 | Recommended | The first way of sharing files in a network. WannaCry used a hole in it. | Network drives and printers from before 2008. |
| Work Folders | Strong | For files of a company server on your own PC. | Work Folders of your company. |
| XPS printer | Strong | Microsoft's old rival of PDF. | Printing to XPS files. |
| Printing over the internet | Strong | For printers that you reach with a web address. | Such printers. Those in your own network are not meant. |
| Remote Differential Compression | Strong | Compares files with a server. Hardly any program still uses it. | Programs for servers that still use it. |
| The old Windows Media Player | Maximum | Removes the player from Windows 7. The new one is an app of its own. | Old programs that play videos through it. |

## Parts to switch on

Windows has them, but leaves them off.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Windows Sandbox | By hand | A small Windows in a window, for trying out programs. It forgets everything when you close it. Not in the Home edition. |  |
| Linux (WSL) | By hand | The two parts of Windows that Linux needs. After the restart, "wsl --install" fetches a Linux. |  |

## Security

Recommended: keep all of these on. Only for people who know the risk.

| Entry | Level | What it does | What you lose |
|---|---|---|---|
| Microsoft Defender's real-time protection | X-Lite | Defender stops checking files, programs and downloads, and its scheduled scans stop. That saves CPU and disk activity. MsMpEng.exe itself keeps running, because Windows protects it. | 🔴 Recommended: keep this on. Nothing checks your files for malware any more, unless you install another antivirus. |
| SmartScreen | X-Lite | Windows, Edge and Store apps no longer check programs and websites with Microsoft. smartscreen.exe is not started for that any more. | 🔴 Recommended: keep this on. Nothing warns you about dangerous downloads and fake websites. |
| Prompts for administrator rights (UAC) | X-Lite | Programs that ask for administrator rights get them without a prompt, like "Never notify" in Windows. This frees no process. | 🔴 Recommended: keep this on. Any program, including malware, can take over the whole PC without you noticing. |
| Windows updates | X-Lite | Pauses all updates until the year 3000. "Resume updates" in the Windows settings starts them again at any time. | 🔴 Recommended: keep this on. Security holes in Windows stay open. |
