// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The service runs on Windows, Linux and macOS. Elsewhere the engine is told it isn't there, as in the portable build.

pub mod client {
    use crate::proto::{Request, ServerMessage};

    pub struct Client(());

    impl Client {
        pub async fn connect(_wait: bool) -> anyhow::Result<Self> {
            anyhow::bail!("VPN mode's service is part of TunRay for Windows")
        }

        pub async fn send(&mut self, _req: Request) -> anyhow::Result<u64> {
            anyhow::bail!("no service")
        }

        pub async fn next(&mut self) -> anyhow::Result<ServerMessage> {
            anyhow::bail!("no service")
        }
    }
}

pub mod scm {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SvcState {
        NotInstalled,
        Stopped { exit_code: u32 },
        Starting,
        Running,
        Unknown(String),
    }

    impl std::fmt::Display for SvcState {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("not used on this system")
        }
    }

    pub fn query() -> SvcState {
        SvcState::NotInstalled
    }

    pub fn start() -> anyhow::Result<()> {
        anyhow::bail!("no service")
    }
}

pub mod secure {
    pub fn in_program_files(_path: &std::path::Path) -> bool {
        false
    }
}
