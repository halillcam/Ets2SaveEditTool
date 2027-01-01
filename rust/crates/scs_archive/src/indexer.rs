//! Full ETS2 catalog indexer streaming definition entries into SQLite.

use std::collections::HashSet;
use std::path::Path;

use crate::cache_db::{
    ArchiveRecord, CatalogDb, CatalogDbWriter, CatalogItemRecord, CatalogStats, CompanyRecord,
};
use crate::cityhash::normalize_scs_path;
use crate::error::ArchiveError;
use crate::hashfs::{ScsArchive, ScsVfs};
use crate::sii_def::parse_def_with_includes;
use crate::steam::Ets2Installation;

const BATCH_SIZE: usize = 1000;

/// Root virtual directories scanned for vehicle parts, wheels, paint jobs, and companies.
const SCAN_ROOTS: &[&str] = &[
    "def/vehicle/truck",
    "def/vehicle/trailer_owned",
    "def/vehicle/trailer",
    "def/vehicle/t_wheel",
    "def/vehicle/f_tire",
    "def/vehicle/f_rim",
    "def/vehicle/f_disc",
    "def/vehicle/f_hub",
    "def/vehicle/f_nuts",
    "def/vehicle/f_cover",
    "def/vehicle/f_wheel",
    "def/vehicle/r_tire",
    "def/vehicle/r_rim",
    "def/vehicle/r_disc",
    "def/vehicle/r_hub",
    "def/vehicle/r_nuts",
    "def/vehicle/r_cover",
    "def/vehicle/r_wheel",
    "def/vehicle/trailer_wheel",
    "def/vehicle/addon_hookups",
    "def/company",
];

/// Progress event emitted while building the SQLite catalog cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexProgress {
    pub stage: String,
    pub current_archive: String,
    pub archives_done: usize,
    pub archives_total: usize,
    pub items_indexed: usize,
}

/// Ensures `cache_path` holds an up-to-date SQLite catalog for `install`.
///
/// Reuses the existing cache immediately when `.scs` signatures match unless `force_rebuild` is set.
pub fn build_or_reuse_catalog(
    install: &Ets2Installation,
    cache_path: &Path,
    force_rebuild: bool,
    mut on_progress: impl FnMut(IndexProgress),
) -> Result<CatalogStats, ArchiveError> {
    let ets2_dir_str = install.install_dir.to_string_lossy().into_owned();
    let mods_dir_str = install
        .mods_dir
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned());
    let signature_json = install.signature_json()?;

    if !force_rebuild {
        let status = CatalogDb::check_validity(
            cache_path,
            &ets2_dir_str,
            mods_dir_str.as_deref(),
            &signature_json,
        );
        if status.is_valid {
            on_progress(IndexProgress {
                stage: "cache_hit".to_owned(),
                current_archive: String::new(),
                archives_done: install.index_archives().len(),
                archives_total: install.index_archives().len(),
                items_indexed: status.total_items,
            });
            return CatalogDb::open_readonly(cache_path)?.get_stats();
        }
    }

    let targets = install.index_archives();
    let total_archives = targets.len();
    let mut vfs = ScsVfs::new();
    let mut archive_records = Vec::with_capacity(total_archives);
    let mut active_mounts: Vec<(usize, String, bool, bool)> = Vec::new();

    for (idx, desc) in targets.iter().enumerate() {
        on_progress(IndexProgress {
            stage: "mounting".to_owned(),
            current_archive: desc.name.clone(),
            archives_done: idx,
            archives_total: total_archives,
            items_indexed: 0,
        });

        let mut archive = match ScsArchive::open(&desc.path) {
            Ok(a) => a,
            Err(_) => {
                // Skip unreadable/corrupt optional mod archives without crashing the whole scan.
                if desc.is_mod {
                    continue;
                }
                return ScsArchive::open(&desc.path).map(|_| unreachable!());
            }
        };

        let format = archive.version().as_str().to_owned();
        let entry_count = archive.entry_count() as u64;
        archive_records.push(ArchiveRecord {
            name: desc.name.clone(),
            format,
            size: desc.size,
            mtime_unix_secs: desc.mtime_unix_secs,
            is_dlc: desc.is_dlc,
            is_mod: desc.is_mod,
            entry_count,
        });

        // Keep only archives that actually expose `/def` entries mounted in memory.
        let has_def = archive
            .list_dir("def")
            .ok()
            .flatten()
            .is_some();
        if has_def {
            let mount_idx = vfs.mounts().len();
            active_mounts.push((mount_idx, desc.name.clone(), desc.is_dlc, desc.is_mod));
            vfs.mount(archive);
        }
    }

    let mut writer = CatalogDbWriter::create(cache_path)?;
    writer.write_metadata(&ets2_dir_str, mods_dir_str.as_deref(), &signature_json)?;
    writer.insert_archives(&archive_records)?;

    let mut item_batch: Vec<CatalogItemRecord> = Vec::with_capacity(BATCH_SIZE);
    let mut company_batch: Vec<CompanyRecord> = Vec::with_capacity(256);
    let mut seen_hookups: HashSet<String> = HashSet::new();
    let mut total_items_indexed = 0usize;
    let total_active = active_mounts.len();

    for (pos, (mount_idx, archive_name, is_dlc, _is_mod)) in active_mounts.into_iter().enumerate() {
        let dlc_name = is_dlc.then(|| {
            archive_name
                .strip_suffix(".scs")
                .or_else(|| archive_name.strip_suffix(".SCS"))
                .unwrap_or(&archive_name)
                .to_owned()
        });

        on_progress(IndexProgress {
            stage: "indexing".to_owned(),
            current_archive: archive_name.clone(),
            archives_done: pos,
            archives_total: total_active,
            items_indexed: total_items_indexed,
        });

        for root in SCAN_ROOTS {
            let mut visited_dirs = HashSet::new();
            let mut file_paths = Vec::new();
            collect_sii_files_in_mount(
                &mut vfs,
                mount_idx,
                root,
                &mut visited_dirs,
                &mut file_paths,
            );
            if *root == "def/vehicle/addon_hookups" {
                if let Ok(Some(listing)) = vfs.list_dir_in_mount(mount_idx, "def/vehicle") {
                    for file in listing.files {
                        let lower = file.to_ascii_lowercase();
                        if lower.starts_with("addon_hookup_storage") && lower.ends_with(".sii") {
                            file_paths.push(format!("def/vehicle/{file}"));
                        }
                    }
                }
            }

            for vpath in file_paths {
                if *root == "def/company" {
                    if let Some(company) = parse_company_file(
                        &mut vfs,
                        mount_idx,
                        &vpath,
                        &archive_name,
                    ) {
                        company_batch.push(company);
                        if company_batch.len() >= 256 {
                            writer.insert_companies_batch(&company_batch)?;
                            company_batch.clear();
                        }
                    }
                    continue;
                }

                let Ok(Some(bytes)) = vfs.read_from_mount(mount_idx, &vpath) else {
                    continue;
                };
                let Ok(text) = sii_codec::decode_sii_to_text(&bytes) else {
                    continue;
                };

                let units = parse_def_with_includes(&text, &vpath, &mut vfs);
                let classification = if *root == "def/vehicle/addon_hookups" {
                    PathClassification {
                        vehicle_kind: "truck".to_owned(),
                        brand: "shared".to_owned(),
                        category: "addon_hookup".to_owned(),
                        slot: "addon_hookup".to_owned(),
                        is_company_paint: false,
                        company_id: None,
                    }
                } else {
                    classify_def_path(&vpath)
                };
                let is_hookup_root = *root == "def/vehicle/addon_hookups";

                let units_to_index: Vec<_> = if is_hookup_root {
                    units
                        .into_iter()
                        .filter(|u| u.unit_type == "accessory_hookup_data")
                        .collect()
                } else {
                    units.into_iter().take(1).collect()
                };

                for unit in units_to_index {
                    if is_hookup_root {
                        let hookup_key = unit.unit_name.to_ascii_lowercase();
                        if !seen_hookups.insert(hookup_key) {
                            continue;
                        }
                    }
                    let canonical_path = if is_hookup_root {
                        format!("/{vpath}#{}", unit.unit_name)
                    } else {
                        format!("/{vpath}")
                    };
                    let is_company_paint = classification.is_company_paint
                        || vpath.contains("/company_paint_job/");
                    let company_id = classification.company_id.clone().or_else(|| {
                        if is_company_paint {
                            file_stem(&vpath).map(str::to_owned)
                        } else {
                            None
                        }
                    });
                    let display_name = unit
                        .name
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| {
                            if is_hookup_root {
                                unit.unit_name
                                    .strip_suffix(".addon_hookup")
                                    .unwrap_or(&unit.unit_name)
                                    .to_owned()
                            } else {
                                file_stem(&vpath)
                                    .unwrap_or(&unit.unit_name)
                                    .to_owned()
                            }
                        });
                    let paint = if !unit.paint.is_empty() {
                        Some(unit.paint)
                    } else {
                        None
                    };

                    item_batch.push(CatalogItemRecord {
                        vehicle_kind: classification.vehicle_kind.clone(),
                        brand: classification.brand.clone(),
                        category: classification.category.clone(),
                        slot: classification.slot.clone(),
                        unit_type: unit.unit_type,
                        unit_name: unit.unit_name,
                        data_path: canonical_path,
                        name: display_name,
                        price: unit.price,
                        unlock: unit.unlock,
                        icon: unit.icon,
                        exterior_model: unit.exterior_model,
                        source_archive: archive_name.clone(),
                        dlc_name: dlc_name.clone(),
                        is_company_paint,
                        company_id,
                        suitable_for: unit.suitable_for,
                        conflict_with: unit.conflict_with,
                        defaults: unit.defaults,
                        paint,
                    });
                    total_items_indexed += 1;

                    if item_batch.len() >= BATCH_SIZE {
                        writer.insert_items_batch(&item_batch)?;
                        item_batch.clear();
                        on_progress(IndexProgress {
                            stage: "indexing".to_owned(),
                            current_archive: archive_name.clone(),
                            archives_done: pos,
                            archives_total: total_active,
                            items_indexed: total_items_indexed,
                        });
                    }
                }
            }
        }
    }

    if !company_batch.is_empty() {
        writer.insert_companies_batch(&company_batch)?;
    }
    if !item_batch.is_empty() {
        writer.insert_items_batch(&item_batch)?;
    }

    // Drop mounted archives before finalizing SQLite so memory drops immediately.
    drop(vfs);

    on_progress(IndexProgress {
        stage: "finalizing".to_owned(),
        current_archive: String::new(),
        archives_done: total_active,
        archives_total: total_active,
        items_indexed: total_items_indexed,
    });

    let final_path = writer.finish()?;
    let stats = CatalogDb::open_readonly(&final_path)?.get_stats()?;

    on_progress(IndexProgress {
        stage: "done".to_owned(),
        current_archive: String::new(),
        archives_done: total_active,
        archives_total: total_active,
        items_indexed: stats.total_items,
    });

    Ok(stats)
}

fn collect_sii_files_in_mount(
    vfs: &mut ScsVfs,
    mount_idx: usize,
    dir: &str,
    visited: &mut HashSet<String>,
    out_files: &mut Vec<String>,
) {
    let norm = normalize_scs_path(dir);
    if !visited.insert(norm.clone()) {
        return;
    }
    let Ok(Some(listing)) = vfs.list_dir_in_mount(mount_idx, &norm) else {
        return;
    };
    for file in listing.files {
        let lower = file.to_ascii_lowercase();
        let is_def_file = lower.ends_with(".sii")
            || ((norm == "def/company" || norm.starts_with("def/vehicle/addon_hookups"))
                && lower.ends_with(".sui"));
        if is_def_file {
            out_files.push(format!("{norm}/{file}"));
        }
    }
    for sub in listing.subdirs {
        // Avoid scanning per-company cargo in/out tables (thousands of non-paint files).
        if norm.starts_with("def/company/") && (sub == "in" || sub == "out" || sub == "editor") {
            continue;
        }
        if norm == "def/company" && (sub == "in" || sub == "out" || sub == "editor") {
            continue;
        }
        collect_sii_files_in_mount(vfs, mount_idx, &format!("{norm}/{sub}"), visited, out_files);
    }
}

fn parse_company_file(
    vfs: &mut ScsVfs,
    mount_idx: usize,
    vpath: &str,
    archive_name: &str,
) -> Option<CompanyRecord> {
    let bytes = vfs.read_from_mount(mount_idx, vpath).ok()??;
    let text = sii_codec::decode_sii_to_text(&bytes).ok()?;
    let units = parse_def_with_includes(&text, vpath, vfs);
    let unit = units
        .into_iter()
        .find(|u| u.unit_type == "company_permanent")?;
    let cid = unit
        .unit_name
        .strip_prefix("company.permanent.")
        .map(str::to_owned)
        .or_else(|| file_stem(vpath).map(str::to_owned))?;
    let name = unit.name.unwrap_or_else(|| cid.clone());
    Some(CompanyRecord {
        company_id: cid,
        name,
        sort_name: unit.sort_name,
        trailer_look: unit.trailer_look,
        source_archive: archive_name.to_owned(),
    })
}

struct PathClassification {
    vehicle_kind: String,
    brand: String,
    category: String,
    slot: String,
    is_company_paint: bool,
    company_id: Option<String>,
}

fn classify_def_path(vpath: &str) -> PathClassification {
    let parts: Vec<&str> = vpath.split('/').collect();
    // Typical paths:
    // def/vehicle/truck/<brand>/accessory/<slot>/<file>.sii
    // def/vehicle/truck/<brand>/<category>/<file>.sii
    // def/vehicle/trailer_owned/<brand>/accessory/<slot>/<file>.sii
    // def/vehicle/trailer/<trailer>/company_paint_job/<company>.sii
    // def/vehicle/f_tire/<file>.sii
    if parts.len() >= 4 && parts[0] == "def" && parts[1] == "vehicle" {
        match parts[2] {
            "truck" | "trailer_owned" | "trailer" => {
                let vehicle_kind = parts[2].to_owned();
                let raw_brand = parts.get(3).copied().unwrap_or("");
                if raw_brand.ends_with(".sii") || raw_brand.ends_with(".sui") {
                    return PathClassification {
                        vehicle_kind,
                        brand: "shared".to_owned(),
                        category: "shared".to_owned(),
                        slot: file_stem(vpath).unwrap_or("shared").to_owned(),
                        is_company_paint: false,
                        company_id: None,
                    };
                }
                let brand = raw_brand.to_owned();
                let section = parts.get(4).copied().unwrap_or("data");
                if section == "accessory" && parts.len() >= 6 {
                    PathClassification {
                        vehicle_kind,
                        brand,
                        category: "accessory".to_owned(),
                        slot: parts[5].to_owned(),
                        is_company_paint: false,
                        company_id: None,
                    }
                } else if section == "company_paint_job" {
                    PathClassification {
                        vehicle_kind,
                        brand,
                        category: "company_paint_job".to_owned(),
                        slot: "paint_job".to_owned(),
                        is_company_paint: true,
                        company_id: file_stem(vpath).map(str::to_owned),
                    }
                } else if section.ends_with(".sii") {
                    PathClassification {
                        vehicle_kind,
                        brand,
                        category: "vehicle".to_owned(),
                        slot: file_stem(vpath).unwrap_or("data").to_owned(),
                        is_company_paint: false,
                        company_id: None,
                    }
                } else {
                    PathClassification {
                        vehicle_kind,
                        brand,
                        category: section.to_owned(),
                        slot: section.to_owned(),
                        is_company_paint: false,
                        company_id: None,
                    }
                }
            }
            "trailer_wheel" => PathClassification {
                vehicle_kind: "wheel".to_owned(),
                brand: "trailer".to_owned(),
                category: "trailer_wheel".to_owned(),
                slot: parts.get(3).copied().unwrap_or("wheel").to_owned(),
                is_company_paint: false,
                company_id: None,
            },
            "addon_hookups" => PathClassification {
                vehicle_kind: "truck".to_owned(),
                brand: "shared".to_owned(),
                category: "addon_hookup".to_owned(),
                slot: "addon_hookup".to_owned(),
                is_company_paint: false,
                company_id: None,
            },
            other => PathClassification {
                vehicle_kind: "wheel".to_owned(),
                brand: "shared".to_owned(),
                category: other.to_owned(),
                slot: other.to_owned(),
                is_company_paint: false,
                company_id: None,
            },
        }
    } else {
        PathClassification {
            vehicle_kind: "other".to_owned(),
            brand: String::new(),
            category: "other".to_owned(),
            slot: "other".to_owned(),
            is_company_paint: false,
            company_id: None,
        }
    }
}

fn file_stem(vpath: &str) -> Option<&str> {
    let name = vpath.rsplit('/').next().unwrap_or(vpath);
    name.rsplit_once('.').map(|(stem, _)| stem).or(Some(name))
}
