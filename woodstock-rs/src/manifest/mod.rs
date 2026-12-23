//! # Woodstock Manifest Module
//!
//! This module provides the core logic for managing backup manifests in the Woodstock backup system.
//! It includes reading, writing, indexing, and compacting manifest files, as well as utilities for
//! file metadata, chunk management, and index operations.
//!
//! ## Usage
//!
//! Typical usage involves creating a [`Manifest`] for a backup, reading or writing manifest entries,
//! and using the index for efficient file lookup and deduplication.
//!
//! ## Error Handling & Panics
//!
//! - All public methods return `Result` and propagate I/O or serialization errors using the `eyre` crate.
//! - Panics are not expected under normal operation; errors are returned as `Result`.
//!
//! ## Generics
//!
//! - The index and compaction logic are generic over manifest entry types.

/// Module used to read manifest file
mod core;
/// Module diffing two manifests into add/modify/remove journal entries
mod diff;
/// Module with extension of the `FileManifest` and `FileManifestJournalEntry`
mod file_manifest;
/// Module used to read a file from pool from information in the FileManifest
mod file_manifest_reader;
/// Module used to read the index of the manifest
mod index_manifest_model;
/// Module refusing the entries whose path is not safe to write to
pub mod path_guard;

pub use core::{Manifest, ManifestChunk};
pub(crate) use diff::{compare_index_with_manifest, ManifestChange};
pub use diff::{generate_compare_stream, generate_compare_stream_from_manifests};
pub use file_manifest::FileManifestLight;
pub use file_manifest_reader::PoolReadError;
pub use index_manifest_model::{IndexFileEntry, IndexManifest, PathManifest};
pub use path_guard::{ManifestGuard, RefusedPath};
