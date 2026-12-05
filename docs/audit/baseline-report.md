# TunRay reliability audit: baseline report

Written before any production code changed. Everything below was run or read on 5 December 2026.

## 1. Baseline state

| Item | Value |
|---|---|
| Repository | `D:\tunray`, branch `main` |
| Commit | `54286e684c94eb92912c12d273873fe37818024d` ("readme: add reasons to switch") |
| Working tree | clean before the audit (`git status --porcelain` printed nothing) |
| Version | 0.2.7 (`core/Cargo.toml`, `ui/src-tauri/Cargo.toml`) |
| Rust | rustc 1.100.0 (0ef1bc386 2026-11-09), cargo 1.100.0 |
| Node | v24.12.0, npm 11.6.2. TypeScript 7.0.2, Vite 8.3.8, oxlint 1.95.0, React 19.3.1, @tauri-apps/api 2.12.5 |
| Windows | Windows 11 Pro, `ver` = 10.0.26300.9974 |
| Privileges | Not elevated (`net session` fails). TunRaySvc is installed and stopped (exit code 1077, never started since boot). Interactive users may start it (its SDDL grants `RP` to `IU`), but the audit did not start it |
| Pinned cores | Xray 26.11.9 and OpenVPN 2.6.23 in `core/cores/` |
| Network | This PC's own VPN connection stayed up and untouched |

Raw output of every check is in `docs/audit/baseline/`.

## 2. Existing checks

| Check | Where | Result | Evidence |
|---|---|---|---|
| `cargo fmt --all -- --check` | core | pass (exit 0) | `baseline/fmt.txt` |
| `cargo clippy --workspace --all-targets -- -D warnings` | core | pass (exit 0, no warnings) | `baseline/clippy.txt` |
| `cargo test --workspace` | core | pass: 146 passed, 0 failed, 3 ignored | `baseline/test.txt` |
| `cargo clippy -- -D warnings` | ui/src-tauri | pass (exit 0) | `baseline/shell-clippy.txt` |
| `npx tsc -b` | ui | pass (exit 0) | `baseline/ui-tsc.txt` |
| `npx oxlint src` | ui | pass (exit 0), 19 warnings, 0 errors | `baseline/ui-oxlint.txt` |
| `npx vite build` | ui | pass (exit 0), 1 warning: one 615 kB chunk over the 500 kB hint | `baseline/ui-vite.txt` |

The runs left no tracked or untracked changes outside `docs/audit/`. They rewrote ignored build output (`ui/dist/`, tsbuildinfo files in `node_modules/.tmp`).

## 3. Architecture

See `architecture.md`: the crates and processes, the three modes, the Xray lifecycle, the connect state machine,
OpenVPN, routes, DNS, the system proxy, recovery, imports, subscriptions, the tester, rules, the installer, the
updater and diagnostics, with a feature inventory, a traceability matrix and 24 risks found by reading the code.

## 4. The reported bug: "Xray did not open port 64067 within 8000 ms"

Report: a Shadowsocks server marked Working (about 160 ms), remote port 2083, VPN mode. Connecting fails with
"Xray did not open port 64067 within 8000 ms".

### 4.1 Code path (read)

1. VPN mode: `tunrayd` sends Start to `tunray-svc`. The service picks two loopback ports with `free_ports(2)`
   (`vpn-svc/src/vpn.rs:509`). `free_ports` binds `127.0.0.1:0`, reads the port and closes the socket at once
   (`vpn-core/src/xray/process.rs:191-194`), so the port is free only at that moment (check, then use).
2. The config has three inbounds: `in-socks`, `in-http` and `in-tun` (`xray/config.rs:311-334`).
3. `Supervisor::start` writes the config to an Xray process that is waiting on stdin and polls a TCP connect to the
   SOCKS port for 8 s (`process.rs:243-250`, `process.rs:139-164`). 64067 was this SOCKS port. It is a local port on
   the PC, not the server's port 2083.
4. "did not open port" means Xray was still running after 8 s without listening. If it had exited, the message
   would be "Xray stopped while starting".
5. On a failed start the service runs `xray run -test` to explain it (`vpn.rs:550-556`). Xray's `-test` exits
   before it starts any inbound, so it can't see a TUN problem. The original error is returned unchanged.

### 4.2 Xray 26.11.9 source (read on GitHub, tag v26.11.9)

- `proxy/tun/handler.go`: the Wintun adapter is created in `Handler.Start`, not when the config loads.
- `app/proxyman/inbound/inbound.go`: `Manager.Start` starts the tagged inbounds one by one, holding a lock, by
  ranging over a Go map. Go map order is random, so `in-tun` starts before `in-socks` in some runs and after it in
  others.
- `proxy/tun/tun_windows.go`, `WindowsTun.Start`: when setting the adapter's address, routes, metric or DNS fails
  with `ERROR_NOT_FOUND` (the adapter isn't ready yet), it logs "Interface configuration failed, retrying attempt
  N/15" at Error level, sleeps 1 s and tries again, up to 15 times.
- `main/run.go`: if starting fails, Xray prints "Failed to start: ..." on stdout and exits.

So when `in-tun` happens to start first and Windows takes more than about 8 s to ready the new adapter, Xray is
healthy and still setting up, but its SOCKS port isn't open yet, and TunRay gives up at 8 s with exactly the
reported message. When `in-socks` happens to start first, the same PC connects. That fits a server that tests as
Working (the test doesn't use a TUN) and a failure that isn't every time.

### 4.3 What TunRay does with Xray's own output (read and run)

`pipe_logs` forwards Xray's lines to a broadcast channel (`process.rs:196-209`). During `Supervisor::start` nobody
is subscribed yet: the service subscribes `log_tun_lines` only after start returns (`vpn.rs:558`, `vpn.rs:931-943`)
and `tunrayd` subscribes after the connect is accepted (`daemon.rs:1318`). A broadcast send with no receiver is
dropped. So the "retrying attempt N/15" lines, and any "Failed to start" reason, are lost in exactly the runs that
fail. The user and the logs see only the port number. Suite cases VPN-002 and VPN-003 show this on the baseline.

### 4.4 Reproduction status

- **Not reproduced on the reporting user's setup.** The real server isn't available here, and VPN mode wasn't run:
  the PC isn't elevated, starting the installed service would use the user's install, and a VPN-mode run here
  routes this PC's traffic, which must stay up.
- **Simulated:** `examples/fake_xray.rs` acts out Xray's TUN retries, 10 of them 1 s apart, and then listens. On
  the baseline, `Supervisor::start` fails after 8022 ms with "Xray did not open port 46726 within 8000 ms", the
  same message as the report (VPN-001). This is a simulation that shows the mechanism, not a reproduction of the
  user's case.

## 5. Executable suite on the baseline

`docs/audit/test-suite.md` lists the cases. Output: `baseline/suite.txt`.

| ID | Result on baseline | What happened |
|---|---|---|
| VPN-001 | FAIL | "Xray did not open port 46726 within 8000 ms" after 8022 ms while the fake core was still in its TUN retries |
| VPN-002 | FAIL | Error was only "Xray stopped while starting (exit code: 23)". Xray's bind error was lost |
| VPN-003 | FAIL | Error was only "Xray did not open port 46727 within 8000 ms". Xray's "unable to set routes" line was lost |
| VPN-004 | pass | Gave up at 8 s |
| VPN-005 | FAIL | Another app listening on the chosen port was taken as Xray being ready: `Supervisor::start` returned Ok while Xray itself failed to bind |
| VPN-006 | pass | Real Xray started normally |
| VPN-007 | pass | No access-log text in the error, because no Xray text reaches the error at all |
| VPN-008 | pass | A killed Xray was restarted with a new PID and its port answered again |

## 6. Summary

- **Works:** all existing checks. Normal Xray start, restart after a crash, port picking that avoids a taken API
  port (existing unit test).
- **Fails (confirmed by an executable case):** a slow TUN setup is failed at 8 s (VPN-001, simulated). Xray's own
  error text is lost on a failed start (VPN-002, VPN-003). A port that another app grabbed after TunRay picked it is
  treated as Xray's (VPN-005, real Xray).
- **Intermittent:** whether VPN-001 bites in VPN mode depends on Go's random map order inside Xray, so the same PC
  can fail one connect and pass the next. Read in Xray's source, not observed live.
- **Unverified here:** VPN mode itself, OpenVPN, the installer and updater, anything that needs the service or
  admin rights, the user's real server. The 24 code-reading risks in `architecture.md` are unconfirmed unless
  `evidence/risk-verification.md` says otherwise.
