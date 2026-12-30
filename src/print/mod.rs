//! Print window: the paper on the left, everything there is to choose on the right. Works for pictures and text, and saves a PDF without any printer.
mod page;
mod paper;
mod pdf;
use crate::{
    config::{self, Printing, cfg}, files::ops, notepad::text::Text,
    shell::{self, menu::{self, Item, item}, sh},
    ui::{draw::*, field::{BLINK, Did, EDIT, Field}, kit::{self, Kit}, sign, theme, win::{self, DONE, View}},
};
use page::{Pages, Set, Sheet, Shot, Work, seen, some};
use paper::{Can, Paper, Printer, Wish};
use std::{path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*}, System::{Com::*, Ole::OleInitialize}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PCWSTR, w},
};

const FOUND: u32 = win::APP + 180; // w: Box<(Vec<Printer>, bool)>
const ABLE: u32 = win::APP + 181; // w: Box<(String, Option<Can>)>
const SEEN: u32 = win::APP + 182; // w: Box<(u32, usize, usize, Vec<u32>)>
const STEP: u32 = win::APP + 183; // w: pages that are done
const READY: u32 = win::APP + 184; // w: Box<Result<String, String>>
const CHOSE: u32 = win::APP + 185; // w: Box<PathBuf>
const ASKED: u32 = win::APP + 186; // w: Box<Option<(Can, Wish)>>
const TOAST: usize = 2;
const TOP: f32 = 40.0;
const SIDE: f32 = 344.0;
const ROW: f32 = 39.0;
const PDF: &str = "Save as PDF";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Min, Max, Close, Printer, Paper, Wide(bool), Some(bool), Pages, Less(u32), More(u32), Colour(bool), Sides, Margin(u32), Fit(u32), Many(u32), Numbers, Head, Maker, On, Before, After, Go, Stop, Other }

struct Window {
    me: HWND, scale: f32, w: f32, h: f32, surface: Surface, hots: Vec<(Rect, Hit)>, hover: Option<Hit>, active: bool, toast: Option<String>,
    work: Work, set: Set, wish: Wish, /** The first is the file */ printers: Vec<Printer>, at: usize, /** `None`: it has not answered yet */ can: Option<Can>, /** The print service runs. `None`: not known yet. */ runs: Option<bool>,
    pages: Pages, page: usize, preview: Option<Image>, turn: u32, some: bool, field: Field, typing: bool, /** Pages that are done, and the total */ busy: Option<(usize, usize)>, stop: Arc<AtomicBool>, /** Everything went well, the window closes */ over: bool,
}
fn keep(f: impl FnOnce(&mut Printing)) { config::change(|c| f(&mut c.print)); }
fn with(h: HWND, f: impl FnOnce(&mut Window)) { if let Some(v) = win::find(h) && let Ok(mut v) = v.try_borrow_mut() { f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Window) }) } }

/// Paper for a file, which no printer has to name
fn sheets() -> Can { let l = [("A4", 210.0, 297.0), ("A5", 148.0, 210.0), ("A3", 297.0, 420.0), ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6), ("10 \u{D7} 15 cm", 100.0, 150.0), ("13 \u{D7} 18 cm", 130.0, 180.0)]; Can::file(l.iter().enumerate().map(|(n, p)| Paper { id: n as i16 + 1, name: p.0.into(), w: p.1, h: p.2 }).collect()) }

/// Prints something of another window of ours. The work goes through a pipe, so nothing is left on the disk.
pub fn give(name: &str, tab: usize, data: Vec<u8>, picture: bool) {
    if crate::DRY { return; }
    let name = name.to_string();
    std::thread::spawn(move || {
        use std::{io::Write, os::windows::process::CommandExt, process::{Command, Stdio}};
        let Ok(me) = std::env::current_exe() else { return };
        let r = Command::new(me).args(["--print", "--given", if picture { "picture" } else { "text" }, &tab.to_string(), &name]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn();
        match r { Ok(mut c) => if let Some(mut i) = c.stdin.take() { let _ = i.write_all(&data); }, Err(e) => crate::log(&format!("print: {e}")) }
    });
}
/// Files that can be printed
pub fn prints(p: &Path) -> bool { crate::paint::edits(p) || crate::notepad::known(p) && p.extension().is_some() }
fn shot(name: String, (w, h, px): (usize, usize, Vec<u32>)) -> Shot { Shot { name, w, h, px: Arc::new(px.into_iter().map(|v| if v >> 24 == 255 { v } else { crate::paint::over_white(v) }).collect()) } }
fn work(args: &[String]) -> Result<Work, String> {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    if args.first().is_some_and(|a| a == "--given") {
        let mut b = vec![];
        std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut b).map_err(|e| e.to_string())?;
        let get = |n: usize| args.get(n).cloned().unwrap_or_default();
        return if get(1) == "picture" { crate::viewer::picture::exact(Err(&b)).map(|p| Work::Pictures(Arc::new(vec![shot(get(3), p)]))).map_err(|e| e.message()) } else { Ok(Work::Text { text: Text::from(String::from_utf8_lossy(&b).as_ref()), title: get(3), tab: get(2).parse().unwrap_or(4) }) };
    }
    let l: Vec<PathBuf> = args.iter().filter(|a| !a.is_empty()).map(|a| crate::notepad::file::full(a)).collect();
    let mut pictures = vec![];
    let mut bad = String::new();
    for p in l.iter().filter(|p| crate::paint::edits(p)) { match crate::paint::flat(p) { Ok(r) => pictures.push(shot(name(p), r)), Err(e) => bad = format!("{}: {e}", name(p)) } }
    if !pictures.is_empty() { return Ok(Work::Pictures(Arc::new(pictures))); }
    match l.iter().find(|p| !crate::paint::edits(p)) { Some(p) => crate::notepad::file::read(p, None, |_| true).map(|t| Work::Text { text: t.text, title: name(p), tab: 4 }).map_err(|e| format!("{}: {e}", name(p))), None => Err(if bad.is_empty() { "There is nothing to print".into() } else { bad }) }
}
pub fn run(args: &[String]) {
    unsafe { let _ = OleInitialize(None); }
    let (work, says) = match work(args) { Ok(w) => (w, None), Err(e) => (Work::Pictures(Arc::new(vec![])), Some(e)) };
    let Ok(h) = made(work, 0.0).inspect_err(|e| crate::log(&format!("print: {e}"))) else { return };
    unsafe { let _ = ShowWindow(h, if cfg().print.window.is_some_and(|w| w.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); }
    win::focus(h);
    if let Some(s) = says { with(h, |v| v.say(s)); }
    win::run(|_| false);
    shell::forget_all();
    win::forget();
}
/// `scale`: only for tests, 0 uses the screen's
fn made(work: Work, scale: f32) -> windows::core::Result<HWND> {
    let c = cfg();
    let (s, place) = kit::place(c.print.window, (980.0, 700.0), (820.0, 600.0), scale);
    let p = &c.print;
    let text = matches!(work, Work::Text { .. });
    let wide = matches!(&work, Work::Pictures(l) if l.first().is_some_and(|s| s.w > s.h));
    let set = Set { margin: MARGINS_MM[p.margin[text as usize].min(3) as usize], fit: 0, many: 1, letters: p.letters.clamp(5, 30) as f32, numbers: p.numbers, head: p.head, grey: false };
    let can = sheets();
    let wish = Wish { paper: can.paper, wide, colour: true, sides: 1, copies: 1 };
    let pages = Pages::new(&work, &set, &can.sheet(&wish));
    let v = Window {
        me: HWND::default(), scale: s.scale, w: 0.0, h: 0.0, surface: Surface::default(), hots: vec![], hover: None, active: true, toast: None,
        work, set, wish, printers: vec![Printer { name: PDF.into(), main: false, file: true }], at: 0, can: Some(can), runs: None, pages, page: 0, preview: None, turn: 0, some: false, field: Field::only(|c| (c.is_ascii_digit() || ",-; ".contains(c)).then_some(c), 60), typing: false, busy: None, stop: Arc::default(), over: false,
    };
    let (h, v) = win::open(v, win::Style { class: "AntiBloat.Print", title: "Print", style: WS_OVERLAPPEDWINDOW, ex: WINDOW_EX_STYLE(0), rect: place, owner: None })?;
    {
        let mut v = v.borrow_mut();
        v.me = h;
        sh(|s| s.hub = h);
        ops::menus_dark(theme().dark);
        unsafe { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() }); }
    }
    win::bare(h);
    let mut v = v.borrow_mut();
    v.resize();
    v.look();
    v.renew();
    Ok(h)
}
const MARGINS_MM: [f32; 4] = [0.0, 8.0, 18.0, 28.0];

/// Runs on a thread, and in tests at once
fn away<T: Send + 'static>(me: HWND, m: u32, f: impl FnOnce() -> T + Send + 'static) { let me = me.0 as isize; if crate::DRY { return; } std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let r = f(); win::post(HWND(me as _), m, Box::into_raw(Box::new(r)) as usize, 0); }); }

impl Window {
    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe { let _ = GetClientRect(self.me, &mut r); }
        self.scale = win::scale(self.me);
        (self.w, self.h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.surface.size(r.right, r.bottom);
    }
    fn say(&mut self, s: impl Into<String>) { self.toast = Some(s.into()); win::timer(self.me, TOAST, 5000); self.paint(); }
    fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    fn text(&self) -> bool { matches!(self.work, Work::Text { .. }) }
    fn file(&self) -> bool { self.at == 0 }
    fn sheet(&self) -> Sheet { self.can.as_ref().map_or(Sheet { w: 210.0, h: 297.0 }, |c| c.sheet(&self.wish)) }
    /// Printers and the service behind them
    fn look(&self) { away(self.me, FOUND, || (paper::printers(), paper::runs())); }
    fn found(&mut self, l: Vec<Printer>, runs: bool) {
        self.runs = Some(runs);
        self.printers.truncate(1);
        // Ours does the same without the service
        self.printers.extend(l.into_iter().filter(|p| p.name != "Microsoft Print to PDF"));
        let last = cfg().print.printer.clone();
        let at = self.printers.iter().skip(1).position(|p| if last.is_empty() { p.main && !p.file } else { p.name == last }).map_or(0, |n| n + 1);
        self.choose(at);
    }
    fn choose(&mut self, at: usize) {
        self.at = at;
        if at == 0 { self.able(Some(sheets())); return; }
        self.can = None;
        let name = self.printers[at].name.clone();
        away(self.me, ABLE, move || { let c = paper::can(&name); (name, c) });
        self.renew();
    }
    fn able(&mut self, c: Option<Can>) {
        let Some(c) = c else { self.at = 0; self.can = Some(sheets()); self.say("This printer does not answer"); return self.renew(); };
        // The same paper as before where there is one
        let was = self.sheet();
        let (w, h) = if self.wish.wide { (was.h, was.w) } else { (was.w, was.h) };
        let same = c.papers.iter().find(|p| (p.w - w).abs() < 1.0 && (p.h - h).abs() < 1.0).filter(|_| self.at == 0);
        self.wish.paper = same.map_or(c.paper, |p| p.id);
        self.wish.sides = 1;
        self.can = Some(c);
        self.renew();
    }
    /// Something is different: pages, and the picture of this one
    fn renew(&mut self) {
        self.set.grey = !self.wish.colour;
        let sheet = self.sheet();
        self.pages = Pages::new(&self.work, &self.set, &sheet);
        self.page = self.page.min(self.pages.many - 1);
        self.turn += 1;
        let (work, set, turn, page, me) = (self.work.clone(), self.set, self.turn, self.page, self.me);
        let r = self.leaf();
        // Twice as fine as the screen, so that small letters can be read
        let k = (r.w * self.scale / sheet.w * 2.0).clamp(0.5, 14.0);
        if crate::DRY { let (w, h, px) = seen(&work, &set, &sheet, &self.pages, page, k); self.preview = Some(picture(w, h, &px)); return self.paint(); }
        away(me, SEEN, move || { let g = Pages::new(&work, &set, &sheet); let (w, h, px) = seen(&work, &set, &sheet, &g, page, k); (turn, w, h, px) });
        self.paint();
    }
    /// Where the paper lies
    fn leaf(&self) -> Rect {
        let (r, s) = (rect(0.0, TOP, self.w - SIDE, self.h - TOP - 52.0), self.sheet());
        let k = ((r.w - 56.0) / s.w).min((r.h - 28.0) / s.h).max(0.1);
        rect(r.x + (r.w - s.w * k) / 2.0, r.y + (r.h - s.h * k) / 2.0 + 4.0, s.w * k, s.h * k)
    }
    fn list(&self) -> Option<Vec<usize>> { if self.some { some(&self.field, self.pages.many) } else { Some((0..self.pages.many).collect()) } }

    fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            self.paint_all(&k);
            if let Some(s) = &self.toast { k.toast(s, self.w - SIDE, self.h - 40.0, Hit::Other); }
            k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
            hots = k.hots.take();
        });
        self.hots = hots;
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_all(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        c.fill(rect(0.0, TOP, self.w - SIDE, self.h - TOP), if t.dark { t.back.mix(Color(0xFFFFFF, 1.0), 0.05) } else { t.back.mix(Color(0, 1.0), 0.06) });
        c.text(&format!("Print {}", self.work.title()), rect(16.0, 0.0, self.w - SIDE - 24.0, TOP), medium(13.0), if self.active { t.strong } else { t.ash }, Align::Left);
        let r = self.leaf();
        c.shadow(r, 2.0, 14.0, t.shade(0.5));
        c.fill(r, Color(0xFFFFFF, 1.0));
        if let Some(p) = &self.preview { c.image(p, r, 0.0, 1.0); }
        // Which page, and to the next one
        let y = self.h - 44.0;
        let mid = (self.w - SIDE) / 2.0;
        c.text(&format!("Page {} of {}", self.page + 1, self.pages.many), rect(mid - 80.0, y, 160.0, 32.0), text(12.5), t.text, Align::Center);
        for (s, x, on, h) in [("\u{E76B}", mid - 116.0, self.page > 0, Hit::Before), ("\u{E76C}", mid + 84.0, self.page + 1 < self.pages.many, Hit::After)] { let r = rect(x, y, 32.0, 32.0); if on { k.sign(s, r, 11.0, false, h); } else { c.glyph(s, r, 11.0, t.faint); } }
        self.paint_side(k);
    }
    fn paint_side(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let (x, right) = (self.w - SIDE + 20.0, self.w - 20.0);
        let mut y = TOP + 8.0;
        let label = |s: &str, y: f32| k.say(s, rect(x, y, 120.0, 32.0), text(12.5), t.text);
        let drop = |s: &str, y: f32, h: Hit| { let w = (width(s, medium(12.5)).ceil() + 38.0).min(right - x - 84.0); let r = rect(right - w, y, w, 32.0); c.round(r, k.round(9.0), if k.over(h) { t.over() } else { t.fold }); k.say(s, rect(r.x + 12.0, y, w - 34.0, 32.0), medium(12.5), t.strong); c.glyph(sign::DOWN, rect(r.right() - 23.0, y, 16.0, 32.0), 8.0, t.ash); k.hot(r, h); };
        let picks = |y: f32, l: &[(&str, bool, Hit)]| { k.picks(right, y, right - x - 84.0, &l.iter().map(|p| (p.0.to_string(), p.1, p.2)).collect::<Vec<_>>()); };
        let count = |v: &str, y: f32, n: u32| { let r = rect(right - 112.0, y, 112.0, 32.0); c.round(r, k.round(9.0), t.fold); c.text(v, r, medium(12.5), t.strong, Align::Center); k.sign("\u{E738}", rect(r.x + 2.0, y + 2.0, 30.0, 28.0), 10.0, false, Hit::Less(n)); k.sign("\u{E710}", rect(r.right() - 32.0, y + 2.0, 30.0, 28.0), 10.0, false, Hit::More(n)); };
        label("Printer", y);
        drop(&self.printers[self.at].name, y, Hit::Printer);
        y += ROW;
        if self.runs == Some(false) {
            let r = rect(x, y, right - x, 58.0);
            c.round(r, k.round(10.0), t.fold);
            k.say("Printing is turned off in Windows.", rect(r.x + 13.0, y + 9.0, r.w - 120.0, 20.0), text(12.0), t.text);
            k.say("A PDF works without it.", rect(r.x + 13.0, y + 28.0, r.w - 120.0, 20.0), text(12.0), t.ash);
            k.button("", "Turn it on", "", r.right() - 9.0, y + 13.0, false, Hit::On);
            y += 66.0;
        }
        let Some(can) = &self.can else { return k.say("Waiting for the printer", rect(x, y, right - x, 32.0), text(12.5), t.ash) };
        label("Paper", y);
        drop(can.papers.iter().find(|p| p.id == self.wish.paper).map_or("Paper", |p| &p.name), y, Hit::Paper);
        y += ROW;
        label("Direction", y);
        picks(y, &[("Upright", !self.wish.wide, Hit::Wide(false)), ("Sideways", self.wish.wide, Hit::Wide(true))]);
        y += ROW;
        label("Pages", y);
        if self.some {
            let bad = self.list().is_none() && !self.field.is_empty();
            let l = [("All".to_string(), false, Hit::Some(false)), ("Some".to_string(), true, Hit::Some(true))];
            let left = right - Kit::picks_wide(&l);
            k.picks(right, y, 400.0, &l);
            let r = rect(x + 62.0, y, left - x - 70.0, 32.0);
            c.round(r, k.round(8.0), t.card);
            c.edge(r, k.round(8.0), if bad { t.bad } else if self.typing { t.ash } else { t.line }, 1.0);
            self.field.draw(c, &t, rect(r.x + 9.0, r.y, r.w - 14.0, r.h), text(12.5), "1-3, 5", self.typing);
            k.hot(r, Hit::Pages);
        } else { picks(y, &[("All", true, Hit::Some(false)), ("Some", false, Hit::Some(true))]); }
        y += ROW;
        if !self.file() { label("Copies", y); count(&self.wish.copies.to_string(), y, 0); y += ROW; }
        if can.both { label("Sides", y); drop(["One side", "Both, turned like a book", "Both, turned like a calendar"][self.wish.sides.clamp(1, 3) as usize - 1], y, Hit::Sides); y += ROW; }
        if can.colour { label("Colour", y); picks(y, &[("Colour", self.wish.colour, Hit::Colour(true)), ("Grey", !self.wish.colour, Hit::Colour(false))]); y += ROW; }
        label("Margins", y);
        let m = MARGINS_MM.iter().position(|m| *m == self.set.margin).unwrap_or(9) as u32;
        picks(y, &[("None", m == 0, Hit::Margin(0)), ("Small", m == 1, Hit::Margin(1)), ("Usual", m == 2, Hit::Margin(2)), ("Wide", m == 3, Hit::Margin(3))]);
        y += ROW;
        if self.text() {
            label("Size of the letters", y); count(&format!("{:.0}", self.set.letters), y, 1); y += ROW;
            label("Line numbers", y); k.switch(right - 40.0, y + 5.0, self.set.numbers, Hit::Numbers); y += ROW;
            label("Title and page", y); k.switch(right - 40.0, y + 5.0, self.set.head, Hit::Head); y += ROW;
        } else {
            label("Size", y); picks(y, &[("Whole", self.set.fit == 0, Hit::Fit(0)), ("Fill", self.set.fit == 1, Hit::Fit(1)), ("Real", self.set.fit == 2, Hit::Fit(2))]); y += ROW;
            label("On one page", y); picks(y, &[1, 2, 4, 6, 9].map(|n| (["", "1", "2", "", "4", "", "6", "", "", "9"][n as usize], self.set.many == n, Hit::Many(n)))); y += ROW;
        }
        if !self.file() { k.button(sign::GEAR, "Settings of the printer", "", right, y + 2.0, false, Hit::Maker); }
        let y = self.h - 48.0;
        if let Some((n, all)) = self.busy {
            let r = rect(x, y + 15.0, right - x - 92.0, 4.0);
            c.round(r, 2.0, t.raised);
            c.round(Rect { w: (r.w * n as f32 / all.max(1) as f32).max(4.0), ..r }, 2.0, t.accent);
            k.button("", "Stop", "", right, y, false, Hit::Stop);
        } else {
            let left = k.button("", if self.file() { "Save as PDF" } else { "Print" }, "Enter", right, y, true, Hit::Go);
            k.button("", "Cancel", "Esc", left - 8.0, y, false, Hit::Close);
        }
    }

    fn act(&mut self, h: Hit) {
        let me = self.me.0 as isize;
        let entry = |on: bool, s: &str, f: Box<dyn FnOnce(&mut Window)>| -> Item { item(if on { sign::CHECK } else { "" }, s, move || with(HWND(me as _), f)) };
        if h != Hit::Pages { self.typing = false; }
        if self.busy.is_some() && !matches!(h, Hit::Min | Hit::Max | Hit::Close | Hit::Stop) { return; }
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }, Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Printer => { let l = self.printers.iter().enumerate().map(|(n, p)| entry(n == self.at, &p.name, Box::new(move |v| { let name = if n == 0 { PDF.to_string() } else { v.printers[n].name.clone() }; keep(|p| p.printer = name); v.choose(n); }))).collect(); self.below(h, l); }
            Hit::Paper => if let Some(c) = &self.can { let l = c.papers.iter().map(|p| { let id = p.id; entry(id == self.wish.paper, &p.name, Box::new(move |v| { v.wish.paper = id; v.renew(); })) }).collect(); self.below(h, l); },
            Hit::Sides => { let l = (1..=3).map(|n| entry(n == self.wish.sides, ["One side", "Both, turned like a book", "Both, turned like a calendar"][n as usize - 1], Box::new(move |v| { v.wish.sides = n; v.paint(); }))).collect(); self.below(h, l); }
            Hit::Wide(on) => { self.wish.wide = on; return self.renew(); }
            Hit::Some(on) => { self.some = on; if on { self.typing = true; Field::beat(self.me, true); } }
            Hit::Pages => self.typing = true,
            Hit::Less(0) => self.wish.copies = self.wish.copies.saturating_sub(1).max(1), Hit::More(0) => self.wish.copies = (self.wish.copies + 1).min(99),
            Hit::Less(_) | Hit::More(_) => { self.set.letters = (self.set.letters + if matches!(h, Hit::More(_)) { 1.0 } else { -1.0 }).clamp(5.0, 30.0); let n = self.set.letters as u32; keep(|p| p.letters = n); return self.renew(); }
            Hit::Colour(on) => { self.wish.colour = on; return self.renew(); }
            Hit::Margin(n) => { self.set.margin = MARGINS_MM[n as usize]; let t = self.text() as usize; keep(|p| p.margin[t] = n); return self.renew(); }
            Hit::Fit(n) => { self.set.fit = n; return self.renew(); }
            Hit::Many(n) => { self.set.many = n; self.page = 0; return self.renew(); }
            Hit::Numbers => { self.set.numbers = !self.set.numbers; let on = self.set.numbers; keep(|p| p.numbers = on); return self.renew(); }
            Hit::Head => { self.set.head = !self.set.head; let on = self.set.head; keep(|p| p.head = on); return self.renew(); }
            Hit::Maker => if let Some(c) = self.can.clone() { let (name, wish, mut c) = (self.printers[self.at].name.clone(), self.wish, c); away(self.me, ASKED, move || c.maker(&name, &wish, HWND(me as _)).map(|w| (c, w))); },
            Hit::On => { self.runs = None; away(self.me, FOUND, || { paper::turn_on(); (paper::printers(), paper::runs()) }); }
            Hit::Before | Hit::After => { let n = if h == Hit::Before { self.page.saturating_sub(1) } else { (self.page + 1).min(self.pages.many - 1) }; if n != self.page { self.page = n; return self.renew(); } }
            Hit::Go => self.go(),
            Hit::Stop => self.stop.store(true, SeqCst),
            Hit::Other => {}
        }
        self.paint();
    }
    fn below(&self, h: Hit, l: Vec<Item>) { let Some(r) = self.hots.iter().find(|x| x.1 == h).map(|x| x.0) else { return }; let mut p = POINT { x: ((r.x + r.w / 2.0) * self.scale) as i32, y: ((r.bottom() + 4.0) * self.scale) as i32 }; unsafe { let _ = ClientToScreen(self.me, &mut p); } menu::show(l, p, false); }
    fn go(&mut self) {
        if matches!(&self.work, Work::Pictures(l) if l.is_empty()) { return self.say("There is nothing to print"); }
        if self.list().is_none() { return self.say("Which pages? For example 1-3, 5"); }
        if self.file() || self.printers[self.at].file { return save_as(self.me, &self.work.title(), self.file()); }
        self.begin(None);
    }
    fn begin(&mut self, to: Option<PathBuf>) {
        let (Some(list), Some(can)) = (self.list(), self.can.clone()) else { return };
        let all = list.len() * if self.file() { 1 } else { self.wish.copies.div_ceil(can.copies.min(self.wish.copies).max(1)) as usize };
        self.busy = Some((0, all));
        self.stop = Arc::default();
        let (work, set, wish, stop, ours, name, me) = (self.work.clone(), self.set, self.wish, self.stop.clone(), self.file(), self.printers[self.at].name.clone(), self.me.0 as isize);
        let job = move || -> Result<String, String> {
            let tell = |n: usize| { win::post(HWND(me as _), STEP, n, 0); !stop.load(SeqCst) };
            if ours {
                let to = to.ok_or("No file was chosen")?;
                let sheet = can.sheet(&wish);
                let b = pdf::write(&work, &set, &sheet, &Pages::new(&work, &set, &sheet), &list, tell).ok_or_else(|| if stop.load(SeqCst) { "Stopped" } else { "There is not enough memory for this" }.to_string())?;
                let half = to.with_extension("pdf.part");
                std::fs::write(&half, b).and_then(|_| std::fs::rename(&half, &to)).map_err(|e| { let _ = std::fs::remove_file(&half); format!("Not saved: {e}") })?;
                Ok(to.to_string_lossy().to_string())
            } else { paper::print(&name, &can, &wish, to.as_deref(), &work, &set, &list, tell).map(|_| String::new()).map_err(|e| if stop.load(SeqCst) { "Stopped".into() } else { e }) }
        };
        if crate::DRY { let r = job(); self.done(r); } else { away(self.me, READY, job); }
        self.paint();
    }
    fn done(&mut self, r: Result<String, String>) {
        self.busy = None;
        match r { Ok(p) => { self.over = true; if !p.is_empty() && !crate::DRY { shell::show_in_folder(&p); } win::post(self.me, WM_CLOSE, 0, 0); } Err(e) => self.say(e) }
    }
    fn hear(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            FOUND => { let (l, on) = *unsafe { Box::from_raw(w.0 as *mut (Vec<Printer>, bool)) }; self.found(l, on); }
            ABLE => { let (name, c) = *unsafe { Box::from_raw(w.0 as *mut (String, Option<Can>)) }; if self.printers[self.at].name == name { self.able(c); } }
            SEEN => { let (turn, w, h, px) = *unsafe { Box::from_raw(w.0 as *mut (u32, usize, usize, Vec<u32>)) }; if turn == self.turn { self.preview = Some(picture(w, h, &px)); self.paint(); } }
            STEP => { if let Some(b) = &mut self.busy { b.0 = w.0; } self.paint(); }
            READY => { let r = *unsafe { Box::from_raw(w.0 as *mut Result<String, String>) }; self.done(r); }
            CHOSE => { let p = *unsafe { Box::from_raw(w.0 as *mut PathBuf) }; self.begin(Some(p)); }
            ASKED => if let Some((c, w)) = *unsafe { Box::from_raw(w.0 as *mut Option<(Can, Wish)>) } { self.can = Some(c); self.wish = w; self.renew(); },
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => if w.0 as u32 != SIZE_MINIMIZED { self.resize(); self.renew(); },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.renew(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (820.0 * self.scale) as i32, y: (600.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            WM_TIMER => match w.0 { BLINK => if self.typing { self.paint() } else { Field::beat(self.me, false) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } _ => return None },
            WM_MOUSEMOVE => { if self.field.dragging() { self.field.drag(at.0); self.paint(); return DONE; } let h = self.hit(at); if h != self.hover { self.hover = h; self.paint(); } win::tell_when_left(self.me); }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let on = self.hit(at) == Some(Hit::Pages); if on { self.field.down(at.0, m == WM_LBUTTONDBLCLK); Field::beat(self.me, true); } self.typing = on; unsafe { SetCapture(self.me); } self.paint(); }
            WM_LBUTTONUP => { unsafe { let _ = ReleaseCapture(); } if self.field.dragging() { self.field.up(); return DONE; }
                if let Some(h) = self.hit(at) { self.act(h); } }
            WM_MOUSEWHEEL => if win::wheel(w).abs() > 0.1 { self.act(if win::wheel(w) > 0.0 { Hit::Before } else { Hit::After }); },
            WM_KEYDOWN => {
                let k = VIRTUAL_KEY(w.0 as u16);
                match k { VK_RETURN => self.act(Hit::Go), VK_ESCAPE if self.busy.is_some() => self.act(Hit::Stop), VK_ESCAPE => self.act(Hit::Close), VK_PRIOR => self.act(Hit::Before), VK_NEXT => self.act(Hit::After), _ if self.typing => { let me = self.me; if self.field.key(k, me) == Did::No { return None; } self.paint(); } VK_LEFT => self.act(Hit::Before), VK_RIGHT => self.act(Hit::After), _ => return None }
            }
            WM_CHAR => if self.typing { self.field.char(w.0 as u32); self.paint(); },
            EDIT => { let me = self.me; self.field.command(w.0, me); self.paint(); }
            WM_CLOSE => {
                // What is on its way to the printer is stopped first
                if self.busy.is_some() && !self.over { self.stop.store(true, SeqCst); self.say("Stopping"); return DONE; }
                if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|p| p.window = Some(s)); }
                return None;
            }
            WM_DESTROY => if !crate::DRY { unsafe { PostQuitMessage(0) } },
            _ => return None,
        }
        DONE
    }
}
fn picture(w: usize, h: usize, px: &[u32]) -> Image { Image::new(w as u32, h as u32, px.iter().flat_map(|p| p.to_le_bytes()).collect()) }
fn save_as(me: HWND, title: &str, pdf: bool) {
    if crate::DRY { return; }
    let (me, title) = (me.0 as isize, title.to_string());
    std::thread::spawn(move || {
        let pick = || -> windows::core::Result<PathBuf> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            if pdf { d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: w!("PDF"), pszSpec: w!("*.pdf") }])?; d.SetDefaultExtension(w!("pdf"))?; }
            let stem = Path::new(&title).file_stem().map_or(title.clone(), |s| s.to_string_lossy().to_string());
            d.SetFileName(&HSTRING::from(stem.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_")))?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s.into())
        } };
        if let Ok(p) = pick() { win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new(p)) as usize, 0); }
    });
}
impl View for Window {
    fn message(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> { self.hear(m, w, l) }
    fn cursor(&self, l: LPARAM) -> PCWSTR { match self.hit(win::spot(l, self.scale)) { Some(Hit::Pages) => IDC_IBEAM, None | Some(Hit::Other) => IDC_ARROW, _ => IDC_HAND } }
    fn touched(&mut self) { self.paint(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn words() -> Work { Work::Text { text: Text::from((0..180).map(|n| format!("{n}: fn main() {{ println!(\"Hello, wörld\"); }}\n")).collect::<String>().as_str()), title: "main.rs".into(), tab: 4 } }
    fn shots(n: usize) -> Work { Work::Pictures(Arc::new((0..n).map(|i| Shot { name: format!("Holiday {i}.jpg"), w: 320, h: 200, px: Arc::new((0..64_000u32).map(|p| 0xFF000000 | ((p % 320) * 255 / 320) << 16 | ((p / 320) * 255 / 200) << 8 | (i as u32 * 60)).collect()) }).collect())) }
    fn set() { let mut c = (*cfg()).clone(); c.print = Printing::default(); config::wear(c); }
    fn full(v: &mut Window) { v.printers.push(Printer { name: "HP LaserJet Pro MFP M428fdw (Office, second floor)".into(), main: true, file: false }); v.at = 1; let mut c = sheets(); (c.both, c.copies) = (true, 99); v.can = Some(c); }
    #[test]
    fn nothing_overlaps() {
        monkey::apart("print");
        let mut wrong = vec![];
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            set();
            for (w, hh) in [(820, 600), (980, 700), (1700, 950)] { for work in [words(), shots(5)] {
                let h = made(work, 1.0).unwrap();
                unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
                with(h, |v| for step in 0..4 {
                    match step { 1 => { v.act(Hit::Some(true)); v.runs = Some(false); } 2 => { full(v); v.runs = Some(true); } 3 => v.busy = Some((3, 9)), _ => {} }
                    v.renew();
                    for s in monkey::smudges(|| v.paint()) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for s in monkey::collisions(&v.hots, |a, _| *a == Hit::Other) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 || r.bottom() > v.h + 1.0 { wrong.push(format!("{theme} {w} {step}: {x:?} is outside")); } }
                });
                win::close(h);
            } }
        }
        assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test]
    fn saves_a_file() {
        monkey::apart("printfile");
        monkey::furnish(true, "dark");
        set();
        let f = std::env::temp_dir().join(format!("antibloat-window-{}.pdf", std::process::id()));
        let h = made(words(), 1.0).unwrap();
        with(h, |v| {
            let many = v.pages.many;
            v.act(Hit::Wide(true));
            assert!(v.pages.many > many && many > 2);
            v.act(Hit::After);
            assert_eq!(v.page, 1);
            v.act(Hit::Some(true));
            v.field.put("99");
            v.act(Hit::Go);
            assert!(v.toast.take().is_some_and(|t| t.contains("Which pages")));
            v.field.put("2-3");
            v.begin(Some(f.clone()));
            assert!(v.over && v.busy.is_none());
        });
        assert!(std::fs::read(&f).unwrap().starts_with(b"%PDF"));
        std::fs::remove_file(f).unwrap();
        monkey::pump(60);
        assert!(!unsafe { IsWindow(Some(h)) }.as_bool(), "it closes when everything is done");
    }
    #[test]
    fn what_can_be_printed() {
        let d = crate::notepad::file::tests::folder("printwork");
        std::fs::write(d.join("a.txt"), "one\ntwo").unwrap();
        assert!(matches!(work(&[d.join("a.txt").to_string_lossy().to_string()]), Ok(Work::Text { title, .. }) if title == "a.txt"));
        assert!(work(&[]).is_err() && work(&[d.join("none.png").to_string_lossy().to_string()]).is_err());
        assert!(prints(Path::new("a.png")) && prints(Path::new("a.rs")) && !prints(Path::new("a.mp3")) && !prints(Path::new("a.exe")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "clicks and types at random, only when asked for"]
    fn window_holds() {
        monkey::apart("printhold");
        for (seed, work) in [words(), shots(7)].into_iter().enumerate() {
            monkey::furnish(true, "dark");
            set();
            let h = made(work, 1.0).unwrap();
            with(h, full);
            for round in 0..15 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } monkey::play(h, (980, 700), (seed * 100 + round) as u64 + 9, 80); }
            if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
        }
    }
    #[test]
    #[ignore = "only draws"]
    fn look() {
        monkey::apart("printlook");
        for theme in ["dark", "light"] {
            monkey::furnish(true, theme);
            set();
            for (n, work) in [words(), shots(4)].into_iter().enumerate() {
                let h = made(work, 1.0).unwrap();
                with(h, |v| { if n == 0 { v.runs = Some(false); } else { full(v); v.set.many = 4; } v.renew(); v.surface.save(&format!("print-{n}-{theme}.bmp")); });
                win::close(h);
            }
        }
    }
}
