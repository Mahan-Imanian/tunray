# Everything TunRay does

This list describes the Windows app. The pages for [Linux](linux.md),
[macOS](macos.md) and [Android](android.md) say what differs there. The
[user guide](user-guide.md) explains how to use each part.

## Testing

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/servers-dark.png">
    <img src="assets/servers-light.png" alt="The Servers page: twelve servers sorted by delay from 47 to 241 ms, with the details of Frankfurt 1 beside them." width="820">
  </picture>
</p>

- Real-delay tests through Xray, in parallel, with live progress and a Stop
  button. The list re-ranks itself fastest first as results arrive.
- Delay measured over an open connection, the way v2rayN measures it, so the
  numbers compare.
- With another VPN connected, tests go around it; servers that only answer
  through it are tagged **via VPN**.
- **Clean up** removes servers that failed, by hand or after every test.
- A server is only marked failed if a second, calmer try fails too.
- Each server that answers also downloads 64 KB and uploads 32 KB, so one
  whose data stops after the first few packets fails the test. On by default.
- Results are kept per network: on another network the list shows what was
  last measured there.
- OpenVPN servers are tested with a ping: the time the server takes to answer
  an OpenVPN hello, shown as **Online** with that ping. The ping stays after
  you connect.
- A download speed test for the servers you pick, all working servers of a
  group with one click, or the connection in use, so a server that answers but
  is throttled stands out (#16, #21). It downloads 1 to 10 MB from Cloudflare's speed test, or an address
  you set, one server at a time, and only when you run it. Results show in a
  **Speed** column you can sort.
- **Check services** in the details panel opens Telegram, YouTube, Instagram
  and ChatGPT through one server and says which open, which refuse the
  server's country, and which don't open. Only when you click it.
- A retest in the background every 15, 30 or 60 minutes while you're
  connected, on by default every 15 minutes. It tests the live server's group, at most 200 servers and
  4 at a time. If you also turn on **Move to a much faster server**, TunRay
  switches when another server answered at least twice as fast and 150 ms
  sooner, at most once every 10 minutes.

## Connecting

- Three modes: **VPN** (every app, through a virtual adapter and a Windows
  service, with DNS answered through the server), **Whole PC** (the Windows
  proxy, put back on disconnect, on the next start after a crash, and at your
  next sign-in if Windows shut down while it was on) and **App ports** (local
  SOCKS5 and HTTP ports, password-protected by default).
- Switching on the same local ports, so apps pointed at them carry on.
  Servers keep their place in the list when you connect or switch.
- A connect can be cancelled at any point: **Connect** turns into **Cancel**
  while it runs, and the connection stops at once.
- Automatic recovery after sleep, network changes and missed checks.
- You decide where it may switch to by itself: any country, the same country or
  only the ones you list, countries it must never use, and which groups. It
  never moves you to a server that shows your own country unless you allow it.
- When the server TunRay picked for you doesn't answer, it tests the others and
  connects to the next one that works. A server you pick yourself is never
  replaced.
- Live download and upload speed and the data used since you connected, on
  the Overview, and optionally in the tray tooltip. TunRay counts it on this
  PC from Xray, so nothing extra leaves your computer.
- An optional kill switch for VPN mode. If VPN mode drops, apps stay offline
  until it reconnects or you disconnect, and TunRay keeps trying to reconnect.
  Your local network can stay reachable, and the block ends if the TunRay
  service stops.
  To test one server on your own internet, you can let only that server
  through for 10 minutes.
- When a connect fails because of something on this PC, such as a taken port,
  a firewall or a stopped service, the message says what happened and what to
  do next.
- A Windows notification when it connects, switches or drops while the window
  is out of sight, and a tray icon that's in colour only while you're
  protected.
- A tray menu in your language that connects or disconnects, connects to a
  recent or fast server, and switches the mode.
- The window opens where you left it and at the same size. If that place is
  gone, for example after unplugging a monitor, it opens centred.
- Optional global shortcuts that connect or disconnect and show the window,
  even while TunRay is in the tray.

## Censored networks

- **Cloudflare WARP, set up with one button.** No servers of your own needed.
  TunRay tries many WARP addresses, ports and site names over WireGuard, HTTP/2
  and HTTP/3 on your internet, checks the best ones with real data and adds
  them to your list. WARP changes your IP address but not the country sites
  see. **New IP** swaps it for another one when a site has blocked or limited
  yours. It keeps working on its own: TunRay remembers what gets through on
  each network, and when WARP stops working it looks for a new way in the
  background, also on the ports and addresses that pass mobile filters. You
  can also pick the transport, address, port and SNI (such as `chatgpt.com`)
  by hand.
- **Entry server** for a subscription (the "previous proxy" of other apps):
  its servers are reached through another server, such as WARP, for
  providers that turn away addresses from your country.
- **Split the TLS hello**, off by default, in **Settings › Censorship**. The
  start of each TLS or REALITY connection over TCP goes out in small pieces,
  which helps where a filter reads the server name. Which packets, the piece
  size and the pause between pieces can be changed.
- **Stronger split for Cloudflare servers** (F&F), off by default, in the same section: two
  chained splits of the TLS hello, Go's own TLS (`unsafe`) and a fixed cipher
  list, the method reported working for Cloudflare-fronted servers on
  Irancell-type networks in Iran. Used for TLS servers over TCP whose link
  brings no splits of its own. A server that runs Xray's TLS itself may refuse
  it.
- **Finds a split that works on its own.** A TLS or REALITY server that fails
  a test is tried again as it is and with the split, TLS ones also with F&F and a decoy. What works is
  kept for that server on that network and used when it connects, shown as a
  **split**, **F&F** or **decoy** tag. On by default.
- **Decoy** for networks that block a server by its name, on Windows 10 (1703),
  Windows 11, Linux and macOS. The network sees a TLS hello for a site it allows, and the real
  connection follows. No driver or administrator rights, except on macOS, where it
  needs the service that VPN mode sets up. The method comes from
  patterniha and parsa222 (Decoy222 in PattN).
- **Find a clean Cloudflare address…** for servers reached through Cloudflare
  by their domain. TunRay tests the server at 96 random Cloudflare addresses,
  keeping its domain, and moves it to the one you pick from those that worked.
- WARP keys are asked for again with the TLS hello split, and with a decoy, when
  a direct request gets no answer, the way some networks in Iran block WARP's
  sign-up. The WARP search tries HTTP/2 with a decoy too.
- Links and Xray configs from PattN and Free-Configs keep their own splits
  (`fm`), cipher suites (`cs`), curves (`cp`) and the `unsafe` fingerprint.
- A default TLS fingerprint (Chrome, Firefox, Safari, Edge, random or Go's own
  TLS) for links that don't name one. Links that name one keep it.
- Hysteria2 port hopping. Links with a port list or range, like
  `:443,20000-30000` or `mport=`, change port every 30 seconds unless the link
  sets `hop-interval`.
- Servers with their own certificate whose links say `insecure=1`, which
  Xray no longer accepts, now say so when they fail. Right-click one and pick
  **Trust certificate…** to see the SHA-256 of the certificate it shows and
  trust it. TunRay then accepts that certificate and no other. Reading it
  connects only to that server.

## Servers and subscriptions

- Share links, base64 lists, whole Clash (Mihomo), sing-box or Xray JSON
  configs, JSON subscriptions, subscription addresses, and QR codes in a
  screenshot or photo.
- OpenVPN `.ovpn` files, dropped on the window or opened (several at once),
  or pasted. They run in VPN mode through a bundled OpenVPN and connect
  in about the time of OpenVPN's own handshake. When a server has several
  addresses, all are checked at once and the first to answer is used. The
  connecting line shows each step, and a server that never answers fails
  after about 18 seconds. Options that run programs, read or write files or take control
  of OpenVPN are removed and listed, and a username and password, where asked,
  are kept encrypted for your Windows account. A config that names separate
  certificate or key files (`ca ca.crt`) imports when you pick or drop those
  files together with it. TunRay puts them inline.
- Imports from v2rayN, NekoRay and Throne on the same PC, subscriptions
  included, without changing them.
- Share a server as a link or a QR code, one or many at once, from its
  right-click menu or the selection bar. Links and codes hold the server's
  password. **Edit link…** changes a server through its link, for example a
  new address or SNI, and keeps its name and group.
- Subscriptions update on demand (<kbd>Ctrl</kbd> <kbd>U</kbd>) or every few
  hours, trying every route at once so a blocked provider doesn't slow it
  down. When the provider sends them, TunRay shows traffic used, expiry and
  support links, and warns before either runs out. Each subscription can send
  its own User-Agent and keep only servers whose names match a pattern.
- For providers that limit the number of devices, a subscription can send a
  device id. Off until you turn it on.
- "Open in app" links from a provider's page (`hiddify://`, `clash://`,
  `sing-box://` and others) can be pasted like any other link.
- Search finds servers by country when their name has a flag or a country code.
- Sort the server list by delay, speed or name. Numbers in names count as numbers,
  so "Server 100" and "Server 20" land in the right order.
- Back up your servers, subscriptions, rules and settings to one file and
  restore it on another PC, adding to your list or replacing it. The file
  holds server passwords in plain text. OpenVPN passwords are left out.

## Rules and visibility

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/rules-dark.webp">
    <img src="assets/rules-light.webp" alt="The Rules page with four rules and the presets for Iranian and Chinese sites below." width="820">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/overview-dark.webp">
    <img src="assets/overview-light.webp" alt="The Overview page with the route through Frankfurt 1, the health checks and the server counts." width="820">
  </picture>
</p>

- Send sites or whole apps direct, through the server, or block them. Pick an
  app from the ones running, shown with their icons and names, or browse for
  its `.exe`. Presets for Iranian, Chinese and Russian sites, including large
  ones on other domains, and a short ad block list. Rules work with OpenVPN servers too.
- Rule changes reach the running connection in well under 100 ms, without
  disconnecting you. Pages that are already open move to the new route at
  once.
- **Activity** lists every site your apps reached; one click makes any of them
  always direct, always proxied or blocked.
- When a connection fails, TunRay says whether your internet, your network or
  the server is the problem.

## Everyday

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/settings-dark.webp">
    <img src="assets/settings-light.webp" alt="General settings: the theme, the language, reduced motion and what TunRay does at startup." width="820">
  </picture>
</p>

- English, فارسی, 中文 and Русский, with a right-to-left layout for Persian.
- Light and dark themes. TunRay follows the Windows setting until you pick
  one in **Settings › General** or from <kbd>Ctrl</kbd> <kbd>K</kbd>.
- Animations you can turn off with **Reduce motion** in the same place.
- One search (<kbd>Ctrl</kbd> <kbd>K</kbd>) for servers, settings and commands, and full
  keyboard control:
  <kbd>Ctrl</kbd> <kbd>T</kbd> tests, <kbd>Ctrl</kbd> <kbd>A</kbd> selects,
  <kbd>Enter</kbd> connects, <kbd>F2</kbd> renames, <kbd>Del</kbd> removes.
- Diagnostics reports with server names, addresses, IDs and IP addresses
  removed, safe to share.
- Keeps itself up to date: new versions download in the background and are
  checked against TunRay's signature, and one click restarts into them and
  reconnects you.
