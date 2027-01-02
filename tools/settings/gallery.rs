//! Wallpaper page: what is shown now, the chooser, the gallery, generated ones, and animation.
use super::{Act, Settings, kit::Kit, looks::{pictures, small}, read::Told};
use crate::{config::{self, cfg}, sys::{self, media::Pixels, walls::{self, Card, Pick}}, ui::{draw::*, sign, wall, win}};
use std::{collections::{HashMap, HashSet}, rc::Rc};
use windows::Win32::{Foundation::HWND, System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx}};

const TABS: [&str; 4] = ["For you", "Browse", "Painted", "Animated"];
/// Previews are kept in memory while the page is open
const MOST: usize = 144;
const HEART: [&str; 2] = ["\u{EB51}", "\u{EB52}"];

pub struct Gallery { pub tab: usize, /** Category, or "old" */ pub key: &'static str, pub cards: Vec<Card>, pics: HashMap<String, Option<Rc<Image>>>, page: usize, pub more: bool, pub busy: bool, said: Option<String>, /** Newest request, older answers are dropped */ pub turn: usize, /** Is being fetched */ hanging: Option<String>, /** Wallpaper Engine has something, is installed */ engine: (bool, bool) }
impl Default for Gallery { fn default() -> Gallery { Gallery { tab: 0, key: "wall_k_anime", cards: vec![], pics: HashMap::new(), page: 0, more: false, busy: false, said: None, turn: 0, hanging: None, engine: (false, false) } } }
/// From its threads
pub enum News { Cards(usize, Result<(Vec<Card>, bool), String>), Small(String, Option<Pixels>), Hung(Result<Pick, String>), Liked(Result<Pick, String>), Engine(bool, bool) }

fn tell(me: isize, n: News) { win::post(HWND(me as _), super::SHOWN, Box::into_raw(Box::new(n)) as usize, 0); }
fn main_size() -> (u32, u32) { win::screens().first().map_or((1920, 1080), |s| ((s.all.right - s.all.left) as u32, (s.all.bottom - s.all.top) as u32)) }

impl Settings {
    /// Reading a large picture takes a moment
    pub(super) fn look_at_wall(&mut self) {
        let (have, dark) = (self.shown.as_ref().map(|s| s.0.clone()), crate::ui::dark());
        self.ask(move || {
            let own = walls::on().then(|| walls::files(dark).into_iter().next()).flatten().map(|f| f.to_string_lossy().to_string());
            let Some(f) = own.or_else(|| (!crate::DRY).then(sys::look::path_of_main).flatten()) else { return Told::Wall(None) };
            if have.as_deref() == Some(&f) { return Told::Wall(Some((f, None))); }
            let small = crate::viewer::picture::read(std::path::Path::new(&f)).ok().and_then(|r| r.film.into_iter().next()).and_then(|p| walls::filled(p.0, 640, 360));
            Told::Wall(Some((f, small)))
        });
    }
    /// Starts with the first category that is chosen, and asks for Wallpaper Engine
    pub(super) fn open_gallery(&mut self) {
        let tab = self.gallery.tab;
        self.gallery = Gallery { tab, key: walls::KINDS.iter().find(|k| walls::may(k.key)).map_or("wall_k_anime", |k| k.key), ..Default::default() };
        if tab == 1 { self.shelve(true); }
        if crate::DRY { return; }
        let me = self.me.0 as isize;
        std::thread::spawn(move || tell(me, News::Engine(!sys::engine::library().is_empty(), sys::engine::here())));
    }
    fn chosen(&self) -> Option<Pick> { walls::on().then(|| walls::shown(crate::ui::dark()).into_iter().next()).flatten() }
    /// Fetches the first page or the next one
    pub(super) fn shelve(&mut self, fresh: bool) {
        let g = &mut self.gallery;
        if fresh { g.cards.clear(); g.pics.clear(); g.page = 0; self.scroll.jump(self.scroll.to.min(230.0)); } else { g.page += 1; }
        g.turn += 1;
        (g.busy, g.more, g.said) = (true, false, None);
        let (me, turn, page, dark, look) = (self.me.0 as isize, g.turn, g.page, crate::ui::dark(), self.find.to_string());
        let key = if !look.trim().is_empty() && g.key != walls::ENGINE { walls::WORDS } else { g.key };
        // Switched off means no question at all
        if !cfg().on("wall_web") && ![walls::LIKED, walls::ENGINE, "old"].contains(&key) { self.gallery.busy = false; return; }
        if crate::DRY { return; }
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            tell(me, News::Cards(turn, walls::browse(key, &look, dark, main_size(), page)));
        });
    }
    /// Previews, a few at a time
    fn previews(&mut self) {
        let l: Vec<Card> = self.gallery.cards.iter().filter(|c| !self.gallery.pics.contains_key(&c.id())).cloned().collect();
        for c in &l { self.gallery.pics.insert(c.id(), None); }
        if crate::DRY || l.is_empty() { return; }
        let (me, l) = (self.me.0 as isize, std::sync::Arc::new(std::sync::Mutex::new(l.into_iter().rev().collect::<Vec<_>>())));
        for _ in 0..4 {
            let l = l.clone();
            std::thread::spawn(move || {
                unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
                // The lock ends inside the closure
                while let Some(c) = l.lock().ok().and_then(|mut l| l.pop()) { if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(me as _))) }.as_bool() { break; } tell(me, News::Small(c.id(), c.small())); }
            });
        }
    }
    pub(super) fn hear_gallery(&mut self, n: News) {
        match n {
            News::Engine(has, here) => self.gallery.engine = (has, here),
            News::Cards(turn, _) if turn != self.gallery.turn => return,
            News::Cards(_, r) => {
                let g = &mut self.gallery;
                g.busy = false;
                match r {
                    Ok((l, more)) => { let mut have: HashSet<String> = g.cards.iter().map(Card::id).collect(); g.cards.extend(l.into_iter().filter(|c| have.insert(c.id()))); g.cards.truncate(MOST); g.more = more && g.cards.len() < MOST; }
                    Err(e) => g.said = Some(if e.contains("429") { "wallhaven.cc asks for a short break. Try again in a minute.".into() } else { format!("It could not be reached: {e}") }),
                }
                self.previews();
            }
            News::Small(id, p) => if let Some(s) = self.gallery.pics.get_mut(&id) { *s = p.map(|p| Rc::new(Image::new(p.w, p.h, p.data))); },
            News::Liked(r) => { self.gallery.hanging = None; match r { Ok(p) => walls::like(&p), Err(e) => self.note = Some(e) } }
            News::Hung(Ok(p)) => {
                self.gallery.hanging = None;
                let moves = !p.film.is_empty();
                self.note = Some(if moves && !cfg().on("wall_live") { "It is a video, so Animated is on now".into() } else { "This is your wallpaper now".to_string() });
                config::change(|c| { c.set("wall_film", "");
                    if moves { c.set("wall_live", "on"); }
                    if !c.on("wall_auto") { c.set("wall", "picked"); }
                });
                self.look_at_wall();
                self.announce();
                if !crate::DRY { win::post(win::hub(), crate::shell::WALLS, 101, 0); }
            }
            News::Hung(Err(e)) => { self.gallery.hanging = None; self.note = Some(e); }
        }
        self.paint();
    }
    pub(super) fn act_gallery(&mut self, a: Act) {
        self.note = None;
        match a {
            Act::WallTab(n) => { let was = std::mem::replace(&mut self.gallery.tab, n); self.write_in(""); self.scroll.jump(self.scroll.to.min(230.0)); if n == 1 && was != 1 && self.gallery.cards.is_empty() { self.shelve(true); } }
            Act::Shelf(k) => { self.gallery.key = k; self.find.clear(); self.write_in(""); self.shelve(true); }
            Act::MoreWalls => self.shelve(false),
            Act::Hang(n) | Act::Like(n) => {
                let Some(c) = self.gallery.cards.get(n).cloned().filter(|_| self.gallery.hanging.is_none()) else { return };
                let hang = matches!(a, Act::Hang(_));
                if !hang && let Some(p) = walls::state().liked.iter().find(|p| p.id == c.id()) { walls::like(p); return; }
                self.gallery.hanging = Some(c.id());
                if crate::DRY { return; }
                let (me, dark) = (self.me.0 as isize, crate::ui::dark());
                std::thread::spawn(move || {
                    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
                    let r = c.take(dark, main_size());
                    if hang && let Ok(p) = &r { walls::show(vec![p.clone()], dark); }
                    tell(me, if hang { News::Hung(r) } else { News::Liked(r) });
                });
            }
            Act::LikeThis => if let Some(p) = self.chosen() { walls::like(&p); },
            // The picture from before Hyper comes back
            Act::Mine => { config::change(|c| { c.set("wall_auto", "off"); c.set("wall", "own"); }); self.shown = None; self.announce(); }
            Act::Workshop => sys::start("steam://openurl/https://steamcommunity.com/workshop/browse/?appid=431960&browsesort=trend&requiredtags%5B%5D=Video&requiredtags%5B%5D=Everyone", ""),
            Act::NextWall | Act::NeverWall if cfg().on("wall_auto") => { self.note = Some("Looking for another one".into()); if !crate::DRY { win::post(win::hub(), crate::shell::WALLS, if a == Act::NeverWall { 2 } else { 1 }, 0); } }
            Act::NextWall => { config::change(|c| c.wall_seed = c.wall_seed % 9999 + 1); self.announce(); }
            Act::WallPage => if let Some(p) = self.chosen().filter(|p| p.page.starts_with("https://wallhaven.cc/w/")) { sys::start(&p.page, ""); },
            Act::KeepWall => if let Some(f) = walls::files(crate::ui::dark()).into_iter().next() && let Some(d) = pictures() {
                let to = crate::files::ops::free(&d.join(f.file_name().map(|n| n.to_string_lossy().replace("picked-", "wallpaper ")).unwrap_or_default()));
                self.note = Some(match crate::waiting::put(&to, |to| std::fs::copy(&f, to).map(|_| ())) { Ok(Some(_)) => "A copy is in Pictures, Hyper Desktop".into(), Ok(None) => format!("{}. Allow it under Hyper-Suite, Settings", crate::waiting::WAITS), Err(e) => format!("It could not be copied: {e}") });
            },
            _ => {}
        }
    }

    /// Chips in as many lines as they need
    fn chips(&self, k: &Kit, x: f32, mut y: f32, w: f32, l: &[(&str, bool, Act)]) -> f32 {
        let (c, t) = (k.c, k.t);
        let mut xx = x;
        for (name, on, a) in l {
            let cw = width(name, medium(13.0)) + 28.0;
            if xx + cw > x + w && xx > x { xx = x; y += 40.0; }
            let b = rect(xx, y, cw, 32.0);
            c.round(b, t.corner.min(16.0), if *on { t.accent } else if k.over(a) { t.over() } else { t.fold });
            c.text(name, b, medium(13.0), if *on { t.on_accent } else { t.text }, Align::Center);
            k.hot(b, a.clone());
            xx += cw + 8.0;
        }
        y + 32.0
    }
    /// What is on the desktop now
    fn now_shown(&self, k: &Kit, x: f32, y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        let pw = (w * 0.36).clamp(150.0, 248.0).floor();
        let (ph, pick) = (pw * 9.0 / 16.0, self.chosen());
        let (lx, lw) = (x + 14.0 + pw + 22.0, w - pw - 54.0);
        // The buttons may need more lines than the picture is high
        let mut l: Vec<(&str, bool, Act)> = vec![];
        if cf.on("wall_auto") || !matches!(cf.get("wall"), "own" | "picked" | "template") { l.push(("Another one", true, Act::NextWall)); }
        if let Some(p) = &pick {
            l.push((if walls::liked(&p.id) { "Favourite" } else { "Like" }, false, Act::LikeThis));
            if cf.on("wall_auto") { l.push(("Never again", false, Act::NeverWall)); }
            l.push(("Keep a copy", false, Act::KeepWall));
            if !p.page.is_empty() { l.push(("Source", false, Act::WallPage)); }
        }
        if (walls::on() || cf.get("wall") != "template") && crate::templates::find(cf.get("design")).is_some_and(|t| t.scene()) { l.push(("From the template", false, Act::Opt("wall", "template".into()))); }
        if walls::on() || cf.get("wall") != "own" { l.push(("Back to yours", false, Act::Mine)); }
        let (mut lines, mut used) = (1, 0.0);
        for (s, ..) in &l { let n = width(s, medium(12.5)) + 26.0; if used + n > lw && used > 0.0 { lines += 1; used = 0.0; } used += n + 7.0; }
        let high = (ph + 28.0).max(74.0 + lines as f32 * 37.0 + 14.0);
        k.card(rect(x, y, w, high));
        let (p, round) = (rect(x + 14.0, y + 14.0, pw, ph), t.corner.min(10.0));
        match &self.shown { Some((_, i)) => c.image(i, p, round, 1.0), None => { c.round(p, round, t.fold); c.glyph("\u{E91B}", p, 26.0, t.ash); } }
        c.edge(p, round, t.line, 1.0);
        let name = match &pick { Some(p) if !p.title.is_empty() => p.title.clone(), Some(p) => walls::name_of(&p.kind).into(), None if cf.on("wall_auto") => "Looking for the first one".into(), None if cf.get("wall") == "template" => format!("Belongs to {}", crate::templates::find(cf.get("design")).map_or("the template", |t| t.name)), None => wall::KINDS.iter().find(|k| k.id == cf.get("wall")).map_or("Your own picture", |k| k.name).into() };
        c.text(&name, rect(lx, y + 14.0, lw, 24.0), bold(16.0), t.strong, Align::Left);
        let fx = |p: &Pick| wall::FX.iter().find(|f| f.0 == match cf.get("wall_fx") { "match" => p.fx.as_str(), x => x }).filter(|f| f.0 != "off").map(|f| f.1);
        let about = self.note.clone().unwrap_or_else(|| match &pick {
            Some(p) => { let from = if !p.page.is_empty() { "From wallhaven.cc" } else if p.kind == walls::ENGINE { "From Wallpaper Engine" } else { "Painted by your graphics card" }; match fx(p).filter(|_| cf.on("wall_live") && p.film.is_empty() && p.kind != walls::PAINTED) { Some(f) => format!("{from}. Effect: {f}"), None => from.into() } }
            None => "Yours is noted and comes back exactly as it was".into(),
        });
        c.text(&about, rect(lx, y + 40.0, lw, 20.0), text(12.5), if self.note.is_some() { t.strong } else { t.ash }, Align::Left);
        let (mut xx, mut yy) = (lx, y + 74.0);
        for (s, main, a) in l {
            let bw = width(s, medium(12.5)) + 26.0;
            if xx + bw > lx + lw && xx > lx { xx = lx; yy += 37.0; }
            let b = rect(xx, yy, bw, 30.0);
            let liked = s == "Favourite";
            c.round(b, t.corner.min(8.0), if main { t.accent } else if k.over(&a) { t.over() } else { t.fold });
            c.text(s, b, medium(12.5), if main { t.on_accent } else if liked { t.accent } else { t.text }, Align::Center);
            k.hot(b, a);
            xx += bw + 7.0;
        }
        y + high + 14.0
    }
    pub(super) fn walls(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        y = self.head(k, x, y, w, "Wallpaper", "");
        if sys::look::moving_pictures() && (walls::on() || cf.get("wall") != "own") { y += c.lines("Windows shows a slide show or Spotlight at the moment, and Hyper-Suite would end that for good. Choose a single picture in the Windows settings first, then it can be painted over and brought back.", rect(x, y, w, 60.0), text(12.5), t.warn) + 14.0; }
        y = self.now_shown(k, x, y, w);
        let tw = w / TABS.len() as f32;
        c.round(rect(x, y, w, 40.0), t.corner.min(12.0), t.card);
        for (n, name) in TABS.iter().enumerate() {
            let (r, a, on) = (rect(x + n as f32 * tw + 4.0, y + 4.0, tw - 8.0, 32.0), Act::WallTab(n), self.gallery.tab == n);
            if on { c.round(r, t.corner.min(9.0), t.fold); } else if k.over(&a) { c.round(r, t.corner.min(9.0), t.over()); }
            c.text(name, r, if on { bold(13.0) } else { medium(13.0) }, if on { t.strong } else { t.ash }, Align::Center);
            k.hot(r, a);
        }
        y += 58.0;
        match self.gallery.tab { 0 => self.for_you(k, x, y, w), 1 => self.browse(k, x, y, w), 2 => self.painted(k, x, y, w), _ => self.animated(k, x, y, w) }
    }
    fn for_you(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (t, cf) = (k.t, cfg());
        for o in super::options("wall").filter(|o| o.key == "wall_auto") { y = self.option(k, x, y, w, o); }
        if !cf.on("wall_auto") { return y + 20.0; }
        let web = cf.on("wall_web");
        k.say("What it may show", x, y + 8.0, w, bold(14.0), t.strong);
        k.say("Only pictures whose tags belong to it", x, y + 30.0, w, text(12.5), t.ash);
        y += 60.0;
        let chip = |key: &'static str, name: &'static str| { let on = walls::may(key); (name, on, Act::Opt(key, if on { "off" } else { "on" }.into())) };
        let l: Vec<(&str, bool, Act)> = walls::KINDS.iter().filter(|_| web).map(|k| chip(k.key, k.name)).chain([chip(walls::PAINTED, "Painted"), chip(walls::LIKED, "Favourites")]).chain(self.gallery.engine.0.then(|| chip(walls::ENGINE, "Wallpaper Engine"))).collect();
        y = self.chips(k, x, y, w, &l) + 18.0;
        for o in super::options("wall").filter(|o| matches!(o.key, "wall_words" if web) || matches!(o.key, "wall_every" | "wall_tone" | "wall_each" | "wall_web")) { y = self.option(k, x, y, w, o); }
        y + 20.0
    }
    fn browse(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, g) = (k.c, k.t, &self.gallery);
        let web = cfg().on("wall_web");
        let kept = walls::state();
        k.field(rect(x, y, w, 38.0), "find", &self.find, if g.key == walls::ENGINE { "Find in Wallpaper Engine" } else { "Search, for example: samurai, moon, or the name of a series" });
        y += 50.0;
        let words = !self.find.to_string().trim().is_empty() && g.key != walls::ENGINE;
        let chip = |key: &'static str, name: &'static str| (name, !words && g.key == key, Act::Shelf(key));
        let l: Vec<(&str, bool, Act)> = [(!kept.liked.is_empty()).then(|| chip(walls::LIKED, "Favourites")), (!kept.old.is_empty()).then(|| chip("old", "Before")), g.engine.0.then(|| chip(walls::ENGINE, "Wallpaper Engine"))].into_iter().flatten().chain(walls::KINDS.iter().filter(|_| web).map(|k| chip(k.key, k.name))).collect();
        y = self.chips(k, x, y, w, &l) + 18.0;
        let liked: HashSet<&str> = kept.liked.iter().map(|p| p.id.as_str()).collect();
        let now = self.chosen().map(|p| p.id).unwrap_or_default();
        let (n, gap) = (if w < 560.0 { 2usize } else { 3 }, 12.0);
        let cw = ((w - gap * (n as f32 - 1.0)) / n as f32).floor();
        let (ph, round) = ((cw * 9.0 / 16.0).floor(), t.corner.min(11.0));
        for (i, card) in g.cards.iter().enumerate() {
            let r = rect(x + (i % n) as f32 * (cw + gap), y + (i / n) as f32 * (ph + gap), cw, ph);
            if !k.seen(r.y, ph) { continue; }
            let id = card.id();
            let (hang, like) = (Act::Hang(i), Act::Like(i));
            let over = k.over(&hang) || k.over(&like);
            match g.pics.get(&id) { Some(Some(p)) => c.image(p, r, round, 1.0), _ => c.round(r, round, t.card) }
            let mine = liked.contains(id.as_str());
            let busy = g.hanging.as_deref() == Some(&id);
            if busy || over {
                // A dark strip, readable on every picture
                let s = rect(r.x, r.bottom() - 32.0, r.w, 32.0);
                c.clipped(s, || c.round(rect(r.x, r.y, r.w, r.h), round, Color(0, 0.66)));
                c.text(&if busy { "Fetching".to_string() } else { card.title() }, rect(r.x + 12.0, s.y, r.w - 24.0, 32.0), medium(12.0), Color(0xFF_FFFF, 1.0), Align::Left);
            }
            if card.moves() { let b = rect(r.x + 8.0, r.y + 8.0, 28.0, 28.0); c.round(b, 14.0, Color(0, 0.62)); c.glyph(sign::PLAY, b, 11.0, Color(0xFF_FFFF, 1.0)); }
            k.hot(r, hang);
            if mine || over { let b = rect(r.right() - 38.0, r.y + 8.0, 30.0, 30.0); c.round(b, 15.0, Color(0, if k.over(&like) { 0.85 } else { 0.62 })); c.glyph(HEART[mine as usize], b, 13.0, Color(0xFF_FFFF, 1.0)); k.hot(b, like); }
            if id == now { c.edge(r.inset(-2.0), round + 2.0, t.accent, 2.0); } else if over { c.edge(r, round, t.ash, 1.0); }
        }
        y += g.cards.len().div_ceil(n) as f32 * (ph + gap) + 6.0;
        let say = if g.busy { Some("Looking".to_string()) } else if let Some(e) = &g.said { Some(e.clone()) } else if g.cards.is_empty() { Some(if words && web { "Nothing found. Use English words, or fewer of them.".into() } else if !web && (words || g.key.starts_with("wall_k") && ![walls::LIKED, walls::ENGINE].contains(&g.key)) { "Pictures from wallhaven.cc are switched off under For you.".into() } else { "Nothing here yet.".into() }) } else { None };
        if let Some(s) = say { k.say(&s, x, y, w, text(13.0), t.ash); y += 34.0; }
        if g.more { let mid = x + w / 2.0; k.button("More", mid + 32.0, y + 2.0, false, Act::MoreWalls); y += 44.0; }
        y + 24.0
    }
    fn painted(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cf) = (k.c, k.t, cfg());
        k.say("Made by your graphics card, in the size of your screen. Each one also moves when Animated is on.", x, y, w, text(12.5), t.ash);
        y += 30.0;
        let inks = wall::inks(t.dark);
        let (n, gap) = (if w < 560.0 { 2usize } else { 3 }, 14.0);
        let cw = (w - gap * (n as f32 - 1.0)) / n as f32;
        let (ph, high) = (cw * 9.0 / 16.0, cw * 9.0 / 16.0 + 40.0);
        let round = t.corner.min(12.0);
        for (i, (id, name)) in [("own", "Yours")].into_iter().chain(wall::KINDS.iter().map(|k| (k.id, k.name))).enumerate() {
            let r = rect(x + (i % n) as f32 * (cw + gap), y + (i / n) as f32 * high, cw, ph);
            if !k.seen(r.y, high) { continue; }
            let (a, on) = (Act::Opt("wall", id.to_string()), !walls::on() && cf.get("wall") == id);
            if i == 0 { c.round(r, round, t.fold); c.glyph("\u{E91B}", r, 26.0, t.ash); } else if let Some(p) = small(self.me, i - 1, cf.wall_seed, inks) { c.image(&p, r, round, 1.0); } else { c.round(r, round, t.fold); }
            if on { c.edge(r.inset(-3.0), round + 3.0, t.accent, 1.8); } else if k.over(&a) { c.edge(r.inset(-3.0), round + 3.0, t.faint, 1.5); }
            c.text(name, rect(r.x, r.bottom() + 6.0, cw, 20.0), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else { t.text }, Align::Center);
            k.hot(r, a);
        }
        let i = wall::KINDS.len() + 1;
        if !cf.on("wall_auto") {
            let (r, a) = (rect(x + (i % n) as f32 * (cw + gap), y + (i / n) as f32 * high, cw, ph), Act::NextWall);
            c.round(r, round, if k.over(&a) { t.over() } else { t.card });
            c.glyph("\u{E8B1}", rect(r.x, r.y, r.w, r.h - 22.0), 22.0, t.strong);
            c.text("Others of each", rect(r.x, r.y + r.h / 2.0 + 14.0, r.w, 20.0), medium(12.5), t.text, Align::Center);
            k.hot(r, a);
        }
        y + (i / n + 1) as f32 * high + 24.0
    }
    fn animated(&self, k: &Kit, x: f32, mut y: f32, w: f32) -> f32 {
        let (t, cf) = (k.t, cfg());
        let on = cf.on("wall_live");
        for o in super::options("wall").filter(|o| o.key == "wall_live" || on && matches!(o.key, "wall_live_rate" | "wall_depth")) { y = self.option(k, x, y, w, o); }
        if on {
            let o = config::option("wall_fx").unwrap();
            k.say(o.title, x, y + 8.0, w, bold(14.0), t.strong);
            k.say(o.about, x, y + 30.0, w, text(12.5), t.ash);
            let config::Kind::Choice(l) = o.kind else { return y };
            y = self.chips(k, x, y + 60.0, w, &l.iter().map(|p| (p.1, p.0 == cf.get(o.key), Act::Opt(o.key, p.0.into()))).collect::<Vec<_>>()) + 18.0;
            for o in super::options("wall").filter(|o| matches!(o.key, "wall_live_battery" | "wall_film")) { y = self.option(k, x, y, w, o); }
        }
        k.say("Wallpaper Engine", x, y + 8.0, w, bold(14.0), t.strong);
        let (has, here) = self.gallery.engine;
        let about = if has { "Videos and scenes that you have there are under Browse. Scenes become a picture with an effect that suits them." } else if here { "Whatever you subscribe to in its Workshop shows up under Browse: videos, and scenes as a picture with an effect." } else { "If you own it on Steam, its videos and scenes show up under Browse. Hyper-Suite can't download them without it." };
        y += 30.0 + k.c.lines(about, rect(x, y + 30.0, w, 40.0), text(12.5), t.ash) + 12.0;
        if here { let label = "Find some in the Workshop"; k.button(label, x + width(label, medium(13.0)) + 30.0, y, false, Act::Workshop); y += 44.0; }
        y + 20.0
    }
}
