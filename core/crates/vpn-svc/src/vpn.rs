//! Starts and stops VPN mode: conflict check, journal, Xray with its TUN inbound, and the
//! reachability check through the tunnel.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::json;
use tokio::sync::{Mutex, broadcast};
use vpn_core::journal::{Journal, SystemOps, WindowsOps};
use vpn_core::netenv;
use vpn_core::xray::config::{Credentials, LocalInbound, TunOptions, tun_config};
use vpn_core::xray::core::{CoreStore, PINNED, config_check, sha256_file};
use vpn_core::xray::process::{CoreEvent, Supervisor, SupervisorOptions, free_ports};
use vpn_svc::proto::{Event, Phase, StartPlan, Status};

const CONFIG_FILE: &str = "xray-config.json";
const JOURNAL_FILE: &str = "vpn.journal.json";

struct Session {
    generation: u64,
    supervisor: Supervisor,
    monitor: tokio::task::JoinHandle<()>,
}

pub struct Controller {
    pub elevated: bool,
    /// The protected data folder; `None` when not elevated or it could not be secured.
    data: Option<PathBuf>,
    data_error: Option<String>,
    source_cores: PathBuf,
    status: std::sync::Mutex<Status>,
    session: Mutex<Option<Session>>,
    generation: std::sync::atomic::AtomicU64,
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
    let want = sha256_file(src)?;
    if dst.exists() && sha256_file(dst).ok().as_deref() == Some(want.as_str()) {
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
        let c = Arc::new(Self { elevated, data, data_error, source_cores: source_cores(), status: Default::default(), session: Mutex::new(None), generation: Default::default(), events });
        c.recover();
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
        let mut slot = self.session.lock().await;
        if let Some(s) = slot.take() {
            self.teardown(s).await;
        }
        let name = plan.profile.name.clone();
        self.set_status(Status { phase: Phase::Starting, profile: Some(name.clone()), ..Default::default() });
        let r = self.bring_up(&plan).await;
        match r {
            Ok((supervisor, verified_ms)) => {
                let generation = self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let monitor = self.monitor(&supervisor, generation);
                *slot = Some(Session { generation, supervisor, monitor });
                let s = Status { running: true, phase: Phase::Running, profile: Some(name), verified_ms: Some(verified_ms), adapter: Some(netenv::OWN_ADAPTER.into()), error: None };
                self.set_status(s.clone());
                tracing::info!("VPN mode is on");
                Ok(s)
            }
            Err(e) => {
                self.restore();
                tracing::warn!("VPN mode did not start: {e:#}");
                self.set_status(Status { error: Some(format!("{e:#}")), ..Default::default() });
                Err(e)
            }
        }
    }

    pub async fn stop(&self) -> Status {
        let mut slot = self.session.lock().await;
        if let Some(s) = slot.take() {
            self.teardown(s).await;
            self.set_status(Status::default());
        }
        self.status()
    }

    async fn teardown(&self, s: Session) {
        s.monitor.abort();
        let mut st = self.status();
        st.phase = Phase::Stopping;
        self.set_status(st);
        s.supervisor.stop().await;
        // Give Windows a moment to remove the adapter before the setting is written back.
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.restore();
        tracing::info!("VPN mode is off");
    }

    fn monitor(self: &Arc<Self>, sup: &Supervisor, generation: u64) -> tokio::task::JoinHandle<()> {
        let mut rx = sup.events.subscribe();
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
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
            s.supervisor.stop().await;
            self.restore();
            tracing::warn!("Xray stopped repeatedly; VPN mode is off");
            self.set_status(Status { error: Some(format!("VPN mode turned off: {reason}")), ..Default::default() });
        }
    }

    fn stage_core(&self, data: &Path) -> Result<PathBuf> {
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

    async fn bring_up(&self, plan: &StartPlan) -> Result<(Supervisor, u32)> {
        if !self.elevated {
            bail!("VPN mode needs the TunRay service, which runs with administrator rights; this copy runs without them");
        }
        let Some(data) = self.data.clone() else {
            bail!("The service could not secure its data folder: {}", self.data_error.as_deref().unwrap_or("unknown error"));
        };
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
        let bin = self.stage_core(&data)?;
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
            ..Default::default()
        };
        if let Some(ip) = plan.dns {
            opts.dns = vec![ip.to_string()];
        }
        if let Some(m) = plan.mtu {
            opts.mtu = m;
        }
        let mut cfg = tun_config(&plan.profile, &local, &opts)?;
        // Xray's own log goes to stdout only, never to a file.
        cfg["log"] = json!({ "loglevel": "warning" });
        if let Some(rules) = cfg["routing"]["rules"].as_array_mut() {
            rules.extend(plan.routing.xray_rules());
        }
        std::fs::write(data.join(CONFIG_FILE), serde_json::to_vec_pretty(&cfg)?)?;
        config_check(&bin, &cfg).await?;
        tracing::info!("core checked in {} ms{}", t0.elapsed().as_millis(), if chained { ", chained through another VPN" } else { "" });

        let supervisor = Supervisor::start(bin, cfg, SupervisorOptions { max_restarts: 3, ready_port: Some(local.socks_port), ..Default::default() }).await?;
        tracing::info!("Xray started at {} ms", t0.elapsed().as_millis());
        match verify(&local, &plan.probe).await {
            Ok(ms) => Ok((supervisor, ms)),
            Err(e) => {
                supervisor.stop().await;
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
    vpn_core::connect::verify_retry(&socks, probe, 3, Duration::from_secs(8)).await.context("The server did not answer through Xray")?;
    tracing::info!("the server answered through Xray");

    let mut up = false;
    for _ in 0..30 {
        if netenv::adapters().unwrap_or_default().iter().any(|a| a.name == netenv::OWN_ADAPTER && a.up) {
            up = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if !up {
        bail!("Xray's VPN adapter did not come up");
    }
    tracing::info!("the VPN adapter is up");
    let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(8)).build()?;
    retry(4, Duration::from_secs(2), || {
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
