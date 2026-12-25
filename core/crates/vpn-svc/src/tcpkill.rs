// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Linux's table of TCP connections, and ending one through the kernel's socket-diagnostics interface (as `ss -K`).

use std::net::Ipv4Addr;

use super::Row;

/// Linux's state numbers as Windows', which `netreset` works with.
fn state(hex: &str) -> u32 {
    match hex {
        "01" => 5,
        "02" => 3,
        "03" => 4,
        "04" => 6,
        "05" => 7,
        "06" => 11,
        "08" => 8,
        "09" => 10,
        "0A" => super::LISTEN,
        "0B" => 9,
        _ => 1,
    }
}

/// An address and port as `/proc/net/tcp` writes them. An IPv4 one from the IPv6 table comes back as IPv4.
fn endpoint(text: &str) -> Option<(Ipv4Addr, u16)> {
    let (ip, port) = text.split_once(':')?;
    let v4 = match ip.len() {
        8 => ip,
        32 if ip.starts_with("0000000000000000FFFF0000") => &ip[24..],
        32 if ip.bytes().all(|b| b == b'0') => "00000000",
        _ => return None,
    };
    Some((Ipv4Addr::from(u32::from_str_radix(v4, 16).ok()?.to_ne_bytes()), u16::from_str_radix(port, 16).ok()?))
}

/// The table's rows with the inode of each one's socket.
fn parse(table: &str) -> Vec<(Row, String)> {
    table
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let ((local, local_port), (remote, remote_port)) = (endpoint(f.get(1)?)?, endpoint(f.get(2)?)?);
            Some((Row { state: state(f.get(3)?), local, local_port, remote, remote_port, pid: 0 }, f.get(9)?.to_string()))
        })
        .collect()
}

pub fn table() -> std::io::Result<Vec<Row>> {
    let mut rows = parse(&std::fs::read_to_string("/proc/net/tcp")?);
    rows.extend(parse(&std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default()));
    let mut owners = std::collections::HashMap::new();
    for p in std::fs::read_dir("/proc")?.flatten() {
        let Ok(pid) = p.file_name().to_string_lossy().parse::<u32>() else { continue };
        for link in std::fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten().filter_map(|f| std::fs::read_link(f.path()).ok()) {
            if let Some(inode) = link.to_str().and_then(|l| l.strip_prefix("socket:[")?.strip_suffix(']')) {
                owners.insert(inode.to_string(), pid);
            }
        }
    }
    Ok(rows.into_iter().map(|(r, inode)| Row { pid: owners.get(&inode).copied().unwrap_or(0), ..r }).collect())
}

pub fn image_path(pid: u32) -> Option<String> {
    Some(std::fs::read_link(format!("/proc/{pid}/exe")).ok()?.to_string_lossy().into_owned())
}

const SOCK_DESTROY: u16 = 21;
const NETLINK_SOCK_DIAG: i32 = 4;

/// The request that ends one connection: a netlink header and the kernel's `inet_diag_req_v2`.
fn request(r: &Row) -> Vec<u8> {
    let mut m = Vec::with_capacity(72);
    m.extend(72u32.to_ne_bytes());
    m.extend(SOCK_DESTROY.to_ne_bytes());
    m.extend(((libc::NLM_F_REQUEST | libc::NLM_F_ACK) as u16).to_ne_bytes());
    m.extend([0; 8]);
    m.extend([libc::AF_INET as u8, libc::IPPROTO_TCP as u8, 0, 0]);
    m.extend(u32::MAX.to_ne_bytes());
    m.extend(r.local_port.to_be_bytes());
    m.extend(r.remote_port.to_be_bytes());
    for ip in [r.local, r.remote] {
        m.extend(ip.octets());
        m.extend([0; 12]);
    }
    // Any interface, and no cookie: the addresses and ports name the connection.
    m.extend(0u32.to_ne_bytes());
    m.extend([0xff; 8]);
    m
}

/// 0, or the system's error number.
pub fn delete(r: &Row) -> u32 {
    let msg = request(r);
    let errno = || std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32;
    // SAFETY: a netlink socket used for one request and its answer, then closed. The buffers outlive the calls.
    unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, NETLINK_SOCK_DIAG);
        if fd < 0 {
            return errno();
        }
        let mut answer = [0u8; 256];
        let ok = libc::send(fd, msg.as_ptr().cast(), msg.len(), 0) == msg.len() as isize && libc::recv(fd, answer.as_mut_ptr().cast(), answer.len(), 0) >= 20;
        let rc = if ok { i32::from_ne_bytes([answer[16], answer[17], answer[18], answer[19]]).unsigned_abs() } else { errno() };
        libc::close(fd);
        rc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "sl\n 0: 0100007F:2A30 0100007F:C350 01 0:0 0:0 0 1000 0 4242 1\n";

    #[test]
    fn rows_are_read_from_both_tables() {
        let (r, inode) = parse(LINE).remove(0);
        assert_eq!((r.state, r.local, r.local_port, r.remote_port, inode.as_str()), (5, Ipv4Addr::LOCALHOST, 10800, 50000, "4242"));
        let mapped = LINE.replace("0100007F", "0000000000000000FFFF00000100007F");
        assert_eq!(parse(&mapped)[0].0.local, Ipv4Addr::LOCALHOST);
        assert!(parse(&LINE.replace("0100007F", "B80D0120000000000000000001000000")).is_empty());
    }

    #[test]
    fn the_request_has_the_size_the_kernel_expects() {
        assert_eq!(request(&parse(LINE)[0].0).len(), 72);
    }

    #[test]
    fn an_open_connection_is_found_with_its_process() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let _c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        assert!(table().unwrap().iter().any(|r| r.state == 5 && r.remote_port == port && r.pid == std::process::id()));
    }
}
