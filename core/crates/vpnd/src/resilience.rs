// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Decisions for keeping a connection alive without the user: what to try when the server stops
//! answering, and how to notice that the PC slept or the network changed.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use vpn_core::model::{Profile, Protocol, Security};
#[cfg(any(not(target_os = "android"), test))]
use vpn_core::netenv::Adapter;
use vpn_core::xray::stats::Counters;

/// What a retry knows about UDP on this network.
pub struct Udp<'a> {
    /// Whether a server can't be reached without it.
    pub needs: &'a dyn Fn(&Profile) -> bool,
    /// All of it seems to disappear here, while TCP works.
    pub gone: bool,
}

/// Servers to try one after another in one round: the same one first (after sleep or a network change a fresh connection
/// usually fixes it), then its group. The last place goes to the best server of another group, so a group that is down
/// as a whole doesn't hold the connection back. After a server over UDP, one over TCP comes next, as the network may have
/// stopped passing UDP. Each round goes on with servers not in `tried`, until all of them had a turn.
pub fn fallback_order(current: &Profile, all: &[Profile], last: &HashMap<String, Option<u32>>, tried: &mut HashSet<String>, udp: &Udp, max: usize) -> Vec<String> {
    let by_udp = (udp.needs)(current);
    let mut list = failover_candidates(current, all, last, usize::MAX);
    if by_udp && list.iter().all(|p| (udp.needs)(p)) {
        list.extend(over_tcp_elsewhere(current, all, udp));
    }
    if list.iter().all(|p| tried.contains(&p.id)) {
        tried.clear();
    }
    list.retain(|p| !tried.contains(&p.id));
    if udp.gone {
        list.sort_by_key(|p| (udp.needs)(p));
    }
    let places = max.saturating_sub(1);
    let mut next: Vec<Profile> = Vec::new();
    if places > 0
        && by_udp
        && let Some(n) = list.iter().position(|p| !(udp.needs)(p))
    {
        next.push(list.remove(n));
    }
    let away = (places > next.len()).then(|| list.iter().position(|p| p.group != current.group)).flatten().map(|n| list.remove(n));
    let left = places - next.len() - usize::from(away.is_some());
    next.extend(list.into_iter().take(left));
    next.extend(away);
    if udp.gone {
        next.sort_by_key(|p| (udp.needs)(p));
    }
    tried.extend(next.iter().map(|p| p.id.clone()));
    let mut order: Vec<String> = next.into_iter().map(|p| p.id).collect();
    order.insert(if by_udp && udp.gone { order.len() } else { 0 }, current.id.clone());
    order
}

/// Servers over TCP in other groups that failed or were never tested. Too unsure for any other recovery, but better than
/// nothing when every likelier server needs UDP. Servers behind a DNS tunnel get their turn after everything else.
pub fn over_tcp_elsewhere(current: &Profile, all: &[Profile], udp: &Udp) -> Vec<Profile> {
    all.iter()
        .filter(|p| p.group != current.group && !matches!(p.protocol, Protocol::OpenVpn { .. }))
        .filter(|p| !(udp.needs)(p) && !vpn_core::dns_route::server::asked(p))
        .cloned()
        .collect()
}

/// The first `max` of `list`, with up to half the places kept for servers over TCP, so a long list of UDP servers can't
/// push them all out. The order stays.
pub fn first_of(list: Vec<Profile>, udp: &Udp, max: usize) -> Vec<Profile> {
    let tcp = list.iter().filter(|p| !(udp.needs)(p)).count();
    let mut for_tcp = tcp.min(max / 2);
    let mut open = max - for_tcp;
    list.into_iter()
        .filter(|p| {
            let place = if !(udp.needs)(p) && for_tcp > 0 { &mut for_tcp } else { &mut open };
            let free = *place > 0;
            *place = place.saturating_sub(1);
            free
        })
        .collect()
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

/// How long a failover round waits after the first answer of a kind for faster ones still being tested.
pub const SETTLE: Duration = Duration::from_millis(1500);

/// Every server gets a fresh try this often while none of the group answered. A line can drop everything for a few
/// seconds, and one try per server would then count the whole group as down.
pub const TRY_EVERY: Duration = Duration::from_secs(2);
/// How long one try may take. Some servers need several seconds to open a connection on a filtered line.
pub const TRY_TIMEOUT: Duration = Duration::from_secs(8);
/// How long the group gets to answer before another group's server is taken.
pub const GROUP_PATIENCE: Duration = Duration::from_secs(10);

/// Within this of the fastest answer, a server with the live one's exit is taken instead, so sites see no change.
pub const SAME_EXIT_MARGIN_MS: u32 = 100;

/// The server a failover round moves to, from those that answered and their delay: the live server itself from a
/// fresh connection, which keeps the exit; else the fastest, unless one with the live server's exit is nearly as fast.
pub fn best_answer<'a>(current: &Profile, answers: &'a [(Profile, u32)]) -> Option<&'a (Profile, u32)> {
    if let Some(a) = answers.iter().find(|(p, _)| p.id == current.id) {
        return Some(a);
    }
    let fastest = answers.iter().min_by_key(|(_, ms)| *ms)?;
    let same_exit = answers.iter().filter(|(p, _)| same_backend(current, p)).min_by_key(|(_, ms)| *ms);
    Some(same_exit.filter(|(_, ms)| *ms <= fastest.1.saturating_add(SAME_EXIT_MARGIN_MS)).unwrap_or(fastest))
}

/// One kind of server in a failover round: how many are still being tested, and how long ago the first answered.
#[derive(Debug, Clone, Copy, Default)]
pub struct Round {
    pub pending: usize,
    pub first_answer: Option<Duration>,
    /// Another try is still due if none of them answers.
    pub retry: bool,
}

/// What a failover round does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    /// Move to the best answer of the live server's group.
    Group,
    /// Move to the best answer of another group.
    Away,
    /// Nothing answered.
    Down,
}

/// The group decides first: its best answer once all its tests are done, or [`SETTLE`] after its first answer.
/// Another group's server is only taken when every try of the group failed, never while one is running or due.
pub fn step(group: Round, away: Round) -> Step {
    let settled = |r: Round| r.pending == 0 || r.first_answer.is_some_and(|t| t >= SETTLE);
    match (group.first_answer, away.first_answer) {
        (Some(_), _) if settled(group) => Step::Group,
        (Some(_), _) => Step::Wait,
        (None, _) if group.pending > 0 || group.retry => Step::Wait,
        (None, Some(_)) if settled(away) => Step::Away,
        (None, Some(_)) => Step::Wait,
        (None, None) if away.pending > 0 || away.retry => Step::Wait,
        (None, None) => Step::Down,
    }
}

/// Servers to fall back on when the live one stops answering, best bets first: the whole group of the live server by
/// last result (siblings first, then untested ones, then ones that failed), then other groups' working servers. One
/// failed test says little, so it only puts a server of the group last. Never OpenVPN servers, which take too long to
/// try. `last` maps a server to its last result: Some(ms) worked, None failed, missing never tested.
pub fn failover_candidates(current: &Profile, all: &[Profile], last: &HashMap<String, Option<u32>>, max: usize) -> Vec<Profile> {
    let mut list: Vec<(bool, u8, u8, u32, &Profile)> = all
        .iter()
        .filter(|p| p.id != current.id && !matches!(p.protocol, Protocol::OpenVpn { .. }) && !vpn_core::dns_route::server::asked(p))
        .filter_map(|p| {
            let (state, ms) = match last.get(&p.id) {
                Some(Some(ms)) => (0, *ms),
                None => (1, u32::MAX),
                Some(None) => (2, u32::MAX),
            };
            let rank = closeness(current, p);
            if (rank == 3 && state > 0) || (rank == 2 && state == 2) {
                return None;
            }
            Some((rank > 1, state, rank, ms, p))
        })
        .collect();
    list.sort_by_key(|(away, state, rank, ms, _)| (*away, *state, *rank, *ms));
    list.into_iter().take(max).map(|(.., p)| p.clone()).collect()
}

/// The servers one failover round tests.
#[derive(Debug, Default)]
pub struct Racers {
    /// The live server's group.
    pub group: Vec<Profile>,
    /// Other groups' working servers, for when no server of the group answers.
    pub away: Vec<Profile>,
    /// Servers of the group that wait for the next round.
    pub left_out: usize,
}

/// The servers one round tests: every server of the live one's group and every working server of other groups, at
/// most `max` of each. A longer list takes turns: `tried` had theirs in earlier rounds and wait until the rest of their
/// kind had theirs too.
pub fn next_racers(current: &Profile, all: &[Profile], last: &HashMap<String, Option<u32>>, tried: &mut HashSet<String>, udp: &Udp, max: usize) -> Racers {
    let (group, away): (Vec<Profile>, Vec<Profile>) = failover_candidates(current, all, last, usize::MAX).into_iter().partition(|p| p.group == current.group);
    let left_out = group.len().saturating_sub(max);
    let mut turn = |list: Vec<Profile>| {
        if list.len() <= max || list.iter().all(|p| tried.contains(&p.id)) {
            tried.retain(|id| !list.iter().any(|p| p.id == *id));
        }
        let next = first_of(list.into_iter().filter(|p| !tried.contains(&p.id)).collect(), udp, max);
        tried.extend(next.iter().map(|p| p.id.clone()));
        next
    };
    let group = turn(group);
    let away = turn(away);
    Racers { group, away, left_out }
}

/// How long after leaving a group the first look back is, longer each time the group was left again soon after.
pub fn home_wait(again: u32) -> Duration {
    (Duration::from_secs(5) * 2u32.pow(again.min(7))).min(HOME_WAIT_MAX)
}
/// Looks back that find nothing get further apart, up to this.
pub const HOME_MISS_WAIT: Duration = Duration::from_secs(60);
pub const HOME_WAIT_MAX: Duration = Duration::from_secs(600);
/// Between the first pass of the group that was left and the one that confirms it.
pub const HOME_CONFIRM: Duration = Duration::from_secs(3);
/// Leaving the same group again within this long makes the next look back wait longer.
pub const LEFT_LATELY: Duration = Duration::from_secs(900);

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
/// TunRay's own adapters are left out. VPN mode recreating one isn't a network change, and counting it would make every
/// reconnect trigger another.
#[cfg(any(not(target_os = "android"), test))]
pub fn network_signature(adapters: &[Adapter]) -> String {
    let mut parts: Vec<String> = adapters
        .iter()
        .filter(|a| a.up && a.if_type != 24 && !vpn_core::netenv::is_own(&a.name))
        .flat_map(|a| a.ipv4.iter().filter(|(ip, _)| !ip.is_link_local()).map(move |(ip, p)| format!("{}={ip}/{p}", a.name)))
        .collect();
    parts.sort();
    parts.join(";")
}

/// A one-second tick that arrives much later than that means the machine was asleep. A phone naps all the time with the
/// screen off, so only a longer sleep counts there.
pub fn slept(gap: Duration) -> bool {
    gap > Duration::from_secs(if cfg!(target_os = "android") { 60 } else { 10 })
}

/// A clock that keeps counting while the machine sleeps, which only Windows' usual one does.
pub fn wall_clock() -> Duration {
    #[cfg(unix)]
    {
        #[cfg(any(target_os = "android", target_os = "linux"))]
        const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;
        #[cfg(not(any(target_os = "android", target_os = "linux")))]
        const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `t` is a valid timespec for the call to fill.
        unsafe { libc::clock_gettime(CLOCK, &mut t) };
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    }
    #[cfg(not(unix))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed()
    }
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

    const NO_UDP: Udp = Udp { needs: &|_| false, gone: false };
    /// Servers whose id starts with "u" need UDP.
    const U: &dyn Fn(&Profile) -> bool = &|p| p.id.starts_with('u');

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
        assert_eq!(fallback_order(&live, &all, &last, &mut Default::default(), &NO_UDP, 4), ["live", "fast", "slow", "away"], "the group first, and one place for another group");
        assert_eq!(fallback_order(&live, &all, &last, &mut Default::default(), &NO_UDP, 3), ["live", "fast", "away"]);
        assert_eq!(fallback_order(&live, &all, &last, &mut Default::default(), &NO_UDP, 10), ["live", "fast", "slow", "untested", "dead", "away"]);
        assert_eq!(fallback_order(&live, &all[..2], &last, &mut Default::default(), &NO_UDP, 4), ["live", "away"], "nothing else in the group");
        assert_eq!(fallback_order(&live, &all[2..], &last, &mut Default::default(), &NO_UDP, 3), ["live", "fast", "slow"], "no other group");
        assert_eq!(fallback_order(&live, &[], &HashMap::new(), &mut Default::default(), &NO_UDP, 4), ["live"]);
    }

    #[test]
    fn a_failed_test_never_leaves_only_another_group() {
        // Seen live: a background test failed for the whole group, and the next hiccup moved to WARP without trying it.
        let live = link("live", "cdn.example.com", "g");
        let all = vec![live.clone(), link("warp", "w.example.com", "warp"), link("b", "b.example.com", "g"), link("c", "c.example.com", "g")];
        let last: HashMap<String, Option<u32>> = [("live", None), ("b", None), ("c", None), ("warp", Some(70))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        assert_eq!(fallback_order(&live, &all, &last, &mut Default::default(), &NO_UDP, 4), ["live", "b", "c", "warp"]);
        let mut tried = Default::default();
        for _ in 0..3 {
            let r = next_racers(&live, &all, &last, &mut tried, &NO_UDP, 5);
            assert_eq!((ids(&r.group), ids(&r.away), r.left_out), (vec!["b", "c"], vec!["warp"], 0), "a small group is tested in full every round");
        }
    }

    #[test]
    fn a_dropped_udp_server_is_followed_by_one_over_tcp() {
        let live = link("u-live", "cdn.example.com", "g");
        let mut all = vec![live.clone()];
        all.extend((0..6).map(|i| link(&format!("u{i}"), &format!("u{i}.example.com"), "g")));
        all.extend([link("t", "t.example.com", "g"), link("w", "w.example.com", "warp"), link("x", "x.example.com", "h")]);
        let last: HashMap<String, Option<u32>> = (0..6).map(|i| (format!("u{i}"), Some(100 + i))).chain([("t".to_string(), Some(900)), ("w".to_string(), Some(80))]).collect();
        let mut tried = Default::default();
        let mut round = |gone| fallback_order(&live, &all, &last, &mut tried, &Udp { needs: U, gone }, 4);
        assert_eq!(round(false), ["u-live", "t", "u0", "w"]);
        assert_eq!(round(false), ["u-live", "u1", "u2", "u3"], "the next round goes on with the others");
        assert_eq!(round(false), ["u-live", "u4", "u5"]);
        assert_eq!(round(true), ["t", "w", "u0", "u-live"], "all had a turn, and the dropped one can't answer without UDP");

        let only = [live.clone(), link("u0", "u0.example.com", "g"), link("x", "x.example.com", "h")];
        let order = |all: &[Profile]| fallback_order(&live, all, &HashMap::new(), &mut Default::default(), &Udp { needs: U, gone: false }, 4);
        assert_eq!(order(&only), ["u-live", "x", "u0"], "an untested one elsewhere is all there is over TCP");
        assert_eq!(order(&only[..2]), ["u-live", "u0"]);
    }

    #[test]
    fn many_udp_servers_leave_places_for_tcp() {
        let list = |udp: usize, tcp: usize| -> Vec<Profile> {
            (0..udp).map(|i| link(&format!("u{i}"), &format!("u{i}.example.com"), "g")).chain((0..tcp).map(|i| link(&format!("t{i}"), &format!("t{i}.example.com"), "g"))).collect()
        };
        let count = |l: &[Profile]| (l.iter().filter(|p| U(p)).count(), l.iter().filter(|p| !U(p)).count());
        let udp = Udp { needs: U, gone: false };
        assert_eq!(count(&first_of(list(100, 3), &udp, 64)), (61, 3));
        assert_eq!(count(&first_of(list(100, 100), &udp, 64)), (32, 32));
        assert_eq!(count(&first_of(list(2, 100), &udp, 64)), (2, 62));
        assert_eq!(count(&first_of(list(5, 5), &udp, 64)), (5, 5));
        assert_eq!(first_of(list(0, 100), &udp, 2).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["t0", "t1"]);
    }

    #[test]
    fn a_dns_tunnel_is_no_stand_in_for_udp() {
        let mut u = url::Url::parse("trojan://pw@203.0.113.2:53?type=kcp&security=tls&sni=t.example#dns").unwrap();
        u.query_pairs_mut().append_pair("fm", r#"{"udp":[{"type":"xdns","settings":{"domains":[{"names":["t.example"]}]}}]}"#);
        let mut dns = vpn_core::parse::parse_link(u.as_str()).unwrap();
        dns.group = "other".into();
        let (live, tcp) = (link("live", "a.example.com", "g"), link("tcp", "b.example.com", "other"));
        let udp = Udp { needs: &|p: &Profile| p.id == "live", gone: true };
        assert_eq!(ids(&over_tcp_elsewhere(&live, &[live.clone(), dns, tcp], &udp)), ["tcp"]);
    }

    fn ids(list: &[Profile]) -> Vec<&str> {
        list.iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn the_whole_group_is_tested_with_the_working_servers_of_other_groups() {
        let live = link("live", "cdn.example.com", "g");
        let all = vec![
            live.clone(),
            link("slow", "a.example.com", "g"),
            link("fast", "b.example.com", "g"),
            link("dead", "c.example.com", "g"),
            link("untested", "d.example.com", "g"),
            link("w1", "w.example.com", "warp"),
            link("w-dead", "x.example.com", "warp"),
            link("h-untested", "y.example.com", "h"),
            link("h1", "z.example.com", "h"),
        ];
        let last: HashMap<String, Option<u32>> =
            [("slow", Some(900)), ("fast", Some(300)), ("dead", None), ("w1", Some(80)), ("w-dead", None), ("h1", Some(40))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let r = next_racers(&live, &all, &last, &mut Default::default(), &NO_UDP, 64);
        assert_eq!(ids(&r.group), ["fast", "slow", "untested", "dead"], "a failed last test doesn't leave a server of the group out");
        assert_eq!(ids(&r.away), ["h1", "w1"]);
        assert_eq!(r.left_out, 0);
    }

    #[test]
    fn a_huge_group_takes_turns() {
        let live = link("live", "cdn.example.com", "g");
        let mut all = vec![live.clone(), link("w1", "w.example.com", "warp"), link("w2", "x.example.com", "warp")];
        all.extend((0..7).map(|i| link(&format!("s{i}"), &format!("s{i}.example.com"), "g")));
        let last: HashMap<String, Option<u32>> = (0..7).map(|i| (format!("s{i}"), Some(100 + i))).chain([("w1".to_string(), Some(50)), ("w2".to_string(), Some(60))]).collect();
        let mut tried = Default::default();
        let mut round = || {
            let r = next_racers(&live, &all, &last, &mut tried, &NO_UDP, 5);
            (ids(&r.group).join(" "), ids(&r.away).join(" "), r.left_out)
        };
        assert_eq!(round(), ("s0 s1 s2 s3 s4".into(), "w1 w2".into(), 2));
        assert_eq!(round(), ("s5 s6".into(), "w1 w2".into(), 2), "the rest of the group next");
        assert_eq!(round(), ("s0 s1 s2 s3 s4".into(), "w1 w2".into(), 2), "then from the best again");
    }

    #[test]
    fn the_fastest_answer_wins_but_the_live_server_keeps_its_place() {
        let live = link("live", "cdn.example.com", "g");
        let (sib, a, b) = (link("sib", "cdn.example.com", "g"), link("a", "a.example.com", "g"), link("b", "b.example.com", "g"));
        let pick = |answers: &[(Profile, u32)]| best_answer(&live, answers).map(|(p, ms)| (p.id.clone(), *ms));
        assert_eq!(pick(&[]), None);
        assert_eq!(pick(&[(a.clone(), 400), (b.clone(), 120)]), Some(("b".into(), 120)), "not the first to answer, the fastest");
        assert_eq!(pick(&[(b.clone(), 120), (live.clone(), 700)]), Some(("live".into(), 700)), "a fresh connection to the live server keeps the exit");
        assert_eq!(pick(&[(b.clone(), 120), (sib.clone(), 220)]), Some(("sib".into(), 220)), "the same exit, nearly as fast");
        assert_eq!(pick(&[(b.clone(), 120), (sib.clone(), 221)]), Some(("b".into(), 120)), "the same exit, but too slow");
    }

    #[test]
    fn the_group_is_left_only_when_none_of_it_answered() {
        let r = |pending: usize, first_ms: Option<u64>| Round { pending, first_answer: first_ms.map(Duration::from_millis), retry: false };
        let (none, settled) = (Some(0), Some(SETTLE.as_millis() as u64));
        assert_eq!(step(r(3, None), r(0, Some(4000))), Step::Wait, "another group answered, but the group is still being tested");
        assert_eq!(step(r(0, None), r(0, Some(4000))), Step::Away, "every test of the group failed");
        assert_eq!(step(r(0, None), r(2, none)), Step::Wait, "another group's first answer waits for faster ones");
        assert_eq!(step(r(0, None), r(2, settled)), Step::Away);
        assert_eq!(step(r(2, none), r(0, Some(4000))), Step::Wait, "the group's first answer waits for faster ones");
        assert_eq!(step(r(2, settled), r(0, None)), Step::Group);
        assert_eq!(step(r(0, none), r(5, None)), Step::Group, "all of the group is done");
        assert_eq!(step(r(0, None), r(1, None)), Step::Wait);
        assert_eq!(step(r(0, None), r(0, None)), Step::Down);
        let due = Round { retry: true, ..r(0, None) };
        assert_eq!(step(due, r(0, Some(4000))), Step::Wait, "the group gets another try before it's left");
        assert_eq!(step(r(0, None), due), Step::Wait);
        assert_eq!(step(Round { retry: true, ..r(0, none) }, r(0, None)), Step::Group, "no more tries once one answered");
    }

    #[test]
    fn the_look_back_waits_longer_each_time() {
        assert_eq!([0, 1, 2, 5, 40].map(|n| home_wait(n).as_secs()), [5, 10, 20, 160, 600]);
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
        assert_eq!(ids, ["sib", "fast", "untested", "dead", "away", "away-sib"]);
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
        assert!(slept(Duration::from_secs(75)));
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
