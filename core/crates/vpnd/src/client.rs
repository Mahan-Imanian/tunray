// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! One connected app: requests come in as lines of JSON, replies and events go out the same way.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use vpn_ipc::{ClientMessage, Event, Request, ServerMessage};

use crate::{Daemon, handle};

type Send = dyn Fn(String) -> bool + std::marker::Send + Sync;

pub struct Client {
    daemon: Arc<Daemon>,
    send: Arc<Send>,
    /// Traffic goes only to apps that asked for it.
    watching: Arc<AtomicBool>,
    forward: tokio::task::JoinHandle<()>,
}

impl Client {
    /// `send` gets every outgoing line, and says whether the app still listens. Needs a running tokio.
    pub fn new(daemon: Arc<Daemon>, send: impl Fn(String) -> bool + std::marker::Send + Sync + 'static) -> Self {
        let send: Arc<Send> = Arc::new(send);
        let watching = Arc::new(AtomicBool::new(false));
        let mut events = daemon.events.subscribe();
        let (out, wants_traffic, engine) = (send.clone(), watching.clone(), daemon.clone());
        let forward = tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(Event::Traffic { .. }) if !wants_traffic.load(Ordering::SeqCst) => {}
                    Ok(event) => {
                        if let Ok(s) = serde_json::to_string(&ServerMessage::Push { event: Box::new(event) })
                            && !out(s)
                        {
                            break;
                        }
                    }
                    // Some events are gone, maybe a state among them, so a whole new one makes up for it.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => engine.broadcast_state().await,
                    Err(_) => break,
                }
            }
        });
        Self { daemon, send, watching, forward }
    }

    pub fn line(&self, line: &str) {
        let Ok(msg) = serde_json::from_str::<ClientMessage>(line) else { return };
        if let Request::WatchTraffic { on } = msg.req
            && self.watching.swap(on, Ordering::SeqCst) != on
        {
            self.daemon.watch_traffic(on);
        }
        let (d, send) = (self.daemon.clone(), self.send.clone());
        tokio::spawn(async move {
            let (ok, data) = handle(d, msg.req).await;
            if let Ok(s) = serde_json::to_string(&ServerMessage::Reply { id: msg.id, ok, data }) {
                send(s);
            }
        });
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.forward.abort();
        if self.watching.swap(false, Ordering::SeqCst) {
            self.daemon.watch_traffic(false);
        }
    }
}
