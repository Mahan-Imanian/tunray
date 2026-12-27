// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

mod backup;
mod daemon;
mod diagnose;
mod diagnostics;
mod resilience;
mod scout;
mod store;
mod subs;
mod vpnsvc;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Open connections from the app. With none, and no connection to keep up, the engine exits.
static CLIENTS: AtomicUsize = AtomicUsize::new(0);

use anyhow::Result;
use daemon::Daemon;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::mpsc;
use vpn_core::xray::core::CoreStore;
use vpn_ipc::*;

fn data_dir() -> PathBuf {
    vpn_core::paths::data_dir()
}

fn cores_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("VPN_CORES") {
        return PathBuf::from(p);
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    [exe_dir.join("cores"), exe_dir.join("../../cores"), PathBuf::from("cores")].into_iter().find(|p| p.exists()).unwrap_or_else(|| exe_dir.join("cores"))
}

async fn handle(daemon: Arc<Daemon>, req: Request) -> (bool, serde_json::Value) {
    let r: Result<serde_json::Value> = async {
        Ok(match req {
            Request::Hello { version } => {
                if version != PROTOCOL_VERSION {
                    anyhow::bail!("The app and the engine are different versions ({version} vs {PROTOCOL_VERSION})");
                }
                daemon.refresh_conflicts().await;
                serde_json::to_value(daemon.snapshot().await)?
            }
            Request::GetState => {
                daemon.refresh_conflicts().await;
                serde_json::to_value(daemon.snapshot().await)?
            }
            Request::Import { source } => serde_json::to_value(daemon.import(source).await?)?,
            Request::DetectApps => serde_json::to_value(daemon::detect_apps().await)?,
            Request::Remove { ids } => {
                daemon.remove(ids).await?;
                serde_json::Value::Null
            }
            Request::Test { ids, kind, concurrency } => {
                daemon.test(ids, kind, concurrency).await?;
                serde_json::Value::Null
            }
            Request::CancelTest => {
                daemon.cancel_test().await;
                serde_json::Value::Null
            }
            Request::SpeedTestCurrent => serde_json::to_value(daemon.speed_test_current().await?)?,
            Request::RemoveFailed => serde_json::to_value(daemon.remove_failed().await?)?,
            Request::Connect { id, auto } => {
                daemon.forget_home();
                if auto {
                    daemon.connect_auto(id).await?
                } else {
                    daemon.connect(id, false).await?
                }
                serde_json::Value::Null
            }
            Request::Disconnect => {
                daemon.forget_home();
                daemon.disconnect().await?;
                serde_json::Value::Null
            }
            Request::SetSystemProxy { enabled } => {
                daemon.set_system_proxy(enabled).await?;
                serde_json::Value::Null
            }
            Request::SetVpnMode { enabled } => {
                daemon.set_vpn_mode(enabled).await?;
                serde_json::Value::Null
            }
            Request::GetSettings => daemon.settings().await,
            Request::SetSettings { settings } => daemon.set_settings(settings).await?,
            Request::GetActivity => serde_json::to_value(daemon.activity())?,
            Request::ListApps => serde_json::to_value(tokio::task::spawn_blocking(vpn_core::netenv::running_apps).await.unwrap_or_default())?,
            Request::ClearActivity => {
                daemon.clear_activity();
                serde_json::Value::Null
            }
            Request::GetLogs => serde_json::to_value(daemon.logs())?,
            Request::SaveDiagnostics => serde_json::json!({ "path": daemon.save_diagnostics().await? }),
            Request::SaveBackup => serde_json::json!({ "path": daemon.save_backup().await? }),
            Request::RestoreBackup { base64, mode, settings } => serde_json::to_value(daemon.restore_backup(base64, mode, settings).await?)?,
            Request::UpdateSubs { ids } => serde_json::to_value(daemon.update_subs(ids).await)?,
            Request::EditSub { id, name, url, auto, user_agent, filter, entry, device_id } => {
                daemon.edit_sub(id, name, url, auto, daemon::SubOptions { user_agent, filter, entry, device_id }).await?;
                serde_json::Value::Null
            }
            Request::RemoveSub { id, servers } => {
                daemon.remove_sub(id, servers).await?;
                serde_json::Value::Null
            }
            Request::RenameServer { id, name } => {
                daemon.rename_server(id, name).await?;
                serde_json::Value::Null
            }
            Request::ExportLinks { ids } => serde_json::to_value(daemon.export_links(ids).await)?,
            Request::ReplaceServer { id, link } => serde_json::json!({ "id": daemon.replace_server(id, link).await? }),
            Request::AddWarp { name, http2, sni, ipv6, opener, stun, wireguard, second, port, address } => {
                serde_json::json!({ "id": daemon.add_warp(name, vpn_core::warp::Options { http2, sni, ipv6, opener, stun, wireguard, second, port, address }.from_old_app()).await? })
            }
            Request::EditWarp { id, http2, sni, ipv6, opener, stun, wireguard, second, port, address } => {
                serde_json::json!({ "id": daemon.edit_warp(id, vpn_core::warp::Options { http2, sni, ipv6, opener, stun, wireguard, second, port, address }.from_old_app()).await? })
            }
            Request::ScanWarp { id } => {
                daemon.scan_warp(id).await?;
                serde_json::Value::Null
            }
            Request::CancelWarpScan => {
                daemon.cancel_warp_scan();
                serde_json::Value::Null
            }
            Request::NewWarpIp => serde_json::to_value(daemon.new_warp_ip().await?)?,
            Request::SetServerAuth { id, username, password } => {
                daemon.set_server_auth(id, username, password).await?;
                serde_json::Value::Null
            }
            Request::CertFingerprint { id } => daemon.cert_fingerprint(id).await?,
            Request::ScanCleanIps { id } => serde_json::to_value(daemon.scan_clean_ips(id).await?)?,
            Request::CancelCleanScan => {
                daemon.cancel_clean_scan();
                serde_json::Value::Null
            }
            Request::UseCleanIp { id, ip } => serde_json::json!({ "id": daemon.use_clean_ip(id, ip).await? }),
            Request::CheckServices { id } => serde_json::to_value(daemon.check_services(id).await?)?,
            Request::PinCertificate { id, sha256 } => {
                daemon.pin_certificate(id, sha256).await?;
                serde_json::Value::Null
            }
            Request::ClearLogs => {
                daemon.clear_logs();
                serde_json::Value::Null
            }
            Request::DirectTest { id, minutes } => serde_json::json!({ "addresses": daemon.direct_test(id, minutes).await? }),
            Request::Shutdown => {
                daemon.shutdown.cancel();
                serde_json::Value::Null
            }
            // Answered in serve_client, which knows the connection.
            Request::WatchTraffic { .. } => serde_json::Value::Null,
        })
    }
    .await;
    match r {
        Ok(v) => (true, v),
        Err(e) => (false, serde_json::json!({ "message": format!("{e:#}") })),
    }
}

async fn serve_client(daemon: Arc<Daemon>, pipe: NamedPipeServer) {
    CLIENTS.fetch_add(1, Ordering::SeqCst);
    let (read, mut write) = tokio::io::split(pipe);
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if write.write_all(line.as_bytes()).await.is_err() || write.write_all(b"\n").await.is_err() {
                break;
            }
        }
    });
    let mut events = daemon.events.subscribe();
    let ev_tx = tx.clone();
    // Traffic goes only to connections that asked for it.
    let watching = Arc::new(AtomicBool::new(false));
    let wants_traffic = watching.clone();
    let forward = tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(Event::Traffic { .. }) if !wants_traffic.load(Ordering::SeqCst) => {}
                Ok(event) => {
                    if let Ok(s) = serde_json::to_string(&ServerMessage::Push { event: Box::new(event) })
                        && ev_tx.send(s).is_err()
                    {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<ClientMessage>(&line) else { continue };
        if let Request::WatchTraffic { on } = msg.req
            && watching.swap(on, Ordering::SeqCst) != on
        {
            daemon.watch_traffic(on);
        }
        let d = daemon.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let (ok, data) = handle(d, msg.req).await;
            if let Ok(s) = serde_json::to_string(&ServerMessage::Reply { id: msg.id, ok, data }) {
                let _ = tx.send(s);
            }
        });
    }
    forward.abort();
    if watching.swap(false, Ordering::SeqCst) {
        daemon.watch_traffic(false);
    }
    drop(tx);
    let _ = writer.await;
    CLIENTS.fetch_sub(1, Ordering::SeqCst);
}

/// Only this user and SYSTEM may open the pipe. The default would let other accounts read state, including the
/// local proxy password. The SID is named rather than OW because an elevated engine's pipe is owned by Administrators.
fn pipe_attrs() -> Option<vpn_svc::secure::SecurityAttributes> {
    let sid = vpn_ipc::win::current_user_sid()?;
    vpn_svc::secure::SecurityAttributes::from_sddl(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})")).ok()
}

fn create_pipe(name: &str, first: bool, attrs: Option<&vpn_svc::secure::SecurityAttributes>) -> std::io::Result<NamedPipeServer> {
    let mut o = ServerOptions::new();
    o.first_pipe_instance(first).reject_remote_clients(true);
    match attrs {
        // SAFETY: the attributes outlive the call, and CreateNamedPipeW copies the descriptor.
        Some(a) => unsafe { o.create_with_security_attributes_raw(name, a.as_ptr() as *mut _) },
        None => o.create(name),
    }
}

/// Whether an engine for this user already listens on the pipe.
fn engine_running(name: &str) -> bool {
    match tokio::net::windows::named_pipe::ClientOptions::new().open(name) {
        Ok(_) => true,
        // ERROR_PIPE_BUSY: it's there, with every instance taken.
        Err(e) => e.raw_os_error() == Some(231),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let data = data_dir();
    std::fs::create_dir_all(&data)?;
    tracing_subscriber::fmt().with_env_filter(std::env::var("VPN_LOG").unwrap_or_else(|_| "info".into())).with_ansi(false).with_writer(std::io::stderr).init();
    let name = pipe_name();
    // Run by Windows at sign-in after a shutdown that left the Windows proxy pointing at TunRay.
    if std::env::args().any(|a| a == "--restore-proxy") {
        let proxy = daemon::proxy_with_sign_in_restore(vpn_core::sysproxy::SystemProxy::new(data.join("sysproxy.journal.json")));
        match vpn_core::sysproxy::restore_at_sign_in(&proxy, || engine_running(&name)) {
            Ok(true) => tracing::info!("restored the Windows proxy settings TunRay had changed before the PC shut down"),
            Ok(false) => tracing::info!("nothing to restore, or the engine is running and restores it itself"),
            Err(e) => tracing::warn!("could not restore the Windows proxy settings: {e:#}"),
        }
        return Ok(());
    }
    let attrs = pipe_attrs();
    let first = match create_pipe(&name, true, attrs.as_ref()) {
        Ok(p) => p,
        Err(e) => {
            tracing::info!("another vpnd already owns {name}: {e}");
            return Ok(());
        }
    };
    let daemon = Daemon::new(data, CoreStore::new(cores_dir()));
    daemon.start_background();
    if let Some(msg) = daemon.recover() {
        tracing::warn!("{msg}");
    }
    tracing::info!("vpnd listening on {name}");
    let mut server = first;
    // An engine left without the app (its window closed or crashed) and with nothing connected
    // only holds memory, so it stops after a minute of that.
    let mut idle_check = tokio::time::interval(std::time::Duration::from_secs(15));
    let mut idle_for = 0u32;
    loop {
        tokio::select! {
            _ = daemon.shutdown.cancelled() => break,
            _ = tokio::signal::ctrl_c() => break,
            _ = idle_check.tick() => {
                idle_for = if CLIENTS.load(Ordering::SeqCst) == 0 && daemon.is_idle().await { idle_for + 1 } else { 0 };
                if idle_for >= 4 {
                    tracing::info!("no app and no connection for a minute, stopping");
                    break;
                }
            }
            r = server.connect() => {
                if r.is_err() {
                    continue;
                }
                let connected = server;
                server = create_pipe(&name, false, attrs.as_ref())?;
                tokio::spawn(serve_client(daemon.clone(), connected));
            }
        }
    }
    tracing::info!("vpnd stopping, restoring system settings");
    daemon.cleanup().await;
    Ok(())
}
