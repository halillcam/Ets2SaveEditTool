//! Core `wgpu` DX12 scene renderer and frame telemetry tracker.

use std::ffi::c_void;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::camera::OrbitCamera;
use crate::error::RendererError;
use crate::geometry::{build_ground_grid, build_test_scene_mesh, LineVertex, LitVertex};

#[cfg(windows)]
use crate::dx12_shared::DxgiSharedSurface;

const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.015,
    g: 0.020,
    b: 0.030,
    a: 1.0,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct UniformData {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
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

/// Manages the `wgpu` pipelines, test scene buffers, depth target, and camera.
pub struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    backend_name: String,
    adapter_name: String,
    camera: OrbitCamera,
    solid_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    solid_vertex_buffer: wgpu::Buffer,
    solid_index_buffer: wgpu::Buffer,
    solid_index_count: u32,
    grid_vertex_buffer: wgpu::Buffer,
    grid_vertex_count: u32,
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

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("poc_scene_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let initial_uniforms = build_uniforms(&camera, width as f32 / height as f32);
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera_uniforms"),
            contents: bytemuck::bytes_of(&initial_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bind_group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_pipeline_layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let solid_pipeline = create_solid_pipeline(&device, &pipeline_layout, &shader);
        let line_pipeline = create_line_pipeline(&device, &pipeline_layout, &shader);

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

        let depth_view = create_depth_view(&device, width, height);

        #[cfg(windows)]
        let shared_surface = DxgiSharedSurface::new(&device, &queue, width, height)?;

        Ok(Self {
            device,
            queue,
            backend_name,
            adapter_name,
            camera,
            solid_pipeline,
            line_pipeline,
            solid_vertex_buffer,
            solid_index_buffer,
            solid_index_count,
            grid_vertex_buffer,
            grid_vertex_count,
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

    /// Returns the active DXGI shared texture handle on Windows.
    #[cfg(windows)]
    pub fn shared_handle(&self) -> *mut c_void {
        self.shared_surface.shared_handle()
    }

    /// Returns the current render target dimensions.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Renders a single frame into the shared DX12/D3D11 surface and returns metrics.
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
                        label: Some("poc_frame_encoder"),
                    });

            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("poc_scene_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: self.shared_surface.wgpu_view(),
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

                pass.set_pipeline(&self.line_pipeline);
                pass.set_vertex_buffer(0, self.grid_vertex_buffer.slice(..));
                pass.draw(0..self.grid_vertex_count, 0..1);

                pass.set_pipeline(&self.solid_pipeline);
                pass.set_vertex_buffer(0, self.solid_vertex_buffer.slice(..));
                pass.set_index_buffer(self.solid_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.solid_index_count, 0, 0..1);
            }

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

    let (device, queue) = pollster_block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("ets2_renderer_device"),
        required_features: wgpu::Features::empty(),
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
    UniformData {
        view_proj: camera.view_proj_matrix(aspect_ratio).to_cols_array_2d(),
        camera_pos: [eye.x, eye.y, eye.z, 1.0],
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
    fn dx12_shared_renderer_renders_and_resizes() {
        let mut renderer = match SceneRenderer::new(320, 240) {
            Ok(renderer) => renderer,
            Err(RendererError::NoAdapter) => return,
            Err(error) => panic!("unexpected renderer init error: {error}"),
        };

        assert!(!renderer.shared_handle().is_null());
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
        let third = renderer.render_frame().expect("post-resize render failed");
        assert_eq!(third.width, 640);
        assert_eq!(third.height, 360);
        assert_eq!(third.frame_count, 3);
    }
}
