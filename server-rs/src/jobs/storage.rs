use apalis::{
    layers::{retry::RetryPolicy, WorkerBuilderExt},
    prelude::*,
};
use apalis_redis::{Config as RedisConfig, RedisStorage};
use eyre::Result;
use serde::{de::DeserializeOwned, Serialize};
use std::time::Duration;
use woodstock::utils::redis_connection::connection_manager;

use crate::jobs::types::{
    ArchiveJobData, BackupQueueJob, MaintenanceJobData, QueueName, RestoreJobData, ScheduleQueueJob,
};

/// Heartbeat interval for all queues.
///
/// Apalis refreshes the consumer's timestamp in Redis every `KEEP_ALIVE` seconds.
/// A consumer whose timestamp is older than `ORPHAN_TIMEOUT_*` is considered dead and
/// its in-flight jobs are re-enqueued. Keeping this interval short ensures that even
/// under heavy Tokio load (e.g. during a large backup or fsck), the consumer stays
/// registered.
const KEEP_ALIVE: Duration = Duration::from_secs(10);

/// Orphan timeout for quick queues (schedule).
///
/// Schedule jobs only dispatch work; they complete quickly and can safely be
/// re-enqueued after a short delay if the worker crashes.
const ORPHAN_TIMEOUT_QUICK: Duration = Duration::from_secs(300);

/// Orphan timeout for long-running jobs (backup, restore).
///
/// Set to 1 hour. Backup/restore jobs stream large datasets over gRPC and can
/// run for many hours; 1h gives enough slack that a healthy job is never
/// re-enqueued, while still recovering quickly after a real worker crash.
pub(crate) const ORPHAN_TIMEOUT_LONG: Duration = Duration::from_secs(3_600); // 1 hour

/// Orphan timeout for maintenance jobs (fsck, cleanup_refcnt).
///
/// Set to 12 hours, much longer than `ORPHAN_TIMEOUT_LONG`.
/// Rationale: maintenance jobs (especially fsck) can be re-run safely (idempotent),
/// but we do NOT want Apalis to re-enqueue a fsck job just because the host went to
/// sleep for an hour and the `KEEP_ALIVE` heartbeat stopped.  A sleep of less than
/// 12 h will therefore not produce a duplicate fsck run.
///
/// If the worker truly crashes, Apalis will still recover the job within 12 h,
/// which is acceptable for a background maintenance task.  Meanwhile the
/// `CancellationToken` in `PoolLockRedis` will abort any concurrent run that
/// detects the Redis lock was lost, preventing double execution in the rare case
/// where a re-enqueue does occur.
const ORPHAN_TIMEOUT_MAINTENANCE: Duration = Duration::from_secs(43_200); // 12 hours

/// In-process retries of a failing job.
const RETRIES: usize = 3;

/// Total executions of a failing job before it is moved to the dead set.
/// Apalis would otherwise redeliver it up to 25 times.
pub(crate) const MAX_ATTEMPTS: usize = RETRIES + 1;

/// Opens the queue `queue`.
///
/// Jobs of a worker silent for longer than `orphaned_after` are handed to
/// another worker of the same queue.
///
/// # Errors
/// Fails if the Redis server cannot be reached.
pub async fn queue_storage<T>(
    redis_url: &str,
    queue: &str,
    orphaned_after: Duration,
) -> Result<RedisStorage<T>> {
    let missed_heartbeats = orphaned_after.as_secs() / KEEP_ALIVE.as_secs();
    let config = RedisConfig::default()
        .queue(queue)
        .heartbeat_interval(KEEP_ALIVE)
        .missed_heartbeats(usize::try_from(missed_heartbeats)?.max(2));
    let conn = connection_manager(redis::Client::open(redis_url)?).await?;
    Ok(RedisStorage::new(conn).with_config(config))
}

/// Pushes a job and returns its id, which also identifies it in the progress
/// snapshots.
///
/// # Errors
/// Fails if the job cannot be written to Redis.
pub async fn enqueue<T>(storage: &mut RedisStorage<T>, job: T) -> Result<String>
where
    T: Serialize + DeserializeOwned + Send + Sync + Unpin + 'static,
{
    let id = new_job_id();
    enqueue_with_id(storage, &id, job).await?;
    Ok(id)
}

/// The id of a job about to be pushed with [`enqueue_with_id`].
pub fn new_job_id() -> String {
    ulid::Ulid::generate().to_string()
}

/// Same as [`enqueue`], for a caller that needs the id before the job can start.
///
/// # Errors
/// Fails if the job cannot be written to Redis.
pub async fn enqueue_with_id<T>(storage: &mut RedisStorage<T>, id: &str, job: T) -> Result<()>
where
    T: Serialize + DeserializeOwned + Send + Sync + Unpin + 'static,
{
    let task = TaskBuilder::new(job)
        .task_id(TaskId::from_string(id.to_string()))
        .max_attempts(MAX_ATTEMPTS)
        .build();
    storage.push_task(task).await?;
    Ok(())
}

#[derive(Clone)]
pub struct ApalisRedisStorage {
    pub schedule_storage: RedisStorage<ScheduleQueueJob>,
    pub backup_storage: RedisStorage<BackupQueueJob>,
    pub interactive_storage: RedisStorage<RestoreJobData>,
    pub maintenance_storage: RedisStorage<MaintenanceJobData>,
    pub archive_storage: RedisStorage<ArchiveJobData>,
}

impl ApalisRedisStorage {
    /// Opens the five job queues.
    ///
    /// # Errors
    /// Fails if the Redis server cannot be reached.
    pub async fn new(redis_url: &str) -> Result<Self> {
        let schedule = QueueName::Schedule.as_str();
        let backup = QueueName::Backup.as_str();
        let interactive = QueueName::Interactive.as_str();
        let maintenance = QueueName::Maintenance.as_str();
        let archive = QueueName::Archive.as_str();

        Ok(Self {
            // Schedule jobs are quick dispatchers — short orphan timeout is fine.
            schedule_storage: queue_storage(redis_url, schedule, ORPHAN_TIMEOUT_QUICK).await?,
            // Backup and restore jobs stream large datasets over gRPC; the long
            // timeout keeps Apalis from re-enqueuing a job still transferring data.
            backup_storage: queue_storage(redis_url, backup, ORPHAN_TIMEOUT_LONG).await?,
            interactive_storage: queue_storage(redis_url, interactive, ORPHAN_TIMEOUT_LONG).await?,
            maintenance_storage: queue_storage(redis_url, maintenance, ORPHAN_TIMEOUT_MAINTENANCE)
                .await?,
            // Archive jobs stream whole hosts to external media — comparable
            // cost and duration to backup and restore.
            archive_storage: queue_storage(redis_url, archive, ORPHAN_TIMEOUT_LONG).await?,
        })
    }
}

/// Middleware shared by every worker: retries, panic isolation and concurrency.
pub type WorkerLayers = tower::layer::util::Stack<
    apalis::layers::catch_panic::CatchPanicLayer<
        fn(&Box<dyn std::any::Any + Send>) -> AbortError,
        AbortError,
    >,
    tower::layer::util::Stack<
        tower::retry::RetryLayer<RetryPolicy>,
        tower::layer::util::Stack<
            tower::limit::ConcurrencyLimitLayer,
            tower::layer::util::Identity,
        >,
    >,
>;

/// How often an idle worker looks for a new job. Apalis 1.x otherwise only
/// looks on each heartbeat, i.e. every `KEEP_ALIVE`.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// A queue polled every `POLL_INTERVAL`.
pub type PolledStorage<T> =
    apalis::prelude::PollWith<RedisStorage<T>, apalis::prelude::IntervalStrategy>;

/// Starts building a worker consuming `storage`, `concurrency` jobs at a time.
///
/// The worker name gets a random suffix: Apalis refuses a name that is already
/// registered, and several `job_worker` processes may consume the same queue.
pub fn worker_builder<T>(
    name: &str,
    storage: RedisStorage<T>,
    concurrency: usize,
) -> WorkerBuilder<T, PolledStorage<T>, WorkerLayers>
where
    T: Serialize + DeserializeOwned + Send + Sync + Unpin + 'static,
{
    WorkerBuilder::new(format!("{name}-{}", ulid::Ulid::generate()))
        .backend(storage.poll_with_interval(POLL_INTERVAL))
        // Outermost, so that the retries of a job stay within its slot
        .concurrency(concurrency)
        .retry(RetryPolicy::retries(RETRIES))
        .catch_panic()
}
