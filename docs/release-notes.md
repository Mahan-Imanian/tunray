TunRay 0.2.11 sets up Cloudflare WARP with one button, so you can connect without a server of your own. Servers now switch without dropping VPN mode, and when one stops answering TunRay moves to another by itself.

- **WARP with one button:** **Add servers › WARP › Set up WARP** tries many addresses, ports and protocols on your own line and adds the ones that work. It took 21 to 42 seconds in 8 runs on a filtered home line in Iran and found a working connection each time. Sites see Cloudflare's IP address but still your country.
- **A new IP in one click:** when a site has blocked or limited your WARP address, press **New IP** to get another one in the same country.
- **Switch servers while you stay connected:** in VPN mode the adapter, routes and DNS stay up, and a server that doesn't answer leaves you on the old one. Port, proxy, kill switch and TLS split changes also apply without reconnecting. Hysteria2, WireGuard and OpenVPN servers still start afresh.
- **Dead servers get replaced:** TunRay notices a stalled server within about 2 seconds of live traffic, races it against up to 5 others and moves to one that answers. It stays in your server's group, leaves it only when nothing there answers for about 8 seconds, and goes back once the group works again.
- **See where you come out:** the connected server's panel shows the country's flag and the IP address sites see.
- **Reach a subscription through another server:** pick an **Entry server**, such as WARP, for providers that turn away addresses from your country. A subscription that is empty for now is saved and tried again every 5 minutes.
- **Closing the window now quits TunRay** and disconnects. Nothing of it keeps running, and the VPN-mode service no longer starts with Windows.
- **See your speed:** the sidebar shows live download and upload with a 40-second chart. The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.11_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.11_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode, OpenVPN and the kill switch need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install, and the installer and portable zip each have a build attestation you can check with `gh attestation verify <file> -R Mahan-Imanian/tunray`.

**Privacy:** setting up WARP registers a key for this PC with Cloudflare and sends it up to about 10 MB of test data from your own line. That happens only when you press the button. After each connect, TunRay asks Cloudflare's `1.1.1.1` through your server which IP address sites see, to show it in the app. The [privacy page](https://mahan-imanian.github.io/tunray/privacy/) lists every connection TunRay makes.

**Known limitations**

- **New IP** was tested on live WARP connections in App ports mode, but not yet in VPN mode. It picks from the small set of addresses Cloudflare gives your country, so some come back.
- OpenVPN sign-ins from shared configs stop working when the account expires or is in use on too many devices. TunRay tries 3 times, then says so.
- WARP over WireGuard already changes its address by itself, so **New IP** has nothing to do there.
- **Stronger split for Cloudflare servers** (called F&F before) passed Xray's config check and a partial live test against a local server. Its first split starts with an empty TLS record, which some servers refuse. It hasn't been run on a filtered network.
- The IPv6 fallback, the OpenVPN no-traffic message and naming the other VPN were checked in automated tests but haven't been run live yet.
- While connected, some UDP that Xray sends direct can still leave outside the tunnel (Xray issue #7533).
- OpenVPN servers work in VPN mode only, with `dev tun` configs.
- VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- The translations haven't been reviewed by native speakers yet.
