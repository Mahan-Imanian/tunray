# Startup reliability suite

Executable cases live in `core/crates/vpn-core/tests/startup.rs`. Run them with:

```powershell
./docs/audit/run-suite.ps1 -Out docs/audit/after/suite.txt
```

The script builds `core/crates/vpn-core/examples/fake_xray.rs` first. That small program reads a config on stdin
like Xray does and then acts out a slow, stuck or failing start, so cases that need an admin-only Wintun adapter or
a real remote server can still run anywhere. A case that uses the fake core is a simulation, not a reproduction on
the reporting user's PC.

Cases marked "real Xray" use the pinned core from `core/cores/` and skip themselves when it isn't there.

| ID | Case | Core | Expected result |
|---|---|---|---|
| VPN-001 | Xray retries its TUN interface setup 10 times, 1 s apart (as Xray 26.11.9 does while Windows readies the adapter), then opens its port | fake | Start succeeds |
| VPN-002 | Xray prints a bind error and exits with code 23 | fake | Start fails, and the error contains Xray's own line |
| VPN-003 | Xray prints a TUN error and stays up without listening | fake | Start fails in under 12 s, and the error contains Xray's last error line |
| VPN-004 | Xray keeps printing TUN retries for 60 s without listening | fake | Start fails in under 30 s |
| VPN-005 | Another app holds the chosen port on 127.0.0.1 before Xray binds it | real Xray | Start fails with "Xray stopped while starting" instead of treating the other app as Xray |
| VPN-006 | A plain socks core on a free port | real Xray | Start succeeds in under 3 s |
| VPN-007 | Xray prints an access-log line (a visited site) and exits | fake | The error never contains the visited site |
| VPN-008 | Xray is killed after a good start | real Xray | The supervisor starts a new Xray with a new PID, and the port answers again within 5 s |
| VPN-009 | Wintun prints a failure on stderr (no Xray log level) and Xray stays up without listening | fake | Start fails, and the error contains Wintun's line |
| VPN-010 | Xray crashes after a good start, and every restart exits before it listens (max 2 restarts) | fake | No Started event, attempts 1, 2 and 3 are reported, and the supervisor gives up with the restart's error |
| VPN-011 | Xray crashes after a good start, and the restart waits 1.5 s before it listens | fake | Started arrives only when the port already answers, and the core counts as running |

VPN-009 was added after the baseline report, once the start-order experiment (evidence XR-008) showed that Wintun
writes to stderr. It was run on the baseline code as well (`baseline/suite-final.txt`).

VPN-010 and VPN-011 cover audit risk R7: a restart used to be reported as Started whether or not its port opened.
