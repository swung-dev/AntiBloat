//! What happens when something is pressed or typed in BloatBrowser.
use super::*;

impl Window {
    pub(super) fn hit(&self, at: (f32, f32)) -> Option<Hit> { self.hots.iter().rev().find(|h| h.0.has(at)).map(|h| h.1) }
    fn under(&self, h: Hit) -> POINT { let Some(r) = self.hots.iter().find(|x| x.1 == h).map(|x| x.0) else { return win::pointer() }; let mut p = POINT { x: ((r.x + r.w / 2.0) * self.scale) as i32, y: ((r.bottom() + 5.0) * self.scale) as i32 }; unsafe { let _ = ClientToScreen(self.me, &mut p); } p }
    fn entry(&self, s: &'static str, text: &str, keys: &'static str, f: impl FnOnce(&mut Window) + 'static) -> Item { let me = self.me.0 as isize; Item { keys, ..item(s, text, move || with(HWND(me as _), f)) } }
    fn act(&mut self, h: Hit) {
        match h {
            Hit::Min => unsafe { let _ = ShowWindow(self.me, SW_MINIMIZE); }, Hit::Max => { if self.full.is_some() { return self.do_cmd(Cmd::Full); }
                unsafe { let _ = ShowWindow(self.me, if IsZoomed(self.me).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); } } Hit::Close => win::post(self.me, WM_CLOSE, 0, 0),
            Hit::Tab(n) => if n != self.at { self.show(n); }, Hit::TabClose(n) => self.close_tab(n),
            Hit::TabSound(n) => { let t = &mut self.tabs[n]; t.muted ^= true; if let Some(p) = &t.page { let _ = p.w.set_is_muted(t.muted); } }
            Hit::All => { let l = self.tabs.iter().enumerate().map(|(n, t)| self.entry(if n == self.at { sign::CHECK } else { "" }, &t.name(), "", move |v| v.show(n))).collect(); menu::show(l, self.under(h), false); }
            Hit::New => self.do_cmd(Cmd::New), Hit::Back => self.do_cmd(Cmd::Back), Hit::Forward => self.do_cmd(Cmd::Forward), Hit::Reload => self.do_cmd(Cmd::Reload),
            Hit::Star => self.mark(), Hit::Loads => self.do_cmd(Cmd::Loads), Hit::Menu => self.main_menu(),
            Hit::Lock => { let u = &self.tab().url; let s = if u.starts_with("https://") { "Encrypted: nobody on the way can read along" } else if u.starts_with("http:") { "Not encrypted: others can read along" } else { "A file on this PC" }; let h = words::host(u).to_string(); let mut l = vec![Item { act: None, ..item(if u.starts_with("http:") { sign::WARNING } else { "\u{E72E}" }, s, || {}) }, line()]; if u.starts_with("http") { l.push(self.entry("\u{E72E}", "Forget what this site may do", "", move |v| v.unlearn(&h))); } menu::show(l, self.under(Hit::Lock), false); }
            Hit::Shield => { let s = words::site(words::host(&self.tab().url)).to_string(); let on = self.guarded(); keep(|c| if on { c.open.push(s) } else { c.open.retain(|x| *x != s) }); self.arm(true); self.reload(true); self.say(if on { "Nothing is blocked here now" } else { "Ads and trackers are blocked here again" }); }
            Hit::Mark(n) => if let Some(u) = shared(|s| s.marks.get(n).map(|m| m.url.clone())) { if win::held(VK_CONTROL) { self.add(Some(u), false, true); } else { self.open_url(&u); } },
            Hit::MarkMore => self.marks_menu(),
            Hit::Yes => self.answer(true), Hit::No => self.answer(false),
            Hit::FindNext => self.find_on(false), Hit::FindBack => self.find_on(true), Hit::FindClose => { self.stop_find(); self.give(); }
            Hit::Own(n, _) => if let Some(d) = self.acts.get(n).cloned() { self.does(d); return; },
            Hit::Site(n) => if let Some(Do::Open(u)) = self.acts.get(n).cloned() { self.does(Do::Open(u)); return; },
            Hit::Field | Hit::FindField | Hit::Seek => {}
        }
        self.paint();
    }
    fn unlearn(&mut self, host: &str) { let Some(p) = self.web().and_then(|w| w.profile().ok()) else { return }; let o = format!("https://{host}"); for k in [1, 2, 4, 6, 7, 8, 14, 15] { let _ = p.set_permission_state(k, &o, 0, |_, _| {}); } self.say("Forgotten. The site has to ask again"); }
    fn main_menu(&self) {
        let z = format!("Zoom: {:.0} %", self.tab().zoom * 100.0);
        let l = vec![
            self.entry("\u{E710}", "New tab", "Ctrl + T", |v| v.do_cmd(Cmd::New)), self.entry("\u{E78B}", "New window", "Ctrl + N", |v| v.do_cmd(Cmd::Window)), self.entry("\u{E727}", "New private window", "Ctrl + Shift + N", |v| v.do_cmd(Cmd::Private)), line(),
            self.entry("\u{E734}", "Bookmarks", "Ctrl + Shift + O", |v| v.do_cmd(Cmd::Marks)), self.entry("\u{E81C}", "History", "Ctrl + H", |v| v.do_cmd(Cmd::Past)), self.entry("\u{E896}", "Downloads", "Ctrl + J", |v| v.do_cmd(Cmd::Loads)), line(),
            self.entry("\u{E721}", "Find on this page", "Ctrl + F", |v| v.do_cmd(Cmd::Find)), self.entry("\u{E8A3}", &z, "Ctrl + 0", |v| v.do_cmd(Cmd::Real)), self.entry("\u{E740}", "Full screen", "F11", |v| v.do_cmd(Cmd::Full)), self.entry("\u{E943}", "Tools for developers", "F12", |v| v.do_cmd(Cmd::Tools)), line(),
            self.entry(sign::GEAR, "Settings", "", |v| v.own(Own::Settings)),
        ];
        menu::show(l, self.under(Hit::Menu), false);
    }
    /// Those that do not fit on the bar, and the folders
    fn marks_menu(&self) {
        let marks = shared(|s| s.marks.clone());
        let mut l: Vec<Item> = vec![];
        let mut last = String::new();
        for m in marks.iter().take(200) { if m.folder != last { if !l.is_empty() { l.push(line()); } l.push(Item { act: None, ..item(sign::FOLDER, m.folder.clone(), || {}) }); last = m.folder.clone(); } let u = m.url.clone(); l.push(self.entry("", if m.title.is_empty() { &m.url } else { &m.title }, "", move |v| v.open_url(&u))); }
        l.push(line());
        l.push(self.entry("\u{E734}", "All bookmarks", "", |v| v.own(Own::Marks)));
        menu::show(l, self.under(Hit::MarkMore), false);
    }
    fn tab_menu(&self, n: usize) {
        let t = &self.tabs[n];
        let u = t.url.clone();
        let mut l = vec![self.entry("\u{E72C}", "Load again", "", move |v| { v.show(n); v.reload(true); })];
        if u.starts_with("http") { l.push(self.entry("\u{E8C8}", "The same again", "", move |v| { v.show(n); v.add(Some(u), true, true); })); }
        l.push(self.entry(if t.muted { sign::SOUND[2] } else { sign::SOUND[0] }, if t.muted { "Sound on" } else { "Sound off" }, "", move |v| v.act(Hit::TabSound(n))));
        l.push(line());
        if self.tabs.len() > 1 { let id = t.id; l.push(self.entry("", "Close the others", "", move |v| { let l: Vec<u32> = v.tabs.iter().map(|t| t.id).filter(|x| *x != id).collect(); for x in l { if let Some(n) = v.by(x) { v.close_tab(n); } } })); }
        if !self.closed.is_empty() { l.push(self.entry("\u{E7A7}", "Open the closed one again", "Ctrl + Shift + T", |v| v.do_cmd(Cmd::Reopen))); }
        l.push(self.entry(sign::CLOSE, "Close", "Ctrl + W", move |v| v.close_tab(n)));
        menu::show(l, win::pointer(), false);
    }
    fn scroll_by(&mut self, by: f32) { let most = (self.tab().tall - self.area().h).max(0.0); let to = (self.scroll.to + by).clamp(0.0, most); self.scroll.slide(to, 260.0); let at = self.at; self.tabs[at].scroll = to; win::animate(self.me); }
    fn move_pick(&mut self, down: bool) {
        let n = self.hints.len();
        if n == 0 { return; }
        self.pick = Some(match (self.pick, down) { (None, true) => 1.min(n - 1), (None, false) => n - 1, (Some(p), true) => (p + 1) % n, (Some(p), false) => (p + n - 1) % n });
        if let Some(h) = self.pick.and_then(|p| self.hints.get(p)) { let s = if h.kind == store::Kind::Search { self.typed.clone() } else { h.url.clone() }; self.address.put(&s); }
        self.show_list();
        self.paint();
    }
    /// `false`: not for us
    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        if let Some(c) = shortcut(k.0) { self.do_cmd(c); return true; }
        if !self.typing.is_empty() {
            match k {
                VK_RETURN => { self.entered(); self.paint(); }
                VK_ESCAPE => { match self.typing { "address" => { let open = !self.hints.is_empty(); self.hints.clear(); self.drop_list(); if !open { self.typing = ""; self.quiet(); self.give(); } else { self.write(); } } "find" => { self.stop_find(); self.give(); } _ => { self.typing = ""; self.seek.clear(); } } self.paint(); }
                VK_DOWN if self.typing == "address" => self.move_pick(true), VK_UP if self.typing == "address" => self.move_pick(false),
                _ => { let me = self.me; let Some(f) = self.line() else { return false }; let d = f.key(k, me); if d == Did::No { return false; } self.edited(d, false); }
            }
            return true;
        }
        match k {
            VK_ESCAPE => { if self.find.is_some() { self.stop_find(); self.give(); self.paint(); } else if self.tab().loads { self.reload(false); } else if self.full.is_some() { self.do_cmd(Cmd::Full); } else { return false; } }
            VK_NEXT | VK_SPACE => self.scroll_by(self.area().h * 0.85), VK_PRIOR => self.scroll_by(-self.area().h * 0.85), VK_DOWN => self.scroll_by(60.0), VK_UP => self.scroll_by(-60.0), VK_HOME => self.scroll_by(-1e6), VK_END => self.scroll_by(1e6),
            VK_BACK if self.tab().own.is_some() && self.tab().page.is_some() => { let at = self.at; self.tabs[at].own = None; self.place(); self.give(); self.paint(); }
            _ => return false,
        }
        true
    }

    pub(super) fn hear(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let at = win::spot(l, self.scale);
        match m {
            engine::NEWS => { if w.0 == 1 { self.menu_end(); return DONE; } while let Some((id, n)) = engine::next(self.me) { self.message_of(id, n); if self.sure { break; } } }
            PICKED => { let n = w.0; if l.0 == 1 { if self.pick != Some(n) && n < self.hints.len() { self.pick = Some(n); self.show_list(); } } else if let Some(h) = self.hints.get(n).cloned() { self.typing = ""; if l.0 == 2 { self.quiet(); self.add(Some(h.url), false, true); } else { self.open_url(&h.url); } } }
            ARMED => self.fly(),
            SHIELD => { let r = *unsafe { Box::from_raw(w.0 as *mut Result<usize, String>) }; self.renewed(r); }
            CHOSE => { let (id, p) = *unsafe { Box::from_raw(w.0 as *mut (u32, Option<PathBuf>)) }; self.chose(id, p); }
            BROUGHT => { let g = *unsafe { Box::from_raw(w.0 as *mut bring::Got) }; self.brought(g); }
            RENEW => { self.dirty = true; self.save(); let _ = std::fs::write(store::file(AGAIN), ""); self.sure = true; win::post(self.me, WM_CLOSE, 0, 0); }
            WM_COPYDATA => {
                let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
                if c.dwData != OPEN || c.lpData.is_null() || c.cbData > 64 << 10 { return None; }
                let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) });
                let (private, url) = s.split_once('\n').map_or((false, String::new()), |(p, u)| (p == "1", u.to_string()));
                let u = (!url.is_empty()).then(|| words::address(&url, search().1).url);
                if private != self.private { let me = u.into_iter().map(|u| (u, String::new())).collect(); let _ = open(private, me, 0); } else if self.tab().own == Some(Own::Home) && self.tab().page.is_none() && let Some(u) = u { self.open_url(&u); } else { self.add(u, true, false); }
                return Some(LRESULT(1));
            }
            WM_PAINT => { unsafe { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(self.me, &mut p); self.surface.copy_to(dc); let _ = EndPaint(self.me, &p); } }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_NCHITTEST => return Some(kit::edge(self.me, w, l, self.scale, TABS, |at| self.hit(at).map(|h| h == Hit::Max))),
            WM_NCMOUSEMOVE => { let h = (w.0 as u32 == HTMAXBUTTON).then_some(Hit::Max); if h != self.hover { self.hover = h; self.paint(); } kit::wait_outside(self.me); return None; }
            WM_NCMOUSELEAVE => { if self.hover == Some(Hit::Max) { self.hover = None; self.paint(); } return None; }
            WM_NCLBUTTONDOWN if w.0 as u32 == HTMAXBUTTON => {} WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => self.act(Hit::Max),
            WM_SIZE => { self.drop_list(); if w.0 as u32 == SIZE_MINIMIZED { self.place(); crate::trim(); } else { self.resize(); self.paint(); } }
            WM_MOVE => { self.drop_list(); if let Some(p) = &self.tab().page { let _ = p.c.notify_parent_window_position_changed(); } return None; }
            WM_DPICHANGED => { let r = unsafe { *(l.0 as *const RECT) }; win::place(self.me, r, HWND_TOP, SWP_NOZORDER); self.resize(); self.paint(); }
            WM_GETMINMAXINFO => unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (520.0 * self.scale) as i32, y: (380.0 * self.scale) as i32 }; },
            WM_ACTIVATE => { self.active = w.0 & 0xFFFF != 0; if !self.active { self.drop_list(); } else { self.place(); } self.paint(); return None; }
            // The keys belong to the page, unless something is typed here
            WM_SETFOCUS => { self.active = true; self.give(); return None; }
            WM_SETTINGCHANGE | shell::RELOAD => { config::reload(); ops::menus_dark(theme().dark); for t in &self.tabs { if let Some(p) = t.page.as_ref().and_then(|p| p.w.profile().ok()) { let _ = p.set_preferred_color_scheme(if theme().dark { 2 } else { 1 }); } } self.paint(); if m == WM_SETTINGCHANGE { return None; } }
            shell::ICON => { shell::icon_arrived(w); self.paint(); }
            WM_NULL => self.paint(),
            WM_TIMER => match w.0 {
                BLINK => match self.typing { "" => Field::beat(self.me, false), "seek" => self.paint(), _ => self.paint_head() },
                SPIN => { self.spin = (self.spin + 0.1) % 1.0; if !self.tabs.iter().any(|t| t.loads) { win::stop(self.me, SPIN); } self.paint_head(); }
                NOTE => { win::stop(self.me, NOTE); self.note = None; self.paint(); }
                REST => self.rest(),
                // Advertising that came after the page
                FLY => self.fly(),
                LATE => { win::stop(self.me, LATE); let n = self.at; if self.tabs[n].dressed == self.tabs[n].url { self.dress(n, false); }
                    if self.dirty { self.save(); } }
                _ => return None,
            },
            WM_MOUSEMOVE => {
                if let Some(f) = self.line() && f.dragging() { f.drag(at.0); self.paint(); return DONE; }
                if let Some((n, off, moves)) = self.pull {
                    let r = self.hots.iter().find(|h| h.1 == Hit::Tab(n)).map_or(0.0, |h| h.0.x);
                    if !moves && (at.0 - off - r).abs() < 7.0 { return DONE; }
                    let to = self.tab_at(at.0);
                    if to != n { let t = self.tabs.remove(n); self.tabs.insert(to, t); self.at = to; self.dirty = true; }
                    self.pull = Some((to, off, true));
                    self.paint();
                    return DONE;
                }
                let h = self.hit(at);
                if h != self.hover { self.hover = h; self.paint(); }
                win::tell_when_left(self.me);
            }
            WM_MOUSELEAVE => if self.hover.take().is_some() { self.paint(); },
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let h = self.hit(at);
                self.press = h;
                unsafe { SetCapture(self.me); }
                match h {
                    Some(Hit::Field) if self.typing == "address" => { self.address.down(at.0, m == WM_LBUTTONDBLCLK); }
                    Some(Hit::Field) => self.write(),
                    Some(Hit::FindField) => { self.typing = "find"; Field::beat(self.me, true); unsafe { let _ = SetFocus(Some(self.me)); } if let Some(f) = &mut self.find { f.field.down(at.0, m == WM_LBUTTONDBLCLK); } }
                    Some(Hit::Seek) => { self.typing = "seek"; Field::beat(self.me, true); unsafe { let _ = SetFocus(Some(self.me)); } self.seek.down(at.0, m == WM_LBUTTONDBLCLK); }
                    Some(Hit::Tab(n)) => { if n != self.at { self.show(n); } let x = self.hots.iter().find(|x| x.1 == Hit::Tab(n)).map_or(0.0, |x| x.0.x); self.pull = Some((n, at.0 - x, false)); }
                    h => if self.typing == "address" && h.is_none_or(|h| !matches!(h, Hit::New)) { self.typing = ""; self.quiet(); } else if self.typing == "seek" { self.typing = ""; },
                }
                self.paint();
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                if let Some(f) = self.line() && f.dragging() { f.up(); self.paint(); return DONE; }
                if self.pull.take().is_some_and(|p| p.2) { self.paint(); return DONE; }
                let h = self.hit(at);
                if h.is_some() && h == self.press.take() && !matches!(h, Some(Hit::Tab(_))) && let Some(h) = h { self.act(h); }
            }
            WM_MBUTTONUP => match self.hit(at) { Some(Hit::Tab(n) | Hit::TabClose(n)) => self.close_tab(n), Some(Hit::Mark(n)) => if let Some(u) = shared(|s| s.marks.get(n).map(|m| m.url.clone())) { self.add(Some(u), false, true); }, Some(Hit::Own(n, _) | Hit::Site(n)) => if let Some(Do::Open(u)) = self.acts.get(n).cloned() { self.add(Some(u), false, true); }, _ => {} },
            WM_RBUTTONUP => match self.hit(at) { Some(Hit::Tab(n) | Hit::TabClose(n) | Hit::TabSound(n)) => self.tab_menu(n), Some(Hit::Field) => { if self.typing != "address" { self.write(); } self.address.menu(self.me, win::pointer()); } Some(Hit::Mark(n)) => { let l = vec![self.entry("\u{E710}", "Open in a new tab", "", move |v| { if let Some(u) = shared(|s| s.marks.get(n).map(|m| m.url.clone())) { v.add(Some(u), false, true); } }), Item { bad: true, ..self.entry(sign::BIN, "Delete", "", move |v| { shared(|s| { if n < s.marks.len() { s.marks.remove(n); } store::write("bookmarks.json", &s.marks); }); v.place(); v.paint(); }) }]; menu::show(l, win::pointer(), false); } _ => {} },
            WM_XBUTTONUP => { self.do_cmd(if w.0 >> 16 & 1 == 1 { Cmd::Back } else { Cmd::Forward }); return Some(LRESULT(1)); }
            WM_MOUSEWHEEL => { let mut p = POINT { x: l.0 as u16 as i16 as i32, y: (l.0 >> 16) as u16 as i16 as i32 }; unsafe { let _ = ScreenToClient(self.me, &mut p); } if (p.y as f32) < TABS * self.scale { let n = self.tabs.len(); self.show((self.at + if win::wheel(w) > 0.0 { n - 1 } else { 1 }) % n); } else { self.scroll_by(-win::wheel(w) * 100.0); } }
            WM_KEYDOWN | WM_SYSKEYDOWN => if !self.key(VIRTUAL_KEY(w.0 as u16)) { return None; },
            WM_CHAR => { if win::held(VK_CONTROL) && !win::held(VK_MENU) { return DONE; }
                if let Some(f) = self.line() { let d = f.char(w.0 as u32); self.edited(d, true); } else if self.tab().own.is_some() && w.0 as u32 > 32 && w.0 != 127 { self.write(); let d = self.address.char(w.0 as u32); self.edited(d, true); } }
            WM_IME_STARTCOMPOSITION => { let (me, k) = (self.me, self.scale); if let Some(f) = self.line() { f.compose(me, k, 0.0); } return None; }
            EDIT => { let me = self.me; if let Some(f) = self.line() { let d = f.command(w.0, me); self.edited(d, false); } }
            WM_DROPFILES => { let l: Vec<PathBuf> = unsafe { let d = HDROP(w.0 as _); let l = (0..DragQueryFileW(d, u32::MAX, None)).map(|n| { let mut b = vec![0u16; DragQueryFileW(d, n, None) as usize + 1]; DragQueryFileW(d, n, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..b.len() - 1])) }).collect(); DragFinish(d); l }; for p in l.into_iter().take(12) { let u = words::address(&p.to_string_lossy(), search().1).url; self.add(Some(u), true, true); } }
            WM_CLOSE => {
                let last = shared(|s| s.windows.len()) < 2;
                if last && !self.sure && shared(|s| s.loads.iter().any(|l| l.state == 0 && !l.rests)) { let at = self.at; self.tabs[at].asks.retain(|a| !matches!(a.what, What::Leave)); self.tabs[at].asks.insert(0, Ask { text: "Files are still being saved. They are lost when you close now".into(), yes: "Close anyway", no: "Stay", what: What::Leave }); self.place(); self.paint(); return DONE; }
                if !self.private && (last || self.dirty) { self.save(); }
                if let Some(s) = win::size_to_keep(self.me, &self.full, self.scale) && !self.private { keep(|c| c.window = Some(s)); }
                self.drop_list();
                for mut t in std::mem::take(&mut self.tabs) { for a in t.asks.drain(..) { refuse(a); } if let Some((_, d)) = t.popup.take() { let _ = d.complete(); }
                    if let Some(p) = t.page.take() { let _ = p.c.close(); } }
                self.tabs.push(Tab::new(0));
                self.at = 0;
                return None;
            }
            WM_DESTROY => { engine::forget(self.me); let left = shared(|s| { let me = self.me.0 as isize; s.windows.retain(|h| *h != me); s.windows.len() }); if left == 0 && !crate::DRY { unsafe { PostQuitMessage(0); } } }
            _ => return None,
        }
        DONE
    }
}
