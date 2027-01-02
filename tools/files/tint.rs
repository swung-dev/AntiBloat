//! Folder colours through desktop.ini, so Explorer shows them too.
use crate::{sys::media::Pixels, ui::draw::*};
use std::path::{Path, PathBuf};
use windows::{Win32::UI::Shell::*, core::{HSTRING, PWSTR}};

/// Name, front, back
pub const COLORS: [(&str, u32, u32); 8] = [("Red", 0xF0625F, 0xB93B3B), ("Orange", 0xF59B45, 0xC26F1E), ("Yellow", 0xF2CB4B, 0xC49A1C), ("Green", 0x57B96F, 0x33864A), ("Teal", 0x3FB6B2, 0x22807D), ("Blue", 0x4C8DFF, 0x2A5FC2), ("Violet", 0xA47BF0, 0x7349C4), ("Pink", 0xF07FB4, 0xBF4C84)];
fn home() -> PathBuf { if crate::DRY { std::env::temp_dir().join(format!("hyper-tints-{}", std::process::id())) } else { crate::config::home().join("folders") } }
fn file(n: usize) -> PathBuf { home().join(format!("{}.ico", COLORS[n].0.to_lowercase())) }

pub fn picture(n: usize, size: u32) -> Pixels {
    let (_, front, back) = COLORS[n.min(COLORS.len() - 1)];
    let mut s = Surface::default();
    s.size(size as i32, size as i32);
    let k = size as f32 / 32.0;
    s.draw(k, |c| {
        c.round(rect(2.0, 5.5, 13.5, 9.0), 2.6, Color(back, 1.0));
        c.round(rect(2.0, 8.0, 28.0, 19.0), 2.6, Color(back, 1.0));
        if size > 20 { c.round(rect(4.5, 10.0, 23.0, 8.0), 1.4, Color(0xFFFFFF, 0.85)); }
        c.round(rect(2.0, 12.0, 28.0, 15.5), 2.6, Color(front, 1.0));
        if size > 20 { c.round(rect(2.0, 12.0, 28.0, 1.0), 0.5, Color(0xFFFFFF, 0.28)); }
    });
    Pixels { w: size, h: size, data: s.pixels() }
}
/// ICO with uncompressed 32 bit images, which every program can read
fn icon(n: usize) -> Vec<u8> {
    const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
    let mut head = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut body: Vec<u8> = vec![];
    for s in SIZES {
        let p = picture(n, s);
        let mask = (s.div_ceil(32) * 4 * s) as usize;
        let long = 40 + p.data.len() + mask;
        head.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        head.extend((long as u32).to_le_bytes());
        head.extend(((6 + 16 * SIZES.len() + body.len()) as u32).to_le_bytes());
        body.extend(40u32.to_le_bytes());
        body.extend((s as i32).to_le_bytes());
        body.extend((s as i32 * 2).to_le_bytes()); // the picture and its mask
        body.extend([1, 0, 32, 0]);
        body.extend([0u8; 24]);
        // Bottom-up, straight alpha
        for row in p.data.chunks_exact(s as usize * 4).rev() { for x in row.chunks_exact(4) { let a = x[3] as u32; let f = |v: u8| (v as u32 * 255).checked_div(a).unwrap_or(0).min(255) as u8; body.extend([f(x[0]), f(x[1]), f(x[2]), x[3]]); } }
        body.extend(std::iter::repeat_n(0u8, mask));
    }
    head.extend(body);
    head
}
/// Only read for folders with the system or read-only attribute
pub fn of(p: &Path) -> Option<u8> {
    let b = std::fs::read(p.join("desktop.ini")).ok()?;
    let t = if b.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&b).to_string() };
    let l = t.lines().find(|l| l.to_lowercase().starts_with("iconresource") || l.to_lowercase().starts_with("iconfile"))?.to_lowercase();
    if !l.contains("hyper") { return None; }
    COLORS.iter().position(|c| l.contains(&format!("\\{}.ico", c.0.to_lowercase()))).map(|n| n as u8)
}
/// `None`: remove the colour
pub fn set(p: &Path, n: Option<usize>) -> Result<(), String> {
    if crate::DRY && !(p.starts_with(std::env::temp_dir()) && p.to_string_lossy().contains("hyper-")) { return Err("not in a test".into()); }
    // Leave folders alone that have someone else's icon
    if of(p).is_none() && let Ok(b) = std::fs::read(p.join("desktop.ini")) && String::from_utf8_lossy(&b).replace('\0', "").to_lowercase().contains("iconresource") { return Err("This folder has a picture of its own already".into()); }
    let path = match n { Some(n) => { let f = file(n); if !f.exists() { std::fs::create_dir_all(home()).and_then(|_| std::fs::write(&f, icon(n))).map_err(|e| e.to_string())?; } f.to_string_lossy().to_string() } None => String::new() };
    let mut w: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let mut s = SHFOLDERCUSTOMSETTINGS { dwSize: size_of::<SHFOLDERCUSTOMSETTINGS>() as u32, dwMask: FCSM_ICONFILE, pszIconFile: PWSTR(w.as_mut_ptr()), cchIconFile: 0, iIconIndex: 0, ..Default::default() };
    unsafe { SHGetSetFolderCustomSettings(&mut s, &HSTRING::from(p), FCS_FORCEWRITE) }.map_err(|e| e.message())?;
    if n.is_none() { tidy(p); }
    Ok(())
}
/// Windows leaves an empty file behind. If nobody else has written anything into it, the folder is again as it was.
fn tidy(p: &Path) {
    use windows::Win32::Storage::FileSystem::*;
    let f = p.join("desktop.ini");
    let Ok(b) = std::fs::read(&f) else { return };
    if !String::from_utf8_lossy(&b).replace('\0', "").trim_start_matches('\u{FFFD}').lines().all(|l| matches!(l.trim().to_lowercase().as_str(), "" | "[.shellclassinfo]" | "iconresource=,0" | "iconfile=" | "iconindex=0")) { return; }
    unsafe {
        let _ = SetFileAttributesW(&HSTRING::from(f.as_path()), FILE_ATTRIBUTE_NORMAL);
        if std::fs::remove_file(&f).is_err() { return; }
        let h = HSTRING::from(p);
        let a = GetFileAttributesW(&h);
        if a != INVALID_FILE_ATTRIBUTES { let _ = SetFileAttributesW(&h, FILE_FLAGS_AND_ATTRIBUTES(a & !(FILE_ATTRIBUTE_READONLY.0 | FILE_ATTRIBUTE_SYSTEM.0))); }
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(h.as_ptr() as _), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_colour_and_back() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let d = std::env::temp_dir().join(format!("hyper-tint-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(of(&d), None);
        set(&d, Some(3)).unwrap();
        assert_eq!(of(&d), Some(3), "{:?}", std::fs::read_to_string(d.join("desktop.ini")));
        set(&d, Some(5)).unwrap();
        assert_eq!(of(&d), Some(5));
        let i = crate::sys::apps::picture_of(&file(5).to_string_lossy(), 48).unwrap();
        assert!(i.w >= 40 && i.data.chunks_exact(4).any(|p| p[3] == 255 && p[0] > 200 && p[2] < 120), "blue");
        set(&d, None).unwrap();
        assert!(of(&d).is_none() && !d.join("desktop.ini").exists() && !std::fs::metadata(&d).unwrap().permissions().readonly(), "as it was before");
        std::fs::write(d.join("desktop.ini"), "[.ShellClassInfo]\r\nIconResource=C:\\other.ico,0\r\n").ok();
        assert!(set(Path::new(r"C:\Windows"), Some(1)).is_err());
        let _ = crate::monkey::hidden("attrib").args(["-r", "-s", "-h"]).arg(d.join("desktop.ini")).status();
        std::fs::remove_dir_all(&d).unwrap();
        let _ = std::fs::remove_dir_all(home());
    }
}
