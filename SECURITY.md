# Security

Please report security problems through [GitHub's private form](https://github.com/swung-dev/Hyper/security/advisories/new), not in a public issue. Only the latest version gets fixes.

## Relevant parts

- `src/debloat/engine.rs` runs elevated. It accepts ids from the built-in catalogue, never commands.
- `src/debloat/keep.rs` is the only other code that runs elevated: a scheduled task after signing in, if you chose "Keep it switched off". It repeats steps from the journal only if they are in the catalogue as well, and never those that turn off protection. Its program is a copy in `C:\ProgramData\Hyper Desktop`.
- `src/debloat/never.rs` lists what the debloater never touches, such as the firewall and the update services. Defender, SmartScreen, UAC and updates are only turned off or paused after two confirmations.
- `src/debloat/browsers.rs` reads the secure DNS setting of the user while it runs elevated. Only one of three modes and `https://` addresses get through.
- The journal in `C:\ProgramData\Hyper Desktop` is writable by administrators only.
- The Spicetify extension connects to 127.0.0.1 with a random key. Other origins are rejected.
- `src/sys/net.rs` is the only code that uses the internet: HTTPS, with a list of allowed hosts.
- The update check is off by default. It verifies the SHA-256 of the download.
