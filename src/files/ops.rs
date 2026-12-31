//! Copy, move, delete through IFileOperation, with Windows' own progress and conflict dialogs.
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};
use windows::{
    Win32::{Foundation::*, System::{Com::*, DataExchange::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}},
    core::{HRESULT, HSTRING, PCWSTR, Ref, implement, s, w},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Undo { /** Now, before */ Back(Vec<(PathBuf, PathBuf)>), /** Created, undo recycles it */ Made(Vec<PathBuf>), /** In the recycle bin under this name */ Gone(Vec<PathBuf>), /** Now, before */ Named(Vec<(PathBuf, String)>) }
#[derive(Clone, Debug)]
pub enum Job { Copy(Vec<PathBuf>, PathBuf), Move(Vec<PathBuf>, PathBuf), Delete(Vec<PathBuf>, bool), Rename(PathBuf, String), /** Batch rename, names may be swapped */ Many(Vec<(PathBuf, String)>), Undo(Undo), Restore(Vec<PathBuf>), Empty, Zip(Vec<PathBuf>, PathBuf), Unzip(PathBuf) }
#[derive(Default, Debug)]
pub struct Done { pub undo: Option<Undo>, pub new: Vec<PathBuf>, pub error: Option<String> }

fn item(p: &Path) -> windows::core::Result<IShellItem> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None) } }
fn path(i: &IShellItem) -> PathBuf { unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s.into() }).unwrap_or_default() } }

#[derive(Default)]
struct Notes { back: Vec<(PathBuf, PathBuf)>, made: Vec<PathBuf>, gone: Vec<PathBuf> }
thread_local!(/** Current job of this thread: window, last report */ static AT_WORK: std::cell::Cell<Option<(usize, isize, std::time::Instant)>> = const { std::cell::Cell::new(None) });
/// Progress for the bar, 4 times a second. Values above 1000: finished.
fn tell(part: usize) {
    let Some((what, from, last)) = AT_WORK.get() else { return };
    if crate::DRY || part <= 1000 && last.elapsed().as_millis() < 250 { return; }
    AT_WORK.set(Some((what, from, std::time::Instant::now())));
    crate::ui::win::post(crate::ui::win::hub(), crate::shell::JOB, part.min(1001) | what << 16, from);
}
/// IFileOperationProgressSink
#[implement(IFileOperationProgressSink)]
struct Sink(Arc<Mutex<Notes>>);
impl Sink_Impl { fn note(&self, r: HRESULT, new: Ref<IShellItem>, f: impl FnOnce(&mut Notes, PathBuf)) { if r.is_ok() && let Some(n) = new.as_ref() && let Ok(mut l) = self.0.lock() { f(&mut l, path(n)); } } }
#[allow(non_snake_case, unused_variables)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, r: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { let was = i.as_ref().map(path).unwrap_or_default(); self.note(r, new, |l, p| l.back.push((p, was))); Ok(()) }
    fn PreMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { let was = i.as_ref().map(path).unwrap_or_default(); self.note(r, new, |l, p| l.back.push((p, was))); Ok(()) }
    fn PreCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { self.note(r, new, |l, p| l.made.push(p)); Ok(()) }
    fn PreDeleteItem(&self, f: u32, i: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn PostDeleteItem(&self, f: u32, i: Ref<IShellItem>, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { self.note(r, new, |l, p| l.gone.push(p)); Ok(()) }
    fn PreNewItem(&self, f: u32, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostNewItem(&self, f: u32, d: Ref<IShellItem>, n: &PCWSTR, t: &PCWSTR, a: u32, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn UpdateProgress(&self, all: u32, done: u32) -> windows::core::Result<()> { if all > 0 { tell((done as u64 * 1000 / all as u64) as usize); } Ok(()) }
    fn ResetTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn PauseTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> windows::core::Result<()> { Ok(()) }
}

/// Controlled folder access is on for this folder. Windows only reports "not found" in that case.
pub fn guarded(p: &Path) -> bool {
    #[cfg(test)]
    if let Some(d) = GUARDED.with_borrow(|g| g.clone()) { return p.starts_with(d); }
    crate::debloat::allow::on() && [FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music, FOLDERID_Favorites].iter().any(|i| super::list::known(i).is_some_and(|k| p.starts_with(k)))
}
#[cfg(test)]
thread_local!(/** A folder that stands for the protected ones */ pub static GUARDED: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) });
/// Needs COM. Blocks. `owner`: parent of Windows' dialogs.
pub fn run(j: &Job, owner: HWND) -> Done {
    // Tests may only touch their own files
    #[cfg(test)]
    {
        let own = |p: &Path| p.starts_with(std::env::temp_dir()) && p.to_string_lossy().contains("hyper-");
        let ok = match j { Job::Copy(l, t) | Job::Move(l, t) | Job::Zip(l, t) => own(t) && l.iter().all(|p| own(p)), Job::Delete(l, forever) => !forever && l.iter().all(|p| own(p)), Job::Rename(p, _) | Job::Unzip(p) => own(p), Job::Many(l) | Job::Undo(Undo::Named(l)) => l.iter().all(|x| own(&x.0)), Job::Undo(Undo::Back(l)) => l.iter().all(|p| own(&p.0) && own(&p.1)), Job::Undo(Undo::Made(l)) => l.iter().all(|p| own(p)), Job::Undo(Undo::Gone(_)) | Job::Restore(_) => true, Job::Empty => false };
        if !ok { return Done { error: Some("not in a test".into()), ..Default::default() }; }
    }
    let notes = Arc::new(Mutex::new(Notes::default()));
    AT_WORK.set(match j { Job::Copy(..) => Some(0), Job::Move(..) => Some(1), Job::Delete(..) => Some(2), _ => None }.map(|n| (n, owner.0 as isize, std::time::Instant::now())));
    let work = |quiet: bool, f: &dyn Fn(&IFileOperation) -> windows::core::Result<()>| -> windows::core::Result<()> {
        unsafe {
            let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            let mut flags = FOF_NOCONFIRMMKDIR | FOF_ALLOWUNDO;
            if quiet { flags |= FOF_NOCONFIRMATION; }
            o.SetOperationFlags(FILEOPERATION_FLAGS(flags.0 | FOFX_SHOWELEVATIONPROMPT.0 | FOFX_ADDUNDORECORD.0))?;
            if !owner.is_invalid() { o.SetOwnerWindow(owner)?; }
            let sink: IFileOperationProgressSink = Sink(notes.clone()).into();
            let c = o.Advise(&sink)?;
            f(&o)?;
            let r = o.PerformOperations();
            let _ = o.Unadvise(c);
            r
        }
    };
    let r = match j {
        // Copy into the same folder: rename instead of asking
        Job::Copy(l, to) => work(false, &|o| unsafe { if l.iter().any(|p| p.parent() == Some(to)) { o.SetOperationFlags(FOF_NOCONFIRMMKDIR | FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION)?; } let d = item(to)?; for p in l { o.CopyItem(&item(p)?, &d, None, None)?; } Ok(()) }),
        Job::Move(l, to) => work(false, &|o| unsafe { let d = item(to)?; for p in l.iter().filter(|p| p.parent() != Some(to)) { o.MoveItem(&item(p)?, &d, None, None)?; } Ok(()) }),
        // Recycle without asking, delete permanently only after asking
        Job::Delete(l, forever) => work(!forever, &|o| unsafe { if *forever { o.SetOperationFlags(FILEOPERATION_FLAGS(FOFX_SHOWELEVATIONPROMPT.0))?; } else { o.SetOperationFlags(FILEOPERATION_FLAGS(FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0 | FOFX_SHOWELEVATIONPROMPT.0 | FOFX_RECYCLEONDELETE.0 | FOFX_ADDUNDORECORD.0))?; } for p in l { o.DeleteItem(&item(p)?, None)?; } Ok(()) }),
        Job::Many(l) | Job::Undo(Undo::Named(l)) => {
            let old: std::collections::HashSet<String> = l.iter().filter_map(|x| x.0.file_name()).map(|n| n.to_string_lossy().to_lowercase()).collect();
            // Names that are still in use go through a temporary name first
            let (wait, now): (Vec<_>, Vec<_>) = l.iter().partition(|x| old.contains(&x.1.to_lowercase()));
            let aside = |n: usize| format!("~hyper {} {n}", std::process::id());
            let mut r = Ok(());
            if !wait.is_empty() { r = work(true, &|o| unsafe { for (n, x) in wait.iter().enumerate() { o.RenameItem(&item(&x.0)?, &HSTRING::from(aside(n)), None)?; } Ok(()) }); }
            if r.is_ok() && !now.is_empty() { r = work(false, &|o| unsafe { for x in &now { o.RenameItem(&item(&x.0)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            if r.is_ok() && !wait.is_empty() { r = work(false, &|o| unsafe { for (n, x) in wait.iter().enumerate() { let p = x.0.with_file_name(aside(n)); o.RenameItem(&item(&p)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            // Roll back if a file is stuck with its temporary name
            if !matches!(r, Ok(())) { for (n, x) in wait.iter().enumerate() { let p = x.0.with_file_name(aside(n)); if p.exists() && !x.0.exists() { let _ = std::fs::rename(&p, &x.0); } } }
            r
        }
        Job::Rename(p, n) => work(false, &|o| unsafe { o.RenameItem(&item(p)?, &HSTRING::from(n), None) }),
        Job::Undo(Undo::Back(l)) => work(false, &|o| unsafe { for (now, was) in l.iter().rev() { let (Some(d), Some(n)) = (was.parent(), was.file_name()) else { continue }; o.MoveItem(&item(now)?, &item(d)?, &HSTRING::from(n), None)?; } Ok(()) }),
        Job::Undo(Undo::Made(l)) => work(true, &|o| unsafe { for p in l { o.DeleteItem(&item(p)?, None)?; } Ok(()) }),
        Job::Undo(Undo::Gone(l)) | Job::Restore(l) => restore(l),
        Job::Empty => unsafe { SHEmptyRecycleBinW(Some(owner), None, 0) },
        Job::Zip(l, to) => tar(l.first().and_then(|p| p.parent()), ["-a", "-c", "-f"].iter().map(|s| s.to_string()).chain([to.to_string_lossy().to_string()]).chain(l.iter().filter_map(|p| p.file_name()).map(|n| format!("./{}", n.to_string_lossy()))).collect()).inspect(|_| if let Ok(mut n) = notes.lock() { n.made.push(to.clone()); }),
        Job::Unzip(p) => { let to = free(&p.with_extension("")); std::fs::create_dir(&to).map_err(windows::core::Error::from).and_then(|_| tar(Some(&to), vec!["-x".into(), "-f".into(), p.to_string_lossy().to_string()])).inspect(|_| if let Ok(mut n) = notes.lock() { n.made.push(to.clone()); }).inspect_err(|_| { let _ = std::fs::remove_dir(&to); }) }
    };
    tell(1001);
    AT_WORK.set(None);
    let n = std::mem::take(&mut *notes.lock().unwrap_or_else(|e| e.into_inner()));
    let new: Vec<PathBuf> = n.made.iter().cloned().chain(n.back.iter().map(|b| b.0.clone())).collect();
    let undo = if matches!(j, Job::Undo(_)) { None } else if let Job::Many(l) = j {
        // Report only final names
        Some(Undo::Named(l.iter().filter(|x| r.is_ok() || new.contains(&x.0.with_file_name(&x.1))).filter_map(|x| Some((x.0.with_file_name(&x.1), x.0.file_name()?.to_string_lossy().to_string()))).collect()))
    } else if !n.back.is_empty() { Some(Undo::Back(n.back)) } else if !n.made.is_empty() { Some(Undo::Made(n.made)) } else if !n.gone.is_empty() { Some(Undo::Gone(n.gone)) } else { None };
    // Cancelled by the user
    let error = r.err().filter(|e| ![ERROR_CANCELLED.to_hresult(), E_ABORT, HRESULT(0x80270000u32 as i32)].contains(&e.code())).map(|e| e.message().trim().to_string());
    Done { undo, new, error }
}
/// Windows' own tar.exe (bsdtar): reads and writes ZIP, reads 7z and rar
fn tar(at: Option<&Path>, args: Vec<String>) -> windows::core::Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32\\tar.exe");
    let o = std::process::Command::new(exe).args(args).current_dir(at.unwrap_or(Path::new("."))).creation_flags(0x0800_0000).output()?;
    if o.status.success() { Ok(()) } else { Err(windows::core::Error::new(E_FAIL, String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("The archive cannot be read"))) }
}
fn restore(l: &[PathBuf]) -> windows::core::Result<()> {
    unsafe {
        let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut got = [const { None }; 1];
            let mut n = 0;
            let _ = e.Next(&mut got, Some(&mut n));
            let Some(i) = got[0].take().filter(|_| n == 1) else { break };
            if !l.contains(&path(&i)) { continue; }
            let m: IContextMenu = i.BindToHandler(None, &BHID_SFUIObject)?;
            // InvokeCommand needs QueryContextMenu first. 0x400: CMIC_MASK_FLAG_NO_UI.
            let h = CreatePopupMenu()?;
            let _ = m.QueryContextMenu(h, 0, 1, 0x7FFF, CMF_NORMAL);
            let r = m.InvokeCommand(&CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, fMask: 0x400, lpVerb: s!("undelete"), nShow: SW_SHOWNORMAL.0, ..Default::default() });
            let _ = DestroyMenu(h);
            r?;
        }
    }
    Ok(())
}
/// "Name (2)" if the name is taken
pub fn free(p: &Path) -> PathBuf {
    if !p.exists() { return p.into(); }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), if p.is_dir() { String::new() } else { p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default() });
    (2..).map(|n| p.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

thread_local!(static OWN: std::cell::RefCell<(Vec<PathBuf>, bool)> = const { std::cell::RefCell::new((vec![], false)) });
/// CF_HDROP with the preferred drop effect
pub fn put(me: HWND, l: &[PathBuf], cut: bool) -> bool {
    if crate::DRY { OWN.set((l.to_vec(), cut)); return true; }
    let mut b: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect(); // DROPFILES: where the names begin, then: names in UTF-16
    b.extend(l.iter().flat_map(|p| p.to_string_lossy().encode_utf16().chain([0]).collect::<Vec<_>>()).chain([0]).flat_map(u16::to_le_bytes));
    let how = if cut { DROPEFFECT_MOVE.0 } else { DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 };
    unsafe {
        if OpenClipboard(Some(me)).is_err() { return false; }
        let _ = EmptyClipboard();
        let give = |kind: u32, b: &[u8]| GlobalAlloc(GMEM_MOVEABLE, b.len()).is_ok_and(|g| { let p = GlobalLock(g) as *mut u8; if p.is_null() { return false; } std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(g); SetClipboardData(kind, Some(HANDLE(g.0))).is_ok() });
        let ok = give(CF_HDROP.0 as u32, &b) && give(RegisterClipboardFormatW(w!("Preferred DropEffect")), &how.to_le_bytes());
        let _ = CloseClipboard();
        ok
    }
}
/// Files from the clipboard. `true`: cut.
pub fn get(me: HWND) -> Option<(Vec<PathBuf>, bool)> {
    if crate::DRY { return Some(OWN.with_borrow(|o| o.clone())).filter(|o| !o.0.is_empty()); }
    unsafe {
        OpenClipboard(Some(me)).ok()?;
        let l = GetClipboardData(CF_HDROP.0 as u32).ok().map(|h| { let d = HDROP(h.0); (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])) }).collect::<Vec<_>>() });
        let cut = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))).ok().is_some_and(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u32; let v = !p.is_null() && GlobalSize(g) >= 4 && p.read_unaligned() & DROPEFFECT_MOVE.0 != 0; let _ = GlobalUnlock(g); v });
        let _ = CloseClipboard();
        l.filter(|l| !l.is_empty()).map(|l| (l, cut))
    }
}
pub fn has() -> bool { unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() } }

pub fn array(l: &[PathBuf]) -> Option<IShellItemArray> {
    unsafe {
        let ids: Vec<*mut ITEMIDLIST> = l.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path()))).filter(|p| !p.is_null()).collect();
        let a = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|p| *p as *const ITEMIDLIST).collect::<Vec<_>>()).ok();
        for i in ids { ILFree(Some(i)); }
        a
    }
}
/// DoDragDrop, blocks until the button is released
pub fn drag(me: HWND, l: &[PathBuf]) {
    if crate::DRY { return; }
    unsafe { if let Some(d) = array(l).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok()) { let _ = SHDoDragDrop(Some(me), &d, None, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0)); } }
}
/// Drop target of a folder or program
pub fn landing(p: &Path) -> Option<IDropTarget> { unsafe { item(p).ok()?.BindToHandler(None, &BHID_SFUIObject).ok() } }
pub fn properties(me: HWND, l: &[PathBuf]) {
    if crate::DRY { return; }
    unsafe {
        if let [p] = l { let _ = SHObjectProperties(Some(me), SHOP_FILEPATH, &HSTRING::from(p.as_path()), None); }
        else if let Some(d) = array(l).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok()) { let _ = SHMultiFileProperties(&d, 0); }
    }
}

thread_local!(static MENU: std::cell::RefCell<Option<IContextMenu3>> = const { std::cell::RefCell::new(None) });
/// Dark classic menus: uxtheme ordinals 135 and 136, undocumented but stable since 1903. Without them the menu stays light.
pub fn menus_dark(dark: bool) {
    use windows::{Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW}, core::PCSTR};
    unsafe {
        let Ok(m) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        let (Some(mode), Some(flush)) = (GetProcAddress(m, PCSTR(135 as _)), GetProcAddress(m, PCSTR(136 as _))) else { return };
        // 2: force dark, 3: force light
        std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn(i32) -> i32>(mode)(if dark { 2 } else { 3 });
        std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn()>(flush)();
    }
}
/// Finds what a drag moved or added, because Windows doesn't report it
pub fn dragged(l: &[PathBuf], to: &Path, before: &[bool]) -> Option<Undo> {
    let there: Vec<(PathBuf, PathBuf, bool)> = l.iter().zip(before).filter_map(|(p, was)| { let t = to.join(p.file_name()?); (!was && t.exists()).then(|| (t, p.clone(), p.exists())) }).collect();
    let (copied, moved): (Vec<_>, Vec<_>) = there.into_iter().partition(|t| t.2);
    if !moved.is_empty() { Some(Undo::Back(moved.into_iter().map(|t| (t.0, t.1)).collect())) } else if !copied.is_empty() { Some(Undo::Made(copied.into_iter().map(|t| t.0).collect())) } else { None }
}

/// Explorer's full context menu. Blocks until it is closed.
pub fn windows_menu(me: HWND, l: &[PathBuf], folder: Option<&Path>, at: POINT) {
    use windows::core::Interface;
    unsafe {
        let m: Option<IContextMenu> = if l.is_empty() { folder.and_then(|f| item(f).ok()?.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject).ok()?.CreateViewObject::<IContextMenu>(me).ok()) } else { array(l).and_then(|a| a.BindToHandler(None, &BHID_SFUIObject).ok()) };
        let (Some(m), Ok(h)) = (m, CreatePopupMenu()) else { return };
        if m.QueryContextMenu(h, 0, 1, 0x7FFF, CMF_NORMAL | CMF_EXPLORE).is_ok() {
            MENU.set(m.cast().ok());
            let n = TrackPopupMenuEx(h, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, me, None).0;
            MENU.set(None);
            if n > 0 {
                // CMIC_MASK_UNICODE and CMIC_MASK_ASYNCOK
                let dir = folder.or(l.first().and_then(|p| p.parent())).map(HSTRING::from).unwrap_or_default();
                let c = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | CMIC_MASK_PTINVOKE | 0x10_0000, hwnd: me, lpVerb: windows::core::PCSTR((n - 1) as usize as _), lpVerbW: PCWSTR((n - 1) as usize as _), lpDirectoryW: PCWSTR(dir.as_ptr()), nShow: SW_SHOWNORMAL.0, ptInvoke: at, ..Default::default() };
                if let Err(e) = m.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO) { crate::log(&format!("menu of Windows: {e}")); }
            }
        }
        let _ = DestroyMenu(h);
    }
}
/// Owner-drawn items need the messages of our window
pub fn menu_message(m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { let c = MENU.with_borrow(|c| c.clone())?; let mut r = LRESULT(0); unsafe { c.HandleMenuMsg2(m, w, l, Some(&mut r)) }.is_ok().then_some(r) }

/// IDropTarget. `over`: hit test and highlight.
#[implement(IDropTarget)]
pub struct Land { pub me: isize, pub over: fn(isize, Option<POINTL>) -> Option<PathBuf> }
thread_local!(static LANDING: std::cell::RefCell<(Option<PathBuf>, Option<IDropTarget>, Option<IDataObject>)> = Default::default());
impl Land_Impl {
    /// Forwards to the folder's own drop target, so modifier keys behave like in Explorer
    fn go(&self, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> {
        let to = (self.over)(self.me, Some(*at));
        let (was, data) = LANDING.with_borrow_mut(|n| if n.0 == to { (None, None) } else { let old = n.1.take(); n.0 = to.clone(); (Some(old), n.2.clone()) });
        if let Some(old) = was {
            if let Some(o) = old { unsafe { let _ = o.DragLeave(); } }
            let new = to.as_deref().and_then(landing);
            LANDING.with_borrow_mut(|n| n.1 = new.clone());
            if let (Some(t), Some(d)) = (new, data) { unsafe { let mut h = *how; *how = if t.DragEnter(&d, k, *at, &mut h).is_ok() { h } else { DROPEFFECT_NONE }; } return Ok(()); }
        }
        let t = LANDING.with_borrow(|n| n.1.clone());
        unsafe { match t { Some(t) => t.DragOver(k, *at, how)?, None => *how = DROPEFFECT_NONE } }
        Ok(())
    }
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Land_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { LANDING.set((None, None, d.cloned())); self.go(k, at, how) }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { self.go(k, at, how) }
    fn DragLeave(&self) -> windows::core::Result<()> { let t = LANDING.take().1; (self.over)(self.me, None); if let Some(t) = t { unsafe { t.DragLeave()?; } } Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { let t = LANDING.take().1; (self.over)(self.me, None); unsafe { match (t, d.as_ref()) { (Some(t), Some(d)) => t.Drop(d, k, *at, how), _ => { *how = DROPEFFECT_NONE; Ok(()) } } } }
}

#[cfg(test)]
mod tests {
    use super::{super::list, *};
    /// Real files in a temp folder: every operation and its undo
    #[test]
    fn there_and_back() {
        unsafe { let _ = OleInitialize(None); }
        let d = std::env::temp_dir().join(format!("hyper-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("to")).unwrap();
        let (a, to) = (d.join("a.txt"), d.join("to"));
        std::fs::write(&a, "hello").unwrap();
        let go = |j: Job| { let r = run(&j, HWND::default()); assert!(r.error.is_none(), "{j:?}: {:?}", r.error); r };
        let r = go(Job::Copy(vec![a.clone()], to.clone()));
        assert!(to.join("a.txt").exists() && r.undo == Some(Undo::Made(vec![to.join("a.txt")])));
        go(Job::Undo(r.undo.unwrap()));
        assert!(!to.join("a.txt").exists() && a.exists());
        let r = go(Job::Move(vec![a.clone()], to.clone()));
        assert!(to.join("a.txt").exists() && !a.exists());
        go(Job::Undo(r.undo.unwrap()));
        assert!(a.exists());
        let r = go(Job::Rename(a.clone(), "b.txt".into()));
        assert!(d.join("b.txt").exists());
        go(Job::Undo(r.undo.unwrap()));
        assert!(a.exists());
        let r = go(Job::Copy(vec![a.clone()], d.clone()));
        assert_eq!(list::read(&d).unwrap().iter().filter(|i| !i.dir).count(), 2);
        go(Job::Undo(r.undo.unwrap()));
        let r = go(Job::Delete(vec![a.clone()], false));
        assert!(!a.exists());
        let Some(Undo::Gone(l)) = &r.undo else { panic!("{:?}", r.undo) };
        assert!(list::bin().iter().any(|i| l.contains(&i.path) && i.from == d.to_string_lossy()));
        go(Job::Undo(r.undo.unwrap()));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "hello");
        go(Job::Zip(vec![a.clone(), to.clone()], d.join("x.zip")));
        go(Job::Unzip(d.join("x.zip")));
        assert_eq!(std::fs::read_to_string(d.join("x").join("a.txt")).unwrap(), "hello");
        assert_eq!(free(&a), d.join("a (2).txt"));
        std::fs::rename(&a, to.join("a.txt")).unwrap();
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[false]), Some(Undo::Back(vec![(to.join("a.txt"), a.clone())])));
        go(Job::Undo(Undo::Back(vec![(to.join("a.txt"), a.clone())])));
        std::fs::copy(&a, to.join("a.txt")).unwrap();
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[false]), Some(Undo::Made(vec![to.join("a.txt")])));
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[true]), None);
        std::fs::remove_dir_all(&d).unwrap();
        // Removes the test's files from the recycle bin
        for i in list::bin().iter().filter(|i| i.from.starts_with(&*d.to_string_lossy())) { let _ = std::fs::remove_file(&i.path); let _ = std::fs::remove_file(i.path.with_file_name(i.path.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1))); }
        assert!(!list::bin().iter().any(|i| i.from.starts_with(&*d.to_string_lossy())));
    }
}
