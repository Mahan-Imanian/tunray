# Security policy

## Supported versions

TunRay is pre-1.0. Only the latest release gets security fixes.

| Version | Supported |
|---|---|
| Latest 0.x release | Yes |
| Older releases | No |

## Reporting a vulnerability

Please don't open a public issue for a security problem.

Report it privately through GitHub instead:
[**Report a vulnerability**](https://github.com/Mahan-Imanian/tunray/security/advisories/new).
Only the maintainer can see the report.

Include what you can:

- The TunRay version, and your system and its version.
- What an attacker could do, and what they need first (local access, another
  account on the PC, a malicious subscription or share link).
- Steps or a proof of concept to reproduce it.

You'll get an acknowledgement within 7 days. Once the problem is confirmed,
it'll be fixed in a release, and you'll be credited in the advisory unless
you'd rather not be.

## What TunRay touches

These are the areas where a vulnerability would matter most:

- **The VPN-mode service.** `tunray-svc` runs as LocalSystem. It listens on
  `\\.\pipe\tunray.svc` for SYSTEM, Administrators and interactive users only,
  refuses remote clients, accepts only typed requests, and builds every Xray
  config itself. It never accepts a raw config, file path or log path.
- **The service on Linux and macOS.** It runs as root and does the part
  of VPN mode that needs it.
- **The engine pipe.** `tunrayd` runs as your user on
  `\\.\pipe\tunray.<user>` and refuses remote clients.
- **Untrusted input.** Share links, subscriptions, pasted Clash and sing-box
  configs, and other apps' profile files are parsed by the engine.
- **System settings.** Whole PC mode changes the Windows proxy; VPN mode adds
  an adapter, routes and filters. Both write a journal first and put things
  back on disconnect, on shutdown and after a crash.
- **Local data.** Servers, settings and the local-port password live in
  `%LOCALAPPDATA%\app.tunray.desktop\`. The service's copy of Xray and its
  config live in `%ProgramData%\TunRay\`, writable only by SYSTEM and
  Administrators. That's on Windows; [Linux](docs/linux.md) and
  [macOS](docs/macos.md) list their own folders.
- **The Android app.** Servers and settings live in the app's private storage,
  left out of Android's backups. Its VPN service can only be started by Android
  and by TunRay, and only the running Xray gets the VPN interface.
- **Bundled binaries.** Xray and Wintun are checked against pinned SHA-256
  hashes before every start.

Leaks count as vulnerabilities too: traffic or DNS queries that leave outside
the tunnel in VPN mode, sites reaching the network outside the rules you set,
or the Windows proxy left pointing at TunRay after it stops.
