//! `flutter_rust_bridge` v2 APIs for ETS2 discovery, catalog indexing, and SQLite queries.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use anyhow::Result;
use scs_archive::{
    ArchiveDescriptor, CacheStatus, CatalogFacets, CatalogItem, CatalogPage, CatalogQuery,
    CatalogStats, CompanyRecord, Ets2Installation, HybridPreset, IconCache, IndexProgress,
    PresetPart, ScsVfs, build_or_reuse_catalog, default_cache_db_path, default_presets_dir,
    detect_ets2_installation, load_presets_from_dir, parse_preset_collection_json,
    save_presets_to_file, validate_ets2_directory,
};

use crate::frb_generated::StreamSink;

/// Descriptor for one discovered `.scs` or `.zip` archive.
#[derive(Debug, Clone)]
pub struct ArchiveInfoDto {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub mtime_unix_secs: u64,
    pub is_dlc: bool,
    pub is_mod: bool,
}

impl From<ArchiveDescriptor> for ArchiveInfoDto {
    fn from(v: ArchiveDescriptor) -> Self {
        Self {
            name: v.name,
            path: v.path.to_string_lossy().into_owned(),
            size: v.size,
            mtime_unix_secs: v.mtime_unix_secs,
            is_dlc: v.is_dlc,
            is_mod: v.is_mod,
        }
    }
}

/// Discovered or validated ETS2 installation metadata.
#[derive(Debug, Clone)]
pub struct Ets2InstallationDto {
    pub install_dir: String,
    pub mods_dir: Option<String>,
    pub detected_via: String,
    pub is_valid: bool,
    pub dlc_count: u32,
    pub mod_count: u32,
    pub archives: Vec<ArchiveInfoDto>,
}

impl From<Ets2Installation> for Ets2InstallationDto {
    fn from(v: Ets2Installation) -> Self {
        Self {
            install_dir: v.install_dir.to_string_lossy().into_owned(),
            mods_dir: v.mods_dir.map(|p| p.to_string_lossy().into_owned()),
            detected_via: v.detected_via,
            is_valid: v.is_valid,
            dlc_count: v.dlc_count as u32,
            mod_count: v.mod_count as u32,
            archives: v.archives.into_iter().map(Into::into).collect(),
        }
    }
}

/// Cache freshness status comparing `.scs` fingerprints against SQLite metadata.
#[derive(Debug, Clone)]
pub struct CacheStatusDto {
    pub exists: bool,
    pub is_valid: bool,
    pub db_path: String,
    pub db_size_bytes: u64,
    pub indexed_at_unix: Option<u64>,
    pub total_items: u32,
    pub reason: String,
}

impl From<CacheStatus> for CacheStatusDto {
    fn from(v: CacheStatus) -> Self {
        Self {
            exists: v.exists,
            is_valid: v.is_valid,
            db_path: v.db_path.to_string_lossy().into_owned(),
            db_size_bytes: v.db_size_bytes,
            indexed_at_unix: v.indexed_at_unix,
            total_items: v.total_items as u32,
            reason: v.reason,
        }
    }
}

/// Progress update emitted during indexing.
#[derive(Debug, Clone)]
pub struct IndexProgressDto {
    pub stage: String,
    pub current_archive: String,
    pub archives_done: u32,
    pub archives_total: u32,
    pub items_indexed: u32,
}

impl From<IndexProgress> for IndexProgressDto {
    fn from(v: IndexProgress) -> Self {
        Self {
            stage: v.stage,
            current_archive: v.current_archive,
            archives_done: v.archives_done as u32,
            archives_total: v.archives_total as u32,
            items_indexed: v.items_indexed as u32,
        }
    }
}

/// Aggregated statistics for the indexed SQLite catalog.
#[derive(Debug, Clone)]
pub struct CatalogStatsDto {
    pub db_path: String,
    pub db_size_bytes: u64,
    pub ets2_dir: String,
    pub mods_dir: Option<String>,
    pub indexed_at_unix: u64,
    pub total_items: u32,
    pub truck_brands: u32,
    pub trailer_brands: u32,
    pub truck_parts: u32,
    pub trailer_parts: u32,
    pub wheel_parts: u32,
    pub paint_jobs: u32,
    pub company_paint_jobs: u32,
    pub companies: u32,
    pub archives_indexed: u32,
    pub dlc_count: u32,
    pub mod_count: u32,
}

impl From<CatalogStats> for CatalogStatsDto {
    fn from(v: CatalogStats) -> Self {
        Self {
            db_path: v.db_path.to_string_lossy().into_owned(),
            db_size_bytes: v.db_size_bytes,
            ets2_dir: v.ets2_dir,
            mods_dir: v.mods_dir,
            indexed_at_unix: v.indexed_at_unix,
            total_items: v.total_items as u32,
            truck_brands: v.truck_brands as u32,
            trailer_brands: v.trailer_brands as u32,
            truck_parts: v.truck_parts as u32,
            trailer_parts: v.trailer_parts as u32,
            wheel_parts: v.wheel_parts as u32,
            paint_jobs: v.paint_jobs as u32,
            company_paint_jobs: v.company_paint_jobs as u32,
            companies: v.companies as u32,
            archives_indexed: v.archives_indexed as u32,
            dlc_count: v.dlc_count as u32,
            mod_count: v.mod_count as u32,
        }
    }
}

/// Filter parameters for paged catalog lookups.
#[derive(Debug, Clone)]
pub struct CatalogQueryDto {
    pub search: Option<String>,
    pub vehicle_kind: Option<String>,
    pub brand: Option<String>,
    pub category: Option<String>,
    pub slot: Option<String>,
    pub source_archive: Option<String>,
    pub dlc_name: Option<String>,
    pub company_id: Option<String>,
    pub suitable_for: Option<String>,
    pub compatible_brand: Option<String>,
    pub company_paint_only: bool,
    pub paint_jobs_only: bool,
    pub limit: u32,
    pub offset: u32,
}

impl From<CatalogQueryDto> for CatalogQuery {
    fn from(v: CatalogQueryDto) -> Self {
        Self {
            search: v.search,
            vehicle_kind: v.vehicle_kind,
            brand: v.brand,
            category: v.category,
            slot: v.slot,
            source_archive: v.source_archive,
            dlc_name: v.dlc_name,
            company_id: v.company_id,
            suitable_for: v.suitable_for,
            compatible_brand: v.compatible_brand,
            company_paint_only: v.company_paint_only,
            paint_jobs_only: v.paint_jobs_only,
            limit: v.limit as usize,
            offset: v.offset as usize,
        }
    }
}

/// One indexed part, vehicle, or paint job row.
#[derive(Debug, Clone)]
pub struct CatalogItemDto {
    pub id: i64,
    pub vehicle_kind: String,
    pub brand: String,
    pub category: String,
    pub slot: String,
    pub unit_type: String,
    pub unit_name: String,
    pub data_path: String,
    pub name: String,
    pub price: Option<i64>,
    pub unlock: Option<i32>,
    pub icon: Option<String>,
    pub exterior_model: Option<String>,
    pub source_archive: String,
    pub dlc_name: Option<String>,
    pub is_company_paint: bool,
    pub company_id: Option<String>,
    pub suitable_for: Vec<String>,
    pub conflict_with: Vec<String>,
    pub defaults: Vec<String>,
    pub paint_json: Option<String>,
}

impl From<CatalogItem> for CatalogItemDto {
    fn from(v: CatalogItem) -> Self {
        Self {
            id: v.id,
            vehicle_kind: v.vehicle_kind,
            brand: v.brand,
            category: v.category,
            slot: v.slot,
            unit_type: v.unit_type,
            unit_name: v.unit_name,
            data_path: v.data_path,
            name: v.name,
            price: v.price,
            unlock: v.unlock,
            icon: v.icon,
            exterior_model: v.exterior_model,
            source_archive: v.source_archive,
            dlc_name: v.dlc_name,
            is_company_paint: v.is_company_paint,
            company_id: v.company_id,
            suitable_for: v.suitable_for,
            conflict_with: v.conflict_with,
            defaults: v.defaults,
            paint_json: v.paint_json,
        }
    }
}

/// Paged catalog query result.
#[derive(Debug, Clone)]
pub struct CatalogPageDto {
    pub items: Vec<CatalogItemDto>,
    pub total_count: u32,
    pub limit: u32,
    pub offset: u32,
}

impl From<CatalogPage> for CatalogPageDto {
    fn from(v: CatalogPage) -> Self {
        Self {
            items: v.items.into_iter().map(Into::into).collect(),
            total_count: v.total_count as u32,
            limit: v.limit as u32,
            offset: v.offset as u32,
        }
    }
}

/// Distinct filter facet values.
#[derive(Debug, Clone)]
pub struct CatalogFacetsDto {
    pub vehicle_kinds: Vec<String>,
    pub brands: Vec<String>,
    pub categories: Vec<String>,
    pub slots: Vec<String>,
    pub dlc_names: Vec<String>,
    pub company_ids: Vec<String>,
}

impl From<CatalogFacets> for CatalogFacetsDto {
    fn from(v: CatalogFacets) -> Self {
        Self {
            vehicle_kinds: v.vehicle_kinds,
            brands: v.brands,
            categories: v.categories,
            slots: v.slots,
            dlc_names: v.dlc_names,
            company_ids: v.company_ids,
        }
    }
}

/// Company metadata extracted from `/def/company/...`.
#[derive(Debug, Clone)]
pub struct CompanyInfoDto {
    pub company_id: String,
    pub name: String,
    pub sort_name: Option<String>,
    pub trailer_look: Option<String>,
    pub source_archive: String,
}

impl From<CompanyRecord> for CompanyInfoDto {
    fn from(v: CompanyRecord) -> Self {
        Self {
            company_id: v.company_id,
            name: v.name,
            sort_name: v.sort_name,
            trailer_look: v.trailer_look,
            source_archive: v.source_archive,
        }
    }
}

/// Part entry within a hybrid preset JSON definition.
#[derive(Debug, Clone)]
pub struct PresetPartDto {
    pub slot: String,
    pub data_path: String,
    pub source_brand: Option<String>,
    pub note: Option<String>,
}

impl From<PresetPart> for PresetPartDto {
    fn from(v: PresetPart) -> Self {
        Self {
            slot: v.slot,
            data_path: v.data_path,
            source_brand: v.source_brand,
            note: v.note,
        }
    }
}

/// Reusable hybrid / save-edit combination loaded from JSON preset files.
#[derive(Debug, Clone)]
pub struct HybridPresetDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub vehicle_kind: String,
    pub target_brand: String,
    pub target_cabin: Option<String>,
    pub truckersmp_compatible: bool,
    pub tags: Vec<String>,
    pub parts: Vec<PresetPartDto>,
    pub paint_data_path: Option<String>,
}

impl From<HybridPreset> for HybridPresetDto {
    fn from(v: HybridPreset) -> Self {
        Self {
            id: v.id,
            name: v.name,
            description: v.description,
            category: v.category,
            vehicle_kind: v.vehicle_kind,
            target_brand: v.target_brand,
            target_cabin: v.target_cabin,
            truckersmp_compatible: v.truckersmp_compatible,
            tags: v.tags,
            parts: v.parts.into_iter().map(Into::into).collect(),
            paint_data_path: v.paint.map(|p| p.data_path),
        }
    }
}

fn resolve_cache_path(cache_path: Option<String>) -> PathBuf {
    cache_path
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_cache_db_path)
}

/// Automatically detects the local ETS2 installation via Steam Registry and `libraryfolders.vdf`.
pub fn detect_ets2_installation_api() -> Result<Ets2InstallationDto> {
    Ok(detect_ets2_installation()?.into())
}

/// Validates a manual ETS2 installation directory and optional mod archive directory.
pub fn validate_ets2_directory_api(
    path: String,
    mods_dir: Option<String>,
) -> Result<Ets2InstallationDto> {
    let install_path = PathBuf::from(path);
    let mods_path = mods_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    Ok(validate_ets2_directory(&install_path, mods_path.as_deref(), "manual")?.into())
}

/// Checks whether the local SQLite cache is up-to-date for the specified ETS2 installation.
pub fn get_cache_status_api(
    ets2_dir: String,
    mods_dir: Option<String>,
    cache_path: Option<String>,
) -> Result<CacheStatusDto> {
    let install_path = PathBuf::from(&ets2_dir);
    let mods_clean = mods_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mods_path = mods_clean.map(PathBuf::from);
    let install = validate_ets2_directory(&install_path, mods_path.as_deref(), "manual")?;
    let sig = install.signature_json()?;
    let db_path = resolve_cache_path(cache_path);
    Ok(scs_archive::CatalogDb::check_validity(&db_path, &ets2_dir, mods_clean, &sig).into())
}

/// Builds or reuses the SQLite catalog index while streaming progress events to Dart.
pub fn build_catalog_index_api(
    ets2_dir: String,
    mods_dir: Option<String>,
    cache_path: Option<String>,
    force_rebuild: bool,
    sink: StreamSink<IndexProgressDto>,
) -> Result<CatalogStatsDto> {
    let install_path = PathBuf::from(&ets2_dir);
    let mods_path = mods_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let install = validate_ets2_directory(&install_path, mods_path.as_deref(), "manual")?;
    let db_path = resolve_cache_path(cache_path);
    let stats = build_or_reuse_catalog(&install, &db_path, force_rebuild, |progress| {
        let _ = sink.add(progress.into());
    })?;
    Ok(stats.into())
}

/// Returns summary statistics from the local SQLite catalog cache.
pub fn get_catalog_stats_api(cache_path: Option<String>) -> Result<CatalogStatsDto> {
    let db_path = resolve_cache_path(cache_path);
    Ok(scs_archive::CatalogDb::open_readonly(&db_path)?.get_stats()?.into())
}

/// Returns distinct filter facet values for UI selectors.
pub fn get_catalog_facets_api(
    cache_path: Option<String>,
    vehicle_kind: Option<String>,
) -> Result<CatalogFacetsDto> {
    let db_path = resolve_cache_path(cache_path);
    let db = scs_archive::CatalogDb::open_readonly(&db_path)?;
    Ok(db.get_facets(vehicle_kind.as_deref())?.into())
}

/// Queries the SQLite catalog with filters, search, and pagination.
pub fn query_catalog_items_api(
    cache_path: Option<String>,
    query: CatalogQueryDto,
) -> Result<CatalogPageDto> {
    let db_path = resolve_cache_path(cache_path);
    let db = scs_archive::CatalogDb::open_readonly(&db_path)?;
    Ok(db.query_items(&query.into())?.into())
}

/// Fetches a single catalog entry by exact canonical `data_path`.
pub fn get_catalog_item_detail_api(
    cache_path: Option<String>,
    data_path: String,
) -> Result<Option<CatalogItemDto>> {
    let db_path = resolve_cache_path(cache_path);
    let db = scs_archive::CatalogDb::open_readonly(&db_path)?;
    Ok(db.get_item_by_path(&data_path)?.map(Into::into))
}

/// Lists companies indexed from `/def/company/...`.
pub fn list_companies_api(
    cache_path: Option<String>,
    search: Option<String>,
) -> Result<Vec<CompanyInfoDto>> {
    let db_path = resolve_cache_path(cache_path);
    let db = scs_archive::CatalogDb::open_readonly(&db_path)?;
    Ok(db
        .list_companies(search.as_deref())?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Loads hybrid / save-edit presets from JSON files in `presets_dir` (or default app dir).
pub fn load_hybrid_presets_api(presets_dir: Option<String>) -> Result<Vec<HybridPresetDto>> {
    let dir = presets_dir
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_presets_dir);
    Ok(load_presets_from_dir(dir)?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Validates a `PresetCollection` JSON document and persists it into `presets_dir` (or default dir).
pub fn save_hybrid_preset_api(
    presets_dir: Option<String>,
    file_name: String,
    json_text: String,
) -> Result<String> {
    let presets = parse_preset_collection_json(&json_text)?;
    let dir = presets_dir
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_presets_dir);
    let safe_name = file_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let final_name = if safe_name.is_empty() {
        "custom_preset.json".to_owned()
    } else if safe_name.to_ascii_lowercase().ends_with(".json") {
        safe_name
    } else {
        format!("{safe_name}.json")
    };
    let path = dir.join(final_name);
    save_presets_to_file(&path, presets)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Parses and validates a `PresetCollection` JSON string without writing to disk.
pub fn parse_hybrid_preset_json_api(json_text: String) -> Result<Vec<HybridPresetDto>> {
    Ok(parse_preset_collection_json(&json_text)?
        .into_iter()
        .map(Into::into)
        .collect())
}

struct IconService {
    vfs: ScsVfs,
    cache: IconCache,
    ets2_dir: Option<String>,
    mods_dir: Option<String>,
}

static ICON_SERVICE: OnceLock<Mutex<Option<IconService>>> = OnceLock::new();

fn icon_service_mutex() -> &'static Mutex<Option<IconService>> {
    ICON_SERVICE.get_or_init(|| Mutex::new(None))
}

/// Resolves an ETS2 accessory or paint job icon name (`/material/ui/accessory/<icon>.mat`
/// -> `.tobj` -> `.dds`) and returns compact PNG thumbnail bytes cached in a low-RAM LRU cache.
pub fn get_catalog_icon_png(
    icon_name: String,
    ets2_dir: Option<String>,
    mods_dir: Option<String>,
) -> Result<Option<Vec<u8>>> {
    let trimmed = icon_name.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let mut guard = icon_service_mutex()
        .lock()
        .map_err(|_| anyhow::anyhow!("icon service lock poisoned"))?;

    let req_ets2 = ets2_dir
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let req_mods = mods_dir
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let needs_init = match guard.as_ref() {
        None => true,
        Some(svc) => {
            (req_ets2.is_some() && svc.ets2_dir != req_ets2)
                || (req_mods.is_some() && svc.mods_dir != req_mods)
        }
    };

    if needs_init {
        let mods_path = req_mods.as_ref().map(PathBuf::from);
        let install = match req_ets2.as_ref() {
            Some(dir) => validate_ets2_directory(&PathBuf::from(dir), mods_path.as_deref(), "manual")?,
            None => {
                let mut detected = detect_ets2_installation()?;
                if let Some(mods) = mods_path.as_deref() {
                    detected = validate_ets2_directory(
                        &detected.install_dir,
                        Some(mods),
                        &detected.detected_via,
                    )?;
                }
                detected
            }
        };
        *guard = Some(IconService {
            vfs: ScsVfs::from_installation_lazy(&install),
            cache: IconCache::default(),
            ets2_dir: req_ets2,
            mods_dir: req_mods,
        });
    }

    let svc = guard
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("icon service unavailable"))?;
    Ok(svc.cache.get_or_load_png(&mut svc.vfs, trimmed)?)
}
