//! Unix implementation for ACL operations.
//!
//! Uses the `posix_acl` crate to interface with the underlying POSIX Access
//! Control List system.

use std::collections::HashSet;
use std::fs::File;
use std::io::Error;
use std::os::fd::AsRawFd;
use std::path::Path;

use acl_sys::{acl_get_fd, acl_set_fd};
use eyre::Result;
use posix_acl::{PosixACL, Qualifier};

use crate::{FileManifestAcl, FileManifestAclQualifier};

/// Reads the Access Control Lists for a file on Unix systems.
///
/// # Errors
/// Returns an error if the file does not exist, the process lacks
/// permission to read its ACLs, or the underlying POSIX ACL calls fail.
pub fn read_acl(file: &Path) -> Result<Vec<FileManifestAcl>> {
    let acls: PosixACL = PosixACL::read_acl(file)?;
    let acls = acls.entries();

    let acl = acls
        .iter()
        .map(|entry| {
            let mut id = 0;
            let qualifier = match entry.qual {
                Qualifier::Undefined => FileManifestAclQualifier::Undefined,
                Qualifier::UserObj => FileManifestAclQualifier::UserObj,
                Qualifier::User(user) => {
                    id = user;
                    FileManifestAclQualifier::UserId
                }
                Qualifier::GroupObj => FileManifestAclQualifier::GroupObj,
                Qualifier::Group(group) => {
                    id = group;
                    FileManifestAclQualifier::GroupId
                }
                Qualifier::Mask => FileManifestAclQualifier::Mask,
                Qualifier::Other => FileManifestAclQualifier::Other,
            };

            FileManifestAcl {
                qualifier: qualifier as i32,
                id,
                perm: entry.perm,
            }
        })
        .collect();

    Ok(acl)
}

/// Restores Access Control Lists to a file on Unix systems.
///
/// First reads the current ACLs of the file and then modifies them, rather than creating an
/// entirely new ACL list — this preserves the base `UserObj`/`GroupObj`/`Other`/`Mask`
/// entries (always merge-set, never removed: every valid ACL requires them, and they aren't
/// individually "revocable" the way a named grant is) plus any other system-specific entry
/// not covered by named users/groups. Named `User`/`Group` entries are restored
/// declaratively, though: one present on the destination but absent from `acls` is a grant
/// that was revoked since the backup was taken, and is removed rather than left in place —
/// otherwise a "restore" could end up more permissive than the snapshot it's restoring.
///
/// # Errors
/// Returns an error if the file does not exist, the process lacks
/// permission to modify its ACLs, or the underlying POSIX ACL calls fail.
pub fn restore_acl(file: &Path, acls: &[FileManifestAcl]) -> Result<()> {
    let mut acls_writer = PosixACL::read_acl(file)?;
    merge(&mut acls_writer, acls);
    acls_writer.write_acl(file)?;
    Ok(())
}

/// Like [`restore_acl`], on an open file: whatever happens to its path meanwhile, no other
/// file can be reached.
///
/// # Errors
/// Same as [`restore_acl`].
pub fn restore_acl_to_file(file: &File, acls: &[FileManifestAcl]) -> Result<()> {
    let mut acls_writer = read_acl_from_file(file)?;
    merge(&mut acls_writer, acls);
    write_acl_to_file(acls_writer, file)
}

/// [`PosixACL::read_acl`] on an open file, which `posix_acl` does not offer.
fn read_acl_from_file(file: &File) -> Result<PosixACL> {
    // SAFETY: the descriptor is open as long as `file` is borrowed.
    let acl = unsafe { acl_get_fd(file.as_raw_fd()) };
    if acl.is_null() {
        return Err(Error::last_os_error().into());
    }
    // SAFETY: `acl` is not null, comes from libacl and is owned by nothing else.
    Ok(unsafe { PosixACL::from_raw(acl) })
}

/// [`PosixACL::write_acl`] on an open file, which `posix_acl` does not offer.
fn write_acl_to_file(mut acls: PosixACL, file: &File) -> Result<()> {
    acls.fix_mask();
    acls.validate()?;

    let acl = acls.into_raw();
    // SAFETY: the descriptor is open as long as `file` is borrowed, and `acl` is valid: it
    // comes from a `PosixACL` and is only freed below.
    let status = unsafe { acl_set_fd(file.as_raw_fd(), acl) };
    let written = if status == 0 {
        Ok(())
    } else {
        Err(Error::last_os_error().into())
    };
    // SAFETY: `acl` was given up by `into_raw` above. Taking it back frees it.
    drop(unsafe { PosixACL::from_raw(acl) });
    written
}

/// Changes `acls_writer`, the current ACLs of a file, into the ones of [`restore_acl`].
fn merge(acls_writer: &mut PosixACL, acls: &[FileManifestAcl]) {
    let mut desired_users = HashSet::new();
    let mut desired_groups = HashSet::new();
    for acl in acls {
        match acl.qualifier() {
            FileManifestAclQualifier::UserId => {
                desired_users.insert(acl.id);
            }
            FileManifestAclQualifier::GroupId => {
                desired_groups.insert(acl.id);
            }
            _ => {}
        }
    }

    for entry in acls_writer.entries() {
        match entry.qual {
            Qualifier::User(id) if !desired_users.contains(&id) => {
                acls_writer.remove(Qualifier::User(id));
            }
            Qualifier::Group(id) if !desired_groups.contains(&id) => {
                acls_writer.remove(Qualifier::Group(id));
            }
            _ => {}
        }
    }

    for acl in acls {
        let qualifier = match acl.qualifier() {
            FileManifestAclQualifier::Undefined => Qualifier::Undefined,
            FileManifestAclQualifier::UserObj => Qualifier::UserObj,
            FileManifestAclQualifier::UserId => {
                let user = acl.id;
                Qualifier::User(user)
            }
            FileManifestAclQualifier::GroupObj => Qualifier::GroupObj,
            FileManifestAclQualifier::GroupId => {
                let group = acl.id;
                Qualifier::Group(group)
            }
            FileManifestAclQualifier::Mask => Qualifier::Mask,
            FileManifestAclQualifier::Other => Qualifier::Other,
        };

        acls_writer.set(qualifier, acl.perm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: u32, perm: u32) -> FileManifestAcl {
        FileManifestAcl {
            qualifier: FileManifestAclQualifier::UserId as i32,
            id,
            perm,
        }
    }

    fn users(path: &Path) -> Vec<(u32, u32)> {
        read_acl(path)
            .unwrap()
            .iter()
            .filter(|acl| acl.qualifier() == FileManifestAclQualifier::UserId)
            .map(|acl| (acl.id, acl.perm))
            .collect()
    }

    /// The path is taken by another file between the opening and the restoration.
    #[test]
    fn the_acls_are_restored_on_the_open_file_and_not_on_its_path() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("file");
        let moved = tmp.path().join("moved");
        let file = File::create(&path).unwrap();
        std::fs::rename(&path, &moved).unwrap();
        std::fs::write(&path, b"other").unwrap();

        restore_acl_to_file(&file, &[user(1234, 4), user(1235, 6)]).unwrap();
        assert_eq!(users(&moved), [(1234, 4), (1235, 6)]);

        // A grant that the backup does not have is revoked.
        restore_acl_to_file(&file, &[user(1235, 4)]).unwrap();
        assert_eq!(users(&moved), [(1235, 4)]);
        assert_eq!(users(&path), []);
    }
}
