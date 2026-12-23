//! No entry of a tar archive may leave the directory it is extracted in.

#![cfg(unix)]

mod common;

use std::path::Path;

use common::{dir, symlink, Fixture, HOST};
use tokio_util::sync::CancellationToken;
use woodstock::archiving::tar_writer::write_host_tar_archive;
use woodstock::config::{ArchiveFormat, Backup, TarOptions};
use woodstock::FileManifest;

impl Fixture {
    /// Archives `backup`, and lists the entries as `path` or `path -> target`, sorted.
    async fn tar(&self, backup: &Backup) -> Vec<String> {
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
        entries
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
