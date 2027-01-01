// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The user starts another VPN while VPN mode is on: TunRay disconnects instead of fighting it. With the kill switch
//! on, it only says so, because disconnecting would lift the block.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vpn_core::full_vpn::FullVpn;
use vpn_ipc::ConnPhase;

use super::Daemon;

/// How long a VPN has to want all traffic before it counts. Adapters come and go when a network changes.
const HOLDS: Duration = Duration::from_secs(4);
/// A VPN that was on shortly before VPN mode was, or that comes back this soon, isn't a new one.
const RECENT: Duration = Duration::from_secs(60);

/// The VPNs that connected after VPN mode did.
#[derive(Default)]
pub(super) struct Newcomers {
    /// Since when VPN mode is on.
    on: Option<Instant>,
    /// VPNs TunRay started beside or turned off, by adapter, and when each was last seen before that.
    known: BTreeMap<String, Instant>,
    settled: bool,
    /// Since when each new one wants all traffic.
    since: BTreeMap<String, Instant>,
    told: BTreeSet<String>,
    kill_switch: bool,
    /// Those the kill switch kept TunRay from giving way to.
    warned: BTreeSet<String>,
}

impl Newcomers {
    /// Takes a look at the VPNs that want all traffic, and gives the one to act on, once. None for `full` means they
    /// couldn't be read.
    pub(super) fn look<'a>(&mut self, now: Instant, on: bool, full: Option<&'a [FullVpn]>) -> Option<&'a FullVpn> {
        if !on {
            self.on = None;
            self.settled = false;
            self.since.clear();
            self.told.clear();
            self.warned.clear();
        }
        let Some(full) = full else {
            self.since.clear();
            return None;
        };
        let here = |name: &String| full.iter().any(|v| v.adapter == *name);
        let Some(began) = self.on else {
            self.known.extend(full.iter().map(|v| (v.adapter.clone(), now)));
            self.known.retain(|_, seen| now.saturating_duration_since(*seen) < RECENT);
            self.on = on.then_some(now);
            return None;
        };
        // One TunRay turned off and that stayed off is new when it connects again.
        if !self.settled && now.saturating_duration_since(began) >= RECENT {
            self.settled = true;
            self.known.retain(|name, _| here(name));
        }
        self.since.retain(|name, _| here(name));
        self.told.retain(here);
        self.warned.retain(here);
        // It held long enough before the warning, so turning the kill switch off is all it waited for.
        if !self.kill_switch
            && let Some(v) = full.iter().find(|v| self.warned.contains(&v.adapter))
        {
            self.warned.clear();
            return Some(v);
        }
        let new = full.iter().filter(|v| !self.known.contains_key(&v.adapter) && !self.told.contains(&v.adapter));
        let ready = new.fold(None, |ready, v| {
            let since = *self.since.entry(v.adapter.clone()).or_insert(now);
            ready.or((now.saturating_duration_since(since) >= HOLDS).then_some(v))
        })?;
        self.since.remove(&ready.adapter);
        self.told.insert(ready.adapter.clone());
        if self.kill_switch {
            self.warned.insert(ready.adapter.clone());
        }
        Some(ready)
    }

    /// A new one is there, but not for long enough yet.
    pub(super) fn waiting(&self) -> bool {
        !self.since.is_empty()
    }
}

impl Daemon {
    /// Notes whether a VPN that wants all traffic holds VPN mode up under the kill switch. True once that is over.
    pub(super) async fn note_held_up(&self, full: Option<&[FullVpn]>) -> bool {
        let Some(full) = full else { return false };
        let held = {
            let inner = self.inner.lock().await;
            // Android runs one VPN at a time.
            !cfg!(target_os = "android") && !full.is_empty() && inner.vpn.is_some() && inner.settings.kill_switch
        };
        self.held_up.swap(held, std::sync::atomic::Ordering::SeqCst) && !held
    }

    /// Gives way to a VPN that connected after VPN mode did.
    pub(super) async fn watch_newcomers(self: &Arc<Self>, newcomers: &mut Newcomers, full: Option<&[FullVpn]>) {
        let (on, kill_switch) = {
            let inner = self.inner.lock().await;
            // While TunRay moves to another server or starts VPN mode again, it's off for a moment.
            let between = newcomers.on.is_some() && inner.settings.vpn_mode && (inner.phase == ConnPhase::Connecting || self.vpn_retry().is_some());
            (inner.vpn.is_some() || between, inner.settings.kill_switch)
        };
        newcomers.kill_switch = kill_switch;
        let Some(vpn) = newcomers.look(Instant::now(), on, full) else { return };
        let label = vpn.label.as_deref();
        let name = label.unwrap_or("Another VPN");
        if kill_switch {
            let detail = "The kill switch blocks it while TunRay is connected. To use it, disconnect TunRay.";
            self.other_vpn_notice("warning", "other_vpn_blocked", format!("{name} is trying to connect"), detail, label);
            return;
        }
        if let Err(e) = self.disconnect().await {
            tracing::warn!("couldn't disconnect for another VPN: {e:#}");
            return;
        }
        let detail = "Only one VPN can carry all traffic. To use TunRay again, turn the other one off and connect.";
        self.other_vpn_notice("warning", "gave_way", format!("{name} took over, so TunRay disconnected"), detail, label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Clock(Newcomers, Instant);

    impl Clock {
        /// Looks once a second for this long, and gives the adapters it would act on.
        fn run(&mut self, secs: u64, on: bool, full: Option<&[&str]>) -> Vec<String> {
            let full: Option<Vec<FullVpn>> = full.map(|l| l.iter().map(|a| FullVpn { adapter: a.to_string(), label: None }).collect());
            let mut acted = Vec::new();
            for _ in 0..secs {
                self.1 += Duration::from_secs(1);
                acted.extend(self.0.look(self.1, on, full.as_deref()).map(|v| v.adapter.clone()));
            }
            acted
        }
    }

    fn clock() -> Clock {
        Clock(Newcomers::default(), Instant::now())
    }

    #[test]
    fn a_vpn_that_connects_after_tunray_counts_once_it_stays() {
        let mut c = clock();
        assert!(c.run(5, false, Some(&[])).is_empty());
        assert!(c.run(5, true, Some(&[])).is_empty());
        assert!(c.run(3, true, Some(&["wg0"])).is_empty() && c.0.waiting());
        assert!(c.run(1, true, Some(&[])).is_empty() && !c.0.waiting(), "gone again");
        assert!(c.run(4, true, Some(&["wg0"])).is_empty());
        assert_eq!(c.run(60, true, Some(&["wg0"])), ["wg0"], "once");
        assert!(!c.0.waiting());
        assert!(c.run(1, true, Some(&[])).is_empty());
        assert_eq!(c.run(10, true, Some(&["wg0"])), ["wg0"], "started again");
    }

    #[test]
    fn one_tunray_started_beside_never_counts() {
        let mut c = clock();
        c.run(5, false, Some(&["wg0"]));
        assert!(c.run(100, true, Some(&["wg0"])).is_empty());
        // It drops and connects again when the network changes.
        assert!(c.run(30, true, Some(&[])).is_empty());
        assert!(c.run(30, true, Some(&["wg0"])).is_empty());
        assert_eq!(c.run(10, true, Some(&["wg0", "tun0"])), ["tun0"]);
    }

    #[test]
    fn one_tunray_turned_off_counts_only_when_it_stayed_off() {
        let mut c = clock();
        c.run(5, false, Some(&["wg0"]));
        // Turned off before VPN mode came up.
        c.run(8, false, Some(&[]));
        assert!(c.run(6, true, Some(&[])).is_empty());
        assert!(c.run(120, true, Some(&["wg0"])).is_empty(), "came back by itself");

        let mut c = clock();
        c.run(5, false, Some(&["wg0"]));
        c.run(3, false, Some(&[]));
        assert!(c.run(70, true, Some(&[])).is_empty());
        assert_eq!(c.run(10, true, Some(&["wg0"])), ["wg0"], "the user started it again");
    }

    #[test]
    fn what_cant_be_read_changes_nothing() {
        let mut c = clock();
        c.run(5, false, Some(&["wg0"]));
        c.run(5, true, Some(&["wg0"]));
        assert!(c.run(3, true, Some(&["wg0", "tun0"])).is_empty());
        assert!(c.run(30, true, None).is_empty() && !c.0.waiting());
        assert!(c.run(4, true, Some(&["wg0", "tun0"])).is_empty(), "counted from the start again");
        assert_eq!(c.run(1, true, Some(&["wg0", "tun0"])), ["tun0"]);
    }

    #[test]
    fn one_the_kill_switch_blocked_counts_at_once_when_its_off() {
        let warned = || {
            let mut c = clock();
            c.run(5, true, Some(&[]));
            c.0.kill_switch = true;
            assert_eq!(c.run(60, true, Some(&["wg0"])), ["wg0"], "the warning, once");
            c
        };
        let mut c = warned();
        c.0.kill_switch = false;
        assert_eq!(c.run(1, true, Some(&["wg0"])), ["wg0"]);
        assert!(c.run(60, true, Some(&["wg0"])).is_empty(), "once");
        c.0.kill_switch = true;
        assert!(c.run(60, true, Some(&["wg0"])).is_empty(), "no second warning");

        let mut c = warned();
        c.0.kill_switch = false;
        assert!(c.run(60, true, Some(&[])).is_empty(), "no longer there");

        let mut c = warned();
        assert!(c.run(1, true, Some(&[])).is_empty());
        c.0.kill_switch = false;
        assert!(c.run(4, true, Some(&["wg0"])).is_empty(), "new again, so it has to hold");
        assert_eq!(c.run(1, true, Some(&["wg0"])), ["wg0"]);
    }

    #[test]
    fn nothing_counts_while_vpn_mode_is_off() {
        let mut c = clock();
        assert!(c.run(100, false, Some(&["wg0"])).is_empty() && !c.0.waiting());
    }

    #[cfg(target_os = "linux")]
    fn event(rx: &mut tokio::sync::broadcast::Receiver<vpn_ipc::Event>) -> Option<(String, Option<String>)> {
        std::iter::from_fn(|| rx.try_recv().ok()).find_map(|e| match e {
            vpn_ipc::Event::Notice { kind: Some(kind), other_vpn, .. } => Some((kind, other_vpn)),
            _ => None,
        })
    }

    // Elsewhere this would reach the real service.
    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread")]
    async fn the_kill_switch_decides_between_disconnecting_and_a_warning() {
        for kill_switch in [false, true] {
            let d = std::env::temp_dir().join(format!("tunray-give-way-{kill_switch}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
            {
                let mut inner = daemon.inner.lock().await;
                inner.settings.vpn_mode = true;
                inner.settings.kill_switch = kill_switch;
                inner.phase = ConnPhase::On;
                inner.vpn = Some((vpn_core::parse::parse_link("trojan://pw@192.0.2.1:443#live").unwrap(), 1));
            }
            let mut events = daemon.events.subscribe();
            let ago = Instant::now() - HOLDS;
            let mut seen = Newcomers { on: Some(ago), since: [("wg0".to_string(), ago)].into(), ..Default::default() };
            let full = [FullVpn { adapter: "wg0".into(), label: Some("WireGuard".into()) }];
            daemon.watch_newcomers(&mut seen, Some(&full)).await;
            let kind = if kill_switch { "other_vpn_blocked" } else { "gave_way" };
            assert_eq!(event(&mut events), Some((kind.into(), Some("WireGuard".into()))));
            let inner = daemon.inner.lock().await;
            assert_eq!((inner.vpn.is_some(), inner.phase == ConnPhase::On), (kill_switch, kill_switch));
            drop(inner);
            drop(daemon);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
