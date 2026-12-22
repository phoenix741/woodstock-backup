//! Lightweight, archive-oriented filesystem materializer for the incremental
//! `dir` archiving format.
//!
//! What permission bits an entry has, and how xattrs/ACLs are written, comes
//! from [`crate::utils::restore_metadata`], shared with `client-rs`'s
//! `create_file_from_manifest`. For regular files, xattrs/ACLs are attempted
//! best-effort (warned, not fatal, on failure) — not for directories (an
//! xattr needs a descriptor open for writing, which fails with `EISDIR`),
//! symlinks, or special nodes (opening a real FIFO for write-only blocks
//! until a reader connects, with none here to provide one). Ownership (uid/gid) and
//! timestamps are restored by neither side and remain out of scope.
//! `dir`-mode archives are for disaster-recovery-by-hand off a USB/NAS
//! mount, not necessarily a bit-for-bit production restore, so a
//! metadata-restore failure here must never abort materializing the file's
//! actual content. Unix sockets are skipped entirely (`mknod` doesn't
//! support `S_IFSOCK` on Linux, and a socket has no meaningful on-disk
//! content to recreate anyway).
//!
//! Every access goes through a [`ConfinedDir`]: the entries come from an
//! agent, and no link found in the destination may be followed.

use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;

use eyre::Result;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tracing::{debug, warn};

use super::confined_dir::ConfinedDir;
use super::pool_content::{check_pool_content, PoolReadError};
use crate::utils::path::vec_to_path;
use crate::utils::restore_metadata::{acl, permission_bits, xattr};
use crate::{FileManifest, FileManifestType, SourceOs};

/// Materializes one manifest entry at `path` in `root`, creating parent
/// directories as needed and streaming regular-file content from the pool.
/// Whatever is already there under another type is replaced, with its content
/// for a directory — except by a directory, which must be done before its
/// children are written (see `dir_sync`).
///
/// Blocks on the filesystem: run it on a blocking thread.
///
/// # Errors
/// Returns an error if the filesystem entry cannot be created or written, or a
/// [`PoolReadError`] if its content cannot be read.
pub async fn materialize_entry(
    entry: &FileManifest,
    root: &ConfinedDir,
    path: &Path,
    pool_path: &Path,
) -> Result<()> {
    match entry.file_mode() {
        FileManifestType::Directory => {
            root.create_dir_all(path)?;
            // Permissions are deliberately NOT applied here: some captured
            // source directories carry owner-only modes with no execute bit
            // (e.g. `iscsi` node directories at 0o600), and chmod'ing a
            // directory that restrictively before its children are written
            // would lock ourselves out of it. The caller (`dir_sync`) defers
            // this to a bottom-up pass after the whole share is materialized
            // — see `set_directory_permissions`.
        }
        FileManifestType::Symlink => {
            if entry.symlink.is_empty() {
                // Known Windows scanner artifact: unresolved reparse points
                // (e.g. WindowsApps "app execution alias" stubs) are reported
                // as symlinks with no target. There is nothing meaningful to
                // link to, so skip quietly rather than fail the whole sync.
                debug!("Skipping symlink with empty target: {path:?}");
                root.remove(path)?;
                return Ok(());
            }
            root.create_symlink(path, &vec_to_path(&entry.symlink))?;
        }
        FileManifestType::RegularFile | FileManifestType::Unknown => {
            check_pool_content(entry, pool_path)
                .await
                .map_err(PoolReadError::from)?;

            // Content is written to a temp sibling first, then renamed onto
            // `path` — renaming only needs write access to the parent directory, not to
            // `path` itself, so this sidesteps EACCES on a destination stuck at a
            // restrictive mode (e.g. git's real 0o444 loose objects) entirely, and — unlike
            // opening `path` directly with `truncate` — never risks leaving a partially
            // written, truncated file in `path`'s place if the copy fails partway.
            let pending = root.create_file(path)?;
            let mut writer = tokio::fs::File::from_std(pending.file()?);

            let reader = entry.open_from_pool(pool_path);
            tokio::pin!(reader);
            // Not `tokio::io::copy`, which does not say which side has failed.
            loop {
                let content = reader.fill_buf().await.map_err(PoolReadError::from)?;
                let size = content.len();
                if size == 0 {
                    break;
                }
                writer.write_all(content).await?;
                reader.consume(size);
            }
            writer.flush().await?;
            drop(writer);

            // On the open file, before it can be reached under its final name.
            restore_file_metadata(&pending.file()?, path, entry);
            pending.persist()?;
        }
        FileManifestType::Fifo
        | FileManifestType::BlockDevice
        | FileManifestType::CharacterDevice => {
            root.remove(path)?;
            // Unlike every other arm, a failure here is not propagated with
            // `?`: `mknod` for a block/char device needs `CAP_MKNOD`, which
            // an unprivileged worker won't have. A missing device node must
            // degrade the same way `tar_writer`'s equivalent case does — skip
            // this one entry, keep going — not be reported as a failure of an
            // otherwise-successful disaster-recovery copy at every run.
            if let Err(err) = root.create_node(path, entry) {
                warn!("Skipping special node {path:?}: {err}");
                return Ok(());
            }
            set_permissions(entry, root, path)?;
        }
        FileManifestType::Socket => {
            // `mknod(2)` doesn't support `S_IFSOCK` on Linux (returns
            // `EINVAL`), and a socket has no meaningful on-disk content to
            // recreate here anyway — skipped, same choice as `tar_writer`'s
            // archive path.
            debug!("Skipping socket (cannot be recreated via mknod): {path:?}");
            root.remove(path)?;
        }
    }

    Ok(())
}

/// Applies the permission bits, the extended attributes and the ACLs of
/// `entry` to the open file that will become `path`. A failure only ever
/// warns: per the PR #107 review, it's fine for `dir`-mode archiving to end
/// up with degraded metadata fidelity, but it must still *try*, and it must
/// never abort materializing the entry's actual content over metadata that
/// couldn't be applied (e.g. the destination filesystem not supporting xattrs
/// at all).
fn restore_file_metadata(file: &File, path: &Path, entry: &FileManifest) {
    // Before the permission bits, which may forbid writing an attribute.
    if let Err(err) = xattr::restore_xattr_to_file(file, &entry.xattr) {
        warn!("Failed to restore xattr on {path:?}: {err}");
    }
    #[cfg(unix)]
    if let Some(mode) = permission_bits(entry.mode(), entry.source_os()) {
        use std::os::unix::fs::PermissionsExt;

        if let Err(err) = file.set_permissions(std::fs::Permissions::from_mode(mode)) {
            warn!("Failed to set permissions on {path:?}: {err}");
        }
    }
    if let Err(err) = acl::restore_acl_to_file(file, &entry.acl) {
        warn!("Failed to restore acl on {path:?}: {err}");
    }
}

/// Applies only the permission bits of `entry`, already archived at `path`
/// with the right content. Those of a directory are left to
/// [`set_directory_permissions`], and a link or a skipped socket has none.
///
/// # Errors
/// Returns an error if the entry is not there. A filesystem that refuses to
/// change the permissions only causes a warning.
pub fn set_permissions(entry: &FileManifest, root: &ConfinedDir, path: &Path) -> Result<()> {
    if matches!(
        entry.file_mode(),
        FileManifestType::Directory | FileManifestType::Symlink | FileManifestType::Socket
    ) {
        return Ok(());
    }
    let Some(mode) = permission_bits(entry.mode(), entry.source_os()) else {
        return Ok(());
    };
    match root.set_mode(path, mode) {
        // A device that could not be created is not there either.
        Err(err)
            if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
                && entry.is_regular_file() =>
        {
            Err(err.into())
        }
        Err(err) => {
            warn!("Failed to set permissions on {path:?}: {err}");
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// Applies a directory's captured permission bits to `path`, once all of its
/// contents have already been materialized (see `dir_sync::sync_host_dir_archive`,
/// which calls this bottom-up — deepest directories first — after a share's
/// diff has been fully applied).
///
/// Unlike [`set_permissions`], this always keeps the owner's read/write/execute
/// bits regardless of the captured mode: `dir`-mode archives are a
/// disaster-recovery-by-hand copy (see module docs), and a captured mode that
/// happens to omit the owner's execute bit (some real-world directories do,
/// e.g. iscsi node configs) must never lock the archive's own owner out of
/// their own copy. Still subject to the same source/target OS gating as
/// [`set_permissions`] — see [`permission_bits`].
pub fn set_directory_permissions(root: &ConfinedDir, path: &Path, mode: u32, source_os: SourceOs) {
    if let Some(mode) = permission_bits(mode, source_os) {
        if let Err(err) = root.set_mode(path, mode | 0o700) {
            warn!("Failed to set permissions on {path:?}: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileManifestStat;

    /// The archive root in `tmp`, which the entries below are written in.
    fn root(tmp: &tempfile::TempDir) -> ConfinedDir {
        ConfinedDir::create(tmp.path(), "archive").unwrap()
    }

    fn fifo_entry() -> FileManifest {
        FileManifest {
            path: b"fifo".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Fifo as i32,
                mode: 0o644,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn socket_entry() -> FileManifest {
        FileManifest {
            path: b"socket".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Socket as i32,
                mode: 0o755,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// Proves `materialize_entry` now recreates a real FIFO node via `mknod`
    /// (instead of silently dropping it through the old catch-all).
    #[cfg(unix)]
    #[tokio::test]
    async fn materializes_fifo_as_real_fifo_node() {
        use std::os::unix::fs::FileTypeExt;

        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/fifo");
        let pool_path = tmp.path().join("pool");

        materialize_entry(
            &fifo_entry(),
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .unwrap();

        let metadata = tokio::fs::symlink_metadata(&path).await.unwrap();
        assert!(metadata.file_type().is_fifo());
    }

    /// `mknod` for a block/char device needs `CAP_MKNOD`, which the test
    /// runner (like a real unprivileged worker) may not have — proves that
    /// case degrades to a skipped entry rather than aborting the whole sync
    /// with `?`, regardless of whether it happens to succeed here as root.
    #[cfg(unix)]
    #[tokio::test]
    async fn materialize_never_fails_for_a_block_device_regardless_of_privilege() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/block");
        let pool_path = tmp.path().join("pool");

        let entry = FileManifest {
            path: b"block".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::BlockDevice as i32,
                mode: 0o660,
                rdev: (8u64 << 8) | 1u64,
                ..Default::default()
            }),
            ..Default::default()
        };

        let result = materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await;
        assert!(
            result.is_ok(),
            "a permission-denied mknod must be skipped, not abort the sync: {result:?}"
        );
    }

    /// A socket has no on-disk representation `mknod` can recreate — proves
    /// it's skipped cleanly (no error, no file left behind) rather than
    /// attempted and failing.
    #[tokio::test]
    async fn materialize_skips_socket_without_creating_anything() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/socket");
        let pool_path = tmp.path().join("pool");

        materialize_entry(
            &socket_entry(),
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .unwrap();

        assert!(
            tokio::fs::symlink_metadata(&path).await.is_err(),
            "no file should have been created for a socket entry"
        );
    }

    fn regular_file_entry(mode: u32, source_os: SourceOs) -> FileManifest {
        FileManifest {
            path: b"regular".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::RegularFile as i32,
                mode,
                source_os: source_os as i32,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[cfg(unix)]
    fn unix_mode_bits(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    /// Prevents the regression from ever occurring: a Windows-sourced
    /// entry's `mode` is a raw `FILE_ATTRIBUTE_*` bitmask (here
    /// `FILE_ATTRIBUTE_ARCHIVE = 32`, masking to `0o040` — no owner bits at
    /// all), not POSIX bits. Materializing it must NOT chmod the
    /// destination to that garbage value — otherwise a later re-sync's
    /// `OpenOptions::write(true).open()` on the already-existing file fails
    /// `EACCES` forever, exactly as seen in production (`+739 ~0 -19
    /// (skipped 175)`, every skip a failed re-materialization). This only
    /// covers files materialized *after* this fix ships — see
    /// [`re_materializing_an_already_corrupted_file_still_fails`] for the
    /// known limitation on files a pre-fix run already broke.
    #[cfg(unix)]
    #[tokio::test]
    async fn windows_sourced_mode_is_not_applied_on_unix_target() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/regular");
        let pool_path = tmp.path().join("pool");

        let entry = regular_file_entry(32, SourceOs::Windows);
        materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .unwrap();

        let mode = unix_mode_bits(&path);
        assert_ne!(
            mode, 0o040,
            "Windows FILE_ATTRIBUTE_* bits must never be chmod'd onto a Unix target"
        );
        assert_eq!(
            mode & 0o200,
            0o200,
            "owner-write bit must survive, or a later re-sync can never re-open this file for writing"
        );

        // Re-materializing (simulating a re-sync after the source changed)
        // must still succeed, since this file was never corrupted to begin
        // with under the fixed code.
        materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .expect("re-materializing an existing file must not fail with Permission denied");
    }

    /// A destination already stuck at a restrictive mode — whether garbage
    /// left by a pre-fix run's Windows-mode chmod, or (see the sibling test
    /// below) a legitimate real Unix mode — must self-heal instead of
    /// failing `EACCES` forever: `materialize_entry` retries the open after
    /// chmod'ing the file writable once the first attempt hits
    /// `PermissionDenied`, so no manual `chmod -R u+w <dest>` remediation is
    /// needed after this fix ships (unlike before it did).
    ///
    /// Skipped as root: root bypasses the DAC check that makes opening a
    /// `0o040` file for write hit `PermissionDenied` in the first place, so
    /// the retry/unlock path this test exercises never triggers — same as
    /// every other permission-check test in this crate (see `dir_sync.rs`).
    #[cfg(unix)]
    #[tokio::test]
    async fn re_materializing_a_file_stuck_at_a_restrictive_mode_now_succeeds() {
        use std::os::unix::fs::PermissionsExt;

        // SAFETY: geteuid() takes no arguments and has no preconditions.
        if unsafe { libc::geteuid() } == 0 {
            eprintln!("skipping: root bypasses the permission check this test relies on");
            return;
        }

        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/regular");
        let pool_path = tmp.path().join("pool");

        // Simulate a file left behind by a pre-fix run: content exists, but
        // the destination's mode was already corrupted to 0o040 (no owner
        // bits) by the old, unconditional chmod.
        std::fs::write(&path, b"old content").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o040)).unwrap();

        let entry = regular_file_entry(32, SourceOs::Windows);
        materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .expect("a restrictive existing mode must not block re-materializing");

        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"",
            "content must actually have been overwritten, not just the open() call succeeding"
        );
        // source_os is Windows, so restore_permissions skips chmod'ing the
        // final mode — it stays at whatever the retry's temporary unlock set
        // it to, which must at least keep the file writable for the next run.
        assert_eq!(unix_mode_bits(&path) & 0o200, 0o200);
    }

    /// Same self-healing behavior, but for a legitimate real Unix mode that
    /// blocks a rewrite — not a Windows-mode bug artifact. Git leaves its
    /// loose objects and packs at `0o444` (read-only, no owner-write); a
    /// `dir`-archive destination mirroring a git bare repo hits the exact
    /// same `EACCES`-on-reopen wall as the Windows case, purely from a
    /// correct, intentional source permission (this is the `server-ovh-6`
    /// production incident: a Linux host, `source_os` already correctly
    /// `Unix`, failing on `.git/objects/**`).
    #[cfg(unix)]
    #[tokio::test]
    async fn re_materializing_a_file_at_a_legitimate_readonly_unix_mode_now_succeeds() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/regular");
        let pool_path = tmp.path().join("pool");

        std::fs::write(&path, b"old git object content").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();

        let entry = regular_file_entry(0o444, SourceOs::Unix);
        materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .expect("a legitimate real-Unix restrictive mode must not block re-materializing");

        assert_eq!(std::fs::read(&path).unwrap(), b"");
        // source_os is Unix, so restore_permissions re-applies the real
        // final mode afterward — the file must end up back at 0o444, not
        // stuck at the retry's temporary 0o600 unlock.
        assert_eq!(unix_mode_bits(&path), 0o444);
    }

    /// Regression: a copy that fails partway through must leave the destination's original
    /// content untouched, not a truncated/partial file — the whole point of the
    /// temp-write-then-rename pattern in the `RegularFile` arm.
    #[tokio::test]
    async fn failed_copy_does_not_touch_existing_destination_content() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/regular");
        let pool_path = tmp.path().join("pool");

        std::fs::write(&path, b"original content must survive").unwrap();

        let mut entry = regular_file_entry(0o644, SourceOs::Unix);
        // References a chunk that doesn't exist anywhere under `pool_path` — the pool
        // directory isn't even created — forcing `open_from_pool`'s reader to error out
        // partway through the copy.
        entry.chunks = vec![vec![0xAB; 32]];

        let result = materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await;
        assert!(
            result.is_err(),
            "a missing pool chunk must surface as an error"
        );

        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"original content must survive",
            "a failed copy must not truncate or otherwise modify the existing destination file"
        );

        let leftover_temp_files: Vec<_> = std::fs::read_dir(tmp.path().join("archive"))
            .unwrap()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(
            leftover_temp_files.is_empty(),
            "the temp file must be cleaned up on failure, not left behind"
        );
    }

    /// Non-regression: a Unix-sourced entry's captured mode is still applied
    /// as before.
    #[cfg(unix)]
    #[tokio::test]
    async fn unix_sourced_mode_is_still_applied_on_unix_target() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/regular");
        let pool_path = tmp.path().join("pool");

        let entry = regular_file_entry(0o600, SourceOs::Unix);
        materialize_entry(
            &entry,
            &root,
            Path::new(path.file_name().unwrap()),
            &pool_path,
        )
        .await
        .unwrap();

        assert_eq!(unix_mode_bits(&path), 0o600);
    }

    /// A Windows-sourced directory's captured `FILE_ATTRIBUTE_*` bits must
    /// not be chmod'd onto the destination directory either.
    #[cfg(unix)]
    #[tokio::test]
    async fn windows_sourced_directory_permission_is_not_applied_on_unix_target() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let path = tmp.path().join("archive/dir");
        std::fs::create_dir_all(&path).unwrap();
        let before = unix_mode_bits(&path);

        set_directory_permissions(&root, Path::new("dir"), 32, SourceOs::Windows);

        assert_eq!(
            unix_mode_bits(&path),
            before,
            "a Windows-sourced directory mode must not be chmod'd onto a Unix target"
        );
    }
}
