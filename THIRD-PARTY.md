# Third party

The debloat entries were compared with Win11Debloat, WinUtil, Sophia Script, RemoveWindowsAI, CrapFixer (all MIT), privacy.sexy, Optimizer, Atlas (GPL and AGPL), Winhance, ReviOS and the feature list of X-Lite. Apart from what is listed here, no code or text of these projects is included.

## Colours

Seven themes use these palettes. Some values are adjusted for contrast.

| Theme | By | Licence |
|---|---|---|
| [Catppuccin](https://github.com/catppuccin/catppuccin) | Catppuccin | MIT |
| [Nord](https://github.com/nordtheme/nord) | Sven Greb | MIT |
| [Gruvbox](https://github.com/morhetz/gruvbox) | Pavel Pertsev | MIT/X11 |
| [Everforest](https://github.com/sainnhe/everforest) | sainnhe | MIT |
| [Rosé Pine](https://github.com/rose-pine/rose-pine-theme) | Rosé Pine | MIT |
| [Tokyo Night](https://github.com/folke/tokyonight.nvim) | Folke Lemaitre | Apache 2.0 |
| [Dracula](https://github.com/dracula/dracula-theme) | Dracula Theme | MIT |

The Windows 11 template is arranged like Windows 11 and has its name from there. The wallpaper is painted by `src/ui/scenery.rs`; no pictures of Microsoft are included.

## Weather

[Open-Meteo](https://open-meteo.com), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Optional.

## Wallpapers

Pictures from [wallhaven.cc](https://wallhaven.cc) are uploaded by its users and belong to their authors. AntiBloat downloads them for personal use and includes none. Settings > Wallpaper links to the page of the current one. Optional.

## Win11Debloat

`catalog/start2.bin`, a Start menu without pinned apps, and many of the settings in `catalog/catalog.txt` come from [Win11Debloat](https://github.com/Raphire/Win11Debloat).

```
MIT License

Copyright (c) 2020 Raphire (https://github.com/Raphire)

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

## Gecko and uBlock Origin

BloatBrowser runs on Mozilla's engine Gecko (Mozilla Public License 2.0, source at https://github.com/mozilla-firefox/firefox). It is not part of AntiBloat: your PC loads it from download.mozilla.org. AntiBloat leaves out some of its files and adds the ones in `src/fox/inside`. The files of Mozilla that stay are not changed. "Mozilla" and "Firefox" are trademarks of the Mozilla Foundation, which has nothing to do with AntiBloat.

uBlock Origin (GPL 3, https://github.com/gorhill/uBlock) is loaded from addons.mozilla.org by the engine. It is not part of AntiBloat either.

## K Suite

BloatMusic follows Kify, a part of K Suite (https://github.com/orangeapple5021621/ksuite). The styles and the script in `src/music/inside`, `src/music/relight.rs` and the table of looks come from there and were changed.

```
MIT License

Copyright (c) 2026 K Suite contributors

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

## Spicetify

BloatMusic loads Spicetify and its Marketplace from https://github.com/spicetify when the plugins are asked for. They are not part of AntiBloat.
