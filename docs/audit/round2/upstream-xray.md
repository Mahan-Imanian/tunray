# Upstream Xray risks for VPN mode (pinned Xray 26.11.9)

Date: 2026-12-05. Scope: XTLS/Xray-core issues #7387 and #7533, releases after v26.11.9, and how TunRay's generated TUN config meets them.

Labels:

- **Read**: taken directly from the issue thread, the GitHub API, the Xray source at tag `v26.11.9` (commit `676eaf66`), or TunRay's source.
- **Inferred**: a conclusion drawn from reading code. Not reproduced. Nothing here was run against a live TUN: TunRay, its service, VPN mode and Xray's TUN were not started on the audit PC.
- **Run**: only `D:\tunray\core\cores\26.11.9\xray.exe version`, which printed `Xray 26.11.9 (Xray, Penetrates Everything.) 676eaf6 (go1.27.3 windows/amd64)`, the same commit as the upstream tag.

Upstream file references are to `proxy/...` at tag `v26.11.9` unless marked `main`.

## Summary

| Issue | State upstream | Verdict for TunRay | Fixed in |
|---|---|---|---|
| #7387 TUN fails with "unable to set DNS > Access is denied" (DisabledComponents = 0x28) | Closed 2026-11-12, not an Xray bug | **Does not affect** as an engine defect; an environment-only failure mode remains | No fix needed; the IPv6-off handling (#7341, `2d287bbd`) is already in v26.11.9 |
| #7533 UDP flow outlives its socket; the next program on that port inherits the route | Open, no fix merged | **Affects TunRay** (inferred from config and code; not reproduced) | Not fixed in any release or on `main` as of 2026-12-05 |

Releases (Read, `GET /repos/XTLS/Xray-core/releases`): the newest is v26.11.9 (published 2026-11-09). There is no later release or pre-release, so an engine update cannot fix either issue today.

## 1. Upstream findings

### 1.1 Issue #7387

Read (issue body and both comments):

- Reporter: Windows 11 24H2, `DisabledComponents = 0x28`, IPv4-only TUN config. Start fails with `proxy/tun: unable to set DNS > Access is denied`. They blamed `SetDNS` running for both families and `ipv6Off()` only accepting bit `0x10`.
- Maintainer (2026-11-12, closed the issue): `0x28` does not disable IPv6 on interfaces; the same config starts fine on v26.11.9 with `0x28`. Only the `0x10` bit disables IPv6 on the TUN.
- Reporter follow-up (2026-11-13): the real cause was broken permissions on `HKLM\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters` (recreated by some tool, inheriting read-only rules). Copying the DACL from `Tcpip\Parameters` fixed it.
- No linked PR or commit; the timeline has no cross-references.

Code at the tag (Read):

- `tun/tun_windows.go:105-113` `ipv6Off()`: `return err == nil && value&0x10 != 0`.
- `tun_windows.go:158-165` `ignored()` forgives IPv6 errors only when `ipv6Off()` is true.
- `tun_windows.go:178-245` sets routes, addresses, interface, then DNS per family; `SetDNS(family, dns, nil)` at line 234 also runs for IPv6 when `dns` has no IPv6 server.

Related commits (Read, `GET /compare/<sha>...v26.11.9`):

| Commit | Title (shortened) | In v26.11.9 |
|---|---|---|
| `ad98ffd4` (#7325) | Ignore `dns` IPv6 setup error when no IPv6 gateway/route | Yes |
| `36756ad6` (#7332) | IPv6 entries in `dns` exit the core when IPv6 cannot be set up | Yes |
| `2d287bbd` (#7341) | Log IPv6 setup errors instead of exiting when DisabledComponents turns IPv6 off; "misconfigtun" blocks IPv6 then | Yes |

`proxy/tun` commits after the tag (Read): `7daa8e4b` (freedom `finalRules` renamed to `firewall`), `1c5a1fbf` (end UDP flows when the inbound closes), `d9131d38` (Wintun `guid`), `862e59a2` (file consolidation). None changes IPv6 DNS setup or UDP flow keying.

### 1.2 Issue #7533

Read (issue body; no comments; the only cross-reference is the reporter's own downstream issue):

- The TUN keys UDP flows by source address and port only. The first packet's destination picks the route; later packets from that source reuse the flow and outbound, each to its own destination, without routing.
- The flow lives until the outbound's idle timeout. Windows reuses ephemeral ports quickly, so a new program on that port inherits the old route.
- Main trigger: the DNS Client sends LLMNR (224.0.0.252:5355, ff02::1:3) and mDNS (224.0.0.251:5353) into the TUN from ephemeral ports. The stack drops packets *from* multicast, not *to* multicast. With private/multicast routed to `freedom`, each leaves a direct flow.
- Reporter's measurements: 15-25 % of fresh-port UDP DNS queries reached 1.1.1.1 from the real IP; 9 of 40 STUN requests showed the real IP; TCP unaffected. `autoSystemWfpBlockLeak` does not stop it because Xray itself sends the packets.
- Reporter's workaround: freedom `finalRules` `{"action":"block","ip":["224.0.0.0/4","255.255.255.255/32","ff00::/8"],"delay":0}`. Routing multicast to `blackhole`, or a block with default delay, holds the flow 30-90 s and silently drops the next owner's UDP.

Code at the tag (Read):

- `tun/udp_fullcone.go:40`: `conn, found := u.udpConns[src]`. A found packet is queued into the existing flow with `data.UDP = &dst`.
- `tun/stack.go:216`: the drop condition has `p.src.IsMulticast()` but not `p.dst.IsMulticast()`.
- `freedom/freedom.go:616-659`: each UDP packet goes to its own `b.UDP` destination; `finalRules` are checked per packet (line 655: block means `b.Release(); continue`).
- `tun/tun_windows_wfp.go:331`: `weightXray // permit Xray`; the comment at 334-336 says the filters apply "for every program but Xray itself".
- `features/policy/policy.go:131`: default `ConnectionIdle: time.Second * 300`.

`main` (Read, 2026-12-05): `proxy/tun/stack.go:221` has the same condition; `udp_fullcone.go` still looks up `u.udpConns[src]`. No merged PR references #7533. Open PR #7528 ("TUN: add an optional flow admission hook") checks each UDP datagram, but only through a Go callback passed by an embedding app; TunRay runs `xray.exe`, so it could not use it (inferred).

## 2. TunRay's TUN config (Read)

`core/crates/vpn-core/src/xray/config.rs`:

- `:266` `TUN_ROUTES`: four IPv4 /2 and four IPv6 /2 (`::/2`, `4000::/2`, `8000::/2`, `c000::/2`), so `route4` and `route6` are both true in Xray.
- `:289-290` defaults: subnet `172.19.0.0/30`, `dns` `["1.1.1.1", "8.8.8.8"]` (IPv4 only).
- `:307` `LAN_RANGES` includes `224.0.0.0/4`, `255.255.255.255/32`, `ff00::/8`, `fe80::/10`, `172.16.0.0/12`.
- `:319` `autoSystemWfpBlockLeak` `["dns", "misconfigtun"]`, or `["misconfigtun"]` when `block_leaks` is false.
- `:320-334` `in-tun`: IPv4-only `gateway` (`:327`), `dns` set (`:328`), `autoSystemRoutingTable` (`:329`), `autoOutboundsInterface` `"auto"` or the chained adapter (`:330`).
- `:335` `dns-out` outbound (`protocol: dns`, no rules).
- `:340-344` internal DNS: DoH (`TUN_DOH` `:301`, or `FRONTED_DOH`), `queryStrategy` `UseIP` (`UseIPv4` behind OpenVPN).
- `:359-363` rules in order: `in-tun` UDP 53 to `dns-out`; `dns-internal` to `proxy`; loopback + `LAN_RANGES` to `direct` (or `lan`, a freedom pinned to the physical adapter when chained, `:354`). Everything else falls to the first outbound, `proxy`.
- No `finalRules` on any freedom outbound and no `policy`, so the 300 s idle default applies.

`core/crates/vpn-svc/src/vpn.rs`:

- `:513-516` `block_leaks: !chained`.
- `:528-530` a user DNS setting replaces `dns` with one `IpAddr` (may be IPv6).
- `:537-541` OpenVPN-fronted mode inserts the OpenVPN server addresses as rule 0 to `direct`.
- `:543-545` user routing rules are appended after the base rules.
- `:550` `Supervisor::start`, `max_restarts: 3`.
- `:899-919` `wait_adapter_ready` checks only that the adapter is up (and optionally has IPv4). No IPv6 check.
- `:770-798` `verify` checks the server via SOCKS and a request through the adapter; no UDP leak check.

`core/crates/vpn-core/src/netenv.rs`: adapters via `GetAdaptersAddresses`, IPv4 addresses only (`:227-238`). No `DisabledComponents` or `Tcpip6` handling anywhere under `core/` (Read, Grep).

## 3. Verdicts

### 3.1 #7387: DOES NOT AFFECT (as an engine defect)

1. Upstream closed it as an environment problem; the reporter confirmed a damaged registry ACL (Read). No fix exists or is needed.
2. The pinned version already has `2d287bbd` (Read). With bit `0x10` set (0x10, 0x11, 0xFF), errors for TunRay's IPv6 routes and DNS are logged, and `newLeakFilters(leaks, route4, route6 && !off6)` (`tun_windows.go:298`) makes "misconfigtun" (requested at `config.rs:319`) block IPv6 outside the TUN.
3. The reverted #7332 escape hatch required `!route6`, and TunRay always installs IPv6 routes (`config.rs:266`, `:329`), so it would not have helped TunRay anyway (Inferred).

Residual risk (Inferred): on a PC with the same damaged `Tcpip6\Parameters` ACL and no `0x10` bit, VPN mode fails at start (whether at `SetRoutesForFamily(AF_INET6)` or `SetDNS(AF_INET6)` first is unknown). Xray exits and `start_tun` returns the error (`vpn.rs:550-556`). This fails closed: no tunnel, no leak. TunRay shows only Xray's raw error text.

### 3.2 #7533: AFFECTS TUNRAY (Inferred, not reproduced)

| Condition in #7533 | TunRay |
|---|---|
| Multicast/broadcast routed to `freedom` | `LAN_RANGES` (`config.rs:307`) to `direct`/`lan` (`:362`) |
| Everything else to the proxy | Unmatched traffic goes to `proxy` (`:256`, `:317`) |
| `freedom` leaves by the physical interface | `autoOutboundsInterface` `"auto"` (`:330`); `lan` pinned to the physical adapter (`:354`) |
| WFP "dns" on | `:319`; Xray is permitted (`tun_windows_wfp.go:331`) |
| No per-packet guard on freedom | No `finalRules` |
| Default idle | No `policy`; 300 s |

What leaks (Inferred): once any UDP flow from source port P goes to `direct`, a different program that later gets port P sends its UDP to any destination via `direct`, from the real IP, for up to the idle timeout. That covers QUIC (UDP 443), STUN/WebRTC, game/VoIP UDP, and plain UDP DNS to public resolvers: the port-53 rule (`config.rs:360`) applies only when a new flow is created, so a query entering an existing `direct` flow skips `dns-out` and DoH.

Triggers in TunRay (Inferred):

- LLMNR/mDNS from the DNS Client into the TUN.
- Directed broadcast inside TunRay's own /30: subnets come from `172.19-31.0.0/30` (`netenv.rs:188-191`), inside `172.16.0.0/12`, so NetBIOS to e.g. `172.19.0.3:137` goes to `direct`. The reporter's log shows exactly that flow.
- Real LAN UDP (printers, casting, SSDP 239.255.255.250, LAN games) and any user rule to `direct` (`vpn.rs:543-545`). A multicast-only workaround does not cover these.
- OpenVPN server addresses to `direct` (`vpn.rs:537-541`): unlikely trigger, since those come from OpenVPN's own long-lived sockets.

Not leaking through this path:

- TCP (per-connection flows).
- Flows first opened to `dns-out` (Read): non-DNS packets are dropped (`dns/dns.go:248-251`); non-A/AAAA queries get an empty reply by default (`dns.go:148-151`). Nothing goes out in clear.
- Flows first opened to `proxy`: later packets go through the server. A routing error for LAN-bound UDP, not a privacy leak.

Engine update: does not help; no newer release and `main` has the same code (Read).

### 3.3 Other checks in v26.11.9

- **System DNS leakage**: with `block_leaks`, WFP blocks UDP/TCP 53, 853 and the DNS Client service outside the TUN, except Xray and local-link mDNS/LLMNR (`wfp_leak.go:15`; `tun_windows_wfp.go:329, 629-641`) (Read). Adapter DNS servers fall inside `TUN_ROUTES`, so `dnsOutsideTUN` should not warn (Inferred). UDP 53 goes to `dns-out`; A/AAAA are answered by internal DoH through `proxy` (`config.rs:360-361`). TCP 53 goes to `proxy`. When chained, `block_leaks` is false by design (`vpn.rs:516`).
- **IPv4/IPv6 routing**: four /2 per family; defaults and on-link LAN routes stay (Read). IPv6 has no gateway address; upstream says Windows gives the TUN a link-local IPv6 address at once (`tun_windows_wfp.go:356-358`). With both families routed, "misconfigtun" blocks nothing in normal operation (`tun_windows_wfp.go:214-226`); it acts only when IPv6 is disabled by bit 0x10.
- **Multicast**: sent to `direct`, so Xray re-sends LLMNR/mDNS/SSDP from the physical adapter, one freedom socket per flow (reporter saw about 4,900 UDP sockets in xray.exe).
- **UDP**: full-cone per source port, 300 s idle, 1024-packet queue per flow (`udp_fullcone.go:168`).
- **Physical-interface fallback**: WFP filters are in a dynamic session that Windows deletes when xray.exe dies (`tun_windows_wfp.go:366-367`) (Read). TUN routes vanish with the adapter. So between supervisor restarts (`vpn.rs:550`) traffic uses the physical default route with no leak block (Inferred, not tested). A TunRay design point, not an upstream bug.
- **WFP overall**: stops the OS sending DNS outside the TUN; cannot stop anything Xray itself sends (Read).

## 4. Test procedures (not run)

Test PC only, as administrator, TunRay installed, working server profile.

### 4.1 #7533 flow-reuse leak

Settling evidence: UDP to a public address leaving the physical NIC from xray.exe for a query that should have used `dns-out`/`proxy`. Either the reply content (your real public IP) or a capture is enough.

1. With VPN mode off, note your real public IP (for example `curl.exe -4 https://ifconfig.co`).
2. Connect VPN mode (not chained). Confirm `Get-NetRoute -InterfaceAlias TunRay` lists the /2 routes.
3. Capture:
   ```powershell
   pktmon filter remove
   pktmon filter add Leak -i 1.1.1.1 -t UDP -p 53
   pktmon start --capture --comp nics --file-name C:\leak.etl
   ```
4. Run (from #7533, changed to read the answer count, because `dns-out` answers a TXT CH query with an empty reply):
   ```powershell
   $q = [byte[]](0x12,0x34,1,0,0,1,0,0,0,0,0,0) + [byte[]](6) + [Text.Encoding]::ASCII.GetBytes('whoami') +
        [byte[]](10) + [Text.Encoding]::ASCII.GetBytes('cloudflare') + [byte[]](0,0,0x10,0,3)
   function Send-Query([int]$Port) {
     $c = New-Object Net.Sockets.UdpClient($Port); $c.Client.ReceiveTimeout = 2000
     try { [void]$c.Send($q, $q.Length, '1.1.1.1', 53); $ep = New-Object Net.IPEndPoint([Net.IPAddress]::Any, 0)
           $r = $c.Receive([ref]$ep); "answers=$($r[6]*256+$r[7]) " + ([Text.Encoding]::ASCII.GetString($r, 12, $r.Length-12) -replace '[^\x20-\x7e]','.') }
     catch { 'no reply' } finally { $c.Close() }
   }
   Send-Query 40001                                        # A: control
   $c = New-Object Net.Sockets.UdpClient(40010); [void]$c.Send([byte[]](0x78),1,'10.255.255.1',9); $c.Close()
   Send-Query 40010                                        # B: primed by a LAN flow
   $c = New-Object Net.Sockets.UdpClient(40020); [void]$c.Send([byte[]](0x78),1,'224.0.0.252',5355); $c.Close()
   Send-Query 40020                                        # C: primed by a multicast flow
   1..20 | % { Resolve-DnsName ("t-" + [guid]::NewGuid().ToString('N').Substring(0,8)) -LlmnrOnly -ErrorAction SilentlyContinue }
   1..50 | % { Send-Query 0 } | Group-Object | select Count, Name   # D: OS-chosen ports
   ```
5. `pktmon stop; pktmon etl2txt C:\leak.etl -o C:\leak.txt`; look for 1.1.1.1:53 on the Wi-Fi/Ethernet component.
6. `(Get-NetUDPEndpoint -OwningProcess (Get-Process xray).Id).Count` before and after the LLMNR loop.

Expected if not affected: A-D all `answers=0`; no 1.1.1.1:53 on the physical NIC; socket count about flat.
Failing (affected): B or C, and some D lines, show `answers=1` with the real public IP; `C:\leak.txt` shows UDP to 1.1.1.1:53 on the physical NIC. A must stay `answers=0`.
Optional: repeat B and C with a STUN request to show non-DNS UDP leaking.

### 4.2 Mitigation check for #7533

Proposed, not tested. Both use only features present in v26.11.9 (`infra/conf/freedom.go:47-55`; per-packet check `freedom.go:655`; first matching rule wins, `freedom.go:182-191`):

- Minimal (reporter's workaround): on `direct` and `lan`, `{"action":"block","ip":["224.0.0.0/4","255.255.255.255/32","ff00::/8"],"delay":0}`. Removes the main trigger; LAN-unicast and user-`direct` flows stay exposed.
- Stronger: route `LAN_RANGES` to a dedicated freedom outbound (as `lan` already is when chained, `config.rs:352-358`) with rules: block multicast/broadcast with `delay` 0, allow unicast LAN ranges, block everything else with `delay` 0. A reused LAN flow then drops packets to public addresses instead of sending them; the next owner's UDP is dropped until the flow idles out (inferred).

Neither covers flows opened by the user's own `direct` rules; only an upstream change to flow keying would.

Pass: rerun 4.1; B, C, D all `answers=0`, no 1.1.1.1:53 on the physical NIC, LAN printing/casting still works, xray.exe UDP socket count flat after the LLMNR loop. For a later engine update: `main` renamed `finalRules` to `firewall` (`7daa8e4b`) but still parses `finalRules` (`infra/conf/freedom.go:30-31` on `main`, Read).

### 4.3 #7387 environment check (optional)

1. Record:
   ```powershell
   Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters' -Name DisabledComponents -ErrorAction SilentlyContinue
   (Get-Acl 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters').Sddl
   (Get-Acl 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters').Sddl
   ```
2. Cases: (a) healthy, no `DisabledComponents`; (b) `DisabledComponents = 0xFF`, reboot; (c) throwaway VM only: back up the ACL, then apply a read-only DACL to `Tcpip6\Parameters`.
3. Start VPN mode; read the Xray lines in svc.log.
4. `Get-NetIPInterface -InterfaceAlias TunRay`, `Get-DnsClientServerAddress -InterfaceAlias TunRay`, `Get-NetRoute -InterfaceAlias TunRay -AddressFamily IPv6`.

Expected: (a) starts, IPv6 /2 routes present. (b) starts; log shows `[tun] ignored, as DisabledComponents turns IPv6 off` and `blocked outside the TUN: ... misconfigtun`; no IPv6 routes. (c) fails with `unable to set routes` or `unable to set DNS` plus `Access is denied`, no adapter left, no traffic change. Restore the ACL afterwards.

## 5. Recommendations

- #7387: no engine change. Optional TunRay change: when Xray's start error has `unable to set` and `Access is denied`, tell the user to compare the permissions of `Tcpip6\Parameters` with `Tcpip\Parameters`, or to set `DisabledComponents` to `0xFF` and reboot if they want IPv6 off.
- #7533: no engine update is available and none would help. Run 4.1 to confirm. If it fails, adopt a 4.2 mitigation once it passes 4.2, and watch #7533 and PR #7528 for an upstream change to flow keying.
