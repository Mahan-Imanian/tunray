# How TunRay works

TunRay has three parts. The window is a Tauri app with a React UI. It talks
to `tunrayd`, a Rust engine that runs once per Windows user. In VPN mode, the
engine asks `tunray-svc`, a small Windows service, to run Xray's TUN, because
creating an adapter needs administrator rights.

```mermaid
flowchart TB
    subgraph User session
        UI[TunRay window] -- named pipe --> D[tunrayd]
        D --> X1[Xray: App ports / Whole PC]
    end
    subgraph LocalSystem
        S[tunray-svc] --> X2[Xray TUN: VPN mode]
    end
    D -- named pipe --> S
```

## Testing a server

A test starts one Xray process with a SOCKS inbound for every server being
tested and fetches the test address (Google's `generate_204` by default)
through each one in parallel. A server only counts as working when that
request succeeds, so a server whose TCP port answers but whose traffic is
blocked shows as failed. Delay is the faster of two requests over the same
connection, one straight after the other, as v2rayN measures it. The first request alone also
pays for opening the tunnel and two TLS handshakes; on 62 public servers it
read 3.4 times higher (median 883 ms against 257 ms). You can change how many
run at once (48 by default), how long to wait, and the test address in Settings › Testing.
Newly imported servers are tested straight away unless that's turned off
there.

A real test you start, and the one after an import, first opens a TCP
connection to every server's port and gives each 0.7 seconds. Servers whose
port opens, and servers over UDP, go through Xray straight away. A port that
stays silent gets a second try of up to 4 seconds in the meantime, and one
still silent then counts as failed, so dead servers don't hold up the ones
that work. This step is left out in VPN mode, while the kill switch blocks
traffic and beside another VPN, where a direct connection says nothing about
the server. Background retests leave it out too and stay at 4 servers at a
time.

A second real test starts beside the one running, in its own Xray. Both take
their turns from one pool the size of Servers at once, and a test never queues
for more turns than that, so a later one gets every other turn from the start.
Servers still waiting for their result aren't tested twice. A real test asked
for during a speed test cancels the download in progress, runs, and then the
speed test goes on with the servers it has left. The ports an Xray is given
aren't given to another one for 20 seconds.

While a test runs, the list ranks servers fastest first as results arrive.
A server is only marked failed if a second, calmer try fails too. Outside a
test, servers keep their place, also when you connect or switch, until you
change the sort.

After the delay, a real test moves a little data through each server that
answered (`tester::check_flow`): it downloads 64 KB from
`speed.cloudflare.com/__down` and uploads 32 KB to `speed.cloudflare.com/__up`
on one connection. Filters in Iran often let a connection's first packets
through and then stall it, and a delay test of two tiny requests fits inside
that. A download that starts and then gets nothing new for 5 seconds, or an
upload that gets no answer within 6 seconds after the download worked, fails
the server. A download that is still arriving after 15 seconds is only slow, so
the delay stands. When the download gets no answer at all, as with a server that
refuses speed test sites, the
check says nothing and the delay stands. Failover races and the look back at a
group that was left skip the check, since they need the fastest answer.

A TLS or REALITY server over TCP that fails the first try gets its second
try several ways at once, each in its own Xray: as it is, with the plain split
of the TLS hello, and for TLS servers with F&F and with a decoy
(`antifilter::Step`). Only
ways that change how it's dialled under the current settings run. The first
that works in that order is saved with the server's result, and from then on
every core gets the server that way (`Inner::ready`): tests, connects,
races and the service. A later second try that works as it is clears it, and
so do a test you start, which finds each server's way in again, and a change
to the split settings.
Servers whose link carries its own splits, and servers behind an entry server,
whose connection the network never sees, get the usual second try.

A connect that fails does the same (`daemon/ways.rs`), once, before it counts as
failed. The server is tried as it is and every way at once, each for up to 6
seconds, and the connect goes on with the mildest that works. The tries end
after 2.5 seconds when the server's port doesn't open and a decoy can't go
around that. They don't run when the failure came from this PC, or while
TunRay recovers on its own. When TunRay then looks for another server and none
answers as it is, the first 8 it can change are tried the same way.

Results are kept per network (`daemon/net_results.rs`). Each minute the engine
works out a salted hash of the network, the same key the WARP search uses.
When it changes, the results in use are put away under the network that was
left, and the new network's results, or none, come back. Up to 8 networks are
kept besides the current one, and the one left longest ago goes first. The
first network known after an update keeps the results already there.
Settings › Testing can remove the servers that failed in a full test once it finishes;
that step is skipped when no server worked, so a dropped connection never
empties the list.

When another VPN is connected, or TunRay's own VPN mode is on, a tunnel adapter
carries everything by default. TunRay then binds the test's server connections
to your real adapter (Wi-Fi or Ethernet), so a result reflects your own
connection, the one you'll have once that VPN is off. Servers that haven't
answered that way after 150 ms are also tested through the other VPN, and the
ones that only work through it are tagged "via VPN". Connecting takes the same
path the test proved. While a connect or switch runs, a test in progress starts
no new probes, so the switch isn't slowed down.

A speed test reuses the same setup: one Xray process with a SOCKS inbound per
server. It then downloads from the speed test address through each server in
turn, not in parallel, since parallel downloads would share the line and skew
each other. The clock starts when the first chunk of the body arrives, so
opening the tunnel, TLS and the server's wait before sending don't count, and
the speed is the bytes after that first chunk divided by the time since. A
download ends at the chosen size, at the end of the body or at the time limit,
whichever comes first. One cut short by the time limit still gives a speed
from what arrived. An error status or a body with no data counts as failed.
Failures aren't retried, since each try costs traffic. While VPN mode is on,
Xray reaches the servers from the real network adapter, as delay tests do, so
a speed test doesn't run inside TunRay's own tunnel. With another VPN
connected, servers whose delay test answered from the real adapter are
measured that way too, and the rest go through the other VPN. Testing the live
connection downloads through its local SOCKS port in App ports and Whole PC,
and in VPN mode goes wherever Windows routes it, which is the tunnel, the same
way the health check does. Downloads made through the SOCKS port for these
tests are left out of Activity.

Importing from v2rayN, NekoRay or Throne also brings over their subscription
addresses, so Update keeps those servers current. Servers added from links or
a QR code have nothing to download; Update tests them instead.

## Connecting

The engine writes an Xray config with local SOCKS5 and HTTP inbounds on fixed
ports (10880 and 10881 by default), starts Xray, and fetches the test address
through it. Only when that succeeds does the window say "Protected". A quick
failure during the TLS or REALITY handshake is retried, because a fresh core
sometimes drops its first request; a timeout isn't, because waiting again
rarely helps. A connect can be cancelled at any point, and the connection
stops at once.

## Switching

To switch, the engine starts the new server on spare ports and checks it.
Only after it answers does the current connection stop and the new server move
onto the fixed ports, so apps pointed at them never need reconfiguring. The gap
is one core start. If the new server doesn't answer, the current connection
stays and the window says why. A server picked during a switch is queued.
When the switch brings up VPN mode, App ports stay on until VPN mode is up.

## Changing rules

Each Xray that carries your traffic opens Xray's routing API on 127.0.0.1, on a
random port, with only its routing service turned on. When you change a rule,
the engine (or, in VPN mode, the service) sends the new rule list there with
`xray api adrules`. The change reaches the running connection in well under
100 ms (58 to 80 ms measured). Nothing restarts. New connections follow the
new rules, and TunRay resets the open connections a change moves, so pages
that are already open move to the new route at once. IPv6 and QUIC
connections keep their old route until they close. Without the installed
service (the portable build), open connections keep their old route until
they reconnect. If the update fails, TunRay reconnects with the new rules
instead.

App rules use Xray's `process` matcher, which looks up the program that
opened each connection. The name is matched as written, capital letters
included. When Windows won't say which program opened a connection, for
example one from a protected system process, Xray logs "Unables to find local
process name" for each one. TunRay keeps one such line every 10 minutes in
Logs.

## The three modes

- **App ports.** Only apps you point at the local ports use the connection.
  The ports ask for a username and password by default, so other programs on
  the PC can't use them silently.
- **Whole PC.** The engine also points the Windows proxy at a local port. The
  previous proxy settings are written to a journal before anything changes and
  put back on disconnect, on shutdown, and on the next start after a crash.
  While the proxy is set, a `RunOnce` value under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce` runs
  `tunrayd.exe --restore-proxy` at this user's next sign-in, in case Windows
  shut down before the engine could restore it. Windows runs it once and only
  for this user, at their next sign-in. It does nothing while an engine is
  running, since that engine restores the journal itself, and every clean
  restore removes the value. The engine and `--restore-proxy` take turns on the
  journal through a named mutex. Whole PC carries TCP only: UDP, such as WebRTC
  and calls, goes out directly, and Store apps can't reach `127.0.0.1` without
  a loopback exemption.
- **VPN mode.** The service runs Xray's TUN inbound. Xray adds the routes,
  binds its own connections to the physical adapter so they can't loop (when
  Wi-Fi is connected, Xray 26.11.9 picks Wi-Fi over a cable whatever Windows'
  route metrics say), answers
  DNS through the proxy (see below), and adds Windows Filtering Platform rules
  that stop DNS leaking outside the tunnel. The adapter gets an IPv4 address
  and a unique local IPv6 address (`fd54:756e:5261::1/126`), so IPv6 for the
  internet follows the IPv6 routes into the tunnel instead of leaving through
  Teredo or the real adapter. With only a unique local IPv6 address, Windows
  still tries IPv4 first for names that have both. Xray 26.11.9 stops the whole
  start when Windows refuses the adapter's IPv6 address or routes, unless the
  DisabledComponents setting turns IPv6 off. So when the adapter doesn't come
  up, or Xray reports a failed or retried setup, the service waits for that
  adapter to go and starts once more without IPv6 on the adapter. If that
  works, it skips IPv6 until the service restarts. It also skips it from the
  start when DisabledComponents turns IPv6 off or the PC can't open an IPv6
  socket. Without IPv6 on the adapter there are no IPv6 routes into it, so
  Xray's `misconfigtun` filter blocks IPv6 outside it, and lookups answer with
  IPv4 addresses only. The names of two public DoH servers (`dns.google`,
  `cloudflare-dns.com`) are answered by Xray from fixed IPv4 addresses, so
  apps that look them up never wait for a lookup. A Hysteria2
  server gets a host route through the real adapter while VPN mode runs, so
  its UDP packets can't follow the VPN routes back into the tunnel. Without the
  kill switch, everything else sent to that server's address leaves outside
  the tunnel too. The route is removed when VPN mode stops, and after a crash
  when the service starts. It isn't moved when the PC changes networks during
  a session. With another VPN connected, Xray leaves through that VPN's
  adapter (or around it, when a test showed the server answers that way) while
  local-network traffic keeps using the real adapter. It journals the one
  network setting it changes, clears the Windows DNS cache when VPN mode starts
  and stops so old answers aren't reused. It goes live once the adapter is up
  and a real request to your test address has passed through the server, then
  checks lookups and a request through the adapter itself. A server's first
  encrypted handshakes after a cold start can take a few seconds, so when that
  check fails while the server still answers through Xray, the service checks
  again with the same Xray until 30 seconds after the check began, clearing the
  Windows DNS cache first when a lookup failed. If the server doesn't answer, a
  firewall refuses, or the 30 seconds run out, VPN mode stops and says why.
  Next to another VPN, or when App ports is running, both checks pass before
  it goes live. A server given by name is looked up before the adapter comes
  up, and Xray keeps that address. The portable build has no service, so it
  connects with the app ports instead and says so.
- **The adapter's start.** Xray starts its inbounds in random order. When the
  TUN goes first, its local ports open only once Wintun has made the adapter,
  so the service waits up to 24 seconds instead of 8 once Wintun says it's
  creating the adapter or Xray retries its setup. The adapter counts as up when
  it's up with this start's IPv4 address and, with IPv6, its IPv6 address too.
  It gets 15 seconds in all, and at most 4 of them between its IPv4 address
  and its IPv6 one. If Xray stops meanwhile, the start fails at once. The message says what was
  last seen and the last lines Xray printed about the adapter. A start after a
  failed or cancelled one waits at least a second, and up to 8 seconds, for
  that start's adapter to go, since Xray would reuse it.
- **DNS in VPN mode.** Windows sends its lookups to the adapter, and Xray
  answers them itself. For each new name it asks two resolvers through the
  server at once and takes the first answer: DNS over TCP to `8.8.8.8`, with a
  new connection per lookup, and DNS over HTTPS from `dns.google`, which the
  server looks up by name. Each gets 4 seconds, and expired answers are served
  while they refresh. TCP to `8.8.8.8` passes through most servers that carry
  TCP, as in the TUN modes of v2rayN (sing-box) and Hiddify. The HTTPS one
  covers servers that refuse connections to bare IP addresses. Up to 0.2.9 VPN
  mode asked four DoH servers at once, and through some free servers all four
  timed out while App ports and Whole PC worked. Sniffing reads the site's name
  from TLS, HTTP and QUIC for the rules, but the app's address is kept, so IP
  rules, the local network and the kill switch see the address the app asked
  for. Before VPN mode goes live, the service looks the test address's name up
  through Xray's own DNS, with a DNS query over TCP from Xray's password-protected
  SOCKS port to `192.0.2.53:53`, a documentation address that a routing rule
  hands to Xray's DNS. A start that skips its checks because the server passed
  a test in the last 30 minutes, and an OpenVPN server behind Xray, make the
  same lookup right after going live instead. A server that answers but can't
  carry these lookups stops the start, or VPN mode, with "Name lookups through
  the server failed". While VPN mode
  is on, server tests also look the test address's name up through each server,
  over TCP to `8.8.8.8` and over HTTPS from `dns.google`, and fail a server
  where neither answers. A test run's automatic removal of failed servers keeps
  these, since they may still work in App ports and Whole PC. Behind OpenVPN, Xray asks `8.8.8.8` over TCP and
  `1.1.1.1` over HTTPS through the OpenVPN tunnel, by address only, since a
  name would need a lookup that loops back into the adapter.
- **Privacy of lookups in VPN mode.** The lookups travel inside the server's
  encrypted connection up to the server. From there, a lookup over TCP to
  `8.8.8.8` is plain DNS, so the server and the networks between it and Google
  can read the names. A lookup over HTTPS to `dns.google` is encrypted up to
  Google. Google sees the names either way, and sees them coming from the
  server, not from this PC. The names of sites also reach the server in TLS and
  QUIC handshakes, as in every mode.

## OpenVPN servers

In VPN mode, Xray runs in front of OpenVPN, so your rules apply to OpenVPN
servers too. If another VPN blocks Xray's adapter, OpenVPN runs on its own,
without rules. The service runs OpenVPN itself: on Windows the official 2.6.23
build, every file checked against a pinned SHA-256, on a Mac 2.6.24 built from
its pinned source, and on Linux the distribution's own package:

1. The engine sanitises the `.ovpn` on import, keeping an allow-list of client
   options and inline certificates and keys. Certificate and key files the
   config names (`ca`, `cert`, `key`, `tls-auth`, `tls-crypt`, `tls-crypt-v2`,
   `extra-certs`, `pkcs12`, `crl-verify`) are taken from the files picked
   together with it, matched by a name with no folder, and put inline. The
   engine never opens a path from the config. The window sends only the
   picked files whose names appear in the config, at most 32 of them, and a
   file over 64 KB is refused. Text files must be PEM with no line starting
   with `<`, so a file can't add options, and a PKCS#12 bundle goes in as
   base64. The saved config holds no file names. Options that run programs,
   read or write files, or control OpenVPN (`up`, `script-security`, `plugin`,
   `management`, `log` and the like) are dropped. The service checks the
   config again before every start, since it runs OpenVPN as SYSTEM.
2. The service makes TunRay's Wintun adapter with the same pinned
   `wintun.dll` Xray uses, and starts OpenVPN on it with
   `windows-driver wintun`. ovpn-dco, OpenVPN's own driver, isn't used: it
   only handles AEAD ciphers and many free servers use AES-CBC.
3. TunRay adds a management socket on 127.0.0.1 with a random password, used
   only to stop OpenVPN cleanly, and the sign-in file when the server asks for
   one. These files sit in the service's protected folder and are deleted on
   stop, or as soon as a start is cancelled.
4. Lookups go to the tunnel: a Windows Name Resolution Policy rule, set while
   OpenVPN connects, sends every name to the VPN DNS setting (1.1.1.1 unless
   changed), and DNS outside the tunnel is blocked. Without that rule, Windows
   asked another adapter's resolver first and waited about 12 s. The adapter
   gets the lowest metric and no duplicate-address check (as WireGuard does),
   and OpenVPN sets its address through IP Helper (`ip-win32 ipapi`) instead
   of netsh, which stalled for about 3 s.
5. VPN mode reports success after OpenVPN prints "Initialization Sequence
   Completed" (with or without "With Errors"), the system resolver answers through the tunnel and a TCP
   connection has gone through the adapter. Xray starts alongside OpenVPN
   instead of after it, and the connection goes live before its last check,
   so a connect takes about the time of OpenVPN's own handshake. When OpenVPN
   runs on its own and its config or the server sets `redirect-gateway` (TunRay
   adds `redirect-gateway def1` when the config has none), Windows must also
   route 1.1.1.1 or 8.8.8.8 into its adapter before VPN mode goes live, as
   with Xray's adapter. Otherwise the start fails with "OpenVPN connected, but
   Windows doesn't send traffic into its tunnel". When a check through
   OpenVPN fails, before or after going live, and a TCP handshake from the
   tunnel's own address to 1.1.1.1 or 8.8.8.8 gets no answer either, the
   error says "OpenVPN signed in, but no traffic passed through its tunnel":
   the server took the sign-in and passes nothing. A firewall's refusal
   (WSAEACCES) is still reported as a firewall. When the handshake works, is
   refused or finds no route, the check's own error stays. When another VPN
   is connected, the message names it instead, since its routes or firewall
   can cause this too, and the server's last result is kept. A server
   that never answers fails after about 18 seconds (8 seconds a try, two
   tries with a 2-second pause when it has one address). A reset connection
   counts as no answer before the server is live. Before OpenVPN starts, every
   address of the server gets an OpenVPN hello at once, and the first to
   answer is tried first. Options the server pushes that don't apply here
   are skipped, as OpenVPN itself does. On stop or a crash TunRay removes the
   adapter, the lookup rule and the host route OpenVPN added to reach its
   server. A stop gives OpenVPN 1.5 seconds to tell the server it's leaving,
   then ends it, so `explicit-exit-notify` in a config doesn't hold up a switch.

Sign-in passwords are protected with Windows DPAPI for your account; the engine
unprotects one only to hand it to the service over its admin-only pipe.

## Other VPNs

On Windows and Linux, when you turn VPN mode on while another VPN takes all
traffic, the service disconnects that VPN first (`vpn-svc/src/takeover.rs`). It finds it
itself: the engine only asks, and names no program or connection. On Windows it
hangs up a connection from Windows' own VPN settings, or stops the service of a
WireGuard tunnel. On Linux it takes down a NetworkManager connection, stops a
running `wg-quick@` or OpenVPN service, or runs `wg-quick down` when only root
can change the config. It never kills the other VPN's program or changes its
settings, and only for a user who may administer the computer (in
Administrators on Windows, and in `sudo`, `wheel` or `admin` on Linux). With the kill switch
on, the block goes up before the other VPN goes down. A VPN that leads only to
some networks stays on. So does any other VPN, and one a server needs, because
its last test passed only through that VPN. TunRay then works beside it, as
described below. A reconnect TunRay makes by itself turns nothing off.

It also works the other way round. While VPN mode is on, the engine looks for a
VPN that connected after it and wants all traffic (`vpnd/src/daemon/give_way.rs`).
TunRay's own routes win then, so asking the system where traffic goes can't
tell. The engine reads the routes the other VPN added instead
(`vpn-core/src/full_vpn.rs`): a default route that beats the usual one, or
smaller routes that add up to at least three quarters of all IPv4 addresses. On
Linux it also reads the rules that choose a routing table. Once that holds for 4
seconds, TunRay disconnects, as if you had pressed Disconnect. With the kill
switch on it only shows a message, and disconnects later if you turn the kill
switch off while that VPN is still on. A VPN that TunRay started beside, or that
comes back within a minute after TunRay turned it off, doesn't count. If the
adapters or routes can't be read, nothing happens.

Every 3 seconds the engine checks the network adapters and the Windows proxy
(read-only, about 15 ms). Another VPN counts only while its adapter is up with
an IPv4 or IPv6 address that isn't link-local, and another app's proxy only
while it is set. An installed or running VPN app that isn't connected is
ignored. TunRay chains through another VPN, or refuses the kill switch next to
it, only when that VPN has an IPv4 address. Dial-up VPNs (IKEv2, SSTP, L2TP,
PPTP) count too: Windows reports which dial-up connections are VPNs, so
broadband PPPoE doesn't.
When that changes, the window updates straight away.

Some VPNs, Windscribe among them, run a firewall that only lets traffic out
through their own adapter. App ports and Whole PC still work, because apps
reach TunRay over loopback and Xray leaves through that VPN. VPN mode can't:
the firewall refuses connections from TunRay's adapter, and the service stops
at the second refusal and names the VPN instead of blaming the server.

When another VPN was connected as VPN mode started and the start fails on this
PC without a refusal Windows reports as a firewall, the failure carries the
cause `other_vpn` and that VPN's name. That covers an adapter that didn't come
up or carry traffic, lookups through the adapter that failed, routes that send
traffic past the adapter (OpenVPN's too), and Xray stopping while it sets the
adapter up. The app then names the VPN and says to disconnect it or turn off
its firewall or kill switch, or to use App ports or Whole PC. Failures that
come from the server, such as no answer or a refused sign-in, keep their own
explanation. Without another VPN these failures keep their usual cause.

## Kill switch

The kill switch is a setting for VPN mode. The engine sends it with every
VPN-mode start, and only to a service that reports protocol version 2 or later
in its hello. An older service would refuse the whole start, so the engine
says the service needs updating instead of starting without the block.

The service writes the block with the Windows Filtering Platform, in a
dynamic session with its own sublayer. Windows deletes every filter of a
dynamic session when the session's process ends, however it ends, so the block
can't outlive `tunray-svc.exe`. The filters sit on the connect and
accept layers for IPv4 and IPv6. A block at the lowest weight catches
everything, and permits above it let through:

- loopback,
- TunRay's adapters (Xray's TUN and OpenVPN's), by interface, updated as each
  new adapter appears and before VPN mode reports it's on,
- the service itself and the pinned `xray.exe` and `openvpn.exe`, both the
  copies the service runs from `%ProgramData%\TunRay` and the ones the engine
  tests with under Program Files. Only programs inside those two
  administrator-only folders are let through,
- DHCP, DHCPv6 and IPv6 neighbour discovery,
- the local network (private, link-local and multicast ranges), when **Let the
  local network through** is on,
- the addresses of one server, outgoing only, while **Test a server outside VPN
  mode** is on.

A direct test is never saved. The engine asks the service for it by address
(protocol version 9), at most 4 public addresses for at most 15 minutes, and
refuses the server in use and its entry server. The service ends it when its
time is up, on Stop and with the kill switch. Windows still routes apps into
the tunnel, so a test program has to bind to the physical adapter to leave
outside it. `vpnctl direct-test on|off|status` is the same switch from the
command line.

The block starts with the first start that asks for it and stays through a
replaced session, a failed start, a failed check after going live and Xray
being stopped for good. Only Stop, or a start without the kill switch, ends
it. The service also ends it once no client has had its pipe open for 30
seconds, so a crashed engine or a signed-out user can't leave the PC offline
until the service restarts. While the block is on and no session runs, the
service's status says `blocking`, and the app shows **Traffic blocked**.

Windows looks names up in its DNS Client service, which the block cuts off.
So while the kill switch is on, the service looks server names up itself,
over HTTPS from `1.1.1.1` and `8.8.8.8`, and falls back to an address it found
in the last 24 hours. It refuses the kill switch next to another VPN, since
the block would cut that VPN's own traffic.

When a running session drops under the block, or a switch or recovery fails
after VPN mode ran under it, the engine starts the last working server again
after 3, 10 and 30 seconds and then every minute, and with automatic recovery
on also the two fastest servers that passed their last test. A first connect
that fails isn't retried this way: the PC stays blocked and the window says
so. The retries stop when VPN mode runs, or when Disconnect, Quit, leaving VPN
mode or turning the kill switch off lifts the block. Tests that fail while the
block is on aren't saved, since the engine's own traffic and Windows lookups
can't get out, and a saved failure could get a working server removed.
Automatic subscription updates wait until the block ends.

The permits for TunRay's own cores mean a UDP flow Xray keeps for a direct
route can still leave outside the tunnel while connected, as described in
Xray issue #7533. The kill switch doesn't change that.

## Censored networks

**Split the TLS hello** adds Xray's `fragment` mask to the server's outbound
(`streamSettings.finalmask.tcp`), with the packets, lengths and delays from
Settings. It goes only on TLS and REALITY servers over TCP-based transports,
in tests, App ports, Whole PC and VPN mode. Before, a split like this needed
an extra `freedom` outbound. The mask works on the outbound itself, so a test
or connection bound to your real adapter stays bound. In VPN mode the engine
sends the split to the service with the start request. A service older than
the app refuses the field, so the engine asks the service's version first and
says so instead of starting without the split. Servers the split doesn't
apply to, such as Hysteria2 or OpenVPN, start without it on any service.

**Stronger split for Cloudflare servers** (F&F) puts two fragment masks in
`streamSettings.finalmask.tcp`: `tlshello` with `lengths` 0, 104, 1 and no
delay, then `1-1` with `lengths` 114, 1, a 1 ms delay and `maxSplit` 11. It
sets `tlsSettings.fingerprint` to `unsafe`, which makes Xray build the hello
with Go's own `crypto/tls`, and `cipherSuites` to 13 TLS 1.3 and ECDHE suites.
It applies to TLS servers over TCP-based transports only, because Xray refuses
`unsafe` for REALITY. All of it runs on upstream Xray 26.11.9. In VPN mode the
engine writes F&F into the copy of the server it sends to the service, as the
`fm` and `cs` fields a PattN link carries, so the service needs no setting for
it. A service older than protocol version 6 would drop those fields, so the
engine asks its version first and refuses the start with a reason.

A server's own `fm` field (from PattN, PattNG or Free-Configs links, or an
Xray config's `finalmask.tcp`) becomes its `finalmask.tcp`. Only `fragment`
masks with known settings (`packets`, `length`, `delay`, `lengths`, `delays`,
`maxSplit`) are kept, since the field is free JSON and other mask types need
other cores. `cs` becomes `cipherSuites` and `cp` becomes `curvePreferences`.
One set of splits goes on a connection: the link's own, then F&F, then
**Split the TLS hello**.

**A decoy** (`vpn-core/src/decoy`) is for networks that block a server by the
name in its TLS hello. The method is patterniha's and parsa222's, Decoy222 in
PattN. TunRay has its own implementation of it beside an unchanged Xray. On
Windows 10 1703 and later and on Linux it needs no driver and no administrator
rights:

1. Xray dials through a SOCKS outbound (`sockopt.dialerProxy`) to a relay on
   loopback, inside the engine, or inside the service in VPN mode. The relay
   has a random password and passes on nothing but connections that start with
   a TLS hello.
2. While the relay's connection opens, 32 more connections to the same
   address, with TTLs from 1 to 32, find how many hops away the server is. If
   none gets there, TTLs 33 to 64 are tried. The answer is kept in memory for
   6 hours.
3. The relay cuts the real hello into TLS records, so that one ends at the
   length of the decoy, a hello for `chatgpt.com`, and the real name is in two
   records.
4. The system sends the decoy straight from the relay's memory, with a TTL
   2 hops short of the server. Windows does that with a send buffer of 0, and
   Linux when the memory reaches the socket through a pipe (`vmsplice` and
   `splice`). Once the system counts the bytes as sent, and 30 ms later, the
   relay writes the first part of the real hello over them, puts the TTL back
   and sends the rest in 3 packets.
5. The server reports the first part as missing, and the system sends that
   memory again, now with the real bytes.

macOS copies what it sends and would send the decoy again, so steps 4 and 5 are
different there (`decoy/mac.rs`). The relay reads where the connection stands
(`TCP_INFO`: the next byte each side expects) and sends the decoy through a raw
socket, as a packet that looks like the connection's next one, with the TTL
2 hops short. The connection itself knows nothing of it. 30 ms later it sends the
whole real hello as usual. Only root may do that, so the relay runs in the
service in every mode, and the engine asks the service for its port and password
(`DecoyRelay`, protocol version 11). Until VPN mode has set the service up, a Mac
sends no decoys. The service gives its relay to nobody on Windows and Linux, where
it would be a way past the kill switch. On macOS any program of the signed-in
user can ask for it, as it can ask the service to stop.

If the server answers the decoy itself, the TTL goes down by one and the relay
tries again. For a server on one of Cloudflare's addresses and ports, it tries
`188.114.99.0` first, then the server's own address, then both again with
150 ms in step 4. WARP's own addresses are
left as they are. A new try starts after 900 ms without an answer, the first
answer wins, and the way that worked goes first next time. On Windows the
kill switch lets the service out but not the engine, so while VPN mode runs with
it on, the engine doesn't test servers with a decoy. On Linux it lets both out, and on macOS the relay is the service's. A WARP server over HTTP/2 can have the
decoy as a setting of its own, also as an entry server. A service older than protocol version
10 has no relay, and the engine refuses that start with a reason.

`vpn-core/tests/decoy.rs` tests all of it against a filter in a Linux VM or
WSL (`decoy_lab/up.sh`). On macOS, `scripts/mac-live.mjs` connects with a decoy
in App ports and VPN mode and looks for the decoy's packets with `tcpdump`. No
filter stands in the way there.

**Default TLS fingerprint** fills `tlsSettings.fingerprint` for TLS servers
whose link names none, when a config is built. It is never saved to the
server, so it doesn't change server ids or what the link says. In VPN mode
the engine fills it into the copy of the server it sends to the service.

**Hysteria2 port hopping.** The parser reads a port list from the address
(`host:443,20000-30000`) or from `mport`, keeps it tidied in the server's
extras with `hop-interval`, and puts the first port in the server's port. The
list is part of the server's id, so the same server with another port list is
another server. The outbound gets Xray's `udphop` mask last in
`finalmask.udp`, after the obfuscation, with the ports and an interval (30
seconds by default, 5 seconds at least). Xray then dials a new port from the
list at each interval. Salamander with a packet size range is gecko, as in
Xray's own config.

**mKCP seeds and headers.** Xray 26 keeps mKCP's seed and header type as masks
in `finalmask.udp`: the seed's encryption, or the plain format without one,
then the header (`antifilter::kcp_masks`). TunRay writes them there from links,
Clash files and v2rayN.

**Servers with `insecure=1`.** Xray 26 refuses `allowInsecure`, so TunRay
leaves it out and such servers fail their certificate check. Their test and
connect failures say why. **Trust certificate** opens a TLS connection to the
server with the link's SNI and ALPN, accepts whatever certificate it shows,
and closes once the certificate is in. The window shows its SHA-256 and asks.
On yes, the engine saves it as the server's `pcs` pin, which Xray checks as
`pinnedPeerCertSha256`. A pinned certificate is accepted even when it is
self-signed, and any other is refused. A subscription update carries the pin
over to the fresh copy of the server while its link still has `insecure=1`
and no `pcs` of its own. Hysteria2 shows its certificate over
QUIC, which this doesn't read, so those servers need a link with `pinSHA256` or `pcs`. While
the kill switch blocks traffic, the certificate can't be read.

**WARP over MASQUE.** Adding a WARP server makes a new P-256 key on this PC
and registers it with Cloudflare's WARP API (`api.cloudflareclient.com`) in
two requests: one makes a device, the next sets its MASQUE key. The answer
gives the endpoint's public key and the tunnel's IPv4 and IPv6 addresses.
The engine first asks directly. When that fails or takes longer than 2 seconds,
it also asks two other Cloudflare addresses with the same host name, 2 seconds
apart, since some networks block the usual ones. After 4 seconds it asks
through a throwaway Xray too, whose `freedom` outbound splits the TLS hello
(`warp::split_relay`), since some networks in Iran block the sign-up by reading
it. 2 seconds later, or as soon as that fails, it asks through the decoy relay
too, at `188.114.99.0`, `188.114.98.7` and `162.159.135.1`, without looking
the name up. The first answer is used. If they all fail while a session runs, it asks once
more through the session's SOCKS port. The server becomes an Xray `masque`
outbound with `masqueSettings.warp` holding the keys and addresses, at
`162.159.198.2:443` for HTTP/2 (TLS with ALPN `h2`) or `162.159.198.1:443`
for HTTP/3. Over IPv6 those are `[2606:4700:103::2]:443` and
`[2606:4700:103::1]:443`, and HTTP/2 gets no tunnel from the second one. The
STUN opener is an Xray `noise` mask on the HTTP/3 server: two copies of one
STUN binding request (88 bytes, with random ids and a valid fingerprint) go
out ahead of the QUIC handshake, and again after 15 seconds of silence. The
SNI goes in `tlsSettings.serverName`, and Xray checks the
endpoint's key against the saved one whatever the SNI. In VPN mode an HTTP/3
WARP server gets a route outside the tunnel for its address, like Hysteria2.

**WARP over WireGuard.** The same API takes one request with a new X25519 key
and answers with the tunnel's addresses and a three-byte client id, which goes
in each packet's reserved field. The server is a normal Xray `wireguard`
outbound at `162.159.192.1`, `[2606:4700:d0::a29f:c001]` or another WARP
address, on one of 14 ports, with an MTU of 1280. The random packets are an Xray `noise`
mask: three packets of 40 to 180 bytes before the handshake, and again after
15 seconds of silence. TunRay tells WARP from other WireGuard servers by
Cloudflare's public key. In VPN mode every WireGuard server gets a route
outside the tunnel for its address.

**Automatic WARP setup.** The engine looks for WARP connections that work on
the internet line itself, so its Xray processes are bound to the network adapter
and go past a connected VPN. Saved WARP keys are used again, and new ones are
registered only when there are none or nothing got through with the old ones.

1. Search: up to 8 rounds of 30 tries, one every 1.2 seconds, without waiting
   for the round before. The first round starts with what worked on this network
   before. A round has 12
   WireGuard tries (random addresses in WARP's 7 ranges, each on another port,
   with the random-packet opener), 10 HTTP/2 tries (the usual address and random
   ones in `162.159.198.0/24` and `162.159.199.0/24`, half with `chatgpt.com` as
   the SNI and half with other names) and 8 HTTP/3 tries. Where a decoy can be
   sent, a round has 2 more HTTP/2 tries with one, and the first round 3. A try has 4.5 seconds
   and counts when the test address answers through it. The search ends when 3
   of each kind work, 2 seconds after one kind has 3, or 4 seconds after the
   first answer.
2. Confirm: up to 3 candidates of each kind connect 3 more times from fresh
   Xray processes: MASQUE all at once, WireGuard one after another, since
   connections with the same key cut each other off. Two misses rule one out.
3. Upload: each kind's best sends up to 4 MB, for a few seconds, to
   `speed.cloudflare.com/__up`, because some networks let a connection start and
   then slow or cut it.

One that sends at least twice as fast as the other comes first, then the one
that connected every time, then the quicker answer. The best of each kind is
saved. It starts only from a button.

A MASQUE connection can also fail at random, and Xray doesn't recover it inside
the same process. So a connect that gets no answer from a MASQUE server tries
again with a fresh one, up to 4 times, and VPN mode adds the outbound again.

**A new WARP address.** Cloudflare picks a MASQUE connection's IPv4 address when
it starts, from a small set for the country it comes from. Other WARP endpoints
gave addresses from the same set, and so did a WireGuard server with its own
keys. So **New IP** reads the current
address from `https://1.1.1.1/cdn-cgi/trace` through WARP, reconnects, and reads
it again, up to 4 times. The first reconnect has to avoid the last 4 addresses,
the second the last 2, and the others only the current one. An answer that
didn't come through WARP doesn't count. WireGuard connections get an address per
connection inside the tunnel, so nothing is reconnected there.

**Entry servers.** A subscription's entry server is saved as a server id. When
one of its servers is tested or connected, the engine adds the entry server
as a second outbound, tagged `<tag>-via`, and points the server's
`sockopt.dialerProxy` at it. Split and F&F settings go on the entry
outbound, since that one meets the network. In VPN mode the service looks up
and routes the entry server's address, not the server's, and it gets the pair
from version 8 of its pipe protocol on. A chained
session starts afresh on a server change instead of changing in place.

A server that isn't from a subscription can have an entry of its own
(`vpnd/src/daemon/entries.rs`), saved with it and left out of shared links. By
default it's one more way to try, after a direct connection and the ways past a
filter. What works is kept for that server on that network, so another network
starts with a direct connection again. With **Always**, no test, speed test,
switch or reconnect dials the server itself. If its entry is removed, the engine
puts a dead end in the entry's place, so nothing can go around it, and says that
the server needs another entry.

## Staying connected

If Xray stops, it is started again, up to 3 times a minute in VPN mode and 5 in
the other modes. A restart counts as running only once Xray itself listens on
its port, checked the same way as the first start. A restart that fails that
check counts as another stop, so a core that can't come back ends the
connection with a message instead of showing as connected. In App ports and
Whole PC with Recover on its own on, the engine then tries to connect again
(`daemon/crashes.rs`): the same server first, then its group and another
group's best. It waits 3, 10 and 30 seconds and then a minute between rounds,
and the waits start short again only after a connection that lasted 5 minutes,
a disconnect or a pick of yours. Until it's back, apps go online without TunRay.

These tries, and the ones that bring VPN mode back, end after 30 minutes
(`daemon/patience.rs`). So does VPN mode itself when it's on and no server
answers: the engine ends the session with `Hold` when the kill switch is on,
which leaves the block, and with `Stop` when it's off. A service older than
version 12 can't keep the block, so VPN mode stays on there. The time adds up over connections that drop again
within 5 minutes, so a server that comes and goes can't keep them running. If
something else ends the session in the service, the kill switch's block goes
with it, so the engine starts VPN mode again at once to bring the block back.
After three of those in a row it waits like above and has the service block
traffic meanwhile (`SetKillSwitch` without a session, from version 12 of the
pipe protocol on). With an older service, or if the service refuses, traffic
goes out directly until VPN mode is back. The time starts again after a longer connection, a network
change, waking up, a connect or a disconnect, and stands still while the PC
sleeps or has no network. Giving up leaves the kill switch's block as it is: the
engine then stays up without the app, since the service ends the block once no
engine is connected to it.

`vpn-on.json` in the data folder says that VPN mode is on and through which
server (`daemon/comeback.rs`). A disconnect, leaving VPN mode and a normal quit
empty it. An engine that finds it filled follows one that crashed. If the
service still runs the session, the engine takes it over. Otherwise it connects
again with the tries above, in what is left of their 30 minutes. The file also holds the
sign-in it was written in, so a restart of the computer doesn't count as a
crash, and **When the app opens** decides then. After a fourth crash within 10
minutes the engine stays off and says so. It ends a session that still runs with
`Hold` (version 12 of the pipe protocol), which leaves the kill switch's block
on. If the service has ended the block meanwhile, the engine asks for it again.

When a connect fails and the network check blames the server, the server is
marked as failed. If TunRay had picked it (`connect_auto`) and Recover on its
own is on, the engine tests the likely stand-ins once
(`daemon/fallback.rs`), the same ones a recovery would race, and connects to
the best. It stops if you do anything else meanwhile, when this computer has no network,
and while the kill switch blocks. A failed WARP server starts the WARP search
instead when **Keep WARP working on every network** is on.

The engine's link to the VPN-mode service can drop while the service keeps
VPN mode running. The engine then asks the service again, every 200 ms for 2 seconds and then every 2 seconds, and
shows "Checking VPN mode…". VPN mode stays on if the service still runs it, and
turns off with a message once the service says it stopped, Windows reports the
service as stopped, or 30 seconds pass without an answer. Each question waits
at most 5 seconds. The service sends Xray's log lines only to the link that
started the session, so after a dropped link Activity stays empty until the
next connect.

While connected, the engine checks the connection every 30 seconds. With
Recover on its own on, it also reads the traffic counters every 2 seconds and
treats 2 seconds of apps sending at least 200 bytes with nothing back from the
server's outbound (`statsOutboundDownlink` of `proxy` and `proxy~N`) as a
stall. A missed check gives the live server half its grace (four
times its recent check time, 2 to 6 s) to answer through the connection before
the race starts; after a stall the race starts at once and the grace is at
most 2.5 s. Then
the live server, every server of its group (up to 64 a round, failed ones
included) and the other groups' working servers are tested from fresh cores
at once (`failover_candidates` and `next_racers` in `resilience.rs`, never
OpenVPN). A winner is taken once the live server failed or its grace ran out:
the fastest group answer, collected until the group is done or 1.5 s after
its first answer, with a server of the same account and TLS name or REALITY
key preferred when within 100 ms. While nothing in the group answers,
every server of it gets a fresh try every 2 s with 8 s to answer, since a line
can drop everything for a few seconds. Another group's answer is used only
after 10 s of that. In VPN mode they
are tested on the physical adapter, with server names looked up through the
service earlier while the connection worked. A group answer waits up to 1 s for a fresh connection to the live server.
If the live server answers from a
fresh core, its connections are reset and it stays. While nothing answers, the
check comes back every 10 s for 6 rounds, then every 30 s, and in a big group
each round takes servers that haven't had a turn yet. After sleep or a network
change the same round runs, and when nothing answers, the live server is
connected again from a fresh core. App ports and Whole PC keep that core running
and keep checking. VPN mode that fails to start is off, so the engine tries
again after 3, 10 and 30 s, then every minute, the same loop the kill switch
uses. Without the kill switch it tests the servers outside VPN mode first, since
a start takes apps offline until the server answers. It does this only if VPN
mode was on or had passed its checks since the user connected, and the engine doesn't
close for being idle meanwhile.

A recovery that left the group looks back at it (`daemon/home.rs`): first
after 5 s, then less often, up to once a minute, until it answers twice in a
row, 3 s apart. The
connection then goes back to the server the user was on, or to the fastest of
its group if that one is still down. Leaving again within 15 minutes of the
last time doubles the wait, up to 10 minutes. Picking a server or
disconnecting ends it.

Every move the engine makes by itself first passes the switching rules
(`daemon/switching.rs`): the race above, the way back, a move to a faster
server, the next server after a failed connect, retries under a kill-switch
block and connecting to the fastest at launch. Servers known to break a rule
aren't tested. The others are asked for `https://1.1.1.1/cdn-cgi/trace` through
their own test core (`TestOptions::country`), and an answer with a country the
rules leave out doesn't count. An unreadable country counts as left out
when a rule depends on it. Countries that were read are kept in
`countries.json`; a name (`vpn-core/src/country.rs`) only decides what is worth
testing, and stands in under a kill-switch block, where nothing can be tested.
WARP counts as the user's own country. "Same" means the server the user picked,
also after several moves. The exit read after each connect checks a server the
engine picked once more, and if its country breaks the rules the race runs again
without it, at most once a minute.

Switching between Xray servers changes the running core instead of starting
a new one. The core's API has no listener of its own; the engine reaches it
through an HTTP inbound (`in-ctl`) on a random port with a random password,
whose only route is the API. The new server is added as `proxy~N`, the rules
are pointed at it, the old outbound is removed (its open connections drain),
and changed local inbounds are removed and added. In VPN mode the service does
the same on its Xray (`SwapServer`, protocol 7), checks the new server through
a staged route first, and resets the old server's connections.

The background retest, when it's on, is checked every 30 seconds. Once a full
interval has passed since connecting or since the last run, and no test,
speed test, recovery or kill-switch block is going on, it starts a real test
of the live server's group: the live server first, at most 200 servers, 4 at a
time, through the same tester as a test you start. If the user starts a test,
it cancels the run and starts after it. After a background run, with Move to a much
faster server on, the engine compares the run's real-delay results. It moves
to the fastest server that passed when the live server also passed and took
at least twice as long and at least 150 ms longer, and no connect or switch
happened in the last 10 minutes. The move goes through the same connect path
as a recovery, so the old connection stays if the new one fails its check.
A disconnect stops a background run that is still going. Windows'
metered-network setting isn't read.

## Live traffic

Every core started for a live connection, in every mode, gets Xray's `stats`
and inbound byte counters, and a `metrics` listener on a free port at
`127.0.0.1`. Test cores never get them. The counters are the inbound side,
everything apps hand to TunRay's ports or adapter, because Xray 26.11.9 leaves
the uplink of VLESS and Shadowsocks outbounds at zero. The engine reads
`/debug/vars` once a second, only while a window or the tray tooltip asked for
traffic, and turns two readings into speeds. A reading from a new core, or one
lower than the last after Xray restarted, counts from zero instead of going
negative, so totals carry on across switches and restarts. A gap of more than
5 seconds gives no speed for that second. Totals reset when the connection
turns off.

In VPN mode the service runs Xray, so the engine asks the service with a
`Traffic` request, which the service answers from its own Xray's counters.
Services older than this version don't know the request, and the engine
doesn't ask them. OpenVPN on its own has no Xray, so it isn't counted. The
counters never leave the PC, but `127.0.0.1` is open to every process on it,
under any account, in every mode. In VPN mode that Xray runs as SYSTEM, the
service's account, and any user signed in to this PC could read its traffic
counters. The same listener also serves Go's `/debug/pprof` pages, as Xray
builds it, so a program on this PC could also read Xray's memory and CPU
profiles there.

## Subscriptions

A subscription is saved with its address. Updating downloads it over every
route at once (the normal route, your real adapter when another VPN is on, and
the live connection when that's allowed) and keeps the first answer. Several
subscriptions update in parallel. Servers it still lists keep their id and test results, new ones are
added in the provider's order, and ones it dropped are removed, except the
server you're connected to.

Providers and panels such as 3x-ui, Marzban and Remnawave also send details in
the response headers. TunRay reads `subscription-userinfo` (traffic used and
allowed, expiry), `profile-title` (plain or `base64:`), `profile-update-interval`,
`support-url` and `profile-web-page-url`. A new subscription takes the
provider's title as its name, the provider's interval replaces the automatic
update interval for that subscription, and a warning appears once per run
within 3 days of expiry or at 90% of the traffic. Only web and Telegram links
are opened.

Each subscription can have its own User-Agent, sent instead of
`TunRay/<version> (v2rayN-compatible)`, since some providers hand out a
different list to each app. It must be printable ASCII, up to 200 characters.
A name filter is a regular expression on server names, case ignored, and a
leading `!` keeps the servers that don't match instead. It runs on every
update, after the download is read and before the list is merged, so a server
it leaves out is removed like one the provider dropped. TunRay uses the Rust
`regex` crate, which never backtracks, with a 1 MB limit on the compiled
pattern, so no pattern can stall an update. If the filter leaves nothing, the
update fails with a message and the servers stay as they were.

**Device ids.** Panels such as Remnawave and PasarGuard can limit how many
devices use a subscription and count them by an `x-hwid` header. TunRay sends
that header only for a subscription with **Send a device id** on. The value is
the first 16 bytes of a SHA-256 over a random secret and the provider's host
name, so it stays the same for one provider and differs between providers. It
holds nothing about the PC. The secret is made the first time an id is needed,
kept in `device-id.json` and left out of backups. A reply that says the header
is missing or the limit is reached (`x-hwid-not-supported`,
`x-hwid-max-devices-reached`, or PasarGuard's 403 text) becomes a message that
says so, and any placeholder servers in it are left out.

**Open-in-app links.** `<app>://import/<address>`, and `install-config`,
`install-sub` and `import-remote-profile` with a `url` parameter, are read as
the subscription inside them (`parse::import_link`). Only `http://` and
`https://` addresses are taken.

## Backups

**Settings › Backup › Save a backup** writes `tunray-backup-<date>-<time>.json`
(UTC) to the Downloads folder. It is JSON with `format: "tunray-backup"`,
`version: 1`, the servers, the subscriptions with their options, the rules and
the settings. It leaves out the OpenVPN usernames and passwords, which are
protected for one Windows account with DPAPI and couldn't be read on another
PC, the local-port password, test results, and the settings that belong to
this PC's session (the mode, the Windows proxy switch and the last server).
Everything else is plain text, including server passwords, UUIDs and keys, as
in share links. TunRay refuses a backup while one of its data files couldn't
be read at start-up, since the copy in memory is then the defaults.

Restoring reads the whole file first. A file without the format marker, one
with a newer version number, or one over 20 MB is refused before anything
changes. Entries this version can't read are counted and skipped. OpenVPN
configs are checked again the way an import checks them. Settings from the
file go through the same checks as a change made in the window.

- **Add** keeps everything you have and brings in servers by id,
  subscriptions by address and rules by what they match. A subscription whose
  name is taken by a subscription or a group gets a number after it, and its
  servers move with it. Servers added by hand in a group named like one of
  your subscriptions go to a numbered group too, since an update replaces
  every server in a subscription's group. Your settings stay unless you turn
  on **Also restore settings**.
- **Replace** disconnects first, then swaps the servers, subscriptions and
  rules for the file's. It is refused while a test or subscription update is
  running, and for a file in which it could read no server or subscription,
  so an empty file or one from a newer TunRay can't empty your list.

The new state is built in memory, then saved file by file, subscriptions
first and the server list last. Before a Replace, the current list is saved
as a backup in Downloads (`RestoreReport.kept`), so restoring that file undoes
it. Each save also keeps the previous file as `.bak`, as every save does. If a file can't be saved, the restore says which one.

## Share links

A server's id is a hash of its address, port, protocol, transport and
security, plus the port list for Hysteria2, so two links for the same server
are one server whatever their names. Copy link and the QR code are written by
the engine from the saved server, not kept from the import, so a renamed
server shares its new name and a pinned certificate goes along as `pcs`. Fields TunRay doesn't use itself are
kept on import and written back. VMess comes out as v2rayN's base64 JSON,
Shadowsocks as SIP002, and a Hysteria2 port list as `mport`. Every link reads
back to the same server, which the tests check for each link form TunRay
imports. Nothing is sent anywhere: the link is made on this PC and the QR code
is drawn in the window.

Edit link reads the new link the same way an import does, keeps the server's
name and group, and works out the id again. Test results go with the old
details, and the last-used server moves to the new id. The engine refuses an
edit while that server is connected, connecting or being tested, and when the
new link is a server already in the list.

## Xray JSON, SOCKS and HTTP

Pasted text, a `.json` file and a subscription's body go through the same
check. JSON whose outbounds name their kind in `protocol` is an Xray config,
and JSON that uses `type` is a sing-box config. An array counts when it holds
at least one Xray config, which is how JSON subscriptions arrive. Each server
outbound (VLESS, VMess, Trojan, Shadowsocks, Hysteria2, WireGuard, SOCKS,
HTTP) is turned into a share link with its `streamSettings` and read by the
same link parser as everything else, so a server from Xray JSON is the same
server as from its link. `freedom`, `blackhole`, `dns` and `loopback`
outbounds aren't servers and are left out without a note. A `dialerProxy`
that points to a `freedom` outbound with a fragment is noted in Logs with a
pointer to **Split the TLS hello**. A `fragment` mask on the outbound itself is
kept as the server's `fm` field, and `cipherSuites` and `curvePreferences` as
`cs` and `cp`. Any
other `dialerProxy` is noted too, and the server is dialled directly.

SOCKS and HTTP servers become Xray `socks` and `http` outbounds, with a user
and password when they have one, and TLS when the config asks for it. Only
VLESS and VMess servers get multiplexing. An HTTP proxy has no share link, because an `http://`
address is a subscription. Importers build an internal `http://` form that
only they can read, so a pasted `http://` address never becomes a server.
Xray's HTTP outbound carries TCP only. In VPN mode, UDP to such a server
fails, so calls and games may not work. A SOCKS server carries UDP if the
proxy allows it.

The VPN-mode service reads SOCKS and HTTP servers from version 4 of its pipe
protocol on. The engine asks the service for its version before it sends one,
and an older service gets no Start: the connect stops with a message to
reinstall TunRay or use App ports or Whole PC.

## What it stores

| Where | What |
|---|---|
| `%LOCALAPPDATA%\app.tunray.desktop\` | Servers, subscriptions, settings, test results (`network-results.json` holds those of other networks, `countries.json` the countries read through your servers and your own), the local-port password, the secret device ids are made from (`device-id.json`, only once a subscription sends one) and a small rotating log. `window.json` holds the window's place and size, the tray menu's text in your language, the ids of the servers you used lately and the global shortcuts. The app registers those shortcuts with Windows itself, so they work while the window is unloaded in the tray. |
| `%ProgramData%\TunRay\` | The service's copy of Xray and its VPN-mode config, writable only by SYSTEM and Administrators. |

## Network requests

TunRay connects to your servers, downloads your subscription addresses, and
fetches the test address. When a connection fails, it also makes one direct
request to the test address and opens a TCP connection to port 443 of
Cloudflare, Google and Quad9 (`1.1.1.1`, `8.8.8.8`, `9.9.9.9` and their IPv6
addresses), outside the proxy, to tell whether your internet, your network's filtering or
the server is the problem. A few seconds after it starts, when its window is
opened after more than an hour, and every 6 hours, it asks GitHub for
`releases/latest/download/latest.json` to see whether a newer version is out
(off with Settings › About › Update automatically). A new version is downloaded
in the background and installed only if its signature matches the key built
into the app, when you choose Restart to update. The Android app reads
`SHA256SUMS.txt` from the newest release instead ([Updates](android.md#updates)). While the kill switch is on,
the service looks up server names over HTTPS from Cloudflare (`1.1.1.1`) and
Google (`8.8.8.8`), outside the tunnel. When Windows can't find a
subscription's address, or takes longer than 4 seconds, the engine looks that
name up at the same two (`vpn-core/src/doh.rs`), over HTTPS first and with
plain DNS when that gets no answer. It asks them for a server's name too when
Windows gives a public name only addresses of a private network, such as
`10.0.0.1`, as some filters do. The address they give is then used first. A
private address on the network this PC is on is left alone, and so are names
such as `nas.local` and names the public resolvers don't know. So a server
name that only a company's own DNS knows, given a private address elsewhere in
that company's network, is seen by Cloudflare and maybe Google. Real tests download 64 KB from and
upload 32 KB to Cloudflare's speed test through each server that answers,
unless Settings › Testing › Check that data flows is off. When you run a speed test, it
downloads from Cloudflare's speed test (`speed.cloudflare.com`) or the address
set in Settings › Testing, through the servers being tested. The WARP setup
gets keys from Cloudflare and sends it test data. After each connect or
switch, and for **New IP**, the engine reads the address and country sites see
from Cloudflare (`https://1.1.1.1/cdn-cgi/trace`) through the connection
(`daemon/exit.rs`), unless a rule sends that address out directly or blocks it. While
a switching rule needs countries, real tests read the same address through each
server that answers. With "Never switch to my own country" on and no country
set by hand, the engine also reads it directly, only while VPN mode is off, no other
VPN is on and nothing is blocked: at start, after a network change and every 6
hours, or 5 minutes after a try that failed. **Trust
certificate** opens one direct TLS connection to that server to read its
certificate. **Check services** opens `web.telegram.org`, `www.youtube.com/generate_204`,
`www.instagram.com` and `api.openai.com/v1/models` through one server, without
following redirects; 403 and 451 count as refusing the country
(`tester::check_services`). **Find a clean Cloudflare address** starts one
Xray with the server at 96 addresses from Cloudflare's published IPv4 ranges
(`cfscan::RANGES`), keeping its domain as SNI and Host, and runs the normal
real test through each. A server tried or dialled with a decoy gets the
connections that measure its distance and a TLS hello naming `chatgpt.com`,
and one behind Cloudflare is also dialled at `188.114.99.0`. A
request for WARP keys goes there too, and the WARP search sends decoys to WARP's
own addresses only. Nothing is sent to
ChatGPT. The names of such servers are looked up by the system, or over HTTPS as
above. TunRay makes no other
requests: no telemetry, accounts or other IP lookups. A subscription download
carries a device id only when **Send a device id** is on for it.

## When a connection fails

The failure message names the likely cause, in your language:

| Direct test address | Known addresses | Message |
|---|---|---|
| answers | either | Your internet works, so this server is blocked or offline. |
| no answer | answers | Your network only lets some sites through (whitelisting). |
| no answer | no answer | Nothing on the internet answers. |

The known addresses are port 443 at Cloudflare, Google and Quad9, over IPv4 and
IPv6 at once. One that answers is enough.

When the ways past a filter were tried and none worked, the engine also knows
what happened to the server's own connection. If its port opened and something
other than TLS, such as a plain HTTP page, or a reset came back in place of the
server's TLS answer, the message says that the network probably blocks the
server by its name, unless the internet is down. It reads this from the log of
the test's Xray and sends nothing extra for it. A broken server can send a reset
too, so the message only says probably.

When the failure comes from this PC instead, such as a taken local port, a
firewall rule, another VPN's routes, the VPN-mode service or an OpenVPN sign-in
problem, the engine tags the message with a short cause code (for example
`port_taken` or `ovpn_routes_missing`). The app turns that code into a plain
reason and a next step in your language, with a button to the right setting
where there is one. Messages without a code still use the checks above.
