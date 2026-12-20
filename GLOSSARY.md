# Woodstock Backup

Centralized, pull-model backup: the server fetches data from Hosts, and stores identical content only once. This glossary covers backup, restore, archiving and the pool.

## Language

### Actors and sources

**Host**:
A machine whose data Woodstock backs up.
_Avoid_: Device, client, machine

**Agent**:
The Woodstock software running on a Host, which answers the server's requests.
_Avoid_: Client

**Updater**:
The program that keeps the Woodstock software of a Windows Host up to date. It is separate from the Agent, which never updates itself.
_Avoid_: Self-update, auto-updater

**Share**:
A path on a Host designated to be backed up. Unrelated to a network share.
_Avoid_: Volume, directory

**Snapshot**:
A frozen view of a filesystem, created by the Agent for the duration of a Backup. Never a synonym for Backup.

### Backup

**Backup**:
The stored, uniquely identified result of backing up a Host's Shares at a given time. Its number is only a display label.
_Avoid_: Save, version

**Partial backup**:
A Cancelled or Aborted Backup. It is a Backup as valid as any other, being more recent than its Previous backup, but it may mix current files with files carried over from that Previous backup. It does not satisfy the backup schedule.

**Previous backup**:
The Backup a new Backup starts from: the most recent finished one that is not Failed.
_Avoid_: Reference backup, full backup, incremental backup

**Manifest**:
The description of the files of one Share in one Backup.
_Avoid_: File list, index

**Journal**:
The record of the changes (additions, modifications, removals) found on a Share during a Backup, with the outcome of each. It feeds the Manifest and is the source of the Backup's log.

**Compaction**:
Merging a Journal into its Manifest.

### Backup status

**Completed**:
A Backup that ran to its normal end.

**Cancelled**:
A Backup deliberately stopped by a user.

**Aborted**:
A Backup interrupted by a critical error.

**Failed**:
A Backup whose transfer ended normally but whose finalization failed. It is an anomaly the administrator must look at quickly, and it leaves the Pool Dirty. It is not a Partial backup, is not a reliable source for a Restore, and is ignored wherever Woodstock picks a Backup on its own.

### Pool

**Pool**:
The store holding the content of all Backups of all Hosts, each distinct piece only once.

**Chunk**:
A piece of file content, stored once in the Pool.
_Avoid_: Block

**Chunk hash**:
The identity of a Chunk, computed from its content.
_Avoid_: sha256

**Reference count**:
The number of times a Chunk is referenced by files, within a given scope: a Backup, a Host or the Pool. It counts occurrences, not Backups.
_Avoid_: Refcnt

**Unused chunk**:
A Chunk present in the Pool that nothing references any more.

**Orphan chunk**:
A Chunk present in the Pool that the reference counts do not know about.

**Missing chunk**:
A Chunk that is referenced but absent from the Pool.

**Missing chunk list**:
The record of the Missing chunks found by Fsck, which later Backups use to recover them.

**Fsck**:
The verification, and optionally repair, of the Pool and its reference counts.
_Avoid_: Pool check, integrity check

**Dirty pool**:
A Pool whose Reference counts cannot be trusted until Fsck repairs them. Pool cleanup is suspended meanwhile.

**Pool cleanup**:
The physical deletion of Unused chunks.

### Lifecycle

**Retention**:
The policy designating which Backups are to be removed. A Failed backup is outside it: only the administrator removes one. Triggering it by hand is "applying the Retention".
_Avoid_: Purge

**Retention tier**:
The time window (hourly to yearly) that justifies keeping a Backup. Only a Completed backup can occupy one.

**Surplus backup**:
A Backup that the Retention designates for Removal.

**Last backup**:
The most recent finished Backup that is not Failed, protected from Removal.

**Removal**:
The deletion of a Backup.
_Avoid_: Delete, prune

### Getting data back

**Restore**:
Writing files from a Backup back onto a Host through its Agent.

**Download**:
Retrieving files of a Backup through the web interface, without involving an Agent.

**Mount**:
Browsing a Backup as a read-only filesystem.

### Archiving

**Archive**:
A copy of a Host's latest Completed or Partial backup, written out of the Pool to a destination without involving the Agent. A Download is not an Archive.

**Archive profile**:
The named configuration stating which Hosts to archive, when, where and in which form.

**Tar archive**:
An Archive made of one tar file per Host.

**Directory mirror**:
An Archive made of a directory updated incrementally.

**Archive manifest**:
The Manifest kept beside a Directory mirror, describing what was last synchronized into it.
