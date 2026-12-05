# Xray startup behaviour (evidence XR-001 to XR-007)

Collected 2026-12-05 for the reliability audit of the report "Shadowsocks server, VPN mode: Xray did not open port 64067 within 8000 ms".

Code read first: `core/crates/vpn-core/src/xray/process.rs` (`free_ports`, `start_waiting`, `port_open`) and `core/crates/vpn-core/src/xray/config.rs` (`assemble`, `inbound_pair`, `tun_config`).

## Setup

| Item | Value |
| --- | --- |
| Binary | `D:\tunray\core\cores\26.11.9\xray.exe` (wintun.dll alongside; no geosite.dat or geoip.dat) |
| `xray version` | `Xray 26.11.9 (Xray, Penetrates Everything.) 676eaf6 (go1.27.3 windows/amd64)` |
| SHA256 | `1ca7a2cf61ba2c5d20b21a80d405b57933939751081cb289f07bd8ddf7cc3185`, equal to `PINNED` in `xray/core.rs`. `D:\trbench\server-xray.exe` has the same hash. |
| Shadowsocks server | `D:\trbench\server-xray.exe run -c D:\trbench\server.json` (loopback 127.0.0.1:21001-21020, aes-128-gcm). Started and stopped by XR-001. A SOCKS5 CONNECT through the client to a local HTTP server returned the expected body (`chainProbe: ok`). |
| Machine | Windows 11 Pro 10.0.26300, not elevated (`IsInRole(Administrator)` = False), Node v24.12.0 |
| TCP dynamic port range | start 1024, 64511 ports (`netsh int ipv4 show dynamicport tcp`). Not the Windows default 49152-65535. Excluded TCP: 13508, 50000-50059. |
| Pre-existing xray.exe | PID 8256 (started 08:22:44, not by these scripts). Left alone; every script checks that no other xray.exe survives it (`leftover []` in every run). |

Harness: `scripts/xray-lib.cjs` spawns `xray run -config stdin:` with piped stdin/stdout/stderr, writes the config and closes stdin, like `start_waiting` + `start`. Readiness is polled like `port_open`: a new connect to 127.0.0.1:port every 2 ms, each with a 25 ms timeout. Times are ms from just before `spawn()`. Note: Node's `spawn()` blocks the event loop for about 217 ms (XR-001b), so no connect attempt is made in that window; this does not affect any number below because Xray prints nothing before ~245 ms.

Raw output for every experiment is in `xray-raw/` (JSON with timestamped stdout/stderr chunks, plus console logs).

## Results

| ID | Script | What | Expected | Measured |
| --- | --- | --- | --- | --- |
| XR-001 | `xr-001-baseline.cjs` | App-mode shape (socks + http on 127.0.0.1 with password auth, ss outbound to 127.0.0.1:21001, direct, block), loglevel warning, 20 runs after 1 warm-up | Port opens well under 8 s | socks accepting at min 249.9 / median 254.4 / max 277.5 ms. Xray's first stdout byte to socks accepting: min 3.7 / median 3.9 / max 4.6 ms. No early exits, 0 stderr chunks. |
| XR-001b | `xr-001b-spawn-split.cjs` | Where the ~250 ms goes, 10 runs each | - | `spawn()` call itself: median 218.1 ms (`version`), 216.9 ms (`run`). First stdout byte: median 248.2 ms (`version`), 246.4 ms (`run`). So ~217 ms is process creation, ~30 ms Go start, ~4 ms config to listening. |
| XR-002a | `xr-002-port-race.cjs` | Another process (node) listens on 127.0.0.1:socksPort before Xray starts | Xray fails | Xray exits code 4294967295 (-1) at 256.8 ms. Error on **stdout**: `Failed to start: app/proxyman/inbound: failed to listen TCP on 4679 > ... bind: Only one usage of each socket address ... is normally permitted.` Connect to 127.0.0.1:socksPort succeeded at 235.7 ms (the other process answered), **before** Xray exited: false ready. |
| XR-002b | same | node listens on 0.0.0.0:socksPort | Xray fails | Xray does **not** fail: binds 127.0.0.1:socksPort alongside, logs `started`, still running at 3 s. Connect succeeded at 223 ms (may have been answered by the other process before Xray listened). |
| XR-002c | same | .NET `TcpListener` on 127.0.0.1:socksPort | Xray fails | Same as 002a: exit -1 at 281.3 ms, error on stdout, connect succeeded at 255.4 ms (false ready). |
| XR-002d | same | .NET `TcpListener` on 0.0.0.0:socksPort | Xray fails | Same as 002b: Xray started and kept running. |
| XR-002e | same | node listens on 127.0.0.1:httpPort, socks port free | Xray fails | Exit -1 at 266.3 ms (`failed to listen TCP on 13299`), stdout. Connect to the socks port succeeded at 262.8 ms, before exit: false ready even though the socks port itself was free. |
| XR-002f | same | A connected outgoing socket whose local end is 127.0.0.1:socksPort (no listener) | Unsure | Xray exits -1 at 255.8 ms with the same bind error. Connect never succeeded (no false ready). |
| XR-002g | same | UDP socket on 127.0.0.1:socksPort (socks has `udp: true`) | Unsure | Xray started and kept running; no conflict at startup. |
| XR-003 | `xr-003-port-reuse.cjs` | 1000 iterations: close-then-rebind same port; two consecutive `free_ports(2)` calls | Some reuse | Same port handed out again: 0/1000. Consecutive `free_ports(2)` overlap: 0/1000; overlap with the previous iteration: 0/1000. Next port = previous + 1 in 996/1000 pairs (sequential allocation). 2000 distinct ports, range 36965-64430. Other runs today got ports as low as 4464-7344, so the allocator wraps through the 1024-65535 range. |
| XR-004a | `xr-004-tun-nonadmin.cjs` | Same config plus `tun` inbound last (as `tun_config` does), name `TunRay-audit-test`, gateway 10.255.254.1/30, mtu 1500, no routing table, no WFP | Adapter creation fails | Exit -1 at 264.2 ms, stdout: `Failed to start: app/proxyman/inbound: failed to start proxy > Access is denied.` socks and http were **listening first** (log at 254.3 ms; our connect accepted at 255 ms), then the error at 258.3 ms. stderr carried Wintun lines: `Failed to create private namespace: Access is denied.` and `Failed to take device installation mutex: Access is denied.` (2-3 chunks per run). No new or removed adapters, no route changes (Get-NetAdapter -IncludeHidden and Get-NetRoute diffed before/after). |
| XR-004b | same | 004a plus `autoSystemRoutingTable: ["192.0.2.0/30"]` and `autoOutboundsInterface: "auto"` | Same | Same: socks accepted at 251.7 ms, Xray exit -1 at 259.4 ms, `Access is denied.`, no adapter or route change. |
| XR-004c | same | 004b with the tun inbound listed **first** | Same | socks never opened; exit -1 at 264.7 ms, `Access is denied.`; no adapter or route change. |
| XR-005a | `xr-005-malformed.cjs` | Truncated JSON | Fast exit | Exit 23 at 256.3 ms, stdout `... failed to read config file > unexpected EOF` |
| XR-005b | same | Unknown inbound protocol `sockz` | Fast exit | Exit 23 at 269.3 ms, stdout `... unknown config id: sockz` |
| XR-005c | same | socks inbound port 0 | Fast exit | **No exit.** Logs `started`, still running at 5 s; socks inbound never listens (XR-005j at info level: only the http port is listened on). |
| XR-005d | same | socks inbound port 70000 | Fast exit | **No exit.** Port wraps: XR-005j shows `listening tcp on 127.0.0.1:4464` (70000 - 65536). Port 65536 wraps to 0 and fails: exit -1, `port 0 is not allowed for listening on TCP`. |
| XR-005e | same | No `outbounds` key | Fast exit | No exit; socks accepting at 249.2 ms; running at 5 s. |
| XR-005f | same | Empty stdin | Fast exit | Exit 23 at 248.6 ms, stdout `... failed to read config file > EOF` |
| XR-005g | same | Unknown outbound protocol `shadowsockz` | Fast exit | Exit 23 at 252.3 ms, stdout `... unknown config id: shadowsockz` |
| XR-005h | same | stdin left open, nothing written, 8 s | Waits | Running at 8 s with only the banner and `Reading config: &{Name:stdin: ...}` printed. |
| XR-005i | same | Valid config written, stdin **not closed**, polled 8 s | Waits | Socks never opened in 8 s; Xray still running; same two lines printed. Xray needs EOF on stdin to start. |
| XR-006 | `xr-001-baseline.cjs` | Normal start at warning, info, debug | - | Everything goes to **stdout**; stderr was empty in all 30+ normal starts. warning: banner, `Reading config` (printed as [Info] even at warning), the Shadowsocks deprecation warning, `core: Xray 26.11.9 started`. info adds `listening tcp on 127.0.0.1:<port>` per inbound and a `Connection closed immediately, likely health check connection` line for the readiness probe. debug adds `Logger started` and `creating stream worker on ...`. Time to socks at info over 10 runs: min 250.1 / median 254.8 / max 266.9 ms (XR-001: 254.4 median at warning). |
| XR-007 | `xr-001-baseline.cjs` | Routing rules `geosite:cn` + `geoip:private` (3 runs) and `geoip:private` alone (3 runs) | Slower start or failure | No .dat files sit next to the pinned xray.exe (none found under AppData, Program Files or D:\ to depth 5 either). Every run exits 23 at ~254 ms: `failed to open geosite.dat > GetFileAttributesEx D:\tunray\core\cores\26.11.9\geosite.dat: The system cannot find the file specified.` (and the same for geoip.dat). Timing with geo files: not run, because no geo files exist on this machine and downloading was out of scope. Plain domain/IP rules of similar size: min 251.1 / median 258.6 / max 273.4 ms over 10 runs. TunRay's Rust code has no `geosite`/`geoip` references (grep over `core/crates/vpn-core/src`). |

Not run: XR-004 as an administrator or as SYSTEM (the context the installed service uses), because the rules for this audit forbid creating a TUN adapter or changing routes on this machine. Not run: the real `TUN_ROUTES` /2 blocks and `autoSystemWfpBlockLeak`, for the same reason.

## Conclusions

### Measured facts

1. With the pinned core, the App-mode socks port accepts connections about 250 ms after process creation starts; ~217 ms of that is `CreateProcess` for the 34.9 MB exe, and config-to-listening is about 4 ms. The 8 s budget in `port_open` is about 30 times the observed worst case (277.5 ms).
2. Xray writes its own log and fatal `Failed to start:` errors to stdout. stderr was empty in every normal start and every non-TUN failure; in TUN runs it carried only Wintun's `Access is denied.` lines (XR-004, XR-008).
3. Exit codes: config-parse/build errors exit 23; failures while starting inbounds (port in use, TUN `Access is denied.`) exit 4294967295 (-1). Both happen within ~5-15 ms of the first log line.
4. A port held by another listener on 127.0.0.1 makes Xray exit; a listener on 0.0.0.0 does not (Xray binds 127.0.0.1 alongside it); an outgoing connection holding 127.0.0.1:port also makes Xray exit.
5. When another process listens on the chosen port, a TCP connect to it succeeds before Xray has exited (XR-002a, c, e). When the http port is taken, the socks port still accepts briefly before Xray exits.
6. Inbound start order is **not** config order (XR-008, which supersedes the 3 runs of XR-004). With TunRay's order (socks, http, tun), socks was listening before the TUN failure in 30/40 runs and never listened in 10/40. When it did, it accepted for 3.5-11.8 ms before Xray exited.
7. On this machine, `bind(127.0.0.1:0)` hands out sequential ports (996/1000 were previous + 1) and never returned the just-closed port in 1000 tries. The TCP dynamic range here is 1024-65535.
8. Xray keeps running without ever opening the expected socks port in three measured cases: socks `port: 0` (inbound silently has no listener), stdin not closed after the config is written, and nothing written to stdin at all.

### Inference (not measured)

- The reported message comes from the timeout branch of `port_open`, which fires only if Xray is still running and nothing accepts on the socks port for 8 s. Every failure mode measured that makes Xray exit does so within ~270 ms and would show "Xray stopped while starting" (or a false ready) instead, not this timeout. Of the measured cases, only "Xray running but socks never listening" matches: port 0, stdin never reaching EOF, or something not reproducible here (for example the TUN start blocking for a long time when run as SYSTEM, which XR-004 could not test). Because tagged inbounds start in map order (XR-008), the TUN inbound starts before the socks inbound in about 1 run in 4 with TunRay's config (10/40 measured). If, as SYSTEM, the TUN start blocks (for example on the Wintun device installation mutex seen on stderr in XR-004/008) instead of failing, socks would not be listening in those runs, Xray would stay alive, and `port_open` would time out with exactly the reported message. That blocking was not reproduced here (needs elevation).
- The check-then-bind race in `free_ports` is real (XR-002) but rare on a machine like this one (XR-003: sequential allocation, no reuse in 1000 tries). When it does hit, the likely outcomes are a fast exit or a false "ready" from another process answering on the port, not an 8 s timeout. On machines where the dynamic range is the default 49152-65535 or where many sockets churn, collision odds would be higher; that was not measured.
- Because errors go to stdout, any code that only reads stderr for the failure reason would miss them; `pipe_logs` reads both, so TunRay should have them in its log events.
- The false-ready window (XR-002a/c/e, XR-004a/b) means `wait_port_or_exit` can return Ok for an Xray that exits a few ms later; the user would then see a later, different failure.

## XR-008: inbound start order, statistically

Script: `scripts/xr-008-start-order.cjs`. Raw: `xray-raw/xr-008-start-order.json`, `xray-raw/xr-008-console.txt`.

Config as XR-004b (non-admin TUN that must fail; no WFP; routing table only 192.0.2.0/30), loglevel debug, freedom outbound, all inbounds tagged. Per run: three fresh ports from `free_ports`-style picks, a connect poll on each local port every 2 ms (25 ms timeout) that counts only if it succeeds while Xray is still running, and the order of `listening tcp on 127.0.0.1:<port>` lines before `Failed to start`. An adapter check ran after every run (never found one); adapters and routes were diffed before and after the whole batch: no new or removed adapters, no new or removed routes. Every run exited 4294967295 (-1) with `failed to start proxy > Access is denied.` on stdout.

| Variant | Config order | Runs | socks accepted before exit | http accepted before exit | in-extra accepted | Listen order before failure (count) |
| --- | --- | --- | --- | --- | --- | --- |
| XR-008a | in-socks, in-http, in-tun (TunRay's order) | 40 | 30/40 | 35/40 | - | socks>http 30, http only 5, none 5 |
| XR-008b | in-tun, in-socks, in-http | 20 | 2/20 | 6/20 | - | none 14, http only 4, socks>http 2 |
| XR-008c | in-socks, in-http, in-extra, in-tun | 40 | 26/40 | 29/40 | 34/40 | socks>http>extra 26, extra only 5, http>extra 3, none 6 |

Timings (ms from just before `spawn()`), min / median / max:

| Variant | socks accept | http accept | Xray exit | socks accept to exit |
| --- | --- | --- | --- | --- |
| XR-008a | 250.5 / 262.5 / 523.7 (n=30) | 250.6 / 262.6 / 523.8 (n=35) | 38.7 / 269 / 534.5 | 3.5 / 7.9 / 11.8 |
| XR-008b | 37.2 / 39.7 / 42.2 (n=2) | 35.6 / 38.2 / 42.9 (n=6) | 39.2 / 44.4 / 366.2 | 6.4 / 6.6 / 6.8 |
| XR-008c | 33.8 / 36.3 / 58.9 (n=26) | 33.9 / 36.4 / 59.0 (n=29) | 38.4 / 41.5 / 68.1 | 2.8 / 6.9 / 14.3 |

The absolute times dropped from ~260 ms to ~40 ms partway through XR-008a and stayed there; `spawn()` itself got faster (cause not investigated). The gaps between accept and exit are unaffected.

The end-of-run check listed xray.exe PID 3724 as not pre-existing. It was started at 08:45:19 by `D:\tunray-audit-scratch\target\release\pipetest.exe` (another job, parent PID 2268), not by this script, and was left alone.

stderr in these runs held only Wintun lines (`Failed to create private namespace: Access is denied.`, `Failed to take device installation mutex: Access is denied.`).

### Measured facts

- Start order is not config order. In every variant, each of the observed orders is a rotation of the config order (socks>http>tun, http>tun>socks, tun>socks>http for XR-008a); no other permutation appeared in 100 runs (for example, http never listened before socks when both listened).
- With TunRay's order, the TUN inbound started before socks in 10/40 runs (http only 5, none 5). In those runs socks never accepted.
- When socks did listen before the TUN failure, it accepted connections for 2.8-14.3 ms before Xray exited (56 runs across XR-008a/b/c).

### Source (Xray-core tag v26.11.9)

- `app/proxyman/inbound/inbound.go`: the manager keeps tagged handlers in a map (`taggedHandlers   map[string]inbound.Handler`) and untagged ones in a slice. `Manager.Start` sets `m.running = true`, then runs `for _, handler := range m.taggedHandlers {` and only afterwards ranges over `m.untaggedHandlers`. It returns on the first error.
- `AddHandler` calls `handler.Start()` immediately only `if m.running`. During config load the manager is not running yet.
- `core/xray.go`: `addInboundHandlers` loops over `config.Inbound` in slice order from `initInstanceWithConfig`, called by `New` ("The instance is not started at this point."). `Instance.Start` later ranges over `s.features`, and the inbound manager's `Start` starts the handlers.
- So for tagged inbounds, start order is Go map iteration order, which the language leaves unspecified. Untagged inbounds would start in config order, after all tagged ones.

### Inference (not measured)

- The rotation-only pattern and the counts match how Go's small maps iterate in the Go 1.27 runtime that built this Xray: a random start slot in an 8-slot group, then a wrap-around in insertion order. With 3 entries that predicts the first entry starts first 6/8 of the time and each other one 1/8: 30/5/5 expected for 40 runs, 30/5/5 observed (XR-008a); 15/2.5/2.5 expected for XR-008b, 14/4/2 observed; 25/5/5/5 expected for XR-008c, 26/3/5/6 observed. I did not read the Go runtime source to confirm this.
- For TunRay: in about 1 VPN-mode connect in 4, the TUN inbound starts before the socks inbound. If the TUN start fails, Xray exits and `port_open` reports "Xray stopped while starting". If it blocks (not reproducible without elevation), socks never listens and `port_open` times out with the reported message. In the other ~3 in 4, a failing TUN start leaves a 3-14 ms window where socks accepts and `port_open` can report ready for an Xray about to exit.
- Removing the `tag` from in-socks and in-http would not help: untagged handlers start after all tagged ones. Leaving in-tun untagged (and keeping socks/http tagged) would make the TUN start last every time, but `tun_config`'s routing rule matches `inboundTag: ["in-tun"]`, so that would need another way to route TUN DNS. Not tested.
