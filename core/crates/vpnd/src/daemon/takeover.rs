// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Another VPN is on when the user turns VPN mode on: it's disconnected first, so TunRay's own takes its place. Never
//! for a connect TunRay makes by itself.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use vpn_core::Profile;
use vpn_svc::proto::{KillOptions, Request, TAKE_OVER_VERSION, TakenOver};

use super::{Daemon, other_vpn_label};

/// How long a click on Connect counts. Choosing the fastest server first can take a while.
const ASKED_FOR: Duration = Duration::from_secs(60);
/// When the other VPN is looked for again. Some connect again by themselves.
const LOOK_AGAIN: Duration = Duration::from_secs(8);

impl Daemon {
    /// The user turned VPN mode on, or picked a server while it was off.
    pub(super) fn may_take_over(&self) {
        *self.takeover.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    pub(super) fn no_take_over(&self) {
        *self.takeover.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Disconnects the other VPN before a start the user asked for. When it can't, the start goes on beside it.
    pub(super) async fn take_over(self: &Arc<Self>, profile: &Profile, kill: Option<KillOptions>) {
        let asked = self.takeover.lock().unwrap_or_else(|e| e.into_inner()).take();
        if !asked.is_some_and(|t| t.elapsed() < ASKED_FOR) || other_vpn_label().await.is_none() {
            return;
        }
        // It answered only through the other VPN, so it needs that one.
        if self.inner.lock().await.results.get(&profile.id).is_some_and(|r| r.via_vpn) {
            return;
        }
        if self.service_version().await.is_none_or(|v| v < TAKE_OVER_VERSION) {
            return;
        }
        let done = match self.svc_call(Request::TakeOver { kill_switch: kill }).await.and_then(|v| Ok(serde_json::from_value::<TakenOver>(v)?)) {
            Ok(d) => d,
            Err(e) => return self.push_log("warning", "app", format!("The other VPN couldn't be turned off: {e:#}")),
        };
        for name in &done.left {
            self.push_log("info", "app", format!("{name} stays on, because TunRay can't turn it off"));
        }
        let Some(name) = done.off.first().cloned() else { return };
        self.other_vpn_notice("info", "other_vpn_off", format!("TunRay turned off {name}"), "Only one VPN can carry all traffic. TunRay doesn't turn it back on when you disconnect.", Some(&name));
        // One that leads only to some networks may be on still.
        let (me, generation, beside) = (self.clone(), self.conn_gen.load(SeqCst), other_vpn_label().await);
        tokio::spawn(async move {
            tokio::time::sleep(LOOK_AGAIN).await;
            let now = other_vpn_label().await;
            if me.conn_gen.load(SeqCst) == generation && now.is_some() && now != beside {
                me.other_vpn_notice("warning", "other_vpn_back", format!("{name} turned itself back on"), "Turn it off in its own app, or it can get in the way of TunRay's VPN mode.", Some(&name));
            }
        });
    }

    pub(super) fn other_vpn_notice(&self, level: &str, kind: &str, title: String, detail: &str, vpn: Option<&str>) {
        self.push_log(level, "app", title.clone());
        let _ = self.events.send(vpn_ipc::Event::Notice {
            level: level.into(),
            title,
            detail: Some(detail.into()),
            kind: Some(kind.into()),
            server: None,
            kept: None,
            diagnosis: None,
            amount: None,
            cause: None,
            other_vpn: vpn.map(str::to_string),
            tried_ways: false,
        });
    }
}
