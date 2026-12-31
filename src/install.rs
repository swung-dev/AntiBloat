//! Per-user install and uninstall. The exe does it itself, no admin rights needed.
use crate::{config, debloat::journal, sys::{self, reg::{self, Raw, Root}}, ui::win, viewer::{ENDINGS, Kind}};
use std::path::PathBuf;
use windows::{Win32::{System::Com::*, UI::Shell::*}, core::{HSTRING, Interface}};

const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyper Desktop";
const APP: &str = r"Software\Classes\Applications\HyperDesktop.exe";
fn local() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()) }
fn home() -> PathBuf { local().join(r"Programs\Hyper Desktop") }
/// There is a terminal that is called Hyper too. Its link stays its own.
fn link() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs").join(if local().join(r"Programs\Hyper\Hyper.exe").exists() { "Hyper Desktop.lnk" } else { "Hyper.lnk" }) }
/// Links in the start menu: name, start option, what it is, number of the icon
const APPS: [(&str, &str, &str, i32); 6] = [("hBrowser", "--web", "Browser of Hyper", 8), ("hCord", "--cord", "Discord in a window of Hyper", 10), ("hMusic", "--music", "Another look for Spotify", 9), ("hClip", "--clip", "Replay and recording of Hyper", 5), ("hTerm", "--term", "Terminal of Hyper", 6), ("hBoard", "--board", "Soundboard of Hyper", 7)];
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|d| d == home())) }

/// The page of Hyper in Windows' settings where it can be made the default app
pub const DEFAULTS: &str = "ms-settings:defaultapps?registeredAppUser=Hyper%20Desktop";
const ABOUT: &str = r"Software\Hyper Desktop\Capabilities";
const KNOWN: &str = r"Software\RegisteredApplications";
fn class(k: Kind) -> String { format!("Hyper.{k:?}") }
/// Key, name and text of everything that makes the viewer a player Windows can choose. Which program opens what stays the user's choice.
fn viewer(exe: &str) -> Vec<(String, String, String)> {
    let mut l = vec![];
    let mut put = |key: String, name: &str, text: String| l.push((key, name.to_string(), text));
    put(ABOUT.into(), "ApplicationName", "Hyper".into());
    put(ABOUT.into(), "ApplicationDescription", "Opens pictures, music and videos".into());
    put(ABOUT.into(), "ApplicationIcon", format!("{exe},0"));
    for (k, ends) in ENDINGS {
        let c = format!(r"Software\Classes\{}", class(k));
        // Without a name of its own the type stays "MP3 File"
        if let Some(i) = sys::apps::stock_text(k.icon()) { put(format!(r"{c}\DefaultIcon"), "", i); }
        put(format!(r"{c}\Application"), "ApplicationName", "Hyper Viewer".into());
        put(format!(r"{c}\Application"), "ApplicationIcon", format!("{exe},-3"));
        put(format!(r"{c}\shell\open"), "FriendlyAppName", "Hyper Viewer".into());
        put(format!(r"{c}\shell\open\command"), "", format!("\"{exe}\" --view \"%1\""));
        for e in ends.split(' ') {
            put(format!(r"Software\Classes\.{e}\OpenWithProgids"), &class(k), String::new());
            put(format!(r"{ABOUT}\FileAssociations"), &format!(".{e}"), class(k));
        }
    }
    put(KNOWN.into(), "Hyper Desktop", ABOUT.into());
    l.extend(browser(exe));
    l
}
const BROWSER: &str = r"Software\Clients\StartMenuInternet\hBrowser";
/// The same for hBrowser, for links and pages
fn browser(exe: &str) -> Vec<(String, String, String)> {
    const PAGE: &str = "Hyper.Page";
    let (c, about) = (format!(r"Software\Classes\{PAGE}"), format!(r"{BROWSER}\Capabilities"));
    let mut l: Vec<(String, String, String)> = [
        (c.clone(), "", "Web page".to_string()), (format!(r"{c}\DefaultIcon"), "", format!("{exe},-9")), (format!(r"{c}\Application"), "ApplicationName", "hBrowser".into()), (format!(r"{c}\Application"), "ApplicationIcon", format!("{exe},-9")), (format!(r"{c}\shell\open\command"), "", format!("\"{exe}\" --web \"%1\"")),
        (BROWSER.into(), "", "hBrowser".into()), (format!(r"{BROWSER}\DefaultIcon"), "", format!("{exe},-9")), (format!(r"{BROWSER}\shell\open\command"), "", format!("\"{exe}\" --web")),
        (about.clone(), "ApplicationName", "hBrowser".into()), (about.clone(), "ApplicationDescription", "Browser of Hyper".into()), (about.clone(), "ApplicationIcon", format!("{exe},-9")), (format!(r"{about}\Startmenu"), "StartMenuInternet", "hBrowser".into()),
    ].into_iter().map(|(k, n, t)| (k, n.to_string(), t)).collect();
    for p in ["http", "https"] { l.push((format!(r"{about}\URLAssociations"), p.into(), PAGE.into())); }
    for e in ["htm", "html", "xhtml", "shtml", "mht", "mhtml", "pdf", "svg"] { l.push((format!(r"{about}\FileAssociations"), format!(".{e}"), PAGE.into())); l.push((format!(r"Software\Classes\.{e}\OpenWithProgids"), PAGE.into(), String::new())); }
    l.push((KNOWN.into(), "hBrowser".into(), about));
    l
}
/// Takes back what `viewer` has written. Keys that others use as well stay.
fn no_viewer() {
    for (key, name, _) in viewer("") { let _ = reg::remove(Root::User, &key, &name); }
    for (k, ends) in ENDINGS {
        let _ = reg::remove_tree(Root::User, &format!(r"Software\Classes\{}", class(k)));
        for e in ends.split(' ') { let top = format!(r"Software\Classes\.{e}"); reg::remove_empty(Root::User, &format!(r"{top}\OpenWithProgids"), &top); }
    }
    reg::remove_empty(Root::User, &format!(r"{ABOUT}\FileAssociations"), r"Software\Hyper Desktop");
    let _ = reg::remove_tree(Root::User, r"Software\Classes\Hyper.Page");
    let _ = reg::remove_tree(Root::User, BROWSER);
    for e in ["htm", "html", "xhtml", "shtml", "mht", "mhtml", "pdf", "svg"] { let top = format!(r"Software\Classes\.{e}"); reg::remove_empty(Root::User, &format!(r"{top}\OpenWithProgids"), &top); }
}

/// Ends the shell and waits until the taskbar is back
pub fn stop() { let h = win::hub(); if h.is_invalid() { return; } win::post(h, crate::shell::QUIT, 0, 0); for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); if win::hub().is_invalid() { break; } } std::thread::sleep(std::time::Duration::from_millis(400)); }

pub fn install() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let to = home().join("HyperDesktop.exe");
    let mut open = crate::was::settle();
    if me != to {
        // These restart with their tabs. Versions before 1.2 don't know the message and are just closed.
        for (class, renew, word) in [("Hyper.Files", crate::files::RENEW, "--files"), ("Hyper.Notepad", crate::notepad::RENEW, "--edit"), ("Hyper.Music", crate::music::RENEW, "--music"), (crate::cord::CLASS, crate::cord::RENEW, "--cord again")] { if let Ok(h) = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(&HSTRING::from(class), None) } {
            open.push(word);
            win::post(h, renew, 0, 0);
            for n in 0..30 { std::thread::sleep(std::time::Duration::from_millis(100)); if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(h)) }.as_bool() { break; }
                if n == 8 { win::post(h, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0); } }
        } }
        // A recording is finished first
        if crate::hclip::renew() { open.push("--clip"); }
        if crate::board::renew() { open.push("--board"); }
        stop();
        std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
        // A running exe can't be overwritten, but it can be renamed
        let old = home().join("HyperDesktop.old.exe");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&to, &old);
        std::fs::copy(&me, &to).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&old);
    }
    let made = || -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(to.as_os_str()))?;
            l.SetDescription(&HSTRING::from("A light desktop and an exact debloater"))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(link().as_os_str()), true)?;
            l.SetArguments(&HSTRING::from("--files"))?;
            l.SetDescription(&HSTRING::from("File manager of Hyper"))?;
            l.SetIconLocation(&HSTRING::from(to.as_os_str()), 1)?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(link().with_file_name("Files.lnk").as_os_str()), true)?;
            // There was a picture editor from 1.36 to 1.37
            let _ = std::fs::remove_file(link().with_file_name("BloatPaint.lnk"));
            for (name, args, about, icon) in APPS { l.SetArguments(&HSTRING::from(args))?; l.SetDescription(&HSTRING::from(about))?; l.SetIconLocation(&HSTRING::from(to.as_os_str()), icon)?; l.cast::<IPersistFile>()?.Save(&HSTRING::from(link().with_file_name(format!("{name}.lnk")).as_os_str()), true)?; }
        }
        let exe = to.display();
        let size = std::fs::metadata(&to).map(|m| m.len() / 1024).unwrap_or(0) as u32;
        for (n, v) in [("DisplayName", Raw::text("Hyper")), ("DisplayVersion", Raw::text(env!("CARGO_PKG_VERSION"))), ("DisplayIcon", Raw::text(&exe.to_string())), ("UninstallString", Raw::text(&format!("\"{exe}\" --uninstall"))), ("InstallLocation", Raw::text(&home().display().to_string())), ("EstimatedSize", Raw::dword(size)), ("NoModify", Raw::dword(1)), ("NoRepair", Raw::dword(1))] { reg::write(Root::User, LISTED, n, &v)?; }
        reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", "Hyper Desktop", &Raw::text(&format!("\"{exe}\"")))?;
        // Listed under "Open with". The default app stays the user's choice.
        reg::write(Root::User, APP, "FriendlyAppName", &Raw::text("Notepad of Hyper"))?;
        reg::write(Root::User, &format!(r"{APP}\shell\open\command"), "", &Raw::text(&format!("\"{exe}\" --edit \"%1\"")))?;
        reg::write(Root::User, &format!(r"{APP}\DefaultIcon"), "", &Raw::text(&format!("{exe},-5")))?;
        for (key, name, text) in viewer(&exe.to_string()) { reg::write(Root::User, &key, &name, &Raw::text(&text))?; }
        for e in crate::notepad::endings() { reg::write(Root::User, &format!(r"{APP}\SupportedTypes"), &format!(".{e}"), &Raw::text(""))?; }
        Ok(())
    };
    made().map_err(|e| e.message())?;
    crate::was::stand_in();
    config::change(|c| c.set("autostart", "on"));
    // Refresh the icon cache
    unsafe { windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None); }
    sys::start(&to.to_string_lossy(), "");
    for w in open { sys::start(&to.to_string_lossy(), w); }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    Ok(())
}

/// Removes the program, not the changes made to Windows
/// Open windows lock the exe
pub fn close_windows() {
    use windows::Win32::UI::WindowsAndMessaging::*;
    for c in ["Hyper.Files", "Hyper.Notepad", "Hyper.Settings", "Hyper.Browser", "Hyper.Music", crate::cord::CLASS] { if let Ok(h) = unsafe { FindWindowW(&HSTRING::from(c), None) } { win::post(h, WM_CLOSE, 0, 0); } }
}
pub fn uninstall() {
    if !journal::standing().is_empty() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let r = unsafe { MessageBoxW(None, &HSTRING::from("Hyper has changed Windows on this PC. Do you want to undo that first?\n\nYes: opens History, where \"Undo everything\" puts it all back. Remove Hyper afterwards.\nNo: removes Hyper. The changes stay, and so does the journal in C:\\ProgramData\\Hyper Desktop."), &HSTRING::from("Hyper"), MB_YESNOCANCEL | MB_ICONQUESTION) };
        if r == IDYES { return crate::settings::run("history"); }
        if r != IDNO { return; }
    }
    close_windows();
    crate::was::no_stand_in();
    crate::hclip::renew();
    crate::board::renew();
    crate::music::work::leave();
    crate::fox::leave();
    stop();
    sys::taskbar::restore();
    sys::look::restore();
    let _ = std::fs::remove_file(link());
    for n in ["Files", "BloatPaint"].into_iter().chain(APPS.map(|a| a.0)) { let _ = std::fs::remove_file(link().with_file_name(format!("{n}.lnk"))); }
    let _ = reg::remove(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", "Hyper Desktop");
    for n in reg::values(Root::User, LISTED) { let _ = reg::remove(Root::User, LISTED, &n); }
    reg::remove_empty(Root::User, LISTED, LISTED);
    for k in [r"\shell\open\command", r"\shell\open", r"\shell", r"\DefaultIcon", r"\SupportedTypes", ""] { let k = format!("{APP}{k}"); for n in reg::values(Root::User, &k) { let _ = reg::remove(Root::User, &k, &n); } reg::remove_empty(Root::User, &k, &k); }
    no_viewer();
    let _ = std::fs::remove_dir_all(config::home());
    // Bookmarks, passwords and sign-ins of the browser belong to the user, and so do files that are not saved yet
    for e in std::fs::read_dir(local().join("Hyper Desktop")).into_iter().flatten().flatten().filter(|e| e.file_name() != "Browser" && (e.path() != crate::waiting::folder() || crate::waiting::many() == 0)) { let p = e.path(); let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; }
    // Explorer may still have the look DLL loaded. It is deleted at the next sign-in.
    let look = local().join(r"Hyper Desktop\look");
    if look.exists() { let _ = reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\RunOnce", "Hyper Desktop", &reg::Raw::text(&format!("cmd.exe /c rmdir /s /q \"{}\"", look.display()))); }
    let _ = std::fs::remove_dir(local().join("Hyper Desktop"));
    // A small cmd waits for this process and deletes the folder
    if installed() {
        use std::os::windows::process::CommandExt;
        let d = home().display().to_string();
        let _ = std::process::Command::new("cmd.exe").raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{d}\\HyperDesktop.exe\" & rmdir \"{d}\"")).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The number in the file info is written by hand
    #[test]
    fn one_version_everywhere() {
        let (rc, v) = (include_str!("../assets/hyper.rc"), env!("CARGO_PKG_VERSION"));
        assert!(rc.matches(&format!("\"{v}\"")).count() == 2 && rc.matches(&format!("VERSION {},0", v.replace('.', ","))).count() == 2);
        assert!(include_str!("../CHANGELOG.md").contains(&format!("\n## {v}")));
    }
    /// Every type once, all below the user's own keys, and nothing that decides for the user
    #[test]
    fn the_viewer_can_be_chosen() {
        let l = viewer(r"C:\x\HyperDesktop.exe");
        for (k, e) in ENDINGS.iter().flat_map(|k| k.1.split(' ').map(|e| (k.0, e))) {
            assert_eq!(crate::viewer::kind(std::path::Path::new(&format!("a.{}", e.to_uppercase()))), Some(k));
            assert_eq!(l.iter().filter(|x| x.1 == format!(".{e}") && x.2 == class(k)).count(), 1, "{e}");
        }
        for (key, name, text) in &l {
            assert!(key.starts_with(r"Software\Classes\Hyper.") || key.starts_with(ABOUT) || key.starts_with(BROWSER) || key == KNOWN || key.ends_with(r"\OpenWithProgids") && text.is_empty() && name.starts_with("Hyper."), "{key} {name}");
        }
        assert!(l.iter().any(|x| x.0 == r"Software\Classes\Hyper.Music\shell\open\command" && x.2 == r#""C:\x\HyperDesktop.exe" --view "%1""#));
    }
}
