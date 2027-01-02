# What Hyper-Suite can change

<!-- Made from tools/debloat/catalog.txt. To make it anew: set AB_WRITE=1 and run: cargo test the_page_is_current -->

280 changes. A level selects its own changes and those of the levels before it. Those "by hand" are only made when you pick them yourself. Nothing happens before you have seen the list and pressed Start.

| Level | Changes | What it covers |
|---|---|---|
| Light | 24 | Ads, suggestions, telemetry. Nothing you use stops working |
| Recommended | 60 | Also AI, widgets and preinstalled apps that few people open. The usual choice |
| Strong | 38 | Also background services and features that some people use |
| Maximum | 27 | Also apps and comforts you may miss |
| Bare | 20 | As few processes as Windows allows, and it stays that way: also Edge, the built-in apps, printing, shared folders and indexing |
| By hand | 111 | Your choice, never part of a level |

Risk: **low** means that nothing else needs it. **Medium** means that something some people use stops until you undo it. **High** can break something. Such changes are marked 🔴, there are 23 of them, and Hyper-Suite asks once more before it makes one. No level switches off protection or updates.

Undo: **exact** means that everything is as it was before, with the values this PC had. **From Windows or the Store** means that an app is restored, without what was saved only in it. **Not all of it** means that at least one app cannot be restored.

Windows: the versions a change is for. On others it is not shown. "10" is version 22H2. Microsoft documents most policies for Pro and higher. On Home some may have no effect.

Tested: every change of a setting is made and undone in a registry of its own, as Windows 10 and as Windows 11, with empty and with odd values. The strongest level with all below it was also made and undone on a real Windows 11 (build 26300, in a virtual PC), and every setting was back at its old value. The changes by hand were not tried there, and nothing was tried on a real Windows 10.

The page Optimise chooses by goal instead: Everyday (15 changes), Games (19 changes), Weak PC (27 changes).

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

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove suggestions from Start | Light | low | 10 and 11 | Takes the recommended tips, apps and websites out of Start. |  | exact |
| Stop apps that install themselves | Light | low | 10 and 11 | Stops Windows from installing sponsored apps on its own. |  | exact |
| Remove ads from the Settings app | Light | low | 10 and 11 | No Microsoft 365, OneDrive and Game Pass offers in Settings. |  | exact |
| Stop tips, welcome pages and "finish setting up" | Light | low | 10 and 11 | No pop-ups with tips, no welcome page after updates, no reminder to finish the setup. |  | exact |
| Remove ads from the lock screen | Light | low | 10 and 11 | Keeps the picture, removes the facts and tips. |  | exact |
| Remove widgets from the lock screen | Recommended | low | 11 from 22H2 | No weather, shares and news on the lock screen. | The weather on the lock screen. | exact |
| Remove OneDrive ads from File Explorer | Light | low | 10 and 11 | No sync offers above your files. |  | exact |
| Stop OneDrive from asking to back up your folders | Recommended | low | 10 and 11 | OneDrive no longer asks to move Desktop, Documents and Pictures into the cloud. | "Manage backup" in the settings of OneDrive. | exact |
| Stop "Use Windows with your phone" offers | Light | low | 11 from 22H2 | Stops the offers. Phone Link itself keeps working. |  | exact |
| Hide suggested apps when sharing | Light | low | 11 from 24H2 | Only your own apps appear in the share window. |  | exact |
| Remove the tray that drops down when you drag a file | By hand | medium | 11 from 24H2 | Nothing appears at the top of the screen while you drag a file. | Sharing a file by dragging it there. | exact |
| Hide "Learn about this picture" on the desktop | By hand | low | 11 | Hides the icon and keeps the Spotlight background. |  | exact |
| Stop "Search the Store" for unknown files | Recommended | low | 10 and 11 | When Windows does not know a kind of file, it shows your programs and no offer from the Store. |  | exact |
| Stop daily pictures on the lock screen | Maximum | medium | 10 and 11 | The lock screen keeps one picture and loads nothing from Microsoft. | The new picture each day. | exact |

## Telemetry and tracking

What Windows tells Microsoft, and apps tell each other.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Limit diagnostic data | Light | low | 10 and 11 | Sets it to the lowest level this edition allows. Home and Pro still send what Microsoft calls required data. |  | exact |
| Turn off the service that sends diagnostic data | Light | low | 10 and 11 | "Connected User Experiences and Telemetry" no longer runs, so it collects and sends nothing. |  | exact |
| Stop tasks that collect usage data | Recommended | low | 10 and 11 | Switches off the compatibility appraiser and the customer experience program. They also cause sudden disk and processor load. | The page Windows Update may no longer say in advance whether this PC is ready for the next large version. Updates still arrive. | exact |
| Turn off the advertising ID | Light | low | 10 and 11 | Apps no longer get a number that follows you from one to the next. |  | exact |
| Turn off tailored experiences | Light | low | 10 and 11 | Diagnostic data is not used for offers. |  | exact |
| Stop feedback questions | Light | low | 10 and 11 | Windows stops asking how likely you are to recommend it. |  | exact |
| Stop collecting typing and handwriting | Recommended | low | 10 and 11 | What you type and write is not collected to improve recognition. | Suggestions learn less from you. | exact |
| Turn off online speech recognition | Strong | medium | 10 and 11 | Your voice is not sent to Microsoft. Voice access works without it. | Dictation with Win + H, and new models for speech recognition. | exact |
| Turn off activity history | Recommended | low | 10 and 11 | Windows no longer records or sends which files and pages you opened. | On Windows 10, the timeline under Win + Tab shows nothing from before. | exact |
| Stop tracking of app starts | Recommended | low | 10 and 11 | Windows stops tracking app starts. | "Most used" in the Windows Start menu, and the list of commands you have typed into Win + R. | exact |
| Hide your languages from websites | Light | low | 10 and 11 | Websites do not see which languages you have installed. |  | exact |
| Stop sending error reports | Recommended | low | 10 and 11 | Crash reports are not sent. | Microsoft is not told about crashes on this PC, and Windows keeps fewer notes about them. | exact |
| Stop the list of your apps for Microsoft | Light | low | 10 and 11 | Windows no longer compiles a list of your programs for Microsoft. |  | exact |
| Ask before Defender uploads a file | By hand | high | 10 and 11 | Defender asks before it uploads a suspicious file. Protection stays on. | 🔴 Defender protects you less well: it cannot check an unknown file in time. | exact |
| Turn off location | Strong | medium | 10 and 11 | Apps and Windows cannot ask where you are. | Weather, maps, automatic time zone and Find my device no longer know your location. Some programs cannot show the names of Wi-Fi networks without it. | exact |
| Stop Store apps in the background | Strong | medium | 10 and 11 | Apps from the Store only work while they are open. | Notifications from closed apps: mail, chats, alarms. The Windows search can miss things too. | exact |
| Turn off Find my device | Maximum | medium | 10 and 11 | Windows no longer sends the location of this PC to your Microsoft account. | Finding a lost laptop. | exact |
| Stop reports of the Malicious Software Removal Tool | Recommended | low | 10 and 11 | The tool still cleans. It no longer tells Microsoft what it found. |  | exact |
| Limit diagnostic data further | Light | low | 10 and 11 | Leaves the name of this PC out of diagnostic data, and stops the download of new telemetry settings. |  | exact |
| Stop tasks that count what you use | Light | low | 10 and 11 | Windows no longer counts in the background which of its features you use, how much energy that takes, and what this PC is made of. |  | exact |
| Turn off tips and ratings in help and settings | Light | low | 10 and 11 | The Settings app loads no tips from Microsoft, and help does not report what you read. |  | exact |
| Stop fonts from the internet | Recommended | low | 10 and 11 | Windows no longer asks a server for fonts it does not have. | Text in a font you have not installed shows in another one. | exact |
| Block apps sent to this PC from elsewhere | Recommended | low | 10 and 11 | Nobody can start an installation on this PC from the Store's website or another device. | Installing an app here from the website of the Store. | exact |
| Turn off repairs that Microsoft suggests | Strong | medium | 10 and 11 | Windows no longer looks in the background for problems that Microsoft knows, and does not report them. | Windows does not repair known problems by itself. You can still start the troubleshooters. | exact |
| Stop the check of your programs before large updates | Strong | medium | 10 and 11 | The service that makes a list of your programs and devices for Microsoft stays off. | Windows warns you no longer before a large update that a program will not work with it. | exact |
| Remove Windows Ink Workspace | Strong | medium | 10 and 11 | The panel for the pen goes, and with it its suggested apps. The pen itself keeps working. | The button for the pen on the taskbar. | exact |
| Stop the backup of your apps and settings to Microsoft | Strong | medium | 11 from 22H2 | Windows no longer keeps a list of your apps and settings in your Microsoft account. | A new PC does not offer you the apps and settings of this one. | exact |
| Stop family safety in the background | Maximum | medium | 10 and 11 | The tasks that report to the family of a Microsoft account stay off. | Parental controls on this PC. | exact |
| Stop listening for a wake word | Recommended | low | 10 and 11 | No app listens to your microphone while it waits for its name. | Starting an assistant by voice, such as "Hey Copilot". | exact |
| Hide your name and other apps from Store apps | Strong | medium | 10 and 11 | Store apps cannot ask for your name and picture, or look at which other apps run. | Your name in a few Store apps. | exact |
| Turn off the camera on the lock screen | Strong | medium | 10 and 11 | Nobody can start the camera before signing in. | Taking pictures without signing in. | exact |
| Keep the clipboard on this PC | Strong | medium | 10 and 11 | What you copy stays on this PC. The history on Win + V keeps working. | Copying on one PC and pasting on another, or on your phone. | exact |
| Stop copying settings to your Microsoft account | Maximum | medium | 10 and 11 | Windows no longer copies your theme, Wi-Fi passwords and settings to your account. | The same settings on your other PCs and on a new one. | exact |
| Stop looking for your other devices | Maximum | medium | 10 and 11 | Windows does not look for your phone and other PCs. | Phone Link, sharing with nearby PCs, and opening a page from your phone. | exact |
| Hide recent files in Start and in app menus | Maximum | medium | 10 and 11 | Windows no longer lists what you opened last. | The recent files in the right-click menu of a program. | exact |
| Hide notifications on the lock screen | By hand | medium | 10 and 11 | Nobody can read your messages on a locked PC. | Seeing a notification without signing in. | exact |
| Turn off clipboard history | By hand | medium | 10 and 11 | Windows remembers only the last thing you copied. | Win + V. | exact |
| Turn off the old way of finding devices by name | By hand | medium | 10 and 11 | Your PC no longer asks everybody in the network for a name. Others can use that question to fool it. | Finding very old devices by name. Their address still works. | exact |

## AI

Copilot, Recall and the AI in small tools.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove Copilot | Recommended | medium | 10 and 11 | Removes the Copilot app and its button. What the Copilot key does is chosen in the settings of Windows, under Personalization, Text input. | Copilot. The Store has it. | from Windows or the Store |
| Turn off Recall | Recommended | medium | 11 from 24H2 | Windows takes and stores no pictures of your screen. | Recall, on PCs that have it. The pictures it has saved are gone for good. | exact |
| Turn off Click to Do | Recommended | low | 11 from 24H2 | No AI actions on what is on your screen. |  | exact |
| Turn off AI in the Settings app | Recommended | low | 11 from 24H2 | Settings search works as before, without an AI agent. |  | exact |
| Stop the AI service at startup | Recommended | low | 11 from 24H2 | Starts only when a program asks for it. |  | exact |
| Turn off AI in Paint | Recommended | low | 11 from 22H2 | No Cocreator, image generation or generative fill. | These parts of Paint. | exact |
| Turn off AI in Notepad | Recommended | low | 11 from 22H2 | No Rewrite or Summarise. | These parts of Notepad. | exact |
| Turn off AI agents | Recommended | low | 11 from 24H2 | No AI agent can connect to your files and programs through Windows. |  | exact |
| Stop apps from using the AI of Windows | Recommended | low | 11 from 24H2 | Store apps cannot use the AI models that come with Windows. | AI functions of a few Store apps. | exact |

## Preinstalled apps

Undo restores an app if Windows still has a copy, otherwise you get it from the Store. If the Store has it no longer, that is said here. An app is removed for every account of this PC. Levels leave out what you have opened in the last half year, as far as Windows has noted it, and what may hold something that is saved nowhere else.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove Bing news, weather, sports, money | Recommended | medium | 10 and 11 | Removes the Bing apps. | The Weather app. Any browser can show the weather. | from Windows or the Store |
| Remove sponsored games and apps | Recommended | medium | 10 and 11 | Candy Crush, FarmVille, Solitaire and other apps that came with the PC without being asked for. | What you have reached in these games, and drawings and pictures that are saved only in these apps, are gone for good. | from Windows or the Store |
| Remove TikTok, Instagram, Facebook and LinkedIn | Recommended | medium | 10 and 11 | Removes the apps from the Store. The websites work as before. | Being signed in there. | from Windows or the Store |
| Remove Netflix, Prime Video, Disney+ and others | Recommended | medium | 10 and 11 | Removes the apps for films and radio that came with the PC. The websites work as before. | Films you have downloaded in these apps. | from Windows or the Store |
| Remove the Microsoft 365 promo app | Recommended | medium | 10 and 11 | The "Microsoft 365 Copilot" app that opens the website. Installed Office programs stay. |  | from Windows or the Store |
| Remove Clipchamp | Recommended | medium | 10 and 11 | Microsoft's video editor. | Videos you have not finished there are gone for good. | from Windows or the Store |
| Remove Teams | Recommended | medium | 10 and 11 | Both versions that came with Windows. | Teams. Lock this if you need it for work or school. | from Windows or the Store |
| Remove the new Outlook and the old Mail | Maximum | medium | 10 and 11 | Removes both mail apps, and keeps Windows 10 from installing the new Outlook again. Classic Outlook of Office stays. | Mail and Calendar in these apps. Mail & Calendar cannot come back, because the Store has it no longer. Mail that is not on a server any more (POP accounts) is gone for good. | not all of it |
| Remove widgets | Recommended | medium | 11 | Removes the news and weather board with its background processes, also for new accounts. | The Widgets board. | from Windows or the Store |
| Remove Tips and Feedback Hub | Recommended | medium | 10 and 11 | Two apps that mostly link to websites. | These apps. Microsoft no longer adds to Tips. | from Windows or the Store |
| Remove Get Help | Maximum | medium | 10 and 11 | Microsoft's support app. | The troubleshooters of the Settings app, which open in it. | from Windows or the Store |
| Remove small Microsoft apps | Recommended | medium | 10 and 11 | PC Manager, Power BI and the help for games in Edge. | These apps. | from Windows or the Store |
| Remove Maps | Strong | medium | 10 and 11 | The Maps app, its service and its downloads. | Maps. It cannot come back, because the Store has it no longer. | not all of it |
| Remove apps that Microsoft has given up | Strong | medium | 10 and 11 | 3D Viewer, Paint 3D, Print 3D, 3D Builder, Mixed Reality, Skype, Cortana, Messaging, Dev Home, OneNote for Windows 10 and others. They get no updates any more. | These apps. They cannot come back, because the Store has them no longer. Notes in OneNote for Windows 10 that are not synced, and projects that are saved only in Paint 3D, are gone for good. | not all of it |
| Remove Movies & TV | Maximum | medium | 10 and 11 | Removes the old player for videos from the Store. | On Windows 10 videos open in it. Windows asks once for another program, and the viewer of Hyper-Suite is on that list. | from Windows or the Store |
| Remove Power Automate | Recommended | medium | 10 and 11 | A tool that repeats clicks and steps for you. | Steps you have recorded and not synced are gone for good. | from Windows or the Store |
| Remove Family Safety and Quick Assist | Strong | medium | 10 and 11 | Family Safety and remote help. | Parental controls and remote help with these apps. | from Windows or the Store |
| Remove To Do, Sticky Notes and Journal | Maximum | medium | 10 and 11 | Removes the three apps. | Notes that are saved only in these apps are gone for good. | from Windows or the Store |
| Remove Sound Recorder and Alarms | Maximum | medium | 10 and 11 | Removes both. | Recordings and alarms that are saved only in these apps are gone for good. | from Windows or the Store |
| Remove Phone Link | Maximum | medium | 10 and 11 | Removes the app and its background process. | Messages and calls of your phone on this PC. | from Windows or the Store |
| Remove Camera | Bare | medium | 10 and 11 | Removes the app. Other programs can still use the camera. | The app for taking pictures. | from Windows or the Store |
| Remove Media Player | Bare | medium | 10 and 11 | Removes the new player. The old Windows Media Player stays. | The program that music and videos open in. Windows asks once for another one, and the viewer of Hyper-Suite is on that list. | from Windows or the Store |
| Stop OneDrive from starting with Windows | Recommended | low | 10 and 11 | Turns the startup of OneDrive off, as the switch in Task Manager does, and ends it. The program and your files stay. | Syncing, until you open OneDrive yourself. | exact |
| Remove OneDrive | By hand | high | 10 and 11 | Runs OneDrive's own uninstaller. Files that are on this PC stay. | 🔴 Files that are only in the cloud vanish from this PC, and nothing backs up your folders any more. | from Windows or the Store |
| Remove Paint | Bare | medium | 10 and 11 | Removes the app. | Paint and its edits in Snipping Tool. | from Windows or the Store |
| Remove Snipping Tool | Bare | medium | 10 and 11 | Removes the app. On Win + Shift + S the tool of Hyper-Suite takes over, which also copies and saves the picture. | The Snipping Tool with its editor and recorder. While the desktop of Hyper-Suite is off, Win + Shift + S only copies. | from Windows or the Store |
| Remove Photos | Bare | medium | 10 and 11 | Removes the app. | The viewer that pictures open in. Windows asks once for another one, and the viewer of Hyper-Suite is on that list. Albums and video projects that are saved only in this app are gone for good. | from Windows or the Store |
| Remove Calculator | Bare | medium | 10 and 11 | Removes the app. | The calculator, also on the key for it. | from Windows or the Store |
| Remove Notepad of Windows | Bare | medium | 10 and 11 | Removes the app. | The editor that text files open in, unless you have set another one. Texts in its tabs that you have not saved are gone for good. | from Windows or the Store |
| Remove Whiteboard | Maximum | medium | 10 and 11 | Removes the app. | Boards that are saved only in this app are gone for good. | from Windows or the Store |
| Remove the Remote Desktop and Windows 365 apps | Maximum | medium | 10 and 11 | Removes both apps. The old Remote Desktop program stays. | The newer apps for connecting to other PCs. The Remote Desktop app cannot come back, because the Store has "Windows App" in its place. | not all of it |
| Remove Spotify from the Store | By hand | medium | 10 and 11 | Removes the version that often comes with a PC. One from Spotify's website stays. |  | from Windows or the Store |
| Remove WhatsApp | By hand | medium | 10 and 11 | Removes the app. | Messages on this PC. Your phone keeps them. | from Windows or the Store |
| Remove Windows Terminal | Bare | high | 10 and 11 | Removes the app. Commands open in the old window again. | The terminal with its tabs. Its settings and profiles are gone for good. 🔴 Shortcuts and tools that expect the terminal can fail to open. | from Windows or the Store |
| Remove Xbox sign-in | By hand | high | 10 and 11 | Removes the two parts that sign games in to Xbox. | 🔴 Minecraft, Forza, Sea of Thieves and other games no longer start or save. | from Windows or the Store |
| Remove Microsoft Store | By hand | high | 10 and 11 | Removes the Store. | 🔴 You cannot install or update Store apps, and Windows cannot repair its own. Undo asks Windows to download the Store again. | from Windows or the Store |
| Remove Microsoft Edge | Bare | high | 10 and 11 | Runs Edge's own uninstaller, also where Windows does not offer it. The part that other programs show web pages with stays. | 🔴 Bookmarks and passwords that are not synced are gone. Some programs, help pages and widgets open only in Edge. | from Windows or the Store |

## Apps from the maker of your PC

Only what is installed here shows up.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove the apps of HP | By hand | medium | 10 and 11 | Removes the Store apps of HP. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of Dell | By hand | medium | 10 and 11 | Removes the Store apps of Dell. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of Lenovo | By hand | medium | 10 and 11 | Removes the Store apps of Lenovo. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of ASUS | By hand | medium | 10 and 11 | Removes the Store apps of ASUS. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of Acer | By hand | medium | 10 and 11 | Removes the Store apps of Acer. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of MSI | By hand | medium | 10 and 11 | Removes the Store apps of MSI. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |
| Remove the apps of Samsung | By hand | medium | 10 and 11 | Removes the Store apps of Samsung. Drivers stay. | Support, warranty and special keys or lights that these apps look after. Notes and drawings that are not synced are gone for good. | from Windows or the Store |
| Remove the apps of LG | By hand | medium | 10 and 11 | Removes the Store apps of LG. Drivers stay. | Support, warranty and special keys or lights that these apps look after. | from Windows or the Store |

## Search, Start and taskbar

How the search, the Start menu and the taskbar of Windows behave.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove web results from search | Recommended | low | 10 and 11 | Search finds what is on this PC and does not send every letter to Bing. | Answers from the web in Windows search, and the last searches in File Explorer. | exact |
| Remove pictures and events from search | Light | low | 10 and 11 | A plain search window without daily pictures. |  | exact |
| Stop searching your Microsoft account | Recommended | low | 10 and 11 | Search stays on this PC. | OneDrive and Outlook results in Windows search. | exact |
| Hide Chat, Meet Now, People and Cortana on the taskbar | Recommended | low | 10 and 11 | Takes these buttons of Microsoft off the taskbar. Which of them you have depends on your Windows. |  | exact |
| Hide News and interests on the taskbar | Recommended | low | 10 | Takes the weather and its board of news off the taskbar of Windows 10. | The weather on the taskbar. | exact |
| Hide Task View on the taskbar | By hand | low | 10 and 11 | Hides the button. Win + Tab still works. |  | exact |
| Add "End task" to the taskbar | Light | low | 11 from 23H2 | Adds End task to the right-click menu of the Windows taskbar, for programs that hang. |  | exact |
| Search on the Windows taskbar | By hand | low | 10 and 11 | What stands beside the Start button. One of: Hidden, Icon, Icon and text, Box. |  | exact |
| Stop suggested actions when you copy something | Recommended | low | 11 from 22H2 | No bar with suggestions after you copy a phone number or a date. |  | exact |
| Show seconds in the taskbar clock | By hand | low | 10 and 11 | Shows seconds in the clock of the Windows taskbar. |  | exact |
| Open the last window with one click | By hand | low | 10 and 11 | Clicking an app on the Windows taskbar opens the window you used last, without the little pictures first. |  | exact |
| Move the Windows taskbar to the left | By hand | low | 11 | The Start button moves to the corner, as in Windows 10. |  | exact |
| Windows of one app on the taskbar | By hand | low | 10 and 11 | Whether they share a button. Only on their own do they have names. One of: One button, When full, On their own. |  | exact |
| The same on other screens | By hand | low | 10 and 11 | For the taskbars of a second and third screen. One of: One button, When full, On their own. |  | exact |
| Apps on several taskbars | By hand | low | 10 and 11 | On which screens the button of an app stands. One of: All, Main and its own, Only its own. |  | exact |
| Hide "Recommended" in the Windows Start menu | Maximum | medium | 11 from 22H2 | Leaves only pinned apps and the list of all apps. | New apps and recent files there. | exact |
| Empty the pinned apps in the Windows Start menu | By hand | medium | 11 from 22H2 | Empties the place for pinned apps. Undo restores exactly those that were there. | Your arrangement there, until you undo it. | exact |
| All apps in the Windows Start menu | By hand | high | 11 from 24H2 | How the long list looks. One of: Categories, Grid, List, Hidden. | 🔴 Hidden: Without this list you only reach pinned apps and the search in the Windows Start menu. | exact |
| Hide your name in the Windows Start menu | Maximum | medium | 11 from 24H2 | Hides your name and picture there. | Your name and the way to your account settings there. | exact |

## Windows side by side

Snapping windows and switching between them.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Turn off window snapping | By hand | high | 10 and 11 | Windows stay where you drop them. | 🔴 Win and the arrow keys do nothing any more, and dragging to an edge neither. | exact |
| Hide suggestions beside a snapped window | By hand | low | 10 and 11 | Windows no longer asks what should go on the other half. |  | exact |
| Turn off snap layouts | By hand | low | 11 | No layouts at the top of the screen and on the maximise button. |  | exact |
| Browser tabs in Alt + Tab | By hand | low | 10 and 11 | How many of the last tabs stand between the windows. One of: None, 3, 5, 20. |  | exact |

## File Explorer

Less clutter around your files.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Show file extensions | Light | low | 10 and 11 | photo.jpg.exe no longer looks like a photo. |  | exact |
| Show the full right-click menu | Strong | medium | 11 | No "Show more options". | The short menu of Windows 11. | exact |
| Hide Gallery | Strong | medium | 11 from 22H2 | Removes Gallery from the sidebar. | The quick way to all your pictures. | exact |
| File Explorer opens | By hand | low | 10 and 11 | The first folder of a new window. One of: This PC, Home, Downloads, OneDrive. |  | exact |
| Hide Home in the sidebar | By hand | low | 11 from 22H2 | Removes Home from the sidebar. |  | exact |
| Hide OneDrive in the sidebar | By hand | low | 10 and 11 | Removes OneDrive from the sidebar. Syncing goes on. |  | exact |
| Stop listing USB drives twice | By hand | low | 10 and 11 | They stay under "This PC" and no longer stand in the sidebar a second time. |  | exact |
| Show your folders under "This PC" | By hand | low | 11 | Desktop, Documents, Downloads, Music, Pictures and Videos stand there again, as in Windows 10. |  | exact |
| Drive letters | By hand | low | 10 and 11 | Where C: stands beside the name of a drive. One of: After, Before, Before, network only, Hidden. |  | exact |
| Hide recent files and folders | Maximum | medium | 10 and 11 | File Explorer no longer lists what you opened recently. | Quick access to recent files. | exact |
| Show hidden files | By hand | low | 10 and 11 | For people who want to see everything. |  | exact |
| Stop preloading File Explorer | Maximum | medium | 11 from 24H2 | Saves memory. | The first folder opens slightly slower. | exact |
| Turn off AutoPlay | Strong | medium | 10 and 11 | Windows does nothing by itself when you plug in a stick, a phone or a card. | The question what to do with it. | exact |
| Stop guessing what a folder holds | By hand | medium | 10 and 11 | All folders open in the same view. Folders with many files open faster. | Large pictures by themselves in folders with photos. | exact |
| Use less space between files | By hand | low | 11 | File Explorer shows more files at once. |  | exact |
| Hide the boxes for choosing files | By hand | low | 10 and 11 | Takes the tick boxes beside files away. |  | exact |

## Browsers

Offers, AI and background work. Passwords, bookmarks and extensions are not touched. These are policies, so a browser then says that it is managed by your organization. That only means these changes.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Keep the secure DNS of Edge as it is | By hand | low | 10 and 11 | Edge switches secure DNS off as soon as one of the changes below is made. This writes down the mode and the server you have now, so it stays on. It comes along by itself. |  | exact |
| Stop Edge in the background | Recommended | low | 10 and 11 | Edge does not start with Windows or keep running after you close it. | Pages and extensions of Edge that work without a window, and its search bar on the desktop. | exact |
| Let unused tabs of Edge sleep | Strong | medium | 10 and 11 | A tab you have not looked at for five minutes gives its memory and processor time back. Edge ignores most of this while you are signed in to it with a Microsoft account. | Such a tab needs a moment when you go back to it. | exact |
| Remove ads and shopping from Edge | Recommended | low | 10 and 11 | No shopping offers, rewards or news, no "make Edge your default", and no question to take over data from Chrome. Edge ignores most of this while you are signed in to it with a Microsoft account. | The news on the new tab page, and coupons. | exact |
| Stop usage data of Edge | Recommended | low | 10 and 11 | Edge sends no diagnostic data, does not personalise ads, and takes part in no experiments. |  | exact |
| Turn off Copilot in Edge | Recommended | low | 10 and 11 | No sidebar, and no Copilot on the new tab page and in the address bar. Edge ignores most of this while you are signed in to it with a Microsoft account. | Copilot and the sidebar in Edge. | exact |
| Stop sending what you type in Edge | Strong | medium | 10 and 11 | The words you write on websites no longer go to Microsoft for predictions and spelling. The dictionary on this PC checks them. Edge ignores most of this while you are signed in to it with a Microsoft account. | Suggestions for the rest of a sentence, and the grammar check. | exact |
| Remove extras from Edge | Maximum | medium | 10 and 11 | No menu when you select text, no search in pictures, no Drop, no surf game. Edge ignores most of this while you are signed in to it with a Microsoft account. | These parts of Edge. | exact |
| Keep the secure DNS of Chrome as it is | By hand | low | 10 and 11 | Chrome switches secure DNS off as soon as one of the changes below is made. This writes down the mode and the server you have now, so it stays on. It comes along by itself. |  | exact |
| Stop Chrome in the background | Recommended | low | 10 and 11 | Chrome does not start with Windows or keep running after you close it. | Apps and extensions of Chrome that work without a window. | exact |
| Let unused tabs of Chrome sleep | Strong | medium | 10 and 11 | Tabs you have not looked at for a while give their memory back. | Such a tab loads again when you go back to it. | exact |
| Remove offers and questions from Chrome | Recommended | low | 10 and 11 | No shopping offers, no surveys, no adverts for other parts of Chrome, no "make Chrome your default". | The cards on the new tab page, and alerts about prices. | exact |
| Limit what Chrome tells Google | Recommended | low | 10 and 11 | The addresses you visit and the words you write are not sent to make Chrome better. The usage statistics can only be switched off in Chrome itself, under "You and Google", because Chrome ignores the policy for them on private PCs. | The spelling check of Google. The dictionary on this PC checks your words. | exact |
| Turn off AI in Chrome | Recommended | low | 10 and 11 | No Gemini, and no AI model of several gigabytes on your disk. | Gemini and the help with writing in Chrome. | exact |
| Stop Brave in the background | Recommended | low | 10 and 11 | Brave does not start with Windows or keep running after you close it. | Apps and extensions of Brave that work without a window. | exact |
| Let unused tabs of Brave sleep | Strong | medium | 10 and 11 | Tabs you have not looked at for a while give their memory back. | Such a tab loads again when you go back to it. | exact |
| Stop usage data of Brave | Recommended | low | 10 and 11 | No daily ping, no product statistics, and no taking part in Web Discovery. Crash reports can only be switched off in Brave itself, because it ignores the policy for them on private PCs. |  | exact |
| Remove Rewards, News, VPN and Talk from Brave | Strong | medium | 10 and 11 | The offers of Brave go, and with Rewards also its own adverts: the sponsored pictures on the new tab page and the ones that pop up. Shields and the ad blocker stay. | These parts of Brave. The VPN also when you pay for it. | exact |
| Turn off AI in Brave | Recommended | low | 10 and 11 | No Leo, and no AI models on your disk. | The assistant Leo. | exact |
| Turn off the wallet of Brave | Maximum | medium | 10 and 11 | No wallet for crypto, and websites can no longer ask for one. | The wallet. What is in it stays there, and you see it again when you undo this. | exact |
| Remove small extras from Brave | Maximum | medium | 10 and 11 | No reader view for whole sites, no offers of archive.org, no addresses for forwarding mail. | Speedreader, the Wayback Machine and Email Aliases. | exact |
| Turn off Tor in Brave | By hand | medium | 10 and 11 | Takes Tor and its files out of Brave. | Private windows with Tor. | exact |
| Keep the secure DNS of Firefox as it is | By hand | low | 10 and 11 | Where Mozilla has switched secure DNS on, Firefox turns it off again as soon as one of the changes below is made. This keeps it on. It comes along by itself. |  | exact |
| Stop usage data of Firefox | Recommended | low | 10 and 11 | Firefox sends no usage data, runs no studies, and stops asking to be your standard browser. |  | exact |
| Remove adverts and tips from Firefox | Recommended | low | 10 and 11 | No sponsored sites and stories on the new tab page, no sponsored suggestions while you type, no recommended extensions and features. |  | exact |
| Remove stories from the new tab page of Firefox | Strong | medium | 10 and 11 | The new tab page shows your own sites and nothing to read. | The recommended stories. | exact |
| Turn off AI in Firefox | Recommended | low | 10 and 11 | No chatbot in the sidebar, no summaries of links, no groups of tabs by AI. Translating pages works on this PC and stays. | These parts of Firefox. | exact |
| Stop Firefox in the background | Strong | medium | 10 and 11 | Firefox does not start with Windows, and no task looks for updates while it is closed. | Firefox only updates itself while it is open. | exact |
| Remove extras from Firefox | Maximum | medium | 10 and 11 | No VPN offer of Mozilla, no search in pictures. | These parts of Firefox. | exact |

## Programs

Usage data and extras of other programs you have.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Stop usage data of Office | Recommended | low | 10 and 11 | Word, Excel and the others send no diagnostic data. What the online parts of Office need is sent all the same. Microsoft documents this for business versions. |  | exact |
| Stop the move to the new Outlook | Recommended | low | 10 and 11 | The Outlook you know stays, and does not switch over by itself. |  | exact |
| Stop usage data of developer tools | Recommended | low | 10 and 11 | Visual Studio, PowerShell and .NET send no usage data. |  | exact |
| Stop usage data of the NVIDIA driver | Recommended | low | 10 and 11 | Takes back your consent and stops the service that sends it, on older drivers. |  | exact |

## Games

Nothing here touches the games themselves.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Turn off recording with Game Bar | Strong | medium | 10 and 11 | Game Bar no longer gets ready to record each game that starts. Recording with other programs works as before. | Every recording with Game Bar, also those you start yourself. | exact |
| Remove Game Bar | Strong | medium | 10 and 11 | Removes the overlay on Win + G, and the message that asks for it when a game starts. | The overlay, and taking screenshots and recordings with it. Those you have stay. | from Windows or the Store |
| Remove the Xbox app | Maximum | medium | 10 and 11 | Removes the app. You can still sign in to games. | Game Pass on this PC. | from Windows or the Store |
| Stop syncing Xbox saves in the background | Strong | low | 10 and 11 | The task no longer runs. Games that save with Xbox still do it themselves. |  | exact |
| Remove Gaming Services | Bare | high | 10 and 11 | The package behind Game Pass, and the two input services it installs. All of them start with Windows, also without a single Xbox game. The input services stay, but start only when something asks for them. | 🔴 Game Pass and games from the Xbox app no longer start. A few new games may not see a controller. The Store has the package under "Gaming Services". | from Windows or the Store |
| Turn Game Mode on again | Recommended | low | 10 and 11 | It is switched off on this PC, and this switches it on again. While you play, Windows installs no drivers and does not ask for a restart. |  | exact |
| Show games in a window the newer way | By hand | low | 11 | Older games (DirectX 10 and 11) in a window or without a border show their pictures in the newer way of Windows. They answer faster, and screens with a variable rate can follow them. |  | exact |
| Turn on hardware-accelerated GPU scheduling | By hand | low | 10 and 11 | "Hardware-accelerated GPU scheduling". It takes a little work off the processor, and DLSS needs it for generated frames. Some games gain from it, some lose, so compare. Old cards ignore it. |  | exact |
| Turn off the Virtual Machine Platform | By hand | medium | 10 and 11 | A layer below Windows for virtual PCs. Microsoft names it, next to memory integrity, as something that can cost frames in games. | Linux (WSL), Docker, Windows Sandbox and Android emulators that use it no longer start. | exact |
| Turn off mouse acceleration | By hand | low | 10 and 11 | Turns it off, so the pointer moves exactly as far as your hand. Many players want this. |  | exact |
| Turn off memory integrity | By hand | high | 10 and 11 | Takes away a shield around the core of Windows. Microsoft names it as a way to get more frames in games. | 🔴 A bad driver can take over the whole PC. Some games with anti-cheat and some work PCs ask for this shield and refuse to start without it. | exact |

## Background services

"Manual" means that Windows starts a service only when something needs it.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Turn off the remote registry | Light | low | 10 and 11 | Nobody can change your registry over the network. Windows has it switched off already, unless a program has changed that. |  | exact |
| Stop sharing media on the network | Strong | medium | 10 and 11 | The old Media Player does not offer your library to other devices. | Playing your music and films from this PC on other devices. | exact |
| Stop tracking moved files | Strong | medium | 10 and 11 | Lets a shortcut find a file again after it was moved. Starts only when something asks for it. | A shortcut may no longer find a file you have moved. | exact |
| Stop the compatibility assistant | Strong | medium | 10 and 11 | Watches old programs and suggests fixes. | The prompt that asks whether an old program was installed correctly. | exact |
| Put services into fewer processes | Strong | medium | 10 and 11 | Windows gives every service a process of its own. This puts them together again, which saves 30 to 60 processes. The services stay the same. | If one service crashes, others in the same process stop with it. Services are less well shielded from each other. | exact |
| Stop counting data per app | Maximum | medium | 10 and 11 | Windows no longer counts how much each app sends and receives. | The page "Data usage" in the settings, and data limits. | exact |
| Stop looking for devices on the network | Maximum | medium | 10 and 11 | No search for TVs, media servers and similar devices in the background. | Casting to a TV from Windows, and routers that open ports for games by UPnP. | exact |
| Turn off Intel's helper services | By hand | medium | 10 and 11 | Three small programs that come with Intel's drivers. The drivers work without them. | Messages from Intel's storage and management tools, also the one about a failing drive in a RAID. | exact |
| Turn off printing | Bare | high | 10 and 11 | Stops the print service, which several attacks have used. | 🔴 You cannot print any more, not even to a PDF file. | exact |
| Turn off the search index | Bare | high | 10 and 11 | No indexing in the background. | 🔴 The Windows search gets slow and misses files. Outlook no longer finds old mail. | exact |
| Stop preloading apps (SysMain) | By hand | medium | 10 and 11 | Helps PCs with a hard disk. With an SSD it changes little either way. | Apps you use often may open a moment later. Windows compresses its memory with the help of this service, and with 8 GB or less it needs that. | exact |
| Turn off Remote Desktop to this PC | By hand | high | 10 and 11 | Nobody can sign in to this PC over the network, even with your password. | 🔴 If you control this PC from elsewhere, you lock yourself out. Connecting from here to others still works. | exact |
| Turn off services that start again by themselves | Bare | medium | 10 and 11 | "Only when needed" is not enough for these: Windows finds a need at almost every start. They are switched off for good: the compatibility assistant, calls, payment by NFC, links to moved files and the AI service. | Calls on the PC, also through Phone Link, paying by NFC, and AI functions of Windows and its apps. | exact |
| Turn off shared folders in the network | Bare | high | 10 and 11 | The two services for folders and drives of other PCs, and for sharing your own. | 🔴 Network drives, a NAS and shared folders no longer open, and nobody reaches yours. Programs that keep their files there stop working. | exact |
| Turn off VPN and dial-up of Windows | Bare | high | 10 and 11 | The services for VPN connections made in the Windows settings, and for internet through a modem with a user name. VPN programs with a driver of their own, such as Mullvad, do not need them. | 🔴 Such connections no longer work, and neither do VPN programs that use the VPN of Windows. A PC that goes online that way loses its internet. | exact |
| Turn off the service of the clipboard history | Bare | medium | 10 and 11 | Copy and paste work without it. | Win + V, and pasting what you copied on another device. | exact |
| Turn off MIDI | Bare | medium | 11 from 24H2 | For keyboards and other instruments that are connected to the PC. | Such instruments, and music programs that use them. | exact |

## Windows Update

Updates stay on. Nothing here stops them.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Stop restarts for updates during the day | Strong | medium | 10 and 11 | Windows does not restart by itself between 8 in the morning and 2 at night. | Your own active hours do not count while this is on. | exact |
| Show a note before Windows restarts for an update | Recommended | low | 10 and 11 | Windows tells you when an update needs a restart. |  | exact |
| Stop sending updates to other PCs | Light | low | 10 and 11 | Your connection is not used to pass updates on to strangers. |  | exact |
| Stop early access to new features | By hand | low | 10 and 11 | Switches off "Get the latest updates as soon as they are available". Security updates still arrive right away. |  | exact |
| Stop drivers from Windows Update | By hand | medium | 10 and 11 | Windows does not replace drivers you installed yourself. | New devices may need a driver from the website of their maker. | exact |
| Block software pushed by hardware makers | Recommended | low | 10 and 11 | Plugging in a mouse no longer brings along the program of its maker. Drivers are installed as before. |  | exact |

## Speed and system

Only what can be measured. No "network boosters" or magic numbers.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove the startup delay for apps | Light | low | 10 and 11 | Startup apps open right after you sign in. |  | exact |
| Turn off hibernation | Strong | medium | 10 and 11 | Frees several gigabytes on the system drive. | Hibernating and fast startup. Sleep stays. | exact |
| Turn off fast startup | By hand | medium | 10 and 11 | Shutting down really shuts down. Helps when devices or a second system misbehave. | Starting takes a few seconds longer. | exact |
| Stop the Sticky Keys question after five times Shift | By hand | low | 10 and 11 | The prompt no longer interrupts games. Sticky Keys that are switched on stay on, and you still find them in the settings. |  | exact |
| Turn off transparency effects | Bare | medium | 10 and 11 | The Desktop Window Manager of Windows has less to draw. | The see-through look. Menus and the taskbar get plain colours. | exact |
| Block software hidden in the firmware | Strong | medium | 10 and 11 | Some makers build programs into the firmware that install themselves in every new Windows. This stops them. Drivers are not affected. | A maker's anti-theft software on some business laptops. | exact |
| Allow long file paths | By hand | low | 10 and 11 | Programs may use paths longer than 260 characters. |  | exact |
| Num Lock at sign-in | By hand | low | 10 and 11 | For the number keys on the right. One of: On, Off. |  | exact |
| Turn off animations of Windows | By hand | low | 10 and 11 | Windows opens and closes everything at once. |  | exact |
| Turn off all notifications | By hand | high | 10 and 11 | Nothing pops up any more. | 🔴 You miss every notification: alarms, mail, chats, and warnings of Windows Security. | exact |
| Skip the lock screen | By hand | medium | 10 and 11 | The PC starts with the password at once. | The picture before it. The password stays. | exact |
| Hide the home page of the Settings app | By hand | low | 11 from 23H2 | Settings opens with "System". |  | exact |
| Turn off Storage Sense | Maximum | medium | 10 and 11 | Windows no longer cleans up on its own. | The cleaning. "Clean up" here does it when you ask for it. | exact |
| Stop automatic encryption of the drive | By hand | high | 10 and 11 | Windows does not encrypt the drive on its own. One that is encrypted already stays as it is. | 🔴 Somebody who steals the PC can read everything on it, if the drive is not encrypted yet. | exact |
| Turn off the network while the PC sleeps | By hand | medium | 10 and 11 | Saves battery on laptops that stay online in sleep. | Mail, messages and updates during sleep. | exact |
| Turn off Remote Assistance | Strong | medium | 10 and 11 | Nobody can be invited to look at your screen through the old tool of Windows. Quick Assist is another one. | Help through Remote Assistance. | exact |
| Stop turning music down during calls | By hand | low | 10 and 11 | Windows no longer turns other sounds down when you talk to somebody. |  | exact |
| Keep only small files after a crash | Strong | medium | 10 and 11 | After a blue screen Windows keeps a small file instead of one with up to all of your memory. | Details that only a developer needs. | exact |
| Stop Windows from putting apps aside | By hand | low | 11 | Windows no longer removes apps you have not opened for a while, to fetch them again later. |  | exact |
| Stop signing in by itself after an update | Strong | medium | 10 and 11 | After an update the PC waits for your password. | Your programs being ready again after a restart at night. | exact |
| Remove the blur behind the sign-in screen | By hand | low | 10 and 11 | The picture stays sharp. |  | exact |
| Open menus without a delay | By hand | low | 10 and 11 | Menus of Windows open at once instead of after 0.4 seconds. |  | exact |
| Stop compressing the wallpaper | By hand | low | 10 and 11 | Your picture keeps its full quality. |  | exact |
| Turn off shaking a window | By hand | low | 10 | Shaking a window no longer minimises all others. |  | exact |
| Turn off the startup sound | By hand | low | 11 | Windows starts without its sound. |  | exact |
| Turn off Dynamic Lighting | By hand | medium | 11 from 22H2 | Windows leaves the lights of keyboards and mice to the maker's program. | The colours you set in Windows for them. | exact |
| Stop the Print key from opening the Snipping Tool | By hand | low | 10 and 11 | The key copies the whole screen, as it used to. |  | exact |
| Show details on the blue screen | By hand | low | 10 and 11 | A crash shows its numbers, which helps when you look for the reason. |  | exact |
| Show messages while Windows starts and stops | By hand | low | 10 and 11 | Windows says what it is doing instead of "Please wait". |  | exact |
| Turn off the key shortcuts for accessibility | By hand | high | 10 and 11 | Holding Shift, holding Num Lock and similar no longer ask anything in the middle of a game. What is switched on stays on. | 🔴 People who need filter keys, toggle keys, mouse keys or high contrast can no longer switch them on from the keyboard. The Settings app still can. | exact |
| Stop saving power for programs in the background | By hand | medium | 10 and 11 | Windows no longer slows down programs you do not look at. Only for people whose long tasks run in the background. | Those programs take more of the processor while you play or work, and the boost for games does less. A laptop runs shorter on its battery and gets warmer. | exact |
| Make Defender's scans quieter | Recommended | low | 10 and 11 | Scheduled scans run at low priority. One that has to run while you work aims for a fifth of the processor instead of half of it. The protection itself stays exactly as it is. | A full scan takes longer. | exact |
| Hide the icon of Windows Security | Bare | medium | 10 and 11 | The shield next to the clock is a program of its own. Windows Security itself stays as it is, and you find it in Start. | The icon, and the warning sign on it when something is wrong. | exact |
| Keep it switched off | Bare | medium | 10 and 11 | Windows and its updates switch services and tasks on again. A minute after you sign in, Hyper-Suite looks once, switches them off again, ends the helpers that came with them, and closes. Nothing stays in the background. | What you switch on again elsewhere, for example in the list of services, is off after the next sign-in. Undo the change here instead. Your own settings, apps and protection are not part of this. | exact |
| Allow Hyper-Suite to save in protected folders | By hand | medium | 10 and 11 | With "Controlled folder access", Windows Security keeps programs it does not know from changing Documents, Pictures, Videos and Music. Hyper-Suite is one of them. This puts it and hBrowser on the list of allowed programs. The protection stays on, and nothing else is allowed. | Windows goes by the place of a program there. Another program that takes the place of Hyper-Suite's own file would be allowed as well. | exact |
| Turn off System Restore | By hand | high | 10 and 11 | Windows makes no restore points any more, and does not go back to those it has while this is on. | 🔴 If a driver or an update breaks Windows, you cannot go back to an earlier state. The undo of Hyper-Suite keeps working. | exact |

## Old parts of Windows

Tools from earlier versions that hardly anybody uses. Undo switches them on again.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Remove SMB 1 | Strong | medium | 10 and 11 | The first way of sharing files in a network. WannaCry used a hole in it. | Network drives and printers from before 2008. | exact |
| Remove PowerShell 2.0 | Strong | medium | 10, and 11 to 23H2 | The version from Windows 7. Microsoft has given it up, and attackers like it because it writes down less. The newer PowerShell stays. | Very old scripts that ask for version 2. | exact |
| Remove the XPS printer | By hand | medium | 10 and 11 | Microsoft's old rival of PDF. | Printing to XPS files. | exact |
| Remove the old Windows Media Player | Maximum | medium | 10 and 11 | Removes the player from Windows 7. The new one is an app of its own. | Old programs that play videos through it. | exact |

## Parts to switch on

Windows has them, but leaves them off.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Turn on Windows Sandbox | By hand | low | 10 and 11 | A small Windows in a window, for trying out programs. It forgets everything when you close it. Not in the Home edition. |  | exact |
| Turn on Linux (WSL) | By hand | low | 10 and 11 | The two parts of Windows that Linux needs. After the restart, "wsl --install" fetches a Linux. |  | exact |

## Security

Recommended: keep all of these on. Only for people who know the risk.

| Change | Level | Risk | Windows | What it does | What you lose | Undo |
|---|---|---|---|---|---|---|
| Turn off Microsoft Defender's real-time protection | By hand | high | 10 and 11 | Defender stops checking files, programs and downloads, and its scheduled scans stop. That saves CPU and disk activity. MsMpEng.exe itself keeps running, because Windows protects it. | 🔴 Recommended: keep this on. Nothing checks your files for malware any more, unless you install another antivirus. | exact |
| Turn off SmartScreen | By hand | high | 10 and 11 | Windows and Store apps no longer check programs with Microsoft. smartscreen.exe is not started for that any more. Edge has a switch of its own in its settings. | 🔴 Recommended: keep this on. Nothing warns you about dangerous downloads. | exact |
| Turn off the prompts for administrator rights (UAC) | By hand | high | 10 and 11 | Programs that ask for administrator rights get them without a prompt, like "Never notify" in Windows. This frees no process. | 🔴 Recommended: keep this on. Any program, including malware, can take over the whole PC without you noticing. | exact |
| Pause all Windows updates | By hand | high | 10 and 11 | Pauses all updates until the year 3000. Microsoft only documents 35 days, so Windows may end the pause earlier. "Resume updates" in the Windows settings ends it at any time. | 🔴 Recommended: keep this on. Security holes in Windows stay open. | exact |
