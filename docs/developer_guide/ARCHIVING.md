# Periodic Archiving

## Overview

Archiving exports the **latest `Completed` backup** of a set of hosts out of the pool onto external/removable media (a USB disk, a NAS mount, …), on a per-profile schedule. It is complementary to, and independent from, the existing extraction paths:

* `ws_restore` / the interactive restore flow — pushes a backup back onto a **live client agent**, overwriting files in place.
* `ws_console mount` (FUSE) — a read-only, **virtual** view of the pool, nothing is materialized on disk.
* The web UI's per-file ZIP download — one-off, browser-triggered, no scheduling.

Archiving instead **materializes real files** on a destination path on the server (or wherever the destination is mounted), on its own schedule, independent of a live client connection.

## Configuration (`archiving.yml`)

Profiles are configured in YAML only — there is no UI to create or edit them, by design (see below for what the UI *does* expose). The file lives next to `hosts.yml`/`scheduler.yml`, at `<config_path>/archiving.yml`, and is re-read fresh on every access (same hot-reload-by-re-read pattern as `scheduler.yml` — no restart needed to pick up changes).

```yaml
- name: usb-weekly
  hostSelection: { mode: all }
  scheduleCron: "0 0 3 * * SAT *"
  destination: /media/disqueUsb1
  format: { type: tar_gz, checksum: true, compressionLevel: 9 } # compressionLevel overrides gzip's own default (6); clamped to gzip's 0-9 range
  enabled: true

- name: nas-monthly
  hostSelection: { mode: glob, pattern: "srv-*" }
  scheduleCron: "0 0 4 1 * * *"
  destination: /mnt/nas/woodstock-archive
  format: { type: dir }
  enabled: true
```

Fields (`woodstock-rs/src/config/archiving.rs`):

| Field | Meaning |
|---|---|
| `name` | Unique profile id, also used as the on-disk/job identifier. |
| `hostSelection` | `{mode: all}`, `{mode: glob, pattern: "..."}`, `{mode: include, hosts: [...]}`, or `{mode: exclude, hosts: [...]}`. |
| `scheduleCron` | 7-field cron expression (sec min hour day month weekday year), same syntax as `nightly_schedule`. |
| `destination` | Root path the archive is written under. |
| `format` | An internally-tagged object: `{ type: dir }`, or `{ type: tar \| tar_gz \| tar_xz \| tar_zstd, checksum: bool, compressionLevel: int }` for the tar family (both `checksum` and `compressionLevel` are optional and default to `false`/omitted — they only exist on tar-family formats, `dir` cannot carry them at all). `tar_bz2` is not supported — `bzip2` isn't an enabled `async-compression` feature; add it if ever needed. |
| `enabled` | Whether the profile fires on its schedule. A disabled profile can still be triggered manually (see below). |
| `format.checksum` | Tar-family only: also write a `sha256sum`-compatible `<archive>.sha256` file. |
| `format.compressionLevel` | Tar-family only, ignored for `tar` (uncompressed). Codec-specific compression level; omit to use each codec's own recommended default (gzip/xz: `6`, zstd: `3`). Out-of-range values are clamped to the codec's valid range rather than rejected. |

## Formats

### `tar` / `tar_gz` / `tar_xz` / `tar_zstd` — `woodstock-rs/src/archiving/tar_writer.rs`

One archive file **per host**, at `<destination>/<hostname>.tar[.gz|.xz|.zst]`, streamed directly from the pool via `FileManifest::open_from_pool` — content never touches the Woodstock-proprietary compression envelope (`WoodstockCompressionWriter`'s `WSCxx` header). Output is standard, portable tar/gzip/xz/zstd, openable with ordinary `tar`/`gzip`/`xz`/`zstd` tools (`tar --zstd -xf ...` or plain `tar xf ...` on a `tar` build with zstd support). With `checksum: true`, a `sha256sum`-compatible `.sha256` file is written alongside.

Compression uses `async-compression`'s native async encoders (`GzipEncoder`/`XzEncoder`/`ZstdEncoder`), not a separate sync-encoder path — each codec's own `Level::Precise` clamping keeps a bad `compressionLevel` from failing a scheduled run. Pool-chunk reading and tar/compression writing run on **separate `spawn_blocking` threads** — by default 4 parallel reader workers plus one writer, connected by bounded `tokio::sync::mpsc` channels: a lightweight dispatcher round-robins manifest entries across the reader workers, each reader decompresses its own entries independently and hands completed ones to the single writer over a shared header channel (plus one body channel per regular file, closed by its reader at the real end of that file's content, in whatever order the readers finish — `tar::Builder` has no entry-ordering requirement, so entries land in the archive in completion order, not manifest order). This lets several files' worth of pool decompression run on different CPU cores at once, and overlaps reading with compressing/writing the current entry, so throughput can approach `min(read speed, write speed)` rather than their sum, especially when the pool and the destination are on different disks. The number of reader workers is configurable via the `WOODSTOCK_ARCHIVE_READER_WORKERS` environment variable (`woodstock-rs/src/archiving/mod.rs`'s `archive_reader_worker_count`, shared with `dir` mode below rather than duplicated per format) — a conservative static default rather than a dynamic core-count, since `job_worker` may run several archive/backup/maintenance jobs concurrently on the same machine (`ARCHIVE_CONCURRENCY` et al., `server-rs/src/jobs/config.rs`). The tar/compressor write side still batches through a 256KB `std::io::BufWriter` around its `SyncIoBridge`, for the same reason as before — batching what would otherwise be one `block_on` round-trip per ~8KB `tar::Builder` I/O call.

**Performance**: pool-chunk decompression (zstd) is CPU-bound and, per file, single-threaded — with a single reader this pegs one core while the rest sit idle, capping `tar`/`dir` throughput well below what the underlying disks can sustain even though neither read nor write is actually disk-bound (confirmed via `iostat`/`mpstat` on production hardware: max ~46% disk `%util`, one core pinned near 100% `%usr`). Parallel reader workers (above) exist to use the otherwise-idle cores for this. **This only helps formats whose writer isn't itself the bottleneck**: for `tar` (uncompressed), the writer just copies bytes and frames tar headers, so throughput scales close to linearly with the number of reader workers, up to disk bandwidth or available cores. For `tar_gz`/`tar_xz`/`tar_zstd`, the **writer** thread also runs a single-threaded compressor (see above) — that stays the bottleneck regardless of how many reader workers are added, so parallelizing the reader buys **no** throughput improvement there. `tar_zstd` at its default level is typically 5-10x faster than `tar_gz` for comparable output size, so it's the first thing to try before reaching for multithreaded compression. True multithreaded compression (zstd's `zstdmt` cargo feature, xz's `xz-parallel`) is deliberately **not** wired up yet — both require enabling a cargo feature that links pthread-dependent native code, which needs its own evaluation against this project's static/cross-compiled builds (Windows/FreeBSD, see `docs/developer_guide/README.md`) before being turned on; that's the next thing to pick up if a single `tar_gz`/`tar_xz`/`tar_zstd` profile still needs to go faster than one core allows. `dir` mode shares the same pool-decompression bottleneck and is parallelized the same way, but not with the identical dispatch: `Add`/`Modify` entries (the ones that actually read/decompress pool chunks, via `fs_materialize::materialize_entry`) fan out round-robin across `archive_reader_worker_count()` lanes on their own `spawn_blocking` threads (`dir_sync::materialize_lane`), same rationale as `tar_writer`'s reader workers. `Remove` entries are applied sequentially, once all the lanes are done (see [Order of the changes](#order-of-the-changes)). `dir` mode has no single-writer bottleneck analogous to `tar::Builder` — each lane writes its own independent destination file — so unlike plain `tar`, there's no reason to expect its scaling to flatten out at a fixed worker count the way the writer thread capped `tar`'s gains during testing (see above); it should keep benefiting from more lanes for longer, up to disk/CPU limits. With `checksum: true`, note that the archive is also read back in full afterwards to compute its SHA-256 — a second full pass over the output that adds to the observed run time.

A share identifier is normalized before being used as an archive path component (`woodstock::utils::path::safe_share_prefix`) — Windows shares are stored verbatim (e.g. `C:\`, see `hosts/<name>.yml`), and joining that raw string onto another path is unsafe on the Linux server: `\` isn't a path separator there, so the whole share used to collapse into one opaque component containing a literal backslash and colon, which `tar`'s stricter path validation rejects outright. It now normalizes to `C/...`. Symlink entries with an empty target (a known Windows-scanner artifact — unresolved reparse points such as WindowsApps "app execution alias" stubs, e.g. `python3.exe`, are reported as symlinks with no target) are skipped quietly rather than warned about, since there is nothing meaningful to link to.

**A regular file whose content is missing from the pool** (this does happen: a manifest can record a hash for content that was never written to the pool) **is left out, and the archive contains all the other entries. The host is then `Failed`** (see [Failures](#failures)); the archive is kept. A backup records a chunk that it could not get with an empty hash: such a file is refused before anything is written for it. The errors of the pool reader carry a `PoolReadError` (`woodstock-rs/src/manifest/file_manifest_reader.rs`). In a tar archive, a file of several chunks also has all of them looked up first (`check_chunks_stored`), since a tar entry cannot be taken back once started. `append_entry` then peeks the first read of the body (`std::io::BufRead::fill_buf`) before writing the header, so an unreadable first chunk is also skipped cleanly.

An error that only appears *after* the header is written (a later chunk that exists but is corrupted, or a body shorter than the size declared in the header) still aborts the archive of the host, and the partial file is deleted: the header already lies about this entry, and every entry written after it would be misaligned.

### `dir` — `woodstock-rs/src/archiving/dir_sync.rs`

An **incremental** plain-directory mirror at `<destination>/<hostname>/<share>/...`. Each share keeps an *archive manifest* at `<destination>/<hostname>/<mangled-share>.manifest`, recording the state last successfully synced there. A run applies the differences between that manifest and the one of the backup — no full re-copy. Same share-prefix normalization and empty-target-symlink handling as tar-family, above.

The `dir` format restores file type, permission bits, xattrs and ACLs (`woodstock-rs/src/archiving/fs_materialize.rs`) — no ownership. It targets disaster-recovery-by-hand off a USB/NAS mount, not a bit-for-bit production restore.

#### Comparison

The two manifests are compared by `woodstock-rs/src/manifest/diff.rs`, also used by `ws_console compare` and `ws_console archive diff`. An entry present on both sides is a `Modify` if one of these differs:

* its content, by the hash of the file alone;
* its type;
* the target of a link, byte for byte;
* its permission bits, except for links and when either side comes from Windows, whose mode is not made of permission bits.

When only the permissions differ, they are applied without reading the pool, and the entry counts for 0 bytes in the progress. A change of extended attributes or ACLs alone is not detected.

#### The archive manifest is trusted

A run does not compare the mirror with the disk. What something else than a run changed in the mirror (a file edited or deleted by hand, a damaged media) is not detected, and is only written again when the source changes. To start over, delete `<destination>/<hostname>`: the next run copies everything.

**Archives of an older version**: they did not apply the changes of type or of link target, but recorded them as done. Such an archive is not repaired, and has to be deleted once.

#### Order of the changes

1. The directories whose place is taken by something else, according to the archive manifest, are put in place, parents first (`woodstock-rs/src/archiving/mirror_layout.rs`). The root of the share is looked up on the disk, since another share may have put something there. The missing ones are created by the first lane that needs them.
2. The lanes apply the `Add`/`Modify`, in any order: an entry placed below anything else than a directory is refused, so none depends on another.
3. The `Remove` are applied one by one. A directory replaced by a link has been removed with its content in step 2: the `Remove` of its former children find nothing, and do not go through the link.
4. The permissions of the directories are applied, deepest first. The owner always keeps access to them.
5. The archive manifest is atomically replaced, without the entries that failed, so that the next run retries only those. When the change or the removal of an entry failed, its old version is kept in the archive manifest as long as it is on the disk: it is removed once the entry leaves the backup.

A run that is cancelled, fails or crashes before step 5 leaves the previous archive manifest, although a part of the changes is on the disk. The next run applies again those that the backup still has. If the backup has since come back to what the archive manifest says, they go unnoticed: what the interrupted run added stays there, what it changed or removed is not written again.

#### Shares placed in one another

With the shares `/` and `/home`, both are written in the same tree. What is below the root of `/home` belongs to `/home`: `/` neither writes nor removes it, even if its manifest has entries there. So a file excluded from `/home` is not in the mirror, although `/` has it (the tar family has both). And when `/home` stops being a part of `/` to become a share of its own, its files stay in place.

A file of `/home` that was archived through `/` and that the new share does not have, because it left the source in between or is excluded from it, is known by neither of them: it stays in the mirror and has to be deleted by hand.

### Confinement

The paths and link targets of a manifest are chosen by the agent, which may be compromised. No archive or restore may write, change or delete anything out of its destination because of them.

**Content of the manifests** — `ManifestGuard` (`woodstock-rs/src/manifest/path_guard.rs`), used by `dir`, the tar family and the restores (interactive and `ws_restore`). An entry is refused if:

* its path is absolute or contains `..`;
* it is placed on or below a link of the same backup, wherever the link is in the manifests and whichever share it belongs to;
* it would replace the root of a share with something else than a directory.

`dir` also refuses an entry that would take the place of an archive manifest, and a file that has entries below it.

A refused entry is logged at `error!` and the others are processed. For every format it is counted as skipped, under *Other* with its reason, so **the host is reported as failed on each run** as long as its backup contains such an entry.

**State of the disk** — `ConfinedDir` (`woodstock-rs/src/archiving/confined_dir.rs`), used by `dir`. A link can already be in the archive, or appear during the run, so a check of the path beforehand is not enough. Every operation is relative to an open directory, reached from `<destination>/<hostname>` one component at a time without following any link (`cap-std`, and `rustix` for device nodes). Files are written under a temporary name, with their metadata applied through the open file, then renamed. The destination itself is trusted and may be a link; `<destination>/<hostname>` must be a real directory.

The target of a link is never followed nor changed: absolute or with `..`, it is archived as is.

**Restores** write through the agent, on a host whose own links are legitimate (`/home` on another disk): the ones that the backup does not contain are followed. A malicious link left there by an earlier restore of another backup is one of them.

### Failures

A host is `Failed` as soon as one entry that should be in its archive is not, whatever the format: `archive_host` (`woodstock-rs/src/archiving/host.rs`) gives the same result to `job_worker` and to `ws_console archive run`. What cannot be archived by nature does not count, and leaves the host in `Success`: a socket, a link without a target, a device that cannot be created.

The reason is an `ArchiveHostFailure` (`woodstock.proto`), in one of two forms:

* a global error (lock not obtained, unreadable manifest, …): its message, with its causes;
* skipped entries: `133 of 45210 entries skipped`, then, for each type of error, their exact number and at most 5 paths. The total counts the entries of the backup, plus the removals attempted in `dir` mode.

`ArchiveErrorType` (`woodstock-rs/src/archiving/failure.rs`) is only meant for display: nothing is decided from it. **The origin comes first**: whatever fails while reading the pool is wrapped in a `PoolReadError` and classified *Unreadable content in the pool*, so that a missing chunk is not mistaken for a missing path of the destination. The other errors are classified by their `io::ErrorKind`. The ones without a known type are *Other*, and keep their original message.

Since the state of a run is published every second and its event is kept forever, the summary is bounded: long paths and messages are cut in the middle, control characters are escaped, and bytes that are not UTF-8 are replaced. The log has all of them.

The same `ArchiveHostFailure` is stored:

* in the state of the task (`ArchiveHostState::failure`), which disappears with the task;
* in the end event of the run (`EventArchiveInformation.host_failures`). `error_messages` stays empty, so that the cause is not shown twice.

The events and states of the versions that did not record it are still readable, without the reason.

### Chunk lifetime

Both formats copy bytes **out of** the pool onto external media; they never leave chunks referenced only inside the pool. No new REFCNT/garbage-collection interaction is needed — an archived host's chunks are read via the normal `open_from_pool` path before the source backup might later be pruned.

## Execution pipeline

1. **`scheduler` binary** — checked on every iteration of the unified dynamic-wakeup scanner loop (`check_and_enqueue_due_archives`, `server-rs/src/jobs/archive_schedule.rs`), not on a fixed tick: it loads `archiving.yml`, and for each `enabled` profile checks due-ness (`woodstock::utils::cron_due::next_due_at`, comparing the profile's cron schedule against `<jobs_path>/archiving/<profile>.yml`'s recorded `last_run`) — the same function also feeds the scanner's sleep calculation, so it wakes up exactly when a profile becomes due rather than polling. A due profile's host selection is resolved once and fanned into a **single** `ArchiveJobData::Run{profile_name, hostnames}` job covering every selected host (`Producers::enqueue_archive_profile`) — deliberately not one job per host, so a profile drives its destination disk (often removable media) with one write stream at a time instead of seeking across it from N concurrent jobs. A profile whose run was just enqueued or is in progress is skipped (see [Concurrency](#concurrency)).
2. **Queue** — a dedicated Apalis/Redis queue (`QueueName::Archive`), separate from backup/restore/maintenance.
3. **`job_worker` binary** — the `archive-worker` consumes the queue and, inside `handle_archive_run`, archives `hostnames` **sequentially**: for each host it resolves the latest `Completed` backup (explicitly filtering on `BackupStatus::Completed`, not `get_last_backup`/`is_finished()` — those don't exclude `Aborted`/`Failed`), takes the **exclusive** lock on (destination, host), then a **shared** host lock (`HostLockOperation::Archive` — blocks on a concurrent Backup/Restore/Remove, but multiple archive reads of the same host may run concurrently) for just that host, and calls `archive_host`, which dispatches to `tar_writer` or `dir_sync`. A single host failing (no completed backup, lock timeout, write error, skipped entries) is recorded and logged but does not fail the job — the queue's `RetryPolicy` retries a failed job in full, which would re-archive every host that already succeeded, so failures are surfaced through progress (`failedHosts`, below) instead of an `Err` that would trigger a redundant, disk-thrashing retry.

### Concurrency

Two runs writing the same host in the same destination delete and create files under each other (`File exists` / `No such file or directory`). Two independent mechanisms prevent it.

**One run per profile**, with the same protections as the backup of a host (`try_schedule_host`, `handle_backup`):

* *Pause after an enqueue.* The profile stays due until its run ends, because `last_run` is only written then. The scheduler leaves it alone for `retryBackoffAfterSuccessSecs` (5 min by default) after enqueuing it.
* *Exclusive lock while running* (`ArchivingConfig::lock_run`, a `PoolLockRedis` per profile). The scheduler only looks at it, and pauses for `retryBackoffOnRefusalSecs` (15 min by default) if it is held. `runArchive` is refused, even for a single host. A worker that finds it held for 30s (`LOCK_TTL`) skips its run. A worker that loses it stops its run, which is then retried. The lock of a dead worker expires within 30s.
* *Due date checked again once the lock is held.* A planned run whose profile is no longer due is skipped. This covers a job enqueued twice because it waited longer than the pause, and a job redelivered by Apalis one hour after a crash while another run took its place. A manual run has `force` set and is not checked.

A skipped run is reported as cancelled, archives nothing and leaves `last_run` alone. `last_run` is written, before the lock is released, when a run ends, when its last attempt fails, or when a planned run is cancelled before it starts. An error before the last attempt does not write it, or the retry would find the profile no longer due.

A manual run is accepted while another run of the profile waits in the queue: they are executed one after the other.

**One writer per (destination, host)** (`with_destination_lock`, `woodstock-rs/src/archiving/destination_lock.rs`). An exclusive `PoolLockRedis`, for every format, taken by `job_worker` and by `ws_console archive run`. It covers what the lock of the profile does not: two profiles sharing a destination, and `ws_console`, which does not go through the queue.

* The destination is resolved to its physical path, so `/mnt/nas`, `/mnt/nas/`, `/mnt/./nas` and a symlink to it are one destination. Two mount points of the same volume are not recognized as such.
* If the lock is not obtained within 30s (`LOCK_TTL`), this host fails with an explicit message and the run goes on with the next one. Different hosts are still archived in parallel to the same destination.
* If the lock is lost while writing, the writer is stopped and the host fails.
* It is always taken after the lock of the profile and **before** the shared host lock. A single order excludes deadlocks, and waiting for a destination does not hold up the backups of the host.

### Progress

Progress is real and byte-based, not the coarse per-job-status guess used before: `woodstock::archiving::ArchiveState` tracks `currentHost`, `hostsDone`/`hostsTotal`, `progressCurrent`/`progressMax` (bytes), and `failedHosts`, published through the same Redis pub/sub `ProgressPublisher` pipeline as backup/restore jobs (`ProgressUpdate::Archive`).

`progressMax` is derived once, before the first host starts: `Backup::file_size` (already-recorded metadata, no extra pass) for tar-family, or the sum of `Add`/`Modify` diff-journal entry sizes (`dir_sync::dir_diff_total_size`) for `dir` mode — `file_size` there would count the *whole* backup rather than the delta a `dir` run actually writes, which would leave a near-no-op sync sitting at 0% before jumping to 100%. `progressCurrent` is a plain `Arc<AtomicU64>` incremented per-file from inside the writer (which runs on the blocking pool for tar-family, so a channel send would need `blocking_send` for no benefit at file-level granularity); a ~1s ticker on the async side reads it and publishes a snapshot while each host's write is in flight, and the worker publishes an exact snapshot itself at every host boundary.

### Log

`JobLogLayer` (`server-rs/src/jobs/layers/job_log.rs`) writes two files per job in `jobs_path`: everything (`archive-<job id>.log`), and the warnings and errors only (`archive-<job id>-error.log`). They are not purged. The job id is recorded in both events of the run (`EventArchiveInformation.job_id`), so the log can be found once the task is gone, or if the worker crashed.

| Route | File |
|---|---|
| `GET /api/archive-jobs/{job_id}/log/archive.error.log` | Warnings and errors |
| `GET /api/archive-jobs/{job_id}/log/archive.log` | Everything |

* Administrators only. The id must be a ULID in its canonical form (400 otherwise), and the `archive-` prefix is added by the server, so the logs of the other kinds of jobs cannot be reached. A link is not followed.
* By default only the last megabyte is returned, from the beginning of a line. The header `x-log-truncated` tells if something is missing, and `x-log-size` is the size of the whole file.
* `?download=true` streams the whole file.
* 404 if the file does not exist or was deleted.

The content comes partly from the agents (paths): it is served as `text/plain` with `nosniff`, and displayed as text.

## Manual trigger (CLI, UI, USB hotplug)

`ws_console archive run <profile> [--host <h>]` runs a profile immediately, regardless of whether it's `enabled` or due. It is the single code path used by:

* an administrator at the CLI,
* the "Run now" button on the dedicated Archive page (GraphQL `runArchive(profile, host)` mutation — enabled state is intentionally ignored here too, same as the existing "launch backup" button ignores a disabled schedule; refused with an explicit error while a run of the profile is in progress, see [Concurrency](#concurrency)),
* a udev rule triggered by connecting a USB disk:

```
# /etc/udev/rules.d/99-woodstock-archive.rules
ACTION=="add", SUBSYSTEM=="block", ENV{ID_FS_LABEL}=="WOODSTOCK_USB1", \
  RUN+="/usr/bin/systemd-run --no-block /usr/local/bin/ws_console archive run usb-weekly"
```

There is no device-detection code in Woodstock itself — hotplug and scheduled runs share the exact same command and code path, so there is nothing hotplug-specific to test beyond the udev rule.

## `ws_console archive` subcommands

* `list` — configured profiles plus last-run timestamp (from `<jobs_path>/archiving/<profile>.yml`).
* `run <profile> [--host <h>]` — manual trigger (see above). Waits up to 30s per host if another run is writing it to the same destination, then reports that host as failed. Prints the reason of each failure (see [Failures](#failures)), and exits with an error if a host failed.
* `diff <profile> <hostname>` — dry-runs a `dir`-mode profile's next sync: prints Add/Modify/Remove without touching the destination.
* `verify <profile> <hostname>` — recomputes a tar-family archive's SHA-256 and compares it against its `.sha256` file.

## UI

There are four places archiving shows up in the frontend, mirroring the read-only-config decision above:

* **Archive list** (`front/src/views/ArchiveView.vue`, nav bar between Devices and Tasks) — a data table of profiles (name, format, destination, host-selection summary, schedule, enabled state), styled like the Devices list. Clicking a row navigates to that profile's detail page.
* **Archive detail** (`front/src/views/ArchiveProfileView.vue` + `front/src/components/archiving/ArchiveProfileCard.vue`, route `/archive/:profileName`) — a read-only header card (styled like a host's detail header, plain text/chips, not form inputs) showing the full profile configuration, with `hostSelection` broken out into separate fields per mode (`All hosts` / a `Filter (glob pattern)` field / an `Include hosts` chip list / an `Exclude hosts` chip list) rather than one opaque blob. A single "Run now" button opens a dialog asking for an optional host-override *at the point of triggering*, following the same Waiting/InProgress/Success/Error dialog pattern as "Launch backup" (`runArchive` mutation) — enabled state is ignored, so a disabled profile's button still works.
* **Tasks page** — Archive jobs appear like any other job kind (`JobKind::Archive`), including live status via the same `jobUpdated` GraphQL subscription used by backup/restore/fsck/cleanup. Since a run is a single job spanning every selected host (see Execution pipeline, above), the task card shows real byte-based progress plus which host is currently being archived, an N/M hosts-done count, and a warning chip listing any hosts that failed. The details give the reason of each failure and access to the log.
* **Events page** — the event of a run gives the same reasons and the same access to the log (`front/src/components/archiving/ArchiveHostFailure.vue` and `ArchiveLog.vue`, shared with the task card), including when the task is gone. The events of older versions have neither.

Profile configuration itself is not editable from the UI in any of these — creating/editing profiles is YAML-only (see above).
