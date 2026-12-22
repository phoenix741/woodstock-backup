//! Diffs two file manifests into a stream of add/modify/remove journal
//! entries.
//!
//! This is the shared engine behind `ws_console compare` and the
//! incremental `dir` archiving format's "what changed since the last sync"
//! step — both need the exact same add/modify/remove logic, so it lives here
//! once instead of being duplicated between the CLI and the archiving code.

use std::path::Path;

use async_stream::stream;
use futures::{pin_mut, Stream, StreamExt};

use super::{IndexManifest, Manifest};
use crate::utils::restore_metadata::permission_bits;
use crate::{EntryState, EntryType, FileManifest, FileManifestJournalEntry, FileManifestType};

/// One difference between two manifests.
#[derive(Debug, Clone)]
pub(crate) struct ManifestChange {
    pub entry_type: EntryType,
    /// The entry after the change, or the removed one.
    pub manifest: FileManifest,
    /// The entry before a `Modify`.
    pub previous: Option<Box<FileManifest>>,
    /// A `Modify` of the permission bits alone: the content is the same.
    pub permissions_only: bool,
}

impl ManifestChange {
    /// The number of bytes that applying the change has to write.
    pub(crate) fn transfer_size(&self) -> u64 {
        match self.entry_type {
            EntryType::Add | EntryType::Modify if !self.permissions_only => self.manifest.size(),
            _ => 0,
        }
    }
}

impl From<ManifestChange> for FileManifestJournalEntry {
    fn from(change: ManifestChange) -> Self {
        Self {
            manifest: Some(change.manifest),
            entry_type: change.entry_type as i32,

            state: EntryState::Metadata as i32,
            state_messages: Vec::new(),

            xfer_start: 0,
            xfer_calculation: 0,
            xfer_duration: 0,
            xfer_check: 0,
            chunk_sizes: vec![],
            chunk_compressed_sizes: vec![],
            snapshot_result: None,
        }
    }
}

/// The type of an entry, an unknown one being handled as a regular file everywhere.
fn normalized_type(manifest: &FileManifest) -> FileManifestType {
    match manifest.file_mode() {
        FileManifestType::Unknown => FileManifestType::RegularFile,
        file_type => file_type,
    }
}

/// Whether `new` has another content than `old`: data, type or link target.
fn content_differs(old: &FileManifest, new: &FileManifest) -> bool {
    old.hash != new.hash
        || normalized_type(old) != normalized_type(new)
        || (new.file_mode() == FileManifestType::Symlink && old.symlink != new.symlink)
}

/// Whether `new` has permission bits, and others than `old`. A link has none of its own, and
/// neither has an entry that comes from Windows.
fn permissions_differ(old: &FileManifest, new: &FileManifest) -> bool {
    let bits = |manifest: &FileManifest| permission_bits(manifest.mode(), manifest.source_os());
    new.file_mode() != FileManifestType::Symlink && bits(new).is_some() && bits(old) != bits(new)
}

/// Streams the diff between `source` (the "before" state — e.g. a snapshot
/// manifest already synced to a destination) and `target` (the "after" state
/// — e.g. the backup manifest being synced to): `Add`/`Modify` entries carry
/// `target`'s manifest data, `Remove` entries carry `source`'s.
///
/// An entry is a `Modify` when its content, its type, the target of the link
/// or its permission bits differ.
///
/// Takes owned [`Manifest`]s (cheap — just a handful of `PathBuf`s) rather
/// than references, so the returned stream isn't lifetime-bound to the
/// caller's borrows; clone before calling if you need to keep using your own
/// copies afterward.
pub fn generate_compare_stream_from_manifests(
    source: Manifest,
    target: Manifest,
) -> impl Stream<Item = FileManifestJournalEntry> {
    stream!({
        let index = source.load_index().await;
        let changes = compare_index_with_manifest(index, target, |_| false);
        pin_mut!(changes);

        while let Some(change) = changes.next().await {
            yield change.into();
        }
    })
}

/// The engine behind [`generate_compare_stream_from_manifests`], for a caller that already
/// has the "before" state in memory.
///
/// An entry for which `is_outdated` returns `true` is a `Modify` with its content even if
/// both manifests agree on it: the caller knows that `source` does not reflect the reality.
///
/// All the `Remove` come last.
pub(crate) fn compare_index_with_manifest(
    mut source: IndexManifest<FileManifest>,
    target: Manifest,
    is_outdated: impl Fn(&FileManifest) -> bool,
) -> impl Stream<Item = ManifestChange> {
    stream!({
        let stream_target = target.read_manifest_entries();
        pin_mut!(stream_target);

        while let Some(manifest) = stream_target.next().await {
            let (previous, permissions_only) = match source.mark(&manifest.path) {
                None => (None, false),
                Some(entry) => {
                    let permissions_only =
                        !content_differs(&entry.manifest, &manifest) && !is_outdated(&manifest);
                    if permissions_only && !permissions_differ(&entry.manifest, &manifest) {
                        continue;
                    }
                    (Some(Box::new(entry.manifest.clone())), permissions_only)
                }
            };
            yield ManifestChange {
                entry_type: if previous.is_some() {
                    EntryType::Modify
                } else {
                    EntryType::Add
                },
                manifest,
                previous,
                permissions_only,
            };
        }

        for entry in source.walk().filter(|entry| !entry.mark_viewed) {
            yield ManifestChange {
                entry_type: EntryType::Remove,
                manifest: entry.manifest.clone(),
                previous: None,
                permissions_only: false,
            };
        }
    })
}

/// Parses a manifest file path (e.g.
/// `/var/lib/woodstock/hosts/h/<uuid>/%2Fetc.manifest`) into a [`Manifest`].
fn parse_manifest_path(path: &str) -> Manifest {
    let path = Path::new(path);
    Manifest::new(
        path.with_extension("")
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(""),
        path.parent().unwrap_or_else(|| Path::new("")),
    )
}

/// Convenience wrapper for `ws_console compare`: parses two manifest file
/// paths and diffs them. See [`generate_compare_stream_from_manifests`] for
/// the underlying engine.
pub fn generate_compare_stream(
    manifest1: &str,
    manifest2: &str,
) -> impl Stream<Item = FileManifestJournalEntry> {
    let manifest1 = parse_manifest_path(manifest1);
    let manifest2 = parse_manifest_path(manifest2);

    generate_compare_stream_from_manifests(manifest1, manifest2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::save_file;
    use crate::utils::compression::CompressionFormat;
    use crate::{FileManifest, FileManifestStat, FileManifestType, SourceOs};
    use futures::stream;

    fn entry(path: &str, hash: &[u8]) -> FileManifest {
        FileManifest {
            path: path.as_bytes().to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::RegularFile as i32,
                mode: 0o644,
                size: 1,
                ..Default::default()
            }),
            hash: hash.to_vec(),
            ..Default::default()
        }
    }

    async fn write_manifest(
        dir: &std::path::Path,
        name: &str,
        entries: Vec<FileManifest>,
    ) -> Manifest {
        let manifest = Manifest::new(name, dir);
        save_file(
            &manifest.manifest_path,
            stream::iter(entries),
            false,
            CompressionFormat::Zstd,
        )
        .await
        .unwrap();
        manifest
    }

    #[tokio::test]
    async fn diffs_add_modify_remove() {
        let tmp = tempfile::tempdir().unwrap();

        let source = write_manifest(
            tmp.path(),
            "source",
            vec![
                entry("unchanged.txt", b"hash-unchanged"),
                entry("modified.txt", b"hash-old"),
                entry("removed.txt", b"hash-removed"),
            ],
        )
        .await;

        let target = write_manifest(
            tmp.path(),
            "target",
            vec![
                entry("unchanged.txt", b"hash-unchanged"),
                entry("modified.txt", b"hash-new"),
                entry("added.txt", b"hash-added"),
            ],
        )
        .await;

        let diff_stream = generate_compare_stream_from_manifests(source, target);
        pin_mut!(diff_stream);

        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut removed = Vec::new();

        while let Some(journal_entry) = diff_stream.next().await {
            let path = journal_entry
                .manifest
                .as_ref()
                .map(|m| String::from_utf8_lossy(&m.path).to_string())
                .unwrap_or_default();
            match journal_entry.entry_type() {
                EntryType::Add => added.push(path),
                EntryType::Modify => modified.push(path),
                EntryType::Remove => removed.push(path),
                EntryType::SnapshotInfo => {}
            }
        }

        assert_eq!(added, vec!["added.txt".to_string()]);
        assert_eq!(modified, vec!["modified.txt".to_string()]);
        assert_eq!(removed, vec!["removed.txt".to_string()]);
    }

    #[tokio::test]
    async fn no_diff_when_manifests_are_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let entries = vec![entry("a.txt", b"hash-a"), entry("b.txt", b"hash-b")];

        let source = write_manifest(tmp.path(), "source", entries.clone()).await;
        let target = write_manifest(tmp.path(), "target", entries).await;

        let diff_stream = generate_compare_stream_from_manifests(source, target);
        pin_mut!(diff_stream);

        assert!(diff_stream.next().await.is_none());
    }

    fn typed(
        path: &str,
        file_type: FileManifestType,
        mode: u32,
        source_os: SourceOs,
    ) -> FileManifest {
        FileManifest {
            path: path.as_bytes().to_vec(),
            stats: Some(FileManifestStat {
                file_type: file_type as i32,
                mode,
                source_os: source_os as i32,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn link(path: &str, target: &str, mode: u32) -> FileManifest {
        FileManifest {
            symlink: target.as_bytes().to_vec(),
            ..typed(path, FileManifestType::Symlink, mode, SourceOs::Unix)
        }
    }

    /// Every entry of `target` is compared with the one at the same rank in `source`.
    async fn modified(pairs: Vec<(FileManifest, FileManifest)>) -> Vec<String> {
        let tmp = tempfile::tempdir().unwrap();
        let (source, target) = pairs.into_iter().unzip();
        let source = write_manifest(tmp.path(), "source", source).await;
        let target = write_manifest(tmp.path(), "target", target).await;

        generate_compare_stream_from_manifests(source, target)
            .map(|entry| {
                assert_eq!(entry.entry_type(), EntryType::Modify);
                entry.path().display().to_string()
            })
            .collect()
            .await
    }

    #[tokio::test]
    async fn a_change_of_type_target_or_permissions_is_a_modify() {
        use FileManifestType::{Directory, RegularFile, Symlink};
        let unix = |path, file_type, mode| typed(path, file_type, mode, SourceOs::Unix);

        let found = modified(vec![
            (
                unix("type", Directory, 0o755),
                unix("type", RegularFile, 0o755),
            ),
            (
                unix("to-link", Directory, 0o755),
                unix("to-link", Symlink, 0o777),
            ),
            (link("target", "old", 0o777), link("target", "new", 0o777)),
            (
                unix("mode", RegularFile, 0o644),
                unix("mode", RegularFile, 0o600),
            ),
            (
                unix("dir-mode", Directory, 0o755),
                unix("dir-mode", Directory, 0o700),
            ),
        ])
        .await;

        assert_eq!(found, ["type", "to-link", "target", "mode", "dir-mode"]);
    }

    /// The mode of a link is not used, `mode` is not made of permission bits on Windows, and
    /// the older manifests carry the same information in another form.
    #[tokio::test]
    async fn what_cannot_be_applied_is_not_a_modify() {
        use FileManifestType::{RegularFile, Unknown};
        let file = |path, mode, source_os| typed(path, RegularFile, mode, source_os);

        let found = modified(vec![
            (link("link-mode", "x", 0o777), link("link-mode", "x", 0o755)),
            (
                file("attributes", 32, SourceOs::Windows),
                file("attributes", 128, SourceOs::Windows),
            ),
            (
                file("type-bits", 0o100_644, SourceOs::Unix),
                file("type-bits", 0o644, SourceOs::Unspecified),
            ),
            (
                typed("unknown", Unknown, 0o644, SourceOs::Unix),
                file("unknown", 0o644, SourceOs::Unix),
            ),
        ])
        .await;

        assert_eq!(found, [""; 0]);
    }
}
