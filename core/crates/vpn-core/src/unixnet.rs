// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! `netenv`'s view of this computer on Linux and macOS: interfaces, the way out, running apps.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::process::{Command, Stdio};

use crate::netenv::{Adapter, Conflict, NetworkId, RunningApp};

const ETHERNET: u32 = 6;
#[cfg(any(target_os = "linux", test))]
const WIFI: u32 = 71;
const LOOPBACK: u32 = 24;
const TUNNEL: u32 = 131;
const OTHER: u32 = 1;

/// A tool's output when it ran and succeeded. Never waits for input.
pub fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn is_elevated() -> bool {
    // SAFETY: geteuid has no arguments and can't fail.
    unsafe { libc::geteuid() == 0 }
}

struct Found {
    up: bool,
    ipv4: Vec<(Ipv4Addr, u8)>,
    ipv6: Vec<Ipv6Addr>,
}

pub fn adapters() -> anyhow::Result<Vec<Adapter>> {
    let mut found: BTreeMap<String, Found> = BTreeMap::new();
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs allocates the list, which is read below and freed once.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut cur = head;
        while !cur.is_null() {
            let a = &*cur;
            cur = a.ifa_next;
            let name = std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy().into_owned();
            let flags = a.ifa_flags as i32;
            let up = flags & libc::IFF_UP != 0 && flags & libc::IFF_RUNNING != 0;
            let f = found.entry(name).or_insert(Found { up, ipv4: Vec::new(), ipv6: Vec::new() });
            if a.ifa_addr.is_null() {
                continue;
            }
            match (*a.ifa_addr).sa_family as i32 {
                libc::AF_INET => {
                    let ip = (*(a.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr;
                    let mask = if a.ifa_netmask.is_null() { u32::MAX } else { (*(a.ifa_netmask as *const libc::sockaddr_in)).sin_addr.s_addr };
                    f.ipv4.push((Ipv4Addr::from(u32::from_be(ip)), mask.count_ones() as u8));
                }
                libc::AF_INET6 => f.ipv6.push(Ipv6Addr::from((*(a.ifa_addr as *const libc::sockaddr_in6)).sin6_addr.s6_addr)),
                _ => {}
            }
        }
        libc::freeifaddrs(head);
    }
    let way_out = default_route().map(|(name, _)| name);
    let mut out: Vec<Adapter> = found
        .into_iter()
        .map(|(name, f)| {
            let (if_type, description) = kind(&name, way_out.as_deref() == Some(&name));
            Adapter { luid: index_of(&name), description, if_type, up: f.up, ipv4: f.ipv4, ipv6: f.ipv6, dialup_vpn: false, name }
        })
        .collect();
    // The interface the internet is on comes first, so "the first physical adapter" is the right one.
    out.sort_by_key(|a| way_out.as_deref() != Some(&a.name));
    Ok(out)
}

fn index_of(name: &str) -> u64 {
    let Ok(c) = std::ffi::CString::new(name) else { return 0 };
    // SAFETY: a NUL-terminated name that lives through the call.
    u64::from(unsafe { libc::if_nametoindex(c.as_ptr()) })
}

/// An interface's type, in Windows' numbers as `Adapter` uses them, and what it is in words.
#[cfg(target_os = "linux")]
fn kind(name: &str, way_out: bool) -> (u32, String) {
    let dir = std::path::Path::new("/sys/class/net").join(name);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let devtype = read("uevent").lines().find_map(|l| l.strip_prefix("DEVTYPE=").map(str::to_string)).unwrap_or_default();
    let is_virtual = std::fs::read_link(&dir).is_ok_and(|t| t.to_string_lossy().contains("/virtual/"));
    linux_kind(read("type").trim(), &devtype, dir.join("tun_flags").exists(), is_virtual, way_out)
}

#[cfg(any(target_os = "linux", test))]
fn linux_kind(arp_type: &str, devtype: &str, tun: bool, is_virtual: bool, way_out: bool) -> (u32, String) {
    match arp_type {
        "772" => (LOOPBACK, "loopback".into()),
        _ if devtype == "wireguard" => (TUNNEL, "wireguard".into()),
        // IFF_NO_PI tunnels and other interfaces without a link layer.
        "65534" if tun => (TUNNEL, "tun device".into()),
        "65534" => (TUNNEL, "tunnel".into()),
        "1" if devtype == "wlan" => (WIFI, "Wi-Fi".into()),
        // A bridge the internet is on counts as the real adapter. Docker's and other virtual ones don't.
        "1" if !is_virtual || way_out => (ETHERNET, "Ethernet".into()),
        _ => (OTHER, if devtype.is_empty() { "virtual".into() } else { devtype.into() }),
    }
}

#[cfg(target_os = "macos")]
fn kind(name: &str, _way_out: bool) -> (u32, String) {
    let word = name.trim_end_matches(|c: char| c.is_ascii_digit());
    match word {
        "lo" => (LOOPBACK, "loopback".into()),
        "en" => (ETHERNET, "Ethernet or Wi-Fi".into()),
        "utun" | "ipsec" | "tun" => (TUNNEL, "tun device".into()),
        _ => (OTHER, word.into()),
    }
}

/// The interface and IPv4 router that traffic leaves through without TunRay.
#[cfg(target_os = "linux")]
pub fn default_route() -> Option<(String, Option<Ipv4Addr>)> {
    best_default(&std::fs::read_to_string("/proc/net/route").ok()?)
}

/// Reads `/proc/net/route`: the default route with the lowest metric that isn't on TunRay's own interface.
#[cfg(any(target_os = "linux", test))]
fn best_default(table: &str) -> Option<(String, Option<Ipv4Addr>)> {
    table
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let flags = u32::from_str_radix(f.get(3)?, 16).ok()?;
            if f[1] != "00000000" || f.get(7) != Some(&"00000000") || flags & 1 == 0 || crate::netenv::is_own(f[0]) {
                return None;
            }
            let gateway = Ipv4Addr::from(u32::from_str_radix(f[2], 16).ok()?.to_ne_bytes());
            Some((f[6].parse::<u32>().ok()?, f[0].to_string(), (!gateway.is_unspecified()).then_some(gateway)))
        })
        .min_by_key(|r| r.0)
        .map(|(_, name, gateway)| (name, gateway))
}

#[cfg(target_os = "macos")]
pub fn default_route() -> Option<(String, Option<Ipv4Addr>)> {
    netstat_default(&output("/usr/sbin/netstat", &["-rn", "-f", "inet"])?)
}

/// Reads `netstat -rn`'s table: the first default route that isn't on TunRay's own interface.
#[cfg(any(target_os = "macos", test))]
fn netstat_default(table: &str) -> Option<(String, Option<Ipv4Addr>)> {
    table.lines().find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.first() == Some(&"default") && f.len() >= 4 && !crate::netenv::is_own(f[3])).then(|| (f[3].to_string(), f[1].parse().ok()))
    })
}

/// The resolvers the network gave the way out, as numbers. Empty when they can't be read. TunRay's own, set while VPN
/// mode runs, belong to its adapter and aren't among them.
#[cfg(target_os = "linux")]
pub fn network_resolvers() -> Vec<IpAddr> {
    let Some((name, _)) = default_route() else { return Vec::new() };
    if let Some(t) = output("resolvectl", &["dns", &name]) {
        let found = link_resolvers(&t);
        if !found.is_empty() {
            return found;
        }
    }
    let found = output("nmcli", &["-g", "IP4.DNS,IP6.DNS", "device", "show", &name]).map(|t| nm_resolvers(&t)).unwrap_or_default();
    if !found.is_empty() {
        return found;
    }
    // One file for all adapters, which may name TunRay's or another VPN's resolver.
    if adapters().unwrap_or_default().iter().any(|a| a.up && (crate::netenv::is_own(&a.name) || crate::netenv::is_tunnel(a))) {
        return Vec::new();
    }
    file_resolvers(&std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default())
}

#[cfg(target_os = "macos")]
pub fn network_resolvers() -> Vec<IpAddr> {
    let Some((name, _)) = default_route() else { return Vec::new() };
    output("/usr/sbin/scutil", &["--dns"]).map(|t| scoped_resolvers(&t, &name)).unwrap_or_default()
}

/// A resolver another program can ask too: not this computer's own, and not one that needs an adapter's name.
fn usable(text: &str) -> Option<IpAddr> {
    let ip: IpAddr = text.trim().parse().ok()?;
    let local = matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local());
    (!ip.is_loopback() && !ip.is_unspecified() && !local).then_some(ip)
}

/// Reads `resolvectl dns eth0`: `Link 2 (eth0): 192.0.2.1 192.0.2.2#name`.
#[cfg(any(target_os = "linux", test))]
fn link_resolvers(text: &str) -> Vec<IpAddr> {
    let Some((_, list)) = text.split_once("): ") else { return Vec::new() };
    list.split_whitespace().filter_map(|w| usable(w.split('#').next()?)).collect()
}

/// Reads `nmcli -g IP4.DNS,IP6.DNS`: addresses with ` | ` between them, colons escaped.
#[cfg(any(target_os = "linux", test))]
fn nm_resolvers(text: &str) -> Vec<IpAddr> {
    text.lines().flat_map(|l| l.split('|')).filter_map(|w| usable(&w.replace('\\', ""))).collect()
}

#[cfg(any(target_os = "linux", test))]
fn file_resolvers(text: &str) -> Vec<IpAddr> {
    text.lines().filter_map(|l| usable(l.trim().strip_prefix("nameserver")?)).collect()
}

/// Reads `scutil --dns`: the resolvers of `name` in the list for each adapter, which comes after the shared one.
#[cfg(any(target_os = "macos", test))]
fn scoped_resolvers(text: &str, name: &str) -> Vec<IpAddr> {
    let Some((_, scoped)) = text.split_once("(for scoped queries)") else { return Vec::new() };
    let on = format!("({name})");
    let of = |block: &str| -> Vec<IpAddr> { block.lines().filter(|l| l.trim_start().starts_with("nameserver[")).filter_map(|l| usable(l.split_once(" : ")?.1)).collect() };
    scoped.split("resolver #").find(|b| b.lines().any(|l| l.trim_start().starts_with("if_index") && l.trim_end().ends_with(&on))).map(of).unwrap_or_default()
}

/// The interface index the system would send `dest` through, or None without a route. Nothing is sent.
pub fn route_index(dest: IpAddr) -> anyhow::Result<Option<u64>> {
    let any: IpAddr = if dest.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let from = match UdpSocket::bind((any, 0)).and_then(|s| s.connect((dest, 443)).and_then(|()| s.local_addr())) {
        Ok(a) => a.ip(),
        Err(_) => return Ok(None),
    };
    Ok(adapters()?.into_iter().find(|a| a.ipv4.iter().any(|(ip, _)| IpAddr::V4(*ip) == from) || a.ipv6.iter().any(|ip| IpAddr::V6(*ip) == from)).map(|a| a.luid))
}

pub fn scan(our_proxy: bool) -> Vec<Conflict> {
    let foreign = if our_proxy { None } else { crate::sysproxy::read_system().ok().filter(|s| s.enable == 1).and_then(|s| s.server) };
    crate::netenv::conflicts(&adapters().unwrap_or_default(), foreign.as_deref())
}

/// A name for the network this computer is on, from its router's hardware address. Hashed as on Windows.
pub fn network_id(salt: &[u8]) -> Option<NetworkId> {
    let (_, gateway) = default_route()?;
    let mac = router_mac(gateway?)?;
    Some(NetworkId { network: None, router: Some(crate::netenv::key_of(salt, "router", &mac)) })
}

#[cfg(target_os = "linux")]
fn router_mac(gateway: Ipv4Addr) -> Option<Vec<u8>> {
    let table = std::fs::read_to_string("/proc/net/arp").ok()?;
    let gateway = gateway.to_string();
    table.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|f| f.first() == Some(&gateway.as_str())).and_then(|f| parse_mac(f.get(3)?))
}

#[cfg(target_os = "macos")]
fn router_mac(gateway: Ipv4Addr) -> Option<Vec<u8>> {
    let text = output("/usr/sbin/arp", &["-n", &gateway.to_string()])?;
    text.split_whitespace().skip_while(|w| *w != "at").nth(1).and_then(parse_mac)
}

/// `aa:bb:cc:dd:ee:ff`, or with macOS' single digits (`a:b:c:d:e:f`).
fn parse_mac(text: &str) -> Option<Vec<u8>> {
    let mac = text.split(':').map(|b| u8::from_str_radix(b, 16)).collect::<Result<Vec<_>, _>>().ok()?;
    (mac.len() == 6 && mac.iter().any(|&b| b != 0)).then_some(mac)
}

/// Whether NetworkManager counts the connection as metered. False when nothing can say.
#[cfg(target_os = "linux")]
pub fn metered() -> bool {
    let Some((name, _)) = default_route() else { return false };
    output("nmcli", &["-g", "GENERAL.METERED", "device", "show", &name]).is_some_and(|t| t.trim().starts_with("yes"))
}

#[cfg(target_os = "macos")]
pub fn metered() -> bool {
    false
}

/// The user's running apps that have a menu entry, for picking one in an app rule. `exe` is the program's file name,
/// which is what Xray matches.
#[cfg(target_os = "linux")]
pub fn running_apps() -> Vec<RunningApp> {
    use std::os::unix::fs::MetadataExt;
    let entries = desktop_entries();
    // SAFETY: getuid has no arguments and can't fail.
    let me = unsafe { libc::getuid() };
    let mut apps: BTreeMap<String, RunningApp> = BTreeMap::new();
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) || p.metadata().map(|m| m.uid()).ok() != Some(me) {
            continue;
        }
        let Ok(path) = std::fs::read_link(p.path().join("exe")) else { continue };
        let Some(exe) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let started_as = std::fs::read(p.path().join("cmdline")).ok().and_then(|c| c.split(|b| *b == 0).next().map(|a| file_name(&String::from_utf8_lossy(a))));
        let folder = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned());
        // Launchers are often a script or a link next to the real program: /usr/bin/firefox starts /usr/lib/firefox/firefox-bin.
        let entry = [Some(exe.clone()), started_as, folder].into_iter().flatten().find_map(|n| entries.get(&n));
        if exe.starts_with("tunray") || exe.starts_with("WebKit") {
            continue;
        }
        if let Some((name, icon)) = entry {
            apps.entry(exe.clone()).or_insert_with(|| RunningApp { name: name.clone(), path: path.to_string_lossy().into_owned(), icon: icon.as_deref().and_then(icon_url), exe });
        }
    }
    let mut apps: Vec<_> = apps.into_values().collect();
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.exe.clone()));
    apps
}

#[cfg(any(target_os = "linux", test))]
fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

#[cfg(target_os = "linux")]
fn data_dirs() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter().chain(shared.split(':').map(Into::into)).chain(["/var/lib/snapd/desktop".into(), "/var/lib/flatpak/exports/share".into()]).collect()
}

/// Menu entries by the program they start: its name and icon.
#[cfg(target_os = "linux")]
fn desktop_entries() -> BTreeMap<String, (String, Option<String>)> {
    let mut out = BTreeMap::new();
    for f in data_dirs().iter().filter_map(|d| std::fs::read_dir(d.join("applications")).ok()).flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "desktop")
            && let Ok(text) = std::fs::read_to_string(f.path())
            && let Some((exe, name, icon)) = desktop_entry(&text)
        {
            out.entry(exe).or_insert((name, icon));
        }
    }
    out
}

/// The program, name and icon of a `.desktop` file. None for one that isn't shown in menus.
#[cfg(any(target_os = "linux", test))]
fn desktop_entry(text: &str) -> Option<(String, String, Option<String>)> {
    let main: Vec<(&str, &str)> =
        text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('[')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let get = |k: &str| main.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
    if get("Type") != Some("Application") || get("NoDisplay") == Some("true") {
        return None;
    }
    let mut words = get("Exec")?.split_whitespace().map(|w| w.trim_matches('"'));
    let mut program = words.next()?;
    // env NAME=value program
    if file_name(program) == "env" {
        program = words.find(|w| !w.contains('=') && !w.starts_with('-'))?;
    }
    Some((file_name(program), get("Name")?.to_string(), get("Icon").map(str::to_string)))
}

#[cfg(target_os = "linux")]
fn icon_url(icon: &str) -> Option<String> {
    use base64::Engine;
    let given = std::path::PathBuf::from(icon);
    let path = if given.is_absolute() {
        given
    } else {
        let sizes = ["48x48", "64x64", "32x32", "128x128", "256x256", "scalable"];
        let themed = data_dirs().into_iter().flat_map(|d| {
            let pixmap = d.join("pixmaps").join(format!("{icon}.png"));
            sizes.iter().map(move |s| d.join("icons/hicolor").join(s).join("apps").join(format!("{icon}.{}", if *s == "scalable" { "svg" } else { "png" }))).chain([pixmap])
        });
        themed.into_iter().find(|p| p.exists())?
    };
    let mime = match path.extension()?.to_str()? {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    if std::fs::metadata(&path).ok()?.len() > 128 * 1024 {
        return None;
    }
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(path).ok()?)))
}

#[cfg(target_os = "macos")]
pub fn running_apps() -> Vec<RunningApp> {
    let Some(list) = output("/bin/ps", &["-xo", "comm="]) else { return Vec::new() };
    let mut apps: BTreeMap<String, RunningApp> = BTreeMap::new();
    for path in list.lines() {
        if let Some((exe, name)) = app_bundle(path)
            && !name.starts_with("TunRay")
            && !path.starts_with("/System/Library/CoreServices/")
        {
            apps.entry(exe.clone()).or_insert_with(|| RunningApp { exe, name, path: path.to_string(), icon: None });
        }
    }
    let mut apps: Vec<_> = apps.into_values().collect();
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

/// The program and app name of `/Applications/Name.app/Contents/MacOS/program`. Helpers inside an app don't count.
#[cfg(any(target_os = "macos", test))]
fn app_bundle(path: &str) -> Option<(String, String)> {
    let (bundle, exe) = path.split_once(".app/Contents/MacOS/")?;
    (!exe.contains('/') && !exe.is_empty()).then(|| (exe.to_string(), bundle.rsplit('/').next().unwrap_or(bundle).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_route_with_the_lowest_metric_wins_and_ours_never_does() {
        let table = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
            wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
            eth0\t00000000\t0102A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
            TunRay\t00000000\t00000000\t0001\t0\t0\t1\t00000000\t0\t0\t0\n\
            eth0\t0002A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        let own = crate::netenv::OWN_ADAPTER;
        let (name, gateway) = best_default(&table.replace("TunRay", own)).unwrap();
        assert_eq!(name, "eth0");
        if cfg!(target_endian = "little") {
            assert_eq!(gateway, Some(Ipv4Addr::new(192, 168, 2, 1)));
        }
        assert_eq!(best_default("Iface\n"), None);
    }

    #[test]
    fn interfaces_are_told_apart() {
        assert_eq!(linux_kind("1", "wlan", false, false, true).0, WIFI);
        assert_eq!(linux_kind("1", "", false, false, false).0, ETHERNET);
        assert_eq!(linux_kind("1", "bridge", false, true, false).0, OTHER);
        assert_eq!(linux_kind("1", "bridge", false, true, true).0, ETHERNET);
        assert_eq!(linux_kind("65534", "", true, true, false), (TUNNEL, "tun device".into()));
        assert_eq!(linux_kind("65534", "wireguard", false, true, false).1, "wireguard");
        assert_eq!(linux_kind("772", "", false, true, false).0, LOOPBACK);
    }

    #[test]
    fn netstat_gives_the_first_real_default() {
        let t = "Routing tables\n\nInternet:\nDestination Gateway Flags Netif Expire\ndefault 192.168.1.1 UGScg en0\ndefault link#20 UCSIg bridge100 !\n";
        assert_eq!(netstat_default(t), Some(("en0".into(), Some(Ipv4Addr::new(192, 168, 1, 1)))));
    }

    #[test]
    fn hardware_addresses_parse_with_one_or_two_digits() {
        assert_eq!(parse_mac("0:1b:2:aa:b:c"), Some(vec![0, 0x1b, 2, 0xaa, 0xb, 0xc]));
        assert_eq!(parse_mac("00:00:00:00:00:00"), None);
        assert_eq!(parse_mac("(incomplete)"), None);
    }

    #[test]
    fn menu_entries_name_the_program_they_start() {
        let e = "[Desktop Entry]\nType=Application\nName=Firefox Web Browser\nExec=env MOZ=1 /usr/bin/firefox %u\nIcon=firefox\n[Desktop Action new]\nName=New\nExec=other\n";
        assert_eq!(desktop_entry(e), Some(("firefox".into(), "Firefox Web Browser".into(), Some("firefox".into()))));
        assert_eq!(desktop_entry("[Desktop Entry]\nType=Application\nNoDisplay=true\nName=x\nExec=x\n"), None);
    }

    #[test]
    fn mac_apps_are_read_from_their_bundle() {
        assert_eq!(app_bundle("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"), Some(("Google Chrome".into(), "Google Chrome".into())));
        assert_eq!(app_bundle("/usr/sbin/cupsd"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn loopback_is_listed_and_routed() {
        let lo = adapters().unwrap().into_iter().find(|a| a.name == "lo").unwrap();
        assert!(lo.ipv4.contains(&(Ipv4Addr::LOCALHOST, 8)));
        assert_eq!(route_index(Ipv4Addr::LOCALHOST.into()).unwrap(), Some(lo.luid));
    }

    #[test]
    fn a_networks_resolvers_are_read_from_each_tool() {
        let ips = |l: &[&str]| l.iter().map(|t| t.parse().unwrap()).collect::<Vec<IpAddr>>();
        assert_eq!(link_resolvers("Link 2 (enp0s3): 192.0.2.1 198.51.100.1#dns.example 2001:db8::3 fe80::1%2 127.0.0.1\n"), ips(&["192.0.2.1", "198.51.100.1", "2001:db8::3"]));
        assert!(link_resolvers("Link 43 (up0):\n").is_empty());
        assert_eq!(nm_resolvers("192.0.2.1 | 192.0.2.2\n2001\\:db8\\:\\:3\n"), ips(&["192.0.2.1", "192.0.2.2", "2001:db8::3"]));
        assert_eq!(file_resolvers("# made by hand\nnameserver 127.0.0.53\nnameserver 192.0.2.1\nsearch lan\n"), ips(&["192.0.2.1"]));
        let mac = "DNS configuration\n\nresolver #1\n  nameserver[0] : 1.1.1.1\n  if_index : 20 (utun1989)\n\nDNS configuration (for scoped queries)\n\nresolver #1\n  nameserver[0] : 192.0.2.1\n  nameserver[1] : fe80::1%en0\n  if_index : 6 (en0)\n  flags    : Scoped, Request A records\n\nresolver #2\n  nameserver[0] : 1.1.1.1\n  if_index : 20 (utun1989)\n";
        assert_eq!(scoped_resolvers(mac, "en0"), ips(&["192.0.2.1"]));
        assert!(scoped_resolvers(mac, "en1").is_empty());
    }
}
