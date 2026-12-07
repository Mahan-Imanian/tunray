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

use vpn_core::model::{Profile, Protocol};

const KEEP: Duration = Duration::from_secs(30 * 60);
/// How long an answer stays as a last resort while the kill switch blocks lookups.
const KEEP_STALE: Duration = Duration::from_secs(24 * 60 * 60);
/// DNS over HTTPS with JSON answers, reached by address so no lookup is needed first.
const DOH: &[&str] = &["https://1.1.1.1/dns-query", "https://8.8.8.8/resolve"];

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

fn unique(found: impl IntoIterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = Vec::new();
    for ip in found {
        if !ips.contains(&ip) {
            ips.push(ip);
        }
    }
    ips
}

/// The addresses in a JSON DNS answer (A and AAAA records), skipping CNAMEs and anything else.
fn parse_doh(body: &[u8]) -> Vec<IpAddr> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else { return Vec::new() };
    v["Answer"].as_array().into_iter().flatten().filter(|a| matches!(a["type"].as_u64(), Some(1 | 28))).filter_map(|a| a["data"].as_str()?.parse().ok()).collect()
}

/// How long the first resolver has before the next is asked too. Callers allow 3 to 5 s in all, and a resolver
/// that is silently blocked would otherwise use all of it.
const DOH_STAGGER: Duration = Duration::from_secs(1);

/// A and AAAA over HTTPS from one resolver.
async fn doh_one(client: reqwest::Client, base: &'static str, host: String) -> Result<Vec<IpAddr>, String> {
    let ask = |kind: &'static str| {
        let client = client.clone();
        let url = reqwest::Url::parse_with_params(base, &[("name", host.as_str()), ("type", kind)]);
        async move {
            let r = client.get(url.map_err(|e| e.to_string())?).header("accept", "application/dns-json").send().await.map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("HTTP {}", r.status().as_u16()));
            }
            Ok(parse_doh(&r.bytes().await.map_err(|e| e.to_string())?))
        }
    };
    let (a, aaaa) = tokio::join!(ask("A"), ask("AAAA"));
    let mut found = Vec::new();
    let mut last = String::from("no addresses");
    for r in [a, aaaa] {
        match r {
            Ok(ips) => found.extend(ips),
            Err(e) => last = e,
        }
    }
    let found = unique(found);
    if found.is_empty() { Err(last) } else { Ok(found) }
}

/// A and AAAA over HTTPS. The next resolver is asked when the one before fails, or hasn't answered within
/// DOH_STAGGER. The first with addresses wins.
async fn doh(host: &str) -> Result<Vec<IpAddr>, String> {
    let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build().map_err(|e| e.to_string())?;
    let mut asking = tokio::task::JoinSet::new();
    let mut next = DOH.iter();
    let mut last = String::from("no addresses");
    loop {
        if let Some(&base) = next.next() {
            asking.spawn(doh_one(client.clone(), base, host.to_string()));
        }
        if asking.is_empty() {
            return Err(last);
        }
        let more = next.len() > 0;
        tokio::select! {
            r = asking.join_next() => match r {
                Some(Ok(Ok(ips))) => return Ok(ips),
                Some(Ok(Err(e))) => last = e,
                Some(Err(e)) => last = e.to_string(),
                None => return Err(last),
            },
            () = tokio::time::sleep(DOH_STAGGER), if more => {}
        }
    }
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
            Ok(Ok(Ok(a))) => unique(a.map(|a| a.ip())),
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

    #[test]
    fn doh_answers_keep_only_addresses() {
        let body = br#"{"Status":0,"Answer":[{"name":"a.example.","type":5,"TTL":60,"data":"b.example."},{"name":"b.example.","type":1,"TTL":60,"data":"192.0.2.1"},{"name":"b.example.","type":28,"TTL":60,"data":"2001:db8::1"},{"type":1,"data":"not an ip"}]}"#;
        assert_eq!(parse_doh(body), vec!["192.0.2.1".parse::<IpAddr>().unwrap(), "2001:db8::1".parse().unwrap()]);
        assert!(parse_doh(br#"{"Status":3}"#).is_empty());
        assert!(parse_doh(b"<html>").is_empty());
    }

    #[test]
    fn doh_urls_carry_the_name_as_a_parameter() {
        let u = reqwest::Url::parse_with_params(DOH[0], &[("name", "srv.example.com"), ("type", "A")]).unwrap();
        assert_eq!(u.as_str(), "https://1.1.1.1/dns-query?name=srv.example.com&type=A");
    }
}
