// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! `vpnctl svc`: talks to the VPN-mode service pipe.

use anyhow::{Result, bail};
use clap::Subcommand;
use vpn_core::Profile;
use vpn_svc::client::Client;
use vpn_svc::proto::{KillOptions, Request};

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
        #[arg(long, help = "Block traffic outside the tunnel until `svc stop`, also if VPN mode drops")]
        kill_switch: bool,
        #[arg(long, requires = "kill_switch", help = "With --kill-switch, let local network traffic through")]
        allow_lan: bool,
        #[arg(long, help = "Keep the pipe open and print the service's events until this is stopped. The kill switch ends 30 s after the last client leaves")]
        hold: bool,
    },
    /// Look server names up from the service, as it does while the kill switch blocks Windows' own lookups
    Lookup { names: Vec<String> },
    /// Turn VPN mode off
    Stop,
}

pub async fn run(cmd: SvcCmd, any_owner: bool, pick: impl FnOnce(&str) -> Result<Profile>) -> Result<()> {
    let mut hold = false;
    let req = match cmd {
        SvcCmd::Hello => Request::Hello,
        SvcCmd::Status => Request::Status,
        SvcCmd::Stop => Request::Stop,
        SvcCmd::Lookup { names } => Request::Lookup { names },
        SvcCmd::Start { target, dns, mtu, interface, quick, kill_switch, allow_lan, hold: h } => {
            hold = h;
            let kill_switch = kill_switch.then_some(KillOptions { allow_lan });
            Request::Start { profile: Box::new(pick(&target)?), routing: Default::default(), dns, mtu, probe: None, interface, quick, check_first: !quick, kill_switch, fragment: None }
        }
    };
    let mut client = Client::connect(!any_owner).await?;
    let print = |m: &vpn_svc::proto::Event| eprintln!("{}", serde_json::to_string(m).unwrap_or_default());
    let reply = client.request(req, |m| print(&m)).await?;
    if !reply.ok {
        bail!("{}", reply.data["message"].as_str().unwrap_or("the service refused the request"));
    }
    println!("{}", serde_json::to_string_pretty(&reply.data)?);
    if hold {
        eprintln!("holding the pipe open; stop this to let the service know the client is gone");
        while let Ok(m) = client.next().await {
            if let vpn_svc::proto::ServerMessage::Push { event } = m {
                print(&event);
            }
        }
    }
    Ok(())
}
