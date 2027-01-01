//! Hierarchical SCS 3D vehicle assembly engine.
//!
//! Resolves `sii_codec::VehicleSummary` accessories through `scs_archive::ScsVfs`
//! and `scs_model` (`.pmd`/`.pmg`/`.mat`/`.tobj`/`.dds`), binds parts to `.pmg`
//! locator transforms (`Mat4::from_scale_rotation_translation`), supports stacked
//! duplicate slots (`2x b_grill`, `2x r_grill`, `2x sunshld`), chained
//! `slot_name[]`/`slot_hookup[]` mounts (`smalllight7`, `bibendum`, `light2`, etc.),
//! cross-truck hybrid parts, interior cabin models, and `<50ms` incremental updates.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, Vec3};
use scs_archive::{ScsVfs, normalize_scs_path};
use scs_model::cache::{AssetCacheStats, LruAssetCache};
use scs_model::dds::GpuTextureData;
use scs_model::mat::{ScsMaterial, resolve_vfs_path};
use scs_model::pmd::PmdModel;
use scs_model::pmg::{PmgModel, PmgPiece};
use scs_model::tobj::TobjAsset;
use sii_codec::{AccessorySummary, VehicleSummary, parse_sii_float, parse_sii_rgb};

use crate::camera::CameraMode;
use crate::error::RendererError;
use crate::gpu_assets::{
    GpuTexture, MeshVertex, TruckpaintParams, build_material_uniform_ex, is_clamp_address,
};
use crate::renderer::{PartVisibility, SceneDrawItem, SceneRenderer};

/// Screen-space projected interactive slot pin matching ETS2's in-game service nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectedSlotPin {
    pub slot_category: String,
    pub locator_name: String,
    pub u: f32,
    pub v: f32,
    pub depth: f32,
    pub in_front: bool,
    pub is_interior: bool,
    pub mounted_count: usize,
    pub is_stacked: bool,
}

/// Screen-space projected sub-slot (`slot_0..N`) hookup pin belonging strictly to one layer `unit_id`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectedHookupPin {
    pub owner_unit_id: String,
    pub slot_name: String,
    pub u: f32,
    pub v: f32,
    pub depth: f32,
    pub in_front: bool,
    pub attached_hookup: Option<String>,
}

#[derive(Debug, Clone)]
struct RecordedLocator {
    name: String,
    world_transform: Mat4,
    is_interior: bool,
}

#[derive(Debug, Clone)]
struct MountedPartMeta {
    pmd_path: String,
    world_transform: Mat4,
    attached_hookups: HashMap<String, String>,
}

fn is_preview_unit_id(unit_id: &str) -> bool {
    unit_id.starts_with("__tryon_preview__")
}

fn is_hookup_slot_locator(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_prefix("slot_")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

const CPU_PMD_BUDGET_BYTES: usize = 8 * 1024 * 1024;
const CPU_PMG_BUDGET_BYTES: usize = 48 * 1024 * 1024;
const CPU_MAT_BUDGET_BYTES: usize = 8 * 1024 * 1024;
const CPU_TOBJ_BUDGET_BYTES: usize = 4 * 1024 * 1024;
const CPU_DDS_BUDGET_BYTES: usize = 16 * 1024 * 1024;

/// Parsed model/material metadata extracted from a vehicle or accessory `.sii` definition.
#[derive(Debug, Clone, Default)]
pub struct AccessoryDefMeta {
    pub exterior_model: Option<String>,
    pub detail_model: Option<String>,
    pub interior_model: Option<String>,
    pub animated_model: Option<String>,
    pub model: Option<String>,
    pub variant: Option<String>,
    pub look: Option<String>,
    pub paint: Option<TruckpaintParams>,
}

/// Summary report returned after assembling a full vehicle into [`SceneRenderer`].
#[derive(Debug, Clone)]
pub struct AssemblyReport {
    pub vehicle_id: String,
    pub mounted_parts: usize,
    pub mounted_hookups: usize,
    pub draw_calls: usize,
    pub locator_count: usize,
    pub missing_assets: Vec<String>,
    pub elapsed_ms: f64,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
}

/// Summary report returned after an incremental add/replace part operation.
#[derive(Debug, Clone)]
pub struct PartMountReport {
    pub part_id: String,
    pub slot_category: String,
    pub draw_calls_added: usize,
    pub hookups_mounted: usize,
    pub elapsed_ms: f64,
}

/// Combined CPU-side LRU cache telemetry for parsed SCS model assets.
#[derive(Debug, Clone, Default)]
pub struct CpuAssetCacheStats {
    pub pmd: AssetCacheStats,
    pub pmg: AssetCacheStats,
    pub mat: AssetCacheStats,
    pub tobj: AssetCacheStats,
    pub dds: AssetCacheStats,
    pub hookup_defs_indexed: usize,
    pub accessory_defs_cached: usize,
}

impl CpuAssetCacheStats {
    pub fn total_bytes(&self) -> usize {
        self.pmd
            .current_bytes
            .saturating_add(self.pmg.current_bytes)
            .saturating_add(self.mat.current_bytes)
            .saturating_add(self.tobj.current_bytes)
            .saturating_add(self.dds.current_bytes)
    }
}

/// Budgeted CPU-side LRU caches for `.pmd`, `.pmg`, `.mat`, `.tobj`, `.dds`, and `.sii` defs.
pub struct ScsAssetCache {
    pub pmds: LruAssetCache<PmdModel>,
    pub pmgs: LruAssetCache<PmgModel>,
    pub mats: LruAssetCache<ScsMaterial>,
    pub tobjs: LruAssetCache<TobjAsset>,
    pub dds_files: LruAssetCache<GpuTextureData>,
    accessory_defs: HashMap<String, AccessoryDefMeta>,
    hookup_models: HashMap<String, AccessoryDefMeta>,
    hookups_loaded: bool,
}

impl Default for ScsAssetCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ScsAssetCache {
    pub fn new() -> Self {
        Self {
            pmds: LruAssetCache::new(CPU_PMD_BUDGET_BYTES),
            pmgs: LruAssetCache::new(CPU_PMG_BUDGET_BYTES),
            mats: LruAssetCache::new(CPU_MAT_BUDGET_BYTES),
            tobjs: LruAssetCache::new(CPU_TOBJ_BUDGET_BYTES),
            dds_files: LruAssetCache::new(CPU_DDS_BUDGET_BYTES),
            accessory_defs: HashMap::new(),
            hookup_models: HashMap::new(),
            hookups_loaded: false,
        }
    }

    /// Clears all CPU-side parsed asset caches.
    pub fn clear(&mut self) {
        self.pmds.clear();
        self.pmgs.clear();
        self.mats.clear();
        self.tobjs.clear();
        self.dds_files.clear();
        self.accessory_defs.clear();
    }

    /// Returns a snapshot of all CPU LRU cache metrics.
    pub fn stats(&self) -> CpuAssetCacheStats {
        CpuAssetCacheStats {
            pmd: self.pmds.stats(),
            pmg: self.pmgs.stats(),
            mat: self.mats.stats(),
            tobj: self.tobjs.stats(),
            dds: self.dds_files.stats(),
            hookup_defs_indexed: self.hookup_models.len(),
            accessory_defs_cached: self.accessory_defs.len(),
        }
    }

    pub fn load_pmd(
        &mut self,
        vfs: &mut ScsVfs,
        path: &str,
    ) -> Result<Option<Arc<PmdModel>>, RendererError> {
        let key = normalize_scs_path(path);
        if let Some(cached) = self.pmds.get(&key) {
            return Ok(Some(cached));
        }
        let Some(bytes) = vfs.read_file(&key)? else {
            return Ok(None);
        };
        let parsed = Arc::new(PmdModel::parse(&bytes)?);
        let approx_bytes = bytes.len().max(256);
        self.pmds.insert(key, Arc::clone(&parsed), approx_bytes);
        Ok(Some(parsed))
    }

    pub fn load_pmg(
        &mut self,
        vfs: &mut ScsVfs,
        path: &str,
    ) -> Result<Option<Arc<PmgModel>>, RendererError> {
        let key = normalize_scs_path(path);
        if let Some(cached) = self.pmgs.get(&key) {
            return Ok(Some(cached));
        }
        let Some(bytes) = vfs.read_file(&key)? else {
            return Ok(None);
        };
        let parsed = Arc::new(PmgModel::parse(&bytes)?);
        let approx_bytes = bytes.len().max(512);
        self.pmgs.insert(key, Arc::clone(&parsed), approx_bytes);
        Ok(Some(parsed))
    }

    pub fn load_mat(
        &mut self,
        vfs: &mut ScsVfs,
        path: &str,
    ) -> Result<Option<Arc<ScsMaterial>>, RendererError> {
        let key = normalize_scs_path(path);
        if let Some(cached) = self.mats.get(&key) {
            return Ok(Some(cached));
        }
        let Some(bytes) = vfs.read_file(&key)? else {
            return Ok(None);
        };
        let parsed = Arc::new(ScsMaterial::parse_bytes(&bytes)?);
        let approx_bytes = bytes.len().max(256);
        self.mats.insert(key, Arc::clone(&parsed), approx_bytes);
        Ok(Some(parsed))
    }

    pub fn load_tobj(
        &mut self,
        vfs: &mut ScsVfs,
        path: &str,
    ) -> Result<Option<Arc<TobjAsset>>, RendererError> {
        let key = normalize_scs_path(path);
        if let Some(cached) = self.tobjs.get(&key) {
            return Ok(Some(cached));
        }
        let Some(bytes) = vfs.read_file(&key)? else {
            return Ok(None);
        };
        let parsed = Arc::new(TobjAsset::parse(&bytes)?);
        let approx_bytes = bytes.len().max(128);
        self.tobjs.insert(key, Arc::clone(&parsed), approx_bytes);
        Ok(Some(parsed))
    }

    pub fn load_dds(
        &mut self,
        vfs: &mut ScsVfs,
        path: &str,
        srgb: bool,
    ) -> Result<Option<Arc<GpuTextureData>>, RendererError> {
        let norm = normalize_scs_path(path);
        let key = if srgb {
            format!("{norm}#srgb")
        } else {
            format!("{norm}#lin")
        };
        if let Some(cached) = self.dds_files.get(&key) {
            return Ok(Some(cached));
        }
        let Some(bytes) = vfs.read_file(&norm)? else {
            return Ok(None);
        };
        let parsed = Arc::new(GpuTextureData::parse_dds_with_srgb(&bytes, srgb)?);
        let size_bytes = parsed.total_byte_size().max(256);
        self.dds_files.insert(key, Arc::clone(&parsed), size_bytes);
        Ok(Some(parsed))
    }

    /// Loads and caches model/variant/look/paint metadata from an accessory `.sii` file.
    pub fn load_accessory_def(
        &mut self,
        vfs: &mut ScsVfs,
        data_path: &str,
    ) -> Result<Option<AccessoryDefMeta>, RendererError> {
        let key = normalize_scs_path(data_path);
        if let Some(cached) = self.accessory_defs.get(&key) {
            return Ok(Some(cached.clone()));
        }
        let Some(bytes) = vfs.read_file(&key)? else {
            return Ok(None);
        };
        let text = match sii_codec::decode_sii_to_text(&bytes) {
            Ok(t) => t,
            Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
        };
        let expanded = expand_sii_includes(&text, &key, vfs, 0, &mut HashSet::new());
        let meta = parse_accessory_def_meta(&expanded);
        self.accessory_defs.insert(key, meta.clone());
        Ok(Some(meta))
    }

    /// Lazily indexes `def/vehicle/addon_hookups/*.sii` and `addon_hookup_storage*.sii`
    /// so `slot_hookup[]` names like `smalllight7.addon_hookup` resolve in O(1).
    pub fn resolve_hookup(
        &mut self,
        vfs: &mut ScsVfs,
        hookup_name: &str,
    ) -> Option<AccessoryDefMeta> {
        if !self.hookups_loaded {
            self.index_addon_hookups(vfs);
            self.hookups_loaded = true;
        }
        let key = hookup_name.trim().trim_matches('"').to_ascii_lowercase();
        self.hookup_models.get(&key).cloned()
    }

    fn index_addon_hookups(&mut self, vfs: &mut ScsVfs) {
        let mut candidate_files = Vec::new();
        if let Ok(dir) = vfs.list_dir("def/vehicle") {
            for f in dir.files {
                let lower = f.to_ascii_lowercase();
                if lower.starts_with("addon_hookup_storage") && lower.ends_with(".sii") {
                    candidate_files.push(format!("def/vehicle/{f}"));
                }
            }
        }
        if let Ok(dir) = vfs.list_dir("def/vehicle/addon_hookups") {
            for f in dir.files {
                let lower = f.to_ascii_lowercase();
                if lower.ends_with(".sii") || lower.ends_with(".sui") {
                    candidate_files.push(format!("def/vehicle/addon_hookups/{f}"));
                }
            }
        }

        for path in candidate_files {
            if let Ok(Some(bytes)) = vfs.read_file(&path) {
                let text = match sii_codec::decode_sii_to_text(&bytes) {
                    Ok(t) => t,
                    Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
                };
                let expanded = expand_sii_includes(&text, &path, vfs, 0, &mut HashSet::new());
                parse_hookup_units_into(&expanded, &mut self.hookup_models);
            }
        }
    }
}

/// Stateful hierarchical assembler bridging [`VehicleSummary`], [`ScsVfs`], and [`SceneRenderer`].
pub struct VehicleAssembler {
    pub cache: ScsAssetCache,
    locators: HashMap<String, Vec<Mat4>>,
    interior_locators: HashMap<String, Vec<Mat4>>,
    recorded_locators: Vec<RecordedLocator>,
    all_locator_transforms: Vec<Mat4>,
    mounted_slot_counts: HashMap<String, usize>,
    part_slot_categories: HashMap<String, String>,
    mounted_parts: HashMap<String, MountedPartMeta>,
    active_paint: TruckpaintParams,
    bbox_min: Vec3,
    bbox_max: Vec3,
    interior_bbox_min: Vec3,
    interior_bbox_max: Vec3,
    interior_origin: Mat4,
    vehicle_id: String,
}

impl Default for VehicleAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl VehicleAssembler {
    pub fn new() -> Self {
        Self {
            cache: ScsAssetCache::new(),
            locators: HashMap::new(),
            interior_locators: HashMap::new(),
            recorded_locators: Vec::new(),
            all_locator_transforms: Vec::new(),
            mounted_slot_counts: HashMap::new(),
            part_slot_categories: HashMap::new(),
            mounted_parts: HashMap::new(),
            active_paint: TruckpaintParams::default(),
            bbox_min: Vec3::splat(f32::INFINITY),
            bbox_max: Vec3::splat(f32::NEG_INFINITY),
            interior_bbox_min: Vec3::splat(f32::INFINITY),
            interior_bbox_max: Vec3::splat(f32::NEG_INFINITY),
            interior_origin: Mat4::IDENTITY,
            vehicle_id: String::new(),
        }
    }

    /// Projects meaningful vehicle slot locators into normalized `[0, 1]` screen coordinates
    /// for interactive ETS2-service-style circular pins on top of the live 3D viewport.
    pub fn projected_slot_pins(&self, renderer: &SceneRenderer) -> Vec<ProjectedSlotPin> {
        let mode = renderer.camera_mode();
        let want_interior = mode == CameraMode::Interior;
        let view_proj = renderer.view_proj_matrix();
        let mut seen_slots = HashSet::new();
        let mut pins = Vec::new();

        for loc in &self.recorded_locators {
            if loc.is_interior != want_interior {
                continue;
            }
            let Some(slot_category) = classify_pin_slot_category(&loc.name, want_interior) else {
                continue;
            };
            let world_pos = loc.world_transform.transform_point3(Vec3::ZERO);
            let clip = view_proj * world_pos.extend(1.0);
            let in_front = clip.w > 0.001;
            if !in_front {
                continue;
            }
            let ndc = clip.truncate() / clip.w;
            let u = (ndc.x + 1.0) * 0.5;
            let v = (1.0 - ndc.y) * 0.5;
            let depth = ndc.z;

            if !(0.0..=1.0).contains(&depth)
                || !(-0.02..=1.02).contains(&u)
                || !(-0.02..=1.02).contains(&v)
            {
                continue;
            }
            if !seen_slots.insert(slot_category.clone()) {
                continue;
            }

            let mounted_count = self
                .mounted_slot_counts
                .get(&slot_category)
                .copied()
                .unwrap_or(0);
            pins.push(ProjectedSlotPin {
                slot_category,
                locator_name: loc.name.clone(),
                u,
                v,
                depth,
                in_front,
                is_interior: loc.is_interior,
                mounted_count,
                is_stacked: mounted_count > 1,
            });
        }

        // Draw farthest pins first so nearer pins sit on top cleanly.
        pins.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        pins
    }

    /// Projects ONLY the selected layer `unit_id`'s own `slot_0..N` hookup locators
    /// into normalized `[0, 1]` screen coordinates.
    pub fn projected_hookup_pins(
        &mut self,
        renderer: &SceneRenderer,
        vfs: &mut ScsVfs,
        unit_id: &str,
    ) -> Vec<ProjectedHookupPin> {
        let Some(meta) = self.mounted_parts.get(unit_id).cloned() else {
            return Vec::new();
        };
        let pmg_path = replace_extension(&meta.pmd_path, "pmg");
        let Ok(Some(pmg)) = self.cache.load_pmg(vfs, &pmg_path) else {
            return Vec::new();
        };

        let view_proj = renderer.view_proj_matrix();
        let mut seen = HashSet::new();
        let mut pins = Vec::new();

        for loc in &pmg.locators {
            let lower_name = loc.name.to_ascii_lowercase();
            if !is_hookup_slot_locator(&lower_name) || !seen.insert(lower_name.clone()) {
                continue;
            }
            let local = Mat4::from_scale_rotation_translation(
                Vec3::splat(loc.scale.max(0.001)),
                loc.rotation,
                loc.position,
            );
            let world = meta.world_transform * local;
            let world_pos = world.transform_point3(Vec3::ZERO);
            let clip = view_proj * world_pos.extend(1.0);
            if clip.w <= 0.001 {
                continue;
            }
            let ndc = clip.truncate() / clip.w;
            let u = (ndc.x + 1.0) * 0.5;
            let v = (1.0 - ndc.y) * 0.5;
            let depth = ndc.z;
            if !(0.0..=1.0).contains(&depth)
                || !(-0.02..=1.02).contains(&u)
                || !(-0.02..=1.02).contains(&v)
            {
                continue;
            }
            let attached_hookup = meta.attached_hookups.get(&lower_name).cloned();
            pins.push(ProjectedHookupPin {
                owner_unit_id: unit_id.to_owned(),
                slot_name: lower_name,
                u,
                v,
                depth,
                in_front: true,
                attached_hookup,
            });
        }

        pins.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        pins
    }

    /// Returns the currently active [`TruckpaintParams`].
    pub fn active_paint(&self) -> &TruckpaintParams {
        &self.active_paint
    }

    /// Returns the accumulated world-space locator map (`slot_name -> transforms`).
    pub fn locators(&self) -> &HashMap<String, Vec<Mat4>> {
        &self.locators
    }

    /// Returns CPU LRU cache statistics.
    pub fn cpu_cache_stats(&self) -> CpuAssetCacheStats {
        self.cache.stats()
    }

    /// Assembles a complete ETS2 truck/trailer from a [`VehicleSummary`] into `renderer`.
    pub fn assemble_vehicle(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        vehicle: &VehicleSummary,
    ) -> Result<AssemblyReport, RendererError> {
        let start = Instant::now();
        renderer.clear_scene();
        self.locators.clear();
        self.interior_locators.clear();
        self.recorded_locators.clear();
        self.all_locator_transforms.clear();
        self.mounted_slot_counts.clear();
        self.part_slot_categories.clear();
        self.mounted_parts.clear();
        self.bbox_min = Vec3::splat(f32::INFINITY);
        self.bbox_max = Vec3::splat(f32::NEG_INFINITY);
        self.interior_bbox_min = Vec3::splat(f32::INFINITY);
        self.interior_bbox_max = Vec3::splat(f32::NEG_INFINITY);
        self.interior_origin = Mat4::IDENTITY;
        self.vehicle_id = vehicle.unit_id.clone();

        for acc in &vehicle.accessories {
            if acc.unit_type == "vehicle_paint_job_accessory" || acc.slot_category == "paint_job" {
                continue;
            }
            let cat = acc.slot_category.to_ascii_lowercase();
            self.part_slot_categories
                .insert(acc.unit_id.clone(), cat.clone());
            *self.mounted_slot_counts.entry(cat).or_insert(0) += 1;
        }

        // Step 1: Resolve active paint job from vehicle_paint_job_accessory.
        self.active_paint = self.resolve_vehicle_paint(vfs, vehicle)?;
        let paint_mask_gpu = self.load_paint_mask_gpu(renderer, vfs)?;

        let mut draw_items = Vec::new();
        let mut missing_assets = Vec::new();
        let mut mounted_parts = 0usize;
        let mut mounted_hookups = 0usize;

        // Partition accessories into mounting stages so parent locators exist first.
        let mut chassis_list = Vec::new();
        let mut cabin_list = Vec::new();
        let mut body_list = Vec::new();
        let mut interior_list = Vec::new();
        let mut wheel_list = Vec::new();
        let mut addon_list = Vec::new();

        for acc in &vehicle.accessories {
            if acc.unit_type == "vehicle_paint_job_accessory" || acc.slot_category == "paint_job" {
                continue;
            }
            if acc.slot_category == "chassis" {
                chassis_list.push(acc);
            } else if acc.slot_category == "cabin" {
                cabin_list.push(acc);
            } else if acc.slot_category == "body" {
                body_list.push(acc);
            } else if acc.slot_category == "interior" {
                interior_list.push(acc);
            } else if acc.unit_type == "vehicle_wheel_accessory"
                || is_wheel_slot(&acc.slot_category)
            {
                wheel_list.push(acc);
            } else {
                addon_list.push(acc);
            }
        }

        // Step 2: Mount chassis at origin and collect its locators.
        for acc in chassis_list {
            let count = self.mount_single_accessory_into(
                renderer,
                vfs,
                acc,
                Mat4::IDENTITY,
                PartVisibility::ExteriorOnly,
                paint_mask_gpu.clone(),
                true,
                &mut draw_items,
                &mut missing_assets,
                &mut mounted_hookups,
            )?;
            if count > 0 {
                mounted_parts += 1;
            }
        }

        // Step 3: Mount cabin (plus its interior_model if present).
        // In ETS2, truck cabins authored in chassis space already sit at y > 0.4;
        // only apply the `cabin` suspension pivot locator if the cabin PMG is local-origin.
        let cabin_pivot = self
            .first_locator(&["cabin", "cab"])
            .unwrap_or(Mat4::IDENTITY);
        let mut cabin_transform = Mat4::IDENTITY;
        for acc in cabin_list {
            if let Ok(Some(def)) = self.cache.load_accessory_def(vfs, &acc.data_path)
                && let Some(pmd_p) = def
                    .exterior_model
                    .as_deref()
                    .or(def.detail_model.as_deref())
                    .or(def.model.as_deref())
                && let Ok(Some(pmg)) = self.cache.load_pmg(vfs, &replace_extension(pmd_p, "pmg"))
                && pmg.bbox_min.y < 0.35
                && pmg.bbox_max.z > -0.5
            {
                cabin_transform = cabin_pivot;
            }
            let count = self.mount_single_accessory_into(
                renderer,
                vfs,
                acc,
                cabin_transform,
                PartVisibility::ExteriorOnly,
                paint_mask_gpu.clone(),
                true,
                &mut draw_items,
                &mut missing_assets,
                &mut mounted_hookups,
            )?;
            if count > 0 {
                mounted_parts += 1;
            }
        }

        // Step 3.5: Mount trailer bodies (owned and freight/company trailers).
        let body_transform = self.first_locator(&["body"]).unwrap_or(Mat4::IDENTITY);
        for acc in body_list {
            let count = self.mount_single_accessory_into(
                renderer,
                vfs,
                acc,
                body_transform,
                PartVisibility::ExteriorOnly,
                paint_mask_gpu.clone(),
                true,
                &mut draw_items,
                &mut missing_assets,
                &mut mounted_hookups,
            )?;
            if count > 0 {
                mounted_parts += 1;
            }
        }

        // Step 4: Mount high-detail interior cabin model (+ animated steering column/gauges) in interior local space.
        self.interior_origin = Mat4::IDENTITY;
        for acc in interior_list {
            let count = self.mount_single_accessory_into(
                renderer,
                vfs,
                acc,
                self.interior_origin,
                PartVisibility::InteriorOnly,
                paint_mask_gpu.clone(),
                true,
                &mut draw_items,
                &mut missing_assets,
                &mut mounted_hookups,
            )?;
            if count > 0 {
                mounted_parts += 1;
            }
        }

        // Step 5: Mount wheels on matching `wheel_f_*` / `wheel_r_*` locators.
        for acc in wheel_list {
            let wheel_transforms = self.resolve_wheel_locators(acc);
            for wt in wheel_transforms {
                let count = self.mount_single_accessory_into(
                    renderer,
                    vfs,
                    acc,
                    wt,
                    PartVisibility::ExteriorOnly,
                    paint_mask_gpu.clone(),
                    false,
                    &mut draw_items,
                    &mut missing_assets,
                    &mut mounted_hookups,
                )?;
                if count > 0 {
                    mounted_parts += 1;
                }
            }
        }

        // Step 6: Mount all exterior & interior accessories (supporting stacked duplicate slots
        // like 2x b_grill, 2x r_grill, 2x sunshld AND chained slot_name[]/slot_hookup[] mounts).
        for acc in addon_list {
            let lower_cat = acc.slot_category.to_ascii_lowercase();
            let is_int_acc = acc.is_interior || is_known_interior_locator(&lower_cat);
            let (parent_transform, visibility) = if is_int_acc {
                let int_parent = self
                    .find_interior_locator(&lower_cat)
                    .unwrap_or(self.interior_origin);
                (int_parent, PartVisibility::InteriorOnly)
            } else {
                let ext_parent = self
                    .find_accessory_locator(&lower_cat)
                    .unwrap_or_else(|| {
                        if is_chassis_origin_slot(&lower_cat) {
                            Mat4::IDENTITY
                        } else {
                            cabin_transform
                        }
                    });
                (ext_parent, PartVisibility::ExteriorOnly)
            };
            let count = self.mount_single_accessory_into(
                renderer,
                vfs,
                acc,
                parent_transform,
                visibility,
                paint_mask_gpu.clone(),
                true,
                &mut draw_items,
                &mut missing_assets,
                &mut mounted_hookups,
            )?;
            if count > 0 {
                mounted_parts += 1;
            }
        }

        let draw_calls = draw_items.len();
        renderer.set_draw_items(draw_items);
        renderer.set_locator_gizmos(&self.all_locator_transforms);

        if self.bbox_min.is_finite() && self.bbox_max.is_finite() {
            renderer.frame_bounds(self.bbox_min, self.bbox_max);
        }
        // Derive interior camera target from actual interior PMG steering wheel locator or bounds.
        let interior_anchor = if let Some(sw_mat) = self
            .interior_locators
            .get("steering_w")
            .and_then(|l| l.first())
        {
            let sw = sw_mat.transform_point3(Vec3::ZERO);
            // Frame steering wheel on one side and dashboard/windshield/center across view.
            let x_shift = if sw.x > 0.4 { -0.34 } else { 0.34 };
            Vec3::new(sw.x + x_shift, sw.y + 0.08, sw.z - 0.16)
        } else if self.interior_bbox_min.is_finite() && self.interior_bbox_max.is_finite() {
            let center = (self.interior_bbox_min + self.interior_bbox_max) * 0.5;
            Vec3::new(center.x, center.y + 0.05, center.z - 0.35)
        } else if self.bbox_min.is_finite() && self.bbox_max.is_finite() {
            let cab_origin = cabin_transform.transform_point3(Vec3::ZERO);
            Vec3::new(
                cab_origin.x,
                (self.bbox_max.y * 0.65).max(1.8),
                cab_origin.z - 0.5,
            )
        } else {
            Vec3::new(0.0, 2.20, -1.65)
        };
        renderer.set_interior_anchor(interior_anchor);

        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let bbox_min = if self.bbox_min.is_finite() {
            self.bbox_min.to_array()
        } else {
            [0.0; 3]
        };
        let bbox_max = if self.bbox_max.is_finite() {
            self.bbox_max.to_array()
        } else {
            [0.0; 3]
        };

        Ok(AssemblyReport {
            vehicle_id: self.vehicle_id.clone(),
            mounted_parts,
            mounted_hookups,
            draw_calls,
            locator_count: self.all_locator_transforms.len(),
            missing_assets,
            elapsed_ms,
            bbox_min,
            bbox_max,
        })
    }

    /// Incrementally mounts a single accessory (including cross-truck/hybrid parts like
    /// DAF `b_grill` on Volvo FH4 and its `slot_name[]`/`slot_hookup[]` children) from cache.
    pub fn mount_accessory(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        accessory: &AccessorySummary,
    ) -> Result<PartMountReport, RendererError> {
        let start = Instant::now();
        let paint_mask_gpu = self.load_paint_mask_gpu(renderer, vfs)?;
        let lower_cat = accessory.slot_category.to_ascii_lowercase();
        let is_int_acc = accessory.is_interior || is_known_interior_locator(&lower_cat);
        let (parent_transform, visibility) = if is_int_acc {
            let int_parent = self
                .find_interior_locator(&lower_cat)
                .unwrap_or(self.interior_origin);
            (int_parent, PartVisibility::InteriorOnly)
        } else {
            let ext_parent = self
                .find_accessory_locator(&lower_cat)
                .or_else(|| self.first_locator(&["cabin", "cab"]))
                .unwrap_or(Mat4::IDENTITY);
            (ext_parent, PartVisibility::ExteriorOnly)
        };

        let is_preview = is_preview_unit_id(&accessory.unit_id);
        let mut new_items = Vec::new();
        let mut missing = Vec::new();
        let mut hookups_mounted = 0usize;
        let added = self.mount_single_accessory_into(
            renderer,
            vfs,
            accessory,
            parent_transform,
            visibility,
            paint_mask_gpu,
            !is_preview,
            &mut new_items,
            &mut missing,
            &mut hookups_mounted,
        )?;
        renderer.push_draw_items(new_items);
        if !is_preview {
            renderer.set_locator_gizmos(&self.all_locator_transforms);
        }

        if added > 0 && !is_preview {
            let cat = accessory.slot_category.to_ascii_lowercase();
            if let Some(prev_cat) = self
                .part_slot_categories
                .insert(accessory.unit_id.clone(), cat.clone())
                && let Some(count) = self.mounted_slot_counts.get_mut(&prev_cat)
            {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.mounted_slot_counts.remove(&prev_cat);
                }
            }
            *self.mounted_slot_counts.entry(cat).or_insert(0) += 1;
        }

        Ok(PartMountReport {
            part_id: accessory.unit_id.clone(),
            slot_category: accessory.slot_category.clone(),
            draw_calls_added: added,
            hookups_mounted,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Incrementally replaces an existing accessory by `old_unit_id` with `new_accessory`.
    pub fn replace_accessory(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        old_unit_id: &str,
        new_accessory: &AccessorySummary,
    ) -> Result<PartMountReport, RendererError> {
        let _ = self.remove_accessory(renderer, old_unit_id);
        self.mount_accessory(renderer, vfs, new_accessory)
    }

    /// Removes all draw items belonging to `unit_id` from the live scene.
    pub fn remove_accessory(&mut self, renderer: &mut SceneRenderer, unit_id: &str) -> usize {
        self.mounted_parts.remove(unit_id);
        if let Some(cat) = self.part_slot_categories.remove(unit_id)
            && let Some(count) = self.mounted_slot_counts.get_mut(&cat)
        {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.mounted_slot_counts.remove(&cat);
            }
        }
        renderer.remove_part_draw_items(unit_id)
    }

    /// Clears recorded locators and slot counts (called alongside `clear_scene`).
    pub fn clear_locators(&mut self) {
        self.locators.clear();
        self.interior_locators.clear();
        self.recorded_locators.clear();
        self.all_locator_transforms.clear();
        self.mounted_slot_counts.clear();
        self.part_slot_categories.clear();
        self.mounted_parts.clear();
        self.interior_bbox_min = Vec3::splat(f32::INFINITY);
        self.interior_bbox_max = Vec3::splat(f32::NEG_INFINITY);
        self.interior_origin = Mat4::IDENTITY;
    }

    /// Updates `eut2.truckpaint` colors/mask in-place without re-uploading any meshes.
    #[allow(clippy::too_many_arguments)]
    pub fn update_paint(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        paint_data_path: Option<&str>,
        base_color: Option<[f32; 3]>,
        flip_color: Option<[f32; 3]>,
        flake_color: Option<[f32; 3]>,
        mask_r_color: Option<[f32; 3]>,
        mask_g_color: Option<[f32; 3]>,
        mask_b_color: Option<[f32; 3]>,
    ) -> Result<(), RendererError> {
        if let Some(path) = paint_data_path
            && let Some(meta) = self.cache.load_accessory_def(vfs, path)?
            && let Some(paint) = meta.paint
        {
            self.active_paint = paint;
        }
        if paint_data_path.is_some_and(|p| p.contains("/company_paint_job/"))
            && self.active_paint.paint_job_mask_path.is_some()
        {
            self.active_paint.is_airbrush = true;
        }
        if let Some(c) = base_color {
            self.active_paint.base_color = c;
        }
        if let Some(c) = flip_color {
            self.active_paint.flip_color = c;
        }
        if let Some(c) = flake_color {
            self.active_paint.flake_color = c;
        }
        if let Some(c) = mask_r_color {
            self.active_paint.mask_r_color = c;
        }
        if let Some(c) = mask_g_color {
            self.active_paint.mask_g_color = c;
        }
        if let Some(c) = mask_b_color {
            self.active_paint.mask_b_color = c;
        }

        let mask_gpu = self.load_paint_mask_gpu(renderer, vfs)?;
        renderer.update_truckpaint_params(&self.active_paint, mask_gpu);
        Ok(())
    }

    /// Updates accessory-level `paint_color` tint (`&3c809d49` etc.) on a mounted part.
    pub fn update_accessory_tint(
        &mut self,
        renderer: &mut SceneRenderer,
        unit_id: &str,
        paint_color: Option<[f32; 3]>,
    ) -> usize {
        renderer.update_part_tint(unit_id, paint_color)
    }

    #[allow(clippy::too_many_arguments)]
    fn mount_single_accessory_into(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        acc: &AccessorySummary,
        world_transform: Mat4,
        visibility: PartVisibility,
        paint_mask_gpu: Option<Arc<GpuTexture>>,
        record_locators: bool,
        out_items: &mut Vec<SceneDrawItem>,
        missing_assets: &mut Vec<String>,
        mounted_hookups: &mut usize,
    ) -> Result<usize, RendererError> {
        let Some(def_meta) = self.cache.load_accessory_def(vfs, &acc.data_path)? else {
            missing_assets.push(acc.data_path.clone());
            return Ok(0);
        };

        let model_path = if visibility == PartVisibility::InteriorOnly {
            def_meta
                .interior_model
                .clone()
                .or(def_meta.detail_model.clone())
                .or(def_meta.exterior_model.clone())
                .or(def_meta.model.clone())
        } else {
            def_meta
                .exterior_model
                .clone()
                .or(def_meta.detail_model.clone())
                .or(def_meta.model.clone())
                .or(def_meta.interior_model.clone())
        };

        let Some(pmd_path) = model_path else {
            return Ok(0);
        };

        if !is_preview_unit_id(&acc.unit_id) {
            let mut attached_hookups = HashMap::new();
            for pair in &acc.slots {
                if !pair.slot_hookup.trim().is_empty() {
                    attached_hookups.insert(
                        pair.slot_name.to_ascii_lowercase(),
                        pair.slot_hookup.clone(),
                    );
                }
            }
            self.mounted_parts.insert(
                acc.unit_id.clone(),
                MountedPartMeta {
                    pmd_path: pmd_path.clone(),
                    world_transform,
                    attached_hookups,
                },
            );
        }

        let mut added = self.mount_pmd_model(
            renderer,
            vfs,
            &acc.unit_id,
            &acc.slot_category,
            &acc.data_path,
            &pmd_path,
            def_meta.variant.as_deref(),
            def_meta.look.as_deref(),
            world_transform,
            visibility,
            acc.paint_color,
            paint_mask_gpu.clone(),
            record_locators,
            out_items,
            missing_assets,
        )?;

        // Also mount animated_model on interior accessories (steering column, stalks, gauges, buttons).
        if acc.slot_category == "interior"
            && let Some(ref anim_pmd) = def_meta.animated_model
            && anim_pmd != &pmd_path
        {
            added += self.mount_pmd_model(
                renderer,
                vfs,
                &format!("{}#anim", acc.unit_id),
                "interior_anim",
                &acc.data_path,
                anim_pmd,
                def_meta.variant.as_deref(),
                def_meta.look.as_deref(),
                world_transform,
                PartVisibility::InteriorOnly,
                acc.paint_color,
                paint_mask_gpu.clone(),
                true,
                out_items,
                missing_assets,
            )?;
        }

        // Also mount interior_model on exterior cabin accessories (mirrors, sunshield, etc.) into interior space.
        if visibility != PartVisibility::InteriorOnly
            && acc.slot_category != "cabin"
            && let Some(ref int_pmd) = def_meta.interior_model
            && int_pmd != &pmd_path
        {
            let lower_cat = acc.slot_category.to_ascii_lowercase();
            let int_transform = if lower_cat == "mirror" {
                // Mirror interior PMGs are authored symmetric around X=0; offset to cabin center X.
                if self.interior_bbox_min.is_finite() && self.interior_bbox_max.is_finite() {
                    let cx = (self.interior_bbox_min.x + self.interior_bbox_max.x) * 0.5;
                    Mat4::from_translation(Vec3::new(cx, -0.08, -0.35))
                } else {
                    self.interior_origin
                }
            } else {
                self.find_interior_locator(&lower_cat)
                    .unwrap_or(self.interior_origin)
            };
            added += self.mount_pmd_model(
                renderer,
                vfs,
                &format!("{}#interior", acc.unit_id),
                &format!("{}_interior", acc.slot_category),
                &acc.data_path,
                int_pmd,
                def_meta.variant.as_deref(),
                def_meta.look.as_deref(),
                int_transform,
                PartVisibility::InteriorOnly,
                acc.paint_color,
                paint_mask_gpu.clone(),
                false,
                out_items,
                missing_assets,
            )?;
        }

        // Chained slot_name[] -> slot_hookup[] mounting (e.g. smalllight7, bibendum, light2).
        if !acc.slots.is_empty() {
            let pmg_path = replace_extension(&pmd_path, "pmg");
            if let Ok(Some(pmg)) = self.cache.load_pmg(vfs, &pmg_path) {
                for pair in &acc.slots {
                    let Some(loc) = pmg.find_locator(&pair.slot_name) else {
                        continue;
                    };
                    let hookup_local = Mat4::from_scale_rotation_translation(
                        Vec3::splat(loc.scale.max(0.001)),
                        loc.rotation,
                        loc.position,
                    );
                    let hookup_world = world_transform * hookup_local;
                    if let Some(hookup_def) = self.cache.resolve_hookup(vfs, &pair.slot_hookup)
                        && let Some(ref hookup_pmd) = hookup_def
                            .model
                            .as_ref()
                            .or(hookup_def.exterior_model.as_ref())
                    {
                        let h_added = self.mount_pmd_model(
                            renderer,
                            vfs,
                            &acc.unit_id,
                            &pair.slot_name,
                            &pair.slot_hookup,
                            hookup_pmd,
                            hookup_def.variant.as_deref(),
                            hookup_def.look.as_deref(),
                            hookup_world,
                            visibility,
                            acc.paint_color,
                            paint_mask_gpu.clone(),
                            false,
                            out_items,
                            missing_assets,
                        )?;
                        if h_added > 0 {
                            *mounted_hookups += 1;
                            added += h_added;
                        }
                    }
                }
            }
        }

        Ok(added)
    }

    #[allow(clippy::too_many_arguments)]
    fn mount_pmd_model(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        part_id: &str,
        slot_category: &str,
        acc_data_path: &str,
        pmd_path: &str,
        variant: Option<&str>,
        look: Option<&str>,
        world_transform: Mat4,
        visibility: PartVisibility,
        accessory_tint: Option<[f32; 3]>,
        paint_mask_gpu: Option<Arc<GpuTexture>>,
        record_locators: bool,
        out_items: &mut Vec<SceneDrawItem>,
        missing_assets: &mut Vec<String>,
    ) -> Result<usize, RendererError> {
        let Some(pmd) = self.cache.load_pmd(vfs, pmd_path)? else {
            missing_assets.push(pmd_path.to_owned());
            return Ok(0);
        };
        let pmg_path = replace_extension(pmd_path, "pmg");
        let Some(pmg) = self.cache.load_pmg(vfs, &pmg_path)? else {
            missing_assets.push(pmg_path);
            return Ok(0);
        };

        let wheel_side_variant = if (slot_category == "wheel" || is_wheel_slot(slot_category))
            && pmd.variants.len() >= 2
        {
            let want_left = world_transform.w_axis.x < 0.0;
            pick_wheel_side_variant(&pmd, &pmg, want_left)
        } else {
            None
        };
        let visible_parts = pmd.visible_parts_for_variant(wheel_side_variant.or(variant));
        let look_mats = pmd.materials_for_look(look);

        // Record visible PMG locators into the vehicle's world-space locator registry.
        if record_locators {
            for loc in &pmg.locators {
                if let Some(pidx) = loc.part_index
                    && let Some(&is_vis) = visible_parts.get(pidx)
                    && !is_vis
                {
                    continue;
                }
                let local = Mat4::from_scale_rotation_translation(
                    Vec3::splat(loc.scale.max(0.001)),
                    loc.rotation,
                    loc.position,
                );
                let world = world_transform * local;
                let lower_name = loc.name.to_ascii_lowercase();
                let is_interior_loc = visibility == PartVisibility::InteriorOnly;
                if is_interior_loc {
                    self.interior_locators
                        .entry(lower_name.clone())
                        .or_default()
                        .push(world);
                } else {
                    self.locators
                        .entry(lower_name.clone())
                        .or_default()
                        .push(world);
                }
                self.recorded_locators.push(RecordedLocator {
                    name: lower_name,
                    world_transform: world,
                    is_interior: is_interior_loc,
                });
                self.all_locator_transforms.push(world);
            }
        }

        // Update vehicle or interior bounding box from PMG bounds.
        let corners = [
            Vec3::new(pmg.bbox_min.x, pmg.bbox_min.y, pmg.bbox_min.z),
            Vec3::new(pmg.bbox_max.x, pmg.bbox_max.y, pmg.bbox_max.z),
        ];
        if visibility != PartVisibility::InteriorOnly {
            for corner in corners {
                let wc = world_transform.transform_point3(corner);
                if wc.is_finite() {
                    self.bbox_min = self.bbox_min.min(wc);
                    self.bbox_max = self.bbox_max.max(wc);
                }
            }
        } else if slot_category == "interior" {
            for corner in corners {
                let wc = world_transform.transform_point3(corner);
                if wc.is_finite() {
                    self.interior_bbox_min = self.interior_bbox_min.min(wc);
                    self.interior_bbox_max = self.interior_bbox_max.max(wc);
                }
            }
        }

        let mut added = 0usize;
        let norm_pmg = normalize_scs_path(&pmg_path);

        for (piece_idx, piece) in pmg.pieces.iter().enumerate() {
            if let Some(&is_vis) = visible_parts.get(piece.part_index)
                && !is_vis
            {
                continue;
            }
            if piece.positions.is_empty() || piece.indices.is_empty() {
                continue;
            }
            if let Some(part) = pmg.parts.get(piece.part_index)
                && is_hidden_part_name(&part.name)
            {
                continue;
            }

            let mat_path = look_mats
                .get(piece.material_index)
                .map(String::as_str);

            let scs_mat = if let Some(mp) = mat_path {
                self.cache.load_mat(vfs, mp).ok().flatten()
            } else {
                None
            };

            if let Some(ref m) = scs_mat
                && is_hidden_material(m)
            {
                continue;
            }

            let (base_tex_gpu, clamp_uv) = if let (Some(mp), Some(m)) = (mat_path, scs_mat.as_ref())
            {
                self.load_material_base_texture(renderer, vfs, mp, m)
            } else {
                (None, false)
            };

            let has_base = base_tex_gpu.is_some();
            let has_mask = paint_mask_gpu.is_some();
            let mp_str = mat_path.unwrap_or("");
            let (shader_kind, mat_uniform) = if let Some(ref m) = scs_mat {
                build_material_uniform_ex(
                    m,
                    has_base,
                    has_mask,
                    &self.active_paint,
                    slot_category,
                    mp_str,
                    acc_data_path,
                )
            } else {
                build_material_uniform_ex(
                    &ScsMaterial::default(),
                    has_base,
                    has_mask,
                    &self.active_paint,
                    slot_category,
                    mp_str,
                    acc_data_path,
                )
            };

            let mesh_key = format!("{norm_pmg}#p{piece_idx}");
            let (vertices, indices) = build_mesh_vertices(piece);
            let gpu_mesh = renderer.upload_mesh(&mesh_key, &vertices, &indices)?;

            // In ETS2, tire accessories store sidewall tint (`paint_color: ~0.0023`) which must NOT
            // darken the entire rubber tread/sidewall albedo texture.
            let effective_tint = if is_tire_slot_or_path(slot_category, acc_data_path, mp_str) {
                None
            } else {
                accessory_tint
            };

            let item = renderer.create_draw_item(
                part_id.to_owned(),
                slot_category.to_owned(),
                visibility,
                shader_kind,
                gpu_mesh,
                world_transform,
                effective_tint,
                mat_uniform,
                base_tex_gpu,
                paint_mask_gpu.clone(),
                clamp_uv,
            );
            out_items.push(item);
            added += 1;
        }

        Ok(added)
    }

    fn load_material_base_texture(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
        mat_path: &str,
        mat: &ScsMaterial,
    ) -> (Option<Arc<GpuTexture>>, bool) {
        let Some(slot) = mat.base_texture() else {
            return (None, false);
        };
        let clamp = is_clamp_address(slot.u_address) || is_clamp_address(slot.v_address);
        let tobj_path = slot.resolved_source(mat_path);
        let Ok(Some(tobj)) = self.cache.load_tobj(vfs, &tobj_path) else {
            return (None, clamp);
        };
        let resolved_dds = tobj.resolved_texture_paths(&tobj_path);
        let Some(dds_path) = resolved_dds.first() else {
            return (None, clamp);
        };
        let Ok(Some(dds_data)) = self.cache.load_dds(vfs, dds_path, tobj.color_space_srgb) else {
            return (None, clamp);
        };
        let tex_key = format!("{dds_path}#{}", tobj.color_space_srgb);
        let gpu_tex = renderer.upload_scs_dds(&tex_key, &dds_data).ok();
        (gpu_tex, clamp)
    }

    fn load_paint_mask_gpu(
        &mut self,
        renderer: &mut SceneRenderer,
        vfs: &mut ScsVfs,
    ) -> Result<Option<Arc<GpuTexture>>, RendererError> {
        let Some(ref mask_tobj) = self.active_paint.paint_job_mask_path.clone() else {
            return Ok(None);
        };
        let Ok(Some(tobj)) = self.cache.load_tobj(vfs, mask_tobj) else {
            return Ok(None);
        };
        let resolved = tobj.resolved_texture_paths(mask_tobj);
        let Some(dds_path) = resolved.first() else {
            return Ok(None);
        };
        // RGB paint masks are linear blend weights; airbrush skins are sRGB color textures.
        let use_srgb = self.active_paint.is_airbrush;
        let Ok(Some(dds_data)) = self.cache.load_dds(vfs, dds_path, use_srgb) else {
            return Ok(None);
        };
        let key = format!("paint_mask:{dds_path}#{use_srgb}");
        Ok(renderer.upload_scs_dds(&key, &dds_data).ok())
    }

    fn resolve_vehicle_paint(
        &mut self,
        vfs: &mut ScsVfs,
        vehicle: &VehicleSummary,
    ) -> Result<TruckpaintParams, RendererError> {
        let mut params = TruckpaintParams::default();
        let Some(pj) = vehicle
            .accessories
            .iter()
            .find(|a| a.unit_type == "vehicle_paint_job_accessory" || a.slot_category == "paint_job")
        else {
            return Ok(params);
        };

        if let Some(meta) = self.cache.load_accessory_def(vfs, &pj.data_path)?
            && let Some(def_paint) = meta.paint
        {
            params = def_paint;
        }
        if pj.data_path.contains("/company_paint_job/") && params.paint_job_mask_path.is_some() {
            params.is_airbrush = true;
        }
        if let Some(c) = pj.base_color {
            params.base_color = c;
        }
        if let Some(c) = pj.flip_color {
            params.flip_color = c;
        }
        if let Some(c) = pj.flake_color {
            params.flake_color = c;
        }
        if let Some(c) = pj.mask_r_color {
            params.mask_r_color = c;
        }
        if let Some(c) = pj.mask_g_color {
            params.mask_g_color = c;
        }
        if let Some(c) = pj.mask_b_color {
            params.mask_b_color = c;
        }
        Ok(params)
    }

    fn first_locator(&self, candidates: &[&str]) -> Option<Mat4> {
        for name in candidates {
            if let Some(list) = self.locators.get(*name)
                && let Some(&first) = list.first()
            {
                return Some(first);
            }
        }
        None
    }

    fn find_accessory_locator(&self, slot_category: &str) -> Option<Mat4> {
        let lower = slot_category.to_ascii_lowercase();
        if let Some(list) = self.locators.get(&lower)
            && let Some(&first) = list.first()
        {
            return Some(first);
        }
        // Fallback prefix match (e.g. `set_dashbrd` -> `set_dashbrd_0`).
        for (k, list) in &self.locators {
            if k.starts_with(&lower)
                && let Some(&first) = list.first()
            {
                return Some(first);
            }
        }
        None
    }

    fn find_interior_locator(&self, slot_category: &str) -> Option<Mat4> {
        let lower = slot_category.to_ascii_lowercase();
        if let Some(list) = self.interior_locators.get(&lower)
            && let Some(&first) = list.first()
        {
            return Some(first);
        }
        // Fallback aliases (e.g. `flag_f_l` <-> `flag_l`, `flag_f_r` <-> `flag_r`).
        let alt = match lower.as_str() {
            "flag_f_l" => Some("flag_l"),
            "flag_f_r" => Some("flag_r"),
            _ => None,
        };
        if let Some(a) = alt
            && let Some(list) = self.interior_locators.get(a)
            && let Some(&first) = list.first()
        {
            return Some(first);
        }
        for (k, list) in &self.interior_locators {
            if k.starts_with(&lower)
                && let Some(&first) = list.first()
            {
                return Some(first);
            }
        }
        None
    }

    fn resolve_wheel_locators(&self, acc: &AccessorySummary) -> Vec<Mat4> {
        let lower_path = acc.data_path.to_ascii_lowercase();
        let is_front = acc.slot_category.starts_with("f_")
            || lower_path.contains("/f_tire/")
            || lower_path.contains("/f_disc/")
            || lower_path.contains("/f_hub/")
            || lower_path.contains("/f_nuts/")
            || lower_path.contains("/f_cover/")
            || lower_path.contains("/f_rim/");
        let prefix = if is_front { "wheel_f_" } else { "wheel_r_" };
        let mut results = Vec::new();

        if let Some(offset) = acc.offset {
            let left_idx = offset * 2;
            let right_idx = offset * 2 + 1;
            let candidates = [
                format!("{prefix}{left_idx}_0"),
                format!("{prefix}{right_idx}_0"),
                format!("{prefix}{left_idx}"),
                format!("{prefix}{right_idx}"),
            ];
            for name in &candidates {
                if let Some(list) = self.locators.get(name) {
                    results.extend(list.iter().copied());
                }
            }
        }

        if results.is_empty() {
            let mut matching_keys: Vec<&String> = self
                .locators
                .keys()
                .filter(|k| k.starts_with(prefix))
                .collect();
            matching_keys.sort();
            for key in matching_keys {
                if let Some(list) = self.locators.get(key) {
                    results.extend(list.iter().copied());
                }
            }
        }
        results
    }
}

fn is_hidden_part_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("shadow")
        || lower.contains("occluder")
        || lower.contains("fakeshadow")
        || lower == "coll"
        || lower.starts_with("coll_")
}

fn is_hidden_material(mat: &ScsMaterial) -> bool {
    if mat.is_shadow_only() {
        return true;
    }
    let eff = mat.effect.to_ascii_lowercase();
    eff.contains("shadow")
        || eff.contains("fakeshadow")
        || eff.contains("occluder")
        || eff.contains("ui_shadow")
        || eff.starts_with("eut2.none")
}

fn is_tire_slot_or_path(slot_category: &str, acc_data_path: &str, mat_path: &str) -> bool {
    let slot = slot_category.to_ascii_lowercase();
    let acc = acc_data_path.to_ascii_lowercase();
    let mat = mat_path.to_ascii_lowercase();
    slot.contains("tire")
        || slot == "t_wheel"
        || acc.contains("/f_tire/")
        || acc.contains("/r_tire/")
        || acc.contains("/t_wheel/")
        || mat.contains("tire")
        || mat.contains("rubber_base")
}

fn is_chassis_origin_slot(slot: &str) -> bool {
    matches!(
        slot,
        "chassis"
            | "body"
            | "f_bumper"
            | "r_bumper"
            | "r_fender"
            | "r_fendr_top"
            | "r_mudflap"
            | "r_chs_cover"
            | "sideskirt"
            | "tank"
            | "exhaust"
            | "exhaust_l"
            | "exhaust_r"
            | "trlr_cables"
            | "f_fender_chs"
            | "f_intake_chs"
            | "f_inlay_chs"
            | "f_light_chs"
            | "f_mudflap"
            | "doorstep"
            | "markers"
            | "r_banner"
            | "rear_body"
            | "f_body"
            | "chs_f_l"
            | "chs_f_r"
            | "chs_r_l"
            | "chs_r_r"
            | "chs_m_l"
            | "chs_m_r"
            | "l_plate"
            | "r_plate"
            | "r_lights"
    )
}

fn is_known_interior_locator(name: &str) -> bool {
    matches!(
        name,
        "set_dashbrd"
            | "set_lglass"
            | "set_glass"
            | "set_cuphold"
            | "set_cabinet"
            | "set_bed"
            | "steering_w"
            | "drv_plate"
            | "codrv_plate"
            | "toyseat"
            | "toybig"
            | "toyhang"
            | "toyac"
            | "toybed"
            | "toystand"
            | "toymirror"
            | "curtain_f"
            | "flag_l"
            | "flag_r"
            | "flag_f_l"
            | "flag_f_r"
            | "l_pillow"
            | "r_pillow"
            | "f_int_panel"
            | "f_int_trim"
            | "dashbrd_col"
            | "seats"
            | "intlight_bck"
            | "int_light"
    ) || name.starts_with("set_dash")
        || name.starts_with("set_glass")
        || name.starts_with("set_lglass")
        || name.starts_with("toy")
}

fn classify_pin_slot_category(locator_name: &str, want_interior: bool) -> Option<String> {
    let lower = locator_name.to_ascii_lowercase();
    if lower.starts_with("wheel_f_") {
        return (!want_interior).then(|| "f_tire".to_owned());
    }
    if lower.starts_with("wheel_r_") {
        return (!want_interior).then(|| "r_tire".to_owned());
    }

    if want_interior {
        return match lower.as_str() {
            "set_dashbrd" | "set_lglass" | "set_glass" | "set_cuphold" | "set_cabinet"
            | "set_bed" | "steering_w" | "drv_plate" | "codrv_plate" | "toyseat" | "toybig"
            | "toyhang" | "toyac" | "toybed" | "toystand" | "toymirror" | "curtain_f"
            | "flag_l" | "flag_r" | "flag_f_l" | "flag_f_r" | "l_pillow" | "r_pillow"
            | "f_int_panel" | "f_int_trim" | "dashbrd_col" | "seats" | "intlight_bck"
            | "int_light" => Some(lower),
            _ => None,
        };
    }

    match lower.as_str() {
        "b_grill"
        | "r_grill"
        | "f_grill"
        | "sunshld"
        | "f_bumper"
        | "r_bumper"
        | "f_mudflap"
        | "r_mudflap"
        | "f_fender_chs"
        | "f_fender_cab"
        | "r_fender"
        | "r_fendr_top"
        | "sideskirt"
        | "exhaust"
        | "exhaust_l"
        | "exhaust_r"
        | "tank"
        | "mirror"
        | "f_mirror"
        | "s_mirror"
        | "beacon"
        | "horn"
        | "l_horn"
        | "r_horn"
        | "f_light_top"
        | "f_light_mid"
        | "f_light_chs"
        | "f_intake_cab"
        | "f_intake_chs"
        | "f_inlay_cab"
        | "f_inlay_chs"
        | "f_badge"
        | "f_logo"
        | "f_wnd_frame"
        | "doorhndl"
        | "doorstep"
        | "s_panel"
        | "c_equip"
        | "r_chs_cover"
        | "r_cab_plate"
        | "trlr_cables"
        | "s_deflector"
        | "r_deflector"
        | "body"
        | "markers"
        | "r_banner"
        | "rear_body"
        | "f_body"
        | "chs_f_l"
        | "chs_f_r"
        | "chs_r_l"
        | "chs_r_r"
        | "chs_m_l"
        | "chs_m_r"
        | "l_plate"
        | "r_plate"
        | "r_lights" => Some(lower),
        _ => None,
    }
}

fn is_wheel_slot(slot: &str) -> bool {
    matches!(
        slot,
        "f_tire"
            | "f_rim"
            | "f_disc"
            | "f_hub"
            | "f_nuts"
            | "f_cover"
            | "r_tire"
            | "r_rim"
            | "r_disc"
            | "r_hub"
            | "r_nuts"
            | "r_cover"
    )
}

/// Selects the outward-facing `"l"` (left, `-X`) or `"r"` (right, `+X`) PMD variant for
/// ETS2 wheel parts (tires, discs/rims, hubs, lug nuts, covers) that omit `variant:` in `.sii`.
fn pick_wheel_side_variant<'a>(
    pmd: &'a PmdModel,
    pmg: &PmgModel,
    want_left: bool,
) -> Option<&'a str> {
    let target_tokens: &[&str] = if want_left {
        &["l", "left"]
    } else {
        &["r", "right"]
    };

    // 1. Direct variant name match.
    for v in &pmd.variants {
        let lower = v.to_ascii_lowercase();
        if target_tokens.iter().any(|t| lower == *t) {
            return Some(v.as_str());
        }
    }

    // 2. Match variant whose visible part name is `"l"`/`"left"` or `"r"`/`"right"`.
    for (vi, vname) in pmd.variants.iter().enumerate() {
        let Some(mask) = pmd.variant_part_visibility.get(vi) else {
            continue;
        };
        let has_target_part = pmg.parts.iter().enumerate().any(|(pi, part)| {
            mask.get(pi).copied().unwrap_or(false)
                && target_tokens
                    .iter()
                    .any(|t| part.name.eq_ignore_ascii_case(t))
        });
        if has_target_part {
            return Some(vname.as_str());
        }
    }

    None
}

fn build_mesh_vertices(piece: &PmgPiece) -> (Vec<MeshVertex>, Vec<u32>) {
    let vert_count = piece.positions.len();
    let uv0_set = piece.uv_sets.first();
    let uv1_set = piece.uv_sets.get(1).or(uv0_set);
    let mut vertices = Vec::with_capacity(vert_count);

    for i in 0..vert_count {
        let pos = piece.positions[i];
        let normal = piece
            .normals
            .get(i)
            .copied()
            .unwrap_or(Vec3::Y)
            .normalize_or_zero();
        let uv0 = uv0_set
            .and_then(|s| s.get(i))
            .map(|v| [v.x, v.y])
            .unwrap_or([0.0, 0.0]);
        let uv1 = uv1_set
            .and_then(|s| s.get(i))
            .map(|v| [v.x, v.y])
            .unwrap_or(uv0);
        let color = piece
            .colors
            .get(i)
            .map(|c| {
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ]
            })
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);

        vertices.push(MeshVertex {
            position: pos.to_array(),
            normal: normal.to_array(),
            uv0,
            uv1,
            color,
        });
    }

    let indices: Vec<u32> = piece.indices.iter().map(|&idx| idx as u32).collect();
    (vertices, indices)
}

fn replace_extension(path: &str, new_ext: &str) -> String {
    if let Some((stem, _)) = path.rsplit_once('.') {
        format!("{stem}.{new_ext}")
    } else {
        format!("{path}.{new_ext}")
    }
}

fn expand_sii_includes(
    text: &str,
    current_path: &str,
    vfs: &mut ScsVfs,
    depth: usize,
    visited: &mut HashSet<String>,
) -> String {
    if depth >= 6 {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("@include")
            && let Some(target) = extract_quoted(rest.trim())
        {
            let resolved = resolve_vfs_path(current_path, &target);
            if visited.insert(resolved.clone())
                && let Ok(Some(bytes)) = vfs.read_file(&resolved)
            {
                let inc_text = match sii_codec::decode_sii_to_text(&bytes) {
                    Ok(t) => t,
                    Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
                };
                let nested = expand_sii_includes(&inc_text, &resolved, vfs, depth + 1, visited);
                out.push_str(&nested);
                out.push('\n');
                visited.remove(&resolved);
                continue;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn parse_accessory_def_meta(text: &str) -> AccessoryDefMeta {
    let mut meta = AccessoryDefMeta::default();
    let mut paint = TruckpaintParams::default();
    let mut has_paint_fields = false;

    for raw_line in text.lines() {
        let line = strip_line_comment(raw_line).trim();
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();

        match key {
            "exterior_model" => {
                if meta.exterior_model.is_none() {
                    meta.exterior_model = extract_quoted(val);
                }
            }
            "detail_model" => {
                if meta.detail_model.is_none() {
                    meta.detail_model = extract_quoted(val);
                }
            }
            "interior_model" => {
                if meta.interior_model.is_none() {
                    meta.interior_model = extract_quoted(val);
                }
            }
            "animated_model" => {
                if meta.animated_model.is_none() {
                    meta.animated_model = extract_quoted(val);
                }
            }
            "model" => {
                if meta.model.is_none() {
                    meta.model = extract_quoted(val);
                }
            }
            "variant" => {
                if meta.variant.is_none() {
                    meta.variant = Some(unquote_token(val));
                }
            }
            "look" => {
                if meta.look.is_none() {
                    meta.look = Some(unquote_token(val));
                }
            }
            "paint_job_mask" => {
                paint.paint_job_mask_path = extract_quoted(val);
                has_paint_fields = true;
            }
            "airbrush" => {
                paint.is_airbrush = val.eq_ignore_ascii_case("true");
                has_paint_fields = true;
            }
            "flipflake" => {
                paint.is_flipflake = val.eq_ignore_ascii_case("true");
                has_paint_fields = true;
            }
            "alternate_uvset" => {
                paint.use_alternate_uvset = val.eq_ignore_ascii_case("true");
                has_paint_fields = true;
            }
            "base_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.base_color = rgb;
                    has_paint_fields = true;
                }
            }
            "flip_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.flip_color = rgb;
                    has_paint_fields = true;
                }
            }
            "flake_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.flake_color = rgb;
                    has_paint_fields = true;
                }
            }
            "mask_r_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.mask_r_color = rgb;
                    has_paint_fields = true;
                }
            }
            "mask_g_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.mask_g_color = rgb;
                    has_paint_fields = true;
                }
            }
            "mask_b_color" => {
                if let Ok(rgb) = parse_sii_rgb(val) {
                    paint.mask_b_color = rgb;
                    has_paint_fields = true;
                }
            }
            "flip_strength" => {
                if let Ok(f) = parse_sii_float(val) {
                    paint.flip_strength = f;
                    has_paint_fields = true;
                }
            }
            "flake_density" => {
                if let Ok(f) = parse_sii_float(val) {
                    paint.flake_density = f;
                    has_paint_fields = true;
                }
            }
            "flake_scale" => {
                if let Ok(f) = parse_sii_float(val) {
                    paint.flake_scale = f;
                    has_paint_fields = true;
                }
            }
            "flake_clearcoat_rolloff" => {
                if let Ok(f) = parse_sii_float(val) {
                    paint.clearcoat_rolloff = f;
                    has_paint_fields = true;
                }
            }
            _ => {}
        }
    }

    if has_paint_fields {
        meta.paint = Some(paint);
    }
    meta
}

fn parse_hookup_units_into(text: &str, out: &mut HashMap<String, AccessoryDefMeta>) {
    let mut current_name: Option<String> = None;
    let mut current_meta = AccessoryDefMeta::default();

    for raw_line in text.lines() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("accessory_hookup_data")
            && let Some((_, right)) = rest.split_once(':')
        {
            let name = right
                .split('{')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !name.is_empty() {
                current_name = Some(name);
                current_meta = AccessoryDefMeta::default();
            }
            continue;
        }
        if current_name.is_some() {
            if line == "}" {
                if let Some(name) = current_name.take() {
                    out.insert(name, std::mem::take(&mut current_meta));
                }
                continue;
            }
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "model" => current_meta.model = extract_quoted(val),
                    "exterior_model" => current_meta.exterior_model = extract_quoted(val),
                    "variant" => current_meta.variant = Some(unquote_token(val)),
                    "look" => current_meta.look = Some(unquote_token(val)),
                    _ => {}
                }
            }
        }
    }
}

fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quotes = false;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if bytes[i] == b'#' {
                return &line[..i];
            }
            if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn extract_quoted(val: &str) -> Option<String> {
    let first = val.find('"')?;
    let rest = &val[first + 1..];
    let second = rest.find('"')?;
    Some(rest[..second].to_owned())
}

fn unquote_token(val: &str) -> String {
    val.trim().trim_matches('"').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_accessory_def_with_hex_float_and_variant_look() {
        let sii = r#"
SiiNunit
{
accessory_paint_job_data : test.volvo.fh16.paint_job
{
    airbrush: true
    flipflake: true
    alternate_uvset: true
    paint_job_mask: "/vehicle/truck/upgrade/paintjob/acme.tobj"
    base_color: (&3c809d49, 0.25, 0.75)
    flip_color: (0.1, 0.2, 0.3)
    flake_color: (0.8, 0.9, 1.0)
    mask_r_color: (1, 0, 0)
    exterior_model: "/vehicle/truck/volvo_fh16_2012/truck.pmd"
    variant: chs_4x2
    look: default
}
}
"#;
        let meta = parse_accessory_def_meta(sii);
        assert_eq!(
            meta.exterior_model.as_deref(),
            Some("/vehicle/truck/volvo_fh16_2012/truck.pmd")
        );
        assert_eq!(meta.variant.as_deref(), Some("chs_4x2"));
        assert_eq!(meta.look.as_deref(), Some("default"));
        let paint = meta.paint.expect("paint parsed");
        assert!(paint.is_airbrush);
        assert!(paint.is_flipflake);
        assert!(paint.use_alternate_uvset);
        assert_eq!(
            paint.paint_job_mask_path.as_deref(),
            Some("/vehicle/truck/upgrade/paintjob/acme.tobj")
        );
        assert_eq!(paint.base_color[0].to_bits(), 0x3c80_9d49);
    }

    #[test]
    fn parses_hookup_units_into_lookup_table() {
        let sui = r#"
accessory_hookup_data : smalllight7.addon_hookup
{
    model: "/vehicle/truck/upgrade/smalllight/smalllight_07.pmd"
    variant: default
    look: default
}

accessory_hookup_data : bibendum.addon_hookup
{
    model: "/vehicle/truck/upgrade/r_grill/bibendum.pmd"
}
"#;
        let mut map = HashMap::new();
        parse_hookup_units_into(sui, &mut map);
        assert_eq!(map.len(), 2);
        assert_eq!(
            map.get("smalllight7.addon_hookup")
                .and_then(|m| m.model.as_deref()),
            Some("/vehicle/truck/upgrade/smalllight/smalllight_07.pmd")
        );
        assert_eq!(
            map.get("bibendum.addon_hookup")
                .and_then(|m| m.model.as_deref()),
            Some("/vehicle/truck/upgrade/r_grill/bibendum.pmd")
        );
    }

    #[test]
    fn projects_slot_pins_and_filters_by_camera_mode_and_stacked_counts() {
        let mut renderer = SceneRenderer::new(1280, 720).expect("renderer");
        renderer.set_camera_preset(crate::camera::CameraPreset::Front);

        let mut assembler = VehicleAssembler::new();
        assembler.recorded_locators.push(RecordedLocator {
            name: "b_grill".to_owned(),
            world_transform: Mat4::from_translation(Vec3::new(0.0, 1.0, -2.5)),
            is_interior: false,
        });
        assembler.recorded_locators.push(RecordedLocator {
            name: "wheel_f_0_0".to_owned(),
            world_transform: Mat4::from_translation(Vec3::new(-1.1, 0.5, -1.6)),
            is_interior: false,
        });
        assembler.recorded_locators.push(RecordedLocator {
            name: "slot_0".to_owned(),
            world_transform: Mat4::from_translation(Vec3::new(0.0, 2.0, -2.0)),
            is_interior: false,
        });
        assembler.recorded_locators.push(RecordedLocator {
            name: "steering_w".to_owned(),
            world_transform: Mat4::from_translation(Vec3::new(0.0, 2.2, -1.65)),
            is_interior: true,
        });
        assembler.mounted_slot_counts.insert("b_grill".to_owned(), 2);

        let ext_pins = assembler.projected_slot_pins(&renderer);
        let b_grill = ext_pins
            .iter()
            .find(|p| p.slot_category == "b_grill")
            .expect("b_grill pin present");
        assert_eq!(b_grill.locator_name, "b_grill");
        assert!(b_grill.in_front);
        assert!(!b_grill.is_interior);
        assert_eq!(b_grill.mounted_count, 2);
        assert!(b_grill.is_stacked);
        assert!((0.0..=1.0).contains(&b_grill.u));
        assert!((0.0..=1.0).contains(&b_grill.v));
        assert!(ext_pins.iter().any(|p| p.slot_category == "f_tire"));
        assert!(!ext_pins.iter().any(|p| p.slot_category == "slot_0"));
        assert!(!ext_pins.iter().any(|p| p.slot_category == "steering_w"));

        renderer.set_camera_mode(CameraMode::Interior);
        renderer.set_interior_anchor(Vec3::new(0.0, 2.2, -1.65));
        let int_pins = assembler.projected_slot_pins(&renderer);
        assert_eq!(int_pins.len(), 1);
        assert_eq!(int_pins[0].slot_category, "steering_w");
        assert!(int_pins[0].is_interior);
    }

    #[test]
    fn projects_hookup_pins_strictly_for_selected_layer_unit() {
        let mut renderer = SceneRenderer::new(1280, 720).expect("renderer");
        renderer.set_camera_preset(crate::camera::CameraPreset::Front);

        let mut pmg = PmgModel {
            version: scs_model::pmg::PMG_VERSION_15,
            pieces: Vec::new(),
            parts: Vec::new(),
            locators: Vec::new(),
            bbox_min: Vec3::ZERO,
            bbox_max: Vec3::ZERO,
            bbox_center: Vec3::ZERO,
            bbox_diagonal: 0.0,
        };
        pmg.locators.push(scs_model::pmg::PmgLocator {
            name: "slot_0".to_owned(),
            position: Vec3::new(-0.4, 2.5, -2.2),
            scale: 1.0,
            rotation: glam::Quat::IDENTITY,
            hookup: None,
            part_index: None,
        });
        pmg.locators.push(scs_model::pmg::PmgLocator {
            name: "slot_1".to_owned(),
            position: Vec3::new(0.4, 2.5, -2.2),
            scale: 1.0,
            rotation: glam::Quat::IDENTITY,
            hookup: None,
            part_index: None,
        });
        pmg.locators.push(scs_model::pmg::PmgLocator {
            name: "b_grill".to_owned(),
            position: Vec3::new(0.0, 1.0, -2.2),
            scale: 1.0,
            rotation: glam::Quat::IDENTITY,
            hookup: None,
            part_index: None,
        });

        let mut assembler = VehicleAssembler::new();
        assembler.cache.pmgs.insert(
            "vehicle/truck/upgrade/r_grill/layer1.pmg".to_owned(),
            Arc::new(pmg),
            1024,
        );
        let mut attached = HashMap::new();
        attached.insert("slot_0".to_owned(), "light2.addon_hookup".to_owned());
        assembler.mounted_parts.insert(
            "_nameless.r_grill.1".to_owned(),
            MountedPartMeta {
                pmd_path: "/vehicle/truck/upgrade/r_grill/layer1.pmd".to_owned(),
                world_transform: Mat4::IDENTITY,
                attached_hookups: attached,
            },
        );

        let mut vfs = ScsVfs::new();
        let pins = assembler.projected_hookup_pins(&renderer, &mut vfs, "_nameless.r_grill.1");
        assert_eq!(pins.len(), 2);
        assert!(pins.iter().all(|p| p.owner_unit_id == "_nameless.r_grill.1"));
        assert!(pins.iter().any(|p| p.slot_name == "slot_0" && p.attached_hookup.as_deref() == Some("light2.addon_hookup")));
        assert!(pins.iter().any(|p| p.slot_name == "slot_1" && p.attached_hookup.is_none()));
        assert!(!pins.iter().any(|p| p.slot_name == "b_grill"));

        let other = assembler.projected_hookup_pins(&renderer, &mut vfs, "_nameless.r_grill.2");
        assert!(other.is_empty());
        assert!(is_preview_unit_id("__tryon_preview__1"));
        assert!(!is_preview_unit_id("_nameless.r_grill.1"));
    }

    #[test]
    #[ignore = "requires local ETS2 installation and quicksave; run with --ignored --nocapture"]
    fn live_ets2_phase5_trailers_hookups_and_truck_qa() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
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
        std::fs::copy(&src_game, &copy_game).expect("copy quicksave");

        let mut doc = sii_codec::SiiDocument::open_file(&copy_game).expect("open save copy");
        let garage = doc.extract_garage().expect("extract garage");
        println!("PHASE5_TRAILERS_FOUND={}", garage.trailers.len());
        assert_eq!(garage.trailers.len(), 7, "expected 7 trailers in quicksave");

        let mut renderer = SceneRenderer::new(1280, 720).expect("init DX12 renderer");
        let mut assembler = VehicleAssembler::new();

        for (i, trailer) in garage.trailers.iter().enumerate() {
            let report = assembler
                .assemble_vehicle(&mut renderer, &mut vfs, trailer)
                .expect("assemble trailer");
            renderer.set_camera_preset(crate::CameraPreset::Isometric);
            renderer.frame_bounds(
                Vec3::from_array(report.bbox_min),
                Vec3::from_array(report.bbox_max),
            );
            let pins = assembler.projected_slot_pins(&renderer);
            println!(
                "PHASE5_TRAILER[{}] id={} parts={} draws={} pins={} missing={} elapsed={:.1}ms",
                i,
                trailer.unit_id,
                report.mounted_parts,
                report.draw_calls,
                pins.len(),
                report.missing_assets.len(),
                report.elapsed_ms
            );
            assert!(report.mounted_parts > 0, "trailer {} mounted 0 parts", trailer.unit_id);
            assert!(report.draw_calls > 0, "trailer {} has 0 draw calls", trailer.unit_id);

            if i == 0 || i == 4 {
                if let Ok(out_dir) = std::env::var("ETS2_PHASE5_OUT_DIR") {
                    let png = std::path::PathBuf::from(out_dir).join(format!("phase5_trailer_{i}.png"));
                    if let Some(parent) = png.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    renderer.render_to_png(&png).expect("render trailer png");
                    println!("PHASE5_TRAILER_PNG={}", png.display());
                }
            }
        }

        // Now assemble assigned truck + community snippets + verify Try-On isolation & hookup pin projection.
        let target_id = garage
            .assigned_truck_id
            .clone()
            .unwrap_or_else(|| garage.trucks[0].unit_id.clone());
        let snippet_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.project_docs/samples/community_snippets.sii");
        let snippet_text = std::fs::read_to_string(&snippet_path).expect("read snippets");
        let _ = doc.import_snippet(&target_id, &snippet_text).expect("import snippets");
        let garage_after = doc.extract_garage().expect("extract garage after");
        let truck = garage_after
            .trucks
            .iter()
            .find(|t| t.unit_id == target_id)
            .expect("target truck");

        let report = assembler
            .assemble_vehicle(&mut renderer, &mut vfs, truck)
            .expect("assemble truck");
        renderer.set_camera_preset(crate::CameraPreset::Isometric);
        renderer.frame_bounds(
            Vec3::from_array(report.bbox_min),
            Vec3::from_array(report.bbox_max),
        );
        let truck_pins = assembler.projected_slot_pins(&renderer);
        let b_grill_pin_before = truck_pins.iter().find(|p| p.slot_category == "b_grill").map(|p| p.mounted_count);

        // Try-On preview must NOT increment mounted_count until committed.
        let preview_acc = AccessorySummary {
            accessory_index: 0,
            unit_id: "__tryon_preview__1".to_owned(),
            unit_type: "vehicle_addon_accessory".to_owned(),
            slot_category: "b_grill".to_owned(),
            data_path: "/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_pack_bgrill_p.sii".to_owned(),
            is_interior: false,
            stack_index: 0,
            stack_count: 1,
            paint_color: None,
            paint_color_raw: None,
            refund: None,
            slots: Vec::new(),
            base_color: None,
            flip_color: None,
            flake_color: None,
            mask_r_color: None,
            mask_g_color: None,
            mask_b_color: None,
            offset: None,
        };
        let preview_rep = assembler
            .mount_accessory(&mut renderer, &mut vfs, &preview_acc)
            .expect("mount try-on preview");
        let b_grill_pin_during = assembler
            .projected_slot_pins(&renderer)
            .iter()
            .find(|p| p.slot_category == "b_grill")
            .map(|p| p.mounted_count);
        assert_eq!(b_grill_pin_before, b_grill_pin_during);
        let removed_preview = assembler.remove_accessory(&mut renderer, "__tryon_preview__1");
        println!(
            "PHASE5_TRYON elapsed={:.2}ms added={} removed={}",
            preview_rep.elapsed_ms, preview_rep.draw_calls_added, removed_preview
        );

        // Verify per-layer hookup pins on stacked r_grill layer #1.
        let r_grills: Vec<_> = truck
            .accessories
            .iter()
            .filter(|a| a.slot_category == "r_grill")
            .collect();
        println!("PHASE5_RGRILL_LAYERS={}", r_grills.len());
        if let Some(first_rg) = r_grills.first() {
            let h_pins = assembler.projected_hookup_pins(&renderer, &mut vfs, &first_rg.unit_id);
            println!(
                "PHASE5_HOOKUP_PINS unit={} count={} sample={:?}",
                first_rg.unit_id,
                h_pins.len(),
                h_pins.iter().take(4).map(|p| (&p.slot_name, &p.attached_hookup)).collect::<Vec<_>>()
            );
            assert!(!h_pins.is_empty(), "expected hookup pins on r_grill");
        }

        // Measure 60 frames render speed + save truck screenshot.
        let t0 = std::time::Instant::now();
        for _ in 0..60 {
            let _ = renderer.render_frame().expect("render frame");
        }
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / 60.0;
        let fps = 1000.0 / avg_ms.max(0.001);
        let stats = renderer.scene_stats();
        println!(
            "PHASE5_TRUCK_PERF parts={} draws={} tris={} 60f_avg_ms={:.2} fps={:.1} gpu_tex_mb={:.2} gpu_mesh_mb={:.2}",
            stats.part_count,
            stats.draw_call_count,
            stats.triangle_count,
            avg_ms,
            fps,
            stats.gpu_cache.texture_bytes as f64 / (1024.0 * 1024.0),
            stats.gpu_cache.mesh_bytes as f64 / (1024.0 * 1024.0),
        );

        if let Ok(out_dir) = std::env::var("ETS2_PHASE5_OUT_DIR") {
            let png = std::path::PathBuf::from(out_dir).join("phase5_truck_service.png");
            if let Some(parent) = png.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            renderer.render_to_png(&png).expect("render truck png");
            println!("PHASE5_TRUCK_PNG={}", png.display());
        }
    }

    #[test]
    #[ignore = "requires local ETS2 installation and quicksave; run with --ignored --nocapture"]
    fn live_ets2_assembles_quicksave_truck_with_community_snippets_and_renders_png() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = ScsVfs::from_installation_lazy(&install);

        let docs = sii_codec::default_ets2_documents_dir().expect("ETS2 docs dir");
        let src_game = docs
            .join("profiles")
            .join("2F4149524C494E45532F2F")
            .join("save")
            .join("quicksave")
            .join("game.sii");
        assert!(src_game.is_file(), "live quicksave/game.sii missing");

        // Work strictly on an in-memory/temp copy — NEVER touch live quicksave.
        let temp = tempfile::tempdir().expect("tempdir");
        let copy_game = temp.path().join("game.sii");
        std::fs::copy(&src_game, &copy_game).expect("copy quicksave");

        let mut doc = sii_codec::SiiDocument::open_file(&copy_game).expect("open save copy");
        let garage = doc.extract_garage().expect("extract garage");
        let target_id = garage
            .assigned_truck_id
            .clone()
            .unwrap_or_else(|| garage.trucks[0].unit_id.clone());

        let snippet_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.project_docs/samples/community_snippets.sii");
        let snippet_text = std::fs::read_to_string(&snippet_path).expect("read snippets");
        let _ = doc
            .import_snippet(&target_id, &snippet_text)
            .expect("import snippets");
        let garage_after = doc.extract_garage().expect("extract updated garage");
        let truck = garage_after
            .trucks
            .iter()
            .find(|t| t.unit_id == target_id)
            .expect("find target truck");

        let mut renderer = SceneRenderer::new(1280, 720).expect("init DX12 renderer");
        let mut assembler = VehicleAssembler::new();
        let report = assembler
            .assemble_vehicle(&mut renderer, &mut vfs, truck)
            .expect("assemble live truck");

        println!(
            "Assembled live truck {}: parts={} hookups={} draw_calls={} locators={} elapsed={:.2}ms missing={}",
            report.vehicle_id,
            report.mounted_parts,
            report.mounted_hookups,
            report.draw_calls,
            report.locator_count,
            report.elapsed_ms,
            report.missing_assets.len()
        );
        assert!(report.mounted_parts > 5);
        assert!(report.draw_calls > 10);

        // Verify <50ms cached cross-truck part swap (DAF b_grill).
        let daf_bgrill = truck
            .accessories
            .iter()
            .find(|a| a.data_path.contains("daf.xf_euro6") && a.slot_category == "b_grill")
            .expect("DAF b_grill from community snippets");
        let swap_report = assembler
            .replace_accessory(&mut renderer, &mut vfs, &daf_bgrill.unit_id, daf_bgrill)
            .expect("cached replace_accessory");
        println!(
            "Cached DAF b_grill swap: draw_calls={} hookups={} elapsed={:.2}ms",
            swap_report.draw_calls_added, swap_report.hookups_mounted, swap_report.elapsed_ms
        );
        assert!(swap_report.elapsed_ms < 50.0);

        // Render offscreen verification PNG from front-left 3/4 view for visual inspection.
        renderer.set_camera_preset(crate::CameraPreset::Isometric);
        renderer.frame_bounds(
            Vec3::from_array(report.bbox_min),
            Vec3::from_array(report.bbox_max),
        );
        let scratch_png = std::env::var("ETS2_PHASE3_OUT_PNG")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("ets2_phase3_truck.png"));
        if let Some(parent) = scratch_png.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        renderer.render_to_png(&scratch_png).expect("render_to_png");
        assert!(std::fs::metadata(&scratch_png).expect("png meta").len() > 2000);
        println!("Saved verification PNG: {}", scratch_png.display());
    }

    #[test]
    #[ignore = "Phase 5.5 visual QA: exterior + interior PNGs from temp copy of live quicksave"]
    fn live_ets2_phase55_visual_qa() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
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
        std::fs::copy(&src_game, &copy_game).expect("copy quicksave");

        let doc = sii_codec::SiiDocument::open_file(&copy_game).expect("open save copy");
        let garage = doc.extract_garage().expect("extract garage");
        let target_id = garage
            .assigned_truck_id
            .clone()
            .unwrap_or_else(|| garage.trucks[0].unit_id.clone());
        let truck = garage
            .trucks
            .iter()
            .find(|t| t.unit_id == target_id)
            .expect("target truck");

        let out_dir = std::env::var("ETS2_PHASE55_OUT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| temp.path().to_path_buf());
        let _ = std::fs::create_dir_all(&out_dir);

        let mut renderer = SceneRenderer::new(1280, 720).expect("init DX12 renderer");
        let mut assembler = VehicleAssembler::new();
        let report = assembler
            .assemble_vehicle(&mut renderer, &mut vfs, truck)
            .expect("assemble live truck");

        // (a) Exterior service bay view.
        renderer.set_camera_preset(crate::CameraPreset::Isometric);
        renderer.frame_bounds(
            Vec3::from_array(report.bbox_min),
            Vec3::from_array(report.bbox_max),
        );
        let ext_png = out_dir.join("phase55_exterior.png");
        renderer.render_to_png(&ext_png).expect("render exterior png");
        let ext_pins = assembler.projected_slot_pins(&renderer);
        renderer.set_camera_preset(crate::CameraPreset::Left);
        renderer.zoom(-600.0);
        let wheel_png = out_dir.join("phase55_wheel_closeup.png");
        renderer.render_to_png(&wheel_png).expect("render wheel closeup png");
        renderer.set_camera_preset(crate::CameraPreset::Isometric);
        println!(
            "PHASE55_EXT png={} parts={} draws={} ext_pins={} missing={}",
            ext_png.display(),
            report.mounted_parts,
            report.draw_calls,
            ext_pins.len(),
            report.missing_assets.len()
        );

        // (b) Interior cabin view.
        renderer.set_camera_mode(CameraMode::Interior);
        let int_png = out_dir.join("phase55_interior.png");
        renderer.render_to_png(&int_png).expect("render interior png");
        let int_pins = assembler.projected_slot_pins(&renderer);
        let pin_names: Vec<_> = int_pins.iter().map(|p| p.slot_category.as_str()).collect();
        println!(
            "PHASE55_INT png={} int_pins={} names={:?}",
            int_png.display(),
            int_pins.len(),
            pin_names
        );
        assert!(!int_pins.is_empty(), "expected interior slot pins");
    }
}
