//! What happens when something is pressed, drawn or typed in BloatPaint.
use super::{page::*, *};

const TURN: f32 = std::f32::consts::PI / 12.0;
/// Strength of a stroke at a pixel, 0 to 255
fn force(cover: u8, solid: u32) -> u32 { cover as u32 * solid / 100 }

impl Window {
    pub(super) fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    /// What of the piece is under the pointer
    pub(super) fn grip(&self, at: (f32, f32)) -> Option<Grip> {
        let f = self.float.as_ref()?;
        let near = |p: (f32, f32)| (p.0 - at.0).hypot(p.1 - at.1) < 9.0;
        if near(self.turner(f).1) { return Some(Grip::Turn); }
        if let Some((u, v)) = SIDES.iter().find(|s| near(self.off(f.out(**s)))) { return Some(Grip::Side(*u, *v)); }
        let (u, v) = f.inside(self.on(at));
        (u.abs() <= 1.0 && v.abs() <= 1.0).then_some(Grip::Inside)
    }
    /// Where something that was begun at `from` ends. Shift: squares, circles, and lines in steps of 15 degrees.
    pub(super) fn end_of(&self, from: (f32, f32)) -> (f32, f32) {
        let p = self.on(self.pointer);
        let p = if matches!(self.tool, Tool::Box | Tool::Crop) { (p.0.round(), p.1.round()) } else { p };
        if !win::held(VK_SHIFT) || matches!(self.tool, Tool::Crop) { return p; }
        let (dx, dy) = (p.0 - from.0, p.1 - from.1);
        if matches!(self.tool, Tool::Line | Tool::Gradient) { let (s, c) = ((dy.atan2(dx) / TURN).round() * TURN).sin_cos(); let l = dx.hypot(dy); return (from.0 + c * l, from.1 + s * l); }
        let n = dx.abs().max(dy.abs());
        (from.0 + n.copysign(dx), from.1 + n.copysign(dy))
    }
    fn store(&self) { let o = self.o.clone(); keep(move |p| { let w = p.window; *p = o; p.window = w; }); }
    fn entry(&self, sign: &'static str, text: &str, keys: &'static str, f: impl FnOnce(&mut Window) + 'static) -> Item { let me = self.me.0 as isize; Item { keys, ..item(sign, text, move || with(HWND(me as _), f)) } }
    /// Grey when it can do nothing
    fn when(&self, on: bool, mut i: Item) -> Item { if !on { i.act = None; } i }
    /// Below something that was pressed
    fn below(&self, h: Hit, l: Vec<Item>) { let mut p = self.hots.iter().find(|x| x.1 == h).map_or(win::pointer(), |x| POINT { x: ((x.0.x + x.0.w / 2.0) * self.scale) as i32, y: ((x.0.bottom() + 4.0) * self.scale) as i32 }); if self.hots.iter().any(|x| x.1 == h) { unsafe { let _ = ClientToScreen(self.me, &mut p); } } menu::show(l, p, false); }

    pub(super) fn menus(&mut self, n: usize) {
        let (some, many, up) = (self.art.mask.is_some(), self.art.layers.len() > 1, self.art.at);
        let (back, again) = self.art.steps();
        let l = match n {
            0 => vec![
                self.entry("\u{E8A5}", "New", "Ctrl + N", |v| v.key_new()), self.entry(sign::FOLDER, "Open", "Ctrl + O", |v| v.key_open()), line(),
                self.entry("\u{E74E}", "Save", "Ctrl + S", |v| v.save(false)), self.entry("", "Save as", "Ctrl + Shift + S", |v| v.save(true)),
                { let me = self.me.0 as isize; Item { live: Some((menu::Live::Slide(self.o.quality as f32, 100.0), Box::new(move |x| if let menu::Live::Slide(q, _) = x { with(HWND(me as _), |v| { v.o.quality = (q as u32).max(10); v.store(); }); }))), ..item("", "Quality of JPEG", || {}) } },
                line(), self.entry("\u{E749}", "Print", "Ctrl + P", |v| v.print()), self.when(self.path.is_some(), self.entry("", "Show in the folder", "", |v| if let Some(p) = &v.path { shell::show_in_folder(&p.to_string_lossy()); })), self.entry(sign::CLOSE, "Close", "Ctrl + W", |v| win::post(v.me, WM_CLOSE, 0, 0)),
            ],
            1 => vec![
                self.when(back.is_some() || self.busy(), self.entry("\u{E7A7}", &back.filter(|_| !self.busy()).map_or("Undo".into(), |b| format!("Undo: {}", b.to_lowercase())), "Ctrl + Z", |v| v.act(Hit::Back))), self.when(again.is_some(), self.entry("\u{E7A6}", &again.map_or("Redo".into(), |b| format!("Redo: {}", b.to_lowercase())), "Ctrl + Y", |v| v.act(Hit::Again))), line(),
                self.entry("\u{E8C6}", "Cut", "Ctrl + X", |v| v.copy(true, false)), self.entry("\u{E8C8}", "Copy", "Ctrl + C", |v| v.copy(false, false)), self.entry("", "Copy all layers", "Ctrl + Shift + C", |v| v.copy(false, true)), self.entry("\u{E77F}", "Paste", "Ctrl + V", |v| v.paste()), line(),
                self.entry("\u{E8B3}", "Select all", "Ctrl + A", |v| v.all()), self.when(some, self.entry("", "Select nothing", "Ctrl + D", |v| v.none())), self.when(some, self.entry("", "Select the rest instead", "Ctrl + I", |v| v.rest())), self.entry("", "Delete", "Delete", |v| v.act_wipe()), self.entry("", "Fill with the colour", "Backspace", |v| v.flood()),
            ],
            2 => vec![
                self.when(some, self.entry("\u{E7A8}", "Crop to the selection", "", |v| { v.finish(); let r = v.art.selected(); v.art.crop(r); v.remade(); })),
                self.entry("", "Another size", "Ctrl + R", |v| v.ask_size(false)), self.entry("", "Size of the canvas", "Ctrl + Shift + R", |v| v.ask_size(true)), line(),
                self.entry("\u{E7AD}", "Turn right", "", |v| v.turned(0)), self.entry("", "Turn left", "", |v| v.turned(1)), self.entry("", "Turn upside down", "", |v| v.turned(2)), self.entry("", "Swap left and right", "", |v| v.turned(3)), self.entry("", "Swap top and bottom", "", |v| v.turned(4)), line(),
                self.when(many, self.entry("", "All layers into one", "Ctrl + Shift + E", |v| { v.finish(); v.art.flat(); v.paint(); })),
            ],
            3 => vec![
                self.entry("\u{E710}", "New layer", "Ctrl + Shift + N", |v| v.act(Hit::New)), self.entry("\u{E8C8}", "Copy of this layer", "Ctrl + J", |v| v.act(Hit::Twin)), self.entry(sign::FOLDER, "Layer from a file", "", |v| { v.finish(); v.brings = true; choose(v.me, false, None, false); }), line(),
                self.entry("\u{E70F}", "Rename", "F2", |v| v.ask_name(v.art.at)), self.when(up + 1 < self.art.layers.len(), self.entry("\u{E74A}", "One up", "", move |v| { v.finish(); v.art.shift(up, up + 1); v.paint(); })), self.when(up > 0, self.entry("\u{E74B}", "One down", "", move |v| { v.finish(); v.art.shift(up, up - 1); v.paint(); })), self.when(up > 0, self.entry("", "Merge with the one below", "Ctrl + E", |v| v.act(Hit::Down))), line(),
                Item { bad: true, ..self.when(many, self.entry(sign::BIN, "Delete", "", |v| v.act(Hit::Bin))) },
            ],
            _ => { let mut l: Vec<Item> = GROUPS.iter().enumerate().map(|(n, g)| self.entry("", g, "", move |v| v.group(n))).collect(); if let Some((n, _)) = &self.latest { let n = *n; l.insert(0, line()); l.insert(0, self.entry("\u{E72C}", &format!("Again: {}", EFFECTS[n].name), "Ctrl + F", |v| v.once_more())); } l }
        };
        self.below(Hit::Menu(n), l);
    }
    fn group(&mut self, g: usize) { let l = EFFECTS.iter().enumerate().filter(|e| e.1.group == GROUPS[g]).map(|(n, e)| self.entry("", e.name, "", move |v| v.cook(n))).collect(); self.below(Hit::Menu(4), l); }
    /// The last effect with the same numbers, at once
    fn once_more(&mut self) { if let Some((n, k)) = self.latest.clone() { self.cook(n); if let Some(c) = &mut self.cook { c.knobs = k; } self.heat(); } }
    fn key_new(&mut self) { if self.safe(2) { self.sheet = Some(Sheet::sized(What::New, self.art.w, self.art.h)); self.paint(); } }
    fn key_open(&mut self) { self.brings = false; if self.safe(1) { choose(self.me, false, None, false); } }
    fn ask_size(&mut self, canvas: bool) { self.finish(); self.sheet = Some(Sheet::sized(if canvas { What::Canvas } else { What::Size }, self.art.w, self.art.h)); Field::beat(self.me, true); self.paint(); }
    fn ask_name(&mut self, n: usize) { self.finish(); let s = self.art.layers[n].name.clone(); self.sheet = Some(Sheet::new(What::Name(n), &s, "")); Field::beat(self.me, true); self.paint(); }
    fn turned(&mut self, how: u32) { self.finish(); self.art.turn(how); self.remade(); }
    /// The size may be another one now
    fn remade(&mut self) { (self.from, self.blurred) = (None, None); if self.fits { self.fit(); } self.hold(); self.paint(); }
    fn all(&mut self) { self.finish(); let n = self.art.w * self.art.h; self.art.select(Some(vec![255; n])); self.paint(); }
    fn none(&mut self) { self.finish(); if self.art.mask.is_some() { self.art.select(None); } self.paint(); }
    fn rest(&mut self) { self.finish(); if let Some(m) = self.art.mask.clone() { self.art.select(Some(m.iter().map(|v| 255 - v).collect())); } self.paint(); }
    fn flood(&mut self) { self.finish(); let c = self.colour(); self.art.begin(); self.art.change(self.art.selected(), |p, _, _| art::over(p, c, 256, Mode::Normal)); self.art.done("Fill"); self.paint(); }
    /// A piece is thrown away, otherwise what is selected
    fn act_wipe(&mut self) {
        if self.float.take().is_some() { self.art.change(self.prev, |p, _, _| p); self.art.settle(); self.prev = Area::default(); } else { self.finish(); self.wipe("Delete"); }
        self.paint();
    }

    pub(super) fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }, Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Menu(n) => self.menus(n),
            Hit::Tool(n) => self.wield(TOOLS[n].0),
            Hit::Back => { if !self.leave() { self.art.back(); self.remade(); } self.prev = Area::default(); }
            Hit::Again => { self.finish(); self.art.again(); self.remade(); }
            Hit::Pick(2, _) => { let l = SHAPES.iter().enumerate().map(|(n, s)| self.entry(if n as u32 == self.o.shape { sign::CHECK } else { "" }, s, "", move |v| { v.o.shape = n as u32; v.store(); v.paint(); })).collect(); self.below(h, l); }
            Hit::Pick(k, m) => { match k { 0 => self.o.how = m, 1 => self.o.grad = m, _ => self.o.fill = m } self.store(); }
            Hit::Tick(99) => if let Some(s) = &mut self.sheet { s.tick = !s.tick; },
            Hit::Tick(n) => { let o = &mut self.o; let b = match n { 0 => &mut o.joined, 1 => &mut o.all, 2 => &mut o.clear, 3 => &mut o.arrow, 4 => &mut o.grid, 5 => &mut o.dashes, 6 => &mut o.bold, 7 => &mut o.italic, _ => &mut o.under }; *b = !*b; self.store(); if n > 5 { self.write(); } }
            Hit::Font => { let l = families().into_iter().map(|f| { let on = f == if self.o.font.is_empty() { "Segoe UI" } else { &self.o.font }; let g = f.clone(); self.entry(if on { sign::CHECK } else { "" }, &f, "", move |v| { v.o.font = g; v.store(); v.write(); v.paint(); }) }).collect(); self.below(h, l); }
            Hit::Colour(n) => { self.chosen = n; self.set_colour(self.colours[n]); }
            Hit::Swap => { self.colours.swap(0, 1); self.set_colour(self.colour()); }
            Hit::Swatch(n) => self.set_colour(0xFF00_0000 | SWATCHES[n]),
            Hit::Hex => { let s = format!("{:06X}", self.colour() & 0xFF_FFFF); self.sheet = Some(Sheet::new(What::Hex, &s, "")); Field::beat(self.me, true); }
            Hit::Eye(n) => { self.finish(); self.art.keep("Seen or not"); self.art.layers[n].seen = !self.art.layers[n].seen; self.art.compose(self.art.whole()); }
            Hit::New => { self.finish(); let n = self.art.w * self.art.h; let name = (1..).map(|i| format!("Layer {i}")).find(|s| self.art.layers.iter().all(|l| l.name != *s)).unwrap_or_default(); self.art.add(name, vec![0; n]); self.reveal(); }
            Hit::Twin => { self.finish(); self.art.twin(); self.reveal(); }
            Hit::Down => { self.finish(); self.art.merge(); }
            Hit::Bin => { self.finish(); self.art.remove(); }
            Hit::Mode => { let now = self.art.layer().mode; let l = MODES.iter().map(|m| { let k = m.0; self.entry(if k == now { sign::CHECK } else { "" }, m.1, "", move |v| { v.finish(); let n = v.art.at; v.art.keep("Way of mixing"); v.art.layers[n].mode = k; v.art.compose(v.art.whole()); v.paint(); }) }).collect(); self.below(h, l); }
            Hit::Zoom => { let v = self.view(); return self.zoom_to(1.0, (v.x + v.w / 2.0, v.y + v.h / 2.0)); }
            Hit::Fit => self.fit(),
            Hit::Yes => self.agree(),
            Hit::No => { if self.sheet.take().is_some() { self.then = None; Field::beat(self.me, false); } else { self.leave(); self.prev = Area::default(); } }
            Hit::Skip => if let Some(Sheet { what: What::Lose(n), .. }) = self.sheet.take() { return self.go_on(n); },
            Hit::Line(n) => if let Some(s) = &mut self.sheet { s.at = n; },
            Hit::Lock => if let Some(s) = &mut self.sheet { s.lock = !s.lock; },
            Hit::Anchor(n) => if let Some(s) = &mut self.sheet { s.anchor = n; },
            Hit::View | Hit::Slide(_) | Hit::Layer(_) | Hit::Other => {}
        }
        self.paint();
    }
    fn wield(&mut self, t: Tool) { if t != self.tool { self.finish(); self.tool = t; self.was = None; } self.paint(); }
    /// The chosen layer can be seen in the list
    fn reveal(&mut self) { let (r, room) = (self.row(self.art.at), self.layers_room()); let y = self.scroll.to + if r.y < room.y { r.y - room.y } else { (r.bottom() - room.bottom()).max(0.0) }; self.scroll_to(y); }
    fn scroll_to(&mut self, y: f32) { let most = (self.art.layers.len() as f32 * (ROW + 2.0) - self.layers_room().h).max(0.0); self.scroll.slide(y.clamp(0.0, most), 260.0); win::animate(self.me); self.paint(); }
    /// The answer to whatever is asked
    fn agree(&mut self) {
        let Some(s) = self.sheet.take() else {
            if let Some(r) = self.crop.take() { self.art.crop(r); return self.remade(); }
            if let Some(c) = &self.cook { if c.busy { let (n, k) = (c.n, c.knobs.clone()); self.hurry(n, &k); }
                if let Some(c) = &self.cook { self.latest = Some((c.n, c.knobs.clone())); } }
            return self.finish();
        };
        let size = s.numbers();
        match (&s.what, size) {
            (What::New, Some((w, h))) => self.fresh(w, h, s.tick),
            (What::Size, Some((w, h))) => { self.art.resize(w, h, s.tick); self.remade(); }
            (What::Canvas, Some((w, h))) => { self.art.canvas(w, h, ((s.anchor % 3) as f32 / 2.0, (s.anchor / 3) as f32 / 2.0)); self.remade(); }
            (What::New | What::Size | What::Canvas, None) => { self.sheet = Some(s); return self.say("Between 1 and 30000 on each side, and 100 megapixels at most"); }
            (What::Name(n), _) => { let name = s.f[0].trim().to_string(); if !name.is_empty() && *n < self.art.layers.len() { self.art.keep("Name of a layer"); self.art.layers[*n].name = name; self.art.turn += 1; } }
            (What::Hex, _) => match hex(&s.f[0]) { Some(c) => self.set_colour(c), None => { self.sheet = Some(s); return self.say("Six digits from 0 to 9 and A to F"); } },
            (What::Lose(_), _) => { self.sheet = Some(s); return self.save(false); }
        }
        Field::beat(self.me, false);
    }
    /// Done was pressed while the numbers were still being worked on: the last ones count
    fn hurry(&mut self, n: usize, knobs: &[f32]) { if let Some(base) = self.art.base() { let px = (EFFECTS[n].run)(&Pic { w: self.art.w, h: self.art.h, px: &base }, knobs, self.colours); self.art.put(&px); } }

    // Sliders
    fn slide(&mut self, n: usize, at: (f32, f32)) {
        let Some(r) = self.hots.iter().find(|h| h.1 == Hit::Slide(n)).map(|h| h.0) else { return };
        let of = |air: f32| ((at.0 - r.x - air) / (r.w - 2.0 * air)).clamp(0.0, 1.0);
        let v = of(8.0);
        let o = &mut self.o;
        match n {
            0 => o.size = 500f32.powf(v).round().max(1.0) as u32, 1 => o.hard = (v * 100.0).round() as u32, 2 => o.solid = (v * 100.0).round().max(1.0) as u32, 3 => o.tolerance = (v * 160.0).round() as u32, 4 => o.corner = (v * 200.0).round() as u32,
            5 => { o.letters = (v * v * 300.0).round().max(4.0) as u32; self.write(); }
            6 => { let n = self.art.at; self.art.layers[n].solid = (v * 256.0).round() as u32; self.art.compose(self.art.whole()); }
            7 => { self.hsv[0] = of(6.0).min(0.9999); self.mixed(); }
            8 => { (self.hsv[1], self.hsv[2]) = (of(0.0), 1.0 - ((at.1 - r.y) / r.h).clamp(0.0, 1.0)); self.mixed(); }
            9 => { let c = self.colour() & 0xFF_FFFF | ((of(6.0) * 255.0).round() as u32) << 24; self.set_colour(c); }
            10 => o.soft = (v * 60.0).round() as u32,
            n => { if let Some(c) = &mut self.cook && let Some(q) = EFFECTS[c.n].knobs.get(n - 20) { let x = q.1 + v * (q.2 - q.1); c.knobs[n - 20] = if q.2 - q.1 > 12.0 { x.round() } else { (x * 100.0).round() / 100.0 }; } self.heat(); }
        }
        self.paint();
    }
    /// From the field: the hue stays also where grey has none
    fn mixed(&mut self) { let c = self.colour() & 0xFF00_0000 | from_hsv(self.hsv) & 0xFF_FFFF; self.colours[self.chosen] = c; if self.words.is_some() { self.write(); } }

    // The picture
    /// `right`: the other colour
    fn press(&mut self, right: bool) {
        let p = self.on(self.pointer);
        let (alt, inside) = (win::held(VK_MENU), p.0 >= 0.0 && p.1 >= 0.0 && p.0 < self.art.w as f32 && p.1 < self.art.h as f32);
        let c = self.colours[if right { 1 - self.chosen } else { self.chosen }];
        if self.cook.is_some() { self.drag = Some(Drag::Pan(self.pointer, self.mid)); return; }
        match self.tool {
            Tool::Hand => self.drag = Some(Drag::Pan(self.pointer, self.mid)),
            Tool::Zoom => { let z = self.zoom * if right || alt { 0.5 } else { 2.0 }; self.zoom_to(z, self.pointer); }
            Tool::Brush | Tool::Pencil | Tool::Fill if alt => { self.drag = Some(Drag::Pick); self.sip(); }
            Tool::Picker => { self.drag = Some(Drag::Pick); self.sip(); }
            Tool::Clone if alt => { self.from = Some((p, None)); self.paint(); }
            Tool::Clone if self.from.is_none() => self.say("Hold Alt and click where it is taken from"),
            Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Clone | Tool::Blur | Tool::Lighten | Tool::Darken => {
                if !self.art.layer().seen { return self.say("This layer is hidden"); }
                self.art.begin();
                if self.tool == Tool::Clone && let Some((s, None)) = self.from { self.from = Some((s, Some((s.0 - p.0, s.1 - p.1)))); }
                if self.tool == Tool::Blur && let Some(b) = self.art.base() { self.blurred = Some(Arc::new(effects::soft(&Pic { w: self.art.w, h: self.art.h, px: &b }, 5.0))); }
                self.drag = Some(Drag::Stroke(Stroke::new(self.art.w, self.art.h, self.o.size as f32, self.o.hard as f32 / 100.0, self.tool == Tool::Pencil), c));
                self.stroke(p);
            }
            Tool::Fill | Tool::Wand => if inside {
                let at = (p.0 as usize, p.1 as usize);
                let m = tools::alike(if self.o.all { &self.art.all } else { &self.art.layer().px }, self.art.w, self.art.h, at, self.o.tolerance, self.o.joined);
                if self.tool == Tool::Wand { let m = self.art.join(m, self.how()); self.art.select(Some(m)); } else { let (w, solid) = (self.art.w, self.o.solid); self.art.begin(); self.art.change(self.art.whole(), |q, x, y| art::over(q, tools::part(c, force(m[y * w + x], solid)), 256, Mode::Normal)); self.art.done("Fill"); }
                self.paint();
            },
            Tool::Lasso => self.drag = Some(Drag::Lasso(vec![p])),
            Tool::Box | Tool::Oval | Tool::Crop | Tool::Gradient | Tool::Shape | Tool::Line => {
                let p = if matches!(self.tool, Tool::Box | Tool::Crop) { (p.0.round(), p.1.round()) } else { p };
                self.crop = None;
                if matches!(self.tool, Tool::Gradient | Tool::Shape | Tool::Line) { if !self.art.layer().seen { return self.say("This layer is hidden"); } self.art.begin(); self.prev = Area::default(); }
                self.drag = Some(Drag::From(p, right));
            }
            Tool::Move => {
                match self.grip(self.pointer) {
                    None if self.float.is_some() => { self.finish(); return self.paint(); }
                    None => { if !inside { return; } self.lift(); }
                    _ => {}
                }
                if let Some(f) = self.float.clone() { self.drag = Some(Drag::Float(self.grip(self.pointer).unwrap_or(Grip::Inside), p, f)); }
                self.paint();
            }
            Tool::Text => {
                if let (Some(t), Some(w)) = (self.written(), &self.words) { let (tw, th) = t.size(); let air = 12.0 * self.scale / self.zoom; if p.0 > w.place.0 - air && p.1 > w.place.1 - air && p.0 < w.place.0 + tw + air && p.1 < w.place.1 + th + air { self.drag = Some(Drag::Words(p, w.place)); return; } }
                let had = self.words.is_some();
                self.finish();
                if had { return self.paint(); }
                if !self.art.layer().seen { return self.say("This layer is hidden"); }
                self.art.begin();
                self.words = Some(Words { s: String::new(), at: 0, place: (p.0, p.1 - self.o.letters as f32 * 0.65), last: Area::default() });
                self.paint();
            }
        }
    }
    /// Shift adds to the selection and Alt takes away, whatever is set
    fn how(&self) -> u32 { if win::held(VK_SHIFT) { 1 } else if win::held(VK_MENU) { 2 } else { self.o.how } }
    fn sip(&mut self) {
        let p = self.on(self.pointer);
        if p.0 < 0.0 || p.1 < 0.0 || p.0 >= self.art.w as f32 || p.1 >= self.art.h as f32 { return; }
        let i = p.1 as usize * self.art.w + p.0 as usize;
        let c = if self.o.all { self.art.all[i] } else { self.art.layer().px[i] };
        if c >> 24 > 0 { self.set_colour(c); self.paint(); }
    }
    fn stroke(&mut self, p: (f32, f32)) {
        let Some(Drag::Stroke(s, c)) = &mut self.drag else { return };
        let r = s.to(p);
        let (w, h, solid, tool, c) = (self.art.w, self.art.h, self.o.solid, self.tool, *c);
        let k = |x: usize, y: usize| force(s.cover[y * w + x], solid);
        match tool {
            Tool::Eraser => self.art.change(r, |q, x, y| tools::erase(q, k(x, y))),
            Tool::Clone => if let (Some(b), Some((_, Some(o)))) = (self.art.base(), self.from) {
                let (ox, oy) = (o.0.round() as i32, o.1.round() as i32);
                self.art.change(r, |q, x, y| { let (sx, sy) = (x as i32 + ox, y as i32 + oy); if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 { q } else { art::between(q, b[sy as usize * w + sx as usize], k(x, y)) } });
            },
            Tool::Blur => if let Some(b) = self.blurred.clone() { self.art.change(r, |q, x, y| art::between(q, b[y * w + x], k(x, y))) },
            Tool::Lighten | Tool::Darken => { let to = if tool == Tool::Lighten { 0xFF_FFFF } else { 0 }; self.art.change(r, |q, x, y| art::between(q, q & 0xFF00_0000 | to, k(x, y) / 2)); }
            _ => self.art.change(r, |q, x, y| art::over(q, tools::part(c, k(x, y)), 256, Mode::Normal)),
        }
        self.paint_quick();
    }
    /// Gradient, shape or line as it would be now
    fn draft(&mut self) {
        let Some(Drag::From(a, right)) = self.drag else { return };
        let (a, b) = (a, self.end_of(a));
        let (c, d) = (self.colours[if right { 1 - self.chosen } else { self.chosen }], self.colours[if right { self.chosen } else { 1 - self.chosen }]);
        let o = &self.o;
        if self.tool == Tool::Gradient {
            let (kind, solid, end) = (o.grad, o.solid * 255 / 100, if o.clear { c & 0xFF_FFFF } else { d });
            self.art.change(self.art.whole(), |q, x, y| art::over(q, tools::part(art::between(c, end, (tools::run(kind, a, b, x, y) * 255.0) as u32), solid), 256, Mode::Normal));
            return self.paint_quick();
        }
        let thick = o.size as f32;
        let r = Area::between(a, b).grow(thick as i32 * 3 + 4).and(self.art.whole());
        let all = self.prev.or(r);
        self.prev = r;
        if r.empty() { self.art.change(all, |p, _, _| p); return self.paint_quick(); }
        let (o, tool) = (self.o.clone(), self.tool);
        let px = tools::drawn(&mut self.over, r, |v| if tool == Tool::Line { stick(v, a, b, thick, ink(tools::part(c, o.solid * 255 / 100)), o.arrow, o.dashes) } else { shape(v, o.shape, a, b, o.corner as f32, (o.fill != 1).then_some((ink(c), thick)), (o.fill != 0).then_some(ink(if o.fill == 1 { c } else { d }))) });
        self.art.change(all, |p, x, y| { let (x, y) = (x as i32 - r.x, y as i32 - r.y); if x < 0 || y < 0 || x >= r.w || y >= r.h { p } else { art::over(p, px[(y * r.w + x) as usize], 256, Mode::Normal) } });
        self.paint_quick();
    }
    /// A selection from something drawn in white
    fn chosen_part(&mut self, r: Area, f: impl FnOnce(&Canvas)) {
        let (r, w, h) = (r.and(self.art.whole()), self.art.w, self.art.h);
        let mut m = vec![0u32; w * h];
        if !r.empty() { let px = tools::drawn(&mut self.over, r, f); for (y, l) in px.chunks_exact(r.w as usize).enumerate() { for (x, v) in l.iter().enumerate() { m[(r.y as usize + y) * w + r.x as usize + x] = v & 0xFF00_0000 | 0xFF_FFFF; } } }
        if self.o.soft > 0 { m = effects::soft(&Pic { w, h, px: &m }, self.o.soft as f32 / 2.0); }
        let m = self.art.join(m.iter().map(|v| (v >> 24) as u8).collect(), self.how());
        self.art.select(Some(m));
    }

    fn moved(&mut self, at: (f32, f32)) {
        self.pointer = at;
        let p = self.on(at);
        match &mut self.drag {
            Some(Drag::Pan(from, mid)) => { let k = self.scale / self.zoom; self.mid = (mid.0 - (at.0 - from.0) * k, mid.1 - (at.1 - from.1) * k); self.fits = false; self.hold(); return self.paint(); }
            Some(Drag::Stroke(..)) => return self.stroke(p),
            Some(Drag::From(from, _)) => {
                let from = *from;
                match self.tool { Tool::Crop => { let to = self.end_of(from); let r = Area::between(from, to).and(self.art.whole()); self.crop = (!r.empty()).then_some(r); self.paint_quick(); } Tool::Gradient | Tool::Shape | Tool::Line => self.draft(), _ => self.paint_quick() }
                return;
            }
            Some(Drag::Lasso(l)) => { if l.last().is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) * self.zoom >= 1.5) { l.push(p); } return self.paint_quick(); }
            Some(Drag::Float(g, from, was)) => { let f = pulled(*g, *from, was, p, win::held(VK_SHIFT)); self.float = Some(f); self.lay(); return self.paint_quick(); }
            Some(Drag::Slide(n)) => { let n = *n; return self.slide(n, at); }
            Some(Drag::Words(from, place)) => { let to = (place.0 + p.0 - from.0, place.1 + p.1 - from.1); if let Some(w) = &mut self.words { w.place = to; } return self.write(); }
            Some(Drag::Pick) => return self.sip(),
            Some(Drag::Layer(n, off, moves)) => {
                let (n, off) = (*n, *off);
                if !*moves { let y = self.row(n).y; if (at.1 - off - y).abs() < 6.0 { return; } self.drag = Some(Drag::Layer(n, off, true)); }
                return self.paint();
            }
            None => {}
        }
        let h = self.hit(at);
        if h != self.hover { self.hover = h; self.paint(); } else if h == Some(Hit::View) { self.paint_quick(); }
        win::tell_when_left(self.me);
    }
    fn let_go(&mut self) {
        match self.drag.take() {
            Some(Drag::Stroke(..)) => { self.art.done(match self.tool { Tool::Eraser => "Eraser", Tool::Pencil => "Pencil", Tool::Clone => "Copy from another place", Tool::Blur => "Blur", Tool::Lighten => "Lighten", Tool::Darken => "Darken", _ => "Brush" }); self.blurred = None; }
            Some(Drag::From(a, _)) => {
                let b = self.end_of(a);
                let small = (a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0;
                match self.tool {
                    Tool::Box | Tool::Oval if small => { if self.art.mask.is_some() { self.art.select(None); } }
                    Tool::Box => self.chosen_part(Area::between(a, b), |c| c.fill(rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()), Color(0xFF_FFFF, 1.0))),
                    Tool::Oval => self.chosen_part(Area::between(a, b).grow(1), |c| c.oval(rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()), Color(0xFF_FFFF, 1.0), None)),
                    Tool::Crop => {}
                    _ => { self.art.done(match self.tool { Tool::Gradient => "Gradient", Tool::Line => "Line", _ => "Shape" }); self.prev = Area::default(); }
                }
            }
            Some(Drag::Lasso(l)) => {
                if l.len() < 3 { if self.art.mask.is_some() { self.art.select(None); } } else {
                    let r = l.iter().fold(Area::between(l[0], l[0]), |r, p| r.or(Area::between(*p, (p.0 + 1.0, p.1 + 1.0)))).grow(1);
                    self.chosen_part(r, |c| c.poly(&l, true, Color(0xFF_FFFF, 1.0), None));
                }
            }
            Some(Drag::Slide(n)) => if n < 6 || n == 10 { self.store(); },
            Some(Drag::Layer(n, off, true)) => { let to = (0..self.art.layers.len()).min_by_key(|i| (self.row(*i).y - (self.pointer.1 - off)).abs() as i32).unwrap_or(n); self.finish(); self.art.shift(n, to); }
            _ => {}
        }
        self.hover = self.hit(self.pointer);
        self.paint();
    }

    // Keys
    fn typed(&mut self, s: &str) { if let Some(w) = &mut self.words { let at = place_of(&w.s, w.at); w.s.insert_str(at, s); w.at += s.encode_utf16().count(); } self.write(); }
    /// `false`: not a key for text
    fn text_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some(w) = &mut self.words else { return false };
        let at = place_of(&w.s, w.at);
        let units = |s: &str| s.encode_utf16().count();
        let before = w.s[..at].chars().next_back();
        let after = w.s[at..].chars().next();
        let start = w.s[..at].rfind('\n').map_or(0, |n| n + 1);
        let end = w.s[at..].find('\n').map_or(w.s.len(), |n| at + n);
        match k {
            VK_ESCAPE => { self.finish(); self.paint(); return true; }
            VK_RETURN => { self.typed("\n"); return true; }
            VK_LEFT => w.at -= before.map_or(0, char::len_utf16), VK_RIGHT => w.at += after.map_or(0, char::len_utf16),
            VK_HOME => w.at = units(&w.s[..start]), VK_END => w.at = units(&w.s[..end]),
            VK_UP => if start > 0 { let col = w.s[start..at].chars().count(); let line = w.s[..start - 1].rfind('\n').map_or(0, |n| n + 1); w.at = units(&w.s[..line]) + units(&w.s[line..start - 1].chars().take(col).collect::<String>()); },
            VK_DOWN => if end < w.s.len() { let col = w.s[start..at].chars().count(); let next = w.s[end + 1..].split('\n').next().unwrap_or(""); w.at = units(&w.s[..end + 1]) + units(&next.chars().take(col).collect::<String>()); },
            VK_BACK => if let Some(c) = before { w.s.remove(at - c.len_utf8()); w.at -= c.len_utf16(); self.write(); return true; },
            VK_DELETE => if after.is_some() { w.s.remove(at); self.write(); return true; },
            VK_V if win::held(VK_CONTROL) => { if let Some(s) = crate::ui::field::pasted(self.me) { self.typed(&s.replace("\r\n", "\n").replace(['\r', '\t'], " ")); } return true; }
            VK_Z if win::held(VK_CONTROL) => { self.act(Hit::Back); return true; }
            _ => return false,
        }
        self.paint();
        true
    }
    fn sheet_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let me = self.me;
        let ratio = self.art.w as f32 / self.art.h as f32;
        let Some(s) = &mut self.sheet else { return false };
        let sized = matches!(s.what, What::New | What::Size | What::Canvas);
        match k {
            VK_RETURN => self.act(Hit::Yes), VK_ESCAPE => self.act(Hit::No),
            VK_TAB if sized => { s.at = 1 - s.at; let n = s.at; s.f[n].all(); self.paint(); }
            _ if matches!(s.what, What::Lose(_)) => return false,
            _ => { let n = s.at; if s.f[n].key(k, me) == Did::No { return false; } s.even(ratio); self.paint(); }
        }
        true
    }
    fn key(&mut self, k: VIRTUAL_KEY, again: bool) -> bool {
        let (ctrl, shift, alt) = (win::held(VK_CONTROL), win::held(VK_SHIFT), win::held(VK_MENU));
        if self.drag.is_some() { return true; }
        if !ctrl && self.text_key(k) || ctrl && self.words.is_some() && matches!(k, VK_V | VK_Z) && self.text_key(k) { return true; }
        let step = if shift { 10.0 } else { 1.0 };
        match k {
            VK_Z if ctrl => self.act(if shift { Hit::Again } else { Hit::Back }), VK_Y if ctrl => self.act(Hit::Again),
            VK_N if ctrl && shift => self.act(Hit::New), VK_N if ctrl => self.key_new(), VK_O if ctrl => self.key_open(), VK_S if ctrl => self.save(shift), VK_P if ctrl => self.print(), VK_W if ctrl => self.act(Hit::Close),
            VK_C if ctrl => self.copy(false, shift), VK_X if ctrl => self.copy(true, false), VK_V if ctrl => self.paste(),
            VK_A if ctrl => self.all(), VK_D if ctrl => self.none(), VK_I if ctrl => self.rest(), VK_J if ctrl => self.act(Hit::Twin), VK_F if ctrl => self.once_more(),
            VK_E if ctrl => { self.finish(); if shift { self.art.flat(); } else { self.art.merge(); } self.paint(); }
            VK_R if ctrl => self.ask_size(shift),
            VK_0 | VK_NUMPAD0 if ctrl => self.act(Hit::Fit), VK_1 | VK_NUMPAD1 if ctrl => self.act(Hit::Zoom),
            VK_OEM_PLUS | VK_ADD if ctrl => { let v = self.view(); self.zoom_to(self.zoom * 1.25, (v.x + v.w / 2.0, v.y + v.h / 2.0)); }
            VK_OEM_MINUS | VK_SUBTRACT if ctrl => { let v = self.view(); self.zoom_to(self.zoom / 1.25, (v.x + v.w / 2.0, v.y + v.h / 2.0)); }
            VK_F2 => self.ask_name(self.art.at),
            VK_RETURN if self.busy() || self.crop.is_some() => self.act(Hit::Yes),
            VK_ESCAPE => if self.busy() || self.crop.is_some() { self.act(Hit::No) } else { self.none() },
            VK_DELETE => self.act_wipe(), VK_BACK => self.flood(),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.tool == Tool::Move => {
                if self.float.is_none() { self.lift(); }
                let (x, y) = match k { VK_LEFT => (-step, 0.0), VK_RIGHT => (step, 0.0), VK_UP => (0.0, -step), _ => (0.0, step) };
                if let Some(f) = &mut self.float { f.at = (f.at.0 + x, f.at.1 + y); }
                self.lay();
                self.paint();
            }
            VK_SPACE if !ctrl => { if !again && self.was.is_none() && self.tool != Tool::Hand { self.was = Some(self.tool); self.tool = Tool::Hand; self.paint(); } }
            VK_OEM_4 | VK_OEM_6 if !ctrl => { let s = self.o.size as f32; self.o.size = (if k == VK_OEM_4 { (s / 1.15).floor() } else { (s * 1.15).ceil() }).clamp(1.0, 500.0) as u32; self.store(); self.paint(); }
            VK_X if !ctrl && !alt => self.act(Hit::Swap),
            _ if ctrl || alt => return false,
            _ => match TOOLS.iter().find(|t| t.2 as u16 == k.0) { Some(t) => self.wield(t.0), None => return false },
        }
        true
    }

    pub(super) fn hear(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            COOKED => { let (turn, px) = *unsafe { Box::from_raw(w.0 as *mut (u32, Vec<u32>)) }; self.cooked(turn, px); }
            CHOSE => { let (p, saves) = *unsafe { Box::from_raw(w.0 as *mut (PathBuf, bool)) }; if saves { self.write_to(p); } else if std::mem::take(&mut self.brings) { self.bring(&p); } else { self.take(p); } }
            WM_PAINT => unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); },
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TOP, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => if w.0 as u32 == SIZE_MINIMIZED { crate::trim(); } else { self.resize(); self.paint(); },
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (720.0 * self.scale) as i32, y: (480.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if !self.active && let Some(t) = self.was.take() { self.tool = t; } self.paint(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_TIMER => match w.0 { BLINK => if self.sheet.is_some() { self.paint() } else { Field::beat(self.me, false) }, TOAST => { win::stop(self.me, TOAST); self.toast = None; self.paint(); } _ => return None },
            WM_MOUSEMOVE => { if let Some(s) = &mut self.sheet && s.f[s.at].dragging() { let n = s.at; s.f[n].drag(at.0); self.paint(); return DONE; } self.moved(at); }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                self.pointer = at;
                if self.drag.is_some() { return DONE; }
                let h = self.hit(at);
                unsafe { SetCapture(self.me); }
                match h {
                    Some(Hit::Line(n)) => if let Some(s) = &mut self.sheet { s.at = n; s.f[n].down(at.0, m == WM_LBUTTONDBLCLK); self.paint(); },
                    Some(Hit::View) if m == WM_MBUTTONDOWN => { self.drag = Some(Drag::Pan(self.pointer, self.mid)); }
                    Some(Hit::View) => self.press(m == WM_RBUTTONDOWN),
                    Some(Hit::Slide(n)) if m != WM_MBUTTONDOWN => { if n == 6 { self.finish(); self.art.keep("Opacity of a layer"); } self.drag = Some(Drag::Slide(n)); self.slide(n, at); }
                    Some(Hit::Layer(n)) => { if n != self.art.at { self.finish(); self.art.at = n; self.paint(); }
                        if m == WM_LBUTTONDBLCLK { self.ask_name(n); } else if m == WM_LBUTTONDOWN { self.drag = Some(Drag::Layer(n, at.1 - self.row(n).y, false)); } }
                    _ => {}
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                self.pointer = at;
                if let Some(s) = &mut self.sheet && s.f[s.at].dragging() { let n = s.at; s.f[n].up(); self.paint(); return DONE; }
                if matches!(self.drag, Some(Drag::Layer(_, _, false))) { self.drag = None; }
                if self.drag.is_some() { self.let_go(); return DONE; }
                match self.hit(at) { Some(Hit::Layer(_)) if m == WM_RBUTTONUP => self.menus(3), Some(Hit::Swatch(n)) if m == WM_RBUTTONUP => { self.colours[1 - self.chosen] = 0xFF00_0000 | SWATCHES[n]; self.paint(); } Some(h) if m == WM_LBUTTONUP && !matches!(h, Hit::View | Hit::Slide(_) | Hit::Layer(_) | Hit::Line(_)) => self.act(h), _ => {} }
            }
            // Something took the pointer away: what was begun is finished
            WM_CAPTURECHANGED => if self.drag.is_some() && l.0 != self.me.0 as isize { self.let_go(); },
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let n = win::wheel(w);
                if self.sheet.is_some() || self.drag.is_some() { return DONE; }
                let k = 90.0 * self.scale / self.zoom;
                if self.layers_room().has(self.pointer) { let y = self.scroll.to - n * 90.0; self.scroll_to(y); }
                else if m == WM_MOUSEHWHEEL { self.mid.0 += n * k; self.fits = false; self.hold(); self.paint(); }
                else if win::held(VK_SHIFT) { self.mid.0 -= n * k; self.fits = false; self.hold(); self.paint(); }
                else if self.view().has(self.pointer) { self.zoom_to(self.zoom * 1.2f32.powf(n), self.pointer); }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => { let k = VIRTUAL_KEY(w.0 as u16); if !(if self.sheet.is_some() { self.sheet_key(k) } else { self.key(k, l.0 >> 30 & 1 == 1) }) { return None; } }
            WM_KEYUP => { if w.0 as u16 == VK_SPACE.0 && let Some(t) = self.was.take() { self.tool = t; if matches!(self.drag, Some(Drag::Pan(..))) { self.drag = None; } self.paint(); } return None; }
            WM_CHAR => {
                let ratio = self.art.w as f32 / self.art.h as f32;
                if let Some(s) = &mut self.sheet { let n = s.at; if !matches!(s.what, What::Lose(_)) && s.f[n].char(w.0 as u32) == Did::Changed { s.even(ratio); } self.paint(); return DONE; }
                if self.words.is_none() || (w.0 as u32) < 32 || w.0 == 127 { return DONE; }
                match w.0 as u16 { h @ 0xD800..=0xDBFF => self.high = h, u => if let Some(Ok(c)) = char::decode_utf16([std::mem::take(&mut self.high), u].into_iter().filter(|u| *u != 0)).next() { self.typed(c.encode_utf8(&mut [0; 4])); } }
            }
            EDIT => { let me = self.me; if let Some(s) = &mut self.sheet { let n = s.at; s.f[n].command(w.0, me); } self.paint(); }
            WM_DROPFILES => { let l = unsafe { let d = HDROP(w.0 as _); let l: Vec<PathBuf> = (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])) }).collect(); DragFinish(d); l }; self.dropped(l); }
            WM_CLOSE => {
                if !self.safe(0) { return DONE; }
                if let Some(s) = win::size_to_keep(self.me, &None, self.scale) { keep(|p| p.window = Some(s)); }
                return None;
            }
            WM_DESTROY => if !crate::DRY { unsafe { PostQuitMessage(0) } },
            _ => return None,
        }
        DONE
    }
    /// Into an untouched window as the picture, otherwise as layers
    pub(super) fn dropped(&mut self, l: Vec<PathBuf>) { for p in l.into_iter().filter(|p| edits(p)).take(20) { if self.path.is_none() && !self.art.changed() && self.art.steps().0.is_none() { self.take(p); } else { self.bring(&p); } } }
    fn bring(&mut self, p: &Path) {
        match files::open(p) {
            Ok(a) => { let (w, h) = (a.w, a.h); let k = (self.art.w as f32 / w as f32).min(self.art.h as f32 / h as f32).min(1.0); let mid = (self.art.w as f32 / 2.0, self.art.h as f32 / 2.0); self.drop_in(a.all, w, h, (0.0, 0.0)); if let Some(f) = &mut self.float { (f.at, f.size) = (mid, ((w as f32 * k).round(), (h as f32 * k).round())); if k == 1.0 { f.at = ((mid.0 - w as f32 / 2.0).round() + w as f32 / 2.0, (mid.1 - h as f32 / 2.0).round() + h as f32 / 2.0); } }
                if let Some(n) = p.file_stem() { let i = self.art.at; self.art.layers[i].name = n.to_string_lossy().to_string(); } self.lay(); self.paint(); }
            Err(e) => self.say(e),
        }
    }
}
impl Sheet {
    /// With the lock one number follows the other
    fn even(&mut self, ratio: f32) {
        if !matches!(self.what, What::Size) || !self.lock { return; }
        let Some(n) = self.f[self.at].trim().parse::<f32>().ok().filter(|n| *n > 0.0) else { return };
        let other = if self.at == 0 { n / ratio } else { n * ratio };
        self.f[1 - self.at].put(&format!("{:.0}", other.max(1.0)));
    }
}
/// Byte of a place counted in UTF-16
fn place_of(s: &str, at: usize) -> usize { let mut n = 0; for (i, c) in s.char_indices() { if n >= at { return i; } n += c.len_utf16(); } s.len() }
pub(super) fn hex(s: &str) -> Option<u32> { let s = s.trim().trim_start_matches('#'); let s = if s.len() == 3 && s.is_ascii() { s.chars().flat_map(|c| [c, c]).collect() } else { s.to_string() }; (s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(&s, 16).ok().map(|v| 0xFF00_0000 | v)).flatten() }
/// A piece after it was pulled from `from` to `p`. Corners keep the shape, with Shift they do not.
pub(super) fn pulled(g: Grip, from: (f32, f32), was: &Float, p: (f32, f32), shift: bool) -> Float {
    let mut f = was.clone();
    let (dx, dy) = (p.0 - from.0, p.1 - from.1);
    match g {
        Grip::Inside => { let (dx, dy) = if !shift { (dx, dy) } else if dx.abs() > dy.abs() { (dx, 0.0) } else { (0.0, dy) }; f.at = (was.at.0 + if was.turn == 0.0 { dx.round() } else { dx }, was.at.1 + if was.turn == 0.0 { dy.round() } else { dy }); }
        Grip::Turn => { let a = (p.1 - was.at.1).atan2(p.0 - was.at.0) + std::f32::consts::FRAC_PI_2; f.turn = if shift { (a / TURN).round() * TURN } else { a }; }
        Grip::Side(u, v) => {
            // The other side stays where it is
            let still = was.out((-u, -v));
            let (s, c) = was.turn.sin_cos();
            let (x, y) = ((p.0 - still.0) * c + (p.1 - still.1) * s, (p.1 - still.1) * c - (p.0 - still.0) * s);
            let near = |v: f32| if v.abs() < 1.0 { 1f32.copysign(v) } else { v };
            let (mut w, mut h) = (if u == 0.0 { was.size.0 } else { near(x * u) }, if v == 0.0 { was.size.1 } else { near(y * v) });
            if u != 0.0 && v != 0.0 && !shift { let k = (w / was.size.0).abs().max((h / was.size.1).abs()); (w, h) = ((was.size.0 * k).abs().copysign(w), (was.size.1 * k).abs().copysign(h)); }
            if was.turn == 0.0 { (w, h) = (near(w.round()), near(h.round())); }
            f.size = (w, h);
            let (x, y) = (u * w / 2.0, v * h / 2.0);
            f.at = (still.0 + x * c - y * s, still.1 + x * s + y * c);
        }
    }
    f
}
/// A line, with a head and in pieces when that is wanted
fn stick(c: &Canvas, a: (f32, f32), b: (f32, f32), thick: f32, ink: Color, arrow: bool, dashes: bool) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy).max(0.01);
    let (x, y) = (dx / l, dy / l);
    let head = if arrow { (thick * 3.0 + 6.0).min(l) } else { 0.0 };
    let at = |n: f32| (a.0 + x * n, a.1 + y * n);
    // The line ends inside the head, or its end would look out of the point
    let end = l - head * 0.7;
    if dashes { let (on, off) = (thick * 2.5 + 2.0, thick * 2.0 + 2.0); let mut n = 0.0; while n < end { c.poly(&[at(n), at((n + on).min(end))], false, ink, Some(thick)); n += on + off; } } else { c.poly(&[a, at(end)], false, ink, Some(thick)); }
    if arrow { let (m, w) = (at(l - head), head * 0.5); c.poly(&[b, (m.0 - y * w, m.1 + x * w), (m.0 + y * w, m.1 - x * w)], true, ink, None); }
}
fn shape(c: &Canvas, kind: u32, a: (f32, f32), b: (f32, f32), corner: f32, line: Option<(Color, f32)>, fill: Option<Color>) {
    let r = rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs().max(0.5), (a.1 - b.1).abs().max(0.5));
    if kind == 0 { let k = corner.min(r.w / 2.0).min(r.h / 2.0); if let Some(f) = fill { c.round(r, k, f); }
        if let Some((i, t)) = line { c.edge(r, k, i, t); } return; }
    if kind == 1 { if let Some(f) = fill { c.oval(r, f, None); }
        if let Some((i, t)) = line { c.oval(r, i, Some(t)); } return; }
    let round = |n: usize, off: f32, f: &dyn Fn(usize) -> f32| -> Vec<(f32, f32)> { (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU + off).sin_cos(); (0.5 + c * f(i) / 2.0, 0.5 + s * f(i) / 2.0) }).collect() };
    let up = -std::f32::consts::FRAC_PI_2;
    let p: Vec<(f32, f32)> = match kind {
        2 => vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)], 3 => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], 4 => round(10, up, &|i| if i % 2 == 0 { 1.0 } else { 0.4 }), 5 => round(6, 0.0, &|_| 1.0),
        6 => { let l: Vec<(f32, f32)> = (0..64).map(|i| { let t = i as f32 / 64.0 * std::f32::consts::TAU; (16.0 * t.sin().powi(3), -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos())) }).collect(); l.iter().map(|p| ((p.0 + 16.0) / 32.0, (p.1 + 12.0) / 29.0)).collect() }
        _ => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 0.74), (0.42, 0.74), (0.2, 1.0), (0.22, 0.74), (0.0, 0.74)],
    };
    let p: Vec<(f32, f32)> = p.iter().map(|q| (r.x + q.0 * r.w, r.y + q.1 * r.h)).collect();
    if let Some(f) = fill { c.poly(&p, true, f, None); }
    if let Some((i, t)) = line { c.poly(&p, true, i, Some(t)); }
}
#[cfg(test)]
impl Window { pub(super) fn wield_for_test(&mut self, t: Tool) { self.wield(t); } pub(super) fn ask_for_test(&mut self) { self.ask_size(false); } }
