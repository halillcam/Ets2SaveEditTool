//! `flutter_rust_bridge` v2 entry crate exposing native rendering and data APIs.

mod frb_generated;
pub mod api;
#[cfg(windows)]
mod gpu_texture;
