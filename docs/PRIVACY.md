# Privacy in detail

Hyper-Suite has no account, no telemetry, no adverts and no server of its own. As long as you turn nothing on and open none of the tools for the web, it asks nobody anything.

How we know: the window of Hyper-Suite was opened with every page one after the other for almost four minutes while its connections were watched, and there was none. For hBrowser, `tests/browser/asks.py` starts the real engine and fails if it asks anybody before you have chosen something.

In the program, the same lists stand under **Hyper-Suite**, **Privacy**, with buttons to open and to delete what is stored.

## What goes online

Whoever is asked sees the address of your internet connection, as every website does. The tables only name what is sent besides that. Hyper-Suite itself uses HTTPS, sends no cookies and no number that could recognise you.

### Off until you turn it on

| Feature | Asks | When | What it sends |
|---|---|---|---|
| Tell me about new versions | api.github.com | Once a day | Nothing |
| Weather, in the bar or as a widget | open-meteo.com | Once an hour | The town you typed in, then its place to about a kilometre. Your own place is never asked for |
| Wallpapers from the internet | wallhaven.cc | As often as you choose, and when you open *Browse* | The category or your words, the size of your screen, and whether you want light or dark ones |
| Lyrics in the bar | Spotify, by Spotify itself | With each song | The song, with your sign-in of Spotify |
| Your own text in the bar | Whatever the command you typed does | As often as you choose | Whatever that command sends |

### Only when you press it

| What | Asks | What it sends |
|---|---|---|
| Check for a new version | api.github.com | Nothing. It never downloads the new version, it only opens its page |
| Get apps: install or update | winget, the package manager of Windows, then the makers of the programs | Which programs you want, and the region of your PC |
| Check for a newer graphics driver, NVIDIA cards | www.nvidia.com, gfwsl.geforce.com. The driver itself comes from download.nvidia.com | The model of the card, and whether this is Windows 10 or 11 |
| Check for newer drivers, all other cards and parts of the PC | Windows Update | Which devices are in your PC, as Windows sends it by itself |
| hMusic, *Download Spicetify* | github.com | Nothing. One file is downloaded and checked |
| Search the web, *Search online* in the Task Manager | Your browser opens with a search engine | The words, or the name of the program |
| Report a problem | A page of GitHub opens in your browser | Only what you paste there yourself |

### hBrowser

A browser connects to the sites you open. This is what it does besides that:

| What | Asks | When | What it sends |
|---|---|---|---|
| The engine | product-details.mozilla.org, download.mozilla.org and its file servers | When you press *Download*. If you choose updates, at most every 20 hours when you start hBrowser | Version and system |
| Your search | The search engine you chose | When you press Enter | Your words |
| Check for leaked passwords | api.pwnedpasswords.com | When you press it | The first 5 of 40 signs of a checksum of the password, never the password |
| Watched pages | The pages you added | Every 30 minutes | Nothing, not even cookies |

On its first page the browser asks you about the following. All of it is off until you answer:

| What | Asks | What it sends |
|---|---|---|
| Lists of revoked certificates and harmful extensions | Mozilla (settings.services.mozilla.com and two file servers), once a day | The version of the engine, and which lists are here |
| Lists of harmful sites | safebrowsing.googleapis.com, about twice an hour | Which list is here. If an address looks like one of them, the first letters of its checksum |
| Blocking ads and trackers with uBlock Origin | addons.mozilla.org once, then the servers of its lists on GitHub and elsewhere every few days | Nothing about you |
| Privacy Badger as a second net | addons.mozilla.org once, then eff.org about once a day for its list | Nothing about you |
| Newer versions of extensions | addons.mozilla.org, once a day | Names and versions of your extensions |
| Encrypted look-up of names | dns.quad9.net, or the one you choose | The names of the sites you open |
| Protected videos, such as Netflix | aus5.mozilla.org, update.googleapis.com, gvt1.com, www.google.com | The exact version of Windows |
| Video calls in H.264 | aus5.mozilla.org, ciscobinary.openh264.org | The exact version of Windows |
| Asking Google about programs you download | sb-ssl.google.com | Name, address and checksum of the file, and who signed it |

### hCord

| What | Asks | When | What it sends |
|---|---|---|---|
| Discord's program | updates.discord.com, stable.dl2.discordapp.net | When you press *Download*. If you choose updates, at most every 20 hours when you start hCord | Nothing about you |
| hCord's own part | api.github.com, github.com | The same. Without its folder in the download, also when you press *Download* | Nothing about you |
| The plugins of hCord | Nobody by themselves | A plugin you switch on can ask others, and says so | Depends on the plugin |

After that it is Discord's own program, and what you do there goes to Discord. Your status there says "Playing hCord", so that other people on hCord see your badge; the plugin *HCordBadge* has the switch for it. Its reports about how you use it, its crash reports and its connection tests are stopped. It keeps its own sign-in and does not read the one of a Discord that is installed.

### Never

- **Where you are.** Nothing asks Windows for your location. Nothing looks for Wi-Fi networks nearby, because Windows treats that as the same question. Nothing looks up the place behind your address. A test keeps such calls out of the code. If you use Mullvad, its program tells the real place while the VPN is off; Hyper-Suite throws that away at once.
- **What you type** in other programs, and what a password manager copies.

Spotify, Discord's own app, Windows and other programs have connections of their own. Hyper-Suite does not change that, except where an entry of the debloater says so.

## What is stored on your PC

### `%APPDATA%\Hyper Desktop`

| What | How long |
|---|---|
| Your settings | Until you change them |
| What you used last: apps, commands, choices in Start, folders and how you look at them, places of the VPN | Until you delete it |
| Arrangements and scenes you saved, with the windows in them | Until you delete them |
| Open tabs and unsaved texts of Notepad. They lie readable in your own folder | Until you close the tab. Notepad has a switch for it |
| Quick notes and text snippets | They are your files |
| The log: errors, at most half a megabyte | Older lines go by themselves |
| How long apps were used, off until you turn it on | 31 days |
| Texts you pinned in the clipboard history, locked with your Windows account, off until you turn it on | Until you unpin them |
| Registry keys of leftovers that you removed, so that you can bring them back | Until you delete them |
| The last wallpapers, and a copy of your own | 12 pictures |

### `%LOCALAPPDATA%\Hyper Desktop`

| What | How long |
|---|---|
| hBrowser: the engine, history, bookmarks and sign-ins. Passwords, and cookies while the browser is closed, are locked with your Windows account | As in any browser |
| hCord: Discord's program, your sign-in and what Discord keeps | Until you press *Sign out and erase everything here* |
| hBrowser: texts you typed into pages, so that they can come back, locked with your Windows account | 14 days |
| hBrowser: notes, and the words of pages you read. The words are off until you turn them on | Until you delete them |
| hMusic: your looks, and what is needed to take a look out again | Until you take it out or delete it |
| Files that Windows Security did not let the program save | Until you allow it |

### Other places

| Where | What |
|---|---|
| `C:\ProgramData\Hyper Desktop` | The list of changes to Windows with the values from before. Undo needs it. If you turned them on: the copies of the program for the two scheduled tasks, and when the screen was refreshed. Only administrators can change it, but every account of this PC can read it |
| `Videos\hClip` | Clips and recordings, only after you saved one. The name of the game stands in the file name |
| `Pictures\Screenshots` | Screenshots you made |

The clipboard history is off, and in memory only. What a password manager copies is never kept. The microphone is off in hClip and hBoard until you turn it on.

## Deleting it

1. **Privacy, "What was noted about your use":** *Delete* removes the log, the use of apps, and what you opened last. Settings and texts stay.
2. **hBrowser** empties its own data on the page *Privacy* of its settings.
3. **Everything:** undo the changes to Windows first, if you want that. Then remove Hyper-Suite under Windows Settings, Apps. It asks whether to keep what you have saved, or to delete everything: settings, looks, notes, texts, and the bookmarks, passwords and sign-ins of hBrowser and hCord.

Two things stay in any case, and you can delete their folders yourself: files that still wait to be saved, and the list of changes in `C:\ProgramData\Hyper Desktop`. Only an administrator can delete that one.
