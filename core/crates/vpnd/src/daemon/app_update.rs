// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! New versions of the Android app. Android installs them itself; the engine finds and downloads them, since it can also
//! go through the connection where GitHub is blocked. Windows, Linux and Mac have Tauri's updater.

use std::time::{Duration, Instant};

use vpn_core::release::{self, Damaged, Release};

use super::*;

const UNREACHABLE: &str = "Couldn't reach GitHub. Check your connection and try again.";
const UNFINISHED: &str = "The download didn't finish. Check your connection and try again.";
const DAMAGED: &str = "The download was damaged, so it was thrown away. Try again.";

impl Daemon {
    async fn way_through(&self) -> Option<String> {
        let inner = self.inner.lock().await;
        if inner.phase == ConnPhase::On { inner.session.as_ref().map(|s| s.http_url()) } else { None }
    }

    fn updates_here() -> Result<()> {
        if !cfg!(target_os = "android") {
            bail!("Only the Android app gets its updates this way");
        }
        Ok(())
    }

    /// Directly first, then through the connection.
    pub(crate) async fn check_release(&self, releases: &str, current: &str) -> Result<Option<Release>> {
        Self::updates_here()?;
        let found = match release::check(releases, current, None).await {
            Ok(found) => Ok(found),
            Err(e) => match self.way_through().await {
                Some(proxy) => release::check(releases, current, Some(&proxy)).await,
                None => Err(e),
            },
        };
        match found {
            Ok(None) => {
                release::clear(&self.data.join("update")).await;
                Ok(None)
            }
            Ok(Some(r)) => Ok(Some(Release { here: release::is_here(&self.data.join("update"), &r.version), ..r })),
            Err(e) => {
                tracing::info!("couldn't look for a new version: {e:#}");
                bail!(UNREACHABLE)
            }
        }
    }

    pub(crate) async fn download_release(&self, releases: &str, version: &str, sha256: &str) -> Result<PathBuf> {
        Self::updates_here()?;
        let dir = self.data.join("update");
        let mut told: Option<Instant> = None;
        let mut on = |done: u64, total: Option<u64>| {
            if total == Some(done) || told.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
                told = Some(Instant::now());
                let _ = self.events.send(Event::ReleaseProgress { done, total });
            }
        };
        let free = !vpn_core::netenv::metered();
        let mut got = release::download(releases, version, sha256, &dir, None, &mut on).await;
        // The Wi-Fi it began on may be gone, and mobile data is only used when the user asked for it.
        if got.is_err() && free && vpn_core::netenv::metered() {
            bail!(UNFINISHED);
        }
        if got.is_err()
            && let Some(proxy) = self.way_through().await
        {
            got = release::download(releases, version, sha256, &dir, Some(&proxy), &mut on).await;
        }
        got.map_err(|e| {
            tracing::info!("couldn't download version {version}: {e:#}");
            anyhow::anyhow!(if e.is::<Damaged>() { DAMAGED } else { UNFINISHED })
        })
    }
}
