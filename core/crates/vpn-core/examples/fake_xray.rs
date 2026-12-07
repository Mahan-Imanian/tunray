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
//! - `delay_ms`: a pause before the end state
//! - `listen_ms`: with "listen", quit with code 23 after listening this long, like a crash mid-session
//! - `once_file`: a path. The run that finds it missing creates it. Later runs, such as the supervisor's restarts,
//!   use the keys of `after` in place of these (a null drops one).

use std::io::{Read, Write};
use std::time::Duration;

fn main() {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).expect("config on stdin");
    let cfg: serde_json::Value = serde_json::from_str(&raw).expect("config is JSON");
    let mut fake = cfg["fake"].clone();
    if let Some(marker) = fake["once_file"].as_str().map(str::to_string) {
        if std::path::Path::new(&marker).exists() {
            if let (Some(base), Some(after)) = (fake.as_object().cloned(), fake["after"].as_object()) {
                let mut merged = base;
                for (k, v) in after {
                    if v.is_null() {
                        merged.remove(k);
                    } else {
                        merged.insert(k.clone(), v.clone());
                    }
                }
                fake = serde_json::Value::Object(merged);
            }
        } else {
            let _ = std::fs::write(&marker, b"started");
        }
    }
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
    let then = fake["then"].as_str().unwrap_or("listen");
    if let Some(ms) = fake["delay_ms"].as_u64() {
        std::thread::sleep(Duration::from_millis(ms));
    }
    match then {
        "exit" => std::process::exit(23),
        "hang" => loop {
            std::thread::sleep(Duration::from_secs(60));
        },
        _ => {
            let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("bind");
            if let Some(ms) = fake["listen_ms"].as_u64() {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(ms));
                    std::process::exit(23);
                });
            }
            for conn in listener.incoming() {
                drop(conn);
            }
        }
    }
}
