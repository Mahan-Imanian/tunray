# Chosen direction: Layered

Approved 2026-11-24. Background research is in `research/landscape-2026-11.md`, and the four options that were compared are in `research/directions.html`.

## Product

A desktop proxy client, starting with Windows. It is simple by default and can be inspected underneath. Mobile is out of scope for now, so the UI is designed for desktop windows only.

UI rule (2026-11-24): screens follow the patterns the top competitors ship, measured from their source, and then improve on them. They are not invented from scratch. Home uses the customisable dashboard style of Clash Verge Rev, FlClash and Clash Party.

- **Home:** a health card showing the exit IP, country and reachability pings, plus the active node with a transport summary (for example "VLESS · REALITY · vision"), one connect control and a visible fallback ladder.
- **Servers:** a list with bulk real-delay tests and auto-select fastest.
- **Inspect drawer:** every node has one, with its generated core config, recent errors and a diagnostics export.

## Architecture

- **Engine:** Xray-core is the primary engine, pinned to a tested version, with a staged update channel and rollback.
  - mihomo is an optional fallback core, chosen per profile.
- **TUN:** Xray's native TUN (Wintun + gVisor) is the default.
  - A sing-box TUN in front of Xray stays behind a setting until Xray TUN passes a Windows soak test.
- **Privileged service (Rust, Windows service):**
  - It owns the cores, TUN, DNS, the WFP filters and a journal of OS changes. The journal is replayed on start to undo what a crash left behind.
  - Its IPC is a named pipe that accepts profile IDs, never file paths or binaries.
- **UI:** Tauri 2, running unprivileged.

## Non-negotiables

- Loop prevention binds the core's outbound sockets to the physical adapter. It never matches on process path.
- The kill switch uses WFP filters in a dynamic session, so they disappear if the process dies.
- The app refuses to start TUN while another TUN or VPN adapter is active.
- Local inbounds use authentication or random ports. The core API is never left open without a secret.
- Known core errors are mapped to plain causes and fixes.
- Updates come from an Ed25519-signed manifest, so they can arrive over any transport or mirror.

## Open items

- Soak-test Xray native TUN on Windows 11 with real profiles, covering load, sleep and resume, and crash cleanup.
- Confirm mihomo's licence before bundling it.
- App name: not chosen yet.
