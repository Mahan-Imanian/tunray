// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Other VPNs that take all traffic, and the clean way to disconnect each. The service looks for them itself, so no
//! request can name a program, a service or a connection.

use std::time::Duration;

/// How long a VPN gets to disconnect.
const GONE_IN: Duration = Duration::from_secs(8);

pub struct Other {
    pub label: String,
    adapter: String,
    /// The command that disconnects it, or None when only its own app can.
    off: Option<Vec<String>>,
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

#[cfg(not(target_os = "linux"))]
pub fn find() -> Vec<Other> {
    Vec::new()
}

/// Disconnects them, and gives the names of those still connected after a few seconds.
pub fn end(list: &[Other]) -> Vec<String> {
    for o in list {
        let Some((program, args)) = o.off.as_ref().and_then(|c| c.split_first()) else { continue };
        let done = std::process::Command::new(program).args(args).env("LC_ALL", "C").stdin(std::process::Stdio::null()).output();
        match done {
            Ok(r) if r.status.success() => tracing::info!("asked {} to disconnect", o.label),
            Ok(r) => tracing::warn!("{} couldn't be disconnected: {}", o.label, String::from_utf8_lossy(&r.stderr).trim()),
            Err(e) => tracing::warn!("{} couldn't be disconnected: {e}", o.label),
        }
    }
    let t0 = std::time::Instant::now();
    loop {
        // An unreadable list says nothing, so it counts as still connected.
        let up = vpn_core::netenv::adapters().ok();
        let still = |o: &&Other| up.as_ref().is_none_or(|l| l.iter().any(|a| a.name == o.adapter && a.up));
        let left: Vec<String> = list.iter().filter(still).map(|o| o.label.clone()).collect();
        if left.is_empty() || t0.elapsed() >= GONE_IN {
            return left;
        }
        std::thread::sleep(Duration::from_millis(100));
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
