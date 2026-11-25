# vpn-app (working name)

A Windows-first desktop proxy client built on Xray-core, for VLESS + REALITY and XHTTP servers. You bring your own servers: paste share links, add a subscription URL, or import what you already have in another app.

Status: M2 done (desktop app wired to the engine, proxy and system-proxy modes). M3 (VPN mode) is being prepared. See `docs/plan.md` for the milestones.

## What works now

- Import share links (`vless://`, `vmess://`, `trojan://`, `ss://`), base64 subscriptions, subscription URLs, and whole Clash or sing-box configs. Press Ctrl V anywhere in the app to add what's on the clipboard.
- Import from other apps on the same PC: Add servers lists the ones it finds (v2rayN, NekoRay, Throne, Clash Verge, FlClash, Clash Party and Hiddify) with a profile count. The other app is only read, never changed.
- English, Persian (right to left), Chinese and Russian. Settings › Language switches straight away.
- Real delay tests through Xray for every server, with live progress and a Stop button.
- Connect, switch and disconnect. The app only reports "Protected" after a real request has gone through the server, and a failed switch keeps the current connection.
- Optional Windows system proxy. Your previous proxy settings are restored on disconnect, and also on the next start if the engine was killed.
- Closing the window quits the app and its engine when you are not connected. While connected it keeps the app in the tray and the connection stays up; after 5 minutes there the window is unloaded to save memory. Quit in the tray menu disconnects and stops the engine.
- Settings › Help saves a diagnostics report to your Downloads folder: versions, mode, the shape of each server, other VPNs found and the recent log. Server names, addresses, hostnames, IDs and IP addresses are removed, so it is safe to share. The engine keeps a small rotating log file in its data folder.
- Ctrl K opens a command palette: connect to any server or the fastest, disconnect, switch between App ports and Whole PC, test, add servers, or jump to any page.
- Lists of thousands of servers stay smooth (tested with 10,000).
- Recovers on its own. If your server stops answering, the app reconnects it, then switches to the fastest working server, and keeps the current connection until a replacement answers. It does this after the PC wakes from sleep, after a network change, or when two checks in a row are missed. You can turn the switching off in Settings.
- Warns when another VPN or proxy app is active, for example a second VPN's adapter or v2rayN running alongside.
- **Overview:** connection state, the effective mode, a health chart (one check through your server every 30 s), a server summary, top sites and the local ports, with copyable proxy URLs.
- **Rules:** send sites direct, through the proxy, or block them. First match wins. There's a Global mode, built-in presets (Iranian, Chinese and Russian sites direct; common ad hosts blocked), and a "where would this site go?" check. Saving a rule refreshes a live connection so the rule applies straight away.
- **Activity:** every site your apps reached this session, with its route and the rule that matched. Any row can become a rule in one click.
- **Logs:** filter by level or text (regex allowed), follow new lines or pause by scrolling up, and copy with IP addresses hidden.
- **Settings:** the system proxy, test concurrency and timeout, the test address, engine status, and the keyboard shortcuts. Ctrl 1…6 switches pages.

## Layout

- `core/` is the Rust engine: parser, Xray manager, tester, the `vpnd` engine process and the `vpnctl` command line. See `core/README.md`.
- `ui/` is the desktop app: Tauri 2 with React, shadcn/ui on Base UI and Tailwind 4.
- `docs/` holds the plan, the product direction and the research behind the design.
- `design/` holds earlier static prototypes, kept for reference.

## Quick start (development)

Needs Rust (MSVC toolchain), Node 24 and WebView2. Put the pinned Xray build and `wintun.dll` in `core/cores/26.11.9/` (see `core/README.md`).

```
cd core
cargo build --release -p vpnd
cd ../ui
npm install
npx tauri dev
```

To build the installer, run `npx tauri build` in `ui/`. It writes `src-tauri/target/release/bundle/nsis/vpn-app_<version>_x64-setup.exe` (about 13 MB, with the engine, Xray and Wintun inside).

`npm run dev` alone opens the UI in a browser with built-in demo data instead of the engine; a "Demo data" tag shows in the sidebar. Open `?directions` to compare the design directions that led to the current UI.

## Known limits

- Proxy and system-proxy modes only in the app. VPN mode (TUN) has had one live test run from the command line, but isn't in the app yet. It refuses to start while another VPN is active: chaining through Hotspot Shield made Hotspot Shield drop its tunnel.
- Hysteria2 servers are listed but can't be tested or used yet.
- Importing from v2rayN and from a NekoRay config folder was checked on real installs. Throne, Clash Verge, FlClash, Clash Party and Hiddify follow each app's source code but haven't been tried on a real install yet. Newer NekoBox builds keep profiles in a LevelDB database that can't be read; the app says so and asks you to paste share links instead.
- Server names and engine messages are not translated.
- The installer is not signed yet, so Windows SmartScreen will warn about it. The app icon is a placeholder.
- The name "vpn-app" is a placeholder until a real name is chosen.

## Licence

Not chosen yet.
