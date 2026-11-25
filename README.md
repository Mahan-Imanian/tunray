# vpn-app (working name)

A Windows-first desktop proxy client built on Xray-core, for VLESS + REALITY and XHTTP servers. You bring your own servers: paste share links, add a subscription URL, or import what you already have in v2rayN.

Status: M2 in progress (desktop app wired to the engine, proxy and system-proxy modes). See `docs/plan.md` for the milestones.

## What works now

- Import share links (`vless://`, `vmess://`, `trojan://`, `ss://`), base64 subscriptions, subscription URLs and v2rayN's database. Press Ctrl V anywhere in the app to add what's on the clipboard.
- Real delay tests through Xray for every server, with live progress and a Stop button.
- Connect, switch and disconnect. The app only reports "Protected" after a real request has gone through the server, and a failed switch keeps the current connection.
- Optional Windows system proxy. Your previous proxy settings are restored on disconnect, and also on the next start if the engine was killed.

## Layout

- `core/` is the Rust engine: parser, Xray manager, tester, the `vpnd` engine process and the `vpnctl` command line. See `core/README.md`.
- `ui/` is the desktop app: Tauri 2 with React, shadcn/ui on Base UI and Tailwind 4.
- `docs/` holds the plan, the product direction and the research behind the design.
- `design/` holds earlier static prototypes, kept for reference.

## Quick start (development)

Needs Rust (MSVC toolchain), Node 24 and WebView2. Put the pinned Xray build in `core/cores/26.11.9/xray.exe` (see `core/README.md`).

```
cd core
cargo build --release -p vpnd
cd ../ui
npm install
npx tauri dev
```

`npm run dev` alone opens the UI in a browser with built-in demo data instead of the engine; a "Demo data" tag shows in the sidebar. Open `?directions` to compare the design directions that led to the current UI.

## Known limits

- Proxy and system-proxy modes only. VPN mode (TUN) comes in M3.
- Hysteria2 servers are listed but can't be tested or used yet.
- No installer yet. The app icon is a placeholder.
- The name "vpn-app" is a placeholder until a real name is chosen.

## Licence

Not chosen yet.
