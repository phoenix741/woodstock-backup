//! At most one queued or running archive run per profile.
//!
//! # Why a claim
//!
//! `last_run` is written when a run ends, so a profile stays due while its run is queued and
//! while it executes. Without a trace of that run, the scheduler enqueues the profile again
//! at every wakeup. The claim is that trace: a Redis key holding the id of the job that owns
//! the profile, from before the job is pushed until it is over.
//!
//! # Why not `PoolLockRedis`
//!
//! `PoolLockRedis` protects work done by one process: it belongs to the instance that took
//! it, and expires 30s after that instance stops refreshing it. Here the protection has to
//! follow a job from one process to another:
//!
//! 1. The scheduler, or the API server for a manual run, enqueues the job. The job then
//!    waits, possibly for hours, and nobody works on it. A lock would have to be kept alive
//!    by the process that enqueued it, and would be lost if that process restarted.
//! 2. A `job_worker` picks the job up. It cannot take over a lock owned by an instance of
//!    another process: it would be refused by the very lock that protects its job.
//! 3. The worker dies. A lock would expire after 30s, but Apalis only hands the job to
//!    another worker after [`ORPHAN_TIMEOUT_LONG`]. In between, the profile would look free
//!    and be enqueued a second time.
//!
//! What gets written to the disk is work done by one process, and is protected by a
//! `PoolLockRedis`: see `woodstock::archiving::with_destination_lock`.
//!
//! # Rules
//!
//! - The claim lasts [`QUEUED_TTL`] in the queue, then [`RUNNING_TTL`] after the last refresh
//!   by the worker. A job lost for good therefore blocks its profile for a limited time.
//! - The job id is the owner: any execution of the same job (retry, redelivery) takes the
//!   claim over, and no other job can release it.
//! - A job must own the claim to run. If the claim expired while the job was waiting and the
//!   profile was enqueued again, the older job gives way instead of running as well.

use std::time::Duration;

use redis::{Client, RedisResult, Script};
use tokio::task::AbortHandle;
use tracing::warn;
use woodstock::utils::redis_connection::multiplexed;

use crate::jobs::{redis_retry::retry_transient, storage::ORPHAN_TIMEOUT_LONG};

/// How long a claim outlives its last sign of life while the job waits in the queue. As
/// nothing refreshes it there, this has to exceed any reasonable wait behind other runs.
const QUEUED_TTL: Duration = Duration::from_secs(24 * 3600);

/// How long a claim survives a worker that died: beyond the delay after which Apalis hands
/// the job to another worker, which then finds its claim still there.
const RUNNING_TTL: Duration = Duration::from_secs(2 * ORPHAN_TIMEOUT_LONG.as_secs());

const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

/// KEYS: [1]=claim; ARGV: [1]=job id, [2]=ttl in ms
const ACQUIRE_SCRIPT: &str = r#"
    local owner = redis.call("get", KEYS[1])
    if owner and owner ~= ARGV[1] then
        return 0
    end
    redis.call("set", KEYS[1], ARGV[1], "PX", ARGV[2])
    return 1
"#;

/// Never recreates the key: a refresh still in flight must not undo a release.
/// KEYS: [1]=claim; ARGV: [1]=job id, [2]=ttl in ms
const REFRESH_SCRIPT: &str = r#"
    if redis.call("get", KEYS[1]) == ARGV[1] then
        return redis.call("pexpire", KEYS[1], ARGV[2])
    end
    return 0
"#;

/// KEYS: [1]=claim; ARGV: [1]=job id
const RELEASE_SCRIPT: &str = r#"
    if redis.call("get", KEYS[1]) == ARGV[1] then
        return redis.call("del", KEYS[1])
    end
    return 0
"#;

fn claim_key(profile_name: &str) -> String {
    format!("woodstock:archive:claim:{profile_name}")
}

/// Runs one of the scripts above, all safe to repeat for the same job: a reply lost on the
/// way is not mistaken for a refusal.
async fn run_script(
    client: &Client,
    script: &str,
    profile_name: &str,
    job_id: &str,
    ttl: Duration,
) -> RedisResult<bool> {
    let script = Script::new(script);
    retry_transient(&format!("archive claim of '{profile_name}'"), || async {
        let mut conn = multiplexed(client).await?;
        script
            .key(claim_key(profile_name))
            .arg(job_id)
            .arg(ttl.as_millis() as u64)
            .invoke_async(&mut conn)
            .await
    })
    .await
}

/// Claims `profile_name` for a job about to be enqueued. `false` means that another run of
/// this profile is already queued or running.
///
/// # Errors
/// Returns an error if Redis cannot be reached.
pub async fn claim_for_queued_job(
    client: &Client,
    profile_name: &str,
    job_id: &str,
) -> RedisResult<bool> {
    run_script(client, ACQUIRE_SCRIPT, profile_name, job_id, QUEUED_TTL).await
}

/// Gives the profile back, unless another job owns it.
///
/// # Errors
/// Returns an error if Redis cannot be reached: the claim is then left to expire.
pub async fn release_claim(client: &Client, profile_name: &str, job_id: &str) -> RedisResult<()> {
    run_script(client, RELEASE_SCRIPT, profile_name, job_id, Duration::ZERO)
        .await
        .map(|_released| ())
}

/// Time left before the current claim on `profile_name` expires if nothing refreshes it, or
/// `None` if no run of this profile is queued or running.
///
/// # Errors
/// Returns an error if Redis cannot be reached.
pub async fn claim_expires_in(
    client: &Client,
    profile_name: &str,
) -> RedisResult<Option<Duration>> {
    let mut conn = multiplexed(client).await?;
    let ttl_ms: i64 = redis::cmd("PTTL")
        .arg(claim_key(profile_name))
        .query_async(&mut conn)
        .await?;
    Ok(u64::try_from(ttl_ms).ok().map(Duration::from_millis))
}

/// The claim held by a job while it executes, refreshed in the background.
///
/// Dropping it stops the refresh but keeps the claim for the next execution of the job
/// (retry, or redelivery after a crash). [`Self::release`] ends it.
#[derive(Debug)]
pub struct RunningClaim {
    client: Client,
    profile_name: String,
    job_id: String,
    refresh: AbortHandle,
}

impl RunningClaim {
    /// Takes over the claim made when `job_id` was enqueued, or makes it again if it
    /// expired. `None` means that another job owns the profile: this one must not run.
    ///
    /// # Errors
    /// Returns an error if Redis cannot be reached.
    pub async fn take(
        client: &Client,
        profile_name: &str,
        job_id: &str,
    ) -> RedisResult<Option<Self>> {
        if !run_script(client, ACQUIRE_SCRIPT, profile_name, job_id, RUNNING_TTL).await? {
            return Ok(None);
        }

        let refresh = tokio::spawn({
            let (client, profile_name, job_id) =
                (client.clone(), profile_name.to_string(), job_id.to_string());
            async move {
                loop {
                    tokio::time::sleep(REFRESH_INTERVAL).await;
                    match run_script(&client, REFRESH_SCRIPT, &profile_name, &job_id, RUNNING_TTL)
                        .await
                    {
                        Ok(true) => {}
                        Ok(false) => {
                            warn!("Archive run {job_id} no longer owns profile '{profile_name}'");
                            break;
                        }
                        Err(e) => warn!("Failed to refresh the claim on '{profile_name}': {e}"),
                    }
                }
            }
        });

        Ok(Some(Self {
            client: client.clone(),
            profile_name: profile_name.to_string(),
            job_id: job_id.to_string(),
            refresh: refresh.abort_handle(),
        }))
    }

    /// Ends the claim: the profile can be enqueued again.
    pub async fn release(self) {
        if let Err(e) = release_claim(&self.client, &self.profile_name, &self.job_id).await {
            warn!(
                "Failed to release the claim on archive profile '{}', left to expire: {e}",
                self.profile_name
            );
        }
    }
}

impl Drop for RunningClaim {
    fn drop(&mut self) {
        self.refresh.abort();

        // A panic ends the job without a retry, and without reaching `release`.
        if std::thread::panicking() {
            let (client, profile_name, job_id) = (
                self.client.clone(),
                self.profile_name.clone(),
                self.job_id.clone(),
            );
            tokio::spawn(async move {
                let _ = release_claim(&client, &profile_name, &job_id).await;
            });
        }
    }
}
