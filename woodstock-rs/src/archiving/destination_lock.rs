//! Exclusive access to what an archive run writes: one host in one destination.

use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use eyre::{eyre, Result, WrapErr};
use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::utils::lock_redis::{ArchiveLockOperation, LockOperation, PoolLockRedis, LOCK_TTL};
use crate::utils::path::mangle_path;

/// Runs `write` while holding the exclusive lock on (`destination`, `hostname`), whatever
/// the profile, the format or the process (`job_worker`, `ws_console`) doing the writing.
/// Different hosts can be written to the same destination at the same time.
///
/// `write` receives a child of `cancel_token`, also cancelled if the lock is lost while
/// writing: from then on another run may legitimately own the destination.
///
/// Lock ordering: take this lock *before* the shared [`HostLockOperation::Archive`] lock,
/// never while holding it. A single order rules out deadlocks, and waiting here must not
/// keep the host's backups waiting too.
///
/// [`HostLockOperation::Archive`]: crate::utils::lock_redis::HostLockOperation::Archive
///
/// # Errors
/// Returns an error if the lock is not obtained within [`LOCK_TTL`] seconds, if it is lost
/// while writing, if the run was cancelled meanwhile, or if `write` fails.
pub async fn with_destination_lock<T, F, Fut>(
    redis_url: &str,
    destination: &Path,
    hostname: &str,
    cancel_token: &CancellationToken,
    write: F,
) -> Result<T>
where
    F: FnOnce(CancellationToken) -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let resource = format!(
        "archive-destination:{}:{hostname}",
        mangle_path(resolve_destination(destination).await)
    );
    let lock = PoolLockRedis::new(
        redis_url,
        &resource,
        LockOperation::Archive(ArchiveLockOperation::WriteDestination),
    )
    .await
    .wrap_err_with(|| format!("Failed to open the destination lock of host '{hostname}'"))?
    .try_lock_exclusive_wait(Duration::from_secs(LOCK_TTL))
    .await?
    .ok_or_else(|| {
        eyre!(
            "another archive of host '{hostname}' to {} is still running (waited {LOCK_TTL}s)",
            destination.display()
        )
    })?;

    // Cancelled during the wait: leave the previous archive of this host as it is.
    if cancel_token.is_cancelled() {
        return Err(eyre!("cancelled before host '{hostname}' was archived"));
    }

    let write_token = cancel_token.child_token();
    let lock_lost = lock.cancellation_token().clone();
    let writing = write(write_token.clone());
    tokio::pin!(writing);

    let result = tokio::select! {
        biased;
        result = &mut writing => result,
        () = lock_lost.cancelled() => {
            write_token.cancel();
            // Let the writer stop and clean up by itself: it runs blocking threads that
            // dropping the future would leave writing in the background.
            let _ = writing.await;
            Err(eyre!(
                "lost the lock on {} while archiving host '{hostname}'",
                destination.display()
            ))
        }
    };

    if let Err(e) = lock.unlock().await {
        warn!("Failed to release the archive destination lock {resource}: {e}");
    }

    result
}

/// The physical path behind `destination`, so that two spellings of one directory (trailing
/// slash, `.`, `..`, symlink) share a lock. The part that does not exist yet is kept as
/// written: the first run of a profile creates its destination.
async fn resolve_destination(destination: &Path) -> PathBuf {
    let absolute = std::path::absolute(destination).unwrap_or_else(|_| destination.to_path_buf());
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            component => {
                resolved.push(component);
                if let Ok(physical) = tokio::fs::canonicalize(&resolved).await {
                    resolved = physical;
                }
            }
        }
    }
    resolved
}

/// These tests need a Valkey/Redis server (`REDIS_HOST`).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RedisConfiguration;
    use redis::AsyncCommands;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tokio::sync::{oneshot, Barrier};
    use uuid::Uuid;

    fn redis_url() -> String {
        let redis = RedisConfiguration::default();
        format!("redis://{}:{}", redis.host, redis.port)
    }

    /// Unique per test, so that runs never see each other's locks.
    fn host() -> String {
        format!("host-{}", Uuid::new_v4())
    }

    /// Writes to `first`, then checks that a writer to `second` only starts afterwards.
    async fn assert_exclusive(first: PathBuf, second: PathBuf) {
        let hostname = host();
        let writing = Arc::new(AtomicBool::new(false));
        let (started_tx, started_rx) = oneshot::channel();

        let first_run = tokio::spawn({
            let (hostname, writing, first) = (hostname.clone(), writing.clone(), first.clone());
            async move {
                let token = CancellationToken::new();
                with_destination_lock(&redis_url(), &first, &hostname, &token, |_| async {
                    writing.store(true, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    writing.store(false, Ordering::SeqCst);
                    Ok(())
                })
                .await
            }
        });
        started_rx.await.unwrap();

        let token = CancellationToken::new();
        let overlapped =
            with_destination_lock(&redis_url(), &second, &hostname, &token, |_| async {
                Ok(writing.load(Ordering::SeqCst))
            })
            .await
            .unwrap();
        assert!(!overlapped, "{first:?} and {second:?} written together");
        first_run.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn one_host_is_never_written_twice_at_once_however_the_destination_is_spelled() {
        let tmp = tempfile::tempdir().unwrap();
        let existing = tmp.path().join("disk");
        let missing = existing.join("not/created/yet");
        std::fs::create_dir(&existing).unwrap();

        let trailing_slash = PathBuf::from(format!("{}/", existing.display()));
        let dots = tmp.path().join("./other/../disk/.");
        let missing_dots = existing.join("not/./created//gone/../yet/");
        tokio::join!(
            assert_exclusive(existing.clone(), trailing_slash),
            assert_exclusive(existing.clone(), dots),
            assert_exclusive(missing, missing_dots),
        );

        #[cfg(unix)]
        {
            let link = tmp.path().join("link");
            std::os::unix::fs::symlink(&existing, &link).unwrap();
            assert_exclusive(existing.join("new"), link.join("new")).await;
        }
    }

    #[tokio::test]
    async fn two_hosts_are_written_to_one_destination_in_parallel() {
        let destination = Path::new("/archive/shared");
        let both_writing = Barrier::new(2);
        let (url, token) = (redis_url(), CancellationToken::new());
        let (host_a, host_b) = (host(), host());
        let write = |_| async {
            both_writing.wait().await;
            Ok(())
        };

        let (a, b) = tokio::time::timeout(Duration::from_secs(4), async {
            tokio::join!(
                with_destination_lock(&url, destination, &host_a, &token, write),
                with_destination_lock(&url, destination, &host_b, &token, write),
            )
        })
        .await
        .expect("both hosts must be written at the same time");
        a.unwrap();
        b.unwrap();
    }

    #[tokio::test]
    async fn a_destination_still_busy_after_the_wait_is_an_explicit_failure() {
        let hostname = host();
        let destination = Path::new("/archive/busy");
        let (url, token) = (redis_url(), CancellationToken::new());

        let error = with_destination_lock(&url, destination, &hostname, &token, |_| async {
            let second: Result<()> =
                with_destination_lock(&url, destination, &hostname, &token, |_| async {
                    panic!("must not write")
                })
                .await;
            Ok(second.unwrap_err().to_string())
        })
        .await
        .unwrap();
        assert!(error.contains(&hostname), "{error}");
        assert!(error.contains("/archive/busy"), "{error}");
        assert!(error.contains("still running"), "{error}");
    }

    #[tokio::test]
    async fn the_writer_is_stopped_when_the_lock_is_lost() {
        let hostname = host();
        let (url, token) = (redis_url(), CancellationToken::new());

        let result: Result<()> = with_destination_lock(
            &url,
            Path::new("/archive/lost"),
            &hostname,
            &token,
            |write_token| async {
                let write_token = write_token;
                let client = redis::Client::open(redis_url()).unwrap();
                let mut conn = client.get_multiplexed_async_connection().await.unwrap();
                let keys: Vec<String> = conn
                    .keys(format!("lock:*{hostname}:exclusive"))
                    .await
                    .unwrap();
                assert_eq!(keys.len(), 1);
                let _: () = conn.del(&keys).await.unwrap();

                tokio::time::timeout(Duration::from_secs(25), write_token.cancelled())
                    .await
                    .expect("the writer must be told to stop");
                Ok(())
            },
        )
        .await;

        assert!(result.unwrap_err().to_string().contains("lost the lock"));
        assert!(!token.is_cancelled(), "the run itself goes on");
    }
}
