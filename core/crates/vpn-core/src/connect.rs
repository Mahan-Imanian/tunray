// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::doh::dialable;
use crate::model::Profile;
use crate::routing::Routing;
use crate::xray::config::{Credentials, Ctl, LocalInbound, Tuning, connect_config_tuned, local_inbounds, proxy_outbound, swappable};
use crate::xray::core::explain_start_failure;
use crate::xray::process::{LiveHandle, Supervisor, SupervisorOptions, free_port_except, free_ports};

pub struct Session {
    pub profile: Profile,
    pub local: LocalInbound,
    pub verified_ms: u32,
    pub supervisor: Supervisor,
    /// Loopback port of this core's traffic counters.
    pub metrics_port: Option<u16>,
    /// It carries the phone's VPN interface.
    pub tun: bool,
}

impl Session {
    pub fn socks_url(&self) -> String {
        socks_url_of(&self.local)
    }

    pub fn http_url(&self) -> String {
        if self.local.auth { format!("http://{}:{}@127.0.0.1:{}", self.local.creds.user, self.local.creds.pass, self.local.http_port) } else { format!("http://127.0.0.1:{}", self.local.http_port) }
    }

    pub async fn stop(self) {
        self.supervisor.stop().await;
    }

    /// Bytes through the server since this core started, from its loopback counters.
    pub async fn traffic(&self) -> Result<crate::xray::stats::Counters> {
        match self.metrics_port {
            Some(port) => crate::xray::stats::read(port).await,
            None => bail!("This connection has no traffic counters"),
        }
    }

    pub fn handle(&self) -> LiveHandle {
        self.supervisor.handle()
    }

    /// Applies new rules to the running core, without dropping the connection.
    pub async fn set_routing(&self, routing: &Routing) -> Result<()> {
        self.supervisor.set_rules(crate::xray::config::live_rules_for(routing, self.tun)).await
    }
}

/// Each core gets its own way into its API, so changes don't need a restart, and its own port for the traffic
/// counters.
fn with_api(tuning: &Tuning, local: &LocalInbound) -> Tuning {
    let taken = [local.socks_port, local.http_port, local.system_port.unwrap_or(0)];
    let ctl = free_port_except(&taken).map(|port| Ctl { port, creds: Credentials::random() });
    let metrics_port = free_port_except(&[taken[0], taken[1], taken[2], ctl.as_ref().map_or(0, |c| c.port)]);
    Tuning { ctl, metrics_port, ..tuning.clone() }
}

/// Slow but working servers on filtered networks answered within 4.4 s in testing. Dead ones fail well inside 10 s.
pub const VERIFY_TIMEOUT: Duration = Duration::from_millis(6500);

/// How long a server gets to carry its first request. A DNS tunnel needs many questions for each handshake.
pub fn verify_timeout(p: &Profile) -> Duration {
    if crate::dns_route::server::asked(p) { VERIFY_TIMEOUT * 4 } else { VERIFY_TIMEOUT }
}

pub async fn verify_through(socks_url: &str, probe_url: &str, timeout: Duration) -> Result<u32> {
    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(socks_url)?).timeout(timeout).build()?;
    match crate::tester::measure_delay(&client, probe_url).await? {
        Ok(ms) => Ok(ms),
        Err(code) => bail!("the reachability probe returned HTTP {code}"),
    }
}

/// One request through the proxy, for a connect that only needs to know the server answers.
async fn verify_once(socks_url: &str, probe_url: &str, timeout: Duration) -> Result<u32> {
    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(socks_url)?).timeout(timeout).build()?;
    match crate::tester::measure_once(&client, probe_url).await? {
        Ok(ms) => Ok(ms),
        Err(code) => bail!("the reachability probe returned HTTP {code}"),
    }
}

/// A fresh core's first TLS or REALITY handshake often fails while it warms up, so quick misses are retried but timeouts are not.
pub async fn verify_retry(socks_url: &str, probe_url: &str, attempts: u32, timeout: Duration) -> Result<u32> {
    let mut last = None;
    for i in 0..attempts.max(1) {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(300 * i as u64)).await;
        }
        let started = Instant::now();
        match verify_once(socks_url, probe_url, timeout).await {
            Ok(ms) => return Ok(ms),
            Err(e) => {
                last = Some(e);
                if started.elapsed() >= timeout.mul_f32(0.9) {
                    break;
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no attempt was made")))
}

fn socks_url_of(local: &LocalInbound) -> String {
    if local.auth { format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, local.socks_port) } else { format!("socks5h://127.0.0.1:{}", local.socks_port) }
}

pub async fn open(bin: &std::path::Path, profile: &Profile, probe_url: &str, ports: Option<(u16, u16)>) -> Result<Session> {
    open_with(bin, profile, probe_url, ports, false).await
}

pub async fn open_with(bin: &std::path::Path, profile: &Profile, probe_url: &str, ports: Option<(u16, u16)>, system_proxy: bool) -> Result<Session> {
    open_routed(bin, profile, probe_url, ports, system_proxy, &Routing::default()).await
}

pub async fn open_routed(bin: &std::path::Path, profile: &Profile, probe_url: &str, ports: Option<(u16, u16)>, system_proxy: bool, routing: &Routing) -> Result<Session> {
    let free = free_ports(3)?;
    let (socks_port, http_port) = ports.unwrap_or((free[0], free[1]));
    let local = LocalInbound { system_port: system_proxy.then_some(free[2]), ..LocalInbound::loopback(socks_port, http_port, Credentials::random()) };
    open_on(bin, profile, probe_url, local, routing, &Tuning::default()).await
}

pub async fn open_on(bin: &std::path::Path, profile: &Profile, probe_url: &str, local: LocalInbound, routing: &Routing, tuning: &Tuning) -> Result<Session> {
    if !crate::warp::needs_redial(profile) {
        return open_once(bin, profile, probe_url, local, routing, tuning, verify_timeout(profile)).await;
    }
    // Each try gets its own core, since a core keeps waiting on the connection it has.
    let mut last = None;
    for _ in 0..crate::warp::REDIALS {
        match open_once(bin, profile, probe_url, local.clone(), routing, tuning, crate::warp::REDIAL_TIMEOUT).await {
            Ok(s) => return Ok(s),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no attempt was made")))
}

async fn open_once(bin: &std::path::Path, profile: &Profile, probe_url: &str, local: LocalInbound, routing: &Routing, tuning: &Tuning, timeout: Duration) -> Result<Session> {
    let t0 = Instant::now();
    let tuning = with_api(tuning, &local);
    let config = connect_config_tuned(&dialable(profile).await, &local, routing, &tuning)?;
    // Starting straight away saves a separate `xray -test` run. Only a failed start is checked, to say why.
    let supervisor = match Supervisor::start(bin.to_path_buf(), config.clone(), SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await {
        Ok(s) => s,
        Err(e) => return Err(explain_start_failure(bin, &config, e).await),
    };
    let ready = t0.elapsed().as_millis();
    let verified = verify_retry(&socks_url_of(&local), probe_url, 3, timeout).await;
    tracing::debug!("open_on: xray ready {ready} ms, verified at {} ms", t0.elapsed().as_millis());
    match verified {
        Ok(ms) => Ok(Session { profile: profile.clone(), local, verified_ms: ms, supervisor, metrics_port: tuning.metrics_port, tun: tuning.tun.is_some() }),
        Err(e) => {
            supervisor.stop().await;
            bail!("{} did not answer: {e:#}", profile.name)
        }
    }
}

/// Starts a core without the reachability check, for a server that just passed one with the same config.
pub async fn start_on(bin: &std::path::Path, profile: &Profile, local: LocalInbound, routing: &Routing, tuning: &Tuning, verified_ms: u32) -> Result<Session> {
    let tuning = with_api(tuning, &local);
    let config = connect_config_tuned(&dialable(profile).await, &local, routing, &tuning)?;
    let supervisor = Supervisor::start(bin.to_path_buf(), config, SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await?;
    Ok(Session { profile: profile.clone(), local, verified_ms, supervisor, metrics_port: tuning.metrics_port, tun: tuning.tun.is_some() })
}

/// Whether the server still answers when dialled this way, from a throwaway core on spare ports.
pub async fn prove(bin: &std::path::Path, profile: &Profile, probe_url: &str, tuning: &Tuning) -> Result<u32> {
    let free = free_ports(2)?;
    let tuning = Tuning { tun: None, ..tuning.clone() };
    let trial = open_on(bin, profile, probe_url, LocalInbound::loopback(free[0], free[1], Credentials::random()), &Routing::default(), &tuning).await?;
    let ms = trial.verified_ms;
    trial.stop().await;
    Ok(ms)
}

/// Moves a running core to another server and other local ports, or the same server dialled another way, without
/// stopping it. Connections open through the old server carry on until they end or are reset.
pub async fn swap(core: &LiveHandle, from: &Profile, next: &Profile, local: &LocalInbound, tuning: &Tuning) -> Result<()> {
    if !swappable(from) || !swappable(next) {
        bail!("this server needs a fresh start");
    }
    core.set_local(&local_inbounds(local)).await?;
    core.swap_server(proxy_outbound(&dialable(next).await, tuning)?).await
}

pub enum SwitchOutcome {
    Switched(Session),
    KeptCurrent {
        current: Session,
        error: anyhow::Error,
    },
    /// Android only: the old core is gone and no core could take the VPN over. The trial still runs.
    Lost {
        trial: Session,
        error: anyhow::Error,
    },
}

pub async fn switch(bin: &std::path::Path, current: Session, next: &Profile, probe_url: &str) -> SwitchOutcome {
    switch_routed(bin, current, next, probe_url, &Routing::default()).await
}

pub async fn switch_routed(bin: &std::path::Path, current: Session, next: &Profile, probe_url: &str, routing: &Routing) -> SwitchOutcome {
    let sys = current.local.system_port.is_some();
    match open_routed(bin, next, probe_url, None, sys, routing).await {
        Ok(new_session) => {
            current.stop().await;
            SwitchOutcome::Switched(new_session)
        }
        Err(error) => SwitchOutcome::KeptCurrent { current, error },
    }
}

/// Keeps the local ports. The new server is proven on spare ports first, and the live session stops only once it passes.
pub async fn switch_on(bin: &std::path::Path, current: Session, next: &Profile, probe_url: &str, local: LocalInbound, routing: &Routing, tuning: &Tuning) -> SwitchOutcome {
    let spare = match free_ports(2) {
        Ok(p) => LocalInbound::loopback(p[0], p[1], local.creds.clone()),
        Err(error) => return SwitchOutcome::KeptCurrent { current, error },
    };
    // The trial never carries the phone's VPN: the live core still does.
    let trial = match open_on(bin, next, probe_url, spare, routing, &Tuning { tun: None, ..tuning.clone() }).await {
        Ok(s) => s,
        Err(error) => return SwitchOutcome::KeptCurrent { current, error },
    };
    current.stop().await;
    if crate::warp::needs_redial(next) {
        // Its next connection can fail at random too, so it's checked again.
        return match open_on(bin, next, probe_url, local, routing, tuning).await {
            Ok(s) => {
                trial.stop().await;
                SwitchOutcome::Switched(s)
            }
            Err(_) if tuning.tun.is_none() => SwitchOutcome::Switched(trial),
            Err(error) => SwitchOutcome::Lost { trial, error },
        };
    }
    // The old Xray can take a moment to release its ports, so taking them back is retried briefly.
    for attempt in 0..4 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        let t = Instant::now();
        if let Ok(s) = start_on(bin, next, local.clone(), routing, tuning, trial.verified_ms).await {
            tracing::debug!("switch_on: fixed ports retaken in {} ms (attempt {attempt})", t.elapsed().as_millis());
            trial.stop().await;
            return SwitchOutcome::Switched(s);
        }
    }
    // The fixed ports could not be taken back (another app grabbed one): keep the proven trial.
    if tuning.tun.is_some() {
        // The trial doesn't carry the VPN, so any free ports do.
        let ms = trial.verified_ms;
        let r = async {
            let free = free_ports(2)?;
            start_on(bin, next, LocalInbound { socks_port: free[0], http_port: free[1], system_port: None, ..local }, routing, tuning, ms).await
        }
        .await;
        return match r {
            Ok(s) => {
                trial.stop().await;
                SwitchOutcome::Switched(s)
            }
            Err(error) => SwitchOutcome::Lost { trial, error },
        };
    }
    SwitchOutcome::Switched(trial)
}
