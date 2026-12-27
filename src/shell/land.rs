//! Files that are dropped on the dock: on an app they open with it, on a folder they are copied into it, on the bin they are deleted.
use super::{SHOW, dock, sh, shelf};
use crate::{config::cfg, files::ops, sys, ui::win};
use std::{cell::Cell, path::{Path, PathBuf}};
use windows::{Win32::{Foundation::*, System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::Shell::*}, core::{HSTRING, Ref, implement}};

thread_local!(static ABLE: Cell<bool> = const { Cell::new(false) });
/// What the thing below the pointer does with files. `None`: nothing.
#[derive(Clone, PartialEq, Debug)]
pub enum To { App(String), Folder(PathBuf), Bin }
pub fn of(id: &str) -> Option<To> {
    match id {
        "own:bin" => Some(To::Bin),
        "start" | "own:tasks" | "Microsoft.Windows.Explorer" => None,
        _ if id.starts_with("gap:") => None,
        _ => Some(match id.strip_prefix("dir:") { Some(d) => To::Folder(d.into()), None => To::App(id.into()) }),
    }
}
fn effect(t: Option<&To>, may: DROPEFFECT) -> DROPEFFECT {
    let has = |e: DROPEFFECT| may.0 & e.0 != 0;
    match t { Some(To::Bin) if has(DROPEFFECT_MOVE) => DROPEFFECT_MOVE, Some(To::Folder(_) | To::App(_)) if has(DROPEFFECT_COPY) => DROPEFFECT_COPY, Some(To::App(_)) if has(DROPEFFECT_LINK) => DROPEFFECT_LINK, _ => DROPEFFECT_NONE }
}
#[implement(IDropTarget)]
struct Land { /** `None`: the line at the edge, which only brings the dock. */ dock: Option<isize>, brings: isize }
impl Land_Impl {
    fn below(&self, p: &POINTL) -> Option<To> { self.dock.and_then(|h| dock::app_at(HWND(h as _), POINT { x: p.x, y: p.y })).and_then(|id| of(&id)) }
}
impl IDropTarget_Impl for Land_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> { ABLE.set(d.as_ref().is_some_and(|d| !shelf::files(d).is_empty())); self.DragOver(k, p, e) }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let to = if ABLE.get() { win::post(HWND(self.brings as _), SHOW, 0, 0); self.below(p) } else { None };
        unsafe { *e = effect(to.as_ref(), *e); }
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> { Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let to = self.below(p);
        let done = effect(to.as_ref(), unsafe { *e });
        // We delete by ourselves. "Moved" would let the other side delete once more
        unsafe { *e = if done == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { done }; }
        if done != DROPEFFECT_NONE && let (Some(t), Some(d)) = (to, d.as_ref()) { take(t, shelf::files(d)); }
        Ok(())
    }
}
fn take(to: To, l: Vec<PathBuf>) {
    if crate::DRY || l.is_empty() { return; }
    match to {
        To::App(id) => open_with(&id, l),
        t => { let h = sh(|s| s.hub).0 as isize; std::thread::spawn(move || {
            unsafe { let _ = OleInitialize(None); }
            let j = match t { To::Bin => ops::Job::Delete(l, false), To::Folder(d) => ops::Job::Copy(l, d), To::App(_) => return };
            if let Some(e) = ops::run(&j, HWND(h as _)).error { crate::log(&format!("dropped on the dock: {e}")); }
            super::look_at_bin();
        }); }
    }
}
fn quoted(l: &[PathBuf]) -> String { l.iter().map(|p| format!("\"{}\"", p.display())).collect::<Vec<_>>().join(" ") }
/// Programs get the files as they do from Explorer, apps from the Store through the way Windows has for them.
fn open_with(id: &str, l: Vec<PathBuf>) {
    match id { "own:notepad" => return sys::ourselves(&format!("--edit {}", quoted(&l))), "own:view" => return sys::ourselves(&format!("--view {}", quoted(&l[..1]))), _ => {} }
    let target = sh(|s| s.apps.iter().find(|a| a.id == id).map(|a| a.target.clone())).filter(|t| !t.is_empty()).unwrap_or(id.to_string());
    if target.to_lowercase().ends_with(".exe") && Path::new(&target).exists() { return sys::start(&target, &quoted(&l)); }
    let (id, name) = (id.to_string(), super::name_of(id));
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<u32> { let a: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?; let list = ops::array(&l).ok_or(windows::core::Error::from(E_INVALIDARG))?; a.ActivateForFile(&HSTRING::from(id.as_str()), &list, &HSTRING::from("open")) })();
        if let Err(e) = r { crate::log(&format!("{id} does not take files: {}", e.message())); super::live_says(format!("{name} cannot open this")); }
    });
}
/// For a dock and the line that brings it.
pub fn accept(dock: HWND, edge: HWND) {
    if crate::DRY { return; }
    let on = cfg().on("dock_drop") || cfg().on("dock_bin");
    for (h, own) in [(dock, Some(dock.0 as isize)), (edge, None)] {
        unsafe { let _ = RevokeDragDrop(h); if on { let t: IDropTarget = Land { dock: own, brings: dock.0 as isize }.into(); let _ = RegisterDragDrop(h, &t); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_takes_files() {
        assert_eq!((of("own:bin"), of("start"), of("gap:3"), of(r"dir:C:\Users"), of("Some.App")), (Some(To::Bin), None, None, Some(To::Folder(r"C:\Users".into())), Some(To::App("Some.App".into()))));
        let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
        assert_eq!((effect(Some(&To::Bin), all), effect(Some(&To::Bin), DROPEFFECT_COPY), effect(Some(&To::App("a".into())), DROPEFFECT_LINK), effect(Some(&To::Folder("a".into())), DROPEFFECT_LINK), effect(None, all)), (DROPEFFECT_MOVE, DROPEFFECT_NONE, DROPEFFECT_LINK, DROPEFFECT_NONE, DROPEFFECT_NONE));
        assert_eq!(quoted(&["C:\\a b.txt".into(), "D:\\c.txt".into()]), "\"C:\\a b.txt\" \"D:\\c.txt\"");
    }
}
