//! What an app is for: chat, games and so on. The user's word counts first, then a list of known programs, then the place of the file.
use super::apps::App;
use crate::config::cfg;
use std::sync::LazyLock;

/// In the order they stand in Start. The last one takes everything nobody knows.
pub const KINDS: [(&str, &str); 11] = [("chat", "Chat"), ("games", "Games"), ("web", "Internet"), ("media", "Music and video"), ("ai", "AI"), ("make", "Create"), ("work", "Work and notes"), ("code", "Code"), ("tools", "Tools"), ("windows", "Windows"), ("other", "Other")];
pub const OTHER: usize = KINDS.len() - 1;
const WINDOWS: usize = OTHER - 1;
/// Manuals, uninstallers, links: found by the search, but not in Start.
pub const HIDDEN: usize = KINDS.len();

static LIST: LazyLock<Vec<(usize, String)>> = LazyLock::new(|| {
    let mut l: Vec<(usize, String)> = include_str!("../../catalog/kinds.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(": "))
        .flat_map(|(k, words)| { let k = KINDS.iter().position(|x| x.0 == k).unwrap_or(OTHER); words.split(", ").map(move |w| (k, w.trim().to_string())) }).collect();
    l.sort_by_key(|w| std::cmp::Reverse(w.1.len()));
    l
});

/// The place of a kind in `KINDS`, or `HIDDEN`.
pub fn of(a: &App) -> usize {
    match cfg().kinds.get(&a.id).map(String::as_str) { Some("hidden") => HIDDEN, Some(k) => KINDS.iter().position(|x| x.0 == k).unwrap_or(OTHER), None => a.kind }
}

/// Sorts a whole list. Done once, when the list is read.
pub fn sort(l: &mut [App]) {
    let all = l.to_vec();
    for a in l { a.kind = if clutter(&a.name, &a.target) || twin(&a.name, &all) { HIDDEN } else { guess(&a.id, &a.name, &a.target) }; }
}

pub fn guess(id: &str, name: &str, target: &str) -> usize {
    let name = name.to_lowercase();
    let file = target.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe");
    if target.starts_with("steam://") || target.starts_with("com.epicgames") { return 1; }
    let begins = |s: &str, w: &str| s.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphabetic()));
    // The folder a program was installed to often says more than its name: PuTTYgen lies in PuTTY
    let folders: Vec<&str> = target.split('\\').collect();
    let after = folders.iter().position(|f| f.starts_with("program files")).or(folders.iter().position(|f| *f == "appdata").map(|n| n + 1)).map_or(folders.len(), |n| n + 1);
    let folders = &folders[after.min(folders.len())..folders.len().saturating_sub(1).max(after.min(folders.len()))];
    // How sure a word is: at the beginning, somewhere in the name, or only in the path
    let fits = |w: &str| match w.as_bytes()[0] {
        b'\\' => target.contains(w).then_some(2),
        b'*' => (name.ends_with(&w[1..]) && !name.ends_with("record")).then_some(3),
        _ if begins(&name, w) => Some(3),
        _ if name.match_indices(' ').any(|(n, _)| begins(&name[n + 1..], w)) || begins(file, w) || (w.contains(' ') && begins(file, &w.replace(' ', ""))) => Some(2),
        _ => folders.iter().any(|f| begins(f, w)).then_some(1),
    };
    // What Windows brings along has a name that other programs use as well, such as "Terminal"
    let own = target.contains("\\windows\\") || id.starts_with("Microsoft.Windows.") || id.starts_with("MicrosoftWindows.") || id.starts_with("windows.");
    let (mut best, mut sure) = (None, 0);
    for (k, w) in LIST.iter() { if let Some(s) = fits(w) && s > sure { (best, sure) = (Some(*k), s); if s == 3 { break; } } }
    match best { Some(k) => k, None if own || target.ends_with(".msc") => WINDOWS, None => OTHER }
}

/// Things in the Start menu that are no apps.
fn clutter(name: &str, target: &str) -> bool {
    const PARTS: [&str; 30] = ["uninstall", "readme", "read me", "release notes", "manual", "manuals", "documentation", "docs", "help", "faq", "faqs", "eula", "license", "licence", "changelog", "what is new", "what's new", "website", "web site", "support center", "example scripts", "samples for", "tools for desktop apps", "tools for windows store apps", "check for updates", "modify or remove", "revision history", "debugging terminal", "reset preferences", "install additional"];
    let n = name.to_lowercase();
    let word = |p: &str| n.match_indices(p).any(|(i, _)| !n[..i].ends_with(char::is_alphanumeric) && !n[i + p.len()..].starts_with(char::is_alphanumeric));
    PARTS.iter().any(|p| word(p)) || n.starts_with("visit ") || n.starts_with("about ") || [".txt", ".url", ".chm", ".html", ".htm", ".pdf", ".rtf", ".md"].iter().any(|e| target.ends_with(e)) || target.starts_with("http") || target.contains("\\ms-playwright\\")
}

/// "Voicemeeter x64" next to "Voicemeeter" says the same thing twice.
fn twin<'a>(name: &'a str, all: &[App]) -> bool {
    [" (x86)", " x64", " (32-bit)", " (WOW)", " (No UAC).", " skinned"].iter().any(|e| name.strip_suffix(e).is_some_and(|n: &'a str| all.iter().any(|a| a.name == n || a.name.strip_prefix(n).is_some_and(|r| r == " (64-bit)" || r == " (X64)"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn kind(name: &str, target: &str) -> &'static str { KINDS[guess("", name, target)].0 }
    #[test]
    fn known_programs() {
        for (name, target, k) in [
            ("Discord Canary", r"c:\users\a\appdata\local\discordcanary\discordcanary.exe", "chat"), ("HeatCord", r"c:\x\heatcord.exe", "chat"), ("Telegram", "", "chat"), ("TeamSpeak 3 Client", "", "chat"),
            ("ROB RUN", "steam://rungameid/4262460", "games"), ("Roblox Player", "", "games"), ("Roblox Studio", "", "make"), ("VALORANT", r"c:\riot games\riot client\riotclientservices.exe", "games"), ("Elden Ring", r"d:\steam\steamapps\common\elden ring\game\eldenring.exe", "games"),
            ("Visual Studio Code", "", "code"), ("Developer PowerShell for VS 2022", r"c:\windows\syswow64\windowspowershell\v1.0\powershell.exe", "code"), ("Windows PowerShell", r"c:\windows\system32\windowspowershell\v1.0\powershell.exe", "windows"),
            ("Event Viewer", r"c:\windows\system32\eventvwr.msc", "windows"), ("Obsidian", "", "work"), ("Steps Recorder", r"c:\windows\system32\psr.exe", "windows"), ("Something New", r"c:\x\new.exe", "other"), ("Command Prompt", r"c:\windows\system32\cmd.exe", "windows"), ("Node.js command prompt", r"c:\windows\system32\cmd.exe", "code"), ("NVIDIA Control Panel", "", "tools"),
            ("8x8 Output Matrix", r"c:\program files (x86)\vb\voicemeeter\voicemeeterbusmatrix8.exe", "media"), ("PuTTYgen", r"c:\program files\putty\puttygen.exe", "code"), ("Thing", r"c:\users\root\desktop\thing.exe", "other"),
        ] { assert_eq!(kind(name, target), k, "{name}"); }
    }
    #[test]
    fn no_apps() {
        for n in ["Uninstall CMake", "PuTTY Web Site", "Read Me", "Git FAQs (Frequently Asked Questions)", "Console RAR manual", "Get Help"] { assert!(clutter(n, ""), "{n}"); }
        for n in ["Helpdesk", "Docker", "Manuskript", "Notepad"] { assert!(!clutter(n, ""), "{n}"); }
    }
    /// Only looks: how the apps of this PC are sorted.
    #[test]
    fn this_pc() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let all = super::super::apps::all();
        for k in 0..=HIDDEN { let l: Vec<&str> = all.iter().filter(|a| of(a) == k).map(|a| a.name.as_str()).collect(); println!("{:>16}: {}", KINDS.get(k).map_or("hidden", |x| x.1), l.join(", ")); }
    }
}
