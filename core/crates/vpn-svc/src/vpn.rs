// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Starts and stops VPN mode: conflict check, journal, Xray with its TUN inbound, and the
//! reachability check through the tunnel.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::json;
use tokio::sync::{Mutex, broadcast};
use vpn_core::journal::{Journal, SystemOps, WindowsOps};
use vpn_core::model::Protocol;
use vpn_core::netenv;
use vpn_core::openvpn;
use vpn_core::xray::config::{Credentials, Ctl, DNS_CHECK_IP, DNS_TIMEOUT_MS, LocalInbound, TunOptions, on_local_network, pin_address, server_routes, tun_config, tun_outbound};
use vpn_core::xray::core::{CoreStore, PINNED, XRAY_FILE, explain_start_failure, sha256_cached};
use vpn_core::xray::process::{CoreEvent, LiveHandle, Staged, Supervisor, SupervisorOptions, free_port_except, free_ports};
use vpn_svc::proto::{Event, Phase, StartPlan, Status};

use crate::killswitch::{Engage, Firewall, KillSwitch, SessionEvent};

const CONFIG_FILE: &str = "xray-config.json";
const JOURNAL_FILE: &str = "vpn.journal.json";
const OPENVPN_DIR: &str = "openvpn";
/// Where Xray sessions list the host routes they add towards their server, for the cleanup after a crash.
const ROUTES_DIR: &str = "routes";

/// What carries VPN mode: Xray with its TUN inbound, or OpenVPN on TunRay's Wintun adapter.
enum Engine {
    Xray(Supervisor, Held),
    OpenVpn(crate::ovpn::OvpnRun),
    /// OpenVPN's tunnel with Xray's TUN in front, so rules, lookups and the activity list work as with any server.
    Fronted(Supervisor, crate::ovpn::OvpnRun, Held),
}

/// What a session with Xray's adapter holds besides its programs, let go once Xray has stopped.
struct Held {
    /// Host routes to a Hysteria2 server.
    routes: Option<crate::ovpn::HostRoutes>,
    /// Lookups and IPv6 kept inside the tunnel. On Windows Xray does this itself.
    #[cfg(not(windows))]
    guard: Option<crate::hostnet::LeakGuard>,
}

impl Engine {
    fn subscribe(&self) -> Vec<broadcast::Receiver<CoreEvent>> {
        match self {
            Engine::Xray(s, _) => vec![s.events.subscribe()],
            Engine::OpenVpn(o) => vec![o.events.subscribe()],
            Engine::Fronted(s, o, _) => vec![s.events.subscribe(), o.events.subscribe()],
        }
    }

    /// The adapter OpenVPN's tunnel is on, when OpenVPN carries the session.
    fn openvpn_adapter(&self) -> Option<&'static str> {
        match self {
            Engine::Xray(..) => None,
            Engine::OpenVpn(_) => Some(netenv::OWN_ADAPTER),
            Engine::Fronted(..) => Some(netenv::OVPN_ADAPTER),
        }
    }

    fn xray(&self) -> Option<&Supervisor> {
        match self {
            Engine::Xray(s, _) | Engine::Fronted(s, ..) => Some(s),
            Engine::OpenVpn(_) => None,
        }
    }

    async fn stop(self) {
        match self {
            Engine::Xray(s, held) => {
                s.stop().await;
                drop(held);
            }
            Engine::OpenVpn(o) => o.stop().await,
            // Xray's adapter and routes go first, so traffic never falls back to the real adapter in between.
            Engine::Fronted(s, o, held) => {
                s.stop().await;
                o.stop().await;
                drop(held);
            }
        }
    }
}

struct Session {
    generation: u64,
    engine: Engine,
    monitor: tokio::task::JoinHandle<()>,
    /// The check that runs after going live, stopped with the session so it never reports on the next one.
    check: Option<tokio::task::JoinHandle<()>>,
    /// The session's own rules (DNS, local network), which come before the user's.
    base_rules: Vec<serde_json::Value>,
}

/// Set when Windows' service manager runs this process, not `run-console`. Only then does it change its own start type.
pub static AS_SERVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How long the service stays without the app before it stops. A session still running gets the engine's grace
/// first, since a crashed engine comes back and takes it over.
const IDLE_EXIT: std::time::Duration = std::time::Duration::from_secs(10);
const IDLE_EXIT_WITH_SESSION: std::time::Duration = std::time::Duration::from_secs(35);

fn idle_long_enough(alone_since: std::time::Instant, busy: bool, now: std::time::Instant) -> bool {
    now.saturating_duration_since(alone_since) >= if busy { IDLE_EXIT_WITH_SESSION } else { IDLE_EXIT }
}

pub struct Controller {
    pub elevated: bool,
    /// Open pipe clients, and since when there have been none.
    pipe: std::sync::Mutex<(usize, Option<std::time::Instant>)>,
    /// The protected data folder, `None` when not elevated or it could not be secured.
    data: Option<PathBuf>,
    data_error: Option<String>,
    source_cores: PathBuf,
    status: std::sync::Mutex<Status>,
    session: Mutex<Option<Session>>,
    /// Ends the start that's running, so a stop or a newer start doesn't wait for it to finish.
    starting: std::sync::Mutex<tokio_util::sync::CancellationToken>,
    generation: std::sync::atomic::AtomicU64,
    /// Held while staging copies and hashes the cores, so a start and the launch warm-up never do it at once.
    staging: std::sync::Mutex<()>,
    /// When a start last failed or was cancelled. Its processes were killed, and Windows removes their adapters a
    /// moment later.
    killed_at: std::sync::Mutex<Option<std::time::Instant>>,
    /// Set once the running start has launched Xray or OpenVPN, so only a start that made an adapter sets `killed_at`.
    made_adapter: std::sync::atomic::AtomicBool,
    /// Why Xray's adapter gets no IPv6 for the rest of this service run: a start failed with it and came up without.
    no_ipv6: std::sync::Mutex<Option<String>>,
    /// Servers that reached an IPv6 site in this service run. Only they get IPv6 on the adapter: through a server that
    /// can't, apps that prefer IPv6, such as Chrome, connect and are dropped at once instead of falling back to IPv4.
    ipv6_servers: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    /// Kept outside the session: the block lasts from a Start that asked for it until Stop, across failures.
    kill: std::sync::Mutex<KillSwitch>,
    /// Stops that are running.
    stopping: std::sync::atomic::AtomicUsize,
    pub events: broadcast::Sender<Event>,
}

/// The firewall the kill switch writes to. Test builds get one that refuses, and never compile the real one.
#[cfg(not(test))]
fn firewall() -> Box<dyn Firewall> {
    #[cfg(windows)]
    return Box::<crate::wfp::Wfp>::default();
    #[cfg(target_os = "linux")]
    return Box::<crate::firewall::Nft>::default();
    #[cfg(target_os = "macos")]
    return Box::<crate::firewall::Pf>::default();
}

#[cfg(test)]
fn firewall() -> Box<dyn Firewall> {
    Box::new(crate::killswitch::Refuse)
}

/// LUIDs of TunRay's adapters, or None when Windows couldn't list adapters.
fn own_luids() -> Option<Vec<u64>> {
    netenv::adapters().ok().map(|l| l.into_iter().filter(|a| netenv::is_own(&a.name)).map(|a| a.luid).collect())
}

/// The pinned cores shipped with the app: `cores` next to the exe, or the repo's `core/cores`
/// for a dev build in `target/<profile>`. They are copied into the data folder and checked there.
fn source_cores() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    [exe_dir.join("cores"), exe_dir.join("../../cores")].into_iter().find(|p| p.exists()).unwrap_or_else(|| exe_dir.join("cores"))
}

fn physical(adapters: &[netenv::Adapter]) -> Vec<netenv::Adapter> {
    adapters.iter().filter(|a| a.up && (a.if_type == 71 || a.if_type == 6) && !netenv::is_tunnel(a)).cloned().collect()
}

/// Why OpenVPN didn't end up behind Xray: the server itself failed, or Xray did and OpenVPN can still run on its own.
enum NotFronted {
    Failed(anyhow::Error),
    Alone(anyhow::Error),
}

/// What an OpenVPN start needs, gathered once for the fronted and the plain attempt.
struct OvpnFiles<'a> {
    bin: &'a Path,
    wintun: &'a Path,
    work: &'a Path,
    config: &'a str,
    creds: &'a Option<(String, String)>,
    resolved: &'a [(String, Vec<std::net::IpAddr>)],
    /// The config with its servers pinned to addresses, the first to answer on top, and those addresses.
    pinned: Option<(String, Vec<std::net::Ipv4Addr>)>,
    on_stage: crate::ovpn::OnStage,
}

/// Another VPN whose adapter Xray's TUN can't run beside, unless the plan chains through it.
fn tun_conflict(plan: &StartPlan) -> Option<String> {
    if plan.interface.is_some() {
        return None;
    }
    netenv::scan(false).into_iter().find(|c| c.blocks_tun).map(|c| format!("Another VPN ({}) is active. Turn it off to use VPN mode, or use App ports / Whole PC.", c.name))
}

fn same_subnet(a: (std::net::Ipv4Addr, u8), b: (std::net::Ipv4Addr, u8)) -> bool {
    let p = a.1.min(b.1).min(32);
    let mask = if p == 0 { 0 } else { u32::MAX << (32 - u32::from(p)) };
    u32::from(a.0) & mask == u32::from(b.0) & mask
}

/// Whether Xray's adapter and OpenVPN's share a subnet.
fn subnets_clash() -> bool {
    let list = netenv::adapters().unwrap_or_default();
    let v4 = |name: &str| list.iter().find(|a| a.name == name).map(|a| a.ipv4.clone()).unwrap_or_default();
    let (xray, ovpn) = (v4(netenv::OWN_ADAPTER), v4(netenv::OVPN_ADAPTER));
    xray.iter().any(|a| ovpn.iter().any(|b| same_subnet(*a, *b)))
}

fn copy_if_changed(src: &Path, dst: &Path) -> Result<()> {
    let want = sha256_cached(src)?;
    if dst.exists() && sha256_cached(dst).ok().as_deref() == Some(want.as_str()) {
        return Ok(());
    }
    let tmp = dst.with_extension("tmp");
    std::fs::copy(src, &tmp).with_context(|| format!("copying {}", src.display()))?;
    std::fs::rename(&tmp, dst).with_context(|| format!("replacing {}", dst.display()))?;
    Ok(())
}

impl Controller {
    pub fn new(data: Result<PathBuf>) -> Arc<Self> {
        let elevated = netenv::is_elevated();
        let (data, data_error) = match data {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        };
        let (events, _) = broadcast::channel(1024);
        let c = Arc::new(Self {
            elevated,
            data,
            data_error,
            source_cores: source_cores(),
            status: Default::default(),
            session: Mutex::new(None),
            starting: std::sync::Mutex::new(tokio_util::sync::CancellationToken::new()),
            generation: Default::default(),
            staging: Default::default(),
            killed_at: Default::default(),
            made_adapter: Default::default(),
            no_ipv6: Default::default(),
            ipv6_servers: Default::default(),
            kill: std::sync::Mutex::new(KillSwitch::new(firewall())),
            stopping: Default::default(),
            // The engine that started the service connects within seconds; this gives it longer before the first check.
            pipe: std::sync::Mutex::new((0, Some(std::time::Instant::now() + std::time::Duration::from_secs(20)))),
            events,
        });
        c.recover();
        if c.elevated
            && let Ok(rt) = tokio::runtime::Handle::try_current()
        {
            rt.spawn(c.clone().watch_kill());
            clear_device_ahead();
        }
        // Copying and hashing the cores takes about half a second the first time. Doing it now lets the first connect skip it.
        if c.elevated && c.data.is_some() {
            let me = c.clone();
            let rt = tokio::runtime::Handle::try_current().ok();
            std::thread::spawn(move || {
                if let Some(d) = me.data.clone() {
                    let t0 = std::time::Instant::now();
                    let core = me.stage_core(&d);
                    // Xray processes started now and kept waiting, so the first connect doesn't pay for creating one.
                    if let (Ok(bin), Some(rt)) = (&core, &rt) {
                        let _g = rt.enter();
                        vpn_core::xray::process::prewarm(bin);
                    }
                    let ovpn = me.stage_openvpn(&d).is_ok();
                    tracing::info!("cores staged ahead of time in {} ms (Xray {}, OpenVPN {ovpn})", t0.elapsed().as_millis(), core.is_ok());
                }
            });
        }
        c
    }

    fn journal(&self) -> Option<Journal> {
        self.data.as_ref().map(|d| Journal::new(d.join(JOURNAL_FILE)))
    }

    /// Puts back what an earlier run changed and did not restore (a crash or power loss).
    fn recover(&self) {
        if let Some(j) = self.journal()
            && !j.pending().is_empty()
        {
            match j.restore(&WindowsOps) {
                Ok(done) => tracing::warn!("restored {} settings left by an earlier run", done.len()),
                Err(e) => tracing::error!("could not restore settings from an earlier run: {e:#}"),
            }
        }
        if let Some(d) = &self.data {
            let _ = std::fs::remove_file(d.join(CONFIG_FILE));
            crate::ovpn::recover(&d.join(OPENVPN_DIR));
            if crate::ovpn::recover_routes(&d.join(ROUTES_DIR)) {
                tracing::warn!("removed the host routes an earlier VPN mode session left");
            }
        }
    }

    fn restore(&self) {
        if let Some(j) = self.journal()
            && let Err(e) = j.restore(&WindowsOps)
        {
            tracing::error!("restoring settings failed: {e:#}");
        }
        if let Some(d) = &self.data {
            let _ = std::fs::remove_file(d.join(CONFIG_FILE));
        }
    }

    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set_status(&self, mut s: Status) {
        // While a Stop runs, the block only covers the moment until the adapter is gone. It isn't a drop.
        s.blocking = self.kill().blocking(s.running) && self.stopping.load(Ordering::SeqCst) == 0;
        if let Ok(mut cur) = self.status.lock() {
            if *cur == s {
                return;
            }
            *cur = s.clone();
        }
        let _ = self.events.send(Event::Status { status: s });
    }

    /// Shows the step a start has reached, while it's still starting.
    fn show_stage(&self, stage: vpn_svc::proto::StartStage) {
        // Checked, set and sent under one lock, so a step can't land after a failure's status.
        let Ok(mut cur) = self.status.lock() else { return };
        if cur.phase != Phase::Starting || cur.stage == Some(stage) {
            return;
        }
        cur.stage = Some(stage);
        let _ = self.events.send(Event::Status { status: cur.clone() });
    }

    /// `stopped` is true once a Stop has arrived after this request.
    pub async fn start(self: &Arc<Self>, plan: StartPlan, stopped: impl Fn() -> bool) -> Result<Status> {
        let cancel = tokio_util::sync::CancellationToken::new();
        std::mem::replace(&mut *self.starting.lock().unwrap_or_else(|e| e.into_inner()), cancel.clone()).cancel();
        // That Stop may have run before the token above was in place.
        if stopped() {
            cancel.cancel();
        }
        // Before anything changes, so a crash from here on is put right at the next boot.
        {
            let me = self.clone();
            let _ = tokio::task::spawn_blocking(move || me.set_boot_start(true)).await;
        }
        // Looked up while the previous session still runs: Windows answers slowly for a moment after it ends.
        let names = crate::lookup::names(&plan.profile);
        let mut warm = tokio::spawn(crate::lookup::warm(names.clone()));
        let mut slot = self.session.lock().await;
        if cancel.is_cancelled() {
            bail!("{}", vpn_svc::proto::CANCELLED);
        }
        // A cancelled OpenVPN start may still be removing its rule that sends every lookup to the tunnel's resolver.
        // What was looked up under it is looked up again.
        if crate::ovpn::rule_removed().await {
            warm.abort();
            crate::lookup::forget(&names);
            warm = tokio::spawn(crate::lookup::warm(names.clone()));
        }
        self.kill_for_start(&plan).await?;
        let replacing = slot.is_some();
        if let Some(s) = slot.take() {
            // Xray recreates its own adapter at once, as 0.2.6 did. OpenVPN's adapter can linger after the process exits.
            let had_openvpn = !matches!(s.engine, Engine::Xray(..));
            self.teardown(s, true).await;
            let _ = self.kill_event(SessionEvent::Replaced);
            if had_openvpn {
                tokio::select! {
                    () = wait_adapters_gone(Duration::from_secs(3)) => {}
                    () = cancel.cancelled() => {}
                }
            }
            if cancel.is_cancelled() {
                tracing::info!("the start was cancelled after the previous session ended");
                self.restore();
                flush_dns();
                self.set_status(Status::default());
                bail!("{}", vpn_svc::proto::CANCELLED);
            }
        }
        let name = plan.profile.name.clone();
        self.set_status(Status { phase: Phase::Starting, profile: Some(name.clone()), ..Default::default() });
        if !replacing {
            // A start that failed or was cancelled a moment ago leaves its adapter for Windows to remove. A new one
            // made 60 ms after such a failure hung for 15 s, one made seconds later came up at once.
            let since = self.killed_at.lock().unwrap_or_else(|e| e.into_inner()).take().map(|t| t.elapsed());
            if let Some(left) = since.and_then(|e| Duration::from_secs(1).checked_sub(e)) {
                tracing::info!("waiting {} ms for the last failed start's adapter to go", left.as_millis());
                tokio::select! {
                    () = tokio::time::sleep(left) => {}
                    () = cancel.cancelled() => {}
                }
            }
            // A failed start's adapter is known to be going away, so it's given longer than one of unknown origin.
            let limit = if since.is_some() { FAILED_ADAPTER_LIMIT } else { Duration::from_secs(3) };
            tokio::select! {
                () = wait_adapters_gone(limit) => {}
                () = cancel.cancelled() => {}
            }
        }
        // While replacing, those lookups went through the old session's tunnel, which may be the reason for the
        // switch. After a second the start goes on, and looks up itself whatever wasn't found by then.
        let warm_wait = if replacing { Duration::from_secs(1) } else { Duration::from_secs(5) };
        let _ = tokio::time::timeout(warm_wait, async {
            tokio::select! {
                _ = warm => {}
                () = cancel.cancelled() => {}
            }
        })
        .await;
        if cancel.is_cancelled() {
            tracing::info!("the start was cancelled before it began");
            self.restore();
            flush_dns();
            self.set_status(Status::default());
            bail!("{}", vpn_svc::proto::CANCELLED);
        }
        let on_stage: crate::ovpn::OnStage = {
            let me = Arc::downgrade(self);
            Arc::new(move |stage| {
                if let Some(me) = me.upgrade() {
                    me.show_stage(stage);
                }
            })
        };
        // Dropping a half-done start ends its processes (they're killed on drop) and its adapter goes with them.
        self.made_adapter.store(false, std::sync::atomic::Ordering::Relaxed);
        let r = tokio::select! {
            r = self.bring_up(&plan, replacing, on_stage) => r,
            _ = cancel.cancelled() => {
                tracing::info!("the start was cancelled");
                Err(anyhow::anyhow!(vpn_svc::proto::CANCELLED))
            }
        };
        match r {
            Ok((engine, verified_ms, later, base_rules)) => {
                // The new adapter is let through before VPN mode reports it's on.
                self.refresh_tunnels();
                let generation = self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let monitor = self.monitor(&engine, generation);
                let ovpn = engine.openvpn_adapter();
                let check = match later {
                    Later::Nothing => None,
                    later => Some(self.check_after_start(generation, later, plan.probe.clone(), names, ovpn)),
                };
                *slot = Some(Session { generation, engine, monitor, check, base_rules });
                flush_dns();
                let s = Status {
                    running: true,
                    phase: Phase::Running,
                    profile: Some(name),
                    verified_ms: Some(verified_ms),
                    adapter: Some(netenv::OWN_ADAPTER.into()),
                    error: None,
                    blocking: false,
                    stage: None,
                };
                self.set_status(s.clone());
                tracing::info!("VPN mode is on");
                Ok(s)
            }
            Err(e) => {
                let cancelled = cancel.is_cancelled();
                // A dropped OpenVPN start skipped its own cleanup: the sign-in file and the host route to its server.
                if matches!(plan.profile.protocol, Protocol::OpenVpn { .. })
                    && let Some(d) = &self.data
                {
                    crate::ovpn::clean_up_dropped(&d.join(OPENVPN_DIR)).await;
                }
                if cancelled {
                    remove_stale_adapters();
                }
                // Before Xray or OpenVPN started there's no adapter for the next start to wait for.
                if self.made_adapter.load(std::sync::atomic::Ordering::Relaxed) {
                    *self.killed_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
                }
                self.restore();
                let _ = self.kill_event(SessionEvent::StartFailed);
                if !cancelled {
                    tracing::warn!("VPN mode did not start: {e:#}");
                    // A server that didn't answer may have moved, so the next start looks it up again.
                    let text = format!("{e:#}");
                    if ["did not answer", "didn't answer", "didn't finish connecting", vpn_svc::proto::SERVER_LOOKUP_FAILED].iter().any(|m| text.contains(m)) {
                        crate::lookup::forget(&names);
                    }
                }
                self.set_status(Status { error: (!cancelled).then(|| format!("{e:#}")), ..Default::default() });
                Err(e)
            }
        }
    }

    /// The running Xray's traffic counters, read from its loopback metrics port. None when no Xray runs.
    pub async fn traffic(&self) -> Result<Option<vpn_svc::proto::Traffic>> {
        let (session, port) = {
            let slot = self.session.lock().await;
            let Some(s) = slot.as_ref() else { return Ok(None) };
            match s.engine.xray().and_then(|x| x.metrics_port()) {
                Some(port) => (s.generation, port),
                None => return Ok(None),
            }
        };
        let c = vpn_core::xray::stats::read(port).await?;
        Ok(Some(vpn_svc::proto::Traffic { session, up: c.up, down: c.down, server_down: c.server_down }))
    }

    /// Swaps the user's rules in the running core. The adapter, routes and open connections stay as they are.
    pub async fn set_routing(&self, routing: &vpn_core::routing::Routing) -> Result<()> {
        let slot = self.session.lock().await;
        let Some(s) = slot.as_ref() else { bail!("VPN mode isn't on") };
        let Some(sup) = s.engine.xray() else { bail!("This session can't change its rules while running") };
        let old = sup.rules();
        let mut rules = s.base_rules.clone();
        rules.extend(routing.xray_rules());
        if old.last() == Some(&no_ipv6_rule()) {
            rules.push(no_ipv6_rule());
        }
        sup.set_rules(rules.clone()).await?;
        tracing::info!("rules changed without a restart ({} active)", routing.xray_rules().len());
        drop(slot);
        // Open connections keep the route they started on, so the ones the change moves are reset and reconnect.
        let t = std::time::Instant::now();
        match tokio::task::spawn_blocking(move || crate::netreset::reset_adapter(&old, &rules)).await {
            Ok(Ok(r)) => tracing::info!("reset {} connection(s) through the adapter, kept {}, in {} ms", r.reset, r.kept, t.elapsed().as_millis()),
            Ok(Err(e)) => tracing::warn!("open connections couldn't be reset: {e}"),
            Err(e) => tracing::warn!("open connections couldn't be reset: {e}"),
        }
        Ok(())
    }

    /// Moves the running session to `plan`'s server inside the running Xray. The adapter, routes and DNS stay, so apps
    /// see no change of network, and nothing leaves outside the tunnel meanwhile. An error leaves the session on the
    /// server it had.
    pub async fn swap(self: &Arc<Self>, plan: StartPlan, check: bool, reset: bool, stopped: impl Fn() -> bool) -> Result<Status> {
        let cancel = tokio_util::sync::CancellationToken::new();
        std::mem::replace(&mut *self.starting.lock().unwrap_or_else(|e| e.into_inner()), cancel.clone()).cancel();
        if stopped() {
            cancel.cancel();
        }
        let mut slot = self.session.lock().await;
        let Some(s) = slot.as_mut() else { bail!("VPN mode isn't on") };
        let Engine::Xray(sup, Held { routes: None, .. }) = &s.engine else { bail!("This session can't change its server while running") };
        let t0 = std::time::Instant::now();
        let core = sup.handle();
        let pid = *sup.pid.borrow();
        let cfg = core.config();
        // A server behind an entry needs both outbounds built together, so it always starts afresh.
        let chained = vpn_core::chain::entry_of(&plan.profile).is_some() || cfg["outbounds"].as_array().is_some_and(|o| o.iter().any(|o| o["tag"] == "proxy-via"));
        if chained || !cfg["outbounds"][0]["protocol"].as_str().is_some_and(|p| matches!(p, "vless" | "vmess" | "trojan" | "shadowsocks" | "socks" | "http")) {
            bail!("This session can't change its server while running");
        }
        let (old_ips, old_port) = server_of(&cfg);
        // Dialled by address: Xray would look a name up through the tunnel, which may be why the server changes.
        let ips = server_addresses(&plan.profile.address).await?;
        let profile = match ips.iter().find(|ip| ip.is_ipv4()).or(ips.first()) {
            Some(ip) => pin_address(&plan.profile, *ip),
            None => plan.profile.clone(),
        };
        let outbound = tun_outbound(&profile, plan.fragment.clone())?;
        let has_v6 = cfg["inbounds"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|i| i["tag"] == "in-tun" && i["settings"]["gateway"].as_array().is_some_and(|g| g.iter().any(|g| g.as_str().is_some_and(|g| g.contains(':')))));
        let no_v6 = has_v6 && !self.ipv6_servers.lock().unwrap_or_else(|e| e.into_inner()).contains(&plan.profile.id);
        let staged = core.stage(outbound).await?;
        let checked = if check {
            tokio::select! {
                r = check_staged(&core, &staged, &cfg, &plan.probe) => r,
                () = cancel.cancelled() => Err(anyhow::anyhow!(vpn_svc::proto::CANCELLED)),
            }
        } else {
            Ok(0)
        };
        let ms = match checked {
            Ok(ms) => ms,
            Err(e) => {
                core.unstage(staged).await;
                return Err(e);
            }
        };
        let old_links = reset.then(|| crate::netreset::ToServer::read(pid, &old_ips, old_port));
        core.go_live(staged).await?;
        // Apps that got an IPv6 address from the old server fall back to IPv4 when the new one can't carry it.
        if no_v6 || core.rules().last().is_some_and(|r| *r == no_ipv6_rule()) {
            let mut rules: Vec<_> = core.rules().into_iter().filter(|r| *r != no_ipv6_rule()).collect();
            if no_v6 {
                rules.push(no_ipv6_rule());
            }
            if let Err(e) = core.set_rules(rules).await {
                tracing::warn!("IPv6 couldn't be held back for the new server: {e:#}");
            }
        }
        // The check belongs to the server this session started on.
        if let Some(c) = s.check.take() {
            c.abort();
        }
        match old_links {
            Some(Ok(l)) => {
                let n = l.reset().reset;
                tracing::info!("reset {n} connection(s) to the old server");
                if n == 0 {
                    let all = |tag: &str| vec![json!({ "type": "field", "network": "tcp", "outboundTag": tag })];
                    let _ = tokio::task::spawn_blocking(move || crate::netreset::reset_adapter(&all("old"), &all("new"))).await;
                }
            }
            Some(Err(e)) => tracing::warn!("connections to the old server couldn't be reset: {e}"),
            None => {}
        }
        tracing::info!("VPN mode moved to another server in {} ms, without a restart", t0.elapsed().as_millis());
        if let (Some(user), Some(pass), Some(port)) = socks_of(&cfg) {
            self.learn_ipv6(&plan.profile.id, &LocalInbound::loopback(port, 0, Credentials { user, pass }));
        }
        let mut st = self.status();
        st.profile = Some(plan.profile.name.clone());
        if check {
            st.verified_ms = Some(ms);
        }
        st.error = None;
        self.set_status(st.clone());
        Ok(st)
    }

    /// Turns the kill switch on, changes it or turns it off while a session runs. Without one it can only be turned
    /// on, so a block isn't lifted by anything but a Stop.
    pub async fn set_kill_switch(&self, opts: Option<vpn_svc::proto::KillOptions>) -> Result<Status> {
        let slot = self.session.lock().await;
        if slot.is_none() && opts.is_none() {
            bail!("VPN mode isn't on");
        }
        let chained = slot.as_ref().is_some_and(|s| {
            s.engine.xray().is_some_and(|x| {
                let cfg = x.handle().config();
                cfg["inbounds"].as_array().into_iter().flatten().any(|i| i["tag"] == "in-tun" && i["settings"]["autoOutboundsInterface"].as_str().is_some_and(|n| n != "auto"))
            }) && !matches!(s.engine, Engine::Fronted(..))
        });
        self.engage(opts, chained).await?;
        self.refresh_tunnels();
        Ok(self.status())
    }

    /// Disconnects the other VPNs that take all traffic, with the block up first when there's one to keep. If one of
    /// them can't go, all stay on.
    pub async fn take_over(&self, opts: Option<vpn_svc::proto::KillOptions>, admin: bool, stopped: impl Fn() -> bool) -> Result<vpn_svc::proto::TakenOver> {
        use crate::takeover;
        let slot = self.session.lock().await;
        if slot.is_some() {
            bail!("VPN mode is on already");
        }
        let found = tokio::task::spawn_blocking(takeover::find).await?;
        let names: Vec<String> = found.iter().map(|o| o.label.clone()).collect();
        if !admin || !found.iter().all(takeover::Other::can_end) {
            return Ok(vpn_svc::proto::TakenOver { off: Vec::new(), left: names });
        }
        if found.is_empty() || stopped() {
            return Ok(Default::default());
        }
        let was = self.kill().engaged();
        if opts.is_some() {
            self.engage_beside(opts).await?;
        }
        let left = tokio::task::spawn_blocking(move || takeover::end(&found)).await?;
        // The VPN that stayed would have no internet behind the block.
        if !left.is_empty() && opts.is_some() && !was {
            let _ = self.kill_event(SessionEvent::Stop);
        }
        Ok(vpn_svc::proto::TakenOver { off: names.into_iter().filter(|n| !left.contains(n)).collect(), left })
    }

    /// Opens the kill switch for one server's addresses for a while, or closes it again.
    pub fn direct_test(&self, test: Option<(Vec<std::net::IpAddr>, u32)>) -> Result<()> {
        let now = std::time::Instant::now();
        let on = test.as_ref().map(|t| t.1);
        self.kill().set_direct(test.map(|(ips, secs)| (ips, now + Duration::from_secs(secs.into()))))?;
        match on {
            Some(secs) => tracing::info!("a direct test may reach one server outside the tunnel for {secs} s"),
            None => tracing::info!("the direct test is off"),
        }
        Ok(())
    }

    pub async fn stop(&self) -> Status {
        self.end(SessionEvent::Stop).await
    }

    /// `stop`, with the kill switch's block left on.
    pub async fn hold(&self) -> Status {
        self.end(SessionEvent::GaveUp).await
    }

    async fn end(&self, ev: SessionEvent) -> Status {
        self.stopping.fetch_add(1, Ordering::SeqCst);
        self.starting.lock().unwrap_or_else(|e| e.into_inner()).cancel();
        let mut slot = self.session.lock().await;
        let had = slot.take();
        let stopped = had.is_some();
        if let Some(s) = had {
            self.teardown(s, false).await;
            self.set_status(Status::default());
        }
        // After the session's adapter is gone, so its traffic never leaves another way in between.
        let _ = self.kill_event(ev);
        self.stopping.fetch_sub(1, Ordering::SeqCst);
        if stopped && !cfg!(test) {
            // The next connect then doesn't wait for it.
            clear_device_ahead();
        }
        // Says so if the block couldn't be lifted.
        self.set_status(self.status());
        self.status()
    }

    /// The check a quick start skipped. A miss is tried again with the same Xray while the server still answers through
    /// Xray's own port, until AFTER_LIVE_GRACE after the check began: the first handshakes through a server after a cold
    /// start can take seconds, and a restart would make them slow again. The first check runs in full as before, and
    /// everything after it ends with the grace. A miss after that stops this session, unless another has replaced it
    /// meanwhile. `ovpn` is OpenVPN's adapter when OpenVPN carries the session, so a tunnel that passes nothing is told
    /// apart from a fault on this PC.
    fn check_after_start(self: &Arc<Self>, generation: u64, later: Later, probe: String, names: Vec<String>, ovpn: Option<&'static str>) -> tokio::task::JoinHandle<()> {
        let me = self.clone();
        tokio::spawn(async move {
            let t0 = std::time::Instant::now();
            let left = || AFTER_LIVE_GRACE.saturating_sub(t0.elapsed());
            let mut r = check_live(&later, &probe).await;
            let mut tries = 0u64;
            let checked = loop {
                let e = match r {
                    Ok(ms) => break Ok(ms),
                    Err(e) => e,
                };
                let text = format!("{e:#}");
                let firewall = text.contains(vpn_svc::proto::FIREWALL_BLOCKED);
                let local = match &later {
                    Later::Adapter(Some(l)) | Later::Full(l) => Some(l),
                    _ => None,
                };
                // verify() has just asked the server when it says it didn't answer.
                let server = match local {
                    Some(l) if !firewall && !left().is_zero() && !text.contains(SERVER_SILENT) => tokio::time::timeout(left(), server_answers(l, &probe)).await.unwrap_or(false),
                    _ => false,
                };
                if after_live_next(server, firewall, t0.elapsed()) == AfterLive::Fail {
                    break Err(e);
                }
                tracing::info!("VPN mode missed its check after going live, but the server answers through Xray, so it's checked again: {text}");
                // Windows keeps a failed lookup for a while, and would answer the next one from it.
                if text.contains(LOOKUPS_FAILED) {
                    flush_dns();
                }
                tries += 1;
                tokio::time::sleep(Duration::from_secs(tries.min(3)).min(left())).await;
                r = match tokio::time::timeout(left(), check_live(&later, &probe)).await {
                    Ok(r) => r,
                    Err(_) => break Err(e),
                };
            };
            let checked = match (checked, ovpn) {
                (Err(e), Some(adapter)) => Err(blame_openvpn(adapter, e).await),
                (c, _) => c,
            };
            match checked {
                Ok(ms) => {
                    let mut s = me.status();
                    if me.generation.load(std::sync::atomic::Ordering::Relaxed) == generation && s.running {
                        tracing::info!("VPN mode passed its check after going live, in {ms} ms");
                        s.verified_ms = Some(ms);
                        me.set_status(s);
                    }
                }
                Err(e) => {
                    let mut slot = me.session.lock().await;
                    if slot.as_ref().is_some_and(|s| s.generation == generation)
                        && let Some(mut s) = slot.take()
                    {
                        // Not aborted by teardown: this is that task.
                        s.check = None;
                        // The server may have moved, so the reconnect looks it up again.
                        crate::lookup::forget(&names);
                        me.teardown(s, false).await;
                        let _ = me.kill_event(SessionEvent::CheckFailed);
                        tracing::warn!("VPN mode failed its check after going live: {e:#}");
                        me.set_status(Status { error: Some(format!("{}: {e:#}", vpn_svc::proto::QUICK_CHECK_FAILED)), ..Default::default() });
                    }
                }
            }
        })
    }

    async fn teardown(&self, s: Session, replacing: bool) {
        s.monitor.abort();
        if let Some(c) = &s.check {
            c.abort();
        }
        let mut st = self.status();
        st.phase = Phase::Stopping;
        self.set_status(st);
        let t0 = std::time::Instant::now();
        s.engine.stop().await;
        tracing::info!("stopped the {} session in {} ms", if replacing { "previous" } else { "running" }, t0.elapsed().as_millis());
        // A replacing session keeps the journal: the new Xray sets the same settings again at once, and a start that
        // fails or is cancelled puts them back itself.
        if replacing {
            tracing::info!("VPN mode is off for the next server");
            return;
        }
        self.settle().await;
    }

    /// After a session's engine has stopped: waits for its adapter to go down, puts the settings back and clears
    /// the DNS cache of the tunnel's answers.
    async fn settle(&self) {
        // Windows takes the adapter down a moment after Xray exits. The settings go back once it's down, after 500 ms
        // at most.
        let t0 = std::time::Instant::now();
        while t0.elapsed() < Duration::from_millis(500) && netenv::adapters().unwrap_or_default().iter().any(|a| netenv::is_own(&a.name) && a.up) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.restore();
        flush_dns();
        tracing::info!("VPN mode is off after {} ms of settling", t0.elapsed().as_millis());
        let left = tokio::task::spawn_blocking(crate::readiness::leftovers).await.unwrap_or_default();
        if !left.is_empty() {
            tracing::warn!("after VPN mode ended, {}", left.join(", "));
        }
    }

    fn monitor(self: &Arc<Self>, engine: &Engine, generation: u64) -> tokio::task::JoinHandle<()> {
        let receivers = engine.subscribe();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<CoreEvent, broadcast::error::RecvError>>();
        for mut r in receivers {
            let tx = tx.clone();
            tokio::spawn(async move {
                loop {
                    let ev = r.recv().await;
                    let closed = matches!(ev, Err(broadcast::error::RecvError::Closed));
                    if tx.send(ev).is_err() || closed {
                        return;
                    }
                }
            });
        }
        drop(tx);
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                let Some(ev) = rx.recv().await else { return };
                match ev {
                    Ok(CoreEvent::Log(line)) => {
                        let _ = me.events.send(Event::Log { line });
                    }
                    Ok(CoreEvent::GaveUp { reason }) => {
                        me.gave_up(generation, reason).await;
                        return;
                    }
                    #[cfg(target_os = "linux")]
                    Ok(CoreEvent::Started { .. }) => {
                        tokio::task::spawn_blocking(crate::hostnet::hold_again);
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => return,
                }
            }
        })
    }

    async fn gave_up(&self, generation: u64, reason: String) {
        let mut slot = self.session.lock().await;
        if slot.as_ref().is_some_and(|s| s.generation == generation)
            && let Some(s) = slot.take()
        {
            // Not teardown(): it would abort this very task.
            if let Some(c) = &s.check {
                c.abort();
            }
            s.engine.stop().await;
            self.settle().await;
            let _ = self.kill_event(SessionEvent::GaveUp);
            tracing::warn!("Xray kept stopping, so VPN mode is off");
            self.set_status(Status { error: Some(format!("VPN mode turned off: {reason}")), ..Default::default() });
        }
    }

    fn kill(&self) -> std::sync::MutexGuard<'_, KillSwitch> {
        self.kill.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Passes a session event to the kill switch, and shows the result in lookups and the status.
    fn kill_event(&self, ev: SessionEvent) -> Result<()> {
        let (was, r, now) = {
            let mut k = self.kill();
            let was = k.engaged();
            let r = k.on(ev, std::time::Instant::now());
            (was, r, k.engaged())
        };
        crate::lookup::set_private(now);
        if was != now {
            tracing::info!("the kill switch is {}", if now { "on" } else { "off" });
            self.set_status(self.status());
        }
        r
    }

    /// The programs the kill switch lets through: this service, and the pinned Xray and OpenVPN, as staged in the data
    /// folder and as shipped in Program Files, where the engine runs its own tests from. Nothing outside those two
    /// places gets through, except the running service itself.
    fn kill_apps(&self) -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        for (version, _) in PINNED {
            candidates.push(self.source_cores.join(version).join(XRAY_FILE));
            if let Some(d) = &self.data {
                candidates.push(d.join("bin").join(version).join(XRAY_FILE));
            }
        }
        candidates.push(self.source_cores.join(openvpn::dir_name()).join(openvpn::PROGRAM));
        if let Some(d) = &self.data {
            candidates.push(d.join("bin").join(openvpn::dir_name()).join(openvpn::PROGRAM));
        }
        let mut roots: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
        roots.extend(self.data.clone());
        let mut apps = crate::killswitch::trusted_apps(&candidates, &roots);
        if let Ok(me) = std::env::current_exe() {
            apps.insert(0, me);
        }
        apps
    }

    /// Turns the kill switch on, changes it or turns it off for a Start, before anything else of the start runs. A
    /// refused or failed switch fails the start, and a running session stays as it is.
    async fn kill_for_start(&self, plan: &StartPlan) -> Result<()> {
        self.engage(plan.kill_switch, plan.interface.is_some()).await
    }

    async fn engage(&self, opts: Option<vpn_svc::proto::KillOptions>, chained: bool) -> Result<()> {
        if opts.is_some() {
            let other = tokio::task::spawn_blocking(|| netenv::adapters().ok().as_deref().and_then(netenv::other_vpn)).await.unwrap_or_default();
            if let Some(why) = crate::killswitch::refusal(chained, other.as_deref()) {
                bail!("{why}");
            }
        }
        self.engage_beside(opts).await
    }

    /// `engage`, also while another VPN is connected. Only for one that is about to go.
    async fn engage_beside(&self, opts: Option<vpn_svc::proto::KillOptions>) -> Result<()> {
        let Some(opts) = opts else {
            return self.kill_event(SessionEvent::Start(None));
        };
        let luids = tokio::task::spawn_blocking(own_luids).await.unwrap_or_default();
        // A running session's adapter is let through from the first filter on.
        if let Some(l) = luids {
            let r = self.kill().set_tunnels(l);
            if let Err(e) = r {
                tracing::warn!("the kill switch couldn't update its adapters: {e:#}");
            }
        }
        let apps = self.kill_apps();
        self.kill_event(SessionEvent::Start(Some(Engage { allow_lan: opts.allow_lan, apps }))).map_err(|e| anyhow::anyhow!("{}: {e:#}", vpn_svc::proto::KILL_SWITCH_FAILED))
    }

    /// Lets each new TunRay adapter through as Windows lists it. Xray makes a new one on every start and restart.
    fn refresh_tunnels(&self) {
        if !self.kill().engaged() {
            return;
        }
        let Some(luids) = own_luids() else { return };
        // Bound first: the guard must be gone before the arms lock again.
        let changed = self.kill().set_tunnels(luids);
        match changed {
            Ok(true) => tracing::info!("the kill switch lets {} TunRay adapter(s) through", self.kill().tunnels().len()),
            Ok(false) => {}
            Err(e) => tracing::warn!("the kill switch couldn't update its adapters: {e:#}"),
        }
    }

    /// Another tool that empties the firewall, such as a restart of the nftables service, takes TunRay's rules too.
    #[cfg(target_os = "linux")]
    fn restore_firewall(&self) {
        // Bound first: the guard must be gone before the arms run.
        let r = self.kill().restore_if_gone();
        match r {
            Ok(true) => tracing::warn!("something removed the kill switch's rules, so they were set again"),
            Ok(false) => {}
            Err(e) => tracing::warn!("the kill switch's rules are gone and couldn't be set again: {e:#}"),
        }
        if crate::hostnet::restore_if_gone() {
            tracing::warn!("something removed the leak guard's rules, so they were set again");
        }
    }

    /// Keeps the kill switch's adapters current, and ends the block once no client has had the pipe open for
    /// ENGINE_GRACE.
    async fn watch_kill(self: Arc<Self>) {
        #[cfg(target_os = "linux")]
        let mut looked = std::time::Instant::now();
        loop {
            #[cfg(target_os = "linux")]
            if looked.elapsed() >= Duration::from_secs(5) {
                looked = std::time::Instant::now();
                let me = self.clone();
                let _ = tokio::task::spawn_blocking(move || me.restore_firewall()).await;
            }
            let released = self.kill().release_if_engine_gone(std::time::Instant::now());
            if released {
                tracing::warn!("no TunRay app has had the service pipe open for {} s, so the kill switch is off", crate::killswitch::ENGINE_GRACE.as_secs());
                crate::lookup::set_private(false);
                self.set_status(self.status());
            }
            // Bound first: the guard must be gone before the arms run.
            let ended = self.kill().end_direct_if_due(std::time::Instant::now());
            match ended {
                Ok(true) => tracing::info!("the direct test's time is up"),
                Ok(false) => {}
                Err(e) => tracing::warn!("the direct test couldn't be ended: {e:#}"),
            }
            let engaged = self.kill().engaged();
            if engaged {
                let me = self.clone();
                let _ = tokio::task::spawn_blocking(move || me.refresh_tunnels()).await;
            }
            // Fast while an adapter may be coming up, so its traffic isn't held back for long. Slower while blocking
            // with no start under way, which can last hours.
            let s = self.status();
            let coming_up = s.phase == Phase::Starting || (s.running && self.kill().tunnels().is_empty());
            let wait = match (engaged, coming_up) {
                (false, _) => Duration::from_secs(1),
                (true, true) => Duration::from_millis(100),
                (true, false) => Duration::from_millis(500),
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// A client opened the service pipe. The kill switch ends once none has had it open for a while.
    pub fn client_joined(&self) {
        let now = std::time::Instant::now();
        self.kill().client_joined(now);
        let mut p = self.pipe.lock().unwrap_or_else(|e| e.into_inner());
        *p = (p.0 + 1, None);
    }

    pub fn client_left(&self) {
        let now = std::time::Instant::now();
        self.kill().client_left(now);
        let mut p = self.pipe.lock().unwrap_or_else(|e| e.into_inner());
        p.0 = p.0.saturating_sub(1);
        if p.0 == 0 {
            p.1 = Some(now);
        }
    }

    /// True once the app has been gone long enough that the service should stop, taking everything with it.
    pub fn idle_exit_due(&self, now: std::time::Instant) -> bool {
        let Some(since) = self.pipe.lock().unwrap_or_else(|e| e.into_inner()).1 else { return false };
        let busy = self.session.try_lock().map(|s| s.is_some()).unwrap_or(true) || self.kill().engaged();
        idle_long_enough(since, busy, now)
    }

    /// No app is connected, and nothing runs or blocks.
    #[cfg(unix)]
    pub fn unused(&self) -> bool {
        self.pipe.lock().unwrap_or_else(|e| e.into_inner()).1.is_some() && self.session.try_lock().is_ok_and(|s| s.is_none()) && !self.kill().engaged()
    }

    /// Starts the service at boot only while something could be left to put back.
    pub fn set_boot_start(&self, on: bool) {
        // Test builds never touch the installed service.
        if cfg!(test) || !AS_SERVICE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if let Err(e) = vpn_svc::scm::set_boot_start(on) {
            tracing::warn!("could not change when the service starts: {e:#}");
        }
    }

    /// Settings an earlier session changed are still not put back.
    #[cfg(windows)]
    pub fn needs_boot_recovery(&self) -> bool {
        self.journal().is_some_and(|j| !j.pending().is_empty())
    }

    fn stage_openvpn(&self, data: &Path) -> Result<PathBuf> {
        let _guard = self.staging.lock().unwrap_or_else(|e| e.into_inner());
        crate::ovpn::stage(&self.source_cores, data, copy_if_changed)
    }

    fn stage_core(&self, data: &Path) -> Result<PathBuf> {
        let _guard = self.staging.lock().unwrap_or_else(|e| e.into_inner());
        let root = data.join("bin");
        for (version, _) in PINNED {
            let src = self.source_cores.join(version);
            if !src.join(XRAY_FILE).exists() {
                continue;
            }
            let dst = root.join(version);
            std::fs::create_dir_all(&dst)?;
            copy_if_changed(&src.join(XRAY_FILE), &dst.join(XRAY_FILE))?;
            if cfg!(windows) {
                copy_if_changed(&src.join("wintun.dll"), &dst.join("wintun.dll")).context("wintun.dll is missing, so VPN mode cannot start")?;
            }
            let store = CoreStore::new(&root);
            let bin = store.verify(version)?;
            if cfg!(windows) {
                store.verify_wintun(version)?;
            }
            return Ok(bin);
        }
        bail!("No pinned Xray core was found next to the service")
    }

    /// `replacing`: a session ran until this start, so the daemon has a server to go back to.
    async fn bring_up(&self, plan: &StartPlan, replacing: bool, on_stage: crate::ovpn::OnStage) -> Result<(Engine, u32, Later, Vec<serde_json::Value>)> {
        if !self.elevated {
            bail!("VPN mode needs the TunRay service, which runs with administrator rights, and this copy of TunRay doesn't have it");
        }
        let Some(data) = self.data.clone() else {
            bail!("The service could not secure its data folder: {}", self.data_error.as_deref().unwrap_or("unknown error"));
        };
        if matches!(plan.profile.protocol, Protocol::OpenVpn { .. }) {
            return self.bring_up_openvpn(plan, &data, on_stage).await;
        }
        // Next to another VPN, or when the caller has a connection to keep if this fails, the adapter is checked
        // before going live. Otherwise VPN mode goes live once the server has answered, as other apps do at once.
        let alongside = plan.check_first || plan.interface.is_some() || tokio::task::spawn_blocking(|| netenv::adapters().ok().is_some_and(|a| netenv::other_vpn(&a).is_some())).await.unwrap_or(true);
        let check = match (plan.quick, alongside) {
            (true, _) => Check::Tunnel,
            (false, true) => Check::Full,
            (false, false) => Check::Server,
        };
        let retries = if replacing { AddRetries::Two } else { AddRetries::Patient };
        let (supervisor, local, base_rules, ms, held) = self.start_tun(plan, &data, None, &[], check, retries).await?;
        self.learn_ipv6(&plan.profile.id, &local);
        let later = match check {
            Check::Tunnel => Later::Full(local),
            Check::Server => Later::Adapter(Some(local)),
            Check::Full => Later::Nothing,
        };
        Ok((Engine::Xray(supervisor, held), ms, later, base_rules))
    }

    /// Xray with its TUN inbound. `proxy_interface` sends proxied traffic into another tunnel (OpenVPN's) instead of to
    /// a server, and `direct_ips` always leave through the real adapter (that tunnel's own server). With
    /// `Check::Tunnel` it returns once the adapter is up and addressed, without a traffic check, and the time is 0. The
    /// caller checks for another VPN first when `proxy_interface` is set. The host routes to a Hysteria2 server come
    /// back with Xray, and must outlive it.
    async fn start_tun(&self, plan: &StartPlan, data: &Path, proxy_interface: Option<&str>, direct_ips: &[String], check: Check, retries: AddRetries) -> Result<TunStart> {
        let known = self.no_ipv6.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let proven = self.ipv6_servers.lock().unwrap_or_else(|e| e.into_inner()).contains(&plan.profile.id);
        let skip = match known {
            Some(why) => Some(why),
            None if !proven => Some("this server hasn't reached an IPv6 site yet in this service run".to_string()),
            None => tokio::task::spawn_blocking(netenv::ipv6_unusable).await.unwrap_or(None),
        };
        if let Some(why) = &skip {
            tracing::info!("the VPN adapter gets no IPv6, because {why}. IPv6 outside it is blocked");
        }
        let ipv6 = skip.is_none();
        let e = match self.start_tun_once(plan, data, proxy_interface, direct_ips, check, ipv6, &AtomicBool::default()).await {
            Ok(started) => return Ok(started),
            Err(e) => e,
        };
        let failed_at = std::time::Instant::now();
        let first = format!("{e:#}");
        let refused = failed_add(&first);
        if !refused && !adapter_failed(&first) {
            return Err(e);
        }
        if ipv6 {
            tracing::warn!("VPN mode starts once more without IPv6 on its adapter, because with IPv6: {first}");
        } else {
            tracing::warn!("VPN mode starts once more after its adapter failed: {first}");
        }
        wait_failed_adapter_gone().await;
        let came_up = AtomicBool::default();
        let e = match self.start_tun_once(plan, data, proxy_interface, direct_ips, check, false, &came_up).await {
            Ok(started) => {
                if ipv6 && !refused {
                    self.remember_no_ipv6(&first);
                }
                return Ok(started);
            }
            Err(e) => e,
        };
        let second = format!("{e:#}");
        let refused_again = failed_add(&second);
        if !refused || !refused_again {
            if refused_again || adapter_failed(&second) {
                let retry = if ipv6 { "Without IPv6 on the adapter it failed too" } else { "A second try failed too" };
                bail!("{first}. {retry}: {second}");
            }
            // The adapter came up without IPv6, and this start failed later, on the server or its checks.
            if ipv6 && !refused && came_up.load(Ordering::Relaxed) {
                self.remember_no_ipv6(&first);
            }
            return Err(e);
        }

        for n in 0.. {
            let Some(delay) = failed_add_delay(n, failed_at.elapsed(), retries.budget()) else { break };
            tracing::warn!("Windows refused the VPN adapter (problem code 0x1F). The next retry starts after {} seconds and adapter cleanup", delay.as_secs());
            tokio::time::sleep(delay).await;
            wait_failed_adapter_gone().await;
            if failed_at.elapsed() > retries.budget() {
                break;
            }
            match self.start_tun_once(plan, data, proxy_interface, direct_ips, check, false, &AtomicBool::default()).await {
                Err(e) if failed_add(&format!("{e:#}")) => (),
                result => return result,
            }
        }
        if retries == AddRetries::Two {
            tracing::warn!("Windows refused the VPN adapter twice, so this start ends instead of waiting for it");
            bail!("{first}. Windows refused the VPN adapter twice. Try again in a minute.");
        }
        bail!(
            "{first}. Windows refused new VPN adapters for {} seconds, and other apps' tunnel adapters can fail the same way during that time. Try again in a minute.",
            failed_at.elapsed().as_secs()
        );
    }

    /// Asks an IPv6 address through the server in the background, and remembers a server that reaches it, so its next
    /// start gets IPv6 on the adapter. Any HTTP answer counts.
    fn learn_ipv6(&self, id: &str, local: &LocalInbound) {
        let known = self.ipv6_servers.clone();
        if known.lock().unwrap_or_else(|e| e.into_inner()).contains(id) {
            return;
        }
        // socks5, not socks5h: the probes are addresses, and sent as names the server would try to look them up.
        let (id, socks) = (id.to_string(), format!("socks5://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port));
        tokio::spawn(async move {
            if reaches_ipv6(&socks).await {
                tracing::info!("this server reaches IPv6 sites, so its next start gets IPv6 on the adapter");
                known.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
            } else {
                tracing::info!("this server didn't reach an IPv6 site, so the adapter stays without IPv6 for it");
            }
        });
    }

    fn remember_no_ipv6(&self, first: &str) {
        tracing::warn!("the VPN adapter came up without IPv6, so it gets none until the service restarts");
        *self.no_ipv6.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("a start with IPv6 failed earlier in this service run ({first})"));
    }

    /// One try of `start_tun`. `ipv6` gives the adapter its IPv6 address and routes. `came_up` is set once the adapter
    /// and its routes are ready.
    #[allow(clippy::too_many_arguments)]
    async fn start_tun_once(&self, plan: &StartPlan, data: &Path, proxy_interface: Option<&str>, direct_ips: &[String], check: Check, ipv6: bool, came_up: &AtomicBool) -> Result<TunStart> {
        if proxy_interface.is_none()
            && let Some(why) = tun_conflict(plan)
        {
            bail!("{why}");
        }
        if proxy_interface.is_none() {
            own_adapter_settled().await?;
        }
        let adapters = netenv::adapters()?;
        let t0 = std::time::Instant::now();
        let bin = self.stage_core(data)?;
        // Looked up before this session's adapter exists. A switch may have found it through the previous session's
        // tunnel already. Behind OpenVPN there's no server.
        // Behind an entry server, this PC connects to the entry only.
        let dialled = vpn_core::chain::dialled(&plan.profile);
        let server_ips = match proxy_interface {
            Some(_) => Vec::new(),
            None => server_addresses(&dialled.address).await?,
        };
        // Before Xray's routes exist, so Windows still names the real adapter as the way to the server. Not when
        // chaining: the other VPN carries Xray's connections there.
        let route_ips = match (proxy_interface, &plan.interface) {
            (None, None) if !on_local_network(&dialled.address) => server_routes(&dialled, &server_ips),
            _ => Vec::new(),
        };
        let mut held = Held {
            routes: None,
            #[cfg(not(windows))]
            guard: None,
        };
        held.routes = if route_ips.is_empty() {
            None
        } else {
            match crate::ovpn::HostRoutes::add(&data.join(ROUTES_DIR), &route_ips) {
                Ok(r) => {
                    tracing::info!("added host routes to the server's {} address(es) through the real adapter", route_ips.len());
                    Some(r)
                }
                Err(e) => {
                    tracing::warn!("the server's host routes couldn't be added, so its UDP traffic may loop into the adapter: {e:#}");
                    None
                }
            }
        };
        xray_device_clear().await?;
        let phys = physical(&adapters);
        let used: Vec<_> = adapters.iter().flat_map(|a| a.ipv4.clone()).collect();
        let subnet = netenv::pick_tun_subnet(&used).context("No free private subnet was found for the VPN adapter")?;

        let journal = Journal::new(data.join(JOURNAL_FILE));
        for a in &phys {
            for v6 in [false, true] {
                if WindowsOps.weak_host_send(a.luid, v6).is_ok() {
                    journal.remember_weak_host_send(&WindowsOps, a.luid, v6)?;
                }
            }
        }

        let ports = free_ports(2)?;
        let local = LocalInbound::loopback(ports[0], ports[1], Credentials::random());
        // Chaining through another VPN: Xray leaves through its adapter, LAN traffic through the physical one, and the
        // DNS leak block stays off so that VPN's own lookups keep working.
        let chained = plan.interface.is_some();
        let ctl = free_port_except(&ports).map(|port| Ctl { port, creds: Credentials::random() });
        let mut opts = TunOptions {
            subnet,
            block_leaks: !chained,
            outbound_interface: plan.interface.clone(),
            lan_interface: if chained { phys.first().map(|a| a.name.clone()) } else { None },
            metrics_port: ctl.as_ref().and_then(|c| free_port_except(&[ports[0], ports[1], c.port])),
            ctl,
            proxy_interface: proxy_interface.map(str::to_string),
            server_ips,
            fragment: plan.fragment.clone(),
            ipv6,
            ..Default::default()
        };
        // Behind OpenVPN, Xray's own sockets are pinned to the real adapter by name: OpenVPN's /1 routes would
        // otherwise make its tunnel look like the default way out.
        if proxy_interface.is_some() && opts.outbound_interface.is_none() {
            opts.outbound_interface = phys.first().map(|a| a.name.clone());
        }
        if let Some(ip) = plan.dns {
            opts.dns = vec![ip.to_string()];
        }
        if let Some(m) = plan.mtu {
            opts.mtu = m;
        }
        let mut profile = plan.profile.clone();
        if vpn_core::decoy::marked(&profile)
            && let Some(ip) = opts.server_ips.iter().find(|ip| ip.is_ipv4()).or(opts.server_ips.first())
        {
            profile = vpn_core::decoy::pin(&profile, *ip);
        }
        let mut cfg = tun_config(&profile, &local, &opts)?;
        // Xray's own log goes to stdout only, never to a file.
        cfg["log"] = json!({ "loglevel": "warning" });
        if !direct_ips.is_empty()
            && let Some(rules) = cfg["routing"]["rules"].as_array_mut()
        {
            rules.insert(0, json!({ "type": "field", "ip": direct_ips, "outboundTag": "direct" }));
        }
        let base_rules = cfg["routing"]["rules"].as_array().cloned().unwrap_or_default();
        if let Some(rules) = cfg["routing"]["rules"].as_array_mut() {
            rules.extend(plan.routing.xray_rules());
        }
        std::fs::write(data.join(CONFIG_FILE), serde_json::to_vec_pretty(&cfg)?)?;
        tracing::info!("core staged in {} ms{}", t0.elapsed().as_millis(), if chained { ", chained through another VPN" } else { "" });

        // Started straight away. `xray -test` only runs to explain a start that failed.
        self.made_adapter.store(true, std::sync::atomic::Ordering::Relaxed);
        let supervisor = match Supervisor::start(bin.clone(), cfg.clone(), SupervisorOptions { max_restarts: 3, ready_port: Some(local.socks_port), ..Default::default() }).await {
            Ok(s) => s,
            Err(e) => return Err(explain_start_failure(&bin, &cfg, e).await),
        };
        tracing::info!("Xray started at {} ms{}", t0.elapsed().as_millis(), if ipv6 { "" } else { ", without IPv6 on its adapter" });
        log_tun_lines(&supervisor);
        let watch = crate::readiness::XrayWatch::new(&supervisor);
        let skip: Vec<String> = direct_ips.iter().cloned().chain(route_ips.iter().map(|ip| ip.to_string())).collect();
        let tunnel = async {
            crate::readiness::wait_tunnel(subnet, &skip, ipv6, &watch).await?;
            came_up.store(true, Ordering::Relaxed);
            #[cfg(not(windows))]
            if !chained {
                let resolver = crate::hostnet::tunnel_resolver(subnet.0);
                held.guard = tokio::task::spawn_blocking(move || crate::hostnet::LeakGuard::hold(netenv::OWN_ADAPTER, resolver, !ipv6)).await.ok();
            }
            Ok(())
        };
        let core = supervisor.handle();
        let redial = vpn_core::warp::needs_redial(&plan.profile).then_some(&core);
        let checked = match check {
            Check::Tunnel => tunnel.await.map(|()| 0),
            Check::Server => server_and_tunnel(&local, &plan.probe, redial, tunnel).await,
            Check::Full => verify(&local, &plan.probe, redial, tunnel).await,
        };
        match checked {
            Ok(ms) => Ok((supervisor, local, base_rules, ms, held)),
            Err(e) => {
                supervisor.stop().await;
                drop(held);
                Err(e)
            }
        }
    }

    async fn bring_up_openvpn(&self, plan: &StartPlan, data: &Path, on_stage: crate::ovpn::OnStage) -> Result<(Engine, u32, Later, Vec<serde_json::Value>)> {
        let Protocol::OpenVpn { config, auth, needs_auth } = &plan.profile.protocol else { bail!("not an OpenVPN server") };
        if *needs_auth && auth.is_none() {
            bail!("This OpenVPN server needs a username and password");
        }
        own_adapter_settled().await?;
        let t0 = std::time::Instant::now();
        // wintun.dll is checked with the Xray core it ships with.
        let xray = self.stage_core(data)?;
        let wintun = xray.parent().context("The Xray core folder is missing")?.join("wintun.dll");
        let bin = self.stage_openvpn(data)?;
        remove_stale_adapters();
        let resolved = crate::ovpn::resolve_remotes(config).await;
        tracing::info!("OpenVPN staged in {} ms", t0.elapsed().as_millis());
        let pinned = match openvpn::pin_plan(config, &resolved) {
            Some((text, ips)) => Some((first_answer_on_top(text).await, ips)),
            None => None,
        };
        let creds = auth.as_ref().map(|a| (a.username.clone(), a.password.clone()));
        let work = data.join(OPENVPN_DIR);
        let ovpn = OvpnFiles { bin: &bin, wintun: &wintun, work: &work, config, creds: &creds, resolved: &resolved, pinned, on_stage: on_stage.clone() };
        // Another VPN that blocks Xray's adapter: OpenVPN runs on its own straight away, not after a fronted connect
        // that can't finish.
        match tun_conflict(plan) {
            Some(why) => tracing::warn!("{why} OpenVPN runs on its own without rules."),
            None => match self.fronted_openvpn(plan, data, &ovpn, t0).await {
                Ok(r) => return Ok(r),
                Err(NotFronted::Failed(e)) => return Err(e),
                Err(NotFronted::Alone(e)) => {
                    tracing::warn!("Xray couldn't sit in front of OpenVPN, so it runs on its own without rules: {e:#}");
                    wait_adapters_gone(Duration::from_secs(3)).await;
                    remove_stale_adapters();
                }
            },
        }
        // The VPN DNS setting (1.1.1.1 unless changed), the same resolver VPN mode uses with Xray.
        let dns = vec![plan.dns.map(|d| d.to_string()).unwrap_or_else(|| "1.1.1.1".into())];
        self.made_adapter.store(true, std::sync::atomic::Ordering::Relaxed);
        // Pinned, OpenVPN never looks a name up itself. Its lookups would go to the tunnel's resolver once the lookup
        // rule is in, which is often blocked before the tunnel is up.
        let (text, attempts) = match ovpn.pinned {
            Some((text, _)) => {
                let n = openvpn::remote_count(&text);
                (text, n)
            }
            None => (config.clone(), openvpn::attempts(config, &resolved)),
        };
        let run = crate::ovpn::start(&bin, &wintun, &work, &text, creds, crate::ovpn::Role::Alone(&dns), attempts, on_stage).await?;
        // Checked before going live, quick start or not: it takes a few milliseconds once OpenVPN has set its routes.
        if let Some(luid) = run.luid() {
            let skip: Vec<String> = run.remote_ip().into_iter().collect();
            if let Err(e) = crate::readiness::check_ovpn_routes(run.redirects_ipv4(), luid, &skip).await {
                run.stop().await;
                return Err(e);
            }
        }
        // Lookups settle while traffic is checked. A failed check ends the wait for them.
        let lookups = async {
            wait_for_lookups(&plan.probe).await;
            Ok::<(), anyhow::Error>(())
        };
        let traffic = async { if plan.quick { wait_adapter().await.map(|()| 0) } else { tcp_through_adapter(&dns).await.map_err(no_traffic) } };
        let checked = tokio::try_join!(lookups, traffic).map(|((), ms)| ms);
        match checked {
            Ok(ms) => Ok((Engine::OpenVpn(run), ms, if plan.quick { Later::Adapter(None) } else { Later::Nothing }, Vec::new())),
            Err(e) => {
                run.stop().await;
                Err(e)
            }
        }
    }

    /// OpenVPN with Xray's TUN in front. When every server can be pinned to an address and given a host route, both
    /// start together and Xray's adapter is ready by the time OpenVPN connects. Until then Xray sends nothing anywhere
    /// but the direct rules: its proxy way out is bound to OpenVPN's adapter, which has no address or route yet, and
    /// DNS outside the adapter is blocked. Otherwise Xray starts once OpenVPN is connected.
    ///
    /// The session goes live once both are up. The time returned is one round trip through OpenVPN's tunnel (0 for a
    /// quick start), and the full check runs after going live.
    async fn fronted_openvpn(&self, plan: &StartPlan, data: &Path, f: &OvpnFiles<'_>, t0: std::time::Instant) -> std::result::Result<(Engine, u32, Later, Vec<serde_json::Value>), NotFronted> {
        let pinned = f.pinned.clone().and_then(|(text, ips)| match crate::ovpn::HostRoutes::add(f.work, &ips.iter().map(|ip| std::net::IpAddr::V4(*ip)).collect::<Vec<_>>()) {
            Ok(routes) => Some((text, ips, routes)),
            Err(e) => {
                tracing::warn!("OpenVPN and Xray start one after the other: {e:#}");
                None
            }
        });
        let (run, mut xray, direct) = match pinned {
            Some((text, ips, routes)) => {
                tracing::info!("OpenVPN and Xray start together, with {} server address(es) pinned", ips.len());
                let direct: Vec<String> = ips.iter().map(|ip| format!("{ip}/32")).collect();
                let attempts = openvpn::remote_count(&text);
                let (bin, wintun, work, creds, on_stage) = (f.bin.to_path_buf(), f.wintun.to_path_buf(), f.work.to_path_buf(), f.creds.clone(), f.on_stage.clone());
                // Its own task, so creating its adapter and process doesn't hold up Xray. Dropping the set ends it.
                let mut set = tokio::task::JoinSet::new();
                self.made_adapter.store(true, std::sync::atomic::Ordering::Relaxed);
                set.spawn(async move {
                    let run = crate::ovpn::start(&bin, &wintun, &work, &text, creds, crate::ovpn::Role::Fronted, attempts, on_stage).await?;
                    tracing::info!("OpenVPN connected at {} ms", t0.elapsed().as_millis());
                    Ok(run)
                });
                let joined = |r: Option<std::result::Result<Result<crate::ovpn::OvpnRun>, tokio::task::JoinError>>| {
                    r.unwrap_or_else(|| Ok(Err(anyhow::anyhow!("OpenVPN's start was lost")))).map_err(anyhow::Error::from).and_then(|r| r)
                };
                // An OpenVPN that fails first (a refused password, a silent server) ends the wait for Xray's adapter.
                // Dropping that half-done start stops its Xray, and its adapter goes with it.
                let (ovpn, tun) = {
                    let tun = self.start_tun(plan, data, Some(netenv::OVPN_ADAPTER), &direct, Check::Tunnel, AddRetries::Two);
                    tokio::pin!(tun);
                    tokio::select! {
                        o = set.join_next() => match joined(o) {
                            Err(e) => (Err(e), Err(anyhow::anyhow!("not started"))),
                            Ok(run) => (Ok(run), xray_in_time(tun).await),
                        },
                        t = &mut tun => match t {
                            Ok(x) => (joined(set.join_next().await), Ok(x)),
                            // OpenVPN alone connects again from the start anyway, so its handshake isn't waited for.
                            Err(e) => {
                                set.abort_all();
                                while set.join_next().await.is_some() {}
                                crate::ovpn::clean_up_dropped(f.work).await;
                                drop(routes);
                                return Err(NotFronted::Alone(e));
                            }
                        },
                    }
                };
                match (ovpn, tun) {
                    (Err(e), tun) => {
                        if let Ok((s, ..)) = tun {
                            s.stop().await;
                        }
                        drop(routes);
                        return Err(NotFronted::Failed(e));
                    }
                    (Ok(run), Err(e)) => {
                        run.stop().await;
                        drop(routes);
                        return Err(NotFronted::Alone(e));
                    }
                    (Ok(mut run), Ok(xray)) => {
                        run.keep_host_routes(routes);
                        (run, xray, direct)
                    }
                }
            }
            None => {
                self.made_adapter.store(true, std::sync::atomic::Ordering::Relaxed);
                let run = crate::ovpn::start(f.bin, f.wintun, f.work, f.config, f.creds.clone(), crate::ovpn::Role::Fronted, openvpn::attempts(f.config, f.resolved), f.on_stage.clone())
                    .await
                    .map_err(NotFronted::Failed)?;
                tracing::info!("OpenVPN connected at {} ms", t0.elapsed().as_millis());
                // The server's address leaves through the real adapter even if OpenVPN's host route goes missing on a reconnect.
                let direct: Vec<String> = run.remote_ip().map(|ip| format!("{ip}/32")).into_iter().collect();
                match xray_in_time(self.start_tun(plan, data, Some(netenv::OVPN_ADAPTER), &direct, Check::Tunnel, AddRetries::Two)).await {
                    Ok(xray) => (run, xray, direct),
                    Err(e) => {
                        run.stop().await;
                        return Err(NotFronted::Alone(e));
                    }
                }
            }
        };
        // Xray picked its subnet before the server handed OpenVPN an address. In the rare case they overlap, Xray
        // starts again on a free one.
        if subnets_clash() {
            tracing::warn!("OpenVPN's address overlaps Xray's adapter, so Xray starts again on another subnet");
            xray.0.stop().await;
            wait_gone(netenv::OWN_ADAPTER).await;
            xray = match xray_in_time(self.start_tun(plan, data, Some(netenv::OVPN_ADAPTER), &direct, Check::Tunnel, AddRetries::Two)).await {
                Ok(x) => x,
                Err(e) => {
                    run.stop().await;
                    return Err(NotFronted::Alone(e));
                }
            };
        }
        let (supervisor, local, base_rules, _, held) = xray;
        let ms = if plan.quick {
            0
        } else {
            match tcp_from_adapter(netenv::OVPN_ADAPTER).await {
                Ok(ms) => ms,
                Err(e) => {
                    tracing::warn!("no quick round trip through OpenVPN ({e:#}), so the full check runs now");
                    match verify(&local, &plan.probe, None, async { Ok(()) }).await {
                        Ok(ms) => ms,
                        Err(e) => {
                            supervisor.stop().await;
                            run.stop().await;
                            return Err(NotFronted::Alone(e));
                        }
                    }
                }
            }
        };
        tracing::info!("Xray in front of OpenVPN at {} ms", t0.elapsed().as_millis());
        Ok((Engine::Fronted(supervisor, run, held), ms, Later::Full(local), base_rules))
    }

    pub async fn shutdown(&self) {
        self.stop().await;
    }
}

/// Xray with its TUN inbound, as `start_tun` brings it up: the local port of its check, the session's own rules, the
/// check's time and what the session holds.
type TunStart = (Supervisor, LocalInbound, Vec<serde_json::Value>, u32, Held);

/// What a start checks before VPN mode goes live.
#[derive(Clone, Copy)]
enum Check {
    /// The adapter is up and addressed.
    Tunnel,
    /// That, and the server answers through Xray.
    Server,
    /// That, and lookups and traffic pass through the adapter.
    Full,
}

/// What is checked once VPN mode is live.
enum Later {
    Nothing,
    /// Lookups and traffic through the adapter. The local port, when Xray runs, tells a slow start from a dead server.
    Adapter(Option<LocalInbound>),
    /// The server through this local port, then the adapter.
    Full(LocalInbound),
}

/// How long the check after going live keeps trying with the same Xray while the server answers through it.
const AFTER_LIVE_GRACE: Duration = Duration::from_secs(30);

/// What `verify` says when the server itself didn't answer through Xray's own port.
const SERVER_SILENT: &str = "The server did not answer through Xray";

/// What `lookups_through_adapter` says when the system resolver found nothing through the adapter.
const LOOKUPS_FAILED: &str = "DNS lookups through the VPN adapter failed";

/// One run of the check after going live.
async fn check_live(later: &Later, probe: &str) -> Result<u32> {
    match later {
        Later::Full(l) => verify(l, probe, None, async { Ok(()) }).await,
        _ => through_adapter(probe).await,
    }
}

#[derive(Debug, PartialEq)]
enum AfterLive {
    Retry,
    Fail,
}

/// What a missed check after going live does next. It's tried again only while the server answers through Xray's own
/// port and the grace lasts. A firewall that refuses won't change its mind, and a server that doesn't answer is dead.
fn after_live_next(server_answers: bool, firewall: bool, elapsed: Duration) -> AfterLive {
    if server_answers && !firewall && elapsed < AFTER_LIVE_GRACE { AfterLive::Retry } else { AfterLive::Fail }
}

/// The addresses and port of the server a running config dials.
fn server_of(cfg: &serde_json::Value) -> (Vec<std::net::IpAddr>, u16) {
    let o = &cfg["outbounds"][0];
    let s = [&o["settings"]["vnext"][0], &o["settings"]["servers"][0]].into_iter().find(|s| s.is_object()).unwrap_or(&serde_json::Value::Null);
    let port = s["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(0);
    let host = s["address"].as_str().unwrap_or_default();
    let ips = match host.trim_matches(['[', ']']).parse() {
        Ok(ip) => vec![ip],
        Err(_) => cfg["dns"]["hosts"][host].as_array().into_iter().flatten().filter_map(|ip| ip.as_str()?.parse().ok()).collect(),
    };
    (ips, port)
}

/// The user name, password and port of Xray's own SOCKS inbound.
fn socks_of(cfg: &serde_json::Value) -> (Option<String>, Option<String>, Option<u16>) {
    let i = cfg["inbounds"].as_array().into_iter().flatten().find(|i| i["tag"] == "in-socks").unwrap_or(&serde_json::Value::Null);
    let a = &i["settings"]["accounts"][0];
    let text = |v: &serde_json::Value| v.as_str().map(str::to_string);
    (text(&a["user"]), text(&a["pass"]), i["port"].as_u64().and_then(|p| u16::try_from(p).ok()))
}

/// Ends IPv6 connections from apps at once, so they fall back to IPv4.
fn no_ipv6_rule() -> serde_json::Value {
    json!({ "type": "field", "inboundTag": ["in-tun"], "ip": ["::/0"], "outboundTag": "block" })
}

/// How long a server gets to answer before the running session moves to it.
const SWAP_CHECK: Duration = Duration::from_millis(6500);

/// Asks the test address through a staged server, over the HTTP port, which nothing else in VPN mode uses.
async fn check_staged(core: &LiveHandle, staged: &Staged, cfg: &serde_json::Value, probe: &str) -> Result<u32> {
    core.try_staged(staged, "in-http").await?;
    let (Some(user), Some(pass), _) = socks_of(cfg) else { bail!("no local port") };
    let port = cfg["inbounds"].as_array().into_iter().flatten().find(|i| i["tag"] == "in-http").and_then(|i| i["port"].as_u64()).context("no local port")?;
    let url = format!("http://{user}:{pass}@127.0.0.1:{port}");
    match tokio::time::timeout(SWAP_CHECK, vpn_core::connect::verify_retry(&url, probe, 2, SWAP_CHECK)).await {
        Ok(Ok(ms)) => Ok(ms),
        Ok(Err(e)) => Err(anyhow::anyhow!("{}: {e:#}", vpn_svc::proto::SWAP_NO_ANSWER)),
        Err(_) => Err(anyhow::anyhow!("{}: no answer in time", vpn_svc::proto::SWAP_NO_ANSWER)),
    }
}

/// Whether the server answers through Xray's own SOCKS port right now. Two tries, each up to 8 s.
async fn server_answers(local: &LocalInbound, probe: &str) -> bool {
    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    vpn_core::connect::verify_retry(&socks, probe, 2, Duration::from_secs(8)).await.is_ok()
}

async fn retry<F, Fut>(times: u32, gap: Duration, mut f: F) -> Result<u32>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<u32>>,
{
    let mut last = None;
    for i in 0..times {
        match f().await {
            Ok(v) => return Ok(v),
            // A firewall refusing twice won't change its mind; waiting it out only delays the message.
            Err(e) if i >= 1 && format!("{e:#}").contains(vpn_svc::proto::FIREWALL_BLOCKED) => return Err(e),
            Err(e) => last = Some(e),
        }
        if i + 1 < times {
            tokio::time::sleep(gap).await;
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no attempts")))
}

/// The server through Xray's own SOCKS port, and lookups through it, alongside the adapter and route check. Returns
/// once both pass, with the server's time. The traffic check through the adapter runs after going live.
async fn server_and_tunnel(local: &LocalInbound, probe: &str, redial: Option<&LiveHandle>, tunnel: impl std::future::Future<Output = Result<()>>) -> Result<u32> {
    let server = server_check(local, probe, redial);
    tokio::pin!(server, tunnel);
    let (mut answered, mut up) = (None, false);
    loop {
        tokio::select! {
            r = &mut tunnel, if !up => match r {
                Ok(()) => match answered {
                    Some(ms) => return Ok(ms),
                    None => up = true,
                },
                // The server not answering explains the adapter failing too, and is the more useful message.
                Err(e) if answered.is_none() => {
                    return match server.await {
                        Err(s) if silent(&s) => Err(s),
                        _ => Err(e),
                    };
                }
                Err(e) => return Err(e),
            },
            r = &mut server, if answered.is_none() => match r {
                Ok(ms) if up => return Ok(ms),
                Ok(ms) => answered = Some(ms),
                Err(e) => return Err(e),
            },
        }
    }
}

/// First the server and lookups through Xray's own SOCKS port, then a plain request from the service, which
/// the new routes send through the TUN adapter. `tunnel` is the adapter and route check, which runs alongside the
/// server check and must pass before the request.
async fn verify(local: &LocalInbound, probe: &str, redial: Option<&LiveHandle>, tunnel: impl std::future::Future<Output = Result<()>>) -> Result<u32> {
    let server = server_check(local, probe, redial);
    let adapter = async {
        tunnel.await?;
        through_adapter(probe).await
    };
    tokio::pin!(server, adapter);
    let mut server_ok = false;
    loop {
        tokio::select! {
            r = &mut adapter => {
                return match r {
                    Ok(ms) => {
                        tracing::info!("traffic passed through the VPN adapter");
                        Ok(ms)
                    }
                    // The server not answering, or lookups through it failing, explain the adapter failing too, and are
                    // the more useful message.
                    Err(e) if !server_ok => match server.await {
                        Err(s) => Err(s),
                        Ok(_) => Err(e),
                    },
                    Err(e) => Err(e),
                };
            }
            r = &mut server, if !server_ok => match r {
                Ok(_) => server_ok = true,
                Err(e) => return Err(e),
            },
        }
    }
}

/// The server through Xray's own SOCKS port, and the test address's name looked up through Xray's own DNS, which is
/// what the adapter's lookups reach. Both run at once. An error from the server not answering carries `SERVER_SILENT`
/// and comes first, since it explains a failed lookup too. With `redial`, a server that stays silent is dialled afresh
/// a few times first, see `vpn_core::warp::needs_redial`.
async fn server_check(local: &LocalInbound, probe: &str, redial: Option<&LiveHandle>) -> Result<u32> {
    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    if let Some(core) = redial {
        for n in 1..=vpn_core::warp::REDIALS {
            match vpn_core::connect::verify_retry(&socks, probe, 3, vpn_core::warp::REDIAL_TIMEOUT).await {
                Ok(_) => break,
                Err(e) if n == vpn_core::warp::REDIALS => return Err(e.context(SERVER_SILENT)),
                Err(_) => {
                    tracing::info!("WARP didn't answer on connection {n}, so it's dialled again");
                    core.redial().await?;
                }
            }
        }
    }
    let (server, lookups) = tokio::join!(vpn_core::connect::verify_retry(&socks, probe, 3, Duration::from_secs(8)), server_lookups(local, probe));
    let ms = server.context(SERVER_SILENT)?;
    lookups?;
    Ok(ms)
}

/// IPv6 sites through the server, by address, so no lookup is involved. Two tries each, since a fresh Xray's first
/// handshake through the server can fail.
async fn reaches_ipv6(socks: &str) -> bool {
    let Ok(proxy) = reqwest::Proxy::all(socks) else { return false };
    // Cloudflare answers with a redirect to a name, and the answer itself is the proof.
    let Ok(client) = reqwest::Client::builder().proxy(proxy).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(6)).build() else { return false };
    for _ in 0..2 {
        for url in IPV6_PROBES {
            if client.get(*url).send().await.is_ok() {
                return true;
            }
        }
    }
    false
}

const IPV6_PROBES: &[&str] = &["http://[2606:4700:4700::1111]/", "http://[2001:4860:4860::8888]/"];

fn silent(e: &anyhow::Error) -> bool {
    format!("{e:#}").contains(SERVER_SILENT)
}

/// The test address's name looked up through Xray's own DNS, from its SOCKS port, as the adapter's lookups go. Xray
/// was just started, so the answer isn't cached and the lookup really goes through the server. Two tries, each a
/// little longer than Xray's own wait for its resolvers.
async fn server_lookups(local: &LocalInbound, probe: &str) -> Result<()> {
    let Some(host) = vpn_core::dnscheck::host_of(probe) else { return Ok(()) };
    let wait = Duration::from_millis(DNS_TIMEOUT_MS + 2000);
    let mut last = None;
    for _ in 0..2 {
        match vpn_core::dnscheck::lookup_tcp(local.socks_port, &local.creds, (DNS_CHECK_IP, 53), &host, wait).await {
            Ok(ms) => {
                tracing::info!("{host} was looked up through the server in {ms} ms");
                return Ok(());
            }
            Err(e) => last = Some(e),
        }
    }
    let e = last.unwrap_or_else(|| anyhow::anyhow!("no answer"));
    Err(e.context(format!("{} for {host}", vpn_svc::proto::SERVER_DNS_FAILED)))
}

/// OpenVPN reports ready before Windows has taken up the tunnel's resolver, and a request sent at once failed with "No
/// such host is known". This waits, up to 10 s, until the system resolver answers for the test address, and logs how
/// long that took. A resolver that never answers is left for the traffic check to report.
async fn wait_for_lookups(probe: &str) {
    let Some(host) = probe.split("://").nth(1).and_then(|r| r.split(['/', ':', '?']).next()).map(str::to_string) else { return };
    let t0 = std::time::Instant::now();
    let mut last = String::new();
    while t0.elapsed() < Duration::from_secs(10) {
        let h = host.clone();
        let ta = std::time::Instant::now();
        let r = tokio::task::spawn_blocking(move || std::net::ToSocketAddrs::to_socket_addrs(&(h.as_str(), 443))).await;
        if ta.elapsed() > Duration::from_millis(300) {
            tracing::info!(
                "a lookup through the tunnel took {} ms: {}",
                ta.elapsed().as_millis(),
                match &r {
                    Ok(Ok(_)) => "ok".to_string(),
                    Ok(Err(e)) => e.to_string(),
                    Err(e) => e.to_string(),
                }
            );
        }
        match r {
            Ok(Ok(a)) if a.len() > 0 => {
                tracing::info!("lookups through the tunnel work after {} ms", t0.elapsed().as_millis());
                return;
            }
            Ok(Err(e)) => last = e.to_string(),
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tracing::warn!("lookups through the tunnel still fail after 10 s: {last}");
}

/// For OpenVPN: TCP handshakes to the tunnel's resolver on port 443 and 53, which only succeed if traffic passes
/// through the adapter. The time is one round trip through the tunnel.
async fn tcp_through_adapter(dns: &[String]) -> Result<u32> {
    wait_adapter().await?;
    let host = dns.first().and_then(|d| d.parse::<std::net::IpAddr>().ok()).unwrap_or(std::net::IpAddr::from([1, 1, 1, 1]));
    let mut last = None;
    for attempt in 0..6 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        for port in [443u16, 53] {
            let t = std::time::Instant::now();
            match tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect((host, port))).await {
                Ok(Ok(_)) => {
                    tracing::info!("traffic passed through the VPN adapter");
                    return Ok(t.elapsed().as_millis() as u32);
                }
                Ok(Err(e)) if e.raw_os_error() == Some(10013) => {
                    return Err(anyhow::Error::from(e).context(vpn_svc::proto::FIREWALL_BLOCKED).context(vpn_svc::proto::ADAPTER_TRAFFIC_FAILED));
                }
                Ok(Err(e)) => last = Some(anyhow::Error::from(e)),
                Err(_) => last = Some(anyhow::anyhow!("no answer from {host}:{port} through the tunnel")),
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no answer through the tunnel")).context(vpn_svc::proto::ADAPTER_TRAFFIC_FAILED))
}

/// A new session makes adapters with the same names, and Wintun can't while Windows is still removing the old ones.
/// Windows keeps answers from before the switch: the ISP's, which in filtered networks point blocked sites at a
/// filter page that fails TLS (ERR_SSL_UNRECOGNIZED_NAME_ALERT), or the tunnel's after it's gone.
fn flush_dns() {
    #[cfg(windows)]
    flush_windows_dns();
    #[cfg(not(windows))]
    std::thread::spawn(crate::hostnet::flush_dns);
}

#[cfg(windows)]
fn flush_windows_dns() {
    let mut cmd = std::process::Command::new("ipconfig");
    cmd.arg("/flushdns").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
    if let Err(e) = cmd.spawn() {
        tracing::warn!("couldn't clear the DNS cache: {e}");
    }
}

/// Fails only when the TunRay adapter stays up: Windows takes it down a moment after the Xray of a session that just
/// ended or failed exits, and a start in that moment isn't a second copy of VPN mode.
async fn own_adapter_settled() -> Result<()> {
    let up = || netenv::adapters().map(|l| l.iter().any(|a| netenv::is_own(&a.name) && a.up));
    if !up()? {
        return Ok(());
    }
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if !up()? {
            tracing::info!("the previous adapter went down after {} ms", t0.elapsed().as_millis());
            return Ok(());
        }
    }
    bail!("The TunRay adapter is already up in another process, so VPN mode can't start twice")
}

/// The server's addresses when the profile names it by domain, looked up with Windows before the adapter exists.
/// Empty for an address. Two tries, since the first lookup after a previous session's DNS block lifts can fail.
async fn server_addresses(host: &str) -> Result<Vec<std::net::IpAddr>> {
    let host = host.trim_start_matches('[').trim_end_matches(']').to_string();
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(Vec::new());
    }
    if let Some(ips) = crate::lookup::remembered(&host) {
        return Ok(ips);
    }
    let mut last = String::new();
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        match crate::lookup::lookup(&host, Duration::from_secs(5)).await {
            Ok(ips) => return Ok(ips),
            Err(e) => last = e,
        }
    }
    bail!("{}: {host} ({last})", vpn_svc::proto::SERVER_LOOKUP_FAILED)
}

/// How long the next start waits for the adapter of a start that failed or was cancelled to go. Xray reuses an
/// adapter of the same name if one is still there, and a new one made just after such a failure hung for 15 s.
const FAILED_ADAPTER_LIMIT: Duration = Duration::from_secs(8);

/// How long Xray may still take to come up in front of OpenVPN once OpenVPN is connected.
const XRAY_BEHIND_OPENVPN: Duration = Duration::from_secs(15);

/// Xray's start in front of a connected OpenVPN, cut off after XRAY_BEHIND_OPENVPN: OpenVPN can run on its own instead.
async fn xray_in_time(start: impl std::future::Future<Output = Result<TunStart>>) -> Result<TunStart> {
    xray_within(XRAY_BEHIND_OPENVPN, start).await
}

async fn xray_within<T>(limit: Duration, start: impl std::future::Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(limit, start).await.unwrap_or_else(|_| Err(anyhow::anyhow!("Xray's VPN adapter wasn't ready {} s after OpenVPN connected", limit.as_secs())))
}

/// How long the hello to a pinned config's server addresses may take before OpenVPN starts.
const HELLO_LIMIT: Duration = Duration::from_millis(1500);

/// A pinned config with the server address that answered OpenVPN's hello first on top. Unchanged when none answered.
async fn first_answer_on_top(pinned: String) -> String {
    let count = openvpn::remote_count(&pinned);
    if count < 2 {
        return pinned;
    }
    let t0 = std::time::Instant::now();
    match crate::ovpn::first_to_answer(&pinned, HELLO_LIMIT).await {
        Some(i) => {
            tracing::info!("server address {} of {count} answered first, after {} ms, so OpenVPN tries it first", i + 1, t0.elapsed().as_millis());
            openvpn::put_first(&pinned, i)
        }
        None => {
            tracing::info!("no server address answered within {} ms, so OpenVPN tries them in the config's order", t0.elapsed().as_millis());
            pinned
        }
    }
}

async fn wait_adapters_gone(limit: Duration) {
    let t0 = std::time::Instant::now();
    let present = || async { tokio::task::spawn_blocking(|| netenv::adapters().unwrap_or_default().iter().any(|a| netenv::is_own(&a.name))).await.unwrap_or(false) };
    while t0.elapsed() < limit {
        if !present().await {
            if t0.elapsed() > Duration::from_millis(50) {
                tracing::info!("the old adapter was gone after {} ms", t0.elapsed().as_millis());
            }
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tracing::warn!("the old adapter was still there after {} s", limit.as_secs());
}

/// After an attempt whose Xray was stopped: waits for its adapter to go, and at least a second, before the next one.
async fn wait_failed_adapter_gone() {
    let t0 = std::time::Instant::now();
    while t0.elapsed() < FAILED_ADAPTER_LIMIT {
        let present = tokio::task::spawn_blocking(|| netenv::adapters().unwrap_or_default().iter().any(|a| a.name == netenv::OWN_ADAPTER)).await.unwrap_or(false);
        if !present {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    if let Some(left) = Duration::from_secs(1).checked_sub(t0.elapsed()) {
        tokio::time::sleep(left).await;
    }
    tracing::info!("waited {} ms for the failed attempt's adapter to go", t0.elapsed().as_millis());
}

/// Waits until Xray's adapter device from an earlier start is gone, then removes leftover and broken TunRay devices and
/// waits for that too. Xray makes the same device each time, so a new adapter made while the last one is still going
/// away, or just as it's removed, hung for 15 s or failed with problem code 0x1F. The device outlives the adapter
/// Windows lists by a few hundred milliseconds. OpenVPN's adapter is another device and isn't waited for.
async fn xray_device_clear() -> Result<()> {
    // A start right after a disconnect waits for the clearing that disconnect began.
    let _one = CLEARING.lock().await;
    if device_clear().await {
        bail!("{}. Restart Windows, then connect again", vpn_svc::proto::ADAPTER_NEEDS_RESTART);
    }
    Ok(())
}

static CLEARING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Clears Xray's adapter device in the background. The lock is taken here, so this can't run into a later start's
/// new adapter. If it's taken already, that clearing is enough.
fn clear_device_ahead() {
    if let Ok(one) = CLEARING.try_lock() {
        tokio::spawn(async move {
            device_clear().await;
            drop(one);
        });
    }
}

/// True when Xray's device can't be made again before Windows restarts.
async fn device_clear() -> bool {
    use crate::devnode::{DevState, XRAY_DEVICE, state};
    let t0 = std::time::Instant::now();
    let now = || async { tokio::task::spawn_blocking(|| state(XRAY_DEVICE)).await.unwrap_or(DevState::Absent) };
    let mut s = now().await;
    while matches!(s, DevState::Present(None)) && t0.elapsed() < XRAY_DEVICE_LIMIT {
        tokio::time::sleep(Duration::from_millis(20)).await;
        s = now().await;
    }
    let was = s;
    let gone_at = t0.elapsed();
    if tokio::task::spawn_blocking(remove_stale_adapters).await.unwrap_or(false) {
        // The removal may have taken the device after all. Only one that stays needs the restart.
        tokio::time::sleep(XRAY_DEVICE_SETTLE).await;
        if tokio::task::spawn_blocking(|| crate::devnode::waits_for_restart(XRAY_DEVICE)).await.unwrap_or(false) {
            return true;
        }
    }
    if was != DevState::Absent {
        // Removal finishes a moment after the call returns.
        let t1 = std::time::Instant::now();
        while now().await != DevState::Absent && t1.elapsed() < Duration::from_secs(2) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(XRAY_DEVICE_SETTLE).await;
    }
    if t0.elapsed() > Duration::from_millis(100) {
        tracing::info!("Xray's adapter device was {was:?} after {} ms, ready for a new adapter after {} ms", gone_at.as_millis(), t0.elapsed().as_millis());
    }
    false
}

/// How long a start waits for the last Xray's adapter device to go, and the pause after it's removed.
const XRAY_DEVICE_LIMIT: Duration = Duration::from_secs(5);
const XRAY_DEVICE_SETTLE: Duration = Duration::from_millis(200);

/// A failure of the adapter itself, which a start without IPv6 on the adapter may get past: it didn't come up, or
/// Xray's TUN setup failed or kept retrying. A server that doesn't answer is not one.
fn adapter_failed(text: &str) -> bool {
    !text.contains(vpn_svc::proto::ADAPTER_NEEDS_RESTART)
        && ["VPN adapter did not come up", "Interface configuration failed", "proxy/tun: unable to", "failed to start proxy", "Failed to setup adapter", "waiting for device query"]
            .iter()
            .any(|m| text.contains(m))
}

fn failed_add(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    !text.contains(&vpn_svc::proto::ADAPTER_NEEDS_RESTART.to_ascii_lowercase())
        && (text.contains("windows holds a broken tunray adapter device (problem code 0x1f)") || text.contains("failed to setup adapter (problem code: 0x1f, ntstatus: 0xc00002f0)"))
}

const FAILED_ADD_BUDGET: Duration = Duration::from_secs(180);

/// How long a start keeps trying while Windows refuses Xray's adapter (problem code 0x1F).
#[derive(Debug, Clone, Copy, PartialEq)]
enum AddRetries {
    /// A first connect, with nothing to go back to: until FAILED_ADD_BUDGET runs out.
    Patient,
    /// A switch, which has a server to go back to, or Xray in front of OpenVPN, which can run alone instead: the
    /// second try is the last.
    Two,
}

impl AddRetries {
    fn budget(self) -> Duration {
        match self {
            AddRetries::Patient => FAILED_ADD_BUDGET,
            AddRetries::Two => Duration::ZERO,
        }
    }
}

/// The pause before the next try after `n` retries, or None once it wouldn't fit in `budget`.
fn failed_add_delay(n: usize, elapsed: Duration, budget: Duration) -> Option<Duration> {
    let delay = Duration::from_secs(match n {
        0 => 5,
        1 => 15,
        _ => 30,
    });
    budget.checked_sub(delay).is_some_and(|room| elapsed <= room).then_some(delay)
}

async fn wait_adapter() -> Result<()> {
    wait_adapter_ready(false).await
}

/// Waits up to 15 s for Xray's adapter to be up, and with `addressed` for its IPv4 address too, which Xray sets after
/// its routes. Logs when the adapter was first listed and the slowest listing, so a slow start shows where it went.
async fn wait_adapter_ready(addressed: bool) -> Result<()> {
    let t0 = std::time::Instant::now();
    let mut listed = None;
    let mut slowest = Duration::ZERO;
    while t0.elapsed() < Duration::from_secs(15) {
        let t = std::time::Instant::now();
        let list = tokio::task::spawn_blocking(|| netenv::adapters().unwrap_or_default()).await.unwrap_or_default();
        slowest = slowest.max(t.elapsed());
        if let Some(a) = list.iter().find(|a| a.name == netenv::OWN_ADAPTER) {
            let at = *listed.get_or_insert(t0.elapsed());
            if a.up && (!addressed || !a.ipv4.is_empty()) {
                tracing::info!("the VPN adapter is up after {} ms (listed at {} ms, slowest listing {} ms)", t0.elapsed().as_millis(), at.as_millis(), slowest.as_millis());
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    match listed {
        Some(at) => bail!("Xray's VPN adapter did not come up (it was listed after {} ms)", at.as_millis()),
        None => bail!("Xray's VPN adapter did not come up"),
    }
}

/// Waits up to 3 s for one adapter to be gone.
async fn wait_gone(name: &str) {
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(3) && netenv::adapters().unwrap_or_default().iter().any(|a| a.name == name) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Copies Xray's lines about its adapter into svc.log for the first 30 s, to show what its setup waited on.
fn log_tun_lines(supervisor: &Supervisor) {
    let mut rx = supervisor.events.subscribe();
    tokio::spawn(async move {
        let t0 = std::time::Instant::now();
        while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_secs(30).saturating_sub(t0.elapsed()), rx.recv()).await {
            if let CoreEvent::Log(line) = ev
                && ["[tun]", "Interface configuration", "Failed to start", "Creating adapter", "wintun", "Wintun", "TunRay"].iter().any(|m| line.contains(m))
            {
                tracing::info!("xray at {} ms: {}", t0.elapsed().as_millis(), line.trim());
            }
        }
    });
}

/// One TCP handshake to a DoH resolver, sent from the address of OpenVPN's adapter (`OVPN_ADAPTER` behind Xray,
/// `OWN_ADAPTER` alone) so it can only leave through OpenVPN's tunnel. A real round trip, shown as the connect time
/// while the full check runs after going live. Port 443 only: Xray blocks port 53 outside its own adapter.
async fn tcp_from_adapter(adapter: &str) -> Result<u32> {
    let ip = netenv::adapters()?.into_iter().find(|a| a.name == adapter).and_then(|a| a.ipv4.first().map(|(ip, _)| *ip)).context(OVPN_NO_ADDRESS)?;
    let r = first_handshake(ip, &[std::net::Ipv4Addr::new(1, 1, 1, 1), std::net::Ipv4Addr::new(8, 8, 8, 8)], 443, Duration::from_secs(3)).await;
    if r.is_ok() {
        tracing::info!("traffic passed through OpenVPN's tunnel");
    }
    r
}

const OVPN_NO_ADDRESS: &str = "OpenVPN's adapter has no address";

/// Whether Windows reported a firewall (WSAEACCES) in an error. Then this PC is in the way, not the server.
fn refused_here(e: &anyhow::Error) -> bool {
    let text = format!("{e:#}");
    text.contains(vpn_svc::proto::FIREWALL_BLOCKED) || text.contains("os error 10013")
}

/// Whether a handshake got a refusal back (WSAECONNREFUSED) or Windows had no route for it (WSAENETUNREACH). Something
/// answered in the first case and nothing left in the second, so neither shows a tunnel that passes nothing.
fn not_silent(e: &anyhow::Error) -> bool {
    let text = format!("{e:#}");
    text.contains("os error 10061") || text.contains("os error 10051")
}

/// A TCP handshake through OpenVPN's tunnel that failed after Windows' routes were found to lead into it: the server
/// took the sign-in and passes nothing. Other failures, a firewall's refusal, a refusal or missing route from
/// `not_silent` or an adapter that isn't up, stay as they are, and they keep the markers that say the fault is on this PC.
fn no_traffic(e: anyhow::Error) -> anyhow::Error {
    if refused_here(&e) || not_silent(&e) || !format!("{e:#}").contains(vpn_svc::proto::ADAPTER_TRAFFIC_FAILED) {
        return e;
    }
    anyhow::anyhow!("{}: {}", vpn_svc::proto::OVPN_NO_TRAFFIC, e.root_cause())
}

/// A check through an OpenVPN session that failed after going live, told apart with one handshake from the tunnel's own
/// address. Without an answer there either, the server passes nothing. With one, the tunnel works and the check's own
/// error stays, so a fault on this PC isn't blamed on the server.
async fn blame_openvpn(adapter: &str, e: anyhow::Error) -> anyhow::Error {
    if refused_here(&e) {
        return e;
    }
    match tcp_from_adapter(adapter).await {
        Ok(_) => e,
        // Gone or unaddressed, the adapter says nothing about the server.
        Err(raw) if refused_here(&raw) || not_silent(&raw) || format!("{raw:#}").contains(OVPN_NO_ADDRESS) => e,
        Err(raw) => {
            tracing::warn!("the check through OpenVPN failed ({e:#}), and a handshake from its tunnel's address got no answer either ({raw:#})");
            anyhow::anyhow!("{}: {}", vpn_svc::proto::OVPN_NO_TRAFFIC, raw.root_cause())
        }
    }
}

/// TCP handshakes from `from` to every host at once. The first to finish wins, with its time. All share one timeout.
async fn first_handshake(from: std::net::Ipv4Addr, hosts: &[std::net::Ipv4Addr], port: u16, timeout: Duration) -> Result<u32> {
    let mut set = tokio::task::JoinSet::new();
    for &host in hosts {
        set.spawn(async move {
            let socket = tokio::net::TcpSocket::new_v4()?;
            socket.bind((from, 0).into())?;
            let t = std::time::Instant::now();
            socket.connect((host, port).into()).await.with_context(|| format!("{host}:{port}"))?;
            Ok::<u32, anyhow::Error>(t.elapsed().as_millis() as u32)
        });
    }
    let mut last = None;
    let raced = tokio::time::timeout(timeout, async {
        while let Some(r) = set.join_next().await {
            match r {
                Ok(Ok(ms)) => return Some(ms),
                Ok(Err(e)) => last = Some(e),
                Err(e) => last = Some(e.into()),
            }
        }
        None
    })
    .await;
    match raced {
        Ok(Some(ms)) => Ok(ms),
        Ok(None) => Err(last.unwrap_or_else(|| anyhow::anyhow!("no answer through the tunnel"))),
        Err(_) => Err(anyhow::anyhow!("no answer on port {port} through the tunnel within {} s", timeout.as_secs())),
    }
}

async fn through_adapter(probe: &str) -> Result<u32> {
    wait_adapter().await?;
    lookups_through_adapter(probe).await.context(vpn_svc::proto::ADAPTER_TRAFFIC_FAILED)?;
    let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(6)).build()?;
    retry(4, Duration::from_millis(500), || {
        let client = client.clone();
        async move {
            let start = std::time::Instant::now();
            let r = client.get(probe).send().await.map_err(|e| {
                let e = anyhow::Error::from(e);
                // WSAEACCES: a firewall, usually another VPN's kill switch, refuses connections from this adapter.
                if format!("{e:#}").contains("os error 10013") { e.context(vpn_svc::proto::FIREWALL_BLOCKED) } else { e }
            })?;
            if !r.status().is_success() {
                bail!("the probe returned HTTP {}", r.status().as_u16());
            }
            Ok(start.elapsed().as_millis() as u32)
        }
    })
    .await
    .context(vpn_svc::proto::ADAPTER_TRAFFIC_FAILED)
}

/// The probe's name looked up with the system resolver, which the adapter's DNS now answers. A failure here is
/// reported as a lookup failure, apart from traffic that fails after the name is known. Up to 6 s, like one request.
async fn lookups_through_adapter(probe: &str) -> Result<()> {
    let Some(host) = probe.split("://").nth(1).and_then(|r| r.split(['/', ':', '?']).next()).map(str::to_string) else { return Ok(()) };
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(());
    }
    let t0 = std::time::Instant::now();
    let mut last = String::from("no answer");
    while t0.elapsed() < Duration::from_secs(6) {
        let h = host.clone();
        match tokio::task::spawn_blocking(move || std::net::ToSocketAddrs::to_socket_addrs(&(h.as_str(), 443)).map(|a| a.count())).await {
            Ok(Ok(n)) if n > 0 => {
                if t0.elapsed() > Duration::from_millis(300) {
                    tracing::info!("lookups through the VPN adapter work after {} ms", t0.elapsed().as_millis());
                }
                return Ok(());
            }
            Ok(Ok(_)) => last = String::from("an empty answer"),
            Ok(Err(e)) => last = e.to_string(),
            Err(e) => last = e.to_string(),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    bail!("{LOOKUPS_FAILED} for {host}: {last}")
}

/// Removes TunRay's adapter devices left from an earlier session: ones Windows keeps, disconnected, after Xray closes
/// the adapter, and broken ones an Xray stopped while Wintun was still creating its adapter leaves. Reviving the first
/// kind on Windows 10 can sit in an error state for about 15 s before Wintun gives up and creates a new one. With the
/// second kind still there, a new adapter of the same name hangs for 15 s and then fails. A healthy device is left.
/// True when Xray's own device waits for Windows to restart.
fn remove_stale_adapters() -> bool {
    let t0 = std::time::Instant::now();
    let found = crate::devnode::sweep(true);
    if found.removed > 0 {
        let broken = found.broken.map(|p| format!(", one of them broken (problem code {p:#x})")).unwrap_or_default();
        tracing::info!("removed {} leftover adapter device(s){broken} in {} ms", found.removed, t0.elapsed().as_millis());
    }
    for s in &found.stuck {
        let problem = s.problem.map(|p| format!("problem code {p:#x}")).unwrap_or_else(|| "not present".into());
        let restart = if s.needs_restart { ", and Windows holds it until it restarts" } else { "" };
        tracing::warn!("the TunRay adapter device {} ({problem}) couldn't be removed{restart}", s.id);
    }
    found.xray_needs_restart()
}

#[cfg(test)]
mod tests {
    use super::{AFTER_LIVE_GRACE, AddRetries, AfterLive, adapter_failed, after_live_next, failed_add, failed_add_delay, idle_long_enough, same_subnet};
    use std::time::Duration;

    #[tokio::test]
    async fn xray_behind_openvpn_is_cut_off_at_its_limit() {
        let t0 = std::time::Instant::now();
        let late = super::xray_within(Duration::from_millis(30), std::future::pending::<anyhow::Result<u8>>()).await;
        assert!(late.unwrap_err().to_string().contains("wasn't ready"));
        assert!(t0.elapsed() < Duration::from_secs(2));
        assert_eq!(super::xray_within(Duration::from_millis(30), async { Ok(7u8) }).await.unwrap(), 7);
        assert!(super::xray_within(Duration::from_millis(30), async { Err::<u8, _>(anyhow::anyhow!("no adapter")) }).await.unwrap_err().to_string().contains("no adapter"));
    }

    #[tokio::test]
    async fn a_stop_never_shows_as_blocked() {
        use crate::killswitch::{Accept, Engage, KillSwitch, SessionEvent};
        use std::sync::atomic::Ordering;
        let dir = std::env::temp_dir().join(format!("tunray-svc-stop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = super::Controller::new(Ok(dir.clone()));
        *c.kill() = KillSwitch::new(Box::new(Accept));
        c.kill().on(SessionEvent::Start(Some(Engage { allow_lan: false, apps: Vec::new() })), std::time::Instant::now()).unwrap();
        // A session that ended by itself leaves the block, and says so.
        c.set_status(super::Status::default());
        assert!(c.status().blocking);
        // The same status while a Stop runs doesn't.
        c.stopping.fetch_add(1, Ordering::SeqCst);
        c.set_status(super::Status { profile: Some("x".into()), ..Default::default() });
        assert!(!c.status().blocking);
        c.stopping.fetch_sub(1, Ordering::SeqCst);
        c.set_status(super::Status::default());
        let mut events = c.events.subscribe();
        assert!(!c.stop().await.blocking);
        while let Ok(super::Event::Status { status }) = events.try_recv() {
            assert!(!status.blocking);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_block_holds_without_a_session_until_a_stop() {
        use crate::killswitch::{Accept, KillSwitch};
        let dir = std::env::temp_dir().join(format!("tunray-svc-hold-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = super::Controller::new(Ok(dir.clone()));
        *c.kill() = KillSwitch::new(Box::new(Accept));
        match c.set_kill_switch(Some(vpn_svc::proto::KillOptions { allow_lan: true })).await {
            Ok(st) => {
                assert!(st.blocking && !st.running);
                assert!(c.set_kill_switch(None).await.is_err(), "only a Stop lifts it");
                assert!(c.hold().await.blocking && c.status().blocking);
                assert!(!c.stop().await.blocking);
            }
            // Another VPN on the computer that runs the test.
            Err(e) => assert!(e.to_string().contains(vpn_svc::proto::KILL_SWITCH_OTHER_VPN), "{e:#}"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_service_stops_soon_after_the_app_and_later_with_a_session_running() {
        let t = std::time::Instant::now();
        assert!(!idle_long_enough(t, false, t + Duration::from_secs(9)));
        assert!(idle_long_enough(t, false, t + Duration::from_secs(10)));
        // A crashed engine gets the kill switch's grace to come back and take the session over.
        assert!(!idle_long_enough(t, true, t + Duration::from_secs(34)));
        assert!(idle_long_enough(t, true, t + Duration::from_secs(35)));
        assert!(Duration::from_secs(35) > crate::killswitch::ENGINE_GRACE);
        // The first check, set in the future when the service starts, waits for it.
        assert!(!idle_long_enough(t + Duration::from_secs(20), false, t + Duration::from_secs(25)));
    }

    #[test]
    fn a_missed_check_after_going_live_is_retried_only_while_the_server_answers() {
        // A cold start: the server answers through Xray, so the same Xray is checked again.
        assert_eq!(after_live_next(true, false, Duration::from_secs(8)), AfterLive::Retry);
        // A dead server fails at once.
        assert_eq!(after_live_next(false, false, Duration::from_secs(8)), AfterLive::Fail);
        // A firewall that refuses won't change its mind.
        assert_eq!(after_live_next(true, true, Duration::from_secs(2)), AfterLive::Fail);
        // The grace runs out.
        assert_eq!(after_live_next(true, false, AFTER_LIVE_GRACE), AfterLive::Fail);
        assert_eq!(after_live_next(true, false, AFTER_LIVE_GRACE - Duration::from_millis(1)), AfterLive::Retry);
    }

    #[tokio::test]
    async fn the_first_handshake_wins_and_a_silent_host_waits_once() {
        let open = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = open.local_addr().unwrap().port();
        let lo = std::net::Ipv4Addr::LOCALHOST;
        // 192.0.2.1 (TEST-NET-1) can't be reached from loopback, and its failure doesn't end the race.
        let t0 = std::time::Instant::now();
        assert!(super::first_handshake(lo, &[std::net::Ipv4Addr::new(192, 0, 2, 1), lo], port, std::time::Duration::from_secs(2)).await.is_ok());
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        drop(open);
    }

    #[test]
    fn only_adapter_failures_start_again() {
        for text in [
            "Xray's VPN adapter did not come up: it got its IPv4 address but not its IPv6 address within 4000 ms",
            "Xray's VPN adapter did not come up: Xray stopped while setting it up",
            "Xray did not open port 54041 within 24000 ms, because its VPN adapter did not come up: Wintun was still creating it. Xray said: Using existing driver 0.14 | Creating adapter",
            "Xray stopped while starting (exit code: 0xffffffff). Xray said: Failed to start: main: failed to start server > app/proxyman/inbound: failed to start proxy > proxy/tun: unable to set ips > The parameter is incorrect.",
            "Xray stopped while starting (exit code: 0xffffffff). Xray said: Failed to start: main: failed to start server > app/proxyman/inbound: failed to start proxy > Element not found.",
            "Xray stopped while starting (exit code: 0xffffffff). Xray said: Timed out waiting for device query: The wait operation timed out. (Code 0x00000102) | Failed to setup adapter (problem code: 0x1F, ntstatus: 0xC00002F0): The system cannot find the file specified. (Code 0x00000002)",
            "Xray's VPN adapter did not come up: Windows holds a broken TunRay adapter device (problem code 0x1f)",
        ] {
            assert!(adapter_failed(text), "{text}");
        }
        for text in [
            "Xray did not open port 54041 within 8000 ms, because another app (process 77) listens on it",
            "The server did not answer through the tunnel",
            "Windows would send traffic for 1.1.1.1 past the VPN adapter, through Ethernet. Another app's routes are more specific than TunRay's, so VPN mode would not carry that traffic",
        ] {
            assert!(!adapter_failed(text), "{text}");
        }
    }

    #[test]
    fn only_windows_refusing_to_add_the_adapter_gets_extra_retries() {
        for text in [
            "Xray's VPN adapter did not come up: WINDOWS holds a broken TunRay adapter device (problem code 0x1F). Xray said: Creating adapter",
            "Failed to SETUP adapter (problem code: 0X1f, NTStatus: 0xc00002F0): The system cannot find the file specified.",
        ] {
            assert!(failed_add(text), "{text}");
        }
        for text in [
            "Xray's VPN adapter did not come up: it got its IPv4 address but not its IPv6 address within 4000 ms",
            "Xray's VPN adapter did not come up: Xray stopped while setting it up",
            "Xray did not open port 54041 within 24000 ms, because its VPN adapter did not come up: Wintun was still creating it. Xray said: Using existing driver 0.14 | Creating adapter",
            "Interface configuration failed",
            "Failed to setup adapter (problem code: 0x1E, ntstatus: 0xC00002F0)",
        ] {
            assert!(!failed_add(text), "{text}");
        }
    }

    #[test]
    fn adapter_add_retries_back_off_within_three_minutes() {
        let first = AddRetries::Patient.budget();
        for (n, secs) in [5, 15, 30, 30].into_iter().enumerate() {
            assert_eq!(failed_add_delay(n, Duration::from_secs(40), first), Some(Duration::from_secs(secs)));
        }
        assert_eq!(failed_add_delay(3, Duration::from_secs(150), first), Some(Duration::from_secs(30)));
        assert_eq!(failed_add_delay(3, Duration::from_millis(150_001), first), None);
        assert_eq!(failed_add_delay(0, Duration::from_secs(181), first), None);
    }

    #[test]
    fn a_switch_stops_after_the_second_adapter_try() {
        let two = AddRetries::Two.budget();
        for n in 0..4 {
            assert_eq!(failed_add_delay(n, Duration::ZERO, two), None);
        }
        assert!(AddRetries::Patient.budget() > Duration::from_secs(150));
    }

    #[test]
    fn an_adapter_that_waits_for_a_restart_is_not_retried() {
        let text =
            format!("{}. Xray's VPN adapter waits for it (problem code 0xe). Xray said: Failed to setup adapter (problem code: 0x1F, ntstatus: 0xC00002F0)", vpn_svc::proto::ADAPTER_NEEDS_RESTART);
        assert!(!failed_add(&text));
        assert!(!adapter_failed(&text));
    }

    #[test]
    fn a_tunnel_that_passes_nothing_is_the_servers_fault() {
        use vpn_svc::proto::{ADAPTER_TRAFFIC_FAILED, FIREWALL_BLOCKED, OVPN_NO_TRAFFIC};
        // tcp_through_adapter's errors, as it builds them.
        let silent = anyhow::anyhow!("no answer from 1.1.1.1:53 through the tunnel").context(ADAPTER_TRAFFIC_FAILED);
        let e = format!("{:#}", super::no_traffic(silent));
        assert_eq!(e, format!("{OVPN_NO_TRAFFIC}: no answer from 1.1.1.1:53 through the tunnel"));
        // No marker of a fault on this PC is left in it.
        assert!(!e.contains(ADAPTER_TRAFFIC_FAILED), "{e}");
        let refused = anyhow::Error::from(std::io::Error::from_raw_os_error(10013)).context(FIREWALL_BLOCKED).context(ADAPTER_TRAFFIC_FAILED);
        let e = format!("{:#}", super::no_traffic(refused));
        assert!(e.contains(FIREWALL_BLOCKED) && !e.contains(OVPN_NO_TRAFFIC), "{e}");
        // A refusal came back through the tunnel, and a missing route never reached it.
        for code in [10061, 10051] {
            let answered = anyhow::Error::from(std::io::Error::from_raw_os_error(code)).context("1.1.1.1:53").context(ADAPTER_TRAFFIC_FAILED);
            let e = format!("{:#}", super::no_traffic(answered));
            assert!(e.starts_with(ADAPTER_TRAFFIC_FAILED) && !e.contains(OVPN_NO_TRAFFIC), "{e}");
        }
        // An adapter that never came up isn't the tunnel passing nothing.
        let down = anyhow::anyhow!("Xray's VPN adapter did not come up");
        assert_eq!(format!("{:#}", super::no_traffic(down)), "Xray's VPN adapter did not come up");
    }

    #[tokio::test]
    async fn a_check_through_openvpn_keeps_its_error_unless_the_tunnel_is_silent() {
        use vpn_svc::proto::{FIREWALL_BLOCKED, OVPN_NO_TRAFFIC};
        // A firewall's refusal is kept without another handshake.
        let e = anyhow::anyhow!("os error 10013").context(FIREWALL_BLOCKED);
        let kept = format!("{:#}", super::blame_openvpn(vpn_core::netenv::OVPN_ADAPTER, e).await);
        assert!(kept.starts_with(FIREWALL_BLOCKED), "{kept}");
        // An adapter that isn't there says nothing about the server. Only reads the adapter list.
        let e = anyhow::anyhow!("The server did not answer through Xray");
        let kept = format!("{:#}", super::blame_openvpn("TunRay test adapter that doesn't exist", e).await);
        assert_eq!(kept, "The server did not answer through Xray");
        assert!(!kept.contains(OVPN_NO_TRAFFIC));
    }

    #[test]
    fn subnets_overlap_by_the_shorter_prefix() {
        let n = |s: &str, p: u8| (s.parse::<std::net::Ipv4Addr>().unwrap(), p);
        assert!(same_subnet(n("172.19.0.1", 30), n("172.19.0.6", 24)));
        assert!(!same_subnet(n("172.19.0.1", 30), n("172.19.0.6", 30)));
        assert!(!same_subnet(n("172.19.0.1", 30), n("10.8.0.6", 24)));
        assert!(same_subnet(n("10.8.0.1", 0), n("172.19.0.1", 30)));
    }
}
