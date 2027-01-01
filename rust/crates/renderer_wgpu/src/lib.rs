//! `wgpu` DX12 3D renderer and Windows zero-copy DXGI interop surface.

mod camera;
mod error;
mod geometry;
mod renderer;

#[cfg(windows)]
mod dx12_shared;

pub use camera::OrbitCamera;
pub use error::RendererError;
pub use geometry::{build_ground_grid, build_test_scene_mesh, LineVertex, LitVertex, SolidMeshData};
pub use renderer::{FrameTelemetry, SceneRenderer};
