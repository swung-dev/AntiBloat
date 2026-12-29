# Contributing

## Build

```
.\build.cmd -Install      installs Rust and the C++ build tools if needed, then builds
.\build.cmd -Test -Run    tests, builds and starts
.\release.ps1             also creates dist\AntiBloat-<version>.zip
```

Plain cargo works too. You need stable Rust 1.100 or newer and the "Desktop development with C++" workload. `build.rs` compiles the DLL in `look/` and embeds it.

## Tests

| Command | |
|---|---|
| `cargo test` | About 350 tests on a hidden desktop. They don't change your system |
| `cargo test hold -- --ignored` | Random clicks and keys in every window |
| `cargo test real_run -- --ignored` | Applies and reverts real changes in your account |
| `cargo test every_policy_exists -- --ignored` | Compares the browser entries with the templates of the makers, see [Browsers](docs/ARCHITECTURE.md#browsers) |
| `cargo clippy --all-targets` | Must be clean |

Tests run with `DRY` set, which disables everything outside of the process: starting programs, input, settings, clipboard. Check it when you add code like that.

With `AB_PICTURES` set to a folder, tests save what they draw. `cargo test look -- --ignored` renders the windows, `cargo test for_the_readme -- --ignored` the pictures for the readme. Pictures in this repository must only show made-up data.

The Discord code is tested against a stand-in page, `src/sys/discord/standin.html`. That needs [Electron](https://github.com/electron/electron/releases), because browsers throttle minimised windows: set `AB_BROWSER` to `electron.exe` and run `cargo test sys::discord -- --ignored --test-threads 1`.

## Adding a debloat entry

1. Add it to `catalog/catalog.txt`. The format is described at the top.
2. State what the user loses with `!`. If it can break something, use `!!` and the level `hand`.
3. Run `$env:AB_WRITE=1; cargo test the_page_is_current` to update `docs/DEBLOAT.md`.
4. An entry for Chrome, Edge or Firefox needs `? with chrome.dns` and so on, or the browser switches its secure DNS off. A test reminds you.
5. Run `cargo test`. Every registry change is applied and reverted on a test hive.

Things that must never be touched are listed in `src/debloat/never.rs`. Please link Microsoft's documentation or a tool that uses the setting. Placebo tweaks aren't accepted.

## Adding a language to Notepad

Add an entry to `LANGS` in `src/notepad/code.rs` and a line to the tests below it.

## Style

- The code isn't formatted with rustfmt.
- Comments explain why, not what.
- The only dependencies are `windows` and `serde`. Please ask before adding one.
- Prefer events over polling.

Keep pull requests to one topic, add a line to `CHANGELOG.md`, and attach a screenshot for visual changes.
