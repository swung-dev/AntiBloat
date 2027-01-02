//! Newer drivers. For graphics cards of NVIDIA their own list of drivers is asked, for everything else in the PC Windows Update, which has drivers of every maker, signed by Microsoft.
//! Nothing is asked and nothing is loaded before somebody presses a button on the page "Drivers" or "Graphics". What needs administrator rights is a start of its own that takes one path or one number and checks everything again.
use super::{composer, net::{self, Stop}, procs, reg::{self, Raw, Root}, system};
use crate::{debloat::{engine, journal}, fox::signed};
use std::{fs::OpenOptions, io::{Read, Write}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{
    Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::*}, Foundation::*, Networking::NetworkListManager::*, Storage::FileSystem::GetDiskFreeSpaceExW, System::{Com::*, Power::*, Threading::CREATE_NO_WINDOW, Time::SystemTimeToFileTime, UpdateAgent::*}},
    core::{HSTRING, Interface, PCWSTR, w},
};

/// Followed by the path of a package of NVIDIA
const INSTALL: &str = "--driver-install";
/// Followed by the numbers of updates, with commas between them
const UPDATE: &str = "--driver-update";
/// They run with administrator rights
pub const WORDS: [&str; 2] = [INSTALL, UPDATE];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Maker { Nvidia, Amd, Intel, /** The card of a virtual machine */ Virtual, Other }
impl Maker {
    /// `id`: how Windows names the device, such as PCI\VEN_10DE&DEV_1F82
    fn of(id: &str) -> Maker {
        let id = id.to_ascii_uppercase();
        if id.starts_with("VMBUS") { return Maker::Virtual; }
        match id.split_once("VEN_").and_then(|v| v.1.get(..4)).unwrap_or("") { "10DE" => Maker::Nvidia, "1002" | "1022" => Maker::Amd, "8086" => Maker::Intel, "15AD" | "80EE" | "1AF4" | "1B36" | "1234" | "1414" | "5853" => Maker::Virtual, _ => Maker::Other }
    }
    /// The page where the maker has drivers
    pub fn page(self) -> Option<(&'static str, &'static str)> { match self { Maker::Nvidia => Some(("NVIDIA", "https://www.nvidia.com/en-us/drivers/")), Maker::Amd => Some(("AMD", "https://www.amd.com/en/support/download/drivers.html")), Maker::Intel => Some(("Intel", "https://www.intel.com/content/www/us/en/support/products/80939/graphics.html")), _ => None } }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Card { pub name: String, pub maker: Maker, /** As Windows counts, such as 32.0.16.2147 */ pub version: String, /** FILETIME */ pub date: u64, /** Who has made the driver */ pub by: String, /** All names under which a driver can know it, in capitals */ ids: Vec<String> }
impl Card {
    /// Windows shows a picture with its own simple driver
    pub fn bare(&self) -> bool { self.by.eq_ignore_ascii_case("Microsoft") || self.version.is_empty() }
    /// The version as its maker writes it
    pub fn says(&self) -> String { if self.maker == Maker::Nvidia && !self.bare() { nvidia(&self.version).unwrap_or(self.version.clone()) } else { self.version.clone() } }
    /// Made more than two years before `now`, a FILETIME
    pub fn old(&self, now: u64) -> bool { self.date > 0 && self.date + 2 * 365 * 864_000_000_000 < now }
    /// DEV_1F82
    fn device(&self) -> Option<&str> { self.ids.first()?.split('&').find(|p| p.starts_with("DEV_") && p.len() == 8) }
}
/// 32.0.16.2147 is NVIDIA's 621.47
fn nvidia(version: &str) -> Option<String> { if version.split('.').count() != 4 { return None; } let d: String = version.rsplitn(3, '.').take(2).collect::<Vec<_>>().into_iter().rev().map(|p| format!("{p:0>4}")).collect(); let d = d.get(d.len().checked_sub(5)?..)?; d.bytes().all(|b| b.is_ascii_digit()).then(|| format!("{}.{}", &d[..3], &d[3..])) }
/// Numbers between points, to compare them
fn numbers(v: &str) -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() }

fn ask(dev: u32, key: &DEVPROPKEY) -> Vec<u8> {
    let (mut kind, mut n) = (DEVPROPTYPE(0), 0);
    unsafe {
        let _ = CM_Get_DevNode_PropertyW(dev, key, &mut kind, None, &mut n, 0);
        let mut b = vec![0u8; n as usize];
        if n == 0 || CM_Get_DevNode_PropertyW(dev, key, &mut kind, Some(b.as_mut_ptr()), &mut n, 0) != CR_SUCCESS { return vec![]; }
        b
    }
}
fn list(b: &[u8]) -> Vec<String> { String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).split('\0').filter(|s| !s.is_empty()).map(String::from).collect() }
/// The cards that are in this PC now
pub fn cards() -> Vec<Card> { present(w!("{4d36e968-e325-11ce-bfc1-08002be10318}")) }
/// Network, Bluetooth and sound, as far as their makers have made the driver. The oldest comes first.
pub fn parts() -> Vec<Card> {
    let mut l: Vec<Card> = [w!("{4d36e972-e325-11ce-bfc1-08002be10318}"), w!("{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}"), w!("{4d36e96c-e325-11ce-bfc1-08002be10318}")].into_iter().flat_map(present).filter(|c| !c.bare()).collect();
    l.sort_by(|a, b| (a.date, &a.name).cmp(&(b.date, &b.name)));
    l.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    l
}
/// What is in this PC now of one class of devices. What a program has made up is left out.
fn present(class: PCWSTR) -> Vec<Card> {
    let how = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut n = 0;
    let mut b = vec![];
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut n, class, how) != CR_SUCCESS { return vec![]; }
        b.resize(n as usize, 0u16);
        if CM_Get_Device_ID_ListW(class, &mut b, how) != CR_SUCCESS { return vec![]; }
    }
    String::from_utf16_lossy(&b).split('\0').filter(|id| !id.is_empty() && !id.starts_with("ROOT\\") && !id.starts_with("SWD\\")).filter_map(|id| {
        let mut dev = 0;
        if unsafe { CM_Locate_DevNodeW(&mut dev, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS { return None; }
        let one = |k: &DEVPROPKEY| list(&ask(dev, k)).into_iter().next();
        let ids = [DEVPKEY_Device_HardwareIds, DEVPKEY_Device_CompatibleIds].iter().flat_map(|k| list(&ask(dev, k))).map(|s| s.to_uppercase()).collect();
        Some(Card { name: one(&DEVPKEY_Device_FriendlyName).or_else(|| one(&DEVPKEY_Device_DeviceDesc)).unwrap_or_else(|| "A device without a name".into()), maker: Maker::of(id), version: one(&DEVPKEY_Device_DriverVersion).unwrap_or_default(), date: ask(dev, &DEVPKEY_Device_DriverDate).try_into().map_or(0, u64::from_le_bytes), by: one(&DEVPKEY_Device_DriverProvider).unwrap_or_default(), ids })
    }).collect()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Offer { pub version: String, pub date: String, /** Bytes, 0: nobody says */ pub size: u64, pub from: From }
#[derive(Clone, PartialEq, Debug)]
pub enum From { Nvidia { url: String, /** What is new in it */ notes: String }, Windows { id: String, /** Text that has to be accepted first, empty if there is none */ licence: String } }
#[derive(Clone, PartialEq, Debug)]
pub enum Found { /** Who was asked, and what they have */ Newest(&'static str, String), New(Offer), /** Nobody could say, and why */ Not(String) }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Kind { Driver, /** Of the maker, beside the driver. It can bring a program along */ Addition, /** For the board itself. That is left to Windows */ Firmware }
/// What Windows Update has for a part that is no graphics card
#[derive(Clone, PartialEq, Debug)]
pub struct Other { pub id: String, pub name: String, pub by: String, pub kind: Kind, pub offer: Offer }

// NVIDIA

/// Name, number and the group it is in, from a list of NVIDIA
fn values(xml: &str) -> Vec<(String, u32, u32)> {
    let inside = |s: &str, a: &str, b: &str| s.split_once(a).and_then(|r| r.1.split_once(b)).map(|r| r.0.trim().to_string());
    xml.split("<LookupValue ").skip(1).filter_map(|e| Some((inside(e, "<Name>", "</Name>")?.replace("&amp;", "&"), inside(e, "<Value>", "</Value>")?.parse().ok()?, inside(e, "ParentID=\"", "\"").and_then(|p| p.parse().ok()).unwrap_or(0)))).collect()
}
/// The same card has the same name, whoever writes it
fn plain(name: &str) -> String { let n = name.to_lowercase().replace("nvidia ", "").replace("(tm)", "").replace("(r)", ""); n.trim().trim_end_matches(" with max-q design").trim().to_string() }
/// Group and number of a card. Cards of notebooks and of other PCs can have the same name. `notebook`: this PC is one
fn product(name: &str, products: &[(String, u32, u32)], groups: &[(String, u32, u32)], notebook: bool) -> Option<(u32, u32)> {
    let (name, group) = (plain(name), |n: u32| groups.iter().find(|g| g.1 == n).map_or("", |g| g.0.as_str()));
    let mut l: Vec<_> = products.iter().filter(|p| plain(&p.0) == name).collect();
    // Other packages, for servers and machines without a screen
    if l.len() > 1 { l.retain(|p| !["Blade", "RTX-Series", "Tesla", "Data Center"].iter().any(|b| group(p.2).contains(b))); }
    l.iter().find(|p| group(p.2).contains("(Notebook") == notebook).or(l.first()).map(|p| (p.2, p.1))
}
/// What NVIDIA has for a card
#[derive(serde::Deserialize)]
struct Answer { #[serde(rename = "IDS", default)] ids: Vec<Entry> }
#[derive(serde::Deserialize)]
struct Entry { #[serde(rename = "downloadInfo")] info: Info }
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Info { version: String, #[serde(default)] release_date_time: String, #[serde(rename = "DownloadURL")] url: String, #[serde(rename = "DownloadURLFileSize", default)] size: String, #[serde(rename = "DetailsURL", default)] notes: String }
fn answer(b: &[u8]) -> Result<Option<Offer>, String> {
    let odd = || "NVIDIA has answered with something unknown".to_string();
    let a: Answer = serde_json::from_slice(b).map_err(|_| odd())?;
    let Some(i) = a.ids.into_iter().next().map(|e| e.info) else { return Ok(None) };
    // It becomes the name of a file
    if i.version.len() > 8 || !i.version.contains('.') || !i.version.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return Err(odd()); }
    Ok(Some(Offer { version: i.version, date: day(&i.release_date_time), size: bytes(&i.size).ok_or_else(odd)?, from: From::Nvidia { url: i.url, notes: if i.notes.starts_with("https://www.nvidia.com/") { i.notes } else { String::new() } } }))
}
/// A day as this PC writes it, from a FILETIME
pub fn date_text(t: u64) -> String { let s = crate::files::list::time_text(t); let d = s.rsplit_once(", ").map_or(s.as_str(), |d| d.0); if matches!(d, "Today" | "Yesterday") { d.to_lowercase() } else { d.into() } }
/// "Tue Dec 01, 2026" as this PC writes it. Noon, so that it is the same day everywhere.
fn day(s: &str) -> String {
    let p: Vec<&str> = s.split([' ', ',']).filter(|p| !p.is_empty()).collect();
    let [_, month, day, year] = p[..] else { return String::new() };
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == month).map_or(0, |n| n as u16 + 1);
    let (t, mut f) = (SYSTEMTIME { wYear: year.parse().unwrap_or(0), wMonth: month, wDay: day.parse().unwrap_or(0), wHour: 12, ..Default::default() }, FILETIME::default());
    if unsafe { SystemTimeToFileTime(&t, &mut f) }.is_ok() { date_text((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) } else { String::new() }
}
/// "1.04 GB"
fn bytes(s: &str) -> Option<u64> { let (n, unit) = s.trim().split_once(' ')?; let n: f64 = n.parse().ok()?; let one = match unit { "GB" => 1e9, "MB" => 1e6, _ => return None }; (n > 0.0).then_some((n * one).round() as u64) }
/// So much a size of NVIDIA can be rounded down
const ROUNDED: u64 = 5_100_000;
const LISTS: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=";
/// `None`: NVIDIA does not know this card
fn of_nvidia(card: &Card, notebook: bool, eleven: bool, ask: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Option<Offer>, String> {
    let read = |n: u32| ask(&format!("{LISTS}{n}")).map(|b| values(&String::from_utf8_lossy(&b)));
    let Some((group, number)) = product(&card.name, &read(3)?, &read(2)?, notebook) else { return Ok(None) };
    answer(&ask(&format!("https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psfid={group}&pfid={number}&osID={}&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&qnf=0&sort1=0&numberOfResults=1", if eleven { 135 } else { 57 }))?)
}
fn notebook() -> bool { [PlatformRoleMobile, PlatformRoleSlate].contains(&unsafe { PowerDeterminePlatformRoleEx(POWER_PLATFORM_ROLE_V2) }) }

// Windows Update

/// A driver of Windows Update, with what is needed to know whether it is one for us
#[derive(Clone, PartialEq, Debug, Default)]
struct Update { id: String, title: String, /** What it is for, and who has made it */ model: String, by: String, class: String, hardware: String, /** Days since 1899 */ date: f64, size: u64, /** Not accepted on this PC yet */ licence: String }
/// The driver that Windows has for this card, if it is newer than the one that is installed
fn fitting<'a>(card: &Card, l: &'a [Update]) -> Option<&'a Update> {
    let is = |u: &Update| (days(card.date), numbers(&card.version)) < (u.date as i64, numbers(&version(&u.title)));
    l.iter().filter(|u| is_card(u) && card.ids.contains(&u.hardware.to_uppercase()) && (card.bare() || is(u))).max_by_key(|u| (u.date as i64, numbers(&version(&u.title))))
}
/// Windows Update has names of its own for most classes, such as "OtherHardware" for a mouse. The title has the one that Windows uses.
fn says_it_is(u: &Update, class: &str) -> bool { u.class.eq_ignore_ascii_case(class) || u.title.split(' ').any(|w| w.eq_ignore_ascii_case(class)) }
fn sits_at(u: &Update, bus: &str) -> bool { u.hardware.get(..bus.len()).is_some_and(|b| b.eq_ignore_ascii_case(bus)) }
/// Not a screen: that can have the word in its name too
fn is_card(u: &Update) -> bool { sits_at(u, r"PCI\") && (says_it_is(u, "Display") || u.class.eq_ignore_ascii_case("Video")) }
fn kind(u: &Update) -> Kind { if sits_at(u, r"UEFI\") || says_it_is(u, "Firmware") { Kind::Firmware } else if says_it_is(u, "Extension") || says_it_is(u, "SoftwareComponent") { Kind::Addition } else { Kind::Driver } }
fn offer(u: &Update) -> Offer { Offer { version: version(&u.title), date: date(u.date), size: u.size, from: From::Windows { id: u.id.clone(), licence: u.licence.clone() } } }
/// Everything but graphics cards, which are compared with what is installed
fn others(l: &[Update]) -> Vec<Other> {
    let mut o: Vec<Other> = l.iter().filter(|u| !is_card(u)).map(|u| Other { id: u.id.clone(), name: if u.model.is_empty() { u.title.clone() } else { u.model.clone() }, by: u.by.clone(), kind: kind(u), offer: offer(u) }).collect();
    o.sort_by(|a, b| a.kind.partial_cmp(&b.kind).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name)));
    o
}
/// FILETIME as days since 1899, as Windows Update counts
fn days(t: u64) -> i64 { (t / 864_000_000_000) as i64 - 109_205 }
/// "Intel Corporation - Display - 31.0.101.5592"
fn version(title: &str) -> String { title.split([' ', '(', ')', ',']).find(|p| p.split('.').count() == 4 && p.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))).unwrap_or("").into() }
fn date(days: f64) -> String { date_text(((days as i64 + 109_205).max(0) as u64) * 864_000_000_000 + 432_000_000_000) }
const DRIVERS: &str = "(IsInstalled=0 and IsHidden=0 and Type='Driver') or (IsInstalled=0 and IsHidden=0 and Type='Driver' and DeploymentAction='OptionalInstallation')";
/// Asks Microsoft, through Windows. It takes half a minute or more. Needs COM.
fn search() -> Result<Vec<(Update, IUpdate)>, String> {
    let text = |b: windows::core::BSTR| String::from_utf16_lossy(&b);
    let go = || -> windows::core::Result<Vec<(Update, IUpdate)>> { unsafe {
        let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        s.SetClientApplicationID(&"Hyper-Suite".into())?;
        let r = s.CreateUpdateSearcher()?.Search(&DRIVERS.into())?.Updates()?;
        Ok((0..r.Count()?).filter_map(|n| {
            let u = r.get_Item(n).ok()?;
            let d: IWindowsDriverUpdate = u.cast().ok()?;
            let size = u.MaxDownloadSize().map_or(0, |s| s.Anonymous2.Lo64 / 10u64.pow(s.Anonymous1.Anonymous.scale.min(19) as u32));
            Some((Update { id: text(u.Identity().ok()?.UpdateID().ok()?), title: text(u.Title().ok()?), model: d.DriverModel().map(text).unwrap_or_default(), by: d.DriverProvider().map(text).unwrap_or_default(), class: text(d.DriverClass().ok()?), hardware: text(d.DriverHardwareID().ok()?), date: d.DriverVerDate().unwrap_or(0.0), size, licence: if u.EulaAccepted().is_ok_and(|a| a.as_bool()) { String::new() } else { u.EulaText().map(text).unwrap_or_default() } }, u))
        }).collect())
    } };
    go().map_err(|e| said(e.code().0 as u32))
}
fn updates() -> Result<Vec<Update>, String> { search().map(|l| l.into_iter().map(|u| u.0).collect()) }
/// Messages of Windows Update are numbers to most people. These are the ones that happen.
fn said(code: u32) -> String {
    match code {
        0x8024402C | 0x80072EE7 | 0x80072EFD | 0x80072EFE | 0x80072EE2 | 0x8024401C | 0x80240438 | 0x8024402F | 0x80072F8F => "Windows Update cannot be reached. Is there a connection to the internet?".into(),
        0x8024002E | 0x80240044 | 0x80070005 => "Windows Update is not allowed on this PC by a rule of its administrator".into(),
        0x80070422 | 0x8024001E => "The service Windows Update is switched off on this PC".into(),
        0x80240016 => "Windows is installing something else right now. Try again when that is done".into(),
        n => format!("Windows Update did not answer, error {n:X}"),
    }
}
const RULES: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
/// Why Windows Update has no drivers here, as far as it is written down
fn closed(read: &dyn Fn(&str, &str) -> Option<Raw>) -> Option<String> {
    let on = |path: &str, name: &str| read(path, name).and_then(|v| v.as_dword()) == Some(1);
    let au = format!(r"{RULES}\AU");
    Some(if on(RULES, "DisableWindowsUpdateAccess") || on(RULES, "DoNotConnectToWindowsUpdateInternetLocations") { "A rule on this PC forbids Windows Update".into() }
        else if on(&au, "UseWUServer") { "This PC gets its updates from the server of an organisation, and that decides about drivers".into() }
        else if on(RULES, "ExcludeWUDriversInQualityUpdate") { "Drivers are switched off for Windows Update on this PC. If you did that here, it stands on the page Debloat as \"Stop drivers from Windows Update\"".into() }
        else if read(r"SYSTEM\CurrentControlSet\Services\wuauserv", "Start").and_then(|v| v.as_dword()) == Some(4) { said(0x80070422) }
        else { return None })
}
/// Written like 2026-12-31T00:00:00Z
fn paused(read: &dyn Fn(&str, &str) -> Option<Raw>, now: &str) -> bool { read(r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings", "PauseUpdatesExpiryTime").and_then(|v| v.as_text()).is_some_and(|t| t.as_str() > now) }

// Both together

const PAUSED: &str = "Windows Update has nothing newer, but updates are paused on this PC, so it may be holding something back";
/// The PC, as far as the question is concerned
struct Pc { notebook: bool, eleven: bool, /** NVIDIA's list is only for the usual Windows on the usual processors */ usual: bool, paused: bool, closed: Option<String> }
impl Pc {
    fn this() -> Pc {
        let read = |p: &str, n: &str| reg::read(Root::Machine, p, n);
        let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
        Pc { notebook: notebook(), eleven: crate::debloat::facts::build() >= 22000, usual: cfg!(target_arch = "x86_64") && procs::open(std::process::id(), windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|p| p.arch() == "x64") && reg::string(Root::Machine, r"SYSTEM\CurrentControlSet\Control\ProductOptions", "ProductType").is_none_or(|t| t == "WinNT"), paused: paused(&read, &format!("{:04}-{:02}-{:02}T{:02}", t.wYear, t.wMonth, t.wDay, t.wHour)), closed: closed(&read) }
    }
}
fn find(cards: &[Card], pc: &Pc, web: &dyn Fn(&str) -> Result<Vec<u8>, String>, windows: &dyn Fn() -> Result<Vec<Update>, String>) -> Vec<Found> {
    let mut updates = None;
    cards.iter().map(|c| {
        if c.maker == Maker::Virtual { return Found::Not("This is the card of a virtual machine. Its driver comes with the program that runs the machine".into()); }
        if c.maker == Maker::Nvidia && pc.usual { match of_nvidia(c, pc.notebook, pc.eleven, web) {
            Err(e) => return Found::Not(e),
            Ok(Some(o)) => return if c.bare() || numbers(&c.says()) < numbers(&o.version) { Found::New(o) } else { Found::Newest("NVIDIA", if o.date.is_empty() { o.version } else { format!("{} from {}", o.version, o.date) }) },
            // Cards that are too old or too special for the list
            Ok(None) => {}
        } }
        if let Some(why) = &pc.closed { return Found::Not(why.clone()); }
        match updates.get_or_insert_with(windows) {
            Err(e) => Found::Not(e.clone()),
            Ok(l) => match fitting(c, l) {
                Some(u) => Found::New(offer(u)),
                None if c.maker == Maker::Nvidia && !pc.usual => Found::Not("Only Windows Update was asked, and it has nothing newer. NVIDIA's list is for Windows 10 and 11 on the usual processors. Its page has drivers for servers and others".into()),
                None if pc.paused => Found::Not(PAUSED.into()),
                None => Found::Newest("Windows Update", String::new()),
            },
        }
    }).collect()
}

// What the page shows

#[derive(Clone, PartialEq, Debug)]
pub enum Work { Looking, /** Of this card. Bytes, bytes in all, bytes in a second */ Loading(usize, u64, u64, f64), /** Of this card, and how far it is, see `STEPS` */ Installing(usize, u8), /** These updates for other parts, and how far it is */ Adding(Vec<String>, u8) }
#[derive(Clone, Default)]
pub struct State { pub cards: Vec<Card>, /** One answer for each card */ pub found: Vec<Found>, /** What Windows Update has for the other parts of the PC. `None`: nobody has asked yet */ pub rest: Option<Result<Vec<Other>, String>>, pub work: Option<Work>, /** Good news or bad news */ pub said: Option<(bool, String)> }
static NOW: Mutex<State> = Mutex::new(State { cards: Vec::new(), found: Vec::new(), rest: None, work: None, said: None });
static STOP: AtomicBool = AtomicBool::new(false);
fn now() -> MutexGuard<'static, State> { NOW.lock().unwrap_or_else(|e| e.into_inner()) }
/// For the page. The cards are read again, unless something is at work.
pub fn state() -> State {
    // A test that has put answers in keeps them, whatever another one reads
    let still = { let s = now(); s.work.is_some() || crate::DRY && !s.found.is_empty() };
    if !still { let c = cards(); let mut s = now(); if s.cards.len() != c.len() { s.found.clear(); } s.cards = c; }
    now().clone()
}
pub fn works() -> bool { now().work.is_some() }
/// Does one thing at a time, on a thread
fn begin(work: Work, f: impl FnOnce() + Send + 'static) {
    { let mut s = now(); if s.work.is_some() { return; } (s.work, s.said) = (Some(work), None); }
    STOP.store(false, SeqCst);
    std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } f(); now().work = None; });
}
pub fn look() {
    begin(Work::Looking, || {
        let c = cards();
        let found = find(&c, &Pc::this(), &|url| net::graphics(url, 8 << 20), &updates);
        let mut s = now();
        (s.cards, s.found) = (c, found);
    });
}
/// For every part of the PC. Windows Update is asked once.
pub fn look_all() {
    begin(Work::Looking, || {
        let (c, pc) = (cards(), Pc::this());
        let all = pc.closed.clone().map_or_else(updates, Err);
        let found = find(&c, &pc, &|url| net::graphics(url, 8 << 20), &|| all.clone());
        let rest = all.map(|l| others(&l)).and_then(|l| if l.is_empty() && pc.paused { Err(PAUSED.into()) } else { Ok(l) });
        let mut s = now();
        (s.cards, s.found, s.rest) = (c, found, Some(rest));
    });
}
/// Of our own folder, and nothing else is in there
fn folder() -> PathBuf { if crate::DRY { return std::env::temp_dir().join(format!("hyper-drivers-{}", std::process::id())); } PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Hyper Desktop\Driver") }
fn file(o: &Offer) -> PathBuf { folder().join(format!("{}.exe", o.version)) }
/// The package is here, and how much of it if the line was cut
pub fn ready(o: &Offer) -> bool { file(o).is_file() }
pub fn part(o: &Offer) -> u64 { net::part(&file(o)) }
/// Bytes in the folder, also from an earlier time
pub fn left() -> u64 { std::fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum() }
pub fn delete() { if !works() { let _ = std::fs::remove_dir_all(folder()); } }
pub fn stop() { STOP.store(true, SeqCst); }
/// Whether what is loaded counts
pub fn metered() -> bool { let mut c = 0; unsafe { CoCreateInstance::<_, INetworkCostManager>(&NetworkListManager, None, CLSCTX_INPROC_SERVER).and_then(|m| m.GetCost(&mut c, std::ptr::null())) }.is_ok() && c as i32 & (NLM_CONNECTION_COST_FIXED.0 | NLM_CONNECTION_COST_VARIABLE.0 | NLM_CONNECTION_COST_OVERDATALIMIT.0 | NLM_CONNECTION_COST_ROAMING.0) != 0 }
/// More than any package has
const MOST: u64 = 2_000_000_000;
/// Loads the package of NVIDIA
pub fn load(card: usize) {
    let Some(Found::New(o)) = now().found.get(card).cloned() else { return };
    let From::Nvidia { url, .. } = o.from.clone() else { return };
    begin(Work::Loading(card, 0, o.size, 0.0), move || {
        let to = file(&o);
        // Only one package at a time
        if !to.is_file() && net::part(&to) == 0 { let _ = std::fs::remove_dir_all(folder()); }
        let _ = std::fs::create_dir_all(folder());
        let (t, mut first, mut told) = (Instant::now(), None, Instant::now());
        // Unpacked it is three times as large, and Windows keeps a copy of it
        let r = net::graphics_file(&url, &to, (o.size + ROUNDED).min(MOST), o.size * 5, &mut |at, size| {
            let from = *first.get_or_insert(at);
            if at == from || told.elapsed() > Duration::from_millis(250) { told = Instant::now(); now().work = Some(Work::Loading(card, at, size, (at - from) as f64 / t.elapsed().as_secs_f64().max(0.5))); }
            !STOP.load(SeqCst)
        });
        let r = match r { Ok(()) if !signed::by(&to, NVIDIA) => { net::forget(&to); Some((false, "What arrived is not signed by NVIDIA, so it was deleted.".into())) } Ok(()) => None, Err(Stop::Cancelled) => Some((true, "Cancelled. Nothing of it is left on the disk.".into())), Err(Stop::Cut(e)) => Some((false, format!("{e}. What has arrived is kept, and you can go on from there."))), Err(Stop::Failed(e)) => Some((false, format!("{e}."))) };
        if !to.is_file() && net::part(&to) == 0 { let _ = std::fs::remove_dir_all(folder()); }
        now().said = r;
    });
}
/// Only the driver can be installed if Windows' own tar reads this kind of package. Windows 10 has one that does not.
pub fn unpacks() -> bool { static CAN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| Command::new(system("tar.exe")).arg("--version").creation_flags(CREATE_NO_WINDOW.0).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("liblzma"))); *CAN }
/// The installer of NVIDIA with all its windows, for a Windows that cannot unpack it. It asks for permission itself.
pub fn open(card: usize) { if let Some(Found::New(o)) = now().found.get(card) && ready(o) { super::start(&file(o).to_string_lossy(), ""); } }

/// How far the start with administrator rights is, as the page says it
pub const STEPS: [&str; 6] = ["Windows asks for your permission", "Checking the package", "Making a restore point", "Unpacking the driver", "Installing. The screen flickers now, and can be black for some seconds", "Windows Update is downloading and installing it"];
/// With all this one start is over
const LONGEST: Duration = Duration::from_secs(60 * 60);
/// Asks for administrator rights once. `on` hears how far that start is, and its exit code comes back.
fn raised(args: &str, on: &dyn Fn(u8)) -> Result<i32, String> {
    let p = composer::raise(args)?;
    let t = Instant::now();
    loop {
        if let Some(code) = composer::answer(&p, 1) { return Ok(code); }
        if t.elapsed() > LONGEST { return Ok(AT_WORK); }
        if let Some(n) = std::fs::read(place().join(STEP)).ok().and_then(|b| b.first().map(|b| b.wrapping_sub(b'0'))).filter(|n| (*n as usize) < STEPS.len()) { on(n); }
    }
}
/// Installs the driver of a card. The question before that belongs to the page.
pub fn install(card: usize) {
    let (o, c) = { let s = now(); match (s.found.get(card), s.cards.get(card)) { (Some(Found::New(o)), Some(c)) => (o.clone(), c.clone()), _ => return } };
    begin(Work::Installing(card, 0), move || {
        let args = match &o.from { From::Nvidia { .. } => format!("{INSTALL} \"{}\"", file(&o).display()), From::Windows { id, .. } => format!("{UPDATE} {id}") };
        let r = raised(&args, &|n| {
            now().work = Some(Work::Installing(card, n));
            // It has a copy of its own by now, and the room is needed
            if n > 1 { net::forget(&file(&o)); }
        });
        let c2 = cards();
        let is = c2.iter().find(|x| x.ids == c.ids).map_or(String::new(), Card::says);
        // Declined, or another run was at work: the package can be used once more
        if r.as_ref().is_ok_and(|c| !matches!(*c, NO_RIGHTS | NO_FOLDER | BUSY)) { let _ = std::fs::remove_dir_all(folder()); }
        let said = match r { Err(e) => (false, e), Ok(code) => told(code, &o.version, &is) };
        let mut s = now();
        if said.0 && let Some(f) = s.found.get_mut(card) { *f = Found::Newest(if matches!(o.from, From::Nvidia { .. }) { "NVIDIA" } else { "Windows Update" }, o.version.clone()); }
        (s.cards, s.said) = (c2, Some(said));
    });
}

/// Installs these updates for other parts, with one question of Windows for all of them
pub fn add(ids: Vec<String>) {
    if ids.is_empty() { return; }
    begin(Work::Adding(ids.clone(), 0), move || {
        let r = raised(&format!("{UPDATE} {}", ids.join(",")), &|n| now().work = Some(Work::Adding(ids.clone(), n)));
        let (code, said) = match r { Err(e) => (NO_RIGHTS, (false, e)), Ok(code) => (code, added(code, ids.len())) };
        let mut s = now();
        // Some may be in and some not: only a new question to Windows Update knows
        if code & !NO_POINT == REFUSED { s.rest = None; }
        if said.0 && let Some(Ok(l)) = &mut s.rest { l.retain(|o| !ids.contains(&o.id)); }
        s.said = Some(said);
    });
}
fn added(code: i32, n: usize) -> (bool, String) {
    let (point, one) = (if code & NO_POINT != 0 { " There is no restore point, Windows did not make one." } else { "" }, if n == 1 { "The driver is".to_string() } else { format!("{n} drivers are") });
    match code & !NO_POINT {
        DONE => (true, format!("{one} installed.{point}")),
        RESTART => (true, format!("{one} installed. Restart the PC to use {}.{point}", if n == 1 { "it" } else { "all of them" })),
        REFUSED => (false, format!("Windows Update could not install {}. Check again to see what is left.{point}", if n == 1 { "the driver" } else { "all of them" })),
        code => (false, says(code).into()),
    }
}

// The part with administrator rights. Its exit code says what has happened.

const DONE: i32 = 0;
const NO_RIGHTS: i32 = 2;
const NO_FOLDER: i32 = 3;
const BUSY: i32 = 4;
const NO_FILE: i32 = 5;
const NOT_THEIRS: i32 = 6;
const NO_ROOM: i32 = 7;
const NOT_UNPACKED: i32 = 8;
const NOT_FOR_IT: i32 = 9;
const NOT_NEWER: i32 = 10;
const REFUSED: i32 = 11;
const NOT_OFFERED: i32 = 12;
const NOT_LOADED: i32 = 13;
const RESTART: i32 = 14;
const AT_WORK: i32 = 15;
/// Beside the others: there is no restore point
const NO_POINT: i32 = 64;
const SAYS: [(i32, &str); 14] = [
    (NO_RIGHTS, "Windows gave no administrator rights. Nothing was changed."), (NO_FOLDER, "The folder of Hyper-Suite in ProgramData could not be made safe. Nothing was changed."), (BUSY, "Another run of Hyper-Suite is still at work. Try again when it is done."),
    (NO_FILE, "The package could not be read. Nothing was changed."), (NOT_THEIRS, "The package is not signed by NVIDIA. Nothing was changed."), (NO_ROOM, "There is not enough free space to unpack the driver. Nothing was changed."), (NOT_UNPACKED, "The package could not be unpacked. Nothing was changed."),
    (NOT_FOR_IT, "This package is not for a card of this PC. Nothing was changed."), (NOT_NEWER, "The package is not newer than the driver that is installed. Nothing was changed."), (REFUSED, "The installer ended with an error."), (NOT_OFFERED, "Windows Update does not offer this driver any more. Nothing was changed."), (NOT_LOADED, "Windows Update could not download the driver. Nothing was changed."),
    (RESTART, "The driver is installed and is used after the next restart of the PC."), (AT_WORK, "The installer has been running for more than an hour. Look for its window, and wait for it before you restart the PC."),
];
/// What is true now. `wanted`: the version that was to be installed. `is`: the one that Windows uses.
fn told(code: i32, wanted: &str, is: &str) -> (bool, String) {
    let (point, code) = (if code & NO_POINT != 0 { " There is no restore point, Windows did not make one." } else { "" }, code & !NO_POINT);
    if code == RESTART { return (true, format!("{}{point}", says(code))); }
    // Whatever the installer said, this is what counts
    if matches!(code, DONE | REFUSED | AT_WORK) && !wanted.is_empty() && wanted == is { return (true, format!("Driver {is} is installed and in use.{point} If something looks odd, restart the PC once.")); }
    if code == DONE { return (false, format!("The installer says it is done, but Windows still uses {}. Restart the PC and look again.", if is.is_empty() { "no driver of the maker" } else { is })); }
    (false, if code == REFUSED { format!("{} Windows uses driver {is}.{point}", says(code)) } else { says(code).into() })
}
fn says(code: i32) -> &'static str { SAYS.iter().find(|s| s.0 == code).map_or("The start with administrator rights ended without an answer. Look at the version above.", |s| s.1) }

const NVIDIA: &str = "NVIDIA Corporation";
/// Only administrators can write there, and it is gone when it is over
fn place() -> PathBuf { journal::folder().join("driver") }
/// How far it is, for the page
const STEP: &str = "step";
fn step(n: u8) { let _ = std::fs::write(place().join(STEP), [b'0' + n]); }
pub fn elevated(word: &str, what: &str) -> i32 {
    if crate::DRY || !engine::is_admin() { return NO_RIGHTS; }
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    if engine::folder().is_err() { return NO_FOLDER; }
    let Some(alone) = journal::alone(Duration::from_secs(5)) else { return BUSY };
    let clear = || { let _ = std::fs::remove_dir_all(place()); };
    clear();
    if std::fs::create_dir(place()).is_err() || !engine::trusted(&place()) { return NO_FOLDER; }
    let code = match word { INSTALL => package(Path::new(what)), UPDATE => update(what), _ => Err(NOT_OFFERED) }.unwrap_or_else(|e| e);
    clear();
    drop(alone);
    code
}
/// `NO_POINT` if there is none. Windows can put the old driver back without it as well, in the device manager.
fn point() -> i32 { step(2); engine::restore_point().inspect_err(|e| crate::log(&format!("driver: no restore point, {e}"))).map_or(NO_POINT, |()| 0) }
fn package(from: &Path) -> Result<i32, i32> {
    step(1);
    let (mine, files) = (place().join("package.exe"), place().join("files"));
    copy(from, &mine).map_err(|e| { crate::log(&format!("driver: {e}")); NO_FILE })?;
    // From here on the one in our own folder is used, and nobody can change it
    let held = engine::hold(&mine).map_err(|_| NO_FILE)?;
    if !signed::by(&mine, NVIDIA) { return Err(NOT_THEIRS); }
    let size = held.metadata().map_or(MOST, |m| m.len());
    if free(&place()) < size * 4 { return Err(NO_ROOM); }
    step(3);
    let version = unpack(&mine, &files, &cards())?;
    drop(held);
    let _ = std::fs::remove_file(&mine);
    let setup = files.join("setup.exe");
    let _setup = engine::hold(&setup).map_err(|_| NOT_UNPACKED)?;
    if !engine::trusted(&setup) || !signed::by(&setup, NVIDIA) { return Err(NOT_THEIRS); }
    let point = point();
    step(4);
    let code = Command::new(&setup).args(["-s", "-noreboot", "-noeula", "-nofinish", "-passive"]).current_dir(&files).status().map_err(|_| REFUSED | point)?.code();
    crate::log(&format!("driver: installer of {version} ended with {code:?}"));
    Ok(point | if code == Some(0) { DONE } else { REFUSED })
}
fn free(at: &Path) -> u64 { let mut n = 0; let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(at), Some(&mut n), None, None) }; n }
/// Into a new file, and not more than a package can have
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let f = engine::hold(from).map_err(|e| e.to_string())?;
    if !f.metadata().is_ok_and(|m| m.is_file() && m.len() <= MOST) { return Err("not a package".into()); }
    let mut o = OpenOptions::new().write(true).create_new(true).open(to).map_err(|e| e.to_string())?;
    let (mut f, mut b) = (f.take(MOST), vec![0u8; 1 << 20]);
    loop { let n = f.read(&mut b).map_err(|e| e.to_string())?; if n == 0 { break; } o.write_all(&b[..n]).map_err(|e| e.to_string())?; }
    o.sync_all().map_err(|e| e.to_string())
}
/// The driver itself and its installer. The app of NVIDIA, its sound and its telemetry stay in the package.
const PARTS: [&str; 7] = ["Display.Driver", "NVI2", "MSVCRT", "EULA.txt", "ListDevices.txt", "setup.cfg", "setup.exe"];
/// Unpacks what is needed, and only gives the version back if it is for a card of this PC and newer than what is there
fn unpack(package: &Path, to: &Path, cards: &[Card]) -> Result<String, i32> {
    std::fs::create_dir(to).map_err(|_| NOT_UNPACKED)?;
    let done = Command::new(system("tar.exe")).arg("-xf").arg(package).arg("-C").arg(to).args(PARTS).creation_flags(CREATE_NO_WINDOW.0).output().is_ok_and(|o| { if !o.status.success() { crate::log(&format!("driver: tar: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""))); } o.status.success() });
    if !done || PARTS.iter().any(|p| !to.join(p).exists()) { return Err(NOT_UNPACKED); }
    let read = |n: &str| std::fs::read_to_string(to.join(n)).map_err(|_| NOT_UNPACKED);
    let (devices, plan) = (read("ListDevices.txt")?, read("setup.cfg")?);
    let version = plan.split_once("<setup ").and_then(|s| s.1.split_once('>')).and_then(|s| s.0.split_once("version=\"")).and_then(|s| s.1.split_once('"')).map(|s| s.0.to_string()).ok_or(NOT_UNPACKED)?;
    let mine: Vec<&Card> = cards.iter().filter(|c| c.maker == Maker::Nvidia && c.device().is_some_and(|d| named(&devices, d))).collect();
    if mine.is_empty() { return Err(NOT_FOR_IT); }
    if !mine.iter().any(|c| c.bare() || numbers(&c.says()) < numbers(&version)) { return Err(NOT_NEWER); }
    std::fs::write(to.join("setup.cfg"), without_app(&plan)).map_err(|_| NOT_UNPACKED)?;
    Ok(version)
}
/// A line of the list begins with DEV_1F82, and more can follow
fn named(devices: &str, device: &str) -> bool { devices.lines().any(|l| l.trim_start().strip_prefix(device).is_some_and(|r| r.starts_with([' ', '&', '\t']))) }
/// The installer looks for these three files of the app before it begins, and ends if they are missing
fn without_app(plan: &str) -> String { plan.split_inclusive('\n').filter(|l| !["EulaHtmlFile", "FunctionalConsentFile", "PrivacyPolicyFile"].iter().any(|n| l.trim() == format!("<file name=\"${{{{{n}}}}}\"/>"))).collect() }

/// A display driver has to be a newer one for a card of this PC. For other parts Windows Update has compared already.
fn allowed(u: &Update, all: &[Update], cards: &[Card]) -> bool { if is_card(u) { cards.iter().any(|c| fitting(c, all).is_some_and(|f| f.id == u.id)) } else { kind(u) != Kind::Firmware } }
/// Asks Windows Update once more, and only takes what it still offers
fn update(what: &str) -> Result<i32, i32> {
    let ids: Vec<&str> = what.split(',').collect();
    if ids.len() > 50 || !ids.iter().all(|id| is_id(id)) { return Err(NOT_OFFERED); }
    step(5);
    let l = search().map_err(|e| { crate::log(&format!("driver: {e}")); NOT_OFFERED })?;
    let all: Vec<Update> = l.iter().map(|u| u.0.clone()).collect();
    let cards = cards();
    let wanted: Vec<&IUpdate> = ids.iter().map(|id| l.iter().find(|u| u.0.id.eq_ignore_ascii_case(id)).filter(|u| allowed(&u.0, &all, &cards)).map(|u| &u.1)).collect::<Option<_>>().ok_or(NOT_OFFERED)?;
    let point = point();
    step(5);
    let go = || -> windows::core::Result<i32> { unsafe {
        let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        s.SetClientApplicationID(&"Hyper-Suite".into())?;
        let bag = || -> windows::core::Result<IUpdateCollection> { CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER) };
        let (load, here) = (bag()?, bag()?);
        for u in &wanted {
            // The question on the page has said so, and offered the text
            if !u.EulaAccepted()?.as_bool() { u.AcceptEula()?; }
            if !u.IsDownloaded()?.as_bool() { load.Add(*u)?; }
        }
        if load.Count()? > 0 { let d = s.CreateUpdateDownloader()?; d.SetUpdates(&load)?; d.Download()?; }
        // One that did not arrive does not hold up the others
        for u in &wanted { if u.IsDownloaded()?.as_bool() { here.Add(*u)?; } }
        let n = here.Count()?;
        if n == 0 { return Ok(NOT_LOADED); }
        let i = s.CreateUpdateInstaller()?;
        i.SetUpdates(&here)?;
        if let Ok(i) = i.cast::<IUpdateInstaller2>() { let _ = i.SetForceQuiet(true.into()); }
        let r = i.Install()?;
        let good = (0..n).filter(|k| r.GetUpdateResult(*k).and_then(|r| r.ResultCode()).is_ok_and(|c| matches!(c, OperationResultCode(2) | OperationResultCode(3)))).count();
        crate::log(&format!("driver: {good} of {} from Windows Update are in", wanted.len()));
        Ok(point | if good < wanted.len() { REFUSED } else if r.RebootRequired()?.as_bool() { RESTART } else { DONE })
    } };
    go().map_err(|e| { crate::log(&format!("driver: Windows Update: {}", e.message())); REFUSED | point })
}
fn is_id(s: &str) -> bool { s.len() == 36 && s.bytes().enumerate().all(|(n, b)| if matches!(n, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }) }

/// For the pages
#[cfg(test)]
pub fn card_for_test(name: &str, maker: Maker, version: &str, by: &str) -> Card { Card { name: name.into(), maker, version: version.into(), date: 134_402_976_000_000_000, by: by.into(), ids: vec![] } }

#[cfg(test)]
mod tests {
    use super::*;
    fn card(name: &str, maker: Maker, version: &str, ids: &[&str]) -> Card { Card { ids: ids.iter().map(|s| s.to_string()).collect(), ..card_for_test(name, maker, version, if version.is_empty() { "Microsoft" } else { "Maker" }) } }
    fn gtx() -> Card { card("NVIDIA GeForce GTX 1650", Maker::Nvidia, "32.0.16.2147", &[r"PCI\VEN_10DE&DEV_1F82&SUBSYS_A595174B&REV_A1", r"PCI\VEN_10DE&DEV_1F82&SUBSYS_A595174B", r"PCI\VEN_10DE&DEV_1F82"]) }
    fn arc() -> Card { card("Intel(R) UHD Graphics 730", Maker::Intel, "31.0.101.5186", &[r"PCI\VEN_8086&DEV_4692"]) }
    const HERE: fn() -> Pc = || Pc { notebook: false, eleven: true, usual: true, paused: false, closed: None };
    // As NVIDIA answered on 31 December 2026, without what is not read
    const PRODUCTS: &str = r#"<LookupValueSearch><LookupValues><LookupValue ParentID="115"><Name>GeForce GTX 1650</Name><Value>898</Value></LookupValue><LookupValue ParentID="112"><Name>GeForce GTX 1650 SUPER</Name><Value>911</Value></LookupValue><LookupValue ParentID="112"><Name>GeForce GTX 1650</Name><Value>897</Value></LookupValue><LookupValue ParentID="129"><Name>GeForce RTX 4060 Laptop GPU</Name><Value>1007</Value></LookupValue><LookupValue ParentID="900"><Name>RTX A2000</Name><Value>1</Value></LookupValue><LookupValue ParentID="122"><Name>NVIDIA RTX A2000</Name><Value>2</Value></LookupValue></LookupValues></LookupValueSearch>"#;
    const GROUPS: &str = r#"<LookupValue RequiresProduct="True" ParentID="1" IsSelectLess="False"><Name>GeForce GTX 16 Series (Notebooks)</Name><Value>115</Value></LookupValue><LookupValue RequiresProduct="True" ParentID="1"><Name>GeForce 16 Series</Name><Value>112</Value></LookupValue><LookupValue ParentID="1"><Name>GeForce RTX 40 Series (Notebooks)</Name><Value>129</Value></LookupValue><LookupValue ParentID="7"><Name>RTX-Series</Name><Value>900</Value></LookupValue><LookupValue ParentID="3"><Name>NVIDIA RTX Series</Name><Value>122</Value></LookupValue>"#;
    const NEWEST: &str = r#"{"Success":"1","IDS":[{"downloadInfo":{"Success":"1","ID":"288950","Version":"621.47","ReleaseDateTime":"Tue Dec 01, 2026","DetailsURL":"https://www.nvidia.com/en-us/drivers/details/288950/","DownloadURL":"https://us.download.nvidia.com/Windows/621.47/621.47-desktop-win10-win11-64bit-international-dch-whql.exe","DownloadURLFileSize":"1.04 GB"}}],"Request":[{"pfid":"897"}]}"#;
    fn web(url: &str) -> Result<Vec<u8>, String> { Ok(if url.ends_with("TypeID=3") { PRODUCTS } else if url.ends_with("TypeID=2") { GROUPS } else { assert!(url.starts_with("https://gfwsl.geforce.com/") && url.contains("&psfid=112&pfid=897&osID=135&"), "{url}"); NEWEST }.into()) }
    fn no_windows() -> Result<Vec<Update>, String> { panic!("Windows Update has nothing to do with it") }

    #[test]
    fn knows_the_cards_and_their_versions() {
        for (id, maker) in [(r"PCI\VEN_10DE&DEV_1F82&SUBSYS_A595174B&REV_A1\4&298A6681&0&0008", Maker::Nvidia), (r"pci\ven_1002&dev_73df", Maker::Amd), (r"PCI\VEN_8086&DEV_4692", Maker::Intel), (r"PCI\VEN_15AD&DEV_0405", Maker::Virtual), (r"VMBUS\{DA0A7802}", Maker::Virtual), (r"ACPI\QCOM0D07", Maker::Other), ("", Maker::Other), ("PCI\\VEN_1", Maker::Other)] { assert_eq!(Maker::of(id), maker, "{id}"); }
        for (v, is) in [("32.0.16.2147", Some("621.47")), ("31.0.15.3667", Some("536.67")), ("27.21.14.5671", Some("456.71")), ("32.0.15.0047", Some("500.47")), ("32.0.15.47", Some("500.47")), ("1.2", None), ("", None), ("a.b.c.d", None)] { assert_eq!(nvidia(v).as_deref(), is, "{v}"); }
        assert_eq!((gtx().says(), gtx().device(), arc().says(), gtx().bare(), card("Basic", Maker::Amd, "", &[]).bare()), ("621.47".into(), Some("DEV_1F82"), "31.0.101.5186".into(), false, true));
        assert!(numbers("621.47") < numbers("622.08") && numbers("999.99") < numbers("1000.10") && numbers("31.0.101.5186") < numbers("31.0.101.5592"));
    }
    /// The real cards of this PC. Reads only.
    #[test]
    fn reads_the_cards_of_this_pc() {
        let l = cards();
        for c in &l { println!("{} | {:?} | {} | {} | {}", c.name, c.maker, c.version, c.says(), crate::files::list::time_text(c.date)); assert!(!c.name.is_empty() && !c.ids.is_empty()); assert!(c.bare() || c.date > 0 && c.version.contains('.')); }
        for c in parts() { println!("{} | {} | {} | {}", c.name, c.by, c.version, date_text(c.date)); assert!(!c.name.is_empty() && !c.bare()); }
        println!("notebook {}, tar can {}, metered {}", notebook(), unpacks(), metered());
    }
    #[test]
    fn finds_the_card_in_the_list() {
        let (p, g) = (values(PRODUCTS), values(GROUPS));
        let is = |n: &str, book: bool| product(n, &p, &g, book);
        assert_eq!((is("NVIDIA GeForce GTX 1650", false), is("NVIDIA GeForce GTX 1650", true), is("NVIDIA GeForce GTX 1650 with Max-Q Design", true)), (Some((112, 897)), Some((115, 898)), Some((115, 898))));
        assert_eq!((is("NVIDIA GeForce RTX 4060 Laptop GPU", true), is("NVIDIA GeForce RTX 4060 Laptop GPU", false), is("NVIDIA RTX A2000", false)), (Some((129, 1007)), Some((129, 1007)), Some((122, 2))));
        assert_eq!((is("NVIDIA GeForce GTX 165", false), is("Microsoft Basic Display Adapter", false), is("", false)), (None, None, None));
    }
    #[test]
    fn reads_the_answer_and_nothing_odd() {
        let o = answer(NEWEST.as_bytes()).unwrap().unwrap();
        let first = date_text(134_406_000_000_000_000);
        assert_eq!((o.version.as_str(), o.date.as_str(), o.size), ("621.47", first.as_str(), 1_040_000_000));
        // The real sizes of three packages, and what was said about them
        for (said, real) in [("1.04 GB", 1_035_605_192), ("740.75 MB", 740_751_984), ("816.89 MB", 816_893_384)] { assert!(real <= bytes(said).unwrap() + ROUNDED, "{said}"); }
        assert!(matches!(&o.from, From::Nvidia { url, notes } if url.starts_with("https://us.download.nvidia.com/") && !notes.is_empty()));
        assert_eq!((bytes("740.75 MB"), bytes("0 GB"), bytes("many"), bytes("1 TB"), day("soon"), day("Tue Foo 01, 2026")), (Some(740_750_000), None, None, None, String::new(), String::new()));
        assert_eq!(answer(br#"{"Success":"0","IDS":[]}"#), Ok(None));
        for bad in ["", "<html>", r#"{"IDS":[{}]}"#] { assert!(answer(bad.as_bytes()).is_err(), "{bad}"); }
        // A version becomes the name of a file
        for v in [r"..\\..\\x", "1", "621.47.exe.exe", "a.b"] { assert!(answer(NEWEST.replacen("621.47", v, 1).as_bytes()).is_err(), "{v}"); }
    }
    #[test]
    fn asks_the_right_one_for_each_card() {
        let old = Card { version: "32.0.15.6094".into(), ..gtx() };
        assert_eq!(find(&[gtx()], &HERE(), &web, &no_windows), [Found::Newest("NVIDIA", format!("621.47 from {}", day("Tue Dec 01, 2026")))]);
        assert!(matches!(&find(&[old], &HERE(), &web, &no_windows)[0], Found::New(o) if o.version == "621.47"));
        // Newer than the list: also fine
        assert!(matches!(find(&[Card { version: "32.0.16.2208".into(), ..gtx() }], &HERE(), &web, &no_windows)[0], Found::Newest(..)));
        assert_eq!(find(&[gtx()], &HERE(), &|_| Err("www.nvidia.com cannot be reached".into()), &no_windows), [Found::Not("www.nvidia.com cannot be reached".into())]);
        let u = |id: &str, title: &str, hardware: &str, date: f64| Update { id: id.into(), title: title.into(), class: "Display".into(), hardware: hardware.into(), date, size: 5, licence: "Terms".into(), ..Default::default() };
        let none = |_: &str| -> Result<Vec<u8>, String> { panic!("NVIDIA is not asked") };
        // Two cards, a notebook: each has its own answer, and Windows is asked once
        let asked = std::cell::Cell::new(0);
        let w = || { asked.set(asked.get() + 1); Ok(vec![u("a", "Intel Corporation - Display - 31.0.101.5592", r"pci\ven_8086&dev_4692", 46400.0), u("b", "Intel Corporation - Display - 31.0.101.5333", r"PCI\VEN_8086&DEV_4692", 46350.0), Update { class: "Extension".into(), ..u("c", "Intel - Extension - 99.0.0.0", r"PCI\VEN_8086&DEV_4692", 47000.0) }, u("d", "Intel Corporation - Display - 32.0.101.9999", r"PCI\VEN_8086&DEV_9999", 47000.0)]) };
        let amd = card("AMD Radeon RX 6700 XT", Maker::Amd, "32.0.21045.20006", &[r"PCI\VEN_1002&DEV_73DF"]);
        let l = find(&[arc(), gtx(), amd.clone()], &HERE(), &web, &w);
        assert_eq!((days(arc().date), asked.get()), (46_354, 1), "28 November 2026");
        assert!(matches!(&l[0], Found::New(Offer { version, size: 5, from: From::Windows { id, licence }, .. }) if version == "31.0.101.5592" && id == "a" && licence == "Terms"), "{:?}", l[0]);
        assert_eq!((&l[1], &l[2]), (&Found::Newest("NVIDIA", format!("621.47 from {}", day("Tue Dec 01, 2026"))), &Found::Newest("Windows Update", String::new())));
        // An older one is no news, unless there is no driver at all
        let old = || Ok(vec![u("b", "Intel Corporation - Display - 31.0.101.5000", r"PCI\VEN_8086&DEV_4692", 45000.0)]);
        assert!(matches!(find(&[arc()], &HERE(), &none, &old)[0], Found::Newest(..)) && matches!(find(&[Card { by: "Microsoft".into(), ..arc() }], &HERE(), &none, &old)[0], Found::New(_)));
        // Sentences for the rest
        assert!(matches!(find(&[card("VMware SVGA 3D", Maker::Virtual, "9.0", &[])], &HERE(), &none, &no_windows)[0], Found::Not(_)));
        assert_eq!(find(std::slice::from_ref(&amd), &Pc { closed: Some("no".into()), ..HERE() }, &none, &no_windows), [Found::Not("no".into())]);
        assert!(matches!(&find(std::slice::from_ref(&amd), &Pc { paused: true, ..HERE() }, &none, &old)[0], Found::Not(s) if s.contains("paused")));
        assert_eq!(find(&[amd], &HERE(), &none, &|| Err(said(0x8024402C))), [Found::Not("Windows Update cannot be reached. Is there a connection to the internet?".into())]);
        assert!(matches!(&find(&[gtx()], &Pc { usual: false, ..HERE() }, &none, &old)[0], Found::Not(s) if s.contains("servers")), "a server only asks Windows");
        assert_eq!((version("NVIDIA Display Driver Update (32.0.15.6094)"), version("Something 1.2")), ("32.0.15.6094".into(), String::new()));
        assert!(find(&[], &HERE(), &none, &no_windows).is_empty());
    }
    /// As Windows Update answered on 1 January 2027, and a BIOS
    fn offered() -> Vec<Update> {
        let u = |id: &str, title: &str, model: &str, class: &str, hardware: &str| Update { id: id.into(), title: title.into(), model: model.into(), by: "Maker".into(), class: class.into(), hardware: hardware.into(), date: 46_300.0, size: 5, ..Default::default() };
        vec![u("e", "SteelSeries ApS Extension Driver Update (1.0.19.0)", "SteelSeries GG Extension", "Extension", r"usb\vid_1038&pid_183c"), u("f", "Acer Inc. - Firmware - 5.25.11.10", "Acer System Firmware", "OtherHardware", r"uefi\res_{0}"), u("v", "Microsoft Corporation AudioProcessingObject Driver Update (1.0.4.55794)", "Voice Clarity", "OtherHardware", r"swc\ven_msft&audio_effectpack_voiceclarity"),
            u("s", "SteelSeries ApS - HIDClass - 2.8.0.0", "", "OtherHardware", r"usb\vid_1038&pid_183c&mi_01"), u("d", "Intel Corporation - Display - 31.0.101.5592", "Intel(R) UHD Graphics 730", "Video", r"pci\ven_8086&dev_4692"), u("m", "Dell Display Driver Update (1.0.0.0)", "Dell U2724D", "OtherHardware", r"monitor\del1234")]
    }
    #[test]
    fn sorts_what_is_for_other_parts() {
        let l = others(&offered());
        assert_eq!(l.iter().map(|o| (o.id.as_str(), o.name.as_str(), o.offer.version.as_str(), o.kind)).collect::<Vec<_>>(), [("m", "Dell U2724D", "1.0.0.0", Kind::Driver), ("s", "SteelSeries ApS - HIDClass - 2.8.0.0", "2.8.0.0", Kind::Driver), ("v", "Voice Clarity", "1.0.4.55794", Kind::Driver), ("e", "SteelSeries GG Extension", "1.0.19.0", Kind::Addition), ("f", "Acer System Firmware", "5.25.11.10", Kind::Firmware)]);
        // The part with rights: no BIOS, and a display driver only for a card that is here
        let (all, arc) = (offered(), [Card { date: 0, ..arc() }]);
        let can = |id: &str, cards: &[Card]| allowed(all.iter().find(|u| u.id == id).unwrap(), &all, cards);
        assert!(can("s", &[]) && can("v", &[]) && can("e", &[]) && !can("f", &[]) && can("d", &arc) && !can("d", &[gtx()]));
        for (title, class) in [("Intel Corporation - Display - 31.0.101.5592", "OtherHardware"), ("Intel driver 31.0.101.5592", "Video"), ("Intel driver 31.0.101.5592", "Display")] { assert!(is_card(&Update { title: title.into(), class: class.into(), hardware: r"PCI\VEN_8086".into(), ..Default::default() }), "{title} {class}"); }
    }
    #[test]
    fn says_what_came_of_several() {
        assert_eq!(added(DONE, 1), (true, "The driver is installed.".into()));
        assert_eq!(added(RESTART | NO_POINT, 3), (true, "3 drivers are installed. Restart the PC to use all of them. There is no restore point, Windows did not make one.".into()));
        assert!(!added(REFUSED, 2).0 && added(REFUSED, 2).1.contains("Check again") && !added(NOT_LOADED, 2).0 && !added(-1, 1).0);
        let c = |date: u64| Card { date, ..gtx() };
        const DAY: u64 = 864_000_000_000;
        assert!(c(1000 * DAY).old(1731 * DAY) && !c(1000 * DAY).old(1730 * DAY) && !c(0).old(u64::MAX));
    }
    #[test]
    fn says_why_windows_update_is_closed() {
        let with = |path: &'static str, name: &'static str, v: Raw| closed(&move |p: &str, n: &str| (p == path && n == name).then(|| v.clone()));
        assert_eq!(closed(&|_, _| None), None);
        for (path, name, n, part) in [(RULES, "DisableWindowsUpdateAccess", 1, "forbids"), (r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "UseWUServer", 1, "organisation"), (RULES, "ExcludeWUDriversInQualityUpdate", 1, "Stop drivers from Windows Update"), (r"SYSTEM\CurrentControlSet\Services\wuauserv", "Start", 4, "switched off")] { assert!(with(path, name, Raw::dword(n)).unwrap().contains(part), "{name}"); assert_eq!(with(path, name, Raw::dword(0)), None, "{name}"); }
        // What the page Debloat calls it
        assert!(crate::debloat::catalog::CATALOG.get("updates.drivers").is_some_and(|e| e.title == "Stop drivers from Windows Update"));
        let until = |t: &'static str| paused(&move |_: &str, _: &str| Some(Raw::text(t)), "2026-12-31T07");
        assert!(until("3000-01-01T00:00:00Z") && !until("2026-12-30T00:00:00Z") && !paused(&|_, _| None, "2026-12-31T07"));
        for c in [0x80070422, 0x8024002E, 0x80240016, 0x12345678] { assert!(!said(c).ends_with('.') && said(c).len() > 20); }
    }
    #[test]
    fn says_what_is_true_after_it() {
        assert!(told(DONE, "625.10", "625.10").0 && told(REFUSED, "625.10", "625.10").0, "the version counts, not the word of the installer");
        let (good, text) = told(DONE, "625.10", "621.47");
        assert!(!good && text.contains("621.47") && text.contains("Restart"));
        assert!(told(DONE | NO_POINT, "625.10", "625.10").1.contains("no restore point") && !told(DONE, "625.10", "625.10").1.contains("no restore point"));
        assert!(told(RESTART | NO_POINT, "x", "y").0 && !told(NOT_THEIRS, "625.10", "625.10").0 && !told(-1073741510, "x", "y").0);
        for (n, _) in SAYS { assert!(n > 0 && n < NO_POINT && SAYS.iter().filter(|s| s.0 == n).count() == 1); }
        assert!(is_id("5b7ea7c1-3f0c-4b0e-9d0b-0a6c1b7f0c11") && !is_id("5b7ea7c1-3f0c-4b0e-9d0b-0a6c1b7f0c1") && !is_id("5b7ea7c1-3f0c-4b0e-9d0b-0a6c1b7f0c1'") && !is_id("5b7ea7c1x3f0c-4b0e-9d0b-0a6c1b7f0c11"));
        assert_eq!((elevated(INSTALL, "x"), elevated(UPDATE, "x"), elevated("", "")), (NO_RIGHTS, NO_RIGHTS, NO_RIGHTS), "nothing in a test");
    }
    #[test]
    fn takes_the_files_of_the_app_out() {
        let l = "<files>\r\n\t\t<file name=\"${{EulaHtmlFile}}\"/>\r\n\t\t<file name=\"${{FunctionalConsentFile}}\"/>\r\n\t\t<file name=\"${{PrivacyPolicyFile}}\"/>\r\n\t\t<file name=\"setup.exe\"/>\r\n<string name=\"EulaHtmlFile\" value=\"x\"/>\r\n";
        assert_eq!(without_app(l), "<files>\r\n\t\t<file name=\"setup.exe\"/>\r\n<string name=\"EulaHtmlFile\" value=\"x\"/>\r\n");
        assert_eq!(without_app("a\nb"), "a\nb");
        let devices = "Package\r\n\tDEV_1F82 \"NVIDIA GeForce GTX 1650\"\r\n\tDEV_2420&SUBSYS_1F831043 \"x\"\r\n";
        assert!(named(devices, "DEV_1F82") && named(devices, "DEV_2420") && !named(devices, "DEV_1F83") && !named(devices, "DEV_1F8"));
    }
    #[test]
    fn a_strange_file_is_not_unpacked() {
        let d = std::env::temp_dir().join(format!("hyper-driver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.exe"), b"MZ and nothing else").unwrap();
        assert_eq!(unpack(&d.join("a.exe"), &d.join("files"), &[gtx()]), Err(NOT_UNPACKED));
        assert!(copy(&d.join("a.exe"), &d.join("b.exe")).is_ok() && copy(&d.join("a.exe"), &d.join("b.exe")).is_err(), "never over a file that is there");
        assert!(copy(&d.join("none"), &d.join("c.exe")).is_err() && copy(&d, &d.join("c.exe")).is_err());
        assert!(!signed::by(&d.join("a.exe"), NVIDIA));
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// One thing at a time, every end says something, and nothing stays on the disk that nobody can use
    #[test]
    fn works_on_a_thread_and_says_how_it_ended() {
        let wait = || { let t = Instant::now(); while works() { assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(10)); } now().said.clone() };
        let o = answer(NEWEST.as_bytes()).unwrap().unwrap();
        { let mut s = now(); (s.cards, s.found) = (vec![gtx()], vec![Found::New(o.clone())]); }
        load(0);
        assert!(wait().is_some_and(|s| !s.0 && s.1 == "not in a test.") && left() == 0 && !folder().exists());
        // Nobody has said yes to Windows: the package is still there for the next try
        std::fs::create_dir_all(folder()).unwrap();
        std::fs::write(file(&o), b"package").unwrap();
        assert!(ready(&o) && part(&o) == 0 && left() == 7);
        install(0);
        assert!(wait().is_some_and(|s| !s.0) && ready(&o));
        delete();
        assert!(!ready(&o) && !folder().exists());
        let (go, gone) = (std::sync::Arc::new(AtomicBool::new(false)), std::sync::Arc::new(AtomicBool::new(false)));
        let (a, b) = (go.clone(), gone.clone());
        begin(Work::Looking, move || while !a.load(SeqCst) { std::thread::sleep(Duration::from_millis(5)); });
        begin(Work::Looking, move || b.store(true, SeqCst));
        assert!(works());
        go.store(true, SeqCst);
        wait();
        assert!(!gone.load(SeqCst), "the second one did not begin");
        for n in [5, 99] { load(n); install(n); }
        add(vec![]);
        assert!(!works());
        *now() = State::default();
    }
    /// The real answers for this PC. Asks NVIDIA and Microsoft, changes nothing.
    #[test]
    #[ignore]
    fn asks_for_real() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        net::REAL.store(true, SeqCst);
        let t = Instant::now();
        println!("{:?} in {:?}", find(&cards(), &Pc::this(), &|u| net::graphics(u, 8 << 20), &no_windows), t.elapsed());
        let t = Instant::now();
        let l = search().unwrap();
        for o in others(&l.iter().map(|u| u.0.clone()).collect::<Vec<_>>()) { println!("{:?} {} by {}: {} from {}, {} bytes, licence {}", o.kind, o.name, o.by, o.offer.version, o.offer.date, o.offer.size, matches!(&o.offer.from, From::Windows { licence, .. } if !licence.is_empty())); }
        println!("{} drivers from Windows Update in {:?}, for the cards: {:?}", l.len(), t.elapsed(), cards().iter().map(|c| fitting(c, &l.iter().map(|u| u.0.clone()).collect::<Vec<_>>()).cloned()).collect::<Vec<_>>());
        net::REAL.store(false, SeqCst);
    }
    /// The real server goes on in the middle of a file, and after a cancel nothing is left. Loads some megabytes.
    #[test]
    #[ignore]
    fn goes_on_for_real() {
        net::REAL.store(true, SeqCst);
        let d = std::env::temp_dir().join(format!("hyper-goes-on-{}", std::process::id()));
        std::fs::create_dir_all(d.join("kept")).unwrap();
        let (o, to) = (answer(&net::graphics("https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psfid=112&pfid=897&osID=135&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&qnf=0&sort1=0&numberOfResults=1", 8 << 20).unwrap()).unwrap().unwrap(), d.join("a.exe"));
        let From::Nvidia { url, .. } = &o.from else { panic!() };
        let names = ["a.exe.part", "a.exe.json"];
        let go = |stop: u64| { let mut first = None; let r = net::graphics_file(url, &to, o.size + ROUNDED, 0, &mut |at, all| { first.get_or_insert((at, all)); if at >= stop { for n in names { std::fs::copy(d.join(n), d.join("kept").join(n)).unwrap(); } } at < stop }); (r, first.unwrap()) };
        let (r, (from, all)) = go(5_000_000);
        assert!(r == Err(Stop::Cancelled) && from == 0 && all > 500_000_000 && std::fs::read_dir(&d).unwrap().count() == 1);
        // As if the line had been cut there
        for n in names { std::fs::rename(d.join("kept").join(n), d.join(n)).unwrap(); }
        let have = net::part(&to);
        let (r, first) = go(have + 1_000_000);
        println!("{all} bytes, went on at {have}: {first:?}");
        assert!(r == Err(Stop::Cancelled) && first == (have, all) && have >= 5_000_000);
        std::fs::remove_dir_all(&d).unwrap();
        net::REAL.store(false, SeqCst);
    }
    /// `HYPER_PACKAGE`: a package of NVIDIA. It is unpacked beside itself and never installed.
    #[test]
    #[ignore]
    fn unpacks_a_real_package() {
        let p = PathBuf::from(std::env::var_os("HYPER_PACKAGE").unwrap());
        let (to, t) = (p.with_file_name("files"), Instant::now());
        assert!(signed::by(&p, NVIDIA));
        println!("signature checked in {:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&to);
        assert_eq!(unpack(&p, &to, &cards()), Err(NOT_NEWER), "it is installed already");
        let _ = std::fs::remove_dir_all(&to);
        let old: Vec<Card> = cards().into_iter().map(|c| Card { version: "32.0.15.6094".into(), ..c }).collect();
        let t = Instant::now();
        println!("version {:?} in {:?}", unpack(&p, &to, &old), t.elapsed());
        let plan = std::fs::read_to_string(to.join("setup.cfg")).unwrap();
        assert!(["Eula", "Consent", "Privacy"].iter().all(|n| !plan.lines().any(|l| l.contains("<file name") && l.contains(n))) && plan.contains("<string name=\"EulaHtmlFile\"") && plan.contains("/NVI2.dll\" core") && signed::by(&to.join("setup.exe"), NVIDIA));
        let _ = std::fs::remove_dir_all(&to);
        assert_eq!(unpack(&p, &to, &[arc()]), Err(NOT_FOR_IT));
        std::fs::remove_dir_all(&to).unwrap();
    }
}
