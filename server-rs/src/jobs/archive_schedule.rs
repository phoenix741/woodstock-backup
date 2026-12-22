//! Scheduling of the archive profiles, driven by the scanner loop of `bin/scheduler.rs`.

use std::{path::Path, sync::Arc};

use chrono::{DateTime, Duration as ChronoDuration, Local};
use tokio::sync::Mutex;
use tracing::{info, warn};
use woodstock::archiving::ArchiveRunStatus;
use woodstock::config::ArchivingConfig;
use woodstock::utils::cron_due::next_due_at;

use crate::jobs::{
    archive_claim::claim_expires_in,
    decision::{get_next_attempt, set_next_attempt, SchedulingConfig},
    producers::{ArchiveEnqueueOutcome, Producers},
    scanner_status::{ScannerWakeupReason, ScannerWakeupReasonCategory},
};

/// Cooldown identifier for one archive profile, passed to [`get_next_attempt`]/
/// [`set_next_attempt`].
fn archive_profile_attempt_key(profile_name: &str) -> String {
    format!("archive-profile:{profile_name}")
}

/// Time left on the claim of the run queued or in progress for `profile_name`, if any. An
/// unreachable Redis reads as "none": enqueuing needs Redis too, and has its own backoff.
async fn active_run_expires_in(
    redis_client: &redis::Client,
    profile_name: &str,
) -> Option<ChronoDuration> {
    match claim_expires_in(redis_client, profile_name).await {
        Ok(ttl) => ttl.and_then(|ttl| ChronoDuration::from_std(ttl).ok()),
        Err(e) => {
            warn!("Scanner: failed to read the claim on archive profile '{profile_name}': {e}");
            None
        }
    }
}

/// Checks every enabled archive profile's due-ness and enqueues a run for those that are
/// due — the scanner-loop equivalent of the former `cron-archive` Apalis worker's body,
/// now driven by [`next_due_at`] instead of a fixed 5-minute tick.
///
/// A failure to enqueue records a cooldown (mirroring `try_schedule_host`'s refusal backoff for hosts) instead of leaving
/// the profile permanently "due": without it, the next scanner iteration would recompute
/// the exact same due-ness and retry as fast as `wakeup_floor_secs` until the underlying
/// failure clears.
///
/// A profile already queued or running is left alone: it stays due until its run ends.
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
        // then releases its claim, so a profile found free here has an up-to-date `last_run`.
        if active_run_expires_in(redis_client, &profile.name)
            .await
            .is_some()
        {
            continue;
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
        match prod
            .enqueue_archive_profile(archiving_config, &profile.name)
            .await
        {
            // last_run is intentionally NOT persisted here: this only records that the
            // job was successfully handed to Apalis, not that it actually ran — a
            // worker crash before pickup would otherwise silently skip this profile for
            // the rest of its cron cycle. It's persisted instead at the job's actual
            // completion, in `handle_archive_run` (server-rs/src/jobs/workers.rs).
            Ok(ArchiveEnqueueOutcome::Enqueued(job_id)) => {
                info!(
                    "Archive profile '{}' due: enqueued job {job_id}",
                    profile.name
                );
            }
            Ok(ArchiveEnqueueOutcome::NoHostSelected) => info!(
                "Archive profile '{}' due: no host matched its selection, nothing enqueued",
                profile.name
            ),
            Ok(ArchiveEnqueueOutcome::AlreadyActive) => info!(
                "Archive profile '{}' due: a run is already queued or in progress",
                profile.name
            ),
            Err(e) => {
                tracing::error!("Failed to enqueue archive profile '{}': {e}", profile.name);
                set_next_attempt(
                    redis_client,
                    &attempt_key,
                    now + ChronoDuration::seconds(scheduling_config.retry_backoff_on_refusal_secs),
                    scheduling_config,
                )
                .await;
            }
        }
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
                // The due date of a profile already queued or running is in the past until its
                // run ends: following it would wake the scanner up at every `floor`. Look
                // again at the next fire, as if the run ended now, or when its claim expires
                // if it is lost.
                let active_until = active_run_expires_in(redis_client, &profile.name)
                    .await
                    .map(|expires_in| now + expires_in);
                let last_run = match active_until {
                    Some(_) => Some(now),
                    None => {
                        ArchiveRunStatus::load(jobs_path, &profile.name)
                            .await
                            .unwrap_or_default()
                            .last_run
                    }
                };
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
                if let Some(active_until) = active_until.filter(|until| *until < candidate) {
                    candidate = active_until;
                    reason = ScannerWakeupReason::new(ArchiveProfileBackoff, profile.name.clone());
                }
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
