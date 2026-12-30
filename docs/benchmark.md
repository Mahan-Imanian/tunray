# Benchmark: TunRay, v2rayN and Throne

Measured on 2 December 2026 on one Windows 11 PC. TunRay 0.2.6 against
v2rayN 8.0.2 (the newest release, marked pre-release on GitHub), v2rayN 7.25.6
(the newest stable one) and Throne 1.4.6 (NekoRay's continuation, since NekoRay
itself stopped at 4.0.1 in 2024). TunRay and both v2rayN versions ran Xray-core
26.11.9. Throne runs its own sing-box based core.

## Results

Each number is the range over the runs listed in brackets.

| What | TunRay 0.2.6 | v2rayN 8.0.2 | v2rayN 7.25.6 | Throne 1.4.6 |
|---|---|---|---|---|
| Test 20 working servers | 81–120 ms (6) | 1,399–2,266 ms (6) | 1,403–2,163 ms (6) | 268–288 ms (5) |
| Test 20 working and 5 unreachable servers | 6,209–6,239 ms (3) | 6,481–7,181 ms (3) | 6,447–7,217 ms (3) | 5,283–5,317 ms (3) |
| Gap with no connection while switching servers | 12–18 ms (6) | 740–778 ms (3) | 729–760 ms (3) | 216–249 ms (3) |
| Connect, from the command to the first request that gets through | 17–69 ms (3) | not measured | not measured | 254–273 ms (3) |

What that means in practice:

- Testing working servers, TunRay is 12 to 28 times faster than v2rayN and 2 to
  3.6 times faster than Throne.
- Switching, TunRay's gap is 40 to 65 times shorter than v2rayN's and 12 to 21
  times shorter than Throne's.
- With unreachable servers in the list, every client waits for its timeout:
  6 s for TunRay, 5 s for Throne. v2rayN is set to 10 s but finished in 6.4
  to 7.2 s. Throne is fastest in that row because it gives up a second sooner.
  TunRay keeps 6 s so that slow but working servers, like one 740 ms away, aren't
  marked as failed.

v2rayN's connect time isn't listed because it has no simple "disconnect": it
starts its core with the app, so only its switch could be timed the same way.

## How it was measured

- **Servers.** A local Xray server on the same PC served 20 Shadowsocks
  (aes-128-gcm) servers on 127.0.0.1. Five more pointed at unreachable
  addresses in 198.51.100.0/24. Keeping the servers local takes the internet
  out of the result, so the numbers show what each client adds.
- **Test page.** Every client's server test used
  `http://bench.test:18080/generate_204`, and the connect and switch probe used
  `http://example.com:18080/generate_204`. The local server mapped both names
  to a page on the same PC, so every request went through the client's core and
  the server, never straight to the page.
- **Same servers, same order.** Every client imported the same 25 share links
  and kept its own default settings. TunRay 0.2.6 tested 16 servers at a time with a
  6 s timeout, v2rayN 10 at a time with 10 s, and Throne 10 at a time with 5 s.
- **Testing.**
  - TunRay: from the test request until the engine reported the test finished.
  - v2rayN: from pressing Ctrl R on the selected servers until its speed-test
    core exited. Its saved results were then read to confirm every server had
    one.
  - Throne: from pressing its URL test shortcut until the "URL test finished"
    line in its log.
- **Connect and switch.** A probe sent a fresh request through the client's
  local proxy port every 10 ms. Connect time runs from the moment the command
  fired to the first request that got through. The switch gap is the longest
  run of failed requests while moving between two servers.
- **Another VPN was on** (Hotspot Shield) for all runs. TunRay tests around
  another VPN through the real network adapter, with that VPN as a fallback.
- Throne's default local port, 2080, sits in a range Windows reserves on this
  PC, so Throne couldn't start a server until its port was moved to 12080.

## What changed in 0.2.5

Testing 20 servers took 171–198 ms in TunRay 0.2.4 on the same setup. Four
changes brought it to 81–120 ms:

- TunRay waited for Xray's port in steps of about 35 ms, because on Windows a
  connection to a local port that isn't open yet hangs instead of failing. It
  now starts a new try every 2 ms, so it notices Xray is ready almost at once.
- With another VPN on, the fallback test through that VPN ran for every server
  at the same time as the direct test, doubling the work. It now starts after
  150 ms, only for servers that haven't answered directly yet.
- A probe waited 10 ms between its two requests. It no longer does.
- The test no longer waits for its Xray process to finish closing before it
  reports the results.

## After 0.2.6

Measured on 4 December 2026 on the same PC and setup, with the next version's
build and 0.2.6 run one after the other. Local proxy authentication was off in
both, so the probe could use the SOCKS port directly. Both were faster than
on 2 December, so compare them with each other, not with the table above.

| What | Next version | TunRay 0.2.6 |
|---|---|---|
| Test 20 working servers | 61–79 ms (6) | 57–77 ms (6) |
| Test 20 working and 5 unreachable servers | 6,183–6,202 ms (3) | 6,185–6,197 ms (3) |
| Gap with no connection while switching servers | 0–34 ms (16) | 13–29 ms (7) |
| Connect, from the command to the first request that gets through | 16–31 ms (4) | 29–30 ms (3) |
| Gap with no connection while a rule changes | 0 ms (3) | 29 ms (1) |

Testing, switching and connecting stay the same within run-to-run noise. A
rule change no longer reconnects: the new rules go to the running Xray in
29–30 ms and connections keep flowing. Switching servers while a test of all
25 ran left a 15 ms gap (1 run).

## Limits

One PC, one network setup and one protocol. Results on other hardware, with
other protocols or with remote servers will differ, and real servers add their
own network delay to every number, for every client.

To repeat these measurements on your own PC, see
[benchmarks/README.md](../benchmarks/README.md).
