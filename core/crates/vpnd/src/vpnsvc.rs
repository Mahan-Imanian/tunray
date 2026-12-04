// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The engine's connection to the VPN-mode service. One task owns the pipe, so replies and the
//! service's pushes (log lines, status changes) never step on each other.

use anyhow::{Result, anyhow};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use vpn_svc::proto::{Event, Request, ServerMessage};

type Ask = (Request, oneshot::Sender<Result<Value>>);

pub struct SvcLink {
    tx: mpsc::UnboundedSender<Ask>,
}

impl SvcLink {
    pub async fn connect(on_event: impl Fn(Event) + Send + 'static) -> Result<Self> {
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
                        Ok(ServerMessage::Push { event }) => on_event(event),
                        Err(_) => break,
                    },
                }
            }
            for (_, reply) in waiting {
                let _ = reply.send(Err(anyhow!("The VPN-mode service closed the connection")));
            }
            // The service is gone, and Xray and the adapter with it: report VPN mode as stopped.
            on_event(Event::Status { status: vpn_svc::proto::Status { error: Some("The VPN-mode service stopped".into()), ..Default::default() } });
        });
        Ok(Self { tx })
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
