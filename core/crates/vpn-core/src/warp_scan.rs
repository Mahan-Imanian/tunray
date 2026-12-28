// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Finds WARP connections that work on this internet connection. Filtered networks let some of Cloudflare's addresses,
//! ports and TLS names through and not others, and that differs between networks, so this tries many at once, connects
//! afresh to the best ones, and sends data through the winner before it counts.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rand::Rng;
use rand::seq::{IndexedRandom, SliceRandom};
use tokio_util::sync::CancellationToken;

use crate::antifilter::Shaping;
use crate::model::Profile;
use crate::routing::Routing;
use crate::tester::{self, Outcome, TestOptions};
use crate::warp::{self, Keys, Options};
use crate::xray::config::{Credentials, LocalInbound, Tuning};
use crate::xray::process::free_ports;

/// The ways to reach WARP, each tried side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lane {
    Wireguard,
    Http2,
    Http3,
}

impl Lane {
    pub const ALL: [Lane; 3] = [Lane::Wireguard, Lane::Http2, Lane::Http3];

    pub fn code(self) -> &'static str {
        match self {
            Lane::Wireguard => "wireguard",
            Lane::Http2 => "http2",
            Lane::Http3 => "http3",
        }
    }

    /// What the server is called in the list.
    pub fn label(self) -> &'static str {
        match self {
            Lane::Wireguard => "WireGuard",
            Lane::Http2 => "HTTP/2",
            Lane::Http3 => "HTTP/3",
        }
    }

    pub fn of(o: &Options) -> Lane {
        match (o.wireguard, o.http2) {
            (true, _) => Lane::Wireguard,
            (_, true) => Lane::Http2,
            _ => Lane::Http3,
        }
    }
}

/// Tried at once in a round, by lane.
const PER_ROUND: [(Lane, usize); 3] = [(Lane::Wireguard, 12), (Lane::Http2, 10), (Lane::Http3, 8)];
const MAX_ROUNDS: usize = 8;
/// A round starts this long after the one before, without waiting for its slowest tries to time out.
const ROUND_GAP: Duration = Duration::from_millis(1200);
/// Working ones of a lane that are enough to stop looking there.
const ENOUGH: usize = 3;
/// Once a lane has enough, how long the others get to catch up.
const CATCH_UP: Duration = Duration::from_millis(2000);
/// Once anything works, how long until the search goes on with what it has.
const PATIENCE: Duration = Duration::from_millis(4000);
const PROBE_TIMEOUT: Duration = Duration::from_millis(4500);
/// The best ones of a lane that are connected to afresh.
const FINALISTS: usize = 3;
/// Fresh connections each finalist makes.
pub const CHECKS: usize = 3;
const CHECK_TIMEOUT: Duration = Duration::from_millis(4500);

const UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";
/// The first piece. Each one after it is twice as big.
const UPLOAD_CHUNK: usize = 64 * 1024;
/// At most 4 MB, or as much as fits in the time.
const UPLOAD_CHUNKS: usize = 6;
const UPLOAD_TIME: Duration = Duration::from_secs(2);
/// A chunk that takes longer than this is stuck.
const UPLOAD_STALL: Duration = Duration::from_secs(7);

/// TLS names for HTTP/2. The first goes through almost everywhere Cloudflare itself does, so it gets half the tries.
const NAMES: [&str; 6] = ["chatgpt.com", "www.chess.com", "www.speedtest.net", "www.digikala.com", "www.python.org", warp::DEFAULT_SNI];
const WG_RANGES: [[u8; 3]; 7] = [[188, 114, 96], [188, 114, 97], [188, 114, 98], [188, 114, 99], [162, 159, 192], [162, 159, 193], [162, 159, 195]];
const H2_RANGES: [[u8; 3]; 2] = [[162, 159, 198], [162, 159, 199]];
/// HTTP/2's IPv6 range. Any host in it answers.
const H2_V6: [u16; 4] = [0x2606, 0x4700, 0x103, 0];
/// HTTP/3 addresses with a STUN opener got through Iran's MCI in December 2026. The first four did reliably, the
/// last two only at times, so they get fewer tries.
const H3_ADDRESSES: [(&str, u32); 6] = [("162.159.198.2", 4), ("162.159.199.1", 4), ("2606:4700:103::1", 4), ("2606:4700:103::2", 4), ("162.159.198.1", 1), ("162.159.199.2", 1)];
/// MASQUE's ports for HTTP/3, with UDP 443 last, since filters block it first.
const H3_PORTS: [u16; 7] = [8095, 1701, 4500, 4443, 8443, 500, 443];

fn pick<T: Copy>(rng: &mut impl Rng, from: &[T]) -> T {
    *from.choose(rng).expect("a list that isn't empty")
}

/// The HTTP/3 addresses a round may use, with their weights.
fn h3_addresses(ipv6: bool) -> Vec<(&'static str, u32)> {
    H3_ADDRESSES.into_iter().filter(|(a, _)| ipv6 || !a.contains(':')).collect()
}

/// The ways in one round tries. The first round starts with WARP's usual endpoints, for networks that filter nothing.
pub fn round(n: usize, ipv6: bool, rng: &mut impl Rng) -> Vec<Options> {
    let mut out = Vec::new();
    let host = |rng: &mut _, range: [u8; 3]| Ipv4Addr::new(range[0], range[1], range[2], Rng::random_range(rng, 1..255)).to_string();
    let h3 = h3_addresses(ipv6);
    // Every reliable one each round, then by weight.
    let sure: Vec<&str> = h3.iter().filter(|(_, w)| *w > 1).map(|(a, _)| *a).collect();
    // UDP 443 only once the others had a round.
    let h3_ports = if n == 0 { &H3_PORTS[..H3_PORTS.len() - 1] } else { &H3_PORTS[..] };
    for (lane, count) in PER_ROUND {
        for i in 0..count {
            let usual = n == 0 && i == 0;
            let o = match lane {
                Lane::Wireguard => {
                    // One in six over IPv6 where the PC has it.
                    let v6 = ipv6 && i % 6 == 1;
                    let opener = !usual && i % 6 != 5;
                    Options {
                        wireguard: true,
                        opener,
                        stun: opener && i % 3 == 2,
                        port: if usual || i % 3 == 0 { pick(rng, &warp::WG_PORTS[..4]) } else { pick(rng, &warp::WG_PORTS) },
                        ipv6: v6,
                        address: match (usual, v6) {
                            (true, _) => String::new(),
                            (_, true) => Ipv6Addr::new(0x2606, 0x4700, pick(rng, &[0xd0, 0xd1]), 0, 0, 0, rng.random(), rng.random()).to_string(),
                            _ => host(rng, WG_RANGES[i % WG_RANGES.len()]),
                        },
                        ..Default::default()
                    }
                }
                Lane::Http2 => {
                    // One in three over IPv6, where any host of the range works and www.chess.com goes through.
                    let v6 = ipv6 && i % 3 == 1;
                    let sni = match (v6, i % 2 == 0) {
                        (true, _) if (i / 3) % 2 == 0 => NAMES[1],
                        (false, true) => NAMES[0],
                        _ => pick(rng, &NAMES[1..]),
                    };
                    let address = match (usual, v6) {
                        (true, _) => String::new(),
                        (_, true) => h2_v6_host(rng),
                        _ => host(rng, H2_RANGES[i % H2_RANGES.len()]),
                    };
                    Options { http2: true, sni: sni.into(), ipv6: v6, address, ..Default::default() }
                }
                Lane::Http3 => {
                    let address = match sure.get(i) {
                        Some(a) => *a,
                        None => h3.choose_weighted(rng, |(_, w)| *w).map(|(a, _)| *a).unwrap_or(warp::ENDPOINT_H3),
                    };
                    Options {
                        sni: if i % 2 == 0 { NAMES[0] } else { pick(rng, &NAMES) }.into(),
                        // The reliable ones always start like a call. A few of the others go without.
                        opener: i < sure.len() || i % 4 != 3,
                        port: h3_ports[(n * count + i) % h3_ports.len()],
                        ipv6: address.contains(':'),
                        address: address.into(),
                        ..Default::default()
                    }
                }
            };
            out.push(o);
        }
    }
    out.shuffle(rng);
    out
}

/// The HTTP/2 tries of a round that start with a decoy hello, few because each address costs its distance first.
fn decoys(n: usize, rng: &mut impl Rng) -> Vec<Options> {
    let mut addresses: Vec<String> = H2_RANGES.iter().map(|r| Ipv4Addr::new(r[0], r[1], r[2], rng.random_range(1..255)).to_string()).collect();
    if n == 0 {
        addresses.push(String::new());
    }
    addresses.into_iter().map(|address| Options { http2: true, sni: crate::decoy::NAME.into(), decoy: true, address, ..Default::default() }).collect()
}

/// A random host in HTTP/2's IPv6 range, never its first two.
fn h2_v6_host(rng: &mut impl Rng) -> String {
    let low: u64 = rng.random_range(2..=u64::MAX);
    let s = |k: u32| (low >> (16 * k)) as u16;
    Ipv6Addr::new(H2_V6[0], H2_V6[1], H2_V6[2], H2_V6[3], s(3), s(2), s(1), s(0)).to_string()
}

/// Keys by kind. One can be missing when its registration failed.
#[derive(Debug, Clone, Default)]
pub struct KeySet {
    pub wireguard: Option<Keys>,
    pub masque: Option<Keys>,
}

impl KeySet {
    fn of(&self, lane: Lane) -> Option<&Keys> {
        if lane == Lane::Wireguard { self.wireguard.as_ref() } else { self.masque.as_ref() }
    }
}

/// The keys of a saved WARP server, so setting it up again needs no new device.
pub fn keys_of(p: &Profile) -> Option<(bool, Keys)> {
    use crate::model::Protocol;
    let wireguard = Options::of(p)?.wireguard;
    let keys = match &p.protocol {
        Protocol::Wireguard { secret_key, peer_public_key, address, reserved, .. } => {
            Keys { private_key: secret_key.clone(), public_key: peer_public_key.clone(), address: address.clone(), reserved: reserved.clone().unwrap_or_default() }
        }
        Protocol::Masque { private_key, public_key, address, .. } => Keys { private_key: private_key.clone(), public_key: public_key.clone(), address: address.clone(), reserved: Vec::new() },
        _ => return None,
    };
    Some((wireguard, keys))
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LaneCount {
    pub tried: usize,
    pub ok: usize,
    pub best_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Counts in the order of `Lane::ALL`.
    Search([LaneCount; 3]),
    Confirm,
    Upload,
}

/// A way in that works, best first in a result.
#[derive(Debug, Clone)]
pub struct Found {
    pub lane: Lane,
    pub options: Options,
    pub ms: u32,
    /// Fresh connections that worked, out of `CHECKS`.
    pub passed: usize,
    /// Bytes a second while sending, for the ones whose upload was measured.
    pub upload: Option<u64>,
}

pub struct Scan<'a> {
    pub bin: &'a Path,
    pub keys: &'a KeySet,
    pub probe: &'a str,
    /// Ways in that worked on this network before, tried in the first round.
    pub known: &'a [Options],
    /// The adapter to leave through while a VPN is on, so the result is about this network and not that VPN.
    pub interface: Option<String>,
    pub ipv6: bool,
    /// Whether a decoy hello can be tried here.
    pub decoy: bool,
    pub cancel: &'a CancellationToken,
}

/// Enough has been seen: every lane that can work has plenty, or the others had time to catch up with one that does,
/// or something has worked for a while. The times are since the first hit and since a lane had enough.
fn settled(lanes: &[LaneCount; 3], since_hit: Option<Duration>, since_enough: Option<Duration>, usable: impl Fn(Lane) -> bool) -> bool {
    let any = lanes.iter().any(|l| l.ok >= ENOUGH);
    let all = any && Lane::ALL.iter().zip(lanes).all(|(lane, l)| !usable(*lane) || l.ok >= ENOUGH);
    all || since_enough.is_some_and(|d| d >= CATCH_UP) || since_hit.is_some_and(|d| d >= PATIENCE)
}

/// Best first. Some networks slow one kind down a lot, so one that sends at least twice as fast wins, then the one that
/// connects every time, then the quicker answer.
fn rank(found: &mut [Found]) {
    let pace = |f: &Found| f.upload.unwrap_or(0);
    let top = found.iter().map(pace).max().unwrap_or(0);
    found.sort_by_key(|f| (pace(f) * 2 < top, std::cmp::Reverse(f.passed), f.ms));
}

impl Scan<'_> {
    fn server(&self, o: &Options) -> Option<Profile> {
        Some(warp::profile(self.keys.of(Lane::of(o))?, warp::GROUP, o))
    }

    /// Looks for ways in. Returns the best one, and the best of another lane behind it when there is one. Empty when
    /// nothing got through or the scan was cancelled.
    pub async fn run(&self, on: &mut (dyn FnMut(Progress) + Send)) -> Result<Vec<Found>> {
        let hits = self.search(on).await?;
        if hits.is_empty() || self.cancel.is_cancelled() {
            return Ok(Vec::new());
        }
        on(Progress::Confirm);
        // WireGuard and MASQUE use different keys, so they don't disturb each other when checked side by side.
        let of = |lanes: &[Lane]| -> Vec<(Options, u32)> { lanes.iter().flat_map(|lane| hits.iter().filter(|(o, _)| Lane::of(o) == *lane).take(FINALISTS).cloned()).collect() };
        let (wireguard, masque) = (of(&[Lane::Wireguard]), of(&[Lane::Http2, Lane::Http3]));
        let (a, b) = tokio::join!(self.confirm_first(wireguard), self.confirm_first(masque));
        on(Progress::Upload);
        let mut best = Vec::new();
        // One at a time, since they share the line.
        for list in [a, b] {
            for mut f in list {
                if self.cancel.is_cancelled() {
                    return Ok(Vec::new());
                }
                match self.upload(&f.options).await {
                    Upload::Carried(speed) => {
                        f.upload = speed;
                        best.push(f);
                        break;
                    }
                    Upload::Stuck => tracing::info!("a WARP connection answered but couldn't send data, so it's left out"),
                }
            }
        }
        if self.cancel.is_cancelled() {
            return Ok(Vec::new());
        }
        rank(&mut best);
        Ok(best)
    }

    /// Checks candidates of one kind, quickest first, until one connects every time. Returns those that passed, best
    /// first.
    async fn confirm_first(&self, candidates: Vec<(Options, u32)>) -> Vec<Found> {
        let mut found = Vec::new();
        for (options, seen) in candidates {
            if self.cancel.is_cancelled() {
                break;
            }
            let f = self.confirm(options, seen).await;
            let steady = f.as_ref().is_some_and(|f| f.passed == CHECKS);
            found.extend(f);
            if steady {
                break;
            }
        }
        found.sort_by_key(|f| (std::cmp::Reverse(f.passed), f.ms));
        found
    }

    /// Tries rounds of ways in, each starting while the ones before still wait for answers.
    async fn search(&self, on: &mut (dyn FnMut(Progress) + Send)) -> Result<Vec<(Options, u32)>> {
        use futures::StreamExt;
        let mut lanes = [LaneCount::default(); 3];
        let mut hits: Vec<(Options, u32)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        on(Progress::Search(lanes));
        // Ends the tries still open once enough is known.
        let stop = self.cancel.child_token();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Options, Outcome)>();
        let mut running = futures::stream::FuturesUnordered::new();
        let (mut n, mut next_at) = (0, Instant::now());
        let (mut hit_at, mut enough_at) = (None::<Instant>, None::<Instant>);
        loop {
            if n < MAX_ROUNDS && Instant::now() >= next_at {
                let tries = self.tries(n, &lanes, &mut seen);
                if !tries.is_empty() {
                    running.push(self.try_all(tries, tx.clone(), stop.clone()));
                }
                n += 1;
                next_at = Instant::now() + ROUND_GAP;
            }
            tokio::select! {
                biased;
                () = self.cancel.cancelled() => break,
                Some((o, outcome)) = rx.recv() => {
                    let l = &mut lanes[Lane::of(&o) as usize];
                    match outcome {
                        Outcome::Cancelled => continue,
                        Outcome::Ok { ms } => {
                            l.ok += 1;
                            l.best_ms = Some(l.best_ms.map_or(ms, |b| b.min(ms)));
                            hit_at.get_or_insert_with(Instant::now);
                            if l.ok >= ENOUGH {
                                enough_at.get_or_insert_with(Instant::now);
                            }
                            hits.push((o, ms));
                        }
                        _ => {}
                    }
                    l.tried += 1;
                    on(Progress::Search(lanes));
                }
                Some(r) = running.next() => r?,
                () = tokio::time::sleep(Duration::from_millis(100)) => {
                    if running.is_empty() && n >= MAX_ROUNDS {
                        break;
                    }
                }
            }
            if settled(&lanes, hit_at.map(|t| t.elapsed()), enough_at.map(|t| t.elapsed()), |l| self.keys.of(l).is_some()) {
                break;
            }
        }
        stop.cancel();
        // Their WireGuard connections use the same key as the checks that come next, and would disturb those.
        let _ = tokio::time::timeout(Duration::from_secs(1), async { while running.next().await.is_some() {} }).await;
        hits.sort_by_key(|(_, ms)| *ms);
        Ok(hits)
    }

    /// The servers one round tries. A lane with enough answers leaves the line to the others.
    fn tries(&self, n: usize, lanes: &[LaneCount; 3], seen: &mut std::collections::HashSet<String>) -> Vec<(Profile, Options)> {
        let mut tries: Vec<(Profile, Options)> = Vec::new();
        let known = self.known.iter().filter(|o| n == 0 && (self.ipv6 || !o.ipv6) && (self.decoy || !o.decoy)).cloned();
        let decoys = if self.decoy { decoys(n, &mut rand::rng()) } else { Vec::new() };
        for o in known.chain(round(n, self.ipv6, &mut rand::rng())).chain(decoys) {
            if lanes[Lane::of(&o) as usize].ok >= ENOUGH {
                continue;
            }
            if let Some(p) = self.server(&o)
                && (Lane::of(&o) == Lane::Http3 || seen.insert(p.id.clone()))
                && !tries.iter().any(|(q, _)| q.id == p.id)
            {
                tries.push((p, o));
            }
        }
        tries
    }

    async fn try_all(&self, tries: Vec<(Profile, Options)>, tx: tokio::sync::mpsc::UnboundedSender<(Options, Outcome)>, stop: CancellationToken) -> Result<()> {
        let servers: Vec<Profile> = tries.iter().map(|(p, _)| p.clone()).collect();
        let opts = TestOptions { concurrency: servers.len().max(1), timeout: PROBE_TIMEOUT, probe_url: self.probe.to_string(), ..Default::default() };
        let mut tell = |r: &tester::TestResult| {
            if let Some((_, o)) = tries.iter().find(|(p, _)| p.id == r.id) {
                let _ = tx.send((o.clone(), r.outcome.clone()));
            }
        };
        tester::pass(self.bin, &servers, &opts, self.interface.as_deref(), &stop, &mut tell).await.context("The scan couldn't start Xray")?;
        Ok(())
    }

    /// Connects `CHECKS` times, each with its own Xray, as a connect would. Two misses rule it out.
    async fn confirm(&self, options: Options, seen: u32) -> Option<Found> {
        let server = self.server(&options)?;
        let check = || self.open(&server, async |socks| crate::connect::verify_through(socks, self.probe, CHECK_TIMEOUT).await);
        let checks = async {
            if !options.wireguard {
                return futures::future::join_all((0..CHECKS).map(|_| check())).await.into_iter().filter_map(Result::ok).collect();
            }
            // One after another: WireGuard connections with the same key cut each other off.
            let (mut times, mut missed) = (Vec::new(), 0);
            while times.len() + missed < CHECKS && missed < 2 {
                match check().await {
                    Ok(ms) => times.push(ms),
                    Err(_) => missed += 1,
                }
            }
            times
        };
        let mut times: Vec<u32> = tokio::select! { r = checks => r, () = self.cancel.cancelled() => return None };
        if CHECKS - times.len() >= 2 {
            return None;
        }
        times.sort_unstable();
        let ms = times.get(times.len() / 2).copied().unwrap_or(seen);
        Some(Found { lane: Lane::of(&options), options, ms, passed: times.len(), upload: None })
    }

    /// Sends up to 4 MB. Some networks let a tunnel open and answer, then stop it once it carries data out.
    async fn upload(&self, options: &Options) -> Upload {
        let Some(server) = self.server(options) else { return Upload::Stuck };
        // A MASQUE connection can fail at random, so a miss gets another go.
        for _ in 0..3 {
            let sent = self.open(&server, async |socks| {
                // Warms the tunnel up, so the first chunk isn't timed with its handshake.
                crate::connect::verify_through(socks, self.probe, CHECK_TIMEOUT).await?;
                let client = reqwest::Client::builder().proxy(reqwest::Proxy::all(socks)?).timeout(UPLOAD_STALL).build()?;
                let t0 = Instant::now();
                let mut bytes = 0u64;
                for n in 0..UPLOAD_CHUNKS {
                    let size = UPLOAD_CHUNK << n;
                    if !client.post(UPLOAD_URL).body(vec![0u8; size]).send().await?.status().is_success() {
                        // It answered, so the tunnel carries data. The speed just isn't known.
                        return Ok(None);
                    }
                    bytes += size as u64;
                    if t0.elapsed() >= UPLOAD_TIME {
                        break;
                    }
                }
                Ok(Some(bytes * 1000 / (t0.elapsed().as_millis() as u64).max(1)))
            });
            match tokio::select! { r = sent => r, () = self.cancel.cancelled() => return Upload::Stuck } {
                Ok(speed) => return Upload::Carried(speed),
                Err(e) => tracing::debug!("a WARP upload test failed: {e:#}"),
            }
        }
        Upload::Stuck
    }

    /// Runs `f` with the SOCKS address of a throwaway Xray on this server.
    async fn open<T>(&self, server: &Profile, f: impl AsyncFnOnce(&str) -> Result<T>) -> Result<T> {
        let free = free_ports(2)?;
        let tuning = Tuning { interface: self.interface.clone(), shaping: Shaping::default(), ..Default::default() };
        let local = LocalInbound::loopback(free[0], free[1], Credentials::random());
        let session = crate::connect::start_on(self.bin, server, local, &Routing::default(), &tuning, 0).await?;
        let r = f(&session.socks_url()).await;
        session.stop().await;
        r
    }
}

enum Upload {
    Carried(Option<u64>),
    Stuck,
}

/// Whether this PC has an IPv6 connection of its own to WARP.
pub fn has_ipv6() -> bool {
    !crate::netenv::lacks_ipv6(warp::ENDPOINT_WG_V6)
}

/// What to call a found server.
pub fn name(lane: Lane) -> String {
    format!("WARP {}", lane.label())
}

/// Whether an address belongs to WARP's own ranges.
pub fn in_ranges(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(a) => WG_RANGES.iter().chain(&H2_RANGES).any(|r| a.octets()[..3] == r[..]),
        IpAddr::V6(a) => a.segments()[..2] == [0x2606, 0x4700],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(ok: usize) -> LaneCount {
        LaneCount { tried: 14, ok, best_ms: None }
    }

    #[test]
    fn a_round_covers_every_lane_with_addresses_of_warp() {
        let mut rng = rand::rng();
        for (n, ipv6) in [(0, false), (1, false), (1, true)] {
            let r = round(n, ipv6, &mut rng);
            for (lane, want) in PER_ROUND {
                assert_eq!(r.iter().filter(|o| Lane::of(o) == lane).count(), want);
            }
            for o in &r {
                assert!(warp::valid_sni(&o.sni) && warp::valid_address(&o.address));
                assert!(o.address.is_empty() || in_ranges(o.address.parse().unwrap()), "{}", o.address);
                assert!(o.port_ok() && (o.port != 0 || Lane::of(o) == Lane::Http2), "{o:?}");
                assert!(ipv6 || !o.ipv6);
                assert!(o.address.is_empty() || o.address.contains(':') == o.ipv6);
            }
            assert_eq!(r.iter().any(|o| o.ipv6), ipv6);
        }
        let first = round(0, false, &mut rng);
        assert!(first.iter().any(|o| o.wireguard && o.address.is_empty() && !o.opener), "the plain endpoint goes first");
    }

    #[test]
    fn a_round_adds_http2_tries_behind_a_decoy_where_one_can_be_sent() {
        let keys = KeySet { wireguard: None, masque: Some(Keys { private_key: "a".into(), public_key: "b".into(), address: vec!["172.16.0.2/32".into()], reserved: vec![] }) };
        let cancel = CancellationToken::new();
        let known = [Options { http2: true, sni: "a.example".into(), decoy: true, address: "162.159.198.77".into(), ..Default::default() }];
        let scan = |decoy| Scan { bin: Path::new(""), keys: &keys, probe: "", known: &known, interface: None, ipv6: false, decoy, cancel: &cancel };
        let tries = |decoy, n| scan(decoy).tries(n, &Default::default(), &mut Default::default());
        assert!(tries(false, 0).iter().all(|(p, o)| !o.decoy && !crate::decoy::marked(p)));
        let first = tries(true, 0);
        assert_eq!(first[0].1, known[0], "what worked here before goes first");
        assert_eq!(first.iter().filter(|(_, o)| o.decoy).count(), 4);
        assert_eq!(tries(true, 1).iter().filter(|(_, o)| o.decoy).count(), 2);
        for (p, o) in first.iter().filter(|(_, o)| o.decoy) {
            assert!(crate::decoy::marked(p) && o.http2 && in_ranges(p.address.parse().unwrap()));
        }
    }

    #[test]
    fn http3_tries_the_addresses_that_got_through_on_every_port() {
        let mut rng = rand::rng();
        let h3 = |r: Vec<Options>| r.into_iter().filter(|o| Lane::of(o) == Lane::Http3).collect::<Vec<_>>();
        let first = h3(round(0, false, &mut rng));
        assert!(first.iter().all(|o| o.port != warp::PORT), "UDP 443 waits for the second round");
        for a in ["162.159.198.2", "162.159.199.1"] {
            assert!(first.iter().any(|o| o.address == a), "{a} goes in every round");
        }
        assert!(first.iter().filter(|o| o.opener).count() > first.len() / 2, "most start like a call");
        let mut seen = std::collections::HashMap::<String, usize>::new();
        let mut ports = std::collections::HashSet::new();
        for n in 0..60 {
            for o in h3(round(n, true, &mut rng)) {
                assert!(H3_ADDRESSES.iter().any(|(a, _)| *a == o.address), "{}", o.address);
                assert!(warp::MASQUE_PORTS.contains(&o.port));
                *seen.entry(o.address).or_default() += 1;
                ports.insert(o.port);
            }
        }
        assert_eq!(ports.len(), warp::MASQUE_PORTS.len(), "every MASQUE port gets its turn");
        let tries = |a: &str| seen.get(a).copied().unwrap_or(0);
        for sure in ["162.159.198.2", "162.159.199.1", "2606:4700:103::1", "2606:4700:103::2"] {
            for unsure in ["162.159.198.1", "162.159.199.2"] {
                assert!(tries(sure) > tries(unsure), "{sure} {} vs {unsure} {}", tries(sure), tries(unsure));
            }
        }
        assert!(h3(round(1, false, &mut rng)).iter().all(|o| !o.ipv6), "no IPv6 without it");
    }

    #[test]
    fn every_reliable_http3_address_starts_like_a_call_each_round() {
        let mut rng = rand::rng();
        for n in 0..20 {
            for ipv6 in [false, true] {
                let r: Vec<Options> = round(n, ipv6, &mut rng).into_iter().filter(|o| Lane::of(o) == Lane::Http3).collect();
                for (a, _) in h3_addresses(ipv6).into_iter().filter(|(_, w)| *w > 1) {
                    assert!(r.iter().any(|o| o.address == a && o.opener), "round {n}: {a}");
                }
            }
        }
    }

    #[test]
    fn http2_over_ipv6_tries_hosts_of_its_range_with_chess_first() {
        let mut rng = rand::rng();
        let v6: Vec<Options> = (0..20).flat_map(|n| round(n, true, &mut rng)).filter(|o| Lane::of(o) == Lane::Http2 && o.ipv6).collect();
        assert!(v6.len() >= 20);
        for o in &v6 {
            let a: Ipv6Addr = o.address.parse().unwrap();
            assert_eq!(a.segments()[..4], H2_V6, "{a}");
            assert!(u128::from(a) & u128::from(u64::MAX) >= 2, "never ::0 or ::1");
        }
        let chess = v6.iter().filter(|o| o.sni == "www.chess.com").count();
        assert!(chess * 2 > v6.len(), "{chess} of {}", v6.len());
        assert!(round(0, false, &mut rng).iter().filter(|o| o.http2).all(|o| !o.address.contains(':')));
    }

    #[test]
    fn wireguard_tries_both_openers_on_warps_ports() {
        let mut rng = rand::rng();
        let wg: Vec<Options> = (0..10).flat_map(|n| round(n, false, &mut rng)).filter(|o| o.wireguard).collect();
        assert!(wg.iter().all(|o| warp::WG_PORTS.contains(&o.port)));
        assert!(wg.iter().any(|o| o.opener && o.stun) && wg.iter().any(|o| o.opener && !o.stun) && wg.iter().any(|o| !o.opener));
        assert!(wg.iter().all(|o| o.opener || !o.stun));
        assert!(wg.iter().any(|o| o.address.starts_with("162.159.193.")));
        assert!(wg.iter().any(|o| !warp::WG_PORTS[..14].contains(&o.port)), "the longer port list is used");
    }

    #[test]
    fn looking_stops_once_each_lane_has_enough_or_had_its_time() {
        let (all, no) = (|_| true, None);
        let ms = |n| Some(Duration::from_millis(n));
        assert!(!settled(&[count(0), count(0), count(0)], no, no, all));
        assert!(!settled(&[count(3), count(4), count(0)], ms(900), ms(300), all), "HTTP/3 gets its chance too");
        assert!(settled(&[count(3), count(4), count(0)], ms(2500), ms(2000), all));
        assert!(settled(&[count(3), count(4), count(5)], ms(300), ms(0), all), "nothing left to wait for");
        assert!(settled(&[count(0), count(3), count(3)], ms(300), ms(0), |l| l != Lane::Wireguard), "a lane without keys isn't waited for");
        assert!(!settled(&[count(1), count(0), count(0)], ms(3000), no, all));
        assert!(settled(&[count(1), count(0), count(0)], ms(4000), no, all), "one that works is worth more than a long wait");
    }

    #[test]
    fn what_worked_here_before_goes_first() {
        let known = [Options { wireguard: true, opener: true, address: "188.114.99.100".into(), port: 2371, ..Default::default() }];
        let k = Keys { private_key: "a".into(), public_key: warp::WG_PEER.into(), address: vec!["172.16.0.2/32".into()], reserved: vec![1, 2, 3] };
        let (keys, cancel) = (KeySet { wireguard: Some(k), masque: None }, CancellationToken::new());
        let scan = Scan { bin: Path::new(""), keys: &keys, probe: "", known: &known, interface: None, ipv6: false, decoy: false, cancel: &cancel };
        let mut seen = Default::default();
        assert_eq!(scan.tries(0, &Default::default(), &mut seen)[0].1, known[0]);
        assert!(scan.tries(1, &Default::default(), &mut seen).iter().all(|(_, o)| *o != known[0]), "once is enough");
        assert!(scan.tries(1, &[count(3), count(0), count(0)], &mut seen).is_empty(), "a lane with enough is done, and the others have no keys");
    }

    #[test]
    fn a_much_slower_one_loses_then_the_steady_one_wins() {
        let f = |ms, passed, upload| Found { lane: Lane::Http2, options: Options::default(), ms, passed, upload };
        let order = |mut l: Vec<Found>| {
            rank(&mut l);
            l.iter().map(|f| f.ms).collect::<Vec<_>>()
        };
        assert_eq!(order(vec![f(90, 2, None), f(300, 3, None), f(200, 3, None)]), [200, 300, 90]);
        assert_eq!(order(vec![f(78, 3, Some(110_000)), f(102, 2, Some(1_250_000))]), [102, 78]);
        assert_eq!(order(vec![f(102, 2, Some(1_250_000)), f(78, 3, Some(900_000))]), [78, 102]);
    }

    #[test]
    fn a_saved_server_gives_its_keys_back() {
        let k = Keys { private_key: "a".into(), public_key: warp::WG_PEER.into(), address: vec!["172.16.0.2/32".into()], reserved: vec![1, 2, 3] };
        let o = Options { wireguard: true, opener: true, address: "188.114.99.100".into(), port: 2371, ..Default::default() };
        let p = warp::profile(&k, "WARP", &o);
        assert_eq!((p.address.as_str(), p.port), ("188.114.99.100", 2371));
        assert_eq!(keys_of(&p), Some((true, k)));
        assert_eq!(Options::of(&p).unwrap(), o);
        let m = Keys { private_key: "a".into(), public_key: "b".into(), address: vec!["172.16.0.2/32".into()], reserved: vec![] };
        assert_eq!(keys_of(&warp::profile(&m, "WARP", &Options { http2: true, ..Default::default() })), Some((false, m)));
    }
}
