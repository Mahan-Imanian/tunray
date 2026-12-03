"""Sends a fresh request through a client's local HTTP proxy every few milliseconds.

It reports two numbers:

- connect: time from the start mark to the first request that gets through.
- gap: the longest run of failed requests after the first success, which is
  how long the connection was down while you switched servers.

The start mark is when --run launches its command, or when you press Enter.
Pressing Enter by hand adds your own reaction time, so prefer --run when the
client has a command line. Every request is written to a CSV file.

If the command prints its proxy address (TunRay's vpnctl prints one with a
fresh user name and password), --proxy-from-run picks it up from the output.
"""

import argparse
import base64
import csv
import re
import shlex
import socket
import subprocess
import sys
import threading
import time


PROXY_RE = re.compile(r"(?:http://)?(?:([^:@/\s]+):([^@/\s]+)@)?([\w.\-]+):(\d+)/?")


def parse_proxy(text):
    m = PROXY_RE.fullmatch(text.strip())
    if not m:
        raise SystemExit(f"Can't read the proxy address {text!r}; use host:port or user:password@host:port")
    user, password, host, port = m.groups()
    auth = base64.b64encode(f"{user}:{password}".encode()).decode() if user else None
    return host, int(port), auth


def one_request(proxy, url, timeout):
    if proxy is None:
        return False
    proxy_host, proxy_port, auth = proxy
    host = url.split("/")[2]
    extra = f"Proxy-Authorization: Basic {auth}\r\n" if auth else ""
    req = f"GET {url} HTTP/1.1\r\nHost: {host}\r\n{extra}Connection: close\r\n\r\n".encode()
    try:
        with socket.create_connection((proxy_host, proxy_port), timeout=timeout) as s:
            s.settimeout(timeout)
            s.sendall(req)
            head = s.recv(64)
        return head.startswith(b"HTTP/1.") and head[9:12] in (b"204", b"200")
    except OSError:
        return False


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--proxy", default="127.0.0.1:10809", help="the client's local HTTP proxy, host:port or user:password@host:port")
    ap.add_argument("--proxy-from-run", action="store_true", help="take the proxy from the first http:// address the --run command prints")
    ap.add_argument("--url", default="http://example.com:18080/generate_204")
    ap.add_argument("--every-ms", type=float, default=10)
    ap.add_argument("--timeout", type=float, default=1.0, help="seconds per request")
    ap.add_argument("--seconds", type=float, default=20, help="how long to probe after the start mark")
    ap.add_argument("--run", help="command to launch at the start mark, e.g. a client's connect command")
    ap.add_argument("--csv", default="probe.csv")
    args = ap.parse_args()

    if args.proxy_from_run and not args.run:
        raise SystemExit("--proxy-from-run needs --run")
    current = {"proxy": None if args.proxy_from_run else parse_proxy(args.proxy)}

    child = None
    if args.run:
        print(f"Starting: {args.run}")
        t0 = time.perf_counter()
        cmd = args.run if sys.platform == "win32" else shlex.split(args.run)
        child = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")

        def read_output():
            for line in child.stdout:
                print(f"  | {line.rstrip()}")
                if args.proxy_from_run and current["proxy"] is None:
                    m = re.search(r"http://\S+", line)
                    if m:
                        current["proxy"] = parse_proxy(m.group(0))

        threading.Thread(target=read_output, daemon=True).start()
    else:
        input("Press Enter at the moment you connect or switch in the client... ")
        t0 = time.perf_counter()

    rows = []

    def worker(at):
        ok = one_request(current["proxy"], args.url, args.timeout)
        rows.append((at, ok, (time.perf_counter() - t0) * 1000 - at))

    threads = []
    next_at = t0
    while (now := time.perf_counter()) - t0 < args.seconds:
        if now >= next_at:
            at = (now - t0) * 1000
            t = threading.Thread(target=worker, args=(at,), daemon=True)
            t.start()
            threads.append(t)
            next_at += args.every_ms / 1000
        else:
            time.sleep(min(0.001, next_at - now))
    for t in threads:
        t.join(args.timeout + 1)
    if child and child.poll() is None:
        child.terminate()

    rows.sort()
    with open(args.csv, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["sent_ms", "ok", "took_ms"])
        for at, ok, took in rows:
            w.writerow([f"{at:.1f}", int(ok), f"{took:.1f}"])

    first_ok = next((r for r in rows if r[1]), None)
    if not first_ok:
        print(f"No request got through in {args.seconds} s. Is the proxy address right?")
        sys.exit(1)
    connect_ms = first_ok[0] + first_ok[2]

    gap, run_start = 0.0, None
    for at, ok, _ in rows:
        if at < first_ok[0]:
            continue
        if not ok and run_start is None:
            run_start = at
        elif ok and run_start is not None:
            gap = max(gap, at - run_start)
            run_start = None
    if run_start is not None:
        print("Warning: requests were still failing when probing stopped; the gap is open-ended.")

    print(f"requests: {len(rows)}, failed: {sum(1 for r in rows if not r[1])}")
    print(f"connect: {connect_ms:.0f} ms (start mark to first request through)")
    print(f"gap: {gap:.0f} ms (longest run of failures after the first success)")
    print(f"raw: {args.csv}")


if __name__ == "__main__":
    main()
