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

/// Whether an answer from a public resolver could be real. Filters fake one with an address of a private network.
fn on_the_internet(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => !(a.is_private() || a.is_loopback() || a.is_unspecified() || a.is_link_local()),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(a) => on_the_internet(&IpAddr::V4(a)),
            None => {
                let first = a.segments()[0];
                !(a.is_loopback() || a.is_unspecified() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80)
            }
        },
    }
}

/// The addresses of an answer that could be real, or an error when none is left.
fn usable(ips: Vec<IpAddr>) -> Answer {
    let ips: Vec<IpAddr> = ips.into_iter().filter(on_the_internet).collect();
    if ips.is_empty() { Err("no usable address".into()) } else { Ok(ips) }
}

/// The addresses of a name from the public resolvers, over HTTPS first.
async fn public(host: &str) -> Answer {
    let to = UDP.map(|ip| SocketAddr::from((ip, 53)));
    let secure = async { usable(doh(host).await?) };
    let plain = async {
        tokio::time::sleep(HTTPS_FIRST).await;
        usable(udp(host, &to).await?)
    };
    let both: [futures::future::BoxFuture<Answer>; 2] = [Box::pin(secure), Box::pin(plain)];
    futures::future::select_ok(both).await.map(|(ips, _)| ips)
}

/// How long the public resolvers get to correct a made-up answer.
pub const CORRECTED_IN: Duration = Duration::from_secs(3);
/// How long the system has to answer before a server is dialled by its name as it is.
const SYSTEM_QUICK: Duration = Duration::from_millis(400);
/// How long a corrected answer is used again, and one that couldn't be corrected isn't asked for again.
const CORRECT_FOR: Duration = Duration::from_secs(300);
const ASK_AGAIN: Duration = Duration::from_secs(30);

/// A name anyone can look up, unlike one of a home or office network.
fn public_name(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    let own = [".local", ".lan", ".home", ".internal", ".intranet", ".corp", ".private", ".localdomain", ".localhost", ".home.arpa"];
    h.contains('.') && h.parse::<IpAddr>().is_err() && !own.iter().any(|end| h.ends_with(end))
}

/// Whether an address is on the network this PC is on, by the address the PC would use to reach it. Nothing is sent.
fn beside_this_pc(ip: &IpAddr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() {
        return false;
    }
    let any = if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let own = std::net::UdpSocket::bind(any).and_then(|s| s.connect((*ip, 9)).and_then(|()| s.local_addr()));
    match (own.map(|a| a.ip()), ip) {
        (Ok(IpAddr::V4(own)), IpAddr::V4(to)) => {
            let same = if to.octets()[0] == 192 { 2 } else { 3 };
            own.octets()[..same] == to.octets()[..same]
        }
        (Ok(IpAddr::V6(own)), IpAddr::V6(to)) => own.segments()[..4] == to.segments()[..4],
        _ => false,
    }
}

/// A filter's answer: a public name with nothing but addresses of a private network, none of them near this PC.
fn made_up(host: &str, found: &[IpAddr]) -> bool {
    !found.is_empty() && public_name(host) && !found.iter().any(|ip| on_the_internet(ip) || beside_this_pc(ip))
}

type Corrected = std::collections::HashMap<String, (std::time::Instant, Vec<IpAddr>)>;
static CORRECTED: std::sync::Mutex<Option<Corrected>> = std::sync::Mutex::new(None);

/// What the system found for `host`, with the public resolvers' addresses in front when its answer looks made up. The
/// system's own stay behind them, for a server that really is on a private network. The resolvers get `limit` at most.
pub async fn corrected(host: &str, found: Vec<IpAddr>, limit: Duration) -> Vec<IpAddr> {
    if !made_up(host, &found) {
        return found;
    }
    let known = CORRECTED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(host).cloned());
    let real = match known {
        Some((at, ips)) if at.elapsed() < if ips.is_empty() { ASK_AGAIN } else { CORRECT_FOR } => ips,
        _ => {
            let ips = match tokio::time::timeout(limit.min(CORRECTED_IN), ask_public(host)).await {
                Ok(r) => r.unwrap_or_default(),
                // Too short a time says nothing for the next one that asks.
                Err(_) if limit < CORRECTED_IN => return found,
                Err(_) => Vec::new(),
            };
            tracing::info!("a server name was given a private address, so public resolvers were asked: {}", if ips.is_empty() { "nothing better" } else { "found another" });
            let mut m = CORRECTED.lock().unwrap_or_else(|e| e.into_inner());
            let m = m.get_or_insert_default();
            m.retain(|_, (at, _)| at.elapsed() < CORRECT_FOR);
            m.insert(host.to_string(), (std::time::Instant::now(), ips.clone()));
            ips
        }
    };
    unique(real.into_iter().chain(found))
}

async fn ask_public(host: &str) -> Answer {
    #[cfg(test)]
    if let Some((_, real)) = filter::answers(host) {
        // No real address stands for resolvers that are blocked.
        return if real.is_empty() { std::future::pending().await } else { Ok(real) };
    }
    public(host).await
}

async fn ask_system(host: &str) -> std::io::Result<Vec<IpAddr>> {
    #[cfg(test)]
    if let Some((fake, _)) = filter::answers(host) {
        return Ok(fake);
    }
    Ok(unique(tokio::net::lookup_host((host, 0)).await?.map(|a| a.ip())))
}

/// The addresses of a server's name, from the system and corrected when its answer looks made up. The system gets
/// `limit`, and a correction half of it more, so a slow one can't cost the answer there is.
pub async fn lookup(host: &str, limit: Duration) -> std::io::Result<Vec<IpAddr>> {
    let host = host.trim_matches(['[', ']']);
    if let Ok(ip) = host.parse() {
        return Ok(vec![ip]);
    }
    let found = tokio::time::timeout(limit, ask_system(host)).await.map_err(|_| std::io::ErrorKind::TimedOut)??;
    Ok(corrected(host, found, limit / 2).await)
}

/// `p` as Xray should dial it. Xray asks the system for a server's address itself, so one the system has a made-up
/// address for is dialled by its real one. Any other server stays as it is.
pub async fn dialable(p: &crate::model::Profile) -> crate::model::Profile {
    use crate::model::Protocol;
    let entry = crate::chain::entry_of(p);
    let at = entry.as_ref().unwrap_or(p);
    // The decoy's relay looks names up itself, and Hysteria2's ports and the others need no name here.
    if crate::decoy::marked(at) || matches!(at.protocol, Protocol::OpenVpn { .. } | Protocol::Masque { .. }) || !public_name(&at.address) {
        return p.clone();
    }
    let Ok(Ok(found)) = tokio::time::timeout(SYSTEM_QUICK, ask_system(&at.address)).await else { return p.clone() };
    if !made_up(&at.address, &found) {
        return p.clone();
    }
    let ips = corrected(&at.address, found.clone(), CORRECTED_IN).await;
    let Some(ip) = ips.iter().filter(|ip| !found.contains(ip)).min_by_key(|ip| ip.is_ipv6()) else { return p.clone() };
    let dialled = crate::xray::config::with_address(at, *ip);
    if entry.is_some() { crate::chain::attach(p, &dialled) } else { dialled }
}

/// A filter that answers lookups in the system's place, for tests.
#[cfg(test)]
pub(crate) mod filter {
    use super::*;

    type Names = std::collections::HashMap<String, (Vec<IpAddr>, Vec<IpAddr>)>;
    static NAMES: std::sync::Mutex<Option<Names>> = std::sync::Mutex::new(None);

    /// The system says `fake` for `host`, and the public resolvers say `real`.
    pub fn lies(host: &str, fake: &str, real: &str) {
        let ips = |s: &str| s.split_whitespace().map(|ip| ip.parse().unwrap()).collect();
        NAMES.lock().unwrap().get_or_insert_default().insert(host.into(), (ips(fake), ips(real)));
    }

    pub fn answers(host: &str) -> Option<(Vec<IpAddr>, Vec<IpAddr>)> {
        NAMES.lock().unwrap().as_ref()?.get(host).cloned()
    }
}

/// Looks names up with Windows, then at public resolvers when that finds nothing or only a made-up address.
pub struct WithBackup;

impl Resolve for WithBackup {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_string();
            let windows = async {
                let found = ask_system(&host).await.map_err(|e| e.to_string())?;
                if found.is_empty() { Err("no addresses".into()) } else { Ok(corrected(&host, found, CORRECTED_IN).await) }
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
    async fn a_made_up_address_gives_way_to_the_real_one() {
        let ips = |s: &str| s.split_whitespace().map(|ip| ip.parse().unwrap()).collect::<Vec<IpAddr>>();
        let lookup = |host: &'static str| lookup(host, Duration::from_secs(2));
        filter::lies("faked.example.com", "10.77.34.35", "192.0.2.7");
        assert_eq!(lookup("faked.example.com").await.unwrap(), ips("192.0.2.7 10.77.34.35"));
        // Nothing better known: the server may really be there.
        filter::lies("office.example.com", "10.99.1.2", "");
        assert_eq!(lookup("office.example.com").await.unwrap(), ips("10.99.1.2"));
        // A real answer is left alone, also with a private address beside it.
        filter::lies("fine.example.com", "203.0.113.4 10.0.0.1", "192.0.2.9");
        assert_eq!(lookup("fine.example.com").await.unwrap(), ips("203.0.113.4 10.0.0.1"));
        // And so are names that belong to a home network.
        for name in ["nas.local", "nas", "box.home.arpa", "vpn.lan"] {
            filter::lies(name, "10.0.0.5", "192.0.2.9");
            assert_eq!(lookup(name).await.unwrap(), ips("10.0.0.5"), "{name}");
        }
    }

    #[test]
    fn an_address_beside_this_pc_is_not_made_up() {
        let s = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let Some(IpAddr::V4(own)) = s.connect("192.0.2.1:9").and_then(|()| s.local_addr()).ok().map(|a| a.ip()) else { return };
        let [a, b, c, _] = own.octets();
        let near = IpAddr::from([a, b, c, 77]);
        if !on_the_internet(&near) {
            assert!(!made_up("nas.example.com", &[near]));
        }
        assert!(made_up("nas.example.com", &["127.0.0.1".parse().unwrap()]));
    }

    #[tokio::test]
    async fn xray_dials_the_real_address_and_shows_the_same_name() {
        filter::lies("cdn.example.com", "10.77.34.36", "2001:db8::4 192.0.2.8");
        let p = crate::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@cdn.example.com:443?type=ws&security=tls#a").unwrap();
        let d = dialable(&p).await;
        assert_eq!((d.address.as_str(), d.id.as_str()), ("192.0.2.8", p.id.as_str()));
        assert!(matches!(&d.security, crate::model::Security::Tls { sni: Some(s), .. } if s == "cdn.example.com"));
        // Behind an entry, only the entry is dialled from here.
        let q = crate::parse::parse_link("trojan://pw@far.example.com:443?sni=b.example#b").unwrap();
        let d = dialable(&crate::chain::attach(&q, &p)).await;
        assert_eq!((d.address.as_str(), crate::chain::dialled(&d).address.as_str()), ("far.example.com", "192.0.2.8"));
        let plain = crate::parse::parse_link("trojan://pw@192.0.2.1:443?sni=b.example#b").unwrap();
        assert_eq!(dialable(&plain).await, plain);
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

    #[test]
    fn an_answer_on_a_private_address_is_thrown_away() {
        for ip in ["104.18.32.47", "2606:4700::1111", "::ffff:104.18.32.47"] {
            assert!(on_the_internet(&ip.parse().unwrap()), "{ip} should be kept");
        }
        let fake =
            ["10.77.34.34", "10.77.34.35", "10.77.34.36", "192.168.1.1", "172.16.0.1", "127.0.0.1", "0.0.0.0", "169.254.1.1", "::1", "::", "fc00::1", "fd12:3456::1", "fe80::1", "::ffff:10.77.34.35"];
        for ip in fake {
            assert!(!on_the_internet(&ip.parse().unwrap()), "{ip} should be dropped");
        }
    }

    #[test]
    fn an_answer_of_nothing_but_private_addresses_is_an_error() {
        assert_eq!(usable(vec!["10.77.34.35".parse().unwrap()]), Err("no usable address".into()));
        assert_eq!(usable(Vec::new()), Err("no usable address".into()));
        let mixed = vec!["10.77.34.35".parse().unwrap(), "104.18.32.47".parse::<IpAddr>().unwrap()];
        assert_eq!(usable(mixed), Ok(vec!["104.18.32.47".parse().unwrap()]));
    }
}
