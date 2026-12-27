//! What a program offers in the menu of its icon by itself, like "New private window". Programs leave this list with Windows, which keeps a file for each app id.
use super::{apps, media::Pixels};
use windows::{
    Win32::{Storage::EnhancedStorage::*, System::Com::*, UI::{Shell::{PropertiesSystem::IPropertyStore, *}, WindowsAndMessaging::DestroyIcon}},
    core::{HSTRING, Interface},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Task { pub name: String, pub program: String, pub args: String, folder: String, icon: (String, i32), /** "Run as administrator". */ admin: bool }
impl Task {
    pub fn start(&self) { super::start_as(&self.program, &self.args, (!self.folder.is_empty()).then(|| self.folder.as_ref()), self.admin); }
    pub fn picture(&self, size: i32) -> Option<Pixels> {
        let (file, n) = if self.icon.0.is_empty() { (&self.program, 0) } else { (&self.icon.0, self.icon.1) };
        unsafe {
            let mut icon = Default::default();
            if SHDefExtractIconW(&HSTRING::from(file), n, 0, Some(&mut icon), None, size as u32).0 != 0 || icon.is_invalid() { return None; }
            let p = apps::from_icon(icon, size);
            let _ = DestroyIcon(icon);
            p
        }
    }
}

/// The name of the file: CRC-64 of the id in capitals.
fn number(id: &str) -> u64 { id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes).fold(!0, |c, b| (0..8).fold(c ^ b as u64, |c, _| if c & 1 == 1 { c >> 1 ^ 0x92C6_4265_D321_39A4 } else { c >> 1 })) }

/// Nothing for an app without a list, or without a program behind its lines.
pub fn tasks(id: &str) -> Vec<Task> {
    let Some(home) = std::env::var_os("APPDATA") else { return vec![] };
    std::fs::read(std::path::Path::new(&home).join(format!(r"Microsoft\Windows\Recent\CustomDestinations\{:x}.customDestinations-ms", number(id)))).map(|b| read(&b)).unwrap_or_default()
}

/// Three numbers, the second of them how many groups. A group begins with its kind and ends with a mark. Only the kind 2 is tasks. The others are what was opened lately, and nobody asked for that.
fn read(b: &[u8]) -> Vec<Task> {
    const END: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];
    let four = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let (mut at, mut out) = (12, vec![]);
    if four(0) != Some(2) { return out; }
    for _ in 0..four(4).unwrap_or(0) {
        let Some(kind) = four(at) else { break };
        at += 4;
        if kind == 2 {
            let count = four(at).unwrap_or(0);
            at += 4;
            for _ in 0..count { let Some((task, long)) = b.get(at..).and_then(link) else { return out }; at += long; out.extend(task); }
        }
        let Some(end) = b.get(at..).and_then(|r| r.windows(4).position(|w| w == END)) else { break };
        at += end + 4;
    }
    out
}
/// One line, and how many bytes it takes. A separator has no task, nor has a line of an app from the Store: that names the app and no program.
fn link(b: &[u8]) -> Option<(Option<Task>, usize)> {
    // Nothing but shortcuts: the file must not choose which code runs
    let kind: [u8; 16] = unsafe { std::mem::transmute(ShellLink) };
    let rest = b.strip_prefix(&kind)?;
    unsafe {
        let s = SHCreateMemStream(Some(rest))?;
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistStream>().ok()?.Load(&s).ok()?;
        let mut long = 0;
        s.Seek(0, STREAM_SEEK_CUR, Some(&mut long)).ok()?;
        let mut buffer = vec![0u16; 4096];
        let mut said = |f: &dyn Fn(&mut [u16]) -> windows::core::Result<()>| { buffer.fill(0); let ok = f(&mut buffer).is_ok(); if ok { String::from_utf16_lossy(&buffer[..buffer.iter().position(|c| *c == 0).unwrap_or(0)]) } else { String::new() } };
        let n = std::cell::Cell::new(0);
        let program = said(&|b| l.GetPath(b, std::ptr::null_mut(), 0));
        let (args, folder) = (said(&|b| l.GetArguments(b)), said(&|b| l.GetWorkingDirectory(b)));
        let icon = said(&|b| l.GetIconLocation(b, n.as_ptr()));
        let name = l.cast::<IPropertyStore>().and_then(|p| p.GetValue(&PKEY_Title)).map(|v| v.to_string()).unwrap_or_default();
        // "@file,-number": the words are in a program, in the language of Windows
        let name = if name.starts_with('@') { said(&|b| SHLoadIndirectString(&HSTRING::from(&name), b, None)) } else { name };
        let admin = l.cast::<IShellLinkDataList>().and_then(|d| d.GetFlags()).is_ok_and(|f| f & SLDF_RUNAS_USER.0 as u32 != 0);
        Some(((!name.is_empty() && program.contains('\\')).then_some(Task { name, program, args, folder, icon: (icon, n.get()), admin }), 16 + long as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } }
    /// The numbers that Windows gives the files of these programs, everywhere the same.
    #[test]
    fn names_of_files() { for (id, n) in [("Chrome", 0x5d69_6d52_1de2_38c3), ("Microsoft.VisualStudioCode", 0x1ced_32d7_4a95_c7bc)] { assert_eq!(number(id), n, "{id}"); } }

    /// A line as a program would leave it.
    fn line(name: &str, args: &str) -> Vec<u8> {
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(windows::core::w!(r"C:\Windows\System32\cmd.exe")).unwrap();
            l.SetArguments(&HSTRING::from(args)).unwrap();
            l.SetIconLocation(windows::core::w!(r"C:\Windows\System32\shell32.dll"), 4).unwrap();
            let p: IPropertyStore = l.cast().unwrap();
            if !name.is_empty() { p.SetValue(&PKEY_Title, &PROPVARIANT::from(name)).unwrap(); p.Commit().unwrap(); }
            let s = SHCreateMemStream(None).unwrap();
            l.cast::<IPersistStream>().unwrap().Save(&s, true).unwrap();
            let mut long = 0;
            s.Seek(0, STREAM_SEEK_CUR, Some(&mut long)).unwrap();
            s.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut b = vec![0u8; long as usize];
            s.Read(b.as_mut_ptr() as _, long as u32, None).unwrap();
            [&std::mem::transmute::<windows::core::GUID, [u8; 16]>(ShellLink)[..], &b].concat()
        }
    }
    #[test]
    fn only_the_tasks_are_read() {
        com();
        let n = |n: u32| n.to_le_bytes().to_vec();
        let end = vec![0xAB, 0xFB, 0xBF, 0xBA];
        let lately = [n(0), vec![2, 0, b'a', 0, b'b', 0], n(1), line("Seen lately", "secret"), end.clone()].concat();
        let known = [n(1), n(2), end.clone()].concat();
        let own = [n(2), n(3), line("New private window", "--incognito"), line("", ""), line("Neu – öffnen", ""), end].concat();
        let all = [n(2), n(3), n(0), lately, known, own].concat();
        let l = read(&all);
        assert_eq!(l.iter().map(|t| (t.name.as_str(), t.args.as_str())).collect::<Vec<_>>(), [("New private window", "--incognito"), ("Neu – öffnen", "")]);
        assert!(l[0].program.eq_ignore_ascii_case(r"C:\Windows\System32\cmd.exe") && l[0].picture(16).is_some_and(|p| (p.w, p.h) == (16, 16)));
        // Cut off anywhere, or with a byte that is wrong
        for end in 0..all.len() { assert!(read(&all[..end]).len() <= 2); }
        let mut dice = crate::monkey::Dice(7);
        for _ in 0..2000 { let mut b = all.clone(); for _ in 0..3 { let at = dice.roll(b.len()); b[at] = dice.roll(256) as u8; } read(&b); }
    }
    /// Only looks: what the programs on this PC offer.
    #[test]
    fn what_the_apps_here_offer() {
        com();
        for a in apps::all() { let t = std::time::Instant::now(); let l = tasks(&a.id); let ms = t.elapsed().as_secs_f64() * 1000.0; if !l.is_empty() { println!("{} ({}) in {ms:.1} ms", a.name, a.id); } for t in l { println!("    {:32} {} {} | picture {}", t.name, t.program.rsplit('\\').next().unwrap_or(""), t.args, t.picture(16).is_some()); assert!(!t.name.contains("Run as Admin") || t.admin); } }
    }
}
