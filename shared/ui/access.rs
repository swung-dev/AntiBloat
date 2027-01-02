//! What Narrator and other programs for people who cannot see the screen are told about our windows (UI Automation).
//! The windows draw themselves and have no controls that Windows knows. But they draw everything as a whole when their size is told again, so that is done once while somebody asks, and noted: every text with its place, and every switch. Something can be pressed where the pointer would become a hand. Nobody asks: nothing is noted, and the library is not even loaded.
use super::{draw::{self, Rect, rect}, win};
use std::{cell::{Cell, RefCell}, collections::HashMap, sync::Arc, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::{ClientToScreen, ScreenToClient}, System::{Com::SAFEARRAY, Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::{VARIANT, VT_I4}}, UI::{Accessibility::*, WindowsAndMessaging::*}},
    core::{Error, IUnknown, IUnknownImpl, Interface, Result, implement},
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Text, Button, Switch(bool) }
#[derive(Clone, PartialEq, Debug)]
struct Part { name: String, /** At 100 % */ at: Rect, kind: Kind, /** Only a sign, without a word beside it */ sign: bool }

/// Signs that stand alone on a button
const SIGNS: &[(&str, &str)] = &[
    ("\u{E8BB}", "Close"), ("\u{E711}", "Close"), ("\u{E921}", "Minimise"), ("\u{E922}", "Maximise"), ("\u{E923}", "Restore"), ("\u{E721}", "Search"), ("\u{E713}", "Settings"), ("\u{E710}", "Add"), ("\u{E738}", "Less"), ("\u{E74D}", "Delete"), ("\u{E72B}", "Back"), ("\u{E72A}", "Forward"), ("\u{E72C}", "Refresh"), ("\u{E712}", "More"), ("\u{E700}", "Menu"),
    ("\u{E8A7}", "Use the window of Windows"), ("\u{E70E}", "Up"), ("\u{E70D}", "Down"), ("\u{E76B}", "Left"), ("\u{E76C}", "Right"), ("\u{E73E}", "Chosen"), ("\u{E718}", "Pin"), ("\u{E77A}", "Unpin"), ("\u{E7A7}", "Undo"), ("\u{E7A6}", "Redo"), ("\u{E8C6}", "Cut"), ("\u{E8C8}", "Copy"), ("\u{E77F}", "Paste"), ("\u{E8B7}", "Show in its folder"), ("\u{E722}", "Screenshot"), ("\u{E7E8}", "Power"), ("\u{E72E}", "Lock"),
    ("\u{E768}", "Play"), ("\u{F5B0}", "Play"), ("\u{E769}", "Pause"), ("\u{F8AE}", "Pause"), ("\u{F8AC}", "Previous"), ("\u{F8AD}", "Next"), ("\u{E74F}", "Muted"), ("\u{E995}", "Volume"), ("\u{E740}", "Full screen"), ("\u{E74E}", "Save"), ("\u{E70F}", "Edit"), ("\u{E946}", "Details"), ("\u{E71F}", "Zoom out"), ("\u{E8A3}", "Zoom in"), ("\u{E9A6}", "Fit to the window"), ("\u{E799}", "Actual size"), ("\u{E7AD}", "Rotate"), ("\u{E8AB}", "Mirror"), ("\u{E8CB}", "Sort"), ("\u{E8FD}", "View"), ("\u{F0E2}", "View"), ("\u{E8B9}", "Small pictures"), ("\u{E8EE}", "Repeat"), ("\u{E73F}", "Leave full screen"), ("\u{EC0A}", "Efficiency mode"), ("\u{E71A}", "Stop"), ("\u{E7BA}", "Warning"),
];
/// `texts`: place, whether it is a sign, and the text. `switches`: place and whether it is on. `press`: whether something can be pressed there.
fn parts(texts: &[(Rect, bool, String)], switches: &[(Rect, bool)], press: impl Fn((f32, f32)) -> bool) -> Vec<Part> {
    let mid = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let mut l: Vec<Part> = vec![];
    for (at, sign, s) in texts {
        let hot = press(mid(at));
        let name = if *sign {
            // A sign beside a word says the same as the word
            let beside = texts.iter().any(|t| !t.1 && t.0.x >= at.x && t.0.x - at.right() < 26.0 && (mid(&t.0).1 - mid(at).1).abs() < 12.0);
            match SIGNS.iter().find(|x| x.0 == s) { Some(x) if hot && !beside => x.1, _ => continue }
        } else { s.trim() };
        l.push(Part { name: name.into(), at: *at, kind: if hot { Kind::Button } else { Kind::Text }, sign: *sign });
    }
    for (at, on) in switches {
        // The name of a box to tick stands close behind it, that of a switch before it. Of several lines the first is the title.
        let row: Vec<&(Rect, bool, String)> = texts.iter().filter(|t| !t.1 && (mid(&t.0).1 - mid(at).1).abs() < 28.0).collect();
        let near = row.iter().filter(|t| (-2.0..30.0).contains(&(t.0.x - at.right()))).min_by(|a, b| a.0.x.total_cmp(&b.0.x)).or_else(|| row.iter().filter(|t| t.0.right() <= at.x + 2.0).max_by(|a, b| a.0.right().total_cmp(&b.0.right())));
        let name = near.and_then(|n| row.iter().filter(|t| (t.0.x - n.0.x).abs() < 4.0).min_by(|a, b| a.0.y.total_cmp(&b.0.y))).map_or("Switch", |t| t.2.as_str());
        l.push(Part { name: name.trim().into(), at: *at, kind: Kind::Switch(*on), sign: false });
    }
    // From top to bottom only where something was drawn out of order: switches come after their row
    let row = |p: &Part| (p.at.y / 8.0) as i32;
    if !switches.is_empty() { let split = l.len() - switches.len(); for s in l.split_off(split) { let n = l.iter().rposition(|p| p.name == s.name || row(p) == row(&s)).map_or(l.len(), |n| n + 1); l.insert(n, s); } }
    l
}

type Seen = Arc<Vec<Part>>;
thread_local! {
    static SEEN: RefCell<HashMap<isize, (Instant, Seen)>> = RefCell::default();
    static ASKED: Cell<bool> = const { Cell::new(false) };
}
/// Lets the window draw itself once and keeps what it says for a moment, because whoever asks goes through it one by one
fn look(h: HWND) -> Seen {
    let key = h.0 as isize;
    if let Some(l) = SEEN.with_borrow(|s| s.get(&key).filter(|s| s.0.elapsed() < Duration::from_millis(400)).map(|s| s.1.clone())) { return l; }
    let (texts, switches) = draw::heard(|| unsafe {
        let mut r = RECT::default();
        if IsIconic(h).as_bool() || GetClientRect(h, &mut r).is_err() { return; }
        SendMessageW(h, WM_SIZE, Some(WPARAM(if IsZoomed(h).as_bool() { SIZE_MAXIMIZED } else { SIZE_RESTORED } as usize)), Some(place(r.right, r.bottom)));
    });
    let (view, k) = (win::find(h), win::scale(h));
    let hand = |(x, y): (f32, f32)| view.as_ref().and_then(|v| v.try_borrow().ok().map(|v| v.cursor(place((x * k) as i32, (y * k) as i32)) == IDC_HAND)).unwrap_or(false);
    let l: Seen = Arc::new(parts(&texts, &switches, hand));
    SEEN.with_borrow_mut(|s| s.insert(key, (Instant::now(), l.clone())));
    l
}
/// Name and place of the sign that can be pressed here, if it has no word beside it
pub fn sign_at(h: HWND, l: LPARAM) -> Option<(String, Rect)> {
    if win::find(h)?.try_borrow().ok()?.cursor(l) != IDC_HAND { return None; }
    let at = win::spot(l, win::scale(h));
    look(h).iter().find(|p| p.sign && rect(p.at.x - 9.0, p.at.y - 9.0, p.at.w + 18.0, p.at.h + 18.0).has(at)).map(|p| (p.name.clone(), p.at))
}
fn place(x: i32, y: i32) -> LPARAM { LPARAM((x as u16 as isize) | (y as u16 as isize) << 16) }

/// The window itself, or one of its parts
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, IToggleProvider)]
struct Node { h: isize, part: Option<(Seen, usize)> }
/// Nothing, which is no error
fn none<T>() -> Result<T> { Err(Error::empty()) }
impl Node {
    fn hwnd(&self) -> HWND { HWND(self.h as _) }
    fn part(&self) -> Option<&Part> { self.part.as_ref().and_then(|(l, n)| l.get(*n)) }
    fn other(&self, l: &Seen, n: usize) -> Result<IRawElementProviderFragment> { if n < l.len() { Ok(Node { h: self.h, part: Some((l.clone(), n)) }.into()) } else { none() } }
    /// As a press with the mouse
    fn press(&self) {
        let Some(p) = self.part() else { return };
        let k = win::scale(self.hwnd());
        let l = place(((p.at.x + p.at.w / 2.0) * k) as i32, ((p.at.y + p.at.h / 2.0) * k) as i32).0;
        for (m, w) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] { win::post(self.hwnd(), m, w, l); }
        SEEN.with_borrow_mut(|s| s.remove(&self.h));
    }
}
impl IRawElementProviderSimple_Impl for Node_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        match self.part().map(|p| p.kind) { Some(Kind::Button) if id == UIA_InvokePatternId => self.to_interface::<IInvokeProvider>().cast(), Some(Kind::Switch(_)) if id == UIA_TogglePatternId => self.to_interface::<IToggleProvider>().cast(), _ => none() }
    }
    #[allow(non_upper_case_globals)]
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let Some(p) = self.part() else { return Ok(VARIANT::default()) };
        Ok(match id {
            UIA_NamePropertyId => VARIANT::from(p.name.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(match p.kind { Kind::Text => UIA_TextControlTypeId, Kind::Button | Kind::Switch(_) => UIA_ButtonControlTypeId }.0),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId | UIA_IsEnabledPropertyId => VARIANT::from(true),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { if self.part.is_some() { none() } else { unsafe { UiaHostProviderFromHwnd(self.hwnd()) } } }
}
impl IRawElementProviderFragment_Impl for Node_Impl {
    #[allow(non_upper_case_globals)]
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match (&self.part, to) {
            (None, NavigateDirection_FirstChild) => self.other(&look(self.hwnd()), 0),
            (None, NavigateDirection_LastChild) => { let l = look(self.hwnd()); self.other(&l, l.len().wrapping_sub(1)) }
            (Some(_), NavigateDirection_Parent) => Ok(Node { h: self.h, part: None }.into()),
            (Some((l, n)), NavigateDirection_NextSibling) => self.other(l, n + 1),
            (Some((l, n)), NavigateDirection_PreviousSibling) => self.other(l, n.wrapping_sub(1)),
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let Some(p) = self.part() else { return none() };
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        (&p.name, p.at.x as i32, p.at.y as i32).hash(&mut h);
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, 2);
            if a.is_null() { return Err(E_OUTOFMEMORY.into()); }
            for (n, v) in [UiaAppendRuntimeId as i32, h.finish() as i32].into_iter().enumerate() { SafeArrayPutElement(a, &(n as i32), &v as *const i32 as _)?; }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let Some(p) = self.part() else { return Ok(UiaRect::default()) };
        let (k, mut o) = (win::scale(self.hwnd()) as f64, POINT::default());
        unsafe { let _ = ClientToScreen(self.hwnd(), &mut o); }
        Ok(UiaRect { left: o.x as f64 + p.at.x as f64 * k, top: o.y as f64 + p.at.y as f64 * k, width: p.at.w as f64 * k, height: p.at.h as f64 * k })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { none() }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Node { h: self.h, part: None }.into()) }
}
impl IRawElementProviderFragmentRoot_Impl for Node_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let (l, k, mut p) = (look(self.hwnd()), win::scale(self.hwnd()), POINT { x: x as i32, y: y as i32 });
        unsafe { let _ = ScreenToClient(self.hwnd(), &mut p); }
        let at = (p.x as f32 / k, p.y as f32 / k);
        let near = |r: &Rect| rect(r.x - 6.0, r.y - 6.0, r.w + 12.0, r.h + 12.0).has(at);
        match (0..l.len()).filter(|n| near(&l[*n].at)).min_by(|a, b| (l[*a].at.w * l[*a].at.h).total_cmp(&(l[*b].at.w * l[*b].at.h))) { Some(n) => self.other(&l, n), None => Ok(self.to_interface()) }
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { none() }
}
impl IInvokeProvider_Impl for Node_Impl { fn Invoke(&self) -> Result<()> { self.press(); Ok(()) } }
impl IToggleProvider_Impl for Node_Impl {
    fn Toggle(&self) -> Result<()> { self.press(); Ok(()) }
    fn ToggleState(&self) -> Result<ToggleState> { Ok(if self.part().is_some_and(|p| p.kind == Kind::Switch(true)) { ToggleState_On } else { ToggleState_Off }) }
}

/// WM_GETOBJECT. `None`: somebody asks for something else.
pub fn answer(h: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if l.0 as i32 != UiaRootObjectId { return None; }
    ASKED.set(true);
    let n: IRawElementProviderSimple = Node { h: h.0 as isize, part: None }.into();
    Some(unsafe { UiaReturnRawElementProvider(h, w, l, &n) })
}
/// The window goes
pub fn gone(h: HWND) {
    if !ASKED.try_with(Cell::get).unwrap_or(false) { return; }
    SEEN.with_borrow_mut(|s| s.remove(&(h.0 as isize)));
    unsafe { UiaReturnRawElementProvider(h, WPARAM(0), LPARAM(0), None::<&IRawElementProviderSimple>); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{draw::*, kit::Kit, theme};
    #[test]
    fn a_switch_has_the_name_of_its_row() {
        let t = |x: f32, y: f32, w: f32, s: &str| (rect(x, y, w, 10.0), false, s.to_string());
        // A list at the side, two rows with a switch, and one with a box in front
        let l = [t(20.0, 14.0, 90.0, "Side"), t(300.0, 10.0, 60.0, "Title"), t(300.0, 28.0, 220.0, "What it does"), t(300.0, 70.0, 80.0, "Second"), t(330.0, 130.0, 80.0, "Box"), t(330.0, 146.0, 200.0, "About the box")];
        let names: Vec<String> = parts(&l, &[(rect(700.0, 12.0, 40.0, 22.0), true), (rect(700.0, 64.0, 40.0, 22.0), false), (rect(300.0, 132.0, 20.0, 20.0), true)], |_| false).into_iter().filter(|p| matches!(p.kind, Kind::Switch(_))).map(|p| p.name).collect();
        assert_eq!(names, ["Title", "Second", "Box"]);
    }
    struct Page { me: HWND, s: Surface, on: bool, hots: Vec<(Rect, u8)> }
    impl Page { fn paint(&mut self) {
        let (mut r, k) = (RECT::default(), win::scale(self.me));
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.s.size(r.right, r.bottom);
        let mut hots = vec![];
        self.s.draw(k, |c| {
            let kit = Kit::new(c, theme(), None);
            kit.say("Dark mode", rect(20.0, 20.0, 200.0, 20.0), medium(13.0), kit.t.strong);
            kit.say("Changes every window", rect(20.0, 40.0, 200.0, 18.0), text(12.0), kit.t.ash);
            kit.switch(300.0, 28.0, self.on, 1);
            kit.button("\u{E74D}", "Remove", "", 360.0, 90.0, true, 2);
            kit.sign("\u{E8BB}", rect(330.0, 0.0, 30.0, 24.0), 10.0, false, 3);
            hots = kit.hots.take();
        });
        self.hots = hots;
    } }
    impl win::View for Page {
        fn message(&mut self, m: u32, _: WPARAM, l: LPARAM) -> Option<LRESULT> { match m { WM_SIZE => self.paint(), WM_LBUTTONUP => { let at = win::spot(l, win::scale(self.me)); if self.hots.iter().any(|h| h.1 == 1 && h.0.has(at)) { self.on ^= true; self.paint(); } } _ => return None } win::DONE }
        fn cursor(&self, l: LPARAM) -> windows::core::PCWSTR { let at = win::spot(l, win::scale(self.me)); win::hand(self.hots.iter().any(|h| h.0.has(at))) }
    }
    /// Another thread asks through Windows, as Narrator does, and presses a switch
    #[test]
    fn a_window_tells_what_it_shows() {
        use windows::Win32::System::{Com::*, StationsAndDesktops::*, Threading::GetCurrentThreadId};
        crate::monkey::apart("access");
        let style = win::Style { class: "Hyper.AccessTest", title: "Test", style: WS_POPUP | WS_VISIBLE, ex: WINDOW_EX_STYLE(0), rect: RECT { left: 10, top: 10, right: 410, bottom: 210 }, owner: None };
        let (h, v) = win::open(Page { me: HWND::default(), s: Surface::default(), on: false, hots: vec![] }, style).unwrap();
        v.borrow_mut().me = h;
        let (key, desk) = (h.0 as isize, unsafe { GetThreadDesktop(GetCurrentThreadId()) }.unwrap().0 as isize);
        let asks = std::thread::spawn(move || unsafe {
            SetThreadDesktop(HDESK(desk as _)).unwrap();
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).unwrap();
            let all = || { let l = a.ElementFromHandle(HWND(key as _)).unwrap().FindAll(TreeScope_Children, &a.RawViewCondition().unwrap()).unwrap(); (0..l.Length().unwrap()).map(|n| l.GetElement(n).unwrap()).collect::<Vec<_>>() };
            let state = |e: &IUIAutomationElement| e.GetCurrentPattern(UIA_TogglePatternId).ok().and_then(|p| p.cast::<IUIAutomationTogglePattern>().ok()).map(|p| p.CurrentToggleState().unwrap() == ToggleState_On);
            let of = |l: &[IUIAutomationElement]| l.iter().map(|e| (String::from_utf16_lossy(&e.CurrentName().unwrap()), e.CurrentControlType().unwrap() == UIA_ButtonControlTypeId, state(e))).collect::<Vec<_>>();
            let first = all();
            let r = first[0].CurrentBoundingRectangle().unwrap();
            let was = of(&first);
            first.iter().find(|e| state(e).is_some()).unwrap().GetCurrentPattern(UIA_TogglePatternId).unwrap().cast::<IUIAutomationTogglePattern>().unwrap().Toggle().unwrap();
            std::thread::sleep(Duration::from_millis(500));
            (was, (r.left, r.top), of(&all()))
        });
        while !asks.is_finished() { crate::monkey::pump(5); }
        let (was, at, now) = asks.join().unwrap();
        let want = |on: bool| [("Dark mode", false, None), ("Dark mode", true, Some(on)), ("Changes every window", false, None), ("Remove", true, None), ("Close", true, None)].map(|w| (w.0.to_string(), w.1, w.2)).to_vec();
        assert_eq!((was, now), (want(false), want(true)));
        assert!(at.0 >= 10 && at.1 >= 10 && at.0 < 80 && at.1 < 80, "{at:?}");
        win::close(h);
    }
}
