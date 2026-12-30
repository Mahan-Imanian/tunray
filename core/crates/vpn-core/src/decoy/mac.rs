// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Sending a decoy on macOS, as root. macOS sends lost bytes again from a copy of its own, so they can't be swapped
//! there. The decoy goes out as a packet of its own instead, made to look like the connection's next one. The connection
//! knows nothing of it and sends only the real hello.

use std::io::{Error, Result};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::{Duration, Instant};

pub use super::unix::*;

/// From Apple's netinet/tcp_private.h.
const TCP_INFO: libc::c_int = 0x200;
/// ACK and PSH, as on any packet that ends a write.
const FLAGS: u8 = 0x18;

fn bound_option(v6: bool) -> (libc::c_int, libc::c_int) {
    if v6 { (libc::IPPROTO_IPV6, libc::IPV6_BOUND_IF) } else { (libc::IPPROTO_IP, libc::IP_BOUND_IF) }
}

/// Keeps a socket on one interface.
pub fn bind_adapter(s: RawFd, index: u32, v6: bool) -> Result<()> {
    let (level, name) = bound_option(v6);
    set(s, level, name, index as libc::c_int)
}

/// Finds a dead connection in about a minute, as Xray's own sockets do.
pub fn keep_alive(s: RawFd) {
    let _ = set(s, libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1);
    let _ = set(s, libc::IPPROTO_TCP, libc::TCP_KEEPALIVE, 45);
    let _ = set(s, libc::IPPROTO_TCP, libc::TCP_KEEPINTVL, 15);
}

/// macOS' own numbers of a connection.
#[derive(Debug)]
pub struct Info {
    pub rtt: Duration,
    pub mss: usize,
    /// Where its next byte goes, and the next one it expects.
    seq: u32,
    ack: u32,
    window: u16,
}

pub fn info(s: RawFd) -> Option<Info> {
    // The start of `tcp_info`, the same from macOS 13 to 15: 4 single bytes, then 32 bit numbers.
    let mut b = [0u32; 18];
    let mut n = size_of_val(&b) as libc::socklen_t;
    // SAFETY: the buffer is as long as said.
    let r = unsafe { libc::getsockopt(s, libc::IPPROTO_TCP, TCP_INFO, b.as_mut_ptr().cast(), &mut n) };
    let scale = b[0].to_ne_bytes()[3].min(14);
    let window = (b[11] >> scale).clamp(1, u16::MAX as u32) as u16;
    (r == 0 && n as usize == size_of_val(&b)).then(|| Info { rtt: Duration::from_millis(b[6] as u64), mss: b[3] as usize, seq: b[13], ack: b[14], window })
}

/// Whether this process may send packets of its own, and `info` reads the right numbers: each end of a connection has to
/// expect what the other one sends next.
pub fn can_send(a: RawFd, b: RawFd) -> bool {
    let agree = || matches!((info(a), info(b)), (Some(a), Some(b)) if a.seq == b.ack && b.seq == a.ack && a.seq != a.ack);
    let until = Instant::now() + Duration::from_millis(200);
    while !agree() {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    packets(false).is_ok()
}

/// A socket that sends TCP packets as they are given. The system writes the IP header.
fn packets(v6: bool) -> Result<OwnedFd> {
    // SAFETY: a new descriptor, owned once.
    unsafe {
        let s = libc::socket(if v6 { libc::AF_INET6 } else { libc::AF_INET }, libc::SOCK_RAW, libc::IPPROTO_TCP);
        if s < 0 {
            return Err(Error::last_os_error());
        }
        libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC);
        Ok(OwnedFd::from_raw_fd(s))
    }
}

type Name = (libc::sockaddr_storage, libc::socklen_t);

/// One end of a connection, as the system has it.
fn end(s: RawFd, of: unsafe extern "C" fn(RawFd, *mut libc::sockaddr, *mut libc::socklen_t) -> libc::c_int) -> Result<Name> {
    // SAFETY: plain bytes, for which zero is a value, and a buffer that holds any address.
    unsafe {
        let mut a: libc::sockaddr_storage = std::mem::zeroed();
        let mut n = size_of_val(&a) as libc::socklen_t;
        if of(s, (&raw mut a).cast(), &mut n) == 0 { Ok((a, n)) } else { Err(Error::last_os_error()) }
    }
}

/// Takes the port out of the name, since a socket for packets has none.
fn split_port((a, _): &mut Name) -> SocketAddr {
    // SAFETY: the family says which address it is, and the storage is aligned for both.
    unsafe {
        if a.ss_family == libc::AF_INET6 as libc::sa_family_t {
            let a = &mut *(&raw mut *a).cast::<libc::sockaddr_in6>();
            SocketAddr::new(Ipv6Addr::from(a.sin6_addr.s6_addr).into(), u16::from_be(std::mem::take(&mut a.sin6_port)))
        } else {
            let a = &mut *(&raw mut *a).cast::<libc::sockaddr_in>();
            SocketAddr::new(Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes()).into(), u16::from_be(std::mem::take(&mut a.sin_port)))
        }
    }
}

fn sum(b: &[u8]) -> u32 {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]) as u32).sum()
}

fn segment(from: SocketAddr, to: SocketAddr, i: &Info, data: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(20 + data.len());
    p.extend(from.port().to_be_bytes());
    p.extend(to.port().to_be_bytes());
    p.extend(i.seq.to_be_bytes());
    p.extend(i.ack.to_be_bytes());
    p.extend([5 << 4, FLAGS]);
    p.extend(i.window.to_be_bytes());
    p.extend([0; 4]);
    p.extend(data);
    let addresses = [from, to].map(|a| match a.ip() {
        IpAddr::V4(ip) => sum(&ip.octets()),
        IpAddr::V6(ip) => sum(&ip.octets()),
    });
    let mut check = addresses[0] + addresses[1] + libc::IPPROTO_TCP as u32 + p.len() as u32 + sum(&p);
    while check > 0xffff {
        check = (check & 0xffff) + (check >> 16);
    }
    p[16..18].copy_from_slice(&(!(check as u16)).to_be_bytes());
    p
}

/// Sends `data` as the next packet of connection `s`, which the system doesn't count.
fn send_beside(s: RawFd, i: &Info, data: &[u8], ttl: u8, v6: bool) -> Result<()> {
    let (mut from, mut to) = (end(s, libc::getsockname)?, end(s, libc::getpeername)?);
    let p = segment(split_port(&mut from), split_port(&mut to), i, data);
    let out = packets(v6)?;
    let o = out.as_raw_fd();
    set_ttl(o, ttl, v6)?;
    let (level, name) = bound_option(v6);
    let adapter = get(s, level, name)?;
    if adapter != 0 {
        set(o, level, name, adapter)?;
    }
    // SAFETY: names the system gave, with their own lengths, and the packet's length.
    let sent = unsafe {
        if libc::bind(o, (&raw const from.0).cast(), from.1) != 0 {
            return Err(Error::last_os_error());
        }
        libc::sendto(o, p.as_ptr().cast(), p.len(), 0, (&raw const to.0).cast(), to.1)
    };
    if sent == p.len() as isize { Ok(()) } else { Err(Error::last_os_error()) }
}

/// Sends `decoy` with `low` as its TTL, then `real` and `tail` as the connection itself. `settle` keeps them apart in
/// queues below TCP, such as Wi-Fi's.
pub fn send_decoy(s: RawFd, real: &[u8], decoy: Vec<u8>, tail: &[u8], low: u8, v6: bool, settle: Duration) -> Result<()> {
    assert_eq!(real.len(), decoy.len());
    let i = info(s).ok_or_else(|| Error::other("macOS doesn't report on this connection"))?;
    set(s, libc::IPPROTO_TCP, libc::TCP_NODELAY, 1)?;
    send_beside(s, &i, &decoy, low, v6)?;
    std::thread::sleep(settle);
    send_all(s, real)?;
    send_all(s, tail)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn a_packet_has_the_right_header_and_checksum() {
        let i = Info { rtt: Duration::ZERO, mss: 1400, seq: 0x0102_0304, ack: 0x0506_0708, window: 512 };
        for (a, b) in [("192.0.2.1:50000", "203.0.113.9:443"), ("[2001:db8::1]:50000", "[2001:db8::2]:443")] {
            let (a, b): (SocketAddr, SocketAddr) = (a.parse().unwrap(), b.parse().unwrap());
            for data in [&b"odd"[..], b"even"] {
                let p = segment(a, b, &i, data);
                assert_eq!(p[..16], [0xc3, 0x50, 1, 0xbb, 1, 2, 3, 4, 5, 6, 7, 8, 0x50, 0x18, 2, 0]);
                assert_eq!(&p[20..], data);
                let ip = |a: SocketAddr| match a.ip() {
                    IpAddr::V4(ip) => sum(&ip.octets()),
                    IpAddr::V6(ip) => sum(&ip.octets()),
                };
                let whole = ip(a) + ip(b) + 6 + p.len() as u32 + sum(&p);
                assert_eq!((whole & 0xffff) + (whole >> 16), 0xffff, "a receiver's sum over it all");
            }
        }
    }

    /// Needs root: `sudo -E cargo test -p vpn-core --lib -- --ignored a_packet_beside`. Nothing on loopback counts hops,
    /// so here the decoy arrives, which shows the system takes it for the connection's own.
    #[test]
    #[ignore = "needs root"]
    fn a_packet_beside_the_connection_is_taken_for_its_own() {
        for at in ["127.0.0.1:0", "[::1]:0"] {
            let l = std::net::TcpListener::bind(at).unwrap();
            let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
            let mut s = l.accept().unwrap().0;
            assert!(can_send(raw(&c), raw(&s)));
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            send_decoy(raw(&c), b"real", b"fake".to_vec(), b", then the rest", 64, at.starts_with('['), Duration::from_millis(30)).unwrap();
            let mut got = [0; 19];
            s.read_exact(&mut got).unwrap();
            assert_eq!(&got, b"fake, then the rest", "{at}");
        }
    }
}
