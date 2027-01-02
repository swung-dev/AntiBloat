//! Connections and name servers. Never asks for the Wi-Fi networks nearby: for Windows that is a question about where the PC is, and it shows a prompt for it.
use super::{Done, End, Row, group, job};
use crate::sys::{reg::{self, Raw, Root}, system};
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::{Win32::{Foundation::*, NetworkManagement::{IpHelper::*, Ndis::*}, Networking::WinSock::*, System::Threading::*, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}}, core::{HSTRING, PCWSTR, w}};

#[derive(Default, Debug)]
struct Line { index: u32, /** Its key in the registry */ id: String, name: String, device: String, wifi: bool, /** A card, not something a program has made up */ real: bool, up: bool, mbit: u64, own: Vec<String>, gate: Vec<String>, dns: Vec<String>, by_itself: bool }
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
            let mut x = Line { index: if a.Ipv6IfIndex != 0 { a.Ipv6IfIndex } else { a.Anonymous1.Anonymous.IfIndex }, id: a.AdapterName.to_string().unwrap_or_default(), name: a.FriendlyName.to_string().unwrap_or_default(), device: a.Description.to_string().unwrap_or_default(), wifi: a.IfType == IF_TYPE_IEEE80211, real: matches!(a.IfType, IF_TYPE_IEEE80211 | IF_TYPE_ETHERNET_CSMACD), up: a.OperStatus == IfOperStatusUp, mbit: if a.TransmitLinkSpeed == u64::MAX { 0 } else { a.TransmitLinkSpeed / 1_000_000 }, by_itself: a.Anonymous2.Flags & 4 != 0, ..Line::default() };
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
/// One command for each server, only numbers go into them
fn orders(index: u32, [a, b]: [&str; 2]) -> Vec<String> { if a.is_empty() { vec![format!("interface ipv4 set dnsservers name={index} source=dhcp")] } else { vec![format!("interface ipv4 set dnsservers name={index} source=static address={a} register=none validate=no"), format!("interface ipv4 add dnsservers name={index} address={b} index=2 validate=no")] } }
/// The servers somebody has set for a connection, with commas. Empty: those of the router
fn set_for(id: &str) -> String { reg::string(Root::Machine, &format!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{id}"), "NameServer").unwrap_or_default().replace(' ', ",") }
/// netsh of Windows itself with administrator rights, without a shell in between, and its end
fn netsh(args: &str) -> Result<(), String> {
    if crate::DRY { return Err("not in a test".into()); }
    let (exe, args) = (HSTRING::from(system("netsh.exe").as_os_str()), HSTRING::from(args));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        ShellExecuteExW(&mut i).map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { NO.to_string() } else { e.message() })?;
        if i.hProcess.is_invalid() { return Err("Windows did not start it".into()); }
        let (over, mut code) = (WaitForSingleObject(i.hProcess, 30_000) == WAIT_OBJECT_0, 0);
        let _ = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        if !over { Err("Windows did not answer in time".into()) } else if code != 0 { Err(format!("Windows answered with {code}")) } else { Ok(()) }
    }
}
const NO: &str = "Permission was declined";
/// Runs the commands and believes only what stands in Windows afterwards
fn carry_out(l: &[String], want: &str, run: &dyn Fn(&str) -> Result<(), String>, now: &dyn Fn() -> String) -> Result<(), String> {
    let was = now();
    let bad = l.iter().find_map(|o| run(o).err());
    // It takes a moment to be written
    for _ in 0..20 {
        if now() == want { return Ok(()); }
        if bad.is_some() || crate::DRY { break; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (is, why) = (now(), bad.unwrap_or("Windows did not keep the change".into()));
    Err(if is == was { format!("{why}. Nothing was changed") } else { format!("{why}. Set is only {is} now") })
}
fn hidden(what: &std::path::Path, args: &[&str]) -> Done { use std::os::windows::process::CommandExt; match std::process::Command::new(what).args(args).creation_flags(0x0800_0000).status() { Ok(s) if s.success() => Ok(None), Ok(s) => Err(format!("Windows answered with {}", s.code().unwrap_or(-1))), Err(e) => Err(e.to_string()) } }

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
            let own = set_for(&x.id);
            let n = SERVERS.iter().skip(1).position(|s| s.1.join(",") == own).map(|n| n + 1);
            o.push(Row::new("\u{E774}", "DNS server", &format!("{}{}", if now.is_empty() { "none" } else { &now }, if crate::sys::mullvad::here() { ". Mullvad uses its own while it is on" } else { ". Turns names like example.com into addresses. Windows asks for permission once for each of the two servers" }), End::List(n.map_or(if own.is_empty() { "From the router".into() } else { "Another one".into() }, |n| SERVERS[n].0.split(',').next().unwrap_or("").to_string()), SERVERS.iter().enumerate().map(|(i, s)| { let (index, id, servers) = (x.index, x.id.clone(), s.1); (s.0.to_string(), Some(i) == n || i == 0 && own.is_empty(), job(move || { let want = if servers[0].is_empty() { String::new() } else { servers.join(",") }; carry_out(&orders(index, servers), &want, &netsh, &|| set_for(&id)).map(|()| None) })) }).collect())));
        }
    }
    o.push(group("When something does not work"));
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let on = reg::dword(Root::User, KEY, "ProxyEnable") == Some(1);
    if let Some(s) = reg::string(Root::User, KEY, "ProxyServer").filter(|s| !s.is_empty()) { o.push(Row::new("\u{E12B}", "Everything goes through another PC", &format!("{s}. Some malware sets this"), End::Switch(on, job(move || reg::write(Root::User, KEY, "ProxyEnable", &Raw::dword(!on as u32)).map(|_| None).map_err(|e| e.message()))))); }
    o.push(Row::new("\u{E72C}", "DNS cache", "Clears what Windows remembers about addresses of websites", End::Buttons(vec![("Clear".into(), false, job(|| hidden(&system("ipconfig.exe"), &["/flushdns"])))])));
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
        assert_eq!(orders(12, SERVERS[0].1), ["interface ipv4 set dnsservers name=12 source=dhcp"]);
        assert_eq!(orders(7, SERVERS[1].1), ["interface ipv4 set dnsservers name=7 source=static address=1.1.1.1 register=none validate=no", "interface ipv4 add dnsservers name=7 address=1.0.0.1 index=2 validate=no"]);
        assert!(system("netsh.exe").to_string_lossy().to_lowercase().ends_with(r"\system32\netsh.exe") && system("netsh.exe").is_file() && netsh("").is_err());
        for s in &SERVERS[1..] { for a in s.1 { a.parse::<Ipv4Addr>().unwrap(); } }
    }
    /// A no, an error and a change that Windows did not keep are never told as done
    #[test]
    fn says_what_really_happened() {
        use std::cell::RefCell;
        let l = orders(7, SERVERS[1].1);
        // What each command does to the setting, and what is told in the end
        let go = |first: Result<&str, &str>, second: Result<&str, &str>| {
            let (now, turn) = (RefCell::new("10.0.0.1".to_string()), RefCell::new(0));
            carry_out(&l, "1.1.1.1,1.0.0.1", &|_| { let n = turn.replace_with(|t| *t + 1); match [first, second][n] { Ok(s) => { *now.borrow_mut() = s.into(); Ok(()) } Err(e) => Err(e.to_string()) } }, &|| now.borrow().clone())
        };
        assert_eq!(go(Ok("1.1.1.1"), Ok("1.1.1.1,1.0.0.1")), Ok(()));
        assert_eq!(go(Err(NO), Ok("")), Err("Permission was declined. Nothing was changed".into()));
        assert_eq!(go(Ok("1.1.1.1"), Err(NO)), Err("Permission was declined. Set is only 1.1.1.1 now".into()));
        assert_eq!(go(Ok("10.0.0.1"), Ok("10.0.0.1")), Err("Windows did not keep the change. Nothing was changed".into()));
    }
}
