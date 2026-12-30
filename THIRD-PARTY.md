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

## Microsoft Edge WebView2

The numbers and places of functions in `src/web/api.rs` come from `WebView2.idl` 1.0.4443.33. The engine itself is not part of AntiBloat.

```
Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors 
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## EasyList and EasyPrivacy

BloatBrowser loads these lists from https://easylist.to when it is used. They are not part of AntiBloat. By the EasyList authors, under GPL 3 or CC BY-SA 3.0.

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
