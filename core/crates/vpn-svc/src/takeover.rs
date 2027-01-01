// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Other VPNs that take all traffic, and the clean way to disconnect each. The service looks for them itself, so no
//! request can name a program, a service or a connection.

use std::time::Duration;

/// How long a VPN gets to disconnect.
const GONE_IN: Duration = Duration::from_secs(8);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

pub struct Other {
    pub label: String,
    adapter: String,
    /// How to disconnect it, or None when only its own app can.
    off: Option<Off>,
}

/// The command that does it.
#[cfg(not(windows))]
type Off = Vec<String>;

#[cfg(windows)]
enum Off {
    /// A connection from Windows' own VPN settings, by its name.
    Ras(String),
    /// The service that runs a WireGuard tunnel.
    Service(String),
}

impl Other {
    pub fn can_end(&self) -> bool {
        self.off.is_some()
    }
}

/// Whether a user of this computer may turn off what an administrator set up.
#[cfg(target_os = "linux")]
pub fn is_admin(uid: u32) -> bool {
    uid == 0 || vpn_core::unixnet::output("id", &["-nG", &uid.to_string()]).is_some_and(|g| in_admin_group(&g))
}

#[cfg(any(target_os = "linux", test))]
fn in_admin_group(groups: &str) -> bool {
    groups.split_whitespace().any(|g| matches!(g, "sudo" | "wheel" | "admin"))
}

/// `find`, with a second look when a VPN is connected but doesn't take all traffic. It may have just connected, and its
/// routes come after its adapter.
pub fn look() -> Vec<Other> {
    let found = find();
    if !found.is_empty() || !vpn_core::netenv::adapters().is_ok_and(|l| l.iter().any(vpn_core::netenv::vpn_connected)) {
        return found;
    }
    std::thread::sleep(LOOK_AGAIN);
    find()
}

/// The connected VPNs that take all traffic. One that only leads to some networks, such as Tailscale without an exit
/// node, isn't listed.
#[cfg(target_os = "linux")]
pub fn find() -> Vec<Other> {
    use vpn_core::netenv;
    let adapters = netenv::adapters().unwrap_or_default();
    let vpns: Vec<_> = adapters.iter().filter(|a| netenv::vpn_connected(a)).collect();
    if vpns.is_empty() {
        return Vec::new();
    }
    // Where the system would send traffic for a few public addresses. One of them may have a route of its own.
    let ways: Vec<u64> = [[1, 1, 1, 1], [8, 8, 8, 8], [9, 9, 9, 9]].into_iter().filter_map(|ip| vpn_core::unixnet::route_index(ip.into()).ok().flatten()).collect();
    vpns.into_iter()
        .filter(|a| ways.iter().filter(|w| **w == a.luid).count() >= 2)
        .map(|a| {
            let off = linux::off(a);
            // The adapter's name, such as tun0, says little.
            let openvpn = off.as_ref().and_then(|c| c.last()).is_some_and(|unit| unit.starts_with("openvpn"));
            Other { label: if openvpn { "OpenVPN".into() } else { netenv::vpn_label(a) }, adapter: a.name.clone(), off }
        })
        .collect()
}

#[cfg(windows)]
pub fn find() -> Vec<Other> {
    use vpn_core::netenv;
    let adapters = netenv::adapters().unwrap_or_default();
    let vpns: Vec<_> = adapters.iter().filter(|a| netenv::vpn_connected(a)).collect();
    if vpns.is_empty() {
        return Vec::new();
    }
    let ways: Vec<u64> = [[1, 1, 1, 1], [8, 8, 8, 8], [9, 9, 9, 9]].into_iter().filter_map(|ip| win::way_to(ip.into())).collect();
    vpns.into_iter().filter(|a| ways.iter().filter(|w| **w == a.luid).count() >= 2).map(|a| Other { label: netenv::vpn_label(a), adapter: a.name.clone(), off: win::off(a) }).collect()
}

#[cfg(windows)]
pub use win::is_admin;

#[cfg(not(any(windows, target_os = "linux")))]
pub fn find() -> Vec<Other> {
    Vec::new()
}

/// Disconnects them, and gives the names of those still connected after a few seconds.
pub fn end(list: &[Other]) -> Vec<String> {
    for o in list {
        let Some(off) = &o.off else { continue };
        match turn_off(off) {
            Ok(()) => tracing::info!("asked {} to disconnect", o.label),
            Err(e) => tracing::warn!("{} couldn't be disconnected: {e:#}", o.label),
        }
    }
    let t0 = std::time::Instant::now();
    loop {
        // An unreadable list says nothing, so it counts as still connected.
        let up = vpn_core::netenv::adapters().ok();
        let still = |o: &&Other| up.as_ref().is_none_or(|l| l.iter().any(|a| a.name == o.adapter && a.up)) || o.off.as_ref().is_some_and(still_running);
        let left: Vec<String> = list.iter().filter(still).map(|o| o.label.clone()).collect();
        if left.is_empty() || t0.elapsed() >= GONE_IN {
            return left;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(windows)]
use win::{still_running, turn_off};

/// Nothing of these VPNs outlives their adapter.
#[cfg(not(windows))]
fn still_running(_: &Off) -> bool {
    false
}

#[cfg(not(windows))]
fn turn_off(off: &Off) -> anyhow::Result<()> {
    use anyhow::Context;
    let (program, args) = off.split_first().context("no command")?;
    let r = std::process::Command::new(program).args(args).env("LC_ALL", "C").stdin(std::process::Stdio::null()).output()?;
    anyhow::ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr).trim());
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use anyhow::{Context, Result, ensure};
    use vpn_core::netenv::Adapter;
    use windows_service::service::{ServiceAccess, ServiceState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
    use windows_sys::Win32::Foundation::{HANDLE, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestRoute2, MIB_IPFORWARD_ROW2};
    use windows_sys::Win32::NetworkManagement::Rras::{HRASCONN, RASCONNW, RasEnumConnectionsW, RasHangUpW};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_INET};
    use windows_sys::Win32::Security::{GetTokenInformation, IsWellKnownSid, SID_AND_ATTRIBUTES, TOKEN_GROUPS, TOKEN_QUERY, TokenGroups, WinBuiltinAdministratorsSid};
    use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;
    use windows_sys::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};

    use super::Off;

    const GROUP_ENABLED: u32 = 0x4;
    /// An administrator's program that isn't elevated has the group this way.
    const GROUP_DENY_ONLY: u32 = 0x10;

    /// Whether the program on the other end of the pipe belongs to an administrator of this PC, elevated or not. Any
    /// doubt counts as no.
    pub fn is_admin(pipe: HANDLE) -> bool {
        // SAFETY: each handle is checked before it's owned, and the buffer is aligned and as long as Windows asked for.
        unsafe {
            let mut pid = 0u32;
            if GetNamedPipeClientProcessId(pipe, &mut pid) == 0 {
                return false;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return false;
            }
            let process = OwnedHandle::from_raw_handle(process);
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(process.as_raw_handle(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let token = OwnedHandle::from_raw_handle(token);
            let mut len = 0u32;
            GetTokenInformation(token.as_raw_handle(), TokenGroups, std::ptr::null_mut(), 0, &mut len);
            if (len as usize) < std::mem::size_of::<TOKEN_GROUPS>() {
                return false;
            }
            let mut buf = vec![0u64; (len as usize).div_ceil(8)];
            if GetTokenInformation(token.as_raw_handle(), TokenGroups, buf.as_mut_ptr().cast(), len, &mut len) == 0 {
                return false;
            }
            let groups = buf.as_ptr().cast::<TOKEN_GROUPS>();
            let list = std::slice::from_raw_parts((&raw const (*groups).Groups).cast::<SID_AND_ATTRIBUTES>(), (*groups).GroupCount as usize);
            list.iter().any(|g| g.Attributes & (GROUP_ENABLED | GROUP_DENY_ONLY) != 0 && IsWellKnownSid(g.Sid, WinBuiltinAdministratorsSid) != 0)
        }
    }

    /// The adapter Windows would send traffic to this address through.
    pub fn way_to(ip: std::net::Ipv4Addr) -> Option<u64> {
        // SAFETY: plain data that Windows fills in, and the address is a valid IPv4 one.
        unsafe {
            let mut dest: SOCKADDR_INET = std::mem::zeroed();
            dest.Ipv4.sin_family = AF_INET;
            dest.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
            let mut best: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
            let mut source: SOCKADDR_INET = std::mem::zeroed();
            (GetBestRoute2(std::ptr::null(), 0, std::ptr::null(), &dest, 0, &mut best, &mut source) == NO_ERROR).then_some(best.InterfaceLuid.Value)
        }
    }

    pub fn off(a: &Adapter) -> Option<Off> {
        if a.dialup_vpn {
            return ras().iter().any(|(_, name)| *name == a.name).then(|| Off::Ras(a.name.clone()));
        }
        // The WireGuard app names a tunnel's service after the tunnel, as it does the adapter.
        let service = format!("WireGuardTunnel${}", a.name);
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).ok()?;
        let state = manager.open_service(&service, ServiceAccess::QUERY_STATUS).ok()?.query_status().ok()?.current_state;
        (state == ServiceState::Running).then_some(Off::Service(service))
    }

    /// A WireGuard tunnel can block other traffic until its service is gone, a moment after its adapter.
    pub fn still_running(off: &Off) -> bool {
        let Off::Service(name) = off else { return false };
        let Ok(manager) = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT) else { return false };
        manager.open_service(name, ServiceAccess::QUERY_STATUS).is_ok_and(|s| s.query_status().is_ok_and(|st| st.current_state != ServiceState::Stopped))
    }

    pub fn turn_off(off: &Off) -> Result<()> {
        match off {
            Off::Ras(name) => {
                let (conn, _) = ras().into_iter().find(|(_, n)| n == name).context("it isn't connected any more")?;
                // SAFETY: the handle is the one Windows just listed.
                let rc = unsafe { RasHangUpW(conn) };
                ensure!(rc == 0, "Windows gave error {rc}");
            }
            Off::Service(name) => {
                let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
                manager.open_service(name, ServiceAccess::STOP)?.stop()?;
            }
        }
        Ok(())
    }

    /// The connections from Windows' own VPN settings that are on, with their names.
    fn ras() -> Vec<(HRASCONN, String)> {
        let size = std::mem::size_of::<RASCONNW>() as u32;
        let mut list: Vec<RASCONNW> = (0..16)
            .map(|_| {
                // SAFETY: RASCONNW is plain data, and dwSize tells Windows which version this is.
                let mut c: RASCONNW = unsafe { std::mem::zeroed() };
                c.dwSize = size;
                c
            })
            .collect();
        let (mut bytes, mut count) = (size * list.len() as u32, 0u32);
        // SAFETY: the buffer holds as many entries as `bytes` says.
        if unsafe { RasEnumConnectionsW(list.as_mut_ptr(), &mut bytes, &mut count) } != 0 {
            return Vec::new();
        }
        let text = |w: &[u16]| String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())]);
        list.iter().take(count as usize).filter(|c| text(&c.szDeviceType).eq_ignore_ascii_case("vpn")).map(|c| (c.hrasconn, text(&c.szEntryName))).collect()
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;

    use vpn_core::netenv::Adapter;
    use vpn_core::unixnet::output;

    /// The way the VPN was started decides how it ends. None for one that no service manager knows, such as an app of
    /// its own or a program started by hand.
    pub fn off(a: &Adapter) -> Option<Vec<String>> {
        let cmd = |c: &[&str]| Some(c.iter().map(|s| s.to_string()).collect());
        if let Some(uuid) = network_manager(a) {
            return cmd(&["nmcli", "--wait", "5", "connection", "down", "uuid", &uuid]);
        }
        if let Some(unit) = unit_of(&a.name) {
            return cmd(&["systemctl", "stop", "--no-block", &unit]);
        }
        // It runs commands from its config, so only one that nobody but root can change. Outside the service's own
        // sandbox, which can't write /etc.
        let config = format!("/etc/wireguard/{}.conf", a.name);
        let safe = |p: &str| vpn_svc::secure::root_only(Path::new(p)).is_ok();
        if a.description == "wireguard" && super::plain_name(&a.name) && safe("/etc/wireguard") && safe(&config) {
            return cmd(&["systemd-run", "--quiet", "--collect", "wg-quick", "down", &a.name]);
        }
        None
    }

    fn network_manager(a: &Adapter) -> Option<String> {
        let active = super::nm_active(&output("nmcli", &["-t", "-f", "UUID,TYPE,DEVICE", "connection", "show", "--active"])?);
        active
            .into_iter()
            .find(|(uuid, kind, device)| match kind.as_str() {
                // It lists tunnels that something else made too, and then only says that it took them down.
                "wireguard" => *device == a.name && output("nmcli", &["-t", "-f", "DEVICE,STATE", "device"]).is_some_and(|t| !super::made_elsewhere(&t, &a.name)),
                // A VPN connection lists the adapter under it, so its address tells which tunnel is its own.
                "vpn" => output("nmcli", &["-g", "IP4.ADDRESS", "connection", "show", "uuid", uuid]).is_some_and(|ips| a.ipv4.iter().any(|(ip, _)| super::lists(&ips, *ip))),
                _ => false,
            })
            .map(|(uuid, ..)| uuid)
    }

    /// The running wg-quick or OpenVPN service that holds the adapter.
    fn unit_of(adapter: &str) -> Option<String> {
        let units = output("systemctl", &["list-units", "--plain", "--no-legend", "--state=active", "wg-quick@*", "openvpn-client@*", "openvpn@*"])?;
        let units: Vec<&str> = units.lines().filter_map(|l| l.split_whitespace().next()).collect();
        let wg = format!("wg-quick@{adapter}.service");
        if units.contains(&wg.as_str()) {
            return Some(wg);
        }
        units.into_iter().filter(|u| u.starts_with("openvpn")).find(|u| holds(u, adapter)).map(str::to_string)
    }

    fn holds(unit: &str, adapter: &str) -> bool {
        let Some(pid) = output("systemctl", &["show", "--value", "-p", "MainPID", unit]).and_then(|p| p.trim().parse::<u32>().ok()).filter(|p| *p > 0) else { return false };
        std::fs::read_dir(format!("/proc/{pid}/fdinfo"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|f| std::fs::read_to_string(f.path()).is_ok_and(|t| t.lines().any(|l| l.strip_prefix("iff:").is_some_and(|n| n.trim() == adapter))))
    }
}

/// UUID, type and adapter of NetworkManager's active connections.
#[cfg(any(target_os = "linux", test))]
fn nm_active(text: &str) -> Vec<(String, String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, ':');
            Some((f.next()?.to_string(), f.next()?.to_string(), f.next()?.to_string()))
        })
        .collect()
}

/// Whether NetworkManager only watches the adapter. A VPN of its own can show its adapter that way too.
#[cfg(any(target_os = "linux", test))]
fn made_elsewhere(text: &str, adapter: &str) -> bool {
    text.lines().any(|l| l.strip_prefix(adapter).and_then(|r| r.strip_prefix(':')).is_some_and(|s| s.contains("externally")))
}

/// Whether a list such as `10.8.0.2/24 | 10.9.0.1/32` holds the address.
#[cfg(any(target_os = "linux", test))]
fn lists(ips: &str, ip: std::net::Ipv4Addr) -> bool {
    ips.split(['|', '\n']).any(|x| x.trim().split('/').next().is_some_and(|x| x.parse() == Ok(ip)))
}

#[cfg(any(target_os = "linux", test))]
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 15 && !name.starts_with(['-', '.']) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_managers_list_is_read() {
        let l = nm_active("1b2c:wireguard:wg0\n3d4e:vpn:enp0s3\n5f6a:802-3-ethernet:enp0s3\n\n");
        assert_eq!(l.len(), 3);
        assert_eq!(l[0], ("1b2c".into(), "wireguard".into(), "wg0".into()));
        assert!(lists("10.8.0.2/24 | 10.9.0.1/32\n", "10.9.0.1".parse().unwrap()));
        assert!(!lists("10.8.0.20/24\n", "10.8.0.2".parse().unwrap()));
        assert!(!lists("", "10.8.0.2".parse().unwrap()));
        let devices = "wg0:connected (externally)\nwg01:connected\nenp0s3:unmanaged\n";
        assert!(made_elsewhere(devices, "wg0") && !made_elsewhere(devices, "wg01") && !made_elsewhere(devices, "wg"));
    }

    #[test]
    fn only_administrators_and_plain_names_pass() {
        assert!(in_admin_group("tester adm sudo") && in_admin_group("me wheel\n"));
        assert!(!in_admin_group("tester sudoers users") && !in_admin_group(""));
        assert!(plain_name("wg0") && plain_name("de-fra_1.a"));
        for bad in ["", "-x", "../x", "a b", "a;b", "sixteen-letters-"] {
            assert!(!plain_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_vpn_without_a_way_off_is_named() {
        let o = Other { label: "Other".into(), adapter: "gone".into(), off: None };
        assert!(!o.can_end());
        // Its adapter isn't there, so it counts as gone.
        assert!(end(&[o]).is_empty());
    }
}
