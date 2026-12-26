//! What stands in a folder, on the drives and in the recycle bin.
use std::{cell::RefCell, cmp::Ordering, collections::HashMap, os::windows::fs::MetadataExt, path::{Path, PathBuf}, rc::Rc};
use windows::{
    Win32::{Foundation::*, Globalization::*, Storage::{EnhancedStorage::*, FileSystem::*}, System::{Com::CoTaskMemFree, SystemInformation::GetLocalTime, Time::*}, UI::Shell::*},
    core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, w},
};

#[derive(Clone, PartialEq, Debug)]
pub enum Place { Home, Dir(PathBuf), Bin, /** Everything below a folder that fits a text. */ Find(PathBuf, String) }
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
pub struct Item { pub name: String, pub path: PathBuf, pub dir: bool, pub size: u64, /** Last change, or when it was deleted. */ pub time: u64, pub hidden: bool, /** Where it was before it was deleted, or the folder it was found in. */ pub from: String }
impl Item {
    pub fn ext(&self) -> String { if self.dir { String::new() } else { self.path.extension().or(Path::new(&self.name).extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() } }
    /// A shortcut. Its ending says nothing to anybody, so it is never shown, as in File Explorer.
    pub fn link(&self) -> bool { matches!(self.ext().as_str(), "lnk" | "url" | "pif" | "appref-ms") }
    /// The name as it is shown.
    pub fn shown(&self, ext: bool) -> &str { if self.dir || ext && !self.link() { &self.name } else { self.name.rsplit_once('.').filter(|n| !n.0.is_empty()).map_or(&self.name, |n| n.0) } }
    fn of(path: PathBuf, name: String, m: &std::fs::Metadata) -> Item {
        let a = m.file_attributes();
        // A link to a folder counts as a folder
        Item { dir: a & FILE_ATTRIBUTE_DIRECTORY.0 != 0, hidden: a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0, size: m.file_size(), time: m.last_write_time(), name, path, from: String::new() }
    }
}

pub fn read(p: &Path) -> std::io::Result<Vec<Item>> {
    // On Windows the details come with the names, so this asks nothing more of the disk
    Ok(std::fs::read_dir(p)?.flatten().filter_map(|e| { let m = e.metadata().ok()?; Some(Item::of(e.path(), e.file_name().to_string_lossy().to_string(), &m)) }).collect())
}
pub fn one(p: &Path) -> Option<Item> { let m = std::fs::metadata(p).ok()?; let mut i = Item::of(p.into(), p.file_name()?.to_string_lossy().to_string(), &m); i.from = p.parent()?.to_string_lossy().to_string(); Some(i) }

/// The views File Explorer has, with the size of an icon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum See { Details, List, Tiles, Small, Medium, Large, Huge }
/// From the smallest to the largest: view, word in the settings, name.
pub const VIEWS: [(See, &str, &str); 7] = [(See::Details, "list", "Details"), (See::List, "names", "List"), (See::Tiles, "tiles", "Tiles"), (See::Small, "small", "Small icons"), (See::Medium, "grid", "Medium icons"), (See::Large, "large", "Large icons"), (See::Huge, "huge", "Extra large icons")];
impl See {
    pub fn word(self) -> &'static str { VIEWS.iter().find(|v| v.0 == self).map_or("list", |v| v.1) }
    pub fn of(word: &str) -> Option<See> { VIEWS.iter().find(|v| v.1 == word).map(|v| v.0) }
    pub fn icon(self) -> f32 { match self { See::Details | See::List | See::Small => 16.0, See::Tiles => 34.0, See::Medium => 56.0, See::Large => 96.0, See::Huge => 208.0 } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By { Name, Time, Kind, Size }
const ORDERS: [(By, &str); 4] = [(By::Name, "name"), (By::Time, "time"), (By::Kind, "kind"), (By::Size, "size")];
/// How a folder is shown: view, order, whether that runs downwards, and whether it stands in groups.
pub type Shown = (See, By, bool, bool);
pub fn told((v, b, d, g): Shown) -> String { format!("{} {} {}{}", v.word(), ORDERS.iter().find(|o| o.0 == b).map_or("name", |o| o.1), if d { "down" } else { "up" }, if g { " groups" } else { "" }) }
pub fn heard(s: &str) -> Option<Shown> { let mut w = s.split(' '); Some((See::of(w.next()?)?, w.next().and_then(|b| ORDERS.iter().find(|o| o.1 == b))?.0, w.next()? == "down", w.next() == Some("groups"))) }
/// How a folder is shown until the user changes it. What comes in by itself has the newest on top, and pictures are shown as pictures.
pub fn usually(p: &Place, view: See) -> Shown {
    let is = |d: &Path, ids: &[GUID]| ids.iter().any(|i| known(i).is_some_and(|k| k == d));
    match p {
        Place::Bin => (See::Details, By::Time, true, false),
        Place::Dir(d) if is(d, &[FOLDERID_Screenshots, FOLDERID_CameraRoll]) || ["Captures", "Screen Recordings"].iter().any(|n| d.ends_with(n) && d.parent().is_some_and(|p| is(p, &[FOLDERID_Videos]))) => (See::Large, By::Time, true, true),
        Place::Dir(d) if is(d, &[FOLDERID_Downloads]) => (view, By::Time, true, true),
        Place::Dir(d) if is(d, &[FOLDERID_Pictures, FOLDERID_Videos]) => (See::Large, By::Name, false, false),
        _ => (view, By::Name, false, false),
    }
}
/// "2" before "10", as Windows sorts.
fn natural(a: &str, b: &str) -> Ordering { unsafe { StrCmpLogicalW(&HSTRING::from(a), &HSTRING::from(b)) }.cmp(&0) }
/// Quick for a list that is in order already.
pub fn sort<T: std::borrow::Borrow<Item>>(l: &mut [T], by: By, down: bool) {
    l.sort_by(|a, b| {
        let (a, b): (&Item, &Item) = (a.borrow(), b.borrow());
        // Folders stay on top, whichever way it goes
        let first = b.dir.cmp(&a.dir);
        let o = match by { By::Name => Ordering::Equal, By::Time => a.time.cmp(&b.time), By::Kind => a.ext().cmp(&b.ext()), By::Size => a.size.cmp(&b.size) }.then_with(|| natural(&a.name, &b.name));
        first.then(if down { o.reverse() } else { o })
    });
}

/// Midnight of the day `t` lies in, in the time of the user, counted in days.
fn day(t: u64) -> i64 {
    unsafe {
        let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        if FileTimeToSystemTime(&f, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() { return 0; }
        days(&l)
    }
}
fn days(s: &SYSTEMTIME) -> i64 { let mut f = FILETIME::default(); let _ = unsafe { SystemTimeToFileTime(s, &mut f) }; (((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 864_000_000_000) as i64 }
/// The groups File Explorer makes: how far down they stand, and their name. `now`: today, its weekday from Monday on, its day of the month, and its month counted from the year 0.
fn since(d: i64, month: i64, (today, week, dom, this): (i64, i64, i64, i64)) -> (i64, &'static str) {
    let ago = today - d;
    if ago < 0 { (0, "In the future") } else if ago == 0 { (1, "Today") } else if ago == 1 { (2, "Yesterday") } else if ago <= week { (3, "Earlier this week") } else if ago <= week + 7 { (4, "Last week") }
    else if ago < dom { (5, "Earlier this month") } else if month == this - 1 { (6, "Last month") } else if month / 12 == this / 12 { (7, "Earlier this year") } else { (8, "A long time ago") }
}
/// Puts a sorted list into groups, by what it is sorted by. Gives back their names and how many are in each.
pub fn group(l: &mut Vec<Rc<Item>>, by: By, down: bool) -> Vec<(String, usize)> {
    let n = unsafe { GetLocalTime() };
    let now = (days(&n), (n.wDayOfWeek as i64 + 6) % 7, n.wDay as i64, n.wYear as i64 * 12 + n.wMonth as i64 - 1);
    let of = |i: &Item| -> (i64, String) {
        match by {
            By::Time => { let d = day(i.time); let s = date(d); let (r, t) = since(d, s.wYear as i64 * 12 + s.wMonth as i64 - 1, now); (-r, t.into()) } // the newest is the largest
            By::Name => { let c = i.name.chars().next().map(|c| c.to_ascii_uppercase()).unwrap_or(' '); let (r, t) = match c { '0'..='9' => (0, "0 \u{2013} 9"), 'A'..='H' => (1, "A \u{2013} H"), 'I'..='P' => (2, "I \u{2013} P"), 'Q'..='Z' => (3, "Q \u{2013} Z"), _ => (4, "Other") }; (r, t.into()) }
            By::Kind => (0, kind_text(i).to_string()),
            By::Size => { let (r, t) = if i.dir { (-1, "Folders") } else { match i.size { 0 => (0, "Empty"), 1..=16_384 => (1, "Tiny"), 16_385..=1_048_576 => (2, "Small"), 1_048_577..=134_217_728 => (3, "Medium"), 134_217_729..=1_073_741_824 => (4, "Large"), 1_073_741_825..=4_294_967_296 => (5, "Huge"), _ => (6, "Gigantic") } }; (r, t.into()) }
        }
    };
    let mut k: Vec<((i64, String), Rc<Item>)> = l.drain(..).map(|i| (of(&i), i)).collect();
    // Stable: within a group the order stays
    k.sort_by(|a, b| if down { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
    let mut out: Vec<(String, usize)> = vec![];
    for ((_, t), i) in k { match out.last_mut() { Some(g) if g.0 == t => g.1 += 1, _ => out.push((t, 1)) } l.push(i); }
    out
}
fn date(days: i64) -> SYSTEMTIME { let t = days.max(0) as u64 * 864_000_000_000; let mut s = SYSTEMTIME::default(); let _ = unsafe { FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s) }; s }

fn take(p: windows::core::Result<PWSTR>) -> String { p.map(|p| unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }
/// Needs COM.
pub fn bin() -> Vec<Item> {
    // Where it was, and when it was deleted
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
                l.push(Item { name: take(i.GetDisplayName(SIGDN_NORMALDISPLAY)), dir: path.is_dir(), size: i.GetUInt64(&PKEY_Size).unwrap_or(0), time: (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64, hidden: false, from: take(i.GetString(&FROM)), path });
            }
        }
    }
    l
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive { pub path: PathBuf, pub name: String, pub free: u64, pub all: u64, pub stick: bool }
/// Can wait for a sleeping disk or a server, so not on the thread that draws.
pub fn drives() -> Vec<Drive> {
    let bits = unsafe { GetLogicalDrives() };
    (0..26).filter(|n| bits & 1 << n != 0).filter_map(|n| unsafe {
        let letter = (b'A' + n as u8) as char;
        let root = HSTRING::from(format!("{letter}:\\"));
        let kind = GetDriveTypeW(&root);
        let (mut free, mut all, mut name) = (0, 0, [0u16; 64]);
        // An empty card reader is no drive
        GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut all), None).ok()?;
        let _ = GetVolumeInformationW(&root, Some(&mut name), None, None, None, None);
        let label = String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(0)]);
        // 2 a stick, 4 a server, 5 a disc
        let label = if !label.is_empty() { label } else { match kind { 2 => "USB drive", 4 => "Network drive", 5 => "Disc", _ => "Local disk" }.into() };
        Some(Drive { path: format!("{letter}:\\").into(), name: format!("{label} ({letter}:)"), free, all, stick: kind == 2 })
    }).collect()
}

pub fn known(id: &GUID) -> Option<PathBuf> { let p = take(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }); (!p.is_empty()).then(|| p.into()) }
/// The usual folders, with their signs.
pub fn usual() -> Vec<(PathBuf, &'static str, u8)> {
    [(FOLDERID_Desktop, "\u{E8FC}", 1), (FOLDERID_Downloads, "\u{E896}", 1), (FOLDERID_Documents, "\u{E8A5}", 1), (FOLDERID_Pictures, "\u{E8B9}", 2), (FOLDERID_Music, "\u{E8D6}", 2), (FOLDERID_Videos, "\u{E714}", 2)].iter().filter_map(|(id, s, g)| Some((known(id)?, *s, *g))).filter(|p| p.0.is_dir()).collect()
}
/// Where a link leads.
pub fn target(p: &Path) -> Option<PathBuf> { let t = take(unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(p), None).and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath)) }); (!t.is_empty()).then(|| t.into()) }
pub fn size_text(n: u64) -> String {
    let mut v = n as f64;
    for u in ["bytes", "KB", "MB", "GB", "TB"] { if v < 1000.0 || u == "TB" { return if u == "bytes" { format!("{n} bytes") } else if v < 10.0 { format!("{v:.1} {u}") } else { format!("{v:.0} {u}") }; } v /= 1024.0; }
    String::new()
}
/// "Today, 14:05", "Yesterday, 09:12", "3 Dec 2026, 18:40", in the form of the user's clock.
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
        let date = match day(&now).checked_sub(day(&s)) { Some(0) => "Today".into(), Some(1) => "Yesterday".into(), _ => { let n = GetDateFormatEx(None, ENUM_DATE_FORMATS_FLAGS(0), Some(&s), w!("d MMM yyyy"), Some(&mut d), None); cut(&d, n) } };
        format!("{date}, {time}")
    }
}
thread_local!(static KINDS: RefCell<HashMap<String, Rc<str>>> = RefCell::default());
/// "PNG file", as Windows calls it. Asked once for each ending.
pub fn kind_text(i: &Item) -> Rc<str> {
    if i.dir { return "Folder".into(); }
    let e = i.ext();
    if let Some(k) = KINDS.with_borrow(|k| k.get(&e).cloned()) { return k; }
    let mut f = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(&HSTRING::from(format!("x.{e}")), FILE_ATTRIBUTE_NORMAL, Some(&mut f), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES); }
    let t = unsafe { PCWSTR(f.szTypeName.as_ptr()).to_string() }.unwrap_or_default();
    let t: Rc<str> = if t.is_empty() { "File".into() } else { t.into() };
    KINDS.with_borrow_mut(|k| k.insert(e, t.clone()));
    t
}
/// Bytes in a folder with everything below it. Stops when `on` says no.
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
        assert_eq!(usually(&Place::Dir(r"C:\Windows".into()), See::Tiles), (See::Tiles, By::Name, false, false));
        for v in VIEWS { assert!(crate::config::option("files_view").is_some_and(|o| crate::config::valid(o, v.1))); }
    }
    #[test]
    fn groups_are_those_of_file_explorer() {
        // Thursday, 25 December: the 1000th day, three days after Monday
        let now = (1000, 3, 25, 2026 * 12 + 11);
        for (ago, month, want) in [(-1, 11, "In the future"), (0, 11, "Today"), (1, 11, "Yesterday"), (2, 11, "Earlier this week"), (3, 11, "Earlier this week"), (4, 11, "Last week"), (10, 11, "Last week"), (11, 11, "Earlier this month"), (24, 11, "Earlier this month"), (25, 10, "Last month"), (60, 9, "Earlier this year"), (400, -1, "A long time ago")] { assert_eq!(since(1000 - ago, 2026 * 12 + month, now).1, want, "{ago} days ago"); }
        let f = |n: &str, dir: bool, size: u64| Rc::new(Item { name: n.into(), path: n.into(), dir, size, ..Default::default() });
        let names = |l: &[Rc<Item>]| l.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        let mut l = vec![f("Zoo", true, 0), f("1.txt", false, 5), f("ant.txt", false, 2_000_000), f("bee.txt", false, 0), f("rat.txt", false, 9)];
        assert_eq!(group(&mut l, By::Name, false), [("0 \u{2013} 9".to_string(), 1), ("A \u{2013} H".into(), 2), ("Q \u{2013} Z".into(), 2)]);
        assert_eq!(names(&l), "1.txt ant.txt bee.txt Zoo rat.txt");
        assert_eq!(group(&mut l, By::Size, true).iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["Medium", "Tiny", "Empty", "Folders"]);
        assert!(group(&mut vec![], By::Time, true).is_empty());
    }
    #[test]
    fn shortcuts_have_no_ending() {
        let f = |n: &str| Item { name: n.into(), path: n.into(), ..Default::default() };
        for ext in [true, false] { assert_eq!([f("Discord.lnk").shown(ext), f("Site.url").shown(ext), f("a.b.LNK").shown(ext)], ["Discord", "Site", "a.b"]); }
        assert_eq!([f("x.txt").shown(true), f("x.txt").shown(false)], ["x.txt", "x"]);
    }
    #[test]
    fn order() {
        let mut l = vec![f("a10.txt", false, 5), f("a2.txt", false, 9), f("z", true, 0), f("B.png", false, 1), f("c", true, 0)];
        let names = |l: &[Item]| l.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        sort(&mut l, By::Name, false);
        assert_eq!(names(&l), "c z a2.txt a10.txt B.png");
        sort(&mut l, By::Size, true);
        assert_eq!(names(&l), "z c a2.txt a10.txt B.png");
    }
    #[test]
    fn texts() {
        assert_eq!([size_text(0), size_text(999), size_text(1536), size_text(5_000_000_000)], ["0 bytes", "999 bytes", "1.5 KB", "4.7 GB"]);
        assert_eq!([f("a.tar.gz", false, 0).shown(false), f(".gitignore", false, 0).shown(false), f("x.y", true, 0).shown(false)], ["a.tar", ".gitignore", "x.y"]);
        assert_eq!([Place::Dir(r"C:\".into()).title(), Place::Dir(r"C:\Users\a".into()).title()], ["C:", "a"]);
    }
}
