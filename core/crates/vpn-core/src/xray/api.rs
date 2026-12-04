// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Xray's routing API, reached with Xray's own `api` command on the core's loopback port.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

use super::process::hide_window;

/// Replaces every routing rule of a running core in one step. Connections already open keep their route, new ones
/// follow the new rules.
pub async fn set_rules(bin: &std::path::Path, port: u16, rules: &[Value]) -> Result<()> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(["api", "adrules", "-s", &format!("127.0.0.1:{port}"), "-t", "3", "stdin:"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    hide_window(&mut cmd);
    let mut child = cmd.spawn().context("Xray couldn't be started to change the rules")?;
    let body = serde_json::to_vec(&json!({ "routing": { "rules": rules } }))?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    stdin.write_all(&body).await?;
    drop(stdin);
    let out = tokio::time::timeout(Duration::from_secs(6), child.wait_with_output()).await.context("Xray didn't take the new rules in time")??;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // The command exits 0 even when it couldn't reach the core, and then prints why.
    if !out.status.success() || text.to_ascii_lowercase().contains("failed") {
        bail!("Xray didn't take the new rules: {}", text.trim());
    }
    Ok(())
}
