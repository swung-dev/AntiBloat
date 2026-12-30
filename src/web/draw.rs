//! What is seen of BloatBrowser around the page.
use super::*;
use crate::ui::Theme;

const EDGE: f32 = 18.0; // room for the shadow of the suggestions
const ROW: f32 = 38.0;
pub(super) const LINE: f32 = 58.0;

/// A page without a picture of its own gets its first letter
fn face(c: &Canvas, t: &Theme, r: Rect, icon: Option<&Image>, name: &str) {
    if let Some(i) = icon { return c.image(i, r, 3.0, 1.0); }
    c.round(r, r.w * 0.28, t.raised);
    let l: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    if l.is_empty() { c.glyph("\u{E774}", r, r.w * 0.7, t.ash); } else { c.text(&l, r, medium(r.w * 0.62), t.text, Align::Center); }
}
impl Window {
    pub(super) fn paint(&mut self) {
        if self.surface.w == 0 || self.tabs.is_empty() { return; }
        let t = theme().whole();
        let (mut hots, mut acts, mut tall) = (vec![], vec![], 0.0);
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            if !self.film {
                self.paint_own(&k, &mut acts, &mut tall);
                self.paint_tabs(&k);
                self.paint_tools(&k);
                self.paint_bars(&k);
            }
            hots = k.hots.take();
        });
        self.hots = hots;
        self.acts = acts;
        let at = self.at;
        self.tabs[at].tall = tall;
        self.put();
    }
    /// Only what is above the page: for the caret and the ring that turns
    pub(super) fn paint_head(&mut self) {
        if self.surface.w == 0 || self.tabs.is_empty() || self.film { return; }
        let t = theme().whole();
        let r = rect(0.0, 0.0, self.w, self.top());
        let mut hots = vec![];
        self.surface.touch(self.scale, r, |c| {
            c.fill(r, t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            self.paint_tabs(&k);
            self.paint_tools(&k);
            self.paint_bars(&k);
            hots = k.hots.take();
        });
        self.hots.retain(|h| matches!(h.1, Hit::Own(..) | Hit::Site(_) | Hit::Seek));
        self.hots.append(&mut hots);
        unsafe { let dc = GetDC(Some(self.me)); self.surface.stamp_to(dc, &RECT { left: 0, top: 0, right: self.surface.w, bottom: (r.h * self.scale) as i32 }); ReleaseDC(Some(self.me), dc); }
    }
    /// The page lies over the rest and is not ours to draw
    fn put(&self) { let b = self.bounds(); let page = self.tab().own.is_none() && self.tab().page.is_some(); unsafe { let dc = GetDC(Some(self.me)); self.surface.stamp_to(dc, &RECT { left: 0, top: 0, right: self.surface.w, bottom: if page { b.top } else { self.surface.h } }); ReleaseDC(Some(self.me), dc); } }
    /// How many tabs fit, the first of them, and how wide they are
    fn tabs_lay(&self) -> (usize, usize, f32) { let room = self.w - 126.0 - 34.0 - 14.0 - if self.private { 74.0 } else { 0.0 }; let n = self.tabs.len(); let most = ((room - 26.0) / 40.0).max(1.0) as usize; if n <= most { (0, n, (room / n as f32).clamp(40.0, 224.0)) } else { (self.at.saturating_sub(most / 2).min(n - most), most, 40.0) } }
    pub(super) fn tab_at(&self, x: f32) -> usize { let (from, many, w) = self.tabs_lay(); let x = x - 8.0 - if self.private { 74.0 } else { 0.0 }; (from + (x / w).max(0.0) as usize).min(from + many - 1).min(self.tabs.len() - 1) }
    fn paint_tabs(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let (from, many, w) = self.tabs_lay();
        let mut x = 8.0;
        if self.private { c.glyph("\u{E727}", rect(10.0, 5.0, 24.0, 30.0), 13.0, t.ash); k.say("Private", rect(35.0, 5.0, 50.0, 30.0), medium(12.0), t.ash); x += 74.0; }
        for n in from..from + many {
            let tab = &self.tabs[n];
            let mut r = rect(x + (n - from) as f32 * w, 5.0, w - 3.0, 31.0);
            if let Some((m, off, true)) = self.pull && m == n { let mut p = win::pointer(); unsafe { let _ = ScreenToClient(self.me, &mut p); } r.x = (p.x as f32 / self.scale - off).clamp(8.0, self.w - 170.0); }
            let on = n == self.at;
            let over = matches!(self.hover, Some(Hit::Tab(m) | Hit::TabClose(m) | Hit::TabSound(m)) if m == n);
            if on { c.round(r, k.round(9.0), t.raised); } else if over { c.round(r, k.round(9.0), t.fold); }
            k.hot(r, Hit::Tab(n));
            let small = r.w < 78.0;
            let i = rect(if small { r.x + (r.w - 16.0) / 2.0 } else { r.x + 10.0 }, r.y + 7.5, 16.0, 16.0);
            // Too narrow for both: the cross takes the place of the picture under the pointer
            if small && on && over { let b = rect(r.x + (r.w - 22.0) / 2.0, r.y + 4.5, 22.0, 22.0); if k.over(Hit::TabClose(n)) { c.round(b, k.round(6.0), t.over()); } c.glyph("\u{E8BB}", b, 8.0, t.strong); k.hot(b, Hit::TabClose(n)); continue; }
            if tab.loads {
                // A piece of a ring that goes round
                let p: Vec<(f32, f32)> = (0..=10).map(|j| { let a = (self.spin + j as f32 * 0.07) * std::f32::consts::TAU; (i.x + 8.0 + a.sin() * 6.2, i.y + 8.0 - a.cos() * 6.2) }).collect();
                c.oval(i.inset(1.8), t.faint, Some(1.8));
                c.poly(&p, false, t.accent, Some(1.8));
            } else if let Some(o) = &tab.own && !matches!(o, Own::Error(_) | Own::Crash) { c.glyph(match o { Own::Home => "\u{E710}", Own::Settings => sign::GEAR, Own::Past => "\u{E81C}", Own::Marks => "\u{E734}", Own::Loads => "\u{E896}", _ => "\u{E7BA}" }, i, 12.0, t.ash); } else { let stored = if tab.icon.is_none() && !self.private { icon_of(&tab.url) } else { None }; face(c, &t, i, tab.icon.as_deref().or(stored.as_deref()), words::bare(words::host(&tab.url))); }
            if small { continue; }
            let mut right = r.right() - 5.0;
            { let b = rect(right - 22.0, r.y + 4.5, 22.0, 22.0); if on || over { if k.over(Hit::TabClose(n)) { c.round(b, k.round(6.0), t.over()); } c.glyph("\u{E8BB}", b, 8.0, if on { t.strong } else { t.ash }); k.hot(b, Hit::TabClose(n)); right = b.x; } }
            if tab.sound || tab.muted { let b = rect(right - 20.0, r.y + 4.5, 20.0, 22.0); c.glyph(if tab.muted { sign::SOUND[0] } else { sign::SOUND[2] }, b, 10.5, if k.over(Hit::TabSound(n)) { t.strong } else { t.ash }); k.hot(b, Hit::TabSound(n)); right = b.x; }
            let asleep = tab.page.as_ref().is_some_and(|p| p.rests) || tab.want.is_some() && !tab.comes;
            k.say(&tab.name(), rect(i.right() + 8.0, r.y, (right - i.right() - 10.0).max(0.0), r.h), if on { medium(12.5) } else { text(12.5) }, if on { t.strong } else if asleep { t.ash } else { t.text });
        }
        x += many as f32 * w + 2.0;
        if many < self.tabs.len() { k.sign(sign::DOWN, rect(x, 7.0, 26.0, 27.0), 9.0, false, Hit::All); x += 28.0; }
        k.sign("\u{E710}", rect(x, 6.0, 29.0, 29.0), 11.5, false, Hit::New);
        k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
    }
    fn paint_tools(&self, k: &Kit<Hit>) {
        let (c, t, tab) = (k.c, k.t, self.tab());
        let y = TABS + 5.0;
        let sign_at = |s: &str, x: f32, on: bool, h: Hit| { let r = rect(x, y, 31.0, 31.0); if on { k.sign(s, r, 13.0, false, h); } else { c.glyph(s, r, 13.0, t.faint); } };
        let page = tab.own.is_none() || matches!(tab.own, Some(Own::Error(_) | Own::Crash | Own::Missing(_)));
        sign_at("\u{E72B}", 8.0, tab.back, Hit::Back);
        sign_at("\u{E72A}", 40.0, tab.fore, Hit::Forward);
        sign_at(if tab.loads { "\u{E711}" } else { "\u{E72C}" }, 72.0, page, Hit::Reload);
        let mut right = self.w - 8.0;
        for (s, h) in [("\u{E712}", Hit::Menu), ("\u{E896}", Hit::Loads)] { let r = rect(right - 32.0, y, 31.0, 31.0); k.sign(s, r, 13.0, false, h); if h == Hit::Loads { self.progress(k, r); } right -= 33.0; }
        let r = rect(110.0, y, (right - 118.0).max(80.0), 31.0);
        let types = self.typing == "address";
        c.round(r, k.round(10.0), if types { t.back.mix(t.strong, 0.05) } else if k.over(Hit::Field) { t.over() } else { t.fold });
        if types { c.edge(r, k.round(10.0), t.accent.a(0.8), 1.2); }
        k.hot(r, Hit::Field);
        let mut x = r.x + 6.0;
        if types || !page { c.glyph(sign::SEARCH, rect(x, y, 26.0, 31.0), 12.0, t.ash); } else {
            let safe = tab.url.starts_with("https://");
            let b = rect(x, y + 3.0, 26.0, 25.0);
            if k.over(Hit::Lock) { c.round(b, k.round(7.0), t.over()); }
            c.glyph(if safe { "\u{E72E}" } else if tab.url.starts_with("http:") { "\u{E785}" } else { "\u{E8A5}" }, b, 11.5, if tab.url.starts_with("http:") { t.warn } else { t.ash });
            k.hot(b, Hit::Lock);
        }
        x += 30.0;
        let mut end = r.right() - 6.0;
        if page && !types && !tab.url.is_empty() {
            let on = self.marked();
            for (s, h, lit) in [(if on { "\u{E735}" } else { "\u{E734}" }, Hit::Star, on), ("\u{E83D}", Hit::Shield, self.guarded())] {
                if h == Hit::Shield && (!cfg().web.shield || !tab.url.starts_with("http")) { continue; }
                let b = rect(end - 26.0, y + 3.0, 26.0, 25.0);
                if k.over(h) { c.round(b, k.round(7.0), t.over()); }
                c.glyph(s, b, 12.0, if lit { t.strong } else { t.faint });
                k.hot(b, h);
                end = b.x - 2.0;
            }
        }
        if let Some(n) = &self.note { let w = width(n, medium(12.0)).ceil().min(320.0) + 14.0; if end - x > w + 90.0 { c.text(n, rect(end - w, y, w - 6.0, 31.0), medium(12.0), t.accent, Align::Right); end -= w; } }
        let room = rect(x, y, (end - x - 4.0).max(10.0), 31.0);
        if types { self.address.draw(c, &t, room, text(13.5), &format!("Search with {} or type an address", search().0), true); return; }
        if !page || tab.url.is_empty() { return k.say(&format!("Search with {} or type an address", search().0), room, text(13.5), t.ash); }
        // The site stands out, so that nobody is fooled by what stands around it
        let (a, b, rest) = words::shown(&tab.url);
        let f = text(13.5);
        let (wa, wb) = (width(&a, f), width(&b, medium(13.5)));
        c.clipped(room, || { k.say(&a, rect(x, y, wa + 4.0, 31.0), f, t.ash); k.say(&b, rect(x + wa, y, wb + 4.0, 31.0), medium(13.5), t.strong); k.say(&rest, rect(x + wa + wb, y, (room.right() - x - wa - wb).max(0.0), 31.0), f, t.ash); });
    }
    /// A ring around the sign for files while one comes
    fn progress(&self, k: &Kit<Hit>, r: Rect) {
        let Some(p) = shared(|s| { let l: Vec<&Load> = s.loads.iter().filter(|l| l.state == 0).collect(); if l.is_empty() { return None; } let (got, all) = l.iter().fold((0i64, 0i64), |a, l| (a.0 + l.got, a.1 + l.total.max(l.got))); Some(got as f32 / all.max(1) as f32) }) else { return };
        let line = rect(r.x + 5.0, r.bottom() - 4.0, r.w - 10.0, 2.5);
        k.c.round(line, 1.2, k.t.faint);
        k.c.round(rect(line.x, line.y, (line.w * p.clamp(0.0, 1.0)).max(2.5), 2.5), 1.2, k.t.accent);
    }
    fn paint_bars(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let mut y = TABS + TOOLS;
        if self.bar() > 0.0 {
            let mut x = 10.0;
            let marks = shared(|s| s.marks.clone());
            for (n, m) in marks.iter().enumerate().filter(|m| m.1.folder.is_empty()) {
                let name = if m.title.is_empty() { words::bare(words::host(&m.url)) } else { &m.title };
                let w = (width(name, text(12.0)).ceil() + 34.0).min(168.0);
                if x + w > self.w - 40.0 { break; }
                let r = rect(x, y + 1.0, w, 26.0);
                if k.over(Hit::Mark(n)) { c.round(r, k.round(7.0), t.over()); }
                face(c, &t, rect(r.x + 7.0, r.y + 6.0, 14.0, 14.0), icon_of(&m.url).as_deref(), words::bare(words::host(&m.url)));
                k.say(name, rect(r.x + 26.0, r.y, w - 32.0, 26.0), text(12.0), t.text);
                k.hot(r, Hit::Mark(n));
                x += w + 2.0;
            }
            k.sign("\u{E712}", rect(self.w - 36.0, y + 1.0, 28.0, 26.0), 11.0, false, Hit::MarkMore);
            y += BAR;
        }
        if let Some(a) = self.tab().asks.first() {
            c.fill(rect(0.0, y, self.w, ASK), t.fold);
            let left = k.button("", a.yes, "", self.w - 12.0, y + 7.0, true, Hit::Yes);
            let left = k.button("", a.no, "", left - 8.0, y + 7.0, false, Hit::No);
            c.glyph(match &a.what { What::Permission(_, _, 1) => "\u{E720}", What::Permission(_, _, 2) => "\u{E722}", What::Permission(..) => "\u{E72E}", What::Leave => "\u{E896}", _ => "\u{E8A7}" }, rect(8.0, y, 34.0, ASK), 14.0, t.strong);
            k.say(&a.text, rect(46.0, y, left - 58.0, ASK), medium(13.0), t.strong);
            y += ASK;
        }
        if let Some(f) = &self.find {
            let r = rect((self.w - 470.0).max(10.0), y + 5.0, 300.0f32.min(self.w - 180.0), 31.0);
            c.round(r, k.round(9.0), t.card);
            c.edge(r, k.round(9.0), if self.typing == "find" { t.ash } else { t.line }, 1.0);
            f.field.draw(c, &t, rect(r.x + 11.0, r.y, r.w - 86.0, r.h), text(13.0), "Find on this page", self.typing == "find");
            k.hot(r, Hit::FindField);
            if !f.field.is_empty() { c.text(&if f.many > 0 { format!("{} of {}", f.at.max(1), f.many) } else { "Nothing".into() }, rect(r.right() - 80.0, r.y, 70.0, r.h), text(12.0), t.ash, Align::Right); }
            for (i, (s, h)) in [("\u{E70E}", Hit::FindBack), ("\u{E70D}", Hit::FindNext), ("\u{E8BB}", Hit::FindClose)].into_iter().enumerate() { k.sign(s, rect(r.right() + 8.0 + i as f32 * 34.0, r.y, 31.0, 31.0), 10.5, false, h); }
        }
    }

    // Our own pages
    fn paint_own(&self, k: &Kit<Hit>, acts: &mut Vec<Do>, tall: &mut f32) {
        let (c, t, a) = (k.c, k.t, self.area());
        match &self.tab().own {
            None => { if self.tab().page.is_none() { c.text("The engine starts", rect(a.x, a.y + a.h / 2.0 - 20.0, a.w, 24.0), text(13.0), t.ash, Align::Center); } }
            Some(Own::Home) => self.paint_home(k, acts),
            Some(o @ (Own::Error(_) | Own::Crash | Own::Missing(_))) => {
                let (head, says) = match o { Own::Error(n) => (words::why(*n).to_string(), format!("{}{}", words::bare(words::host(&self.tab().url)), if (1..=5).contains(n) { ". Somebody could be reading along, so it is not opened" } else { "" })), Own::Crash => ("This page has crashed".into(), "The others go on".into()), Own::Missing(w) => ("The engine of Windows does not start".into(), w.clone()), _ => Default::default() };
                let y = a.y + (a.h * 0.32).max(30.0);
                c.glyph(if matches!(o, Own::Error(1..=5)) { "\u{E785}" } else { "\u{E7BA}" }, rect(a.x, y - 6.0, a.w, 40.0), 28.0, t.ash);
                c.text(&head, rect(a.x + 20.0, y + 46.0, a.w - 40.0, 28.0), medium(18.0), t.strong, Align::Center);
                c.text(&says, rect(a.x + 20.0, y + 76.0, a.w - 40.0, 22.0), text(13.0), t.ash, Align::Center);
                acts.push(if matches!(o, Own::Missing(_)) && api::installed().is_none() { Do::Engine } else { Do::Again });
                let name = if acts[0] == Do::Engine { "Get it from Microsoft" } else { "Try again" };
                k.button("", name, "", a.x + a.w / 2.0 + Kit::<Hit>::wide("", name, "") / 2.0, y + 114.0, true, Hit::Own(0, 0));
            }
            Some(o) => {
                let w = (a.w - 60.0).min(820.0);
                let x = a.x + (a.w - w) / 2.0;
                k.view.set(Some(a));
                c.clipped(a, || {
                    let mut y = a.y + 22.0 - self.scroll.now();
                    k.say(o.title(), rect(x + 2.0, y, 300.0, 34.0), medium(22.0), t.strong);
                    if *o != Own::Settings {
                        let r = rect(x + w - 260.0, y + 1.0, 260.0, 32.0);
                        c.round(r, k.round(9.0), t.card);
                        c.edge(r, k.round(9.0), if self.typing == "seek" { t.ash } else { t.line }, 1.0);
                        self.seek.draw(c, &t, rect(r.x + 11.0, r.y, r.w - 20.0, r.h), text(13.0), "Search", self.typing == "seek");
                        k.hot(r, Hit::Seek);
                    }
                    y += 48.0;
                    let compact = matches!(o, Own::Past | Own::Marks);
                    for l in self.lines() {
                        if l.group { k.say(&l.title, rect(x + 3.0, y + 8.0, w, 24.0), medium(13.0), t.ash); y += 38.0; continue; }
                        let h = if compact { 38.0 } else if l.about.is_empty() { 48.0 } else { LINE };
                        let r = rect(x, y, w, h);
                        y += h + if compact { 0.0 } else { 5.0 };
                        let n = acts.len();
                        acts.push(l.act.clone().unwrap_or(Do::Again));
                        let base = n;
                        let seen = r.bottom() > a.y && r.y < a.bottom();
                        for b in &l.buttons { acts.push(b.1.clone()); }
                        if !seen { continue; }
                        let over = matches!(self.hover, Some(Hit::Own(m, 0)) if m == n);
                        if !compact { c.round(r, k.round(11.0), t.card); } else if over { c.round(r, k.round(8.0), t.fold); }
                        if l.act.is_some() && l.on.is_none() { k.hot(r, Hit::Own(n, 0)); }
                        let mut right = r.right() - 12.0;
                        if let Some(on) = l.on { k.switch(right - 42.0, r.y + (h - 22.0) / 2.0, on, Hit::Own(n, 0)); right -= 58.0; }
                        for (i, b) in l.buttons.iter().enumerate().rev() {
                            let hit = Hit::Own(base + 1 + i, 0);
                            if b.0.chars().count() == 1 { let q = rect(right - 30.0, r.y + (h - 30.0) / 2.0, 30.0, 30.0); if !compact || over || k.over(hit) { k.sign(&b.0, q, 9.0, false, hit); } else { k.hot(q, hit); } right -= 34.0; } else { right = k.button("", &b.0, "", right, r.y + (h - 32.0) / 2.0, false, hit) - 8.0; }
                        }
                        let left = if compact { face(c, &t, rect(r.x + 10.0, r.y + 11.0, 16.0, 16.0), if let Some(Do::Open(u)) = &l.act { icon_of(u) } else { None }.as_deref(), &l.about); r.x + 38.0 } else { c.glyph(l.sign, rect(r.x + 9.0, r.y, 34.0, h), 14.5, if l.bad { t.warn } else { t.ash }); r.x + 50.0 };
                        let room = (right - left - 8.0).max(20.0);
                        if compact { let tw = (width(&l.title, text(13.0)).ceil() + 4.0).min(room * 0.62); k.say(&l.title, rect(left, r.y, tw, h), text(13.0), t.strong); k.say(&l.about, rect(left + tw + 10.0, r.y, (room - tw - 10.0).max(0.0), h), text(12.0), t.ash); } else if l.about.is_empty() { k.say(&l.title, rect(left, r.y, room, h), medium(13.5), t.strong); } else { k.say(&l.title, rect(left, r.y + 9.0, room, 21.0), medium(13.5), t.strong); k.say(&l.about, rect(left, r.y + 30.0, room, 18.0), text(12.0), if l.bad { t.warn } else { t.ash }); }
                        if let Some(p) = l.part { let b = rect(left, r.bottom() - 6.0, room, 2.5); c.round(b, 1.2, t.raised); c.round(rect(b.x, b.y, (b.w * p).max(2.5), 2.5), 1.2, t.accent); }
                    }
                    *tall = y + self.scroll.now() - a.y + 20.0;
                });
                k.view.set(None);
                let most = (*tall - a.h).max(0.0);
                if most > 0.0 { let long = (a.h * a.h / *tall).max(30.0); c.round(rect(a.right() - 7.0, a.y + 4.0 + (a.h - 8.0 - long) * (self.scroll.now() / most).clamp(0.0, 1.0), 4.0, long), 2.0, t.faint); }
            }
        }
    }
    fn paint_home(&self, k: &Kit<Hit>, acts: &mut Vec<Do>) {
        let (c, t, a) = (k.c, k.t, self.area());
        if self.private {
            let y = a.y + a.h * 0.34;
            c.glyph("\u{E727}", rect(a.x, y - 46.0, a.w, 40.0), 28.0, t.ash);
            c.text("A private window", rect(a.x, y, a.w, 30.0), medium(18.0), t.strong, Align::Center);
            for (n, s) in ["It forgets pages, cookies and what you type when you close it.", "Files you save and bookmarks you make stay. Your provider and the sites still see you."].iter().enumerate() { c.text(s, rect(a.x + 20.0, y + 34.0 + n as f32 * 21.0, a.w - 40.0, 20.0), text(13.0), t.ash, Align::Center); }
            return;
        }
        let often = shared(|s| s.past.often(8));
        if often.is_empty() { return c.text("Sites you visit often will stand here", rect(a.x, a.y + a.h * 0.4, a.w, 24.0), text(13.0), t.ash, Align::Center); }
        let cols = ((a.w - 40.0) / 128.0).floor().clamp(2.0, 4.0) as usize;
        let lines = often.len().div_ceil(cols);
        let (w, h) = (128.0, 104.0);
        let (x0, y0) = (a.x + (a.w - w * cols.min(often.len()) as f32) / 2.0, a.y + ((a.h - h * lines as f32) * 0.4).max(16.0));
        for (n, v) in often.iter().enumerate() {
            let r = rect(x0 + (n % cols) as f32 * w, y0 + (n / cols) as f32 * h, w - 8.0, h - 8.0);
            if r.bottom() > a.bottom() { break; }
            if k.over(Hit::Site(n)) { c.round(r, k.round(12.0), t.fold); }
            let name = words::bare(words::host(&v.url));
            let i = rect(r.x + (r.w - 40.0) / 2.0, r.y + 14.0, 40.0, 40.0);
            // Small pictures on a tile, because most sites give only small ones
            match icon_of(&v.url) { Some(p) => { c.round(i, k.round(11.0), t.raised); c.image(&p, i.inset(9.0), 3.0, 1.0); } None => face(c, &t, i, None, name) }
            c.text(name, rect(r.x + 6.0, r.y + 62.0, r.w - 12.0, 20.0), text(12.0), t.text, Align::Center);
            k.hot(r, Hit::Site(n));
            acts.push(Do::Open(v.url.clone()));
        }
    }
}

/// The suggestions. They take no focus, so that typing goes on.
struct List { me: HWND, owner: HWND, surface: Surface, scale: f32, rows: usize }
impl View for List {
    fn message(&mut self, m: u32, _: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let row = || { let (_, y) = win::spot(l, self.scale); let n = ((y - EDGE - 6.0) / ROW).floor(); (n >= 0.0 && (n as usize) < self.rows).then_some(n as usize) };
        match m { WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)), WM_MOUSEMOVE => if let Some(n) = row() { win::post(self.owner, PICKED, n, 1); }, WM_LBUTTONDOWN | WM_MBUTTONDOWN => if let Some(n) = row() { win::post(self.owner, PICKED, n, if m == WM_MBUTTONDOWN { 2 } else { 0 }); }, _ => return None }
        DONE
    }
    fn cursor(&self, _: LPARAM) -> PCWSTR { IDC_HAND }
}
pub(super) fn list(old: HWND, owner: HWND, at: POINT, w: f32, scale: f32, hints: &[Hint], pick: Option<usize>) -> HWND {
    let mut h = old;
    if h.is_invalid() {
        let mut s = win::floating("AntiBloat.BrowserList");
        s.ex |= WS_EX_NOACTIVATE;
        s.owner = Some(owner);
        let Ok((n, v)) = win::open(List { me: HWND::default(), owner, surface: Surface::default(), scale, rows: 0 }, s) else { return HWND::default() };
        v.borrow_mut().me = n;
        h = n;
    }
    let Some(v) = win::find(h) else { return HWND::default() };
    let mut v = v.borrow_mut();
    let l = unsafe { &mut *(&mut *v as *mut dyn View as *mut List) };
    let t = theme().whole();
    let tall = hints.len() as f32 * ROW + 12.0;
    (l.scale, l.rows) = (scale, hints.len());
    l.surface.size(((w + 2.0 * EDGE) * scale) as i32, ((tall + 2.0 * EDGE) * scale) as i32);
    l.surface.draw(scale, |c| {
        let k = Kit::<usize>::new(c, t, pick);
        let r = rect(EDGE, EDGE, w, tall);
        c.shadow(r, k.round(12.0), 13.0, t.shade(0.5));
        c.round(r, k.round(12.0), t.back.a(1.0));
        t.edge(c, r, k.round(12.0));
        for (n, x) in hints.iter().enumerate() {
            let r = rect(r.x + 6.0, r.y + 6.0 + n as f32 * ROW, w - 12.0, ROW - 1.0);
            if pick == Some(n) || pick.is_none() && n == 0 { c.round(r, k.round(8.0), t.raised); }
            c.glyph(match x.kind { store::Kind::Search => sign::SEARCH, store::Kind::Open => "\u{E774}", store::Kind::Mark => "\u{E735}", store::Kind::Past => "\u{E81C}" }, rect(r.x + 3.0, r.y, 32.0, r.h), 12.0, t.ash);
            let (a, b, z) = words::shown(&x.url);
            let more = match x.kind { store::Kind::Search => format!("Search with {}", search().0), store::Kind::Open => "Open".into(), _ => format!("{a}{b}{z}") };
            let name = if x.title.is_empty() { &more } else { &x.title };
            let room = r.w - 50.0;
            let tw = (width(name, medium(13.0)).ceil() + 3.0).min(room * 0.66);
            k.say(name, rect(r.x + 38.0, r.y, tw, r.h), medium(13.0), t.strong);
            if !x.title.is_empty() { k.say(&more, rect(r.x + 48.0 + tw, r.y, (room - tw - 10.0).max(0.0), r.h), text(12.0), t.ash); }
        }
    });
    l.surface.show(h, at.x - (EDGE * scale) as i32, at.y - (EDGE * scale) as i32 + 4, 1.0);
    unsafe { let _ = ShowWindow(h, SW_SHOWNA); }
    h
}
