//! Starts and stops VPN mode: conflict check, journal, Xray with its TUN inbound, and the
//! reachability check through the tunnel.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::json;
use tokio::sync::{Mutex, broadcast};
use vpn_core::journal::{Journal, SystemOps, WindowsOps};
use vpn_core::model::Protocol;
use vpn_core::netenv;
use vpn_core::xray::config::{Credentials, LocalInbound, TunOptions, tun_config};
use vpn_core::xray::core::{CoreStore, PINNED, config_check, sha256_cached};
use vpn_core::xray::process::{CoreEvent, Supervisor, SupervisorOptions, free_port_except, free_ports};
use vpn_svc::proto::{Event, Phase, StartPlan, Status};

const CONFIG_FILE: &str = "xray-config.json";
const JOURNAL_FILE: &str = "vpn.journal.json";
const OPENVPN_DIR: &str = "openvpn";

/// What carries VPN mode: Xray with its TUN inbound, or OpenVPN on TunRay's Wintun adapter.
enum Engine {
    Xray(Supervisor),
    OpenVpn(crate::ovpn::OvpnRun),
    /// OpenVPN's tunnel with Xray's TUN in front, so rules, lookups and the activity list work as with any server.
    Fronted(Supervisor, crate::ovpn::OvpnRun),
}

impl Engine {
    fn subscribe(&self) -> Vec<broadcast::Receiver<CoreEvent>> {
        match self {
            Engine::Xray(s) => vec![s.events.subscribe()],
            Engine::OpenVpn(o) => vec![o.events.subscribe()],
            Engine::Fronted(s, o) => vec![s.events.subscribe(), o.events.subscribe()],
        }
    }

    fn xray(&self) -> Option<&Supervisor> {
        match self {
            Engine::Xray(s) | Engine::Fronted(s, _) => Some(s),
            Engine::OpenVpn(_) => None,
        }
    }

    async fn stop(self) {
        match self {
            Engine::Xray(s) => s.stop().await,
            Engine::OpenVpn(o) => o.stop().await,
            // Xray's adapter and routes go first, so traffic never falls back to the real adapter in between.
            Engine::Fronted(s, o) => {
                s.stop().await;
                o.stop().await;
            }
        }
    }
}

struct Session {
    generation: u64,
    engine: Engine,
    monitor: tokio::task::JoinHandle<()>,
    /// The session's own rules (DNS, local network), which come before the user's.
    base_rules: Vec<serde_json::Value>,
}

pub struct Controller {
    pub elevated: bool,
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
    pub events: broadcast::Sender<Event>,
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
            events,
        });
        c.recover();
        // Copying and hashing the cores takes about half a second the first time. Doing it now lets the first connect skip it.
        if c.elevated && c.data.is_some() {
            let me = c.clone();
            std::thread::spawn(move || {
                if let Some(d) = me.data.clone() {
                    let t0 = std::time::Instant::now();
                    let core = me.stage_core(&d).is_ok();
                    let ovpn = me.stage_openvpn(&d).is_ok();
                    tracing::info!("cores staged ahead of time in {} ms (Xray {core}, OpenVPN {ovpn})", t0.elapsed().as_millis());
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

    fn set_status(&self, s: Status) {
        if let Ok(mut cur) = self.status.lock() {
            if *cur == s {
                return;
            }
            *cur = s.clone();
        }
        let _ = self.events.send(Event::Status { status: s });
    }

    pub async fn start(self: &Arc<Self>, plan: StartPlan) -> Result<Status> {
        let cancel = tokio_util::sync::CancellationToken::new();
        std::mem::replace(&mut *self.starting.lock().unwrap_or_else(|e| e.into_inner()), cancel.clone()).cancel();
        let mut slot = self.session.lock().await;
        if cancel.is_cancelled() {
            bail!("{}", vpn_svc::proto::CANCELLED);
        }
        if let Some(s) = slot.take() {
            // Xray recreates its own adapter at once, as 0.2.6 did. OpenVPN's adapter can linger after the process exits.
            let had_openvpn = !matches!(s.engine, Engine::Xray(_));
            self.teardown(s, true).await;
            if had_openvpn {
                wait_adapters_gone().await;
            }
        }
        end_stray_cores();
        let name = plan.profile.name.clone();
        self.set_status(Status { phase: Phase::Starting, profile: Some(name.clone()), ..Default::default() });
        // Dropping a half-done start ends its processes (they're killed on drop) and its adapter goes with them.
        let r = tokio::select! {
            r = self.bring_up(&plan) => r,
            _ = cancel.cancelled() => {
                tracing::info!("the start was cancelled");
                end_stray_cores();
                remove_stale_adapters();
                Err(anyhow::anyhow!(vpn_svc::proto::CANCELLED))
            }
        };
        match r {
            Ok((engine, verified_ms, local, base_rules)) => {
                let generation = self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let monitor = self.monitor(&engine, generation);
                *slot = Some(Session { generation, engine, monitor, base_rules });
                flush_dns();
                if plan.quick {
                    self.check_after_start(generation, local, plan.probe.clone());
                }
                let s = Status { running: true, phase: Phase::Running, profile: Some(name), verified_ms: Some(verified_ms), adapter: Some(netenv::OWN_ADAPTER.into()), error: None };
                self.set_status(s.clone());
                tracing::info!("VPN mode is on");
                Ok(s)
            }
            Err(e) => {
                self.restore();
                let cancelled = cancel.is_cancelled();
                if !cancelled {
                    tracing::warn!("VPN mode did not start: {e:#}");
                }
                self.set_status(Status { error: (!cancelled).then(|| format!("{e:#}")), ..Default::default() });
                Err(e)
            }
        }
    }

    /// Swaps the user's rules in the running core. The adapter, routes and open connections stay as they are.
    pub async fn set_routing(&self, routing: &vpn_core::routing::Routing) -> Result<()> {
        let slot = self.session.lock().await;
        let Some(s) = slot.as_ref() else { bail!("VPN mode isn't on") };
        let Some(sup) = s.engine.xray() else { bail!("This session can't change its rules while running") };
        let mut rules = s.base_rules.clone();
        rules.extend(routing.xray_rules());
        sup.set_rules(rules).await?;
        tracing::info!("rules changed without a restart ({} active)", routing.xray_rules().len());
        Ok(())
    }

    pub async fn stop(&self) -> Status {
        self.starting.lock().unwrap_or_else(|e| e.into_inner()).cancel();
        let mut slot = self.session.lock().await;
        if let Some(s) = slot.take() {
            self.teardown(s, false).await;
            self.set_status(Status::default());
        }
        end_stray_cores();
        self.status()
    }

    /// The check a quick start skipped. A miss stops this session, unless another has replaced it meanwhile.
    fn check_after_start(self: &Arc<Self>, generation: u64, local: Option<LocalInbound>, probe: String) {
        let me = self.clone();
        tokio::spawn(async move {
            let checked = match &local {
                Some(l) => verify(l, &probe).await,
                None => through_adapter(&probe).await,
            };
            match checked {
                Ok(ms) => {
                    tracing::info!("VPN mode passed its check after going live, in {ms} ms");
                    let mut s = me.status();
                    if s.running {
                        s.verified_ms = Some(ms);
                        me.set_status(s);
                    }
                }
                Err(e) => {
                    let mut slot = me.session.lock().await;
                    if slot.as_ref().is_some_and(|s| s.generation == generation)
                        && let Some(s) = slot.take()
                    {
                        me.teardown(s, false).await;
                        tracing::warn!("VPN mode failed its check after going live: {e:#}");
                        me.set_status(Status { error: Some(format!("{}: {e:#}", vpn_svc::proto::QUICK_CHECK_FAILED)), ..Default::default() });
                    }
                }
            }
        });
    }

    async fn teardown(&self, s: Session, replacing: bool) {
        s.monitor.abort();
        let mut st = self.status();
        st.phase = Phase::Stopping;
        self.set_status(st);
        s.engine.stop().await;
        // Give Windows a moment to remove the adapter before the setting is written back. A replacing session sets it
        // again at once, so it skips the wait.
        if !replacing {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.restore();
        if !replacing {
            flush_dns();
        }
        tracing::info!("VPN mode is off");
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
            s.engine.stop().await;
            self.restore();
            tracing::warn!("Xray kept stopping, so VPN mode is off");
            self.set_status(Status { error: Some(format!("VPN mode turned off: {reason}")), ..Default::default() });
        }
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
            if !src.join("xray.exe").exists() {
                continue;
            }
            let dst = root.join(version);
            std::fs::create_dir_all(&dst)?;
            copy_if_changed(&src.join("xray.exe"), &dst.join("xray.exe"))?;
            copy_if_changed(&src.join("wintun.dll"), &dst.join("wintun.dll")).context("wintun.dll is missing, so VPN mode cannot start")?;
            let store = CoreStore::new(&root);
            let bin = store.verify(version)?;
            store.verify_wintun(version)?;
            return Ok(bin);
        }
        bail!("No pinned Xray core was found next to the service")
    }

    async fn bring_up(&self, plan: &StartPlan) -> Result<(Engine, u32, Option<LocalInbound>, Vec<serde_json::Value>)> {
        if !self.elevated {
            bail!("VPN mode needs the TunRay service, which runs with administrator rights, and this copy of TunRay doesn't have it");
        }
        let Some(data) = self.data.clone() else {
            bail!("The service could not secure its data folder: {}", self.data_error.as_deref().unwrap_or("unknown error"));
        };
        if matches!(plan.profile.protocol, Protocol::OpenVpn { .. }) {
            return self.bring_up_openvpn(plan, &data).await;
        }
        let (supervisor, local, base_rules, ms) = self.start_tun(plan, &data, None, &[]).await?;
        Ok((Engine::Xray(supervisor), ms, Some(local), base_rules))
    }

    /// Xray with its TUN inbound. `proxy_interface` sends proxied traffic into another tunnel (OpenVPN's) instead of to
    /// a server, and `direct_ips` always leave through the real adapter (that tunnel's own server).
    async fn start_tun(&self, plan: &StartPlan, data: &Path, proxy_interface: Option<&str>, direct_ips: &[String]) -> Result<(Supervisor, LocalInbound, Vec<serde_json::Value>, u32)> {
        if plan.interface.is_none()
            && let Some(c) = netenv::scan(false).into_iter().find(|c| c.blocks_tun)
        {
            bail!("Another VPN ({}) is active. Turn it off to use VPN mode, or use App ports / Whole PC.", c.name);
        }
        let adapters = netenv::adapters()?;
        if adapters.iter().any(|a| a.name == netenv::OWN_ADAPTER && a.up) {
            bail!("The TunRay adapter is already up in another process, so VPN mode can't start twice");
        }
        let t0 = std::time::Instant::now();
        let bin = self.stage_core(data)?;
        if proxy_interface.is_none() {
            remove_stale_adapters();
        }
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
        let mut opts = TunOptions {
            subnet,
            block_leaks: !chained,
            outbound_interface: plan.interface.clone(),
            lan_interface: if chained { phys.first().map(|a| a.name.clone()) } else { None },
            api_port: free_port_except(&ports),
            proxy_interface: proxy_interface.map(str::to_string),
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
        let mut cfg = tun_config(&plan.profile, &local, &opts)?;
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
        let supervisor = match Supervisor::start(bin.clone(), cfg.clone(), SupervisorOptions { max_restarts: 3, ready_port: Some(local.socks_port), ..Default::default() }).await {
            Ok(s) => s,
            Err(e) => {
                config_check(&bin, &cfg).await?;
                return Err(e);
            }
        };
        tracing::info!("Xray started at {} ms", t0.elapsed().as_millis());
        if plan.quick {
            return match wait_adapter().await {
                Ok(()) => Ok((supervisor, local, base_rules, 0)),
                Err(e) => {
                    supervisor.stop().await;
                    Err(e)
                }
            };
        }
        match verify(&local, &plan.probe).await {
            Ok(ms) => Ok((supervisor, local, base_rules, ms)),
            Err(e) => {
                supervisor.stop().await;
                Err(e)
            }
        }
    }

    async fn bring_up_openvpn(&self, plan: &StartPlan, data: &Path) -> Result<(Engine, u32, Option<LocalInbound>, Vec<serde_json::Value>)> {
        let Protocol::OpenVpn { config, auth, needs_auth } = &plan.profile.protocol else { bail!("not an OpenVPN server") };
        if *needs_auth && auth.is_none() {
            bail!("This OpenVPN server needs a username and password");
        }
        if netenv::adapters()?.iter().any(|a| a.name == netenv::OWN_ADAPTER && a.up) {
            bail!("The TunRay adapter is already up in another process, so VPN mode can't start twice");
        }
        let t0 = std::time::Instant::now();
        // wintun.dll is checked with the Xray core it ships with.
        let xray = self.stage_core(data)?;
        let wintun = xray.parent().context("The Xray core folder is missing")?.join("wintun.dll");
        let bin = self.stage_openvpn(data)?;
        remove_stale_adapters();
        tracing::info!("OpenVPN staged in {} ms", t0.elapsed().as_millis());
        let creds = auth.as_ref().map(|a| (a.username.clone(), a.password.clone()));
        let work = data.join(OPENVPN_DIR);
        let run = crate::ovpn::start(&bin, &wintun, &work, config, creds.clone(), &[], true).await?;
        tracing::info!("OpenVPN connected at {} ms", t0.elapsed().as_millis());
        // The server's address leaves through the real adapter even if OpenVPN's host route goes missing on a reconnect.
        let direct: Vec<String> = run.remote_ip().map(|ip| format!("{ip}/32")).into_iter().collect();
        match self.start_tun(plan, data, Some(netenv::OVPN_ADAPTER), &direct).await {
            Ok((supervisor, local, base_rules, ms)) => {
                tracing::info!("Xray in front of OpenVPN at {} ms", t0.elapsed().as_millis());
                return Ok((Engine::Fronted(supervisor, run), ms, Some(local), base_rules));
            }
            Err(e) => {
                tracing::warn!("Xray couldn't sit in front of OpenVPN, so it runs on its own without rules: {e:#}");
                run.stop().await;
                wait_adapters_gone().await;
                remove_stale_adapters();
            }
        }
        // The VPN DNS setting (1.1.1.1 unless changed), the same resolver VPN mode uses with Xray.
        let dns = vec![plan.dns.map(|d| d.to_string()).unwrap_or_else(|| "1.1.1.1".into())];
        let run = crate::ovpn::start(&bin, &wintun, &work, config, creds, &dns, false).await?;
        wait_for_lookups(&plan.probe).await;
        let checked = if plan.quick { wait_adapter().await.map(|()| 0) } else { tcp_through_adapter(&dns).await };
        match checked {
            Ok(ms) => Ok((Engine::OpenVpn(run), ms, None, Vec::new())),
            Err(e) => {
                run.stop().await;
                Err(e)
            }
        }
    }

    pub async fn shutdown(&self) {
        self.stop().await;
    }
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

/// First the server through Xray's own SOCKS port, then a plain request from the service, which
/// the new routes send through the TUN adapter.
async fn verify(local: &LocalInbound, probe: &str) -> Result<u32> {
    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port);
    let server = vpn_core::connect::verify_retry(&socks, probe, 3, Duration::from_secs(8));
    let adapter = through_adapter(probe);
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
                    // The server not answering explains the adapter failing too, and is the more useful message.
                    Err(e) if !server_ok => match server.await {
                        Err(s) => Err(s.context("The server did not answer through Xray")),
                        Ok(_) => Err(e),
                    },
                    Err(e) => Err(e),
                };
            }
            r = &mut server, if !server_ok => match r {
                Ok(_) => server_ok = true,
                Err(e) => return Err(e.context("The server did not answer through Xray")),
            },
        }
    }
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
    let mut cmd = std::process::Command::new("ipconfig");
    cmd.arg("/flushdns").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if let Err(e) = cmd.spawn() {
        tracing::warn!("couldn't clear the DNS cache: {e}");
    }
}

async fn wait_adapters_gone() {
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        if !netenv::adapters().unwrap_or_default().iter().any(|a| netenv::is_own(&a.name)) {
            if t0.elapsed() > Duration::from_millis(50) {
                tracing::info!("the old adapter was gone after {} ms", t0.elapsed().as_millis());
            }
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tracing::warn!("the old adapter was still there after 3 s");
}

async fn wait_adapter() -> Result<()> {
    for _ in 0..150 {
        if netenv::adapters().unwrap_or_default().iter().any(|a| a.name == netenv::OWN_ADAPTER && a.up) {
            tracing::info!("the VPN adapter is up");
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    bail!("Xray's VPN adapter did not come up")
}

async fn through_adapter(probe: &str) -> Result<u32> {
    wait_adapter().await?;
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

/// Removes TunRay's adapter device left from an earlier session. Windows keeps it, disconnected, after Xray closes the
/// adapter. Reviving it on Windows 10 can sit in an error state for about 15 s before Wintun gives up and creates a new
/// one. A fresh device comes up at once. Only devices that aren't present are touched, so a live adapter is safe.
#[cfg(windows)]
fn remove_stale_adapters() {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let t0 = std::time::Instant::now();
    // SAFETY: plain SetupAPI calls on a device list this function owns and destroys before returning. Buffers are sized
    // and passed with their lengths.
    unsafe {
        let devs = SetupDiGetClassDevsW(&GUID_DEVCLASS_NET, std::ptr::null(), std::ptr::null_mut(), 0);
        if devs == 0 || devs == -1 {
            return;
        }
        let mut removed = 0;
        let mut i = 0;
        loop {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(devs, i, &mut info) == 0 {
                break;
            }
            i += 1;
            let mut buf = [0u16; 256];
            let ok = SetupDiGetDeviceRegistryPropertyW(devs, &info, SPDRP_FRIENDLYNAME, std::ptr::null_mut(), buf.as_mut_ptr().cast(), (buf.len() * 2) as u32, std::ptr::null_mut());
            if ok == 0 {
                continue;
            }
            let name = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]);
            if !name.starts_with(netenv::OWN_ADAPTER) {
                continue;
            }
            let (mut status, mut problem) = (0u32, 0u32);
            let present = CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0) == CR_SUCCESS;
            if !present && SetupDiRemoveDevice(devs, &mut info) != 0 {
                removed += 1;
            }
        }
        SetupDiDestroyDeviceInfoList(devs);
        if removed > 0 {
            tracing::info!("removed {removed} leftover adapter device(s) in {} ms", t0.elapsed().as_millis());
        }
    }
}

#[cfg(not(windows))]
fn remove_stale_adapters() {}

/// Ends any Xray or OpenVPN this service started that's still running once its session is gone. Stopping a
/// session kills its cores, but one was seen to outlive that, keeping its adapter and slowing the next start.
#[cfg(windows)]
fn end_stray_cores() {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    let me = std::process::id();
    // SAFETY: a process snapshot this function owns and closes, read with correctly sized entries. Only direct
    // children of this service are opened, each handle closed after use.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]).to_ascii_lowercase();
            if e.th32ParentProcessID == me && (name == "xray.exe" || name == "openvpn.exe") {
                let h = OpenProcess(PROCESS_TERMINATE, 0, e.th32ProcessID);
                if !h.is_null() {
                    if TerminateProcess(h, 1) != 0 {
                        tracing::warn!("ended a leftover {name} (pid {})", e.th32ProcessID);
                    }
                    CloseHandle(h);
                }
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
}

#[cfg(not(windows))]
fn end_stray_cores() {}
