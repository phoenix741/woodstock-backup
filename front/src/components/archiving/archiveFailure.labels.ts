import { ArchiveErrorType } from '@/generated/graphql';

const archiveErrorTypeLabels: Record<ArchiveErrorType, string> = {
  [ArchiveErrorType.PoolUnreadable]: 'Unreadable content in the pool',
  [ArchiveErrorType.PermissionDenied]: 'Permission denied',
  [ArchiveErrorType.NoSpace]: 'Not enough space',
  [ArchiveErrorType.ReadOnly]: 'Read-only filesystem',
  [ArchiveErrorType.Conflict]: 'Conflict with an existing entry',
  [ArchiveErrorType.NotFound]: 'Path not found',
  [ArchiveErrorType.Other]: 'Other',
};

export function archiveErrorTypeLabel(type: ArchiveErrorType): string {
  return archiveErrorTypeLabels[type] ?? type;
}
