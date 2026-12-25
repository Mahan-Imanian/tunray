#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
set -e

# An update ("upgrade" from dpkg, 1 from rpm) keeps the connection. The service leaves by itself once it's unused.
case "$1" in
  upgrade | 1) exit 0 ;;
esac
if [ -d /run/systemd/system ]; then
  systemctl disable --now tunray-svc.socket tunray-svc.service || true
fi
