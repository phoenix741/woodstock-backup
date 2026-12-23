use async_graphql::{Enum, InputObject, SimpleObject, Union};
use chrono::{TimeZone, Utc};

use crate::graphql::scalars::BigIntScalar;

#[derive(Enum, Debug, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::EventType")]
pub enum EventType {
    Backup,
    Restore,
    Delete,
    PoolChecked,
    PoolCleaned,
    HashConversion,
    Archive,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::EventStep")]
pub enum EventStep {
    Start,
    End,
}

#[derive(Enum, Debug, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::EventSource")]
pub enum EventSource {
    User,
    Woodstock,
    Import,
    Cli,
}

#[derive(Enum, Debug, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::EventStatus")]
pub enum EventStatus {
    None,
    Success,
    ClientDisconnected,
    ServerCrashed,
    GenericError,
    Cancelled,
    Aborted,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::ChunkAlgorithm")]
pub enum ChunkAlgorithm {
    Blake3,
    #[graphql(name = "Sha3_256")]
    Sha3256,
    #[graphql(name = "Sha2_256")]
    Sha2256,
}

#[derive(SimpleObject, Clone)]
pub struct EventBackupInformation {
    pub hostname: String,
    pub number: i32,
    #[graphql(name = "sharePath")]
    pub share_path: Vec<String>,
    /// UUID of the backup, when known (older on-disk events may predate this field)
    #[graphql(name = "backupId")]
    pub backup_id: Option<String>,
}

#[derive(SimpleObject, Clone)]
pub struct EventPoolInformation {
    pub fix: bool,
    pub refcount: i32,
    #[graphql(name = "refcountError")]
    pub refcount_error: i32,
    #[graphql(name = "inUnused")]
    pub in_unused: i32,
    #[graphql(name = "inRefcnt")]
    pub in_refcnt: i32,
    #[graphql(name = "inNothing")]
    pub in_nothing: i32,
    pub missing: i32,
    #[graphql(name = "chunkCount")]
    pub chunk_count: i32,
    #[graphql(name = "chunkError")]
    pub chunk_error: i32,
}

#[derive(SimpleObject, Clone)]
pub struct EventPoolCleanedInformation {
    pub size: BigIntScalar,
    pub count: i32,
    #[graphql(name = "removedHashes")]
    pub removed_hashes: Vec<String>,
}

#[derive(SimpleObject, Clone)]
pub struct EventHashConversionInformation {
    pub count: i32,
    pub algorithm: ChunkAlgorithm,
}

#[derive(Enum, Debug, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "woodstock::ArchiveErrorType")]
pub enum ArchiveErrorType {
    Other,
    PoolUnreadable,
    PermissionDenied,
    NoSpace,
    ReadOnly,
    Conflict,
    NotFound,
}

/// How many entries of one host are missing from its archive for one type of error.
#[derive(SimpleObject, Clone)]
pub struct ArchiveSkippedEntries {
    pub error_type: ArchiveErrorType,
    pub count: BigIntScalar,
}
impl From<woodstock::ArchiveSkippedEntries> for ArchiveSkippedEntries {
    fn from(skipped: woodstock::ArchiveSkippedEntries) -> Self {
        Self {
            error_type: skipped.error_type().into(),
            count: BigIntScalar(skipped.count),
        }
    }
}

/// Why a host is failed: a global error, or the entries that were skipped.
#[derive(SimpleObject, Clone)]
pub struct ArchiveHostFailure {
    pub hostname: String,
    pub message: String,
    pub skipped: Vec<ArchiveSkippedEntries>,
}
impl From<woodstock::ArchiveHostFailure> for ArchiveHostFailure {
    fn from(failure: woodstock::ArchiveHostFailure) -> Self {
        Self {
            hostname: failure.hostname,
            message: failure.message,
            skipped: failure.skipped.into_iter().map(Into::into).collect(),
        }
    }
}

/// The failures of an archive event. The versions that did not record the reasons only
/// wrote the names of the hosts.
fn host_failures(
    failures: Vec<woodstock::ArchiveHostFailure>,
    deprecated_failed_hosts: Vec<String>,
) -> Vec<ArchiveHostFailure> {
    if failures.is_empty() {
        return deprecated_failed_hosts
            .into_iter()
            .map(|hostname| ArchiveHostFailure {
                hostname,
                message: String::new(),
                skipped: Vec::new(),
            })
            .collect();
    }
    failures.into_iter().map(Into::into).collect()
}

#[derive(SimpleObject, Clone)]
pub struct EventArchiveInformation {
    #[graphql(name = "profileName")]
    pub profile_name: String,
    #[graphql(name = "hostsTotal")]
    pub hosts_total: i32,
    #[graphql(name = "hostsDone")]
    pub hosts_done: i32,
    #[graphql(name = "fileCount")]
    pub file_count: i32,
    #[graphql(name = "archiveSize")]
    pub archive_size: BigIntScalar,
    pub cancelled: bool,
    /// Identifier of the job, to read its log. Not recorded by older versions.
    #[graphql(name = "jobId")]
    pub job_id: Option<String>,
    /// The hosts that failed. The events of older versions only have their names.
    #[graphql(name = "hostFailures")]
    pub host_failures: Vec<ArchiveHostFailure>,
}

#[derive(Union, Clone)]
pub enum EventInformation {
    EventBackupInformation(EventBackupInformation),
    EventPoolInformation(EventPoolInformation),
    EventPoolCleanedInformation(EventPoolCleanedInformation),
    EventHashConversionInformation(EventHashConversionInformation),
    EventArchiveInformation(EventArchiveInformation),
}

#[derive(SimpleObject, Clone)]
pub struct ApplicationEvent {
    pub uuid: String,
    #[graphql(name = "type")]
    pub type_: EventType,
    pub step: EventStep,
    pub source: EventSource,
    pub timestamp: chrono::DateTime<Utc>,
    #[graphql(name = "errorMessages")]
    pub error_messages: Vec<String>,
    pub status: EventStatus,
    pub information: Option<EventInformation>,
}

/// Logical event: a Start+End pair sharing the same `uuid`, merged into a single row.
#[derive(SimpleObject, Clone)]
pub struct MergedApplicationEvent {
    pub uuid: String,
    #[graphql(name = "type")]
    pub type_: EventType,
    pub source: EventSource,
    #[graphql(name = "startDate")]
    pub start_date: Option<chrono::DateTime<Utc>>,
    #[graphql(name = "endDate")]
    pub end_date: Option<chrono::DateTime<Utc>>,
    #[graphql(name = "errorMessages")]
    pub error_messages: Vec<String>,
    pub status: EventStatus,
    pub information: Option<EventInformation>,
}

#[derive(SimpleObject)]
pub struct EventsPage {
    pub items: Vec<MergedApplicationEvent>,
    #[graphql(name = "totalCount")]
    pub total_count: i32,
}

#[derive(InputObject, Default, Debug)]
pub struct EventsFilterInput {
    #[graphql(name = "type")]
    pub type_: Option<EventType>,
    pub status: Option<EventStatus>,
    pub source: Option<EventSource>,
    pub hostname: Option<String>,
}

impl From<woodstock::Event> for ApplicationEvent {
    fn from(e: woodstock::Event) -> Self {
        let uuid =
            e.id.iter()
                .map(|b| format!("{:02x}", b))
                .collect::<String>();
        let ts = e.timestamp as i64;
        let timestamp = Utc
            .timestamp_opt(ts, 0)
            .single()
            // SAFETY: timestamp 0 is always valid for from_timestamp_millis()
            .unwrap_or(chrono::DateTime::<Utc>::UNIX_EPOCH);

        let information = e.information.and_then(|info| match info {
            woodstock::event::Information::Backup(b) => Some(
                EventInformation::EventBackupInformation(EventBackupInformation {
                    hostname: b.hostname,
                    number: b.number as i32,
                    share_path: b.share_path,
                    backup_id: (!b.id.is_empty()).then_some(b.id),
                }),
            ),
            woodstock::event::Information::PoolCleaned(pc) => Some(
                EventInformation::EventPoolCleanedInformation(EventPoolCleanedInformation {
                    size: BigIntScalar(pc.size),
                    count: pc.count as i32,
                    removed_hashes: pc
                        .removed_hashes
                        .iter()
                        .map(|h| h.iter().map(|b| format!("{:02x}", b)).collect::<String>())
                        .collect(),
                }),
            ),
            woodstock::event::Information::Pool(p) => Some(EventInformation::EventPoolInformation(
                EventPoolInformation {
                    fix: p.fix,
                    refcount: p.refcount as i32,
                    refcount_error: p.refcount_error as i32,
                    in_unused: p.in_unused as i32,
                    in_refcnt: p.in_refcnt as i32,
                    in_nothing: p.in_nothing as i32,
                    missing: p.missing as i32,
                    chunk_count: p.chunk_count as i32,
                    chunk_error: p.chunk_error as i32,
                },
            )),
            woodstock::event::Information::HashConversion(h) => Some(
                EventInformation::EventHashConversionInformation(EventHashConversionInformation {
                    count: h.count as i32,
                    algorithm: woodstock::ChunkAlgorithm::try_from(h.algorithm)
                        .unwrap_or(woodstock::ChunkAlgorithm::Blake3)
                        .into(),
                }),
            ),
            woodstock::event::Information::Archive(a) => Some(
                EventInformation::EventArchiveInformation(EventArchiveInformation {
                    profile_name: a.profile_name,
                    hosts_total: a.hosts_total as i32,
                    hosts_done: a.hosts_done as i32,
                    file_count: a.file_count as i32,
                    archive_size: BigIntScalar(a.archive_size),
                    cancelled: a.cancelled,
                    job_id: (!a.job_id.is_empty()).then_some(a.job_id),
                    host_failures: host_failures(a.host_failures, a.deprecated_failed_hosts),
                }),
            ),
        });

        Self {
            uuid,
            type_: (woodstock::EventType::try_from(e.event_type)
                .unwrap_or(woodstock::EventType::Backup))
            .into(),
            step: (woodstock::EventStep::try_from(e.step).unwrap_or(woodstock::EventStep::Start))
                .into(),
            source: (woodstock::EventSource::try_from(e.source)
                .unwrap_or(woodstock::EventSource::User))
            .into(),
            timestamp,
            error_messages: e.error_messages,
            status: (woodstock::EventStatus::try_from(e.status)
                .unwrap_or(woodstock::EventStatus::None))
            .into(),
            information,
        }
    }
}

#[cfg(test)]
mod archive_tests {
    use super::*;

    #[test]
    fn an_old_archive_event_still_names_its_failed_hosts() {
        let failures = host_failures(Vec::new(), vec!["web".into()]);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].hostname, "web");
        assert!(failures[0].message.is_empty());
    }
}
