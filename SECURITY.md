# Security

Please do not open a public issue for a security problem. Use [Report a vulnerability](https://github.com/swung-dev/AntiBloat/security/advisories/new) instead. Only swung-dev sees it there.

Fixes go into the latest version. Older versions get none.

## What is worth a look

- **The engine** (`src/debloat/engine.rs`) is the only part with administrator rights. Windows asks you each time. It takes names from the built-in catalogue and no commands.
- **The journal** in `C:\ProgramData\AntiBloat` is writable for administrators only, so that no other program can plant a change in it.
- **Spotify:** if you use Spicetify, an extension talks to AntiBloat on 127.0.0.1 with a random key. AntiBloat accepts no other page.
- **Updates:** AntiBloat does not look for updates and downloads nothing by itself. Each release has the SHA-256 of its zip.
