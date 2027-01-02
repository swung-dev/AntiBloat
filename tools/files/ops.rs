//! Copy, move, delete through IFileOperation, with Windows' own progress and conflict dialogs.
use super::pack;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::Instant};
use windows::{
    Win32::{Foundation::*, Storage::FileSystem::GetLongPathNameW, System::{Com::*, DataExchange::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}},
    core::{HRESULT, HSTRING, PCWSTR, Ref, implement, s, w},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Undo { /** Now, before */ Back(Vec<(PathBuf, PathBuf)>), /** Created, undo recycles it */ Made(Vec<PathBuf>), /** In the recycle bin under this name */ Gone(Vec<PathBuf>), /** Now, before */ Named(Vec<(PathBuf, String)>) }
#[derive(Clone, Debug)]
pub enum Job { Copy(Vec<PathBuf>, PathBuf), Move(Vec<PathBuf>, PathBuf), Delete(Vec<PathBuf>, bool), Rename(PathBuf, String), /** Batch rename, names may be swapped */ Many(Vec<(PathBuf, String)>), Undo(Undo), Restore(Vec<PathBuf>), Empty, Zip(Vec<PathBuf>, PathBuf), Unzip(PathBuf) }
#[derive(Default, Debug)]
pub struct Done { pub undo: Option<Undo>, pub new: Vec<PathBuf>, pub error: Option<String>, /** Something worth to know, though it worked */ pub say: Option<String> }

fn item(p: &Path) -> windows::core::Result<IShellItem> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None) } }
fn path(i: &IShellItem) -> PathBuf {
    let text = |how| unsafe { i.GetDisplayName(how).map(|p| { let s = p.as_wide().to_vec(); CoTaskMemFree(Some(p.0 as _)); PathBuf::from(std::ffi::OsString::from_wide(&s)) }).unwrap_or_default() };
    // Paths of more than 260 letters come as "\\?\C:\..." or as "LONGNA~1\FILENA~1.TXT"
    let plain = |p: PathBuf| match p.to_str() { Some(s) => match s.strip_prefix(r"\\?\UNC\") { Some(s) => format!(r"\\{s}").into(), None => s.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(p) }, None => p };
    let p = plain(text(SIGDN_DESKTOPABSOLUTEPARSING));
    if !p.to_string_lossy().contains('~') { return p; }
    // The item knows its real name also when it is gone, and its folder is still there
    let long = |p: &Path| { let mut b = vec![0u16; 1 << 15]; let n = unsafe { GetLongPathNameW(&HSTRING::from(p), Some(&mut b)) } as usize; (1..b.len()).contains(&n).then(|| plain(std::ffi::OsString::from_wide(&b[..n]).into())) };
    p.parent().and_then(long).zip(text(SIGDN_PARENTRELATIVEPARSING).file_name()).map_or(p, |(d, n)| d.join(n))
}
/// Also a link that leads nowhere
fn there(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok() }

/// `kept`: was there before, so it is not ours to take back. Something was put into it, or it was replaced.
#[derive(Default)]
struct Notes { back: Vec<(PathBuf, PathBuf)>, made: Vec<PathBuf>, gone: Vec<PathBuf>, kept: HashSet<String> }
impl Notes { fn ours(&self, p: &Path) -> bool { !self.kept.contains(&p.to_string_lossy().to_lowercase()) } }
thread_local!(/** Current job of this thread: window, last report */ static AT_WORK: std::cell::Cell<Option<(usize, isize, Instant)>> = const { std::cell::Cell::new(None) });
/// Progress for the bar, 4 times a second. Values above 1000: finished.
fn tell(part: usize) {
    let Some((what, from, last)) = AT_WORK.get() else { return };
    if crate::DRY || part <= 1000 && last.elapsed().as_millis() < 250 { return; }
    AT_WORK.set(Some((what, from, Instant::now())));
    crate::ui::win::post(crate::ui::win::hub(), crate::shell::JOB, part.min(1001) | what << 16, from);
}
/// IFileOperationProgressSink
#[implement(IFileOperationProgressSink)]
struct Sink(Arc<Mutex<Notes>>);
impl Sink_Impl {
    fn note(&self, r: HRESULT, new: Ref<IShellItem>, f: impl FnOnce(&mut Notes, PathBuf)) { if r.is_ok() && let Some(n) = new.as_ref() && let Ok(mut l) = self.0.lock() { f(&mut l, path(n)); } }
    /// Comes before each of them, also for what is inside of a folder that is there already
    fn before(&self, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) {
        let (Some(i), Some(d)) = (i.as_ref(), d.as_ref()) else { return };
        let to = path(d).join(if n.is_null() || unsafe { n.as_wide() }.is_empty() { path(i).file_name().map(PathBuf::from).unwrap_or_default() } else { unsafe { std::ffi::OsString::from_wide(n.as_wide()) }.into() });
        if there(&to) && let Ok(mut l) = self.0.lock() { l.kept.insert(to.to_string_lossy().to_lowercase()); }
    }
}
#[allow(non_snake_case, unused_variables)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, r: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { Ok(()) }
    fn PostRenameItem(&self, f: u32, i: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { let was = i.as_ref().map(path).unwrap_or_default(); self.note(r, new, |l, p| l.back.push((p, was))); Ok(()) }
    fn PreMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { self.before(i, d, n); Ok(()) }
    fn PostMoveItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { let was = i.as_ref().map(path).unwrap_or_default(); self.note(r, new, |l, p| if l.ours(&p) { l.back.push((p, was)); }); Ok(()) }
    fn PreCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR) -> windows::core::Result<()> { self.before(i, d, n); Ok(()) }
    fn PostCopyItem(&self, f: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, n: &PCWSTR, r: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> { self.note(r, new, |l, p| if l.ours(&p) { l.made.push(p); }); Ok(()) }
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
/// It was that and nothing else: only a try tells
pub fn blocked(d: &Path) -> bool { guarded(d) && { let t = free(&d.join("hyper.tmp")); let r = std::fs::OpenOptions::new().write(true).create_new(true).open(&t); let _ = std::fs::remove_file(&t); r.is_err() } }
#[cfg(test)]
thread_local!(/** A folder that stands for the protected ones */ pub static GUARDED: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) });
/// Into the bin without a question. Where there is none, or it is too small, Windows asks before something is gone for good.
const TO_BIN: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0 | FOFX_SHOWELEVATIONPROMPT.0 | FOFX_RECYCLEONDELETE.0 | FOFX_ADDUNDORECORD.0 | TESTS.0);
const USUAL: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(FOF_NOCONFIRMMKDIR.0 | FOF_ALLOWUNDO.0 | FOFX_SHOWELEVATIONPROMPT.0 | FOFX_ADDUNDORECORD.0 | TESTS.0);
/// Nobody can press "Try again" on the desktop of a test, and Windows waits minutes for that
const TESTS: FILEOPERATION_FLAGS = if cfg!(test) { FOF_NOERRORUI } else { FILEOPERATION_FLAGS(0) };
/// What to do with names that are in the target already
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clash { /** Windows asks */ Ask, /** The old ones go to the Recycle Bin */ Replace, Both, Skip }
/// What a copy or a move would meet: number of the file or folder in the job, the file, and the one that is there. Folders of the same name become one, so only what is in both counts.
pub fn clashes(j: &Job) -> Vec<(usize, PathBuf, PathBuf)> {
    let (Job::Copy(l, to) | Job::Move(l, to)) = j else { return vec![] };
    let mut out = vec![];
    let mut todo: Vec<(usize, PathBuf, PathBuf)> = l.iter().enumerate().rev().filter(|(_, p)| p.parent() != Some(to)).filter_map(|(n, p)| Some((n, p.clone(), to.join(p.file_name()?)))).collect();
    while let Some((n, a, b)) = todo.pop() {
        let (Ok(am), Ok(bm)) = (std::fs::symlink_metadata(&a), std::fs::symlink_metadata(&b)) else { continue };
        if am.is_dir() && bm.is_dir() { todo.extend(std::fs::read_dir(&a).into_iter().flatten().flatten().map(|e| (n, e.path(), b.join(e.file_name())))); } else { out.push((n, a, b)); }
    }
    out
}
/// The items of one folder share that of the folder. For thousands of them that saves most of the time.
#[derive(Default)]
struct Near(std::cell::RefCell<HashMap<PathBuf, IShellItem>>);
impl Near {
    fn folder(&self, d: &Path) -> windows::core::Result<IShellItem> { if let Some(i) = self.0.borrow().get(d) { return Ok(i.clone()); } let i = item(d)?; self.0.borrow_mut().insert(d.into(), i.clone()); Ok(i) }
    fn item(&self, p: &Path) -> windows::core::Result<IShellItem> { let (Some(d), Some(n)) = (p.parent(), p.file_name()) else { return item(p) }; unsafe { SHCreateItemFromRelativeName(&self.folder(d)?, &HSTRING::from(n), None) }.or_else(|_: windows::core::Error| item(p)) }
}
pub fn run(j: &Job, owner: HWND) -> Done { run_as(j, owner, Clash::Ask) }
/// Needs COM. Blocks. `owner`: parent of Windows' dialogs.
pub fn run_as(j: &Job, owner: HWND, how: Clash) -> Done {
    // Tests may only touch their own files
    #[cfg(test)]
    {
        let own = |p: &Path| p.starts_with(std::env::temp_dir()) && p.to_string_lossy().contains("hyper-") || p.to_string_lossy().contains("$R") && super::list::bin().iter().any(|i| i.path == p && i.from.contains("hyper-ops-"));
        let ok = match j { Job::Copy(l, t) | Job::Move(l, t) | Job::Zip(l, t) => own(t) && l.iter().all(|p| own(p)), Job::Delete(l, _) => l.iter().all(|p| own(p)), Job::Rename(p, _) | Job::Unzip(p) => own(p), Job::Many(l) | Job::Undo(Undo::Named(l)) => l.iter().all(|x| own(&x.0)), Job::Undo(Undo::Back(l)) => l.iter().all(|p| own(&p.0) && own(&p.1)), Job::Undo(Undo::Made(l)) => l.iter().all(|p| own(p)), Job::Undo(Undo::Gone(_)) | Job::Restore(_) => true, Job::Empty => false };
        if !ok { return Done { error: Some("not in a test".into()), ..Default::default() }; }
    }
    let notes = Arc::new(Mutex::new(Notes::default()));
    AT_WORK.set(match j { Job::Copy(..) => Some(0), Job::Move(..) => Some(1), Job::Delete(..) => Some(2), _ => None }.map(|n| (n, owner.0 as isize, Instant::now())));
    let mut say = None;
    let work = |quiet: bool, f: &dyn Fn(&IFileOperation) -> windows::core::Result<()>| -> windows::core::Result<()> {
        unsafe {
            let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            o.SetOperationFlags(FILEOPERATION_FLAGS(USUAL.0 | if quiet { FOF_NOCONFIRMATION.0 } else { 0 }))?;
            if !owner.is_invalid() { o.SetOwnerWindow(owner)?; }
            let sink: IFileOperationProgressSink = Sink(notes.clone()).into();
            let c = o.Advise(&sink)?;
            f(&o)?;
            let r = o.PerformOperations();
            let _ = o.Unadvise(c);
            // Skip and Cancel in a question are no mistake for Windows
            r.and_then(|()| if o.GetAnyOperationsAborted()?.as_bool() { Err(ERROR_CANCELLED.to_hresult().into()) } else { Ok(()) })
        }
    };
    let near = Near::default();
    let to_bin = |l: &[PathBuf]| work(true, &|o| unsafe { o.SetOperationFlags(TO_BIN)?; for p in l { o.DeleteItem(&near.item(p)?, None)?; } Ok(()) });
    let r = match j {
        Job::Copy(l, to) | Job::Move(l, to) => {
            let moves = matches!(j, Job::Move(..));
            let old = if how == Clash::Ask { vec![] } else { clashes(j) };
            let meets: HashSet<usize> = old.iter().map(|c| c.0).collect();
            // Into the folder where it is already is nothing for a move, and a copy gets a new name there
            let l = l.iter().enumerate().filter(|(n, p)| !(moves && p.parent() == Some(to)) && !(how == Clash::Skip && meets.contains(n)));
            let (new, same): (Vec<_>, Vec<_>) = l.partition(|(n, p)| p.parent() == Some(to) || how == Clash::Both && meets.contains(n));
            let mut r = Ok(());
            if how == Clash::Replace && !old.is_empty() {
                r = to_bin(&old.into_iter().map(|c| c.2).collect::<Vec<_>>());
                if let Ok(mut n) = notes.lock() { n.gone.clear(); }
                if r.is_ok() { say = Some("The replaced ones are in the Recycle Bin".into()); }
            }
            // Windows takes an empty list for a mistake
            for (l, more) in [(same, 0), (new, FOF_RENAMEONCOLLISION.0)] { if r.is_ok() && !l.is_empty() { r = work(false, &|o| unsafe {
                o.SetOperationFlags(FILEOPERATION_FLAGS(USUAL.0 | more))?;
                let d = item(to)?;
                for (_, p) in &l { let i = near.item(p)?; if moves { o.MoveItem(&i, &d, None, None)?; } else { o.CopyItem(&i, &d, None, None)?; } }
                Ok(())
            }); } }
            r
        }
        // Whoever deletes for good has asked before
        Job::Delete(l, false) => to_bin(l),
        Job::Delete(l, true) => work(true, &|o| unsafe { o.SetOperationFlags(FILEOPERATION_FLAGS(FOF_NOCONFIRMATION.0 | FOFX_SHOWELEVATIONPROMPT.0 | TESTS.0))?; for p in l { o.DeleteItem(&item(p)?, None)?; } Ok(()) }).inspect(|_| l.iter().for_each(|p| forget(p))),
        // Windows 11 would make such a file, and then hardly anything could open or delete it
        Job::Rename(_, n) if super::many::refused(n).is_some() => Err(windows::core::Error::new(E_INVALIDARG, "Windows does not take this name")),
        Job::Many(l) | Job::Undo(Undo::Named(l)) => {
            let old: std::collections::HashSet<String> = l.iter().filter_map(|x| x.0.file_name()).map(|n| n.to_string_lossy().to_lowercase()).collect();
            // Names that are still in use go through a temporary name first
            let (wait, now): (Vec<_>, Vec<_>) = l.iter().partition(|x| old.contains(&x.1.to_lowercase()));
            static TURN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let turn = TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let aside = |n: usize| format!("~hyper {} {turn} {n}", std::process::id());
            let mut r = Ok(());
            if !wait.is_empty() { r = work(true, &|o| unsafe { for (n, x) in wait.iter().enumerate() { o.RenameItem(&near.item(&x.0)?, &HSTRING::from(aside(n)), None)?; } Ok(()) }); }
            if r.is_ok() && !now.is_empty() { r = work(false, &|o| unsafe { for x in &now { o.RenameItem(&near.item(&x.0)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            if r.is_ok() && !wait.is_empty() { r = work(false, &|o| unsafe { for (n, x) in wait.iter().enumerate() { let p = x.0.with_file_name(aside(n)); o.RenameItem(&near.item(&p)?, &HSTRING::from(&x.1), None)?; } Ok(()) }); }
            // Whatever went wrong, nothing keeps its temporary name
            for (n, x) in wait.iter().enumerate() { let p = x.0.with_file_name(aside(n)); if there(&p) { let _ = std::fs::rename(&p, free(&x.0)); } }
            r
        }
        Job::Rename(p, n) => work(false, &|o| unsafe { o.RenameItem(&item(p)?, &HSTRING::from(n), None) }),
        // What was moved, renamed or thrown away by somebody else since then stays where it is
        Job::Undo(Undo::Back(l)) => { let l: Vec<_> = l.iter().rev().filter(|x| there(&x.0)).collect(); if l.is_empty() { Err(gone()) } else { work(false, &|o| unsafe { for (now, was) in &l { let (Some(d), Some(n)) = (was.parent(), was.file_name()) else { continue }; if !d.is_dir() { let _ = std::fs::create_dir_all(d); } o.MoveItem(&near.item(now)?, &near.folder(d)?, &HSTRING::from(n), None)?; } Ok(()) }) } }
        Job::Undo(Undo::Made(l)) => { let l: Vec<_> = l.iter().filter(|p| there(p)).cloned().collect(); if l.is_empty() { Err(gone()) } else { to_bin(&l) } }
        Job::Undo(Undo::Gone(l)) | Job::Restore(l) => restore(l),
        // It is empty already, that is all E_UNEXPECTED means here
        Job::Empty => unsafe { SHEmptyRecycleBinW(Some(owner), None, SHERB_NOCONFIRMATION) }.or_else(|e| if e.code() == E_UNEXPECTED { Ok(()) } else { Err(e) }),
        // Under another name until it is whole
        Job::Zip(l, to) => {
            let part = free(&with(to, ".part"));
            shown(owner, "Compressing", |go| pack::pack(l, &part, go)).and_then(|left| {
                let to = free(to);
                std::fs::rename(&part, &to)?;
                if left > 0 { say = Some(format!("Without {} that {} somewhere else", if left == 1 { "a link".into() } else { format!("{left} links") }, if left == 1 { "leads" } else { "lead" })); }
                if let Ok(mut n) = notes.lock() { n.made.push(to); }
                Ok(())
            }).inspect_err(|_| { let _ = std::fs::remove_file(&part); })
        }
        Job::Unzip(p) => {
            let to = p.with_extension("");
            let to = free(&if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("tar")) { to.with_extension("") } else { to });
            std::fs::create_dir(&to).map_err(windows::core::Error::from).and_then(|()| {
                let r = shown(owner, "Extracting", |go| pack::unpack(p, &to, pack::SPARE, go));
                // Stopped, or no room for it: nothing of it stays. Damaged: what could be read does.
                if r.as_ref().is_err_and(|e| e.code() == ERROR_CANCELLED.to_hresult() || [pack::TIGHT, pack::FULL].contains(&&*e.message())) { let _ = std::fs::remove_dir_all(&to); } else if r.is_err() { let _ = std::fs::remove_dir(&to); }
                if let Ok(mut n) = notes.lock() && there(&to) { n.made.push(alone(&to)); }
                if let Ok(left @ 1..) = r { say = Some(format!("{} of them {} left out, because {} out of the folder", left, if left == 1 { "was" } else { "were" }, if left == 1 { "it leads" } else { "they lead" })); }
                r.map(|_| ())
            })
        }
    };
    tell(1001);
    AT_WORK.set(None);
    let mut n = std::mem::take(&mut *notes.lock().unwrap_or_else(|e| e.into_inner()));
    (n.made, n.back) = (tops(n.made, |p| p), tops(n.back, |b| &b.0));
    let new: Vec<PathBuf> = n.made.iter().cloned().chain(n.back.iter().map(|b| b.0.clone())).collect();
    let cancelled = r.as_ref().is_err_and(|e| [ERROR_CANCELLED.to_hresult(), E_ABORT, HRESULT(0x80270000u32 as i32)].contains(&e.code()));
    let undo = match j {
        // It can be tried again
        Job::Undo(u) => { if r.is_ok() { say = Some("Undone".into()); } r.is_err().then(|| u.clone()) }
        // Only final names, and only of those that have them
        Job::Many(l) => Some(l.iter().map(|x| (x.0.with_file_name(&x.1), x)).filter(|(p, x)| there(p) && n.back.iter().any(|b| b.0.file_name() == p.file_name() && b.0.file_name() != x.0.file_name())).filter_map(|(p, x)| Some((p, x.0.file_name()?.to_string_lossy().to_string()))).collect::<Vec<_>>()).filter(|l| !l.is_empty()).map(Undo::Named),
        _ if !n.back.is_empty() => Some(Undo::Back(n.back)),
        _ if !n.made.is_empty() => Some(Undo::Made(n.made)),
        _ if !n.gone.is_empty() => Some(Undo::Gone(n.gone)),
        _ => None,
    };
    let error = r.err().filter(|_| !cancelled).map(|e| e.message().trim().to_string());
    Done { undo, new, error, say }
}
/// Windows tells of a new folder and of everything in it. The folder is enough: once it is taken back, the others would not be found.
fn tops<T>(l: Vec<T>, at: fn(&T) -> &Path) -> Vec<T> { let all: HashSet<PathBuf> = l.iter().map(|x| at(x).into()).collect(); l.into_iter().filter(|x| !at(x).ancestors().skip(1).any(|a| all.contains(a))).collect() }
fn gone() -> windows::core::Error { windows::core::Error::new(ERROR_FILE_NOT_FOUND.to_hresult(), "It is not there any more") }
/// "a.zip.part"
fn with(p: &Path, more: &str) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(more); s.into() }
/// The window of Windows that shows how far something is and can stop it. It comes when it takes longer.
fn shown(owner: HWND, title: &str, f: impl FnOnce(pack::Go) -> Result<usize, String>) -> windows::core::Result<usize> {
    let d: Option<IProgressDialog> = if owner.is_invalid() { None } else { unsafe { CoCreateInstance(&CLSID_ProgressDialog, None, CLSCTX_ALL) }.ok() };
    if let Some(d) = &d { unsafe { let _ = d.SetTitle(&HSTRING::from(title)); let _ = d.StartProgressDialog(Some(owner), None, PROGDLG_AUTOTIME, None); } }
    let mut last = Instant::now();
    let r = f(&mut |done, all| { let Some(d) = d.as_ref().filter(|_| last.elapsed().as_millis() > 150) else { return true }; last = Instant::now(); unsafe { let _ = d.SetProgress64(done, all); !d.HasUserCancelled().as_bool() } });
    if let Some(d) = &d { unsafe { let _ = d.StopProgressDialog(); } }
    r.map_err(|e| if e.is_empty() { ERROR_CANCELLED.to_hresult().into() } else { windows::core::Error::new(E_FAIL, e) })
}
/// An archive with a single folder in it: that one, without another around it
fn alone(to: &Path) -> PathBuf {
    let mut l = std::fs::read_dir(to).into_iter().flatten().flatten();
    let (Some(one), None) = (l.next(), l.next()) else { return to.into() };
    let aside = free(&with(to, ".part"));
    if !one.file_type().is_ok_and(|t| t.is_dir()) || std::fs::rename(one.path(), &aside).is_err() { return to.into(); }
    let _ = std::fs::remove_dir(to);
    let end = free(&to.with_file_name(one.file_name()));
    if std::fs::rename(&aside, &end).is_ok() { end } else { aside }
}
/// The bin keeps where a file was in a second one
fn forget(p: &Path) { if let Some(n) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R")) && !there(p) && p.components().any(|c| c.as_os_str().eq_ignore_ascii_case("$Recycle.Bin")) { let _ = std::fs::remove_file(p.with_file_name(format!("$I{n}"))); } }
fn restore(l: &[PathBuf]) -> windows::core::Result<()> {
    unsafe {
        let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut found = vec![];
        while found.len() < l.len() { let mut got = [const { None }; 1]; let _ = e.Next(&mut got, None); let Some(i) = got[0].take() else { break }; if l.contains(&path(&i)) { found.push(i); } }
        if found.is_empty() { return Err(gone()); }
        for i in found {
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
    if !there(p) { return p.into(); }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), if p.is_dir() { String::new() } else { p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default() });
    (2..).map(|n| p.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !there(p)).unwrap()
}

thread_local!(static OWN: std::cell::RefCell<(Vec<PathBuf>, bool)> = const { std::cell::RefCell::new((vec![], false)) });
/// CF_HDROP with the preferred drop effect
pub fn put(me: HWND, l: &[PathBuf], cut: bool) -> bool {
    if crate::DRY { OWN.set((l.to_vec(), cut)); return true; }
    let mut b: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect(); // DROPFILES: where the names begin, then: names in UTF-16
    b.extend(l.iter().flat_map(|p| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>()).chain([0]).flat_map(u16::to_le_bytes));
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
        let l = GetClipboardData(CF_HDROP.0 as u32).ok().map(|h| { let d = HDROP(h.0); (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(std::ffi::OsString::from_wide(&b[..b.len() - 1])) }).collect::<Vec<_>>() });
        let cut = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))).ok().is_some_and(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u32; let v = !p.is_null() && GlobalSize(g) >= 4 && p.read_unaligned() & DROPEFFECT_MOVE.0 != 0; let _ = GlobalUnlock(g); v });
        let _ = CloseClipboard();
        l.filter(|l| !l.is_empty()).map(|l| (l, cut))
    }
}
pub fn has() -> bool { unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() } }
pub fn forget_cut(me: HWND) {
    if crate::DRY { return OWN.set((vec![], false)); }
    unsafe { if OpenClipboard(Some(me)).is_ok() { let _ = EmptyClipboard(); let _ = CloseClipboard(); } }
}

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
    unsafe { if let Some(d) = data(l) { let _ = SHDoDragDrop(Some(me), &d, None, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0)); } }
}
fn data(l: &[PathBuf]) -> Option<IDataObject> { array(l).and_then(|a| unsafe { a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) }.ok()) }
/// The same, for a window with a `Land` of its own: a folder in it, and whether to move. The caller does that, with progress and a way back. Windows would do it by itself and say nothing.
pub fn pull(me: HWND, l: &[PathBuf]) -> Option<(PathBuf, bool)> { PULLED.set(Some(None)); drag(me, l); PULLED.take().flatten() }
thread_local!(/** Something of ours is on its way, and where it fell */ static PULLED: std::cell::RefCell<Option<Option<(PathBuf, bool)>>> = const { std::cell::RefCell::new(None) });
/// Drop target of a folder or program
pub fn landing(p: &Path) -> Option<IDropTarget> { unsafe { item(p).ok()?.BindToHandler(None, &BHID_SFUIObject).ok() } }
pub fn properties(me: HWND, l: &[PathBuf]) {
    if crate::DRY { return; }
    unsafe {
        if let [p] = l { let _ = SHObjectProperties(Some(me), SHOP_FILEPATH, &HSTRING::from(p.as_path()), None); }
        else if let Some(d) = data(l) { let _ = SHMultiFileProperties(&d, 0); }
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
/// The window of Windows for choosing a program. Blocks until it is closed.
pub fn open_with(me: HWND, p: &Path) {
    if crate::DRY { return; }
    let f = HSTRING::from(p);
    if let Err(e) = unsafe { SHOpenWithDialog(Some(me), &OPENASINFO { pcszFile: PCWSTR(f.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC }) } && e.code() != ERROR_CANCELLED.to_hresult() { crate::log(&format!("open with: {e}")); }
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
thread_local!(static LANDING: std::cell::RefCell<(Option<PathBuf>, Option<IDropTarget>, Option<IDataObject>, DROPEFFECT)> = Default::default());
impl Land_Impl {
    /// Forwards to the folder's own drop target, so modifier keys behave like in Explorer
    fn go(&self, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { let r = self.ask(k, at, how); LANDING.with_borrow_mut(|n| n.3 = unsafe { *how }); r }
    fn ask(&self, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> {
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
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { LANDING.set((None, None, d.cloned(), DROPEFFECT_NONE)); self.go(k, at, how) }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { self.go(k, at, how) }
    fn DragLeave(&self) -> windows::core::Result<()> { let t = LANDING.take().1; (self.over)(self.me, None); if let Some(t) = t { unsafe { t.DragLeave()?; } } Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, at: &POINTL, how: *mut DROPEFFECT) -> windows::core::Result<()> { let (to, t, _, last) = LANDING.take(); (self.over)(self.me, None);
        // A program as the target and shortcuts are up to Windows
        if PULLED.with_borrow(Option::is_some) && let Some(to) = to.filter(|p| p.is_dir()) && [DROPEFFECT_COPY, DROPEFFECT_MOVE].contains(&last) { PULLED.set(Some(Some((to, last == DROPEFFECT_MOVE)))); unsafe { *how = DROPEFFECT_NONE; if let Some(t) = t { let _ = t.DragLeave(); } } return Ok(()); }
        unsafe { match (t, d.as_ref()) { (Some(t), Some(d)) => t.Drop(d, k, *at, how), _ => { *how = DROPEFFECT_NONE; Ok(()) } } } }
}

#[cfg(test)]
mod tests {
    use super::{super::list, *};
    fn place(name: &str, files: &[&str]) -> PathBuf {
        crate::monkey::apart(name);
        let d = std::env::temp_dir().join(format!("hyper-ops-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in files { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); if f.ends_with('/') { std::fs::create_dir_all(p).unwrap(); } else { std::fs::write(p, f).unwrap(); } }
        d
    }
    /// All files below, sorted
    fn all(d: &Path) -> Vec<String> { let (mut l, mut todo) = (vec![], vec![d.to_path_buf()]); while let Some(x) = todo.pop() { for e in std::fs::read_dir(x).unwrap().flatten() { if e.file_type().unwrap().is_dir() { todo.push(e.path()); } else { l.push(e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/")); } } } l.sort(); l }
    fn go(j: Job) -> Done { let r = run(&j, HWND::default()); assert!(r.error.is_none(), "{j:?}: {:?}", r.error); r }
    fn sweep(d: &Path) {
        std::fs::remove_dir_all(d).unwrap();
        for i in list::bin().iter().filter(|i| i.from.contains(&*d.file_name().unwrap().to_string_lossy())) { let _ = if i.dir { std::fs::remove_dir_all(&i.path) } else { std::fs::remove_file(&i.path) }; forget(&i.path); }
    }
    fn junction(at: &Path, to: &Path) { assert!(crate::monkey::hidden("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).stdout(std::process::Stdio::null()).status().unwrap().success()); }
    /// Taking back a copy into a folder that was there before threw away everything in that folder
    #[test]
    fn what_was_there_before_stays() {
        let top = place("merge", &["0/a/F/new.txt", "0/a/F/sub/deep.txt", "0/b/F/old.txt", "0/b/F/sub/old deep.txt", "1/a/F/new.txt", "1/a/F/sub/deep.txt", "1/b/F/old.txt", "1/b/F/sub/old deep.txt"]);
        for moves in [false, true] {
            let d = top.join(if moves { "1" } else { "0" });
            let l = vec![d.join("a").join("F")];
            let r = go(if moves { Job::Move(l, d.join("b")) } else { Job::Copy(l, d.join("b")) });

            assert_eq!(all(&d.join("b")), ["F/new.txt", "F/old.txt", "F/sub/deep.txt", "F/sub/old deep.txt"]);
            if let Some(u) = r.undo { go(Job::Undo(u)); assert_eq!(all(&d), ["a/F/new.txt", "a/F/sub/deep.txt", "b/F/old.txt", "b/F/sub/old deep.txt"], "{moves}"); }
            assert!(d.join("b/F/old.txt").exists() && d.join("b/F/sub/old deep.txt").exists(), "{moves}: {:?}", all(&d));
        }
        sweep(&top);
    }
    #[test]
    fn links_are_never_followed() {
        let d = place("links", &["real/keep.txt", "in/own.txt", "to/"]);
        for n in ["way", "in\\way"] { junction(&d.join(n), &d.join("real")); }
        for p in ["way", "in"] {
            let r = go(Job::Delete(vec![d.join(p)], false));
            assert!(!there(&d.join(p)) && d.join("real/keep.txt").exists(), "{p}");
            go(Job::Undo(r.undo.unwrap()));
            assert!(there(&d.join(p)));
        }
        // For good, by itself and inside of a folder
        for p in ["way", "in"] { go(Job::Copy(vec![d.join("real")], d.join("to"))); assert!(go(Job::Delete(vec![d.join(p)], true)).undo.is_none()); assert!(!there(&d.join(p)) && d.join("real/keep.txt").exists(), "{p}"); go(Job::Delete(vec![d.join("to").join("real")], true)); }
        std::fs::create_dir(d.join("in")).unwrap();
        std::fs::write(d.join("in/own.txt"), "in/own.txt").unwrap();
        for n in ["way", "in\\way"] { junction(&d.join(n), &d.join("real")); }
        go(Job::Move(vec![d.join("way")], d.join("to")));
        assert!(d.join("real/keep.txt").exists() && std::fs::read_link(d.join("to/way")).is_ok_and(|t| t == d.join("real")), "the link has moved, not what it leads to");
        assert_eq!(list::weigh(&d.join("in"), &|| true), 10, "what it leads to counts somewhere else");
        for n in ["to/way", "in/way"] { std::fs::remove_dir(d.join(n)).unwrap(); }
        sweep(&d);
    }
    #[test]
    fn long_and_odd_names() {
        let d = place("long", &["plain.txt", "to/"]);
        let deep = d.join("l".repeat(180)).join("m".repeat(180));
        std::fs::create_dir_all(&deep).unwrap();
        let name = format!("{}.txt", "a long name ".repeat(12));
        for n in [&*name, "x.txt", "\u{4E2D}\u{6587} \u{1F469}\u{200D}\u{1F4BB}.txt", "a&b %TEMP% ^x;y.txt", "Gru\u{308}n.txt", ".txt"] {
            let p = deep.join(n);
            std::fs::write(&p, n).unwrap();
            let r = go(Job::Copy(vec![p.clone()], d.join("to")));
            assert_eq!(std::fs::read_to_string(d.join("to").join(n)).unwrap(), n);
            go(Job::Undo(r.undo.unwrap()));
            let r = go(Job::Rename(p.clone(), format!("2 {n}")));
            assert!(deep.join(format!("2 {n}")).exists());
            go(Job::Undo(r.undo.unwrap()));
            let r = go(Job::Delete(vec![p.clone()], false));
            assert!(!p.exists());
            if let Some(u) = r.undo { go(Job::Undo(u)); assert_eq!(std::fs::read_to_string(&p).unwrap(), n); }
        }
        go(Job::Copy(vec![d.join("plain.txt")], deep.clone()));
        // What Windows does not take changes nothing
        for bad in ["con", "NUL.txt", "a?b", "a\\b", "a/b", "", "x ", "y."] { let r = run(&Job::Rename(d.join("plain.txt"), bad.into()), HWND::default()); assert!(d.join("plain.txt").exists() && r.undo.is_none() && r.error.is_some(), "{bad}: {r:?} {:?}", all(&d)); }
        sweep(&d);
    }
    #[test]
    fn locked_and_read_only() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = place("locked", &["a.txt", "b.txt", "c.txt", "to/", "fixed.txt"]);
        let mut p = std::fs::metadata(d.join("fixed.txt")).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(d.join("fixed.txt"), p).unwrap();
        let r = go(Job::Delete(vec![d.join("fixed.txt")], false));
        go(Job::Undo(r.undo.unwrap()));
        assert!(std::fs::metadata(d.join("fixed.txt")).unwrap().permissions().readonly(), "comes back as it was");
        let f = std::fs::File::options().read(true).share_mode(0).open(d.join("b.txt")).unwrap();
        let names = all(&d);
        // Deleting, moving, and three that change their names in a circle
        for j in [Job::Delete(vec![d.join("b.txt")], false), Job::Move(vec![d.join("b.txt")], d.join("to")), Job::Many(vec![(d.join("a.txt"), "b.txt".into()), (d.join("b.txt"), "c.txt".into()), (d.join("c.txt"), "a.txt".into())])] {
            let r = run(&j, HWND::default());
            assert!(all(&d) == names && r.undo.is_none(), "{j:?} {r:?} {:?}", all(&d));
        }
        drop(f);
        for n in ["a", "b", "c"] { assert_eq!(std::fs::read_to_string(d.join(format!("{n}.txt"))).unwrap(), format!("{n}.txt"), "every name has its own text"); }
        let mut p = std::fs::metadata(d.join("fixed.txt")).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        std::fs::set_permissions(d.join("fixed.txt"), p).unwrap();
        sweep(&d);
    }
    /// Nothing is lost with any of the answers: what is replaced lies in the Recycle Bin
    #[test]
    fn names_that_are_there_already() {
        let top = place("clash", &[]);
        let count = |d: &Path, n: &str| list::bin().iter().filter(|i| i.from == d.to_string_lossy() && i.name.starts_with(n)).count();
        for (n, (how, moves)) in [Clash::Replace, Clash::Both, Clash::Skip].into_iter().flat_map(|h| [(h, false), (h, true)]).enumerate() {
            let d = top.join(n.to_string());
            for (f, s) in [("a/x.txt", "new"), ("a/F/y.txt", "new"), ("a/F/z.txt", "new"), ("a/own.txt", "new"), ("a/G/own.txt", "new"), ("b/x.txt", "old"), ("b/F/y.txt", "old"), ("b/G/other.txt", "old")] { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); }
            let (l, to) = (["x.txt", "F", "own.txt", "G"].map(|n| d.join("a").join(n)).to_vec(), d.join("b"));
            let j = if moves { Job::Move(l, to.clone()) } else { Job::Copy(l, to.clone()) };
            let mut c: Vec<String> = clashes(&j).iter().map(|c| c.2.strip_prefix(&to).unwrap().to_string_lossy().replace('\\', "/")).collect();
            c.sort();
            assert_eq!(c, ["F/y.txt", "x.txt"], "G is in both, and nothing in it");
            let r = run_as(&j, HWND::default(), how);
            assert!(r.error.is_none(), "{how:?} {r:?}");
            let read = |f: &str| std::fs::read_to_string(to.join(f)).unwrap_or_default();
            assert_eq!((read("own.txt"), read("G/own.txt"), read("G/other.txt")), ("new".into(), "new".into(), "old".into()), "{how:?}: {:?}", all(&d));
            let (x, y) = (read("x.txt"), read("F/y.txt"));
            match how {
                Clash::Replace => { assert_eq!((x, y, read("F/z.txt")), ("new".into(), "new".into(), "new".into())); assert_eq!((count(&to, "x"), count(&to.join("F"), "y")), (1, 1)); assert!(r.say.is_some()); }
                Clash::Both => { assert_eq!((x, y), ("old".into(), "old".into())); assert_eq!(all(&to).len(), 3 + 2 + 3, "{:?}", all(&to)); }
                _ => { assert_eq!((x, y), ("old".into(), "old".into())); assert!(!to.join("F/z.txt").exists() && d.join("a/x.txt").exists() && d.join("a/F/y.txt").exists()); }
            }
            assert_eq!(d.join("a/own.txt").exists(), !moves);
            // And back
            go(Job::Undo(r.undo.unwrap()));
            assert!(d.join("a/own.txt").exists() && !to.join("own.txt").exists() && read("G/other.txt") == "old", "{how:?}: {:?}", all(&d));
        }
        assert!(go(Job::Move(vec![top.join("0").join("a").join("x.txt")], top.join("0").join("a"))).undo.is_none(), "into its own folder");
        assert!(clashes(&Job::Copy(vec![top.join("0").join("a").join("x.txt")], top.join("0").join("a"))).is_empty());
        for n in 0..6 { for f in ["b", "b\\F"] { let d = top.join(n.to_string()).join(f); for i in list::bin().iter().filter(|i| i.from == d.to_string_lossy()) { let _ = std::fs::remove_file(&i.path); forget(&i.path); } } }
        sweep(&top);
    }
    /// Out of the bin for good, with the note where it was
    #[test]
    fn for_good() {
        let d = place("forgood", &["a.txt", "b.txt"]);
        let Some(Undo::Gone(l)) = go(Job::Delete(vec![d.join("a.txt")], false)).undo else { panic!("not in the bin") };
        let note = l[0].with_file_name(l[0].file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1));
        assert!(l[0].exists() && note.exists());
        go(Job::Delete(l.clone(), true));
        assert!(!l[0].exists() && !note.exists());
        assert!(go(Job::Delete(vec![d.join("b.txt")], true)).undo.is_none() && all(&d).is_empty());
        sweep(&d);
    }
    #[test]
    fn undo_of_what_is_gone() {
        let d = place("late", &["a.txt", "b.txt", "to/"]);
        let r = go(Job::Move(vec![d.join("a.txt"), d.join("b.txt")], d.join("to")));
        std::fs::remove_file(d.join("to/a.txt")).unwrap();
        let u = r.undo.unwrap();
        assert_eq!(go(Job::Undo(u.clone())).say.as_deref(), Some("Undone"));
        assert_eq!(all(&d), ["b.txt"], "the other one still comes back");
        let r = run(&Job::Undo(u.clone()), HWND::default());
        assert!(r.error.is_some() && r.say.is_none() && r.undo == Some(u), "says so instead of \"Undone\": {r:?}");
        assert!(run(&Job::Undo(Undo::Gone(vec![d.join("$RNOTHERE.txt")])), HWND::default()).error.is_some());
        sweep(&d);
    }
    #[test]
    fn thousands_of_files() {
        let d = place("many", &["to/"]);
        std::fs::create_dir(d.join("in")).unwrap();
        for n in 0..3000 { std::fs::write(d.join("in").join(format!("{n}.txt")), "x").unwrap(); }
        let l: Vec<PathBuf> = std::fs::read_dir(d.join("in")).unwrap().flatten().map(|e| e.path()).collect();
        let t = Instant::now();
        let r = go(Job::Move(l, d.join("to")));
        println!("there in {:?}", t.elapsed());
        assert!(all(&d.join("in")).is_empty() && all(&d.join("to")).len() == 3000);
        go(Job::Undo(r.undo.unwrap()));
        assert!(all(&d.join("in")).len() == 3000 && all(&d.join("to")).is_empty());
        println!("3000 files there and back in {:?}", t.elapsed());
        sweep(&d);
    }
    /// Files dropped in our own window are our own job. Windows did it before, and what it had not finished after 0.7 seconds could be taken back wrongly.
    #[test]
    fn a_drop_is_told_and_not_done() {
        let d = place("drop", &["a.txt", "to/", "run.bat"]);
        thread_local!(static AT: std::cell::RefCell<PathBuf> = std::cell::RefCell::default());
        let land: IDropTarget = Land { me: 0, over: |_, at| at.map(|_| AT.with_borrow(|a| a.clone())) }.into();
        let (data, at) = (data(&[d.join("a.txt")]).unwrap(), POINTL::default());
        let drop = |to: &Path, keys: MODIFIERKEYS_FLAGS| unsafe {
            AT.set(to.into());
            PULLED.set(Some(None));
            let all = DROPEFFECT(7);
            let mut how = all;
            land.DragEnter(&data, keys, at, &mut how).unwrap();
            how = all;
            land.DragOver(keys, at, &mut how).unwrap();
            let shown = how;
            how = all;
            land.Drop(&data, keys, at, &mut how).unwrap();
            (shown, how, PULLED.take().flatten())
        };
        use windows::Win32::System::SystemServices::*;
        let to = d.join("to");
        assert_eq!(drop(&to, MK_LBUTTON), (DROPEFFECT_MOVE, DROPEFFECT_NONE, Some((to.clone(), true))));
        assert_eq!(drop(&to, MODIFIERKEYS_FLAGS(MK_LBUTTON.0 | MK_CONTROL.0)), (DROPEFFECT_COPY, DROPEFFECT_NONE, Some((to.clone(), false))));
        assert_eq!(all(&d), ["a.txt", "run.bat"], "nothing has happened yet");
        sweep(&d);
    }
    /// Real files in a temp folder: every operation and its undo
    #[test]
    fn there_and_back() {
        let d = place("back", &["to/"]);
        let (a, to) = (d.join("a.txt"), d.join("to"));
        std::fs::write(&a, "hello").unwrap();
        let r = go(Job::Copy(vec![a.clone()], to.clone()));
        assert!(to.join("a.txt").exists() && r.undo == Some(Undo::Made(vec![to.join("a.txt")])));
        go(Job::Undo(r.undo.unwrap()));
        assert!(!to.join("a.txt").exists() && a.exists());
        std::fs::create_dir_all(d.join("F/sub")).unwrap();
        for f in ["F/one.txt", "F/sub/two.txt"] { std::fs::write(d.join(f), f).unwrap(); }
        let r = go(Job::Copy(vec![d.join("F")], to.clone()));
        assert_eq!((all(&to), r.undo.clone()), (vec!["F/one.txt".to_string(), "F/sub/two.txt".into()], Some(Undo::Made(vec![to.join("F")]))), "the folder, and not what is in it once more");
        go(Job::Undo(r.undo.unwrap()));
        assert!(all(&to).is_empty() && d.join("F/sub/two.txt").exists());
        std::fs::remove_dir_all(d.join("F")).unwrap();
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
        assert!(list::bin().iter().any(|i| l.contains(&i.path) && i.from == d.to_string_lossy() && ["a", "a.txt"].contains(&&*i.name)));
        go(Job::Undo(r.undo.unwrap()));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "hello");
        go(Job::Zip(vec![a.clone(), to.clone()], d.join("x.zip")));
        go(Job::Unzip(d.join("x.zip")));
        assert_eq!(std::fs::read_to_string(d.join("x").join("a.txt")).unwrap(), "hello");
        assert_eq!(free(&a), d.join("a (2).txt"));
        std::fs::rename(&a, to.join("a.txt")).unwrap();
        go(Job::Undo(Undo::Back(vec![(to.join("a.txt"), a.clone())])));
        std::fs::remove_dir_all(&d).unwrap();
        // Removes the test's files from the recycle bin
        for i in list::bin().iter().filter(|i| i.from.starts_with(&*d.to_string_lossy())) { let _ = std::fs::remove_file(&i.path); let _ = std::fs::remove_file(i.path.with_file_name(i.path.file_name().unwrap().to_string_lossy().replacen("$R", "$I", 1))); }
        assert!(!list::bin().iter().any(|i| i.from.starts_with(&*d.to_string_lossy())));
    }
}
