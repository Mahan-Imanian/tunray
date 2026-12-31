// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
use anyhow::Context;
use anyhow::Result;
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader};
#[cfg(windows)]
use tokio::net::windows::named_pipe::{NamedPipeServer as Pipe, ServerOptions};
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream as Pipe};
use tokio::sync::{Semaphore, mpsc};
use tokio_util::sync::CancellationToken;
use vpn_svc::PIPE_NAME;
use vpn_svc::proto::{ClientMessage, Hello, MAX_LINE, PROTOCOL_VERSION, Request, ServerMessage, read_line_capped, validate_start};
#[cfg(windows)]
use vpn_svc::secure::{PIPE_SDDL, SecurityAttributes};

use crate::vpn::Controller;

const MAX_CLIENTS: usize = 8;

/// Log lines list every site the VPN session reaches, so they go only to the client that started it,
/// not to every user on the PC who has the pipe open.
static LOG_OWNER: AtomicU64 = AtomicU64::new(0);
static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);
/// Counts Stop requests as they are read, before their handlers run. Requests are handled concurrently, so a Stop sent
/// right after a Start could otherwise run first and miss the start it was meant to end.
static STOPS: AtomicU64 = AtomicU64::new(0);

/// The clients with the pipe open.
static CLIENTS: std::sync::Mutex<BTreeSet<u64>> = std::sync::Mutex::new(BTreeSet::new());

/// Whether a Stop comes from another program while the app that started VPN mode is still there. Any program of the
/// user can open the pipe, and a Stop also ends the kill switch.
fn foreign_stop(me: u64, owner: u64, clients: &BTreeSet<u64>) -> bool {
    owner != me && clients.contains(&owner)
}

/// Looks names up together, a few seconds at most, with what was found in the last half hour first.
async fn lookup(names: Vec<String>) -> Value {
    let tasks: Vec<_> = names
        .into_iter()
        .map(|n| {
            tokio::spawn(async move {
                let r = match crate::lookup::remembered(&n) {
                    Some(ips) => Ok(ips),
                    None => crate::lookup::lookup(&n, std::time::Duration::from_secs(4)).await,
                };
                (n, r)
            })
        })
        .collect();
    let (mut found, mut failed) = (serde_json::Map::new(), serde_json::Map::new());
    for t in tasks {
        if let Ok((n, r)) = t.await {
            match r {
                Ok(ips) => found.insert(n, json!(ips.iter().map(|ip| ip.to_string()).collect::<Vec<_>>())),
                Err(e) => failed.insert(n, json!(e)),
            };
        }
    }
    json!({ "found": found, "failed": failed })
}

async fn handle(ctrl: Arc<Controller>, req: Request, stops_seen: u64) -> (bool, Value) {
    let r: Result<Value> = async {
        Ok(match req {
            Request::Hello => serde_json::to_value(Hello { version: PROTOCOL_VERSION, build: env!("CARGO_PKG_VERSION").into(), elevated: ctrl.elevated })?,
            Request::Status => serde_json::to_value(ctrl.status())?,
            Request::Stop => serde_json::to_value(ctrl.stop().await)?,
            Request::SetRouting { routing } => {
                let routing = vpn_svc::proto::validate_routing(&routing).map_err(anyhow::Error::msg)?;
                ctrl.set_routing(&routing).await?;
                json!({})
            }
            Request::ResetConnections { ports, keep } => {
                let (ports, keep) = vpn_svc::proto::validate_reset(&ports, &keep).map_err(anyhow::Error::msg)?;
                let t = std::time::Instant::now();
                let s = tokio::task::spawn_blocking(move || crate::netreset::reset_loopback(&ports, &keep)).await??;
                tracing::info!("reset {} local connection(s), kept {}, in {} ms", s.reset, s.kept, t.elapsed().as_millis());
                serde_json::to_value(s)?
            }
            Request::SwapServer { profile, probe, fragment, check, reset } => {
                let plan = vpn_svc::proto::validate_swap(&profile, probe.as_deref(), fragment).map_err(anyhow::Error::msg)?;
                serde_json::to_value(ctrl.swap(plan, check, reset, move || STOPS.load(Ordering::SeqCst) != stops_seen).await?)?
            }
            Request::SetKillSwitch { kill_switch } => serde_json::to_value(ctrl.set_kill_switch(kill_switch).await?)?,
            Request::DirectTest { addresses, secs } => {
                let test = vpn_svc::proto::validate_direct(&addresses, secs).map_err(anyhow::Error::msg)?;
                ctrl.direct_test(test)?;
                json!({})
            }
            Request::Traffic => serde_json::to_value(ctrl.traffic().await?)?,
            Request::DecoyRelay => serde_json::to_value(vpn_core::decoy::relay().filter(|_| cfg!(target_os = "macos")))?,
            Request::Lookup { names } => lookup(vpn_svc::proto::validate_lookup(&names).map_err(anyhow::Error::msg)?).await,
            Request::Start { profile, routing, dns, mtu, probe, interface, quick, check_first, kill_switch, fragment } => {
                let mut plan = validate_start(&profile, &routing, dns.as_deref(), mtu, probe.as_deref(), interface.as_deref()).map_err(anyhow::Error::msg)?;
                plan.fragment = vpn_svc::proto::validate_fragment(fragment).map_err(anyhow::Error::msg)?;
                plan.quick = quick;
                plan.check_first = check_first;
                plan.kill_switch = kill_switch;
                serde_json::to_value(ctrl.start(plan, move || STOPS.load(Ordering::SeqCst) != stops_seen).await?)?
            }
        })
    }
    .await;
    match r {
        Ok(v) => (true, v),
        Err(e) => (false, json!({ "message": format!("{e:#}") })),
    }
}

/// Counts a pipe client for the kill switch from creation to drop, so a client is counted gone however its task
/// ends, a panic included. A count stuck above zero would keep the block after the engine is gone.
struct Counted(Arc<Controller>, u64);

impl Counted {
    fn new(ctrl: Arc<Controller>, id: u64) -> Self {
        ctrl.client_joined();
        CLIENTS.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
        Self(ctrl, id)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        CLIENTS.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
        self.0.client_left();
    }
}

async fn serve_client(ctrl: Arc<Controller>, pipe: Pipe, _permit: tokio::sync::OwnedSemaphorePermit) {
    let me = NEXT_CLIENT.fetch_add(1, Ordering::Relaxed);
    let _counted = Counted::new(ctrl.clone(), me);
    let (read, mut write) = tokio::io::split(pipe);
    let (tx, mut rx) = mpsc::channel::<String>(256);
    let writer = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if write.write_all(line.as_bytes()).await.is_err() || write.write_all(b"\n").await.is_err() {
                break;
            }
        }
    });
    let mut events = ctrl.events.subscribe();
    let ev_tx = tx.clone();
    let forward = tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if matches!(event, vpn_svc::proto::Event::Log { .. }) && LOG_OWNER.load(Ordering::Relaxed) != me {
                        continue;
                    }
                    let is_log = matches!(event, vpn_svc::proto::Event::Log { .. });
                    let Ok(s) = serde_json::to_string(&ServerMessage::Push { event }) else { continue };
                    // A slow client loses log lines rather than holding up the service, but never a status change.
                    if is_log {
                        if let Err(mpsc::error::TrySendError::Closed(_)) = ev_tx.try_send(s) {
                            break;
                        }
                    } else if ev_tx.send(s).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    let mut reader = BufReader::new(read);
    let mut buf = Vec::new();
    while let Ok(true) = {
        buf.clear();
        read_line_capped(&mut reader, &mut buf, MAX_LINE).await
    } {
        let msg = match serde_json::from_slice::<ClientMessage>(&buf) {
            Ok(m) => m,
            Err(e) => {
                let id = serde_json::from_slice::<Value>(&buf).ok().and_then(|v| v["id"].as_u64()).unwrap_or(0);
                let reply = ServerMessage::Reply { id, ok: false, data: json!({ "message": format!("bad request: {e}") }) };
                if let Ok(s) = serde_json::to_string(&reply) {
                    let _ = tx.send(s).await;
                }
                continue;
            }
        };
        let c = ctrl.clone();
        let tx = tx.clone();
        if matches!(msg.req, Request::Stop) {
            let foreign = foreign_stop(me, LOG_OWNER.load(Ordering::SeqCst), &CLIENTS.lock().unwrap_or_else(|e| e.into_inner()));
            if foreign {
                tracing::warn!("refused a Stop from a program that didn't start VPN mode");
                let reply = ServerMessage::Reply { id: msg.id, ok: false, data: json!({ "message": "Another TunRay started VPN mode, so only that one can stop it" }) };
                if let Ok(s) = serde_json::to_string(&reply) {
                    let _ = tx.send(s).await;
                }
                continue;
            }
            STOPS.fetch_add(1, Ordering::SeqCst);
        }
        let stops_seen = STOPS.load(Ordering::SeqCst);
        tokio::spawn(async move {
            // Set before starting, since Xray logs while the session comes up.
            if matches!(msg.req, Request::Start { .. }) {
                LOG_OWNER.store(me, Ordering::Relaxed);
            }
            let (ok, data) = handle(c, msg.req, stops_seen).await;
            if let Ok(s) = serde_json::to_string(&ServerMessage::Reply { id: msg.id, ok, data }) {
                let _ = tx.send(s).await;
            }
        });
    }
    forward.abort();
    drop(tx);
    let _ = writer.await;
}

#[cfg(windows)]
fn create(attrs: &SecurityAttributes, first: bool) -> std::io::Result<Pipe> {
    // The attributes outlive the call; CreateNamedPipeW copies the descriptor.
    unsafe { ServerOptions::new().first_pipe_instance(first).reject_remote_clients(true).create_with_security_attributes_raw(PIPE_NAME, attrs.as_ptr() as *mut _) }
}

/// As on Windows, on the socket the system opened for the service.
#[cfg(unix)]
pub async fn run(ctrl: Arc<Controller>, cancel: CancellationToken, idle_exit: bool, listener: UnixListener) -> Result<()> {
    let slots = Arc::new(Semaphore::new(MAX_CLIENTS));
    tracing::info!("listening on {PIPE_NAME}");
    let installed = crate::unixsvc::OwnFile::now();
    let mut idle_check = tokio::time::interval(std::time::Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = idle_check.tick(), if idle_exit => {
                if ctrl.idle_exit_due(std::time::Instant::now()) {
                    tracing::info!("the app is gone, stopping");
                    break;
                }
                // The system starts the new version when the app connects next.
                if ctrl.unused() && installed.replaced() {
                    tracing::info!("an update replaced this version, stopping");
                    break;
                }
            }
            r = listener.accept() => {
                let Ok((pipe, _)) = r else {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    continue;
                };
                let uid = pipe.peer_cred().map(|c| c.uid());
                if !uid.as_ref().is_ok_and(|u| crate::unixsvc::may_connect(*u)) {
                    tracing::warn!("refused a connection from user {uid:?}, who isn't using this computer now");
                    continue;
                }
                if let Ok(permit) = slots.clone().try_acquire_owned() {
                    tokio::spawn(serve_client(ctrl.clone(), pipe, permit));
                }
            }
        }
    }
    Ok(())
}

/// Serves the pipe until `cancel`. With `idle_exit`, it also returns once the app has been gone for a while.
#[cfg(windows)]
pub async fn run(ctrl: Arc<Controller>, cancel: CancellationToken, idle_exit: bool) -> Result<()> {
    let attrs = SecurityAttributes::from_sddl(PIPE_SDDL)?;
    let mut server = create(&attrs, true).with_context(|| format!("{PIPE_NAME} is already in use; is the service already running?"))?;
    let slots = Arc::new(Semaphore::new(MAX_CLIENTS));
    tracing::info!("listening on {PIPE_NAME}");
    let mut idle_check = tokio::time::interval(std::time::Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = idle_check.tick(), if idle_exit => {
                if ctrl.idle_exit_due(std::time::Instant::now()) {
                    tracing::info!("the app is gone, stopping");
                    break;
                }
            }
            r = server.connect() => {
                let next = create(&attrs, false)?;
                let connected = std::mem::replace(&mut server, next);
                if r.is_err() {
                    continue;
                }
                match slots.clone().try_acquire_owned() {
                    Ok(permit) => { tokio::spawn(serve_client(ctrl.clone(), connected, permit)); }
                    Err(_) => drop(connected),
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_that_started_vpn_mode_stops_it() {
        let both = BTreeSet::from([1, 2]);
        assert!(!foreign_stop(1, 1, &both));
        assert!(foreign_stop(2, 1, &both));
        assert!(!foreign_stop(2, 1, &BTreeSet::from([2])), "an engine that crashed leaves its session to the next one");
        assert!(!foreign_stop(1, 0, &both), "nothing was started yet");
    }
}
