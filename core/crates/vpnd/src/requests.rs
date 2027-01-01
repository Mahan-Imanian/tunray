// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Answers the app's requests. The same ones reach it on every platform.

use std::sync::Arc;

use anyhow::Result;
use vpn_ipc::{PROTOCOL_VERSION, Request};

use crate::daemon::{self, Daemon};

pub async fn handle(daemon: Arc<Daemon>, req: Request) -> (bool, serde_json::Value) {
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
            Request::Import { source, group } => serde_json::to_value(daemon.import(source, group).await?)?,
            Request::CreateGroup { name } => serde_json::json!({ "name": daemon.create_group(name).await? }),
            Request::RenameGroup { name, to } => {
                daemon.rename_group(name, to).await?;
                serde_json::Value::Null
            }
            Request::RemoveGroup { name } => {
                daemon.remove_group(name).await?;
                serde_json::Value::Null
            }
            Request::MoveServers { ids, group } => serde_json::json!({ "name": daemon.move_servers(ids, group).await? }),
            Request::DetectApps => serde_json::to_value(daemon::detect_apps().await)?,
            Request::Remove { ids } => {
                daemon.remove(ids).await?;
                serde_json::Value::Null
            }
            Request::Test { ids, kind, concurrency } => {
                daemon.test(ids, kind, concurrency).await?;
                serde_json::Value::Null
            }
            Request::CancelTest { group } => {
                match group {
                    Some(g) => daemon.cancel_group_test(&g).await,
                    None => daemon.cancel_test().await,
                }
                serde_json::Value::Null
            }
            Request::SpeedTestCurrent => serde_json::to_value(daemon.speed_test_current().await?)?,
            Request::CheckInternet => {
                let probe = daemon.probe_url().await;
                serde_json::json!({ "answers": crate::diagnose::answers(&probe).await })
            }
            Request::RemoveFailed => serde_json::to_value(daemon.remove_failed().await?)?,
            Request::Connect { id, auto } => {
                daemon.forget_home();
                daemon.user_connects().await;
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
            Request::CheckRelease { from, current } => serde_json::to_value(daemon.check_release(&from, &current).await?)?,
            Request::DownloadRelease { from, version, sha256 } => serde_json::json!({ "path": daemon.download_release(&from, &version, &sha256).await? }),
            Request::SaveBackup => serde_json::json!({ "path": daemon.save_backup().await? }),
            Request::RestoreBackup { base64, mode, settings } => serde_json::to_value(daemon.restore_backup(base64, mode, settings).await?)?,
            Request::UpdateSubs { ids } => serde_json::to_value(daemon.update_subs(ids).await)?,
            Request::EditSub { id, name, url, auto, user_agent, filter, entry, device_id } => {
                daemon.edit_sub(id, name, url, auto, daemon::SubOptions { user_agent, filter, entry, device_id }).await?;
                serde_json::Value::Null
            }
            Request::SetEntry { ids, entry, always } => {
                daemon.set_entry(ids, entry, always).await?;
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
            Request::AddWarp { name, http2, sni, ipv6, opener, stun, decoy, wireguard, second, port, address } => {
                serde_json::json!({ "id": daemon.add_warp(name, vpn_core::warp::Options { http2, sni, ipv6, opener, stun, decoy, wireguard, second, port, address }.from_old_app()).await? })
            }
            Request::EditWarp { id, http2, sni, ipv6, opener, stun, decoy, wireguard, second, port, address } => {
                serde_json::json!({ "id": daemon.edit_warp(id, vpn_core::warp::Options { http2, sni, ipv6, opener, stun, decoy, wireguard, second, port, address }.from_old_app()).await? })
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
