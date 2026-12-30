//! The shells of this PC, and how each is started.
use crate::sys::reg::{self, Root};
use std::path::PathBuf;

#[derive(Clone, PartialEq, Debug)]
pub struct Shell { pub name: String, pub command: String, /** Icon file */ pub icon: String, /** Folder it begins in, empty: the user's */ pub home: String, kind: Kind }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Cmd, Power, Linux, Other }

fn env(n: &str) -> PathBuf { PathBuf::from(std::env::var_os(n).unwrap_or_default()) }
fn quoted(p: &std::path::Path) -> String { format!("\"{}\"", p.display()) }
/// The best one first. `own`: name and command of those the user has added.
pub fn all(own: &[(String, String)]) -> Vec<Shell> {
    let system = env("SystemRoot").join("System32");
    let mut l = vec![];
    let mut add = |name: &str, p: PathBuf, args: &str, kind| if std::fs::symlink_metadata(&p).is_ok() { l.push(Shell { name: name.into(), command: format!("{}{args}", quoted(&p)), icon: p.display().to_string(), home: String::new(), kind }); true } else { false };
    let _ = add("PowerShell", env("ProgramFiles").join(r"PowerShell\7\pwsh.exe"), " -NoLogo", Kind::Power) || add("PowerShell", env("LOCALAPPDATA").join(r"Microsoft\WindowsApps\pwsh.exe"), " -NoLogo", Kind::Power);
    add("Windows PowerShell", system.join(r"WindowsPowerShell\v1.0\powershell.exe"), " -NoLogo", Kind::Power);
    add("Command Prompt", system.join("cmd.exe"), "", Kind::Cmd);
    let git = [Root::Machine, Root::User].iter().find_map(|r| reg::string(*r, r"SOFTWARE\GitForWindows", "InstallPath")).map_or_else(|| env("ProgramFiles").join("Git"), PathBuf::from);
    add("Git Bash", git.join(r"bin\bash.exe"), " -i -l", Kind::Other);
    add("Nushell", env("LOCALAPPDATA").join(r"Programs\nu\bin\nu.exe"), "", Kind::Other);
    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    for k in reg::keys(Root::User, LXSS) { if let Some(n) = reg::string(Root::User, &format!(r"{LXSS}\{k}"), "DistributionName").filter(|n| !n.starts_with("docker-desktop") && !n.contains('"')) { l.push(Shell { command: format!("{} -d \"{n}\"", quoted(&system.join("wsl.exe"))), icon: system.join("wsl.exe").display().to_string(), name: n, home: "~".into(), kind: Kind::Linux }); } }
    l.extend(own.iter().filter(|o| !o.1.trim().is_empty()).map(|(n, c)| Shell { name: if n.is_empty() { c.clone() } else { n.clone() }, command: c.clone(), icon: crate::settings::split(c).0, home: String::new(), kind: Kind::Other }));
    l
}
/// So that a new tab knows the folder: the shell says it with each prompt, and otherwise looks as its owner made it
const TELLS: &str = "$global:__p=$function:prompt;function global:prompt{$l=$executionContext.SessionState.Path.CurrentLocation;if($l.Provider.Name -eq 'FileSystem'){[Console]::Write([char]27+']9;9;'+$l.ProviderPath+[char]27+'\\')};& $global:__p}";
impl Shell {
    pub fn plain(command: &str) -> Shell { Shell { name: command.into(), command: command.into(), icon: String::new(), home: String::new(), kind: Kind::Other } }
    /// Command line, folder and what stands in its surroundings
    pub fn begins(&self, folder: Option<&str>) -> (String, String, Vec<(&'static str, &'static str)>) {
        let home = env("USERPROFILE").display().to_string();
        let mut more = vec![("COLORTERM", "truecolor"), ("TERM_PROGRAM", "BloatTerm"), ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"))];
        let at = folder.filter(|f| std::path::Path::new(f).is_dir()).map(String::from);
        let command = match self.kind {
            Kind::Power => format!("{} -NoExit -Command \"{TELLS}\"", self.command),
            Kind::Cmd => { if std::env::var_os("PROMPT").is_none_or(|p| p == "$P$G") { more.push(("PROMPT", "$E]9;9;$P$E\\$P$G")); } self.command.clone() }
            Kind::Linux => { more.push(("WSLENV", "COLORTERM:TERM_PROGRAM")); if folder.is_none() { format!("{} --cd ~", self.command) } else { self.command.clone() } }
            Kind::Other => self.command.clone(),
        };
        (command, at.unwrap_or(home), more)
    }
}

#[derive(Default, PartialEq, Debug)]
pub struct Old { pub font: String, pub letters: Option<u32>, pub shell: String, pub own: Vec<(String, String)> }
pub fn from_windows_terminal() -> Option<Old> {
    if crate::DRY { return None; }
    ["Microsoft.WindowsTerminal_8wekyb3d8bbwe", "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe"].iter().find_map(|p| old(&std::fs::read_to_string(env("LOCALAPPDATA").join("Packages").join(p).join(r"LocalState\settings.json")).ok()?))
}
/// Its settings are JSON with remarks
fn old(s: &str) -> Option<Old> {
    let (mut plain, mut text, mut last) = (String::new(), false, ' ');
    let mut c = s.trim_start_matches('\u{FEFF}').chars().peekable();
    while let Some(x) = c.next() {
        if !text && x == '/' && c.peek() == Some(&'/') { while c.peek().is_some_and(|x| *x != '\n') { c.next(); } continue; }
        if !text && x == '/' && c.peek() == Some(&'*') { let mut was = ' '; for x in c.by_ref() { if was == '*' && x == '/' { break; } was = x; } continue; }
        if x == '"' && last != '\\' { text = !text; }
        last = if last == '\\' && x == '\\' { ' ' } else { x };
        plain.push(x);
    }
    let v: serde_json::Value = serde_json::from_str(&plain).ok()?;
    let p = &v["profiles"];
    let list: Vec<&serde_json::Value> = p["list"].as_array().or(p.as_array())?.iter().collect();
    let word = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let usual = list.iter().find(|x| x["guid"] == v["defaultProfile"] || x["name"] == v["defaultProfile"]);
    let font = |v: &serde_json::Value| Some(word(&v["font"], "face")).filter(|f| !f.is_empty()).or(Some(word(v, "fontFace")).filter(|f| !f.is_empty()));
    let size = |v: &serde_json::Value| v["font"]["size"].as_f64().or(v["fontSize"].as_f64()).map(|n| n as u32).filter(|n| (6..=40).contains(n));
    // Those that Windows Terminal has found by itself we find as well
    let own = list.iter().filter(|x| x["hidden"] != true && x["source"].is_null()).map(|x| (word(x, "name"), word(x, "commandline"))).filter(|(_, c)| !c.is_empty() && !["powershell.exe", "cmd.exe"].iter().any(|k| c.to_lowercase().ends_with(k))).collect();
    Some(Old { font: usual.and_then(|u| font(u)).or(font(&p["defaults"])).unwrap_or_default(), letters: usual.and_then(|u| size(u)).or(size(&p["defaults"])), shell: usual.map_or(String::new(), |u| word(u, "name")), own })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_over_windows_terminal() {
        let o = old(r#"{ // what I like
            "defaultProfile": "{b}", /* the "other" one */ "profiles": { "defaults": { "font": { "face": "Hack", "size": 11 } },
            "list": [ { "guid": "{a}", "name": "Windows PowerShell", "commandline": "%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe" }, { "guid": "{b}", "name": "PowerShell", "source": "Windows.Terminal.PowershellCore", "font": { "size": 13 } }, { "guid": "{c}", "name": "Mine // really", "commandline": "C:\\tools\\nu.exe" } ] } }"#).unwrap();
        assert_eq!(o, Old { font: "Hack".into(), letters: Some(13), shell: "PowerShell".into(), own: vec![("Mine // really".into(), r"C:\tools\nu.exe".into())] });
        assert!(old("{").is_none() && old("{}").is_none());
    }
    #[test]
    fn finds_what_is_there() {
        let l = all(&[("Mine".into(), "cmd.exe /k dir".into()), (String::new(), " ".into())]);
        assert!(l.iter().any(|s| s.name == "Command Prompt") && l.iter().any(|s| s.name == "Windows PowerShell"));
        assert_eq!(l.last().unwrap().name, "Mine");
        let cmd = l.iter().find(|s| s.name == "Command Prompt").unwrap();
        assert_eq!(cmd.begins(Some(r"C:\Windows")).1, r"C:\Windows");
        assert_eq!(cmd.begins(Some(r"C:\not there")).1, std::env::var("USERPROFILE").unwrap());
        // A quote inside would end the command too early
        assert!(!TELLS.contains('"'));
    }
}
