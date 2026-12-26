// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Name lookups at public resolvers, for when Windows' own resolver can't be used or doesn't find a name.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// DNS over HTTPS with JSON answers, reached by address so no lookup is needed first.
const DOH: &[&str] = &["https://1.1.1.1/dns-query", "https://8.8.8.8/resolve"];
/// The same resolvers over plain DNS, for networks that block them over HTTPS.
const UDP: [[u8; 4]; 2] = [[8, 8, 8, 8], [1, 1, 1, 1]];
/// How long the first resolver has before the next is asked too. Callers allow 3 to 5 s in all, and a resolver
/// that is silently blocked would otherwise use all of it.
const DOH_STAGGER: Duration = Duration::from_secs(1);
/// How long HTTPS has before plain DNS is tried too.
const HTTPS_FIRST: Duration = Duration::from_millis(1500);
/// How long Windows has before the public resolvers are asked as well.
const WINDOWS_FIRST: Duration = Duration::from_secs(4);
const UDP_TIMEOUT: Duration = Duration::from_secs(3);

pub fn unique(found: impl IntoIterator<Item = IpAddr>) -> Vec<IpAddr> {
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
pub async fn doh(host: &str) -> Result<Vec<IpAddr>, String> {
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

/// Plain DNS queries to the public resolvers at once. The first with addresses wins.
async fn udp(host: &str, to: &[SocketAddr]) -> Result<Vec<IpAddr>, String> {
    let ask = |to: SocketAddr| async move {
        let id = rand::random::<u16>();
        let q = crate::dnscheck::query(id, host).map_err(|e| e.to_string())?;
        let s = tokio::net::UdpSocket::bind("0.0.0.0:0").await.map_err(|e| e.to_string())?;
        s.connect(to).await.map_err(|e| e.to_string())?;
        s.send(&q).await.map_err(|e| e.to_string())?;
        let mut buf = [0u8; 1500];
        let n = tokio::time::timeout(UDP_TIMEOUT, s.recv(&mut buf)).await.map_err(|_| "no answer".to_string())?.map_err(|e| e.to_string())?;
        crate::dnscheck::addresses(&buf[..n], id).map(|a| unique(a.into_iter().map(IpAddr::V4))).map_err(|e| e.to_string())
    };
    futures::future::select_ok(to.iter().map(|t| Box::pin(ask(*t)))).await.map(|(ips, _)| ips)
}

type Answer = Result<Vec<IpAddr>, String>;

/// Whether a plain DNS answer could be real. Filters fake one with an address of a private network.
fn on_the_internet(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => !(a.is_private() || a.is_loopback() || a.is_unspecified() || a.is_link_local()),
        IpAddr::V6(_) => true,
    }
}

/// The addresses of a name from the public resolvers, over HTTPS first.
async fn public(host: &str) -> Answer {
    let to = UDP.map(|ip| SocketAddr::from((ip, 53)));
    let plain = async {
        tokio::time::sleep(HTTPS_FIRST).await;
        let ips: Vec<IpAddr> = udp(host, &to).await?.into_iter().filter(on_the_internet).collect();
        if ips.is_empty() { Err("no usable address".into()) } else { Ok(ips) }
    };
    let both: [futures::future::BoxFuture<Answer>; 2] = [Box::pin(doh(host)), Box::pin(plain)];
    futures::future::select_ok(both).await.map(|(ips, _)| ips)
}

/// Looks names up with Windows, then at public resolvers when that finds nothing.
pub struct WithBackup;

impl Resolve for WithBackup {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_string();
            let windows = async {
                let ips = tokio::net::lookup_host((host.as_str(), 0)).await.map(|a| unique(a.map(|a| a.ip()))).map_err(|e| e.to_string())?;
                if ips.is_empty() { Err("no addresses".into()) } else { Ok(ips) }
            };
            let other = async {
                let r = public(&host).await;
                tracing::info!("Windows found no address for a download, so public resolvers were asked: {}", if r.is_ok() { "found" } else { "not found" });
                r
            };
            let ips = crate::race::with_backup(WINDOWS_FIRST, windows, other).await?;
            Ok(Box::new(ips.into_iter().map(|ip| SocketAddr::new(ip, 0))) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[tokio::test]
    async fn a_plain_dns_answer_is_read() {
        let server = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let to = server.local_addr().unwrap();
        let answer = tokio::spawn(async move {
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).await.unwrap();
            let mut m = buf[..n].to_vec();
            (m[2], m[3], m[7]) = (0x81, 0x80, 1);
            m.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 192, 0, 2, 4]);
            server.send_to(&m, from).await.unwrap();
        });
        assert_eq!(udp("sub.example.com", &[to]).await, Ok(vec!["192.0.2.4".parse().unwrap()]));
        answer.await.unwrap();
    }
}
