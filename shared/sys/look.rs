//! Applies light or dark mode to Windows and inverts the wallpaper to match. Previous values are saved and restored on exit.
use super::{reg::{self, Raw, Root}};
use crate::config::{self, cfg};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Mutex};
use windows::{
    Win32::{Foundation::*, Graphics::Imaging::*, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}},
    core::{HSTRING, PWSTR, w},
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const VALUES: [&str; 2] = ["AppsUseLightTheme", "SystemUsesLightTheme"];

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
struct Before { values: Option<[Option<Raw>; 2]>, /** Monitor -> original picture */ pictures: BTreeMap<String, String>, #[serde(skip_serializing_if = "Option::is_none")] pointers: Option<super::pointers::Before> }

fn note() -> PathBuf { config::home().join("before.json") }
fn load() -> Before { std::fs::read_to_string(note()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn save(b: &Before) -> bool {
    if *b == Before::default() { let _ = std::fs::remove_file(note()); return true; }
    let _ = std::fs::create_dir_all(config::home());
    config::write_whole(&note(), serde_json::to_string(b).unwrap_or_default().as_bytes()).is_ok()
}
fn ours(p: &str) -> bool { Path::new(p).parent().is_some_and(|d| d == config::home()) }

static ONE: Mutex<()> = Mutex::new(()); // changes one after another, however fast somebody clicks

/// On a thread, large wallpapers take a moment
pub fn apply() {
    let c = cfg();
    let (theme, apps, picture) = (c.get("theme").to_string(), c.on("look_apps"), c.on("look_wallpaper"));
    let dark = crate::ui::dark();
    let auto = super::walls::on().then(|| super::walls::files(dark));
    let paint = (c.wall_kind() != "own" || auto.is_some()).then(|| {
        let i = crate::ui::wall::inks(dark);
        (if auto.is_some() { "planet".to_string() } else if c.get("wall") == "template" { format!("template-{}", c.get("design")) } else { c.get("wall").to_string() }, c.wall_seed, i)
    });
    std::thread::spawn(move || {
        let _one = ONE.lock();
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // Theme "system": don't change anything
        let light = match theme.as_str() { "light" | "dark" | "time" => Some(!dark), _ => None };
        let mut b = load();
        match light.filter(|_| apps) { Some(l) => colours(&mut b, l), None => colours_back(&mut b) }
        let r = if let Some(files) = auto.filter(|f| !f.is_empty()) { put(&mut b, &mut |n, _, _| Ok(files[n % files.len()].clone())) } else if let Some((kind, seed, inks)) = paint { painted(&mut b, &kind, seed, inks) } else {
            // Restore the user's picture before inverting it
            let first = if painted_now() { pictures_back(&mut b) } else { Ok(()) };
            first.and_then(|_| if light == Some(true) && picture { flip(&mut b) } else { pictures_back(&mut b) })
        };
        if let Err(e) = r { crate::log(&format!("wallpaper: {e}")); } else { super::walls::tidy(); }
        unsafe { CoUninitialize(); }
    });
}
/// The mouse pointers as they are chosen. They stay when the desktop ends. On a thread
pub fn pointers() {
    if crate::DRY { return; }
    let look = super::pointers::Look::chosen();
    std::thread::spawn(move || {
        let _one = ONE.lock();
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        point(&mut load(), &look);
        crate::ui::draw::leave();
        unsafe { CoUninitialize(); }
    });
}
/// Those that were there before. When the program is removed. Blocks until done
pub fn pointers_back() { let _one = ONE.lock(); let mut b = load(); let mut p = b.pointers.take(); super::pointers::back(&mut p, |p| { let mut n = load(); n.pointers = p.clone(); save(&n) }); }
/// Blocks until done
pub fn restore() {
    super::consoles::restore();
    if !note().exists() { return; }
    let _ = std::thread::spawn(|| {
        let _one = ONE.lock();
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let mut b = load();
        colours_back(&mut b);
        if let Err(e) = pictures_back(&mut b) { crate::log(&format!("wallpaper back: {e}")); }
        unsafe { CoUninitialize(); }
    }).join();
}

fn point(b: &mut Before, look: &super::pointers::Look) { let mut p = b.pointers.take(); super::pointers::set(look, &mut p, |p| { let mut n = load(); n.pointers = p.clone(); save(&n) }); b.pointers = p; }
fn colours(b: &mut Before, light: bool) {
    let want = Raw::dword(light as u32);
    let now = VALUES.map(|v| reg::read(Root::User, KEY, v));
    if now.iter().all(|n| n.as_ref() == Some(&want)) { return; }
    if b.values.is_none() { b.values = Some(now); if !save(b) { return; } }
    for v in VALUES { let _ = reg::write(Root::User, KEY, v, &want); }
    tell();
}
fn colours_back(b: &mut Before) {
    let Some(old) = b.values.take() else { return };
    for (v, o) in VALUES.iter().zip(&old) { let _ = match o { Some(r) => reg::write(Root::User, KEY, v, r).map(|_| ()), None => reg::remove(Root::User, KEY, v) }; }
    save(b);
    tell();
}
/// WM_SETTINGCHANGE "ImmersiveColorSet"
fn tell() { unsafe { let mut r = 0; SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 300, Some(&mut r)); } }

fn take(p: windows::core::Result<PWSTR>) -> String { p.map(|p| unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }
fn screens(d: &IDesktopWallpaper) -> Vec<(String, String)> {
    unsafe {
        (0..d.GetMonitorDevicePathCount().unwrap_or(0)).filter_map(|i| {
            let id = take(d.GetMonitorDevicePathAt(i));
            // Fails for disconnected monitors
            if id.is_empty() || d.GetMonitorRECT(&HSTRING::from(&id)).is_err() { return None; }
            let p = take(d.GetWallpaper(&HSTRING::from(&id)));
            Some((id, p))
        }).collect()
    }
}

/// TranscodedWallpaper is overwritten on every change
fn copied(p: &str) -> bool { p.to_lowercase().contains(r"\microsoft\windows\themes\transcoded") }
/// Original file of the current wallpaper. If only the transcoded copy exists, it is saved first.
fn source(now: &str, id: &str, one: bool) -> std::io::Result<String> {
    if !copied(now) { return Ok(now.into()); }
    if one && let Some(s) = reg::string(Root::User, r"Control Panel\Desktop", "WallPaper") && !copied(&s) && !ours(&s) && Path::new(&s).is_file() { return Ok(s); }
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    let to = config::home().join("own").join(format!("{:016x}.jpg", h.finish()));
    std::fs::create_dir_all(to.parent().unwrap())?;
    std::fs::copy(now, &to)?;
    Ok(to.display().to_string())
}

/// Setting a picture would end a slideshow or Spotlight
pub fn moving_pictures() -> bool { matches!(reg::user_dword(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers", "BackgroundType"), Some(2 | 3)) }
const PAINTED: &str = "painted-";
fn is_painted(p: &str) -> bool { ours(p) && Path::new(p).file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with(PAINTED) || n.starts_with(super::walls::PICKED) }) }
fn painted_now() -> bool { unsafe { CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) }.is_ok_and(|d| screens(&d).iter().any(|s| is_painted(&s.1))) }
/// One picture per screen in its native size
fn painted(b: &mut Before, kind: &str, seed: u32, inks: crate::ui::wall::Inks) -> windows::core::Result<()> {
    let mut keep = vec![];
    put(b, &mut |_, w, h| {
        let to = config::home().join(format!("{PAINTED}{kind}-{seed}-{w}x{h}-{:06x}{}.jpg", inks.light, if inks.white { "-white" } else { "" }));
        if !to.exists() { let p = match kind.strip_prefix("template-") { Some(_) => crate::ui::scenery::paint(w, h, !inks.white), None => crate::ui::wall::paint(kind, w, h, seed, inks) }; let _ = std::fs::create_dir_all(config::home()); crate::viewer::picture::save((p.w, p.h, &p.data), &to)?; }
        keep.push(to.clone());
        Ok(to)
    })?;
    for old in std::fs::read_dir(config::home()).into_iter().flatten().flatten() { let p = old.path(); if old.file_name().to_string_lossy().starts_with(PAINTED) && !keep.contains(&p) { let _ = std::fs::remove_file(p); } }
    crate::ui::wall::rest(); // or the driver of the graphics card stays in memory
    crate::trim();
    crate::ui::draw::leave();
    Ok(())
}
/// `file`: screen index and size -> path. The user's picture is saved first.
fn put(b: &mut Before, file: &mut dyn FnMut(usize, u32, u32) -> windows::core::Result<PathBuf>) -> windows::core::Result<()> {
    if moving_pictures() { return Ok(()); }
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let all = screens(&d);
        let one = all.iter().all(|s| s.1 == all[0].1);
        for (n, (id, now)) in all.iter().enumerate() {
            let r = d.GetMonitorRECT(&HSTRING::from(id))?;
            let to = file(n, (r.right - r.left).clamp(1, 7680) as u32, (r.bottom - r.top).clamp(1, 4320) as u32)?;
            if Path::new(now) == to { continue; }
            if !ours(now) { let own = if now.is_empty() || !Path::new(now).exists() { String::new() } else { source(now, id, one)? }; b.pictures.insert(id.clone(), own); if !save(b) { return Err(E_FAIL.into()); } }
            d.SetWallpaper(&HSTRING::from(id), &HSTRING::from(to.as_os_str()))?;
        }
    }
    Ok(())
}
pub fn path_on(s: &crate::ui::win::Screen) -> Option<String> { let d: IDesktopWallpaper = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok()?; screens(&d).into_iter().find(|x| unsafe { d.GetMonitorRECT(&HSTRING::from(&x.0)) }.is_ok_and(|r| r == s.all)).map(|x| x.1).filter(|p| !p.is_empty()) }
pub fn path_of_main() -> Option<String> { let d: IDesktopWallpaper = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok()?; screens(&d).into_iter().find(|s| unsafe { d.GetMonitorRECT(&HSTRING::from(&s.0)) }.is_ok_and(|r| r.left == 0 && r.top == 0)).map(|s| s.1).filter(|p| !p.is_empty()) }
/// Blurred wallpapers and the accent colour. Slow, call it on a thread.
pub fn glass() -> (Vec<(RECT, crate::sys::media::Pixels)>, Option<u32>) {
    use crate::{sys::media::Pixels, ui::{draw::{Image, tint}, ground::blur}, viewer::picture};
    let (mut l, mut color) = (vec![], None);
    unsafe {
        let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) else { return (l, color) };
        let stretch = d.GetPosition().is_ok_and(|p| p == DWPOS_STRETCH);
        for (id, path) in screens(&d) {
            let Ok(r) = d.GetMonitorRECT(&HSTRING::from(&id)) else { continue };
            let (sw, sh) = ((r.right - r.left).max(1) as f32, (r.bottom - r.top).max(1) as f32);
            let (w, h) = (480u32, ((480.0 * sh / sw) as u32).clamp(8, 1200));
            let file = picture::read(Path::new(&path)).ok().and_then(|p| p.film.into_iter().next()).map(|f| f.0);
            let mut p = match file {
                Some(p) => {
                    // Same crop as DWPOS_FILL
                    let k = if stretch { (w as f32 / p.w as f32, h as f32 / p.h as f32) } else { let k = (w as f32 / p.w as f32).max(h as f32 / p.h as f32); (k, k) };
                    let (zw, zh) = (((p.w as f32 * k.0).round() as u32).max(w), ((p.h as f32 * k.1).round() as u32).max(h));
                    let Some(z) = picture::smaller((p.w, p.h, &p.data), zw, zh) else { continue };
                    let (x, y) = ((zw - w) / 2, (zh - h) / 2);
                    let data = (0..h).flat_map(|n| { let a = (((n + y) * zw + x) * 4) as usize; z.data[a..a + w as usize * 4].iter().copied() }).collect();
                    Pixels { w, h, data }
                }
                None => { let c = d.GetBackgroundColor().unwrap_or_default().0; Pixels { w, h, data: [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255].repeat((w * h) as usize) } }
            };
            if color.is_none() { color = tint(&Image::new(p.w, p.h, p.data.clone())).map(|c| c.0); }
            blur(&mut p, 13);
            l.push((r, p));
        }
    }
    (l, color)
}

fn flip(b: &mut Before) -> windows::core::Result<()> {
    if moving_pictures() { return Ok(()); }
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let all = screens(&d);
        // Keep it one setting if all screens have the same picture
        let one = all.iter().all(|s| s.1 == all[0].1);
        for (id, now) in all {
            if ours(&now) || now.is_empty() || !Path::new(&now).exists() { continue; }
            let own = source(&now, &id, one)?;
            let new = turned(&own)?;
            b.pictures.insert(id.clone(), own);
            if !save(b) { return Err(E_FAIL.into()); }
            if one { d.SetWallpaper(None, &HSTRING::from(new.as_os_str()))?; } else { d.SetWallpaper(&HSTRING::from(&id), &HSTRING::from(new.as_os_str()))?; }
        }
    }
    Ok(())
}
fn pictures_back(b: &mut Before) -> windows::core::Result<()> {
    if b.pictures.is_empty() { return Ok(()); }
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let mut olds = b.pictures.values();
        let first = olds.next();
        if olds.all(|o| Some(o) == first) && let Some(old) = first && screens(&d).iter().all(|s| ours(&s.1)) {
            // No file: solid colour, restored with an empty path
            d.SetWallpaper(None, &HSTRING::from(old))?;
            b.pictures.clear();
            save(b);
            return Ok(());
        }
        for (id, now) in screens(&d) {
            // The user picked another wallpaper since
            let Some(old) = b.pictures.get(&id).or(b.pictures.values().next()).filter(|_| ours(&now)) else { continue };
            d.SetWallpaper(&HSTRING::from(&id), &HSTRING::from(old))?;
        }
    }
    b.pictures.clear();
    save(b);
    Ok(())
}

/// Inverts lightness and keeps the hue
pub fn turn(p: &mut [u8]) {
    for c in p.chunks_exact_mut(4) {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]) as i32, c[0].min(c[1]).min(c[2]) as i32);
        for v in &mut c[..3] { *v = (*v as i32 + 255 - hi - lo) as u8; }
    }
}

/// Cached per source file
fn turned(path: &str) -> windows::core::Result<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let m = std::fs::metadata(path)?;
    let mut h = DefaultHasher::new();
    (path, m.len(), m.modified().ok()).hash(&mut h);
    let to = config::home().join(format!("wallpaper-{:016x}.jpg", h.finish()));
    if to.exists() { return Ok(to); }
    for old in std::fs::read_dir(config::home()).into_iter().flatten().flatten() { if old.file_name().to_string_lossy().starts_with("wallpaper-") { let _ = std::fs::remove_file(old.path()); } }
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut hh) = (0, 0);
        frame.GetSize(&mut w, &mut hh)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut data = vec![0u8; w as usize * hh as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        turn(&mut data);
        for p in data.chunks_exact_mut(4) { p[3] = 255; }
        crate::viewer::picture::save((w, hh, &data), &to)?;
    }
    Ok(to)
}


#[cfg(test)]
mod tests {
    #[test]
    fn windows_copy_is_not_the_original() {
        assert!(super::copied(r"C:\Users\a\AppData\Roaming\Microsoft\Windows\Themes\TranscodedWallpaper"));
        assert!(super::copied(r"C:\Users\a\AppData\Roaming\Microsoft\Windows\Themes\Transcoded_001"));
        assert!(!super::copied(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg"));
        assert_eq!(super::source(r"D:\a.jpg", "x", true).unwrap(), r"D:\a.jpg");
    }
    #[test]
    fn turning_keeps_the_hue_and_goes_back() {
        let mut p = vec![0, 0, 0, 255, 255, 255, 255, 255, 200, 40, 10, 255, 128, 128, 128, 255];
        let was = p.clone();
        super::turn(&mut p);
        assert_eq!(&p[..8], &[255, 255, 255, 255, 0, 0, 0, 255]);
        assert_eq!(&p[8..11], &[245, 85, 55]); // still blue, now bright
        super::turn(&mut p);
        assert_eq!(p, was);
    }
}
