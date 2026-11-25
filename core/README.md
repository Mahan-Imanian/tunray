# core

The engine for vpn-app, written in Rust. It imports server links and subscriptions, tests servers through Xray-core, and opens a verified connection with authenticated local SOCKS5 and HTTP ports.

Status: milestone M1 (proxy mode only). There is no VPN mode (TUN), Windows service or UI wiring yet. See `../docs/plan.md`.

## Layout

- `crates/vpn-core`: the library.
  - `parse`: link and subscription parser. It handles `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`/`hy2://` and `wireguard://`, and plain or base64 subscription lists. It keeps unknown fields, and reports bad lines one by one instead of failing the whole import.
  - `xray::config`: generates Xray configs. The local inbounds listen on loopback only, with random credentials.
  - `xray::core`: pinned cores with SHA-256 checks, staged updates and automatic rollback when the health check fails.
  - `xray::process`: runs Xray as a child process and restarts it with backoff after a crash.
  - `tester`: TCP ping and real delay through Xray, with a concurrency limit, cancellation and progress.
  - `connect`: opens a session that reports connected only after a real request passes through it. Switching servers keeps the current session until the new one is verified.
- `crates/vpnctl`: a command-line front end for the engine.

## Setup

Xray is not committed. Put a pinned build in `cores/<version>/xray.exe`; the expected hashes are in `crates/vpn-core/src/xray/core.rs`. The pinned version is Xray-core 26.11.9.

```
cargo build --release
cargo test
```

## vpnctl

```
vpnctl import <file | url | link> [--proxy http://127.0.0.1:10808] [--append]
vpnctl list
vpnctl test [--ping] [-j 16] [--timeout 6]
vpnctl connect <number | name | fastest> [--port 1080]
vpnctl config <number> [--out file]
vpnctl core
```

Servers are stored in `%LOCALAPPDATA%\vpn-app\profiles.json`, outside the repo. `vpnctl config` masks secrets unless you pass `--out`.

## Known limits

- Hysteria2 links are parsed, but Xray configs aren't generated for them yet; tests report them as unsupported.
- If `vpnctl` is killed with Task Manager or `taskkill /F`, the Xray child can be left running. A Windows Job Object that ties Xray to the service comes in M3.
- With another VPN running (for example Hotspot Shield), TCP ping measures the path to that VPN's adapter, not to the server. Real delay is the number to trust.
