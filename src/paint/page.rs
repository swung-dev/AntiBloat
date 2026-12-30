//! What is seen of BloatPaint: tools at the left, their settings above, colours and layers at the right.
use super::*;

pub(super) const MENUS: [&str; 5] = ["File", "Edit", "Picture", "Layer", "Effects"];
pub(super) const SWATCHES: [u32; 24] = [0x000000, 0x404040, 0x808080, 0xC0C0C0, 0xFFFFFF, 0x7A3E1D, 0xD62B2B, 0xFF6B1A, 0xFFB300, 0xFFE34D, 0x8BC34A, 0x2E9E4F, 0x0E6B4F, 0x19B5B0, 0x4FC3F7, 0x2F7DE1, 0x1D3FA8, 0x5E35B1, 0x9C4DCC, 0xE04FA0, 0xFF9EB5, 0xF7D9C4, 0xB08968, 0x23395B];
pub(super) const ROW: f32 = 44.0;
/// Colour field, below it hue and opacity
pub(super) const FIELD: f32 = 116.0;

/// One setting of a tool above the picture
pub(super) enum Ctl { Slide(usize, &'static str, f32, String), Picks(usize, Vec<(&'static str, bool)>), Tick(usize, &'static str, bool), Menu(usize, String), Font(String), Do(Hit, &'static str) }

/// Small drawings in one style, `r` is 18 wide
fn drawing(c: &Canvas, t: Tool, r: Rect, ink: Color) {
    let p = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let q = |x: f32, y: f32, w: f32, h: f32| rect(r.x + r.w * x, r.y + r.h * y, r.w * w, r.h * h);
    let k = 1.4;
    let line = |l: &[(f32, f32)]| c.poly(&l.iter().map(|v| p(v.0, v.1)).collect::<Vec<_>>(), false, ink, Some(k));
    let full = |l: &[(f32, f32)]| c.poly(&l.iter().map(|v| p(v.0, v.1)).collect::<Vec<_>>(), true, ink, None);
    let dashes = |pts: &[(f32, f32)]| for (n, w) in pts.windows(2).enumerate() { if n % 2 == 0 { c.line(p(w[0].0, w[0].1), p(w[1].0, w[1].1), ink, k); } };
    match t {
        Tool::Move => { line(&[(0.5, 0.06), (0.5, 0.94)]); line(&[(0.06, 0.5), (0.94, 0.5)]); for l in [[(0.36, 0.2), (0.5, 0.06), (0.64, 0.2)], [(0.36, 0.8), (0.5, 0.94), (0.64, 0.8)], [(0.2, 0.36), (0.06, 0.5), (0.2, 0.64)], [(0.8, 0.36), (0.94, 0.5), (0.8, 0.64)]] { line(&l); } }
        Tool::Hand => { line(&[(0.24, 0.62), (0.12, 0.44), (0.2, 0.38), (0.32, 0.5), (0.32, 0.16), (0.42, 0.16), (0.42, 0.44)]); line(&[(0.42, 0.44), (0.42, 0.08), (0.53, 0.08), (0.53, 0.44)]); line(&[(0.53, 0.44), (0.53, 0.14), (0.64, 0.14), (0.64, 0.46)]); line(&[(0.64, 0.46), (0.64, 0.26), (0.76, 0.26), (0.76, 0.66), (0.64, 0.92), (0.38, 0.92), (0.24, 0.62)]); }
        Tool::Zoom => { c.oval(q(0.1, 0.1, 0.56, 0.56), ink, Some(k)); line(&[(0.6, 0.6), (0.9, 0.9)]); }
        Tool::Box => for (a, b) in [((0.1, 0.14), (0.9, 0.14)), ((0.9, 0.14), (0.9, 0.86)), ((0.9, 0.86), (0.1, 0.86)), ((0.1, 0.86), (0.1, 0.14))] { let l: Vec<(f32, f32)> = (0..=6).map(|i| { let s = i as f32 / 6.0; (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s) }).collect(); dashes(&l); },
        Tool::Oval => { let l: Vec<(f32, f32)> = (0..=18).map(|i| { let a = i as f32 / 18.0 * std::f32::consts::TAU; (0.5 + a.cos() * 0.42, 0.5 + a.sin() * 0.36) }).collect(); dashes(&l); }
        Tool::Lasso => { let l: Vec<(f32, f32)> = (0..=20).map(|i| { let a = i as f32 / 20.0 * std::f32::consts::TAU; (0.5 + a.cos() * 0.42, 0.38 + a.sin() * 0.26) }).collect(); line(&l); line(&[(0.26, 0.58), (0.2, 0.72), (0.32, 0.8), (0.24, 0.94)]); }
        Tool::Wand => { line(&[(0.1, 0.9), (0.6, 0.4)]); for (x, y) in [(0.72, 0.1), (0.9, 0.36), (0.5, 0.12), (0.88, 0.62), (0.74, 0.28)] { full(&[(x - 0.05, y), (x, y - 0.07), (x + 0.05, y), (x, y + 0.07)]); } }
        Tool::Crop => { line(&[(0.24, 0.04), (0.24, 0.76), (0.96, 0.76)]); line(&[(0.04, 0.24), (0.76, 0.24), (0.76, 0.96)]); }
        Tool::Picker => { line(&[(0.1, 0.9), (0.16, 0.7), (0.56, 0.3), (0.7, 0.44), (0.3, 0.84), (0.1, 0.9)]); line(&[(0.5, 0.22), (0.78, 0.5)]); full(&[(0.62, 0.3), (0.78, 0.1), (0.9, 0.12), (0.9, 0.24), (0.72, 0.4)]); }
        Tool::Brush => { line(&[(0.92, 0.08), (0.46, 0.54)]); line(&[(0.86, 0.06), (0.4, 0.48), (0.52, 0.6), (0.94, 0.14)]); full(&[(0.38, 0.52), (0.5, 0.64), (0.42, 0.84), (0.1, 0.92), (0.22, 0.64)]); }
        Tool::Pencil => { line(&[(0.1, 0.9), (0.18, 0.64), (0.7, 0.12), (0.88, 0.3), (0.36, 0.82), (0.1, 0.9)]); line(&[(0.6, 0.22), (0.78, 0.4)]); }
        Tool::Eraser => { line(&[(0.36, 0.86), (0.1, 0.6), (0.56, 0.14), (0.9, 0.48), (0.52, 0.86), (0.36, 0.86)]); line(&[(0.34, 0.36), (0.68, 0.7)]); line(&[(0.36, 0.88), (0.94, 0.88)]); }
        Tool::Fill => { line(&[(0.34, 0.12), (0.78, 0.5), (0.44, 0.86), (0.08, 0.5), (0.46, 0.16)]); full(&[(0.12, 0.5), (0.74, 0.5), (0.44, 0.82)]); full(&[(0.88, 0.6), (0.98, 0.82), (0.88, 0.94), (0.78, 0.82)]); }
        Tool::Gradient => { c.blend(q(0.08, 0.2, 0.84, 0.6), 2.0, p(0.08, 0.5), p(0.92, 0.5), &[(0.0, ink), (1.0, ink.a(0.0))]); c.edge(q(0.08, 0.2, 0.84, 0.6), 2.0, ink, 1.0); }
        Tool::Clone => { c.oval(q(0.34, 0.06, 0.32, 0.32), ink, Some(k)); line(&[(0.42, 0.38), (0.36, 0.6), (0.14, 0.62), (0.14, 0.76), (0.86, 0.76), (0.86, 0.62), (0.64, 0.6), (0.58, 0.38)]); line(&[(0.16, 0.92), (0.84, 0.92)]); }
        Tool::Blur => { line(&[(0.5, 0.06), (0.26, 0.42), (0.2, 0.62), (0.28, 0.82), (0.5, 0.92), (0.72, 0.82), (0.8, 0.62), (0.74, 0.42), (0.5, 0.06)]); line(&[(0.36, 0.62), (0.4, 0.74), (0.5, 0.79)]); }
        Tool::Lighten => { c.oval(q(0.3, 0.3, 0.4, 0.4), ink, Some(k)); for i in 0..8 { let (s, d) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); line(&[(0.5 + d * 0.32, 0.5 + s * 0.32), (0.5 + d * 0.46, 0.5 + s * 0.46)]); } }
        Tool::Darken => { let l: Vec<(f32, f32)> = (0..=14).map(|i| { let a = 0.7 + i as f32 / 14.0 * 4.6; (0.46 + a.cos() * 0.4, 0.5 + a.sin() * 0.4) }).chain((0..=10).map(|i| { let a = 4.9 - i as f32 / 10.0 * 3.7; (0.66 + a.cos() * 0.32, 0.42 + a.sin() * 0.36) })).collect(); line(&l); }
        Tool::Shape => { c.edge(q(0.08, 0.08, 0.58, 0.58), 1.5, ink, k); c.oval(q(0.38, 0.38, 0.54, 0.54), ink, Some(k)); }
        Tool::Line => { line(&[(0.1, 0.9), (0.88, 0.12)]); line(&[(0.58, 0.12), (0.88, 0.12), (0.88, 0.42)]); }
        Tool::Text => { line(&[(0.14, 0.24), (0.14, 0.1), (0.86, 0.1), (0.86, 0.24)]); line(&[(0.5, 0.1), (0.5, 0.9)]); line(&[(0.36, 0.9), (0.64, 0.9)]); }
    }
}
fn solid(c: u32) -> Color { Color(c & 0xFF_FFFF, (c >> 24) as f32 / 255.0) }

impl Window {
    pub(super) fn paint(&mut self) {
        if self.surface.w == 0 { return; }
        let t = theme().whole();
        let mut hots = vec![];
        self.surface.draw(self.scale, |c| {
            c.clear(t.back.a(1.0));
            let k = Kit::new(c, t, self.hover);
            self.paint_top(&k);
            self.paint_bar(&k);
            self.paint_rail(&k);
            self.paint_side(&k);
            self.paint_low(&k);
            k.hot(self.view(), Hit::View);
            hots = k.hots.take();
        });
        self.paint_view(hots);
        unsafe { let dc = GetDC(Some(self.me)); self.surface.copy_to(dc); ReleaseDC(Some(self.me), dc); }
    }
    /// Only the picture: while a stroke is drawn nothing else changes
    pub(super) fn paint_quick(&mut self) {
        if self.surface.w == 0 || self.sheet.is_some() || self.cook.is_some() || self.toast.is_some() { return self.paint(); }
        let hots = std::mem::take(&mut self.hots);
        self.paint_view(hots);
        let r = self.room();
        unsafe { let dc = GetDC(Some(self.me)); self.surface.stamp_to(dc, &RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }); ReleaseDC(Some(self.me), dc); }
    }
    fn paint_view(&mut self, hots: Vec<(Rect, Hit)>) {
        let t = theme().whole();
        let (r, wide) = (self.room(), self.surface.w as usize);
        tools::show(self.surface.dots(), wide, r, &self.art, self.mid, self.zoom, t.dark, 0xFF00_0000 | if t.dark { t.back.mix(Color(0xFFFFFF, 1.0), 0.075).0 } else { t.back.mix(Color(0, 1.0), 0.1).0 });
        let s = std::mem::take(&mut self.surface);
        s.touch(self.scale, rect(0.0, 0.0, self.w, self.h), |c| {
            let k = Kit::new(c, t, self.hover);
            *k.hots.borrow_mut() = hots;
            c.clipped(self.view(), || self.paint_over(&k));
            self.paint_cook(&k);
            if let Some(s) = &self.toast { k.toast(s, self.w, self.h - LOW, Hit::Other); }
            self.paint_sheet(&k);
            self.hots = k.hots.take();
        });
        self.surface = s;
    }
    fn paint_top(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let ink = if self.active { t.strong } else { t.ash };
        if let Some(i) = shell::icon("own:paint", (18.0 * self.scale).round() as i32) { c.image(&i, rect(13.0, 11.0, 18.0, 18.0), 0.0, 1.0); }
        let mut x = 38.0;
        for (n, s) in MENUS.iter().enumerate() { let r = rect(x, 6.0, width(s, text(12.5)).ceil() + 18.0, 28.0); if k.over(Hit::Menu(n)) { c.round(r, k.round(7.0), t.over()); } c.text(s, r, text(12.5), t.strong, Align::Center); k.hot(r, Hit::Menu(n)); x = r.right(); }
        x += 8.0;
        let (back, again) = self.art.steps();
        for (s, on, h) in [("\u{E7A7}", back.is_some() || self.busy(), Hit::Back), ("\u{E7A6}", again.is_some(), Hit::Again)] { let r = rect(x, 6.0, 30.0, 28.0); if on { k.sign(s, r, 12.5, false, h); } else { c.glyph(s, r, 12.5, t.faint); } x += 31.0; }
        let name = self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string());
        c.text(&format!("{name}{}", if self.art.changed() { " \u{2022}" } else { "" }), rect(x + 14.0, 0.0, (self.w - 126.0 - x - 20.0).max(0.0), TOP), text(12.5), ink, Align::Left);
        k.frame(self.me, self.w, self.active, [Hit::Min, Hit::Max, Hit::Close]);
    }
    pub(super) fn busy(&self) -> bool { self.float.is_some() || self.words.is_some() || self.cook.is_some() }
    pub(super) fn controls(&self) -> Vec<Ctl> {
        let o = &self.o;
        let size = || Ctl::Slide(0, "Size", ((o.size as f32).ln() / 500f32.ln()).clamp(0.0, 1.0), format!("{}", o.size));
        let hard = || Ctl::Slide(1, "Hardness", o.hard as f32 / 100.0, format!("{} %", o.hard));
        let strong = || Ctl::Slide(2, "Opacity", o.solid as f32 / 100.0, format!("{} %", o.solid));
        let alike = || Ctl::Slide(3, "Tolerance", o.tolerance as f32 / 160.0, format!("{}", o.tolerance));
        let how = || Ctl::Picks(0, ["New", "Add", "Take away", "Both"].into_iter().enumerate().map(|(n, s)| (s, o.how == n as u32)).collect());
        match self.tool {
            Tool::Move => if self.float.is_some() { vec![Ctl::Do(Hit::Yes, "Done"), Ctl::Do(Hit::No, "Undo it")] } else { vec![Ctl::Tick(4, "Grid of pixels", o.grid)] },
            Tool::Hand | Tool::Zoom => vec![Ctl::Do(Hit::Fit, "Whole picture"), Ctl::Do(Hit::Zoom, "Real size")],
            Tool::Box | Tool::Oval | Tool::Lasso => vec![how(), Ctl::Slide(10, "Soft edge", o.soft as f32 / 60.0, format!("{}", o.soft))],
            Tool::Wand => vec![how(), alike(), Ctl::Tick(0, "Only what hangs together", o.joined), Ctl::Tick(1, "All layers", o.all)],
            Tool::Crop => if self.crop.is_some() { vec![Ctl::Do(Hit::Yes, "Crop"), Ctl::Do(Hit::No, "Leave it")] } else { vec![] },
            Tool::Picker => vec![Ctl::Tick(1, "All layers", o.all)],
            Tool::Brush | Tool::Eraser | Tool::Clone => vec![size(), hard(), strong()], Tool::Pencil => vec![size(), strong()], Tool::Blur | Tool::Lighten | Tool::Darken => vec![size(), hard(), strong()],
            Tool::Fill => vec![alike(), strong(), Ctl::Tick(0, "Only what hangs together", o.joined), Ctl::Tick(1, "All layers", o.all)],
            Tool::Gradient => vec![Ctl::Picks(1, ["Straight", "Both ways", "Round", "Square", "Around"].into_iter().enumerate().map(|(n, s)| (s, o.grad == n as u32)).collect()), strong(), Ctl::Tick(2, "To transparent", o.clear)],
            Tool::Shape => { let mut l = vec![Ctl::Menu(2, SHAPES[o.shape.min(7) as usize].into()), Ctl::Picks(3, ["Line", "Filled", "Both"].into_iter().enumerate().map(|(n, s)| (s, o.fill == n as u32)).collect()), Ctl::Slide(0, "Thickness", ((o.size as f32).ln() / 500f32.ln()).clamp(0.0, 1.0), format!("{}", o.size))]; if o.shape == 0 { l.push(Ctl::Slide(4, "Corners", o.corner as f32 / 200.0, format!("{}", o.corner))); } l }
            Tool::Line => vec![size(), strong(), Ctl::Tick(3, "Arrow", o.arrow), Ctl::Tick(5, "Dashes", o.dashes)],
            Tool::Text => vec![Ctl::Font(if o.font.is_empty() { "Segoe UI".into() } else { o.font.clone() }), Ctl::Slide(5, "Size", (o.letters as f32 / 300.0).sqrt(), format!("{}", o.letters)), Ctl::Tick(6, "Bold", o.bold), Ctl::Tick(7, "Italic", o.italic), Ctl::Tick(8, "Underlined", o.under)],
        }
    }
    fn paint_bar(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let name = TOOLS.iter().find(|x| x.0 == self.tool).map_or("", |x| x.1);
        k.say(name, rect(14.0, TOP, 170.0, BAR - 4.0), medium(12.5), t.strong);
        let (mut x, y) = (14.0 + width(name, medium(12.5)).ceil() + 18.0, TOP + 5.0);
        let end = self.w - SIDE - 8.0;
        for i in self.controls() {
            let w = match &i { Ctl::Slide(..) => 178.0, Ctl::Picks(_, l) => l.iter().map(|p| width(p.0, medium(12.0)).ceil() + 18.0).sum::<f32>() + 4.0, Ctl::Tick(_, s, _) => width(s, text(12.0)).ceil() + 25.0, Ctl::Menu(_, s) => width(s, medium(12.0)).ceil() + 36.0, Ctl::Font(s) => (width(s, medium(12.0)).ceil() + 36.0).clamp(90.0, 190.0), Ctl::Do(_, s) => width(s, medium(12.0)).ceil() + 24.0 };
            // What does not fit is left out, the window can be made wider
            if x + w > end { break; }
            match i {
                Ctl::Slide(n, s, v, says) => { let l = width(s, text(12.0)).ceil(); k.say(s, rect(x, y, l + 2.0, 28.0), text(12.0), t.ash); let r = rect(x + l + 14.0, y, w - l - 14.0 - 48.0, 28.0); k.slide(r, v, Hit::Slide(n)); k.say(&says, rect(r.right() + 13.0, y, 40.0, 28.0), text(12.0), t.text); }
                Ctl::Picks(n, l) => { c.round(rect(x, y, w, 28.0), k.round(8.0), t.fold); let mut q = x + 2.0; for (m, (s, on)) in l.iter().enumerate() { let r = rect(q, y + 2.0, width(s, medium(12.0)).ceil() + 18.0, 24.0); let h = Hit::Pick(n, m as u32); if *on { c.round(r, k.round(6.0), t.accent); } else if k.over(h) { c.round(r, k.round(6.0), t.over()); } c.text(s, r, medium(12.0), if *on { t.on_accent } else { t.text }, Align::Center); k.hot(r, h); q = r.right(); } }
                Ctl::Tick(n, s, on) => { let h = Hit::Tick(n); let b = rect(x, y + 6.0, 16.0, 16.0); if on { c.round(b, k.round(5.0), t.accent); c.glyph(sign::CHECK, b, 10.0, t.on_accent); } else { c.edge(b, k.round(5.0), if k.over(h) { t.ash } else { t.faint }, 1.3); } k.say(s, rect(x + 22.0, y, w, 28.0), text(12.0), t.text); k.hot(rect(x - 3.0, y, w + 3.0, 28.0), h); }
                Ctl::Menu(..) | Ctl::Font(_) => { let (s, h) = match i { Ctl::Menu(n, s) => (s, Hit::Pick(n, 0)), Ctl::Font(s) => (s, Hit::Font), _ => continue }; let r = rect(x, y, w, 28.0); c.round(r, k.round(8.0), if k.over(h) { t.over() } else { t.fold }); k.say(&s, rect(x + 11.0, y, w - 30.0, 28.0), medium(12.0), t.strong); c.glyph(sign::DOWN, rect(r.right() - 22.0, y, 16.0, 28.0), 8.0, t.ash); k.hot(r, h); }
                Ctl::Do(h, s) => { let r = rect(x, y, w, 28.0); let main = h == Hit::Yes; c.round(r, k.round(8.0), if main { t.accent } else if k.over(h) { t.over() } else { t.fold }); c.text(s, r, medium(12.0), if main { t.on_accent } else { t.strong }, Align::Center); k.hot(r, h); }
            }
            x += w + 16.0;
        }
    }
    fn paint_rail(&self, k: &Kit<Hit>) {
        let two = self.rail() > 50.0;
        for (n, (tool, ..)) in TOOLS.iter().enumerate() {
            let r = if two { rect(7.0 + (n % 2) as f32 * 30.0, TOP + BAR + 2.0 + (n / 2) as f32 * 30.0, 29.0, 29.0) } else { rect(7.0, TOP + BAR + 2.0 + n as f32 * 30.0, 29.0, 29.0) };
            let (on, over) = (*tool == self.tool, k.over(Hit::Tool(n)));
            if on { k.c.round(r, k.round(8.0), k.t.accent); } else if over { k.c.round(r, k.round(8.0), k.t.over()); }
            drawing(k.c, *tool, r.inset(6.5), if on { k.t.on_accent } else { k.t.strong });
            k.hot(r, Hit::Tool(n));
        }
    }
    /// Left edge and width of what stands at the right
    pub(super) fn side(&self) -> (f32, f32) { (self.w - SIDE + 12.0, SIDE - 24.0) }
    fn paint_side(&self, k: &Kit<Hit>) {
        let (c, t) = (k.c, k.t);
        let (x, w) = self.side();
        let mut y = TOP + 6.0;
        // Colour: field, hue, opacity
        let f = rect(x, y, w, FIELD);
        let pure = from_hsv([self.hsv[0], 1.0, 1.0]);
        c.round(f, k.round(8.0), Color(pure & 0xFF_FFFF, 1.0));
        c.blend(f, k.round(8.0), (f.x, 0.0), (f.right(), 0.0), &[(0.0, Color(0xFFFFFF, 1.0)), (1.0, Color(0xFFFFFF, 0.0))]);
        c.blend(f, k.round(8.0), (0.0, f.y), (0.0, f.bottom()), &[(0.0, Color(0, 0.0)), (1.0, Color(0, 1.0))]);
        let (px, py) = (f.x + f.w * self.hsv[1], f.y + f.h * (1.0 - self.hsv[2]));
        c.oval(rect(px - 6.0, py - 6.0, 12.0, 12.0), Color(0, 0.6), Some(3.0));
        c.oval(rect(px - 6.0, py - 6.0, 12.0, 12.0), Color(0xFFFFFF, 1.0), Some(1.6));
        k.hot(f, Hit::Slide(8));
        y += FIELD + 9.0;
        let bar = |y: f32, v: f32, h: Hit, stops: &[(f32, Color)]| { let r = rect(x, y, w, 12.0); c.blend(r, 6.0, (r.x, 0.0), (r.right(), 0.0), stops); let q = r.x + 6.0 + (r.w - 12.0) * v; c.oval(rect(q - 6.0, y, 12.0, 12.0), Color(0, 0.5), Some(3.0)); c.oval(rect(q - 6.0, y, 12.0, 12.0), Color(0xFFFFFF, 1.0), Some(1.8)); k.hot(rect(x, y - 3.0, w, 18.0), h); };
        bar(y, self.hsv[0], Hit::Slide(7), &(0..=6).map(|i| (i as f32 / 6.0, Color(from_hsv([i as f32 / 6.0, 1.0, 1.0]) & 0xFF_FFFF, 1.0))).collect::<Vec<_>>());
        y += 20.0;
        let now = self.colour();
        bar(y, (now >> 24) as f32 / 255.0, Hit::Slide(9), &[(0.0, t.fold), (1.0, Color(now & 0xFF_FFFF, 1.0))]);
        y += 22.0;
        for n in [1, 0] {
            let r = rect(x + n as f32 * 16.0, y + n as f32 * 9.0, 28.0, 25.0);
            c.round(r.inset(-1.5), k.round(8.0), t.back.a(1.0));
            c.round(r, k.round(7.0), Color(self.colours[n] & 0xFF_FFFF, 1.0));
            c.edge(r, k.round(7.0), if self.chosen == n { t.strong } else { t.ash.a(0.6) }, if self.chosen == n { 1.8 } else { 1.0 });
            k.hot(r, Hit::Colour(n));
        }
        k.sign("\u{E8AB}", rect(x + 52.0, y + 5.0, 25.0, 25.0), 11.0, false, Hit::Swap);
        let hex = rect(x + 84.0, y + 4.0, w - 84.0, 27.0);
        c.round(hex, k.round(7.0), if k.over(Hit::Hex) { t.over() } else { t.fold });
        c.text(&format!("#{:06X}{}", now & 0xFF_FFFF, if now >> 24 < 255 { format!("  {} %", (now >> 24) * 100 / 255) } else { String::new() }), hex, medium(12.0), t.strong, Align::Center);
        k.hot(hex, Hit::Hex);
        y += 43.0;
        let s = (w - 11.0 * 3.0) / 12.0;
        for (n, v) in SWATCHES.iter().enumerate() { let r = rect(x + (n % 12) as f32 * (s + 3.0), y + (n / 12) as f32 * (s + 3.0), s, s); c.round(r, 3.0, Color(*v, 1.0)); if k.over(Hit::Swatch(n)) { c.edge(r.inset(-1.5), 4.0, t.strong, 1.4); } else { c.edge(r, 3.0, t.ash.a(0.35), 1.0); } k.hot(r, Hit::Swatch(n)); }
        y += 2.0 * (s + 3.0) + 9.0;
        c.fill(rect(x, y, w, 1.0), t.line);
        y += 8.0;
        // Layers, the upper one first
        k.say("Layers", rect(x + 1.0, y, 60.0, 26.0), medium(12.5), t.strong);
        let l = self.art.layer();
        let mode = MODES.iter().find(|m| m.0 == l.mode).map_or("", |m| m.1);
        let mw = width(mode, medium(12.0)).ceil() + 32.0;
        let r = rect(x + w - mw, y, mw, 26.0);
        c.round(r, k.round(7.0), if k.over(Hit::Mode) { t.over() } else { t.fold });
        k.say(mode, rect(r.x + 10.0, y, mw, 26.0), medium(12.0), t.strong);
        c.glyph(sign::DOWN, rect(r.right() - 20.0, y, 14.0, 26.0), 8.0, t.ash);
        k.hot(r, Hit::Mode);
        y += 31.0;
        k.say("Opacity", rect(x + 1.0, y, 50.0, 22.0), text(12.0), t.ash);
        k.slide(rect(x + 60.0, y, w - 106.0, 22.0), l.solid as f32 / 256.0, Hit::Slide(6));
        k.say(&format!("{} %", l.solid * 100 / 256), rect(x + w - 34.0, y, 40.0, 22.0), text(12.0), t.text);
        let room = self.layers_room();
        k.view.set(Some(room));
        c.clipped(room, || for (n, l) in self.art.layers.iter().enumerate() {
            let mut r = self.row(n);
            if let Some(Drag::Layer(m, off, true)) = self.drag && m == n { r.y = self.pointer.1 - off; }
            if r.y > room.bottom() || r.bottom() < room.y { continue; }
            let (on, over) = (n == self.art.at, matches!(self.hover, Some(Hit::Layer(m) | Hit::Eye(m)) if m == n));
            if on { c.round(r, k.round(9.0), t.raised); } else if over { c.round(r, k.round(9.0), t.fold); }
            k.hot(r, Hit::Layer(n));
            let q = 34.0;
            let z = (q / self.art.w as f32).min(q / self.art.h as f32);
            let (iw, ih) = (((self.art.w as f32 * z) as usize).max(1), ((self.art.h as f32 * z) as usize).max(1));
            let px: Vec<u8> = (0..iw * ih).flat_map(|i| { let v = l.px[((i / iw) as f32 / ih as f32 * self.art.h as f32) as usize * self.art.w + ((i % iw) as f32 / iw as f32 * self.art.w as f32) as usize]; tools::bound(v).to_le_bytes() }).collect();
            let at = rect(r.x + 5.0 + (q - iw as f32) / 2.0, r.y + 5.0 + (q - ih as f32) / 2.0, iw as f32, ih as f32);
            c.checker(at, 4.0, if t.dark { [Color(0x2A2A2A, 1.0), Color(0x383838, 1.0)] } else { [Color(0xFFFFFF, 1.0), Color(0xE4E4E4, 1.0)] });
            c.image(&Image::new(iw as u32, ih as u32, px), at, 0.0, if l.seen { 1.0 } else { 0.4 });
            c.edge(at, 0.0, t.ash.a(0.4), 1.0);
            k.say(&l.name, rect(r.x + 47.0, r.y, r.w - 78.0, r.h), if on { medium(12.5) } else { text(12.5) }, if l.seen { t.strong } else { t.ash });
            k.sign(if l.seen { "\u{E7B3}" } else { "\u{ED1A}" }, rect(r.right() - 31.0, r.y + 9.0, 26.0, 26.0), 12.0, false, Hit::Eye(n));
        });
        k.view.set(None);
        let y = self.h - LOW - 32.0;
        let many = self.art.layers.len() > 1;
        for (i, (s, on, h)) in [("\u{E710}", true, Hit::New), ("\u{E8C8}", true, Hit::Twin), ("\u{E74B}", self.art.at > 0, Hit::Down), (sign::BIN, many, Hit::Bin)].into_iter().enumerate() { let r = rect(x + i as f32 * 33.0, y, 30.0, 28.0); if on { k.sign(s, r, 12.5, false, h); } else { c.glyph(s, r, 12.5, t.faint); } }
    }
    pub(super) fn layers_room(&self) -> Rect { let (x, w) = self.side(); let s = (w - 33.0) / 12.0; let y = TOP + 6.0 + FIELD + 9.0 + 20.0 + 22.0 + 43.0 + 2.0 * (s + 3.0) + 9.0 + 8.0 + 31.0 + 28.0; rect(x, y, w, (self.h - LOW - 36.0 - y).max(1.0)) }
    pub(super) fn row(&self, n: usize) -> Rect { let r = self.layers_room(); rect(r.x, r.y + (self.art.layers.len() - 1 - n) as f32 * (ROW + 2.0) - self.scroll.now(), r.w, ROW) }
    fn paint_low(&self, k: &Kit<Hit>) {
        let (t, y) = (k.t, self.h - LOW);
        k.say(&format!("{} \u{D7} {}", self.art.w, self.art.h), rect(14.0, y, 110.0, LOW), text(11.5), t.ash);
        let p = self.on(self.pointer);
        if self.hover == Some(Hit::View) && p.0 >= 0.0 && p.1 >= 0.0 && p.0 < self.art.w as f32 && p.1 < self.art.h as f32 { k.say(&format!("{}, {}", p.0 as i32, p.1 as i32), rect(130.0, y, 90.0, LOW), text(11.5), t.ash); }
        if self.art.mask.is_some() && self.w > 900.0 { let r = self.art.selected(); k.say(&format!("{} \u{D7} {} selected", r.w, r.h), rect(226.0, y, 170.0, LOW), text(11.5), t.ash); }
        let s = format!("{:.0} %", self.zoom * 100.0);
        let r = rect(self.w - SIDE - 64.0, y + 2.0, 54.0, LOW - 4.0);
        if k.over(Hit::Zoom) { k.c.round(r, k.round(6.0), t.over()); }
        k.c.text(&s, r, medium(11.5), t.text, Align::Center);
        k.hot(r, Hit::Zoom);
        k.sign("\u{E9A6}", rect(r.x - 28.0, y + 2.0, 24.0, LOW - 4.0), 11.0, false, Hit::Fit);
    }
    /// Frames, handles and the ring of the brush, over the picture
    fn paint_over(&self, k: &Kit<Hit>) {
        let c = k.c;
        let (white, black) = (Color(0xFFFFFF, 1.0), Color(0, 0.75));
        let frame = |p: &[(f32, f32)], closed: bool| { c.poly(p, closed, black, Some(2.6)); c.poly(p, closed, white, Some(1.2)); };
        if self.o.grid && self.zoom / self.scale >= 7.0 {
            let v = self.view();
            let ((x0, y0), (x1, y1)) = (self.on((v.x, v.y)), self.on((v.right(), v.bottom())));
            for x in x0.max(0.0) as i32..=(x1.min(self.art.w as f32)) as i32 { let q = self.off((x as f32, 0.0)).0; c.fill(rect(q, v.y, 1.0, v.h), Color(0x808080, 0.35)); }
            for y in y0.max(0.0) as i32..=(y1.min(self.art.h as f32)) as i32 { let q = self.off((0.0, y as f32)).1; c.fill(rect(v.x, q, v.w, 1.0), Color(0x808080, 0.35)); }
        }
        if let Some(f) = &self.float {
            let l = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|p| self.off(f.out(p)));
            frame(&l, true);
            for (u, v) in SIDES { let p = self.off(f.out((u, v))); c.round(rect(p.0 - 5.0, p.1 - 5.0, 10.0, 10.0), 2.5, black); c.round(rect(p.0 - 4.0, p.1 - 4.0, 8.0, 8.0), 2.0, white); }
            let (a, b) = self.turner(f);
            c.line(a, b, white, 1.2);
            c.oval(rect(b.0 - 5.5, b.1 - 5.5, 11.0, 11.0), black, None);
            c.oval(rect(b.0 - 4.5, b.1 - 4.5, 9.0, 9.0), white, None);
        }
        if let (Some(w), Some(t)) = (&self.words, self.written()) {
            let (tw, th) = t.size();
            let (a, b) = (self.off(w.place), self.off((w.place.0 + tw, w.place.1 + th)));
            c.edge(rect(a.0 - 5.0, a.1 - 3.0, (b.0 - a.0).max(6.0) + 10.0, b.1 - a.1 + 6.0), 3.0, white, 1.0);
            c.edge(rect(a.0 - 6.0, a.1 - 4.0, (b.0 - a.0).max(6.0) + 12.0, b.1 - a.1 + 8.0), 4.0, black, 1.0);
            let (x, y, h) = t.caret(w.at);
            let p = self.off((w.place.0 + x, w.place.1 + y));
            let h = h * self.zoom / self.scale;
            c.fill(rect(p.0 - 1.5, p.1, 3.0, h), black);
            c.fill(rect(p.0 - 0.5, p.1, 1.0, h), white);
        }
        if let Some(r) = self.crop {
            let (a, b) = (self.off((r.x as f32, r.y as f32)), self.off(((r.x + r.w) as f32, (r.y + r.h) as f32)));
            let v = self.view();
            for q in [rect(v.x, v.y, v.w, a.1 - v.y), rect(v.x, b.1, v.w, v.bottom() - b.1), rect(v.x, a.1, a.0 - v.x, b.1 - a.1), rect(b.0, a.1, v.right() - b.0, b.1 - a.1)] { if q.w > 0.0 && q.h > 0.0 { c.fill(q, Color(0, 0.55)); } }
            for i in 1..3 { let s = i as f32 / 3.0; c.fill(rect(a.0 + (b.0 - a.0) * s, a.1, 1.0, b.1 - a.1), white.a(0.35)); c.fill(rect(a.0, a.1 + (b.1 - a.1) * s, b.0 - a.0, 1.0), white.a(0.35)); }
            frame(&[a, (b.0, a.1), b, (a.0, b.1)], true);
        }
        match &self.drag {
            Some(Drag::From(from, _)) => { let (a, b) = (self.off(*from), self.off(self.end_of(*from))); match self.tool { Tool::Box => frame(&[a, (b.0, a.1), b, (a.0, b.1)], true), Tool::Oval => { let r = rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()); c.oval(r, black, Some(2.6)); c.oval(r, white, Some(1.2)); } Tool::Gradient => { frame(&[a, b], false); for p in [a, b] { c.oval(rect(p.0 - 5.0, p.1 - 5.0, 10.0, 10.0), black, None); c.oval(rect(p.0 - 4.0, p.1 - 4.0, 8.0, 8.0), white, None); } } _ => {} } }
            Some(Drag::Lasso(l)) => frame(&l.iter().map(|p| self.off(*p)).collect::<Vec<_>>(), false),
            _ => {}
        }
        if self.tool == Tool::Clone && let Some((from, off)) = self.from { let p = match (off, &self.drag) { (Some(o), Some(Drag::Stroke(..))) => { let q = self.on(self.pointer); (q.0 + o.0, q.1 + o.1) } _ => from }; let p = self.off(p); for (a, b) in [((-8.0, 0.0), (8.0, 0.0)), ((0.0, -8.0), (0.0, 8.0))] { c.line((p.0 + a.0, p.1 + a.1), (p.0 + b.0, p.1 + b.1), black, 3.0); c.line((p.0 + a.0, p.1 + a.1), (p.0 + b.0, p.1 + b.1), white, 1.2); } }
        if self.hover == Some(Hit::View) && matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Clone | Tool::Blur | Tool::Lighten | Tool::Darken | Tool::Pencil) && !matches!(self.drag, Some(Drag::Pan(..))) {
            let d = self.o.size as f32 * self.zoom / self.scale;
            if d > 5.0 { let r = rect(self.pointer.0 - d / 2.0, self.pointer.1 - d / 2.0, d, d); if self.tool == Tool::Pencil { let p = self.on(self.pointer); let n = self.o.size as f32; let a = self.off(((p.0.floor() - (n - 1.0) / 2.0).round(), (p.1.floor() - (n - 1.0) / 2.0).round())); let q = rect(a.0, a.1, d, d); c.edge(q.inset(-1.0), 0.0, black, 1.0); c.edge(q, 0.0, white, 1.0); } else { c.oval(r, black, Some(2.4)); c.oval(r, white, Some(1.1)); } }
        }
    }
    /// Where the handle to turn hangs on, and where it is
    pub(super) fn turner(&self, f: &Float) -> ((f32, f32), (f32, f32)) { let (a, m) = (self.off(f.out((0.0, -1.0))), self.off(f.at)); let (dx, dy) = (a.0 - m.0, a.1 - m.1); let l = dx.hypot(dy).max(1.0); (a, (a.0 + dx / l * 24.0, a.1 + dy / l * 24.0)) }

    fn paint_cook(&self, k: &Kit<Hit>) {
        let Some(cook) = &self.cook else { return };
        let (c, t, e, v) = (k.c, k.t, &EFFECTS[cook.n], self.view());
        let w = 292.0f32.min(v.w - 16.0);
        let h = 92.0 + e.knobs.len() as f32 * 31.0;
        let r = rect(v.right() - w - 12.0, (v.bottom() - h - 12.0).max(v.y + 4.0), w, h);
        c.shadow(r, k.round(13.0), 14.0, t.shade(0.55));
        c.round(r, k.round(13.0), t.back.a(1.0));
        t.edge(c, r, k.round(13.0));
        k.hot(r, Hit::Other);
        k.say(e.name, rect(r.x + 17.0, r.y + 11.0, w - 34.0, 22.0), medium(14.0), t.strong);
        if cook.busy { c.text("Working", rect(r.x + 17.0, r.y + 11.0, w - 34.0, 22.0), text(11.5), t.ash, Align::Right); }
        for (n, q) in e.knobs.iter().enumerate() {
            let y = r.y + 40.0 + n as f32 * 31.0;
            k.say(q.0, rect(r.x + 17.0, y, 100.0, 26.0), text(12.0), t.ash);
            k.slide(rect(r.x + 122.0, y, w - 122.0 - 62.0, 26.0), (cook.knobs[n] - q.1) / (q.2 - q.1), Hit::Slide(20 + n));
            let s = if q.2 - q.1 <= 12.0 && cook.knobs[n].fract() != 0.0 { format!("{:.2}", cook.knobs[n]) } else { format!("{:.0}", cook.knobs[n]) };
            c.text(&s, rect(r.right() - 56.0, y, 39.0, 26.0), text(12.0), t.text, Align::Right);
        }
        let x = k.button("", "Done", "Enter", r.right() - 14.0, r.bottom() - 44.0, true, Hit::Yes);
        k.button("", "Leave it", "Esc", x - 8.0, r.bottom() - 44.0, false, Hit::No);
    }
    fn paint_sheet(&self, k: &Kit<Hit>) {
        let Some(s) = &self.sheet else { return };
        let (c, t) = (k.c, k.t);
        k.hots.borrow_mut().retain(|h| matches!(h.1, Hit::Min | Hit::Max | Hit::Close));
        c.fill(rect(0.0, TOP, self.w, self.h - TOP), Color(0, 0.45));
        let (title, says, h, yes) = match &s.what { What::New => ("New picture", "Width and height in pixels", 204.0, "Make it"), What::Size => ("Another size", "All layers are scaled", 204.0, "Scale"), What::Canvas => ("Size of the canvas", "The picture stays, there is more or less around it", 262.0, "Change it"), What::Name(_) => ("Name of the layer", "", 150.0, "Rename"), What::Hex => ("Colour", "Six digits, for example FF6B1A", 170.0, "Take it"), What::Lose(_) => ("Save the changes?", "They are lost otherwise", 124.0, "Save") };
        let w = 372.0;
        let r = rect((self.w - w) / 2.0, ((self.h - h) / 2.0).max(TOP + 4.0), w, h);
        c.shadow(r, k.round(14.0), 16.0, t.shade(0.6));
        c.round(r, k.round(14.0), t.back.a(1.0));
        t.edge(c, r, k.round(14.0));
        k.hot(r, Hit::Other);
        k.say(title, rect(r.x + 20.0, r.y + 15.0, w - 40.0, 22.0), medium(15.0), t.strong);
        if !says.is_empty() { k.say(says, rect(r.x + 20.0, r.y + 38.0, w - 40.0, 19.0), text(12.5), t.ash); }
        let y = r.y + if says.is_empty() { 50.0 } else { 68.0 };
        let field = |q: Rect, n: usize, empty: &str| { c.round(q, k.round(8.0), t.card); c.edge(q, k.round(8.0), if s.at == n { t.ash } else { t.line }, 1.0); s.f[n].draw(c, &t, rect(q.x + 11.0, q.y, q.w - 20.0, q.h), text(13.0), empty, s.at == n); k.hot(q, Hit::Line(n)); };
        match &s.what {
            What::Name(_) | What::Hex => field(rect(r.x + 20.0, y, w - 40.0, 34.0), 0, ""),
            What::Lose(_) => {}
            _ => {
                field(rect(r.x + 20.0, y, 130.0, 34.0), 0, "Width");
                c.text("\u{D7}", rect(r.x + 150.0, y, 24.0, 34.0), text(13.0), t.ash, Align::Center);
                field(rect(r.x + 174.0, y, 130.0, 34.0), 1, "Height");
                if matches!(s.what, What::Size) { k.sign(if s.lock { "\u{E72E}" } else { "\u{E785}" }, rect(r.x + 312.0, y + 2.0, 32.0, 30.0), 13.0, s.lock, Hit::Lock); }
                let label = match s.what { What::New => Some("White, not transparent"), What::Size => Some("Smooth. Off: hard pixels stay hard"), _ => None };
                if let Some(l) = label { let b = rect(r.x + 21.0, y + 49.0, 16.0, 16.0); if s.tick { c.round(b, k.round(5.0), t.accent); c.glyph(sign::CHECK, b, 10.0, t.on_accent); } else { c.edge(b, k.round(5.0), t.faint, 1.3); } k.say(l, rect(r.x + 45.0, y + 45.0, 260.0, 24.0), text(12.5), t.text); k.hot(rect(r.x + 16.0, y + 45.0, 260.0, 24.0), Hit::Tick(99)); }
                if matches!(s.what, What::Canvas) { for n in 0..9 { let q = rect(r.x + 20.0 + (n % 3) as f32 * 30.0, y + 44.0 + (n / 3) as f32 * 26.0, 27.0, 23.0); let on = s.anchor == n; c.round(q, k.round(6.0), if on { t.accent } else if k.over(Hit::Anchor(n)) { t.over() } else { t.fold }); k.hot(q, Hit::Anchor(n)); } k.say("The picture stays here", rect(r.x + 122.0, y + 68.0, 200.0, 24.0), text(12.5), t.text); }
            }
        }
        let b = r.bottom() - 46.0;
        let x = k.button("", yes, "", r.right() - 16.0, b, true, Hit::Yes);
        let x = if matches!(s.what, What::Lose(_)) { k.button("", "Do not save", "", x - 8.0, b, false, Hit::Skip) } else { x };
        k.button("", "Cancel", "", x - 8.0, b, false, Hit::No);
    }
}
pub(super) const SIDES: [(f32, f32); 8] = [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];
pub(super) fn ink(c: u32) -> Color { solid(c) }
