//! Files in folders that normal users can change, touched by a process with more rights than they have.
//! A path is only a promise there: between looking and acting somebody can put a link in the way. So a file is opened first, Windows is asked where the opened one really lies, and from then on only that handle is used.
use super::steps::text;
use std::{fs::{File, OpenOptions}, io::{Read, Seek, Write}, os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::{AsRawHandle, FromRawHandle}}, path::{Path, PathBuf}};
use windows::{Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::SystemInformation::*}, core::{HSTRING, PWSTR}};

/// Asked from Windows, because a user can set `SystemRoot` to a folder of their own
pub fn windows() -> PathBuf { folder(|b| unsafe { GetSystemWindowsDirectoryW(b) }, r"C:\Windows") }
fn folder(ask: impl Fn(Option<&mut [u16]>) -> u32, usual: &str) -> PathBuf { let mut b = [0u16; 300]; let n = ask(Some(&mut b)) as usize; if n == 0 || n > b.len() { usual.into() } else { String::from_utf16_lossy(&b[..n]).into() } }
/// "C:\"
pub fn drive() -> PathBuf { windows().ancestors().last().map_or_else(|| r"C:\".into(), Path::to_path_buf) }

fn handle(f: &File) -> HANDLE { HANDLE(f.as_raw_handle()) }
/// Where an open file or folder really lies
fn place(f: &File) -> Option<PathBuf> {
    let mut b = vec![0u16; 1024];
    loop {
        let n = unsafe { GetFinalPathNameByHandleW(handle(f), &mut b, FILE_NAME_NORMALIZED) } as usize;
        if n == 0 { return None; }
        if n < b.len() { let s = String::from_utf16_lossy(&b[..n]); return Some(match s.strip_prefix(r"\\?\UNC\") { Some(r) => format!(r"\\{r}"), None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string() }.into()); }
        b.resize(n + 1, 0);
    }
}
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() }
fn how(access: u32) -> OpenOptions { let mut o = OpenOptions::new(); o.access_mode(access).share_mode(7).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_FLAG_BACKUP_SEMANTICS.0); o }
/// Opens it for reading, and nothing if it is a link
pub fn itself(p: &Path) -> Option<File> { how(GENERIC_READ.0).open(p).ok().filter(|f| f.metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0)) }
/// The place of a folder after all links on the way there
pub fn real(p: &Path) -> Option<PathBuf> { place(&OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES.0).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(p).ok()?) }
/// Nothing on the way to it, and not itself, is a link
pub fn straight(p: &Path) -> bool { how(FILE_READ_ATTRIBUTES.0).open(p).is_ok_and(|f| mine(&f, p, true)) }
/// `f` was opened as `p`: is it that one, and no link or second name of something else?
fn mine(f: &File, p: &Path, folders: bool) -> bool {
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle(f), &mut i) }.is_err() || i.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 { return false; }
    let folder = i.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    (folders || !folder) && (folder || i.nNumberOfLinks <= 1) && place(f).is_some_and(|q| same(&q, p))
}

/// Opens a file or folder without looking into it. Unlike `CreateFileW` this asks for nothing beside `access`, so it also works for the owner of a file that is closed for everybody.
fn bare(p: &Path, access: u32) -> std::io::Result<File> {
    #[repr(C)]
    struct Text { long: u16, room: u16, text: *const u16 }
    #[repr(C)]
    struct About { size: u32, root: usize, name: *const Text, flags: u32, rights: usize, quality: usize }
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" { fn NtOpenFile(file: *mut *mut std::ffi::c_void, access: u32, about: *const About, status: *mut [usize; 2], share: u32, options: u32) -> i32; }
    let mut w: Vec<u16> = std::path::absolute(p)?.as_os_str().encode_wide().collect();
    // "\\server\share" has another beginning than "C:\"
    let mut n: Vec<u16> = (if w.starts_with(&[92, 92]) { w.drain(..2); r"\??\UNC\" } else { r"\??\" }).encode_utf16().collect();
    n.append(&mut w);
    let long = u16::try_from(n.len() * 2).map_err(|_| std::io::ErrorKind::InvalidFilename)?;
    let name = Text { long, room: long, text: n.as_ptr() };
    let about = About { size: size_of::<About>() as u32, root: 0, name: &name, flags: 0x40 /* upper and lower case are the same */, rights: 0, quality: 0 };
    let (mut h, mut s) = (std::ptr::null_mut(), [0; 2]);
    // FILE_OPEN_REPARSE_POINT and FILE_OPEN_FOR_BACKUP_INTENT
    let r = unsafe { NtOpenFile(&mut h, access | FILE_READ_ATTRIBUTES.0, &about, &mut s, 7, 0x0020_4000) };
    if r < 0 { return Err(std::io::Error::from_raw_os_error(unsafe { RtlNtStatusToDosError(NTSTATUS(r)) } as i32)); }
    Ok(unsafe { File::from_raw_handle(h) })
}

/// Deletes a file or an empty folder. `p` has to be its real path, otherwise nothing happens.
pub fn delete(p: &Path) -> bool {
    let Ok(f) = bare(p, DELETE.0) else { return false };
    // A second name can go, the file stays under the first one
    if f.metadata().map_or(true, |m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0) || !place(&f).is_some_and(|q| same(&q, p)) { return false; }
    gone(&f)
}
fn gone(f: &File) -> bool {
    unsafe {
        let now = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_INFO_EX_FLAGS(FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0) };
        if SetFileInformationByHandle(handle(f), FileDispositionInfoEx, &now as *const _ as _, size_of_val(&now) as u32).is_ok() { return true; }
        // Drives with another file system only know the old way
        let old = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        SetFileInformationByHandle(handle(f), FileDispositionInfo, &old as *const _ as _, size_of_val(&old) as u32).is_ok()
    }
}

const ELSEWHERE: &str = "a folder on the way there leads somewhere else";
/// Opens a file below the home of a user, or makes it. `rest`: below that home
fn open(home: &Path, rest: &str, access: u32, make: bool) -> Result<File, String> {
    let p = real(home).ok_or("the folder of the user is missing")?.join(rest);
    let new = if make { how(access | DELETE.0).create_new(true).write(true).open(&p).ok() } else { None };
    if let Some(f) = new { return if mine(&f, &p, false) { Ok(f) } else { gone(&f); Err(ELSEWHERE.into()) }; }
    let f = how(access).open(&p).map_err(|e| e.to_string())?;
    if mine(&f, &p, false) { Ok(f) } else { Err(ELSEWHERE.into()) }
}
/// `None`: there is no such file
pub fn read(home: &Path, rest: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
    if !home.join(rest).exists() { return Ok(None); }
    let mut b = vec![];
    open(home, rest, GENERIC_READ.0, false)?.take(most + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
    if b.len() as u64 > most { Err("the file is larger than expected".into()) } else { Ok(Some(b)) }
}
pub fn write(home: &Path, rest: &str, data: &[u8]) -> Result<(), String> {
    let mut f = open(home, rest, GENERIC_READ.0 | GENERIC_WRITE.0, true)?;
    f.rewind().and_then(|()| f.write_all(data)).and_then(|()| f.set_len(data.len() as u64)).and_then(|()| f.sync_all()).map_err(|e| e.to_string())
}
/// Also fine if it was not there
pub fn remove(home: &Path, rest: &str) -> Result<(), String> {
    let Some(p) = real(home).map(|h| h.join(rest)) else { return Ok(()) };
    if delete(&p) || p.symlink_metadata().is_err() { Ok(()) } else { Err("the file could not be deleted".into()) }
}

/// Who may do what with it, as text (SDDL)
fn list(f: &File) -> Option<String> {
    unsafe {
        let mut need = 0;
        let _ = GetKernelObjectSecurity(handle(f), DACL_SECURITY_INFORMATION.0, None, 0, &mut need);
        let mut b = vec![0u64; need as usize / 8 + 1];
        let d = PSECURITY_DESCRIPTOR(b.as_mut_ptr() as _);
        GetKernelObjectSecurity(handle(f), DACL_SECURITY_INFORMATION.0, Some(d), need, &mut need).ok()?;
        let mut s = PWSTR::null();
        ConvertSecurityDescriptorToStringSecurityDescriptorW(d, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &mut s, None).ok()?;
        let r = s.to_string().ok();
        LocalFree(Some(HLOCAL(s.0 as _)));
        r
    }
}
pub fn rights(p: &Path) -> Option<String> { list(&bare(p, READ_CONTROL.0).ok()?) }
/// Changes the rights of a file, made from those it has now. Says what they were, `None` if there was no file and an empty one was made.
pub fn change_rights(home: &Path, rest: &str, to: impl Fn(&str) -> String) -> Result<Option<String>, String> {
    let p = real(home).ok_or("the folder of the user is missing")?.join(rest);
    let was = p.symlink_metadata().is_ok();
    if !was { drop(open(home, rest, FILE_READ_ATTRIBUTES.0, true)?); }
    let f = bare(&p, READ_CONTROL.0 | WRITE_DAC.0).map_err(|e| e.to_string())?;
    if !mine(&f, &p, false) { return Err(ELSEWHERE.into()); }
    let old = list(&f).ok_or("Windows does not tell who may open the file")?;
    let new = to(&old);
    let r = unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(new.as_str()), SDDL_REVISION_1, &mut d, None).map_err(text)?;
        // Keep the inherited entries
        if new.contains("AI(") { let _ = SetSecurityDescriptorControl(d, SE_DACL_AUTO_INHERIT_REQ, SE_DACL_AUTO_INHERIT_REQ); }
        let r = SetKernelObjectSecurity(handle(&f), DACL_SECURITY_INFORMATION, d).map_err(text);
        LocalFree(Some(HLOCAL(d.0)));
        r
    };
    r.map(|()| was.then_some(old))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("hyper-reach-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("home/deep")).unwrap(); std::fs::create_dir_all(d.join("other")).unwrap(); real(&d).unwrap() }
    fn link(at: &Path, to: &Path) { assert!(crate::monkey::hidden("cmd").args(["/d", "/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success()); }
    #[test]
    fn windows_says_where_it_is() { assert!(windows().join("explorer.exe").is_file() && drive().components().count() == 2 && drive().is_dir()); }
    /// The attack: a folder is a link by the time something is done with a path in it
    #[test]
    fn a_link_leads_nowhere() {
        let d = made("link");
        let (home, other) = (d.join("home"), d.join("other"));
        std::fs::write(other.join("f.txt"), "theirs").unwrap();
        std::fs::remove_dir(home.join("deep")).unwrap();
        link(&home.join("deep"), &other);
        let p = home.join(r"deep\f.txt");
        assert!(p.is_file(), "the path itself works");
        assert!(!delete(&p) && !delete(&home.join("deep")) && !straight(&p) && !straight(&home.join("deep")));
        assert!(write(&home, r"deep\f.txt", b"ours").is_err() && read(&home, r"deep\f.txt", 99).is_err() && remove(&home, r"deep\f.txt").is_err());
        assert!(write(&home, r"deep\new.txt", b"ours").is_err() && !other.join("new.txt").exists(), "nothing stays that was made there");
        let old = rights(&other.join("f.txt"));
        assert!(change_rights(&home, r"deep\f.txt", |o| o.to_string()).is_err() && rights(&other.join("f.txt")) == old);
        assert_eq!(std::fs::read_to_string(other.join("f.txt")).unwrap(), "theirs");
        std::fs::remove_dir(home.join("deep")).unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A second name of a file somewhere else: writing would change that one
    #[test]
    fn a_second_name_is_not_written() {
        let d = made("name");
        std::fs::write(d.join(r"other\f.txt"), "theirs").unwrap();
        std::fs::hard_link(d.join(r"other\f.txt"), d.join(r"home\f.txt")).unwrap();
        assert!(write(&d.join("home"), "f.txt", b"ours").is_err() && change_rights(&d.join("home"), "f.txt", |o| o.to_string()).is_err());
        assert!(delete(&d.join(r"home\f.txt")) && std::fs::read_to_string(d.join(r"other\f.txt")).unwrap() == "theirs");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn writes_reads_and_removes() {
        let d = made("plain");
        let h = d.join("home");
        write(&h, r"deep\f.bin", b"longer text").unwrap();
        write(&h, r"deep\f.bin", b"short").unwrap();
        assert_eq!(read(&h, r"deep\f.bin", 5).unwrap().as_deref(), Some(&b"short"[..]));
        assert!(read(&h, r"deep\f.bin", 4).is_err() && read(&h, "none", 4).unwrap().is_none());
        assert!(!delete(&h.join("deep")), "not while something is in it");
        let used = OpenOptions::new().read(true).share_mode(0).open(h.join(r"deep\f.bin")).unwrap();
        assert!(!delete(&h.join(r"deep\f.bin")), "a file in use stays");
        drop(used);
        remove(&h, r"deep\f.bin").unwrap(); remove(&h, r"deep\f.bin").unwrap();
        assert!(delete(&h.join("deep")) && !h.join("deep").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
