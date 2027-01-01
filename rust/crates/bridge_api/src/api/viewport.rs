//! Public `flutter_rust_bridge` v2 API exposed to the Flutter Windows client.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use anyhow::{Result, anyhow};
use flutter_rust_bridge::frb;
use renderer_wgpu::{
    AssemblyReport, CameraMode, CameraPreset, CpuAssetCacheStats, FrameTelemetry, PartMountReport,
    ProjectedHookupPin, ProjectedSlotPin, SceneRenderer, SceneStats, VehicleAssembler,
};
use scs_archive::{ScsVfs, detect_ets2_installation, validate_ets2_directory};
use sii_codec::{AccessorySummary, SiiDocument, SlotHookupPair};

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

/// Quick camera preset mirrored to Dart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportCameraPresetDto {
    Front,
    Rear,
    Left,
    Right,
    Top,
    Isometric,
    Interior,
}

impl From<ViewportCameraPresetDto> for CameraPreset {
    fn from(value: ViewportCameraPresetDto) -> Self {
        match value {
            ViewportCameraPresetDto::Front => CameraPreset::Front,
            ViewportCameraPresetDto::Rear => CameraPreset::Rear,
            ViewportCameraPresetDto::Left => CameraPreset::Left,
            ViewportCameraPresetDto::Right => CameraPreset::Right,
            ViewportCameraPresetDto::Top => CameraPreset::Top,
            ViewportCameraPresetDto::Isometric => CameraPreset::Isometric,
            ViewportCameraPresetDto::Interior => CameraPreset::Interior,
        }
    }
}

/// Exterior vs interior cabin camera mode mirrored to Dart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportCameraModeDto {
    Exterior,
    Interior,
}

impl From<ViewportCameraModeDto> for CameraMode {
    fn from(value: ViewportCameraModeDto) -> Self {
        match value {
            ViewportCameraModeDto::Exterior => CameraMode::Exterior,
            ViewportCameraModeDto::Interior => CameraMode::Interior,
        }
    }
}

impl From<CameraMode> for ViewportCameraModeDto {
    fn from(value: CameraMode) -> Self {
        match value {
            CameraMode::Exterior => ViewportCameraModeDto::Exterior,
            CameraMode::Interior => ViewportCameraModeDto::Interior,
        }
    }
}

/// Scene geometry, locator overlay, and CPU/GPU LRU cache telemetry.
#[derive(Debug, Clone)]
pub struct ViewportSceneStatsDto {
    pub has_loaded_vehicle: bool,
    pub part_count: u32,
    pub draw_call_count: u32,
    pub triangle_count: u32,
    pub locator_count: u32,
    pub show_locators: bool,
    pub camera_mode: ViewportCameraModeDto,
    pub gpu_texture_count: u32,
    pub gpu_texture_bytes: u64,
    pub gpu_texture_budget_bytes: u64,
    pub gpu_mesh_count: u32,
    pub gpu_mesh_bytes: u64,
    pub gpu_mesh_budget_bytes: u64,
    pub gpu_cache_hits: u64,
    pub gpu_cache_misses: u64,
    pub gpu_cache_evictions: u64,
    pub bc_compression_supported: bool,
    pub cpu_cache_bytes: u64,
    pub cpu_cache_hits: u64,
    pub cpu_cache_misses: u64,
    pub cpu_cache_evictions: u64,
    pub hookup_defs_indexed: u32,
}

impl ViewportSceneStatsDto {
    fn from_parts(scene: SceneStats, cpu: CpuAssetCacheStats) -> Self {
        let cpu_hits = cpu
            .pmd
            .hits
            .saturating_add(cpu.pmg.hits)
            .saturating_add(cpu.mat.hits)
            .saturating_add(cpu.tobj.hits)
            .saturating_add(cpu.dds.hits);
        let cpu_misses = cpu
            .pmd
            .misses
            .saturating_add(cpu.pmg.misses)
            .saturating_add(cpu.mat.misses)
            .saturating_add(cpu.tobj.misses)
            .saturating_add(cpu.dds.misses);
        let cpu_evictions = cpu
            .pmd
            .evictions
            .saturating_add(cpu.pmg.evictions)
            .saturating_add(cpu.mat.evictions)
            .saturating_add(cpu.tobj.evictions)
            .saturating_add(cpu.dds.evictions);

        Self {
            has_loaded_vehicle: scene.has_loaded_vehicle,
            part_count: scene.part_count as u32,
            draw_call_count: scene.draw_call_count as u32,
            triangle_count: scene.triangle_count as u32,
            locator_count: scene.locator_count as u32,
            show_locators: scene.show_locators,
            camera_mode: scene.camera_mode.into(),
            gpu_texture_count: scene.gpu_cache.texture_count as u32,
            gpu_texture_bytes: scene.gpu_cache.texture_bytes as u64,
            gpu_texture_budget_bytes: scene.gpu_cache.texture_budget_bytes as u64,
            gpu_mesh_count: scene.gpu_cache.mesh_count as u32,
            gpu_mesh_bytes: scene.gpu_cache.mesh_bytes as u64,
            gpu_mesh_budget_bytes: scene.gpu_cache.mesh_budget_bytes as u64,
            gpu_cache_hits: scene.gpu_cache.hits,
            gpu_cache_misses: scene.gpu_cache.misses,
            gpu_cache_evictions: scene.gpu_cache.evictions,
            bc_compression_supported: scene.gpu_cache.bc_compression_supported,
            cpu_cache_bytes: cpu.total_bytes() as u64,
            cpu_cache_hits: cpu_hits,
            cpu_cache_misses: cpu_misses,
            cpu_cache_evictions: cpu_evictions,
            hookup_defs_indexed: cpu.hookup_defs_indexed as u32,
        }
    }
}

/// Screen-space projected interactive slot pin matching ETS2's service nodes.
#[derive(Debug, Clone)]
pub struct ViewportSlotPinDto {
    pub slot_category: String,
    pub locator_name: String,
    pub u: f32,
    pub v: f32,
    pub depth: f32,
    pub in_front: bool,
    pub is_interior: bool,
    pub mounted_count: u32,
    pub is_stacked: bool,
}

impl From<ProjectedSlotPin> for ViewportSlotPinDto {
    fn from(value: ProjectedSlotPin) -> Self {
        Self {
            slot_category: value.slot_category,
            locator_name: value.locator_name,
            u: value.u,
            v: value.v,
            depth: value.depth,
            in_front: value.in_front,
            is_interior: value.is_interior,
            mounted_count: value.mounted_count as u32,
            is_stacked: value.is_stacked,
        }
    }
}

/// Screen-space projected sub-slot (`slot_0..N`) hookup pin belonging to one layer `unit_id`.
#[derive(Debug, Clone)]
pub struct ViewportHookupPinDto {
    pub owner_unit_id: String,
    pub slot_name: String,
    pub u: f32,
    pub v: f32,
    pub depth: f32,
    pub in_front: bool,
    pub attached_hookup: Option<String>,
}

impl From<ProjectedHookupPin> for ViewportHookupPinDto {
    fn from(value: ProjectedHookupPin) -> Self {
        Self {
            owner_unit_id: value.owner_unit_id,
            slot_name: value.slot_name,
            u: value.u,
            v: value.v,
            depth: value.depth,
            in_front: value.in_front,
            attached_hookup: value.attached_hookup,
        }
    }
}

/// Summary returned after assembling a vehicle from a save file.
#[derive(Debug, Clone)]
pub struct ViewportAssemblyReportDto {
    pub vehicle_id: String,
    pub mounted_parts: u32,
    pub mounted_hookups: u32,
    pub draw_calls: u32,
    pub locator_count: u32,
    pub missing_assets: Vec<String>,
    pub elapsed_ms: f64,
}

impl From<AssemblyReport> for ViewportAssemblyReportDto {
    fn from(value: AssemblyReport) -> Self {
        Self {
            vehicle_id: value.vehicle_id,
            mounted_parts: value.mounted_parts as u32,
            mounted_hookups: value.mounted_hookups as u32,
            draw_calls: value.draw_calls as u32,
            locator_count: value.locator_count as u32,
            missing_assets: value.missing_assets,
            elapsed_ms: value.elapsed_ms,
        }
    }
}

/// Summary returned after incrementally mounting or replacing an accessory.
#[derive(Debug, Clone)]
pub struct ViewportPartMountReportDto {
    pub part_id: String,
    pub slot_category: String,
    pub draw_calls_added: u32,
    pub hookups_mounted: u32,
    pub elapsed_ms: f64,
}

impl From<PartMountReport> for ViewportPartMountReportDto {
    fn from(value: PartMountReport) -> Self {
        Self {
            part_id: value.part_id,
            slot_category: value.slot_category,
            draw_calls_added: value.draw_calls_added as u32,
            hookups_mounted: value.hookups_mounted as u32,
            elapsed_ms: value.elapsed_ms,
        }
    }
}

/// One `slot_name -> slot_hookup` attachment pair for live viewport preview.
#[derive(Debug, Clone)]
pub struct ViewportHookupInputDto {
    pub slot_name: String,
    pub slot_hookup: String,
}

/// Accessory descriptor passed from Flutter for live `<50ms` viewport mount/replace.
#[derive(Debug, Clone)]
pub struct ViewportAccessoryInputDto {
    pub unit_id: String,
    pub slot_category: String,
    pub data_path: String,
    pub is_interior: bool,
    pub paint_color: Option<Vec<f32>>,
    pub slots: Vec<ViewportHookupInputDto>,
}

/// Live `eut2.truckpaint` color/mask update request.
#[derive(Debug, Clone)]
pub struct ViewportPaintUpdateDto {
    pub paint_data_path: Option<String>,
    pub base_color: Option<Vec<f32>>,
    pub flip_color: Option<Vec<f32>>,
    pub flake_color: Option<Vec<f32>>,
    pub mask_r_color: Option<Vec<f32>>,
    pub mask_g_color: Option<Vec<f32>>,
    pub mask_b_color: Option<Vec<f32>>,
}

struct ViewportSession {
    renderer: SceneRenderer,
    assembler: VehicleAssembler,
    vfs: Option<ScsVfs>,
    #[cfg(windows)]
    texture: DxgiFlutterTexture,
}

static VIEWPORT_SESSION: OnceLock<Mutex<Option<ViewportSession>>> = OnceLock::new();

fn session_mutex() -> &'static Mutex<Option<ViewportSession>> {
    VIEWPORT_SESSION.get_or_init(|| Mutex::new(None))
}

fn parse_rgb_opt(rgb: Option<&[f32]>, field_name: &str) -> Result<Option<[f32; 3]>> {
    match rgb {
        None => Ok(None),
        Some(slice) if slice.len() == 3 => Ok(Some([slice[0], slice[1], slice[2]])),
        Some(slice) => Err(anyhow!(
            "{field_name} must contain exactly 3 floats, got {}",
            slice.len()
        )),
    }
}

fn to_accessory_summary(input: ViewportAccessoryInputDto) -> Result<AccessorySummary> {
    let paint_color = parse_rgb_opt(input.paint_color.as_deref(), "paint_color")?;
    let slots = input
        .slots
        .into_iter()
        .enumerate()
        .map(|(index, pair)| SlotHookupPair {
            index,
            slot_name: pair.slot_name,
            slot_hookup: pair.slot_hookup,
        })
        .collect();

    Ok(AccessorySummary {
        accessory_index: 0,
        unit_id: input.unit_id,
        unit_type: "vehicle_addon_accessory".to_string(),
        slot_category: input.slot_category,
        data_path: input.data_path,
        is_interior: input.is_interior,
        stack_index: 0,
        stack_count: 1,
        paint_color,
        paint_color_raw: None,
        refund: None,
        slots,
        base_color: None,
        flip_color: None,
        flake_color: None,
        mask_r_color: None,
        mask_g_color: None,
        mask_b_color: None,
        offset: None,
    })
}

fn open_lazy_vfs(ets2_dir: Option<String>, mods_dir: Option<String>) -> Result<ScsVfs> {
    let mods_path = mods_dir.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    let installation = match ets2_dir.filter(|s| !s.trim().is_empty()) {
        Some(dir) => {
            let dir_path = PathBuf::from(dir);
            validate_ets2_directory(&dir_path, mods_path.as_deref(), "manual")?
        }
        None => {
            let mut detected = detect_ets2_installation()?;
            if let Some(mods) = mods_path {
                detected = validate_ets2_directory(
                    &detected.install_dir,
                    Some(&mods),
                    &detected.detected_via,
                )?;
            }
            detected
        }
    };
    Ok(ScsVfs::from_installation_lazy(&installation))
}

fn ensure_session_vfs(
    session: &mut ViewportSession,
    ets2_dir: Option<String>,
    mods_dir: Option<String>,
) -> Result<&mut ScsVfs> {
    if ets2_dir.is_some() || mods_dir.is_some() || session.vfs.is_none() {
        session.vfs = Some(open_lazy_vfs(ets2_dir, mods_dir)?);
    }
    session
        .vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))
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

        *guard = Some(ViewportSession {
            renderer,
            assembler: VehicleAssembler::new(),
            vfs: None,
            texture,
        });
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

/// Jumps the viewport camera to a named preset (`front`, `rear`, `left`, `right`, `top`, `isometric`, `interior`).
#[frb(sync)]
pub fn set_camera_preset(preset: ViewportCameraPresetDto) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.set_camera_preset(preset.into());
    Ok(())
}

/// Switches between exterior orbit inspection and interior cabin camera mode.
#[frb(sync)]
pub fn set_camera_mode(mode: ViewportCameraModeDto) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.set_camera_mode(mode.into());
    Ok(())
}

/// Enables or disables the 3D locator gizmo overlay.
#[frb(sync)]
pub fn set_show_locators(show: bool) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.renderer.set_show_locators(show);
    Ok(())
}

/// Returns current scene geometry, locator overlay, and CPU/GPU LRU cache telemetry.
#[frb(sync)]
pub fn get_viewport_scene_stats() -> Result<ViewportSceneStatsDto> {
    let guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_ref()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let scene = session.renderer.scene_stats();
    let cpu = session.assembler.cpu_cache_stats();
    Ok(ViewportSceneStatsDto::from_parts(scene, cpu))
}

/// Mounts the lazy ETS2 archive VFS for 3D model/material loading and returns mounted archive count.
#[frb(sync)]
pub fn configure_viewport_assets(
    ets2_dir: Option<String>,
    mods_dir: Option<String>,
) -> Result<u32> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let vfs = open_lazy_vfs(ets2_dir, mods_dir)?;
    let count = vfs.lazy_mount_count() as u32;
    session.vfs = Some(vfs);
    Ok(count)
}

/// Reads a save file (read-only), selects `vehicle_unit_id` (or active truck), and assembles it in 3D.
#[frb(sync)]
pub fn load_vehicle_from_save(
    game_sii_path: String,
    vehicle_unit_id: Option<String>,
    ets2_dir: Option<String>,
    mods_dir: Option<String>,
) -> Result<ViewportAssemblyReportDto> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let doc = SiiDocument::open_file(PathBuf::from(&game_sii_path))?;
    let garage = doc.extract_garage()?;

    let target_id = vehicle_unit_id
        .filter(|id| !id.trim().is_empty())
        .or_else(|| garage.assigned_truck_id.clone())
        .or_else(|| garage.my_truck_id.clone());

    let vehicle = target_id
        .as_deref()
        .and_then(|id| {
            garage
                .trucks
                .iter()
                .chain(garage.trailers.iter())
                .find(|v| v.unit_id == id)
        })
        .or_else(|| garage.trucks.first())
        .or_else(|| garage.trailers.first())
        .ok_or_else(|| anyhow!("no trucks or trailers found in save file"))?;

    let _ = ensure_session_vfs(session, ets2_dir, mods_dir)?;
    let vfs = session
        .vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))?;

    let report = session
        .assembler
        .assemble_vehicle(&mut session.renderer, vfs, vehicle)?;

    let _ = session.renderer.render_frame()?;
    #[cfg(windows)]
    {
        session.texture.mark_frame_available()?;
    }

    Ok(report.into())
}

/// Incrementally mounts an accessory (including cross-truck/hybrid parts and hookups) into the live scene.
#[frb(sync)]
pub fn mount_viewport_accessory(
    accessory: ViewportAccessoryInputDto,
) -> Result<ViewportPartMountReportDto> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let summary = to_accessory_summary(accessory)?;
    let _ = ensure_session_vfs(session, None, None)?;
    let vfs = session
        .vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))?;

    let report = session
        .assembler
        .mount_accessory(&mut session.renderer, vfs, &summary)?;
    Ok(report.into())
}

/// Incrementally replaces `old_unit_id` with `new_accessory` in the live scene.
#[frb(sync)]
pub fn replace_viewport_accessory(
    old_unit_id: String,
    new_accessory: ViewportAccessoryInputDto,
) -> Result<ViewportPartMountReportDto> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let summary = to_accessory_summary(new_accessory)?;
    let _ = ensure_session_vfs(session, None, None)?;
    let vfs = session
        .vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))?;

    let report = session.assembler.replace_accessory(
        &mut session.renderer,
        vfs,
        &old_unit_id,
        &summary,
    )?;
    Ok(report.into())
}

/// Removes all draw items belonging to `unit_id` from the live scene and returns removed draw call count.
#[frb(sync)]
pub fn remove_viewport_accessory(unit_id: String) -> Result<u32> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let removed = session
        .assembler
        .remove_accessory(&mut session.renderer, &unit_id);
    Ok(removed as u32)
}

/// Updates `eut2.truckpaint` colors and optional company/mask paint job in-place.
#[frb(sync)]
pub fn update_viewport_paint(request: ViewportPaintUpdateDto) -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let base_color = parse_rgb_opt(request.base_color.as_deref(), "base_color")?;
    let flip_color = parse_rgb_opt(request.flip_color.as_deref(), "flip_color")?;
    let flake_color = parse_rgb_opt(request.flake_color.as_deref(), "flake_color")?;
    let mask_r_color = parse_rgb_opt(request.mask_r_color.as_deref(), "mask_r_color")?;
    let mask_g_color = parse_rgb_opt(request.mask_g_color.as_deref(), "mask_g_color")?;
    let mask_b_color = parse_rgb_opt(request.mask_b_color.as_deref(), "mask_b_color")?;

    let _ = ensure_session_vfs(session, None, None)?;
    let vfs = session
        .vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))?;

    session.assembler.update_paint(
        &mut session.renderer,
        vfs,
        request.paint_data_path.as_deref(),
        base_color,
        flip_color,
        flake_color,
        mask_r_color,
        mask_g_color,
        mask_b_color,
    )?;
    Ok(())
}

/// Updates accessory-level `paint_color` tint on a mounted part and returns updated draw item count.
#[frb(sync)]
pub fn update_viewport_accessory_tint(
    unit_id: String,
    paint_color: Option<Vec<f32>>,
) -> Result<u32> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    let tint = parse_rgb_opt(paint_color.as_deref(), "paint_color")?;
    let updated = session
        .assembler
        .update_accessory_tint(&mut session.renderer, &unit_id, tint);
    Ok(updated as u32)
}

/// Clears the loaded ETS2 vehicle back to the fallback procedural silhouette.
#[frb(sync)]
pub fn clear_viewport_scene() -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.assembler.clear_locators();
    session.renderer.clear_scene();
    Ok(())
}

/// Flushes CPU and GPU LRU asset caches and evicts lazily opened archive handles.
#[frb(sync)]
pub fn clear_viewport_caches() -> Result<()> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    session.assembler.cache.clear();
    session.renderer.clear_gpu_caches();
    if let Some(vfs) = session.vfs.as_mut() {
        vfs.evict_lazy_archives();
    }
    Ok(())
}

/// Returns screen-space projected interactive slot pins for the active camera mode.
#[frb(sync)]
pub fn get_projected_slot_pins() -> Result<Vec<ViewportSlotPinDto>> {
    let guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_ref()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;

    Ok(session
        .assembler
        .projected_slot_pins(&session.renderer)
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Returns screen-space projected `slot_0..N` hookup pins strictly for one mounted layer `unit_id`.
#[frb(sync)]
pub fn get_projected_hookup_pins(unit_id: String) -> Result<Vec<ViewportHookupPinDto>> {
    let mut guard = session_mutex()
        .lock()
        .map_err(|_| anyhow!("viewport state lock poisoned"))?;
    let session = guard
        .as_mut()
        .ok_or_else(|| anyhow!("viewport is not initialized"))?;
    let _ = ensure_session_vfs(session, None, None)?;
    let ViewportSession {
        renderer,
        assembler,
        vfs,
        ..
    } = session;
    let vfs = vfs
        .as_mut()
        .ok_or_else(|| anyhow!("ETS2 asset VFS is not configured"))?;

    Ok(assembler
        .projected_hookup_pins(renderer, vfs, &unit_id)
        .into_iter()
        .map(Into::into)
        .collect())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rgb_triplets_and_rejects_invalid_lengths() {
        assert_eq!(parse_rgb_opt(None, "base_color").unwrap(), None);
        assert_eq!(
            parse_rgb_opt(Some(&[0.1, 0.2, 0.3]), "base_color").unwrap(),
            Some([0.1, 0.2, 0.3])
        );
        assert!(parse_rgb_opt(Some(&[0.1, 0.2]), "base_color").is_err());
    }

    #[test]
    #[ignore = "live ETS2 quicksave copy + community_snippets 3D QA benchmark; run with --ignored --nocapture"]
    fn live_ets2_qa_verification_renders_screenshot_and_measures_metrics() {
        let install = detect_ets2_installation().expect("detect ETS2 installation");
        let mut vfs = ScsVfs::from_installation_lazy(&install);

        let docs = sii_codec::default_ets2_documents_dir().expect("ETS2 docs dir");
        let src_game = docs
            .join("profiles")
            .join("2F4149524C494E45532F2F")
            .join("save")
            .join("quicksave")
            .join("game.sii");
        assert!(src_game.is_file(), "live quicksave/game.sii missing");

        let temp = tempfile::tempdir().expect("tempdir");
        let copy_game = temp.path().join("game.sii");
        std::fs::copy(&src_game, &copy_game).expect("copy quicksave to temp");

        let mut doc = SiiDocument::open_file(&copy_game).expect("open save copy");
        let garage = doc.extract_garage().expect("extract garage");
        let target_id = garage
            .assigned_truck_id
            .clone()
            .unwrap_or_else(|| garage.trucks[0].unit_id.clone());

        let snippet_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.project_docs/samples/community_snippets.sii");
        let snippet_text = std::fs::read_to_string(&snippet_path).expect("read snippets");
        let import_res = doc
            .import_snippet(&target_id, &snippet_text)
            .expect("import community snippets");
        assert_eq!(import_res.imported_unit_ids.len(), 8);

        let garage_after = doc.extract_garage().expect("extract updated garage");
        let truck = garage_after
            .trucks
            .iter()
            .find(|t| t.unit_id == target_id)
            .expect("find target truck");

        let mut renderer = SceneRenderer::new(1280, 720).expect("init DX12 SceneRenderer");
        let mut assembler = VehicleAssembler::new();
        let report = assembler
            .assemble_vehicle(&mut renderer, &mut vfs, truck)
            .expect("assemble live truck");

        // Warm up and measure 60 rendered frames (zero-copy DX12 path).
        let mut last_telemetry = renderer.render_frame().expect("warmup frame");
        let bench_start = std::time::Instant::now();
        for _ in 0..60 {
            last_telemetry = renderer.render_frame().expect("render frame");
        }
        let bench_ms = bench_start.elapsed().as_secs_f64() * 1000.0;
        let avg_frame_ms = bench_ms / 60.0;
        let measured_fps = 1000.0 / avg_frame_ms.max(0.001);

        // Verify <50ms cached cross-truck swap (DAF b_grill + hookups).
        let daf_bgrill = truck
            .accessories
            .iter()
            .find(|a| a.data_path.contains("daf.xf_euro6") && a.slot_category == "b_grill")
            .expect("DAF b_grill present");
        let swap_report = assembler
            .replace_accessory(&mut renderer, &mut vfs, &daf_bgrill.unit_id, daf_bgrill)
            .expect("cached DAF b_grill replace");
        assert!(
            swap_report.elapsed_ms < 50.0,
            "expected <50ms swap, got {:.2}ms",
            swap_report.elapsed_ms
        );

        // Verify camera presets, interior mode, locator overlay, and paint update.
        renderer.set_camera_preset(CameraPreset::Front);
        let _ = renderer.render_frame().expect("front frame");
        renderer.set_camera_mode(CameraMode::Interior);
        let _ = renderer.render_frame().expect("interior frame");
        renderer.set_show_locators(true);
        let _ = renderer.render_frame().expect("locators frame");
        renderer.set_show_locators(false);
        renderer.set_camera_preset(CameraPreset::Isometric);
        let _ = renderer.render_frame().expect("isometric frame");

        // Write verification PNG screenshot.
        let out_png = std::env::var("ETS2_PHASE3_OUT_PNG")
            .map(PathBuf::from)
            .unwrap_or_else(|_| temp.path().join("phase3_live_truck.png"));
        if let Some(parent) = out_png.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        renderer
            .render_to_png(&out_png)
            .expect("render verification PNG");
        let png_bytes = std::fs::metadata(&out_png).expect("png metadata").len();
        assert!(png_bytes > 2000);

        let stats = ViewportSceneStatsDto::from_parts(
            renderer.scene_stats(),
            assembler.cpu_cache_stats(),
        );

        println!("QA_TRUCK_ID={}", report.vehicle_id);
        println!(
            "QA_ASSEMBLY parts={} hookups={} draw_calls={} triangles={} locators={} missing={} cold_ms={:.2}",
            report.mounted_parts,
            report.mounted_hookups,
            stats.draw_call_count,
            stats.triangle_count,
            stats.locator_count,
            report.missing_assets.len(),
            report.elapsed_ms
        );
        println!(
            "QA_SWAP daf_bgrill_ms={:.2} draw_calls_added={} hookups={}",
            swap_report.elapsed_ms, swap_report.draw_calls_added, swap_report.hookups_mounted
        );
        println!(
            "QA_PERF adapter=\"{}\" backend={} 60f_avg_ms={:.2} measured_fps={:.1} hud_fps={:.1}",
            last_telemetry.adapter_name,
            last_telemetry.backend_name,
            avg_frame_ms,
            measured_fps,
            last_telemetry.fps
        );
        println!(
            "QA_CACHE gpu_tex={} ({:.2} MB) gpu_mesh={} ({:.2} MB) bc_supported={} cpu_cache={:.2} MB gpu_hits={} gpu_misses={} cpu_hits={} cpu_misses={}",
            stats.gpu_texture_count,
            stats.gpu_texture_bytes as f64 / (1024.0 * 1024.0),
            stats.gpu_mesh_count,
            stats.gpu_mesh_bytes as f64 / (1024.0 * 1024.0),
            stats.bc_compression_supported,
            stats.cpu_cache_bytes as f64 / (1024.0 * 1024.0),
            stats.gpu_cache_hits,
            stats.gpu_cache_misses,
            stats.cpu_cache_hits,
            stats.cpu_cache_misses
        );
        println!("QA_PNG path={} bytes={}", out_png.display(), png_bytes);
    }
}
