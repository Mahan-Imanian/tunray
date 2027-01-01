// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Live traffic: the byte counters a live Xray serves on loopback, and speeds worked out from two readings.

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Bytes apps sent and received through TunRay since that Xray started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Counters {
    pub up: u64,
    pub down: u64,
    /// Bytes back from the server alone, not from sites the rules send directly.
    #[serde(default)]
    pub server_down: u64,
}

/// Speeds in bytes a second, and the bytes since the connection started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Traffic {
    pub up_per_sec: u64,
    pub down_per_sec: u64,
    pub up_total: u64,
    pub down_total: u64,
}

/// The local side's counters from Xray's `/debug/vars`: every byte apps sent to TunRay's inbounds and got back,
/// including sites the rules send directly. Xray 26.11.9 leaves the uplink of VLESS and Shadowsocks outbounds at zero,
/// so the outbound counters can't give an upload speed. None when the answer has no counters, so it isn't a live core's.
pub fn parse(vars: &Value) -> Option<Counters> {
    let inbound = vars.get("stats")?.get("inbound")?.as_object()?;
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let (mut up, mut down) = (0u64, 0u64);
    for (_, v) in inbound.iter().filter(|(tag, _)| !matches!(tag.as_str(), "api" | "metrics" | "in-ctl")) {
        up = up.saturating_add(n(v, "uplink"));
        down = down.saturating_add(n(v, "downlink"));
    }
    // The server's outbound is "proxy", or "proxy~2" and so on once the core moved to another server.
    let server_down = vars["stats"]["outbound"].as_object().into_iter().flatten().filter(|(tag, _)| tag.as_str() == "proxy" || tag.starts_with("proxy~")).map(|(_, v)| n(v, "downlink")).sum();
    Some(Counters { up, down, server_down })
}

fn client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    // Never through a proxy: Whole PC mode points the Windows proxy at TunRay itself.
    CLIENT.get_or_init(|| reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(2)).build().unwrap_or_default())
}

/// Reads the counters of the Xray whose metrics listen on this loopback port.
pub async fn read(port: u16) -> Result<Counters> {
    let body = client().get(format!("http://127.0.0.1:{port}/debug/vars")).send().await?.error_for_status()?.bytes().await?;
    let vars: Value = serde_json::from_slice(&body)?;
    parse(&vars).context("Xray's answer has no traffic counters")
}

/// Bytes that came back through one of that Xray's servers.
pub async fn through(port: u16, tag: &str) -> Result<u64> {
    let body = client().get(format!("http://127.0.0.1:{port}/debug/vars")).send().await?.error_for_status()?.bytes().await?;
    let vars: Value = serde_json::from_slice(&body)?;
    Ok(vars["stats"]["outbound"][tag]["downlink"].as_u64().unwrap_or(0))
}

/// A reading further apart than this gives no speed, since it would average over a time nobody watched.
const MAX_GAP: Duration = Duration::from_secs(5);

/// Turns readings into speeds and totals. Counters start again from zero when Xray restarts or another one takes
/// over, so a reading from a new source, or one lower than the last, counts in full instead of going negative.
#[derive(Debug, Default)]
pub struct Meter {
    last: Option<(u64, Counters, Instant)>,
    total: Counters,
}

impl Meter {
    /// `source` names the Xray that gave the reading: a port or a session number.
    pub fn sample(&mut self, source: u64, now: Counters, at: Instant) -> Traffic {
        let (up, down, rate) = match self.last {
            Some((s, prev, when)) if s == source => {
                let up = if now.up >= prev.up { now.up - prev.up } else { now.up };
                let down = if now.down >= prev.down { now.down - prev.down } else { now.down };
                let gap = at.saturating_duration_since(when);
                (up, down, (!gap.is_zero() && gap <= MAX_GAP).then_some(gap))
            }
            _ => (now.up, now.down, None),
        };
        self.total.up += up;
        self.total.down += down;
        self.last = Some((source, now, at));
        let per_sec = |n: u64| rate.map_or(0, |g| (n as f64 / g.as_secs_f64()).round() as u64);
        Traffic { up_per_sec: per_sec(up), down_per_sec: per_sec(down), up_total: self.total.up, down_total: self.total.down }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from Xray 26.11.9's /debug/vars after two small downloads through a VLESS server.
    const SAMPLE: &str = r#"{"cmdline":["xray.exe","run"],"memstats":{"Alloc":1597312},"observatory":null,
        "stats":{"inbound":{"in-socks":{"downlink":4440,"uplink":103},"in-http":{"downlink":4452,"uplink":120}},
        "outbound":{"direct":{"downlink":0,"uplink":0},"proxy":{"downlink":8860,"uplink":0}},"user":{}}}"#;

    #[test]
    fn reads_the_local_side_of_every_inbound() {
        let v: Value = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(parse(&v), Some(Counters { up: 223, down: 8892, server_down: 8860 }));
        let fresh: Value = serde_json::from_str(r#"{"stats":{"inbound":{},"outbound":{},"user":{}}}"#).unwrap();
        assert_eq!(parse(&fresh), Some(Counters::default()), "no traffic yet reads as zero");
        assert_eq!(parse(&serde_json::json!({ "memstats": {} })), None);
    }

    #[test]
    fn speeds_come_from_two_readings_and_totals_add_up() {
        let t0 = Instant::now();
        let mut m = Meter::default();
        let first = m.sample(1, Counters { up: 1_000, down: 50_000, ..Default::default() }, t0);
        assert_eq!(first, Traffic { up_per_sec: 0, down_per_sec: 0, up_total: 1_000, down_total: 50_000 }, "one reading has no speed yet");
        let second = m.sample(1, Counters { up: 3_000, down: 2_050_000, ..Default::default() }, t0 + Duration::from_secs(2));
        assert_eq!(second, Traffic { up_per_sec: 1_000, down_per_sec: 1_000_000, up_total: 3_000, down_total: 2_050_000 });
    }

    #[test]
    fn a_restart_or_a_new_core_never_gives_negative_speeds() {
        let t0 = Instant::now();
        let mut m = Meter::default();
        m.sample(1, Counters { up: 10_000, down: 900_000, ..Default::default() }, t0);
        // Xray restarted after a crash: its counters start again.
        let after = m.sample(1, Counters { up: 500, down: 4_000, ..Default::default() }, t0 + Duration::from_secs(1));
        assert_eq!(after, Traffic { up_per_sec: 500, down_per_sec: 4_000, up_total: 10_500, down_total: 904_000 });
        // Another server's Xray took over, with counters that happen to be higher.
        let switched = m.sample(2, Counters { up: 20_000, down: 1_000_000, ..Default::default() }, t0 + Duration::from_secs(2));
        assert_eq!(switched, Traffic { up_per_sec: 0, down_per_sec: 0, up_total: 30_500, down_total: 1_904_000 });
    }

    #[test]
    fn a_long_gap_gives_no_speed_but_keeps_the_total() {
        let t0 = Instant::now();
        let mut m = Meter::default();
        m.sample(1, Counters { up: 0, down: 0, ..Default::default() }, t0);
        let later = m.sample(1, Counters { up: 600_000, down: 6_000_000, ..Default::default() }, t0 + Duration::from_secs(60));
        assert_eq!(later, Traffic { up_per_sec: 0, down_per_sec: 0, up_total: 600_000, down_total: 6_000_000 });
    }
}
