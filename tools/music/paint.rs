//! How the window looks.
use super::*;
use crate::ui::kit::Kit;
use std::rc::Rc;

/// Of one of the looks: its picture, whether it is worn, and what a press does
struct Card { name: String, /** Not there yet: it is painted in a moment */ image: Option<Rc<Image>>, worn: bool, hit: Hit, drop: Option<Hit> }

fn shown(f: &look::Field, v: &str) -> String { match f.kind { Kind::Number(_, _, _, "min") if v == "0" => "never".into(), Kind::Number(_, _, _, u @ ("%" | "\u{B0}")) => format!("{v}{u}"), Kind::Number(_, _, _, u) => format!("{v} {u}"), _ => look::label(v) } }
/// How much of a row its control takes
fn room(k: Kind) -> f32 { match k { Kind::Number(..) => 232.0, Kind::Switch => 70.0, Kind::Picture | Kind::File => 200.0, _ => 176.0 } }

impl Window {
    /// Width of a card on the page with the looks
    fn card(&self) -> f32 { ((self.page_rect().w - 2.0 * PAD - 12.0) / 2.0).max(60.0) }
    pub(super) fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        // Drawn first, because each is a drawing of its own
        let big = self.preview.picture(&self.look, self.big_wide(), self.scale, true);
        let cards: Vec<Card> = if self.page != Page::Looks { vec![] } else {
            let w = self.card();
            let one = |name: &str, k: &Look, hit, drop| Card { name: name.into(), image: self.preview.picture(k, w, self.scale, false), worn: k.clone().over(&self.look) == self.look, hit, drop };
            READY.iter().enumerate().map(|(n, l)| one(l.0, &Look::of(l.1), Hit::Wear(n), None)).chain(self.kept.iter().enumerate().map(|(n, k)| one(&k.0, &k.1, Hit::WearOwn(n), Some(Hit::DropOwn(n))))).collect()
        };
        let (mut hots, mut tall) = (vec![], 0.0);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            let r = self.page_rect();
            k.view.set(Some(r));
            c.clipped(r, || {
                let y = r.y + 6.0 - self.scroll.now();
                let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
                let end = match self.page { Page::Looks => self.paint_looks(&k, &cards, x, y, w), Page::Of(g) => self.paint_fields(&k, g, x, y, w), Page::Plugins => self.paint_plugins(&k, x, y, w), Page::Fonts => self.paint_fonts(&k, x, y, w) };
                tall = end - y + 6.0 + PAD;
            });
            k.view.set(None);
            if tall > r.h { let h = (r.h * r.h / tall).max(28.0); let y = r.y + (r.h - h) * (self.scroll.now() / (tall - r.h)).clamp(0.0, 1.0); c.round(rect(r.right() - 7.0, y, 3.0, h), 1.5, if k.over(Hit::Bar) { t.ash } else { t.faint }); k.hot(rect(r.right() - 11.0, y, 11.0, h), Hit::Bar); }
            self.paint_nav(&k);
            self.paint_side(&k, big.as_deref());
            k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
            if let Some(f) = self.focus { k.ring(f); }
            hots = k.hots.take();
        });
        (self.hots, self.tall) = (hots, tall);
        if self.scroll.to > self.most() { self.scroll.jump(self.most()); }
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
        if self.preview.waits() { win::post(self.me, MORE, 0, 0); }
    }
    /// Width of the small Spotify. In a low window it leaves room for the words and buttons below it.
    fn big_wide(&self) -> f32 { (self.side() - PAD).min(((self.h - TOP - 300.0) / preview::SHAPE).max(120.0)).round() }
    fn paint_nav(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        if let Some(i) = shell::icon("own:music", (18.0 * self.scale).round() as i32) { c.image(&i, rect(15.0, 13.0, 18.0, 18.0), 0.0, 1.0); }
        k.say("hMusic", rect(42.0, 0.0, 110.0, TOP), medium(12.5), if self.active { t.strong } else { t.ash });
        for (n, (p, glyph, name)) in PAGES.iter().enumerate() {
            let r = rect(10.0, TOP + 6.0 + n as f32 * 37.0, NAV - 20.0, 34.0);
            let on = *p == self.page || self.page == Page::Fonts && *p == Page::Of(Group::Letters);
            if on { c.round(r, k.round(9.0), t.raised); } else if k.over(Hit::Go(n)) { c.round(r, k.round(9.0), t.fold); }
            c.glyph(glyph, rect(r.x + 7.0, r.y, 24.0, r.h), 14.0, if on { t.strong } else { t.ash });
            k.say(name, rect(r.x + 38.0, r.y, r.w - 42.0, r.h), medium(13.0), if on { t.strong } else { t.text });
            k.hot(r, Hit::Go(n));
        }
    }
    /// The small Spotify, and what can be done with the real one
    fn paint_side(&self, k: &Kit<Hit>, big: Option<&Image>) {
        let (c, t) = (k.c, k.t);
        let (x, w) = (self.w - self.side(), self.side() - PAD);
        let r = rect(x, TOP + 6.0, self.big_wide(), (self.big_wide() * preview::SHAPE).round());
        match big { Some(i) => c.image(i, r, k.round(12.0), 1.0), None => c.round(r, k.round(12.0), t.card) }
        c.edge(r, k.round(12.0), t.line, 1.0);
        let mut y = r.bottom() + 16.0;
        let empty = News { state: State::Missing, current: false, wanted: false, version: String::new(), runs: false, problem: None };
        let n = self.news.as_ref().unwrap_or(&empty);
        let closes = if n.runs { " Spotify closes for a moment." } else { "" };
        let (head, about, main) = match n.state {
            _ if self.news.is_none() => ("Looking at Spotify", String::new(), ""),
            State::Missing => ("Spotify is not here", "Get the one from spotify.com. The one from the Microsoft Store cannot be changed.".into(), "Get Spotify"),
            State::Plain if n.wanted => ("Spotify has its own pages back", format!("An update of Spotify does that. Apply the look once more, or remove what is left of it.{closes}"), "Apply again"),
            State::Plain => ("Spotify looks as it came", format!("Apply this look to it. You can remove it again at any time.{closes} Spotify does not support changed versions, and its terms may not allow them."), "Apply to Spotify"),
            State::Others => ("Spicetify is on Spotify", format!("It is kept, and comes back when you remove this look.{closes}"), "Apply this instead"),
            State::Ours if !n.current => ("Something new is waiting", format!("Spotify uses it from its next start on, or now.{closes}"), "Restart Spotify"),
            State::Ours => ("Spotify has this look", "Changes show there at once. Drop a picture, a GIF or a video here to have it behind everything.".into(), "Open Spotify"),
        };
        k.say(if self.busy { "One moment" } else { head }, rect(x + 2.0, y, w, 24.0), bold(15.0), t.strong);
        y += 27.0;
        let say = |s: &str, y: f32, ink: Color| { if s.is_empty() { return y; } let h = height(s, text(12.5), w - 4.0); c.lines(s, rect(x + 2.0, y, w - 4.0, h + 4.0), text(12.5), ink); y + h + 7.0 };
        y = say(&about, y, t.ash);
        if let Some(p) = &n.problem { y = say(p, y, t.warn); }
        y += 5.0;
        if !main.is_empty() && !self.busy {
            let both = n.state == State::Ours || n.wanted;
            const OUT: &str = "Remove from Spotify";
            // Under each other where they do not fit side by side
            let beside = !both || Kit::<Hit>::wide("", main, "") + 8.0 + Kit::<Hit>::wide("", OUT, "") <= w;
            let left = k.button("", main, "", if beside { x + w } else { x + Kit::<Hit>::wide("", main, "") }, y, true, Hit::Main);
            if both { if beside { k.button("", OUT, "", left - 8.0, y, false, Hit::TakeOut); } else { y += 38.0; k.button("", OUT, "", x + Kit::<Hit>::wide("", OUT, ""), y, false, Hit::TakeOut); } }
            y += 32.0;
        }
        if !n.version.is_empty() && y < self.h - 44.0 { k.say(&format!("Spotify {}", n.version), rect(x + 2.0, self.h - 38.0, w, 20.0), text(11.5), t.ash); }
    }
    fn paint_looks(&self, k: &Kit<Hit>, l: &[Card], x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, cw) = (k.c, k.t, self.card());
        let ch = (cw * preview::SHAPE).round();
        for (part, from) in [(&l[..READY.len().min(l.len())], 0), (&l[READY.len().min(l.len())..], 1)] {
            if from == 1 {
                k.say("Yours", rect(x + 2.0, y + 6.0, 200.0, 30.0), bold(15.0), t.strong);
                match self.typing.as_ref().filter(|q| q.0 == Hit::Name) {
                    Some((_, f)) => { let r = rect(x + w - 210.0, y + 5.0, 210.0, 32.0); c.round(r, k.round(8.0), t.card); c.edge(r, k.round(8.0), t.accent, 1.0); f.draw(c, &t, rect(r.x + 10.0, r.y, r.w - 20.0, r.h), text(13.0), "Name", true); k.hot(r, Hit::Name); }
                    None => { k.button("\u{E74E}", "Keep this look", "", x + w, y + 5.0, false, Hit::Keep); }
                }
                y += 46.0;
                if part.is_empty() { let s = "Looks you keep are listed here. They are small files: drop one from somebody else on this window to wear it."; let h = height(s, text(12.5), w - 4.0); c.lines(s, rect(x + 2.0, y, w - 4.0, h + 4.0), text(12.5), t.ash); y += h + 8.0; }
            }
            for (n, q) in part.iter().enumerate() {
                let r = rect(x + (n % 2) as f32 * (cw + 12.0), y + (n / 2) as f32 * (ch + 36.0), cw, ch);
                if !k.view.get().is_none_or(|v| r.bottom() + 36.0 > v.y && r.y < v.bottom()) { continue; }
                match &q.image { Some(i) => c.image(i, r, k.round(11.0), 1.0), None => c.round(r, k.round(11.0), t.card) }
                let over = k.over(q.hit) || q.drop.is_some_and(|d| k.over(d));
                if q.worn { c.edge(r, k.round(11.0), t.accent, 2.0); } else { c.edge(r, k.round(11.0), if over { t.ash } else { t.line }, 1.0); }
                k.hot(rect(r.x, r.y, r.w, r.h + 28.0), q.hit);
                k.say(&q.name, rect(r.x + 4.0, r.bottom() + 3.0, r.w - 40.0, 24.0), medium(12.5), if q.worn || over { t.strong } else { t.text });
                if let Some(d) = q.drop.filter(|_| over) { k.sign(sign::BIN, rect(r.right() - 27.0, r.bottom() + 2.0, 26.0, 25.0), 12.0, false, d); }
            }
            y += part.len().div_ceil(2) as f32 * (ch + 36.0);
        }
        y
    }
    fn paint_fields(&self, k: &Kit<Hit>, g: Group, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        for f in FIELDS.iter().filter(|f| f.group == g && self.look.matters(f)) {
            let wide = w - 32.0 - room(f.kind);
            let hn = if f.note.is_empty() { 0.0 } else { height(f.note, text(12.0), wide) };
            let picks = self.picker.as_ref().filter(|p| p.name == f.name);
            let (h, own) = (if f.note.is_empty() { 50.0 } else { 40.0 + hn }, self.look.own(f.name));
            let all = h + if picks.is_some() { 172.0 } else { 0.0 };
            let r = rect(x, y, w, all);
            y += all + 5.0;
            if !k.view.get().is_none_or(|v| r.bottom() > v.y && r.y < v.bottom()) { continue; }
            c.round(r, k.round(11.0), t.card);
            let name = look::label(f.name);
            let ny = if f.note.is_empty() { r.y + 15.0 } else { r.y + 9.0 };
            k.say(&name, rect(r.x + 16.0, ny, wide, 20.0), medium(13.0), t.strong);
            if !f.note.is_empty() { c.lines(f.note, rect(r.x + 16.0, ny + 21.0, wide, hn + 4.0), text(12.0), t.ash); }
            let (mid, right) = (r.y + h / 2.0, r.right() - 14.0);
            let nw = width(&name, medium(13.0));
            if own && !matches!(f.kind, Kind::Switch) && nw + 26.0 < wide { k.sign("\u{E7A7}", rect(r.x + 20.0 + nw, ny - 1.0, 22.0, 22.0), 10.0, false, Hit::Usual(f.name)); }
            let v = self.look.get(f.name).to_string();
            match f.kind {
                Kind::Number(low, high, ..) => { k.slide(rect(right - 216.0, mid - 12.0, 150.0, 24.0), (v.parse::<f32>().unwrap_or(low) - low) / (high - low), Hit::Slide(f.name)); c.text(&shown(f, &v), rect(right - 58.0, mid - 12.0, 58.0, 24.0), text(12.0), t.ash, Align::Right); }
                Kind::Switch => k.switch(right - 40.0, mid - 11.0, v == "yes", Hit::Switch(f.name)),
                Kind::Choice(_) | Kind::Font => {
                    let s = if v.is_empty() { "From the look".to_string() } else { shown(f, &v) };
                    let bw = (width(&s, medium(12.5)).ceil() + 40.0).min(room(f.kind) - 10.0);
                    let (b, hit) = (rect(right - bw, mid - 16.0, bw, 32.0), if f.kind == Kind::Font { Hit::Font } else { Hit::Choice(f.name) });
                    c.round(b, k.round(9.0), if k.over(hit) { t.over() } else { t.fold });
                    k.say(&s, rect(b.x + 12.0, b.y, bw - 36.0, 32.0), medium(12.5), t.strong);
                    c.glyph(if f.kind == Kind::Font { sign::RIGHT } else { sign::DOWN }, rect(b.right() - 26.0, b.y, 20.0, 32.0), 8.5, t.ash);
                    k.hot(b, hit);
                }
                Kind::Colour => {
                    let b = rect(right - 28.0, mid - 14.0, 28.0, 28.0);
                    let col = self.colour(f.name);
                    c.round(b, k.round(8.0), Color(col, 1.0));
                    c.edge(b, k.round(8.0), t.faint.seen(t.card, 3.0), 1.0);
                    c.text(&if v.is_empty() { "From the look".into() } else { format!("{col:06X}") }, rect(right - 160.0, mid - 14.0, 122.0, 28.0), text(12.0), t.ash, Align::Right);
                    k.hot(rect(right - 160.0, mid - 16.0, 164.0, 32.0), Hit::Colour(f.name));
                }
                Kind::Picture | Kind::File => {
                    let mut left = right;
                    if f.kind == Kind::Picture { left = k.button("", "Folder", "", left, mid - 16.0, false, Hit::Folder) - 6.0; }
                    left = k.button("", "Choose", "", left, mid - 16.0, false, Hit::File(f.name));
                    let from = r.x + 50.0 + nw;
                    if !v.is_empty() && left - from > 50.0 { k.say(&preview::file_name(&v), rect(from, ny, left - from - 10.0, 20.0), text(12.0), t.ash); }
                }
            }
            if let Some(p) = picks { self.paint_picker(k, p, rect(r.x + 16.0, r.y + h, r.w - 32.0, 158.0)); }
        }
        y
    }
    fn paint_picker(&self, k: &Kit<Hit>, p: &Picker, r: Rect) {
        let (c, t) = (k.c, k.t);
        let s = rect(r.x, r.y, r.w, 88.0);
        let full = |v: u32| Color(v, 1.0);
        c.blend(s, k.round(8.0), (s.x, 0.0), (s.right(), 0.0), &[(0.0, full(0xFFFFFF)), (1.0, full(hsv(p.hue, 1.0, 1.0)))]);
        c.blend(s, k.round(8.0), (0.0, s.y), (0.0, s.bottom()), &[(0.0, Color(0, 0.0)), (1.0, full(0))]);
        let q = (s.x + s.w * p.full, s.y + s.h * (1.0 - p.light));
        c.clipped(s.inset(-1.0), || { c.edge(rect(q.0 - 7.0, q.1 - 7.0, 14.0, 14.0), 7.0, Color(0, 0.5), 1.0); c.edge(rect(q.0 - 6.0, q.1 - 6.0, 12.0, 12.0), 6.0, full(0xFFFFFF), 2.0); });
        k.hot(s, Hit::Shade);
        let b = rect(r.x, s.bottom() + 11.0, r.w, 14.0);
        c.blend(b, 7.0, (b.x, 0.0), (b.right(), 0.0), &[0, 1, 2, 3, 4, 5, 6].map(|n| (n as f32 / 6.0, full(hsv(n as f32 / 6.0 % 1.0, 1.0, 1.0)))));
        let x = b.x + b.w * p.hue;
        c.round(rect(x - 4.0, b.y - 3.0, 8.0, 20.0), 4.0, Color(0, 0.4));
        c.round(rect(x - 3.0, b.y - 2.0, 6.0, 18.0), 3.0, full(0xFFFFFF));
        k.hot(rect(b.x, b.y - 4.0, b.w, 22.0), Hit::Hue);
        let e = rect(r.x, b.bottom() + 11.0, 120.0, 30.0);
        c.round(e, k.round(8.0), t.fold);
        let inner = rect(e.x + 10.0, e.y, e.w - 20.0, e.h);
        match self.typing.as_ref().filter(|q| q.0 == Hit::Hex) { Some((_, f)) => { c.edge(e, k.round(8.0), t.accent, 1.0); f.draw(c, &t, inner, text(12.5), "RRGGBB", true); } None => k.say(&format!("{:06X}", hsv(p.hue, p.full, p.light)), inner, text(12.5), t.strong) }
        k.hot(e, Hit::Hex);
    }
    fn paint_plugins(&self, k: &Kit<Hit>, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t) = (k.c, k.t);
        let say = |s: &str, y: f32| { let h = height(s, text(12.5), w - 4.0); c.lines(s, rect(x + 2.0, y, w - 4.0, h + 4.0), text(12.5), t.ash); y + h + 12.0 };
        if self.plugins.is_empty() {
            y = say("A plugin is a small program that runs inside Spotify. One belongs to Hyper-Suite: it brings likes, the queue and the lyrics to the bar. You can drop scripts of your own on this window; they wait here until then.", y);
            y = say("This needs Spicetify, a free program by other people. It is downloaded once from github.com, about 10 MB, and checked before it is used. GitHub sees the address of your connection, and nothing about you or your music is sent. Spotify closes for a moment.", y);
            if self.busy { k.say("One moment", rect(x + 2.0, y, w, 32.0), medium(13.0), t.strong); } else { let bw = Kit::<Hit>::wide("", "Download Spicetify", ""); k.button("", "Download Spicetify", "", x + bw, y, false, Hit::AddPlugins); }
            return y + 40.0;
        }
        y = say("They run inside Spotify and can do there what you can, so only add what you trust.", y);
        if !self.ready && !self.busy {
            y = say("Spicetify is missing or too old, so changes here do not reach Spotify. It is downloaded from github.com, about 10 MB.", y);
            k.button("", "Download Spicetify", "", x + Kit::<Hit>::wide("", "Download Spicetify", ""), y, false, Hit::AddPlugins);
            y += 44.0;
        }
        for (n, p) in self.plugins.iter().enumerate() {
            let r = rect(x, y, w, if p.about.is_empty() { 44.0 } else { 56.0 });
            y = r.bottom() + 5.0;
            if !k.view.get().is_none_or(|v| r.bottom() > v.y && r.y < v.bottom()) { continue; }
            c.round(r, k.round(11.0), t.card);
            k.say(&p.title, rect(r.x + 16.0, r.y + if p.about.is_empty() { 12.0 } else { 8.0 }, w - 96.0, 20.0), medium(13.0), t.strong);
            if !p.about.is_empty() { k.say(&p.about, rect(r.x + 16.0, r.y + 29.0, w - 96.0, 18.0), text(12.0), t.ash); }
            k.switch(r.right() - 54.0, r.y + r.h / 2.0 - 11.0, p.on, Hit::Plugin(n));
        }
        y = say("Drop a script here to add one of your own.", y + 6.0);
        let bw = Kit::<Hit>::wide(sign::FOLDER, "Open the folder", "");
        k.button(sign::FOLDER, "Open the folder", "", x + bw, y - 4.0, false, Hit::PluginFolder);
        if !self.busy { k.button(sign::BIN, "Remove the plugins", "", x + bw + 8.0 + Kit::<Hit>::wide(sign::BIN, "Remove the plugins", ""), y - 4.0, false, Hit::RemovePlugins); }
        say("Removing deletes Spicetify as well. Your own scripts stay in the folder.", y + 40.0)
    }
    fn paint_fonts(&self, k: &Kit<Hit>, x: f32, mut y: f32, w: f32) -> f32 {
        let (c, t, now) = (k.c, k.t, self.look.get("font"));
        k.button(sign::LEFT, "Text", "", x + Kit::<Hit>::wide(sign::LEFT, "Text", ""), y, false, Hit::Back);
        y += 42.0;
        for (n, f) in std::iter::once("").chain(self.fonts.iter().map(String::as_str)).enumerate() {
            let r = rect(x, y, w, 34.0);
            y += 36.0;
            if !k.view.get().is_none_or(|v| r.bottom() > v.y && r.y < v.bottom()) { continue; }
            let on = f == now;
            if on { c.round(r, k.round(8.0), t.raised); } else if k.over(Hit::PickFont(n)) { c.round(r, k.round(8.0), t.fold); }
            k.say(if n == 0 { "From the look" } else { f }, rect(r.x + 14.0, r.y, r.w - 60.0, r.h), medium(13.0), if on { t.strong } else { t.text });
            if on { c.glyph(sign::CHECK, rect(r.right() - 38.0, r.y, 26.0, r.h), 12.0, t.mark()); }
            k.hot(r, Hit::PickFont(n));
        }
        y
    }
}
