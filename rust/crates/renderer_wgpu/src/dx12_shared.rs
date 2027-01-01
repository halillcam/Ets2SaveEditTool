//! Windows DirectX 12 -> DirectX 11 shared GPU texture bridge.
//!
//! Renders via `wgpu` (DX12) into a shared NT-handle `ID3D12Resource`, synchronizes
//! on the GPU with a shared DX12/DX11 fence, performs a VRAM-only `CopyResource`
//! into a legacy-shared `ID3D11Texture2D`, and exposes its DXGI shared handle to
//! Flutter's external texture registrar with zero CPU readback.

use std::collections::VecDeque;
use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Device1, ID3D11Device5, ID3D11DeviceContext,
    ID3D11DeviceContext4, ID3D11Fence, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_RESOURCE_MISC_SHARED,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Direct3D12::{
    ID3D12CommandQueue, ID3D12Device, ID3D12Fence, ID3D12Resource, D3D12_FENCE_FLAG_SHARED,
    D3D12_HEAP_FLAG_SHARED, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
    D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_UNKNOWN,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4, IDXGIResource};
use windows_core::Interface;

use crate::error::RendererError;

const RETIREMENT_FRAME_DELAY: u8 = 2;
const MAX_RETIRED_SURFACES: usize = 6;

struct RetiredSurface {
    _textures: SharedTextureSet,
    frames_remaining: u8,
}

/// Owns the D3D12/D3D11 bridge resources backing Flutter's external texture.
pub struct DxgiSharedSurface {
    d3d12_device: ID3D12Device,
    d3d12_queue: ID3D12CommandQueue,
    d3d11_device: ID3D11Device,
    d3d11_context: ID3D11DeviceContext,
    d3d12_fence: ID3D12Fence,
    d3d11_sync: Option<(ID3D11DeviceContext4, ID3D11Fence)>,
    fence_value: u64,
    active: SharedTextureSet,
    retired_surfaces: VecDeque<RetiredSurface>,
    width: u32,
    height: u32,
}

// SAFETY: GPU interfaces are protected by a mutex in `bridge_api` and accessed
// strictly under external synchronization.
unsafe impl Send for DxgiSharedSurface {}
unsafe impl Sync for DxgiSharedSurface {}

impl DxgiSharedSurface {
    /// Creates a matching D3D11 device on the active `wgpu` DX12 adapter and
    /// allocates the zero-CPU-copy shared texture pair.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Result<Self, RendererError> {
        let (d3d12_device, d3d12_queue) = extract_d3d12_handles(device, queue)?;
        let (d3d11_device, d3d11_context) = create_matching_d3d11_device(&d3d12_device)?;
        let (d3d12_fence, d3d11_sync) = create_shared_fence(&d3d12_device, &d3d11_device)?;
        let active = allocate_shared_textures(device, &d3d12_device, &d3d11_device, width, height)?;

        Ok(Self {
            d3d12_device,
            d3d12_queue,
            d3d11_device,
            d3d11_context,
            d3d12_fence,
            d3d11_sync,
            fence_value: 0,
            active,
            retired_surfaces: VecDeque::with_capacity(MAX_RETIRED_SURFACES),
            width,
            height,
        })
    }

    /// Recreates only the resolution-dependent shared textures while keeping
    /// the D3D11 device and shared fence alive.
    ///
    /// Previous textures are moved into a 2-frame retirement queue so Flutter's
    /// raster thread can finish sampling the old DXGI handle safely before drop.
    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> Result<(), RendererError> {
        if self.width == width && self.height == height {
            return Ok(());
        }

        // Flush pending D3D11 work so the previous handle remains valid until retired.
        // SAFETY: Immediate context belongs to the valid D3D11 device owned by `self`.
        unsafe { self.d3d11_context.Flush() };

        let new_textures =
            allocate_shared_textures(device, &self.d3d12_device, &self.d3d11_device, width, height)?;

        let old_textures = std::mem::replace(&mut self.active, new_textures);
        self.retired_surfaces.push_back(RetiredSurface {
            _textures: old_textures,
            frames_remaining: RETIREMENT_FRAME_DELAY,
        });

        // Bound VRAM growth during high-frequency window drag resizes.
        if self.retired_surfaces.len() > MAX_RETIRED_SURFACES {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            while self.retired_surfaces.len() > MAX_RETIRED_SURFACES {
                self.retired_surfaces.pop_front();
            }
        }

        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Returns the number of previously resized surfaces still awaiting retirement.
    pub fn retired_surface_count(&self) -> usize {
        self.retired_surfaces.len()
    }

    /// Returns the `wgpu::Texture` used as the frame render target.
    pub fn wgpu_texture(&self) -> &wgpu::Texture {
        &self.active.wgpu_texture
    }

    /// Returns the render target view for the current frame.
    pub fn wgpu_view(&self) -> &wgpu::TextureView {
        &self.active.wgpu_view
    }

    /// Returns the legacy DXGI shared handle consumed by Flutter's texture registrar.
    pub fn shared_handle(&self) -> *mut c_void {
        self.active.shared_handle
    }

    /// Synchronizes the completed DX12 render pass with D3D11 on the GPU and
    /// copies into the legacy-shared texture exposed to Flutter.
    pub fn present(&mut self, device: &wgpu::Device) -> Result<(), RendererError> {
        if let Some((ctx4, d3d11_fence)) = &self.d3d11_sync {
            self.fence_value = self.fence_value.wrapping_add(1);
            let value = self.fence_value;

            // SAFETY: Queue and fence belong to the same D3D12 device.
            unsafe {
                self.d3d12_queue
                    .Signal(&self.d3d12_fence, value)
                    .map_err(|source| RendererError::DxInterop {
                        step: "ID3D12CommandQueue::Signal",
                        source,
                    })?;
                ctx4.Wait(d3d11_fence, value)
                    .map_err(|source| RendererError::DxInterop {
                        step: "ID3D11DeviceContext4::Wait",
                        source,
                    })?;
            }
        } else {
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|err| RendererError::DevicePoll(format!("{err:?}")))?;
        }

        // SAFETY: Both textures are valid D3D11 resources of identical size and format.
        unsafe {
            self.d3d11_context
                .CopyResource(&self.active.flutter_d3d11, &self.active.bridge_d3d11);
            self.d3d11_context.Flush();
        }

        self.advance_retirement_queue();
        Ok(())
    }

    fn advance_retirement_queue(&mut self) {
        for entry in &mut self.retired_surfaces {
            entry.frames_remaining = entry.frames_remaining.saturating_sub(1);
        }
        while let Some(front) = self.retired_surfaces.front() {
            if front.frames_remaining == 0 {
                self.retired_surfaces.pop_front();
            } else {
                break;
            }
        }
    }
}

struct SharedTextureSet {
    wgpu_texture: wgpu::Texture,
    wgpu_view: wgpu::TextureView,
    bridge_d3d11: ID3D11Texture2D,
    flutter_d3d11: ID3D11Texture2D,
    shared_handle: *mut c_void,
}

fn extract_d3d12_handles(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(ID3D12Device, ID3D12CommandQueue), RendererError> {
    let d3d12_device = {
        // SAFETY: We only clone the underlying COM interface reference inside the guard.
        let guard = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() }
            .ok_or(RendererError::NotDx12Backend)?;
        let raw_device = guard.raw_device().clone();
        let raw_queue = guard.raw_queue().clone();
        let _ = queue;
        (raw_device, raw_queue)
    };
    Ok(d3d12_device)
}

fn create_matching_d3d11_device(
    d3d12_device: &ID3D12Device,
) -> Result<(ID3D11Device, ID3D11DeviceContext), RendererError> {
    // SAFETY: Valid DX12 device and DXGI factory calls.
    unsafe {
        let luid = d3d12_device.GetAdapterLuid();
        let factory: IDXGIFactory4 =
            CreateDXGIFactory1().map_err(|source| RendererError::DxInterop {
                step: "CreateDXGIFactory1",
                source,
            })?;
        let adapter: IDXGIAdapter =
            factory
                .EnumAdapterByLuid(luid)
                .map_err(|source| RendererError::DxInterop {
                    step: "EnumAdapterByLuid",
                    source,
                })?;

        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut d3d11_device: Option<ID3D11Device> = None;
        let mut d3d11_context: Option<ID3D11DeviceContext> = None;

        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&feature_levels),
            D3D11_SDK_VERSION,
            Some(&mut d3d11_device),
            None,
            Some(&mut d3d11_context),
        )
        .map_err(|source| RendererError::DxInterop {
            step: "D3D11CreateDevice",
            source,
        })?;

        let device = d3d11_device.ok_or(RendererError::NullSharedHandle)?;
        let context = d3d11_context.ok_or(RendererError::NullSharedHandle)?;
        Ok((device, context))
    }
}

fn create_shared_fence(
    d3d12_device: &ID3D12Device,
    d3d11_device: &ID3D11Device,
) -> Result<(ID3D12Fence, Option<(ID3D11DeviceContext4, ID3D11Fence)>), RendererError> {
    // SAFETY: Creates a shared D3D12 fence and attempts to open it on D3D11.5.
    unsafe {
        let d3d12_fence: ID3D12Fence = d3d12_device
            .CreateFence(0, D3D12_FENCE_FLAG_SHARED)
            .map_err(|source| RendererError::DxInterop {
                step: "ID3D12Device::CreateFence",
                source,
            })?;

        let d3d11_sync = match d3d11_device.cast::<ID3D11Device5>() {
            Ok(device5) => {
                let handle: HANDLE = d3d12_device
                    .CreateSharedHandle(&d3d12_fence, None, GENERIC_ALL.0, None)
                    .map_err(|source| RendererError::DxInterop {
                        step: "CreateSharedHandle(fence)",
                        source,
                    })?;

                let mut opened_fence: Option<ID3D11Fence> = None;
                let open_result = device5.OpenSharedFence(handle, &mut opened_fence);
                let _ = CloseHandle(handle);
                open_result.map_err(|source| RendererError::DxInterop {
                    step: "OpenSharedFence",
                    source,
                })?;

                let ctx = d3d11_device
                    .GetImmediateContext()
                    .map_err(|source| RendererError::DxInterop {
                        step: "GetImmediateContext",
                        source,
                    })?;
                match (ctx.cast::<ID3D11DeviceContext4>(), opened_fence) {
                    (Ok(ctx4), Some(fence)) => Some((ctx4, fence)),
                    _ => None,
                }
            }
            Err(_) => None,
        };

        Ok((d3d12_fence, d3d11_sync))
    }
}

fn allocate_shared_textures(
    device: &wgpu::Device,
    d3d12_device: &ID3D12Device,
    d3d11_device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<SharedTextureSet, RendererError> {
    if width == 0 || height == 0 {
        return Err(RendererError::InvalidDimensions { width, height });
    }

    // SAFETY: Creates matching D3D12 and D3D11 textures on the same GPU adapter.
    let (d3d12_resource, bridge_d3d11, flutter_d3d11, shared_handle) = unsafe {
        let heap_props = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let resource_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: width as u64,
            Height: height,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
        };

        let mut d3d12_resource: Option<ID3D12Resource> = None;
        d3d12_device
            .CreateCommittedResource(
                &heap_props,
                D3D12_HEAP_FLAG_SHARED,
                &resource_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut d3d12_resource,
            )
            .map_err(|source| RendererError::DxInterop {
                step: "CreateCommittedResource",
                source,
            })?;
        let d3d12_resource = d3d12_resource.ok_or(RendererError::NullSharedHandle)?;

        let nt_handle: HANDLE = d3d12_device
            .CreateSharedHandle(&d3d12_resource, None, GENERIC_ALL.0, None)
            .map_err(|source| RendererError::DxInterop {
                step: "CreateSharedHandle(texture)",
                source,
            })?;

        let device1: ID3D11Device1 =
            d3d11_device
                .cast()
                .map_err(|source| RendererError::DxInterop {
                    step: "cast::<ID3D11Device1>",
                    source,
                })?;

        let bridge_d3d11: ID3D11Texture2D = device1
            .OpenSharedResource1(nt_handle)
            .inspect_err(|_| {
                let _ = CloseHandle(nt_handle);
            })
            .map_err(|source| RendererError::DxInterop {
                step: "OpenSharedResource1",
                source,
            })?;
        let _ = CloseHandle(nt_handle);

        let d3d11_desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_SHARED.0 as u32,
        };

        let mut flutter_d3d11: Option<ID3D11Texture2D> = None;
        d3d11_device
            .CreateTexture2D(&d3d11_desc, None, Some(&mut flutter_d3d11))
            .map_err(|source| RendererError::DxInterop {
                step: "CreateTexture2D(flutter)",
                source,
            })?;
        let flutter_d3d11 = flutter_d3d11.ok_or(RendererError::NullSharedHandle)?;

        let dxgi_resource: IDXGIResource =
            flutter_d3d11
                .cast()
                .map_err(|source| RendererError::DxInterop {
                    step: "cast::<IDXGIResource>",
                    source,
                })?;
        let legacy_handle: HANDLE =
            dxgi_resource
                .GetSharedHandle()
                .map_err(|source| RendererError::DxInterop {
                    step: "IDXGIResource::GetSharedHandle",
                    source,
                })?;
        if legacy_handle.is_invalid() || legacy_handle.0.is_null() {
            return Err(RendererError::NullSharedHandle);
        }

        (d3d12_resource, bridge_d3d11, flutter_d3d11, legacy_handle.0)
    };

    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };

    // SAFETY: `d3d12_resource` matches format, dimension, size, mip count, and sample count.
    let hal_texture = unsafe {
        wgpu::hal::dx12::Device::texture_from_raw(
            d3d12_resource,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureDimension::D2,
            size,
            1,
            1,
            None,
        )
    };

    let wgpu_texture = unsafe {
        device.create_texture_from_hal::<wgpu::hal::api::Dx12>(
            hal_texture,
            &wgpu::TextureDescriptor {
                label: Some("dx12_shared_render_target"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::TextureUses::PRESENT,
            true,
        )
    };

    let wgpu_view = wgpu_texture.create_view(&wgpu::TextureViewDescriptor::default());

    Ok(SharedTextureSet {
        wgpu_texture,
        wgpu_view,
        bridge_d3d11,
        flutter_d3d11,
        shared_handle,
    })
}
