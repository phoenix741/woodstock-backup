//! Refuses the manifest entries that must not be written where their path says.
//!
//! The paths and the link targets of a [`FileManifest`] are chosen by the agent, which may
//! be compromised. Everything that writes files from a manifest (archives, restores) goes
//! through a [`ManifestGuard`].
//!
//! It only reasons on the content of the manifests. Where a link may also be found on the
//! disk, the writer must in addition not follow it: see
//! [`crate::archiving::confined_dir`].

use std::collections::HashSet;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::{FileManifest, FileManifestType};

/// Why an entry is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusedPath {
    /// The path is absolute, or names a Windows drive.
    Absolute,
    /// The path contains `..`.
    ParentComponent,
    /// The same manifest has a symbolic link at this path, or above it.
    ThroughSymlink(PathBuf),
    /// Something else than a directory, where the root of a share has to be.
    ShareRoot,
}

impl fmt::Display for RefusedPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absolute => write!(f, "refused, the path is absolute"),
            Self::ParentComponent => write!(f, "refused, the path contains '..'"),
            Self::ThroughSymlink(link) => {
                write!(f, "refused, the backup has a symbolic link at {link:?}")
            }
            Self::ShareRoot => write!(f, "refused, not a directory at the root of a share"),
        }
    }
}

impl std::error::Error for RefusedPath {}

/// Reduces `path` to the plain names it is made of, so that it can only designate something
/// below the directory it is joined to (links aside).
///
/// # Errors
/// Returns an error if the path is absolute or contains `..`.
pub fn relative_path(path: &Path) -> Result<PathBuf, RefusedPath> {
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => relative.push(name),
            Component::CurDir => {}
            Component::ParentDir => return Err(RefusedPath::ParentComponent),
            Component::RootDir | Component::Prefix(_) => return Err(RefusedPath::Absolute),
        }
    }
    Ok(relative)
}

/// Decides which entries of a set of manifests, all written below one root, are accepted.
///
/// Every manifest has to be [registered](Self::register) before the first
/// [check](Self::check): nothing says that a link comes before the entries placed under it.
#[derive(Debug, Clone, Default)]
pub struct ManifestGuard {
    links: HashSet<PathBuf>,
    share_roots: HashSet<PathBuf>,
    windows_names: bool,
}

impl ManifestGuard {
    /// A guard for manifests whose entries are placed below `share_roots`, themselves
    /// relative to the root everything is written in.
    #[must_use]
    pub fn new<'a>(share_roots: impl IntoIterator<Item = &'a Path>) -> Self {
        let share_roots = share_roots
            .into_iter()
            .flat_map(Path::ancestors)
            .map(Path::to_path_buf)
            .collect();
        Self {
            share_roots,
            ..Self::default()
        }
    }

    /// Compares the names as Windows does, for entries that a Windows host will write.
    #[must_use]
    pub fn with_windows_names(mut self, windows_names: bool) -> Self {
        self.windows_names = windows_names;
        self
    }

    /// Takes the links of a manifest into account. `share_root` is where its entries go.
    pub fn register(&mut self, share_root: &Path, entry: &FileManifest) {
        if entry.file_mode() != FileManifestType::Symlink {
            return;
        }
        if let Ok(path) = self.locate(share_root, entry) {
            // A link refused by `check` does not make the entries below it inconsistent.
            if !self.share_roots.contains(&path) {
                self.links.insert(self.key(&path));
            }
        }
    }

    /// Returns where `entry` goes, relative to the common root.
    ///
    /// # Errors
    /// Returns the reason if the entry must not be written.
    pub fn check(&self, share_root: &Path, entry: &FileManifest) -> Result<PathBuf, RefusedPath> {
        let path = self.locate(share_root, entry)?;
        let file_type = entry.file_mode();

        if file_type != FileManifestType::Directory && self.share_roots.contains(&path) {
            return Err(RefusedPath::ShareRoot);
        }
        // A link is only refused for the ones above it.
        let from = match file_type {
            FileManifestType::Symlink => path.parent(),
            _ => Some(path.as_path()),
        };
        if let Some(link) = from.and_then(|from| self.link_above(from)) {
            return Err(RefusedPath::ThroughSymlink(link.to_path_buf()));
        }
        Ok(path)
    }

    /// Whether `path` is a link of the manifests, or is below one.
    pub(crate) fn is_through_link(&self, path: &Path) -> bool {
        self.link_above(path).is_some()
    }

    /// Whether `path` is a link of the manifests that [`Self::check`] accepts.
    pub(crate) fn is_accepted_link(&self, path: &Path) -> bool {
        self.links.contains(&self.key(path))
            && path
                .parent()
                .is_none_or(|parent| !self.is_through_link(parent))
    }

    /// The closest link of the manifests among `path` and its parents.
    fn link_above<'a>(&self, path: &'a Path) -> Option<&'a Path> {
        if self.links.is_empty() {
            return None;
        }
        path.ancestors()
            .find(|ancestor| self.links.contains(&self.key(ancestor)))
    }

    fn locate(&self, share_root: &Path, entry: &FileManifest) -> Result<PathBuf, RefusedPath> {
        let path = relative_path(&entry.path())?;
        if self.windows_names {
            // `C:` inside a path is a drive for Windows, and never a valid name there.
            if path.as_os_str().as_encoded_bytes().contains(&b':') {
                return Err(RefusedPath::Absolute);
            }
            // Windows drops the trailing dots and spaces: `.. ` could be `..`.
            if path
                .iter()
                .any(|name| trim_windows(&name.to_string_lossy()).is_empty())
            {
                return Err(RefusedPath::ParentComponent);
            }
        }
        // Joining an empty path would add a trailing separator.
        if path.as_os_str().is_empty() {
            return Ok(share_root.to_path_buf());
        }
        Ok(share_root.join(path))
    }

    /// `path` under the form in which two names of the same file are equal.
    fn key(&self, path: &Path) -> PathBuf {
        if !self.windows_names {
            return path.to_path_buf();
        }
        path.components()
            .map(|name| trim_windows(&name.as_os_str().to_string_lossy()).to_lowercase())
            .collect()
    }
}

/// The part of a name that Windows keeps.
fn trim_windows(name: &str) -> &str {
    name.trim_end_matches(['.', ' '])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileManifestStat;

    fn entry(path: &str, file_type: FileManifestType) -> FileManifest {
        FileManifest {
            path: path.as_bytes().to_vec(),
            stats: Some(FileManifestStat {
                file_type: file_type as i32,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn the_names_of_a_windows_host_are_compared_as_windows_does() {
        let root = Path::new("");
        let mut guard = ManifestGuard::new([root]).with_windows_names(true);
        guard.register(root, &entry("Dir/Link", FileManifestType::Symlink));

        for refused in [
            "dir/link/file",
            "Dir/LINK. /file",
            "dir/C:/file",
            "C:file",
            "dir/.. /.. /file",
        ] {
            let checked = guard.check(root, &entry(refused, FileManifestType::RegularFile));
            assert!(checked.is_err(), "{refused}");
        }
        for accepted in ["dir/other", "Dir/link2/file", ".hidden"] {
            let checked = guard.check(root, &entry(accepted, FileManifestType::RegularFile));
            assert_eq!(checked, Ok(PathBuf::from(accepted)));
        }
    }

    #[test]
    fn the_names_of_a_unix_host_are_distinct() {
        let root = Path::new("");
        let mut guard = ManifestGuard::new([root]);
        guard.register(root, &entry("link", FileManifestType::Symlink));

        for accepted in ["LINK/file", "link./file", "a:b", "link2"] {
            let checked = guard.check(root, &entry(accepted, FileManifestType::RegularFile));
            assert_eq!(checked, Ok(PathBuf::from(accepted)));
        }
    }
}
