// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The loopback relay Xray connects through for a server dialled with a decoy. It holds the hello until a server has
//! answered it, so a way that fails costs a second here and Xray never notices.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::task::JoinSet;

use super::{NAME, REAL_ADAPTER, Relay, sys, tls};

const COPY: usize = 64 * 1024;
const CONNECT: Duration = Duration::from_secs(5);
/// The next way starts when the one before hasn't been answered by then.
const STAGGER: Duration = Duration::from_millis(900);
/// Between the decoy and the rest, as long as Wi-Fi may hold a packet back.
const SETTLE: Duration = Duration::from_millis(30);
/// Most hellos fit in one packet with this much.
const MOST: usize = 1400;
/// Hops the decoy ends before the server, since the way there may get shorter.
const MARGIN: u8 = 2;
const MOST_MARGIN: u8 = 6;
/// How long a measured distance holds.
const HOP_HOLDS: Duration = Duration::from_secs(6 * 3600);
/// How long lower TTLs get to answer after the first one did.
const HOP_SLACK: Duration = Duration::from_millis(150);
/// An address of Cloudflare where networks in Iran let `NAME` through (December 2026). Cloudflare answers for its
/// sites on every address of its own.
const CLOUDFLARE: IpAddr = IpAddr::V4(Ipv4Addr::new(188, 114, 99, 0));

/// Whether the system reports on its connections. Without that there's no telling when the decoy left, or on macOS where
/// it goes. Windows has it since Windows 10 1703. macOS also lets only root send one.
pub fn supported() -> bool {
    static YES: LazyLock<bool> = LazyLock::new(|| {
        let Ok(l) = std::net::TcpListener::bind("127.0.0.1:0") else { return false };
        let Ok(s) = l.local_addr().and_then(std::net::TcpStream::connect) else { return false };
        #[cfg(target_os = "macos")]
        return l.accept().is_ok_and(|(other, _)| sys::can_send(sys::raw(&s), sys::raw(&other)));
        #[cfg(not(target_os = "macos"))]
        sys::info(sys::raw(&s)).is_some()
    });
    *YES
}

pub fn listen() -> Result<Relay> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    l.set_nonblocking(true)?;
    let relay = Relay { port: l.local_addr()?.port(), pass: hex::encode(rand::random::<[u8; 16]>()) };
    let l = TcpListener::from_std(l)?;
    let pass = relay.pass.clone();
    tokio::spawn(async move {
        loop {
            match l.accept().await {
                Ok((c, _)) => {
                    let pass = pass.clone();
                    tokio::spawn(async move {
                        if let Err(e) = serve(c, &pass).await {
                            tracing::debug!("decoy: {e:#}");
                        }
                    });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    });
    Ok(relay)
}

/// SOCKS5 with a password, CONNECT only. The user name is the adapter to leave through, or "-" for Windows' choice.
async fn greet(c: &mut TcpStream, pass: &str) -> Result<(String, String, u16)> {
    let head: [u8; 2] = read(c).await?;
    let mut methods = vec![0; head[1] as usize];
    c.read_exact(&mut methods).await?;
    ensure!(head[0] == 5 && methods.contains(&2), "not a SOCKS5 login");
    c.write_all(&[5, 2]).await?;
    let [_, n] = read(c).await?;
    let user = text(c, n).await?;
    let [n] = read(c).await?;
    let given = text(c, n).await?;
    if given.len() != pass.len() || given.bytes().zip(pass.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) != 0 {
        let _ = c.write_all(&[1, 1]).await;
        bail!("wrong password");
    }
    c.write_all(&[1, 0]).await?;
    let [_, cmd, _, kind] = read(c).await?;
    ensure!(cmd == 1, "only CONNECT");
    let host = match kind {
        1 => IpAddr::from(read::<4>(c).await?).to_string(),
        4 => IpAddr::from(read::<16>(c).await?).to_string(),
        3 => {
            let [n] = read(c).await?;
            text(c, n).await?
        }
        _ => bail!("no such address type"),
    };
    let port = u16::from_be_bytes(read(c).await?);
    // Said before anything is dialled: the hello has to come first.
    c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok((user, host, port))
}

async fn read<const N: usize>(c: &mut TcpStream) -> Result<[u8; N]> {
    let mut b = [0; N];
    c.read_exact(&mut b).await?;
    Ok(b)
}

async fn text(c: &mut TcpStream, n: u8) -> Result<String> {
    let mut b = vec![0; n as usize];
    c.read_exact(&mut b).await?;
    Ok(String::from_utf8(b)?)
}

/// The first hello, whole. Nothing else is let through, so the relay is no way around the kill switch for other apps.
async fn read_hello(c: &mut TcpStream) -> Result<Vec<u8>> {
    let mut b = Vec::with_capacity(2048);
    loop {
        ensure!(c.read_buf(&mut b).await? > 0, "closed before its hello");
        match tls::record_len(&b) {
            Some(n) if b.len() == n => return Ok(b),
            Some(n) if b.len() > n => bail!("more than a hello"),
            None if b.len() > 5 => bail!("not a TLS hello"),
            _ => {}
        }
    }
}

async fn serve(mut c: TcpStream, pass: &str) -> Result<()> {
    c.set_nodelay(true)?;
    let ((adapter, host, port), hello) = tokio::time::timeout(Duration::from_secs(10), async {
        let to = greet(&mut c, pass).await?;
        Ok::<_, anyhow::Error>((to, read_hello(&mut c).await?))
    })
    .await
    .context("no hello in time")??;
    let adapter = index_of(adapter).await?;
    let addresses = look_up(&host, port).await?;
    let (mut s, first) = race(ways(adapter, &addresses), hello.into()).await.with_context(|| format!("{host}:{port}"))?;
    c.write_all(&first).await?;
    let (mut from_app, mut to_app) = c.split();
    let (from_server, mut to_server) = s.split();
    let up = async {
        // After a HelloRetryRequest the hello comes once more, name and all.
        let mut b = vec![0; 16 * 1024];
        let n = from_app.read(&mut b).await?;
        let at = if n > 6 && b[0] == 0x14 { 6 } else { 0 };
        match tls::split_name(&b[at..n]) {
            Some(cut) => to_server.write_all(&[&b[..at], &cut].concat()).await?,
            None => to_server.write_all(&b[..n]).await?,
        }
        drop(b);
        tokio::io::copy_buf(&mut BufReader::with_capacity(COPY, from_app), &mut to_server).await?;
        to_server.shutdown().await
    };
    let down = async {
        tokio::io::copy_buf(&mut BufReader::with_capacity(COPY, from_server), &mut to_app).await?;
        to_app.shutdown().await
    };
    tokio::try_join!(up, down)?;
    Ok(())
}

async fn index_of(adapter: String) -> Result<Option<u32>> {
    if adapter == "-" {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || {
        let name = if adapter == REAL_ADAPTER {
            let all = crate::netenv::adapters()?;
            let found = crate::netenv::internet_adapter(&all);
            // Left to Windows, the connection would go back into the tunnel.
            ensure!(!cfg!(windows) || found.is_some() || !all.iter().any(|a| a.up && crate::netenv::is_own(&a.name)), "no adapter leads to the internet");
            found
        } else {
            Some(adapter)
        };
        name.map(|n| sys::adapter_index(&n).with_context(|| format!("no adapter named {n}"))).transpose()
    })
    .await?
}

/// The server's addresses, IPv4 first. A blocked name often gets a made-up private address, which doesn't count.
async fn look_up(host: &str, port: u16) -> Result<Vec<SocketAddr>> {
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    // WARP's sign-up, whose name some networks give a wrong address for.
    if host == crate::warp::API_HOST {
        return Ok(crate::warp::API_ADDRESSES.map(|ip| (ip, port).into()).to_vec());
    }
    let system = async {
        let found: Vec<IpAddr> = tokio::net::lookup_host((host, port)).await.map_err(|e| e.to_string())?.map(|a| a.ip()).collect();
        let real: Vec<IpAddr> = found.into_iter().filter(|ip| !crate::xray::config::on_local_network(&ip.to_string())).collect();
        if real.is_empty() { Err("no usable address".to_string()) } else { Ok(real) }
    };
    let mut ips = crate::race::with_backup(Duration::from_secs(1), system, crate::doh::doh(host)).await.map_err(anyhow::Error::msg)?;
    ips.sort_by_key(|ip| ip.is_ipv6());
    Ok(ips.into_iter().take(2).map(|ip| SocketAddr::new(ip, port)).collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Try {
    pub adapter: Option<u32>,
    pub to: SocketAddr,
    pub settle: Duration,
}

/// Kept for an address behind an adapter.
type PerAdapter<A, T> = LazyLock<Mutex<HashMap<(Option<u32>, A), T>>>;

/// The way that last worked for a server, by adapter and its own address.
static WORKED: PerAdapter<SocketAddr, Try> = LazyLock::new(Mutex::default);

fn on_cloudflare(ip: IpAddr) -> bool {
    // WARP answers on addresses of its own only.
    matches!(ip, IpAddr::V4(ip) if crate::cfscan::in_ranges(ip) && !matches!(ip.octets(), [162, 159, 192..=199, _]))
}

/// Whether another address may answer for this one.
pub async fn goes_past(host: &str, port: u16) -> bool {
    let fronted = |ip: IpAddr| on_cloudflare(ip) && crate::cfscan::PORTS.contains(&port);
    if let Ok(ip) = host.trim_matches(['[', ']']).parse() {
        return fronted(ip);
    }
    let Ok(Ok(found)) = tokio::time::timeout(Duration::from_secs(2), tokio::net::lookup_host((host, port))).await else { return false };
    let found: Vec<IpAddr> = found.map(|a| a.ip()).collect();
    found.iter().any(|ip| fronted(*ip)) || !found.is_empty() && found.iter().all(|ip| crate::xray::config::on_local_network(&ip.to_string()))
}

/// The ways to try, best first.
fn ways(adapter: Option<u32>, addresses: &[SocketAddr]) -> Vec<Try> {
    let mut to: Vec<SocketAddr> = addresses.to_vec();
    if let Some(a) = addresses.iter().find(|a| on_cloudflare(a.ip()) && crate::cfscan::PORTS.contains(&a.port())) {
        to.insert(0, SocketAddr::new(CLOUDFLARE, a.port()));
        to.dedup();
    }
    // The second round waits longer before the rest, for a line that holds packets back.
    let mut list: Vec<Try> = [SETTLE, 5 * SETTLE].into_iter().flat_map(|settle| to.iter().map(move |to| Try { adapter, to: *to, settle })).collect();
    let known = addresses.first().and_then(|a| WORKED.lock().unwrap_or_else(PoisonError::into_inner).get(&(adapter, *a)).copied());
    if let Some(at) = known.and_then(|k| list.iter().position(|t| *t == k)) {
        list[..=at].rotate_right(1);
    }
    list.truncate(4);
    list
}

/// Tries the ways one after another without waiting for a slow one to fail. The first answer wins and the others are
/// dropped.
async fn race(ways: Vec<Try>, hello: Arc<[u8]>) -> Result<(TcpStream, Vec<u8>)> {
    let own = ways.iter().map(|t| t.to).find(|a| a.ip() != CLOUDFLARE).or(ways.first().map(|t| t.to));
    let mut left = ways.into_iter();
    let mut running = JoinSet::new();
    let mut why = anyhow::anyhow!("no way to try");
    loop {
        if let Some(t) = left.next() {
            let hello = hello.clone();
            running.spawn(async move { (t, attempt(t, &hello).await) });
        }
        let wait = if left.len() > 0 { STAGGER } else { Duration::from_secs(60) };
        match tokio::time::timeout(wait, running.join_next()).await {
            Err(_) => {}
            Ok(None) => return Err(why),
            Ok(Some(r)) => match r? {
                (t, Ok(done)) => {
                    if let Some(own) = own {
                        WORKED.lock().unwrap_or_else(PoisonError::into_inner).insert((t.adapter, own), t);
                    }
                    return Ok(done);
                }
                (t, Err(e)) => why = e.context(format!("through {}", t.to)),
            },
        }
    }
}

/// A distance measured from one local address. Another network means another one.
#[derive(Clone, Copy)]
struct Hop {
    from: IpAddr,
    hops: u8,
    margin: u8,
    at: Instant,
}

type Slot = Arc<tokio::sync::Mutex<Option<Hop>>>;
static HOPS: PerAdapter<IpAddr, Slot> = LazyLock::new(Mutex::default);

/// How far the server is. Connections to the same address wait for one measurement and share it.
async fn distance(t: Try, slot: &Slot, from: Option<IpAddr>) -> Result<Hop> {
    let mut known = slot.lock().await;
    if let Some(h) = known.filter(|h| h.at.elapsed() < HOP_HOLDS && from.is_none_or(|f| f == h.from)) {
        return Ok(h);
    }
    *known = None;
    let (hops, from) = match measure(t, 1..=32).await {
        Some(h) => h,
        None => measure(t, 33..=64).await.context("its distance could not be measured")?,
    };
    let h = Hop { from, hops, margin: MARGIN, at: Instant::now() };
    *known = Some(h);
    Ok(h)
}

fn socket(t: Try, ttl: Option<u8>) -> Result<TcpSocket> {
    let v6 = t.to.is_ipv6();
    let s = if v6 { TcpSocket::new_v6() } else { TcpSocket::new_v4() }?;
    if let Some(i) = t.adapter {
        sys::bind_adapter(sys::raw(&s), i, v6)?;
    }
    if let Some(ttl) = ttl {
        sys::set_ttl(sys::raw(&s), ttl, v6)?;
    }
    Ok(s)
}

/// The lowest TTL that still reaches the server, with one connection for each TTL, all at once.
async fn measure(t: Try, ttls: std::ops::RangeInclusive<u8>) -> Option<(u8, IpAddr)> {
    let mut asking = JoinSet::new();
    for ttl in ttls {
        let s = socket(t, Some(ttl)).ok()?;
        asking.spawn(async move {
            let s = s.connect(t.to).await.ok()?;
            let from = s.local_addr().ok()?.ip();
            // Closed with a reset, so nothing stays open at the server.
            let _ = s.set_zero_linger();
            Some((ttl, from))
        });
    }
    let started = Instant::now();
    let mut until = tokio::time::Instant::now() + Duration::from_millis(2500);
    let mut best: Option<(u8, IpAddr)> = None;
    while let Ok(Some(r)) = tokio::time::timeout_at(until, asking.join_next()).await {
        let Some(found) = r.ok().flatten() else { continue };
        if best.is_none() {
            until = tokio::time::Instant::now() + HOP_SLACK.max(started.elapsed() / 2);
        }
        if best.is_none_or(|b| found.0 < b.0) {
            best = Some(found);
        }
    }
    best
}

enum Heard {
    Server(Vec<u8>),
    /// The server took the decoy: it ended too late.
    Decoy,
}

async fn attempt(t: Try, hello: &[u8]) -> Result<(TcpStream, Vec<u8>)> {
    let slot = HOPS.lock().unwrap_or_else(PoisonError::into_inner).entry((t.adapter, t.to.ip())).or_default().clone();
    loop {
        // The distance is measured while the connection opens.
        let open = async { Ok::<_, anyhow::Error>(tokio::time::timeout(CONNECT, socket(t, None)?.connect(t.to)).await.context("no answer")??) };
        let (s, hop) = tokio::join!(open, distance(t, &slot, None));
        let s = s?;
        let hop = distance(t, &slot, Some(s.local_addr()?.ip())).await.or(hop)?;
        let ttl = hop.hops.checked_sub(hop.margin).filter(|n| *n > 0).context("the server is too near for a decoy")?;
        sys::keep_alive(sys::raw(&s));
        match say_hello(t, s, hello, ttl).await {
            Ok((s, Heard::Server(first))) => return Ok((s, first)),
            Ok((_, Heard::Decoy)) => {
                let mut known = slot.lock().await;
                // Another connection may have shortened it already.
                if let Some(h) = known.as_mut().filter(|h| h.hops - h.margin >= ttl) {
                    h.margin = h.hops - ttl + 1;
                    ensure!(h.margin <= MOST_MARGIN, "the decoy always reaches the server");
                }
            }
            Err(e) => {
                // Measured afresh next time.
                *slot.lock().await = None;
                return Err(e);
            }
        }
    }
}

async fn say_hello(t: Try, s: TcpStream, hello: &[u8], ttl: u8) -> Result<(TcpStream, Heard)> {
    let info = sys::info(sys::raw(&s)).context("no numbers of the connection")?;
    let p = tls::plan(hello, NAME, MOST.min(info.mss)).context("this hello can't be split for a decoy")?;
    let theirs = tls::session_id(&p.decoy).map(<[u8]>::to_vec);
    let s = Arc::new(s);
    // Held until the bytes are out, even when this attempt is dropped meanwhile.
    let held = s.clone();
    tokio::task::spawn_blocking(move || sys::send_decoy(sys::raw(&*held), &p.real, p.decoy, &p.tail, ttl, t.to.is_ipv6(), t.settle)).await??;
    let mut s = Arc::into_inner(s).context("the connection is still in use")?;
    let mut first = Vec::with_capacity(4096);
    let silent = Duration::from_secs(1).max(4 * info.rtt);
    // The session id is in the first 76 bytes.
    while first.len() < 76 && first.first().is_none_or(|b| *b == 0x16) {
        ensure!(tokio::time::timeout(silent, s.read_buf(&mut first)).await.context("silence after the decoy")?? > 0, "closed after the decoy");
    }
    ensure!(first[0] == 0x16, "the server refused the hello");
    let heard = if theirs.is_some() && tls::session_id(&first).map(<[u8]>::to_vec) == theirs { Heard::Decoy } else { Heard::Server(first) };
    Ok((s, heard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloudflare_servers_get_the_open_address_first() {
        let own: SocketAddr = "104.16.1.1:443".parse().unwrap();
        let w = ways(None, &[own]);
        assert_eq!(w.iter().map(|t| t.to.ip()).collect::<Vec<_>>(), [CLOUDFLARE, own.ip(), CLOUDFLARE, own.ip()]);
        // A port Cloudflare doesn't pass on, WARP, and a server of its own.
        for a in ["104.16.1.1:8444", "162.159.198.2:443", "203.0.113.9:443"] {
            assert!(ways(None, &[a.parse().unwrap()]).iter().all(|t| t.to.ip() != CLOUDFLARE), "{a}");
        }
    }

    #[tokio::test]
    async fn only_some_closed_servers_are_worth_a_decoy() {
        for (host, port, want) in [("104.16.1.1", 443, true), ("104.16.1.1", 8444, false), ("162.159.198.2", 443, false), ("203.0.113.9", 443, false), ("127.0.0.1", 443, false)] {
            assert_eq!(goes_past(host, port).await, want, "{host}:{port}");
        }
    }

    #[test]
    fn the_way_that_worked_goes_first() {
        let own: SocketAddr = "104.17.2.2:443".parse().unwrap();
        let good = ways(None, &[own])[3];
        WORKED.lock().unwrap().insert((None, own), good);
        let w = ways(None, &[own]);
        assert_eq!((w[0], w.len()), (good, 4));
        assert_ne!(ways(Some(7), &[own])[0], good, "another adapter is another network");
    }

    #[tokio::test]
    async fn the_relay_wants_its_password_and_a_hello() {
        let r = listen().unwrap();
        const TO: &[u8] = &[5, 1, 0, 1, 127, 0, 0, 1, 0, 9];
        let ask = |pass: String, then: Vec<u8>| async move {
            let mut c = TcpStream::connect(("127.0.0.1", r.port)).await.unwrap();
            let login = [&[5, 1, 2, 1, 1, b'-', pass.len() as u8], pass.as_bytes()].concat();
            c.write_all(&login).await.unwrap();
            c.write_all(&then).await.unwrap();
            let mut got = Vec::new();
            let _ = c.read_to_end(&mut got).await;
            got
        };
        assert_eq!(ask("wrong".into(), Vec::new()).await, [5, 2, 1, 1]);
        assert_eq!(ask(r.pass.clone(), [TO, b"GET / HTTP/1.1"].concat()).await, [5, 2, 1, 0, 5, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    }
}
