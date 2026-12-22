//! Scheduling of the archive profiles, driven by the scanner loop of `bin/scheduler.rs`.

use std::{path::Path, sync::Arc};

use chrono::{DateTime, Duration as ChronoDuration, Local};
use tokio::sync::Mutex;
use tracing::{info, warn};
use woodstock::archiving::ArchiveRunStatus;
use woodstock::config::ArchivingConfig;
use woodstock::utils::cron_due::next_due_at;

use crate::jobs::{
    decision::{get_next_attempt, set_next_attempt, SchedulingConfig},
    producers::Producers,
    scanner_status::{ScannerWakeupReason, ScannerWakeupReasonCategory},
};

/// Cooldown identifier for one archive profile, passed to [`get_next_attempt`]/
/// [`set_next_attempt`].
fn archive_profile_attempt_key(profile_name: &str) -> String {
    format!("archive-profile:{profile_name}")
}

/// Checks every enabled archive profile's due-ness and enqueues a run for those that are
/// due — the scanner-loop equivalent of the former `cron-archive` Apalis worker's body,
/// now driven by [`next_due_at`] instead of a fixed 5-minute tick.
///
/// Every attempt records a cooldown, like `try_schedule_host` for the hosts: the profile
/// stays due until its run ends, and would otherwise be enqueued again as fast as
/// `wakeup_floor_secs`. The job waiting longer than that cooldown in the queue is enqueued a
/// second time; `handle_archive_run` skips the duplicate.
pub async fn check_and_enqueue_due_archives(
    archiving_config: &ArchivingConfig,
    jobs_path: &Path,
    producers: &Arc<Mutex<Producers>>,
    redis_client: &redis::Client,
    scheduling_config: &SchedulingConfig,
    now: DateTime<Local>,
) {
    let profiles = match archiving_config.list_profiles().await {
        Ok(profiles) => profiles,
        Err(e) => {
            warn!("Scanner: failed to load archiving.yml: {e}");
            return;
        }
    };

    let refused_until =
        now + ChronoDuration::seconds(scheduling_config.retry_backoff_on_refusal_secs);
    let enqueued_until =
        now + ChronoDuration::seconds(scheduling_config.retry_backoff_after_success_secs);

    for profile in profiles {
        if !profile.enabled {
            continue;
        }

        let attempt_key = archive_profile_attempt_key(&profile.name);
        if let Some(retry_at) = get_next_attempt(redis_client, &attempt_key).await {
            if retry_at > now {
                continue;
            }
        }

        // Checked before `last_run` is read, not after: a run persists `last_run` and only
        // then releases its lock, so a profile found free here has an up-to-date `last_run`.
        match archiving_config.is_running(&profile.name).await {
            Ok(false) => {}
            Ok(true) => {
                set_next_attempt(redis_client, &attempt_key, refused_until, scheduling_config)
                    .await;
                continue;
            }
            Err(e) => {
                warn!(
                    "Scanner: failed to check whether archive profile '{}' is running: {e}",
                    profile.name
                );
                continue;
            }
        }

        let status = ArchiveRunStatus::load(jobs_path, &profile.name)
            .await
            .unwrap_or_default();

        let due = match next_due_at(&profile.schedule_cron, status.last_run, now) {
            Ok(Some(due_at)) => due_at <= now,
            Ok(None) => false,
            Err(e) => {
                warn!("Scanner: skipping archive profile '{}': {e}", profile.name);
                continue;
            }
        };

        if !due {
            continue;
        }

        let mut prod = producers.lock().await;
        let next_attempt = match prod
            .enqueue_archive_profile(archiving_config, &profile.name, false)
            .await
        {
            // last_run is intentionally NOT persisted here: this only records that the
            // job was successfully handed to Apalis, not that it actually ran — a
            // worker crash before pickup would otherwise silently skip this profile for
            // the rest of its cron cycle. It's persisted instead at the job's actual
            // completion, in `handle_archive_run` (server-rs/src/jobs/workers.rs).
            Ok(Some(job_id)) => {
                info!(
                    "Archive profile '{}' due: enqueued job {job_id}",
                    profile.name
                );
                enqueued_until
            }
            Ok(None) => {
                info!(
                    "Archive profile '{}' due: no host matched its selection, nothing enqueued",
                    profile.name
                );
                refused_until
            }
            Err(e) => {
                tracing::error!("Failed to enqueue archive profile '{}': {e}", profile.name);
                refused_until
            }
        };
        set_next_attempt(redis_client, &attempt_key, next_attempt, scheduling_config).await;
    }
}

/// When the scanner should next wake up for an archive profile: the earliest due date of the
/// enabled profiles, never before `floor`. `None` if no profile has one.
pub async fn next_archive_wakeup(
    archiving_config: &ArchivingConfig,
    jobs_path: &Path,
    redis_client: &redis::Client,
    now: DateTime<Local>,
    floor: DateTime<Local>,
) -> Option<(DateTime<Local>, ScannerWakeupReason)> {
    use ScannerWakeupReasonCategory::*;

    let mut winner: Option<(DateTime<Local>, ScannerWakeupReason)> = None;

    match archiving_config.list_profiles().await {
        Ok(profiles) => {
            for profile in profiles {
                if !profile.enabled {
                    continue;
                }
                let last_run = ArchiveRunStatus::load(jobs_path, &profile.name)
                    .await
                    .unwrap_or_default()
                    .last_run;
                let due_at = match next_due_at(&profile.schedule_cron, last_run, now) {
                    Ok(Some(due_at)) => due_at,
                    Ok(None) => continue,
                    Err(e) => {
                        warn!(
                            "Scanner: invalid schedule for archive profile '{}': {e}",
                            profile.name
                        );
                        continue;
                    }
                };

                let mut candidate = due_at;
                let mut reason = ScannerWakeupReason::new(ArchiveProfileDue, profile.name.clone());
                let attempt_key = archive_profile_attempt_key(&profile.name);
                if let Some(next_attempt) = get_next_attempt(redis_client, &attempt_key).await {
                    if next_attempt > candidate {
                        candidate = next_attempt;
                        reason =
                            ScannerWakeupReason::new(ArchiveProfileBackoff, profile.name.clone());
                    }
                }
                if candidate < floor {
                    candidate = floor;
                    reason =
                        ScannerWakeupReason::new(ArchiveProfileCappedByFloor, profile.name.clone());
                }
                if winner.as_ref().is_none_or(|(cur, _)| candidate < *cur) {
                    winner = Some((candidate, reason));
                }
            }
        }
        Err(e) => warn!("Scanner: failed to load archiving.yml: {e}"),
    }

    winner
}
