# Changelog

All notable changes to TunRay are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Until 1.0, minor
versions may change behaviour and settings.

## [Unreleased]

### Added

- When a connection fails, TunRay checks the network directly and says whether your internet is down, your network only lets some sites through, or the server is blocked or offline, in all four languages.
- Subscriptions show the provider's title, traffic used, expiry date and support link when the provider sends them, follow the provider's update interval, and warn 3 days before expiry and at 90% of the traffic.
- Import servers from QR codes in a screenshot or photo: open the image, drop it in, or paste it with Ctrl V. Several codes in one image all come in.
- Remove every server whose last test failed in one click, from the server list, the right-click menu, the command palette or the message after a test, or turn on removing them after each test in Settings › Testing.
- The server list ranks itself fastest first while a test runs.

### Fixed

- Xray no longer starts with a hidden console window.
- A server that doesn't answer now fails in about 7 seconds instead of 10 or more.
- Updated SQLite in the v2rayN and NekoRay importers for RUSTSEC-2026-0459.
- The window uses far less CPU while connected, and screen readers no longer read out the connection timer every second.
- A server whose settings Xray refuses (for example VLESS or Trojan without TLS) no longer stops the whole test; it fails with Xray's reason and the rest are tested.
- VPN mode now asks DNS over HTTPS by name first, so it works through servers that refuse connections to bare IP addresses.
- The other-VPN warning only appears while another VPN is connected, names it, and goes away by itself a few seconds after you disconnect it, without restarting TunRay.
- The window opens at a size that fits the screen above the taskbar, so nothing is cut off on smaller or scaled screens.
- The right-click menu shows the server's signal bars instead of empty ones.
- A cleaner app icon with consistent lighting on every edge.

## [0.1.0] - 2026-11-25

### Added

- First release of TunRay, an Xray client for Windows 10 and 11.
- Import from share links, base64 lists, subscription addresses, whole Clash
  or sing-box configs, and v2rayN or NekoRay on the same PC.
- Real delay tests through Xray, with live progress and a Stop button.
- Connect, and switch servers on the same local ports; a failed switch keeps
  the current connection.
- App ports, Whole PC and VPN mode, with a Windows service for VPN mode.
- Subscriptions that update on demand or every 6, 12 or 24 hours.
- Automatic recovery after sleep, network changes or missed checks.
- Rules with presets, an Activity page, Logs, a command palette and a
  right-click server menu.
- English, Persian (right to left), Chinese and Russian.
- Settings for local ports, a password on them, sharing with other devices,
  connecting on launch, starting with Windows, proxy exceptions,
  multiplexing and log detail.
- A diagnostics report with addresses, names and IDs removed.

[Unreleased]: https://github.com/Mahan-Imanian/tunray/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Mahan-Imanian/tunray/releases/tag/v0.1.0
