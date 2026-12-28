// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The WARP scout's memory: for each network this PC joins, the WARP connections that worked there, and the rules for
//! when it looks again on its own. Networks are known by a salted hash made on this PC (`netenv::network_id`), which never
//! leaves it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vpn_core::model::Profile;
use vpn_core::netenv::NetworkId;
use vpn_core::warp::{self, Options};
use vpn_core::warp_scan::Lane;

pub const FILE: &str = "scout.json";
/// The salt network keys are hashed with, kept apart from what they key.
pub const SALT_FILE: &str = "network-salt.json";
/// Scans one network on its own at most this often.
pub const SCAN_GAP_MS: u64 = 10 * 60 * 1000;
/// While nothing else runs, the WARP server that works on this network is checked this often.
pub const CHECK_EVERY_MS: u64 = 6 * 60 * 60 * 1000;
/// New WARP devices the scout registers on its own in a day, at most.
pub const REGISTER_MAX: usize = 2;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// Networks kept. The one seen longest ago goes first.
const NETWORKS_MAX: usize = 32;
/// Ways in kept per network.
const WINNERS_MAX: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub networks: BTreeMap<String, Network>,
    /// When the scout registered new WARP devices on its own, in Unix ms.
    pub registered: Vec<u64>,
    /// The router key each network key was last seen with, so a network keeps its key while Windows doesn't know
    /// its router.
    pub routers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    /// Best first.
    pub winners: Vec<Winner>,
    /// When a scan or a check last ended here, and when the scout last started a scan here.
    pub checked_at: Option<u64>,
    pub scanned_at: Option<u64>,
    pub seen_at: u64,
}

/// A WARP connection that worked on a network.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Winner {
    /// "wireguard", "http2" or "http3".
    pub lane: String,
    pub address: String,
    pub port: u16,
    /// Empty for WireGuard.
    pub sni: String,
    /// "stun", "noise", or empty for none.
    pub opener: String,
    /// HTTP/2 behind a decoy hello.
    pub decoy: bool,
    pub last_ok: u64,
    pub ok: u32,
    pub fail: u32,
}

impl Winner {
    /// The way in a WARP server takes. None for a server that isn't WARP.
    pub fn of(p: &Profile) -> Option<Self> {
        let o = Options::of(p)?;
        Some(Self { lane: Lane::of(&o).code().into(), address: p.address.clone(), port: p.port, sni: o.sni, opener: warp::opener(p).unwrap_or_default().into(), decoy: o.decoy, ..Default::default() })
    }

    pub fn wireguard(&self) -> bool {
        self.lane == Lane::Wireguard.code()
    }

    /// The options that make a WARP server connect this way.
    pub fn options(&self) -> Options {
        Options {
            wireguard: self.wireguard(),
            http2: self.lane == Lane::Http2.code(),
            sni: if self.wireguard() { String::new() } else { self.sni.clone() },
            ipv6: self.address.contains(':'),
            opener: !self.opener.is_empty(),
            stun: self.wireguard() && self.opener == warp::OPENER_STUN,
            decoy: self.decoy,
            port: self.port,
            address: self.address.clone(),
            ..Default::default()
        }
    }

    pub fn same(&self, o: &Winner) -> bool {
        (&self.lane, &self.address, self.port, &self.sni, &self.opener, self.decoy) == (&o.lane, &o.address, o.port, &o.sni, &o.opener, o.decoy)
    }
}

/// Ways in that keep working come first, then the one that worked last.
fn rank(winners: &mut [Winner]) {
    winners.sort_by_key(|w| (w.fail > w.ok, std::cmp::Reverse(w.ok.saturating_sub(w.fail)), std::cmp::Reverse(w.last_ok)));
}

impl Memory {
    fn net(&mut self, key: &str, now: u64) -> &mut Network {
        if !self.networks.contains_key(key)
            && self.networks.len() >= NETWORKS_MAX
            && let Some(old) = self.networks.iter().min_by_key(|(_, n)| n.seen_at).map(|(k, _)| k.clone())
        {
            self.networks.remove(&old);
        }
        let n = self.networks.entry(key.to_string()).or_default();
        n.seen_at = n.seen_at.max(now);
        n
    }

    /// The key the scout knows this network by: the router's when it was ever seen here, else the network's. What was
    /// kept under the network's key moves to the router's once that is known. Says whether anything changed.
    pub fn key_for(&mut self, id: &NetworkId) -> (Option<String>, bool) {
        match (&id.network, &id.router) {
            (Some(net), Some(router)) => {
                let mut changed = self.routers.insert(net.clone(), router.clone()).as_ref() != Some(router);
                if let Some(n) = self.networks.remove(net) {
                    self.networks.entry(router.clone()).or_insert(n);
                    changed = true;
                }
                if self.routers.len() > NETWORKS_MAX * 2 {
                    let known: Vec<String> = self.networks.keys().cloned().collect();
                    self.routers.retain(|k, v| k == net || known.contains(v));
                }
                (Some(router.clone()), changed)
            }
            (None, Some(router)) => (Some(router.clone()), false),
            (Some(net), None) => (Some(self.routers.get(net).unwrap_or(net).clone()), false),
            (None, None) => (None, false),
        }
    }

    /// A scan on this network ended with these, best first. Empty when nothing worked.
    pub fn found(&mut self, key: &str, found: Vec<Winner>, now: u64) {
        let n = self.net(key, now);
        n.checked_at = Some(now);
        for f in found {
            match n.winners.iter_mut().find(|w| w.same(&f)) {
                Some(w) => {
                    w.ok += 1;
                    w.last_ok = now;
                }
                None => n.winners.push(Winner { ok: 1, fail: 0, last_ok: now, ..f }),
            }
        }
        rank(&mut n.winners);
        n.winners.truncate(WINNERS_MAX);
    }

    /// The user picked these ways in here, with a setup they started or by hand. Each goes first of its kind, so the
    /// scout puts it back later instead of the one it replaced, however often that one worked.
    pub fn chosen(&mut self, key: &str, ways: Vec<Winner>, now: u64) {
        let n = self.net(key, now);
        n.checked_at = Some(now);
        for way in ways {
            let top = n.winners.iter().filter(|w| w.wireguard() == way.wireguard() && !w.same(&way)).map(|w| w.ok.saturating_sub(w.fail)).max().unwrap_or(0);
            n.winners.retain(|w| !w.same(&way));
            n.winners.push(Winner { ok: top + 1, fail: 0, last_ok: now, ..way });
        }
        rank(&mut n.winners);
        n.winners.truncate(WINNERS_MAX);
    }

    /// A connection this way worked or didn't on this network.
    pub fn checked(&mut self, key: &str, way: &Winner, ok: bool, now: u64) {
        let n = self.net(key, now);
        n.checked_at = Some(now);
        if let Some(w) = n.winners.iter_mut().find(|w| w.same(way)) {
            if ok {
                w.ok += 1;
                w.last_ok = now;
            } else {
                w.fail += 1;
            }
        } else if ok {
            n.winners.push(Winner { ok: 1, fail: 0, last_ok: now, ..way.clone() });
        }
        rank(&mut n.winners);
        n.winners.truncate(WINNERS_MAX);
    }

    /// The way in that worked best here, of WireGuard or of MASQUE.
    pub fn best(&self, key: &str, wireguard: bool) -> Option<&Winner> {
        self.networks.get(key)?.winners.iter().find(|w| w.wireguard() == wireguard && w.ok > w.fail)
    }

    pub fn knows(&self, key: &str) -> bool {
        self.networks.get(key).is_some_and(|n| n.winners.iter().any(|w| w.ok > w.fail))
    }

    /// A scan of its own may start here: none started in the last 10 minutes.
    pub fn may_scan(&self, key: &str, now: u64) -> bool {
        self.networks.get(key).and_then(|n| n.scanned_at).is_none_or(|t| now.saturating_sub(t) >= SCAN_GAP_MS)
    }

    pub fn scan_started(&mut self, key: &str, now: u64) {
        self.net(key, now).scanned_at = Some(now);
    }

    fn check_due(&self, key: &str, now: u64) -> bool {
        self.networks.get(key).and_then(|n| n.checked_at).is_none_or(|t| now.saturating_sub(t) >= CHECK_EVERY_MS)
    }

    /// This many new WARP devices may be registered on the scout's own: no more than `REGISTER_MAX` in the last day.
    pub fn may_register(&self, now: u64, devices: usize) -> bool {
        self.registered.iter().filter(|&&t| now.saturating_sub(t) < DAY_MS).count() + devices <= REGISTER_MAX
    }

    /// Counts each device.
    pub fn registering(&mut self, now: u64, devices: usize) {
        self.registered.retain(|&t| now.saturating_sub(t) < DAY_MS);
        self.registered.extend(std::iter::repeat_n(now, devices));
    }
}

/// What the scout does on its own while nothing else runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    Rest,
    /// Connect once with the WARP server for this network, and scan only if that fails.
    Check,
    Scan,
}

/// `quiet`: TunRay is disconnected and no test or scan runs. `has_warp`: the user keeps a WARP server, so the scout has keys and a
/// reason to look. A network seen for the first time is scanned. One where nothing worked is scanned again after the
/// check interval, one with a way in gets a check then.
pub fn when_idle(m: &Memory, key: &str, now: u64, quiet: bool, has_warp: bool) -> Idle {
    if !quiet || !has_warp {
        return Idle::Rest;
    }
    let looked = m.networks.get(key).is_some_and(|n| n.checked_at.is_some());
    match (looked, m.knows(key)) {
        (false, _) if m.may_scan(key, now) => Idle::Scan,
        (true, true) if m.check_due(key, now) => Idle::Check,
        (true, false) if m.check_due(key, now) && m.may_scan(key, now) => Idle::Scan,
        _ => Idle::Rest,
    }
}

/// Whether a failure starts a scan: every server stopped answering, a WARP connect failed, or the idle check did.
pub fn scan_after_failure(m: &Memory, key: &str, now: u64, on: bool, has_warp: bool) -> bool {
    on && has_warp && m.may_scan(key, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60 * 1000;
    const HOUR: u64 = 60 * MIN;

    fn way(lane: Lane, address: &str, port: u16) -> Winner {
        Winner { lane: lane.code().into(), address: address.into(), port, sni: if lane == Lane::Wireguard { String::new() } else { "chatgpt.com".into() }, ..Default::default() }
    }

    #[test]
    fn a_way_in_survives_a_round_trip_through_the_file_and_a_server() {
        let mut m = Memory::default();
        let h3 = Winner { opener: warp::OPENER_STUN.into(), ..way(Lane::Http3, "162.159.199.1", 8095) };
        let wg = Winner { opener: warp::OPENER_STUN.into(), ..way(Lane::Wireguard, "162.159.193.7", 7559) };
        let h2 = Winner { decoy: true, ..way(Lane::Http2, "162.159.198.40", 443) };
        assert!(!h2.same(&Winner { decoy: false, ..h2.clone() }));
        m.found("decoy", vec![h2.clone()], 1000);
        m.found("home", vec![h3.clone(), wg.clone()], 1000);
        m.registering(1000, 1);
        let back: Memory = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(back, m);
        assert_eq!(serde_json::from_str::<Memory>("{}").unwrap(), Memory::default(), "an empty file is an empty memory");
        let keys = vpn_core::warp::Keys { private_key: "a".into(), public_key: warp::WG_PEER.into(), address: vec!["172.16.0.2/32".into()], reserved: vec![1, 2, 3] };
        let mkeys = vpn_core::warp::Keys { public_key: "b".into(), reserved: vec![], ..keys.clone() };
        for (net, w, k) in [("home", &h3, &mkeys), ("home", &wg, &keys), ("decoy", &h2, &mkeys)] {
            let p = warp::profile(k, "WARP", &back.best(net, w.wireguard()).unwrap().options());
            let again = Winner::of(&p).unwrap();
            assert!(again.same(w), "{again:?} {w:?}");
        }
    }

    #[test]
    fn each_network_keeps_its_own() {
        let mut m = Memory::default();
        m.found("mci", vec![way(Lane::Http3, "162.159.198.2", 1701)], 1000);
        m.found("irancell", vec![way(Lane::Wireguard, "188.114.97.3", 2408)], 2000);
        assert_eq!(m.best("mci", false).unwrap().address, "162.159.198.2");
        assert!(m.best("mci", true).is_none());
        assert_eq!(m.best("irancell", true).unwrap().port, 2408);
        assert!(m.best("irancell", false).is_none() && !m.knows("cafe"));
    }

    #[test]
    fn a_setup_the_user_ran_wins_over_what_kept_working() {
        let mut m = Memory::default();
        let (a, b) = (way(Lane::Http2, "162.159.198.40", 443), way(Lane::Http3, "162.159.199.1", 4500));
        m.found("home", vec![a.clone()], 1000);
        for t in [2000, 3000, 4000] {
            m.checked("home", &a, true, t);
        }
        m.chosen("home", vec![b.clone()], 5000);
        assert!(m.best("home", false).unwrap().same(&b), "the user's pick is put back, not the one it replaced");
        m.checked("home", &b, true, 6000);
        assert!(m.best("home", false).unwrap().same(&b));
        m.chosen("home", vec![a.clone()], 7000);
        assert!(m.best("home", false).unwrap().same(&a), "and the user can go back");
        assert_eq!(m.networks["home"].winners.iter().filter(|w| w.same(&a)).count(), 1);
    }

    #[test]
    fn what_keeps_failing_drops_behind() {
        let mut m = Memory::default();
        let (a, b) = (way(Lane::Http2, "162.159.198.40", 443), way(Lane::Http3, "162.159.199.1", 4500));
        m.found("home", vec![a.clone(), b.clone()], 1000);
        assert!(m.best("home", false).unwrap().same(&a));
        m.checked("home", &a, false, 2000);
        m.checked("home", &a, false, 3000);
        assert!(m.best("home", false).unwrap().same(&b), "two failures put it behind");
        m.checked("home", &b, false, 4000);
        m.checked("home", &b, false, 5000);
        assert!(m.best("home", false).is_none() && !m.knows("home"), "nothing that fails more than it works is used");
    }

    #[test]
    fn it_scans_a_network_on_its_own_at_most_every_10_minutes() {
        let mut m = Memory::default();
        assert!(m.may_scan("home", 0));
        m.scan_started("home", 5 * MIN);
        assert!(!m.may_scan("home", 14 * MIN));
        assert!(m.may_scan("other", 14 * MIN), "another network has its own limit");
        assert!(m.may_scan("home", 15 * MIN));
        assert!(scan_after_failure(&m, "home", 15 * MIN, true, true));
        assert!(!scan_after_failure(&m, "home", 15 * MIN, false, true), "the setting is off");
        assert!(!scan_after_failure(&m, "home", 15 * MIN, true, false), "no WARP server to fix");
        assert!(!scan_after_failure(&m, "home", 6 * MIN, true, true));
    }

    #[test]
    fn it_registers_at_most_two_devices_a_day() {
        let mut m = Memory::default();
        m.registering(0, 1);
        assert!(m.may_register(HOUR, 1));
        assert!(!m.may_register(HOUR, 2), "both kinds at once would make three");
        m.registering(HOUR, 1);
        assert!(!m.may_register(2 * HOUR, 1));
        assert!(m.may_register(DAY_MS + 1, 1));
        m.registering(DAY_MS + 1, 1);
        assert_eq!(m.registered, [HOUR, DAY_MS + 1], "old ones are let go");
        let mut both = Memory::default();
        assert!(both.may_register(0, 2));
        both.registering(0, 2);
        assert!(!both.may_register(HOUR, 1), "one round with both kinds uses up the day");
    }

    #[test]
    fn idle_it_scans_new_networks_and_checks_known_ones_every_6_hours() {
        let mut m = Memory::default();
        assert_eq!(when_idle(&m, "new", 0, true, true), Idle::Scan);
        assert_eq!(when_idle(&m, "new", 0, false, true), Idle::Rest, "never while something else runs");
        assert_eq!(when_idle(&m, "new", 0, true, false), Idle::Rest, "never without a WARP server");
        m.scan_started("new", 0);
        assert_eq!(when_idle(&m, "new", MIN, true, true), Idle::Rest, "a scan just started");
        m.found("new", vec![way(Lane::Http2, "162.159.198.40", 443)], MIN);
        assert_eq!(when_idle(&m, "new", 5 * HOUR, true, true), Idle::Rest);
        assert_eq!(when_idle(&m, "new", 6 * HOUR + MIN, true, true), Idle::Check);
        m.found("bare", Vec::new(), 0);
        m.scan_started("bare", 0);
        assert_eq!(when_idle(&m, "bare", HOUR, true, true), Idle::Rest, "nothing worked, so not again soon");
        assert_eq!(when_idle(&m, "bare", 6 * HOUR, true, true), Idle::Scan);
    }

    #[test]
    fn a_network_keeps_its_key_while_its_router_is_unknown() {
        let mut m = Memory::default();
        let id = |network: Option<&str>, router: Option<&str>| NetworkId { network: network.map(Into::into), router: router.map(Into::into) };
        assert_eq!(m.key_for(&id(Some("g1"), None)), (Some("g1".into()), false), "first seen without its router");
        m.found("g1", vec![way(Lane::Http3, "162.159.198.2", 1701)], 1000);
        assert_eq!(m.key_for(&id(Some("g1"), Some("r1"))), (Some("r1".into()), true));
        assert!(m.knows("r1") && !m.networks.contains_key("g1"), "what it learned moves to the router's key");
        assert_eq!(m.key_for(&id(Some("g1"), Some("r1"))), (Some("r1".into()), false));
        assert_eq!(m.key_for(&id(Some("g1"), None)), (Some("r1".into()), false), "the router entry aged out");
        assert_eq!(m.key_for(&id(None, Some("r2"))), (Some("r2".into()), false));
        assert_eq!(m.key_for(&id(None, None)), (None, false));
    }

    #[test]
    fn it_forgets_the_network_seen_longest_ago() {
        let mut m = Memory::default();
        for i in 0..NETWORKS_MAX as u64 + 3 {
            m.found(&format!("n{i}"), Vec::new(), 1000 + i);
        }
        assert_eq!(m.networks.len(), NETWORKS_MAX);
        assert!(!m.networks.contains_key("n0") && m.networks.contains_key(&format!("n{}", NETWORKS_MAX + 2)));
    }
}
