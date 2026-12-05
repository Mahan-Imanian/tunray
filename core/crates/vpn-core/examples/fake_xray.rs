// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! A stand-in for `xray run -config stdin:` used by the startup tests. It reads the config from stdin and acts
//! out the `fake` object in it, so a test can reproduce how Xray behaves on a slow or broken start:
//!
//! - `retries`: how many TUN "Interface configuration failed" lines to print before going on (default 0)
//! - `interval_ms`: the pause before each of those lines (default 1000, Xray's own retry sleep)
//! - `say`: one more line to print to stdout before the end state
//! - `say_stderr`: the same for stderr, where Wintun writes
//! - `then`: "listen" opens the first inbound's port, "hang" waits without listening, "exit" quits with code 23

use std::io::{Read, Write};
use std::time::Duration;

fn main() {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).expect("config on stdin");
    let cfg: serde_json::Value = serde_json::from_str(&raw).expect("config is JSON");
    let fake = &cfg["fake"];
    let retries = fake["retries"].as_u64().unwrap_or(0);
    let interval = Duration::from_millis(fake["interval_ms"].as_u64().unwrap_or(1000));
    let port = cfg["inbounds"][0]["port"].as_u64().unwrap_or(0) as u16;
    let mut out = std::io::stdout();
    for attempt in 1..=retries {
        std::thread::sleep(interval);
        let _ = writeln!(out, "2026/12/05 00:00:00.000000 [Error] proxy/tun: Interface configuration failed, retrying attempt {attempt}/15 > Element not found.");
        let _ = out.flush();
    }
    if let Some(line) = fake["say"].as_str() {
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
    if let Some(line) = fake["say_stderr"].as_str() {
        let _ = writeln!(std::io::stderr(), "{line}");
    }
    match fake["then"].as_str().unwrap_or("listen") {
        "exit" => std::process::exit(23),
        "hang" => loop {
            std::thread::sleep(Duration::from_secs(60));
        },
        _ => {
            let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("bind");
            for conn in listener.incoming() {
                drop(conn);
            }
        }
    }
}
