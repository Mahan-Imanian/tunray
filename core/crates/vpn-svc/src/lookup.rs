// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Server name lookups for VPN mode, remembered for half an hour. Right after a session or a failed start ends,
//! Windows can take about 2 s to answer while the old adapter goes away, so a switch looks names up while the old
//! session still runs and uses what it found before.
//!
//! While the kill switch is on, Windows' resolver can't reach the network outside the tunnel: it runs in another
//! process, and only TunRay's own programs are let through. Lookups then go over HTTPS from this service to the same
//! public resolvers Xray uses in VPN mode, and an answer up to a day old is used when those can't be reached. That
//! answer stays after a forget(), which only makes the next start ask again.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use vpn_core::doh::{CORRECTED_IN, corrected, doh, unique};
use vpn_core::model::{Profile, Protocol};

const KEEP: Duration = Duration::from_secs(30 * 60);
/// How long an answer stays as a last resort while the kill switch blocks lookups.
const KEEP_STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// Set while the kill switch is on.
static PRIVATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_private(on: bool) {
    PRIVATE.store(on, std::sync::atomic::Ordering::SeqCst);
}

/// Each name with when it was looked up and what was found.
type Found = HashMap<String, (Instant, Vec<IpAddr>)>;

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

/// Counts forget() calls. A lookup that started before one doesn't save its answer, since it may have gone through
/// the resolver that was just dropped.
static FORGETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The addresses a lookup found for this name in the last half hour.
pub fn remembered(host: &str) -> Option<Vec<IpAddr>> {
    let g = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.get(host).filter(|(at, _)| at.elapsed() < KEEP).map(|(_, ips)| ips.clone())
}

fn remember(host: &str, ips: &[IpAddr]) {
    let mut g = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(HashMap::new);
    map.retain(|_, (at, _)| at.elapsed() < KEEP_STALE);
    map.insert(host.to_string(), (Instant::now(), ips.to_vec()));
}

/// Makes the next start look these names up again. What was found stays only as the kill switch's last resort, so a
/// server that didn't answer once while blocked can still be reached by its last known address.
pub fn forget(hosts: &[String]) {
    FORGETS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let expired = Instant::now().checked_sub(KEEP);
    if let Some(map) = FOUND.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        for h in hosts {
            match (expired, map.get_mut(h)) {
                (Some(old), Some((at, _))) => *at = (*at).min(old),
                _ => {
                    map.remove(h);
                }
            }
        }
    }
}

/// What a lookup found up to a day ago, for when no resolver can be reached.
fn stale(host: &str) -> Option<Vec<IpAddr>> {
    let g = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.get(host).filter(|(at, _)| at.elapsed() < KEEP_STALE).map(|(_, ips)| ips.clone())
}

/// One lookup, each address once. Remembered when it finds any. With Windows, or over HTTPS while the kill switch
/// is on.
pub async fn lookup(host: &str, timeout: Duration) -> Result<Vec<IpAddr>, String> {
    let epoch = FORGETS.load(std::sync::atomic::Ordering::SeqCst);
    let ips = if PRIVATE.load(std::sync::atomic::Ordering::SeqCst) {
        match tokio::time::timeout(timeout, doh(host)).await.unwrap_or_else(|_| Err(format!("no answer in {} s", timeout.as_secs()))) {
            Ok(ips) => ips,
            Err(e) => {
                return match stale(host) {
                    Some(ips) => {
                        tracing::warn!("the lookup over HTTPS failed ({e}), so an earlier answer for a server name is used");
                        Ok(ips)
                    }
                    None => Err(format!("the lookup over HTTPS failed: {e}")),
                };
            }
        }
    } else {
        let h = host.to_string();
        let r = tokio::time::timeout(timeout, tokio::task::spawn_blocking(move || std::net::ToSocketAddrs::to_socket_addrs(&(h.as_str(), 0)))).await;
        match r {
            // A filter may have made the answer up. That check has a time limit of its own.
            Ok(Ok(Ok(a))) => corrected(host, unique(a.map(|a| a.ip())), CORRECTED_IN).await,
            Ok(Ok(Err(e))) => return Err(e.to_string()),
            Ok(Err(e)) => return Err(e.to_string()),
            Err(_) => return Err(format!("no answer in {} s", timeout.as_secs())),
        }
    };
    if ips.is_empty() {
        return Err("no addresses".into());
    }
    if FORGETS.load(std::sync::atomic::Ordering::SeqCst) == epoch {
        remember(host, &ips);
    }
    Ok(ips)
}

/// The names a server is reached by: its address for Xray, the `remote` names of an OpenVPN config. Addresses
/// given as IPs need no lookup and aren't listed.
pub fn names(p: &Profile) -> Vec<String> {
    let mut out: Vec<String> = match &p.protocol {
        Protocol::OpenVpn { config, .. } => config
            .lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                (w.next() == Some("remote")).then(|| w.next().map(str::to_string)).flatten()
            })
            .collect(),
        _ => vec![p.address.trim_start_matches('[').trim_end_matches(']').to_string()],
    };
    let mut seen = Vec::new();
    out.retain(|h| {
        !h.is_empty() && h.parse::<IpAddr>().is_err() && !seen.contains(h) && {
            seen.push(h.clone());
            true
        }
    });
    out
}

/// Looks the names up together, so a start finds them remembered. Up to 3 s.
pub async fn warm(names: Vec<String>) {
    let t0 = Instant::now();
    let tasks: Vec<_> = names.into_iter().filter(|h| remembered(h).is_none()).map(|h| tokio::spawn(async move { lookup(&h, Duration::from_secs(3)).await.is_ok() })).collect();
    if tasks.is_empty() {
        return;
    }
    let n = tasks.len();
    let mut ok = 0;
    for t in tasks {
        if matches!(t.await, Ok(true)) {
            ok += 1;
        }
    }
    tracing::info!("looked up {ok} of {n} server name(s) in {} ms", t0.elapsed().as_millis());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_forgets() {
        let ip: IpAddr = "192.0.2.7".parse().unwrap();
        remember("srv.example.invalid", &[ip]);
        assert_eq!(remembered("srv.example.invalid"), Some(vec![ip]));
        forget(&["srv.example.invalid".to_string()]);
        assert_eq!(remembered("srv.example.invalid"), None);
        // Kept as the last resort, unless Windows started less than half an hour ago.
        if Instant::now().checked_sub(KEEP).is_some() {
            assert_eq!(stale("srv.example.invalid"), Some(vec![ip]));
        }
        forget(&["never.example.invalid".to_string()]);
        assert_eq!(stale("never.example.invalid"), None);
    }

    #[test]
    fn an_old_answer_is_kept_as_a_last_resort() {
        let ip: IpAddr = "192.0.2.9".parse().unwrap();
        {
            let mut g = FOUND.lock().unwrap();
            let old = Instant::now().checked_sub(KEEP + Duration::from_secs(60)).unwrap();
            g.get_or_insert_with(HashMap::new).insert("old.example.invalid".into(), (old, vec![ip]));
        }
        assert_eq!(remembered("old.example.invalid"), None);
        assert_eq!(stale("old.example.invalid"), Some(vec![ip]));
    }
}
