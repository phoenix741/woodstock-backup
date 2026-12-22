//! What a run of a directory mirror has to know about a share before writing anything: which
//! entries are refused, and where the disk is not what the archive manifest says.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eyre::{eyre, Result};
use futures::{pin_mut, StreamExt};
use tokio_util::sync::CancellationToken;
use tracing::warn;

use super::confined_dir::{ConfinedDir, OnDisk};
use super::dir_sync::snapshot_manifest;
use crate::manifest::path_guard::relative_path;
use crate::manifest::{Manifest, ManifestGuard};
use crate::utils::path::{safe_share_prefix, vec_to_path};
use crate::{FileManifest, FileManifestType};

/// Paths are relative to the directory of the host.
#[derive(Debug, Default)]
pub(super) struct MirrorPlan {
    guard: ManifestGuard,
    share_root: PathBuf,
    /// The roots of the other shares placed below this one, like `/home` for `/`.
    deeper_roots: Vec<PathBuf>,
    /// The files where the archive manifests of the host are kept. The share `/` is written
    /// beside them.
    manifest_names: Vec<OsString>,
    /// Every directory the share needs, listed by its manifest or not, and the roots of all
    /// the shares.
    required_dirs: HashSet<PathBuf>,
    /// The directories and links of the share that are not on the disk as they should.
    outdated: HashSet<PathBuf>,
    /// Among them, the directories whose place is taken by something else, parents first.
    misplaced_dirs: Vec<PathBuf>,
}

impl MirrorPlan {
    /// Reads the manifest of `share` and compares its directories and its links with the
    /// disk, following no link and reading no file. `host_dir` is `None` before the first run.
    ///
    /// The result is incomplete if `cancel_token` fires.
    pub(super) async fn inspect(
        backup_manifest: &Manifest,
        share: &str,
        all_shares: &[String],
        host_dir: Option<Arc<ConfinedDir>>,
        cancel_token: &CancellationToken,
    ) -> Result<Self> {
        let share_root = safe_share_prefix(share);
        let share_roots: Vec<_> = all_shares.iter().map(|s| safe_share_prefix(s)).collect();
        let mut plan = Self {
            guard: ManifestGuard::new(share_roots.iter().map(PathBuf::as_path)),
            manifest_names: all_shares
                .iter()
                .filter_map(|share| {
                    let manifest = snapshot_manifest(Path::new(""), share);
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

        let mut links = HashMap::new();
        plan.read(backup_manifest, &mut links, cancel_token).await;

        let foreign_roots: HashSet<PathBuf> = share_roots
            .iter()
            .flat_map(|root| root.ancestors())
            .filter(|path| !plan.share_root.starts_with(path))
            .map(Path::to_path_buf)
            .collect();
        plan.required_dirs.extend(foreign_roots.iter().cloned());

        let cancel_token = cancel_token.clone();
        tokio::task::spawn_blocking(move || {
            plan.compare_with_disk(host_dir.as_deref(), &links, &foreign_roots, &cancel_token);
            plan
        })
        .await
        .map_err(Into::into)
    }

    async fn read(
        &mut self,
        backup_manifest: &Manifest,
        links: &mut HashMap<PathBuf, PathBuf>,
        cancel_token: &CancellationToken,
    ) {
        let root = self.share_root.clone();
        self.require(&root);

        let entries = backup_manifest.read_manifest_entries();
        pin_mut!(entries);
        while let Some(entry) = entries.next().await {
            if cancel_token.is_cancelled() {
                return;
            }
            self.guard.register(&self.share_root, &entry);
            let Ok(path) = self.locate(&entry) else {
                continue;
            };
            match entry.file_mode() {
                FileManifestType::Directory => self.require(&path),
                file_type => {
                    if let Some(parent) = path.parent() {
                        self.require(parent);
                    }
                    if file_type == FileManifestType::Symlink && !entry.symlink.is_empty() {
                        links.insert(path, vec_to_path(&entry.symlink));
                    }
                }
            }
        }

        // Now that all the links are known: what is placed below one is refused, and does not
        // require a directory.
        let guard = &self.guard;
        self.required_dirs
            .retain(|path| !guard.is_through_link(path));
        links.retain(|path, _| guard.is_accepted_link(path));
    }

    /// Records `path` and its parents as required directories.
    fn require(&mut self, path: &Path) {
        for path in path.ancestors() {
            if !self.required_dirs.insert(path.to_path_buf()) {
                return; // and so are its parents
            }
        }
    }

    fn compare_with_disk(
        &mut self,
        host_dir: Option<&ConfinedDir>,
        links: &HashMap<PathBuf, PathBuf>,
        foreign_roots: &HashSet<PathBuf>,
        cancel_token: &CancellationToken,
    ) {
        let Some(host_dir) = host_dir else {
            self.outdated.insert(PathBuf::new());
            return;
        };

        let mut dirs: Vec<_> = self.required_dirs.difference(foreign_roots).collect();
        dirs.sort_unstable(); // parents first
        for path in dirs {
            if cancel_token.is_cancelled() {
                return;
            }
            if is_below(&self.outdated, path) {
                self.outdated.insert(path.clone());
                continue;
            }
            match host_dir.inspect(path) {
                Ok(OnDisk::Directory) => {}
                Ok(OnDisk::Absent) => {
                    self.outdated.insert(path.clone());
                }
                Ok(_) => {
                    self.outdated.insert(path.clone());
                    self.misplaced_dirs.push(path.clone());
                }
                // Not a reason to copy everything again.
                Err(err) => warn!("Cannot check {path:?} in the archive: {err}"),
            }
        }

        for (path, target) in links {
            if cancel_token.is_cancelled() {
                return;
            }
            let up_to_date = !is_below(&self.outdated, path)
                && match host_dir.inspect(path) {
                    // Not as paths, for which `a//b` and `a/b` are equal.
                    Ok(OnDisk::Symlink(found)) => found.as_os_str() == target.as_os_str(),
                    Ok(_) => false,
                    Err(err) => {
                        warn!("Cannot check {path:?} in the archive: {err}");
                        true
                    }
                };
            if !up_to_date {
                self.outdated.insert(path.clone());
            }
        }
    }

    /// Returns where to write `entry`.
    ///
    /// # Errors
    /// Returns the reason if the entry is refused.
    pub(super) fn check(&self, entry: &FileManifest) -> Result<PathBuf> {
        let path = self.guard.check(&self.share_root, entry)?;
        self.check_name(&path)?;
        if entry.file_mode() != FileManifestType::Directory && self.required_dirs.contains(&path) {
            return Err(eyre!(
                "refused, not a directory although the backup has entries below it"
            ));
        }
        Ok(path)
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

    /// Whether the archive has to be written again at the place of `entry`, whatever its
    /// manifest says.
    pub(super) fn is_outdated(&self, entry: &FileManifest) -> bool {
        !self.outdated.is_empty()
            && self.locate(entry).is_ok_and(|path| {
                path.ancestors()
                    .any(|ancestor| self.outdated.contains(ancestor))
            })
    }

    /// Whether `entry`, of the archive manifest, still describes what is on the disk after its
    /// replacement failed: something of its type, and the same target for a link. The content
    /// of a file is not read, since a file is only replaced as a whole.
    ///
    /// Such an entry can stay in the archive manifest without hiding the failure from the
    /// next run: it differs from the one of the backup, or [`Self::check`] refuses the latter,
    /// or [`Self::is_outdated`] is computed again from the disk. An entry below a directory
    /// that was missing is not on the disk, and would be mistaken for an archived one.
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

    /// Whether [`Self::is_outdated`] may be true for some entry.
    pub(super) fn has_outdated(&self) -> bool {
        !self.outdated.is_empty()
    }

    pub(super) fn misplaced_dirs(&self) -> &[PathBuf] {
        &self.misplaced_dirs
    }

    fn locate(&self, entry: &FileManifest) -> Result<PathBuf> {
        let path = self.share_root.join(relative_path(&entry.path())?);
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

fn is_below(outdated: &HashSet<PathBuf>, path: &Path) -> bool {
    path.parent()
        .is_some_and(|parent| outdated.contains(parent))
}
