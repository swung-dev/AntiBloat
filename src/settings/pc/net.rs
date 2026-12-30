//! Connections and name servers. Never asks for the Wi-Fi networks nearby: for Windows that is a question about where the PC is, and it shows a prompt for it.
use super::{Done, End, Row, group, job};
use crate::sys::reg::{self, Raw, Root};
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::Win32::{Foundation::*, NetworkManagement::{IpHelper::*, Ndis::*}, Networking::WinSock::*};

#[derive(Default, Debug)]
struct Line { index: u32, name: String, device: String, wifi: bool, /** A card, not something a program has made up */ real: bool, up: bool, mbit: u64, own: Vec<String>, gate: Vec<String>, dns: Vec<String>, by_itself: bool }
fn address(a: &SOCKET_ADDRESS) -> Option<String> { unsafe { let p = a.lpSockaddr; if p.is_null() { return None; } match (*p).sa_family { AF_INET => { let v = &*(p as *const SOCKADDR_IN); Some(Ipv4Addr::from(u32::from_be(v.sin_addr.S_un.S_addr)).to_string()) } AF_INET6 => { let v = &*(p as *const SOCKADDR_IN6); Some(Ipv6Addr::from(v.sin6_addr.u.Byte).to_string()) } _ => None } } }
fn lines() -> Vec<Line> {
    unsafe {
        let mut n = 40_000u32;
        let mut b = vec![0u64; n as usize / 8 + 1];
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
        let mut r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(b.as_mut_ptr() as _), &mut n);
        if r == ERROR_BUFFER_OVERFLOW.0 { b = vec![0u64; n as usize / 8 + 1]; r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(b.as_mut_ptr() as _), &mut n); }
        let mut l = vec![];
        if r != 0 { return l; }
        let mut p = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while let Some(a) = p.as_ref() {
            p = a.Next;
            // The PC talking to itself, and tunnels
            if matches!(a.IfType, IF_TYPE_SOFTWARE_LOOPBACK | 131) { continue; }
            let mut x = Line { index: if a.Ipv6IfIndex != 0 { a.Ipv6IfIndex } else { a.Anonymous1.Anonymous.IfIndex }, name: a.FriendlyName.to_string().unwrap_or_default(), device: a.Description.to_string().unwrap_or_default(), wifi: a.IfType == IF_TYPE_IEEE80211, real: matches!(a.IfType, IF_TYPE_IEEE80211 | IF_TYPE_ETHERNET_CSMACD), up: a.OperStatus == IfOperStatusUp, mbit: if a.TransmitLinkSpeed == u64::MAX { 0 } else { a.TransmitLinkSpeed / 1_000_000 }, by_itself: a.Anonymous2.Flags & 4 != 0, ..Line::default() };
            if a.Anonymous1.Anonymous.IfIndex != 0 { x.index = a.Anonymous1.Anonymous.IfIndex; }
            let mut u = a.FirstUnicastAddress; while let Some(v) = u.as_ref() { x.own.extend(address(&v.Address)); u = v.Next; }
            let mut u = a.FirstGatewayAddress; while let Some(v) = u.as_ref() { x.gate.extend(address(&v.Address)); u = v.Next; }
            let mut u = a.FirstDnsServerAddress; while let Some(v) = u.as_ref() { x.dns.extend(address(&v.Address)); u = v.Next; }
            l.push(x);
        }
        l
    }
}
const SERVERS: [(&str, [&str; 2]); 4] = [("From the router", ["", ""]), ("Cloudflare, 1.1.1.1", ["1.1.1.1", "1.0.0.1"]), ("Quad9, 9.9.9.9, blocks malware", ["9.9.9.9", "149.112.112.112"]), ("Google, 8.8.8.8", ["8.8.8.8", "8.8.4.4"])];
/// Only numbers go into the command line
fn order(index: u32, [a, b]: [&str; 2]) -> String { let n = format!("interface ipv4 {{}} dnsservers name={index}"); if a.is_empty() { format!("/d /c netsh {} source=dhcp", n.replace("{}", "set")) } else { format!("/d /c netsh {} source=static address={a} register=none validate=no & netsh {} address={b} index=2 validate=no", n.replace("{}", "set"), n.replace("{}", "add")) } }
fn hidden(what: &str, args: &[&str]) -> Done { use std::os::windows::process::CommandExt; match std::process::Command::new(what).args(args).creation_flags(0x0800_0000).status() { Ok(s) if s.success() => Ok(None), Ok(s) => Err(format!("Windows answered with {}", s.code().unwrap_or(-1))), Err(e) => Err(e.to_string()) } }

pub fn rows() -> Vec<Row> {
    let mut o = vec![];
    let l = lines();
    let mut there: Vec<&Line> = l.iter().filter(|x| x.up).collect();
    there.sort_by_key(|x| x.gate.is_empty());
    if there.is_empty() { o.push(Row::new("\u{F384}", "This PC is not connected", "", End::None)); }
    for x in there {
        let four = |l: &[String]| l.iter().filter(|a| a.contains('.')).cloned().collect::<Vec<_>>().join(", ");
        let mut s = vec![];
        if !four(&x.own).is_empty() { s.push(four(&x.own)); }
        if !four(&x.gate).is_empty() { s.push(format!("router {}", four(&x.gate))); }
        if x.mbit > 0 { s.push(if x.mbit >= 1000 { format!("{} Gbit/s", x.mbit as f32 / 1000.0) } else { format!("{} Mbit/s", x.mbit) }); }
        if !x.by_itself && !x.own.is_empty() { s.push("fixed address".into()); }
        s.push(x.device.clone());
        o.push(Row::new(if x.wifi { "\u{E701}" } else { "\u{E839}" }, &x.name, &s.join(", "), End::None));
        if x.real && x.gate.iter().any(|g| g.contains('.')) {
            let now = x.dns.iter().find(|d| d.contains('.')).cloned().unwrap_or_default();
            let n = SERVERS.iter().skip(1).position(|s| s.1.contains(&now.as_str())).map(|n| n + 1);
            let index = x.index;
            o.push(Row::new("\u{E774}", "Name server", &format!("{}{}", if now.is_empty() { "none" } else { &now }, if crate::sys::mullvad::here() { ". Mullvad uses its own while it is on" } else { ". Turns names like example.com into addresses" }), End::List(n.map_or(if x.gate.contains(&now) || now.is_empty() { "From the router".into() } else { "Another one".into() }, |n| SERVERS[n].0.split(',').next().unwrap_or("").to_string()), SERVERS.iter().enumerate().map(|(i, s)| { let servers = s.1; (s.0.to_string(), Some(i) == n || i == 0 && n.is_none(), job(move || { crate::tasks::as_admin("cmd.exe", &order(index, servers), false); std::thread::sleep(std::time::Duration::from_millis(2500)); Ok(None) })) }).collect())));
        }
    }
    o.push(group("When something does not work"));
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let on = reg::dword(Root::User, KEY, "ProxyEnable") == Some(1);
    if let Some(s) = reg::string(Root::User, KEY, "ProxyServer").filter(|s| !s.is_empty()) { o.push(Row::new("\u{E12B}", "Everything goes through another PC", &format!("{s}. Some malware sets this"), End::Switch(on, job(move || reg::write(Root::User, KEY, "ProxyEnable", &Raw::dword(!on as u32)).map(|_| None).map_err(|e| e.message()))))); }
    o.push(Row::new("\u{E72C}", "Ask for names again", "Empties what Windows remembers about addresses of websites", End::Buttons(vec![("Empty".into(), false, job(|| hidden("ipconfig.exe", &["/flushdns"])))])));
    let off: Vec<&Line> = l.iter().filter(|x| !x.up && x.real && !["Virtual", "TAP-", "Bluetooth"].iter().any(|v| x.device.contains(v))).collect();
    if !off.is_empty() { o.push(group("Not connected")); }
    for x in off { o.push(Row::new(if x.wifi { "\u{E701}" } else { "\u{E839}" }, &x.name, &x.device, End::None)); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_hold_only_numbers() {
        assert_eq!(order(12, SERVERS[0].1), "/d /c netsh interface ipv4 set dnsservers name=12 source=dhcp");
        assert_eq!(order(7, SERVERS[1].1), "/d /c netsh interface ipv4 set dnsservers name=7 source=static address=1.1.1.1 register=none validate=no & netsh interface ipv4 add dnsservers name=7 address=1.0.0.1 index=2 validate=no");
        for s in &SERVERS[1..] { for a in s.1 { a.parse::<Ipv4Addr>().unwrap(); } }
    }
}
