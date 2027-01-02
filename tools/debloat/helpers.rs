//! Services and scheduled tasks that other programs have left running: which of them this PC does not need, and why.
//! Those of Windows stand in the catalogue. Protection, drivers, guards of games and what keeps a browser safe are never offered.
//! The engine asks `step` again with its own rights, so nobody can have it switch off anything that is not offered here.
use super::{catalog::Step, never};
use crate::{sys::{apps, procs::Lister, reg::{self, Root}, stats}, tasks::services::{self, Service}};
use std::{collections::{BTreeMap, HashMap}, path::Path};
use windows::{Win32::System::TaskScheduler::*, core::{BSTR, Interface}};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Need { Nobody, Yours }
#[derive(Clone, PartialEq, Debug)]
pub struct Helper { /** "service:Name" or "task:\Path", also in the journal */ pub id: String, pub title: String, pub maker: String, pub why: String, pub need: Need, pub memory: u64, pub step: Step }

/// What the judgement needs to know about this PC
struct Pc { laptop: bool, /** One of the mods of Windhawk is switched on */ mods: bool }

const MANUAL: u32 = 3;
const OFF: u32 = 4;
const GONE: &str = "Its program is no longer on this PC";
const UPDATES: &str = "Only looks for new versions in the background. The program can do that when you open it";
const MAKER: &str = "Collects data about this PC for its maker, or offers its services";
const STARTS: &str = "Its program starts it when it is needed";
const AWAY: &str = "Lets somebody use this PC from another place. Leave it on only if you do that";
enum Say { /** Not offered: something would stop working, or be less safe */ Stays, Nobody(&'static str), Yours(&'static str), /** Heat and power of laptops */ Heat, Windhawk }
use Say::*;
/// Beginnings of the names of services, lower case. The first one that fits counts.
const KNOWN: &[(&[&str], Say)] = &[
    // Graphics, sound, guards of games, VPN, and what a mouse or headset does not work without
    (&["nvdisplay", "amd external", "amd crash", "igfx", "igcc", "intelgraphics", "rtkaud", "rtkbt", "waves", "dolby", "nahimic", "vgc", "easyanticheat", "beservice", "faceit", "eaanticheat", "mullvad", "nordvpn", "protonvpn", "expressvpn", "wireguard", "openvpn", "ovpn", "viscosity", "tailscale", "cloudflarewarp", "zerotier", "lghub", "wudfhost", "synaptics", "syntp", "elan"], Stays),
    // New versions of a browser close holes
    (&["brave", "google", "gupdate", "edgeupdate", "microsoftedge", "mozillamaintenance", "opera", "vivaldi"], Stays),
    (&["avast", "avg", "mcafee", "mfe", "norton", "ekrn", "avp", "klvss", "vsserv", "bdredline", "mbam", "wrsvc", "sophos", "sentinel", "csfalcon"], Stays),
    (&["windhawk"], Windhawk),
    (&["ipfsvc", "esifsvc", "dptf", "intel(r) dynamic tuning", "intel(r) innovation platform"], Heat),
    (&["nvtelemetry", "systemusagereport", "esrv_svc", "intel(r) sur", "hptouchpointanalytics", "hpdiags", "ddvdata", "ddvrules", "ddvcollector", "supportassist", "dell supportassist", "dellclientmanagement", "imcontroller", "asussystemanalysis", "asussystemdiagnosis", "agsservice", "agmservice", "adobe genuine"], Nobody(MAKER)),
    (&["intel(r) platform license", "intel(r) capability licensing", "eabackground", "origin ", "epiconline", "galaxyclient", "galaxycommunication", "rockstar", "steam client", "bluestacks", "bsthd"], Nobody(STARTS)),
    (&["adobearm"], Yours("Keeps Adobe Reader up to date. Without it you have to look for new versions yourself, and old ones have known holes")),
    (&["everything"], Yours("Fast search for files, also in Files of Hyper-Suite")),
    (&["sshd", "teamviewer", "anydesk", "rustdesk", "chromoting", "parsec", "sunshine", "logmein", "splashtop", "vncserver", "tvnserver", "uvnc"], Yours(AWAY)),
    (&["bonjour", "apple mobile", "ipod"], Yours("For iPhones, iTunes and printers of Apple in your network")),
    (&["mysql", "postgres", "mssql", "sqlagent", "mongodb", "redis", "mariadb", "apache", "nginx", "w3svc"], Yours("A database or a server. Only somebody who builds programs needs it")),
    (&["vmware", "vmusb", "vmnat", "vbox", "com.docker"], Yours("For virtual PCs. Without it they start more slowly or not at all until you switch it on")),
    (&["wsl"], Yours("For Linux inside of Windows")),
    (&["coworkvm"], Yours("The virtual PC in which Claude works. The app needs it for that")),
    (&["nvcontainer", "fvsvc"], Yours("The app of NVIDIA with its overlay and recording. The driver works without it")),
    (&["razer", "rz", "corsair", "icue", "steelseries", "asus", "armoury", "rog live", "msi_", "msi ", "gigabyte", "hpapp", "hpnetwork", "hpsys", "hpomen", "lenovo", "udcservice"], Yours("Lights, keys and extras of a device. It can lose its settings without it")),
];

/// `None`: is not offered
fn judge(s: &Service, exe: &str, maker: &str, there: bool, pc: &Pc) -> Option<(Need, String, u32)> {
    let name = s.name.to_lowercase();
    // One that waits until somebody needs it costs nothing
    if never::service(&s.name) || !(s.start == "Automatic" || s.runs && s.start == "Manual") { return None; }
    if !there { return Some((Need::Nobody, GONE.into(), OFF)); }
    if let Some((_, say)) = KNOWN.iter().find(|k| k.0.iter().any(|b| name.starts_with(b) || s.title.to_lowercase().starts_with(b))) {
        return match say {
            Stays => None,
            Nobody(why) => Some((Need::Nobody, (*why).into(), MANUAL)),
            Yours(why) => Some((Need::Yours, (*why).into(), MANUAL)),
            Heat => (!pc.laptop).then(|| (Need::Nobody, "Controls heat and power of laptops. This PC has no battery".into(), OFF)),
            Windhawk if pc.mods => Some((Need::Yours, "Your mods of Windows need it".into(), MANUAL)),
            Windhawk => Some((Need::Nobody, "None of its mods is switched on, and it still loads itself into every program".into(), MANUAL)),
        };
    }
    if s.start != "Automatic" { return None; }
    if [&name, &s.title.to_lowercase(), &exe.to_lowercase()].iter().any(|t| t.contains("update")) { return Some((Need::Yours, UPDATES.into(), MANUAL)); }
    Some((Need::Yours, if maker.is_empty() { "Starts with Windows, and nobody has put a name into it. If you do not know it, look at its folder first".into() } else { format!("Starts with Windows and belongs to {maker}. After this it only runs when something asks for it") }, MANUAL))
}

/// The program of a service or task: whole, without marks and variables. Empty if that cannot be said.
fn program(command: &str) -> String {
    let c = crate::settings::split(command).0;
    let c = c.strip_prefix(r"\??\").unwrap_or(&c).to_string();
    let c = if let Some(r) = c.strip_prefix('%') && let Some((v, rest)) = r.split_once('%') { std::env::var(v).map(|v| v + rest).unwrap_or_default() } else { c };
    if c.as_bytes().get(1..3) == Some(br":\") { c } else { String::new() }
}
/// A drive that is not plugged in is no program that is gone
fn there(exe: &str) -> bool { exe.is_empty() || Path::new(exe).exists() || !Path::new(&exe[..3]).exists() }

fn pc() -> Pc {
    const MODS: &str = r"SOFTWARE\Windhawk\Engine\Mods";
    Pc { laptop: stats::battery().is_some(), mods: reg::keys(Root::Machine, MODS).iter().any(|m| reg::dword(Root::Machine, &format!(r"{MODS}\{m}"), "Disabled").unwrap_or(0) == 0) }
}

/// Needs COM
pub fn list() -> Vec<Helper> {
    let (pc, windows) = (pc(), std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase());
    let memory: HashMap<u32, u64> = Lister::default().read().into_iter().map(|p| (p.id, p.memory)).collect();
    let mut makers: BTreeMap<String, String> = BTreeMap::new();
    let mut l = vec![];
    for s in services::all(&[]) {
        let (exe, low) = { let e = program(&s.path); let l = e.to_lowercase(); (e, l) };
        // A part of Windows. Drivers bring programs of their own into its folder.
        if exe.is_empty() || low.starts_with(&windows) && !low.contains(r"\driverstore\") { continue; }
        let here = there(&exe);
        let maker = makers.entry(low).or_insert_with(|| apps::told(&exe, "CompanyName").unwrap_or_default()).clone();
        if here && maker.starts_with("Microsoft") && !s.name.to_lowercase().starts_with("wsl") { continue; }
        if let Some((need, why, start)) = judge(&s, &exe, &maker, here, &pc) { l.push(Helper { id: format!("service:{}", s.name), title: s.title.clone(), maker, why, need, memory: if s.runs { memory.get(&s.id).copied().unwrap_or(0) } else { 0 }, step: Step::Service { name: s.name, start } }); }
    }
    if let Ok(r) = super::keep::root() { tasks(&r, 0, &mut l); }
    l.sort_by_key(|h| (h.need, std::cmp::Reverse(h.memory), h.title.to_lowercase()));
    l
}
/// Of tasks only those are offered whose program is gone, or that do nothing but look for new versions
fn tasks(f: &ITaskFolder, deep: u8, l: &mut Vec<Helper>) {
    unsafe {
        if let Ok(all) = f.GetTasks(0) { for n in 1..=all.Count().unwrap_or(0) {
            let Ok(t) = all.get_Item(&windows::Win32::System::Variant::VARIANT::from(n)) else { continue };
            let (path, on) = (String::from_utf16_lossy(&t.Path().unwrap_or_default()), t.Enabled().is_ok_and(|e| e.as_bool()));
            let run = || -> windows::core::Result<String> { let a = t.Definition()?.Actions()?.get_Item(1)?.cast::<IExecAction>()?; let mut p = BSTR::new(); a.Path(&mut p)?; Ok(String::from_utf16_lossy(&p)) };
            if let Some((why, title)) = on.then(|| run().ok()).flatten().and_then(|c| idle_task(&path, &program(&c), there)) { l.push(Helper { id: format!("task:{path}"), title, maker: String::new(), why: why.into(), need: Need::Nobody, memory: 0, step: Step::Task(path) }); }
        } }
        if deep < 3 && let Ok(all) = f.GetFolders(0) { for n in 1..=all.Count().unwrap_or(0) { if let Ok(f) = all.get_Item(&windows::Win32::System::Variant::VARIANT::from(n)) && !f.Path().is_ok_and(|p| String::from_utf16_lossy(&p).eq_ignore_ascii_case(r"\Microsoft")) { tasks(&f, deep + 1, l); } } }
    }
}
fn idle_task(path: &str, exe: &str, there: impl Fn(&str) -> bool) -> Option<(&'static str, String)> {
    let (name, low) = (path.rsplit('\\').next().unwrap_or(path), path.to_lowercase());
    if low.starts_with(r"\microsoft\") || never::task(path) || ["hyper", "antibloat"].iter().any(|b| name.to_lowercase().starts_with(b)) { return None; }
    if !exe.is_empty() && !there(exe) { return Some((GONE, short(name))); }
    let all = format!("{low} {}", exe.to_lowercase());
    (["update", "nvtmrep"].iter().any(|w| low.contains(w)) && !["brave", "google", "chrome", "edge", "mozilla", "firefox", "opera", "vivaldi", "onedrive", "nvprofile", "driver", "defender", "antivirus"].iter().any(|w| all.contains(w))).then(|| (UPDATES, short(name)))
}

/// "BraveUpdateTaskUserS-1-5-21-..Core{6CE3..}": people do not need the numbers
fn short(name: &str) -> String { let n = name.split('{').next().unwrap_or(name); let n = n.find("S-1-").map_or(n, |i| &n[..i]).trim_end_matches(['-', '_', ' ', '.']); if n.is_empty() { name.into() } else { n.into() } }

/// What the engine does for one of them: only if it is still offered
pub fn step(id: &str, all: &[Helper]) -> Option<(String, Step)> { all.iter().find(|h| h.id == id).map(|h| (h.title.clone(), h.step.clone())) }
/// The name in History, also after it is no longer offered
pub fn name(id: &str) -> Option<&str> { id.strip_prefix("service:").or_else(|| id.strip_prefix("task:").map(|t| { let n = t.rsplit('\\').next().unwrap_or(t); let end = n.find("S-1-").or(n.find('{')).filter(|i| *i > 0).unwrap_or(n.len()); &n[..end] })) }

#[cfg(test)]
pub fn stand_in() -> Vec<Helper> {
    let h = |name: &str, title: &str, maker: &str, need, why: &str, mb: u64| Helper { id: format!("service:{name}"), title: title.into(), maker: maker.into(), why: why.into(), need, memory: mb << 20, step: Step::Service { name: name.into(), start: MANUAL } };
    vec![h("Windhawk", "Windhawk", "Ramen Software", Need::Nobody, "None of its mods is switched on, and it still loads itself into every program", 9), h("ipfsvc", "Intel(R) Innovation Platform Framework Service", "Intel Corporation", Need::Nobody, "Controls heat and power of laptops. This PC has no battery", 8), Helper { id: r"task:\Old\Old one".into(), title: "Old one".into(), maker: String::new(), why: GONE.into(), need: Need::Nobody, memory: 0, step: Step::Task(r"\Old\Old one".into()) }, h("Everything", crate::monkey::ODD[9], "voidtools", Need::Yours, "Fast search for files, also in Files of Hyper-Suite", 5)]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn service(name: &str, title: &str, start: &'static str, runs: bool) -> Service { Service { name: name.into(), title: title.into(), start, runs, ..Default::default() } }
    #[test]
    fn judges_by_what_is_on_this_pc() {
        let (desk, laptop) = (Pc { laptop: false, mods: false }, Pc { laptop: true, mods: true });
        let j = |name: &str, title: &str, pc: &Pc| judge(&service(name, title, "Automatic", true), r"C:\x\a.exe", "Somebody", true, pc).map(|j| (j.0, j.2));
        for (name, on_desk, on_laptop) in [("ipfsvc", Some((Need::Nobody, OFF)), None), ("Windhawk", Some((Need::Nobody, MANUAL)), Some((Need::Yours, MANUAL)))] { assert_eq!((j(name, name, &desk), j(name, name, &laptop)), (on_desk, on_laptop), "{name}"); }
        // Never offered: protection, drivers, guards of games, the VPN, what keeps a browser safe, and what a mouse needs
        for n in ["WinDefend", "NVDisplay.ContainerLocalSystem", "RtkAudioUniversalService", "vgc", "EasyAntiCheat_EOS", "MullvadVPN", "brave", "GoogleUpdaterService160.0.8193.0", "edgeupdate", "MozillaMaintenance", "LGHUBUpdaterService", "MBAMService"] { assert_eq!(j(n, n, &desk), None, "{n}"); }
        assert_eq!((j("Tool", "Tool", &desk), j("FooUpdateService", "Foo", &desk), j("sshd", "OpenSSH", &desk)), (Some((Need::Yours, MANUAL)), Some((Need::Yours, MANUAL)), Some((Need::Yours, MANUAL))));
        // One that only waits is left alone, and one without a program goes, whatever its name is
        assert!(judge(&service("Razer Elevation Service", "", "Manual", false), r"C:\x\a.exe", "", true, &desk).is_none() && judge(&service("Tool", "", "Disabled", false), r"C:\x\a.exe", "", false, &desk).is_none());
        assert_eq!(judge(&service("Tool", "", "Automatic", false), r"C:\x\a.exe", "", false, &desk).map(|j| (j.0, j.2)), Some((Need::Nobody, OFF)));
    }
    #[test]
    fn tasks_that_do_nothing_here() {
        let t = |path: &str, exe: &str, is: bool| idle_task(path, exe, |_| is).map(|t| t.1);
        assert_eq!((t(r"\Seelen\Seelen UI Service", r"C:\x\slu.exe", false).as_deref(), t(r"\EqualizerAPOUpdateChecker", r"C:\x\UpdateChecker.exe", true).as_deref()), (Some("Seelen UI Service"), Some("EqualizerAPOUpdateChecker")));
        for (p, e) in [(r"\G435KeepAwake", r"C:\x\G435KeepAwake.exe"), (r"\BraveSoftwareUpdateTaskUserS-1", r"C:\x\BraveUpdate.exe"), (r"\Hyper Screen", r"C:\x\a.exe"), (r"\Microsoft\Windows\WindowsUpdate\x", r"C:\x\a.exe")] { assert_eq!(t(p, e, true), None, "{p}"); }
        assert_eq!((t(r"\BraveSoftwareUpdateTaskUserS-1-5-21-14Core{6CE3}", r"C:\x\b.exe", false).as_deref(), name(r"task:\BraveSoftwareUpdateTaskUserS-1-5-21-14Core{6CE3}")), (Some("BraveSoftwareUpdateTaskUser"), Some("BraveSoftwareUpdateTaskUser")));
        assert!(t(r"\Hyper Keep", r"C:\x\a.exe", false).is_none() && t(r"\Microsoft\Office\x", r"C:\x\a.exe", false).is_none());
    }
    #[test]
    fn programs_and_names() {
        assert_eq!([r#""C:\Program Files\A b\c.exe" -service"#, r"C:\x\y.exe /svc", r"\??\C:\x\y.exe", "svchost", r"%NoSuchVariable%\a.exe"].map(program), [r"C:\Program Files\A b\c.exe", r"C:\x\y.exe", r"C:\x\y.exe", "", ""]);
        assert!(there("") && there(r"C:\Windows\explorer.exe") && !there(r"C:\no such folder\a.exe"));
        assert_eq!([name("service:Windhawk"), name(r"task:\Seelen\Seelen UI Service"), name("ads.start")], [Some("Windhawk"), Some("Seelen UI Service"), None]);
        let l = stand_in();
        assert!(step("service:Windhawk", &l).is_some() && step("service:WinDefend", &l).is_none());
    }
    /// Read only: what this PC would be offered
    #[test]
    #[ignore = "a look at this PC"]
    fn what_helps_nobody_here() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        for h in list() { println!("{:?} | {} | {} | {} MB | {} | {:?}", h.need, h.title, h.maker, h.memory >> 20, h.why, h.step); }
        println!("{:?}", t.elapsed());
    }
}
