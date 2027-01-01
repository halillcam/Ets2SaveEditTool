//! Native PMD/PMG/MAT/TOBJ/DDS parser, GPU texture decoder, and LRU asset cache (Phase 3).

pub mod cache;
pub mod dds;
pub mod error;
pub mod mat;
pub mod pmd;
pub mod pmg;
pub mod tobj;

pub use error::ModelError;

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
