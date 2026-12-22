//! The archive of one host, whatever its format: what `job_worker` and `ws_console` share.

use std::path::Path;
use std::sync::Arc;

use eyre::Result;
use tokio_util::sync::CancellationToken;
use tracing::info;

use super::dir_sync::sync_host_dir_archive;
use super::failure::SkippedEntries;
use super::tar_writer::{write_host_tar_archive, ArchiveProgressCounters};
use crate::config::{ArchiveFormat, ArchiveProfile, Backup, Backups};
use crate::ArchiveHostFailure;

/// What [`archive_host`] did.
#[derive(Debug, Clone, Default)]
pub struct HostArchiveOutput {
    /// Size of the archive file, or `None` for a directory mirror.
    pub archive_size: Option<u64>,
    /// Entries of the backup, plus the ones to remove from a directory mirror.
    pub entries_total: u64,
    /// Entries that should be in the archive but are not.
    pub skipped: SkippedEntries,
    /// Whether a directory mirror was left unfinished because of a cancel. A tar archive
    /// returns an error instead.
    pub cancelled: bool,
}

impl HostArchiveOutput {
    /// Why the host is failed, or `None` if its archive is complete. A single missing entry is
    /// enough, for every format; what could not be archived by nature (socket, link without
    /// a target, device that cannot be created) does not count.
    #[must_use]
    pub fn into_failure(self, hostname: &str) -> Option<ArchiveHostFailure> {
        ArchiveHostFailure::from_skipped(hostname, self.skipped, self.entries_total)
    }
}

/// Archives `backup` where `profile` says. Call it under
/// [`with_destination_lock`](super::with_destination_lock).
///
/// # Errors
/// Returns an error if the host cannot be archived. The entries that could not be are not an
/// error: see [`HostArchiveOutput::into_failure`].
pub async fn archive_host(
    backups: &Backups,
    pool_path: &Path,
    hostname: &str,
    backup: &Backup,
    profile: &ArchiveProfile,
    progress: Option<Arc<ArchiveProgressCounters>>,
    cancel_token: CancellationToken,
) -> Result<HostArchiveOutput> {
    match profile.format {
        ArchiveFormat::Tar(_)
        | ArchiveFormat::TarGz(_)
        | ArchiveFormat::TarXz(_)
        | ArchiveFormat::TarZstd(_) => {
            let output = write_host_tar_archive(
                backups,
                pool_path,
                hostname,
                backup,
                &profile.destination,
                profile.format,
                progress,
                cancel_token,
            )
            .await?;
            info!(
                "Archived {hostname} -> {:?} (skipped {})",
                output.archive_path,
                output.skipped.total()
            );
            if let Some(checksum_path) = output.checksum_path {
                info!("Checksum written to {checksum_path:?}");
            }
            Ok(HostArchiveOutput {
                archive_size: Some(output.archive_size),
                entries_total: output.entries_total,
                skipped: output.skipped,
                cancelled: false,
            })
        }
        ArchiveFormat::Dir => {
            // Logs its own summary.
            let output = sync_host_dir_archive(
                backups,
                pool_path,
                hostname,
                backup,
                &profile.destination,
                progress,
                cancel_token,
            )
            .await?;
            Ok(HostArchiveOutput {
                archive_size: None,
                entries_total: output.entries_total,
                skipped: output.skipped,
                cancelled: output.cancelled,
            })
        }
    }
}
