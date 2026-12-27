//! Who is online: which program is connected where. Addresses are shown as they are and not looked up anywhere.
use super::{data::Proc, table::{self, Cell, Column, Key, Line, Wish}};
use std::{collections::{HashMap, HashSet}, net::{IpAddr, Ipv4Addr, Ipv6Addr}};
use windows::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::{AF_INET, AF_INET6}};

#[derive(Clone, PartialEq, Debug)]
pub struct Link { pub id: u32, pub to: Option<(IpAddr, u16)>, pub own: u16, pub state: u32 }
fn table_of(family: u32) -> Vec<u8> {
    let mut n = 0u32;
    let mut b: Vec<u8> = vec![];
    for _ in 0..4 {
        let r = unsafe { GetExtendedTcpTable(if b.is_empty() { None } else { Some(b.as_mut_ptr() as _) }, &mut n, false, family, TCP_TABLE_OWNER_PID_ALL, 0) };
        if r == 0 { return b; }
        // Others come and go meanwhile, so there is some room to spare
        b = vec![0; n as usize + 4096];
        n = b.len() as u32;
    }
    vec![]
}
pub fn links() -> Vec<Link> {
    let mut l = vec![];
    let port = |p: u32| u16::from_be(p as u16);
    unsafe {
        let b = table_of(AF_INET.0 as u32);
        if b.len() >= 4 { let t = b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID; let first = std::ptr::addr_of!((*t).table) as *const MIB_TCPROW_OWNER_PID; for i in 0..std::ptr::read_unaligned(b.as_ptr() as *const u32) as usize { let r = std::ptr::read_unaligned(first.add(i)); l.push(Link { id: r.dwOwningPid, to: (r.dwState != 2).then(|| (IpAddr::V4(Ipv4Addr::from(r.dwRemoteAddr.to_ne_bytes())), port(r.dwRemotePort))), own: port(r.dwLocalPort), state: r.dwState }); } }
        let b = table_of(AF_INET6.0 as u32);
        if b.len() >= 4 { let t = b.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID; let first = std::ptr::addr_of!((*t).table) as *const MIB_TCP6ROW_OWNER_PID; for i in 0..std::ptr::read_unaligned(b.as_ptr() as *const u32) as usize { let r = std::ptr::read_unaligned(first.add(i)); l.push(Link { id: r.dwOwningPid, to: (r.dwState != 2).then(|| (IpAddr::V6(Ipv6Addr::from(r.ucRemoteAddr)), port(r.dwRemotePort))), own: port(r.dwLocalPort), state: r.dwState }); } }
    }
    l
}
/// How far away an address is.
pub fn place(a: &IpAddr) -> &'static str {
    match a {
        IpAddr::V4(v) if v.is_loopback() || v.is_unspecified() => "This PC",
        IpAddr::V4(v) if v.is_private() || v.is_link_local() || v.octets()[0] == 100 && v.octets()[1] & 0xC0 == 64 => "Your network",
        IpAddr::V6(v) if v.is_loopback() || v.is_unspecified() => "This PC",
        IpAddr::V6(v) => match v.to_ipv4_mapped() { Some(m) => place(&IpAddr::V4(m)), None if v.segments()[0] & 0xFFC0 == 0xFE80 || v.segments()[0] & 0xFE00 == 0xFC00 => "Your network", None => "Internet" },
        _ => "Internet",
    }
}
/// What a port is usually for.
fn port(n: u16) -> &'static str { match n { 80 => "Web", 443 => "Web, encrypted", 22 => "SSH", 25 | 465 | 587 => "Mail, sending", 110 | 143 | 993 | 995 => "Mail", 53 | 853 => "Names", 445 => "Shared folders", 3389 => "Remote desktop", 1883 | 8883 => "Devices", 4070 => "Spotify", 5222 | 5223 | 5228 => "Messages", _ => "" } }
fn state(n: u32) -> &'static str { match n { 2 => "Waits for calls", 3 | 4 => "Calling", 5 => "Connected", 11 => "Just ended", _ => "Ending" } }
pub const ONLINE: [Column; 4] = [Column { name: "Where", wide: 116.0, right: false }, Column { name: "Port", wide: 62.0, right: true }, Column { name: "For", wide: 118.0, right: false }, Column { name: "State", wide: 112.0, right: false }];

pub fn lines(l: &[Link], procs: &[Proc], w: &Wish) -> Vec<Line> {
    let q = w.find.to_lowercase();
    let t = |s: String| Cell { text: s, heat: 0.0 };
    let mut at: HashMap<u32, Vec<&Link>> = HashMap::new();
    for x in l { at.entry(x.id).or_default().push(x); }
    let mut all: Vec<(usize, Vec<Line>)> = vec![];
    for g in table::groups(procs) {
        let mut mine: Vec<&Link> = g.members.iter().flat_map(|m| at.get(&procs[*m].raw.id).into_iter().flatten().copied()).collect();
        if mine.is_empty() { continue; }
        let text = |x: &Link| x.to.map_or(String::new(), |t| t.0.to_string());
        if !q.is_empty() && !g.title.to_lowercase().contains(&q) { mine.retain(|x| text(x).contains(&q) || x.to.map_or(x.own, |t| t.1).to_string() == q); if mine.is_empty() { continue; } }
        // The same place several times is one line with a number
        mine.sort_by_key(|x| (x.to.is_none(), x.to.map_or(2, |t| match place(&t.0) { "Internet" => 0, "Your network" => 1, _ => 2 }), text(x), x.to.map_or(x.own, |t| t.1), x.state));
        let far = mine.iter().filter(|x| x.state == 5 && x.to.is_some_and(|t| place(&t.0) == "Internet")).map(|x| x.to.unwrap().0).collect::<HashSet<_>>().len();
        let mut head = Line { icon: g.icon.clone(), note: match far { 0 => String::new(), 1 => "1 place".into(), n => format!("{n} places") }, fold: Some(w.open.contains(&g.key)), ..Line::new(Key::Group(g.key.clone()), &g.title) };
        head.cells = vec![t(mine.iter().filter_map(|x| x.to.map(|t| place(&t.0))).next().unwrap_or("").into()), t(String::new()), t(String::new()), t(if mine.iter().any(|x| x.state == 5) { "Connected".into() } else { state(mine[0].state).into() })];
        let mut rows = vec![head];
        if w.open.contains(&g.key) {
            for (n, same) in mine.chunk_by(|a, b| (a.to, a.state) == (b.to, b.state) && (a.to.is_some() || a.own == b.own)).enumerate() {
                let x = same[0];
                let p = x.to.map_or(x.own, |t| t.1);
                let mut r = Line { depth: 1, icon: "own:none".into(), note: if same.len() > 1 { format!("{} times", same.len()) } else { String::new() }, ..Line::new(Key::Link(g.key.clone(), n), &x.to.map_or("Anybody who calls this PC".to_string(), |t| t.0.to_string())) };
                r.cells = vec![t(x.to.map_or("", |t| place(&t.0)).into()), t(p.to_string()), t(port(p).into()), t(state(x.state).into())];
                rows.push(r);
            }
        }
        all.push((far, rows));
    }
    match w.by { 0 => all.sort_by_key(|x| x.1[0].name.to_lowercase()), _ => all.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1[0].name.to_lowercase())) }
    if w.by == 0 && w.down || w.by > 0 && !w.down { all.reverse(); }
    all.into_iter().flat_map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::{super::data::Facts, *};
    use std::{collections::HashSet, sync::Arc};
    #[test]
    fn how_far_away() {
        for (a, w) in [("127.0.0.1", "This PC"), ("192.168.1.9", "Your network"), ("10.1.2.3", "Your network"), ("100.64.0.1", "Your network"), ("100.128.0.1", "Internet"), ("8.8.8.8", "Internet"), ("::1", "This PC"), ("fe80::1", "Your network"), ("fd00::1", "Your network"), ("2001:db8::1", "Internet"), ("::ffff:192.168.0.1", "Your network")] { assert_eq!(place(&a.parse().unwrap()), w, "{a}"); }
    }
    #[test]
    fn one_line_for_each_place() {
        let p = |id: u32, n: &str| Proc { raw: crate::sys::procs::Raw { id, name: n.into(), ..Default::default() }, facts: Arc::new(Facts { title: n.trim_end_matches(".exe").into(), path: format!(r"C:\{n}"), ..Default::default() }), ..Default::default() };
        let l = |id: u32, a: &str, port: u16, state: u32| Link { id, to: (state != 2).then(|| (a.parse().unwrap(), port)), own: port, state };
        let links = [l(1, "8.8.8.8", 443, 5), l(1, "8.8.8.8", 443, 5), l(1, "192.168.0.2", 445, 5), l(1, "1.1.1.1", 443, 5), l(2, "", 8080, 2), l(99, "9.9.9.9", 1, 5)];
        let procs = [p(1, "web.exe"), p(2, "server.exe"), p(3, "quiet.exe")];
        let open: HashSet<String> = [r"c:\web.exe".to_string()].into();
        let w = |find: &'static str| Wish { find, by: 1, down: false, open: &open, hold: None };
        let r = lines(&links, &procs, &Wish { down: true, ..w("") });
        assert_eq!(r.iter().map(|x| (x.name.as_str(), x.note.as_str())).collect::<Vec<_>>(), [("web", "2 places"), ("1.1.1.1", ""), ("8.8.8.8", "2 times"), ("192.168.0.2", ""), ("server", "")]);
        assert_eq!(r[1].cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Internet", "443", "Web, encrypted", "Connected"]);
        assert_eq!(lines(&links, &procs, &w("8080")).len(), 1);
        assert_eq!(lines(&links, &procs, &w("192.")).len(), 2);
        // The real ones, only to see that Windows answers in the shape that is read here
        let real = links_ok();
        assert!(real.iter().all(|x| (1..=12).contains(&x.state)) && real.iter().any(|x| x.state == 2 && x.own == 135), "{} links", real.len());
    }
    fn links_ok() -> Vec<Link> { super::links() }
}
