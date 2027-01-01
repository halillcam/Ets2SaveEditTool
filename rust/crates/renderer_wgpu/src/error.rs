//! Errors returned by the `wgpu` renderer and Windows DX12/D3D11 shared surface bridge.

use thiserror::Error;

/// Typed error set for renderer initialization, resizing, and frame submission.
#[derive(Debug, Error)]
pub enum RendererError {
    #[error("no compatible DX12 GPU adapter found")]
    NoAdapter,

    #[error("failed to create wgpu device: {0}")]
    DeviceRequest(#[from] wgpu::RequestDeviceError),

    #[error("wgpu DX12 backend is not active")]
    NotDx12Backend,

    #[error("invalid viewport dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },

    #[error("device poll failed: {0}")]
    DevicePoll(String),

    #[cfg(windows)]
    #[error("DirectX interop failed during {step}: {source}")]
    DxInterop {
        step: &'static str,
        source: windows_core::Error,
    },

    #[cfg(windows)]
    #[error("shared texture handle is null")]
    NullSharedHandle,
}
