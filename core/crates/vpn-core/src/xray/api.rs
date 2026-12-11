// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Xray's API, reached with Xray's own `api` command through a password-protected local port of that core.
//!
//! The API can add and remove servers and ports, and VPN mode's Xray runs as SYSTEM, so it never listens by itself:
//! any program on the PC could use it then. It's reachable only through the "in-ctl" port, whose password exists in
//! the memory of the process that started Xray.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

use super::config::Ctl;
use super::process::hide_window;

/// Where the command asks to go. Xray's router sends everything from "in-ctl" to the API, so the address is never
/// dialled. It's from a documentation range (RFC 5737), since Go ignores a proxy for loopback addresses.
const API_ADDRESS: &str = "192.0.2.54:1";

/// One API command. Windows takes a few hundred ms to start a process, so a command that has to follow another is
/// started along with it and waits for its body.
pub struct Call {
    child: tokio::process::Child,
}

impl Call {
    fn start(bin: &Path, ctl: &Ctl, args: &[&str]) -> Result<Self> {
        let (name, rest) = args.split_first().context("no command")?;
        let mut cmd = tokio::process::Command::new(bin);
        // Its own time limit starts before it reads its body, so it has to outlast the wait for one.
        cmd.args(["api", name, "-s", API_ADDRESS, "-t", "15"])
            .args(rest)
            .env("HTTPS_PROXY", format!("http://{}:{}@127.0.0.1:{}", ctl.creds.user, ctl.creds.pass, ctl.port))
            .env("NO_PROXY", "")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        hide_window(&mut cmd);
        Ok(Self { child: cmd.spawn().context("Xray couldn't be started to change the connection")? })
    }

    async fn finish(mut self, body: Option<Value>) -> Result<()> {
        let mut stdin = self.child.stdin.take().context("no stdin")?;
        if let Some(body) = body {
            stdin.write_all(&serde_json::to_vec(&body)?).await?;
        }
        drop(stdin);
        let out = tokio::time::timeout(Duration::from_secs(6), self.child.wait_with_output()).await.context("Xray didn't take the change in time")??;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        // The command exits 0 even when it couldn't reach the core, and then prints why.
        if !out.status.success() || text.to_ascii_lowercase().contains("failed") {
            bail!("Xray didn't take the change: {}", text.trim());
        }
        Ok(())
    }

    pub fn rules(bin: &Path, ctl: &Ctl) -> Result<Self> {
        Self::start(bin, ctl, &["adrules", "stdin:"])
    }

    /// Replaces every routing rule in one step. Connections already open keep their route, new ones follow the new
    /// rules.
    pub async fn set_rules(self, rules: &[Value]) -> Result<()> {
        self.finish(Some(json!({ "routing": { "rules": rules } }))).await
    }

    pub fn inbounds(bin: &Path, ctl: &Ctl) -> Result<Self> {
        Self::start(bin, ctl, &["adi", "stdin:"])
    }

    pub async fn add_inbounds(self, inbounds: &[&Value]) -> Result<()> {
        self.finish(Some(json!({ "inbounds": inbounds }))).await
    }
}

pub async fn set_rules(bin: &Path, ctl: &Ctl, rules: &[Value]) -> Result<()> {
    Call::rules(bin, ctl)?.set_rules(rules).await
}

pub async fn add_outbound(bin: &Path, ctl: &Ctl, outbound: &Value) -> Result<()> {
    Call::start(bin, ctl, &["ado", "stdin:"])?.finish(Some(json!({ "outbounds": [outbound] }))).await
}

/// Open connections through it carry on until they end.
pub async fn remove_outbound(bin: &Path, ctl: &Ctl, tag: &str) -> Result<()> {
    Call::start(bin, ctl, &["rmo", tag])?.finish(None).await
}

/// The ports close. Open connections through them carry on until they end.
pub async fn remove_inbounds(bin: &Path, ctl: &Ctl, tags: &[&str]) -> Result<()> {
    Call::start(bin, ctl, &[&["rmi"], tags].concat())?.finish(None).await
}
