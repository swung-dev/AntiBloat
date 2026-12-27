//! Copying, moving, deleting. Windows itself does it, with its own window for progress and for files of the same name.
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};
use windows::{
    Win32::{Foundation::*, System::{Com::*, DataExchange::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}},
    core::{HRESULT, HSTRING, PCWSTR, Ref, implement, s, w},
};

/// How to take back what was done last.
#[derive(Clone, Debug, PartialEq)]
pub enum Undo { /** Where it is, where it was. */ Back(Vec<(PathBuf, PathBuf)>), /** Made anew: into the bin with it. */ Made(Vec<PathBuf>), /** Lies in the bin under this name. */ Gone(Vec<PathBuf>), /** Under another name, with the one it had. */ Named(Vec<(PathBuf, String)>) }
#[derive(Clone, Debug)]
pub enum Job { Copy(Vec<PathBuf>, PathBuf), Move(Vec<PathBuf>, PathBuf), Delete(Vec<PathBuf>, bool), Rename(PathBuf, String), /** Many at once. They may take each other's names. */ Many(Vec<(PathBuf, String)>), Undo(Undo), Restore(Vec<PathBuf>), Empty, Zip(Vec<PathBuf>, PathBuf), Unzip(PathBuf) }
/// What came of it: a way back, and files to mark.
#[derive(Default, Debug)]
pub struct Done { pub undo: Option<Undo>, pub new: Vec<PathBuf>, pub error: Option<String> }

fn item(p: &Path) -> windows::core::Result<IShellItem> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None) } }
fn path(i: &IShellItem) -> PathBuf { unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s.into() }).unwrap_or_default() } }

#[derive(Default)]
struct Notes { back: Vec<(PathBuf, PathBuf)>, made: Vec<PathBuf>, gone: Vec<PathBuf> }
thread_local!(/** What this thread is doing, for which window, and when the desktop was told last. */ static AT_WORK: std::cell::Cell<Option<(usize, isize, std::time::Instant)>> = const { std::cell::Cell::new(None) });
/// The bar shows how far it is, if the user wants that. Four times a second are enough. Above 1000: it is over.
fn tell(part: usize) {
    let Some((what, from, last)) = AT_WORK.get() else { return };
    if crate::DRY || part <= 1000 && last.elapsed().as_millis() < 250 { return; }
    AT_WORK.set(Some((what, from, std::time::Instant::now())));
    crate::ui::win::post(crate::ui::win::hub(), crate::shell::JOB, part.min(1001) | what << 16, from);
}
/// Windows tells about each file as soon as it is done.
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

/// Whether "Controlled folder access" of Windows Security watches over this folder. Windows only says that something is not there, which helps nobody.
pub fn guarded(p: &Path) -> bool {
    crate::sys::reg::dword(crate::sys::reg::Root::Machine, r"SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access", "EnableControlledFolderAccess") == Some(1)
        && [FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music, FOLDERID_Favorites].iter().any(|i| super::list::known(i).is_some_and(|k| p.starts_with(k)))
}
/// Needs COM on this thread, and may take long. `owner`: the window that Windows' own dialogs belong to.
pub fn run(j: &Job, owner: HWND) -> Done {
    // A test may only work on files that it has made
    #[cfg(test)]
    {
        let own = |p: &Path| p.starts_with(std::env::temp_dir()) && p.to_string_lossy().contains("antibloat-");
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
        // A copy into the same folder gets another name instead of a question
        Job::Copy(l, to) => work(false, &|o| unsafe { if l.iter().any(|p| p.parent() == Some(to)) { o.SetOperationFlags(FOF_NOCONFIRMMKDIR | FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION)?; } let d = item(to)?; for p in l { o.CopyItem(&item(p)?, &d, None, None)?; } Ok(()) }),
        Job::Move(l, to) => work(false, &|o| unsafe { let d = item(to)?; for p in l.iter().filter(|p| p.parent() != Some(to)) { o.MoveItem(&item(p)?, &d, None, None)?; } Ok(()) }),
        // Into the bin without a question, for good only with one
        Job::Delete(l, forever) => work(!forever, &|o| unsafe { if *forever { o.SetOperationFlags(FILEOPERATION_FLAGS(FOFX_SHOWELEVATIONPROMPT.0))?; } else { o.SetOperationFlags(FILEOPERATION_FLAGS(FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0 | FOFX_SHOWELEVATIONPROMPT.0 | FOFX_RECYCLEONDELETE.0 | FOFX_ADDUNDORECORD.0))?; } for p in l { o.DeleteItem(&item(p)?, None)?; } Ok(()) }),
        Job::Many(l) | Job::Undo(Undo::Named(l)) => {
            let old: std::collections::HashSet<String> = l.iter().filter_map(|x| x.0.file_name()).map(|n| n.to_string_lossy().to_lowercase()).collect();
            // Whoever goes to a name that is still taken steps aside first
            let (wait, now): (Vec<_>, Vec<_>) = l.iter().partition(|x| old.contains(&x.1.to_lowercase()));
            let aside = |n: usize| format!("~antibloat {} {n}", std::process::id());
            let mut r = Ok(());
            if !wait.is_empty() { r = work(true, &|o| unsafe { for (n, x) in wait.iter().enumerate() { o.RenameItem(&item(&x.0)?, &HSTRING::from(aside(n)), None)?; } Ok(()) }); }
            if r.is_ok() && !now.is_empty() { r = work(false, &|o| unsafe { for x in &now { o.RenameItem(&item(&x.0)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            if r.is_ok() && !wait.is_empty() { r = work(false, &|o| unsafe { for (n, x) in wait.iter().enumerate() { let p = x.0.with_file_name(aside(n)); o.RenameItem(&item(&p)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            // Nobody may be left with a name that only stood for a moment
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
        // What really has its new name. The steps in between are nobody's business
        Some(Undo::Named(l.iter().filter(|x| r.is_ok() || new.contains(&x.0.with_file_name(&x.1))).filter_map(|x| Some((x.0.with_file_name(&x.1), x.0.file_name()?.to_string_lossy().to_string()))).collect()))
    } else if !n.back.is_empty() { Some(Undo::Back(n.back)) } else if !n.made.is_empty() { Some(Undo::Made(n.made)) } else if !n.gone.is_empty() { Some(Undo::Gone(n.gone)) } else { None };
    // Somebody pressed Cancel: nothing to report
    let error = r.err().filter(|e| ![ERROR_CANCELLED.to_hresult(), E_ABORT, HRESULT(0x80270000u32 as i32)].contains(&e.code())).map(|e| e.message().trim().to_string());
    Done { undo, new, error }
}
/// Windows brings tar along since 2018. It reads and writes ZIP as well, and reads 7z and rar.
fn tar(at: Option<&Path>, args: Vec<String>) -> windows::core::Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32\\tar.exe");
    let o = std::process::Command::new(exe).args(args).current_dir(at.unwrap_or(Path::new("."))).creation_flags(0x0800_0000).output()?;
    if o.status.success() { Ok(()) } else { Err(windows::core::Error::new(E_FAIL, String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("The archive cannot be read"))) }
}
/// Takes files out of the bin, to where they were.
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
            // Windows wants to be asked for its menu before it takes an order from it. 0x400: without a question
            let h = CreatePopupMenu()?;
            let _ = m.QueryContextMenu(h, 0, 1, 0x7FFF, CMF_NORMAL);
            let r = m.InvokeCommand(&CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, fMask: 0x400, lpVerb: s!("undelete"), nShow: SW_SHOWNORMAL.0, ..Default::default() });
            let _ = DestroyMenu(h);
            r?;
        }
    }
    Ok(())
}
/// "Name (2)" if there is one of this name.
pub fn free(p: &Path) -> PathBuf {
    if !p.exists() { return p.into(); }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), if p.is_dir() { String::new() } else { p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default() });
    (2..).map(|n| p.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

thread_local!(static OWN: std::cell::RefCell<(Vec<PathBuf>, bool)> = const { std::cell::RefCell::new((vec![], false)) });
/// Files for the clipboard, in the form that every program knows.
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
/// Files on the clipboard, and whether they are to be moved.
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

/// Several files as one thing for the shell of Windows.
pub fn array(l: &[PathBuf]) -> Option<IShellItemArray> {
    unsafe {
        let ids: Vec<*mut ITEMIDLIST> = l.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path()))).filter(|p| !p.is_null()).collect();
        let a = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|p| *p as *const ITEMIDLIST).collect::<Vec<_>>()).ok();
        for i in ids { ILFree(Some(i)); }
        a
    }
}
/// Drags files out of the window, until the button is let go.
pub fn drag(me: HWND, l: &[PathBuf]) {
    if crate::DRY { return; }
    unsafe { if let Some(d) = array(l).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok()) { let _ = SHDoDragDrop(Some(me), &d, None, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0)); } }
}
/// What Windows itself does with things that are dropped on this folder or program.
pub fn landing(p: &Path) -> Option<IDropTarget> { unsafe { item(p).ok()?.BindToHandler(None, &BHID_SFUIObject).ok() } }
pub fn properties(me: HWND, l: &[PathBuf]) {
    if crate::DRY { return; }
    unsafe {
        if let [p] = l { let _ = SHObjectProperties(Some(me), SHOP_FILEPATH, &HSTRING::from(p.as_path()), None); }
        else if let Some(d) = array(l).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok()) { let _ = SHMultiFileProperties(&d, 0); }
    }
}

thread_local!(static MENU: std::cell::RefCell<Option<IContextMenu3>> = const { std::cell::RefCell::new(None) });
/// Classic menus of this program in the right colour. Windows has this for its own programs: entries 135 and 136 of uxtheme, without a name, the same since 2019. If they are missing, the menu stays light.
pub fn menus_dark(dark: bool) {
    use windows::{Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW}, core::PCSTR};
    unsafe {
        let Ok(m) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        let (Some(mode), Some(flush)) = (GetProcAddress(m, PCSTR(135 as _)), GetProcAddress(m, PCSTR(136 as _))) else { return };
        // 2 always dark, 3 always light
        std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn(i32) -> i32>(mode)(if dark { 2 } else { 3 });
        std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn()>(flush)();
    }
}
/// What has moved or appeared through a drag. Windows does that itself and does not say.
pub fn dragged(l: &[PathBuf], to: &Path, before: &[bool]) -> Option<Undo> {
    let there: Vec<(PathBuf, PathBuf, bool)> = l.iter().zip(before).filter_map(|(p, was)| { let t = to.join(p.file_name()?); (!was && t.exists()).then(|| (t, p.clone(), p.exists())) }).collect();
    let (copied, moved): (Vec<_>, Vec<_>) = there.into_iter().partition(|t| t.2);
    if !moved.is_empty() { Some(Undo::Back(moved.into_iter().map(|t| (t.0, t.1)).collect())) } else if !copied.is_empty() { Some(Undo::Made(copied.into_iter().map(|t| t.0).collect())) } else { None }
}

/// The menu of Windows with everything that other programs have added. Stays until something is chosen.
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
                // 0x4000: the names are UTF-16, 0x100000: it may take its time
                let dir = folder.or(l.first().and_then(|p| p.parent())).map(HSTRING::from).unwrap_or_default();
                let c = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | CMIC_MASK_PTINVOKE | 0x10_0000, hwnd: me, lpVerb: windows::core::PCSTR((n - 1) as usize as _), lpVerbW: PCWSTR((n - 1) as usize as _), lpDirectoryW: PCWSTR(dir.as_ptr()), nShow: SW_SHOWNORMAL.0, ptInvoke: at, ..Default::default() };
                if let Err(e) = m.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO) { crate::log(&format!("menu of Windows: {e}")); }
            }
        }
        let _ = DestroyMenu(h);
    }
}
/// Parts of that menu draw themselves and need the messages of our window.
pub fn menu_message(m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { let c = MENU.with_borrow(|c| c.clone())?; let mut r = LRESULT(0); unsafe { c.HandleMenuMsg2(m, w, l, Some(&mut r)) }.is_ok().then_some(r) }

/// The window as a place where things can be dropped. `over`: which folder is under the pointer, and shows it.
#[implement(IDropTarget)]
pub struct Land { pub me: isize, pub over: fn(isize, Option<POINTL>) -> Option<PathBuf> }
thread_local!(static LANDING: std::cell::RefCell<(Option<PathBuf>, Option<IDropTarget>, Option<IDataObject>)> = Default::default());
impl Land_Impl {
    /// Hands everything on to Windows' own target for the folder, so copy or move, and all keys, are as in Explorer.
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
    /// Real files in a folder of its own under Temp: made, copied, moved, renamed, deleted, zipped, and each step taken back.
    #[test]
    fn there_and_back() {
        unsafe { let _ = OleInitialize(None); }
        let d = std::env::temp_dir().join(format!("antibloat-files-{}", std::process::id()));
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
        // As after a drag: moved, copied, and one that was there before
        std::fs::rename(&a, to.join("a.txt")).unwrap();
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[false]), Some(Undo::Back(vec![(to.join("a.txt"), a.clone())])));
        go(Job::Undo(Undo::Back(vec![(to.join("a.txt"), a.clone())])));
        std::fs::copy(&a, to.join("a.txt")).unwrap();
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[false]), Some(Undo::Made(vec![to.join("a.txt")])));
        assert_eq!(dragged(std::slice::from_ref(&a), &to, &[true]), None);
        std::fs::remove_dir_all(&d).unwrap();
        // Nothing of the test stays in the bin of the user: the file itself and Windows' note about it
        for i in list::bin().iter().filter(|i| i.from.starts_with(&*d.to_string_lossy())) { let _ = std::fs::remove_file(&i.path); let _ = std::fs::remove_file(i.path.with_file_name(i.path.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1))); }
        assert!(!list::bin().iter().any(|i| i.from.starts_with(&*d.to_string_lossy())));
    }
}
