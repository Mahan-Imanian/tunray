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
const PER_ROUND: [(Lane, usize); 3] = [(Lane::Wireguard, 14), (Lane::Http2, 12), (Lane::Http3, 2)];
const MAX_ROUNDS: usize = 6;
/// Working ones of a lane that are enough to stop looking there.
const ENOUGH: usize = 3;
/// Rounds without a single answer after which a lane no longer holds up the others.
const HOPELESS: usize = 3;
const PROBE_TIMEOUT: Duration = Duration::from_millis(4500);
/// The best ones of a lane that are connected to afresh.
const FINALISTS: usize = 3;
/// Fresh connections each finalist makes.
pub const CHECKS: usize = 3;
const CHECK_TIMEOUT: Duration = Duration::from_millis(4500);

const UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";
const UPLOAD_CHUNK: usize = 256 * 1024;
/// At most 4 MB, or as much as fits in the time.
const UPLOAD_CHUNKS: usize = 16;
const UPLOAD_TIME: Duration = Duration::from_secs(5);
/// A chunk that takes longer than this is stuck.
const UPLOAD_STALL: Duration = Duration::from_secs(7);

/// TLS names for HTTP/2. The first goes through almost everywhere Cloudflare itself does, so it gets half the tries.
const NAMES: [&str; 6] = ["chatgpt.com", "www.chess.com", "www.speedtest.net", "www.digikala.com", "www.python.org", warp::DEFAULT_SNI];
const WG_RANGES: [[u8; 3]; 7] = [[188, 114, 96], [188, 114, 97], [188, 114, 98], [188, 114, 99], [162, 159, 192], [162, 159, 193], [162, 159, 195]];
const H2_RANGES: [[u8; 3]; 2] = [[162, 159, 198], [162, 159, 199]];

fn pick<T: Copy>(rng: &mut impl Rng, from: &[T]) -> T {
    *from.choose(rng).expect("a list that isn't empty")
}

/// The ways in one round tries. The first round starts with WARP's usual endpoints, for networks that filter nothing.
pub fn round(n: usize, ipv6: bool, rng: &mut impl Rng) -> Vec<Options> {
    let mut out = Vec::new();
    let host = |rng: &mut _, range: [u8; 3]| Ipv4Addr::new(range[0], range[1], range[2], Rng::random_range(rng, 1..255)).to_string();
    for (lane, count) in PER_ROUND {
        for i in 0..count {
            let usual = n == 0 && i == 0;
            // One in six over IPv6 where the PC has it.
            let v6 = ipv6 && i % 6 == 1;
            let o = match lane {
                Lane::Wireguard => Options {
                    wireguard: true,
                    opener: !usual,
                    port: if usual || i % 3 == 0 { pick(rng, &warp::WG_PORTS[..4]) } else { pick(rng, &warp::WG_PORTS) },
                    ipv6: v6,
                    address: match (usual, v6) {
                        (true, _) => String::new(),
                        (_, true) => Ipv6Addr::new(0x2606, 0x4700, pick(rng, &[0xd0, 0xd1]), 0, 0, 0, rng.random(), rng.random()).to_string(),
                        _ => host(rng, WG_RANGES[i % WG_RANGES.len()]),
                    },
                    ..Default::default()
                },
                Lane::Http2 => Options {
                    http2: true,
                    sni: if i % 2 == 0 { NAMES[0] } else { pick(rng, &NAMES[1..]) }.into(),
                    ipv6: v6,
                    address: if usual || v6 { String::new() } else { host(rng, H2_RANGES[i % H2_RANGES.len()]) },
                    ..Default::default()
                },
                Lane::Http3 => Options { sni: NAMES[0].into(), opener: i % 2 == 1, ipv6: ipv6 && n % 2 == 1, ..Default::default() },
            };
            out.push(o);
        }
    }
    out.shuffle(rng);
    out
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
    /// The adapter to leave through while a VPN is on, so the result is about this network and not that VPN.
    pub interface: Option<String>,
    pub ipv6: bool,
    pub cancel: &'a CancellationToken,
}

/// Enough has been seen: every lane that can work has plenty, or has had its chance while another one works.
fn settled(lanes: &[LaneCount; 3], rounds: usize, usable: impl Fn(Lane) -> bool) -> bool {
    let any = lanes.iter().any(|l| l.ok >= ENOUGH);
    any && Lane::ALL.iter().zip(lanes).all(|(lane, l)| !usable(*lane) || *lane == Lane::Http3 || l.ok >= ENOUGH || (rounds >= HOPELESS && l.ok == 0) || rounds > HOPELESS)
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

    async fn search(&self, on: &mut (dyn FnMut(Progress) + Send)) -> Result<Vec<(Options, u32)>> {
        let mut lanes = [LaneCount::default(); 3];
        let mut hits: Vec<(Options, u32)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        on(Progress::Search(lanes));
        for n in 0..MAX_ROUNDS {
            let mut tries = Vec::new();
            for o in round(n, self.ipv6, &mut rand::rng()) {
                // A lane with enough answers leaves the line to the others.
                if lanes[Lane::of(&o) as usize].ok >= ENOUGH {
                    continue;
                }
                if let Some(p) = self.server(&o)
                    && (Lane::of(&o) == Lane::Http3 || seen.insert(p.id.clone()))
                    && !tries.iter().any(|(q, _): &(Profile, Options)| q.id == p.id)
                {
                    tries.push((p, o));
                }
            }
            let servers: Vec<Profile> = tries.iter().map(|(p, _)| p.clone()).collect();
            let opts = TestOptions { concurrency: servers.len().max(1), timeout: PROBE_TIMEOUT, probe_url: self.probe.to_string(), ..Default::default() };
            let mut count = |r: &tester::TestResult| {
                let Some((_, o)) = tries.iter().find(|(p, _)| p.id == r.id) else { return };
                let l = &mut lanes[Lane::of(o) as usize];
                match r.outcome {
                    Outcome::Cancelled => return,
                    Outcome::Ok { ms } => {
                        l.ok += 1;
                        l.best_ms = Some(l.best_ms.map_or(ms, |b| b.min(ms)));
                        hits.push((o.clone(), ms));
                    }
                    _ => {}
                }
                l.tried += 1;
                on(Progress::Search(lanes));
            };
            tester::pass(self.bin, &servers, &opts, self.interface.as_deref(), self.cancel, &mut count).await.context("The scan couldn't start Xray")?;
            if self.cancel.is_cancelled() || settled(&lanes, n + 1, |l| self.keys.of(l).is_some()) {
                break;
            }
        }
        hits.sort_by_key(|(_, ms)| *ms);
        Ok(hits)
    }

    /// Connects `CHECKS` times, each with its own Xray, as a connect would. Two misses rule it out.
    async fn confirm(&self, options: Options, seen: u32) -> Option<Found> {
        let server = self.server(&options)?;
        let (mut times, mut missed) = (Vec::new(), 0);
        while times.len() + missed < CHECKS && missed < 2 {
            let check = self.open(&server, async |socks| crate::connect::verify_through(socks, self.probe, CHECK_TIMEOUT).await);
            match tokio::select! { r = check => r, () = self.cancel.cancelled() => return None } {
                Ok(ms) => times.push(ms),
                Err(_) => missed += 1,
            }
        }
        if missed >= 2 {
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
                for _ in 0..UPLOAD_CHUNKS {
                    if !client.post(UPLOAD_URL).body(vec![0u8; UPLOAD_CHUNK]).send().await?.status().is_success() {
                        // It answered, so the tunnel carries data. The speed just isn't known.
                        return Ok(None);
                    }
                    bytes += UPLOAD_CHUNK as u64;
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
                assert!(!o.wireguard || warp::WG_PORTS.contains(&o.port));
                assert!(ipv6 || !o.ipv6);
                assert!(o.address.is_empty() || o.address.contains(':') == o.ipv6);
            }
            assert_eq!(r.iter().any(|o| o.ipv6), ipv6);
        }
        let first = round(0, false, &mut rng);
        assert!(first.iter().any(|o| o.wireguard && o.address.is_empty() && !o.opener), "the plain endpoint goes first");
    }

    #[test]
    fn looking_stops_once_each_lane_has_enough_or_had_its_chance() {
        let all = |_| true;
        assert!(settled(&[count(3), count(4), count(0)], 1, all), "HTTP/3 never holds up the others");
        assert!(!settled(&[count(3), count(0), count(0)], 1, all));
        assert!(settled(&[count(3), count(0), count(0)], HOPELESS, all));
        assert!(!settled(&[count(3), count(1), count(0)], HOPELESS, all));
        assert!(settled(&[count(3), count(1), count(0)], HOPELESS + 1, all));
        assert!(!settled(&[count(1), count(1), count(0)], HOPELESS + 1, all));
        assert!(settled(&[count(0), count(3), count(0)], 1, |l| l != Lane::Wireguard), "a lane without keys isn't waited for");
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
