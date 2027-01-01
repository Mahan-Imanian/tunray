#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Run as root in a Linux VM or WSL: up.sh [delay in ms] [page]. It changes that guest's traffic control only.
set -e
dev=$(ip route show default | sed 's/.* dev \([^ ]*\).*/\1/')
[ -f /tmp/decoy-lab.pem ] || openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj /CN=blocked.test -addext subjectAltName=DNS:blocked.test \
    -days 30 -keyout /tmp/decoy-lab.pem -out /tmp/decoy-lab.crt 2>/dev/null
grep -q CERT /tmp/decoy-lab.pem || cat /tmp/decoy-lab.crt >>/tmp/decoy-lab.pem
tc qdisc del dev "$dev" root 2>/dev/null || true
tc qdisc del dev "$dev" ingress 2>/dev/null || true
trap 'tc qdisc del dev "$dev" root; tc qdisc del dev "$dev" ingress' EXIT
trap 'exit 0' INT TERM
tc qdisc add dev "$dev" root netem delay "${1:-100}ms" limit 10000
tc qdisc add dev "$dev" ingress
# drop <port> <value> <mask> [more]: packets to the port whose TTL matches end here, as at a router before the server.
drop() {
    port=$1 value=$2 mask=$3
    shift 3
    tc filter add dev "$dev" parent ffff: protocol ip u32 match ip protocol 6 0xff match ip dport "$port" 0xffff match u8 "$value" "$mask" at 8 "$@" action drop
}
# Under 16.
drop 4443 0 0xf0
drop 4444 0 0xf0
# Connection requests under 16, and anything else under 12.
drop 4445 0 0xf0 match u8 2 2 at 33
drop 4445 0 0xf8
drop 4445 8 0xfc
echo "certificate $(openssl x509 -in /tmp/decoy-lab.crt -outform der | sha256sum | cut -d' ' -f1)"
python3 "$(dirname "$0")/server.py" $2 &
wait
