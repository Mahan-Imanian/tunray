TunRay 0.2.5 adds OpenVPN, tests servers about twice as fast as 0.2.4, and fixes VPN mode next to Windscribe and other dial-up VPNs.

**OpenVPN**

- Drop one or more `.ovpn` files on the window, or open them from Add servers. They run in VPN mode through OpenVPN 2.6.23, which comes with TunRay, and connect in about 2 seconds.
- Options in a config that could run programs or touch your files are taken out on import, and TunRay lists what it removed. The VPN service checks the config again before every start.
- If a server needs a username and password, TunRay asks once and keeps them encrypted for your Windows account.
- Tests show OpenVPN servers as Online with a real ping, the time the server takes to answer.

**Faster**

- 20 working servers are tested in 81 to 120 ms, down from about 180 ms. On the same PC, v2rayN 8.0.2 took 1.4 to 2.3 s and Throne 1.4.6 took 0.27 to 0.29 s. Switching servers leaves a 12 to 18 ms gap, against about 0.75 s in v2rayN and 0.23 s in Throne. The details, including where TunRay isn't ahead, are in [docs/benchmark.md](https://github.com/Mahan-Imanian/tunray/blob/main/docs/benchmark.md).
- A server that passed a test in the last 30 minutes connects in about 0.1 s. TunRay checks it right after and goes back to your previous server if it doesn't answer.
- VPN mode starts without the 15-second stall Windows 10 could cause, and a recently tested server goes live in about a second.

**Fixed**

- VPN mode failed on every server next to Windscribe's IKEv2 connection and other IKEv2, SSTP, L2TP or PPTP VPNs. TunRay now sees them, and if their firewall blocks other adapters, it tells you in about 15 seconds and names the VPN.
- New sites could wait seconds for DNS in VPN mode. Names are now looked up through all DoH servers at once.
- VPN mode could reconnect over and over after "the network changed". It doesn't any more.
- The window used to open blank or on the wrong page for a moment. It now opens straight on your servers.
- Dropping files on the installed app didn't work. It does now, on the main window and in Add servers.

**New licence:** from this version TunRay is source available under the [PolyForm Shield License 1.0.0](https://github.com/Mahan-Imanian/tunray/blob/main/LICENSE). Using it, reading the code and changing it for yourself stay free. Using its code to offer a competing app is not allowed. 0.2.4 and earlier stay under GPL-3.0.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.5_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.5_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install.

**Known limitations**

- VPN mode has been run live on one Windows 10 PC and one Windows 11 PC so far. It's unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters (Windscribe's, for one).
- OpenVPN servers work in VPN mode only, with `dev tun` configs that carry their certificates inline. Rules apply to Xray servers, not to OpenVPN.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read. Paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
