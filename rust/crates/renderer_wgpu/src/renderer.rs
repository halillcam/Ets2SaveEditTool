//! Core `wgpu` DX12 scene renderer, truckpaint/glass pipelines, locator overlay,
//! offscreen verification readback, and frame telemetry tracker.

use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::camera::{CameraMode, CameraPreset, OrbitCamera};
use crate::error::RendererError;
use crate::geometry::{
    LineVertex, LitVertex, ShadowVertex, build_contact_shadow_quad, build_ground_grid,
    build_locator_gizmos, build_test_scene_mesh,
};
use crate::gpu_assets::{
    DrawUniformData, GpuAssetManager, GpuCacheStats, GpuMesh, GpuTexture, MaterialUniformData,
    MeshVertex, RawTextureMip, ShaderKind, TruckpaintParams,
};
use crate::png_writer::write_rgba_png;

#[cfg(windows)]
use crate::dx12_shared::DxgiSharedSurface;

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.22,
    g: 0.245,
    b: 0.28,
    a: 1.0,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct UniformData {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
}

/// Visibility filter for exterior vs interior cabin camera modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartVisibility {
    ExteriorOnly,
    InteriorOnly,
    Both,
}

impl PartVisibility {
    fn visible_in(self, mode: CameraMode) -> bool {
        match (self, mode) {
            (PartVisibility::Both, _) => true,
            (PartVisibility::ExteriorOnly, CameraMode::Exterior) => true,
            (PartVisibility::InteriorOnly, CameraMode::Interior) => true,
            _ => false,
        }
    }
}

/// One GPU-ready draw call belonging to an assembled vehicle part or hookup.
pub struct SceneDrawItem {
    pub part_id: String,
    pub slot_category: String,
    pub visibility: PartVisibility,
    pub shader_kind: ShaderKind,
    pub mesh: Arc<GpuMesh>,
    pub draw_uniform_buffer: wgpu::Buffer,
    pub draw_bind_group: wgpu::BindGroup,
    pub material_uniform_buffer: wgpu::Buffer,
    pub material_bind_group: wgpu::BindGroup,
    pub material_params: MaterialUniformData,
    pub base_texture: Arc<GpuTexture>,
    pub paint_mask_texture: Arc<GpuTexture>,
}

/// Snapshot of renderer timing and hardware identity.
#[derive(Debug, Clone)]
pub struct FrameTelemetry {
    pub fps: f64,
    pub frame_time_ms: f64,
    pub frame_count: u64,
    pub width: u32,
    pub height: u32,
    pub backend_name: String,
    pub adapter_name: String,
}

/// Snapshot of loaded 3D scene geometry, locator overlay, and GPU cache metrics.
#[derive(Debug, Clone)]
pub struct SceneStats {
    pub has_loaded_vehicle: bool,
    pub part_count: usize,
    pub draw_call_count: usize,
    pub triangle_count: usize,
    pub locator_count: usize,
    pub show_locators: bool,
    pub camera_mode: CameraMode,
    pub gpu_cache: GpuCacheStats,
}

/// Manages the `wgpu` pipelines, GPU asset LRU caches, assembled scene draw list,
/// locator overlay, depth target, and camera.
pub struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    backend_name: String,
    adapter_name: String,
    camera: OrbitCamera,
    backdrop_pipeline: wgpu::RenderPipeline,
    solid_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    mesh_opaque_pipeline: wgpu::RenderPipeline,
    mesh_glass_pipeline: wgpu::RenderPipeline,
    draw_bind_group_layout: wgpu::BindGroupLayout,
    material_bind_group_layout: wgpu::BindGroupLayout,
    solid_vertex_buffer: wgpu::Buffer,
    solid_index_buffer: wgpu::Buffer,
    solid_index_count: u32,
    grid_vertex_buffer: wgpu::Buffer,
    grid_vertex_count: u32,
    shadow_vertex_buffer: Option<wgpu::Buffer>,
    shadow_vertex_count: u32,
    locator_vertex_buffer: Option<wgpu::Buffer>,
    locator_vertex_count: u32,
    locator_count: usize,
    show_locators: bool,
    draw_items: Vec<SceneDrawItem>,
    gpu_assets: GpuAssetManager,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    depth_view: wgpu::TextureView,
    width: u32,
    height: u32,
    frame_count: u64,
    last_frame_instant: Instant,
    smoothed_frame_ms: f64,
    #[cfg(windows)]
    shared_surface: DxgiSharedSurface,
}

impl SceneRenderer {
    /// Initializes a DX12 `wgpu` renderer sized to `(width, height)`.
    pub fn new(width: u32, height: u32) -> Result<Self, RendererError> {
        if width == 0 || height == 0 {
            return Err(RendererError::InvalidDimensions { width, height });
        }

        let (device, queue, backend_name, adapter_name) = create_device()?;
        let camera = OrbitCamera::new();

        let poc_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("poc_scene_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let truckpaint_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("truckpaint_scene_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("truckpaint.wgsl").into()),
        });

        let initial_uniforms = build_uniforms(&camera, width as f32 / height as f32);
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera_uniforms"),
            contents: bytemuck::bytes_of(&initial_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let draw_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("draw_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let material_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("material_bind_group_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bind_group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let poc_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_pipeline_layout"),
            bind_group_layouts: &[Some(&camera_bind_group_layout)],
            immediate_size: 0,
        });

        let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh_pipeline_layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&draw_bind_group_layout),
                Some(&material_bind_group_layout),
            ],
            immediate_size: 0,
        });

        let backdrop_pipeline = create_backdrop_pipeline(&device, &poc_shader);
        let solid_pipeline = create_solid_pipeline(&device, &poc_pipeline_layout, &poc_shader);
        let line_pipeline = create_line_pipeline(&device, &poc_pipeline_layout, &poc_shader);
        let shadow_pipeline = create_shadow_pipeline(&device, &poc_pipeline_layout, &poc_shader);
        let mesh_opaque_pipeline =
            create_mesh_pipeline(&device, &mesh_pipeline_layout, &truckpaint_shader, false);
        let mesh_glass_pipeline =
            create_mesh_pipeline(&device, &mesh_pipeline_layout, &truckpaint_shader, true);

        let solid_mesh = build_test_scene_mesh();
        let solid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("solid_vertices"),
            contents: bytemuck::cast_slice(&solid_mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let solid_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("solid_indices"),
            contents: bytemuck::cast_slice(&solid_mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let solid_index_count = solid_mesh.indices.len() as u32;

        let grid_vertices = build_ground_grid(14, 1.0);
        let grid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid_vertices"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let grid_vertex_count = grid_vertices.len() as u32;

        let default_shadow = build_contact_shadow_quad(
            Vec3::new(-1.3, 0.0, -3.2),
            Vec3::new(1.3, 3.6, 3.2),
        );
        let shadow_vertex_buffer = Some(device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("shadow_quad_vertices"),
                contents: bytemuck::cast_slice(&default_shadow),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ));
        let shadow_vertex_count = default_shadow.len() as u32;

        let gpu_assets = GpuAssetManager::new(&device, &queue);
        let depth_view = create_depth_view(&device, width, height);

        #[cfg(windows)]
        let shared_surface = DxgiSharedSurface::new(&device, &queue, width, height)?;

        Ok(Self {
            device,
            queue,
            backend_name,
            adapter_name,
            camera,
            backdrop_pipeline,
            solid_pipeline,
            line_pipeline,
            shadow_pipeline,
            mesh_opaque_pipeline,
            mesh_glass_pipeline,
            draw_bind_group_layout,
            material_bind_group_layout,
            solid_vertex_buffer,
            solid_index_buffer,
            solid_index_count,
            grid_vertex_buffer,
            grid_vertex_count,
            shadow_vertex_buffer,
            shadow_vertex_count,
            locator_vertex_buffer: None,
            locator_vertex_count: 0,
            locator_count: 0,
            show_locators: false,
            draw_items: Vec::new(),
            gpu_assets,
            uniform_buffer,
            uniform_bind_group,
            depth_view,
            width,
            height,
            frame_count: 0,
            last_frame_instant: Instant::now(),
            smoothed_frame_ms: 16.67,
            #[cfg(windows)]
            shared_surface,
        })
    }

    /// Resizes the shared render target and depth attachment.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), RendererError> {
        if width == 0 || height == 0 {
            return Err(RendererError::InvalidDimensions { width, height });
        }
        if self.width == width && self.height == height {
            return Ok(());
        }

        self.depth_view = create_depth_view(&self.device, width, height);
        #[cfg(windows)]
        self.shared_surface.resize(&self.device, width, height)?;
        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Returns the number of retired DX12/D3D11 surfaces waiting for safe drop.
    #[cfg(windows)]
    pub fn retired_surface_count(&self) -> usize {
        self.shared_surface.retired_surface_count()
    }

    /// Rotates the orbit camera.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        self.camera.orbit(delta_x, delta_y);
    }

    /// Pans the orbit camera target.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        self.camera.pan(delta_x, delta_y);
    }

    /// Zooms the orbit camera toward or away from its target.
    pub fn zoom(&mut self, scroll_delta: f32) {
        self.camera.zoom(scroll_delta);
    }

    /// Restores default camera framing.
    pub fn reset_camera(&mut self) {
        self.camera.reset();
    }

    /// Applies a quick camera preset (`Front`, `Rear`, `Left`, `Right`, `Top`, `Isometric`, `Interior`).
    pub fn set_camera_preset(&mut self, preset: CameraPreset) {
        self.camera.apply_preset(preset);
    }

    /// Switches between exterior orbit and interior cabin camera modes.
    pub fn set_camera_mode(&mut self, mode: CameraMode) {
        self.camera.set_mode(mode);
    }

    /// Returns the active camera mode.
    pub fn camera_mode(&self) -> CameraMode {
        self.camera.mode()
    }

    /// Returns the current DirectX view-projection matrix matching the active viewport aspect ratio.
    pub fn view_proj_matrix(&self) -> Mat4 {
        let aspect = self.width as f32 / self.height.max(1) as f32;
        self.camera.view_proj_matrix(aspect)
    }

    /// Frames the exterior camera around the given world-space bounding box and fits the ground contact shadow.
    pub fn frame_bounds(&mut self, min: Vec3, max: Vec3) {
        self.camera.frame_bounds(min, max);
        let quad = build_contact_shadow_quad(min, max);
        self.shadow_vertex_count = quad.len() as u32;
        self.shadow_vertex_buffer = Some(self.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("shadow_quad_vertices"),
                contents: bytemuck::cast_slice(&quad),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ));
    }

    /// Sets the interior cabin inspection anchor point.
    pub fn set_interior_anchor(&mut self, anchor: Vec3) {
        self.camera.set_interior_anchor(anchor);
    }

    /// Enables or disables 3D locator gizmo rendering.
    pub fn set_show_locators(&mut self, show: bool) {
        self.show_locators = show;
    }

    /// Returns whether 3D locator gizmos are currently visible.
    pub fn show_locators(&self) -> bool {
        self.show_locators
    }

    /// Replaces the 3D locator gizmo transforms displayed when `show_locators` is enabled.
    pub fn set_locator_gizmos(&mut self, transforms: &[Mat4]) {
        self.locator_count = transforms.len();
        if transforms.is_empty() {
            self.locator_vertex_buffer = None;
            self.locator_vertex_count = 0;
            return;
        }
        let vertices = build_locator_gizmos(transforms, 0.14);
        self.locator_vertex_count = vertices.len() as u32;
        self.locator_vertex_buffer = Some(self.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("locator_gizmo_vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        ));
    }

    /// Clears all loaded SCS vehicle draw items and reverts to the PoC fallback geometry.
    pub fn clear_scene(&mut self) {
        self.draw_items.clear();
        self.locator_vertex_buffer = None;
        self.locator_vertex_count = 0;
        self.locator_count = 0;
        self.shadow_vertex_buffer = None;
        self.shadow_vertex_count = 0;
    }

    /// Clears all cached GPU textures and meshes to release VRAM immediately.
    pub fn clear_gpu_caches(&mut self) {
        self.gpu_assets.clear_caches();
    }

    /// Uploads or retrieves a GPU mesh from the LRU cache.
    pub fn upload_mesh(
        &mut self,
        cache_key: &str,
        vertices: &[MeshVertex],
        indices: &[u32],
    ) -> Result<Arc<GpuMesh>, RendererError> {
        self.gpu_assets
            .get_or_upload_mesh(&self.device, cache_key, vertices, indices)
    }

    /// Uploads or retrieves a compressed BCn or uncompressed texture from the LRU cache.
    pub fn upload_texture(
        &mut self,
        cache_key: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        mips: &[RawTextureMip<'_>],
    ) -> Result<Arc<GpuTexture>, RendererError> {
        self.gpu_assets.upload_cached_texture(
            &self.device,
            &self.queue,
            cache_key,
            width,
            height,
            format,
            mips,
        )
    }

    /// Uploads or retrieves a parsed SCS DDS texture in its native BC1..BC7 GPU format.
    pub fn upload_scs_dds(
        &mut self,
        cache_key: &str,
        dds: &scs_model::dds::GpuTextureData,
    ) -> Result<Arc<GpuTexture>, RendererError> {
        self.gpu_assets
            .upload_scs_dds(&self.device, &self.queue, cache_key, dds)
    }

    /// Returns the shared 1x1 white fallback texture.
    pub fn default_white_texture(&self) -> Arc<GpuTexture> {
        Arc::clone(&self.gpu_assets.default_white)
    }

    /// Returns whether the active DX12 adapter supports BC1..BC7 hardware compression.
    pub fn bc_compression_supported(&self) -> bool {
        self.gpu_assets.bc_compression_supported
    }

    /// Creates a [`SceneDrawItem`] ready to be pushed into the active scene draw list.
    #[allow(clippy::too_many_arguments)]
    pub fn create_draw_item(
        &self,
        part_id: String,
        slot_category: String,
        visibility: PartVisibility,
        shader_kind: ShaderKind,
        mesh: Arc<GpuMesh>,
        model_transform: Mat4,
        accessory_tint: Option<[f32; 3]>,
        material_params: MaterialUniformData,
        base_texture: Option<Arc<GpuTexture>>,
        paint_mask_texture: Option<Arc<GpuTexture>>,
        clamp_uv: bool,
    ) -> SceneDrawItem {
        let draw_uniform = DrawUniformData {
            model: model_transform.to_cols_array_2d(),
            accessory_tint: match accessory_tint {
                Some([r, g, b]) => [r, g, b, 1.0],
                None => [1.0, 1.0, 1.0, 0.0],
            },
        };
        let draw_uniform_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("draw_uniform"),
                    contents: bytemuck::bytes_of(&draw_uniform),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let draw_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("draw_bind_group"),
            layout: &self.draw_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: draw_uniform_buffer.as_entire_binding(),
            }],
        });

        let base_tex = base_texture.unwrap_or_else(|| Arc::clone(&self.gpu_assets.default_white));
        let mask_tex =
            paint_mask_texture.unwrap_or_else(|| Arc::clone(&self.gpu_assets.default_white));
        let sampler = if clamp_uv {
            &self.gpu_assets.clamp_sampler
        } else {
            &self.gpu_assets.repeat_sampler
        };

        let material_uniform_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("material_uniform"),
                    contents: bytemuck::bytes_of(&material_params),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let material_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material_bind_group"),
            layout: &self.material_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: material_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&base_tex.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&mask_tex.view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.gpu_assets.clamp_sampler),
                },
            ],
        });

        SceneDrawItem {
            part_id,
            slot_category,
            visibility,
            shader_kind,
            mesh,
            draw_uniform_buffer,
            draw_bind_group,
            material_uniform_buffer,
            material_bind_group,
            material_params,
            base_texture: base_tex,
            paint_mask_texture: mask_tex,
        }
    }

    /// Replaces the entire active draw list.
    pub fn set_draw_items(&mut self, items: Vec<SceneDrawItem>) {
        self.draw_items = items;
    }

    /// Appends draw items for a newly mounted part/accessory.
    pub fn push_draw_items(&mut self, mut items: Vec<SceneDrawItem>) {
        self.draw_items.append(&mut items);
    }

    /// Removes all draw items belonging to `part_id` (e.g. when removing or replacing an accessory).
    pub fn remove_part_draw_items(&mut self, part_id: &str) -> usize {
        let before = self.draw_items.len();
        self.draw_items.retain(|item| item.part_id != part_id);
        before - self.draw_items.len()
    }

    /// Updates `eut2.truckpaint` parameters in-place on all truckpaint draw items in `<1ms`
    /// without re-uploading any geometry or textures.
    pub fn update_truckpaint_params(
        &mut self,
        paint: &TruckpaintParams,
        new_mask_texture: Option<Arc<GpuTexture>>,
    ) {
        for item in &mut self.draw_items {
            if item.shader_kind != ShaderKind::Truckpaint {
                continue;
            }
            let has_base = (item.material_params.base_color[3] as u32 & 1) != 0;
            let has_mask = new_mask_texture.is_some()
                || (item.material_params.base_color[3] as u32 & 2) != 0;
            let mut flags: u32 = 0;
            if has_base {
                flags |= 1;
            }
            if has_mask {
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

            item.material_params.base_color = [
                paint.base_color[0],
                paint.base_color[1],
                paint.base_color[2],
                flags as f32,
            ];
            item.material_params.flip_color = [
                paint.flip_color[0],
                paint.flip_color[1],
                paint.flip_color[2],
                paint.flip_strength,
            ];
            item.material_params.flake_color = [
                paint.flake_color[0],
                paint.flake_color[1],
                paint.flake_color[2],
                paint.flake_density,
            ];
            item.material_params.mask_r_color = [
                paint.mask_r_color[0],
                paint.mask_r_color[1],
                paint.mask_r_color[2],
                paint.flake_scale,
            ];
            item.material_params.mask_g_color = [
                paint.mask_g_color[0],
                paint.mask_g_color[1],
                paint.mask_g_color[2],
                paint.clearcoat_rolloff,
            ];
            item.material_params.mask_b_color = [
                paint.mask_b_color[0],
                paint.mask_b_color[1],
                paint.mask_b_color[2],
                (ShaderKind::Truckpaint as u32) as f32,
            ];

            self.queue.write_buffer(
                &item.material_uniform_buffer,
                0,
                bytemuck::bytes_of(&item.material_params),
            );

            if let Some(ref mask_tex) = new_mask_texture {
                item.paint_mask_texture = Arc::clone(mask_tex);
                item.material_bind_group =
                    self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("material_bind_group_rebound"),
                        layout: &self.material_bind_group_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: item.material_uniform_buffer.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(
                                    &item.base_texture.view,
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(
                                    &self.gpu_assets.repeat_sampler,
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::TextureView(&mask_tex.view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::Sampler(
                                    &self.gpu_assets.clamp_sampler,
                                ),
                            },
                        ],
                    });
            }
        }
    }

    /// Updates accessory-level `paint_color` tint on all draw items matching `part_id`.
    pub fn update_part_tint(&mut self, part_id: &str, tint: Option<[f32; 3]>) -> usize {
        let tint_vec = match tint {
            Some([r, g, b]) => [r, g, b, 1.0],
            None => [1.0, 1.0, 1.0, 0.0],
        };
        let mut updated = 0usize;
        for item in &self.draw_items {
            if item.part_id == part_id {
                self.queue.write_buffer(
                    &item.draw_uniform_buffer,
                    64, // offset of `accessory_tint` after 4x4 mat4
                    bytemuck::bytes_of(&tint_vec),
                );
                updated += 1;
            }
        }
        updated
    }

    /// Returns a snapshot of scene draw counts, locator count, and GPU LRU cache stats.
    pub fn scene_stats(&self) -> SceneStats {
        let mut parts = std::collections::HashSet::new();
        let mut triangles = 0usize;
        for item in &self.draw_items {
            parts.insert(item.part_id.as_str());
            triangles = triangles.saturating_add((item.mesh.index_count / 3) as usize);
        }
        SceneStats {
            has_loaded_vehicle: !self.draw_items.is_empty(),
            part_count: parts.len(),
            draw_call_count: self.draw_items.len(),
            triangle_count: triangles,
            locator_count: self.locator_count,
            show_locators: self.show_locators,
            camera_mode: self.camera.mode(),
            gpu_cache: self.gpu_assets.stats(),
        }
    }

    /// Returns the active DXGI shared texture handle on Windows.
    #[cfg(windows)]
    pub fn shared_handle(&self) -> *mut c_void {
        self.shared_surface.shared_handle()
    }

    /// Returns the current render target dimensions.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Renders a single frame into the shared DX12/D3D11 surface with ZERO CPU readback.
    pub fn render_frame(&mut self) -> Result<FrameTelemetry, RendererError> {
        let now = Instant::now();
        let elapsed_ms = now.duration_since(self.last_frame_instant).as_secs_f64() * 1000.0;
        self.last_frame_instant = now;
        if self.frame_count > 0 && elapsed_ms > 0.0 && elapsed_ms < 2000.0 {
            self.smoothed_frame_ms = self.smoothed_frame_ms * 0.85 + elapsed_ms * 0.15;
        }

        let aspect = self.width as f32 / self.height as f32;
        let uniforms = build_uniforms(&self.camera, aspect);
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        #[cfg(windows)]
        {
            let mut encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("scene_frame_encoder"),
                    });

            self.encode_scene_pass(&mut encoder, self.shared_surface.wgpu_view());

            encoder.transition_resources(
                std::iter::empty(),
                std::iter::once(wgpu::TextureTransition {
                    texture: self.shared_surface.wgpu_texture(),
                    selector: None,
                    state: wgpu::TextureUses::PRESENT,
                }),
            );

            self.queue.submit(std::iter::once(encoder.finish()));
            self.shared_surface.present(&self.device)?;
        }

        self.frame_count = self.frame_count.wrapping_add(1);
        let fps = if self.smoothed_frame_ms > 0.0 {
            1000.0 / self.smoothed_frame_ms
        } else {
            0.0
        };

        Ok(FrameTelemetry {
            fps,
            frame_time_ms: self.smoothed_frame_ms,
            frame_count: self.frame_count,
            width: self.width,
            height: self.height,
            backend_name: self.backend_name.clone(),
            adapter_name: self.adapter_name.clone(),
        })
    }

    /// Renders the current scene into a temporary offscreen target and returns tightly packed
    /// `width * height * 4` RGBA8 bytes for automated tests / verification screenshots.
    ///
    /// This never runs on the live [`Self::render_frame`] path.
    pub fn render_to_rgba(&mut self) -> Result<Vec<u8>, RendererError> {
        let aspect = self.width as f32 / self.height as f32;
        let uniforms = build_uniforms(&self.camera, aspect);
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let offscreen_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen_verify_target"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let offscreen_view = offscreen_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded_bytes_per_row = self.width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let staging_size = (padded_bytes_per_row as u64) * (self.height as u64);

        let staging_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen_verify_staging"),
            size: staging_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("offscreen_verify_encoder"),
            });

        self.encode_scene_pass(&mut encoder, &offscreen_view);

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &offscreen_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = staging_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| RendererError::DevicePoll(format!("{err:?}")))?;
        rx.recv()
            .map_err(|e| RendererError::Readback(format!("map channel closed: {e}")))?
            .map_err(|e| RendererError::Readback(format!("buffer map failed: {e:?}")))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RendererError::Readback(format!("get_mapped_range failed: {e:?}")))?;
        let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
        for row in 0..self.height as usize {
            let row_start = row * padded_bytes_per_row as usize;
            let row_end = row_start + unpadded_bytes_per_row as usize;
            for bgra in mapped[row_start..row_end].chunks_exact(4) {
                // Convert Bgra8Unorm -> Rgba8Unorm.
                rgba.push(bgra[2]);
                rgba.push(bgra[1]);
                rgba.push(bgra[0]);
                rgba.push(bgra[3]);
            }
        }
        drop(mapped);
        staging_buffer.unmap();
        Ok(rgba)
    }

    /// Renders the current scene offscreen and writes a PNG screenshot to `path`.
    pub fn render_to_png(&mut self, path: &Path) -> Result<(), RendererError> {
        let rgba = self.render_to_rgba()?;
        write_rgba_png(path, self.width, self.height, &rgba)
    }

    fn encode_scene_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR_COLOR),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_bind_group(0, &self.uniform_bind_group, &[]);

        // ETS2 service-bay anthracite gradient backdrop (both exterior & interior modes).
        pass.set_pipeline(&self.backdrop_pipeline);
        pass.draw(0..3, 0..1);

        // Ground grid and analytical soft contact shadow are drawn in exterior mode.
        if self.camera.mode() == CameraMode::Exterior {
            pass.set_pipeline(&self.line_pipeline);
            pass.set_vertex_buffer(0, self.grid_vertex_buffer.slice(..));
            pass.draw(0..self.grid_vertex_count, 0..1);

            if let Some(ref shadow_vb) = self.shadow_vertex_buffer
                && self.shadow_vertex_count > 0
            {
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_vertex_buffer(0, shadow_vb.slice(..));
                pass.draw(0..self.shadow_vertex_count, 0..1);
            }
        }

        if self.draw_items.is_empty() {
            // Fallback PoC cab-over silhouette until a real SCS vehicle is loaded.
            pass.set_pipeline(&self.solid_pipeline);
            pass.set_vertex_buffer(0, self.solid_vertex_buffer.slice(..));
            pass.set_index_buffer(self.solid_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.solid_index_count, 0, 0..1);
        } else {
            let mode = self.camera.mode();
            // Pass 1: Opaque meshes (dif.spec, truckpaint, lamp, chrome).
            pass.set_pipeline(&self.mesh_opaque_pipeline);
            for item in &self.draw_items {
                let is_alpha_decal = item.shader_kind == ShaderKind::DifSpec
                    && (item.material_params.base_color[3] as u32 & 32) != 0;
                if item.shader_kind == ShaderKind::Glass
                    || is_alpha_decal
                    || !item.visibility.visible_in(mode)
                {
                    continue;
                }
                pass.set_bind_group(1, &item.draw_bind_group, &[]);
                pass.set_bind_group(2, &item.material_bind_group, &[]);
                pass.set_vertex_buffer(0, item.mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(item.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..item.mesh.index_count, 0, 0..1);
            }

            // Pass 2: Alpha-blended decals and glass meshes.
            pass.set_pipeline(&self.mesh_glass_pipeline);
            for item in &self.draw_items {
                let is_alpha_decal = item.shader_kind == ShaderKind::DifSpec
                    && (item.material_params.base_color[3] as u32 & 32) != 0;
                if (item.shader_kind != ShaderKind::Glass && !is_alpha_decal)
                    || !item.visibility.visible_in(mode)
                {
                    continue;
                }
                pass.set_bind_group(1, &item.draw_bind_group, &[]);
                pass.set_bind_group(2, &item.material_bind_group, &[]);
                pass.set_vertex_buffer(0, item.mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(item.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..item.mesh.index_count, 0, 0..1);
            }
        }

        // Optional 3D locator gizmo overlay.
        if self.show_locators
            && let Some(ref locator_vb) = self.locator_vertex_buffer
            && self.locator_vertex_count > 0
        {
            pass.set_pipeline(&self.line_pipeline);
            pass.set_vertex_buffer(0, locator_vb.slice(..));
            pass.draw(0..self.locator_vertex_count, 0..1);
        }
    }
}

fn create_device() -> Result<(wgpu::Device, wgpu::Queue, String, String), RendererError> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12;
    let instance = wgpu::Instance::new(desc);

    let adapter = pollster_block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .map_err(|_| RendererError::NoAdapter)?;

    let info = adapter.get_info();
    let backend_name = format!("{:?}", info.backend);
    let adapter_name = info.name;

    let mut required_features = wgpu::Features::empty();
    if adapter
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        required_features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
    }

    let (device, queue) = pollster_block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("ets2_renderer_device"),
        required_features,
        required_limits: wgpu::Limits::default(),
        default_queue: wgpu::QueueDescriptor {
            label: Some("ets2_renderer_queue"),
        },
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
    }))?;

    Ok((device, queue, backend_name, adapter_name))
}

fn create_mesh_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    alpha_blended: bool,
) -> wgpu::RenderPipeline {
    let (label, blend, depth_write) = if alpha_blended {
        (
            "mesh_glass_pipeline",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        )
    } else {
        (
            "mesh_opaque_pipeline",
            Some(wgpu::BlendState::REPLACE),
            true,
        )
    };

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_mesh"),
            compilation_options: Default::default(),
            buffers: &[Some(MeshVertex::buffer_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_mesh"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None, // SCS meshes occasionally use mirrored/double-sided triangles
            front_face: wgpu::FrontFace::Ccw,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_backdrop_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("backdrop_pipeline_layout"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("backdrop_pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_backdrop"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_backdrop"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_solid_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("solid_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_solid"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<LitVertex>() as wgpu::BufferAddress,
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
                        format: wgpu::VertexFormat::Float32x3,
                    },
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_solid"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: Some(wgpu::Face::Back),
            front_face: wgpu::FrontFace::Ccw,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_line_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("line_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_line"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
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
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_line"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("contact_shadow_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_shadow"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ShadowVertex>() as wgpu::BufferAddress,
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
                        format: wgpu::VertexFormat::Float32x2,
                    },
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_shadow"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene_depth_buffer"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn build_uniforms(camera: &OrbitCamera, aspect_ratio: f32) -> UniformData {
    let eye = camera.eye_position();
    let is_interior = if camera.mode() == CameraMode::Interior {
        1.0
    } else {
        0.0
    };
    UniformData {
        view_proj: camera.view_proj_matrix(aspect_ratio).to_cols_array_2d(),
        camera_pos: [eye.x, eye.y, eye.z, is_interior],
    }
}

/// Minimal single-future executor avoiding a heavy async runtime dependency.
fn pollster_block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    const VTABLE: RawWakerVTable = RawWakerVTable::new(
        |ptr| RawWaker::new(ptr, &VTABLE),
        |_| {},
        |_| {},
        |_| {},
    );

    // SAFETY: The no-op waker never dereferences its data pointer.
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);

    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dx12_shared_renderer_renders_and_resizes_with_retirement_queue() {
        let mut renderer = match SceneRenderer::new(320, 240) {
            Ok(renderer) => renderer,
            Err(RendererError::NoAdapter) => return,
            Err(error) => panic!("unexpected renderer init error: {error}"),
        };

        assert!(!renderer.shared_handle().is_null());
        assert_eq!(renderer.retired_surface_count(), 0);

        let first = renderer.render_frame().expect("first frame render failed");
        assert_eq!(first.backend_name, "Dx12");
        assert_eq!(first.frame_count, 1);

        renderer.orbit(24.0, -8.0);
        renderer.pan(6.0, 2.0);
        renderer.zoom(-120.0);
        let second = renderer.render_frame().expect("second frame render failed");
        assert_eq!(second.frame_count, 2);

        renderer.resize(640, 360).expect("resize failed");
        assert_eq!(renderer.dimensions(), (640, 360));
        assert!(!renderer.shared_handle().is_null());
        assert_eq!(renderer.retired_surface_count(), 1);

        // 1st frame post-resize: retired surface still kept alive (1 frame remaining).
        let third = renderer.render_frame().expect("post-resize render 1 failed");
        assert_eq!(third.width, 640);
        assert_eq!(third.height, 360);
        assert_eq!(third.frame_count, 3);
        assert_eq!(renderer.retired_surface_count(), 1);

        // 2nd frame post-resize: retired surface safely dropped.
        let fourth = renderer.render_frame().expect("post-resize render 2 failed");
        assert_eq!(fourth.frame_count, 4);
        assert_eq!(renderer.retired_surface_count(), 0);
    }

    #[test]
    fn truckpaint_pipeline_bc1_upload_locator_gizmos_and_offscreen_png() {
        let mut renderer = match SceneRenderer::new(256, 192) {
            Ok(renderer) => renderer,
            Err(RendererError::NoAdapter) => return,
            Err(error) => panic!("unexpected renderer init error: {error}"),
        };

        let verts = vec![
            MeshVertex {
                position: [-1.0, 0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv0: [0.0, 0.0],
                uv1: [0.0, 0.0],
                color: [1.0, 1.0, 1.0, 1.0],
            },
            MeshVertex {
                position: [1.0, 0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv0: [1.0, 0.0],
                uv1: [1.0, 0.0],
                color: [1.0, 1.0, 1.0, 1.0],
            },
            MeshVertex {
                position: [0.0, 2.2, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv0: [0.5, 1.0],
                uv1: [0.5, 1.0],
                color: [1.0, 1.0, 1.0, 1.0],
            },
        ];
        let indices = vec![0u32, 1, 2];
        let mesh = renderer
            .upload_mesh("synthetic_quad", &verts, &indices)
            .expect("upload mesh");

        // Verify direct BC1 GPU upload if adapter supports BC compression.
        let bc_tex = if renderer.bc_compression_supported() {
            let bc1_block = [0xFFu8; 8];
            Some(
                renderer
                    .upload_texture(
                        "synthetic_bc1",
                        4,
                        4,
                        wgpu::TextureFormat::Bc1RgbaUnormSrgb,
                        &[RawTextureMip {
                            width: 4,
                            height: 4,
                            bytes_per_row: 8,
                            rows_per_image: Some(1),
                            data: &bc1_block,
                        }],
                    )
                    .expect("upload BC1"),
            )
        } else {
            None
        };

        let paint = TruckpaintParams {
            base_color: [0.1, 0.35, 0.85],
            is_flipflake: true,
            ..Default::default()
        };
        let mat_uniform = MaterialUniformData::build(
            ShaderKind::Truckpaint,
            [1.0, 1.0, 1.0],
            [0.6, 0.6, 0.6],
            64.0,
            [0.8, 0.8, 0.8],
            0.5,
            [1.0, 1.0, 1.0],
            1.0,
            3.0,
            bc_tex.is_some(),
            false,
            &paint,
        );

        let item = renderer.create_draw_item(
            "part_cab".to_owned(),
            "cabin".to_owned(),
            PartVisibility::Both,
            ShaderKind::Truckpaint,
            mesh,
            Mat4::IDENTITY,
            Some([0.9, 0.95, 1.0]),
            mat_uniform,
            bc_tex,
            None,
            false,
        );
        renderer.set_draw_items(vec![item]);
        renderer.set_locator_gizmos(&[Mat4::from_translation(Vec3::new(0.0, 1.2, 0.0))]);
        renderer.set_show_locators(true);

        let stats = renderer.scene_stats();
        assert!(stats.has_loaded_vehicle);
        assert_eq!(stats.part_count, 1);
        assert_eq!(stats.locator_count, 1);
        assert!(stats.show_locators);

        let temp = tempfile::tempdir().expect("tempdir");
        let png_path = temp.path().join("verify.png");
        renderer.render_to_png(&png_path).expect("render_to_png");
        let png_bytes = std::fs::read(&png_path).expect("read png");
        assert!(png_bytes.len() > 100);
        assert_eq!(&png_bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    }
}
