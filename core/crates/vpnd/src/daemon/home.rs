// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The way back to the group the user connected in, after its servers stopped answering and a recovery had to leave it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use vpn_core::model::Profile;
use vpn_core::tester::{self, Outcome, TestOptions};
use vpn_ipc::ConnPhase;

use super::{Daemon, shaping};
use crate::resilience;

/// A connection that a recovery moved out of its group.
#[derive(Debug, Clone)]
pub(super) struct Away {
    /// The server the user was on.
    home: Profile,
    /// The server the recovery moved to. Any other live server means someone chose again.
    at: String,
    next: Instant,
    wait: Duration,
    /// The last check found the group answering.
    passed: bool,
}

#[derive(Debug, Default)]
pub(super) struct Home {
    away: Option<Away>,
    /// When the group was last left, and how many times in a row soon after coming back.
    left: Option<(Instant, u32)>,
    checking: bool,
}

impl Home {
    /// A recovery moved the connection from one server to another.
    fn moved(&mut self, from: &Profile, to: &Profile, now: Instant) {
        let home = match self.away.take() {
            Some(a) if a.at == from.id => a.home,
            _ => from.clone(),
        };
        // A DNS tunnel is left again even for its own group.
        if home.group == to.group && !vpn_core::dns_route::server::asked(to) {
            return;
        }
        let again = self.left.filter(|(t, _)| now.saturating_duration_since(*t) < resilience::LEFT_LATELY).map_or(0, |(_, n)| n + 1);
        self.left = Some((now, again));
        let wait = resilience::home_wait(again);
        self.away = Some(Away { home, at: to.id.clone(), next: now + wait, wait, passed: false });
    }

    /// The group to check now, if it's time.
    fn due(&self, now: Instant) -> Option<&Away> {
        self.away.as_ref().filter(|a| !self.checking && now >= a.next)
    }

    /// Takes in a check. True when the group answered twice in a row, so it's safe to go back.
    fn checked(&mut self, answered: bool, now: Instant) -> bool {
        let Some(a) = self.away.as_mut() else { return false };
        let ready = answered && a.passed;
        a.passed = answered;
        a.next = now + if answered { resilience::HOME_CONFIRM } else { a.wait };
        if !answered && a.wait < resilience::HOME_MISS_WAIT {
            a.wait = (a.wait * 2).min(resilience::HOME_MISS_WAIT);
        }
        ready
    }

    /// The switch back didn't work.
    fn failed(&mut self, now: Instant) {
        if let Some(a) = self.away.as_mut() {
            a.passed = false;
            a.wait = (a.wait * 2).min(resilience::HOME_WAIT_MAX);
            a.next = now + a.wait;
        }
    }
}

impl Daemon {
    pub(super) fn note_recovery_move(&self, from: &Profile, to: &Profile) {
        if let Ok(mut h) = self.home.lock() {
            h.moved(from, to, Instant::now());
        }
    }

    /// The connection moved on from the server a recovery had moved it to. The group to go back to stays the same.
    pub(super) fn follow_home(&self, from: &Profile, to: &Profile) {
        if let Ok(mut h) = self.home.lock()
            && let Some(a) = h.away.as_mut().filter(|a| a.at == from.id)
        {
            a.at = to.id.clone();
        }
    }

    /// The user picked a server or disconnected, so there's nothing to go back to.
    pub fn forget_home(&self) {
        if let Ok(mut h) = self.home.lock() {
            h.away = None;
            h.left = None;
        }
        self.forget_auto();
    }

    /// Called once a second: checks the group that was left, when it's time.
    pub(super) async fn watch_home(self: &Arc<Self>) {
        let now = Instant::now();
        if self.home.lock().map_or(true, |h| h.due(now).is_none()) {
            return;
        }
        let (live, auto, idle) = {
            let inner = self.inner.lock().await;
            let live = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.clone()));
            let idle = inner.phase == ConnPhase::On && inner.testing.is_none() && !self.speed_current.load(SeqCst) && !self.recovering.load(SeqCst);
            (live, inner.settings.auto_switch, idle)
        };
        if !idle {
            return;
        }
        let away = {
            let Ok(mut h) = self.home.lock() else { return };
            if h.away.as_ref().is_none_or(|a| live.as_ref() != Some(&a.at)) || !auto {
                h.away = None;
                return;
            }
            h.checking = true;
            h.away.clone()
        };
        let me = self.clone();
        tokio::spawn(async move {
            if let Some(a) = away {
                me.check_home(a).await;
            }
            if let Ok(mut h) = me.home.lock() {
                h.checking = false;
            }
        });
    }

    pub(super) async fn check_home(self: &Arc<Self>, away: Away) {
        let best = self.home_answers(&away.home).await;
        let ready = self.home.lock().is_ok_and(|mut h| h.checked(best.is_some(), Instant::now()));
        let Some(best) = best.filter(|_| ready) else { return };
        // Counts as a recovery, so a failed try goes to the log instead of a notice, and nothing else switches meanwhile.
        if self.recovering.swap(true, SeqCst) {
            return;
        }
        let from = self.live_profile().await;
        let still = self.live_profile().await.is_some_and(|p| p.id == away.at) && self.home.lock().is_ok_and(|h| h.away.is_some());
        let back = still && self.connect_wait(best.id.clone(), false).await;
        self.recovering.store(false, SeqCst);
        if back {
            if let Some(from) = &from {
                self.note_auto(Some(from), &best.id);
            }
            if let Ok(mut h) = self.home.lock() {
                h.away = None;
            }
            self.push_log("info", "app", format!("{} answers again, so TunRay went back to its group", best.name));
            self.notice("info", format!("Switched to {}", best.name), Some(format!("{} answers again", best.name)));
        } else if still {
            self.push_log("info", "app", format!("Going back to {} didn't work yet", best.name));
            if let Ok(mut h) = self.home.lock() {
                h.failed(Instant::now());
            }
        }
    }

    /// The check without its wait, for tests.
    #[cfg(test)]
    pub(super) async fn look_home_now(self: &Arc<Self>) {
        let away = self.home.lock().unwrap().away.clone();
        if let Some(a) = away {
            self.check_home(a).await;
        }
    }

    /// The server to go back to: the one the user was on if it answers, else the fastest of its group's best.
    async fn home_answers(&self, home: &Profile) -> Option<Profile> {
        let (group, opts, judge) = {
            let inner = self.inner.lock().await;
            let home = inner.profiles.iter().find(|p| p.id == home.id).unwrap_or(home);
            let mut group = vec![home.clone()];
            let live = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|v| &v.0));
            let judge = self.judge(&inner, live);
            let allowed = self.allowed(&inner, &judge, &home.id).0;
            let others = resilience::failover_candidates(home, &allowed, &super::last_tests(&inner.results), usize::MAX);
            group.extend(others.into_iter().filter(|p| p.group == home.group).take(7));
            group.retain(|p| inner.profiles.iter().any(|x| x.id == p.id));
            let vpn = inner.vpn.is_some();
            let opts = TestOptions {
                concurrency: group.len().max(1),
                timeout: resilience::TRY_TIMEOUT,
                probe_url: inner.settings.probe_url.clone(),
                interface: None,
                hold: None,
                shaping: shaping(&inner.settings),
                lookups: vpn,
                flow: None,
                country: self.country_url(&inner),
                eager: false,
                shared: None,
                heard: None,
            };
            (group.iter().map(|p| inner.ready(&self.pinned(p))).collect::<Vec<_>>(), opts, judge)
        };
        if group.is_empty() {
            return None;
        }
        // Past the connection that's on, as it would be reached after a switch.
        let interface = if opts.lookups { self.outside_adapter().await } else { None };
        let (_, bin) = self.cores.active_binary().ok()?;
        let opts = TestOptions { interface, ..opts };
        let results = tester::real_delay_all(&bin, &group, &opts, &CancellationToken::new(), |_| {}).await.ok()?;
        let fits = |r: &tester::TestResult| group.iter().any(|p| p.id == r.id && (p.id == home.id || judge.passes(p, r.country.as_deref())));
        let ms: HashMap<&str, u32> = results.iter().filter(|r| fits(r)).filter_map(|r| if let Outcome::Ok { ms } = r.outcome { Some((r.id.as_str(), ms)) } else { None }).collect();
        let best = if ms.contains_key(home.id.as_str()) { home.id.as_str() } else { ms.iter().min_by_key(|(_, ms)| **ms).map(|(id, _)| *id)? };
        group.iter().find(|p| p.id == best).cloned()
    }

    /// The real network adapter, for reaching servers past VPN mode.
    pub(super) async fn outside_adapter(&self) -> Option<String> {
        tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(id: &str, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("socks://127.0.0.1:1080#{id}")).unwrap();
        (p.id, p.group) = (id.into(), group.into());
        p
    }

    #[test]
    fn it_goes_back_only_after_two_passes_in_a_row() {
        let (a, b, w, x) = (server("a", "g"), server("b", "g"), server("w", "warp"), server("x", "warp"));
        let t = Instant::now();
        let mut h = Home::default();
        h.moved(&a, &b, t);
        assert!(h.away.is_none(), "still in the group");
        h.moved(&b, &w, t);
        assert_eq!(h.away.as_ref().map(|a| a.home.id.as_str()), Some("b"));
        h.moved(&w, &x, t);
        assert_eq!(h.away.as_ref().map(|a| (a.home.id.as_str(), a.at.as_str())), Some(("b", "x")), "another stand-in doesn't change where home is");
        assert!(h.due(t).is_none());
        let t = t + resilience::HOME_WAIT_MAX;
        assert!(h.due(t).is_some());
        assert!(!h.checked(true, t) && !h.checked(false, t) && !h.checked(true, t), "a miss starts over");
        assert!(h.checked(true, t));
        h.moved(&x, &a, t);
        assert!(h.away.is_none(), "back home");
    }

    #[test]
    fn a_group_that_keeps_dropping_is_left_alone_longer() {
        let (a, w) = (server("a", "g"), server("w", "warp"));
        let t = Instant::now();
        let mut h = Home::default();
        h.moved(&a, &w, t);
        let first = h.away.take().unwrap().wait;
        h.moved(&a, &w, t);
        assert_eq!(h.away.take().unwrap().wait, first * 2);
        h.moved(&a, &w, t + resilience::LEFT_LATELY);
        assert_eq!(h.away.take().unwrap().wait, first, "it held for a while");
    }
}
