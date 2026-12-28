//! Renders a picture of the desktop with sample content, for sharing. Contains no real windows, names or files.
use super::*;
use crate::{sys::media::Pixels, ui::{draw::{Align, Canvas, Surface, medium, rect, text}, theme, wall}, config::Config};

const W: i32 = 1920;
const H: i32 = 1080;

thread_local!(static DRAWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// True while rendering on this thread: notes, photos, places and command output are replaced with samples
pub fn drawing() -> bool { DRAWING.get() }
#[cfg(test)]
pub fn pretend(on: bool) { DRAWING.set(on); }
/// What the picture is for
#[derive(Clone, Copy, PartialEq)]
pub enum Show { /** Widgets and the panel, to share */ Mine, /** Start and a window, for a template */ Template }
/// On a thread with its own state, with the look of `worn`. `wall`: `None` uses the current one
pub fn make(worn: Config, wall: Option<Pixels>, show: Show) -> Option<Pixels> {
    // Smaller for a template, with as much room on it
    let (w, h, scale) = if show == Show::Mine { (1920, 1080, 1.25) } else { (1536, 864, 1.0) };
    std::thread::spawn(move || {
        config::wear(worn);
        DRAWING.set(true);
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let mut list = apps::all();
        let pins = cfg().pins.clone().unwrap_or_default();
        let open: Vec<Window> = pins.iter().filter_map(|p| list.iter().find(|a| a.id == *p)).rev().take(3).enumerate().map(|(n, a)| Window { h: n as isize + 1, title: a.name.clone(), app: a.id.clone(), exe: a.target.clone() }).collect();
        // Only what every PC has, and what is pinned
        const STOCK: [&str; 14] = ["Calculator", "Camera", "Clock", "Microsoft Edge", "Microsoft Store", "Notepad", "Paint", "Photos", "Settings", "Snipping Tool", "Sound Recorder", "Terminal", "Weather", "Media Player"];
        if show == Show::Template {
            let mut all = pins.clone();
            // On the user's own PC some of their apps, so it looks like it will
            if crate::DRY { all.extend(STOCK.iter().filter_map(|n| list.iter().find(|a| a.name == *n)).map(|a| a.id.clone()).filter(|a| !pins.contains(a))); } else { all.extend(list.iter().filter(|a| kinds::of(a) != kinds::HIDDEN && !pins.contains(&a.id)).take(24).map(|a| a.id.clone())); }
            list.retain(|a| all.contains(&a.id));
            let mut c = (*cfg()).clone();
            c.start = Some(all);
            config::wear(c);
        }
        let glow = wall::paint("planet", 300, 300, 5, wall::Inks { light: 0xFFC98A, white: false });
        sh(|s| {
            (s.apps, s.front, s.windows, s.volume) = (Rc::new(list), 1, open, Some((0.6, false)));
            (s.song.title, s.song.artist, s.song.album, s.song.length, s.song.at, s.song.color, s.song.playing, s.song.player) = ("Evening light".into(), "The Examples".into(), "Samples".into(), 204.0, 88.0, Some(0xE0803A), true, "Player".into());
            s.cover = Some(Rc::new(Image::new(glow.w, glow.h, glow.data)));
            s.load = Load { cpu: 0.12, ram: 0.38, gpu: Some(0.07), used: 12 << 30, total: 32 << 30 };
            s.net = Some(Net::Wifi);
        });
        let screen = win::Screen { all: RECT { left: 0, top: 0, right: w, bottom: h }, work: RECT { left: 0, top: 40, right: w, bottom: h }, scale, main: true };
        let back = wall.or_else(current).unwrap_or_else(|| wall::paint("planet", w as u32, h as u32, 2, crate::ui::wall::inks(crate::ui::dark())));
        let mut glass = crate::viewer::picture::smaller((back.w, back.h, &back.data), 480, 270)?;
        crate::ui::ground::blur(&mut glass, 13);
        crate::ui::ground::take(vec![(screen.all, glass)]);
        let mut out = Surface::default();
        out.size(w, h);
        let back = Image::new(back.w, back.h, back.data);
        let c = cfg();
        let mut layers: Vec<(Surface, POINT)> = vec![];
        // A large Start would hide the window
        let (corner, look) = (c.get("launcher_place") == "corner", c.get("start_look").to_string());
        let start = corner || look != "usual" || c.get("launcher_place") == "dock";
        if show == Show::Template && (corner || look == "menu" || !start) { let mut s = Surface::default(); s.size(w, h); s.draw(scale, |g| sample(g, w as f32 / scale, h as f32 / scale)); layers.push((s, POINT::default())); }
        let things = if show == Show::Mine { widgets::picture(screen) } else { vec![] };
        let bare = !things.is_empty();
        layers.extend(things);
        if c.on("dock") { layers.extend(dock::picture(screen)); }
        if show == Show::Template { if start { layers.extend(launcher::picture(screen)); } } else if !bare { layers.extend(if c.linux() { pages::picture(screen) } else { panel::picture(screen) }); }
        if c.on("bar") && !(show == Show::Template && c.get("bar_hide") == "auto") { layers.extend(bar::picture(screen)); }
        super::hang::tell(HWND::default(), None);
        let layers: Vec<(Image, POINT)> = layers.into_iter().map(|(s, at)| (Image::new(s.w as u32, s.h as u32, s.pixels()), at)).collect();
        out.draw(1.0, |g| {
            g.image(&back, rect(0.0, 0.0, w as f32, h as f32), 0.0, 1.0);
            for (i, at) in &layers { g.image(i, rect(at.x as f32, at.y as f32, i.w as f32, i.h as f32), 0.0, 1.0); }
            if show == Show::Template { return; }
            let t = theme();
            let name = format!("{}  \u{00B7}  AntiBloat", crate::ui::themes::find(c.get("colors")).name);
            let f = medium(13.0);
            let wide = crate::ui::draw::width(&name, f) + 24.0;
            let low = c.on("bar") && c.get("bar_edge") == "bottom";
            let r = rect(16.0, h as f32 - 44.0 - if low { c.num("bar_height") * scale } else { 0.0 }, wide, 28.0);
            g.round(r, t.corner.min(9.0), t.back.a(0.82));
            g.text(&name, r, f, t.strong, Align::Center);
        });
        let p = Pixels { w: w as u32, h: h as u32, data: out.pixels() };
        drop(sh(std::mem::take));
        crate::ui::ground::take(vec![]);
        Some(p)
    }).join().ok().flatten()
}
/// Its own wallpaper with it. For one without: a calm one of ours
pub fn of_template(worn: Config) -> Option<Pixels> {
    let dark = { let t = worn.get("theme"); if t == "light" { false } else if t == "dark" { true } else { crate::ui::dark() } };
    let id = worn.get("design").to_string();
    let wall = match worn.get("wall") { "template" => crate::ui::scenery::paint(&id, 1536, 864, dark), "own" | "picked" => wall::paint("planet", 1536, 864, 2, wall::inks(dark)), kind => wall::paint(kind, 1536, 864, worn.wall_seed, wall::inks(dark)) };
    make(worn, Some(wall), Show::Template)
}
/// A window like Files, as this look draws it
fn sample(g: &Canvas, w: f32, h: f32) {
    use crate::ui::skin;
    let (t, c) = (theme().whole(), cfg());
    let bar = if c.on("bar") && c.get("bar_hide") != "auto" { c.num("bar_height") } else { 0.0 };
    let (top, foot) = if c.get("bar_edge") == "bottom" { (0.0, bar) } else { (bar, 0.0) };
    let room = h - top - foot;
    // Left of a wide dock
    let x = if c.on("dock") && c.on("dock_names") { 0.39 } else if c.get("launcher_place") == "dock" { 0.55 } else { 0.51 };
    let r = rect((w * x).round(), (top + room * 0.07).round(), (w * 0.42).round(), (room * 0.60).min(404.0).round());
    let k = if t.corner < 4.0 { 0.0 } else { 8.0 };
    let title = 31.0;
    skin::plainly(|| { g.shadow(r, k, 26.0, 0.35); g.round(r, k, t.back); });
    g.clipped(r, || {
        let b = skin::title(g, &t, rect(r.x, r.y, r.w, title - 1.0), true);
        g.moved(r.x, r.y, || {
            let at = skin::buttons(g, &b, r.w, 0.0, false, true, |_| false);
            let tab = rect(6.0 + at.left, 4.0, 150.0, 25.0);
            g.round(tab, t.corner.min(8.0), b.raised);
            g.text("Holiday", rect(tab.x + 12.0, tab.y, 120.0, tab.h), medium(12.0), b.strong, Align::Left);
        });
        let y = r.y + title + 6.0;
        let side = 116.0;
        for (n, (s, name)) in [("\u{E80F}", "Home"), ("\u{E8FC}", "Desktop"), ("\u{E896}", "Downloads"), ("\u{E8A5}", "Documents"), ("\u{E8B9}", "Pictures"), ("\u{E8D6}", "Music")].into_iter().enumerate() {
            let q = rect(r.x + 6.0, y + n as f32 * 27.0, side - 8.0, 25.0);
            if n == 4 { g.round(q, t.corner.min(7.0), t.raised); }
            g.glyph(s, rect(q.x, q.y, 26.0, q.h), 12.0, t.ash);
            g.text(name, rect(q.x + 27.0, q.y, q.w - 28.0, q.h), text(12.5), t.text, Align::Left);
        }
        let list = rect(r.x + side + 4.0, y - 2.0, r.w - side - 10.0, r.bottom() - y - 26.0);
        if t.frame == skin::Frame::Flat { g.round(list, t.corner.min(8.0), t.card); } else { skin::sheet(g, &t, list); }
        g.clipped(list, || for (n, (name, size)) in [("Beach.jpg", "4.2 MB"), ("Harbour.jpg", "3.8 MB"), ("Mountains.png", "12 MB"), ("Old town.jpg", "5.1 MB"), ("Sunset.jpg", "2.9 MB"), ("The way home.mp4", "184 MB"), ("Tickets.pdf", "0.3 MB"), ("Trees.jpg", "6.0 MB"), ("Walk.jpg", "3.3 MB"), ("Waves.jpg", "4.7 MB")].into_iter().enumerate() {
            let q = rect(list.x + 5.0, list.y + 5.0 + n as f32 * 29.0, list.w - 10.0, 28.0);
            if n == 2 { skin::row(g, &t, q, t.corner.min(6.0), true); }
            g.text(name, rect(q.x + 10.0, q.y, q.w * 0.6, q.h), text(13.0), t.text, Align::Left);
            g.text(size, rect(q.x + 10.0, q.y, q.w - 20.0, q.h), text(12.0), t.ash, Align::Right);
        });
        g.text("10 items", rect(r.x + side + 8.0, r.bottom() - 23.0, 160.0, 20.0), text(11.5), t.ash, Align::Left);
    });
    skin::plainly(|| g.edge(r, k, t.win()[2], 1.0));
}
fn current() -> Option<Pixels> {
    let path = crate::sys::look::path_of_main()?;
    let p = crate::viewer::picture::read(std::path::Path::new(&path)).ok()?.film.into_iter().next()?.0;
    let k = (W as f32 / p.w as f32).max(H as f32 / p.h as f32);
    let (w, h) = (((p.w as f32 * k).round() as u32).max(W as u32), ((p.h as f32 * k).round() as u32).max(H as u32));
    let z = crate::viewer::picture::smaller((p.w, p.h, &p.data), w, h)?;
    let (x, y) = ((w - W as u32) / 2, (h - H as u32) / 2);
    Some(Pixels { w: W as u32, h: H as u32, data: (0..H as u32).flat_map(|n| { let a = (((n + y) * w + x) * 4) as usize; z.data[a..a + W as usize * 4].iter().copied() }).collect() })
}
/// Loads icons synchronously
pub fn icons_now(ids: &[String], size: i32) { for a in ids { let p = apps::picture_of(a, size).map(|p| Rc::new(Image::new(p.w, p.h, p.data))); sh(|s| { if p.is_none() { s.bare.insert((a.clone(), size)); } s.icons.insert((a.clone(), size), p); }); } }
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
        // CF_DIB is bottom-up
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
            let kind = match cfg().get("wall") { "own" => "planet".to_string(), k => k.to_string() };
            let back = if kind == "template" { crate::ui::scenery::paint(cfg().get("design"), W as u32, H as u32, crate::ui::dark()) } else { wall::paint(&kind, W as u32, H as u32, std::env::var("AB_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(2), crate::ui::wall::inks(crate::ui::dark())) };
            let show = if std::env::var_os("AB_TEMPLATE").is_some() { Show::Template } else { Show::Mine };
            let t = std::time::Instant::now();
            let mut worn = (*cfg()).clone();
            worn.pins = Some(pins.clone());
            let p = make(worn, Some(back), show).expect("no picture");
            println!("{name}: {:?}", t.elapsed());
            if let Some(d) = std::env::var_os("AB_PICTURES") { crate::viewer::picture::save((p.w, p.h, &p.data), &std::path::Path::new(&d).join(format!("card-{name}.png"))).unwrap(); }
        }
    }
}
