//! A picture of the desktop to show around: bar, dock and panel over the wallpaper. Drawn anew with an example song, so that no window, no name and no file of anybody is on it.
use super::*;
use crate::{sys::media::Pixels, ui::{draw::{Align, Surface, medium, rect}, theme, wall}};

const W: i32 = 1920;
const H: i32 = 1080;

thread_local!(static DRAWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// A picture to hand on is being made on this thread. Everything personal has to be an example then: notes, photos, places, days, the text of a command.
pub fn drawing() -> bool { DRAWING.get() }
#[cfg(test)]
pub fn pretend(on: bool) { DRAWING.set(on); }
/// On a thread of its own, with a desktop of its own inside: what is really open stays out of it. `wall`: `None` takes the one in use. `windows`: apps that are shown as open.
pub fn make(wall: Option<Pixels>, pins: Option<Vec<String>>, windows: usize, scale: f32) -> Option<Pixels> {
    let mut worn = (*cfg()).clone();
    if pins.is_some() { worn.pins = pins; }
    std::thread::spawn(move || {
        config::wear(worn);
        DRAWING.set(true);
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let list = apps::all();
        let pins = cfg().pins.clone().unwrap_or_default();
        let open: Vec<Window> = pins.iter().filter_map(|p| list.iter().find(|a| a.id == *p)).rev().take(windows).enumerate().map(|(n, a)| Window { h: n as isize + 1, title: a.name.clone(), app: a.id.clone(), exe: a.target.clone() }).collect();
        let glow = wall::paint("hills", 300, 300, 5, wall::Inks { high: 0x1B2340, low: 0xD98A6A, glow: 0xFFC98A, land: 0x120E1C });
        // The colours of the song are left alone: they belong to the theme here
        sh(|s| {
            (s.apps, s.front, s.windows, s.volume) = (Rc::new(list), 1, open, Some((0.6, false)));
            (s.song.title, s.song.artist, s.song.album, s.song.length, s.song.at, s.song.color, s.song.playing, s.song.player) = ("Evening light".into(), "The Examples".into(), "Samples".into(), 204.0, 88.0, Some(0xE0803A), true, "Player".into());
            s.cover = Some(Rc::new(Image::new(glow.w, glow.h, glow.data)));
            s.load = Load { cpu: 0.12, ram: 0.38, gpu: Some(0.07), used: 12 << 30, total: 32 << 30 };
            s.net = Some(Net::Wifi);
        });
        let screen = win::Screen { all: RECT { left: 0, top: 0, right: W, bottom: H }, work: RECT { left: 0, top: 40, right: W, bottom: H }, scale, main: true };
        let back = wall.or_else(current).unwrap_or_else(|| wall::paint("hills", W as u32, H as u32, 2, crate::ui::themes::find(cfg().get("colors")).inks[!crate::ui::dark() as usize]));
        let mut glass = crate::viewer::picture::smaller((back.w, back.h, &back.data), 480, 270)?;
        crate::ui::ground::blur(&mut glass, 13);
        crate::ui::ground::take(vec![(screen.all, glass)]);
        let mut out = Surface::default();
        out.size(W, H);
        let back = Image::new(back.w, back.h, back.data);
        let c = cfg();
        let mut layers: Vec<(Surface, POINT)> = vec![];
        let things = widgets::picture(screen);
        // With something on the wallpaper the panel would only be in the way
        let bare = !things.is_empty();
        layers.extend(things);
        if c.on("dock") { layers.extend(dock::picture(screen)); }
        if !bare { layers.extend(if c.linux() { pages::picture(screen) } else { panel::picture(screen) }); }
        if c.on("bar") { layers.extend(bar::picture(screen)); }
        super::hang::tell(HWND::default(), None);
        let layers: Vec<(Image, POINT)> = layers.into_iter().map(|(s, at)| (Image::new(s.w as u32, s.h as u32, s.pixels()), at)).collect();
        out.draw(1.0, |g| {
            g.image(&back, rect(0.0, 0.0, W as f32, H as f32), 0.0, 1.0);
            for (i, at) in &layers { g.image(i, rect(at.x as f32, at.y as f32, i.w as f32, i.h as f32), 0.0, 1.0); }
            // Who made it, small and in the corner
            let t = theme();
            let name = format!("{}  \u{00B7}  AntiBloat", crate::ui::themes::find(c.get("colors")).name);
            let f = medium(13.0);
            let w = crate::ui::draw::width(&name, f) + 24.0;
            let low = c.on("bar") && c.get("bar_edge") == "bottom";
            let r = rect(16.0, H as f32 - 44.0 - if low { c.num("bar_height") * scale } else { 0.0 }, w, 28.0);
            g.round(r, t.corner.min(9.0), t.back.a(0.82));
            g.text(&name, r, f, t.strong, Align::Center);
        });
        let p = Pixels { w: W as u32, h: H as u32, data: out.pixels() };
        drop(sh(std::mem::take));
        crate::ui::ground::take(vec![]);
        Some(p)
    }).join().ok().flatten()
}
/// The wallpaper of the main screen, cut to the size of the picture.
fn current() -> Option<Pixels> {
    let path = crate::sys::look::path_of_main()?;
    let p = crate::viewer::picture::read(std::path::Path::new(&path)).ok()?.film.into_iter().next()?.0;
    let k = (W as f32 / p.w as f32).max(H as f32 / p.h as f32);
    let (w, h) = (((p.w as f32 * k).round() as u32).max(W as u32), ((p.h as f32 * k).round() as u32).max(H as u32));
    let z = crate::viewer::picture::smaller((p.w, p.h, &p.data), w, h)?;
    let (x, y) = ((w - W as u32) / 2, (h - H as u32) / 2);
    Some(Pixels { w: W as u32, h: H as u32, data: (0..H as u32).flat_map(|n| { let a = (((n + y) * w + x) * 4) as usize; z.data[a..a + W as usize * 4].iter().copied() }).collect() })
}
/// Icons at once instead of a moment later: there is nobody here to be told.
pub fn icons_now(ids: &[String], size: i32) { for a in ids { let p = apps::picture_of(a, size).map(|p| Rc::new(Image::new(p.w, p.h, p.data))); sh(|s| { if p.is_none() { s.bare.insert((a.clone(), size)); } s.icons.insert((a.clone(), size), p); }); } }
/// Into the clipboard as a picture, for chats and editors.
pub fn to_clipboard(me: HWND, p: &Pixels) -> bool {
    if crate::DRY { return true; }
    use windows::Win32::{Graphics::Gdi::*, System::{DataExchange::*, Memory::*}};
    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: p.h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
    unsafe {
        let n = size_of_val(&head) + p.data.len();
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, n) else { return false };
        let to = GlobalLock(g) as *mut u8;
        if to.is_null() { return false; }
        std::ptr::copy_nonoverlapping(&head as *const _ as *const u8, to, size_of_val(&head));
        // From the lowest line up, as this old format wants it
        for (i, row) in p.data.chunks_exact(p.w as usize * 4).rev().enumerate() { std::ptr::copy_nonoverlapping(row.as_ptr(), to.add(size_of_val(&head) + i * p.w as usize * 4), row.len()); }
        let _ = GlobalUnlock(g);
        if OpenClipboard(Some(me)).is_err() { let _ = GlobalFree(Some(g)); return false; }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(8, Some(HANDLE(g.0))).is_ok();
        if !ok { let _ = GlobalFree(Some(g)); }
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whole desktops with everyday apps, for a look and for the readme. AB_CARDS: "name:key=value,key=value;..."
    #[test]
    #[ignore = "only draws, for the readme"]
    fn cards() {
        crate::monkey::apart("cards");
        let list = apps::all();
        let id = |n: &str| list.iter().find(|a| a.name == n).map(|a| a.id.clone());
        let pins: Vec<String> = ["File Explorer", "Google Chrome", "Visual Studio Code", "Spotify", "Discord", "Steam"].iter().filter_map(|n| id(n)).collect();
        for card in std::env::var("AB_CARDS").unwrap_or("linux:design=linux".into()).split(';') {
            let (name, set) = card.split_once(':').unwrap();
            config::wear(config::Config::default());
            for (k, v) in set.split(',').filter_map(|s| s.split_once('=')) { config::set_for_test(k, v); }
            let look = crate::ui::themes::find(cfg().get("colors"));
            let kind = match cfg().get("wall") { "own" => "hills".to_string(), k => k.to_string() };
            let back = wall::paint(&kind, W as u32, H as u32, std::env::var("AB_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(2), look.inks[!crate::ui::dark() as usize]);
            let t = std::time::Instant::now();
            let p = make(Some(back), Some(pins.clone()), 3, 1.25).expect("no picture");
            println!("{name}: {:?}", t.elapsed());
            if let Some(d) = std::env::var_os("AB_PICTURES") { crate::viewer::picture::save((p.w, p.h, &p.data), &std::path::Path::new(&d).join(format!("card-{name}.png"))).unwrap(); }
        }
    }
}
