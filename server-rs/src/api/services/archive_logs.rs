//! Reads the logs that [`JobLogLayer`](crate::jobs::layers::job_log::JobLogLayer) keeps for
//! each archive job. They can weigh hundreds of megabytes: a file is never loaded whole.

use std::io::{ErrorKind, Result, SeekFrom};
use std::path::PathBuf;

use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt};
use ulid::Ulid;

use crate::jobs::layers::job_log::job_log_path;

/// How much of the end of a log is displayed.
const TAIL_BYTES: u64 = 1024 * 1024;

/// Which of the two logs of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveLogKind {
    Full,
    /// Warnings and errors only.
    Errors,
}

/// The identifier of a job, in the only form that `new_job_id` gives it: it is safe in a file
/// name and in an HTTP header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveJobId(Ulid);

impl ArchiveJobId {
    /// `None` if `id` is not the identifier of a job.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        let ulid = Ulid::from_string(id).ok()?;
        // The parser also accepts other spellings, such as lower case.
        (ulid.to_string() == id).then_some(Self(ulid))
    }
}

/// The end of a log.
#[derive(Debug, PartialEq, Eq)]
pub struct LogTail {
    pub content: Vec<u8>,
    /// Size of the whole log.
    pub size: u64,
    /// Whether the beginning is missing.
    pub truncated: bool,
}

/// An open log, and its size.
pub struct ArchiveLog {
    file: File,
    size: u64,
}

impl ArchiveLog {
    /// The name of the file in `jobs_path`. Its prefix belongs to the archive jobs: the logs of
    /// the other kinds of jobs cannot be reached.
    #[must_use]
    pub fn file_name(job_id: ArchiveJobId, kind: ArchiveLogKind) -> PathBuf {
        job_log_path(
            "archive",
            &job_id.0.to_string(),
            kind == ArchiveLogKind::Errors,
        )
    }

    /// Opens a log, or returns `None` if there is none.
    ///
    /// # Errors
    /// Returns an error if the file exists but cannot be read.
    pub async fn open(
        jobs_path: &std::path::Path,
        job_id: ArchiveJobId,
        kind: ArchiveLogKind,
    ) -> Result<Option<Self>> {
        let path = jobs_path.join(Self::file_name(job_id, kind));
        // A link could lead anywhere, and is not something that a job creates.
        match tokio::fs::symlink_metadata(&path).await {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Ok(None),
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        }
        let mut options = tokio::fs::OpenOptions::new();
        options.read(true);
        // In case it was replaced since the check above.
        #[cfg(unix)]
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let file = match options.open(&path).await {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };
        let size = file.metadata().await?.len();
        Ok(Some(Self { file, size }))
    }

    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Reads the last megabyte, from the beginning of a line.
    ///
    /// # Errors
    /// Returns an error if the file cannot be read.
    pub async fn tail(mut self) -> Result<LogTail> {
        let truncated = self.size > TAIL_BYTES;
        if truncated {
            self.file
                .seek(SeekFrom::Start(self.size - TAIL_BYTES))
                .await?;
        }
        let mut content = Vec::new();
        // The job may still be writing: what comes after `size` is left out.
        self.file
            .take(self.size.min(TAIL_BYTES))
            .read_to_end(&mut content)
            .await?;
        if truncated {
            content.drain(..first_boundary(&content));
        }
        // A character that the job has not finished writing.
        if let Err(err) = std::str::from_utf8(&content) {
            if err.error_len().is_none() {
                content.truncate(err.valid_up_to());
            }
        }
        Ok(LogTail {
            content,
            size: self.size,
            truncated,
        })
    }

    /// The whole log as it was when opened, to be streamed.
    pub fn into_reader(self) -> impl AsyncRead {
        self.file.take(self.size)
    }
}

/// Where the first whole line of `content` starts, or the first whole character if it only
/// has one line.
fn first_boundary(content: &[u8]) -> usize {
    match content.iter().position(|byte| *byte == b'\n') {
        Some(end) if end + 1 < content.len() => end + 1,
        _ => content
            .iter()
            .position(|byte| byte & 0b1100_0000 != 0b1000_0000)
            .unwrap_or(0),
    }
}
