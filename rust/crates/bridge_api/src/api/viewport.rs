//! Public `flutter_rust_bridge` v2 API exposed to the Flutter Windows client.

use std::sync::{Mutex, OnceLock};

use anyhow::{anyhow, Result};
use flutter_rust_bridge::frb;
use renderer_wgpu::{FrameTelemetry, SceneRenderer};

#[cfg(windows)]
use irondash_texture::PixelFormat;

#[cfg(windows)]
use crate::gpu_texture::DxgiFlutterTexture;

/// Frame timing and hardware metadata mirrored to Dart.
#[derive(Debug, Clone)]
pub struct ViewportMetricsDto {
    pub fps: f64,
    pub frame_time_ms: f64,
    pub frame_count: u64,
    pub width: u32,
    pub height: u32,
    pub backend_name: String,
    pub adapter_name: String,
}

impl From<FrameTelemetry> for ViewportMetricsDto {
    fn from(value: FrameTelemetry) -> Self {
        Self {
            fps: value.fps,
            frame_time_ms: value.frame_time_ms,
            frame_count: value.frame_count,
            width: value.width,
            height: value.height,
            backend_name: value.backend_name,
            adapter_name: value.adapter_name,
        }
    }
}

struct ViewportSession {
    renderer: SceneRenderer,
    #[cfg(windows)]
    texture: DxgiFlutterTexture,
}

static VIEWPORT_SESSION: OnceLock<Mutex<Option<ViewportSession>>> = OnceLock::new();

fn session_mutex() -> &'static Mutex<Option<ViewportSession>> {
    VIEWPORT_SESSION.get_or_init(|| Mutex::new(None))
}

/// Initializes the DX12 `wgpu` renderer, registers the zero-copy Flutter texture,
/// renders the first frame, and returns the Flutter external texture ID.
#[frb(sync)]
pub fn init_viewport(engine_handle: i64, width: u32, height: u32) -> Result<i64> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;

    // Release any previous session cleanly before creating a new one.
    *guard = None;

    let mut renderer = SceneRenderer::new(width, height)?;
    let _ = renderer.render_frame()?;

    #[cfg(windows)]
    {
        let texture = DxgiFlutterTexture::new(
            engine_handle,
            renderer.shared_handle(),
            width,
            height,
            PixelFormat::BGRA,
        )?;
        let texture_id = texture.id();
        texture.mark_frame_available()?;

        *guard = Some(ViewportSession { renderer, texture });
        Ok(texture_id)
    }

    #[cfg(not(windows))]
    {
        let _ = engine_handle;
        Err(anyhow!("zero-copy DXGI texture viewport is Windows-only"))
    }
}

/// Resizes the active GPU render target and updates Flutter's shared handle.
#[frb(sync)]
pub fn resize_viewport(width: u32, height: u32) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.resize(width, height)?;
    #[cfg(windows)]
    {
        session
            .texture
            .update_handle(session.renderer.shared_handle(), width, height);
    }
    Ok(())
}

/// Rotates the orbit camera around the target point.
#[frb(sync)]
pub fn orbit_camera(delta_x: f32, delta_y: f32) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.orbit(delta_x, delta_y);
    Ok(())
}

/// Pans the orbit camera target along the camera plane.
#[frb(sync)]
pub fn pan_camera(delta_x: f32, delta_y: f32) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.pan(delta_x, delta_y);
    Ok(())
}

/// Zooms the orbit camera toward or away from its target.
#[frb(sync)]
pub fn zoom_camera(scroll_delta: f32) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.zoom(scroll_delta);
    Ok(())
}

/// Restores default orbit camera framing.
#[frb(sync)]
pub fn reset_camera() -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.reset_camera();
    Ok(())
}

/// Renders the next frame, notifies Flutter's compositor, and returns telemetry.
#[frb(sync)]
pub fn tick_viewport_frame() -> Result<ViewportMetricsDto> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let telemetry = session.renderer.render_frame()?;
    #[cfg(windows)]
    {
        session.texture.mark_frame_available()?;
    }
    Ok(telemetry.into())
}

/// Releases native GPU resources and unregisters the Flutter external texture.
#[frb(sync)]
pub fn dispose_viewport() -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    *guard = None;
    Ok(())
}
