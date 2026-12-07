// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Name lookups through a server, the way VPN mode makes them: a DNS query over TCP through Xray's authenticated SOCKS
//! port, or over HTTPS through it. Tests and VPN-mode checks use them, so a server that carries web traffic but not
//! VPN mode's lookups isn't reported as working.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::xray::config::Credentials;

/// A DNS query for the IPv4 addresses of `name`, with recursion wanted.
pub fn query(id: u16, name: &str) -> Result<Vec<u8>> {
    let name = name.trim_end_matches('.');
    if name.is_empty() || name.len() > 253 {
        bail!("not a host name: {name:?}");
    }
    let mut q = Vec::with_capacity(18 + name.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.') {
        if label.is_empty() || label.len() > 63 {
            bail!("not a host name: {name:?}");
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]);
    Ok(q)
}

/// Skips a name in a DNS message, compressed or not, and returns the offset after it.
fn skip_name(msg: &[u8], mut at: usize) -> Result<usize> {
    loop {
        let len = *msg.get(at).context("the answer ends inside a name")? as usize;
        match len {
            0 => return Ok(at + 1),
            l if l & 0xC0 == 0xC0 => return Ok(at + 2),
            l => at += 1 + l,
        }
    }
}

/// The IPv4 addresses in an answer to `query(id, ..)`.
pub fn addresses(msg: &[u8], id: u16) -> Result<Vec<Ipv4Addr>> {
    if msg.len() < 12 {
        bail!("the answer is too short");
    }
    if u16::from_be_bytes([msg[0], msg[1]]) != id || msg[2] & 0x80 == 0 {
        bail!("the answer doesn't belong to the question");
    }
    let rcode = msg[3] & 0x0F;
    if rcode != 0 {
        bail!("the resolver answered with error code {rcode}");
    }
    let questions = u16::from_be_bytes([msg[4], msg[5]]);
    let answers = u16::from_be_bytes([msg[6], msg[7]]);
    let mut at = 12;
    for _ in 0..questions {
        at = skip_name(msg, at)? + 4;
    }
    let mut found = Vec::new();
    for _ in 0..answers {
        at = skip_name(msg, at)?;
        let head = msg.get(at..at + 10).context("the answer ends inside a record")?;
        let (kind, class, len) = (u16::from_be_bytes([head[0], head[1]]), u16::from_be_bytes([head[2], head[3]]), u16::from_be_bytes([head[8], head[9]]) as usize);
        let data = msg.get(at + 10..at + 10 + len).context("the answer ends inside a record")?;
        if kind == 1 && class == 1 && len == 4 {
            found.push(Ipv4Addr::new(data[0], data[1], data[2], data[3]));
        }
        at += 10 + len;
    }
    if found.is_empty() {
        bail!("the answer has no address");
    }
    Ok(found)
}

/// Opens a TCP connection to `to` through a SOCKS5 port that wants a username and password.
async fn socks_connect(port: u16, creds: &Credentials, to: (Ipv4Addr, u16)) -> Result<TcpStream> {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.context("the local SOCKS port refused the connection")?;
    s.write_all(&[5, 1, 2]).await?;
    let mut two = [0u8; 2];
    s.read_exact(&mut two).await?;
    if two != [5, 2] {
        bail!("the local SOCKS port didn't ask for a password");
    }
    let mut auth = vec![1, creds.user.len() as u8];
    auth.extend_from_slice(creds.user.as_bytes());
    auth.push(creds.pass.len() as u8);
    auth.extend_from_slice(creds.pass.as_bytes());
    s.write_all(&auth).await?;
    s.read_exact(&mut two).await?;
    if two != [1, 0] {
        bail!("the local SOCKS port refused the password");
    }
    let mut req = vec![5, 1, 0, 1];
    req.extend_from_slice(&to.0.octets());
    req.extend_from_slice(&to.1.to_be_bytes());
    s.write_all(&req).await?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await?;
    if head[1] != 0 {
        bail!("the local SOCKS port refused the connection with code {}", head[1]);
    }
    let rest = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n).await?;
            n[0] as usize + 2
        }
        t => bail!("the local SOCKS port sent an unknown address type {t}"),
    };
    let mut skip = vec![0u8; rest];
    s.read_exact(&mut skip).await?;
    Ok(s)
}

/// Looks `name` up with a DNS query over TCP to `to`, through Xray's SOCKS port. Returns the time it took.
pub async fn lookup_tcp(port: u16, creds: &Credentials, to: (Ipv4Addr, u16), name: &str, timeout: Duration) -> Result<u32> {
    let start = Instant::now();
    let id = rand::random::<u16>();
    let q = query(id, name)?;
    let work = async {
        let mut s = socks_connect(port, creds, to).await?;
        let mut framed = (q.len() as u16).to_be_bytes().to_vec();
        framed.extend_from_slice(&q);
        s.write_all(&framed).await?;
        let mut len = [0u8; 2];
        s.read_exact(&mut len).await.context("no answer came back")?;
        let mut msg = vec![0u8; u16::from_be_bytes(len) as usize];
        s.read_exact(&mut msg).await.context("the answer was cut off")?;
        addresses(&msg, id)
    };
    tokio::time::timeout(timeout, work).await.map_err(|_| anyhow::anyhow!("no answer within {} ms", timeout.as_millis()))??;
    Ok(start.elapsed().as_millis() as u32)
}

/// Looks `name` up over HTTPS (RFC 8484) with `client`, which goes through the server. Returns the time it took.
pub async fn lookup_https(client: &reqwest::Client, url: &str, name: &str) -> Result<u32> {
    let start = Instant::now();
    let q = query(0, name)?;
    let r = client.post(url).header("content-type", "application/dns-message").header("accept", "application/dns-message").body(q).send().await?;
    if !r.status().is_success() {
        bail!("the resolver returned HTTP {}", r.status().as_u16());
    }
    addresses(&r.bytes().await?, 0)?;
    Ok(start.elapsed().as_millis() as u32)
}

/// The host name in a test address such as `https://www.gstatic.com/generate_204`. None for an address given as an IP.
pub fn host_of(url: &str) -> Option<String> {
    let host = url.split("://").nth(1)?.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    if host.starts_with('[') {
        return None;
    }
    let host = host.split(':').next()?;
    if host.is_empty() || host.parse::<std::net::IpAddr>().is_ok() { None } else { Some(host.to_ascii_lowercase()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer as a resolver sends it: the question, a CNAME, then an A record, with compressed names.
    fn answer(id: u16, rcode: u8) -> Vec<u8> {
        let mut m = query(id, "www.example.com").unwrap();
        m[2] |= 0x80;
        m[3] = 0x80 | rcode;
        m[7] = 2;
        // CNAME to a name pointing back into the question.
        m.extend_from_slice(&[0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 2, 0xC0, 16]);
        m.extend_from_slice(&[0xC0, 16, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 215, 14]);
        m
    }

    #[test]
    fn a_query_asks_for_ipv4_addresses_with_recursion() {
        let q = query(0x1234, "www.example.com.").unwrap();
        assert_eq!(&q[..4], &[0x12, 0x34, 0x01, 0x00]);
        assert_eq!(&q[12..17], &[3, b'w', b'w', b'w', 7]);
        assert_eq!(&q[q.len() - 5..], &[0, 0, 1, 0, 1]);
        assert!(query(1, "").is_err());
        assert!(query(1, "a..b").is_err());
        assert!(query(1, &"a".repeat(64)).is_err());
    }

    #[test]
    fn the_addresses_are_read_past_a_cname() {
        assert_eq!(addresses(&answer(7, 0), 7).unwrap(), vec![Ipv4Addr::new(93, 184, 215, 14)]);
    }

    #[test]
    fn a_wrong_id_an_error_or_no_address_fails() {
        assert!(addresses(&answer(7, 0), 8).is_err());
        assert!(format!("{:#}", addresses(&answer(7, 2), 7).unwrap_err()).contains("error code 2"));
        let mut empty = answer(7, 0);
        empty[7] = 0;
        assert!(addresses(&empty, 7).is_err());
        let cut = answer(7, 0);
        assert!(addresses(&cut[..cut.len() - 2], 7).is_err());
        assert!(addresses(&[0; 5], 7).is_err());
    }

    #[test]
    fn the_host_comes_from_the_test_address() {
        assert_eq!(host_of("https://www.gstatic.com/generate_204").as_deref(), Some("www.gstatic.com"));
        assert_eq!(host_of("http://Example.com:8080?x=1").as_deref(), Some("example.com"));
        assert_eq!(host_of("https://1.1.1.1/cdn-cgi/trace"), None);
        assert_eq!(host_of("https://[2606:4700::1111]/"), None);
        assert_eq!(host_of("nothing"), None);
    }

    /// A SOCKS5 server that wants `user`/`pass`, expects a CONNECT to 192.0.2.53:53, and answers one DNS query.
    async fn fake_socks(reply: impl Fn(&[u8]) -> Option<Vec<u8>> + Send + 'static) -> u16 {
        let l = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut b = [0u8; 3];
            s.read_exact(&mut b).await.unwrap();
            s.write_all(&[5, 2]).await.unwrap();
            let mut auth = [0u8; 2 + 4 + 1 + 4];
            s.read_exact(&mut auth).await.unwrap();
            assert_eq!(&auth, b"\x01\x04user\x04pass");
            s.write_all(&[1, 0]).await.unwrap();
            let mut req = [0u8; 10];
            s.read_exact(&mut req).await.unwrap();
            assert_eq!(req, [5, 1, 0, 1, 192, 0, 2, 53, 0, 53]);
            s.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).await.unwrap();
            let mut len = [0u8; 2];
            s.read_exact(&mut len).await.unwrap();
            let mut q = vec![0u8; u16::from_be_bytes(len) as usize];
            s.read_exact(&mut q).await.unwrap();
            if let Some(a) = reply(&q) {
                let mut framed = (a.len() as u16).to_be_bytes().to_vec();
                framed.extend_from_slice(&a);
                s.write_all(&framed).await.unwrap();
            }
            // Held open, as Xray holds a lookup it couldn't answer.
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        port
    }

    fn creds() -> Credentials {
        Credentials { user: "user".into(), pass: "pass".into() }
    }

    #[tokio::test]
    async fn a_lookup_through_socks_reads_the_answer() {
        let port = fake_socks(|q| {
            let mut a = answer(u16::from_be_bytes([q[0], q[1]]), 0);
            a[0] = q[0];
            a[1] = q[1];
            Some(a)
        })
        .await;
        lookup_tcp(port, &creds(), (Ipv4Addr::new(192, 0, 2, 53), 53), "www.example.com", Duration::from_secs(2)).await.unwrap();
    }

    #[tokio::test]
    async fn a_lookup_nobody_answers_times_out() {
        let port = fake_socks(|_| None).await;
        let e = lookup_tcp(port, &creds(), (Ipv4Addr::new(192, 0, 2, 53), 53), "www.example.com", Duration::from_millis(300)).await.unwrap_err();
        assert!(format!("{e:#}").contains("no answer within"), "{e:#}");
    }
}
