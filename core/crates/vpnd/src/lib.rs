// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The engine. `tunrayd` serves it over a named pipe on Windows, and `vpn-android` calls it inside the Android app.

mod backup;
mod client;
pub mod daemon;
mod diagnose;
mod diagnostics;
mod requests;
mod resilience;
mod scout;
mod store;
mod subs;
mod vpnsvc;

pub use client::Client;
pub use daemon::Daemon;
pub use requests::handle;
