//! Read-only view of adapters, other VPN or proxy apps, and a free subnet for our TUN adapter.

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

/// Our own adapter, once TUN exists, must not count as a conflict.
pub const OWN_ADAPTER: &str = "TunRay";
/// OpenVPN's adapter in VPN mode. Xray's TUN on OWN_ADAPTER sits in front of it, so rules apply to OpenVPN too.
pub const OVPN_ADAPTER: &str = "TunRay OpenVPN";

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

/// The other VPN's adapter, to chain through when its firewall blocks the physical adapter.
pub fn other_vpn(adapters: &[Adapter]) -> Option<String> {
    adapters.iter().find(|a| a.up && is_tunnel(a) && a.ipv4.iter().any(|(ip, _)| !ip.is_link_local())).map(|a| a.name.clone())
}

/// An app that is only running, with no active adapter and no Windows proxy, isn't in the way, so it isn't listed.
pub fn conflicts(adapters: &[Adapter], foreign_proxy: Option<&str>) -> Vec<Conflict> {
    let mut out = Vec::new();
    for a in adapters.iter().filter(|a| a.up && is_tunnel(a)) {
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
            name: "Windows proxy".into(),
            detail: format!("Another app has set a Windows proxy ({server}). This app will put it back when you disconnect."),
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

/// Exactly one active tunnel with a real address. With two or more, VPN mode refuses rather than guess.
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
    let candidates = (19..=31u8).map(|b| Ipv4Addr::new(172, b, 0, 0)).chain((200..=250u8).step_by(10).map(|b| Ipv4Addr::new(10, b, 0, 0))).chain([Ipv4Addr::new(192, 168, 250, 0)]);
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
    let vpn_dialups = ras_vpn_names();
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
        let name = wide(a.FriendlyName);
        let dialup_vpn = a.IfType == IF_TYPE_PPP && vpn_dialups.iter().any(|n| n.eq_ignore_ascii_case(&name));
        out.push(Adapter { luid: unsafe { a.Luid.Value }, name, description: wide(a.Description), if_type: a.IfType, up: a.OperStatus == 1, ipv4, dialup_vpn });
        cur = a.Next;
    }
    Ok(out)
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// `our_proxy` is true while this app owns the Windows proxy setting.
#[cfg(windows)]
pub fn scan(our_proxy: bool) -> Vec<Conflict> {
    let adapters = adapters().unwrap_or_default();
    let foreign = if our_proxy { None } else { crate::sysproxy::read_system().ok().filter(|s| s.enable == 1).and_then(|s| s.server) };
    conflicts(&adapters, foreign.as_deref())
}

#[cfg(not(windows))]
pub fn scan(_our_proxy: bool) -> Vec<Conflict> {
    Vec::new()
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

/// Names of the apps running now, for picking one in an app rule. Each name once, in the case Windows reports it.
#[cfg(windows)]
pub fn running_apps() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut names: Vec<String> = Vec::new();
    // SAFETY: a process snapshot read with its documented calls. The entry's size is set first and the handle closed once.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            let lower = name.to_lowercase();
            if !name.is_empty() && !SYSTEM_PROCESSES.contains(&lower.as_str()) && !names.iter().any(|n| n.to_lowercase() == lower) {
                names.push(name);
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

#[cfg(not(windows))]
pub fn running_apps() -> Vec<String> {
    Vec::new()
}
