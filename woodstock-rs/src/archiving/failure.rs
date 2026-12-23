//! Why a host is reported as failed: a bounded summary, kept in the progress of the run and
//! in its event. The log of the job has the complete list.
//!
//! The [`ArchiveErrorType`] of an entry is for display only. Nothing may depend on it:
//! neither the state of the host, nor what is retried, nor what is logged.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use eyre::Report;

use crate::manifest::PoolReadError;
use crate::{ArchiveErrorType, ArchiveHostFailure, ArchiveSkippedEntries, ArchiveSkippedExample};

/// Paths kept for each type of error.
const MAX_EXAMPLES: usize = 5;

/// Characters kept of a path, or of the message of an entry. Agents choose the paths, and the
/// summary is published again at each progress tick.
const MAX_EXAMPLE_CHARS: usize = 256;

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
/// grouped by type of error. Its size does not depend on their number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkippedEntries {
    groups: Vec<ArchiveSkippedEntries>,
}

impl SkippedEntries {
    /// Counts the entry at `path`, skipped because of `error`.
    pub fn record(&mut self, path: &Path, error: &Report) {
        let error_type = ArchiveErrorType::of(error);
        let group = self.group(error_type);
        group.count += 1;
        if group.examples.len() < MAX_EXAMPLES {
            group.examples.push(ArchiveSkippedExample {
                path: shorten(&path.to_string_lossy(), MAX_EXAMPLE_CHARS),
                message: match error_type {
                    ArchiveErrorType::Other => shorten(&format!("{error:#}"), MAX_EXAMPLE_CHARS),
                    _ => String::new(),
                },
            });
        }
    }

    /// Adds the entries of `other`.
    pub fn merge(&mut self, other: Self) {
        for added in other.groups {
            let group = self.group(added.error_type());
            group.count += added.count;
            let room = MAX_EXAMPLES - group.examples.len();
            group.examples.extend(added.examples.into_iter().take(room));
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
            for ArchiveSkippedExample { path, message } in &group.examples {
                write!(f, "\n    {path}")?;
                if !message.is_empty() {
                    write!(f, " ({message})")?;
                }
            }
            let shown = group.examples.len() as u64;
            if group.count > shown {
                write!(f, "\n    ... and {} more", group.count - shown)?;
            }
        }
        Ok(())
    }
}

/// The path to show for an entry of a share, even if it is not one that can be written.
pub(super) fn shown_path(share_root: &Path, path: &Path) -> PathBuf {
    if share_root.as_os_str().is_empty() {
        return path.to_path_buf();
    }
    // Not `join`, which an absolute path would replace.
    let mut shown = share_root.as_os_str().to_owned();
    shown.push("/");
    shown.push(path);
    shown.into()
}

/// Makes `text` printable on one line, and cuts its middle if it is longer than `max`
/// characters: both ends of a path are useful.
fn shorten(text: &str, max: usize) -> String {
    let escaped = |c: char| {
        // An agent could otherwise send escape sequences to a terminal.
        let (raw, escaped) = if c.is_control() {
            (None, Some(c.escape_default()))
        } else {
            (Some(c), None)
        };
        raw.into_iter().chain(escaped.into_iter().flatten())
    };

    // A few more characters than `max` are enough to know that it is too long.
    let start: Vec<char> = text.chars().flat_map(escaped).take(max + 1).collect();
    if start.len() <= max {
        return start.into_iter().collect();
    }
    let kept_end = max / 2;
    let kept_start = max - kept_end - 1;
    let tail: Vec<char> = text.chars().rev().take(kept_end).collect();
    let mut end: Vec<char> = tail.into_iter().rev().flat_map(escaped).collect();
    let end = end.split_off(end.len() - kept_end);
    start[..kept_start]
        .iter()
        .chain(&['…'])
        .chain(&end)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eyre::{eyre, WrapErr};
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
    fn an_unknown_error_keeps_its_message() {
        let mut skipped = SkippedEntries::default();
        // The text looks like another type: it must not matter.
        let error: Report = Err::<(), _>(eyre!("Permission denied by the moon"))
            .wrap_err("cannot link")
            .unwrap_err();
        skipped.record(Path::new("a"), &error);
        skipped.record(Path::new("b"), &from_destination(ErrorKind::NotFound));

        let groups = failure(skipped, 2).skipped;
        assert_eq!(groups[0].error_type(), ArchiveErrorType::NotFound);
        assert_eq!(groups[0].examples[0].message, "");
        assert_eq!(groups[1].error_type(), ArchiveErrorType::Other);
        assert_eq!(
            groups[1].examples[0].message,
            "cannot link: Permission denied by the moon"
        );
    }

    #[test]
    fn the_summary_counts_everything_but_keeps_a_few_short_paths() {
        let mut skipped = SkippedEntries::default();
        for part in 0..4 {
            let mut lane = SkippedEntries::default();
            for i in 0..50_000 {
                let path = format!("{part}/{i}/{}/end", "é".repeat(5_000 * usize::from(i < 9)));
                lane.record(Path::new(&path), &from_destination(ErrorKind::NotFound));
                let error = eyre!("{}", "x".repeat(5_000 * usize::from(i < 9)));
                lane.record(Path::new(&path), &error);
            }
            skipped.merge(lane);
        }
        assert_eq!(skipped.total(), 400_000);

        let failure = failure(skipped, 400_001);
        assert_eq!(failure.message, "400000 of 400001 entries skipped");
        assert_eq!(failure.skipped.len(), 2);
        for group in &failure.skipped {
            assert_eq!(group.count, 200_000);
            assert_eq!(group.examples.len(), 5);
            assert!(group.examples[0].path.starts_with("0/0/é"));
            assert!(group.examples[0].path.ends_with("é/end"));
        }
        assert!(serde_json::to_string(&failure).unwrap().len() < 10_000);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_plain_text_is_made_printable() {
        use std::os::unix::ffi::OsStrExt;

        let mut skipped = SkippedEntries::default();
        let path = std::ffi::OsStr::from_bytes(b"\xff\x1b[31m\nred");
        skipped.record(Path::new(path), &eyre!("line\nbreak"));

        let example = &failure(skipped, 1).skipped[0].examples[0];
        assert_eq!(example.path, "\u{fffd}\\u{1b}[31m\\nred");
        assert_eq!(example.message, "line\\nbreak");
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
        for i in 0..7 {
            let path = format!("share/{i}");
            skipped.record(Path::new(&path), &from_pool(ErrorKind::NotFound));
        }
        skipped.record(Path::new("share/x"), &eyre!("refused"));
        assert_eq!(
            failure(skipped, 10).to_string(),
            "8 of 10 entries skipped\
             \n  Unreadable content in the pool: 7\
             \n    share/0\n    share/1\n    share/2\n    share/3\n    share/4\
             \n    ... and 2 more\
             \n  Other: 1\
             \n    share/x (refused)"
        );
    }
}
