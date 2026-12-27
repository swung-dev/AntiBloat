# Working on AntiBloat

## Build

```
.\build.cmd -Install      fetches Rust and the C++ build tools if they are missing, then builds
.\build.cmd -Test -Run    runs the tests, builds, and starts the program
.\release.ps1             also packs dist\AntiBloat-<version>.zip
```

You can use cargo directly as well. You need the current stable Rust (1.100 or newer) and "Desktop development with C++" from the Visual Studio Build Tools, which brings the linker and the Windows SDK. `build.rs` builds the library in `look/` and puts it into the program.

## Tests

| Command | What it does |
|---|---|
| `cargo test` | About 150 tests. They open their windows on a desktop you do not see, and change nothing on your PC |
| `cargo test hold -- --ignored` | Clicks and types at random in each window |
| `cargo test real_run -- --ignored` | Makes real changes to your own account and takes them back |
| `cargo clippy --all-targets` | Has to stay silent |

In tests the constant `DRY` is on. It switches off everything that reaches outside: starting programs, pressing keys, saving settings, the clipboard. Check it when you add something of that kind.

Set `AB_PICTURES` to a folder, and the tests save what they draw there as pictures. `cargo test look -- --ignored` draws the windows only for that. The pictures of the readme come from `cargo test for_the_readme -- --ignored`, with made-up drives, hardware and wallpapers. No picture in this repository may show a real PC.

The Discord part has a page built like Discord to test against (`src/sys/discord/standin.html`). It needs [Electron](https://github.com/electron/electron/releases), because a normal browser stops working while its window is minimised. Set `AB_BROWSER` to your `electron.exe` and run `cargo test sys::discord -- --ignored --test-threads 1`.

## A new debloat entry

1. Add it to `catalog/catalog.txt`. The first lines of the file explain the format.
2. Say what the user loses (`!`, yellow). The tests ask for that in the levels *Strong* and *Maximum*.
3. If it can break something for people who do not expect it, say so with `!!`. AntiBloat shows that in red and asks once more. Such an entry has the level `hand`, so that no level contains it. `CAREFUL` in `src/debloat/never.rs` lists what has to be red.
4. Run `$env:AB_WRITE=1; cargo test the_page_is_current` to renew `docs/DEBLOAT.md`.
5. Run `cargo test`. One test makes and undoes each registry change on a play registry and compares every value.

`src/debloat/never.rs` lists what no entry may touch. Name the page of Microsoft that documents a setting, or the tools that use it. Settings that only promise speed stay out.

## A new language for Notepad

Add an entry to `LANGS` in `src/notepad/code.rs`: name, endings, comments, quotes, words. The flags above the table switch on what is special, such as `$names` or tags in code. Then add a line to the tests below it.

## Style

- Lines are long on purpose, and `cargo fmt` leaves the code alone.
- A comment says why, in plain words. It does not repeat the code.
- No new dependency without a reason that is hard to argue with. At the moment there are two: `windows` and `serde`.
- Nothing may ask Windows over and over for something Windows can report.

## Pull requests

Keep them to one thing, add a line to `CHANGELOG.md`, and attach a picture if something looks different.
