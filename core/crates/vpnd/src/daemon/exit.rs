// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The IP address and country sites see through the live server, read once after each connect.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use vpn_core::routing::{Action, Routing};
use vpn_core::warp::{self, Exit};
use vpn_ipc::{ConnPhase, ExitView};

use super::{Daemon, Inner};

/// What was read for a connection: its server and when it was made.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    server: String,
    since: u64,
    exit: Option<Exit>,
}

/// Whether the request goes through the server. Sent out directly, it would show this PC's own address.
fn through_server(routing: &Routing) -> bool {
    routing.matching(warp::TRACE_HOST).is_none_or(|r| r.action == Action::Proxy)
}

impl Daemon {
    fn live_connection(&self, inner: &Inner) -> Option<(String, u64)> {
        if inner.phase != ConnPhase::On {
            return None;
        }
        let id = inner.session.as_ref().map(|s| &s.profile.id).or_else(|| inner.vpn.as_ref().map(|v| &v.0.id))?;
        Some((id.clone(), self.last_switch.load(SeqCst)))
    }

    /// Kept while the same server reconnects, so it doesn't blink, and never shown for another one.
    pub(super) fn exit_view(&self, live: Option<&str>) -> Option<ExitView> {
        let seen = self.exit.lock().ok()?;
        let s = seen.as_ref().filter(|s| Some(s.server.as_str()) == live)?;
        s.exit.as_ref().map(|e| ExitView { ip: e.ip.clone(), country: e.country.clone() })
    }

    /// Called once a second: starts a read for a connection that hasn't had one.
    pub(super) async fn watch_exit(self: &Arc<Self>) {
        let live = self.live_connection(&*self.inner.lock().await);
        let Ok(mut seen) = self.exit.lock() else { return };
        let Some((server, since)) = live else {
            *seen = None;
            return;
        };
        if seen.as_ref().is_some_and(|s| s.server == server && s.since == since) {
            return;
        }
        let exit = seen.take().filter(|s| s.server == server).and_then(|s| s.exit);
        *seen = Some(Seen { server: server.clone(), since, exit });
        drop(seen);
        let me = self.clone();
        tokio::spawn(async move { me.read_exit((server, since)).await });
    }

    async fn read_exit(self: &Arc<Self>, connection: (String, u64)) {
        let mut exit = None;
        for wait in [0, 2, 6, 15, 40] {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            let proxy = {
                let inner = self.inner.lock().await;
                if self.live_connection(&inner).as_ref() != Some(&connection) {
                    return;
                }
                if !through_server(&inner.settings.routing) {
                    break;
                }
                if inner.vpn.is_some() { None } else { inner.session.as_ref().map(|s| s.socks_url()) }
            };
            match warp::trace(proxy.as_deref()).await {
                Ok((e, _)) => {
                    exit = Some(e);
                    break;
                }
                Err(e) => tracing::debug!("the exit address couldn't be read: {e:#}"),
            }
        }
        self.set_exit(&connection, exit).await;
    }

    /// Shows `exit` if its connection is still the live one.
    async fn set_exit(self: &Arc<Self>, connection: &(String, u64), exit: Option<Exit>) {
        if self.live_connection(&*self.inner.lock().await).as_ref() != Some(connection) {
            return;
        }
        let country = exit.as_ref().and_then(|e| e.country.clone());
        let new = Some(Seen { server: connection.0.clone(), since: connection.1, exit });
        let changed = self.exit.lock().is_ok_and(|mut s| std::mem::replace(&mut *s, new.clone()) != new);
        if let Some(code) = country {
            self.country_seen(&connection.0, &code).await;
        }
        if changed {
            self.broadcast_state().await;
        }
    }

    /// An address read elsewhere for the live connection.
    pub(super) async fn note_exit(self: &Arc<Self>, exit: Exit) {
        let live = self.live_connection(&*self.inner.lock().await);
        if let Some(connection) = live {
            self.set_exit(&connection, Some(exit)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vpn_core::routing::{Mode, Rule};

    #[test]
    fn it_is_not_asked_when_a_rule_sends_it_out_directly() {
        let rule = |matcher: &str, action| Rule { id: matcher.into(), matcher: matcher.into(), action, enabled: true, preset: None };
        let with = |mode, rules| Routing { mode, rules };
        assert!(through_server(&Routing::default()));
        assert!(through_server(&with(Mode::Rules, vec![rule("domain:ir", Action::Direct)])));
        assert!(through_server(&with(Mode::Rules, vec![rule("1.1.1.1/32", Action::Proxy), rule("1.0.0.0/8", Action::Direct)])));
        assert!(!through_server(&with(Mode::Rules, vec![rule("1.0.0.0/8", Action::Direct)])));
        assert!(!through_server(&with(Mode::Rules, vec![rule("1.1.1.1/32", Action::Block)])));
    }
}
