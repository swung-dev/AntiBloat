# Security

Please report security problems through [GitHub's private form](https://github.com/swung-dev/AntiBloat/security/advisories/new), not in a public issue. Only the latest version gets fixes.

## Relevant parts

- `src/debloat/engine.rs` is the only code that runs elevated. It accepts ids from the built-in catalogue, never commands.
- `src/debloat/never.rs` lists what the debloater never touches, such as the firewall and the update services. Defender, SmartScreen, UAC and updates are only turned off or paused after two confirmations.
- The journal in `C:\ProgramData\AntiBloat` is writable by administrators only.
- The Spicetify extension connects to 127.0.0.1 with a random key. Other origins are rejected.
- `src/sys/net.rs` is the only code that uses the internet: HTTPS, with a list of allowed hosts.
- The update check is off by default. It verifies the SHA-256 of the download.
