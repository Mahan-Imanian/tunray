# Known limitations

What TunRay can't do yet, and what hasn't been tried outside a test setup.

- The Android app has been tested on virtual devices with Android 9 and 13, with
  no full check on a real phone yet. It has no OpenVPN, and updating it from a real release is
  untested. See
  [TunRay for Android](android.md).
- The ARM64 and 32-bit versions for Windows are in beta. Nobody has installed the
  ARM64 one over an x64 copy yet, or updated it through winget. OpenVPN on
  ARM64 is untested too.
  The 32-bit one has been run on Windows 10 22H2 in a virtual machine, with VPN
  mode and OpenVPN. Updating it from inside the app is untested.
- The Linux app has been run on Ubuntu 22.04, Ubuntu 26.04 and Fedora 44 virtual
  machines, with test servers. VPN mode on arm64 is untested. See
  [TunRay for Linux](linux.md).
- The Mac app has only been run on GitHub's test machines with macOS 15, not in
  daily use. See [TunRay for macOS](macos.md).
- VPN mode has been run live on one Windows 10 PC and one Windows 11 PC so
  far. It's unavailable if TunRay is installed outside Program Files.
- With an Xray server, VPN mode looks names up through the server, over TCP
  to `8.8.8.8` and over HTTPS from `dns.google` at once. This setup hasn't been run live yet. A
  server that carries web traffic but not these lookups fails in VPN mode, and
  while VPN mode is on its test fails too, though it may still work in App
  ports and Whole PC. The lookups to `8.8.8.8` are plain DNS after the server.
- The kill switch has been run live on Windows only in a virtual machine. On Windows, while it
  blocks and the local network is allowed, name lookups can still go to your
  router, which passes them on to your provider. It works in VPN mode only,
  and not while another VPN stays connected. TunRay disconnects for an
  update, and apps go online directly until it reconnects. If the TunRay service crashes,
  traffic can get out for a few seconds before the block is back. It lets TunRay's own Xray and
  OpenVPN through, so tests and reconnects work while it blocks. That also
  means some UDP that Xray sends direct while connected can still leave
  outside the tunnel (Xray issue #7533).
- Splitting the TLS hello and Hysteria2 port hopping were checked against
  Xray and local test servers, not against a real filter yet. Port hopping
  only works if the server accepts every port in the link's range.
- Decoys passed against a filter built for testing, on Windows 11 and on Ubuntu
  22.04, and on a virtual Android device. On macOS 15 they connected to Cloudflare from GitHub's test machines,
  with no filter in the way. They haven't been tried on a real filtered network
  or over Wi-Fi yet.
- **Trust certificate** works for servers over TCP. Hysteria2 links with
  `insecure=1` need a new link with `pinSHA256` or `pcs` from your provider.
- OpenVPN servers can only have their download speed tested while you're
  connected to them, since they run in VPN mode only.
- Live speed isn't counted for OpenVPN servers, and in VPN mode it needs the
  TunRay service from this version. It hasn't been checked live in VPN mode
  yet.
- The background retest doesn't check whether your network is metered, so it
  also runs on a mobile hotspot. Each run uses a little data.
- OpenVPN servers work in VPN mode only, and only client configs with
  `dev tun`. Separate certificate and key files must be picked together with
  the `.ovpn` file and named in it without a folder, up to 64 KB each.
  Credential files for `http-proxy` or `socks-proxy` aren't read. Another VPN
  whose firewall or kill switch is on (Windscribe's, for one) blocks OpenVPN
  in VPN mode, as it does Xray. If another VPN blocks Xray's adapter, OpenVPN
  runs on its own, without rules.
- If VPN mode's adapter can't get IPv6 on a PC, VPN mode runs without IPv6
  until the TunRay service restarts, and sites with only IPv6 addresses can't
  be reached then.
  This fallback hasn't been run live yet.
- After a rule change, IPv6 and QUIC connections keep their old route until
  they close. Without the installed service (the portable build), open
  connections keep their old route until they reconnect.
- Whole PC mode only carries TCP from apps that follow the Windows proxy.
  WebRTC, calls and most games go out directly, and Microsoft Store apps can't
  use it without a loopback exemption. Use VPN mode for those.
- Newer NekoBox builds keep their profiles in a database TunRay can't read.
  Paste their share links instead.
- OpenVPN servers and HTTP proxies can't be shared as a link or edited
  through one. A server from a subscription that you edit goes back to the
  provider's version at the next update.
- HTTP proxies carry TCP only, so calls, games and other UDP apps don't work
  through them. From an Xray config, a chain through another server
  (`dialerProxy`) isn't kept, and the server is dialled directly. A TLS
  fragment done by a chained `freedom` outbound isn't kept either. Turn on
  **Split the TLS hello** instead. A fragment mask on the server's own
  outbound is kept.
  SOCKS and HTTP proxies over WebSocket or another transport are skipped.
- The translations haven't been reviewed by native speakers yet. Server names
  and engine messages stay in English.
- **Losing the internet during a test can still mark working servers as failed.**
  Test again once you're back online, before you remove any. If you turned on
  **Remove failed servers after a test**, TunRay tests the failed ones
  again and removes only those that fail both times. A working server can still
  be removed if the internet drops during both tries.
- **With the kill switch off, apps go online without the VPN while VPN mode is
  off.** After sleep or a network change TunRay keeps trying to turn it back on.
  They can also go outside it for a moment while it restarts. If VPN mode stops by itself, TunRay reconnects. After 30 minutes without a
  connection it gives up, turns VPN mode off and tells you. With the kill
  switch on, traffic stays blocked instead.
- **Turning off another VPN** works for WireGuard tunnels on Windows, and for
  WireGuard and OpenVPN running as a service on Linux. On Windows it was tested
  with a stand-in service, not with the WireGuard app. Turn off any other VPN
  yourself, and every VPN on a Mac.
- **Another VPN started while VPN mode is on** makes TunRay disconnect. With the
  kill switch on, TunRay stays on and shows a message instead. WireGuard set up
  for all traffic blocks TunRay as well, so nothing loads until you turn one of
  the two off. If TunRay's block
  stops the other VPN before its adapter comes up, no message appears. A VPN
  that was on in the minute before TunRay connected is ignored when it comes
  back, so TunRay neither disconnects nor shows a message.
