// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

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

/// Most working servers answer directly within this, so the fallback through another VPN rarely has to start.
const FALLBACK_AFTER: Duration = Duration::from_millis(150);

pub const DEFAULT_PROBE: &str = "https://www.gstatic.com/generate_204";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum Outcome {
    Ok {
        ms: u32,
    },
    /// The server answered at its address without a tunnel. Used for OpenVPN servers.
    Reachable {
        ms: u32,
    },
    Failed {
        reason: String,
    },
    Unsupported {
        reason: String,
    },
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
    /// While true (a connect is running), no new probe starts, so the connect isn't slowed down.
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

/// OpenVPN servers can't be tested through Xray, so this times the server's own answer to an OpenVPN hello, over UDP
/// or TCP. Servers that want tls-auth, tls-crypt or tls-crypt-v2 on every packet get a hello signed with the config's
/// key, so they answer too.
pub async fn reach_openvpn(p: &Profile, timeout: Duration) -> Outcome {
    use crate::ovpn_hello::{Wrap, hello, is_server_reset, wrap_of};
    let config = match &p.protocol {
        crate::model::Protocol::OpenVpn { config, .. } => config,
        _ => return Outcome::Unsupported { reason: "Not an OpenVPN server".into() },
    };
    let addr = match tokio::time::timeout(timeout, tokio::net::lookup_host((p.address.as_str(), p.port))).await {
        Ok(Ok(mut a)) => match a.next() {
            Some(a) => a,
            None => return Outcome::Failed { reason: "The server name did not resolve".into() },
        },
        Ok(Err(_)) => return Outcome::Failed { reason: "The server name did not resolve".into() },
        Err(_) => return Outcome::Failed { reason: "Name lookup timed out".into() },
    };
    let wrap = wrap_of(config);
    let session = rand::random::<[u8; 8]>();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    let start = Instant::now();
    if matches!(p.transport, crate::model::Transport::Udp) {
        if wrap == Wrap::Unknown {
            return Outcome::Unsupported { reason: "This UDP OpenVPN server can only be checked by connecting".into() };
        }
        let bind = if addr.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let Ok(sock) = tokio::net::UdpSocket::bind(bind).await else { return Outcome::Failed { reason: "No local UDP socket".into() } };
        // UDP can drop the hello, so it's sent again every second until the timeout, timed from the latest send.
        let mut buf = [0u8; 1500];
        let mut sent_at = start;
        for attempt in 1u32.. {
            let Some(packet) = hello(&wrap, session, attempt, now) else { break };
            if sock.send_to(&packet, addr).await.is_err() {
                return Outcome::Failed { reason: "The packet couldn't be sent".into() };
            }
            if attempt == 1 {
                sent_at = Instant::now();
            }
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                break;
            }
            match tokio::time::timeout(left.min(Duration::from_secs(1)), sock.recv_from(&mut buf)).await {
                Ok(Ok((n, _))) if is_server_reset(&buf[..n]) => return Outcome::Reachable { ms: sent_at.elapsed().as_millis() as u32 },
                Ok(Ok(_)) => return Outcome::Failed { reason: "Something answered, but not an OpenVPN server".into() },
                Ok(Err(_)) => return Outcome::Failed { reason: "No answer: blocked or offline".into() },
                Err(_) if start.elapsed() >= timeout => break,
                Err(_) => {}
            }
        }
        return Outcome::Failed { reason: "No answer: blocked or offline".into() };
    }
    let mut stream = match tokio::time::timeout(timeout, tokio::net::TcpStream::connect(addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return Outcome::Failed { reason: format!("No answer on port {}: {}", p.port, e.kind()) },
        Err(_) => return Outcome::Failed { reason: "No answer: blocked or offline".into() },
    };
    let connect_ms = start.elapsed().as_millis() as u32;
    // The ping is the server's own answer to an OpenVPN hello, not the TCP handshake: another VPN or a local proxy can
    // complete the handshake itself in a few milliseconds (Hotspot Shield showed 2 ms).
    let Some(packet) = hello(&wrap, session, 1, now) else { return Outcome::Reachable { ms: connect_ms } };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut framed = (packet.len() as u16).to_be_bytes().to_vec();
    framed.extend(&packet);
    let sent = Instant::now();
    if stream.write_all(&framed).await.is_err() {
        return Outcome::Reachable { ms: connect_ms };
    }
    // A signed hello can go unanswered when the server's wrap or key direction differs from what the config says,
    // while OpenVPN itself still connects. Those servers fall back to the TCP connect time, as in 0.2.6.
    let signed = !matches!(wrap, Wrap::None);
    let mut head = [0u8; 3];
    match tokio::time::timeout(timeout.min(Duration::from_secs(4)), stream.read_exact(&mut head)).await {
        Ok(Ok(_)) if is_server_reset(&head[2..]) => Outcome::Reachable { ms: sent.elapsed().as_millis() as u32 },
        Ok(Ok(_)) => Outcome::Failed { reason: "Something answered, but not an OpenVPN server".into() },
        _ if signed => Outcome::Reachable { ms: connect_ms },
        Ok(Err(_)) => Outcome::Failed { reason: "The server closed the connection".into() },
        Err(_) => Outcome::Failed { reason: "No answer: blocked or offline".into() },
    }
}

/// Every OpenVPN server in the list, a few at a time.
pub async fn reach_openvpn_all<F: FnMut(&TestResult) + Send>(profiles: &[Profile], opts: &TestOptions, cancel: &CancellationToken, mut on_result: F) {
    use futures::StreamExt;
    let mut s = futures::stream::iter(profiles.iter().cloned().map(|p| {
        let timeout = opts.timeout;
        async move {
            let outcome = tokio::select! { o = reach_openvpn(&p, timeout) => o, _ = cancel.cancelled() => Outcome::Cancelled };
            TestResult { id: p.id.clone(), outcome, via_vpn: false }
        }
    }))
    .buffer_unordered(opts.concurrency.clamp(1, 32));
    while let Some(r) = s.next().await {
        on_result(&r);
    }
}

/// Delay as other clients report it: the faster of two requests on one connection, since the first also pays for
/// the tunnel and TLS handshakes.
pub async fn measure_delay(client: &reqwest::Client, url: &str) -> Result<Result<u32, u16>, reqwest::Error> {
    measure(client, url, true).await
}

/// One request only, for a connect that just needs to know the server answers. Its time includes the handshakes.
pub async fn measure_once(client: &reqwest::Client, url: &str) -> Result<Result<u32, u16>, reqwest::Error> {
    measure(client, url, false).await
}

async fn measure(client: &reqwest::Client, url: &str, twice: bool) -> Result<Result<u32, u16>, reqwest::Error> {
    let start = Instant::now();
    let r = client.get(url).send().await?;
    let status = r.status();
    let _ = r.bytes().await;
    let first = start.elapsed().as_millis() as u32;
    if !status.is_success() {
        return Ok(Err(status.as_u16()));
    }
    if !twice {
        return Ok(Ok(first));
    }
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
    // Another VPN is on: the real adapter decides, and the other VPN is the fallback. The fallback starts shortly after,
    // for the servers that haven't answered directly yet, so a server that fails directly still costs one timeout, not
    // two. When every server answers directly within that wait, the fallback never starts.
    let answered = std::sync::Mutex::new(std::collections::HashSet::<String>::new());
    let direct_done = tokio::sync::Notify::new();
    let mut failed = Vec::new();
    let mut on_direct = |r: &TestResult| {
        if matches!(r.outcome, Outcome::Failed { .. }) {
            failed.push(r.id.clone());
        } else {
            answered.lock().unwrap_or_else(|e| e.into_inner()).insert(r.id.clone());
            on_result(r);
        }
    };
    let mut ignore = |_: &TestResult| {};
    let direct = async {
        let r = pass(bin, profiles, opts, Some(iface), cancel, &mut on_direct).await;
        direct_done.notify_one();
        r
    };
    let through_vpn = async {
        tokio::select! { _ = tokio::time::sleep(FALLBACK_AFTER) => {}, _ = direct_done.notified() => {} }
        let rest: Vec<Profile> = {
            let answered = answered.lock().unwrap_or_else(|e| e.into_inner());
            profiles.iter().filter(|p| !answered.contains(&p.id)).cloned().collect()
        };
        if rest.is_empty() {
            return Ok(Vec::new());
        }
        pass(bin, &rest, opts, None, cancel, &mut ignore).await
    };
    let (first, second) = tokio::join!(direct, through_vpn);
    let mut first = first?;
    let second = second.unwrap_or_default();
    if failed.is_empty() {
        return Ok(first);
    }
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
    // Not awaited: the results are in, and the process is gone a few ms later.
    let _ = child.start_kill();
    Ok(results)
}

#[cfg(test)]
mod delay_tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A local HTTP server that answers 204 on one kept-alive connection and counts the requests.
    async fn counting_server() -> (String, Arc<AtomicUsize>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/generate_204", l.local_addr().unwrap());
        let n = Arc::new(AtomicUsize::new(0));
        let count = n.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let count = count.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 1024];
                    while let Ok(k) = s.read(&mut chunk).await {
                        if k == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..k]);
                        while let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            buf.drain(..end + 4);
                            count.fetch_add(1, Ordering::SeqCst);
                            if s.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n").await.is_err() {
                                return;
                            }
                        }
                    }
                });
            }
        });
        (url, n)
    }

    #[tokio::test]
    async fn a_connect_check_sends_one_request_and_a_test_two() {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let (url, n) = counting_server().await;
        assert!(matches!(super::measure_once(&client, &url).await, Ok(Ok(_))));
        assert_eq!(n.load(Ordering::SeqCst), 1);
        let (url, n) = counting_server().await;
        assert!(matches!(super::measure_delay(&client, &url).await, Ok(Ok(_))));
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }
}
