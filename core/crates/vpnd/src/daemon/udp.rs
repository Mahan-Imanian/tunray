// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Stand-in until the shared file is merged.

use vpn_core::model::{Profile, Protocol};

use super::Inner;

pub(super) fn needs_udp(p: &Profile) -> bool {
    !matches!(p.protocol, Protocol::OpenVpn { .. }) && !vpn_core::tester::dials_tcp(p)
}

impl Inner {
    pub(super) fn udp_gone(&self) -> bool {
        false
    }
}
