# Contributing

## Build

```powershell
.\scripts\build.cmd -Install      # installs Rust and the C++ build tools if they are missing, then builds
.\scripts\build.cmd -Test -Run    # tests, builds and starts
.\scripts\release.ps1             # also packs the ZIP with its checksum into dist
```

Plain cargo works too. You need the version of Rust in `rust-toolchain.toml` or newer, and the workload "Desktop development with C++".

## Tests

| Command | What it does |
|---|---|
| `cargo test` | The tests in the code, on an invisible desktop. They change nothing on your PC |
| `python tests/run.py` | The built program from outside: every tool opens, rests and ends, a look goes into a stand-in for Spotify and out again, and no secret is in the repository |
| `python tests/run.py tools --rest 1800` | The same for the tools, with half an hour of rest to find leaks |
| `python tests/browser/run.py` | hBrowser in the real engine, with sites on this PC. `--help` says what it needs |
| `cargo clippy --all-targets` | Has to be clean |
| `cargo test hold -- --ignored` | Random clicks and keys in every window |
| `cargo test every_policy_exists -- --ignored` | Compares the browser entries with the templates of the makers, see [Browsers](ARCHITECTURE.md#browsers) |

`cargo test real_run -- --ignored` applies real changes to your account and takes them back. Run it in a virtual machine.

In tests `DRY` is set. It switches off everything outside of the process: starting programs, input, settings, the clipboard. Check it when you add code like that.

With `AB_PICTURES` set to a folder, tests save what they draw. `cargo test look -- --ignored` draws the windows, `cargo test for_the_readme -- --ignored` some of the pictures for the README. Pictures in this repository only show made-up data.

The code for the Discord app is tested against a stand-in, `shared/sys/discord/standin.html`. That needs [Electron](https://github.com/electron/electron/releases), because browsers slow down minimised windows: set `AB_BROWSER` to `electron.exe` and run `cargo test sys::discord -- --ignored --test-threads 1`.

## Adding a change to the debloater

1. Add it to `tools/debloat/catalog.txt`. The format is described at its top.
2. State what the user loses with `!`. If it can break something, use `!!` and the level `hand`.
3. Run `$env:AB_WRITE=1; cargo test the_page_is_current` to bring [DEBLOAT.md](DEBLOAT.md) up to date.
4. A change for Chrome, Edge or Firefox needs `? with chrome.dns` and so on, or the browser switches its secure DNS off. A test reminds you.
5. Run `cargo test`. Every registry change is applied to a test hive and taken back.

What must never be touched stands in `tools/debloat/never.rs`. Link Microsoft's documentation, or a measurement, for every new entry. Changes without evidence that they help are not taken.

## Adding a language to Notepad

Add an entry to `LANGS` in `tools/notepad/code.rs` and a line to the tests below it.

## Style

- The code is not formatted with rustfmt.
- Comments say why, not what.
- The only libraries are `windows` and `serde`. Please ask before you add one.
- Events before polling. Nothing moves or runs while nobody needs it.

Keep pull requests to one topic, add a line to `CHANGELOG.md`, and attach a picture when something looks different.
