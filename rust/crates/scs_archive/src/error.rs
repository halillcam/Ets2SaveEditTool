//! Error types for SCS archive reading, ETS2 discovery, indexing, and SQLite cache.

use std::path::PathBuf;

use thiserror::Error;

/// Errors produced by `scs_archive`.
#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("I/O error: {0}")]
    RawIo(#[from] std::io::Error),

    #[error("invalid archive format ({path}): {reason}")]
    InvalidArchive { path: PathBuf, reason: String },

    #[error("unsupported HashFS version {version} in {path}")]
    UnsupportedHashFsVersion { path: PathBuf, version: u16 },

    #[error("unsupported compression type {compression} in {path}")]
    UnsupportedCompression { path: PathBuf, compression: u8 },

    #[error("zlib decompression failed in {path}: {reason}")]
    Decompress { path: PathBuf, reason: String },

    #[error("zip archive error in {path}: {reason}")]
    Zip { path: PathBuf, reason: String },

    #[error("file not found in VFS: {0}")]
    NotFound(String),

    #[error("ETS2 installation not found: {0}")]
    InstallNotFound(String),

    #[error("SII decode error for {path}: {reason}")]
    SiiDecode { path: String, reason: String },

    #[error("SQLite cache error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("preset validation error: {0}")]
    InvalidPreset(String),
}
