// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The engine's connection to the VPN-mode service. One task owns the pipe, so replies and the
//! service's pushes (log lines, status changes) never step on each other.

use anyhow::{Result, anyhow};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use vpn_svc::proto::{Event, Request, ServerMessage};

type Ask = (Request, oneshot::Sender<Result<Value>>);

/// What the link reports: a push from the service, or that the pipe closed. A closed pipe doesn't mean VPN mode is
/// off, since the service keeps a session it was asked to start, so the engine asks again before it says so.
pub enum LinkEvent {
    Svc(Event),
    Dropped,
}

pub struct SvcLink {
    tx: mpsc::UnboundedSender<Ask>,
}

impl SvcLink {
    pub async fn connect(on_event: impl Fn(LinkEvent) + Send + 'static) -> Result<Self> {
        // A test's Disconnect would stop the VPN mode of the TunRay installed on this computer.
        if cfg!(test) {
            return Err(anyhow!("Tests don't use the installed service"));
        }
        let mut client = vpn_svc::client::Client::connect(true).await?;
        let (tx, mut rx) = mpsc::unbounded_channel::<Ask>();
        tokio::spawn(async move {
            let mut waiting: Vec<(u64, oneshot::Sender<Result<Value>>)> = Vec::new();
            loop {
                tokio::select! {
                    ask = rx.recv() => {
                        let Some((req, reply)) = ask else { break };
                        match client.send(req).await {
                            Ok(id) => waiting.push((id, reply)),
                            Err(e) => {
                                let _ = reply.send(Err(e));
                                break;
                            }
                        }
                    }
                    msg = client.next() => match msg {
                        Ok(ServerMessage::Reply { id, ok, data }) => {
                            if let Some(i) = waiting.iter().position(|(w, _)| *w == id) {
                                let (_, reply) = waiting.swap_remove(i);
                                let r = if ok { Ok(data) } else { Err(anyhow!("{}", data.get("message").and_then(Value::as_str).unwrap_or("The VPN-mode service refused the request"))) };
                                let _ = reply.send(r);
                            }
                        }
                        Ok(ServerMessage::Push { event }) => on_event(LinkEvent::Svc(event)),
                        Err(_) => break,
                    },
                }
            }
            for (_, reply) in waiting {
                let _ = reply.send(Err(anyhow!("The VPN-mode service closed the connection")));
            }
            on_event(LinkEvent::Dropped);
        });
        Ok(Self { tx })
    }

    /// A service that answers with `answer`.
    #[cfg(test)]
    pub fn fake(answer: impl Fn(Request) -> Result<Value> + Send + 'static) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Ask>();
        tokio::spawn(async move {
            while let Some((req, reply)) = rx.recv().await {
                let _ = reply.send(answer(req));
            }
        });
        Self { tx }
    }

    pub fn alive(&self) -> bool {
        !self.tx.is_closed()
    }

    pub async fn call(&self, req: Request) -> Result<Value> {
        let (tx, rx) = oneshot::channel();
        self.tx.send((req, tx)).map_err(|_| anyhow!("The VPN-mode service closed the connection"))?;
        rx.await.map_err(|_| anyhow!("The VPN-mode service closed the connection"))?
    }
}
