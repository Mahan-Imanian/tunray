// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! `vpnctl direct-test`: the Settings switch of the same name, through the running engine.

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use vpn_ipc::{ClientMessage, Request, ServerMessage, Snapshot};

#[derive(Subcommand)]
pub enum DirectCmd {
    /// Show whether a direct test is on
    Status,
    /// Let apps reach one server outside VPN mode for a few minutes
    On {
        #[arg(help = "The server's name as TunRay shows it, or its id")]
        server: String,
        #[arg(long, default_value_t = 10, help = "Minutes until it ends by itself, up to 15")]
        minutes: u32,
    },
    /// End it now
    Off,
}

/// The running engine, which has to belong to this user.
#[cfg(windows)]
async fn engine() -> Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    let pipe = tokio::net::windows::named_pipe::ClientOptions::new().open(vpn_ipc::pipe_name()).context("TunRay isn't running")?;
    if !vpn_ipc::win::pipe_server_is_same_user(&pipe) {
        bail!("The engine's pipe belongs to another user, so it was not trusted");
    }
    Ok(pipe)
}

#[cfg(unix)]
async fn engine() -> Result<tokio::net::UnixStream> {
    let socket = tokio::net::UnixStream::connect(vpn_ipc::pipe_name()).await.context("TunRay isn't running")?;
    if !socket.peer_cred().is_ok_and(|p| p.uid() == vpn_ipc::user_id()) {
        bail!("The engine's socket belongs to another user, so it was not trusted");
    }
    Ok(socket)
}

/// One request on its own connection.
async fn ask(req: Request) -> Result<Value> {
    let pipe = engine().await?;
    let (read, mut write) = tokio::io::split(pipe);
    write.write_all(format!("{}\n", serde_json::to_string(&ClientMessage { id: 1, req })?).as_bytes()).await?;
    let mut lines = BufReader::new(read).lines();
    while let Some(line) = lines.next_line().await? {
        if let Ok(ServerMessage::Reply { id: 1, ok, data }) = serde_json::from_str(&line) {
            if !ok {
                bail!("{}", data["message"].as_str().unwrap_or("TunRay refused the request"));
            }
            return Ok(data);
        }
    }
    bail!("TunRay closed the connection")
}

async fn state() -> Result<Snapshot> {
    Ok(serde_json::from_value(ask(Request::GetState).await?)?)
}

/// The one server with this id or name. Names can repeat, and a guess could open the wrong one.
fn find<'a>(servers: &'a [vpn_ipc::ServerView], wanted: &str) -> Result<&'a vpn_ipc::ServerView> {
    let found: Vec<_> = servers.iter().filter(|s| s.id == wanted || s.name.trim().eq_ignore_ascii_case(wanted.trim())).collect();
    match found[..] {
        [one] => Ok(one),
        [] => bail!("No server in TunRay is called “{wanted}”"),
        _ => bail!("{} servers are called “{wanted}”. Use the id: {}", found.len(), found.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

pub async fn run(cmd: DirectCmd) -> Result<()> {
    match cmd {
        DirectCmd::Status => {}
        DirectCmd::Off => drop(ask(Request::DirectTest { id: None, minutes: None }).await?),
        DirectCmd::On { server, minutes } => {
            let id = find(&state().await?.servers, &server)?.id.clone();
            ask(Request::DirectTest { id: Some(id), minutes: Some(minutes) }).await?;
        }
    }
    let s = state().await?;
    match s.conn.direct_test {
        Some(d) => {
            let name = s.servers.iter().find(|x| x.id == d.id).map_or(d.id.as_str(), |x| x.name.as_str());
            println!("on: {name}, {} s left", d.until.saturating_sub(vpn_ipc::now_ms()) / 1000);
        }
        None => println!("off"),
    }
    Ok(())
}
