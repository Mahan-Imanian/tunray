// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! After an engine crash the next engine brings VPN mode back. A file says that it was on, and a disconnect, leaving VPN
//! mode or a normal quit empties it. An engine that keeps crashing stops coming back by itself.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::patience::LASTED;
use super::{ConnPhase, Daemon, kill_options, now_ms};

const FILE: &str = "vpn-on.json";
/// Crashes this long ago no longer count.
const CRASHES_WITHIN: Duration = Duration::from_secs(10 * 60);
/// How many of them in that time VPN mode comes back from.
const CRASHES_MAX: usize = 3;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct WasOn {
    /// The server VPN mode ran through. None while nothing has to come back.
    server: Option<String>,
    /// The sign-in it ran in. After a restart of the computer the user's own settings decide.
    login: Option<String>,
    /// When the engine crashed lately, in Unix milliseconds.
    crashes: Vec<u64>,
    /// Seconds already spent on tries to reconnect, and when that was noted.
    spent: u64,
    at: u64,
}

/// What an engine finds when it starts.
#[derive(Debug, Default)]
pub(super) struct Crash {
    server: Option<String>,
    /// It crashed too often in a short time.
    again: bool,
}

impl Daemon {
    fn was_on(&self) -> std::sync::MutexGuard<'_, WasOn> {
        self.was_on.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// None, when there's nothing to remember.
    fn was_on_bytes(&self) -> Vec<u8> {
        let spent = self.patience().spent().as_secs();
        let mut w = self.was_on();
        (w.spent, w.at) = (spent, now_ms());
        w.login = vpn_core::login::current();
        let keep = (w.server.is_some() || !w.crashes.is_empty()).then_some(&*w);
        serde_json::to_vec(&keep).unwrap_or_default()
    }

    fn save_was_on(self: &Arc<Self>) {
        if cfg!(target_os = "android") {
            return;
        }
        let (ticket, bytes, me) = (self.store.ticket(), self.was_on_bytes(), self.clone());
        let save = tokio::task::spawn_blocking(move || {
            if let Err(e) = me.store.save_as(FILE, &bytes, ticket) {
                tracing::warn!("couldn't note whether VPN mode is on: {e:?}");
            }
        });
        let mut queued = self.queued_saves.lock().unwrap_or_else(|e| e.into_inner());
        queued.retain(|s| !s.is_finished());
        queued.push(save);
    }

    /// VPN mode runs through this server now.
    pub(super) fn note_on(self: &Arc<Self>, id: &str) {
        if self.was_on().server.replace(id.into()).as_deref() != Some(id) {
            self.save_was_on();
        }
    }

    /// The tries go on, and a new engine has only the rest of their time.
    pub(super) fn note_spent(self: &Arc<Self>) {
        if self.was_on().server.is_some() {
            self.save_was_on();
        }
    }

    /// Nothing brings VPN mode back any more. Crashes still count, or the next engine would start over.
    pub(super) fn note_over(self: &Arc<Self>) {
        if self.was_on().server.take().is_some() {
            self.save_was_on();
        }
    }

    /// The user ended the connection or VPN mode.
    pub(super) fn note_off(self: &Arc<Self>) {
        if std::mem::take(&mut *self.was_on()) != WasOn::default() {
            self.save_was_on();
        }
    }

    /// The engine ends normally. Saved at once, since nothing waits for it afterwards.
    pub(super) fn forget_on(&self) {
        if std::mem::take(&mut *self.was_on()) != WasOn::default() {
            let _ = self.store.save(FILE, b"null");
        }
    }

    /// Whether the engine before this one crashed with VPN mode on. Called once, before anything connects.
    fn look_for_crash(&self) -> Crash {
        let found = self.store.load::<Option<WasOn>>(FILE, &mut Vec::new()).flatten();
        let old = found.is_some();
        let Some(mut w) = found.filter(|w| w.login.is_some() && w.login == vpn_core::login::current()) else {
            if old {
                let _ = self.store.save(FILE, b"null");
            }
            return Crash::default();
        };
        let now = now_ms();
        w.crashes.retain(|at| now.saturating_sub(*at) < CRASHES_WITHIN.as_millis() as u64);
        w.crashes.push(now);
        let crash = Crash { server: w.server.clone(), again: w.crashes.len() > CRASHES_MAX };
        if now.saturating_sub(w.at) < LASTED.as_millis() as u64 {
            self.patience().carry_on(Duration::from_secs(w.spent));
        }
        *self.was_on() = w;
        // On disk before anything else, in case this engine crashes on what follows.
        let _ = self.store.save(FILE, &self.was_on_bytes());
        crash
    }

    /// Takes up what an engine that crashed left, or connects as the settings say.
    pub(super) async fn start_up(self: &Arc<Self>) {
        let crash = self.look_for_crash();
        let left = self.check_service().await;
        if crash.again {
            return self.stay_off(left.is_some()).await;
        }
        let known = {
            let inner = self.inner.lock().await;
            let has = |id: &String| inner.profiles.iter().any(|p| p.id == *id);
            let last = || inner.settings.last_server.clone().filter(has);
            crash.server.filter(|_| inner.settings.vpn_mode && inner.phase == ConnPhase::Off).and_then(|id| Some(id).filter(has).or_else(last))
        };
        // Set first, so a start that fails is tried again like any drop.
        self.keep_vpn.store(known.is_some(), SeqCst);
        if left.is_none()
            && let Some(id) = known
        {
            self.push_log("warning", "app", "The engine stopped unexpectedly while VPN mode was on, so TunRay connects again".into());
            let blocked = self.blocked.load(SeqCst);
            if !blocked && self.inner.lock().await.settings.kill_switch {
                // The start puts the block back first, so it doesn't wait.
                let _ = self.connect(id, false).await;
            } else {
                self.retry_vpn(blocked, id);
            }
            return;
        }
        if left.is_none() && self.blocked.load(SeqCst) {
            // Nothing brings VPN mode back by itself then, and the window has to say so.
            self.gave_up_at.store(self.conn_gen.load(SeqCst) + 1, SeqCst);
            self.broadcast_state().await;
        }
        self.connect_on_launch(left).await;
    }

    /// The engine keeps crashing, so it leaves VPN mode off until the user connects. A session still running ends, and
    /// with the kill switch on its block stays, or comes back if the service has dropped it meanwhile.
    async fn stay_off(self: &Arc<Self>, running: bool) {
        let (after, asked) = (self.conn_gen.load(SeqCst), self.stops());
        self.push_log("error", "app", "The engine stopped unexpectedly several times in a short time, so TunRay doesn't connect again by itself".into());
        if running && let Err(e) = self.end_left_session().await {
            self.push_log("error", "app", format!("Couldn't turn off VPN mode in the service: {e:#}"));
        }
        let kill = self.inner.lock().await.settings.kill_switch;
        if kill && !self.blocked.load(SeqCst) {
            self.block_now(asked).await;
        }
        self.give_up(after).await;
    }

    pub(super) async fn end_left_session(self: &Arc<Self>) -> anyhow::Result<()> {
        let version = self.service_version().await.unwrap_or(0);
        let settings = self.inner.lock().await.settings.clone();
        if version < vpn_svc::proto::HOLD_BLOCK_VERSION || !matches!(kill_options(&settings, version), Ok(Some(_))) {
            return self.svc_stop().await;
        }
        let st = self.svc_call(vpn_svc::proto::Request::Hold).await?;
        self.set_blocked(st.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false));
        Ok(())
    }
}
