// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::cell::RefCell;
use std::collections::HashMap;

use vpn_core::journal::{Change, Journal, SystemOps};

#[derive(Default)]
struct FakeOps {
    state: RefCell<HashMap<(u64, bool), bool>>,
    broken: RefCell<Option<(u64, bool)>>,
}

impl SystemOps for FakeOps {
    fn weak_host_send(&self, luid: u64, ipv6: bool) -> anyhow::Result<bool> {
        Ok(*self.state.borrow().get(&(luid, ipv6)).unwrap_or(&false))
    }
    fn set_weak_host_send(&self, luid: u64, ipv6: bool, enabled: bool) -> anyhow::Result<()> {
        if *self.broken.borrow() == Some((luid, ipv6)) {
            anyhow::bail!("access denied");
        }
        self.state.borrow_mut().insert((luid, ipv6), enabled);
        Ok(())
    }
}

fn temp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("vpn-journal-{name}-{}.json", std::process::id()))
}

#[test]
fn register_4_settings_come_back_after_a_crash() {
    let path = temp("crash");
    let ops = FakeOps::default();
    ops.state.borrow_mut().insert((7, false), true);
    ops.state.borrow_mut().insert((7, true), true);

    let j = Journal::new(&path);
    j.remember_weak_host_send(&ops, 7, false).unwrap();
    j.remember_weak_host_send(&ops, 7, true).unwrap();
    // Xray turns weak host send off, then the engine is killed before Xray can put it back.
    ops.set_weak_host_send(7, false, false).unwrap();
    ops.set_weak_host_send(7, true, false).unwrap();
    // A second remember after the change must not record our value as the original.
    j.remember_weak_host_send(&ops, 7, false).unwrap();

    let after_restart = Journal::new(&path);
    assert_eq!(after_restart.pending().len(), 2);
    let restored = after_restart.restore(&ops).unwrap();
    assert_eq!(restored, vec![Change::WeakHostSend { luid: 7, ipv6: true, was_enabled: true }, Change::WeakHostSend { luid: 7, ipv6: false, was_enabled: true }], "newest first");
    assert!(ops.weak_host_send(7, false).unwrap() && ops.weak_host_send(7, true).unwrap());
    assert!(!path.exists(), "a fully restored journal is removed");
    assert!(after_restart.restore(&ops).unwrap().is_empty(), "restoring twice is a no-op");
}

#[test]
fn register_4_a_failed_restore_is_kept_for_the_next_start() {
    let path = temp("retry");
    let ops = FakeOps::default();
    let j = Journal::new(&path);
    j.remember_weak_host_send(&ops, 1, false).unwrap();
    j.remember_weak_host_send(&ops, 2, false).unwrap();
    *ops.broken.borrow_mut() = Some((2, false));
    assert_eq!(j.restore(&ops).unwrap().len(), 1);
    assert_eq!(j.pending(), vec![Change::WeakHostSend { luid: 2, ipv6: false, was_enabled: false }]);
    *ops.broken.borrow_mut() = None;
    assert_eq!(j.restore(&ops).unwrap().len(), 1);
    assert!(j.pending().is_empty());
    let _ = std::fs::remove_file(path);
}

#[cfg(windows)]
#[test]
fn reading_weak_host_send_works_without_admin() {
    let adapters = vpn_core::netenv::adapters().unwrap();
    let up = adapters.iter().find(|a| a.up && (a.if_type == 71 || a.if_type == 6)).expect("an active physical adapter");
    use vpn_core::journal::SystemOps;
    vpn_core::journal::WindowsOps.weak_host_send(up.luid, false).unwrap();
}
