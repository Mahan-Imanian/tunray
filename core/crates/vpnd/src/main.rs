// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

mod listener;

/// Open connections from the app. With none, and no connection to keep up, the engine exits.
static CLIENTS: AtomicUsize = AtomicUsize::new(0);

use anyhow::Result;
use listener::{Conn, Listener, engine_running};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use vpn_core::xray::core::CoreStore;
use vpn_ipc::*;
use vpnd::{Daemon, daemon};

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

async fn serve_client(daemon: Arc<Daemon>, pipe: Conn) {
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
    let client = vpnd::Client::new(daemon, move |line| tx.send(line).is_ok());
    let mut lines = BufReader::new(read).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        client.line(&line);
    }
    drop(client);
    let _ = writer.await;
    CLIENTS.fetch_sub(1, Ordering::SeqCst);
}

/// Files the engine makes hold servers and passwords, so only this user may read them. The installed engine belongs to
/// the group the firewall knows TunRay's programs by, and here it joins for good, so the programs it starts are in it.
#[cfg(unix)]
fn settle_in() {
    // SAFETY: plain calls at the start, before any other thread runs.
    unsafe {
        libc::umask(0o077);
        let group = libc::getegid();
        if group != libc::getgid() && libc::setregid(group, group) != 0 {
            eprintln!("couldn't join TunRay's group: {}", std::io::Error::last_os_error());
        }
    }
}

/// Testing a long list opens hundreds of connections at once. A Mac app may only have 256 files open until it asks for
/// more, and past that every server would look dead.
#[cfg(unix)]
fn allow_many_files() {
    const WANTED: libc::rlim_t = 8192;
    // SAFETY: both calls only use the struct passed to them.
    unsafe {
        let mut l: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut l) != 0 || l.rlim_cur >= WANTED {
            return;
        }
        l.rlim_cur = WANTED.min(l.rlim_max);
        if libc::setrlimit(libc::RLIMIT_NOFILE, &l) != 0 {
            eprintln!("couldn't raise the open file limit: {}", std::io::Error::last_os_error());
        }
    }
}

fn main() -> Result<()> {
    #[cfg(unix)]
    {
        settle_in();
        allow_many_files();
    }
    run()
}

#[tokio::main]
async fn run() -> Result<()> {
    let data = data_dir();
    std::fs::create_dir_all(&data)?;
    tracing_subscriber::fmt().with_env_filter(std::env::var("VPN_LOG").unwrap_or_else(|_| "info".into())).with_ansi(false).with_writer(std::io::stderr).init();
    let name = pipe_name();
    // Run by the system at sign-in after a shutdown that left its proxy pointing at TunRay.
    if std::env::args().any(|a| a == "--restore-proxy") {
        let proxy = daemon::proxy_with_sign_in_restore(vpn_core::sysproxy::SystemProxy::new(data.join("sysproxy.journal.json")));
        match vpn_core::sysproxy::restore_at_sign_in(&proxy, || engine_running(&name)) {
            Ok(true) => tracing::info!("restored the system proxy settings TunRay had changed before the PC shut down"),
            Ok(false) => tracing::info!("nothing to restore, or the engine is running and restores it itself"),
            Err(e) => tracing::warn!("could not restore the system proxy settings: {e:#}"),
        }
        return Ok(());
    }
    let mut listener = match Listener::bind(&name) {
        Ok(l) => l,
        Err(e) => {
            tracing::info!("another vpnd already owns {name}: {e}");
            return Ok(());
        }
    };
    vpn_core::decoy::start();
    let daemon = Daemon::new(data, CoreStore::new(cores_dir()));
    daemon.start_background();
    if let Some(msg) = daemon.recover() {
        tracing::warn!("{msg}");
    }
    tracing::info!("vpnd listening on {name}");
    // An engine left without the app (its window closed or crashed) and with nothing connected
    // only holds memory, so it stops after a minute of that.
    let mut idle_check = tokio::time::interval(std::time::Duration::from_secs(15));
    let mut idle_for = 0u32;
    let ending = listener::asked_to_end();
    tokio::pin!(ending);
    loop {
        tokio::select! {
            _ = daemon.shutdown.cancelled() => break,
            () = &mut ending => break,
            _ = idle_check.tick() => {
                idle_for = if CLIENTS.load(Ordering::SeqCst) == 0 && daemon.is_idle().await { idle_for + 1 } else { 0 };
                if idle_for >= 4 {
                    tracing::info!("no app and no connection for a minute, stopping");
                    break;
                }
            }
            c = listener.accept() => {
                if let Some(c) = c? {
                    tokio::spawn(serve_client(daemon.clone(), c));
                }
            }
        }
    }
    tracing::info!("vpnd stopping, restoring system settings");
    daemon.cleanup().await;
    Ok(())
}
