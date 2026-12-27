//! Context menu of a call participant, opened and operated through UI Automation, so all of Discord's own entries are available.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { /** Separator */ Gap, Press, Tick(bool), /** Value and maximum */ Slide(f32, f32) }
#[derive(Clone, Debug, PartialEq)]
pub struct Line { /** Language independent, e.g. `user-context-mute` */ pub id: String, pub name: String, pub what: What, /** Red in Discord */ pub bad: bool, /** Disabled */ pub off: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Menu { pub window: isize, pub who: String, pub lines: Vec<Line> }
impl Line {
    /// Entries that open something in Discord's window
    pub fn shows(&self) -> bool { self.what == What::Press && !["copy", "disconnect", "ring"].iter().any(|w| self.id.contains(w)) }
}

pub(super) const MENU: i32 = 50009;
const GAP: i32 = 50038;
const SLIDER: i32 = 50015;
pub(super) struct Open { pub h: isize, pub who: String, it: IUIAutomationElement, pub lines: Vec<(Line, Node)> }
impl Open { pub fn told(&self) -> Menu { Menu { window: self.h, who: self.who.clone(), lines: self.lines.iter().map(|l| l.0.clone()).collect() } } }

/// Without submenus
pub(super) fn lines(m: &Node) -> Vec<(Line, Node)> {
    let mut l: Vec<(Line, Node)> = vec![];
    fn go(n: &Node, l: &mut Vec<(Line, Node)>) {
        if n.kind == GAP { if l.last().is_some_and(|x| x.0.what != What::Gap) { l.push((Line { id: String::new(), name: String::new(), what: What::Gap, bad: false, off: true }, bare(n))); } return; }
        if n.id.starts_with("user-context-") {
            if n.more { return; }
            let slider = n.find(&|k| k.kind == SLIDER);
            let Some(name) = n.texts().first().map(|t| t.to_string()).or_else(|| Some(n.name.trim().to_string()).filter(|s| !s.is_empty())) else { return };
            let what = match (slider.and_then(|s| s.range), n.on) { (Some((v, most)), _) if most > 0.0 => What::Slide(v, most), (_, Some(on)) => What::Tick(on), _ => What::Press };
            if slider.is_some() && !matches!(what, What::Slide(..)) { return; }
            return l.push((Line { id: n.id.clone(), name, what, bad: n.is("colorDanger"), off: n.off }, bare(slider.unwrap_or(n))));
        }
        for k in &n.kids { go(k, l); }
    }
    go(m, &mut l);
    while l.last().is_some_and(|x| x.0.what == What::Gap) { l.pop(); }
    l
}

impl Eyes {
    /// `row`: element of the participant. `layers`: containers for popups.
    pub(super) fn bring(&self, h: isize, who: &str, row: &Node, layers: &[Node]) -> Option<Open> {
        // On a nested element, because the event bubbles up
        let deep = row.find(&|n| n.is("username") || n.is("callAvatarMaskContainer")).unwrap_or(row);
        for n in [deep, row.find(&|n| n.is("focusTarget")).unwrap_or(row)] {
            let asked = Instant::now();
            if let Err(e) = unsafe { n.it.as_ref()?.cast::<IUIAutomationElement3>().and_then(|e| e.ShowContextMenu()) } { crate::log(&format!("discord menu: {e}")); continue; }
            while asked.elapsed().as_millis() < 1200 {
                std::thread::sleep(Duration::from_millis(25));
                // Search the whole window only as a last resort
                let l: Vec<Node> = if asked.elapsed().as_millis() < 500 && !layers.is_empty() { layers.iter().filter_map(|n| self.again(n)).collect() } else { self.window(h).into_iter().collect() };
                for m in l.iter().flat_map(|n| n.all(MENU)) {
                    let Some(it) = m.it.clone() else { continue };
                    if let Some(o) = self.read(h, who, it) { return Some(o); }
                }
            }
        }
        None
    }
    fn read(&self, h: isize, who: &str, it: IUIAutomationElement) -> Option<Open> {
        let m = node(&unsafe { it.BuildUpdatedCache(&self.full) }.ok()?, 0);
        if m.id != "user-context" { return None; }
        let lines = lines(&m);
        (lines.len() > 1).then(|| Open { h, who: who.into(), it, lines })
    }
    /// `None`: closed
    pub(super) fn renew(&self, o: &Open) -> Option<Open> { self.read(o.h, &o.who, o.it.clone()) }
    /// `free`: a spot where a click does nothing
    pub(super) fn shut(&self, o: Open, free: Option<POINT>) { self.close(o.h, free, &|| self.renew(&o).is_some()); }
    /// `false`: still open
    pub(super) fn gone(&self, o: &Open, ms: u128) -> bool { let t = Instant::now(); while self.renew(o).is_some() { if t.elapsed().as_millis() > ms { return false; } std::thread::sleep(Duration::from_millis(15)); } true }
    /// Still the same element
    pub(super) fn same(&self, l: &Line, n: &Node) -> bool { n.it.as_ref().is_some_and(|e| unsafe { e.CurrentAutomationId().is_ok_and(|i| String::from_utf16_lossy(&i) == l.id) && e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) }) }
    /// Closes a leftover menu
    pub(super) fn uncover(&self, h: isize, free: Option<POINT>) { if let Some(n) = self.window(h) && let Some(m) = n.find(&|n| n.kind == MENU) { self.close(h, free, &|| self.again(m).is_some_and(|m| m.kind == MENU)); } }
    /// Clicks only while the menu is open: otherwise the click would hit whatever is below, e.g. another voice channel
    fn close(&self, h: isize, free: Option<POINT>, there: &dyn Fn() -> bool) {
        let w = HWND(h as _);
        let wait = |ms: u128| { let t = Instant::now(); while there() { if t.elapsed().as_millis() > ms { return false; } std::thread::sleep(Duration::from_millis(15)); } true };
        if !there() || veil::small(w) { return; }
        // Escape works on the menu even without keyboard focus
        unsafe { for (m, up) in [(WM_KEYDOWN, 0), (WM_KEYUP, 3 << 30)] { let _ = PostMessageW(Some(w), m, WPARAM(0x1B), LPARAM(0x1_0001 | up)); } }
        if wait(300) { return; }
        // Fallback: the title bar, between the arrows and the server name
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(w, &mut r); }
        let p = free.filter(|p| p.x < r.right && p.y < r.bottom).unwrap_or(POINT { x: r.right * 3 / 10, y: (14.0 * win::scale(w)) as i32 });
        tap(w, p.x, p.y);
        if wait(400) { return; }
        crate::log("discord: a menu stays open");
    }
}
/// Point farthest from anything clickable, in client coordinates
pub(super) fn free(all: &Node, r: RECT) -> Option<POINT> {
    let mut l: Vec<RECT> = vec![];
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    // Ignore containers about as large as the window
    all.each(&mut |n| { let (a, b) = (n.at.right - n.at.left, n.at.bottom - n.at.top); if a > 0 && b > 0 && (a as i64 * b as i64) < w as i64 * h as i64 / 4 && (!matches!(n.kind, 50026 | 50033) || ["clickable", "voiceUser", "link", "participant", "item", "container", "button"].iter().any(|c| n.is(c))) { l.push(RECT { left: n.at.left - r.left, top: n.at.top - r.top, right: n.at.right - r.left, bottom: n.at.bottom - r.top }); } });
    let far = |x: i32, y: i32| l.iter().map(|r| (r.left - x).max(x - r.right).max(r.top - y).max(y - r.bottom)).min().unwrap_or(0);
    // Leave out title bar and resize borders
    let best = (48..h - 12).step_by(16).flat_map(|y| (12..w - 12).step_by(16).map(move |x| (x, y))).map(|(x, y)| (far(x, y), x, y)).max()?;
    (best.0 >= 8).then_some(POINT { x: best.1, y: best.2 })
}
/// Posted messages, so the pointer doesn't move and the window isn't activated
pub(super) fn tap(w: HWND, x: i32, y: i32) {
    let l = LPARAM((x as u16 as isize) | (y as u16 as isize) << 16);
    unsafe { for (m, k) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] { let _ = PostMessageW(Some(w), m, WPARAM(k), l); } }
}
/// The slider has no accessible value, so click its position. The window must be restored for that.
pub(super) fn slide(eyes: &Eyes, o: &mut Open, id: &str, to: f32) -> Option<()> {
    let w = HWND(o.h as _);
    let (l, n) = o.lines.iter().find(|l| l.0.id == id)?;
    let What::Slide(_, most) = l.what else { return None };
    if n.hidden && let Some(e) = &n.it { unsafe { let _ = e.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId).and_then(|p| p.ScrollIntoView()); } *o = eyes.renew(o)?; }
    let (_, n) = o.lines.iter().find(|l| l.0.id == id)?;
    let wide = n.at.right - n.at.left;
    if wide < 10 { return None; }
    let mut p = POINT { x: n.at.left + ((wide as f32 * (to / most).clamp(0.0, 1.0)).round() as i32).min(wide - 1), y: (n.at.top + n.at.bottom) / 2 };
    // Lock its position, or the click would hit something else
    let at = n.at;
    *o = eyes.renew(o)?;
    if veil::small(w) || o.lines.iter().find(|l| l.0.id == id)?.1.at != at { return None; }
    unsafe { let _ = ScreenToClient(w, &mut p); }
    tap(w, p.x, p.y);
    Some(())
}
