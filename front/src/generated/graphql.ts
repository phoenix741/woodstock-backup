/* eslint-disable */
import type { TypedDocumentNode as DocumentNode } from '@graphql-typed-document-node/core';
/** Internal type. DO NOT USE DIRECTLY. */
type Exact<T extends { [key: string]: unknown }> = { [K in keyof T]: T[K] };
/** Internal type. DO NOT USE DIRECTLY. */
export type Incremental<T> = T | { [P in keyof T]?: P extends ' $fragmentName' | '__typename' ? T[P] : never };
export enum AbortingStageDto {
  ToAddInPool = 'TO_ADD_IN_POOL',
  ToCompact = 'TO_COMPACT',
  ToCountRef = 'TO_COUNT_REF'
}

export enum ArchiveFormat {
  Dir = 'DIR',
  Tar = 'TAR',
  TarGz = 'TAR_GZ',
  TarXz = 'TAR_XZ',
  TarZstd = 'TAR_ZSTD'
}

export enum ArchiveHostExecutionState {
  Cancelled = 'CANCELLED',
  Failed = 'FAILED',
  InProgress = 'IN_PROGRESS',
  Success = 'SUCCESS',
  Waiting = 'WAITING'
}

export enum BackupErrorState {
  AddReferencesToPoolError = 'ADD_REFERENCES_TO_POOL_ERROR',
  AuthenticationError = 'AUTHENTICATION_ERROR',
  BackupError = 'BACKUP_ERROR',
  CommandExecutionError = 'COMMAND_EXECUTION_ERROR',
  CompactError = 'COMPACT_ERROR',
  CountReferencesError = 'COUNT_REFERENCES_ERROR',
  InitializationError = 'INITIALIZATION_ERROR',
  Unknown = 'UNKNOWN'
}

export enum BackupExecutionState {
  Aborted = 'ABORTED',
  AddReferencesToPool = 'ADD_REFERENCES_TO_POOL',
  Authenticate = 'AUTHENTICATE',
  Cancelled = 'CANCELLED',
  Compact = 'COMPACT',
  Completed = 'COMPLETED',
  CountReferences = 'COUNT_REFERENCES',
  DownloadChunks = 'DOWNLOAD_CHUNKS',
  DownloadFileList = 'DOWNLOAD_FILE_LIST',
  Initialization = 'INITIALIZATION',
  PostCommands = 'POST_COMMANDS',
  PreCommands = 'PRE_COMMANDS',
  Skipped = 'SKIPPED',
  Waiting = 'WAITING'
}

export enum BackupStatusTypeDto {
  Aborted = 'ABORTED',
  Aborting = 'ABORTING',
  /**
   * Deliberately stopped by the user (as opposed to `Aborted`, which
   * covers critical errors and lock loss).
   */
  Cancelled = 'CANCELLED',
  Completed = 'COMPLETED',
  Failed = 'FAILED',
  Finishing = 'FINISHING',
  InProgress = 'IN_PROGRESS',
  Removing = 'REMOVING'
}

export enum ChunkAlgorithm {
  Blake_3 = 'BLAKE_3',
  Sha2_256 = 'Sha2_256',
  Sha3_256 = 'Sha3_256'
}

export enum CleanerErrorState {
  ApplyingRefcntError = 'APPLYING_REFCNT_ERROR',
  CleaningError = 'CLEANING_ERROR',
  InitializationError = 'INITIALIZATION_ERROR',
  Unknown = 'UNKNOWN'
}

export enum CleanerExecutionState {
  ApplyingRefcnt = 'APPLYING_REFCNT',
  Cleaning = 'CLEANING',
  Completed = 'COMPLETED',
  Initialization = 'INITIALIZATION',
  Waiting = 'WAITING'
}

export enum EventSource {
  Cli = 'CLI',
  Import = 'IMPORT',
  User = 'USER',
  Woodstock = 'WOODSTOCK'
}

export enum EventStatus {
  Aborted = 'ABORTED',
  Cancelled = 'CANCELLED',
  ClientDisconnected = 'CLIENT_DISCONNECTED',
  GenericError = 'GENERIC_ERROR',
  None = 'NONE',
  ServerCrashed = 'SERVER_CRASHED',
  Success = 'SUCCESS'
}

export enum EventType {
  Archive = 'ARCHIVE',
  Backup = 'BACKUP',
  Delete = 'DELETE',
  HashConversion = 'HASH_CONVERSION',
  PoolChecked = 'POOL_CHECKED',
  PoolCleaned = 'POOL_CLEANED',
  Restore = 'RESTORE'
}

export type EventsFilterInput = {
  hostname?: string | null | undefined;
  source?: EventSource | null | undefined;
  status?: EventStatus | null | undefined;
  type?: EventType | null | undefined;
};

export enum ExecuteCommandExecutionState {
  Failed = 'FAILED',
  InProgress = 'IN_PROGRESS',
  Success = 'SUCCESS',
  Waiting = 'WAITING'
}

export enum FailedStageDto {
  Compact = 'COMPACT',
  InPool = 'IN_POOL',
  RefCount = 'REF_COUNT'
}

export enum FileManifestTypeDto {
  BlockDevice = 'BLOCK_DEVICE',
  CharacterDevice = 'CHARACTER_DEVICE',
  Directory = 'DIRECTORY',
  Fifo = 'FIFO',
  RegularFile = 'REGULAR_FILE',
  Socket = 'SOCKET',
  Symlink = 'SYMLINK',
  Unknown = 'UNKNOWN'
}

export enum FinishingStageDto {
  ToAddInPool = 'TO_ADD_IN_POOL',
  ToCompact = 'TO_COMPACT',
  ToCountRef = 'TO_COUNT_REF'
}

export enum FsckErrorState {
  ApplyingRefcntError = 'APPLYING_REFCNT_ERROR',
  InitializationError = 'INITIALIZATION_ERROR',
  Unknown = 'UNKNOWN',
  VerifyChunkError = 'VERIFY_CHUNK_ERROR',
  VerifyMissingError = 'VERIFY_MISSING_ERROR',
  VerifyRefcntError = 'VERIFY_REFCNT_ERROR',
  VerifyUnusedError = 'VERIFY_UNUSED_ERROR'
}

export enum FsckExecutionState {
  ApplyingRefcnt = 'APPLYING_REFCNT',
  Cancelled = 'CANCELLED',
  Completed = 'COMPLETED',
  Failed = 'FAILED',
  Initialization = 'INITIALIZATION',
  VerifyChunk = 'VERIFY_CHUNK',
  VerifyMissing = 'VERIFY_MISSING',
  VerifyRefcnt = 'VERIFY_REFCNT',
  VerifyUnused = 'VERIFY_UNUSED',
  Waiting = 'WAITING'
}

export enum HostAvailibilityState {
  Offline = 'OFFLINE',
  Online = 'ONLINE',
  Unknown = 'UNKNOWN'
}

/**
 * The `mode` tag of an archive profile's `hostSelection` — which of the
 * mutually-exclusive `Glob`/`Include`/`Exclude` detail fields on
 * [`ArchiveProfile`] is populated.
 */
export enum HostSelectionMode {
  All = 'ALL',
  Exclude = 'EXCLUDE',
  Glob = 'GLOB',
  Include = 'INCLUDE'
}

export enum JobKind {
  Archive = 'ARCHIVE',
  Backup = 'BACKUP',
  CleanupRefcnt = 'CLEANUP_REFCNT',
  Fsck = 'FSCK',
  Remove = 'REMOVE',
  Restore = 'RESTORE',
  Stats = 'STATS'
}

export enum JobStatus {
  Completed = 'COMPLETED',
  Created = 'CREATED',
  Failed = 'FAILED',
  Started = 'STARTED'
}

export type QueueListInput = {
  operationName?: string | null | undefined;
  queueName?: string | null | undefined;
  state?: JobStatus | null | undefined;
};

export enum RemoveErrorState {
  AddReferencesToPoolError = 'ADD_REFERENCES_TO_POOL_ERROR',
  BackupRemovalError = 'BACKUP_REMOVAL_ERROR',
  RefcntRemovalError = 'REFCNT_REMOVAL_ERROR',
  Unknown = 'UNKNOWN'
}

export enum RemoveExecutionState {
  AddReferencesToPool = 'ADD_REFERENCES_TO_POOL',
  Completed = 'COMPLETED',
  RemovingBackup = 'REMOVING_BACKUP',
  RemovingRefcnt = 'REMOVING_REFCNT',
  Waiting = 'WAITING'
}

export enum RemovingStageDto {
  RemoveFromHost = 'REMOVE_FROM_HOST',
  ToRemove = 'TO_REMOVE',
  ToRemoveInPool = 'TO_REMOVE_IN_POOL'
}

export enum RestoreErrorState {
  AuthenticationError = 'AUTHENTICATION_ERROR',
  PreparationError = 'PREPARATION_ERROR',
  RestoreError = 'RESTORE_ERROR',
  Unknown = 'UNKNOWN'
}

export enum RestoreExecutionState {
  Authentication = 'AUTHENTICATION',
  /** Stopped by the user before all requested shares were restored. */
  Cancelled = 'CANCELLED',
  Completed = 'COMPLETED',
  Preparation = 'PREPARATION',
  Restoring = 'RESTORING',
  Waiting = 'WAITING'
}

export type RestoreFilesInput = {
  selection: Array<string>;
  share: string;
};

export type RestoreInput = {
  destinationDirectory: string;
  files: Array<RestoreFilesInput>;
  hostname: string;
  /** UUID v7 of the backup to restore */
  id: string;
};

/** Retention category DTO — mirrors [`woodstock::server::backup::retention::RetentionCategory`]. */
export enum RetentionCategoryDto {
  /** Representative of a daily slot. */
  Daily = 'DAILY',
  /** Representative of an hourly slot. */
  Hourly = 'HOURLY',
  /** Most recent terminal backup — protected from deletion. */
  LastBackup = 'LAST_BACKUP',
  /** Representative of a monthly slot. */
  Monthly = 'MONTHLY',
  /** Not retained by any slot — scheduled for deletion. */
  Surplus = 'SURPLUS',
  /** Representative of a weekly (ISO-week) slot. */
  Weekly = 'WEEKLY',
  /** Representative of a yearly slot. */
  Yearly = 'YEARLY'
}

export enum ShareExecutionState {
  Failed = 'FAILED',
  FileList = 'FILE_LIST',
  InProgress = 'IN_PROGRESS',
  Success = 'SUCCESS',
  Waiting = 'WAITING'
}

export enum SnapshotMethodDto {
  Btrfs = 'BTRFS',
  None = 'NONE',
  Vss = 'VSS'
}

export type MergedApplicationEventFragment = { uuid: string, type: EventType, source: EventSource, startDate: Date | null, endDate: Date | null, errorMessages: Array<string>, status: EventStatus, information:
    | (
      { __typename: 'EventArchiveInformation' }
      & { ' $fragmentRefs'?: { 'EventArchiveInformationFragment': EventArchiveInformationFragment } }
    )
    | (
      { __typename: 'EventBackupInformation' }
      & { ' $fragmentRefs'?: { 'EventBackupInformationFragment': EventBackupInformationFragment } }
    )
    | (
      { __typename: 'EventHashConversionInformation' }
      & { ' $fragmentRefs'?: { 'EventHashConversionInformationFragment': EventHashConversionInformationFragment } }
    )
    | (
      { __typename: 'EventPoolCleanedInformation' }
      & { ' $fragmentRefs'?: { 'EventPoolCleanedInformationFragment': EventPoolCleanedInformationFragment } }
    )
    | (
      { __typename: 'EventPoolInformation' }
      & { ' $fragmentRefs'?: { 'EventPoolInformationFragment': EventPoolInformationFragment } }
    )
   | null } & { ' $fragmentName'?: 'MergedApplicationEventFragment' };

export type EventBackupInformationFragment = { hostname: string, number: number, sharePath: Array<string>, backupId: string | null } & { ' $fragmentName'?: 'EventBackupInformationFragment' };

export type EventPoolInformationFragment = { fix: boolean, refcount: number, refcountError: number, inUnused: number, inRefcnt: number, inNothing: number, missing: number, chunkCount: number, chunkError: number } & { ' $fragmentName'?: 'EventPoolInformationFragment' };

export type EventPoolCleanedInformationFragment = { size: bigint, count: number, removedHashes: Array<string> } & { ' $fragmentName'?: 'EventPoolCleanedInformationFragment' };

export type EventHashConversionInformationFragment = { count: number, algorithm: ChunkAlgorithm } & { ' $fragmentName'?: 'EventHashConversionInformationFragment' };

export type EventArchiveInformationFragment = { profileName: string, hostsTotal: number, hostsDone: number, failedHosts: Array<string>, fileCount: number, archiveSize: bigint, cancelled: boolean } & { ' $fragmentName'?: 'EventArchiveInformationFragment' };

export type PoolHealthQueryVariables = Exact<{ [key: string]: never; }>;


export type PoolHealthQuery = { poolHealth: { healthy: boolean, isDirty: boolean, pendingCount: number } };

export type ArchiveProfilesQueryVariables = Exact<{ [key: string]: never; }>;


export type ArchiveProfilesQuery = { archiveProfiles: Array<{ name: string, enabled: boolean, format: ArchiveFormat, destination: string, scheduleCron: string, checksum: boolean, compressionLevel: number | null, hostSelectionMode: HostSelectionMode, hostSelectionPattern: string | null, hostSelectionHosts: Array<string> | null }> };

export type RunArchiveMutationVariables = Exact<{
  profile: string;
  host?: string | null | undefined;
}>;


export type RunArchiveMutation = { runArchive: { jobIds: Array<string> } };

export type HostQueryVariables = Exact<{
  hostname: string;
}>;


export type HostQuery = { host: { name: string, agentVersion: string | null, availibilityState: HostAvailibilityState | null, timeSinceLastBackup: number | null, dateToNextBackup: Date | null, addresses: Array<string> | null, lastBackup: { agentVersion: string | null, status: { ' $fragmentRefs'?: { 'BackupStatusFieldsFragment': BackupStatusFieldsFragment } } } | null, configuration: { operations: { preCommands: Array<{ command: string }> | null, operation: { shares: Array<{ name: string }> } | null, postCommands: Array<{ command: string }> | null }, schedule: { activated: boolean | null } | null } } };

export type HostsQueryVariables = Exact<{ [key: string]: never; }>;


export type HostsQuery = { hosts: Array<{ name: string, agentVersion: string | null, availibilityState: HostAvailibilityState | null, timeSinceLastBackup: number | null, dateToNextBackup: Date | null, lastBackup: { number: number, startDate: Date, fileSize: bigint, agentVersion: string | null, status: { ' $fragmentRefs'?: { 'BackupStatusFieldsFragment': BackupStatusFieldsFragment } } } | null, configuration: { schedule: { activated: boolean | null } | null } }> };

export type BackupQueryVariables = Exact<{
  hostname: string;
  id: string;
}>;


export type BackupQuery = { backup: { id: string, number: number, startDate: Date, endDate: Date | null, errorCount: number, fileCount: number, newFileCount: number, existingFileCount: number, removedFileCount: number, modifiedFileCount: number, fileSize: bigint, newFileSize: bigint, existingFileSize: bigint, speed: number, status: { ' $fragmentRefs'?: { 'BackupStatusFieldsFragment': BackupStatusFieldsFragment } }, shareRecords: Array<{ path: string, snapshotMethod: SnapshotMethodDto, snapshotFailureReason: string | null }> } };

export type BackupsQueryVariables = Exact<{
  hostname: string;
}>;


export type BackupsQuery = { backups: Array<{ id: string, number: number, retentionCategory: RetentionCategoryDto | null, startDate: Date, endDate: Date | null, errorCount: number, fileCount: number, newFileCount: number, existingFileCount: number, removedFileCount: number, modifiedFileCount: number, fileSize: bigint, newFileSize: bigint, existingFileSize: bigint, speed: number, status: { ' $fragmentRefs'?: { 'BackupStatusFieldsFragment': BackupStatusFieldsFragment } } }> };

export type BackupsBrowseQueryVariables = Exact<{
  hostname: string;
  id: string;
  sharePath: string;
  path: string;
}>;


export type BackupsBrowseQuery = { backup: { id: string, files: Array<{ ' $fragmentRefs'?: { 'FragmentFileDescriptionFragment': FragmentFileDescriptionFragment } }> } };

export type CreateBackupMutationVariables = Exact<{
  hostname: string;
}>;


export type CreateBackupMutation = { createBackup: { id: string } };

export type PurgeRetentionMutationVariables = Exact<{
  hostname: string;
}>;


export type PurgeRetentionMutation = { purgeRetention: { id: string } };

export type RemoveBackupMutationVariables = Exact<{
  hostname: string;
  id: string;
}>;


export type RemoveBackupMutation = { removeBackup: { id: string } };

export type BackupStatusFieldsFragment = { statusType: BackupStatusTypeDto, finishingStage: FinishingStageDto | null, abortingStage: AbortingStageDto | null, failedStage: FailedStageDto | null, removingStage: RemovingStageDto | null } & { ' $fragmentName'?: 'BackupStatusFieldsFragment' };

export type FragmentFileDescriptionFragment = { path: string, type: FileManifestTypeDto, symlink: string, stats: { ownerId: number, groupId: number, mode: number, size: bigint, lastModified: number } | null } & { ' $fragmentName'?: 'FragmentFileDescriptionFragment' };

export type SharesBrowseQueryVariables = Exact<{
  hostname: string;
  id: string;
}>;


export type SharesBrowseQuery = { backup: { id: string, shares: Array<{ ' $fragmentRefs'?: { 'FragmentFileDescriptionFragment': FragmentFileDescriptionFragment } }> } };

export type CancelJobMutationVariables = Exact<{
  taskId: string;
}>;


export type CancelJobMutation = { cancelJob: boolean };

export type BackupUpdatedSubscriptionVariables = Exact<{
  hostname: string;
}>;


export type BackupUpdatedSubscription = { backupUpdated: { id: string, number: number, startDate: Date, endDate: Date | null, errorCount: number, fileCount: number, newFileCount: number, existingFileCount: number, removedFileCount: number, modifiedFileCount: number, fileSize: bigint, newFileSize: bigint, existingFileSize: bigint, speed: number, status: { statusType: BackupStatusTypeDto, finishingStage: FinishingStageDto | null, abortingStage: AbortingStageDto | null, failedStage: FailedStageDto | null, removingStage: RemovingStageDto | null } } };

export type JobRemoveUpdatedSubscriptionVariables = Exact<{
  host?: string | null | undefined;
  kind?: string | null | undefined;
}>;


export type JobRemoveUpdatedSubscription = { jobUpdated: { jobId: string, status: JobStatus } };

export type JobBackupUpdatedSubscriptionVariables = Exact<{
  host?: string | null | undefined;
  kind?: string | null | undefined;
}>;


export type JobBackupUpdatedSubscription = { jobUpdated: { jobId: string, status: JobStatus } };

export type JobPoolResponseFragment = { id: string } & { ' $fragmentName'?: 'JobPoolResponseFragment' };

export type RestoreBackupMutationVariables = Exact<{
  input: RestoreInput;
}>;


export type RestoreBackupMutation = { restoreBackup: { ' $fragmentRefs'?: { 'JobPoolResponseFragment': JobPoolResponseFragment } } };

export type ClearCacheMutationVariables = Exact<{ [key: string]: never; }>;


export type ClearCacheMutation = { clearCache: { id: string } };

export type EventsQueryVariables = Exact<{
  firstEvent: Date;
  lastEvent: Date;
  filter?: EventsFilterInput | null | undefined;
  limit?: number | null | undefined;
  offset?: number | null | undefined;
}>;


export type EventsQuery = { events: { totalCount: number, items: Array<{ ' $fragmentRefs'?: { 'MergedApplicationEventFragment': MergedApplicationEventFragment } }> } };

export type CleanupPoolMutationVariables = Exact<{ [key: string]: never; }>;


export type CleanupPoolMutation = { cleanupPool: { ' $fragmentRefs'?: { 'JobPoolResponseFragment': JobPoolResponseFragment } } };

export type CheckAndFixPoolMutationVariables = Exact<{
  fix: boolean;
  verifyChunks: boolean;
}>;


export type CheckAndFixPoolMutation = { checkAndFixPool: { ' $fragmentRefs'?: { 'JobPoolResponseFragment': JobPoolResponseFragment } } };

export type ServerInformationsQueryVariables = Exact<{ [key: string]: never; }>;


export type ServerInformationsQuery = { informations: { uptime: number, hostname: string, woodstockVersion: string } };

export type DiskUsageStatisticsQueryVariables = Exact<{ [key: string]: never; }>;


export type DiskUsageStatisticsQuery = { statistics: { hosts: Array<{ host: string, size: bigint, compressedSize: bigint }> } };

export type QueueStatisticsQueryVariables = Exact<{ [key: string]: never; }>;


export type QueueStatisticsQuery = { queueStats: { pending: number, running: number, success: number, failed: number, dead: number } };

export type PoolStatisticsQueryVariables = Exact<{ [key: string]: never; }>;


export type PoolStatisticsQuery = { statistics: { diskUsage: { used: bigint, usedLastMonth: bigint, free: bigint, total: bigint }, poolUsage: { nbChunk: number, nbChunkLastMonth: number | null, nbRef: number, nbRefLastMonth: number | null, size: bigint, compressedSize: bigint, compressedSizeLastMonth: bigint, unusedSize: bigint, nbChunkRange: Array<{ time: Date, value: number }>, compressedSizeRange: Array<{ time: Date, value: bigint }> } } };

export type SystemInfoQueryVariables = Exact<{ [key: string]: never; }>;


export type SystemInfoQuery = { informations: { hostname: string, woodstockVersion: string, services: Array<{ serviceType: string, instanceId: string, version: string, hostname: string, startedAt: number }> } };

export type JobBackupDataFragment = { host: string, number: number, ip: string | null, startDate: Date | null } & { ' $fragmentName'?: 'JobBackupDataFragment' };

export type JobRestoreDataFragment = { host: string, number: number, ip: string | null, startDate: Date | null, destinationDirectory: string, files: Array<{ share: string, selection: Array<string> }> } & { ' $fragmentName'?: 'JobRestoreDataFragment' };

export type JobRemoveDataFragment = { host: string, number: number, startDate: Date | null } & { ' $fragmentName'?: 'JobRemoveDataFragment' };

export type JobCleanupDataFragment = { target: string | null } & { ' $fragmentName'?: 'JobCleanupDataFragment' };

export type JobFsckDataFragment = { dryRun: boolean, verifyChunks: boolean } & { ' $fragmentName'?: 'JobFsckDataFragment' };

export type JobArchiveDataFragment = { profileName: string, hostnames: Array<string> } & { ' $fragmentName'?: 'JobArchiveDataFragment' };

export type BackupTaskStateFragment = { backupExecutionState: BackupExecutionState, backupErrorState: BackupErrorState | null, backupErrorMessage: string | null, globalProgression: { startDate: Date, startTransferDate: Date | null, endTransferDate: Date | null, fileSize: bigint, newFileSize: bigint, modifiedFileSize: bigint, compressedFileSize: bigint, newCompressedFileSize: bigint, modifiedCompressedFileSize: bigint, fileCount: number, newFileCount: number, modifiedFileCount: number, removedFileCount: number, errorCount: number, speed: number, percent: number, progressCurrent: bigint, progressMax: bigint }, preCommandStates: Array<{ executionState: ExecuteCommandExecutionState, command: { command: string } }>, shareStates: Array<{ share: string, executionState: ShareExecutionState, backupProgression: { startDate: Date, startTransferDate: Date | null, endTransferDate: Date | null, fileSize: bigint, newFileSize: bigint, modifiedFileSize: bigint, compressedFileSize: bigint, newCompressedFileSize: bigint, modifiedCompressedFileSize: bigint, fileCount: number, newFileCount: number, modifiedFileCount: number, removedFileCount: number, errorCount: number, speed: number, percent: number, progressCurrent: bigint, progressMax: bigint }, fileListProgression: { fileSize: bigint, newFileSize: bigint, modifiedFileSize: bigint, newFileCount: number, modifiedFileCount: number, removedFileCount: number } }>, postCommandStates: Array<{ executionState: ExecuteCommandExecutionState, command: { command: string } }> } & { ' $fragmentName'?: 'BackupTaskStateFragment' };

export type RestoreTaskStateFragment = { restoreExecutionState: RestoreExecutionState, restoreErrorState: RestoreErrorState | null, restoreErrorMessage: string | null, restoreProgression: { startDate: Date, startTransferDate: Date | null, endTransferDate: Date | null, fileSize: bigint, newFileSize: bigint, modifiedFileSize: bigint, compressedFileSize: bigint, newCompressedFileSize: bigint, modifiedCompressedFileSize: bigint, fileCount: number, newFileCount: number, modifiedFileCount: number, removedFileCount: number, errorCount: number, speed: number, percent: number, progressCurrent: bigint, progressMax: bigint } } & { ' $fragmentName'?: 'RestoreTaskStateFragment' };

export type RemoveTaskStateFragment = { removeExecutionState: RemoveExecutionState, removeErrorState: RemoveErrorState | null, removeErrorMessage: string | null } & { ' $fragmentName'?: 'RemoveTaskStateFragment' };

export type CleanerTaskStateFragment = { cleanerExecutionState: CleanerExecutionState, cleanerErrorState: CleanerErrorState | null, cleanerErrorMessage: string | null, cleanerProgress: { progressMax: number, progressCurrent: number, fileSize: bigint, compressedFileSize: bigint } } & { ' $fragmentName'?: 'CleanerTaskStateFragment' };

export type FsckTaskStateFragment = { dryRun: boolean, fsckExecutionState: FsckExecutionState, fsckErrorState: FsckErrorState | null, fsckErrorMessage: string | null, refcntProgression: { progressMax: number, progressCurrent: number, errorCount: number, totalCount: number }, unusedProgression: { progressMax: number, progressCurrent: number, inNothing: number, inRefcnt: number, inUnused: number }, missingProgression: { progressMax: number, progressCurrent: number, missing: number }, chunkProgression: { progressMax: number, progressCurrent: number, errorCount: number, totalCount: number } } & { ' $fragmentName'?: 'FsckTaskStateFragment' };

export type ArchiveTaskStateFragment = { currentHost: string | null, hostsDone: number, hostsTotal: number, progressCurrent: bigint, progressMax: bigint, percent: number, fileCount: number, archiveSize: bigint, speed: number, failedHosts: Array<string>, cancelled: boolean, hostStates: Array<{ hostname: string, executionState: ArchiveHostExecutionState, progressCurrent: bigint, progressMax: bigint, percent: number, fileCount: number, archiveSize: bigint | null }> } & { ' $fragmentName'?: 'ArchiveTaskStateFragment' };

export type JobFragment = { jobId: string, kind: JobKind, status: JobStatus, timestamp: number, host: string | null, failedReason: string | null, data:
    | (
      { __typename: 'JobArchiveData' }
      & { ' $fragmentRefs'?: { 'JobArchiveDataFragment': JobArchiveDataFragment } }
    )
    | (
      { __typename: 'JobBackupData' }
      & { ' $fragmentRefs'?: { 'JobBackupDataFragment': JobBackupDataFragment } }
    )
    | (
      { __typename: 'JobCleanupData' }
      & { ' $fragmentRefs'?: { 'JobCleanupDataFragment': JobCleanupDataFragment } }
    )
    | (
      { __typename: 'JobFsckData' }
      & { ' $fragmentRefs'?: { 'JobFsckDataFragment': JobFsckDataFragment } }
    )
    | (
      { __typename: 'JobRemoveData' }
      & { ' $fragmentRefs'?: { 'JobRemoveDataFragment': JobRemoveDataFragment } }
    )
    | (
      { __typename: 'JobRestoreData' }
      & { ' $fragmentRefs'?: { 'JobRestoreDataFragment': JobRestoreDataFragment } }
    )
    | { __typename: 'JobStatsData' }
  , progress:
    | (
      { __typename: 'JobArchiveTaskState' }
      & { ' $fragmentRefs'?: { 'ArchiveTaskStateFragment': ArchiveTaskStateFragment } }
    )
    | (
      { __typename: 'JobBackupTaskState' }
      & { ' $fragmentRefs'?: { 'BackupTaskStateFragment': BackupTaskStateFragment } }
    )
    | (
      { __typename: 'JobCleanerTaskState' }
      & { ' $fragmentRefs'?: { 'CleanerTaskStateFragment': CleanerTaskStateFragment } }
    )
    | (
      { __typename: 'JobFsckTaskState' }
      & { ' $fragmentRefs'?: { 'FsckTaskStateFragment': FsckTaskStateFragment } }
    )
    | (
      { __typename: 'JobRemoveState' }
      & { ' $fragmentRefs'?: { 'RemoveTaskStateFragment': RemoveTaskStateFragment } }
    )
    | (
      { __typename: 'JobRestoreTaskState' }
      & { ' $fragmentRefs'?: { 'RestoreTaskStateFragment': RestoreTaskStateFragment } }
    )
   | null } & { ' $fragmentName'?: 'JobFragment' };

export type TasksQueryVariables = Exact<{
  input: QueueListInput;
}>;


export type TasksQuery = { queue: Array<{ ' $fragmentRefs'?: { 'JobFragment': JobFragment } }> };

export type QueueTasksJobUpdatedSubscriptionVariables = Exact<{ [key: string]: never; }>;


export type QueueTasksJobUpdatedSubscription = { jobUpdated: { ' $fragmentRefs'?: { 'JobFragment': JobFragment } } };

export const EventBackupInformationFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventBackupInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventBackupInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"sharePath"}},{"kind":"Field","name":{"kind":"Name","value":"backupId"}}]}}]} as unknown as DocumentNode<EventBackupInformationFragment, unknown>;
export const EventPoolInformationFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fix"}},{"kind":"Field","name":{"kind":"Name","value":"refcount"}},{"kind":"Field","name":{"kind":"Name","value":"refcountError"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}},{"kind":"Field","name":{"kind":"Name","value":"chunkCount"}},{"kind":"Field","name":{"kind":"Name","value":"chunkError"}}]}}]} as unknown as DocumentNode<EventPoolInformationFragment, unknown>;
export const EventPoolCleanedInformationFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolCleanedInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolCleanedInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"removedHashes"}}]}}]} as unknown as DocumentNode<EventPoolCleanedInformationFragment, unknown>;
export const EventHashConversionInformationFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventHashConversionInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventHashConversionInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"algorithm"}}]}}]} as unknown as DocumentNode<EventHashConversionInformationFragment, unknown>;
export const EventArchiveInformationFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventArchiveInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventArchiveInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}}]}}]} as unknown as DocumentNode<EventArchiveInformationFragment, unknown>;
export const MergedApplicationEventFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"MergedApplicationEvent"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"MergedApplicationEvent"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"uuid"}},{"kind":"Field","name":{"kind":"Name","value":"type"}},{"kind":"Field","name":{"kind":"Name","value":"source"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"endDate"}},{"kind":"Field","name":{"kind":"Name","value":"errorMessages"}},{"kind":"Field","name":{"kind":"Name","value":"status"}},{"kind":"Field","name":{"kind":"Name","value":"information"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventBackupInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventBackupInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventPoolInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolCleanedInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventPoolCleanedInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventHashConversionInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventHashConversionInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventArchiveInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventArchiveInformation"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventBackupInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventBackupInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"sharePath"}},{"kind":"Field","name":{"kind":"Name","value":"backupId"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fix"}},{"kind":"Field","name":{"kind":"Name","value":"refcount"}},{"kind":"Field","name":{"kind":"Name","value":"refcountError"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}},{"kind":"Field","name":{"kind":"Name","value":"chunkCount"}},{"kind":"Field","name":{"kind":"Name","value":"chunkError"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolCleanedInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolCleanedInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"removedHashes"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventHashConversionInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventHashConversionInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"algorithm"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventArchiveInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventArchiveInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}}]}}]} as unknown as DocumentNode<MergedApplicationEventFragment, unknown>;
export const BackupStatusFieldsFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupStatusFields"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"BackupStatusDto"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}}]} as unknown as DocumentNode<BackupStatusFieldsFragment, unknown>;
export const FragmentFileDescriptionFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FragmentFileDescription"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"FileDescription"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"path"}},{"kind":"Field","name":{"kind":"Name","value":"type"}},{"kind":"Field","name":{"kind":"Name","value":"stats"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"ownerId"}},{"kind":"Field","name":{"kind":"Name","value":"groupId"}},{"kind":"Field","name":{"kind":"Name","value":"mode"}},{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"lastModified"}}]}},{"kind":"Field","name":{"kind":"Name","value":"symlink"}}]}}]} as unknown as DocumentNode<FragmentFileDescriptionFragment, unknown>;
export const JobPoolResponseFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobPoolResponse"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobResponse"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]} as unknown as DocumentNode<JobPoolResponseFragment, unknown>;
export const JobBackupDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobBackupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}}]} as unknown as DocumentNode<JobBackupDataFragment, unknown>;
export const JobRestoreDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRestoreData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"destinationDirectory"}},{"kind":"Field","name":{"kind":"Name","value":"files"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"selection"}}]}}]}}]} as unknown as DocumentNode<JobRestoreDataFragment, unknown>;
export const JobRemoveDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRemoveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}}]} as unknown as DocumentNode<JobRemoveDataFragment, unknown>;
export const JobCleanupDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobCleanupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"target"}}]}}]} as unknown as DocumentNode<JobCleanupDataFragment, unknown>;
export const JobFsckDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobFsckData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"verifyChunks"}}]}}]} as unknown as DocumentNode<JobFsckDataFragment, unknown>;
export const JobArchiveDataFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobArchiveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostnames"}}]}}]} as unknown as DocumentNode<JobArchiveDataFragment, unknown>;
export const BackupTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"backupExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"globalProgression"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"preCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"shareStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"backupProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"fileListProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"postCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}}]}}]} as unknown as DocumentNode<BackupTaskStateFragment, unknown>;
export const RestoreTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RestoreTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"restoreExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreProgression"},"name":{"kind":"Name","value":"globalProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}}]}}]} as unknown as DocumentNode<RestoreTaskStateFragment, unknown>;
export const RemoveTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RemoveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"removeExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}}]}}]} as unknown as DocumentNode<RemoveTaskStateFragment, unknown>;
export const CleanerTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"CleanerTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanerTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"cleanerExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerProgress"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}}]}}]}}]} as unknown as DocumentNode<CleanerTaskStateFragment, unknown>;
export const FsckTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FsckTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"fsckExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"refcntProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}},{"kind":"Field","name":{"kind":"Name","value":"unusedProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}}]}},{"kind":"Field","name":{"kind":"Name","value":"missingProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}}]}},{"kind":"Field","name":{"kind":"Name","value":"chunkProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}}]}}]} as unknown as DocumentNode<FsckTaskStateFragment, unknown>;
export const ArchiveTaskStateFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"ArchiveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"currentHost"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}},{"kind":"Field","name":{"kind":"Name","value":"hostStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}}]}}]}}]} as unknown as DocumentNode<ArchiveTaskStateFragment, unknown>;
export const JobFragmentDoc = {"kind":"Document","definitions":[{"kind":"FragmentDefinition","name":{"kind":"Name","value":"Job"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"Job"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobId"}},{"kind":"Field","name":{"kind":"Name","value":"kind"}},{"kind":"Field","name":{"kind":"Name","value":"status"}},{"kind":"Field","name":{"kind":"Name","value":"timestamp"}},{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"failedReason"}},{"kind":"Field","name":{"kind":"Name","value":"data"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobBackupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRestoreData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRemoveData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobCleanupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobFsckData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobArchiveData"}}]}},{"kind":"Field","name":{"kind":"Name","value":"progress"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RestoreTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RemoveTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"CleanerTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"FsckTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"ArchiveTaskState"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobBackupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRestoreData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"destinationDirectory"}},{"kind":"Field","name":{"kind":"Name","value":"files"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"selection"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRemoveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobCleanupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"target"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobFsckData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"verifyChunks"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobArchiveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostnames"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"backupExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"globalProgression"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"preCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"shareStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"backupProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"fileListProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"postCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RestoreTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"restoreExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreProgression"},"name":{"kind":"Name","value":"globalProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RemoveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"removeExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"CleanerTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanerTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"cleanerExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerProgress"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FsckTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"fsckExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"refcntProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}},{"kind":"Field","name":{"kind":"Name","value":"unusedProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}}]}},{"kind":"Field","name":{"kind":"Name","value":"missingProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}}]}},{"kind":"Field","name":{"kind":"Name","value":"chunkProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"ArchiveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"currentHost"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}},{"kind":"Field","name":{"kind":"Name","value":"hostStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}}]}}]}}]} as unknown as DocumentNode<JobFragment, unknown>;
export const PoolHealthDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"PoolHealth"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"poolHealth"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"healthy"}},{"kind":"Field","name":{"kind":"Name","value":"isDirty"}},{"kind":"Field","name":{"kind":"Name","value":"pendingCount"}}]}}]}}]} as unknown as DocumentNode<PoolHealthQuery, PoolHealthQueryVariables>;
export const ArchiveProfilesDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"ArchiveProfiles"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"archiveProfiles"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"name"}},{"kind":"Field","name":{"kind":"Name","value":"enabled"}},{"kind":"Field","name":{"kind":"Name","value":"format"}},{"kind":"Field","name":{"kind":"Name","value":"destination"}},{"kind":"Field","name":{"kind":"Name","value":"scheduleCron"}},{"kind":"Field","name":{"kind":"Name","value":"checksum"}},{"kind":"Field","name":{"kind":"Name","value":"compressionLevel"}},{"kind":"Field","name":{"kind":"Name","value":"hostSelectionMode"}},{"kind":"Field","name":{"kind":"Name","value":"hostSelectionPattern"}},{"kind":"Field","name":{"kind":"Name","value":"hostSelectionHosts"}}]}}]}}]} as unknown as DocumentNode<ArchiveProfilesQuery, ArchiveProfilesQueryVariables>;
export const RunArchiveDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"runArchive"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"profile"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"host"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"runArchive"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"profile"},"value":{"kind":"Variable","name":{"kind":"Name","value":"profile"}}},{"kind":"Argument","name":{"kind":"Name","value":"host"},"value":{"kind":"Variable","name":{"kind":"Name","value":"host"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobIds"}}]}}]}}]} as unknown as DocumentNode<RunArchiveMutation, RunArchiveMutationVariables>;
export const HostDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Host"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"name"}},{"kind":"Field","name":{"kind":"Name","value":"agentVersion"}},{"kind":"Field","name":{"kind":"Name","value":"lastBackup"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"agentVersion"}},{"kind":"Field","name":{"kind":"Name","value":"status"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupStatusFields"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"availibilityState"}},{"kind":"Field","name":{"kind":"Name","value":"timeSinceLastBackup"}},{"kind":"Field","name":{"kind":"Name","value":"dateToNextBackup"}},{"kind":"Field","name":{"kind":"Name","value":"addresses"}},{"kind":"Field","name":{"kind":"Name","value":"configuration"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"operations"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"preCommands"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}},{"kind":"Field","name":{"kind":"Name","value":"operation"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"shares"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"name"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"postCommands"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"schedule"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"activated"}}]}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupStatusFields"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"BackupStatusDto"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}}]} as unknown as DocumentNode<HostQuery, HostQueryVariables>;
export const HostsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Hosts"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hosts"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"name"}},{"kind":"Field","name":{"kind":"Name","value":"lastBackup"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"status"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupStatusFields"}}]}},{"kind":"Field","name":{"kind":"Name","value":"agentVersion"}}]}},{"kind":"Field","name":{"kind":"Name","value":"agentVersion"}},{"kind":"Field","name":{"kind":"Name","value":"availibilityState"}},{"kind":"Field","name":{"kind":"Name","value":"timeSinceLastBackup"}},{"kind":"Field","name":{"kind":"Name","value":"dateToNextBackup"}},{"kind":"Field","name":{"kind":"Name","value":"configuration"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"schedule"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"activated"}}]}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupStatusFields"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"BackupStatusDto"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}}]} as unknown as DocumentNode<HostsQuery, HostsQueryVariables>;
export const BackupDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Backup"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"id"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"backup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}},{"kind":"Argument","name":{"kind":"Name","value":"id"},"value":{"kind":"Variable","name":{"kind":"Name","value":"id"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"status"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupStatusFields"}}]}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"endDate"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"shareRecords"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"path"}},{"kind":"Field","name":{"kind":"Name","value":"snapshotMethod"}},{"kind":"Field","name":{"kind":"Name","value":"snapshotFailureReason"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupStatusFields"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"BackupStatusDto"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}}]} as unknown as DocumentNode<BackupQuery, BackupQueryVariables>;
export const BackupsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Backups"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"backups"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"status"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupStatusFields"}}]}},{"kind":"Field","name":{"kind":"Name","value":"retentionCategory"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"endDate"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupStatusFields"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"BackupStatusDto"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}}]} as unknown as DocumentNode<BackupsQuery, BackupsQueryVariables>;
export const BackupsBrowseDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"BackupsBrowse"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"id"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"sharePath"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"path"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"Buffer"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"backup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}},{"kind":"Argument","name":{"kind":"Name","value":"id"},"value":{"kind":"Variable","name":{"kind":"Name","value":"id"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}},{"kind":"Field","name":{"kind":"Name","value":"files"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"sharePath"},"value":{"kind":"Variable","name":{"kind":"Name","value":"sharePath"}}},{"kind":"Argument","name":{"kind":"Name","value":"path"},"value":{"kind":"Variable","name":{"kind":"Name","value":"path"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"FragmentFileDescription"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FragmentFileDescription"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"FileDescription"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"path"}},{"kind":"Field","name":{"kind":"Name","value":"type"}},{"kind":"Field","name":{"kind":"Name","value":"stats"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"ownerId"}},{"kind":"Field","name":{"kind":"Name","value":"groupId"}},{"kind":"Field","name":{"kind":"Name","value":"mode"}},{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"lastModified"}}]}},{"kind":"Field","name":{"kind":"Name","value":"symlink"}}]}}]} as unknown as DocumentNode<BackupsBrowseQuery, BackupsBrowseQueryVariables>;
export const CreateBackupDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"createBackup"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"createBackup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]}}]} as unknown as DocumentNode<CreateBackupMutation, CreateBackupMutationVariables>;
export const PurgeRetentionDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"purgeRetention"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"purgeRetention"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]}}]} as unknown as DocumentNode<PurgeRetentionMutation, PurgeRetentionMutationVariables>;
export const RemoveBackupDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"removeBackup"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"id"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"removeBackup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}},{"kind":"Argument","name":{"kind":"Name","value":"id"},"value":{"kind":"Variable","name":{"kind":"Name","value":"id"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]}}]} as unknown as DocumentNode<RemoveBackupMutation, RemoveBackupMutationVariables>;
export const SharesBrowseDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"SharesBrowse"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"id"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"backup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}},{"kind":"Argument","name":{"kind":"Name","value":"id"},"value":{"kind":"Variable","name":{"kind":"Name","value":"id"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}},{"kind":"Field","name":{"kind":"Name","value":"shares"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"FragmentFileDescription"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FragmentFileDescription"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"FileDescription"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"path"}},{"kind":"Field","name":{"kind":"Name","value":"type"}},{"kind":"Field","name":{"kind":"Name","value":"stats"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"ownerId"}},{"kind":"Field","name":{"kind":"Name","value":"groupId"}},{"kind":"Field","name":{"kind":"Name","value":"mode"}},{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"lastModified"}}]}},{"kind":"Field","name":{"kind":"Name","value":"symlink"}}]}}]} as unknown as DocumentNode<SharesBrowseQuery, SharesBrowseQueryVariables>;
export const CancelJobDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"cancelJob"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"taskId"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"cancelJob"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"taskId"},"value":{"kind":"Variable","name":{"kind":"Name","value":"taskId"}}}]}]}}]} as unknown as DocumentNode<CancelJobMutation, CancelJobMutationVariables>;
export const BackupUpdatedDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"subscription","name":{"kind":"Name","value":"BackupUpdated"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"backupUpdated"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"hostname"},"value":{"kind":"Variable","name":{"kind":"Name","value":"hostname"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"status"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statusType"}},{"kind":"Field","name":{"kind":"Name","value":"finishingStage"}},{"kind":"Field","name":{"kind":"Name","value":"abortingStage"}},{"kind":"Field","name":{"kind":"Name","value":"failedStage"}},{"kind":"Field","name":{"kind":"Name","value":"removingStage"}}]}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"endDate"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"existingFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}}]}}]}}]} as unknown as DocumentNode<BackupUpdatedSubscription, BackupUpdatedSubscriptionVariables>;
export const JobRemoveUpdatedDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"subscription","name":{"kind":"Name","value":"JobRemoveUpdated"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"host"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"kind"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobUpdated"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"host"},"value":{"kind":"Variable","name":{"kind":"Name","value":"host"}}},{"kind":"Argument","name":{"kind":"Name","value":"kind"},"value":{"kind":"Variable","name":{"kind":"Name","value":"kind"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobId"}},{"kind":"Field","name":{"kind":"Name","value":"status"}}]}}]}}]} as unknown as DocumentNode<JobRemoveUpdatedSubscription, JobRemoveUpdatedSubscriptionVariables>;
export const JobBackupUpdatedDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"subscription","name":{"kind":"Name","value":"JobBackupUpdated"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"host"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"kind"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"String"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobUpdated"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"host"},"value":{"kind":"Variable","name":{"kind":"Name","value":"host"}}},{"kind":"Argument","name":{"kind":"Name","value":"kind"},"value":{"kind":"Variable","name":{"kind":"Name","value":"kind"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobId"}},{"kind":"Field","name":{"kind":"Name","value":"status"}}]}}]}}]} as unknown as DocumentNode<JobBackupUpdatedSubscription, JobBackupUpdatedSubscriptionVariables>;
export const RestoreBackupDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"restoreBackup"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"input"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"RestoreInput"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"restoreBackup"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"input"},"value":{"kind":"Variable","name":{"kind":"Name","value":"input"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobPoolResponse"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobPoolResponse"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobResponse"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]} as unknown as DocumentNode<RestoreBackupMutation, RestoreBackupMutationVariables>;
export const ClearCacheDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"clearCache"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"clearCache"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]}}]} as unknown as DocumentNode<ClearCacheMutation, ClearCacheMutationVariables>;
export const EventsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Events"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"firstEvent"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"DateTime"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"lastEvent"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"DateTime"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"filter"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"EventsFilterInput"}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"limit"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"Int"}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"offset"}},"type":{"kind":"NamedType","name":{"kind":"Name","value":"Int"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"events"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"firstEvent"},"value":{"kind":"Variable","name":{"kind":"Name","value":"firstEvent"}}},{"kind":"Argument","name":{"kind":"Name","value":"lastEvent"},"value":{"kind":"Variable","name":{"kind":"Name","value":"lastEvent"}}},{"kind":"Argument","name":{"kind":"Name","value":"filter"},"value":{"kind":"Variable","name":{"kind":"Name","value":"filter"}}},{"kind":"Argument","name":{"kind":"Name","value":"limit"},"value":{"kind":"Variable","name":{"kind":"Name","value":"limit"}}},{"kind":"Argument","name":{"kind":"Name","value":"offset"},"value":{"kind":"Variable","name":{"kind":"Name","value":"offset"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"items"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"MergedApplicationEvent"}}]}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventBackupInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventBackupInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"sharePath"}},{"kind":"Field","name":{"kind":"Name","value":"backupId"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fix"}},{"kind":"Field","name":{"kind":"Name","value":"refcount"}},{"kind":"Field","name":{"kind":"Name","value":"refcountError"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}},{"kind":"Field","name":{"kind":"Name","value":"chunkCount"}},{"kind":"Field","name":{"kind":"Name","value":"chunkError"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventPoolCleanedInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolCleanedInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"removedHashes"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventHashConversionInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventHashConversionInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"count"}},{"kind":"Field","name":{"kind":"Name","value":"algorithm"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"EventArchiveInformation"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventArchiveInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"MergedApplicationEvent"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"MergedApplicationEvent"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"uuid"}},{"kind":"Field","name":{"kind":"Name","value":"type"}},{"kind":"Field","name":{"kind":"Name","value":"source"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"endDate"}},{"kind":"Field","name":{"kind":"Name","value":"errorMessages"}},{"kind":"Field","name":{"kind":"Name","value":"status"}},{"kind":"Field","name":{"kind":"Name","value":"information"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventBackupInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventBackupInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventPoolInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventPoolCleanedInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventPoolCleanedInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventHashConversionInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventHashConversionInformation"}}]}},{"kind":"InlineFragment","typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"EventArchiveInformation"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"EventArchiveInformation"}}]}}]}}]}}]} as unknown as DocumentNode<EventsQuery, EventsQueryVariables>;
export const CleanupPoolDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"cleanupPool"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"cleanupPool"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobPoolResponse"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobPoolResponse"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobResponse"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]} as unknown as DocumentNode<CleanupPoolMutation, CleanupPoolMutationVariables>;
export const CheckAndFixPoolDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"mutation","name":{"kind":"Name","value":"checkAndFixPool"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"fix"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"Boolean"}}}},{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"verifyChunks"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"Boolean"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"checkAndFixPool"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"fix"},"value":{"kind":"Variable","name":{"kind":"Name","value":"fix"}}},{"kind":"Argument","name":{"kind":"Name","value":"verifyChunks"},"value":{"kind":"Variable","name":{"kind":"Name","value":"verifyChunks"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobPoolResponse"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobPoolResponse"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobResponse"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"id"}}]}}]} as unknown as DocumentNode<CheckAndFixPoolMutation, CheckAndFixPoolMutationVariables>;
export const ServerInformationsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"ServerInformations"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"informations"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"uptime"}},{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"woodstockVersion"}}]}}]}}]} as unknown as DocumentNode<ServerInformationsQuery, ServerInformationsQueryVariables>;
export const DiskUsageStatisticsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"DiskUsageStatistics"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statistics"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hosts"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"compressedSize"}}]}}]}}]}}]} as unknown as DocumentNode<DiskUsageStatisticsQuery, DiskUsageStatisticsQueryVariables>;
export const QueueStatisticsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"QueueStatistics"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"queueStats"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"pending"}},{"kind":"Field","name":{"kind":"Name","value":"running"}},{"kind":"Field","name":{"kind":"Name","value":"success"}},{"kind":"Field","name":{"kind":"Name","value":"failed"}},{"kind":"Field","name":{"kind":"Name","value":"dead"}}]}}]}}]} as unknown as DocumentNode<QueueStatisticsQuery, QueueStatisticsQueryVariables>;
export const PoolStatisticsDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"PoolStatistics"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"statistics"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"diskUsage"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"used"}},{"kind":"Field","name":{"kind":"Name","value":"usedLastMonth"}},{"kind":"Field","name":{"kind":"Name","value":"free"}},{"kind":"Field","name":{"kind":"Name","value":"total"}}]}},{"kind":"Field","name":{"kind":"Name","value":"poolUsage"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"nbChunk"}},{"kind":"Field","name":{"kind":"Name","value":"nbChunkLastMonth"}},{"kind":"Field","name":{"kind":"Name","value":"nbChunkRange"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"time"}},{"kind":"Field","name":{"kind":"Name","value":"value"}}]}},{"kind":"Field","name":{"kind":"Name","value":"nbRef"}},{"kind":"Field","name":{"kind":"Name","value":"nbRefLastMonth"}},{"kind":"Field","name":{"kind":"Name","value":"size"}},{"kind":"Field","name":{"kind":"Name","value":"compressedSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedSizeLastMonth"}},{"kind":"Field","name":{"kind":"Name","value":"compressedSizeRange"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"time"}},{"kind":"Field","name":{"kind":"Name","value":"value"}}]}},{"kind":"Field","name":{"kind":"Name","value":"unusedSize"}}]}}]}}]}}]} as unknown as DocumentNode<PoolStatisticsQuery, PoolStatisticsQueryVariables>;
export const SystemInfoDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"SystemInfo"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"informations"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"woodstockVersion"}},{"kind":"Field","name":{"kind":"Name","value":"services"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"serviceType"}},{"kind":"Field","name":{"kind":"Name","value":"instanceId"}},{"kind":"Field","name":{"kind":"Name","value":"version"}},{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"startedAt"}}]}}]}}]}}]} as unknown as DocumentNode<SystemInfoQuery, SystemInfoQueryVariables>;
export const TasksDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"query","name":{"kind":"Name","value":"Tasks"},"variableDefinitions":[{"kind":"VariableDefinition","variable":{"kind":"Variable","name":{"kind":"Name","value":"input"}},"type":{"kind":"NonNullType","type":{"kind":"NamedType","name":{"kind":"Name","value":"QueueListInput"}}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"queue"},"arguments":[{"kind":"Argument","name":{"kind":"Name","value":"input"},"value":{"kind":"Variable","name":{"kind":"Name","value":"input"}}}],"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"Job"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobBackupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRestoreData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"destinationDirectory"}},{"kind":"Field","name":{"kind":"Name","value":"files"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"selection"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRemoveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobCleanupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"target"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobFsckData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"verifyChunks"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobArchiveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostnames"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"backupExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"globalProgression"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"preCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"shareStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"backupProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"fileListProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"postCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RestoreTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"restoreExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreProgression"},"name":{"kind":"Name","value":"globalProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RemoveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"removeExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"CleanerTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanerTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"cleanerExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerProgress"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FsckTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"fsckExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"refcntProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}},{"kind":"Field","name":{"kind":"Name","value":"unusedProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}}]}},{"kind":"Field","name":{"kind":"Name","value":"missingProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}}]}},{"kind":"Field","name":{"kind":"Name","value":"chunkProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"ArchiveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"currentHost"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}},{"kind":"Field","name":{"kind":"Name","value":"hostStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"Job"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"Job"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobId"}},{"kind":"Field","name":{"kind":"Name","value":"kind"}},{"kind":"Field","name":{"kind":"Name","value":"status"}},{"kind":"Field","name":{"kind":"Name","value":"timestamp"}},{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"failedReason"}},{"kind":"Field","name":{"kind":"Name","value":"data"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobBackupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRestoreData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRemoveData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobCleanupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobFsckData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobArchiveData"}}]}},{"kind":"Field","name":{"kind":"Name","value":"progress"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RestoreTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RemoveTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"CleanerTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"FsckTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"ArchiveTaskState"}}]}}]}}]} as unknown as DocumentNode<TasksQuery, TasksQueryVariables>;
export const QueueTasksJobUpdatedDocument = {"kind":"Document","definitions":[{"kind":"OperationDefinition","operation":"subscription","name":{"kind":"Name","value":"QueueTasksJobUpdated"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobUpdated"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"FragmentSpread","name":{"kind":"Name","value":"Job"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobBackupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRestoreData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"ip"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"destinationDirectory"}},{"kind":"Field","name":{"kind":"Name","value":"files"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"selection"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobRemoveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"number"}},{"kind":"Field","name":{"kind":"Name","value":"startDate"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobCleanupData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanupData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"target"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobFsckData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"verifyChunks"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"JobArchiveData"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveData"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"profileName"}},{"kind":"Field","name":{"kind":"Name","value":"hostnames"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"BackupTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobBackupTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"backupExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"backupErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"globalProgression"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"preCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"shareStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"share"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"backupProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}},{"kind":"Field","name":{"kind":"Name","value":"fileListProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}}]}}]}},{"kind":"Field","name":{"kind":"Name","value":"postCommandStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"command"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"command"}}]}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RestoreTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRestoreTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"restoreExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"restoreProgression"},"name":{"kind":"Name","value":"globalProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"startDate"}},{"kind":"Field","name":{"kind":"Name","value":"startTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"endTransferDate"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"newCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedCompressedFileSize"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"newFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"modifiedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"removedFileCount"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"RemoveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobRemoveState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"removeExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"removeErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"CleanerTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobCleanerTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"cleanerExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","alias":{"kind":"Name","value":"cleanerProgress"},"name":{"kind":"Name","value":"progression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"fileSize"}},{"kind":"Field","name":{"kind":"Name","value":"compressedFileSize"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"FsckTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobFsckTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","alias":{"kind":"Name","value":"fsckExecutionState"},"name":{"kind":"Name","value":"executionState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorState"},"name":{"kind":"Name","value":"errorState"}},{"kind":"Field","alias":{"kind":"Name","value":"fsckErrorMessage"},"name":{"kind":"Name","value":"errorMessage"}},{"kind":"Field","name":{"kind":"Name","value":"dryRun"}},{"kind":"Field","name":{"kind":"Name","value":"refcntProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}},{"kind":"Field","name":{"kind":"Name","value":"unusedProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"inNothing"}},{"kind":"Field","name":{"kind":"Name","value":"inRefcnt"}},{"kind":"Field","name":{"kind":"Name","value":"inUnused"}}]}},{"kind":"Field","name":{"kind":"Name","value":"missingProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"missing"}}]}},{"kind":"Field","name":{"kind":"Name","value":"chunkProgression"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"errorCount"}},{"kind":"Field","name":{"kind":"Name","value":"totalCount"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"ArchiveTaskState"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"JobArchiveTaskState"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"currentHost"}},{"kind":"Field","name":{"kind":"Name","value":"hostsDone"}},{"kind":"Field","name":{"kind":"Name","value":"hostsTotal"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}},{"kind":"Field","name":{"kind":"Name","value":"speed"}},{"kind":"Field","name":{"kind":"Name","value":"failedHosts"}},{"kind":"Field","name":{"kind":"Name","value":"cancelled"}},{"kind":"Field","name":{"kind":"Name","value":"hostStates"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"hostname"}},{"kind":"Field","name":{"kind":"Name","value":"executionState"}},{"kind":"Field","name":{"kind":"Name","value":"progressCurrent"}},{"kind":"Field","name":{"kind":"Name","value":"progressMax"}},{"kind":"Field","name":{"kind":"Name","value":"percent"}},{"kind":"Field","name":{"kind":"Name","value":"fileCount"}},{"kind":"Field","name":{"kind":"Name","value":"archiveSize"}}]}}]}},{"kind":"FragmentDefinition","name":{"kind":"Name","value":"Job"},"typeCondition":{"kind":"NamedType","name":{"kind":"Name","value":"Job"}},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"jobId"}},{"kind":"Field","name":{"kind":"Name","value":"kind"}},{"kind":"Field","name":{"kind":"Name","value":"status"}},{"kind":"Field","name":{"kind":"Name","value":"timestamp"}},{"kind":"Field","name":{"kind":"Name","value":"host"}},{"kind":"Field","name":{"kind":"Name","value":"failedReason"}},{"kind":"Field","name":{"kind":"Name","value":"data"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobBackupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRestoreData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobRemoveData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobCleanupData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobFsckData"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"JobArchiveData"}}]}},{"kind":"Field","name":{"kind":"Name","value":"progress"},"selectionSet":{"kind":"SelectionSet","selections":[{"kind":"Field","name":{"kind":"Name","value":"__typename"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"BackupTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RestoreTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"RemoveTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"CleanerTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"FsckTaskState"}},{"kind":"FragmentSpread","name":{"kind":"Name","value":"ArchiveTaskState"}}]}}]}}]} as unknown as DocumentNode<QueueTasksJobUpdatedSubscription, QueueTasksJobUpdatedSubscriptionVariables>;
import { bigintTypePolicy, dateTypePolicy } from '../utils/graphql.utils';

export const scalarTypePolicies = {
  ArchiveHostState: {
    fields: { archiveSize: bigintTypePolicy, progressCurrent: bigintTypePolicy, progressMax: bigintTypePolicy },
  },
  BackupEx: {
    fields: {
      compressedFileSize: bigintTypePolicy,
      endDate: dateTypePolicy,
      existingCompressedFileSize: bigintTypePolicy,
      existingFileSize: bigintTypePolicy,
      fileSize: bigintTypePolicy,
      modifiedCompressedFileSize: bigintTypePolicy,
      modifiedFileSize: bigintTypePolicy,
      newCompressedFileSize: bigintTypePolicy,
      newFileSize: bigintTypePolicy,
      startDate: dateTypePolicy,
    },
  },
  BackupProgression: {
    fields: {
      compressedFileSize: bigintTypePolicy,
      endTransferDate: dateTypePolicy,
      fileSize: bigintTypePolicy,
      modifiedCompressedFileSize: bigintTypePolicy,
      modifiedFileSize: bigintTypePolicy,
      newCompressedFileSize: bigintTypePolicy,
      newFileSize: bigintTypePolicy,
      progressCurrent: bigintTypePolicy,
      progressMax: bigintTypePolicy,
      startDate: dateTypePolicy,
      startTransferDate: dateTypePolicy,
    },
  },
  BigIntTimeSerie: { fields: { time: dateTypePolicy, value: bigintTypePolicy } },
  CleanerProgression: { fields: { compressedFileSize: bigintTypePolicy, fileSize: bigintTypePolicy } },
  DiskUsage: {
    fields: {
      free: bigintTypePolicy,
      freeLastMonth: bigintTypePolicy,
      total: bigintTypePolicy,
      totalLastMonth: bigintTypePolicy,
      used: bigintTypePolicy,
      usedLastMonth: bigintTypePolicy,
    },
  },
  EventArchiveInformation: { fields: { archiveSize: bigintTypePolicy } },
  EventPoolCleanedInformation: { fields: { size: bigintTypePolicy } },
  FileListProgression: {
    fields: { fileSize: bigintTypePolicy, modifiedFileSize: bigintTypePolicy, newFileSize: bigintTypePolicy },
  },
  FileStat: {
    fields: {
      compressedSize: bigintTypePolicy,
      dev: bigintTypePolicy,
      ino: bigintTypePolicy,
      nlink: bigintTypePolicy,
      rdev: bigintTypePolicy,
      size: bigintTypePolicy,
    },
  },
  Host: { fields: { dateToNextBackup: dateTypePolicy } },
  HostStatistics: {
    fields: {
      compressedSize: bigintTypePolicy,
      compressedSizeLastMonth: bigintTypePolicy,
      size: bigintTypePolicy,
      sizeLastMonth: bigintTypePolicy,
    },
  },
  JobArchiveTaskState: {
    fields: { archiveSize: bigintTypePolicy, progressCurrent: bigintTypePolicy, progressMax: bigintTypePolicy },
  },
  JobBackupData: { fields: { startDate: dateTypePolicy } },
  JobRemoveData: { fields: { startDate: dateTypePolicy } },
  JobRestoreData: { fields: { startDate: dateTypePolicy } },
  MergedApplicationEvent: { fields: { endDate: dateTypePolicy, startDate: dateTypePolicy } },
  NumberTimeSerie: { fields: { time: dateTypePolicy } },
  PoolUsage: {
    fields: {
      compressedSize: bigintTypePolicy,
      compressedSizeLastMonth: bigintTypePolicy,
      size: bigintTypePolicy,
      sizeLastMonth: bigintTypePolicy,
      unusedSize: bigintTypePolicy,
      unusedSizeLastMonth: bigintTypePolicy,
    },
  },
  QueueStats: { fields: { lastExecution: dateTypePolicy, nextWakeup: dateTypePolicy } },
};
