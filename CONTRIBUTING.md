# Contributing to TunRay

Thanks for helping. Reports from real networks are the most useful
contribution, because servers, providers and censorship differ so much from
place to place.

## Reporting a bug

[Open a bug report](https://github.com/Mahan-Imanian/tunray/issues/new?template=bug_report.yml).
On a computer, Settings › Help › **Save report** writes a diagnostics file with server names,
addresses, IDs and IP addresses removed; attaching it helps most. Never paste
share links, subscription addresses or keys into an issue.

Security problems go through [private reporting](SECURITY.md) instead.

## Development setup

These steps are for Windows. [Linux](docs/linux.md#building),
[macOS](docs/macos.md#building) and [Android](docs/android.md#building) have their
own. You need:

- [Rust](https://rustup.rs) (stable, MSVC toolchain)
- [Node.js](https://nodejs.org) 24
- WebView2, which Windows 11 already includes
- The pinned Xray build and Wintun. `./scripts/fetch-cores.ps1` downloads both into
  `core/cores/` and checks them against the hashes the engine pins.

```powershell
git clone https://github.com/Mahan-Imanian/tunray.git
```

```powershell
cd tunray/ui
```

```powershell
npm install
```

```powershell
npx tauri dev
```

### Working on the UI without the engine

The demo backend uses made-up servers and simulated tests, so you can work on
the interface in any browser:

```powershell
npm run dev
```

The sidebar shows a **Demo data** tag. Demo data is never used in the desktop
build.

## Checks

Run these before opening a pull request. CI runs the same ones.

```powershell
cd core; cargo fmt --all -- --check
```

```powershell
cd core; cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cd core; cargo test --workspace
```

```powershell
cd ui; npx tsc -b; node scripts/check-theme.cjs; node scripts/check-locales.cjs; npx oxlint src
```

VPN mode, the installer and the Windows service can only be checked by hand on
a PC without another VPN running. Say in the pull request what you tried.

## Project layout

| Path | What lives there |
|---|---|
| `core/crates/vpn-core/` | The library: link and subscription parsing, Xray configs, the tester, connect and switch, the Windows proxy journal, routing rules, importers. |
| `core/crates/vpnd/` | `tunrayd`, the per-user engine the window talks to over a named pipe. |
| `core/crates/vpn-svc/` | `tunray-svc`, the Windows service that runs VPN mode. |
| `core/crates/vpn-ipc/` | The message types shared by the engine and the window. |
| `core/crates/vpnctl/` | A command-line front end for testing the engine. |
| `ui/src/app/` | The React UI. `locales/` holds the translations, keyed by the English text. |
| `ui/src-tauri/` | The Tauri shell: tray, window lifecycle, installer hooks. |
| `docs/` | The user guide, troubleshooting, how it works, and README images. `docs/design/` holds the plan and the design research behind the UI. |
| `site/` | The landing page. |

## Pull requests

- Keep each pull request to one change, and say what you verified and how.
- Add or update tests for behaviour changes in the engine.
- UI changes need before and after screenshots, taken from the demo backend.
- Add a line under `Unreleased` in [CHANGELOG.md](CHANGELOG.md) for anything
  user-visible.
- New UI text goes through `t()` and needs an entry in each file in
  `ui/src/app/locales/`. Corrections from native speakers are very welcome.

## Using AI tools

AI tools can help you along the way, for example to understand a part of the
code, track down a bug or review what you wrote. Two rules apply:

- **Say honestly how you used AI.** Fill in "How I used AI" in the pull
  request: which tool, and what it did for you. If you didn't use any, write
  "None". An honest answer never counts against a pull request. A missing or
  misleading one gets it closed.
- **AI must not write your pull request for you.** The change and the words
  describing it, including your replies to review, have to be your own work.
  Pull requests written by an AI tool will be closed.

You're answerable for every line you send, so only send code you understand
and have tested yourself.

These are project rules for pull requests, not licence terms. Using AI tools to
study, debug or improve TunRay in your own fork is fine under the licence.

## Ground rules

TunRay never sends anything about you or your servers anywhere except to your
own servers, your subscription addresses and the test address. Pull requests
that add telemetry, accounts, remote configuration or third-party lookups
won't be merged.

By contributing you agree that your work is released under the
[PolyForm Shield License 1.0.0](LICENSE) like the rest of TunRay, that the
maintainer may also release it under other terms in the future, and that
you'll follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence and forks

You can fork TunRay to work on it, test changes and send them back. The
licence doesn't allow using the code, or a fork of it, for a product that
competes with TunRay. The [code use policy](AI_USAGE_POLICY.md) explains what
is and isn't allowed, for people and AI tools alike.

- Keep the two-line licence header at the top of source files, and add it to
  new ones. [AGENTS.md](AGENTS.md) shows the exact text.
- Don't copy code into TunRay from projects whose licence doesn't allow it,
  and name the source and licence of anything you do bring in.
