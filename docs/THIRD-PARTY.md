# Work of other people

Hyper-Suite is under the [MIT licence](../LICENSE). This page names everything in it, and everything it loads when you ask for it, that was made by somebody else.

Windows, Discord, Spotify, Mullvad, Wallpaper Engine, Firefox and the other names of products belong to their owners, who have nothing to do with Hyper-Suite.

The debloat entries were compared with Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI and CrapFixer (MIT), privacy.sexy (AGPL), Optimizer and Atlas (GPL), Winhance (PolyForm Shield), ReviOS and the feature list of X-Lite. No code or text of these projects is included, apart from what is listed here.

- [Part of the program](#part-of-the-program): [libraries](#libraries), [Win11Debloat](#win11debloat), [K Suite](#k-suite), [Hash without Sine](#hash-without-sine), [names of emoji](#names-of-emoji), [colours](#colours)
- [Loaded only when you ask for it](#loaded-only-when-you-ask-for-it)
- [The MIT licence](#the-mit-licence), [Unicode licence](#unicode-licence)

## Part of the program

### Libraries

All of them are used under the [MIT licence](#the-mit-licence).

| Library | Copyright |
|---|---|
| [windows, windows-core, windows-collections, windows-future, windows-link, windows-numerics, windows-reference, windows-result, windows-strings, windows-threading, windows-time](https://github.com/microsoft/windows-rs) | Copyright (c) Microsoft Corporation |
| [serde, serde_core](https://github.com/serde-rs/serde) | Erick Tryzelaar and David Tolnay |
| [serde_json](https://github.com/serde-rs/json), [itoa](https://github.com/dtolnay/itoa), [zmij](https://github.com/dtolnay/zmij) | David Tolnay |
| [memchr](https://github.com/BurntSushi/memchr) | Copyright (c) 2015 Andrew Gallant |
| [The standard library of Rust](https://github.com/rust-lang/rust) | The Rust Project Contributors |

### Win11Debloat

`tools/debloat/start2.bin`, a Start menu without pinned apps, and many of the settings in `tools/debloat/catalog.txt` come from [Win11Debloat](https://github.com/Raphire/Win11Debloat). Copyright (c) 2020 Raphire, [MIT licence](#the-mit-licence).

### K Suite

hMusic follows Kify, a part of [K Suite](https://github.com/orangeapple5021621/ksuite). Most of `tools/music` comes from there and was changed: `inside/`, `relight.rs`, `look.rs`, `plugins.rs`, `preview.rs`, `dress.rs`, `weave.rs`, and parts of `mod.rs` and `work.rs`. Copyright (c) 2026 K Suite contributors, [MIT licence](#the-mit-licence).

### Hash without Sine

The functions `h11` to `h33` in `assets/wall.hlsl`, for the wallpapers the program draws itself, are [Hash without Sine](https://www.shadertoy.com/view/4djSRW). Copyright (c) 2014 David Hoskins, [MIT licence](#the-mit-licence).

### Names of emoji

The names in `tools/desktop/emoji.txt` come from the Unicode Character Database. Copyright © 1991-2026 Unicode, Inc., [Unicode licence](#unicode-licence).

### Colours

Themes and hTerm use these palettes. Some values are adjusted for contrast.

| Palette | By | Licence |
|---|---|---|
| [Catppuccin](https://github.com/catppuccin/catppuccin) | Catppuccin | [MIT](#the-mit-licence) |
| [Nord](https://github.com/nordtheme/nord) | Sven Greb | [MIT](#the-mit-licence) |
| [Gruvbox](https://github.com/morhetz/gruvbox) | Pavel Pertsev | [MIT](#the-mit-licence) |
| [Everforest](https://github.com/sainnhe/everforest) | sainnhe | [MIT](#the-mit-licence) |
| [Rosé Pine](https://github.com/rose-pine/rose-pine-theme) | Rosé Pine | [MIT](#the-mit-licence) |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim) | Folke Lemaitre | [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0) |
| [Dracula](https://github.com/dracula/dracula-theme) | Dracula Theme | [MIT](#the-mit-licence) |
| [Solarized](https://github.com/altercation/solarized) | Ethan Schoonover | [MIT](#the-mit-licence) |
| [One Half](https://github.com/sonph/onehalf) | Son A. Pham | [MIT](#the-mit-licence) |
| [Campbell](https://github.com/microsoft/terminal) | Microsoft, Windows Terminal | [MIT](#the-mit-licence) |

The Windows 11 template is arranged like Windows 11 and has its name from there. Its wallpaper is painted by the program. No picture of Microsoft is included.

## Loaded only when you ask for it

None of this is part of the download.

**Privacy Badger.** If you switch it on, hBrowser downloads [Privacy Badger](https://privacybadger.org) of the Electronic Frontier Foundation (GPL 3 or later) from Mozilla's store, unchanged. Two of its settings are given: it opens no page of its own at the start, and it does not ask the servers in a page for their privacy promise.

**Gecko and uBlock Origin.** hBrowser runs on Mozilla's engine Gecko ([Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/)). Your PC downloads it from download.mozilla.org. What Hyper-Suite does with it on your PC:

- **Changed:** only a copy of `firefox.exe`, which becomes `hBrowser.exe`, without Mozilla's signature and with another name and icon. The original stays beside it, unchanged.
- **Removed:** parts that are not needed, such as the updater, the reports and the AI parts. The list is `NOBODY` in `tools/browser/mod.rs`.
- **Added:** the files in `tools/browser/inside`: `bloat.cfg`, `defaults/pref/bloat.js`, `distribution/policies.json` and the folder `bloat`. They contain no code of Mozilla.
- **Replaced while it runs,** without changing a file: Mozilla's names, logos and drawings of the fox.

The source of each version is at `https://archive.mozilla.org/pub/firefox/releases/<version>/source/`. hBrowser is based on Mozilla technology. Mozilla has nothing to do with it, and has not made or approved it. "Mozilla" and "Firefox" are trademarks of the Mozilla Foundation. [uBlock Origin](https://github.com/gorhill/uBlock) (GPL 3) is downloaded by the engine from addons.mozilla.org if you say so.

**Discord.** hCord is Discord's own desktop program, which belongs to Discord Inc. Your PC downloads it from Discord. What Hyper-Suite does with it on your PC:

- **Changed:** `Discord.exe` becomes `hCord.exe` (`hCordApp.exe` for the native one), without Discord's signature and with another name and icon. For stereo, one question in a copy of its part for voice. The native one is not changed for stereo on the disk, only while it runs.
- **Removed:** its updater, its port for other programs, what it puts into games, and the noise filter Krisp.
- **Added:** the files in `tools/discord/inside`. They contain no code of Discord.

Discord has nothing to do with hCord, and has not made or approved it. Its terms do not allow changed programs. "Discord" is a trademark of Discord Inc. Where the filters for the microphone are was learned from the research of the [Discord Audio Collective](https://github.com/ProdHallow/Discord-Stereo-Windows-MacOS-Linux). None of its files are used.

The icon of hCord is Discord's mark in black and white. It stands for the service hCord connects to, and belongs to Discord Inc. as well.

**hCord's own part** (`hCord\hcord.exe` and `hCord\hcord.dll` in the download) is a program of its own under the GPL 3 or later: [swung-dev/hCord](https://github.com/swung-dev/hCord), a changed version of [Equicord-2](https://github.com/Equicord/Equicord-2), with plugins from [Equicord](https://github.com/Equicord/Equicord) and [Vencord](https://github.com/Vendicated/Vencord). Its source for each version is there, and its licence lies beside the two files. It runs inside of Discord's program. Hyper-Suite only starts it and shares no code with it. That Discord's native voice library can send two channels was learned from [PhoenixStereo](https://github.com/DavidHiFi/PhoenixStereo) (MIT). None of its code or files are used.

**Spicetify.** The plugin of hMusic needs [Spicetify](https://github.com/spicetify/cli) (LGPL 2.1). It is downloaded from its official release, checked, and used unchanged.

**Graphics drivers.** From NVIDIA, or from their makers through Windows Update, each under its own licence. The installation shows it or links to it.

**Weather.** From [Open-Meteo](https://open-meteo.com), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Wallpapers.** Pictures from [wallhaven.cc](https://wallhaven.cc) are uploaded by its users and belong to their authors. Hyper-Suite downloads them for personal use and includes none. Settings, Wallpaper links to the page of the current one.

## The MIT licence

It applies to each work above that is marked with it, with the copyright named there.

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Unicode licence

```
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```
