//! Shares and reference counts of interrupted or resumed backups. Needs Redis.

mod common;

use std::{path::Path, sync::Arc};

use uuid::Uuid;
use woodstock::{
    config::{
        BackupStatus, Backups, Configuration, ConfigurationPath, Hosts, OptionalConfigurationPath,
        Scheduler,
    },
    pool::Refcnt,
    server::{
        backup::{save::BackupSave, save_machine::SaveBackupMachine},
        client::grpc::BackupGrpcClient,
    },
    utils::compression::CompressionFormat,
    ChunkAlgorithm, Share,
};

/// A backup server and the directory of one share, both thrown away with the test.
struct Fixture {
    directory: tempfile::TempDir,
    config: Arc<Configuration>,
    backups: Arc<Backups>,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration {
            redis: common::redis_configuration(),
            path: ConfigurationPath::new(
                directory.path().join("server"),
                OptionalConfigurationPath {
                    certificates_path: Some("./data".into()),
                    ..Default::default()
                },
            ),
            log_level: tracing::Level::WARN,
            cache_size: 1,
            chunk_algorithm: ChunkAlgorithm::Blake3,
            compression_format: CompressionFormat::Zstd,
        });
        let backups = Arc::new(Backups::new(config.clone()));

        Self {
            directory,
            config,
            backups,
        }
    }

    /// Creates a share holding one file and returns its path.
    fn share(&self, name: &str) -> String {
        let path = self.directory.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("file.txt"), format!("content of {name}")).unwrap();
        path.to_str().unwrap().to_string()
    }

    async fn client(&self, id: Uuid, previous: Option<Uuid>) -> BackupSave<BackupGrpcClient> {
        let (serve, agent) = common::agent_stub(self.directory.path().to_path_buf()).await;
        tokio::spawn(serve);

        BackupSave::new(
            agent,
            "localhost",
            id,
            0,
            previous,
            &common::context(),
            self.config.clone(),
            self.backups.clone(),
            tokio_util::sync::CancellationToken::new(),
        )
    }

    /// Runs a backup of `shares` to completion.
    async fn completed_backup(&self, shares: &[&str]) -> Uuid {
        let id = Uuid::now_v7();
        let client = self.client(id, None).await;
        client.authenticate("password").await.unwrap();
        client.init_backup_directory(shares).await.unwrap();
        for share in shares {
            transfer(&client, share).await;
        }
        for share in shares {
            client.compact(share).await.unwrap();
        }
        client.count_references().await.unwrap();
        client.save_backup(BackupStatus::Completed).await.unwrap();
        id
    }

    /// Writes the configuration of the host, backing up `shares`.
    fn configure_host(&self, shares: &[&str]) {
        let config_path = &self.config.path.config_path;
        std::fs::create_dir_all(config_path).unwrap();
        std::fs::write(&self.config.path.config_path_hosts, "- localhost\n").unwrap();
        let shares: String = shares
            .iter()
            .map(|share| format!("      - name: '{share}'\n"))
            .collect();
        std::fs::write(
            config_path.join("localhost.yml"),
            format!("password: password\noperations:\n  operation:\n    shares:\n{shares}"),
        )
        .unwrap();
    }

    /// Resumes an interrupted backup the way a restarted worker does.
    async fn resume(&self, id: Uuid) {
        let (serve, agent) = common::agent_stub(self.directory.path().to_path_buf()).await;
        tokio::spawn(serve);

        let scheduler = Arc::new(Scheduler::new(self.config.clone()));
        SaveBackupMachine::new(
            agent,
            "localhost",
            id,
            0,
            None,
            &common::context(),
            None,
            self.config.clone(),
            self.backups.clone(),
            Arc::new(Hosts::new(self.config.clone(), scheduler)),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap()
        .execute()
        .await
        .unwrap();
    }

    /// Removes the chunk metadata of the pool: sizes can then only come from the backups.
    fn remove_chunk_information(&self) {
        let mut directories = vec![self.config.path.pool_path.clone()];
        let mut removed = 0;
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    directories.push(path);
                } else if path
                    .extension()
                    .is_some_and(|extension| extension == "info")
                {
                    std::fs::remove_file(path).unwrap();
                    removed += 1;
                }
            }
        }
        assert!(removed > 0, "no chunk information found in the pool");
    }

    async fn listed_shares(&self, id: Uuid) -> Vec<String> {
        let mut shares = self.backups.get_backup_share_paths("localhost", id).await;
        shares.sort();
        shares
    }

    /// `(chunks referenced with a known size, references)` of a backup.
    async fn counted(&self, id: Uuid) -> (usize, usize) {
        let directory = self
            .backups
            .get_backup_destination_directory("localhost", id);
        let refcnt = Refcnt::load_refcnt_from_path(Path::new(&directory))
            .await
            .unwrap();

        (
            refcnt
                .list_refcnt()
                .filter(|chunk| chunk.size > 0 && chunk.compressed_size > 0)
                .count(),
            refcnt
                .list_refcnt()
                .map(|chunk| chunk.ref_count as usize)
                .sum(),
        )
    }
}

async fn transfer(client: &BackupSave<BackupGrpcClient>, share_path: &str) {
    let share = Share {
        includes: vec![],
        excludes: vec![],
        share_path: share_path.to_string(),
    };
    client.synchronize_file_list(&share, None).await.unwrap();
    client.create_backup(share_path, None).await.unwrap();
}

#[tokio::test]
async fn backup_aborted_before_a_transfer_keeps_the_share_and_its_references() {
    let fixture = Fixture::new();
    let (first_share, second_share) = (fixture.share("a"), fixture.share("b"));
    let shares = [first_share.as_str(), second_share.as_str()];
    let first = fixture.completed_backup(&shares).await;
    fixture.remove_chunk_information();

    let aborted = Uuid::now_v7();
    let client = fixture.client(aborted, Some(first)).await;
    client.authenticate("password").await.unwrap();
    client.init_backup_directory(&shares).await.unwrap();
    transfer(&client, &first_share).await;
    for share in shares {
        client.compact(share).await.unwrap();
    }
    client.count_references().await.unwrap();

    assert_eq!(fixture.listed_shares(aborted).await, shares);
    assert_eq!(fixture.counted(aborted).await, (2, 2));
}

#[tokio::test]
async fn count_after_a_restart_between_compact_and_count_is_complete_and_repeatable() {
    let fixture = Fixture::new();
    let share = fixture.share("a");

    let id = Uuid::now_v7();
    let client = fixture.client(id, None).await;
    client.authenticate("password").await.unwrap();
    client.init_backup_directory(&[&share]).await.unwrap();
    transfer(&client, &share).await;
    client.compact(&share).await.unwrap();

    // The restarted worker has nothing in memory.
    let client = fixture.client(id, None).await;
    client.compact(&share).await.unwrap();
    client.count_references().await.unwrap();
    assert_eq!(fixture.counted(id).await, (1, 1));

    client.count_references().await.unwrap();
    assert_eq!(fixture.counted(id).await, (1, 1));
}

#[tokio::test]
async fn share_never_transferred_and_without_a_previous_backup_is_not_listed() {
    let fixture = Fixture::new();
    let share = fixture.share("a");

    let id = Uuid::now_v7();
    let client = fixture.client(id, None).await;
    client.authenticate("password").await.unwrap();
    client.init_backup_directory(&[&share]).await.unwrap();
    client.compact(&share).await.unwrap();
    client.count_references().await.unwrap();

    assert!(fixture.listed_shares(id).await.is_empty());
    assert_eq!(fixture.counted(id).await, (0, 0));
}

#[tokio::test]
async fn resume_counts_a_share_removed_from_the_configuration_and_ignores_an_added_one() {
    let fixture = Fixture::new();
    let (kept, removed, added) = (fixture.share("a"), fixture.share("b"), fixture.share("c"));

    let id = Uuid::now_v7();
    let client = fixture.client(id, None).await;
    client.authenticate("password").await.unwrap();
    client.save_backup(BackupStatus::InProgress).await.unwrap();
    client
        .init_backup_directory(&[&kept, &removed])
        .await
        .unwrap();
    transfer(&client, &kept).await;
    transfer(&client, &removed).await;

    // The worker stops here, then `removed` is replaced by `added` in the configuration.
    fixture.configure_host(&[&kept, &added]);
    fixture.resume(id).await;

    assert_eq!(fixture.listed_shares(id).await, [kept, removed]);
    assert_eq!(fixture.counted(id).await, (2, 2));
}

#[tokio::test]
async fn every_file_referencing_a_chunk_is_counted_in_the_backup_and_in_the_host() {
    let fixture = Fixture::new();
    let share = fixture.share("a");
    std::fs::copy(
        Path::new(&share).join("file.txt"),
        Path::new(&share).join("copy.txt"),
    )
    .unwrap();

    let id = fixture.completed_backup(&[&share]).await;

    assert_eq!(fixture.counted(id).await, (1, 2));
    let host = Refcnt::load_refcnt_from_path(&fixture.backups.get_host_path("localhost"))
        .await
        .unwrap();
    let references: Vec<_> = host.list_refcnt().map(|chunk| chunk.ref_count).collect();
    assert_eq!(references, [2]);
}
