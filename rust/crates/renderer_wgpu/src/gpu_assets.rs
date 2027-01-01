//! GPU vertex/uniform types, compressed BCn texture upload, and VRAM-budgeted LRU caches.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use scs_model::dds::{GpuTextureData, GpuTextureFormat};
use scs_model::mat::{MaterialEffectKind, ScsMaterial, TextureAddressMode};
use wgpu::util::DeviceExt;

use crate::error::RendererError;

/// Default GPU texture VRAM cache budget (128 MiB).
pub const DEFAULT_GPU_TEXTURE_BUDGET_BYTES: usize = 128 * 1024 * 1024;
/// Default GPU mesh buffer cache budget (64 MiB).
pub const DEFAULT_GPU_MESH_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// Vertex layout consumed by `truckpaint.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv0: [f32; 2],
    pub uv1: [f32; 2],
    pub color: [f32; 4],
}

impl MeshVertex {
    pub fn buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 40,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Per-draw transform and optional accessory-level `paint_color` tint.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct DrawUniformData {
    pub model: [[f32; 4]; 4],
    /// `xyz` = accessory `paint_color`, `w` = `1.0` if active else `0.0`.
    pub accessory_tint: [f32; 4],
}

/// Shader dispatch kind matching `truckpaint.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderKind {
    DifSpec = 0,
    Truckpaint = 1,
    Glass = 2,
    Lamp = 3,
    Chrome = 4,
}

/// Paint-job parameters applied to `eut2.truckpaint` materials.
#[derive(Debug, Clone, PartialEq)]
pub struct TruckpaintParams {
    pub base_color: [f32; 3],
    pub flip_color: [f32; 3],
    pub flake_color: [f32; 3],
    pub mask_r_color: [f32; 3],
    pub mask_g_color: [f32; 3],
    pub mask_b_color: [f32; 3],
    pub is_flipflake: bool,
    pub is_airbrush: bool,
    pub use_alternate_uvset: bool,
    pub flip_strength: f32,
    pub flake_density: f32,
    pub flake_scale: f32,
    pub clearcoat_rolloff: f32,
    pub paint_job_mask_path: Option<String>,
}

impl Default for TruckpaintParams {
    fn default() -> Self {
        Self {
            base_color: [0.18, 0.42, 0.78],
            flip_color: [0.06, 0.16, 0.42],
            flake_color: [0.55, 0.75, 0.98],
            mask_r_color: [0.85, 0.12, 0.12],
            mask_g_color: [0.12, 0.78, 0.24],
            mask_b_color: [0.15, 0.35, 0.88],
            is_flipflake: false,
            is_airbrush: false,
            use_alternate_uvset: false,
            flip_strength: 1.0,
            flake_density: 0.45,
            flake_scale: 48.0,
            clearcoat_rolloff: 1.0,
            paint_job_mask_path: None,
        }
    }
}

/// Material uniform block matching `truckpaint.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct MaterialUniformData {
    pub diffuse_shininess: [f32; 4],
    pub specular_reflection: [f32; 4],
    pub env_factor_opacity: [f32; 4],
    pub tint_fresnel: [f32; 4],
    pub base_color: [f32; 4],
    pub flip_color: [f32; 4],
    pub flake_color: [f32; 4],
    pub mask_r_color: [f32; 4],
    pub mask_g_color: [f32; 4],
    pub mask_b_color: [f32; 4],
    /// `x` = roughness `[0.04..1.0]`, `y` = metallic `[0.0..1.0]`,
    /// `z` = ao_strength, `w` = clearcoat_strength.
    pub pbr_params: [f32; 4],
}

impl MaterialUniformData {
    /// Builds a uniform block from shader kind, material scalars, and optional truckpaint params.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        shader_kind: ShaderKind,
        diffuse: [f32; 3],
        specular: [f32; 3],
        shininess: f32,
        env_factor: [f32; 3],
        reflection: f32,
        tint: [f32; 3],
        opacity: f32,
        fresnel_power: f32,
        has_base_tex: bool,
        has_mask_tex: bool,
        paint: &TruckpaintParams,
    ) -> Self {
        let default_pbr = match shader_kind {
            ShaderKind::Truckpaint => [if paint.is_flipflake { 0.14 } else { 0.20 }, 0.35, 1.0, 1.0],
            ShaderKind::Glass => [0.04, 0.04, 1.0, 0.9],
            ShaderKind::Lamp => [0.10, 0.10, 1.0, 0.85],
            ShaderKind::Chrome => [0.10, 0.94, 1.0, 0.5],
            ShaderKind::DifSpec => [0.52, 0.08, 1.0, 0.0],
        };
        Self::build_with_pbr(
            shader_kind,
            diffuse,
            specular,
            shininess,
            env_factor,
            reflection,
            tint,
            opacity,
            fresnel_power,
            has_base_tex,
            has_mask_tex,
            paint,
            default_pbr,
        )
    }

    /// Builds a uniform block with explicit PBR surface parameters.
    #[allow(clippy::too_many_arguments)]
    pub fn build_with_pbr(
        shader_kind: ShaderKind,
        diffuse: [f32; 3],
        specular: [f32; 3],
        shininess: f32,
        env_factor: [f32; 3],
        reflection: f32,
        tint: [f32; 3],
        opacity: f32,
        fresnel_power: f32,
        has_base_tex: bool,
        has_mask_tex: bool,
        paint: &TruckpaintParams,
        pbr_params: [f32; 4],
    ) -> Self {
        let mut flags: u32 = 0;
        if has_base_tex {
            flags |= 1;
        }
        if has_mask_tex {
            flags |= 2;
        }
        if paint.is_airbrush {
            flags |= 4;
        }
        if paint.is_flipflake {
            flags |= 8;
        }
        if paint.use_alternate_uvset {
            flags |= 16;
        }

        Self {
            diffuse_shininess: [diffuse[0], diffuse[1], diffuse[2], shininess],
            specular_reflection: [specular[0], specular[1], specular[2], reflection],
            env_factor_opacity: [env_factor[0], env_factor[1], env_factor[2], opacity],
            tint_fresnel: [tint[0], tint[1], tint[2], fresnel_power],
            base_color: [
                paint.base_color[0],
                paint.base_color[1],
                paint.base_color[2],
                flags as f32,
            ],
            flip_color: [
                paint.flip_color[0],
                paint.flip_color[1],
                paint.flip_color[2],
                paint.flip_strength,
            ],
            flake_color: [
                paint.flake_color[0],
                paint.flake_color[1],
                paint.flake_color[2],
                paint.flake_density,
            ],
            mask_r_color: [
                paint.mask_r_color[0],
                paint.mask_r_color[1],
                paint.mask_r_color[2],
                paint.flake_scale,
            ],
            mask_g_color: [
                paint.mask_g_color[0],
                paint.mask_g_color[1],
                paint.mask_g_color[2],
                paint.clearcoat_rolloff,
            ],
            mask_b_color: [
                paint.mask_b_color[0],
                paint.mask_b_color[1],
                paint.mask_b_color[2],
                (shader_kind as u32) as f32,
            ],
            pbr_params,
        }
    }
}

/// GPU-resident mesh buffers for a single PMG piece.
pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
    pub size_bytes: usize,
}

/// GPU-resident texture and view (BCn compressed or RGBA8/BGRA8).
pub struct GpuTexture {
    pub _texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub size_bytes: usize,
}

/// One mip level ready for direct `queue.write_texture` upload.
pub struct RawTextureMip<'a> {
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub rows_per_image: Option<u32>,
    pub data: &'a [u8],
}

/// Cache telemetry for GPU texture and mesh LRU caches.
#[derive(Debug, Clone, Default)]
pub struct GpuCacheStats {
    pub texture_count: usize,
    pub texture_bytes: usize,
    pub texture_budget_bytes: usize,
    pub mesh_count: usize,
    pub mesh_bytes: usize,
    pub mesh_budget_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub bc_compression_supported: bool,
}

/// Memory-budgeted LRU cache that drops evicted GPU resources immediately.
pub struct GpuLruCache<V> {
    budget_bytes: usize,
    current_bytes: usize,
    entries: HashMap<String, (Arc<V>, usize)>,
    order: VecDeque<String>,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

impl<V> GpuLruCache<V> {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes: budget_bytes.max(1024),
            current_bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    pub fn get(&mut self, key: &str) -> Option<Arc<V>> {
        if let Some((val, _)) = self.entries.get(key) {
            let cloned = Arc::clone(val);
            self.touch(key);
            self.hits = self.hits.wrapping_add(1);
            Some(cloned)
        } else {
            self.misses = self.misses.wrapping_add(1);
            None
        }
    }

    pub fn insert(&mut self, key: String, value: V, size_bytes: usize) -> Arc<V> {
        let arc = Arc::new(value);
        if let Some((_, old_bytes)) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old_bytes);
            self.remove_from_order(&key);
        }

        self.entries.insert(key.clone(), (Arc::clone(&arc), size_bytes));
        self.order.push_back(key);
        self.current_bytes = self.current_bytes.saturating_add(size_bytes);
        self.evict_to_budget();
        arc
    }

    pub fn remove(&mut self, key: &str) -> bool {
        if let Some((_, bytes)) = self.entries.remove(key) {
            self.current_bytes = self.current_bytes.saturating_sub(bytes);
            self.remove_from_order(key);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.current_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    pub fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    pub fn evict_to_budget(&mut self) {
        while self.current_bytes > self.budget_bytes && self.order.len() > 1 {
            if let Some(oldest) = self.order.pop_front() {
                if let Some((_, bytes)) = self.entries.remove(&oldest) {
                    self.current_bytes = self.current_bytes.saturating_sub(bytes);
                    self.evictions = self.evictions.wrapping_add(1);
                }
            } else {
                break;
            }
        }
    }

    fn touch(&mut self, key: &str) {
        self.remove_from_order(key);
        self.order.push_back(key.to_owned());
    }

    fn remove_from_order(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }
}

/// Owns GPU texture/mesh LRU caches, fallback 1x1 white texture, and samplers.
pub struct GpuAssetManager {
    pub textures: GpuLruCache<GpuTexture>,
    pub meshes: GpuLruCache<GpuMesh>,
    pub default_white: Arc<GpuTexture>,
    pub repeat_sampler: wgpu::Sampler,
    pub clamp_sampler: wgpu::Sampler,
    pub bc_compression_supported: bool,
}

impl GpuAssetManager {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let bc_compression_supported = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);

        let white_pixels: [u8; 4] = [255, 255, 255, 255];
        let default_white = Arc::new(
            upload_texture_mips(
                device,
                queue,
                "default_white_1x1",
                1,
                1,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                &[RawTextureMip {
                    width: 1,
                    height: 1,
                    bytes_per_row: 4,
                    rows_per_image: Some(1),
                    data: &white_pixels,
                }],
            )
            .unwrap_or_else(|_| create_fallback_uninitialized_white(device)),
        );

        let repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scs_repeat_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scs_clamp_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        Self {
            textures: GpuLruCache::new(DEFAULT_GPU_TEXTURE_BUDGET_BYTES),
            meshes: GpuLruCache::new(DEFAULT_GPU_MESH_BUDGET_BYTES),
            default_white,
            repeat_sampler,
            clamp_sampler,
            bc_compression_supported,
        }
    }

    /// Uploads or retrieves a cached GPU mesh from vertex/index slices.
    pub fn get_or_upload_mesh(
        &mut self,
        device: &wgpu::Device,
        cache_key: &str,
        vertices: &[MeshVertex],
        indices: &[u32],
    ) -> Result<Arc<GpuMesh>, RendererError> {
        if let Some(cached) = self.meshes.get(cache_key) {
            return Ok(cached);
        }
        if vertices.is_empty() || indices.is_empty() {
            return Err(RendererError::GpuAsset(format!(
                "cannot upload empty mesh for '{cache_key}'"
            )));
        }

        let vertex_bytes = bytemuck::cast_slice(vertices);
        let index_bytes = bytemuck::cast_slice(indices);
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(cache_key),
            contents: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(cache_key),
            contents: index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });

        let size_bytes = vertex_bytes.len() + index_bytes.len();
        let mesh = GpuMesh {
            vertex_buffer,
            index_buffer,
            index_count: indices.len() as u32,
            size_bytes,
        };
        Ok(self.meshes.insert(cache_key.to_owned(), mesh, size_bytes))
    }

    /// Uploads a compressed BCn or uncompressed texture into the GPU LRU cache.
    pub fn upload_cached_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache_key: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        mips: &[RawTextureMip<'_>],
    ) -> Result<Arc<GpuTexture>, RendererError> {
        if let Some(cached) = self.textures.get(cache_key) {
            return Ok(cached);
        }
        if is_bc_format(format) && !self.bc_compression_supported {
            return Err(RendererError::GpuAsset(format!(
                "adapter does not support BCn texture format {format:?} for '{cache_key}'"
            )));
        }
        let tex = upload_texture_mips(device, queue, cache_key, width, height, format, mips)?;
        let size_bytes = tex.size_bytes;
        Ok(self.textures.insert(cache_key.to_owned(), tex, size_bytes))
    }

    /// Uploads a parsed [`scs_model::dds::GpuTextureData`] directly to GPU VRAM
    /// in its native BC1..BC7 or uncompressed format without CPU decompression.
    pub fn upload_scs_dds(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache_key: &str,
        dds: &GpuTextureData,
    ) -> Result<Arc<GpuTexture>, RendererError> {
        if let Some(cached) = self.textures.get(cache_key) {
            return Ok(cached);
        }
        let wgpu_fmt = scs_to_wgpu_format(dds.format);
        let mips: Vec<RawTextureMip<'_>> = (0..dds.mip_count)
            .filter_map(|level| dds.mip(0, level))
            .map(|mip| RawTextureMip {
                width: mip.width,
                height: mip.height,
                bytes_per_row: mip.bytes_per_row,
                rows_per_image: Some(mip.rows_per_image),
                data: &mip.data,
            })
            .collect();

        self.upload_cached_texture(
            device,
            queue,
            cache_key,
            dds.width,
            dds.height,
            wgpu_fmt,
            &mips,
        )
    }

    /// Clears all cached GPU textures and meshes to release VRAM immediately.
    pub fn clear_caches(&mut self) {
        self.textures.clear();
        self.meshes.clear();
    }

    /// Returns a snapshot of VRAM cache usage and hit/miss/eviction counters.
    pub fn stats(&self) -> GpuCacheStats {
        GpuCacheStats {
            texture_count: self.textures.len(),
            texture_bytes: self.textures.current_bytes(),
            texture_budget_bytes: self.textures.budget_bytes(),
            mesh_count: self.meshes.len(),
            mesh_bytes: self.meshes.current_bytes(),
            mesh_budget_bytes: self.meshes.budget_bytes(),
            hits: self.textures.hits.saturating_add(self.meshes.hits),
            misses: self.textures.misses.saturating_add(self.meshes.misses),
            evictions: self.textures.evictions.saturating_add(self.meshes.evictions),
            bc_compression_supported: self.bc_compression_supported,
        }
    }
}

/// Converts [`scs_model::dds::GpuTextureFormat`] to its native [`wgpu::TextureFormat`].
pub fn scs_to_wgpu_format(format: GpuTextureFormat) -> wgpu::TextureFormat {
    match format {
        GpuTextureFormat::Bc1RgbaUnorm => wgpu::TextureFormat::Bc1RgbaUnorm,
        GpuTextureFormat::Bc1RgbaUnormSrgb => wgpu::TextureFormat::Bc1RgbaUnormSrgb,
        GpuTextureFormat::Bc2RgbaUnorm => wgpu::TextureFormat::Bc2RgbaUnorm,
        GpuTextureFormat::Bc2RgbaUnormSrgb => wgpu::TextureFormat::Bc2RgbaUnormSrgb,
        GpuTextureFormat::Bc3RgbaUnorm => wgpu::TextureFormat::Bc3RgbaUnorm,
        GpuTextureFormat::Bc3RgbaUnormSrgb => wgpu::TextureFormat::Bc3RgbaUnormSrgb,
        GpuTextureFormat::Bc4RUnorm => wgpu::TextureFormat::Bc4RUnorm,
        GpuTextureFormat::Bc5RgUnorm => wgpu::TextureFormat::Bc5RgUnorm,
        GpuTextureFormat::Bc7RgbaUnorm => wgpu::TextureFormat::Bc7RgbaUnorm,
        GpuTextureFormat::Bc7RgbaUnormSrgb => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        GpuTextureFormat::Rgba8Unorm => wgpu::TextureFormat::Rgba8Unorm,
        GpuTextureFormat::Rgba8UnormSrgb => wgpu::TextureFormat::Rgba8UnormSrgb,
        GpuTextureFormat::Bgra8Unorm => wgpu::TextureFormat::Bgra8Unorm,
        GpuTextureFormat::Bgra8UnormSrgb => wgpu::TextureFormat::Bgra8UnormSrgb,
    }
}

/// Maps an [`ScsMaterial`] to its WGSL [`ShaderKind`] and [`MaterialUniformData`].
pub fn build_material_uniform(
    mat: &ScsMaterial,
    has_base_tex: bool,
    has_mask_tex: bool,
    paint: &TruckpaintParams,
) -> (ShaderKind, MaterialUniformData) {
    build_material_uniform_ex(mat, has_base_tex, has_mask_tex, paint, "", "", "")
}

/// Maps an [`ScsMaterial`] plus accessory/slot/material context into its [`ShaderKind`] and PBR
/// scalars, cleanly separating matte rubber tires from glossy chrome/metal rims and clearcoat paint.
pub fn build_material_uniform_ex(
    mat: &ScsMaterial,
    has_base_tex: bool,
    has_mask_tex: bool,
    paint: &TruckpaintParams,
    slot_category: &str,
    mat_path: &str,
    acc_data_path: &str,
) -> (ShaderKind, MaterialUniformData) {
    let slot_lower = slot_category.to_ascii_lowercase();
    let path_lower = mat_path.to_ascii_lowercase();
    let acc_lower = acc_data_path.to_ascii_lowercase();
    let tex_hint = mat
        .base_texture()
        .map(|s| s.source.to_ascii_lowercase())
        .unwrap_or_default();

    let is_rubber_tire = slot_lower.contains("tire")
        || slot_lower == "t_wheel"
        || acc_lower.contains("/f_tire/")
        || acc_lower.contains("/r_tire/")
        || acc_lower.contains("/t_wheel/")
        || acc_lower.contains("tire")
        || path_lower.contains("tire")
        || path_lower.contains("rubber")
        || tex_hint.contains("tire")
        || tex_hint.contains("rubber")
        || tex_hint.contains("sidewall")
        || tex_hint.contains("tyre");

    let is_metal_hint = !is_rubber_tire
        && (path_lower.contains("chrome")
            || tex_hint.contains("chrome")
            || path_lower.contains("steel")
            || path_lower.contains("alum")
            || acc_lower.contains("/f_disc/")
            || acc_lower.contains("/r_disc/")
            || acc_lower.contains("/f_rim/")
            || acc_lower.contains("/r_rim/")
            || acc_lower.contains("/f_nuts/")
            || acc_lower.contains("/r_nuts/")
            || acc_lower.contains("chrome")
            || slot_lower.contains("disc")
            || slot_lower.contains("rim")
            || slot_lower.contains("nuts"));

    let env_avg = (mat.env_factor[0] + mat.env_factor[1] + mat.env_factor[2]) / 3.0;
    let is_high_chrome = !is_rubber_tire
        && (path_lower.contains("chrome")
            || tex_hint.contains("chrome")
            || (mat.reflection > 0.78 && mat.shininess >= 72.0 && env_avg > 1.25));

    let kind = match mat.effect_kind() {
        MaterialEffectKind::TruckPaint => ShaderKind::Truckpaint,
        MaterialEffectKind::Glass => ShaderKind::Glass,
        MaterialEffectKind::Lamp => ShaderKind::Lamp,
        MaterialEffectKind::DifSpec | MaterialEffectKind::Other => {
            if is_high_chrome {
                ShaderKind::Chrome
            } else {
                ShaderKind::DifSpec
            }
        }
        MaterialEffectKind::ShadowOnly => ShaderKind::DifSpec,
    };

    let mut effective_paint = paint.clone();
    if mat.is_airbrush() {
        effective_paint.is_airbrush = true;
    }
    if mat.is_flipflake() {
        effective_paint.is_flipflake = true;
    }
    if mat.uses_alt_uv() {
        effective_paint.use_alternate_uvset = true;
    }

    let clamp_env = |v: [f32; 3], max_v: f32| -> [f32; 3] {
        [
            v[0].clamp(0.0, max_v),
            v[1].clamp(0.0, max_v),
            v[2].clamp(0.0, max_v),
        ]
    };

    let opacity = if kind == ShaderKind::Glass {
        (1.0 - mat.tint_opacity).clamp(0.14, 0.56)
    } else {
        1.0
    };
    let fresnel_power = mat.fresnel[1].clamp(1.2, 6.0);
    let (effective_spec, effective_shininess, effective_env, reflection, pbr_params) = match kind {
        ShaderKind::Truckpaint => (
            [
                mat.specular[0].clamp(0.18, 0.75),
                mat.specular[1].clamp(0.18, 0.75),
                mat.specular[2].clamp(0.18, 0.75),
            ],
            mat.shininess.clamp(48.0, 128.0),
            clamp_env(mat.env_factor, 1.0),
            mat.reflection.clamp(0.25, 0.85),
            [if effective_paint.is_flipflake { 0.14 } else { 0.22 }, 0.30, 1.0, 0.85],
        ),
        ShaderKind::Glass => (
            [0.9, 0.9, 0.95],
            mat.shininess.clamp(96.0, 160.0),
            [0.85, 0.90, 0.95],
            0.75,
            [0.05, 0.04, 1.0, 0.85],
        ),
        ShaderKind::Lamp => (
            [0.95, 0.95, 1.0],
            mat.shininess.clamp(80.0, 140.0),
            [0.65, 0.65, 0.72],
            0.55,
            [0.08, 0.10, 1.0, 0.80],
        ),
        ShaderKind::Chrome => (
            [
                mat.specular[0].clamp(0.65, 1.0),
                mat.specular[1].clamp(0.65, 1.0),
                mat.specular[2].clamp(0.65, 1.0),
            ],
            mat.shininess.clamp(96.0, 160.0),
            clamp_env(mat.env_factor, 1.0),
            0.95,
            [0.10, 0.94, 1.0, 0.45],
        ),
        ShaderKind::DifSpec => {
            if is_rubber_tire {
                (
                    [0.24, 0.25, 0.27],
                    16.0,
                    [0.22, 0.23, 0.26],
                    0.18,
                    [0.72, 0.0, 1.0, 0.0],
                )
            } else if is_metal_hint {
                (
                    [
                        mat.specular[0].clamp(0.65, 1.0),
                        mat.specular[1].clamp(0.65, 1.0),
                        mat.specular[2].clamp(0.65, 1.0),
                    ],
                    mat.shininess.clamp(68.0, 148.0),
                    [
                        mat.env_factor[0].clamp(0.65, 1.0),
                        mat.env_factor[1].clamp(0.65, 1.0),
                        mat.env_factor[2].clamp(0.65, 1.0),
                    ],
                    mat.reflection.clamp(0.68, 0.96),
                    [0.22, 0.65, 1.0, 0.25],
                )
            } else {
                let rough = (1.0 - (mat.shininess.clamp(4.0, 128.0) / 140.0)).clamp(0.34, 0.78);
                (
                    clamp_env(mat.specular, 0.72),
                    mat.shininess.clamp(8.0, 96.0),
                    clamp_env(mat.env_factor, 0.50),
                    mat.reflection.clamp(0.08, 0.48),
                    [rough, 0.04, 1.0, 0.0],
                )
            }
        }
    };

    let mut uniform = MaterialUniformData::build_with_pbr(
        kind,
        mat.diffuse,
        effective_spec,
        effective_shininess,
        effective_env,
        reflection,
        mat.tint,
        opacity,
        fresnel_power,
        has_base_tex,
        has_mask_tex,
        &effective_paint,
        pbr_params,
    );
    // Bit 5 (32) marks alpha-blended decals (e.g. `.decal.over`) so opaque `dif.spec` outputs alpha=1.0.
    if kind == ShaderKind::DifSpec && mat.is_alpha_blended() {
        let flags = uniform.base_color[3] as u32 | 32;
        uniform.base_color[3] = flags as f32;
    }
    (kind, uniform)
}

/// Returns `true` if the SCS address mode should use edge clamping.
pub fn is_clamp_address(mode: TextureAddressMode) -> bool {
    matches!(
        mode,
        TextureAddressMode::Clamp
            | TextureAddressMode::ClampToEdge
            | TextureAddressMode::ClampToBorder
    )
}

/// Returns `true` if `format` is a block-compressed BC1..BC7 format.
pub fn is_bc_format(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Bc1RgbaUnorm
            | wgpu::TextureFormat::Bc1RgbaUnormSrgb
            | wgpu::TextureFormat::Bc2RgbaUnorm
            | wgpu::TextureFormat::Bc2RgbaUnormSrgb
            | wgpu::TextureFormat::Bc3RgbaUnorm
            | wgpu::TextureFormat::Bc3RgbaUnormSrgb
            | wgpu::TextureFormat::Bc4RUnorm
            | wgpu::TextureFormat::Bc4RSnorm
            | wgpu::TextureFormat::Bc5RgUnorm
            | wgpu::TextureFormat::Bc5RgSnorm
            | wgpu::TextureFormat::Bc6hRgbUfloat
            | wgpu::TextureFormat::Bc6hRgbFloat
            | wgpu::TextureFormat::Bc7RgbaUnorm
            | wgpu::TextureFormat::Bc7RgbaUnormSrgb
    )
}

/// Uploads one or more mip levels directly to a `wgpu::Texture` without CPU decompression.
pub fn upload_texture_mips(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    mips: &[RawTextureMip<'_>],
) -> Result<GpuTexture, RendererError> {
    if width == 0 || height == 0 || mips.is_empty() {
        return Err(RendererError::GpuAsset(format!(
            "invalid texture dimensions {width}x{height} or empty mip chain for '{label}'"
        )));
    }

    let (block_w, block_h) = format.block_dimensions();
    // For BCn formats, wgpu requires mip0 dimensions to be multiples of the block size (4x4).
    let aligned_w = width.max(block_w).div_ceil(block_w) * block_w;
    let aligned_h = height.max(block_h).div_ceil(block_h) * block_h;

    // Limit mip levels to those whose dimensions fit valid physical block extents.
    let valid_mip_count = mips
        .iter()
        .take_while(|m| m.width > 0 && m.height > 0 && !m.data.is_empty())
        .count()
        .max(1) as u32;

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: aligned_w,
            height: aligned_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: valid_mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    let mut total_bytes = 0usize;
    for (mip_idx, mip) in mips.iter().take(valid_mip_count as usize).enumerate() {
        let mip_w = mip.width.max(block_w).div_ceil(block_w) * block_w;
        let mip_h = mip.height.max(block_h).div_ceil(block_h) * block_h;
        let blocks_x = mip_w / block_w;
        let blocks_y = mip_h / block_h;
        let block_bytes = format.block_copy_size(None).unwrap_or(4);
        let expected_row_bytes = blocks_x * block_bytes;
        let expected_total = (expected_row_bytes as usize) * (blocks_y as usize);

        if mip.data.len() < expected_total {
            // Stop uploading deeper mips if a truncated tail mip is encountered.
            if mip_idx == 0 {
                return Err(RendererError::GpuAsset(format!(
                    "mip0 data too small for '{label}': got {} bytes, need {expected_total}",
                    mip.data.len()
                )));
            }
            break;
        }

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip_idx as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &mip.data[..expected_total],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mip.bytes_per_row.max(expected_row_bytes)),
                rows_per_image: mip.rows_per_image.or(Some(blocks_y)),
            },
            wgpu::Extent3d {
                width: mip_w,
                height: mip_h,
                depth_or_array_layers: 1,
            },
        );
        total_bytes = total_bytes.saturating_add(expected_total);
    }

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Ok(GpuTexture {
        _texture: texture,
        view,
        width: aligned_w,
        height: aligned_h,
        format,
        size_bytes: total_bytes,
    })
}

fn create_fallback_uninitialized_white(device: &wgpu::Device) -> GpuTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fallback_white"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuTexture {
        _texture: texture,
        view,
        width: 1,
        height: 1,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        size_bytes: 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_lru_cache_evicts_oldest_when_over_budget() {
        let mut cache: GpuLruCache<u32> = GpuLruCache::new(1024);
        cache.insert("a".to_owned(), 1, 512);
        cache.insert("b".to_owned(), 2, 512);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.current_bytes(), 1024);

        // Touch "a" so "b" becomes LRU.
        assert_eq!(*cache.get("a").unwrap(), 1);
        cache.insert("c".to_owned(), 3, 512);

        assert_eq!(cache.len(), 2);
        assert!(cache.get("b").is_none());
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert_eq!(cache.evictions, 1);
    }

    #[test]
    fn material_uniform_encodes_truckpaint_flags() {
        let paint = TruckpaintParams {
            is_flipflake: true,
            is_airbrush: true,
            use_alternate_uvset: true,
            ..Default::default()
        };
        let u = MaterialUniformData::build(
            ShaderKind::Truckpaint,
            [1.0, 1.0, 1.0],
            [0.5, 0.5, 0.5],
            64.0,
            [1.0, 1.0, 1.0],
            0.5,
            [1.0, 1.0, 1.0],
            1.0,
            3.0,
            true,
            true,
            &paint,
        );
        let flags = u.base_color[3] as u32;
        assert_eq!(flags, 1 | 2 | 4 | 8 | 16);
        assert_eq!(u.mask_b_color[3] as u32, ShaderKind::Truckpaint as u32);
    }

    #[test]
    fn separates_matte_rubber_tire_from_glossy_chrome_rim() {
        let mut tire_mat = ScsMaterial::default();
        tire_mat.effect = "eut2.dif.spec".to_owned();
        tire_mat.shininess = 20.0;
        let (tire_kind, tire_u) = build_material_uniform_ex(
            &tire_mat,
            true,
            false,
            &TruckpaintParams::default(),
            "wheel",
            "/automat/tire_rubber.mat",
            "/def/vehicle/f_tire/michelin.sii",
        );

        let mut rim_mat = ScsMaterial::default();
        rim_mat.effect = "eut2.dif.spec".to_owned();
        rim_mat.shininess = 90.0;
        rim_mat.env_factor = [1.4, 1.4, 1.4];
        rim_mat.reflection = 0.9;
        let (rim_kind, rim_u) = build_material_uniform_ex(
            &rim_mat,
            true,
            false,
            &TruckpaintParams::default(),
            "wheel",
            "/automat/chrome_rim.mat",
            "/def/vehicle/f_disc/chrome_disc.sii",
        );

        assert_eq!(tire_kind, ShaderKind::DifSpec);
        assert!(tire_u.pbr_params[0] >= 0.70, "tire must be matte rough");
        assert!(tire_u.pbr_params[1] <= 0.1, "tire must be non-metallic");
        assert_eq!(rim_kind, ShaderKind::Chrome);
        assert!(rim_u.pbr_params[0] <= 0.18, "chrome rim must be glossy");
        assert!(rim_u.pbr_params[1] >= 0.85, "chrome rim must be metallic");
    }
}
