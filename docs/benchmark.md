# Benchmark: TunRay and v2rayN

Measured on 1 December 2026 on one Windows 11 PC, comparing TunRay 0.2.3 with
v2rayN 7.25.6, both with Xray-core 26.11.9.

## Results

Each number is the range over three runs.

| What | TunRay 0.2.3 | v2rayN 7.25.6 | TunRay 0.2.2 |
|---|---|---|---|
| Test 20 working servers | 151–159 ms | 1,702–2,394 ms | 4,043–4,060 ms |
| Test 20 working and 5 unreachable servers | 6,132–6,151 ms | 6,589–7,195 ms | 14,869–14,946 ms |
| Gap with no connection while switching servers | 16–23 ms | 681–708 ms | 46–55 ms |
| Connect, from the command to the first request that gets through | 7–31 ms | not measured | 269–351 ms |

v2rayN's connect time isn't listed because it has no simple "disconnect": it
starts its core with the app, so only its switch could be timed the same way.

## How it was measured

- **Servers.** A local Xray server on the same PC served 20 Shadowsocks
  (aes-128-gcm) servers on 127.0.0.1. Five more pointed at unreachable
  addresses in 198.51.100.0/24. Keeping the servers local takes the internet
  out of the result, so the numbers show what each client adds.
- **Test page.** Both clients' server tests used
  `http://bench.test:18080/generate_204`, and the connect and switch probe used
  `http://example.com:18080/generate_204`. The local server mapped both names
  to a page on the same PC, so every request went through Xray and the server,
  never straight to the page.
- **Same servers, same order.** Both clients imported the same 25 share links.
  Each used its own default settings: TunRay tests 16 servers at a time with a
  6 s timeout, v2rayN 10 at a time with a 10 s timeout.
- **Testing.** TunRay: from the test request until the engine reported the test
  finished. v2rayN: from pressing Ctrl R on all selected servers until its
  speed-test core exited, then its saved results were read to confirm every
  server had a result.
- **Connect and switch.** A probe sent a fresh request through the client's
  local SOCKS port every 10 ms. Connect time is from the moment the command
  fired to the first request that got through. The switch gap is the longest
  run of failed requests while moving between two servers.
- **Another VPN was on** (Hotspot Shield) for all runs. TunRay tests around
  another VPN through the real network adapter, with that VPN as a fallback.

## What changed between 0.2.2 and 0.2.3

- Waiting for Xray's port took about 500 ms because a connection to a closed
  local port on Windows is retried before it fails. Each check is now capped at
  25 ms.
- Starting a process from the background engine costs Windows about 250 ms, so
  the engine keeps two Xray processes started and waiting for a config.
- Servers on this PC or the local network are no longer bound to the real
  adapter when another VPN is on; that stalled each connection for about 3 s.
- The fallback test through another VPN runs at the same time as the direct
  test instead of after it, so an unreachable server costs one timeout, not two.

## Limits

One PC, one network setup and one protocol. Results on other hardware, with
other protocols or with remote servers will differ, and real servers add their
own network delay to every number for both clients.
