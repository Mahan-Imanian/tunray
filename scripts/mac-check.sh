#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Starts an engine on a Mac and checks that it answers and finds the VPN mode service. For CI.
set -euo pipefail
engine=$1
socket="$HOME/Library/Application Support/app.tunray.desktop/run/engine.sock"
"$engine" &
for _ in $(seq 50); do [ -S "$socket" ] && break; sleep 0.2; done
ask() { # request, then seconds to listen
  (printf '%s\n' "$1"; sleep "${2:-3}") | nc -U "$socket" | grep -m1 '"id":1'
}
ask '{"id":1,"req":{"type":"hello","version":1}}' | tee /dev/stderr | grep -q '"ok":true'
ask '{"id":1,"req":{"type":"set_vpn_mode","enabled":true}}' 6 | tee /dev/stderr | grep -q '"ok":true'
ask '{"id":1,"req":{"type":"get_state"}}' | tee /dev/stderr | grep -q '"vpn_service":"ready"'
ask '{"id":1,"req":{"type":"shutdown"}}' 1 || true
wait
