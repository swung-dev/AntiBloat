//! The printers of this PC, what they can do, and how they are told to do it. A printer in the network can take seconds to answer, so all of this runs on a thread.
use super::page::{On, Pages, Set, Sheet, Work, draw};
use std::path::Path;
use windows::{Win32::{Foundation::*, Graphics::{Gdi::*, Printing::*}, Storage::Xps::*}, core::{HSTRING, PCWSTR, PWSTR, w}};

#[derive(Clone, PartialEq, Debug)]
pub struct Printer { pub name: String, /** The one Windows uses */ pub main: bool, /** Writes a file instead of paper */ pub file: bool }
/// Paper as Windows knows it: number, name, millimetres
#[derive(Clone, PartialEq, Debug)]
pub struct Paper { pub id: i16, pub name: String, pub w: f32, pub h: f32 }
#[derive(Clone)]
pub struct Can { pub papers: Vec<Paper>, /** The one that is set */ pub paper: i16, pub colour: bool, pub both: bool, pub copies: u32, /** DEVMODE with what belongs to the maker */ mode: Vec<u64> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wish { pub paper: i16, pub wide: bool, pub colour: bool, /** 1 one side, 2 like a book, 3 like a calendar */ pub sides: u32, pub copies: u32 }

pub fn printers() -> Vec<Printer> {
    unsafe {
        let (mut need, mut many) = (0, 0);
        let kinds = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let _ = EnumPrintersW(kinds, None, 5, None, &mut need, &mut many);
        // In steps of 8, because pointers are in it
        let mut b = vec![0u64; need as usize / 8 + 1];
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, need as usize);
        if need == 0 || EnumPrintersW(kinds, None, 5, Some(bytes), &mut need, &mut many).is_err() { return vec![]; }
        let mut n = 512;
        let mut d = [0u16; 512];
        let main = if GetDefaultPrinterW(Some(PWSTR(d.as_mut_ptr())), &mut n).as_bool() { String::from_utf16_lossy(&d[..(n as usize).saturating_sub(1)]) } else { String::new() };
        let s = |p: PWSTR| if p.is_null() { String::new() } else { p.to_string().unwrap_or_default() };
        let mut l: Vec<Printer> = std::slice::from_raw_parts(b.as_ptr() as *const PRINTER_INFO_5W, many as usize).iter().map(|p| { let (name, port) = (s(p.pPrinterName), s(p.pPortName).to_uppercase()); Printer { main: name == main, file: port.contains("PORTPROMPT:") || port.contains("FILE:"), name } }).collect();
        l.sort_by_key(|p| (!p.main, p.file, p.name.to_lowercase()));
        l
    }
}
struct Door(PRINTER_HANDLE);
impl Door { fn open(name: &str) -> Option<Door> { let mut h = PRINTER_HANDLE::default(); unsafe { OpenPrinterW(&HSTRING::from(name), &mut h, None).ok()?; } Some(Door(h)) } }
impl Drop for Door { fn drop(&mut self) { unsafe { let _ = ClosePrinter(self.0); } } }

/// The print service runs
pub fn runs() -> bool { crate::tasks::service_runs("Spooler") }
/// Puts the print service back as it was before AntiBloat switched it off, and starts it. Asks for permission.
pub fn turn_on() {
    use crate::debloat::engine::{Job, Running};
    let undo = crate::debloat::journal::standing().iter().any(|r| r.entry == "services.printer").then(|| "services.printer".to_string()).into_iter().collect();
    match Running::start(Job { undo, wake: vec!["Spooler".into()], ..Default::default() }) { Ok(mut r) => for _ in 0..600 { if r.news().1 { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }, Err(e) => crate::log(&format!("print service: {e}")) }
}
/// What it can do. `None`: it does not answer.
pub fn can(name: &str) -> Option<Can> {
    let d = Door::open(name)?;
    let n = HSTRING::from(name);
    unsafe {
        let long = DocumentPropertiesW(None, d.0, &n, None, None, 0);
        if long <= 0 { return None; }
        let mut mode = vec![0u64; long as usize / 8 + 2];
        if DocumentPropertiesW(None, d.0, &n, Some(mode.as_mut_ptr() as _), None, DM_OUT_BUFFER.0) < 0 { return None; }
        let ask = |what, to: *mut u16| DeviceCapabilitiesW(&n, None, what, (!to.is_null()).then_some(PWSTR(to)), Some(mode.as_ptr() as _));
        let many = ask(DC_PAPERS, std::ptr::null_mut()).max(0) as usize;
        let (mut ids, mut names, mut sizes) = (vec![0u16; many + 1], vec![0u16; 64 * many + 64], vec![POINT::default(); many + 1]);
        let mut papers = vec![];
        if many > 0 && ask(DC_PAPERS, ids.as_mut_ptr()) == many as i32 && ask(DC_PAPERNAMES, names.as_mut_ptr()) == many as i32 && ask(DC_PAPERSIZE, sizes.as_mut_ptr() as _) == many as i32 {
            for i in 0..many { let s = &names[64 * i..64 * i + 64]; let name = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(64)]); let (w, h) = (sizes[i].x as f32 / 10.0, sizes[i].y as f32 / 10.0); if w > 20.0 && h > 20.0 && !name.is_empty() { papers.push(Paper { id: ids[i] as i16, name, w, h }); } }
        }
        let m = &*(mode.as_ptr() as *const DEVMODEW);
        let paper = m.Anonymous1.Anonymous1.dmPaperSize;
        if papers.is_empty() { papers.push(Paper { id: 9, name: "A4".into(), w: 210.0, h: 297.0 }); }
        let paper = if papers.iter().any(|p| p.id == paper) { paper } else { papers[0].id };
        Some(Can { papers, paper, colour: ask(DC_COLORDEVICE, std::ptr::null_mut()) == 1, both: ask(DC_DUPLEX, std::ptr::null_mut()) == 1, copies: ask(DC_COPIES, std::ptr::null_mut()).max(1) as u32, mode })
    }
}
impl Can {
    /// Not a printer: a file with these papers
    pub fn file(papers: Vec<Paper>) -> Can { Can { paper: papers[0].id, papers, colour: true, both: false, copies: 1, mode: vec![] } }
    pub fn sheet(&self, w: &Wish) -> Sheet { let p = self.papers.iter().find(|p| p.id == w.paper).or(self.papers.first()).map_or((210.0, 297.0), |p| (p.w, p.h)); if w.wide { Sheet { w: p.1, h: p.0 } } else { Sheet { w: p.0, h: p.1 } } }
    fn told(&self, w: &Wish) -> Vec<u64> {
        let mut b = self.mode.clone();
        let m = unsafe { &mut *(b.as_mut_ptr() as *mut DEVMODEW) };
        m.Anonymous1.Anonymous1.dmPaperSize = w.paper;
        m.Anonymous1.Anonymous1.dmOrientation = if w.wide { DMORIENT_LANDSCAPE } else { DMORIENT_PORTRAIT } as i16;
        m.Anonymous1.Anonymous1.dmCopies = w.copies.min(self.copies) as i16;
        m.dmFields |= DM_PAPERSIZE | DM_ORIENTATION | DM_COPIES;
        m.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
        if self.copies > 1 { m.dmCollate = DMCOLLATE_TRUE; m.dmFields |= DM_COLLATE; }
        if self.colour { m.dmColor = if w.colour { DMCOLOR_COLOR } else { DMCOLOR_MONOCHROME }; m.dmFields |= DM_COLOR; }
        if self.both { m.dmDuplex = match w.sides { 2 => DMDUP_VERTICAL, 3 => DMDUP_HORIZONTAL, _ => DMDUP_SIMPLEX }; m.dmFields |= DM_DUPLEX; }
        b
    }
    /// The window of its maker. It blocks, and what was chosen there stays for this print.
    pub fn maker(&mut self, name: &str, w: &Wish, over: HWND) -> Option<Wish> {
        let d = Door::open(name)?;
        let was = self.told(w);
        let mut new = was.clone();
        if unsafe { DocumentPropertiesW(Some(over), d.0, &HSTRING::from(name), Some(new.as_mut_ptr() as _), Some(was.as_ptr() as _), (DM_IN_BUFFER | DM_IN_PROMPT | DM_OUT_BUFFER).0) } != 1 { return None; }
        self.mode = new;
        let m = unsafe { &*(self.mode.as_ptr() as *const DEVMODEW) };
        let a = unsafe { m.Anonymous1.Anonymous1 };
        Some(Wish { paper: a.dmPaperSize, wide: a.dmOrientation as u32 == DMORIENT_LANDSCAPE, colour: m.dmColor != DMCOLOR_MONOCHROME, sides: if m.dmDuplex == DMDUP_VERTICAL { 2 } else if m.dmDuplex == DMDUP_HORIZONTAL { 3 } else { 1 }, copies: a.dmCopies.max(1) as u32 })
    }
}
/// Prints these pages. `tell`: after every page, `false` stops. Gives the number of pages.
#[allow(clippy::too_many_arguments)]
pub fn print(name: &str, can: &Can, wish: &Wish, to: Option<&Path>, work: &Work, set: &Set, list: &[usize], tell: impl Fn(usize) -> bool) -> Result<usize, String> {
    unsafe {
        let mode = can.told(wish);
        let dc = CreateDCW(w!("WINSPOOL"), &HSTRING::from(name), None, Some(mode.as_ptr() as _));
        if dc.is_invalid() { return Err("This printer does not answer".into()); }
        let cap = |i| GetDeviceCaps(Some(dc), i);
        let k = (cap(LOGPIXELSX) as f32 / 25.4, cap(LOGPIXELSY) as f32 / 25.4);
        // The device begins where it can print, the paper a little before that
        let on = On { x: -cap(PHYSICALOFFSETX) as f32, y: -cap(PHYSICALOFFSETY) as f32, k };
        let sheet = can.sheet(wish);
        let g = Pages::new(work, set, &sheet);
        let (title, file) = (HSTRING::from(work.title()), to.map(HSTRING::from));
        let doc = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(title.as_ptr()), lpszOutput: file.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())), ..Default::default() };
        let mut ok = StartDocW(dc, &doc) > 0;
        let mut n = 0;
        // Those a printer cannot count itself come one after the other
        'all: for _ in 0..if ok { wish.copies.div_ceil(can.copies.min(wish.copies).max(1)) } else { 0 } {
            for p in list { ok = StartPage(dc) > 0; if ok { draw(dc, &on, work, set, &sheet, &g, *p); ok = EndPage(dc) > 0; } n += 1; if !ok { break 'all; } if !tell(n) { ok = false; break 'all; } }
        }
        if ok { ok = EndDoc(dc) > 0; } else { AbortDoc(dc); }
        let _ = DeleteDC(dc);
        if ok { Ok(n) } else { Err("The printer did not take it".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Asks the printers of this PC. Prints nothing on paper: only one that writes files is used, and it is told where to.
    #[test]
    fn a_real_file() {
        let l = printers();
        println!("{l:?}");
        assert!(l.iter().filter(|p| p.main).count() <= 1);
        let Some(p) = l.iter().find(|p| p.file && p.name.contains("PDF")) else { return println!("no printer for files here") };
        let c = can(&p.name).unwrap();
        println!("{} papers, {} set, colour {}, both {}, {} copies", c.papers.len(), c.paper, c.colour, c.both, c.copies);
        let a4 = c.papers.iter().find(|p| p.name.starts_with("A4")).unwrap();
        assert!((a4.w - 210.0).abs() < 1.0 && (a4.h - 297.0).abs() < 1.0);
        let wish = Wish { paper: a4.id, wide: true, colour: true, sides: 1, copies: 1 };
        assert!(c.sheet(&wish).w > 290.0);
        let f = std::env::temp_dir().join(format!("antibloat-print-{}.pdf", std::process::id()));
        let text: String = (0..150).map(|n| format!("line {n}\n")).collect();
        let work = Work::Text { text: crate::notepad::text::Text::from(text.as_str()), title: "Test".into(), tab: 4 };
        let set = Set { margin: 18.0, fit: 0, many: 1, letters: 9.5, numbers: true, head: true, grey: false };
        let n = print(&p.name, &c, &wish, Some(&f), &work, &set, &[0, 2], |_| true).unwrap();
        for _ in 0..100 { if std::fs::read(&f).is_ok_and(|b| b.ends_with(b"%%EOF\r\n") || b.ends_with(b"%%EOF\n") || b.ends_with(b"%%EOF")) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
        let b = std::fs::read(&f).unwrap();
        let s = String::from_utf8_lossy(&b);
        println!("{n} pages, {} bytes", b.len());
        assert!(n == 2 && b.starts_with(b"%PDF") && s.matches("/MediaBox").count() >= 1, "{}", s.chars().take(300).collect::<String>());
        std::fs::remove_file(f).unwrap();
    }
}
