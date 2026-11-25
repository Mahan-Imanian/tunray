use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::model::Profile;
use crate::routing::Routing;
use crate::xray::config::{Credentials, LocalInbound, connect_config_routed};
use crate::xray::core::config_check;
use crate::xray::process::{Supervisor, SupervisorOptions, free_ports};

pub struct Session {
    pub profile: Profile,
    pub local: LocalInbound,
    pub verified_ms: u32,
    pub supervisor: Supervisor,
}

impl Session {
    pub fn socks_url(&self) -> String {
        format!("socks5h://{}:{}@127.0.0.1:{}", self.local.creds.user, self.local.creds.pass, self.local.socks_port)
    }

    pub fn http_url(&self) -> String {
        format!("http://{}:{}@127.0.0.1:{}", self.local.creds.user, self.local.creds.pass, self.local.http_port)
    }

    pub async fn stop(self) {
        self.supervisor.stop().await;
    }
}

pub async fn verify_through(socks_url: &str, probe_url: &str, timeout: Duration) -> Result<u32> {
    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(socks_url)?).timeout(timeout).build()?;
    let start = Instant::now();
    let r = client.get(probe_url).send().await?;
    if !r.status().is_success() {
        bail!("the reachability probe returned HTTP {}", r.status().as_u16());
    }
    Ok(start.elapsed().as_millis() as u32)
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
    let local = LocalInbound { socks_port, http_port, creds: Credentials::random(), system_port: system_proxy.then_some(free[2]) };
    let config = connect_config_routed(profile, &local, routing)?;
    config_check(bin, &config).await?;
    let supervisor = Supervisor::start(bin.to_path_buf(), config, SupervisorOptions { ready_port: Some(socks_port), ..Default::default() }).await?;
    let socks = format!("socks5h://{}:{}@127.0.0.1:{}", local.creds.user, local.creds.pass, socks_port);
    match verify_through(&socks, probe_url, Duration::from_secs(8)).await {
        Ok(ms) => Ok(Session { profile: profile.clone(), local, verified_ms: ms, supervisor }),
        Err(e) => {
            supervisor.stop().await;
            bail!("{} did not pass the reachability check: {e:#}", profile.name)
        }
    }
}

pub enum SwitchOutcome {
    Switched(Session),
    KeptCurrent { current: Session, error: anyhow::Error },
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
