//! Notepad: text and code in tabs. IO, search and highlighting of long files run on worker threads.
mod code;
mod compare;
mod doc;
pub mod file;
pub mod find;
mod keep;
mod page;
mod paint;
mod palette;
mod text;
mod tree;
mod view;

use crate::{
    config::{self, cfg}, files::ops,
    shell::{self, menu::{self, Item, item, line}, sh},
    sys,
    ui::{Glide, ask, draw::*, field::{self, BLINK, Did, EDIT, Field}, sign, theme, win::{self, DONE, View}},
    waiting,
};
use doc::{Doc, Indent, Sel};
use file::{Enc, Eol, Loaded, Stamp};
use find::{Finder, Query};
use keep::{Kept, Session};
use std::{ops::Range, path::{Path, PathBuf}, rc::Rc, sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}}, time::Instant};
use text::Text;
use view::{Geo, News, Sheet};
use windows::{
    Win32::{
        Foundation::*, Globalization::*, Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, DataExchange::COPYDATASTRUCT, Ole::OleInitialize, Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy}},
        UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};

const LOADED: u32 = win::APP + 160; // w: Box<Got>
const PERCENT: u32 = win::APP + 161; // w: percent, l: which file
const SAVED: u32 = win::APP + 162; // w: Box<Saved>
const LOOKED: u32 = win::APP + 163; // w: Box<Vec<(which file, Stamp)>>
const FOUND: u32 = win::APP + 164; // w: Box<Hits>
const INKED: u32 = win::APP + 165; // w: Box<Inked>
/// Blocking dialogs run outside of the view. w: 0 opens, otherwise the tab to save as.
const DIALOG: u32 = win::APP + 166;
/// An update is about to replace the exe: save the session and close
pub const RENEW: u32 = win::APP + 167;
const OPEN: usize = 0x4E42; // WM_COPYDATA: paths from a second start, one in each line
const HEARD: u32 = win::APP + 168; // w: Box<palette::Heard>
/// A question is asked outside of the view as well, because the threads go on talking to it meanwhile
const ASK: u32 = win::APP + 169;
const FOLDER: usize = usize::MAX;
const TOAST: usize = 31;
const KEEP: usize = 32;
const PULL: usize = 33;
/// Search stops counting here
const MOST: usize = 1_000_000;

type Got = (u64, Result<Loaded, String>);
/// Turn, matches, and whether the pattern had to give up somewhere
type Hits = (u64, Vec<Range<usize>>, bool);
type Saved = (u64, u64, Result<Stamp, String>);
type Inked = (u64, u64, usize, Vec<code::State>);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Tab(usize), TabClose(usize), NewTab, AllTabs, Min, Max, Close, File, Edit, View, What, With, Line, Case, Whole, Pattern, Before, Next, One, All, Shut, Spot, Lang, Enc, Eol, Indent, Zoom, Bar, Flat, Reload, Mine, Elsewhere, /** Command palette: field, row, click outside, click inside */ Palette, Pick(usize), PaletteShut, PaletteStay, Tree, Node(usize), TreeAgain, TreeOther, PageLine(usize), Take(usize), CompareShut, Map, /** Hyper may write into this folder */ Allow }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Strip { Find, Replace, Go }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit { Letter, Word, Line, Column(f32), Bar(f32), Flat(f32), Map }
#[derive(Clone)]
struct Grip { unit: Unit, from: Range<usize>, rest: Vec<Sel> }
/// Selects a match once the results arrive
#[derive(Clone, Copy, PartialEq)]
enum Want { /** First match after the start position */ From(usize), Step(bool) }

struct Notepad {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, sheets: Vec<Sheet>, at: usize, count: u64, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, full: Option<WINDOWPLACEMENT>,
    strip: Option<Strip>, what: Field, with: Field, line: Field, typing: Option<Hit>,
    hits: Vec<Range<usize>>, /** File, version and query of the results */ hits_of: Option<(u64, u64, Query)>, waits: bool, want: Option<Want>, begun: usize, wrong: Option<String>,
    grip: Option<Grip>, pointer: (f32, f32), clicks: (Option<Instant>, usize), slide: Glide, slid: f32, carets: Vec<RECT>, lit: bool, high: u16,
    palette: Option<palette::Palette>, tree: Option<tree::Tree>, page: Option<page::Page>, compare: Option<compare::Compare>, /** Target position while loading */ goes: Option<(u64, usize, usize)>, /** Extra window, its tabs do not come back */ alone: bool, /** Folder of the session */ home: Option<PathBuf>, held: Option<std::fs::File>,
    toast: Option<String>, /** The line says that Windows blocked something */ blocked: bool, /** Open question, and whether to close afterwards */ ask: Option<(u64, bool)>, leaving: bool, /** Session save is scheduled */ keeps: bool, seek: Arc<AtomicU64>, shut: Vec<PathBuf>, born: u64,
}

static TURN: AtomicU64 = AtomicU64::new(1);

/// Whether a file belongs here: only if Windows would use its Notepad, or nothing. Files of an editor stay with it.
pub fn mine(p: &Path) -> bool {
    if !known(p) { return false; }
    let Some(ext) = p.extension() else { return !file::away(p) && std::fs::metadata(p).is_ok_and(|m| m.len() < 1 << 20) && looks_like_text(p) };
    let ext = HSTRING::from(format!(".{}", ext.to_string_lossy()));
    let ask = |what: ASSOCSTR| unsafe {
        let mut b = [0u16; 600];
        let mut n = b.len() as u32;
        AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, what, &ext, None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n).is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(b.len())]).to_lowercase())
    };
    let (exe, app) = (ask(ASSOCSTR_EXECUTABLE), ask(ASSOCSTR_APPID));
    theirs(app.as_deref().unwrap_or_default()) || exe.as_ref().is_some_and(|e| e.ends_with(r"\notepad.exe") || e.ends_with(r"\openwith.exe") || e.ends_with(r"\hyperdesktop.exe")) || exe.is_none() && app.is_none()
}
/// AppUserModelID of Windows' Notepad
pub fn theirs(id: &str) -> bool { let id = id.to_lowercase(); id.starts_with("microsoft.windowsnotepad_") || id.ends_with(r"\notepad.exe") && !id.contains("notepad++") }
pub fn known(p: &Path) -> bool { code::by_file(p).is_some() || p.extension().is_none() }
fn looks_like_text(p: &Path) -> bool { use std::io::Read; let mut b = [0u8; 2048]; std::fs::File::open(p).and_then(|mut f| f.read(&mut b)).is_ok_and(|n| !b[..n].contains(&0)) }

pub fn run(paths: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    let alone = paths.first().is_some_and(|p| p == "--alone");
    let paths: Vec<String> = paths.iter().filter(|p| !p.is_empty() && *p != "--alone").map(|p| file::full(p).to_string_lossy().to_string()).collect();
    // Single window. A second start opens a tab in it.
    let (first, (here, any)) = (alone || crate::first("Hyper.Notepad"), if alone { (None, false) } else { sys::windows::own("Hyper.Notepad") });
    let here = here.or_else(|| if !first && !any { win::other("Hyper.Notepad") } else { None });
    // The first one is there, but on another desktop or still on its way to a window. Two with one session would delete each other's texts.
    let alone = alone || !first && here.is_none() && !heir();
    if let Some(h) = here {
        let b: Vec<u16> = paths.join("\n").encode_utf16().collect();
        let c = COPYDATASTRUCT { dwData: OPEN, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ };
        let heard = unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 2000, None).0 != 0 };
        if heard { if unsafe { IsIconic(h) }.as_bool() { unsafe { let _ = ShowWindow(h, SW_RESTORE); } } win::focus(h); return; }
    }
    // The first one is there and does not answer
    let alone = alone || here.is_some();
    let Ok((h, _view)) = window(&paths, 0.0, alone).inspect_err(|e| crate::log(&format!("notepad: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().notepad.size.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    win::run(|m| match m.message { DIALOG if m.wParam.0 == FOLDER => { folder_dialog(m.hwnd); true } DIALOG => { dialog(m.hwnd, m.wParam.0 as u64); true } ASK => { question(m.hwnd); true } _ => false });
    shell::forget_all();
    win::forget();
}
/// The first one has ended meanwhile, so this one takes its place. Its name comes free when its process is gone.
fn heir() -> bool {
    use windows::Win32::System::Threading::*;
    unsafe { CreateMutexW(None, false, w!("Hyper.Notepad")).is_ok_and(|h| matches!(WaitForSingleObject(h, 0), WAIT_OBJECT_0 | WAIT_ABANDONED)) }
}
/// `scale`: only for tests, 0 uses the screen's
fn window(paths: &[String], scale: f32, alone: bool) -> windows::core::Result<(HWND, Rc<std::cell::RefCell<Notepad>>)> {
    let mut s = win::screen_at(win::pointer());
    if scale > 0.0 { s.scale = scale; }
    let size = cfg().notepad.size.filter(|_| scale == 0.0).map_or((900.0, 600.0), |w| ((w.0 as f32).max(480.0), (w.1 as f32).max(300.0)));
    let (w, h) = (((size.0 * s.scale) as i32).min(s.work.right - s.work.left), ((size.1 * s.scale) as i32).min(s.work.bottom - s.work.top));
    let (x, y) = ((s.work.left + s.work.right - w) / 2, (s.work.top + s.work.bottom - h) / 2);
    let write = || Field::only(|c| (!c.is_control() || c == '\t').then_some(c), 4000);
    let n = Notepad {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), sheets: vec![], at: 0, count: 0, hots: vec![], hover: None, active: true, full: None,
        strip: None, what: write(), with: write(), line: Field::only(|c| (c.is_ascii_digit() || c == ':').then_some(c), 20), typing: None, hits: vec![], hits_of: None, waits: false, want: None, begun: 0, wrong: None,
        grip: None, pointer: (0.0, 0.0), clicks: (None, 0), slide: Glide::at(0.0), slid: 0.0, carets: vec![], lit: true, high: 0, toast: None, blocked: false, ask: None, leaving: false, keeps: false, seek: Arc::default(), shut: vec![],
        palette: None, tree: None, page: None, compare: None, goes: None, alone: false, home: None, held: None,
        born: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
    };
    let style = win::Style { class: "Hyper.Notepad", title: "Notepad", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: RECT { left: x, top: y, right: x + w, bottom: y + h }, owner: None };
    let (h, v) = win::open(n, style)?;
    {
        let mut n = v.borrow_mut();
        n.me = h;
        sh(|s| s.hub = h);
        n.colors();
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); DragAcceptFiles(h, true); }
    }
    win::bare(h);
    {
        let mut n = v.borrow_mut();
        n.alone = alone;
        if alone { (n.home, n.held) = keep::second(n.born).map_or((None, None), |(d, f)| (Some(d), Some(f))); } else { n.home = Some(keep::home()); }
        n.letters_new();
        n.resize();
        if !alone { n.restore(); }
        if cfg().notepad.side && !alone && let Some(d) = cfg().notepad.folder.as_ref().map(PathBuf::from).filter(|p| p.is_dir()) { n.tree = Some(tree::Tree::new(d)); }
        for p in paths { n.open(Path::new(p)); }
        if n.sheets.is_empty() { n.blank(); }
        n.arrive();
        Field::beat(h, true);
        n.paint();
    }
    Ok((h, v))
}
fn with<T>(h: HWND, f: impl FnOnce(&mut Notepad) -> T) -> Option<T> { let v = win::find(h)?; let mut v = v.try_borrow_mut().ok()?; Some(f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Notepad) })) }

fn question(h: HWND) {
    let Some(name) = with(h, |n| Some(n.sheets[n.find_id(n.ask?.0)?].title.clone())).flatten() else { return };
    let said = ask::choose(h, &format!("Save the changes to {name}?"), "Without saving they are lost.", &[("Save", ""), ("Don't save", "")]);
    with(h, |n| n.answer(said));
}
fn dialog(h: HWND, id: u64) {
    if crate::DRY { return; }
    let old = with(h, |n| n.sheets.iter().find(|s| s.id == id).or(n.sheets.get(n.at)).map(|s| (s.path.clone(), s.title.clone()))).flatten();
    let path = |i: &IShellItem| unsafe { i.GetDisplayName(SIGDN_FILESYSPATH).ok().map(|p| { let s = PathBuf::from(p.to_string().unwrap_or_default()); CoTaskMemFree(Some(p.0 as _)); s }) };
    let kinds = [COMDLG_FILTERSPEC { pszName: w!("All files"), pszSpec: w!("*.*") }, COMDLG_FILTERSPEC { pszName: w!("Text"), pszSpec: w!("*.txt;*.log;*.md;*.csv;*.ini") }];
    let here = |d: &IFileDialog| unsafe { if let Some(f) = old.as_ref().and_then(|o| o.0.as_ref()?.parent().map(HSTRING::from)) && let Ok(f) = SHCreateItemFromParsingName::<_, _, IShellItem>(&f, None) { let _ = d.SetFolder(&f); } };
    let run = || -> windows::core::Result<Vec<PathBuf>> {
        unsafe {
            if id == 0 {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                d.SetFileTypes(&kinds)?;
                d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
                here(&d.clone().into());
                d.Show(Some(h))?;
                let l = d.GetResults()?;
                return (0..l.GetCount()?).map(|n| l.GetItemAt(n)).filter_map(|i| i.map(|i| path(&i)).transpose()).collect();
            }
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetFileTypes(&kinds)?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)?;
            let name = old.as_ref().map(|o| o.0.as_ref().and_then(|p| p.file_name()).map_or_else(|| format!("{}.txt", o.1), |n| n.to_string_lossy().to_string())).unwrap_or_default();
            d.SetFileName(&HSTRING::from(name))?;
            here(&d.clone().into());
            d.Show(Some(h))?;
            Ok(path(&d.GetResult()?).into_iter().collect())
        }
    };
    let l = run();
    with(h, |n| match l {
        Ok(l) if id == 0 => { for p in l { n.open(&p); } n.arrive(); n.paint(); }
        Ok(l) => if let Some(p) = l.first() { n.save_as(id, p); },
        // Cancelled: keep the tab open
        Err(_) => { n.leaving = false; if let Some(s) = n.sheets.iter_mut().find(|s| s.id == id) { s.closes = false; } }
    });
}

fn folder_dialog(h: HWND) {
    if crate::DRY { return; }
    let p = unsafe {
        (|| -> windows::core::Result<PathBuf> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(h))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = PathBuf::from(p.to_string().unwrap_or_default());
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        })()
    };
    if let Ok(p) = p { with(h, |n| n.tree_at(&p)); }
}
impl Notepad {
    fn letters_new(&mut self) { let c = cfg(); code_font(&c.notepad.font, c.notepad.plain); if !self.sheets.is_empty() { let g = self.geo(); self.sheet_mut().fresh(&g); self.see(false); } }
    fn menu_font(&mut self) {
        let now = cfg().notepad.font.clone();
        let l: Vec<Item> = ["", "Cascadia Code", "Cascadia Mono", "Consolas", "JetBrains Mono", "Fira Code", "Hack", "Source Code Pro", "IBM Plex Mono", "Iosevka", "Lucida Console", "Courier New"].into_iter().filter(|f| has_font(f)).map(|f| self.entry(if now == f { sign::CHECK } else { "" }, if f.is_empty() { "Usual" } else { f }, "", move |n| { n.keep(|c| c.font = f.into()); n.letters_new(); })).collect();
        menu::show(l, self.below(Hit::View, false), false);
    }
    fn apart(&mut self) {
        let s = self.sheet();
        let (Some(p), false) = (s.path.clone(), s.doc.dirty()) else { return self.say("Save this text first. A second window only takes files") };
        sys::ourselves(&format!("--edit --alone \"{}\"", p.display()));
        self.drop_tab(self.at);
    }
    /// Jumps to a position once the file is loaded
    fn go_when_there(&mut self, line: usize, col: usize) {
        if !self.can_write() { self.goes = Some((self.sheet().id, line, col)); return; }
        let t = self.sheet().text();
        let r = t.line(line.min(t.lines() - 1));
        let mut at = r.start;
        for _ in 0..col { if at >= r.end { break; } at = t.next(at); }
        self.sheet_mut().doc.one(at, at);
        self.see(true);
    }
    fn sheet(&self) -> &Sheet { &self.sheets[self.at] }
    fn sheet_mut(&mut self) -> &mut Sheet { &mut self.sheets[self.at] }
    fn find_id(&self, id: u64) -> Option<usize> { self.sheets.iter().position(|s| s.id == id) }
    fn next_id(&mut self) -> u64 { self.count += 1; self.count }
    fn colors(&self) {
        let t = theme();
        ops::menus_dark(t.dark);
        let c = |c: Color| (c.0 & 255) << 16 | (c.0 & 0xFF00) | c.0 >> 16 & 255;
        for (a, v) in [(DWMWA_CAPTION_COLOR, c(t.back)), (DWMWA_BORDER_COLOR, c(t.line)), (DWMWA_USE_IMMERSIVE_DARK_MODE, t.dark as u32)] { unsafe { let _ = DwmSetWindowAttribute(self.me, a, &v as *const u32 as _, 4); } }
    }
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn say(&mut self, s: impl Into<String>) { (self.toast, self.blocked) = (Some(s.into()), false); win::timer(self.me, TOAST, self.toast.as_ref().map_or(0, |s| s.len() as u32 * 70).max(4000)); self.paint(); }
    /// With a button. The text stays here, also when the window is opened again after that.
    fn say_blocked(&mut self) { crate::debloat::allow::refused(); (self.toast, self.blocked) = (Some(format!("{}. The text is still here", waiting::BLOCKED)), true); win::timer(self.me, TOAST, 15_000); self.paint(); }
    fn keep(&self, f: impl FnOnce(&mut config::Notepad)) { config::change(|c| f(&mut c.notepad)); }

    fn blank(&mut self) {
        let id = self.next_id();
        let n = (1..).find(|n| self.sheets.iter().all(|s| s.title != untitled(*n))).unwrap_or(1);
        self.sheets.push(Sheet::new(id, Doc::default(), None, untitled(n)));
        self.at = self.sheets.len() - 1;
        self.arrive();
    }
    /// Switches to the tab if the file is already open
    fn open(&mut self, p: &Path) {
        if p.is_dir() { return self.say("That is a folder."); }
        let same = |q: &Path| q.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase();
        if let Some(n) = self.sheets.iter().position(|s| s.path.as_deref().is_some_and(same)) { return self.show(n); }
        // Replace an empty tab
        if let Some(s) = self.sheets.get(self.at) && s.path.is_none() && s.text().len() == 0 && !s.doc.dirty() { self.sheets.remove(self.at); self.at = self.at.saturating_sub(1); }
        let id = self.next_id();
        let mut s = Sheet::new(id, Doc::new(Text::default(), code::by_file(p).unwrap_or(0)), Some(p.into()), title(p));
        // A missing file is created on save, like in Windows' Notepad
        s.asleep = p.exists();
        let n = (self.at + 1).min(self.sheets.len());
        self.sheets.insert(n, s);
        self.at = n;
        self.arrive();
    }
    fn show(&mut self, n: usize) { if n < self.sheets.len() { self.at = n; self.arrive(); self.paint(); } }
    fn arrive(&mut self) {
        let Some(s) = self.sheets.get_mut(self.at) else { return };
        let t = s.title.clone();
        (self.grip, self.slide, self.slid, self.compare) = (None, Glide::at(0.0), 0.0, None);
        if std::mem::take(&mut s.asleep) { s.load = Some(0); let id = s.id; self.load(id, None); }
        unsafe { let _ = SetWindowTextW(self.me, &HSTRING::from(format!("{t} - Notepad"))); }
        self.seek();
        self.look();
    }
    fn close_tab(&mut self, n: usize) {
        let Some(s) = self.sheets.get_mut(n) else { return };
        if s.saving { s.closes = true; return; }
        if s.doc.dirty() && !(s.path.is_none() && s.text().len() == 0) { let id = s.id; self.at = n; self.arrive(); return self.ask_about(id, false); }
        self.drop_tab(n);
    }
    fn drop_tab(&mut self, n: usize) {
        let s = self.sheets.remove(n);
        if let Some(p) = &s.path { self.shut.push(p.clone()); }
        if self.at > n || self.at >= self.sheets.len() { self.at = self.at.saturating_sub(1); }
        if self.sheets.is_empty() { self.blank(); }
        self.arrive();
        self.keep_soon();
        self.paint();
    }

    fn load(&mut self, id: u64, want: Option<Enc>) {
        let Some(s) = self.sheets.iter_mut().find(|s| s.id == id) else { return };
        let Some(p) = s.path.clone() else { return };
        s.news = None;
        let (me, gone) = (self.me.0 as isize, s.gone.clone());
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(0);
            let r = file::read(&p, want, |n| { if n != last.replace(n) { win::post(HWND(me as _), PERCENT, n as usize, id as isize); } !gone.load(SeqCst) });
            if !gone.load(SeqCst) { win::post(HWND(me as _), LOADED, Box::into_raw(Box::new((id, r) as Got)) as usize, 0); }
        });
    }
    fn loaded(&mut self, (id, r): Got) {
        let g = self.geo();
        let Some(n) = self.find_id(id) else { return };
        let s = &mut self.sheets[n];
        let first = s.load.take().is_some();
        match r {
            Ok(l) => {
                if first {
                    let lang = if s.doc.lang != 0 { s.doc.lang } else { code::by_start(&l.text.slice(0..l.text.whole(300))).unwrap_or(0) };
                    s.doc = Doc::new(l.text, lang);
                    s.recolor();
                } else if s.doc.dirty() { s.news = Some(News::Changed); return self.paint(); } else { s.doc.eol = l.eol; s.doc.renew(&l.text); }
                (s.doc.enc, s.doc.eol, s.stamp, s.locked, s.broken, s.error) = (l.enc, l.eol, l.stamp, l.locked, l.broken, None);
                s.doc.touched = Some(0);
                s.fresh(&g);
                if let Some((at, top)) = s.then.take() { let at = s.text().whole(at); s.doc.one(at, at); s.top = top.min(s.text().lines() - 1); s.scroll(0.0, &g); }
            }
            // The text here is older than the file by now. No stamp fits, so it is read again next time, and saving asks.
            Err(e) => if first { s.error = Some(e); } else if s.path.as_ref().is_some_and(|p| p.exists()) { (s.stamp, s.news) = (Some((std::time::SystemTime::UNIX_EPOCH, 0)), Some(News::Changed)); } else { s.news = Some(News::Gone); },
        }
        self.keep_soon();
        self.seek();
        if let Some((to, line, col)) = self.goes && to == id && self.sheet().id == id { self.goes = None; self.go_when_there(line, col); }
        self.paint();
    }
    /// Save. Asks for a name if there is none.
    fn save(&mut self, n: usize) { self.save_now(n, false); }
    /// `sure`: the user has said that this file may be written over
    fn save_now(&mut self, n: usize, sure: bool) {
        let me = self.me;
        let Some(s) = self.sheets.get_mut(n) else { return };
        if s.saving { s.more = true; return; }
        if s.load.is_some() || s.asleep || s.error.is_some() { return; }
        let Some(p) = s.path.clone() else { return win::post(me, DIALOG, s.id as usize, 0) };
        // Changed on disk since, or made by somebody else meanwhile: ask before overwriting
        if !sure && let now @ Some(_) = file::stamp(&p) && now != s.stamp { s.news = Some(News::Changed); s.closes = false; self.leaving = false; return self.paint(); }
        if !sure && s.broken { s.news = Some(News::Broken); s.closes = false; self.leaving = false; return self.paint(); }
        s.saving = true;
        let (id, mark, text, enc, eol, me) = (s.id, s.doc.mark(), s.text().clone(), s.doc.enc, s.doc.eol, me.0 as isize);
        std::thread::spawn(move || { let r = file::write(&p, &text, enc, eol); win::post(HWND(me as _), SAVED, Box::into_raw(Box::new((id, mark, r) as Saved)) as usize, 0); });
        self.paint();
    }
    fn save_as(&mut self, id: u64, p: &Path) {
        let Some(n) = self.find_id(id) else { return };
        let same = |q: &Path| q.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase();
        if self.sheets.iter().any(|s| s.id != id && s.path.as_deref().is_some_and(same)) { return self.say("This file is open in another tab."); }
        let s = &mut self.sheets[n];
        if s.saving || s.load.is_some() || s.asleep || s.error.is_some() { return self.say("This file is still being read or saved. Try again in a moment."); }
        s.was = Some((s.path.replace(p.into()), std::mem::replace(&mut s.title, title(p)), s.stamp.take(), s.doc.lang));
        (s.locked, s.news) = (false, None);
        if let Some(l) = code::by_file(p) && l != s.doc.lang { s.doc.lang = l; s.recolor(); }
        self.save_now(n, true);
        self.arrive();
    }
    fn saved(&mut self, (id, mark, r): Saved) {
        let Some(n) = self.find_id(id) else { return };
        let s = &mut self.sheets[n];
        s.saving = false;
        let (more, was) = (std::mem::take(&mut s.more), s.was.take());
        match r {
            Ok(stamp) => {
                (s.stamp, s.news, s.locked, s.broken) = (stamp, None, false, false);
                s.doc.is_saved(mark);
                if more && s.doc.dirty() { return self.save(n); }
                if s.closes && !s.doc.dirty() { self.drop_tab(n); }
                self.keep_soon();
            }
            Err(e) => {
                s.closes = false; self.leaving = false;
                // The new name stays, because it works as soon as Hyper is allowed
                if s.path.as_deref().and_then(Path::parent).is_some_and(ops::guarded) { s.doc.soil(); return self.say_blocked(); }
                if let Some(w) = was { let lang = w.3; (s.path, s.title, s.stamp) = (w.0, w.1, w.2); if s.doc.lang != lang { s.doc.lang = lang; s.recolor(); }
                    if n == self.at { self.arrive(); } }
                self.say(e);
            }
        }
        if self.leaving { win::post(self.me, WM_CLOSE, 0, 0); }
        self.paint();
    }
    /// Checks open files for outside changes, on a thread because network drives can be slow
    fn look(&self) {
        let l: Vec<(u64, PathBuf)> = self.sheets.iter().filter(|s| s.stamp.is_some() && !s.saving).filter_map(|s| Some((s.id, s.path.clone()?))).collect();
        if l.is_empty() { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || { let l: Vec<(u64, Stamp)> = l.into_iter().map(|(id, p)| (id, file::stamp(&p))).collect(); win::post(HWND(me as _), LOOKED, Box::into_raw(Box::new(l)) as usize, 0); });
    }
    fn looked(&mut self, l: Vec<(u64, Stamp)>) {
        for (id, now) in l {
            let Some(n) = self.find_id(id) else { continue };
            let s = &mut self.sheets[n];
            if now == s.stamp && s.news == Some(News::Gone) { s.news = None; }
            if s.saving || s.load.is_some() || now == s.stamp || s.stamp.is_none() { continue; }
            match now {
                None => { if s.news != Some(News::Gone) { s.news = Some(News::Gone); s.doc.soil(); } }
                // No local changes: reload silently
                Some(_) if !s.doc.dirty() => { let enc = s.doc.enc; s.stamp = now; self.load(id, Some(enc)); }
                Some(_) => s.news = Some(News::Changed),
            }
        }
        self.paint();
    }

    /// `all`: also texts that are too long to be kept every few seconds
    fn session(&self, all: bool) -> (Session, Vec<(String, Text)>) {
        let mut drafts = vec![];
        let stays = |s: &&Sheet| s.error.is_none() && (s.path.is_some() || s.text().len() > 0);
        let at = self.sheets.iter().take(self.at).filter(stays).count();
        let tabs = self.sheets.iter().filter(stays).map(|s| {
            let draft = (s.doc.dirty() && s.load.is_none() && (all || s.text().len() <= keep::MOST)).then(|| { let n = format!("{:x}-{}-{}.txt", self.born, s.id, s.doc.version); drafts.push((n.clone(), s.text().clone())); n });
            let (caret, top) = s.then.unwrap_or((s.doc.sel().at, s.top));
            Kept { path: s.path.clone(), title: s.title.clone(), at: caret, top, draft, enc: s.doc.enc, eol: s.doc.eol, lang: code::LANGS[s.doc.lang].name.into(), stamp: s.stamp, broken: s.broken }
        }).collect();
        (Session { tabs, at }, drafts)
    }
    fn restore(&mut self) {
        let d = keep::home();
        let k = keep::read(&d);
        for t in k.tabs { self.again(&d, t); }
        self.at = k.at.min(self.sheets.len().saturating_sub(1));
        // Texts of second windows that never closed
        let left = keep::left();
        for d in &left { for t in keep::read(d).tabs { if t.draft.is_some() { self.again(d, t); } } }
        if left.is_empty() { return; }
        let (s, l) = self.session(true);
        match keep::write(&d, TURN.fetch_add(1, SeqCst), &s, &l) { Ok(()) => for d in &left { keep::end(d); }, Err(e) => crate::log(&format!("notepad, keeping: {e}")) }
    }
    /// A tab of last time. `d`: the folder with its text.
    fn again(&mut self, d: &Path, t: Kept) {
        let id = self.next_id();
        let lang = code::by_name(&t.lang).unwrap_or(0);
        let mut s = Sheet::new(id, Doc::default(), t.path, t.title);
        match t.draft.as_deref().and_then(|n| keep::draft(d, n)) {
            Some(text) => {
                // Its ends of lines are what they are, whatever the list says
                let eol = if text.lines() > 1 && t.eol == Eol::Crlf && text.start(1) > 1 && text.byte(text.start(1) - 2) != Some(b'\r') { Eol::Lf } else { t.eol };
                s.doc = Doc::new(text, lang);
                (s.doc.enc, s.doc.eol, s.stamp, s.broken) = (t.enc, eol, t.stamp, t.broken);
                s.doc.soil();
                let at = s.text().whole(t.at);
                s.doc.one(at, at);
                s.top = t.top.min(s.text().lines() - 1);
            }
            None if s.path.is_some() => { s.doc.lang = lang; (s.asleep, s.then) = (true, Some((t.at, t.top))); }
            None => return,
        }
        self.sheets.push(s);
    }
    fn keep_soon(&mut self) {
        // Not delayed by further typing. A long text is written as a whole each time, so less often: 20 seconds at the most.
        if self.home.is_none() || !cfg().on("notepad_keep") || std::mem::replace(&mut self.keeps, true) { return; }
        win::timer(self.me, KEEP, rest(self.sheets.iter().filter(|s| s.doc.dirty()).map(|s| s.text().len()).max().unwrap_or(0)));
    }
    /// The switch in the menu. Off: what lies in the folder is deleted at once, all of it is open here.
    fn keep_turn(&mut self) {
        let on = !cfg().on("notepad_keep");
        config::change(|c| c.set("notepad_keep", if on { "on" } else { "off" }));
        if on { self.keep_soon(); return self.say("Tabs and unsaved texts are kept from now on, also when the PC goes off"); }
        if let Some(d) = &self.home && let Err(e) = keep::write(d, TURN.fetch_add(1, SeqCst), &Session::default(), &[]) { crate::log(&format!("notepad, keeping: {e}")); return self.say("What was kept could not be deleted"); }
        self.say("Nothing is kept any more. Closing asks about every unsaved text");
    }
    fn keep_now(&self) { let Some(home) = self.home.clone() else { return }; let ((s, d), turn) = (self.session(false), TURN.fetch_add(1, SeqCst)); std::thread::spawn(move || if let Err(e) = keep::write(&home, turn, &s, &d) { crate::log(&format!("notepad, keeping: {e}")); }); }
    /// `false`: a question is open or a file is still being written
    fn leave(&mut self, always: bool) -> bool {
        let kept = !self.alone && (always || cfg().on("notepad_keep"));
        if self.sheets.iter().any(|s| s.saving) { self.leaving = true; return false; }
        let asks = |s: &Sheet| s.doc.dirty() && !(s.path.is_none() && s.text().len() == 0) && (!kept || s.text().len() > keep::MOST);
        if let Some(n) = self.sheets.iter().position(asks) { self.at = n; self.arrive(); self.ask_about(self.sheet().id, true); return false; }
        if self.alone { self.held = None; if let Some(d) = self.home.take() { keep::end(&d); } return true; }
        let (s, d) = if kept { self.session(false) } else { Default::default() };
        if let Err(e) = keep::write(&keep::home(), TURN.fetch_add(1, SeqCst), &s, &d) {
            crate::log(&format!("notepad, keeping: {e}"));
            // Session is off: ask about unsaved text
            if !d.is_empty() { self.leaving = false; self.say("The unsaved text could not be kept. Save it first."); return false; }
        }
        true
    }
    fn ask_about(&mut self, id: u64, leaves: bool) { if self.ask.replace((id, leaves)).is_none() { win::post(self.me, ASK, 0, 0); } self.paint(); }
    /// 0: save, 1: don't
    fn answer(&mut self, said: Option<usize>) {
        let Some((id, leaves)) = self.ask.take() else { return };
        let Some(n) = self.find_id(id) else { return };
        match said {
            Some(0) => { self.leaving = leaves; self.sheets[n].closes = true; self.save(n); }
            Some(_) => { self.drop_tab(n); if leaves { win::post(self.me, WM_CLOSE, 0, 0); } }
            None => self.leaving = false,
        }
        self.paint();
    }

    fn query(&self) -> Query { let c = cfg(); Query { what: self.what.to_string(), case: c.notepad.case, whole: c.notepad.whole, pattern: c.notepad.pattern } }
    fn searches(&self) -> bool { matches!(self.strip, Some(Strip::Find | Strip::Replace)) && !self.what.is_empty() }
    /// Reruns the search if the text or the query changed
    fn seek(&mut self) {
        if !self.searches() { self.hits.clear(); self.hits_of = None; self.waits = false; self.want = None; return; }
        let q = self.query();
        let s = self.sheet();
        let of = (s.id, s.doc.version, q.clone());
        if self.hits_of.as_ref() == Some(&of) { return; }
        let turn = TURN.fetch_add(1, SeqCst);
        let (text, me) = (s.text().clone(), self.me.0 as isize);
        self.hits_of = Some(of);
        self.wrong = None;
        self.seek.store(turn, SeqCst);
        let seek = self.seek.clone();
        match Finder::new(&q).map(|mut f| { let seek = self.seek.clone(); f.on = Box::new(move || seek.load(SeqCst) == turn); f }) {
            Err(e) => { self.wrong = Some(e); self.hits.clear(); self.waits = false; }
            Ok(f) => {
                self.waits = true;
                std::thread::spawn(move || {
                    let mut l = vec![];
                    f.all(&text, |_, base, (r, _)| { l.push(r.start + base..r.end + base); l.len() < MOST });
                    if seek.load(SeqCst) == turn { win::post(HWND(me as _), FOUND, Box::into_raw(Box::new((turn, l, f.tired.get()) as Hits)) as usize, 0); }
                });
            }
        }
    }
    fn found(&mut self, (turn, l, tired): Hits) {
        if self.seek.load(SeqCst) != turn || self.hits_of.is_none() { return; }
        self.hits = l;
        self.waits = false;
        match self.want.take() { Some(Want::Step(d)) => self.step(d), Some(Want::From(p)) => { let n = self.hits.partition_point(|h| h.start < p); self.go_hit(if n < self.hits.len() { n } else { 0 }); } None => {} }
        if tired { self.say("A line is too long for this pattern and was left out."); }
        self.paint();
    }
    fn go_hit(&mut self, n: usize) { let Some(r) = self.hits.get(n).cloned() else { return }; let g = self.geo(); let s = self.sheet_mut(); s.doc.one(r.start, r.end); s.see(&g, false); }
    /// Next or previous match, wraps around
    fn step(&mut self, down: bool) {
        if !self.searches() { if !self.what.is_empty() { self.strip = Some(Strip::Find); self.seek(); } else { return self.strip_open(Strip::Find); } }
        if self.waits { self.want = Some(Want::Step(down)); return; }
        let (s, all) = (self.sheet().doc.sel(), self.hits.len());
        if all == 0 { return; }
        let n = if down { self.hits.partition_point(|h| h.start < if s.any() { s.b() } else { s.at }) % all } else { (self.hits.partition_point(|h| h.start < s.a()) + all - 1) % all };
        self.go_hit(n);
        self.lit = true;
        self.paint();
    }
    /// Index of the selected match, from 1
    fn which(&self) -> Option<usize> { let s = self.sheet().doc.sel(); self.hits.binary_search_by_key(&(s.a(), s.b()), |h| (h.start, h.end)).ok().map(|n| n + 1) }
    fn strip_open(&mut self, s: Strip) {
        let d = &self.sheet().doc;
        let (sel, line) = (d.sel(), d.text.line_of(d.sel().at) + 1);
        // Prefill with the selection if it is on one line
        let marked = (sel.any() && sel.r().len() < 1000).then(|| d.text.slice(sel.r())).filter(|s| !s.contains('\n'));
        self.begun = sel.a();
        self.strip = Some(s);
        if s == Strip::Go { self.line.put(&line.to_string()); self.line.all(); self.typing = Some(Hit::Line); } else {
            if let Some(m) = marked { self.what.put(&m); }
            self.what.all();
            self.typing = Some(Hit::What);
        }
        self.seek();
        self.see(false);
    }
    fn strip_shut(&mut self) { self.strip = None; self.typing = None; self.seek(); self.see(false); }
    fn written(&mut self, d: Did) {
        if d == Did::Changed && self.typing == Some(Hit::Palette) { self.palette_look(); }
        if d == Did::Changed && self.typing == Some(Hit::What) { self.seek(); self.want = Some(Want::From(self.begun)); if self.what.is_empty() { self.want = None; } }
        if d != Did::No { self.lit = true; self.paint(); }
    }
    fn fields(&mut self) -> Option<&mut Field> { match self.typing? { Hit::What => Some(&mut self.what), Hit::With => Some(&mut self.with), Hit::Line => Some(&mut self.line), Hit::Palette => self.palette.as_mut().map(|p| &mut p.field), _ => None } }
    fn replace(&mut self, all: bool) {
        self.seek();
        if !self.can_write() || self.wrong.is_some() || !self.searches() { return; }
        let Ok(f) = Finder::new(&self.query()) else { return };
        let with = self.with.to_string();
        if all {
            let mut l = vec![];
            // The search has been there already, and every match gets the same
            if !self.waits && !(self.query().pattern && with.contains(['$', '\\'])) { l.extend(self.hits.iter().map(|h| (h.clone(), with.clone()))); } else { f.all(self.sheet().text(), |s, base, h| { l.push((h.0.start + base..h.0.end + base, f.fill(s, &h, &with))); l.len() < MOST }); }
            let n = l.len();
            self.sheet_mut().doc.replace(l);
            // Ctrl + Z goes to the text, not the search field
            self.typing = None;
            self.changed();
            return self.say(if n == 1 { "1 replaced".into() } else if n >= MOST { format!("{n} replaced, there can be more. Press All again") } else { format!("{n} replaced") });
        }
        let d = &self.sheet().doc;
        let s = d.sel();
        // First press selects, the second one replaces
        let b = if f.lines { s.a()..d.text.whole((s.b() + 4096).min(d.text.len())) } else { d.text.line(d.text.line_of(s.a())) };
        let line = d.text.slice(b.clone());
        let from = s.a() - b.start;
        if s.any() && let Some(h) = f.first(&line, from).filter(|h| h.0 == (from..s.b() - b.start)) {
            let new = f.fill(&line, &h, &with);
            self.sheet_mut().doc.replace(vec![(s.r(), new)]);
            self.changed();
        }
        self.step(true);
    }
    /// "120" or "120:8"
    fn go_line(&mut self) {
        let mut p = self.line.split(':').map(|n| n.parse::<usize>().unwrap_or(0));
        let (line, col) = (p.next().unwrap_or(0).max(1) - 1, p.next().unwrap_or(0).max(1) - 1);
        let t = self.sheet().text();
        let r = t.line(line.min(t.lines() - 1));
        let mut at = r.start;
        for _ in 0..col { if at >= r.end { break; } at = t.next(at); }
        self.sheet_mut().doc.one(at, at);
        self.strip_shut();
        self.see(true);
    }

    fn can_write(&self) -> bool { let s = self.sheet(); s.load.is_none() && s.error.is_none() && !s.asleep }
    fn see(&mut self, middle: bool) {
        let g = self.geo();
        self.sheet_mut().see(&g, middle);
        (self.slide, self.slid, self.lit) = (Glide::at(0.0), 0.0, true);
        Field::beat(self.me, true);
        self.paint();
    }
    fn changed(&mut self) {
        // Detect the language from the first line
        let s = self.sheet_mut();
        if s.path.is_none() && s.doc.lang == 0 && s.doc.touched.is_some_and(|t| t < 100) && let Some(l) = code::by_start(&s.text().slice(0..s.text().whole(200))) { s.doc.lang = l; s.recolor(); }
        self.seek();
        self.keep_soon();
        self.see(false);
    }
    fn write(&mut self, f: impl FnOnce(&mut Doc)) { if self.can_write() { f(&mut self.sheet_mut().doc); self.changed(); } }
    fn go(&mut self, keep: bool, f: impl Fn(&Doc, &Sel) -> usize) { self.sheet_mut().doc.go(keep, f); self.see(false); }
    /// Moves by rows and keeps x. `more`: adds a caret.
    fn rows(&mut self, down: bool, many: usize, keep: bool, more: bool) {
        let g = self.geo();
        let s = self.sheet_mut();
        let mut l: Vec<Sel> = vec![];
        let old = s.doc.sels.clone();
        let main = s.doc.main;
        for x in &old {
            // From the edge of the selection
            let from = if keep || more || !x.any() { x.at } else if down { x.b() } else { x.a() };
            let (at, goal) = s.beside(from, x.goal, down, many, &g);
            l.push(Sel { from: if keep { x.from } else { at }, at, goal: Some(goal) });
        }
        let m = l.remove(main.min(l.len() - 1));
        l.push(m);
        if more { let new = l.pop().unwrap(); l = old; l.push(Sel { from: new.at, ..new }); }
        s.doc.set(l);
        s.doc.pause();
        self.see(false);
    }
    fn letters(&self) -> u32 { cfg().notepad.letters.unwrap_or(14) }
    fn zoom(&mut self, by: i32) { let n = if by == 0 { 14 } else { (self.letters() as i32 + by).clamp(7, 60) as u32 }; self.keep(|c| c.letters = (n != 14).then_some(n)); let g = self.geo(); let s = self.sheet_mut(); s.fresh(&g); s.scroll(0.0, &g); self.paint(); }
    fn wraps(&self) -> bool { let c = cfg(); if self.sheet().code() { c.notepad.code_wraps } else { !c.notepad.text_long } }
    fn turn_wrap(&mut self) { let code = self.sheet().code(); self.keep(|c| if code { c.code_wraps ^= true } else { c.text_long ^= true }); self.see(false); }
    fn numbers(&self) -> bool { cfg().notepad.numbers.unwrap_or_else(|| self.sheet().code()) }
    fn slide_by(&mut self, by: f32) {
        let rest = self.slide.to - self.slid;
        (self.slide, self.slid) = (Glide::at(0.0), 0.0);
        self.slide.go(rest + by, 130.0);
        win::animate(self.me);
    }
    fn copy(&mut self) { let s = self.sheet().doc.copied(); if s.trim_end_matches(['\r', '\n']).is_empty() && self.sheet().doc.marked() == 0 { return; }
        if !field::copy(self.me, &s) { self.say("Another program holds the clipboard."); } }
    fn paste(&mut self) { if let Some(t) = field::pasted(self.me) && !t.is_empty() { self.write(|d| d.insert(&t)); } }
    fn whole_screen(&mut self) { win::whole(self.me, &mut self.full); }
    fn date(&mut self) {
        let mut b = [0u16; 80];
        let mut said = String::new();
        unsafe {
            let n = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut b)).max(1) as usize;
            said += &String::from_utf16_lossy(&b[..n - 1]);
            let n = GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, PCWSTR::null(), Some(&mut b), PCWSTR::null()).max(1) as usize;
            said += " "; said += &String::from_utf16_lossy(&b[..n - 1]);
        }
        self.write(|d| d.insert(&said));
    }

    fn entry(&self, s: &'static str, t: impl Into<String>, keys: &'static str, f: impl FnOnce(&mut Notepad) + 'static) -> Item { let h = self.me.0 as isize; Item { keys, ..item(s, t, move || { with(HWND(h as _), f); }) } }
    fn below(&self, h: Hit, up: bool) -> POINT {
        let r = self.hots.iter().find(|x| x.1 == h).map_or(rect(8.0, 0.0, 0.0, 30.0), |x| x.0);
        let mut p = POINT { x: ((r.x + if up { r.w / 2.0 } else { 100.0 }) * self.scale) as i32, y: ((if up { r.y } else { r.bottom() }) * self.scale) as i32 };
        unsafe { let _ = ClientToScreen(self.me, &mut p); }
        p
    }
    fn menu_file(&self) {
        let mut l = vec![
            self.entry("\u{E710}", "New tab", "Ctrl + N", |n| { n.blank(); n.paint(); }), self.entry(sign::FOLDER, "Open", "Ctrl + O", |n| win::post(n.me, DIALOG, 0, 0)), line(),
            self.entry("\u{E74E}", "Save", "Ctrl + S", |n| n.save(n.at)), self.entry("\u{E792}", "Save as", "Ctrl + Shift + S", |n| win::post(n.me, DIALOG, n.sheet().id as usize, 0)), self.entry("", "Save all", "", |n| n.save_all()), line(),
        ];
        l.extend([self.entry("\u{E78B}", "Open in a second window", "", |n| n.apart()), self.entry(if cfg().on("notepad_keep") { sign::CHECK } else { "" }, "Keep unsaved texts", "", |n| n.keep_turn()), line()]);
        if self.sheet().path.is_some() { l.extend(self.entries_path(self.at)); l.push(line()); }
        l.push(self.entry(sign::CLOSE, "Close tab", "Ctrl + W", |n| n.close_tab(n.at)));
        l.push(self.entry("", "Close window", "Alt + F4", |n| win::post(n.me, WM_CLOSE, 0, 0)));
        menu::show(l, self.below(Hit::File, false), false);
    }
    fn entries_path(&self, n: usize) -> Vec<Item> {
        let Some(p) = self.sheets[n].path.clone() else { return vec![] };
        let (a, b) = (p.clone(), p.to_string_lossy().to_string());
        vec![item(sign::FOLDER, "Open file location", move || sys::ourselves(&format!("--files \"{}\"", a.display()))), self.entry("\u{E71B}", "Copy path", "", move |n| { field::copy(n.me, &b); n.say("Path copied"); })]
    }
    fn save_all(&mut self) { for n in 0..self.sheets.len() { if self.sheets[n].doc.dirty() && self.sheets[n].path.is_some() { self.save(n); } } if self.sheet().path.is_none() { self.save(self.at); } }
    fn menu_edit(&self, at: POINT, all: bool) {
        let d = &self.sheet().doc;
        let can = |mut i: Item, yes: bool| { if !yes { i.act = None; } i };
        let mut l = vec![can(self.entry("\u{E7A7}", "Undo", "Ctrl + Z", |n| n.back(true)), d.can(true))];
        if all { l.push(can(self.entry("\u{E7A6}", "Redo", "Ctrl + Y", |n| n.back(false)), d.can(false))); }
        l.extend([line(), self.entry("\u{E8C6}", "Cut", "Ctrl + X", |n| { n.copy(); n.write(|d| d.cut()); }), self.entry("\u{E8C8}", "Copy", "Ctrl + C", |n| n.copy()), self.entry("\u{E77F}", "Paste", "Ctrl + V", |n| n.paste()), self.entry("\u{E8B3}", "Select all", "Ctrl + A", |n| { n.sheet_mut().doc.all(); n.paint(); }), line()]);
        if all { l.extend([self.entry(sign::SEARCH, "Find", "Ctrl + F", |n| n.strip_open(Strip::Find)), self.entry("\u{E8AB}", "Replace", "Ctrl + H", |n| n.strip_open(Strip::Replace)), self.entry("", "Go to line", "Ctrl + G", |n| n.strip_open(Strip::Go)), line()]); }
        l.push(self.entry("", "Select next match", "Ctrl + D", |n| n.same(false)));
        if all { l.push(self.entry("", "Select all matches", "Alt + F3", |n| n.same(true))); }
        if code::LANGS[d.lang].off().is_some() { l.push(self.entry("", "Comment", "Ctrl + /", |n| n.write(|d| d.comment()))); }
        if all { l.extend([self.entry("", "Move line up", "Alt + Up", |n| n.write(|d| d.shift(false))), self.entry("", "Move line down", "Alt + Down", |n| n.write(|d| d.shift(true))), self.entry("", "Duplicate", "Ctrl + Shift + D", |n| n.write(|d| d.double())), self.entry("", "Delete line", "Ctrl + Shift + K", |n| n.write(|d| d.delete_lines())), line(), self.entry("\u{E787}", "Time and date", "F5", |n| n.date())]); }
        menu::show(l, at, false);
    }
    fn menu_view(&self) {
        let tick = |on: bool| if on { sign::CHECK } else { "" };
        let (numbers, wraps) = (self.numbers(), self.wraps());
        menu::show(vec![
            self.entry(tick(wraps), "Word wrap", "Alt + Z", |n| n.turn_wrap()), self.entry(tick(numbers), "Line numbers", "", move |n| { n.keep(|c| c.numbers = Some(!numbers)); n.see(false); }), line(),
            self.entry("\u{E8A3}", "Zoom in", "Ctrl + Plus", |n| n.zoom(1)), self.entry("\u{E71F}", "Zoom out", "Ctrl + Minus", |n| n.zoom(-1)), self.entry("", "Usual size", "Ctrl + 0", |n| n.zoom(0)), line(),
            self.entry(tick(self.tree.is_some()), "Folder at the side", "Ctrl + B", |n| n.tree_turn()), self.entry(tick(cfg().notepad.map), "Map of the text", "Ctrl + M", |n| { n.keep(|c| c.map ^= true); n.see(false); }), self.entry(tick(self.page.is_some()), "Page beside the text", "F9", |n| n.page_turn()), self.entry(tick(self.compare.is_some()), "Compare with the saved file", "F8", |n| n.compare_saved()), line(),
            self.entry("\u{E8D2}", "Font", "", |n| n.menu_font()), self.entry("\u{E756}", "All commands", "Ctrl + Shift + P", |n| n.ask_for(palette::Kind::Commands)), line(),
            self.entry("", "Full screen", "F11", |n| n.whole_screen()), item(sign::GEAR, "Settings", || sys::ourselves("--settings files")),
        ], self.below(Hit::View, false), false);
    }
    fn menu_tab(&self, k: usize) {
        let id = self.sheets[k].id;
        let mut l = vec![self.entry(sign::CLOSE, "Close", "Ctrl + W", move |n| if let Some(k) = n.find_id(id) { n.close_tab(k) }), self.entry("", "Close others", "", move |n| {
            // Keep tabs with unsaved changes
            let l: Vec<u64> = n.sheets.iter().filter(|s| s.id != id && !s.doc.dirty() && !s.saving).map(|s| s.id).collect();
            for x in l { if let Some(k) = n.find_id(x) { n.drop_tab(k); } }
            if let Some(k) = n.find_id(id) { n.show(k); }
        })];
        if self.sheets[k].path.is_some() { l.push(line()); l.extend(self.entries_path(k)); }
        menu::show(l, win::pointer(), false);
    }
    fn menu_foot(&self, h: Hit) {
        let d = &self.sheet().doc;
        let tick = |on: bool| if on { sign::CHECK } else { "" };
        let l: Vec<Item> = match h {
            Hit::Lang => code::LANGS.iter().enumerate().map(|(k, l)| self.entry(tick(k == d.lang), l.name, "", move |n| { let s = n.sheet_mut(); s.doc.lang = k; s.recolor(); n.see(false); })).collect(),
            Hit::Enc => {
                let mut l: Vec<Item> = Enc::all().into_iter().map(|e| self.entry(tick(e == d.enc), format!("Save as {}", e.name()), "", move |n| { let s = n.sheet_mut(); if s.doc.enc != e { s.doc.enc = e; s.doc.soil(); } n.keep_soon(); n.paint(); })).collect();
                // Reopen with another encoding
                if self.sheet().path.is_some() && !d.dirty() { l.push(line()); l.extend(Enc::all().into_iter().filter(|e| e.kind != d.enc.kind && !(e.mark && e.kind == file::Kind::Utf8)).map(|e| self.entry("", format!("Reload as {}", e.name()), "", move |n| { let id = n.sheet().id; n.load(id, Some(Enc { mark: false, ..e })); }))); }
                l
            }
            Hit::Eol => [Eol::Crlf, Eol::Lf, Eol::Cr].into_iter().map(|e| self.entry(tick(e == d.eol), e.name(), "", move |n| n.write(|d| d.turn(e)))).collect(),
            _ => { let one = |t: &'static str, i: Indent| self.entry(tick(i == d.indent), t, "", move |n| { n.sheet_mut().doc.indent = i; n.see(false); }); let i = |tabs, size| Indent { tabs, size }; vec![one("2 spaces", i(false, 2)), one("4 spaces", i(false, 4)), one("8 spaces", i(false, 8)), line(), one("Tab, 2 wide", i(true, 2)), one("Tab, 4 wide", i(true, 4)), one("Tab, 8 wide", i(true, 8))] }
        };
        menu::show(l, self.below(h, true), true);
    }
    fn same(&mut self, all: bool) { let d = &mut self.sheet_mut().doc; if all { d.all_same(); } else { d.next_same(); } self.see(false); }
    fn back(&mut self, undo: bool) { if self.can_write() && self.sheet_mut().doc.back(undo) { self.changed(); } }

    fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max if self.full.is_some() => self.whole_screen(),
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Allow => { self.toast = None; self.paint(); waiting::ask(); }
            Hit::Tab(n) => self.show(n), Hit::TabClose(n) => self.close_tab(n), Hit::NewTab => { self.blank(); self.paint(); }
            Hit::AllTabs => { let l = self.sheets.iter().enumerate().map(|(k, s)| { let id = s.id; self.entry(if k == self.at { sign::CHECK } else { "" }, s.title.clone(), "", move |n| if let Some(k) = n.find_id(id) { n.show(k) }) }).collect(); menu::show(l, win::pointer(), false); }
            Hit::File => self.menu_file(), Hit::Edit => self.menu_edit(self.below(Hit::Edit, false), true), Hit::View => self.menu_view(),
            Hit::Case | Hit::Whole | Hit::Pattern => { self.keep(|c| match h { Hit::Case => c.case ^= true, Hit::Whole => c.whole ^= true, _ => c.pattern ^= true }); self.seek(); self.want = Some(Want::From(self.begun)); self.paint(); }
            Hit::Before => self.step(false), Hit::Next => self.step(true), Hit::One => self.replace(false), Hit::All => self.replace(true), Hit::Shut => self.strip_shut(),
            Hit::Spot => self.strip_open(Strip::Go), Hit::Lang | Hit::Enc | Hit::Eol | Hit::Indent => self.menu_foot(h), Hit::Zoom => self.zoom(0),
            Hit::Reload => { let s = self.sheet_mut(); s.news = None; let m = s.doc.mark(); s.doc.is_saved(m); let (id, enc) = (s.id, s.doc.enc); self.load(id, Some(enc)); self.paint(); }
            // Ignore the version on disk from now on
            Hit::Mine if self.sheet().news == Some(News::Broken) => { let s = self.sheet_mut(); (s.news, s.broken) = (None, false); self.save(self.at); }
            Hit::Elsewhere => win::post(self.me, DIALOG, self.sheet().id as usize, 0),
            Hit::Mine => { let s = self.sheet_mut(); s.stamp = s.path.as_deref().and_then(file::stamp); s.news = None; s.doc.soil(); self.paint(); }
            Hit::Pick(n) => self.palette_go(n), Hit::PaletteShut => self.palette_shut(), Hit::Node(n) => self.tree_press(n), Hit::TreeAgain => { if let Some(t) = &mut self.tree { t.again(); } self.paint(); } Hit::TreeOther => win::post(self.me, DIALOG, FOLDER, 0),
            Hit::PageLine(n) => self.page_press(n), Hit::Take(n) => self.compare_take(n), Hit::CompareShut => { self.compare = None; self.see(false); }
            Hit::What | Hit::With | Hit::Line | Hit::Bar | Hit::Flat | Hit::Palette | Hit::PaletteStay | Hit::Tree | Hit::Map => {}
        }
    }

    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let (shift, alt) = (win::held(VK_SHIFT), win::held(VK_MENU));
        let both = win::held(VK_CONTROL) && alt;
        // AltGr is Ctrl + Alt and types characters
        let ctrl = win::held(VK_CONTROL) && !alt;
        if self.palette.is_some() && !alt { return self.palette_key(k) || !ctrl; }
        if self.compare.is_some() && !alt { match k { VK_ESCAPE | VK_F8 => { self.compare = None; self.see(false); return true; } VK_DOWN | VK_NEXT => { self.compare_wheel(if k == VK_DOWN { -0.4 } else { -8.0 }); return true; } VK_UP | VK_PRIOR => { self.compare_wheel(if k == VK_UP { 0.4 } else { 8.0 }); return true; } VK_Z if ctrl => { self.back(!shift); if let Some(c) = self.compare.take() { self.compare_with(c.name, c.other); } return true; } _ if !ctrl => return true, _ => {} } }
        let everywhere = ctrl && matches!(k, VK_F | VK_H | VK_G | VK_S | VK_O | VK_N | VK_T | VK_W | VK_TAB | VK_OEM_PLUS | VK_OEM_MINUS | VK_ADD | VK_SUBTRACT | VK_0 | VK_NUMPAD0 | VK_P | VK_B | VK_M) || matches!(k, VK_F3 | VK_F11 | VK_F5 | VK_F8 | VK_F9) || alt;
        if let Some(t) = self.typing && !everywhere {
            match k {
                VK_ESCAPE => self.strip_shut(),
                VK_RETURN => match t { Hit::Line => self.go_line(), Hit::With => self.replace(ctrl), _ => self.step(!shift) },
                VK_DOWN if t != Hit::Line => self.step(true), VK_UP if t != Hit::Line => self.step(false),
                VK_TAB => { if self.strip == Some(Strip::Replace) { self.typing = Some(if t == Hit::What { Hit::With } else { Hit::What }); self.fields().unwrap().all(); self.paint(); } }
                _ => { let me = self.me; let d = self.fields().map_or(Did::No, |f| f.key(k, me)); self.written(d); return d != Did::No; }
            }
            return true;
        }
        let page = { let g = self.geo(); ((g.body.h / g.high) as usize).max(2) - 1 };
        let n = self.sheets.len();
        match k {
            VK_UP | VK_DOWN if both => self.rows(k == VK_DOWN, 1, false, true),
            _ if both => return false,
            VK_UP | VK_DOWN if alt => self.write(|d| d.shift(k == VK_DOWN)), VK_Z if alt => self.turn_wrap(), VK_F3 if alt => self.same(true),
            VK_F if alt => self.act(Hit::File), VK_E if alt => self.act(Hit::Edit), VK_V if alt => self.act(Hit::View),
            _ if alt => return false,
            VK_N | VK_T if ctrl && !shift => { self.blank(); self.paint(); } VK_T if ctrl => if let Some(p) = self.shut.pop() { self.open(&p); self.paint(); },
            VK_O if ctrl => win::post(self.me, DIALOG, 0, 0), VK_S if ctrl && shift => win::post(self.me, DIALOG, self.sheet().id as usize, 0), VK_S if ctrl => self.save(self.at),
            VK_W | VK_F4 if ctrl => self.close_tab(self.at), VK_TAB if ctrl => self.show((self.at + if shift { n - 1 } else { 1 }) % n),
            VK_NEXT if ctrl => self.show((self.at + 1) % n), VK_PRIOR if ctrl => self.show((self.at + n - 1) % n),
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 | VK_8 if ctrl => self.show((k.0 - VK_1.0) as usize), VK_9 if ctrl => self.show(n - 1),
            VK_P if ctrl && shift => self.ask_for(palette::Kind::Commands), VK_P if ctrl => self.ask_for(palette::Kind::Files), VK_F if ctrl && shift => self.ask_for(palette::Kind::Inside), VK_B if ctrl => self.tree_turn(), VK_M if ctrl => { self.keep(|c| c.map ^= true); self.see(false); } VK_F8 => self.compare_saved(), VK_F9 => self.page_turn(),
            VK_F if ctrl => self.strip_open(Strip::Find), VK_H if ctrl => self.strip_open(Strip::Replace), VK_G if ctrl => self.strip_open(Strip::Go), VK_F3 => self.step(!shift),
            VK_OEM_PLUS | VK_ADD if ctrl => self.zoom(1), VK_OEM_MINUS | VK_SUBTRACT if ctrl => self.zoom(-1), VK_0 | VK_NUMPAD0 if ctrl => self.zoom(0),
            VK_Z if ctrl => self.back(!shift), VK_Y if ctrl => self.back(false),
            VK_C | VK_INSERT if ctrl => self.copy(), VK_X if ctrl => { self.copy(); self.write(|d| d.cut()); } VK_DELETE if shift && self.sheet().doc.marked() > 0 => { self.copy(); self.write(|d| d.cut()); }
            VK_V if ctrl => self.paste(), VK_INSERT if shift => self.paste(), VK_A if ctrl => { self.sheet_mut().doc.all(); self.paint(); }
            VK_D if ctrl && shift => self.write(|d| d.double()), VK_D if ctrl => self.same(false), VK_K if ctrl && shift => self.write(|d| d.delete_lines()), VK_L if ctrl => { self.sheet_mut().doc.mark_lines(); self.see(false); }
            VK_J if ctrl => self.write(|d| d.join()), VK_U if ctrl => self.write(|d| d.recase(shift)), VK_OEM_2 | VK_DIVIDE if ctrl => self.write(|d| d.comment()),
            VK_LEFT if ctrl => self.go(shift, |d, s| d.text.word_before(s.at)), VK_RIGHT if ctrl => self.go(shift, |d, s| d.text.word_after(s.at)),
            VK_LEFT => self.go(shift, |d, s| if s.any() && !shift { s.a() } else { d.text.before(s.at) }), VK_RIGHT => self.go(shift, |d, s| if s.any() && !shift { s.b() } else { d.text.next(s.at) }),
            VK_UP | VK_DOWN if ctrl => { let g = self.geo(); let by = if k == VK_DOWN { g.high } else { -g.high }; self.sheet_mut().scroll(by, &g); self.paint(); }
            VK_UP | VK_DOWN => self.rows(k == VK_DOWN, 1, shift, false), VK_PRIOR | VK_NEXT => self.rows(k == VK_NEXT, page, shift, false),
            VK_HOME if ctrl => self.go(shift, |_, _| 0), VK_END if ctrl => self.go(shift, |d, _| d.text.len()),
            VK_HOME => self.go(shift, |d, s| d.home(s.at)), VK_END => self.go(shift, |d, s| d.text.line(d.text.line_of(s.at)).end),
            VK_BACK => self.write(|d| d.erase(true, ctrl)), VK_DELETE => self.write(|d| d.erase(false, ctrl)),
            VK_RETURN if ctrl => self.write(|d| { d.go(false, |d, s| d.text.line(d.text.line_of(s.at)).end); d.enter(); }), VK_RETURN => self.write(|d| d.enter()), VK_TAB => self.write(|d| d.tab(shift)),
            VK_F5 => self.date(), VK_F11 => self.whole_screen(), VK_APPS => self.menu_edit(win::pointer(), false), VK_F10 if shift => self.menu_edit(win::pointer(), false),
            VK_ESCAPE => if self.sheet().doc.sels.len() > 1 { let s = self.sheet().doc.sel(); self.sheet_mut().doc.one(s.from, s.at); self.paint(); } else if self.strip.is_some() { self.strip_shut(); } else if self.full.is_some() { self.whole_screen(); } else if self.sheet().doc.sel().any() { let at = self.sheet().doc.sel().at; self.sheet_mut().doc.one(at, at); self.paint(); },
            _ => return false,
        }
        true
    }
    fn char(&mut self, c: u32) {
        if self.typing.is_some() { let d = self.fields().map_or(Did::No, |f| f.char(c)); return self.written(d); }
        if c < 32 || c == 127 || win::held(VK_CONTROL) && !win::held(VK_MENU) { return; }
        // Surrogate pairs arrive as two messages
        let c = match c { 0xD800..=0xDBFF => { self.high = c as u16; return; } 0xDC00..=0xDFFF => char::decode_utf16([std::mem::take(&mut self.high), c as u16]).next().and_then(Result::ok), _ => char::from_u32(c) };
        if let Some(c) = c { self.write(|d| d.typed(c)); }
    }

    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    fn on_text(&self, at: (f32, f32)) -> bool { let b = self.geo().body; self.hit(at).is_none() && at.1 >= b.y && at.1 < b.bottom() && at.0 < b.right() + 4.0 && self.can_write() }
    fn button_down(&mut self, at: (f32, f32), double: bool) {
        let hit = self.hit(at);
        unsafe { SetCapture(self.me); }
        match hit {
            Some(h @ (Hit::What | Hit::With | Hit::Line | Hit::Palette)) => { self.typing = Some(h); if let Some(f) = self.fields() { f.down(at.0, double); } self.lit = true; return self.paint(); }
            Some(Hit::Bar) => { self.grip = Some(Grip { unit: Unit::Bar(self.bar_grab(at)), from: 0..0, rest: vec![] }); return self.pull(at); }
            Some(Hit::Map) => { self.grip = Some(Grip { unit: Unit::Map, from: 0..0, rest: vec![] }); return self.pull(at); }
            Some(Hit::Flat) => { self.grip = Some(Grip { unit: Unit::Flat(at.0), from: 0..0, rest: vec![] }); return; }
            Some(_) => return,
            None => {}
        }
        if !self.on_text(at) { return; }
        self.typing = None;
        let g = self.geo();
        let (ctrl, shift, alt) = (win::held(VK_CONTROL), win::held(VK_SHIFT), win::held(VK_MENU));
        let most = if crate::DRY { 5000 } else { unsafe { GetDoubleClickTime() } };
        let quick = self.clicks.0.is_some_and(|t| t.elapsed().as_millis() < most as u128);
        self.clicks = (Some(Instant::now()), if double { 2 } else if quick && self.clicks.1 == 2 { 3 } else { 1 });
        let s = self.sheet();
        let p = s.near(at, &g);
        let line = |p: usize| { let n = s.text().line_of(p); s.text().start(n)..s.text().start(n + 1) };
        let beside = at.0 < g.body.x - 4.0;
        let (unit, from) = if beside { (Unit::Line, line(p)) } else if alt { (Unit::Column(at.0 - g.body.x + s.left), p..p) } else { match self.clicks.1 { 2 => (Unit::Word, s.text().word_at(p)), 3 => (Unit::Line, line(p)), _ => (Unit::Letter, p..p) } };
        let old = s.doc.sel();
        let from = if shift && unit == Unit::Letter { old.from..old.from } else { from };
        let rest = if ctrl && !shift { s.doc.sels.clone() } else { vec![] };
        self.grip = Some(Grip { unit, from, rest });
        self.pull(at);
    }
    /// Extends the selection while dragging
    fn pull(&mut self, at: (f32, f32)) {
        self.pointer = at;
        let Some(grip) = self.grip.clone() else { return };
        let g = self.geo();
        if grip.unit == Unit::Map { let p = self.map_part(at.1); self.sheet_mut().go_part(p, &g); return self.paint(); }
        match grip.unit { Unit::Bar(grab) => { let p = self.bar_part(at, grab); self.sheet_mut().go_part(p, &g); return self.paint(); } Unit::Flat(x) => { let k = self.flat_scale(); let s = self.sheet_mut(); s.left = (s.left + (at.0 - x) * k).max(0.0); self.grip = Some(Grip { unit: Unit::Flat(at.0), ..grip }); return self.paint(); } _ => {} }
        let s = self.sheet_mut();
        let p = s.near(at, &g);
        let t = s.text();
        let mut l = grip.rest;
        match grip.unit {
            Unit::Column(x) => {
                let (a, b) = (t.line_of(grip.from.start), t.line_of(p));
                let to = at.0 - g.body.x + s.left;
                let lines: Vec<usize> = if a <= b { (a..=b).collect() } else { (b..=a).rev().collect() };
                l.extend(lines.into_iter().take(20_000).map(|n| Sel::new(s.near_in(n, 0, x, &g), s.near_in(n, 0, to, &g))));
            }
            unit => {
                let r = match unit { Unit::Word => t.word_at(p), Unit::Line => { let n = t.line_of(p); t.start(n)..t.start(n + 1) } _ => p..p };
                l.push(if r.start < grip.from.start { Sel::new(grip.from.end, r.start) } else { Sel::new(grip.from.start, r.end.max(grip.from.end)) });
            }
        }
        s.doc.set(l);
        s.doc.pause();
        // Auto-scroll at the edges
        if at.1 < g.body.y || at.1 > g.body.bottom() || g.wrap.is_none() && (at.0 > g.body.right() || at.0 < g.body.x && s.left > 0.0 && grip.unit != Unit::Line) { win::timer(self.me, PULL, 30); } else { win::stop(self.me, PULL); }
        self.lit = true;
        self.paint();
    }
    fn pull_on(&mut self) {
        let (at, g) = (self.pointer, self.geo());
        if self.grip.is_none() { return win::stop(self.me, PULL); }
        let far = |v: f32, a: f32, b: f32| if v < a { (v - a).max(-120.0) } else if v > b { (v - b).min(120.0) } else { 0.0 };
        let (x, y) = (far(at.0, g.body.x, g.body.right()), far(at.1, g.body.y, g.body.bottom()));
        let s = self.sheet_mut();
        s.scroll(y * 0.7, &g);
        if g.wrap.is_none() { s.left = (s.left + x * 0.7).clamp(0.0, (s.wide - g.body.w + 3.0 * g.adv).max(0.0)); }
        self.pull(at);
    }
    fn moved(&mut self, at: (f32, f32)) {
        if self.grip.is_some() { return self.pull(at); }
        if let Some(f) = self.fields().filter(|f| f.dragging()) { f.drag(at.0); return self.paint(); }
        let h = self.hit(at);
        if h != self.hover { self.hover = h; self.paint(); }
        win::tell_when_left(self.me);
        self.pointer = at;
    }
    fn button_up(&mut self, at: (f32, f32)) {
        unsafe { let _ = ReleaseCapture(); }
        win::stop(self.me, PULL);
        if self.grip.take().is_some() { return self.paint(); }
        if let Some(f) = self.fields().filter(|f| f.dragging()) { return f.up(); }
        if let Some(h) = self.hit(at) && h == self.hover.unwrap_or(h) { self.act(h) }
    }
    fn right(&mut self, at: (f32, f32)) {
        match self.hit(at) {
            Some(Hit::Tab(n) | Hit::TabClose(n)) => self.menu_tab(n),
            Some(h @ (Hit::What | Hit::With | Hit::Line)) => { self.typing = Some(h); let me = self.me; if let Some(f) = self.fields() { f.menu(me, win::pointer()); } }
            None if self.on_text(at) => {
                let g = self.geo();
                let p = self.sheet().near(at, &g);
                if !self.sheet().doc.sels.iter().any(|s| s.any() && s.a() <= p && p <= s.b()) { self.sheet_mut().doc.one(p, p); self.paint(); }
                self.menu_edit(win::pointer(), false);
            }
            _ => {}
        }
    }
    fn copied(&mut self, l: LPARAM) -> Option<LRESULT> {
        let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
        if c.dwData != OPEN { return None; }
        let s = if c.lpData.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) }) };
        for p in s.lines() { self.open(Path::new(p)); }
        // Started again without a file: new tab, unless this one is empty
        if s.is_empty() && (self.sheet().path.is_some() || self.sheet().text().len() > 0) { self.blank(); }
        self.arrive();
        self.paint();
        Some(LRESULT(1))
    }
    /// Highlighter state for the rest of the file, on a thread
    fn ink_rest(&mut self) {
        let me = self.me.0 as isize;
        let s = self.sheet_mut();
        if std::mem::replace(&mut s.asked, true) { return; }
        let ((from, st), t, lang, id, version, gone) = (s.last_mark(), s.text().clone(), s.doc.lang, s.id, s.doc.version, s.gone.clone());
        std::thread::spawn(move || { let l = view::marks(&t, lang, from, st, || !gone.load(SeqCst)); win::post(HWND(me as _), INKED, Box::into_raw(Box::new((id, version, from, l) as Inked)) as usize, 0); });
    }
    fn blink(&mut self) { self.lit ^= true; let dc = unsafe { GetDC(Some(self.me)) }; self.show_carets(dc); unsafe { ReleaseDC(Some(self.me), dc); } }
    fn compose(&self) {
        use windows::Win32::UI::Input::Ime::*;
        let Some(r) = self.carets.first() else { return };
        let f = LOGFONTW { lfHeight: -((self.letters() as f32 * self.scale) as i32), ..Default::default() };
        unsafe { let c = ImmGetContext(self.me); if !c.is_invalid() { let _ = ImmSetCompositionFontW(c, &f); let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: r.left, y: r.top }, rcArea: RECT::default() }); let _ = ImmReleaseContext(self.me, c); } }
    }
}
/// Ms from a change to the moment it is kept
fn rest(long: usize) -> u32 { 2500 + (long / 128).min(17_500) as u32 }
fn untitled(n: usize) -> String { if n == 1 { "Untitled".into() } else { format!("Untitled {n}") } }
fn title(p: &Path) -> String { p.file_name().map_or_else(|| p.to_string_lossy().to_string(), |n| n.to_string_lossy().to_string()) }

impl View for Notepad {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); self.show_carets(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => unsafe {
                let r = DefWindowProcW(self.me, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
                let _ = ScreenToClient(self.me, &mut p);
                let at = (p.x as f32 / self.scale, p.y as f32 / self.scale);
                if self.full.is_some() { return Some(LRESULT(HTCLIENT as isize)); }
                if at.1 < 5.0 && !IsZoomed(self.me).as_bool() { return Some(LRESULT(HTTOP as isize)); }
                let h = self.hit(at);
                return Some(LRESULT(if h == Some(Hit::Max) { HTMAXBUTTON } else if at.1 < paint::TOP && h.is_none() { HTCAPTION } else { HTCLIENT } as isize));
            },
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); }
                unsafe { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: self.me, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => if w.0 as u32 != SIZE_MINIMIZED { self.resize(); let g = self.geo(); if let Some(s) = self.sheets.get_mut(self.at) { s.fresh(&g); s.scroll(0.0, &g); self.paint(); } },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (480.0 * self.scale) as i32, y: (300.0 * self.scale) as i32 }; },
            WM_ACTIVATE => {
                self.active = w.0 & 0xFFFF != 0;
                if self.active { config::reload(); self.colors(); self.look(); }
                Field::beat(self.me, self.active);
                self.lit = self.active;
                if !self.sheets.is_empty() { self.paint(); }
                return None;
            }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); self.colors(); let c = cfg(); code_font(&c.notepad.font, c.notepad.plain); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            LOADED => { let a = *unsafe { Box::from_raw(w.0 as *mut Got) }; self.loaded(a); }
            PERCENT => if let Some(n) = self.find_id(l.0 as u64) { if self.sheets[n].load.is_some() { self.sheets[n].load = Some(w.0 as u32); }
                if n == self.at { self.paint(); } },
            SAVED => { let a = *unsafe { Box::from_raw(w.0 as *mut Saved) }; self.saved(a); }
            LOOKED => { let a = *unsafe { Box::from_raw(w.0 as *mut Vec<(u64, Stamp)>) }; self.looked(a); }
            HEARD => { let h = *unsafe { Box::from_raw(w.0 as *mut palette::Heard) }; self.palette_heard(h); }
            FOUND => { let h = *unsafe { Box::from_raw(w.0 as *mut Hits) }; self.found(h); }
            INKED => { let (id, version, from, a) = *unsafe { Box::from_raw(w.0 as *mut Inked) }; if let Some(n) = self.find_id(id) && self.sheets[n].doc.version == version { self.sheets[n].marked(from, a); self.paint(); } }
            WM_TIMER => match w.0 {
                BLINK => if self.active { if self.typing.is_some() { self.paint() } else { self.blink() } },
                TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); }
                KEEP => { win::stop(self.me, KEEP); self.keeps = false; if cfg().on("notepad_keep") { self.keep_now(); } }
                PULL => self.pull_on(),
                _ => return None,
            },
            WM_COPYDATA => return self.copied(l),
            WM_DROPFILES => unsafe {
                let d = HDROP(w.0 as _);
                for n in 0..DragQueryFileW(d, u32::MAX, None) { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; let k = DragQueryFileW(d, n, Some(&mut b)); self.open(Path::new(&String::from_utf16_lossy(&b[..k as usize]))); }
                DragFinish(d);
                win::focus(self.me);
                self.arrive();
                self.paint();
            },
            WM_MOUSEMOVE => self.moved(at),
            win::LEFT => if self.grip.is_none() { self.hover = None; self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.button_down(at, m == WM_LBUTTONDBLCLK),
            WM_LBUTTONUP => self.button_up(at),
            WM_MBUTTONUP => if let Some(Hit::Tab(n) | Hit::TabClose(n)) = self.hit(at) { self.close_tab(n) },
            WM_RBUTTONUP => self.right(at),
            WM_MOUSEWHEEL if self.palette.is_none() && self.pointer.1 < paint::TOP => { let to = self.at as isize - win::wheel(w).signum() as isize; if to >= 0 { self.show(to as usize); } }
            WM_MOUSEWHEEL if self.palette.is_some() => self.palette_wheel(win::wheel(w)),
            WM_MOUSEWHEEL if self.compare.is_some() => self.compare_wheel(win::wheel(w)),
            WM_MOUSEWHEEL if self.tree.is_some() && self.pointer.0 < tree::WIDE && self.pointer.1 > paint::TOP => self.tree_wheel(win::wheel(w)),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let by = win::wheel(w);
                if win::held(VK_CONTROL) { self.zoom(if by > 0.0 { 1 } else { -1 }); return DONE; }
                let g = self.geo();
                if m == WM_MOUSEHWHEEL || win::held(VK_SHIFT) { let s = self.sheet_mut(); s.left = (s.left + if m == WM_MOUSEHWHEEL { by } else { -by } * 8.0 * g.adv).clamp(0.0, (s.wide - g.body.w + 3.0 * g.adv).max(0.0)); self.paint(); }
                else { self.slide_by(-by * 3.0 * g.high); }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            // Unhandled WM_SYSCHAR would beep
            WM_SYSCHAR if w.0 != 32 => {}
            WM_CHAR => self.char(w.0 as u32),
            EDIT => { let me = self.me; let d = self.fields().map_or(Did::No, |f| f.command(w.0, me)); self.written(d); }
            WM_IME_STARTCOMPOSITION => { let (me, k) = (self.me, self.scale); match self.fields() { Some(f) => f.compose(me, k, 0.0), None => self.compose() } return None; }
            RENEW => if self.leave(true) { win::close(self.me); },
            // Kept whatever the settings say: nobody can be asked any more. Only if that fails Windows has to wait.
            WM_QUERYENDSESSION => {
                let ((s, d), t) = (self.session(true), TURN.fetch_add(1, SeqCst));
                let r = self.home.as_ref().map_or(Err("no folder".into()), |h| keep::write(h, t, &s, &d));
                if let Err(e) = &r { crate::log(&format!("notepad, keeping: {e}")); }
                let ends = r.is_ok() || d.is_empty();
                unsafe { let _ = if ends { ShutdownBlockReasonDestroy(self.me) } else { ShutdownBlockReasonCreate(self.me, w!("There are texts that are not saved yet")) }; }
                return Some(LRESULT(ends as isize));
            }
            WM_CLOSE => { if !self.leave(false) { return DONE; }
                if let Some(s) = win::size_to_keep(self.me, &self.full, self.scale) { self.keep(|c| c.size = Some(s)); } return None; }
            WM_DESTROY => unsafe { PostQuitMessage(0); },
            _ => return None,
        }
        DONE
    }
    fn cursor(&self, l: LPARAM) -> PCWSTR {
        let at = win::spot(l, self.scale);
        match self.hit(at) { Some(Hit::What | Hit::With | Hit::Line | Hit::Palette) => IDC_IBEAM, Some(Hit::Tree | Hit::PaletteShut | Hit::PaletteStay | Hit::Map) => IDC_ARROW, None if self.on_text(at) && at.0 >= self.geo().body.x - 4.0 => IDC_IBEAM, None | Some(Hit::Bar | Hit::Flat | Hit::Tab(_)) => IDC_ARROW, _ => IDC_HAND }
    }
    fn touched(&mut self) { self.paint(); }
    fn frame(&mut self) -> bool {
        let now = self.slide.now();
        let by = now - self.slid;
        self.slid = now;
        if by != 0.0 && let Some(s) = self.sheets.get(self.at).map(|_| self.at) { let g = self.geo(); self.sheets[s].fresh(&g); self.sheets[s].scroll(by, &g); }
        self.paint();
        self.slide.moving()
    }
}
/// Extensions for "Open with"
pub fn endings() -> impl Iterator<Item = &'static str> { code::LANGS.iter().flat_map(|l| l.ends.split_ascii_whitespace()).filter(|e| !e.contains('.') && e.chars().all(|c| !c.is_uppercase())) }
pub fn start(p: &Path) { sys::ourselves(&format!("--edit \"{}\"", p.display())); }
#[cfg(test)]
mod tests;
