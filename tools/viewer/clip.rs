//! Editing a clip: hide parts of the picture, cut the start and the end, leave out the sound. Always writes a copy.
use super::{blur::{ALL, Area, HOWS, How, Plan, hide}, paint::{B, Kit}, trim::{pulled, under}, *};
use std::sync::atomic::AtomicBool;

pub(super) const BARS: f32 = 90.0; // the line of time, and the tools below it
const TIME: f32 = 48.0;
/// Shortest clip and shortest time an area is there, in seconds
const LEAST: f64 = 0.1;

pub(super) enum Held { /** Edges, pointer and place at the start, moment of the last change */ Pull([i8; 4], (f32, f32), [f32; 4], f64), /** A new one from here */ New((f32, f32)) }
pub(super) struct Saving { /** Messages of an earlier one can still be on their way */ id: usize, stop: Arc<AtomicBool>, pub part: f32, on: std::thread::JoinHandle<()> }
/// The thread removes the unfinished file itself
impl Drop for Saving { fn drop(&mut self) { self.stop.store(true, SeqCst); } }
pub(super) struct Clip {
    pub plan: Plan, past: Vec<Plan>, pub sel: Option<usize>, held: Option<Held>, /** The picture as it is in the file */ raw: Option<Pixels>, seen: Option<Image>,
    /** Moment of the picture */ pub at: f64, /** Still on its way there */ jump: Option<f64>, /** A new picture is about to come */ waits: Option<Instant>, pub saving: Option<Saving>,
}
/// What the thread that writes the copy says
pub(super) enum Told { Part(f32), /** `false`: stopped */ Done(Result<bool, String>, PathBuf), /** It is written, but Windows blocked the folder */ Waits }

impl Clip {
    /// Before each change
    fn note(&mut self) { if self.past.last() != Some(&self.plan) { self.past.push(self.plan.clone()); } }
    fn changed(&self) -> bool { self.plan != Plan::new() }
    /// Before the program ends: gives the thread time to clean up
    pub fn end(self) { if let Some(s) = &self.saving { s.stop.store(true, SeqCst); let t = Instant::now(); while !s.on.is_finished() && t.elapsed().as_secs() < 3 { std::thread::sleep(std::time::Duration::from_millis(10)); } } }
    fn area(&mut self) -> Option<&mut Area> { self.plan.areas.get_mut(self.sel?) }
}
/// 0:03.4
fn moment(s: f64) -> String { let t = (s.max(0.0) * 10.0) as u64; let (s, t) = (t / 10, t % 10); if s >= 3600 { format!("{}:{:02}:{:02}.{t}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}.{t}", s / 60, s % 60) } }
fn ellipse(c: &Canvas, r: Rect, ink: Color, thick: f32) { let l: Vec<(f32, f32)> = (0..=64).map(|n| { let a = n as f32 / 64.0 * std::f32::consts::TAU; (r.x + r.w / 2.0 * (1.0 + a.cos()), r.y + r.h / 2.0 * (1.0 + a.sin())) }).collect(); c.path(&l, ink, thick); }

pub(super) fn question(h: HWND, closes: bool) {
    let Some(saves) = with(h, |v| v.clip.as_ref().map(|c| c.saving.is_some())).flatten() else { return };
    let yes = if saves { ask::sure(h, "Stop saving the copy?", "What is written of it so far is deleted. The original stays as it is.", "Stop") } else { ask::sure(h, "Discard the changes?", "They are not saved. The original stays as it is.", "Discard") };
    if yes { with(h, |v| v.clip_drop(closes)); }
}
impl Viewer {
    pub(super) fn clip_begin(&mut self) {
        let (Some(e), Some(_), None) = (&self.play, self.shape, &self.clip) else { return self.say("Only a video can be edited") };
        let (at, p) = (e.at(), self.path().to_path_buf());
        if self.full.is_some() { self.whole_screen(); }
        if self.slides { self.slides = false; win::stop(self.me, SLIDE); }
        win::stop(self.me, CLOCK);
        self.turn = self.now.fetch_add(1, SeqCst) + 1;
        self.play = None;
        match Player::open(&p, HWND::default(), self.me, MEDIA, self.turn) {
            Ok(e) => { e.loud(self.loud.0, self.loud.1); self.play = Some(e); }
            Err(e) => { crate::log(&format!("clip: {}", e.message())); self.show(self.at); return self.say("This clip cannot be edited"); }
        }
        self.clip = Some(Clip { plan: Plan::new(), past: vec![], sel: None, held: None, raw: None, seen: None, at, jump: Some(at), waits: None, saving: None });
        self.hover = None;
        self.set_stage();
        self.paint();
    }
    /// Back to the clip as it is
    fn clip_end(&mut self) { let at = self.clip.as_ref().map(|c| c.at); self.show(self.at); self.from = at; }
    /// `true`: there is something to lose, and the user is asked. `closes`: about the whole window
    pub(super) fn clip_asks(&mut self, closes: bool) -> bool {
        let asks = self.clip.as_ref().is_some_and(|c| c.changed() || c.saving.is_some());
        if asks { win::post(self.me, ASK, closes as usize, 0); }
        asks
    }
    fn clip_drop(&mut self, closes: bool) { if closes { self.sure = true; win::post(self.me, WM_CLOSE, 0, 0); } else if self.clip.is_some() { self.clip_end(); } }

    fn clip_rect(&self) -> Rect { let (r, (w, h)) = (self.inner(), self.shape.unwrap_or((16, 9))); let k = (r.w / w as f32).min(r.h / h as f32); let (w, h) = (w as f32 * k, h as f32 * k); rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h) }
    fn on_clip(&self, a: [f32; 4]) -> Rect { let l = self.clip_rect(); rect(l.x + l.w * a[0], l.y + l.h * a[1], l.w * (a[2] - a[0]), l.h * (a[3] - a[1])) }
    /// Takes the newest picture from the player
    fn clip_fetch(&mut self, again: bool) -> bool {
        let (Some((w, h)), r, s) = (self.shape, self.clip_rect(), self.scale) else { return false };
        let k = (r.w * s / w as f32).min(1.0);
        let size = (((w as f32 * k).round() as u32).max(2), ((h as f32 * k).round() as u32).max(2));
        let (Some(e), Some(c)) = (&self.play, &mut self.clip) else { return false };
        let Some((at, p)) = e.picture(size, again) else { return false };
        (c.at, c.raw, c.waits) = (at, Some(p), None);
        self.clip_cook();
        true
    }
    fn clip_cook(&mut self) { if let Some(c) = &mut self.clip && let Some(p) = &c.raw { let mut d = p.data.clone(); hide(&mut d, (p.w as usize, p.h as usize), &c.plan.areas, c.at, 0.0); c.seen = Some(Image::new(p.w, p.h, d)); } }
    fn clip_new(&mut self) { self.clip_cook(); self.paint(); }
    pub(super) fn clip_sized(&mut self) { if self.clip.as_ref().is_some_and(|c| c.raw.is_some()) { self.clip_fetch(true); } }
    fn clip_seek(&mut self, to: f64) {
        let (Some(e), Some(c)) = (&self.play, &mut self.clip) else { return };
        let to = to.clamp(0.0, (e.long() - 0.02).max(0.0));
        // One jump at a time, while dragging only the last one counts
        if e.seeks() { c.jump = Some(to); } else { c.jump = None; e.seek(to); }
        c.waits = Some(Instant::now());
        win::animate(self.me);
    }
    /// The player has something new
    pub(super) fn clip_heard(&mut self) {
        let Some(c) = &mut self.clip else { return };
        c.waits = Some(Instant::now());
        win::animate(self.me);
    }
    pub(super) fn clip_play(&mut self) {
        let (Some(e), Some(c)) = (&self.play, &self.clip) else { return };
        if c.saving.is_some() { return; }
        let (on, from, end) = (!e.plays(), c.plan.from, c.plan.to.min(e.long()));
        if on && (c.at < from - 0.05 || c.at > end - 0.05) { e.play(true); e.seek(from); } else { e.play(on); }
        self.awake();
        win::animate(self.me);
        self.paint();
    }
    /// `true`: there is more to come
    pub(super) fn clip_frame(&mut self) -> bool {
        let new = self.clip_fetch(false);
        let (Some(e), Some(c)) = (&self.play, &mut self.clip) else { return false };
        // Not before it knows the clip
        if self.shape.is_some() && !e.seeks() && let Some(t) = c.jump.take() { e.seek(t); c.waits = Some(Instant::now()); }
        let plays = e.plays();
        if plays && c.at >= c.plan.to { e.play(false); }
        let more = plays || c.jump.is_some() || c.waits.is_some_and(|t| t.elapsed().as_millis() < 1500);
        // An area that is held while the clip plays is drawn along
        if new && plays && matches!(c.held, Some(Held::Pull(..))) && self.clip.as_mut().and_then(|c| c.area()).is_some_and(|a| a.follows) { self.clip_pull(self.was); } else if new { self.paint(); }
        more
    }

    /// Moves or stretches the area that is held
    fn clip_pull(&mut self, at: (f32, f32)) {
        let l = self.clip_rect();
        let Some(c) = &mut self.clip else { return };
        let t = c.at;
        let part = |p: (f32, f32)| (((p.0 - l.x) / l.w.max(1.0)).clamp(0.0, 1.0), ((p.1 - l.y) / l.h.max(1.0)).clamp(0.0, 1.0));
        match c.held {
            Some(Held::New(from)) => {
                if (at.0 - from.0).abs().max((at.1 - from.1).abs()) < 5.0 { return; }
                let (a, b) = (part(from), part(at));
                let side = |a: f32, b: f32| { let l = a.min(b).min(1.0 - trim::LEAST); (l, a.max(b).max(l + trim::LEAST).min(1.0)) };
                let (x, y) = (side(a.0, b.0), side(a.1, b.1));
                let r = [x.0, y.0, x.1, y.1];
                c.note();
                // Looks like the last one
                let like = c.sel.or(c.plan.areas.len().checked_sub(1)).map(|n| c.plan.areas[n].clone()).unwrap_or(Area::new(ALL));
                c.plan.areas.push(Area { how: like.how, strong: like.strong, round: like.round, ..Area::new(r) });
                c.sel = Some(c.plan.areas.len() - 1);
                c.held = Some(Held::Pull([(b.0 < a.0) as i8, (b.1 < a.1) as i8, (b.0 >= a.0) as i8, (b.1 >= a.1) as i8], at, r, t));
                if c.plan.areas.len() == 1 && like.how != How::Black { self.say("For names and passwords choose Black. A blur can sometimes be undone"); }
            }
            Some(Held::Pull(how, from, was, since)) => {
                let r = pulled(was, how, ((at.0 - from.0) / l.w.max(1.0), (at.1 - from.1) / l.h.max(1.0)), 0.0, 1.0);
                if let Some(a) = c.area() { a.place(since, t, r); }
                c.held = Some(Held::Pull(how, from, was, t));
            }
            None => return,
        }
        self.clip_new();
    }
    /// The area under the pointer and the edges it would pull. One that covers everything is only chosen with a click.
    fn clip_under(&self, at: (f32, f32)) -> Option<(usize, [i8; 4])> {
        let c = self.clip.as_ref()?;
        let first = c.sel.into_iter().chain((0..c.plan.areas.len()).rev());
        first.filter(|n| c.plan.areas[*n].seen(c.at, 0.0)).map(|n| (n, c.plan.areas[n].at(c.at))).find_map(|(n, r)| if r == ALL { None } else { Some((n, under(self.on_clip(r), at)?)) })
    }
    /// `true`: handled
    pub(super) fn clip_point(&mut self, m: u32, at: (f32, f32)) -> bool {
        let (found, l) = (self.clip_under(at), self.clip_rect());
        let Some(c) = &mut self.clip else { return false };
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if at.1 < paint::TOP { return false; }
                if c.saving.is_some() || at.1 > self.h - BARS { return true; }
                c.held = match found {
                    Some((n, how)) => { c.note(); c.sel = Some(n); Some(Held::Pull(how, at, c.plan.areas[n].at(c.at), c.at)) }
                    None if l.has(at) => Some(Held::New(at)),
                    None => { c.sel = None; None }
                };
                self.was = at;
                unsafe { SetCapture(self.me); }
                self.paint();
            }
            WM_MOUSEMOVE => { if c.held.is_none() { return false; } self.was = at; self.clip_pull(at); }
            WM_LBUTTONUP => {
                let Some(h) = c.held.take() else { return false };
                unsafe { let _ = ReleaseCapture(); }
                if let Held::New(_) = h { c.sel = (0..c.plan.areas.len()).rev().find(|n| Some(*n) != c.sel && c.plan.areas[*n].seen(c.at, 0.0) && c.plan.areas[*n].at(c.at) == ALL); }
                self.paint();
            }
            _ => return false,
        }
        true
    }
    pub(super) fn clip_cursor(&self, at: (f32, f32)) -> PCWSTR { match self.clip_under(at) { Some((_, e)) => trim::arrows(e), None if self.clip_rect().has(at) => IDC_CROSS, None => IDC_ARROW } }

    fn long(&self) -> f64 { self.play.as_ref().map_or(0.0, |e| e.long()) }
    /// `p`: place on the line of time, 0 to 1. The ends are easy to hit.
    pub(super) fn clip_line(&mut self, d: Drag, p: f32) { let long = self.long(); self.clip_time(d, if p < 0.006 { 0.0 } else if p > 0.994 { long } else { p as f64 * long }); }
    fn clip_time(&mut self, d: Drag, t: f64) {
        let long = self.long();
        let Some(c) = &mut self.clip else { return };
        let until = |t: f64| if t >= long { f64::INFINITY } else { t };
        match d {
            Drag::Start => c.plan.from = t.min(c.plan.to.min(long) - LEAST).max(0.0),
            Drag::End => c.plan.to = until(t.max(c.plan.from + LEAST)),
            Drag::From => if let Some(a) = c.area() { a.from = t.min(a.to.min(long) - LEAST).max(0.0); },
            Drag::To => if let Some(a) = c.area() { a.to = until(t.max(a.from + LEAST)); },
            _ => {}
        }
        self.clip_seek(t);
        self.clip_new();
    }
    pub(super) fn clip_strong(&mut self, p: f32) { if let Some(a) = self.clip.as_mut().and_then(|c| c.area()) { a.strong = p; self.clip_new(); } }
    /// `false`: this does nothing here
    pub(super) fn clip_grab(&mut self, h: Hit) -> Option<Drag> {
        let c = self.clip.as_mut()?;
        if c.saving.is_some() { return None; }
        if let Hit::Lane(n) = h { c.sel = Some(n); return Some(Drag::Seek); }
        let d = match h { Hit::Seek => return Some(Drag::Seek), Hit::Start => Drag::Start, Hit::End => Drag::End, Hit::From => Drag::From, Hit::To => Drag::To, Hit::Strong => Drag::Strong, _ => return None };
        c.note();
        Some(d)
    }

    pub(super) fn clip_act(&mut self, h: Hit) {
        let Some(c) = &mut self.clip else { return };
        if c.saving.is_some() { if h == Hit::Cancel { c.saving = None; self.say("Stopped"); } return; }
        let t = c.at;
        match h {
            Hit::Cancel => { if !self.clip_asks(false) { self.clip_end(); } return; }
            Hit::Save => return self.clip_save(),
            Hit::Undo => { while let Some(p) = c.past.pop() { if p != c.plan { c.plan = p; break; } } c.sel = c.sel.filter(|n| *n < c.plan.areas.len()); self.louder(self.loud.0, self.loud.1); }
            Hit::All => { c.note(); c.plan.areas.push(Area::new(ALL)); c.sel = Some(c.plan.areas.len() - 1); }
            Hit::Mute => { c.note(); c.plan.mute ^= true; let m = c.plan.mute; self.louder(self.loud.0, self.loud.1); self.say(if m { "The copy has no sound" } else { "The copy has sound" }); }
            Hit::Gone => if let Some(n) = c.sel.take() { c.note(); c.plan.areas.remove(n); },
            _ => {
                c.note();
                let Some(a) = c.area() else { return };
                match h {
                    Hit::How(n) => a.how = HOWS[n].0,
                    Hit::Round => a.round ^= true,
                    Hit::Follow => { a.follow(!a.follows, t); if a.follows { self.say("Move it at another moment, or hold it while the clip plays"); } }
                    _ => {}
                }
            }
        }
        self.clip_new();
    }
    /// The next area, at a moment when it is there
    fn clip_next(&mut self) {
        let Some(c) = &mut self.clip else { return };
        let n = c.plan.areas.len();
        if n == 0 { return; }
        let to = c.sel.map_or(0, |s| (s + 1) % n);
        c.sel = Some(to);
        let (a, t) = (&c.plan.areas[to], c.at);
        if a.seen(t, 0.0) { self.paint(); } else { let t = a.from; self.clip_seek(t); }
    }
    /// The start or the end of the clip, or of the chosen area, is now
    fn clip_now(&mut self, d: Drag) { let Some(c) = &mut self.clip else { return }; c.note(); let t = c.at; self.clip_time(d, t); }
    pub(super) fn clip_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, saving, sel) = (win::held(VK_CONTROL), self.clip.as_ref().is_some_and(|c| c.saving.is_some()), self.clip.as_ref().and_then(|c| c.sel));
        match k {
            VK_W if ctrl => win::post(self.me, WM_CLOSE, 0, 0),
            VK_ESCAPE if saving => self.clip_act(Hit::Cancel),
            _ if saving => return false,
            VK_ESCAPE if sel.is_some() => { if let Some(c) = &mut self.clip { c.sel = None; } self.paint(); }
            VK_ESCAPE => self.clip_act(Hit::Cancel),
            VK_S if ctrl => self.clip_save(), VK_RETURN => self.clip_save(), VK_Z if ctrl => self.clip_act(Hit::Undo),
            VK_LEFT if ctrl => self.clip_seek(self.clip.as_ref().map_or(0.0, |c| c.at) - 5.0), VK_RIGHT if ctrl => self.clip_seek(self.clip.as_ref().map_or(0.0, |c| c.at) + 5.0),
            _ if ctrl => return false,
            VK_LEFT | VK_RIGHT => { if let (Some(e), Some(c)) = (&self.play, &mut self.clip) { e.play(false); e.step(k == VK_RIGHT); c.waits = Some(Instant::now()); } win::animate(self.me); }
            VK_HOME => self.clip_seek(self.clip.as_ref().map_or(0.0, |c| c.plan.from)), VK_END => { let to = self.clip.as_ref().map_or(0.0, |c| c.plan.to); self.clip_seek(to); }
            VK_SPACE => self.clip_play(), VK_DELETE | VK_BACK => self.clip_act(Hit::Gone), VK_TAB => self.clip_next(),
            VK_UP => self.louder(self.loud.0 + 0.05, false), VK_DOWN => self.louder(self.loud.0 - 0.05, false),
            VK_I => self.clip_now(if sel.is_some() { Drag::From } else { Drag::Start }), VK_O => self.clip_now(if sel.is_some() { Drag::To } else { Drag::End }),
            VK_APPS => self.clip_menu(),
            _ => return false,
        }
        true
    }
    pub(super) fn clip_menu(&mut self) {
        if let Some((n, _)) = self.clip_under(self.was) && let Some(c) = &mut self.clip { c.sel = Some(n); self.paint(); }
        let Some(c) = &self.clip else { return };
        if c.saving.is_some() { return; }
        let me = self.me.0 as isize;
        let act = |on: bool, t: &str, h: Hit| item(if on { "\u{E73E}" } else { "" }, t, move || { with(HWND(me as _), |v| v.clip_act(h)); });
        let now = |t: &str, d: Drag| item("", t, move || { with(HWND(me as _), |v| v.clip_now(d)); });
        let mut l = vec![];
        if let Some(a) = c.sel.map(|n| &c.plan.areas[n]) {
            l.extend(HOWS.iter().enumerate().map(|(n, h)| act(a.how == h.0, h.1, Hit::How(n))));
            l.extend([line(), act(a.round, "Round", Hit::Round), act(a.follows, "Follow", Hit::Follow), line(), now("Starts here", Drag::From), now("Ends here", Drag::To), line(), act(false, "Remove", Hit::Gone)]);
        } else { l.extend([act(false, "Hide the whole picture", Hit::All), line(), now("Clip starts here", Drag::Start), now("Clip ends here", Drag::End), act(c.plan.mute, "Without sound", Hit::Mute)]); }
        l.extend([line(), act(false, "Undo", Hit::Undo), act(false, "Save a copy", Hit::Save)]);
        menu::show(l, win::pointer(), true);
    }

    fn clip_save(&mut self) {
        let p = self.path().to_path_buf();
        let Some(c) = &mut self.clip else { return };
        if c.saving.is_some() { return; }
        if !c.changed() { return self.say("Nothing is changed yet"); }
        if let Some(e) = &self.play { e.play(false); }
        let to = ops::free(&p.with_file_name(format!("{} edited.mp4", p.file_stem().unwrap_or_default().to_string_lossy())));
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let (me, id, plan, stop) = (self.me.0 as isize, MADE.fetch_add(1, SeqCst), c.plan.clone(), Arc::new(AtomicBool::new(false)));
        let ends = stop.clone();
        let on = std::thread::spawn(move || {
            let tell = |t: Told| win::post(HWND(me as _), SAVED, Box::into_raw(Box::new(t)) as usize, id as isize);
            let last = std::cell::Cell::new(-1);
            let mut whole = true;
            let r = waiting::put(&to, |to| save::save(&p, to, &plan, &|part| { let n = (part * 200.0) as i32; if n != last.replace(n) { tell(Told::Part(part)); } !ends.load(SeqCst) }).and_then(|w| { whole = w; if w { Ok(()) } else { Err(String::new()) } }));
            tell(match r { Ok(Some(to)) => Told::Done(Ok(true), to), Ok(None) => Told::Waits, Err(_) if !whole => Told::Done(Ok(false), to), Err(e) => Told::Done(Err(e), to) });
        });
        c.saving = Some(Saving { id, stop, part: 0.0, on });
        self.awake();
        self.paint();
    }
    pub(super) fn clip_told(&mut self, t: Told, id: usize) {
        let Some(s) = self.clip.as_mut().and_then(|c| c.saving.as_mut()).filter(|s| s.id == id) else { return };
        match t {
            Told::Part(p) => { s.part = p; self.paint(); }
            Told::Done(Ok(true), to) => { let n = self.at + 1; self.list.insert(n.min(self.list.len()), to); self.show(n); self.say("Saved as a copy. The original is as it was"); }
            t => {
                if let Some(c) = &mut self.clip { c.saving = None; }
                self.awake();
                match t { Told::Waits => self.say_blocked(), Told::Done(Err(e), _) => self.say(&format!("Not saved: {e}")), _ => self.paint() }
            }
        }
    }

    pub(super) fn paint_clip(&self, k: &Kit) {
        let (Some(c), l) = (&self.clip, self.clip_rect()) else { return };
        let Some(i) = &c.seen else { return };
        k.c.image(i, l, 0.0, 1.0);
        let (white, plays) = (Color(0xFFFFFF, 1.0), self.play.as_ref().is_some_and(|e| e.plays()));
        for (n, a) in c.plan.areas.iter().enumerate().filter(|a| a.1.seen(c.at, 0.0) && c.saving.is_none()) {
            let (r, on) = (self.on_clip(a.at(c.at)), c.sel == Some(n));
            // A dark line below the white one is seen on every picture
            for (ink, thick) in [(Color(0, if on { 0.5 } else { 0.25 }), 3.0), (white.a(if on { 1.0 } else { 0.45 }), if on { 1.4 } else { 1.0 })] { if a.round { ellipse(k.c, r, ink, thick); } else { k.c.edge(r, 0.0, ink, thick); } }
            if !on || plays { continue; }
            for (x, y) in [(r.x, r.y), (r.right(), r.y), (r.x, r.bottom()), (r.right(), r.bottom())] { let q = rect(x - 4.5, y - 4.5, 9.0, 9.0); k.c.round(q.inset(-1.0), 5.5, Color(0, 0.5)); k.c.round(q, 4.5, white); }
        }
    }
    pub(super) fn paint_clip_bar(&self, k: &Kit, r: Rect) {
        let (Some(c), Some(e), long) = (&self.clip, &self.play, self.long().max(0.001)) else { return };
        let (g, t, y) = (k.c, k.t, r.y + (TIME - B) / 2.0);
        // Time
        k.button(if e.plays() { sign::PAUSE } else { sign::PLAY }, r.x + 8.0, y, 14.0, false, Hit::Play);
        k.button(crate::shell::sound_sign(Some((1.0, c.plan.mute))), r.right() - 8.0 - B, y, 13.5, false, Hit::Mute);
        let f = text(12.0);
        let w = width(&moment(long).replace(|c: char| c.is_ascii_digit(), "0"), f) + 4.0;
        g.text(&moment(c.at), rect(r.x + 44.0, r.y, w, TIME), f, t.text, Align::Right);
        let kept = c.plan.to.min(long) - c.plan.from;
        g.text(&moment(kept), rect(r.right() - 50.0 - w, r.y, w, TIME), f, t.ash, Align::Left);
        let l = rect(r.x + 44.0 + w + 20.0, r.y, r.w - 114.0 - 2.0 * w - 20.0, TIME);
        let x = |t: f64| l.x + l.w * (t / long).clamp(0.0, 1.0) as f32;
        let (a, b) = (x(c.plan.from), x(c.plan.to));
        g.round(rect(l.x, l.y + 12.0, l.w, 6.0), 3.0, t.faint);
        g.round(rect(a, l.y + 12.0, (b - a).max(2.0), 6.0), 3.0, t.ring);
        k.hot(l, Hit::Seek);
        for (n, a) in c.plan.areas.iter().enumerate() {
            let q = rect(x(a.from), l.y + 30.0, (x(a.to) - x(a.from)).max(4.0), 6.0);
            if c.sel != Some(n) { g.round(q, 3.0, t.accent.a(if k.over(Hit::Lane(n)) { 0.7 } else { 0.35 })); k.hot(rect(q.x, l.y + 26.0, q.w, 16.0), Hit::Lane(n)); }
        }
        if let Some(s) = c.sel.map(|n| &c.plan.areas[n]) {
            let (a, b) = (x(s.from), x(s.to));
            g.round(rect(a, l.y + 30.0, (b - a).max(4.0), 6.0), 3.0, t.accent);
            if s.follows { for m in &s.keys { let q = x(m.0); g.round(rect(q - 2.5, l.y + 30.5, 5.0, 5.0), 2.5, t.on_accent); } }
            for (x, h) in [(a - 3.0, Hit::From), (b + 3.0, Hit::To)] { let q = rect(x - 2.5, l.y + 26.0, 5.0, 14.0); g.round(if k.over(h) { q.inset(-1.0) } else { q }, 2.5, t.accent); k.hot(rect(x - 8.0, l.y + 24.0, 16.0, 20.0), h); }
        }
        for (x, h) in [(a - 3.0, Hit::Start), (b + 3.0, Hit::End)] { let q = rect(x - 2.5, l.y + 6.0, 5.0, 18.0); g.round(if k.over(h) { q.inset(-1.0) } else { q }, 2.5, t.strong); k.hot(rect(x - 8.0, l.y + 3.0, 16.0, 22.0), h); }
        let now = x(c.at);
        g.fill(rect(now - 1.0, l.y + 2.0, 2.0, TIME - 6.0), t.strong);
        g.round(rect(now - 4.0, l.y, 8.0, 8.0), 4.0, t.strong);
        // Tools
        let (y, mut l, mut e) = (r.y + TIME + 6.0, r.x + 10.0, r.right() - 10.0);
        let chip = |s: &str| width(s, medium(12.0)) + 20.0;
        if let Some(s) = &c.saving {
            e -= chip("Stop"); k.chip("Stop", e, y, false, Hit::Cancel);
            let said = format!("Saving a copy, {:.0} %", s.part * 100.0);
            let w = width("Saving a copy, 100 %", medium(12.0)) + 14.0;
            g.text(&said, rect(l + 2.0, y, w, 28.0), medium(12.0), t.text, Align::Left);
            let q = rect(l + w, y + 12.0, (e - 16.0 - l - w).max(1.0), 4.0);
            g.round(q, 2.0, t.faint);
            return g.round(rect(q.x, q.y, (q.w * s.part).max(4.0).min(q.w), 4.0), 2.0, t.ring);
        }
        for (s, on, h) in [("Save a copy", true, Hit::Save), ("Cancel", false, Hit::Cancel)] { e -= chip(s); k.chip(s, e, y, on, h); e -= 4.0; }
        if !c.past.is_empty() { e -= B; k.button("\u{E7A7}", e, y - 1.0, 13.0, false, Hit::Undo); }
        e -= 10.0;
        let Some(a) = c.sel.map(|n| &c.plan.areas[n]) else {
            if l + chip("Whole picture") < e { l = k.chip("Whole picture", l, y, false, Hit::All) + 8.0; }
            return g.text(if c.plan.areas.is_empty() { "Drag over what you want to hide" } else { "Click an area to change it" }, rect(l, y, (e - l).max(1.0), 28.0), text(12.0), t.ash, Align::Left);
        };
        // What has no room is in the menu of the right button
        for (n, h) in HOWS.iter().enumerate() { if l + chip(h.1) < e { l = k.chip(h.1, l, y, a.how == h.0, Hit::How(n)); } }
        if l + B < e { e -= B; k.button(sign::BIN, e, y - 1.0, 12.5, false, Hit::Gone); }
        l += 8.0;
        if a.how != How::Black && l + 96.0 < e { k.slider(rect(l + 4.0, y + 4.0, 80.0, 20.0), a.strong, Hit::Strong); l += 96.0; }
        for (s, on, h) in [("Round", a.round, Hit::Round), ("Follow", a.follows, Hit::Follow)] { if l + chip(s) < e { l = k.chip(s, l, y, on, h); } }
        let said = "Not safe for passwords. Use Black";
        if a.how != How::Black && l + 10.0 + width(said, text(12.0)) < e { g.text(said, rect(l + 6.0, y, e - l - 6.0, 28.0), text(12.0), t.ash, Align::Left); }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::{save::tests as film, tests::until}, *};
    use crate::monkey::pump;
    #[test]
    fn moments() { assert_eq!([0.0, 3.46, 65.0, 3725.99, -1.0].map(moment), ["0:00.0", "0:03.4", "1:05.0", "1:02:05.9", "0:00.0"]); }
    #[test]
    fn hides_and_saves_like_a_person() {
        crate::monkey::apart("viewerclip");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-viewerclip-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        film::film(&d.join("game.mp4"), (640, 360), 3, 1);
        let (h, v) = window(&d.join("game.mp4"), 1.0).unwrap();
        v.borrow_mut().louder(0.0, true);
        until("its size", || v.borrow().shape.is_some());
        let frame = || { pump(5); v.borrow_mut().frame(); };
        let wait = |what: &str, f: &dyn Fn(&Viewer) -> bool| { let t = Instant::now(); while !f(&v.borrow()) { assert!(t.elapsed().as_secs() < 10, "never: {what}"); frame(); } };
        let click = |h: Hit| { let r = { let mut v = v.borrow_mut(); v.paint(); v.hots.iter().rev().find(|x| x.1 == h).unwrap_or_else(|| panic!("no {h:?}")).0 }; let at = (r.x + r.w / 2.0, r.y + r.h / 2.0); for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] { v.borrow_mut().point(m, at, false); } };
        let drag = |a: (f32, f32), b: (f32, f32)| { let l = v.borrow().clip_rect(); let p = |q: (f32, f32)| (l.x + l.w * q.0, l.y + l.h * q.1); let mut v = v.borrow_mut(); v.point(WM_LBUTTONDOWN, p(a), false); for n in 1..=8 { let k = n as f32 / 8.0; let (a, b) = (p(a), p(b)); v.point(WM_MOUSEMOVE, (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k), false); } v.point(WM_LBUTTONUP, p(b), false); };
        let clip = |f: &dyn Fn(&Clip)| f(v.borrow().clip.as_ref().unwrap());
        click(Hit::Edit);
        wait("the first picture", &|v| v.clip.as_ref().is_some_and(|c| c.seen.is_some() && c.jump.is_none() && c.waits.is_none()));
        assert!(!win::visible(v.borrow().stage) && v.borrow().hots.iter().all(|h| !matches!(h.1, Hit::Left | Hit::Right | Hit::Thumb(_))));
        let shot = |n: &str| { let mut v = v.borrow_mut(); v.toast = None; v.paint(); v.surface.save(n); };
        shot("clip-empty.bmp");
        drag((0.2, 0.2), (0.5, 0.6));
        let near = |a: [f32; 4], b: [f32; 4]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02), "{a:?} {b:?}");
        clip(&|c| { assert_eq!((c.sel, c.plan.areas.len()), (Some(0), 1)); near(c.plan.areas[0].at(0.0), [0.2, 0.2, 0.5, 0.6]); let (i, raw) = (c.seen.as_ref().unwrap(), c.raw.as_ref().unwrap()); let at = ((i.h * 2 / 5 * i.w + i.w * 7 / 20) * 4) as usize; assert!(i.data[at..at + 160] != raw.data[at..at + 160], "it is seen at once, {} {:?} {:?} {:?}", c.at, c.jump, &raw.data[at..at + 40], &i.data[at..at + 40]); });
        shot("clip-area.bmp");
        drag((0.35, 0.4), (0.55, 0.4));
        clip(&|c| near(c.plan.areas[0].at(0.0), [0.4, 0.2, 0.7, 0.6]));
        drag((0.7, 0.6), (0.8, 0.7));
        clip(&|c| near(c.plan.areas[0].at(0.0), [0.4, 0.2, 0.8, 0.7]));
        click(Hit::How(1)); click(Hit::Round);
        clip(&|c| assert!(c.plan.areas[0].how == How::Pixels && c.plan.areas[0].round));
        click(Hit::Follow);
        v.borrow_mut().clip_seek(2.0);
        wait("a jump", &|v| v.clip.as_ref().unwrap().at > 1.9);
        drag((0.6, 0.45), (0.3, 0.45));
        shot("clip-follow.bmp");
        clip(&|c| { let a = &c.plan.areas[0]; assert_eq!(a.keys.len(), 2); near(a.at(0.0), [0.4, 0.2, 0.8, 0.7]); near(a.at(1.0), [0.25, 0.2, 0.65, 0.7]); near(a.at(2.5), [0.1, 0.2, 0.5, 0.7]); });
        v.borrow_mut().clip_now(Drag::From);
        clip(&|c| assert!(c.plan.areas[0].from > 1.9));
        v.borrow_mut().key(VK_Z); // without Ctrl nothing
        click(Hit::Undo);
        clip(&|c| assert_eq!(c.plan.areas[0].from, 0.0));
        // The ends of the clip
        { let mut v = v.borrow_mut(); v.clip.as_mut().unwrap().sel = None; v.paint(); let (a, l) = (v.hots.iter().find(|h| h.1 == Hit::Start).unwrap().0, v.hots.iter().find(|h| h.1 == Hit::Seek).unwrap().0); let y = a.y + 8.0; v.point(WM_LBUTTONDOWN, (a.x + 5.0, y), false); v.point(WM_MOUSEMOVE, (l.x + l.w / 3.0, y), false); v.point(WM_LBUTTONUP, (l.x + l.w / 3.0, y), false); }
        clip(&|c| assert!((c.plan.from - 1.0).abs() < 0.02, "{}", c.plan.from));
        // Plays from there, and moves on
        wait("the new start", &|v| (v.clip.as_ref().unwrap().at - 1.0).abs() < 0.05);
        v.borrow_mut().clip_play();
        wait("a playing clip", &|v| v.clip.as_ref().unwrap().at > 1.4);
        assert!(v.borrow().play.as_ref().unwrap().plays());
        // Drawn along while it plays
        { let mut v = v.borrow_mut(); v.clip.as_mut().unwrap().sel = Some(0); let r = v.on_clip({ let c = v.clip.as_ref().unwrap(); c.plan.areas[0].at(c.at) }); v.point(WM_LBUTTONDOWN, (r.x + r.w / 2.0, r.y + r.h / 2.0), false); }
        let (from, at) = (v.borrow().clip.as_ref().unwrap().at, v.borrow().was);
        for n in 0..60 { frame(); if n % 6 == 0 { v.borrow_mut().point(WM_MOUSEMOVE, (at.0 + n as f32, at.1), false); } }
        let end = v.borrow().clip.as_ref().unwrap().at;
        v.borrow_mut().point(WM_LBUTTONUP, at, false);
        clip(&|c| { let a = &c.plan.areas[0]; let l: Vec<f32> = a.keys.iter().filter(|k| k.0 >= from && k.0 <= end).map(|k| k.1[0]).collect(); assert!(l.len() > 5 && l.windows(2).all(|w| w[1] >= w[0] - 0.001) && a.keys.windows(2).all(|w| w[0].0 < w[1].0), "{:?}", a.keys); });
        // Everything with Black on top, and no room for the tools
        v.borrow_mut().clip_key(VK_ESCAPE);
        click(Hit::All); click(Hit::How(2)); click(Hit::Mute);
        v.borrow_mut().clip_play();
        for (n, (w, hh)) in [(520, 340), (700, 500), (1500, 950)].into_iter().enumerate() {
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            pump(60);
            for sel in [Some(0), None, Some(1)] {
                let mut v = v.borrow_mut();
                v.clip.as_mut().unwrap().sel = sel;
                assert_eq!(crate::monkey::smudges(|| v.paint()), Vec::<String>::new(), "{w} {sel:?}");
                if sel == Some(0) { v.surface.save(&format!("clip-size{n}.bmp")); }
                assert!(v.hots.iter().any(|h| h.1 == Hit::Save) && v.hots.iter().all(|h| h.0.x >= -0.1 && h.0.right() <= v.w + 0.1), "{w}");
                let l: Vec<(Rect, Hit)> = v.hots.iter().filter(|h| !matches!(h.1, Hit::Seek | Hit::Start | Hit::End | Hit::From | Hit::To | Hit::Lane(_))).copied().collect();
                assert_eq!(crate::monkey::collisions(&l, |_, _| false), Vec::<String>::new(), "{w} {sel:?}");
            }
        }
        // Closing and leaving ask first
        v.borrow_mut().message(WM_CLOSE, WPARAM(0), LPARAM(0));
        question(h, true);
        click(Hit::Cancel);
        question(h, false);
        assert!(ask::asked() == ["Discard the changes?"; 2] && v.borrow().clip.as_ref().is_some_and(|c| c.plan.mute) && unsafe { IsWindow(Some(h)) }.as_bool());
        // Stopped, and nothing is left of it
        click(Hit::Save); click(Hit::Cancel);
        assert!(v.borrow().clip.as_ref().is_some_and(|c| c.saving.is_none()));
        click(Hit::Save);
        assert!(v.borrow().clip.as_ref().unwrap().saving.is_some());
        v.borrow_mut().message(WM_CLOSE, WPARAM(0), LPARAM(0));
        question(h, true);
        assert_eq!(ask::asked(), ["Stop saving the copy?"], "and it goes on after Cancel");
        shot("clip-saving.bmp");
        until("the copy", || v.borrow().path().file_name().is_some_and(|n| n == "game edited.mp4"));
        assert!(v.borrow().clip.is_none() && v.borrow().list.len() == 2);
        until("no unfinished file", || std::fs::read_dir(&d).unwrap().count() == 2);
        win::close(h);
        let (l, sounds, (w, hh)) = film::seen(&d.join("game edited.mp4"));
        assert!((59..=61).contains(&l.len()) && sounds.is_empty(), "{} {sounds:?}", l.len());
        assert!(l.iter().all(|p| film::range(&p.1, w, hh, ALL).1 < 40), "all black");
        // Closed in the middle of writing: nothing unfinished stays
        let (h, v) = window(&d.join("game.mp4"), 1.0).unwrap();
        until("its size", || v.borrow().shape.is_some());
        { let mut v = v.borrow_mut(); v.clip_begin(); v.clip_act(Hit::All); v.clip_act(Hit::Save); v.message(WM_CLOSE, WPARAM(0), LPARAM(0)); }
        ask::answer(Some(0));
        question(h, true);
        until("closed", || !unsafe { IsWindow(Some(h)) }.as_bool());
        until("no unfinished file", || std::fs::read_dir(&d).unwrap().flatten().all(|f| f.path().extension().is_some_and(|e| e == "mp4")));
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The clip in AB_CLIP with a black and a blurred part, or a picture of the readme without it
    #[test]
    #[ignore = "only draws, for a look and for the readme"]
    fn look() {
        crate::monkey::apart("viewercliplook");
        crate::monkey::furnish(true, "dark");
        let d = std::env::temp_dir().join(format!("hyper-viewercliplook-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let own = std::env::var_os("AB_CLIP").map(|p| PathBuf::from(p.to_string_lossy().replace('/', "\\")));
        let p = own.clone().unwrap_or_else(|| { film::film(&d.join("Last round.mp4"), (1280, 720), 24, 1); d.join("Last round.mp4") });
        let (h, v) = window(&p, 1.0).unwrap();
        v.borrow_mut().louder(0.0, true);
        until("its size", || v.borrow().shape.is_some());
        v.borrow_mut().clip_begin();
        until("the first picture", || { v.borrow_mut().frame(); v.borrow().clip.as_ref().unwrap().seen.is_some() });
        v.borrow_mut().clip_seek(if own.is_some() { 1.5 } else { 9.0 });
        until("a jump", || { v.borrow_mut().frame(); v.borrow().clip.as_ref().unwrap().at > 1.4 });
        {
            let mut v = v.borrow_mut();
            let c = v.clip.as_mut().unwrap();
            if own.is_some() { c.plan.areas = vec![Area { how: How::Black, ..Area::new([0.0, 0.0, 0.5, 0.25]) }, Area::new([0.5, 0.5, 1.0, 1.0])]; } else {
                let raw = c.raw.as_mut().unwrap();
                let w = crate::ui::wall::paint("planet", 1280, 720, 38, crate::ui::wall::Inks { light: 0xFFB27A, white: false });
                *raw = picture::smaller((w.w, w.h, &w.data), raw.w, raw.h).unwrap();
                c.plan = Plan { areas: vec![Area { how: How::Pixels, from: 14.0, to: 21.0, ..Area::new([0.05, 0.05, 0.2, 0.2]) }, Area { round: true, strong: 0.6, from: 4.0, to: 18.0, follows: true, keys: vec![(4.0, [0.3, 0.2, 0.5, 0.6]), (9.0, [0.34, 0.16, 0.66, 0.74]), (13.0, [0.4, 0.2, 0.6, 0.6])], ..Area::new(ALL) }], from: 2.0, to: 22.0, mute: false };
                c.sel = Some(1);
                c.note();
            }
            v.clip_cook();
            v.hover = None;
            v.toast = None;
            v.paint();
            v.surface.save("readme-clip.bmp");
        }
        win::close(h);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "measures, needs a clip in AB_CLIP"]
    fn how_heavy() {
        let Some(p) = std::env::var_os("AB_CLIP").map(PathBuf::from) else { return };
        crate::monkey::apart("viewerheavy");
        crate::monkey::furnish(true, "dark");
        let used = || unsafe { let mut t = [FILETIME::default(); 4]; let [a, b, c, d] = &mut t; windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), a, b, c, d).unwrap(); [t[2], t[3]].iter().map(|t| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7).sum::<f64>() };
        let (h, v) = window(&PathBuf::from(p.to_string_lossy().replace('/', "\\")), 1.0).unwrap();
        v.borrow_mut().louder(0.0, true);
        until("its size", || v.borrow().shape.is_some());
        for (w, hh) in [(960, 640), (1920, 1040)] {
            if std::env::var_os("AB_SAVE").is_some() { break; }
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            v.borrow_mut().clip_begin();
            until("the first picture", || { v.borrow_mut().frame(); v.borrow().clip.as_ref().unwrap().seen.is_some() });
            v.borrow_mut().clip.as_mut().unwrap().plan.areas = vec![Area::new([0.2, 0.2, 0.6, 0.7])];
            v.borrow_mut().clip_play();
            pump(300);
            let (t, u, mut n, mut cost) = (Instant::now(), used(), 0, 0.0);
            while t.elapsed().as_secs_f32() < 2.0 { let was = v.borrow().clip.as_ref().unwrap().at; let q = Instant::now(); v.borrow_mut().frame(); if v.borrow().clip.as_ref().unwrap().at != was { n += 1; cost += q.elapsed().as_secs_f64(); } pump(4); }
            println!("{w} x {hh}: {:.0} pictures a second, {:.1} ms each, {:.2} cores", n as f64 / 2.0, cost * 1000.0 / n.max(1) as f64, (used() - u) / t.elapsed().as_secs_f64());
            v.borrow_mut().show(0);
            until("its size", || v.borrow().shape.is_some());
        }
        win::close(h);
        let to = p.with_file_name("heavy.mp4");
        let plan = Plan { areas: vec![Area::new([0.2, 0.2, 0.6, 0.7])], ..Plan::new() };
        let (t, u) = (Instant::now(), used());
        assert_eq!(save::save(&p, &to, &plan, &|_| true), Ok(true));
        let mut m = windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS::default();
        unsafe { windows::Win32::System::ProcessStatus::GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut m, size_of_val(&m) as u32).unwrap(); }
        println!("saved in {:.1} s, {:.1} s of processor time, at most {} MB", t.elapsed().as_secs_f64(), used() - u, m.PeakWorkingSetSize >> 20);
        std::fs::remove_file(to).unwrap();
    }
}
