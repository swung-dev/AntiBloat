//! What a program has left behind after its own uninstaller was there. Each line says why it is thought to belong to it. Only what lies in its own install folder or points into it is sure.
use super::startup::{self, Program};
use crate::sys::reg::{self, Root};
use std::path::{Path, PathBuf};

/// A program as Windows had it in its list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known { pub title: String, pub maker: String, pub folder: Option<PathBuf>, /** Its entry in the list, to see whether it is still there. */ pub entry: String }
#[derive(Clone, Debug, PartialEq)]
pub enum What { Folder(PathBuf), Link(PathBuf), /** Its line in autostart, by name. */ Start(String), /** A key of this user. */ Key(String), /** Only said: this needs an administrator and a second look. */ Service(String) }
#[derive(Clone, Debug, PartialEq)]
pub struct Left { pub what: What, pub why: String, pub sure: bool, pub size: u64 }
/// Where programs live, where they keep their things, and where their shortcuts are.
pub struct Places { pub programs: Vec<PathBuf>, pub data: Vec<PathBuf>, pub links: Vec<PathBuf>, /** Nothing in or above these is ever touched. */ pub never: Vec<PathBuf> }
impl Places {
    pub fn real() -> Places {
        let v = |n: &str| std::env::var_os(n).map(PathBuf::from);
        let l = |x: &[Option<PathBuf>]| x.iter().flatten().cloned().collect::<Vec<_>>();
        let (roam, local, all) = (v("APPDATA"), v("LOCALAPPDATA"), v("ProgramData"));
        Places {
            programs: l(&[v("ProgramFiles"), v("ProgramFiles(x86)"), local.as_ref().map(|p| p.join("Programs"))]),
            data: l(&[roam.clone(), local.clone(), all.clone()]),
            links: l(&[roam.map(|p| p.join(r"Microsoft\Windows\Start Menu\Programs")), all.map(|p| p.join(r"Microsoft\Windows\Start Menu\Programs")), v("USERPROFILE").map(|p| p.join("Desktop")), v("PUBLIC").map(|p| p.join("Desktop"))]),
            never: l(&[v("SystemRoot"), v("USERPROFILE")]),
        }
    }
}
fn low(p: &Path) -> String { p.to_string_lossy().trim_end_matches('\\').to_lowercase() }
/// `a` is `b` or lies in it.
fn within(a: &Path, b: &Path) -> bool { let (a, b) = (low(a), low(b)); a == b || a.starts_with(&(b + "\\")) }
/// Whether a folder belongs to one program alone. Whatever is shared, linked, or a place where others live as well does not.
fn own(p: &Path, others: &[Known], at: &Places) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if !m.is_dir() || m.file_attributes() & 0x400 != 0 || !p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return false; }
    // At least two names below the drive, and never one of the places themselves or something above them
    if p.components().count() < 4 && !at.programs.iter().any(|r| p.parent().is_some_and(|d| low(d) == low(r))) { return false; }
    let shared = ["common files", "windowsapps", "modifiablewindowsapps", "microsoft", "windows nt", "windows defender", "internet explorer", "reference assemblies", "package cache"];
    if p.file_name().is_none_or(|n| shared.contains(&n.to_string_lossy().to_lowercase().as_str())) { return false; }
    if at.programs.iter().chain(&at.data).chain(&at.links).chain(&at.never).any(|r| within(r, p)) { return false; }
    // Inside the user's own folder only below the places for programs and their data
    if at.never.iter().any(|n| within(p, n)) && !at.programs.iter().chain(&at.data).any(|r| within(p, r)) { return false; }
    !others.iter().filter_map(|o| o.folder.as_ref()).any(|o| within(o, p) || within(p, o))
}
/// "Example App 2.1 (64-bit)" is Example App.
fn plain(title: &str) -> String {
    let t = title.split(" (").next().unwrap_or(title);
    let w: Vec<&str> = t.split_whitespace().take_while(|w| { let v = w.trim_start_matches(['v', 'V']); !(v.starts_with(|c: char| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_digit() || c == '.')) }).filter(|w| !matches!(w.to_lowercase().as_str(), "version" | "x64" | "x86" | "64-bit" | "32-bit")).collect();
    w.join(" ")
}
fn size(p: &Path) -> u64 { crate::files::list::weigh(p, &|| true) }
/// `starts`: what is in autostart. `services`: name and command of each. `target`: where a shortcut leads.
pub fn left(k: &Known, others: &[Known], at: &Places, starts: &[Program], services: &[(String, String)], target: &dyn Fn(&Path) -> Option<PathBuf>) -> Vec<Left> {
    let mut out: Vec<Left> = vec![];
    let name = plain(&k.title);
    // Whatever another program of nearly the same name could mean is left alone
    let same = others.iter().any(|o| plain(&o.title).eq_ignore_ascii_case(&name));
    if let Some(f) = &k.folder {
        let mine = own(f, others, at);
        if mine { out.push(Left { what: What::Folder(f.clone()), why: "Its own folder".into(), sure: true, size: size(f) }); }
        // What points into its folder is only of use to it, also when the folder is gone already
        let deep = f.components().count() >= 3 && !at.programs.iter().chain(&at.data).chain(&at.never).any(|r| within(r, f)) && !others.iter().filter_map(|o| o.folder.as_ref()).any(|o| within(o, f) || within(f, o));
        if deep {
            let points = |c: &str| { let c = c.to_lowercase().replace('"', ""); let f = low(f) + "\\"; c.starts_with(&f) || c.contains(&format!(" {f}")) };
            for s in starts.iter().filter(|s| !s.place.machine() && points(&s.command)) { out.push(Left { what: What::Start(s.name.clone()), why: format!("Still in autostart: {}", s.title), sure: true, size: 0 }); }
            for (n, c) in services.iter().filter(|s| points(&s.1)) { out.push(Left { what: What::Service(n.clone()), why: format!("A service of it: {c}"), sure: false, size: 0 }); }
            let mut todo: Vec<(PathBuf, u8)> = at.links.iter().map(|p| (p.clone(), 0)).collect();
            while let Some((d, deep)) = todo.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { if deep < 2 { todo.push((p, deep + 1)); } } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && target(&p).is_some_and(|t| within(&t, f)) { out.push(Left { what: What::Link(p), why: "A shortcut into its folder".into(), sure: true, size: 0 }); } } }
        }
    }
    // By name alone nobody can be sure. These are shown, and the user decides
    if name.chars().count() >= 3 && !same {
        for d in &at.data {
            let maker = plain(&k.maker);
            for p in [Some(d.join(&name)), (!maker.is_empty()).then(|| d.join(&maker).join(&name))].into_iter().flatten() { if own(&p, others, at) && !out.iter().any(|l| matches!(&l.what, What::Folder(f) if low(f) == low(&p))) { out.push(Left { size: size(&p), what: What::Folder(p), why: "Settings and data under its name".into(), sure: false }); } }
        }
    }
    out
}
/// Keys of this user under the name of the program.
pub fn keys(k: &Known, others: &[Known]) -> Vec<Left> {
    let (name, maker) = (plain(&k.title), plain(&k.maker));
    if name.chars().count() < 3 || others.iter().any(|o| plain(&o.title).eq_ignore_ascii_case(&name)) || ["microsoft", "windows", "classes", "policies", "wow6432node", "clients"].contains(&name.to_lowercase().as_str()) { return vec![]; }
    [format!(r"Software\{name}"), format!(r"Software\{maker}\{name}")].into_iter().filter(|p| !p.contains(r"\\") && reg::exists(Root::User, p)).map(|p| Left { what: What::Key(p), why: "Settings in the registry under its name".into(), sure: false, size: 0 }).collect()
}
/// All programs with their folders.
pub fn all() -> Vec<Known> {
    let mut l = vec![];
    for (root, base) in [(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (Root::Machine, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (Root::Machine, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall")] {
        for k in reg::keys(root, base) {
            let p = format!(r"{base}\{k}");
            let s = |n: &str| reg::string(root, &p, n).unwrap_or_default();
            let title = s("DisplayName");
            if title.is_empty() { continue; }
            // Without a folder of its own the one of its icon or of its uninstaller counts
            let dir = |c: String| { let e = PathBuf::from(crate::settings::split(c.split(',').next().unwrap_or("")).0); e.parent().filter(|d| d.is_absolute() && !low(&e).ends_with("msiexec.exe")).map(Path::to_path_buf) };
            let place = Some(PathBuf::from(s("InstallLocation").trim_matches('"'))).filter(|p| p.is_absolute());
            l.push(Known { folder: place.or_else(|| dir(s("DisplayIcon"))).or_else(|| dir(s("UninstallString"))), title, maker: s("Publisher"), entry: format!("{}{p}", if root == Root::User { "U" } else { "M" }) });
        }
    }
    l
}
pub fn there(k: &Known) -> bool { let (r, p) = k.entry.split_at(1.min(k.entry.len())); reg::exists(if r == "U" { Root::User } else { Root::Machine }, p) }
fn services() -> Vec<(String, String)> { let base = r"SYSTEM\CurrentControlSet\Services"; reg::keys(Root::Machine, base).into_iter().filter_map(|k| { let c = reg::string(Root::Machine, &format!(r"{base}\{k}"), "ImagePath")?; Some((k, c)) }).collect() }
/// Looks for it on this PC. Only reads.
pub fn look(k: &Known) -> Vec<Left> {
    let others: Vec<Known> = all().into_iter().filter(|o| o.entry != k.entry).collect();
    let mut l = left(k, &others, &Places::real(), &startup::list(), &services(), &crate::files::list::target);
    l.extend(keys(k, &others));
    l
}
/// Files go to the bin, lines of autostart are switched off, and a key is written into a file before it goes.
pub fn take(l: &[Left], name: &str) -> Vec<String> {
    let mut bad = vec![];
    if crate::DRY { return vec!["not in a test".into()]; }
    let files: Vec<PathBuf> = l.iter().filter_map(|x| match &x.what { What::Folder(p) | What::Link(p) => Some(p.clone()), _ => None }).collect();
    if !files.is_empty() && let Some(e) = crate::files::ops::run(&crate::files::ops::Job::Delete(files, false), windows::Win32::Foundation::HWND::default()).error { bad.push(e); }
    for x in l {
        match &x.what {
            What::Start(n) => if let Err(e) = startup::set(&startup::Change { name: n.clone(), place: startup::Place::UserRun, on: false }, &super::steps::Whom(None)) { bad.push(e); },
            What::Key(p) => {
                use std::os::windows::process::CommandExt;
                let d = crate::config::home().join("removed");
                let safe: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
                let f = d.join(format!("{safe}-{}.reg", crate::stamp().replace([':', ' '], "-")));
                let _ = std::fs::create_dir_all(&d);
                let ok = std::process::Command::new("reg.exe").args(["export", &format!(r"HKCU\{p}")]).arg(&f).arg("/y").creation_flags(0x0800_0000).status().is_ok_and(|s| s.success()) && f.exists();
                if !ok { bad.push(format!("{p} was not copied, so it stays")); continue; }
                if let Err(e) = reg::remove_tree(Root::User, p) { bad.push(e.message()); }
            }
            _ => {}
        }
    }
    bad
}
pub fn title_of(w: &What) -> String { match w { What::Folder(p) | What::Link(p) => p.to_string_lossy().to_string(), What::Start(n) => n.clone(), What::Key(p) => format!(r"HKCU\{p}"), What::Service(n) => n.clone() } }

#[cfg(test)]
mod tests {
    use super::*;
    use startup::Place;
    fn known(title: &str, maker: &str, folder: Option<&Path>) -> Known { Known { title: title.into(), maker: maker.into(), folder: folder.map(Path::to_path_buf), entry: title.into() } }
    /// Ten made-up programs with traps: folders that others share, links, names that are nearly the same, places of Windows.
    #[test]
    fn never_the_wrong_one() {
        let d = std::env::temp_dir().join(format!("antibloat-gone-{}", std::process::id())).join("PC").join("C");
        let p = |s: &str| d.join(s.replace('/', "\\"));
        for f in ["Program Files/Example App/bin", "Program Files/Vendor/Tool One", "Program Files/Vendor/Tool Two", "Program Files/Common Files/Shared", "Users/me/AppData/Roaming/Example App", "Users/me/AppData/Roaming/Vendor/Tool One", "Users/me/AppData/Local/Programs/Small", "Users/me/Documents/Example App", "Windows/System32", "ProgramData/Example App", "Users/me/AppData/Roaming/Twin", "Games/Big Game", "Users/me/Start/Example"] { std::fs::create_dir_all(p(f)).unwrap(); }
        std::fs::write(p("Program Files/Example App/bin/app.exe"), [0; 500]).unwrap();
        for l in ["Users/me/Start/Example/Example App.lnk", "Users/me/Start/Other.lnk"] { std::fs::write(p(l), "").unwrap(); }
        let at = Places { programs: vec![p("Program Files"), p("Users/me/AppData/Local/Programs")], data: vec![p("Users/me/AppData/Roaming"), p("Users/me/AppData/Local"), p("ProgramData")], links: vec![p("Users/me/Start")], never: vec![p("Windows"), p("Users/me")] };
        let to = |l: &Path| Some(if l.ends_with("Example App.lnk") { p("Program Files/Example App/bin/app.exe") } else { p("Program Files/Vendor/Tool One/x.exe") });
        let run = |n: &str, c: String, place| Program { name: n.into(), title: n.into(), command: c, place, on: true };
        let starts = [run("Example", format!("\"{}\" --quiet", p("Program Files/Example App/bin/app.exe").display()), Place::UserRun), run("Near", format!("{}", p("Program Files/Example App Pro/app.exe").display()), Place::UserRun), run("ForAll", p("Program Files/Example App/bin/app.exe").display().to_string(), Place::MachineRun)];
        let services = [("ExampleSvc".to_string(), format!("\"{}\"", p("Program Files/Example App/svc.exe").display())), ("Spooler".into(), r"C:\Windows\System32\spoolsv.exe".into())];
        let go = |k: &Known, o: &[Known]| left(k, o, &at, &starts, &services, &to);
        let sure = |l: &[Left]| l.iter().filter(|x| x.sure).map(|x| title_of(&x.what)).collect::<Vec<_>>();

        // 1: an ordinary one. Its folder, its shortcut and its line in autostart are sure. Its data and its service are not
        let l = go(&known("Example App 2.1 (64-bit)", "Example Ltd", Some(&p("Program Files/Example App"))), &[]);
        let mut s = sure(&l);
        s.sort();
        let mut want = vec![p("Program Files/Example App").display().to_string(), p("Users/me/Start/Example/Example App.lnk").display().to_string(), "Example".into()];
        want.sort();
        assert_eq!(s, want);
        assert_eq!(l.iter().find(|x| x.sure).unwrap().size, 500);
        assert_eq!(l.iter().filter(|x| !x.sure).map(|x| title_of(&x.what)).collect::<Vec<_>>(), ["ExampleSvc".to_string(), p("Users/me/AppData/Roaming/Example App").display().to_string(), p("ProgramData/Example App").display().to_string()], "never the folder in Documents");
        // 2: it says that it lives in the folder of its maker, where another one lives as well
        assert!(sure(&go(&known("Tool One", "Vendor", Some(&p("Program Files/Vendor"))), &[known("Tool Two", "Vendor", Some(&p("Program Files/Vendor/Tool Two")))])).is_empty());
        // 3: its own folder beside that one is fine, and its data is only offered
        let l = go(&known("Tool One", "Vendor", Some(&p("Program Files/Vendor/Tool One"))), &[known("Tool Two", "Vendor", Some(&p("Program Files/Vendor/Tool Two")))]);
        assert!(sure(&l).contains(&p("Program Files/Vendor/Tool One").display().to_string()) && l.iter().any(|x| !x.sure && title_of(&x.what).ends_with(r"Roaming\Vendor\Tool One")));
        // 4 to 8: places that belong to everybody
        for f in ["Program Files", "Program Files/Common Files", "Windows/System32", "Users/me", "Users/me/AppData/Roaming"] { let l = go(&known("Greedy", "", Some(&p(f))), &[]); assert!(l.is_empty(), "{f}: {l:?}"); }
        // 9: another program has the same name, so nothing is taken by its name
        assert!(go(&known("Twin 1.0", "", None), &[known("Twin 2.0", "", None)]).is_empty() && go(&known("Twin 1.0", "", None), &[]).len() == 1);
        // 10: a link instead of a folder leads to somebody else's things
        let link = p("Program Files/Linked");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(p("Users/me/Documents")).output().is_ok_and(|o| o.status.success());
        assert!(made && go(&known("Linked", "", Some(&link)), &[]).is_empty());
        let _ = std::fs::remove_dir(&link);
        // A folder two names below the drive, as games have it, but nothing right below the drive
        assert!(!own(Path::new(r"C:\Games"), &[], &at) && own(&p("Games/Big Game"), &[], &at));
        assert_eq!([plain("Example App 2.1 (64-bit)"), plain("7-Zip 24.09 (x64)"), plain("Node.js"), plain("Tool v3")], ["Example App", "7-Zip", "Node.js", "Tool"]);
        std::fs::remove_dir_all(d.parent().unwrap().parent().unwrap()).unwrap();
    }
}
