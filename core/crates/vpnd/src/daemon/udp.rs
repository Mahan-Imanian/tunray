// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Networks where all UDP disappears for a while, with TCP still working. That says nothing about the servers that need
//! UDP, so what was learned about them stays, and servers over TCP go first until UDP is back.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use vpn_core::model::{Profile, Protocol};

use super::Inner;

/// Servers over UDP that fail this close together point at the network.
const TOGETHER: Duration = Duration::from_secs(10 * 60);
/// How long UDP counts as gone. After that it is tried again like anything else.
const HOLD: Duration = Duration::from_secs(60 * 60);
/// A server that worked at least this reliably here isn't expected to fail.
const SOLID: f32 = 0.5;

#[derive(Default)]
pub(super) struct Udp {
    /// Servers that worked here and failed just now, with their address and what was known about them before.
    lost: HashMap<String, (Instant, String, Option<f32>)>,
    /// When a server over TCP last worked. Without one, the whole internet may be down.
    tcp: Option<Instant>,
    gone: Option<Instant>,
}

/// The server can't be reached at all without UDP. OpenVPN runs over either, and lookups often pass where
/// other UDP doesn't, so neither is counted.
pub(super) fn needs_udp(p: &Profile) -> bool {
    !matches!(p.protocol, Protocol::OpenVpn { .. }) && !vpn_core::dns_route::server::asked(p) && !vpn_core::tester::dials_tcp(p)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Seen {
    Worked,
    Failed,
    /// It stopped answering while it was in use.
    Dropped,
}

impl Inner {
    pub(super) fn udp_gone(&self) -> bool {
        self.udp.gone.is_some_and(|t| t.elapsed() < HOLD)
    }

    /// Decides whether the network drops UDP: servers at two addresses failed, and TCP has worked since.
    fn find_udp_gone(&mut self) {
        self.udp.lost.retain(|_, (at, ..)| at.elapsed() < TOGETHER);
        let places: HashSet<&String> = self.udp.lost.values().map(|(_, place, _)| place).collect();
        let since = self.udp.lost.values().map(|(at, ..)| *at).min();
        if places.len() < 2 || self.udp.tcp < since {
            return;
        }
        for (id, (.., was)) in std::mem::take(&mut self.udp.lost) {
            self.results.entry(id).or_default().steady = was;
        }
        self.udp.gone = Some(Instant::now());
    }

    /// Keeps what a test or a connection showed about a server, unless the network is to blame.
    pub(super) fn learned(&mut self, id: &str, seen: Seen) {
        let p = self.profiles.iter().find(|p| p.id == id).map(|p| self.ready(p));
        let udp = p.as_ref().is_some_and(needs_udp);
        if udp && seen == Seen::Worked {
            self.udp = Udp::default();
        } else if udp {
            if self.udp_gone() {
                return;
            }
            let steady = self.results.get(id).and_then(|r| r.steady);
            if let Some(p) = p.filter(|_| steady.is_some_and(|s| s >= SOLID)) {
                let place = vpn_core::chain::dialled(&p).address;
                self.udp.lost.entry(id.to_string()).or_insert((Instant::now(), place, steady));
            }
            self.find_udp_gone();
            if self.udp_gone() {
                return;
            }
        } else if seen == Seen::Worked && p.is_some_and(|p| vpn_core::tester::dials_tcp(&p)) {
            self.udp.tcp = Some(Instant::now());
            self.find_udp_gone();
        }
        let r = self.results.entry(id.to_string()).or_default();
        match seen {
            Seen::Worked => r.learn(true),
            Seen::Failed => r.learn(false),
            Seen::Dropped => r.learn_drop(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::Daemon;

    #[tokio::test]
    async fn a_udp_outage_leaves_the_servers_alone() {
        let d = std::env::temp_dir().join(format!("tunray-udp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let link = |l: String| vpn_core::parse::parse_link(&l).unwrap();
        let hy = |n: u8| link(format!("hysteria2://pw@203.0.113.{n}:443?sni=a.example#hy{n}"));
        let (a, b, c, tcp) = (hy(1), hy(2), hy(3), link("trojan://pw@203.0.113.9:443?security=tls&sni=a.example#tcp".into()));
        assert!(needs_udp(&a) && !needs_udp(&tcp));
        let mut inner = daemon.inner.lock().await;
        let a2 = link("hysteria2://pw@203.0.113.1:8443?sni=a.example#hy1b".into());
        inner.profiles = vec![a.clone(), b.clone(), c.clone(), tcp.clone(), a2.clone()];
        for p in [&a, &b, &c, &tcp, &a2] {
            inner.learned(&p.id, Seen::Worked);
        }
        let steady = |i: &Inner, p: &Profile| i.results[&p.id].steady.unwrap();
        let before = steady(&inner, &a);

        inner.learned(&a.id, Seen::Failed);
        assert!(!inner.udp_gone() && steady(&inner, &a) < before, "one failure is that server's");
        inner.learned(&a2.id, Seen::Failed);
        inner.learned(&tcp.id, Seen::Worked);
        assert!(!inner.udp_gone(), "two servers at one address are one machine");
        inner.learned(&a.id, Seen::Worked);

        // Without TCP it may be the whole internet.
        inner.results.get_mut(&a.id).unwrap().steady = Some(before);
        inner.learned(&a.id, Seen::Failed);
        inner.learned(&b.id, Seen::Dropped);
        inner.learned(&c.id, Seen::Failed);
        assert!(!inner.udp_gone());
        inner.learned(&tcp.id, Seen::Worked);
        assert!(inner.udp_gone());
        for p in [&a, &b, &c] {
            assert_eq!(steady(&inner, p), before);
        }
        let was = steady(&inner, &tcp);
        inner.learned(&tcp.id, Seen::Failed);
        assert!(steady(&inner, &tcp) < was, "TCP failures still count");
        let mut list = vec![a.clone(), tcp.clone(), b.clone()];
        inner.by_way(&mut list);
        assert_eq!(list[0].id, tcp.id);

        // Through an entry over TCP it says nothing about UDP.
        vpn_core::chain::set_own(&mut inner.profiles[0], Some(&vpn_core::chain::Own { id: tcp.id.clone(), always: false }));
        inner.results.get_mut(&a.id).unwrap().split = Some(vpn_core::antifilter::Step::Entry);
        inner.learned(&a.id, Seen::Worked);
        assert!(inner.udp_gone());

        inner.learned(&c.id, Seen::Worked);
        assert!(!inner.udp_gone(), "one that works over UDP ends it");
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}
