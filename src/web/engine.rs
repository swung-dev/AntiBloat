//! Everything the engine reports goes into a queue and to the window as a message, so nothing calls into a window that is just doing something.
use super::api::{self, *};
use crate::ui::win;
use std::{cell::{Cell, RefCell}, collections::VecDeque};
use windows::Win32::Foundation::*;

pub const NEWS: u32 = win::APP + 160;
pub enum News {
    /** The engine runs, or why it does not */ Engine(Option<String>), Ready(Result<Controller, String>), Begins(String), Source, Title, Past, Done { ok: bool, why: i32 }, Icon(Vec<u8>), Sound, Full, Shut, Status(String), Dom, Zoom, Focus, Key(super::Cmd), Found,
    Popup(Popup, Deferral), Permission(Permission, Deferral), Menu(Menu, Deferral), Fetch(Fetch, Deferral), Step, External(External, Deferral), Crash(i32), Answer(u32, String), Extensions(Vec<Extension>),
}
thread_local! {
    static QUEUE: RefCell<VecDeque<(isize, u32, News)>> = const { RefCell::new(VecDeque::new()) };
    static ENV: RefCell<Option<Env>> = const { RefCell::new(None) };
    static STARTS: Cell<bool> = const { Cell::new(false) };
    static WAIT: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
}
/// `id`: the tab it is about
pub fn tell(h: HWND, id: u32, n: News) { QUEUE.with(|q| q.borrow_mut().push_back((h.0 as isize, id, n))); win::post(h, NEWS, 0, 0); }
pub fn next(h: HWND) -> Option<(u32, News)> { QUEUE.with(|q| { let mut q = q.borrow_mut(); let n = q.iter().position(|x| x.0 == h.0 as isize)?; q.remove(n).map(|x| (x.1, x.2)) }) }
/// What a closed window did not read any more
pub fn forget(h: HWND) { let old: Vec<_> = QUEUE.with(|q| { let mut q = q.borrow_mut(); let (gone, stay): (Vec<_>, Vec<_>) = q.drain(..).partition(|x| x.0 == h.0 as isize); q.extend(stay); gone }); drop(old); }
pub fn env() -> Option<Env> { ENV.with(|e| e.borrow().clone()) }
/// The last window has gone
pub fn end() { ENV.with(|e| e.borrow_mut().take()); STARTS.set(false); }

pub fn home() -> std::path::PathBuf {
    if crate::DRY { return std::env::temp_dir().join(format!("antibloat-web-{}", std::process::id())); }
    std::path::PathBuf::from(std::env::var_os("ANTIBLOAT_WEB").or_else(|| std::env::var_os("LOCALAPPDATA")).unwrap_or_default()).join(r"AntiBloat\Web") }
/// Starts the engine once for all windows of this process
pub fn wake(h: HWND) {
    if crate::DRY { return tell(h, 0, News::Engine(Some("Not in a test".into()))); }
    if env().is_some() { return tell(h, 0, News::Engine(None)); }
    WAIT.with(|w| w.borrow_mut().push(h.0 as isize));
    if STARTS.replace(true) { return; }
    let all = |why: Option<String>| for h in WAIT.with(|w| std::mem::take(&mut *w.borrow_mut())) { tell(HWND(h as _), 0, News::Engine(why.clone())); };
    let d = home().join("Engine");
    let _ = std::fs::create_dir_all(&d);
    if let Err(e) = api::start(&d.to_string_lossy(), move |r| match r {
        Ok(e) => { let _ = e.on_browser_process_exited(|_, _| { end(); }); ENV.with(|x| *x.borrow_mut() = Some(e)); all(None); }
        Err(e) => { STARTS.set(false); all(Some(e.message())); }
    }) { STARTS.set(false); all(Some(e.message())); }
}
/// A new page inside of the window `h`. It answers with `Ready`.
pub fn page(h: HWND, id: u32, private: bool) -> windows::core::Result<()> {
    let e = env().ok_or(E_FAIL)?;
    let o = e.create_controller_options()?;
    o.set_is_in_private_mode_enabled(private)?;
    e.create_controller_with_options(h, &o, move |a, b| tell(h, id, News::Ready(api::result(a).and_then(|_| Controller::of(b)).map_err(|e| e.message()))))
}
/// What a page is allowed to do by itself, and what it has to tell
pub fn wire(h: HWND, id: u32, c: &Controller, w: &Web) -> windows::core::Result<()> {
    let say = move |n: News| tell(h, id, n);
    c.on_accelerator_key_pressed(move |_, b| { let Ok(k) = Key::of(b) else { return }; if !matches!(k.key_event_kind(), Ok(0 | 2)) { return; }
        if let Some(cmd) = k.virtual_key().ok().and_then(|v| super::shortcut(v as u16)) { let _ = k.set_handled(true); say(News::Key(cmd)); } })?;
    c.on_got_focus(move |_, _| say(News::Focus))?;
    c.on_zoom_factor_changed(move |_, _| say(News::Zoom))?;
    w.on_navigation_starting(move |_, b| { let Ok(s) = Starting::of(b) else { return }; let u = s.uri().unwrap_or_default(); if super::words::foreign(&u) { let _ = s.set_cancel(true); return; } say(News::Begins(u)); })?;
    w.on_source_changed(move |_, _| say(News::Source))?;
    w.on_document_title_changed(move |_, _| say(News::Title))?;
    w.on_history_changed(move |_, _| say(News::Past))?;
    w.on_dom_ready(move |_, _| say(News::Dom))?;
    w.on_navigation_completed(move |_, b| { let Ok(d) = Completed::of(b) else { return }; say(News::Done { ok: d.is_success().unwrap_or(false), why: d.web_error_status().unwrap_or(0) }); })?;
    w.on_is_document_playing_audio_changed(move |_, _| say(News::Sound))?;
    w.on_contains_full_screen_element_changed(move |_, _| say(News::Full))?;
    w.on_window_close_requested(move |_, _| say(News::Shut))?;
    w.on_process_failed(move |_, b| if let Ok(f) = Failed::of(b) { say(News::Crash(f.process_failed_kind().unwrap_or(0))); })?;
    let web = w.clone();
    w.on_status_bar_text_changed(move |_, _| say(News::Status(web.status_bar_text().unwrap_or_default())))?;
    let web = w.clone();
    w.on_favicon_changed(move |_, _| { let _ = web.get_favicon(0, move |a, b| if api::result(a).is_ok() { say(News::Icon(all(b))); }); })?;
    w.on_new_window_requested(move |_, b| { let Ok(p) = Popup::of(b) else { return }; let _ = p.set_handled(true); if let Ok(d) = p.get_deferral() { say(News::Popup(p, d)); } })?;
    w.on_permission_requested(move |_, b| {
        let Ok(p) = Permission::of(b) else { return };
        let _ = p.set_handled(true);
        // Where the PC is stays unsaid, and so do its sensors and fonts. Nobody is asked about it.
        if super::never(p.permission_kind().unwrap_or(0)) { let _ = p.set_state(2); return; }
        if let Ok(d) = p.get_deferral() { say(News::Permission(p, d)); }
    })?;
    w.on_context_menu_requested(move |_, b| { let Ok(m) = Menu::of(b) else { return }; let _ = m.set_handled(true); if let Ok(d) = m.get_deferral() { say(News::Menu(m, d)); } })?;
    w.on_download_starting(move |_, b| { let Ok(f) = Fetch::of(b) else { return }; let _ = f.set_handled(true); if let Ok(d) = f.get_deferral() { say(News::Fetch(f, d)); } })?;
    w.on_launching_external_uri_scheme(move |_, b| { let Ok(x) = External::of(b) else { return }; let _ = x.set_cancel(true); if let Ok(d) = x.get_deferral() { say(News::External(x, d)); } })?;
    let s = w.settings()?;
    s.set_is_web_message_enabled(false)?;
    s.set_are_host_objects_allowed(false)?;
    s.set_is_status_bar_enabled(false)?;
    s.set_is_zoom_control_enabled(true)?;
    Ok(())
}
/// Everything in a stream the engine lends us
fn all(raw: usize) -> Vec<u8> {
    use windows::{Win32::System::Com::IStream, core::Interface};
    let r = raw as *mut std::ffi::c_void;
    let Some(s) = (unsafe { IStream::from_raw_borrowed(&r) }) else { return vec![] };
    let (mut b, mut part) = (vec![], [0u8; 16384]);
    // An icon, never more than a megabyte
    while b.len() < 1 << 20 { let mut n = 0; let _ = unsafe { s.Read(part.as_mut_ptr() as _, part.len() as u32, Some(&mut n)) }; if n == 0 { break; } b.extend_from_slice(&part[..n as usize]); }
    b
}
