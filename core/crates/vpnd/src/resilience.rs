// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Decisions for keeping a connection alive without the user: what to try when the server stops
//! answering, and how to notice that the PC slept or the network changed.

use std::time::Duration;

use vpn_core::netenv::Adapter;

/// The same server first (after sleep or a network change a fresh connection usually fixes it), then servers that passed
/// their last test, fastest first.
pub fn fallback_order(current: &str, candidates: &[(String, Option<u32>)], max: usize) -> Vec<String> {
    let mut rest: Vec<&(String, Option<u32>)> = candidates.iter().filter(|(id, ms)| id != current && ms.is_some()).collect();
    rest.sort_by_key(|(_, ms)| ms.unwrap_or(u32::MAX));
    std::iter::once(current.to_string()).chain(rest.into_iter().map(|(id, _)| id.clone())).take(max).collect()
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
    fn retries_the_same_server_then_the_fastest_working_ones() {
        let c = vec![("a".to_string(), Some(800)), ("b".to_string(), Some(300)), ("c".to_string(), None), ("d".to_string(), Some(500))];
        assert_eq!(fallback_order("a", &c, 4), vec!["a", "b", "d"]);
        assert_eq!(fallback_order("a", &c, 2), vec!["a", "b"]);
        assert_eq!(fallback_order("x", &[], 4), vec!["x"], "with nothing tested, only the reconnect is tried");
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
