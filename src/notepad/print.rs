//! On paper, or as PDF through the printer of Windows for that. Black on white, whatever the window looks like.
use super::*;
use windows::Win32::{Storage::Xps::*, UI::Controls::Dialogs::*};

/// Rows as they fit on paper: the number of the line where it begins, and the text.
fn rows(t: &Text, wide: usize, tab: usize) -> Vec<(Option<usize>, String)> {
    let mut out = vec![];
    let mut at = 0;
    for n in 0..t.lines() {
        let b = t.body(at);
        at = t.after_line(at);
        let mut s = String::new();
        let mut col = 0;
        let mut first = true;
        for c in t.slice(b).chars() {
            let many = if c == '\t' { tab - col % tab } else { 1 };
            if col + many > wide { out.push((first.then_some(n + 1), std::mem::take(&mut s))); (first, col) = (false, 0); }
            if c == '\t' { s.extend(std::iter::repeat_n(' ', many)); } else if !c.is_control() { s.push(c); } else { continue; }
            col += many;
        }
        out.push((first.then_some(n + 1), s));
    }
    out
}
struct Paper { w: i32, h: i32, /** Points of the printer in an inch. */ dpi: (i32, i32), edge: (i32, i32) }
/// One page. `at`: from which row on. Gives back where the next one begins.
fn page(dc: HDC, p: &Paper, l: &[(Option<usize>, String)], at: usize, title: &str, n: usize, numbers: bool) -> usize {
    let px = |mm: f32, dpi: i32| (mm / 25.4 * dpi as f32) as i32;
    unsafe {
        let font = |pt: f32, weight: i32, face: &str| CreateFontW(-(pt / 72.0 * p.dpi.1 as f32) as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &HSTRING::from(face));
        let (code, head) = (font(9.5, 400, "Consolas"), font(9.0, 400, "Segoe UI"));
        let (left, top) = (px(18.0, p.dpi.0) - p.edge.0, px(16.0, p.dpi.1) - p.edge.1);
        let step = (9.5 * 1.32 / 72.0 * p.dpi.1 as f32) as i32;
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x606060));
        let old = SelectObject(dc, head.into());
        let u: Vec<u16> = title.encode_utf16().collect();
        let _ = TextOutW(dc, left, top, &u);
        let s: Vec<u16> = n.to_string().encode_utf16().collect();
        SetTextAlign(dc, TA_RIGHT);
        let _ = TextOutW(dc, p.w - left, top, &s);
        SetTextAlign(dc, TA_LEFT);
        SelectObject(dc, code.into());
        let mut z = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &[b'0' as u16; 5], &mut z);
        let wide = if numbers { z.cx + z.cx / 5 } else { 0 };
        let mut y = top + px(10.0, p.dpi.1);
        let mut i = at;
        while i < l.len() && y + step < p.h - top {
            if numbers && let Some(n) = l[i].0 { SetTextColor(dc, COLORREF(0x909090)); SetTextAlign(dc, TA_RIGHT); let s: Vec<u16> = n.to_string().encode_utf16().collect(); let _ = TextOutW(dc, left + z.cx, y, &s); SetTextAlign(dc, TA_LEFT); }
            SetTextColor(dc, COLORREF(0));
            let s: Vec<u16> = l[i].1.encode_utf16().collect();
            let _ = TextOutW(dc, left + wide, y, &s);
            y += step;
            i += 1;
        }
        SelectObject(dc, old);
        let _ = DeleteObject(code.into());
        let _ = DeleteObject(head.into());
        i.max(at + 1)
    }
}
/// How many characters fit beside each other.
fn wide(dc: HDC, p: &Paper, numbers: bool) -> usize {
    unsafe {
        let f = CreateFontW(-(9.5 / 72.0 * p.dpi.1 as f32) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Consolas"));
        let old = SelectObject(dc, f.into());
        let mut z = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &[b'0' as u16; 10], &mut z);
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
        let one = (z.cx as f32 / 10.0).max(1.0);
        let left = 18.0 / 25.4 * p.dpi.0 as f32 - p.edge.0 as f32;
        (((p.w as f32 - 2.0 * left) / one) as usize).saturating_sub(if numbers { 6 } else { 0 }).max(20)
    }
}
/// Asks Windows for a printer. Stays in Windows until somebody has chosen, so the view is not held meanwhile.
pub fn ask(h: HWND) {
    if crate::DRY { return; }
    let Some((text, title, numbers, tab)) = with(h, |n| { let s = n.sheet(); (s.text().clone(), s.title.clone(), n.numbers(), s.doc.indent.size.max(1)) }) else { return };
    let mut d = PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, hwndOwner: h, Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE, nCopies: 1, ..Default::default() };
    if !unsafe { PrintDlgW(&mut d) }.as_bool() { return; }
    let (dc, me) = (d.hDC.0 as isize, h.0 as isize);
    std::thread::spawn(move || unsafe {
        let dc = HDC(dc as _);
        let cap = |i| GetDeviceCaps(Some(dc), i);
        let p = Paper { w: cap(HORZRES), h: cap(VERTRES), dpi: (cap(LOGPIXELSX), cap(LOGPIXELSY)), edge: (cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY)) };
        let name = HSTRING::from(&title);
        let l = rows(&text, wide(dc, &p, numbers), tab);
        let mut ok = StartDocW(dc, &DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(name.as_ptr()), ..Default::default() }) > 0;
        let (mut at, mut n) = (0, 1);
        while ok && at < l.len() { ok = StartPage(dc) > 0; if ok { at = page(dc, &p, &l, at, &title, n, numbers); n += 1; ok = EndPage(dc) > 0; } }
        if ok { EndDoc(dc); } else { AbortDoc(dc); }
        let _ = DeleteDC(dc);
        win::post(HWND(me as _), PRINTED, ok as usize, n as isize - 1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breaks_long_lines() {
        let l = rows(&Text::from("one\n\tab\n12345678901\n"), 10, 4);
        assert_eq!(l, [(Some(1), "one".into()), (Some(2), "    ab".into()), (Some(3), "1234567890".into()), (None, "1".into()), (Some(4), "".into())]);
    }
    /// Pages on a picture instead of paper: all rows come, none twice, and there is ink on them.
    #[test]
    fn fills_pages() {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let (w, h) = (827, 1169);
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let b = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            SelectObject(dc, b.into());
            let p = Paper { w, h, dpi: (100, 100), edge: (0, 0) };
            let text: String = (0..200).map(|n| format!("line {n} with some words\n")).collect();
            let l = rows(&Text::from(text.as_str()), wide(dc, &p, true), 4);
            let (mut at, mut n) = (0, 0);
            while at < l.len() {
                let _ = PatBlt(dc, 0, 0, w, h, WHITENESS);
                let next = page(dc, &p, &l, at, "A title", n + 1, true);
                assert!(next > at);
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
                assert!(px.iter().filter(|p| (**p & 0xFF) < 80).count() > 200, "nothing on page {n}");
                (at, n) = (next, n + 1);
            }
            assert!((3..7).contains(&n), "{n} pages");
            let _ = DeleteDC(dc);
            let _ = DeleteObject(b.into());
        }
    }
}
