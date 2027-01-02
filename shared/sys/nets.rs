//! Network adapters. Asking Windows for all of its interfaces (often more than 60) takes seconds while the PC is busy, so only real ones that are up are asked.
use std::{collections::{HashMap, HashSet}, sync::Mutex};
use windows::Win32::{Foundation::*, NetworkManagement::{IpHelper::*, Ndis::{IfOperStatusUp, NET_LUID_LH}}, Networking::WinSock::*};

/// Those that are up, with their addresses
pub fn adapters() -> HashMap<u64, Vec<String>> {
    let mut l: HashMap<u64, Vec<String>> = HashMap::new();
    let mut b = vec![0u64; 4 << 10];
    let mut n = (b.len() * 8) as u32;
    unsafe {
        let ask = |b: &mut Vec<u64>, n: &mut u32| GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, None, Some(b.as_mut_ptr() as _), n);
        if ask(&mut b, &mut n) == ERROR_BUFFER_OVERFLOW.0 { b = vec![0; n as usize / 8 + 512]; n = (b.len() * 8) as u32; if ask(&mut b, &mut n) != 0 { return l; } }
        let mut a = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !a.is_null() {
            if (*a).OperStatus != IfOperStatusUp { a = (*a).Next; continue; }
            let mine = l.entry((*a).Luid.Value).or_default();
            let mut u = (*a).FirstUnicastAddress;
            while !u.is_null() {
                let s = (*u).Address.lpSockaddr;
                let s = match (*s).sa_family { AF_INET => std::net::Ipv4Addr::from((*(s as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes()).to_string(), AF_INET6 => std::net::Ipv6Addr::from((*(s as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string(), _ => String::new() };
                if !s.is_empty() { mine.push(s); }
                u = (*u).Next;
            }
            a = (*a).Next;
        }
    }
    for v in l.values_mut() { v.sort_by_key(|s| s.contains(':')); }
    l
}
/// Counters of the real adapters among these. Virtual ones are remembered and not asked again.
pub fn rows(ids: impl Iterator<Item = u64>) -> Vec<MIB_IF_ROW2> {
    static VIRTUAL: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
    let mut known = VIRTUAL.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_default();
    ids.filter_map(|id| {
        if known.contains(&id) { return None; }
        let mut r = MIB_IF_ROW2 { InterfaceLuid: NET_LUID_LH { Value: id }, ..Default::default() };
        if unsafe { GetIfEntry2(&mut r) }.is_err() { return None; }
        // HardwareInterface flag
        if r.InterfaceAndOperStatusFlags._bitfield & 1 == 0 { known.insert(id); return None; }
        (r.OperStatus == IfOperStatusUp).then_some(r)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same adapters and counters as the slow way over all interfaces
    #[test]
    fn finds_the_same_as_the_long_list() {
        let here: HashMap<u64, u64> = rows(adapters().into_keys()).iter().map(|r| (unsafe { r.InterfaceLuid.Value }, r.InOctets)).collect();
        let mut t = std::ptr::null_mut();
        unsafe {
            assert!(GetIfTable2(&mut t).is_ok());
            let all: HashMap<u64, u64> = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize).iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp).map(|r| (r.InterfaceLuid.Value, r.InOctets)).collect();
            FreeMibTable(t as _);
            println!("{here:?} of {all:?}");
            assert!(here.iter().all(|h| all.get(h.0).is_some_and(|b| b >= h.1)) && all.iter().filter(|a| *a.1 > 0).all(|a| here.contains_key(a.0)));
        }
    }
}
