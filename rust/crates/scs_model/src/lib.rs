//! Native PMD/PMG/MAT/TOBJ/DDS parser and locator assembly engine (Phase 3).

use thiserror::Error;

/// Errors produced when parsing SCS 3D model, material, or texture assets.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
}

/// Asset extensions handled by the native model loader.
pub const SUPPORTED_EXTENSIONS: [&str; 5] = ["pmd", "pmg", "mat", "tobj", "dds"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_core_scs_asset_extensions() {
        assert!(SUPPORTED_EXTENSIONS.contains(&"pmd"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"pmg"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"dds"));
    }
}
