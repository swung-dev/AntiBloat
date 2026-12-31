//! What is seen of the window, and what keys, the mouse and menus do.
use super::*;

impl Window {
    pub(super) fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            c.clear(Color(self.colours.back, 1.0));
            let k = Kit::new(c, t, self.hover);
            self.paint_panes(&k);
            if self.full.is_none() { self.paint_tabs(&k); }
            self.paint_find(&k);
            if let Some(s) = &self.toast { k.toast(s, self.w, self.h, Hit::Other); }
            self.paint_ask(&k);
            hots = k.hots.take();
        });
        self.hots = hots;
        (self.painted, self.waits) = (Instant::now(), false);
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_panes(&self, k: &Kit<Hit>) {
        let (c, t, cf) = (k.c, k.t, cfg());
        let (panes, edges) = self.lay();
        let body = self.body();
        if let Some(i) = &self.picture {
            let z = (body.w / i.w as f32).max(body.h / i.h as f32);
            let (w, h) = (i.w as f32 * z, i.h as f32 * z);
            c.clipped(body, || c.image(i, rect(body.x + (body.w - w) / 2.0, body.y + (body.h - h) / 2.0, w, h), 0.0, 1.0));
            c.fill(body, Color(self.colours.back, cf.term.dim.min(100) as f32 / 100.0));
        }
        let ground = Color(self.colours.back, 1.0);
        for (id, r) in &panes {
            let Some(p) = self.seen(*id) else { continue };
            k.hot(*r, Hit::Body(*id));
            let (area, chosen) = (self.inner(*r), self.at() == *id);
            let on = self.active && chosen && self.finds.is_none() && self.ask.is_none();
            let (shape, blinks) = p.term.shape.unwrap_or(([Shape::Bar, Shape::Block, Shape::Line][cf.term.cursor.min(2) as usize], true));
            let found = self.finds.as_ref().filter(|_| chosen);
            let show = Show {
                font: self.letters, cell: self.cell, px: 1.0 / self.scale, colours: &self.colours, marked: p.marked, found: found.map_or(&[], |f| &f.l), at: found.map(|f| f.at), link: self.link.filter(|l| l.0 == *id).map(|l| (l.1, l.2, l.3)),
                cursor: (p.term.shown && p.up == 0 && p.pty.is_some() && (!on || self.lit || !blinks)).then_some((shape, on)), accent: if t.accent.vivid() { t.accent } else { Color(self.colours.ink, 1.0) },
            };
            c.clipped(*r, || draw::draw(c, &p.term, area, p.first(), &show));
            // The others step back a little, so that one sees where one writes
            if panes.len() > 1 && !chosen { c.fill(*r, ground.a(0.24)); }
            let (all, h) = (p.term.screen() - p.term.first() + p.term.h, p.term.h);
            if all > h {
                let (long, over) = ((r.h * h as f32 / all as f32).max(26.0), k.over(Hit::Bar(*id)) || matches!(self.drag, Some(Drag::Bar(n, _)) if n == *id));
                let y = r.y + (r.h - long) * (1.0 - p.up as f32 / (all - h) as f32);
                if p.up > 0 || over { c.round(rect(r.right() - if over { 8.0 } else { 6.0 }, y + 3.0, if over { 5.0 } else { 3.0 }, long - 6.0), k.round(2.5), Color(self.colours.ink, if over { 0.5 } else { 0.28 })); }
                k.hot(rect(r.right() - 11.0, y, 11.0, long), Hit::Bar(*id));
            }
        }
        let thick = self.scale.round().max(1.0) / self.scale;
        for (n, (r, beside)) in edges.iter().enumerate() {
            let on = k.over(Hit::Edge(n)) || self.drag == Some(Drag::Edge(n));
            let (at, far) = (|v: f32| ((v + (GAP - thick) / 2.0) * self.scale).round() / self.scale, (GAP - thick) / 2.0);
            // Up to the line it ends at
            let ends = |from: f32, to: f32, least: f32, most: f32| { let a = if from > least + 0.5 { from - far } else { from }; (a, if to < most - 0.5 { to + far } else { to } - a) };
            let line = if *beside { let (y, h) = ends(r.y, r.bottom(), body.y, body.bottom()); rect(at(r.x), y, thick, h) } else { let (x, w) = ends(r.x, r.right(), body.x, body.right()); rect(x, at(r.y), w, thick) };
            c.fill(line, if on { t.ash } else { Color(self.colours.ink, 0.13) });
            k.hot(*r, Hit::Edge(n));
        }
    }
    /// Left edge of the first tab, and the room for all of them
    fn row(&self) -> (f32, f32) { let x = 8.0 + if self.admin { 26.0 } else { 0.0 }; (x, self.w - x - 126.0 - 34.0 * 3.0 - 14.0) }
    fn title(&self, t: &Tab) -> String { if t.name.is_empty() { self.seen(t.at).map_or(String::new(), Pane::title) } else { t.name.clone() } }
    /// All tabs are as wide as the longest title wants. The signs before it do not count: programs turn them like a wheel.
    pub(super) fn strip(&self) -> (usize, usize, f32) {
        let long = self.tabs.iter().map(|t| width(self.title(t).trim_start_matches(|c: char| !c.is_alphanumeric()), medium(12.0))).fold(0.0, f32::max);
        let (first, n, w) = strip(self.tabs.len(), self.now, self.row().1.max(60.0), 90.0, (long + 88.0).clamp(150.0, 320.0));
        (first, n, w.floor())
    }
    fn paint_tabs(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        c.fill(rect(0.0, 0.0, self.w, TOP), t.back.a(1.0));
        if self.admin { c.glyph(sign::SHIELD, rect(8.0, 4.0, 24.0, 26.0), 13.0, t.warn); }
        let ((x0, _), (first, n, w)) = (self.row(), self.strip());
        for (i, tab) in self.tabs.iter().enumerate().skip(first).take(n) {
            let mut r = rect(x0 + (i - first) as f32 * w, 4.0, w - 3.0, 26.0);
            if let (Some(Drag::Tab(off)), true) = (self.drag, i == self.now) { r.x = (self.pointer.0 - off).clamp(x0, (x0 + (n as f32 - 1.0) * w).max(x0)); }
            let (on, over) = (i == self.now, matches!(self.hover, Some(Hit::Tab(n) | Hit::Shut(n)) if n == i));
            // The chosen tab and the letters below it are one piece, if one can see it
            let one = on && self.colours.back != t.back.0;
            if one { c.clipped(rect(r.x, r.y, r.w, TOP - r.y), || c.round(Rect { h: TOP, ..r }, k.round(8.0), Color(self.colours.back, 1.0))); } else if on { c.round(r, k.round(8.0), t.raised); } else if over { c.round(r, k.round(8.0), t.fold); }
            let (p, name) = (self.seen(tab.at), self.title(tab));
            let ink = if one { Color(self.colours.ink, 1.0) } else if on { t.strong } else { t.ash };
            let mut left = r.x + 10.0;
            if let Some(p) = p { let at = rect((left * self.scale).round() / self.scale, r.y + 5.0, 16.0, 16.0); if let Some(i) = shell::icon(&p.shell.icon, (16.0 * self.scale).round() as i32) { c.image(&grey(&p.shell.icon, &i), at, 0.0, if on { 1.0 } else { 0.7 }); } else if p.shell.icon.is_empty() { c.glyph("\u{E756}", at, 12.0, ink); } left += 23.0; }
            let shut = over || on && w > 110.0;
            let right = r.right() - if shut { 26.0 } else { 10.0 };
            k.say(&name, rect(left, r.y, right - left, r.h), medium(12.0), ink);
            if tab.rings { c.round(rect(right - 7.0, r.y + 10.0, 6.0, 6.0), 3.0, t.accent); }
            if let Some(v) = p.and_then(|p| p.term.progress) { let (part, ink) = if v >= 300 { (1.0, t.bad) } else if v >= 200 { (1.0, t.ash) } else { (v as f32 / 100.0, if on { t.accent } else { t.ash }) }; c.round(rect(r.x + 10.0, r.bottom() - 2.0, (r.w - 20.0) * part, 2.0), k.round(1.0), ink); }
            k.hot(r, Hit::Tab(i));
            if shut { let q = rect(r.right() - 22.0, r.y + 4.0, 18.0, 18.0); if k.over(Hit::Shut(i)) { c.round(q, k.round(6.0), ink.a(0.16)); } c.glyph(sign::CLOSE, q, 7.5, ink); k.hot(q, Hit::Shut(i)); }
        }
        let mut x = x0 + n as f32 * w + 2.0;
        for (s, size, h) in [("\u{E710}", 10.5, Hit::New), (sign::DOWN, 9.0, Hit::More)] { k.sign(s, rect(x, 4.0, 28.0, 26.0), size, false, h); x += 29.0; }
        k.sign(sign::GEAR, rect(self.w - 126.0 - 34.0, 4.0, 28.0, 26.0), 12.0, false, Hit::Gear);
        k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
    }
    fn paint_find(&self, k: &Kit<Hit>) {
        let (Some(f), Some(r)) = (&self.finds, self.lay().0.iter().find(|p| p.0 == self.at()).map(|p| p.1)) else { return };
        let (c, t) = (k.c, k.t);
        let w = 330.0f32.min(r.w - 24.0);
        let b = rect(r.right() - w - 12.0, r.y + 8.0, w, 36.0);
        c.shadow(b, k.round(10.0), 10.0, t.shade(0.45));
        c.round(b, k.round(10.0), t.card);
        t.edge(c, b, k.round(10.0));
        k.hot(b, Hit::Other);
        let says = if f.what.is_empty() { String::new() } else if f.l.is_empty() { "None".into() } else { format!("{} of {}", f.at + 1, if f.l.len() > 5000 { "5000+".into() } else { f.l.len().to_string() }) };
        let field = rect(b.x + 12.0, b.y, w - 184.0, b.h);
        f.what.draw(c, &t, field, text(13.0), "Find", true);
        k.hot(field, Hit::Find);
        c.text(&says, rect(field.right(), b.y, 72.0, b.h), text(11.5), t.ash, Align::Right);
        let mut x = b.right() - 94.0;
        for (s, h) in [(sign::UP, Hit::Back), (sign::DOWN, Hit::Next), (sign::CLOSE, Hit::Done)] { k.sign(s, rect(x, b.y + 5.0, 28.0, 26.0), 9.5, false, h); x += 29.0; }
    }
    fn paint_ask(&self, k: &Kit<Hit>) {
        let Some((what, title, says, yes)) = &self.ask else { return };
        let (c, t) = (k.c, k.t);
        k.hots.borrow_mut().retain(|h| matches!(h.1, Hit::Min | Hit::Max | Hit::Close));
        c.fill(self.body(), Color(0, t.shade(0.4)));
        let w = 400.0f32.min(self.w - 24.0);
        let shown: Vec<String> = if let Ask::Paste(_, s) = what { s.lines().take(4).map(|l| l.chars().take(200).collect()).collect() } else { vec![] };
        let h = 116.0 + shown.len() as f32 * 17.0 + if shown.is_empty() { 0.0 } else { 12.0 };
        let r = rect((self.w - w) / 2.0, ((self.h - h) / 2.0).max(self.top()), w, h);
        c.shadow(r, k.round(14.0), 16.0, t.shade(0.6));
        c.round(r, k.round(14.0), t.back.a(1.0));
        t.edge(c, r, k.round(14.0));
        k.hot(r, Hit::Other);
        k.say(title, rect(r.x + 20.0, r.y + 15.0, w - 40.0, 22.0), medium(15.0), t.strong);
        k.say(says, rect(r.x + 20.0, r.y + 39.0, w - 40.0, 19.0), text(12.5), t.ash);
        for (n, s) in shown.iter().enumerate() { k.say(s, rect(r.x + 20.0, r.y + 66.0 + n as f32 * 17.0, w - 40.0, 17.0), Font(Face::Mono, 11.5, 400), t.text); }
        let x = k.button("", yes, "Enter", r.right() - 16.0, r.bottom() - 46.0, true, Hit::Yes);
        k.button("", "Leave it", "Esc", x - 8.0, r.bottom() - 46.0, false, Hit::No);
    }

    pub(super) fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    /// Line and cell at a point. `half`: the edge nearest to it, for marking.
    fn place(&self, id: isize, at: (f32, f32), half: bool) -> (usize, usize) {
        let (Some(r), Some(p)) = (self.area(id), self.seen(id)) else { return (0, 0) };
        let y = ((at.1 - r.y) / self.cell.1).floor().clamp(0.0, p.term.h as f32 - 1.0) as usize;
        let x = ((at.0 - r.x) / self.cell.0 + if half { 0.5 } else { 0.0 }).floor().clamp(0.0, p.term.w as f32) as usize;
        (p.first() + y, if half { x } else { x.min(p.term.w - 1) })
    }
    fn held() -> With { With { shift: win::held(VK_SHIFT), alt: win::held(VK_MENU), ctrl: win::held(VK_CONTROL) } }
    /// `true`: the program in the pane wanted it
    fn told(&mut self, id: isize, p: Press, d: Does, at: (f32, f32)) -> bool {
        let w = Self::held();
        if w.shift { return false; }
        let (n, x) = self.place(id, at, false);
        let Some(q) = self.seen(id).filter(|q| q.up == 0) else { return false };
        let y = n.saturating_sub(q.term.screen());
        let Some(d) = keys::mouse(p, d, w, (x, y), &q.term) else { return false };
        if let Some(t) = &q.pty { t.send(d); }
        true
    }

    pub(super) fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); },
            Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
            Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Tab(n) => return self.show(n), Hit::Shut(n) => return self.shut(Ask::Tab(n)),
            Hit::New => { let (s, f) = (self.shell(None), self.folder()); return self.open(s, f.as_deref(), None); }
            Hit::More => return self.menu_shells(), Hit::Gear => return self.menu_set(),
            Hit::Back => return self.step(-1), Hit::Next => return self.step(1), Hit::Done => return self.find_end(),
            Hit::Yes => if let Some((what, ..)) = self.ask.take() { self.shut_now(what); }, Hit::No => self.ask = None,
            _ => {}
        }
        self.paint();
    }
    pub(super) fn find_begin(&mut self) {
        let id = self.at();
        let mut what = self.finds.take().map(|f| f.what).unwrap_or_default();
        if let Some(p) = self.pane(id) && let Some(m) = p.marked.take() { let s = p.term.text(m.a, m.b, m.block); if !s.contains('\n') { what.put(&s); } }
        what.all();
        self.finds = Some(Finds { what, l: vec![], at: 0 });
        Field::beat(self.me, true);
        self.look(true);
        self.paint();
    }
    fn find_end(&mut self) { self.finds = None; Field::beat(self.me, false); self.wake(); self.paint(); }

    fn menu_shells(&mut self) {
        let mut l: Vec<Item> = self.shells.iter().map(|s| { let s = s.clone(); let image = shell::icon(&s.icon, (16.0 * self.scale).round() as i32); Item { image, ..self.entry(if s.icon.is_empty() { "\u{E756}" } else { "" }, s.name.clone(), "", move |v| { let f = v.folder(); if win::down(VK_MENU) { v.split(None, Some(s)); } else { v.open(s, f.as_deref(), None); } }) } }).collect();
        l.push(line());
        l.push(self.entry("\u{E8A9}", "Split", "Ctrl + Shift + D", |v| v.split(None, None)));
        if !self.admin { let (name, f) = (self.shell(None).name, self.folder()); l.push(item(sign::SHIELD, "New window as administrator", move || if let Ok(me) = std::env::current_exe() { crate::tasks::as_admin(&me.to_string_lossy(), &format!("--term -p \"{name}\"{}", f.map_or(String::new(), |f| format!(" -d \"{}\"", if f.ends_with('\\') { format!("{f}.") } else { f }))), true); })); }
        let found = shells::assistants();
        if !found.is_empty() { l.insert(self.shells.len(), line()); }
        for (n, (name, what)) in found.into_iter().enumerate() { l.insert(self.shells.len() + 1 + n, self.entry("\u{E99A}", name, "", move |v| { let (s, f) = (v.shell(None), v.folder()); v.assist(&what, s, f.as_deref(), win::down(VK_MENU)); })); }
        menu::show(l, self.below(Hit::More), false);
    }
    fn menu_set(&mut self) {
        let c = cfg();
        let t = &c.term;
        let more = |v: &Window, s, name: &str, f: fn(&mut Window)| v.entry(s, name.to_string(), "", f);
        let mut l = vec![more(self, "\u{E790}", "Colours", Window::menu_colours), more(self, "\u{E8D2}", "Letters", Window::menu_font), more(self, "\u{E756}", "Shell for new tabs", Window::menu_usual), more(self, "\u{E8AC}", "Cursor", Window::menu_cursor), line()];
        if t.picture.is_empty() { l.push(self.entry("\u{EB9F}", "Picture behind the letters", "", |v| choose_picture(v.me))); } else {
            let me = self.me.0 as isize;
            l.push(Item { live: Some((menu::Live::Slide(1.0 - t.dim as f32 / 100.0, 0.0), Box::new(move |x| if let menu::Live::Slide(v, _) = x { with(HWND(me as _), |w| { keep(|t| t.dim = 100 - (v * 100.0) as u32); w.paint(); }); }))), ..item("\u{EB9F}", "Picture behind the letters", || {}) });
            l.push(self.entry(sign::CLOSE, "Without the picture", "", |v| { keep(|t| t.picture.clear()); v.picture = None; v.paint(); }));
        }
        let me = self.me.0 as isize;
        l.push(line());
        for (name, on, f) in [("Right click pastes", t.right, (|t, on| t.right = on) as fn(&mut Terminal, bool)), ("The cursor does not blink", t.still, |t, on| t.still = on)] { l.push(Item { live: Some((menu::Live::Tick(on), Box::new(move |x| if let menu::Live::Tick(on) = x { with(HWND(me as _), |w| { keep(|t| f(t, on)); w.fresh(); }); }))), ..item("", name, || {}) }); }
        menu::show(l, self.below(Hit::Gear), false);
    }
    fn menu_colours(&mut self) {
        let now = cfg().term.colours.clone();
        let mut l = vec![self.choose("As Hyper".into(), draw::LOOKS.iter().all(|k| k.id != now), |t| t.colours.clear()), line()];
        l.extend(draw::LOOKS.iter().map(|k| self.choose(k.name.into(), now == k.id, move |t| t.colours = k.id.into())));
        menu::show(l, self.below(Hit::Gear), false);
    }
    fn menu_font(&mut self) {
        let now = cfg().term.font.clone();
        let mut l: Vec<Item> = ["", "Cascadia Mono", "Cascadia Code", "Consolas", "JetBrains Mono", "JetBrainsMono Nerd Font", "CaskaydiaCove Nerd Font", "Fira Code", "FiraCode Nerd Font", "Hack", "Source Code Pro", "IBM Plex Mono", "Iosevka", "Lucida Console", "Courier New"].into_iter().filter(|f| has_font(f)).map(|f| self.choose(if f.is_empty() { "Usual".into() } else { f.into() }, now == f, move |t| t.font = f.into())).collect();
        l.extend([line(), self.entry("\u{E8E8}", "Larger", "Ctrl + +", |v| v.zoom(v.letters + 1.0)), self.entry("\u{E8E7}", "Smaller", "Ctrl + -", |v| v.zoom(v.letters - 1.0))]);
        menu::show(l, self.below(Hit::Gear), false);
    }
    fn menu_usual(&mut self) { let now = self.shell(None).name; let l = self.shells.iter().map(|s| { let n = s.name.clone(); self.choose(n.clone(), n == now, move |t| t.shell = n) }).collect(); menu::show(l, self.below(Hit::Gear), false); }
    fn menu_cursor(&mut self) { let now = cfg().term.cursor; let l = ["Bar", "Block", "Line below"].into_iter().enumerate().map(|(n, s)| self.choose(s.into(), now == n as u32, move |t| t.cursor = n as u32)).collect(); menu::show(l, self.below(Hit::Gear), false); }
    fn menu_body(&mut self, id: isize, at: (f32, f32)) {
        let (n, x) = self.place(id, at, false);
        let Some(p) = self.seen(id) else { return };
        let (marked, folder, many, link) = (p.marked.is_some(), self.folder().filter(|f| Path::new(f).is_dir()), self.lay().0.len() > 1, p.term.address(n, x));
        let mut l = vec![];
        if let Some((a, ..)) = link { let b = a.clone(); l.extend([item(sign::OPEN, "Open the page", move || sys::start(&a, "")), self.entry("\u{E71B}", "Copy its address", "", move |v| { copy(v.me, &b); }), line()]); }
        if marked { l.push(self.entry("\u{E8C8}", "Copy", "Ctrl + C", |v| { v.take_copy(); })); }
        l.push(self.entry("\u{E77F}", "Paste", "Ctrl + V", |v| if let Some(s) = pasted(v.me) { v.paste(s); }));
        l.push(self.entry(sign::SEARCH, "Find", "Ctrl + Shift + F", |v| v.find_begin()));
        l.push(line());
        l.push(self.entry("\u{E8A9}", "Split", "Ctrl + Shift + D", |v| v.split(None, None)));
        if let Some(f) = folder { l.push(item(sign::FOLDER, "Open the folder", move || sys::ourselves(&format!("--files \"{}\"", if f.ends_with('\\') { format!("{f}.") } else { f })))); }
        l.push(self.entry("\u{E74D}", "Clear", "Ctrl + Shift + K", |v| v.clear()));
        l.push(self.entry(sign::CLOSE, if many { "Close this part" } else { "Close" }, "Ctrl + Shift + W", move |v| v.shut(Ask::Pane(id))));
        menu::show(l, win::pointer(), false);
    }
    fn clear(&mut self) { let id = self.at(); if let Some(p) = self.pane(id) { p.term.forget(); p.up = 0; p.marked = None; } self.send(vec![0x0C]); }

    /// Something else than text lies in the clipboard. Programs that take pictures look there themselves when they get the key, and Claude Code wants it with Alt on Windows.
    fn show_picture(&mut self) {
        let id = self.at();
        let runs = self.busy(&[id]);
        let Some(p) = self.seen(id) else { return };
        if runs.is_empty() && p.command.is_none() && !p.term.pastes { return; }
        let claude = runs.iter().chain([&p.name()]).any(|n| n.eq_ignore_ascii_case("claude"));
        let d = if claude { b"\x1bv".to_vec() } else { keys::key(VK_V, With { ctrl: true, ..Default::default() }, &p.term).unwrap_or_default() };
        self.send(d);
    }
    /// `true`: it was one of ours, or the program has it
    pub(super) fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let w = Self::held();
        if self.ask.is_some() { match k { VK_RETURN => self.act(Hit::Yes), VK_ESCAPE => self.act(Hit::No), _ => {} } return true; }
        if self.finds.is_some() {
            match k { VK_ESCAPE => { self.find_end(); return true; } VK_RETURN | VK_F3 => { self.step(if w.shift { 1 } else { -1 }); return true; } VK_UP => { self.step(-1); return true; } VK_DOWN => { self.step(1); return true; } _ => {} }
            let me = self.me;
            let d = self.finds.as_mut().map_or(Did::No, |f| f.what.key(k, me));
            if d == Did::Changed { self.look(true); }
            if d != Did::No { self.paint(); return true; }
        }
        let id = self.at();
        let (c, s, a) = (w.ctrl, w.shift, w.alt);
        let page = self.seen(id).map_or(1, |p| p.term.h as isize - 1);
        let n = self.tabs.len();
        match k {
            VK_T if c && s => self.act(Hit::New), VK_N if c && s => { let f = self.folder().unwrap_or_default(); sys::ourselves(&if f.is_empty() { "--term".into() } else { format!("--term -d \"{}\"", if f.ends_with('\\') { format!("{f}.") } else { f }) }); }
            VK_W if c && s => self.shut(Ask::Pane(id)), VK_D if c && s || a && s && !c => self.split(None, None),
            VK_OEM_PLUS | VK_ADD if a && s => self.split(Some(true), None), VK_OEM_MINUS | VK_SUBTRACT if a && s => self.split(Some(false), None),
            VK_TAB if c && n > 1 => self.show((self.now + if s { n - 1 } else { 1 }) % n), VK_TAB if c => {}
            VK_F if c && s => self.find_begin(), VK_K if c && s => self.clear(), VK_A if c && s => { if let Some(p) = self.pane(id) { p.marked = Some(Marked { a: (p.term.first(), 0), b: (p.term.screen() + p.term.h - 1, p.term.w), block: false }); } self.paint(); }
            VK_C if c && s => { self.take_copy(); } VK_C if c && !a && self.seen(id).is_some_and(|p| p.marked.is_some()) => { self.take_copy(); } VK_INSERT if c => { self.take_copy(); }
            VK_V if c && !a => match pasted(self.me).filter(|s| !s.is_empty()) { Some(s) => self.paste(s), None => self.show_picture() }, VK_INSERT if s => if let Some(s) = pasted(self.me) { self.paste(s); },
            VK_OEM_PLUS | VK_ADD if c && !a => self.zoom(self.letters + 1.0), VK_OEM_MINUS | VK_SUBTRACT if c && !a && !s => self.zoom(self.letters - 1.0), VK_0 | VK_NUMPAD0 if c && !a && !s => self.zoom(12.0),
            VK_OEM_COMMA if c => self.menu_set(), VK_F11 => self.whole(),
            VK_PRIOR if s && !c => self.scroll(id, page), VK_NEXT if s && !c => self.scroll(id, -page), VK_UP if c && s => self.scroll(id, 1), VK_DOWN if c && s => self.scroll(id, -1), VK_HOME if c && s => self.scroll(id, isize::MAX / 2), VK_END if c && s => self.scroll(id, isize::MIN / 2),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if a && !c && self.lay().0.len() > 1 => if s { self.pull(k) } else { self.move_to(k) },
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 | VK_7 | VK_8 | VK_9 if c && a && !win::held(VK_RMENU) && (k.0 - VK_1.0) as usize <= n => { let t = (k.0 - VK_1.0) as usize; if t < n { self.show(t); } }
            // Windows' own
            VK_F4 | VK_SPACE if a => return false,
            // AltGr, or Ctrl + Alt in its place
            _ if c && a && (win::held(VK_RMENU) || writes(self.me)) => return false,
            _ => { let Some(d) = self.seen(id).and_then(|p| keys::key(k, w, &p.term)) else { return false }; self.send(d); }
        }
        true
    }
    fn whole(&mut self) { let mut f = self.full.take(); win::whole(self.me, &mut f); self.full = f; self.resize(); self.fit(); self.paint(); }
    /// To the nearest split in a direction
    fn move_to(&mut self, k: VIRTUAL_KEY) {
        let l = self.lay().0;
        let Some(r) = l.iter().find(|p| p.0 == self.at()).map(|p| p.1) else { return };
        let mid = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let best = l.iter().filter(|(n, o)| *n != self.at() && match k { VK_LEFT => o.right() <= r.x, VK_RIGHT => o.x >= r.right(), VK_UP => o.bottom() <= r.y, _ => o.y >= r.bottom() }).min_by(|a, b| { let d = |o: &Rect| (mid(o).0 - mid(&r).0).abs() + (mid(o).1 - mid(&r).1).abs(); d(&a.1).total_cmp(&d(&b.1)) }).map(|p| p.0);
        if let Some(n) = best { self.tabs[self.now].at = n; self.name(); self.wake(); self.paint(); }
    }
    fn pull(&mut self, k: VIRTUAL_KEY) {
        let edges = self.lay().1;
        let flat = matches!(k, VK_LEFT | VK_RIGHT);
        let Some(mut n) = edges.iter().position(|e| e.1 == flat) else { return };
        if let Some((p, _)) = self.tabs[self.now].tree.part(&mut n) { *p = (*p + if matches!(k, VK_LEFT | VK_UP) { -0.03 } else { 0.03 }).clamp(0.12, 0.88); }
        self.fit();
        self.paint();
    }
    fn char(&mut self, c: u32) {
        if std::mem::take(&mut self.eaten) || self.ask.is_some() { return; }
        if self.finds.is_some() { if let Some(f) = &mut self.finds && f.what.char(c) == Did::Changed { self.look(true); } return self.paint(); }
        // Halves of a sign come one after the other
        let u = c as u16;
        let s = if (0xD800..0xDC00).contains(&u) { self.high = u; return; } else if (0xDC00..0xE000).contains(&u) { String::from_utf16(&[std::mem::take(&mut self.high), u]).unwrap_or_default() } else { char::from_u32(c).map(String::from).unwrap_or_default() };
        if s.is_empty() || s.chars().any(char::is_control) { return; }
        self.send(if win::held(VK_MENU) && !win::held(VK_CONTROL) { format!("\x1b{s}") } else { s }.into_bytes());
    }

    fn down(&mut self, at: (f32, f32), press: Press) {
        let Some(h) = self.hit(at) else { return };
        // How often it was pressed at this place
        let same = (at.0 - self.last.0.0).abs() + (at.1 - self.last.0.1).abs() < 6.0 && self.last.1.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128;
        let times = if same && press == Press::Left { self.last.2 % 3 + 1 } else { 1 };
        self.last = (at, Instant::now(), times);
        match h {
            Hit::Body(id) => {
                if self.at() != id { self.tabs[self.now].at = id; self.name(); self.wake(); }
                if self.told(id, press, Does::Goes, at) { self.drag = Some(Drag::Program(id, press)); }
                else if press == Press::Left {
                    let w = Self::held();
                    let (cell, edge) = (self.place(id, at, false), self.place(id, at, true));
                    if w.ctrl && let Some((a, ..)) = self.seen(id).and_then(|p| p.term.address(cell.0, cell.1)) { return sys::start(&a, ""); }
                    let Some(p) = self.pane(id) else { return };
                    let (from, to) = match times { 2 => { let (a, b) = p.term.word(cell.0, cell.1); ((cell.0, a), (cell.0, b)) } 3 => ((cell.0, 0), (cell.0, p.term.w)), _ => (edge, edge) };
                    // Shift goes on from where it began
                    if w.shift && times == 1 && let Some(m) = &mut p.marked { m.b = edge; } else { p.marked = Some(Marked { a: from, b: to, block: w.alt }); }
                    let a = p.marked.map_or(from, |m| m.a);
                    self.drag = Some(Drag::Mark(id, times, if w.shift && times == 1 { a } else { from }, to));
                } else if press == Press::Middle && let Some(s) = pasted(self.me) { self.paste(s); }
            }
            Hit::Bar(id) => { let y = self.hots.iter().rev().find(|x| x.1 == h).map_or(0.0, |x| x.0.y); self.drag = Some(Drag::Bar(id, at.1 - y)); }
            Hit::Edge(n) => self.drag = Some(Drag::Edge(n)),
            Hit::Tab(n) if press == Press::Middle => return self.shut(Ask::Tab(n)),
            Hit::Tab(n) => { let x = self.hots.iter().find(|x| x.1 == h).map_or(0.0, |x| x.0.x); self.show(n); self.drag = Some(Drag::Tab(at.0 - x)); }
            Hit::Find => if let Some(f) = &mut self.finds { f.what.down(at.0, times == 2); },
            _ => {}
        }
        if press == Press::Left { unsafe { SetCapture(self.me); } }
        self.paint();
    }
    fn moved(&mut self, at: (f32, f32)) {
        self.pointer = at;
        match self.drag {
            Some(Drag::Mark(id, times, from, to)) => {
                let Some(r) = self.area(id) else { return };
                // Beyond the edge it goes on
                if at.1 < r.y { self.scroll(id, 1); } else if at.1 > r.bottom() { self.scroll(id, -1); }
                let (cell, edge) = (self.place(id, at, false), self.place(id, at, true));
                if let Some(p) = self.pane(id) && let Some(m) = &mut p.marked {
                    match times {
                        1 => (m.a, m.b) = (from, edge),
                        _ => { let (a, b) = if times == 2 { p.term.word(cell.0, cell.1) } else { (0, p.term.w) }; (m.a, m.b) = if (cell.0, a) < from { (to, (cell.0, a)) } else { (from, (cell.0, b).max(to)) }; }
                    }
                }
                self.paint();
            }
            Some(Drag::Program(id, p)) => { self.told(id, p, Does::Moves, at); }
            Some(Drag::Bar(id, off)) => if let Some((_, r)) = self.lay().0.into_iter().find(|p| p.0 == id) && let Some(p) = self.pane(id) { let all = p.term.screen() - p.term.first(); let long = (r.h * p.term.h as f32 / (all + p.term.h) as f32).max(26.0); let part = ((at.1 - off - r.y) / (r.h - long).max(1.0)).clamp(0.0, 1.0); p.up = ((1.0 - part) * all as f32).round() as usize; self.paint(); },
            Some(Drag::Edge(n)) => {
                // Its part of the room that both have together
                let Some((r, beside)) = self.lay().1.get(n).copied() else { return };
                let (now, want) = if beside { (r.x + GAP / 2.0, at.0) } else { (r.y + GAP / 2.0, at.1) };
                let all = if beside { self.w } else { self.h - self.top() };
                let mut k = n;
                if let Some((p, _)) = self.tabs[self.now].tree.part(&mut k) { *p = (*p + (want - now) / all).clamp(0.08, 0.92); }
                win::timer(self.me, FIT, 60);
                self.paint();
            }
            Some(Drag::Tab(off)) => {
                let ((x0, _), (first, n, w)) = (self.row(), self.strip());
                let to = first + (((at.0 - off - x0) / w).round().clamp(0.0, n as f32 - 1.0)) as usize;
                if to != self.now && to < self.tabs.len() { let t = self.tabs.remove(self.now); self.tabs.insert(to, t); self.now = to; }
                self.paint();
            }
            None => {
                if let Some(f) = &mut self.finds && f.what.dragging() { f.what.drag(at.0); return self.paint(); }
                let h = self.hit(at);
                let link = match h { Some(Hit::Body(id)) => { let (n, x) = self.place(id, at, false); if win::held(VK_CONTROL) { self.seen(id).and_then(|p| p.term.address(n, x)).map(|(_, a, b)| (id, n, a, b)) } else { None } } _ => None };
                if let Some(Hit::Body(id)) = h { self.told(id, Press::None, Does::Moves, at); }
                // Inside of the letters nothing changes, so nothing is drawn
                if h != self.hover || link != self.link { (self.hover, self.link) = (h, link); self.paint(); }
                win::tell_when_left(self.me);
            }
        }
    }
    fn up(&mut self, at: (f32, f32), press: Press) {
        unsafe { let _ = ReleaseCapture(); }
        let was = self.drag.take();
        match was {
            Some(Drag::Program(id, p)) => { self.told(id, p, Does::Comes, at); }
            Some(Drag::Mark(id, ..)) => if let Some(p) = self.pane(id) && p.marked.is_some_and(|m| m.a == m.b) { p.marked = None; },
            Some(_) => self.fit(),
            None if press == Press::Left => { if let Some(f) = &mut self.finds && f.what.dragging() { f.what.up(); } else if let Some(h) = self.hit(at).filter(|h| !matches!(h, Hit::Tab(_) | Hit::Body(_) | Hit::Find)) { return self.act(h); } }
            None => {}
        }
        self.paint();
    }
    fn wheel(&mut self, w: WPARAM, l: LPARAM) {
        // Good wheels and touchpads tell of a small part of a step at a time
        let by = win::wheel(w) * 3.0;
        self.rolled = if self.rolled * by < 0.0 { by } else { self.rolled + by };
        let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 };
        unsafe { let _ = ScreenToClient(self.me, &mut p); }
        let at = (p.x as f32 / self.scale, p.y as f32 / self.scale);
        let h = self.hit(at);
        let id = match h { Some(Hit::Body(n) | Hit::Bar(n)) => n, _ => self.at() };
        let steps = win::held(VK_CONTROL) || matches!(h, Some(Hit::Tab(_) | Hit::Shut(_))) || !win::held(VK_SHIFT) && self.seen(id).is_some_and(|p| p.up == 0 && p.term.mouse != vt::Mouse::Off);
        let lines = (self.rolled / if steps { 3.0 } else { 1.0 }).trunc();
        self.rolled -= lines * if steps { 3.0 } else { 1.0 };
        if lines == 0.0 { return; }
        if win::held(VK_CONTROL) { return self.zoom(self.letters + lines); }
        if self.tabs.len() > 1 && matches!(h, Some(Hit::Tab(_) | Hit::Shut(_))) { let n = self.tabs.len(); return self.show((self.now + if by > 0.0 { n - 1 } else { 1 }) % n); }
        if steps { for _ in 0..lines.abs() as usize { self.told(id, if by > 0.0 { Press::Up } else { Press::Down }, Does::Goes, at); } return; }
        let lines = lines.abs() as isize;
        // A program with a screen of its own has nothing above it, but it knows arrows
        if self.seen(id).is_some_and(|p| p.term.full()) { let Some(p) = self.seen(id) else { return }; if let Some(d) = keys::key(if by > 0.0 { VK_UP } else { VK_DOWN }, With::default(), &p.term) && let Some(t) = &p.pty { t.send(d.repeat(lines.min(30) as usize)); } return; }
        self.scroll(id, if by > 0.0 { lines } else { -lines });
    }

    pub(super) fn hear(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            SAID => self.heard(l.0), ENDS => self.gone(l.0, w.0 as u32),
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST if self.full.is_none() => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            // While somebody pulls at the window, the programs are told only now and then
            WM_SIZE => if w.0 as u32 == SIZE_MINIMIZED { shell::forget_all(); crate::trim(); } else { self.resize(); if self.tabs.is_empty() { self.fit(); } else { win::timer(self.me, FIT, 50); } self.paint(); },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.fit(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (420.0 * self.scale) as i32, y: (240.0 * self.scale) as i32 }; },
            WM_ACTIVATE => {
                self.active = w.0 & 0xFFFF != 0;
                self.look_at();
                if self.active { if let Some(t) = self.tabs.get_mut(self.now) { t.rings = false; } self.wake(); } else { win::stop(self.me, BLINK); }
                self.paint();
                return None;
            }
            WM_SETTINGCHANGE | shell::RELOAD => { self.fresh(); if m == WM_SETTINGCHANGE { return None; } }
            PICTURE => { self.fresh(); self.picture = picture(&cfg().term.picture); self.paint(); }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_TIMER => match w.0 {
                TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); }
                PAINT => { win::stop(self.me, PAINT); self.waits = false; for p in &mut self.panes { p.term.holds = false; } self.paint(); }
                FIT => { win::stop(self.me, FIT); self.fit(); self.paint(); }
                BLINK if self.finds.is_some() => self.paint(),
                BLINK => { self.lit ^= true; if self.typed.elapsed().as_secs() > 12 || !self.active { win::stop(self.me, BLINK); self.lit = true; } self.paint(); }
                _ => return None,
            },
            WM_MOUSEMOVE => self.moved(at),
            WM_MOUSELEAVE => if self.hover.take().is_some() || self.link.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.down(at, Press::Left), WM_LBUTTONUP => self.up(at, Press::Left),
            WM_MBUTTONDOWN => self.down(at, Press::Middle), WM_MBUTTONUP => self.up(at, Press::Middle),
            WM_RBUTTONDOWN => if let Some(Hit::Body(id)) = self.hit(at) {
                if self.at() != id { self.tabs[self.now].at = id; self.name(); }
                if self.told(id, Press::Right, Does::Goes, at) { self.drag = Some(Drag::Program(id, Press::Right)); }
                self.paint();
            },
            WM_RBUTTONUP => {
                if matches!(self.drag, Some(Drag::Program(_, Press::Right))) { self.up(at, Press::Right); return DONE; }
                match self.hit(at) {
                    Some(Hit::Body(_)) if cfg().term.right => if !self.take_copy() && let Some(s) = pasted(self.me) { self.paste(s); },
                    Some(Hit::Body(id)) => self.menu_body(id, at),
                    Some(Hit::Tab(n) | Hit::Shut(n)) => { self.show(n); let l = vec![self.entry("\u{E8A9}", "Split", "", |v| v.split(None, None)), self.entry("\u{E8C8}", "Another one like it", "", |v| { let (s, f) = (v.seen(v.at()).map(|p| p.shell.clone()), v.folder()); if let Some(s) = s { v.open(s, f.as_deref(), None); } }), line(), self.entry(sign::CLOSE, "Close", "", move |v| v.shut(Ask::Tab(n))), self.entry("", "Close the others", "", |v| { let mut l = vec![]; for (n, t) in v.tabs.iter().enumerate() { if n != v.now { t.tree.all(&mut l); } } let busy = v.busy(&l); if busy.is_empty() { for id in l { v.drop_pane(id); } } else { v.say(format!("{} still runs in one of them", busy.join(", "))); } })]; menu::show(l, win::pointer(), false); }
                    _ => {}
                }
            }
            WM_MOUSEWHEEL => self.wheel(w, l),
            WM_KEYDOWN | WM_SYSKEYDOWN => { self.eaten = false; if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; } self.eaten = true; }
            WM_CHAR | WM_SYSCHAR => { if m == WM_SYSCHAR && w.0 == 32 { return None; } self.char(w.0 as u32); }
            EDIT => { let me = self.me; if let Some(f) = &mut self.finds && f.what.command(w.0, me) == Did::Changed { self.look(true); } self.paint(); }
            WM_IME_STARTCOMPOSITION => {
                use windows::Win32::UI::Input::Ime::*;
                if let (Some(r), Some(p)) = (self.area(self.at()), self.seen(self.at())) { let (x, y) = p.term.cursor(); unsafe { let i = ImmGetContext(self.me); let _ = ImmSetCompositionWindow(i, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: ((r.x + x as f32 * self.cell.0) * self.scale) as i32, y: ((r.y + y as f32 * self.cell.1) * self.scale) as i32 }, ..Default::default() }); let _ = ImmReleaseContext(self.me, i); } }
                return None;
            }
            WM_DROPFILES => unsafe {
                let d = HDROP(w.0 as _);
                let l: Vec<String> = (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); String::from_utf16_lossy(&b[..b.len() - 1]) }).map(|s| if s.contains([' ', '&', '(', ')', ';']) { format!("\"{s}\"") } else { s }).collect();
                DragFinish(d);
                self.paste(l.join(" "));
                win::focus(self.me);
            },
            // Alt alone would open the menu of the window, which takes the next key
            WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_KEYMENU && l.0 == 0 => {}
            // w 1: it was asked before
            WM_CLOSE => {
                if w.0 != 1 && !self.panes.is_empty() { let l: Vec<isize> = self.panes.iter().map(|p| p.id).collect(); if !self.busy(&l).is_empty() { self.shut(Ask::All); return DONE; } }
                if let Some(s) = win::size_to_keep(self.me, &self.full, self.scale) { keep(|t| t.size = Some(s)); }
                self.panes.clear();
                return None;
            }
            WM_DESTROY => if !crate::DRY { unsafe { PostQuitMessage(0) } },
            _ => return None,
        }
        DONE
    }
}
/// The icon of a shell without its colours, like all signs of ours
fn grey(address: &str, i: &Rc<Image>) -> Rc<Image> {
    thread_local!(static MADE: std::cell::RefCell<std::collections::HashMap<(String, u32), Rc<Image>>> = std::cell::RefCell::default());
    MADE.with_borrow_mut(|m| m.entry((address.into(), i.w)).or_insert_with(|| {
        let data = i.data.chunks_exact(4).flat_map(|p| { let v = ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8; [v, v, v, p[3]] }).collect();
        Rc::new(Image::new(i.w, i.h, data))
    }).clone())
}
/// The key that was just pressed writes something. That already waits when the key arrives.
fn writes(me: HWND) -> bool { unsafe { PeekMessageW(&mut MSG::default(), Some(me), WM_CHAR, WM_DEADCHAR, PM_NOREMOVE) }.as_bool() }
fn choose_picture(me: HWND) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    std::thread::spawn(move || {
        use windows::Win32::{System::Com::*, UI::Shell::Common::COMDLG_FILTERSPEC};
        let pick = || -> windows::core::Result<String> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: windows::core::w!("Pictures"), pszSpec: windows::core::w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.avif;*.heic") }])?;
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        } };
        let Ok(p) = pick() else { return };
        config::reload();
        keep(|t| (t.picture, t.dim) = (p, 78));
        win::post(HWND(me as _), PICTURE, 0, 0);
    });
}
