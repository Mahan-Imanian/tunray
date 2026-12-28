#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
set -e

# The kill switch lets TunRay's own programs out by this group. Nobody is a member of it.
getent group tunray > /dev/null || groupadd --system tunray
chgrp tunray /usr/libexec/tunray/tunrayd
chmod 2755 /usr/libexec/tunray/tunrayd

if [ -d /run/systemd/system ]; then
  systemctl daemon-reload
  systemctl enable --now tunray-svc.socket
fi
