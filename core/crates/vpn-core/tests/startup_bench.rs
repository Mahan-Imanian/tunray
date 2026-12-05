// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Start-time measurement for the real core, run on demand:
//! `cargo test -p vpn-core --release --test startup_bench -- --ignored --nocapture`

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;
use vpn_core::xray::core::CoreStore;
use vpn_core::xray::process::{Supervisor, SupervisorOptions, free_ports};

fn real_xray() -> Option<PathBuf> {
    CoreStore::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cores")).active_binary().ok().map(|(_, b)| b)
}

#[tokio::test]
#[ignore]
async fn bench_supervisor_start() {
    let Some(bin) = real_xray() else {
        eprintln!("skipping: no pinned Xray core");
        return;
    };
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..31 {
        let port = free_ports(1).unwrap()[0];
        let config = json!({
            "log": { "loglevel": "warning" },
            "inbounds": [{ "tag": "in-socks", "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "auth": "noauth" } }],
            "outbounds": [{ "protocol": "freedom" }],
        });
        let t0 = Instant::now();
        let s = Supervisor::start(bin.clone(), config, SupervisorOptions { ready_port: Some(port), ..Default::default() }).await.unwrap();
        times.push(t0.elapsed());
        s.stop().await;
        // Lets the spare processes refill, as between real connects.
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    // The first start pays for creating the spares.
    times.remove(0);
    times.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let n = times.len();
    println!("supervisor start over {n} runs: min {:.1} ms, median {:.1} ms, p90 {:.1} ms, max {:.1} ms", ms(times[0]), ms(times[n / 2]), ms(times[n * 9 / 10]), ms(times[n - 1]));
}
