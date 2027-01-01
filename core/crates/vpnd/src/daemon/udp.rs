// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Networks where all UDP disappears for a while, with TCP still working. That says nothing about the servers that need
//! UDP, so what was learned about them stays, and servers over TCP go first until UDP is back.

use std::collections::HashMap;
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
    /// Servers that worked here and failed just now, with what was known about them before.
    lost: HashMap<String, (Instant, Option<f32>)>,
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

    /// Keeps what a test or a connection showed about a server, unless the network is to blame.
    pub(super) fn learned(&mut self, id: &str, seen: Seen) {
        let udp = self.profiles.iter().any(|p| p.id == id && needs_udp(&self.ready(p)));
        if udp && seen == Seen::Worked {
            self.udp = Udp::default();
        } else if udp {
            if self.udp_gone() {
                return;
            }
            let steady = self.results.get(id).and_then(|r| r.steady);
            self.udp.lost.retain(|_, (at, _)| at.elapsed() < TOGETHER);
            if steady.is_some_and(|s| s >= SOLID) {
                self.udp.lost.entry(id.to_string()).or_insert((Instant::now(), steady));
            }
            if self.udp.lost.len() > 1 {
                for (id, (_, was)) in std::mem::take(&mut self.udp.lost) {
                    self.results.entry(id).or_default().steady = was;
                }
                self.udp.gone = Some(Instant::now());
                return;
            }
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
        inner.profiles = vec![a.clone(), b.clone(), c.clone(), tcp.clone()];
        for p in [&a, &b, &c, &tcp] {
            inner.learned(&p.id, Seen::Worked);
        }
        let steady = |i: &Inner, p: &Profile| i.results[&p.id].steady.unwrap();
        let before = steady(&inner, &a);

        inner.learned(&a.id, Seen::Failed);
        assert!(!inner.udp_gone() && steady(&inner, &a) < before, "one failure is that server's");
        inner.learned(&b.id, Seen::Dropped);
        inner.learned(&c.id, Seen::Failed);
        assert!(inner.udp_gone());
        for p in [&a, &b, &c] {
            assert_eq!(steady(&inner, p), before);
        }
        inner.learned(&tcp.id, Seen::Failed);
        assert!(steady(&inner, &tcp) < before, "TCP failures still count");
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
