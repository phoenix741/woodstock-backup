//! A host with one backup per call, and the manifest entries to put in it.

#![allow(dead_code)] // each test binary uses only a part of it

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use futures::stream;
use tempfile::TempDir;
use uuid::Uuid;
use woodstock::config::{
    Backup, BackupStatus, Backups, Configuration, ShareRecord, ShareSnapshotMethod,
};
use woodstock::pool::PoolChunkWrapper;
use woodstock::proto::save_file;
use woodstock::utils::compression::CompressionFormat;
use woodstock::{ChunkAlgorithm, FileManifest, FileManifestStat, FileManifestType, SourceOs};

pub const HOST: &str = "host";
pub const SHARE: &str = "/share";

pub struct Fixture {
    pub tmp: TempDir,
    pub config: Arc<Configuration>,
    pub backups: Backups,
}

impl Fixture {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().join("server")));
        let backups = Backups::new(config.clone());
        Self {
            tmp,
            config,
            backups,
        }
    }

    pub fn pool_path(&self) -> &Path {
        &self.config.path.pool_path
    }

    /// The root of the archives.
    pub fn destination(&self) -> PathBuf {
        self.tmp.path().join("archive")
    }

    /// A directory out of the destination, holding `witness`, that nothing may change.
    pub fn outside(&self) -> PathBuf {
        let outside = self.tmp.path().join("outside");
        if !outside.exists() {
            std::fs::create_dir(&outside).unwrap();
            std::fs::write(outside.join("witness"), b"untouched").unwrap();
            // Known modes, whatever the umask.
            #[cfg(unix)]
            for (path, mode) in [(outside.clone(), 0o755), (outside.join("witness"), 0o644)] {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::Permissions::from_mode(mode);
                std::fs::set_permissions(path, mode).unwrap();
            }
        }
        outside
    }

    /// A manifest entry for a regular file whose content is in the pool.
    pub async fn file(&self, path: &str, content: &[u8]) -> FileManifest {
        let mut chunk = PoolChunkWrapper::new(self.pool_path(), None);
        let content_vec = content.to_vec();
        let info = chunk
            .write(
                stream::once(async move { Ok(content_vec) }),
                path.as_bytes(),
                ChunkAlgorithm::Blake3,
                CompressionFormat::Zstd,
            )
            .await
            .unwrap();
        let mut entry = entry(path, FileManifestType::RegularFile, 0o644);
        entry.stats.as_mut().unwrap().size = content.len() as u64;
        entry.chunks = vec![info.sha256.clone()];
        entry.hash = info.sha256;
        entry
    }

    pub async fn backup(&self, entries: Vec<FileManifest>) -> Backup {
        self.backup_shares(vec![(SHARE, entries)]).await
    }

    pub async fn backup_shares(&self, shares: Vec<(&str, Vec<FileManifest>)>) -> Backup {
        let id = Uuid::now_v7();
        let directory = self.backups.get_backup_destination_directory(HOST, id);
        tokio::fs::create_dir_all(&directory).await.unwrap();
        for (share, entries) in shares {
            let record = ShareRecord {
                path: share.to_string(),
                snapshot_method: ShareSnapshotMethod::None,
                snapshot_failure_reason: None,
            };
            self.backups
                .add_backup_share_record(HOST, id, record)
                .await
                .unwrap();
            save_file(
                &self.backups.get_manifest(HOST, id, share).manifest_path,
                stream::iter(entries),
                false,
                CompressionFormat::Zstd,
            )
            .await
            .unwrap();
        }
        completed_backup(id)
    }
}

pub fn entry(path: &str, file_type: FileManifestType, mode: u32) -> FileManifest {
    FileManifest {
        path: path.as_bytes().to_vec(),
        stats: Some(FileManifestStat {
            file_type: file_type as i32,
            mode,
            source_os: SourceOs::Unix as i32,
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub fn dir(path: &str) -> FileManifest {
    entry(path, FileManifestType::Directory, 0o755)
}

pub fn symlink(path: &str, target: impl AsRef<Path>) -> FileManifest {
    let mut entry = entry(path, FileManifestType::Symlink, 0o777);
    entry.symlink = target.as_ref().as_os_str().as_encoded_bytes().to_vec();
    entry
}

pub fn with_mode(mut entry: FileManifest, mode: u32) -> FileManifest {
    entry.stats.as_mut().unwrap().mode = mode;
    entry
}

fn completed_backup(id: Uuid) -> Backup {
    Backup {
        id,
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

/// Every path below `root` with its nature, links not followed: `d`, `f:<content>` or
/// `l:<target>`.
pub fn tree(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
        for child in std::fs::read_dir(dir).unwrap() {
            let path = child.unwrap().path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                found.push(format!("{name} l:{}", target.display()));
            } else if kind.is_dir() {
                found.push(format!("{name} d"));
                walk(root, &path, found);
            } else if kind.is_file() {
                let content = std::fs::read(&path).unwrap();
                found.push(format!("{name} f:{}", String::from_utf8_lossy(&content)));
            } else {
                found.push(format!("{name} special"));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}
