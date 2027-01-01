// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Test results kept per network. A server that works at home can be blocked on mobile data, so the list shows what
//! was measured on the network the PC is on, and what was measured elsewhere waits until the PC is back there.
//! Networks are known by the scout's salted keys, which never leave the PC.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use vpn_ipc::now_ms;

use super::{Daemon, RESULTS, Results};

pub const FILE: &str = "network-results.json";
/// Networks whose results are kept besides the current one. The one seen longest ago goes first.
const NETWORKS_MAX: usize = 8;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetResults {
    /// The network the results in use were measured on. None until a network is known.
    pub current: Option<String>,
    pub saved: BTreeMap<String, Kept>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub left_at: u64,
    pub results: HashMap<String, Results>,
}

impl NetResults {
    /// The PC is on `key` now: `live` becomes the results kept for it, and what was in `live` is kept for the network it
    /// left. The first network known keeps the results in use, since they were measured there. Says whether anything
    /// changed.
    pub fn arrive(&mut self, key: &str, live: &mut HashMap<String, Results>, now: u64) -> bool {
        match self.current.replace(key.to_string()) {
            Some(old) if old == key => false,
            None => true,
            Some(old) => {
                let back = self.saved.remove(key).map(|k| k.results).unwrap_or_default();
                self.saved.insert(old, Kept { left_at: now, results: std::mem::replace(live, back) });
                while self.saved.len() > NETWORKS_MAX {
                    let Some(oldest) = self.saved.iter().min_by_key(|(_, k)| k.left_at).map(|(k, _)| k.clone()) else { break };
                    self.saved.remove(&oldest);
                }
                true
            }
        }
    }

    /// What was kept under `old` belongs to `new`: the same network, now known by its router. Says whether anything
    /// changed.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let live = self.current.as_deref() == Some(old);
        if live {
            self.current = Some(new.to_string());
        }
        let kept = self.saved.remove(old);
        let moved = kept.is_some();
        if let Some(k) = kept {
            self.saved.entry(new.to_string()).or_insert(k);
        }
        live || moved
    }

    /// Drops results of servers that are gone, also from the ones just swapped in.
    pub fn keep_only(&mut self, ids: &std::collections::HashSet<String>, live: &mut HashMap<String, Results>) {
        live.retain(|id, _| ids.contains(id));
        for k in self.saved.values_mut() {
            k.results.retain(|id, _| ids.contains(id));
        }
    }

    /// Drops the other networks' results of servers that are gone, so one added again starts fresh there too. Says
    /// whether anything went.
    pub fn prune(&mut self, ids: &std::collections::HashSet<&str>) -> bool {
        let mut gone = false;
        for k in self.saved.values_mut() {
            let before = k.results.len();
            k.results.retain(|id, _| ids.contains(id.as_str()));
            gone |= k.results.len() != before;
        }
        gone
    }

    /// Forgets the ways in found on every network, after the split settings changed.
    pub fn forget_splits(&mut self) {
        self.saved.values_mut().flat_map(|k| k.results.values_mut()).for_each(|r| r.split = r.split.filter(|s| *s == vpn_core::antifilter::Step::Entry));
    }
}

impl NetResults {
    /// Forgets which networks needed the entry server of these servers, after it changed, and what they measured.
    pub fn forget_entries(&mut self, ids: &std::collections::HashSet<String>) {
        for (_, r) in self.saved.values_mut().flat_map(|k| k.results.iter_mut()).filter(|(id, _)| ids.contains(*id)) {
            (r.ping, r.real, r.speed) = (None, None, None);
            r.split.take_if(|s| *s == vpn_core::antifilter::Step::Entry);
        }
    }
}

impl Daemon {
    pub(super) fn save_net_results(&self, nr: &NetResults) {
        if let Ok(bytes) = serde_json::to_vec(nr)
            && let Err(e) = self.store.save(FILE, &bytes)
        {
            tracing::warn!("{FILE} not saved: {e:?}");
        }
    }

    /// Swaps in the results measured on this network, keeping the ones of the network the PC left.
    pub(super) async fn results_for_network(self: &Arc<Self>, key: &str) {
        let moved = {
            let mut inner = self.inner.lock().await;
            let mut nr = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
            let before = nr.current.clone();
            if !nr.arrive(key, &mut inner.results, now_ms()) {
                return;
            }
            let ids: std::collections::HashSet<String> = inner.profiles.iter().map(|p| p.id.clone()).collect();
            nr.keep_only(&ids, &mut inner.results);
            inner.udp = Default::default();
            self.persist_in(&inner, &[RESULTS]);
            // Still locked, so an older copy can't be written over a newer one.
            self.save_net_results(&nr);
            before.is_some()
        };
        if moved {
            let device = if cfg!(target_os = "android") { "The phone" } else { "This PC" };
            self.push_log("info", "app", format!("{device} is on another network, so the list shows the results last measured on it"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(ms: u32) -> Results {
        Results { real: Some(vpn_ipc::LastResult::Ok { ms }), ..Default::default() }
    }

    fn ms(r: &HashMap<String, Results>, id: &str) -> Option<u32> {
        match r.get(id)?.real {
            Some(vpn_ipc::LastResult::Ok { ms }) => Some(ms),
            _ => None,
        }
    }

    #[test]
    fn each_network_gets_its_own_results_back() {
        let mut nr = NetResults::default();
        let mut live: HashMap<String, Results> = [("a".to_string(), ok(100))].into();
        // The first network known keeps what was in use.
        assert!(nr.arrive("home", &mut live, 1));
        assert_eq!(ms(&live, "a"), Some(100));
        assert!(!nr.arrive("home", &mut live, 2));
        // A new network starts empty, and home's results wait.
        assert!(nr.arrive("mobile", &mut live, 3));
        assert!(live.is_empty());
        live.insert("a".into(), ok(900));
        assert!(nr.arrive("home", &mut live, 4));
        assert_eq!(ms(&live, "a"), Some(100));
        assert!(nr.arrive("mobile", &mut live, 5));
        assert_eq!(ms(&live, "a"), Some(900));
    }

    #[test]
    fn a_removed_server_starts_fresh_when_added_again() {
        let mut nr = NetResults::default();
        let mut live: HashMap<String, Results> = [("a".to_string(), Results { split: Some(vpn_core::antifilter::Step::Split), ..ok(100) })].into();
        nr.arrive("home", &mut live, 1);
        nr.arrive("mobile", &mut live, 2);
        // Removed while away from home, so only the live results lost it.
        let ids = std::collections::HashSet::new();
        nr.arrive("home", &mut live, 3);
        nr.keep_only(&ids, &mut live);
        assert!(live.is_empty(), "nothing of the removed server comes back");
        nr.saved.get_mut("mobile").unwrap().results.insert("b".into(), Results { split: Some(vpn_core::antifilter::Step::Ff), ..ok(5) });
        nr.forget_splits();
        assert!(nr.saved["mobile"].results["b"].split.is_none());
    }

    #[test]
    fn results_follow_a_network_to_its_routers_key() {
        let mut nr = NetResults::default();
        let mut live: HashMap<String, Results> = [("a".to_string(), ok(100))].into();
        nr.arrive("guid", &mut live, 1);
        assert!(nr.rename("guid", "router"));
        assert!(!nr.arrive("router", &mut live, 2));
        assert_eq!(ms(&live, "a"), Some(100));
        // The same while the PC is on another network.
        nr.arrive("mobile", &mut live, 3);
        assert!(nr.rename("router", "router2") && !nr.rename("router", "router2"));
        nr.arrive("router2", &mut live, 4);
        assert_eq!(ms(&live, "a"), Some(100));
    }

    #[test]
    fn only_a_few_networks_are_kept() {
        let mut nr = NetResults::default();
        let mut live = HashMap::new();
        for n in 0..(NETWORKS_MAX as u64 + 3) {
            nr.arrive(&format!("n{n}"), &mut live, n);
        }
        assert_eq!(nr.saved.len(), NETWORKS_MAX);
        assert!(!nr.saved.contains_key("n0"));
    }
}
