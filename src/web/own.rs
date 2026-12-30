//! The pages that are drawn here: settings, history, bookmarks, downloads. Each is a list of lines.
use super::*;

/// What a line or a button in it does
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Do { Open(String), Forget(String), Unmark(String), File(u32), Show(u32), Stop(u32), Rest(u32), Drop(u32), Toggle(&'static str), Search, Sleep, Folder, Bring(usize), Main, Clear(u64), Lists, Extension, Engine, Again, Site(String) }
#[derive(Clone, Default)]
pub(super) struct Line { pub group: bool, pub sign: &'static str, pub title: String, pub about: String, pub on: Option<bool>, pub act: Option<Do>, pub buttons: Vec<(String, Do)>, /** 0 to 1 */ pub part: Option<f32>, pub bad: bool }
fn group(t: &str) -> Line { Line { group: true, title: t.into(), ..Line::default() } }
fn row(sign: &'static str, title: &str, about: &str) -> Line { Line { sign, title: title.into(), about: about.into(), ..Line::default() } }
impl Line {
    fn switch(mut self, on: bool, key: &'static str) -> Line { (self.on, self.act) = (Some(on), Some(Do::Toggle(key))); self }
    fn with(mut self, name: &str, d: Do) -> Line { self.buttons.push((name.into(), d)); self }
    fn does(mut self, d: Do) -> Line { self.act = Some(d); self }
}
const SLEEP: [(u32, &str); 5] = [(1, "1 minute"), (3, "3 minutes"), (10, "10 minutes"), (30, "30 minutes"), (120, "2 hours")];
/// "Today", "Yesterday", "Older"
fn day(at: u64, now: u64) -> &'static str { let off = unsafe { let mut z = windows::Win32::System::Time::TIME_ZONE_INFORMATION::default(); let r = windows::Win32::System::Time::GetTimeZoneInformation(&mut z); -(z.Bias + if r == 2 { z.DaylightBias } else { z.StandardBias }) as i64 * 60 }; let d = |t: u64| (t as i64 + off) / 86_400; match d(now) - d(at) { ..=0 => "Today", 1 => "Yesterday", 2..=6 => "This week", _ => "Older" } }
pub(super) fn size(n: i64) -> String { let n = n.max(0) as f64; if n >= 1e9 { format!("{:.1} GB", n / 1e9) } else if n >= 1e6 { format!("{:.1} MB", n / 1e6) } else { format!("{:.0} KB", (n / 1e3).ceil()) } }

impl Window {
    pub(super) fn lines(&self) -> Vec<Line> { match &self.tab().own { Some(Own::Settings) => self.settings(), Some(Own::Past) => self.past(), Some(Own::Marks) => self.all_marks(), Some(Own::Loads) => self.loads(), _ => vec![] } }
    fn sought(&self, a: &str, b: &str) -> bool { let q = self.seek.trim().to_lowercase(); q.is_empty() || { let t = format!("{a} {b}").to_lowercase(); q.split_whitespace().all(|w| t.contains(w)) } }
    fn past(&self) -> Vec<Line> {
        let (mut l, mut last, now) = (vec![], "", store::now());
        shared(|s| for v in s.past.list.iter().rev().filter(|v| self.sought(&v.title, &v.url)).take(600) { let d = day(v.last, now); if d != last { l.push(group(d)); last = d; } let (a, b, c) = words::shown(&v.url); l.push(row("", if v.title.is_empty() { &v.url } else { &v.title }, &format!("{a}{b}{c}")).does(Do::Open(v.url.clone())).with("\u{E8BB}", Do::Forget(v.url.clone()))); });
        if l.is_empty() { l.push(row("\u{E81C}", if self.seek.is_empty() { "No page was visited yet" } else { "Nothing with these words" }, if self.private { "Private windows remember nothing" } else { "" })); }
        l
    }
    fn all_marks(&self) -> Vec<Line> {
        let mut m = shared(|s| s.marks.clone());
        m.retain(|m| self.sought(&m.title, &m.url));
        m.sort_by(|a, b| a.folder.cmp(&b.folder));
        let (mut l, mut last) = (vec![], None);
        for m in m { if last.as_ref() != Some(&m.folder) { l.push(group(if m.folder.is_empty() { "Bookmarks" } else { &m.folder })); last = Some(m.folder.clone()); } let (a, b, c) = words::shown(&m.url); l.push(row("", if m.title.is_empty() { &m.url } else { &m.title }, &format!("{a}{b}{c}")).does(Do::Open(m.url.clone())).with("\u{E8BB}", Do::Unmark(m.url))); }
        if l.is_empty() { l.push(row("\u{E734}", if self.seek.is_empty() { "No bookmarks yet" } else { "Nothing with these words" }, "Ctrl + D keeps the page you are looking at. Settings brings those of another browser")); }
        l
    }
    fn loads(&self) -> Vec<Line> {
        let mut l: Vec<Line> = shared(|s| s.loads.iter().filter(|x| self.sought(&x.name, &x.url)).map(|x| {
            let from = words::bare(words::host(&x.url)).to_string();
            let about = match x.state { 0 if x.rests => format!("Waits at {}, {from}", size(x.got)), 0 if x.total > 0 => format!("{} of {}, {from}", size(x.got), size(x.total)), 0 => format!("{}, {from}", size(x.got)), 2 => format!("{}, {from}", size(x.got)), _ => format!("{}, {from}", match x.why { 6 | 9 => "Blocked because it is harmful", 26 | 27 => "Stopped", 1..=5 => "The file could not be written", 12..=15 => "The connection was cut off", _ => "The site did not give the file" }) };
            let mut r = row(if x.state == 1 { "\u{E7BA}" } else { "\u{E8A5}" }, &x.name, &about);
            r.bad = x.state == 1 && x.why < 26;
            if x.state == 0 { r.part = Some(if x.total > 0 { (x.got as f64 / x.total as f64) as f32 } else { 0.0 }); r.with(if x.rests { "Go on" } else { "Wait" }, Do::Rest(x.id)).with("Stop", Do::Stop(x.id)) } else if x.state == 2 { r.does(Do::File(x.id)).with("Show", Do::Show(x.id)).with("\u{E8BB}", Do::Drop(x.id)) } else { r.with("Again", Do::Open(x.url.clone())).with("\u{E8BB}", Do::Drop(x.id)) }
        }).collect());
        if l.is_empty() { l.push(row("\u{E896}", "Nothing was saved since the browser was opened", "Files go to your folder for downloads")); }
        l
    }
    fn settings(&self) -> Vec<Line> {
        let c = cfg();
        let c = &c.web;
        let mut l = vec![group("Search and start"), row("\u{E721}", "Search with", "What is typed goes there when you press Enter, never before").with(search().0, Do::Search), row("\u{E81C}", "Tabs of last time come back", "They are loaded when you look at them").switch(c.back, "back"), row("\u{E734}", "Bookmarks below the address", "Ctrl + Shift + B").switch(c.bar, "bar"), group("Privacy")];
        let (n, renews) = shared(|s| (s.names.len(), s.renews));
        l.push(row("\u{E83D}", "Block advertising and trackers", &if renews { "The lists are being loaded".into() } else if n > 0 { format!("{} thousand rules of EasyList, checked by the engine itself. {}", n / 1000, match shield::age().unwrap_or(0) / 86_400 { 0 => "Loaded today".to_string(), 1 => "Loaded yesterday".into(), d => format!("Loaded {d} days ago") }) } else { "The lists are loaded from easylist.to".into() }).switch(c.shield, "shield"));
        for s in &c.open { l.push(row("", s, "Nothing is blocked here").with("Block again", Do::Site(s.clone()))); }
        if c.shield && !renews { l.push(row("", "Lists", "They are renewed by themselves every four days").with("Renew now", Do::Lists)); }
        let mut smart = row("\u{E7BA}", "Warn of harmful sites and files", if c.smart { if self.brings { "Really? Press once more to turn it off" } else { "Microsoft SmartScreen. It compares addresses and files with lists of Microsoft" } } else { "Off, which is not recommended: nobody warns of faked pages and harmful files" }).switch(c.smart, "smart");
        smart.bad = !c.smart || self.brings;
        l.push(smart);
        l.extend([row("\u{E707}", "Your location", "No site gets it, and none can ask for it"), row("\u{EA8F}", "Sites may ask to send notifications", "Off: they are told no, and you are not asked").switch(c.notify, "notify"), row("\u{E192}", "Offer to save passwords", "Kept by the engine, locked with your Windows account").switch(c.passwords, "passwords"), group("Files"), row("\u{E8B7}", "Folder", &c.folder.clone().unwrap_or_else(|| "Your folder for downloads".into())).with("Another one", Do::Folder), row("\u{E74E}", "Ask where every file goes", "").switch(c.ask, "ask"), group("Memory"), row("\u{E708}", "Tabs sleep after", "They take no processor time then. After half an hour they go and are loaded again when you look at them, unless you have typed something. In a game all sleep at once").with(SLEEP.iter().rev().find(|s| s.0 <= c.sleep).map_or("1 minute", |s| s.1), Do::Sleep), group("Extensions")]);
        for (n, (_, name, on)) in shared(|s| s.extensions.iter().map(|x| ((), x.1.clone(), x.2)).collect::<Vec<_>>()).into_iter().enumerate() { if name != "BloatBrowser shield" { let mut r = row("\u{EA86}", &name, "").with("Remove", Do::Toggle(EXT_OUT[n.min(EXT_OUT.len() - 1)])); (r.on, r.act) = (Some(on), Some(Do::Toggle(EXT[n.min(EXT.len() - 1)]))); l.push(r); } }
        l.push(row("\u{E710}", "Add one", "From a folder with a manifest.json in it. The engine has no store and no place for their buttons").with("Choose the folder", Do::Extension));
        if !self.from.is_empty() { l.push(group("From another browser")); }
        for (n, f) in self.from.iter().enumerate() { l.push(row("\u{E8B5}", &f.name, "Bookmarks and history. Passwords cannot be brought along: browsers lock them, and that is good").with("Bring them", Do::Bring(n))); }
        l.extend([group("Clear"), row("\u{E74D}", "History, cookies and what was kept", "You are signed out of the sites. Bookmarks and passwords stay").with("Last hour", Do::Clear(3600)).with("Today", Do::Clear(86_400)).with("All", Do::Clear(u64::MAX)), group("This browser"), row("\u{E774}", "Open links with BloatBrowser", "Windows wants you to choose that yourself").with("Choose in Windows", Do::Main)]);
        l.push(match api::installed() { Some((_, v)) => row("\u{E9D9}", "Engine", &format!("WebView2 {v}, which Windows and Microsoft keep up to date. It is the one of Chromium")), None => row("\u{E9D9}", "Engine", "It is missing").with("Install it", Do::Engine) });
        l
    }

    pub(super) fn does(&mut self, d: Do) {
        let me = self.me.0 as isize;
        let entry = |on: bool, s: &str, f: Box<dyn FnOnce(&mut Window)>| item(if on { sign::CHECK } else { "" }, s, move || with(HWND(me as _), f));
        if d != Do::Toggle("smart") { self.brings = false; }
        match d {
            Do::Open(u) => if win::held(VK_CONTROL) { self.add(Some(u), false, true); } else { self.open_url(&u) },
            Do::Forget(u) => shared(|s| { s.past.list.retain(|v| v.url != u); s.past.changed = true; s.past.save(); }),
            Do::Unmark(u) => { shared(|s| { s.marks.retain(|m| m.url != u); store::write("bookmarks.json", &s.marks); }); self.place(); }
            Do::File(id) => if let Some(p) = shared(|s| s.loads.iter().find(|l| l.id == id).map(|l| l.path.clone())) { if Path::new(&p).exists() { sys::start(&p, ""); } else { self.say("It is not there any more"); } },
            Do::Show(id) => if let Some(p) = shared(|s| s.loads.iter().find(|l| l.id == id).map(|l| l.path.clone())) { shell::show_in_folder(&p); },
            Do::Stop(id) => shared(|s| if let Some(o) = s.loads.iter().find(|l| l.id == id).and_then(|l| l.op.as_ref()) { let _ = o.cancel(); }),
            Do::Rest(id) => shared(|s| if let Some(l) = s.loads.iter_mut().find(|l| l.id == id) && let Some(o) = &l.op { let _ = if l.rests { o.resume() } else { o.pause() }; l.rests ^= true; }),
            Do::Drop(id) => shared(|s| s.loads.retain(|l| l.id != id)),
            Do::Toggle(k) => self.toggle(k),
            Do::Search => { let now = search().0; menu::show(SEARCH.iter().map(|s| { let id = s.0; entry(s.1 == now, s.1, Box::new(move |v| { keep(|c| c.search = id.into()); v.paint(); })) }).collect(), win::pointer(), false); }
            Do::Sleep => { let now = cfg().web.sleep; menu::show(SLEEP.iter().map(|s| { let n = s.0; entry(n == now, s.1, Box::new(move |v| { keep(|c| c.sleep = n); v.paint(); })) }).collect(), win::pointer(), false); }
            Do::Folder => choose(self.me, 0, None), Do::Extension => choose(self.me, u32::MAX, None),
            Do::Bring(n) => if let Some(f) = self.from.get(n).cloned() && !crate::DRY { self.say("Reading"); std::thread::spawn(move || win::post(HWND(me as _), BROUGHT, Box::into_raw(Box::new(bring::bring(&f))) as usize, 0)); },
            Do::Main => sys::start("ms-settings:defaultapps?registeredAppUser=BloatBrowser", ""),
            Do::Clear(age) => self.clear(age),
            Do::Lists => { shared(|s| s.renews = false); let f = shield::folder().join("names.txt"); let _ = std::fs::remove_file(f); self.lists(); }
            Do::Engine => sys::start("https://developer.microsoft.com/microsoft-edge/webview2/#download", ""),
            Do::Again => self.reload(false),
            Do::Site(s) => { keep(|c| c.open.retain(|x| *x != s)); self.arm(true); }
        }
        self.paint();
    }
    fn toggle(&mut self, k: &'static str) {
        if let Some(n) = EXT.iter().position(|x| *x == k).or_else(|| EXT_OUT.iter().position(|x| *x == k)) {
            let out = EXT_OUT.contains(&k);
            shared(|s| if let Some(x) = s.extensions.get_mut(n) { if out { let _ = x.0.remove(|_, _| {}); } else { x.2 ^= true; let _ = x.0.enable(x.2, |_, _| {}); } });
            if out { shared(|s| if n < s.extensions.len() { s.extensions.remove(n); }); }
            return;
        }
        // Less protection only after a second press
        if k == "smart" && cfg().web.smart && !std::mem::replace(&mut self.brings, true) { return; }
        self.brings = false;
        keep(|c| { let b = match k { "back" => &mut c.back, "bar" => &mut c.bar, "shield" => &mut c.shield, "smart" => &mut c.smart, "notify" => &mut c.notify, "passwords" => &mut c.passwords, _ => &mut c.ask }; *b ^= true; });
        let c = cfg();
        for t in &self.tabs { let Some(p) = &t.page else { continue }; match k { "smart" => if let Ok(s) = p.w.settings() { let _ = s.set_is_reputation_checking_required(c.web.smart); }, "passwords" => if let Ok(x) = p.w.profile() { let _ = x.set_is_password_autosave_enabled(c.web.passwords && !self.private); }, _ => {} } }
        if k == "shield" { self.lists(); self.arm(false); }
        self.place();
    }
    fn clear(&mut self, age: u64) {
        let since = store::now().saturating_sub(age);
        shared(|s| { s.past.forget(since); s.past.save(); s.icons.clear(); });
        let _ = std::fs::remove_dir_all(store::file("Icons"));
        self.clears = Some(since);
        match self.tabs.iter().find_map(|t| t.page.as_ref()).map(|p| p.w.clone()) { Some(w) => self.clear_engine(&w), None => { let n = self.at; self.tabs[n].want = Some("about:blank".into()); self.wake(n); } }
        self.say("Cleared");
    }
    pub(super) fn clear_engine(&mut self, w: &api::Web) {
        let Some(since) = self.clears.take() else { return };
        // Cookies, storage of sites, what was kept to be quicker, and the engine's own history of pages and files
        const WHAT: i32 = 0x20 | 0x40 | 0x100 | 0x200 | 0x1000;
        if let Ok(p) = w.profile() { let _ = p.clear_browsing_data_in_time_range(WHAT, since as f64, store::now() as f64 + 60.0, |a, _| if let Err(e) = api::result(a) { crate::log(&format!("browser, clear: {}", e.message())); }); }
    }
    pub(super) fn chose(&mut self, id: u32, p: Option<PathBuf>) {
        match (id, p) {
            (0, Some(p)) => { let s = p.to_string_lossy().to_string(); keep(|c| c.folder = Some(s.clone())); for t in &self.tabs { if let Some(x) = t.page.as_ref().and_then(|p| p.w.profile().ok()) { let _ = x.set_default_download_folder_path(&s); } } }
            (u32::MAX, Some(p)) => { let me = self.me; let Some(x) = self.tabs.iter().find_map(|t| t.page.as_ref()).and_then(|p| p.w.profile().ok()) else { return self.say("Open a page first") }; if !p.join("manifest.json").is_file() { return self.say("There is no manifest.json in this folder"); } let y = x.clone(); let _ = x.add_browser_extension(&p.to_string_lossy(), move |a, _| { if let Err(e) = api::result(a) { crate::log(&format!("browser, extension: {}", e.message())); } ask_extensions(me, &y); }); }
            (0 | u32::MAX, None) => {}
            (id, p) => { let Some((f, d)) = PENDING.with(|x| x.borrow_mut().remove(&id)) else { return }; match p { Some(p) => { let _ = f.set_result_file_path(&p.to_string_lossy()); shared(|s| if let Some(l) = s.loads.iter_mut().find(|l| l.id == id) { l.name = p.file_name().unwrap_or_default().to_string_lossy().to_string(); l.path = p.to_string_lossy().to_string(); }); } None => { let _ = f.set_cancel(true); shared(|s| s.loads.retain(|l| l.id != id)); } } let _ = d.complete(); }
        }
        self.paint();
    }
    pub(super) fn brought(&mut self, g: bring::Got) {
        let (m, v) = shared(|s| {
            let (mut m, mut v) = (0, 0);
            for x in g.marks { if !s.marks.iter().any(|y| y.url == x.url) { s.marks.push(x); m += 1; } }
            let had: HashSet<String> = s.past.list.iter().map(|v| v.url.clone()).collect();
            let mut new: Vec<store::Visit> = g.visits.into_iter().filter(|x| !had.contains(&x.url)).collect();
            v += new.len();
            new.append(&mut s.past.list);
            new.sort_by_key(|v| v.last);
            s.past.list = new;
            s.past.changed = true;
            s.past.save();
            store::write("bookmarks.json", &s.marks);
            (m, v)
        });
        self.place();
        self.say(g.bad.unwrap_or_else(|| format!("{m} bookmarks and {v} pages came along")));
    }
}
/// Names for the switches of extensions, which come and go
const EXT: [&str; 12] = ["x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8", "x9", "xa", "xb"];
const EXT_OUT: [&str; 12] = ["o0", "o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8", "o9", "oa", "ob"];
/// 0 the folder for files, the largest number that of an extension, otherwise the place of a file
pub(super) fn choose(me: HWND, id: u32, path: Option<String>) {
    if crate::DRY { return; }
    let me = me.0 as isize;
    std::thread::spawn(move || {
        let pick = || -> windows::core::Result<PathBuf> { unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileDialog = if let Some(p) = &path { let p = Path::new(p); let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?; d.SetFileName(&HSTRING::from(p.file_name().unwrap_or_default()))?; if let Some(e) = p.extension() { d.SetDefaultExtension(&HSTRING::from(e))?; }
                if let Some(f) = p.parent() && let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(f), None) { let _ = d.SetFolder(&i); } d.into() } else { let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?; d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS)?; d.into() };
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(me as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s.into())
        } };
        let r = pick().ok();
        win::post(HWND(me as _), CHOSE, Box::into_raw(Box::new((id, r))) as usize, 0);
    });
}
