// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The kill switch for VPN mode. While it's on, Windows lets traffic through only on TunRay's adapters, from
//! TunRay's own cores and this service, on loopback, for DHCP and IPv6 neighbour discovery, and to the local network
//! when the user allows it. Everything else is blocked, also between sessions and while Xray restarts.
//!
//! This file decides which filters exist and when. Writing them is behind the `Firewall` trait: the service uses
//! `wfp.rs`, which test builds don't compile, so tests can only ever reach a fake.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;

/// How long the block outlives the last pipe client. A crashed engine or a signed-out user never sends Stop, and
/// the PC must not stay offline until the service restarts.
pub const ENGINE_GRACE: Duration = Duration::from_secs(30);

pub const PERMIT_WEIGHT: u8 = 10;
pub const BLOCK_WEIGHT: u8 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

/// Where a filter sits: new outbound connections, or accepted inbound ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Connect,
    Accept,
}

/// Conditions of one filter. Windows ANDs conditions on different fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cond {
    Loopback,
    LocalInterface(u64),
    App(PathBuf),
    RemoteV4(Ipv4Addr, u8),
    RemoteV6(Ipv6Addr, u8),
    Protocol(u8),
    LocalPort(u16),
    RemotePort(u16),
    /// Windows keeps the ICMP type in the local port field, so a filter never has both.
    IcmpType(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSpec {
    pub name: &'static str,
    pub layer: Layer,
    pub family: Family,
    pub permit: bool,
    pub weight: u8,
    pub conds: Vec<Cond>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KillPlan {
    pub allow_lan: bool,
    /// LUIDs of TunRay's adapters (Xray's TUN, OpenVPN's).
    pub tunnels: Vec<u64>,
    /// Programs let through on any adapter. Only paths `trusted_apps` accepted.
    pub apps: Vec<PathBuf>,
    /// The server under a direct test. Any app may connect out to these addresses, on any adapter.
    pub direct: Vec<IpAddr>,
}

const UDP: u8 = 17;
const ICMPV6: u8 = 58;
/// Router solicitation, neighbour solicitation and advertisement go out. Router advertisements and redirects only
/// come in.
const NDP_OUT: &[u16] = &[133, 135, 136];
const NDP_IN: &[u16] = &[134, 135, 136, 137];

fn lan_ranges() -> Vec<Cond> {
    vpn_core::xray::config::LAN_RANGES
        .iter()
        .filter_map(|r| {
            let (ip, len) = r.split_once('/')?;
            let len: u8 = len.parse().ok()?;
            Some(match ip.parse::<IpAddr>().ok()? {
                IpAddr::V4(a) => Cond::RemoteV4(a, len),
                IpAddr::V6(a) => Cond::RemoteV6(a, len),
            })
        })
        .collect()
}

/// Every filter for the plan, on both layers and both address families. The block at the lowest weight catches
/// whatever no permit matched.
pub fn filters(plan: &KillPlan) -> Vec<FilterSpec> {
    let mut out = Vec::new();
    for family in [Family::V4, Family::V6] {
        for layer in [Layer::Connect, Layer::Accept] {
            let mut permit = |name: &'static str, conds: Vec<Cond>| out.push(FilterSpec { name, layer, family, permit: true, weight: PERMIT_WEIGHT, conds });
            permit("TunRay kill switch: loopback", vec![Cond::Loopback]);
            for &luid in &plan.tunnels {
                permit("TunRay kill switch: TunRay adapter", vec![Cond::LocalInterface(luid)]);
            }
            for app in &plan.apps {
                permit("TunRay kill switch: TunRay program", vec![Cond::App(app.clone())]);
            }
            match family {
                Family::V4 => permit("TunRay kill switch: DHCP", vec![Cond::Protocol(UDP), Cond::LocalPort(68), Cond::RemotePort(67)]),
                Family::V6 => {
                    permit("TunRay kill switch: DHCPv6", vec![Cond::Protocol(UDP), Cond::LocalPort(546), Cond::RemotePort(547)]);
                    for &t in if layer == Layer::Connect { NDP_OUT } else { NDP_IN } {
                        permit("TunRay kill switch: neighbour discovery", vec![Cond::Protocol(ICMPV6), Cond::IcmpType(t)]);
                    }
                }
            }
            if layer == Layer::Connect {
                for ip in &plan.direct {
                    match (ip, family) {
                        (IpAddr::V4(a), Family::V4) => permit("TunRay kill switch: direct test", vec![Cond::RemoteV4(*a, 32)]),
                        (IpAddr::V6(a), Family::V6) => permit("TunRay kill switch: direct test", vec![Cond::RemoteV6(*a, 128)]),
                        _ => {}
                    }
                }
            }
            if plan.allow_lan {
                for r in lan_ranges() {
                    let ours = matches!((&r, family), (Cond::RemoteV4(..), Family::V4) | (Cond::RemoteV6(..), Family::V6));
                    if ours {
                        permit("TunRay kill switch: local network", vec![r]);
                    }
                }
            }
            out.push(FilterSpec { name: "TunRay kill switch: block the rest", layer, family, permit: false, weight: BLOCK_WEIGHT, conds: Vec::new() });
        }
    }
    out
}

/// Whether `path` lies inside `root`, compared by parts and without case. A path with `..` or `.` parts never counts,
/// so it can't step out of the root.
fn inside(path: &Path, root: &Path) -> bool {
    let plain = |p: &Path| p.components().all(|c| !matches!(c, Component::ParentDir | Component::CurDir));
    if !plain(path) || !plain(root) || !path.is_absolute() {
        return false;
    }
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().trim_start_matches(r"\\?\").to_lowercase()).filter(|s| !s.is_empty() && s != "\\").collect::<Vec<_>>();
    let (p, r) = (parts(path), parts(root));
    !r.is_empty() && p.len() > r.len() && p[..r.len()] == r[..]
}

/// The programs from `candidates` that sit in one of `roots`, each once. The roots must be folders only
/// administrators can change (the service's data folder, Program Files), or anyone could get a program through.
pub fn trusted_apps(candidates: &[PathBuf], roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for c in candidates {
        if roots.iter().any(|r| inside(c, r)) && !out.contains(c) {
            out.push(c.clone());
        }
    }
    out
}

/// Why a Start that asked for the kill switch is refused. Blocking everything would cut another VPN's own traffic,
/// and a chained session leaves through that VPN's adapter, which the block doesn't let through.
pub fn refusal(chained: bool, other_vpn: Option<&str>) -> Option<String> {
    if chained {
        return Some(format!("{}. Turn the kill switch off to chain through it.", vpn_svc::proto::KILL_SWITCH_CHAINED));
    }
    other_vpn.map(|name| format!("{} ({name}). Turn that VPN off, or turn the kill switch off.", vpn_svc::proto::KILL_SWITCH_OTHER_VPN))
}

/// Writes filters. The only real one is `wfp::Wfp`.
pub trait Firewall: Send {
    /// Replaces every filter with these at once, so there's never a moment without the block.
    fn apply(&mut self, filters: &[FilterSpec]) -> Result<()>;
    /// Removes every filter.
    fn clear(&mut self);
    /// False when something else took the filters away.
    #[cfg(target_os = "linux")]
    fn present(&self) -> bool {
        true
    }
}

/// What a Start with the kill switch needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engage {
    pub allow_lan: bool,
    pub apps: Vec<PathBuf>,
}

/// What happened to VPN mode, as far as the kill switch cares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// A Start, with or without the kill switch.
    Start(Option<Engage>),
    /// A Start replaced the running session.
    Replaced,
    /// A start failed or was cancelled.
    StartFailed,
    /// The check after going live failed and the session ended.
    CheckFailed,
    /// Xray kept stopping and the supervisor gave up.
    GaveUp,
    /// The user turned VPN mode off.
    Stop,
}

pub struct KillSwitch {
    fw: Box<dyn Firewall>,
    on: Option<Engage>,
    tunnels: Vec<u64>,
    clients: usize,
    alone_since: Option<Instant>,
    /// A direct test's addresses and when it ends.
    direct: Option<(Vec<IpAddr>, Instant)>,
}

impl KillSwitch {
    pub fn new(fw: Box<dyn Firewall>) -> Self {
        Self { fw, on: None, tunnels: Vec::new(), clients: 0, alone_since: None, direct: None }
    }

    pub fn engaged(&self) -> bool {
        self.on.is_some()
    }

    /// Traffic outside the tunnel is blocked: the switch is on and no session carries it.
    pub fn blocking(&self, session_running: bool) -> bool {
        self.engaged() && !session_running
    }

    pub fn tunnels(&self) -> &[u64] {
        &self.tunnels
    }

    fn plan(&self, e: &Engage, tunnels: &[u64]) -> KillPlan {
        KillPlan { allow_lan: e.allow_lan, tunnels: tunnels.to_vec(), apps: e.apps.clone(), direct: self.direct.as_ref().map(|d| d.0.clone()).unwrap_or_default() }
    }

    /// Lets apps reach `addresses` outside the tunnel until `until`, in place of any test before it. None ends the
    /// test. Everything else stays blocked. A failed apply leaves the filters and the test as they were.
    pub fn set_direct(&mut self, test: Option<(Vec<IpAddr>, Instant)>) -> Result<()> {
        let Some(e) = self.on.clone() else {
            self.direct = None;
            anyhow::ensure!(test.is_none(), "The kill switch isn't on, so nothing blocks a direct test");
            return Ok(());
        };
        let before = std::mem::replace(&mut self.direct, test);
        if before.as_ref().map(|d| &d.0) == self.direct.as_ref().map(|d| &d.0) {
            return Ok(());
        }
        let r = self.fw.apply(&filters(&self.plan(&e, &self.tunnels)));
        if r.is_err() {
            self.direct = before;
        }
        r
    }

    /// Ends a direct test whose time is up. True when it did. A failed one is tried again on the next call.
    pub fn end_direct_if_due(&mut self, now: Instant) -> Result<bool> {
        if self.direct.as_ref().is_none_or(|d| now < d.1) {
            return Ok(false);
        }
        self.set_direct(None)?;
        Ok(true)
    }

    /// Only a Stop, or a Start without the switch, turns it off. A failed start, a failed check, a supervisor that
    /// gave up and a replaced session all keep it, which is the point of it. A failed apply leaves the filters as
    /// they were and returns the error.
    pub fn on(&mut self, ev: SessionEvent, now: Instant) -> Result<()> {
        match ev {
            SessionEvent::Start(Some(e)) => {
                if self.on.as_ref() == Some(&e) {
                    return Ok(());
                }
                self.fw.apply(&filters(&self.plan(&e, &self.tunnels)))?;
                self.on = Some(e);
                if self.clients == 0 {
                    self.alone_since.get_or_insert(now);
                }
            }
            SessionEvent::Start(None) | SessionEvent::Stop => self.release(),
            SessionEvent::Replaced | SessionEvent::StartFailed | SessionEvent::CheckFailed | SessionEvent::GaveUp => {}
        }
        Ok(())
    }

    /// TunRay's adapters as Windows lists them now. True when the filters changed. When the update fails, the old
    /// list stays, so the next call tries again.
    pub fn set_tunnels(&mut self, mut luids: Vec<u64>) -> Result<bool> {
        luids.sort_unstable();
        luids.dedup();
        if luids == self.tunnels {
            return Ok(false);
        }
        if let Some(e) = &self.on {
            self.fw.apply(&filters(&self.plan(e, &luids)))?;
        }
        let changed = self.on.is_some();
        self.tunnels = luids;
        Ok(changed)
    }

    /// Puts the filters back when something else removed them. True when it did.
    #[cfg(target_os = "linux")]
    pub fn restore_if_gone(&mut self) -> Result<bool> {
        let Some(e) = self.on.clone() else { return Ok(false) };
        if self.fw.present() {
            return Ok(false);
        }
        self.fw.apply(&filters(&self.plan(&e, &self.tunnels)))?;
        Ok(true)
    }

    pub fn release(&mut self) {
        self.direct = None;
        if self.on.take().is_some() {
            self.fw.clear();
        }
    }

    /// Counted under the controller's lock, so a join and a leave at once can't be seen out of order.
    pub fn client_joined(&mut self, now: Instant) {
        self.clients_changed(self.clients + 1, now);
    }

    pub fn client_left(&mut self, now: Instant) {
        self.clients_changed(self.clients.saturating_sub(1), now);
    }

    fn clients_changed(&mut self, n: usize, now: Instant) {
        self.clients = n;
        if n > 0 {
            self.alone_since = None;
        } else {
            self.alone_since.get_or_insert(now);
        }
    }

    /// The switch is on and no client has had the pipe open for ENGINE_GRACE.
    pub fn engine_gone(&self, now: Instant) -> bool {
        self.engaged() && self.alone_since.is_some_and(|t| now.saturating_duration_since(t) >= ENGINE_GRACE)
    }

    /// Turns the switch off when `engine_gone`. Checked and done under one lock, so a client that joins and starts
    /// in between can't have its new block removed. True when it turned off.
    pub fn release_if_engine_gone(&mut self, now: Instant) -> bool {
        if !self.engine_gone(now) {
            return false;
        }
        self.release();
        true
    }
}

/// The firewall of test builds, where `wfp.rs` isn't compiled. It never touches Windows.
#[cfg(test)]
pub struct Refuse;

#[cfg(test)]
impl Firewall for Refuse {
    fn apply(&mut self, _: &[FilterSpec]) -> Result<()> {
        anyhow::bail!("test builds have no firewall")
    }
    fn clear(&mut self) {}
}

/// One that takes everything.
#[cfg(test)]
pub struct Accept;

#[cfg(test)]
impl Firewall for Accept {
    fn apply(&mut self, _: &[FilterSpec]) -> Result<()> {
        Ok(())
    }
    fn clear(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Log {
        applied: Vec<Vec<FilterSpec>>,
        cleared: usize,
        fail_next: bool,
    }

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Log>>);

    impl Firewall for Fake {
        fn apply(&mut self, f: &[FilterSpec]) -> Result<()> {
            let mut l = self.0.lock().unwrap();
            if std::mem::take(&mut l.fail_next) {
                anyhow::bail!("refused");
            }
            l.applied.push(f.to_vec());
            Ok(())
        }
        fn clear(&mut self) {
            self.0.lock().unwrap().cleared += 1;
        }
    }

    fn switch() -> (KillSwitch, Fake) {
        let fake = Fake::default();
        (KillSwitch::new(Box::new(fake.clone())), fake)
    }

    fn engage(lan: bool) -> SessionEvent {
        SessionEvent::Start(Some(Engage { allow_lan: lan, apps: vec![PathBuf::from(r"C:\ProgramData\TunRay\bin\v26\xray.exe")] }))
    }

    fn plan() -> KillPlan {
        KillPlan { allow_lan: false, tunnels: vec![7, 9], apps: vec![PathBuf::from(r"C:\Program Files\TunRay\tunray-svc.exe")], direct: Vec::new() }
    }

    const ALL: [(Layer, Family); 4] = [(Layer::Connect, Family::V4), (Layer::Accept, Family::V4), (Layer::Connect, Family::V6), (Layer::Accept, Family::V6)];

    #[test]
    fn every_layer_and_family_has_a_block_that_matches_everything() {
        let f = filters(&plan());
        for (layer, family) in ALL {
            let blocks: Vec<_> = f.iter().filter(|x| !x.permit && x.layer == layer && x.family == family).collect();
            assert_eq!(blocks.len(), 1, "{layer:?} {family:?}");
            assert!(blocks[0].conds.is_empty());
        }
    }

    #[test]
    fn every_permit_outweighs_every_block_and_has_a_condition() {
        for allow_lan in [false, true] {
            let f = filters(&KillPlan { allow_lan, ..plan() });
            let low = f.iter().filter(|x| x.permit).map(|x| x.weight).min().unwrap();
            let high = f.iter().filter(|x| !x.permit).map(|x| x.weight).max().unwrap();
            assert!(low > high);
            // A permit with no condition would let everything through.
            assert!(f.iter().filter(|x| x.permit).all(|x| !x.conds.is_empty()));
        }
    }

    #[test]
    fn local_network_only_when_allowed_and_in_its_own_family() {
        let lan = |f: &[FilterSpec]| f.iter().filter(|x| x.conds.iter().any(|c| matches!(c, Cond::RemoteV4(..) | Cond::RemoteV6(..)))).cloned().collect::<Vec<_>>();
        assert!(lan(&filters(&plan())).is_empty());
        let with = lan(&filters(&KillPlan { allow_lan: true, ..plan() }));
        assert!(with.iter().any(|x| x.conds == [Cond::RemoteV4(Ipv4Addr::new(192, 168, 0, 0), 16)]));
        assert!(with.iter().any(|x| x.conds == [Cond::RemoteV6("fe80::".parse().unwrap(), 10)]));
        for x in &with {
            assert!(x.permit);
            match &x.conds[0] {
                Cond::RemoteV4(..) => assert_eq!(x.family, Family::V4),
                Cond::RemoteV6(..) => assert_eq!(x.family, Family::V6),
                _ => unreachable!(),
            }
        }
        assert_eq!(with.len(), 2 * vpn_core::xray::config::LAN_RANGES.len());
    }

    #[test]
    fn every_tunnel_and_program_is_let_through_on_both_layers() {
        let f = filters(&plan());
        for (layer, family) in ALL {
            for luid in [7, 9] {
                assert!(f.iter().any(|x| x.permit && x.layer == layer && x.family == family && x.conds == [Cond::LocalInterface(luid)]));
            }
            assert!(f.iter().any(|x| x.permit && x.layer == layer && x.family == family && x.conds == [Cond::App(plan().apps[0].clone())]));
            assert!(f.iter().any(|x| x.permit && x.layer == layer && x.family == family && x.conds == [Cond::Loopback]));
        }
    }

    #[test]
    fn dhcp_and_neighbour_discovery_are_narrow() {
        let f = filters(&plan());
        for x in f.iter().filter(|x| x.conds.iter().any(|c| matches!(c, Cond::LocalPort(_) | Cond::RemotePort(_)))) {
            assert!(x.conds.contains(&Cond::Protocol(UDP)), "{}", x.name);
            assert!(x.conds.contains(&Cond::LocalPort(68)) || x.conds.contains(&Cond::LocalPort(546)));
        }
        for x in f.iter().filter(|x| x.conds.iter().any(|c| matches!(c, Cond::IcmpType(_)))) {
            assert_eq!(x.family, Family::V6);
            assert!(x.conds.contains(&Cond::Protocol(ICMPV6)));
            assert!(!x.conds.iter().any(|c| matches!(c, Cond::LocalPort(_))));
        }
    }

    #[cfg(windows)]
    #[test]
    fn only_programs_in_admin_folders_are_trusted() {
        let roots = [PathBuf::from(r"C:\ProgramData\TunRay"), PathBuf::from(r"C:\Program Files")];
        let ok = [r"C:\ProgramData\TunRay\bin\v26\xray.exe", r"c:\program files\TunRay\cores\v26\xray.exe", r"\\?\C:\Program Files\TunRay\tunray-svc.exe"];
        let bad = [
            r"C:\Users\me\Downloads\xray.exe",
            r"C:\ProgramData\TunRay\..\Evil\x.exe",
            r"C:\Program Files\..\Users\me\x.exe",
            r"C:\ProgramData\TunRayEvil\x.exe",
            r"C:\Program Files",
            r"bin\xray.exe",
            r"D:\Program Files\x.exe",
        ];
        let all: Vec<PathBuf> = ok.iter().chain(bad.iter()).map(PathBuf::from).collect();
        let got = trusted_apps(&all, &roots);
        assert_eq!(got, ok.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert!(trusted_apps(&all, &[]).is_empty());
    }

    #[test]
    fn another_vpn_or_a_chained_session_is_refused() {
        assert!(refusal(true, None).unwrap().starts_with(vpn_svc::proto::KILL_SWITCH_CHAINED));
        assert!(refusal(false, Some("WireGuard")).unwrap().starts_with(vpn_svc::proto::KILL_SWITCH_OTHER_VPN));
        assert!(refusal(true, Some("WireGuard")).unwrap().starts_with(vpn_svc::proto::KILL_SWITCH_CHAINED));
        assert_eq!(refusal(false, None), None);
    }

    #[test]
    fn the_block_stays_through_failures_and_ends_on_stop() {
        let t = Instant::now();
        for keep in [SessionEvent::Replaced, SessionEvent::StartFailed, SessionEvent::CheckFailed, SessionEvent::GaveUp] {
            let (mut k, fake) = switch();
            k.client_joined(t);
            k.on(engage(false), t).unwrap();
            assert!(k.engaged());
            k.on(keep.clone(), t).unwrap();
            assert!(k.engaged(), "{keep:?}");
            assert_eq!(fake.0.lock().unwrap().cleared, 0);
            k.on(SessionEvent::Stop, t).unwrap();
            assert!(!k.engaged());
            assert_eq!(fake.0.lock().unwrap().cleared, 1);
        }
    }

    #[test]
    fn a_start_without_the_switch_ends_it_and_a_stop_while_off_does_nothing() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        k.on(SessionEvent::Stop, t).unwrap();
        assert_eq!(fake.0.lock().unwrap().cleared, 0);
        k.on(engage(true), t).unwrap();
        k.on(SessionEvent::Start(None), t).unwrap();
        assert!(!k.engaged());
        assert_eq!(fake.0.lock().unwrap().cleared, 1);
    }

    #[test]
    fn the_same_start_twice_writes_once_and_a_change_rewrites() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        k.on(engage(false), t).unwrap();
        k.on(engage(false), t).unwrap();
        assert_eq!(fake.0.lock().unwrap().applied.len(), 1);
        k.on(engage(true), t).unwrap();
        assert_eq!(fake.0.lock().unwrap().applied.len(), 2);
    }

    #[test]
    fn a_refused_apply_changes_nothing() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        fake.0.lock().unwrap().fail_next = true;
        assert!(k.on(engage(false), t).is_err());
        assert!(!k.engaged());
        k.on(engage(false), t).unwrap();
        fake.0.lock().unwrap().fail_next = true;
        assert!(k.set_tunnels(vec![5]).is_err());
        assert!(k.tunnels().is_empty(), "the next poll tries again");
        assert!(k.set_tunnels(vec![5]).unwrap());
        assert_eq!(k.tunnels(), [5]);
    }

    #[test]
    fn tunnels_rewrite_the_filters_only_while_on_and_only_when_they_change() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        assert!(!k.set_tunnels(vec![3]).unwrap());
        assert!(fake.0.lock().unwrap().applied.is_empty());
        // Known before the switch goes on, so a running session's adapter is let through from the first filter.
        k.on(engage(false), t).unwrap();
        let first = fake.0.lock().unwrap().applied[0].clone();
        assert!(first.iter().any(|x| x.conds == [Cond::LocalInterface(3)]));
        assert!(!k.set_tunnels(vec![3, 3]).unwrap());
        assert!(k.set_tunnels(vec![4, 3]).unwrap());
        let last = fake.0.lock().unwrap().applied.last().unwrap().clone();
        assert!(last.iter().any(|x| x.conds == [Cond::LocalInterface(4)]));
        assert_eq!(fake.0.lock().unwrap().applied.len(), 2);
    }

    fn direct_permits(f: &[FilterSpec]) -> Vec<(Layer, Vec<Cond>)> {
        f.iter().filter(|x| x.name.ends_with("direct test")).map(|x| (x.layer, x.conds.clone())).collect()
    }

    #[test]
    fn a_direct_test_lets_out_one_address_and_keeps_the_block() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        assert!(k.set_direct(Some((vec![ip], t + Duration::from_secs(60)))).is_err(), "nothing to let through while the switch is off");
        k.on(engage(false), t).unwrap();
        assert!(direct_permits(&fake.0.lock().unwrap().applied[0]).is_empty(), "off by default");
        k.set_direct(Some((vec![ip], t + Duration::from_secs(60)))).unwrap();
        let last = fake.0.lock().unwrap().applied.last().unwrap().clone();
        assert_eq!(direct_permits(&last), [(Layer::Connect, vec![Cond::RemoteV4("203.0.113.7".parse().unwrap(), 32)])], "outgoing only, one address");
        assert_eq!(last.iter().filter(|x| !x.permit && x.conds.is_empty()).count(), 4, "the block stays on every layer");
        // A new adapter, as after Xray restarts, keeps it.
        k.set_tunnels(vec![8]).unwrap();
        assert_eq!(direct_permits(fake.0.lock().unwrap().applied.last().unwrap()).len(), 1);
    }

    #[test]
    fn a_direct_test_ends_by_itself_and_with_the_switch() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        let test = |s| Some((vec!["2001:db9::7".parse::<IpAddr>().unwrap()], t + Duration::from_secs(s)));
        k.on(engage(false), t).unwrap();
        k.set_direct(test(60)).unwrap();
        assert!(!k.end_direct_if_due(t + Duration::from_secs(59)).unwrap());
        // Windows refuses once: the test isn't forgotten, and the next look ends it.
        fake.0.lock().unwrap().fail_next = true;
        assert!(k.end_direct_if_due(t + Duration::from_secs(60)).is_err());
        assert!(k.end_direct_if_due(t + Duration::from_secs(61)).unwrap());
        assert!(direct_permits(fake.0.lock().unwrap().applied.last().unwrap()).is_empty());
        assert!(!k.end_direct_if_due(t + Duration::from_secs(62)).unwrap());
        // A disconnect ends it, and the next connect starts without it.
        k.set_direct(test(600)).unwrap();
        k.on(SessionEvent::Stop, t).unwrap();
        k.on(engage(false), t).unwrap();
        assert!(direct_permits(fake.0.lock().unwrap().applied.last().unwrap()).is_empty());
    }

    #[test]
    fn blocking_means_on_with_no_session() {
        let t = Instant::now();
        let (mut k, _) = switch();
        assert!(!k.blocking(false));
        k.on(engage(false), t).unwrap();
        assert!(k.blocking(false));
        assert!(!k.blocking(true));
    }

    #[test]
    fn the_block_ends_once_no_client_has_had_the_pipe_open_for_the_grace() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        k.client_joined(t);
        k.on(engage(false), t).unwrap();
        assert!(!k.engine_gone(t + ENGINE_GRACE * 2));
        // The engine crashed.
        k.client_left(t);
        assert!(!k.engine_gone(t + ENGINE_GRACE - Duration::from_secs(1)));
        // It came back in time.
        k.client_joined(t + Duration::from_secs(5));
        assert!(!k.engine_gone(t + ENGINE_GRACE * 3));
        // Gone again, for good.
        k.client_left(t + Duration::from_secs(10));
        assert!(k.engine_gone(t + Duration::from_secs(10) + ENGINE_GRACE));
        k.release();
        assert!(!k.engine_gone(t + ENGINE_GRACE * 10));
        assert_eq!(fake.0.lock().unwrap().cleared, 1);
    }

    #[test]
    fn one_client_leaving_while_another_stays_keeps_the_block() {
        let t = Instant::now();
        let (mut k, _) = switch();
        k.client_joined(t);
        k.client_joined(t);
        k.on(engage(false), t).unwrap();
        k.client_left(t);
        assert!(!k.engine_gone(t + ENGINE_GRACE * 2));
        k.client_left(t + ENGINE_GRACE);
        k.client_left(t + ENGINE_GRACE);
        assert!(k.engine_gone(t + ENGINE_GRACE * 2));
    }

    #[test]
    fn the_timeout_release_happens_once_and_spares_a_client_that_came_back() {
        let t = Instant::now();
        let (mut k, fake) = switch();
        k.on(engage(false), t).unwrap();
        assert!(!k.release_if_engine_gone(t + ENGINE_GRACE - Duration::from_secs(1)));
        k.client_joined(t + Duration::from_secs(1));
        assert!(!k.release_if_engine_gone(t + ENGINE_GRACE * 2));
        assert!(k.engaged());
        k.client_left(t + Duration::from_secs(2));
        assert!(k.release_if_engine_gone(t + Duration::from_secs(2) + ENGINE_GRACE));
        assert!(!k.engaged());
        assert!(!k.release_if_engine_gone(t + ENGINE_GRACE * 4));
        assert_eq!(fake.0.lock().unwrap().cleared, 1);
    }

    #[test]
    fn a_start_from_a_client_that_already_left_still_times_out() {
        let t = Instant::now();
        let (mut k, _) = switch();
        k.on(engage(false), t).unwrap();
        assert!(k.engine_gone(t + ENGINE_GRACE));
    }

    #[test]
    fn test_builds_have_no_real_firewall() {
        let mut k = KillSwitch::new(Box::new(Refuse));
        assert!(k.on(engage(false), Instant::now()).is_err());
        assert!(!k.engaged());
    }
}
