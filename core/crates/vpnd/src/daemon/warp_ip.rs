// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Another IP address from WARP. Cloudflare picks the address when a connection starts, from a small set for the
//! country the user connects from, so this reconnects and skips the ones used last.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};
use vpn_core::warp::{self, Exit};
use vpn_ipc::{ConnPhase, NewIp};

use super::Daemon;

/// How many of the last addresses each reconnect has to avoid. Reconnects drop open connections, so later ones settle
/// for less, and the last two for anything but the current one.
const AVOID: [usize; 4] = [4, 2, 1, 1];

fn used_lately(used: &VecDeque<String>, ip: &str, last: usize) -> bool {
    used.iter().rev().take(last).any(|u| u == ip)
}

fn remember(used: &mut VecDeque<String>, ip: &str) {
    used.retain(|u| u != ip);
    used.push_back(ip.to_string());
    while used.len() > AVOID[0] {
        used.pop_front();
    }
}

impl Daemon {
    /// The live server, and the proxy to reach it through: none in VPN mode, where the tunnel takes everything.
    async fn warp_live(&self) -> Option<(vpn_core::model::Profile, Option<String>)> {
        let inner = self.inner.lock().await;
        if inner.phase != ConnPhase::On {
            return None;
        }
        match (&inner.vpn, &inner.session) {
            (Some((p, _)), _) => Some((p.clone(), None)),
            (None, Some(s)) => Some((s.profile.clone(), Some(s.socks_url()))),
            _ => None,
        }
    }

    async fn warp_exit(&self, proxy: Option<&str>) -> Option<Exit> {
        for wait in [0, 700] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            match warp::exit(proxy).await {
                Ok(e) => return Some(e),
                Err(e) => tracing::debug!("WARP's IP address couldn't be read: {e:#}"),
            }
        }
        None
    }

    pub async fn new_warp_ip(self: &Arc<Self>) -> Result<NewIp> {
        let Ok(mut used) = self.warp_ips.try_lock() else { bail!("TunRay is already getting a new IP") };
        let Some((server, proxy)) = self.warp_live().await else { bail!("Connect to a WARP server first") };
        match warp::Options::of(&server) {
            None => bail!("Connect to a WARP server first"),
            Some(o) if o.wireguard => return Ok(NewIp::Varies),
            Some(_) => {}
        }
        let before = self.warp_exit(proxy.as_deref()).await.map(|e| e.ip);
        if let Some(ip) = &before {
            remember(&mut used, ip);
        }
        for (n, avoid) in AVOID.into_iter().enumerate() {
            // A disconnect or another pick while the address was read wins.
            if self.warp_live().await.is_none_or(|(p, _)| p.id != server.id) || !self.connect_wait(server.id.clone(), true).await {
                return Ok(NewIp::Interrupted);
            }
            let Some((_, proxy)) = self.warp_live().await else { return Ok(NewIp::Interrupted) };
            let Some(now) = self.warp_exit(proxy.as_deref()).await else { return Ok(NewIp::Unread) };
            if !used_lately(&used, &now.ip, avoid) {
                remember(&mut used, &now.ip);
                self.note_exit(now.clone()).await;
                self.push_log("info", "app", format!("WARP gave a new IP address after {} reconnects", n + 1));
                return Ok(NewIp::Changed { ip: now.ip, country: now.country, before });
            }
        }
        self.push_log("info", "app", format!("WARP gave the same IP address after {} reconnects", AVOID.len()));
        Ok(before.map_or(NewIp::Unread, |ip| NewIp::Same { ip }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_addresses_are_skipped_and_later_tries_settle_for_less() {
        let mut used = VecDeque::new();
        for ip in ["a", "b", "c", "d", "e", "b"] {
            remember(&mut used, ip);
        }
        assert_eq!(used, ["c", "d", "e", "b"], "an address used again moves to the end");
        assert!(used_lately(&used, "c", AVOID[0]));
        assert!(!used_lately(&used, "c", AVOID[1]));
        assert!(!used_lately(&used, "a", AVOID[0]), "an old one can come back");
        assert!(AVOID.iter().all(|&n| used_lately(&used, "b", n)), "the current one never counts as new");
    }

    /// Needs the internet. WARP_PROFILES is a profiles.json with a WARP HTTP/2 server, WARP_CORES a cores folder.
    #[tokio::test]
    #[ignore]
    async fn live_new_addresses() {
        let list: Vec<vpn_core::model::Profile> = serde_json::from_slice(&std::fs::read(std::env::var("WARP_PROFILES").unwrap()).unwrap()).unwrap();
        let server = list.into_iter().find(|p| warp::Options::of(p).is_some_and(|o| o.http2)).expect("a WARP HTTP/2 server");
        let dir = std::env::temp_dir().join(format!("tunray-warp-ip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let daemon = Daemon::new(dir.clone(), vpn_core::xray::core::CoreStore::new(std::env::var("WARP_CORES").unwrap()));
        {
            let mut inner = daemon.inner.lock().await;
            inner.settings.vpn_mode = false;
            (inner.settings.socks_port, inner.settings.http_port) = (21880, 21881);
            inner.results.entry(server.id.clone()).or_default().direct_around_vpn = true;
            inner.profiles.push(server.clone());
        }
        assert!(daemon.new_warp_ip().await.is_err(), "nothing is connected yet");
        assert!(daemon.connect_wait(server.id.clone(), false).await);
        let shown = || async { daemon.snapshot().await.conn.exit };
        daemon.watch_exit().await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        println!("shown {:?}", shown().await);
        assert!(shown().await.is_some(), "read after connecting");
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let new = daemon.new_warp_ip().await.unwrap();
            println!("{new:?} in {} ms", t.elapsed().as_millis());
            if let NewIp::Changed { ip, .. } = new {
                assert_eq!(shown().await.map(|e| e.ip), Some(ip));
            }
        }
        daemon.disconnect().await.unwrap();
        assert_eq!(shown().await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
