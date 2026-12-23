//! What a run of a directory mirror has to know about a share before writing anything: which
//! entries are refused, and where a directory has to be.
//!
//! It comes from the manifests alone. The archive manifest is trusted to describe the disk:
//! nothing here looks for the changes made to the archive by something else than a run.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use eyre::{eyre, Result, WrapErr};
use futures::StreamExt;
use tokio_util::sync::CancellationToken;
use tracing::warn;

use super::confined_dir::{ConfinedDir, OnDisk};
use super::dir_sync::archive_manifest;
use crate::manifest::{IndexManifest, Manifest, ManifestGuard};
use crate::proto::ProtobufReader;
use crate::utils::path::{safe_share_prefix, vec_to_path};
use crate::{FileManifest, FileManifestType};

/// Paths are relative to the directory of the host.
#[derive(Debug, Default)]
pub(super) struct MirrorLayout {
    guard: ManifestGuard,
    share_root: PathBuf,
    /// The roots of the other shares placed below this one, like `/home` for `/`. What is
    /// below them belongs to these shares: this one neither writes nor removes it.
    deeper_roots: Vec<PathBuf>,
    /// The files where the archive manifests of the host are kept. The share `/` is written
    /// beside them.
    manifest_names: Vec<OsString>,
    /// Every directory the share needs, listed by its manifest or not, and the roots of all
    /// the shares.
    required_dirs: HashSet<PathBuf>,
    /// How many entries the backup of the share has.
    entries_total: u64,
}

impl MirrorLayout {
    /// Reads the manifest of `share`. The result is incomplete if `cancel_token` fires.
    ///
    /// # Errors
    /// Returns an error if the manifest cannot be read. Taking it for an empty one would
    /// remove the whole share from the archive.
    pub(super) async fn read(
        backup_manifest: &Manifest,
        share: &str,
        all_shares: &[String],
        cancel_token: &CancellationToken,
    ) -> Result<Self> {
        let share_root = safe_share_prefix(share);
        let share_roots: Vec<_> = all_shares.iter().map(|s| safe_share_prefix(s)).collect();
        let mut layout = Self {
            guard: ManifestGuard::new(share_roots.iter().map(PathBuf::as_path)),
            manifest_names: all_shares
                .iter()
                .filter_map(|share| {
                    let manifest = archive_manifest(Path::new(""), share);
                    manifest.manifest_path.file_name().map(OsString::from)
                })
                .collect(),
            deeper_roots: share_roots
                .iter()
                .filter(|root| **root != share_root && root.starts_with(&share_root))
                .cloned()
                .collect(),
            share_root,
            ..Self::default()
        };

        layout
            .read_entries(backup_manifest, cancel_token)
            .await
            .wrap_err_with(|| format!("Cannot read the manifest of the share {share}"))?;

        let foreign_roots = share_roots
            .iter()
            .flat_map(|root| root.ancestors())
            .map(Path::to_path_buf);
        layout.required_dirs.extend(foreign_roots);
        Ok(layout)
    }

    async fn read_entries(
        &mut self,
        backup_manifest: &Manifest,
        cancel_token: &CancellationToken,
    ) -> Result<()> {
        let root = self.share_root.clone();
        self.require(&root);

        let mut reader =
            ProtobufReader::<FileManifest>::new(&backup_manifest.manifest_path, true).await?;
        let mut entries = reader.into_stream();
        while let Some(entry) = entries.next().await {
            if cancel_token.is_cancelled() {
                return Ok(());
            }
            let entry = entry?;
            self.entries_total += 1;
            self.guard.register(&self.share_root, &entry);
            let Ok(path) = self.locate(&entry) else {
                continue;
            };
            if self.belongs_to_deeper_share(&path) {
                continue;
            }
            if entry.file_mode() == FileManifestType::Directory {
                self.require(&path);
            } else if let Some(parent) = path.parent() {
                self.require(parent);
            }
        }

        // Now that all the links are known: what is placed below one is refused, and does not
        // require a directory.
        let guard = &self.guard;
        self.required_dirs
            .retain(|path| !guard.is_through_link(path));
        Ok(())
    }

    /// Records `path` and its parents as required directories.
    fn require(&mut self, path: &Path) {
        for path in path.ancestors() {
            if !self.required_dirs.insert(path.to_path_buf()) {
                return; // and so are its parents
            }
        }
    }

    /// The entries of the archive manifest, parents first, that take the place of a directory
    /// the backup now needs, with this place.
    pub(super) fn in_the_way(
        &self,
        archived: &IndexManifest<FileManifest>,
    ) -> Vec<(PathBuf, FileManifest)> {
        let mut found: Vec<_> = archived
            .walk()
            .map(|entry| &entry.manifest)
            .filter(|entry| entry.file_mode() != FileManifestType::Directory)
            .filter_map(|entry| {
                let path = self.locate(entry).ok()?;
                let in_the_way = self.required_dirs.contains(&path);
                in_the_way.then(|| (path, entry.clone()))
            })
            .collect();
        found.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        found
    }

    /// The root of the share, which may be in the archive manifest of another one.
    pub(super) fn share_root(&self) -> &Path {
        &self.share_root
    }

    /// Returns where to write `entry`, or `None` if its place belongs to a deeper share,
    /// which writes its own files.
    ///
    /// # Errors
    /// Returns the reason if the entry is refused.
    pub(super) fn check(&self, entry: &FileManifest) -> Result<Option<PathBuf>> {
        if self.is_left_to_deeper_share(entry) {
            return Ok(None);
        }
        let path = self.guard.check(&self.share_root, entry)?;
        self.check_name(&path)?;
        if entry.file_mode() != FileManifestType::Directory && self.required_dirs.contains(&path) {
            return Err(eyre!(
                "refused, not a directory although the backup has entries below it"
            ));
        }
        Ok(Some(path))
    }

    /// Whether `entry` is below the root of a deeper share. The root itself is not: this
    /// share may have it as a directory.
    pub(super) fn is_left_to_deeper_share(&self, entry: &FileManifest) -> bool {
        self.locate(entry)
            .is_ok_and(|path| self.belongs_to_deeper_share(&path))
    }

    fn belongs_to_deeper_share(&self, path: &Path) -> bool {
        self.deeper_roots
            .iter()
            .any(|root| path != root && path.starts_with(root))
    }

    /// Returns what to remove from the disk for an `entry` that is no longer in the backup,
    /// or `None` if there is nothing to remove: the backup needs a directory there, or the
    /// place belongs to a deeper share, which removes its own files.
    ///
    /// # Errors
    /// Returns the reason if the entry cannot have been archived where its path says.
    pub(super) fn check_removal(&self, entry: &FileManifest) -> Result<Option<PathBuf>> {
        let path = self.locate(entry)?;
        let stays = self.required_dirs.contains(&path)
            || self.deeper_roots.iter().any(|root| path.starts_with(root));
        Ok((!stays).then_some(path))
    }

    /// Whether `entry`, of the archive manifest, still describes what is on the disk after its
    /// replacement failed: something of its type, and the same target for a link. The content
    /// of a file is not read, since a file is only replaced as a whole.
    ///
    /// Such an entry can stay in the archive manifest without hiding the failure from the
    /// next run: it differs from the one of the backup, or [`Self::check`] refuses the latter.
    /// One that someone deleted from the archive would be mistaken for an archived one.
    pub(super) fn is_still_there(&self, entry: &FileManifest, host_dir: &ConfinedDir) -> bool {
        let Ok(path) = self.locate(entry) else {
            return false;
        };
        match host_dir.inspect(&path) {
            Ok(OnDisk::Absent) => false,
            Ok(OnDisk::Directory) => entry.file_mode() == FileManifestType::Directory,
            Ok(OnDisk::Symlink(target)) => {
                entry.file_mode() == FileManifestType::Symlink
                    && target.as_os_str() == vec_to_path(&entry.symlink).as_os_str()
            }
            Ok(OnDisk::File) => matches!(
                entry.file_mode(),
                FileManifestType::RegularFile | FileManifestType::Unknown
            ),
            Ok(OnDisk::Special) => matches!(
                entry.file_mode(),
                FileManifestType::Fifo
                    | FileManifestType::BlockDevice
                    | FileManifestType::CharacterDevice
            ),
            Err(err) => {
                warn!("Cannot check {path:?} in the archive: {err}");
                false
            }
        }
    }

    pub(super) fn entries_total(&self) -> u64 {
        self.entries_total
    }

    fn locate(&self, entry: &FileManifest) -> Result<PathBuf> {
        let path = self.guard.locate(&self.share_root, entry)?;
        self.check_name(&path)?;
        Ok(path)
    }

    fn check_name(&self, path: &Path) -> Result<()> {
        let first = path.iter().next().unwrap_or_default();
        if self
            .manifest_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(first))
        {
            return Err(eyre!("refused, the name is the one of an archive manifest"));
        }
        Ok(())
    }
}
