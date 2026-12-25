//! The newer parts of Windows are made of XAML. Windows has an interface for tools that look at XAML and change it while it runs. This is what is used here: it tells about each element, and takes new values for it.
#![allow(non_snake_case)]
use crate::{LOOK, log, rules::{self, Rule, Value}};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, panic::{AssertUnwindSafe, catch_unwind}, rc::Rc, sync::Mutex};
use windows::{
    Win32::{Foundation::*, System::{Com::CoTaskMemFree, LibraryLoader::*, Ole::{IObjectWithSite, IObjectWithSite_Impl}, WinRT::RoGetActivationFactory}, UI::WindowsAndMessaging::*},
    core::{BOOL, BSTR, GUID, HRESULT, HSTRING, IInspectable, IUnknown, Interface, Ref, implement, interface, s, w},
};

pub type Handle = u64;
#[repr(C)] pub struct Relation { parent: Handle, child: Handle, index: u32 }
#[repr(C)] pub struct Source { file: *mut u16, line: u32, column: u32, at: u32, hash: *mut u16 }
#[repr(C)] pub struct Element { handle: Handle, from: Source, kind: *const u16, name: *const u16, children: u32 }
#[repr(C)] pub struct ChainSource { handle: Handle, target: *mut u16, name: *mut u16, source: i32, from: Source }
#[repr(C)] pub struct ChainValue { index: u32, kind: *mut u16, declaring: *mut u16, value_kind: *mut u16, item: *mut u16, value: *mut u16, overridden: BOOL, bits: i64, property: *mut u16, chain: u32 }
const _: () = assert!(size_of::<Element>() == 64 && size_of::<ChainValue>() == 80 && size_of::<ChainSource>() == 64);

#[interface("AA7A8931-80E4-4FEC-8F3B-553F87B4966E")]
pub unsafe trait IVisualTreeServiceCallback: IUnknown { fn OnVisualTreeChange(&self, r: Relation, e: Element, how: i32) -> HRESULT; }
#[interface("BAD9EB88-AE77-4397-B948-5FA2DB0A19EA")]
pub unsafe trait IVisualTreeServiceCallback2: IVisualTreeServiceCallback { fn OnElementStateChanged(&self, e: Handle, state: i32, context: *const u16) -> HRESULT; }
#[interface("A593B11A-D17F-48BB-8F66-83910731C8A5")]
pub unsafe trait IVisualTreeService: IUnknown {
    fn AdviseVisualTreeChange(&self, c: *mut c_void) -> HRESULT;
    fn UnadviseVisualTreeChange(&self, c: *mut c_void) -> HRESULT;
    fn GetEnums(&self, n: *mut u32, l: *mut *mut c_void) -> HRESULT;
    fn CreateInstance(&self, kind: *const u16, value: *const u16, out: *mut Handle) -> HRESULT;
    fn GetPropertyValuesChain(&self, h: Handle, ns: *mut u32, s: *mut *mut ChainSource, nv: *mut u32, v: *mut *mut ChainValue) -> HRESULT;
    fn SetProperty(&self, h: Handle, value: Handle, index: u32) -> HRESULT;
    fn ClearProperty(&self, h: Handle, index: u32) -> HRESULT;
    fn GetCollectionCount(&self, h: Handle, n: *mut u32) -> HRESULT;
    fn GetCollectionElements(&self, h: Handle, from: u32, n: *mut u32, l: *mut *mut c_void) -> HRESULT;
    fn AddChild(&self, h: Handle, child: Handle, at: u32) -> HRESULT;
    fn RemoveChild(&self, h: Handle, at: u32) -> HRESULT;
    fn ClearChildren(&self, h: Handle) -> HRESULT;
}
#[interface("130F5136-EC43-4F61-89C7-9801A36D2E95")]
pub unsafe trait IVisualTreeService2: IVisualTreeService {
    fn GetPropertyIndex(&self, h: Handle, name: *const u16, index: *mut u32) -> HRESULT;
    fn GetProperty(&self, h: Handle, index: u32, out: *mut Handle) -> HRESULT;
    fn ReplaceResource(&self, d: Handle, key: Handle, new: Handle) -> HRESULT;
    fn RenderTargetBitmap(&self, h: Handle, o: i32, w: u32, hh: u32, out: *mut *mut c_void) -> HRESULT;
}
#[interface("18C9E2B6-3F43-4116-9F2B-FF935D7770D2")]
pub unsafe trait IXamlDiagnostics: IUnknown {
    fn GetDispatcher(&self, out: *mut *mut c_void) -> HRESULT;
    fn GetUiLayer(&self, out: *mut *mut c_void) -> HRESULT;
    fn GetApplication(&self, out: *mut *mut c_void) -> HRESULT;
    fn GetIInspectableFromHandle(&self, h: Handle, out: *mut *mut c_void) -> HRESULT;
    fn GetHandleFromIInspectable(&self, i: *mut c_void, out: *mut Handle) -> HRESULT;
    fn HitTest(&self, r: RECT, n: *mut u32, l: *mut *mut Handle) -> HRESULT;
    fn RegisterInstance(&self, i: *mut c_void, out: *mut Handle) -> HRESULT;
    fn GetInitializationData(&self, out: *mut *mut u16) -> HRESULT;
}

/// The connection to the XAML of this process. Kept for good: there is only one.
pub struct Tree { service: IVisualTreeService2, diag: IXamlDiagnostics, watcher: IVisualTreeServiceCallback, /** XAML of its own that Explorer brings along, instead of the one in Windows. */ new: bool, listening: bool }
// The interface is made to be called from every thread
unsafe impl Send for Tree {}
unsafe impl Sync for Tree {}
static TREE: Mutex<Option<Tree>> = Mutex::new(None);
static THREADS: Mutex<Vec<isize>> = Mutex::new(vec![]);

struct Node { /** Registered calls for changes: object, property, number. */ ears: Vec<(IDependencyObject2, IUnknown, i64)>, kind: Rc<str>, name: Rc<str>, parent: Handle, /** What has been changed: which rule and property, its number, and the old value if it was set on the element itself. */ done: Vec<(usize, usize, u32, Option<IInspectable>)> }
thread_local! {
    static NODES: RefCell<HashMap<Handle, Node>> = RefCell::default();
    static WINDOW: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

fn text(p: *const u16) -> String { if p.is_null() { String::new() } else { unsafe { windows::core::PCWSTR(p).to_string().unwrap_or_default() } } }
fn explorer() -> bool { crate::host() == "explorer.exe" }
fn rules() -> &'static [Rule] { if explorer() { &rules::EXPLORER } else { &rules::PANELS } }

/// The service, without keeping the lock: every call into XAML can call back.
fn tools() -> Option<(IVisualTreeService2, IXamlDiagnostics, bool)> { TREE.lock().ok()?.as_ref().map(|t| (t.service.clone(), t.diag.clone(), t.new)) }

#[implement(IVisualTreeServiceCallback2, IVisualTreeServiceCallback)]
struct Watcher;
impl IVisualTreeServiceCallback_Impl for Watcher_Impl {
    unsafe fn OnVisualTreeChange(&self, r: Relation, e: Element, how: i32) -> HRESULT {
        let _ = catch_unwind(AssertUnwindSafe(|| if how == 0 { added(&r, &e) } else { let _ = NODES.try_with(|n| n.try_borrow_mut().map(|mut n| n.remove(&e.handle))); }));
        HRESULT(0)
    }
}
impl IVisualTreeServiceCallback2_Impl for Watcher_Impl { unsafe fn OnElementStateChanged(&self, _: Handle, _: i32, _: *const u16) -> HRESULT { HRESULT(0) } }

fn added(r: &Relation, e: &Element) {
    if WINDOW.get() == 0 { door(); }
    let n = Node { ears: vec![], kind: text(e.kind).into(), name: text(e.name).into(), parent: r.parent, done: vec![] };
    if LOOK.read().is_ok_and(|l| l.log) { log(&format!("+ {:x} in {:x} {}#{}", e.handle, r.parent, n.kind, n.name)); }
    let lone = NODES.with_borrow_mut(|l| { let lone = r.parent != 0 && !l.contains_key(&r.parent); match l.get_mut(&e.handle) { Some(old) => old.parent = r.parent, None => { l.insert(e.handle, n); } } lone });
    dress(e.handle);
    // Parents can come after their children. Then these are looked at once more
    if !lone { for c in NODES.with_borrow(|l| if e.children > 0 { l.iter().filter(|c| c.1.parent == e.handle).map(|c| *c.0).collect() } else { vec![] }) { dress(c); } }
}

fn fits(l: &HashMap<Handle, Node>, h: Handle, r: &Rule) -> bool {
    let mut at = h;
    r.path.iter().all(|p| match l.get(&at) { Some(n) => { at = n.parent; p.fits(&n.kind, &n.name) } None => false })
}
/// Sets everything that the rules say about one element.
fn dress(h: Handle) {
    let Some((service, diag, new)) = tools() else { return };
    let Ok(look) = LOOK.read().map(|l| l.clone()) else { return };
    if !look.on { return; }
    let all: Vec<(usize, usize)> = NODES.with_borrow(|l| rules().iter().enumerate().filter(|(_, r)| fits(l, h, r)).flat_map(|(n, r)| (0..r.set.len()).map(move |s| (n, s))).collect());
    let all: Vec<(usize, usize)> = all.into_iter().filter(|(n, s)| NODES.with_borrow(|l| l.get(&h).is_some_and(|x| !x.done.iter().any(|d| (d.0, d.1) == (*n, *s))))).collect();
    if all.is_empty() { return; }
    let has = unsafe { chain(&service, h) };
    for (n, s) in all {
        let (property, value) = &rules()[n].set[s];
        unsafe {
            let Some(&(_, index, from)) = has.iter().find(|p| p.0 == *property) else { log(&format!("no property {property} among {}", has.len())); continue };
            let (mut old, was) = (0, from);
            // 1 to 3 and 9: from the type or a style, and there again as soon as ours is gone
            let old = (!matches!(from, 0..=3 | 9) && service.GetProperty(h, index, &mut old).is_ok() && old != 0).then(|| { let mut o = std::ptr::null_mut(); diag.GetIInspectableFromHandle(old, &mut o).is_ok().then(|| IInspectable::from_raw_borrowed(&o).cloned().inspect(|_| drop(IInspectable::from_raw(o)))).flatten() }).flatten();
            let Some(v) = make(&service, &diag, new, &look.value(property, value)) else { log(&format!("no value {property} = {value}")); continue };
            let r = service.SetProperty(h, v, index);
            let kept = old.is_some();
            log(&format!("= {property} of {:x}, from {was}, kept {kept}: {r:?}", h));
            if r.is_err() { continue; }
            NODES.with_borrow_mut(|l| if let Some(x) = l.get_mut(&h) { x.done.push((n, s, index, old)); });
            if property == "Background" && !new { listen_to(&diag, h); }
        }
    }
}
#[interface("F23D6B5D-8330-47A6-A046-25F509B25232")]
unsafe trait IPanelStatics: IUnknown { fn GetIids(&self) -> HRESULT; fn GetRuntimeClassName(&self) -> HRESULT; fn GetTrustLevel(&self) -> HRESULT; fn BackgroundProperty(&self, out: *mut *mut c_void) -> HRESULT; }
#[interface("B81D1639-E911-4FD7-A4C4-B9C7F008B7FC")]
unsafe trait IBorderStatics: IUnknown { fn GetIids(&self) -> HRESULT; fn GetRuntimeClassName(&self) -> HRESULT; fn GetTrustLevel(&self) -> HRESULT; fn BorderBrushProperty(&self, out: *mut *mut c_void) -> HRESULT; fn BorderThicknessProperty(&self, out: *mut *mut c_void) -> HRESULT; fn BackgroundProperty(&self, out: *mut *mut c_void) -> HRESULT; }
#[interface("29FED85D-3D22-43A1-ADD0-17027C08B212")]
unsafe trait IDependencyObject2: IUnknown { fn GetIids(&self) -> HRESULT; fn GetRuntimeClassName(&self) -> HRESULT; fn GetTrustLevel(&self) -> HRESULT; fn RegisterPropertyChangedCallback(&self, p: *mut c_void, f: *mut c_void, out: *mut i64) -> HRESULT; fn UnregisterPropertyChangedCallback(&self, p: *mut c_void, n: i64) -> HRESULT; }
#[interface("45883D16-27BF-4BC1-AC26-94C1601F3A49")]
unsafe trait IPropertyChanged: IUnknown { fn Invoke(&self, o: *mut c_void, p: *mut c_void) -> HRESULT; }
#[implement(IPropertyChanged)]
struct Ear(Handle);
thread_local!(static SETTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
impl IPropertyChanged_Impl for Ear_Impl { unsafe fn Invoke(&self, _: *mut c_void, _: *mut c_void) -> HRESULT { let _ = catch_unwind(AssertUnwindSafe(|| repeat(self.0))); HRESULT(0) } }

/// Quick settings and notifications give themselves a new ground each time they open. So this hears about it, and ours is put back at once.
unsafe fn listen_to(diag: &IXamlDiagnostics, h: Handle) {
    unsafe {
        let Some(kind) = NODES.with_borrow(|l| l.get(&h).filter(|n| n.ears.is_empty()).map(|n| n.kind.clone())) else { return };
        let mut p = std::ptr::null_mut();
        let class = |n: &str| HSTRING::from(format!("Windows.UI.Xaml.Controls.{n}"));
        let ok = match kind.rsplit('.').next() {
            Some("Grid" | "StackPanel") => RoGetActivationFactory::<IPanelStatics>(&class("Panel")).is_ok_and(|f| f.BackgroundProperty(&mut p).is_ok()),
            Some("Border") => RoGetActivationFactory::<IBorderStatics>(&class("Border")).is_ok_and(|f| f.BackgroundProperty(&mut p).is_ok()),
            _ => false,
        };
        if !ok || p.is_null() { return; }
        let p = IUnknown::from_raw(p);
        let mut o = std::ptr::null_mut();
        if diag.GetIInspectableFromHandle(h, &mut o).is_err() || o.is_null() { return; }
        let Ok(o) = IInspectable::from_raw(o).cast::<IDependencyObject2>() else { return };
        let (ear, mut n): (IPropertyChanged, i64) = (Ear(h).into(), 0);
        if o.RegisterPropertyChangedCallback(p.as_raw(), ear.as_raw(), &mut n).is_ok() { NODES.with_borrow_mut(|l| if let Some(x) = l.get_mut(&h) { x.ears.push((o, p, n)); }); }
    }
}
fn repeat(h: Handle) {
    if SETTING.replace(true) { return; }
    if let (Some((service, diag, new)), Ok(look)) = (tools(), LOOK.read().map(|l| l.clone())) && look.on {
        let l: Vec<(usize, usize, u32)> = NODES.with_borrow(|l| l.get(&h).map(|n| n.done.iter().filter(|d| rules()[d.0].set[d.1].0 == "Background").map(|d| (d.0, d.1, d.2)).collect()).unwrap_or_default());
        for (n, s, index) in l {
            let (property, value) = &rules()[n].set[s];
            unsafe {
                // What it has just got is what it has to have again later
                let (mut old, mut o) = (0, std::ptr::null_mut());
                if service.GetProperty(h, index, &mut old).is_ok() && old != 0 && diag.GetIInspectableFromHandle(old, &mut o).is_ok() && !o.is_null() { let o = IInspectable::from_raw(o); NODES.with_borrow_mut(|l| if let Some(d) = l.get_mut(&h).and_then(|x| x.done.iter_mut().find(|d| (d.0, d.1) == (n, s))) { d.3 = Some(o); }); }
                if let Some(v) = make(&service, &diag, new, &look.value(property, value)) { let r = service.SetProperty(h, v, index); log(&format!("again {property} of {h:x}: {r:?}")); }
            }
        }
    }
    SETTING.set(false);
}
/// The properties of an element: name, number, and where the value comes from.
unsafe fn chain(s: &IVisualTreeService2, h: Handle) -> Vec<(String, u32, i32)> {
    unsafe {
        let (mut ns, mut nv, mut ls, mut lv) = (0, 0, std::ptr::null_mut::<ChainSource>(), std::ptr::null_mut::<ChainValue>());
        let r = s.GetPropertyValuesChain(h, &mut ns, &mut ls, &mut nv, &mut lv);
        if r.is_err() { log(&format!("no properties: {r:?}")); return vec![]; }
        let (a, b) = (if ls.is_null() { &[][..] } else { std::slice::from_raw_parts(ls, ns as usize) }, if lv.is_null() { &[][..] } else { std::slice::from_raw_parts(lv, nv as usize) });
        let mut l: Vec<(String, u32, i32)> = vec![];
        for v in b {
            // The one that counts, and where it comes from
            let from = if v.overridden.as_bool() { 0 } else { a.get(v.chain as usize).map_or(0, |s| s.source) };
            match l.iter_mut().find(|p| p.1 == v.index) { Some(p) => p.2 = p.2.max(from), None => l.push((text(v.property), v.index, from)) }
            for p in [v.kind, v.declaring, v.value_kind, v.item, v.value, v.property] { drop(BSTR::from_raw(p)); }
        }
        for v in a { for p in [v.target, v.name, v.from.file, v.from.hash] { drop(BSTR::from_raw(p)); } }
        CoTaskMemFree(Some(lv as _));
        CoTaskMemFree(Some(ls as _));
        l
    }
}

#[interface("9891C6BD-534F-4955-B85A-8A8DC0DCA602")]
unsafe trait IXamlReaderStatics: IUnknown { fn GetIids(&self) -> HRESULT; fn GetRuntimeClassName(&self) -> HRESULT; fn GetTrustLevel(&self) -> HRESULT; fn Load(&self, xaml: *mut c_void, out: *mut *mut c_void) -> HRESULT; }
#[interface("82A4CD9E-435E-5AEB-8C4F-300CECE45CAE")]
unsafe trait INewXamlReaderStatics: IUnknown { fn GetIids(&self) -> HRESULT; fn GetRuntimeClassName(&self) -> HRESULT; fn GetTrustLevel(&self) -> HRESULT; fn Load(&self, xaml: *mut c_void, out: *mut *mut c_void) -> HRESULT; }

unsafe fn make(s: &IVisualTreeService2, diag: &IXamlDiagnostics, new: bool, v: &Value) -> Option<Handle> {
    unsafe {
        let mut h = 0;
        let x = match v {
            Value::Xaml(x) => HSTRING::from(x),
            Value::Made(k, v) => { let k = format!("{}.UI.Xaml.{k}", if new { "Microsoft" } else { "Windows" }); return s.CreateInstance(BSTR::from(k).as_ptr(), BSTR::from(v).as_ptr(), &mut h).is_ok().then_some(h); }
            Value::Plain(k, v) => return s.CreateInstance(BSTR::from(*k).as_ptr(), BSTR::from(v).as_ptr(), &mut h).is_ok().then_some(h),
        };
        let mut o = std::ptr::null_mut();
        let x = std::mem::transmute_copy::<HSTRING, *mut c_void>(&x);
        let r = if new {
            // The one that belongs to the library we are connected to: Explorer has two of the same name
            let lib = new_library()?;
            let get = GetProcAddress(lib, s!("DllGetActivationFactory"))?;
            let get: extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT = std::mem::transmute(get);
            let mut f = std::ptr::null_mut();
            let name = HSTRING::from("Microsoft.UI.Xaml.Markup.XamlReader");
            get(std::mem::transmute_copy(&name), &mut f).ok().ok()?;
            IUnknown::from_raw(f).cast::<INewXamlReaderStatics>().ok()?.Load(x, &mut o)
        } else { RoGetActivationFactory::<IXamlReaderStatics>(&HSTRING::from("Windows.UI.Xaml.Markup.XamlReader")).ok()?.Load(x, &mut o) };
        if r.is_err() || o.is_null() { log(&format!("xaml: {r:?}")); return None; }
        let o = IInspectable::from_raw(o);
        diag.RegisterInstance(o.as_raw(), &mut h).is_ok().then_some(h)
    }
}
unsafe fn new_library() -> Option<HMODULE> {
    unsafe {
        let udk = GetModuleHandleW(w!("Microsoft.Internal.FrameworkUdk.dll")).ok()?;
        let mut b = [0u16; 512];
        let n = GetModuleFileNameW(Some(udk), &mut b) as usize;
        let p = String::from_utf16_lossy(&b[..n]);
        GetModuleHandleW(&HSTRING::from(format!("{}\\Microsoft.UI.Xaml.dll", p.rsplit_once('\\')?.0))).ok()
    }
}

/// Every thread with XAML gets a small window, so that others can ask it for something: elements may only be touched by their own thread.
fn door() {
    extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_APP + 1 || m == WM_APP + 2 { let _ = catch_unwind(|| { undress(); if m == WM_APP + 1 { let l: Vec<Handle> = NODES.with_borrow(|l| l.keys().copied().collect()); for h in l { dress(h); } } else { NODES.with_borrow_mut(|l| l.clear()); } }); return LRESULT(1); }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    WINDOW.set(-1);
    unsafe {
        let me = crate::me();
        let c = WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: me.into(), lpszClassName: w!("AntiBloat.Look"), ..Default::default() };
        RegisterClassW(&c);
        if let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("AntiBloat.Look"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None) { log(&format!("window on {:?}", std::thread::current().id())); WINDOW.set(h.0 as isize); if let Ok(mut l) = THREADS.lock() { l.push(h.0 as isize); } }
    }
}
/// Takes everything back on this thread.
fn undress() {
    let Some((service, diag, _)) = tools() else { return };
    for (o, p, n) in NODES.with_borrow_mut(|l| l.values_mut().flat_map(|n| std::mem::take(&mut n.ears)).collect::<Vec<_>>()) { unsafe { let _ = o.UnregisterPropertyChangedCallback(p.as_raw(), n); } }
    let l: Vec<(Handle, u32, Option<IInspectable>)> = NODES.with_borrow_mut(|l| l.iter_mut().flat_map(|(h, n)| { let h = *h; n.done.drain(..).map(move |d| (h, d.2, d.3)).collect::<Vec<_>>() }).collect());
    log(&format!("back on {:?}: {}", std::thread::current().id(), l.len()));
    for (h, index, old) in l { unsafe { let mut v = 0; let r = match old { Some(o) => if diag.RegisterInstance(o.as_raw(), &mut v).is_ok() { service.SetProperty(h, v, index) } else { E_FAIL }, None => service.ClearProperty(h, index) }; if r.is_err() { log(&format!("not back: {r:?}")); } } }
}
fn all_threads(m: u32) {
    let l: Vec<isize> = THREADS.lock().map(|mut l| { l.retain(|h| unsafe { IsWindow(Some(HWND(*h as _))).as_bool() }); l.clone() }).unwrap_or_default();
    for h in l { unsafe { let _ = SendMessageTimeoutW(HWND(h as _), m, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1500, None); } }
}

/// The colours have changed.
pub fn again() { all_threads(WM_APP + 1); }
pub fn off() {
    all_threads(WM_APP + 2);
    let t = TREE.lock().ok().and_then(|mut t| t.as_mut().filter(|t| t.listening).map(|t| { t.listening = false; (t.service.clone(), t.watcher.clone()) }));
    log(&format!("off, {} threads", THREADS.lock().map_or(0, |l| l.len())));
    if let Some((s, w)) = t { unsafe { let _ = s.UnadviseVisualTreeChange(w.as_raw()); } }
}
/// Begins to listen. Windows tells about all elements that are there first. `false`: not connected yet.
pub fn listen() -> bool {
    let Some((s, w)) = TREE.lock().ok().and_then(|mut t| t.as_mut().map(|t| { let was = std::mem::replace(&mut t.listening, true); (t.service.clone(), (!was).then(|| t.watcher.clone())) })) else { return false };
    if let Some(w) = w { let r = unsafe { s.AdviseVisualTreeChange(w.as_raw()) }; log(&format!("listening: {r:?}")); }
    true
}

/// Connects to the XAML that Explorer brings along.
pub fn connect() {
    if TREE.lock().is_ok_and(|t| t.is_some()) { listen(); return; }
    unsafe {
        let Ok(udk) = GetModuleHandleW(w!("Microsoft.Internal.FrameworkUdk.dll")) else { return };
        let Some(f) = GetProcAddress(udk, s!("InitializeXamlDiagnosticsEx")) else { return log("no diagnostics in this version") };
        let f: extern "system" fn(*const u16, u32, *const u16, *const u16, GUID, *const u16) -> HRESULT = std::mem::transmute(f);
        let me = HSTRING::from(crate::path());
        // Every tool needs a name of its own. The first free one is taken
        for n in 1..200 {
            let r = f(HSTRING::from(format!("WinUIVisualDiagConnection{n}")).as_ptr(), std::process::id(), w!("").as_ptr(), me.as_ptr(), crate::CLASS, w!("").as_ptr());
            if r != ERROR_NOT_FOUND.to_hresult() { return log(&format!("connected as {n}: {r:?}")); }
        }
    }
}

/// What Windows makes in the process as its end of the connection.
#[implement(IObjectWithSite)]
pub struct End;
impl IObjectWithSite_Impl for End_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> windows::core::Result<()> {
        let Some(site) = site.as_ref() else { return Ok(()) };
        let (diag, service) = (site.cast::<IXamlDiagnostics>()?, site.cast::<IVisualTreeService2>()?);
        let mut data = std::ptr::null_mut();
        let told = unsafe { if diag.GetInitializationData(&mut data).is_ok() { String::try_from(&BSTR::from_raw(data)).unwrap_or_default() } else { String::new() } };
        if let Ok(mut t) = TREE.lock() { *t = Some(Tree { service, diag, watcher: Watcher.into(), new: explorer(), listening: false }); }
        // On another thread: this one has to go on before Windows can tell anything
        std::thread::spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            match told.split_once(';').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) { Some((owner, news)) => crate::begin(owner, news), None => { listen(); } }
        });
        Ok(())
    }
    fn GetSite(&self, _: *const GUID, _: *mut *mut c_void) -> windows::core::Result<()> { Err(E_NOTIMPL.into()) }
}
