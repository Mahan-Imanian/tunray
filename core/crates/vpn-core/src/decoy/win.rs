// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Sending a decoy on Windows without a driver or administrator rights. With a send buffer of 0, Windows sends from
//! the program's own memory and keeps reading it there until the server has confirmed the bytes. So the decoy leaves
//! first with a TTL that ends before the server, then the real bytes take its place, and Windows sends those again by
//! itself.

use std::io::{Error, Result};
use std::os::windows::io::{AsRawSocket, RawSocket};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Networking::WinSock::*;
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

/// How long the decoy may take to leave.
const LEAVE: Duration = Duration::from_secs(1);
const SEND_BUFFER: i32 = 1 << 20;

pub fn raw(s: &impl AsRawSocket) -> RawSocket {
    s.as_raw_socket()
}

fn last() -> Error {
    // SAFETY: no arguments.
    Error::from_raw_os_error(unsafe { WSAGetLastError() })
}

fn set(s: RawSocket, level: i32, name: i32, v: i32) -> Result<()> {
    // SAFETY: a 4 byte option read from a live integer.
    let r = unsafe { setsockopt(s as SOCKET, level, name, (&raw const v).cast(), 4) };
    if r == 0 { Ok(()) } else { Err(last()) }
}

fn get(s: RawSocket, level: i32, name: i32) -> Result<i32> {
    let (mut v, mut n) = (0i32, 4i32);
    // SAFETY: a 4 byte option written to a live integer.
    let r = unsafe { getsockopt(s as SOCKET, level, name, (&raw mut v).cast(), &mut n) };
    if r == 0 { Ok(v) } else { Err(last()) }
}

pub fn set_ttl(s: RawSocket, ttl: u8, v6: bool) -> Result<()> {
    if v6 { set(s, IPPROTO_IPV6, IPV6_UNICAST_HOPS, ttl as i32) } else { set(s, IPPROTO_IP, IP_TTL, ttl as i32) }
}

fn ttl(s: RawSocket, v6: bool) -> Result<u8> {
    let v = if v6 { get(s, IPPROTO_IPV6, IPV6_UNICAST_HOPS) } else { get(s, IPPROTO_IP, IP_TTL) }?;
    Ok(v.clamp(1, 255) as u8)
}

/// Keeps a socket on one adapter. IPv4 takes the index in network order.
pub fn bind_adapter(s: RawSocket, index: u32, v6: bool) -> Result<()> {
    if v6 { set(s, IPPROTO_IPV6, IPV6_UNICAST_IF, index as i32) } else { set(s, IPPROTO_IP, IP_UNICAST_IF, index.to_be() as i32) }
}

/// The index of an adapter by the name Windows shows for it.
pub fn adapter_index(name: &str) -> Option<u32> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{ConvertInterfaceAliasToLuid, ConvertInterfaceLuidToIndex};
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: plain integers.
    let mut luid = unsafe { std::mem::zeroed() };
    let mut index = 0;
    // SAFETY: a zero-terminated name, and live places for the answers.
    let ok = unsafe { ConvertInterfaceAliasToLuid(wide.as_ptr(), &mut luid) == 0 && ConvertInterfaceLuidToIndex(&luid, &mut index) == 0 };
    ok.then_some(index)
}

/// Finds a dead connection in about a minute, as Xray's own sockets do.
pub fn keep_alive(s: RawSocket) {
    let _ = set(s, SOL_SOCKET, SO_KEEPALIVE, 1);
    let _ = set(s, IPPROTO_TCP, TCP_KEEPIDLE, 45);
    let _ = set(s, IPPROTO_TCP, TCP_KEEPINTVL, 15);
}

/// Windows' own numbers of a connection. Windows 10 1703 and later.
pub struct Info {
    pub rtt: Duration,
    pub mss: usize,
    sent: u64,
}

pub fn info(s: RawSocket) -> Option<Info> {
    let version = 0u32;
    // SAFETY: plain integers.
    let mut out: TCP_INFO_v0 = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    // SAFETY: the buffers outlive the call and their sizes are right.
    let r = unsafe { WSAIoctl(s as SOCKET, SIO_TCP_INFO, (&raw const version).cast(), 4, (&raw mut out).cast(), size_of::<TCP_INFO_v0>() as u32, &mut n, std::ptr::null_mut(), None) };
    (r == 0).then(|| Info { rtt: Duration::from_micros(out.RttUs as u64), mss: out.Mss as usize, sent: out.BytesOut })
}

/// Memory Windows still sends from. It's freed when Windows is done with it, which closing the socket brings about too.
struct Lent {
    data: Vec<u8>,
    ov: OVERLAPPED,
    event: HANDLE,
}

// SAFETY: the handle and the buffers belong to this value alone.
unsafe impl Send for Lent {}

impl Lent {
    /// Boxed, since Windows holds its address.
    #[allow(clippy::boxed_local)]
    fn wait_and_free(self: Box<Self>) {
        // SAFETY: a live event handle.
        while unsafe { WaitForSingleObject(self.event, u32::MAX) } != WAIT_OBJECT_0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        // SAFETY: closed once, here.
        unsafe { CloseHandle(self.event) };
    }
}

fn send_all(s: RawSocket, mut b: &[u8]) -> Result<()> {
    let until = Instant::now() + LEAVE;
    while !b.is_empty() {
        // SAFETY: the length is the slice's.
        let n = unsafe { send(s as SOCKET, b.as_ptr(), b.len() as i32, 0) };
        if n > 0 {
            b = &b[n as usize..];
            continue;
        }
        let e = last();
        if e.raw_os_error() != Some(WSAEWOULDBLOCK) || Instant::now() > until {
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// Sends `decoy` with `low` as its TTL, puts `real` in its place, then sends `tail`. The caller keeps the socket open
/// meanwhile. `settle` covers queues below TCP, such as Wi-Fi's.
pub fn send_decoy(s: RawSocket, real: &[u8], decoy: Vec<u8>, tail: &[u8], low: u8, v6: bool, settle: Duration) -> Result<()> {
    assert_eq!(real.len(), decoy.len());
    let before = info(s).ok_or_else(|| Error::other("this Windows doesn't report on connections"))?;
    let normal = ttl(s, v6)?;
    set(s, IPPROTO_TCP, TCP_NODELAY, 1)?;
    set(s, SOL_SOCKET, SO_SNDBUF, 0)?;
    // SAFETY: a new manual reset event without a name.
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if event.is_null() {
        return Err(Error::last_os_error());
    }
    // SAFETY: plain integers and handles.
    let mut lent = Box::new(Lent { data: decoy, ov: unsafe { std::mem::zeroed() }, event });
    // The low bit keeps the completion away from tokio's port.
    lent.ov.hEvent = (event as usize | 1) as HANDLE;
    let n = lent.data.len();
    set_ttl(s, low, v6)?;
    let buf = WSABUF { len: n as u32, buf: lent.data.as_mut_ptr() };
    // SAFETY: the memory and the OVERLAPPED stay in the box until the event says Windows is done.
    let r = unsafe { WSASend(s as SOCKET, &buf, 1, std::ptr::null_mut(), 0, &mut lent.ov, None) };
    let failed = (r != 0).then(last).filter(|e| e.raw_os_error() != Some(WSA_IO_PENDING));
    if let Some(e) = failed {
        let _ = set_ttl(s, normal, v6);
        // SAFETY: nothing was queued, so nothing else uses the event.
        unsafe { CloseHandle(event) };
        return Err(e);
    }
    let until = Instant::now() + LEAVE;
    let left = loop {
        match info(s) {
            Some(i) if i.sent - before.sent >= n as u64 => break true,
            Some(_) if Instant::now() < until => std::thread::sleep(Duration::from_micros(500)),
            _ => break false,
        }
    };
    if left {
        std::thread::sleep(settle);
        for (i, b) in real.iter().enumerate() {
            // SAFETY: within the buffer. Volatile, since the reader is the kernel.
            unsafe { lent.data.as_mut_ptr().add(i).write_volatile(*b) };
        }
    }
    std::thread::spawn(move || lent.wait_and_free());
    if !left {
        // The caller drops the socket, so the real bytes never leave with the low TTL.
        return Err(Error::other("the decoy didn't leave"));
    }
    set_ttl(s, normal, v6)?;
    set(s, SOL_SOCKET, SO_SNDBUF, SEND_BUFFER)?;
    // Three packets after the gap make the server ask for the missing part at once, without waiting for a timer.
    let third = tail.len().div_ceil(3).max(1);
    tail.chunks(third).try_for_each(|c| send_all(s, c))
}
