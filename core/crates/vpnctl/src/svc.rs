// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! `vpnctl svc`: talks to the VPN-mode service pipe.

use anyhow::{Result, bail};
use clap::Subcommand;
use vpn_core::Profile;
use vpn_svc::client::Client;
use vpn_svc::proto::Request;

#[derive(Subcommand)]
pub enum SvcCmd {
    /// Ask the service for its version
    Hello,
    /// Show whether VPN mode is on
    Status,
    /// Turn VPN mode on with a server by number or name (default routing rules)
    Start {
        target: String,
        #[arg(long, help = "DNS address for the VPN adapter, for example 1.1.1.1")]
        dns: Option<String>,
        #[arg(long)]
        mtu: Option<u16>,
        #[arg(long, help = "Send the tunnel through this adapter, for example another VPN's")]
        interface: Option<String>,
        #[arg(long, help = "Report success once the adapter is up and check right after")]
        quick: bool,
    },
    /// Turn VPN mode off
    Stop,
}

pub async fn run(cmd: SvcCmd, any_owner: bool, pick: impl FnOnce(&str) -> Result<Profile>) -> Result<()> {
    let req = match cmd {
        SvcCmd::Hello => Request::Hello,
        SvcCmd::Status => Request::Status,
        SvcCmd::Stop => Request::Stop,
        SvcCmd::Start { target, dns, mtu, interface, quick } => {
            Request::Start { profile: Box::new(pick(&target)?), routing: Default::default(), dns, mtu, probe: None, interface, quick, check_first: !quick }
        }
    };
    let mut client = Client::connect(!any_owner).await?;
    let reply = client.request(req, |m| eprintln!("{}", serde_json::to_string(&m).unwrap_or_default())).await?;
    if !reply.ok {
        bail!("{}", reply.data["message"].as_str().unwrap_or("the service refused the request"));
    }
    println!("{}", serde_json::to_string_pretty(&reply.data)?);
    Ok(())
}
