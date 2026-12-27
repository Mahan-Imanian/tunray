// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What macOS says about running processes.

use std::path::{Path, PathBuf};

fn pids() -> Vec<i32> {
    let mut list = vec![0i32; 8192];
    // SAFETY: the call writes no more than the size it is given, and returns how many it wrote.
    let n = unsafe { libc::proc_listallpids(list.as_mut_ptr().cast(), std::mem::size_of_val(&list[..]) as i32) };
    list.truncate(n.max(0) as usize);
    list
}

fn program(pid: i32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the call writes no more than the size it is given, and returns the path's length.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(&buf[..n as usize])))
}

fn parent(pid: i32) -> Option<u32> {
    // SAFETY: a plain struct, which the call fills whole or not at all.
    unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of_val(&info) as i32;
        (libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) == size).then_some(info.pbi_ppid)
    }
}

/// Ends programs from `dir` that outlived the process that started them. macOS can't tie a child to its parent, so an
/// Xray keeps running, and keeps its routes, after an engine or service that was killed.
pub fn end_orphans(dir: &Path) -> usize {
    let Ok(dir) = dir.canonicalize() else { return 0 };
    let orphans = pids().into_iter().filter(|p| parent(*p) == Some(1) && program(*p).is_some_and(|f| f.starts_with(&dir)));
    // SAFETY: a plain call. Another user's process only makes it fail.
    orphans.filter(|p| unsafe { libc::kill(*p, libc::SIGKILL) } == 0).count()
}

/// The processes listening on a TCP port. 0 stands for one that belongs to another user, which macOS doesn't name.
pub fn listening_pids(port: u16) -> Vec<u32> {
    let found: Vec<u32> = pids().into_iter().filter(|p| listens(*p, port)).map(|p| p as u32).collect();
    if found.is_empty() { vec![0] } else { found }
}

fn listens(pid: i32, port: u16) -> bool {
    const SOCKET: u32 = 2; // PROX_FDTYPE_SOCKET
    const SOCKET_INFO: i32 = 3; // PROC_PIDFDSOCKETINFO
    // Offsets in socket_fdinfo, from <sys/proc_info.h>.
    const KIND: usize = 256;
    const LOCAL_PORT: usize = 268;
    const STATE: usize = 344;
    const TCP: i32 = 2; // SOCKINFO_TCP
    const LISTEN: i32 = 1; // TSI_S_LISTEN
    let entry = std::mem::size_of::<libc::proc_fdinfo>();
    // SAFETY: each call writes no more than the size it is given, and returns how much it wrote.
    unsafe {
        let need = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        if need <= 0 {
            return false;
        }
        let mut fds: Vec<libc::proc_fdinfo> = Vec::with_capacity(need as usize / entry + 32);
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), (fds.capacity() * entry) as i32);
        fds.set_len(got.max(0) as usize / entry);
        fds.iter().filter(|f| f.proc_fdtype == SOCKET).any(|f| {
            let mut info = [0u64; 128];
            let n = libc::proc_pidfdinfo(pid, f.proc_fd, SOCKET_INFO, info.as_mut_ptr().cast(), std::mem::size_of_val(&info) as i32);
            let at = |offset: usize| info.as_ptr().cast::<u8>().add(offset).cast::<i32>().read();
            n as usize > STATE && at(KIND) == TCP && at(STATE) == LISTEN && u16::from_be(at(LOCAL_PORT) as u16) == port
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_programs_without_a_parent_are_ended() {
        let dir = std::env::temp_dir().join(format!("tunray-orphans-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sleep = dir.join("sleep");
        std::fs::copy("/bin/sleep", &sleep).unwrap();
        let mut ours = std::process::Command::new(&sleep).arg("60").spawn().unwrap();
        // The shell ends at once and leaves its sleep to launchd.
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(format!("'{}' 60 >/dev/null 2>&1 & echo $!", sleep.display())).output().unwrap();
        let orphan: i32 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert_eq!(end_orphans(&dir), 1);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(program(orphan).is_none());
        assert!(ours.try_wait().unwrap().is_none());
        ours.kill().unwrap();
        let _ = ours.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
