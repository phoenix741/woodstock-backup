//! Scheduling and execution of archive runs, against a real Valkey/Redis (`REDIS_HOST`).

use std::{path::PathBuf, sync::Arc, time::Duration};

use apalis::prelude::*;
use chrono::{DateTime, Local};
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;
use woodstock::{
    archiving::{with_destination_lock, ArchiveRunStatus},
    config::{ArchivingConfig, Backup, BackupStatus, Configuration, Hosts},
};
use woodstock_server_rs::jobs::{
    archive_claim::{claim_expires_in, release_claim},
    archive_schedule::{check_and_enqueue_due_archives, next_archive_wakeup},
    decision::SchedulingConfig,
    producers::{ArchiveEnqueueOutcome, Producers},
    progress::request_cancel,
    state::ApiWorkerState,
    storage::{queue_storage, worker_builder},
    types::{ArchiveJobData, ArchiveRunJobData},
    workers::JobExecutors,
};

const SCHEDULING: SchedulingConfig = SchedulingConfig {
    wakeup_floor_secs: 30,
    retry_backoff_after_success_secs: 60,
    retry_backoff_on_refusal_secs: 900,
};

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
        let redis = redis::Client::open(config.redis_url()).unwrap();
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
        let hostname = format!("host-{}", ulid::Ulid::generate());
        self.state
            .backups
            .add_or_replace_backup(&hostname, &completed_backup())
            .await
            .unwrap();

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
    async fn request_run(&self, hostname: &str) -> ArchiveEnqueueOutcome {
        self.producers
            .lock()
            .await
            .enqueue_archive_run(&self.profile, vec![hostname.to_string()])
            .await
            .unwrap()
    }

    /// Requests a manual run that must be accepted, and returns the id of its job.
    async fn enqueue_run(&self, hostname: &str) -> String {
        match self.request_run(hostname).await {
            ArchiveEnqueueOutcome::Enqueued(job_id) => job_id,
            outcome => panic!("the run must be accepted, got {outcome:?}"),
        }
    }

    async fn is_active(&self) -> bool {
        claim_expires_in(&self.redis, &self.profile)
            .await
            .unwrap()
            .is_some()
    }

    async fn last_run(&self) -> Option<DateTime<Local>> {
        ArchiveRunStatus::load(&self.config.path.jobs_path, &self.profile)
            .await
            .unwrap()
            .last_run
    }

    /// Runs `during` while the job is executing, held up by a busy destination.
    async fn execute_slowly(
        &self,
        job_id: &str,
        hostname: &str,
        during: impl std::future::Future<Output = ()>,
    ) -> eyre::Result<()> {
        let redis_url = self.config.redis_url();
        let destination = self.destination();
        let token = CancellationToken::new();
        let (busy, is_busy) = tokio::sync::oneshot::channel();
        let hold = with_destination_lock(&redis_url, &destination, hostname, &token, |_| async {
            busy.send(()).unwrap();
            tokio::time::sleep(Duration::from_secs(1)).await;
            during.await;
            Ok(())
        });
        let run = async {
            is_busy.await.unwrap();
            self.execute(job_id, &[hostname], 1).await
        };
        let (held, result) = tokio::join!(hold, run);
        held.unwrap();
        result
    }

    /// Takes every job out of the queue, without executing them.
    async fn take_jobs(&self) -> Vec<(String, ArchiveRunJobData)> {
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

    /// Executes a job the way `job_worker` does.
    async fn execute(&self, job_id: &str, hostnames: &[&str], attempt: usize) -> eyre::Result<()> {
        JobExecutors::new()
            .with_progress(self.state.progress_publisher.clone())
            .handle_archive_run(
                TaskId::from_string(job_id.to_string()),
                Data::new(self.state.clone()),
                ArchiveRunJobData {
                    profile_name: self.profile.clone(),
                    hostnames: hostnames.iter().map(ToString::to_string).collect(),
                },
                Attempt::new_with_value(attempt),
            )
            .await
    }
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
}

#[tokio::test]
async fn a_due_profile_is_enqueued_once_while_its_run_waits_in_the_queue() {
    let server = Server::new().await;
    let host = server.add_host().await;

    for minutes in 0..3 {
        server
            .scheduler_wakes_up(Local::now() + chrono::Duration::minutes(minutes))
            .await;
    }

    let jobs = server.take_jobs().await;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].1.hostnames, [host]);
}

#[tokio::test]
async fn a_running_profile_is_neither_enqueued_again_nor_watched_closely() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let jobs = server.take_jobs().await;

    server
        .execute_slowly(&jobs[0].0, &host, async {
            let now = Local::now();
            server.scheduler_wakes_up(now).await;
            server
                .scheduler_wakes_up(now + chrono::Duration::hours(30))
                .await;
            assert_eq!(server.take_jobs().await.len(), 0);
            // Next fire of the cron or expiry of the claim, whichever comes first: the
            // cron may fire in a moment, so ask from noon.
            let noon = now.date_naive().and_hms_opt(12, 0, 0).unwrap();
            let noon = noon.and_local_timezone(Local).unwrap();
            assert!(server.next_wakeup(noon).await > noon + chrono::Duration::hours(1));
        })
        .await
        .unwrap();

    assert!(server.is_archived(&host));
}

#[tokio::test]
async fn a_finished_profile_is_scheduled_again_at_its_next_due_date() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let jobs = server.take_jobs().await;
    server.execute(&jobs[0].0, &[&host], 1).await.unwrap();

    let last_run = server.last_run().await.expect("the run took place");
    assert!(!server.is_active().await);
    let due_at = server.next_wakeup(last_run).await;
    assert!(due_at <= last_run + chrono::Duration::hours(25));

    server
        .scheduler_wakes_up(due_at - chrono::Duration::seconds(1))
        .await;
    assert_eq!(server.take_jobs().await.len(), 0);
    server.scheduler_wakes_up(due_at).await;
    assert_eq!(server.take_jobs().await.len(), 1);
}

#[tokio::test]
async fn a_manual_run_is_refused_while_the_profile_is_queued_or_running() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let other_host = server.add_host().await;
    let job_id = server.enqueue_run(&host).await;

    assert_eq!(
        server.request_run(&other_host).await,
        ArchiveEnqueueOutcome::AlreadyActive
    );
    server
        .execute_slowly(&job_id, &host, async {
            assert_eq!(
                server.request_run(&other_host).await,
                ArchiveEnqueueOutcome::AlreadyActive
            );
        })
        .await
        .unwrap();

    assert_eq!(server.take_jobs().await.len(), 1);
    server.enqueue_run(&other_host).await;
}

#[tokio::test]
async fn a_profile_selecting_no_host_is_not_reported_as_active() {
    let server = Server::new().await;
    let archiving = ArchivingConfig::new(server.config.clone());
    let mut producers = server.producers.lock().await;
    for profile in [&server.profile, "unknown"] {
        let outcome = producers.enqueue_archive_profile(&archiving, profile).await;
        assert_eq!(outcome.unwrap(), ArchiveEnqueueOutcome::NoHostSelected);
    }
    assert!(!server.is_active().await);
}

#[tokio::test]
async fn a_run_lost_in_the_queue_blocks_the_profile_for_a_limited_time_only() {
    let server = Server::new().await;
    server.add_host().await;
    let now = Local::now();
    server.scheduler_wakes_up(now).await;
    let lost = server.take_jobs().await.remove(0).0;

    // The scheduler plans to look again no later than the expiry.
    let expiry = claim_expires_in(&server.redis, &server.profile)
        .await
        .unwrap()
        .expect("an expiry must be set");
    assert!(expiry <= Duration::from_secs(24 * 3600));
    assert!(server.next_wakeup(now).await <= now + chrono::Duration::hours(24));

    // Stands for the expiry.
    release_claim(&server.redis, &server.profile, &lost)
        .await
        .unwrap();
    assert_eq!(server.last_run().await, None);
    server.scheduler_wakes_up(now).await;
    assert_eq!(server.take_jobs().await.len(), 1);
}

#[tokio::test]
async fn a_run_interrupted_by_a_crash_keeps_its_profile_until_it_is_redelivered() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.scheduler_wakes_up(Local::now()).await;
    let job_id = server.take_jobs().await.remove(0).0;

    let crash = async {
        server
            .execute_slowly(&job_id, &host, std::future::pending())
            .await
    };
    assert!(tokio::time::timeout(Duration::from_secs(2), crash)
        .await
        .is_err());

    let expiry = claim_expires_in(&server.redis, &server.profile)
        .await
        .unwrap()
        .expect("still protected, with an expiry");
    // Apalis redelivers the job after an hour of silence.
    assert!(expiry > Duration::from_secs(3600) && expiry <= Duration::from_secs(2 * 3600));
    assert_eq!(server.last_run().await, None);
    server.scheduler_wakes_up(Local::now()).await;
    assert_eq!(server.take_jobs().await.len(), 0);

    server.execute(&job_id, &[&host], 2).await.unwrap();
    assert!(server.is_archived(&host));
    assert!(!server.is_active().await);
}

#[tokio::test]
async fn a_run_replaced_while_it_was_waiting_gives_way() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let replaced = server.enqueue_run(&host).await;
    // Stands for the expiry.
    release_claim(&server.redis, &server.profile, &replaced)
        .await
        .unwrap();
    let current = server.enqueue_run(&host).await;

    server.execute(&replaced, &[&host], 1).await.unwrap();
    assert!(!server.is_archived(&host));
    assert_eq!(server.last_run().await, None);
    assert!(server.is_active().await, "still owned by the newer run");

    server.execute(&current, &[&host], 1).await.unwrap();
    assert!(server.is_archived(&host));
    assert!(!server.is_active().await);
}

#[tokio::test]
async fn a_failing_run_keeps_its_profile_until_its_last_attempt() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let job_id = server.enqueue_run(&host).await;
    server.write_archiving_yml("not a list of profiles").await;

    for attempt in 1..=3 {
        let result = server.execute(&job_id, &[&host], attempt).await;
        assert!(result.is_err());
        assert!(server.is_active().await, "attempt {attempt}");
    }
    assert!(server.execute(&job_id, &[&host], 4).await.is_err());
    assert!(!server.is_active().await);
}

/// The attempt number above is the one a worker really gives.
#[tokio::test]
async fn a_worker_giving_up_a_failing_run_frees_its_profile() {
    let server = Server::new().await;
    let host = server.add_host().await;
    server.enqueue_run(&host).await;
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

    assert!(server.last_run().await.is_some(), "the run was attempted");
    assert!(!server.is_active().await);
}

#[tokio::test]
async fn cancelling_a_run_frees_its_profile() {
    let server = Server::new().await;
    let host = server.add_host().await;

    let queued = server.enqueue_run(&host).await;
    request_cancel(&server.redis, &queued).await.unwrap();
    server.execute(&queued, &[&host], 1).await.unwrap();
    assert!(!server.is_active().await);

    let running = server.enqueue_run(&host).await;
    server
        .execute_slowly(&running, &host, async {
            request_cancel(&server.redis, &running).await.unwrap();
            tokio::time::sleep(Duration::from_secs(3)).await;
        })
        .await
        .unwrap();
    assert!(!server.is_active().await);
    assert!(!server.is_archived(&host));
}

#[tokio::test]
async fn a_run_whose_profile_was_deleted_meanwhile_frees_it() {
    let server = Server::new().await;
    let host = server.add_host().await;
    let job_id = server.enqueue_run(&host).await;
    server.write_archiving_yml("[]").await;

    server.execute(&job_id, &[&host], 1).await.unwrap();
    assert!(!server.is_active().await);
}
