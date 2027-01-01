// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The last way: servers behind a DNS tunnel. They are slow and easy to notice, so they wait until nothing else
//! answers, and TunRay leaves them as soon as an ordinary server does.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use vpn_core::dns_route::server;
use vpn_core::model::Profile;
use vpn_ipc::{ConnPhase, LastResult};

use super::{Daemon, Inner, Results};

/// How long to leave them alone after none of them worked.
const AGAIN: Duration = Duration::from_secs(120);
const MOST: usize = 2;

/// The servers behind a DNS tunnel among `all`, those that worked on this network first.
fn over_dns(all: &[Profile], results: &HashMap<String, Results>) -> Vec<Profile> {
    let mut list: Vec<Profile> = all.iter().filter(|p| server::is(p)).cloned().collect();
    list.sort_by_key(|p| match results.get(&p.id).and_then(|r| r.real.as_ref()) {
        Some(LastResult::Ok { .. } | LastResult::Reachable { .. }) => 0,
        Some(LastResult::Failed { .. }) => 2,
        _ => 1,
    });
    list.truncate(MOST);
    list
}

impl Inner {
    /// The live connection is a DNS tunnel, so nothing that isn't needed goes through it.
    pub(super) fn on_dns(&self) -> bool {
        self.session.as_ref().map(|s| &s.profile).or_else(|| self.vpn.as_ref().map(|v| &v.0)).is_some_and(server::asked)
    }
}

impl Daemon {
    /// What to try after `from` and every ordinary server failed. Empty for a while after it was asked.
    pub(super) async fn last_ways(&self, from: &Profile) -> Vec<Profile> {
        let mut inner = self.inner.lock().await;
        if !inner.settings.auto_switch || server::asked(from) || inner.dns_tried.is_some_and(|t| t.elapsed() < AGAIN) {
            return Vec::new();
        }
        let judge = self.judge(&inner, Some(from));
        let list = over_dns(&self.allowed(&inner, &judge, &from.id).0, &inner.results);
        if !list.is_empty() {
            inner.dns_tried = Some(Instant::now());
        }
        list
    }

    /// Connects through a DNS tunnel after connect `asked` to `failed` and its stand-ins failed.
    pub(super) async fn connect_over_dns(self: &Arc<Self>, failed: &Profile, asked: u64) {
        let list = self.last_ways(failed).await;
        let mut turn = asked;
        for to in list {
            let free = {
                let inner = self.inner.lock().await;
                inner.phase == ConnPhase::Off && inner.queued.is_none() && self.conn_gen.load(SeqCst) == turn && !self.blocked.load(SeqCst)
            };
            if !free {
                return;
            }
            self.push_log("info", "app", format!("No other server answered, so TunRay is trying {} over DNS. This is slow", to.name));
            self.note_auto(Some(failed), &to.id);
            if self.connect_wait(to.id.clone(), false).await {
                self.note_recovery_move(failed, &to);
                self.say_on_dns(&to);
                return;
            }
            turn = self.conn_gen.load(SeqCst);
        }
    }

    fn say_on_dns(&self, to: &Profile) {
        let detail = "Only DNS gets through, so this connection is slow. TunRay goes back as soon as another server answers.".into();
        self.notice_full("warning", format!("Connected to {}", to.name), Some(detail), Some("on_dns"), Some(to.name.clone()), None);
    }

    /// Moves a connection that nothing else could save onto a DNS tunnel. True when one carries it.
    pub(super) async fn move_over_dns(self: &Arc<Self>, reason: &str) -> bool {
        let Some(from) = self.live_profile().await else { return false };
        for to in self.last_ways(&from).await {
            self.push_log("info", "app", format!("No other server answered, so TunRay is trying {} over DNS", to.name));
            if self.connect_wait(to.id.clone(), true).await {
                self.push_log("warning", "app", format!("{} stopped answering {reason}, so TunRay moved to {} over DNS", from.name, to.name));
                self.note_auto(Some(&from), &to.id);
                self.note_recovery_move(&from, &to);
                self.say_on_dns(&to);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_servers_wait_for_the_end() {
        let tls = vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?security=tls&sni=a.example#tls").unwrap();
        let dns = |n: u8| {
            let mut u = url::Url::parse(&format!("trojan://pw@203.0.113.{n}:53?type=kcp&security=tls&sni=t.example#dns{n}")).unwrap();
            u.query_pairs_mut().append_pair("fm", r#"{"udp":[{"type":"xdns","settings":{"domains":[{"names":["t.example"]}]}}]}"#);
            vpn_core::parse::parse_link(u.as_str()).unwrap()
        };
        let (a, b, c) = (dns(2), dns(3), dns(4));
        let real = |r| Results { real: Some(r), ..Default::default() };
        let results = [(a.id.clone(), real(LastResult::Failed { reason: "x".into() })), (c.id.clone(), real(LastResult::Ok { ms: 900 })), (tls.id.clone(), real(LastResult::Ok { ms: 90 }))].into();
        let all = [tls.clone(), a.clone(), b.clone(), c.clone()];
        assert_eq!(over_dns(&all, &results).iter().map(|p| &p.id).collect::<Vec<_>>(), [&c.id, &b.id]);
        let last = HashMap::from([(c.id.clone(), Some(10)), (tls.id.clone(), Some(90))]);
        let order = crate::resilience::failover_candidates(&dns(9), &all, &last, 9);
        assert_eq!(order.iter().map(|p| &p.id).collect::<Vec<_>>(), [&tls.id], "never among the ordinary ones, however fast");
    }
}
