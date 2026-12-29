// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What Linux, Android and macOS share for a decoy.

use std::io::{Error, Result};
use std::os::fd::{AsRawFd, RawFd};
use std::time::{Duration, Instant};

use libc::c_int;

/// How long bytes may take to leave.
pub const LEAVE: Duration = Duration::from_secs(1);

#[cfg(target_os = "macos")]
const NO_SIGNAL: c_int = 0;
#[cfg(not(target_os = "macos"))]
const NO_SIGNAL: c_int = libc::MSG_NOSIGNAL;

pub fn raw(s: &impl AsRawFd) -> RawFd {
    s.as_raw_fd()
}

pub fn set(s: RawFd, level: c_int, name: c_int, v: c_int) -> Result<()> {
    // SAFETY: a 4 byte option read from a live integer.
    let r = unsafe { libc::setsockopt(s, level, name, (&raw const v).cast(), 4) };
    if r == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

pub fn get(s: RawFd, level: c_int, name: c_int) -> Result<c_int> {
    let (mut v, mut n) = (0 as c_int, 4);
    // SAFETY: a 4 byte option written to a live integer.
    let r = unsafe { libc::getsockopt(s, level, name, (&raw mut v).cast(), &mut n) };
    if r == 0 { Ok(v) } else { Err(Error::last_os_error()) }
}

pub fn hops_option(v6: bool) -> (c_int, c_int) {
    if v6 { (libc::IPPROTO_IPV6, libc::IPV6_UNICAST_HOPS) } else { (libc::IPPROTO_IP, libc::IP_TTL) }
}

pub fn set_ttl(s: RawFd, ttl: u8, v6: bool) -> Result<()> {
    let (level, name) = hops_option(v6);
    set(s, level, name, ttl as c_int)
}

pub fn adapter_index(name: &str) -> Option<u32> {
    let name = std::ffi::CString::new(name).ok()?;
    // SAFETY: a zero-terminated name.
    let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
    (index != 0).then_some(index)
}

pub fn send_all(s: RawFd, mut b: &[u8]) -> Result<()> {
    let until = Instant::now() + LEAVE;
    while !b.is_empty() {
        // SAFETY: the length is the slice's.
        let n = unsafe { libc::send(s, b.as_ptr().cast(), b.len(), NO_SIGNAL) };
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
