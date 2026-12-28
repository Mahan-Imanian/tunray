#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Run as root on Linux: beside.sh [delay in ms]. Runs up.sh in a network namespace of its own, at 10.99.0.2, so the test
# can run on the same system without touching its network.
set -e
trap 'ip netns del decoy-lab' EXIT
trap 'exit 0' INT TERM
ip netns add decoy-lab
ip link add decoy0 type veth peer name decoy1 netns decoy-lab
ip addr add 10.99.0.1/30 dev decoy0
ip link set decoy0 up
ip -n decoy-lab addr add 10.99.0.2/30 dev decoy1
ip -n decoy-lab link set decoy1 up
ip -n decoy-lab route add default via 10.99.0.1
ip netns exec decoy-lab sh "$(dirname "$0")/up.sh" "$@"
