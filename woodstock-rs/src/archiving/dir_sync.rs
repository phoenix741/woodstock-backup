//! Incremental `dir` archiving format: mirrors a backup's share/file tree
//! onto a plain destination directory, touching only what actually changed
//! since the last sync.
//!
//! Each share keeps an archive manifest at the destination root
//! (`<dest>/<hostname>/<mangled_share>.manifest`) recording the state that
//! was last successfully synced there. On each run, that archive manifest is diffed
//! against the backup's current share manifest (via
//! [`crate::manifest::generate_compare_stream_from_manifests`]'s engine) and only the
//! resulting `Add`/`Modify`/`Remove` entries are applied — no full re-copy.
//!
//! The archive manifest is trusted: a change made to the mirror by something
//! else than a run is not looked for. What the content of a manifest designates
//! is only accessed through a [`ConfinedDir`], so that it cannot make a run
//! touch anything out of `<dest>/<hostname>`. The archive manifests are read and
//! written at their own path, which no entry of a backup can take.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use eyre::{Result, WrapErr};
use futures::{future, pin_mut, stream, Stream, StreamExt};
use tokio::sync::mpsc;
use tokio::task::{spawn_blocking, JoinHandle};
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn, Instrument};

use super::archive_reader_worker_count;
use super::confined_dir::{ConfinedDir, OnDisk};
use super::failure::{shown_path, SkippedEntries};
use super::fs_materialize;
use super::mirror_layout::MirrorLayout;
use super::tar_writer::ArchiveProgressCounters;
use crate::config::{Backup, Backups, DEFAULT_CHANNEL_BUFFER_SIZE};
use crate::manifest::{compare_index_with_manifest, IndexManifest, Manifest, ManifestChange};
use crate::proto::save_file;
use crate::utils::compression::CompressionFormat;
use crate::utils::path::{mangle, safe_share_prefix};
use crate::{EntryType, FileManifest, FileManifestJournalEntry, FileManifestType, SourceOs};

/// Summary of one `dir`-mode sync run for a host.
#[derive(Debug, Clone, Default)]
pub struct DirSyncOutput {
    pub destination: PathBuf,
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    /// Entries that failed to materialize/remove, or that were refused
    /// because of their path, and were `error!`-logged — when non-zero for a
    /// share, those specific entries are excluded from that share's committed
    /// archive manifest (see [`sync_host_dir_archive`]) so the next run retries just
    /// them, instead of silently treating them as done.
    pub skipped: SkippedEntries,
    /// Entries of the backup, plus the removals attempted: what
    /// [`Self::skipped`] is a part of.
    pub entries_total: u64,
    /// Whether the run stopped early because of a user cancel — some shares
    /// may not have been processed at all.
    pub cancelled: bool,
}

/// Archive manifest path for `share` at `dest_root` — also used by
/// `ws_console archive diff` to dry-run the same comparison.
#[must_use]
pub fn archive_manifest(dest_root: &Path, share: &str) -> Manifest {
    Manifest::new(&mangle(share), dest_root)
}

/// Loads the archive manifest of a share, empty before its first run.
///
/// The versions that did not check the paths may have let an entry of the
/// share `/` take its place: reading a FIFO, for instance, would never end.
async fn load_archive_manifest(
    host_dir: Option<&ConfinedDir>,
    archive_manifest: &Manifest,
) -> Result<IndexManifest<FileManifest>> {
    let (Some(host_dir), Some(name)) = (host_dir, archive_manifest.manifest_path.file_name())
    else {
        return Ok(IndexManifest::new());
    };
    if host_dir.inspect(Path::new(name))? != OnDisk::File {
        return Ok(IndexManifest::new());
    }

    // Not `load_index`: it also applies a journal, a file that the share `/` may have
    // written beside the archive manifests.
    Ok(archive_manifest.load_index_without_journal().await)
}

/// Replaces the archive manifest of a share.
async fn save_archive_manifest(
    host_dir: &ConfinedDir,
    archive_manifest: &Manifest,
    entries: impl Stream<Item = FileManifest>,
) -> Result<()> {
    if let Some(name) = archive_manifest.manifest_path.file_name().map(Path::new) {
        // The rename that ends `save_file` replaces anything but a directory.
        if host_dir.inspect(name)? == OnDisk::Directory {
            host_dir.remove(name)?;
        }
    }
    save_file(
        &archive_manifest.manifest_path,
        entries,
        true,
        CompressionFormat::Zstd,
    )
    .await
}

/// One `Add`/`Modify` entry dispatched to a [`materialize_lane`] worker.
struct MaterializeTask {
    /// Relative to the directory of the host.
    path: PathBuf,
    change: ManifestChange,
}

/// The permissions of a directory, applied once its content is complete.
type DirPermission = (PathBuf, u32, SourceOs);

/// Outcome of one `Add`/`Modify` entry, reported back to
/// [`aggregate_materialize_results`] — including a skip (failed,
/// `error!`-logged entry) with the manifest path it targeted and the entry
/// that was there before, which the caller needs to write the new archive
/// manifest (see [`sync_share`]).
enum MaterializeOutcome {
    Applied {
        entry_type: EntryType,
        dir_permission: Option<DirPermission>,
    },
    Skipped {
        path: PathBuf,
        /// Where it should have been in the directory of the host, and why it is not
        /// there. `None` if the run was cancelled before.
        failure: Option<(PathBuf, eyre::Report)>,
        previous: Option<Box<FileManifest>>,
    },
}

impl MaterializeOutcome {
    fn skipped(change: ManifestChange, failure: Option<(PathBuf, eyre::Report)>) -> Self {
        Self::Skipped {
            path: change.manifest.path(),
            failure,
            previous: change.previous,
        }
    }
}

/// What a share's run did, whoever did it.
#[derive(Default)]
struct ShareTotals {
    added: usize,
    modified: usize,
    removed: usize,
    skipped: SkippedEntries,
    entries_total: u64,
    /// Manifest paths of the `Add`/`Modify` that are not on the disk, with
    /// the entry that a `Modify` was to replace.
    failed: HashMap<PathBuf, Option<Box<FileManifest>>>,
    /// Entries whose `Remove` failed: they are still on the disk.
    not_removed: Vec<FileManifest>,
    dir_permissions: Vec<DirPermission>,
}

/// What every part of a share's run needs.
#[derive(Clone)]
struct ShareContext {
    host_dir: Arc<ConfinedDir>,
    pool_path: PathBuf,
    hostname: String,
    share: String,
    progress: Option<Arc<ArchiveProgressCounters>>,
    cancel_token: CancellationToken,
}

/// The parallel [`materialize_lane`] workers of a share, fed round-robin.
struct Lanes {
    dispatch_txs: Vec<mpsc::Sender<MaterializeTask>>,
    next: usize,
    handles: Vec<JoinHandle<()>>,
    totals: JoinHandle<ShareTotals>,
}

impl Lanes {
    fn spawn(context: &ShareContext) -> Self {
        let (results_tx, results_rx) = mpsc::channel(DEFAULT_CHANNEL_BUFFER_SIZE);

        // Captured before crossing into `spawn_blocking`'s fresh OS thread,
        // which does not inherit the current tracing span — `materialize_lane`
        // instruments its own driving future with it so `JobLogLayer` still
        // routes its `error!`/`warn!` calls to this job's log file.
        let span = tracing::Span::current();

        let mut dispatch_txs = Vec::new();
        let mut handles = Vec::new();
        for _ in 0..archive_reader_worker_count() {
            let (dispatch_tx, dispatch_rx) = mpsc::channel(DEFAULT_CHANNEL_BUFFER_SIZE);
            dispatch_txs.push(dispatch_tx);
            let (context, results_tx, span) = (context.clone(), results_tx.clone(), span.clone());
            handles.push(spawn_blocking(move || {
                materialize_lane(dispatch_rx, &context, &results_tx, span);
            }));
        }
        drop(results_tx); // `results_rx` closes once every lane above finishes

        Self {
            dispatch_txs,
            next: 0,
            handles,
            totals: tokio::spawn(aggregate_materialize_results(results_rx)),
        }
    }

    /// Hands `task` to the next lane. Returns `false` if that lane died: its
    /// panic surfaces in [`Self::finish`].
    async fn dispatch(&mut self, task: MaterializeTask) -> bool {
        let lane = self.next % self.dispatch_txs.len();
        self.next += 1;
        self.dispatch_txs[lane].send(task).await.is_ok()
    }

    /// Waits until everything dispatched has been processed.
    async fn finish(self) -> Result<ShareTotals> {
        drop(self.dispatch_txs);
        for lane_joined in future::join_all(self.handles).await {
            lane_joined?; // propagate a lane-thread panic
        }
        Ok(self.totals.await?)
    }
}

/// Applies `changes`: the `Add`/`Modify` entries fan out across the
/// [`Lanes`] (pool reads + decompression, the actual bottleneck), the
/// `Remove` entries are applied here, one by one, once all the lanes are done.
///
/// No order is needed between the `Add`/`Modify`: each targets a distinct
/// path, and none is the parent of another. The directories that something
/// else was in the way of have already been put in place (see
/// [`sync_share`]), the missing ones are created by whichever lane comes
/// first, and the entries below anything else than a directory are refused.
///
/// Waiting for the lanes before the first `Remove` costs nothing, since
/// [`compare_index_with_manifest`] streams all of them last. It is needed: a
/// directory that becomes a link is removed with its content by a lane, while
/// the diff also has a `Remove` for each of its former children. These then
/// find nothing left to remove, and never go through the new link.
///
/// Stops picking up new entries as soon as the cancel token fires — already
/// dispatched tasks still drain through their lanes (see
/// [`materialize_lane`]), but nothing new starts.
async fn apply_changes(
    changes: impl Stream<Item = ManifestChange>,
    layout: &MirrorLayout,
    context: &ShareContext,
) -> Result<ShareTotals> {
    let ShareContext {
        hostname, share, ..
    } = context;
    let mut lanes = Lanes::spawn(context);
    let mut refused = Vec::new();
    let share_root = safe_share_prefix(share);
    let mut refused_summary = SkippedEntries::default();

    pin_mut!(changes);
    let mut first_removal = None;
    while let Some(change) = changes.next().await {
        if context.cancel_token.is_cancelled() {
            break;
        }
        if change.entry_type == EntryType::Remove {
            first_removal = Some(change);
            break;
        }
        match layout.check(&change.manifest) {
            Ok(None) => {} // written by a deeper share
            Ok(Some(path)) => {
                if !lanes.dispatch(MaterializeTask { path, change }).await {
                    break;
                }
            }
            Err(err) => {
                let path = change.manifest.path();
                error!("Skipping {path:?} in dir archive for {hostname} (share {share}): {err:#}");
                refused_summary.record(&shown_path(&share_root, &path), &err);
                refused.push((path, change.previous));
            }
        }
    }

    let mut totals = lanes.finish().await?;
    totals.skipped.merge(refused_summary);
    totals.entries_total = layout.entries_total();
    totals.failed.extend(refused);

    let mut next = first_removal;
    while let Some(ManifestChange { manifest, .. }) = next {
        if context.cancel_token.is_cancelled() {
            break;
        }
        let (result, forgotten) = match layout.check_removal(&manifest) {
            Ok(None) => {
                next = changes.next().await;
                continue;
            }
            Ok(Some(path)) => {
                let host_dir = context.host_dir.clone();
                let removed = spawn_blocking(move || host_dir.remove(&path)).await?;
                (removed.map_err(Into::into), false)
            }
            // It was archived elsewhere, if at all: nothing to retry.
            Err(refusal) => (Err(refusal), true),
        };
        totals.entries_total += 1;
        match result {
            Ok(()) => totals.removed += 1,
            Err(err) => {
                let path = manifest.path();
                error!(
                    "Skipping removal of {path:?} in dir archive for {hostname} (share {share}): {err:#}"
                );
                totals.skipped.record(&shown_path(&share_root, &path), &err);
                if !forgotten {
                    totals.not_removed.push(manifest);
                }
            }
        }
        next = changes.next().await;
    }

    Ok(totals)
}

/// One of the N parallel materialize lane workers spawned by [`Lanes`].
/// Pulls `Add`/`Modify` tasks from its own dispatch channel and materializes
/// each one via [`fs_materialize::materialize_entry`] — the same pool-chunk
/// decompression bottleneck `tar_writer`'s reader workers parallelize, reused
/// here via the same `FileManifest::open_from_pool` path. A change of
/// permissions alone does not touch the content.
///
/// Runs on its own blocking-pool thread, driven by `Handle::block_on`, for
/// the same reason `tar_writer::run_reader_worker` does: decompression is
/// CPU-bound work happening inline in an `AsyncRead::poll_read`, and running
/// it on a shared async worker thread would steal time from other tasks on
/// the same runtime.
///
/// Checked once per task, like `tar_writer::run_writer`'s own `cancel_token`
/// check: once `cancel_token` fires, every task still queued on this lane is
/// reported [`MaterializeOutcome::Skipped`] rather than materialized —
/// consistent with a real failure, so the caller (see
/// [`sync_host_dir_archive`]) treats a cancelled run exactly like a
/// partially-failed one.
fn materialize_lane(
    mut dispatch_rx: mpsc::Receiver<MaterializeTask>,
    context: &ShareContext,
    results_tx: &mpsc::Sender<MaterializeOutcome>,
    span: tracing::Span,
) {
    let handle = tokio::runtime::Handle::current();
    handle.block_on(
        async move {
            while let Some(MaterializeTask { path, change }) = dispatch_rx.recv().await {
                let outcome = if context.cancel_token.is_cancelled() {
                    MaterializeOutcome::skipped(change, None)
                } else {
                    materialize(context, path, change).await
                };
                if results_tx.send(outcome).await.is_err() {
                    return; // coordinator gone — nothing more to usefully report
                }
            }
        }
        .instrument(span),
    );
}

async fn materialize(
    context: &ShareContext,
    path: PathBuf,
    change: ManifestChange,
) -> MaterializeOutcome {
    let entry = &change.manifest;
    let result = if change.permissions_only {
        fs_materialize::set_permissions(entry, &context.host_dir, &path)
    } else {
        fs_materialize::materialize_entry(entry, &context.host_dir, &path, &context.pool_path).await
    };
    if let Err(err) = result {
        error!(
            "Skipping {path:?} in dir archive for {} (share {}): {err:#}",
            context.hostname, context.share
        );
        return MaterializeOutcome::skipped(change, Some((path, err)));
    }

    if let Some(progress) = &context.progress {
        progress
            .bytes
            .fetch_add(change.transfer_size(), Ordering::Relaxed);
        progress.files.fetch_add(1, Ordering::Relaxed);
    }
    MaterializeOutcome::Applied {
        entry_type: change.entry_type,
        dir_permission: (entry.file_mode() == FileManifestType::Directory)
            .then(|| (path, entry.mode(), entry.source_os())),
    }
}

/// Drains `results_rx` (fed by every [`materialize_lane`] worker) into the
/// totals of the share. Runs concurrently with the lanes (via `tokio::spawn`)
/// so the results channel never backs up and blocks a lane mid-materialize.
async fn aggregate_materialize_results(
    mut results_rx: mpsc::Receiver<MaterializeOutcome>,
) -> ShareTotals {
    let mut totals = ShareTotals::default();
    while let Some(outcome) = results_rx.recv().await {
        match outcome {
            MaterializeOutcome::Applied {
                entry_type,
                dir_permission,
            } => {
                if entry_type == EntryType::Add {
                    totals.added += 1;
                } else {
                    totals.modified += 1;
                }
                totals.dir_permissions.extend(dir_permission);
            }
            MaterializeOutcome::Skipped {
                path,
                failure,
                previous,
            } => {
                if let Some((path, err)) = failure {
                    totals.skipped.record(&path, &err);
                }
                totals.failed.insert(path, previous);
            }
        }
    }
    totals
}

/// Syncs every share of `hostname`'s `backup` into
/// `<destination_dir>/<hostname>/<share>/...`, applying only the diff
/// between each share's archive manifest and its current backup manifest.
///
/// `progress`, if given, has its `bytes`/`files` counters bumped by each
/// `Add`/`Modify` entry as it is materialized — the same
/// [`ArchiveProgressCounters`] type [`crate::archiving::tar_writer::write_host_tar_archive`]
/// uses, so `workers.rs` can track both archive formats through one counter
/// without a per-format special case.
///
/// `cancel_token` is checked per-entry inside [`apply_changes`] and
/// [`materialize_lane`], like `tar_writer::write_host_tar_archive` — a
/// cancel stops the share currently syncing without waiting for the whole
/// host, and no further share is started.
///
/// # Errors
/// Returns an error if a manifest cannot be read or written, or if
/// `<destination_dir>/<hostname>` is not a directory (`destination_dir` itself
/// may be a link). On error, the archive manifest of the
/// share being processed is not replaced (see the limit below).
///
/// Without an `Err`, a share whose entries were all applied gets its
/// archive manifest fully replaced by `backup_manifest`. If some entries were
/// skipped (see [`DirSyncOutput::skipped`]), the archive manifest is still
/// committed, minus exactly those entries (plus the old entry of a failed
/// `Remove` or `Modify` whose old version is still on the disk, so that it is
/// removed once it leaves the backup) — one stuck entry no longer freezes the
/// rest of the share's progress. Only a cancelled run (see
/// [`DirSyncOutput::cancelled`]) skips the commit entirely: [`apply_changes`]
/// stops consuming the diff stream immediately on cancel, so entries further
/// down it were never even looked at, and there's no way to tell which of
/// `backup_manifest`'s entries those were.
///
/// # Limit
/// After a cancel, an error or a crash, the share keeps its previous archive
/// manifest although a part of the changes is already on the disk. The next run
/// applies them again if the backup still has them. It does not see what the
/// interrupted run wrote or removed if the backup has since come back to what the
/// archive manifest says: a file that was added, then left the backup, stays; one that was
/// changed or removed, then came back as it was, is not written again.
pub async fn sync_host_dir_archive(
    backups: &Backups,
    pool_path: &Path,
    hostname: &str,
    backup: &Backup,
    destination_dir: &Path,
    progress: Option<Arc<ArchiveProgressCounters>>,
    cancel_token: CancellationToken,
) -> Result<DirSyncOutput> {
    let dest_root = destination_dir.join(hostname);
    let share_paths = backups.get_backup_share_paths(hostname, backup.id).await;
    let host_dir = ConfinedDir::create(destination_dir, hostname)
        .wrap_err_with(|| format!("Cannot use {dest_root:?} as an archive directory"))?;
    let host_dir = Arc::new(host_dir);

    let mut output = DirSyncOutput {
        destination: dest_root.clone(),
        ..Default::default()
    };

    for share in &share_paths {
        let context = ShareContext {
            host_dir: host_dir.clone(),
            pool_path: pool_path.to_path_buf(),
            hostname: hostname.to_string(),
            share: share.clone(),
            progress: progress.clone(),
            cancel_token: cancel_token.clone(),
        };
        let backup_manifest = backups.get_manifest(hostname, backup.id, share);
        let archive_manifest = archive_manifest(&dest_root, share);

        let totals =
            sync_share(&context, &share_paths, &backup_manifest, &archive_manifest).await?;
        output.added += totals.added;
        output.modified += totals.modified;
        output.removed += totals.removed;
        output.skipped.merge(totals.skipped);
        output.entries_total += totals.entries_total;
        if cancel_token.is_cancelled() {
            output.cancelled = true;
            break;
        }
    }

    info!(
        "dir-mode archive sync for {hostname} -> {:?}: +{} ~{} -{} (skipped {}{})",
        output.destination,
        output.added,
        output.modified,
        output.removed,
        output.skipped.total(),
        if output.cancelled { ", cancelled" } else { "" }
    );

    Ok(output)
}

async fn sync_share(
    context: &ShareContext,
    all_shares: &[String],
    backup_manifest: &Manifest,
    archive_manifest: &Manifest,
) -> Result<ShareTotals> {
    let ShareContext {
        host_dir,
        hostname,
        share,
        cancel_token,
        ..
    } = context;

    let layout = MirrorLayout::read(backup_manifest, share, all_shares, cancel_token).await?;
    if cancel_token.is_cancelled() {
        return Ok(ShareTotals::default());
    }
    let index = load_archive_manifest(Some(host_dir), archive_manifest).await?;

    let in_the_way = layout.in_the_way(&index);
    let share_root = layout.share_root().to_path_buf();
    let ready_dir = host_dir.clone();
    let still_in_the_way =
        spawn_blocking(move || make_way(&ready_dir, &share_root, in_the_way)).await?;

    let changes = compare_index_with_manifest(index, backup_manifest.clone(), |entry| {
        layout.check(entry).is_err()
    });
    let mut totals = apply_changes(changes, &layout, context).await?;

    // Deepest first, so an ancestor's permissions are only tightened
    // after every path underneath it has already been created. Safe to
    // run only now, after every lane and every removal: nothing is
    // written in this share any more.
    let mut dir_permissions = std::mem::take(&mut totals.dir_permissions);
    let permissions_dir = host_dir.clone();
    spawn_blocking(move || {
        dir_permissions.sort_by_key(|(path, _, _)| std::cmp::Reverse(path.components().count()));
        for (path, mode, source_os) in dir_permissions {
            fs_materialize::set_directory_permissions(&permissions_dir, &path, mode, source_os);
        }
    })
    .await?;

    // Commit an archive manifest reflecting what's actually on disk, not an
    // all-or-nothing "every entry landed" gate: a single stuck entry
    // must not freeze the rest of the share's progress forever (it used
    // to — one skip meant the whole share re-diffed from scratch every
    // run). `backup_manifest`'s entries minus whatever failed to
    // Add/Modify is what's really there; a failed `Remove` or `Modify`
    // leaves the old version physically present too, so its old entry
    // is carried forward instead of dropped, or no later diff would
    // notice that it still needs removing.
    //
    // Skipped only on `cancelled`: `apply_changes` breaks out of the
    // diff stream immediately on cancel, so entries further down that
    // stream never got an outcome (`Applied` or `Skipped`) at all —
    // there is no way to tell which of `backup_manifest`'s entries they
    // were, so a partial commit can't be built safely.
    let skipped = totals.skipped.total();
    let plural = if skipped == 1 { "y" } else { "ies" };
    if cancel_token.is_cancelled() {
        warn!(
            "dir archive for {hostname} (share {share}): archive manifest not updated \
             (cancelled, {skipped} entr{plural} skipped) — next run will retry"
        );
        return Ok(totals);
    }

    let previous: Vec<_> = totals
        .failed
        .values_mut()
        .filter_map(Option::take)
        .map(|entry| *entry)
        .collect();
    let previous = still_in_the_way
        .into_iter()
        .filter(|entry| !totals.failed.contains_key(&entry.path()))
        .chain(previous)
        .collect::<Vec<_>>();
    let checked_dir = host_dir.clone();
    let (layout, not_replaced) = spawn_blocking(move || {
        let not_replaced = previous
            .into_iter()
            .filter(|entry| layout.is_still_there(entry, &checked_dir))
            .collect::<Vec<_>>();
        (layout, not_replaced)
    })
    .await?;

    let survivors = backup_manifest.read_manifest_entries().filter(|entry| {
        let written_here =
            !layout.is_left_to_deeper_share(entry) && !totals.failed.contains_key(&entry.path());
        future::ready(written_here)
    });
    let left_in_place = not_replaced.into_iter().chain(totals.not_removed.drain(..));
    save_archive_manifest(
        host_dir,
        archive_manifest,
        survivors.chain(stream::iter(left_in_place)),
    )
    .await?;

    if skipped > 0 {
        warn!(
            "dir archive for {hostname} (share {share}): archive manifest partially updated \
             ({skipped} entr{plural} skipped) — next run will retry just those"
        );
    }
    Ok(totals)
}

/// Puts a directory where the backup needs one and the archive has something
/// else, before anything is written below: the root of the share, whatever
/// share put something there, then the places of `in_the_way`.
///
/// Returns the entries that could not be replaced. What the backup has below
/// them then fails, and is reported.
fn make_way(
    host_dir: &ConfinedDir,
    share_root: &Path,
    in_the_way: Vec<(PathBuf, FileManifest)>,
) -> Vec<FileManifest> {
    let replace = |path: &Path| {
        let replaced = match host_dir.inspect(path) {
            // A missing directory is created with what goes in it.
            Ok(OnDisk::Directory | OnDisk::Absent) => Ok(()),
            Ok(_) => host_dir.replace_with_dir(path),
            Err(err) => Err(err),
        };
        replaced
            .inspect_err(|err| warn!("Cannot replace {path:?} with a directory: {err}"))
            .is_ok()
    };

    let mut root_and_parents: Vec<_> = share_root.ancestors().collect();
    root_and_parents.reverse();
    for path in root_and_parents {
        replace(path);
    }
    in_the_way
        .into_iter()
        .filter(|(path, _)| !replace(path))
        .map(|(_, entry)| entry)
        .collect()
}

/// Streams what a [`sync_host_dir_archive`] run would change, without
/// applying it. The entries it would refuse are left out.
fn planned_changes<'a>(
    backups: &'a Backups,
    hostname: &'a str,
    backup: &'a Backup,
    destination_dir: &'a Path,
) -> impl Stream<Item = Result<ManifestChange>> + 'a {
    async_stream::try_stream!({
        let dest_root = destination_dir.join(hostname);
        let share_paths = backups.get_backup_share_paths(hostname, backup.id).await;
        let host_dir = ConfinedDir::open(destination_dir, hostname)
            .wrap_err_with(|| format!("Cannot use {dest_root:?} as an archive directory"))?;

        for share in &share_paths {
            let backup_manifest = backups.get_manifest(hostname, backup.id, share);
            let archive_manifest = archive_manifest(&dest_root, share);
            let never_cancelled = CancellationToken::new();
            let layout =
                MirrorLayout::read(&backup_manifest, share, &share_paths, &never_cancelled).await?;
            let index = load_archive_manifest(host_dir.as_ref(), &archive_manifest).await?;

            let changes = compare_index_with_manifest(index, backup_manifest, |_| false);
            pin_mut!(changes);
            while let Some(change) = changes.next().await {
                let checked = match change.entry_type {
                    EntryType::Remove => layout.check_removal(&change.manifest),
                    _ => layout.check(&change.manifest),
                };
                match checked {
                    Ok(Some(_)) => yield change,
                    Ok(None) => {} // stays in place
                    Err(err) => warn!("{:?} (share {share}): {err}", change.manifest.path()),
                }
            }
        }
    })
}

/// Computes what a [`sync_host_dir_archive`] run would change, without
/// applying it — used for `ws_console archive diff` / dry-runs. The entries
/// that a run would refuse are only logged.
///
/// # Errors
/// Returns an error if a manifest cannot be read.
pub async fn diff_host_dir_archive(
    backups: &Backups,
    hostname: &str,
    backup: &Backup,
    destination_dir: &Path,
) -> Result<Vec<FileManifestJournalEntry>> {
    let mut entries = Vec::new();
    let changes = planned_changes(backups, hostname, backup, destination_dir);
    pin_mut!(changes);
    while let Some(change) = changes.next().await {
        entries.push(change?.into());
    }
    Ok(entries)
}

/// Sum of `Add`/`Modify` entry sizes a [`sync_host_dir_archive`] run for
/// `hostname`/`backup` would write — used to derive `dir` mode's
/// `progress_max` upfront, since (unlike tar-family) `Backup::file_size`
/// would count the whole backup rather than just the delta this run
/// actually writes. A change of permissions alone writes nothing.
///
/// # Errors
/// Returns an error if a manifest cannot be read.
pub async fn dir_diff_total_size(
    backups: &Backups,
    hostname: &str,
    backup: &Backup,
    destination_dir: &Path,
) -> Result<u64> {
    let mut total = 0;
    let changes = planned_changes(backups, hostname, backup, destination_dir);
    pin_mut!(changes);
    while let Some(change) = changes.next().await {
        total += change?.transfer_size();
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BackupStatus, Configuration, ShareRecord, ShareSnapshotMethod};
    use crate::pool::PoolChunkWrapper;
    use crate::{ChunkAlgorithm, FileManifest, FileManifestStat, FileManifestType};
    use chrono::Local;
    use uuid::Uuid;

    fn fake_backup(id: Uuid) -> Backup {
        Backup {
            id,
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

    async fn write_chunk(config: &Configuration, content: &[u8]) -> Vec<u8> {
        let mut chunk = PoolChunkWrapper::new(&config.path.pool_path, None);
        let info = chunk
            .write(
                stream::once(async { Ok(content.to_vec()) }),
                b"file.txt",
                ChunkAlgorithm::Blake3,
                CompressionFormat::Zstd,
            )
            .await
            .unwrap();
        info.sha256
    }

    async fn write_backup_manifest(
        backups: &Backups,
        hostname: &str,
        backup_id: Uuid,
        share: &str,
        file_content: &[u8],
        file_hash: &[u8],
    ) {
        let dest_dir = backups.get_backup_destination_directory(hostname, backup_id);
        tokio::fs::create_dir_all(&dest_dir).await.unwrap();

        backups
            .add_backup_share_record(
                hostname,
                backup_id,
                ShareRecord {
                    path: share.to_string(),
                    snapshot_method: ShareSnapshotMethod::None,
                    snapshot_failure_reason: None,
                },
            )
            .await
            .unwrap();

        let manifest = backups.get_manifest(hostname, backup_id, share);
        let dir_entry = FileManifest {
            path: b"dir".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Directory as i32,
                mode: 0o755,
                ..Default::default()
            }),
            ..Default::default()
        };
        let file_entry = FileManifest {
            path: b"dir/file.txt".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::RegularFile as i32,
                mode: 0o644,
                size: file_content.len() as u64,
                ..Default::default()
            }),
            chunks: vec![file_hash.to_vec()],
            hash: file_hash.to_vec(),
            ..Default::default()
        };
        save_file(
            &manifest.manifest_path,
            stream::iter(vec![dir_entry, file_entry]),
            false,
            CompressionFormat::Zstd,
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn first_sync_copies_everything_then_second_sync_is_a_no_op() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "fakehost";
        let backup_id = Uuid::now_v7();

        let content = b"hello world v1".to_vec();
        let hash = write_chunk(&config, &content).await;
        write_backup_manifest(&backups, hostname, backup_id, "/share", &content, &hash).await;

        let dest_dir = tmp.path().join("archive-out");
        let backup = fake_backup(backup_id);

        let first = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &backup,
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(first.added, 2); // "dir" + "dir/file.txt"
        assert_eq!(first.modified, 0);
        assert_eq!(first.removed, 0);

        let written = tokio::fs::read(dest_dir.join(hostname).join("share/dir/file.txt"))
            .await
            .unwrap();
        assert_eq!(written, content);

        let second = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &backup,
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(second.added, 0);
        assert_eq!(second.modified, 0);
        assert_eq!(second.removed, 0);
    }

    /// An entry that fails to materialize (here: its chunk was never
    /// written to the pool) must not be silently treated as done — it must
    /// stay excluded from the committed archive manifest so the next run's diff
    /// still sees it as an `Add` and retries it, instead of the file
    /// permanently missing from the dir-mode archive with no error and no
    /// retry (see PR #107 review, and the later partial-commit fix:
    /// `sync_host_dir_archive` used to leave the *entire* share's archive manifest
    /// uncommitted over one bad entry — it now commits everything else that
    /// did land, and only excludes the entry that didn't).
    #[tokio::test]
    async fn skipped_entry_is_excluded_from_the_committed_archive_manifest_so_next_run_retries_it()
    {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "fakehost";
        let backup_id = Uuid::now_v7();

        // A hash that was never written to the pool: `materialize_entry`
        // fails to read it, so the file entry is skipped rather than
        // applied — unlike `write_backup_manifest`'s normal use, no
        // `write_chunk` call precedes this.
        let missing_hash = vec![0xAB; 32];
        write_backup_manifest(
            &backups,
            hostname,
            backup_id,
            "/share",
            b"never actually written to the pool",
            &missing_hash,
        )
        .await;

        let dest_dir = tmp.path().join("archive-out");
        let backup = fake_backup(backup_id);

        let first = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &backup,
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(first.added, 1, "the dir entry itself still materializes");
        assert_eq!(
            first.skipped.total(),
            1,
            "the file entry with a missing pool chunk is skipped, not applied"
        );
        assert!(!first.cancelled);

        // Same still-missing chunk, second run: if the archive manifest had been
        // committed anyway (the bug this test guards against), the diff
        // would now see the file as already synced and never retry it.
        let second = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &backup,
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            second.skipped.total(),
            1,
            "the file entry, excluded from the committed archive manifest, is retried"
        );
        assert_eq!(
            second.added, 0,
            "the dir entry, already part of the committed archive manifest, must not be re-added"
        );
    }

    /// A `Remove` that fails must not be silently dropped from the new
    /// archive manifest — that would be worse than the old all-or-nothing gating: a
    /// file that was never actually deleted would permanently vanish from
    /// tracking, with `removed_file_count` at 0 and no diff ever surfacing
    /// it again. The failed entry's old record must survive into
    /// the new archive manifest so the next run's diff still emits a `Remove` for
    /// it and keeps retrying.
    ///
    /// Skipped as root: this forces the failure via the containing
    /// directory's write permission (`unlink` needs write+execute on the
    /// parent, not on the file itself) — a DAC check the kernel bypasses
    /// entirely for root, same as every other permission check in this
    /// module's tests.
    #[cfg(unix)]
    #[tokio::test]
    async fn failed_removal_keeps_its_entry_in_the_archive_manifest_so_next_run_retries_it() {
        use std::os::unix::fs::PermissionsExt;

        // SAFETY: geteuid() takes no arguments and has no preconditions.
        if unsafe { libc::geteuid() } == 0 {
            eprintln!("skipping: root bypasses the directory-write check unlink relies on");
            return;
        }

        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "fakehost";
        let dest_dir = tmp.path().join("archive-out");
        let hostname_dir = dest_dir.join(hostname).join("share/dir");

        let backup1_id = Uuid::now_v7();
        let content = b"about to become unremovable".to_vec();
        let hash = write_chunk(&config, &content).await;
        write_backup_manifest(&backups, hostname, backup1_id, "/share", &content, &hash).await;
        sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup1_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(hostname_dir.join("file.txt").exists());

        // Deny write on the containing directory: `unlink("dir/file.txt")`
        // now fails `EACCES` regardless of `file.txt`'s own mode.
        std::fs::set_permissions(&hostname_dir, std::fs::Permissions::from_mode(0o555)).unwrap();

        // Backup 2: same "dir", but "dir/file.txt" is gone from the
        // manifest — a `Remove` for it, which will fail to apply.
        let backup2_id = Uuid::now_v7();
        let backup2_dest_dir = backups.get_backup_destination_directory(hostname, backup2_id);
        tokio::fs::create_dir_all(&backup2_dest_dir).await.unwrap();
        backups
            .add_backup_share_record(
                hostname,
                backup2_id,
                ShareRecord {
                    path: "/share".to_string(),
                    snapshot_method: ShareSnapshotMethod::None,
                    snapshot_failure_reason: None,
                },
            )
            .await
            .unwrap();
        let manifest2 = backups.get_manifest(hostname, backup2_id, "/share");
        let dir_only_entry = FileManifest {
            path: b"dir".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Directory as i32,
                mode: 0o755,
                ..Default::default()
            }),
            ..Default::default()
        };
        save_file(
            &manifest2.manifest_path,
            stream::iter(vec![dir_only_entry]),
            false,
            CompressionFormat::Zstd,
        )
        .await
        .unwrap();

        let resync = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup2_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            resync.removed, 0,
            "the removal fails, it must not count as applied"
        );
        assert_eq!(resync.skipped.total(), 1);
        assert!(
            hostname_dir.join("file.txt").exists(),
            "the removal genuinely failed — the file is still there"
        );

        // Restore write permission and resync the *same* backup 2 manifest
        // again: if the failed removal's entry had been dropped from the
        // archive manifest instead of carried forward, this diff would now see
        // "already gone on both sides" and never retry it — the file would
        // silently stay behind forever with no error and no further retry.
        std::fs::set_permissions(&hostname_dir, std::fs::Permissions::from_mode(0o755)).unwrap();

        let retry = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup2_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            retry.removed, 1,
            "the carried-forward archive manifest entry must still trigger a Remove"
        );
        assert_eq!(retry.skipped.total(), 0);
        assert!(!hostname_dir.join("file.txt").exists());
    }

    #[tokio::test]
    async fn resync_only_touches_the_file_that_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "fakehost";
        let dest_dir = tmp.path().join("archive-out");

        let backup1_id = Uuid::now_v7();
        let content1 = b"hello world v1".to_vec();
        let hash1 = write_chunk(&config, &content1).await;
        write_backup_manifest(&backups, hostname, backup1_id, "/share", &content1, &hash1).await;
        sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup1_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        let backup2_id = Uuid::now_v7();
        let content2 = b"hello world v2 (changed)".to_vec();
        let hash2 = write_chunk(&config, &content2).await;
        write_backup_manifest(&backups, hostname, backup2_id, "/share", &content2, &hash2).await;

        let resync = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup2_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_eq!(resync.added, 0);
        assert_eq!(resync.modified, 1);
        assert_eq!(resync.removed, 0);

        let written = tokio::fs::read(dest_dir.join(hostname).join("share/dir/file.txt"))
            .await
            .unwrap();
        assert_eq!(written, content2);
    }

    /// This is the case that distinguishes a correct `Add`/`Modify` lane
    /// partition from a merely lucky one: an entire directory subtree
    /// disappearing (`old_dir/` and its 3 children, all `Remove`, the last
    /// one via ``ConfinedDir::remove`) in the
    /// *same* run as a large number of brand-new files spread across
    /// several materialize lanes (well beyond `archive_reader_worker_count`'s
    /// default of 4, so lanes are genuinely running concurrently, not just
    /// nominally parallel). If `Remove` were ever fanned out to a lane
    /// alongside `Add`/`Modify` instead of applied inline by
    /// `dispatch_entries`, or if the "removed paths never overlap
    /// concurrently-added paths" argument in its doc comment were wrong,
    /// this is the shape of bug that would surface: a new file silently
    /// missing, or a spurious removal/creation error logged and swallowed.
    #[tokio::test]
    async fn resync_removes_whole_subtree_while_concurrently_adding_many_new_files() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "fakehost";
        let dest_dir = tmp.path().join("archive-out");
        let share = "/share";

        async fn write_manifest_entries(
            backups: &Backups,
            hostname: &str,
            backup_id: Uuid,
            share: &str,
            entries: Vec<FileManifest>,
        ) {
            let dest_dir = backups.get_backup_destination_directory(hostname, backup_id);
            tokio::fs::create_dir_all(&dest_dir).await.unwrap();
            backups
                .add_backup_share_record(
                    hostname,
                    backup_id,
                    ShareRecord {
                        path: share.to_string(),
                        snapshot_method: ShareSnapshotMethod::None,
                        snapshot_failure_reason: None,
                    },
                )
                .await
                .unwrap();
            let manifest = backups.get_manifest(hostname, backup_id, share);
            save_file(
                &manifest.manifest_path,
                stream::iter(entries),
                false,
                CompressionFormat::Zstd,
            )
            .await
            .unwrap();
        }

        fn dir_entry(path: &str) -> FileManifest {
            FileManifest {
                path: path.as_bytes().to_vec(),
                stats: Some(FileManifestStat {
                    file_type: FileManifestType::Directory as i32,
                    mode: 0o755,
                    ..Default::default()
                }),
                ..Default::default()
            }
        }

        async fn file_entry(config: &Configuration, path: &str, content: &[u8]) -> FileManifest {
            let mut chunk = PoolChunkWrapper::new(&config.path.pool_path, None);
            let info = chunk
                .write(
                    stream::once({
                        let bytes = content.to_vec();
                        async move { Ok(bytes) }
                    }),
                    path.as_bytes(),
                    ChunkAlgorithm::Blake3,
                    CompressionFormat::Zstd,
                )
                .await
                .unwrap();
            FileManifest {
                path: path.as_bytes().to_vec(),
                stats: Some(FileManifestStat {
                    file_type: FileManifestType::RegularFile as i32,
                    mode: 0o644,
                    size: content.len() as u64,
                    ..Default::default()
                }),
                chunks: vec![info.sha256.clone()],
                hash: info.sha256,
                ..Default::default()
            }
        }

        // Backup 1: `old_dir/` with 3 children — this whole subtree is what
        // backup 2 removes.
        let backup1_id = Uuid::now_v7();
        let mut backup1_entries = vec![dir_entry("old_dir")];
        for name in ["a.txt", "b.txt", "c.txt"] {
            backup1_entries
                .push(file_entry(&config, &format!("old_dir/{name}"), b"old content").await);
        }
        write_manifest_entries(&backups, hostname, backup1_id, share, backup1_entries).await;
        sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup1_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(dest_dir.join(hostname).join("share/old_dir/a.txt").exists());

        // Backup 2: `old_dir/` is entirely gone; `new_dir/` shows up instead
        // with enough files to genuinely spread across several lanes.
        const NEW_FILE_COUNT: usize = 24;
        let backup2_id = Uuid::now_v7();
        let mut backup2_entries = vec![dir_entry("new_dir")];
        let mut new_contents = Vec::new();
        for i in 0..NEW_FILE_COUNT {
            let name = format!("new_dir/f{i:02}.txt");
            let content = format!("new file #{i}").into_bytes();
            backup2_entries.push(file_entry(&config, &name, &content).await);
            new_contents.push((name, content));
        }
        write_manifest_entries(&backups, hostname, backup2_id, share, backup2_entries).await;

        let resync = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup2_id),
            &dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        // 1 new dir + 24 new files added; old_dir + its 3 children removed.
        assert_eq!(resync.added, 1 + NEW_FILE_COUNT);
        assert_eq!(resync.modified, 0);
        assert_eq!(resync.removed, 4);

        let share_root = dest_dir.join(hostname).join("share");
        assert!(
            !share_root.join("old_dir").exists(),
            "old_dir and everything under it must be gone"
        );
        for (name, content) in &new_contents {
            let written = tokio::fs::read(share_root.join(name))
                .await
                .unwrap_or_else(|err| panic!("missing or unreadable {name}: {err}"));
            assert_eq!(&written, content, "content mismatch for {name}");
        }
    }

    /// Reproduces the two real-world Windows-host issues seen in production:
    /// a raw `C:\` share, which used to collapse into one oddly-named
    /// directory (`C:\`) instead of a `C/...` tree, and a WindowsApps "app
    /// execution alias" reported as a symlink with an empty target, which
    /// used to abort the whole sync via `materialize_entry`'s `?`.
    #[tokio::test]
    async fn windows_share_and_empty_symlink_do_not_abort_the_sync() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "windowshost";
        let backup_id = Uuid::now_v7();
        let share = "C:\\";

        let content = b"hello from a windows share".to_vec();
        let hash = write_chunk(&config, &content).await;

        let dest_dir = backups.get_backup_destination_directory(hostname, backup_id);
        tokio::fs::create_dir_all(&dest_dir).await.unwrap();
        backups
            .add_backup_share_record(
                hostname,
                backup_id,
                ShareRecord {
                    path: share.to_string(),
                    snapshot_method: ShareSnapshotMethod::None,
                    snapshot_failure_reason: None,
                },
            )
            .await
            .unwrap();

        let manifest = backups.get_manifest(hostname, backup_id, share);
        let file_entry = FileManifest {
            path: b"dir/file.txt".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::RegularFile as i32,
                mode: 0o644,
                size: content.len() as u64,
                ..Default::default()
            }),
            chunks: vec![hash.clone()],
            hash: hash.clone(),
            ..Default::default()
        };
        let broken_symlink_entry = FileManifest {
            path: b"WindowsApps/python3.exe".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Symlink as i32,
                mode: 0o777,
                ..Default::default()
            }),
            symlink: vec![],
            ..Default::default()
        };
        save_file(
            &manifest.manifest_path,
            stream::iter(vec![file_entry, broken_symlink_entry]),
            false,
            CompressionFormat::Zstd,
        )
        .await
        .unwrap();

        let archive_dest_dir = tmp.path().join("archive-out");
        let result = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup_id),
            &archive_dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        // Both diff entries are processed (`added` counts entries applied,
        // not files materialized) but only the regular file actually lands
        // on disk — the broken symlink is silently skipped.
        assert_eq!(result.added, 2);

        let written = tokio::fs::read(archive_dest_dir.join(hostname).join("C/dir/file.txt"))
            .await
            .unwrap();
        assert_eq!(written, content);
    }

    /// Reproduces a real-world production failure: some captured directories
    /// (e.g. `/etc/iscsi/nodes/.../...`) have an owner-only mode with no
    /// execute bit (0o600). Applying that mode to the destination directory
    /// as soon as it is created — before its children are written — used to
    /// lock the sync out of its own directory and abort the whole run with
    /// "Permission denied". Permissions must be applied only after every
    /// entry underneath has been materialized, and must always keep at least
    /// owner rwx since this is a disaster-recovery copy, not a security
    /// mirror of the source.
    #[tokio::test]
    async fn restrictive_directory_mode_does_not_block_its_own_children() {
        let tmp = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(tmp.path().to_path_buf()));
        let backups = Backups::new(config.clone());
        let hostname = "restrictedhost";
        let backup_id = Uuid::now_v7();
        let share = "/etc";

        let content = b"top secret".to_vec();
        let hash = write_chunk(&config, &content).await;

        let dest_dir = backups.get_backup_destination_directory(hostname, backup_id);
        tokio::fs::create_dir_all(&dest_dir).await.unwrap();
        backups
            .add_backup_share_record(
                hostname,
                backup_id,
                ShareRecord {
                    path: share.to_string(),
                    snapshot_method: ShareSnapshotMethod::None,
                    snapshot_failure_reason: None,
                },
            )
            .await
            .unwrap();

        let manifest = backups.get_manifest(hostname, backup_id, share);
        let restrictive_dir_entry = FileManifest {
            path: b"iscsi/nodes".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::Directory as i32,
                mode: 0o600, // no execute bit, matches real captured data
                ..Default::default()
            }),
            ..Default::default()
        };
        let file_entry = FileManifest {
            path: b"iscsi/nodes/config".to_vec(),
            stats: Some(FileManifestStat {
                file_type: FileManifestType::RegularFile as i32,
                mode: 0o600,
                size: content.len() as u64,
                ..Default::default()
            }),
            chunks: vec![hash.clone()],
            hash: hash.clone(),
            ..Default::default()
        };
        save_file(
            &manifest.manifest_path,
            stream::iter(vec![restrictive_dir_entry, file_entry]),
            false,
            CompressionFormat::Zstd,
        )
        .await
        .unwrap();

        let archive_dest_dir = tmp.path().join("archive-out");
        let result = sync_host_dir_archive(
            &backups,
            &config.path.pool_path,
            hostname,
            &fake_backup(backup_id),
            &archive_dest_dir,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_eq!(result.added, 2);

        let dest_dir = archive_dest_dir.join(hostname).join("etc");
        let written = tokio::fs::read(dest_dir.join("iscsi/nodes/config"))
            .await
            .unwrap();
        assert_eq!(written, content);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = tokio::fs::metadata(dest_dir.join("iscsi/nodes"))
                .await
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(
                dir_mode, 0o700,
                "owner execute bit must be preserved even though the source captured 0o600"
            );
        }
    }
}
