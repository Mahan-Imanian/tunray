// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The WARP scout: keeps the user's WARP servers set to what works on the network this PC is on. It remembers what
//! worked on each network, puts it back when the PC joins that network again, and looks for a new way in on its own
//! when WARP stops working, never while a connect or a test runs.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use anyhow::Context;
use vpn_core::model::Profile;
use vpn_core::warp::{self, Options};
use vpn_core::xray::config::Tuning;
use vpn_ipc::{ConnPhase, ScoutView, WarpFound};

use super::{Daemon, Inner, now_ms};
use crate::scout::{self, Idle, Winner};

/// Recovery waits for a scan started because nothing answered at most this long.
const RESCUE_MAX: Duration = Duration::from_secs(90);

/// The WARP servers the scout looks after: those in the WARP group. Their keys are what it scans with.
fn has_warp(inner: &Inner) -> bool {
    inner.profiles.iter().any(|p| p.group == warp::GROUP && Options::of(p).is_some())
}

/// Servers a connect is using or about to use, which stay as they are.
fn in_use(inner: &Inner) -> Vec<String> {
    let live = inner.session.as_ref().map(|s| s.profile.id.clone()).or(inner.vpn.as_ref().map(|(p, _)| p.id.clone()));
    live.into_iter().chain(inner.target.clone()).chain(inner.queued.clone()).collect()
}

impl Daemon {
    pub(super) fn scout_view(&self) -> Option<ScoutView> {
        let key = self.net_key.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        let m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
        let net = m.networks.get(&key);
        let best = net.and_then(|n| n.winners.iter().find(|w| w.ok > w.fail));
        Some(ScoutView {
            checked_at: net.and_then(|n| n.checked_at),
            lane: best.map(|w| w.lane.clone()),
            address: best.map(|w| w.address.clone()).unwrap_or_default(),
            port: best.map_or(0, |w| w.port),
        })
    }

    fn scout_save(&self, m: &scout::Memory) {
        let Ok(bytes) = serde_json::to_vec(m) else { return };
        if let Err(e) = self.store.save(scout::FILE, &bytes) {
            tracing::warn!("{} not saved: {e:?}", scout::FILE);
        }
    }

    /// Changes the memory and saves it. Nothing happens off a known network.
    fn scout_note(&self, change: impl FnOnce(&mut scout::Memory, &str, u64)) {
        let Some(key) = self.net_key.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
        let mut m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut m, &key, now_ms());
        self.scout_save(&m);
    }

    /// The ways in that worked on this network before, best first.
    pub(super) fn scout_known(&self) -> Vec<Options> {
        let key = self.net_key.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
        key.and_then(|k| m.networks.get(&k)).map(|n| n.winners.iter().map(Winner::options).collect()).unwrap_or_default()
    }

    /// A scan on this network ended with these servers, best first. None when nothing worked.
    pub(super) fn scout_found(&self, servers: Vec<Profile>) {
        self.scout_note(|m, key, now| m.found(key, servers.iter().filter_map(Winner::of).collect(), now));
    }

    /// The user set these WARP servers up here, so they win over what the scout remembers.
    pub(super) fn scout_chosen(&self, servers: &[Profile]) {
        self.scout_note(|m, key, now| m.chosen(key, servers.iter().filter_map(Winner::of).collect(), now));
    }

    /// The scout may register this many new WARP devices now. Counted when it says yes.
    pub(super) fn scout_may_register(&self, devices: usize) -> bool {
        let mut m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ms();
        if !m.may_register(now, devices) {
            self.push_log("info", "app", "TunRay won't get new WARP keys on its own again today".into());
            return false;
        }
        m.registering(now, devices);
        self.scout_save(&m);
        true
    }

    /// Nothing else runs that a scan or a check would get in the way of.
    async fn scout_quiet(&self) -> bool {
        let inner = self.inner.lock().await;
        inner.phase != ConnPhase::Connecting
            && inner.queued.is_none()
            && inner.testing.is_none()
            && inner.updating.is_empty()
            && !self.warp_scan_running()
            && !self.recovering.load(SeqCst)
            && !self.speed_current.load(SeqCst)
            && !self.scout_checking.load(SeqCst)
    }

    /// Starts a scan of its own on this network. Gives the task when one started.
    async fn scout_scan(self: &Arc<Self>, repair: Option<String>) -> Option<tokio::task::JoinHandle<Vec<WarpFound>>> {
        self.scout_note(|m, key, now| m.scan_started(key, now));
        match self.start_warp_scan(repair, true).await {
            Ok(task) => task,
            Err(e) => {
                tracing::info!("the WARP scout didn't start a scan: {e:#}");
                None
            }
        }
    }

    /// The PC is on another network now, or on none. Puts back what worked there before. False when it has to wait.
    pub(super) async fn scout_network(self: &Arc<Self>, key: Option<String>) -> bool {
        // Results still coming in were measured on the network the PC left. The next tick tries again.
        if self.inner.lock().await.testing.is_some() {
            return false;
        }
        {
            let mut k = self.net_key.lock().unwrap_or_else(|e| e.into_inner());
            if *k == key {
                return true;
            }
            *k = key.clone();
        }
        if let Some(key) = &key {
            self.results_for_network(key).await;
        }
        if let Some(key) = key
            && self.inner.lock().await.settings.warp_scout
        {
            self.scout_apply(&key).await;
        }
        self.broadcast_state().await;
        true
    }

    /// Sets the WARP server of each kind to the way in that worked best on this network. Servers in use stay.
    async fn scout_apply(self: &Arc<Self>, key: &str) {
        let ways: Vec<Winner> = {
            let m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
            [true, false].into_iter().filter_map(|wireguard| m.best(key, wireguard).cloned()).collect()
        };
        for way in ways {
            let target = {
                let inner = self.inner.lock().await;
                let busy = in_use(&inner);
                let busy: Vec<&str> = busy.iter().map(String::as_str).collect();
                super::warp_setup::to_replace(&inner.profiles, way.wireguard(), None, &busy).filter(|p| Winner::of(p).is_none_or(|now| !now.same(&way))).map(|p| (p.id.clone(), p.name.clone()))
            };
            let Some((id, name)) = target else { continue };
            match self.put_in_place(&id, |old| warp::retuned(old, &way.options()).context("That isn't a WARP server")).await {
                Ok(_) => self.push_log("info", "app", format!("{name} is set to the WARP connection that worked on this network before")),
                Err(e) => tracing::info!("the WARP scout left {name} as it is: {e:#}"),
            }
        }
    }

    /// Finds out which network this PC is on and swaps in what belongs to it.
    async fn learn_network(self: &Arc<Self>) -> Option<String> {
        let _one = self.learning.lock().await;
        let moves = self.net_moves.load(SeqCst);
        let salt = self.net_salt.clone();
        let (id, resolvers) = tokio::task::spawn_blocking(move || (vpn_core::netenv::network_id(salt.as_bytes()), vpn_core::netenv::network_resolvers())).await.unwrap_or_default();
        self.inner.lock().await.resolvers = resolvers;
        let key = id.and_then(|id| {
            let mut m = self.scout.lock().unwrap_or_else(|e| e.into_inner());
            let (key, changed) = m.key_for(&id);
            if changed {
                self.scout_save(&m);
                drop(m);
                if let (Some(old), Some(new)) = (&id.network, &id.router) {
                    let mut nr = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
                    if nr.rename(old, new) {
                        self.save_net_results(&nr);
                    }
                }
            }
            key
        });
        if self.scout_network(key.clone()).await && key.is_some() {
            self.net_known.store(moves, SeqCst);
        }
        key
    }

    /// Before a test, so its results go to the network this PC is on now. The scout looks only a while after a change.
    pub(super) async fn settle_network(self: &Arc<Self>) {
        if self.net_known.load(SeqCst) != self.net_moves.load(SeqCst) {
            // A task of its own, so a slow one still finishes what it began.
            let me = self.clone();
            let _ = tokio::time::timeout(Duration::from_secs(3), tokio::spawn(async move { me.learn_network().await })).await;
        }
    }

    /// Once a minute: the network key, then, while disconnected and nothing else runs, a scan of a new network or a check
    /// of a known one.
    pub(super) async fn scout_tick(self: &Arc<Self>) {
        let Some(key) = self.learn_network().await else { return };
        let (on, warp) = {
            let inner = self.inner.lock().await;
            (inner.settings.warp_scout, has_warp(&inner))
        };
        if !on {
            return;
        }
        // Only while disconnected: a connection that works needs no scan, and one that fails starts its own.
        let quiet = self.scout_quiet().await && self.is_idle().await;
        let step = scout::when_idle(&self.scout.lock().unwrap_or_else(|e| e.into_inner()), &key, now_ms(), quiet, warp);
        // Data that costs by the amount isn't spent on looks nobody asked for. Failures still start their own.
        if step != Idle::Rest && tokio::task::spawn_blocking(vpn_core::netenv::metered).await.unwrap_or(true) {
            return;
        }
        match step {
            Idle::Rest => {}
            Idle::Scan => {
                self.scout_scan(None).await;
            }
            Idle::Check => {
                let me = self.clone();
                tokio::spawn(async move { me.scout_check(key).await });
            }
        }
    }

    /// Connects once with the WARP server that worked here, and scans only if that fails.
    async fn scout_check(self: &Arc<Self>, key: String) {
        if self.scout_checking.swap(true, SeqCst) {
            return;
        }
        let server = {
            let inner = self.inner.lock().await;
            let best = self.scout.lock().unwrap_or_else(|e| e.into_inner()).networks.get(&key).and_then(|n| n.winners.first()).map(Winner::wireguard);
            let warp = |p: &&Profile| p.group == warp::GROUP && Options::of(p).is_some_and(|o| best.is_none_or(|w| o.wireguard == w));
            inner.profiles.iter().find(warp).cloned().map(|p| (p, inner.settings.probe_url.clone()))
        };
        let asked = self.conn_gen.load(SeqCst);
        let result = match (server, self.cores.active_binary()) {
            (Some((p, probe)), Ok((_, bin))) => {
                let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
                let r = vpn_core::connect::prove(&bin, &p, &probe, &Tuning { interface, ..Default::default() }).await;
                Some((p, r))
            }
            _ => None,
        };
        self.scout_checking.store(false, SeqCst);
        let Some((p, r)) = result else { return };
        // A connect, a test or another network meanwhile changes what the check went through, so it says nothing.
        let same_net = self.net_key.lock().unwrap_or_else(|e| e.into_inner()).as_deref() == Some(key.as_str());
        if self.conn_gen.load(SeqCst) != asked || !same_net || !self.is_idle().await {
            tracing::info!("the WARP scout's check of {} was interrupted, so it counts for nothing", p.name);
            return;
        }
        if let Some(way) = Winner::of(&p) {
            self.scout_note(|m, key, now| m.checked(key, &way, r.is_ok(), now));
        }
        match r {
            Ok(ms) => self.push_log("info", "app", format!("{} still works on this network: {ms} ms", p.name)),
            Err(e) => {
                self.push_log("info", "app", format!("{} stopped working on this network, so TunRay is looking for another way: {e:#}", p.name));
                let (on, warp) = {
                    let inner = self.inner.lock().await;
                    (inner.settings.warp_scout, has_warp(&inner))
                };
                let may = scout::scan_after_failure(&self.scout.lock().unwrap_or_else(|e| e.into_inner()), &key, now_ms(), on, warp);
                if may && self.scout_quiet().await && self.is_idle().await {
                    self.scout_scan(None).await;
                }
            }
        }
        self.broadcast_state().await;
    }

    /// Every server stopped answering. When the live one is WARP, or the user keeps WARP servers, look for a way in
    /// that works now. Recovery waits for it, then has the new servers to try.
    pub(super) fn scout_rescue(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            let Some(key) = me.net_key.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
            let (on, warp, live) = {
                let inner = me.inner.lock().await;
                let live = inner.session.as_ref().map(|s| s.profile.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.clone()));
                (inner.settings.warp_scout, has_warp(&inner), live)
            };
            if !me.warp_allowed(&*me.inner.lock().await, live.as_ref()) {
                return;
            }
            if let Some(way) = live.as_ref().and_then(Winner::of) {
                me.scout_note(|m, key, now| m.checked(key, &way, false, now));
            }
            if !scout::scan_after_failure(&me.scout.lock().unwrap_or_else(|e| e.into_inner()), &key, now_ms(), on, warp) || me.rescuing.swap(true, SeqCst) {
                return;
            }
            me.push_log("info", "app", "No server answers, so TunRay is looking for a WARP connection that works on this network".into());
            if let Some(task) = me.scout_scan(None).await
                && tokio::time::timeout(RESCUE_MAX, task).await.is_err()
            {
                me.push_log("info", "app", "The WARP search took too long, so TunRay goes back to checking the servers".into());
                me.cancel_background_warp_scan();
            }
            me.rescuing.store(false, SeqCst);
        });
    }

    /// A connect to a WARP server failed with `why` and nothing else was picked. Looks for a way in for that server,
    /// then connects with what it found, unless the user did something else meanwhile. A fault on this PC says nothing
    /// about the network, so it starts nothing.
    pub(super) fn scout_after_failed_connect(self: &Arc<Self>, server: &Profile, why: &str) {
        if Options::of(server).is_none() || super::local_failure(why) {
            return;
        }
        let (me, id, way) = (self.clone(), server.id.clone(), Winner::of(server));
        let asked = self.conn_gen.load(SeqCst);
        tokio::spawn(async move {
            // The failure's own direct check of the network goes first.
            tokio::time::sleep(Duration::from_secs(3)).await;
            let left_alone = async || {
                #[cfg(target_os = "android")]
                if vpn_core::android::tun().is_none() {
                    return false;
                }
                let inner = me.inner.lock().await;
                inner.phase == ConnPhase::Off && inner.queued.is_none() && me.conn_gen.load(SeqCst) == asked
            };
            if !left_alone().await {
                return;
            }
            if let Some(way) = &way {
                me.scout_note(|m, key, now| m.checked(key, way, false, now));
            }
            let Some(key) = me.net_key.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
            let (on, warp) = {
                let inner = me.inner.lock().await;
                (inner.settings.warp_scout, inner.profiles.iter().any(|p| p.id == id))
            };
            if !scout::scan_after_failure(&me.scout.lock().unwrap_or_else(|e| e.into_inner()), &key, now_ms(), on, warp) {
                return;
            }
            me.push_log("info", "app", "The WARP server didn't connect, so TunRay is looking for a way that works on this network".into());
            let Some(task) = me.scout_scan(Some(id)).await else { return };
            let found = task.await.unwrap_or_default();
            let Some(best) = found.iter().find(|f| f.repaired).or(found.first()) else { return };
            if left_alone().await {
                me.push_log("info", "app", "Connecting with the WARP connection TunRay just found".into());
                me.queue(best.id.clone()).await;
            }
        });
    }
}
