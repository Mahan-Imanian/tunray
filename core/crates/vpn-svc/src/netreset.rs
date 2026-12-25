// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Resets open TCP connections after a rule change, so apps reconnect and Xray routes them by the new rules.
//!
//! Windows can delete only IPv4 TCP entries (SetTcpEntry with MIB_TCP_STATE_DELETE_TCB, which needs administrator
//! rights). IPv6 connections and UDP, QUIC included, can't be reset from outside the app that owns them, so they keep
//! their old route until they close.

use std::net::Ipv4Addr;

use serde::Serialize;

/// One IPv4 TCP table entry, ports in host order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub state: u32,
    pub local: Ipv4Addr,
    pub local_port: u16,
    pub remote: Ipv4Addr,
    pub remote_port: u16,
    pub pid: u32,
}

const LISTEN: u32 = 2;

/// From SYN sent to close wait: a connection that carries data or is about to.
fn live(state: u32) -> bool {
    (3..=8).contains(&state)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Summary {
    pub reset: usize,
    pub kept: usize,
    pub failed: usize,
}

/// Both ends of every loopback connection to one of `ports`, except those whose app-side port is in `keep`. A port
/// counts only while something listens on it, so no other loopback traffic is touched.
pub fn pick_loopback(rows: &[Row], ports: &[u16], keep: &[u16]) -> (Vec<usize>, usize) {
    let listening: Vec<u16> = ports.iter().copied().filter(|p| rows.iter().any(|r| r.state == LISTEN && r.local_port == *p && (r.local.is_loopback() || r.local.is_unspecified()))).collect();
    let mut picked = Vec::new();
    let mut kept = 0;
    for (i, r) in rows.iter().enumerate() {
        if !live(r.state) || !r.local.is_loopback() || !r.remote.is_loopback() {
            continue;
        }
        let app_port = if listening.contains(&r.local_port) {
            r.remote_port
        } else if listening.contains(&r.remote_port) {
            r.local_port
        } else {
            continue;
        };
        if keep.contains(&app_port) {
            kept += 1;
        } else {
            picked.push(i);
        }
    }
    (picked, kept)
}

/// Connections whose local end is the VPN adapter's address and whose route `changed` says moved.
pub fn pick_adapter(rows: &[Row], adapter: Ipv4Addr, mut changed: impl FnMut(&Row) -> bool) -> (Vec<usize>, usize) {
    let mut picked = Vec::new();
    let mut kept = 0;
    for (i, r) in rows.iter().enumerate() {
        if !live(r.state) || r.local != adapter {
            continue;
        }
        if changed(r) {
            picked.push(i);
        } else {
            kept += 1;
        }
    }
    (picked, kept)
}

/// Connections of one process to any of `servers` on `port`. Never loopback ones.
pub fn pick_server(rows: &[Row], pid: u32, servers: &[std::net::IpAddr], port: u16) -> Vec<usize> {
    let ours = |r: &Row| live(r.state) && r.pid == pid && r.remote_port == port && !r.remote.is_loopback() && servers.contains(&r.remote.into());
    rows.iter().enumerate().filter(|(_, r)| ours(r)).map(|(i, _)| i).collect()
}

#[cfg(windows)]
mod system {
    use std::net::Ipv4Addr;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER};
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP_STATE_DELETE_TCB, MIB_TCPROW_LH, MIB_TCPROW_LH_0, MIB_TCPROW_OWNER_PID, SetTcpEntry, TCP_TABLE_OWNER_PID_ALL};
    use windows_sys::Win32::Networking::WinSock::AF_INET;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};

    use super::Row;

    pub fn table() -> std::io::Result<Vec<Row>> {
        let mut size: u32 = 64 * 1024;
        for _ in 0..5 {
            let mut buf = vec![0u32; (size as usize).div_ceil(4)];
            // SAFETY: `buf` is u32-aligned and `size` bytes long, and the call writes no more than `size` bytes.
            let rc = unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, AF_INET as u32, TCP_TABLE_OWNER_PID_ALL, 0) };
            if rc == ERROR_INSUFFICIENT_BUFFER {
                size += 16 * 1024;
                continue;
            }
            if rc != 0 {
                return Err(std::io::Error::from_raw_os_error(rc as i32));
            }
            let count = buf[0] as usize;
            let row_words = std::mem::size_of::<MIB_TCPROW_OWNER_PID>() / 4;
            if 1 + count * row_words > buf.len() {
                return Err(std::io::Error::other("the TCP table came back shorter than its count"));
            }
            let rows = (0..count)
                .map(|i| {
                    let w = &buf[1 + i * row_words..1 + (i + 1) * row_words];
                    Row {
                        state: w[0],
                        local: Ipv4Addr::from(u32::from_be(w[1])),
                        local_port: u16::from_be(w[2] as u16),
                        remote: Ipv4Addr::from(u32::from_be(w[3])),
                        remote_port: u16::from_be(w[4] as u16),
                        pid: w[5],
                    }
                })
                .collect();
            return Ok(rows);
        }
        Err(std::io::Error::other("the TCP table kept growing"))
    }

    /// 0 on success, otherwise the Windows error.
    pub fn delete(r: &Row) -> u32 {
        let row = MIB_TCPROW_LH {
            Anonymous: MIB_TCPROW_LH_0 { State: MIB_TCP_STATE_DELETE_TCB },
            dwLocalAddr: u32::from(r.local).to_be(),
            dwLocalPort: u32::from(r.local_port.to_be()),
            dwRemoteAddr: u32::from(r.remote).to_be(),
            dwRemotePort: u32::from(r.remote_port.to_be()),
        };
        // SAFETY: `row` is a fully initialised MIB_TCPROW_LH that lives for the whole call.
        unsafe { SetTcpEntry(&row) }
    }

    /// Full image path of a process, or None when it has exited or is protected.
    pub fn image_path(pid: u32) -> Option<String> {
        if pid <= 4 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is checked before use and closed once. `len` holds the buffer size in characters on input
        // and the written length on success, so the slice stays inside `buf`.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
            CloseHandle(h);
            (ok && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }
}

#[cfg(target_os = "linux")]
#[path = "tcpkill.rs"]
mod system;

/// macOS has no way to end another program's connection.
#[cfg(target_os = "macos")]
mod system {
    use super::Row;

    pub fn table() -> std::io::Result<Vec<Row>> {
        Ok(Vec::new())
    }

    pub fn delete(_: &Row) -> u32 {
        1
    }

    pub fn image_path(_: u32) -> Option<String> {
        None
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn delete_all(rows: &[Row], picked: &[usize], kept: usize) -> Summary {
    let mut s = Summary { kept, ..Default::default() };
    let mut first_error = None;
    for &i in picked {
        match system::delete(&rows[i]) {
            0 => s.reset += 1,
            e => {
                s.failed += 1;
                first_error.get_or_insert(e);
            }
        }
    }
    if let Some(e) = first_error {
        tracing::warn!("{} connection(s) couldn't be reset, the first with error {e}", s.failed);
    }
    s
}

/// For App ports and Whole PC: connections apps made to the engine's local ports.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub fn reset_loopback(ports: &[u16], keep: &[u16]) -> std::io::Result<Summary> {
    let rows = system::table()?;
    let (picked, kept) = pick_loopback(&rows, ports, keep);
    Ok(delete_all(&rows, &picked, kept))
}

/// Connections one process has open to a server, read now and reset later: the ones made in between stay.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub struct ToServer {
    rows: Vec<Row>,
    picked: Vec<usize>,
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
impl ToServer {
    pub fn read(pid: u32, servers: &[std::net::IpAddr], port: u16) -> std::io::Result<Self> {
        let rows = system::table()?;
        let picked = pick_server(&rows, pid, servers, port);
        Ok(Self { rows, picked })
    }

    pub fn reset(self) -> Summary {
        delete_all(&self.rows, &self.picked, 0)
    }
}

/// For VPN mode: connections through TunRay's adapter whose route differs between `old` and `new`. Xray never sees
/// the site name here, so a change to a site rule resets every connection that the rules before it don't settle.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub fn reset_adapter(old: &[serde_json::Value], new: &[serde_json::Value]) -> std::io::Result<Summary> {
    use vpn_core::xray::reroute::{Fact, Flow, route_changed};
    let adapter = vpn_core::netenv::adapters()
        .map_err(std::io::Error::other)?
        .into_iter()
        .find(|a| a.name == vpn_core::netenv::OWN_ADAPTER && a.up)
        .and_then(|a| a.ipv4.iter().map(|(ip, _)| *ip).find(|ip| !ip.is_link_local()))
        .ok_or_else(|| std::io::Error::other("the VPN adapter has no IPv4 address"))?;
    let rows = system::table()?;
    let mut paths: std::collections::HashMap<u32, Option<String>> = Default::default();
    let (picked, kept) = pick_adapter(&rows, adapter, |r| {
        let path = paths.entry(r.pid).or_insert_with(|| system::image_path(r.pid));
        let flow = Flow { inbound: Some("in-tun"), domain: Fact::Unknown, ip: Fact::Is(r.remote.into()), port: Some(r.remote_port), process: path.as_deref().map(Fact::Is).unwrap_or(Fact::Unknown) };
        route_changed(old, new, &flow)
    });
    Ok(delete_all(&rows, &picked, kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(state: u32, l: [u8; 4], lp: u16, r: [u8; 4], rp: u16) -> Row {
        Row { state, local: l.into(), local_port: lp, remote: r.into(), remote_port: rp, pid: 100 }
    }

    const LO: [u8; 4] = [127, 0, 0, 1];
    const ANY: [u8; 4] = [0, 0, 0, 0];

    #[test]
    fn only_that_process_and_that_server_are_picked() {
        let mut rows = vec![
            row(5, [192, 168, 1, 5], 50001, [203, 0, 113, 9], 443),
            row(5, [192, 168, 1, 5], 50002, [203, 0, 113, 9], 8443),
            row(5, [192, 168, 1, 5], 50003, [203, 0, 113, 10], 443),
            row(11, [192, 168, 1, 5], 50004, [203, 0, 113, 9], 443),
            row(5, [192, 168, 1, 5], 50005, [203, 0, 113, 9], 443),
            row(5, LO, 50006, LO, 443),
        ];
        rows[4].pid = 200;
        let servers = ["203.0.113.9".parse().unwrap(), "127.0.0.1".parse().unwrap()];
        assert_eq!(pick_server(&rows, 100, &servers, 443), vec![0]);
        assert_eq!(pick_server(&rows, 100, &[], 443), Vec::<usize>::new());
    }

    #[test]
    fn loopback_picks_both_ends_and_keeps_the_unchanged() {
        let rows = vec![
            row(LISTEN, LO, 10880, ANY, 0),
            row(5, LO, 10880, LO, 50001),
            row(5, LO, 50001, LO, 10880),
            row(5, LO, 10880, LO, 50002),
            row(5, LO, 50002, LO, 10880),
            // Time wait: already closed.
            row(11, LO, 10880, LO, 50003),
            // Some other app's loopback traffic.
            row(5, LO, 6000, LO, 50004),
            // Not loopback.
            row(5, [192, 168, 1, 5], 10880, [192, 168, 1, 9], 50005),
        ];
        let (picked, kept) = pick_loopback(&rows, &[10880], &[50002]);
        assert_eq!(picked, vec![1, 2]);
        assert_eq!(kept, 2);
    }

    #[test]
    fn a_port_nothing_listens_on_is_left_alone() {
        let rows = vec![row(5, LO, 10881, LO, 50001), row(5, LO, 50001, LO, 10881)];
        assert!(pick_loopback(&rows, &[10881], &[]).0.is_empty());
        let mut with_listener = rows.clone();
        with_listener.push(row(LISTEN, LO, 10881, ANY, 0));
        assert_eq!(pick_loopback(&with_listener, &[10881], &[]).0, vec![0, 1]);
    }

    #[test]
    fn adapter_picks_only_its_own_changed_connections() {
        let tun = [172, 19, 0, 2];
        let rows = vec![row(5, tun, 50001, [1, 2, 3, 4], 443), row(5, tun, 50002, [5, 6, 7, 8], 443), row(5, [192, 168, 1, 5], 50003, [1, 2, 3, 4], 443), row(LISTEN, tun, 139, ANY, 0)];
        let (picked, kept) = pick_adapter(&rows, tun.into(), |r| r.remote == Ipv4Addr::new(1, 2, 3, 4));
        assert_eq!(picked, vec![0]);
        assert_eq!(kept, 1);
    }
}
