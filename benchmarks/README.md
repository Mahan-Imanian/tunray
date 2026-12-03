# Reproducing the client benchmark

These scripts let you repeat the measurements in
[docs/benchmark.md](../docs/benchmark.md) on your own PC, for TunRay, v2rayN,
Throne or any other client, without trusting the published numbers.

The servers run on your own PC. That takes the internet out of the result, so
the numbers show what each client adds, not how fast any real server or
network is.

## What you need

- Windows 10 or 11.
- Python 3.10 or newer (only the standard library).
- An Xray-core binary for the local server. TunRay's own copy works
  (`C:\Program Files\TunRay\cores\<version>\xray.exe`), or download one from
  [Xray-core releases](https://github.com/XTLS/Xray-core/releases).
- The clients you want to compare, each with its default settings.

## 1. Start the local servers

```powershell
python make_servers.py --out out
python page.py
```

In a second window:

```powershell
& "C:\path\to\xray.exe" run -c out\server.json
```

`make_servers.py` writes `out\server.json` (20 Shadowsocks servers on
127.0.0.1, ports 20001 to 20020, with a fresh random password) and
`out\links.txt` (those 20 plus 5 links to 198.51.100.0/24, which nothing
answers). The server sends every request to `page.py`, which answers 204
whatever address the client asked for.

## 2. Import the same links everywhere

Import `out\links.txt` into every client, in the same order. In each client,
set the test address to:

```
http://bench.test:18080/generate_204
```

It has to be plain HTTP: the local page doesn't speak HTTPS, so an `https://`
test address makes every server fail.

## 3. Measure

Run each measurement several times (the published results used 3 to 6 runs)
and write every run into a copy of `results-template.csv`, including runs that
failed (leave `ms` empty and say why in `note`).

**Testing all servers.** Time from starting the test until the client says it
has finished. For TunRay's engine on the command line:

```powershell
$v = "C:\path\to\vpnctl.exe"
& $v --store out\store.json import out\links.txt
Measure-Command { & $v --store out\store.json test --url http://bench.test:18080/generate_204 } | Select-Object TotalMilliseconds
```

`vpnctl` is built from `core/crates/vpnctl` (`cargo build --release -p vpnctl`).
It uses the same tester as the app, but its time includes starting the
process, so it reads a little higher than the app's own figure. Say which one
you measured. For GUI clients, time from the test shortcut to the client's
"finished" signal (a log line, or the last result appearing). A screen
recording at 60 fps gives you about 17 ms resolution.

Do it once with only the 20 working servers, and once with all 25. With
unreachable servers, every client waits for its own timeout, so that row
mostly compares timeouts.

**Connect and switch.** Point `probe.py` at the client's local HTTP proxy:

```powershell
python probe.py --proxy 127.0.0.1:10809 --seconds 20 --csv switch-run1.csv
```

Press Enter when you click connect or switch, or give `--run` a command to
start at the mark, which takes your reaction time out. The probe sends a fresh
request every 10 ms and reports:

- `connect`: from the mark to the first request that got through.
- `gap`: the longest run of failed requests after that, which is the switch
  interruption.

Every request is saved in the CSV, so anyone can recompute the numbers.

If the proxy needs a user name and password, give them as
`--proxy user:password@127.0.0.1:10809`. TunRay's `vpnctl` makes a fresh pair
on every connect and prints the address, so let the probe read it:

```powershell
python probe.py --proxy-from-run --seconds 5 --csv connect-run1.csv --run "`"$v`" --store out\store.json connect bench-01 --url http://bench.test:18080/generate_204"
```

`vpnctl` prints the address only after it has checked the server, so this
`connect` time includes that check and starting the process.

## 4. Summarise

```powershell
python summarize.py my-results.csv
```

It prints min, median, max and the number of runs for each client and
measurement, and lists failed runs separately.

## Record your setup

Results only mean something next to the setup that produced them. With your
results, please give:

- CPU, RAM and Windows version (`winver`).
- Every client's exact version, and its core and core version.
- Any setting you changed from the default (there shouldn't be any besides the
  test address and local ports).
- Whether another VPN or a firewall product was running.
- Anything you left out and why.

## Sharing results

Open an issue with your results CSV, your setup and the summary table. Results
that disagree with ours are welcome; they'll be published as you sent them,
next to ours and clearly marked as yours.

## Limits

- One machine and local Shadowsocks servers: real servers add their own
  network delay for every client, and other protocols may behave differently.
- Time from a GUI shortcut to a log line includes the client's logging and
  your timing method. Use the same method for every client.
- Throne uses sing-box instead of Xray-core, so its numbers include its core.
