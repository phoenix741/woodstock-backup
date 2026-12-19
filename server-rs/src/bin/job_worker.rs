//! Job Worker Binary: lance les 4 workers (backup, interactive, maintenance, archive)

use apalis::{layers::tracing::TraceLayer, prelude::*};
use color_eyre::eyre::Result;
use std::{sync::Arc, time::Duration};
use tracing::{error, info};
use woodstock::config::Configuration;
use woodstock_server_rs::{
    jobs::{
        config::JobWorkerConfig, layers::job_log::JobLogLayer, state::ApiWorkerState,
        storage::worker_builder, types::*, workers::*,
    },
    logger::init_job_worker_logging,
};

/// Pause before restarting a failed worker, so an unreachable Redis does not
/// turn into a busy loop.
const WORKER_RESTART_DELAY: Duration = Duration::from_secs(5);

/// Runs the worker of one queue until it stops, starting it again after a
/// failure: a Redis error is enough to stop an Apalis worker. Each queue has its
/// own monitor, so the pause before a restart does not hold up the other workers.
async fn keep_running(register: impl Fn(Monitor) -> Monitor) {
    loop {
        let monitor = register(Monitor::new()).on_event(|worker, event| match event {
            Event::Error(err) => {
                error!(worker = %worker.name(), error = %err, "Apalis worker event")
            }
            Event::HeartBeat => {}
            _ => info!(worker = %worker.name(), "Event: {event}"),
        });
        match monitor.run().await {
            Ok(()) => return,
            Err(err) => error!(error = %err, "Apalis worker failed, restarting"),
        }
        tokio::time::sleep(WORKER_RESTART_DELAY).await;
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    // Initialize crypto provider for rustls before any TLS operations
    // rustls deprecates `ring` to push aws-lc-rs; switching provider is out of scope.
    #[allow(deprecated)]
    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| eyre::eyre!("Failed to install crypto provider"))?;

    let woodstock_config = Arc::new(Configuration::default());

    let state = Arc::new(ApiWorkerState::new(woodstock_config.clone()).await?);

    woodstock::utils::service_registry::register_service(
        woodstock_config.redis_url(),
        "job_worker",
        env!("CARGO_PKG_VERSION").to_string(),
    );

    let job_log_layer = JobLogLayer::new(
        woodstock_config.path.hosts_path.clone(),
        woodstock_config.path.jobs_path.clone(),
    )?;
    init_job_worker_logging(
        &woodstock_config.path.logs_path,
        "job_worker.log",
        job_log_layer,
    )?;
    info!("Starting Job Workers (backup, interactive, maintenance)");

    let worker_cfg = JobWorkerConfig::from_env();

    // Concurrences et retries via JobWorkerConfig
    let backup_concurrency = worker_cfg.backup_concurrency;

    let executors = JobExecutors::new().with_progress(state.progress_publisher.clone());

    // One factory per queue: `keep_running` builds its worker again after a failure.
    // backup
    let backup = {
        let storage = state.apalis_redis_storage.backup_storage.clone();
        let execs = executors.clone();
        let state = state.clone();
        move |_restarts| {
            let execs = execs.clone();
            worker_builder("backup-worker", storage.clone(), backup_concurrency)
                .data(state.clone())
                .layer(
                    woodstock_server_rs::jobs::layers::progress::ProgressLayer::new(
                        state.progress_publisher.clone(),
                    ),
                )
                .layer(TraceLayer::new())
                .build(
                    move |job: BackupQueueJob,
                          task_id: TaskId,
                          state: Data<Arc<ApiWorkerState>>,
                          attempt: Attempt| {
                        let e = execs.clone();
                        async move {
                            let res = match job {
                                BackupQueueJob::Save(data) => {
                                    e.handle_backup(task_id, state, data, attempt).await
                                }
                                BackupQueueJob::Remove(data) => {
                                    e.handle_remove(task_id, state, data, attempt).await
                                }
                            };
                            res.map_err(BoxDynError::from)
                        }
                    },
                )
        }
    };
    // interactive (restore)
    let interactive = {
        let storage = state.apalis_redis_storage.interactive_storage.clone();
        let execs = executors.clone();
        let state = state.clone();
        move |_restarts| {
            let execs = execs.clone();
            worker_builder(
                "interactive-worker",
                storage.clone(),
                worker_cfg.restore_concurrency,
            )
            .data(state.clone())
            .layer(
                woodstock_server_rs::jobs::layers::progress::ProgressLayer::new(
                    state.progress_publisher.clone(),
                ),
            )
            .layer(TraceLayer::new())
            .build(
                move |job: RestoreJobData,
                      task_id: TaskId,
                      state: Data<Arc<ApiWorkerState>>,
                      attempt: Attempt| {
                    let e = execs.clone();
                    async move {
                        e.handle_restore(task_id, state, job, attempt)
                            .await
                            .map_err(BoxDynError::from)
                    }
                },
            )
        }
    };
    // maintenance
    let maintenance = {
        let storage = state.apalis_redis_storage.maintenance_storage.clone();
        let execs = executors.clone();
        let state = state.clone();
        move |_restarts| {
            let execs = execs.clone();
            worker_builder(
                "maintenance-worker",
                storage.clone(),
                worker_cfg.maintenance_concurrency,
            )
            .data(state.clone())
            .layer(
                woodstock_server_rs::jobs::layers::progress::ProgressLayer::new(
                    state.progress_publisher.clone(),
                ),
            )
            .layer(TraceLayer::new())
            .build(
                move |job: MaintenanceJobData,
                      task_id: TaskId,
                      state: Data<Arc<ApiWorkerState>>,
                      attempt: Attempt| {
                    let e = execs.clone();
                    async move {
                        let res = match job {
                            MaintenanceJobData::CleanupRefcnt(data) => {
                                e.handle_cleanup_refcnt(task_id, state, data, attempt).await
                            }
                            MaintenanceJobData::Fsck(data) => {
                                e.handle_fsck(task_id, state, data, attempt).await
                            }
                            MaintenanceJobData::Stats(_) => e.handle_stats(state, attempt).await,
                        };
                        res.map_err(BoxDynError::from)
                    }
                },
            )
        }
    };

    // archive
    let archive = {
        let storage = state.apalis_redis_storage.archive_storage.clone();
        let execs = executors.clone();
        let state = state.clone();
        move |_restarts| {
            let execs = execs.clone();
            worker_builder(
                "archive-worker",
                storage.clone(),
                worker_cfg.archive_concurrency,
            )
            .data(state.clone())
            .layer(
                woodstock_server_rs::jobs::layers::progress::ProgressLayer::new(
                    state.progress_publisher.clone(),
                ),
            )
            .layer(TraceLayer::new())
            .build(
                move |job: ArchiveJobData,
                      task_id: TaskId,
                      state: Data<Arc<ApiWorkerState>>,
                      attempt: Attempt| {
                    let e = execs.clone();
                    async move {
                        let res = match job {
                            ArchiveJobData::Run(data) => {
                                e.handle_archive_run(task_id, state, data, attempt).await
                            }
                        };
                        res.map_err(BoxDynError::from)
                    }
                },
            )
        }
    };

    tokio::join!(
        keep_running(|monitor| monitor.register(backup.clone())),
        keep_running(|monitor| monitor.register(interactive.clone())),
        keep_running(|monitor| monitor.register(maintenance.clone())),
        keep_running(|monitor| monitor.register(archive.clone())),
    );

    info!("Job worker shutting down");
    Ok(())
}
