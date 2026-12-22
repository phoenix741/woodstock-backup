//! `ws_console archive` — manual/administrative control of archive profiles.

use console::{style, Term};
use eyre::{eyre, Result, WrapErr};
use indicatif::HumanBytes;
use tracing::{error, info};
use woodstock::archiving::{
    dir_sync::{diff_host_dir_archive, sync_host_dir_archive},
    tar_writer::{archive_path_for, checksum_path_for, sha256_hex_of_file, write_host_tar_archive},
    with_destination_lock, ArchiveRunStatus,
};
use woodstock::config::{ArchiveFormat, ArchivingConfig};
use woodstock::EntryType;

use super::CliServiceState;

/// Lists the configured archive profiles.
///
/// # Errors
/// Returns an error if `archiving.yml` cannot be parsed.
pub async fn list_archive_profiles(state: &CliServiceState) -> Result<()> {
    let archiving = ArchivingConfig::new(state.config.clone());
    let profiles = archiving.list_profiles().await?;

    if profiles.is_empty() {
        println!("No archive profile configured.");
        return Ok(());
    }

    for profile in profiles {
        let status = ArchiveRunStatus::load(&state.config.path.jobs_path, &profile.name)
            .await
            .unwrap_or_default();
        let last_run = status
            .last_run
            .map_or_else(|| "never".to_string(), |t| t.to_rfc3339());

        println!(
            "{} [{}] format={:?} destination={:?} schedule={:?} last_run={last_run}",
            profile.name,
            if profile.enabled {
                "enabled"
            } else {
                "disabled"
            },
            profile.format,
            profile.destination,
            profile.schedule_cron,
        );
    }

    Ok(())
}

/// Verifies a tar-family archive's checksum file against the archive
/// currently on disk.
///
/// # Errors
/// Returns an error if the profile is unknown, is not a tar-family profile,
/// has no checksum file on disk, or if the recomputed checksum doesn't
/// match.
pub async fn verify_archive_profile(
    state: &CliServiceState,
    profile_name: &str,
    hostname: &str,
) -> Result<()> {
    let archiving = ArchivingConfig::new(state.config.clone());
    let profile = archiving
        .get_profile(profile_name)
        .await?
        .ok_or_else(|| eyre!("Unknown archive profile: {profile_name}"))?;

    let archive_path = archive_path_for(&profile.destination, hostname, profile.format)
        .map_err(|_| eyre!("Profile '{profile_name}' uses the 'dir' format — verify only applies to tar-family profiles"))?;
    let checksum_path = checksum_path_for(&archive_path);

    let expected = tokio::fs::read_to_string(&checksum_path)
        .await
        .wrap_err_with(|| format!("No checksum file found at {checksum_path:?}"))?;
    let expected = expected
        .split_whitespace()
        .next()
        .ok_or_else(|| eyre!("Checksum file {checksum_path:?} is empty"))?;

    let actual = sha256_hex_of_file(&archive_path)
        .await
        .wrap_err_with(|| format!("Failed to hash {archive_path:?}"))?;

    if actual == expected {
        println!("OK  {archive_path:?}");
        Ok(())
    } else {
        println!("MISMATCH  {archive_path:?}");
        println!("  expected: {expected}");
        println!("  actual:   {actual}");
        Err(eyre!("Checksum mismatch for {archive_path:?}"))
    }
}

/// Runs an archive profile immediately, regardless of whether it is enabled
/// or due — this is both the manual `ws_console archive run` entry point and
/// the exact command a USB-hotplug udev rule would invoke.
///
/// # Errors
/// Returns an error if the profile is unknown, if no host resolves, or if
/// writing the archive for a selected host fails.
pub async fn run_archive_profile(
    state: &CliServiceState,
    profile_name: &str,
    host: Option<&str>,
) -> Result<()> {
    let archiving = ArchivingConfig::new(state.config.clone());
    let profile = archiving
        .get_profile(profile_name)
        .await?
        .ok_or_else(|| eyre!("Unknown archive profile: {profile_name}"))?;

    let hosts = match host {
        Some(host) => vec![host.to_string()],
        None => {
            let all_hosts = state.hosts.list_hosts().await?;
            profile.host_selection.resolve(&all_hosts)?
        }
    };

    if hosts.is_empty() {
        info!("No host selected for archive profile '{profile_name}'");
        return Ok(());
    }

    let cancel_token = crate::cancel::cancellation_token_with_ctrl_c();
    let hosts_total = hosts.len();
    let mut failed_hosts = Vec::new();

    for hostname in hosts {
        let Some(backup) = state.backups.get_last_backup(&hostname).await else {
            info!("No completed backup for host '{hostname}', skipping");
            continue;
        };

        // Errors are caught and logged per host rather than propagated with `?` — a manual
        // export across many hosts should keep going on the ones it can still reach, same as
        // the scheduled equivalent (`handle_archive_run`), instead of a single problem host
        // silently aborting every host after it with no indication the rest were skipped.
        let write = |write_token| async {
            match profile.format {
                ArchiveFormat::Tar(_)
                | ArchiveFormat::TarGz(_)
                | ArchiveFormat::TarXz(_)
                | ArchiveFormat::TarZstd(_) => {
                    let output = write_host_tar_archive(
                        &state.backups,
                        &state.config.path.pool_path,
                        &hostname,
                        &backup,
                        &profile.destination,
                        profile.format,
                        None,
                        write_token,
                    )
                    .await
                    .wrap_err_with(|| format!("Failed to archive host '{hostname}'"))?;

                    info!("Archived {hostname} -> {:?}", output.archive_path);
                    if let Some(checksum_path) = output.checksum_path {
                        info!("Checksum written to {checksum_path:?}");
                    }
                }
                ArchiveFormat::Dir => {
                    let output = sync_host_dir_archive(
                        &state.backups,
                        &state.config.path.pool_path,
                        &hostname,
                        &backup,
                        &profile.destination,
                        None,
                        write_token,
                    )
                    .await
                    .wrap_err_with(|| format!("Failed to sync host '{hostname}'"))?;

                    info!(
                        "Synced {hostname} -> {:?} (+{} ~{} -{}{})",
                        output.destination,
                        output.added,
                        output.modified,
                        output.removed,
                        if output.skipped > 0 || output.cancelled {
                            format!(
                                ", {} skipped{}",
                                output.skipped,
                                if output.cancelled { ", cancelled" } else { "" }
                            )
                        } else {
                            String::new()
                        }
                    );
                }
            }
            Ok(())
        };
        // Same lock as `job_worker`: a scheduled run may be writing there right now.
        let host_result: Result<()> = with_destination_lock(
            &state.config.redis_url(),
            &profile.destination,
            &hostname,
            &cancel_token,
            write,
        )
        .await;

        if let Err(err) = host_result {
            error!("{err:#}");
            failed_hosts.push(hostname);
        }

        if cancel_token.is_cancelled() {
            break;
        }
    }

    if failed_hosts.is_empty() {
        Ok(())
    } else {
        Err(eyre!(
            "Archive profile '{profile_name}' completed with {}/{hosts_total} host(s) failed: {}",
            failed_hosts.len(),
            failed_hosts.join(", ")
        ))
    }
}

/// Dry-runs a `dir`-mode profile's next sync for one host: prints what would
/// be added/modified/removed without touching the destination.
///
/// # Errors
/// Returns an error if the profile is unknown, is not a `dir`-format
/// profile, has no completed backup for `hostname`, or if a manifest cannot
/// be read.
pub async fn diff_archive_profile(
    state: &CliServiceState,
    profile_name: &str,
    hostname: &str,
) -> Result<()> {
    let archiving = ArchivingConfig::new(state.config.clone());
    let profile = archiving
        .get_profile(profile_name)
        .await?
        .ok_or_else(|| eyre!("Unknown archive profile: {profile_name}"))?;

    if !matches!(profile.format, ArchiveFormat::Dir) {
        return Err(eyre!(
            "Profile '{profile_name}' is not a 'dir' format profile — diff only applies there"
        ));
    }

    let backup = state
        .backups
        .get_last_backup(&hostname)
        .await
        .ok_or_else(|| eyre!("No completed backup for host '{hostname}'"))?;

    let entries = diff_host_dir_archive(&state.backups, hostname, &backup, &profile.destination)
        .await
        .wrap_err_with(|| format!("Failed to diff host '{hostname}'"))?;

    let term = Term::stdout();
    if entries.is_empty() {
        term.write_line("No changes.")?;
        return Ok(());
    }

    for journal_entry in entries {
        let entry_type = journal_entry.entry_type();
        let Some(manifest) = journal_entry.manifest else {
            continue;
        };
        let path = manifest.path();
        let size = HumanBytes(manifest.size());

        match entry_type {
            EntryType::Add => {
                term.write_line(&style(format!("+{path:?} {size}")).green().to_string())?;
            }
            EntryType::Modify => {
                term.write_line(&style(format!("*{path:?} {size}")).yellow().to_string())?;
            }
            EntryType::Remove => {
                term.write_line(&style(format!("-{path:?} {size}")).red().to_string())?;
            }
            EntryType::SnapshotInfo => {}
        }
    }

    Ok(())
}

/// These tests need a Valkey/Redis server (`REDIS_HOST`).
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Local;
    use std::{path::Path, sync::Arc};
    use tokio_util::sync::CancellationToken;
    use woodstock::config::{Backup, BackupStatus, Backups, Configuration, Hosts, Scheduler};

    fn completed_backup() -> Backup {
        Backup {
            id: uuid::Uuid::now_v7(),
            number: 1,
            status: BackupStatus::Completed,
            start_date: Local::now(),
            end_date: Some(Local::now()),
            error_count: 0,
            error_message: None,
            file_count: 0,
            new_file_count: 0,
            removed_file_count: 0,
            modified_file_count: 0,
            existing_file_count: 0,
            file_size: 0,
            new_file_size: 0,
            modified_file_size: 0,
            existing_file_size: 0,
            compressed_file_size: 0,
            new_compressed_file_size: 0,
            modified_compressed_file_size: 0,
            existing_compressed_file_size: 0,
            speed: 0.0,
            agent_version: None,
        }
    }

    async fn state_with_one_backup(root: &Path, hostname: &str) -> CliServiceState {
        let config = Arc::new(Configuration::from_backup_path(root.to_path_buf()));
        let scheduler = Arc::new(Scheduler::new(config.clone()));
        let state = CliServiceState {
            hosts: Arc::new(Hosts::new(config.clone(), scheduler)),
            backups: Arc::new(Backups::new(config.clone())),
            resolver: None,
            config,
        };

        let config_path = &state.config.path.config_path;
        tokio::fs::create_dir_all(config_path).await.unwrap();
        let profile = format!(
            "- name: manual\n  hostSelection: {{ mode: all }}\n  scheduleCron: \"0 0 3 * * * *\"\n  \
             destination: {}/archive\n  format: {{ type: tar }}\n",
            root.display()
        );
        tokio::fs::write(&state.config.path.config_path_archiving, profile)
            .await
            .unwrap();

        state
            .backups
            .add_or_replace_backup(hostname, &completed_backup())
            .await
            .unwrap();
        state
    }

    #[tokio::test]
    async fn a_manual_run_does_not_write_where_another_run_is_writing() {
        let tmp = tempfile::tempdir().unwrap();
        let hostname = tmp.path().file_name().unwrap().to_string_lossy();
        let state = state_with_one_backup(tmp.path(), &hostname).await;

        let destination = tmp.path().join("archive");
        let archive = destination.join(format!("{hostname}.tar"));

        with_destination_lock(
            &state.config.redis_url(),
            &destination,
            &hostname,
            &CancellationToken::new(),
            |_| async {
                let error = run_archive_profile(&state, "manual", Some(&hostname))
                    .await
                    .unwrap_err();
                assert!(error.to_string().contains(&*hostname), "{error}");
                assert!(!archive.exists());
                Ok(())
            },
        )
        .await
        .unwrap();

        run_archive_profile(&state, "manual", Some(&hostname))
            .await
            .unwrap();
        assert!(archive.exists());
    }
}
