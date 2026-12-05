# TunRay reliability audit: final report

Audit of `main` at `54286e6` (TunRay 0.2.7), done on 5 December 2026 on a Windows 11 PC without admin rights.
The baseline is in `baseline-report.md`, the architecture map in `architecture.md`, the suite in `test-suite.md`,
and the raw evidence in `baseline/`, `after/` and `evidence/`.

## A. Baseline

- All existing checks passed before any change. Core: fmt, clippy and tests (146 passed, 0 failed, 3 ignored).
  Tauri shell: clippy. UI: tsc, oxlint (19 warnings, 0 errors) and vite build (one large-chunk warning).
- `architecture.md` maps the five crates, the Tauri shell, the three modes, the Xray lifecycle, OpenVPN, routes, DNS,
  the system proxy, recovery, imports, subscriptions, the tester, rules, the installer, the updater and
  diagnostics, with a feature inventory, a traceability matrix and 24 risks found by reading the code.
- Gaps found in coverage: there are no UI tests, and the connect state machine, subscriptions, the updater, the
  installer and everything that needs admin rights have no automated tests.

## B. Reproductions

| Finding | How it was shown | Status |
|---|---|---|
| The reported "Xray did not open port 64067 within 8000 ms" in VPN mode | Xray 26.11.9's source (tag) plus 100 measured starts of the pinned core (XR-008): tagged inbounds start in random order, so with TunRay's config the TUN started before the SOCKS port in 10 of 40 runs. Xray's TUN setup retries up to 15 times, 1 s apart, before any later inbound listens. A fake core that acts this out fails on the baseline with the exact message after 8022 ms (VPN-001) | **Simulated, not reproduced.** The user's server and an elevated VPN-mode run weren't available here. The mechanism is shown, but not that it was the cause on the user's PC |
| Xray's own error text is lost on a failed start | VPN-002, VPN-003, VPN-009 on the baseline: errors carried only "exit code: 23" or the port number | Confirmed (executable) |
| Another app's listener on the picked port counts as Xray being ready | VPN-005 with the real core: start returned Ok while Xray failed to bind. XR-002 measured the connect succeeding 236 to 255 ms in, before Xray exited | Confirmed (executable) |
| Check-then-bind port picking | XR-002 and XR-003: the race is real, but it hit 0 times in 1000 picks here, because Windows hands out ports in sequence | Confirmed as a mechanism, rare here |
| A data file that fails to parse loads as empty, and the next save (about 20 s after launch if a subscription is due) overwrites it | Code reading (R9 in `evidence/risk-verification.md`) | Confirmed by reading, not run against the engine |
| The Whole PC port is picked once and never checked again | Code reading (R5) | Confirmed by reading |

Other risks in `architecture.md` were checked in `evidence/risk-verification.md`. R4 and R19 aren't bugs as
described. R6 (the tester never reads Xray's output) didn't block Xray in a 30,000-request test. R1, R3 and R7
are real with low impact, and R2 is real with low to medium impact. They were left as they are (section F).

## C. Changes

Each is its own commit on `main`. None is pushed.

| Commit | Change | Why |
|---|---|---|
| `eadfd01` core: keep Xray's own errors from a failed start | While Xray starts, its error lines are kept, and a failed start ends with "Xray said: ..." | Nobody listens to Xray's output until the start returns, so the reason was dropped |
| `8b9eae5` core: count a port as ready only when Xray owns it | A successful connect counts only if the Windows TCP table shows Xray's PID listening on the port. If Windows can't say, it counts as before | Another app on the port answered in Xray's place |
| `d130043` core: wait while Xray retries its TUN setup | After 8 s, a start goes on waiting while Xray reports TUN setup retries, for 16 s more at most | Fix for the reported bug, sized to Xray's own 15 retries 1 s apart. Xray exits by itself when its retries run out |
| `5c87860` core: keep Wintun's stderr lines in start errors | Lines Xray's process writes to stderr are kept too | XR-008 showed Wintun writes its failures there without a log level |
| `2c92e6e` vpnd: keep data files that fail to load | A data file that exists but can't be parsed is copied to `<name>.unreadable-<time>.json` before the defaults are used | The next save would destroy it |
| `e2c9c8f` vpnd: pick a new proxy port when the old one is taken | Before a new connection the cached Whole PC port is checked, and a new one is picked if it's taken. While connected it stays the same | Whole PC kept failing until the engine restarted |
| `912ba13` vpnd: don't blame the server for local start errors | `plain_error` leaves local start failures unchanged | Found in review: Xray's appended text ("unable to set DNS", "EOF") made a local failure read as a server fault |
| `edfe7eb` core: keep waiting once Xray retries its TUN setup | Any retry line now holds the wait, not only one from the last 2.5 s | Found in review: a retry slower than 1.5 s would break the hold |
| `1286106` core: keep warnings and crash stacks out of start errors | Warnings and Go stack frames are no longer kept | Found in review: warnings can name visited sites, and a stack pushed out the panic line |
| `a47b071` vpnd: check the proxy port on loopback and after a toggle | The Whole PC port check always tests 127.0.0.1, and also runs when Whole PC is turned on in a live session that doesn't hold the port | Found in the second review: with LAN access on, another app on 127.0.0.1 got the Windows traffic, and a toggle reused a released port unchecked |
| `71d6009` vpnd: log data files kept after a failed load | The note about the kept copy goes to the engine's log (Logs and the diagnostics report) | Found in the second review: `tracing` output from the engine isn't saved anywhere |
| `71c52e4` vpnd: keep the plain message for a taken local port | A bind conflict gets "A local port is already taken by another app" again | Found in the second review: the `plain_error` fix had made that branch unreachable |

The suite and the fake core (`ea07eae`), the changelog (`7f8ed68`, `974b9d9`) and the audit documents are in
separate commits. The first two commits of the second review's fixes were also built on their own
(`cargo check -p vpnd --all-targets` in a temporary worktree) to make sure each commit compiles.

No timeout was raised across the board. App mode and the tester never see TUN retry lines, so their limits are
unchanged. Only a VPN-mode start whose Xray reports TUN retries waits longer.

## D. Before and after

The same suite file was run on the baseline code (`baseline/suite-final.txt`, production code swapped back to
`54286e6`) and on the final code (`after/suite.txt`). The only edit to the suite between runs was `cargo fmt`
layout, plus VPN-009, which was added after the baseline report and run on both.

| ID | Baseline | After |
|---|---|---|
| VPN-001 slow TUN setup | FAIL (gave up at 8022 ms) | pass |
| VPN-002 exit says why | FAIL | pass |
| VPN-003 stuck core shows its error | FAIL | pass |
| VPN-004 endless retries still end | pass | pass (ends at about 24 s) |
| VPN-005 another app on the port | FAIL (false ready) | pass |
| VPN-006 normal start | pass | pass |
| VPN-007 no visited sites in errors | pass | pass |
| VPN-008 restart after a kill | pass | pass |
| VPN-009 Wintun's stderr kept | FAIL | pass |

Baseline: 4 passed, 5 failed. After: 9 passed, 0 failed.

## E. Verification

On the final tree (`after/`):

| Check | Baseline | After |
|---|---|---|
| `cargo fmt --all -- --check` | pass | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass | pass |
| `cargo test --workspace` | 146 passed, 0 failed, 3 ignored | 162 passed, 0 failed, 3 ignored (146 earlier tests, 9 suite cases, 7 new unit tests), on `974b9d9` |
| Startup suite | 4 passed, 5 failed | 9 passed, 0 failed |
| Tauri shell `cargo clippy -- -D warnings` | pass | pass (`after/shell-clippy.txt`, run after the first four commits. The shell depends only on `vpn-ipc`, which no commit touched) |
| UI `tsc`, `oxlint`, `vite build` | pass | Not rerun, because no file under `ui/` changed |

Every earlier test still passes, and none of them was edited or weakened. One existing assertion block in
`daemon.rs` (`a_port_that_did_not_open_is_not_blamed_on_the_server`) gained three lines for the `plain_error` fix.

Reviews: two independent review passes went over the diff without being given the reasoning behind it. The first
found the `plain_error` regression, the 2.5 s retry window, the narrow privacy filter and a test that could flake.
All four were fixed (`912ba13`, `edfe7eb`, `1286106`). The second went over the three vpnd commits and found the
loopback check, the toggle case, the unsaved log note and the lost port-conflict message. All four were fixed
(`a47b071`, `71d6009`, `71c52e4`). Its two minor points are listed in F.

Modes retested: App ports and the tester share the changed start code, and are covered by the existing engine tests
against the real core (all pass). Whole PC's port change is covered by a unit test. VPN mode itself wasn't run, see F.

## F. Outstanding

Not tested here, and why:

- **VPN mode, OpenVPN, Wintun as SYSTEM.** This PC isn't elevated. Starting the installed service would use the
  user's install, and a VPN-mode run sends this PC's traffic through the tunnel, which must stay up. So the fix for
  the reported bug is shown on a simulation and on Xray's source, not on a live VPN-mode start. To confirm it, run
  one VPN-mode connect with the new build on a PC that had the error, and read the error or `svc.log` if it still
  fails: it now carries Xray's or Wintun's own words.
- **The user's server** (Shadowsocks on port 2083) wasn't available.
- **Installer and updater** weren't run.

Left as they are:

- If the TUN start blocks without printing anything (XR-008 points at Wintun's device installation lock as one
  possibility), the wait still ends at 8 s. The error now includes whatever Wintun printed on stderr.
- The ready check covers the waited port only. A taken HTTP port, or a TUN failure just after the SOCKS port opens,
  still gives a few milliseconds where Xray looks ready. The supervisor then sees the exit.
- Worst case for a failing VPN-mode start is now about 24 s, and about 48 s when the engine retries through or
  around another VPN.
- An unreadable data file is kept and written to Logs, but no notice pops up, because the window isn't listening
  yet when the engine loads its files. A file that can't be read at all (locked, access denied) gets no copy, as
  before. With a broken file and no save in between, every launch keeps another copy.
- R1 (an engine pipe error skips proxy cleanup, fixed at next start), R2 (a dropped service link shows VPN mode Off),
  R3 (log lines can arrive out of order), R7 (a restart's readiness result is ignored). A possible busy loop in the
  engine's pipe accept was reasoned about but not reproduced (`evidence/risk-verification.md`, R1).
- The UI shows the raw engine error for local failures in a toast that closes after 3.2 s and collapses line
  breaks. Error text used as a translation key never matches, so other languages see English.
- Tests that need Xray skip themselves when `core/cores` is missing. CI fetches the cores, so they run there.
- `fake_xray` is looked up in the debug target folder. A `--release` or cross-target run of the suite needs
  `cargo build -p vpn-core --examples` with the same flags first.
