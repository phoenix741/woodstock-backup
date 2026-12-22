//! Scheduling and execution of archive runs, against a real Valkey/Redis (`REDIS_HOST`).

use std::{path::PathBuf, sync::Arc};

use apalis::prelude::{Attempt, Data, TaskId};
use chrono::Local;
use tokio_util::sync::CancellationToken;
use woodstock::{
    archiving::with_destination_lock,
    config::{Backup, BackupStatus, Configuration},
};
use woodstock_server_rs::jobs::{
    state::ApiWorkerState, types::ArchiveRunJobData, workers::JobExecutors,
};

/// A server with its own data directory, and one archive profile of its own.
struct Server {
    root: tempfile::TempDir,
    config: Arc<Configuration>,
    state: Arc<ApiWorkerState>,
    /// Unique: every test shares the same Redis.
    profile: String,
}

impl Server {
    async fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(root.path().to_path_buf()));
        let state = Arc::new(ApiWorkerState::new(config.clone()).await.unwrap());
        let server = Self {
            root,
            config,
            state,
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
        hostname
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
