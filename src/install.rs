//! Puts the program in its place and takes it away again. No installer around it: the one file does it all, for this user, without administrator rights.
use crate::{config, debloat::journal, sys::{self, reg::{self, Raw, Root}}, ui::win};
use std::path::PathBuf;
use windows::{Win32::{System::Com::*, UI::Shell::*}, core::{HSTRING, Interface}};

const LISTED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AntiBloat";
const APP: &str = r"Software\Classes\Applications\AntiBloat.exe";
fn local() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()) }
fn home() -> PathBuf { local().join(r"Programs\AntiBloat") }
fn link() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs\AntiBloat.lnk") }
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|d| d == home())) }

/// Ends the shell and waits until it has given the taskbar back.
fn stop() { let h = win::hub(); if h.is_invalid() { return; } win::post(h, crate::shell::QUIT, 0, 0); for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); if win::hub().is_invalid() { break; } } std::thread::sleep(std::time::Duration::from_millis(400)); }

pub fn install() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let to = home().join("AntiBloat.exe");
    let mut open = vec![];
    if me != to {
        // These come back with their tabs as the new version, Notepad also with what is not saved. A file manager of before 1.2 does not know the word for that, and is only closed
        for (class, renew, word) in [("AntiBloat.Files", crate::files::RENEW, "--files"), ("AntiBloat.Notepad", crate::notepad::RENEW, "--edit")] { if let Ok(h) = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(&HSTRING::from(class), None) } {
            open.push(word);
            win::post(h, renew, 0, 0);
            for n in 0..30 { std::thread::sleep(std::time::Duration::from_millis(100)); if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(h)) }.as_bool() { break; }
                if n == 8 { win::post(h, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0); } }
        } }
        stop();
        std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
        // A copy that still runs cannot be written over, but it can be renamed
        let old = home().join("AntiBloat.old.exe");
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
            // The file manager under a name of its own
            l.SetArguments(&HSTRING::from("--files"))?;
            l.SetDescription(&HSTRING::from("File manager of AntiBloat"))?;
            l.SetIconLocation(&HSTRING::from(to.as_os_str()), 1)?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(link().with_file_name("Files.lnk").as_os_str()), true)?;
        }
        let exe = to.display();
        let size = std::fs::metadata(&to).map(|m| m.len() / 1024).unwrap_or(0) as u32;
        for (n, v) in [("DisplayName", Raw::text("AntiBloat")), ("DisplayVersion", Raw::text(env!("CARGO_PKG_VERSION"))), ("DisplayIcon", Raw::text(&exe.to_string())), ("UninstallString", Raw::text(&format!("\"{exe}\" --uninstall"))), ("InstallLocation", Raw::text(&home().display().to_string())), ("EstimatedSize", Raw::dword(size)), ("NoModify", Raw::dword(1)), ("NoRepair", Raw::dword(1))] { reg::write(Root::User, LISTED, n, &v)?; }
        reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", "AntiBloat", &Raw::text(&format!("\"{exe}\"")))?;
        // Notepad stands under "Open with" of Windows, for everything it knows. Which app opens a file by itself stays the choice of the user
        reg::write(Root::User, APP, "FriendlyAppName", &Raw::text("Notepad of AntiBloat"))?;
        reg::write(Root::User, &format!(r"{APP}\shell\open\command"), "", &Raw::text(&format!("\"{exe}\" --edit \"%1\"")))?;
        reg::write(Root::User, &format!(r"{APP}\DefaultIcon"), "", &Raw::text(&format!("{exe},-5")))?;
        for e in crate::notepad::endings() { reg::write(Root::User, &format!(r"{APP}\SupportedTypes"), &format!(".{e}"), &Raw::text(""))?; }
        Ok(())
    };
    made().map_err(|e| e.message())?;
    config::change(|c| c.set("autostart", "on"));
    // Windows keeps icons, and would go on showing those of the version before
    unsafe { windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None); }
    sys::start(&to.to_string_lossy(), "");
    for w in open { sys::start(&to.to_string_lossy(), w); }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    Ok(())
}

/// Takes away the program, not the changes to Windows: those are asked about before.
/// Files and settings hold the program file, so they have to go before it can.
fn close_windows() {
    use windows::Win32::UI::WindowsAndMessaging::*;
    for c in ["AntiBloat.Files", "AntiBloat.Notepad", "AntiBloat.Settings"] { if let Ok(h) = unsafe { FindWindowW(&HSTRING::from(c), None) } { win::post(h, WM_CLOSE, 0, 0); } }
}
pub fn uninstall() {
    if !journal::standing().is_empty() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let r = unsafe { MessageBoxW(None, &HSTRING::from("AntiBloat has changed Windows on this PC. Do you want to undo that first?\n\nYes: opens History, where \"Undo everything\" puts it all back. Remove AntiBloat afterwards.\nNo: removes AntiBloat. The changes stay, and so does the journal in C:\\ProgramData\\AntiBloat."), &HSTRING::from("AntiBloat"), MB_YESNOCANCEL | MB_ICONQUESTION) };
        if r == IDYES { return crate::settings::run("history"); }
        if r != IDNO { return; }
    }
    close_windows();
    stop();
    sys::taskbar::restore();
    sys::look::restore();
    let _ = std::fs::remove_file(link());
    let _ = std::fs::remove_file(link().with_file_name("Files.lnk"));
    let _ = reg::remove(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run", "AntiBloat");
    for n in reg::values(Root::User, LISTED) { let _ = reg::remove(Root::User, LISTED, &n); }
    reg::remove_empty(Root::User, LISTED, LISTED);
    for k in [r"\shell\open\command", r"\shell\open", r"\shell", r"\DefaultIcon", r"\SupportedTypes", ""] { let k = format!("{APP}{k}"); for n in reg::values(Root::User, &k) { let _ = reg::remove(Root::User, &k, &n); } reg::remove_empty(Root::User, &k, &k); }
    let _ = std::fs::remove_dir_all(config::home());
    // Explorer may still hold the library for its look. Then Windows clears that away at the next sign-in
    if std::fs::remove_dir_all(local().join("AntiBloat")).is_err() && local().join("AntiBloat").exists() { let _ = reg::write(Root::User, r"Software\Microsoft\Windows\CurrentVersion\RunOnce", "AntiBloat", &reg::Raw::text(&format!("cmd.exe /c rmdir /s /q \"{}\"", local().join("AntiBloat").display()))); }
    // The program cannot delete itself while it runs, so the last step waits for its end
    if installed() {
        use std::os::windows::process::CommandExt;
        let d = home().display().to_string();
        let _ = std::process::Command::new("cmd.exe").raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{d}\\AntiBloat.exe\" & rmdir \"{d}\"")).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
    }
}
