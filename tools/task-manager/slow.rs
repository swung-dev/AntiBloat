//! Explains in sentences why the PC is slow, based only on measured values.
use super::{data::Snap, table::{self, Group, megabytes, percent, speed}};
use crate::files::list::Drive;

#[derive(Clone, Copy, PartialEq, Debug, PartialOrd, Eq, Ord)]
pub enum How { Bad, Warn, Fine }
#[derive(Clone, PartialEq, Debug)]
pub enum Then { /** Process group */ Show(String), Clean, Place(String), None }
#[derive(Clone, PartialEq, Debug)]
pub struct Said { pub how: How, pub sign: &'static str, pub title: String, pub text: String, pub then: Then }
/// Averages over the last seconds
pub struct Past<'a> { pub cpu: f32, pub disk: f32, pub gpu: f32, pub each: &'a dyn Fn(u32, i64) -> f32 }
pub fn mean(l: &[f32], many: usize) -> f32 { let l = &l[l.len().saturating_sub(many)..]; if l.is_empty() { 0.0 } else { l.iter().sum::<f32>() / l.len() as f32 } }

/// What the processes of Windows are for
pub fn purpose(exe: &str) -> Option<&'static str> {
    Some(match exe.to_lowercase().as_str() {
        "dwm.exe" => "Draws every window on the screen. It works as much as things move: videos, animated wallpapers, meters, games in a window, a fast screen. Windows cannot run without it",
        "csrss.exe" | "smss.exe" | "wininit.exe" => "A core part of Windows. The PC stops without it", "winlogon.exe" | "logonui.exe" => "Signing in and the lock screen", "lsass.exe" => "Checks passwords and rights", "services.exe" => "Starts and stops the services of Windows",
        "svchost.exe" => "A shell for services of Windows. Which ones are listed below", "audiodg.exe" => "Works on all sound. Sound effects and virtual mixers make it busy", "msmpeng.exe" => "Microsoft Defender, checks files for viruses. Windows protects this process, it also stays when the protection is off", "wmiprvse.exe" => "Answers other programs that ask about this PC",
        "searchindexer.exe" | "searchprotocolhost.exe" | "searchfilterhost.exe" => "Reads files so that Windows Search finds them", "system" => "Windows itself and its drivers", "registry" => "Keeps the registry in memory", "memory compression" => "Squeezes memory that is not in use right now. Large numbers are normal",
        "explorer.exe" => "The desktop and the folders of Windows", "ctfmon.exe" => "Keyboard layouts and input", "sihost.exe" | "shellhost.exe" => "Holds parts of the desktop together", "fontdrvhost.exe" => "Draws fonts, kept apart for safety", "conhost.exe" => "The window of a command line program", "spoolsv.exe" => "Printing",
        "defendersessionhelper.exe" | "defenderaiplatformhost.exe" | "mpdefendercoreservice.exe" | "nissrv.exe" => "A part of Microsoft Defender. Windows starts and protects it", "securityhealthservice.exe" | "securityhealthsystray.exe" => "The page and the icon of Windows Security",
        "gamingservices.exe" | "gamingservicesnet.exe" => "For Game Pass and games from the Xbox app. The debloater can remove it", "xboxservice.exe" | "gameinputredistservice.exe" | "gameinputrawinputproxy.exe" => "Controllers and other input for newer games. It came with Gaming Services, and the debloater can stop it",
        "runtimebroker.exe" => "Watches what Store apps may do", "tiworker.exe" | "trustedinstaller.exe" => "Installs updates of Windows", "taskhostw.exe" => "Runs planned tasks of Windows", "dllhost.exe" => "Runs parts of other programs, for example previews",
        _ => return None,
    })
}
/// What busy system processes are doing
fn meaning(g: &Group, s: &Snap) -> Option<&'static str> {
    let is = |n: &str| g.members.iter().any(|m| s.procs[*m].raw.name.eq_ignore_ascii_case(n));
    let serves = |n: &str| g.members.iter().any(|m| s.procs[*m].facts.services.iter().any(|x| x.0.eq_ignore_ascii_case(n)));
    if is("tiworker.exe") || is("trustedinstaller.exe") || serves("wuauserv") || serves("UsoSvc") { Some("Windows is installing or looking for updates. That ends by itself") }
    else if is("msmpeng.exe") { Some("Microsoft Defender is checking files. That ends by itself") }
    else if is("searchindexer.exe") || is("searchprotocolhost.exe") { Some("Windows Search is reading files for its index") }
    else if serves("DoSvc") || serves("BITS") { Some("Windows is loading something in the background") }
    else if serves("SysMain") { Some("Windows is preparing programs that you use often") }
    else if is("compattelrunner.exe") { Some("Windows is collecting telemetry. The debloater can switch that off") }
    else { None }
}
pub fn look(s: &Snap, p: &Past, drives: &[Drive], base: f32) -> Vec<Said> {
    let mut out = vec![];
    let groups: Vec<Group> = table::groups(&s.procs);
    let cpu = |g: &Group| g.members.iter().map(|m| { let r = &s.procs[*m].raw; (p.each)(r.id, r.born) }).sum::<f32>();
    let most = |f: &dyn Fn(&Group) -> f64| groups.iter().map(|g| (f(g), g)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > 0.0);
    let tell = |g: &Group, rest: String| meaning(g, s).map_or(rest.clone(), |m| format!("{rest}. {m}"));
    // Hung windows first
    for g in &groups { if g.members.iter().any(|m| s.procs[*m].hung) { out.push(Said { how: How::Bad, sign: "\u{E7BA}", title: format!("{} does not answer", g.title), text: "It may come back by itself. If not, end it. What is not saved in it is lost then".into(), then: Then::Show(g.key.clone()) }); } }
    let pc = &s.pc;
    if let Some((v, g)) = most(&|g| cpu(g) as f64) {
        let v = v as f32;
        if p.cpu > 0.85 { out.push(Said { how: How::Bad, sign: "\u{E950}", title: "The processor is at its limit".into(), text: tell(g, format!("{} uses {} of it", g.title, percent(v))), then: Then::Show(g.key.clone()) }); }
        else if v > 0.2 { out.push(Said { how: How::Warn, sign: "\u{E950}", title: format!("{} keeps the processor busy", g.title), text: tell(g, format!("{} of all its cores together", percent(v))), then: Then::Show(g.key.clone()) }); }
    }
    // Half a core on a usual PC. It cannot be ended, so say what drives it.
    if let Some(g) = groups.iter().find(|g| g.members.iter().any(|m| s.procs[*m].raw.name.eq_ignore_ascii_case("dwm.exe"))) && cpu(g) > 0.04 && cpu(g) <= 0.2 {
        let ours = s.procs.iter().any(|p| p.raw.name.eq_ignore_ascii_case("hyperdesktop.exe") && p.facts.command.contains("--wallpaper"));
        out.push(Said { how: How::Warn, sign: "\u{E7F4}", title: "Windows draws the screen all the time".into(), text: format!("The Desktop Window Manager uses {}. It only follows what moves: {}videos, meters, games in a window. A lower refresh rate and no transparency effects help", percent(cpu(g)), if ours { "the animated wallpaper of Hyper-Suite, " } else { "" }), then: Then::Show(g.key.clone()) });
    }
    if base > 0.0 && p.cpu > 0.5 && pc.mhz > 0.0 && pc.mhz < base * 0.62 { out.push(Said { how: How::Warn, sign: "\u{E9CA}", title: "The processor holds itself back".into(), text: format!("It runs at {:.1} of {:.1} GHz although there is work. Heat, a battery or a power plan can be the reason", pc.mhz / 1000.0, base / 1000.0), then: Then::None }); }
    let m = &pc.memory;
    if m.total > 0 && let Some((_, g)) = most(&|g| g.sum.memory as f64) {
        let part = m.used as f64 / m.total as f64;
        let mut l: Vec<&Group> = groups.iter().collect();
        l.sort_by_key(|g| std::cmp::Reverse(g.sum.memory));
        let names = l.iter().take(3).map(|g| format!("{} {}", g.title, megabytes(g.sum.memory))).collect::<Vec<_>>().join(", ");
        if part > 0.9 { out.push(Said { how: if part > 0.95 { How::Bad } else { How::Warn }, sign: "\u{E7F1}", title: "The memory is nearly full".into(), text: format!("{} of {} are in use. The most: {names}", megabytes(m.used), megabytes(m.total)), then: Then::Show(g.key.clone()) }); }
        else if g.sum.memory as f64 > m.total as f64 * 0.3 { out.push(Said { how: How::Warn, sign: "\u{E7F1}", title: format!("{} uses {} of {}", g.title, megabytes(g.sum.memory), megabytes(m.total)), text: "There is still room, so this slows nothing down yet".into(), then: Then::Show(g.key.clone()) }); }
    }
    if let Some(d) = pc.disks.iter().max_by(|a, b| a.busy.total_cmp(&b.busy)) && p.disk > 0.8 {
        let (g, v) = most(&|g| g.sum.disk).map_or((None, 0.0), |x| (Some(x.1), x.0));
        let text = g.filter(|_| v > 200e3).map_or("Nobody reads or writes much. A disk that is busy with little can be about to fail, or be an old one".into(), |g| tell(g, format!("{} reads and writes {}", g.title, speed(v))));
        out.push(Said { how: How::Bad, sign: "\u{EDA2}", title: format!("The disk{} is busy all the time", if d.drives.is_empty() { String::new() } else { format!(" {}", d.drives) }), text, then: g.map_or(Then::None, |g| Then::Show(g.key.clone())) });
    }
    if p.gpu > 0.92 && let Some((_, g)) = most(&|g| g.sum.gpu as f64) { out.push(Said { how: How::Warn, sign: "\u{E7F4}", title: "The graphics card is at its limit".into(), text: format!("{} uses {} of it. In a game that is as it should be", g.title, percent(g.sum.gpu)), then: Then::Show(g.key.clone()) }); }
    if let Some(c) = pc.cards.iter().max_by_key(|c| c.heat).filter(|c| c.heat >= 86) { out.push(Said { how: How::Warn, sign: "\u{E9CA}", title: format!("The graphics card is {} degrees hot", c.heat), text: "It gets slower to protect itself. Dust or little air are the usual reasons".into(), then: Then::None }); }
    for d in drives { if d.all > 0 && !d.stick && (d.free as f64) < (d.all as f64 * 0.05).min(12e9) { out.push(Said { how: if d.free < 2_000_000_000 { How::Bad } else { How::Warn }, sign: "\u{EDA2}", title: format!("{} is nearly full", d.name), text: format!("{} are free. Windows and programs need some to work with", crate::files::list::size_text(d.free)), then: if out.iter().any(|s| s.then == Then::Clean) { Then::Place(d.path.to_string_lossy().to_string()) } else { Then::Clean } }); } }
    out.sort_by_key(|s| s.how);
    if out.is_empty() { out.push(Said { how: How::Fine, sign: "\u{E73E}", title: "Nothing unusual".into(), text: "Processor, memory, disks and graphics card have room. If something is slow, it waits for something else: the internet, or itself".into(), then: Then::None }); }
    out
}

#[cfg(test)]
mod tests {
    use super::{super::{data::{Facts, Proc}, machine::{Card, Disk, Machine, Memory}}, *};
    use std::sync::Arc;
    const GB: u64 = 1 << 30;
    fn proc(id: u32, name: &str, memory: u64) -> Proc { Proc { raw: crate::sys::procs::Raw { id, name: name.into(), memory, ..Default::default() }, facts: Arc::new(Facts { title: name.trim_end_matches(".exe").into(), path: format!(r"C:\x\{name}"), ..Default::default() }), ..Default::default() } }
    fn snap(procs: Vec<Proc>) -> Snap { Snap { procs, pc: Machine { memory: Memory { total: 16 * GB, used: 6 * GB, ..Default::default() }, mhz: 3000.0, disks: vec![Disk { drives: "C:".into(), ..Default::default() }], cards: vec![Card { heat: 50, ..Default::default() }], ..Default::default() } } }
    fn all(s: &Snap, cpu: f32, disk: f32, gpu: f32, one: f32) -> Vec<Said> { look(s, &Past { cpu, disk, gpu, each: &|id, _| if id == 1 { one } else { 0.001 } }, &[], 3000.0) }
    #[test]
    fn explains_the_window_manager() {
        let mut s = snap(vec![proc(1, "dwm.exe", GB / 8), proc(2, "Other.exe", GB / 2)]);
        assert!(all(&s, 0.1, 0.0, 0.0, 0.01).iter().all(|x| x.how == How::Fine), "a little is normal");
        let l = all(&s, 0.1, 0.0, 0.0, 0.08);
        assert!(l[0].title.contains("draws the screen") && !l[0].text.contains("Hyper"), "{l:?}");
        let mut own = proc(3, "HyperDesktop.exe", GB / 16);
        Arc::get_mut(&mut own.facts).unwrap().command = "HyperDesktop.exe --wallpaper".into();
        s.procs.push(own);
        assert!(all(&s, 0.1, 0.0, 0.0, 0.08)[0].text.contains("animated wallpaper of Hyper-Suite"), "it also says so when it is us");
        assert!(purpose("XboxService.exe").is_some() && purpose("DWM.exe").is_some() && purpose("svchost.exe").is_some() && purpose("chrome.exe").is_none());
    }
    #[test]
    fn says_what_the_numbers_show() {
        let mut s = snap(vec![proc(1, "Chrome.exe", GB), proc(2, "Other.exe", GB / 2)]);
        let l = all(&s, 0.1, 0.0, 0.0, 0.05);
        assert_eq!((l.len(), l[0].how, l[0].title.as_str()), (1, How::Fine, "Nothing unusual"));
        let l = all(&s, 0.95, 0.0, 0.0, 0.6);
        assert_eq!((l[0].how, l[0].title.as_str(), l[0].text.as_str()), (How::Bad, "The processor is at its limit", "Chrome uses 60 % of it"));
        assert!(matches!(&l[0].then, Then::Show(k) if k.contains("chrome")));
        assert_eq!(all(&s, 0.3, 0.0, 0.0, 0.25)[0].title, "Chrome keeps the processor busy");
        s.pc.memory.used = 15 * GB + GB / 2;
        assert!(all(&s, 0.1, 0.0, 0.0, 0.0)[0].text.contains("Chrome 1.00 GB, Other 512 MB"));
        s.pc.memory.used = 6 * GB;
        s.procs[0].raw.memory = 5 * GB;
        assert_eq!(all(&s, 0.1, 0.0, 0.0, 0.0)[0].title, "Chrome uses 5.00 GB of 16.00 GB");
        s.procs[0].raw.memory = GB;
        assert!(all(&s, 0.1, 0.95, 0.0, 0.0)[0].text.starts_with("Nobody reads"));
        let mut u = proc(1, "TiWorker.exe", GB); u.disk = 40e6;
        s.procs[0] = u;
        let l = all(&s, 0.1, 0.95, 0.0, 0.0);
        assert!(l[0].title.contains("C:") && l[0].text.contains("TiWorker reads and writes 38.1 MB/s. Windows is installing"), "{}", l[0].text);
        s.procs[1].hung = true;
        assert_eq!(all(&s, 0.95, 0.95, 0.0, 0.6)[0].title, "Other does not answer");
        s.pc.mhz = 1200.0;
        assert!(all(&s, 0.6, 0.0, 0.0, 0.0).iter().any(|x| x.title.contains("holds itself back")));
        assert!((mean(&[1.0, 0.0, 0.0], 2) - 0.0).abs() < 1e-6 && mean(&[], 5) == 0.0);
    }
    #[test]
    fn drives_that_are_full() {
        let d = |free: u64, stick: bool| Drive { path: "C:\\".into(), name: "Windows (C:)".into(), free, all: 500_000_000_000, stick };
        let s = snap(vec![proc(1, "a.exe", 1)]);
        let one = |d: Drive| look(&s, &Past { cpu: 0.0, disk: 0.0, gpu: 0.0, each: &|_, _| 0.0 }, &[d], 0.0).remove(0);
        assert_eq!((one(d(9_000_000_000, false)).how, one(d(1_000_000_000, false)).how, one(d(60_000_000_000, false)).how, one(d(0, true)).how), (How::Warn, How::Bad, How::Fine, How::Fine));
    }
}
