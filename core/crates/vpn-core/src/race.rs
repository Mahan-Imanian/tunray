// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! A second way of getting something, for when the first fails or keeps people waiting.

use std::time::Duration;

/// What `first` gives, or what `backup` gives once `first` fails or takes longer than `wait`. When both fail, the
/// first one's error is kept.
pub async fn with_backup<T, E>(wait: Duration, first: impl Future<Output = Result<T, E>>, backup: impl Future<Output = Result<T, E>>) -> Result<T, E> {
    use futures::future::{Either, select};
    let (mut first, backup) = (std::pin::pin!(first), std::pin::pin!(backup));
    match tokio::time::timeout(wait, &mut first).await {
        Ok(Ok(t)) => Ok(t),
        Ok(Err(why)) => backup.await.map_err(|_| why),
        Err(_) => match select(first, backup).await {
            Either::Left((Ok(t), _)) | Either::Right((Ok(t), _)) => Ok(t),
            Either::Left((Err(why), backup)) => backup.await.map_err(|_| why),
            Either::Right((Err(_), first)) => first.await,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    #[tokio::test]
    async fn the_backup_runs_only_when_the_first_fails_or_hangs() {
        let says = |r: Result<u8, &'static str>| async move { r };
        assert_eq!(with_backup(SOON, says(Ok(1)), async { panic!("not asked") }).await, Ok(1));
        assert_eq!(with_backup(SOON, says(Err("a")), says(Ok(2))).await, Ok(2));
        assert_eq!(with_backup(SOON, says(Err("a")), says(Err("b"))).await, Err("a"));
        assert_eq!(with_backup(SOON, std::future::pending(), says(Ok::<_, &str>(2))).await, Ok(2));
    }

    #[tokio::test]
    async fn a_slow_first_one_still_counts_when_the_backup_fails() {
        let slow = async {
            tokio::time::sleep(SOON * 3).await;
            Ok::<_, &str>(1)
        };
        assert_eq!(with_backup(SOON, slow, async { Err("b") }).await, Ok(1));
    }
}
