// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The country WARP comes out in. Cloudflare gives WARP an address of the country the connection comes from and has no
//! setting for another, so another country takes one of the user's own servers there, with WARP reached through it.

use vpn_core::antifilter::Step;
use vpn_core::model::{Profile, Protocol};
use vpn_core::{chain, country, warp};
use vpn_ipc::{ConnPhase, LastResult};

use super::{Daemon, Inner};

impl Inner {
    /// The country WARP should come out in, when it isn't the user's own.
    pub(super) fn warp_country(&self) -> Option<&str> {
        Some(self.settings.warp_country.as_str()).filter(|c| !c.is_empty())
    }

    /// The server `p` is reached through so it comes out in the picked country: the fastest that works, then one that
    /// wasn't tested, then the rest. None for WARP in the user's own country, or when there is no server for it. The
    /// server is dialled directly then, so one that goes through an entry itself can't do it.
    pub(super) fn warp_carrier(&self, p: &Profile) -> Option<&Profile> {
        let code = self.warp_country()?;
        let o = warp::Options::of(p)?;
        let known = self.known_countries.lock().unwrap_or_else(|e| e.into_inner());
        let udp = o.wireguard || !o.http2;
        let place = |x: &Profile| known.read(&x.id).or_else(|| country::named(&x.name));
        let entered = |x: &Profile| match chain::own(x) {
            Some(o) => o.always || self.results.get(&x.id).is_some_and(|r| r.split == Some(Step::Entry)),
            None => self.subs.iter().any(|s| s.name == x.group && s.entry.is_some()),
        };
        self.profiles
            .iter()
            .filter(|x| !entered(x))
            .filter(|x| warp::Options::of(x).is_none() && chain::can_carry(x, p) && !(udp && matches!(x.protocol, Protocol::Http { .. })))
            .filter(|x| place(x).as_deref() == Some(code))
            .min_by_key(|x| match self.results.get(&x.id).and_then(|r| r.real.as_ref()) {
                Some(LastResult::Ok { ms }) => (0, *ms),
                None => (1, 0),
                _ => (2, 0),
            })
    }

    /// WARP with the server of the picked country in front. Without one it is marked, so no core takes it: it would come
    /// out in the user's own country.
    pub(super) fn through_country(&self, p: &Profile) -> Profile {
        let Some(code) = self.warp_country().filter(|_| warp::Options::of(p).is_some()) else { return p.clone() };
        match self.warp_carrier(p) {
            Some(e) => {
                let step = self.results.get(&e.id).and_then(|r| r.split).filter(|_| self.settings.try_splits);
                chain::attach(p, &step.map_or_else(|| e.clone(), |s| s.apply(e)))
            }
            None => chain::without_entry(p, code),
        }
    }
}

impl Daemon {
    /// The WARP server in use.
    pub(super) async fn live_warp(&self) -> Option<String> {
        let inner = self.inner.lock().await;
        let live = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|v| &v.0)).filter(|_| inner.phase == ConnPhase::On)?;
        warp::Options::of(live).map(|_| live.id.clone())
    }

    /// What was read through WARP before the change says nothing about it now.
    pub(super) fn forget_warp_countries(&self, inner: &Inner) {
        let ids: Vec<&str> = inner.profiles.iter().filter(|p| warp::Options::of(p).is_some()).map(|p| p.id.as_str()).collect();
        self.countries.lock().unwrap_or_else(|e| e.into_inner()).forget(&ids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::Results;

    fn server(n: u8, name: &str) -> Profile {
        vpn_core::parse::parse_link(&format!("trojan://pw@203.0.113.{n}:443?sni=a.example#{name}")).unwrap()
    }

    #[tokio::test]
    async fn warp_goes_through_the_fastest_server_of_the_picked_country() {
        let d = std::env::temp_dir().join(format!("tunray-warp-country-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let keys = warp::Keys { private_key: "k".into(), public_key: "p".into(), address: vec!["172.16.0.2/32".into()], reserved: vec![] };
        let w = warp::profile(&keys, "WARP", &warp::Options { http2: true, ..Default::default() });
        let (slow, fast, fr) = (server(1, "DE-1"), server(2, "DE-2"), server(3, "FR-3"));
        let http = Profile { protocol: Protocol::Http { user: None, pass: None }, ..server(4, "JP-4") };
        let mut inner = daemon.inner.lock().await;
        inner.profiles = vec![w.clone(), slow.clone(), fast.clone(), fr.clone(), http.clone()];
        let ok = |ms| Results { real: Some(LastResult::Ok { ms }), ..Default::default() };
        inner.results.insert(slow.id.clone(), ok(300));
        inner.results.insert(fast.id.clone(), ok(90));
        let through = |inner: &Inner, p: &Profile| chain::entry_of(&inner.ready(p)).map(|e| e.id);

        assert_eq!(through(&inner, &w), None, "the user's own country needs no server");
        inner.settings.warp_country = "DE".into();
        assert_eq!(through(&inner, &w), Some(fast.id.clone()));
        assert_eq!(through(&inner, &fr), None, "other servers stay as they are");
        // A country read through a server counts more than its name.
        daemon.learn_country(&fast.id, "FR");
        assert_eq!(through(&inner, &w), Some(slow.id.clone()));

        // One with an entry of its own would be dialled around it, also when that entry is gone.
        for entry in [&fr.id, "gone"] {
            let i = inner.profiles.iter().position(|p| p.id == slow.id).unwrap();
            chain::set_own(&mut inner.profiles[i], Some(&chain::Own { id: entry.to_string(), always: true }));
            assert_eq!(through(&inner, &w), None);
            assert_eq!(chain::missing_entry(&inner.ready(&w)), Some("DE"));
        }

        inner.settings.warp_country = "JP".into();
        assert_eq!(through(&inner, &w), Some(http.id.clone()));
        let h3 = warp::profile(&keys, "WARP", &warp::Options::default());
        let left = inner.ready(&h3);
        assert_eq!(chain::missing_entry(&left), Some("JP"), "an HTTP proxy carries no UDP");
        assert!(vpn_core::xray::config::test_config(&[left], &[2000], &vpn_core::xray::config::Credentials::random()).ports[0].1.is_none(), "it never goes out on its own");
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}
