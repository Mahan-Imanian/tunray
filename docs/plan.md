# Build plan

Status: proposed on 2026-11-25. Builds on `direction.md`, the research in `research/`, and the hybrid UI direction, which was scored by an independent critic over three rounds (`research/critic-hybrid-r3.md`).

## What we are building

A Windows desktop proxy client that:

- uses Xray-core as the engine for every profile type it supports, including VLESS + REALITY + Vision and XHTTP;
- is familiar to NekoRay, Throne and v2rayN users: a server table, right-click actions, multi-select, testing, subscriptions and logs;
- is simple enough for anyone, through progressive disclosure: one obvious path for beginners, and every power control one click, key or right-click away, never on screen by default;
- is faster and lighter than the competitors, with stated budgets that are measured on every release;
- is engineered so that the failures that fill competitors' issue trackers are impossible by design, each covered by a test.

## Architecture

```
vpn-app.exe (Tauri 2, unprivileged)        vpnd.exe (Rust Windows service, LocalSystem)
  React UI (hybrid design)  ── named pipe ──  profile store, subscription parser
  no network or privileges     typed RPC      Xray manager (pinned core, staged updates, rollback)
                               (IDs, no       tester (TCP ping, real delay, speed) via Xray
                                paths)        TUN (Xray native, Wintun), WFP filters, DNS (NRPT)
                                              change journal, crash recovery, conflict detector
                                              health monitor, fallback ladder, sleep/resume
```

- **Two processes, least privilege.** The UI never runs elevated, and the service never renders UI. The pipe has a DACL that admits only the interactive user and administrators. It accepts typed requests that name profile IDs, never file paths or binaries. This closes the privilege-escalation hole seen in Clash Verge Rev's service mode.
- **The core runs out of process.** Xray runs as a child of the service, so a core panic is a restartable event, not a crashed app. This is the lesson of Hiddify 5.9.15.
- **One engine.** Xray-core handles every profile, pinned to a tested version. mihomo is an optional fallback core per profile, added later, behind a setting. No sing-box: it fails on REALITY against current Xray servers and has no XHTTP.
- **TUN from Xray.** Xray's native TUN (Wintun + gVisor) runs with `autoOutboundsInterface` set, so the core's own sockets are bound to the physical adapter. Loop prevention never relies on matching process paths, the cause of NekoBox PR #361. A sing-box TUN in front of Xray stays a fallback, enabled only if the soak test fails.
- **Stack.** Rust (tokio, windows-rs, serde) for the service. Tauri 2 for the shell. React 19 and the hybrid design (shadcn/Base UI, motion, TanStack Table and Virtual) for the UI.

## Performance budgets

These are release gates, measured on this laptop (i5-9300H) in a release build.

| Metric | Budget | Competitor reference |
|---|---|---|
| Installer size, without cores | ≤ 15 MB | Electron clients 80–150 MB |
| Cold start to interactive | ≤ 800 ms | |
| UI memory at idle (WebView2) | ≤ 120 MB | |
| Service memory at idle | ≤ 25 MB, plus Xray | |
| CPU at idle, connected | < 0.5% | Clash Verge Rev traffic graph about 20% (#5361) |
| Smooth scrolling with 10,000 servers | 60 fps, ≤ 40 DOM rows | none documented |
| Real delay test of 500 servers | ≤ 30 s, with concurrency set by the user | Throne fixed at 10 threads |
| Connect time on a known-good server | ≤ 1.5 s to verified reachability | |
| Teardown after disconnect or crash | routes, DNS, proxy and filters all restored, verified | many leave them behind |

## Mistakes register

Every row is a known competitor failure with a source. Each becomes an automated test, or a manual check where automation can't reach.

| # | Mistake (source) | Our design rule | Test |
|---|---|---|---|
| 1 | Core traffic loops back into TUN: upload with zero download (NekoBox PR #361, Throne #1513, sing-box #4455) | Bind outbound sockets to the physical interface; never match on process path | With TUN on, check that Xray's sockets sit on the physical adapter and that traffic flows both ways |
| 2 | DNS through the proxy deadlocks the TUN reader (NekoBox PR #360) | DNS never runs on the packet-reader path; DoH from the core, with a bounded timeout | 1,000 parallel lookups through TUN with no stall |
| 3 | DNS leaks through Windows multi-homed resolution (sing-box and Throne docs) | Strict route plus a WFP block of port 53 outside the tunnel | A leak test sees only the tunnel's resolver |
| 4 | Leftover Wintun adapters, routes and proxy after a crash (v2rayN #10368) | A change journal is written before every OS change and replayed when the service starts | Kill the service mid-connection, restart, and diff the system state against the baseline |
| 5 | Wi-Fi drops or a second TUN client fights over routes (seen on this laptop) | A conflict detector refuses to start TUN while another VPN or TUN adapter is active; `0.0.0.0/1` and `128.0.0.0/1` routes leave the default route alone | Start with v2rayN's TUN active: we refuse with a named reason |
| 6 | Hard-coded TUN subnet clashes with Hyper-V or WSL (v2rayN #9810) | Pick the TUN subnet automatically, avoiding any range in use; vEthernet is exempt | With Hyper-V on, TUN chooses a free range |
| 7 | A core update breaks every user (sing-box 1.12 schema; withdrawn Xray builds) | Pinned core, staged update channel, automatic rollback if the health check fails | Install a deliberately broken core and confirm it rolls back on its own |
| 8 | Core panic takes the app down (NekoBox #357) | The core runs out of process and is supervised with backoff; the UI shows a plain-language error | Kill the Xray child process: the service restarts it and the UI explains what happened |
| 9 | REALITY handshake fails because the client strips the ML-KEM key share (sing-box #4520) | Xray handles REALITY | Connect to Xray 26.9.8+ REALITY servers (the user's real profiles, local test only) |
| 10 | A new server field rejects the whole subscription (Hiddify #2161) | The parser tolerates unknown fields and reports, per link, what it couldn't parse | A fuzz corpus of links and subscription formats |
| 11 | A failed server shows "Connected" (critic round 1) | Report connected only after a verified reachability probe | Connecting to a dead server never shows "Connected" |
| 12 | Switching servers drops the working tunnel | Keep the current tunnel until the new one passes its probe | Switch to a dead server and stay connected |
| 13 | Unauthenticated local SOCKS port that any local app can use (2026 disclosures) | Random port plus authentication; the core API is loopback-only with a token | Probing the port without credentials is refused |
| 14 | Proxy left on after a crash or shutdown | Journal plus a shutdown hook | Same as #4 |
| 15 | Test tools with no progress, no cancel and a fixed concurrency (competitor-controls §6) | Progress and ETA, cancel that keeps partial results, a concurrency setting | A UI test on 500 servers |
| 16 | Shortcut clashes (NekoBox Ctrl+S and Ctrl+E) | A single shortcut registry with a clash check at build time | A unit test |
| 17 | Raw core errors shown to users (Hiddify #1936) | An error map from core messages to cause and fix, with a sanitised diagnostics bundle | Each mapped error shows its plain text |
| 18 | SmartScreen and Defender flags on the cores (Xray #4427) | Signed binaries, unmodified upstream cores with hashes checked, a reputation plan | Manual check on release |
| 19 | IP check polls third parties constantly (Clash Verge Rev #8299) | Checks run only when asked, against one endpoint the user can choose | A network trace at idle shows no calls |
| 20 | Expensive traffic graphs (Clash Verge Rev #5361) | One canvas updated at 1 Hz, paused while hidden | CPU budget above |

## UX principles (keep from the hybrid, extend)

1. **One obvious path.** Paste a link or subscription, test runs on its own, pick a working server, connect. A beginner never has to see a protocol name.
2. **Familiar power.** NekoRay-style table columns, right-click on everything, multi-select with bulk actions, Ctrl+K palette, and every action available by keyboard, all listed on a "?" sheet.
3. **Progressive disclosure.** Advanced fields (SNI, fingerprint, mux, routing rules, DNS) live in the inspector and Settings, collapsed by default. A Pro switch only adds columns and the log drawer; it never changes how the app works.
4. **Honest state.** One status strip shows the effective mode (TUN or proxy, routing, DNS, the core in use) and is never wrong. "Protected" only after verification.
5. **Every country.** i18n from day one: English, Persian (RTL), Chinese and Russian first. Local routing presets (Iran, China, Russia direct lists) as opt-in rule sets. Updates and subscriptions can be fetched through the tunnel or mirrors.
6. **Accessible by default.** WCAG AA contrast, full keyboard use, screen-reader names, reduced motion, and text that scales.

## Milestones

| # | Milestone | Done when |
|---|---|---|
| M1 ✓ | **Engine core:** Rust workspace (`vpnd` service plus a CLI), link and subscription parser, Xray manager, TCP ping and real delay tester, proxy mode | The CLI imports the user's subscription, tests it, and connects through Xray in SOCKS/HTTP mode; registers 7, 8, 9, 10 and 13 pass |
| M2 ✓ | **App shell:** Tauri 2 app with the hybrid UI wired to the service over the pipe; system proxy mode; import, test and connect for real | All Servers-screen flows run against the real service; performance budgets measured |
| M3 | **System integration:** TUN, WFP kill switch, DNS, change journal, conflict detector | Registers 1–6, 11, 12 and 14 pass; Xray TUN soak test (load, sleep and resume, crash) |
| M4 ✓ | **Resilience:** health monitor, fallback ladder, reconnect after sleep or network change | Pulling the network or sleeping the laptop recovers without user action |
| M5 | **Remaining screens:** Overview, Rules (with a rule from a connection), Connections, Logs, Settings, i18n/RTL | Pages done to the critic's 9+ bar |
| M6 | **Ship:** signed installer, Ed25519-signed updater, diagnostics bundle, README, licence | A clean install on a fresh Windows user account works first time |

M1 needs no admin rights and touches no system networking, so it is safe to build and test alongside v2rayN. M3 is the risky step: it changes routes and DNS, and earlier TUN experiments on this laptop dropped the Wi-Fi. It will start only after you agree a test window.

## Progress

- **M1 done on 2026-11-25.**
  - **Offline tests:** 17 pass: 9 parser, and 8 engine tests covering registers 7, 8, 9 (config validation), 10, 11, 12 and 13, plus the real-delay tester.
  - **Live check:** imported your 5 v2rayN profiles locally and real-delay tested all 5 through Xray 26.11.9. All work, including REALITY over TCP and REALITY over XHTTP. `vpnctl connect fastest` carried real HTTPS traffic.
  - **Found along the way:** newer v2rayN versions store the VLESS UUID in the `Password` column, not `Id`. Xray 26 also blocks loopback targets in freedom by default; the test harness allows them explicitly.
  - **Open, scheduled for M3:** a Job Object, so Xray can never outlive the service.
- **M2 done on 2026-11-25.**
  - **Engine:** `vpnd` runs once per Windows user behind a local-only named pipe, holds the server list and results, and pushes state, test progress and notices. System proxy uses a journal that is flushed before any change; a force-killed engine restores your previous proxy settings on its next start (register 14, checked live). Import from v2rayN is built in. 19 offline tests pass.
  - **App:** a Tauri 2 shell starts the engine when needed and relays requests and events. The hybrid Servers screen runs on real data: import (paste, subscription URL, v2rayN, Ctrl V anywhere), real delay tests with progress and Stop, connect, switch, disconnect and the system-proxy switch. In a plain browser it falls back to labelled demo data.
  - **End to end on your 5 servers, driven through the app's own UI:** Test all finished in about 2.4 s; connect verified in about 1.9 s; turning on system proxy reopened the session while keeping you protected; a switch kept the old server until the new one verified (about 2.3 s); disconnect put the registry back to off.
  - **Budgets, after a tuning pass (release build, this laptop, medians):**

    | Budget | Target | Measured | Verdict |
    |---|---|---|---|
    | Installer | ≤15 MB | 12.8 MiB NSIS installer with the app, `vpnd` and Xray (LZMA) | Met |
    | Window on screen | ≤800 ms | about 80 ms; the frame is dark from the first frame, so there is no white flash | Met |
    | Server list on a cold start | ≤800 ms | about 1.3 s; WebView2's own browser process takes about 0.95 s of it, and the page and engine about 0.3 s | Over; this is WebView2's floor on this laptop |
    | Reopening from the tray | ≤800 ms | about 0.1–0.2 s to the window; about 1.2 s to content after the web view was unloaded | Met for the window |
    | UI memory, window open | ≤120 MB | about 159 MB private (was about 277 MB) | Over by about 40 MB |
    | UI memory, in the tray | ≤120 MB | about 160 MB for the first 5 minutes, then about 5 MB private (27 MB working set) once the web view is unloaded | Met after 5 minutes |
    | Engine memory | ≤25 MB | about 2 MB private, 7 MB working set while idle | Met |
    | 10,000 servers | 60 fps | 60 fps while scrolling (p95 16.8 ms), 20 rows in the DOM, sort about 26 ms, search about 38 ms | Met |

  - **What changed to get there:**
    - Kept the design-comparison pages and their fonts out of the shipped bundle (2.5 MB → 0.7 MB).
    - Showed the window at once with a dark background instead of waiting for the page.
    - Ran WebView2's GPU work inside its browser process (`--in-process-gpu`). This keeps 60 fps scrolling and cuts about 120 MB. Turning the GPU off saves another 30 MB but drops long-list scrolling to 30 fps, so it was rejected.
    - Closing the window now sends the app to the tray. The page is suspended and WebView2 is asked for less memory; after 5 minutes the web view is unloaded. The engine keeps the connection the whole time. Quit in the tray menu disconnects and stops the engine.
    - Lists over 300 servers are virtualized; smaller lists keep the reorder animation.
    - The installer bundles `vpnd` and the pinned Xray. Engine data moved to `%LOCALAPPDATA%\app.vpn-app.desktop` (moved automatically), because a per-user install puts the program in `%LOCALAPPDATA%\vpn-app`.
  - **Closed after the tuning pass:** the system-proxy choice is now remembered across restarts.
  - **Carried forward:** decide whether to accept about 160 MB with the window open; click through the installer and Quit in the tray by hand.
- **M6 groundwork (2026-11-25):**
  - A diagnostics report, saved from Settings › Help to the Downloads folder. It strips server names, addresses, SNI, host and path values, UUIDs, IPv4 and IPv6 addresses and ports; unit-tested. A live report from your setup contained none of your servers' identifying strings, no IPs and no IDs.
  - A rotating engine log file (about 1 MB plus one old file) in `%LOCALAPPDATA%app.vpn-app.desktoplogs`, so the history survives a crash.
  - **Still needs decisions from you:** the final name (for the installer, repo and bundle id); a code-signing certificate; where releases are hosted (the signed updater needs a URL and an Ed25519 key); and the licence.
- **M4 done on 2026-11-25 (proxy and system-proxy modes; VPN mode inherits it once M3 lands):**
  - **Detection:**
    - Health check every 30 s through the live server; a miss is checked again after 5 s.
    - Sleep is detected as a gap of more than 10 s between the engine's one-second ticks.
    - Network changes are detected by watching the active adapters and their addresses every 5 s. Link-local and down adapters are ignored, so idle virtual adapters can't trigger it.
  - **Recovery ladder:** reconnect the same server, then up to three servers that passed their last test, fastest first. The live session stays up until a replacement passes its check (register 12). A setting turns off switching to other servers.
  - **Noise:** failed attempts during recovery go to the log; only the outcome becomes a notice.
  - **Checked live on your servers:** with the check pointed at an unreachable address, two misses started recovery after 36 s. It tried the same server and three fallbacks, kept the working session, and reported "Your server isn't answering" after 50 s.
  - **Not checked live:** the successful "Reconnected" and "Switched to …" outcomes need only one server to fail. Their ordering is unit-tested, as are sleep detection and the network signature. A real sleep and a real Wi-Fi switch still need a hands-on check.
- **M5 screens, first pass (2026-11-25), ahead of M3 and M4 because VPN mode waits on a test window:**
  - **Overview:** the status hero with an always-visible mode strip (mode, routing, engine), a health chart from the engine's 30-second check, a server summary with "Connect to fastest", top sites and local ports. Copied proxy URLs include the session password.
  - **Rules:**
    - Add a site or range in plain words; it's normalised and validated by the engine.
    - Rules can be reordered, switched off and deleted. Global mode, four presets that need no downloads, and a "where would a site go?" check.
    - Saving reconnects a live session so the rule applies at once.
  - **Activity:** built from Xray's access log, aggregated per site and pushed at most once a second. Each row shows its route and the rule that matched, and turns into a rule in one click. This is the "routing from context" gap no competitor fills. The engine's own probes are left out.
  - **Logs:**
    - Level chips with counts and a text or regex filter.
    - Following pauses when you scroll up and shows "N new lines".
    - Copy hides IP addresses and IDs by default.
  - **Settings:** the system proxy, test concurrency and timeout, test address, engine integrity, a privacy statement and the shortcut list. Changes save as you make them.
  - **Checked in the real app on your servers:**
    - Activity filled from real browsing.
    - A rule made from Activity sent example.com direct.
    - The Iranian preset and the site check worked.
    - Nothing overflows at the 960 px minimum width.
    - Animations and scrolling stayed smooth.
  - **Fixed along the way:**
    - Every engine error in the desktop app read "Request failed"; the shell now shows the engine's message.
    - Warnings and successes now use the right toast style.
    - Scrollbars now follow the dark theme.
  - **Not done:** drag-to-reorder for rules (arrows for now).
  - **Languages (added later the same day):** English, Persian (right to left, Vazirmatn loaded only when Persian is on), Chinese and Russian, picked in Settings. Every page, dialog and toast was checked in each language in the real app. Right to left mirrors the route, switches, sliders, arrow keys and toasts, and keeps addresses, ports and delays left to right.
  - **More importers:** Add servers lists other apps found on the PC (v2rayN, NekoRay, Throne, Clash Verge, FlClash, Clash Party, Hiddify) and imports their profiles; whole Clash and sing-box configs can be pasted. v2rayN (5 of 5) and a NekoRay config folder (5 of 5) were checked on real installs; the rest follow each app's source. Newer NekoBox stores profiles in LevelDB, which isn't read; the app explains that.
  - **Command palette (added later the same day):** Ctrl K, or the search entry at the top of the sidebar. It covers connect to the fastest or any working server, disconnect, App ports or Whole PC, test all, add servers, and every page. Checked in the real app with key presses.
  - **Speed and behaviour pass:**
    - The chart library is replaced by a small SVG sparkline; the Overview chunk went from 334 KB to 9 KB.
    - All pages preload in idle time, so switching pages takes 19–71 ms, measured.
    - Closing the window quits the app and engine in about 0.4 s when not connected, and goes to the tray only while connected. Both cases were checked live.
    - Reduced-motion handling is removed at the owner's request; the app has few animations, all short.
  - **Design pass after "still generic" feedback:** three component directions were scored by an independent critic over two rounds (`docs/research/critic-components.md`). The app now uses a route-based connection module, underline tabs for filters, a choice control for real choices, and hairline levels instead of boxed cards. Settings has a section rail. The window fits exactly at every size checked, from 960×600 to 2560×1400.
- **M3 groundwork (2026-11-25), done without touching routes, DNS or adapters:**
  - **Design change:** Xray's own TUN does more than planned. It writes the routes (`autoSystemRoutingTable`), binds its sockets to the physical adapter (`autoOutboundsInterface`, register 1), and adds WFP leak filters (`autoSystemWfpBlockLeak`, register 3) that it removes on exit, even after a crash. Its Wintun adapter also goes away with the process. So the engine's own journal only covers what Xray restores on a clean stop: the "weak host send" setting on the physical adapter. The service still owns the system proxy journal, the conflict check, and the decision to start.
  - **Job Object:** every Xray child joins a kill-on-close job, so Xray dies with the engine. Checked live: force-killing `vpnd` while connected left no `xray.exe` behind.
  - **Conflict detector (register 5):** a read-only scan of adapters, known VPN or proxy apps, and a Windows proxy set by someone else. It takes about 15 ms. On this laptop it finds the active Hotspot Shield WinTun adapter (blocks VPN mode) and the running Hotspot Shield app. Adapters that are down, Hyper-V, WSL and our own adapter are ignored. The app shows a short note in the connection card, and `vpnctl env` prints the full scan.
  - **TUN subnet (register 6):** picks a free /30, starting at 172.19.0.0/30, avoiding every range in use and 100.64.0.0/10.
  - **VPN-mode config (registers 1, 2, 3, 5):** `tun_config` adds a TUN inbound with /1 routes that leave the default route alone. DNS is answered by Xray over DoH through the proxy, and private ranges stay direct. Xray 26.11.9 accepts it (`vpnctl config <n> --tun`, and a test). The check runs unelevated and was confirmed to leave the route table and adapters unchanged.
  - **Wintun:** 0.14.1, signed by WireGuard LLC, pinned by hash and bundled next to Xray. The installer is now 13.0 MiB.
  - **Change journal (register 4):** write-ahead and flushed before each change. The first value recorded wins, it restores newest first, and anything that fails to restore is kept for the next start. Tests use a fake system; reading the real setting works without admin.
  - **Tests:** 27 pass, clippy clean.
  - **First live run, 2026-11-25 (hidden, elevated, Hotspot Shield left on at your request):** `vpnctl tun-test` ran VPN mode chained through Hotspot Shield's adapter, with a dead-man switch. A heartbeat only ticks while the internet works through the tunnel; if it stops for 60 s, the test ends and restores everything.
    - **Worked:**
      - The Wintun adapter came up and the four /2 routes went in.
      - The server answered through the tunnel in 739 ms.
      - Traffic flowed both ways: 5 MB down at about 24 Mbps and 1 MB up at about 8 Mbps, so no loop (register 1).
      - 300 parallel lookups through Xray's DNS gave no timeouts (register 2).
      - The exit IP changed.
    - **Clean-up after killing Xray:** the adapter was gone and no routes were left behind (register 4).
    - **Hotspot Shield dropped its own tunnel about 7 s after VPN mode started and did not reconnect.** The dead-man switch then ended the test after 60 s; the heartbeat target had stopped resolving through the tunnel. The cause is not pinned down. It is either Hotspot Shield reacting to the more specific routes or to the setting change on its adapter, or Xray's DoH being reset once Hotspot Shield's adapter vanished.
    - **Fixed from the run:**
      - The harness now finds the Xray folder when started elevated, from `System32`.
      - Errors always land in the report.
      - The journal treats a vanished adapter's setting as restored instead of retrying forever.
      - The engine replays the journal when it starts.
      - Chaining is opt-in (`--chain`); by default VPN mode refuses while another VPN is up, as register 5 intended.
    - **Lesson:** VPN mode should not run on top of Hotspot Shield. With another VPN active, the app should offer proxy or system-proxy mode, which work alongside it today.
  - **Still open for M3:**
    - A run without another VPN active, including the DNS leak check (WFP filters on), sleep and resume, and a crash mid-transfer.
    - The Windows service, so the app can start VPN mode without a UAC prompt each time.
    - Wiring VPN mode into the engine and the UI.
  - **Earlier note, needs a test window with you before going further:** the engine has to run elevated (the Windows service, or a one-time elevated start) to create the adapter, routes and filters. Then come a live TUN soak (load, sleep and resume, a forced crash), a DNS leak check, and a check that your Wi-Fi survives. VPN mode stays refused while Hotspot Shield's tunnel is up, so Hotspot Shield must be disconnected for the test.

## 2026-11-25: switching, subscriptions, settings, VPN mode, TunRay

- **Name:** the app is now TunRay (`TunRay.exe`, engine `tunrayd.exe`, service `tunray-svc.exe`, bundle id `app.tunray.desktop`). Data moves from `app.vpn-app.desktop` on first start; checked on this PC with 8 servers.
- **Switching:** the new server is proven on spare ports, then moved onto the fixed local ports (10880/10881), so a switch keeps every app's proxy setting. Quick handshake failures are retried, timeouts aren't. Live run: 8 of 8 switches between working servers landed in about 2.5 s each with one port pair throughout; a dead server gave up in about 9 s and kept the current connection. Traffic went through both ports after each switch. A pick made during a switch is queued; double-click always tries, even a server that failed its last test.
- **Subscriptions:** saved with their address; update on demand (toolbar, Ctrl U, sidebar group) or every 6, 12 or 24 h; merges keep ids and results. Checked end to end against a local test feed.
- **Settings:** fixed local ports, password, sharing on the network, connect on launch, start with Windows (tray), Windows proxy exceptions, multiplexing, log detail.
- **VPN mode:** `tunray-svc` (LocalSystem, installed by the now per-machine installer) runs Xray's TUN; the engine drives it over `\.\pipe\tunray.svc` and the app offers it next to App ports and Whole PC. Unit-tested and checked unelevated; no live TUN run yet, because Hotspot Shield must be off for that.
- **Importers:** only v2rayN and NekoRay are offered.
- **UI:** flat server list with a clear accent edge on the selected row and no movement on selection; icon-over-label mode switch; long names shrink before an ellipsis; wrapped text shrinks up to 10% when that saves a line. A scripted check of every page, dialog and settings section in all four languages at 1280 and 960 px wide finds no clipped, spilling or wrapped labels.
- **Publishing:** GPL-3.0 licence; `.github/workflows/release.yml` builds a draft release from a `v*` tag. Still open: code signing, an icon, the domain and trademark checks.

## 2026-11-29: VPN mode through the installed service, first live run

Run on the owner's PC with Hotspot Shield disconnected (its app and service still running), with a dead-man watchdog that would have sent `disconnect` after 30 s without internet. Installer built from main and installed silently (`/S`); `TunRaySvc` installed as automatic and running.

- Engine to service: `vpn_service` reported `ready`; VPN mode switched on with no elevation prompt.
- Connect in VPN mode to a REALITY server: the service created the `TunRay` adapter with the four /2 routes (0/2, 64/2, 128/2, 192/2) and started Xray's TUN. The check through the tunnel failed, because every server failed from this network at the time (REALITY returned "received real certificate", Kansas City CDN timed out; the same servers also failed the plain proxy test). The app went back to off after 12.7 s and said why ("direct check: server").
- After the failure: adapters, IPv4 routes, DNS servers and weak-host-send settings were identical to the snapshot taken before the test; no TunRay adapter and no Xray process were left; the internet answered. The watchdog never fired.
- Not run yet, because no server could carry traffic: a successful VPN-mode connect, browsing and a DNS leak check through the tunnel, sleep and resume, adapter disable/enable, killing tunrayd, Xray or the service mid-connection, and uninstalling. Windows 10 not run: no VM (Microsoft refused the ISO download from this network).

## 2026-11-29: public servers, two engine fixes, VPN mode working

Run on a throwaway profile with 315 links from a public list (barry-far/V2ray-Config, updated that day); the owner's servers were not touched.

- Real test: 36 of 315 worked. The same servers checked with plain Xray (TunRay's generated outbound only) and curl: 42 answered. 252 of the 263 that could be matched by name agreed; the 11 that differed were retested three times each way and flipped randomly in both tools (TunRay 20 of 33, plain Xray 17 of 33), so they are unstable servers, not a TunRay error.
- Fixed: 8 links had settings Xray 26 refuses (VLESS or Trojan without TLS to a public address, REALITY over WebSocket), and one of them stopped the whole test of its batch after 10 s. The tester now notices Xray exiting, checks each server on its own, fails the refused ones with Xray's reason and tests the rest.
- Fixed: VPN mode asked only `1.1.1.1` and `8.8.8.8` over DoH. A server that refuses bare IPs (most free ones) worked as a proxy but gave "No such host is known" in VPN mode. DoH now tries `dns.google` and `cloudflare-dns.com` by name first; the name is resolved by the server.
- VPN mode with the new build installed, through that same server: connected in 3.1 s (verified 821 ms); the four /2 routes on the TunRay adapter; curl with no proxy got 204; system DNS resolved; a DNS query to the Wi-Fi router was blocked; Activity showed traffic from `in-tun` to the proxy. Disconnect and VPN mode off took 674 ms, after which only the Wi-Fi default route remained and the internet answered.
- Not run yet: sleep and resume, adapter disable/enable, killing tunrayd, Xray or the service mid-connection, uninstalling, Windows 10.
