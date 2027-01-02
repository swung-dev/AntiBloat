# Security

## Report a problem

Please use [GitHub's private security advisories](https://github.com/swung-dev/Hyper-Suite/security/advisories/new), not a public issue. Say which version you have, what happens, and how to repeat it. Only the newest version gets fixes.

## What you should know before you use it

**The program is not signed.** Windows cannot tell you who made it. SmartScreen may warn when you open it, and the question for administrator rights says that the publisher is unknown.

**It is installed for your account only, without administrator rights.** So its program file lies in a folder that your account can write to: `%LOCALAPPDATA%\Programs\Hyper Desktop`. Many programs are installed this way, and all of them share one weakness: a harmful program that already runs under your account could replace the file before Windows asks you for administrator rights. Hyper-Suite cannot prevent that.

What you can do:

1. Compare the SHA-256 of the download with the one on the release page before you open it. In PowerShell: `Get-FileHash <the zip>`. This covers the download, not a file that was replaced later.
2. Read what Windows asks. The question names the program, and "Show more details" shows the folder it lies in. Say no if you did not just start something that needs these rights.

## What runs with administrator rights

- **Changing and undoing changes to Windows.** Only this part of the debloater needs them. Windows asks each time, and the process ends when it is done. It only takes names: of entries and clean-up places that are built into the program, and of startup programs that Windows itself lists. It takes no commands. The code is `tools/debloat/engine.rs`.
- **Two scheduled tasks, only if you turned them on.** You allow each one once. After that it runs with these rights without asking again. *Keep it switched off*, which belongs to the level Bare, works for a few seconds after you sign in and repeats only what is in your list of changes and also built into the program (`tools/debloat/keep.rs`). *Keep the screen smooth by itself* looks every half hour, or every quarter of an hour if you chose *Every hour*, and can do one thing: end the process of Windows that draws the screen, so that a new one starts (`shared/sys/care.rs`). Their copies of the program lie in `C:\ProgramData\Hyper Desktop`, where only administrators can write.
- **Installing a graphics driver.** Windows asks each time. This part takes the place of one downloaded package or the number of one update, and checks the signature again before it starts anything (`shared/sys/driver.rs`).
- **What you start as administrator yourself**, such as hTerm, the Task Manager or another program. Windows asks for that as well.

Everything else runs with the rights of your account.

## Other limits that are built in

- `tools/debloat/never.rs` lists what the debloater never touches, such as the firewall and the update services. Turning off Defender's protection, SmartScreen or the question for administrator rights is not part of any level. It has to be picked by hand and confirmed twice.
- The list of changes, which undo needs, lies in `C:\ProgramData\Hyper Desktop`. Only administrators can change it.
- The part that connects Spotify with the bar only talks to this PC (127.0.0.1), with a random key.
- Hyper-Suite never updates itself. If you turn the check for new versions on, it asks GitHub for the newest number and offers to open the page of the release. It downloads and runs nothing.
- hCord does update itself, if you chose *Download with updates*: its own part comes from the releases of [swung-dev/hCord](https://github.com/swung-dev/hCord/releases) and has to match the SHA-256 GitHub names for it, and Discord's program has to carry Discord's signature. Both run with the rights of your account. Whoever could change the releases on GitHub could change what you get, so choose *Without updates* if you would rather load newer versions by hand.
- What it loads when you ask for it comes over HTTPS from a fixed list of servers. The engine of hBrowser has to carry Mozilla's signature, a graphics driver that of its maker or of Microsoft, and Spicetify has to match a SHA-256 that is built in, before anything is unpacked.
