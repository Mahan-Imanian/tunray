# TunRay reliability audit, round 2

Done on 5 December 2026 on `main`, from `1333c47` (the end of round 1) to ``bc7b9ed``. The PC has no admin rights,
and drive D: had about 2 GB free for most of the round. Nothing was pushed, released or published.

Round 2 set out to challenge round 1's fixes, close its open risks and say plainly what is still unverified. VPN
mode was not run live in either round. Every statement below about VPN mode on a real PC is code reading, a unit
test with simulated inputs, or an untested procedure, and is marked as such.

## 1. Confirmed outstanding issues from round 1

| Round 1 item | What round 2 found | Status |
|---|---|---|
| Port ownership: "if Windows can't say, it counts as before" | Confirmed: an unreadable or empty listener table made the port count as Xray's | Fixed (`2df0649`) |
| VPN mode counts as on after the adapter is merely up (quick start), and the traffic check can't tell traffic through the tunnel from traffic around it | Confirmed by reading `vpn.rs`. The quick path went live on `a.up` alone, with no address or route check | Fixed for Xray VPN mode (`ee4f72b`, `8d8d740`). OpenVPN on its own got a route check later (`5470ed7`), not live-verified, see 8 |
| A data file that can't be read is kept as a copy, but a locked or access-denied file gets no copy and the next save overwrites it. Copies pile up | Confirmed | Fixed (`88dade9`, `5ebf043`) |
| Error toasts close after 3.2 s, collapse line breaks and pass engine text through `t()` | Confirmed in the demo build | Fixed (`28c79c9`, `bc7b9ed`) |
| The supervisor's restart path uses the unchecked `wait_port` and ignores its result (R7) | Still true (`process.rs`, restart loop) | Fixed later (`b6c8547`, VPN-010 and VPN-011), not live-verified |

## 2. New issues found in round 2

Found by the independent review of the round-2 diff, and fixed before the final checks:

- One host route to 1.1.1.1 or 8.8.8.8 through another interface (another VPN's own DNS route, say) failed the whole
  start, although the code meant two targets to stop exactly that. Now a start fails only when no target is routed
  into the adapter (`8d8d740`).
- A failed lookup through the tunnel matched none of the "local failure" markers, so the engine turned it into "this
  server is blocked or offline" (`992d1e4`).
- Failure toasts that stay open never closed after a later connect succeeded, and the "Show all" button guessed at
  overflow from character counts (`bc7b9ed`).

Also found: deleting `profiles.json` on purpose now brings it back from `profiles.bak` at the next launch. That is a
side effect of recovering from `.bak`, and whether it's wanted is a product decision.

## 3. Upstream Xray issues

Full notes in `upstream-xray.md`. The pinned core reports commit `676eaf6`, the v26.11.9 tag.

- **#7387** (TUN start fails with "unable to set DNS > Access is denied"): closed upstream. The reporter traced it to
  damaged permissions on a Windows registry key. The related IPv6 change is already in v26.11.9. On a PC with that
  damage, VPN mode fails to start with no tunnel and no leak, and round 1's change now shows Xray's own error text.
  No change made.
- **#7533** (a UDP flow outlives its socket and can leave through `freedom`): open upstream, with no fix in any
  release. TunRay's config sends LAN, multicast and broadcast to `direct`, which matches the pattern in the issue.
  This is inferred from the config and Xray's source, not reproduced. No workaround was added without evidence.
  Test EV-017 in `elevated-tests.md` is how to check it.
- Also noted there: Xray's WFP leak filters go away while Xray is restarted by the supervisor. Inferred, not tested.

## 4. Elevated Windows test results

None run. The PC has no admin rights, a VPN-mode run would carry this PC's own connection, and the Windows 10 test
PC was offline for the whole round. `elevated-tests.ps1` (scripted cases EV-001 to EV-007, with a SYSTEM watchdog)
and `elevated-tests.md` (manual cases EV-010 to EV-018) are ready to run. The script was only checked to parse
(0 parse errors). It has never run, so its own steps are unverified too.

## 5. Changes

Each is its own commit on `main`.

| Commit | Change |
|---|---|
| `2df0649` core: never count an unknown port owner as ready | The listener owner is Xray, another app or unknown. Only Xray counts. Unknown and other keep waiting, and at the deadline the error says which. 7 unit tests |
| `28c79c9` ui: keep failure toasts open with their details | Connection failures stay until closed, other errors 12 s. Engine text sits in a technical box with Show all, Copy details and Open logs. Only exact known sentences are translated. Local failures say the problem is on this PC. 7 new strings in fa, zh and ru |
| `ee4f72b` svc: check the adapter and routes before VPN mode counts as on | New `readiness.rs`: the adapter named TunRay must be up with an address in this start's subnet, then Windows must route the test addresses into it (`GetBestRoute2`). Runs on the full, quick and fronted paths |
| `1e24b63` svc: log what VPN mode left behind after it ends | After a stop, any TunRay adapter still up and any test route still into it is logged |
| `2a6c5d0` svc: report failed lookups apart from failed traffic | A lookup of the test address through the system resolver runs before the request, with its own error |
| `88dade9` vpnd: never save over a held data file | New `store.rs`. A file that exists but can't be loaded (malformed, empty, cut short, locked, access denied) is held and never written that session. Saves write a synced temp file, keep `.bak`, then rename. One copy per broken file. Failed saves are shown |
| `5ebf043` vpnd: keep local-auth.json when it can't be read | The same for the local password file |
| `01d7038` vpnd: test a subscription update with a held server list | End-to-end test through the real subscription update |
| `9612163` changelog: note the held and backed-up data files | |
| `8d8d740`, `992d1e4`, `bc7b9ed` | The review fixes in section 2 |

`ee4f72b` on its own builds with one dead-code warning, because a helper it adds is first used in `1e24b63`. Plain
`cargo build` passes there, and `clippy -D warnings` doesn't until `1e24b63`.

## 6. Before and after

| Check | Round 1 end (`1333c47`) | Round 2 end |
|---|---|---|
| `cargo fmt --check` | pass | pass |
| `cargo clippy --workspace --all-targets -D warnings` | pass | pass |
| `cargo test --workspace` | 162 passed, 0 failed, 3 ignored | 187 passed, 0 failed, 4 ignored (the 4th is the on-demand start bench) |
| Startup suite VPN-001 to VPN-009 | 9 passed | 9 passed |
| Tauri shell clippy | pass | pass |
| UI `tsc -b` | pass | pass |
| UI `oxlint src` | 19 warnings, 0 errors | 19 warnings, 0 errors, none in changed files |
| UI `vite build` | 1 chunk-size warning | 1 chunk-size warning |
| Release build of the engine crates | not run in round 1 | pass (`cargo build --release --workspace`, 2 m 41 s) |

No existing test was removed or weakened. The two round-1 load tests moved from `daemon.rs` into `store.rs` with the
same names and assertions. One existing assertion block (`a_port_that_did_not_open_is_not_blamed_on_the_server`)
gained three lines. New tests: 7 for port ownership, 4 for readiness, 14 for data files.

The data-file tests were checked against the bug: with the held check turned off for one run, 7 of them failed.

UI checked by eye in the demo build (`?demo&fail=local`): the title, the "problem is on this PC" lines, the
clamped detail box with Show all (shown because the text really overflowed), Copy details and Open logs. Not checked
by eye: that a failure toast closes when a later connect succeeds, because the demo can't switch from failing to
working without a reload.

## 7. Performance

Supervisor start time with the real pinned Xray (`startup_bench.rs`, release build, 30 starts per run after a warm-up
start, 600 ms apart), run alternately on the same PC:

| Code | Run | min | median | p90 | max |
|---|---|---|---|---|---|
| `54286e6` (before both rounds) | 1 | 3.3 ms | 3.8 ms | 5.1 ms | 5.4 ms |
| `9612163` | 1 | 3.5 ms | 3.8 ms | 4.0 ms | 5.3 ms |
| `54286e6` | 2 | 3.2 ms | 3.8 ms | 4.4 ms | 4.7 ms |
| `9612163` | 2 | 3.2 ms | 3.8 ms | 4.8 ms | 5.1 ms |

No measurable change from the ownership check. An earlier single run of the baseline gave a 10.8 ms median while
other builds were running, so it isn't used.

Not measured: VPN-mode start time. The new checks add, at most, the time Xray takes to give the adapter its address
after bringing it up (the quick path used to skip that), one listing of adapters and two route lookups. A route
Windows can't read makes a start wait the full 3 s route limit. EV-004 in the elevated script records the median
start time when it's run.

## 8. Remaining risks

- **VPN mode, live**: everything in section 4.
- **OpenVPN on its own** now gets a route check before going live when its config or the server sets
  `redirect-gateway` for IPv4 (`5470ed7`). TunRay adds `redirect-gateway def1` to configs without one, so in practice
  the check nearly always runs. It wasn't run live (EV-020).
- **IPv6**: a route through another interface is only logged, not failed. Xray gives the adapter only a link-local
  IPv6 address, and whether Windows then sends IPv6 around the tunnel wasn't checked live.
- **The adapter address**: the check expects Xray to give the TunRay adapter an address inside the subnet in its
  `gateway` setting. That's how Xray's config reads, but it wasn't seen on a live adapter in this round.
- **R7**: fixed later (`b6c8547`). A restart is judged by the same readiness check as the first start, and a failed
  one counts as another stop. Covered by VPN-010 and VPN-011 with the fake core, not live-verified (EV-019).
- **R2**: fixed later (`af2bbf0`). A dropped link to the service no longer shows VPN mode as Off. The engine asks the
  service again for up to 30 s and goes Off only when it really stopped. Unit-tested, not live-verified (EV-021).
- **Xray #7533** and the WFP gap during restarts (section 3).
- **Data files**: a real full disk, power cut or crash was simulated with test hooks, not done. Replacing a file that
  another app holds open with delete sharing wasn't tested. Deleting `profiles.json` brings it back from `.bak`.
- **Engine-side cause codes**: done later (`c8cdd5b`, `f6b327a`). Failure notices carry a cause code, and the UI
  gives a specific reason and next step for it. Notices without one still use the old diagnosis.

## 9. Tests not executed, and why

- Not run: every elevated case (EV-001 to EV-024), because the PC has no admin rights, VPN mode there would carry
  this PC's own connection, and the test PC was offline.
- Not run: the user's Shadowsocks server on port 2083, because it wasn't available.
- Not run: the installer, the updater and a Tauri bundle build, because they weren't changed and D: had too little
  space for a bundle.
- Not run: a failure toast closing after a later successful connect, by eye, for the reason in section 6.
- Not run: Linux or macOS builds. TunRay and its CI are Windows only, and the ownership tests are Windows only.
