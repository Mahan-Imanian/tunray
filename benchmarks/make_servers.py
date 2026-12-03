"""Writes the local Xray server config and the 25 share links every client imports.

20 Shadowsocks (aes-128-gcm) servers listen on 127.0.0.1. Their traffic is
redirected to the 204 page, whatever address the client asked for. Five more
links point at 198.51.100.0/24 (TEST-NET-2), which nothing answers, so every
client has to wait out its timeout for them.
"""

import argparse
import base64
import json
import secrets
from pathlib import Path


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, default=Path("out"), help="folder for server.json and links.txt")
    ap.add_argument("--servers", type=int, default=20)
    ap.add_argument("--unreachable", type=int, default=5)
    ap.add_argument("--first-port", type=int, default=20001)
    ap.add_argument("--page-port", type=int, default=18080)
    args = ap.parse_args()

    method = "aes-128-gcm"
    password = secrets.token_urlsafe(12)
    inbounds, links = [], []
    for i in range(args.servers):
        port = args.first_port + i
        inbounds.append({
            "tag": f"ss{i + 1}",
            "listen": "127.0.0.1",
            "port": port,
            "protocol": "shadowsocks",
            "settings": {"method": method, "password": password, "network": "tcp,udp"},
        })
        userinfo = base64.urlsafe_b64encode(f"{method}:{password}".encode()).decode().rstrip("=")
        links.append(f"ss://{userinfo}@127.0.0.1:{port}#bench-{i + 1:02d}")
    for i in range(args.unreachable):
        userinfo = base64.urlsafe_b64encode(f"{method}:{password}".encode()).decode().rstrip("=")
        links.append(f"ss://{userinfo}@198.51.100.{i + 1}:8388#unreachable-{i + 1}")

    config = {
        "log": {"loglevel": "warning"},
        "inbounds": inbounds,
        "outbounds": [{
            "tag": "page",
            "protocol": "freedom",
            # Recent Xray blocks loopback targets by default; the page lives there.
            "settings": {"redirect": f"127.0.0.1:{args.page_port}", "finalRules": [{"action": "allow", "ip": ["127.0.0.1/32"]}]},
        }],
    }

    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "server.json").write_text(json.dumps(config, indent=2), encoding="utf-8")
    (args.out / "links.txt").write_text("\n".join(links) + "\n", encoding="utf-8")
    print(f"Wrote {args.out / 'server.json'} ({args.servers} servers) and {args.out / 'links.txt'} ({len(links)} links)")


if __name__ == "__main__":
    main()
