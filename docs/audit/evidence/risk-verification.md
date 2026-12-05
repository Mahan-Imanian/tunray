# Verification of reliability risks R1-R7, R9 and R19

Source list: `docs/audit/architecture.md`, section 11. Code read at commit `54286e6` (plus the untracked audit files). Line numbers below are for that tree; some differ from the ones in `architecture.md` because the code moved.

Each finding is labelled:

- **Run**: an experiment was run and its raw output is quoted.
- **Reasoning**: read from code only.

Numbering note: the request described "R3" as the corrupt `profiles.json` / `settings.json` case. In `architecture.md` that case is **R9**; R3 there is "service events handled out of order". Both are covered below.

No TunRay engine, service, OpenVPN or TUN was started. No route, proxy, DNS or firewall setting was touched. All experiments ran in `D:\tunray-audit-scratch\` on loopback only. Every Xray started was killed by PID afterwards; the pre-existing `xray.exe` (PID 8256) was left alone.

## Summary

| Risk | Verdict | Severity |
|---|---|---|
| R1 engine exits without proxy restore on pipe error | Confirmed in code, no realistic trigger found | Low |
| R2 dropped service link shows VPN mode Off | Confirmed, narrow trigger | Low to medium |
| R3 service events handled out of order | Confirmed in mechanism; only log order is affected | Low |
| R4 GaveUp handler can stop a newer session | Not a bug as described; a smaller side effect remains | Low |
| R5 port check-then-use | Confirmed; the cached `system_port` is the real problem | Medium |
| R6 tester Xray output never read | Not a bug with the pinned Xray 26.11.9 | Low |
| R7 supervisor restart ignores readiness | Confirmed in code, little effect | Low |
| R9 corrupt data file loaded as empty, then overwritten | Confirmed | High |
| R19 conflict blocking never triggered | Not a bug (deliberate since `322a33d`); dead checks remain | Low |

---

## R1. Engine can exit without restoring the Windows proxy

**Verdict: confirmed in code. No realistic trigger was found. Severity low.**

Code path (reasoning):

- `core/crates/vpnd/src/main.rs:226-232`: after a client connects, `server = create_pipe(&name, false, attrs.as_ref())?;`. The `?` returns from `main`.
- That skips `daemon.cleanup().await` at `main.rs:237`. `cleanup` restores the proxy (`daemon.rs:2644`), stops VPN mode (`daemon.rs:2645-2649`) and stops the session.
- Xray children are in a kill-on-close job object (`vpn-core/src/xray/process.rs:32-61`), so they die with the engine. The Windows proxy is left pointing at a port nobody listens on.
- Recovery: `Daemon::recover` restores the proxy from `sysproxy.journal.json` on the next engine start (`daemon.rs:518-522`). With the app open, the UI notices the pipe closing and starts a new engine at once (`ui/src-tauri/src/main.rs:147-170`, `open_pipe(true)` calls `spawn_vpnd`). So the damage lasts only while the app is closed.

How `create_pipe` for a later instance could fail:

- The `architecture.md` text implies an instance limit. **Run**: `D:\tunray-audit-scratch\pipelimit` uses tokio 1.54.1 (the version in `core/Cargo.lock`) with default `ServerOptions`, as vpnd does. It created instances of one pipe name until one failed. Raw output:

  ```
  no limit hit at 1000
  ```

  tokio's default is `PIPE_UNLIMITED_INSTANCES`, so there is no 255 cap. A failure would need kernel resource exhaustion. The DACL allows only this user and SYSTEM, and they already hold `FILE_CREATE_PIPE_INSTANCE`.

Trigger scenario: none realistic. The defect is real (one error path skips cleanup), but I could not produce it.

Side observation (reasoning, not verified): when `server.connect()` returns an error, the loop does `continue` and reuses the same instance (`main.rs:227-228`). If that error is `ERROR_NO_DATA` (a client connected and closed before the connect was pending), mio's `connect` would return the same error each time. The loop would then spin and never create a fresh instance. The service gets this right: it creates the next instance before looking at the result (`vpn-svc/src/server.rs:144-149`). Worth a test.

## R2. A dropped service link marks VPN mode Off while the service may still run it

**Verdict: confirmed. The trigger is narrow. Severity low to medium (serious effect, rare trigger).**

Code path (reasoning):

- `core/crates/vpnd/src/vpnsvc.rs:23-52`: the link task ends on any `client.next()` error (line 44) or send error (line 31). It then always emits `Status::default()` plus an error. That status has `running: false` and `phase: Idle` (`vpn-svc/src/proto.rs:108-126`, `Phase` defaults to `Idle`).
- `daemon.rs:2102-2141` `on_svc_event`: when `phase == On`, it takes `inner.vpn`, sets `ConnPhase::Off` and shows "VPN mode stopped".
- The service does not stop a session when a client disconnects. `serve_client` (`vpn-svc/src/server.rs:61-129`) just ends its reader and writer. The developer knows this: commit `bfe70a2` ("reach the service to stop after a dropped link") added the comment at `daemon.rs:2085-2086`.

When the link can drop while the service lives:

- `vpn-svc/src/client.rs:78-85`: any line that fails to deserialize, or that is longer than `MAX_LINE * 4` (1 MiB), returns `Err`, and the link task breaks. One undecodable push ends the link. An example is a `Phase` or `Event` variant this engine does not know, as can happen with a portable engine next to an installed service of another version. `svc_link` does not compare protocol versions; `check_service` only checks that `Hello` succeeds (`daemon.rs:2096-2099`).
- A pipe read or write error.

The common case, the service process dying, is handled correctly. Its Xray dies through the job object and the adapter goes with the process, so Off is the truth.

Trigger scenario:

1. Turn on VPN mode and connect.
2. The service pushes a message the engine cannot parse, or the pipe errors.
3. The UI shows Off, but the TUN, routes and Xray in the service stay up and carry all traffic.

Escalation: with `vpn` now `None` and phase Off, `is_idle` returns true (`daemon.rs:696-699`). If the app window is closed, the engine exits after about a minute (`main.rs:219-224`). `cleanup` only sends Stop when `inner.vpn` is set (`daemon.rs:2645`), so the tunnel stays up with no engine at all. Turning VPN mode off, or connecting again, reaches the service through `svc_stop` or `Start` and recovers.

User impact: the UI says disconnected while traffic still goes through the tunnel, possibly indefinitely. Nothing leaks, but the UI is wrong and the user cannot tell.

## R3 (architecture.md numbering). Service events handled out of order

**Verdict: confirmed in mechanism, low impact. Severity low.**

Code path (reasoning):

- `daemon.rs:2055-2063`: each event from the link callback is handled in its own `tokio::spawn`, so handlers run in any order on the multi-thread runtime.
- Status events: `on_svc_event` acts only on `!running && phase == Idle` (`daemon.rs:2106`) and ignores Starting, Running and Stopping. The service's `set_status` drops repeats of an unchanged status (`vpn-svc/src/vpn.rs:218-226`), and replacing a session never emits Idle (`vpn.rs:240-259`, `teardown(.., true)` sets Stopping only). Two different Idle statuses close together would need a failed or cancelled start plus another stop within microseconds. So reordering Status events has no visible effect.
- Log events: `on_core_line` (`daemon.rs:1500-1540`) appends to the log view and the activity map. Lines may appear out of order in the log view, and a "last seen" time can be off by one line. This is cosmetic.
- Each log line spawns a task that waits on the `inner` lock (`daemon.rs:1519`). A burst of access-log lines creates many tasks fighting for that lock. This is a load concern, not an ordering one.

A related race that is not about event-to-event order (reasoning, not reproduced): events are spawned but replies are not. After a quick (`quick: true`) VPN start returns Ok, `connect_vpn` may still await `s.stop()` of the previous proxy session (`daemon.rs:2257-2260`) before it sets `phase = On` (`daemon.rs:2265`). If the service's after-start check fails within that window (`vpn-svc/src/vpn.rs:345-352`), the Idle event is handled while the phase is still Connecting and ignored. `connect_vpn` then sets On. The UI shows On while the service is idle. The health check may catch it later.

## R9 (the request's "R3"). Corrupt data file loaded as empty, then overwritten

**Verdict: confirmed. Severity high: silent, permanent loss of the server list or settings.**

Load (reasoning):

- `daemon.rs:436`: `profiles.json` is read with `.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()`. Any read or parse error gives an empty list with no log line.
- The same pattern is used for `results.json` (`daemon.rs:444`), `settings.json` (`daemon.rs:445`) and `subscriptions.json` (`daemon.rs:447`).
- Nothing keeps a backup. A search for `.bak`, `backup` and `corrupt` in `vpnd/src` and `vpn-core/src` found nothing.

Save (reasoning):

- `daemon.rs:584-597` `persist` writes all four files every time, from memory, through a temp file and a rename. Write and rename errors are ignored.
- So the first `persist` after a bad load writes `[]` (or default settings) over the bad file. Whatever was in it is gone for good.

What makes a file unparseable:

- `Protocol` is an internally tagged enum without a catch-all variant (`vpn-core/src/model.rs:9-11`). One profile with a protocol kind this build does not know fails the whole `Vec<Profile>`, which then loads as empty. Downgrading TunRay after a newer version saved a new protocol kind is enough.
- A zero-length or torn file after a power cut. The write is not flushed before the rename (`daemon.rs:589-590`).
- A hand edit with a type error. `Settings` has `#[serde(default)]` (`daemon.rs:96`), so a missing field is fine but a wrong type is not.

What overwrites the file. Every call site of `persist` was checked:

- Import (`daemon.rs:751`, `daemon.rs:809`).
- Setting a server's username and password (`:834`).
- Removing servers (`:852`).
- Starting a test run (`:966`).
- A proxy connect when `last_server` changes (`:1339`). A VPN-mode connect always persists (`:2276`).
- Toggling the system proxy (`:1489`), changing any setting (`:1914`) and toggling VPN mode (`:2162`).
- Updating, editing or removing a subscription (`:2514`, `:2603`, `:2614`) and renaming a server (`:2637`).
- **No user action needed**: `auto_update_subs` runs 20 s after engine start and every 300 s after that (`daemon.rs:1686`, `:1731-1735`). With the default `sub_auto_hours: 12` (`daemon.rs:145`), it updates every due subscription. `update_sub` calls `persist` whether the download succeeds or fails (`daemon.rs:2507-2514`).

Concrete trigger:

1. `profiles.json` holds a profile the running build cannot parse, for example after a downgrade.
2. `subscriptions.json` is intact and one subscription is due.
3. Open TunRay and wait about 20 s.
4. `profiles.json` is rewritten with only that subscription's freshly fetched servers. Every hand-imported server is gone.

Without a due subscription, the first test, connect, import or settings change does the same.

User impact: the whole server list, or all settings, silently replaced by defaults. No message is shown.

Experiment: not run. It would need the engine, or a copy of `vpn-core` and `vpnd` with all their dependencies, and the code path is unambiguous. The serde behaviour (one bad element fails the whole `Vec`) is standard.

## R4. GaveUp handler checks, then acts across a lock release

**Verdict: not a bug as described. A smaller side effect remains. Severity low.**

Code path (reasoning):

- `daemon.rs:1123-1137`: `still_live` is read under one lock (`:1124`). Then `sysproxy.restore()` runs. It is synchronous with no await (`:1126`). Then the lock is taken again (`:1127`) and `session.take()` stops whatever is there.
- The claimed harm is that "a connect that installed a new session in between would have that new session stopped". For that, a session Y would have to be installed between `:1124` and `:1127` while session X was in place at `:1124`.
- Every path that installs a session runs inside a `connect` (`daemon.rs:1234`, `:1330`, `:1366`, `:2297`). Each `connect` first takes the current session out under the lock (`daemon.rs:1195`, `inner.session.take()`).
- So if X is still in the slot at `:1124`, no connect is in flight. A connect started in the gap cannot finish (spawning Xray, waiting for its port) before the watcher's next lock acquisition. The paths at `:1234`, `:1366` and `:2297` can only put back the same X, and stopping X is correct because X gave up.

What remains (reasoning):

- If a connect starts in the gap, it takes X as `current` and sets Connecting. The watcher then finds the slot empty, but still sets `phase = Off`, restores the proxy and shows "Disconnected: the engine kept stopping" (`:1131-1135`). This happens while the connect goes on and later sets On. The result is a wrong notice and a brief Off.
- `still_live` compares the profile id, not the session (`:1124`). Reconnecting to the same server is safe only because the old supervisor is stopped first and does not emit GaveUp when cancelled (`process.rs:333-337`).

## R5. Port check-then-use

**Verdict: confirmed. The serious part is the cached `system_port`. Severity medium.**

Code path (reasoning):

- `vpn-core/src/xray/process.rs:201-204` `free_ports`: binds `127.0.0.1:0`, reads the port and drops the listener. Another process can take the port before Xray binds it.
- `daemon.rs:2388-2390` `local_for` tests `busy()` on `127.0.0.1` only. With `allow_lan`, Xray listens on `0.0.0.0` (`vpn-core/src/xray/config.rs:47-49`). On Windows, a specific-address bind usually succeeds next to another app's wildcard bind, so a port held on `0.0.0.0` passes the check and Xray's bind then fails. `ports_free` does use the wildcard address when `allow_lan` is on (`daemon.rs:278-283`), so only the first-connect fallback is affected.
- `daemon.rs:2401-2405`: `system_port` is chosen once from the ephemeral range and kept in `inner.system_port` for the life of the engine. Nothing ever resets it.

Trigger scenario for `system_port`:

1. Connect with "Whole PC" (system proxy) on. An ephemeral port P is chosen.
2. Disconnect. Another app later listens on 127.0.0.1:P, or P falls inside a port range Windows reserves for Hyper-V, WSL or Docker after they start. This machine has Docker Desktop installed.
3. Every later connect with the system proxy fails until the engine restarts. The user sees "A local port is already taken by another app. Pick other ports in Settings." (`daemon.rs:178-179`). That advice does not help: P is not one of the Settings ports.

The tester race (`tester.rs:328-346`) costs one failed test batch at most. `pass` retries once and checks configs one by one.

User impact: repeated connect failures with misleading advice. Closing the app for a minute (the engine idles out) or restarting clears it.

## R6. Tester Xray output is never read

**Verdict: not a bug with the pinned Xray 26.11.9 (Run). Severity low.**

Code path (reasoning):

- `tester.rs:345`: `spawn` gives a child with piped stdout and stderr (`process.rs:75-85`). `pass` never reads them and drops the child at the end (`tester.rs:385`).
- The test config is `{"log":{"loglevel":"error"}}` with no `access` key (`config.rs:422`). `bound_proxy` uses loglevel `none`, also with no `access` key (`process.rs:185-189`).
- Spare Xray processes (`process.rs:89-116`) are piped the same way but print only a banner until they get a config.

Experiments (Run). Scratch folder `D:\tunray-audit-scratch\r6`, Xray `D:\tunray\core\cores\26.11.9\xray.exe`, config `fail.json`: two password SOCKS inbounds like the tester's, one VLESS outbound to `127.0.0.1:9` (refused) and one `freedom` outbound to a local `python -m http.server` on `127.0.0.1:47810`, loglevel `error`.

1. **Does loglevel `error` still print the access log?** Yes. With stdout sent to a file, 20 probes through the failing outbound produced only access lines, with no `[Error]` lines and nothing on stderr. Sample:

   ```
   2026/12/05 08:43:49.448937 from tcp:127.0.0.1:34052 accepted tcp:www.gstatic.com:80 [i0 -> o0]
   ```

   For 50 successful probes: `bytes for 50 successful probes: 4649` (about 93 bytes per connection). Startup prints 244 bytes (banner plus an `[Info] Reading config` line).

2. **Pipe size of a Rust std piped stdout on Windows.** `pipetest.exe cap` starts a child that writes 64-byte lines to an unread pipe and records the total after each write. Raw output, two runs:

   ```
   child wrote 65536 bytes into an unread std-piped stdout, still alive: true
   child wrote 65536 bytes into an unread std-piped stdout, still alive: true
   ```

   So the pipe holds 64 KiB, about 700 access lines.

3. **Does Xray block once that pipe is full?** `pipetest.exe` starts Xray exactly as the tester does (`run -config stdin:`, stdout and stderr piped and never read). It sends SOCKS5 CONNECT probes with a 5 s timeout, then kills Xray and drains the pipe. Raw output:

   ```
   probes ok: 3000 of 3000, first failure: None, alive: true
   stdout bytes held in pipe: 65500, stderr bytes: 0
   elapsed ms: 2700
   ```

   With 30000 probes (about 2.8 MB of log lines written into a full pipe):

   ```
   probes ok: 30000 of 30000, first failure: None, alive: true
   stdout bytes held in pipe: 65500, stderr bytes: 0
   working set samples: 21.0 MB, 110.8 MB, 118.5 MB, 122.0 MB, 128.0 MB, 127.5 MB, 127.4 MB, 127.8 MB, 127.5 MB, 103.5 MB, 103.5 MB, 58.4 MB, 59.2 MB, 59.2 MB, 59.6 MB, 81.3 MB, 85.5 MB, 85.5 MB, 85.5 MB, 86.5 MB, 92.7 MB, 92.7 MB, 92.7 MB, 93.6 MB
   ```

   Control run with `"access": "none"` (`noaccess.json`), 30000 probes:

   ```
   probes ok: 30000 of 30000, first failure: None, alive: true
   stdout bytes held in pipe: 214, stderr bytes: 0
   working set samples: 21.2 MB, 51.9 MB, 56.9 MB, 67.8 MB, 70.1 MB, 75.0 MB, 75.1 MB, 74.3 MB, 91.7 MB, 104.6 MB, 105.7 MB, 93.8 MB, 93.7 MB, 83.7 MB, 77.5 MB, 75.4 MB, 76.7 MB, 76.7 MB, 76.9 MB, 66.8 MB, 66.8 MB, 66.8 MB, 66.1 MB, 55.5 MB, 101.4 MB, 107.6 MB
   ```

Result: the pipe fills after about 700 connections and Xray keeps serving. Memory is in the same range with and without the access log, so the blocked log output is not piling up in memory. This Xray build does not block its connections on a full log pipe.

A test run makes one or two connections per server (`measure_delay` sends two GETs, `tester.rs:216-235`), and each run gets a fresh Xray.

Caveats:

- The result holds for Xray 26.11.9 only. A future core that writes logs synchronously would turn this into a real stall.
- Adding `"access": "none"` to the test config and to `bound_proxy` would remove the dependence on Xray's logger. It would also stop the tester's Xray from writing visited hosts into a pipe nobody reads.

All Xray PIDs started (13556, 3724, 3552, 13624, 4928, 16636, 13032) were killed or had exited. Afterwards only the pre-existing PID 8256 was running.

## R7. Supervisor restart ignores readiness

**Verdict: confirmed in code, little effect. Severity low.**

Code path (reasoning):

- `vpn-core/src/xray/process.rs:353-363`: after a crash, `let _ = wait_port(p, Duration::from_secs(8)).await;` discards the result. It then sends `Started`, sets `running = true` and keeps the new child.
- The restart also uses plain `wait_port`, without the TUN setup grace that the first start uses (`process.rs:303-308`, `TUN_SETUP_LIMIT`).
- `git log -S` shows the line has been there since the first commit (`f980474`).

Why the effect is small:

- No production code reads `Supervisor::running` or `CoreEvent::Started`. They are used only in `vpn-core/tests/engine.rs` and `tests/startup.rs`. The engine's watcher ignores `Started` (`daemon.rs:1139-1141`).
- If the restarted Xray exits (for example, its bind fails), `child.wait()` fires again, which counts as another restart and ends in `GaveUp` after 5 in 60 s (`process.rs:338-347`).
- An Xray that stays alive but never listens is not caught by the supervisor. In proxy mode the engine's health check (every 30 s, acting after two misses, `daemon.rs:1737-1760`) catches it and runs `recover_connection`.

User impact: up to about 35 s of a dead connection reported as connected, in the rare case where a restarted core hangs without exiting.

## R19. Conflict blocking is never triggered

**Verdict: not a bug. The behaviour is deliberate, and the checks left behind are dead code. Severity low.**

Code path (reasoning):

- `vpn-core/src/netenv.rs:132-155`: both conflict kinds set `blocks_tun: false`.
- So these never fire:
  - `daemon.rs:2149-2152` (`set_vpn_mode`)
  - `vpn-svc/src/vpn.rs:115-120` (`tun_conflict`) and its callers at `vpn.rs:483` and `vpn.rs:607`
  - the "blocks VPN mode" text in `vpnctl` and diagnostics
- `git log -S"blocks_tun: true"`: commit `322a33d` ("vpn: handle dial-up VPNs", 2 Dec 2026) changed the VPN-adapter conflict from `blocks_tun: true` to `false`. It also changed the text to "TunRay works alongside it: tests go around it where they can, and connections go through it when that is the only way out." `connect_vpn` handles another VPN by chaining through it or going around it (`daemon.rs:2200-2238`). This is a design change, not a regression.
- SYSTEM's registry hive: `netenv::scan(false)` calls `sysproxy::read_system()`, which reads the current user's proxy key. Inside the service, that is SYSTEM's own hive. The result only feeds a `SystemProxy` conflict, which never blocks and is only used for `find(|c| c.blocks_tun)` in the service. It has no effect beyond a wasted registry read and adapter scan.
- Leftover: the "OpenVPN runs alone because another VPN blocks Xray" branch (`vpn.rs:605-608`) can no longer be taken. OpenVPN still falls back to running alone through `NotFronted::Alone` (`vpn.rs:611-615`).

User impact: none. The dead checks could mislead a future change into thinking conflicts are enforced.

---

## Scratch files

- `D:\tunray-audit-scratch\pipetest\src\main.rs`: pipe size and Xray stall test.
- `D:\tunray-audit-scratch\pipelimit\src\main.rs`: pipe instance limit test.
- `D:\tunray-audit-scratch\r6\`: configs (`fail.json`, `noaccess.json`), raw outputs (`x.out`, `run30k.txt`, `run30k-noaccess.txt`, `drained.out`).

Build output is in `D:\tunray-audit-scratch\target`. Nothing was built in `D:\tunray\core\target`.
