//! Folder contents, drives, recycle bin, sorting and grouping.
use crate::viewer::Kind;
use std::{cell::RefCell, cmp::Ordering, collections::HashMap, os::windows::fs::MetadataExt, path::{Path, PathBuf}, rc::Rc};
use windows::{
    Win32::{Foundation::*, Globalization::*, Storage::{EnhancedStorage::*, FileSystem::*}, System::{Com::CoTaskMemFree, SystemInformation::GetLocalTime, Time::*}, UI::Shell::*},
    core::{GUID, HSTRING, Interface, PCWSTR, PWSTR},
};

#[derive(Clone, PartialEq, Debug)]
pub enum Place { Home, Dir(PathBuf), Bin, /** Search results below a folder */ Find(PathBuf, String) }
impl Place {
    pub fn title(&self) -> String {
        match self {
            Place::Home => "Home".into(), Place::Bin => "Recycle Bin".into(), Place::Find(_, q) => format!("\u{201C}{q}\u{201D}"),
            Place::Dir(p) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().trim_end_matches('\\').to_string()),
        }
    }
    pub fn dir(&self) -> Option<&Path> { match self { Place::Dir(p) | Place::Find(p, _) => Some(p), _ => None } }
}

#[derive(Clone, Debug, Default)]
pub struct Item { pub name: String, pub path: PathBuf, pub dir: bool, pub size: u64, /** Modified, or deleted at */ pub time: u64, pub hidden: bool, /** Original folder, or where it was found */ pub from: String, /** Index into `tint::COLORS`, plus one */ pub tint: u8 }
impl Item {
    pub fn ext(&self) -> String { if self.dir { String::new() } else { self.path.extension().or(Path::new(&self.name).extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() } }
    /// .lnk, .url: the extension is never shown, same as Explorer
    pub fn link(&self) -> bool { matches!(self.ext().as_str(), "lnk" | "url" | "pif" | "appref-ms") }
    pub fn shown(&self, ext: bool) -> &str { if self.dir || ext && !self.link() { &self.name } else { self.name.rsplit_once('.').filter(|n| !n.0.is_empty()).map_or(&self.name, |n| n.0) } }
    /// The same as it is drawn. Signs that turn the direction of writing are made visible: with one of them "photo-gpj.exe" looks like "photo-exe.jpg".
    pub fn label(&self, ext: bool) -> std::borrow::Cow<'_, str> { let s = self.shown(ext); if s.is_ascii() || !s.contains(TURNS) { s.into() } else { s.replace(TURNS, "\u{FFFD}").into() } }
    fn of(path: PathBuf, name: String, m: &std::fs::Metadata) -> Item {
        let a = m.file_attributes();
        // A symlink to a directory counts as a directory
        Item { dir: a & FILE_ATTRIBUTE_DIRECTORY.0 != 0, hidden: a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0, size: m.file_size(), time: m.last_write_time(), tint: if a & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && a & FILE_ATTRIBUTE_READONLY.0 != 0 { super::tint::of(&path).map_or(0, |n| n + 1) } else { 0 }, name, path, from: String::new() }
    }
}

const TURNS: [char; 9] = ['\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

pub fn read(p: &Path) -> std::io::Result<Vec<Item>> { read_on(p, &|_| {}) }
/// `so_far` gets what there is already, when a large folder on a slow disk takes its time
pub fn read_on(p: &Path, so_far: &dyn Fn(&[Item])) -> std::io::Result<Vec<Item>> {
    let (mut l, mut since, mut wait) = (vec![], std::time::Instant::now(), 150);
    for e in std::fs::read_dir(p)?.flatten() {
        // On Windows this comes from FindNextFile, no extra disk access
        let Ok(m) = e.metadata() else { continue };
        l.push(Item::of(e.path(), e.file_name().to_string_lossy().to_string(), &m));
        if l.len() % 64 == 0 && since.elapsed().as_millis() > wait { so_far(&l); (since, wait) = (std::time::Instant::now(), wait * 3); }
    }
    Ok(l)
}
pub fn one(p: &Path) -> Option<Item> { let m = std::fs::metadata(p).ok()?; let mut i = Item::of(p.into(), p.file_name()?.to_string_lossy().to_string(), &m); i.from = p.parent()?.to_string_lossy().to_string(); Some(i) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum See { Details, List, Tiles, Small, Medium, Large, Huge }
pub const VIEWS: [(See, &str, &str); 7] = [(See::Details, "list", "Details"), (See::List, "names", "List"), (See::Tiles, "tiles", "Tiles"), (See::Small, "small", "Small icons"), (See::Medium, "grid", "Medium icons"), (See::Large, "large", "Large icons"), (See::Huge, "huge", "Extra large icons")];
impl See {
    pub fn word(self) -> &'static str { VIEWS.iter().find(|v| v.0 == self).map_or("list", |v| v.1) }
    pub fn of(word: &str) -> Option<See> { VIEWS.iter().find(|v| v.1 == word).map(|v| v.0) }
    pub fn icon(self) -> f32 { match self { See::Details | See::List | See::Small => 16.0, See::Tiles => 34.0, See::Medium => 56.0, See::Large => 96.0, See::Huge => 208.0 } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By { Name, Time, Kind, Size }
const ORDERS: [(By, &str); 4] = [(By::Name, "name"), (By::Time, "time"), (By::Kind, "kind"), (By::Size, "size")];
/// View, order, descending, grouped
pub type Shown = (See, By, bool, bool);
pub fn told((v, b, d, g): Shown) -> String { format!("{} {} {}{}", v.word(), ORDERS.iter().find(|o| o.0 == b).map_or("name", |o| o.1), if d { "down" } else { "up" }, if g { " groups" } else { "" }) }
pub fn heard(s: &str) -> Option<Shown> { let mut w = s.split(' '); Some((See::of(w.next()?)?, w.next().and_then(|b| ORDERS.iter().find(|o| o.1 == b))?.0, w.next()? == "down", w.next() == Some("groups"))) }
/// Defaults: Downloads and Screenshots newest first, picture folders as thumbnails
pub fn usually(p: &Place, view: See) -> Shown {
    let is = |d: &Path, ids: &[GUID]| ids.iter().any(|i| known(i).is_some_and(|k| k == d));
    let (by, down) = if crate::config::cfg().get("files_order") == "new" { (By::Time, true) } else { (By::Name, false) };
    match p {
        Place::Bin => (See::Details, By::Time, true, false),
        Place::Dir(d) if is(d, &[FOLDERID_Screenshots, FOLDERID_CameraRoll]) || ["Captures", "Screen Recordings"].iter().any(|n| d.ends_with(n) && d.parent().is_some_and(|p| is(p, &[FOLDERID_Videos]))) => (See::Large, By::Time, true, true),
        // Also applies to subfolders
        Place::Dir(d) if known(&FOLDERID_Downloads).is_some_and(|k| d.starts_with(k)) => (view, By::Time, true, true),
        Place::Dir(d) if is(d, &[FOLDERID_Pictures, FOLDERID_Videos]) => (See::Large, by, down, false),
        _ => (view, by, down, false),
    }
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// Natural order: "2" before "10". Both come from `wide`.
fn natural(a: &[u16], b: &[u16]) -> Ordering { unsafe { StrCmpLogicalW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr())) }.cmp(&0) }
/// Which one comes at which place. Stable and fast for sorted lists, like `sort_by`. But that one ends the program when an order contradicts itself, and the one of Windows does for digits such as \u{B2} or \u{663}.
fn ordered(n: usize, by: impl Fn(usize, usize) -> Ordering) -> Vec<usize> {
    let (mut l, mut out, mut run) = ((0..n).collect::<Vec<_>>(), Vec::with_capacity(n), 1);
    while run < n {
        for both in l.chunks(run * 2) {
            let (mut a, mut b) = both.split_at(run.min(both.len()));
            if b.is_empty() || by(a[a.len() - 1], b[0]) != Ordering::Greater { out.extend(both); continue; }
            while let ([x, ..], [y, ..]) = (a, b) { if by(*x, *y) != Ordering::Greater { out.push(*x); a = &a[1..]; } else { out.push(*y); b = &b[1..]; } }
            out.extend(a);
            out.extend(b);
        }
        std::mem::swap(&mut l, &mut out);
        out.clear();
        run *= 2;
    }
    l
}
fn put<T>(l: &mut [T], mut order: Vec<usize>) { for i in 0..l.len() { let mut at = i; while order[at] != i { let from = std::mem::replace(&mut order[at], at); l.swap(at, from); at = from; } order[at] = at; } }
/// Same order as File Explorer, checked in `like_file_explorer`
pub fn sort<T: std::borrow::Borrow<Item>>(l: &mut [T], by: By, down: bool) {
    let turn = |o: Ordering| if down { o.reverse() } else { o };
    // As Windows wants them, once and not for every comparison
    let k: Vec<[Vec<u16>; 2]> = l.iter().map(|i| { let i: &Item = i.borrow(); [wide(&i.name), if by == By::Kind { wide(&kind_text(i)) } else { vec![] }] }).collect();
    let order = ordered(l.len(), |x, y| {
        let (a, b): (&Item, &Item) = (l[x].borrow(), l[y].borrow());
        let ([an, ak], [bn, bk]) = (&k[x], &k[y]);
        // Folders first, or last when descending. Sorted by type they are always first.
        let first = b.dir.cmp(&a.dir);
        let first = if by == By::Kind { first } else { turn(first) };
        // Explorer compares whole seconds
        let o = match by { By::Name => natural(an, bn), By::Time => (a.time / 10_000_000).cmp(&(b.time / 10_000_000)), By::Kind => natural(ak, bk), By::Size if a.dir => Ordering::Equal, By::Size => a.size.cmp(&b.size) };
        // Ties: by name, ascending in both directions
        first.then(turn(o)).then_with(|| natural(an, bn))
    });
    put(l, order);
}

/// Local date as a day number
fn day(t: u64) -> i64 {
    unsafe {
        let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() { return 0; }
        days(&l)
    }
}
fn days(s: &SYSTEMTIME) -> i64 { let mut f = FILETIME::default(); let _ = unsafe { SystemTimeToFileTime(s, &mut f) }; (((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 864_000_000_000) as i64 }
/// Explorer's date groups. `now`: day number, weekday, day of the month, month count.
fn since(d: i64, month: i64, (today, week, dom, this): (i64, i64, i64, i64)) -> (i64, &'static str) {
    let ago = today - d;
    if ago < 0 { (0, "In the future") } else if ago == 0 { (1, "Today") } else if ago == 1 { (2, "Yesterday") } else if ago <= week { (3, "Earlier this week") } else if ago <= week + 7 { (4, "Last week") }
    else if ago < dom { (5, "Earlier this month") } else if month == this - 1 { (6, "Last month") } else if month / 12 == this / 12 { (7, "Earlier this year") } else { (8, "A long time ago") }
}
/// Groups a sorted list. Returns names and counts.
pub fn group(l: &mut Vec<Rc<Item>>, by: By, down: bool) -> Vec<(String, usize)> {
    let n = unsafe { GetLocalTime() };
    let now = (days(&n), (n.wDayOfWeek as i64 + 6) % 7, n.wDay as i64, n.wYear as i64 * 12 + n.wMonth as i64 - 1);
    let of = |i: &Item| -> (i64, String) {
        match by {
            By::Time => { let d = day(i.time); let s = date(d); let (r, t) = since(d, s.wYear as i64 * 12 + s.wMonth as i64 - 1, now); (-r, t.into()) } // the newest is the largest
            By::Name => { let c = i.name.chars().next().map(|c| c.to_ascii_uppercase()).unwrap_or(' '); let (r, t) = match c { '0'..='9' => (0, "0 \u{2013} 9"), 'A'..='H' => (1, "A \u{2013} H"), 'I'..='P' => (2, "I \u{2013} P"), 'Q'..='Z' => (3, "Q \u{2013} Z"), _ => (4, "Other") }; (r, t.into()) }
            By::Kind => (0, kind_text(i).to_string()),
            By::Size => { let (r, t) = if i.dir { (7, "Folders") } else { match i.size { 0 => (0, "Empty"), 1..=16_384 => (1, "Tiny"), 16_385..=1_048_576 => (2, "Small"), 1_048_577..=134_217_728 => (3, "Medium"), 134_217_729..=1_073_741_824 => (4, "Large"), 1_073_741_825..=4_294_967_296 => (5, "Huge"), _ => (6, "Gigantic") } }; (r, t.into()) }
        }
    };
    let mut k: Vec<((i64, String), Rc<Item>)> = l.drain(..).map(|i| (of(&i), i)).collect();
    // Stable, keeps the order within a group
    let order = ordered(k.len(), |a, b| { let ((ar, at), (br, bt)) = (&k[a].0, &k[b].0); let o = ar.cmp(br).then_with(|| if at == bt { Ordering::Equal } else { natural(&wide(at), &wide(bt)) }); if down { o.reverse() } else { o } });
    put(&mut k, order);
    let mut out: Vec<(String, usize)> = vec![];
    for ((_, t), i) in k { match out.last_mut() { Some(g) if g.0 == t => g.1 += 1, _ => out.push((t, 1)) } l.push(i); }
    out
}
fn date(days: i64) -> SYSTEMTIME { let t = days.max(0) as u64 * 864_000_000_000; let mut s = SYSTEMTIME::default(); let _ = unsafe { FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s) }; s }

fn take(p: windows::core::Result<PWSTR>) -> String { p.map(|p| unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }
/// Needs COM
pub fn bin() -> Vec<Item> {
    // Original location and deletion time
    const FROM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871), pid: 2 };
    const WHEN: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871), pid: 3 };
    let mut l = vec![];
    unsafe {
        let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) else { return l };
        let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return l };
        loop {
            let mut got = [const { None }; 32];
            let mut n = 0;
            let _ = e.Next(&mut got, Some(&mut n));
            if n == 0 { break; }
            for i in got.into_iter().flatten() {
                let Ok(i) = i.cast::<IShellItem2>() else { continue };
                let t = i.GetFileTime(&WHEN).unwrap_or_default();
                let path = PathBuf::from(take(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)));
                // Windows 11 26300 gives the whole path here
                let name = take(i.GetDisplayName(SIGDN_NORMALDISPLAY));
                let name = name.rsplit('\\').next().unwrap_or(&name).to_string();
                l.push(Item { tint: 0, name, dir: path.is_dir(), size: i.GetUInt64(&PKEY_Size).unwrap_or(0), time: (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64, hidden: false, from: take(i.GetString(&FROM)), path });
            }
        }
    }
    l
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive { pub path: PathBuf, pub name: String, pub free: u64, pub all: u64, pub stick: bool }
/// May block on a sleeping disk or a network drive, so not on the UI thread
pub fn drives() -> Vec<Drive> { drives_with(true).0 }
/// Without `far` those of servers are left out, and it says whether there are any
pub fn drives_with(far: bool) -> (Vec<Drive>, bool) {
    let (bits, mut left) = (unsafe { GetLogicalDrives() }, false);
    let l = (0..26).filter(|n| bits & 1 << n != 0).filter_map(|n| unsafe {
        let letter = (b'A' + n as u8) as char;
        let root = HSTRING::from(format!("{letter}:\\"));
        let kind = GetDriveTypeW(&root);
        if kind == 4 && !far { left = true; return None; }
        let (mut free, mut all, mut name) = (0, 0, [0u16; 64]);
        // Skip empty card readers
        GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut all), None).ok()?;
        let _ = GetVolumeInformationW(&root, Some(&mut name), None, None, None, None);
        let label = String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(0)]);
        // GetDriveType: 2 removable, 4 network, 5 optical
        let label = if !label.is_empty() { label } else { match kind { 2 => "USB drive", 4 => "Network drive", 5 => "Disc", _ => "Local disk" }.into() };
        Some(Drive { path: format!("{letter}:\\").into(), name: format!("{label} ({letter}:)"), free, all, stick: kind == 2 })
    }).collect();
    (l, left)
}
/// The file is only at a provider such as OneDrive, and reading it would fetch it. From its attributes.
pub fn cloud(a: u32) -> bool { a & (FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0) != 0 }

pub fn known(id: &GUID) -> Option<PathBuf> { let p = take(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }); (!p.is_empty()).then(|| p.into()) }
pub fn usual() -> Vec<(PathBuf, &'static str, u8)> {
    [(FOLDERID_Desktop, "\u{E8FC}", 1), (FOLDERID_Downloads, "\u{E896}", 1), (FOLDERID_Documents, "\u{E8A5}", 1), (FOLDERID_Pictures, "\u{E8B9}", 2), (FOLDERID_Music, "\u{E8D6}", 2), (FOLDERID_Videos, "\u{E714}", 2)].iter().filter_map(|(id, s, g)| Some((known(id)?, *s, *g))).filter(|p| p.0.is_dir()).collect()
}
pub fn target(p: &Path) -> Option<PathBuf> { let t = take(unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(p), None).and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath)) }); (!t.is_empty()).then(|| t.into()) }
pub fn taken(p: &Path) -> Option<String> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_Photo_DateTaken;
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(p), None).ok()?;
        let f = i.GetFileTime(&PKEY_Photo_DateTaken).ok()?;
        let (mut u, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        FileTimeToSystemTime(&f, &mut u).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &u, &mut s).ok()?;
        Some(format!("{:04}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay))
    }
}
pub fn size_text(n: u64) -> String {
    let mut v = n as f64;
    // Three digits and never rounded up, as in File Explorer
    let cut = |v: f64, by: f64| (v * by).floor() / by;
    for u in ["bytes", "KB", "MB", "GB", "TB"] { if v < 1000.0 || u == "TB" { return if u == "bytes" { if n == 1 { "1 byte".into() } else { format!("{n} bytes") } } else if v < 10.0 { format!("{:.2} {u}", cut(v, 100.0)) } else if v < 100.0 { format!("{:.1} {u}", cut(v, 10.0)) } else { format!("{:.0} {u}", v.floor()) }; } v /= 1024.0; }
    String::new()
}
/// "Today, 14:05", "Yesterday, 09:12", "12/3/2026, 18:40", as this PC writes dates
pub fn time_text(t: u64) -> String {
    if t == 0 { return String::new(); }
    unsafe {
        let (mut u, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut s).is_err() { return String::new(); }
        let cut = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
        let (mut b, mut d) = ([0u16; 40], [0u16; 60]);
        let n = GetTimeFormatEx(None, TIME_NOSECONDS, Some(&s), None, Some(&mut b));
        let time = cut(&b, n);
        let now = GetLocalTime();
        let day = |s: &SYSTEMTIME| { let mut f = FILETIME::default(); let _ = SystemTimeToFileTime(&SYSTEMTIME { wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0, ..*s }, &mut f); ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 864_000_000_000 };
        let date = match day(&now).checked_sub(day(&s)) { Some(0) => "Today".into(), Some(1) => "Yesterday".into(), _ => { let n = GetDateFormatEx(None, DATE_SHORTDATE, Some(&s), None, Some(&mut d), None); cut(&d, n) } };
        format!("{date}, {time}")
    }
}
thread_local!(static KINDS: RefCell<HashMap<String, Rc<str>>> = RefCell::default());
/// What the viewer opens from here is not called after another program: "MP3 audio", not "MP3 Audio File (VLC)". Windows itself has a name and an icon for the pictures in `KNOWN`.
pub fn viewed(e: &str) -> Option<Kind> {
    const KNOWN: [&str; 11] = ["jpg", "jpeg", "jpe", "jfif", "png", "gif", "bmp", "tif", "tiff", "ico", "dds"];
    if KNOWN.contains(&e) || !crate::config::cfg().on("files_viewer") { None } else { crate::viewer::by_ending(e) }
}
/// Windows only knows the id of a class when its program is gone, such as "VLC.mp3"
fn named(said: &str, e: &str) -> String { if !said.is_empty() && (said.contains(' ') || !said.contains('.')) { said.into() } else if e.is_empty() { "File".into() } else { format!("{} File", e.to_uppercase()) } }
/// The names are read again, for a changed option or default app
pub fn forget() { KINDS.with_borrow_mut(HashMap::clear); }
/// "PNG file". Cached per extension.
pub fn kind_text(i: &Item) -> Rc<str> {
    let e = if i.dir { "\\".into() } else { i.ext() };
    if let Some(k) = KINDS.with_borrow(|k| k.get(&e).cloned()) { return k; }
    if let Some(k) = viewed(&e) { let t: Rc<str> = format!("{} {}", e.to_uppercase(), match k { Kind::Music => "audio", Kind::Video => "video", Kind::Picture => "image" }).into(); KINDS.with_borrow_mut(|k| k.insert(e, t.clone())); return t; }
    let mut f = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(&HSTRING::from(if i.dir { "x".into() } else { format!("x.{e}") }), if i.dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL }, Some(&mut f), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES); }
    let t = unsafe { PCWSTR(f.szTypeName.as_ptr()).to_string() }.unwrap_or_default();
    let t: Rc<str> = named(&t, if i.dir { "" } else { &e }).into();
    KINDS.with_borrow_mut(|k| k.insert(e, t.clone()));
    t
}
/// Recursive size in bytes. Stops when `on` returns false.
pub fn weigh(p: &Path, on: &dyn Fn() -> bool) -> u64 { let (mut n, mut todo) = (0, vec![p.to_path_buf()]); while let Some(d) = todo.pop() { if !on() { break; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if let Ok(m) = e.metadata() { if m.is_dir() { todo.push(e.path()); } else { n += m.len(); } } } } n }

#[cfg(test)]
mod tests {
    use super::*;
    fn f(name: &str, dir: bool, size: u64) -> Item { Item { name: name.into(), path: name.into(), dir, size, ..Default::default() } }
    #[test]
    fn folders_know_how_they_are_shown() {
        for v in VIEWS { for b in ORDERS { for d in [false, true] { for g in [false, true] { assert_eq!(heard(&told((v.0, b.0, d, g))), Some((v.0, b.0, d, g))); } } } }
        for bad in ["", "list", "list name", "pink name up", "list pink up"] { assert_eq!(heard(bad), None, "{bad}"); }
        if let Some(p) = known(&FOLDERID_Screenshots) { assert_eq!(usually(&Place::Dir(p), See::Details), (See::Large, By::Time, true, true)); }
        assert_eq!(usually(&Place::Dir(known(&FOLDERID_Downloads).unwrap()), See::Details), (See::Details, By::Time, true, true));
        assert_eq!(usually(&Place::Dir(known(&FOLDERID_Downloads).unwrap().join("pack")), See::Tiles), (See::Tiles, By::Time, true, true), "what is in it as well");
        assert_eq!(usually(&Place::Dir(r"C:\Windows".into()), See::Tiles), (See::Tiles, By::Name, false, false));
        crate::config::set_for_test("files_order", "new");
        assert_eq!(usually(&Place::Dir(r"C:\Windows".into()), See::Tiles), (See::Tiles, By::Time, true, false));
        for v in VIEWS { assert!(crate::config::option("files_view").is_some_and(|o| crate::config::valid(o, v.1))); }
    }
    #[test]
    fn groups_are_those_of_file_explorer() {
        // Thursday, 25 December
        let now = (1000, 3, 25, 2026 * 12 + 11);
        for (ago, month, want) in [(-1, 11, "In the future"), (0, 11, "Today"), (1, 11, "Yesterday"), (2, 11, "Earlier this week"), (3, 11, "Earlier this week"), (4, 11, "Last week"), (10, 11, "Last week"), (11, 11, "Earlier this month"), (24, 11, "Earlier this month"), (25, 10, "Last month"), (60, 9, "Earlier this year"), (400, -1, "A long time ago")] { assert_eq!(since(1000 - ago, 2026 * 12 + month, now).1, want, "{ago} days ago"); }
        let f = |n: &str, dir: bool, size: u64| Rc::new(Item { name: n.into(), path: n.into(), dir, size, ..Default::default() });
        let names = |l: &[Rc<Item>]| l.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        let mut l = vec![f("Zoo", true, 0), f("1.txt", false, 5), f("ant.txt", false, 2_000_000), f("bee.txt", false, 0), f("rat.txt", false, 9)];
        assert_eq!(group(&mut l, By::Name, false), [("0 \u{2013} 9".to_string(), 1), ("A \u{2013} H".into(), 2), ("Q \u{2013} Z".into(), 2)]);
        assert_eq!(names(&l), "1.txt ant.txt bee.txt Zoo rat.txt");
        assert_eq!(group(&mut l, By::Size, true).iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["Folders", "Medium", "Tiny", "Empty"]);
        assert!(group(&mut vec![], By::Time, true).is_empty());
    }
    /// Neither blank nor called after a program that is gone
    #[test]
    fn music_is_called_music() {
        for (said, e, want) in [("VLC.mp3", "mp3", "MP3 File"), ("", "xyz", "XYZ File"), ("", "", "File"), ("JPEG image", "jpg", "JPEG image"), ("Paint.NET Image", "pdn", "Paint.NET Image"), ("Dateiordner", "", "Dateiordner")] { assert_eq!(named(said, e), want); }
        for (on, mp3, mp4, webp) in [("on", Some("MP3 audio"), Some("MP4 video"), Some("WEBP image")), ("off", None, None, None)] {
            crate::config::set_for_test("files_viewer", on);
            forget();
            for (n, want) in [("Gone.MP3", mp3), ("clip.mp4", mp4), ("a.webp", webp)] { let t = kind_text(&f(n, false, 1)); assert!(want.is_none_or(|w| *t == *w) && (t.contains(' ') || !t.contains('.')), "{n} {on}: {t}"); }
            assert!(viewed("jpg").is_none() && viewed("txt").is_none() && viewed("").is_none());
        }
    }
    #[test]
    fn shortcuts_have_no_ending() {
        let f = |n: &str| Item { name: n.into(), path: n.into(), ..Default::default() };
        for ext in [true, false] { assert_eq!([f("Discord.lnk").shown(ext), f("Site.url").shown(ext), f("a.b.LNK").shown(ext)], ["Discord", "Site", "a.b"]); }
        assert_eq!([f("x.txt").shown(true), f("x.txt").shown(false)], ["x.txt", "x"]);
        assert_eq!([&*f("photo-\u{202E}gpj.exe").label(true), &*f("\u{5E9}\u{5DC}\u{5D5}\u{5DD}.txt").label(true)], ["photo-\u{FFFD}gpj.exe", "\u{5E9}\u{5DC}\u{5D5}\u{5DD}.txt"], "names that are written from the right by themselves stay");
    }
    /// A folder with these names ended the program: the order of Windows goes in circles there
    #[test]
    fn an_order_that_contradicts_itself() {
        let turns = |l: [&str; 3]| (0..3).all(|n| natural(&wide(l[n]), &wide(l[(n + 1) % 3])) == Ordering::Less);
        let circle = ["6.z", "22(\u{BEB}0a", "\u{B2}\u{663}\u{BD}15"];
        assert!(turns(circle), "Windows has mended it, then this can go");
        let mut d = crate::monkey::Dice(77);
        for _ in 0..40 {
            let mut l: Vec<Item> = (0..700).map(|n| f(&(0..1 + d.roll(5)).map(|_| d.one(&['0', '1', '2', '9', 'a', 'z', '-', '\'', '.', '\u{B2}', '\u{BD}', '\u{663}', '\u{BEB}'])).collect::<String>(), n % 5 == 0, n as u64)).collect();
            let mut before: Vec<String> = l.iter().map(|i| i.name.clone()).collect();
            for by in [By::Name, By::Kind, By::Size] { sort(&mut l, by, d.roll(2) == 0); let mut r = l.iter().cloned().map(Rc::new).collect(); group(&mut r, by, true); assert_eq!(r.len(), 700); }
            let mut after: Vec<String> = l.into_iter().map(|i| i.name).collect();
            before.sort(); after.sort();
            assert_eq!(before, after, "nothing is lost");
        }
        // As good as the one of Rust where that one works
        let nums: Vec<usize> = (0..999).map(|_| d.roll(300)).collect();
        let (mut a, mut b) = (nums.iter().copied().enumerate().collect::<Vec<_>>(), nums.iter().copied().enumerate().collect::<Vec<_>>());
        let o = ordered(a.len(), |x, y| nums[x].cmp(&nums[y]));
        put(&mut a, o);
        b.sort_by_key(|x| x.1);
        assert_eq!(a, b);
    }
    #[test]
    fn order() {
        let mut l = vec![f("a10.txt", false, 5), f("a2.txt", false, 9), f("z", true, 0), f("B.png", false, 1), f("c", true, 0)];
        let names = |l: &[Item]| l.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        sort(&mut l, By::Name, false);
        assert_eq!(names(&l), "c z a2.txt a10.txt B.png");
        sort(&mut l, By::Size, true);
        assert_eq!(names(&l), "a2.txt a10.txt B.png c z");
        // All types mixed, newest first
        for (n, t) in [("a10.txt", 3), ("a2.txt", 1), ("z", 9), ("B.png", 2), ("c", 1)] { l.iter_mut().find(|i| i.name == n).unwrap().time = t * 10_000_000; }
        l.push(Item { time: 30_500_000, ..f("a.zip", false, 0) });
        sort(&mut l, By::Time, true);
        assert_eq!(names(&l), "a.zip a10.txt B.png a2.txt z c");
        sort(&mut l, By::Time, false);
        assert_eq!(names(&l), "c z a2.txt B.png a.zip a10.txt");
        sort(&mut l, By::Kind, true);
        assert!(names(&l).starts_with("c z a2.txt a10.txt"), "folders first, then the types from Z to A: {}", names(&l));
    }
    /// Compares every order with a hidden, real Explorer view of the same folder
    #[test]
    #[ignore = "asks File Explorer, which takes some seconds"]
    fn like_file_explorer() {
        use windows::{Win32::{System::Com::*, UI::WindowsAndMessaging::*}, core::w};
        crate::monkey::apart("explorerorder");
        let d = std::env::temp_dir().join(format!("hyper-order-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let start = std::time::SystemTime::now();
        // Two of them differ only below a second
        for (n, dir, size, ago) in [("beta.txt", false, 50, 600), ("Alpha.png", false, 10, 240), ("folder b", true, 0, 360), ("gamma.txt", false, 50, 5), ("folder a", true, 0, 720), ("delta10.zip", false, 9000, 480), ("delta2.zip", false, 20, 4800), ("same.b", false, 7, 1080), ("same.a", false, 7, 1080), ("omega.mp3", false, 0, 48_000), ("tune.flac", false, 200_000, 90), ("noending", false, 3, 100_000), ("old folder", true, 0, 47_000), ("Zeta.TXT", false, 2_000_000, 1)] {
            let p = d.join(n);
            if dir { std::fs::create_dir(&p).unwrap(); } else { std::fs::write(&p, vec![b'x'; size]).unwrap(); }
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::File::options().write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(&p).unwrap().set_modified(start - std::time::Duration::from_secs(ago * 60)).unwrap();
        }
        let mut wrong = vec![];
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 900, 700, None, None, None, None).unwrap();
            let b: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER).unwrap();
            b.Initialize(h, &RECT { left: 0, top: 0, right: 880, bottom: 660 }, Some(&FOLDERSETTINGS { ViewMode: FVM_DETAILS.0 as u32, fFlags: 0 })).unwrap();
            b.SetOptions(EBO_NOPERSISTVIEWSTATE | EBO_NOTRAVELLOG | EBO_NOBORDER).unwrap();
            b.BrowseToObject(&SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(d.as_path()), None).unwrap(), 0).unwrap();
            crate::monkey::pump(1500);
            let v: IFolderView2 = b.GetCurrentView().unwrap();
            for (by, key) in [(By::Name, PKEY_ItemNameDisplay), (By::Time, PKEY_DateModified), (By::Kind, PKEY_ItemTypeText), (By::Size, PKEY_Size)] { for down in [false, true] { for groups in [false, true] {
                v.SetGroupBy(if groups { &key } else { &PKEY_Null }, !down).unwrap();
                v.SetSortColumns(&[SORTCOLUMN { propkey: key, direction: if down { SORT_DESCENDING } else { SORT_ASCENDING } }]).unwrap();
                crate::monkey::pump(300);
                // Music has a name of our own there, "MP3 audio", and the column is sorted by what it shows
                let same = |n: &String| by != By::Kind || !(n.ends_with(".mp3") || n.ends_with(".flac"));
                let theirs: Vec<String> = (0..v.ItemCount(SVGIO_ALLVIEW).unwrap()).map(|n| take(v.GetItem::<IShellItem>(n).unwrap().GetDisplayName(SIGDN_PARENTRELATIVEPARSING))).filter(same).collect();
                let mut l: Vec<Rc<Item>> = read(&d).unwrap().into_iter().map(Rc::new).collect();
                sort(&mut l, by, down);
                if groups { group(&mut l, by, down); }
                let ours: Vec<String> = l.iter().map(|i| i.name.clone()).filter(same).collect();
                if ours != theirs { wrong.push(format!("{by:?}, down {down}, groups {groups}\n  theirs {theirs:?}\n  ours   {ours:?}")); }
            } } }
            let _ = b.Destroy();
            let _ = DestroyWindow(h);
        }
        std::fs::remove_dir_all(&d).unwrap();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    #[test]
    fn texts() {
        assert_eq!(size_text(1), "1 byte");
        assert_eq!([0, 999, 1536, 43_110, 593_000, 6_900_000, 5_000_000_000].map(size_text), ["0 bytes", "999 bytes", "1.50 KB", "42.0 KB", "579 KB", "6.58 MB", "4.65 GB"]);
        assert_eq!([f("a.tar.gz", false, 0).shown(false), f(".gitignore", false, 0).shown(false), f("x.y", true, 0).shown(false)], ["a.tar", ".gitignore", "x.y"]);
        assert_eq!([Place::Dir(r"C:\".into()).title(), Place::Dir(r"C:\Users\a".into()).title()], ["C:", "a"]);
    }
}
