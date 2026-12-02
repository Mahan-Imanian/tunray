TunRay 0.2.5 fixes VPN mode next to Windscribe and other IKEv2, SSTP, L2TP or PPTP VPNs, and brings everything from 0.2.4 and 0.2.3.

**Fixed in 0.2.5**

- **VPN mode next to dial-up VPNs.** TunRay didn't notice VPNs like Windscribe's IKEv2 connection, so VPN mode failed on every server with "this server is blocked or offline". It now recognises them. If that VPN's firewall or kill switch blocks other adapters, TunRay says so in about 15 seconds and names it; turn that firewall off or disconnect the VPN to use VPN mode. App ports and Whole PC work alongside it.
- **Connecting next to another VPN** no longer relies on test results saved before that VPN was on.

**Faster in 0.2.5**

- **Pages load without a DNS stall in VPN mode.** Names are looked up through all DoH servers at once instead of one after another, which removes a delay of seconds on new sites and the "failed to retrieve response" errors in the log.
- **No more reconnect loop.** VPN mode no longer reconnects repeatedly with "answers again after the network changed".

- **Instant switching.** A server that passed a test in the last 30 minutes connects in about 0.1 s; TunRay checks it right after and goes back to your previous server if it doesn't answer.
- **VPN mode without the wait.** Starting or switching in VPN mode could stall for about 15 s on Windows 10 while Windows revived an old adapter. That's gone, and a recently tested server goes live in about a second.

**Fixed in 0.2.4**

- **VPN mode recovers its service.** If the TunRay service is stopped, TunRay starts it again by itself. If it can't, the message says why.

**New in 0.2.3**

- **Much faster.** 20 servers are tested in about 0.15 s, connecting takes under 35 ms, and a switch leaves a 16–23 ms gap. Side by side with v2rayN 7.25.6 on the same PC, v2rayN took 1.7 s to test and left about 0.7 s while switching. How it was measured is in [docs/benchmark.md](https://github.com/Mahan-Imanian/tunray/blob/main/docs/benchmark.md).
- **Updates itself.** New versions download in the background and are checked against TunRay's signature. Click Update next to the TunRay name, or Restart to update in the tray, and TunRay restarts into the new version and reconnects you.
- **Redesigned Add servers** with a Paste from clipboard button, and a calmer way to remove failed servers that lists them by name first.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. 0.2.0 can't update itself, so install it once with the installer below. If VPN mode said its service wasn't running, installing this version also lets TunRay restart the service by itself from now on.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.5_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.5_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install.

**Known limitations**

- VPN mode has had one full live run through the service, on Windows 11 only. It's unavailable if TunRay is installed outside Program Files, and next to a VPN whose firewall blocks other adapters (seen with Windscribe on Windows 10).
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read; paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
