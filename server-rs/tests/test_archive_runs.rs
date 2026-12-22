//! Scheduling and execution of archive runs, against a real Valkey/Redis (`REDIS_HOST`).

use std::{path::PathBuf, sync::Arc, time::Duration};

use apalis::prelude::*;
use chrono::{DateTime, Local};
use redis::AsyncCommands;
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;
use woodstock::{
    archiving::{with_destination_lock, ArchiveHostExecutionState, ArchiveRunStatus, ArchiveState},
    config::{
        ArchivingConfig, Backup, BackupStatus, Configuration, Hosts, ShareRecord,
        ShareSnapshotMethod,
    },
    event::Information,
    events::read_events,
    proto::save_file,
    utils::compression::CompressionFormat,
    ArchiveErrorType, Event, EventArchiveInformation, EventStatus, EventStep, FileManifest,
    FileManifestStat, FileManifestType,
};
use woodstock_server_rs::jobs::{
    archive_schedule::{check_and_enqueue_due_archives, next_archive_wakeup},
    decision::SchedulingConfig,
    producers::Producers,
    progress::{request_cancel, JobKind, ProgressReader},
    state::ApiWorkerState,
    storage::{queue_storage, worker_builder},
    types::{ArchiveJobData, ArchiveRunJobData},
    workers::JobExecutors,
};

const SCHEDULING: SchedulingConfig = SchedulingConfig {
    wakeup_floor_secs: 30,
    retry_backoff_after_success_secs: 300,
    retry_backoff_on_refusal_secs: 900,
};

/// The id of a job and its data.
type QueuedJob = (String, ArchiveRunJobData);

/// A server with its own data directory, and one archive profile of its own.
struct Server {
    root: tempfile::TempDir,
    config: Arc<Configuration>,
    state: Arc<ApiWorkerState>,
    redis: redis::Client,
    /// Feeds an archive queue of its own, which no worker consumes by itself.
    producers: Arc<Mutex<Producers>>,
    /// Unique: every test shares the same Redis.
    profile: String,
}

impl Server {
    async fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(root.path().to_path_buf()));
        let state = Arc::new(ApiWorkerState::new(config.clone()).await.unwrap());
        let redis = state.redis_client.clone();
        let queues = &state.apalis_redis_storage;
        let producers = Producers::new(
            // Without the Redis cache, shared between the tests.
            Arc::new(Hosts::new(config.clone(), state.scheduler.clone())),
            state.backups.clone(),
            queues.schedule_storage.clone(),
            queues.backup_storage.clone(),
            queues.interactive_storage.clone(),
            queues.maintenance_storage.clone(),
            queue_storage(
                &config.redis_url(),
                &format!("test:archive:{}", ulid::Ulid::generate()),
                Duration::from_secs(60),
            )
            .await
            .unwrap(),
            state.progress_publisher.clone(),
            redis.clone(),
        );
        let server = Self {
            root,
            config,
            state,
            redis,
            producers: Arc::new(Mutex::new(producers)),
            profile: format!("profile-{}", ulid::Ulid::generate()),
        };
        tokio::fs::create_dir_all(&server.config.path.config_path)
            .await
            .unwrap();
        server.write_archiving_yml(&server.profile_yml()).await;
        server
    }

    fn profile_yml(&self) -> String {
        format!(
            "- name: {}\n  hostSelection: {{ mode: all }}\n  scheduleCron: \"0 0 3 * * * *\"\n  \
             destination: {}\n  format: {{ type: tar }}\n",
            self.profile,
            self.destination().display()
        )
    }

    async fn write_archiving_yml(&self, content: &str) {
        tokio::fs::write(&self.config.path.config_path_archiving, content)
            .await
            .unwrap();
    }

    /// Declares a host having one completed backup, and returns its unique name.
    async fn add_host(&self) -> String {
        self.add_host_with(Vec::new()).await
    }

    /// Same as [`Self::add_host`], with a backup made of `entries`.
    async fn add_host_with(&self, entries: Vec<FileManifest>) -> String {
        let hostname = format!("host-{}", ulid::Ulid::generate());
        let backup = completed_backup();
        let backups = &self.state.backups;
        backups
            .add_or_replace_backup(&hostname, &backup)
            .await
            .unwrap();
        if !entries.is_empty() {
            let directory = backups.get_backup_destination_directory(&hostname, backup.id);
            tokio::fs::create_dir_all(directory).await.unwrap();
            let share = ShareRecord {
                path: "/share".into(),
                snapshot_method: ShareSnapshotMethod::None,
                snapshot_failure_reason: None,
            };
            backups
                .add_backup_share_record(&hostname, backup.id, share)
                .await
                .unwrap();
            let manifest = backups.get_manifest(&hostname, backup.id, "/share");
            save_file(
                &manifest.manifest_path,
                futures::stream::iter(entries),
                false,
                CompressionFormat::Zstd,
            )
            .await
            .unwrap();
        }

        let hosts_yml = &self.config.path.config_path_hosts;
        let mut hosts = tokio::fs::read_to_string(hosts_yml)
            .await
            .unwrap_or_default();
        hosts.push_str(&format!("- {hostname}\n"));
        tokio::fs::write(hosts_yml, hosts).await.unwrap();
        hostname
    }

    /// One iteration of the scheduler, as seen at `now`.
    async fn scheduler_wakes_up(&self, now: DateTime<Local>) {
        check_and_enqueue_due_archives(
            &ArchivingConfig::new(self.config.clone()),
            &self.config.path.jobs_path,
            &self.producers,
            &self.redis,
            &SCHEDULING,
            now,
        )
        .await;
    }

    /// When the scheduler plans to look at this profile again.
    async fn next_wakeup(&self, now: DateTime<Local>) -> DateTime<Local> {
        let floor = now + chrono::Duration::seconds(SCHEDULING.wakeup_floor_secs);
        next_archive_wakeup(
            &ArchivingConfig::new(self.config.clone()),
            &self.config.path.jobs_path,
            &self.redis,
            now,
            floor,
        )
        .await
        .unwrap()
        .0
    }

    /// A manual run, as `runArchive` requests it.
    async fn request_run(&self, hostname: &str) -> eyre::Result<Option<String>> {
        let archiving = ArchivingConfig::new(self.config.clone());
        self.producers
            .lock()
            .await
            .enqueue_manual_archive(&archiving, &self.profile, Some(hostname.to_string()))
            .await
    }

    /// Requests a manual run that must be accepted, and returns the id of its job.
    async fn enqueue_run(&self, hostname: &str) -> String {
        self.request_run(hostname).await.unwrap().expect("a job")
    }

    async fn is_running(&self) -> bool {
        let archiving = ArchivingConfig::new(self.config.clone());
        archiving.is_running(&self.profile).await.unwrap()
    }

    /// What the task card of a job shows.
    async fn task_state(&self, job_id: &str) -> ArchiveState {
        let reader = ProgressReader::new(self.redis.clone()).await.unwrap();
        match reader.get(job_id).await.expect("a known job").kind {
            JobKind::Archive(data) => data.progress.expect("a published state"),
            kind => panic!("not an archive job: {kind:?}"),
        }
    }

    /// The events of the archive runs, in order.
    async fn archive_events(&self) -> Vec<(Event, EventArchiveInformation)> {
        let today = chrono::Utc::now().date_naive();
        let yesterday = today.pred_opt().unwrap();
        read_events(
            &self.config,
            &self.config.path.events_path,
            yesterday,
            today,
        )
        .await
        .unwrap()
        .into_iter()
        .filter_map(|event| match event.information.clone() {
            Some(Information::Archive(information)) => Some((event, information)),
            _ => None,
        })
        .collect()
    }

    async fn last_run(&self) -> Option<DateTime<Local>> {
        ArchiveRunStatus::load(&self.config.path.jobs_path, &self.profile)
            .await
            .unwrap()
            .last_run
    }

    /// The scheduler enqueues nothing, whatever its pauses, until the next fire of the cron.
    async fn assert_waits_for_next_due_date(&self) {
        let last_run = self.last_run().await.expect("the run was handled");
        // Later than any pause; the cron itself may fire soon.
        let due_at = self.next_wakeup(last_run + minutes(1)).await;
        assert!(due_at <= last_run + chrono::Duration::hours(25));
        self.scheduler_wakes_up(due_at - chrono::Duration::seconds(1))
            .await;
        assert_eq!(self.take_jobs().await.len(), 0);
        self.scheduler_wakes_up(due_at).await;
        assert_eq!(self.take_jobs().await.len(), 1);
    }

    /// Where the lock of a running profile is kept.
    fn lock_key(&self) -> String {
        format!("lock:archive-profile:{}:exclusive", self.profile)
    }

    /// Runs `during` while the job is executing, held up by a busy destination.
    async fn execute_slowly(
        &self,
        (job_id, job): &QueuedJob,
        during: impl std::future::Future<Output = ()>,
    ) -> eyre::Result<()> {
        let redis_url = self.config.redis_url();
        let destination = self.destination();
        let token = CancellationToken::new();
        let (busy, is_busy) = tokio::sync::oneshot::channel();
        let hold = with_destination_lock(
            &redis_url,
            &destination,
            &job.hostnames[0],
            &token,
            |_| async {
                busy.send(()).unwrap();
                tokio::time::sleep(Duration::from_secs(1)).await;
                during.await;
                Ok(())
            },
        );
        let run = async {
            is_busy.await.unwrap();
            self.execute_job(job_id, job.clone(), 1).await
        };
        let (held, result) = tokio::join!(hold, run);
        held.unwrap();
        result
    }

    /// Takes every job out of the queue, without executing them.
    async fn take_jobs(&self) -> Vec<QueuedJob> {
        let storage = self.producers.lock().await.archive_storage.clone();
        let (sent, mut received) = mpsc::unbounded_channel();
        let worker = worker_builder("take", storage, 10).build(
            move |ArchiveJobData::Run(job): ArchiveJobData, task_id: TaskId| {
                let sent = sent.clone();
                async move {
                    sent.send((task_id.to_string(), job)).unwrap();
                    Ok::<(), BoxDynError>(())
                }
            },
        );
        let _ = tokio::time::timeout(Duration::from_secs(2), worker.run()).await;
        std::iter::from_fn(|| received.try_recv().ok()).collect()
    }

    fn destination(&self) -> PathBuf {
        self.root.path().join("archive")
    }

    fn is_archived(&self, hostname: &str) -> bool {
        self.destination().join(format!("{hostname}.tar")).exists()
    }

    async fn remove_archives(&self) {
        tokio::fs::remove_dir_all(self.destination()).await.unwrap();
    }

    /// Executes a manual run.
    async fn execute(&self, job_id: &str, hostnames: &[&str], attempt: usize) -> eyre::Result<()> {
        let job = ArchiveRunJobData {
            profile_name: self.profile.clone(),
            hostnames: hostnames.iter().map(ToString::to_string).collect(),
            force: true,
        };
        self.execute_job(job_id, job, attempt).await
    }

    /// Executes a job the way `job_worker` does.
    async fn execute_job(
        &self,
        job_id: &str,
        job: ArchiveRunJobData,
        attempt: usize,
    ) -> eyre::Result<()> {
        JobExecutors::new()
            .with_progress(self.state.progress_publisher.clone())
            .handle_archive_run(
                TaskId::from_string(job_id.to_string()),
                Data::new(self.state.clone()),
                job,
                Attempt::new_with_value(attempt),
            )
            .await
    }
}

fn dir(path: &str) -> FileManifest {
    FileManifest {
        path: path.as_bytes().to_vec(),
        stats: Some(FileManifestStat {
            file_type: FileManifestType::Directory as i32,
            mode: 0o755,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// A file whose content is not in the pool.
fn lost_file(path: &str) -> FileManifest {
    let mut file = dir(path);
    file.stats.as_mut().unwrap().file_type = FileManifestType::RegularFile as i32;
    file.chunks = vec![vec![0xAA; 32]];
    file
}

fn completed_backup() -> Backup {
    Backup {
        id: uuid::Uuid::now_v7(),
        number: 1,
        status: BackupStatus::Completed,
        start_date: Local::now(),
        end_date: Some(Local::now()),
        error_count: 0,
        error_message: None,
        file_count: 0,
        new_file_count: 0,
        removed_file_count: 0,
        modified_file_count: 0,
        existing_file_count: 0,
        file_size: 0,
        new_file_size: 0,
        modified_file_size: 0,
        existing_file_size: 0,
        compressed_file_size: 0,
        new_compressed_file_size: 0,
        modified_compressed_file_size: 0,
        existing_compressed_file_size: 0,
        speed: 0.0,
        agent_version: None,
    }
}

fn minutes(minutes: i64) -> chrono::Duration {
    chrono::Duration::minutes(minutes)
}

fn job_id() -> String {
    ulid::Ulid::generate().to_string()
}

#[tokio::test]
async fn a_host_being_written_by_another_run_is_skipped_and_the_run_goes_on() {
    let server = Server::new().await;
    let busy = server.add_host().await;
    let free = server.add_host().await;

    with_destination_lock(
        &server.config.redis_url(),
        &server.destination(),
        &busy,
        &CancellationToken::new(),
        |_| async { server.execute(&job_id(), &[&busy, &free], 1).await },
    )
    .await
    .unwrap();

    assert!(!server.is_archived(&busy));
    assert!(server.is_archived(&free));

    let (_, end) = server.archive_events().await.pop().unwrap();
    assert_eq!(end.failed_hosts, std::slice::from_ref(&busy));
    let failure = &end.host_failures[0];
    assert_eq!(failure.hostname, busy);
    assert!(
        failure.message.contains("still running (waited 30s)"),
        "{}",
        failure.message
    );
    assert!(failure.skipped.is_empty());
}

#[tokio::test]
async fn a_host_with_lost_content_says_why_it_failed_in_the_task_and_in_the_event() {
    let server = Server::new().await;
    let mut entries = vec![dir("dir")];
    entries.extend((0..7).map(|i| lost_file(&format!("dir/{i}"))));
    let host = server.add_host_with(entries).await;

    for format in ["{ type: tar }", "{ type: dir }"] {
        let profile = server.profile_yml().replace("{ type: tar }", format);
        server.write_archiving_yml(&profile).await;
        let job_id = server.enqueue_run(&host).await;
        server.execute(&job_id, &[&host], 1).await.unwrap();

        let state = server.task_state(&job_id).await;
        assert_eq!(state.failed_hosts, std::slice::from_ref(&host), "{format}");
        let host_state = &state.host_states[0];
        assert_eq!(
            host_state.execution_state,
            ArchiveHostExecutionState::Failed
        );
        let failure = host_state.failure.clone().unwrap();
        assert_eq!(failure.message, "7 of 8 entries skipped");
        assert_eq!(failure.skipped.len(), 1);
        assert_eq!(
            failure.skipped[0].error_type(),
            ArchiveErrorType::PoolUnreadable
        );
        assert_eq!(failure.skipped[0].count, 7);
        assert_eq!(failure.skipped[0].examples.len(), 5);

        let mut events = server.archive_events().await;
        let (event, end) = events.pop().unwrap();
        assert_eq!(event.step, EventStep::End as i32);
        assert_eq!(event.status, EventStatus::GenericError as i32);
        assert!(event.error_messages.is_empty(), "the cause is shown once");
        assert_eq!(end.failed_hosts, std::slice::from_ref(&host));
        assert_eq!(end.host_failures, [failure]);
        assert_eq!(end.job_id, job_id);
        // A run that never ends also gives access to its log.
        let (_, start) = events.pop().unwrap();
        assert_eq!(start.job_id, job_id);
    }
    assert!(server.is_archived(&host), "the tar archive is kept");
}

#[tokio::test]
async fn a_due_profile_is_enqueued_once_over_several_wakeups() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let now = Local::now();

    for elapsed in [0, 1, 4] {
        server.scheduler_wakes_up(now + minutes(elapsed)).await;
    }

    let jobs = server.take_jobs().await;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].1.hostnames, [host]);
    assert!(server.next_wakeup(now).await > now + minutes(4));
}

#[tokio::test]
async fn a_running_profile_is_neither_enqueued_again_nor_watched_closely() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let job = server.take_jobs().await.remove(0);

    server
        .execute_slowly(&job, async {
            // Well after the pause that follows an enqueue.
            let later = Local::now() + minutes(60);
            server.scheduler_wakes_up(later).await;
            assert_eq!(server.take_jobs().await.len(), 0);
            assert!(server.next_wakeup(later).await > later + minutes(14));
        })
        .await
        .unwrap();

    assert!(server.is_archived(&host));
}

#[tokio::test]
async fn a_finished_profile_is_scheduled_again_at_its_next_due_date() {
    let server = Server::new().await;
    server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let (job_id, job) = server.take_jobs().await.remove(0);
    server.execute_job(&job_id, job, 1).await.unwrap();

    assert!(!server.is_running().await);
    server.assert_waits_for_next_due_date().await;
}

#[tokio::test]
async fn a_planned_run_enqueued_twice_is_executed_once() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let now = Local::now();
    // The first job waits in the queue for longer than the pause.
    server.scheduler_wakes_up(now).await;
    server.scheduler_wakes_up(now + minutes(10)).await;
    let jobs = server.take_jobs().await;
    assert_eq!(jobs.len(), 2);

    let (job_id, job) = jobs[0].clone();
    server.execute_job(&job_id, job, 1).await.unwrap();
    assert!(server.is_archived(&host));
    let last_run = server.last_run().await;
    server.remove_archives().await;

    let (job_id, job) = jobs[1].clone();
    server.execute_job(&job_id, job, 1).await.unwrap();
    assert!(!server.is_archived(&host));
    assert_cancelled(&server.task_state(&job_id).await);
    assert_eq!(server.last_run().await, last_run);
}

#[tokio::test]
async fn a_manual_run_is_refused_only_while_the_profile_is_running() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let other_host = server.add_host().await;
    server.enqueue_run(&host).await;
    server.enqueue_run(&other_host).await;
    let jobs = server.take_jobs().await;
    assert_eq!(jobs.len(), 2);

    server
        .execute_slowly(&jobs[0], async {
            let refusal = server.request_run(&other_host).await.unwrap_err();
            assert!(refusal.to_string().contains("in progress"), "{refusal}");
        })
        .await
        .unwrap();
    assert_eq!(server.take_jobs().await.len(), 0);

    // No longer due, but asked for by the user.
    assert!(server.last_run().await.is_some());
    let (job_id, job) = jobs[1].clone();
    server.execute_job(&job_id, job, 1).await.unwrap();
    assert!(server.is_archived(&other_host));
}

#[tokio::test]
async fn a_profile_selecting_no_host_is_not_enqueued_nor_watched_closely() {
    let server = Server::new().await;
    let archiving = ArchivingConfig::new(server.config.clone());
    for profile in [&server.profile, "unknown"] {
        let mut producers = server.producers.lock().await;
        let job = producers.enqueue_manual_archive(&archiving, profile, None);
        assert_eq!(job.await.unwrap(), None);
    }

    let now = Local::now();
    server.scheduler_wakes_up(now).await;
    assert!(server.next_wakeup(now).await > now + minutes(14));
}

#[tokio::test]
async fn a_run_redelivered_after_a_crash_gives_way_to_the_one_that_replaced_it() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let now = Local::now();
    server.scheduler_wakes_up(now).await;
    let crashed = server.take_jobs().await.remove(0);

    let crash = server.execute_slowly(&crashed, std::future::pending());
    assert!(tokio::time::timeout(Duration::from_secs(2), crash)
        .await
        .is_err());
    assert_eq!(server.last_run().await, None);

    server.scheduler_wakes_up(now + minutes(10)).await;
    let (job_id, job) = server.take_jobs().await.remove(0);
    server.execute_job(&job_id, job, 1).await.unwrap();
    assert!(server.is_archived(&host));
    server.remove_archives().await;

    // Apalis redelivers the job after an hour of silence.
    let (job_id, job) = crashed;
    server.execute_job(&job_id, job, 2).await.unwrap();
    assert!(!server.is_archived(&host));
}

#[tokio::test]
async fn the_lock_of_a_dead_worker_frees_the_profile_when_it_expires() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let mut redis = server
        .redis
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    // No heartbeat extends it.
    let _: () = redis
        .set_ex(server.lock_key(), "dead worker", 3)
        .await
        .unwrap();
    let now = Local::now();
    server.scheduler_wakes_up(now).await;
    assert_eq!(server.take_jobs().await.len(), 0);

    tokio::time::sleep(Duration::from_secs(2)).await;
    server.scheduler_wakes_up(now + minutes(16)).await;
    let (job_id, job) = server.take_jobs().await.remove(0);
    server.execute_job(&job_id, job, 1).await.unwrap();
    assert!(server.is_archived(&host));
}

#[tokio::test]
async fn a_run_losing_its_lock_stops_and_fails() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let job = server.take_jobs().await.remove(0);

    let result = server
        .execute_slowly(&job, async {
            let mut redis = server
                .redis
                .get_multiplexed_async_connection()
                .await
                .unwrap();
            let _: () = redis.del(server.lock_key()).await.unwrap();
            // Longer than the heartbeat of the lock.
            tokio::time::sleep(Duration::from_secs(12)).await;
        })
        .await;

    assert!(result.unwrap_err().to_string().contains("lost the lock"));
    assert!(!server.is_archived(&host));
    assert_eq!(server.last_run().await, None, "the retry must run");
}

#[tokio::test]
async fn a_planned_run_is_really_retried_after_an_error() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let (job_id, job) = server.take_jobs().await.remove(0);

    server.write_archiving_yml("not a list of profiles").await;
    let result = server.execute_job(&job_id, job.clone(), 1).await;
    assert!(result.is_err());

    server.write_archiving_yml(&server.profile_yml()).await;
    server.execute_job(&job_id, job, 2).await.unwrap();
    assert!(server.is_archived(&host));
}

/// Goes through a real worker, which counts the attempts by itself.
#[tokio::test]
async fn a_run_failing_for_good_waits_for_the_next_due_date() {
    let server = Server::new().await;
    server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    server.write_archiving_yml("not a list of profiles").await;

    let storage = server.producers.lock().await.archive_storage.clone();
    let worker = worker_builder("failing", storage, 1)
        .data(server.state.clone())
        .build(
            |ArchiveJobData::Run(job): ArchiveJobData,
             task_id: TaskId,
             state: Data<Arc<ApiWorkerState>>,
             attempt: Attempt| async move {
                JobExecutors::new()
                    .handle_archive_run(task_id, state, job, attempt)
                    .await
                    .map_err(BoxDynError::from)
            },
        );
    let _ = tokio::time::timeout(Duration::from_secs(3), worker.run()).await;

    server.write_archiving_yml(&server.profile_yml()).await;
    assert!(!server.is_running().await);
    server.assert_waits_for_next_due_date().await;
}

#[tokio::test]
async fn cancelling_a_run_frees_its_profile() {
    let server = Server::new().await;
    let host = server.add_host().await;

    // A manual run that never started changes nothing to the schedule.
    let queued = server.enqueue_run(&host).await;
    request_cancel(&server.redis, &queued).await.unwrap();
    server.execute(&queued, &[&host], 1).await.unwrap();
    assert!(!server.is_running().await);
    assert_eq!(server.last_run().await, None);
    server.take_jobs().await;

    // Cancelling a planned one gives up this occurrence.
    server.scheduler_wakes_up(Local::now()).await;
    let (queued, job) = server.take_jobs().await.remove(0);
    request_cancel(&server.redis, &queued).await.unwrap();
    server.execute_job(&queued, job, 1).await.unwrap();
    assert!(!server.is_running().await);
    server.assert_waits_for_next_due_date().await;

    server.enqueue_run(&host).await;
    let running = server.take_jobs().await.pop().unwrap();
    server
        .execute_slowly(&running, async {
            request_cancel(&server.redis, &running.0).await.unwrap();
            tokio::time::sleep(Duration::from_secs(3)).await;
        })
        .await
        .unwrap();
    assert!(!server.is_running().await);
    assert!(!server.is_archived(&host));

    assert_cancelled(&server.task_state(&running.0).await);
    let (event, end) = server.archive_events().await.pop().unwrap();
    assert_eq!(event.status, EventStatus::Cancelled as i32);
    assert!(end.failed_hosts.is_empty() && end.host_failures.is_empty());
    assert_eq!(end.job_id, running.0);
}

/// A cancelled run is not a failed one.
fn assert_cancelled(state: &ArchiveState) {
    assert!(state.cancelled);
    assert!(state.failed_hosts.is_empty());
    for host in &state.host_states {
        assert_eq!(host.execution_state, ArchiveHostExecutionState::Cancelled);
        assert_eq!(host.failure, None);
    }
}

#[tokio::test]
async fn a_run_whose_profile_was_deleted_meanwhile_does_nothing() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.write_archiving_yml("[]").await;

    server.execute(&job_id(), &[&host], 1).await.unwrap();
    assert!(!server.is_running().await);
    assert!(!server.is_archived(&host));
    assert_eq!(server.last_run().await, None);
}

#[test]
fn a_job_enqueued_by_an_older_version_is_a_planned_run() {
    let job = r#"{"kind":"Run","data":{"profile_name":"usb","hostnames":["pc"]}}"#;
    let ArchiveJobData::Run(job) = serde_json::from_str(job).unwrap();
    assert_eq!((job.profile_name.as_str(), job.force), ("usb", false));
}
