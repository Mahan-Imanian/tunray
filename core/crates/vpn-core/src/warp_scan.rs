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
/// Once something works, a lane where nothing has yet gets this many, and the rest go where it did.
const FEWEST: usize = 4;
/// The most a lane gets, by lane. WireGuard tries share one key and disturb each other, so it gets no extra ones.
const MOST: [usize; 3] = [12, 16, 12];
/// Misses that show a lane does badly here.
const LANE_MISSES: usize = 8;
/// Plain rounds a later round is drawn from.
const POOL: usize = 8;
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
                            _ => host(WG_RANGES[i % WG_RANGES.len()], rng),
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
                        _ => host(H2_RANGES[i % H2_RANGES.len()], rng),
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

/// More of these in a round once one worked, few for the same reason as below.
const DECOYS: usize = 2;

/// The HTTP/2 tries of a round that start with a decoy hello, few because each address costs its distance first.
fn decoys(n: usize, rng: &mut impl Rng) -> Vec<Options> {
    let mut addresses: Vec<String> = H2_RANGES.iter().map(|r| host(*r, rng)).collect();
    if n == 0 {
        addresses.push(String::new());
    }
    addresses.into_iter().map(|address| Options { http2: true, sni: crate::decoy::NAME.into(), decoy: true, address, ..Default::default() }).collect()
}

/// What a try has in common with others, so its result says something about them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Part {
    /// The address without its host, or the whole one for HTTP/3, which has only a few.
    Range(String),
    Port(u16),
    Name(String),
    /// Whether it starts with something else, and whether that is a STUN request.
    Opener(bool, bool),
    /// Behind a decoy the name isn't what the filter sees, so these are only like each other.
    Decoy,
}

impl Part {
    /// How many misses halve its chance. A blocked port fails every time, while a good name or range still misses often,
    /// since filters let it through on some addresses only.
    fn patience(&self, lane: Lane) -> f64 {
        match self {
            Part::Port(_) if lane == Lane::Wireguard => 1.0,
            Part::Port(_) => 3.0,
            _ => 10.0,
        }
    }
}

fn parts(o: &Options) -> Vec<(Lane, Part)> {
    let lane = Lane::of(o);
    if o.decoy {
        return vec![(lane, Part::Decoy)];
    }
    let range = match o.address.parse() {
        Ok(IpAddr::V4(a)) if lane != Lane::Http3 => format!("{:?}", &a.octets()[..3]),
        Ok(IpAddr::V6(a)) if lane != Lane::Http3 => format!("{:?}", &a.segments()[..3]),
        _ => o.address.clone(),
    };
    let mut parts = vec![Part::Range(range)];
    if lane != Lane::Http2 {
        parts.extend([Part::Port(o.port), Part::Opener(o.opener, o.stun)]);
    }
    if lane != Lane::Wireguard {
        parts.push(Part::Name(o.sni.clone()));
    }
    parts.into_iter().map(|p| (lane, p)).collect()
}

#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    ok: f64,
    missed: f64,
    waiting: f64,
}

impl Tally {
    /// How likely this is to work, from 0 to 1. A try still waiting counts like a miss until it ends, so the next ones look
    /// elsewhere meanwhile.
    fn chance(self, patience: f64) -> f64 {
        let good = self.ok + patience;
        good / (good + self.missed + self.waiting)
    }
}

/// What the rounds so far showed.
#[derive(Debug, Default)]
struct Learned {
    parts: std::collections::HashMap<(Lane, Part), Tally>,
    hits: Vec<Options>,
    /// The servers tried, by id.
    seen: std::collections::HashSet<String>,
}

impl Learned {
    fn started(&mut self, o: &Options) {
        for p in parts(o) {
            self.parts.entry(p).or_default().waiting += 1.0;
        }
    }

    /// `ok` is None for a try that was stopped.
    fn ended(&mut self, o: &Options, ok: Option<bool>) {
        for p in parts(o) {
            let t = self.parts.entry(p).or_default();
            t.waiting = (t.waiting - 1.0).max(0.0);
            match ok {
                Some(true) => t.ok += 1.0,
                Some(false) => t.missed += 1.0,
                None => {}
            }
        }
        if ok == Some(true) {
            self.hits.push(o.clone());
        }
    }

    /// Cubed, so what keeps missing gets fewer tries, though never none.
    fn weight(&self, o: &Options) -> f64 {
        parts(o).iter().map(|p| self.parts.get(p).copied().unwrap_or_default().chance(p.1.patience(p.0))).product::<f64>().powi(3)
    }

    /// How many tries a lane gets next. They only move once something works, since silence so far may just be slow.
    fn shares(&self, lanes: &[LaneCount; 3]) -> [usize; 3] {
        let mut shares = PER_ROUND.map(|(_, n)| n);
        let open = |l: &LaneCount| l.ok > 0 && l.ok < ENOUGH;
        if !lanes.iter().any(open) {
            return shares;
        }
        let mut spare = 0;
        for (share, l) in shares.iter_mut().zip(lanes) {
            if l.ok == 0 && l.tried >= LANE_MISSES {
                spare += *share - FEWEST;
                *share = FEWEST;
            }
        }
        for ((share, l), most) in shares.iter_mut().zip(lanes).zip(MOST) {
            if open(l) {
                let more = spare.min(most - *share);
                *share += more;
                spare -= more;
            }
        }
        shares
    }

    /// The next round. A lane keeps to the plain rounds until something works there, except for WireGuard, whose many
    /// ports are worth trying once each. The rest is drawn from several plain rounds by how well their parts did, and half
    /// of a lane that works stays close to what worked.
    fn round(&self, n: usize, ipv6: bool, lanes: &[LaneCount; 3], rng: &mut impl Rng) -> Vec<Options> {
        if n == 0 {
            return round(n, ipv6, rng);
        }
        let mut plain = round(n, ipv6, rng);
        let mut pool: Vec<(Options, f64)> = (0..POOL)
            .flat_map(|k| round(n + k, ipv6, rng))
            .map(|o| {
                let w = self.weight(&o);
                (o, w)
            })
            .collect();
        let mut out: Vec<Options> = Vec::new();
        for (lane, share) in Lane::ALL.into_iter().zip(self.shares(lanes)) {
            let start = out.len();
            let hits: Vec<&Options> = self.hits.iter().filter(|o| Lane::of(o) == lane).collect();
            if hits.is_empty() && lane != Lane::Wireguard {
                out.extend(plain.extract_if(.., |o| Lane::of(o) == lane).take(share));
                continue;
            }
            if !hits.is_empty() {
                let (mut i, mut decoys) = (0, 0);
                while out.len() - start < share / 2 && i < share {
                    let hit = hits[i % hits.len()];
                    i += 1;
                    decoys += usize::from(hit.decoy);
                    if !hit.decoy || decoys <= DECOYS {
                        out.push(near(hit, rng));
                    }
                }
            }
            let mut of: Vec<(Options, f64)> = pool.extract_if(.., |(o, _)| Lane::of(o) == lane).collect();
            while out.len() - start < share && !of.is_empty() {
                let Ok(i) = rand::distr::weighted::WeightedIndex::new(of.iter().map(|(_, w)| *w)).map(|d| rng.sample(d)) else { break };
                let (o, _) = of.swap_remove(i);
                if !out.contains(&o) {
                    out.push(o);
                }
            }
        }
        out.shuffle(rng);
        out
    }
}

/// Another try like one that worked: the same way in to another host, or for HTTP/3 to another address or port.
fn near(hit: &Options, rng: &mut impl Rng) -> Options {
    let mut o = hit.clone();
    match Lane::of(hit) {
        Lane::Http3 => {
            if rng.random() {
                o.port = pick(rng, &H3_PORTS);
            } else {
                o.address = pick(rng, &h3_addresses(hit.ipv6)).0.into();
                o.ipv6 = o.address.contains(':');
            }
        }
        lane => {
            let ranges: &[[u8; 3]] = if lane == Lane::Wireguard { &WG_RANGES } else { &H2_RANGES };
            o.address = match hit.address.parse() {
                Ok(IpAddr::V6(_)) if lane == Lane::Http2 => h2_v6_host(rng),
                Ok(IpAddr::V6(a)) => {
                    let s = a.segments();
                    Ipv6Addr::new(s[0], s[1], s[2], 0, 0, 0, rng.random(), rng.random()).to_string()
                }
                Ok(IpAddr::V4(a)) => host([a.octets()[0], a.octets()[1], a.octets()[2]], rng),
                // The usual address, which has no host to change.
                Err(_) => host(pick(rng, ranges), rng),
            };
            o.ipv6 = o.address.contains(':');
            o.second = false;
        }
    }
    o
}

fn host(range: [u8; 3], rng: &mut impl Rng) -> String {
    Ipv4Addr::new(range[0], range[1], range[2], rng.random_range(1..255)).to_string()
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
        let mut learned = Learned::default();
        on(Progress::Search(lanes));
        // Ends the tries still open once enough is known.
        let stop = self.cancel.child_token();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Options, Outcome)>();
        let mut running = futures::stream::FuturesUnordered::new();
        let (mut n, mut next_at) = (0, Instant::now());
        let (mut hit_at, mut enough_at) = (None::<Instant>, None::<Instant>);
        loop {
            if n < MAX_ROUNDS && Instant::now() >= next_at {
                let tries = self.tries(n, &lanes, &mut learned);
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
                    learned.ended(&o, match outcome {
                        Outcome::Cancelled => None,
                        _ => Some(matches!(outcome, Outcome::Ok { .. })),
                    });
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
    fn tries(&self, n: usize, lanes: &[LaneCount; 3], learned: &mut Learned) -> Vec<(Profile, Options)> {
        let mut tries: Vec<(Profile, Options)> = Vec::new();
        let known = self.known.iter().filter(|o| n == 0 && (self.ipv6 || !o.ipv6) && (self.decoy || !o.decoy)).cloned();
        let decoys = if self.decoy { decoys(n, &mut rand::rng()) } else { Vec::new() };
        for o in known.chain(learned.round(n, self.ipv6, lanes, &mut rand::rng())).chain(decoys) {
            if lanes[Lane::of(&o) as usize].ok >= ENOUGH {
                continue;
            }
            if let Some(p) = self.server(&o)
                && (Lane::of(&o) == Lane::Http3 || learned.seen.insert(p.id.clone()))
                && !tries.iter().any(|(q, _)| q.id == p.id)
            {
                learned.started(&o);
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

    /// A network that lets some ways in through. `chance` is how likely one is to work there.
    struct Net {
        name: &'static str,
        chance: fn(&Options) -> f64,
        /// A blocked TLS name is refused at once, as an injected reset does. Otherwise it times out.
        refuses: bool,
    }

    /// The same way in always gets the same draw, between 0 and 1.
    fn draw(what: impl std::hash::Hash) -> f64 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        what.hash(&mut h);
        h.finish() as f64 / u64::MAX as f64
    }

    fn yes(b: bool) -> f64 {
        if b { 1.0 } else { 0.0 }
    }

    const NETS: [Net; 11] = [
        Net { name: "nothing is filtered", chance: |_| 0.95, refuses: false },
        Net {
            name: "a mixed line like a home one",
            chance: |o| match Lane::of(o) {
                Lane::Wireguard => yes(o.opener && !o.stun && draw((&o.address, o.port)) < 0.3) * 0.8,
                Lane::Http2 => yes(draw((&o.address, &o.sni)) < if o.sni == NAMES[0] { 0.6 } else { 0.1 }) * 0.6,
                Lane::Http3 => 0.0,
            },
            refuses: true,
        },
        Net { name: "one WireGuard port", chance: |o| yes(o.wireguard && o.port == 7559) * 0.8, refuses: false },
        Net { name: "one WireGuard range, one in five", chance: |o| yes(o.wireguard && o.address.starts_with("188.114.98.")) * 0.2, refuses: false },
        Net { name: "one HTTP/2 name", chance: |o| yes(o.http2 && o.sni == "www.python.org") * 0.7, refuses: true },
        Net { name: "the usual name on one address in ten", chance: |o| yes(o.http2 && o.sni == NAMES[0] && draw(&o.address) < 0.1) * 0.8, refuses: false },
        Net { name: "a name in one HTTP/2 range", chance: |o| yes(o.http2 && o.sni == "www.digikala.com" && o.address.starts_with("162.159.199.")) * 0.7, refuses: false },
        Net { name: "HTTP/3 with STUN, off 443", chance: |o| yes(Lane::of(o) == Lane::Http3 && o.opener && o.port != 443) * 0.5, refuses: false },
        Net { name: "one HTTP/3 port", chance: |o| yes(Lane::of(o) == Lane::Http3 && o.opener && o.port == 8443) * 0.6, refuses: false },
        Net { name: "one try in thirty, anywhere", chance: |_| 1.0 / 30.0, refuses: false },
        Net { name: "nothing works", chance: |_| 0.0, refuses: true },
    ];

    #[derive(Debug, Default)]
    struct Result {
        first: Option<u32>,
        end: u32,
        tried: usize,
        hits: usize,
        lanes: usize,
    }

    /// One search on a made-up clock, with the real one's rounds, waits and limits.
    fn simulate(net: &Net, learns: bool, rng: &mut impl Rng) -> Result {
        let mut lanes = [LaneCount::default(); 3];
        let mut learned = Learned::default();
        let mut seen = std::collections::HashSet::new();
        let mut open: Vec<(u32, Options, bool)> = Vec::new();
        let (mut n, mut enough, mut r) = (0, None::<u32>, Result::default());
        for now in (0..).step_by(50) {
            if n < MAX_ROUNDS && now >= n as u32 * ROUND_GAP.as_millis() as u32 {
                let next = if learns { learned.round(n, false, &lanes, rng) } else { round(n, false, rng) };
                for o in next {
                    if lanes[Lane::of(&o) as usize].ok >= ENOUGH || (!seen.insert(format!("{o:?}")) && Lane::of(&o) != Lane::Http3) {
                        continue;
                    }
                    let ok = rng.random_bool((net.chance)(&o));
                    let ms = if ok {
                        rng.random_range(500..2500)
                    } else if net.refuses && o.http2 {
                        300
                    } else {
                        PROBE_TIMEOUT.as_millis() as u32
                    };
                    learned.started(&o);
                    r.tried += 1;
                    open.push((now + ms, o, ok));
                }
                n += 1;
            }
            for (_, o, ok) in open.extract_if(.., |(at, ..)| *at <= now) {
                let l = &mut lanes[Lane::of(&o) as usize];
                l.tried += 1;
                l.ok += usize::from(ok);
                learned.ended(&o, Some(ok));
                if ok {
                    r.first.get_or_insert(now);
                    r.hits += 1;
                    if l.ok >= ENOUGH {
                        enough.get_or_insert(now);
                    }
                }
            }
            r.end = now;
            let since = |t: Option<u32>| t.map(|t| Duration::from_millis((now - t).into()));
            if settled(&lanes, since(r.first), since(enough), |_| true) || (open.is_empty() && n >= MAX_ROUNDS) {
                break;
            }
        }
        r.lanes = lanes.iter().filter(|l| l.ok > 0).count();
        r
    }

    struct Summary {
        /// Out of 1.
        found: f64,
        median: u32,
        p90: u32,
        end: f64,
        tried: f64,
        hits: f64,
        lanes: f64,
    }

    /// The times of the first hit count a search that found nothing as its whole length.
    fn many(net: &Net, learns: bool, runs: usize) -> Summary {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let all: Vec<Result> = (0..runs).map(|_| simulate(net, learns, &mut rng)).collect();
        let mut first: Vec<u32> = all.iter().map(|r| r.first.unwrap_or(r.end)).collect();
        first.sort_unstable();
        let mean = |f: fn(&Result) -> f64| all.iter().map(f).sum::<f64>() / runs as f64;
        Summary {
            found: mean(|r| yes(r.first.is_some())),
            median: first[runs / 2],
            p90: first[runs * 9 / 10],
            end: mean(|r| r.end.into()),
            tried: mean(|r| r.tried as f64),
            hits: mean(|r| r.hits as f64),
            lanes: mean(|r| r.lanes as f64),
        }
    }

    #[test]
    #[ignore = "prints how plain and learning rounds do on made-up networks"]
    fn compare_plain_and_learning_rounds() {
        let all: Vec<_> =
            std::thread::scope(|t| NETS.iter().map(|net| t.spawn(|| [false, true].map(|learns| many(net, learns, 3000)))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        for (net, both) in NETS.iter().zip(all) {
            println!("{}", net.name);
            for (learns, s) in [false, true].into_iter().zip(both) {
                println!(
                    "  {:<8} found {:>5.1}%  first {:>5} ms, 9 in 10 by {:>5} ms  ends {:>5.0} ms  tries {:>5.1}  hits {:>4.1}  kinds {:.2}",
                    if learns { "learning" } else { "plain" },
                    s.found * 100.0,
                    s.median,
                    s.p90,
                    s.end,
                    s.tried,
                    s.hits,
                    s.lanes
                );
            }
        }
    }

    #[test]
    fn a_scan_learns_what_gets_through() {
        let on = |name: &str| {
            let net = NETS.iter().find(|n| n.name == name).unwrap();
            [false, true].map(|learns| many(net, learns, 300))
        };
        let [plain, learning] = on("one WireGuard port");
        assert!(learning.found > plain.found + 0.1, "{} vs {}", learning.found, plain.found);
        let [plain, learning] = on("one HTTP/2 name");
        assert!(learning.hits > plain.hits * 1.5 && learning.tried < plain.tried);
        let [plain, learning] = on("the usual name on one address in ten");
        assert!(learning.found > plain.found - 0.05, "a good name isn't given up after a few misses");
    }

    #[test]
    fn tries_move_to_what_works_and_no_lane_is_dropped() {
        let mut rng = rand::rng();
        let lane = |tried, ok| LaneCount { tried, ok, best_ms: None };
        let learned = Learned::default();
        let plain = PER_ROUND.map(|(_, n)| n);
        assert_eq!(learned.shares(&[lane(30, 0), lane(30, 0), lane(30, 0)]), plain, "nothing works yet, so nothing moves");
        assert_eq!(learned.shares(&[lane(2, 0), lane(5, 1), lane(3, 0)]), plain, "too early to tell");
        assert_eq!(learned.shares(&[lane(12, 0), lane(5, 1), lane(8, 0)]), [FEWEST, 16, FEWEST]);
        assert_eq!(learned.shares(&[lane(5, 1), lane(12, 0), lane(8, 0)]), [12, FEWEST, FEWEST], "WireGuard gets no extra tries");

        let hit = Options { http2: true, sni: "www.python.org".into(), address: "162.159.199.9".into(), ..Default::default() };
        let decoy = Options { decoy: true, sni: crate::decoy::NAME.into(), ..hit.clone() };
        for (hit, near) in [(hit, 5..=16), (decoy, 1..=DECOYS)] {
            let mut learned = Learned::default();
            learned.started(&hit);
            learned.ended(&hit, Some(true));
            let r = learned.round(2, false, &[lane(4, 0), lane(4, 1), lane(4, 0)], &mut rng);
            assert!(r.len() <= plain.iter().sum());
            let like = r.iter().filter(|o| o.http2 && o.sni == hit.sni && o.decoy == hit.decoy && o.address.starts_with("162.159.199.")).count();
            assert!(near.contains(&like), "{like} near {hit:?}");
            assert!(Lane::ALL.iter().all(|l| r.iter().filter(|o| Lane::of(o) == *l).count() >= FEWEST));
        }
    }

    #[test]
    fn a_stopped_try_teaches_nothing() {
        let o = Options { wireguard: true, port: 500, ..Default::default() };
        let mut learned = Learned::default();
        let fresh = learned.weight(&o);
        learned.started(&o);
        assert!(learned.weight(&o) < fresh, "the next ones look elsewhere while it runs");
        learned.ended(&o, None);
        assert_eq!(learned.weight(&o), fresh);
        learned.started(&o);
        learned.ended(&o, Some(false));
        assert!(learned.weight(&o) < fresh && learned.weight(&o) > 0.0);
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
        let mut learned = Learned::default();
        assert_eq!(scan.tries(0, &Default::default(), &mut learned)[0].1, known[0]);
        assert!(scan.tries(1, &Default::default(), &mut learned).iter().all(|(_, o)| *o != known[0]), "once is enough");
        assert!(scan.tries(1, &[count(3), count(0), count(0)], &mut learned).is_empty(), "a lane with enough is done, and the others have no keys");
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
