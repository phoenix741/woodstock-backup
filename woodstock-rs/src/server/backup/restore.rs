use eyre::Result;
use futures::{pin_mut, StreamExt};
use std::{collections::HashMap, path::Path, sync::Arc, time::SystemTime};
use tokio::{
    io::AsyncReadExt,
    sync::{mpsc, Mutex},
};
use tokio_util::sync::CancellationToken;
use tracing::{error, info, Instrument};
use uuid::Uuid;

use super::super::client::Client;
use crate::{
    config::{Backups, Configuration, Context, BUFFER_SIZE, DEFAULT_CHANNEL_BUFFER_SIZE},
    event::Information,
    events::append_events,
    manifest::{Manifest, ManifestGuard},
    restore_file_request,
    server::progression::BackupProgression,
    utils::path::{path_to_vec, vec_to_path},
    Event, EventBackupInformation, EventSource, EventStatus, EventStep, EventType, FileManifest,
    RestoreFileRequest,
};

/// Whether `path` is one of a Windows host, such as `C:` or `D:\\data`.
fn is_windows_path(path: &str) -> bool {
    path.contains('\\')
        || matches!(path.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
}

/// Sends `entry` to the agent, with its content if it is a file. Returns `false` if the
/// agent is no longer listening.
async fn send_entry(
    tx: &mpsc::Sender<RestoreFileRequest>,
    entry: &FileManifest,
    pool_path: &Path,
) -> bool {
    info!("Restore file: {:?}", entry.path());

    let request = restore_file_request::Request::Manifest(entry.clone());
    if !send_request(tx, request).await {
        return false;
    }

    if entry.is_regular_file() {
        let reader = entry.open_from_pool(pool_path);
        pin_mut!(reader);

        let mut buffer = vec![0; BUFFER_SIZE];
        while let Ok(size) = reader.read(&mut buffer).await {
            if size == 0 {
                break;
            }
            let request = restore_file_request::Request::Chunk(buffer[..size].to_vec());
            if !send_request(tx, request).await {
                return false;
            }
        }
    }
    true
}

async fn send_request(
    tx: &mpsc::Sender<RestoreFileRequest>,
    request: restore_file_request::Request,
) -> bool {
    let request = RestoreFileRequest {
        request: Some(request),
    };
    tx.send(request)
        .await
        .inspect_err(|err| error!("Failed to send restore request: {err}"))
        .is_ok()
}

pub struct BackupRestore<Clt: Client> {
    /// The unique identifier for the restore operation.
    uuid: Vec<u8>,
    /// The client responsible for the restore operation.
    client: Clt,
    /// The hostname associated with the restore operation.
    hostname: String,
    /// The UUID v7 identifier of the backup being restored.
    backup_id: Uuid,
    /// A map tracking the maximum progress for each task.
    progress_max: Arc<Mutex<HashMap<String, u64>>>,
    /// The progression state of the restore operation.
    progression: Arc<Mutex<BackupProgression>>,
    /// Knows the links of the shares restored so far: they are all restored in the same
    /// directory, so the link of one matters to the others.
    guard: Mutex<ManifestGuard>,
    /// The source of events for the restore operation.
    source: EventSource,

    /// The configuration for the restore operation.
    config: Arc<Configuration>,
    /// The backups configuration.
    backups: Arc<Backups>,
    /// Cancelled when the user requests to stop this restore. Checked once
    /// per file in the transfer loop, and consulted by `close()` to record
    /// the right outcome — restore has no persisted `Backup.status`, so this
    /// event log entry is the only durable record of a cancelled restore.
    cancel_token: CancellationToken,
}

impl<Clt: Client> BackupRestore<Clt> {
    /// Creates a new instance of `BackupRestore`.
    ///
    /// # Arguments
    /// * `client` - The client used for restoration.
    /// * `hostname` - The hostname of the backup to restore.
    /// * `backup_id` - The UUID v7 identifier of the backup to restore.
    /// * `backup_number` - The sequential display number of the backup.
    /// * `ctxt` - The context containing the event source.
    /// * `config` - The configuration for the backup system.
    ///
    /// # Returns
    ///
    /// A new instance of `BackupRestore`.
    pub fn new(
        client: Clt,
        hostname: &str,
        backup_id: Uuid,
        ctxt: &Context,

        config: Arc<Configuration>,
        backups: Arc<Backups>,
        cancel_token: CancellationToken,
    ) -> Self {
        let destination_directory = backups.get_backup_destination_directory(hostname, backup_id);

        info!(
            "Initialize client for restauration {hostname}/{backup_id} in {destination_directory:?}"
        );
        let uuid = Uuid::new_v4();
        let uuid = uuid.as_bytes().to_vec();

        BackupRestore {
            uuid,
            client,
            hostname: hostname.to_string(),
            backup_id,
            progress_max: Arc::new(Mutex::new(HashMap::new())),
            progression: Arc::new(Mutex::new(BackupProgression::default())),
            guard: Mutex::new(ManifestGuard::new([Path::new("")])),
            source: ctxt.source,
            config,
            backups,
            cancel_token,
        }
    }

    /// Retrieves the current progression state.
    ///
    /// # Returns
    ///
    /// The current `BackupProgression` state.
    pub async fn progress(&self) -> BackupProgression {
        *self.progression.lock().await
    }

    /// Fetches the sequential backup number from backup.yml.
    async fn backup_number(&self) -> usize {
        self.backups
            .get_backup(&self.hostname, self.backup_id)
            .await
            .map(|b| b.number)
            .unwrap_or(0)
    }

    /// Authenticates the client with the provided password.
    ///
    /// # Arguments
    /// * `password` - The password for authentication.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the authentication succeeds.
    /// * `Err(eyre::Report)` if an error occurs during authentication.
    ///
    /// # Errors
    ///
    /// Returns an error if the authentication fails.
    pub async fn authenticate(&self, password: &str) -> Result<()> {
        info!("Authenticate to the server");

        self.client.authenticate(password).await?;

        Ok(())
    }

    /// Prepares the restoration process for a specific share.
    ///
    /// # Arguments
    /// * `share` - The share to prepare for restoration.
    /// * `selection` - The list of files to restore.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the preparation succeeds.
    /// * `Err(eyre::Report)` if an error occurs during preparation.
    ///
    /// # Errors
    ///
    /// Returns an error if the preparation fails.
    pub async fn prepare_restoration<P: AsRef<Path>>(
        &self,
        share: &str,
        selection: &[P],
    ) -> Result<u64> {
        let hostname = self.hostname.clone();
        let backup_id = self.backup_id;

        let manifest = self.backups.get_manifest(&hostname, backup_id, share);

        let selection = selection
            .iter()
            .map(|p| p.as_ref().to_path_buf())
            .collect::<Vec<_>>();

        let entries = manifest.read_manifest_entries();
        pin_mut!(entries);

        let mut progression = BackupProgression::default();

        while let Some(entry) = entries.next().await {
            // Check if the entry is on the selection list
            let path = entry.path();
            if !selection.iter().any(|p| path.starts_with(p)) {
                continue;
            }

            progression.progress_max += entry.size();
        }

        {
            let mut progress_max = self.progress_max.lock().await;
            progress_max.insert(share.to_string(), progression.progress_max);
        }
        self.progression.lock().await.progress_max = progression.progress_max;

        self.create_event_restore_start(&[share]).await?;

        Ok(progression.progress_max)
    }

    /// Restores files for a specific share to a destination directory.
    ///
    /// The entries whose path leaves `destination_directory`, by itself or through a link
    /// of the backup, are logged and not restored. The links that the machine has and the
    /// backup does not know are followed.
    ///
    /// # Arguments
    /// * `share` - The share to restore.
    /// * `destination_directory` - The directory to restore files to.
    /// * `selection` - The list of files to restore.
    /// * `chunk_tx` - An optional channel for sending progress updates.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the restoration succeeds.
    /// * `Err(eyre::Report)` if an error occurs during restoration.
    ///
    /// # Errors
    ///
    /// Returns an error if the restoration fails.
    pub async fn restore<P: AsRef<Path>, P2: AsRef<Path>>(
        &self,
        share: &str,
        destination_directory: P,
        selection: &[P2],
        chunk_tx: Option<mpsc::Sender<BackupProgression>>,
    ) -> Result<()> {
        info!("Restore backup to {:?}", destination_directory.as_ref());

        let pool_path = self.config.path.pool_path.clone();
        let hostname = self.hostname.clone();
        let backup_id = self.backup_id;

        let manifest = self.backups.get_manifest(&hostname, backup_id, share);

        let destination_directory = destination_directory.as_ref().to_path_buf();
        let selection = selection
            .iter()
            .map(|p| p.as_ref().to_path_buf())
            .collect::<Vec<_>>();

        let local_progression = BackupProgression {
            progress_max: {
                let progress_max = self.progress_max.lock().await;
                progress_max.get(share).copied().unwrap_or_default()
            },
            ..BackupProgression::default()
        };
        let local_progression = Arc::new(Mutex::new(local_progression));
        let progression = local_progression.clone();

        let guard = self
            .guard_for(&manifest, share, &destination_directory)
            .await;

        let (tx, rx) = tokio::sync::mpsc::channel(DEFAULT_CHANNEL_BUFFER_SIZE);
        let cancel_token = self.cancel_token.clone();
        let share_owned = share.to_string();

        tokio::spawn(
            async move {
                let entries = manifest.read_manifest_entries();
                pin_mut!(entries);

                while let Some(mut entry) = entries.next().await {
                    // Checked once per file: stops sending further files as
                    // soon as a cancel is requested, while leaving files
                    // already fully sent (and acked by the agent) in place.
                    if cancel_token.is_cancelled() {
                        info!("Restore cancelled by user, stopping share {share_owned:?} early");
                        break;
                    }

                    // Check if the entry is on the selection list
                    let path = entry.path();
                    if !selection.iter().any(|p| path.starts_with(p)) {
                        continue;
                    }

                    match guard.check(Path::new(""), &entry) {
                        Ok(relative) => {
                            entry.path = path_to_vec(destination_directory.join(relative));
                            if !send_entry(&tx, &entry, &pool_path).await {
                                break;
                            }
                        }
                        Err(err) => error!("Skipping {path:?} in restore: {err}"),
                    }

                    {
                        let mut local_progression = local_progression.lock().await;
                        local_progression.progress_current += entry.size();
                        local_progression.file_size += entry.size();
                        local_progression.file_count += 1;

                        if let Some(chunk_tx) = &chunk_tx {
                            if let Err(e) = chunk_tx.send(*local_progression).await {
                                error!("Failed to send file progression: {}", e);
                            }
                        }
                    }
                }
            }
            .in_current_span(),
        );

        let responses = self
            .client
            .restore_file(tokio_stream::wrappers::ReceiverStream::new(rx));
        pin_mut!(responses);

        while let Some(response) = responses.next().await {
            match response {
                Ok(reply) => {
                    if reply.restored {
                        info!("Restored file: {:?}", vec_to_path(&reply.path));
                    } else {
                        error!(
                            "Failed to restore file: {:?}, message: {}",
                            vec_to_path(&reply.path),
                            reply.message
                        );
                    }
                }
                Err(e) => {
                    error!("Error during file restoration: {}", e);
                }
            }
        }

        {
            let local_progression = progression.lock().await;

            let mut global_progression = self.progression.lock().await;
            global_progression.progress_current += local_progression.progress_current;
            global_progression.file_size += local_progression.file_size;
            global_progression.file_count += local_progression.file_count;
        }

        Ok(())
    }

    /// Adds the links of `manifest` to the ones already known, and returns the result.
    ///
    /// All of them count, selected or not: another restore may have put them in place.
    async fn guard_for(
        &self,
        manifest: &Manifest,
        share: &str,
        destination_directory: &Path,
    ) -> ManifestGuard {
        let windows_names =
            is_windows_path(share) || is_windows_path(&destination_directory.to_string_lossy());

        let mut guard = self.guard.lock().await;
        *guard = std::mem::take(&mut *guard).with_windows_names(windows_names);

        let entries = manifest.read_manifest_entries();
        pin_mut!(entries);
        while let Some(entry) = entries.next().await {
            if self.cancel_token.is_cancelled() {
                break; // nothing more will be sent
            }
            guard.register(Path::new(""), &entry);
        }
        guard.clone()
    }

    /// Closes the restoration process.
    ///
    /// `failure_message` is `Some(..)` when the transfer itself failed (as opposed to being
    /// cancelled) — it drives both the agent-side abort signal and the logged event status.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the operation succeeds.
    /// * `Err(eyre::Report)` if an error occurs during closure.
    ///
    /// # Errors
    ///
    /// Returns an error if the closure fails.
    pub async fn close(&self, failure_message: Option<&str>) -> Result<()> {
        info!("Close restore");

        let cancelled = self.cancel_token.is_cancelled();
        // A real failure also needs to tell the agent to finalize/abort its snapshot, same
        // as a user cancel — only a clean, fully successful restore should not.
        self.client
            .close(cancelled || failure_message.is_some())
            .await?;

        // Restore has no persisted `Backup.status` (unlike a backup), so this event log
        // entry is the only durable record of whether the user cancelled it, or it failed
        // outright — check the same token consulted throughout the transfer loop.
        let (event_status, error_messages) = if cancelled {
            (EventStatus::Cancelled, Vec::new())
        } else if let Some(message) = failure_message {
            (EventStatus::GenericError, vec![message.to_string()])
        } else {
            (EventStatus::Success, Vec::new())
        };

        self.create_event_restore_end(&[], event_status, error_messages)
            .await?;

        Ok(())
    }

    /// Creates an event indicating the start of the restoration process.
    ///
    /// # Arguments
    /// * `shares` - The shares being restored.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the event creation succeeds.
    /// * `Err(eyre::Report)` if an error occurs during event creation.
    ///
    /// # Errors
    ///
    /// Returns an error if the event creation fails.
    pub async fn create_event_restore_start(&self, shares: &[&str]) -> Result<()> {
        let event = Event {
            id: self.uuid.clone(),
            event_type: EventType::Restore as i32,
            step: EventStep::Start as i32,
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)?
                .as_secs(),
            source: self.source as i32,
            user: String::new(),
            error_messages: Vec::new(),
            status: EventStatus::None as i32,

            information: Some(Information::Backup(EventBackupInformation {
                hostname: self.hostname.clone(),
                number: self.backup_number().await as u64,
                share_path: shares.iter().map(|s| (*s).to_string()).collect(),
                id: self.backup_id.to_string(),
            })),
        };

        append_events(&self.config, &self.config.path.events_path, &[&event]).await?;

        Ok(())
    }

    /// Creates an event indicating the end of the restoration process.
    ///
    /// # Arguments
    /// * `status` - The status of the restoration process.
    ///
    /// # Returns
    ///
    /// * `Ok(())` if the event creation succeeds.
    /// * `Err(eyre::Report)` if an error occurs during event creation.
    ///
    /// # Errors
    ///
    /// Returns an error if the event creation fails.
    pub async fn create_event_restore_end(
        &self,
        shares: &[&str],
        status: EventStatus,
        error_messages: Vec<String>,
    ) -> Result<()> {
        let event = Event {
            id: self.uuid.clone(),
            event_type: EventType::Restore as i32,
            step: EventStep::End as i32,
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)?
                .as_secs(),
            source: self.source as i32,
            user: String::new(),
            error_messages,
            status: status as i32,

            information: Some(Information::Backup(EventBackupInformation {
                hostname: self.hostname.clone(),
                number: self.backup_number().await as u64,
                share_path: shares.iter().map(|s| (*s).to_string()).collect(),
                id: self.backup_id.to_string(),
            })),
        };

        append_events(&self.config, &self.config.path.events_path, &[&event]).await?;

        Ok(())
    }
}
