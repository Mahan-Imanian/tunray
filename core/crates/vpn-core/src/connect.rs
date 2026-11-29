use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use crate::model::Profile;
use crate::routing::Routing;
use crate::xray::config::{Credentials, LocalInbound, Tuning, connect_config_tuned};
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
        socks_url_of(&self.local)
    }

    pub fn http_url(&self) -> String {
        if self.local.auth { format!("http://{}:{}@127.0.0.1:{}", self.local.creds.user, self.local.creds.pass, self.local.http_port) } else { format!("http://127.0.0.1:{}", self.local.http_port) }
    }

    pub async fn stop(self) {
        self.supervisor.stop().await;
    }
}

/// How long one reachability check through a new session may take. Slow but working servers on
/// filtered networks answered within 4.4 s in testing; a dead one should fail well inside 10 s.
pub const VERIFY_TIMEOUT: Duration = Duration::from_millis(6500);

pub async fn verify_through(socks_url: &str, probe_url: &str, timeout: Duration) -> Result<u32> {
    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(socks_url)?).timeout(timeout).build()?;
    match crate::tester::measure_delay(&client, probe_url).await? {
        Ok(ms) => Ok(ms),
        Err(code) => bail!("the reachability probe returned HTTP {code}"),
    }
}

/// A first request through a fresh core often fails on its TLS or REALITY handshake while the
/// outbound warms up, so one quick miss is not a verdict. A timeout is: waiting again rarely helps
/// and only delays the answer. Returns the last error after `attempts` misses.
pub async fn verify_retry(socks_url: &str, probe_url: &str, attempts: u32, timeout: Duration) -> Result<u32> {
    let mut last = None;
    for i in 0..attempts.max(1) {
        if i > 0 {
            tokio::time::sleep(Duration::from_millis(300 * i as u64)).await;
        }
        let started = Instant::now();
        match verify_through(socks_url, probe_url, timeout).await {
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

/// Starts a core on exactly these local ports and returns once a real request has gone through it.
pub async fn open_on(bin: &std::path::Path, profile: &Profile, probe_url: &str, local: LocalInbound, routing: &Routing, tuning: &Tuning) -> Result<Session> {
    let config = connect_config_tuned(profile, &local, routing, tuning)?;
    // Starting straight away saves a separate `xray -test` run; only a failed start is checked, to say why.
    let supervisor = match Supervisor::start(bin.to_path_buf(), config.clone(), SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await {
        Ok(s) => s,
        Err(e) => {
            config_check(bin, &config).await?;
            return Err(e);
        }
    };
    match verify_retry(&socks_url_of(&local), probe_url, 3, VERIFY_TIMEOUT).await {
        Ok(ms) => Ok(Session { profile: profile.clone(), local, verified_ms: ms, supervisor }),
        Err(e) => {
            supervisor.stop().await;
            bail!("{} did not answer: {e:#}", profile.name)
        }
    }
}

/// Starts a core without the reachability check, for a server that just passed one with the same config.
async fn start_on(bin: &std::path::Path, profile: &Profile, local: LocalInbound, routing: &Routing, tuning: &Tuning, verified_ms: u32) -> Result<Session> {
    let config = connect_config_tuned(profile, &local, routing, tuning)?;
    let supervisor = Supervisor::start(bin.to_path_buf(), config, SupervisorOptions { ready_port: Some(local.socks_port), ..Default::default() }).await?;
    Ok(Session { profile: profile.clone(), local, verified_ms, supervisor })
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

/// Moves a live connection to another server and keeps the same local ports, so apps pointed at
/// them carry on. The new server is proven on spare ports first; the current session only stops
/// once that has passed, and the gap is one core start.
pub async fn switch_on(bin: &std::path::Path, current: Session, next: &Profile, probe_url: &str, local: LocalInbound, routing: &Routing, tuning: &Tuning) -> SwitchOutcome {
    let spare = match free_ports(2) {
        Ok(p) => LocalInbound::loopback(p[0], p[1], local.creds.clone()),
        Err(error) => return SwitchOutcome::KeptCurrent { current, error },
    };
    let trial = match open_on(bin, next, probe_url, spare, routing, tuning).await {
        Ok(s) => s,
        Err(error) => return SwitchOutcome::KeptCurrent { current, error },
    };
    current.stop().await;
    match start_on(bin, next, local, routing, tuning, trial.verified_ms).await {
        Ok(s) => {
            trial.stop().await;
            SwitchOutcome::Switched(s)
        }
        // The fixed ports could not be taken back (another app grabbed one): keep the proven trial.
        Err(_) => SwitchOutcome::Switched(trial),
    }
}
