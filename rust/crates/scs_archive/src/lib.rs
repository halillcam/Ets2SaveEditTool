//! HashFS v1/v2 archive reader and local ETS2 asset indexer (Phase 1).

use thiserror::Error;

/// Errors produced when inspecting or reading SCS HashFS archives.
#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
}

/// Identifies the archive container format supported by ETS2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashFsVersion {
    V1,
    V2,
}

/// Returns the supported HashFS format versions planned for indexing.
pub const fn supported_versions() -> [HashFsVersion; 2] {
    [HashFsVersion::V1, HashFsVersion::V2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_v1_and_v2_support() {
        assert_eq!(
            supported_versions(),
            [HashFsVersion::V1, HashFsVersion::V2]
        );
    }
}
