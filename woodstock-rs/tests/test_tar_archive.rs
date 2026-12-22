//! No entry of a tar archive may leave the directory it is extracted in.

#![cfg(unix)]

mod common;

use std::path::Path;

use common::{dir, entry, symlink, Fixture, HOST};
use tokio_util::sync::CancellationToken;
use woodstock::archiving::tar_writer::write_host_tar_archive;
use woodstock::config::{ArchiveFormat, Backup, TarOptions};
use woodstock::{ArchiveErrorType, ArchiveHostFailure, FileManifest, FileManifestType};

impl Fixture {
    /// Archives `backup`, and lists the entries as `path` or `path -> target`, sorted.
    async fn tar(&self, backup: &Backup) -> Vec<String> {
        self.tar_with_failure(backup).await.0
    }

    /// Same as [`Self::tar`], with the reason why the host is failed.
    async fn tar_with_failure(&self, backup: &Backup) -> (Vec<String>, Option<ArchiveHostFailure>) {
        let output = write_host_tar_archive(
            &self.backups,
            self.pool_path(),
            HOST,
            backup,
            &self.destination(),
            ArchiveFormat::Tar(TarOptions::default()),
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        let mut archive = tar::Archive::new(std::fs::File::open(output.archive_path).unwrap());
        let mut entries: Vec<_> = archive
            .entries()
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let path = String::from_utf8(entry.path_bytes().into_owned()).unwrap();
                let path = path.trim_end_matches('/').to_string();
                match entry.link_name_bytes() {
                    Some(target) => format!("{path} -> {}", String::from_utf8_lossy(&target)),
                    None => path,
                }
            })
            .collect();
        entries.sort();
        let failure = ArchiveHostFailure::from_skipped(HOST, output.skipped, output.entries_total);
        (entries, failure)
    }

    async fn tar_entries(&self, entries: Vec<FileManifest>) -> Vec<String> {
        let backup = self.backup(entries).await;
        self.tar(&backup).await
    }
}

/// A name that does not fit in the header of a tar entry, which is then written differently.
fn long(prefix: &str) -> String {
    format!("{prefix}{}", "x".repeat(150))
}

#[tokio::test]
async fn an_absolute_path_is_not_archived() {
    let host = Fixture::new();
    let entries = vec![
        host.file("/absolute", b"evil").await,
        host.file(&long("/absolute/"), b"evil").await,
        dir(&long("/dir/")),
        symlink(&long("/link/"), "target"),
        host.file("legit", b"content").await,
    ];
    assert_eq!(host.tar_entries(entries).await, ["share/legit"]);
}

#[tokio::test]
async fn a_path_with_a_parent_component_is_not_archived() {
    let host = Fixture::new();
    let entries = vec![
        host.file("../../parent", b"evil").await,
        host.file(&long("../../parent/"), b"evil").await,
        host.file(&long("a/../../../"), b"evil").await,
        dir(&long("../../dir/")),
        symlink(&long("../../link/"), "target"),
        host.file("legit", b"content").await,
    ];
    assert_eq!(host.tar_entries(entries).await, ["share/legit"]);
}

#[tokio::test]
async fn an_entry_below_a_link_is_not_archived() {
    let host = Fixture::new();
    let entries = vec![
        host.file("link/before", b"evil").await,
        symlink("link", "/etc"),
        host.file("link", b"evil").await,
        dir("link/dir"),
        host.file("link/sub/after", b"evil").await,
        host.file("legit", b"content").await,
    ];
    assert_eq!(
        host.tar_entries(entries).await,
        ["share/legit", "share/link -> /etc"]
    );
}

/// All the shares are extracted in the same directory.
#[tokio::test]
async fn a_link_of_a_share_does_not_divert_another_one() {
    let host = Fixture::new();
    let root = vec![
        symlink("home", "/etc"),
        dir("srv"),
        symlink("srv/link", "/etc"),
    ];
    let home = vec![host.file("file", b"content").await];
    let srv = vec![host.file("link/file", b"evil").await];
    let backup = host
        .backup_shares(vec![("/srv", srv), ("/home", home), ("/", root)])
        .await;
    assert_eq!(
        host.tar(&backup).await,
        ["home/file", "srv", "srv/link -> /etc"]
    );
}

#[tokio::test]
async fn the_target_of_a_link_is_kept_as_is() {
    let host = Fixture::new();
    let long_target = long("/a/../");
    let entries = vec![
        symlink("absolute", "/etc/passwd"),
        symlink("parent", "../../x"),
        symlink("long", Path::new(&long_target)),
    ];
    let expected = [
        "share/absolute -> /etc/passwd".to_string(),
        format!("share/long -> {long_target}"),
        "share/parent -> ../../x".to_string(),
    ];
    assert_eq!(host.tar_entries(entries).await, expected);
}

/// Wherever the lost chunk is in the file, and whether the backup knew it or not.
#[tokio::test]
async fn a_file_with_a_lost_chunk_fails_the_host_but_not_the_other_entries() {
    let host = Fixture::new();
    let mut first_lost = host.file("first-lost", b"content").await;
    first_lost.chunks = vec![vec![0xAA; 32]];
    let mut second_lost = host.file("second-lost", b"content").await;
    second_lost.chunks.push(vec![0xBB; 32]);
    let mut never_stored = host.file("never-stored", b"content").await;
    never_stored.chunks.push(Vec::new());
    let entries = vec![
        host.file("before", b"before").await,
        first_lost,
        second_lost,
        never_stored,
        host.file("after", b"after").await,
    ];
    let backup = host.backup(entries).await;

    let (entries, failure) = host.tar_with_failure(&backup).await;

    assert_eq!(entries, ["share/after", "share/before"]);
    let failure = failure.unwrap();
    assert_eq!(failure.message, "3 of 5 entries skipped");
    assert_eq!(failure.skipped.len(), 1);
    let group = &failure.skipped[0];
    assert_eq!(group.error_type(), ArchiveErrorType::PoolUnreadable);
    assert_eq!(group.count, 3);
    let mut paths: Vec<_> = group.examples.iter().map(|e| e.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "share/first-lost",
            "share/never-stored",
            "share/second-lost"
        ]
    );
}

#[tokio::test]
async fn an_entry_without_content_to_lose_does_not_fail_the_host() {
    let host = Fixture::new();
    let mut device = entry("device", FileManifestType::BlockDevice, 0o660);
    device.stats.as_mut().unwrap().rdev = u64::MAX; // more than a header can hold
    let entries = vec![
        entry("socket", FileManifestType::Socket, 0o755),
        symlink("no-target", ""),
        device,
    ];
    let backup = host.backup(entries).await;
    let (_, failure) = host.tar_with_failure(&backup).await;
    assert_eq!(failure, None);
}

#[tokio::test]
async fn a_refused_entry_fails_the_host_with_its_reason() {
    let host = Fixture::new();
    let entries = vec![
        host.file("../../parent", b"evil").await,
        host.file("legit", b"content").await,
    ];
    let backup = host.backup(entries).await;

    let (entries, failure) = host.tar_with_failure(&backup).await;

    assert_eq!(entries, ["share/legit"]);
    let failure = failure.unwrap();
    assert_eq!(failure.message, "1 of 2 entries skipped");
    let group = &failure.skipped[0];
    assert_eq!(group.error_type(), ArchiveErrorType::Other);
    assert_eq!(group.examples[0].path, "share/../../parent");
    assert_eq!(group.examples[0].message, "refused, the path contains '..'");
}
