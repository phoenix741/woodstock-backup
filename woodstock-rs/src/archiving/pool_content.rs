//! Tells apart the errors that come from the pool, whatever their nature: they mean that the
//! content is lost, not that something is wrong with the destination.

use std::error::Error as StdError;
use std::fmt;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

use crate::pool::PoolChunkWrapper;
use crate::FileManifest;

/// The content of a file cannot be read from the pool.
#[derive(Debug)]
pub(super) struct PoolReadError(Error);

impl From<Error> for PoolReadError {
    fn from(error: Error) -> Self {
        Self(error)
    }
}

impl fmt::Display for PoolReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "content unreadable in the pool")
    }
}

impl StdError for PoolReadError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.0)
    }
}

/// Checks that every chunk of `entry` is there, before anything is written for it.
///
/// A backup records a chunk that it could not get with an empty hash. Reading the file would
/// then just stop there, without an error.
///
/// # Errors
/// Returns an error if a chunk is missing.
pub(super) async fn check_pool_content(entry: &FileManifest, pool_path: &Path) -> Result<()> {
    for (number, hash) in entry.chunks.iter().enumerate() {
        if hash.is_empty() {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("chunk {number} was already missing when the backup was made"),
            ));
        }
        let chunk = PoolChunkWrapper::new(pool_path, Some(hash));
        tokio::fs::metadata(chunk.chunk_path())
            .await
            .map_err(|err| Error::new(err.kind(), format!("chunk {}: {err}", hex::encode(hash))))?;
    }
    Ok(())
}
