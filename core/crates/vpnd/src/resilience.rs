// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Decisions for keeping a connection alive without the user: what to try when the server stops
//! answering, and how to notice that the PC slept or the network changed.

use std::collections::HashMap;
use std::time::Duration;

use vpn_core::model::{Profile, Protocol, Security};
use vpn_core::netenv::Adapter;
use vpn_core::xray::stats::Counters;

/// Servers to try one after another: the same one first (after sleep or a network change a fresh connection usually
/// fixes it), then its group. The last place goes to the best server of another group, so a group that is down as a
/// whole doesn't hold the connection back.
pub fn fallback_order(current: &Profile, all: &[Profile], last: &HashMap<String, Option<u32>>, max: usize) -> Vec<String> {
    let (group, other): (Vec<Profile>, Vec<Profile>) = failover_candidates(current, all, last, usize::MAX).into_iter().partition(|p| p.group == current.group);
    let rest = max.saturating_sub(1);
    let from_group = if other.is_empty() { rest } else { rest.saturating_sub(1) };
    let mut order = vec![current.id.clone()];
    order.extend(group.into_iter().take(from_group).map(|p| p.id));
    let left = max.saturating_sub(order.len());
    order.extend(other.into_iter().take(left).map(|p| p.id));
    order
}

/// The same account and the same TLS name or REALITY key: most likely the same provider's server at another address,
/// often with the same exit, so sites may not even see a change.
pub fn same_backend(a: &Profile, b: &Profile) -> bool {
    let key = |p: &Profile| match &p.security {
        Security::Tls { sni, .. } => sni.clone().unwrap_or_else(|| p.address.clone()),
        Security::Reality { public_key, .. } => public_key.clone(),
        Security::None => p.address.clone(),
    };
    a.id != b.id && a.protocol == b.protocol && !matches!(a.protocol, Protocol::OpenVpn { .. }) && key(a) == key(b)
}

/// How good a stand-in is, lower first: the live server's siblings in its group, the rest of its group, siblings in
/// other groups, then everything else.
pub fn closeness(current: &Profile, p: &Profile) -> u8 {
    match (p.group == current.group, same_backend(current, p)) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

/// How long a server outside the live one's group waits for the group to answer.
pub const GROUP_WAIT: Duration = Duration::from_secs(2);

/// How long a stand-in that answered waits for closer ones still being tried. `pending` is their closeness.
pub fn settle_wait(rank: u8, pending: &[u8]) -> Duration {
    match pending.iter().min() {
        Some(best) if *best < 2 && rank >= 2 => GROUP_WAIT,
        Some(best) if *best < rank => Duration::from_millis(300),
        _ => Duration::ZERO,
    }
}

/// Servers to race when the live one stops answering, best bets first: the live server's group by last result
/// (siblings first, untested ones last), then other groups' working servers. Never ones that failed their last
/// test, nor OpenVPN servers, which take too long to try. `last` maps a server to its last result: Some(ms) worked,
/// None failed, missing never tested.
pub fn failover_candidates(current: &Profile, all: &[Profile], last: &HashMap<String, Option<u32>>, max: usize) -> Vec<Profile> {
    let mut list: Vec<(u8, u32, &Profile)> = all
        .iter()
        .filter(|p| p.id != current.id && !matches!(p.protocol, Protocol::OpenVpn { .. }))
        .filter_map(|p| {
            let ms = match last.get(&p.id) {
                Some(None) => return None,
                Some(Some(ms)) => *ms,
                None => u32::MAX,
            };
            let rank = closeness(current, p);
            if rank == 3 && ms == u32::MAX {
                return None;
            }
            Some((rank, ms, p))
        })
        .collect();
    list.sort_by_key(|(rank, ms, _)| (*rank, *ms));
    list.into_iter().take(max).map(|(_, _, p)| p.clone()).collect()
}

/// Apps kept sending for this long and nothing came back from the server.
pub const STALL_AFTER: Duration = Duration::from_secs(2);

/// Notices a server that stopped answering from the live traffic: apps keep sending, and nothing comes back from the
/// server, while traffic that doesn't go through it may still flow.
#[derive(Debug, Default)]
pub struct Stall {
    last: Option<(u64, Counters)>,
    since: Option<std::time::Instant>,
    last_sent: Option<std::time::Instant>,
    sent: u64,
    quiet_until: Option<std::time::Instant>,
}

impl Stall {
    /// True when the server looks stuck. `source` names the core the reading came from.
    pub fn sample(&mut self, source: u64, c: Counters, now: std::time::Instant) -> bool {
        let Some((s, prev)) = self.last.replace((source, c)) else { return false };
        if s != source || c.up < prev.up || c.server_down != prev.server_down {
            self.since = None;
            self.sent = 0;
            return false;
        }
        let up = c.up - prev.up;
        if up == 0 {
            return false;
        }
        // Something sent long after the last try starts a new count.
        if self.last_sent.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(10)) {
            self.since = None;
            self.sent = 0;
        }
        self.last_sent = Some(now);
        let since = *self.since.get_or_insert(now);
        self.sent += up;
        if self.quiet_until.is_some_and(|q| now < q) || now.saturating_duration_since(since) < STALL_AFTER || self.sent < 200 {
            return false;
        }
        self.since = None;
        self.sent = 0;
        true
    }

    /// No alarm for a while, after a check found the server fine.
    pub fn hold(&mut self, now: std::time::Instant, d: Duration) {
        self.quiet_until = Some(now + d);
    }
}

/// How long the live server gets to answer a check before another one takes over: four times its usual time, between
/// 2 and 6 s.
pub fn grace(recent_ms: &[u32]) -> Duration {
    let avg = if recent_ms.is_empty() { 500 } else { recent_ms.iter().map(|m| u64::from(*m)).sum::<u64>() / recent_ms.len() as u64 };
    Duration::from_millis((avg * 4).clamp(2000, 6000))
}

/// Changes when Wi-Fi switches, a cable is pulled, or an address renews. Link-local addresses and
/// adapters that are down are ignored, so an idle virtual adapter can't trigger a reconnect.
/// TunRay's own adapter is left out. VPN mode recreating it isn't a network change, and counting it would make every
/// reconnect trigger another.
pub fn network_signature(adapters: &[Adapter]) -> String {
    let mut parts: Vec<String> = adapters
        .iter()
        .filter(|a| a.up && a.if_type != 24 && a.name != vpn_core::netenv::OWN_ADAPTER)
        .flat_map(|a| a.ipv4.iter().filter(|(ip, _)| !ip.is_link_local()).map(move |(ip, p)| format!("{}={ip}/{p}", a.name)))
        .collect();
    parts.sort();
    parts.join(";")
}

/// A one-second tick that arrives much later than that means the machine was asleep.
pub fn slept(gap: Duration) -> bool {
    gap > Duration::from_secs(10)
}

/// No move to a faster server within this long of connecting or of the last move, so the connection doesn't hop.
pub const MOVE_HOLD_MS: u64 = 10 * 60 * 1000;
/// Most servers one background retest takes.
pub const RETEST_MAX: usize = 200;

/// Whether the background retest should run now: it's on, the connection is up and nothing else is testing, and a
/// full interval has passed since connecting or since the last run. All times are Unix milliseconds.
pub fn retest_due(every_minutes: u32, connected_since: Option<u64>, last_run: u64, now: u64, busy: bool) -> bool {
    let Some(since) = connected_since else { return false };
    every_minutes > 0 && !busy && now.saturating_sub(since.max(last_run)) >= u64::from(every_minutes) * 60_000
}

/// What a move to a faster server waits on. Any of these holds it back.
#[derive(Debug, Default, Clone, Copy)]
pub struct Holds {
    /// The kill switch blocks traffic, so test results say nothing about the servers.
    pub blocked: bool,
    /// A speed test, a connect or a recovery is running.
    pub busy: bool,
}

/// The server to move to after a background retest: the fastest that passed, when the live server passed too and is
/// at least twice as slow and 150 ms slower, and no move or connect happened in the last 10 minutes. A live server
/// that failed is left to the usual recovery, which checks the connection itself.
pub fn faster_server(live: &str, results: &[(String, Option<u32>)], last_change: u64, now: u64, holds: Holds) -> Option<String> {
    if holds.blocked || holds.busy || now.saturating_sub(last_change) < MOVE_HOLD_MS {
        return None;
    }
    let live_ms = results.iter().find(|(id, _)| id == live)?.1?;
    let (best, best_ms) = results.iter().filter(|(id, _)| id != live).filter_map(|(id, ms)| ms.map(|m| (id, m))).min_by_key(|(_, m)| *m)?;
    (live_ms >= best_ms.saturating_mul(2) && live_ms - best_ms >= 150).then(|| best.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn adapter(name: &str, up: bool, ip: [u8; 4], if_type: u32) -> Adapter {
        Adapter { luid: 0, name: name.into(), description: String::new(), if_type, up, ipv4: vec![(Ipv4Addr::from(ip), 24)], ipv6: Vec::new(), dialup_vpn: false }
    }

    #[test]
    fn reconnects_within_the_group_before_leaving_it() {
        let live = link("live", "cdn.example.com", "g");
        let all = vec![
            live.clone(),
            link("away", "z.example.com", "h"),
            link("slow", "a.example.com", "g"),
            link("fast", "b.example.com", "g"),
            link("untested", "c.example.com", "g"),
            link("dead", "d.example.com", "g"),
        ];
        let last: HashMap<String, Option<u32>> = [("away", Some(50)), ("slow", Some(900)), ("fast", Some(300)), ("dead", None)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        assert_eq!(fallback_order(&live, &all, &last, 4), ["live", "fast", "slow", "away"], "the group first, and one place for another group");
        assert_eq!(fallback_order(&live, &all, &last, 3), ["live", "fast", "away"]);
        assert_eq!(fallback_order(&live, &all, &last, 10), ["live", "fast", "slow", "untested", "away"]);
        assert_eq!(fallback_order(&live, &all[..2], &last, 4), ["live", "away"], "nothing else in the group");
        assert_eq!(fallback_order(&live, &all[2..], &last, 3), ["live", "fast", "slow"], "no other group");
        assert_eq!(fallback_order(&live, &[], &HashMap::new(), 4), ["live"]);
    }

    #[test]
    fn a_server_outside_the_group_waits_for_the_group() {
        let (none, short, long) = (Duration::ZERO, Duration::from_millis(300), GROUP_WAIT);
        assert_eq!(settle_wait(0, &[1, 3]), none, "nothing better is left");
        assert_eq!(settle_wait(1, &[0]), short);
        assert_eq!(settle_wait(3, &[1]), long);
        assert_eq!(settle_wait(2, &[0, 3]), long);
        assert_eq!(settle_wait(3, &[2]), short);
        assert_eq!(settle_wait(3, &[]), none, "the group has all failed");
    }

    fn link(id: &str, sni: &str, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@{id}.example.net:443?security=tls&sni={sni}&type=ws#{id}")).unwrap();
        p.id = id.into();
        p.group = group.into();
        p
    }

    #[test]
    fn the_group_goes_first_then_other_groups_working_servers() {
        let live = link("live", "cdn.example.com", "g");
        let all = vec![
            live.clone(),
            link("fast", "other.example.com", "g"),
            link("sib", "cdn.example.com", "g"),
            link("untested", "x.example.com", "g"),
            link("dead", "y.example.com", "g"),
            link("away", "z.example.com", "h"),
            link("away-untested", "w.example.com", "h"),
            link("away-sib", "cdn.example.com", "h"),
        ];
        let last: HashMap<String, Option<u32>> = [("fast", Some(90)), ("sib", Some(400)), ("dead", None), ("away", Some(50))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let ids: Vec<String> = failover_candidates(&live, &all, &last, 10).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, ["sib", "fast", "untested", "away-sib", "away"]);
        assert_eq!(failover_candidates(&live, &all, &last, 2).len(), 2);
        assert!(same_backend(&live, &all[2]) && !same_backend(&live, &all[1]));
    }

    #[test]
    fn a_stall_is_sending_with_nothing_back_from_the_server() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let c = |up: u64, server_down: u64| Counters { up, down: 0, server_down };
        let mut s = Stall::default();
        assert!(!s.sample(1, c(0, 0), at(0)));
        assert!(!s.sample(1, c(500, 0), at(1000)));
        assert!(!s.sample(1, c(900, 0), at(2000)), "not two seconds yet");
        assert!(s.sample(1, c(1300, 0), at(3000)));
        // An answer resets it.
        let mut s = Stall::default();
        s.sample(1, c(0, 0), at(0));
        s.sample(1, c(500, 0), at(1000));
        s.sample(1, c(900, 10), at(2000));
        assert!(!s.sample(1, c(1300, 10), at(3000)));
        // A new core starts over, and a hold keeps it quiet.
        let mut s = Stall::default();
        s.sample(1, c(0, 0), at(0));
        s.sample(1, c(500, 0), at(1000));
        assert!(!s.sample(2, c(900, 0), at(3000)));
        s.hold(at(3000), Duration::from_secs(30));
        s.sample(2, c(1500, 0), at(4000));
        assert!(!s.sample(2, c(2500, 0), at(7000)));
    }

    #[test]
    fn the_grace_follows_the_servers_usual_time() {
        assert_eq!(grace(&[]), Duration::from_secs(2));
        assert_eq!(grace(&[1000, 1200]), Duration::from_millis(4400));
        assert_eq!(grace(&[3000]), Duration::from_secs(6));
    }

    #[test]
    fn network_signature_ignores_noise_but_sees_real_changes() {
        let home = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter("Ethernet", false, [10, 0, 0, 2], 6), adapter("Loopback", true, [127, 0, 0, 1], 24)];
        let same_with_link_local = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter("Spare", true, [169, 254, 3, 4], 53)];
        assert_eq!(network_signature(&home), network_signature(&same_with_link_local));
        let cafe = vec![adapter("Wi-Fi", true, [10, 4, 0, 77], 71)];
        assert_ne!(network_signature(&home), network_signature(&cafe));
    }

    #[test]
    fn network_signature_ignores_tunrays_own_adapter() {
        let home = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71)];
        let with_tunnel = vec![adapter("Wi-Fi", true, [192, 168, 1, 20], 71), adapter(vpn_core::netenv::OWN_ADAPTER, true, [172, 19, 0, 1], 53)];
        assert_eq!(network_signature(&home), network_signature(&with_tunnel));
    }

    #[test]
    fn a_long_gap_between_ticks_means_sleep() {
        assert!(!slept(Duration::from_millis(1200)));
        assert!(slept(Duration::from_secs(45)));
    }

    const MIN: u64 = 60_000;

    #[test]
    fn the_retest_runs_on_its_interval_and_never_when_off_or_busy() {
        let since = 1_000_000;
        assert!(!retest_due(0, Some(since), 0, since + 600 * MIN, false), "0 turns it off");
        assert!(!retest_due(15, None, 0, since + 600 * MIN, false), "not connected");
        assert!(!retest_due(15, Some(since), 0, since + 14 * MIN, false), "too soon after connecting");
        assert!(retest_due(15, Some(since), 0, since + 15 * MIN, false));
        assert!(!retest_due(15, Some(since), 0, since + 15 * MIN, true), "another test is running");
        let ran = since + 15 * MIN;
        assert!(!retest_due(15, Some(since), ran, ran + 10 * MIN, false), "counts from the last run");
        assert!(retest_due(15, Some(since), ran, ran + 15 * MIN, false));
        assert!(retest_due(60, Some(since), 0, since + 60 * MIN, false) && !retest_due(60, Some(since), 0, since + 59 * MIN, false));
    }

    fn r(list: &[(&str, Option<u32>)]) -> Vec<(String, Option<u32>)> {
        list.iter().map(|(id, ms)| (id.to_string(), *ms)).collect()
    }

    #[test]
    fn a_move_needs_twice_as_slow_and_150_ms_slower() {
        let now = 100 * MIN;
        let free = Holds::default();
        assert_eq!(faster_server("a", &r(&[("a", Some(900)), ("b", Some(400)), ("c", Some(300))]), 0, now, free), Some("c".into()));
        assert_eq!(faster_server("a", &r(&[("a", Some(500)), ("b", Some(300))]), 0, now, free), None, "not twice as slow");
        assert_eq!(faster_server("a", &r(&[("a", Some(200)), ("b", Some(90))]), 0, now, free), None, "twice as slow but only 110 ms slower");
        assert_eq!(faster_server("a", &r(&[("a", Some(400)), ("b", Some(250))]), 0, now, free), None);
        assert_eq!(faster_server("a", &r(&[("a", Some(300)), ("b", Some(150))]), 0, now, free), Some("b".into()), "exactly at both limits");
        assert_eq!(faster_server("a", &r(&[("a", None), ("b", Some(100))]), 0, now, free), None, "a failed live server is recovery's job");
        assert_eq!(faster_server("a", &r(&[("a", Some(900)), ("b", None)]), 0, now, free), None, "nothing else works");
        assert_eq!(faster_server("x", &r(&[("a", Some(100))]), 0, now, free), None, "the live server wasn't tested");
    }

    #[test]
    fn no_move_within_ten_minutes_or_while_held() {
        let list = r(&[("a", Some(1200)), ("b", Some(200))]);
        let changed = 50 * MIN;
        assert_eq!(faster_server("a", &list, changed, changed + 9 * MIN, Holds::default()), None);
        assert_eq!(faster_server("a", &list, changed, changed + 10 * MIN, Holds::default()), Some("b".into()));
        let later = changed + 30 * MIN;
        assert_eq!(faster_server("a", &list, changed, later, Holds { blocked: true, busy: false }), None, "the kill switch blocks");
        assert_eq!(faster_server("a", &list, changed, later, Holds { blocked: false, busy: true }), None, "a speed test or connect runs");
    }
}
