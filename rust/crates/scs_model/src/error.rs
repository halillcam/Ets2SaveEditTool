//! Shared error types for SCS 3D model, material, texture, and cache operations.

use thiserror::Error;

/// Errors produced when parsing SCS 3D model, material, or texture assets.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("invalid or truncated {format} data: {reason}")]
    InvalidFormat {
        format: &'static str,
        reason: String,
    },

    #[error("unsupported {format} version {version}")]
    UnsupportedVersion { format: &'static str, version: u32 },

    #[error("unsupported texture format: {0}")]
    UnsupportedTextureFormat(String),

    #[error("asset not found in VFS: {0}")]
    AssetNotFound(String),

    #[error("archive error: {0}")]
    Archive(#[from] scs_archive::ArchiveError),

    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
}
