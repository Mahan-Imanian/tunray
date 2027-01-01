// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The automatic WARP setup: gets keys, looks for connections that work on this network, and saves them as servers.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};
use tokio_util::sync::CancellationToken;
use vpn_core::model::{Profile, Protocol};
use vpn_core::race::with_backup;
use vpn_core::routing::Routing;
use vpn_core::warp::{self, Keys, Options};
use vpn_core::warp_scan::{self, Found, KeySet, Lane, Progress, Scan};
use vpn_core::xray::config::{Credentials, LocalInbound, Tuning};
use vpn_ipc::{ConnPhase, Event, LastResult, WarpFound, WarpLane, WarpScanView, WarpStage};

use super::{Daemon, Inner, now_ms, plain_error, shaping, warp_failure};

/// Error codes the app explains. Any other text is shown as it is.
const NOTHING: &str = "nothing";
const KEYS: &str = "keys";

/// Without a connection, WARP keys are asked for through this many servers, one after another.
const KEY_SERVERS: usize = 3;
/// How long ago their last test may be.
const KEY_SERVER_TESTED: u64 = 24 * 3600 * 1000;
/// How long each of them gets.
const KEY_SERVER_TIME: Duration = Duration::from_secs(15);

/// The servers to ask for WARP keys through: the quickest that passed their last test on this network. OpenVPN isn't
/// among them, since it runs only as a VPN.
fn key_servers(inner: &Inner) -> Vec<Profile> {
    let now = now_ms();
    let passed = |p: &&Profile| {
        let r = inner.results.get(&p.id)?;
        let Some(LastResult::Ok { ms }) = r.real else { return None };
        let lately = r.tested_at.is_some_and(|at| now.saturating_sub(at) < KEY_SERVER_TESTED);
        (lately && !r.via_vpn && !matches!(p.protocol, Protocol::OpenVpn { .. })).then_some(ms)
    };
    let mut all: Vec<(u32, &Profile)> = inner.profiles.iter().filter_map(|p| Some((passed(&p)?, p))).collect();
    all.sort_by_key(|(ms, _)| *ms);
    all.into_iter().take(KEY_SERVERS).map(|(_, p)| inner.ready(p)).collect()
}

fn view(repair: Option<String>, background: bool) -> WarpScanView {
    let lanes = Lane::ALL.map(|l| WarpLane { lane: l.code().into(), tries: Vec::new(), best_ms: None }).into();
    WarpScanView { stage: WarpStage::Keys, repair, lanes, found: Vec::new(), error: None, started_at: now_ms(), background }
}

fn running(v: &WarpScanView) -> bool {
    !matches!(v.stage, WarpStage::Done | WarpStage::Failed | WarpStage::Cancelled)
}

/// The saved server a found one of this kind takes the place of: the one being repaired, else the first in the WARP
/// group. Servers in use stay as they are, and so does everything the user keeps in other groups.
pub(super) fn to_replace<'a>(profiles: &'a [Profile], wireguard: bool, repair: Option<&str>, in_use: &[&str]) -> Option<&'a Profile> {
    let fits = |p: &&Profile| Options::of(p).is_some_and(|o| o.wireguard == wireguard) && !in_use.contains(&p.id.as_str());
    profiles.iter().filter(fits).find(|p| Some(p.id.as_str()) == repair).or_else(|| profiles.iter().filter(fits).find(|p| p.group == warp::GROUP))
}

impl Daemon {
    pub fn warp_scan_view(&self) -> Option<WarpScanView> {
        self.warp_scan.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(v, _)| v.clone())
    }

    pub fn warp_scan_running(&self) -> bool {
        self.warp_scan_view().is_some_and(|v| running(&v))
    }

    /// Changes the shown progress. Ignored once the scan has ended, so a late step can't undo a cancel.
    fn warp_step(&self, change: impl FnOnce(&mut WarpScanView)) {
        let mut slot = self.warp_scan.lock().unwrap_or_else(|e| e.into_inner());
        let Some((v, _)) = slot.as_mut().filter(|(v, _)| running(v)) else { return };
        change(v);
        let _ = self.events.send(Event::WarpScan { scan: v.clone() });
    }

    pub fn cancel_warp_scan(&self) {
        if let Some((v, cancel)) = self.warp_scan.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
            && running(v)
        {
            cancel.cancel();
        }
        self.warp_step(|v| v.stage = WarpStage::Cancelled);
    }

    /// Ends the scout's own scan. One the user started goes on.
    pub(super) fn cancel_background_warp_scan(&self) {
        if self.warp_scan_view().is_some_and(|v| v.background && running(&v)) {
            self.cancel_warp_scan();
        }
    }

    pub async fn scan_warp(self: &Arc<Self>, repair: Option<String>) -> Result<()> {
        self.start_warp_scan(repair, false).await.map(|_| ())
    }

    /// Starts the setup unless one runs. `background` is the scout's own: it uses only saved keys, registers new ones
    /// rarely, and says nothing but events. Gives the task, which ends with what was saved, when this call started one.
    pub(super) async fn start_warp_scan(self: &Arc<Self>, repair: Option<String>, background: bool) -> Result<Option<tokio::task::JoinHandle<Vec<WarpFound>>>> {
        {
            let inner = self.inner.lock().await;
            if inner.phase == ConnPhase::Connecting {
                bail!("Wait until the connection is up, then try again");
            }
            if inner.testing.as_ref().is_some_and(|t| t.background.is_none()) {
                bail!("Wait for the test to finish, then try again");
            }
            if let Some(id) = &repair
                && !inner.profiles.iter().any(|p| p.id == *id && Options::of(p).is_some())
            {
                bail!("That isn't a WARP server");
            }
        }
        let cancel = CancellationToken::new();
        {
            let mut slot = self.warp_scan.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((v, old)) = slot.as_ref().filter(|(v, _)| running(v)) {
                // The user's own scan takes over from the scout's, with the user's server and limits.
                if background || !v.background {
                    return Ok(None);
                }
                old.cancel();
            }
            *slot = Some((view(repair.clone(), background), cancel.clone()));
        }
        self.warp_step(|_| {});
        let what = if background { "TunRay is checking which WARP connections work on this network" } else { "Looking for a WARP connection that works on this network" };
        self.push_log("info", "app", what.to_string());
        let me = self.clone();
        Ok(Some(tokio::spawn(async move {
            let r = tokio::select! { r = me.run_warp_scan(repair, &cancel, background) => r, () = cancel.cancelled() => return Vec::new() };
            match r {
                Ok(found) => found,
                Err(why) => {
                    me.push_log("warning", "app", format!("The WARP setup ended without a server: {why}"));
                    me.warp_step(|v| {
                        v.stage = WarpStage::Failed;
                        v.error = Some(why);
                    });
                    Vec::new()
                }
            }
        })))
    }

    /// New WARP keys: straight from this PC, with the TLS hello split and then behind a decoy when that fails or is
    /// slow, then through the live connection. Without one, `servers` allows asking through servers that work here.
    pub(super) async fn warp_keys(&self, wireguard: bool, servers: bool) -> Result<Keys> {
        let split = async {
            let (_, bin) = self.cores.active_binary()?;
            let r = warp::register_split(&bin, wireguard).await;
            match &r {
                Ok(_) => self.push_log("info", "app", "Cloudflare gave WARP keys once the TLS hello was split".into()),
                Err(e) => tracing::info!("WARP keys with the TLS hello split failed too: {e:#}"),
            }
            r
        };
        let decoy = async {
            let r = warp::register_decoy(wireguard).await;
            match &r {
                Ok(_) => self.push_log("info", "app", "Cloudflare gave WARP keys behind a decoy".into()),
                Err(e) => tracing::info!("WARP keys behind a decoy failed too: {e:#}"),
            }
            r
        };
        let direct = match with_backup(warp::API_SLOW * 2, warp::register_direct(wireguard), with_backup(warp::API_SLOW, split, decoy)).await {
            Ok(k) => return Ok(k),
            Err(e) => e,
        };
        let url = self.inner.lock().await.session.as_ref().map(|s| s.socks_url());
        let Some(url) = url else {
            let found = if servers { self.keys_through_servers(wireguard).await } else { None };
            return found.ok_or_else(|| anyhow::anyhow!("{}", warp_failure(&direct)));
        };
        self.push_log("info", "app", format!("Getting WARP keys directly failed, so they come through the connection: {direct:#}"));
        warp::register(&reqwest::Client::builder().proxy(reqwest::Proxy::all(&url)?).build()?, wireguard).await.map_err(|e| anyhow::anyhow!("{}", warp_failure(&e)))
    }

    /// Asks through servers that work on this network, each with a throwaway Xray. Nothing saved or connected changes.
    pub(super) async fn keys_through_servers(&self, wireguard: bool) -> Option<Keys> {
        let (servers, shaping) = {
            let inner = self.inner.lock().await;
            if inner.vpn.is_some() {
                return None;
            }
            (key_servers(&inner), shaping(&inner.settings))
        };
        let (_, bin) = self.cores.active_binary().ok()?;
        for p in servers {
            let ask = async {
                let free = vpn_core::xray::process::free_ports(2)?;
                let local = LocalInbound::loopback(free[0], free[1], Credentials::random());
                let tuning = Tuning { shaping: shaping.clone(), ..Default::default() };
                let session = vpn_core::connect::start_on(&bin, &p, local, &Routing::default(), &tuning, 0).await?;
                let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(session.socks_url())?).build()?;
                let r = warp::register(&client, wireguard).await;
                session.stop().await;
                r
            };
            match tokio::time::timeout(KEY_SERVER_TIME, ask).await {
                Ok(Ok(keys)) => {
                    self.push_log("info", "app", "Cloudflare gave WARP keys through one of the servers".into());
                    return Some(keys);
                }
                Ok(Err(e)) => tracing::info!("WARP keys through a server failed: {e:#}"),
                Err(_) => tracing::info!("WARP keys through a server took too long"),
            }
        }
        None
    }

    /// Keys for both kinds, new ones where none are given. Only a miss on both is an error.
    async fn fill_keys(&self, mut keys: KeySet) -> std::result::Result<KeySet, String> {
        let get = async |have: Option<Keys>, wireguard: bool| match have {
            Some(k) => Ok(k),
            None => self.warp_keys(wireguard, true).await,
        };
        let (w, m) = tokio::join!(get(keys.wireguard.take(), true), get(keys.masque.take(), false));
        for e in [&w, &m].into_iter().filter_map(|r| r.as_ref().err()) {
            self.push_log("warning", "app", format!("{e:#}"));
        }
        let keys = KeySet { wireguard: w.ok(), masque: m.ok() };
        if keys.wireguard.is_none() && keys.masque.is_none() { Err(KEYS.into()) } else { Ok(keys) }
    }

    /// New keys for these kinds only. Only a miss on all of them is an error.
    async fn new_keys(&self, wireguard: bool, masque: bool) -> std::result::Result<KeySet, String> {
        let get = async |want: bool, wireguard: bool| if want { self.warp_keys(wireguard, false).await.map(Some) } else { Ok(None) };
        let (w, m) = tokio::join!(get(wireguard, true), get(masque, false));
        for e in [&w, &m].into_iter().filter_map(|r| r.as_ref().err()) {
            self.push_log("warning", "app", format!("{e:#}"));
        }
        let keys = KeySet { wireguard: w.ok().flatten(), masque: m.ok().flatten() };
        if keys.wireguard.is_none() && keys.masque.is_none() { Err(KEYS.into()) } else { Ok(keys) }
    }

    async fn run_warp_scan(self: &Arc<Self>, repair: Option<String>, cancel: &CancellationToken, background: bool) -> std::result::Result<Vec<WarpFound>, String> {
        let bin = self.cores.active_binary().map_err(|e| plain_error(&format!("{e:#}")))?.1;
        let (interface, ipv6) =
            tokio::task::spawn_blocking(|| (vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a)), warp_scan::has_ipv6())).await.unwrap_or_default();
        let (saved, probe) = {
            let inner = self.inner.lock().await;
            let of = |wireguard| to_replace(&inner.profiles, wireguard, repair.as_deref(), &[]).and_then(warp_scan::keys_of).map(|(_, k)| k);
            (KeySet { wireguard: of(true), masque: of(false) }, inner.settings.probe_url.clone())
        };
        let reused = saved.wireguard.is_some() || saved.masque.is_some();
        // The scout never registers a kind the user didn't set up.
        let mut keys = match background {
            true if reused => saved,
            true => return Err(KEYS.into()),
            false => self.fill_keys(saved).await?,
        };
        let mut found = self.warp_search(&bin, &keys, &probe, interface.clone(), ipv6, cancel).await?;
        // Cloudflare may have dropped the saved device, so nothing found means one more go with new keys. The scout
        // registers at most two devices a day, so a network where nothing works can't make it register device after device.
        let kinds = usize::from(keys.wireguard.is_some()) + usize::from(keys.masque.is_some());
        if found.is_empty() && reused && !cancel.is_cancelled() && (!background || self.scout_may_register(kinds)) {
            self.warp_step(|v| v.stage = WarpStage::Keys);
            let fresh = if background { self.new_keys(keys.wireguard.is_some(), keys.masque.is_some()).await } else { self.fill_keys(KeySet::default()).await };
            keys = fresh.map_err(|_| NOTHING.to_string())?;
            found = self.warp_search(&bin, &keys, &probe, interface.clone(), ipv6, cancel).await?;
        }
        if cancel.is_cancelled() {
            return Ok(Vec::new());
        }
        let ways: Vec<Profile> =
            found.iter().filter_map(|f| Some(warp::profile(if f.lane == Lane::Wireguard { keys.wireguard.as_ref()? } else { keys.masque.as_ref()? }, "WARP", &f.options))).collect();
        if background {
            self.scout_found(ways);
        } else {
            self.scout_chosen(&ways);
        }
        if found.is_empty() {
            return Err(NOTHING.into());
        }
        let mut saved = Vec::new();
        for f in &found {
            let (id, replaced) = self.save_warp(&keys, f, repair.as_deref(), interface.is_some()).await.map_err(|e| format!("{e:#}"))?;
            saved.push(WarpFound { id, lane: f.lane.code().into(), ms: f.ms, upload: f.upload, repaired: repair.is_some() && replaced == repair });
        }
        self.broadcast_state().await;
        let out = saved.clone();
        self.warp_step(|v| {
            v.found = saved;
            v.stage = WarpStage::Done;
        });
        Ok(out)
    }

    async fn warp_search(&self, bin: &std::path::Path, keys: &KeySet, probe: &str, interface: Option<String>, ipv6: bool, cancel: &CancellationToken) -> std::result::Result<Vec<Found>, String> {
        let known = self.scout_known();
        let decoy = vpn_core::decoy::relay().is_some() && !self.inner.lock().await.decoy_barred();
        let scan = Scan { bin, keys, probe, known: &known, interface, ipv6, decoy, cancel };
        let mut seen = [(0, 0); 3];
        scan.run(&mut |p| {
            self.warp_step(|v| match p {
                Progress::Search(lanes) => {
                    v.stage = WarpStage::Search;
                    for ((view, c), (tried, ok)) in v.lanes.iter_mut().zip(lanes).zip(&mut seen) {
                        // One result at a time, so at most one lane gained a try.
                        if c.tried > *tried {
                            view.tries.push(c.ok > *ok);
                        }
                        (*tried, *ok) = (c.tried, c.ok);
                        view.best_ms = c.best_ms.or(view.best_ms);
                    }
                }
                Progress::Confirm => v.stage = WarpStage::Confirm,
                Progress::Upload => v.stage = WarpStage::Upload,
            })
        })
        .await
        .map_err(|e| plain_error(&format!("{e:#}")))
    }

    /// Saves a found connection as a server, in place of the WARP server of its kind when there's one to replace. Gives
    /// its id, and the id of the one it replaced.
    async fn save_warp(self: &Arc<Self>, keys: &KeySet, f: &Found, repair: Option<&str>, around: bool) -> Result<(String, Option<String>)> {
        let wireguard = f.lane == Lane::Wireguard;
        let Some(keys) = (if wireguard { &keys.wireguard } else { &keys.masque }) else { bail!("these keys are gone") };
        let fresh = warp::profile(keys, &warp_scan::name(f.lane), &f.options);
        let old = {
            let inner = self.inner.lock().await;
            let live = inner.session.as_ref().map(|s| s.profile.id.as_str()).or(inner.vpn.as_ref().map(|(p, _)| p.id.as_str()));
            let in_use: Vec<&str> = live.into_iter().chain(inner.target.as_deref()).chain(inner.queued.as_deref()).collect();
            to_replace(&inner.profiles, wireguard, repair, &in_use).map(|p| (p.id.clone(), p.name.clone()))
        };
        let moved = match &old {
            Some((id, _)) => self.put_in_place(id, |_| Ok(fresh.clone())).await.ok(),
            None => None,
        };
        // A name the user gave stays. One that names the kind follows it.
        let named = Lane::ALL.map(warp_scan::name);
        let rename = old.as_ref().is_some_and(|(_, name)| *name == warp::GROUP || named.contains(name));
        let replaced = old.filter(|_| moved.is_some()).map(|(id, _)| id);
        let mut inner = self.inner.lock().await;
        let id = match moved {
            Some(id) => {
                if let Some(p) = inner.profiles.iter_mut().find(|p| p.id == id).filter(|_| rename) {
                    p.name = fresh.name;
                }
                id
            }
            None => {
                let id = fresh.id.clone();
                if !inner.profiles.iter().any(|p| p.id == id) {
                    inner.profiles.push(fresh);
                }
                id
            }
        };
        let r = inner.results.entry(id.clone()).or_default();
        r.real = Some(LastResult::Ok { ms: f.ms });
        r.tested_at = Some(now_ms());
        r.via_vpn = false;
        r.direct_around_vpn = around;
        let name = inner.profiles.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
        self.persist(&inner);
        drop(inner);
        let speed = f.upload.map(|b| format!(", sending {} KB/s", b / 1000)).unwrap_or_default();
        self.push_log("info", "app", format!("{name} works on this network: {} ms{speed}", f.ms));
        Ok((id, replaced))
    }

    /// A connect changes the routes under a running scan, so it ends it.
    pub(super) fn stop_warp_scan_for_connect(&self) {
        if self.warp_scan_running() {
            self.push_log("info", "app", "The WARP setup stopped, because a connection started".to_string());
            self.cancel_warp_scan();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(group: &str, wireguard: bool, key: &str) -> Profile {
        let k = Keys { private_key: key.into(), public_key: if wireguard { warp::WG_PEER.into() } else { "AQID".into() }, address: vec!["172.16.0.2/32".into()], reserved: vec![1, 2, 3] };
        let mut p = warp::profile(&k, "WARP", &Options { wireguard, http2: !wireguard, ..Default::default() });
        p.group = group.into();
        p
    }

    #[tokio::test]
    async fn keys_are_asked_for_through_the_quickest_servers_that_work_here() {
        let d = std::env::temp_dir().join(format!("tunray-warp-keys-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let mut inner = daemon.inner.lock().await;
        let old = now_ms() - KEY_SERVER_TESTED - 1000;
        for (name, real, tested_at, via_vpn) in [
            ("slow", LastResult::Ok { ms: 400 }, now_ms(), false),
            ("slowest", LastResult::Ok { ms: 900 }, now_ms(), false),
            ("dead", LastResult::Failed { reason: "no answer".into() }, now_ms(), false),
            ("old", LastResult::Ok { ms: 5 }, old, false),
            ("through the vpn", LastResult::Ok { ms: 6 }, now_ms(), true),
            ("quick", LastResult::Ok { ms: 50 }, now_ms(), false),
            ("middle", LastResult::Ok { ms: 200 }, now_ms(), false),
        ] {
            let p = vpn_core::parse::parse_link(&format!("trojan://pw@192.0.2.1:{}?sni=a.example#{name}", 1000 + inner.profiles.len())).unwrap();
            let r = inner.results.entry(p.id.clone()).or_default();
            (r.real, r.tested_at, r.via_vpn) = (Some(real), Some(tested_at), via_vpn);
            inner.profiles.push(p);
        }
        let names: Vec<String> = key_servers(&inner).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["quick", "middle", "slow"]);
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_found_server_replaces_one_of_its_kind_that_is_not_in_use() {
        let l = [server("Mine", true, "a"), server(warp::GROUP, true, "b"), server(warp::GROUP, true, "c"), server(warp::GROUP, false, "d")];
        let id = |p: Option<&Profile>| p.map(|p| l.iter().position(|x| x.id == p.id).unwrap());
        assert_eq!(id(to_replace(&l, true, None, &[])), Some(1));
        assert_eq!(id(to_replace(&l, true, None, &[&l[1].id])), Some(2), "the one in use stays");
        assert_eq!(id(to_replace(&l, true, Some(&l[0].id), &[])), Some(0), "a repaired one can be in any group");
        assert_eq!(id(to_replace(&l, false, Some(&l[0].id), &[])), Some(3), "a WireGuard server can't take MASQUE keys");
        assert_eq!(id(to_replace(&l[..1], true, None, &[])), None);
    }
}
