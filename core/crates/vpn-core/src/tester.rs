use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use futures::StreamExt;
use serde::Serialize;
pub use tokio_util::sync::CancellationToken;
pub type CancelToken = CancellationToken;

use crate::model::Profile;
use crate::xray::config::{Credentials, test_config, test_config_via};
use crate::xray::core::config_check;
use crate::xray::process::{free_ports, spawn, wait_port_or_exit};

pub const DEFAULT_PROBE: &str = "https://www.gstatic.com/generate_204";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum Outcome {
    Ok { ms: u32 },
    Failed { reason: String },
    Unsupported { reason: String },
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub id: String,
    pub outcome: Outcome,
    /// It failed on the real network adapter and only answered through another VPN that's on.
    pub via_vpn: bool,
}

#[derive(Debug, Clone)]
pub struct TestOptions {
    pub concurrency: usize,
    pub timeout: Duration,
    pub probe_url: String,
    /// While another VPN is on: the real adapter to test from, so results match the PC without it.
    pub interface: Option<String>,
    /// While this reads true (a connect is running), no new probe starts, so the connect isn't
    /// slowed down by the test.
    pub hold: Option<tokio::sync::watch::Receiver<bool>>,
}

impl Default for TestOptions {
    fn default() -> Self {
        Self { concurrency: 16, timeout: Duration::from_secs(6), probe_url: DEFAULT_PROBE.to_string(), interface: None, hold: None }
    }
}

pub async fn tcp_ping(p: &Profile, timeout: Duration) -> Outcome {
    let addr = match tokio::time::timeout(timeout, tokio::net::lookup_host((p.address.as_str(), p.port))).await {
        Ok(Ok(mut it)) => match it.next() {
            Some(a) => a,
            None => return Outcome::Failed { reason: "The server name did not resolve".into() },
        },
        Ok(Err(_)) => return Outcome::Failed { reason: "The server name did not resolve".into() },
        Err(_) => return Outcome::Failed { reason: "Name lookup timed out".into() },
    };
    let start = Instant::now();
    match tokio::time::timeout(timeout, tokio::net::TcpStream::connect(addr)).await {
        Ok(Ok(_)) => Outcome::Ok { ms: start.elapsed().as_millis() as u32 },
        Ok(Err(e)) => Outcome::Failed { reason: format!("No answer on port {}: {}", p.port, e.kind()) },
        Err(_) => Outcome::Failed { reason: "No answer: blocked or offline".into() },
    }
}

pub async fn tcp_ping_all<F: FnMut(&TestResult)>(profiles: &[Profile], opts: &TestOptions, cancel: &CancellationToken, mut on_result: F) -> Vec<TestResult> {
    let mut stream = futures::stream::iter(profiles.iter().cloned())
        .map(|p| {
            let timeout = opts.timeout;
            let cancel = cancel.clone();
            async move {
                let outcome = tokio::select! { o = tcp_ping(&p, timeout) => o, _ = cancel.cancelled() => Outcome::Cancelled };
                TestResult { id: p.id.clone(), outcome, via_vpn: false }
            }
        })
        .buffer_unordered(opts.concurrency.max(1));
    let mut out = Vec::with_capacity(profiles.len());
    while let Some(r) = stream.next().await {
        on_result(&r);
        out.push(r);
    }
    out
}

fn classify(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        return "No reply in time: blocked, offline or too slow".into();
    }
    let msg = format!("{e:#}").to_lowercase();
    if msg.contains("reset") || msg.contains("eof") || msg.contains("closed") || msg.contains("unexpected") {
        return "The server closed the connection: handshake rejected or wrong keys".into();
    }
    if e.is_connect() {
        return "Could not open the tunnel through this server".into();
    }
    format!("Request failed: {e}")
}

/// Delay the way other clients report it: the first request must succeed, then a second one goes
/// over the same open connection and the faster of the two counts. The first alone also pays for
/// opening the tunnel and two TLS handshakes, which made the same server read several times slower.
pub async fn measure_delay(client: &reqwest::Client, url: &str) -> Result<Result<u32, u16>, reqwest::Error> {
    let start = Instant::now();
    let r = client.get(url).send().await?;
    let status = r.status();
    let _ = r.bytes().await;
    let first = start.elapsed().as_millis() as u32;
    if !status.is_success() {
        return Ok(Err(status.as_u16()));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let start = Instant::now();
    let again = match client.get(url).send().await {
        Ok(r) if r.status().is_success() => {
            let _ = r.bytes().await;
            Some(start.elapsed().as_millis() as u32)
        }
        _ => None,
    };
    Ok(Ok(again.map_or(first, |a| a.min(first))))
}

async fn probe(port: u16, creds: &Credentials, opts: &TestOptions) -> Outcome {
    let proxy = match reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)) {
        Ok(p) => p,
        Err(e) => return Outcome::Failed { reason: e.to_string() },
    };
    let client = match reqwest::Client::builder().proxy(proxy).timeout(opts.timeout).build() {
        Ok(c) => c,
        Err(e) => return Outcome::Failed { reason: e.to_string() },
    };
    match measure_delay(&client, &opts.probe_url).await {
        Ok(Ok(ms)) => Outcome::Ok { ms },
        Ok(Err(code)) => Outcome::Failed { reason: format!("The probe returned HTTP {code}") },
        Err(e) => Outcome::Failed { reason: classify(&e) },
    }
}

/// Servers whose settings Xray refuses to load, each with Xray's reason.
async fn rejected(bin: &std::path::Path, profiles: &[Profile], creds: &Credentials) -> Vec<(String, String)> {
    let checks: Vec<_> = profiles.iter().map(|p| (p.id.clone(), test_config(std::slice::from_ref(p), &[20000], creds).config)).collect();
    let bin = bin.to_path_buf();
    let found: Vec<Option<(String, String)>> = futures::stream::iter(checks)
        .map(|(id, config)| {
            let bin = bin.clone();
            async move { config_check(&bin, &config).await.err().map(|e| (id, format!("{e:#}"))) }
        })
        .buffer_unordered(8)
        .collect()
        .await;
    found.into_iter().flatten().collect()
}

pub async fn real_delay_all<F: FnMut(&TestResult) + Send>(bin: &std::path::Path, profiles: &[Profile], opts: &TestOptions, cancel: &CancellationToken, mut on_result: F) -> Result<Vec<TestResult>> {
    let Some(iface) = opts.interface.as_deref() else { return pass(bin, profiles, opts, None, cancel, &mut on_result).await };
    // Another VPN is on: test from the real adapter first, and retry only what failed through that VPN.
    let mut failed = Vec::new();
    let mut first = pass(bin, profiles, opts, Some(iface), cancel, &mut |r: &TestResult| {
        if matches!(r.outcome, Outcome::Failed { .. }) {
            failed.push(r.id.clone());
        } else {
            on_result(r);
        }
    })
    .await?;
    if failed.is_empty() {
        return Ok(first);
    }
    let retry: Vec<Profile> = profiles.iter().filter(|p| failed.contains(&p.id)).cloned().collect();
    let second = if cancel.is_cancelled() { Vec::new() } else { pass(bin, &retry, opts, None, cancel, &mut |_| {}).await.unwrap_or_default() };
    for r in first.iter_mut().filter(|r| failed.contains(&r.id)) {
        if let Some(s) = second.iter().find(|s| s.id == r.id && matches!(s.outcome, Outcome::Ok { .. })) {
            r.outcome = s.outcome.clone();
            r.via_vpn = true;
        }
        on_result(r);
    }
    Ok(first)
}

async fn pass(
    bin: &std::path::Path,
    profiles: &[Profile],
    opts: &TestOptions,
    iface: Option<&str>,
    cancel: &CancellationToken,
    on_result: &mut (dyn FnMut(&TestResult) + Send),
) -> Result<Vec<TestResult>> {
    let creds = Arc::new(Credentials::random());
    let mut results = Vec::with_capacity(profiles.len());
    let mut profiles = profiles.to_vec();
    let mut checked = false;
    let (mut child, runnable) = loop {
        let ports = free_ports(profiles.len())?;
        let plan = test_config_via(&profiles, &ports, &creds, iface);
        let mut runnable = Vec::new();
        for (id, port) in &plan.ports {
            match port {
                Some(p) => runnable.push((id.clone(), *p)),
                None if !checked => {
                    let r = TestResult { id: id.clone(), outcome: Outcome::Unsupported { reason: "This protocol is not supported by the engine yet".into() }, via_vpn: false };
                    on_result(&r);
                    results.push(r);
                }
                None => {}
            }
        }
        if runnable.is_empty() {
            return Ok(results);
        }
        let mut child = spawn(bin, &plan.config).await?;
        let Err(e) = wait_port_or_exit(&mut child, runnable[0].1, Duration::from_secs(10)).await else { break (child, runnable) };
        let _ = child.kill().await;
        if checked || cancel.is_cancelled() {
            return Err(e);
        }
        // One server Xray refuses stops the whole run, so take those out and test the rest.
        checked = true;
        profiles.retain(|p| runnable.iter().any(|(id, _)| *id == p.id));
        let bad = rejected(bin, &profiles, &creds).await;
        if bad.is_empty() {
            return Err(e);
        }
        for (id, reason) in &bad {
            let r = TestResult { id: id.clone(), outcome: Outcome::Failed { reason: reason.clone() }, via_vpn: false };
            on_result(&r);
            results.push(r);
        }
        profiles.retain(|p| !bad.iter().any(|(id, _)| *id == p.id));
    };

    let mut stream = futures::stream::iter(runnable)
        .map(|(id, port)| {
            let creds = creds.clone();
            let opts = opts.clone();
            let cancel = cancel.clone();
            async move {
                if let Some(mut hold) = opts.hold.clone() {
                    let _ = tokio::select! { r = hold.wait_for(|h| !*h) => r.map(|_| ()), _ = cancel.cancelled() => Ok(()) };
                }
                let outcome = tokio::select! { o = probe(port, &creds, &opts) => o, _ = cancel.cancelled() => Outcome::Cancelled };
                TestResult { id, outcome, via_vpn: false }
            }
        })
        .buffer_unordered(opts.concurrency.max(1));
    while let Some(r) = stream.next().await {
        on_result(&r);
        results.push(r);
    }
    let _ = child.kill().await;
    Ok(results)
}
