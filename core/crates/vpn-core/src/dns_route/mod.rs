// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Updates over DNS, for when nothing but name lookups gets out. A zone holds the difference between two installers in
//! numbered TXT records. A signed list names what they have to add up to, so neither the resolver nor the network has to
//! be trusted.

pub mod fetch;
pub mod list;
pub mod rebuild;
pub mod server;
pub mod wire;
