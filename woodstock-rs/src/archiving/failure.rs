//! Why a host is reported as failed: a bounded summary, kept in the progress of the run and
//! in its event. The log of the job has the complete list.
//!
//! The [`ArchiveErrorType`] of an entry is for display only. Nothing may depend on it:
//! neither the state of the host, nor what is retried, nor what is logged.

use std::fmt;
use std::io;

use eyre::Report;

use crate::manifest::PoolReadError;
use crate::{ArchiveErrorType, ArchiveHostFailure, ArchiveSkippedEntries};

/// Characters kept of the message of a host.
const MAX_MESSAGE_CHARS: usize = 1024;

impl ArchiveErrorType {
    /// Deduces the type of `error` from where it comes from, then from its
    /// [`io::ErrorKind`]: a `NotFound` is a lost content if it comes from the pool, and a
    /// missing path if it comes from the destination.
    #[must_use]
    pub fn of(error: &Report) -> Self {
        let from_pool = |error: &io::Error| {
            error
                .get_ref()
                .is_some_and(|cause| cause.is::<PoolReadError>())
        };
        if error
            .chain()
            .any(|cause| cause.downcast_ref::<io::Error>().is_some_and(from_pool))
        {
            return Self::PoolUnreadable;
        }
        let Some(error) = error
            .chain()
            .find_map(|cause| cause.downcast_ref::<io::Error>())
        else {
            return Self::Other;
        };
        match error.kind() {
            io::ErrorKind::PermissionDenied => Self::PermissionDenied,
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::NoSpace,
            io::ErrorKind::ReadOnlyFilesystem => Self::ReadOnly,
            io::ErrorKind::AlreadyExists
            | io::ErrorKind::IsADirectory
            | io::ErrorKind::NotADirectory
            | io::ErrorKind::DirectoryNotEmpty => Self::Conflict,
            io::ErrorKind::NotFound => Self::NotFound,
            _ => Self::Other,
        }
    }

    /// The name shown to the administrator.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::PoolUnreadable => "Unreadable content in the pool",
            Self::PermissionDenied => "Permission denied",
            Self::NoSpace => "Not enough space",
            Self::ReadOnly => "Read-only filesystem",
            Self::Conflict => "Conflict with an existing entry",
            Self::NotFound => "Path not found",
            Self::Other => "Other",
        }
    }
}

/// The entries that are missing from the archive of a host although they should be there,
/// counted by type of error. The log of the job says which ones, and why.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkippedEntries {
    groups: Vec<ArchiveSkippedEntries>,
}

impl SkippedEntries {
    /// Counts an entry skipped because of `error`.
    pub fn record(&mut self, error: &Report) {
        self.group(ArchiveErrorType::of(error)).count += 1;
    }

    /// Adds the entries of `other`.
    pub fn merge(&mut self, other: Self) {
        for added in other.groups {
            self.group(added.error_type()).count += added.count;
        }
    }

    /// The number of skipped entries.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.groups.iter().map(|group| group.count).sum()
    }

    /// The entries of each type, the unclassified ones last.
    #[must_use]
    pub fn into_groups(mut self) -> Vec<ArchiveSkippedEntries> {
        self.groups.sort_by_key(|group| {
            let error_type = group.error_type();
            (error_type == ArchiveErrorType::Other, error_type as i32)
        });
        self.groups
    }

    fn group(&mut self, error_type: ArchiveErrorType) -> &mut ArchiveSkippedEntries {
        let known = self
            .groups
            .iter()
            .position(|group| group.error_type() == error_type);
        let index = known.unwrap_or_else(|| {
            self.groups.push(ArchiveSkippedEntries {
                error_type: error_type as i32,
                ..Default::default()
            });
            self.groups.len() - 1
        });
        &mut self.groups[index]
    }
}

impl ArchiveHostFailure {
    /// The failure of a host that could not be archived at all.
    #[must_use]
    pub fn from_error(hostname: &str, error: &Report) -> Self {
        Self {
            hostname: hostname.to_string(),
            message: shorten(&format!("{error:#}"), MAX_MESSAGE_CHARS),
            skipped: Vec::new(),
        }
    }

    /// The failure of a host whose archive lacks some of its `entries_total` entries, or
    /// `None` if nothing was skipped.
    #[must_use]
    pub fn from_skipped(
        hostname: &str,
        skipped: SkippedEntries,
        entries_total: u64,
    ) -> Option<Self> {
        let count = skipped.total();
        let plural = if entries_total == 1 { "y" } else { "ies" };
        (count > 0).then(|| Self {
            hostname: hostname.to_string(),
            message: format!("{count} of {entries_total} entr{plural} skipped"),
            skipped: skipped.into_groups(),
        })
    }
}

/// The message, then the summary by type of error, over several lines.
impl fmt::Display for ArchiveHostFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)?;
        for group in &self.skipped {
            write!(f, "\n  {}: {}", group.error_type().label(), group.count)?;
        }
        Ok(())
    }
}

/// Makes `text` printable on one line, of at most `max` characters.
fn shorten(text: &str, max: usize) -> String {
    text.chars()
        .flat_map(|c| {
            // A path chosen by an agent could otherwise send escape sequences to a terminal.
            let (raw, escaped) = if c.is_control() {
                (None, Some(c.escape_default()))
            } else {
                (Some(c), None)
            };
            raw.into_iter().chain(escaped.into_iter().flatten())
        })
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eyre::eyre;
    use std::io::{Error, ErrorKind};

    fn from_destination(kind: ErrorKind) -> Report {
        Report::new(Error::from(kind)).wrap_err("while writing")
    }

    fn from_pool(kind: ErrorKind) -> Report {
        let cause = Error::from(kind);
        let error = PoolReadError::Chunk {
            hash: "ab".into(),
            cause,
        };
        Report::new(Error::new(kind, error)).wrap_err("while copying")
    }

    fn failure(skipped: SkippedEntries, total: u64) -> ArchiveHostFailure {
        ArchiveHostFailure::from_skipped("host", skipped, total).unwrap()
    }

    #[test]
    fn an_error_of_the_destination_is_classified_by_its_kind() {
        for (kind, expected) in [
            (
                ErrorKind::PermissionDenied,
                ArchiveErrorType::PermissionDenied,
            ),
            (ErrorKind::StorageFull, ArchiveErrorType::NoSpace),
            (ErrorKind::QuotaExceeded, ArchiveErrorType::NoSpace),
            (ErrorKind::ReadOnlyFilesystem, ArchiveErrorType::ReadOnly),
            (ErrorKind::AlreadyExists, ArchiveErrorType::Conflict),
            (ErrorKind::IsADirectory, ArchiveErrorType::Conflict),
            (ErrorKind::NotADirectory, ArchiveErrorType::Conflict),
            (ErrorKind::DirectoryNotEmpty, ArchiveErrorType::Conflict),
            (ErrorKind::NotFound, ArchiveErrorType::NotFound),
            (ErrorKind::TimedOut, ArchiveErrorType::Other),
        ] {
            let error = from_destination(kind);
            assert_eq!(ArchiveErrorType::of(&error), expected, "{kind:?}");
        }
    }

    #[test]
    fn an_error_of_the_pool_is_an_unreadable_content_whatever_its_kind() {
        for kind in [
            ErrorKind::NotFound,
            ErrorKind::PermissionDenied,
            ErrorKind::InvalidData,
        ] {
            let error = from_pool(kind);
            assert_eq!(
                ArchiveErrorType::of(&error),
                ArchiveErrorType::PoolUnreadable,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn the_summary_counts_by_type_across_merges() {
        let mut skipped = SkippedEntries::default();
        for _ in 0..3 {
            let mut lane = SkippedEntries::default();
            // The text looks like another type: it must not matter.
            lane.record(&eyre!("Permission denied by the moon"));
            lane.record(&from_destination(ErrorKind::NotFound));
            lane.record(&from_destination(ErrorKind::NotFound));
            skipped.merge(lane);
        }

        let failure = failure(skipped, 10);
        assert_eq!(failure.message, "9 of 10 entries skipped");
        let groups: Vec<_> = failure
            .skipped
            .iter()
            .map(|group| (group.error_type(), group.count))
            .collect();
        assert_eq!(
            groups,
            [
                (ArchiveErrorType::NotFound, 6),
                (ArchiveErrorType::Other, 3)
            ]
        );
    }

    #[test]
    fn a_message_is_printable_and_bounded() {
        let error = eyre!("\x1b[31m\n{}", "é".repeat(5_000));
        let message = ArchiveHostFailure::from_error("host", &error).message;
        assert!(message.starts_with("\\u{1b}[31m\\né"), "{message}");
        assert_eq!(message.chars().count(), MAX_MESSAGE_CHARS);
    }

    #[test]
    fn nothing_skipped_is_not_a_failure() {
        assert_eq!(
            ArchiveHostFailure::from_skipped("host", SkippedEntries::default(), 3),
            None
        );
    }

    #[test]
    fn a_global_error_keeps_its_whole_chain() {
        let error = from_destination(ErrorKind::PermissionDenied).wrap_err("Cannot use /mnt");
        let failure = ArchiveHostFailure::from_error("host", &error);
        assert_eq!(
            failure.to_string(),
            "Cannot use /mnt: while writing: permission denied"
        );
    }

    #[test]
    fn the_summary_can_be_printed() {
        let mut skipped = SkippedEntries::default();
        for _ in 0..7 {
            skipped.record(&from_pool(ErrorKind::NotFound));
        }
        skipped.record(&eyre!("refused"));
        assert_eq!(
            failure(skipped, 10).to_string(),
            "8 of 10 entries skipped\
             \n  Unreadable content in the pool: 7\
             \n  Other: 1"
        );
    }
}
