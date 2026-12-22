//! What a directory mirror looks like on disk after each run, and that nothing below its
//! destination, nor any manifest, can make a run touch something out of it.

#![cfg(unix)]

mod common;

use std::os::unix::fs::{symlink as fs_symlink, FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};

use common::{dir, entry, symlink, tree, with_mode, Fixture, HOST, SHARE};
use futures::StreamExt;
use tokio_util::sync::CancellationToken;
use woodstock::archiving::dir_sync::{
    archive_manifest, diff_host_dir_archive, dir_diff_total_size, sync_host_dir_archive,
    DirSyncOutput,
};
use woodstock::config::Backup;
use woodstock::{ArchiveErrorType, ArchiveHostFailure, EntryType, FileManifest, FileManifestType};

impl Fixture {
    async fn sync(&self, backup: &Backup) -> DirSyncOutput {
        sync_host_dir_archive(
            &self.backups,
            self.pool_path(),
            HOST,
            backup,
            &self.destination(),
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap()
    }

    async fn archive(&self, entries: Vec<FileManifest>) -> DirSyncOutput {
        let backup = self.backup(entries).await;
        self.sync(&backup).await
    }

    /// Runs, then checks that running again on the same backup finds nothing to do.
    async fn archive_and_settle(&self, entries: Vec<FileManifest>) -> DirSyncOutput {
        let backup = self.backup(entries).await;
        let output = self.sync(&backup).await;
        assert_eq!(output.skipped.total(), 0, "{output:?}");
        let again = self.sync(&backup).await;
        assert_eq!(counts(&again), (0, 0, 0, 0), "a second run changes nothing");
        output
    }

    fn mirror(&self) -> PathBuf {
        self.destination().join(HOST).join("share")
    }

    /// What the archive manifest says is in the mirror.
    async fn archived_paths(&self) -> Vec<String> {
        let manifest = archive_manifest(&self.destination().join(HOST), SHARE);
        let mut paths: Vec<_> = manifest
            .read_manifest_entries()
            .map(|entry| entry.path().display().to_string())
            .collect()
            .await;
        paths.sort();
        paths
    }

    fn assert_outside_untouched(&self) {
        assert_eq!(tree(&self.outside()), ["witness f:untouched"]);
        assert_eq!(mode(&self.outside()), 0o755);
        assert_eq!(mode(&self.outside().join("witness")), 0o644);
    }
}

fn counts(output: &DirSyncOutput) -> (usize, usize, usize, u64) {
    (
        output.added,
        output.modified,
        output.removed,
        output.skipped.total(),
    )
}

fn failure(output: DirSyncOutput) -> ArchiveHostFailure {
    ArchiveHostFailure::from_skipped(HOST, output.skipped, output.entries_total).unwrap()
}

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .unwrap()
        .permissions()
        .mode()
        & 0o777
}

/// Replaces whatever is at `path` with a link.
fn plant_link(target: &Path, path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => std::fs::remove_dir_all(path).unwrap(),
        Ok(_) => std::fs::remove_file(path).unwrap(),
        Err(_) => {}
    }
    fs_symlink(target, path).unwrap();
}

#[tokio::test]
async fn a_broken_link_becomes_a_directory_with_content() {
    let host = Fixture::new();
    host.archive_and_settle(vec![symlink("skill", "../missing")])
        .await;

    let file = host.file("skill/LICENSE", b"MIT").await;
    let output = host.archive_and_settle(vec![dir("skill"), file]).await;

    assert_eq!(counts(&output), (1, 1, 0, 0));
    assert_eq!(tree(&host.mirror()), ["skill d", "skill/LICENSE f:MIT"]);
}

#[tokio::test]
async fn a_directory_with_content_becomes_a_link() {
    let host = Fixture::new();
    let file = host.file("skill/deep/LICENSE", b"MIT").await;
    host.archive_and_settle(vec![dir("skill"), dir("skill/deep"), file])
        .await;

    let output = host
        .archive_and_settle(vec![symlink("skill", "../elsewhere")])
        .await;

    assert_eq!(counts(&output), (0, 1, 2, 0));
    assert_eq!(tree(&host.mirror()), ["skill l:../elsewhere"]);
}

#[tokio::test]
async fn a_changed_link_target_is_applied() {
    let host = Fixture::new();
    host.archive_and_settle(vec![symlink("current", "v1")])
        .await;

    let output = host
        .archive_and_settle(vec![symlink("current", "v2")])
        .await;

    assert_eq!(counts(&output), (0, 1, 0, 0));
    assert_eq!(tree(&host.mirror()), ["current l:v2"]);
}

#[tokio::test]
async fn a_file_and_the_other_types_replace_each_other() {
    let host = Fixture::new();
    let file = host.file("x", b"file").await;
    let child = host.file("x/child", b"child").await;
    let fifo = entry("x", FileManifestType::Fifo, 0o644);

    for (entries, expected) in [
        (vec![file.clone()], vec!["x f:file"]),
        (
            vec![dir("x"), child.clone()],
            vec!["x d", "x/child f:child"],
        ),
        (vec![file.clone()], vec!["x f:file"]),
        (vec![symlink("x", "y")], vec!["x l:y"]),
        (vec![file.clone()], vec!["x f:file"]),
        (vec![fifo.clone()], vec!["x special"]),
        (vec![dir("x"), child], vec!["x d", "x/child f:child"]),
        (vec![fifo], vec!["x special"]),
        (vec![symlink("x", "y")], vec!["x l:y"]),
    ] {
        host.archive_and_settle(entries).await;
        assert_eq!(tree(&host.mirror()), expected);
    }
    host.archive(vec![entry("x", FileManifestType::Fifo, 0o644)])
        .await;
    let kind = std::fs::symlink_metadata(host.mirror().join("x")).unwrap();
    assert!(kind.file_type().is_fifo());
}

/// A manifest does not have to list every directory: the link is then removed, not modified.
#[tokio::test]
async fn a_link_becomes_a_directory_that_the_manifest_does_not_list() {
    let host = Fixture::new();
    host.archive_and_settle(vec![symlink("a", "../missing")])
        .await;

    let file = host.file("a/file", b"content").await;
    host.archive_and_settle(vec![file]).await;

    assert_eq!(tree(&host.mirror()), ["a d", "a/file f:content"]);
}

#[tokio::test]
async fn a_permission_change_alone_does_not_read_the_pool() {
    let host = Fixture::new();
    let file = host.file("dir/file", b"content").await;
    host.archive_and_settle(vec![dir("dir"), file.clone()])
        .await;

    std::fs::remove_dir_all(host.pool_path()).unwrap();
    let backup = host
        .backup(vec![with_mode(dir("dir"), 0o700), with_mode(file, 0o600)])
        .await;
    let size = dir_diff_total_size(&host.backups, HOST, &backup, &host.destination())
        .await
        .unwrap();
    let output = host.sync(&backup).await;

    assert_eq!(size, 0, "nothing to transfer");
    assert_eq!(counts(&output), (0, 2, 0, 0));
    assert_eq!(mode(&host.mirror().join("dir")), 0o700);
    assert_eq!(mode(&host.mirror().join("dir/file")), 0o600);
    assert_eq!(tree(&host.mirror()), ["dir d", "dir/file f:content"]);
    assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0));
}

#[tokio::test]
async fn the_owner_keeps_access_to_a_directory_whose_mode_changes() {
    let host = Fixture::new();
    host.archive_and_settle(vec![dir("dir")]).await;
    host.archive_and_settle(vec![with_mode(dir("dir"), 0o040)])
        .await;
    assert_eq!(mode(&host.mirror().join("dir")), 0o740);
}

#[tokio::test]
async fn a_link_to_an_existing_directory_becomes_a_directory_with_content() {
    let host = Fixture::new();
    host.archive_and_settle(vec![symlink("dir", host.outside())])
        .await;

    let file = host.file("dir/file", b"content").await;
    let entries = vec![with_mode(dir("dir"), 0o700), file];
    host.archive_and_settle(entries).await;

    host.assert_outside_untouched();
    assert_eq!(tree(&host.mirror()), ["dir d", "dir/file f:content"]);
}

#[tokio::test]
async fn an_entry_below_a_link_of_the_same_manifest_is_refused() {
    let host = Fixture::new();
    let outside = host.outside();
    let entries = vec![
        host.file("link/before", b"evil").await,
        symlink("link", &outside),
        dir("link/dir"),
        host.file("link/file", b"evil").await,
        host.file("link/sub/file", b"evil").await,
        symlink("link/other", "target"),
        host.file("legit", b"content").await,
    ];

    let output = host.archive(entries).await;

    host.assert_outside_untouched();
    assert_eq!(counts(&output), (2, 0, 0, 5));
    let expected = [
        "legit f:content".to_string(),
        format!("link l:{}", outside.display()),
    ];
    assert_eq!(tree(&host.mirror()), expected);
}

#[tokio::test]
async fn an_absolute_path_or_a_parent_component_is_refused() {
    let host = Fixture::new();
    let outside = host.outside();
    let absolute = outside.join("absolute").display().to_string();
    let entries = vec![
        host.file(&absolute, b"evil").await,
        dir(&outside.join("dir").display().to_string()),
        host.file("../../../outside/parent", b"evil").await,
        host.file("a/../../../../outside/nested", b"evil").await,
        host.file("..\\..\\..\\outside\\backslash", b"evil").await,
        symlink("../../../outside/link", "target"),
        dir(".."),
        host.file("legit", b"content").await,
    ];
    let backup = host.backup(entries).await;

    for expected in [(1, 0, 0, 7), (0, 0, 0, 7)] {
        let output = host.sync(&backup).await;
        host.assert_outside_untouched();
        assert_eq!(counts(&output), expected);
        assert_eq!(tree(&host.mirror()), ["legit f:content"]);
    }
}

/// Archives written before the paths were checked may list such entries as archived.
#[tokio::test]
async fn an_entry_archived_out_of_the_destination_is_never_removed() {
    let host = Fixture::new();
    let outside = host.outside();
    let backup = host.backup(vec![]).await;
    let archive_manifest = archive_manifest(&host.destination().join(HOST), SHARE);
    let archived = vec![
        host.file("../../../outside/witness", b"untouched").await,
        host.file(&outside.join("witness").display().to_string(), b"untouched")
            .await,
        dir("../../../outside"),
    ];
    woodstock::proto::save_file(
        &archive_manifest.manifest_path,
        futures::stream::iter(archived),
        true,
        woodstock::utils::compression::CompressionFormat::Zstd,
    )
    .await
    .unwrap();

    assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 3));
    host.assert_outside_untouched();
    assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0));
}

#[tokio::test]
async fn a_path_with_empty_or_current_components_stays_in_place() {
    let host = Fixture::new();
    let file = host.file("./a//./b", b"content").await;
    host.archive_and_settle(vec![file]).await;
    assert_eq!(tree(&host.mirror()), ["a d", "a/b f:content"]);
}

#[tokio::test]
async fn a_link_keeps_an_absolute_or_parent_target_as_is() {
    let host = Fixture::new();
    let outside = host.outside();
    host.archive_and_settle(vec![
        symlink("absolute", &outside),
        symlink("relative", "../../../outside"),
        symlink("dangling", "/nowhere/../x"),
    ])
    .await;

    host.assert_outside_untouched();
    let expected = [
        format!("absolute l:{}", outside.display()),
        "dangling l:/nowhere/../x".to_string(),
        "relative l:../../../outside".to_string(),
    ];
    assert_eq!(tree(&host.mirror()), expected);
}

#[tokio::test]
async fn the_destination_itself_may_be_a_link() {
    let host = Fixture::new();
    let disk = host.tmp.path().join("disk");
    std::fs::create_dir(&disk).unwrap();
    fs_symlink(&disk, host.destination()).unwrap();

    let file = host.file("dir/file", b"content").await;
    host.archive_and_settle(vec![dir("dir"), file]).await;

    let expected = ["dir d", "dir/file f:content"];
    assert_eq!(tree(&disk.join(HOST).join("share")), expected);
}

/// A link found on the disk where the manifests both have a directory: on the parent, then on
/// an intermediate parent. What is below it fails, and nothing out of the archive changes.
#[tokio::test]
async fn nothing_goes_through_a_link_found_in_the_archive() {
    for planted in ["a", "a/b"] {
        let host = Fixture::new();
        let outside = host.outside();
        std::fs::create_dir_all(outside.join("b")).unwrap();
        for path in ["b/removed", "removed", "b/chmod", "chmod"] {
            std::fs::write(outside.join(path), b"theirs").unwrap();
        }
        let modes = || ["", "b", "b/chmod", "chmod"].map(|path| mode(&outside.join(path)));
        let before = (tree(&outside), modes());

        let old = vec![
            dir("a"),
            dir("a/b"),
            host.file("a/b/kept", b"kept").await,
            host.file("a/b/removed", b"old").await,
            host.file("a/b/chmod", b"chmod").await,
        ];
        host.archive(old.clone()).await;
        plant_link(&outside, &host.mirror().join(planted));

        let new = vec![
            with_mode(dir("a"), 0o700),
            with_mode(dir("a/b"), 0o700),
            old[2].clone(),
            with_mode(old[4].clone(), 0o600),
            host.file("a/b/created", b"new").await,
        ];
        let backup = host.backup(new).await;
        for _ in 0..2 {
            let output = host.sync(&backup).await;
            assert_eq!(
                output.skipped.total(),
                2,
                "chmod and created, link on {planted}"
            );
            assert_eq!((tree(&outside), modes()), before, "link on {planted}");
        }
        let link = std::fs::read_link(host.mirror().join(planted)).unwrap();
        assert_eq!(link, outside, "link on {planted}");
    }
}

/// The directory is in place, but the run could not copy its content.
#[tokio::test]
async fn a_replacement_without_its_content_is_finished_by_the_next_run() {
    let host = Fixture::new();
    host.archive_and_settle(vec![symlink("dir", "../missing")])
        .await;
    let file = host.file("dir/file", b"content").await;
    let backup = host.backup(vec![dir("dir"), file]).await;

    let hidden = host.tmp.path().join("hidden-pool");
    std::fs::rename(host.pool_path(), &hidden).unwrap();
    assert_eq!(host.sync(&backup).await.skipped.total(), 1);
    std::fs::rename(&hidden, host.pool_path()).unwrap();

    assert_eq!(counts(&host.sync(&backup).await), (1, 0, 0, 0));
    assert_eq!(tree(&host.mirror()), ["dir d", "dir/file f:content"]);
}

/// The link cannot be replaced, and the manifest does not list the directory: the link must
/// not be forgotten, or no later run would replace it.
#[tokio::test]
async fn a_link_that_could_not_be_replaced_is_replaced_by_a_later_run() {
    // SAFETY: geteuid() takes no arguments and has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return; // root ignores the permissions this test relies on
    }
    let host = Fixture::new();
    host.archive_and_settle(vec![dir("a"), symlink("a/b", "../missing")])
        .await;
    let file = host.file("a/b/file", b"content").await;
    let backup = host.backup(vec![dir("a"), file]).await;

    let parent = host.mirror().join("a");
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(host.sync(&backup).await.skipped.total(), 1);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(counts(&host.sync(&backup).await), (1, 0, 0, 0));
    assert_eq!(tree(&host.mirror()), ["a d", "a/b d", "a/b/file f:content"]);
    assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0));
}

/// `/` was archived with a link at `home`, before `/home` became a share.
#[tokio::test]
async fn a_new_share_replaces_the_link_that_another_one_had_at_its_root() {
    for order in [["/", "/home"], ["/home", "/"]] {
        let host = Fixture::new();
        let backup = host
            .backup_shares(vec![("/", vec![symlink("home", host.outside())])])
            .await;
        assert_eq!(host.sync(&backup).await.skipped.total(), 0);

        let mut shares = Vec::new();
        for share in order {
            let entries = match share {
                "/" => vec![dir("etc")],
                _ => vec![host.file("file", b"content").await],
            };
            shares.push((share, entries));
        }
        let backup = host.backup_shares(shares).await;

        assert_eq!(host.sync(&backup).await.skipped.total(), 0, "{order:?}");
        host.assert_outside_untouched();
        let home = host.destination().join(HOST).join("home");
        assert_eq!(tree(&home), ["file f:content"], "{order:?}");
        assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0), "{order:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_replaced_parent_is_ready_before_its_many_children() {
    const PARENTS: usize = 8;
    const CHILDREN: usize = 60;

    let host = Fixture::new();
    let outside = host.outside();
    let name = |parent: usize| format!("parent-{parent}");
    host.archive_and_settle((0..PARENTS).map(|p| symlink(&name(p), &outside)).collect())
        .await;

    // Children first: the order of a manifest is not guaranteed.
    let mut entries = Vec::new();
    for parent in 0..PARENTS {
        for child in 0..CHILDREN {
            let path = format!("{}/sub/{child}", name(parent));
            entries.push(host.file(&path, path.as_bytes()).await);
        }
        entries.push(dir(&format!("{}/sub", name(parent))));
        entries.push(dir(&name(parent)));
    }
    let output = host.archive_and_settle(entries).await;

    host.assert_outside_untouched();
    assert_eq!(
        counts(&output),
        (PARENTS * (CHILDREN + 1), PARENTS, 0, 0),
        "{output:?}"
    );
    assert_eq!(tree(&host.mirror()).len(), PARENTS * (CHILDREN + 2));

    // And back: a whole tree replaced by a link while its children are removed.
    let output = host
        .archive_and_settle((0..PARENTS).map(|p| symlink(&name(p), &outside)).collect())
        .await;
    host.assert_outside_untouched();
    assert_eq!(
        counts(&output),
        (0, PARENTS, PARENTS * (CHILDREN + 1), 0),
        "{output:?}"
    );
}

/// `/` and `/home` are written in the same tree: a link of the first must not divert the
/// second.
#[tokio::test]
async fn a_share_does_not_divert_another_one() {
    let host = Fixture::new();
    let outside = host.outside();
    let home = vec![host.file("file", b"content").await];
    for order in [["/", "/home"], ["/home", "/"]] {
        let shares = order.map(|share| {
            let entries = match share {
                "/" => vec![symlink("home", &outside), dir("etc")],
                _ => home.clone(),
            };
            (share, entries)
        });
        let backup = host.backup_shares(shares.to_vec()).await;
        let output = host.sync(&backup).await;

        assert_eq!(output.skipped.total(), 1);
        host.assert_outside_untouched();
        let root = host.destination().join(HOST);
        assert_eq!(tree(&root.join("home")), ["file f:content"]);
        assert!(root.join("etc").is_dir());
    }
}

/// What is below the root of `/home` belongs to `/home`: `/` does not write it, even when
/// the two shares disagree, whichever of them comes first.
#[tokio::test]
async fn a_nested_share_owns_what_is_below_its_root() {
    for order in [["/", "/home"], ["/home", "/"]] {
        let host = Fixture::new();
        let outside = host.outside();
        let in_home = vec![dir("x"), host.file("x/file", b"content").await, dir("user")];
        let in_root = vec![
            dir("etc"),
            dir("home"),
            symlink("home/x", &outside),
            // Excluded from `/home`: written by `/`, nobody would ever remove it.
            host.file("home/user/excluded", b"excluded").await,
        ];
        let shares = order.map(|share| match share {
            "/" => (share, in_root.clone()),
            _ => (share, in_home.clone()),
        });
        let backup = host.backup_shares(shares.to_vec()).await;
        let root = host.destination().join(HOST);

        let planned = diff_host_dir_archive(&host.backups, HOST, &backup, &host.destination())
            .await
            .unwrap();
        assert_eq!(planned.len(), 5, "{order:?}: {planned:?}");

        assert_eq!(counts(&host.sync(&backup).await), (5, 0, 0, 0), "{order:?}");
        assert_eq!(
            tree(&root.join("home")),
            ["user d", "x d", "x/file f:content"],
            "{order:?}"
        );
        assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0), "{order:?}");

        // `/home` is no longer a share: `/` writes what it had left to it.
        let backup = host.backup_shares(vec![("/", in_root)]).await;
        assert_eq!(counts(&host.sync(&backup).await), (2, 0, 0, 0), "{order:?}");
        assert_eq!(
            tree(&root.join("home")),
            [
                "user d".to_string(),
                "user/excluded f:excluded".to_string(),
                format!("x l:{}", outside.display()),
            ],
            "{order:?}"
        );
        host.assert_outside_untouched();
    }
}

/// The share `/` is written beside the archive manifests of the host.
#[tokio::test]
async fn a_share_does_not_replace_an_archive_manifest() {
    let host = Fixture::new();
    let outside = host.outside();
    let entries = vec![
        entry("%2F.manifest", FileManifestType::Fifo, 0o644),
        symlink("%2Fhome.manifest", outside.join("witness")),
        dir("etc"),
    ];
    let backup = host
        .backup_shares(vec![("/", entries), ("/home", vec![dir("user")])])
        .await;

    assert_eq!(counts(&host.sync(&backup).await), (2, 0, 0, 2));
    assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 2));
    host.assert_outside_untouched();
}

#[tokio::test]
async fn a_dry_run_reports_what_a_run_applies() {
    let host = Fixture::new();
    let file = host.file("file", b"content").await;
    let old = vec![dir("a"), symlink("b", "old"), dir("c"), file.clone()];
    host.archive(old).await;
    let new = vec![
        symlink("a", "target"),
        symlink("b", "new"),
        with_mode(dir("c"), 0o700),
        file,
        dir("../escape"),
    ];
    let backup = host.backup(new).await;

    let planned = diff_host_dir_archive(&host.backups, HOST, &backup, &host.destination())
        .await
        .unwrap();
    let mut paths: Vec<_> = planned
        .iter()
        .map(|entry| (entry.entry_type(), entry.path().display().to_string()))
        .collect();
    paths.sort_by(|a, b| a.1.cmp(&b.1));

    let modified = |path: &str| (EntryType::Modify, path.to_string());
    assert_eq!(paths, [modified("a"), modified("b"), modified("c")]);
}

/// A name as long as the filesystem allows, not valid UTF-8.
#[tokio::test]
async fn a_long_name_that_is_not_utf8_is_archived() {
    use std::os::unix::ffi::OsStrExt;

    let host = Fixture::new();
    let mut name = vec![b'x'; 250];
    name[0] = 0xff;
    let mut file = host.file("placeholder", b"content").await;
    file.path.clone_from(&name);
    host.archive_and_settle(vec![file]).await;

    let path = host.mirror().join(std::ffi::OsStr::from_bytes(&name));
    assert_eq!(std::fs::read(path).unwrap(), b"content");
}

/// The same `NotFound` is not the same problem on each side.
#[tokio::test]
async fn a_lost_content_and_a_missing_destination_file_are_told_apart() {
    let host = Fixture::new();
    let kept = host.file("kept", b"content").await;
    let deleted = host.file("deleted", b"content").await;
    host.archive_and_settle(vec![kept.clone(), deleted.clone()])
        .await;
    // The regular files are not looked at by a run, so only the change of permissions fails.
    std::fs::remove_file(host.mirror().join("deleted")).unwrap();

    let mut lost = host.file("lost", b"content").await;
    lost.chunks = vec![vec![0xAA; 32]];
    lost.hash = vec![0xAA; 32];
    let mut never_stored = host.file("never-stored", b"other content").await;
    never_stored.chunks.push(Vec::new());
    let output = host
        .archive(vec![kept, with_mode(deleted, 0o600), lost, never_stored])
        .await;

    let failure = failure(output);
    assert_eq!(failure.message, "3 of 4 entries skipped");
    let groups: Vec<_> = failure
        .skipped
        .iter()
        .map(|group| (group.error_type(), group.count))
        .collect();
    assert_eq!(
        groups,
        [
            (ArchiveErrorType::PoolUnreadable, 2),
            (ArchiveErrorType::NotFound, 1)
        ]
    );
    assert_eq!(failure.skipped[1].examples[0].path, "share/deleted");
    assert_eq!(tree(&host.mirror()), ["kept f:content"]);
}

#[tokio::test]
async fn a_refused_entry_is_reported_with_its_reason() {
    let host = Fixture::new();
    let evil = host.file("/etc/passwd", b"evil").await;
    let failure = failure(host.archive(vec![evil]).await);

    let group = &failure.skipped[0];
    assert_eq!(group.error_type(), ArchiveErrorType::Other);
    assert_eq!(group.examples[0].path, "share//etc/passwd");
    assert_eq!(group.examples[0].message, "refused, the path is absolute");
}

/// An unreadable manifest is not an empty backup.
#[tokio::test]
async fn an_unreadable_manifest_fails_the_host_and_removes_nothing() {
    let host = Fixture::new();
    let file = host.file("file", b"content").await;
    host.archive_and_settle(vec![file.clone()]).await;

    let backup = host.backup(vec![file]).await;
    let manifest = host.backups.get_manifest(HOST, backup.id, SHARE);
    std::fs::remove_file(&manifest.manifest_path).unwrap();
    let error = sync_host_dir_archive(
        &host.backups,
        host.pool_path(),
        HOST,
        &backup,
        &host.destination(),
        None,
        CancellationToken::new(),
    )
    .await
    .unwrap_err();

    assert!(format!("{error:#}").starts_with("Cannot read the manifest of the share /share: "));
    assert_eq!(tree(&host.mirror()), ["file f:content"]);
}

/// A regular file whose content cannot be read from the pool.
fn unreadable(path: &str) -> FileManifest {
    let mut entry = entry(path, FileManifestType::RegularFile, 0o644);
    entry.chunks = vec![vec![0xAB; 32]];
    entry.hash = vec![0xAB; 32];
    entry
}

/// The old version stays on the disk: its place must not be forgotten.
#[tokio::test]
async fn what_a_failed_change_leaves_on_the_disk_is_removed_with_its_entry() {
    let host = Fixture::new();
    let old_file = host.file("x", b"old").await;
    let old_child = host.file("x/child", b"old").await;

    for (old, left) in [
        (vec![old_file], vec!["x f:old"]),
        (vec![symlink("x", "target")], vec!["x l:target"]),
        (vec![dir("x"), old_child], vec!["x d"]),
    ] {
        host.archive_and_settle(old).await;

        let failing = host.backup(vec![unreadable("x")]).await;
        for _ in 0..2 {
            assert_eq!(
                host.sync(&failing).await.skipped.total(),
                1,
                "retried by each run"
            );
            assert_eq!(tree(&host.mirror()), left);
            assert_eq!(host.archived_paths().await, ["x"]);
        }

        let gone = host.archive_and_settle(vec![]).await;
        assert_eq!(gone.removed, 1);
        assert_eq!(tree(&host.mirror()), [""; 0], "{left:?} is orphaned");
    }
}

#[tokio::test]
async fn a_failed_change_is_applied_once_its_content_is_readable() {
    let host = Fixture::new();
    let old = host.file("file", b"old").await;
    host.archive_and_settle(vec![old]).await;

    let new = host.file("file", b"new").await;
    let mut broken = unreadable("file");
    broken.hash.clone_from(&new.hash);
    assert_eq!(host.archive(vec![broken]).await.skipped.total(), 1);

    let output = host.archive_and_settle(vec![new]).await;
    assert_eq!(counts(&output), (0, 1, 0, 0));
    assert_eq!(tree(&host.mirror()), ["file f:new"]);
}

/// The permissions alone cannot be applied to a file that someone deleted: it is copied again.
#[tokio::test]
async fn a_failed_change_of_a_file_missing_from_the_disk_is_not_kept() {
    let host = Fixture::new();
    let file = host.file("file", b"content").await;
    host.archive_and_settle(vec![file.clone()]).await;
    std::fs::remove_file(host.mirror().join("file")).unwrap();

    let backup = host.backup(vec![with_mode(file, 0o600)]).await;
    assert_eq!(host.sync(&backup).await.skipped.total(), 1);
    assert_eq!(host.archived_paths().await, [""; 0]);

    assert_eq!(counts(&host.sync(&backup).await), (1, 0, 0, 0));
    assert_eq!(tree(&host.mirror()), ["file f:content"]);
}

/// A file that has entries below it is refused, while the directory it was stays in use.
#[tokio::test]
async fn a_directory_kept_by_a_refused_change_is_removed_with_its_entry() {
    let host = Fixture::new();
    let child = host.file("x/child", b"child").await;
    host.archive_and_settle(vec![dir("x"), child.clone()]).await;

    let file = host.file("x", b"file").await;
    assert_eq!(host.archive(vec![file, child]).await.skipped.total(), 1);
    assert_eq!(tree(&host.mirror()), ["x d", "x/child f:child"]);

    host.archive_and_settle(vec![]).await;
    assert_eq!(tree(&host.mirror()), [""; 0]);
}

/// `/home` was archived as a part of `/`, then excluded from it as a share of its own.
#[tokio::test]
async fn a_share_does_not_remove_the_files_of_a_deeper_one() {
    for home_already_archived in [false, true] {
        for order in [["/", "/home"], ["/home", "/"]] {
            let host = Fixture::new();
            let user = vec![dir("user"), host.file("user/a", b"content").await];
            let etc = host.file("etc/hosts", b"hosts").await;
            let mut whole = vec![
                dir("home"),
                dir("home/user"),
                host.file("home/user/a", b"content").await,
                etc.clone(),
            ];
            whole.push(host.file("homework", b"old").await);

            let mut shares = vec![("/", whole)];
            if home_already_archived {
                shares.push(("/home", user.clone()));
            }
            let backup = host.backup_shares(shares).await;
            assert_eq!(host.sync(&backup).await.skipped.total(), 0);

            let shares = order.map(|share| match share {
                "/" => (share, vec![etc.clone()]),
                _ => (share, user.clone()),
            });
            let backup = host.backup_shares(shares.to_vec()).await;
            let planned = diff_host_dir_archive(&host.backups, HOST, &backup, &host.destination())
                .await
                .unwrap();
            let removed: Vec<_> = planned
                .iter()
                .filter(|entry| entry.entry_type() == EntryType::Remove)
                .map(|entry| entry.path().display().to_string())
                .collect();
            assert_eq!(removed, ["homework"], "{order:?} {home_already_archived}");

            let output = host.sync(&backup).await;
            assert_eq!((output.removed, output.skipped.total()), (1, 0));
            let root = host.destination().join(HOST);
            let expected = ["user d", "user/a f:content"];
            assert_eq!(
                tree(&root.join("home")),
                expected,
                "{order:?} {home_already_archived}"
            );
            assert!(!root.join("homework").exists());
            assert_eq!(counts(&host.sync(&backup).await), (0, 0, 0, 0));

            // From now on `/home` removes its own files.
            let backup = host
                .backup_shares(vec![("/", vec![etc]), ("/home", vec![dir("user")])])
                .await;
            assert_eq!(counts(&host.sync(&backup).await), (0, 0, 1, 0));
            assert_eq!(tree(&root.join("home")), ["user d"]);
        }
    }
}
