//! `wgpu` DX12 3D renderer, GPU BCn asset cache, hierarchical ETS2 vehicle assembly,
//! and Windows zero-copy DXGI interop surface.

pub mod assembly;
mod camera;
mod error;
mod geometry;
pub mod gpu_assets;
mod png_writer;
mod renderer;

#[cfg(windows)]
mod dx12_shared;

pub use assembly::{
    AccessoryDefMeta, AssemblyReport, CpuAssetCacheStats, PartMountReport, ProjectedHookupPin,
    ProjectedSlotPin, ScsAssetCache, VehicleAssembler,
};

pub use camera::{CameraMode, CameraPreset, OrbitCamera};
pub use error::RendererError;
pub use geometry::{
    LineVertex, LitVertex, ShadowVertex, SolidMeshData, build_contact_shadow_quad,
    build_ground_grid, build_locator_gizmos, build_test_scene_mesh,
};
pub use gpu_assets::{
    DEFAULT_GPU_MESH_BUDGET_BYTES, DEFAULT_GPU_TEXTURE_BUDGET_BYTES, DrawUniformData,
    GpuAssetManager, GpuCacheStats, GpuLruCache, GpuMesh, GpuTexture, MaterialUniformData,
    MeshVertex, RawTextureMip, ShaderKind, TruckpaintParams, build_material_uniform,
    build_material_uniform_ex, is_bc_format, is_clamp_address, scs_to_wgpu_format,
    upload_texture_mips,
};
pub use png_writer::{encode_rgba_png, write_rgba_png};
pub use renderer::{FrameTelemetry, PartVisibility, SceneDrawItem, SceneRenderer, SceneStats};
