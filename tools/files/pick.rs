//! Files as the window in which other programs open and save. Windows' own dialog stays there, invisible, and gets the answer as if somebody had typed it in. Nothing runs inside the other program.
//! Whatever is not as expected: Windows' dialog is shown again.
use super::*;
use windows::{Win32::UI::Accessibility::*, Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx}, core::BOOL};

pub(super) const BACK: u32 = win::APP + 112; // w 1: the question of Windows was answered with no, w 2: it is over
pub(super) const MANY: u32 = win::APP + 113; // several files are possible
pub(super) const LOOK: usize = 33;
/// Height of the row at the lower edge
pub(super) const ROW: f32 = 52.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind { Open, Save, Folder }
/// A dialog of Windows and those of its parts that count
#[derive(Clone, Debug)]
pub(super) struct Dialog { h: isize, edit: isize, types: isize, ok: isize, pub kind: Kind, pub title: String, pub yes: String, pub name: String, pub folder: Option<PathBuf>, pub kinds: Vec<String>, pub at: usize }
pub(super) struct Pick { pub d: Dialog, pub name: Field, pub many: bool, /** Answered, or given up */ pub over: bool }

fn hwnd(h: isize) -> HWND { HWND(h as _) }
fn send(h: isize, m: u32, w: usize, l: isize) -> Option<usize> { let mut r = 0; (unsafe { SendMessageTimeoutW(hwnd(h), m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 1500, Some(&mut r)) }.0 != 0).then_some(r) }
fn text_of(h: isize) -> String { let long = send(h, WM_GETTEXTLENGTH, 0, 0).unwrap_or(0).min(1 << 20) + 2; let mut b = vec![0u16; long]; let n = send(h, WM_GETTEXT, long, b.as_mut_ptr() as isize).unwrap_or(0).min(long - 1); String::from_utf16_lossy(&b[..n]) }
/// All types to choose from. The message has no limit for what it copies, so the room is far larger than what is asked for: the other program may change its list in between. What cannot be read keeps its place, because only that says which one is chosen.
fn types_of(h: isize) -> Option<Vec<String>> {
    const MOST: usize = 60_000;
    let (n, mut b) = (send(h, CB_GETCOUNT, 0, 0)?.min(200), vec![0u16; MOST * 4]);
    Some((0..n).map(|n| {
        if send(h, CB_GETLBTEXTLEN, n, 0).is_none_or(|l| l > MOST) { return String::new(); }
        let l = send(h, CB_GETLBTEXT, n, b.as_mut_ptr() as isize).filter(|l| *l <= MOST).unwrap_or(0);
        String::from_utf16_lossy(&b[..l])
    }).collect())
}
fn id(h: HWND) -> i32 { unsafe { GetDlgCtrlID(h) } }
fn parts(h: HWND) -> Vec<(HWND, String)> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<(HWND, String)>)).push((h, win::class_of(h))); } BOOL(1) }
    let mut l = vec![];
    unsafe { let _ = EnumChildWindows(Some(h), Some(one), LPARAM(&mut l as *mut _ as isize)); }
    l
}
/// Looks like a dialog for files. Asks nothing of the other program, so it cannot hang.
pub fn is_one(h: HWND) -> bool {
    if win::class_of(h) != "#32770" { return false; }
    let l = parts(h);
    l.iter().any(|p| p.1 == "DUIViewWndClassName") && [1, 2].iter().all(|n| l.iter().any(|p| p.1 == "Button" && id(p.0) == *n && unsafe { GetParent(p.0) }.is_ok_and(|x| x == h)))
}
/// `false`: this window belongs to a program with more rights
pub fn hide(h: HWND) -> bool { unsafe { let ex = GetWindowLongPtrW(h, GWL_EXSTYLE); SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize); SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_ok() } }
pub fn hidden(h: HWND) -> bool { let (mut a, mut f) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0)); unsafe { GetLayeredWindowAttributes(h, None, Some(&mut a), Some(&mut f)) }.is_ok() && f.contains(LWA_ALPHA) && a == 0 }
pub fn reveal(h: HWND) { unsafe { if !IsWindow(Some(h)).as_bool() { return; } let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); } win::focus(h); }

/// A path, or the name Windows shows for one of its own folders
fn folder(s: &str) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::*;
    let s = s.trim();
    if s.contains(":\\") || s.starts_with(r"\\") { return Some(PathBuf::from(s)).filter(|p| p.is_dir()); }
    [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos, FOLDERID_Profile].iter().find_map(|f| unsafe {
        let i: IShellItem = SHGetKnownFolderItem(f, KF_FLAG_DEFAULT, None).ok()?;
        let n = i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let same = n.to_string().is_ok_and(|n| n == s);
        windows::Win32::System::Com::CoTaskMemFree(Some(n.0 as _));
        if same { list::known(f) } else { None }
    })
}
impl Dialog {
    /// Reads a dialog that is ready. `None`: something in it is of the program itself, or unknown.
    pub fn read(h: HWND) -> Option<Dialog> {
        let l = parts(h);
        let seen = |x: HWND| win::visible(x);
        // Controls the program has added, and dialogs inside of the dialog
        if l.iter().any(|p| p.1 == "#32770") { return None; }
        // The numbers Windows gives its own parts
        const THEIRS: [i32; 12] = [1, 2, 1038, 1089, 1090, 1091, 1092, 1093, 1095, 1136, 1148, 1152];
        if l.iter().any(|p| matches!(p.1.as_str(), "Button" | "ComboBox" | "Edit" | "Static" | "ListBox" | "RichEdit20W") && seen(p.0) && !THEIRS.contains(&id(p.0)) && unsafe { GetParent(p.0) }.is_ok_and(|x| x == h)) { return None; }
        for p in l.iter().filter(|p| p.1 == "AppControlHost") { if parts(p.0).iter().any(|c| seen(c.0)) { return None; } }
        let find = |class: &str, n: i32| l.iter().find(|p| p.1 == class && id(p.0) == n).map(|p| p.0);
        let (edit, kind) = if let Some(e) = find("Edit", 1148) { (e, Kind::Open) } else if let Some(e) = find("Edit", 1152) { (e, Kind::Folder) } else { (find("Edit", 1001)?, Kind::Save) };
        let sink = |x: HWND| unsafe { GetParent(x) }.map(win::class_of).unwrap_or_default() == "FloatNotifySink";
        let types = match kind { Kind::Open => find("ComboBox", 1136), Kind::Save => l.iter().filter(|p| p.1 == "ComboBox" && sink(p.0) && seen(p.0)).map(|p| p.0).nth(1), Kind::Folder => None };
        // In a window for saving there may be more of them, for authors and titles
        if kind == Kind::Save && l.iter().filter(|p| p.1 == "ComboBox" && sink(p.0) && seen(p.0)).count() > 2 { return None; }
        let ok = find("Button", 1)?;
        let types = types.map_or(0, |t| t.0 as isize);
        let kinds = if types == 0 { vec![] } else { types_of(types)? };
        // "Address: C:\Windows", in the language of Windows
        let address = l.iter().find(|p| p.1 == "ToolbarWindow32" && id(p.0) == 1001).map(|p| text_of(p.0.0 as isize)).unwrap_or_default();
        Some(Dialog { h: h.0 as isize, edit: edit.0 as isize, ok: ok.0 as isize, kind, title: text_of(h.0 as isize), yes: text_of(ok.0 as isize).replace('&', ""), name: if kind == Kind::Save { text_of(edit.0 as isize) } else { String::new() }, folder: address.split_once(": ").and_then(|a| folder(a.1)), at: if types == 0 { 0 } else { send(types, CB_GETCURSEL, 0, 0).unwrap_or(0).min(kinds.len().saturating_sub(1)) }, kinds, types })
    }
    pub fn there(&self) -> bool { unsafe { IsWindow(Some(hwnd(self.h))) }.as_bool() }
    pub fn window(&self) -> HWND { hwnd(self.h) }
    /// The program sees another type, and may give the name another ending
    pub fn choose(&mut self, n: usize) -> Option<String> {
        let was = text_of(self.edit);
        self.at = n;
        send(self.types, CB_SETCURSEL, n, 0)?;
        let t = hwnd(self.types);
        send(unsafe { GetParent(t) }.ok()?.0 as isize, WM_COMMAND, (CBN_SELCHANGE as usize) << 16 | (id(t) as usize & 0xFFFF), self.types)?;
        std::thread::sleep(std::time::Duration::from_millis(60));
        Some(text_of(self.edit)).filter(|n| self.kind == Kind::Save && *n != was && !n.is_empty())
    }
    /// `None`: cancelled. Ends when the dialog has gone, `true`, or is waiting again, `false`.
    pub fn answer(&self, l: Option<&str>) -> bool {
        let (h, step) = (hwnd(self.h), std::time::Duration::from_millis(15));
        match l {
            Some(s) => {
                let u: Vec<u16> = s.encode_utf16().chain([0]).collect(); if send(self.edit, WM_SETTEXT, 0, u.as_ptr() as isize).is_none() || text_of(self.edit) != s { return false; }
                win::post(h, WM_COMMAND, 1, self.ok);
                // The first time it only goes into the folder, the next time it takes it
                if self.kind == Kind::Folder { for _ in 0..3 { for _ in 0..25 { std::thread::sleep(step); if !self.there() { return true; } } win::post(h, WM_COMMAND, 1, self.ok); } }
            }
            None => win::post(h, WM_COMMAND, 2, 0),
        }
        let mut still = 0;
        // 1.5 s without a sign and without a question of its own: it wants something else
        while still < 100 { if !self.there() { return true; } let asks = unsafe { GetWindow(h, GW_ENABLEDPOPUP) }.is_ok_and(|p| p != h && win::visible(p)) || !unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h) }.as_bool(); if asks { still = 0; } else { still += 1; } std::thread::sleep(step); }
        !self.there()
    }
    /// Whether several files can be chosen. Only the list itself knows, and it answers through the way for screen readers.
    pub fn many(&self) -> bool {
        let ask = || -> windows::core::Result<bool> { unsafe {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let c = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_ListControlTypeId.0))?;
            let l = a.ElementFromHandle(hwnd(self.h))?.FindFirst(TreeScope_Descendants, &c)?;
            l.GetCurrentPatternAs::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId)?.CurrentCanSelectMultiple().map(|b| b.as_bool())
        } };
        self.kind == Kind::Open && ask().unwrap_or(false)
    }
}
/// Only the part before the ending is marked. Who types a whole name over it does not want the ending twice.
fn once(typed: &str, was: &str) -> String { let Some(e) = Path::new(was).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())) else { return typed.into() }; if typed.to_lowercase().ends_with(&format!("{e}{e}")) { typed[..typed.len() - e.len()].into() } else { typed.into() } }
/// Endings of a type, when its name says them: "Pictures (*.png;*.jpg)". Empty: everything, or not known.
fn endings(kind: &str) -> Vec<String> {
    let Some(a) = kind.rfind("(*") else { return vec![] };
    let l: Vec<String> = kind[a + 1..].trim_end().trim_end_matches(')').split([';', ',', ' ']).map(str::trim).filter(|p| !p.is_empty()).map(|p| p.trim_start_matches('*').to_lowercase()).collect();
    if l.iter().any(|e| e.is_empty() || e == ".*" || !e.starts_with('.') || e.contains(['*', '?'])) { vec![] } else { l }
}
impl Pick {
    pub fn new(d: Dialog) -> Pick { let mut name = Field::default(); name.put(&d.name); if let Some(n) = d.name.rfind('.') { name.mark(0, n); } else { name.all(); } Pick { d, name, many: false, over: false } }
    /// Stays in the list
    pub fn fits(&self, i: &Item) -> bool {
        if i.dir || self.d.kind == Kind::Folder { return i.dir; }
        let l = self.d.kinds.get(self.d.at).map(|k| endings(k)).unwrap_or_default();
        let n = i.name.to_lowercase(); l.is_empty() || l.iter().any(|e| n.ends_with(e.as_str())) }
}

/// Starts for a dialog the shell has hidden
pub fn run(h: &str) {
    let h = hwnd(h.trim().parse().unwrap_or(0));
    unsafe { let _ = OleInitialize(None); }
    // Something hangs, a server that does not answer for example: then it is up to the window of Windows, which nobody can see yet
    static SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let d = h.0 as isize;
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); if !SEEN.load(SeqCst) { crate::log("files for a dialog: too slow"); reveal(hwnd(d)); std::process::exit(1); } });
    // It is still being put together
    for _ in 0..200 { if win::visible(h) || !unsafe { IsWindow(Some(h)) }.as_bool() { break; } std::thread::sleep(std::time::Duration::from_millis(15)); }
    let Some((me, _view)) = Dialog::read(h).and_then(|d| window_for(d, 0.0).ok()) else { return reveal(h) };
    unsafe { let _ = ShowWindow(me, SW_SHOWNORMAL); }
    SEEN.store(true, SeqCst);
    win::focus(me);
    win::run(after);
    unsafe { let _ = RevokeDragDrop(me); }
    shell::forget_all();
    win::forget();
    // Closed in a way that gave no answer
    if hidden(h) { reveal(h); }
}
pub(super) fn window_for(d: Dialog, scale: f32) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Files>>)> {
    let path = d.folder.clone().or_else(|| cfg().picked.clone().map(PathBuf::from).filter(|p| p.is_dir())).unwrap_or_else(|| list::known(&windows::Win32::UI::Shell::FOLDERID_Documents).unwrap_or_default());
    let (h, v) = window_as(&path.to_string_lossy(), scale, "Hyper.Pick", "Files", Some(Pick::new(d.clone())))?;
    unsafe { let _ = SetWindowTextW(h, &HSTRING::from(&d.title)); }
    win::timer(h, LOOK, 400);
    if d.kind == Kind::Save { v.borrow_mut().write_in("pick"); }
    let me = h.0 as isize;
    if d.kind == Kind::Open { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } if d.many() { win::post(hwnd(me), MANY, 0, 0); } }); }
    Ok((h, v))
}

impl Files {
    pub(super) fn low(&self) -> f32 { if self.pick.is_some() { ROW } else { 0.0 } }
    /// What is chosen stands in the field for the name
    pub(super) fn name_it(&mut self) {
        let Some(p) = &self.pick else { return };
        let (many, kind) = (p.many, p.d.kind);
        if !many && self.tab().chosen.len() > 1 { let t = self.tab_mut(); if let Some(i) = t.items.get(t.at).map(|i| i.path.clone()) { t.chosen.clear(); t.chosen.insert(i); } }
        let l: Vec<String> = self.chosen_items().iter().filter(|i| i.dir == (kind == Kind::Folder)).map(|i| i.path.file_name().map_or(i.name.clone(), |n| n.to_string_lossy().to_string())).collect();
        let s = match &l[..] { [] => return, [one] => one.clone(), l => l.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ") };
        if let Some(p) = &mut self.pick { p.name.put(&s); }
    }
    pub(super) fn picked(&mut self) {
        let Some(p) = &self.pick else { return };
        let (mut typed, kind, here) = (p.name.trim().to_string(), p.d.kind, self.here());
        if kind == Kind::Save { typed = once(&typed, &p.d.name); }
        let names: Vec<String> = if typed.starts_with('"') { typed.split('"').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect() } else if typed.is_empty() { vec![] } else { vec![typed] };
        let mut l: Vec<PathBuf> = names.iter().map(|n| path_of(n, &here)).collect();
        match kind {
            Kind::Folder => {
                if l.is_empty() { l.push(here); }
                if !l[0].is_dir() { return self.say("There is no such folder"); } }
            _ if l.is_empty() => return self.say(if kind == Kind::Save { "It needs a name" } else { "Choose a file first" }),
            // A folder that was typed: go there
            _ if l.len() == 1 && l[0].is_dir() => { let d = l.remove(0); if let Some(p) = &mut self.pick { p.name.clear(); } self.write_in(""); return self.go(Place::Dir(d)); }
            Kind::Open => if let Some(n) = l.iter().find(|p| !p.exists()) { let n = n.file_name().unwrap_or_default().to_string_lossy().to_string(); return self.say(format!("There is no file called \u{201C}{n}\u{201D}")); },
            Kind::Save => if !l[0].parent().is_some_and(Path::is_dir) { return self.say("There is no such folder"); },
        }
        if let Some(d) = if kind == Kind::Folder { l.first().cloned() } else { l[0].parent().map(Path::to_path_buf) } { config::change(|c| c.picked = Some(d.to_string_lossy().to_string())); }
        self.answer(Some(if let [one] = &l[..] { one.to_string_lossy().to_string() } else { l.iter().map(|p| format!("\"{}\"", p.display())).collect::<Vec<_>>().join(" ") }));
    }
    /// `None`: nothing was chosen
    pub(super) fn answer(&mut self, s: Option<String>) {
        let Some(p) = &mut self.pick else { return };
        if p.over { return; }
        p.over = true;
        let (d, me) = (p.d.clone(), self.me.0 as isize);
        win::hide(self.me);
        // A question of Windows, whether a file is to be replaced, comes to the front by itself
        win::focus(d.window());
        std::thread::spawn(move || { let gone = d.answer(s.as_deref()); win::post(hwnd(me), BACK, if gone { 2 } else { 1 }, 0); });
    }
    pub(super) fn answered(&mut self, gone: bool) {
        // Something is still being copied in here
        if gone && self.busy > 0 { self.closing = true; return; }
        if gone { return win::close(self.me); }
        // Cancel was not enough: Windows' window has to be seen
        if let Some(p) = &mut self.pick { p.over = false; }
        unsafe { let _ = ShowWindow(self.me, SW_SHOWNA); }
        win::focus(self.me);
        self.paint();
    }
    /// Now and then: whether the dialog is still there, and whether somebody has clicked into the program behind
    pub(super) fn pick_look(&mut self) {
        let Some(p) = &self.pick else { return };
        if p.over { return; }
        if !p.d.there() { return win::close(self.me); }
        if unsafe { GetForegroundWindow() } == p.d.window() { win::focus(self.me); }
    }
    pub(super) fn pick_act(&mut self, n: usize) {
        match n {
            1 => { let Some(p) = &self.pick else { return }; let l = p.d.kinds.iter().enumerate().map(|(n, k)| self.entry(if n == p.d.at { sign::CHECK } else { "" }, k, move |f| { if let Some(p) = &mut f.pick && let Some(s) = p.d.choose(n) { p.name.put(&s); } f.arrange(); f.paint(); })).collect(); menu::show(l, win::pointer(), true); }
            2 => self.picked(),
            3 => self.answer(None),
            // Windows' own window instead, for whatever this one cannot do
            4 => { if let Some(p) = &mut self.pick { p.over = true; reveal(p.d.window()); } win::close(self.me); }
            _ => {}
        }
    }
    pub(super) fn paint_pick(&self, k: &paint::Kit) {
        let Some(p) = &self.pick else { return };
        let (c, t, y) = (k.c, k.t, self.h - ROW);
        c.fill(rect(0.0, y, self.w, 1.0), t.line);
        let y = y + 10.0;
        let button = |s: &str, right: f32, main: bool, h: usize| -> f32 {
            let w = width(s, medium(12.5)).ceil().min(150.0) + 26.0;
            let (r, over) = (rect(right - w, y, w, 32.0), k.over(&Hit::Pick(h)));
            c.round(r, k.round(9.0), if main { if over { t.accent.mix(t.back.a(1.0), 0.14) } else { t.accent } } else if over { t.over() } else { t.fold });
            c.text(s, r, medium(12.5), if main { t.on_accent } else { t.strong }, Align::Center);
            k.hot(r, Hit::Pick(h));
            r.x
        };
        let x = button(if p.d.yes.is_empty() { "OK" } else { &p.d.yes }, self.w - 12.0, true, 2);
        let mut x = button("Cancel", x - 8.0, false, 3) - 8.0;
        let r = rect(x - 30.0, y, 30.0, 32.0);
        if k.over(&Hit::Pick(4)) { c.round(r, k.round(9.0), t.over()); }
        c.glyph("\u{E8A7}", r, 12.0, t.ash);
        k.hot(r, Hit::Pick(4));
        x = r.x - 6.0;
        if p.d.kinds.len() > 1 || p.d.kinds.first().is_some_and(|k| !k.is_empty()) {
            let s = p.d.kinds.get(p.d.at).map_or("", |s| s);
            let w = (width(s, text(12.5)).ceil() + 34.0).clamp(70.0, 178.0);
            let r = rect(x - w, y, w, 32.0);
            c.round(r, k.round(9.0), if k.over(&Hit::Pick(1)) { t.over() } else { t.fold });
            k.say(s, rect(r.x + 11.0, y, w - 32.0, 32.0), text(12.5), t.strong);
            c.glyph(sign::DOWN, rect(r.right() - 21.0, y, 14.0, 32.0), 8.0, t.ash);
            k.hot(r, Hit::Pick(1));
            x = r.x - 8.0;
        }
        let r = rect(12.0, y, x - 12.0, 32.0);
        c.round(r, k.round(9.0), t.card);
        c.edge(r, k.round(9.0), if self.typing == "pick" { t.ash } else { t.line }, 1.0);
        p.name.draw(c, &t, rect(r.x + 11.0, y, r.w - 20.0, 32.0), text(13.0), if p.d.kind == Kind::Folder { "This folder" } else { "Name" }, self.typing == "pick");
        k.hot(r, Hit::Pick(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    use windows::{Win32::{System::StationsAndDesktops::*, UI::Shell::*}, core::{Interface, w}};
    /// One at a time: Windows' own dialog can end the program when one closes while another one opens. No program does that, only tests side by side.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    /// A real dialog of Windows on the invisible desktop of this test. Gives what the program gets.
    fn ask(name: &str, kind: Kind, many: bool, extra: bool, f: impl FnOnce(HWND)) -> Option<Vec<String>> {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        monkey::apart(name);
        let desk = unsafe { GetThreadDesktop(windows::Win32::System::Threading::GetCurrentThreadId()) }.unwrap().0 as isize;
        let dir = crate::notepad::file::tests::folder(name);
        for n in ["a.txt", "b.txt", "c.png"] { std::fs::write(dir.join(n), n).unwrap(); }
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        let d2 = dir.clone();
        let t = std::thread::spawn(move || unsafe {
            SetThreadDesktop(HDESK(desk as _)).unwrap();
            OleInitialize(None).unwrap();
            let d: IFileDialog = if kind == Kind::Save { CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).unwrap().into() } else { CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).unwrap().into() };
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(d2.as_path()), None).unwrap();
            d.SetFolder(&item).unwrap();
            if kind == Kind::Folder { d.SetOptions(d.GetOptions().unwrap() | FOS_PICKFOLDERS).unwrap(); } else {
                let f = |n, s| Common::COMDLG_FILTERSPEC { pszName: n, pszSpec: s };
                d.SetFileTypes(&[f(w!("Text (*.txt)"), w!("*.txt")), f(w!("Everything"), w!("*.*"))]).unwrap();
                d.SetDefaultExtension(w!("txt")).unwrap();
            }
            if kind == Kind::Save { d.SetFileName(w!("new.txt")).unwrap(); }
            if many { d.SetOptions(d.GetOptions().unwrap() | FOS_ALLOWMULTISELECT).unwrap(); }
            if extra { let c: IFileDialogCustomize = d.cast().unwrap(); c.AddCheckButton(7, w!("With everything"), true).unwrap(); }
            d.Show(None).ok()?;
            let path = |i: IShellItem| { let p = i.GetDisplayName(SIGDN_FILESYSPATH).unwrap(); p.to_string().unwrap() };
            Some(if let Ok(o) = d.cast::<IFileOpenDialog>() { let l = o.GetResults().unwrap(); (0..l.GetCount().unwrap()).map(|n| path(l.GetItemAt(n).unwrap())).collect() } else { vec![path(d.GetResult().unwrap())] })
        });
        let mut h = HWND::default();
        for _ in 0..400 {
            unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL { if is_one(h) && win::visible(h) { unsafe { *(l.0 as *mut HWND) = h; } } BOOL(1) }
            unsafe { let _ = EnumDesktopWindows(Some(HDESK(desk as _)), Some(one), LPARAM(&mut h as *mut _ as isize)); }
            if !h.is_invalid() { break; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!h.is_invalid(), "no dialog came");
        std::thread::sleep(std::time::Duration::from_millis(250));
        f(h);
        for _ in 0..200 { if t.is_finished() { break; } monkey::pump(20); }
        if !t.is_finished() { win::post(h, WM_COMMAND, 2, 0); panic!("the dialog is still there"); }
        let r = t.join().unwrap().map(|l: Vec<String>| l.into_iter().map(|p| Path::new(&p).strip_prefix(&dir).map_or(p.clone(), |q| q.to_string_lossy().to_string())).collect());
        let _ = std::fs::remove_dir_all(dir);
        r
    }
    /// Stands for another program: a list on the desktop of the test that has started it
    #[test]
    #[ignore = "only started by the test below"]
    fn the_other_program() {
        let Ok(desk) = std::env::var("AB_DESK") else { return };
        unsafe {
            SetThreadDesktop(OpenDesktopW(&HSTRING::from(desk), DESKTOP_CONTROL_FLAGS(0), false, GENERIC_ALL.0).unwrap()).unwrap();
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("COMBOBOX"), w!("types"), WS_POPUP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32), 0, 0, 200, 200, None, None, None, None).unwrap();
            for t in ["Text (*.txt)".to_string(), "x".repeat(9_000), "y".repeat(70_000), "Pictures (*.png)".into()] { SendMessageW(h, CB_ADDSTRING, None, Some(LPARAM(HSTRING::from(t).as_ptr() as isize))); }
            let t = Instant::now();
            while t.elapsed().as_secs() < 20 && IsWindow(Some(h)).as_bool() { monkey::pump(20); }
        }
    }
    /// It wrote past the end of our memory when a type of another program was longer than 4,000 letters
    #[test]
    fn long_types_of_another_program() {
        monkey::apart("picktypes");
        let mut p = monkey::hidden(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "files::pick::tests::the_other_program"]).env("AB_DESK", format!("Hyper test picktypes {}", std::process::id())).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut h = HWND::default();
        for _ in 0..500 { if let Ok(x) = unsafe { FindWindowW(w!("ComboBox"), None) } { h = x; if send(h.0 as isize, CB_GETCOUNT, 0, 0) == Some(4) { break; } } std::thread::sleep(Duration::from_millis(20)); }
        assert!(!h.is_invalid(), "no window came, {:?}", p.try_wait());
        let l = types_of(h.0 as isize).unwrap();
        win::post(h, WM_CLOSE, 0, 0);
        let _ = p.wait();
        assert_eq!(l.iter().map(|t| t.len()).collect::<Vec<_>>(), [12, 9_000, 0, 16], "each in its place, and what is too long is left empty");
        assert_eq!((l[0].as_str(), l[3].as_str(), l[1].chars().all(|c| c == 'x')), ("Text (*.txt)", "Pictures (*.png)", true));
    }
    /// 300 files at once are more text than a name usually has
    #[test]
    fn opens_very_many() {
        let r = ask("pickmany", Kind::Open, true, false, |h| {
            monkey::furnish(true, "dark");
            hide(h);
            let d = Dialog::read(h).unwrap();
            let dir = d.folder.clone().unwrap();
            for n in 0..300 { std::fs::write(dir.join(format!("a file with a rather long name, number {n}.txt")), "x").unwrap(); }
            let (me, v) = window_for(d, 1.0).unwrap();
            until(&v, "the files", &|f| f.pick.as_ref().unwrap().many && f.tab().waits.is_none() && f.tab().items.len() == 303);
            { let mut f = v.borrow_mut(); f.all(); f.picked(); }
            until(&v, "the end", &|_| !unsafe { IsWindow(Some(me)) }.as_bool());
        });
        assert_eq!(r.map(|l| l.len()), Some(302), "300 of them, a.txt and b.txt");
    }
    fn until(v: &Rc<std::cell::RefCell<Files>>, what: &str, f: &dyn Fn(&Files) -> bool) { for _ in 0..200 { if f(&v.borrow()) { return; } monkey::pump(20); } panic!("waited in vain for {what}"); }
    #[test]
    fn opens_several() {
        let r = ask("pickopen", Kind::Open, true, false, |h| {
            monkey::furnish(true, "dark");
            assert!(hide(h) && hidden(h));
            let d = Dialog::read(h).unwrap();
            assert_eq!((d.kind, d.at, d.kinds.len(), d.yes.as_str()), (Kind::Open, 0, 2, "Open"));
            let (me, v) = window_for(d, 1.0).unwrap();
            until(&v, "the files", &|f| f.pick.as_ref().unwrap().many && f.tab().items.iter().any(|i| i.name.starts_with('a')));
            { let mut f = v.borrow_mut(); assert_eq!(f.tab().items.len(), 3, "the picture is of another type"); f.all(); f.surface.save("pick-open.bmp"); let n = f.pick.as_ref().unwrap().name.to_string(); assert_eq!(n, "\"a.txt\" \"b.txt\""); f.paint(); f.surface.save("pick-open.bmp"); f.picked(); }
            until(&v, "the end", &|_| !unsafe { IsWindow(Some(me)) }.as_bool());
        });
        assert_eq!(r, Some(vec!["a.txt".into(), "b.txt".into()]));
    }
    #[test]
    fn saves_and_cancels() {
        let r = ask("picksave", Kind::Save, false, false, |h| {
            monkey::furnish(true, "light");
            hide(h);
            let d = Dialog::read(h).unwrap();
            assert_eq!((d.kind, d.name.as_str()), (Kind::Save, "new.txt"));
            let (me, v) = window_for(d, 1.0).unwrap();
            until(&v, "the files", &|f| f.tab().items.len() == 3);
            { let mut f = v.borrow_mut(); assert_eq!(f.typing, "pick"); f.paint(); f.surface.save("pick-save.bmp"); f.pick.as_mut().unwrap().name.put(r"no folder\x.txt"); f.picked(); assert!(f.toast.is_some() && !f.pick.as_ref().unwrap().over); f.pick.as_mut().unwrap().name.put("Sub"); f.picked(); }
            until(&v, "the other folder", &|f| f.tab().place.dir().is_some_and(|d| d.ends_with("Sub")) && f.tab().items.is_empty());
            { let mut f = v.borrow_mut(); f.pick.as_mut().unwrap().name.put("mine"); f.picked(); }
            until(&v, "the end", &|_| !unsafe { IsWindow(Some(me)) }.as_bool());
        });
        assert_eq!(r, Some(vec![r"Sub\mine.txt".into()]), "Windows adds the ending");
    }
    #[test]
    fn cancels() {
        let r = ask("pickno", Kind::Save, false, false, |h| { hide(h); let (me, v) = window_for(Dialog::read(h).unwrap(), 1.0).unwrap(); v.borrow_mut().message(WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)); until(&v, "the end", &|_| !unsafe { IsWindow(Some(me)) }.as_bool()); });
        assert_eq!(r, None);
    }
    #[test]
    fn chooses_a_folder() {
        let r = ask("pickdir", Kind::Folder, false, false, |h| {
            hide(h);
            let d = Dialog::read(h).unwrap();
            assert_eq!(d.kind, Kind::Folder);
            let (me, v) = window_for(d, 1.0).unwrap();
            until(&v, "the folder", &|f| f.tab().items.len() == 1);
            { let mut f = v.borrow_mut(); f.choose(0, false, false); f.picked(); }
            until(&v, "the end", &|_| !unsafe { IsWindow(Some(me)) }.as_bool());
        });
        assert_eq!(r, Some(vec!["Sub".into()]));
    }
    /// A checkbox of the program itself: this one stays with Windows
    #[test]
    fn leaves_foreign_ones_alone() {
        let r = ask("pickown", Kind::Open, false, true, |h| { assert!(hide(h) && Dialog::read(h).is_none()); reveal(h); assert!(!hidden(h)); win::post(h, WM_COMMAND, 2, 0); });
        assert_eq!(r, None);
    }
    #[test]
    fn types_with_endings() {
        assert_eq!([("mine.txt.txt", "note.txt"), ("mine.TXT.txt", "note.txt"), ("mine.txt", "note.txt"), ("a.tar.gz", "note.gz"), ("x", "note")].map(|(t, w)| once(t, w)), ["mine.txt", "mine.TXT", "mine.txt", "a.tar.gz", "x"]);
        assert_eq!((endings("Pictures (*.png;*.JPG)"), endings("Text (*.txt, *.log)"), endings("All (*.*)"), endings("Word"), endings("Odd (*.ba?)")), (vec![".png".to_string(), ".jpg".into()], vec![".txt".to_string(), ".log".into()], vec![], vec![], vec![]));
        assert_eq!((folder(r"C:\Windows"), folder(r"C:\no such one"), folder("whatever")), (Some(r"C:\Windows".into()), None, None));
    }
}
