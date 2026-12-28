#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
set -e

case "$1" in
  upgrade | 1) exit 0 ;;
esac
# rpm leaves the package's empty folders.
rm -rf /var/lib/tunray /usr/libexec/tunray /usr/share/doc/tunray
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload
fi
