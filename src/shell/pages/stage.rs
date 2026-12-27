//! Music you can see: what the player plays right now, on the page Music. The picture of the page stands still below it, and only the piece where something moves is drawn anew.
use super::*;
use crate::{shell::menu::{self, item}, sys::hear::Ear, ui::sign};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Form { Bars, Wave, Ring }
/// One bar and the gap beside it.
const STEP: f32 = 6.0;
const RAYS: usize = 84;

/// What the user has chosen. Without animations there is none.
pub(super) fn form() -> Option<Form> { let c = cfg(); if c.get("motion") == "off" { return None; } match c.get("music_show") { "bars" => Some(Form::Bars), "wave" => Some(Form::Wave), "ring" => Some(Form::Ring), _ => None } }

impl Pages {
    /// The words or the queue stand where the bars would be.
    pub(super) fn aside(&self) -> bool { self.side_view > 0 && bridge::now().on && sh(|s| s.song.player == "Spotify") }
    /// Where something moves. The lower edge of bars and wave stands on the line of the song.
    fn stage(&self) -> Option<(Form, Rect)> {
        let f = form().filter(|_| self.tab == MUSIC && !sh(|s| s.song.title.is_empty()))?;
        Some(if self.large { (if f == Form::Ring { Form::Bars } else { f }, bx(40.0, 176.0, 700.0, 258.0)) } else if f == Form::Ring { (f, bx(21.0, 57.0, 293.0, 329.0)) } else if self.aside() { (f, bx(372.0, 249.0, 652.0, 259.0)) } else { (f, bx(326.0, 154.0, 698.0, 209.0)) })
    }
    /// Listens as long as there is something to hear and to see, and not a moment longer.
    pub(super) fn tune(&mut self) {
        let song = sh(|s| (s.song.playing, s.song.player.clone()));
        if !(self.open && song.0 && !crate::DRY && self.stage().is_some()) { self.ear = None; } else if self.ear.as_ref().is_none_or(|e| e.player != song.1) { self.ear = Some(Ear::new(&song.1)); win::animate(self.me); }
    }
    /// After the page was drawn: notes how it looks without the bars, and puts them on.
    pub(super) fn set(&mut self) {
        let Some((_, r)) = self.stage() else { return };
        let p = self.pixels(r);
        self.ground.size(p.right - p.left, p.bottom - p.top);
        self.ground.piece(&self.surface, POINT { x: p.left, y: p.top }, POINT::default(), p.right - p.left, p.bottom - p.top);
        self.draw_show();
    }
    fn pixels(&self, r: Rect) -> RECT { let k = self.screen.scale; RECT { left: ((r.x + SIDE) * k).floor() as i32, top: (r.y * k).floor() as i32, right: ((r.right() + SIDE) * k).ceil() as i32, bottom: (r.bottom() * k).ceil() as i32 } }
    fn draw_show(&self) {
        let Some((f, r)) = self.stage() else { return };
        let t = theme();
        let bars = &self.show.bars;
        if bars.iter().all(|b| *b == 0.0) { return; }
        let song = sh(|s| s.song.clone());
        let color = song.color.map_or(t.ring, |c| Color(c, 1.0)).seen(t.card, 2.2);
        let at = match self.drag { Some((Hit::Seek, v)) => v, _ if song.length > 0.0 => (song.position() / song.length) as f32, _ => 1.0 };
        let sung = r.x + r.w * at.clamp(0.0, 1.0);
        if f == Form::Bars {
            return self.surface.sticks(self.screen.scale, bars.iter().enumerate().filter(|b| b.1 * r.h >= 1.0).map(|(i, v)| {
                let (x, h) = (r.x + i as f32 * STEP + (STEP - 3.0) / 2.0, (v * r.h).max(3.0));
                (rect(x + SIDE, r.bottom() - h, 3.0, h), if x + 1.5 <= sung { color } else { color.a(0.26) })
            }));
        }
        self.surface.touch(self.screen.scale, Rect { x: r.x + SIDE, ..r }, |c| c.moved(SIDE, 0.0, || match f {
            Form::Bars => {}
            Form::Wave => {
                let step = r.w / (bars.len() as f32 - 1.0);
                let p: Vec<(f32, f32)> = bars.iter().enumerate().map(|(i, v)| (r.x + i as f32 * step, r.bottom() - 1.0 - v * (r.h - 3.0))).collect();
                c.clipped(Rect { w: sung - r.x, ..r }, || c.graph(&p, r.bottom(), color));
                c.clipped(Rect { x: sung, w: r.right() - sung, ..r }, || c.graph(&p, r.bottom(), color.a(0.30)));
            }
            Form::Ring => {
                let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                // Low notes at the foot, and up on both sides
                for i in 0..RAYS {
                    let v = bars[if i < RAYS / 2 { i } else { RAYS - 1 - i }];
                    let (s, k) = ((i as f32 + 0.5) / RAYS as f32 * std::f32::consts::TAU).sin_cos();
                    let (a, b) = (COVER + 7.0, COVER + 7.0 + v * 36.0);
                    c.line((x - s * a, y + k * a), (x - s * b, y + k * b), color.a(0.35 + 0.65 * v), 3.0);
                }
            }
        }));
    }
    /// One step. `fresh`: the page has just been drawn, so there is nothing to bring to the window yet. `true` as long as something can move.
    pub(super) fn dance(&mut self, fresh: bool) -> bool {
        let Some((f, r)) = self.stage() else { self.show.bars.clear(); return false };
        // More than sixty a second nobody sees
        if self.danced.elapsed().as_micros() < 15_000 { return true; }
        self.danced = Instant::now();
        let n = match f { Form::Bars => (r.w / STEP) as usize, Form::Wave => 34, Form::Ring => RAYS / 2 };
        let heard = self.ear.as_ref().map(|e| e.now());
        let moves = self.show.step(heard.as_deref(), n);
        if !fresh && self.ground.w > 0 {
            let p = self.pixels(r);
            self.surface.piece(&self.ground, POINT::default(), POINT { x: p.left, y: p.top }, p.right - p.left, p.bottom - p.top);
            self.draw_show();
            self.surface.present(self.me, p);
        }
        moves
    }
    /// The whole page for the music. The way back is a press on the cover, or Esc.
    pub(super) fn whole_page(&self, k: &Kit, song: &crate::sys::media::Song, color: Color) {
        let (c, t) = (k.c, k.t);
        let turn = part(ms_since(self.turned), 500.0);
        k.arrive(0, || {
            let r = bx(20.0, 56.0, 720.0, 330.0);
            k.card(r);
            if song.color.is_some() { c.blend(r, k.round(18.0), (0.0, r.bottom()), (0.0, r.y), &[(0.0, color.a(0.22 * turn)), (1.0, color.a(0.02))]); }
            self.cover_at(k, bx(40.0, 74.0, 104.0, 138.0), 10.0, turn);
            k.say(&song.title, bx(120.0, 78.0, 560.0, 108.0), semi(21.0), t.strong, Align::Left);
            k.say(&song.artist, bx(120.0, 108.0, 560.0, 130.0), text(13.5), t.ash, Align::Left);
            self.extras(k, 702.0, 92.0, &song.player, color);
            // The line that is sung just now
            let l = bridge::now();
            if song.player == "Spotify" && let Some((_, lines)) = l.words.filter(|w| w.0 == l.uri) && let Some(n) = bridge::line_at(&lines, song.position()) { k.say(&lines[n].1, bx(40.0, 146.0, 700.0, 172.0), semi(16.0), t.text, Align::Center); }
        });
        k.arrive(1, || {
            if song.length > 0.0 {
                let at = match self.drag { Some((Hit::Seek, v)) => v as f64 * song.length, _ => song.position() };
                k.track(bx(40.0, 249.0, 700.0, 273.0), (at / song.length) as f32, Hit::Seek, color, song.can_seek);
                k.say(&clock(at), bx(40.0, 272.0, 120.0, 290.0), mono(12.0), t.ash, Align::Left);
                k.say(&clock(song.length), bx(620.0, 272.0, 700.0, 290.0), mono(12.0), t.ash, Align::Right);
            }
            k.button(322.0, 301.0, 40.0, "\u{E892}", Hit::Back, 15.0);
            k.button(418.0, 301.0, 40.0, "\u{E893}", Hit::Next, 15.0);
            self.play_button(k, bx(347.0, 278.0, 393.0, 324.0), song.playing);
        });
        self.volume(k, color);
    }
    /// The cover with the one before it, while they change. Pressed, it gives the page to the music and back.
    pub(super) fn cover_at(&self, k: &Kit, r: Rect, radius: f32, turn: f32) {
        let c = k.c;
        if self.cover.is_none() { c.round(r, radius, k.t.fold); c.glyph("\u{E8D6}", r, r.w * 0.2, k.t.raised); }
        if turn < 1.0 && let Some(b) = &self.before { c.image(b, r, radius, 1.0 - turn); }
        if let Some(i) = &self.cover { c.image(i, r, radius, turn); c.edge(r, radius, k.t.strong.a(0.1 * turn), 1.0); }
        if form().is_some() { k.hots.borrow_mut().push((r, Hit::Large)); }
    }
    pub(super) fn play_button(&self, k: &Kit, r: Rect, playing: bool) {
        let t = k.t;
        let over = k.press(r, Hit::Play, r.w / 2.0, None);
        k.c.round(r, r.w / 2.0, if over { t.accent.a(0.85) } else { t.accent });
        k.c.glyph(if playing { "\u{E769}" } else { "\u{E768}" }, r, r.w * 0.36 * t.give(over), t.on_accent);
    }
    /// A right click on the page.
    pub(super) fn choose_show(&self) {
        let (now, h) = (cfg().get("music_show").to_string(), self.me.0 as isize);
        let l = [("bars", "Bars"), ("wave", "Wave"), ("ring", "Ring around the cover"), ("off", "No visualizer")].map(|(id, name)| item(if now == id { sign::CHECK } else { "" }, name, move || { crate::config::change(|c| c.set("music_show", id)); win::post(HWND(h as _), super::super::LINK, 0, 0); }));
        menu::show(l.into(), win::pointer(), false);
    }
}
/// Radius of the round cover in the ring.
pub(super) const COVER: f32 = 84.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monkey;
    fn with<T>(h: HWND, f: impl FnOnce(&mut Pages) -> T) -> T { let v = win::find(h).unwrap(); let mut v = v.borrow_mut(); f(unsafe { &mut *(&mut *v as *mut dyn View as *mut Pages) }) }
    /// The bars move in their own piece of the page and nowhere else, whatever is chosen. Also draws them for a look.
    #[test]
    fn only_its_piece_moves() {
        monkey::apart("stage");
        for theme in ["dark", "light"] {
            let s = monkey::furnish(true, theme);
            sh(|s| {
                (s.song.title, s.song.artist, s.song.album, s.song.length, s.song.at, s.song.playing, s.song.color, s.song.seen) = ("Evening light".into(), "The Examples".into(), "Samples".into(), 204.0, 88.0, true, Some(0xE0803A), None);
                let p = crate::ui::wall::paint("hills", 300, 300, 5, crate::ui::wall::EXAMPLES[0]);
                s.cover = Some(Rc::new(Image::new(300, 300, p.data)));
            });
            let words = ["When the evening light is low", "I count the windows as we go", "And every street that I have known"];
            bridge::set_for_test(bridge::Link { on: true, shown: true, uri: "u".into(), liked: Some(true), words: Some(("u".into(), words.iter().enumerate().map(|(n, w)| (80.0 + n as f64 * 5.0, w.to_string())).collect())), ..Default::default() });
            let h = open(s).unwrap();
            with(h, |p| p.begin());
            for (form, large, side) in [("bars", false, 0), ("wave", false, 0), ("ring", false, 0), ("bars", false, 1), ("bars", true, 0), ("wave", true, 0), ("off", false, 0), ("off", true, 0)] {
                crate::config::set_for_test("music_show", form);
                with(h, |p| {
                    p.go(MUSIC);
                    (p.large, p.side_view) = (large, side);
                    let old = Instant::now() - std::time::Duration::from_secs(3);
                    (p.entered, p.turned) = (old, old);
                    p.verse();
                    p.lift.jump(0.0);
                    p.show.bars.clear();
                    p.paint();
                    let (bare, wide) = (p.surface.pixels(), p.surface.w);
                    let n = match p.stage() { Some((Form::Ring, _)) => RAYS / 2, Some((Form::Wave, _)) => 34, Some((_, r)) => (r.w / STEP) as usize, None => { assert_eq!(form, "off"); assert!(!p.dance(false) && p.hots.iter().all(|x| x.1 != Hit::Large)); return; } };
                    p.show.bars = (0..n).map(|i| { let x = i as f32 / n as f32; ((x * 9.0).sin() * 0.25 + (x * 31.0).sin() * 0.2 + 0.5) * (1.1 - x * 0.75) }).collect();
                    let r = p.pixels(p.stage().unwrap().1);
                    p.draw_show();
                    let now = p.surface.pixels();
                    let other: Vec<(i32, i32)> = (0..now.len() / 4).filter(|i| now[i * 4..i * 4 + 4] != bare[i * 4..i * 4 + 4]).map(|i| (i as i32 % wide, i as i32 / wide)).collect();
                    assert!(other.len() > 300, "{form}: nothing to see");
                    assert!(other.iter().all(|(x, y)| *x >= r.left && *x < r.right && *y >= r.top && *y < r.bottom), "{form} draws beside its place");
                    p.surface.save(&format!("show-{theme}-{form}{}{}.bmp", if large { "-large" } else { "" }, if side > 0 { "-words" } else { "" }));
                    // And away again
                    p.surface.piece(&p.ground, POINT::default(), POINT { x: r.left, y: r.top }, r.right - r.left, r.bottom - r.top);
                    assert!(p.surface.pixels() == bare, "{form} leaves something behind");
                    for (r, id) in &p.hots { assert!(r.x >= -0.1 && r.right() <= W + 0.1 && r.bottom() <= H + 0.1, "{form}: {id:?} {r:?}"); }
                });
            }
            crate::config::set_for_test("music_show", "bars");
            // The whole page and back, by the cover and by Esc
            with(h, |p| { p.large = false; p.paint(); p.act(Hit::Large); assert!(p.large); p.message(WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)); assert!(!p.large && p.open); });
            win::close(h);
        }
    }
    /// What one step of the bars costs, part by part. Worth something with `--release` only.
    #[test]
    #[ignore = "a measurement"]
    fn what_a_step_costs() {
        monkey::apart("stagecost");
        let s = monkey::furnish(true, "dark");
        let h = open(s).unwrap();
        crate::config::set_for_test("music_show", "bars");
        with(h, |p| { p.begin(); p.go(MUSIC); p.entered = Instant::now() - std::time::Duration::from_secs(3); p.paint(); });
        monkey::pump(300);
        with(h, |p| {
            let tone: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.3 + (i as f32 * 0.4).sin() * 0.1).collect();
            let time = |n: &str, f: &mut dyn FnMut()| { f(); let t = Instant::now(); for _ in 0..200 { f(); } println!("{n:18} {:.3} ms", t.elapsed().as_secs_f64() * 5.0); };
            let r = p.stage().unwrap().1;
            let px = p.pixels(r);
            time("notes", &mut || { p.show.step(Some(&tone), 62); });
            time("ground", &mut || p.surface.piece(&p.ground, POINT::default(), POINT { x: px.left, y: px.top }, px.right - px.left, px.bottom - px.top));
            time("bars", &mut || p.draw_show());
            time("to the window", &mut || p.surface.present(p.me, px));
            time("whole window", &mut || p.put());
            time("whole page", &mut || p.paint());
            time("nothing drawn", &mut || p.surface.touch(1.0, r, |_| {}));
        });
        win::close(h);
    }
    /// Three seconds as they really go by, once with the bars and once without. The time is that of all threads on the processor.
    #[test]
    #[ignore = "a measurement"]
    fn what_a_second_costs() {
        monkey::apart("stagesecond");
        let s = monkey::furnish(true, "dark");
        let used = || unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f64 / 1e4 };
        for form in ["off", "bars", "wave", "ring"] {
            let h = open(s).unwrap();
            crate::config::set_for_test("music_show", form);
            with(h, |p| { p.begin(); p.go(MUSIC); });
            for (what, long) in [("arriving", 1300u128), ("then", 3000)] {
                if what == "then" { with(h, |p| if form != "off" { p.ear = Some(Ear::new("nobody")); }); }
                let (t, c, mut frames, mut whole) = (Instant::now(), used(), 0, 0);
                while t.elapsed().as_millis() < long {
                    monkey::pump(0);
                    if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() { std::thread::sleep(std::time::Duration::from_millis(7)); }
                    if let Some(v) = win::find(h) { frames += v.borrow_mut().frame() as usize; }
                    whole += with(h, |p| p.moving()) as usize;
                }
                println!("{form} {what}: {:.1} % of a core, {frames} frames, {whole} whole ones", (used() - c) / long as f64 * 100.0);
            }
            win::close(h);
        }
    }
}
