//! Programs that start with Windows, and the switch Task Manager uses for them.
use super::steps::Whom;
use crate::sys::{apps, reg::{self, Raw, Root}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Place { UserRun, MachineRun, MachineRun32, UserFolder, MachineFolder }
#[derive(Clone, Debug)]
pub struct Program { pub name: String, /** The name as people know it. */ pub title: String, pub command: String, pub place: Place, pub on: bool }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Change { pub name: String, pub place: Place, pub on: bool }

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const SWITCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
impl Place {
    pub fn machine(self) -> bool { !matches!(self, Place::UserRun | Place::UserFolder) }
    fn root(self) -> Root { if self.machine() { Root::Machine } else { Root::User } }
    fn switch(self) -> String { format!(r"{SWITCH}\{}", match self { Place::UserRun | Place::MachineRun => "Run", Place::MachineRun32 => "Run32", _ => "StartupFolder" }) }
}

/// "net.mullvad.vpn" is Mullvad VPN, "DiscordCanary" is Discord Canary, but "NetLimiter" stays as it is: the program has to agree.
fn title(name: &str, command: &str) -> String {
    let n = name.trim_end_matches(".lnk");
    if let Some(n) = n.strip_prefix("electron.app.") { return n.into(); }
    let exe = crate::settings::split(command).0;
    if !n.contains(' ') && n.split('.').count() > 2 && !exe.is_empty() { return apps::name_of(&exe); }
    // Some are started by a helper that gets the real program as a word
    let bare = |s: &str| s.to_lowercase().replace(' ', "");
    let l: Vec<&str> = std::iter::once(exe.as_str()).chain(command.split_whitespace().filter(|w| w.to_lowercase().ends_with(".exe"))).collect();
    let stem = |e: &&str| apps::spaced(&std::path::Path::new(e).file_stem().unwrap_or_default().to_string_lossy());
    l.iter().map(|e| apps::name_of(e)).chain(l.iter().map(stem)).find(|t| bare(t) == bare(n)).unwrap_or_else(|| n.into())
}

pub fn list() -> Vec<Program> {
    let on = |p: Place, n: &str| reg::read(p.root(), &p.switch(), n).is_none_or(|r| r.data.first().is_none_or(|b| b & 1 == 0));
    let mut l = vec![];
    for (place, root, path) in [(Place::UserRun, Root::User, RUN), (Place::MachineRun, Root::Machine, RUN), (Place::MachineRun32, Root::Machine, RUN32)] {
        for name in reg::values(root, path) { if name.is_empty() { continue; } let command = reg::string(root, path, &name).unwrap_or_default(); l.push(Program { on: on(place, &name), title: title(&name, &command), name, command, place }); }
    }
    for (place, var, rest) in [(Place::UserFolder, "APPDATA", r"Microsoft\Windows\Start Menu\Programs\Startup"), (Place::MachineFolder, "ProgramData", r"Microsoft\Windows\Start Menu\Programs\Startup")] {
        for f in std::fs::read_dir(std::path::PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") { continue; }
            l.push(Program { on: on(place, &name), title: title(&name, ""), command: f.path().to_string_lossy().to_string(), name, place });
        }
    }
    l.sort_by_key(|p| p.title.to_lowercase());
    l
}

/// Only for programs that are in the list. The program itself is not touched, only the switch next to it.
pub fn set(c: &Change, _whom: &Whom) -> Result<(), String> {
    if !list().iter().any(|p| p.name == c.name && p.place == c.place) { return Err("not in the list".into()); }
    let mut data = vec![if c.on { 2u8 } else { 3 }, 0, 0, 0];
    data.extend(if c.on { [0u8; 8] } else { let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).to_le_bytes() });
    reg::write(c.place.root(), &c.place.switch(), &c.name, &Raw { kind: 3, data }).map(|_| ()).map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_people_know() {
        for (name, command, want) in [("DiscordCanary", r#""C:\nowhere\Update.exe" --processStart DiscordCanary.exe"#, "Discord Canary"), ("NetLimiter", r"C:\nowhere\NLClientApp.exe /tray", "NetLimiter"), ("electron.app.BlueStacks Services", "", "BlueStacks Services"), ("LGHUB", "", "LGHUB"), ("My tool.lnk", "", "My tool"), ("com.maker.tool", r#""C:\nowhere\GoodTool.exe" --hidden"#, "Good Tool")] { assert_eq!(super::title(name, command), want); }
    }
}
