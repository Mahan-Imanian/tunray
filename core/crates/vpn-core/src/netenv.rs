// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Read-only view of adapters, other VPN or proxy apps, and a free subnet for our TUN adapter.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adapter {
    pub luid: u64,
    pub name: String,
    pub description: String,
    pub if_type: u32,
    pub up: bool,
    pub ipv4: Vec<(Ipv4Addr, u8)>,
    /// IPv6 addresses, link-local ones included.
    #[serde(default)]
    pub ipv6: Vec<Ipv6Addr>,
    /// A dial-up connection Windows reports as a VPN (IKEv2, SSTP, L2TP, PPTP), as opposed to broadband (PPPoE).
    #[serde(default)]
    pub dialup_vpn: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    VpnAdapter,
    SystemProxy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    pub kind: ConflictKind,
    pub name: String,
    pub detail: String,
    /// TUN must not start while this is present (register 5).
    pub blocks_tun: bool,
}

const IF_TYPE_TUNNEL: u32 = 131;

/// Our own adapter, once TUN exists, must not count as a conflict. macOS only takes utun names.
pub const OWN_ADAPTER: &str = if cfg!(target_os = "macos") { "utun1989" } else { "TunRay" };
/// OpenVPN's adapter in VPN mode. Xray's TUN on OWN_ADAPTER sits in front of it, so rules apply to OpenVPN too.
/// Linux takes no spaces in the name.
pub const OVPN_ADAPTER: &str = if cfg!(target_os = "macos") {
    "utun1990"
} else if cfg!(windows) {
    "TunRay OpenVPN"
} else {
    "TunRay-OpenVPN"
};

pub fn is_own(name: &str) -> bool {
    name == OWN_ADAPTER || name == OVPN_ADAPTER
}

const TUNNEL_WORDS: &[&str] = &[
    "wintun",
    "wireguard",
    "tap-windows",
    "tap adapter",
    "openvpn",
    "tun ",
    "hotspot shield",
    "nordlynx",
    "proton",
    "expressvpn",
    "mullvad",
    "cloudflare warp",
    "zerotier",
    "tailscale",
    "sing-box",
    "clash",
    "mihomo",
];
const VIRTUAL_OK: &[&str] = &["hyper-v", "vethernet", "loopback", "virtualbox host-only", "vmware", "bluetooth", "wi-fi direct", "kernel debug"];

const VPN_BRANDS: &[(&str, &str)] = &[
    ("hotspot shield", "Hotspot Shield"),
    ("hotspotshield", "Hotspot Shield"),
    ("nordlynx", "NordVPN"),
    ("proton", "Proton VPN"),
    ("expressvpn", "ExpressVPN"),
    ("mullvad", "Mullvad"),
    ("cloudflare warp", "Cloudflare WARP"),
    ("tailscale", "Tailscale"),
    ("zerotier", "ZeroTier"),
    ("wireguard", "WireGuard"),
    ("openvpn", "OpenVPN"),
    ("tap-windows", "OpenVPN"),
    ("sing-box", "sing-box"),
    ("clash", "Clash"),
    ("mihomo", "Clash"),
];

pub fn vpn_label(a: &Adapter) -> String {
    let text = format!("{} {}", a.name, a.description).to_lowercase();
    VPN_BRANDS.iter().find(|(w, _)| text.contains(w)).map(|(_, l)| l.to_string()).unwrap_or_else(|| a.name.clone())
}

pub fn is_tunnel(a: &Adapter) -> bool {
    if a.dialup_vpn {
        return true;
    }
    let text = format!("{} {}", a.name, a.description).to_lowercase();
    if is_own(&a.name) || VIRTUAL_OK.iter().any(|w| text.contains(w)) {
        return false;
    }
    TUNNEL_WORDS.iter().any(|w| text.contains(w)) || (a.if_type == IF_TYPE_TUNNEL && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local()))
}

/// Names of connected dial-up entries whose device type is "vpn". PPPoE broadband is also dial-up but reports "pppoe".
#[cfg(windows)]
fn ras_vpn_names() -> Vec<String> {
    use windows_sys::Win32::NetworkManagement::Rras::{RASCONNW, RasEnumConnectionsW};
    let mut conns: Vec<RASCONNW> = (0..16)
        .map(|_| {
            // SAFETY: RASCONNW is plain data, zeroed is a valid start, and dwSize tells Windows which version this is.
            let mut c: RASCONNW = unsafe { std::mem::zeroed() };
            c.dwSize = std::mem::size_of::<RASCONNW>() as u32;
            c
        })
        .collect();
    let mut bytes = (conns.len() * std::mem::size_of::<RASCONNW>()) as u32;
    let mut count = 0u32;
    // SAFETY: the buffer holds `conns.len()` entries and `bytes` says so.
    if unsafe { RasEnumConnectionsW(conns.as_mut_ptr(), &mut bytes, &mut count) } != 0 {
        return Vec::new();
    }
    let text = |w: &[u16]| String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())]);
    conns.iter().take(count as usize).filter(|c| text(&c.szDeviceType).eq_ignore_ascii_case("vpn")).map(|c| text(&c.szEntryName)).collect()
}

/// A VPN adapter that is connected: up, with an IPv4 or IPv6 address traffic can use. A VPN app whose service runs
/// while it's disconnected, such as Mullvad's, can leave its adapter up with no address or link-local ones only.
pub fn vpn_connected(a: &Adapter) -> bool {
    a.up && is_tunnel(a) && (has_ipv4(a) || a.ipv6.iter().any(|ip| !ip.is_unicast_link_local() && !ip.is_unspecified() && !ip.is_loopback()))
}

/// A usable IPv4 address, which chaining through a VPN needs.
fn has_ipv4(a: &Adapter) -> bool {
    a.ipv4.iter().any(|(ip, _)| !ip.is_link_local() && !ip.is_unspecified())
}

/// The other VPN's adapter, to chain through when its firewall blocks the physical adapter. One with IPv4.
pub fn other_vpn(adapters: &[Adapter]) -> Option<String> {
    adapters.iter().find(|a| vpn_connected(a) && has_ipv4(a)).map(|a| a.name.clone())
}

/// An app that is only running, with no active adapter and no Windows proxy, isn't in the way, so it isn't listed.
pub fn conflicts(adapters: &[Adapter], foreign_proxy: Option<&str>) -> Vec<Conflict> {
    let mut out = Vec::new();
    for a in adapters.iter().filter(|a| vpn_connected(a)) {
        let addr = a.ipv4.first().map(|(ip, p)| format!(" at {ip}/{p}")).unwrap_or_default();
        out.push(Conflict {
            kind: ConflictKind::VpnAdapter,
            name: vpn_label(a),
            detail: format!(
                "Another VPN is connected ({}{addr}). TunRay works alongside it: tests go around it where they can, and connections go through it when that is the only way out.",
                a.description
            ),
            blocks_tun: false,
        });
    }
    if let Some(server) = foreign_proxy {
        out.push(Conflict {
            kind: ConflictKind::SystemProxy,
            name: if cfg!(windows) { "Windows proxy" } else { "System proxy" }.into(),
            detail: format!("Another app has set a {} proxy ({server}). This app will put it back when you disconnect.", if cfg!(windows) { "Windows" } else { "system" }),
            blocks_tun: false,
        });
    }
    out
}

/// The physical adapter (Wi-Fi or Ethernet) that tests and downloads bind to while any VPN adapter is up.
pub fn physical_adapter(adapters: &[Adapter]) -> Option<String> {
    let tunnel = |a: &Adapter| a.up && (is_tunnel(a) || is_own(&a.name)) && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local());
    if !adapters.iter().any(tunnel) {
        return None;
    }
    let usable = |a: &&Adapter| {
        let text = format!("{} {}", a.name, a.description).to_lowercase();
        a.up && !is_tunnel(a) && !is_own(&a.name) && !VIRTUAL_OK.iter().any(|w| text.contains(w)) && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local() && !ip.is_loopback())
    };
    // Ethernet (6) and Wi-Fi (71) first.
    adapters.iter().filter(usable).min_by_key(|a| if a.if_type == 6 || a.if_type == 71 { 0 } else { 1 }).map(|a| a.name.clone())
}

/// The adapter that leads to the internet when no VPN counts: the one with the best of the default `routes`, given as
/// adapter LUID and metric. An adapter can be up and have an address without leading anywhere.
pub fn way_out(adapters: &[Adapter], routes: &[(u64, u32)]) -> Option<String> {
    routes
        .iter()
        .filter_map(|(luid, metric)| adapters.iter().find(|a| a.luid == *luid && a.up && !is_tunnel(a) && !is_own(&a.name)).map(|a| (metric, a)))
        .min_by_key(|(metric, _)| **metric)
        .map(|(_, a)| a.name.clone())
}

/// `way_out` now.
#[cfg(windows)]
pub fn internet_adapter(adapters: &[Adapter]) -> Option<String> {
    way_out(adapters, &default_routes()).or_else(|| physical_adapter(adapters))
}

#[cfg(not(windows))]
pub fn internet_adapter(adapters: &[Adapter]) -> Option<String> {
    physical_adapter(adapters)
}

#[cfg(windows)]
fn default_routes() -> Vec<(u64, u32)> {
    routes().unwrap_or_default().into_iter().filter(|r| r.len == 0).map(|r| (r.adapter, r.metric)).collect()
}

/// Windows' IPv4 routes, with the metric Windows compares: the route's and the adapter's together.
#[cfg(windows)]
pub(crate) fn routes() -> Option<Vec<crate::full_vpn::Route>> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIpForwardTable2, GetIpInterfaceEntry, InitializeIpInterfaceEntry, MIB_IPFORWARD_TABLE2, MIB_IPINTERFACE_ROW};
    use windows_sys::Win32::Networking::WinSock::AF_INET;
    let mut table: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
    // SAFETY: Windows fills `table`, which is read within its own row count and freed once.
    unsafe {
        if GetIpForwardTable2(AF_INET, &mut table) != 0 || table.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let found = rows
            .iter()
            .map(|r| {
                let mut iface: MIB_IPINTERFACE_ROW = std::mem::zeroed();
                InitializeIpInterfaceEntry(&mut iface);
                iface.Family = AF_INET;
                iface.InterfaceLuid = r.InterfaceLuid;
                let own = if GetIpInterfaceEntry(&mut iface) == 0 { iface.Metric } else { 0 };
                let to = Ipv4Addr::from(u32::from_be(r.DestinationPrefix.Prefix.Ipv4.sin_addr.S_un.S_addr));
                crate::full_vpn::Route { adapter: r.InterfaceLuid.Value, to, len: r.DestinationPrefix.PrefixLength, metric: r.Metric.saturating_add(own), first: false }
            })
            .collect();
        FreeMibTable(table as *const _);
        Some(found)
    }
}

/// Exactly one active tunnel with a real address. With two or more, VPN mode refuses rather than guess.
pub fn chain_adapter(adapters: &[Adapter]) -> Option<Adapter> {
    let mut up = adapters.iter().filter(|a| vpn_connected(a) && has_ipv4(a));
    match (up.next(), up.next()) {
        (Some(a), None) => Some(a.clone()),
        _ => None,
    }
}

fn overlaps(a: (Ipv4Addr, u8), b: (Ipv4Addr, u8)) -> bool {
    let p = a.1.min(b.1);
    let mask = if p == 0 { 0 } else { u32::MAX << (32 - p as u32) };
    (u32::from(a.0) & mask) == (u32::from(b.0) & mask)
}

/// Picks a /30 for the TUN adapter that overlaps nothing already in use (register 6).
/// Avoids 100.64.0.0/10, which carrier NAT, Tailscale and Hotspot Shield use.
pub fn pick_tun_subnet(used: &[(Ipv4Addr, u8)]) -> Option<(Ipv4Addr, u8)> {
    let candidates = (19..=31u8).map(|b| Ipv4Addr::new(172, b, 0, 0)).chain((200..=250u8).step_by(10).map(|b| Ipv4Addr::new(10, b, 0, 0))).chain([Ipv4Addr::new(192, 168, 250, 0)]);
    candidates.map(|ip| (ip, 30)).find(|c| !used.iter().any(|u| overlaps(*c, *u)))
}

#[cfg(windows)]
pub fn adapters() -> anyhow::Result<Vec<Adapter>> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut len: u32 = 32 * 1024;
    let mut buf: Vec<u64> = Vec::new();
    for _ in 0..4 {
        buf = vec![0u64; (len as usize).div_ceil(8)];
        let rc = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut len) };
        match rc {
            0 => break,
            111 => continue,
            e => anyhow::bail!("GetAdaptersAddresses failed with {e}"),
        }
    }
    let wide = |p: *const u16| -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        unsafe {
            while *p.add(n) != 0 {
                n += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
        }
    };
    let vpn_dialups = ras_vpn_names();
    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        let a = unsafe { &*cur };
        let mut ipv4 = Vec::new();
        let mut ipv6 = Vec::new();
        let mut u = a.FirstUnicastAddress;
        while !u.is_null() {
            let ua = unsafe { &*u };
            let sa = ua.Address.lpSockaddr;
            if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                let raw = unsafe { sin.sin_addr.S_un.S_addr };
                ipv4.push((Ipv4Addr::from(u32::from_be(raw)), ua.OnLinkPrefixLength));
            } else if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET6 {
                let sin6 = unsafe { &*(sa as *const SOCKADDR_IN6) };
                ipv6.push(Ipv6Addr::from(unsafe { sin6.sin6_addr.u.Byte }));
            }
            u = ua.Next;
        }
        let name = wide(a.FriendlyName);
        let dialup_vpn = a.IfType == IF_TYPE_PPP && vpn_dialups.iter().any(|n| n.eq_ignore_ascii_case(&name));
        out.push(Adapter { luid: unsafe { a.Luid.Value }, name, description: wide(a.Description), if_type: a.IfType, up: a.OperStatus == 1, ipv4, ipv6, dialup_vpn });
        cur = a.Next;
    }
    Ok(out)
}

/// The resolvers the network gave the real adapter, as numbers. Empty when they can't be read.
#[cfg(windows)]
pub fn network_resolvers() -> Vec<std::net::IpAddr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GAA_FLAG_INCLUDE_GATEWAYS, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
    let real = |a: &Adapter| {
        let text = format!("{} {}", a.name, a.description).to_lowercase();
        a.up && !is_tunnel(a) && !is_own(&a.name) && !VIRTUAL_OK.iter().any(|w| text.contains(w))
    };
    let real: Vec<u64> = adapters().unwrap_or_default().iter().filter(|a| real(a)).map(|a| a.luid).collect();
    let mut len: u32 = 32 * 1024;
    let mut buf: Vec<u64> = Vec::new();
    for _ in 0..4 {
        buf = vec![0u64; (len as usize).div_ceil(8)];
        // SAFETY: the buffer holds `len` bytes, 8-aligned as the list needs.
        match unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, GAA_FLAG_INCLUDE_GATEWAYS, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut len) } {
            0 => break,
            111 => continue,
            _ => return Vec::new(),
        }
    }
    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        // SAFETY: walking the list Windows filled in.
        let a = unsafe { &*cur };
        cur = a.Next;
        // One without a router doesn't lead to the internet.
        if a.FirstGatewayAddress.is_null() || !real.contains(&unsafe { a.Luid.Value }) {
            continue;
        }
        let mut d = a.FirstDnsServerAddress;
        while !d.is_null() {
            // SAFETY: the resolver entries of this adapter, in the same buffer.
            let da = unsafe { &*d };
            d = da.Next;
            let sa = da.Address.lpSockaddr;
            if sa.is_null() {
                continue;
            }
            match unsafe { (*sa).sa_family } {
                AF_INET => out.push(Ipv4Addr::from(u32::from_be(unsafe { (*(sa as *const SOCKADDR_IN)).sin_addr.S_un.S_addr })).into()),
                AF_INET6 => {
                    let ip = Ipv6Addr::from(unsafe { (*(sa as *const SOCKADDR_IN6)).sin6_addr.u.Byte });
                    // Windows lists these unused site-local ones when a network gives no IPv6 resolver.
                    if ip.segments()[0] & 0xffc0 != 0xfec0 && ip.segments()[0] & 0xffc0 != 0xfe80 {
                        out.push(ip.into());
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Not read here yet: a server behind a DNS tunnel uses the resolvers its link names.
#[cfg(target_os = "android")]
pub fn network_resolvers() -> Vec<std::net::IpAddr> {
    Vec::new()
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// `our_proxy` is true while this app owns the Windows proxy setting.
#[cfg(windows)]
pub fn scan(our_proxy: bool) -> Vec<Conflict> {
    scan_with(&adapters().unwrap_or_default(), our_proxy)
}

/// `scan` with the adapters already read.
#[cfg(windows)]
pub fn scan_with(adapters: &[Adapter], our_proxy: bool) -> Vec<Conflict> {
    let foreign = if our_proxy { None } else { crate::sysproxy::read_system().ok().filter(|s| s.enable == 1).and_then(|s| s.server) };
    conflicts(adapters, foreign.as_deref())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use crate::unixnet::{adapters, is_elevated, metered, network_id, network_resolvers, running_apps, scan};

/// On Android the app reports the network the phone is on.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn adapters() -> anyhow::Result<Vec<Adapter>> {
    #[cfg(target_os = "android")]
    return Ok(crate::android::adapters());
    #[cfg(not(target_os = "android"))]
    Ok(Vec::new())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn scan(_our_proxy: bool) -> Vec<Conflict> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn scan_with(_adapters: &[Adapter], _our_proxy: bool) -> Vec<Conflict> {
    Vec::new()
}

/// Names for the network this PC is on, the same each time it joins it. Only salted hashes are kept and they never
/// leave the PC. None without a network.
#[cfg(windows)]
pub fn network_id(salt: &[u8]) -> Option<NetworkId> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut len: u32 = 32 * 1024;
    let mut buf: Vec<u64> = Vec::new();
    for _ in 0..4 {
        buf = vec![0u64; (len as usize).div_ceil(8)];
        // SAFETY: the buffer holds `len` bytes, 8-aligned as the list needs.
        match unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut len) } {
            0 => break,
            111 => continue,
            _ => return None,
        }
    }
    let wide = |p: *const u16| -> String {
        if p.is_null() {
            return String::new();
        }
        // SAFETY: Windows gives NUL-terminated names that live as long as `buf`.
        unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count())) }
    };
    // The physical adapters with an IPv4 router: (Ethernet or Wi-Fi first, luid, router, network GUID).
    let mut found = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        // SAFETY: walking the list Windows filled in.
        let a = unsafe { &*cur };
        cur = a.Next;
        let adapter =
            Adapter { luid: 0, name: wide(a.FriendlyName), description: wide(a.Description), if_type: a.IfType, up: a.OperStatus == 1, ipv4: Vec::new(), ipv6: Vec::new(), dialup_vpn: false };
        let text = format!("{} {}", adapter.name, adapter.description).to_lowercase();
        if !adapter.up || adapter.if_type == IF_TYPE_TUNNEL || is_own(&adapter.name) || is_tunnel(&adapter) || VIRTUAL_OK.iter().any(|w| text.contains(w)) {
            continue;
        }
        let mut gateway = None;
        let mut g = a.FirstGatewayAddress;
        while !g.is_null() && gateway.is_none() {
            // SAFETY: the router entries of this adapter, in the same buffer.
            let ga = unsafe { &*g };
            let sa = ga.Address.lpSockaddr;
            if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                gateway = Some(Ipv4Addr::from(u32::from_be(unsafe { sin.sin_addr.S_un.S_addr })));
            }
            g = ga.Next;
        }
        let Some(gateway) = gateway.filter(|g| !g.is_unspecified()) else { continue };
        let guid = a.NetworkGuid;
        let mut id = guid.data1.to_le_bytes().to_vec();
        id.extend(guid.data2.to_le_bytes());
        id.extend(guid.data3.to_le_bytes());
        id.extend(guid.data4);
        found.push((!(a.IfType == 6 || a.IfType == 71), unsafe { a.Luid.Value }, gateway, id));
    }
    found.sort_by_key(|f| f.0);
    let (_, luid, gateway, guid) = found.into_iter().next()?;
    let mut table: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
    let mut mac = None;
    // SAFETY: Windows allocates the table, read below and freed with FreeMibTable.
    if unsafe { GetIpNetTable2(AF_INET, &mut table) } == 0 && !table.is_null() {
        let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
        mac = rows
            .iter()
            .find(|r| unsafe { r.InterfaceLuid.Value == luid && r.Address.si_family == AF_INET && Ipv4Addr::from(u32::from_be(r.Address.Ipv4.sin_addr.S_un.S_addr)) == gateway })
            .map(|r| r.PhysicalAddress[..(r.PhysicalAddressLength as usize).min(32)].to_vec())
            .filter(|m| m.len() == 6 && m.iter().any(|&b| b != 0));
        unsafe { FreeMibTable(table as *const _) };
    }
    let id = NetworkId { network: guid.iter().any(|&b| b != 0).then(|| key_of(salt, "network", &guid)), router: mac.map(|m| key_of(salt, "router", &m)) };
    (id.network.is_some() || id.router.is_some()).then_some(id)
}

#[cfg(target_os = "android")]
pub use crate::android::{metered, network_id};

#[cfg(not(any(windows, target_os = "android", target_os = "linux", target_os = "macos")))]
pub fn network_id(_salt: &[u8]) -> Option<NetworkId> {
    None
}

/// Whether Windows says the internet connection costs by the amount used: a phone plan, a hotspot or a link set as
/// metered, roaming, or over its data limit. False when Windows can't tell.
#[cfg(windows)]
pub fn metered() -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
    use windows_sys::core::{GUID, HRESULT};

    const CLSID_NETWORK_LIST_MANAGER: GUID = GUID::from_u128(0xdcb00c01_570f_4a9b_8d69_199fdba5723b);
    const IID_INETWORK_COST_MANAGER: GUID = GUID::from_u128(0xdcb00008_570f_4a9b_8d69_199fdba5723b);
    // NLM_CONNECTION_COST_FIXED, _VARIABLE, _OVERDATALIMIT and _ROAMING.
    const COSTLY: u32 = 0x2 | 0x4 | 0x1_0000 | 0x4_0000;
    // INetworkCostManager's first methods, after IUnknown's.
    #[repr(C)]
    struct Vtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_cost: unsafe extern "system" fn(*mut c_void, *mut u32, *const c_void) -> HRESULT,
    }
    // SAFETY: COM is set up and torn down on this thread, and the object is released after its one call.
    unsafe {
        let init = CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32);
        let mut cost = 0u32;
        let mut read = false;
        let mut mgr: *mut c_void = std::ptr::null_mut();
        if CoCreateInstance(&CLSID_NETWORK_LIST_MANAGER, std::ptr::null_mut(), CLSCTX_ALL, &IID_INETWORK_COST_MANAGER, &mut mgr) >= 0 && !mgr.is_null() {
            let vtbl = *(mgr as *const *const Vtbl);
            read = ((*vtbl).get_cost)(mgr, &mut cost, std::ptr::null()) >= 0;
            ((*vtbl).release)(mgr);
        }
        if init >= 0 {
            CoUninitialize();
        }
        read && cost & COSTLY != 0
    }
}

#[cfg(not(any(windows, target_os = "android", target_os = "linux", target_os = "macos")))]
pub fn metered() -> bool {
    false
}

/// The network this PC is on, as two keys: one from the network Windows says the adapter is on, and one from the
/// router's hardware address, which Windows may not know yet right after joining. Either can be missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkId {
    pub network: Option<String>,
    pub router: Option<String>,
}

/// What a network's key is made of, hashed with this install's own salt so the address can't be worked back from it.
pub fn key_of(salt: &[u8], kind: &str, raw: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"tunray network\0");
    h.update(salt);
    h.update(b"\0");
    h.update(kind.as_bytes());
    h.update(b"\0");
    h.update(raw);
    hex::encode(&h.finalize()[..12])
}

/// A new random salt for `key_of`, made once per install.
pub fn new_salt() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// Why a new adapter can't get IPv6 on this PC, when that can be told before making one. Bit 0x10 of
/// DisabledComponents turns IPv6 off on every interface but tunnels (0xFF includes it), and Windows applies it at boot.
pub fn ipv6_unusable() -> Option<String> {
    if let Some(v) = ipv6_disabled_components()
        && ipv6_off_by(v)
    {
        return Some(format!("the DisabledComponents setting ({v:#x}) turns IPv6 off on network adapters"));
    }
    #[cfg(target_os = "linux")]
    if ipv6_off_in_linux() {
        return Some("IPv6 is switched off in Linux's settings (disable_ipv6)".into());
    }
    if std::net::UdpSocket::bind((Ipv6Addr::LOCALHOST, 0)).is_err() {
        return Some("the system can't open an IPv6 socket on this PC".into());
    }
    None
}

/// Said of a failure when `lacks_ipv6` is true for the server.
pub const NO_IPV6: &str = "The server's address is IPv6, and this internet connection has none.";

/// Whether a server is dialled at an IPv6 address this PC can't reach: it has no route there, or only a local address
/// to send from. Connecting a UDP socket asks Windows for both and sends nothing.
pub fn lacks_ipv6(address: &str) -> bool {
    let Ok(ip) = address.trim_matches(['[', ']']).parse::<Ipv6Addr>() else { return false };
    let from = std::net::UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).and_then(|s| s.connect((ip, 443)).and_then(|()| s.local_addr()));
    match from {
        Ok(std::net::SocketAddr::V6(a)) => stays_local(*a.ip(), ip),
        Ok(_) => false,
        Err(_) => true,
    }
}

/// Whether nothing leads to the internet: no cable, Wi-Fi or mobile data. Asks only for a route and sends nothing, so a
/// network that is there but blocks everything doesn't count.
pub fn offline() -> bool {
    let from = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| s.connect((Ipv4Addr::new(1, 1, 1, 1), 443)).and_then(|()| s.local_addr()));
    match from {
        Ok(std::net::SocketAddr::V4(a)) if !a.ip().is_link_local() && !a.ip().is_unspecified() => {
            // Android asks for the app itself, which TunRay's own VPN leaves out.
            !cfg!(target_os = "android") && adapters().is_ok_and(|all| no_way_out(&all, *a.ip(), routed))
        }
        _ => lacks_ipv6("2606:4700:4700::1111"),
    }
}

/// A VPN's adapter keeps its route when the network under it is gone, and the system can keep the address and route of an
/// adapter whose cable is out. `from` is the address the system would send from.
pub fn no_way_out(all: &[Adapter], from: Ipv4Addr, routed: impl FnOnce(&[Adapter]) -> bool) -> bool {
    let tunnel = |a: &Adapter| is_tunnel(a) || is_own(&a.name);
    let ipv6 = |a: &Adapter| a.up && !tunnel(a) && a.ipv6.iter().any(|ip| ip.segments()[0] & 0xe000 == 0x2000);
    all.iter().any(|a| (tunnel(a) || !a.up) && a.ipv4.iter().any(|(ip, _)| *ip == from)) && !all.iter().any(ipv6) && !routed(all)
}

/// Whether the adapter `name` is known to be down. The system can keep its route all the same.
pub fn is_down(all: &[Adapter], name: &str) -> bool {
    all.iter().any(|a| a.name == name && !a.up)
}

/// Whether a default route is left without TunRay's own.
fn routed(_all: &[Adapter]) -> bool {
    #[cfg(windows)]
    return way_out(_all, &default_routes()).is_some();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return crate::unixnet::default_route().is_some_and(|(name, _)| !is_down(_all, &name));
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    true
}

/// Some routers hand out IPv6 addresses (fd00::/8) and a route without having IPv6 internet. Packets from such an
/// address to one on the internet (2000::/3) get no answer.
fn stays_local(from: Ipv6Addr, to: Ipv6Addr) -> bool {
    to.segments()[0] & 0xe000 == 0x2000 && (from.is_unique_local() || from.is_unicast_link_local())
}

#[cfg(test)]
mod ipv6_tests {
    use super::*;

    #[test]
    fn a_local_ipv6_address_does_not_reach_the_internet() {
        let ip = |s: &str| s.parse::<Ipv6Addr>().unwrap();
        for from in ["fd17:625c:f037:2::9", "fe80::1"] {
            assert!(stays_local(ip(from), ip("2606:4700:103::2")), "{from}");
        }
        assert!(!stays_local(ip("2001:db8::5"), ip("2606:4700:103::2")));
        assert!(!stays_local(ip("fd17:625c:f037:2::9"), ip("fd00::1")), "a server on the same network");
        assert!(!stays_local(ip("::1"), ip("::1")));
    }
}

pub fn ipv6_off_by(disabled_components: u32) -> bool {
    disabled_components & 0x10 != 0
}

#[cfg(windows)]
fn ipv6_disabled_components() -> Option<u32> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters").ok()?.get_value("DisabledComponents").ok()
}

#[cfg(not(windows))]
fn ipv6_disabled_components() -> Option<u32> {
    None
}

/// Testing a long list opens hundreds of connections at once, and measuring for decoys opens 32 for each address. A Mac
/// program may only have 256 files open until it asks for more, and past that every server would look dead.
#[cfg(unix)]
pub fn allow_many_files() {
    const WANTED: libc::rlim_t = 8192;
    // SAFETY: both calls only use the struct passed to them.
    unsafe {
        let mut l: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut l) != 0 || l.rlim_cur >= WANTED {
            return;
        }
        l.rlim_cur = WANTED.min(l.rlim_max);
        if libc::setrlimit(libc::RLIMIT_NOFILE, &l) != 0 {
            tracing::warn!("couldn't raise the open file limit: {}", std::io::Error::last_os_error());
        }
    }
}

/// Whether Linux has IPv6 switched off for new interfaces.
#[cfg(target_os = "linux")]
fn ipv6_off_in_linux() -> bool {
    ["all", "default"].iter().any(|s| std::fs::read_to_string(format!("/proc/sys/net/ipv6/conf/{s}/disable_ipv6")).is_ok_and(|v| v.trim() == "1"))
}

/// Windows' own background processes, which nobody makes a rule for.
const SYSTEM_PROCESSES: &[&str] = &[
    "[system process]",
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "conhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "ctfmon.exe",
    "runtimebroker.exe",
    "searchhost.exe",
    "searchindexer.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "dllhost.exe",
    "wmiprvse.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "memory compression",
    "secure system",
    "lsaiso.exe",
    "smartscreen.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "wudfhost.exe",
    "dashost.exe",
    "applicationframehost.exe",
    "systemsettings.exe",
    "useroobebroker.exe",
    "lockapp.exe",
    "backgroundtaskhost.exe",
    "cmd.exe",
    "tunray.exe",
    "tunrayd.exe",
    "tunray-svc.exe",
    "xray.exe",
    "openvpn.exe",
    "msedgewebview2.exe",
];

/// Apps that live in the Windows folder but that people still make rules for.
const WINDOWS_APPS: &[&str] = &["explorer.exe", "notepad.exe", "mspaint.exe", "mstsc.exe", "powershell.exe", "powershell_ise.exe", "curl.exe", "ssh.exe", "scp.exe", "sftp.exe", "ftp.exe", "wsl.exe"];

/// A running app for the picker. `exe` is the rule value, the rest is only for showing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunningApp {
    pub exe: String,
    pub name: String,
    pub path: String,
    /// A `data:image/png;base64,` URL of the 32x32 icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Outside the Windows folder, or one of the few Windows apps worth a rule.
fn worth_listing(exe: &str, path: &str, windir: &str) -> bool {
    let dir = format!("{}\\", windir.trim_end_matches(['\\', '/']).to_lowercase());
    !path.to_lowercase().starts_with(&dir) || WINDOWS_APPS.contains(&exe.to_lowercase().as_str())
}

/// One entry per exe name, whatever its case, sorted by friendly name.
fn tidy_apps(mut apps: Vec<RunningApp>) -> Vec<RunningApp> {
    let mut seen = std::collections::HashSet::new();
    apps.retain(|a| seen.insert(a.exe.to_lowercase()));
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.exe.to_lowercase()));
    apps
}

fn exe_stem(exe: &str) -> String {
    std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| exe.to_string())
}

/// Bitwise CRC-32 table for PNG chunks, built at compile time.
const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[n] = c;
        n += 1;
    }
    t
};

fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in parts.iter().flat_map(|p| p.iter()) {
        c = CRC_TABLE[((c ^ *b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// An RGBA image as PNG. The pixels go in uncompressed (stored deflate blocks), which is fine for 32x32 icons.
fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let row = w as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * h as usize);
    for line in rgba.chunks(row).take(h as usize) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(b) = blocks.next() {
        let len = b.len() as u16;
        z.push(blocks.peek().is_none() as u8);
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(b);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", &ihdr[..]), (b"IDAT", &z[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    }
    out
}

/// A 32-bit top-down BGRA bitmap as GetDIBits returns it.
struct Bits {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

/// Turns an icon's colour and mask bitmaps into straight RGBA.
/// Icons without an alpha channel take it from the AND mask, where a set bit means transparent.
fn icon_rgba(color: Option<Bits>, mask: Option<Bits>) -> Option<Bits> {
    let opaque = |m: &Bits, i: usize| m.px.get(i * 4).is_some_and(|&v| v == 0);
    match color {
        Some(mut c) => {
            let has_alpha = c.px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
            for (i, p) in c.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                p.swap(0, 2);
                if !has_alpha {
                    p[3] = match &mask {
                        Some(m) if m.w == c.w && m.h >= c.h => {
                            if opaque(m, i) {
                                255
                            } else {
                                0
                            }
                        }
                        _ => 255,
                    };
                }
            }
            Some(c)
        }
        // Monochrome icon: the mask is twice as tall, AND bits on top and XOR bits below.
        None => {
            let m = mask?;
            let (w, h) = (m.w, m.h / 2);
            let n = (w * h) as usize;
            if h == 0 || m.px.len() < n * 8 {
                return None;
            }
            let mut px = Vec::with_capacity(n * 4);
            for i in 0..n {
                let x = &m.px[(n + i) * 4..(n + i) * 4 + 4];
                if opaque(&m, i) {
                    px.extend_from_slice(&[x[2], x[1], x[0], 255]);
                } else if x[0] != 0 {
                    // Screen-inverting pixels have no colour of their own, so draw them black.
                    px.extend_from_slice(&[0, 0, 0, 255]);
                } else {
                    px.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
            Some(Bits { w, h, px })
        }
    }
}

#[cfg(windows)]
mod appinfo {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    use base64::Engine;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC};
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    use super::{Bits, encode_png, icon_rgba};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Full image path of a process, or None when it belongs to another user or is protected.
    pub fn image_path(pid: u32) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is checked before use and closed once. `len` holds the buffer size in characters on input,
        // and the written length on success, so the slice stays inside `buf`.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
            CloseHandle(h);
            (ok && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// FileDescription, then ProductName, from the exe's version info.
    fn version_name(path: &[u16]) -> Option<String> {
        // SAFETY: the version block is sized by GetFileVersionInfoSizeW and outlives every pointer VerQueryValueW
        // hands back into it. Each returned length is checked before the data is read.
        unsafe {
            let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let mut block = vec![0u8; size as usize];
            if GetFileVersionInfoW(path.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
                return None;
            }
            let query = |key: &str| -> Option<(*const u8, usize)> {
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                let k = wide(key);
                (VerQueryValueW(block.as_ptr().cast(), k.as_ptr(), &mut ptr, &mut len) != 0 && !ptr.is_null() && len > 0).then_some((ptr as *const u8, len as usize))
            };
            let mut langs: Vec<(u16, u16)> = Vec::new();
            if let Some((p, bytes)) = query("\\VarFileInfo\\Translation") {
                let pairs = std::slice::from_raw_parts(p as *const u16, bytes / 2);
                langs.extend(pairs.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])));
            }
            langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0000, 0x04B0)]);
            for key in ["FileDescription", "ProductName"] {
                for (lang, cp) in &langs {
                    let Some((p, chars)) = query(&format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{key}")) else { continue };
                    let s = std::slice::from_raw_parts(p as *const u16, chars);
                    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                    let text = String::from_utf16_lossy(&s[..end]).trim().to_string();
                    if !text.is_empty() {
                        return Some(text);
                    }
                }
            }
            None
        }
    }

    /// SAFETY: `dc` must be a valid memory DC and `hbm` a bitmap handle or null.
    unsafe fn read_bits(dc: HDC, hbm: HBITMAP) -> Option<Bits> {
        if hbm.is_null() {
            return None;
        }
        // SAFETY: GetObjectW fills a BITMAP of the size given. GetDIBits writes h rows of w 32-bit pixels,
        // which is exactly the buffer allocated, since the header asks for 32 bpp top-down.
        unsafe {
            let mut bm: BITMAP = std::mem::zeroed();
            if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, (&mut bm as *mut BITMAP).cast()) == 0 {
                return None;
            }
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            if !(1..=512).contains(&w) || !(1..=1024).contains(&h) {
                return None;
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader =
                BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
            let mut px = vec![0u8; w as usize * h as usize * 4];
            (GetDIBits(dc, hbm, 0, h as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) != 0).then_some(Bits { w: w as u32, h: h as u32, px })
        }
    }

    fn icon_data_url(path: &[u16]) -> Option<String> {
        // SAFETY: the icon and the bitmaps GetIconInfo creates are each released once, after the last read.
        let bits = unsafe {
            let mut icon: HICON = std::ptr::null_mut();
            if SHDefExtractIconW(path.as_ptr(), 0, 0, &mut icon, std::ptr::null_mut(), 32) != 0 || icon.is_null() {
                return None;
            }
            let mut ii: ICONINFO = std::mem::zeroed();
            let got = GetIconInfo(icon, &mut ii) != 0;
            DestroyIcon(icon);
            if !got {
                return None;
            }
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let bits = if dc.is_null() { None } else { icon_rgba(read_bits(dc, ii.hbmColor), read_bits(dc, ii.hbmMask)) };
            if !dc.is_null() {
                DeleteDC(dc);
            }
            for b in [ii.hbmColor, ii.hbmMask] {
                if !b.is_null() {
                    DeleteObject(b);
                }
            }
            bits?
        };
        if bits.px.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            return None;
        }
        Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(encode_png(bits.w, bits.h, &bits.px))))
    }

    type Info = (Option<String>, Option<String>);

    /// Friendly name and icon for an exe path, read once per path.
    pub fn describe(path: &str) -> Info {
        static CACHE: OnceLock<Mutex<HashMap<String, Info>>> = OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        let key = path.to_lowercase();
        if let Some(hit) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return hit.clone();
        }
        let w = wide(path);
        let info = (version_name(&w), icon_data_url(&w));
        cache.lock().unwrap_or_else(|e| e.into_inner()).insert(key, info.clone());
        info
    }
}

/// Apps running now, for picking one in an app rule. Each exe once, in the case Windows reports it, with a friendly name and icon.
#[cfg(windows)]
pub fn running_apps() -> Vec<RunningApp> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut procs: Vec<(u32, String)> = Vec::new();
    // SAFETY: a process snapshot read with its documented calls. The entry's size is set first and the handle closed once.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            procs.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    let windir = std::env::var("SystemRoot").or_else(|_| std::env::var("windir")).unwrap_or_else(|_| r"C:\Windows".into());
    let mut done = std::collections::HashSet::new();
    let mut apps = Vec::new();
    for (pid, exe) in procs {
        let lower = exe.to_lowercase();
        if exe.is_empty() || SYSTEM_PROCESSES.contains(&lower.as_str()) || done.contains(&lower) {
            continue;
        }
        // Another copy of the same exe may still open, so only a readable one marks the name as done.
        let Some(path) = appinfo::image_path(pid) else { continue };
        done.insert(lower);
        if !worth_listing(&exe, &path, &windir) {
            continue;
        }
        let (name, icon) = appinfo::describe(&path);
        apps.push(RunningApp { name: name.unwrap_or_else(|| exe_stem(&exe)), exe, path, icon });
    }
    tidy_apps(apps)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn running_apps() -> Vec<RunningApp> {
    Vec::new()
}

#[cfg(test)]
mod app_tests {
    use super::*;

    fn app(exe: &str, name: &str) -> RunningApp {
        RunningApp { exe: exe.into(), name: name.into(), path: format!(r"C:\Apps\{exe}"), icon: None }
    }

    #[test]
    fn checksums_match_known_values() {
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
        assert_eq!(crc32(&[b"IE", b"ND"]), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    /// Walks the PNG by hand: chunk CRCs, the zlib stored blocks and the Adler-32 must all check out.
    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let (mut at, mut ihdr, mut idat, mut kinds) = (8, Vec::new(), Vec::new(), Vec::new());
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let kind = &png[at + 4..at + 8];
            let data = &png[at + 8..at + 8 + len];
            let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32(&[kind, data]));
            match kind {
                b"IHDR" => ihdr = data.to_vec(),
                b"IDAT" => idat.extend_from_slice(data),
                _ => {}
            }
            kinds.push(String::from_utf8_lossy(kind).into_owned());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(&ihdr[8..], &[8, 6, 0, 0, 0]);
        assert_eq!(&idat[..2], &[0x78, 0x01]);
        assert_eq!(u16::from_be_bytes([0x78, 0x01]) % 31, 0);
        let (mut p, mut raw) = (2, Vec::new());
        loop {
            let last = idat[p] & 1;
            assert_eq!(idat[p] >> 1, 0, "stored block");
            let len = u16::from_le_bytes([idat[p + 1], idat[p + 2]]);
            assert_eq!(!len, u16::from_le_bytes([idat[p + 3], idat[p + 4]]));
            raw.extend_from_slice(&idat[p + 5..p + 5 + len as usize]);
            p += 5 + len as usize;
            if last == 1 {
                break;
            }
        }
        assert_eq!(u32::from_be_bytes(idat[p..p + 4].try_into().unwrap()), adler32(&raw));
        let w = u32::from_be_bytes(ihdr[0..4].try_into().unwrap());
        let h = u32::from_be_bytes(ihdr[4..8].try_into().unwrap());
        let mut px = Vec::new();
        for line in raw.chunks(w as usize * 4 + 1) {
            assert_eq!(line[0], 0, "filter none");
            px.extend_from_slice(&line[1..]);
        }
        (w, h, px)
    }

    #[test]
    fn png_round_trips() {
        let px: Vec<u8> = (0..32 * 32 * 4).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(decode(&encode_png(32, 32, &px)), (32, 32, px));
        // Bigger than one 64 KiB stored block.
        let big = vec![200u8; 200 * 100 * 4];
        assert_eq!(decode(&encode_png(200, 100, &big)), (200, 100, big));
    }

    #[test]
    fn and_mask_gives_alpha() {
        // 2x1 colour with no alpha. Mask: first pixel shows, second is transparent.
        let color = Bits { w: 2, h: 1, px: vec![10, 20, 30, 0, 40, 50, 60, 0] };
        let mask = Bits { w: 2, h: 1, px: vec![0, 0, 0, 0, 255, 255, 255, 0] };
        assert_eq!(icon_rgba(Some(color), Some(mask)).unwrap().px, [30, 20, 10, 255, 60, 50, 40, 0]);
        // Real alpha wins over the mask.
        let color = Bits { w: 1, h: 1, px: vec![1, 2, 3, 128] };
        let mask = Bits { w: 1, h: 1, px: vec![255, 255, 255, 0] };
        assert_eq!(icon_rgba(Some(color), Some(mask)).unwrap().px, [3, 2, 1, 128]);
        // Monochrome: AND row on top, XOR row below. Opaque white, transparent, inverted.
        let mask = Bits { w: 3, h: 2, px: vec![0, 0, 0, 0, 255, 255, 255, 0, 255, 255, 255, 0, 255, 255, 255, 0, 0, 0, 0, 0, 255, 255, 255, 0] };
        let out = icon_rgba(None, Some(mask)).unwrap();
        assert_eq!((out.w, out.h), (3, 1));
        assert_eq!(out.px, [255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 255]);
    }

    #[test]
    fn apps_dedupe_by_exe_and_sort_by_name() {
        let out = tidy_apps(vec![
            app("Telegram.exe", "Telegram Desktop"),
            app("chrome.exe", "Google Chrome"),
            app("TELEGRAM.EXE", "Other"),
            app("Code.exe", "Visual Studio Code"),
            app("brave.exe", "brave"),
        ]);
        let names: Vec<_> = out.iter().map(|a| (a.exe.as_str(), a.name.as_str())).collect();
        assert_eq!(names, [("brave.exe", "brave"), ("chrome.exe", "Google Chrome"), ("Telegram.exe", "Telegram Desktop"), ("Code.exe", "Visual Studio Code")]);
    }

    #[test]
    fn windows_folder_apps_are_left_out_unless_known() {
        assert!(worth_listing("chrome.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Windows"));
        assert!(!worth_listing("sihost2.exe", r"C:\WINDOWS\System32\sihost2.exe", r"C:\Windows"));
        assert!(worth_listing("Explorer.EXE", r"C:\Windows\explorer.exe", r"C:\Windows\"));
        assert!(worth_listing("app.exe", r"C:\WindowsApps\app.exe", r"C:\Windows"));
        assert_eq!(exe_stem("Telegram.exe"), "Telegram");
    }

    #[test]
    fn disabled_components_turn_adapter_ipv6_off_only_with_bit_0x10() {
        for (v, off) in [(0x00, false), (0x01, false), (0x20, false), (0x10, true), (0x11, true), (0xFF, true)] {
            assert_eq!(ipv6_off_by(v), off, "{v:#x}");
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "reads this machine's processes"]
    fn running_apps_live() {
        let t = std::time::Instant::now();
        let first = running_apps();
        let cold = t.elapsed();
        let t = std::time::Instant::now();
        let apps = running_apps();
        let warm = t.elapsed();
        println!("count {} (first call {}), cold {cold:?}, warm {warm:?}, with icon {}", apps.len(), first.len(), apps.iter().filter(|a| a.icon.is_some()).count());
        for a in &apps {
            println!("  {} | {} | icon {}", a.name, a.exe, a.icon.as_ref().map_or("no".to_string(), |i| format!("{} bytes", i.len())));
        }
        assert!(!apps.is_empty());
    }
}
