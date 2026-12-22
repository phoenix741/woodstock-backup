//! Filesystem operations that cannot leave a directory, whatever is found below it.
//!
//! The content of a directory mirror is dictated by an agent, which may be compromised: a
//! symbolic link in it can point anywhere on the server. Checking a path before using it
//! would not be enough, since other lanes write at the same time. [`ConfinedDir`] therefore
//! goes down a path one directory at a time, each one opened from the handle of the previous
//! one without following links, and then acts on a single name in the last handle. The
//! handles, and the guarantee, come from `cap-std`.
//!
//! These calls block: run them on a blocking thread.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::path::{Component, Path, PathBuf};

use cap_fs_ext::DirExt;
use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};

use crate::FileManifest;

/// What is at a path, links not followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnDisk {
    Absent,
    File,
    Directory,
    /// With its target.
    Symlink(PathBuf),
    /// A device, a FIFO or a socket.
    Special,
}

/// A directory that the operations below cannot leave. Every path is relative to it, and
/// made of plain names only (see [`crate::manifest::path_guard::relative_path`]).
#[derive(Debug)]
pub struct ConfinedDir {
    root: Dir,
}

impl ConfinedDir {
    /// Opens `name` in `trusted`, or returns `None` if either is missing. `trusted` is
    /// resolved as usual, links included; `name` must be a real directory.
    ///
    /// # Errors
    /// Returns an error if one of them cannot be opened, or is not a directory.
    pub fn open(trusted: &Path, name: &str) -> Result<Option<Self>> {
        let opened = Dir::open_ambient_dir(trusted, ambient_authority())
            .and_then(|trusted| step(&trusted, OsStr::new(name), Path::new(name), false));
        match opened {
            Ok(root) => Ok(Some(Self { root })),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Like [`Self::open`], creating both directories if needed.
    ///
    /// # Errors
    /// Returns an error if one of them cannot be created or opened.
    pub fn create(trusted: &Path, name: &str) -> Result<Self> {
        Dir::create_ambient_dir_all(trusted, ambient_authority())?;
        let trusted = Dir::open_ambient_dir(trusted, ambient_authority())?;
        let root = step(&trusted, OsStr::new(name), Path::new(name), true)?;
        Ok(Self { root })
    }

    /// Looks at `path`. Something below a link or a file is absent.
    ///
    /// # Errors
    /// Returns an error if the filesystem refuses the lookup.
    pub fn inspect(&self, path: &Path) -> Result<OnDisk> {
        if path.as_os_str().is_empty() {
            return Ok(OnDisk::Directory);
        }
        absent_if_missing(self.in_parent(path, false, inspect_name))
    }

    /// Makes sure that `path` is a directory, creating it and its parents if needed.
    ///
    /// # Errors
    /// Returns an error if a directory cannot be created, or if something else is in the way.
    pub fn create_dir_all(&self, path: &Path) -> Result<()> {
        self.open_dir(path, true).map(drop)
    }

    /// Puts an empty directory at `path`, unless there is already a directory.
    ///
    /// # Errors
    /// Returns an error if what is in the way cannot be removed.
    pub fn replace_with_dir(&self, path: &Path) -> Result<()> {
        self.in_parent(path, false, |dir, name| {
            match inspect_name(dir, name)? {
                OnDisk::Directory => return Ok(()),
                OnDisk::Absent => {}
                _ => dir.remove_file_or_symlink(name)?,
            }
            dir.create_dir(name)
        })
    }

    /// Creates a file that takes the place of whatever is at `path` once
    /// [persisted](PendingFile::persist).
    ///
    /// # Errors
    /// Returns an error if the file cannot be created.
    pub fn create_file(&self, path: &Path) -> Result<PendingFile> {
        self.in_parent(path, true, |dir, name| {
            let temp_name = temp_name();
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            let file = dir.open_with(&temp_name, &options)?.into_std();
            Ok(PendingFile {
                dir: dir.try_clone()?,
                temp_name,
                name: name.into(),
                file: Some(file),
            })
        })
    }

    /// Puts a link to `target` in place of whatever is at `path`. The target is stored as is
    /// and never resolved.
    ///
    /// # Errors
    /// Returns an error if the link cannot be created.
    pub fn create_symlink(&self, path: &Path, target: &Path) -> Result<()> {
        self.in_parent(path, true, |dir, name| {
            let temp_name = temp_name();
            #[cfg(unix)]
            dir.symlink_contents(target, &temp_name)?;
            // Windows distinguishes the links to files and to directories, and a manifest
            // does not say which one it is: only the former are created. An absolute target
            // is refused by `cap-std` there.
            #[cfg(windows)]
            dir.symlink_file(target, Path::new(&temp_name))?;
            swap(dir, &temp_name, name).inspect_err(|_| {
                let _ = dir.remove_file_or_symlink(&temp_name);
            })
        })
    }

    /// Creates the FIFO or the device described by `entry` at `path`, which must be free.
    ///
    /// # Errors
    /// Returns an error if the node cannot be created, for lack of privilege or because the
    /// platform has none.
    pub fn create_node(&self, path: &Path, entry: &FileManifest) -> Result<()> {
        self.in_parent(path, true, |dir, name| make_node(dir, name, entry))
    }

    /// Removes what is at `path`, with its content for a directory. It is not an error if
    /// nothing is there.
    ///
    /// # Errors
    /// Returns an error if something is still there.
    pub fn remove(&self, path: &Path) -> Result<()> {
        match self.in_parent(path, false, remove_name) {
            Err(err) if is_missing(&err) => Ok(()),
            result => result,
        }
    }

    /// Sets the permission bits of the file or directory at `path`. Does nothing on a
    /// platform without such bits.
    ///
    /// # Errors
    /// Returns a `NotFound` error if there is nothing with permissions at `path`, or another
    /// one if the filesystem refuses the change.
    pub fn set_mode(&self, path: &Path, mode: u32) -> Result<()> {
        self.in_parent(path, false, |dir, name| match inspect_name(dir, name)? {
            // Through its own handle, the only object that can be reached.
            OnDisk::Directory => set_mode_at(&dir.open_dir_nofollow(name)?, Path::new("."), mode),
            // A file may be unreadable, and opening a FIFO blocks: it has to be named. If a
            // link took its place since the lookup, `cap-std` keeps it in `dir`.
            OnDisk::File | OnDisk::Special => set_mode_at(dir, Path::new(name), mode),
            OnDisk::Absent | OnDisk::Symlink(_) => Err(ErrorKind::NotFound.into()),
        })
    }

    /// Runs `action` with the parent directory of `path`, and its last name.
    fn in_parent<T>(
        &self,
        path: &Path,
        create: bool,
        action: impl FnOnce(&Dir, &OsStr) -> Result<T>,
    ) -> Result<T> {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(not_plain(path));
        };
        match self.open_dir(parent, create)? {
            Some(parent) => action(&parent, name),
            None => action(&self.root, name),
        }
    }

    /// Opens the directory at `path`, `None` being the root itself.
    fn open_dir(&self, path: &Path, create: bool) -> Result<Option<Dir>> {
        let mut current: Option<Dir> = None;
        for component in path.components() {
            let Component::Normal(name) = component else {
                return Err(not_plain(path));
            };
            let from = current.as_ref().unwrap_or(&self.root);
            current = Some(step(from, name, path, create)?);
        }
        Ok(current)
    }
}

/// A file being written beside the one it replaces. Removed if dropped before being
/// persisted.
#[derive(Debug)]
pub struct PendingFile {
    dir: Dir,
    temp_name: String,
    name: std::ffi::OsString,
    file: Option<File>,
}

impl PendingFile {
    /// The file to write to.
    ///
    /// # Errors
    /// Returns an error if the handle cannot be duplicated.
    pub fn file(&self) -> Result<File> {
        match &self.file {
            Some(file) => file.try_clone(),
            None => Err(ErrorKind::NotFound.into()),
        }
    }

    /// Puts the file at its final place, instead of whatever is there.
    ///
    /// # Errors
    /// Returns an error if the file cannot be moved. The previous one is then intact, unless
    /// it was a directory.
    pub fn persist(mut self) -> Result<()> {
        // Windows does not rename a file that is still open.
        let file = self.file.take();
        drop(file);
        let result = swap(&self.dir, &self.temp_name, &self.name);
        if result.is_ok() {
            self.temp_name.clear();
        }
        result
    }
}

impl Drop for PendingFile {
    fn drop(&mut self) {
        self.file = None;
        if !self.temp_name.is_empty() {
            let _ = self.dir.remove_file(&self.temp_name);
        }
    }
}

/// Opens the directory `name` of `dir`. `path` only serves the error message.
fn step(dir: &Dir, name: &OsStr, path: &Path, create: bool) -> Result<Dir> {
    let mut opened = dir.open_dir_nofollow(name);
    if create && matches!(&opened, Err(err) if err.kind() == ErrorKind::NotFound) {
        match dir.create_dir(name) {
            Ok(()) => {}
            // Another lane was faster.
            Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
        opened = dir.open_dir_nofollow(name);
    }
    opened.map_err(|err| match dir.symlink_metadata(name) {
        Ok(metadata) if !metadata.is_dir() => Error::new(
            ErrorKind::NotADirectory,
            format!("{name:?} is not a directory in {path:?}"),
        ),
        _ => err,
    })
}

fn inspect_name(dir: &Dir, name: &OsStr) -> Result<OnDisk> {
    let file_type = match dir.symlink_metadata(name) {
        Ok(metadata) => metadata.file_type(),
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(OnDisk::Absent),
        Err(err) => return Err(err),
    };
    Ok(if file_type.is_symlink() {
        OnDisk::Symlink(dir.read_link_contents(name)?)
    } else if file_type.is_dir() {
        OnDisk::Directory
    } else if file_type.is_file() {
        OnDisk::File
    } else {
        OnDisk::Special
    })
}

fn remove_name(dir: &Dir, name: &OsStr) -> Result<()> {
    let removed = match inspect_name(dir, name)? {
        OnDisk::Absent => return Ok(()),
        OnDisk::Directory => dir.remove_dir_all(name),
        _ => dir.remove_file_or_symlink(name),
    };
    match removed {
        // Deleted by someone else since the lookup above: that is the wanted result, as long
        // as it is `name` itself that is gone and not just something beneath it.
        Err(err)
            if err.kind() == ErrorKind::NotFound && inspect_name(dir, name)? == OnDisk::Absent =>
        {
            Ok(())
        }
        result => result,
    }
}

/// Moves `temp_name` to `name`. A rename replaces anything but a directory.
fn swap(dir: &Dir, temp_name: &str, name: &OsStr) -> Result<()> {
    if inspect_name(dir, name)? == OnDisk::Directory {
        remove_name(dir, name)?;
    }
    dir.rename(temp_name, dir, name)
}

/// Unpredictable, so that no entry of a manifest can take it, and short, so that it is valid
/// whatever the length of the final name.
fn temp_name() -> String {
    format!(".{}.tmp", uuid::Uuid::new_v4())
}

#[cfg(unix)]
fn set_mode_at(dir: &Dir, path: &Path, mode: u32) -> Result<()> {
    use cap_std::fs::{Permissions, PermissionsExt};

    dir.set_permissions(path, Permissions::from_mode(mode))
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // same signature as on Unix
fn set_mode_at(_dir: &Dir, _path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn make_node(dir: &Dir, name: &OsStr, entry: &FileManifest) -> Result<()> {
    use rustix::fs::{mknodat, FileType, Mode};

    use crate::FileManifestType;

    let file_type = match entry.file_mode() {
        FileManifestType::BlockDevice => FileType::BlockDevice,
        FileManifestType::CharacterDevice => FileType::CharacterDevice,
        FileManifestType::Fifo => FileType::Fifo,
        _ => return Err(ErrorKind::Unsupported.into()),
    };
    // The number of the device itself, not of the filesystem that contains it (`stats.dev`).
    let rdev = entry.stats.as_ref().map_or(0, |stats| stats.rdev);
    // The real permissions are set by the caller.
    let mode = Mode::RUSR | Mode::WUSR;
    Ok(mknodat(dir, name, file_type, mode, rdev)?)
}

#[cfg(not(unix))]
fn make_node(_dir: &Dir, _name: &OsStr, _entry: &FileManifest) -> Result<()> {
    Err(Error::new(
        ErrorKind::Unsupported,
        "special nodes do not exist on this platform",
    ))
}

fn is_missing(err: &Error) -> bool {
    matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn absent_if_missing(found: Result<OnDisk>) -> Result<OnDisk> {
    match found {
        Err(err) if is_missing(&err) => Ok(OnDisk::Absent),
        found => found,
    }
}

fn not_plain(path: &Path) -> Error {
    Error::new(
        ErrorKind::InvalidInput,
        format!("{path:?} is not a relative path made of plain names"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(tmp: &tempfile::TempDir) -> ConfinedDir {
        ConfinedDir::create(tmp.path(), "archive").unwrap()
    }

    #[test]
    fn removing_an_absent_path_succeeds() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        root.remove(Path::new("absent")).unwrap();
        root.remove(Path::new("absent/child")).unwrap();
    }

    /// Two removers of the same path both see it present, then only one of
    /// them actually deletes it: the wanted result is reached for both.
    #[test]
    fn removing_a_path_deleted_meanwhile_succeeds() {
        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        for i in 0..500 {
            for name in [format!("file-{i}"), format!("dir-{i}")] {
                let path = tmp.path().join("archive").join(&name);
                if name.starts_with("dir") {
                    std::fs::create_dir(&path).unwrap();
                } else {
                    std::fs::write(&path, b"x").unwrap();
                }
                std::thread::scope(|scope| {
                    for _ in 0..4 {
                        scope.spawn(|| root.remove(Path::new(&name)).unwrap());
                    }
                });
                assert!(!path.exists());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_removal_refused_by_the_filesystem_is_an_error() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let parent = tmp.path().join("archive/read-only");
        std::fs::create_dir(&parent).unwrap();
        let path = parent.join("file");
        std::fs::write(&path, b"x").unwrap();
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();

        // Permissions do not bind root: nothing to observe in that case.
        let privileged = std::fs::write(parent.join("probe"), b"").is_ok();
        let result = root.remove(Path::new("read-only/file"));
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();

        if !privileged {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert!(path.exists());
        }
    }

    /// Another process keeps swapping a directory of the archive with a link to `outside`:
    /// whatever the moment, no operation reaches it.
    #[cfg(unix)]
    #[test]
    fn a_link_swapped_in_during_the_operations_is_never_followed() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let tmp = tempfile::tempdir().unwrap();
        let root = root(&tmp);
        let outside = tmp.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("witness"), b"untouched").unwrap();
        let parent = tmp.path().join("archive/parent");
        let aside = tmp.path().join("archive/aside");
        std::fs::create_dir(&parent).unwrap();

        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    std::fs::rename(&parent, &aside).unwrap();
                    std::os::unix::fs::symlink(&outside, &parent).unwrap();
                    std::fs::remove_file(&parent).unwrap();
                    std::fs::rename(&aside, &parent).unwrap();
                }
            });
            for _ in 0..5_000 {
                // Not `create_*` on a missing parent, that would take the place of `parent`.
                let _ = root.remove(Path::new("parent/witness"));
                let _ = root.set_mode(Path::new("parent/witness"), 0o600);
                let _ = root.in_parent(Path::new("parent/evil"), false, |dir, name| {
                    dir.create_dir(name)
                });
                let _ = root.remove(Path::new("parent/evil"));
            }
            done.store(true, Ordering::Relaxed);
        });

        let found: Vec<_> = std::fs::read_dir(&outside)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(found, ["witness"]);
    }
}
