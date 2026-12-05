# TunRay architecture map

Scope: the Rust engine in `core/crates/`, the Tauri shell in `ui/src-tauri/`, and the NSIS hooks, as of commit 54286e6 on `main`. Every statement below cites the file and line it was read from. Paths are relative to the repository root. Nothing was built, run or tested to write this; it is a reading of the source only.

Not run: `cargo test`, `npm`, the app, the service or any VPN, because this audit was read-only and other jobs were using the build directories.

## 1. Processes and crates

| Process / crate | Binary | Runs as | Role |
|---|---|---|---|
| `ui/src-tauri` | `TunRay.exe` | the signed-in user | Window, tray, notifications, updater. Talks to the engine over the per-user pipe. |
| `core/crates/vpnd` | `tunrayd.exe` | the signed-in user, not elevated | The engine: server list, tests, subscriptions, App ports and Whole PC modes, health checks, and the client of the service for VPN mode. |
| `core/crates/vpn-svc` | `tunray-svc.exe` | LocalSystem service `TunRaySvc` | VPN mode: Xray with a TUN inbound, or OpenVPN, on a Wintun adapter; connection resets. |
| `core/crates/vpn-core` | library | (linked into all) | Models, parsers, Xray config building, Xray process control, tester, routing, system proxy, journal, network environment. |
| `core/crates/vpn-ipc` | library | (linked into all) | Engine pipe protocol types and the pipe name. |
| `core/crates/vpnctl` | `vpnctl` | developer | CLI for import, list, test, connect, config checks, a live VPN-mode test (`tuntest`) and raw service calls. |

`vpn-core` module list: `core/crates/vpn-core/src/lib.rs:4-18`. `vpn-svc` library exports only `proto`, `client`, `scm`, `secure`, plus the service and pipe names: `core/crates/vpn-svc/src/lib.rs:6-17`.

### 1.1 How they talk

```
TunRay.exe (Tauri)  --JSON lines over \\.\pipe\tunray.<USERNAME>-->  tunrayd.exe (vpnd)
                                                                       |
                                                                       | JSON lines over \\.\pipe\tunray.svc
                                                                       v
                                                                  tunray-svc.exe (SYSTEM)
                                                                       |
                                       xray.exe (stdin config) <------+------> openvpn.exe
tunrayd.exe also runs its own xray.exe children for App ports, Whole PC and tests.
```

**Engine pipe (UI to vpnd).**
- Name: `\\.\pipe\tunray.` plus `%USERNAME%` with non-alphanumerics replaced by `_` (`core/crates/vpn-ipc/src/lib.rs:11-14`).
- Protocol version constant 1 (`core/crates/vpn-ipc/src/lib.rs:9`). Requests are a tagged enum (`lib.rs:48-121`), replies and pushes are an untagged `ServerMessage` (`lib.rs:377-382`), each request carries an `id` (`lib.rs:384-388`). Push events: State, TestResult, TestFinished, Notice, Log, Activity, Health (`lib.rs:327-375`).
- Server: `vpnd` creates the first instance with `first_pipe_instance(true)`; if that fails it assumes another engine owns the pipe and exits (`core/crates/vpnd/src/main.rs:197-203`). The DACL is SYSTEM plus the current user SID (`main.rs:175-178`), remote clients are rejected (`main.rs:182`).
- Each client gets a writer task, an event forwarder and a reader; every request is handled in its own spawned task (`main.rs:127-171`, spawn at `main.rs:158-165`). Request dispatch is `handle` (`main.rs:38-125`). `Hello` checks the protocol version (`main.rs:41-47`).
- The engine exits after about a minute with no client and nothing running: 15 s tick, 4 idle ticks (`main.rs:213-224`), with idle defined at `core/crates/vpnd/src/daemon.rs:696-699`. On exit it calls `cleanup` (`main.rs:236-237`, `daemon.rs:2643-2654`).

**Tauri shell side.**
- `open_pipe` tries the pipe for up to 240 x 25 ms, starts `tunrayd.exe` once if the pipe is missing, and refuses a pipe whose server process is another user (`ui/src-tauri/src/main.rs:147-165`, user check `core/crates/vpn-ipc/src/win.rs:55-72`).
- `run` keeps one connection, routes replies by `id` to waiting oneshots and re-emits pushes to the web view as `vpnd-event`; on disconnect all pending calls fail and it reconnects after 300 ms (`ui/src-tauri/src/main.rs:167-217`).
- The web page calls the `rpc` Tauri command with a 120 s timeout (`main.rs:298-321`); the page sends `hello` with the protocol version first (`ui/src/app/useEngine.ts:70`).
- Closing the window asks the engine for its phase with an 800 ms timeout; if On or Connecting the window hides to the tray, otherwise the app quits and sends `shutdown` to the engine (`main.rs:425-444`, `quit` at `main.rs:404-417`).

**Service pipe (vpnd to vpn-svc).**
- Name `\\.\pipe\tunray.svc` (`core/crates/vpn-svc/src/lib.rs:17`). DACL: SYSTEM, Administrators and owner full; interactive users may read and write but not create instances (`core/crates/vpn-svc/src/secure.rs:18-20`).
- Requests: Hello, Start, Stop, Status, SetRouting, ResetConnections, with `deny_unknown_fields` (`core/crates/vpn-svc/src/proto.rs:44-82`). Input checks: `validate_profile`, `validate_routing`, `validate_start`, `validate_reset` (`proto.rs:189-312`). Lines are capped at 256 KiB (`proto.rs:19`, reader `proto.rs:317-339`).
- Server: up to 8 clients (`core/crates/vpn-svc/src/server.rs:19`, `server.rs:150-153`); each request runs in its own task (`server.rs:109-124`). Xray log lines go only to the client that sent the last Start (`server.rs:21-23`, `server.rs:78-80`, `server.rs:116-119`). Stop requests are counted when read so a Start that was overtaken can see it (`server.rs:25-27`, `server.rs:111-114`, `server.rs:50`).
- Client (`vpn_svc::client::Client`): opens with limited rights, retries `ERROR_PIPE_BUSY` 20 x 50 ms, and with `require_admin_owner` refuses a pipe not owned by SYSTEM or Administrators (`core/crates/vpn-svc/src/client.rs:46-67`).
- `vpnd` wraps it in `SvcLink`: one task owns the pipe, matches replies by id and forwards pushes; when the pipe closes it fails waiting calls and synthesises a `Status` event with an error (`core/crates/vpnd/src/vpnsvc.rs:18-55`). The daemon caches one link and reconnects; if the pipe is missing it queries the service manager, starts a stopped service, and retries 40 x 250 ms (`daemon.rs:2023-2053`). Events from the link are each handled in a new spawned task (`daemon.rs:2055-2064`).

**Service lifecycle.** `tunray-svc` strips `XRAY*` environment variables at start (`core/crates/vpn-svc/src/main.rs:24-30`), then runs under the service dispatcher (`main.rs:41`, `core/crates/vpn-svc/src/service.rs:69-95`). The data folder `%ProgramData%\TunRay` is created with a SYSTEM/Administrators-only ACL, and a folder that already exists but is not admin-owned, or is a reparse point, is moved aside (`secure.rs:99-154`). Install requires the exe under Program Files (`core/crates/vpn-svc/src/install.rs:41-44`), sets AutoStart (`install.rs:51`), restart-on-failure 5 s and 30 s (`install.rs:70-76`), and lets interactive users start it via `sc sdset` (`install.rs:77-85`). `vpnd` can query and start it (`core/crates/vpn-svc/src/scm.rs:37-69`).

## 2. The three modes

The mode is chosen by `Settings.vpn_mode` and `want_system_proxy` (`daemon.rs:97-125`, `daemon.rs:375`). New installs default to VPN mode (`daemon.rs:148-149`). The diagnostics report names them "VPN mode", "Whole PC (Windows proxy)" and "App ports" (`daemon.rs:1785-1791`).

### 2.1 App ports

- **Who launches Xray:** `vpnd`, through `connect::open_on` / `start_on` / `switch_on` (`core/crates/vpn-core/src/connect.rs:100-175`), called from `Daemon::connect` (`daemon.rs:1243-1386`).
- **Ports:** fixed SOCKS 10880 and HTTP 10881 by default (`daemon.rs:136-138`). `local_for` checks whether either is busy by binding `127.0.0.1`; on a first connect, if either is busy both are replaced by `free_ports(2)` and the swap is remembered in `port_fallback` so later switches keep it (`daemon.rs:2375-2400`). Each core also gets a routing API port from `free_port_except` (`connect.rs:45-47`, `core/crates/vpn-core/src/xray/process.rs:187-189`). `free_ports` binds `127.0.0.1:0` n times and returns the ports after dropping the listeners (`process.rs:191-194`).
- **Inbounds:** `in-socks` (with sniffing) and `in-http`, password-protected unless `local_auth` is off, listening on `0.0.0.0` only with `allow_lan` (`core/crates/vpn-core/src/xray/config.rs:42-50`, `config.rs:194-207`). The local password is persisted in `local-auth.json` (`daemon.rs:448-455`).
- **Readiness:** `Supervisor::start` waits for the SOCKS port with `wait_port_or_exit` and 8 s (`process.rs:245-250`). `port_open` starts a 25 ms connect attempt every 2 ms and stops early if Xray exits (`process.rs:139-164`). Then `verify_retry` sends the probe through SOCKS up to 3 times with a 6.5 s timeout each (`connect.rs:50`, `connect.rs:61-79`, `connect.rs:112`).
- **Quick start:** if the server passed a real test within 30 minutes, the old session stops first and the new core starts without the check (up to 4 tries with `ports_free` polling), and `check_unverified` runs the check afterwards (`daemon.rs:258-270`, `daemon.rs:1250-1269`, `daemon.rs:1356-1359`, `daemon.rs:1399-1436`).
- **Switch:** `switch_on` proves the new server on spare ports, stops the old core, then retakes the fixed ports up to 4 times, keeping the trial session if that fails (`connect.rs:151-175`).

### 2.2 Whole PC (Windows system proxy)

- Same Xray process as App ports, plus a third inbound `in-system` (`mixed`, no auth, sniffing) on `system_port` (`config.rs:249-252`).
- `system_port` is picked once per engine run with `free_ports(1)` and reused across switches (`daemon.rs:382-383`, `daemon.rs:2401-2408`).
- `apply_system_proxy` points the Windows proxy at that port with the user's bypass list, or restores it (`daemon.rs:1147-1160`). It runs after every successful proxy connect (`daemon.rs:1347`) and when the bypass list changes (`daemon.rs:1927-1929`). Turning the switch on with a live session that has no system port reconnects it (`daemon.rs:1485-1498`).
- See section 6.4 for the registry journal.

### 2.3 VPN mode (service plus Wintun TUN)

- **Who launches Xray:** `tunray-svc`, in `Controller::start_tun` (`core/crates/vpn-svc/src/vpn.rs:474-584`) through the same `Supervisor` (`vpn.rs:550`), with `max_restarts: 3` (`vpn.rs:550`). The core is copied from the install folder to `%ProgramData%\TunRay\bin\<version>` and hash-checked there, as is `wintun.dll` (`vpn.rs:436-454`, `vpn.rs:136-145`, `core/crates/vpn-core/src/xray/core.rs:89-106`).
- **vpnd side:** `Daemon::connect` hands off to `connect_vpn` when VPN mode is on and the service is not "missing" (`daemon.rs:1205-1209`). `connect_vpn` builds a `Start` request (profile with the OpenVPN password unprotected, routing, DNS, probe, optional interface, `quick` when a fresh test result exists) (`daemon.rs:2191-2225`), may retry through or around another VPN (`daemon.rs:2226-2238`), and on success records `inner.vpn` and phase On (`daemon.rs:2254-2285`). A proxy session that was running stays up until VPN mode succeeds and is kept if it fails (`daemon.rs:2189-2190`, `daemon.rs:2286-2311`).
- **Ports:** the service picks its own loopback SOCKS/HTTP pair with `free_ports(2)` and random credentials (`vpn.rs:509-510`) and an API port with `free_port_except` (`vpn.rs:519`). These ports are only used for the service's own check and rule changes.
- **Adapter and routes:** TUN inbound named `TunRay` with four /2 routes per family, WFP leak blocking of DNS unless chaining, and a gateway inside a free /30 (`config.rs:265-266`, `config.rs:311-334`, subnet picker `core/crates/vpn-core/src/netenv.rs:186-191`). LAN and loopback ranges go direct (`config.rs:307`, `config.rs:350-363`).
- **Readiness:** `wait_port_or_exit` on the service's SOCKS port (8 s, via `Supervisor::start`), then either `wait_adapter` (quick start, adapter up within 15 s) or `verify`, which races the probe through SOCKS (3 tries, 8 s) against a plain request through the adapter (4 tries, 500 ms apart, 6 s each) (`vpn.rs:559-583`, `vpn.rs:770-798`, `vpn.rs:899-920`, `vpn.rs:967-987`). A quick or fronted start runs the full check after going live and stops the session with `QUICK_CHECK_FAILED` if it misses (`vpn.rs:274-279`, `vpn.rs:329-357`).
- **Rejected double start:** if an up adapter named `TunRay` already exists, Start fails (`vpn.rs:487-490`).

### 2.4 What happens to Xray stdout and stderr

- Every Xray child is spawned with stdin, stdout and stderr piped (`process.rs:75-85`). The config is written to stdin and stdin closed (`process.rs:118-128`).
- `pipe_logs` spawns one task per stream that reads lines and `send`s `CoreEvent::Log` on the supervisor's broadcast channel (capacity 512); send errors (no receiver) are ignored, so the pipes are always drained while a `Supervisor` owns the child (`process.rs:196-209`, `process.rs:238`, `process.rs:244`, restart path `process.rs:288`).
- Subscribers in `vpnd`: `watch_session`, subscribed in `connect` right after the session is accepted (`daemon.rs:1318`, `daemon.rs:1346`, loop `daemon.rs:1112-1145`). It turns lines into access-log activity and the log view via `on_core_line` (`daemon.rs:1500-1555`), skips lagged messages, and handles GaveUp and restart notices. Lines emitted before the subscription (during `Supervisor::start` and the verify step) go to no receiver and are dropped.
- Subscribers in `vpn-svc`: `log_tun_lines` copies adapter-related lines into `svc.log` for the first 30 s (`vpn.rs:931-943`, called at `vpn.rs:558`); `monitor`, created only after `bring_up` returns, forwards lines as `Event::Log` and handles GaveUp (`vpn.rs:271-272`, `vpn.rs:382-416`). `vpnd` receives them through `SvcLink` and feeds the same `on_core_line` (`daemon.rs:2102-2104`).
- Children that are not owned by a `Supervisor` are not drained: the tester's multi-server Xray (`core/crates/vpn-core/src/tester.rs:345`, config loglevel `error` at `config.rs:422`) and `bound_proxy` (loglevel `none`, `process.rs:172-183`). See risk R6.

## 3. Xray process lifecycle

- **Spare processes:** a static list `SPARES` keeps up to two `xray run -config stdin:` processes already started and waiting for a config (`process.rs:87-90`). `take_spare` drops spares that exited or belong to another binary path, then pops one (`process.rs:92-97`). `prewarm` tops the list back up in a `spawn_blocking` loop (`process.rs:99-116`) and is called after every `spawn` (`process.rs:123`) and at engine start (`daemon.rs:1651-1654`). The service shares the same code, so it also keeps spares once it has started a core.
- **Job object:** a process-wide Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; every spawned Xray is assigned to it, so children die with the engine or the service (`process.rs:32-61`, `process.rs:80-83`). OpenVPN joins the same job via `contain` (`process.rs:63-72`, `core/crates/vpn-svc/src/ovpn.rs:309`). Children also have `kill_on_drop(true)` (`process.rs:77`).
- **Supervisor restart loop:** after the first start succeeds, a task waits on the child; on exit it records the time, gives up after more than `max_restarts` exits within `window` (defaults 5 in 60 s, `process.rs:224-234`), else sends `Exited { restarting: true }`, backs off 200 ms x 2^(n-1) capped at 2^5, respawns with the current config, waits for the ready port (result ignored), and sends Started (`process.rs:260-305`). A spawn failure sends GaveUp (`process.rs:297-300`).
- **Stop and cancel:** `stop` cancels the token and awaits the task, which kills the child (`process.rs:323-326`, `process.rs:266-270`). A supervisor dropped without `stop` still cancels through a `DropGuard` (`process.rs:216-218`, `process.rs:306`). In `vpnd`, a user cancel or disconnect cancels the token that wraps the running connect task (`daemon.rs:403`, `daemon.rs:1194`, `daemon.rs:1455`, `daemon.rs:2066-2074`), so half-started sessions are dropped. In the service, a new Start or a Stop cancels the running start (`vpn.rs:229-239`, `vpn.rs:318-319`) and `bring_up` is raced against that token (`vpn.rs:261-268`).
- **Rules at run time:** `RulesHandle::set_rules` calls `xray api adrules` against the core's API port and then updates the stored config so a restart uses the new rules (`process.rs:329-351`, `core/crates/vpn-core/src/xray/api.rs:15-35`).
- **Integrity and versions:** pinned Xray 26.11.9 hash and Wintun hash (`core.rs:10-13`); `verify` hashes the binary (cached by mtime and length, `core.rs:30-46`) before every use through `active_binary` (`core.rs:108-112`). `activate` switches versions only after a health check and keeps the old one otherwise (`core.rs:126-145`).

## 4. Connection lifecycle state machine (vpnd)

State lives in `Inner` (`daemon.rs:361-390`): `phase` (Off, Connecting, On; `core/crates/vpn-ipc/src/lib.rs:165-171`), `target`, `switching_from`, `session` (proxy modes), `vpn` (VPN mode), `queued` and `queued_reopen`, `recover_failed_open`, `vpn_prev`. Concurrency guards: `conn_gen` bumped by every connect and disconnect so an overtaken connect discards its result (`daemon.rs:400-401`, `daemon.rs:1193`, `daemon.rs:1454`), and the cancellation token in `connecting` (`daemon.rs:402-403`).

Transitions read in code:

| From | Event | To | Where |
|---|---|---|---|
| any not Connecting | `connect(id)` | Connecting; current session taken out of `inner` | `daemon.rs:1162-1196` |
| Connecting | another `connect(id)` | stays; `queued = id` (latest wins) | `daemon.rs:1166-1173` |
| Connecting (proxy) | open or switch succeeds, generation current | On, `session` set, system proxy applied, watcher started | `daemon.rs:1316-1360` |
| Connecting (proxy) | switch fails | On with the old session (`KeptCurrent`), `recover_failed_open = true` | `daemon.rs:1361-1384` |
| Connecting (proxy) | first open fails | Off | `daemon.rs:1291-1304` |
| Connecting (VPN) | Start succeeds | On, `vpn` set | `daemon.rs:2254-2285` |
| Connecting (VPN) | Start fails | On with kept proxy session, or Off and queue the previous VPN server | `daemon.rs:2286-2315` |
| any | `disconnect` | Off; queue cleared; token cancelled; proxy restored; session and service stopped in parallel | `daemon.rs:1446-1483` |
| On (proxy) | Supervisor GaveUp | Off, proxy restored | `daemon.rs:1123-1137` |
| On (VPN) | service Status idle | Off; on quick-check failure, queue the previous server | `daemon.rs:2102-2145` |
| On | unchecked start fails its check | previous server queued, or disconnect | `daemon.rs:1415-1434` |
| state change | `broadcast_state` | wakes the queue runner, which connects `queued` once not Connecting | `daemon.rs:706-712`, `daemon.rs:1656-1667` |

Mode switches use `vpn_mode_action` (`daemon.rs:213-228`) from `set_vpn_mode` (`daemon.rs:2147-2187`). Port or core option changes reconnect the live proxy session; rule changes go through `apply_routing` (`daemon.rs:1872-1940`).

**Health and recovery.** A 1 s background loop pushes activity, rescans conflicts and the network signature every 3 s, starts subscription updates every 5 minutes, and probes the connection every 30 s (`daemon.rs:1650-1766`, constants `daemon.rs:323-326`). Two misses, or one miss after sleep or a network change, start `recover_connection`, which retries the current server and then up to three fastest working ones, each through `connect_wait` with a 30 s limit (`daemon.rs:1575-1647`, order from `core/crates/vpnd/src/resilience.rs:12-16`). Sleep is a tick gap over 10 s (`resilience.rs:33-35`). The probe goes through SOCKS in proxy modes and directly in VPN mode (`daemon.rs:1557-1573`, `daemon.rs:157-163`).

**Connect on launch.** After `check_service`, 1.5 s later, connect the last or fastest server if configured (`daemon.rs:1688-1691`, `daemon.rs:2413-2437`).

## 5. OpenVPN path

- **Import and sanitising:** `parse_ovpn` and `verify_clean` (`core/crates/vpn-core/src/parse/ovpn.rs:506`, `ovpn.rs:550`). The service re-checks every OpenVPN config with `verify_clean` before accepting it (`proto.rs:190-201`). `vpnd` re-sanitises and unprotects the DPAPI password just before Start (`daemon.rs:186-202`, DPAPI in `core/crates/vpn-core/src/secret.rs:16-50`).
- **Modes:** OpenVPN servers work only in VPN mode (`daemon.rs:1175-1182`, `config.rs:12-14`).
- **Fronted vs alone:** `bring_up_openvpn` tries "fronted" first (OpenVPN on its own adapter `TunRay OpenVPN`, Xray's TUN in front for rules and DNS), and falls back to OpenVPN alone on `TunRay` if Xray cannot sit in front or another VPN blocks it (`vpn.rs:586-631`, `vpn.rs:640-741`). When every remote can be pinned to an IPv4 address, host routes are added first and both start together (`vpn.rs:647-690`, `core/crates/vpn-svc/src/ovpn.rs:188-259`).
- **Process:** the service creates the Wintun adapter itself through `wintun.dll` (`ovpn.rs:46-73`), sets metric and turns off DAD (`ovpn.rs:458-490`), writes the config, management password and optional `auth.txt` into its protected folder (`ovpn.rs:275-301`), runs `openvpn.exe` hidden and contained (`ovpn.rs:303-309`), and waits up to 30 s for "Initialization Sequence Completed", auth failures, fatal lines or "no answer" from every remote (`ovpn.rs:18`, `ovpn.rs:372-411`). stdout and stderr are always drained into a broadcast channel and a 12-line tail (`ovpn.rs:315-349`).
- **Readiness:** alone: system resolver lookup for the probe host (up to 10 s), then TCP handshakes to the DNS server on 443 or 53 through the adapter (`vpn.rs:619-630`, `vpn.rs:803-861`). Fronted: one TCP handshake bound to OpenVPN's adapter address, falling back to the full `verify` (`vpn.rs:721-738`, `vpn.rs:948-965`).
- **Stop:** management-socket SIGTERM, 4 s grace, then kill; remove the server host route if killed, remove the NRPT rule if this session set it, close the adapter, drop host routes, delete the files (`ovpn.rs:507-537`).
- **Crash recovery:** on service start, remove host routes listed in `routes.txt`, and if `remote.txt` exists remove that route and the NRPT rule, then delete the files (`ovpn.rs:113-127`, called from `vpn.rs:197-200`).
- **Test without connecting:** `reach_openvpn` times the server's reply to an OpenVPN hello over UDP or TCP, signed with tls-auth/tls-crypt keys when the config has them (`tester.rs:117-196`, `core/crates/vpn-core/src/ovpn_hello.rs:103-191`).

## 6. Routes, DNS, proxy, resets, journal

### 6.1 Routes
- Xray TUN: four /2 routes per family through `autoSystemRoutingTable` (`config.rs:265-266`, `config.rs:329`). Xray's own sockets leave via `autoOutboundsInterface` (`config.rs:330`), set to another VPN's adapter when chaining (`vpn.rs:513-518`) or to the physical adapter when in front of OpenVPN (`vpn.rs:523-527`).
- OpenVPN host routes: `CreateIpForwardEntry2` /32 routes via the current best route, removed on drop; routes that already existed are left alone (`ovpn.rs:194-259`).

### 6.2 DNS
- Xray VPN mode: DNS on UDP 53 from the TUN goes to the `dns` outbound; Xray resolves over DoH through the proxy, all servers in parallel, 4 s timeout each, serve-stale on (`config.rs:301-305`, `config.rs:335-344`, rules `config.rs:359-363`). WFP blocks DNS outside the adapter unless chaining (`config.rs:319`, `vpn.rs:516`). The adapter hands out `vpn_dns` (default 1.1.1.1) (`daemon.rs:120-121`, `daemon.rs:150`, `vpn.rs:528-530`).
- OpenVPN alone: an NRPT rule for `.` pointing at the tunnel resolver is added with PowerShell in a background thread while OpenVPN connects, tagged "TunRay VPN mode", and removed on stop (`ovpn.rs:276-281`, `ovpn.rs:419-456`).
- `ipconfig /flushdns` after a session starts or ends (`vpn.rs:276`, `vpn.rs:378`, `vpn.rs:866-877`).

### 6.3 Weak host send journal (crash recovery)
- `Journal` is a write-ahead file of `WeakHostSend` changes; the first recorded value wins; restore runs newest first and keeps failed entries (`core/crates/vpn-core/src/journal.rs:25-85`). The service records the current value for each physical adapter before starting Xray (`vpn.rs:500-507`) and restores on stop (`vpn.rs:203-212`, `vpn.rs:377`), on failed starts (`vpn.rs:286`), on GaveUp (`vpn.rs:425`), and at service start (`vpn.rs:188-196`). A replacing start keeps the journal (`vpn.rs:365-370`).
- `vpnd` also reads a journal at `%LOCALAPPDATA%\app.tunray.desktop\vpn.journal.json` on start (`daemon.rs:506-517`); the only writer of that path found is the developer `vpnctl tuntest` (`core/crates/vpnctl/src/tuntest.rs:95-100`).

### 6.4 System proxy set and restore
- `SystemProxy::enable_with` saves the current four values (`ProxyEnable`, `ProxyServer`, `ProxyOverride`, `AutoConfigURL`) to `sysproxy.journal.json` with fsync and rename, only if no journal exists yet, then writes ours and notifies WinINet (`core/crates/vpn-core/src/sysproxy.rs:110-126`, registry helpers `sysproxy.rs:19-67`). `restore` writes the saved values back and deletes the journal (`sysproxy.rs:129-138`).
- Called from: engine start `recover` (`daemon.rs:518-522`, invoked at `core/crates/vpnd/src/main.rs:206-208`), `disconnect` (`daemon.rs:1468`), Supervisor GaveUp (`daemon.rs:1126`), going into VPN mode from a proxy session (`daemon.rs:2257-2259`), `cleanup` (`daemon.rs:2644`). The conflict scan ignores the Windows proxy while the journal exists (`daemon.rs:683-685`, `netenv.rs:254-258`).

### 6.5 Connection resets (netreset)
- After a rule change, `vpnd` computes which proxy-mode flows the change moves, from Xray access-log lines keyed by the app's loopback source port (`daemon.rs:287-322`, `daemon.rs:1505-1517`, `daemon.rs:1985-2011`), and asks the service to reset the others (`ResetConnections`). The service deletes IPv4 TCP entries with `SetTcpEntry` delete-TCB, only loopback connections to ports something listens on (`core/crates/vpn-svc/src/netreset.rs:38-62`, `netreset.rs:181-187`).
- In VPN mode, `SetRouting` swaps rules through the API and then resets connections on the adapter whose route changed, using the process image path for app rules (`vpn.rs:297-316`, `netreset.rs:189-208`). Route-change logic is in `core/crates/vpn-core/src/xray/reroute.rs:204-231`. IPv6 and UDP cannot be reset (`netreset.rs:3-7`).

## 7. Imports, subscriptions, tester, rules

### 7.1 Imports and parsers (`vpn-core/src/parse/`, `apps/`, `v2rayn.rs`)
- `import_text`: detects other apps' formats first, then OpenVPN, then base64 or plain link lists; duplicates by id are counted, bad lines are reported with line numbers (`core/crates/vpn-core/src/parse/mod.rs:35-64`).
- Links: vless, trojan, vmess, ss, hy2, wg (`core/crates/vpn-core/src/parse/link.rs:166-351`).
- Desktop apps: detection and import for v2rayN (SQLite), NekoRay/Throne, Clash, sing-box (`core/crates/vpn-core/src/apps/mod.rs:88-131`, `core/crates/vpn-core/src/v2rayn.rs:169`).
- Engine side: file imports are capped at 4 MiB (`daemon.rs:719-722`); OpenVPN passwords are DPAPI-protected before saving (`daemon.rs:772-782`); existing ids are updated in place (`daemon.rs:798-808`).

### 7.2 Subscriptions (`vpnd/src/subs.rs`, `daemon.rs`)
- `update_sub` marks the subscription as updating, then fetches over every route at once (direct, a `bound_proxy` through the physical adapter when another VPN is up, and the live HTTP inbound when allowed) and takes the first success (`daemon.rs:2440-2471`). The HTTP client has a 20 s timeout (`core/crates/vpn-core/src/parse/mod.rs:132-141`).
- `merge` replaces the group's servers, keeping ids and the live server (`core/crates/vpnd/src/subs.rs:73-100`). A first download may rename the subscription to the provider's title (`daemon.rs:2492-2504`). Provider headers are parsed in `SubMeta::from_headers` (`parse/mod.rs:97-120`); expiry and quota warnings are `subs::limits` (`subs.rs:33`, `daemon.rs:2530-2556`).
- Auto updates use the provider interval or `sub_auto_hours` (`daemon.rs:2558-2578`).

### 7.3 Tester (`vpn-core/src/tester.rs`, `daemon.rs`)
- Ping: DNS lookup then TCP connect timing (`tester.rs:67-101`).
- Real delay: one Xray process with one password-protected SOCKS inbound per server on `free_ports(n)` (`tester.rs:315-345`, config `config.rs:392-423`), readiness via `wait_port_or_exit` on the first port for 10 s (`tester.rs:346`). If Xray refuses the combined config, each server's config is checked with `xray -test` (8 at a time) and refused ones are removed (`tester.rs:252-264`, `tester.rs:347-363`). Probes run with `concurrency` and wait while a connect is in progress (`tester.rs:366-383`, hold flag `daemon.rs:404-405`). Delay is the faster of two requests (`tester.rs:214-234`).
- With another VPN on, servers are tested through the physical adapter first and through the VPN as a fallback after 150 ms (`tester.rs:266-313`).
- Engine: one run at a time per kind; same-kind requests join the queue; requests after a cancel run next (`daemon.rs:37-93`, `daemon.rs:876-922`). Failures get a calmer second pass at concurrency 4 before being recorded (`daemon.rs:982-1020`). Results persist to `results.json` (`daemon.rs:594`).

### 7.4 Rules and routing (`vpn-core/src/routing.rs`, `xray/reroute.rs`)
- Rules are matchers (`domain:`, `full:`, `keyword:`, CIDR, `process:`) with an action, normalised from user input (`core/crates/vpn-core/src/routing.rs:141-174`), matched first-wins only in Rules mode (`routing.rs:226-233`), and turned into Xray field rules (`routing.rs:237-248`). Presets gain new sites on load (`routing.rs:215-224`, `daemon.rs:446`).
- Proxy mode rules come after a loopback-direct rule (`config.rs:229-231`); VPN mode rules come after the session's base rules (DNS, LAN) (`vpn.rs:542-545`, `vpn.rs:303-305`).
- The service rejects file-reading matchers (`ext:`, `geosite:`, `regexp:`) and more than 5000 rules (`proto.rs:239-255`).

## 8. Installer, updater, diagnostics

- **Installer:** NSIS, per-machine (`ui/src-tauri/tauri.conf.json:32-69`). Bundles `tunrayd`, `tunray-svc`, Xray 26.11.9 with Wintun, and OpenVPN 2.6.23 files (`tauri.conf.json:41-56`). Pre-install and pre-uninstall send `{"type":"shutdown"}` to `\\.\pipe\tunray.<USERNAME>` from PowerShell with a 1.5 s connect timeout and a 2.5 s wait, then `taskkill /F` TunRay.exe and tunrayd.exe (`ui/src-tauri/windows/hooks.nsh:3-13`; the encoded command was decoded for this audit). Pre-install stops `TunRaySvc` (`hooks.nsh:15-21`); post-install runs `tunray-svc.exe install` and reports failure (`hooks.nsh:23-30`); pre-uninstall runs `tunray-svc.exe uninstall` (`hooks.nsh:40-46`), which stops and deletes the service, restores the journal and deletes the data folder unless restores failed (`install.rs:91-115`).
- **Updater:** Tauri updater plugin with a minisign public key and the GitHub `latest.json` endpoint (`tauri.conf.json:70-79`). First check after 5 s, then every 6 h, and on window show if the last check is over an hour old (`ui/src-tauri/src/update.rs:17-21`, `update.rs:350-371`). Checks direct first, then through the engine's live HTTP inbound using `local-auth.json` (`update.rs:185-235`). Downloads in the background with a 45 s stall guard (`update.rs:245-283`), keeps the bytes in memory, and installs on "Restart to update", writing a marker so the next launch can report and reconnect (`update.rs:396-415`, `update.rs:127-140`). Portable copies only link to the release (`update.rs:180-183`, `update.rs:310-313`).
- **Diagnostics:** `SaveDiagnostics` writes a scrubbed report (servers numbered, addresses and ids removed) to Downloads (`daemon.rs:1768-1836`, scrubbing `core/crates/vpnd/src/diagnostics.rs:11-95`). The engine log is `logs\vpnd.log`, rotated at about 1 MB with one old file (`diagnostics.rs:116-166`). The service logs to `svc.log` in its data folder (`service.rs:53-63`). On non-local failures, a direct check classifies the network as offline, filtered or server (`core/crates/vpnd/src/diagnose.rs:29-48`, used from `daemon.rs:538-564`).

## 9. Feature inventory

| # | Feature | Main code |
|---|---|---|
| F1 | Import links, base64 lists, files | `parse/mod.rs:35-64`, `parse/link.rs:166-351`, `daemon.rs:714-822` |
| F2 | Import OpenVPN configs (sanitised) | `parse/ovpn.rs:506-556`, `daemon.rs:725-727` |
| F3 | Import from v2rayN, NekoRay/Throne, Clash, sing-box | `apps/mod.rs:88-131`, `v2rayn.rs:169` |
| F4 | Subscriptions: add, update, merge, rename, limits, auto update | `daemon.rs:731-764`, `daemon.rs:2440-2624`, `subs.rs` |
| F5 | Ping test | `tester.rs:67-101` |
| F6 | Real delay test, retry pass, join and queue | `tester.rs:266-387`, `daemon.rs:876-1104` |
| F7 | OpenVPN reachability test | `tester.rs:117-212`, `ovpn_hello.rs` |
| F8 | Remove failed servers | `daemon.rs:858-874`, `daemon.rs:973-974` |
| F9 | App ports connect and switch | `connect.rs`, `daemon.rs:1162-1388`, `daemon.rs:2375-2411` |
| F10 | Quick start from a fresh test, with check after | `daemon.rs:258-270`, `daemon.rs:1250-1269`, `daemon.rs:1399-1436` |
| F11 | Whole PC (Windows proxy) with journal and bypass list | `sysproxy.rs`, `daemon.rs:1147-1160`, `daemon.rs:1485-1498` |
| F12 | VPN mode with Xray TUN | `vpn.rs:229-584`, `config.rs:311-368`, `daemon.rs:2191-2372` |
| F13 | VPN mode with OpenVPN (fronted and alone) | `vpn.rs:586-741`, `ovpn.rs` |
| F14 | Chaining through or around another VPN | `daemon.rs:2200-2238`, `vpn.rs:513-518`, `netenv.rs:127-178` |
| F15 | Routing rules, presets, app rules, live rule change | `routing.rs`, `process.rs:329-351`, `daemon.rs:1944-1981`, `vpn.rs:297-316` |
| F16 | Reset moved connections | `netreset.rs`, `reroute.rs`, `daemon.rs:1985-2011` |
| F17 | Xray supervision: spares, job object, restarts | `process.rs` |
| F18 | Core integrity and version rollback | `core.rs:89-145` |
| F19 | Health checks, auto recovery, sleep and network change detection | `daemon.rs:1557-1766`, `resilience.rs` |
| F20 | Crash recovery: proxy journal, weak-host journal, OpenVPN leftovers, stale adapters | `sysproxy.rs`, `journal.rs`, `vpn.rs:188-201`, `ovpn.rs:113-127`, `vpn.rs:993-1032` |
| F21 | Conflict detection (other VPNs, foreign proxy) | `netenv.rs:132-156`, `daemon.rs:683-694` |
| F22 | Activity list and logs | `daemon.rs:1500-1555`, `daemon.rs:525-535` |
| F23 | Diagnostics report and failure diagnosis | `daemon.rs:1768-1836`, `diagnostics.rs`, `diagnose.rs` |
| F24 | Settings validation and persistence | `daemon.rs:1872-1940`, `daemon.rs:584-597` |
| F25 | Service install, pipe security, input validation | `install.rs`, `secure.rs`, `proto.rs` |
| F26 | Engine pipe security and same-user check | `vpnd/src/main.rs:175-188`, `vpn-ipc/src/win.rs` |
| F27 | Tray, notifications, autostart, window lifecycle | `ui/src-tauri/src/main.rs` |
| F28 | Updater | `ui/src-tauri/src/update.rs` |
| F29 | Installer hooks | `ui/src-tauri/windows/hooks.nsh` |
| F30 | Connect on launch, last server | `daemon.rs:2413-2437` |
| F31 | OpenVPN sign-in storage (DPAPI) | `secret.rs`, `daemon.rs:824-838` |

## 10. Traceability matrix

Test locations were found by reading `core/crates/*/tests/*.rs` and the `#[cfg(test)]` modules in `src`. There are no UI tests: `ui/package.json` has no test script and no `*.test.*` or `*.spec.*` files were found under `ui/src`. CI runs `cargo test --workspace` after fetching the cores (`.github/workflows/ci.yml:36-40`). Tests that need Xray return early, and so pass, when the pinned core is missing (`core/crates/vpn-core/tests/engine.rs:24-33`).

| Feature | Tests that cover it | Gap |
|---|---|---|
| F1 | `tests/parser.rs` (vless/reality, xhttp extra, vmess, trojan, ss, hy2/wg, bad lines, stable ids, punycode); `ipc lib.rs:398` (import source shapes) | Engine `import` merge and persist path untested |
| F2 | `tests/ovpn.rs:44-164`, `:247-311`; `proto.rs:535-568` | Covered for parsing; service use is admin-only |
| F3 | `tests/apps.rs` (NekoRay, Throne, Clash, sing-box detection); `tests/system.rs:41` (v2rayN); `apps.rs:219` real installs is `#[ignore]` | Real installs only manual |
| F4 | `subs.rs:102-151` (merge, live kept, limits, names); `tests/parser.rs:100` (headers) | `update_sub` route racing, rename, auto update untested |
| F5 | none found | Untested |
| F6 | `tests/engine.rs:191` and `:209` (working, dead, unsupported, refused server); `daemon.rs:2736-2760` (join and merge rules) | Retry pass, cancel, hold-while-connecting, around-VPN fallback untested |
| F7 | `tests/ovpn.rs:183-238` (TCP and UDP hello); `tests/ovpn_hello.rs:75` (needs `openvpn.exe`) | Covered locally |
| F8 | none found | Untested |
| F9 | `tests/engine.rs:122` (dead server never connects), `:130` (switch to dead keeps current), `:94`, `:108` (auth on local inbounds); `process.rs:353-365` (free port) | Daemon `connect` state machine, generation checks, port fallback untested |
| F10 | `daemon.rs:2767-2778` (`fresh_ms`) | `check_unverified` and roll-back untested |
| F11 | `tests/system.rs:8` (journal and restore on a test key) | `apply_system_proxy` and real WinINet key only manual |
| F12 | `tests/netenv.rs:57` and `:81` (config valid Xray), `tests/engine.rs:278`; `vpn.rs:1037-1049` (subnet overlap) | Service start, teardown, adapter, WFP: needs admin, only via `vpnctl tuntest` (manual) |
| F13 | `tests/fronted.rs:49`, `:73`, `:84`; `:94` is `#[ignore]`; `openvpn.rs:233-340` (config, classify, pinning) | `ovpn::start`, NRPT, host routes: needs admin, untested |
| F14 | `tests/engine.rs:228`; `tests/netenv.rs:113`, `:122` | Live chaining only manual |
| F15 | `tests/routing.rs` (normalise, matching, presets, app rules, valid Xray); `tests/engine.rs:255` (live rule change without restart) | VPN-mode `SetRouting` needs admin |
| F16 | `netreset.rs:210-257` (picking); `reroute.rs:233-334`; `daemon.rs:2780-2805` | `SetTcpEntry` delete needs admin, untested |
| F17 | `tests/engine.rs:145` (crash restarted) | GaveUp after max restarts, spares, job object, stop/cancel untested |
| F18 | `tests/engine.rs:174` (bad update rolls back, tamper detected) | Covered |
| F19 | `resilience.rs:47-71` (order, signature, sleep) | `recover_connection` and the background loop untested |
| F20 | `tests/journal.rs:33`, `:58`, `:75`; `tests/system.rs:8` | Service `recover`, OpenVPN `recover`, `remove_stale_adapters`: admin only, untested |
| F21 | `tests/netenv.rs:13`, `:29`, `:35`, `:46`, `:100`, `:107` | Covered for pure logic |
| F22 | `daemon.rs:2684-2694` (log level), `:2780-2788` (access source) | `parse_access` and activity map untested |
| F23 | `diagnostics.rs:168-178` (scrubbing); `diagnose.rs:50-62` | Report assembly untested |
| F24 | none found | `set_settings` validation untested |
| F25 | `proto.rs:341-533`; `secure.rs:167-185` | Pipe owner check (`client.rs:60`), `prepare_data_dir`, install: admin, untested |
| F26 | none found | Same-user check and pipe DACL untested |
| F27 | none found | Only manually testable |
| F28 | none found | Only manually testable |
| F29 | none found | Only manually testable, needs admin |
| F30 | none found | Untested |
| F31 | `secret.rs:65-71` | Covered |
| Mode switching | `daemon.rs:2696-2734` (`vpn_mode_action`, `local_failure`) | Real switches untested |
| Service protocol | `proto.rs:358-532` | Covered for parsing and validation |

## 11. Reliability risks observed in code

Each item is observed in code only. None was reproduced, so none is a confirmed bug.

**R1. Engine can exit without restoring the Windows proxy if a new pipe instance fails.** `server = create_pipe(&name, false, attrs.as_ref())?;` (`core/crates/vpnd/src/main.rs:231`) returns from `main` with `?`, skipping `daemon.cleanup()` at `main.rs:237`, which is what restores the proxy (`daemon.rs:2644`). The journal would restore it on the next engine start (`daemon.rs:518-522`). Observed in code.

**R2. A dropped service link marks VPN mode off while the service may still be running it.** On pipe close `SvcLink` emits a `Status` with `running: false` and phase Idle (`core/crates/vpnd/src/vpnsvc.rs:52`). `on_svc_event` then takes `inner.vpn` and sets Off (`daemon.rs:2106-2115`). The comment in `svc_stop` says a dropped link does not mean VPN mode is off (`daemon.rs:2085-2086`). The UI would show Off while the TUN may still be up. Observed in code.

**R3. Service events can be handled out of order.** Each event from the service is handled in its own `tokio::spawn` (`daemon.rs:2058-2061`), so two `Status` events (or log lines) arriving close together have no ordering guarantee. Observed in code.

**R4. GaveUp handler checks then acts across a lock release.** `watch_session` reads `still_live` under one lock, drops it, restores the proxy, then takes `inner.session` under a second lock without re-checking the id (`daemon.rs:1124-1131`). A connect that installed a new session in between would have that new session stopped. Observed in code.

**R5. Port check-then-use.** `free_ports` releases its listeners before returning (`process.rs:191-194`), `local_for` tests busy ports by binding and releasing (`daemon.rs:2388-2390`), and `system_port` is chosen once and reused for the whole run (`daemon.rs:2401-2405`). Another process can take the port before Xray binds it; the start then fails or, on a supervisor restart, uses up restarts. `local_for` checks `127.0.0.1` even when `allow_lan` makes Xray bind `0.0.0.0` (`config.rs:47-49`). Observed in code.

**R6. Tester Xray output is never read.** The tester spawns Xray with piped stdout and stderr (`process.rs:77`) and never calls `pipe_logs` (`tester.rs:345-386`). With `loglevel: error` (`config.rs:422`) the output is small, but if it exceeds the pipe buffer Xray would block on write. The same applies to `bound_proxy`, though its loglevel is `none` (`process.rs:175-176`). Observed in code.

**R7. Supervisor restart ignores readiness.** After a crash the restart calls `wait_port` and discards the result, then reports Started and running (`process.rs:289-294`). A restarted core that never opens its port is reported as running. Observed in code.

**R8. NRPT rule can outlive a failed OpenVPN start.** The NRPT rule is added on a background thread (`ovpn.rs:278-281`). On failure, `run.stop()` removes it (`ovpn.rs:404-406`, `ovpn.rs:520-523`) without joining that thread first; the join only happens on success (`ovpn.rs:412-414`), so the rule can be added after the removal. If `create_adapter` fails (`ovpn.rs:283`), no `OvpnRun` exists and nothing removes it. Service-start recovery only removes the rule when `remote.txt` exists (`ovpn.rs:118-122`). A leftover rule would send all lookups to the tunnel resolver. Observed in code.

**R9. Settings and lists load to defaults on a parse error, and the next save overwrites the file.** `profiles.json`, `results.json`, `settings.json` and `subscriptions.json` use `.ok()...unwrap_or_default()` (`daemon.rs:436`, `daemon.rs:444-447`). `persist` writes all four files on many changes (`daemon.rs:584-597`), so a corrupted file becomes an empty list on disk. `persist` also ignores write and rename errors (`daemon.rs:589-591`) and does blocking file I/O while the async `inner` lock is held (for example `daemon.rs:809`, `daemon.rs:966`). Observed in code.

**R10. Journals that fail to parse are treated as empty.** `Journal::pending` maps any read or parse error to an empty list (`journal.rs:34-36`), so a corrupted weak-host journal is silently dropped. `SystemProxy::restore` instead returns an error on a corrupt journal and keeps the file (`sysproxy.rs:130-131`), so every later restore fails the same way. Observed in code.

**R11. Lost errors on disconnect and stop.** `disconnect` ignores the proxy restore result (`daemon.rs:1468`); `connect` ignores the service Stop result when leaving VPN mode (`daemon.rs:1211-1214`); `connect_vpn` ignores Stop for an overtaken start (`daemon.rs:2246-2248`); `cleanup` ignores both (`daemon.rs:2644-2649`). Observed in code.

**R12. No timeout on service calls.** `SvcLink::call` waits for the reply with no timeout (`vpnsvc.rs:61-65`); `svc_call` uses it directly (`daemon.rs:2076-2079`). A hung service holds `connect_vpn` until the user disconnects (which cancels the connect task, `daemon.rs:1455`), and holds `apply_routing` with `routing_lock` held (`daemon.rs:1946`, `daemon.rs:1966`). Only `cleanup` has a 10 s timeout (`daemon.rs:2648`). Observed in code.

**R13. Subscription rename during an update.** `update_sub` copies the subscription before the download (`daemon.rs:2443`) and merges into `sub.name` after it (`daemon.rs:2481`). If `edit_sub` renames it meanwhile (`daemon.rs:2591-2592`), the new servers go into the old group name. Observed in code.

**R14. Subscription body size is not capped.** `fetch_subscription_meta` reads the whole response with `resp.text()` (`parse/mod.rs:132-141`); file imports are capped at 4 MiB (`daemon.rs:720-722`). Observed in code.

**R15. Closing the window can quit and disconnect under load.** The close handler gives `get_state` 800 ms; on timeout `phase` is `None` and the app quits, which sends `shutdown` to the engine (`ui/src-tauri/src/main.rs:434-442`, `main.rs:404-417`). `GetState` first runs a conflict scan (`core/crates/vpnd/src/main.rs:48-51`) and waits for the `inner` lock. Observed in code.

**R16. Installer shutdown has a fixed 2.5 s window, then force-kills.** The hook writes `shutdown`, sleeps 2.5 s, then `taskkill /F` the engine (`hooks.nsh:6-12`). Engine `cleanup` may wait up to 10 s for the service Stop (`daemon.rs:2648`). The pipe name uses `$env:USERNAME` of the elevated installer, which differs from the signed-in user if another admin account approved UAC. The proxy journal would restore on next engine start. Observed in code.

**R17. Service pipe access is shared by all interactive users.** Any interactive user can open the pipe (`secure.rs:20`) and send Stop or Start; only log lines are limited to the last starter (`server.rs:78-80`). Up to 8 clients are served and further connections are dropped (`server.rs:150-153`), so other sessions holding slots would keep `vpnd` out. Observed in code.

**R18. Engine pipe falls back to the default DACL.** If the user SID or descriptor cannot be built, `pipe_attrs` returns `None` and `create_pipe` uses `o.create(name)` with default security (`core/crates/vpnd/src/main.rs:175-187`). Observed in code.

**R19. Conflict blocking is never triggered.** `conflicts` always sets `blocks_tun: false` (`netenv.rs:139-154`), so the checks in `set_vpn_mode` (`daemon.rs:2149-2152`) and `tun_conflict` (`vpn.rs:115-120`), and the "runs alone" branch in `bring_up_openvpn` (`vpn.rs:607-608`), never fire. The service-side scan also reads the Windows proxy from SYSTEM's own registry hive (`netenv.rs:254-258`). Observed in code.

**R20. Quick-check pass may update the wrong session's status.** `check_after_start` on success updates `verified_ms` whenever `status.running` is true, without comparing `generation` (`vpn.rs:337-344`); the failure branch does compare it (`vpn.rs:346-348`). Observed in code.

**R21. Blocking calls inside async tasks in the service.** `teardown`, `wait_adapters_gone` and `wait_gone` call `netenv::adapters()` directly in async loops (`vpn.rs:374`, `vpn.rs:882`, `vpn.rs:925`); `start_tun` writes the config with `std::fs::write` (`vpn.rs:546`); the OpenVPN reader writes `remote.txt` synchronously (`ovpn.rs:322`). The runtime has 2 worker threads (`service.rs:31`). Elsewhere `wait_adapter_ready` uses `spawn_blocking` (`vpn.rs:905`). Observed in code.

**R22. Requests on the engine pipe run concurrently.** Each request is spawned (`core/crates/vpnd/src/main.rs:158-165`), so a Connect followed quickly by a Disconnect from the UI may run in either order. `conn_gen` and the connect token cover the connect paths (`daemon.rs:1193`, `daemon.rs:1454-1455`); other pairs such as `SetSettings` and `SetVpnMode` have no ordering. Observed in code.

**R23. Engine recovery reads a journal only a developer tool writes.** `Daemon::recover` restores `vpn.journal.json` from the user data folder (`daemon.rs:506-517`), which only `vpnctl tuntest` writes (`tuntest.rs:95-100`); setting weak host send needs admin (`journal.rs:111`), which the engine does not have. Observed in code.

**R24. Integrity check and launch are separate steps.** `verify` hashes the binary, with a cache keyed on mtime and length (`core.rs:33-46`, `core.rs:89-97`); the process is started from the same path later (`process.rs:75-79`). For the service the folder is admin-only (`secure.rs:22-24`); for a portable `vpnd` the cores folder is next to the exe (`core/crates/vpnd/src/main.rs:30-36`). Observed in code.

### Top risks by likely user impact

1. R2, VPN mode shown as Off after a service link drop (`vpnsvc.rs:52`, `daemon.rs:2106-2115`).
2. R8, leftover NRPT rule after a failed OpenVPN start (`ovpn.rs:278-283`, `ovpn.rs:412-414`, `ovpn.rs:118-122`).
3. R9, corrupt data file becomes an empty list on next save (`daemon.rs:436`, `daemon.rs:584-597`).
4. R1, engine exit without proxy restore on pipe error (`vpnd/src/main.rs:231`).
5. R4, GaveUp handler can stop a newer session (`daemon.rs:1124-1131`).
6. R12, no timeout on service calls (`vpnsvc.rs:61-65`).
7. R15, closing the window can disconnect under load (`ui/src-tauri/src/main.rs:434-442`).
