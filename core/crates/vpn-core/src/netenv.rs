//! Read-only view of the network environment: adapters, other VPN or proxy apps, and a free
//! subnet for our TUN adapter. Nothing here changes the system.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adapter {
    pub luid: u64,
    pub name: String,
    pub description: String,
    pub if_type: u32,
    pub up: bool,
    pub ipv4: Vec<(Ipv4Addr, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    VpnAdapter,
    ProxyApp,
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

/// Our own adapter, once TUN exists, must not count as a conflict.
pub const OWN_ADAPTER: &str = "TunRay";

const TUNNEL_WORDS: &[&str] = &["wintun", "wireguard", "tap-windows", "tap adapter", "openvpn", "tun ", "hotspot shield", "nordlynx", "proton", "expressvpn", "mullvad", "cloudflare warp", "zerotier", "tailscale", "sing-box", "clash", "mihomo"];
const VIRTUAL_OK: &[&str] = &["hyper-v", "vethernet", "loopback", "virtualbox host-only", "vmware", "bluetooth", "wi-fi direct", "kernel debug"];

/// Known clients that set up their own TUN or system proxy, matched on the executable name.
const PROXY_APPS: &[(&str, &str)] = &[
    ("v2rayn.exe", "v2rayN"),
    ("nekobox.exe", "NekoBox"),
    ("nekoray.exe", "NekoRay"),
    ("throne.exe", "Throne"),
    ("clash-verge.exe", "Clash Verge"),
    ("verge-mihomo.exe", "Clash Verge (mihomo)"),
    ("clash verge.exe", "Clash Verge"),
    ("flclash.exe", "FlClash"),
    ("hiddify.exe", "Hiddify"),
    ("sing-box.exe", "sing-box"),
    ("mihomo.exe", "mihomo"),
    ("hsscp.exe", "Hotspot Shield"),
    ("openvpn.exe", "OpenVPN"),
    ("wireguard.exe", "WireGuard"),
];

/// Cores that clients such as v2rayN, NekoRay or Clash Verge start for themselves.
const BARE_CORES: &[&str] = &["sing-box", "mihomo", "Clash Verge (mihomo)"];
const BUNDLERS: &[&str] = &["v2rayN", "NekoBox", "NekoRay", "Throne", "Clash Verge", "FlClash", "Hiddify"];

pub fn is_tunnel(a: &Adapter) -> bool {
    let text = format!("{} {}", a.name, a.description).to_lowercase();
    if a.name == OWN_ADAPTER || VIRTUAL_OK.iter().any(|w| text.contains(w)) {
        return false;
    }
    TUNNEL_WORDS.iter().any(|w| text.contains(w)) || (a.if_type == IF_TYPE_TUNNEL && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local()))
}

/// Combines what was found into plain-language conflicts. `foreign_proxy` is a Windows proxy
/// that another app set (host:port), if any.
pub fn conflicts(adapters: &[Adapter], processes: &[String], foreign_proxy: Option<&str>) -> Vec<Conflict> {
    let mut out = Vec::new();
    for a in adapters.iter().filter(|a| a.up && is_tunnel(a)) {
        let addr = a.ipv4.first().map(|(ip, p)| format!(" at {ip}/{p}")).unwrap_or_default();
        out.push(Conflict {
            kind: ConflictKind::VpnAdapter,
            name: a.name.clone(),
            detail: format!("Another VPN adapter is active ({}{addr}). Real delay still works; TCP ping may show the path to that VPN instead of your server.", a.description),
            blocks_tun: true,
        });
    }
    let mut seen = Vec::new();
    let found: Vec<&str> = processes.iter().filter_map(|p| PROXY_APPS.iter().find(|(exe, _)| exe.eq_ignore_ascii_case(p)).map(|(_, l)| *l)).collect();
    // A bare core next to a client that bundles it is that client's engine, not a second app.
    let has_client = found.iter().any(|l| BUNDLERS.contains(l));
    for label in found {
        if has_client && BARE_CORES.contains(&label) {
            continue;
        }
        if !seen.contains(&label) {
            seen.push(label);
            out.push(Conflict {
                kind: ConflictKind::ProxyApp,
                name: label.to_string(),
                detail: format!("{label} is running. If it uses VPN or system-proxy mode, it will fight this app over your traffic."),
                blocks_tun: false,
            });
        }
    }
    if let Some(server) = foreign_proxy {
        out.push(Conflict {
            kind: ConflictKind::SystemProxy,
            name: "Windows proxy".into(),
            detail: format!("Another app has set a Windows proxy ({server}). This app will put it back when you disconnect."),
            blocks_tun: false,
        });
    }
    out
}

/// The other VPN's adapter that VPN mode can chain through: exactly one active tunnel with a real
/// address. With two or more, VPN mode refuses rather than guess.
pub fn chain_adapter(adapters: &[Adapter]) -> Option<Adapter> {
    let mut up = adapters.iter().filter(|a| a.up && is_tunnel(a) && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local()));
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
    let candidates = (19..=31u8)
        .map(|b| Ipv4Addr::new(172, b, 0, 0))
        .chain((200..=250u8).step_by(10).map(|b| Ipv4Addr::new(10, b, 0, 0)))
        .chain([Ipv4Addr::new(192, 168, 250, 0)]);
    candidates.map(|ip| (ip, 30)).find(|c| !used.iter().any(|u| overlaps(*c, *u)))
}

#[cfg(windows)]
pub fn adapters() -> anyhow::Result<Vec<Adapter>> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};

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
    let mut out = Vec::new();
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        let a = unsafe { &*cur };
        let mut ipv4 = Vec::new();
        let mut u = a.FirstUnicastAddress;
        while !u.is_null() {
            let ua = unsafe { &*u };
            let sa = ua.Address.lpSockaddr;
            if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                let raw = unsafe { sin.sin_addr.S_un.S_addr };
                ipv4.push((Ipv4Addr::from(u32::from_be(raw)), ua.OnLinkPrefixLength));
            }
            u = ua.Next;
        }
        out.push(Adapter { luid: unsafe { a.Luid.Value }, name: wide(a.FriendlyName), description: wide(a.Description), if_type: a.IfType, up: a.OperStatus == 1, ipv4 });
        cur = a.Next;
    }
    Ok(out)
}

#[cfg(windows)]
pub fn processes() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push(String::from_utf16_lossy(&e.szExeFile[..n]));
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// True when this process runs with administrator rights, which VPN mode needs.
#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Scans the system. `our_proxy` is true while this app owns the Windows proxy setting.
#[cfg(windows)]
pub fn scan(our_proxy: bool) -> Vec<Conflict> {
    let adapters = adapters().unwrap_or_default();
    let foreign = if our_proxy {
        None
    } else {
        crate::sysproxy::read_system()
            .ok()
            .filter(|s| s.enable == 1)
            .and_then(|s| s.server)
    };
    conflicts(&adapters, &processes(), foreign.as_deref())
}

#[cfg(not(windows))]
pub fn scan(_our_proxy: bool) -> Vec<Conflict> {
    Vec::new()
}
