// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What works best on this network, learned from tests and connections that happen anyway. Nothing is sent for it, and
//! it stays on the PC. The results it is kept in are swapped with the network, so each network has its own.

use std::collections::HashMap;

use vpn_core::dns_route::server::asked;
use vpn_core::model::Profile;
use vpn_ipc::LastResult;

use super::switching::Judge;
use super::udp::needs_udp;
use super::{Daemon, Inner, Results};

/// Where a server starts: likely to work, but not as sure as one that kept working.
const START: f32 = 0.8;
/// How much one test counts.
const STEP: f32 = 0.25;

impl Results {
    /// A test or a connect passed or failed.
    pub(super) fn learn(&mut self, worked: bool) {
        let was = self.steady.unwrap_or(START);
        self.steady = Some(was + STEP * (f32::from(u8::from(worked)) - was));
    }

    /// The server stopped answering while it was in use, which says more than a failed test.
    pub(super) fn learn_drop(&mut self) {
        self.steady = Some(self.steady.unwrap_or(START) / 2.0);
    }

    /// The delay as it counts for picking a server: one that keeps failing has to be up to three times as fast.
    pub(super) fn cost(&self) -> Option<u32> {
        match self.real {
            Some(LastResult::Ok { ms }) => Some((ms as f32 * (3.0 - 2.0 * self.steady.unwrap_or(START))) as u32),
            _ => None,
        }
    }
}

/// How a server connects. Filters block by this more than by address.
fn way(p: &Profile) -> (&'static str, &'static str, &'static str) {
    (p.protocol.name(), p.transport.name(), p.security.name())
}

impl Inner {
    /// Puts servers of the kinds that work on this network first. Kinds nothing is known about come in the middle.
    pub(super) fn by_way(&self, list: &mut [Profile]) {
        let mut seen: HashMap<_, (u32, u32)> = HashMap::new();
        for p in &self.profiles {
            let worked = match self.results.get(&p.id).and_then(|r| r.real.as_ref()) {
                Some(LastResult::Ok { .. } | LastResult::Reachable { .. }) => 1,
                Some(LastResult::Failed { .. }) => 0,
                _ => continue,
            };
            let (ok, all) = seen.entry(way(p)).or_default();
            *ok += worked;
            *all += 1;
        }
        let gone = self.udp_gone();
        // Out of a thousand, so it can be sorted on.
        list.sort_by_key(|p| {
            let (ok, all) = seen.get(&way(p)).copied().unwrap_or_default();
            (asked(p), gone && needs_udp(&self.ready(p)), std::cmp::Reverse((ok + 1) * 1000 / (all + 2)))
        });
    }
}

impl Daemon {
    /// The server to connect to when the user leaves the choice to TunRay: the best that worked on this network. On a
    /// network with no results yet, one that worked on the most other networks, then one of a kind that works here.
    pub(super) fn first_pick(&self, inner: &Inner, judge: &Judge) -> Option<String> {
        let gone = inner.udp_gone();
        let fits = |p: &&Profile| judge.likely(p) && !matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. });
        if let Some((_, p)) =
            inner.profiles.iter().filter_map(|p| Some((inner.results.get(&p.id)?.cost()?, p))).filter(|(_, p)| fits(p)).min_by_key(|(cost, p)| (asked(p), gone && needs_udp(&inner.ready(p)), *cost))
        {
            return Some(p.id.clone());
        }
        let mut list: Vec<Profile> = inner.profiles.iter().filter(|p| inner.results.get(&p.id).is_none_or(|r| r.real.is_none())).filter(fits).cloned().collect();
        inner.by_way(&mut list);
        let nets = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
        let elsewhere = |id: &str| nets.saved.values().filter(|k| k.results.get(id).is_some_and(|r| r.cost().is_some())).count();
        list.sort_by_key(|p| (asked(p), gone && needs_udp(&inner.ready(p)), std::cmp::Reverse(elsewhere(&p.id))));
        list.first().map(|p| p.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(link: &str) -> Profile {
        vpn_core::parse::parse_link(link).unwrap()
    }

    #[test]
    fn a_server_that_keeps_working_beats_a_faster_one_that_fails() {
        let of = |ms, tests: &[bool]| {
            let mut r = Results { real: Some(LastResult::Ok { ms }), ..Default::default() };
            tests.iter().for_each(|t| r.learn(*t));
            r
        };
        let steady = of(150, &[true; 6]);
        let shaky = of(100, &[false, true, false, false, true]);
        assert!(steady.cost() < shaky.cost(), "{:?} {:?}", steady.cost(), shaky.cost());
        assert!(of(100, &[true]).cost() < of(300, &[true; 9]).cost(), "a much faster one still wins");
        let mut dropped = of(150, &[true; 6]);
        dropped.learn_drop();
        assert!(dropped.cost() > steady.cost());
    }

    #[tokio::test]
    async fn a_new_network_starts_with_what_worked_elsewhere_or_with_a_kind_that_works() {
        let d = std::env::temp_dir().join(format!("tunray-learning-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let ws = |n: u8| server(&format!("trojan://pw@203.0.113.{n}:443?type=ws&security=tls&sni=a.example#ws{n}"));
        let tcp = |n: u8| server(&format!("trojan://pw@203.0.113.{n}:443?security=tls&sni=a.example#tcp{n}"));
        let (a, b, c, e) = (tcp(1), tcp(2), ws(3), ws(4));
        let ok = Results { real: Some(LastResult::Ok { ms: 80 }), ..Default::default() };
        let failed = Results { real: Some(LastResult::Failed { reason: "x".into() }), ..Default::default() };
        let mut inner = daemon.inner.lock().await;
        inner.profiles = vec![a.clone(), b.clone(), c.clone(), e.clone()];
        let judge = daemon.judge(&inner, None);

        daemon.net_results.lock().unwrap().saved.insert("home".into(), super::super::net_results::Kept { left_at: 1, results: [(b.id.clone(), ok.clone())].into() });
        assert_eq!(daemon.first_pick(&inner, &judge), Some(b.id.clone()));
        daemon.net_results.lock().unwrap().saved.clear();

        inner.results.insert(a.id.clone(), failed);
        assert_eq!(daemon.first_pick(&inner, &judge), Some(c.id.clone()), "plain TCP failed here, so WebSocket goes first");
        inner.results.insert(e.id.clone(), ok);
        assert_eq!(daemon.first_pick(&inner, &judge), Some(e.id.clone()), "one that works here comes first");
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}
