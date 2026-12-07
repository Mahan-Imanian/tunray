# Elevated Windows tests

None of these were run. The audit PC has no admin rights, VPN mode there would carry the PC's own connection, and
the Windows 10 test PC was offline for the whole of round 2. Every case below is **unverified** until someone runs it
and keeps the output.

## How to run

On a test PC with admin rights, a working server and nothing that must stay connected:

1. Build: `cargo build --release -p vpn-svc -p vpnctl` in `core`, then put `tunray-svc.exe`, `vpnctl.exe` and the
   `cores` folder in one folder.
2. Import a server: `vpnctl import <link>` and note its number from `vpnctl list`.
3. Stop the installed TunRay service if there is one (`sc stop tunray-svc`), so the console copy owns the pipe.
4. From an elevated PowerShell: `powershell -ExecutionPolicy Bypass -File elevated-tests.ps1 -Bin <folder> -Server <n>`.
5. Keep `elevated-results\results.txt` and `svc.log` from the same folder.

The script registers a SYSTEM task that turns VPN mode off after 20 minutes, in case it's stopped halfway. It removes
the task when it ends.

## Scripted cases (`elevated-tests.ps1`)

| ID | What | Pass when |
|---|---|---|
| EV-001 | Cold start, first after the service came up | Start succeeds, the TunRay adapter is up, 1.1.1.1 routes through it, a request and a lookup work |
| EV-002 | Xray killed while on | Traffic works again within 5 s (the supervisor restarts Xray) |
| EV-003 | Stop | Routes, DNS servers and the proxy setting match what they were before the start |
| EV-004 | 5 warm starts with the full check, then 5 quick ones | All pass. The median start time is recorded |
| EV-005 | Start again while on | The new session passes the same checks |
| EV-006 | Service killed while on, then started again | The next start succeeds |
| EV-007 | After EV-006 and a stop | Routes and DNS are back as before |
| EV-019 | Xray killed 4 times, 3 s apart, while on | VPN mode ends: `vpnctl --any-owner svc status` shows "stopped 4 times" and the TunRay adapter is gone. It must never show as running with no Xray (R7) |
| EV-025 | Kill switch: `svc start <n> --kill-switch --allow-lan --hold` | The tunnel check passes and `netsh wfp show filters` lists "TunRay kill switch" filters. The note records whether the default gateway answers a ping |
| EV-026 | Kill switch on, Xray killed 4 times | `svc status` shows `"blocking": true`, a web request fails and `Resolve-DnsName -DnsOnly` fails |
| EV-027 | While EV-026 blocks: `svc lookup example.com`, then a new `svc start <n> --kill-switch` | The lookup finds addresses (over HTTPS from the service) and the start passes the tunnel check |
| EV-028 | `svc stop` | No "TunRay kill switch" filters are left and a web request works |
| EV-029 | Kill switch on and blocking, then the holding `vpnctl` is killed | The filters are still there 5 s later and gone 40 s later, and a web request works |
| EV-030 | Kill switch on and blocking, then `tunray-svc.exe` is killed | The filters are gone at once and a web request works |

The script's own tunnel check also reports an IPv6 route that leaves through another adapter.

## Manual cases

Run each with VPN mode on, then read `svc.log` for the readiness lines ("the VPN adapter was ready after ... ms and its
routes after ... ms more") and for "after VPN mode ended" warnings.

| ID | Steps | Expected |
|---|---|---|
| EV-010 | Pull the network cable or turn Wi-Fi off for 30 s, then back on | VPN mode recovers or turns itself off with a reason. It must not show as on with no traffic |
| EV-011 | Sleep the PC for 2 minutes and wake it | Same as EV-010 |
| EV-012 | Connect another VPN first, then start VPN mode | VPN mode refuses with the other VPN named, or chains through it if asked. With routes more specific than TunRay's /2s, the start fails with "past the VPN adapter" |
| EV-013 | Hold the Wintun device busy: start VPN mode in a second TunRay copy | The second start fails with "already up in another process" |
| EV-014 | OpenVPN server, full start, stop, start again | Both starts pass. After stop, `Get-NetAdapter` shows no TunRay or TunRay OpenVPN adapter up |
| EV-015 | OpenVPN server behind Xray (fronted) | Start passes. The OpenVPN server's /32 route goes through the physical adapter |
| EV-016 | IPv6 on the physical adapter, VPN mode on, then `Test-NetConnection -ComputerName ipv6.google.com -Port 443` | Fails or goes through TunRay. A success through the physical adapter is a leak |
| EV-017 | The UDP check from `upstream-xray.md` test 4.1 (Xray #7533) | No DNS answers from the physical adapter in the pktmon capture |
| EV-018 | The reported case: a Shadowsocks server on port 2083, VPN mode, ten starts | No "did not open port" errors. If one happens, the error now carries Xray's or Wintun's own text |
| EV-020 | OpenVPN server on its own (no Xray adapter), full start. Then again with another VPN connected that adds routes more specific than `0.0.0.0/1` and `128.0.0.0/1` | The first start passes and `Find-NetRoute -RemoteIPAddress 1.1.1.1` shows the OpenVPN adapter. The second fails with "OpenVPN connected, but Windows doesn't send traffic into its tunnel" and leaves no OpenVPN adapter up |
| EV-021 | In the app, VPN mode on. Then `sc stop tunray-svc`, and in a second run kill `tunray-svc.exe` and let Windows restart it | The sidebar shows "Checking VPN mode…" at most briefly. After the stop, VPN mode shows Off with a notice within 30 s. It must never show as on while the service runs nothing (R2) |
| EV-022 | Whole PC on, then a forced shutdown (`shutdown /s /f /t 0`) without disconnecting. Sign in as the same user | The proxy setting is back as before the connect, without starting TunRay. `HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce` has no `TunRayRestoreProxy` value. With TunRay set to start at sign-in, the result is the same |
| EV-023 | VPN mode on, 10 minutes of normal browsing and a video call. Watch CPU of `xray.exe` and `tunray-svc.exe`, and DNS queries in a pktmon capture | No DNS loop: no rising stream of lookups to the same name, CPU stays low when idle, lookups keep working |
| EV-024 | VPN mode with a Hyper-V or VirtualBox VM running (NAT and bridged), and separately on a PPPoE dial-up connection | VPN mode starts, the host's traffic goes through TunRay, the VM's network still works, and stop restores the PPPoE routes. A failure must name the adapter or route, not the server |

## What the code now checks on its own

Before VPN mode counts as on, the service now waits for, in order:

1. Xray's port, with Xray's own process listening on it (an unknown owner never counts).
2. The adapter named TunRay, up, with an address in the subnet this start picked.
3. Windows routing 1.1.1.1 and 8.8.8.8 into that adapter. An IPv6 route through another interface is logged.
4. A lookup of the test address's name through the system resolver.
5. A real request through the adapter, alongside a request through Xray's SOCKS port to the server.

A quick start goes live after step 3 and runs 4 and 5 just after. After VPN mode ends, the service logs any adapter
still up and any test route still pointing into TunRay's adapters.
