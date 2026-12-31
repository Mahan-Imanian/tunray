// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What follows when Xray keeps stopping in App ports or Whole PC: with automatic switching on, TunRay connects again.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

use tokio_util::sync::CancellationToken;
use vpn_core::Profile;
use vpn_core::xray::process::LiveHandle;

use super::patience::LASTED;
use super::{ConnPhase, Daemon, Inner, blocked_retry_wait, last_tests, now_ms, udp};

#[derive(Default)]
pub(super) struct Crashes {
    /// Ends the tries that run now.
    trying: Option<CancellationToken>,
    /// The next wait. It isn't reset by a connect, or a core that stops right after each one would loop.
    round: u32,
}

impl Daemon {
    fn crashes(&self) -> std::sync::MutexGuard<'_, Crashes> {
        self.crashes.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn retrying_after_crashes(&self) -> bool {
        self.crashes().trying.is_some()
    }

    /// The user disconnected or picked a server.
    pub(super) fn end_crash_tries(&self) {
        let mut c = self.crashes();
        if let Some(t) = c.trying.take() {
            t.cancel();
        }
        c.round = 0;
    }

    /// Xray stopped too often in a row, so the connection through `core` ends.
    pub(super) async fn core_gave_up(self: &Arc<Self>, core: &LiveHandle, reason: String) {
        let (id, retry) = {
            let mut inner = self.inner.lock().await;
            let Some(s) = inner.session.take_if(|s| s.handle().same(core)) else { return };
            let id = s.profile.id.clone();
            tokio::spawn(s.stop());
            inner.phase = ConnPhase::Off;
            let lasted = inner.since.take().map_or(0, |t| now_ms().saturating_sub(t));
            // The Android app connects again by itself, and gives up after a few tries.
            let retry = (inner.settings.auto_switch && !cfg!(target_os = "android")).then(|| {
                let mut c = self.crashes();
                if lasted >= LASTED.as_millis() as u64 {
                    c.round = 0;
                }
                let end = CancellationToken::new();
                if let Some(old) = c.trying.replace(end.clone()) {
                    old.cancel();
                }
                end
            });
            (id, retry)
        };
        let _ = self.sysproxy.restore();
        self.broadcast_state().await;
        let kind = retry.is_some().then_some("engine_retrying");
        self.notice_full("error", "Disconnected: the engine kept stopping", Some(reason), kind, None, Some("core_crashed"));
        if let Some(end) = retry {
            let me = self.clone();
            tokio::spawn(async move {
                let out = CancellationToken::new();
                let gave_up = tokio::select! {
                    g = me.connect_after_crashes(id, &end, &out) => g,
                    () = me.count_tries(&out) => None,
                };
                if !end.is_cancelled() {
                    me.crashes().trying = None;
                }
                match gave_up {
                    Some(after) => me.give_up(after).await,
                    None => me.broadcast_state().await,
                }
            });
        }
    }

    /// Whether nothing else took over: another connect, VPN mode, or the end of automatic switching.
    fn may_try_again(&self, inner: &Inner, end: &CancellationToken) -> bool {
        !end.is_cancelled() && inner.phase == ConnPhase::Off && inner.queued.is_none() && inner.settings.auto_switch && inner.vpn.is_none() && self.vpn_retry().is_none()
    }

    /// Tries the server that was on, then its group and another group's best, waiting longer before each round.
    /// Once `out` ends the tries, it gives the connect generation they belong to.
    async fn connect_after_crashes(self: &Arc<Self>, id: String, end: &CancellationToken, out: &CancellationToken) -> Option<u64> {
        let mut tried = Default::default();
        loop {
            let round = {
                let mut c = self.crashes();
                if end.is_cancelled() {
                    return None;
                }
                let now = c.round;
                c.round = now.saturating_add(1);
                now
            };
            tokio::select! {
                biased;
                () = end.cancelled() => return None,
                () = out.cancelled() => {
                    let inner = self.inner.lock().await;
                    return self.may_try_again(&inner, end).then(|| self.conn_gen.load(SeqCst));
                }
                () = tokio::time::sleep(blocked_retry_wait(round)) => {}
            }
            let (order, names) = {
                let inner = self.inner.lock().await;
                if !self.may_try_again(&inner, end) {
                    return None;
                }
                let was = inner.profiles.iter().find(|p| p.id == id)?;
                let judge = self.judge(&inner, Some(was));
                let allowed: Vec<Profile> = inner.profiles.iter().filter(|p| p.id != id && judge.untested(p)).cloned().collect();
                let names: HashMap<String, Profile> = inner.profiles.iter().map(|p| (p.id.clone(), p.clone())).collect();
                let needs = |p: &Profile| udp::needs_udp(&inner.with_entry(p));
                let udp = crate::resilience::Udp { needs: &needs, gone: inner.udp_gone() };
                (crate::resilience::fallback_order(was, &allowed, &last_tests(&inner.results), &mut tried, &udp, 4), names)
            };
            // An Xray that can't run answers for no server, so nothing is started then.
            let order = self.answering(order, &names).await;
            // Counts as a recovery, so each failed try goes to the log instead of a notice.
            if self.rescuing.load(SeqCst) || self.recovering.swap(true, SeqCst) {
                continue;
            }
            let mut back = None;
            for candidate in order {
                if out.is_cancelled() {
                    break;
                }
                let after = {
                    let inner = self.inner.lock().await;
                    if !self.may_try_again(&inner, end) {
                        break;
                    }
                    self.conn_gen.load(SeqCst)
                };
                if self.connect_wait_after(candidate.clone(), true, Some(after)).await {
                    back = Some(candidate);
                    break;
                }
            }
            self.recovering.store(false, SeqCst);
            let name = |i: &str| names.get(i).map(|p| p.name.clone()).unwrap_or_else(|| "the server".into());
            match back {
                Some(c) if c == id => {
                    self.notice("info", "Reconnected", Some(format!("{} answers again", name(&c))));
                    return None;
                }
                Some(c) => {
                    if let (Some(from), Some(to)) = (names.get(&id), names.get(&c)) {
                        self.note_auto(Some(from), &to.id);
                        self.note_recovery_move(from, to);
                    }
                    self.notice("warning", format!("Switched to {}", name(&c)), Some(format!("{} didn't start again", name(&id))));
                    return None;
                }
                None => self.push_log("warning", "app", format!("TunRay couldn't connect again after the engine stopped (wait {}), and tries again", round + 1)),
            }
        }
    }
}
