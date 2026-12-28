// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! What VPN mode checks before it counts as on, after Xray owns its port: the adapter this start made, then the
//! routes that send traffic into it. Lookups and real traffic are checked by the caller.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use vpn_core::OS;
use vpn_core::netenv::{self, Adapter};
use vpn_core::xray::process::{CoreEvent, Supervisor};

/// Addresses whose route must lead into the adapter. Two, so one odd host route on the PC can't decide it alone.
const IPV4_TARGETS: [Ipv4Addr; 2] = [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(8, 8, 8, 8)];
const IPV6_TARGET: Ipv6Addr = Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111);
const ADAPTER_LIMIT: Duration = Duration::from_secs(15);
/// From when a missing adapter is looked for among the devices, to catch a broken one before Wintun's own 15 s.
const BROKEN_CHECK_AFTER: Duration = Duration::from_secs(3);
/// Xray sets its routes before the adapter's address, so they should already be there. This only covers a slow PC.
const ROUTE_LIMIT: Duration = Duration::from_secs(3);
/// Before Windows 10, Windows first checks that no other device has a new address, about 3 s for IPv4, and has no route
/// through the adapter until it's done. Xray's request to skip that check only counts from Windows 10 on.
const ADDRESS_LIMIT: Duration = Duration::from_secs(12);
/// Xray 26.11.9 sets up IPv4 and then IPv6 in one pass, so the IPv6 address follows the IPv4 one at once. When it
/// doesn't, Xray is retrying a step Windows refused, once a second, and fails after 15 tries.
const IPV6_LIMIT: Duration = Duration::from_secs(4);

/// The adapter's IPv6 address, as `TUN_IPV6` gives it.
fn tun_ipv6() -> Ipv6Addr {
    vpn_core::xray::config::TUN_IPV6.split_once('/').and_then(|(ip, _)| ip.parse().ok()).unwrap_or(Ipv6Addr::UNSPECIFIED)
}

/// What Xray says and does while its adapter comes up: its setup lines and whether it stopped. Xray 26.11.9 exits
/// when the TUN's setup fails, after the local ports may already be open, and the supervisor then starts it again.
pub struct XrayWatch {
    said: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>,
    stopped: std::sync::Arc<std::sync::atomic::AtomicBool>,
    running: tokio::sync::watch::Receiver<bool>,
    pid: tokio::sync::watch::Receiver<u32>,
    first_pid: u32,
    task: tokio::task::JoinHandle<()>,
}

impl XrayWatch {
    pub fn new(supervisor: &Supervisor) -> Self {
        let said = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
        let stopped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut rx = supervisor.events.subscribe();
        let task = {
            let (said, stopped) = (said.clone(), stopped.clone());
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(CoreEvent::Log(line)) => {
                            if let Some(l) = setup_line(&line) {
                                let mut said = said.lock().unwrap_or_else(|e| e.into_inner());
                                if said.len() == 3 {
                                    said.pop_front();
                                }
                                said.push_back(l);
                            }
                        }
                        Ok(CoreEvent::Exited { .. } | CoreEvent::GaveUp { .. }) => stopped.store(true, std::sync::atomic::Ordering::Relaxed),
                        Ok(CoreEvent::Started { .. }) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                    }
                }
            })
        };
        let first_pid = *supervisor.pid.borrow();
        Self { said, stopped, running: supervisor.running.clone(), pid: supervisor.pid.clone(), first_pid, task }
    }

    /// Xray stopped since the watch began, even if the supervisor has started it again.
    pub fn stopped(&self) -> bool {
        self.stopped.load(std::sync::atomic::Ordering::Relaxed) || !*self.running.borrow() || *self.pid.borrow() != self.first_pid
    }

    /// The last lines Xray printed about its adapter, on one line.
    pub fn said(&self) -> Option<String> {
        let said = self.said.lock().unwrap_or_else(|e| e.into_inner());
        (!said.is_empty()).then(|| said.iter().cloned().collect::<Vec<_>>().join(" | "))
    }

    fn with_said(&self, text: String) -> String {
        match self.said() {
            Some(said) => format!("{text}. Xray said: {said}"),
            None => text,
        }
    }
}

impl Drop for XrayWatch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A line of Xray's about its adapter's setup, without its timestamp. Lines that can name sites are never kept: only
/// its own TUN notes, the setup retries, a failed start and Wintun's lines.
pub fn setup_line(line: &str) -> Option<String> {
    let line = line.trim();
    let wanted = ["[tun]", "Interface configuration failed", "Failed to start", "Creating adapter", "existing driver"].iter().any(|m| line.contains(m));
    if !wanted || line.contains(" accepted ") {
        return None;
    }
    let b = line.as_bytes();
    let stamped = b.len() > 27 && b[4] == b'/' && b[7] == b'/' && b[10] == b' ' && b[13] == b':';
    let rest = if stamped { line.split_once(' ').and_then(|(_, r)| r.split_once(' ')).map_or(line, |(_, r)| r) } else { line };
    Some(rest.chars().take(300).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdapterState {
    Missing,
    Down,
    Unaddressed,
    /// An adapter with TunRay's name, but not the address this start gave it: another copy's, or a leftover.
    Foreign(Vec<Ipv4Addr>),
    /// It has this start's IPv4 address, but not yet the IPv6 one it was given.
    NoIpv6(u64),
    Ready(u64),
}

/// `ipv6` is whether this start gave the adapter its IPv6 address.
pub fn own_adapter(list: &[Adapter], subnet: (Ipv4Addr, u8), ipv6: bool) -> AdapterState {
    let Some(a) = list.iter().find(|a| a.name == netenv::OWN_ADAPTER) else { return AdapterState::Missing };
    if !a.up {
        return AdapterState::Down;
    }
    if a.ipv4.is_empty() {
        return AdapterState::Unaddressed;
    }
    let mask = u32::MAX.checked_shl(32 - u32::from(subnet.1)).unwrap_or(0);
    if !a.ipv4.iter().any(|(ip, _)| u32::from(*ip) & mask == u32::from(subnet.0) & mask) {
        return AdapterState::Foreign(a.ipv4.iter().map(|(ip, _)| *ip).collect());
    }
    if ipv6 && !a.ipv6.contains(&tun_ipv6()) { AdapterState::NoIpv6(a.luid) } else { AdapterState::Ready(a.luid) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    Tunnel,
    /// Windows would send it through this other interface.
    Elsewhere(u64),
    Absent,
    Unknown(String),
}

pub fn route_verdict(best: Result<Option<u64>>, tun: u64) -> Route {
    match best {
        Ok(Some(luid)) if luid == tun => Route::Tunnel,
        Ok(Some(luid)) => Route::Elsewhere(luid),
        Ok(None) => Route::Absent,
        Err(e) => Route::Unknown(format!("{e:#}")),
    }
}

/// The routes' verdict: an error when no target goes into the adapter, otherwise notes about the ones that don't.
/// A host route to one target, such as another VPN's own DNS server, doesn't stop the rest going through. A route
/// that can't be read isn't a pass either: the traffic check that follows decides.
pub fn judge_routes(verdicts: &[(Ipv4Addr, Route)], name: impl Fn(u64) -> String) -> Result<Vec<String>, String> {
    let through = verdicts.iter().any(|(_, r)| *r == Route::Tunnel);
    let mut notes = Vec::new();
    for (ip, r) in verdicts {
        match r {
            Route::Tunnel => {}
            Route::Elsewhere(other) if through => notes.push(format!("traffic for {ip} alone would leave through {}, not the VPN adapter", name(*other))),
            Route::Absent if through => notes.push(format!("{OS} has no route to {ip} alone")),
            Route::Elsewhere(other) => {
                return Err(format!(
                    "{OS} would send traffic for {ip} past the VPN adapter, through {}. Another app's routes are more specific than TunRay's, so VPN mode would not carry that traffic",
                    name(*other)
                ));
            }
            Route::Absent => return Err(format!("{OS} has no route to {ip} through the VPN adapter, so VPN mode would not carry traffic")),
            Route::Unknown(e) => notes.push(format!("couldn't confirm the route to {ip} goes through the VPN adapter: {e}")),
        }
    }
    Ok(notes)
}

/// The interface Windows would send to `dest` through, by LUID. `None` when it has no route there.
#[cfg(windows)]
pub fn best_route(dest: IpAddr) -> Result<Option<u64>> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestRoute2, MIB_IPFORWARD_ROW2};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};
    const ERROR_NOT_FOUND: u32 = 1168;
    const ERROR_NETWORK_UNREACHABLE: u32 = 1231;
    const ERROR_HOST_UNREACHABLE: u32 = 1232;
    // SAFETY: one IP Helper call with an address and rows owned here, zeroed and then filled as the API asks.
    unsafe {
        let mut d: SOCKADDR_INET = std::mem::zeroed();
        match dest {
            IpAddr::V4(ip) => {
                d.Ipv4.sin_family = AF_INET;
                d.Ipv4.sin_addr.S_un.S_addr = u32::from(ip).to_be();
            }
            IpAddr::V6(ip) => {
                d.Ipv6.sin6_family = AF_INET6;
                d.Ipv6.sin6_addr.u.Byte = ip.octets();
            }
        }
        let mut best: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
        let mut source: SOCKADDR_INET = std::mem::zeroed();
        match GetBestRoute2(std::ptr::null(), 0, std::ptr::null(), &d, 0, &mut best, &mut source) {
            0 => Ok(Some(best.InterfaceLuid.Value)),
            ERROR_NOT_FOUND | ERROR_NETWORK_UNREACHABLE | ERROR_HOST_UNREACHABLE => Ok(None),
            rc => bail!("{OS} couldn't look up the route to {dest}: error {rc}"),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn best_route(dest: IpAddr) -> Result<Option<u64>> {
    vpn_core::unixnet::route_index(dest)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn best_route(_dest: IpAddr) -> Result<Option<u64>> {
    bail!("routes can't be read on this system")
}

/// Whether Windows is done checking an address it was given. None when it can't say.
#[cfg(windows)]
fn address_usable(luid: u64, ip: Ipv4Addr) -> Option<bool> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetUnicastIpAddressEntry, InitializeUnicastIpAddressEntry, MIB_UNICASTIPADDRESS_ROW};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, IpDadStateDeprecated, IpDadStatePreferred};
    // SAFETY: one IP Helper call with a row owned here, set up by the API's own initialiser.
    unsafe {
        let mut row: MIB_UNICASTIPADDRESS_ROW = std::mem::zeroed();
        InitializeUnicastIpAddressEntry(&mut row);
        row.InterfaceLuid.Value = luid;
        row.Address.Ipv4.sin_family = AF_INET;
        row.Address.Ipv4.sin_addr.S_un.S_addr = u32::from(ip).to_be();
        (GetUnicastIpAddressEntry(&mut row) == 0).then_some(row.DadState == IpDadStatePreferred || row.DadState == IpDadStateDeprecated)
    }
}

#[cfg(not(windows))]
fn address_usable(_luid: u64, _ip: Ipv4Addr) -> Option<bool> {
    None
}

/// Whether to go on waiting for a route. `usable_for` is how long the adapter's address has been usable, if it is.
fn keep_waiting(waited: Duration, usable_for: Option<Duration>) -> bool {
    waited < ADDRESS_LIMIT && usable_for.is_none_or(|d| d < ROUTE_LIMIT)
}

fn adapter_name(list: &[Adapter], luid: u64) -> String {
    list.iter().find(|a| a.luid == luid).map_or_else(|| format!("interface {luid:#x}"), |a| a.name.clone())
}

async fn list_adapters() -> Vec<Adapter> {
    tokio::task::spawn_blocking(|| netenv::adapters().unwrap_or_default()).await.unwrap_or_default()
}

/// Waits for the adapter this start made to be up with its addresses, then for Windows to route traffic into it.
/// `skip` are addresses (bare or /32) meant to leave outside the tunnel, such as OpenVPN's own server, so they aren't
/// used as targets. `ipv6` is whether the adapter was given its IPv6 address and routes. Fails at once when Xray
/// stops meanwhile, and says what was last seen of the adapter and what Xray said about it.
pub async fn wait_tunnel(subnet: (Ipv4Addr, u8), skip: &[String], ipv6: bool, xray: &XrayWatch) -> Result<()> {
    let t0 = Instant::now();
    let mut listed = None;
    let mut ipv4_at = None;
    let mut next_device_check = Duration::ZERO;
    let mut broken_seen = None;
    let luid = loop {
        let list = list_adapters().await;
        let state = own_adapter(&list, subnet, ipv6);
        if state != AdapterState::Missing {
            listed.get_or_insert(t0.elapsed());
        }
        if let AdapterState::Ready(luid) = state {
            break luid;
        }
        let at = listed.map(|d| format!(" (it was listed after {} ms)", d.as_millis())).unwrap_or_default();
        if xray.stopped() {
            bail!("{}", xray.with_said(format!("Xray's VPN adapter did not come up: Xray stopped while setting it up{at}")));
        }
        if let AdapterState::NoIpv6(_) = state {
            let since = *ipv4_at.get_or_insert_with(Instant::now);
            if since.elapsed() >= IPV6_LIMIT {
                bail!("{}", xray.with_said(format!("Xray's VPN adapter did not come up: it got its IPv4 address but not its IPv6 address within {} ms", IPV6_LIMIT.as_millis())));
            }
        }
        // Wintun fails slowly when a broken TunRay device is in the way: it waits 15 s, then gives up. Normally the
        // adapter is listed within a second, so a missing one is looked for among the devices after that.
        if state == AdapterState::Missing && t0.elapsed() >= BROKEN_CHECK_AFTER && t0.elapsed() >= next_device_check {
            next_device_check = t0.elapsed() + Duration::from_secs(1);
            // Seen twice a second apart, so a device that's only part way through being set up isn't taken for one.
            // Only Xray's own device: a broken one of OpenVPN's, under another name, isn't in its way.
            let problem = tokio::task::spawn_blocking(|| match crate::devnode::state(crate::devnode::XRAY_DEVICE) {
                crate::devnode::DevState::Present(p) => p,
                _ => None,
            })
            .await
            .ok()
            .flatten();
            if problem == Some(crate::devnode::NEEDS_RESTART) {
                bail!("{}. Xray's VPN adapter waits for it (problem code {:#x})", vpn_svc::proto::ADAPTER_NEEDS_RESTART, crate::devnode::NEEDS_RESTART);
            }
            if let Some(p) = problem
                && broken_seen == Some(p)
            {
                bail!("{}", xray.with_said(format!("Xray's VPN adapter did not come up: {OS} holds a broken TunRay adapter device (problem code {p:#x})")));
            }
            broken_seen = problem;
        }
        if t0.elapsed() >= ADAPTER_LIMIT {
            let secs = ADAPTER_LIMIT.as_secs();
            let text = match state {
                AdapterState::Foreign(ips) => format!(
                    "Xray's VPN adapter did not come up with the address TunRay gave it{at}. An adapter named TunRay has {}, so another copy of TunRay or a leftover adapter may be in the way",
                    ips.iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(", ")
                ),
                AdapterState::Unaddressed => format!("Xray's VPN adapter did not come up: it never got its address{at}"),
                AdapterState::Down => format!("Xray's VPN adapter did not come up: it stayed down for {secs} s{at}"),
                _ => format!("Xray's VPN adapter did not come up: {OS} didn't list it within {secs} s"),
            };
            bail!("{}", xray.with_said(text));
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    };
    let adapter_ms = t0.elapsed().as_millis();

    let t1 = Instant::now();
    let (verdicts, list, usable) = read_routes(luid, skip).await;
    match judge_routes(&verdicts, |luid| adapter_name(&list, luid)) {
        Ok(notes) => notes.iter().for_each(|n| tracing::warn!("{n}")),
        Err(e) if usable == Some(false) => bail!("{e}. Windows was still checking the adapter's address after {} s", ADDRESS_LIMIT.as_secs()),
        Err(e) => bail!("{e}"),
    }
    // With its own IPv6 address (TUN_IPV6), the ::/2 routes carry IPv6 for the internet into the adapter ahead of
    // Teredo's ::/0. misconfigtun doesn't cover IPv6 then, since routes lead into the adapter. A route through
    // another interface means a more specific IPv6 route elsewhere. It's logged, not failed, as it was before.
    // Without IPv6 on the adapter there are no IPv6 routes into it, and misconfigtun blocks IPv6 outside it.
    if ipv6 {
        match route_verdict(best_route(IpAddr::V6(IPV6_TARGET)), luid) {
            Route::Elsewhere(other) => tracing::warn!("IPv6 traffic for {IPV6_TARGET} would leave through {}, not the VPN adapter", adapter_name(&list, other)),
            Route::Unknown(e) => tracing::info!("the IPv6 route couldn't be read: {e}"),
            Route::Tunnel | Route::Absent => {}
        }
    }
    tracing::info!("the VPN adapter was ready after {adapter_ms} ms and its routes after {} ms more", t1.elapsed().as_millis());
    Ok(())
}

/// Waits for Windows to route the IPv4 targets into the adapter with this LUID: up to ROUTE_LIMIT once the adapter's
/// address can be used, and up to ADDRESS_LIMIT in all. Returns each target's route, the adapter list for naming other
/// interfaces, and whether the address was usable in the end.
async fn read_routes(luid: u64, skip: &[String]) -> (Vec<(Ipv4Addr, Route)>, Vec<Adapter>, Option<bool>) {
    let targets: Vec<Ipv4Addr> = IPV4_TARGETS.into_iter().filter(|ip| !skip.iter().any(|s| s.trim_end_matches("/32") == ip.to_string())).collect();
    let own = list_adapters().await.into_iter().find(|a| a.luid == luid).and_then(|a| a.ipv4.first().map(|(ip, _)| *ip));
    let t1 = Instant::now();
    let mut usable_at = None;
    let (verdicts, usable) = loop {
        let verdicts: Vec<(Ipv4Addr, Route)> = targets.iter().map(|ip| (*ip, route_verdict(best_route(IpAddr::V4(*ip)), luid))).collect();
        let usable = own.and_then(|ip| address_usable(luid, ip));
        if usable != Some(false) {
            usable_at.get_or_insert_with(Instant::now);
        }
        // Routes go in all at once, so one target routed into the adapter means they're in place.
        if verdicts.iter().any(|(_, r)| *r == Route::Tunnel) || !keep_waiting(t1.elapsed(), usable_at.map(|t| t.elapsed())) {
            break (verdicts, usable);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    };
    (verdicts, list_adapters().await, usable)
}

/// What the route check does for OpenVPN on its own.
#[derive(Debug, PartialEq)]
pub enum OvpnRouteCheck {
    /// OpenVPN wasn't set to carry all traffic, so routes elsewhere are expected.
    Skip,
    Check,
}

pub fn ovpn_route_check(redirects_ipv4: bool) -> OvpnRouteCheck {
    if redirects_ipv4 { OvpnRouteCheck::Check } else { OvpnRouteCheck::Skip }
}

/// The verdict of OpenVPN's routes, as an error with `OVPN_ROUTES_MISSING` in front when no target goes in.
pub fn judge_ovpn_routes(verdicts: &[(Ipv4Addr, Route)], name: impl Fn(u64) -> String) -> Result<Vec<String>> {
    judge_routes(verdicts, name).map_err(|e| anyhow::anyhow!("{}. {e}", vpn_svc::proto::OVPN_ROUTES_MISSING))
}

/// After OpenVPN on its own says it's connected: when it was meant to carry all IPv4 traffic, Windows must route the
/// test addresses into its adapter. `skip` holds the server's own address, which leaves outside the tunnel.
pub async fn check_ovpn_routes(redirects_ipv4: bool, luid: u64, skip: &[String]) -> Result<()> {
    if ovpn_route_check(redirects_ipv4) == OvpnRouteCheck::Skip {
        tracing::info!("OpenVPN isn't set to send all traffic through its tunnel, so its routes aren't checked");
        return Ok(());
    }
    let t0 = Instant::now();
    let (verdicts, list, _) = read_routes(luid, skip).await;
    let notes = judge_ovpn_routes(&verdicts, |luid| adapter_name(&list, luid))?;
    notes.iter().for_each(|n| tracing::warn!("{n}"));
    tracing::info!("OpenVPN's routes lead into its adapter (checked in {} ms)", t0.elapsed().as_millis());
    Ok(())
}

/// After VPN mode ends: what is still left of it. Each line is a problem, and none means the PC is back as it was.
pub fn leftovers() -> Vec<String> {
    let list = netenv::adapters().unwrap_or_default();
    let own: Vec<&Adapter> = list.iter().filter(|a| netenv::is_own(&a.name)).collect();
    let mut left: Vec<String> = own.iter().filter(|a| a.up).map(|a| format!("the {} adapter is still up", a.name)).collect();
    for ip in IPV4_TARGETS {
        if let Ok(Some(luid)) = best_route(IpAddr::V4(ip))
            && own.iter().any(|a| a.luid == luid)
        {
            left.push(format!("traffic for {ip} still routes into {}", adapter_name(&list, luid)));
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use vpn_core::netenv::OWN_ADAPTER;

    fn adapter(name: &str, up: bool, ipv4: &[Ipv4Addr]) -> Adapter {
        Adapter { luid: 7, name: name.into(), description: String::new(), if_type: 53, up, ipv4: ipv4.iter().map(|ip| (*ip, 30)).collect(), ipv6: Vec::new(), dialup_vpn: false }
    }

    const SUBNET: (Ipv4Addr, u8) = (Ipv4Addr::new(172, 19, 0, 0), 30);

    #[test]
    fn the_adapter_counts_only_with_this_starts_address() {
        assert_eq!(own_adapter(&[], SUBNET, false), AdapterState::Missing);
        assert_eq!(own_adapter(&[adapter("Ethernet", true, &[Ipv4Addr::new(172, 19, 0, 1)])], SUBNET, false), AdapterState::Missing);
        assert_eq!(own_adapter(&[adapter(OWN_ADAPTER, false, &[Ipv4Addr::new(172, 19, 0, 1)])], SUBNET, false), AdapterState::Down);
        assert_eq!(own_adapter(&[adapter(OWN_ADAPTER, true, &[])], SUBNET, false), AdapterState::Unaddressed);
        assert_eq!(own_adapter(&[adapter(OWN_ADAPTER, true, &[Ipv4Addr::new(172, 20, 0, 1)])], SUBNET, false), AdapterState::Foreign(vec![Ipv4Addr::new(172, 20, 0, 1)]));
        assert_eq!(own_adapter(&[adapter(OWN_ADAPTER, true, &[Ipv4Addr::new(172, 19, 0, 1)])], SUBNET, false), AdapterState::Ready(7));
        assert_eq!(own_adapter(&[adapter(OWN_ADAPTER, true, &[Ipv4Addr::new(172, 19, 0, 2)])], SUBNET, false), AdapterState::Ready(7));
    }

    #[test]
    fn a_route_is_waited_for_while_windows_checks_the_address() {
        let s = Duration::from_secs;
        assert!(keep_waiting(s(4), None), "Windows 7 takes about 3 s");
        assert!(!keep_waiting(ADDRESS_LIMIT, None));
        assert!(keep_waiting(s(5), Some(s(1))), "the routes get their time after it");
        assert!(!keep_waiting(ROUTE_LIMIT, Some(ROUTE_LIMIT)), "an address usable at once waits no longer than before");
        #[cfg(windows)]
        assert_eq!(address_usable(u64::MAX, Ipv4Addr::new(192, 0, 2, 1)), None);
    }

    #[test]
    fn with_ipv6_the_adapter_counts_once_it_has_its_ipv6_address_too() {
        let mut a = adapter(OWN_ADAPTER, true, &[Ipv4Addr::new(172, 19, 0, 1)]);
        a.ipv6 = vec!["fe80::1".parse().unwrap()];
        assert_eq!(own_adapter(std::slice::from_ref(&a), SUBNET, true), AdapterState::NoIpv6(7));
        assert_eq!(own_adapter(std::slice::from_ref(&a), SUBNET, false), AdapterState::Ready(7));
        a.ipv6.push(tun_ipv6());
        assert_eq!(own_adapter(&[a], SUBNET, true), AdapterState::Ready(7));
        assert!(tun_ipv6().is_unique_local());
    }

    #[test]
    fn only_setup_lines_are_kept_without_their_timestamps() {
        assert_eq!(
            setup_line("2026/12/08 21:15:01.000000 [Error] proxy/tun: Interface configuration failed, retrying attempt 1/15 > unable to set ips > Element not found."),
            Some("[Error] proxy/tun: Interface configuration failed, retrying attempt 1/15 > unable to set ips > Element not found.".into())
        );
        assert_eq!(
            setup_line("Failed to start: main: failed to start server > app/proxyman/inbound: failed to start proxy > proxy/tun: unable to set ips > x")
                .as_deref()
                .map(|l| l.starts_with("Failed to start")),
            Some(true)
        );
        assert_eq!(setup_line("Creating adapter").as_deref(), Some("Creating adapter"));
        assert_eq!(setup_line("2026/12/08 21:15:01.000000 from 127.0.0.1:50000 accepted tcp:site.example:443 [in-socks >> proxy]"), None);
        assert_eq!(setup_line("2026/12/08 21:15:01.000000 [Warning] proxy/tun: tcp:site.example:443 failed"), None);
    }

    #[test]
    fn a_route_counts_only_through_the_adapter() {
        assert_eq!(route_verdict(Ok(Some(7)), 7), Route::Tunnel);
        assert_eq!(route_verdict(Ok(Some(9)), 7), Route::Elsewhere(9));
        assert_eq!(route_verdict(Ok(None), 7), Route::Absent);
        assert!(matches!(route_verdict(Err(anyhow::anyhow!("error 87")), 7), Route::Unknown(e) if e.contains("87")));
    }

    #[test]
    fn routes_fail_only_when_nothing_goes_through_the_adapter() {
        let a = Ipv4Addr::new(1, 1, 1, 1);
        let b = Ipv4Addr::new(8, 8, 8, 8);
        let name = |l: u64| format!("if{l}");
        assert_eq!(judge_routes(&[(a, Route::Tunnel), (b, Route::Tunnel)], name), Ok(vec![]));
        let notes = judge_routes(&[(a, Route::Tunnel), (b, Route::Elsewhere(9))], name).unwrap();
        assert!(notes[0].contains("8.8.8.8 alone") && notes[0].contains("if9"), "{notes:?}");
        let e = judge_routes(&[(a, Route::Elsewhere(9)), (b, Route::Elsewhere(9))], name).unwrap_err();
        assert!(e.contains("past the VPN adapter") && e.contains("so VPN mode would not carry"), "{e}");
        assert!(judge_routes(&[(a, Route::Absent), (b, Route::Unknown("x".into()))], name).unwrap_err().contains("no route to 1.1.1.1"));
        // Unreadable routes are only noted. The traffic check decides.
        assert_eq!(judge_routes(&[(a, Route::Unknown("x".into())), (b, Route::Unknown("y".into()))], name).unwrap().len(), 2);
    }

    #[test]
    fn openvpn_routes_are_checked_only_when_it_carries_all_traffic() {
        assert_eq!(ovpn_route_check(false), OvpnRouteCheck::Skip);
        assert_eq!(ovpn_route_check(true), OvpnRouteCheck::Check);
        let a = Ipv4Addr::new(1, 1, 1, 1);
        let b = Ipv4Addr::new(8, 8, 8, 8);
        let name = |l: u64| format!("if{l}");
        assert!(judge_ovpn_routes(&[(a, Route::Tunnel), (b, Route::Elsewhere(9))], name).is_ok());
        let e = format!("{:#}", judge_ovpn_routes(&[(a, Route::Elsewhere(9)), (b, Route::Elsewhere(9))], name).unwrap_err());
        assert!(e.starts_with(vpn_svc::proto::OVPN_ROUTES_MISSING) && e.contains("through if9"), "{e}");
        let e = format!("{:#}", judge_ovpn_routes(&[(a, Route::Absent), (b, Route::Absent)], name).unwrap_err());
        assert!(e.starts_with(vpn_svc::proto::OVPN_ROUTES_MISSING) && e.contains("no route to 1.1.1.1"), "{e}");
    }

    #[cfg(windows)]
    #[test]
    fn routes_are_read_without_admin_rights() {
        // Loopback always has a route, through the loopback interface.
        let lo = best_route(IpAddr::V4(Ipv4Addr::LOCALHOST)).unwrap();
        assert!(lo.is_some());
        let lo6 = best_route(IpAddr::V6(Ipv6Addr::LOCALHOST)).unwrap();
        assert!(lo6.is_some());
    }
}
