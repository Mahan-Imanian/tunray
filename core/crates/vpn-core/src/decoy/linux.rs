// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Sending a decoy on Linux and Android without root. Bytes that reach a socket through a pipe aren't copied: the
//! connection keeps pointing at the program's own page until the server has confirmed them. So the decoy leaves first
//! with a TTL that ends before the server, then the real bytes take its place, and Linux sends those again by itself.

use std::io::{Error, Result};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::{Duration, Instant};

use libc::{c_int, c_void};

/// How long the decoy may take to leave.
const LEAVE: Duration = Duration::from_secs(1);

pub fn raw(s: &impl AsRawFd) -> RawFd {
    s.as_raw_fd()
}

fn set(s: RawFd, level: c_int, name: c_int, v: c_int) -> Result<()> {
    // SAFETY: a 4 byte option read from a live integer.
    let r = unsafe { libc::setsockopt(s, level, name, (&raw const v).cast(), 4) };
    if r == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

fn hops_option(v6: bool) -> (c_int, c_int) {
    if v6 { (libc::IPPROTO_IPV6, libc::IPV6_UNICAST_HOPS) } else { (libc::IPPROTO_IP, libc::IP_TTL) }
}

pub fn set_ttl(s: RawFd, ttl: u8, v6: bool) -> Result<()> {
    let (level, name) = hops_option(v6);
    set(s, level, name, ttl as c_int)
}

fn ttl(s: RawFd, v6: bool) -> Result<u8> {
    let (level, name) = hops_option(v6);
    let (mut v, mut n) = (0 as c_int, 4);
    // SAFETY: a 4 byte option written to a live integer.
    let r = unsafe { libc::getsockopt(s, level, name, (&raw mut v).cast(), &mut n) };
    if r == 0 { Ok(v.clamp(1, 255) as u8) } else { Err(Error::last_os_error()) }
}

/// Keeps a socket on one interface.
pub fn bind_adapter(s: RawFd, index: u32, _v6: bool) -> Result<()> {
    let mut name = [0u8; libc::IF_NAMESIZE];
    // SAFETY: the buffer is as long as if_indextoname asks for, and setsockopt reads no more than that.
    let r = unsafe {
        if libc::if_indextoname(index, name.as_mut_ptr().cast()).is_null() {
            return Err(Error::last_os_error());
        }
        libc::setsockopt(s, libc::SOL_SOCKET, libc::SO_BINDTODEVICE, name.as_ptr().cast(), name.len() as libc::socklen_t)
    };
    if r == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

pub fn adapter_index(name: &str) -> Option<u32> {
    let name = std::ffi::CString::new(name).ok()?;
    // SAFETY: a zero-terminated name.
    let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
    (index != 0).then_some(index)
}

/// Finds a dead connection in about a minute, as Xray's own sockets do.
pub fn keep_alive(s: RawFd) {
    let _ = set(s, libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1);
    let _ = set(s, libc::IPPROTO_TCP, libc::TCP_KEEPIDLE, 45);
    let _ = set(s, libc::IPPROTO_TCP, libc::TCP_KEEPINTVL, 15);
}

/// Linux' own numbers of a connection.
pub struct Info {
    pub rtt: Duration,
    pub mss: usize,
    /// Packets on the way.
    unacked: u32,
    /// Packets sent, which Linux counts since 4.2.
    sent: u32,
}

pub fn info(s: RawFd) -> Option<Info> {
    // The first fields of `tcp_info`, the same since Linux 2.6: 8 bytes, then 32 bit numbers.
    let mut b = [0u32; 35];
    let mut n = size_of_val(&b) as libc::socklen_t;
    // SAFETY: the buffer is as long as said.
    let r = unsafe { libc::getsockopt(s, libc::IPPROTO_TCP, libc::TCP_INFO, b.as_mut_ptr().cast(), &mut n) };
    (r == 0 && n >= 72).then(|| Info { rtt: Duration::from_micros(b[17] as u64), mss: b[4] as usize, unacked: b[6], sent: b[34] })
}

/// A page the kernel sends from. Shared, so it stays the same page when the process starts another one.
struct Page {
    at: *mut u8,
    len: usize,
}

impl Page {
    fn new(b: &[u8]) -> Result<Page> {
        // SAFETY: a new mapping, at least as long as what's copied into it.
        unsafe {
            let at = libc::mmap(std::ptr::null_mut(), b.len(), libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED | libc::MAP_ANONYMOUS, -1, 0);
            if at == libc::MAP_FAILED {
                return Err(Error::last_os_error());
            }
            let page = Page { at: at.cast(), len: b.len() };
            page.write(b);
            Ok(page)
        }
    }

    fn write(&self, b: &[u8]) {
        assert!(b.len() <= self.len);
        for (i, b) in b.iter().enumerate() {
            // SAFETY: within the mapping. Volatile, since the reader is the kernel.
            unsafe { self.at.add(i).write_volatile(*b) };
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: mapped once, in `new`. The connection holds the page itself for as long as it needs it.
        unsafe { libc::munmap(self.at.cast::<c_void>(), self.len) };
    }
}

fn pipe() -> Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    // SAFETY: two new descriptors, each owned once.
    unsafe {
        if libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
            return Err(Error::last_os_error());
        }
        Ok((OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])))
    }
}

/// Hands the page to the connection without a copy.
fn send_page(s: RawFd, page: &Page) -> Result<()> {
    let (from, to) = pipe()?;
    let part = libc::iovec { iov_base: page.at.cast(), iov_len: page.len };
    // SAFETY: the mapping outlives the call, and the pipe holds the page after it.
    let n = unsafe { libc::vmsplice(to.as_raw_fd(), &part, 1, 0) };
    if n != page.len as isize {
        return Err(if n < 0 { Error::last_os_error() } else { Error::other("the pipe took a part") });
    }
    // SAFETY: descriptors that are open here.
    let n = unsafe { libc::splice(from.as_raw_fd(), std::ptr::null_mut(), s, std::ptr::null_mut(), page.len, libc::SPLICE_F_NONBLOCK as _) };
    if n == page.len as isize { Ok(()) } else { Err(if n < 0 { Error::last_os_error() } else { Error::other("the connection took a part") }) }
}

fn send_all(s: RawFd, mut b: &[u8]) -> Result<()> {
    let until = Instant::now() + LEAVE;
    while !b.is_empty() {
        // SAFETY: the length is the slice's.
        let n = unsafe { libc::send(s, b.as_ptr().cast(), b.len(), libc::MSG_NOSIGNAL) };
        if n > 0 {
            b = &b[n as usize..];
            continue;
        }
        let e = Error::last_os_error();
        if e.kind() != std::io::ErrorKind::WouldBlock || Instant::now() > until {
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// Sends `decoy` with `low` as its TTL, puts `real` in its place, then sends `tail`. The caller keeps the socket open
/// meanwhile, and drops it after an error. `settle` covers queues below TCP, such as Wi-Fi's.
pub fn send_decoy(s: RawFd, real: &[u8], decoy: Vec<u8>, tail: &[u8], low: u8, v6: bool, settle: Duration) -> Result<()> {
    assert_eq!(real.len(), decoy.len());
    let before = info(s).ok_or_else(|| Error::other("Linux doesn't report on this connection"))?;
    let normal = ttl(s, v6)?;
    set(s, libc::IPPROTO_TCP, libc::TCP_NODELAY, 1)?;
    let page = Page::new(&decoy)?;
    set_ttl(s, low, v6)?;
    send_page(s, &page)?;
    let until = Instant::now() + LEAVE;
    while info(s).is_none_or(|i| i.unacked == 0 && i.sent == before.sent) {
        if Instant::now() > until {
            return Err(Error::other("the decoy didn't leave"));
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    std::thread::sleep(settle);
    page.write(real);
    set_ttl(s, normal, v6)?;
    // Three packets after the gap make the server ask for the missing part at once, without waiting for a timer.
    let third = tail.len().div_ceil(3).max(1);
    tail.chunks(third).try_for_each(|c| send_all(s, c))
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn the_page_is_sent_without_a_copy() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let s = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut c = l.accept().unwrap().0;
        let page = Page::new(b"decoy").unwrap();
        send_page(s.as_raw_fd(), &page).unwrap();
        // Nothing has read it yet, so what's read is what the page holds by then.
        page.write(b"real!");
        drop(page);
        let mut got = [0; 5];
        c.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"real!");
        assert!(info(s.as_raw_fd()).is_some_and(|i| i.mss > 500));
    }
}
