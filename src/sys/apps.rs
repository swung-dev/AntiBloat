//! Installed apps from the AppsFolder, and icons.
use super::media::Pixels;
use windows::{
    Win32::{
        Foundation::SIZE, Graphics::Gdi::*, Storage::EnhancedStorage::PKEY_Link_TargetParsingPath,
        System::Com::CoTaskMemFree,
        UI::Shell::*,
    },
    core::{HSTRING, Interface, PWSTR},
};

#[derive(Clone, Debug, PartialEq)]
pub struct App { pub id: String, pub name: String, /** Lower case path */ pub target: String, /** Index into `kinds::KINDS` */ pub kind: usize }

fn take(p: windows::core::Result<PWSTR>) -> String { p.map(|p| unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }

/// Needs COM. Some 10 ms, so not on the UI thread.
pub fn all() -> Vec<App> {
    let read = || -> windows::core::Result<Vec<App>> {
        unsafe {
            let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from("shell:AppsFolder"), None)?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut list = vec![];
            loop {
                let mut got = [const { None }; 32];
                let mut n = 0;
                let _ = items.Next(&mut got, Some(&mut n));
                if n == 0 { break; }
                for i in got.into_iter().flatten() {
                    let (id, name) = (take(i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)), take(i.GetDisplayName(SIGDN_NORMALDISPLAY)));
                    let target = i.cast::<IShellItem2>().and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath)).ok().map(|p| take(Ok(p))).unwrap_or_default().to_lowercase();
                    let l = name.to_lowercase();
                    if gone(&target) { continue; }
                    // Skip web links and uninstallers
                    if id.is_empty() || name.is_empty() || id.starts_with("http") || l.starts_with("uninstall ") || l.ends_with(" uninstall") || target.ends_with(".url") || target.ends_with(".chm") || target.ends_with(".html") { continue; }
                    list.push(App { id, name, target, kind: 0 });
                }
            }
            list.sort_by_key(|a| a.name.to_lowercase());
            list.dedup_by(|a, b| a.name == b.name && a.target == b.target);
            super::kinds::sort(&mut list);
            Ok(list)
        }
    };
    read().unwrap_or_else(|e| { crate::log(&format!("apps: {e}")); vec![] })
}

/// AppUserModelID or path -> what `picture_of` and `start` take
pub fn address(id: &str) -> String { if id.starts_with("own:") || id.contains(":\\") && std::path::Path::new(id).exists() { id.into() } else { format!("shell:AppsFolder\\{id}") } }

/// Target deleted. An unplugged drive doesn't count.
fn gone(target: &str) -> bool {
    let p = std::path::Path::new(target);
    target.get(1..3) == Some(":\\") && matches!(p.try_exists(), Ok(false)) && p.ancestors().last().is_some_and(|d| d.exists())
}

/// Version info string
pub fn told(exe: &str, what: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let name = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&name, None);
        if n == 0 { return None; }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&name, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(b.as_ptr() as _, windows::core::w!("\\VarFileInfo\\Translation"), &mut p, &mut l).as_bool() || l < 4 { return None; }
        let (lang, page) = (*(p as *const u16), *(p as *const u16).add(1));
        VerQueryValueW(b.as_ptr() as _, &HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{page:04x}\\{what}")), &mut p, &mut l).as_bool().then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, l as usize)).trim_end_matches('\0').trim().to_string()).filter(|s| !s.is_empty())
    }
}
/// "DiscordCanary" -> "Discord Canary"
pub fn spaced(stem: &str) -> String {
    let c: Vec<char> = stem.chars().map(|c| if matches!(c, '_' | '-') { ' ' } else { c }).collect();
    let mut s = String::new();
    for (i, ch) in c.iter().enumerate() { if i > 0 && ch.is_uppercase() && c[i - 1].is_lowercase() { s.push(' '); } s.push(*ch); }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut l = s.chars();
    l.next().map(|f| f.to_uppercase().collect::<String>() + l.as_str()).unwrap_or(s)
}
/// Display name for programs outside the app list
pub fn name_of(exe: &str) -> String {
    let p = std::path::Path::new(exe);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| exe.to_string());
    let good = |s: &String| s.chars().count() <= 32 && !s.to_lowercase().ends_with(".exe") && !s.contains("Operating System") && !s.starts_with("Microsoft®");
    let plain = |s: String| s.replace(['®', '™'], "").trim().to_string();
    told(exe, "FileDescription").map(plain).filter(good).or_else(|| told(exe, "ProductName").map(plain).filter(good)).unwrap_or_else(|| spaced(&stem))
}

/// Bundled icons, generated by assets/icons.py
fn own(name: &str, size: i32) -> Option<Pixels> {
    if let Some(n) = name.strip_prefix("folder-").and_then(|n| n.parse().ok()) { return Some(crate::files::tint::picture(n, size.clamp(8, 256) as u32)); }
    let b: &[u8] = match name { "files" => include_bytes!("../../assets/files.ico"), "folder" => include_bytes!("../../assets/folder.ico"), "view" => include_bytes!("../../assets/view.ico"), "tasks" => include_bytes!("../../assets/tasks.ico"), "notepad" => include_bytes!("../../assets/notepad.ico"), _ => return None };
    let number = |at: usize, n: usize| b[at..at + n].iter().rev().fold(0, |a, v| a << 8 | *v as usize);
    // Smallest size that is large enough. 0 means 256.
    let l: Vec<(i32, usize, usize)> = (0..number(4, 2)).map(|n| 6 + 16 * n).map(|e| (if b[e] == 0 { 256 } else { b[e] as i32 }, number(e + 12, 4), number(e + 8, 4))).collect();
    let (w, at, long) = l.iter().find(|f| f.0 >= size).or(l.last())?;
    super::media::picture(&b[*at..at + long], size.min(*w) as u32).ok()
}
/// `size` in physical pixels
pub fn picture_of(address: &str, size: i32) -> Option<Pixels> {
    if let Some((how, rest)) = address.split_once('|') {
        let ink = |s: Option<&str>| s.and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
        let mut p = how.split(':');
        return match p.next() {
            Some("one") => { let (low, high) = (ink(p.next()), ink(p.next())); picture_of(rest, size).map(|p| one_colour(p, low, high)) }
            Some(how @ ("pixel" | "vga" | "mono")) => picture_of(rest, size).and_then(|p| in_pixels(p, size, how)),
            _ => { let back = ink(p.next()); picture_of(rest, size).and_then(|p| on_tile(p, size, back)) }
        };
    }
    if let Some(name) = address.strip_prefix("own:") { return own(name, size); }
    unsafe {
        // "view:" prefix: prefer a thumbnail
        let (address, how) = match address.strip_prefix("view:") { Some(a) => (a.split_once(':').map_or(a, |a| a.1), SIIGBF_RESIZETOFIT), None => (address, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK) };
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(address), None).ok()?;
        // Store apps don't report an icon index, but always have one
        if address.starts_with("shell:AppsFolder") && !address.contains('!') && nothing_of_its_own(&f) { return None; }
        let b = f.GetImage(SIZE { cx: size, cy: size }, how).ok()?;
        let p = pixels(b);
        let _ = DeleteObject(b.into());
        p
    }
}

/// Maps brightness to a gradient between two colours
fn one_colour(mut p: Pixels, low: u32, high: u32) -> Pixels {
    let light = |d: &[u8]| if d[3] == 0 { 0.0 } else { (d[2] as f32 * 0.3 + d[1] as f32 * 0.59 + d[0] as f32 * 0.11) / d[3] as f32 };
    let (mut min, mut max) = (1.0f32, 0.0f32);
    for d in p.data.chunks_exact(4).filter(|d| d[3] > 200) { let l = light(d); (min, max) = (min.min(l), max.max(l)); }
    let span = max - min;
    for d in p.data.chunks_exact_mut(4) {
        let l = if span > 0.12 { ((light(d) - min) / span).clamp(0.0, 1.0) } else { 0.8 };
        let a = d[3] as f32 / 255.0;
        for (k, s) in [0u32, 8, 16].into_iter().enumerate() { let (x, y) = ((low >> s & 255) as f32, (high >> s & 255) as f32); d[k] = ((x + (y - x) * (0.18 + 0.82 * l)) * a).round().min(d[3] as f32) as u8; }
    }
    p
}
/// Icons as old screens showed them: large pixels, and few colours that are mixed by a pattern
fn in_pixels(p: Pixels, size: i32, how: &str) -> Option<Pixels> {
    const VGA: [[f32; 3]; 16] = [[0.0, 0.0, 0.0], [0.0, 0.0, 170.0], [0.0, 170.0, 0.0], [0.0, 170.0, 170.0], [170.0, 0.0, 0.0], [170.0, 0.0, 170.0], [170.0, 85.0, 0.0], [170.0, 170.0, 170.0], [85.0, 85.0, 85.0], [85.0, 85.0, 255.0], [85.0, 255.0, 85.0], [85.0, 255.0, 255.0], [255.0, 85.0, 85.0], [255.0, 85.0, 255.0], [255.0, 255.0, 85.0], [255.0, 255.0, 255.0]];
    const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    let n = size.max(8) as u32;
    let k = ((n as f32 / if how == "pixel" { 32.0 } else { 26.0 }).round() as u32).max(1);
    let m = n.div_ceil(k);
    let s = crate::viewer::picture::smaller((p.w, p.h, &p.data), m, m)?;
    let at = |x: u32, y: u32| { let i = ((y * m + x) * 4) as usize; let d = &s.data[i..i + 4]; let a = d[3] as f32 / 255.0; (if a > 0.0 { [d[2] as f32 / a, d[1] as f32 / a, d[0] as f32 / a] } else { [0.0; 3] }, a) };
    let mut small = vec![[0u8; 4]; (m * m) as usize];
    for y in 0..m { for x in 0..m {
        let (c, a) = at(x, y);
        if a < 0.5 { continue; }
        let t = (B[(y % 4 * 4 + x % 4) as usize] + 0.5) / 16.0 - 0.5;
        let to = match how {
            "pixel" => c.map(|v| ((v / 51.0 + t * 0.35).round() * 51.0).clamp(0.0, 255.0)),
            "vga" => { let c = c.map(|v| v + t * 72.0); *VGA.iter().min_by(|a, b| { let d = |q: &[f32; 3]| (q[0] - c[0]).powi(2) * 0.30 + (q[1] - c[1]).powi(2) * 0.59 + (q[2] - c[2]).powi(2) * 0.11; d(a).total_cmp(&d(b)) })? }
            _ => { let edge = x == 0 || y == 0 || x + 1 == m || y + 1 == m || [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().any(|(x, y)| at(*x, *y).1 < 0.5); let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11; [if !edge && l / 255.0 > t * 0.8 + 0.5 { 255.0 } else { 0.0 }; 3] }
        };
        small[(y * m + x) as usize] = [to[2] as u8, to[1] as u8, to[0] as u8, 255];
    } }
    Some(Pixels { w: n, h: n, data: (0..n * n).flat_map(|i| small[(i / n / k * m + i % n / k) as usize]).collect() })
}
/// Smaller icon on a rounded tile
fn on_tile(p: Pixels, size: i32, back: u32) -> Option<Pixels> {
    let n = size.max(8) as u32;
    let k = (n as f32 * 0.70).round() as u32;
    let p = crate::viewer::picture::smaller((p.w, p.h, &p.data), k, k)?;
    let (round, half) = (n as f32 * 0.24, n as f32 / 2.0);
    let off = (n - k) / 2;
    let mut data = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            // Signed distance to the tile
            let (dx, dy) = (((x as f32 + 0.5 - half).abs() - (half - round)).max(0.0), ((y as f32 + 0.5 - half).abs() - (half - round)).max(0.0));
            let a = (round - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            let i = ((y * n + x) * 4) as usize;
            let icon = if x >= off && y >= off && x < off + k && y < off + k { let j = (((y - off) * k + x - off) * 4) as usize; [p.data[j], p.data[j + 1], p.data[j + 2], p.data[j + 3]] } else { [0; 4] };
            let rest = 1.0 - icon[3] as f32 / 255.0;
            for (c, s) in [0u32, 8, 16].into_iter().enumerate() { data[i + c] = ((icon[c] as f32 + (back >> s & 255) as f32 * rest) * a).round().min(255.0) as u8; }
            data[i + 3] = (a * 255.0).round() as u8;
        }
    }
    Some(Pixels { w: n, h: n, data })
}

/// Generic icon for unknown files
unsafe fn nothing_of_its_own(f: &IShellItemImageFactory) -> bool {
    unsafe {
        let Ok(id) = SHGetIDListFromObject(f) else { return false };
        let mut i = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(windows::core::PCWSTR(id as _), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_PIDL | SHGFI_SYSICONINDEX) != 0;
        CoTaskMemFree(Some(id as _));
        ok && [SIID_DOCNOASSOC, SIID_APPLICATION].into_iter().any(|s| { let mut x = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() }; SHGetStockIconInfo(s, SHGSI_SYSICONINDEX, &mut x).is_ok() && x.iSysImageIndex == i.iIcon })
    }
}

/// Without an alpha channel the bitmap is opaque
pub fn pixels(b: HBITMAP) -> Option<Pixels> {
    unsafe {
        let mut i = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _)) == 0 || i.bmWidth <= 0 || i.bmHeight <= 0 || i.bmWidth > 1024 { return None; }
        let (w, h) = (i.bmWidth, i.bmHeight);
        let mut data = vec![0u8; (w * h * 4) as usize];
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(data.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 { return None; }
        if data.chunks_exact(4).all(|p| p[3] == 0) { data.chunks_exact_mut(4).for_each(|p| p[3] = 255); }
        // Colour above alpha: not premultiplied
        if data.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]) { data.chunks_exact_mut(4).for_each(|p| for c in 0..3 { p[c] = (p[c] as u32 * p[3] as u32 / 255) as u8; }); }
        Some(Pixels { w: w as u32, h: h as u32, data })
    }
}

/// HICON of another process
pub fn from_icon(icon: windows::Win32::UI::WindowsAndMessaging::HICON, size: i32) -> Option<Pixels> {
    use windows::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx};
    unsafe {
        let dc = CreateCompatibleDC(None);
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let b = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(dc, b.into());
        let ok = DrawIconEx(dc, 0, 0, icon, size, size, 0, None, DI_NORMAL).is_ok();
        SelectObject(dc, old);
        let empty = std::slice::from_raw_parts(bits as *const u8, (size * size * 4) as usize).iter().all(|b| *b == 0);
        let p = if ok && !empty { pixels(b) } else { None };
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        p
    }
}

/// Taskbar pins, for the first start
pub fn windows_pins(apps: &[App]) -> Vec<String> {
    use super::reg::{self, Root};
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    // From the Favorites value, because the folder also contains old shortcuts
    let block = reg::read(Root::User, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites").map(|r| r.data).unwrap_or_default();
    let place = |s: &str| { let n: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect(); block.windows(n.len()).position(|w| w == n) };
    let mut found: Vec<(usize, String)> = apps.iter().filter_map(|a| place(&a.id).map(|p| (p, a.id.clone()))).collect();
    for l in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lnk")) {
        let Some(at) = place(&l.file_name().unwrap_or_default().to_string_lossy()) else { continue };
        let name = l.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let target = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(l.as_os_str()), None).and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath)) };
        let target = target.ok().map(|p| take(Ok(p))).unwrap_or_default().to_lowercase();
        if let Some(a) = apps.iter().find(|a| a.name.to_lowercase() == name).or_else(|| apps.iter().find(|a| !target.is_empty() && a.target == target)) { found.push((at, a.id.clone())); }
    }
    found.sort();
    let mut pins: Vec<String> = vec![];
    for (_, id) in found { if !pins.contains(&id) { pins.push(id); } }
    if pins.is_empty() { pins.extend(apps.iter().filter(|a| a.id == "Microsoft.Windows.Explorer").map(|a| a.id.clone())); }
    pins
}

/// Start pins through Export-StartLayout. Takes a second, so only once.
pub fn start_pins(apps: &[App]) -> Option<Vec<String>> {
    use std::os::windows::process::CommandExt;
    let file = std::env::temp_dir().join(format!("antibloat-start-{}.json", std::process::id()));
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let _ = std::process::Command::new(exe).args(["-NoProfile", "-NonInteractive", "-Command", "Export-StartLayout -Path $env:AB_FILE"]).env("AB_FILE", &file).creation_flags(0x0800_0000).status();
    let t = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    let v: serde_json::Value = serde_json::from_str(t?.trim_start_matches('\u{feff}')).ok()?;
    let mut l = vec![];
    for p in v["pinnedList"].as_array()? {
        let id = p["packagedAppId"].as_str().or(p["desktopAppId"].as_str());
        let name = p["desktopAppLink"].as_str().and_then(|s| s.rsplit(['\\', '/']).next()).map(|s| s.trim_end_matches(".lnk").to_lowercase());
        if let Some(a) = apps.iter().find(|a| id.is_some_and(|i| a.id.eq_ignore_ascii_case(i)) || name.as_ref().is_some_and(|n| a.name.to_lowercase() == *n)) { l.push(a.id.clone()); }
    }
    Some(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_pictures() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        for (size, want) in [(16, 16), (17, 17), (33, 33), (256, 256), (400, 256)] { for n in ["own:files", "own:folder", "own:view", "own:tasks", "own:notepad"] { let p = super::picture_of(n, size).unwrap(); assert!(p.w == want && p.data.iter().any(|b| *b > 0), "{n} {size}"); } }
        assert!(super::picture_of("own:nothing", 16).is_none());
    }
    #[test]
    fn dead_shortcuts() {
        assert!(super::gone(r"c:\windows\no such program.exe"));
        for ok in [r"c:\windows\explorer.exe", "", "microsoft.windows.explorer", r"\\server\share\x.exe", r"b:\unplugged\x.exe"] { assert!(!super::gone(ok), "{ok}"); }
    }
    #[test]
    fn names_people_know() {
        assert_eq!(spaced("DiscordCanary"), "Discord Canary");
        assert_eq!(spaced("my_tool-two"), "My tool two");
        assert_eq!(spaced("VLC"), "VLC");
        let n = name_of(r"C:\Windows\System32\cmd.exe");
        assert_eq!(n, "Windows Command Processor");
        assert_eq!(name_of(r"C:\nowhere\SomeGame.exe"), "Some Game");
    }
    #[test]
    fn finds_apps_and_icons() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let t = std::time::Instant::now();
        let a = all();
        println!("{} apps in {:?}, pins {:?}, Start {:?}", a.len(), t.elapsed(), windows_pins(&a), start_pins(&a));
        assert!(a.len() > 10 && a.iter().any(|a| a.id == "Microsoft.Windows.Explorer"));
        let p = picture_of(&address("Microsoft.Windows.Explorer"), 48).unwrap();
        assert!(p.w >= 48 && p.data.iter().any(|b| *b != 0));
    }
}
