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

static OWNERSHIP: std::sync::Mutex<Ownership> = std::sync::Mutex::new(Ownership { clients: BTreeSet::new(), owner: 0, starts: 0 });

fn ownership() -> std::sync::MutexGuard<'static, Ownership> {
    OWNERSHIP.lock().unwrap_or_else(|e| e.into_inner())
}

/// Which client VPN mode belongs to. Any program of the user can open the pipe, and most requests could end the session
/// or lift the kill switch's block.
struct Ownership {
    /// The clients with the pipe open.
    clients: BTreeSet<u64>,
    /// The client whose Start, or block without a session, was accepted last. It counts for as long as it has the pipe
    /// open.
    owner: u64,
    /// Accepted starts still under way. The status may not show them yet.
    starts: usize,
}

impl Ownership {
    /// Why `me` may not send `req`, if it may not. `busy` tells whether a session or a block is there.
    fn refuse(&self, me: u64, req: &Request, busy: bool) -> Option<&'static str> {
        if me == self.owner || !self.clients.contains(&self.owner) || !(busy || self.starts > 0) {
            return None;
        }
        match req {
            Request::Stop | Request::Hold => Some("Another TunRay started VPN mode, so only that one can stop it"),
            // The relay connects as the service, which the block may let through.
            Request::Start { .. }
            | Request::SwapServer { .. }
            | Request::SetRouting { .. }
            | Request::SetKillSwitch { .. }
            | Request::DirectTest { .. }
            | Request::DecoyRelay
            | Request::TakeOver { .. } => Some("Another TunRay started VPN mode, so only that one can change it"),
            Request::Hello | Request::Status | Request::Traffic | Request::Lookup { .. } | Request::ResetConnections { .. } => None,
        }
    }

    /// A block that stands without a session belongs to the client that asked for it, like a start. Only for a request
    /// that wasn't refused.
    fn take_block(&mut self, me: u64, req: &Request) {
        if matches!(req, Request::Hold | Request::SetKillSwitch { kill_switch: Some(_) } | Request::TakeOver { kill_switch: Some(_) }) {
            self.owner = me;
        }
    }
}

/// An accepted start, until it has an outcome.
struct Starting;

impl Starting {
    /// `None` for a request that starts nothing or can't be valid, so neither makes its sender the owner.
    fn accept(own: &mut Ownership, me: u64, req: &Request) -> Option<Self> {
        let Request::Start { profile, routing, dns, mtu, probe, interface, fragment, .. } = req else { return None };
        validate_start(profile, routing, dns.as_deref(), *mtu, probe.as_deref(), interface.as_deref()).ok()?;
        vpn_svc::proto::validate_fragment(fragment.clone()).ok()?;
        own.owner = me;
        own.starts += 1;
        Some(Self)
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        ownership().starts -= 1;
    }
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

async fn handle(ctrl: Arc<Controller>, req: Request, stops_seen: u64, admin: bool) -> (bool, Value) {
    let r: Result<Value> = async {
        Ok(match req {
            Request::Hello => serde_json::to_value(Hello { version: PROTOCOL_VERSION, build: env!("CARGO_PKG_VERSION").into(), elevated: ctrl.elevated })?,
            Request::Status => serde_json::to_value(ctrl.status())?,
            Request::Stop => serde_json::to_value(ctrl.stop().await)?,
            Request::Hold => serde_json::to_value(ctrl.hold().await)?,
            Request::TakeOver { kill_switch } => serde_json::to_value(ctrl.take_over(kill_switch, admin, move || STOPS.load(Ordering::SeqCst) != stops_seen).await?)?,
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
        ownership().clients.insert(id);
        Self(ctrl, id)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        ownership().clients.remove(&self.1);
        self.0.client_left();
    }
}

async fn serve_client(ctrl: Arc<Controller>, pipe: Pipe, admin: bool, _permit: tokio::sync::OwnedSemaphorePermit) {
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
        let status = ctrl.status();
        let busy = status.running || status.blocking || status.phase != vpn_svc::proto::Phase::Idle;
        // Decided as the request is read, so a Stop sent right after a Start finds its own client as the owner.
        let (refused, starting) = {
            let mut own = ownership();
            match own.refuse(me, &msg.req, busy) {
                Some(why) => (Some(why), None),
                None => {
                    own.take_block(me, &msg.req);
                    (None, Starting::accept(&mut own, me, &msg.req))
                }
            }
        };
        if let Some(why) = refused {
            tracing::warn!("refused a request from a program that didn't start VPN mode");
            let reply = ServerMessage::Reply { id: msg.id, ok: false, data: json!({ "message": why }) };
            if let Ok(s) = serde_json::to_string(&reply) {
                let _ = tx.send(s).await;
            }
            continue;
        }
        if matches!(msg.req, Request::Stop) {
            STOPS.fetch_add(1, Ordering::SeqCst);
        }
        let stops_seen = STOPS.load(Ordering::SeqCst);
        // Set before starting, since Xray logs while the session comes up.
        if starting.is_some() {
            LOG_OWNER.store(me, Ordering::Relaxed);
        }
        tokio::spawn(async move {
            let _starting = starting;
            let (ok, data) = handle(c, msg.req, stops_seen, admin).await;
            if let Ok(s) = serde_json::to_string(&ServerMessage::Reply { id: msg.id, ok, data }) {
                let _ = tx.send(s).await;
            }
        });
    }
    // At once: a request still under way would keep the rest of this client here, and with it the ownership.
    ownership().clients.remove(&me);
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
                    #[cfg(target_os = "linux")]
                    let admin = uid.is_ok_and(crate::takeover::is_admin);
                    #[cfg(not(target_os = "linux"))]
                    let admin = false;
                    tokio::spawn(serve_client(ctrl.clone(), pipe, admin, permit));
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
                    Ok(permit) => {
                        use std::os::windows::io::AsRawHandle;
                        let admin = crate::takeover::is_admin(connected.as_raw_handle());
                        tokio::spawn(serve_client(ctrl.clone(), connected, admin, permit));
                    }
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

    fn request(v: Value) -> Request {
        serde_json::from_value(v).unwrap()
    }

    fn start(port: u16) -> Request {
        request(json!({ "type": "start", "profile": {
            "id": "x", "name": "x", "address": "203.0.113.5", "port": port,
            "protocol": { "kind": "vless", "id": "11111111-2222-4333-8444-555555555555", "flow": null, "encryption": "none" },
            "transport": { "kind": "tcp", "header": null, "host": null, "path": null },
            "security": { "kind": "none" }, "extra": {}, "group": "" } }))
    }

    fn owned(owner: u64, clients: &[u64]) -> Ownership {
        Ownership { clients: clients.iter().copied().collect(), owner, starts: 0 }
    }

    #[test]
    fn only_the_app_that_started_vpn_mode_changes_it() {
        let changes = [
            request(json!({ "type": "stop" })),
            request(json!({ "type": "hold" })),
            start(443),
            start(0),
            request(json!({ "type": "set_kill_switch", "kill_switch": null })),
            request(json!({ "type": "set_routing", "routing": {} })),
            request(json!({ "type": "direct_test", "addresses": [], "secs": 0 })),
            Request::DecoyRelay,
        ];
        let reads = [json!({ "type": "hello" }), json!({ "type": "status" }), json!({ "type": "traffic" }), json!({ "type": "lookup", "names": [] })].map(request);
        for r in &changes {
            assert!(owned(1, &[1, 2]).refuse(2, r, true).is_some());
            assert!(owned(1, &[1, 2]).refuse(1, r, true).is_none(), "the owner itself");
            assert!(owned(1, &[2]).refuse(2, r, true).is_none(), "an engine that crashed leaves its session and its block to the next one");
            assert!(owned(1, &[1, 2]).refuse(2, r, false).is_none(), "nothing is running or blocked any more");
            assert!(owned(0, &[1, 2]).refuse(2, r, true).is_none(), "nothing was started yet");
            assert!(Ownership { starts: 1, ..owned(1, &[1, 2]) }.refuse(2, r, false).is_some(), "a start under way");
        }
        for r in &reads {
            assert!(owned(1, &[1, 2]).refuse(2, r, true).is_none());
        }
    }

    #[test]
    fn a_block_without_a_session_belongs_to_the_client_that_asked() {
        let on = request(json!({ "type": "set_kill_switch", "kill_switch": { "allow_lan": true } }));
        let off = request(json!({ "type": "set_kill_switch", "kill_switch": null }));
        for ask in [&on, &Request::Hold] {
            // The engine that owned the session crashed, and this is the next one.
            let mut own = owned(1, &[2, 3]);
            assert!(own.refuse(2, ask, true).is_none());
            own.take_block(2, ask);
            for r in [&Request::Stop, &off, &on, &start(443)] {
                assert!(own.refuse(3, r, true).is_some(), "another program");
                assert!(own.refuse(2, r, true).is_none(), "its own Disconnect");
            }
            own.clients.remove(&2);
            for r in [&Request::Stop, &off, &on, &start(443)] {
                assert!(own.refuse(3, r, true).is_none(), "a new engine after a crash or an update");
            }
        }
        let mut own = owned(1, &[1, 2]);
        own.take_block(2, &off);
        assert_eq!(own.owner, 1);
    }

    #[test]
    fn a_start_that_cannot_be_valid_takes_nothing_over() {
        let mut own = owned(1, &[1, 2]);
        assert!(Starting::accept(&mut own, 2, &start(0)).is_none());
        assert!(Starting::accept(&mut own, 2, &Request::Stop).is_none());
        assert_eq!((own.owner, own.starts), (1, 0));
        // Its end is counted in the static one, which this test leaves alone.
        std::mem::forget(Starting::accept(&mut own, 2, &start(443)).unwrap());
        assert_eq!((own.owner, own.starts), (2, 1));
    }
}
