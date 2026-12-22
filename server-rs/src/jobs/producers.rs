//! Producteurs de jobs (scanner wakeup, événements, nightly)

use std::sync::Arc;

use apalis_redis::RedisStorage;
use eyre::Result;

use crate::jobs::archive_claim::{claim_for_queued_job, release_claim};
use crate::jobs::storage::{enqueue, enqueue_with_id, new_job_id};
use chrono::Local;
use tracing::{debug, instrument, warn};
use uuid::Uuid;
use woodstock::config::{ArchivingConfig, BackupStatus, Backups, Hosts};
use woodstock::server::backup::retention::get_backups_to_delete;

use crate::jobs::progress::{JobKind, ProgressPublisher};
use crate::jobs::redis_retry;
use crate::jobs::types::*;

/// What became of a request to run an archive profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveEnqueueOutcome {
    /// Enqueued, with the id of the job.
    Enqueued(String),
    /// Nothing to archive: the profile no longer exists, or selects no host.
    NoHostSelected,
    /// Refused: a run of this profile is already queued or running.
    AlreadyActive,
}

/// Contrat minimal pour les producteurs, pour faciliter les tests
#[derive(Clone)]
pub struct Producers {
    pub hosts: Arc<Hosts>,
    pub backups: Arc<Backups>,
    pub schedule_storage: RedisStorage<ScheduleQueueJob>,
    pub backup_storage: RedisStorage<BackupQueueJob>,
    pub interactive_storage: RedisStorage<RestoreJobData>,
    pub maintenance_storage: RedisStorage<MaintenanceJobData>,
    pub archive_storage: RedisStorage<ArchiveJobData>,
    pub progress_publisher: ProgressPublisher,
    pub redis_client: redis::Client,
}

impl Producers {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        hosts: Arc<Hosts>,
        backups: Arc<Backups>,
        schedule_storage: RedisStorage<ScheduleQueueJob>,
        backup_storage: RedisStorage<BackupQueueJob>,
        interactive_storage: RedisStorage<RestoreJobData>,
        maintenance_storage: RedisStorage<MaintenanceJobData>,
        archive_storage: RedisStorage<ArchiveJobData>,
        progress_publisher: ProgressPublisher,
        redis_client: redis::Client,
    ) -> Self {
        Self {
            hosts,
            backups,
            schedule_storage,
            backup_storage,
            interactive_storage,
            maintenance_storage,
            archive_storage,
            progress_publisher,
            redis_client,
        }
    }

    /// Enqueue un backup pour un host, en respectant l'unicité (parité TS)
    /// Implémentation: clé garde Redis backup::{host} via SET NX PX 30s, puis push si acquise.
    #[instrument(skip(self))]
    pub async fn enqueue_backup_unique(
        &mut self,
        host: &str,
        force: bool,
    ) -> Result<Option<String>> {
        // Clé d'unicité identique à TS
        let key = backup_unique_key(host);
        // Fenêtre de 30 secondes pour éviter le rebond
        let ttl_ms: u64 = 30_000;
        let redis_client = self.redis_client.clone();
        // Retries a fresh connection+SET up to 2 more times on a transient Redis hiccup
        // (e.g. `broken pipe`) before giving up, instead of silently losing the enqueue.
        let context = format!("enqueue_backup_unique({host})");
        let (ok, retries): (Option<String>, u32) =
            redis_retry::retry_transient_with_attempts(&context, || {
                let redis_client = redis_client.clone();
                let key = key.clone();
                async move {
                    let mut conn =
                        woodstock::utils::redis_connection::multiplexed(&redis_client).await?;
                    redis::cmd("SET")
                        .arg(&[&key, "1", "NX", "PX", &ttl_ms.to_string()])
                        .query_async(&mut conn)
                        .await
                }
            })
            .await?;

        if ok.is_some() {
            let config = self.hosts.get_host(host).await?;
            let (next_number, previous_id) = match self.backups.get_last_backup(&host).await {
                Some(last) => (last.number + 1, Some(last.id)),
                None => (0, None),
            };

            let backup_job_data = BackupJobData {
                host: host.to_string(),
                config,
                id: Uuid::now_v7(),
                number: next_number,
                previous_id,
                ip: None,
                start_date: None,
                force,
            };
            let data = BackupQueueJob::Save(backup_job_data.clone());
            let id = enqueue(&mut self.backup_storage, data).await?;

            self.progress_publisher
                .create_job_best_effort(&id, JobKind::with_backup(backup_job_data), Some(&host))
                .await;

            Ok(Some(id))
        } else if retries == 0 {
            // Genuine contention: the dedup key was already held on our very first attempt —
            // an equivalent job was legitimately enqueued recently by someone else.
            debug!("{context}: skipped, an equivalent job was already enqueued recently");
            Ok(None)
        } else {
            // Reached `None` only after at least one retry: the first SET NX may have
            // actually landed server-side, with only its reply lost to us (the scenario
            // retry_transient exists to paper over) — in that case this host's due backup
            // was silently dropped for this cycle, not legitimately deduplicated. Can't tell
            // the two apart from here, so flag it loudly instead of staying silent.
            warn!(
                "{context}: SET NX returned no-op after {retries} retry(ies) — possibly a lost \
                 acknowledgment from an earlier successful attempt, which would silently drop \
                 this host's due backup for this cycle instead of genuine contention"
            );
            Ok(None)
        }
    }

    /// Enqueue un job de suppression de backup
    #[instrument(skip(self))]
    pub async fn enqueue_remove(
        &mut self,
        host: &str,
        backup_id: Uuid,
        backup_number: usize,
    ) -> Result<String> {
        let remove_job_data = RemoveJobData {
            host: host.to_string(),
            id: backup_id,
            number: backup_number,
            ..Default::default()
        };
        let data = BackupQueueJob::Remove(remove_job_data.clone());
        let id = enqueue(&mut self.backup_storage, data).await?;

        self.progress_publisher
            .create_job_best_effort(&id, JobKind::with_remove(remove_job_data), Some(&host))
            .await;

        Ok(id)
    }

    /// Enqueue un job de restauration (interactive)
    #[instrument(skip(self, job))]
    pub async fn enqueue_restore(&mut self, job: RestoreJobData) -> Result<String> {
        let id = enqueue(&mut self.interactive_storage, job.clone()).await?;

        self.progress_publisher
            .create_job_best_effort(&id, JobKind::with_restore(job.clone()), Some(&job.host))
            .await;

        Ok(id)
    }

    /// Enqueue un job fsck (vérification de pool)
    #[instrument(skip(self))]
    pub async fn enqueue_fsck(&mut self, dry_run: bool, verify_chunks: bool) -> Result<String> {
        let fsck_job_data = FsckJobData {
            dry_run,
            verify_chunks,
        };
        let data = MaintenanceJobData::Fsck(fsck_job_data.clone());
        let id = enqueue(&mut self.maintenance_storage, data).await?;

        self.progress_publisher
            .create_job_best_effort(&id, JobKind::with_fsck(fsck_job_data), None)
            .await;

        Ok(id)
    }

    /// Enqueue un job de stats (interactive queue ou maintenance selon TS). Ici maintenance.
    #[instrument(skip(self))]
    pub async fn enqueue_stats(&mut self) -> Result<String> {
        let stats_job_data = StatsJobData::default();
        let data = MaintenanceJobData::Stats(stats_job_data.clone());
        let id = enqueue(&mut self.maintenance_storage, data).await?;

        self.progress_publisher
            .create_job_best_effort(&id, JobKind::with_stats(stats_job_data), None)
            .await;

        Ok(id)
    }

    /// Enqueue un job de cleanup_refcnt (maintenance)
    #[instrument(skip(self))]
    pub async fn enqueue_cleanup_refcnt(&mut self) -> Result<String> {
        let cleanup_refcnt_job_data = CleanupRefcntJobData::default();
        let data = MaintenanceJobData::CleanupRefcnt(cleanup_refcnt_job_data.clone());
        let id = enqueue(&mut self.maintenance_storage, data).await?;

        self.progress_publisher
            .create_job_best_effort(
                &id,
                JobKind::with_cleanup_refcnt(cleanup_refcnt_job_data),
                None,
            )
            .await;

        Ok(id)
    }

    /// Enqueue un job d'archivage pour un (profil, hôte) donné.
    ///
    /// Ne vérifie PAS `profile.enabled` — appelée aussi bien par le tick cron
    /// (qui ne sélectionne que les profils actifs et échus) que par un
    /// déclenchement manuel (CLI/GraphQL/udev), qui doit fonctionner même si
    /// le profil est désactivé — exactement comme `enqueue_backup_unique`
    /// ignore `schedule.activated`.
    /// Enqueues a single archive job covering `hostnames`, archived
    /// sequentially by the worker — not one job per host, so a profile
    /// drives its destination disk one host at a time rather than seeking
    /// across it from N concurrent jobs.
    ///
    /// Refused while a run of the same profile is queued or running, whatever
    /// the hosts of either run (see [`crate::jobs::archive_claim`]).
    #[instrument(skip(self))]
    pub async fn enqueue_archive_run(
        &mut self,
        profile_name: &str,
        hostnames: Vec<String>,
    ) -> Result<ArchiveEnqueueOutcome> {
        if hostnames.is_empty() {
            return Ok(ArchiveEnqueueOutcome::NoHostSelected);
        }

        let id = new_job_id();
        if !claim_for_queued_job(&self.redis_client, profile_name, &id).await? {
            return Ok(ArchiveEnqueueOutcome::AlreadyActive);
        }

        let archive_job_data = ArchiveRunJobData {
            profile_name: profile_name.to_string(),
            hostnames,
        };
        let data = ArchiveJobData::Run(archive_job_data.clone());
        if let Err(e) = enqueue_with_id(&mut self.archive_storage, &id, data).await {
            if let Err(e) = release_claim(&self.redis_client, profile_name, &id).await {
                warn!("Failed to release the claim on archive profile '{profile_name}': {e}");
            }
            return Err(e);
        }

        // No single `host` — this job spans every host in `hostnames`. The
        // host currently being archived is reported through the progress
        // payload's `current_host` instead as the run advances.
        self.progress_publisher
            .create_job_best_effort(&id, JobKind::with_archive(archive_job_data), None)
            .await;

        Ok(ArchiveEnqueueOutcome::Enqueued(id))
    }

    /// Résout la sélection de machines d'un profil d'archivage et enqueue un
    /// unique job séquentiel les couvrant toutes. Utilisée par le tick cron
    /// d'archivage ainsi que par tout déclenchement manuel qui ne cible pas
    /// un hôte précis (`host: None`).
    ///
    /// Rien n'est enqueué si le profil n'existe plus ou ne sélectionne aucun hôte
    /// (`NoHostSelected`), ni si un run de ce profil est déjà en file ou en cours
    /// (`AlreadyActive`).
    ///
    /// # Errors
    /// Retourne une erreur si la configuration ne peut pas être lue ou si Redis est
    /// injoignable.
    #[instrument(skip(self, archiving))]
    pub async fn enqueue_archive_profile(
        &mut self,
        archiving: &ArchivingConfig,
        profile_name: &str,
    ) -> Result<ArchiveEnqueueOutcome> {
        let profile = archiving.get_profile(profile_name).await?;
        let Some(profile) = profile else {
            return Ok(ArchiveEnqueueOutcome::NoHostSelected);
        };

        let all_hosts = self.hosts.list_hosts().await?;
        let hosts = profile.host_selection.resolve(&all_hosts)?;

        self.enqueue_archive_run(profile_name, hosts).await
    }

    /// Applique la politique de rétention pour un hôte : calcule les sauvegardes à supprimer
    /// selon la politique configurée, et enqueue un job `Remove` pour chacune.
    ///
    /// `exclude_id` — UUID d'une sauvegarde à ne jamais supprimer (ex: backup qui vient d'être créé).
    ///
    /// Retourne le nombre de jobs de suppression enqueués.
    #[instrument(skip(self))]
    pub async fn enforce_retention_for_host(
        &mut self,
        host: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<usize> {
        let backups = self.backups.get_backups(host).await;

        // Re-enqueue any backup already stuck in a Removing state (interrupted
        // job whose retries were exhausted). Without this, they would remain
        // stuck indefinitely since the retention algorithm only considers
        // Completed backups.
        let stuck: Vec<Uuid> = backups
            .iter()
            .filter(|b| matches!(b.status, BackupStatus::Removing(_)))
            .map(|b| b.id)
            .collect();
        let stuck_count = enqueue_retention_removals(
            host,
            &backups,
            stuck,
            &mut self.backup_storage,
            Some(&self.progress_publisher),
        )
        .await;

        let policy = self.hosts.get_schedule(host).await?.backup_to_keep;

        let Some(policy) = policy else {
            return Ok(stuck_count);
        };

        let now = Local::now();
        let mut to_delete = get_backups_to_delete(&backups, &policy, now);

        if let Some(excluded) = exclude_id {
            to_delete.retain(|&id| id != excluded);
        }

        let retention_count = enqueue_retention_removals(
            host,
            &backups,
            to_delete,
            &mut self.backup_storage,
            Some(&self.progress_publisher),
        )
        .await;

        Ok(stuck_count + retention_count)
    }
}

/// Enqueue un job `Remove` pour chaque backup de la liste `to_delete`.
///
/// Cette free function est la brique partagée entre :
/// - [`Producers::enforce_retention_for_host`] (appelée depuis une mutation GraphQL)
/// - [`crate::jobs::workers::JobExecutors::enforce_retention_policy`] (appelée post-backup)
///
/// Retourne le nombre de jobs enqueués avec succès.
pub(crate) async fn enqueue_retention_removals(
    host: &str,
    backups: &[woodstock::config::Backup],
    to_delete: Vec<Uuid>,
    storage: &mut apalis_redis::RedisStorage<BackupQueueJob>,
    progress: Option<&ProgressPublisher>,
) -> usize {
    let mut enqueued = 0usize;
    for backup_id in to_delete {
        let backup_number = backups
            .iter()
            .find(|b| b.id == backup_id)
            .map_or(0, |b| b.number);

        let remove_data = RemoveJobData {
            host: host.to_string(),
            id: backup_id,
            number: backup_number,
            ..Default::default()
        };

        match enqueue(storage, BackupQueueJob::Remove(remove_data.clone())).await {
            Ok(id) => {
                if let Some(publi) = progress {
                    let _ = publi
                        .create_job(&id, JobKind::with_remove(remove_data), Some(host))
                        .await;
                }
                enqueued += 1;
            }
            Err(e) => {
                tracing::warn!(
                    "Failed to enqueue retention removal for {}/{}: {}",
                    host,
                    backup_id,
                    e
                );
            }
        }
    }
    enqueued
}
