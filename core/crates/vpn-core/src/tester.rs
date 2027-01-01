// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use futures::StreamExt;
use serde::Serialize;
pub use tokio_util::sync::CancellationToken;
pub type CancelToken = CancellationToken;

use crate::antifilter::Shaping;
use crate::model::Profile;
use crate::xray::config::{Credentials, test_config_via};
use crate::xray::core::config_check;
use crate::xray::process::{free_ports, spawn, wait_port_or_exit};

/// Most working servers answer directly within this, so the fallback through another VPN rarely has to start.
const FALLBACK_AFTER: Duration = Duration::from_millis(150);

pub const DEFAULT_PROBE: &str = "https://www.gstatic.com/generate_204";

/// Cloudflare's speed test endpoint. `{bytes}` in a download address becomes the size the user picked.
pub const DEFAULT_SPEED_URL: &str = "https://speed.cloudflare.com/__down?bytes={bytes}";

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
    /// The country sites see through it, when the test was asked to read it and it could.
    pub country: Option<String>,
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
    /// TLS hello splitting and the default fingerprint, the same as connects use, so a test predicts a connect.
    pub shaping: Shaping,
    /// Also look the test address up through the server, as VPN mode does. On while VPN mode is on.
    pub lookups: bool,
    /// After the delay, move a little data each way, so a server whose traffic stalls fails.
    pub flow: Option<FlowCheck>,
    /// Also read which country sites see through each server that answers, from this address (`warp::TRACE_URL`).
    pub country: Option<String>,
    /// For long lists on a phone: each server gets its second try on its own, without waiting for the others, and a
    /// silent server gives up its place to the next.
    pub eager: bool,
    /// Turns shared with the other tests running now, so together they stay within the limit.
    pub shared: Option<Arc<tokio::sync::Semaphore>>,
    /// What came in place of the server's TLS hello, filled in for a test of a single server.
    pub heard: Option<Heard>,
}

impl Default for TestOptions {
    fn default() -> Self {
        Self {
            concurrency: 16,
            timeout: Duration::from_secs(6),
            probe_url: DEFAULT_PROBE.to_string(),
            interface: None,
            hold: None,
            shaping: Shaping::default(),
            lookups: false,
            flow: None,
            country: None,
            eager: false,
            shared: None,
            heard: None,
        }
    }
}

/// What answered a TLS hello in the server's place, as filters do that block a name. The port opened first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instead {
    /// Something that isn't TLS, such as a plain HTTP page.
    PlainText,
    /// A reset. A broken server can do that too.
    Reset,
}

pub type Heard = Arc<std::sync::Mutex<Option<Instead>>>;

impl Instead {
    /// Reads it from a line of Xray's log. A reset while still opening the port says nothing about the name.
    fn in_line(line: &str) -> Option<Self> {
        if line.contains("first record does not look like a TLS handshake") {
            return Some(Self::PlainText);
        }
        // The first is Windows' wording, the second everyone else's.
        let reset = line.contains("forcibly closed") || line.contains("connection reset by peer");
        (reset && line.contains("read tcp ")).then_some(Self::Reset)
    }
}

/// Follows a test core's log for `Instead`. A plain answer outweighs a reset, since filters often send both.
async fn listen(out: tokio::process::ChildStdout, heard: Heard) {
    use tokio::io::AsyncBufReadExt;
    let mut lines = tokio::io::BufReader::new(out).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Some(i) = Instead::in_line(&line) {
            let mut h = heard.lock().unwrap_or_else(|e| e.into_inner());
            if *h != Some(Instead::PlainText) {
                *h = Some(i);
            }
        }
    }
}

/// The data check: a small download and upload through each server that answered. Filters in Iran let a connection's
/// first few packets through and then stall it, so a server can answer the delay test and still carry nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowCheck {
    pub down_url: String,
    pub down_bytes: u64,
    pub up_url: String,
    pub up_bytes: usize,
    /// For the download to start, and for the upload.
    pub limit: Duration,
    /// How long a download can go without new data before it counts as stalled.
    pub quiet: Duration,
    /// For the whole download.
    pub cap: Duration,
}

impl Default for FlowCheck {
    fn default() -> Self {
        Self {
            down_url: speed_url(DEFAULT_SPEED_URL, FLOW_DOWN_BYTES),
            down_bytes: FLOW_DOWN_BYTES,
            up_url: FLOW_UP_URL.into(),
            up_bytes: FLOW_UP_BYTES,
            limit: Duration::from_secs(6),
            quiet: Duration::from_secs(5),
            cap: Duration::from_secs(15),
        }
    }
}

/// About 45 full packets: far past the point where a stalled connection stops.
pub const FLOW_DOWN_BYTES: u64 = 64 * 1024;
pub const FLOW_UP_BYTES: usize = 32 * 1024;
/// Cloudflare's speed test takes uploads here.
pub const FLOW_UP_URL: &str = "https://speed.cloudflare.com/__up";

/// What a test says about a server whose data stopped partway.
pub const FLOW_STALLED: &str = "It answers, but its data stops after the first few packets, which is how a network slows a server it filters";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Moved,
    /// The data began and stopped, or an upload got nowhere after a download did.
    Stalled,
    /// The check's address didn't answer at all, as when a server refuses speed test sites. Says nothing about the server.
    Unknown,
}

/// Downloads, then uploads, on one connection through `client`.
pub async fn check_flow(client: &reqwest::Client, c: &FlowCheck) -> Flow {
    let cap = tokio::time::Instant::now() + c.cap;
    let mut resp = match tokio::time::timeout(c.limit, client.get(&c.down_url).send()).await {
        Ok(Ok(r)) if r.status().is_success() => r,
        _ => return Flow::Unknown,
    };
    let mut got = 0u64;
    while got < c.down_bytes {
        let quiet = tokio::time::Instant::now() + c.quiet;
        match tokio::time::timeout_at(quiet.min(cap), resp.chunk()).await {
            Ok(Ok(Some(chunk))) => got += chunk.len() as u64,
            // Still arriving when the time ran out: the line is slow, which the delay already shows.
            Err(_) if cap < quiet => return Flow::Unknown,
            _ => return Flow::Stalled,
        }
    }
    let body = vec![0u8; c.up_bytes];
    match tokio::time::timeout(c.limit, client.post(&c.up_url).body(body).send()).await {
        // Any answer, even a refusal, means the bytes went through.
        Ok(Ok(_)) => Flow::Moved,
        _ => Flow::Stalled,
    }
}

pub async fn tcp_ping(p: &Profile, timeout: Duration) -> Outcome {
    // Behind an entry server, the entry is the server this PC connects to.
    let p = &crate::chain::dialled(p);
    let addrs: Vec<std::net::SocketAddr> = match crate::doh::lookup(&p.address, timeout).await {
        Ok(ips) => ips.into_iter().take(8).map(|ip| (ip, p.port).into()).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return Outcome::Failed { reason: "Name lookup timed out".into() },
        Err(_) => return Outcome::Failed { reason: "The server name did not resolve".into() },
    };
    if addrs.is_empty() {
        return Outcome::Failed { reason: "The server name did not resolve".into() };
    }
    let start = Instant::now();
    // All at once, since the first address may be an IPv6 one this network can't reach.
    let any = futures::future::select_ok(addrs.into_iter().map(|a| Box::pin(tokio::net::TcpStream::connect(a))));
    match tokio::time::timeout(timeout, any).await {
        Ok(Ok(_)) => Outcome::Ok { ms: start.elapsed().as_millis() as u32 },
        Ok(Err(e)) => Outcome::Failed { reason: format!("No answer on port {}: {}", p.port, e.kind()) },
        Err(_) => Outcome::Failed { reason: "No answer: blocked or offline".into() },
    }
}

/// Whether the first thing a connection to this server does is open a TCP port. The others talk over UDP.
pub fn dials_tcp(p: &Profile) -> bool {
    use crate::model::{Protocol, Security, Transport};
    let p = &crate::chain::dialled(p);
    let http3 = matches!(&p.security, Security::Tls { alpn, .. } if alpn.iter().any(|a| a == "h3"));
    match &p.protocol {
        Protocol::Hysteria2 { .. } | Protocol::Wireguard { .. } | Protocol::OpenVpn { .. } => false,
        Protocol::Masque { http2, .. } => *http2,
        _ => !http3 && !matches!(p.transport, Transport::Kcp { .. } | Transport::Udp),
    }
}

/// Splits servers into those worth a real test and those whose port doesn't open, with the reason. A closed port
/// settles it in a moment, while a real test of a dead server takes its whole timeout.
pub async fn knock(profiles: Vec<Profile>, timeout: Duration, concurrency: usize, cancel: &CancellationToken) -> (Vec<Profile>, Vec<(Profile, String)>) {
    let mut stream = futures::stream::iter(profiles.into_iter().enumerate())
        .map(|(i, p)| async move {
            if !dials_tcp(&p) {
                return (i, p, None);
            }
            let outcome = tokio::select! { o = tcp_ping(&p, timeout) => o, _ = cancel.cancelled() => Outcome::Cancelled };
            let closed = match outcome {
                // Xray looks names up its own way, so a failed lookup here proves nothing.
                Outcome::Failed { reason } if reason.starts_with("No answer") => Some(reason),
                _ => None,
            };
            (i, p, closed)
        })
        .buffer_unordered(concurrency.max(1));
    let (mut open, mut closed) = (Vec::new(), Vec::new());
    while let Some((i, p, reason)) = stream.next().await {
        match reason {
            None => open.push((i, p)),
            Some(why) => closed.push((p, why)),
        }
    }
    open.sort_by_key(|(i, _)| *i);
    (open.into_iter().map(|(_, p)| p).collect(), closed)
}

/// Tells servers worth a real test from those whose port doesn't open, with the reason, each as soon as it's known. A
/// closed port settles it in a moment, while a real test of a dead server takes its whole timeout. One that stays
/// silent for `quick` lets the next start and is waited for on the side. Nothing is told about the ones a cancel ends.
pub async fn knock_each<F: FnMut(Profile, Option<String>)>(profiles: Vec<Profile>, quick: Duration, timeout: Duration, at_once: usize, cancel: &CancellationToken, mut tell: F) {
    let at_once = at_once.max(1);
    let turns = tokio::sync::Semaphore::new(at_once);
    let try_port = async |p: &Profile| match tcp_ping(p, timeout).await {
        // Xray looks names up its own way, so a failed lookup here proves nothing.
        Outcome::Failed { reason } if reason.starts_with("No answer") => Some(reason),
        _ => None,
    };
    let mut stream = futures::stream::iter(profiles)
        .map(|p| {
            let (turns, try_port) = (&turns, &try_port);
            async move {
                if !dials_tcp(&p) {
                    return (p, None);
                }
                let turn = turns.acquire().await;
                let started = Instant::now();
                let closed = {
                    let mut first = std::pin::pin!(try_port(&p));
                    match tokio::time::timeout(quick, &mut first).await {
                        Ok(closed) => closed,
                        Err(_) => {
                            drop(turn);
                            first.await
                        }
                    }
                };
                // A refusal can be a hiccup, so it gets a second try. Silence had its whole time.
                if closed.is_some() && started.elapsed() < timeout / 2 {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let again = try_port(&p).await;
                    return (p, again);
                }
                (p, closed)
            }
        })
        .buffer_unordered(at_once * 2);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return,
            next = stream.next() => match next {
                Some((p, closed)) => tell(p, closed),
                None => return,
            },
        }
    }
}

pub async fn tcp_ping_all<F: FnMut(&TestResult)>(profiles: &[Profile], opts: &TestOptions, cancel: &CancellationToken, mut on_result: F) -> Vec<TestResult> {
    let mut stream = futures::stream::iter(profiles.iter().cloned())
        .map(|p| {
            let timeout = opts.timeout;
            let cancel = cancel.clone();
            async move {
                let outcome = tokio::select! { o = tcp_ping(&p, timeout) => o, _ = cancel.cancelled() => Outcome::Cancelled };
                TestResult { id: p.id.clone(), outcome, via_vpn: false, country: None }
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

const NO_REPLY: &str = "No reply in time: blocked, offline or too slow";

fn classify(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        return NO_REPLY.into();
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
    let config = match &p.protocol {
        crate::model::Protocol::OpenVpn { config, .. } => config,
        _ => return Outcome::Unsupported { reason: "Not an OpenVPN server".into() },
    };
    let addr = match crate::doh::lookup(&p.address, timeout).await {
        Ok(ips) => match ips.first() {
            Some(ip) => (*ip, p.port).into(),
            None => return Outcome::Failed { reason: "The server name did not resolve".into() },
        },
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return Outcome::Failed { reason: "Name lookup timed out".into() },
        Err(_) => return Outcome::Failed { reason: "The server name did not resolve".into() },
    };
    hello_openvpn(config, addr, matches!(p.transport, crate::model::Transport::Udp), timeout).await
}

/// The hello of `reach_openvpn`, sent to one address over UDP or TCP and signed as `config` says.
pub async fn hello_openvpn(config: &str, addr: std::net::SocketAddr, udp: bool, timeout: Duration) -> Outcome {
    use crate::ovpn_hello::{Wrap, hello, is_server_reset, wrap_of};
    let wrap = wrap_of(config);
    let session = rand::random::<[u8; 8]>();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    let start = Instant::now();
    if udp {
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
        Ok(Err(e)) => return Outcome::Failed { reason: format!("No answer on port {}: {}", addr.port(), e.kind()) },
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
            TestResult { id: p.id.clone(), outcome, via_vpn: false, country: None }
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
    measure(client, url, true, &AtomicU32::new(0)).await
}

/// One request only, for a connect that just needs to know the server answers. Its time includes the handshakes.
pub async fn measure_once(client: &reqwest::Client, url: &str) -> Result<Result<u32, u16>, reqwest::Error> {
    measure(client, url, false, &AtomicU32::new(0)).await
}

/// `answered` gets the first request's time, for a caller that stops waiting during the second.
async fn measure(client: &reqwest::Client, url: &str, twice: bool, answered: &AtomicU32) -> Result<Result<u32, u16>, reqwest::Error> {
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
    answered.store(first.max(1), Ordering::Relaxed);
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

/// In an eager test, the servers waited for at once, beside the ones whose delay is being measured.
fn following(opts: &TestOptions) -> usize {
    if opts.eager { (opts.concurrency * 8).min(128) } else { 0 }
}

/// In an eager test, the servers checked for data and country at once.
const CHECKED: usize = 24;

/// In an eager test, how long a server can stay silent before its second try starts.
const SILENT: Duration = Duration::from_secs(2);

/// In an eager test, how long a finished result waits for its country.
const COUNTRY_GRACE: Duration = Duration::from_millis(400);

/// Who may measure now. A test takes one of its own turns before a shared one. It never has more servers waiting for
/// the shared turns than it has turns, so one that starts later gets every other turn at once.
struct Turns {
    own: tokio::sync::Semaphore,
    shared: Option<Arc<tokio::sync::Semaphore>>,
}

struct Turn<'a> {
    _shared: Option<tokio::sync::SemaphorePermit<'a>>,
    _own: tokio::sync::SemaphorePermit<'a>,
}

impl Turns {
    fn new(opts: &TestOptions) -> Self {
        Self { own: tokio::sync::Semaphore::new(opts.concurrency.max(1)), shared: opts.shared.clone() }
    }

    async fn take(&self) -> Option<Turn<'_>> {
        let own = self.own.acquire().await.ok()?;
        let shared = match &self.shared {
            Some(s) => Some(s.acquire().await.ok()?),
            None => None,
        };
        Some(Turn { _shared: shared, _own: own })
    }
}

/// Whether a connect ran since `hold` was last looked at. Waits for one that still runs.
async fn disturbed(hold: &mut tokio::sync::watch::Receiver<bool>) -> bool {
    if !*hold.borrow() && !hold.has_changed().unwrap_or(false) {
        return false;
    }
    let _ = hold.wait_for(|h| !*h).await;
    true
}

/// `measure_delay` with a second try: beside the first when that stays silent, or in a new turn when it fails, so
/// servers not tried yet go first.
async fn measure_eager(client: &reqwest::Client, opts: &TestOptions, turn: Turn<'_>, turns: &Turns) -> Result<u32, String> {
    let read = |r: Result<Result<u32, u16>, reqwest::Error>| match r {
        Ok(Ok(ms)) => Ok(ms),
        Ok(Err(code)) => Err(format!("The probe returned HTTP {code}")),
        Err(e) => Err(classify(&e)),
    };
    let answered = AtomicU32::new(0);
    let silent = SILENT.min(opts.timeout / 2);
    let mut first = std::pin::pin!(measure(client, &opts.probe_url, true, &answered));
    let early = tokio::time::timeout(silent, &mut first).await;
    drop(turn);
    let Ok(r) = early else {
        let second = std::pin::pin!(measure(client, &opts.probe_url, true, &answered));
        let both = async {
            match futures::future::select(first, second).await {
                futures::future::Either::Left((Ok(Ok(ms)), _)) | futures::future::Either::Right((Ok(Ok(ms)), _)) => Ok(ms),
                futures::future::Either::Left((_, other)) => read(other.await),
                futures::future::Either::Right((_, other)) => read(other.await),
            }
        };
        return tokio::time::timeout(opts.timeout - silent, both).await.unwrap_or_else(|_| match answered.load(Ordering::Relaxed) {
            0 => Err(NO_REPLY.into()),
            ms => Ok(ms),
        });
    };
    if let Ok(ms) = read(r) {
        return Ok(ms);
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let _turn = turns.take().await;
    read(measure_delay(client, &opts.probe_url).await)
}

/// A server's delay, then whether it carries data, with the country it leads to read meanwhile. An eager test gives
/// up `turn` early, so the next server needn't wait for the rest.
async fn probe(port: u16, creds: &Credentials, opts: &TestOptions, turn: Turn<'_>, turns: &Turns, checks: &tokio::sync::Semaphore) -> (Outcome, Option<String>) {
    let failed = |reason: String| (Outcome::Failed { reason }, None);
    let proxy = match reqwest::Proxy::all(format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)) {
        Ok(p) => p,
        Err(e) => return failed(e.to_string()),
    };
    let client = match reqwest::Client::builder().proxy(proxy.clone()).timeout(opts.timeout).build() {
        Ok(c) => c,
        Err(e) => return failed(e.to_string()),
    };
    // Otherwise the turn is kept to the end.
    let (ms, _turn) = if opts.eager {
        match measure_eager(&client, opts, turn, turns).await {
            Ok(ms) => (ms, None),
            Err(reason) => return failed(reason),
        }
    } else {
        match measure_delay(&client, &opts.probe_url).await {
            Ok(Ok(ms)) => (ms, Some(turn)),
            Ok(Err(code)) => return failed(format!("The probe returned HTTP {code}")),
            Err(e) => return failed(classify(&e)),
        }
    };
    let country = async {
        match &opts.country {
            Some(url) => country_through(port, creds, url).await,
            None => None,
        }
    };
    if !opts.eager {
        return tokio::join!(carries(ms, port, creds, opts, proxy, &client), country);
    }
    let _check = checks.acquire().await;
    let carried = async {
        match carries(ms, port, creds, opts, proxy.clone(), &client).await {
            Outcome::Failed { .. } => carries(ms, port, creds, opts, proxy, &client).await,
            outcome => outcome,
        }
    };
    match futures::future::select(std::pin::pin!(carried), std::pin::pin!(country)).await {
        futures::future::Either::Left((outcome, country)) => (outcome, tokio::time::timeout(COUNTRY_GRACE, country).await.ok().flatten()),
        futures::future::Either::Right((country, carried)) => (carried.await, country),
    }
}

/// Name lookups and a little data each way through a server that answered in `ms`.
async fn carries(ms: u32, port: u16, creds: &Credentials, opts: &TestOptions, proxy: reqwest::Proxy, client: &reqwest::Client) -> Outcome {
    if opts.lookups
        && let Err(e) = lookups(port, creds, client, opts).await
    {
        // The app translates the reason only as an exact sentence, so the detail goes to the log.
        tracing::info!("a test passed its probe, but its lookups failed: {e:#}");
        return Outcome::Failed { reason: format!("{LOOKUPS_FAILED}.") };
    }
    if let Some(flow) = &opts.flow {
        // Its own client: the delay test's time limit is shorter than the data check may need.
        let flowing = match reqwest::Client::builder().proxy(proxy).build() {
            Ok(c) => check_flow(&c, flow).await,
            Err(_) => Flow::Unknown,
        };
        match flowing {
            Flow::Stalled => return Outcome::Failed { reason: format!("{FLOW_STALLED}.") },
            Flow::Unknown => tracing::info!("the data check's address didn't answer through a server, so only its delay counts"),
            Flow::Moved => {}
        }
    }
    Outcome::Ok { ms }
}

/// How long reading a server's country may take, so a slow answer doesn't hold its result back for long.
const COUNTRY_TIMEOUT: Duration = Duration::from_secs(4);

/// The country sites see through a test's local port.
async fn country_through(port: u16, creds: &Credentials, url: &str) -> Option<String> {
    let proxy = format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass);
    match tokio::time::timeout(COUNTRY_TIMEOUT, crate::warp::trace_at(url, Some(&proxy))).await {
        Ok(Ok((exit, _))) => exit.country,
        _ => None,
    }
}

/// What a test says about a server that carries traffic but not VPN mode's name lookups.
pub const LOOKUPS_FAILED: &str = "It connects, but name lookups through it failed, and VPN mode needs them. App ports and Whole PC may still work";

/// The test address's name looked up through the server the two ways VPN mode's Xray asks, both at once: DNS over TCP
/// to 8.8.8.8 and over HTTPS from dns.google. Either answering is enough, as it is in VPN mode.
async fn lookups(port: u16, creds: &Credentials, client: &reqwest::Client, opts: &TestOptions) -> Result<()> {
    let Some(host) = crate::dnscheck::host_of(&opts.probe_url) else { return Ok(()) };
    type Lookup<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<u32>> + Send + 'a>>;
    let tcp: Lookup = Box::pin(crate::dnscheck::lookup_tcp(port, creds, (TCP_RESOLVER, 53), &host, opts.timeout));
    let https: Lookup = Box::pin(crate::dnscheck::lookup_https(client, HTTPS_RESOLVER, &host));
    futures::future::select_ok([tcp, https]).await.map(drop)
}

/// The resolvers in `TUN_DNS`, as the test asks them.
const TCP_RESOLVER: std::net::Ipv4Addr = std::net::Ipv4Addr::new(8, 8, 8, 8);
const HTTPS_RESOLVER: &str = "https://dns.google/dns-query";

async fn rejected(bin: &std::path::Path, profiles: &[Profile], creds: &Credentials, shaping: &Shaping) -> Vec<(String, String)> {
    let checks: Vec<_> = profiles.iter().map(|p| (p.id.clone(), test_config_via(std::slice::from_ref(p), &[20000], creds, None, shaping).config)).collect();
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
        // With the shared turns, the servers failing directly would hold up the same ones here.
        let opts = TestOptions { shared: None, heard: None, ..opts.clone() };
        pass(bin, &rest, &opts, None, cancel, &mut ignore).await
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
            r.country = s.country.clone();
        }
        on_result(r);
    }
    Ok(first)
}

pub(crate) async fn pass(
    bin: &std::path::Path,
    profiles: &[Profile],
    opts: &TestOptions,
    iface: Option<&str>,
    cancel: &CancellationToken,
    on_result: &mut (dyn FnMut(&TestResult) + Send),
) -> Result<Vec<TestResult>> {
    let creds = Arc::new(Credentials::random());
    let mut results = Vec::with_capacity(profiles.len());
    let mut early = |id: String, outcome: Outcome| {
        let r = TestResult { id, outcome, via_vpn: false, country: None };
        on_result(&r);
        results.push(r);
    };
    let Some((mut child, runnable)) = launch(bin, profiles, &creds, iface, &opts.shaping, opts.heard.is_some(), cancel, &mut early).await? else { return Ok(results) };
    // Only then: outside Windows, Xray ends as soon as it writes to a pipe nobody holds.
    let listening = opts.heard.clone().and_then(|h| Some(tokio::spawn(listen(child.stdout.take()?, h))));
    let turns = Turns::new(opts);
    let checks = tokio::sync::Semaphore::new(CHECKED);
    let mut stream = futures::stream::iter(runnable)
        .map(|(id, port)| {
            let checks = &checks;
            let creds = creds.clone();
            let mut opts = opts.clone();
            // Every round trip through a name server is slow.
            if profiles.iter().any(|p| p.id == id && crate::dns_route::server::asked(p)) {
                opts.timeout *= 3;
            }
            let cancel = cancel.clone();
            let turns = &turns;
            async move {
                let Some(turn) = turns.take().await else { return TestResult { id, outcome: Outcome::Cancelled, via_vpn: false, country: None } };
                let mut hold = opts.hold.clone();
                if let Some(hold) = &mut hold {
                    let _ = tokio::select! { r = hold.wait_for(|h| !*h) => r.map(|_| ()), _ = cancel.cancelled() => Ok(()) };
                    hold.mark_unchanged();
                }
                let tried = async {
                    let r = probe(port, &creds, &opts, turn, turns, checks).await;
                    // A connect changes routes and DNS, so a server that failed meanwhile gets a fresh try. Other tests
                    // have their own second round.
                    if let (true, Outcome::Failed { .. }, Some(hold)) = (opts.eager, &r.0, &mut hold)
                        && disturbed(hold).await
                        && let Some(turn) = turns.take().await
                    {
                        return probe(port, &creds, &opts, turn, turns, checks).await;
                    }
                    r
                };
                let (outcome, country) = tokio::select! { o = tried => o, _ = cancel.cancelled() => (Outcome::Cancelled, None) };
                TestResult { id, outcome, via_vpn: false, country }
            }
        })
        .buffer_unordered(opts.concurrency.max(1) + following(opts));
    while let Some(r) = stream.next().await {
        on_result(&r);
        results.push(r);
    }
    // Xray writes its log a moment after it closes a connection.
    if let Some(heard) = opts.heard.as_ref().filter(|_| results.iter().any(|r| matches!(r.outcome, Outcome::Failed { .. }))) {
        for _ in 0..10 {
            if cancel.is_cancelled() || heard.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }
    // Not awaited: the results are in, and the process is gone a few ms later.
    let _ = child.start_kill();
    if let Some(l) = listening {
        // Its last lines may still be on their way.
        let _ = tokio::time::timeout(Duration::from_millis(500), l).await;
    }
    Ok(results)
}

/// One Xray that stays up to ask the same few servers again and again.
pub struct Watch {
    _child: tokio::process::Child,
    /// A local proxy per server, in the order given.
    proxies: Vec<String>,
}

/// How long a server has to answer before the next one is asked too.
const NEXT_ASKED: Duration = Duration::from_millis(700);

impl Watch {
    pub async fn start(bin: &std::path::Path, profiles: &[Profile], opts: &TestOptions, iface: Option<&str>) -> Result<Option<Self>> {
        let creds = Credentials::random();
        let Some((mut child, ports)) = launch(bin, profiles, &creds, iface, &opts.shaping, false, &CancellationToken::new(), &mut |_, _| {}).await? else { return Ok(None) };
        // It may run for minutes, and a full pipe would stop it.
        if let Some(mut out) = child.stdout.take() {
            tokio::spawn(async move { tokio::io::copy(&mut out, &mut tokio::io::sink()).await });
        }
        let proxies = ports.iter().map(|(_, port)| format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass)).collect();
        Ok(Some(Self { _child: child, proxies }))
    }

    /// Whether one of them answers a request on a new connection within `limit`. The next is asked only when the one
    /// before keeps it waiting.
    pub async fn answers(&self, probe_url: &str, limit: Duration) -> bool {
        let ask = |(i, proxy): (usize, &String)| {
            let (proxy, wait) = (proxy.clone(), NEXT_ASKED * i as u32);
            Box::pin(async move {
                tokio::time::sleep(wait).await;
                let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(&proxy)?).timeout(limit.saturating_sub(wait)).build()?;
                anyhow::ensure!(measure_once(&client, probe_url).await?.is_ok(), "refused");
                Ok(())
            })
        };
        !self.proxies.is_empty() && futures::future::select_ok(self.proxies.iter().enumerate().map(ask)).await.is_ok()
    }
}

/// Starts one Xray with a local port per server. Servers it can't run are reported through `early` (unsupported
/// protocols, and servers Xray refuses) and left out. None when no server is left to test.
#[allow(clippy::too_many_arguments)]
async fn launch(
    bin: &std::path::Path,
    profiles: &[Profile],
    creds: &Credentials,
    iface: Option<&str>,
    shaping: &Shaping,
    heard: bool,
    cancel: &CancellationToken,
    early: &mut (dyn FnMut(String, Outcome) + Send),
) -> Result<Option<(tokio::process::Child, Vec<(String, u16)>)>> {
    let mut profiles: Vec<Profile> = futures::stream::iter(profiles).map(crate::doh::dialable).buffered(128).collect().await;
    let mut checked = false;
    loop {
        let ports = free_ports(profiles.len())?;
        let mut plan = test_config_via(&profiles, &ports, creds, iface, shaping);
        if heard {
            // Xray names what went wrong with a connection only at this level.
            plan.config["log"]["loglevel"] = "info".into();
        }
        let mut runnable = Vec::new();
        for (id, port) in &plan.ports {
            match port {
                Some(p) => runnable.push((id.clone(), *p)),
                None if !checked && profiles.iter().any(|p| p.id == *id && crate::chain::missing_entry(p).is_some()) => {
                    let country = profiles.iter().find(|p| p.id == *id).and_then(crate::chain::missing_entry).unwrap_or_default();
                    early(id.clone(), Outcome::Failed { reason: crate::xray::config::ConfigError::NoEntry(country.into()).to_string() });
                }
                None if !checked => early(id.clone(), Outcome::Unsupported { reason: "This protocol is not supported by the engine yet".into() }),
                None => {}
            }
        }
        if runnable.is_empty() {
            return Ok(None);
        }
        let mut child = spawn(bin, &plan.config).await?;
        let Err(e) = wait_port_or_exit(&mut child, runnable[0].1, Duration::from_secs(10)).await else { return Ok(Some((child, runnable))) };
        let _ = child.kill().await;
        if checked || cancel.is_cancelled() {
            return Err(e);
        }
        // One server Xray refuses stops the whole run, so take those out and test the rest.
        checked = true;
        profiles.retain(|p| runnable.iter().any(|(id, _)| *id == p.id));
        let bad = rejected(bin, &profiles, creds, shaping).await;
        // Nothing wrong with the servers: another app may have taken one of the ports. New ones, once.
        if bad.is_empty() && !e.to_string().contains("stopped while starting") {
            return Err(e);
        }
        for (id, reason) in &bad {
            early(id.clone(), Outcome::Failed { reason: reason.clone() });
        }
        profiles.retain(|p| !bad.iter().any(|(id, _)| *id == p.id));
    }
}

/// One download: what arrived and how fast. The clock starts at the first body byte, so the tunnel, TLS and the
/// server's wait before sending don't count against the speed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SpeedSample {
    pub bytes: u64,
    pub ms: u32,
    pub bytes_per_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum SpeedOutcome {
    Ok { bytes_per_sec: u64, bytes: u64, ms: u32 },
    Failed { reason: String },
    Unsupported { reason: String },
    Cancelled,
}

impl From<Result<SpeedSample, String>> for SpeedOutcome {
    fn from(r: Result<SpeedSample, String>) -> Self {
        match r {
            Ok(s) => SpeedOutcome::Ok { bytes_per_sec: s.bytes_per_sec, bytes: s.bytes, ms: s.ms },
            Err(reason) => SpeedOutcome::Failed { reason },
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpeedResult {
    pub id: String,
    pub outcome: SpeedOutcome,
}

#[derive(Debug, Clone)]
pub struct SpeedOptions {
    /// May hold `{bytes}`, which becomes `max_bytes`.
    pub url: String,
    pub max_bytes: u64,
    pub max_time: Duration,
    /// Servers measured at once. Bandwidth is shared, so more than one skews the results.
    pub concurrency: usize,
    /// While true (a connect is running), no new download starts.
    pub hold: Option<tokio::sync::watch::Receiver<bool>>,
    /// The adapter Xray reaches the servers through, as with delay tests. None lets Windows route it.
    pub interface: Option<String>,
    pub shaping: Shaping,
    /// Stop as soon as the speed holds still, and open the next servers' connections meanwhile.
    pub quick: bool,
    pub progress: Option<tokio::sync::mpsc::UnboundedSender<SpeedNow>>,
}

/// A download on its way: how fast it is now. Nothing has arrived yet while it's 0.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedNow {
    pub id: String,
    pub bytes_per_sec: u64,
}

impl Default for SpeedOptions {
    fn default() -> Self {
        Self {
            url: DEFAULT_SPEED_URL.into(),
            max_bytes: 10_000_000,
            max_time: Duration::from_secs(10),
            concurrency: 1,
            hold: None,
            interface: None,
            shaping: Shaping::default(),
            quick: false,
            progress: None,
        }
    }
}

/// The download address with the size filled in.
pub fn speed_url(template: &str, bytes: u64) -> String {
    template.replace("{bytes}", &bytes.to_string())
}

/// Downloads until `max_bytes` arrived, the body ends or `max_time` (counted from the request) runs out. A download
/// cut short by the time limit still gives a speed from what arrived. An error status or no data at all is a failure.
pub async fn download_speed(client: &reqwest::Client, url: &str, max_bytes: u64, max_time: Duration) -> Result<SpeedSample, String> {
    download(client, url, &SpeedOptions { max_bytes, max_time, ..Default::default() }, "").await
}

/// The bytes that had arrived at each moment of a download, for its speed right now.
#[derive(Default)]
struct Pace(std::collections::VecDeque<(Duration, u64)>);

impl Pace {
    const STEP: Duration = Duration::from_millis(50);
    const STRETCH: Duration = Duration::from_millis(600);
    /// The start of a download, while it still gathers speed, doesn't count.
    const LEAST: Duration = Duration::from_millis(1500);
    const MOST: Duration = Duration::from_secs(4);

    fn add(&mut self, at: Duration, bytes: u64) -> bool {
        if self.0.back().is_some_and(|(t, _)| at < *t + Self::STEP) {
            return false;
        }
        self.0.push_back((at, bytes));
        while self.0.front().is_some_and(|(t, _)| *t + Self::STRETCH * 3 < at) {
            self.0.pop_front();
        }
        true
    }

    /// Bytes a second between two moments, `back` and `until` before the last one.
    fn rate(&self, back: Duration, until: Duration) -> Option<f64> {
        let last = self.0.back()?.0;
        let find = |ago: Duration| self.0.iter().rev().find(|(t, _)| *t + ago <= last).copied();
        let (a, b) = (find(back)?, find(until)?);
        (b.0 > a.0).then(|| (b.1 - a.1) as f64 / (b.0 - a.0).as_secs_f64())
    }

    fn now(&self) -> Option<f64> {
        let first = self.0.front()?.0;
        let last = self.0.back()?.0;
        self.rate(Self::STRETCH.min(last - first), Duration::ZERO)
    }

    /// Whether the speed held still, or never will.
    fn settled(&self) -> bool {
        let Some((at, _)) = self.0.back() else { return false };
        if *at >= Self::MOST {
            return true;
        }
        let (Some(new), Some(old)) = (self.rate(Self::STRETCH, Duration::ZERO), self.rate(Self::STRETCH * 2, Self::STRETCH)) else { return false };
        *at >= Self::LEAST && (new - old).abs() <= new.max(old) * 0.08
    }
}

pub async fn download(client: &reqwest::Client, url: &str, opts: &SpeedOptions, id: &str) -> Result<SpeedSample, String> {
    /// A quick test gives up on a server that sends nothing for this long.
    const PATIENCE: Duration = Duration::from_secs(5);
    let (max_bytes, max_time) = (opts.max_bytes, opts.max_time);
    let tell = |bytes_per_sec: u64| {
        if let Some(to) = &opts.progress {
            let _ = to.send(SpeedNow { id: id.to_string(), bytes_per_sec });
        }
    };
    tell(0);
    let mut pace = Pace::default();
    let sent = Instant::now();
    let deadline = tokio::time::Instant::now() + max_time;
    let begin = if opts.quick { deadline.min(tokio::time::Instant::now() + PATIENCE) } else { deadline };
    let mut resp = match tokio::time::timeout_at(begin, client.get(url).send()).await {
        Err(_) => return Err("No reply in time: blocked, offline or too slow".into()),
        Ok(Err(e)) => return Err(classify(&e)),
        Ok(Ok(r)) => r,
    };
    if !resp.status().is_success() {
        return Err(format!("The download address returned HTTP {}", resp.status().as_u16()));
    }
    let (mut total, mut timed) = (0u64, 0u64);
    let mut first: Option<Instant> = None;
    loop {
        match tokio::time::timeout_at(deadline, resp.chunk()).await {
            Ok(Ok(Some(chunk))) => {
                let n = chunk.len() as u64;
                total += n;
                // The first chunk starts the clock, so only what comes after it is timed.
                if first.is_none() {
                    first = Some(Instant::now());
                } else {
                    timed += n;
                }
                if (opts.quick || opts.progress.is_some()) && pace.add(first.map_or(Duration::ZERO, |f| f.elapsed()), timed) {
                    if let Some(now) = pace.now() {
                        tell(now as u64);
                    }
                    if opts.quick && pace.settled() {
                        break;
                    }
                }
                if total >= max_bytes {
                    break;
                }
            }
            Ok(Ok(None)) | Err(_) => break,
            Ok(Err(e)) if total == 0 => return Err(classify(&e)),
            // Cut off midway: what arrived still says how fast it came.
            Ok(Err(_)) => break,
        }
    }
    let Some(first) = first else {
        return Err(if tokio::time::Instant::now() >= deadline { "No data arrived in time: blocked, offline or too slow".into() } else { "The download address sent no data".into() });
    };
    let elapsed = first.elapsed();
    let ms = elapsed.as_millis().max(1) as u64;
    // One chunk only: nothing timed after the first byte, so fall back to the whole request.
    let whole = if timed > 0 { timed * 1000 / ms } else { total * 1000 / (sent.elapsed().as_millis().max(1) as u64) };
    // What it settled at, without the start.
    let bytes_per_sec = if opts.quick { pace.rate(Pace::STRETCH * 2, Duration::ZERO).map_or(whole, |r| r as u64) } else { whole };
    Ok(SpeedSample { bytes: total, ms: ms.min(u32::MAX as u64) as u32, bytes_per_sec })
}

/// A client for speed tests: no overall timeout, since `download_speed` keeps its own time limit.
pub fn speed_client(proxy: Option<&str>) -> Result<reqwest::Client, String> {
    let b = reqwest::Client::builder().connect_timeout(Duration::from_secs(10));
    let b = match proxy {
        Some(p) => b.proxy(reqwest::Proxy::all(p).map_err(|e| e.to_string())?),
        None => b.no_proxy(),
    };
    b.build().map_err(|e| e.to_string())
}

const AHEAD: usize = 4;

/// Download speed through each server, one Xray for all of them. One server at a time unless `concurrency` says
/// otherwise, in the order given.
pub async fn speed_all<F: FnMut(&SpeedResult) + Send>(bin: &std::path::Path, profiles: &[Profile], opts: &SpeedOptions, cancel: &CancellationToken, mut on_result: F) -> Result<Vec<SpeedResult>> {
    let creds = Credentials::random();
    let mut results = Vec::with_capacity(profiles.len());
    let mut early = |id: String, outcome: Outcome| {
        let outcome = match outcome {
            Outcome::Unsupported { reason } => SpeedOutcome::Unsupported { reason },
            Outcome::Failed { reason } => SpeedOutcome::Failed { reason },
            _ => return,
        };
        let r = SpeedResult { id, outcome };
        on_result(&r);
        results.push(r);
    };
    let Some((mut child, runnable)) = launch(bin, profiles, &creds, opts.interface.as_deref(), &opts.shaping, false, cancel, &mut early).await? else { return Ok(results) };
    let url = speed_url(&opts.url, opts.max_bytes);
    // A quick run connects to the next servers while one downloads, so the line stays with one and no time is lost.
    let ahead = if opts.quick { AHEAD } else { 0 };
    let line = tokio::sync::Semaphore::new(opts.concurrency.max(1));
    let work = futures::stream::iter(runnable)
        .map(|(id, port)| {
            let proxy = format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass);
            let (url, opts, cancel, line) = (url.clone(), opts.clone(), cancel.clone(), &line);
            async move {
                if let Some(mut hold) = opts.hold.clone() {
                    let _ = tokio::select! { r = hold.wait_for(|h| !*h) => r.map(|_| ()), _ = cancel.cancelled() => Ok(()) };
                }
                if cancel.is_cancelled() {
                    return SpeedResult { id, outcome: SpeedOutcome::Cancelled };
                }
                let outcome = match speed_client(Some(&proxy)) {
                    Ok(client) => {
                        let run = async {
                            if opts.quick && opts.url.contains("{bytes}") {
                                match tokio::time::timeout(opts.max_time.min(Duration::from_secs(6)), client.get(speed_url(&opts.url, 1)).send()).await {
                                    Err(_) => return Err("No reply in time: blocked, offline or too slow".to_string()),
                                    Ok(Err(e)) => return Err(classify(&e)),
                                    Ok(Ok(r)) => drop(r.bytes().await),
                                }
                            }
                            let _mine = line.acquire().await;
                            download(&client, &url, &opts, &id).await
                        };
                        tokio::select! { r = run => r.into(), _ = cancel.cancelled() => SpeedOutcome::Cancelled }
                    }
                    Err(reason) => SpeedOutcome::Failed { reason },
                };
                SpeedResult { id, outcome }
            }
        })
        .boxed();
    let many = opts.concurrency.max(1);
    let mut stream = if opts.quick { work.buffer_unordered(many + ahead).boxed() } else { work.buffered(many).boxed() };
    while let Some(r) = stream.next().await {
        on_result(&r);
        results.push(r);
    }
    let _ = child.start_kill();
    Ok(results)
}

/// Services people on filtered networks check a server against, and a small page that shows each one opens. OpenAI's
/// API answers 401 to a request without a key, and 403 where it refuses the server's country.
pub const SERVICES: [(&str, &str); 4] = [
    ("telegram", "https://web.telegram.org/favicon.ico"),
    ("youtube", "https://www.youtube.com/generate_204"),
    ("instagram", "https://www.instagram.com/favicon.ico"),
    ("chatgpt", "https://api.openai.com/v1/models"),
];

/// How a service did through a server.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "reach", rename_all = "lowercase")]
pub enum Reach {
    Opens {
        ms: u32,
    },
    /// It answered, but refuses the country the server is in.
    Refused,
    Fails,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ServiceCheck {
    pub service: String,
    #[serde(flatten)]
    pub reach: Reach,
}

/// Opens each service through `client` at once. The first request pays for the tunnel and TLS handshakes, so the time
/// is the faster of two more on the same connection.
pub async fn check_services(client: &reqwest::Client, services: &[(&str, &str)], timeout: Duration) -> Vec<ServiceCheck> {
    let ask = |url: String| async move {
        let start = Instant::now();
        let r = tokio::time::timeout(timeout, client.get(url).send()).await.ok()?.ok()?;
        let status = r.status().as_u16();
        let ms = start.elapsed().as_millis().min(u32::MAX as u128) as u32;
        // Read to its end, so the connection stays open for the next one.
        let _ = tokio::time::timeout(timeout, r.bytes()).await;
        Some((status, ms))
    };
    futures::future::join_all(services.iter().map(|(name, url)| async move {
        let reach = match ask(url.to_string()).await {
            Some((403 | 451, _)) => Reach::Refused,
            Some((_, first)) => {
                let mut ms = first;
                for _ in 0..2 {
                    let Some((_, again)) = ask(url.to_string()).await else { break };
                    ms = ms.min(again);
                }
                Reach::Opens { ms }
            }
            None => Reach::Fails,
        };
        ServiceCheck { service: (*name).to_string(), reach }
    }))
    .await
}

/// Which of `SERVICES` open through one server.
pub async fn services_of(bin: &std::path::Path, p: &Profile, opts: &TestOptions, cancel: &CancellationToken) -> Result<Vec<ServiceCheck>> {
    let creds = Credentials::random();
    let mut why = None;
    let mut early = |_: String, o: Outcome| {
        if let Outcome::Failed { reason } | Outcome::Unsupported { reason } = o {
            why = Some(reason);
        }
    };
    let launched = launch(bin, std::slice::from_ref(p), &creds, opts.interface.as_deref(), &opts.shaping, false, cancel, &mut early).await?;
    let Some((mut child, runnable)) = launched else { anyhow::bail!("{}", why.unwrap_or_else(|| "The engine couldn't start for this server".into())) };
    let Some((_, port)) = runnable.first() else {
        let _ = child.start_kill();
        anyhow::bail!("{}", why.unwrap_or_else(|| "This protocol is not supported by the engine yet".into()));
    };
    let proxy = format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass);
    let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(&proxy)?).redirect(reqwest::redirect::Policy::none()).build()?;
    let out = tokio::select! { r = check_services(&client, &SERVICES, opts.timeout) => r, () = cancel.cancelled() => Vec::new() };
    let _ = child.start_kill();
    Ok(out)
}

#[cfg(test)]
mod delay_tests {
    #[tokio::test]
    async fn a_service_that_refuses_the_country_is_told_apart() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let line = String::from_utf8_lossy(&buf[..n]).to_string();
                    let reply: &[u8] = if line.starts_with("GET /refuse") { b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n" } else { b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n" };
                    let _ = s.write_all(reply).await;
                });
            }
        });
        let (ok, no) = (format!("{base}/ok"), format!("{base}/refuse"));
        let services = [("a", ok.as_str()), ("b", no.as_str()), ("c", "http://127.0.0.1:1/")];
        let got = super::check_services(&reqwest::Client::new(), &services, std::time::Duration::from_secs(3)).await;
        assert!(matches!(got[0].reach, super::Reach::Opens { .. }), "a 401 still shows it opens");
        assert_eq!(got[1].reach, super::Reach::Refused);
        assert_eq!(got[2].reach, super::Reach::Fails);
    }

    /// The first answer on a connection comes late, as it does behind a tunnel and TLS.
    #[tokio::test]
    async fn a_service_is_timed_without_the_handshakes() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    while s.read(&mut buf).await.is_ok_and(|n| n > 0) {
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
                    }
                });
            }
        });
        let got = super::check_services(&reqwest::Client::new(), &[("a", url.as_str())], std::time::Duration::from_secs(5)).await;
        assert!(matches!(got[0].reach, super::Reach::Opens { ms } if ms < 300), "{got:?}");
    }

    /// Feeds a download of `rate` bytes a second at each moment, and says when the speed counts as settled.
    fn settles(rate: impl Fn(f64) -> f64) -> (u64, f64) {
        let (mut pace, mut bytes) = (super::Pace::default(), 0f64);
        for ms in (0..10_000u64).step_by(50) {
            bytes += rate(ms as f64 / 1000.0) * 0.05;
            pace.add(std::time::Duration::from_millis(ms), bytes as u64);
            if pace.settled() {
                return (ms, pace.rate(super::Pace::STRETCH * 2, std::time::Duration::ZERO).unwrap());
            }
        }
        panic!("never settled")
    }

    #[test]
    fn a_quick_speed_test_stops_once_the_speed_holds_still() {
        let (ms, got) = settles(|t| if t < 0.5 { 2e6 * t } else { 1e6 });
        assert!(ms <= 1_800 && (got - 1e6).abs() < 3e4, "{ms} ms, {got}");
        let (ms, _) = settles(|t| if ((t * 2.0) as u64).is_multiple_of(2) { 4e5 } else { 2e6 });
        assert!(ms <= 4_000, "a jumpy line is measured for four seconds at most: {ms}");
    }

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
    async fn a_closed_port_is_found_without_a_real_test() {
        use super::{CancellationToken, Duration, dials_tcp, knock, knock_each};
        let link = |l: &str| crate::parse::parse_link(l).unwrap();
        let open = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let shut = {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            l.local_addr().unwrap().port()
        };
        let a = link(&format!("trojan://pw@127.0.0.1:{}?sni=a.example#a", open.local_addr().unwrap().port()));
        let b = link(&format!("trojan://pw@127.0.0.1:{shut}?sni=b.example#b"));
        // QUIC says nothing about a TCP port, so it always gets the real test.
        let c = link(&format!("hysteria2://pw@127.0.0.1:{shut}?sni=c.example#c"));
        assert!(dials_tcp(&a) && !dials_tcp(&c));
        let (go, closed) = knock(vec![b.clone(), a.clone(), c.clone()], Duration::from_secs(5), 8, &CancellationToken::new()).await;
        assert_eq!(go.iter().map(|p| &p.id).collect::<Vec<_>>(), [&a.id, &c.id]);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].0.id, b.id);
        let mut told = Vec::new();
        knock_each(vec![b.clone(), a.clone(), c.clone()], Duration::from_millis(700), Duration::from_secs(5), 8, &CancellationToken::new(), |p, closed| told.push((p.id, closed.is_some()))).await;
        assert_eq!(told.last(), Some(&(b.id.clone(), true)), "the open ones aren't kept waiting");
        told.pop();
        told.sort();
        let mut open = [(a.id, false), (c.id, false)];
        open.sort();
        assert_eq!(told, open);
        let stopped = CancellationToken::new();
        stopped.cancel();
        knock_each(vec![b], Duration::from_millis(700), Duration::from_secs(5), 8, &stopped, |p, _| panic!("{} was told after a cancel", p.id)).await;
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

    #[test]
    fn the_test_asks_the_resolvers_vpn_mode_asks() {
        assert_eq!(crate::xray::config::TUN_DNS, [format!("tcp://{}", super::TCP_RESOLVER).as_str(), super::HTTPS_RESOLVER]);
    }
}

#[cfg(test)]
mod speed_tests {
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A local HTTP server that answers every request with `status` and a body of `size` bytes, sent in 64 KB pieces
    /// with `gap` between them.
    async fn body_server(status: u16, size: u64, gap: Duration) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/down", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let _ = s.read(&mut buf).await;
                    let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
                    if s.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    let piece = vec![7u8; 64 * 1024];
                    let mut left = size;
                    while left > 0 {
                        let n = left.min(piece.len() as u64) as usize;
                        if s.write_all(&piece[..n]).await.is_err() {
                            return;
                        }
                        left -= n as u64;
                        if !gap.is_zero() {
                            tokio::time::sleep(gap).await;
                        }
                    }
                });
            }
        });
        url
    }

    fn client() -> reqwest::Client {
        super::speed_client(None).unwrap()
    }

    #[tokio::test]
    async fn a_whole_body_under_the_cap_is_counted() {
        let url = body_server(200, 1_000_000, Duration::ZERO).await;
        let s = super::download_speed(&client(), &url, 5_000_000, Duration::from_secs(10)).await.unwrap();
        assert_eq!(s.bytes, 1_000_000);
        assert!(s.bytes_per_sec > 0);
    }

    #[tokio::test]
    async fn a_big_body_stops_at_the_cap() {
        let url = body_server(200, 50_000_000, Duration::ZERO).await;
        let s = super::download_speed(&client(), &url, 2_000_000, Duration::from_secs(10)).await.unwrap();
        // It stops at the first read past the cap. Reads can join several pieces, so allow up to 1 MB more.
        assert!(s.bytes >= 2_000_000 && s.bytes < 3_000_000, "{}", s.bytes);
    }

    #[tokio::test]
    async fn the_time_limit_ends_a_slow_download_with_what_arrived() {
        let url = body_server(200, 10_000_000, Duration::from_millis(100)).await;
        let started = std::time::Instant::now();
        let s = super::download_speed(&client(), &url, 10_000_000, Duration::from_millis(800)).await.unwrap();
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(s.bytes > 0 && s.bytes < 10_000_000, "{}", s.bytes);
        // About 640 KB a second; well under a fast local download.
        assert!(s.bytes_per_sec < 2_000_000, "{}", s.bytes_per_sec);
    }

    #[tokio::test]
    async fn an_error_status_fails_with_the_code() {
        let url = body_server(503, 10, Duration::ZERO).await;
        let e = super::download_speed(&client(), &url, 1_000_000, Duration::from_secs(5)).await.unwrap_err();
        assert!(e.contains("503"), "{e}");
    }

    #[tokio::test]
    async fn an_empty_body_fails() {
        let url = body_server(200, 0, Duration::ZERO).await;
        let e = super::download_speed(&client(), &url, 1_000_000, Duration::from_secs(5)).await.unwrap_err();
        assert!(e.contains("no data"), "{e}");
    }

    /// How the data check's local server behaves.
    #[derive(Clone, Copy)]
    enum Serve {
        Fine,
        /// Sends the headers and 10 KB of the body, then nothing.
        StallDown,
        /// Keeps sending at this many milliseconds a KB.
        Slow(u64),
        /// Downloads work, uploads get no answer.
        StallUp,
        Refuse,
    }

    async fn flow_server(serve: Serve) -> super::FlowCheck {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 8192];
                    loop {
                        let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
                            match s.read(&mut chunk).await {
                                Ok(0) | Err(_) => return,
                                Ok(k) => buf.extend_from_slice(&chunk[..k]),
                            }
                            continue;
                        };
                        let head = String::from_utf8_lossy(&buf[..end]).to_string();
                        buf.drain(..end + 4);
                        if head.starts_with("POST") {
                            let len: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                            while buf.len() < len {
                                match s.read(&mut chunk).await {
                                    Ok(0) | Err(_) => return,
                                    Ok(k) => buf.extend_from_slice(&chunk[..k]),
                                }
                            }
                            buf.drain(..len);
                            if matches!(serve, Serve::StallUp) {
                                tokio::time::sleep(Duration::from_secs(30)).await;
                                return;
                            }
                            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
                            continue;
                        }
                        match serve {
                            Serve::Refuse => {
                                let _ = s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").await;
                            }
                            Serve::StallDown => {
                                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 65536\r\n\r\n").await;
                                let _ = s.write_all(&[7u8; 10 * 1024]).await;
                                tokio::time::sleep(Duration::from_secs(30)).await;
                                return;
                            }
                            Serve::Slow(ms) => {
                                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 65536\r\n\r\n").await;
                                for _ in 0..64 {
                                    if s.write_all(&[7u8; 1024]).await.is_err() {
                                        return;
                                    }
                                    tokio::time::sleep(Duration::from_millis(ms)).await;
                                }
                            }
                            Serve::Fine | Serve::StallUp => {
                                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 65536\r\n\r\n").await;
                                let _ = s.write_all(&[7u8; 65536]).await;
                            }
                        }
                    }
                });
            }
        });
        super::FlowCheck {
            down_url: format!("{base}/down"),
            down_bytes: 65536,
            up_url: format!("{base}/up"),
            up_bytes: 32 * 1024,
            limit: Duration::from_millis(1500),
            quiet: Duration::from_millis(1000),
            cap: Duration::from_millis(2500),
        }
    }

    #[tokio::test]
    async fn the_data_check_tells_a_stalled_server_from_a_working_one() {
        use super::{Flow, check_flow};
        assert_eq!(check_flow(&client(), &flow_server(Serve::Fine).await).await, Flow::Moved);
        assert_eq!(check_flow(&client(), &flow_server(Serve::StallDown).await).await, Flow::Stalled);
        assert_eq!(check_flow(&client(), &flow_server(Serve::StallUp).await).await, Flow::Stalled);
        // Slow but steady data isn't a stall, whether or not it finishes in time.
        assert_eq!(check_flow(&client(), &flow_server(Serve::Slow(10)).await).await, Flow::Moved);
        assert_eq!(check_flow(&client(), &flow_server(Serve::Slow(100)).await).await, Flow::Unknown);
        // A server that refuses the check's address isn't blamed for it.
        assert_eq!(check_flow(&client(), &flow_server(Serve::Refuse).await).await, Flow::Unknown);
    }

    /// Answers only the first request of the first connection, after `ms`.
    async fn answers_once(ms: u64) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        tokio::spawn(async move {
            let mut open = Vec::new();
            while let Ok((mut s, _)) = l.accept().await {
                if open.is_empty() {
                    let _ = s.read(&mut [0u8; 2048]).await;
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    let _ = s.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").await;
                }
                open.push(s);
            }
        });
        url
    }

    #[tokio::test]
    async fn an_eager_test_keeps_the_time_of_a_slow_first_answer() {
        let opts = super::TestOptions { probe_url: answers_once(800).await, timeout: Duration::from_secs(2), eager: true, ..Default::default() };
        let turns = super::Turns::new(&opts);
        let turn = turns.take().await.unwrap();
        let ms = super::measure_eager(&client(), &opts, turn, &turns).await.unwrap();
        assert!((700..2000).contains(&ms), "{ms}");
    }

    #[tokio::test]
    async fn a_connect_during_a_try_earns_a_fresh_one() {
        let (tx, mut rx) = tokio::sync::watch::channel(false);
        assert!(!super::disturbed(&mut rx).await);
        // It started and ended during the try.
        tx.send(true).unwrap();
        tx.send(false).unwrap();
        assert!(super::disturbed(&mut rx).await);
        assert!(!super::disturbed(&mut rx).await);
        // It still runs, so the fresh try waits for it.
        tx.send(true).unwrap();
        let end = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            tx.send(false).unwrap();
        };
        assert!(tokio::join!(super::disturbed(&mut rx), end).0);
    }

    #[test]
    fn the_size_goes_into_the_address() {
        assert_eq!(super::speed_url(super::DEFAULT_SPEED_URL, 10_000_000), "https://speed.cloudflare.com/__down?bytes=10000000");
        assert_eq!(super::speed_url("https://example.com/10MB.bin", 5), "https://example.com/10MB.bin");
    }
}
