// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! How long TunRay goes on connecting again by itself. After that it stops, and a kill switch that blocks stays on.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::{ConnPhase, Daemon, Inner, VpnRetry, kill_options};
use crate::resilience::{slept, wall_clock};

/// None never gives up. The Android app starts the tries there and counts its own limit. Time asleep or without a
/// network isn't counted.
const GIVE_UP_AFTER: Option<Duration> = if cfg!(target_os = "android") { None } else { Some(Duration::from_secs(30 * 60)) };
/// A connection that lasted this long was fine, so what comes after it is a new outage.
pub(super) const LASTED: Duration = Duration::from_secs(5 * 60);
/// How often in a row a session that something else stopped, block and all, starts again without a wait.
const AT_ONCE: u32 = 3;

#[derive(Default)]
pub(super) struct Patience {
    /// The time spent on tries since the last good connection, over all the drops in between.
    spent: Duration,
    /// When that was last counted.
    seen: Duration,
    /// How often something else stopped the session in a row, and when last.
    stopped: Option<(u32, Duration)>,
    #[cfg(test)]
    pub(super) limit: Option<Duration>,
    #[cfg(test)]
    pub(super) lasted: Option<Duration>,
}

impl Patience {
    pub(super) fn spent(&self) -> Duration {
        self.spent
    }

    /// Goes on from the time an engine that crashed had spent.
    pub(super) fn carry_on(&mut self, spent: Duration) {
        self.spent = spent;
        self.seen = wall_clock();
    }

    fn limit(&self) -> Option<Duration> {
        #[cfg(test)]
        if self.limit.is_some() {
            return self.limit;
        }
        GIVE_UP_AFTER
    }

    fn lasted(&self) -> Duration {
        #[cfg(test)]
        if let Some(l) = self.lasted {
            return l;
        }
        LASTED
    }

    /// A connection that lasted makes this a new outage.
    fn look(&mut self) {
        let now = wall_clock();
        if now.saturating_sub(self.seen) >= self.lasted() {
            self.spent = Duration::ZERO;
        }
        self.seen = now;
    }
}

impl Daemon {
    pub(super) fn patience(&self) -> std::sync::MutexGuard<'_, Patience> {
        self.patience.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The user did something, the network changed or the PC woke up, so the tries get their full time again.
    pub(super) fn renew_patience(&self) {
        let mut p = self.patience();
        p.spent = Duration::ZERO;
        p.stopped = None;
    }

    /// Runs beside the tries and cancels `out` once their time is up.
    pub(super) async fn count_tries(self: &Arc<Self>, out: &CancellationToken) {
        if self.patience().limit().is_none() {
            return std::future::pending().await;
        }
        self.patience().look();
        let mut noted = tokio::time::Instant::now();
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if noted.elapsed() >= Duration::from_secs(60) {
                noted = tokio::time::Instant::now();
                self.note_spent();
            }
            let offline = self.line_is_down();
            let mut p = self.patience();
            let now = wall_clock();
            let gap = now.saturating_sub(p.seen);
            p.seen = now;
            if !offline && !slept(gap) {
                p.spent += gap;
            }
            if p.limit().is_some_and(|l| p.spent >= l) {
                out.cancel();
                break;
            }
        }
        std::future::pending().await
    }

    /// VPN mode is on, but no server answers, so apps have no internet. That can't go on for ever either.
    pub(super) async fn server_is_silent(self: &Arc<Self>) {
        // The Android app counts this itself.
        if cfg!(target_os = "android") || self.inner.lock().await.vpn.is_none() {
            return;
        }
        let end = {
            let mut silent = self.silent.lock().unwrap_or_else(|e| e.into_inner());
            if silent.is_some() {
                return;
            }
            silent.insert(CancellationToken::new()).clone()
        };
        let me = self.clone();
        tokio::spawn(async move {
            let out = CancellationToken::new();
            tokio::select! {
                () = end.cancelled() => return,
                () = me.count_tries(&out) => {}
                () = out.cancelled() => {}
            }
            me.give_up_on_silence(&end).await;
        });
    }

    pub(super) fn server_answers(&self) {
        if let Some(end) = self.silent.lock().unwrap_or_else(|e| e.into_inner()).take() {
            end.cancel();
        }
    }

    async fn give_up_on_silence(self: &Arc<Self>, end: &CancellationToken) {
        let asked = self.stops();
        let answers = matches!(self.probe_once().await, Some(Some(_)));
        if end.is_cancelled() {
            return;
        }
        // The next miss counts on from here.
        self.server_answers();
        let settings = {
            let inner = self.inner.lock().await;
            if answers || inner.vpn.is_none() || self.stops() != asked {
                return;
            }
            inner.settings.clone()
        };
        // An older service would lift the block with the session, so VPN mode stays on there.
        if settings.kill_switch && self.service_version().await.is_none_or(|v| v < vpn_svc::proto::HOLD_BLOCK_VERSION) {
            return;
        }
        // Ends what still tries to recover, as a disconnect does.
        if self.stops.compare_exchange(asked, asked + 1, SeqCst, SeqCst).is_err() {
            return;
        }
        self.push_log("warning", "app", "No server answered for too long, so TunRay turns VPN mode off".into());
        let after = self.end_connection(true).await;
        if settings.kill_switch && !self.blocked.load(SeqCst) {
            self.block_now(asked + 1).await;
        }
        self.give_up(after).await;
    }

    /// The session ended and took the kill switch's block with it, so traffic goes out directly until the next start.
    /// Whether to start at once. Something that stops it again and again would otherwise loop without a pause.
    pub(super) fn starts_at_once(&self) -> bool {
        let mut p = self.patience();
        p.look();
        let now = p.seen;
        let times = p.stopped.filter(|(_, at)| now.saturating_sub(*at) < p.lasted()).map_or(1, |(n, _)| n + 1);
        p.stopped = Some((times, now));
        times <= AT_ONCE
    }

    /// Has the service block traffic while TunRay waits to start VPN mode again.
    pub(super) async fn hold_block(self: &Arc<Self>, this: &VpnRetry) {
        let asked = self.stops();
        if self.may_retry(this).await.is_some() {
            self.block_now(asked).await;
        }
    }

    /// Has the service block traffic with no session running, unless the user disconnected since `asked`. An older
    /// service can't, and traffic then goes out directly.
    pub(super) async fn block_now(self: &Arc<Self>, asked: u64) {
        let Some(version) = self.service_version().await.filter(|v| *v >= vpn_svc::proto::HOLD_BLOCK_VERSION) else { return };
        let settings = self.inner.lock().await.settings.clone();
        let Ok(Some(kill)) = kill_options(&settings, version) else { return };
        if self.stops() != asked {
            return;
        }
        match self.svc_call(vpn_svc::proto::Request::SetKillSwitch { kill_switch: Some(kill) }).await {
            Ok(st) => {
                self.set_blocked(st.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false));
            }
            Err(e) => {
                self.push_log("warning", "app", format!("Traffic goes out directly until VPN mode is back, because the kill switch couldn't block it: {e:#}"));
                return;
            }
        }
        // A Disconnect or a switch turned off meanwhile may have come before the block, which would then stay.
        let undone = {
            let inner = self.inner.lock().await;
            inner.phase == ConnPhase::Off && (self.stops() != asked || !inner.settings.vpn_mode || !inner.settings.kill_switch)
        };
        if undone {
            let _ = self.svc_stop().await;
        }
        self.broadcast_state().await;
    }

    /// TunRay stopped trying, and nothing connected or disconnected since.
    pub(super) fn gave_up(&self, inner: &Inner) -> bool {
        inner.phase == ConnPhase::Off && self.gave_up_at.load(SeqCst) == self.conn_gen.load(SeqCst) + 1
    }

    /// Marks the end of the tries that belong to connect generation `after`. The block is left as it is.
    pub(super) async fn give_up(self: &Arc<Self>, after: u64) {
        let blocked = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::Off || inner.queued.is_some() || self.conn_gen.load(SeqCst) != after {
                return;
            }
            self.gave_up_at.store(after + 1, SeqCst);
            self.note_over();
            self.blocked.load(SeqCst)
        };
        if !blocked {
            self.keep_vpn.store(false, SeqCst);
        }
        self.broadcast_state().await;
        let (kind, detail) = if blocked {
            ("gave_up_blocked", "The internet stays blocked until you connect, disconnect or turn off the kill switch.")
        } else {
            ("gave_up", "Traffic goes out directly, without the VPN. Connect to try again.")
        };
        self.notice_full("error", "TunRay stopped trying to reconnect", Some(detail.into()), Some(kind), None, None);
    }
}
